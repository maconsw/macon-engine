//! E6a.2: `TextLayout` dựng một lần với span (cỡ/màu theo khoảng). Font nhúng, xác định, không GPU.

use macon_engine::display_list::TextPrimitive;
use macon_engine::geometry::{Color, Point};
use macon_engine::text::{Span, TextLayoutError, TextStyle, TextSystem};

fn system() -> TextSystem {
    let font = include_bytes!("fonts/BeVietnamPro-Regular.ttf").to_vec();
    TextSystem::with_font_data(font).expect("embedded font")
}

const STYLE: TextStyle = TextStyle::new(16.0);
const RED: Color = Color::rgb(1.0, 0.0, 0.0);

const SAMPLES: &[&str] = &[
    "Hello world",
    "Xin chào thế giới",
    "Vie\u{0302}\u{0323}t Nam",
    "AVAVAV To Te Ty",
    "line one\nline two\n\nline four",
];

#[test]
fn no_spans_matches_measure_exactly() {
    let mut s = system();
    for text in SAMPLES {
        let layout = s.layout_text(text, &STYLE, &[]).unwrap();
        assert_eq!(layout.size(), s.measure(text, &STYLE), "{text:?}");
    }
}

#[test]
fn wrapped_layout_matches_measure_exactly() {
    let mut s = system();
    let style = TextStyle::new(15.0).wrapped(90.0);
    let text = "Tiếng Việt có dấu rất nhiều trong một đoạn văn dài";
    let layout = s.layout_text(text, &style, &[]).unwrap();
    assert_eq!(layout.size(), s.measure(text, &style));
    assert!(layout.line_count() > 1);
}

#[test]
fn colour_only_spans_never_change_geometry() {
    let mut s = system();
    for text in SAMPLES {
        let base = s.layout_text(text, &STYLE, &[]).unwrap().size();
        // Cắt ở mọi ranh giới ký tự (kể cả giữa chữ gốc và dấu tổ hợp): hình học y hệt.
        for (cut, _) in text.char_indices().skip(1) {
            let spans = [
                Span::new(0..cut).with_color(RED),
                Span::new(cut..text.len()),
            ];
            let layout = s.layout_text(text, &STYLE, &spans).unwrap();
            assert_eq!(layout.size(), base, "{text:?} cắt tại {cut}");
        }
    }
}

#[test]
fn size_span_changes_width_and_height_in_the_right_direction() {
    let mut s = system();
    let text = "small BIG small";
    let base = s.layout_text(text, &STYLE, &[]).unwrap().size();
    let big = [Span::new(6..9).with_size(32.0)];
    let grown = s.layout_text(text, &STYLE, &big).unwrap().size();
    assert!(grown.width > base.width, "{grown:?} vs {base:?}");
    assert!(grown.height > base.height, "{grown:?} vs {base:?}");
    let tiny = [Span::new(6..9).with_size(8.0)];
    let shrunk = s.layout_text(text, &STYLE, &tiny).unwrap().size();
    assert!(shrunk.width < base.width, "{shrunk:?} vs {base:?}");
}

#[test]
fn spans_with_the_style_size_equal_no_spans() {
    let mut s = system();
    let text = "Xin chào thế giới";
    let base = s.layout_text(text, &STYLE, &[]).unwrap().size();
    let same = [Span::new(4..9).with_size(16.0)];
    assert_eq!(
        s.layout_text(text, &STYLE, &same).unwrap().size().width,
        base.width
    );
}

#[test]
fn vietnamese_cluster_is_not_broken_by_a_size_or_colour_boundary() {
    let mut s = system();
    // Chữ gốc "e" + hai dấu tổ hợp: đổi MÀU giữa chữ gốc và dấu không đổi bề rộng so với 1 span.
    let nfd = "Vie\u{0302}\u{0323}t";
    let base = s.layout_text(nfd, &STYLE, &[]).unwrap().size();
    let cut = "Vie".len();
    let split = [Span::new(cut..nfd.len()).with_color(RED)];
    assert_eq!(s.layout_text(nfd, &STYLE, &split).unwrap().size(), base);
    // NFC và NFD vẫn đo như nhau khi có span màu.
    let nfc = "Việt";
    let nfc_split = [Span::new(2..nfc.len()).with_color(RED)];
    let a = s.layout_text(nfc, &STYLE, &nfc_split).unwrap().size();
    assert!((a.width - base.width).abs() < 0.5, "{a:?} vs {base:?}");
}

#[test]
fn invalid_spans_are_rejected_not_clamped() {
    let mut s = system();
    let text = "Việt Nam"; // 'ệ' là 3 byte: [2..5)
    let mut err = |spans: &[Span]| s.layout_text(text, &STYLE, spans).err();
    assert_eq!(
        err(&[Span::new(0..99)]),
        Some(TextLayoutError::SpanOutOfRange)
    );
    assert_eq!(
        err(&[Span::new(text.len() + 1..text.len() + 2)]),
        Some(TextLayoutError::SpanOutOfRange)
    );
    #[allow(clippy::reversed_empty_ranges)]
    let reversed = Span::new(5..3);
    assert_eq!(err(&[reversed]), Some(TextLayoutError::SpanOutOfRange));
    assert_eq!(
        err(&[Span::new(3..6)]),
        Some(TextLayoutError::SpanNotOnCharBoundary)
    );
    assert_eq!(
        err(&[Span::new(0..3)]),
        Some(TextLayoutError::SpanNotOnCharBoundary)
    );
    assert_eq!(err(&[Span::new(2..2)]), Some(TextLayoutError::SpanEmpty));
    assert_eq!(
        err(&[Span::new(0..5), Span::new(2..6)]),
        Some(TextLayoutError::SpanOverlap)
    );
    for bad in [f32::NAN, f32::INFINITY, 0.0, -1.0] {
        assert_eq!(
            err(&[Span::new(0..2).with_size(bad)]),
            Some(TextLayoutError::InvalidSize),
            "{bad}"
        );
    }
}

#[test]
fn empty_text_and_edge_spans() {
    let mut s = system();
    assert!(s.layout_text("", &STYLE, &[]).is_ok());
    assert_eq!(s.layout_text("", &STYLE, &[]).unwrap().line_count(), 1);
    assert!(s.layout_text("", &STYLE, &[Span::new(0..1)]).is_err());
    // Phủ cả chuỗi; kề nhau; không cần sắp sẵn.
    let text = "abcdef";
    assert!(
        s.layout_text(text, &STYLE, &[Span::new(0..6).with_color(RED)])
            .is_ok()
    );
    let unsorted = [
        Span::new(3..6).with_color(RED),
        Span::new(0..3).with_size(20.0),
    ];
    assert!(s.layout_text(text, &STYLE, &unsorted).is_ok());
    // Cỡ kiểu không hợp lệ.
    assert_eq!(
        s.layout_text("a", &TextStyle::new(f32::NAN), &[]).err(),
        Some(TextLayoutError::InvalidSize)
    );
}

#[test]
fn text_primitive_with_spans_validates_at_construction() {
    let prim = TextPrimitive::new(Point::new(0.0, 0.0), "Việt", Color::BLACK, STYLE);
    assert!(prim.spans.is_empty());
    assert!(
        prim.clone()
            .with_spans(vec![Span::new(0..2).with_color(RED)])
            .is_ok()
    );
    assert_eq!(
        prim.clone().with_spans(vec![Span::new(0..3)]).err(),
        Some(TextLayoutError::SpanNotOnCharBoundary)
    );
}
