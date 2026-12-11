//! Manipulador de prévia do MdView para o painel de visualização do Explorer.
//!
//! O Explorer carrega esta DLL no `prevhost.exe` e conversa com ela por COM:
//!
//! ```text
//! DllGetClassObject → Factory::CreateInstance → Preview
//!   IInitializeWithFile::Initialize(caminho)
//!   IPreviewHandler::SetWindow(hwnd, rect) → DoPreview() → SetRect()… → Unload()
//! ```
//!
//! A prévia é um WebView2 filho da janela do painel, com o mesmo renderizador,
//! tema e proteção (CSP) do aplicativo. Tudo roda numa única thread STA, então
//! o estado usa `RefCell` — sempre com `try_borrow*`, porque a criação do WebView2
//! processa mensagens e pode reentrar nestes métodos.
#![cfg(windows)]
#![allow(non_snake_case)]

use mdview_core::{
    Lang, PREVIEW_CLSID_U128, background, open_external,
    protocol::{self, SCHEME, path_to_url},
    system_dark, webview_data_dir,
};
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use std::{cell::RefCell, ffi::c_void, num::NonZeroIsize, path::PathBuf};
use windows::Win32::{
    Foundation::{
        CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_INVALIDARG, E_NOTIMPL,
        E_POINTER, E_UNEXPECTED, HWND, RECT, S_FALSE,
    },
    System::{
        Com::{IClassFactory, IClassFactory_Impl},
        Ole::{IObjectWithSite, IObjectWithSite_Impl, IOleWindow, IOleWindow_Impl},
    },
    UI::{
        Input::KeyboardAndMouse::GetFocus,
        Shell::{
            IPreviewHandler, IPreviewHandler_Impl, IPreviewHandlerFrame,
            PropertiesSystem::{IInitializeWithFile, IInitializeWithFile_Impl},
        },
        WindowsAndMessaging::MSG,
    },
};
use windows_core::{
    BOOL, Error, GUID, HRESULT, IUnknown, Interface, PCWSTR, Ref, Result, implement,
};
use wry::{
    NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

const CLSID_PREVIEW: GUID = GUID::from_u128(PREVIEW_CLSID_U128);

// ───────────────────────── objeto de prévia ─────────────────────────

#[derive(Default)]
struct State {
    parent: HWND,
    rect: RECT,
    path: Option<PathBuf>,
    site: Option<IUnknown>,
    webview: Option<WebView>,
    context: Option<WebContext>,
}

#[implement(IPreviewHandler, IInitializeWithFile, IObjectWithSite, IOleWindow)]
#[derive(Default)]
struct Preview {
    state: RefCell<State>,
}

fn busy() -> Error {
    Error::from(E_UNEXPECTED)
}

fn bounds(r: RECT) -> Rect {
    Rect {
        position: PhysicalPosition::new(r.left, r.top).into(),
        size: PhysicalSize::new(
            (r.right - r.left).max(0) as u32,
            (r.bottom - r.top).max(0) as u32,
        )
        .into(),
    }
}

/// Janela-mãe do painel, no formato que o wry entende.
struct Parent(HWND);

impl HasWindowHandle for Parent {
    fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
        let hwnd = NonZeroIsize::new(self.0.0 as isize).ok_or(HandleError::Unavailable)?;
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(hwnd));
        // SAFETY: a janela do painel existe enquanto o Explorer mantiver a prévia.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

impl IInitializeWithFile_Impl for Preview_Impl {
    fn Initialize(&self, pszfilepath: &PCWSTR, _grfmode: u32) -> Result<()> {
        let path = unsafe { pszfilepath.to_string() }.map_err(|_| Error::from(E_INVALIDARG))?;
        self.state.try_borrow_mut().map_err(|_| busy())?.path = Some(PathBuf::from(path));
        Ok(())
    }
}

impl IPreviewHandler_Impl for Preview_Impl {
    fn SetWindow(&self, hwnd: HWND, prc: *const RECT) -> Result<()> {
        if prc.is_null() {
            return Err(E_INVALIDARG.into());
        }
        let mut s = self.state.try_borrow_mut().map_err(|_| busy())?;
        s.parent = hwnd;
        s.rect = unsafe { *prc };
        if let Some(wv) = &s.webview {
            let _ = wv.reparent(hwnd.0 as isize);
            let _ = wv.set_bounds(bounds(s.rect));
        }
        Ok(())
    }

    fn SetRect(&self, prc: *const RECT) -> Result<()> {
        if prc.is_null() {
            return Err(E_INVALIDARG.into());
        }
        let mut s = self.state.try_borrow_mut().map_err(|_| busy())?;
        s.rect = unsafe { *prc };
        if let Some(wv) = &s.webview {
            let _ = wv.set_bounds(bounds(s.rect));
        }
        Ok(())
    }

    fn DoPreview(&self) -> Result<()> {
        // Copia o necessário e solta o empréstimo antes de criar o WebView (reentrância).
        let (parent, rect, path) = {
            let s = self.state.try_borrow().map_err(|_| busy())?;
            if s.webview.is_some() {
                return Ok(());
            }
            (
                s.parent,
                s.rect,
                s.path.clone().ok_or_else(|| Error::from(E_UNEXPECTED))?,
            )
        };

        let lang = Lang::detect();
        let mut context = WebContext::new(webview_data_dir("Preview"));
        let webview = WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(bounds(rect))
            .with_background_color(background(system_dark()))
            .with_custom_protocol(SCHEME.into(), move |_, req| {
                protocol::serve(req.uri().path(), lang, true, None)
            })
            .with_navigation_handler(|url| {
                if protocol::is_internal(&url) {
                    return true;
                }
                open_external(&url);
                false
            })
            .with_new_window_req_handler(|url, _| {
                open_external(&url);
                NewWindowResponse::Deny
            })
            .with_url(path_to_url(&path))
            .build_as_child(&Parent(parent))
            .map_err(|_| Error::from(E_FAIL))?;

        let mut s = self.state.try_borrow_mut().map_err(|_| busy())?;
        let _ = webview.set_bounds(bounds(s.rect)); // o painel pode ter mudado de tamanho
        s.webview = Some(webview);
        s.context = Some(context);
        Ok(())
    }

    fn Unload(&self) -> Result<()> {
        // Solta o WebView fora do empréstimo: a destruição também processa mensagens.
        let (webview, context) = {
            let mut s = self.state.try_borrow_mut().map_err(|_| busy())?;
            s.path = None;
            (s.webview.take(), s.context.take())
        };
        drop(webview);
        drop(context);
        Ok(())
    }

    fn SetFocus(&self) -> Result<()> {
        let s = self.state.try_borrow().map_err(|_| busy())?;
        if let Some(wv) = &s.webview {
            let _ = wv.focus();
        }
        Ok(())
    }

    fn QueryFocus(&self) -> Result<HWND> {
        let hwnd = unsafe { GetFocus() };
        if hwnd.is_invalid() {
            Err(E_FAIL.into())
        } else {
            Ok(hwnd)
        }
    }

    fn TranslateAccelerator(&self, pmsg: *const MSG) -> Result<()> {
        // Repassa atalhos ao Explorer (ex.: Tab para sair do painel).
        let frame = self.state.try_borrow().ok().and_then(|s| {
            s.site
                .as_ref()
                .and_then(|site| site.cast::<IPreviewHandlerFrame>().ok())
        });
        match frame {
            Some(frame) => unsafe { frame.TranslateAccelerator(pmsg) },
            None => Err(S_FALSE.into()),
        }
    }
}

impl IObjectWithSite_Impl for Preview_Impl {
    fn SetSite(&self, punksite: Ref<IUnknown>) -> Result<()> {
        self.state.try_borrow_mut().map_err(|_| busy())?.site = punksite.cloned();
        Ok(())
    }

    fn GetSite(&self, riid: *const GUID, ppvsite: *mut *mut c_void) -> Result<()> {
        if ppvsite.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *ppvsite = std::ptr::null_mut() };
        let s = self.state.try_borrow().map_err(|_| busy())?;
        match &s.site {
            Some(site) => unsafe { site.query(riid, ppvsite).ok() },
            None => Err(E_FAIL.into()),
        }
    }
}

impl IOleWindow_Impl for Preview_Impl {
    fn GetWindow(&self) -> Result<HWND> {
        Ok(self.state.try_borrow().map_err(|_| busy())?.parent)
    }

    fn ContextSensitiveHelp(&self, _fentermode: BOOL) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

// ───────────────────────── fábrica e exportações ─────────────────────────

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Ref<IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> Result<()> {
        if ppvobject.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *ppvobject = std::ptr::null_mut() };
        if !punkouter.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let unknown: IUnknown = Preview::default().into();
        unsafe { unknown.query(riid, ppvobject).ok() }
    }

    fn LockServer(&self, _flock: BOOL) -> Result<()> {
        Ok(())
    }
}

/// Ponto de entrada COM chamado pelo Explorer.
///
/// # Safety
/// Chamado pelo COM com ponteiros válidos para GUIDs e para o resultado.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || rclsid.is_null() || riid.is_null() {
        return E_POINTER;
    }
    unsafe { *ppv = std::ptr::null_mut() };
    if unsafe { *rclsid } != CLSID_PREVIEW {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory.into();
    unsafe { factory.query(riid, ppv) }
}

/// A DLL permanece carregada: o WebView2 mantém threads próprias no processo.
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}
