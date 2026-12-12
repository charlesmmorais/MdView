// Sem janela de console no executável final do Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! MdView — visualizador de Markdown leve para Windows.
//!
//!   mdview arquivo.md      abre o arquivo
//!   mdview --register      integra ao Explorer (duplo clique e painel de visualização)
//!   mdview --unregister    remove a integração
//!
//!   mdview --enable-search   faz a busca do Windows indexar o conteúdo dos .md (pede administrador)
//!   mdview --disable-search  desfaz o anterior
//!
//! Com `--silent`, esses comandos não abrem janela (uso pelo instalador);
//! o código de saída indica sucesso (0) ou falha (1).

#[cfg(windows)]
mod pdf;
#[cfg(windows)]
mod register;

use mdview_core::{
    APP, Lang, background, open_external,
    protocol::{self, Mode, SCHEME, base_url, error_page, file_name, is_markdown, path_to_url},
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
/// É o único script que roda, e vem do próprio MdView, nunca do documento.
///   Esc / Ctrl+W  fechar (Esc no campo de busca: limpa ou sai do campo)
///   Ctrl+F        ir para a busca          F3 / Shift+F3   próximo / anterior
const INIT_JS: &str = r#"
addEventListener('keydown', e => {
  const find = document.getElementById('mdv-find');
  const key = e.key.toLowerCase();
  if (e.ctrlKey && key === 'f' && find) {
    e.preventDefault(); find.focus(); find.select(); return;
  }
  if (e.key === 'F3') {
    const link = document.querySelector(e.shiftKey ? 'a.find-prev' : 'a.find-next');
    if (link) { e.preventDefault(); link.click(); }
    return;
  }
  if (e.key === 'Escape' && find && document.activeElement === find) {
    e.preventDefault();
    if (find.value) { const clear = document.querySelector('a.find-clear'); if (clear) clear.click(); else find.value = ''; }
    else find.blur();
    return;
  }
  if (e.key === 'Escape' || (e.ctrlKey && key === 'w')) {
    e.preventDefault(); window.ipc.postMessage('close');
  }
});"#;

/// Links internos da tela inicial (tratados aqui, sem scripts na página).
const ACTION_OPEN: &str = "/__mdview/open";
const ACTION_INTEGRATE: &str = "/__mdview/integrate";
const ACTION_SEARCH: &str = "/__mdview/search";

enum UserEvent {
    Open(PathBuf),
    OpenDialog,
    Integrate,
    EnableSearch,
    ExportPdf,
    Print,
    #[cfg_attr(not(windows), allow(dead_code))]
    PdfDone(PathBuf, bool),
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
        Some(flag @ ("--enable-search" | "--disable-search")) => {
            let (ok, page) = do_search(flag == "--enable-search", lang);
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
                protocol::serve(
                    req.uri().path(),
                    req.uri().query(),
                    lang,
                    Mode::App,
                    Some(&page),
                )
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

    #[cfg(windows)]
    let proxy_pdf = proxy.clone();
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
            Event::UserEvent(UserEvent::Print) => {
                let _ = webview.print();
            }
            Event::UserEvent(UserEvent::ExportPdf) => {
                let doc = current.lock().unwrap().clone();
                if let Some(target) = doc.as_deref().and_then(|d| pick_pdf_target(d, lang)) {
                    #[cfg(windows)]
                    if let Err(e) = pdf::export(&webview, target, proxy_pdf.clone()) {
                        pdf::report_failure(lang, &e);
                    }
                    #[cfg(not(windows))]
                    let _ = target;
                }
            }
            Event::UserEvent(UserEvent::PdfDone(path, ok)) => {
                #[cfg(windows)]
                if ok {
                    pdf::open(&path);
                } else {
                    pdf::report_failure(lang, &path.to_string_lossy());
                }
                #[cfg(not(windows))]
                let _ = (path, ok);
            }
            Event::UserEvent(UserEvent::EnableSearch) => {
                let (_, page) = do_search(true, lang);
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
        Some(ACTION_SEARCH) => return proxy.send_event(UserEvent::EnableSearch).is_err(),
        Some(render::ACTION_PDF) => return proxy.send_event(UserEvent::ExportPdf).is_err(),
        Some(render::ACTION_PRINT) => return proxy.send_event(UserEvent::Print).is_err(),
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

/// Tela inicial: botão de abrir (Windows) e, conforme o estado, botão de integrar
/// ao Explorer ou de ativar a busca no conteúdo.
fn welcome(lang: Lang) -> String {
    #[cfg(windows)]
    {
        let open = format!("{}{ACTION_OPEN}", base_url());
        let integrate = format!("{}{ACTION_INTEGRATE}", base_url());
        let search = format!("{}{ACTION_SEARCH}", base_url());
        render::welcome(
            lang,
            Some(&open),
            (!register::is_registered()).then_some(integrate.as_str()),
            (!register::search_enabled()).then_some(search.as_str()),
        )
    }
    #[cfg(not(windows))]
    render::welcome(lang, None, None, None)
}

/// Janela "Salvar como" para o PDF, já com o nome do documento.
fn pick_pdf_target(doc: &Path, lang: Lang) -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let t = lang.t();
        let name = doc
            .file_stem()
            .map(|s| format!("{}.pdf", s.to_string_lossy()))
            .unwrap_or_else(|| "documento.pdf".into());
        let mut dialog = rfd::FileDialog::new()
            .set_title(t.pdf_dialog_title)
            .add_filter("PDF", &["pdf"])
            .set_file_name(&name);
        if let Some(dir) = doc.parent() {
            dialog = dialog.set_directory(dir);
        }
        dialog.save_file()
    }
    #[cfg(not(windows))]
    {
        let _ = (doc, lang);
        None
    }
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
    register::notify_shell();
    let body = match (on, result) {
        (true, Ok(preview)) => format!(
            "<h1>{}</h1>{}{}<p><a class=\"button primary\" href=\"{}{ACTION_OPEN}\">{}</a></p>",
            t.registered_title,
            t.registered_html,
            if preview {
                format!("{}{}", t.preview_on_html, t.thumbs_html)
            } else {
                t.preview_missing_html.to_owned()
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

/// Ativa ou desativa a busca no conteúdo (pede administrador se preciso).
#[cfg(windows)]
fn do_search(on: bool, lang: Lang) -> (bool, String) {
    let t = lang.t();
    if !on && !register::search_enabled() {
        // Nada a desfazer: não pede administrador à toa (ex.: ao desinstalar).
        return (
            true,
            render::message(
                APP,
                &format!("<h1>{}</h1>{}", t.search_off_title, t.search_off_html),
                lang,
            ),
        );
    }
    let result = register::toggle_search(on);
    let ok = result.is_ok();
    let body = match (on, result) {
        (true, Ok(())) => format!("<h1>{}</h1>{}", t.search_on_title, t.search_on_html),
        (false, Ok(())) => format!("<h1>{}</h1>{}", t.search_off_title, t.search_off_html),
        (_, Err(_)) => format!("<h1>{}</h1><p>{}</p>", t.failed, t.search_denied),
    };
    (ok, render::message(APP, &body, lang))
}

#[cfg(not(windows))]
fn do_search(on: bool, lang: Lang) -> (bool, String) {
    do_register(on, lang)
}

#[cfg(not(windows))]
fn do_register(_: bool, lang: Lang) -> (bool, String) {
    (
        false,
        render::message(APP, lang.t().windows_only_html, lang),
    )
}
