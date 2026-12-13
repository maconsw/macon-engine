//! E6a.0: ghim hành vi `TextSystem::measure` hiện tại (font nhúng, xác định, không phụ thuộc máy)
//! TRƯỚC khi E6a đổi `TextSystem`. Số ghi là kết quả của mã hiện tại, không phải "đúng tuyệt đối":
//! nếu một bước E6a làm đổi chúng thì phải được giải thích trong PR, không đổi âm thầm.
//!
//! Sai số 0,001 dp chỉ để tránh nhiễu dấu phẩy động giữa nền tảng; vị trí glyph (số nguyên) được ghim
//! chính xác bằng test đơn vị trong `src/text.rs`.

use macon_engine::text::{FontFamily, TextStyle, TextSystem};

const TOLERANCE: f32 = 0.001;

struct Case {
    text: &'static str,
    size: f32,
    max_width: Option<f32>,
    family: FontFamily,
    width: f32,
    height: f32,
}

const CASES: &[Case] = &[
    case("", 14.0, None, FontFamily::SansSerif, 0.0, 17.5),
    case("Hello", 14.0, None, FontFamily::SansSerif, 34.44, 17.5),
    case(
        "Xin chào thế giới",
        14.0,
        None,
        FontFamily::SansSerif,
        114.534,
        17.5,
    ),
    case(
        "Xin chào thế giới",
        20.0,
        None,
        FontFamily::SansSerif,
        163.62,
        25.0,
    ),
    case(
        "Việt Nam: ặ ữ Đ ế",
        16.0,
        None,
        FontFamily::SansSerif,
        133.456,
        20.0,
    ),
    case(
        "Vie\u{0302}\u{0323}t Nam",
        16.0,
        None,
        FontFamily::SansSerif,
        71.904,
        20.0,
    ),
    case(
        "The quick brown fox jumps over the lazy dog",
        14.0,
        Some(120.0),
        FontFamily::SansSerif,
        112.154,
        52.5,
    ),
    case(
        "Tiếng Việt có dấu rất nhiều trong một đoạn văn dài",
        15.0,
        Some(150.0),
        FontFamily::SansSerif,
        139.485,
        56.25,
    ),
    case(
        "line one\nline two\n\nline four",
        14.0,
        None,
        FontFamily::SansSerif,
        54.278,
        70.0,
    ),
    case(
        "fn main() { 0O1lI }",
        13.0,
        None,
        FontFamily::Monospace,
        108.953,
        16.25,
    ),
    case(
        "AVAVAV To Te Ty",
        24.0,
        None,
        FontFamily::SansSerif,
        193.68,
        30.0,
    ),
    case(
        "a b  c   d",
        12.0,
        Some(30.0),
        FontFamily::SansSerif,
        23.46,
        30.0,
    ),
];

const fn case(
    text: &'static str,
    size: f32,
    max_width: Option<f32>,
    family: FontFamily,
    width: f32,
    height: f32,
) -> Case {
    Case {
        text,
        size,
        max_width,
        family,
        width,
        height,
    }
}

#[test]
fn measure_of_embedded_font_is_pinned() {
    let font = include_bytes!("fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut system = TextSystem::with_font_data(font).expect("embedded font");
    for c in CASES {
        let mut style = TextStyle::new(c.size).with_family(c.family);
        if let Some(w) = c.max_width {
            style = style.with_max_width(w);
        }
        let size = system.measure(c.text, &style);
        assert!(
            (size.width - c.width).abs() <= TOLERANCE
                && (size.height - c.height).abs() <= TOLERANCE,
            "{:?} @{} wrap {:?}: đo được {}x{}, đã ghim {}x{}",
            c.text,
            c.size,
            c.max_width,
            size.width,
            size.height,
            c.width,
            c.height
        );
    }
}
