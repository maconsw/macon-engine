//! E6b.1: BiDi (Auto) cho caret, hit_test và selection_rects, với font test Hebrew/Arabic (xem
//! `tests/fonts/README.md`). Font nhúng, xác định, không GPU.
//!
//! Hướng `Ltr`/`Rtl` tường minh CHƯA hỗ trợ (cosmic-text không cho đặt mức đoạn; không dùng hack
//! LRM/RLM): hướng đoạn luôn là `Auto`.

use macon_engine::geometry::{Point, Rect};
use macon_engine::text::{Affinity, FontFamily, TextLayout, TextStyle, TextSystem};
use macon_engine::text_index::next_grapheme;

const HEBREW: &[u8] = include_bytes!("fonts/MaconTestHebrew.ttf");
const ARABIC: &[u8] = include_bytes!("fonts/MaconTestArabic.ttf");

struct Setup {
    system: TextSystem,
    style: TextStyle,
}

fn setup(font: &[u8]) -> Setup {
    let system = TextSystem::with_font_data(font.to_vec()).expect("font");
    Setup {
        system,
        style: TextStyle::new(20.0).with_family(FontFamily::SansSerif),
    }
}

fn layout(font: &[u8], text: &str) -> TextLayout {
    let mut s = setup(font);
    s.system.layout_text(text, &s.style, &[]).expect("layout")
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

fn x(l: &TextLayout, i: usize, a: Affinity) -> f32 {
    l.caret_rect(i, a).unwrap().origin.x
}

fn width(l: &TextLayout) -> f32 {
    l.size().width
}

const HE: &str = "שלום"; // 4 ký tự, mỗi ký tự 2 byte
const MIXED: &str = "abc שלום def"; // LTR, một đoạn RTL ở giữa

#[test]
fn glyphs_exist_for_hebrew_and_arabic_test_fonts() {
    for (font, text) in [(HEBREW, HE), (ARABIC, "مرحبا بالعالم"), (HEBREW, MIXED)] {
        let l = layout(font, text);
        assert_eq!(l.glyph_report().missing, 0, "{text}");
        assert!(l.size().width > 0.0);
    }
}

#[test]
fn pure_rtl_text_runs_right_to_left_in_logical_order() {
    for (font, text) in [(HEBREW, HE), (ARABIC, "مرحبا")] {
        let l = layout(font, text);
        let b = boundaries(text);
        let xs: Vec<f32> = b.iter().map(|&i| x(&l, i, Affinity::Downstream)).collect();
        // Đầu chuỗi ở mép PHẢI, cuối chuỗi ở mép TRÁI; x giảm dần theo offset.
        assert!(xs.windows(2).all(|w| w[0] > w[1]), "{text}: {xs:?}");
        assert!(
            (xs[0] - width(&l)).abs() < 0.01,
            "{text}: start at right edge"
        );
        assert!(xs.last().unwrap().abs() < 0.01, "{text}: end at left edge");
    }
}

#[test]
fn latin_first_paragraph_is_ltr_and_hebrew_first_is_rtl() {
    let ltr = layout(HEBREW, "ab שלום");
    let rtl = layout(HEBREW, "שלום ab");
    assert!(
        x(&ltr, 0, Affinity::Downstream) < 1.0,
        "LTR starts at the left"
    );
    assert!(
        x(&rtl, 0, Affinity::Downstream) > width(&rtl) - 1.0,
        "RTL starts at the right"
    );
}

#[test]
fn mixed_text_keeps_latin_runs_ltr_and_reverses_only_the_hebrew_run() {
    let l = layout(HEBREW, MIXED);
    let he_start = MIXED.find('ש').unwrap();
    let he_end = he_start + HE.len();
    // "abc " tăng dần ở bên trái.
    let left: Vec<f32> = (0..=4).map(|i| x(&l, i, Affinity::Upstream)).collect();
    assert!(left.windows(2).all(|w| w[0] < w[1]), "{left:?}");
    // Trong đoạn Hebrew x giảm dần theo offset.
    let offsets = boundaries(HE);
    let mut inside: Vec<f32> = offsets[..offsets.len() - 1]
        .iter()
        .map(|&o| x(&l, he_start + o, Affinity::Downstream))
        .collect();
    // Cuối đoạn: Upstream bám vào ký tự cuối của đoạn (mép trái); Downstream sẽ bám vào " def".
    inside.push(x(&l, he_end, Affinity::Upstream));
    assert!(inside.windows(2).all(|w| w[0] > w[1]), "{inside:?}");
    // " def" ở bên phải đoạn Hebrew và tăng dần.
    let right: Vec<f32> = (he_end..=MIXED.len())
        .filter(|i| MIXED.is_char_boundary(*i))
        .map(|i| x(&l, i, Affinity::Downstream))
        .collect();
    assert!(right.windows(2).all(|w| w[0] < w[1]), "{right:?}");
    assert!(right[0] > left[left.len() - 1]);
}

#[test]
fn caret_at_a_bidi_boundary_has_two_positions_by_affinity() {
    let l = layout(HEBREW, MIXED);
    let he_start = MIXED.find('ש').unwrap(); // sau "abc ", trước ש
    let he_end = he_start + HE.len(); // sau ם, trước " def"
    // Đầu đoạn Hebrew: Upstream bám vào khoảng trắng (mép phải của nó), Downstream bám vào ש (mép
    // PHẢI của đoạn Hebrew): hai chỗ khác nhau, Downstream nằm bên phải.
    let (up, down) = (
        x(&l, he_start, Affinity::Upstream),
        x(&l, he_start, Affinity::Downstream),
    );
    assert!(down > up + 1.0, "start boundary: up {up}, down {down}");
    // Cuối đoạn Hebrew: Upstream bám vào ם (mép TRÁI của đoạn), Downstream bám vào khoảng trắng sau
    // (mép trái của " def"... nằm bên phải đoạn): Downstream bên phải Upstream.
    let (up2, down2) = (
        x(&l, he_end, Affinity::Upstream),
        x(&l, he_end, Affinity::Downstream),
    );
    assert!(down2 > up2 + 1.0, "end boundary: up {up2}, down {down2}");
    // Ngoài ranh giới BiDi hai affinity trùng nhau (giữa "ab" và "c").
    assert_eq!(x(&l, 1, Affinity::Upstream), x(&l, 1, Affinity::Downstream));
    assert_eq!(
        x(&l, he_start + 2, Affinity::Upstream),
        x(&l, he_start + 2, Affinity::Downstream)
    );
}

#[test]
fn hit_test_and_caret_rect_round_trip_in_display_order() {
    for (font, text) in [
        (HEBREW, MIXED),
        (HEBREW, "שלום abc 123 שלום"),
        (ARABIC, "abc مرحبا بالعالم def"),
        (HEBREW, HE),
    ] {
        let l = layout(font, text);
        for &i in &boundaries(text) {
            for a in [Affinity::Upstream, Affinity::Downstream] {
                let r: Rect = l.caret_rect(i, a).unwrap();
                let pos = l
                    .hit_test(Point::new(r.origin.x, r.origin.y + r.size.height / 2.0))
                    .unwrap();
                let back = l.caret_rect(pos.index, pos.affinity).unwrap();
                assert_eq!(back, r, "{text:?} index {i} {a:?} -> {pos:?}");
            }
        }
    }
}

#[test]
fn hit_test_outside_the_box_snaps_to_the_visual_ends() {
    let l = layout(HEBREW, MIXED);
    let left = l.hit_test(Point::new(-1000.0, 5.0)).unwrap();
    let right = l.hit_test(Point::new(1e6, 5.0)).unwrap();
    // Đoạn đầu tiên là LTR: mép trái là offset 0; mép phải là cuối chuỗi.
    assert_eq!(left.index, 0);
    assert_eq!(right.index, MIXED.len());
    // Văn bản RTL: ngược lại.
    let rtl = layout(HEBREW, HE);
    assert_eq!(
        rtl.hit_test(Point::new(-1000.0, 5.0)).unwrap().index,
        HE.len()
    );
    assert_eq!(rtl.hit_test(Point::new(1e6, 5.0)).unwrap().index, 0);
}

#[test]
fn selecting_the_whole_hebrew_run_is_one_rect_and_a_split_selection_is_two() {
    let l = layout(HEBREW, MIXED);
    let he_start = MIXED.find('ש').unwrap();
    let he_end = he_start + HE.len();
    let run = l.selection_rects(he_start..he_end).unwrap();
    assert_eq!(run.len(), 1, "{run:?}");
    // Từ 'c' qua dấu cách tới hết ש: "c " ở bên trái đoạn Hebrew, ש ở mép phải của nó: hai đoạn rời.
    let split = l.selection_rects(2..he_start + 2).unwrap();
    assert_eq!(split.len(), 2, "{split:?}");
    assert!(
        split[0].origin.x < split[1].origin.x,
        "visual order: {split:?}"
    );
    assert!(split[0].origin.x + split[0].size.width < split[1].origin.x);
    // Toàn bộ chuỗi là một khối liền.
    let all = l.selection_rects(0..MIXED.len()).unwrap();
    assert_eq!(all.len(), 1);
    assert!((all[0].size.width - width(&l)).abs() < 0.05);
}

#[test]
fn single_grapheme_selections_tile_the_text_without_gaps() {
    for (font, text) in [(HEBREW, MIXED), (ARABIC, "abc مرحبا def"), (HEBREW, HE)] {
        let l = layout(font, text);
        let b = boundaries(text);
        let mut rects: Vec<Rect> = Vec::new();
        for pair in b.windows(2) {
            let r = l.selection_rects(pair[0]..pair[1]).unwrap();
            assert!(!r.is_empty(), "{text:?} {pair:?}");
            rects.extend(r);
        }
        rects.sort_by(|a, c| a.origin.x.total_cmp(&c.origin.x));
        let total: f32 = rects.iter().map(|r| r.size.width).sum();
        assert!(
            (total - width(&l)).abs() < 0.1,
            "{text:?}: {total} vs {}",
            width(&l)
        );
        for w in rects.windows(2) {
            let gap = w[1].origin.x - (w[0].origin.x + w[0].size.width);
            assert!(gap.abs() < 0.05, "{text:?}: gap {gap}");
        }
    }
}

#[test]
fn arabic_joining_letters_share_a_glyph_but_still_have_a_caret_between_them() {
    // لا là ligature (lam + alef): một glyph cho hai ký tự; caret giữa chúng nằm GIỮA ligature.
    let text = "لا";
    let l = layout(ARABIC, text);
    let mid = 2; // mỗi ký tự 2 byte
    let (start, middle, end) = (
        x(&l, 0, Affinity::Downstream),
        x(&l, mid, Affinity::Downstream),
        x(&l, text.len(), Affinity::Downstream),
    );
    assert!(start > middle && middle > end, "{start} {middle} {end}");
}

#[test]
fn wrapped_rtl_paragraph_keeps_affinity_at_the_soft_wrap() {
    let mut s = setup(HEBREW);
    let text = "שלוםשלוםשלוםשלוםשלוםשלום"; // một từ dài: xuống dòng giữa từ
    let style = TextStyle::new(20.0).with_max_width(90.0);
    let l = s.system.layout_text(text, &style, &[]).unwrap();
    assert!(l.line_count() > 1);
    let b = boundaries(text);
    let mut line_breaks = 0;
    for &i in &b {
        let up = l.caret_rect(i, Affinity::Upstream).unwrap();
        let down = l.caret_rect(i, Affinity::Downstream).unwrap();
        if up.origin.y < down.origin.y {
            line_breaks += 1; // ở chỗ xuống dòng mềm hai affinity nằm trên hai dòng
        }
        // Khứ hồi vẫn đúng ở mọi chỗ.
        for r in [up, down] {
            let pos = l
                .hit_test(Point::new(r.origin.x, r.origin.y + r.size.height / 2.0))
                .unwrap();
            assert_eq!(
                l.caret_rect(pos.index, pos.affinity).unwrap(),
                r,
                "index {i}"
            );
        }
    }
    assert!(line_breaks >= 1);
}

/// Vị trí x (dp) của con trỏ đầu mỗi dòng cứng.
fn line_starts_x(l: &TextLayout, text: &str) -> Vec<f32> {
    let starts = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1));
    starts.map(|i| x(l, i, Affinity::Downstream)).collect()
}

