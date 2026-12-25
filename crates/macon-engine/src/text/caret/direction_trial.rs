//! Bản thử (chỉ test, không có API) cho `TextDirection` của ADR 0016 QĐ-15: ép hướng đoạn với cosmic-text 0.19 bằng
//! LRM/RLM chèn vào BẢN SAO nội bộ của từng dòng cứng, rồi đưa bảng điểm dừng về chỉ số của chuỗi gốc. Con trỏ,
//! `hit_test` và vùng chọn chạy bằng mã thật trên bảng đó. Kết luận: `changes/TEXT-DIRECTION.md`.

use std::sync::{Arc, OnceLock};

use super::*;
use crate::text::shaping::hard_lines;
use crate::text::{Span, TextAlign, TextStyle, TextSystem};

const HEBREW: &[u8] = include_bytes!("../../../tests/fonts/MaconTestHebrew.ttf");
const ARABIC: &[u8] = include_bytes!("../../../tests/fonts/MaconTestArabic.ttf");
const CJK: &[u8] = include_bytes!("../../../tests/fonts/MaconTestCjk.ttf");
const VIETNAMESE: &[u8] = include_bytes!("../../../tests/fonts/BeVietnamPro-Regular.ttf");

const LTR: char = '\u{200e}';
const RTL: char = '\u{200f}';
/// Số byte UTF-8 của mỗi dấu.
const MARK: usize = 3;
const NEAR: f32 = 0.01;

fn fonts(data: &[u8]) -> TextSystem {
    TextSystem::with_font_data(data.to_vec()).unwrap()
}

fn plain(system: &mut TextSystem, text: &str, style: &TextStyle, spans: &[Span]) -> TextLayout {
    system.shape_layout(text, style, spans, 1.0).unwrap()
}

/// Bố cục của chuỗi đã chèn dấu ở đầu mỗi dòng cứng (kể cả dòng trống), và vị trí các dấu trong chuỗi đó.
fn marked(
    system: &mut TextSystem,
    text: &str,
    style: &TextStyle,
    spans: &[Span],
    mark: char,
) -> (TextLayout, Vec<usize>) {
    let starts: Vec<usize> = hard_lines(text).iter().map(|l| l.start).collect();
    let mut source = String::new();
    let mut at = Vec::new();
    let mut done = 0;
    for &start in &starts {
        source.push_str(&text[done..start]);
        at.push(source.len());
        source.push(mark);
        done = start;
    }
    source.push_str(&text[done..]);
    // Span bắt đầu ở đầu dòng phủ cả dấu: để dấu ở cỡ của đoạn thì nó có thể làm dòng cao lên.
    let shift = |p: usize| p + MARK * starts.partition_point(|&s| s < p);
    let spans: Vec<Span> = spans
        .iter()
        .cloned()
        .map(|mut s| {
            s.range = shift(s.range.start)..shift(s.range.end);
            s
        })
        .collect();
    let layout = system.shape_layout(&source, style, &spans, 1.0).unwrap();
    (layout, at)
}

/// Bố cục ép hướng, mọi chỉ số byte tính theo `text`.
fn forced(
    system: &mut TextSystem,
    text: &str,
    style: &TextStyle,
    spans: &[Span],
    mark: char,
) -> TextLayout {
    let (inner, at) = marked(system, text, style, spans, mark);
    let mut lines = inner.compute_lines();
    for line in &mut lines {
        // Điểm dừng đứng trước dấu không có trong chuỗi gốc.
        line.stops.retain(|s| at.binary_search(&s.index).is_err());
        for stop in &mut line.stops {
            if at.binary_search(&(stop.index - MARK)).is_ok() {
                // Cạnh cuối của dấu không phải chỗ đứng của con trỏ: ở đầu dòng chỉ có ký tự đứng sau.
                stop.up = stop.down;
            }
            stop.index -= MARK * at.partition_point(|&m| m < stop.index);
        }
    }
    let stops = Arc::new(OnceLock::new());
    assert!(stops.set(lines).is_ok());
    TextLayout {
        text: text.into(),
        stops,
        line_starts: hard_lines(text).iter().map(|l| l.start).collect(),
        ..inner
    }
}

fn x(l: &TextLayout, index: usize, affinity: Affinity) -> f32 {
    l.caret_rect(index, affinity).unwrap().origin.x
}

/// Một dòng: đỉnh, chiều cao, ngắt mềm, và các điểm dừng (chỉ số, `x` Upstream, `x` Downstream).
type LineRow = (f32, f32, bool, Vec<(usize, f32, f32)>);

fn table(l: &TextLayout) -> Vec<LineRow> {
    let stops = |line: &LineStops| line.stops.iter().map(|s| (s.index, s.up, s.down)).collect();
    l.lines()
        .iter()
        .map(|line| (line.top, line.height, line.soft_end, stops(line)))
        .collect()
}

