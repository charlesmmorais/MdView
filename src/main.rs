// Sem janela de console no executável final do Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! MdView — visualizador de Markdown leve para Windows.
//!
//!   mdview arquivo.md      abre o arquivo
//!   mdview --register      integra ao Explorer (duplo clique e painel de visualização)
//!   mdview --unregister    remove a integração
//!
//! Com `--silent`, `--register` e `--unregister` não abrem janela (uso pelo instalador);
//! o código de saída indica sucesso (0) ou falha (1).

#[cfg(windows)]
mod register;

use mdview_core::{
    APP, Lang, background, open_external,
    protocol::{self, SCHEME, base_url, error_page, file_name, is_markdown, path_to_url},
    render,
};
use std::{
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
use wry::{DragDropEvent, NewWindowResponse, WebContext, WebViewBuilder, http::Request};

/// Atalhos (scripts de inicialização não são bloqueados pelo CSP da página).
const INIT_JS: &str = r#"
addEventListener('keydown', e => {
  if (e.key === 'Escape' || (e.ctrlKey && e.key.toLowerCase() === 'w')) {
    e.preventDefault(); window.ipc.postMessage('close');
  }
});"#;

/// Links internos da tela inicial (tratados aqui, sem scripts na página).
const ACTION_OPEN: &str = "/__mdview/open";
const ACTION_INTEGRATE: &str = "/__mdview/integrate";

enum UserEvent {
    Open(PathBuf),
    OpenDialog,
    Integrate,
    Reload,
    Title(String),
    Close,
}

type Shared<T> = Arc<Mutex<T>>;

fn main() -> wry::Result<()> {
    let lang = Lang::detect();
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let silent = args.iter().any(|a| a == "--silent");
    let arg = args.into_iter().find(|a| a != "--silent");
    let home: Shared<String> = Arc::new(Mutex::new(welcome(lang)));
    let current: Shared<Option<PathBuf>> = Arc::new(Mutex::new(None));

    match arg.as_ref().and_then(|a| a.to_str()) {
        Some(flag @ ("--register" | "--unregister")) => {
            let (ok, page) = do_register(flag == "--register", lang);
            if silent {
                std::process::exit(if ok { 0 } else { 1 });
            }
            *home.lock().unwrap() = page;
        }
        Some(_) => {
            let p = PathBuf::from(arg.unwrap());
            match fs::canonicalize(&p) {
                Ok(p) => *current.lock().unwrap() = Some(p),
                Err(e) => *home.lock().unwrap() = error_page(lang.t().cannot_open, &p, &e, lang),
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
        .expect("window");

    #[cfg(windows)]
    {
        use tao::{platform::windows::IconExtWindows, window::Icon};
        window.set_window_icon(Icon::from_resource(1, None).ok());
    }

    let mut context = WebContext::new(mdview_core::webview_data_dir("App"));
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_background_color(background(window.theme() == Theme::Dark))
        .with_initialization_script(INIT_JS)
        .with_custom_protocol(SCHEME.into(), {
            let home = home.clone();
            move |_, req| {
                let page = home.lock().unwrap().clone();
                protocol::serve(req.uri().path(), lang, false, Some(&page))
            }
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
        let _ = &context; // mantém o contexto do WebView vivo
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
            Event::UserEvent(UserEvent::OpenDialog) => {
                if let Some(p) = pick_file(lang) {
                    let p = fs::canonicalize(&p).unwrap_or(p);
                    window.set_title(&title_for(&p));
                    let _ = webview.load_url(&path_to_url(&p));
                    *current.lock().unwrap() = Some(p);
                }
            }
            Event::UserEvent(UserEvent::Integrate) => {
                let (_, page) = do_register(true, lang);
                *home.lock().unwrap() = page;
                let _ = webview.load_url(&format!("{}/", base_url()));
            }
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

fn on_navigate(
    url: &str,
    current: &Shared<Option<PathBuf>>,
    proxy: &EventLoopProxy<UserEvent>,
) -> bool {
    let action = url
        .strip_prefix(base_url())
        .map(|p| p.split(['#', '?']).next().unwrap_or(p));
    match action {
        Some(ACTION_OPEN) => return proxy.send_event(UserEvent::OpenDialog).is_err(),
        Some(ACTION_INTEGRATE) => return proxy.send_event(UserEvent::Integrate).is_err(),
        _ => {}
    }
    if protocol::is_internal(url) {
        if let Some(p) = protocol::path_of(url).filter(|p| is_markdown(p)) {
            let _ = proxy.send_event(UserEvent::Title(title_for(&p)));
            *current.lock().unwrap() = Some(p);
        }
        return true;
    }
    open_external(url);
    false
}

/// Recarrega a página quando o arquivo aberto é salvo.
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

/// Tela inicial: botão de abrir (Windows) e, se ainda não integrado, botão de integrar.
fn welcome(lang: Lang) -> String {
    #[cfg(windows)]
    {
        let open = format!("{}{ACTION_OPEN}", base_url());
        let integrate = format!("{}{ACTION_INTEGRATE}", base_url());
        render::welcome(
            lang,
            Some(&open),
            (!register::is_registered()).then_some(integrate.as_str()),
        )
    }
    #[cfg(not(windows))]
    render::welcome(lang, None, None)
}

/// Janela padrão do sistema para escolher um arquivo Markdown.
fn pick_file(lang: Lang) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let t = lang.t();
        rfd::FileDialog::new()
            .set_title(t.open_dialog_title)
            .add_filter(t.markdown_files, &["md", "markdown", "mdown", "mkd", "mdx"])
            .pick_file()
    }
    #[cfg(not(windows))]
    {
        let _ = lang;
        None
    }
}

fn title_for(p: &Path) -> String {
    format!("{} — {APP}", file_name(p))
}

#[cfg(windows)]
fn do_register(on: bool, lang: Lang) -> (bool, String) {
    let t = lang.t();
    let result = if on {
        register::register(lang)
    } else {
        register::unregister().map(|_| false)
    };
    let ok = result.is_ok();
    let body = match (on, result) {
        (true, Ok(preview)) => format!(
            "<h1>{}</h1>{}{}<p><a class=\"button primary\" href=\"{}{ACTION_OPEN}\">{}</a></p>",
            t.registered_title,
            t.registered_html,
            if preview {
                t.preview_on_html
            } else {
                t.preview_missing_html
            },
            base_url(),
            t.open_button
        ),
        (false, Ok(_)) => format!("<h1>{}</h1>{}", t.unregistered_title, t.unregistered_html),
        (_, Err(e)) => format!(
            "<h1>{}</h1><p>{}</p>",
            t.failed,
            render::escape(&e.to_string())
        ),
    };
    (ok, render::message(APP, &body, lang))
}

#[cfg(not(windows))]
fn do_register(_: bool, lang: Lang) -> (bool, String) {
    (
        false,
        render::message(APP, lang.t().windows_only_html, lang),
    )
}
