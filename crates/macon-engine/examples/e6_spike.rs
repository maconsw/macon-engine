//! SPIKE E6.S (không merge, không phải API): thử cosmic-text 0.19 bằng mã chạy thật.
//! `cargo run --release --example e6_spike`. Dùng font hệ thống Windows chỉ trong spike này.

use cosmic_text::{
    Affinity, Attrs, Buffer, Color, Cursor, Family, FontSystem, Metrics, Shaping, SwashCache,
    fontdb,
};

const BE_VN: &[u8] = include_bytes!("../tests/fonts/BeVietnamPro-Regular.ttf");

fn win(name: &str) -> Option<Vec<u8>> {
    std::fs::read(format!("C:/Windows/Fonts/{name}")).ok()
}

fn system(fonts: Vec<Vec<u8>>) -> FontSystem {
    let mut db = fontdb::Database::new();
    for f in fonts {
        db.load_font_data(f);
    }
    FontSystem::new_with_locale_and_db("en-US".into(), db)
}

fn family_of(fs: &FontSystem, id: fontdb::ID) -> String {
    fs.db()
        .face(id)
        .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
        .unwrap_or_default()
}

fn shaped(fs: &mut FontSystem, spans: &[(&str, Attrs)], size: f32, width: Option<f32>) -> Buffer {
    let mut b = Buffer::new(fs, Metrics::new(size, size * 1.25));
    b.set_size(width, None);
    let def = Attrs::new();
    b.set_rich_text(spans.iter().cloned(), &def, Shaping::Advanced, None);
    b.shape_until_scroll(fs, false);
    b
}

fn glyph_rows(b: &Buffer) -> Vec<(usize, usize, u16, f32, f32)> {
    b.layout_runs()
        .flat_map(|r| r.glyphs.iter().map(|g| (g.start, g.end, g.glyph_id, g.x, g.w)))
        .collect()
}

fn width(b: &Buffer) -> f32 {
    b.layout_runs().map(|r| r.line_w).fold(0.0, f32::max)
}

fn q1(fs: &mut FontSystem) {
    println!("\n== Q1: span trong MỘT lần shaping? ==");
    let a = Attrs::new();
    let red = Attrs::new().color(Color::rgb(255, 0, 0));
    let big = Attrs::new().metrics(Metrics::new(28.0, 35.0));
    for text in ["AVAVAV To", "office ffi", "Việt"] {
        let (l, r) = text.split_at(text.char_indices().nth(2).unwrap().0);
        let one = shaped(fs, &[(text, a.clone())], 20.0, None);
        let color = shaped(fs, &[(l, a.clone()), (r, red.clone())], 20.0, None);
        let size = shaped(fs, &[(l, a.clone()), (r, big.clone())], 20.0, None);
        println!(
            "{text:12} 1 span: n={} w={:.3} | tách màu giữa: n={} w={:.3} same_glyphs={} | tách cỡ: n={} w={:.3}",
            glyph_rows(&one).len(),
            width(&one),
            glyph_rows(&color).len(),
            width(&color),
            glyph_rows(&one).iter().map(|g| (g.0, g.1, g.2)).collect::<Vec<_>>()
                == glyph_rows(&color).iter().map(|g| (g.0, g.1, g.2)).collect::<Vec<_>>(),
            glyph_rows(&size).len(),
            width(&size)
        );
    }
    // Ligature thật: tìm font có liga cho "ffi" (số glyph < 3).
    for name in ["segoeui.ttf", "arial.ttf", "times.ttf", "tahoma.ttf"] {
        let Some(data) = win(name) else { continue };
        let mut f = system(vec![data]);
        let one = shaped(&mut f, &[("ffi fi fl", Attrs::new())], 24.0, None);
        let split = shaped(
            &mut f,
            &[("f", Attrs::new()), ("fi fi fl", Attrs::new().color(Color::rgb(255, 0, 0)))],
            24.0,
            None,
        );
        println!(
            "{name}: 'ffi fi fl' 1 span n={} ; tách màu sau chữ f đầu n={}",
            glyph_rows(&one).len(),
            glyph_rows(&split).len()
        );
    }
    // Ligature bắt buộc / nối chữ Ả Rập qua ranh giới span (Arial): lam+alef, và dạng nối.
    if let Some(arial) = win("arial.ttf") {
        let mut f = system(vec![arial]);
        for text in ["\u{0644}\u{0627}", "\u{0628}\u{064A}\u{062A}"] {
            let cut = text.char_indices().nth(1).unwrap().0;
            let (l, r) = text.split_at(cut);
            let one = shaped(&mut f, &[(text, Attrs::new())], 24.0, None);
            let color = shaped(&mut f, &[(l, Attrs::new()), (r, Attrs::new().color(Color::rgb(255, 0, 0)))], 24.0, None);
            let size = shaped(&mut f, &[(l, Attrs::new()), (r, Attrs::new().metrics(Metrics::new(40.0, 50.0)))], 24.0, None);
            let ids = |b: &Buffer| glyph_rows(b).iter().map(|g| g.2).collect::<Vec<_>>();
            println!(
                "Ả Rập {text:?}: 1 span glyph_ids={:?} w={:.2} | đổi màu giữa: {:?} w={:.2} | đổi cỡ giữa: {:?} w={:.2}",
                ids(&one), width(&one), ids(&color), width(&color), ids(&size), width(&size)
            );
        }
    }
    // NFD: dấu tổ hợp qua ranh giới span (đổi màu giữa chữ gốc và dấu).
    let nfd = "Vie\u{0302}\u{0323}t";
    let one = shaped(fs, &[(nfd, a.clone())], 20.0, None);
    let (l, r) = nfd.split_at("Vie".len());
    let split = shaped(fs, &[(l, a.clone()), (r, red.clone())], 20.0, None);
    println!(
        "NFD qua ranh giới (đổi màu): 1 span n={} w={:.3}; tách n={} w={:.3}",
        glyph_rows(&one).len(),
        width(&one),
        glyph_rows(&split).len(),
        width(&split)
    );
    println!("  1 span {:?}\n  tách   {:?}", glyph_rows(&one), glyph_rows(&split));
}

