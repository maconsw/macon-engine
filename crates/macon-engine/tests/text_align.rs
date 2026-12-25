//! Canh lề (issue #396): vị trí dòng, số đo, con trỏ, hit-test và vùng chọn ở năm giá trị `TextAlign`.
//! Chỉ dùng API công khai và font nhúng, không cần GPU.

use macon_engine::geometry::{Point, Rect};
use macon_engine::text::{Affinity, Span, TextAlign, TextLayout, TextStyle, TextSystem};

/// Có chữ Do Thái, Latin cơ bản và dấu cách.
const HEBREW: &[u8] = include_bytes!("fonts/MaconTestHebrew.ttf");

const ALL: [TextAlign; 5] = [
    TextAlign::Start,
    TextAlign::Left,
    TextAlign::Center,
    TextAlign::Right,
    TextAlign::End,
];

/// Dung sai (dp): phần nới 1/16384 của giới hạn xuống dòng và làm tròn số thực.
const NEAR: f32 = 0.05;

fn layout(text: &str, max_width: Option<f32>, align: TextAlign) -> TextLayout {
    let mut system = TextSystem::with_font_data(HEBREW.to_vec()).expect("font");
    let mut style = TextStyle::new(20.0).with_align(align);
    style.max_width = max_width;
    system.layout_text(text, &style, &[]).expect("layout")
}

fn caret_x(l: &TextLayout, index: usize) -> f32 {
    l.caret_rect(index, Affinity::Downstream)
        .expect("caret")
        .origin
        .x
}

fn advance(text: &str) -> f32 {
    layout(text, None, TextAlign::Start).size().width
}

/// Phần dư ở bên trái dòng, tính theo bảng của `TextAlign`.
fn left_of(align: TextAlign, rtl: bool, outer: f32, width: f32) -> f32 {
    let spare = outer - width;
    if spare < 0.0 {
        return if rtl { spare } else { 0.0 };
    }
    match (align, rtl) {
        (TextAlign::Left, _) | (TextAlign::Start, false) | (TextAlign::End, true) => 0.0,
        (TextAlign::Center, _) => spare / 2.0,
        _ => spare,
    }
}

/// Hộp mỗi dòng hiển thị có chữ (cả khoảng trắng còn lại của dòng) và số thứ tự dòng cứng chứa nó.
fn line_boxes(l: &TextLayout, text: &str) -> Vec<(usize, Rect)> {
    let rects = l.selection_rects(0..text.len()).expect("selection");
    rects
        .into_iter()
        .map(|r| {
            let middle = Point::new(
                r.origin.x + r.size.width / 2.0,
                r.origin.y + r.size.height / 2.0,
            );
            let at = l.hit_test(middle).expect("hit").index;
            (text[..at].matches('\n').count(), r)
        })
        .collect()
}

/// (chữ, `max_width`, từng dòng cứng có phải RTL không)
fn cases() -> Vec<(&'static str, Option<f32>, Vec<bool>)> {
    let texts = [
        ("abc def abc\nabc\nabc def", vec![false, false, false]),
        ("שלום שלום\nשלום\nשלום שלום שלום", vec![true, true, true]),
        ("abc def abc def\nשלום\nabc", vec![false, true, false]),
        ("שלום abc שלום\nabc שלום abc def", vec![true, false]),
        ("abc", vec![false]),
        ("שלום", vec![true]),
    ];
    texts
        .into_iter()
        .flat_map(|(text, rtl)| {
            [None, Some(90.0), Some(400.0)].map(|max_width| (text, max_width, rtl.clone()))
        })
        .collect()
}

