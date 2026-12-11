// Sem janela de console no executável final do Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! MdView — visualizador de Markdown leve para Windows.
//!
//!   mdview arquivo.md      abre o arquivo
//!   mdview --register      integra ao Explorer (duplo clique em .md)
//!   mdview --unregister    remove a integração

#[cfg(windows)]
mod register;
mod render;

use std::{
    borrow::Cow,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, SystemTime},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Theme, WindowBuilder},
};
use wry::{
    DragDropEvent, NewWindowResponse, WebViewBuilder,
    http::{Request, Response, header::CONTENT_TYPE},
};

const APP: &str = "MdView";
const SCHEME: &str = "mdv";
/// Página local, sem scripts da página; imagens/estilos locais e remotos permitidos.
const CSP: &str = "default-src 'none'; img-src * data: blob:; media-src *; \
                   style-src 'unsafe-inline' *; font-src * data:";

/// Atalhos (scripts de inicialização não são bloqueados pelo CSP da página).
const INIT_JS: &str = r#"
addEventListener('keydown', e => {
  if (e.key === 'Escape' || (e.ctrlKey && e.key.toLowerCase() === 'w')) {
    e.preventDefault(); window.ipc.postMessage('close');
  }
});"#;

enum UserEvent {
    Open(PathBuf),
    Reload,
    Title(String),
    Close,
}

type Shared<T> = Arc<Mutex<T>>;

fn main() -> wry::Result<()> {
    let arg = std::env::args_os().nth(1);
    let home: Shared<String> = Arc::new(Mutex::new(welcome()));
    let current: Shared<Option<PathBuf>> = Arc::new(Mutex::new(None));

    match arg.as_ref().and_then(|a| a.to_str()) {
        Some("--register") => *home.lock().unwrap() = do_register(true),
        Some("--unregister") => *home.lock().unwrap() = do_register(false),
        Some(_) => {
            let p = PathBuf::from(arg.unwrap());
            match fs::canonicalize(&p) {
                Ok(p) => *current.lock().unwrap() = Some(p),
                Err(e) => {
                    *home.lock().unwrap() = render::message(
                        APP,
                        &format!(
                            "<h1>Não foi possível abrir</h1><p><code>{}</code></p><p>{}</p>",
                            render::escape(&p.to_string_lossy()),
                            render::escape(&e.to_string())
                        ),
                    )
                }
            }
        }
        None => {}
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let start = current.lock().unwrap().clone();
    let window = WindowBuilder::new()
        .with_title(
            start
                .as_deref()
                .map(title_for)
                .unwrap_or_else(|| APP.into()),
        )
        .with_inner_size(LogicalSize::new(960.0, 1000.0))
        .with_min_inner_size(LogicalSize::new(360.0, 240.0))
        .build(&event_loop)
        .expect("falha ao criar janela");

    #[cfg(windows)]
    {
        use tao::{platform::windows::IconExtWindows, window::Icon};
        window.set_window_icon(Icon::from_resource(1, None).ok());
    }

    let bg = match window.theme() {
        Theme::Dark => (13, 17, 23, 255),
        _ => (255, 255, 255, 255),
    };

    let builder = WebViewBuilder::new()
        .with_background_color(bg)
        .with_initialization_script(INIT_JS)
        .with_custom_protocol(SCHEME.into(), {
            let home = home.clone();
            move |_, req| serve(&req, &home)
        })
        .with_navigation_handler({
            let current = current.clone();
            let proxy = proxy.clone();
            move |url| on_navigate(&url, &current, &proxy)
        })
        .with_new_window_req_handler(|url, _| {
            open_external(&url);
            NewWindowResponse::Deny
        })
        .with_drag_drop_handler({
            let proxy = proxy.clone();
            move |ev| {
                if let DragDropEvent::Drop { paths, .. } = ev {
                    if let Some(p) = paths.into_iter().find(|p| is_markdown(p)) {
                        let _ = proxy.send_event(UserEvent::Open(p));
                    }
                }
                true // nunca deixa o WebView navegar para o arquivo solto
            }
        })
        .with_ipc_handler({
            let proxy = proxy.clone();
            move |req: Request<String>| {
                if req.body() == "close" {
                    let _ = proxy.send_event(UserEvent::Close);
                }
            }
        })
        .with_url(
            start
                .as_deref()
                .map(path_to_url)
                .unwrap_or_else(|| format!("{}/", base_url())),
        );

    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window)?;
    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().unwrap())?
    };

    spawn_watcher(current.clone(), proxy);

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
            | Event::UserEvent(UserEvent::Close) => *flow = ControlFlow::Exit,
            Event::UserEvent(UserEvent::Reload) => {
                let _ = webview.reload();
            }
            Event::UserEvent(UserEvent::Title(t)) => window.set_title(&t),
            Event::UserEvent(UserEvent::Open(p)) => {
                let p = fs::canonicalize(&p).unwrap_or(p);
                window.set_title(&title_for(&p));
                let _ = webview.load_url(&path_to_url(&p));
                *current.lock().unwrap() = Some(p);
            }
            _ => {}
        }
    });
}

