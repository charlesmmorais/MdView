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
//! real roda logo depois, quando uma janela de mensagens própria da DLL (invisível,
//! na mesma thread STA do `prevhost`) recebe o aviso `WM_RUN_JOBS`.
#![cfg(windows)]
#![allow(non_snake_case)]

use mdview_core::{
    Lang, PREVIEW_CLSID_U128, background, data_dir, open_external,
    protocol::{self, SCHEME, base_url, path_to_url},
    render, system_dark, webview_data_dir,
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
        E_POINTER, E_UNEXPECTED, HINSTANCE, HMODULE, HWND, LPARAM, LRESULT, RECT, S_FALSE, WPARAM,
    },
    System::{
        Com::{CoTaskMemFree, IClassFactory, IClassFactory_Impl, IStream},
        LibraryLoader::{
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            GetModuleHandleExW,
        },
        Ole::{IObjectWithSite, IObjectWithSite_Impl, IOleWindow, IOleWindow_Impl},
        Threading::GetCurrentThreadId,
    },
    UI::{
        Input::KeyboardAndMouse::GetFocus,
        Shell::{
            IInitializeWithItem, IInitializeWithItem_Impl, IPreviewHandler, IPreviewHandler_Impl,
            IPreviewHandlerFrame, IShellItem,
            PropertiesSystem::{
                IInitializeWithFile, IInitializeWithFile_Impl, IInitializeWithStream,
                IInitializeWithStream_Impl,
            },
            SIGDN_FILESYSPATH,
        },
        WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, HWND_MESSAGE, KillTimer, MSG, PostMessageW,
            RegisterClassW, SetTimer, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_TIMER, WNDCLASSW,
        },
    },
};
use windows_core::{
    BOOL, ComObject, Error, GUID, HRESULT, IUnknown, IUnknownImpl, Interface, PCWSTR, Ref, Result,
    implement, w,
};
use wry::{
    NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

const CLSID_PREVIEW: GUID = GUID::from_u128(PREVIEW_CLSID_U128);

// ───────────────────────── diagnóstico ─────────────────────────

/// Registro em `preview.log` (limitado a ~256 KB). Tenta, em ordem:
/// `%LOCALAPPDATA%\MdView`, `%USERPROFILE%\AppData\LocalLow\MdView` (processo de
/// baixa integridade) e `%TEMP%`.
fn log(msg: &str) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or_default();
    let line = format!(
        "[{secs:.3}] pid={} tid={} {msg}",
        std::process::id(),
        unsafe { GetCurrentThreadId() }
    );
    let low =
        std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(r"AppData\LocalLow\MdView"));
    for dir in [data_dir(), low, Some(std::env::temp_dir())]
        .into_iter()
        .flatten()
    {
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
            if writeln!(f, "{line}").is_ok() {
                return;
            }
        }
    }
}

/// Registra no log qualquer pânico (o processo é encerrado logo depois).
fn install_panic_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| std::panic::set_hook(Box::new(|info| log(&format!("PANIC: {info}")))));
}

// ───────────────────────── fila de trabalho adiado ─────────────────────────

enum Job {
    Build(ComObject<Preview>),
    Layout(ComObject<Preview>),
    Focus(ComObject<Preview>),
    Destroy(WebView, Option<WebContext>),
}

const WM_RUN_JOBS: u32 = WM_APP + 0x4D44; // "MD"
const TIMER_ID: usize = 0x4D44;

thread_local! {
    static JOBS: RefCell<VecDeque<Job>> = const { RefCell::new(VecDeque::new()) };
    static PUMP: Cell<HWND> = Cell::new(HWND::default());
}

fn schedule(job: Job) {
    JOBS.with(|q| q.borrow_mut().push_back(job));
    match pump_window() {
        Some(hwnd) => {
            if let Err(e) = unsafe { PostMessageW(Some(hwnd), WM_RUN_JOBS, WPARAM(0), LPARAM(0)) } {
                log(&format!("PostMessage failed: {e}"));
            }
            // Reforço: um temporizador da janela, caso o aviso não seja entregue.
            unsafe { SetTimer(Some(hwnd), TIMER_ID, 150, None) };
        }
        None => log("no pump window"),
    }
}

