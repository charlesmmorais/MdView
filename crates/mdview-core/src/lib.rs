//! Núcleo compartilhado do MdView: renderização, protocolo `mdv://`, idiomas
//! e integração com o sistema. Usado pelo aplicativo e pela prévia do Explorer.

pub mod i18n;
pub mod protocol;
pub mod render;

pub use i18n::{Lang, Strings};

pub const APP: &str = "MdView";

/// CLSID do manipulador de prévia (`mdview_preview.dll`).
pub const PREVIEW_CLSID: &str = "{0E2AC344-411D-4E55-A919-E5DF8650E987}";
pub const PREVIEW_CLSID_U128: u128 = 0x0E2AC344_411D_4E55_A919_E5DF8650E987;

/// Cor de fundo para evitar o "flash" branco antes da página carregar.
pub fn background(dark: bool) -> (u8, u8, u8, u8) {
    if dark {
        (13, 17, 23, 255)
    } else {
        (255, 255, 255, 255)
    }
}

/// O Windows está em modo escuro para aplicativos?
pub fn system_dark() -> bool {
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
            .map(|v| v == 0)
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    false
}

/// Pasta de dados do MdView: `%LOCALAPPDATA%\\MdView`.
pub fn data_dir() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(APP))
}

/// Pasta de dados do WebView2 (gravável mesmo quando o executável está em
/// `Program Files` ou roda dentro do `prevhost.exe` do Explorer).
pub fn webview_data_dir(kind: &str) -> Option<std::path::PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(
        std::path::PathBuf::from(base)
            .join(APP)
            .join("WebView2")
            .join(kind),
    )
}

/// Abre um link no programa padrão do sistema (navegador, e-mail...).
pub fn open_external(url: &str) {
    #[cfg(windows)]
    let cmd = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let cmd = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = std::process::Command::new("xdg-open").arg(url).spawn();
    let _ = cmd;
}
