//! In bảng kết quả dạng Markdown cho docs/research/text-vi.md.
use text_vi_spike::{FONT_SIZE, sample_strings, shape};

fn main() {
    let mut fs = cosmic_text::FontSystem::new();
    println!(
        "cỡ chữ {FONT_SIZE}; faces nạp: {}\n",
        fs.db().faces().count()
    );
    println!("| Chuỗi | glyph | notdef | dòng (w=∞) | bề rộng | font |");
    println!("|---|---|---|---|---|---|");
    for family in [None, Some("Segoe UI"), Some("Arial"), Some("Tahoma")] {
        println!("| **họ: {}** | | | | | |", family.unwrap_or("mặc định"));
        for (label, text) in sample_strings() {
            let r = shape(&mut fs, &text, family, None);
            println!(
                "| {label} | {} | {} | {} | {:.1} | {} |",
                r.glyphs,
                r.notdef,
                r.lines,
                r.max_line_width,
                r.fonts_used.iter().cloned().collect::<Vec<_>>().join(", ")
            );
        }
    }
}
