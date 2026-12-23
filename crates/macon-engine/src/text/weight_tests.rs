//! Đậm/nghiêng (#294): chọn face theo `TextStyle` và span, face thiếu, font dự phòng, bộ nhớ đệm.
//!
//! Các face của một họ là bản sao của font test với vài trường bảng được sửa (độ đậm, cờ nghiêng, số đơn
//! vị mỗi em), nên phân biệt được bằng face id và bằng bề rộng mà không cần thêm tệp font.

use cosmic_text::CacheKeyFlags;

use super::*;
use crate::geometry::Color;

const REGULAR: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
const PRIMARY: &[u8] = include_bytes!("../../tests/fonts/MaconTestPrimary.ttf");
const ONE: &[u8] = include_bytes!("../../tests/fonts/MaconTestFallbackOne.ttf");
const TWO: &[u8] = include_bytes!("../../tests/fonts/MaconTestFallbackTwo.ttf");

/// Trục `wght` 100..700; bề rộng của `a` là 400, 500, 800 phần nghìn em ở 100, 400, 700.
const VARIABLE: &[u8] = include_bytes!("../../tests/fonts/MaconTestVariable.ttf");

const STYLE: TextStyle = TextStyle::new(20.0);
const BOLD: TextStyle = STYLE.with_weight(FontWeight::BOLD);
const ITALIC: TextStyle = STYLE.with_style(FontStyle::Italic);

/// Vị trí đầu bảng `tag` trong tệp font.
fn table(data: &[u8], tag: &[u8; 4]) -> usize {
    let tables = u16::from_be_bytes([data[4], data[5]]) as usize;
    let record = (0..tables)
        .map(|i| 12 + i * 16)
        .find(|&at| &data[at..at + 4] == tag)
        .expect("bảng có trong font");
    u32::from_be_bytes(data[record + 8..record + 12].try_into().unwrap()) as usize
}

/// Bản sao cùng họ của `font` với độ đậm `weight` và cờ nghiêng `italic`. Face khác Regular có ít đơn
/// vị mỗi em hơn, nên glyph to và rộng hơn đúng `UPEM_RATIO` lần.
fn face(font: &[u8], weight: u16, italic: bool) -> Vec<u8> {
    let mut data = font.to_vec();
    let os2 = table(&data, b"OS/2");
    data[os2 + 4..os2 + 6].copy_from_slice(&weight.to_be_bytes());
    // `fsSelection`: bit 0 là nghiêng.
    data[os2 + 63] = (data[os2 + 63] & !1) | u8::from(italic);
    if weight != 400 || italic {
        let head = table(&data, b"head");
        let upem = u16::from_be_bytes([data[head + 18], data[head + 19]]);
        data[head + 18..head + 20].copy_from_slice(&(upem / 2).to_be_bytes());
    }
    data
}

const UPEM_RATIO: f32 = 2.0;

/// Hệ thống có một họ gồm các face `(độ đậm, nghiêng)`, face đầu là font mặc định.
fn family(faces: &[(u16, bool)]) -> (TextSystem, Vec<FontId>) {
    let mut system = TextSystem::deterministic();
    let ids = faces
        .iter()
        .map(|&(weight, italic)| system.load_font(face(REGULAR, weight, italic)).unwrap())
        .collect();
    (system, ids)
}

/// Font (theo `FontId`) và cờ nghiêng giả của từng glyph, theo thứ tự trong chuỗi.
fn used(
    system: &mut TextSystem,
    text: &str,
    style: &TextStyle,
    spans: &[Span],
) -> Vec<(FontId, bool)> {
    let shaped = system
        .shape_spans(text, style, spans, 1.0)
        .expect("dàn được");
    let glyphs: Vec<_> = shaped
        .buffer
        .layout_runs()
        .flat_map(|run| run.glyphs.to_vec())
        .collect();
    glyphs
        .iter()
        .map(|g| {
            let i = system.loaded.iter().position(|f| f.id == g.font_id);
            let fake = g.cache_key_flags.contains(CacheKeyFlags::FAKE_ITALIC);
            (system.mint(i.expect("font đã nạp")), fake)
        })
        .collect()
}

