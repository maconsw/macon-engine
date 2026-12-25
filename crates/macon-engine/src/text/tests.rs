use super::layout::checked_spans;
use super::*;
use crate::geometry::Color;

/// Không có font hệ thống (vd. runner Linux trống) thì bỏ qua test, có ghi rõ.
fn system() -> Option<TextSystem> {
    match TextSystem::new() {
        Ok(system) => Some(system),
        Err(e) => {
            // CI đặt MACON_REQUIRE_GPU để thiếu font là lỗi, không phải bỏ qua im lặng.
            assert!(
                std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                "MACON_REQUIRE_GPU set but no system fonts: {e}"
            );
            eprintln!("SKIPPED: {e}");
            None
        }
    }
}

const STYLE: TextStyle = TextStyle::new(16.0);

fn notdef_count(system: &mut TextSystem, text: &str) -> usize {
    system
        .layout(text, &STYLE, 1.0)
        .iter()
        .filter(|g| g.key.glyph_id == 0)
        .count()
}

#[test]
fn vietnamese_letters_have_no_notdef() {
    let Some(mut system) = system() else { return };
    for text in ["Ặ", "ữ", "Đ", "đ", VIETNAMESE_LETTERS] {
        assert_eq!(notdef_count(&mut system, text), 0, "{text}");
    }
}

#[test]
fn nfc_and_nfd_measure_the_same() {
    let Some(mut system) = system() else { return };
    // (NFC, NFD) cho Ặ, ữ và một cụm từ.
    let pairs = [
        ("\u{1EB6}", "A\u{0323}\u{0306}"),
        ("\u{1EEF}", "u\u{031B}\u{0303}"),
        (
            "Ti\u{1EBF}ng Vi\u{1EC7}t",
            "Tie\u{0302}\u{0301}ng Vie\u{0302}\u{0323}t",
        ),
    ];
    for (nfc, nfd) in pairs {
        let a = system.measure(nfc, &STYLE).width;
        let b = system.measure(nfd, &STYLE).width;
        assert!((a - b).abs() < 0.5, "{nfc}: {a} vs {b}");
    }
}

#[test]
fn wrapping_stays_within_max_width() {
    let Some(mut system) = system() else { return };
    let text = "Nguyễn Thị Ánh Tuyết đang học tiếng Việt ở thành phố Hồ Chí Minh";
    let single = system.measure(text, &STYLE);
    let wrapped = system.measure(text, &STYLE.with_max_width(150.0));
    assert!(wrapped.width <= 150.0, "{}", wrapped.width);
    assert!(wrapped.height > single.height);
}

#[test]
fn measure_is_independent_of_scale_in_dp() {
    let Some(mut system) = system() else { return };
    let one = system.measure("Đặng", &STYLE);
    let two: f32 = system.layout("Đặng", &STYLE, 2.0).len() as f32;
    assert!(one.width > 0.0);
    assert_eq!(two, 4.0); // cùng số glyph ở scale 2
}

#[test]
fn empty_text_is_one_line_high() {
    let Some(mut system) = system() else { return };
    let size = system.measure("", &STYLE);
    assert_eq!(size.width, 0.0);
    assert_eq!(size.height, 20.0);
}

#[test]
fn embedded_font_has_no_notdef_and_rejects_garbage() {
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut system = TextSystem::with_font_data(font).expect("embedded font");
    for text in ["Ặ", "ữ", "Đ", "đ", VIETNAMESE_LETTERS] {
        assert_eq!(notdef_count(&mut system, text), 0, "{text}");
    }
    assert!(TextSystem::with_font_data(vec![0; 16]).is_err());
}

#[test]
fn style_builders() {
    let style = TextStyle::new(12.0)
        .with_max_width(80.0)
        .with_family(FontFamily::Monospace);
    assert_eq!(style.max_width, Some(80.0));
    assert_eq!(style.family, FontFamily::Monospace);
}

/// Tên cũ (`wrapped`, `family`) còn dùng được và cho đúng kết quả của tên `with_*`.
#[test]
fn old_style_builder_names_match_the_with_builders() {
    assert_eq!(
        TextStyle::new(12.0)
            .wrapped(80.0)
            .family(FontFamily::Monospace),
        TextStyle::new(12.0)
            .with_max_width(80.0)
            .with_family(FontFamily::Monospace)
    );
}

/// Hai builder mới dùng được trong ngữ cảnh `const`.
#[test]
fn style_with_builders_are_const() {
    const STYLE: TextStyle = TextStyle::new(10.0)
        .with_family(FontFamily::Serif)
        .with_max_width(33.0);
    assert_eq!(STYLE.family, FontFamily::Serif);
    assert_eq!(STYLE.max_width, Some(33.0));
}

#[test]
fn font_weight_clamps_and_has_standard_constants() {
    assert_eq!(FontWeight::new(0).value(), 1);
    assert_eq!(FontWeight::new(1).value(), 1);
    assert_eq!(FontWeight::new(400), FontWeight::NORMAL);
    assert_eq!(FontWeight::new(1000).value(), 1000);
    assert_eq!(FontWeight::new(u16::MAX).value(), 1000);
    let named = [
        (FontWeight::THIN, 100),
        (FontWeight::EXTRA_LIGHT, 200),
        (FontWeight::LIGHT, 300),
        (FontWeight::NORMAL, 400),
        (FontWeight::MEDIUM, 500),
        (FontWeight::SEMIBOLD, 600),
        (FontWeight::BOLD, 700),
        (FontWeight::EXTRA_BOLD, 800),
        (FontWeight::BLACK, 900),
    ];
    for (weight, value) in named {
        assert_eq!(weight.value(), value);
    }
    assert!(FontWeight::NORMAL < FontWeight::BOLD);
}

#[test]
fn font_style_defaults_to_normal() {
    assert_eq!(FontStyle::default(), FontStyle::Normal);
    assert_ne!(FontStyle::Italic, FontStyle::Oblique);
}

const VIETNAMESE_LETTERS: &str = "aàáảãạăằắẳẵặâầấẩẫậbcdđeèéẻẽẹêềếểễệghiìíỉĩịklmnoòóỏõọôồốổỗộơờớởỡợpqrstuùúủũụưừứửữựvxyỳýỷỹỵAÀÁẢÃẠĂẰẮẲẴẶÂẦẤẨẪẬBCDĐEÈÉẺẼẸÊỀẾỂỄỆGHIÌÍỈĨỊKLMNOÒÓỎÕỌÔỒỐỔỖỘƠỜỚỞỠỢPQRSTUÙÚỦŨỤƯỪỨỬỮỰVXYỲÝỶỸỴ";

