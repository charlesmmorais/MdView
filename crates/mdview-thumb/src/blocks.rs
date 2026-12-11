//! Markdown → blocos simples para a miniatura.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: bool,
}

#[derive(Debug, PartialEq)]
pub enum Block {
    Heading(u8, Vec<Span>),
    Paragraph {
        spans: Vec<Span>,
        quote: bool,
    },
    Item {
        depth: usize,
        marker: String,
        task: Option<bool>,
        spans: Vec<Span>,
    },
    Code(Vec<String>),
    Mermaid(String),
    Math(String),
    Table(Vec<Vec<String>>),
    Rule,
}

/// Converte até `limit` blocos (a miniatura só mostra o começo do documento).
pub fn parse(md: &str, limit: usize) -> Vec<Block> {
    let opts = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM
        | Options::ENABLE_MATH;

    let mut out = Vec::new();
    let mut spans: Vec<Span> = Vec::new();
    let (mut bold, mut italic, mut link) = (0u32, 0u32, 0u32);
    let mut quote = 0u32;
    // Pilha de listas: próximo número (None = marcador).
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut item: Option<(usize, String, Option<bool>)> = None;
    let mut code: Option<(String, String)> = None; // (linguagem, texto)
    let mut table: Option<Vec<Vec<String>>> = None;
    let mut cell: Option<String> = None;

    let push_text =
        |spans: &mut Vec<Span>, text: &str, bold: u32, italic: u32, link: u32, code: bool| {
            if !text.is_empty() {
                spans.push(Span {
                    text: text.to_owned(),
                    bold: bold > 0,
                    italic: italic > 0,
                    code,
                    link: link > 0,
                });
            }
        };

    for event in Parser::new_ext(md, opts) {
        if out.len() >= limit {
            break;
        }
        // Dentro de bloco de código ou célula de tabela, só interessa o texto.
        if let Some((_, text)) = code.as_mut() {
            match event {
                Event::Text(t) => text.push_str(&t),
                Event::End(TagEnd::CodeBlock) => {
                    let (lang, text) = code.take().unwrap_or_default();
                    if lang.eq_ignore_ascii_case("mermaid") {
                        out.push(Block::Mermaid(text));
                    } else {
                        out.push(Block::Code(
                            text.lines().map(|l| l.replace('\t', "    ")).collect(),
                        ));
                    }
                }
                _ => {}
            }
            continue;
        }
        if let Some(c) = cell.as_mut() {
            match &event {
                Event::Text(t) | Event::Code(t) => {
                    c.push_str(t);
                    continue;
                }
                Event::InlineMath(t) => {
                    c.push_str(&crate::math_text(t));
                    continue;
                }
                Event::End(TagEnd::TableCell) => {}
                Event::SoftBreak | Event::HardBreak => {
                    c.push(' ');
                    continue;
                }
                _ => continue,
            }
        }

        match event {
            Event::Start(Tag::Heading { .. }) | Event::Start(Tag::Paragraph) => spans.clear(),
            Event::End(TagEnd::Heading(level)) => {
                out.push(Block::Heading(level as u8, std::mem::take(&mut spans)));
            }
            Event::End(TagEnd::Paragraph) => {
                let s = std::mem::take(&mut spans);
                match item.take() {
                    Some((depth, marker, task)) => out.push(Block::Item {
                        depth,
                        marker,
                        task,
                        spans: s,
                    }),
                    None if !s.is_empty() => out.push(Block::Paragraph {
                        spans: s,
                        quote: quote > 0,
                    }),
                    None => {}
                }
            }
            Event::Start(Tag::BlockQuote(_)) => quote += 1,
            Event::End(TagEnd::BlockQuote(_)) => quote = quote.saturating_sub(1),
            Event::Start(Tag::List(start)) => {
                flush_item(&mut out, &mut item, &mut spans);
                lists.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                flush_item(&mut out, &mut item, &mut spans);
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                flush_item(&mut out, &mut item, &mut spans);
                let depth = lists.len().saturating_sub(1);
                let marker = match lists.last_mut() {
                    Some(Some(n)) => {
                        let m = format!("{n}.");
                        *n += 1;
                        m
                    }
                    _ => if depth == 0 { "•" } else { "◦" }.to_owned(),
                };
                item = Some((depth, marker, None));
                spans.clear();
            }
            Event::End(TagEnd::Item) => flush_item(&mut out, &mut item, &mut spans),
            Event::TaskListMarker(done) => {
                if let Some((_, _, task)) = item.as_mut() {
                    *task = Some(done);
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                flush_item(&mut out, &mut item, &mut spans);
                let lang = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_owned()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                code = Some((lang, String::new()));
            }
            Event::Start(Tag::Table(_)) => table = Some(Vec::new()),
            Event::End(TagEnd::Table) => {
                if let Some(rows) = table.take() {
                    out.push(Block::Table(rows));
                }
            }
            Event::Start(Tag::TableHead) | Event::Start(Tag::TableRow) => {
                if let Some(rows) = table.as_mut() {
                    rows.push(Vec::new());
                }
            }
            Event::Start(Tag::TableCell) => cell = Some(String::new()),
            Event::End(TagEnd::TableCell) => {
                if let (Some(rows), Some(c)) = (table.as_mut(), cell.take()) {
                    if let Some(row) = rows.last_mut() {
                        row.push(c.trim().to_owned());
                    }
                }
            }
            Event::Rule => out.push(Block::Rule),
            Event::DisplayMath(src) => {
                flush_item(&mut out, &mut item, &mut spans);
                out.push(Block::Math(src.to_string()));
            }
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold = bold.saturating_sub(1),
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic = italic.saturating_sub(1),
            Event::Start(Tag::Link { .. }) => link += 1,
            Event::End(TagEnd::Link) => link = link.saturating_sub(1),
            Event::Text(t) => push_text(&mut spans, &t, bold, italic, link, false),
            Event::Code(t) => push_text(&mut spans, &t, bold, italic, link, true),
            Event::InlineMath(t) => push_text(
                &mut spans,
                &crate::math_text(&t),
                bold,
                italic + 1,
                link,
                false,
            ),
            Event::SoftBreak | Event::HardBreak => {
                push_text(&mut spans, " ", bold, italic, link, false)
            }
            _ => {}
        }
    }
    flush_item(&mut out, &mut item, &mut spans);
    out
}

/// Item de lista "solto" (texto sem parágrafo) vira bloco ao encontrar o próximo item.
fn flush_item(
    out: &mut Vec<Block>,
    item: &mut Option<(usize, String, Option<bool>)>,
    spans: &mut Vec<Span>,
) {
    if let Some((depth, marker, task)) = item.take() {
        out.push(Block::Item {
            depth,
            marker,
            task,
            spans: std::mem::take(spans),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texto(spans: &[Span]) -> String {
        spans.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn blocos_basicos() {
        let md = "# Título\n\nUm **forte** e `code`.\n\n- a\n  - b\n1. um\n2. dois\n- [x] feito\n\n> citação\n\n---\n\n|A|B|\n|-|-|\n|1|2|\n\n```mermaid\nflowchart LR\nA-->B\n```\n\n```rust\nfn x() {}\n```\n\n$$x^2$$";
        let b = parse(md, 100);
        assert!(matches!(&b[0], Block::Heading(1, s) if texto(s) == "Título"));
        assert!(
            matches!(&b[1], Block::Paragraph { spans, quote: false } if spans.iter().any(|s| s.bold) && spans.iter().any(|s| s.code))
        );
        assert!(
            b.iter()
                .any(|x| matches!(x, Block::Item { depth: 1, spans, .. } if texto(spans) == "b"))
        );
        assert!(
            b.iter()
                .any(|x| matches!(x, Block::Item { marker, .. } if marker == "2."))
        );
        assert!(b.iter().any(|x| matches!(
            x,
            Block::Item {
                task: Some(true),
                ..
            }
        )));
        assert!(
            b.iter()
                .any(|x| matches!(x, Block::Paragraph { quote: true, .. }))
        );
        assert!(b.contains(&Block::Rule));
        assert!(
            b.iter().any(
                |x| matches!(x, Block::Table(rows) if rows.len() == 2 && rows[1] == ["1", "2"])
            )
        );
        assert!(
            b.iter()
                .any(|x| matches!(x, Block::Mermaid(s) if s.contains("A-->B")))
        );
        assert!(
            b.iter()
                .any(|x| matches!(x, Block::Code(l) if l == &["fn x() {}"]))
        );
        assert!(b.iter().any(|x| matches!(x, Block::Math(s) if s == "x^2")));
    }

    #[test]
    fn limite_de_blocos() {
        let md = "p\n\n".repeat(500);
        assert_eq!(parse(&md, 10).len(), 10);
    }
}