/// Nạp `data` thành một face nữa của họ có `sibling`.
fn load_into_family(system: &mut TextSystem, data: Vec<u8>, sibling: FontId) -> FontId {
    let sibling = system.font(sibling).unwrap().id;
    let families = system.fonts.db().face(sibling).unwrap().families.clone();
    let id = system.load_font(data).unwrap();
    let old = system.font(id).unwrap().id;
    let mut info = system.fonts.db().face(old).unwrap().clone();
    info.families = families;
    system.fonts.db_mut().remove_face(old);
    // Face đăng ký lại có id mới.
    let new = system.fonts.db_mut().push_face_info(info);
    let loaded = system.loaded.iter_mut().find(|f| f.id == old).unwrap();
    loaded.id = new;
    id
}

fn strict(system: &mut TextSystem) {
    let config = system.font_config().clone().with_mode(FontMode::Strict);
    system.set_font_config(config).unwrap();
}

#[test]
fn weight_and_style_default_to_normal_and_builders_set_them() {
    assert_eq!(STYLE.weight, FontWeight::NORMAL);
    assert_eq!(STYLE.style, FontStyle::Normal);
    assert_eq!(BOLD.weight, FontWeight::BOLD);
    assert_eq!(ITALIC.style, FontStyle::Italic);
    let span = Span::new(0..1);
    assert_eq!((span.weight, span.style), (None, None));
    let span = span
        .with_weight(FontWeight::LIGHT)
        .with_style(FontStyle::Oblique);
    assert_eq!(span.weight, Some(FontWeight::LIGHT));
    assert_eq!(span.style, Some(FontStyle::Oblique));
}

#[test]
fn style_picks_the_matching_face_of_the_family() {
    let (mut system, ids) = family(&[(400, false), (700, false), (400, true), (700, true)]);
    let both = BOLD.with_style(FontStyle::Italic);
    let oblique = STYLE.with_style(FontStyle::Oblique);
    for (style, id) in [
        (STYLE, ids[0]),
        (BOLD, ids[1]),
        (ITALIC, ids[2]),
        (oblique, ids[2]),
        (both, ids[3]),
    ] {
        assert_eq!(
            used(&mut system, "ab", &style, &[]),
            [(id, false); 2],
            "{style:?}"
        );
    }
}

#[test]
fn bold_text_is_measured_with_the_bold_face() {
    let (mut system, _) = family(&[(400, false), (700, false)]);
    let regular = system.measure("Đậm", &STYLE).width;
    let bold = system.measure("Đậm", &BOLD).width;
    assert!(regular > 0.0);
    assert!(
        (bold - regular * UPEM_RATIO).abs() < 0.1,
        "{bold} so với {regular}"
    );
}

#[test]
fn bold_text_is_rasterized_with_the_bold_face() {
    let (mut system, _) = family(&[(400, false), (700, false)]);
    let mut height = |style: &TextStyle| {
        let placed = system.layout("H", style, 1.0);
        match system.rasterize(placed[0].key) {
            Raster::Mask(bitmap) => bitmap.height as f32,
            _ => panic!("H phải có ảnh mặt nạ"),
        }
    };
    let ratio = height(&BOLD) / height(&STYLE);
    assert!((ratio - UPEM_RATIO).abs() < 0.2, "{ratio}");
}

#[test]
fn span_weight_and_style_apply_to_their_range_only() {
    let (mut system, ids) = family(&[(400, false), (700, false), (400, true)]);
    let spans = [
        Span::new(1..2).with_weight(FontWeight::BOLD),
        Span::new(3..4).with_style(FontStyle::Italic),
    ];
    let expected = [ids[0], ids[1], ids[0], ids[2], ids[0]].map(|id| (id, false));
    assert_eq!(used(&mut system, "abcde", &STYLE, &spans), expected);
}

#[test]
fn a_normal_span_undoes_the_weight_of_the_style() {
    let (mut system, ids) = family(&[(400, false), (700, false)]);
    let spans = [Span::new(1..2).with_weight(FontWeight::NORMAL)];
    let expected = [ids[1], ids[0], ids[1]].map(|id| (id, false));
    assert_eq!(used(&mut system, "abc", &BOLD, &spans), expected);
}

/// Span chỉ đổi độ đậm không phải span có cỡ: dòng trống vẫn cao theo cỡ như trước.
#[test]
fn a_weight_only_span_does_not_change_the_height_of_an_empty_line() {
    let (mut system, _) = family(&[(400, false), (700, false)]);
    let sized = [Span::new(0..2).with_size(40.0)];
    let with_weight = [
        Span::new(0..2).with_size(40.0),
        Span::new(2..3).with_weight(FontWeight::BOLD),
    ];
    let mut height = |spans: &[Span]| system.layout_text("ab\n", &STYLE, spans).unwrap().size();
    assert_eq!(height(&with_weight).height, height(&sized).height);
}

