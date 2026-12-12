//! Núcleo compartilhado do MdView: renderização, protocolo `mdv://`, idiomas
//! e integração com o sistema. Usado pelo aplicativo e pela prévia do Explorer.

pub mod find;
pub mod i18n;
pub mod protocol;
pub mod render;

pub use i18n::{Lang, Strings};

pub const APP: &str = "MdView";

/// CLSID do manipulador de prévia (`mdview_preview.dll`).
pub const PREVIEW_CLSID: &str = "{0E2AC344-411D-4E55-A919-E5DF8650E987}";
pub const PREVIEW_CLSID_U128: u128 = 0x0E2AC344_411D_4E55_A919_E5DF8650E987;

/// CLSID do provedor de miniaturas (na mesma DLL).
pub const THUMB_CLSID: &str = "{8EF9D25F-C8B9-4356-B0E8-CB527039D02E}";
pub const THUMB_CLSID_U128: u128 = 0x8EF9D25F_C8B9_4356_B0E8_CB527039D02E;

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

/// Abre um link externo no programa padrão (navegador, e-mail).
///
/// Por segurança, só `http`, `https` e `mailto`: um documento não pode fazer o
/// MdView executar arquivos locais (`file:`) ou protocolos arbitrários.
pub fn open_external(url: &str) {
    let lower = url.trim_start().to_ascii_lowercase();
    if !["http://", "https://", "mailto:"]
        .iter()
        .any(|p| lower.starts_with(p))
    {
        return;
    }
    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        use windows::core::{HSTRING, PCWSTR, w};
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

#[cfg(test)]
mod tests {
    #[test]
    fn so_links_web_e_email() {
        // Esquemas locais são ignorados (não abrem nada, não entram em pânico).
        super::open_external("file:///C:/Windows/System32/calc.exe");
        super::open_external("ms-settings:");
        super::open_external("javascript:alert(1)");
    }
}
