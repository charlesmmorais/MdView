//! Busca no documento, feita no Rust (a página não executa scripts).
//!
//! O texto do HTML renderizado é comparado com a consulta ignorando maiúsculas e
//! acentos ("licitacao" encontra "Licitação"). Cada ocorrência vira
//! `<mark id="mN" class="find-hit">`; a atual ganha também `current`. Tags,
//! atributos, entidades, SVG (diagramas), MathML e estilos nunca são alterados.

/// Resultado do destaque.
pub struct Found {
    pub html: String,
    /// Total de ocorrências.
    pub total: usize,
    /// Ocorrência atual (1 a `total`; 0 se nada foi encontrado).
    pub current: usize,
}

/// Destaca `query` em `html`. `current` é a ocorrência a marcar como atual (1-based).
pub fn highlight(html: &str, query: &str, current: usize) -> Found {
    let needle: Vec<char> = fold_str(query.trim());
    if needle.is_empty() {
        return Found {
            html: html.to_owned(),
            total: 0,
            current: 0,
        };
    }

    // 1ª passada: posições (em bytes do HTML) de cada ocorrência no texto visível.
    let units = text_units(html);
    let folded: Vec<char> = units.iter().map(|u| u.ch).collect();
    let mut hits: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i + needle.len() <= folded.len() {
        if folded[i..i + needle.len()] == needle[..] && same_segment(&units[i..i + needle.len()]) {
            hits.push((units[i].start, units[i + needle.len() - 1].end));
            i += needle.len();
        } else {
            i += 1;
        }
    }
    let total = hits.len();
    if total == 0 {
        return Found {
            html: html.to_owned(),
            total: 0,
            current: 0,
        };
    }
    let current = current.clamp(1, total);

    // 2ª passada: monta o HTML com as marcas.
    let mut out = String::with_capacity(html.len() + total * 48);
    let mut last = 0;
    for (n, (start, end)) in hits.into_iter().enumerate() {
        let n = n + 1;
        out.push_str(&html[last..start]);
        let class = if n == current {
            "find-hit current"
        } else {
            "find-hit"
        };
        out.push_str(&format!("<mark id=\"m{n}\" class=\"{class}\">"));
        out.push_str(&html[start..end]);
        out.push_str("</mark>");
        last = end;
    }
    out.push_str(&html[last..]);
    Found {
        html: out,
        total,
        current,
    }
}

/// Um caractere visível, já normalizado, e onde ele está no HTML.
struct Unit {
    ch: char,
    start: usize,
    end: usize,
    /// Trecho de texto contínuo (entre tags) a que pertence.
    segment: usize,
}

/// Uma ocorrência não pode atravessar tags (o `<mark>` ficaria mal aninhado).
fn same_segment(units: &[Unit]) -> bool {
    units
        .first()
        .map(|f| units.iter().all(|u| u.segment == f.segment))
        .unwrap_or(true)
}

/// Caracteres visíveis do HTML, fora de tags e de `<svg>`, `<math>`, `<style>`, `<script>`.
fn text_units(html: &str) -> Vec<Unit> {
    let bytes = html.as_bytes();
    let mut units = Vec::new();
    let mut i = 0;
    let mut segment = 0;
    let mut skip_until: Option<&'static str> = None;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let rest = &html[i..];
            if let Some(close) = skip_until {
                if rest.len() >= close.len()
                    && rest.as_bytes()[..close.len()].eq_ignore_ascii_case(close.as_bytes())
                {
                    skip_until = None;
                }
            } else {
                for (open, close) in [
                    ("<svg", "</svg"),
                    ("<math", "</math"),
                    ("<style", "</style"),
                    ("<script", "</script"),
                ] {
                    if rest.len() > open.len()
                        && rest.as_bytes()[..open.len()].eq_ignore_ascii_case(open.as_bytes())
                        && matches!(rest.as_bytes()[open.len()], b' ' | b'>' | b'\n' | b'/')
                    {
                        skip_until = Some(close);
                    }
                }
            }
            // Pula a tag inteira.
            match html[i..].find('>') {
                Some(end) => i += end + 1,
                None => break,
            }
            segment += 1;
            continue;
        }
        let ch_start = i;
        let (ch, len) = if bytes[i] == b'&' {
            match decode_entity(&html[i..]) {
                Some((c, len)) => (c, len),
                None => (b'&' as char, 1),
            }
        } else {
            let c = html[i..].chars().next().expect("índice válido");
            (c, c.len_utf8())
        };
        i += len;
        if skip_until.is_none() {
            for f in fold(ch) {
                units.push(Unit {
                    ch: f,
                    start: ch_start,
                    end: i,
                    segment,
                });
            }
        }
    }
    units
}

