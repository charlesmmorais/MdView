//! Markdown → HTML (GitHub Flavored Markdown), inteiramente no Rust e sem scripts:
//!
//! - âncoras automáticas nos títulos e sumário lateral;
//! - realce de sintaxe nos blocos de código ([`syntect`], classes CSS para tema claro e escuro);
//! - fórmulas `$…$` e `$$…$$` convertidas em MathML ([`pulldown_latex`]);
//! - diagramas ```` ```mermaid ```` convertidos em SVG ([`mermaid_rs_renderer`]).

use crate::Lang;
use pulldown_cmark::{
    CodeBlockKind, CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd, html,
};
use std::{collections::HashMap, fmt::Write as _, sync::OnceLock};
use syntect::{
    highlighting::ThemeSet,
    html::{ClassStyle, ClassedHTMLGenerator, css_for_theme_with_class_style},
    parsing::SyntaxSet,
    util::LinesWithEndings,
};

const CSS: &str = include_str!("style.css");
const HL_STYLE: ClassStyle = ClassStyle::SpacedPrefixed { prefix: "hl-" };

/// Resultado da renderização de um documento.
pub struct Document {
    pub html: String,
    pub toc: Vec<Heading>,
    /// Há blocos de código realçados (a página inclui o CSS das cores).
    pub highlighted: bool,
}

/// Entrada do sumário.
pub struct Heading {
    pub level: u8,
    pub id: String,
    pub text: String,
}

/// Barra de ferramentas do aplicativo (busca, PDF, imprimir).
pub struct Toolbar<'a> {
    /// URL interna do documento (destino do formulário de busca).
    pub doc_url: &'a str,
    /// Consulta atual (vazia = sem busca).
    pub query: &'a str,
    /// Ocorrência atual, a partir de 1.
    pub index: usize,
    /// Mostrar o botão "Exportar PDF" (só no Windows).
    pub pdf: bool,
}

/// Links internos tratados pelo aplicativo.
pub const ACTION_PDF: &str = "/__mdview/pdf";
pub const ACTION_PRINT: &str = "/__mdview/print";

/// Página completa, pronta para o WebView. `compact` reduz as margens e omite o
/// sumário (painel de visualização do Explorer).
pub fn page(title: &str, markdown: &str, lang: Lang, compact: bool) -> String {
    page_with(title, markdown, lang, compact, None)
}

/// Como [`page`], com barra de ferramentas opcional (janela do aplicativo).
pub fn page_with(
    title: &str,
    markdown: &str,
    lang: Lang,
    compact: bool,
    toolbar: Option<&Toolbar>,
) -> String {
    let doc = render(markdown);
    let extra_css = if doc.highlighted { highlight_css() } else { "" };

    // Busca: destaca as ocorrências no HTML já renderizado.
    let (html, bar) = match toolbar {
        Some(tb) => {
            let found = crate::find::highlight(&doc.html, tb.query, tb.index);
            let bar = toolbar_html(tb, found.total, found.current, lang);
            (found.html, bar)
        }
        None => (doc.html, String::new()),
    };
    let article = format!("<article class=\"markdown-body\">{html}</article>");

    let mut classes: Vec<&str> = Vec::new();
    if compact {
        classes.push("compact");
    }
    if !bar.is_empty() {
        classes.push("has-toolbar");
    }

    let toc: Vec<&Heading> = doc.toc.iter().filter(|h| h.level <= 3).collect();
    let body = if compact || toc.len() < 2 {
        format!("{bar}{article}")
    } else {
        classes.push("has-toc");
        let t = lang.t();
        let mut nav = String::new();
        for h in toc {
            let _ = write!(
                nav,
                "<li class=\"l{}\"><a href=\"#{}\">{}</a></li>",
                h.level,
                escape(&h.id),
                escape(&h.text)
            );
        }
        format!(
            "{bar}<input type=\"checkbox\" id=\"toc-toggle\" class=\"toc-toggle\" checked>\
             <label for=\"toc-toggle\" class=\"toc-button\" title=\"{title_attr}\" aria-label=\"{title_attr}\">\
             <span></span><span></span><span></span></label>\
             <nav class=\"toc\" aria-label=\"{title_attr}\"><p class=\"toc-title\">{title_attr}</p><ul>{nav}</ul></nav>\
             <main>{article}</main>",
            title_attr = escape(t.toc_title),
        )
    };
    let class_attr = if classes.is_empty() {
        String::new()
    } else {
        format!(" class=\"{}\"", classes.join(" "))
    };
    shell(title, lang, &class_attr, extra_css, &body)
}

