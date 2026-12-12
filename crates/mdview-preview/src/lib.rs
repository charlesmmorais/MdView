//! Manipulador de prévia do MdView para o painel de visualização do Explorer.
//!
//! O Explorer carrega esta DLL no `prevhost.exe` e conversa com ela por COM:
//!
//! ```text
//! DllGetClassObject → Factory::CreateInstance → Preview
//!   IInitializeWith{Stream,Item,File}::Initialize
//!   IPreviewHandler::SetWindow(hwnd, rect) → DoPreview() → SetRect()… → Unload()
//! ```
//!
//! ## Arquitetura: uma thread de interface própria
//!
//! O `prevhost` pode chamar estes métodos de **qualquer thread**, inclusive threads
//! de trabalho sem laço de mensagens, e o Explorer fica bloqueado esperando cada
//! chamada retornar. Criar o WebView2 ali trava ou nunca acontece.
//!
//! Por isso a DLL mantém uma thread de interface própria (STA, com laço de
//! mensagens e uma janela invisível de mensagens). Os métodos COM apenas enviam um
//! pedido ([`Job`]) por um canal, avisam a janela com `PostMessage` e retornam na
//! hora. Os WebViews vivem e morrem nessa thread, na ordem em que os pedidos chegam.
#![cfg(windows)]
#![allow(non_snake_case)]

use mdview_core::{
    Lang, PREVIEW_CLSID_U128, THUMB_CLSID_U128, background, data_dir, open_external,
    protocol::{self, SCHEME, base_url, path_to_url},
    render, system_dark, webview_data_dir,
};
use raw_window_handle::{
    HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    ffi::c_void,
    io::Write as _,
    num::NonZeroIsize,
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};
use windows::Win32::{
    Foundation::{
        CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_INVALIDARG, E_NOTIMPL,
        E_POINTER, E_UNEXPECTED, HINSTANCE, HMODULE, HWND, LPARAM, LRESULT, RECT, S_FALSE, WPARAM,
    },
    System::{
        Com::{
            COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, IClassFactory,
            IClassFactory_Impl, IStream,
        },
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
            CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, IsWindow,
            MSG, PostMessageW, RegisterClassW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE,
            WM_APP, WNDCLASSW,
        },
    },
};
use windows_core::{
    BOOL, Error, GUID, HRESULT, IUnknown, Interface, PCWSTR, Ref, Result, implement, w,
};
use wry::{
    NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

mod thumbnail;

const CLSID_PREVIEW: GUID = GUID::from_u128(PREVIEW_CLSID_U128);
const CLSID_THUMB: GUID = GUID::from_u128(THUMB_CLSID_U128);
const WM_RUN_JOBS: u32 = WM_APP + 0x4D44; // "MD"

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

// ───────────────────────── thread de interface ─────────────────────────

/// O que mostrar: um arquivo no disco (imagens e links relativos funcionam)
/// ou o conteúdo entregue por stream, quando o Explorer não informa o caminho.
#[derive(Clone)]
enum Source {
    File(PathBuf),
    Text(String),
}

/// Pedido para a thread de interface. Janelas viajam como `isize` (HWND não é `Send`).
enum Job {
    Build {
        id: u64,
        parent: isize,
        rect: RECT,
        source: Source,
    },
    Layout {
        id: u64,
        parent: isize,
        rect: RECT,
    },
    Focus {
        id: u64,
    },
    Destroy {
        id: u64,
    },
}

struct Ui {
    jobs: Mutex<mpsc::Sender<Job>>,
    pump: isize,
}

static UI: OnceLock<Option<Ui>> = OnceLock::new();

thread_local! {
    // Somente na thread de interface:
    static INBOX: RefCell<Option<mpsc::Receiver<Job>>> = const { RefCell::new(None) };
    static VIEWS: RefCell<HashMap<u64, (WebView, WebContext)>> = RefCell::new(HashMap::new());
    static CANCELLED: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
}

/// Inicia a thread de interface na primeira vez e devolve o canal para ela.
fn ui() -> Option<&'static Ui> {
    UI.get_or_init(|| {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (ready_tx, ready_rx) = mpsc::channel::<Option<isize>>();
        let spawned = std::thread::Builder::new()
            .name("mdview-preview-ui".into())
            .spawn(move || ui_thread(inbox, ready_tx));
        if let Err(e) = spawned {
            log(&format!("could not start UI thread: {e}"));
            return None;
        }
        match ready_rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Some(pump)) => Some(Ui {
                jobs: Mutex::new(jobs),
                pump,
            }),
            _ => {
                log("UI thread did not start");
                None
            }
        }
    })
    .as_ref()
}

fn send(job: Job) {
    let Some(ui) = ui() else { return };
    let sent = ui
        .jobs
        .lock()
        .map(|tx| tx.send(job).is_ok())
        .unwrap_or(false);
    if !sent {
        return log("UI thread gone");
    }
    let pump = HWND(ui.pump as *mut c_void);
    if let Err(e) = unsafe { PostMessageW(Some(pump), WM_RUN_JOBS, WPARAM(0), LPARAM(0)) } {
        log(&format!("PostMessage failed: {e}"));
    }
}

