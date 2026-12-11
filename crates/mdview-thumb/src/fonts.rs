//! Fontes do sistema para a miniatura (carregadas uma vez por processo).

use fontdue::{Font, FontSettings};
use std::path::{Path, PathBuf};

pub struct Fonts {
    pub regular: Font,
    pub bold: Font,
    pub italic: Font,
    pub mono: Font,
    /// Fontes reserva para caracteres ausentes nas demais (símbolos, emojis).
    pub fallbacks: Vec<Font>,
}

impl Fonts {
    /// Segoe UI e Consolas no Windows; Inter/DejaVu/Liberation em outros sistemas.
    pub fn system() -> Option<Fonts> {
        let dirs = font_dirs();
        let find = |names: &[&str]| -> Option<Font> {
            names.iter().find_map(|name| {
                dirs.iter()
                    .map(|d| d.join(name))
                    .find(|p| p.is_file())
                    .and_then(|p| load(&p))
            })
        };
        let regular = find(&[
            "segoeui.ttf",
            "Inter-Regular.otf",
            "DejaVuSans.ttf",
            "LiberationSans-Regular.ttf",
        ])?;
        let bold = find(&[
            "seguisb.ttf",
            "segoeuib.ttf",
            "Inter-SemiBold.otf",
            "DejaVuSans-Bold.ttf",
            "LiberationSans-Bold.ttf",
        ])
        .or_else(|| find(&["segoeui.ttf", "DejaVuSans.ttf"]))?;
        let italic = find(&[
            "segoeuii.ttf",
            "Inter-Italic.otf",
            "DejaVuSans-Oblique.ttf",
            "LiberationSans-Italic.ttf",
        ])
        .or_else(|| find(&["segoeui.ttf", "DejaVuSans.ttf"]))?;
        let mono = find(&[
            "consola.ttf",
            "CascadiaMono.ttf",
            "DejaVuSansMono.ttf",
            "LiberationMono-Regular.ttf",
        ])?;
        let fallbacks = [
            "seguisym.ttf",
            "seguiemj.ttf",
            "cambria.ttc",
            "DejaVuSans.ttf",
            "NotoSansMath-Regular.ttf",
        ]
        .iter()
        .filter_map(|name| find(&[name]))
        .collect();
        Some(Fonts {
            regular,
            bold,
            italic,
            mono,
            fallbacks,
        })
    }
}

fn load(path: &Path) -> Option<Font> {
    let data = std::fs::read(path).ok()?;
    Font::from_bytes(data, FontSettings::default()).ok()
}

fn font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if cfg!(windows) {
        let windir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        dirs.push(windir.join("Fonts"));
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join(r"Microsoft\Windows\Fonts"));
        }
    } else {
        for d in [
            "/usr/share/fonts/opentype/inter",
            "/usr/share/fonts/truetype/dejavu",
            "/usr/share/fonts/truetype/liberation",
            "/usr/share/fonts/truetype/liberation2",
            "/Library/Fonts",
            "/System/Library/Fonts/Supplemental",
        ] {
            dirs.push(PathBuf::from(d));
        }
    }
    dirs
}
