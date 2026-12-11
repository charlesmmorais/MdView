//! Integração com o Explorer (somente HKCU — não exige administrador).
//!
//! - ProgId `MdView.Markdown` e entrada em "Abrir com" para `.md` / `.markdown` / `.mdown`;
//! - manipulador de prévia (`mdview_preview.dll`) para o painel de visualização.

use mdview_core::{Lang, PREVIEW_CLSID, THUMB_CLSID};
use std::io;
use winreg::{RegKey, enums::*};

const PROGID: &str = "MdView.Markdown";
const EXTS: [&str; 3] = [".md", ".markdown", ".mdown"];
const PREVIEW_DLL: &str = "mdview_preview.dll";
const PREVIEW_NAME: &str = "MdView Markdown Preview";
/// Chave padrão do Windows para manipuladores de prévia.
const PREVIEW_SHELLEX: &str = r"shellex\{8895b1c6-b41f-4c1c-a562-0d564250836f}";
/// AppID próprio da prévia: `DllSurrogate` vazio faz o COM hospedar a DLL no
/// `dllhost.exe`, em integridade normal. O `prevhost.exe` padrão roda em baixa
/// integridade, onde o WebView2 não consegue criar sua janela.
const PREVIEW_APPID: &str = "{EF02E8CD-407A-474B-B715-C66F2B56D192}";
const PREVIEW_HANDLERS: &str = r"Software\Microsoft\Windows\CurrentVersion\PreviewHandlers";
const THUMB_NAME: &str = "MdView Markdown Thumbnail";
/// Chave padrão do Windows para provedores de miniatura (IThumbnailProvider).
const THUMB_SHELLEX: &str = r"shellex\{e357fccd-a995-4576-b01f-234630154e96}";
/// Filtro de texto puro do Windows Search: indexa o conteúdo como texto.
const TEXT_FILTER: &str = "{5e941d80-bf96-11cd-b579-08002b30bfeb}";
/// Marca que a busca foi ativada pelo MdView (para desativar só o que é nosso).
const SEARCH_MARK: &str = "MdViewSearch";

/// Registra o MdView. Retorna `true` se a prévia também foi registrada.
pub fn register(lang: Lang) -> io::Result<bool> {
    let exe = std::env::current_exe()?;
    let exe_s = exe.to_string_lossy();
    let exe_name = exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "mdview.exe".into());
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu.create_subkey(r"Software\Classes")?.0;
    let open_cmd = format!("\"{exe_s}\" \"%1\"");

    // ProgId
    let (prog, _) = classes.create_subkey(PROGID)?;
    prog.set_value("", &lang.t().document_type)?;
    prog.create_subkey("DefaultIcon")?
        .0
        .set_value("", &format!("\"{exe_s}\",0"))?;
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

    // Prévia no painel de visualização
    let dll = exe.with_file_name(PREVIEW_DLL);
    if !dll.is_file() {
        return Ok(false);
    }
    let (clsid, _) = classes.create_subkey(format!(r"CLSID\{PREVIEW_CLSID}"))?;
    clsid.set_value("", &PREVIEW_NAME)?;
    clsid.set_value("DisplayName", &PREVIEW_NAME)?;
    clsid.set_value("AppID", &PREVIEW_APPID)?;
    let _ = clsid.delete_value("DisableLowILProcessIsolation"); // resquício da 0.2 de testes
    let (appid, _) = classes.create_subkey(format!(r"AppID\{PREVIEW_APPID}"))?;
    appid.set_value("", &PREVIEW_NAME)?;
    appid.set_value("DllSurrogate", &"")?;
    let (server, _) = clsid.create_subkey("InprocServer32")?;
    server.set_value("", &dll.to_string_lossy().as_ref())?;
    server.set_value("ThreadingModel", &"Apartment")?;

    for key in EXTS.iter().copied().chain([PROGID]) {
        classes
            .create_subkey(format!(r"{key}\{PREVIEW_SHELLEX}"))?
            .0
            .set_value("", &PREVIEW_CLSID)?;
    }
    hkcu.create_subkey(PREVIEW_HANDLERS)?
        .0
        .set_value(PREVIEW_CLSID, &PREVIEW_NAME)?;

    // Miniaturas no Explorer (mesma DLL; roda isolada num dllhost do próprio Windows).
    let (thumb, _) = classes.create_subkey(format!(r"CLSID\{THUMB_CLSID}"))?;
    thumb.set_value("", &THUMB_NAME)?;
    let (server, _) = thumb.create_subkey("InprocServer32")?;
    server.set_value("", &dll.to_string_lossy().as_ref())?;
    server.set_value("ThreadingModel", &"Both")?;
    for key in EXTS.iter().copied().chain([PROGID]) {
        classes
            .create_subkey(format!(r"{key}\{THUMB_SHELLEX}"))?
            .0
            .set_value("", &THUMB_CLSID)?;
    }
    Ok(true)
}

/// O MdView já está integrado ao Explorer, apontando para este executável?
pub fn is_registered() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(format!(r"Software\Classes\{PROGID}\shell\open\command"))
        .and_then(|k| k.get_value::<String, _>(""))
        .is_ok_and(|cmd| {
            cmd.to_lowercase()
                .contains(&exe.to_string_lossy().to_lowercase())
        })
}