const ICON_SEARCH: &str = "<svg class=\"ico\" viewBox=\"0 0 24 24\"><circle cx=\"11\" cy=\"11\" r=\"7\"/><path d=\"m20 20-3.5-3.5\"/></svg>";
const ICON_UP: &str = "<svg class=\"ico\" viewBox=\"0 0 24 24\"><path d=\"m6 15 6-6 6 6\"/></svg>";
const ICON_DOWN: &str = "<svg class=\"ico\" viewBox=\"0 0 24 24\"><path d=\"m6 9 6 6 6-6\"/></svg>";
const ICON_CLOSE: &str =
    "<svg class=\"ico\" viewBox=\"0 0 24 24\"><path d=\"M6 6l12 12M18 6 6 18\"/></svg>";
const ICON_PDF: &str = "<svg class=\"ico\" viewBox=\"0 0 24 24\"><path d=\"M14 3H6a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V8z\"/><path d=\"M14 3v5h5M9 13h6M9 17h4\"/></svg>";
const ICON_PRINT: &str = "<svg class=\"ico\" viewBox=\"0 0 24 24\"><path d=\"M7 9V3h10v6M7 17H5a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-2\"/><path d=\"M7 14h10v7H7z\"/></svg>";

fn toolbar_html(tb: &Toolbar, total: usize, current: usize, lang: Lang) -> String {
    let t = lang.t();
    let doc = escape(tb.doc_url);
    let q_enc = crate::find::form_encode(tb.query);
    let mut status = String::new();
    if !tb.query.trim().is_empty() {
        if total == 0 {
            let _ = write!(
                status,
                "<span class=\"find-count none\">{}</span>",
                escape(t.find_none)
            );
        } else {
            let prev = if current <= 1 { total } else { current - 1 };
            let next = if current >= total { 1 } else { current + 1 };
            let _ = write!(
                status,
                "<span class=\"find-count\">{current}/{total}</span>\
                 <a class=\"tb-btn icon find-prev\" href=\"{doc}?q={q_enc}&amp;i={prev}#m{prev}\" title=\"{p}\" aria-label=\"{p}\">{ICON_UP}</a>\
                 <a class=\"tb-btn icon find-next\" href=\"{doc}?q={q_enc}&amp;i={next}#m{next}\" title=\"{n}\" aria-label=\"{n}\">{ICON_DOWN}</a>",
                p = escape(t.find_prev),
                n = escape(t.find_next),
            );
        }
        let _ = write!(
            status,
            "<a class=\"tb-btn icon find-clear\" href=\"{doc}\" title=\"{c}\" aria-label=\"{c}\">{ICON_CLOSE}</a>",
            c = escape(t.find_clear)
        );
    }
    let base = crate::protocol::base_url();
    let pdf = if tb.pdf {
        format!(
            "<a class=\"tb-btn\" href=\"{base}{ACTION_PDF}\" title=\"{l}\">{ICON_PDF}<span>{l}</span></a>",
            l = escape(t.export_pdf)
        )
    } else {
        String::new()
    };
    format!(
        "<header class=\"toolbar\">\
         <form class=\"find\" method=\"get\" action=\"{doc}\" role=\"search\">\
         <label class=\"find-box\">{ICON_SEARCH}\
         <input id=\"mdv-find\" type=\"search\" name=\"q\" value=\"{q}\" placeholder=\"{ph}\" autocomplete=\"off\" spellcheck=\"false\" aria-label=\"{ph}\">\
         </label>{status}</form>\
         <div class=\"tools\">{pdf}\
         <a class=\"tb-btn\" href=\"{base}{ACTION_PRINT}\" title=\"{pr}\">{ICON_PRINT}<span>{pr}</span></a></div>\
         </header>",
        q = escape(tb.query),
        ph = escape(t.find_placeholder),
        pr = escape(t.print),
    )
}

