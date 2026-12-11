//! Miniatura de um documento Markdown: a "primeira página" desenhada em Rust puro.
//!
//! O Explorer pede miniaturas em lote, sem janela e com resposta imediata, então
//! nada de WebView aqui. O documento é convertido em blocos simples (títulos,
//! parágrafos, listas, tabelas, código, citações, fórmulas, diagramas) e desenhado
//! numa página branca em proporção A4:
//!
//! - texto com [`fontdue`] (fontes do sistema: Segoe UI e Consolas no Windows);
//! - formas com [`tiny_skia`];
//! - diagramas Mermaid rasterizados do mesmo SVG do aplicativo, com [`resvg`].
//!
//! [`render`] devolve pixels RGBA prontos para virar um `HBITMAP` ou um PNG.

mod blocks;
mod fonts;
mod paint;

pub use fonts::Fonts;

use blocks::{Block, Span};
use paint::Canvas;
use resvg::tiny_skia::{Color, Pixmap};

/// Página lógica (proporção A4). As medidas de layout abaixo estão nessa escala.
const PAGE_W: f32 = 600.0;
const PAGE_H: f32 = 848.0;
const MARGIN: f32 = 48.0;

/// Imagem RGBA (não pré-multiplicada), linha a linha de cima para baixo.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Desenha a primeira página de `markdown` com altura `height` pixels.
/// A largura segue a proporção A4. `None` se a altura for inválida.
pub fn render(markdown: &str, height: u32, fonts: &Fonts) -> Option<Image> {
    let height = height.clamp(16, 2048);
    let scale = height as f32 / PAGE_H;
    let width = ((PAGE_W * scale).round() as u32).max(12);
    let mut pixmap = Pixmap::new(width, height)?;
    pixmap.fill(Color::WHITE);

    let mut canvas = Canvas::new(&mut pixmap, fonts, scale);
    canvas.accent_bar();
    let blocks = blocks::parse(markdown, 80);
    let mut y = MARGIN;
    for block in &blocks {
        if y > PAGE_H - MARGIN * 0.5 {
            break;
        }
        y = draw_block(&mut canvas, block, y);
    }
    canvas.page_border();

    // tiny-skia guarda pré-multiplicado; a página é opaca, então os valores já são diretos.
    Some(Image {
        width,
        height,
        rgba: pixmap.take(),
    })
}

const FG: [u8; 3] = [0x1f, 0x23, 0x28];
const MUTED: [u8; 3] = [0x59, 0x63, 0x6e];
const LINK: [u8; 3] = [0x09, 0x69, 0xda];
const BORDER: [u8; 3] = [0xd1, 0xd9, 0xe0];
const SOFT: [u8; 3] = [0xf6, 0xf8, 0xfa];

fn draw_block(c: &mut Canvas, block: &Block, y: f32) -> f32 {
    let x = MARGIN;
    let w = PAGE_W - 2.0 * MARGIN;
    match block {
        Block::Heading(level, spans) => {
            let (size, rule, gap_before) = match level {
                1 => (27.0, true, 0.0),
                2 => (20.0, true, 10.0),
                3 => (16.5, false, 8.0),
                _ => (14.0, false, 6.0),
            };
            let y = y + gap_before;
            let style = paint::Style {
                size,
                bold: true,
                color: FG,
                ..Default::default()
            };
            let bottom = c.text_block(spans, x, y, w, style, 1.25);
            if rule {
                c.hline(x, bottom + 5.0, w, BORDER, 1.0);
                bottom + 16.0
            } else {
                bottom + 8.0
            }
        }
        Block::Paragraph { spans, quote } => {
            if *quote {
                let style = paint::Style {
                    size: 12.5,
                    color: MUTED,
                    ..Default::default()
                };
                let bottom = c.text_block(spans, x + 14.0, y, w - 14.0, style, 1.55);
                c.rect(x, y, 3.5, bottom - y, BORDER);
                bottom + 11.0
            } else {
                let style = paint::Style {
                    size: 12.5,
                    color: FG,
                    ..Default::default()
                };
                c.text_block(spans, x, y, w, style, 1.55) + 11.0
            }
        }
        Block::Item {
            depth,
            marker,
            task,
            spans,
        } => {
            let indent = x + 18.0 + *depth as f32 * 18.0;
            let style = paint::Style {
                size: 12.5,
                color: FG,
                ..Default::default()
            };
            let line_h = 12.5 * 1.55;
            match task {
                Some(done) => c.checkbox(indent - 15.0, y + line_h * 0.5 - 5.0, 10.0, *done),
                None => {
                    let m = paint::Style {
                        color: MUTED,
                        ..style
                    };
                    c.text_line(marker, indent - 14.0, y, m, line_h);
                }
            }
            c.text_block(spans, indent, y, w - (indent - x), style, 1.55) + 3.0
        }
        Block::Code(lines) => {
            let size = 10.5;
            let line_h = size * 1.5;
            let shown = lines.len().min(14);
            let h = shown as f32 * line_h + 22.0;
            c.round_rect(x, y, w, h, 6.0, SOFT, Some(BORDER));
            let style = paint::Style {
                size,
                mono: true,
                color: FG,
                ..Default::default()
            };
            for (i, line) in lines.iter().take(shown).enumerate() {
                c.text_line_clipped(
                    line,
                    x + 12.0,
                    y + 11.0 + i as f32 * line_h,
                    w - 24.0,
                    style,
                    line_h,
                );
            }
            y + h + 12.0
        }
        Block::Table(rows) => draw_table(c, rows, x, y, w),
        Block::Rule => {
            c.rect(x, y + 6.0, w, 2.5, BORDER);
            y + 22.0
        }
        Block::Math(src) => {
            let style = paint::Style {
                size: 13.0,
                italic: true,
                color: FG,
                ..Default::default()
            };
            let text = math_text(src);
            let tw = c.measure(&text, style).min(w);
            c.text_line_clipped(&text, x + (w - tw) / 2.0, y + 4.0, w, style, 20.0);
            y + 34.0
        }
        Block::Mermaid(src) => match c.svg(src, x, y, w, PAGE_H - MARGIN - y) {
            Some(h) => y + h + 14.0,
            None => draw_block(c, &Block::Code(src.lines().map(str::to_owned).collect()), y),
        },
    }
}