/// Họ không có face đậm: chữ đậm vẽ bằng face gần nhất của CÙNG họ, không nhảy sang họ khác có face
/// đậm, không đếm là dự phòng, và `Strict` chấp nhận.
#[test]
fn missing_bold_face_uses_the_nearest_face_of_the_same_family() {
    let mut system = TextSystem::deterministic();
    let primary = system.load_font(PRIMARY.to_vec()).unwrap();
    let other = system.load_font(face(REGULAR, 700, false)).unwrap();
    system
        .set_font_config(FontConfig::default().with_fallback(vec![other]))
        .unwrap();
    assert_eq!(used(&mut system, "abc", &BOLD, &[]), [(primary, false); 3]);
    assert_eq!(system.measure("abc", &BOLD), system.measure("abc", &STYLE));
    strict(&mut system);
    let report = system.validate("abc", &BOLD).unwrap();
    assert_eq!((report.missing, report.fallback), (0, 0));
}

#[test]
fn nearest_weight_follows_the_css_direction() {
    let (mut system, ids) = family(&[(400, false), (300, false), (600, false), (900, false)]);
    for (weight, id) in [
        (100, ids[1]),
        (300, ids[1]),
        (500, ids[0]),
        (700, ids[3]),
        (1000, ids[3]),
    ] {
        let style = STYLE.with_weight(FontWeight::new(weight));
        assert_eq!(
            used(&mut system, "a", &style, &[]),
            [(id, false)],
            "{weight}"
        );
    }
}

#[test]
fn missing_italic_face_slants_the_upright_face_without_moving_the_text() {
    let (mut system, ids) = family(&[(400, false)]);
    assert_eq!(used(&mut system, "ab", &ITALIC, &[]), [(ids[0], true); 2]);
    assert_eq!(system.measure("ab", &ITALIC), system.measure("ab", &STYLE));
    let mut bitmap = |style: &TextStyle| {
        let placed = system.layout("l", style, 2.0);
        match system.rasterize(placed[0].key) {
            Raster::Mask(bitmap) => bitmap.width,
            _ => panic!("l phải có ảnh mặt nạ"),
        }
    };
    assert!(bitmap(&ITALIC) > bitmap(&STYLE), "nét đứng phải xiên");
}

/// Họ chỉ có face đậm-nghiêng ngoài Regular: xin nghiêng thì lấy face nghiêng thật, không nghiêng giả.
#[test]
fn italic_prefers_a_real_italic_face_of_another_weight() {
    let (mut system, ids) = family(&[(400, false), (700, true)]);
    assert_eq!(used(&mut system, "a", &ITALIC, &[]), [(ids[1], false)]);
}

/// Ký tự thiếu trong font yêu cầu: chữ đậm và nghiêng đi theo cùng danh sách dự phòng của ứng dụng như
/// chữ thường, dù font dự phòng không có face đậm và một font khác ngoài danh sách thì có.
#[test]
fn fallback_order_is_the_same_for_every_weight_and_style() {
    let mut system = TextSystem::deterministic();
    let primary = system.load_font(PRIMARY.to_vec()).unwrap();
    system.load_font(face(PRIMARY, 700, false)).unwrap();
    let _bold_elsewhere = system.load_font(face(REGULAR, 700, false)).unwrap();
    let one = system.load_font(ONE.to_vec()).unwrap();
    let two = system.load_font(TWO.to_vec()).unwrap();
    for order in [[one, two], [two, one]] {
        system
            .set_font_config(FontConfig::default().with_fallback(order.to_vec()))
            .unwrap();
        for style in [STYLE, BOLD, BOLD.with_style(FontStyle::Italic)] {
            let fonts = used(&mut system, "axb", &style, &[]);
            assert_eq!(fonts[1].0, order[0], "{style:?}");
            assert_eq!(fonts[0].0 == primary, style == STYLE, "{style:?}");
            let report = system.validate("axb", &style).unwrap();
            assert_eq!((report.missing, report.fallback), (0, 1), "{style:?}");
        }
    }
}

