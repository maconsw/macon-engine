//! SPIKE E6b.0 (không merge): kiểm font test có shaping + raster được trong cosmic-text/swash.
//! `cargo run --release --example e6b_fonts -- <thư mục chứa font>`

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, SwashContent, fontdb,
};

fn run(dir: &str, file: &str, label: &str, text: &str) {
    let data = std::fs::read(format!("{dir}/{file}")).expect("font");
    let mut db = fontdb::Database::new();
    db.load_font_data(data);
    println!("{file}: faces={}", db.len());
    let fam = db.faces().next().and_then(|f| f.families.first().map(|x| x.0.clone())).unwrap_or_default();
    let mut fs = FontSystem::new_with_locale_and_db("en-US".into(), db);
    let mut b = Buffer::new(&mut fs, Metrics::new(32.0, 40.0));
    b.set_size(None, None);
    let attrs = Attrs::new().family(Family::Name(&fam));
    b.set_text(text, &attrs, Shaping::Advanced, None);
    b.shape_until_scroll(&mut fs, false);
    let mut cache = SwashCache::new();
    let (mut glyphs, mut missing, mut inked, mut mask, mut color, mut sub, mut none) = (0, 0, 0, 0, 0, 0, 0);
    let mut width = 0.0f32;
    let mut order = Vec::new();
    let mut xs: Vec<String> = Vec::new();
    let mut dims = Vec::new();
    let rtl = b.lines.first().and_then(|l| l.shape_opt().as_ref().map(|s| s.rtl));
    for run in b.layout_runs() {
        width = width.max(run.line_w);
        for g in run.glyphs {
            glyphs += 1;
            if g.glyph_id == 0 {
                missing += 1;
            }
            order.push((g.start, g.end));
            xs.push(format!("{:.0}", g.x));
            let p = g.physical((0.0, 0.0), 1.0);
            match cache.get_image_uncached(&mut fs, p.cache_key) {
                Some(img) => {
                    dims.push((img.placement.width, img.placement.height, img.data.len()));
                    if img.data.iter().any(|v| *v != 0) {
                        inked += 1;
                    }
                    match img.content {
                        SwashContent::Mask => mask += 1,
                        SwashContent::Color => color += 1,
                        SwashContent::SubpixelMask => sub += 1,
                    }
                }
                None => none += 1,
            }
        }
    }
    println!(
        "{label:14} fam={fam:?} glyphs={glyphs} missing={missing} width={width:.1} img: inked={inked} mask={mask} color={color} subpx={sub} none={none}\n               clusters={:?}\n               x={:?} rtl={rtl:?} img(w,h,len)={:?}",
        &order[..order.len().min(8)], &xs[..xs.len().min(8)], &dims[..dims.len().min(3)]
    );
}

fn main() {
    let dir = std::env::args().nth(1).expect("thư mục font");
    run(&dir, "arabic.ttf", "arabic", "مرحبا بالعالم لا");
    run(&dir, "hebrew.ttf", "hebrew", "שלום עולם");
    run(&dir, "deva.ttf", "devanagari", "हिन्दी क्षत्रिय कि");
    run(&dir, "thai.ttf", "thai", "สวัสดีชาวโลก ที่นี่");
    run(&dir, "cjk.ttf", "cjk", "你好，世界！日本語のテスト");
    run(&dir, "colr-v0.ttf", "colr-v0", "\u{E000}\u{E000}");
    run(&dir, "sbix.ttf", "sbix", "\u{E000}\u{E000}");
    run(&dir, "emoji-colrv1.ttf", "emoji-colrv1", "😀❤️👍👨‍👩‍👧🇻🇳🏳️‍🌈");
    run(&dir, "emoji-cbdt.ttf", "emoji-cbdt", "😀❤️👍👨‍👩‍👧🇻🇳🏳️‍🌈");
}
