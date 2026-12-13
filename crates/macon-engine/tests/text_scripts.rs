//! E6b.2: Devanagari và Thai (cụm ký tự, shaping, caret, chọn) với font test của repo (xem
//! `tests/fonts/README.md`). Font nhúng, xác định, không GPU, không ảnh golden: kiểm bằng số đo và
//! số glyph đã ghim ("đối chiếu"), KHÔNG chứng minh hình vẽ đúng (xem giới hạn trong PR).

use macon_engine::geometry::{Point, Rect};
use macon_engine::text::{Affinity, TextLayout, TextStyle, TextSystem};
use macon_engine::text_index::next_grapheme;

const DEVANAGARI: &[u8] = include_bytes!("fonts/MaconTestDevanagari.ttf");
const THAI: &[u8] = include_bytes!("fonts/MaconTestThai.ttf");

fn style() -> TextStyle {
    TextStyle::new(24.0)
}

fn layout_with(font: &[u8], text: &str, style: &TextStyle) -> (TextSystem, TextLayout) {
    let mut system = TextSystem::with_font_data(font.to_vec()).expect("font");
    let layout = system.layout_text(text, style, &[]).expect("layout");
    (system, layout)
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

fn x(l: &TextLayout, i: usize) -> f32 {
    l.caret_rect(i, Affinity::Downstream).unwrap().origin.x
}

/// (font, văn bản, số ký tự, số grapheme, số glyph, độ rộng dp ở 24 dp). Số glyph < số ký tự ở
/// Devanagari vì shaping gộp phụ âm + virama + phụ âm thành liên kết (conjunct); Thai giữ một glyph
/// cho mỗi ký tự (dấu thanh/nguyên âm trên dưới là glyph không rộng).
struct Case {
    font: &'static [u8],
    text: &'static str,
    chars: usize,
    graphemes: usize,
    glyphs: usize,
    width: f32,
}

const CASES: &[Case] = &[
    Case {
        font: DEVANAGARI,
        text: "हिन्दी",
        chars: 6,
        graphemes: 2,
        glyphs: 5,
        width: 45.336,
    },
    Case {
        font: DEVANAGARI,
        text: "क्षत्रिय कि",
        chars: 11,
        graphemes: 5,
        glyphs: 7,
        width: 81.480,
    },
    Case {
        font: DEVANAGARI,
        text: "नमस्ते",
        chars: 6,
        graphemes: 3,
        glyphs: 5,
        width: 50.688,
    },
    Case {
        font: THAI,
        text: "สวัสดีชาวโลก",
        chars: 12,
        graphemes: 10,
        glyphs: 12,
        width: 124.056,
    },
    Case {
        font: THAI,
        text: "ที่นี่ ก้า",
        chars: 10,
        graphemes: 5,
        glyphs: 10,
        width: 59.712,
    },
];

#[test]
fn clusters_are_single_graphemes_and_shaping_has_no_notdef() {
    for &Case {
        font,
        text,
        chars,
        graphemes,
        glyphs,
        width,
    } in CASES
    {
        assert_eq!(text.chars().count(), chars, "{text}");
        assert_eq!(
            boundaries(text).len() - 1,
            graphemes,
            "{text}: grapheme count"
        );
        let (_, l) = layout_with(font, text, &style());
        let r = l.glyph_report();
        assert_eq!(r.missing, 0, "{text}: .notdef glyphs");
        assert_eq!(r.glyphs, glyphs, "{text}: glyph count (pin)");
        assert!(
            (l.size().width - width).abs() < 0.01,
            "{text}: width {}",
            l.size().width
        );
    }
}

#[test]
fn measure_equals_layout_size_for_these_scripts() {
    for &Case { font, text, .. } in CASES {
        let (mut system, l) = layout_with(font, text, &style());
        assert_eq!(system.measure(text, &style()), l.size(), "{text}");
    }
}

#[test]
fn caret_stops_advance_through_clusters_and_cover_the_text() {
    for &Case { font, text, .. } in CASES {
        let (_, l) = layout_with(font, text, &style());
        let xs: Vec<f32> = boundaries(text).iter().map(|&i| x(&l, i)).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "{text}: {xs:?}");
        assert!(xs[0].abs() < 0.01, "{text}: starts at 0");
        assert!(
            (xs.last().unwrap() - l.size().width).abs() < 0.05,
            "{text}: ends at width"
        );
    }
}