/// Họ dự phòng có face đậm thì chữ đậm dùng face đậm của họ đó.
#[test]
fn bold_fallback_uses_the_bold_face_of_the_fallback_family() {
    let mut system = TextSystem::deterministic();
    let primary = system.load_font(PRIMARY.to_vec()).unwrap();
    let one = system.load_font(ONE.to_vec()).unwrap();
    let one_bold = system.load_font(face(ONE, 700, false)).unwrap();
    system
        .set_font_config(FontConfig::default().with_fallback(vec![one]))
        .unwrap();
    let mut fonts = |style: &TextStyle| used(&mut system, "ax", style, &[]);
    assert_eq!(fonts(&STYLE), [(primary, false), (one, false)]);
    assert_eq!(fonts(&BOLD), [(primary, false), (one_bold, false)]);
}

/// Mặc định không đổi: `Font(id)` của một tệp đậm vẫn là chính tệp đó, và span `NORMAL` cũng vậy.
#[test]
fn default_weight_keeps_the_face_chosen_by_font_id() {
    let (mut system, ids) = family(&[(400, false), (700, false), (700, true)]);
    let by_id = |id| STYLE.with_family(FontFamily::Font(id));
    for id in &ids {
        assert_eq!(used(&mut system, "a", &by_id(*id), &[]), [(*id, false)]);
    }
    let spans = [Span::new(0..1).with_weight(FontWeight::NORMAL)];
    assert_eq!(
        used(&mut system, "a", &by_id(ids[1]), &spans),
        [(ids[1], false)]
    );
    // Chỉ nghiêng: giữ độ đậm của face đã chọn.
    let italic = by_id(ids[1]).with_style(FontStyle::Italic);
    assert_eq!(used(&mut system, "a", &italic, &[]), [(ids[2], false)]);
}

/// Glyph của face đậm không bị đếm là dự phòng, cả ở kiểu lẫn ở span.
#[test]
fn strict_mode_accepts_bold_and_italic_faces_of_the_family() {
    let (mut system, _) = family(&[(400, false), (700, false), (400, true)]);
    strict(&mut system);
    let spans = [
        Span::new(0..1).with_weight(FontWeight::BOLD),
        Span::new(1..2).with_style(FontStyle::Italic),
    ];
    for (style, spans) in [(BOLD, &[][..]), (ITALIC, &[]), (STYLE, &spans)] {
        let report = system
            .layout_text("abc", &style, spans)
            .unwrap()
            .glyph_report();
        assert_eq!((report.missing, report.fallback), (0, 0), "{style:?}");
    }
}

/// Bộ nhớ đệm không trả bố cục của kiểu này cho kiểu khác.
#[test]
fn every_weight_and_style_is_its_own_cache_entry() {
    let (mut system, _) = family(&[(400, false), (700, false), (400, true)]);
    let span = || Span::new(0..1);
    let cases = [
        (STYLE, vec![]),
        (BOLD, vec![]),
        (STYLE.with_weight(FontWeight::MEDIUM), vec![]),
        (ITALIC, vec![]),
        (STYLE.with_style(FontStyle::Oblique), vec![]),
        (STYLE, vec![span()]),
        (STYLE, vec![span().with_weight(FontWeight::BOLD)]),
        (STYLE, vec![span().with_weight(FontWeight::NORMAL)]),
        (STYLE, vec![span().with_style(FontStyle::Italic)]),
        (STYLE, vec![span().with_style(FontStyle::Normal)]),
    ];
    let mut run = || {
        let before = system.stats().shapes;
        for (style, spans) in &cases {
            system.build_layout("abc", style, spans, 1.0).unwrap();
        }
        system.stats().shapes - before
    };
    assert_eq!(run(), cases.len() as u64);
    assert_eq!(run(), 0);
}

/// Span chỉ đổi màu cạnh span đậm: màu theo đúng glyph, face theo đúng khoảng.
#[test]
fn colour_and_weight_spans_work_together() {
    let red = Color::rgb(1.0, 0.0, 0.0);
    let (mut system, ids) = family(&[(400, false), (700, false)]);
    let spans = [
        Span::new(0..1).with_color(red),
        Span::new(1..2)
            .with_color(red)
            .with_weight(FontWeight::BOLD),
    ];
    let expected = [ids[0], ids[1], ids[0]].map(|id| (id, false));
    assert_eq!(used(&mut system, "abc", &STYLE, &spans), expected);
    let colours: Vec<_> = system
        .layout_spans("abc", &STYLE, &spans, 1.0)
        .iter()
        .map(|g| g.color)
        .collect();
    assert_eq!(colours, [Some(red), Some(red), None]);
}