fn assert_same_table(a: &TextLayout, b: &TextLayout, what: &str) {
    let (a, b) = (table(a), table(b));
    assert_eq!(a.len(), b.len(), "{what}: số dòng");
    for (a, b) in a.iter().zip(&b) {
        assert_eq!((a.0, a.1, a.2), (b.0, b.1, b.2), "{what}: dòng");
        assert_eq!(a.3.len(), b.3.len(), "{what}: số điểm dừng");
        for (a, b) in a.3.iter().zip(&b.3) {
            let near = (a.1 - b.1).abs() < NEAR && (a.2 - b.2).abs() < NEAR;
            assert!(a.0 == b.0 && near, "{what}: {a:?} {b:?}");
        }
    }
}

fn styles() -> Vec<TextStyle> {
    let base = TextStyle::new(16.0);
    let mut out = Vec::new();
    for align in [
        TextAlign::Start,
        TextAlign::Left,
        TextAlign::Center,
        TextAlign::Right,
        TextAlign::End,
    ] {
        out.push(base.with_align(align));
        out.push(base.with_max_width(70.0).with_align(align));
        out.push(base.with_max_width(400.0).with_align(align));
    }
    out
}

/// Ép đúng hướng mà cosmic-text tự dò thì KHÔNG được đổi gì: đây là phép so độc lập cho cách ánh xạ chỉ số.
#[test]
fn forcing_the_detected_direction_changes_nothing() {
    let ltr = [
        "abc שלום def (12) עולם.",
        "a\nbc שלום\r\nlonger line of words here\nz ",
        "x",
    ];
    let rtl = [
        "שלום abc עולם (12) def.",
        "ש\nשלום abc עולם שלום עולם\r\nם ",
        "ש",
    ];
    for (texts, mark) in [(ltr, LTR), (rtl, RTL)] {
        for text in texts {
            for style in styles() {
                let end = text.find(['\n', ' ']).unwrap_or(text.len());
                for spans in [vec![], vec![Span::new(0..end).with_size(9.0)]] {
                    let mut system = fonts(HEBREW);
                    let a = plain(&mut system, text, &style, &spans);
                    let b = forced(&mut system, text, &style, &spans, mark);
                    let what = format!("{text:?} {style:?} {spans:?}");
                    assert_same_table(&a, &b, &what);
                    assert!((a.size.width - b.size.width).abs() < NEAR, "{what}");
                    assert_eq!(a.size.height, b.size.height, "{what}");
                }
            }
        }
    }
}

/// Như trên với chữ Ả Rập nối nét và ghép glyph.
#[test]
fn a_mark_does_not_change_arabic_joining() {
    let mut system = fonts(ARABIC);
    for style in styles() {
        let text = "سلام لا abc عليكم\nلا";
        let a = plain(&mut system, text, &style, &[]);
        let b = forced(&mut system, text, &style, &[], RTL);
        assert_same_table(&a, &b, &format!("{style:?}"));
    }
}

/// Đoạn mở đầu bằng chữ Latin, ép RTL: ca mà hướng tự dò cho kết quả sai.
#[test]
fn a_latin_first_line_can_be_forced_right_to_left() {
    let mut system = fonts(HEBREW);
    let text = "abc שלום";
    let style = TextStyle::new(16.0);
    let abc = system.measure("abc", &style).width;
    let l = forced(&mut system, text, &style, &[], RTL);
    let width = l.size().width;
    // Trên màn hình, từ phải sang trái: abc, dấu cách, chữ Do Thái.
    for (index, affinity, expected) in [
        (0, Affinity::Upstream, width - abc),
        (0, Affinity::Downstream, width - abc),
        (3, Affinity::Upstream, width),
        (3, Affinity::Downstream, width - abc),
        (text.len(), Affinity::Downstream, 0.0),
    ] {
        let got = x(&l, index, affinity);
        assert!((got - expected).abs() < NEAR, "{index} {affinity:?}: {got}");
    }
    let rects = l.selection_rects(0..3).unwrap();
    assert_eq!(rects.len(), 1);
    assert!((rects[0].origin.x - (width - abc)).abs() < NEAR);
    // `Start` của dòng RTL là mép phải của khung.
    let wide = style.with_max_width(300.0);
    let l = forced(&mut system, text, &wide, &[], RTL);
    assert!((x(&l, 3, Affinity::Upstream) - 300.0).abs() < 0.1);
}

#[test]
fn a_hebrew_first_line_can_be_forced_left_to_right() {
    let mut system = fonts(HEBREW);
    let text = "שלום abc";
    let style = TextStyle::new(16.0);
    let hebrew = system.measure("שלום", &style).width;
    let l = forced(&mut system, text, &style, &[], LTR);
    let width = l.size().width;
    for (index, affinity, expected) in [
        (0, Affinity::Upstream, hebrew),
        (0, Affinity::Downstream, hebrew),
        ("שלום".len(), Affinity::Upstream, 0.0),
        ("שלום".len(), Affinity::Downstream, hebrew),
        (text.len(), Affinity::Downstream, width),
    ] {
        let got = x(&l, index, affinity);
        assert!((got - expected).abs() < NEAR, "{index} {affinity:?}: {got}");
    }
}

