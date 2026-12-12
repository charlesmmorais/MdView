//! Protocolo interno `mdv://`: entrega o Markdown renderizado e os arquivos
//! ao redor dele (imagens, outros `.md`), com scripts bloqueados por CSP.

use crate::{APP, Lang, render};
use http::{Response, header::CONTENT_TYPE};
use std::{
    borrow::Cow,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

pub const SCHEME: &str = "mdv";

/// Página local sem scripts; imagens, mídia, estilos e fontes locais ou remotos.
pub const CSP: &str = "default-src 'none'; img-src * data: blob:; media-src *; \
                       style-src 'unsafe-inline' *; font-src * data:";

pub type Reply = Response<Cow<'static, [u8]>>;

/// Origem do protocolo no WebView (o WebView2 o mapeia para `http://mdv.localhost`).
pub fn base_url() -> &'static str {
    if cfg!(any(windows, target_os = "android")) {
        "http://mdv.localhost"
    } else {
        "mdv://localhost"
    }
}

/// URL pertence ao próprio MdView?
pub fn is_internal(url: &str) -> bool {
    url.starts_with(base_url()) || url.starts_with("about:") || url.starts_with("data:")
}

/// Caminho do arquivo a partir de uma URL interna (sem âncora nem consulta).
pub fn path_of(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix(base_url())?;
    let path = rest.split(['#', '?']).next().unwrap_or("/");
    (path != "/").then(|| url_to_path(path))
}

/// `C:\Docs\Meu arquivo.md` → `http://mdv.localhost/C:/Docs/Meu%20arquivo.md`
pub fn path_to_url(p: &Path) -> String {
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

pub fn url_to_path(url_path: &str) -> PathBuf {
    let bytes = url_path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Some(v) = url_path
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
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

pub fn is_markdown(p: &Path) -> bool {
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

pub fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Onde a página será mostrada.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// Janela do aplicativo: barra de ferramentas (busca, PDF, imprimir) e sumário.
    App,
    /// Painel de visualização do Explorer: compacto, sem barra nem sumário.
    Preview,
}

/// Atende uma requisição ao protocolo. `query` é a parte após `?` (busca:
/// `q=termo&i=N`); `home` é a página servida em `/`.
pub fn serve(
    url_path: &str,
    query: Option<&str>,
    lang: Lang,
    mode: Mode,
    home: Option<&str>,
) -> Reply {
    if url_path == "/" {
        let page = home
            .map(str::to_owned)
            .unwrap_or_else(|| render::welcome(lang, None, None, None));
        return html(page);
    }
    let file = url_to_path(url_path);
    if is_markdown(&file) {
        return match fs::read(&file) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let text = text.strip_prefix('\u{feff}').unwrap_or(&text); // BOM
                let page = match mode {
                    Mode::Preview => render::page(&file_name(&file), text, lang, true),
                    Mode::App => {
                        let (q, i) = crate::find::parse_query(query);
                        let doc_url = format!("{}{}", base_url(), url_path);
                        let toolbar = render::Toolbar {
                            doc_url: &doc_url,
                            query: &q,
                            index: i,
                            pdf: cfg!(windows),
                        };
                        render::page_with(&file_name(&file), text, lang, false, Some(&toolbar))
                    }
                };
                html(page)
            }
            Err(e) => html(error_page(lang.t().unavailable, &file, &e, lang)),
        };
    }
    match fs::read(&file) {
        Ok(bytes) => respond(200, mime(&file), bytes),
        Err(_) => respond(404, "text/plain", b"404".to_vec()),
    }
}

pub fn error_page(title: &str, file: &Path, err: &std::io::Error, lang: Lang) -> String {
    render::message(
        APP,
        &format!(
            "<h1>{}</h1><p><code>{}</code></p><p>{}</p>",
            render::escape(title),
            render::escape(&file.to_string_lossy()),
            render::escape(&err.to_string())
        ),
        lang,
    )
}

fn html(s: String) -> Reply {
    respond(200, "text/html; charset=utf-8", s.into_bytes())
}

fn respond(status: u16, ctype: &str, body: Vec<u8>) -> Reply {
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, ctype)
        .header("Content-Security-Policy", CSP)
        .header("Cache-Control", "no-store")
        .body(Cow::Owned(body))
        .expect("cabeçalhos válidos")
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
        let back = path_of(&format!("{url}#secao")).unwrap();
        assert_eq!(
            back.to_string_lossy().replace('\\', "/"),
            p.replace('\\', "/")
        );
    }

    #[test]
    fn percent_invalido_nao_quebra() {
        let _ = url_to_path("/a%zz%e");
        let _ = url_to_path("/%C3");
    }

    #[test]
    fn serve_markdown_e_404() {
        let dir = std::env::temp_dir().join("mdview-test");
        fs::create_dir_all(&dir).unwrap();
        let md = dir.join("t.md");
        fs::write(&md, "\u{feff}# Oi").unwrap();
        let url = path_to_url(&md);
        let path = url.strip_prefix(base_url()).unwrap();
        let r = serve(path, None, Lang::Pt, Mode::Preview, None);
        let body = String::from_utf8_lossy(r.body());
        assert!(body.contains("<h1 id=\"oi\">Oi</h1>") && body.contains("lang=\"pt-BR\""));
        assert!(
            r.headers()["content-security-policy"]
                .to_str()
                .unwrap()
                .contains("default-src 'none'")
        );
        assert_eq!(
            serve("/nao/existe.png", None, Lang::En, Mode::App, None).status(),
            404
        );
        // Modo aplicativo com busca: barra de ferramentas e destaque.
        let app = serve(path, Some("q=oi"), Lang::Pt, Mode::App, None);
        let body = String::from_utf8_lossy(app.body());
        assert!(body.contains("class=\"toolbar\"") && body.contains("find-hit current"));
        // Modo prévia: nada de barra.
        assert!(!String::from_utf8_lossy(r.body()).contains("class=\"toolbar\""));
    }
}