/// Font biến thiên: dùng đúng độ đậm đã xin, kẹp vào trục; cả đo lẫn vẽ.
#[test]
fn variable_font_uses_the_requested_weight_clamped_to_its_axis() {
    let mut system = TextSystem::with_font_data(VARIABLE.to_vec()).unwrap();
    for (weight, advance) in [
        (100, 8.0),
        (400, 10.0),
        (550, 13.0),
        (700, 16.0),
        (900, 16.0),
    ] {
        let style = STYLE.with_weight(FontWeight::new(weight));
        let width = system.measure("a", &style).width;
        assert!((width - advance).abs() < 0.05, "{weight}: {width}");
        let placed = system.layout("a", &style, 1.0);
        let Raster::Mask(bitmap) = system.rasterize(placed[0].key) else {
            panic!("a phải có ảnh mặt nạ");
        };
        // Lề hai bên của hình là 50/1000 em.
        let ink = bitmap.width as f32;
        assert!((ink - (advance - 2.0)).abs() <= 1.0, "{weight}: {ink}");
    }
}

/// Ký tự dự phòng trong khoảng đậm có cỡ riêng giữ cỡ của khoảng đó, ở cả dòng sau.
#[test]
fn bold_fallback_keeps_the_size_and_line_of_its_span() {
    let mut system = TextSystem::deterministic();
    system.load_font(PRIMARY.to_vec()).unwrap();
    system.load_font(ONE.to_vec()).unwrap();
    let text = "ab\nax";
    let bold = |size: f32| {
        [Span::new(3..5)
            .with_weight(FontWeight::BOLD)
            .with_size(size)]
    };
    let sized = [Span::new(3..5).with_size(40.0)];
    let plain = system.layout_text(text, &STYLE, &sized).unwrap();
    let styled = system.layout_text(text, &STYLE, &bold(40.0)).unwrap();
    assert_eq!(styled.size(), plain.size());
    assert_eq!(styled.glyph_report(), plain.glyph_report());
    assert_eq!(styled.glyph_report().fallback, 1);
}

/// Face đậm của họ thiếu một ký tự mà face thường của CHÍNH họ đó có: dùng face thường, không nhảy sang
/// một họ khác có face đậm.
#[test]
fn a_glyph_missing_from_the_bold_face_comes_from_the_regular_face_of_the_family() {
    let mut system = TextSystem::deterministic();
    let regular = system.load_font(REGULAR.to_vec()).unwrap();
    let regular_face = system.font(regular).unwrap().id;
    let families = system
        .fonts
        .db()
        .face(regular_face)
        .unwrap()
        .families
        .clone();
    // Face đậm cùng họ nhưng chỉ có a-m, và một họ khác có face đậm đủ chữ.
    let small = system.load_font(face(PRIMARY, 700, false)).unwrap();
    let small_face = system.font(small).unwrap().id;
    let mut info = system.fonts.db().face(small_face).unwrap().clone();
    info.families = families;
    system.fonts.db_mut().remove_face(small_face);
    system.fonts.db_mut().push_face_info(info);
    system.load_font(face(ONE, 700, false)).unwrap();

    let shaped = system.shape_spans("ax", &BOLD, &[], 1.0).unwrap();
    let run = shaped.buffer.layout_runs().next().unwrap();
    assert_eq!(
        system
            .fonts
            .db()
            .face(run.glyphs[0].font_id)
            .unwrap()
            .weight
            .0,
        700
    );
    assert_eq!(run.glyphs[1].font_id, regular_face);
}

/// Face đậm của họ DỰ PHÒNG thiếu một ký tự mà face thường của họ đó có: ký tự ấy dùng face thường của
/// họ dự phòng, không nhảy sang một họ khác có face đậm; ký tự face đậm có thì vẫn đậm.
#[test]
fn a_glyph_missing_from_the_bold_fallback_face_comes_from_its_regular_face() {
    let mut system = TextSystem::deterministic();
    let primary = system.load_font(PRIMARY.to_vec()).unwrap();
    let one = system.load_font(ONE.to_vec()).unwrap();
    // Face thường có n-z, face đậm chỉ có x-z.
    let one_bold = load_into_family(&mut system, face(TWO, 700, false), one);
    let _bold_elsewhere = system.load_font(face(REGULAR, 700, false)).unwrap();
    system
        .set_font_config(FontConfig::default().with_fallback(vec![one]))
        .unwrap();
    for (text, expected) in [
        ("anx", [primary, one, one_bold]),
        ("axn", [primary, one_bold, one]),
    ] {
        let expected = expected.map(|id| (id, false));
        assert_eq!(used(&mut system, text, &BOLD, &[]), expected, "{text}");
    }
}
