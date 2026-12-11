//! F3: dấu phụ (tashkeel Arabic, niqqud Hebrew) và ký tự điều khiển BiDi (LRE/RLE/LRO/RLO/PDF,
//! LRI/RLI/FSI/PDI, LRM/RLM/ALM) với font test của repo (xem `tests/fonts/README.md`). Không GPU,
//! không ảnh. Ghi HÀNH VI THẬT của cosmic-text 0.19 (qua `unicode-bidi`/`harfrust`) bằng số đo đã
//! ghim: không panic, caret/`hit_test`/`selection_rects` hữu hạn và nằm trên ranh giới grapheme.
//! Không có kết luận "đúng chính tả/đúng typographic" ở đây, chỉ "đúng thứ tự hiển thị Unicode".

use macon_engine::geometry::Point;
use macon_engine::text::{Affinity, TextLayout, TextStyle, TextSystem};
use macon_engine::text_index::next_grapheme;

const HEBREW: &[u8] = include_bytes!("fonts/MaconTestHebrew.ttf");
const ARABIC: &[u8] = include_bytes!("fonts/MaconTestArabic.ttf");

const LRE: &str = "\u{202A}";
const RLE: &str = "\u{202B}";
const PDF: &str = "\u{202C}";
const LRO: &str = "\u{202D}";
const RLO: &str = "\u{202E}";
const LRI: &str = "\u{2066}";
const RLI: &str = "\u{2067}";
const FSI: &str = "\u{2068}";
const PDI: &str = "\u{2069}";
const LRM: &str = "\u{200E}";
const RLM: &str = "\u{200F}";
const ALM: &str = "\u{061C}";