/// Tela inicial. `open_url`, `integrate_url` e `search_url` são links internos
/// tratados pelo aplicativo; `None` esconde o botão correspondente.
pub fn welcome(
    lang: Lang,
    open_url: Option<&str>,
    integrate_url: Option<&str>,
    search_url: Option<&str>,
) -> String {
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
    let button = |hint: &str, url: &str, label: &str| {
        format!(
            "<hr><p class=\"hint\">{hint}</p><p><a class=\"button\" href=\"{url}\">{label}</a></p>"
        )
    };
    match integrate_url {
        Some(url) => html.push_str(&button(t.integrate_hint, url, t.integrate_button)),
        None if cfg!(windows) => {
            html.push_str(&format!("<p class=\"hint\">{}</p>", t.ready_hint_html));
            if let Some(url) = search_url {
                html.push_str(&button(t.search_hint, url, t.search_button));
            }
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
        "",
        &format!("<article class=\"markdown-body\">{text_html}</article>"),
    )
}

fn shell(title: &str, lang: Lang, body_attrs: &str, extra_css: &str, content: &str) -> String {
    format!(
        "<!doctype html><html lang=\"{}\"><head><meta charset=\"utf-8\">\
         <meta name=\"color-scheme\" content=\"light dark\">\
         <title>{}</title><style>{CSS}{extra_css}</style></head>\
         <body{body_attrs}>{content}</body></html>",
        lang.tag(),
        escape(title)
    )
}

// ───────────────────────── Markdown ─────────────────────────

pub fn render(md: &str) -> Document {
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_GFM
        | Options::ENABLE_MATH;

    let mut events: Vec<Event> = Parser::new_ext(md, opts)
        .into_offset_iter()
        .map(|(event, range)| match event {
            Event::InlineMath(_) if is_currency(md, range.start, range.end) => {
                Event::Text(CowStr::from(md[range].to_owned()))
            }
            other => other,
        })
        .collect();
    let toc = add_heading_ids(&mut events);

    let mut out_events = Vec::with_capacity(events.len());
    let mut highlighted = false;
    let mut iter = events.into_iter();
    while let Some(event) = iter.next() {
        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                let info = match &kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_owned()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                let mut code = String::new();
                for e in iter.by_ref() {
                    match e {
                        Event::Text(t) => code.push_str(&t),
                        Event::End(TagEnd::CodeBlock) => break,
                        _ => {}
                    }
                }
                let html = if info.eq_ignore_ascii_case("mermaid") {
                    mermaid(&code)
                } else if let Some(h) = highlight(&code, &info) {
                    highlighted = true;
                    h
                } else {
                    plain_code(&code, &info)
                };
                out_events.push(Event::Html(CowStr::from(html)));
            }
            Event::InlineMath(src) => {
                out_events.push(Event::InlineHtml(CowStr::from(math(&src, false))))
            }
            // `<math display="block">` é conteúdo de frase válido: fica no parágrafo sem wrapper.
            Event::DisplayMath(src) => {
                out_events.push(Event::InlineHtml(CowStr::from(math(&src, true))))
            }
            other => out_events.push(other),
        }
    }

    let mut html_out = String::with_capacity(md.len() * 3 / 2);
    html::push_html(&mut html_out, out_events.into_iter());
    Document {
        html: html_out,
        toc,
        highlighted,
    }
}

/// `R$10 e R$20` não é fórmula: como no Pandoc, o `$` de abertura não pode vir
/// colado a uma letra ou dígito, e o de fechamento não pode ser seguido de dígito.
fn is_currency(md: &str, start: usize, end: usize) -> bool {
    let before = md[..start].chars().next_back();
    let after = md[end..].chars().next();
    before.is_some_and(char::is_alphanumeric) || after.is_some_and(|c| c.is_ascii_digit())
}

/// Gera `id` estilo GitHub para cada título sem id explícito (para links `#secao`)
/// e devolve a lista de títulos para o sumário.
fn add_heading_ids(events: &mut [Event]) -> Vec<Heading> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut toc = Vec::new();
    let mut i = 0;
    while i < events.len() {
        if let Event::Start(Tag::Heading { level, id, .. }) = &events[i] {
            let (level, explicit) = (heading_level(*level), id.as_ref().map(|s| s.to_string()));
            let mut text = String::new();
            let mut j = i + 1;
            while j < events.len() && !matches!(events[j], Event::End(TagEnd::Heading(_))) {
                if let Event::Text(t) | Event::Code(t) | Event::InlineMath(t) = &events[j] {
                    text.push_str(t);
                }
                j += 1;
            }
            let id = explicit.unwrap_or_else(|| {
                let base = slug(&text);
                let n = seen.entry(base.clone()).or_insert(0);
                let id = if *n == 0 { base } else { format!("{base}-{n}") };
                *n += 1;
                id
            });
            if let Event::Start(Tag::Heading { id: slot, .. }) = &mut events[i] {
                *slot = Some(CowStr::from(id.clone()));
            }
            toc.push(Heading {
                level,
                id,
                text: text.trim().to_owned(),
            });
            i = j;
        }
        i += 1;
    }
    toc
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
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