fn q2(fs: &mut FontSystem) {
    println!("\n== Q2: hướng đoạn ==");
    for text in ["abc", "אבג", "123", "abc אבג", "אבג abc", "\u{200F}abc", "\u{200E}אבג"] {
        let b = shaped(fs, &[(text, Attrs::new())], 20.0, None);
        let runs: Vec<_> = b
            .layout_runs()
            .map(|r| (r.rtl, r.glyphs.iter().map(|g| g.level.number()).collect::<Vec<_>>()))
            .collect();
        println!("{text:?}: {runs:?}");
    }
    println!("API công khai đặt hướng đoạn: xem ghi chú trong báo cáo (grep Direction ở cosmic-text).");
}

fn q3(fs: &mut FontSystem) {
    println!("\n== Q3: caret, affinity, hit test, vùng chọn ==");
    let text = "abc אבג def";
    let mut b = shaped(fs, &[(text, Attrs::new())], 20.0, None);
    let run = b.layout_runs().next().unwrap();
    println!("run.rtl={} line_w={:.2} line_top={} h={}", run.rtl, run.line_w, run.line_top, run.line_height);
    let y_mid = run.line_top + run.line_height / 2.0;
    let mut ok = 0;
    let mut total = 0;
    for (i, _) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        for aff in [Affinity::Before, Affinity::After] {
            let c = Cursor::new_with_affinity(0, i, aff);
            let x = b.layout_runs().next().unwrap().cursor_position(&c);
            let hit = x.and_then(|x| b.hit(x + 0.01, y_mid));
            total += 1;
            if hit.map(|h| h.index) == Some(i) {
                ok += 1;
            }
            println!("  i={i:2} {aff:?}: caret x={x:?} hit→{:?}", hit.map(|h| (h.index, h.affinity)));
        }
    }
    println!("khứ hồi caret→hit đúng index: {ok}/{total}");
    // Vùng chọn logic qua ranh giới LTR/RTL: nhiều đoạn?
    let (s, e) = (Cursor::new(0, 2), Cursor::new(0, 13));
    let spans: Vec<_> = b.layout_runs().next().unwrap().highlight(s, e).collect();
    println!("highlight logic 2..13 → {} đoạn: {:?}", spans.len(), spans);
    let spans3: Vec<_> = b.layout_runs().next().unwrap().highlight(Cursor::new(0, 6), Cursor::new(0, 13)).collect();
    println!("highlight logic 6..13 (giữa chữ Do Thái tới sau 'de') → {} đoạn: {:?}", spans3.len(), spans3);
    let spans2: Vec<_> = b.layout_runs().next().unwrap().highlight(Cursor::new(0, 4), Cursor::new(0, 8)).collect();
    println!("highlight chỉ trong chữ Do Thái 4..8 → {spans2:?}");
    // Xuống dòng: cùng index ở cuối dòng/đầu dòng sau, affinity.
    let wrapped = shaped(fs, &[("aaaa bbbb cccc", Attrs::new())], 20.0, Some(70.0));
    for r in wrapped.layout_runs() {
        println!(
            "  dòng: top={} glyph[start..end]={:?}",
            r.line_top,
            r.glyphs.first().map(|g| g.start).zip(r.glyphs.last().map(|g| g.end))
        );
    }
    let at = 5; // vị trí giữa "aaaa " và "bbbb"
    for aff in [Affinity::Before, Affinity::After] {
        let c = Cursor::new_with_affinity(0, at, aff);
        println!("  wrap index {at} {aff:?}: Buffer::cursor_position = {:?}", wrapped.cursor_position(&c));
    }
    for aff in [Affinity::Before, Affinity::After] {
        let c = Cursor::new_with_affinity(0, at, aff);
        let per_run: Vec<_> = wrapped
            .layout_runs()
            .map(|r| (r.line_top, r.cursor_position(&c)))
            .collect();
        println!("  wrap index {at} {aff:?}: từng run cursor_position = {per_run:?}");
    }
    for x in [1000.0_f32, -5.0] {
        println!("  hit(x={x}, y=12) trên dòng 1 → {:?}", wrapped.hit(x, 12.0).map(|h| (h.index, h.affinity)));
    }
    println!("  hit(10, y=-5)={:?} hit(10, y=9999)={:?}", wrapped.hit(10.0, -5.0).map(|h| h.index), wrapped.hit(10.0, 9999.0).map(|h| h.index));
    let _ = &mut b;
}

