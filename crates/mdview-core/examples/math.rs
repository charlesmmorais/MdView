//! Gera a página HTML completa de um .md (útil para conferir a renderização num navegador).
//! Uso: cargo run -p mdview-core --example math -- arquivo.md > saida.html
fn main() {
    let path = std::env::args().nth(1).expect("arquivo .md");
    let md = std::fs::read_to_string(&path).expect("leitura");
    print!(
        "{}",
        mdview_core::render::page("teste", &md, mdview_core::Lang::Pt, false)
    );
}