fn draw_table(c: &mut Canvas, rows: &[Vec<String>], x: f32, y: f32, w: f32) -> f32 {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    if cols == 0 {
        return y;
    }
    // Largura das colunas proporcional ao conteúdo, com mínimo.
    let mut weights = vec![4.0f32; cols];
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            weights[i] = weights[i].max(cell.chars().count().min(40) as f32);
        }
    }
    let total: f32 = weights.iter().sum();
    let widths: Vec<f32> = weights.iter().map(|wt| w * wt / total).collect();
    let row_h = 24.0;
    let shown = rows.len().min(12);
    for (r, row) in rows.iter().take(shown).enumerate() {
        let ry = y + r as f32 * row_h;
        if r == 0 {
            c.rect(x, ry, w, row_h, SOFT);
        }
        let style = paint::Style {
            size: 11.0,
            bold: r == 0,
            color: FG,
            ..Default::default()
        };
        let mut cx = x;
        for (i, cw) in widths.iter().enumerate() {
            if let Some(text) = row.get(i) {
                c.text_line_clipped(text, cx + 7.0, ry + 4.0, cw - 14.0, style, row_h - 8.0);
            }
            cx += cw;
        }
    }
    let h = shown as f32 * row_h;
    // Grade
    for r in 0..=shown {
        c.hline(x, y + r as f32 * row_h, w, BORDER, 1.0);
    }
    let mut cx = x;
    c.vline(cx, y, h, BORDER, 1.0);
    for cw in &widths {
        cx += cw;
        c.vline(cx, y, h, BORDER, 1.0);
    }
    y + h + 14.0
}

