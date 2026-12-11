//! Gera a miniatura de um .md como PNG, para conferência.
//! Uso: cargo run -p mdview-thumb --example thumb -- arquivo.md saida.png [altura]
fn main() {
    let mut args = std::env::args().skip(1);
    let input = args.next().expect("arquivo .md");
    let output = args.next().expect("saida.png");
    let height: u32 = args.next().and_then(|h| h.parse().ok()).unwrap_or(512);
    let md = std::fs::read_to_string(&input).expect("leitura");
    let fonts = mdview_thumb::Fonts::system().expect("fontes do sistema");
    let t = std::time::Instant::now();
    let img = mdview_thumb::render(&md, height, &fonts).expect("render");
    eprintln!("{}x{} em {:?}", img.width, img.height, t.elapsed());
    let pixmap = resvg::tiny_skia::Pixmap::from_vec(
        img.rgba,
        resvg::tiny_skia::IntSize::from_wh(img.width, img.height).unwrap(),
    )
    .unwrap();
    pixmap.save_png(&output).expect("png");
}