// ───────────────────────── código ─────────────────────────

fn syntaxes() -> &'static SyntaxSet {
    static SET: OnceLock<SyntaxSet> = OnceLock::new();
    SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

/// Nomes comuns em Markdown que não batem com os do conjunto padrão de sintaxes.
fn syntax_token(lang: &str) -> &str {
    match lang.to_ascii_lowercase().as_str() {
        "ts" | "typescript" | "tsx" | "jsx" | "mjs" | "cjs" => "js",
        "sh" | "shell" | "zsh" | "console" | "shellscript" => "bash",
        "yml" => "yaml",
        "jsonc" | "json5" => "json",
        "c++" | "hpp" | "cc" => "cpp",
        "cs" | "csharp" => "cs",
        "py3" | "python3" => "py",
        "golang" => "go",
        "kt" | "kotlin" => "java",
        "toml" | "cfg" | "conf" => "ini",
        "dockerfile" | "makefile" => "make",
        "html5" | "xhtml" | "vue" | "svelte" => "html",
        _ => lang,
    }
}

fn highlight(code: &str, lang: &str) -> Option<String> {
    if lang.is_empty() {
        return None;
    }
    let set = syntaxes();
    let syntax = set
        .find_syntax_by_token(syntax_token(lang))
        .or_else(|| set.find_syntax_by_token(lang))?;
    let mut generator = ClassedHTMLGenerator::new_with_class_style(syntax, set, HL_STYLE);
    for line in LinesWithEndings::from(code) {
        generator
            .parse_html_for_line_which_includes_newline(line)
            .ok()?;
    }
    Some(format!(
        "<pre class=\"hl\"><code class=\"language-{}\">{}</code></pre>",
        escape(lang),
        generator.finalize()
    ))
}

fn plain_code(code: &str, lang: &str) -> String {
    let class = if lang.is_empty() {
        String::new()
    } else {
        format!(" class=\"language-{}\"", escape(lang))
    };
    format!("<pre><code{class}>{}</code></pre>", escape(code))
}

/// Cores do realce: tema claro (InspiredGitHub) e escuro (base16-eighties).
fn highlight_css() -> &'static str {
    static CSS_CACHE: OnceLock<String> = OnceLock::new();
    CSS_CACHE.get_or_init(|| {
        let themes = ThemeSet::load_defaults();
        let css = |name: &str| {
            themes
                .themes
                .get(name)
                .and_then(|t| css_for_theme_with_class_style(t, HL_STYLE).ok())
                .unwrap_or_default()
        };
        // Cada paleta só vale no seu modo, para uma não "vazar" na outra.
        format!(
            "@media (prefers-color-scheme: light){{{}}}@media (prefers-color-scheme: dark){{{}}}",
            css("InspiredGitHub"),
            css("base16-eighties.dark")
        )
    })
}

// ───────────────────────── matemática ─────────────────────────

/// LaTeX → MathML (desenhado nativamente pelo WebView, sem scripts).
fn math(src: &str, display: bool) -> String {
    use pulldown_latex::{
        Parser as LatexParser, RenderConfig, Storage, config::DisplayMode, push_mathml,
    };
    let storage = Storage::new();
    let parser = LatexParser::new(src, &storage);
    let config = RenderConfig {
        display_mode: if display {
            DisplayMode::Block
        } else {
            DisplayMode::Inline
        },
        ..Default::default()
    };
    let mut out = String::new();
    match push_mathml(&mut out, parser, config) {
        Ok(()) => out,
        Err(_) => format!("<code class=\"math-error\">{}</code>", escape(src)),
    }
}

// ───────────────────────── diagramas ─────────────────────────

/// Diagrama Mermaid → SVG, nas paletas clara e escura (o CSS mostra a do sistema).
/// Se o diagrama não puder ser desenhado, mostra o código com um aviso.
fn mermaid(src: &str) -> String {
    match (mermaid_svg(src, false), mermaid_svg(src, true)) {
        (Some(light), Some(dark)) => format!(
            "<figure class=\"mermaid\"><div class=\"mermaid-light\">{light}</div>\
             <div class=\"mermaid-dark\">{dark}</div></figure>"
        ),
        _ => format!(
            "<figure class=\"mermaid mermaid-failed\">{}<figcaption>Mermaid</figcaption></figure>",
            plain_code(src, "mermaid")
        ),
    }
}