#[test]
fn oversized_font_is_clamped_consistently_in_dp() {
    let Some(mut system) = system() else { return };
    // measure (scale 1) và vẽ ở mọi scale phải theo cùng một cỡ đã kẹp, tính bằng dp.
    let huge = system.measure("Hello", &TextStyle::new(600.0));
    let cap = system.measure("Hello", &TextStyle::new(MAX_FONT_DP));
    assert_eq!(huge, cap, "measure phải dùng cỡ đã kẹp");
    let glyph_height = |system: &mut TextSystem, scale: f32| {
        let placed = system.layout("W", &TextStyle::new(300.0), scale);
        match system.rasterize(placed[0].key) {
            Raster::Mask(bitmap) => bitmap.height as f32,
            _ => panic!("W phải có ảnh mặt nạ"),
        }
    };
    let (one, two) = (
        glyph_height(&mut system, 1.0),
        glyph_height(&mut system, 2.0),
    );
    let ratio = two / one;
    assert!(
        (ratio - 2.0).abs() < 0.1,
        "scale 2 phải gấp đôi scale 1, được {ratio}"
    );
}

const TEST_PRIMARY: &[u8] = include_bytes!("../../tests/fonts/MaconTestPrimary.ttf");
const TEST_ONE: &[u8] = include_bytes!("../../tests/fonts/MaconTestFallbackOne.ttf");
const TEST_TWO: &[u8] = include_bytes!("../../tests/fonts/MaconTestFallbackTwo.ttf");

/// Font (theo `FontId`) thực sự dùng cho từng glyph của `text`.
fn fonts_used(system: &mut TextSystem, text: &str, style: &TextStyle) -> Vec<FontId> {
    let buffer = system.shape(text, style, 1.0).expect("valid size");
    buffer
        .layout_runs()
        .flat_map(|run| run.glyphs.iter().map(|g| g.font_id).collect::<Vec<_>>())
        .map(|id| {
            let i = system
                .loaded
                .iter()
                .position(|f| f.id == id)
                .expect("loaded");
            system.mint(i)
        })
        .collect()
}

#[test]
fn fallback_order_is_the_apps_order() {
    let mut system = TextSystem::deterministic();
    let primary = system.load_font(TEST_PRIMARY.to_vec()).unwrap();
    let one = system.load_font(TEST_ONE.to_vec()).unwrap();
    let two = system.load_font(TEST_TWO.to_vec()).unwrap();
    let style = TextStyle::new(16.0).with_family(FontFamily::Font(primary));
    // "x" có trong cả One và Two (Primary không có): font đứng trước trong danh sách thắng.
    system
        .set_font_config(FontConfig::default().with_fallback(vec![one, two]))
        .unwrap();
    assert_eq!(fonts_used(&mut system, "x", &style), vec![one]);
    system
        .set_font_config(FontConfig::default().with_fallback(vec![two, one]))
        .unwrap();
    assert_eq!(fonts_used(&mut system, "x", &style), vec![two]);
    // "n" chỉ có trong One: danh sách [two, one] vẫn đi tới One.
    assert_eq!(fonts_used(&mut system, "n", &style), vec![one]);
    // Font yêu cầu luôn đứng đầu.
    assert_eq!(fonts_used(&mut system, "a", &style), vec![primary]);
}

#[test]
fn drawing_at_scale_one_reuses_the_measured_layout_and_other_scales_shape_once() {
    let mut system = TextSystem::with_font_data(TEST_PRIMARY.to_vec()).unwrap();
    let style = TextStyle::new(16.0);
    let text = "abc def ghi";
    let size = system.measure(text, &style);
    assert_eq!(system.stats().shapes, 1);
    // Vẽ ở scale 1 lấy glyph từ chính bố cục đã shape lúc đo (và lúc hỏi caret).
    let glyphs = system.layout(text, &style, 1.0);
    let _ = system.layout_text(text, &style, &[]).unwrap();
    assert_eq!(glyphs.len(), 11);
    assert_eq!(system.stats().shapes, 1, "scale 1 must not reshape");
    // Scale khác 1: vị trí bút làm tròn theo pixel vật lý (pin E6a.0) nên phải shape ở cỡ vật
    // lý; mỗi (văn bản, kiểu, scale) chỉ một lần dù vẽ nhiều khung.
    for _ in 0..3 {
        let _ = system.layout(text, &style, 2.0);
    }
    assert_eq!(system.stats().shapes, 2);
    assert_eq!(system.measure(text, &style), size, "measure stays in dp");
    assert_eq!(system.stats().shapes, 2);
}

#[test]
fn draw_path_in_strict_mode_still_draws_and_counts() {
    // Đường vẽ không có kênh lỗi: Strict không làm mất glyph, chỉ ghi vào `stats` để app thấy.
    let mut system = TextSystem::deterministic();
    let primary = system.load_font(TEST_PRIMARY.to_vec()).unwrap();
    system
        .set_font_config(FontConfig::default().with_mode(FontMode::Strict))
        .unwrap();
    let style = TextStyle::new(16.0).with_family(FontFamily::Font(primary));
    let glyphs = system.layout("a\u{416}", &style, 1.0);
    assert_eq!(glyphs.len(), 2);
    assert_eq!(system.stats().glyphs_missing, 1);
}

#[test]
fn layout_counts_missing_and_fallback_into_stats() {
    let mut system = TextSystem::deterministic();
    let primary = system.load_font(TEST_PRIMARY.to_vec()).unwrap();
    let one = system.load_font(TEST_ONE.to_vec()).unwrap();
    let style = TextStyle::new(16.0).with_family(FontFamily::Font(primary));
    let start = system.stats();
    assert_eq!(
        (start.glyphs_missing, start.glyphs_fallback, start.shapes),
        (0, 0, 0)
    );
    assert!(start.font_bytes > 0);
    system.layout("abc", &style, 1.0);
    let clean = system.stats();
    assert_eq!((clean.glyphs_missing, clean.glyphs_fallback), (0, 0));
    // Không font nào phủ Cyrillic: 3 glyph thiếu.
    system.layout("\u{416}\u{416}\u{416}", &style, 1.0);
    assert_eq!(system.stats().glyphs_missing, 3);
    assert_eq!(system.stats().glyphs_fallback, 0);
    // "xyz" lấy từ One (danh sách của app): 3 glyph dự phòng, không thêm glyph thiếu.
    system
        .set_font_config(FontConfig::default().with_fallback(vec![one]))
        .unwrap();
    system.layout("xyz", &style, 1.0);
    assert_eq!(system.stats().glyphs_missing, 3);
    assert_eq!(system.stats().glyphs_fallback, 3);
}

/// Chụp vị trí glyph (glyph_id, x, y) của font nhúng ở vài scale. DÙNG ĐỂ GHIM hành vi hiện tại
/// trước khi đổi `TextSystem` (E6a): đổi `layout`/`shape` mà kết quả đổi thì test này phải báo.
fn glyph_snapshot(text: &str, size: f32, scale: f32) -> Vec<(u16, i32, i32)> {
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut system = TextSystem::with_font_data(font).expect("embedded font");
    system
        .layout(text, &TextStyle::new(size), scale)
        .iter()
        .map(|g| (g.key.glyph_id, g.x, g.y))
        .collect()
}

#[test]
fn pinned_glyph_layout_of_embedded_font() {
    for ((text, size, scale), expected) in PIN_CASES.iter().zip(PIN_EXPECTED) {
        assert_eq!(
            &glyph_snapshot(text, *size, *scale),
            expected,
            "{text:?} {size} @{scale}"
        );
    }
}