fn q4() {
    println!("\n== Q4: font từ bộ nhớ, thứ tự fallback, glyph thiếu ==");
    // Chỉ Be Vietnam Pro: chữ Ả Rập → .notdef?
    let mut only = system(vec![BE_VN.to_vec()]);
    let b = shaped(&mut only, &[("aب", Attrs::new())], 20.0, None);
    for r in b.layout_runs() {
        for g in r.glyphs {
            println!("  chỉ BeVN: [{}..{}] glyph_id={} font={}", g.start, g.end, g.glyph_id, family_of(&only, g.font_id));
        }
    }
    let (Some(arial), Some(emoji)) = (win("arial.ttf"), win("seguiemj.ttf")) else {
        println!("  thiếu arial/seguiemj: bỏ qua phần fallback");
        return;
    };
    let mut multi = system(vec![BE_VN.to_vec(), arial.clone(), emoji.clone()]);
    let b = shaped(&mut multi, &[("aب😀", Attrs::new())], 20.0, None);
    for r in b.layout_runs() {
        for g in r.glyphs {
            println!("  3 font: [{}..{}] glyph_id={} font={}", g.start, g.end, g.glyph_id, family_of(&multi, g.font_id));
        }
    }
    // Fallback tuỳ biến: thứ tự do app đưa vào (cần `unicode_script::Script` để cài trait).
    struct Order(&'static [&'static str]);
    impl cosmic_text::Fallback for Order {
        fn common_fallback(&self) -> &[&'static str] {
            self.0
        }
        fn forbidden_fallback(&self) -> &[&'static str] {
            &[]
        }
        fn script_fallback(&self, _s: unicode_script::Script, _l: &str) -> &[&'static str] {
            &[]
        }
    }
    let (Some(tahoma), Some(arial)) = (win("tahoma.ttf"), win("arial.ttf")) else {
        return;
    };
    for order in [&["Tahoma", "Arial"][..], &["Arial", "Tahoma"][..], &[][..]] {
        let mut db = fontdb::Database::new();
        db.load_font_data(BE_VN.to_vec());
        db.load_font_data(tahoma.clone());
        db.load_font_data(arial.clone());
        db.set_sans_serif_family("Be Vietnam Pro");
        let mut fs = FontSystem::new_with_locale_and_db_and_fallback("en-US".into(), db, Order(order));
        let b = shaped(&mut fs, &[("aب", Attrs::new())], 20.0, None);
        let fonts: Vec<_> = glyph_rows(&b).iter().map(|g| g.2).collect();
        let fam: Vec<_> = b.layout_runs().flat_map(|r| r.glyphs.iter().map(|g| family_of(&fs, g.font_id)).collect::<Vec<_>>()).collect();
        println!("  fallback {order:?} → {fam:?} glyph_ids={fonts:?}");
    }
}