/// Fórmula sem renderizador matemático: texto legível a partir do LaTeX
/// (`\frac{1}{n}` → `1/n`, `x^2` → `x²`, `p_i` → `pᵢ`, `\sum` → `∑`…).
pub(crate) fn math_text(src: &str) -> String {
    let mut s = frac_to_slash(src.trim());
    for (from, to) in [
        ("\\sum", "∑"),
        ("\\int", "∫"),
        ("\\prod", "∏"),
        ("\\sqrt", "√"),
        ("\\infty", "∞"),
        ("\\alpha", "α"),
        ("\\beta", "β"),
        ("\\gamma", "γ"),
        ("\\delta", "δ"),
        ("\\Delta", "Δ"),
        ("\\epsilon", "ε"),
        ("\\theta", "θ"),
        ("\\lambda", "λ"),
        ("\\mu", "μ"),
        ("\\pi", "π"),
        ("\\sigma", "σ"),
        ("\\phi", "φ"),
        ("\\omega", "ω"),
        ("\\pm", "±"),
        ("\\cdot", "·"),
        ("\\times", "×"),
        ("\\leq", "≤"),
        ("\\geq", "≥"),
        ("\\neq", "≠"),
        ("\\approx", "≈"),
        ("\\in", "∈"),
        ("\\to", "→"),
        ("\\rightarrow", "→"),
        ("\\mathbb{R}", "ℝ"),
        ("\\mathbb{N}", "ℕ"),
        ("\\mathbb{Z}", "ℤ"),
        ("\\left", ""),
        ("\\right", ""),
        ("\\text", ""),
        ("\\mathrm", ""),
        ("\\mathcal", ""),
        ("\\mathbf", ""),
        ("\\bar", ""),
        ("\\hat", ""),
        ("\\,", " "),
        ("\\qquad", "   "),
        ("\\quad", "  "),
        (r"\;", " "),
        ("\\!", ""),
    ] {
        s = s.replace(from, to);
    }
    let s = scripts(&s);
    s.chars()
        .filter(|c| !matches!(c, '{' | '}' | '\\'))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `\frac{a}{b}` → `a/b` (com parênteses quando há mais de um símbolo).
fn frac_to_slash(src: &str) -> String {
    let mut out = String::new();
    let mut rest = src;
    while let Some(i) = rest.find("\\frac") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 5..];
        match (group(after), group(after).and_then(|(_, r)| group(r))) {
            (Some((num, r1)), Some((den, r2))) => {
                let _ = r1;
                let wrap = |t: &str| {
                    if t.chars().count() > 1 {
                        format!("({t})")
                    } else {
                        t.to_owned()
                    }
                };
                out.push_str(&format!(
                    "{}/{}",
                    wrap(&frac_to_slash(num)),
                    wrap(&frac_to_slash(den))
                ));
                rest = r2;
            }
            _ => {
                out.push_str("\\frac");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Primeiro grupo `{...}` (ou caractere solto) e o que vem depois.
fn group(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
    let mut chars = s.char_indices();
    let (_, first) = chars.next()?;
    if first != '{' {
        let len = first.len_utf8();
        return Some((&s[..len], &s[len..]));
    }
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&s[1..i], &s[i + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

/// `^2`, `^{n}`, `_i`, `_{ij}` em sobrescrito/subscrito Unicode quando possível.
fn scripts(s: &str) -> String {
    const SUP: &[(char, char)] = &[
        ('0', '⁰'),
        ('1', '¹'),
        ('2', '²'),
        ('3', '³'),
        ('4', '⁴'),
        ('5', '⁵'),
        ('6', '⁶'),
        ('7', '⁷'),
        ('8', '⁸'),
        ('9', '⁹'),
        ('+', '⁺'),
        ('-', '⁻'),
        ('n', 'ⁿ'),
        ('i', 'ⁱ'),
        ('*', '*'),
        ('T', 'ᵀ'),
    ];
    const SUB: &[(char, char)] = &[
        ('0', '₀'),
        ('1', '₁'),
        ('2', '₂'),
        ('3', '₃'),
        ('4', '₄'),
        ('5', '₅'),
        ('6', '₆'),
        ('7', '₇'),
        ('8', '₈'),
        ('9', '₉'),
        ('+', '₊'),
        ('-', '₋'),
        ('=', '₌'),
        ('i', 'ᵢ'),
        ('j', 'ⱼ'),
        ('k', 'ₖ'),
        ('n', 'ₙ'),
        ('m', 'ₘ'),
        ('x', 'ₓ'),
        ('t', 'ₜ'),
        ('a', 'ₐ'),
        ('e', 'ₑ'),
        ('o', 'ₒ'),
        ('r', 'ᵣ'),
    ];
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find(['^', '_']) {
        out.push_str(&rest[..i]);
        let table = if rest[i..].starts_with('^') { SUP } else { SUB };
        match group(&rest[i + 1..]) {
            Some((body, after)) => {
                let mapped: Option<String> = body
                    .chars()
                    .map(|c| table.iter().find(|(k, _)| *k == c).map(|(_, v)| *v))
                    .collect();
                match mapped {
                    Some(m) => out.push_str(&m),
                    None => {
                        out.push(if table == SUP { '^' } else { '_' });
                        out.push_str(body);
                    }
                }
                rest = after;
            }
            None => {
                out.push_str(&rest[i..i + 1]);
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn miniatura_tem_proporcao_a4_e_conteudo() {
        let Some(fonts) = Fonts::system() else {
            eprintln!("sem fontes do sistema; teste ignorado");
            return;
        };
        let img = render(
            "# Título\n\nTexto **forte** e `código`.\n\n- item",
            256,
            &fonts,
        )
        .unwrap();
        assert_eq!(img.height, 256);
        assert_eq!(img.width, 181);
        assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
        // Há pixels escuros (texto) além do fundo branco.
        assert!(
            img.rgba
                .chunks(4)
                .any(|p| p[0] < 80 && p[1] < 80 && p[2] < 80)
        );
    }

    #[test]
    fn documento_vazio_e_alturas_extremas() {
        let Some(fonts) = Fonts::system() else { return };
        assert!(render("", 96, &fonts).is_some());
        assert!(render("# x", 1, &fonts).is_some());
        assert!(render("# x", 100_000, &fonts).is_some());
    }

    #[test]
    fn formula_legivel() {
        assert_eq!(math_text("\\sum_{i=1}^{n} \\pi r^2"), "∑ᵢ₌₁ⁿ π r²");
        assert_eq!(
            math_text("\\bar{p} = \\frac{1}{n}\\sum_{i=1}^{n} p_i"),
            "p = 1/n∑ᵢ₌₁ⁿ pᵢ"
        );
        assert_eq!(math_text("\\mathcal{O}(2^n)"), "O(2ⁿ)");
        assert_eq!(math_text("y_i(t) \\in \\mathbb{R}"), "yᵢ(t) ∈ ℝ");
    }
}
