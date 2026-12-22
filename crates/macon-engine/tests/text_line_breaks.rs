//! Ngắt dòng cứng theo MỘT quy tắc (issue #232, #233, #235) và dấu cách ở chỗ xuống dòng
//! mềm. Font nhúng, xác định, không GPU.

use macon_engine::geometry::{Color, Point};
use macon_engine::text::{Affinity, Span, TextLayout, TextStyle, TextSystem};
use macon_engine::text_index::next_grapheme;

const STYLE: TextStyle = TextStyle::new(16.0);
const RED: Color = Color::rgb(1.0, 0.0, 0.0);
const BOTH: [Affinity; 2] = [Affinity::Upstream, Affinity::Downstream];

/// Mọi ngắt đoạn (lớp BiDi B); CRLF là một ngắt.
const BREAKS: [&str; 8] = [
    "\n", "\r", "\r\n", "\u{1c}", "\u{1d}", "\u{1e}", "\u{85}", "\u{2029}",
];

fn system() -> TextSystem {
    let font = include_bytes!("fonts/BeVietnamPro-Regular.ttf").to_vec();
    TextSystem::with_font_data(font).expect("embedded font")
}

fn hebrew() -> TextSystem {
    let font = include_bytes!("fonts/MaconTestHebrew.ttf").to_vec();
    TextSystem::with_font_data(font).expect("embedded font")
}

fn boundaries(text: &str) -> Vec<usize> {
    let mut out = vec![0];
    let mut at = 0;
    while let Some(next) = next_grapheme(text, at).unwrap() {
        out.push(next);
        at = next;
    }
    out
}

/// Mọi ranh giới grapheme có caret, và `hit_test`/`selection_rects` không panic.
fn check_every_caret(layout: &TextLayout, text: &str) {
    for i in boundaries(text) {
        for affinity in BOTH {
            let rect = layout.caret_rect(i, affinity);
            assert!(rect.is_ok(), "{text:?} @{i} {affinity:?}: {rect:?}");
        }
        layout.selection_rects(0..i).unwrap();
    }
    layout.hit_test(Point::new(1.0, 1.0)).unwrap();
}

#[test]
fn paragraph_separators_between_opposite_directions_do_not_panic() {
    let mut s = hebrew();
    for sep in BREAKS {
        for text in [
            format!("abc{sep}\u{5D0}\u{5D1}"),
            format!("\u{5D0}{sep}123"),
        ] {
            s.measure(&text, &STYLE);
            let layout = s.layout_text(&text, &STYLE, &[]).unwrap();
            assert_eq!(layout.line_count(), 2, "{text:?}");
            check_every_caret(&layout, &text);
        }
    }
}

#[test]
fn colour_span_keeps_the_geometry_of_every_line_break() {
    let mut s = system();
    let mut samples = vec![
        "a\r\nb\r\nc".to_owned(),
        "Tiếng\r\nViệt".to_owned(),
        "a\n\r\nb".to_owned(),
        "a\n\rb".to_owned(),
        "\r\n\r\n".to_owned(),
    ];
    for sep in BREAKS {
        samples.push(format!("a{sep}ế"));
        samples.push(format!("ab{sep}"));
        samples.push(format!("ế{sep}"));
        samples.push(sep.to_owned());
        samples.push(format!("a{sep}{sep}b"));
    }
    for text in &samples {
        let plain = s.layout_text(text, &STYLE, &[]).unwrap();
        check_every_caret(&plain, text);
        let end = boundaries(text)[1];
        for range in [0..end, 0..text.len()] {
            let spans = [Span::new(range.clone()).with_color(RED)];
            let spanned = s.layout_text(text, &STYLE, &spans).unwrap();
            assert_eq!(spanned.size(), plain.size(), "{text:?} {range:?}");
            assert_eq!(
                spanned.line_count(),
                plain.line_count(),
                "{text:?} {range:?}"
            );
            for i in boundaries(text) {
                for affinity in BOTH {
                    assert_eq!(
                        spanned.caret_rect(i, affinity),
                        plain.caret_rect(i, affinity),
                        "{text:?} {range:?} @{i}"
                    );
                }
            }
        }
    }
}

#[test]
fn trailing_break_adds_an_empty_last_line_with_spans() {
    let mut s = system();
    let spans = [Span::new(0..2).with_color(RED)];
    let layout = s.layout_text("ab\n", &STYLE, &spans).unwrap();
    assert_eq!(layout.line_count(), 2);
    let caret = layout.caret_rect(3, Affinity::Downstream).unwrap();
    assert_eq!((caret.origin.x, caret.origin.y), (0.0, 20.0));
}

#[test]
fn clicking_the_empty_line_of_mixed_breaks_stays_on_that_line() {
    // LF rồi CRLF: "a", dòng trống (byte 2), "b" (byte 4).
    let text = "a\n\r\nb";
    let layout = system().layout_text(text, &STYLE, &[]).unwrap();
    assert_eq!(layout.line_count(), 3);
    assert_eq!(layout.hit_test(Point::new(0.0, 30.0)).unwrap().index, 2);
    check_every_caret(&layout, text);
}

/// Dòng trống lấy cỡ của span chạm cuối dòng trước hoặc dấu ngắt của nó.
#[test]
fn empty_line_after_a_sized_span_keeps_its_height() {
    let mut s = system();
    let heights = |s: &mut TextSystem, text: &str, end: usize| {
        let spans = [Span::new(0..end).with_size(32.0)];
        s.layout_text(text, &STYLE, &spans).unwrap().size().height
    };
    assert_eq!(heights(&mut s, "a\n\nb", 1), 40.0 + 40.0 + 20.0);
    assert_eq!(heights(&mut s, "a\n", 1), 40.0 + 40.0);
}

#[test]
fn every_boundary_between_spaces_at_a_soft_wrap_has_a_caret() {
    let mut s = system();
    for text in ["aaaa bbbb", "aaaa  bbbb", "aaaa   bbbb", "aaaa    bbbb cc"] {
        let full = s.measure(text, &STYLE).width;
        for step in 0..=(full * 2.0) as usize {
            let style = STYLE.with_max_width(step as f32 * 0.5);
            let layout = s.layout_text(text, &style, &[]).unwrap();
            for i in boundaries(text) {
                for affinity in BOTH {
                    let rect = layout.caret_rect(i, affinity);
                    assert!(rect.is_ok(), "{text:?} {style:?} @{i}: {rect:?}");
                }
            }
        }
    }
}
