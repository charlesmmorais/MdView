//! Integração com o Explorer (somente HKCU — não exige administrador).
//!
//! Cria o ProgId `MdView.Markdown`, associa-o a `.md` / `.markdown` em
//! "Abrir com" e, se a extensão ainda não tiver programa padrão, torna-o padrão.

use std::io;
use winreg::{RegKey, enums::*};

const PROGID: &str = "MdView.Markdown";
const EXTS: [&str; 3] = [".md", ".markdown", ".mdown"];

pub fn register() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let exe = exe.to_string_lossy();
    let exe_name = std::path::Path::new(exe.as_ref())
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "mdview.exe".into());
    let classes = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(r"Software\Classes")?
        .0;
    let open_cmd = format!("\"{exe}\" \"%1\"");

    // ProgId
    let (prog, _) = classes.create_subkey(PROGID)?;
    prog.set_value("", &"Documento Markdown")?;
    prog.create_subkey("DefaultIcon")?
        .0
        .set_value("", &format!("\"{exe}\",0"))?;
    prog.create_subkey(r"shell\open\command")?
        .0
        .set_value("", &open_cmd)?;

    // Entrada de aplicativo (nome amigável em "Abrir com")
    let (app, _) = classes.create_subkey(format!(r"Applications\{exe_name}"))?;
    app.set_value("FriendlyAppName", &"MdView")?;
    app.create_subkey(r"shell\open\command")?
        .0
        .set_value("", &open_cmd)?;
    let (types, _) = app.create_subkey("SupportedTypes")?;

    for ext in EXTS {
        types.set_value(ext, &"")?;
        let (k, _) = classes.create_subkey(ext)?;
        k.create_subkey("OpenWithProgids")?
            .0
            .set_value(PROGID, &"")?;
        let current: String = k.get_value("").unwrap_or_default();
        if current.is_empty() {
            k.set_value("", &PROGID)?;
        }
        if k.get_value::<String, _>("Content Type").is_err() {
            k.set_value("Content Type", &"text/markdown")?;
            k.set_value("PerceivedType", &"text")?;
        }
    }
    Ok(())
}

pub fn unregister() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let exe_name = exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let classes = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Software\Classes", KEY_ALL_ACCESS)?;

    let _ = classes.delete_subkey_all(PROGID);
    let _ = classes.delete_subkey_all(format!(r"Applications\{exe_name}"));
    for ext in EXTS {
        if let Ok(k) = classes.open_subkey_with_flags(ext, KEY_ALL_ACCESS) {
            if let Ok(owp) = k.open_subkey_with_flags("OpenWithProgids", KEY_ALL_ACCESS) {
                let _ = owp.delete_value(PROGID);
            }
            if k.get_value::<String, _>("")
                .map(|v| v == PROGID)
                .unwrap_or(false)
            {
                let _ = k.delete_value("");
            }
        }
    }
    Ok(())
}