fn ui_thread(inbox: mpsc::Receiver<Job>, ready: mpsc::Sender<Option<isize>>) {
    install_panic_hook();
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    INBOX.with(|i| *i.borrow_mut() = Some(inbox));
    let pump = create_pump_window();
    let _ = ready.send(pump.map(|h| h.0 as isize));
    if pump.is_none() {
        return;
    }
    log("UI thread ready");
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// Janela invisível (somente mensagens) que recebe os avisos `WM_RUN_JOBS`.
fn create_pump_window() -> Option<HWND> {
    unsafe {
        // Qualquer endereço dentro desta DLL identifica o módulo.
        let proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT = pump_proc;
        let mut module = HMODULE::default();
        let flags =
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        if let Err(e) = GetModuleHandleExW(flags, PCWSTR(proc as *const u16), &mut module) {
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
        CreateWindowExW(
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
        )
        .inspect_err(|e| log(&format!("CreateWindowEx failed: {e}")))
        .ok()
    }
}

unsafe extern "system" fn pump_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_RUN_JOBS {
        run_jobs();
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Executa os pedidos pendentes, em ordem. Pode ser reentrada: a criação do
/// WebView2 processa mensagens enquanto espera.
fn run_jobs() {
    while let Some(job) = INBOX.with(|i| i.borrow().as_ref().and_then(|rx| rx.try_recv().ok())) {
        match job {
            Job::Build {
                id,
                parent,
                rect,
                source,
            } => build(id, parent, rect, source),
            Job::Layout { id, parent, rect } => with_view(id, |wv| {
                let _ = wv.reparent(parent);
                let _ = wv.set_bounds(bounds(rect));
            }),
            Job::Focus { id } => with_view(id, |wv| {
                let _ = wv.focus();
            }),
            Job::Destroy { id } => {
                // Se o WebView ainda está sendo criado, marca para descartar ao terminar.
                match VIEWS.with(|v| v.borrow_mut().remove(&id)) {
                    Some(view) => {
                        drop(view);
                        log(&format!("#{id} destroyed"));
                    }
                    None => {
                        CANCELLED.with(|c| c.borrow_mut().insert(id));
                    }
                }
            }
        }
    }
}

fn with_view(id: u64, f: impl FnOnce(&WebView)) {
    VIEWS.with(|v| {
        if let Some((wv, _)) = v.borrow().get(&id) {
            f(wv);
        }
    });
}

fn build(id: u64, parent: isize, rect: RECT, source: Source) {
    let lang = Lang::detect();
    let (url, home) = match source {
        Source::File(path) => {
            log(&format!("#{id} build: {}", path.display()));
            (path_to_url(&path), None)
        }
        Source::Text(text) => {
            log(&format!("#{id} build: stream ({} bytes)", text.len()));
            (
                format!("{}/", base_url()),
                Some(render::page("", &text, lang, true)),
            )
        }
    };
    let parent_ok = unsafe { IsWindow(Some(HWND(parent as *mut c_void))) }.as_bool();
    log(&format!(
        "#{id} parent={parent:#x} IsWindow={parent_ok} rect={}x{}",
        rect.right - rect.left,
        rect.bottom - rect.top
    ));
    let dir = preview_data_dir();
    log(&format!("#{id} webview data: {dir:?}"));
    let mut context = WebContext::new(dir);
    let result = WebViewBuilder::new_with_web_context(&mut context)
        .with_bounds(bounds(rect))
        .with_background_color(background(system_dark()))
        .with_custom_protocol(SCHEME.into(), move |_, req| {
            protocol::serve(
                req.uri().path(),
                None,
                lang,
                protocol::Mode::Preview,
                home.as_deref(),
            )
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
        .build_as_child(&Parent(HWND(parent as *mut c_void)));

    match result {
        Err(e) => log(&format!("#{id} build failed: {e}")),
        Ok(webview) => {
            if CANCELLED.with(|c| c.borrow_mut().remove(&id)) {
                log(&format!("#{id} build discarded (unloaded meanwhile)"));
                drop(webview);
            } else {
                VIEWS.with(|v| v.borrow_mut().insert(id, (webview, context)));
                log(&format!("#{id} build ok"));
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

// ───────────────────────── objeto COM ─────────────────────────

#[derive(Default)]
struct State {
    parent: isize,
    rect: RECT,
    source: Option<Source>,
    site: Option<IUnknown>,
    shown: bool,
}

#[implement(
    IPreviewHandler,
    IInitializeWithFile,
    IInitializeWithItem,
    IInitializeWithStream,
    IObjectWithSite,
    IOleWindow
)]
struct Preview {
    id: u64,
    state: Mutex<State>,
}

impl Preview {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            state: Mutex::default(),
        }
    }

    fn state(&self) -> Result<std::sync::MutexGuard<'_, State>> {
        self.state.lock().map_err(|_| Error::from(E_UNEXPECTED))
    }

    fn set_source(&self, source: Source) -> Result<()> {
        self.state()?.source = Some(source);
        Ok(())
    }
}

impl IInitializeWithFile_Impl for Preview_Impl {
    fn Initialize(&self, pszfilepath: &PCWSTR, _grfmode: u32) -> Result<()> {
        let path = unsafe { pszfilepath.to_string() }.map_err(|_| Error::from(E_INVALIDARG))?;
        log(&format!("#{} InitializeWithFile: {path}", self.id));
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
        log(&format!("#{} InitializeWithItem: {path}", self.id));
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
                log(&format!(
                    "#{} InitializeWithStream: read error {hr:?}",
                    self.id
                ));
                return Err(hr.into());
            }
            bytes.extend_from_slice(&buf[..read as usize]);
            if read == 0 || bytes.len() > LIMIT {
                break;
            }
        }
        log(&format!(
            "#{} InitializeWithStream: {} bytes",
            self.id,
            bytes.len()
        ));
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
        let mut s = self.state()?;
        s.parent = hwnd.0 as isize;
        s.rect = unsafe { *prc };
        if s.shown {
            send(Job::Layout {
                id: self.id,
                parent: s.parent,
                rect: s.rect,
            });
        }
        Ok(())
    }

    fn SetRect(&self, prc: *const RECT) -> Result<()> {
        if prc.is_null() {
            return Err(E_INVALIDARG.into());
        }
        let mut s = self.state()?;
        s.rect = unsafe { *prc };
        if s.shown {
            send(Job::Layout {
                id: self.id,
                parent: s.parent,
                rect: s.rect,
            });
        }
        Ok(())
    }

    fn DoPreview(&self) -> Result<()> {
        let mut s = self.state()?;
        log(&format!("#{} DoPreview", self.id));
        if s.shown {
            return Ok(());
        }
        let source = s.source.clone().ok_or_else(|| Error::from(E_UNEXPECTED))?;
        if s.parent == 0 {
            return Err(E_UNEXPECTED.into());
        }
        s.shown = true;
        send(Job::Build {
            id: self.id,
            parent: s.parent,
            rect: s.rect,
            source,
        });
        Ok(())
    }

    fn Unload(&self) -> Result<()> {
        let mut s = self.state()?;
        log(&format!("#{} Unload", self.id));
        s.source = None;
        if std::mem::take(&mut s.shown) {
            send(Job::Destroy { id: self.id });
        }
        Ok(())
    }

    fn SetFocus(&self) -> Result<()> {
        send(Job::Focus { id: self.id });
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

    fn TranslateAccelerator(
        &self,
        pmsg: *const windows::Win32::UI::WindowsAndMessaging::MSG,
    ) -> Result<()> {
        // Repassa atalhos ao Explorer (ex.: Tab para sair do painel).
        let frame = self.state().ok().and_then(|s| {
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
        self.state()?.site = punksite.cloned();
        Ok(())
    }

    fn GetSite(&self, riid: *const GUID, ppvsite: *mut *mut c_void) -> Result<()> {
        if ppvsite.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *ppvsite = std::ptr::null_mut() };
        let s = self.state()?;
        match &s.site {
            Some(site) => unsafe { site.query(riid, ppvsite).ok() },
            None => Err(E_FAIL.into()),
        }
    }
}

impl IOleWindow_Impl for Preview_Impl {
    fn GetWindow(&self) -> Result<HWND> {
        Ok(HWND(self.state()?.parent as *mut c_void))
    }

    fn ContextSensitiveHelp(&self, _fentermode: BOOL) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}

// ───────────────────────── fábrica e exportações ─────────────────────────

/// Que objeto a fábrica cria: a prévia do painel ou a miniatura.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Preview,
    Thumbnail,
}

#[implement(IClassFactory)]
struct Factory(Kind);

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
        let unknown: IUnknown = match self.0 {
            Kind::Preview => {
                let preview = Preview::new();
                log(&format!("#{} CreateInstance", preview.id));
                preview.into()
            }
            Kind::Thumbnail => thumbnail::Thumbnail::default().into(),
        };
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
    let kind = match unsafe { *rclsid } {
        CLSID_PREVIEW => Kind::Preview,
        CLSID_THUMB => Kind::Thumbnail,
        _ => return CLASS_E_CLASSNOTAVAILABLE,
    };
    if kind == Kind::Preview {
        log("DllGetClassObject");
    }
    let factory: IClassFactory = Factory(kind).into();
    unsafe { factory.query(riid, ppv) }
}

/// A DLL permanece carregada: a thread de interface e o WebView2 vivem no processo
/// (e as fontes das miniaturas ficam em cache).
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}