/// Không đặt `max_width`: mọi dòng RTL bắt đầu ở mép PHẢI của hộp chữ, dòng LTR ở mép trái, dù dòng dài
/// ngắn khác nhau.
#[test]
fn hard_lines_without_max_width_align_to_the_edges_of_the_text_box() {
    for (font, text, rtl) in [
        (HEBREW, "שלום\nשלום שלום שלום", vec![true, true]),
        (HEBREW, "שלום שלום abc\nשלום", vec![true, true]),
        (HEBREW, "שלום \nשלום שלום  ", vec![true, true]),
        (
            HEBREW,
            "abc def abc def\nשלום\nabc",
            vec![false, true, false],
        ),
        (
            ARABIC,
            "مرحبا\nabc\nمرحبا بالعالم abc",
            vec![true, false, true],
        ),
    ] {
        let l = layout(font, text);
        assert_eq!(l.line_count(), rtl.len(), "{text:?}: không thêm dòng");
        for (at, rtl) in line_starts_x(&l, text).into_iter().zip(rtl) {
            let edge = if rtl { width(&l) } else { 0.0 };
            assert!((at - edge).abs() < 0.05, "{text:?}: {at}, mép {edge}");
        }
    }
}

/// Có `max_width`: dòng RTL bắt đầu ở `max_width`, dòng LTR ở 0; `size` chỉ là bề rộng dòng dài nhất.
#[test]
fn hard_lines_with_max_width_align_to_the_edges_of_max_width() {
    let text = "abc\nשלום abc\nשלום";
    let mut s = setup(HEBREW);
    let style = s.style.with_max_width(300.0);
    let l = s.system.layout_text(text, &style, &[]).unwrap();
    let xs = line_starts_x(&l, text);
    assert!(xs[0].abs() < 0.05, "{xs:?}");
    assert!((xs[1] - 300.0).abs() < 0.05, "{xs:?}");
    assert!((xs[2] - 300.0).abs() < 0.05, "{xs:?}");
    assert!(width(&l) < 150.0);
}