fn layout(font: &[u8], text: &str) -> (TextSystem, TextLayout) {
    let mut system = TextSystem::with_font_data(font.to_vec()).expect("font");
    let layout = system
        .layout_text(text, &TextStyle::new(24.0), &[])
        .expect("layout");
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

/// x của caret `Downstream` tại offset `i`.
fn x(l: &TextLayout, i: usize) -> f32 {
    l.caret_rect(i, Affinity::Downstream).unwrap().origin.x
}

/// (tên, font, văn bản, số ký tự, số grapheme, số glyph, độ rộng dp ở 24 dp).
struct Case {
    name: &'static str,
    font: &'static [u8],
    text: String,
    chars: usize,
    graphemes: usize,
    glyphs: usize,
    width: f32,
}

fn cases() -> Vec<Case> {
    let c = |name, font, text: String, chars, graphemes, glyphs, width| Case {
        name,
        font,
        text,
        chars,
        graphemes,
        glyphs,
        width,
    };
    vec![
        c(
            "tashkeel",
            ARABIC,
            "مَرْحَبًا بِالْعَالَمِ".into(),
            22,
            13,
            24,
            115.632,
        ),
        c("niqqud", HEBREW, "שָׁלוֹם עוֹלָם".into(), 14, 9, 14, 110.328),
        c("plain", HEBREW, "abc".into(), 3, 3, 3, 39.744),
        c("LRE", HEBREW, format!("{LRE}abc{PDF}"), 5, 5, 5, 39.744),
        c("RLE", HEBREW, format!("{RLE}abc{PDF}"), 5, 5, 5, 39.744),
        c("LRO", HEBREW, format!("{LRO}שלום{PDF}"), 6, 6, 6, 54.144),
        c("RLO", HEBREW, format!("{RLO}abc{PDF}"), 5, 5, 5, 39.744),
        c("LRI", HEBREW, format!("x{LRI}שלום{PDI}y"), 8, 8, 8, 78.216),
        c("RLI", HEBREW, format!("x{RLI}abc{PDI}y"), 7, 7, 7, 64.512),
        c("FSI", HEBREW, format!("x{FSI}שלום{PDI}y"), 8, 8, 8, 78.216),
        c("LRM", HEBREW, format!("שלום{LRM}abc"), 8, 8, 8, 93.192),
        c("RLM", HEBREW, format!("abc{RLM}שלום"), 8, 8, 8, 93.192),
        c("ALM", ARABIC, format!("abc{ALM}مرحبا"), 9, 9, 10, 90.240),
        c(
            "unmatched PDF/PDI",
            HEBREW,
            format!("abc{PDF}{PDI}def"),
            8,
            8,
            8,
            75.768,
        ),
        c(
            "200 nested RLE",
            HEBREW,
            format!("{}abc", RLE.repeat(200)),
            203,
            203,
            203,
            39.744,
        ),
    ]
}

/// Mọi trường hợp: không panic, không `.notdef`, số liệu ghim, caret/`hit_test`/chọn hữu hạn và nằm
/// trên ranh giới grapheme (không NaN, không offset giữa cụm).
#[test]
fn marks_and_bidi_controls_lay_out_without_panic_and_with_finite_geometry() {
    for case in cases() {
        let Case {
            name,
            font,
            text,
            chars,
            graphemes,
            glyphs,
            width,
        } = case;
        let (_system, l) = layout(font, &text);
        let report = l.glyph_report();
        assert_eq!(text.chars().count(), chars, "{name}");
        assert_eq!(report.missing, 0, "{name}: .notdef");
        assert_eq!(report.glyphs, glyphs, "{name}: glyphs");
        assert!(
            (l.size().width - width).abs() < 0.01,
            "{name}: {}",
            l.size().width
        );
        assert!(
            l.size().width.is_finite() && l.size().height.is_finite(),
            "{name}"
        );

        let b = boundaries(&text);
        assert_eq!(b.len() - 1, graphemes, "{name}: graphemes");
        for &i in &b {
            for affinity in [Affinity::Upstream, Affinity::Downstream] {
                let r = l.caret_rect(i, affinity).unwrap();
                let finite = [r.origin.x, r.origin.y, r.size.width, r.size.height]
                    .iter()
                    .all(|v| v.is_finite());
                assert!(finite, "{name}: caret {i} {affinity:?} {r:?}");
            }
        }
        // Quét điểm khắp hộp (và ngoài hộp): offset luôn nằm trên ranh giới.
        let size = l.size();
        for step in 0..=24 {
            let f = step as f32 / 12.0 - 0.5; // -0.5 .. 1.5
            let p = l
                .hit_test(Point::new(f * size.width, f * size.height))
                .unwrap();
            assert!(b.contains(&p.index), "{name}: hit_test {f} -> {}", p.index);
        }
        // Chọn mọi cặp ranh giới: không lỗi, hữu hạn.
        for w in b.windows(2) {
            for rect in l.selection_rects(w[0]..w[1]).unwrap() {
                let finite = [
                    rect.origin.x,
                    rect.origin.y,
                    rect.size.width,
                    rect.size.height,
                ]
                .iter()
                .all(|v| v.is_finite());
                assert!(finite && rect.size.width >= 0.0, "{name}: {w:?} {rect:?}");
            }
        }
        for rect in l.selection_rects(0..text.len()).unwrap() {
            assert!(
                rect.size.width.is_finite() && rect.size.width >= 0.0,
                "{name}"
            );
        }
    }
}

/// Dấu phụ: nhiều ký tự một cụm; caret không rơi vào giữa cụm và hộp chọn phủ cả cụm.
#[test]
fn diacritics_stay_inside_their_cluster() {
    for (font, text, chars, graphemes) in [(ARABIC, "مَرْحَبًا", 9, 5), (HEBREW, "שָׁלוֹם", 7, 4)]
    {
        let (_s, l) = layout(font, text);
        assert_eq!(text.chars().count(), chars);
        let b = boundaries(text);
        assert_eq!(b.len() - 1, graphemes, "{text}");
        // Offset giữa cụm (sau phụ âm, trước dấu) bị từ chối, không đoán.
        let inside = text
            .char_indices()
            .map(|(i, _)| i)
            .find(|i| !b.contains(i))
            .expect("có offset giữa cụm");
        assert!(
            l.caret_rect(inside, Affinity::Downstream).is_err(),
            "{text}"
        );
        // Mỗi cụm có đúng một hộp chọn, rộng > 0 (kể cả cụm có dấu không rộng).
        for w in b.windows(2) {
            let rects = l.selection_rects(w[0]..w[1]).unwrap();
            assert_eq!(rects.len(), 1, "{text} {w:?}");
            assert!(rects[0].size.width > 0.0, "{text} {w:?}");
        }
    }
}

/// Ghi hành vi thật về thứ tự hiển thị của từng ký tự điều khiển (đúng theo Unicode Bidi Algorithm).
#[test]
fn bidi_controls_change_visual_order_as_unicode_says() {
    let a = |s: &str, ch: char| s.find(ch).unwrap();

    // Cơ sở: Latin trong đoạn có chữ Hebrew đầu là LTR: a < b < c theo x.
    let (_s, l) = layout(HEBREW, "abc");
    let t = "abc";
    assert!(x(&l, a(t, 'a')) < x(&l, a(t, 'b')) && x(&l, a(t, 'b')) < x(&l, a(t, 'c')));

    // RLO ép đảo: abc hiển thị c b a (x giảm theo thứ tự logic).
    let t = format!("{RLO}abc{PDF}");
    let (_s, l) = layout(HEBREW, &t);
    assert!(
        x(&l, a(&t, 'a')) > x(&l, a(&t, 'b')) && x(&l, a(&t, 'b')) > x(&l, a(&t, 'c')),
        "RLO"
    );

    // RLE chỉ nhúng: chữ Latin vẫn LTR bên trong (không bị đảo).
    let t = format!("{RLE}abc{PDF}");
    let (_s, l) = layout(HEBREW, &t);
    assert!(
        x(&l, a(&t, 'a')) < x(&l, a(&t, 'b')) && x(&l, a(&t, 'b')) < x(&l, a(&t, 'c')),
        "RLE"
    );

    // LRO ép LTR cho chữ Hebrew: ש ל ו ם tăng dần theo x (không bị đảo RTL).
    let t = format!("{LRO}שלום{PDF}");
    let (_s, l) = layout(HEBREW, &t);
    let xs: Vec<f32> = "שלום".chars().map(|ch| x(&l, a(&t, ch))).collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "LRO: {xs:?}");

    // Không có LRO: cùng chữ Hebrew hiển thị RTL (x giảm).
    let (_s, l) = layout(HEBREW, "שלום");
    let xs: Vec<f32> = "שלום".chars().map(|ch| x(&l, a("שלום", ch))).collect();
    assert!(xs.windows(2).all(|w| w[0] > w[1]), "RTL thuần: {xs:?}");

    // Cô lập RLI: "abc" trong RLI vẫn LTR bên trong, và cả khối nằm giữa x và y.
    let t = format!("x{RLI}abc{PDI}y");
    let (_s, l) = layout(HEBREW, &t);
    assert!(x(&l, a(&t, 'a')) < x(&l, a(&t, 'c')), "RLI");
    assert!(x(&l, a(&t, 'x')) < x(&l, a(&t, 'a')) && x(&l, a(&t, 'c')) < x(&l, a(&t, 'y')));

    // LRM/RLM: ký tự không rộng, độ rộng bằng bản không có dấu.
    let (_s, with) = layout(HEBREW, &format!("שלום{LRM}abc"));
    let (_s, without) = layout(HEBREW, "שלוםabc");
    assert!((with.size().width - without.size().width).abs() < 0.01);
    let (_s, with) = layout(HEBREW, &format!("abc{RLM}שלום"));
    let (_s, without) = layout(HEBREW, "abcשלום");
    assert!((with.size().width - without.size().width).abs() < 0.01);
}

/// Ký tự điều khiển BiDi không rộng và không vẽ hình: độ rộng bằng văn bản không có chúng.
#[test]
fn bidi_controls_are_zero_width() {
    for (font, with, without) in [
        (HEBREW, format!("{LRE}abc{PDF}"), "abc".to_string()),
        (HEBREW, format!("{RLE}abc{PDF}"), "abc".to_string()),
        (HEBREW, format!("{RLO}abc{PDF}"), "abc".to_string()),
        (HEBREW, format!("x{FSI}abc{PDI}y"), "xabcy".to_string()),
        (HEBREW, format!("abc{PDF}{PDI}def"), "abcdef".to_string()),
        (ARABIC, format!("abc{ALM}"), "abc".to_string()),
    ] {
        let (_a, l1) = layout(font, &with);
        let (_b, l2) = layout(font, &without);
        assert!((l1.size().width - l2.size().width).abs() < 0.01, "{with:?}");
    }
}
