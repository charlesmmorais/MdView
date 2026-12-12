//! Gera a página HTML completa de um .md (útil para conferir a renderização num navegador).
//! Uso: cargo run -p mdview-core --example math -- arquivo.md [busca] > saida.html
fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("arquivo .md");
    let query = args.next();
    let md = std::fs::read_to_string(&path).expect("leitura");
    let lang = mdview_core::Lang::detect();
    let html = match &query {
        Some(q) => {
            let tb = mdview_core::render::Toolbar {
                doc_url: "doc.html",
                query: q,
                index: 2,
                pdf: true,
            };
            mdview_core::render::page_with("teste", &md, lang, false, Some(&tb))
        }
        None => mdview_core::render::page("teste", &md, lang, false),
    };
    print!("{html}");
}
