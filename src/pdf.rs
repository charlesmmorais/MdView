//! Exportar para PDF com o próprio WebView2 (`ICoreWebView2_7::PrintToPdf`).
//!
//! Usa a folha de estilos de impressão da página (sem barra, sem sumário),
//! imprime as cores de fundo (blocos de código, tabelas) e omite o cabeçalho e o
//! rodapé de navegador (data, URL interna).

use crate::UserEvent;
use mdview_core::Lang;
use std::path::{Path, PathBuf};
use tao::event_loop::EventLoopProxy;
use webview2_com::{
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_2, ICoreWebView2_7, ICoreWebView2Environment6,
    },
    PrintToPdfCompletedHandler,
};
use windows::core::{HSTRING, Interface};
use wry::{WebView, WebViewExtWindows};

/// Começa a gerar o PDF; o resultado chega como `UserEvent::PdfDone`.
pub fn export(
    webview: &WebView,
    target: PathBuf,
    proxy: EventLoopProxy<UserEvent>,
) -> Result<(), String> {
    let err = |e: windows::core::Error| e.message().to_string();
    unsafe {
        let core = webview.controller().CoreWebView2().map_err(err)?;
        let settings = core
            .cast::<ICoreWebView2_2>()
            .and_then(|c| c.Environment())
            .and_then(|env| env.cast::<ICoreWebView2Environment6>())
            .and_then(|env| env.CreatePrintSettings())
            .ok();
        if let Some(s) = &settings {
            let _ = s.SetShouldPrintBackgrounds(true);
            let _ = s.SetShouldPrintHeaderAndFooter(false);
        }
        let core7: ICoreWebView2_7 = core.cast().map_err(err)?;
        let done_path = target.clone();
        let handler = PrintToPdfCompletedHandler::create(Box::new(move |result, ok| {
            let _ = proxy.send_event(UserEvent::PdfDone(done_path, result.is_ok() && ok));
            Ok(())
        }));
        core7
            .PrintToPdf(
                &HSTRING::from(target.as_os_str()),
                settings.as_ref(),
                &handler,
            )
            .map_err(err)?;
    }
    Ok(())
}

/// Abre o PDF gerado no leitor padrão.
pub fn open(path: &Path) {
    use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    use windows::core::{PCWSTR, w};
    let file = HSTRING::from(path.as_os_str());
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &file,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
}

pub fn report_failure(lang: Lang, detail: &str) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(mdview_core::APP)
        .set_description(format!("{}\n\n{detail}", lang.t().pdf_failed))
        .show();
}