const PIN_CASES: &[(&str, f32, f32)] = &[
    ("Việt Nam", 16.0, 1.0),
    ("Việt Nam", 16.0, 1.5),
    ("Vie\u{0302}\u{0323}t", 16.0, 1.0),
    ("AVAVAV To", 24.0, 1.0),
    ("Xin chào thế giới", 14.0, 2.0),
];
const PIN_EXPECTED: &[&[(u16, i32, i32)]] = &[
    &[
        (137, 0, 16),
        (214, 11, 16),
        (194, 15, 16),
        (271, 25, 16),
        (401, 32, 16),
        (77, 35, 16),
        (156, 47, 16),
        (232, 57, 16),
    ],
    &[
        (137, 0, 24),
        (214, 17, 24),
        (194, 23, 24),
        (271, 37, 24),
        (401, 48, 24),
        (77, 53, 24),
        (156, 71, 24),
        (232, 86, 24),
    ],
    &[(137, 0, 16), (214, 11, 16), (194, 15, 16), (271, 25, 16)],
    &[
        (1, 0, 24),
        (137, 15, 24),
        (1, 30, 24),
        (137, 45, 24),
        (1, 60, 24),
        (137, 76, 24),
        (401, 93, 24),
        (115, 98, 24),
        (237, 112, 24),
    ],
    &[
        (143, 0, 28),
        (214, 20, 28),
        (233, 27, 28),
        (401, 43, 28),
        (180, 50, 28),
        (212, 67, 28),
        (172, 83, 28),
        (237, 101, 28),
        (401, 119, 28),
        (271, 126, 28),
        (212, 138, 28),
        (193, 154, 28),
        (401, 171, 28),
        (207, 178, 28),
        (214, 196, 28),
        (250, 203, 28),
        (214, 221, 28),
    ],
];

#[test]
fn span_colours_follow_glyphs_across_lines() {
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut system = TextSystem::with_font_data(font).unwrap();
    let red = Color::rgb(1.0, 0.0, 0.0);
    // "ab\ncd": dòng 2 bắt đầu ở byte 3; span 3..5 phủ "cd".
    let spans = checked_spans("ab\ncd", &[Span::new(3..5).with_color(red)]).unwrap();
    let layout = system
        .build_layout("ab\ncd", &TextStyle::new(16.0), &spans, 1.0)
        .unwrap();
    let colors: Vec<_> = layout.placed_glyphs().iter().map(|g| g.color).collect();
    assert_eq!(colors, vec![None, None, Some(red), Some(red)]);
}

#[test]
fn layout_box_is_stable_across_scales_for_rich_text() {
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut system = TextSystem::with_font_data(font).unwrap();
    let text = "small BIG Việt small\nsecond line";
    let style = TextStyle::new(14.0);
    let spans = vec![Span::new(6..9).with_size(28.0)];
    let one = system
        .build_layout(text, &style, &spans, 1.0)
        .unwrap()
        .size();
    for scale in [1.25_f32, 1.5, 2.0] {
        let at = system
            .build_layout(text, &style, &spans, scale)
            .unwrap()
            .size();
        assert!(
            (at.width - one.width).abs() < 0.05,
            "@{scale}: {at:?} vs {one:?}"
        );
        assert!(
            (at.height - one.height).abs() < 0.05,
            "@{scale}: {at:?} vs {one:?}"
        );
    }
}

/// Màu tra theo offset của chuỗi gốc, kể cả khi dấu ngắt dòng dài hơn một byte (issue #233).
#[test]
fn span_colours_follow_glyphs_after_every_line_break() {
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut system = TextSystem::with_font_data(font).unwrap();
    let red = Color::rgb(1.0, 0.0, 0.0);
    for text in [
        "a\nb",
        "a\r\nb",
        "a\r\n\r\nb",
        "Tiếng\r\nb",
        "a\u{85}b",
        "a\u{2029}b",
    ] {
        let spans = [Span::new(text.len() - 1..text.len()).with_color(red)];
        let glyphs = system.layout_spans(text, &STYLE, &spans, 1.0);
        let (last, rest) = glyphs.split_last().unwrap();
        assert_eq!(last.color, Some(red), "{text:?}");
        assert!(rest.iter().all(|g| g.color.is_none()), "{text:?}");
    }
}

/// `max_width` đúng bằng bề rộng đã `measure` thì vẽ ở mọi scale vẫn cùng số dòng (issue #234).
#[test]
fn text_wrapped_at_its_measured_width_stays_on_one_line_at_every_scale() {
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut system = TextSystem::with_font_data(font).unwrap();
    let mut wrapped = Vec::new();
    let long = "The quick brown fox jumps over the lazy dog ".repeat(20);
    for text in [
        long.trim_end(),
        "Lưu thay đổi",
        "Save changes",
        "Huỷ bỏ",
        "Mở tệp gần đây",
        "Cài đặt nâng cao",
        "Open recent file",
        "Đăng nhập bằng tài khoản khác",
        "The quick brown fox jumps over the lazy dog",
    ] {
        for size in [11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 18.0, 20.0] {
            let style = TextStyle::new(size);
            let fit = style.with_max_width(system.measure(text, &style).width);
            for scale in [1.0_f32, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
                let lines = system
                    .build_layout(text, &fit, &[], scale)
                    .unwrap()
                    .line_count();
                if lines != 1 {
                    wrapped.push((text, size, scale));
                }
            }
        }
    }
    assert!(wrapped.is_empty(), "{} ca: {wrapped:?}", wrapped.len());
}

/// RTL với `max_width` hữu hạn cực lớn không tràn số khi đặt glyph (issue #235, T-7).
#[test]
fn huge_max_width_does_not_overflow_rtl_glyph_positions() {
    let font = include_bytes!("../../tests/fonts/MaconTestHebrew.ttf").to_vec();
    let mut system = TextSystem::with_font_data(font).unwrap();
    let unlimited = system.layout("\u{5D0}", &STYLE, 1.0);
    for width in [f32::MAX, 1e10, 3e9] {
        for scale in [1.0, 1.5] {
            let glyphs = system.layout("\u{5D0}", &STYLE.with_max_width(width), scale);
            assert_eq!(glyphs.len(), 1);
            if scale == 1.0 {
                assert_eq!(glyphs[0].x, unlimited[0].x, "{width}");
            }
        }
    }
}

#[test]
fn spans_for_draw_clips_to_the_cut_text_and_drops_bad_spans() {
    let red = Color::rgb(1.0, 0.0, 0.0);
    let spans = [
        Span::new(0..2).with_color(red),
        Span::new(4..9).with_color(red),
    ];
    let drawn = spans_for_draw("abcdef", &spans);
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn[1].range, 4..6);
    assert!(spans_for_draw("abc", &[Span::new(0..2), Span::new(1..3)]).is_empty());
    assert!(spans_for_draw("é", &[Span::new(0..1)]).is_empty());
}

