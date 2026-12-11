//! Markdown → HTML (GitHub-flavoured) com âncoras automáticas nos títulos.

use crate::Lang;
use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, TagEnd, html};
use std::collections::HashMap;

const CSS: &str = include_str!("style.css");

/// Página completa, pronta para o WebView. `compact` reduz as margens
/// (painel de visualização do Explorer).
pub fn page(title: &str, markdown: &str, lang: Lang, compact: bool) -> String {
    let body = to_html(markdown);
    let class = if compact { " class=\"compact\"" } else { "" };
    shell(
        title,
        lang,
        class,
        &format!("<article class=\"markdown-body\">{body}</article>"),
    )
}

/// Tela inicial. `open_url` e `integrate_url` são links internos tratados pelo
/// aplicativo; `None` esconde o botão correspondente.
pub fn welcome(lang: Lang, open_url: Option<&str>, integrate_url: Option<&str>) -> String {
    let t = lang.t();
    let mut html = String::from("<img class=\"logo\" src=\"data:image/svg+xml;base64,");
    html.push_str(LOGO_SVG_B64);
    html.push_str("\" alt=\"\"><h1>MdView</h1>");
    match open_url {
        Some(url) => html.push_str(&format!(
            "<p>{}</p><p><a class=\"button primary\" href=\"{url}\">{}</a></p>",
            t.welcome_drop, t.open_button
        )),
        None => html.push_str(&format!("<p>{}</p>", t.drop_here)),
    }
    match integrate_url {
        Some(url) => html.push_str(&format!(
            "<hr><p class=\"hint\">{}</p><p><a class=\"button\" href=\"{url}\">{}</a></p>",
            t.integrate_hint, t.integrate_button
        )),
        None if cfg!(windows) => {
            html.push_str(&format!("<p class=\"hint\">{}</p>", t.ready_hint_html))
        }
        None => {}
    }
    message("MdView", &html, lang)
}

/// Logotipo (mesmo desenho do ícone), embutido para a tela inicial.
const LOGO_SVG_B64: &str = include_str!("logo.svg.b64");

/// Página de mensagem (boas-vindas, erros, registro).
pub fn message(title: &str, text_html: &str, lang: Lang) -> String {
    shell(
        title,
        lang,
        " class=\"msg\"",
        &format!("<article class=\"markdown-body\">{text_html}</article>"),
    )
}

fn shell(title: &str, lang: Lang, body_attrs: &str, content: &str) -> String {
    format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\">\
         <meta name=\"color-scheme\" content=\"light dark\">\
         <title>{}</title><style>{CSS}</style></head>\
         <body{body_attrs}>{content}</body></html>",
        lang.tag(),
        escape(title)
    )
}

fn to_html(md: &str) -> String {
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_GFM;

    let mut events: Vec<Event> = Parser::new_ext(md, opts).collect();
    add_heading_ids(&mut events);

    let mut out = String::with_capacity(md.len() * 3 / 2);
    html::push_html(&mut out, events.into_iter());
    out
}

/// Gera `id` estilo GitHub para cada título sem id explícito, para que
/// links `#secao` funcionem.
fn add_heading_ids(events: &mut [Event]) {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut i = 0;
    while i < events.len() {
        if let Event::Start(Tag::Heading { id: None, .. }) = &events[i] {
            let mut text = String::new();
            let mut j = i + 1;
            while j < events.len() && !matches!(events[j], Event::End(TagEnd::Heading(_))) {
                if let Event::Text(t) | Event::Code(t) = &events[j] {
                    text.push_str(t);
                }
                j += 1;
            }
            let base = slug(&text);
            let n = seen.entry(base.clone()).or_insert(0);
            let id = if *n == 0 { base } else { format!("{base}-{n}") };
            *n += 1;
            if let Event::Start(Tag::Heading { id: slot, .. }) = &mut events[i] {
                *slot = Some(CowStr::from(id));
            }
            i = j;
        }
        i += 1;
    }
}

fn slug(s: &str) -> String {
    s.trim()
        .chars()
        .filter_map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                Some(c.to_lowercase().next().unwrap_or(c))
            } else if c.is_whitespace() {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_e_tabelas() {
        let h = to_html("# Olá Mundo\n## Olá Mundo\n\n|a|b|\n|-|-|\n|1|2|\n\n- [x] feito");
        assert!(h.contains("id=\"olá-mundo\""));
        assert!(h.contains("id=\"olá-mundo-1\""));
        assert!(h.contains("<table>"));
        assert!(h.contains("checkbox"));
    }
}
