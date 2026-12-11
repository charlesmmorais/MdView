//! Embute metadados de versão e autoria na DLL (aparecem em Propriedades → Detalhes).
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "MdView")
            .set(
                "FileDescription",
                "MdView — Markdown preview handler for File Explorer",
            )
            .set("CompanyName", "Charles Morais Magalhães")
            .set("LegalCopyright", "© 2026 Charles Morais Magalhães · MIT")
            .set("OriginalFilename", "mdview_preview.dll");
        res.compile().expect("falha ao embutir recursos do Windows");
    }
}