#[test]
fn caret_rects_in_dp_do_not_depend_on_scale() {
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut system = TextSystem::with_font_data(font).unwrap();
    let text = "Việt Nam có nhiều dấu: ặ ữ ế";
    let style = TextStyle::new(14.0).with_max_width(120.0);
    let one = system.build_layout(text, &style, &[], 1.0).unwrap();
    let boundaries: Vec<usize> = crate::text_index::grapheme_to_byte_all(text);
    for scale in [1.25_f32, 1.5, 2.0] {
        let at = system.build_layout(text, &style, &[], scale).unwrap();
        for &i in &boundaries {
            let a = one.caret_rect(i, Affinity::Downstream).unwrap();
            let b = at.caret_rect(i, Affinity::Downstream).unwrap();
            assert!(
                (a.origin.x - b.origin.x).abs() < 0.5,
                "@{scale} {i}: {a:?} {b:?}"
            );
            assert!(
                (a.origin.y - b.origin.y).abs() < 0.05,
                "@{scale} {i}: {a:?} {b:?}"
            );
        }
    }
}

/// Chữ canh lề: con trỏ (dp) và mép glyph vẽ (px) khớp giữa scale 1 và scale lẻ, có và không có `max_width`.
#[test]
fn aligned_text_matches_between_measure_and_draw_at_fractional_scales() {
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut system = TextSystem::with_font_data(font).unwrap();
    let text = "Việt Nam có nhiều dấu\n\nặ ữ ế";
    let boundaries: Vec<usize> = crate::text_index::grapheme_to_byte_all(text);
    for max_width in [None, Some(120.0)] {
        for (align, share) in [
            (TextAlign::Left, 0.0_f32),
            (TextAlign::Center, 0.5),
            (TextAlign::Right, 1.0),
            (TextAlign::End, 1.0),
        ] {
            let mut style = TextStyle::new(14.0).with_align(align);
            style.max_width = max_width;
            let one = system.build_layout(text, &style, &[], 1.0).unwrap();
            let outer = max_width.unwrap_or(one.size().width);
            for scale in [1.25_f32, 1.5, 1.75, 2.0] {
                let at = system.build_layout(text, &style, &[], scale).unwrap();
                assert_eq!(at.line_count(), one.line_count(), "{align:?} @{scale}");
                for &i in &boundaries {
                    let a = one.caret_rect(i, Affinity::Downstream).unwrap().origin;
                    let b = at.caret_rect(i, Affinity::Downstream).unwrap().origin;
                    assert!(
                        (a.x - b.x).abs() < 0.5,
                        "{align:?} @{scale} {i}: {a:?} {b:?}"
                    );
                }
                // Glyph đầu của dòng cuối: đúng chỗ mà bề rộng đo được suy ra.
                let last = system.measure("ặ ữ ế", &TextStyle::new(14.0)).width;
                let placed = system.layout(text, &style, scale);
                let first = placed[placed.len() - 5].x as f32;
                let expected = (outer - last) * share * scale;
                assert!(
                    (first - expected).abs() <= 2.0,
                    "{align:?} {max_width:?} @{scale}: {first} {expected}"
                );
            }
        }
    }
}

mod color_glyphs {
    use super::*;
    use crate::text::Raster;

    const COLR_V0: &[u8] = include_bytes!("../../tests/fonts/MaconTestColrV0.ttf");
    const COLR_V1: &[u8] = include_bytes!("../../tests/fonts/MaconTestColrV1.ttf");
    const SBIX: &[u8] = include_bytes!("../../tests/fonts/MaconTestSbix.ttf");
    const HYBRID: &[u8] = include_bytes!("../../tests/fonts/MaconTestColrHybrid.ttf");
    const SVG: &[u8] = include_bytes!("../../tests/fonts/MaconTestSvg.ttf");
    const MULTI: &[u8] = include_bytes!("../../tests/fonts/MaconTestMulti.ttf");
    const EMOJI: &[u8] = include_bytes!("../../tests/fonts/MaconTestEmoji.ttf");
    const BOX: &str = "\u{E000}";
    const BEVIETNAM: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");

    /// Rasterize glyph duy nhất của `text` ở 32 dp.
    fn raster(font: &[u8], text: &str) -> Raster {
        let mut system = TextSystem::with_font_data(font.to_vec()).unwrap();
        let placed = system.layout(text, &TextStyle::new(32.0), 1.0);
        assert_eq!(placed.len(), 1, "{text:?}: một cụm = một glyph");
        system.rasterize(placed[0].key)
    }

    fn pixels(bitmap: &crate::text::raster::GlyphBitmap) -> Vec<[u8; 4]> {
        bitmap.data.as_chunks::<4>().0.to_vec()
    }

    /// Mọi nguồn màu đều ra RGBA8 ĐÃ NHÂN alpha (r, g, b <= a), kể cả CBDT (swash trả alpha thẳng) và
    /// COLR v0 (swash trả sẵn nhân alpha): backend vẽ dùng một công thức trộn duy nhất.
    #[test]
    fn every_colour_source_is_premultiplied() {
        for (font, text) in [
            (COLR_V0, BOX),
            (COLR_V1, BOX),
            (SBIX, BOX),
            (EMOJI, "😀"),
            (EMOJI, "\u{1F1FB}\u{1F1F3}"),
        ] {
            let Raster::Color(bitmap) = raster(font, text) else {
                panic!("{text:?}: phải là ảnh màu");
            };
            let px = pixels(&bitmap);
            assert!(
                px.iter().any(|p| p[3] > 0 && p[3] < 255),
                "cần pixel nửa trong suốt để kiểm"
            );
            assert!(
                px.iter().all(|p| p[..3].iter().all(|c| *c <= p[3])),
                "{text:?}"
            );
        }
    }

    /// Font đa định dạng: có bảng COLR, nhưng U+E001 chỉ là bitmap sbix (alpha thẳng, đỏ 255 alpha 128).
    /// Quyết định nhân alpha phải theo NGUỒN thực tế của glyph (bitmap), không theo việc font có COLR.
    #[test]
    fn premultiply_follows_the_glyph_source_not_the_presence_of_a_colr_table() {
        let Raster::Color(bitmap) = raster(MULTI, "\u{E001}") else {
            panic!("bitmap sbix phải ra ảnh màu");
        };
        let px = pixels(&bitmap);
        let p = px
            .iter()
            .find(|p| p[3] > 100 && p[3] < 160)
            .expect("alpha ~128");
        assert!(
            p[0] <= p[3],
            "bitmap trong font có COLR vẫn phải nhân alpha: {p:?}"
        );
        // Glyph COLR v0 của cùng font vẫn đúng (không nhân alpha hai lần): đỏ đặc giữ nguyên.
        let Raster::Color(layer) = raster(MULTI, BOX) else {
            panic!("COLR v0 phải ra ảnh màu");
        };
        assert!(
            pixels(&layer).iter().any(|p| p[0] > 200 && p[3] > 200),
            "COLR v0 đặc vẫn sáng"
        );
    }

