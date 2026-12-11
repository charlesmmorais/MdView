//! Primitivas de desenho da miniatura. Coordenadas em unidades da página lógica
//! (600 × 848); `scale` converte para pixels.

use crate::{BORDER, Fonts, LINK, PAGE_H, PAGE_W, SOFT, Span};
use fontdue::Font;
use resvg::{
    tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, Transform},
    usvg,
};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy)]
pub struct Style {
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
    pub color: [u8; 3],
}

impl Default for Style {
    fn default() -> Self {
        Style {
            size: 12.5,
            bold: false,
            italic: false,
            mono: false,
            color: crate::FG,
        }
    }
}

pub struct Canvas<'a> {
    pixmap: &'a mut Pixmap,
    fonts: &'a Fonts,
    scale: f32,
}

/// Pedaço de texto já medido, pronto para entrar numa linha.
struct Token {
    text: String,
    style: Style,
    code: bool,
    space: bool,
    width: f32,
}

impl<'a> Canvas<'a> {
    pub fn new(pixmap: &'a mut Pixmap, fonts: &'a Fonts, scale: f32) -> Self {
        Canvas {
            pixmap,
            fonts,
            scale,
        }
    }

    // ───────────── texto ─────────────

    fn font(&self, style: Style) -> &'a Font {
        font_of(self.fonts, style)
    }

    fn px(&self, v: f32) -> f32 {
        v * self.scale
    }

    /// Largura em pixels.
    fn width_px(&self, text: &str, style: Style) -> f32 {
        let size = self.px(style.size);
        text.chars()
            .filter(|&ch| drawable(self.fonts, style, ch))
            .map(|ch| {
                font_for(self.fonts, style, ch)
                    .metrics(ch, size)
                    .advance_width
            })
            .sum()
    }

    /// Largura em unidades da página.
    pub fn measure(&self, text: &str, style: Style) -> f32 {
        self.width_px(text, style) / self.scale
    }

    /// Linha de base (px) para uma linha que começa em `top` (página) com altura `line_h`.
    fn baseline(&self, top: f32, style: Style, line_h: f32) -> f32 {
        let size = self.px(style.size);
        let (ascent, descent) = self
            .font(style)
            .horizontal_line_metrics(size)
            .map(|m| (m.ascent, m.descent))
            .unwrap_or((size * 0.8, -size * 0.2));
        self.px(top) + (self.px(line_h) - (ascent - descent)) / 2.0 + ascent
    }

    /// Desenha `text` a partir de `x` (px) na linha de base `baseline` (px); devolve o x final.
    fn draw_run(&mut self, text: &str, x: f32, baseline: f32, style: Style, max_x: f32) -> f32 {
        let size = self.px(style.size);
        let mut pen = x;
        let fonts = self.fonts;
        for ch in text.chars().filter(|&ch| drawable(fonts, style, ch)) {
            let font = font_for(fonts, style, ch);
            let (m, bitmap) = font.rasterize(ch, size);
            if pen + m.advance_width > max_x + 0.5 {
                break;
            }
            let left = (pen + m.xmin as f32).round() as i32;
            let top = (baseline - m.height as f32 - m.ymin as f32).round() as i32;
            blend_coverage(
                self.pixmap,
                left,
                top,
                m.width,
                m.height,
                &bitmap,
                style.color,
            );
            pen += m.advance_width;
        }
        pen
    }

    /// Uma linha de texto simples.
    pub fn text_line(&mut self, text: &str, x: f32, y: f32, style: Style, line_h: f32) {
        let baseline = self.baseline(y, style, line_h);
        self.draw_run(text, self.px(x), baseline, style, f32::MAX);
    }

    /// Uma linha cortada em `max_w`, com reticências se não couber.
    pub fn text_line_clipped(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        max_w: f32,
        style: Style,
        line_h: f32,
    ) {
        let baseline = self.baseline(y, style, line_h);
        let max_px = self.px(max_w);
        if self.width_px(text, style) <= max_px {
            self.draw_run(text, self.px(x), baseline, style, f32::MAX);
            return;
        }
        let ellipsis = self.width_px("…", style);
        let end = self.draw_run(
            text,
            self.px(x),
            baseline,
            style,
            self.px(x) + max_px - ellipsis,
        );
        self.draw_run("…", end, baseline, style, f32::MAX);
    }

    /// Parágrafo com quebra de linha e estilos (negrito, itálico, código, link).
    /// Devolve o `y` (página) logo abaixo do texto.
    pub fn text_block(
        &mut self,
        spans: &[Span],
        x: f32,
        y: f32,
        w: f32,
        base: Style,
        line_factor: f32,
    ) -> f32 {
        let line_h = base.size * line_factor;
        let tokens = self.tokenize(spans, base);
        let max_w = self.px(w);
        let mut lines: Vec<Vec<&Token>> = vec![Vec::new()];
        let mut line_w = 0.0;
        for token in &tokens {
            let current = lines.last_mut().expect("sempre há uma linha");
            if token.space && current.is_empty() {
                continue;
            }
            if line_w + token.width > max_w && !current.is_empty() && !token.space {
                lines.push(Vec::new());
                line_w = 0.0;
            }
            lines.last_mut().expect("linha").push(token);
            line_w += token.width;
        }

        let mut top = y;
        for line in lines.iter().filter(|l| !l.is_empty()) {
            if top > PAGE_H {
                break;
            }
            let baseline = self.baseline(top, base, line_h);
            let mut pen = self.px(x);
            for token in line {
                if token.code && !token.space {
                    let pad = self.px(2.0);
                    let h = self.px(base.size * 1.25);
                    self.round_rect_px(
                        pen - pad,
                        baseline - h * 0.8,
                        token.width + 2.0 * pad,
                        h,
                        self.px(3.0),
                        SOFT,
                        None,
                    );
                }
                pen = self.draw_run(
                    &token.text,
                    pen,
                    baseline,
                    token.style,
                    self.px(x) + max_w + 1.0,
                );
            }
            top += line_h;
        }
        top
    }

    fn tokenize(&self, spans: &[Span], base: Style) -> Vec<Token> {
        let mut tokens = Vec::new();
        for span in spans {
            let style = Style {
                bold: base.bold || span.bold,
                italic: base.italic || span.italic,
                mono: base.mono || span.code,
                color: if span.link { LINK } else { base.color },
                size: if span.code {
                    base.size * 0.88
                } else {
                    base.size
                },
            };
            let mut word = String::new();
            let flush = |word: &mut String, tokens: &mut Vec<Token>, space: bool| {
                if !word.is_empty() {
                    let text = std::mem::take(word);
                    let width = self.width_px(&text, style);
                    tokens.push(Token {
                        text,
                        style,
                        code: span.code,
                        space,
                        width,
                    });
                }
            };
            for ch in span.text.chars() {
                if ch.is_whitespace() {
                    flush(&mut word, &mut tokens, false);
                    word.push(' ');
                    flush(&mut word, &mut tokens, true);
                } else {
                    word.push(ch);
                }
            }
            flush(&mut word, &mut tokens, false);
        }
        tokens
    }

    // ───────────── formas ─────────────

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [u8; 3]) {
        if let Some(r) = Rect::from_xywh(
            self.px(x),
            self.px(y),
            self.px(w).max(1.0),
            self.px(h).max(1.0),
        ) {
            self.pixmap
                .fill_rect(r, &paint(color), Transform::identity(), None);
        }
    }

    pub fn hline(&mut self, x: f32, y: f32, w: f32, color: [u8; 3], thickness: f32) {
        let t = (thickness * self.scale).max(1.0) / self.scale;
        self.rect(x, y, w, t, color);
    }

    pub fn vline(&mut self, x: f32, y: f32, h: f32, color: [u8; 3], thickness: f32) {
        let t = (thickness * self.scale).max(1.0) / self.scale;
        self.rect(x, y, t, h, color);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn round_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        fill: [u8; 3],
        stroke: Option<[u8; 3]>,
    ) {
        let (px, py, pw, ph, pr) = (self.px(x), self.px(y), self.px(w), self.px(h), self.px(r));
        self.round_rect_px(px, py, pw, ph, pr, fill, stroke);
    }

    #[allow(clippy::too_many_arguments)]
    fn round_rect_px(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        fill: [u8; 3],
        stroke: Option<[u8; 3]>,
    ) {
        let Some(path) = rounded(x, y, w, h, r) else {
            return;
        };
        self.pixmap.fill_path(
            &path,
            &paint(fill),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
        if let Some(color) = stroke {
            let s = Stroke {
                width: self.scale.max(1.0),
                ..Default::default()
            };
            self.pixmap
                .stroke_path(&path, &paint(color), &s, Transform::identity(), None);
        }
    }

    pub fn checkbox(&mut self, x: f32, y: f32, size: f32, done: bool) {
        if done {
            self.round_rect(x, y, size, size, 2.0, LINK, None);
            let mut pb = PathBuilder::new();
            pb.move_to(self.px(x + size * 0.22), self.px(y + size * 0.52));
            pb.line_to(self.px(x + size * 0.42), self.px(y + size * 0.72));
            pb.line_to(self.px(x + size * 0.78), self.px(y + size * 0.3));
            if let Some(path) = pb.finish() {
                let s = Stroke {
                    width: (self.scale * 1.6).max(1.0),
                    ..Default::default()
                };
                self.pixmap.stroke_path(
                    &path,
                    &paint([255, 255, 255]),
                    &s,
                    Transform::identity(),
                    None,
                );
            }
        } else {
            self.round_rect(
                x,
                y,
                size,
                size,
                2.0,
                [255, 255, 255],
                Some([0x8c, 0x95, 0x9f]),
            );
        }
    }

    /// Faixa fina com o degradê da marca no topo da página.
    pub fn accent_bar(&mut self) {
        let h = (5.0 * self.scale).max(2.0);
        let width = self.pixmap.width() as f32;
        let steps = 24;
        for i in 0..steps {
            let t = i as f32 / (steps - 1) as f32;
            let color = [
                lerp(0x25, 0x7c, t),
                lerp(0x63, 0x3a, t),
                lerp(0xeb, 0xed, t),
            ];
            let x0 = width * i as f32 / steps as f32;
            if let Some(r) = Rect::from_xywh(x0, 0.0, width / steps as f32 + 1.0, h) {
                self.pixmap
                    .fill_rect(r, &paint(color), Transform::identity(), None);
            }
        }
    }

    /// Contorno discreto da página.
    pub fn page_border(&mut self) {
        let t = 1.0 / self.scale;
        self.rect(0.0, 0.0, PAGE_W, t, [0xd0, 0xd7, 0xde]);
        self.rect(0.0, PAGE_H - t, PAGE_W, t, [0xd0, 0xd7, 0xde]);
        self.rect(0.0, 0.0, t, PAGE_H, [0xd0, 0xd7, 0xde]);
        self.rect(PAGE_W - t, 0.0, t, PAGE_H, [0xd0, 0xd7, 0xde]);
        let _ = BORDER;
    }

    // ───────────── diagramas ─────────────

    /// Diagrama Mermaid rasterizado, centralizado em `w`. Devolve a altura usada.
    pub fn svg(&mut self, src: &str, x: f32, y: f32, w: f32, max_h: f32) -> Option<f32> {
        if max_h < 40.0 {
            return Some(max_h.max(0.0));
        }
        let svg = mdview_core::render::mermaid_svg(src, false)?;
        let options = usvg::Options {
            fontdb: Arc::clone(fontdb()),
            ..Default::default()
        };
        let tree = usvg::Tree::from_str(&svg, &options).ok()?;
        let size = tree.size();
        let fit = (w / size.width()).min(max_h / size.height()).min(1.0);
        let (dw, dh) = (size.width() * fit, size.height() * fit);
        let (pw, ph) = (
            self.px(dw).ceil().max(1.0) as u32,
            self.px(dh).ceil().max(1.0) as u32,
        );
        let mut sub = Pixmap::new(pw, ph)?;
        let k = fit * self.scale;
        resvg::render(&tree, Transform::from_scale(k, k), &mut sub.as_mut());
        let left = self.px(x + (w - dw) / 2.0).round() as i32;
        let top = self.px(y).round() as i32;
        self.pixmap.draw_pixmap(
            left,
            top,
            sub.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        Some(dh)
    }
}

fn font_of(fonts: &Fonts, style: Style) -> &Font {
    if style.mono {
        &fonts.mono
    } else if style.bold {
        &fonts.bold
    } else if style.italic {
        &fonts.italic
    } else {
        &fonts.regular
    }
}

/// Fonte que tem o caractere: a do estilo ou a primeira reserva que o tenha.
fn font_for(fonts: &Fonts, style: Style, ch: char) -> &Font {
    let font = font_of(fonts, style);
    if font.lookup_glyph_index(ch) != 0 {
        return font;
    }
    fonts
        .fallbacks
        .iter()
        .find(|f| f.lookup_glyph_index(ch) != 0)
        .unwrap_or(font)
}

/// Caractere desenhável? Sem glifo em nenhuma fonte, é omitido (nada de "tofu").
fn drawable(fonts: &Fonts, style: Style, ch: char) -> bool {
    ch == ' ' || font_for(fonts, style, ch).lookup_glyph_index(ch) != 0
}

/// Fontes do sistema para o texto dentro dos diagramas (carregadas uma vez).
fn fontdb() -> &'static Arc<usvg::fontdb::Database> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        db.set_sans_serif_family(if cfg!(windows) {
            "Segoe UI"
        } else {
            "DejaVu Sans"
        });
        Arc::new(db)
    })
}

fn paint(color: [u8; 3]) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(color[0], color[1], color[2], 255);
    p.anti_alias = true;
    p
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<resvg::tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    pb.finish()
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t).round() as u8
}

/// Mistura a cobertura de um glifo (0–255) com a cor do texto sobre a página opaca.
fn blend_coverage(
    pixmap: &mut Pixmap,
    left: i32,
    top: i32,
    w: usize,
    h: usize,
    coverage: &[u8],
    color: [u8; 3],
) {
    let (pw, ph) = (pixmap.width() as i32, pixmap.height() as i32);
    let data = pixmap.data_mut();
    for row in 0..h as i32 {
        let py = top + row;
        if py < 0 || py >= ph {
            continue;
        }
        for col in 0..w as i32 {
            let px = left + col;
            if px < 0 || px >= pw {
                continue;
            }
            let a = coverage[(row as usize) * w + col as usize] as u32;
            if a == 0 {
                continue;
            }
            let i = ((py * pw + px) * 4) as usize;
            for c in 0..3 {
                let dst = data[i + c] as u32;
                data[i + c] = ((dst * (255 - a) + color[c] as u32 * a) / 255) as u8;
            }
            data[i + 3] = 255;
        }
    }
}