/// Đoạn Ả Rập/Do Thái lẫn Latin, nhiều dòng (ngắt cứng và ngắt mềm): con trỏ khứ hồi qua `hit_test`, mỗi
/// dòng chọn hết là một khối bắt đầu và kết thúc trong khung.
#[test]
fn mixed_paragraphs_keep_caret_and_selection_consistent_on_every_line() {
    for (font, text) in [
        (HEBREW, "שלום abc 123 שלום def שלום\nabc שלום def"),
        (ARABIC, "مرحبا abc بالعالم def مرحبا\nabc مرحبا بالعالم"),
    ] {
        for limit in [None, Some(110.0)] {
            let mut s = setup(font);
            let style = limit.map_or(s.style, |w| s.style.with_max_width(w));
            let l = s.system.layout_text(text, &style, &[]).unwrap();
            for &i in &boundaries(text) {
                for a in [Affinity::Upstream, Affinity::Downstream] {
                    let r = l.caret_rect(i, a).unwrap();
                    let middle = Point::new(r.origin.x, r.origin.y + r.size.height / 2.0);
                    let pos = l.hit_test(middle).unwrap();
                    let back = l.caret_rect(pos.index, pos.affinity).unwrap();
                    assert_eq!(back, r, "{text:?} {limit:?} index {i} {a:?}");
                }
            }
            let all = l.selection_rects(0..text.len()).unwrap();
            assert_eq!(all.len(), l.line_count(), "{text:?} {limit:?}: {all:?}");
            let right = limit.unwrap_or(width(&l));
            for r in &all {
                assert!(r.origin.x > -0.05, "{r:?}");
                assert!(r.origin.x + r.size.width < right + 0.05, "{r:?}");
            }
        }
    }
}

#[test]
fn explicit_direction_is_not_exposed_yet() {
    // Ghi nhận phạm vi: `TextStyle` không có trường hướng; hướng đoạn luôn là Auto. Nếu thêm API
    // hướng thì test này và README/ADR phải cập nhật cùng lúc.
    let style = TextStyle::new(16.0);
    let rendered = format!("{style:?}");
    assert!(!rendered.to_lowercase().contains("direction"), "{rendered}");
}