    #[test]
    fn colr_v0_layers_come_back_as_rgba() {
        let Raster::Color(bitmap) = raster(COLR_V0, BOX) else {
            panic!("COLR v0 phải ra ảnh màu");
        };
        assert_eq!(bitmap.data.len() as u32, bitmap.width * bitmap.height * 4);
        let px = pixels(&bitmap);
        assert!(
            px.iter().any(|p| p[0] > 200 && p[2] == 0 && p[3] > 200),
            "lớp đỏ"
        );
        assert!(
            px.iter().any(|p| p[2] > 200 && p[0] == 0 && p[3] > 200),
            "lớp xanh"
        );
    }

    #[test]
    fn sbix_bitmap_comes_back_as_rgba() {
        let Raster::Color(bitmap) = raster(SBIX, BOX) else {
            panic!("sbix phải ra ảnh màu");
        };
        assert_eq!(bitmap.data.len() as u32, bitmap.width * bitmap.height * 4);
        assert!(pixels(&bitmap).contains(&[255, 0, 0, 255]));
    }

    #[test]
    fn cbdt_emoji_zwj_sequence_and_flag_are_one_colour_glyph_each() {
        for text in ["😀", "👨\u{200d}👩\u{200d}👧", "\u{1F1FB}\u{1F1F3}"] {
            let Raster::Color(bitmap) = raster(EMOJI, text) else {
                panic!("{text:?}: CBDT phải ra ảnh màu");
            };
            assert_eq!(bitmap.data.len() as u32, bitmap.width * bitmap.height * 4);
            assert!(pixels(&bitmap).iter().any(|p| p[3] > 0), "{text:?}");
        }
    }

    /// SVG: swash chỉ trả hình đơn sắc của glyph nền (ở đây là hình vuông đặc 29x29). Phải được nhận ra
    /// là "không hỗ trợ" để đếm, KHÔNG vẽ hình sai im lặng.
    #[test]
    fn an_svg_glyph_is_unsupported_not_a_silent_mono_box() {
        assert!(matches!(raster(SVG, BOX), Raster::Unsupported));
    }

    /// Bảng COLR phiên bản 1 mà glyph có cả bản ghi v0 (cấu trúc của Segoe UI Emoji trên Windows 11):
    /// vẽ bằng lớp v0 (đỏ, xanh dương), không dùng paint v1 (xanh lá). Glyph chỉ có v1 trong cùng font
    /// được vẽ bằng paint v1.
    #[test]
    fn a_colr_v1_table_with_v0_records_is_drawn_from_the_v0_layers() {
        let Raster::Color(bitmap) = raster(HYBRID, BOX) else {
            panic!("glyph có bản ghi v0 phải ra ảnh màu");
        };
        let px = pixels(&bitmap);
        assert!(px.iter().any(|p| p[0] > 200 && p[3] > 200), "lớp đỏ");
        assert!(px.iter().any(|p| p[2] > 200 && p[3] > 200), "lớp xanh");
        assert!(px.iter().all(|p| p[1] == 0), "không dùng paint v1");
        let Raster::Color(only_v1) = raster(HYBRID, "\u{E001}") else {
            panic!("glyph chỉ có paint v1 phải ra ảnh màu");
        };
        assert!(pixels(&only_v1).contains(&[0, 255, 0, 255]), "paint v1");
    }

    /// Không font nào có emoji: luôn đếm là thiếu, và vẽ glyph `.notdef` của font: ô vuông ở font Hebrew
    /// thử nghiệm, khoảng trống ở Be Vietnam Pro (`.notdef` của nó không có nét).
    #[test]
    fn an_emoji_no_font_has_is_counted_and_drawn_as_the_notdef_of_the_font() {
        const HEBREW: &[u8] = include_bytes!("../../tests/fonts/MaconTestHebrew.ttf");
        for font in [HEBREW, BEVIETNAM] {
            let mut system = TextSystem::with_font_data(font.to_vec()).unwrap();
            let layout = system
                .layout_text("😀", &TextStyle::new(32.0), &[])
                .unwrap();
            assert_eq!(layout.glyph_report().missing, 1);
        }
        assert!(matches!(raster(HEBREW, "😀"), Raster::Mask(_)));
        assert!(matches!(raster(BEVIETNAM, "😀"), Raster::Empty));
    }

    /// Font emoji thật của Windows ra ảnh màu. Chỉ biên dịch trên Windows: `SKIPPED:` ở máy khác là lỗi theo bộ canh của CI.
    #[cfg(windows)]
    #[test]
    fn the_windows_emoji_font_is_drawn_in_colour() {
        let mut system = TextSystem::new().unwrap();
        let Some(font) = system.system_font("Segoe UI Emoji") else {
            eprintln!("SKIPPED: không có Segoe UI Emoji");
            return;
        };
        let style = TextStyle::new(32.0).with_family(FontFamily::Font(font));
        for text in ["😀", "❤\u{FE0F}", "👍🏽"] {
            let placed = system.layout(text, &style, 1.0);
            let colour = placed
                .iter()
                .any(|g| matches!(system.rasterize(g.key), Raster::Color(_)));
            assert!(colour, "{text:?}");
        }
    }

    #[test]
    fn ordinary_glyphs_still_rasterize_as_masks() {
        let mut system = TextSystem::with_font_data(BEVIETNAM.to_vec()).unwrap();
        let placed = system.layout("a ", &TextStyle::new(32.0), 1.0);
        assert!(matches!(system.rasterize(placed[0].key), Raster::Mask(_)));
        assert!(matches!(system.rasterize(placed[1].key), Raster::Empty));
    }
}

/// E-TXT2: font hệ thống theo tên, `is_monospace`, và tự gán generic chỉ khi không có font hệ thống.
mod system_fonts {
    use super::*;

    const BEVIETNAM: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
    const MONO: &[u8] = include_bytes!("../../tests/fonts/MaconTestMono.ttf");
    const BEVIETNAM_FAMILY: &str = "Be Vietnam Pro";

    /// Hệ thống "giả có font hệ thống": font nằm trong db nhưng KHÔNG qua `load_font` (không tính
    /// byte, không có `FontId`), và cờ `has_system_fonts` bật, y như `TextSystem::new()`.
    fn fake_system(fonts: &[&[u8]]) -> TextSystem {
        let mut system = TextSystem::deterministic();
        for font in fonts {
            system.fonts.db_mut().load_font_data(font.to_vec());
        }
        system.has_system_fonts = true;
        system
    }

    fn generics_unset(system: &TextSystem) -> bool {
        system.generics.iter().all(Option::is_none)
    }

    #[test]
    fn first_loaded_font_does_not_take_generics_when_system_fonts_exist() {
        let mut system = fake_system(&[BEVIETNAM]);
        let id = system.load_font(TEST_PRIMARY.to_vec()).unwrap();
        assert!(generics_unset(&system));
        assert_eq!(system.font_by_name("Macon Test Primary"), Some(id));
        // set_generic vẫn gán được rõ ràng (cách giữ hành vi cũ).
        system.set_generic(FontFamily::Monospace, id).unwrap();
        assert_eq!(system.generics[2], Some(id));
        assert_eq!(system.generics[0], None);
    }

