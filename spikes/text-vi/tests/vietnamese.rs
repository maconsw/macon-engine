//! Test WS-D. Cần ít nhất một font có tiếng Việt trong hệ thống; nếu không có thì test báo lỗi rõ ràng (không bỏ qua im lặng).
use cosmic_text::FontSystem;
use text_vi_spike::{VIETNAMESE_LETTERS, sample_strings, shape};
use unicode_normalization::UnicodeNormalization;

fn font_system() -> FontSystem {
    let fs = FontSystem::new();
    assert!(
        fs.db().faces().count() > 0,
        "không tìm thấy font hệ thống nào"
    );
    fs
}

#[test]
fn no_notdef_for_vietnamese_set() {
    let mut fs = font_system();
    for (label, text) in sample_strings() {
        let r = shape(&mut fs, &text, None, None);
        assert_eq!(
            r.notdef, 0,
            "{label}: có glyph .notdef (font dùng: {:?})",
            r.fonts_used
        );
    }
}

#[test]
fn each_vietnamese_letter_is_one_glyph() {
    let mut fs = font_system();
    for ch in VIETNAMESE_LETTERS.chars() {
        let r = shape(&mut fs, &ch.to_string(), None, None);
        assert_eq!(r.glyphs, 1, "{ch}: kỳ vọng 1 glyph, được {}", r.glyphs);
        assert_eq!(r.notdef, 0, "{ch}: .notdef");
    }
}

#[test]
fn nfc_and_nfd_have_same_cluster_count_and_width() {
    let mut fs = font_system();
    for (label, text) in sample_strings() {
        let nfc: String = text.nfc().collect();
        let nfd: String = text.nfd().collect();
        let a = shape(&mut fs, &nfc, None, None);
        let b = shape(&mut fs, &nfd, None, None);
        assert_eq!(a.glyphs, b.glyphs, "{label}: số cụm khác nhau NFC/NFD");
        assert!(
            (a.max_line_width - b.max_line_width).abs() < 0.5,
            "{label}: bề rộng NFC {} vs NFD {}",
            a.max_line_width,
            b.max_line_width
        );
    }
}

#[test]
fn long_text_wraps_within_width() {
    let mut fs = font_system();
    let text = "Tôi yêu Việt Nam, đất nước tươi đẹp và giàu truyền thống văn hiến.";
    let r = shape(&mut fs, text, None, Some(150.0));
    assert!(r.lines > 1, "kỳ vọng xuống dòng, được {} dòng", r.lines);
    assert!(
        r.max_line_width <= 150.0 + 0.5,
        "dòng vượt bề rộng: {}",
        r.max_line_width
    );
    assert_eq!(r.notdef, 0);
}

#[test]
fn unknown_family_falls_back_without_notdef() {
    let mut fs = font_system();
    let r = shape(&mut fs, "ẶữĐ Tiếng Việt", Some("Khong-Co-Font-Nay"), None);
    assert_eq!(
        r.notdef, 0,
        "fallback vẫn ra .notdef; font dùng {:?}",
        r.fonts_used
    );
    assert!(!r.fonts_used.is_empty());
}
