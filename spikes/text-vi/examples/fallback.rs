//! In font thực sự được chọn khi họ font không tồn tại hoặc không có tiếng Việt.
use text_vi_spike::shape;
fn main() {
    let mut fs = cosmic_text::FontSystem::new();
    for family in ["Khong-Co-Font-Nay", "Wingdings", "MS Gothic", "Consolas"] {
        let r = shape(&mut fs, "ẶữĐ Tiếng Việt", Some(family), None);
        println!("{family}: notdef={} fonts={:?}", r.notdef, r.fonts_used);
    }
}