    #[test]
    fn first_loaded_font_still_takes_generics_without_system_fonts() {
        let mut system = TextSystem::deterministic();
        let id = system.load_font(TEST_PRIMARY.to_vec()).unwrap();
        assert_eq!(system.generics, [Some(id); 3]);
        // Font nạp thứ hai không đổi generic.
        system.load_font(TEST_ONE.to_vec()).unwrap();
        assert_eq!(system.generics, [Some(id); 3]);
        // `with_font_data` giữ hành vi cũ.
        let system = TextSystem::with_font_data(TEST_PRIMARY.to_vec()).unwrap();
        assert!(system.generics.iter().all(Option::is_some));
    }

    #[test]
    fn system_font_is_none_without_system_fonts() {
        let mut system = TextSystem::deterministic();
        system.load_font(BEVIETNAM.to_vec()).unwrap();
        // Font nạp bằng bytes nằm trong db nhưng không phải font hệ thống.
        assert_eq!(system.system_font(BEVIETNAM_FAMILY), None);
        assert_eq!(system.loaded.len(), 1);
    }

    #[test]
    fn system_font_returns_a_stable_id_without_budget_or_generics() {
        let mut system = fake_system(&[BEVIETNAM, MONO]);
        let a = system.system_font(BEVIETNAM_FAMILY).expect("face present");
        let b = system.system_font(BEVIETNAM_FAMILY).expect("face present");
        assert_eq!(a, b);
        assert_eq!(system.loaded.len(), 1);
        assert_eq!(system.stats().font_bytes, 0);
        assert!(generics_unset(&system));
        assert_eq!(system.font_by_name(BEVIETNAM_FAMILY), Some(a));
        // So khớp chính xác, phân biệt hoa thường; tên lạ thì None.
        assert_eq!(system.system_font("be vietnam pro"), None);
        assert_eq!(system.system_font("No Such Family"), None);
        assert_eq!(system.system_font(""), None);
        // Một họ khác được id khác.
        let mono = system.system_font("MaconTestMono").unwrap();
        assert_ne!(a, mono);
        assert_eq!(system.loaded.len(), 2);
    }

    #[test]
    fn system_font_id_is_usable_for_layout_and_strict_validation() {
        let mut system = fake_system(&[BEVIETNAM]);
        let id = system.system_font(BEVIETNAM_FAMILY).unwrap();
        let style = TextStyle::new(16.0).with_family(FontFamily::Font(id));
        let layout = system.layout_text("Tiếng Việt", &style, &[]).unwrap();
        assert!(layout.size().width > 0.0);
        let report = layout.glyph_report();
        assert_eq!((report.missing, report.fallback), (0, 0));
        system
            .set_font_config(FontConfig::default().with_mode(FontMode::Strict))
            .unwrap();
        assert!(system.layout_text("Tiếng Việt", &style, &[]).is_ok());
    }

    /// QĐ-3: `system_font` chỉ trả font hệ điều hành, không bao giờ font app nạp bằng `load_font`.
    #[test]
    fn system_font_never_returns_an_app_loaded_font() {
        // Họ chỉ có ở font app nạp: không phải font hệ thống.
        let mut system = fake_system(&[BEVIETNAM]);
        let app = system.load_font(MONO.to_vec()).unwrap();
        assert_eq!(system.font_by_name("MaconTestMono"), Some(app));
        assert_eq!(system.system_font("MaconTestMono"), None);
        assert_eq!(system.loaded.len(), 1, "không cấp thêm FontId nào");

        // Họ trùng tên ở cả hai nguồn: trả face hệ thống, không phải bản app nạp sau.
        let mut system = fake_system(&[BEVIETNAM]);
        let system_face = system
            .fonts
            .db()
            .faces()
            .find(|f| f.families.iter().any(|(n, _)| n == BEVIETNAM_FAMILY))
            .unwrap()
            .id;
        let app = system.load_font(BEVIETNAM.to_vec()).unwrap();
        let app_face = system.font(app).unwrap().id;
        assert_ne!(system_face, app_face);
        let found = system.system_font(BEVIETNAM_FAMILY).unwrap();
        assert_ne!(found, app);
        assert_eq!(system.font(found).unwrap().id, system_face);
        assert_eq!(system.system_font(BEVIETNAM_FAMILY), Some(found));
        assert_eq!(system.stats().font_bytes, BEVIETNAM.len() as u64);
        // Trùng tên: `font_by_name` trả font app, `system_font` trả id hệ thống riêng.
        assert_eq!(system.font_by_name(BEVIETNAM_FAMILY), Some(app));

        // Thứ tự ngược lại (xin font hệ thống trước, nạp font app sau): app vẫn thắng.
        let mut system = fake_system(&[BEVIETNAM]);
        let found = system.system_font(BEVIETNAM_FAMILY).unwrap();
        assert_eq!(
            system.font_by_name(BEVIETNAM_FAMILY),
            Some(found),
            "chưa có font app cùng tên thì trả id hệ thống đã xin"
        );
        let app = system.load_font(BEVIETNAM.to_vec()).unwrap();
        assert_ne!(found, app);
        assert_eq!(system.font_by_name(BEVIETNAM_FAMILY), Some(app));
        assert_eq!(system.system_font(BEVIETNAM_FAMILY), Some(found));
        assert_eq!(system.font_by_name(BEVIETNAM_FAMILY), Some(app));
    }

    /// QĐ-5: generic mặc định lấy họ ứng viên đầu tiên có thật; không có thì không đặt.
    #[test]
    fn default_generics_pick_the_first_present_candidate() {
        let mut system = fake_system(&[BEVIETNAM, MONO]);
        system.apply_default_generics(&[
            (FontFamily::SansSerif, &["Not Installed", BEVIETNAM_FAMILY]),
            (FontFamily::Monospace, &["Also Missing", "MaconTestMono"]),
            (FontFamily::Serif, &["Not Installed"]),
        ]);
        let sans = system.font_by_name(BEVIETNAM_FAMILY);
        let mono = system.font_by_name("MaconTestMono");
        assert!(sans.is_some() && mono.is_some());
        assert_eq!(system.generics, [sans, None, mono]);
        // Ứng viên đứng trước thắng khi cả hai có.
        let mut system = fake_system(&[BEVIETNAM, MONO]);
        system.apply_default_generics(&[(
            FontFamily::Monospace,
            &["MaconTestMono", BEVIETNAM_FAMILY],
        )]);
        assert_eq!(system.generics[2], system.font_by_name("MaconTestMono"));
        // Font hệ thống không tốn byte; mono giờ đo đều như font đơn cách.
        assert_eq!(system.stats().font_bytes, 0);
        let style = TextStyle::new(20.0).with_family(FontFamily::Monospace);
        assert_eq!(
            system.measure("iiii", &style),
            system.measure("MMMM", &style)
        );
    }

