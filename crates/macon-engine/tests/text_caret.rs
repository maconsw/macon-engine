//! E6a.4: caret_rect, hit_test, selection_rects tính từ glyph (LTR, xuống dòng, affinity).
//! Font nhúng, xác định, không GPU.

use macon_engine::geometry::{Point, Rect};
use macon_engine::text::{Affinity, CaretPosition, TextLayout, TextStyle, TextSystem};
use macon_engine::text_index::{TextIndexError, next_grapheme};

fn system() -> TextSystem {
    let font = include_bytes!("fonts/BeVietnamPro-Regular.ttf").to_vec();
    TextSystem::with_font_data(font).expect("embedded font")
}

const STYLE: TextStyle = TextStyle::new(16.0);

fn layout(text: &str, style: &TextStyle) -> TextLayout {
    system().layout_text(text, style, &[]).expect("layout")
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

fn center(r: Rect) -> Point {
    Point::new(
        r.origin.x + r.size.width / 2.0,
        r.origin.y + r.size.height / 2.0,
    )
}

const SINGLE_LINE: &[&str] = &[
    "Hello world",
    "Xin chào thế giới",
    "Việt Nam",
    "Vie\u{0302}\u{0323}t Nam",
    "AVAVAV To",
    "a",
];

#[test]
fn hit_test_of_caret_centre_returns_the_same_index_for_every_boundary() {
    for text in SINGLE_LINE {
        let l = layout(text, &STYLE);
        for i in boundaries(text) {
            let rect = l.caret_rect(i, Affinity::Downstream).unwrap();
            let hit = l.hit_test(center(rect)).unwrap();
            assert_eq!(hit.index, i, "{text:?} @{i}");
        }
    }
}

#[test]
fn caret_x_is_monotonic_and_spans_the_measured_width() {
    let mut s = system();
    for text in SINGLE_LINE {
        let l = s.layout_text(text, &STYLE, &[]).unwrap();
        let xs: Vec<f32> = boundaries(text)
            .into_iter()
            .map(|i| l.caret_rect(i, Affinity::Downstream).unwrap().origin.x)
            .collect();
        assert!(xs.windows(2).all(|w| w[0] <= w[1]), "{text:?}: {xs:?}");
        assert_eq!(xs[0], 0.0, "{text:?}");
        let width = s.measure(text, &STYLE).width;
        assert!(
            (xs[xs.len() - 1] - width).abs() < 0.5,
            "{text:?}: {xs:?} vs {width}"
        );
    }
}

#[test]
fn caret_rect_has_zero_width_and_line_height() {
    let l = layout("Hello", &STYLE);
    let r = l.caret_rect(2, Affinity::Downstream).unwrap();
    assert_eq!(r.size.width, 0.0);
    assert_eq!(r.size.height, 20.0); // 16 * 1.25
    assert_eq!(r.origin.y, 0.0);
}

#[test]
fn nfc_and_nfd_have_the_same_caret_stops_per_grapheme() {
    let nfc = layout("Việt Nam", &STYLE);
    let nfd = layout("Vie\u{0302}\u{0323}t Nam", &STYLE);
    let (b_nfc, b_nfd) = (
        boundaries("Việt Nam"),
        boundaries("Vie\u{0302}\u{0323}t Nam"),
    );
    assert_eq!(b_nfc.len(), b_nfd.len());
    for (a, b) in b_nfc.iter().zip(&b_nfd) {
        let xa = nfc.caret_rect(*a, Affinity::Downstream).unwrap().origin.x;
        let xb = nfd.caret_rect(*b, Affinity::Downstream).unwrap().origin.x;
        assert!((xa - xb).abs() < 0.5, "{a}/{b}: {xa} vs {xb}");
    }
}

#[test]
fn points_outside_the_box_snap_to_line_ends() {
    let text = "Hello world";
    let l = layout(text, &STYLE);
    let end = text.len();
    let at = |x: f32, y: f32| l.hit_test(Point::new(x, y)).unwrap();
    assert_eq!(at(-50.0, 5.0).index, 0);
    assert_eq!(at(5000.0, 5.0).index, end);
    assert_eq!(at(-1.0, -50.0).index, 0); // phía trên: dòng đầu
    assert_eq!(at(5000.0, 5000.0).index, end); // phía dưới: dòng cuối
    assert_eq!(at(f32::MAX, f32::MIN).index, end); // cực trị hữu hạn vẫn snap, không lỗi
}

#[test]
fn non_finite_points_are_errors() {
    let l = layout("abc", &STYLE);
    for p in [
        Point::new(f32::NAN, 0.0),
        Point::new(0.0, f32::NAN),
        Point::new(f32::INFINITY, 0.0),
        Point::new(0.0, f32::NEG_INFINITY),
    ] {
        assert_eq!(l.hit_test(p), Err(TextIndexError::NonFinitePoint), "{p:?}");
    }
}

const WRAPPED: &str = "aaaa bbbb cccc";

fn wrapped_layout() -> TextLayout {
    layout(WRAPPED, &TextStyle::new(16.0).wrapped(70.0))
}

/// Từ dài bị bẻ giữa từ: cuối dòng trên và đầu dòng dưới là CÙNG một offset.
const LONG_WORD: &str = "abcdefghijklmnopqrstuvwxyz";

fn long_word_layout() -> TextLayout {
    layout(LONG_WORD, &TextStyle::new(16.0).wrapped(60.0))
}

#[test]
fn affinity_picks_the_line_at_a_mid_word_wrap() {
    let l = long_word_layout();
    // Tìm offset mà hai affinity cho hai dòng khác nhau (chỗ bẻ).
    let breaks: Vec<usize> = boundaries(LONG_WORD)
        .into_iter()
        .filter(|&i| {
            let up = l.caret_rect(i, Affinity::Upstream).unwrap();
            let down = l.caret_rect(i, Affinity::Downstream).unwrap();
            up.origin.y != down.origin.y
        })
        .collect();
    assert!(!breaks.is_empty(), "từ dài phải bị bẻ ở ít nhất một chỗ");
    for &i in &breaks {
        let up = l.caret_rect(i, Affinity::Upstream).unwrap();
        let down = l.caret_rect(i, Affinity::Downstream).unwrap();
        assert_eq!(down.origin.y, up.origin.y + 20.0, "@{i}: {up:?} {down:?}");
        assert_eq!(down.origin.x, 0.0, "đầu dòng dưới @{i}");
        assert!(up.origin.x > 10.0, "cuối dòng trên @{i}: {up:?}");
        // Khứ hồi cả affinity.
        for (aff, rect) in [(Affinity::Upstream, up), (Affinity::Downstream, down)] {
            assert_eq!(
                l.hit_test(center(rect)).unwrap(),
                CaretPosition {
                    index: i,
                    affinity: aff
                },
                "@{i} {aff:?}"
            );
        }
    }
    // Nơi không bẻ: hai affinity như nhau.
    for i in [0, 1, LONG_WORD.len()] {
        assert_eq!(
            l.caret_rect(i, Affinity::Upstream),
            l.caret_rect(i, Affinity::Downstream),
            "@{i}"
        );
    }
}

#[test]
fn word_wrap_hides_the_trailing_space_and_keeps_every_index_reachable() {
    let l = wrapped_layout();
    // "aaaa" | "bbbb" | "cccc": khoảng trắng ở chỗ xuống dòng không chiếm chỗ trên dòng.
    let y = |i: usize| l.caret_rect(i, Affinity::Downstream).unwrap().origin.y;
    assert_eq!((y(0), y(4)), (0.0, 0.0));
    assert_eq!((y(5), y(9)), (20.0, 20.0));
    assert_eq!((y(10), y(14)), (40.0, 40.0));
    for i in boundaries(WRAPPED) {
        for aff in [Affinity::Upstream, Affinity::Downstream] {
            let rect = l.caret_rect(i, aff).unwrap();
            assert_eq!(l.hit_test(center(rect)).unwrap().index, i, "@{i} {aff:?}");
        }
    }
    // Bên phải cuối dòng 1: snap về cuối dòng 1 (offset 4), không nhảy sang dòng 2.
    let hit = l.hit_test(Point::new(1000.0, 5.0)).unwrap();
    assert_eq!(hit.index, 4);
}

#[test]
fn hard_line_breaks_give_separate_lines_and_empty_lines_work() {
    let text = "ab\n\ncd";
    let l = layout(text, &STYLE);
    let y = |i: usize| l.caret_rect(i, Affinity::Downstream).unwrap().origin.y;
    assert_eq!((y(0), y(2)), (0.0, 0.0)); // "ab" kết thúc ở byte 2, trước '\n'
    assert_eq!(y(3), 20.0); // dòng rỗng
    assert_eq!(y(4), 40.0); // "cd"
    assert_eq!(y(6), 40.0);
    let lines = boundaries(text);
    for i in lines {
        let rect = l.caret_rect(i, Affinity::Downstream).unwrap();
        assert_eq!(l.hit_test(center(rect)).unwrap().index, i, "@{i}");
    }
}

#[test]
fn selection_width_matches_measured_prefix_within_half_a_dp() {
    let mut s = system();
    for text in ["Hello world", "Xin chào thế giới", "Việt Nam"] {
        let l = s.layout_text(text, &STYLE, &[]).unwrap();
        for end in boundaries(text).into_iter().skip(1) {
            let rects = l.selection_rects(0..end).unwrap();
            assert_eq!(rects.len(), 1, "{text:?} 0..{end}");
            let measured = s.measure(&text[..end], &STYLE).width;
            assert!(
                (rects[0].size.width - measured).abs() < 0.5,
                "{text:?} 0..{end}: {} vs {measured}",
                rects[0].size.width
            );
            assert_eq!(rects[0].origin.x, 0.0);
        }
    }
}

#[test]
fn selection_in_the_middle_starts_at_the_caret_of_its_start() {
    let text = "Hello world";
    let l = layout(text, &STYLE);
    let rects = l.selection_rects(3..8).unwrap();
    assert_eq!(rects.len(), 1);
    let from = l.caret_rect(3, Affinity::Downstream).unwrap().origin.x;
    let to = l.caret_rect(8, Affinity::Downstream).unwrap().origin.x;
    assert!((rects[0].origin.x - from).abs() < 1e-3);
    assert!((rects[0].origin.x + rects[0].size.width - to).abs() < 1e-3);
}

#[test]
fn selection_across_wrapped_lines_gives_one_rect_per_line() {
    let l = wrapped_layout();
    let rects = l.selection_rects(2..12).unwrap();
    assert_eq!(rects.len(), 3, "{rects:?}");
    let ys: Vec<f32> = rects.iter().map(|r| r.origin.y).collect();
    assert_eq!(ys, vec![0.0, 20.0, 40.0]);
    // Dòng giữa phủ cả dòng (từ đầu dòng).
    assert_eq!(rects[1].origin.x, 0.0);
}

#[test]
fn empty_and_reversed_ranges_and_bad_indices() {
    let text = "Vie\u{0302}\u{0323}t";
    let l = layout(text, &STYLE);
    assert_eq!(l.selection_rects(2..2), Ok(vec![]));
    assert_eq!(
        l.selection_rects(std::ops::Range { start: 3, end: 1 }),
        Err(TextIndexError::OutOfRange)
    );
    assert_eq!(l.selection_rects(0..99), Err(TextIndexError::OutOfRange));
    // Giữa chữ gốc và dấu tổ hợp: ranh giới ký tự nhưng không phải grapheme.
    assert_eq!(
        l.selection_rects(0..3),
        Err(TextIndexError::NotGraphemeBoundary)
    );
    assert_eq!(
        l.caret_rect(3, Affinity::Downstream),
        Err(TextIndexError::NotGraphemeBoundary)
    );
    // Giữa một ký tự nhiều byte.
    let vn = layout("\u{1EC7}x", &STYLE);
    assert_eq!(
        vn.caret_rect(1, Affinity::Downstream),
        Err(TextIndexError::NotCharBoundary)
    );
    assert_eq!(
        vn.caret_rect(100, Affinity::Upstream),
        Err(TextIndexError::OutOfRange)
    );
}

#[test]
fn empty_layout_has_one_caret_at_the_origin() {
    let l = layout("", &STYLE);
    let r = l.caret_rect(0, Affinity::Downstream).unwrap();
    assert_eq!((r.origin.x, r.origin.y, r.size.width), (0.0, 0.0, 0.0));
    assert_eq!(r.size.height, 20.0);
    assert_eq!(
        l.hit_test(Point::new(9.0, 9.0)).unwrap(),
        CaretPosition {
            index: 0,
            affinity: Affinity::Downstream
        }
    );
    assert_eq!(l.selection_rects(0..0), Ok(vec![]));
    assert_eq!(
        l.caret_rect(1, Affinity::Downstream),
        Err(TextIndexError::OutOfRange)
    );
}

#[test]
fn no_index_or_point_panics_on_awkward_text() {
    let samples = [
        "a\r\nb\nc\r",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} x",
        "\u{FEFF}\u{200B}x",
        "\u{0E2A}\u{0E27}\u{0E31}\u{0E2A}\u{0E14}\u{0E35}",
        "\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}",
        "Tiếng Việt có dấu rất nhiều trong một đoạn văn dài",
    ];
    let wrapped = TextStyle::new(16.0).wrapped(60.0);
    for text in samples {
        for style in [&STYLE, &wrapped] {
            let l = layout(text, style);
            for i in 0..=text.len() + 2 {
                for aff in [Affinity::Upstream, Affinity::Downstream] {
                    let _ = l.caret_rect(i, aff);
                }
                let _ = l.selection_rects(0..i);
                let _ = l.selection_rects(i..text.len());
            }
            for y in [-10.0, 0.0, 10.0, 30.0, 1e6] {
                for x in [-10.0, 0.0, 15.0, 1e6] {
                    let hit = l.hit_test(Point::new(x, y)).unwrap();
                    assert!(
                        l.caret_rect(hit.index, hit.affinity).is_ok(),
                        "{text:?} {hit:?}"
                    );
                }
            }
        }
    }
}