fn q5() {
    println!("\n== Q5: glyph màu ==");
    let Some(emoji) = win("seguiemj.ttf") else {
        println!("  không có Segoe UI Emoji");
        return;
    };
    let tags: Vec<String> = {
        let n = u16::from_be_bytes([emoji[4], emoji[5]]) as usize;
        (0..n).map(|i| String::from_utf8_lossy(&emoji[12 + i * 16..16 + i * 16]).to_string()).collect()
    };
    println!("  bảng của seguiemj.ttf: {:?}", tags.iter().filter(|t| ["COLR", "CPAL", "CBDT", "CBLC", "sbix", "SVG ", "glyf"].contains(&t.as_str())).collect::<Vec<_>>());
    let mut fs = system(vec![BE_VN.to_vec(), emoji]);
    let mut swash = SwashCache::new();
    for text in ["😀", "❤️", "👨\u{200D}👩\u{200D}👧", "🇻🇳", "👍🏽"] {
        let b = shaped(&mut fs, &[(text, Attrs::new().family(Family::Name("Segoe UI Emoji")))], 32.0, None);
        let rows = glyph_rows(&b);
        print!("  {text:?}: glyphs={} clusters={:?}", rows.len(), rows.iter().map(|g| (g.0, g.1)).collect::<Vec<_>>());
        let run = b.layout_runs().next().unwrap();
        if let Some(g) = run.glyphs.first() {
            let pg = g.physical((0.0, 0.0), 1.0);
            match swash.get_image(&mut fs, pg.cache_key) {
                Some(img) => print!(" → content={:?} {}x{}", img.content, img.placement.width, img.placement.height),
                None => print!(" → không có ảnh"),
            }
        }
        println!();
    }
}

fn q6(fs: &mut FontSystem) {
    println!("\n== Q6: layout dùng chung đo/vẽ; ổn định theo scale ==");
    let text = "Xin chào thế giới, Việt Nam 123";
    for size in [12.0_f32, 14.0, 17.0] {
        let base = width(&shaped(fs, &[(text, Attrs::new())], size, None));
        for scale in [1.25_f32, 1.5, 2.0] {
            let scaled = width(&shaped(fs, &[(text, Attrs::new())], size * scale, None)) / scale;
            println!("  size={size} scale={scale}: w(1x)={base:.3} w(scaled)/scale={scaled:.3} Δ={:.3} dp", scaled - base);
        }
    }
    let b = shaped(fs, &[(text, Attrs::new())], 14.0, None);
    let run = b.layout_runs().next().unwrap();
    let sum: f32 = run.glyphs.iter().map(|g| g.w).sum();
    println!("  cùng Buffer: line_w={:.3} tổng glyph.w={:.3}; vẽ dùng cùng glyphs ({} phần tử)", run.line_w, sum, run.glyphs.len());
}

fn main() {
    let mut fs = system(vec![BE_VN.to_vec(), win("arial.ttf").unwrap_or_default()]);
    q1(&mut fs);
    q2(&mut fs);
    q3(&mut fs);
    q4();
    q5();
    q6(&mut fs);
}