    #[test]
    fn windows_default_generics_table_lists_real_windows_families() {
        let table = super::super::font::WINDOWS_DEFAULT_GENERICS;
        let names = |generic: FontFamily| {
            table
                .iter()
                .find(|(g, _)| *g == generic)
                .map(|(_, names)| *names)
        };
        assert_eq!(names(FontFamily::SansSerif), Some(&["Segoe UI"][..]));
        assert_eq!(names(FontFamily::Serif), Some(&["Times New Roman"][..]));
        assert_eq!(
            names(FontFamily::Monospace),
            Some(&["Cascadia Mono", "Consolas"][..])
        );
    }

    fn face(family: &str, weight: u16, monospaced: bool) -> fontdb::FaceInfo {
        fontdb::FaceInfo {
            id: fontdb::ID::dummy(),
            source: fontdb::Source::Binary(std::sync::Arc::new(Vec::new())),
            index: 0,
            families: vec![(family.into(), fontdb::Language::English_UnitedStates)],
            post_script_name: family.into(),
            style: fontdb::Style::Normal,
            weight: fontdb::Weight(weight),
            stretch: fontdb::Stretch::Normal,
            monospaced,
        }
    }

    /// Issue #410: máy Android thiếu mọi họ ứng viên vẫn được font chữ thường, không phải font trang
    /// trí, font của hệ chữ khác hay font đậm.
    #[test]
    fn fallback_face_picks_a_plain_text_face() {
        use super::super::font::fallback_face;
        let faces = [
            face("Dancing Script", 400, false),
            face("Noto Sans Armenian", 400, false),
            face("Vendor Sans", 700, false),
            face("Vendor Sans", 400, false),
            face("Vendor Code", 400, true),
        ];
        let covers = |f: &fontdb::FaceInfo, _: &str| f.families[0].0 != "Noto Sans Armenian";
        let pick = |faces: &[fontdb::FaceInfo], generic| {
            fallback_face(faces.iter(), generic, covers)
                .map(|f| (f.families[0].0.clone(), f.weight.0))
        };
        let found = |name: &str| Some((name.to_owned(), 400));
        assert_eq!(pick(&faces, FontFamily::SansSerif), found("Vendor Sans"));
        assert_eq!(pick(&faces, FontFamily::Monospace), found("Vendor Code"));
        assert_eq!(pick(&faces, FontFamily::Serif), None, "không có họ Serif");
        // Không có họ "Sans" nào thì vẫn lấy font chữ được.
        assert_eq!(
            pick(&faces[..2], FontFamily::SansSerif),
            found("Dancing Script")
        );
        assert_eq!(pick(&faces[1..2], FontFamily::SansSerif), None);
    }

    /// Họ tên bắt đầu bằng dấu chấm là phông ẩn của Apple (San Francisco, LastResort toàn ô vuông):
    /// không bao giờ chọn làm generic.
    #[test]
    fn fallback_face_skips_hidden_families() {
        use super::super::font::fallback_face;
        let faces = [
            face(".LastResort", 400, false),
            face(".SF Mono", 400, true),
            face("Vendor Text", 400, false),
        ];
        let pick = |faces: &[fontdb::FaceInfo], generic| {
            fallback_face(faces.iter(), generic, |_, _| true).map(|f| f.families[0].0.clone())
        };
        assert_eq!(
            pick(&faces, FontFamily::SansSerif),
            Some("Vendor Text".to_owned())
        );
        assert_eq!(pick(&faces, FontFamily::Monospace), None);
    }

    #[test]
    fn mobile_generics_fall_back_to_fonts_that_exist() {
        use super::super::font::{ANDROID_DEFAULT_GENERICS, IOS_DEFAULT_GENERICS};
        // Font thử không trùng họ ứng viên nào nên hai bảng cho cùng kết quả.
        let mut ios = fake_system(&[MONO, BEVIETNAM]);
        ios.apply_generics_with_fallback(IOS_DEFAULT_GENERICS);
        let sans = ios.font_by_name(BEVIETNAM_FAMILY);
        let mono = ios.font_by_name("MaconTestMono");
        assert!(sans.is_some() && mono.is_some());
        assert_eq!(ios.generics, [sans, sans, mono]);

        let mut system = fake_system(&[MONO, BEVIETNAM]);
        system.apply_generics_with_fallback(ANDROID_DEFAULT_GENERICS);
        let sans = system.font_by_name(BEVIETNAM_FAMILY);
        let mono = system.font_by_name("MaconTestMono");
        assert!(sans.is_some() && mono.is_some());
        assert_eq!(system.generics, [sans, sans, mono]);

        // Không có font đơn cách: dùng font sans.
        let mut system = fake_system(&[BEVIETNAM]);
        system.apply_generics_with_fallback(ANDROID_DEFAULT_GENERICS);
        let sans = system.font_by_name(BEVIETNAM_FAMILY);
        assert!(sans.is_some());
        assert_eq!(system.generics, [sans; 3]);

        // Không có font nào: không panic, không gán gì.
        let mut system = fake_system(&[]);
        system.apply_generics_with_fallback(ANDROID_DEFAULT_GENERICS);
        assert!(generics_unset(&system));
    }

    /// Bản sao của `font` với `usWeightClass` (bảng OS/2) đặt thành `weight`: cùng họ, khác weight.
    fn with_weight(font: &[u8], weight: u16) -> Vec<u8> {
        let mut data = font.to_vec();
        let tables = u16::from_be_bytes([data[4], data[5]]) as usize;
        let os2 = (0..tables)
            .map(|i| 12 + i * 16)
            .find(|&at| &data[at..at + 4] == b"OS/2")
            .expect("bảng OS/2");
        let offset = u32::from_be_bytes(data[os2 + 8..os2 + 12].try_into().unwrap()) as usize;
        data[offset + 4..offset + 6].copy_from_slice(&weight.to_be_bytes());
        data
    }

    /// Face mà từng glyph của `text` thực sự dùng khi dàn chữ.
    fn shaped_faces(system: &mut TextSystem, text: &str, family: FontFamily) -> Vec<fontdb::ID> {
        let style = TextStyle::new(16.0).with_family(family);
        let buffer = system.shape(text, &style, 1.0).expect("dàn được");
        buffer
            .layout_runs()
            .flat_map(|run| run.glyphs.iter().map(|g| g.font_id).collect::<Vec<_>>())
            .collect()
    }