/// SVG de um diagrama Mermaid, com fundo transparente, na paleta clara ou na
/// escura do MdView. `None` se o diagrama não puder ser desenhado.
pub fn mermaid_svg(src: &str, dark: bool) -> Option<String> {
    use mermaid_rs_renderer::{RenderOptions, Theme, render_with_options};
    let theme = if dark {
        let mut t = Theme::dark();
        t.primary_color = "#151b23".into();
        t.sequence_actor_fill = "#151b23".into();
        t.primary_border_color = "#3d444d".into();
        t.sequence_actor_border = "#3d444d".into();
        t.primary_text_color = "#e6edf3".into();
        t.text_color = "#e6edf3".into();
        t.line_color = "#9198a1".into();
        t.edge_label_background = "#0d1117".into();
        t
    } else {
        Theme::modern()
    };
    let mut theme = theme;
    theme.background = "transparent".into();
    std::panic::catch_unwind(move || {
        render_with_options(
            src,
            RenderOptions {
                theme,
                ..Default::default()
            },
        )
    })
    .ok()
    .and_then(Result::ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_e_tabelas() {
        let d = render("# Olá Mundo\n## Olá Mundo\n\n|a|b|\n|-|-|\n|1|2|\n\n- [x] feito");
        assert!(d.html.contains("id=\"olá-mundo\""));
        assert!(d.html.contains("id=\"olá-mundo-1\""));
        assert!(d.html.contains("<table>"));
        assert!(d.html.contains("checkbox"));
        assert_eq!(d.toc.len(), 2);
        assert_eq!(d.toc[1].id, "olá-mundo-1");
    }

    #[test]
    fn realce_de_sintaxe() {
        let d = render("```rust\nfn main() {}\n```\n\n```linguagem-inventada\nx\n```");
        assert!(d.highlighted);
        assert!(d.html.contains("class=\"hl\"") && d.html.contains("hl-"));
        assert!(d.html.contains("language-linguagem-inventada"));
        assert!(highlight_css().contains("prefers-color-scheme: dark"));
    }

    #[test]
    fn matematica_em_mathml() {
        let d = render("Energia: $E = mc^2$\n\n$$\\int_0^1 x\\,dx$$");
        assert!(d.html.contains("<math"));
        assert!(d.html.contains("<math display=\"block\">"));
        // Nada de bloco dentro de parágrafo (HTML inválido).
        assert!(!d.html.contains("<div"));
    }

    #[test]
    fn dinheiro_nao_vira_formula() {
        for text in [
            "Custa R$ 10 e R$ 20.",
            "Custa R$10 e R$20.",
            "De R$ 1.000,00 a R$ 2.000,00",
        ] {
            assert!(!render(text).html.contains("<math"), "{text}");
        }
    }

    #[test]
    fn mermaid_em_svg_sem_script() {
        let d = render("```mermaid\nflowchart LR\n  A --> B\n```");
        assert!(d.html.contains("<svg") && d.html.contains("mermaid-dark"));
        assert!(!d.html.contains("<script"));
        let bad = render("```mermaid\nisto não é mermaid {{{\n```");
        assert!(bad.html.contains("mermaid-failed") || bad.html.contains("<svg"));
    }

    #[test]
    fn barra_de_ferramentas_e_busca() {
        let tb = Toolbar {
            doc_url: "http://mdv.localhost/C:/a.md",
            query: "preço",
            index: 2,
            pdf: true,
        };
        let p = page_with(
            "t",
            "# Preço\n\nO preco e o PREÇO.",
            Lang::Pt,
            false,
            Some(&tb),
        );
        assert!(p.contains("class=\"toolbar\""));
        assert!(p.contains("2/3"), "{p}");
        assert!(p.contains("i=3#m3") && p.contains("i=1#m1"));
        assert!(p.contains("value=\"preço\""));
        assert!(p.contains(ACTION_PDF) && p.contains(ACTION_PRINT));
        assert!(!p.contains("<script"));
        let none = page_with(
            "t",
            "texto",
            Lang::Pt,
            false,
            Some(&Toolbar {
                query: "zzz",
                index: 1,
                ..tb
            }),
        );
        assert!(none.contains("Nada encontrado"));
    }

    #[test]
    fn sumario_na_pagina() {
        let p = page("t", "# A\n## B\n## C", Lang::Pt, false);
        assert!(p.contains("class=\"toc\"") && p.contains("href=\"#b\"") && p.contains("Sumário"));
        let compact = page("t", "# A\n## B\n## C", Lang::Pt, true);
        assert!(!compact.contains("class=\"toc\""));
    }
}