#[test]
fn every_value_puts_every_line_at_its_edge() {
    let mut soft_wrapped = 0;
    for (text, max_width, rtl) in cases() {
        for align in ALL {
            let l = layout(text, max_width, align);
            let outer = max_width.unwrap_or(l.size().width);
            let boxes = line_boxes(&l, text);
            assert_eq!(boxes.len(), l.line_count(), "{text:?} {align:?}: {boxes:?}");
            soft_wrapped += boxes.len() - rtl.len();
            for (hard, r) in boxes {
                let expected = left_of(align, rtl[hard], outer, r.size.width);
                assert!(
                    (r.origin.x - expected).abs() < NEAR,
                    "{text:?} {max_width:?} {align:?} dòng cứng {hard}: {}, cần {expected}",
                    r.origin.x
                );
            }
        }
    }
    assert!(soft_wrapped > 0, "phải có dòng ngắt mềm");
}

#[test]
fn size_and_line_count_do_not_depend_on_the_alignment() {
    for (text, max_width, _) in cases() {
        let start = layout(text, max_width, TextAlign::Start);
        for align in ALL {
            let l = layout(text, max_width, align);
            assert_eq!(l.size(), start.size(), "{text:?} {max_width:?} {align:?}");
            assert_eq!(l.line_count(), start.line_count(), "{text:?} {align:?}");
        }
    }
}

#[test]
fn start_is_the_default() {
    assert_eq!(TextAlign::default(), TextAlign::Start);
    let style = TextStyle::new(20.0);
    assert_eq!(style, style.with_align(TextAlign::Start));
    assert_ne!(style, style.with_align(TextAlign::Left));
    const CONST: TextStyle = TextStyle::new(20.0).with_align(TextAlign::End);
    assert_eq!(CONST.align, TextAlign::End);
}

#[test]
fn caret_on_an_empty_line_is_at_the_aligned_edge() {
    // (chữ, chỉ số byte của các dòng trống)
    let cases: [(&str, &[usize]); 5] = [
        ("", &[0]),
        ("\n\n", &[0, 1, 2]),
        ("\nabc def\n\nabc\n", &[0, 9, 14]),
        ("\nשלום", &[0]),
        ("שלום\n", &[9]),
    ];
    for (text, empty) in cases {
        for max_width in [None, Some(200.0)] {
            for align in ALL {
                let l = layout(text, max_width, align);
                let outer = max_width.unwrap_or(l.size().width);
                let expected = left_of(align, false, outer, 0.0);
                for &index in empty {
                    let caret = l.caret_rect(index, Affinity::Downstream).expect("caret");
                    assert!(
                        (caret.origin.x - expected).abs() < NEAR,
                        "{text:?} {max_width:?} {align:?} @{index}: {}, cần {expected}",
                        caret.origin.x
                    );
                    let y = caret.origin.y + caret.size.height / 2.0;
                    for x in [-10.0, outer / 2.0, outer + 10.0] {
                        let hit = l.hit_test(Point::new(x, y)).expect("hit");
                        assert_eq!(hit.index, index, "{text:?} {align:?} x={x}");
                    }
                }
            }
        }
    }
}

/// Bấm vào giữa con trỏ của mọi ranh giới trả về đúng vị trí đó, kể cả dòng lẫn hai hướng.
#[test]
fn hit_test_follows_the_aligned_carets() {
    for (text, max_width, _) in cases() {
        for align in ALL {
            let l = layout(text, max_width, align);
            for (index, _) in text.char_indices() {
                for affinity in [Affinity::Upstream, Affinity::Downstream] {
                    let caret = l.caret_rect(index, affinity).expect("caret");
                    let point =
                        Point::new(caret.origin.x, caret.origin.y + caret.size.height / 2.0);
                    let hit = l.hit_test(point).expect("hit");
                    let back = l.caret_rect(hit.index, hit.affinity).expect("caret");
                    assert!(
                        (back.origin.x - caret.origin.x).abs() < NEAR
                            && back.origin.y == caret.origin.y,
                        "{text:?} {max_width:?} {align:?} @{index}: {caret:?} {back:?}"
                    );
                }
            }
        }
    }
}