#[test]
fn indices_inside_a_cluster_are_rejected_not_clamped() {
    // "कि" = KA (3 byte) + vowel sign I (3 byte): chỉ số 3 nằm GIỮA cụm.
    let text = "कि";
    let (_, l) = layout_with(DEVANAGARI, text, &style());
    assert_eq!(boundaries(text), vec![0, 6]);
    assert!(l.caret_rect(3, Affinity::Downstream).is_err());
    assert!(l.selection_rects(0..3).is_err());
    // Thai: "วั" = WO WAEN + MAI HAN-AKAT.
    let text = "วั";
    let (_, l) = layout_with(THAI, text, &style());
    assert_eq!(boundaries(text), vec![0, 6]);
    assert!(l.caret_rect(3, Affinity::Downstream).is_err());
}

#[test]
fn selections_tile_the_text_and_hit_test_round_trips() {
    for &Case { font, text, .. } in CASES {
        let (_, l) = layout_with(font, text, &style());
        let b = boundaries(text);
        let mut rects: Vec<Rect> = Vec::new();
        for pair in b.windows(2) {
            let r = l.selection_rects(pair[0]..pair[1]).unwrap();
            assert_eq!(r.len(), 1, "{text} {pair:?}");
            rects.extend(r);
        }
        let total: f32 = rects.iter().map(|r| r.size.width).sum();
        assert!((total - l.size().width).abs() < 0.1, "{text}: {total}");
        for &i in &b {
            let r = l.caret_rect(i, Affinity::Downstream).unwrap();
            let pos = l
                .hit_test(Point::new(r.origin.x, r.origin.y + r.size.height / 2.0))
                .unwrap();
            assert_eq!(
                l.caret_rect(pos.index, pos.affinity).unwrap(),
                r,
                "{text} {i}"
            );
        }
        // Chọn cả chuỗi = một khối liền.
        assert_eq!(l.selection_rects(0..text.len()).unwrap().len(), 1, "{text}");
    }
}

#[test]
fn wrapped_thai_without_spaces_still_gives_consistent_geometry() {
    // Thai không có dấu cách: xuống dòng do cosmic-text quyết định (không có từ điển ngắt từ trong
    // test này); chỉ kiểm hình học nhất quán, không tuyên bố ngắt từ đúng.
    let text = "สวัสดีชาวโลกสวัสดีชาวโลกสวัสดีชาวโลก";
    let wrapped = TextStyle::new(24.0).with_max_width(120.0);
    let (mut system, l) = layout_with(THAI, text, &wrapped);
    assert_eq!(l.line_count(), 4, "pin");
    assert_eq!(system.measure(text, &wrapped), l.size());
    assert!(l.size().width <= 120.0 + 0.01);
    for &i in &boundaries(text) {
        for a in [Affinity::Upstream, Affinity::Downstream] {
            let r = l.caret_rect(i, a).unwrap();
            let pos = l
                .hit_test(Point::new(r.origin.x, r.origin.y + r.size.height / 2.0))
                .unwrap();
            assert_eq!(
                l.caret_rect(pos.index, pos.affinity).unwrap(),
                r,
                "{i} {a:?}"
            );
        }
    }
    assert_eq!(l.glyph_report().missing, 0);
}

#[test]
fn devanagari_vowel_sign_i_cluster_is_one_contiguous_block() {
    // Matra "ि" (U+093F) đứng SAU phụ âm trong chuỗi nhưng được vẽ TRƯỚC nó. Test này KHÔNG kiểm
    // thứ tự vẽ (cần ảnh đối chiếu); chỉ kiểm cụm "कि" là một grapheme, không glyph thiếu và một hộp
    // chọn liền khối có độ rộng.
    let (_, l) = layout_with(DEVANAGARI, "कि", &style());
    assert_eq!(l.glyph_report().missing, 0);
    let rects = l.selection_rects(0..6).unwrap();
    assert_eq!(rects.len(), 1);
    assert!(rects[0].size.width > 5.0);
}
