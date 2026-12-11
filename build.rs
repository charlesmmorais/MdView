//! Embute ícone e metadados de versão no executável do Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/mdview.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/mdview.ico")
            .set("ProductName", "MdView")
            .set("FileDescription", "MdView — Markdown viewer")
            .set("CompanyName", "Charles Morais Magalhães")
            .set("LegalCopyright", "© 2026 Charles Morais Magalhães · MIT")
            .set("OriginalFilename", "mdview.exe");
        res.compile().expect("falha ao embutir recursos do Windows");
    }
}
