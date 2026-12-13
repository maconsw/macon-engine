//! E6b.3: CJK (Hán, kana, dấu câu toàn chiều rộng) với font test `MaconTestCjk` (xem
//! `tests/fonts/README.md`). Font nhúng, xác định, không GPU, không ảnh golden: kiểm bằng số đo,
//! số glyph và vị trí xuống dòng đã ghim. KHÔNG chứng minh hình vẽ đúng và không bao quát Hangul
//! (font test không có Hangul; xem `docs/research/e6b-text.md`).

use macon_engine::text::{
    Affinity, FontConfig, FontMode, TextLayout, TextLayoutError, TextStyle, TextSystem,
};
use macon_engine::text_index::next_grapheme;

const CJK: &[u8] = include_bytes!("fonts/MaconTestCjk.ttf");
const SIZE: f32 = 24.0;

fn system() -> TextSystem {
    TextSystem::with_font_data(CJK.to_vec()).expect("font")
}

fn style() -> TextStyle {
    TextStyle::new(SIZE)
}

/// Ký tự không được đứng đầu dòng theo UAX #14 (dấu câu đóng/kết thúc).
const NOT_LINE_START: &str = "，。！？、：；”）》";

/// Ký tự đầu của từng dòng, theo vị trí caret (mỗi dòng có `y` riêng).
fn line_starts(layout: &TextLayout, text: &str) -> Vec<char> {
    let mut starts = Vec::new();
    let mut last_y = f32::NAN;
    for (i, c) in text.char_indices() {
        let y = layout.caret_rect(i, Affinity::Downstream).unwrap().origin.y;
        if last_y.is_nan() || (y - last_y).abs() > 1.0 {
            starts.push(c);
            last_y = y;
        }
    }
    starts
}

/// (văn bản, số ký tự, độ rộng dp ở 24 dp). Hán/kana/dấu câu toàn chiều rộng rộng đúng 1 em; chữ
/// Latin/số lấy bề rộng của chính font.
const CASES: &[(&str, usize, f32)] = &[
    ("你好世界", 4, 96.0),
    ("日本語のテスト", 7, 168.0),
    ("，。！？", 4, 96.0),
    ("你好，世界。我们的测试文本。", 14, 336.0),
    ("你好 world 123", 12, 163.344),
];

#[test]
fn cjk_has_no_notdef_one_glyph_per_character_and_pinned_width() {
    let mut system = system();
    for &(text, chars, width) in CASES {
        let layout = system.layout_text(text, &style(), &[]).unwrap();
        let report = layout.glyph_report();
        assert_eq!(report.missing, 0, "{text}: .notdef");
        assert_eq!(report.glyphs, chars, "{text}: glyphs");
        assert_eq!(layout.size().width, width, "{text}: width");
        // `measure` và bố cục dùng để vẽ là cùng một số đo.
        assert_eq!(system.measure(text, &style()), layout.size(), "{text}");
    }
}

#[test]
fn every_cjk_character_is_a_grapheme_with_its_own_caret_stop() {
    let mut system = system();
    let text = "你好，世界。日本語";
    let layout = system.layout_text(text, &style(), &[]).unwrap();
    let mut at = 0;
    let mut n = 0;
    while let Some(next) = next_grapheme(text, at).unwrap() {
        let x = layout
            .caret_rect(at, Affinity::Downstream)
            .unwrap()
            .origin
            .x;
        assert_eq!(x, n as f32 * SIZE, "caret của ký tự thứ {n}");
        at = next;
        n += 1;
    }
    assert_eq!(n, text.chars().count());
    let end = layout
        .caret_rect(text.len(), Affinity::Downstream)
        .unwrap()
        .origin
        .x;
    assert_eq!(end, n as f32 * SIZE);
}

/// CJK không có khoảng trắng: dòng có thể ngắt giữa hai ký tự bất kỳ, nhưng dấu câu đóng/kết thúc
/// không bao giờ đứng đầu dòng (UAX #14), và không dòng nào rộng hơn `max_width`.
#[test]
fn cjk_wraps_between_characters_and_keeps_closing_punctuation_off_line_start() {
    let mut system = system();
    let text = "你好，世界。我们的测试文本。";
    // (max_width, số dòng): 2, 3, 4, 6 ký tự một dòng và rộng hơn cả đoạn.
    let expected = [(48.0, 8), (72.0, 5), (96.0, 4), (150.0, 3), (400.0, 1)];
    for (max_width, lines) in expected {
        let layout = system
            .layout_text(text, &style().with_max_width(max_width), &[])
            .unwrap();
        assert_eq!(layout.line_count(), lines, "max_width {max_width}");
        assert!(layout.size().width <= max_width, "max_width {max_width}");
        let starts = line_starts(&layout, text);
        assert_eq!(starts.len(), lines, "max_width {max_width}");
        assert!(
            starts.iter().all(|c| !NOT_LINE_START.contains(*c)),
            "dấu câu đứng đầu dòng ở max_width {max_width}: {starts:?}"
        );
    }
}

#[test]
fn wrapped_cjk_height_is_lines_times_line_height() {
    let mut system = system();
    let text = "你好，世界。我们的测试文本。";
    let one = system.measure(text, &style()).height;
    let wrapped = system
        .layout_text(text, &style().with_max_width(72.0), &[])
        .unwrap();
    assert_eq!(wrapped.size().height, one * wrapped.line_count() as f32);
}

/// Font test không có Hangul: ký tự thiếu phải được ĐẾM (không im lặng) và `Strict` phải báo lỗi.
#[test]
fn a_script_the_font_lacks_is_counted_and_strict_rejects_it() {
    let mut system = system();
    let text = "你好한국어";
    let report = system
        .layout_text(text, &style(), &[])
        .unwrap()
        .glyph_report();
    assert_eq!(report.missing, 3, "{report:?}");
    assert_eq!(report.glyphs, 5);
    system
        .set_font_config(FontConfig::default().with_mode(FontMode::Strict))
        .unwrap();
    assert!(matches!(
        system.layout_text(text, &style(), &[]),
        Err(TextLayoutError::StrictGlyphs { .. })
    ));
    assert!(system.layout_text("你好", &style(), &[]).is_ok());
}