/// Hồi quy hiệu năng: dựng bảng điểm dừng của MỘT dòng dài phải tăng gần tuyến tính theo độ dài
/// (trước đây `x_at` quét mọi glyph cho mỗi ranh giới: O(n²), 100k ký tự mất ~3,4 s ở release).
/// Gấp 4 lần văn bản: tuyến tính ≈ 4×, bình phương ≈ 16×; ngưỡng 10× tách hai trường hợp. Lấy giá
/// trị nhỏ nhất của vài lần đo để loại nhiễu.
#[test]
fn building_caret_stops_scales_linearly_with_line_length() {
    use std::time::Instant;
    fn first_caret_ms(chars: usize) -> f64 {
        let text: String = "Tiếng Việt có dấu, the quick brown fox. "
            .chars()
            .cycle()
            .take(chars)
            .collect();
        let mut best = f64::MAX;
        for _ in 0..3 {
            let layout = system().layout_text(&text, &STYLE, &[]).unwrap();
            let start = Instant::now();
            layout.caret_rect(0, Affinity::Downstream).unwrap(); // dựng bảng điểm dừng
            best = best.min(start.elapsed().as_secs_f64() * 1e3);
        }
        best
    }
    let small = first_caret_ms(6_000);
    let large = first_caret_ms(24_000);
    let ratio = large / small.max(0.05);
    assert!(
        ratio < 10.0,
        "caret table: {small:.2} ms at 6k chars, {large:.2} ms at 24k chars (x{ratio:.1}, linear is x4)"
    );
}

#[test]
fn many_short_lines_also_scale_linearly() {
    use std::time::Instant;
    fn first_caret_ms(chars: usize) -> f64 {
        let text: String = "word ".chars().cycle().take(chars).collect();
        let style = TextStyle::new(16.0).wrapped(200.0);
        let mut best = f64::MAX;
        for _ in 0..3 {
            let layout = system().layout_text(&text, &style, &[]).unwrap();
            let start = Instant::now();
            layout.caret_rect(0, Affinity::Downstream).unwrap();
            best = best.min(start.elapsed().as_secs_f64() * 1e3);
        }
        best
    }
    let small = first_caret_ms(10_000);
    let large = first_caret_ms(40_000);
    let ratio = large / small.max(0.05);
    assert!(ratio < 10.0, "x{ratio:.1} ({small:.2} ms -> {large:.2} ms)");
}