// ───────────────────────── protocolo mdv:// ─────────────────────────

fn serve(req: &Request<Vec<u8>>, home: &Shared<String>) -> Response<Cow<'static, [u8]>> {
    let path = req.uri().path();
    if path == "/" {
        return html(home.lock().unwrap().clone());
    }
    let file = url_to_path(path);
    if is_markdown(&file) {
        return match fs::read(&file) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let text = text.strip_prefix('\u{feff}').unwrap_or(&text); // BOM
                html(render::page(&file_name(&file), text))
            }
            Err(e) => html(render::message(
                APP,
                &format!(
                    "<h1>Arquivo indisponível</h1><p><code>{}</code></p><p>{}</p>",
                    render::escape(&file.to_string_lossy()),
                    render::escape(&e.to_string())
                ),
            )),
        };
    }
    match fs::read(&file) {
        Ok(bytes) => respond(200, mime(&file), bytes),
        Err(_) => respond(404, "text/plain", b"404".to_vec()),
    }
}

fn html(s: String) -> Response<Cow<'static, [u8]>> {
    respond(200, "text/html; charset=utf-8", s.into_bytes())
}

fn respond(status: u16, ctype: &str, body: Vec<u8>) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, ctype)
        .header("Content-Security-Policy", CSP)
        .header("Cache-Control", "no-store")
        .body(Cow::Owned(body))
        .unwrap()
}

fn on_navigate(
    url: &str,
    current: &Shared<Option<PathBuf>>,
    proxy: &EventLoopProxy<UserEvent>,
) -> bool {
    if let Some(rest) = url.strip_prefix(base_url()) {
        let path = rest.split(['#', '?']).next().unwrap_or("/");
        if path != "/" {
            let p = url_to_path(path);
            if is_markdown(&p) {
                let _ = proxy.send_event(UserEvent::Title(title_for(&p)));
                *current.lock().unwrap() = Some(p);
            }
        }
        return true;
    }
    if url.starts_with("about:") || url.starts_with("data:") {
        return true;
    }
    open_external(url);
    false
}

// ───────────────────────── recarga automática ─────────────────────────

fn spawn_watcher(current: Shared<Option<PathBuf>>, proxy: EventLoopProxy<UserEvent>) {
    thread::spawn(move || {
        let mut last: Option<(PathBuf, SystemTime)> = None;
        loop {
            thread::sleep(Duration::from_millis(400));
            let Some(p) = current.lock().unwrap().clone() else {
                continue;
            };
            let Ok(m) = fs::metadata(&p).and_then(|m| m.modified()) else {
                continue;
            };
            if let Some((lp, lm)) = &last {
                if *lp == p && *lm != m && proxy.send_event(UserEvent::Reload).is_err() {
                    return; // janela fechada
                }
            }
            last = Some((p, m));
        }
    });
}