pub fn unregister() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let exe_name = exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu.open_subkey_with_flags(r"Software\Classes", KEY_ALL_ACCESS)?;

    let _ = classes.delete_subkey_all(PROGID);
    let _ = classes.delete_subkey_all(format!(r"Applications\{exe_name}"));
    let _ = classes.delete_subkey_all(format!(r"CLSID\{PREVIEW_CLSID}"));
    let _ = classes.delete_subkey_all(format!(r"AppID\{PREVIEW_APPID}"));
    let _ = classes.delete_subkey_all(format!(r"CLSID\{THUMB_CLSID}"));
    if let Ok(prog) = classes.open_subkey_with_flags(PROGID, KEY_ALL_ACCESS) {
        let _ = prog.delete_subkey_all(THUMB_SHELLEX);
    }
    if let Ok(h) = hkcu.open_subkey_with_flags(PREVIEW_HANDLERS, KEY_ALL_ACCESS) {
        let _ = h.delete_value(PREVIEW_CLSID);
    }
    for ext in EXTS {
        let Ok(k) = classes.open_subkey_with_flags(ext, KEY_ALL_ACCESS) else {
            continue;
        };
        if let Ok(owp) = k.open_subkey_with_flags("OpenWithProgids", KEY_ALL_ACCESS) {
            let _ = owp.delete_value(PROGID);
        }
        if k.get_value::<String, _>("").is_ok_and(|v| v == PROGID) {
            let _ = k.delete_value("");
        }
        let ours = k
            .open_subkey(PREVIEW_SHELLEX)
            .and_then(|s| s.get_value::<String, _>(""))
            .is_ok_and(|v| v.eq_ignore_ascii_case(PREVIEW_CLSID));
        if ours {
            let _ = k.delete_subkey_all(PREVIEW_SHELLEX);
        }
        let ours = k
            .open_subkey(THUMB_SHELLEX)
            .and_then(|s| s.get_value::<String, _>(""))
            .is_ok_and(|v| v.eq_ignore_ascii_case(THUMB_CLSID));
        if ours {
            let _ = k.delete_subkey_all(THUMB_SHELLEX);
        }
    }
    Ok(())
}

// ───────────────────────── busca no conteúdo ─────────────────────────
//
// O indexador do Windows roda como sistema e só enxerga associações da máquina
// (HKLM), por isso esta parte exige administrador.

/// A busca do Windows já indexa o conteúdo dos arquivos .md?
pub fn search_enabled() -> bool {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Classes\.md\PersistentHandler")
        .and_then(|k| k.get_value::<String, _>(""))
        .is_ok_and(|v| v.eq_ignore_ascii_case(TEXT_FILTER))
}

/// Ativa ou desativa a indexação do conteúdo (precisa de administrador).
pub fn set_search(on: bool) -> io::Result<()> {
    let classes = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"SOFTWARE\Classes", KEY_ALL_ACCESS)?;
    for ext in EXTS {
        if on {
            let (k, _) = classes.create_subkey(ext)?;
            let current: Option<String> = k
                .open_subkey("PersistentHandler")
                .and_then(|h| h.get_value(""))
                .ok();
            if current
                .as_deref()
                .is_none_or(|v| v.eq_ignore_ascii_case(TEXT_FILTER))
            {
                k.create_subkey("PersistentHandler")?
                    .0
                    .set_value("", &TEXT_FILTER)?;
                k.set_value(SEARCH_MARK, &1u32)?;
            }
        } else if let Ok(k) = classes.open_subkey_with_flags(ext, KEY_ALL_ACCESS) {
            if k.get_value::<u32, _>(SEARCH_MARK).is_ok() {
                let _ = k.delete_subkey_all("PersistentHandler");
                let _ = k.delete_value(SEARCH_MARK);
            }
        }
    }
    Ok(())
}

/// Executa o próprio MdView como administrador (pedido do UAC) e espera o fim.
/// Devolve `Ok(true)` se o processo elevado terminou com sucesso.
pub fn run_elevated(args: &str) -> io::Result<bool> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        UI::{
            Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
            WindowsAndMessaging::SW_HIDE,
        },
    };
    use windows::core::{HSTRING, w};

    let exe = HSTRING::from(std::env::current_exe()?.as_os_str());
    let params = HSTRING::from(args);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: windows::core::PCWSTR(exe.as_ptr()),
        lpParameters: windows::core::PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // Recusar o UAC devolve erro (operação cancelada pelo usuário).
    unsafe { ShellExecuteExW(&mut info) }.map_err(|e| io::Error::other(e.message()))?;
    if info.hProcess.is_invalid() {
        return Ok(false);
    }
    let mut code = 1u32;
    unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
    }
    Ok(code == 0)
}

/// Ativa/desativa a busca: direto se já for administrador, senão pede elevação.
pub fn toggle_search(on: bool) -> io::Result<()> {
    match set_search(on) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
            let flag = if on {
                "--enable-search --silent"
            } else {
                "--disable-search --silent"
            };
            if run_elevated(flag)? {
                Ok(())
            } else {
                Err(io::Error::other("elevated process failed"))
            }
        }
        Err(e) => Err(e),
    }
}

/// Avisa o Explorer de que as associações mudaram (ícones, miniaturas, prévia).
pub fn notify_shell() {
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}
