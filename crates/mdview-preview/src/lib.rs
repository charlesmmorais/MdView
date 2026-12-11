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
//! ## Regra de ouro: nada de trabalho com janelas durante uma chamada do Explorer
//!
//! A janela do painel pertence ao processo do Explorer, que fica **bloqueado**
//! esperando cada chamada COM retornar. Criar, mover, focar ou destruir uma janela
//! filha dela nesse momento exige que o Explorer processe mensagens — e ele não
//! pode, porque está esperando por nós: travamento.
//!
//! Por isso os métodos COM só registram o pedido e retornam na hora; o trabalho
//! real roda num temporizador da própria thread (STA do `prevhost`), logo depois.
#![cfg(windows)]
#![allow(non_snake_case)]

use mdview_core::{
    Lang, PREVIEW_CLSID_U128, background, data_dir, open_external,
    protocol::{self, SCHEME, path_to_url},
    system_dark, webview_data_dir,
};
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    ffi::c_void,
    io::Write as _,
    num::NonZeroIsize,
    path::PathBuf,
};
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
        WindowsAndMessaging::{KillTimer, MSG, SetTimer},
    },
};
use windows_core::{
    BOOL, ComObject, Error, GUID, HRESULT, IUnknown, IUnknownImpl, Interface, PCWSTR, Ref, Result,
    implement,
};
use wry::{
    NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

const CLSID_PREVIEW: GUID = GUID::from_u128(PREVIEW_CLSID_U128);

// ───────────────────────── diagnóstico ─────────────────────────

/// Registro em `%LOCALAPPDATA%\MdView\preview.log` (limitado a ~256 KB).
fn log(msg: &str) {
    let Some(dir) = data_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("preview.log");
    if std::fs::metadata(&file).is_ok_and(|m| m.len() > 256 * 1024) {
        let _ = std::fs::remove_file(&file);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
    {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or_default();
        let _ = writeln!(f, "[{secs:.3}] pid={} {msg}", std::process::id());
    }
}

// ───────────────────────── fila de trabalho adiado ─────────────────────────

enum Job {
    Build(ComObject<Preview>),
    Layout(ComObject<Preview>),
    Focus(ComObject<Preview>),
    Destroy(WebView, Option<WebContext>),
}

thread_local! {
    static JOBS: RefCell<VecDeque<Job>> = const { RefCell::new(VecDeque::new()) };
}

fn schedule(job: Job) {
    JOBS.with(|q| q.borrow_mut().push_back(job));
    // Temporizador de thread: dispara assim que o laço de mensagens do prevhost voltar.
    unsafe { SetTimer(None, 0, 0, Some(run_jobs)) };
}

unsafe extern "system" fn run_jobs(_: HWND, _: u32, id: usize, _: u32) {
    let _ = unsafe { KillTimer(None, id) };
    // O empréstimo da fila é curto: os trabalhos podem processar mensagens e reentrar aqui.
    while let Some(job) = JOBS.with(|q| q.borrow_mut().pop_front()) {
        match job {
            Job::Build(p) => p.build(),
            Job::Layout(p) => p.layout(),
            Job::Focus(p) => p.focus(),
            Job::Destroy(webview, context) => {
                drop(webview);
                drop(context);
                log("webview destroyed");
            }
        }
    }
}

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
    /// Muda a cada `Unload`, para descartar uma criação que ficou obsoleta.
    generation: Cell<u64>,
    building: Cell<bool>,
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

impl Preview {
    /// Cria o WebView2 (fora de qualquer chamada do Explorer).
    fn build(&self) {
        if self.building.get() {
            return;
        }
        let generation = self.generation.get();
        let (parent, rect, path) = match self.state.try_borrow() {
            Ok(s) if s.webview.is_none() && !s.parent.is_invalid() => match &s.path {
                Some(path) => (s.parent, s.rect, path.clone()),
                None => return,
            },
            _ => return,
        };

        log(&format!("build start: {}", path.display()));
        self.building.set(true);
        let lang = Lang::detect();
        let mut context = WebContext::new(webview_data_dir("Preview"));
        let result = WebViewBuilder::new_with_web_context(&mut context)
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
            .build_as_child(&Parent(parent));
        self.building.set(false);

        let webview = match result {
            Ok(w) => w,
            Err(e) => {
                log(&format!("build failed: {e}"));
                return;
            }
        };

        // Descarregada enquanto criávamos? Descarta.
        let stale = self.generation.get() != generation;
        match self.state.try_borrow_mut() {
            Ok(mut s) if !stale && s.path.is_some() => {
                let _ = webview.set_bounds(bounds(s.rect));
                s.webview = Some(webview);
                s.context = Some(context);
                log("build ok");
            }
            _ => {
                log("build discarded (unloaded meanwhile)");
                schedule(Job::Destroy(webview, Some(context)));
            }
        }
    }

    /// Aplica janela-mãe e tamanho atuais ao WebView.
    fn layout(&self) {
        if let Ok(s) = self.state.try_borrow() {
            if let Some(wv) = &s.webview {
                let _ = wv.reparent(s.parent.0 as isize);
                let _ = wv.set_bounds(bounds(s.rect));
            }
        }
    }

    fn focus(&self) {
        if let Ok(s) = self.state.try_borrow() {
            if let Some(wv) = &s.webview {
                let _ = wv.focus();
            }
        }
    }
}

impl IInitializeWithFile_Impl for Preview_Impl {
    fn Initialize(&self, pszfilepath: &PCWSTR, _grfmode: u32) -> Result<()> {
        let path = unsafe { pszfilepath.to_string() }.map_err(|_| Error::from(E_INVALIDARG))?;
        log(&format!("Initialize: {path}"));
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
        if s.webview.is_some() {
            schedule(Job::Layout(self.to_object()));
        }
        Ok(())
    }

    fn SetRect(&self, prc: *const RECT) -> Result<()> {
        if prc.is_null() {
            return Err(E_INVALIDARG.into());
        }
        let mut s = self.state.try_borrow_mut().map_err(|_| busy())?;
        s.rect = unsafe { *prc };
        if s.webview.is_some() {
            schedule(Job::Layout(self.to_object()));
        }
        Ok(())
    }

    fn DoPreview(&self) -> Result<()> {
        log("DoPreview");
        if self.state.try_borrow().map_err(|_| busy())?.path.is_none() {
            return Err(E_UNEXPECTED.into());
        }
        schedule(Job::Build(self.to_object()));
        Ok(())
    }

    fn Unload(&self) -> Result<()> {
        log("Unload");
        self.generation.set(self.generation.get().wrapping_add(1));
        let mut s = self.state.try_borrow_mut().map_err(|_| busy())?;
        s.path = None;
        if let Some(webview) = s.webview.take() {
            schedule(Job::Destroy(webview, s.context.take()));
        }
        Ok(())
    }

    fn SetFocus(&self) -> Result<()> {
        schedule(Job::Focus(self.to_object()));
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