// ───────────────────────── utilidades ─────────────────────────

fn base_url() -> &'static str {
    if cfg!(any(windows, target_os = "android")) {
        "http://mdv.localhost"
    } else {
        "mdv://localhost"
    }
}

/// `C:\Docs\Meu arquivo.md` → `http://mdv.localhost/C:/Docs/Meu%20arquivo.md`
fn path_to_url(p: &Path) -> String {
    let s = p.to_string_lossy();
    let s = s.strip_prefix(r"\\?\").unwrap_or(&s).replace('\\', "/");
    let mut out = String::from(base_url());
    if !s.starts_with('/') {
        out.push('/');
    }
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/:".contains(&b) {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn url_to_path(url_path: &str) -> PathBuf {
    let bytes = url_path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&url_path[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let s = String::from_utf8_lossy(&out).into_owned();
    // No Windows o caminho vem como "/C:/..." (ou "//servidor/..." para UNC).
    if cfg!(windows) {
        PathBuf::from(s.strip_prefix('/').unwrap_or(&s))
    } else {
        PathBuf::from(s)
    }
}

fn is_markdown(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "md" | "markdown" | "mdown" | "mkd" | "mdx"
            )
        })
        .unwrap_or(false)
}

fn mime(p: &Path) -> &'static str {
    match p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("bmp") => "image/bmp",
        Some("ico") => "image/x-icon",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mp3") => "audio/mpeg",
        Some("css") => "text/css",
        Some("txt") => "text/plain; charset=utf-8",
        Some("pdf") => "application/pdf",
        _ => "application/octet-stream",
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn title_for(p: &Path) -> String {
    format!("{} — {APP}", file_name(p))
}

fn open_external(url: &str) {
    #[cfg(windows)]
    let cmd = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let cmd = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = std::process::Command::new("xdg-open").arg(url).spawn();
    let _ = cmd;
}

fn welcome() -> String {
    render::message(
        APP,
        "<h1>MdView</h1>\
         <p>Arraste um arquivo <code>.md</code> para esta janela.</p>\
         <p>Para abrir arquivos Markdown com duplo clique no Explorer, execute uma vez:<br>\
         <code>mdview.exe --register</code></p>",
    )
}

#[cfg(windows)]
fn do_register(on: bool) -> String {
    let r = if on {
        register::register()
    } else {
        register::unregister()
    };
    let body = match (on, r) {
        (true, Ok(())) => "<h1>✓ Integrado ao Explorer</h1>\
            <p>Arquivos <code>.md</code> agora mostram o MdView em <b>Abrir com</b>.</p>\
            <p>Se outro programa já era o padrão, clique com o botão direito num <code>.md</code> → \
            <b>Abrir com → Escolher outro aplicativo → MdView → Sempre</b>.</p>".to_string(),
        (false, Ok(())) => "<h1>Integração removida</h1><p>O MdView não está mais associado a <code>.md</code>.</p>".to_string(),
        (_, Err(e)) => format!("<h1>Falhou</h1><p>{}</p>", render::escape(&e.to_string())),
    };
    render::message(APP, &body)
}

#[cfg(not(windows))]
fn do_register(_: bool) -> String {
    render::message(
        APP,
        "<h1>Somente no Windows</h1><p>A integração com o Explorer só existe no Windows.</p>",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_ida_e_volta() {
        let p = if cfg!(windows) {
            r"C:\Docs\Meu arquivo #1 ção.md"
        } else {
            "/docs/Meu arquivo #1 ção.md"
        };
        let url = path_to_url(Path::new(p));
        assert!(!url.contains(' ') && !url.contains('#'));
        let path = url.strip_prefix(base_url()).unwrap();
        let back = url_to_path(path);
        assert_eq!(
            back.to_string_lossy().replace('\\', "/"),
            p.replace('\\', "/")
        );
    }
}