/// Janela invisível (somente mensagens) desta thread, criada na primeira vez.
fn pump_window() -> Option<HWND> {
    let existing = PUMP.with(Cell::get);
    if !existing.is_invalid() {
        return Some(existing);
    }
    unsafe {
        let mut module = HMODULE::default();
        // Qualquer endereço dentro desta DLL identifica o módulo.
        let proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT = pump_proc;
        let address = proc as *const u16;
        let flags =
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        if let Err(e) = GetModuleHandleExW(flags, PCWSTR(address), &mut module) {
            log(&format!("GetModuleHandleEx failed: {e}"));
            return None;
        }
        let instance = HINSTANCE(module.0);
        let class = w!("MdViewPreviewPump");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(pump_proc),
            hInstance: instance,
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&wc); // 0 se a classe já existe: tudo bem
        let created = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            w!("MdView"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance),
            None,
        );
        match created {
            Ok(hwnd) => {
                PUMP.with(|p| p.set(hwnd));
                log("pump window created");
                Some(hwnd)
            }
            Err(e) => {
                log(&format!("CreateWindowEx failed: {e}"));
                None
            }
        }
    }
}

unsafe extern "system" fn pump_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_RUN_JOBS || (msg == WM_TIMER && wparam.0 == TIMER_ID) {
        if msg == WM_TIMER {
            let _ = unsafe { KillTimer(Some(hwnd), TIMER_ID) };
        }
        let pending = JOBS.with(|q| q.borrow().len());
        if pending > 0 {
            log(&format!(
                "run jobs ({pending}) via {}",
                if msg == WM_TIMER { "timer" } else { "message" }
            ));
            run_jobs();
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn run_jobs() {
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

/// Pasta de dados do WebView2 em que este processo consegue gravar. O `prevhost`
/// pode rodar em baixa integridade, que só grava em `LocalLow`.
fn preview_data_dir() -> Option<PathBuf> {
    let low = std::env::var_os("USERPROFILE")
        .map(|h| PathBuf::from(h).join(r"AppData\LocalLow\MdView\WebView2\Preview"));
    [webview_data_dir("Preview"), low]
        .into_iter()
        .flatten()
        .find(|dir| {
            let probe = dir.join(".probe");
            std::fs::create_dir_all(dir).is_ok()
                && std::fs::write(&probe, b"ok").is_ok()
                && std::fs::remove_file(&probe).is_ok()
        })
}

// ───────────────────────── objeto de prévia ─────────────────────────

#[derive(Default)]
struct State {
    parent: HWND,
    rect: RECT,
    source: Option<Source>,
    site: Option<IUnknown>,
    webview: Option<WebView>,
    context: Option<WebContext>,
}

/// O que mostrar: um arquivo no disco (imagens e links relativos funcionam)
/// ou o conteúdo entregue por stream, quando o Explorer não informa o caminho.
#[derive(Clone)]
enum Source {
    File(PathBuf),
    Text(String),
}

#[implement(
    IPreviewHandler,
    IInitializeWithFile,
    IInitializeWithItem,
    IInitializeWithStream,
    IObjectWithSite,
    IOleWindow
)]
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
            return log("build skipped: already building");
        }
        let generation = self.generation.get();
        let (parent, rect, source) = match self.state.try_borrow() {
            Ok(s) if s.webview.is_some() => return log("build skipped: already built"),
            Ok(s) if s.parent.is_invalid() => return log("build skipped: no parent window"),
            Ok(s) => match &s.source {
                Some(source) => (s.parent, s.rect, source.clone()),
                None => return log("build skipped: no source (unloaded)"),
            },
            Err(_) => return log("build skipped: state busy"),
        };
        log(&format!(
            "build: parent={:?} rect={}x{}",
            parent.0,
            rect.right - rect.left,
            rect.bottom - rect.top
        ));

        self.building.set(true);
        let lang = Lang::detect();
        let (url, home) = match source {
            Source::File(path) => {
                log(&format!("build start: {}", path.display()));
                (path_to_url(&path), None)
            }
            Source::Text(text) => {
                log(&format!("build start: stream ({} bytes)", text.len()));
                (
                    format!("{}/", base_url()),
                    Some(render::page("", &text, lang, true)),
                )
            }
        };
        let data_dir = preview_data_dir();
        log(&format!("webview data: {data_dir:?}"));
        let mut context = WebContext::new(data_dir);
        let result = WebViewBuilder::new_with_web_context(&mut context)
            .with_bounds(bounds(rect))
            .with_background_color(background(system_dark()))
            .with_custom_protocol(SCHEME.into(), move |_, req| {
                protocol::serve(req.uri().path(), lang, true, home.as_deref())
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
            .with_url(url)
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
            Ok(mut s) if !stale && s.source.is_some() => {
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

impl Preview {
    fn set_source(&self, source: Source) -> Result<()> {
        self.state.try_borrow_mut().map_err(|_| busy())?.source = Some(source);
        Ok(())
    }
}

impl IInitializeWithFile_Impl for Preview_Impl {
    fn Initialize(&self, pszfilepath: &PCWSTR, _grfmode: u32) -> Result<()> {
        let path = unsafe { pszfilepath.to_string() }.map_err(|_| Error::from(E_INVALIDARG))?;
        log(&format!("InitializeWithFile: {path}"));
        self.set_source(Source::File(PathBuf::from(path)))
    }
}

impl IInitializeWithItem_Impl for Preview_Impl {
    fn Initialize(&self, psi: Ref<IShellItem>, _grfmode: u32) -> Result<()> {
        let item = psi.ok()?;
        let pwstr = unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }?;
        let path = unsafe { pwstr.to_string() };
        unsafe { CoTaskMemFree(Some(pwstr.0 as *const c_void)) };
        let path = path.map_err(|_| Error::from(E_INVALIDARG))?;
        log(&format!("InitializeWithItem: {path}"));
        self.set_source(Source::File(PathBuf::from(path)))
    }
}

impl IInitializeWithStream_Impl for Preview_Impl {
    fn Initialize(&self, pstream: Ref<IStream>, _grfmode: u32) -> Result<()> {
        const LIMIT: usize = 16 * 1024 * 1024;
        let stream = pstream.ok()?;
        let mut bytes = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            let hr =
                unsafe { stream.Read(buf.as_mut_ptr().cast(), buf.len() as u32, Some(&mut read)) };
            if hr.is_err() {
                log(&format!("InitializeWithStream: read error {hr:?}"));
                return Err(hr.into());
            }
            bytes.extend_from_slice(&buf[..read as usize]);
            if read == 0 || bytes.len() > LIMIT {
                break;
            }
        }
        log(&format!("InitializeWithStream: {} bytes", bytes.len()));
        let text = String::from_utf8_lossy(&bytes);
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned();
        self.set_source(Source::Text(text))
    }
}

impl IPreviewHandler_Impl for Preview_Impl {
    fn SetWindow(&self, hwnd: HWND, prc: *const RECT) -> Result<()> {
        if prc.is_null() {
            return Err(E_INVALIDARG.into());
        }
        log("SetWindow");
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
        if self.state.try_borrow().is_ok_and(|s| s.webview.is_some()) {
            return Ok(());
        }
        if self
            .state
            .try_borrow()
            .map_err(|_| busy())?
            .source
            .is_none()
        {
            return Err(E_UNEXPECTED.into());
        }
        schedule(Job::Build(self.to_object()));
        Ok(())
    }

    fn Unload(&self) -> Result<()> {
        log("Unload");
        self.generation.set(self.generation.get().wrapping_add(1));
        let mut s = self.state.try_borrow_mut().map_err(|_| busy())?;
        s.source = None;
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
        log("CreateInstance");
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
    install_panic_hook();
    log("DllGetClassObject");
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