/// Ép ngược hướng tự dò: không mất chữ, con trỏ nào cũng trỏ lại được bằng `hit_test`, vùng chọn phủ đủ.
#[test]
fn every_caret_round_trips_when_the_direction_is_reversed() {
    let mut system = fonts(HEBREW);
    for text in [
        "שלום",
        "abc",
        "abc שלום def (12) עולם.",
        "שלום abc עולם (12) def.",
        "שלום עולם שלום עולם שלום\n\nabc def ghi jkl mno pqr",
    ] {
        for style in styles() {
            for mark in [LTR, RTL] {
                let what = format!("{text:?} {style:?} {mark:?}");
                let l = forced(&mut system, text, &style, &[], mark);
                for (line, run) in l.lines().iter().zip(l.buffer.layout_runs()) {
                    assert_eq!(run.rtl, mark == RTL, "{what}");
                    let y = line.top + line.height / 2.0;
                    for stop in &line.stops {
                        for at in [stop.up, stop.down] {
                            let hit = l.hit_test(Point::new(at, y)).unwrap();
                            let back = l.caret_rect(hit.index, hit.affinity).unwrap();
                            assert!((back.origin.x - at).abs() < NEAR, "{what} {}", stop.index);
                        }
                    }
                }
                for (i, c) in text.char_indices().filter(|(_, c)| !c.is_whitespace()) {
                    let rects = l.selection_rects(i..i + c.len_utf8()).unwrap();
                    let width: f32 = rects.iter().map(|r| r.size.width).sum();
                    assert!(width > 1.0, "{what}: mất {c:?} ở {i}");
                }
            }
        }
    }
}

/// Dòng trống cũng theo hướng ép: con trỏ ở mép phải khi `Start` và RTL, không cần `empty_line_x`.
#[test]
fn an_empty_line_follows_the_forced_direction() {
    let mut system = fonts(HEBREW);
    let style = TextStyle::new(16.0).with_max_width(200.0);
    for text in ["", "abc\n\nabc"] {
        let at = if text.is_empty() { 0 } else { 4 };
        let l = forced(&mut system, text, &style, &[], RTL);
        assert!(
            (x(&l, at, Affinity::Downstream) - 200.0).abs() < 0.1,
            "{text:?}"
        );
        let l = forced(&mut system, text, &style, &[], LTR);
        assert!(x(&l, at, Affinity::Downstream).abs() < NEAR, "{text:?}");
    }
}

/// Dấu không tạo chỗ xuống dòng mới khi ký tự đầu còn vừa khung, kể cả từ dài phải ngắt giữa và chữ Hán (được ngắt
/// ngay sau dấu).
#[test]
fn a_mark_does_not_add_line_breaks_when_the_first_glyph_fits() {
    for (font, text) in [
        (CJK, "中文中文，中文。"),
        (VIETNAMESE, "Nghiêngnghiêngnghiêng nghiêng"),
        (VIETNAMESE, "  (abc) đường"),
    ] {
        let mut system = fonts(font);
        for width in 17..=80 {
            let style = TextStyle::new(16.0).with_max_width(width as f32);
            let a = plain(&mut system, text, &style, &[]);
            let b = forced(&mut system, text, &style, &[], LTR);
            assert_same_table(&a, &b, &format!("{text:?} {width}"));
        }
    }
}

/// CHỖ HỞ đã biết: khung hẹp hơn chính glyph đầu thì cosmic-text để dấu đứng riêng, thành một dòng trống thừa.
#[test]
fn a_box_narrower_than_the_first_glyph_gains_an_empty_line() {
    let mut system = fonts(VIETNAMESE);
    let style = TextStyle::new(16.0).with_max_width(10.0);
    let a = plain(&mut system, "abc", &style, &[]);
    let b = forced(&mut system, "abc", &style, &[], LTR);
    assert_eq!((a.line_count(), b.line_count()), (3, 4));
}

/// Dấu thành một glyph vô hình mỗi dòng cứng; font không có U+200E/U+200F cũng không tính là thiếu glyph.
#[test]
fn a_mark_costs_one_glyph_per_hard_line_and_is_not_reported_missing() {
    let style = TextStyle::new(16.0);
    for font in [VIETNAMESE, HEBREW, ARABIC, CJK] {
        for mark in [LTR, RTL] {
            let mut system = fonts(font);
            let a = plain(&mut system, "abc\n\nabc", &style, &[]);
            let b = forced(&mut system, "abc\n\nabc", &style, &[], mark);
            assert_eq!(b.report.glyphs, a.report.glyphs + 3);
            assert_eq!((b.report.missing, b.report.fallback), (0, 0));
        }
    }
}