fn decode_entity(s: &str) -> Option<(char, usize)> {
    let end = s.find(';').filter(|&e| e <= 10)?;
    let name = &s[1..end];
    let ch = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" | "#39" => '\'',
        "nbsp" => ' ',
        _ if name.starts_with("#x") || name.starts_with("#X") => {
            char::from_u32(u32::from_str_radix(&name[2..], 16).ok()?)?
        }
        _ if name.starts_with('#') => char::from_u32(name[1..].parse().ok()?)?,
        _ => return None,
    };
    Some((ch, end + 1))
}

fn fold_str(s: &str) -> Vec<char> {
    s.chars().flat_map(fold).collect()
}

/// Minúscula, sem acento; espaços de qualquer tipo viram espaço simples.
fn fold(c: char) -> impl Iterator<Item = char> {
    let base = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'ç' | 'Ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
        'ñ' | 'Ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'u',
        'ý' | 'ÿ' | 'Ý' => 'y',
        c if c.is_whitespace() => ' ',
        c => c,
    };
    base.to_lowercase()
}

/// Lê `?q=...&i=...` (formato de formulário: `+` é espaço, `%XX` é byte).
pub fn parse_query(query: Option<&str>) -> (String, usize) {
    let mut q = String::new();
    let mut i = 1;
    for pair in query.unwrap_or("").split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match key {
            "q" => q = form_decode(value),
            "i" => i = value.parse().unwrap_or(1),
            _ => {}
        }
    }
    (q, i.max(1))
}

fn form_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' => {
                match s
                    .get(i + 1..i + 3)
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
                {
                    Some(v) => {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                    None => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Codifica um valor para URL de formulário.
pub fn form_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignora_maiusculas_e_acentos() {
        let f = highlight("<p>A Licitação e a licitacao.</p>", "LICITACAO", 2);
        assert_eq!(f.total, 2);
        assert_eq!(f.current, 2);
        assert!(
            f.html
                .contains("<mark id=\"m1\" class=\"find-hit\">Licitação</mark>")
        );
        assert!(
            f.html
                .contains("<mark id=\"m2\" class=\"find-hit current\">licitacao</mark>")
        );
    }

    #[test]
    fn nao_mexe_em_tags_svg_math_nem_entidades() {
        let html = "<p class=\"code\">code &amp; code</p><svg><text>code</text></svg><math><mi>code</mi></math>";
        let f = highlight(html, "code", 1);
        assert_eq!(f.total, 2, "{}", f.html);
        assert!(f.html.contains("class=\"code\""));
        assert!(f.html.contains("&amp;"));
        assert!(f.html.contains("<svg><text>code</text></svg>"));
        assert_eq!(highlight("<p>a &amp; b</p>", "a & b", 1).total, 1);
    }

    #[test]
    fn ocorrencia_nao_atravessa_tags() {
        assert_eq!(highlight("<p>pre<b>ço</b></p>", "preço", 1).total, 0);
    }

    #[test]
    fn vazio_e_sem_resultado() {
        assert_eq!(highlight("<p>x</p>", "  ", 1).total, 0);
        let f = highlight("<p>x</p>", "zzz", 5);
        assert_eq!((f.total, f.current), (0, 0));
        assert_eq!(f.html, "<p>x</p>");
    }

    #[test]
    fn consulta_de_formulario() {
        assert_eq!(
            parse_query(Some("q=pre%C3%A7o+de+refer%C3%AAncia&i=3")),
            ("preço de referência".into(), 3)
        );
        assert_eq!(parse_query(Some("q=a%2")), ("a%2".into(), 1));
        assert_eq!(parse_query(None), (String::new(), 1));
        assert_eq!(form_encode("preço de R$"), "pre%C3%A7o+de+R%24");
    }
}