    /// Hai face cùng họ (khác weight): họ generic dàn chữ bằng đúng face của `FontId` đã gán.
    #[test]
    fn generic_assignment_uses_the_assigned_face_among_same_family_faces() {
        let mut system = fake_system(&[BEVIETNAM]);
        let regular = system.system_font(BEVIETNAM_FAMILY).unwrap();
        let bold = system
            .load_font(with_weight(BEVIETNAM, 700))
            .expect("font đậm cùng họ");
        let regular_face = system.font(regular).unwrap().id;
        let bold_face = system.font(bold).unwrap().id;
        assert_ne!(regular_face, bold_face);
        assert_eq!(system.fonts.db().face(bold_face).unwrap().weight.0, 700);
        assert_eq!(system.fonts.db().face(regular_face).unwrap().weight.0, 400);

        for (assigned, face) in [
            (bold, bold_face),
            (regular, regular_face),
            (bold, bold_face),
        ] {
            system.set_generic(FontFamily::SansSerif, assigned).unwrap();
            assert_eq!(system.primary_font(FontFamily::SansSerif), Some(face));
            let faces = shaped_faces(&mut system, "Hello", FontFamily::SansSerif);
            assert!(!faces.is_empty());
            assert!(faces.iter().all(|f| *f == face), "{faces:?} != {face:?}");
            let report = system
                .layout_text("Hello", &TextStyle::new(16.0), &[])
                .unwrap()
                .glyph_report();
            assert_eq!((report.missing, report.fallback), (0, 0));
        }
        // `FontFamily::Font(id)` cũng ghim đúng face, không chỉ theo tên họ.
        let faces = shaped_faces(&mut system, "Hello", FontFamily::Font(bold));
        assert!(faces.iter().all(|f| *f == bold_face));
        let faces = shaped_faces(&mut system, "Hello", FontFamily::Font(regular));
        assert!(faces.iter().all(|f| *f == regular_face));
    }

    /// Một face mang hai tên họ: tra bằng tên nào cũng ra cùng `FontId`, và `font_by_name` khớp cả hai.
    #[test]
    fn one_face_with_two_family_names_is_found_by_either_name() {
        let mut system = fake_system(&[BEVIETNAM]);
        let mut info = system
            .fonts
            .db()
            .faces()
            .find(|f| f.families.iter().any(|(n, _)| n == BEVIETNAM_FAMILY))
            .unwrap()
            .clone();
        let language = info.families[0].1;
        info.families = vec![
            ("Macon Alias One".to_owned(), language),
            ("Macon Alias Two".to_owned(), language),
        ];
        system.fonts.db_mut().push_face_info(info);

        assert_eq!(system.font_by_name("Macon Alias Two"), None, "chưa xin id");
        let first = system.system_font("Macon Alias One").unwrap();
        let second = system.system_font("Macon Alias Two").unwrap();
        assert_eq!(first, second);
        assert_eq!(system.loaded.len(), 1);
        assert_eq!(system.font_by_name("Macon Alias One"), Some(first));
        assert_eq!(system.font_by_name("Macon Alias Two"), Some(first));
        assert_eq!(system.font_by_name("Macon Alias Three"), None);
        // Gọi lại không nhân đôi tên.
        system.system_font("Macon Alias Two").unwrap();
        assert_eq!(system.loaded[0].aliases, ["Macon Alias Two"]);
    }

    #[test]
    fn system_font_respects_max_fonts_but_returns_existing_ids() {
        let mut system = fake_system(&[BEVIETNAM, MONO]);
        let known = system.system_font(BEVIETNAM_FAMILY).unwrap();
        let face = system.loaded[0].id;
        while system.loaded.len() < MAX_FONTS {
            system.loaded.push(LoadedFont {
                id: face,
                family: BEVIETNAM_FAMILY.into(),
                aliases: Vec::new(),
            });
        }
        assert_eq!(system.system_font("MaconTestMono"), None);
        assert_eq!(system.system_font(BEVIETNAM_FAMILY), Some(known));
        assert!(matches!(
            system.load_font(TEST_PRIMARY.to_vec()),
            Err(Error::Budget(_))
        ));
    }

    /// Đủ `MAX_FONTS`: face đã có id vẫn tra lại được qua một tên họ khác của chính face đó.
    #[test]
    fn system_font_at_max_fonts_finds_a_known_face_by_another_family_name() {
        let mut system = fake_system(&[BEVIETNAM]);
        let mut info = system.fonts.db().faces().next().unwrap().clone();
        let filler_face = info.id;
        let language = info.families[0].1;
        info.families = vec![
            ("Macon Alias One".to_owned(), language),
            ("Macon Alias Two".to_owned(), language),
        ];
        system.fonts.db_mut().push_face_info(info);
        let known = system.system_font("Macon Alias One").unwrap();
        while system.loaded.len() < MAX_FONTS {
            system.loaded.push(LoadedFont {
                id: filler_face,
                family: "Filler".into(),
                aliases: Vec::new(),
            });
        }
        assert_eq!(system.system_font("Macon Alias Two"), Some(known));
        assert_eq!(system.font_by_name("Macon Alias Two"), Some(known));
        assert_eq!(system.loaded.len(), MAX_FONTS, "không cấp thêm FontId nào");
    }

    /// Hai face trùng họ, weight, kiểu và độ giãn: engine không chọn được face theo id, nên báo cáo
    /// phải theo face mà `shape_spans` thực sự dùng (không đếm glyph của face đó là dự phòng).
    #[test]
    fn glyph_report_follows_the_face_used_for_shaping_when_two_faces_collide() {
        let mut system = TextSystem::deterministic();
        let first = system.load_font(TEST_PRIMARY.to_vec()).unwrap();
        let second = system.load_font(TEST_PRIMARY.to_vec()).unwrap();
        assert_ne!(
            system.font(first).unwrap().id,
            system.font(second).unwrap().id
        );
        for id in [first, second] {
            let family = FontFamily::Font(id);
            let used = shaped_faces(&mut system, "abc", family);
            assert_eq!(used.len(), 3);
            assert!(used.iter().all(|f| *f == used[0]), "{used:?}");
            assert_eq!(system.primary_font(family), Some(used[0]));
            let report = system
                .validate("abc", &TextStyle::new(16.0).with_family(family))
                .unwrap();
            assert_eq!((report.missing, report.fallback), (0, 0), "{id:?}");
        }
    }

    #[test]
    fn is_monospace_reports_the_face_flag_and_rejects_foreign_ids() {
        let mut system = fake_system(&[BEVIETNAM, MONO]);
        let proportional = system.system_font(BEVIETNAM_FAMILY).unwrap();
        let mono = system.system_font("MaconTestMono").unwrap();
        assert_eq!(system.is_monospace(proportional), Some(false));
        assert_eq!(system.is_monospace(mono), Some(true));
        let other = TextSystem::with_font_data(MONO.to_vec()).unwrap();
        let foreign = other.font_by_name("MaconTestMono").unwrap();
        assert_eq!(system.is_monospace(foreign), None);
    }

    #[test]
    fn loaded_mono_font_measures_every_ascii_glyph_the_same() {
        let mut system = TextSystem::with_font_data(MONO.to_vec()).unwrap();
        let id = system.font_by_name("MaconTestMono").unwrap();
        assert_eq!(system.is_monospace(id), Some(true));
        let style = TextStyle::new(20.0).with_family(FontFamily::Monospace);
        let narrow = system.measure("iiii", &style);
        let wide = system.measure("MMMM", &style);
        assert_eq!(narrow, wide);
        // 4 ký tự x 600/1000 em x 20 dp.
        assert!((narrow.width - 48.0).abs() < 0.5, "{}", narrow.width);
        let report = system.validate("Hello, world! 0123", &style).unwrap();
        assert_eq!((report.missing, report.fallback), (0, 0));
    }
}