/// Vùng chọn dời theo dòng mà không đổi bề rộng.
#[test]
fn selection_moves_with_the_line() {
    let text = "abc def abc\nabc";
    let start = layout(text, Some(300.0), TextAlign::Start);
    let right = layout(text, Some(300.0), TextAlign::Right);
    let a = start.selection_rects(13..15).expect("selection");
    let b = right.selection_rects(13..15).expect("selection");
    assert_eq!((a.len(), b.len()), (1, 1));
    assert!((a[0].size.width - b[0].size.width).abs() < NEAR);
    assert!(
        (b[0].origin.x + b[0].size.width - 300.0).abs() < NEAR,
        "{b:?}"
    );
}

/// Dòng rộng hơn khung: LTR bám mép trái, RTL bám mép phải, ở mọi giá trị.
#[test]
fn a_line_wider_than_the_box_keeps_to_its_start_edge() {
    for (text, rtl) in [("abc", false), ("שלום", true)] {
        for align in ALL {
            let l = layout(text, Some(2.0), align);
            assert_eq!(l.line_count(), text.chars().count());
            for (_, r) in line_boxes(&l, text) {
                assert!(r.size.width > 2.0, "mỗi chữ rộng hơn khung");
                let edge = if rtl {
                    r.origin.x + r.size.width
                } else {
                    r.origin.x
                };
                let expected = if rtl { 2.0 } else { 0.0 };
                assert!((edge - expected).abs() < NEAR, "{text:?} {align:?}: {r:?}");
            }
        }
    }
}

/// Khoảng trắng cuối dòng cứng tính vào bề rộng của dòng (như `measure`).
#[test]
fn trailing_spaces_of_a_hard_line_count() {
    let space = advance("a ") - advance("a");
    let text = "abc  \nabc def abc";
    for max_width in [None, Some(300.0)] {
        let l = layout(text, max_width, TextAlign::Right);
        let outer = max_width.unwrap_or(l.size().width);
        assert!((caret_x(&l, 5) - outer).abs() < NEAR, "sau dấu cách cuối");
        let letters = caret_x(&l, 3);
        assert!(
            (letters - (outer - 2.0 * space)).abs() < NEAR,
            "hết chữ ở {letters}, khung {outer}, dấu cách {space}"
        );
    }
}

/// Dấu cách ở chỗ xuống dòng mềm không tính; dấu cách thêm chỉ tính khi còn vừa khung.
#[test]
fn the_space_at_a_soft_wrap_does_not_count() {
    let space = advance("a ") - advance("a");
    let word = advance("abc");
    let end_of_letters = |text: &str, max_width: f32| {
        let l = layout(text, Some(max_width), TextAlign::Right);
        assert_eq!(l.line_count(), 2, "{text:?}");
        let r = l.selection_rects(2..3).expect("selection")[0];
        max_width - (r.origin.x + r.size.width)
    };
    let roomy = word + 3.0 * space;
    assert!(end_of_letters("abc abc", roomy).abs() < NEAR);
    let two = end_of_letters("abc  abc", roomy);
    assert!((two - space).abs() < NEAR, "{two}, dấu cách {space}");
    let tight = end_of_letters("abc  abc", word + 0.5);
    assert!(tight.abs() < NEAR, "{tight}");
}

/// Span đổi cỡ không đổi luật canh.
#[test]
fn sized_spans_are_aligned_by_the_real_line_width() {
    let mut system = TextSystem::with_font_data(HEBREW.to_vec()).expect("font");
    let style = TextStyle::new(20.0)
        .with_max_width(300.0)
        .with_align(TextAlign::Center);
    let spans = [Span::new(0..1).with_size(40.0)];
    let l = system
        .layout_text("abc\nabc", &style, &spans)
        .expect("layout");
    for (_, r) in line_boxes(&l, "abc\nabc") {
        assert!(
            (r.origin.x + r.size.width / 2.0 - 150.0).abs() < NEAR,
            "{r:?}"
        );
    }
}
