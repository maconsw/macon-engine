//! E6a.1: nạp font từ bộ nhớ, `FontId`, cấu hình dự phòng, chế độ Strict/Fallback, cấu hình xác định.
//! Dùng ba font thử dẫn xuất từ Be Vietnam Pro (xem `tests/fonts/README.md`): Primary phủ `a-m A-M`,
//! Fallback One phủ `n-z N-Z`, Fallback Two phủ `x y z X Y Z`. Không cần GPU hay font hệ thống.

use macon_engine::Error;
use macon_engine::text::{
    FontConfig, FontFamily, FontId, FontMode, GlyphReport, TextStyle, TextSystem,
};

const PRIMARY: &[u8] = include_bytes!("fonts/MaconTestPrimary.ttf");
const ONE: &[u8] = include_bytes!("fonts/MaconTestFallbackOne.ttf");
const TWO: &[u8] = include_bytes!("fonts/MaconTestFallbackTwo.ttf");

struct Fonts {
    system: TextSystem,
    primary: FontId,
    one: FontId,
    two: FontId,
}

fn fonts() -> Fonts {
    let mut system = TextSystem::deterministic();
    let primary = system.load_font(PRIMARY.to_vec()).unwrap();
    let one = system.load_font(ONE.to_vec()).unwrap();
    let two = system.load_font(TWO.to_vec()).unwrap();
    Fonts {
        system,
        primary,
        one,
        two,
    }
}

fn style(id: FontId) -> TextStyle {
    TextStyle::new(16.0).with_family(FontFamily::Font(id))
}

fn report(f: &mut Fonts, text: &str, id: FontId) -> GlyphReport {
    f.system.validate(text, &style(id)).unwrap()
}

#[test]
fn ids_and_styles_stay_copy() {
    fn copy<T: Copy>() {}
    copy::<FontId>();
    copy::<FontFamily>();
    copy::<TextStyle>();
}

#[test]
fn garbage_font_is_rejected_and_system_is_unchanged() {
    let mut system = TextSystem::deterministic();
    assert!(matches!(system.load_font(vec![0; 64]), Err(Error::Font(_))));
    assert!(matches!(system.load_font(Vec::new()), Err(Error::Font(_))));
    // Vẫn nạp được font hợp lệ sau đó và nó là font đầu tiên (id 0 → generic mặc định).
    let id = system.load_font(PRIMARY.to_vec()).unwrap();
    assert_eq!(system.font_by_name("Macon Test Primary"), Some(id));
}

#[test]
fn font_by_name_finds_loaded_fonts_only() {
    let f = fonts();
    assert_eq!(f.system.font_by_name("Macon Test Primary"), Some(f.primary));
    assert_eq!(
        f.system.font_by_name("Macon Test Fallback One"),
        Some(f.one)
    );
    assert_eq!(
        f.system.font_by_name("Macon Test Fallback Two"),
        Some(f.two)
    );
    assert_eq!(f.system.font_by_name("Arial"), None);
}

#[test]
fn covered_text_has_no_missing_or_fallback_glyphs() {
    let mut f = fonts();
    let p = f.primary;
    assert_eq!(
        report(&mut f, "abc", p),
        GlyphReport {
            glyphs: 3,
            missing: 0,
            fallback: 0
        }
    );
}

#[test]
fn uncovered_glyphs_are_counted_missing_not_dropped() {
    let mut f = fonts();
    let p = f.primary;
    // Không font nạp nào phủ chữ Cyrillic: báo thiếu, vẫn dàn (placeholder `.notdef`), có bề rộng.
    let r = report(&mut f, "a\u{416}\u{416}\u{416}", p);
    assert_eq!(r.glyphs, 4);
    assert_eq!(r.missing, 3, "{r:?}");
    assert!(f.system.measure("a\u{416}", &style(p)).width > 0.0);
}

#[test]
fn loaded_fonts_outside_the_list_are_last_resort_and_still_counted_as_fallback() {
    // Giới hạn của cosmic-text: mọi font đã nạp là ứng viên cuối cùng sau danh sách của app. Chúng
    // được báo là `fallback` (không phải `missing`), nên Strict vẫn từ chối.
    let mut f = fonts();
    let p = f.primary;
    let r = report(&mut f, "xyz", p);
    assert_eq!((r.missing, r.fallback), (0, 3), "{r:?}");
}

#[test]
fn fallback_list_supplies_missing_glyphs_and_they_are_counted() {
    let mut f = fonts();
    let (p, one) = (f.primary, f.one);
    f.system
        .set_font_config(FontConfig::default().with_fallback(vec![one]))
        .unwrap();
    let r = report(&mut f, "abxyz", p);
    assert_eq!(r.missing, 0, "{r:?}");
    assert_eq!(r.fallback, 3, "{r:?}");
}

#[test]
fn requested_font_wins_over_the_fallback_list() {
    let mut f = fonts();
    let (one, two) = (f.one, f.two);
    f.system
        .set_font_config(FontConfig::default().with_fallback(vec![one]))
        .unwrap();
    // "xyz" có trong cả Two (yêu cầu) và One (dự phòng): dùng Two, không tính là dự phòng.
    let r = report(&mut f, "xyz", two);
    assert_eq!(r.fallback, 0, "{r:?}");
    assert_eq!(r.missing, 0, "{r:?}");
}

#[test]
fn strict_rejects_missing_and_fallback_glyphs() {
    let mut f = fonts();
    let (p, one) = (f.primary, f.one);
    f.system
        .set_font_config(FontConfig::default().with_mode(FontMode::Strict))
        .unwrap();
    assert!(f.system.validate("abc", &style(p)).is_ok());
    assert!(matches!(
        f.system.validate("axyz", &style(p)),
        Err(Error::Font(_))
    ));
    // Có danh sách dự phòng nhưng Strict vẫn không chấp nhận glyph lấy từ font khác.
    f.system
        .set_font_config(
            FontConfig::default()
                .with_fallback(vec![one])
                .with_mode(FontMode::Strict),
        )
        .unwrap();
    assert!(matches!(
        f.system.validate("abxyz", &style(p)),
        Err(Error::Font(_))
    ));
}

#[test]
fn unknown_font_id_is_an_error_in_strict_and_safe_in_fallback_mode() {
    let mut other = TextSystem::deterministic();
    other.load_font(PRIMARY.to_vec()).unwrap();
    other.load_font(ONE.to_vec()).unwrap();
    let foreign = other.load_font(TWO.to_vec()).unwrap(); // id 2
    let mut system = TextSystem::with_font_data(PRIMARY.to_vec()).unwrap(); // chỉ id 0
    let foreign_style = TextStyle::new(16.0).with_family(FontFamily::Font(foreign));
    // Fallback: không panic, dùng generic.
    assert!(system.validate("abc", &foreign_style).is_ok());
    assert!(system.measure("abc", &foreign_style).width > 0.0);
    system
        .set_font_config(FontConfig::default().with_mode(FontMode::Strict))
        .unwrap();
    assert!(matches!(
        system.validate("abc", &foreign_style),
        Err(Error::Font(_))
    ));
    assert!(system.set_generic(FontFamily::Serif, foreign).is_err());
}

#[test]
fn bad_config_is_rejected_and_old_config_kept() {
    let mut other = TextSystem::deterministic();
    other.load_font(PRIMARY.to_vec()).unwrap();
    other.load_font(ONE.to_vec()).unwrap();
    let foreign = other.load_font(TWO.to_vec()).unwrap();
    let mut system = TextSystem::with_font_data(PRIMARY.to_vec()).unwrap();
    let before = system.font_config().clone();
    let result = system.set_font_config(FontConfig::default().with_fallback(vec![foreign]));
    assert!(matches!(result, Err(Error::Font(_))));
    assert_eq!(system.font_config(), &before);
}

#[test]
fn deterministic_system_ignores_machine_fonts_and_generics_map_to_loaded_font() {
    // Không có font hệ thống nào được nạp: mọi họ generic phải rơi vào font đã nạp, nên đo như nhau.
    let mut a = TextSystem::with_font_data(PRIMARY.to_vec()).unwrap();
    let mut b = TextSystem::with_font_data(PRIMARY.to_vec()).unwrap();
    let sans = a.measure("abc", &TextStyle::new(16.0));
    for family in [FontFamily::Serif, FontFamily::Monospace] {
        assert_eq!(
            a.measure("abc", &TextStyle::new(16.0).with_family(family)),
            sans,
            "{family:?}"
        );
    }
    assert_eq!(b.measure("abc", &TextStyle::new(16.0)), sans);
    assert!(sans.width > 0.0);
}

#[test]
fn set_generic_reassigns_a_family_and_rejects_bad_input() {
    let mut f = fonts();
    let (p, one) = (f.primary, f.one);
    // Serif mặc định = Primary (font nạp đầu): "n" phải lấy từ font khác (dự phòng). Gán Serif = One
    // thì "n" đến thẳng từ font yêu cầu.
    let serif = TextStyle::new(16.0).with_family(FontFamily::Serif);
    assert_eq!(f.system.validate("n", &serif).unwrap().fallback, 1);
    f.system.set_generic(FontFamily::Serif, one).unwrap();
    let r = f.system.validate("n", &serif).unwrap();
    assert_eq!((r.missing, r.fallback), (0, 0), "{r:?}");
    assert!(f.system.set_generic(FontFamily::Font(p), one).is_err());
}

#[test]
fn invalid_size_validates_to_an_empty_report() {
    let mut f = fonts();
    let p = f.primary;
    let bad = TextStyle::new(f32::NAN).with_family(FontFamily::Font(p));
    assert_eq!(f.system.validate("abc", &bad), Ok(GlyphReport::default()));
}

#[test]
fn font_id_from_another_system_is_rejected_even_when_its_index_exists_here() {
    // Cùng chỉ số 0, khác hệ thống: trước đây bị dùng nhầm làm font 0 của hệ thống này.
    let mut a = TextSystem::with_font_data(PRIMARY.to_vec()).unwrap();
    let b = TextSystem::with_font_data(ONE.to_vec()).unwrap();
    let foreign = b.font_by_name("Macon Test Fallback One").unwrap();
    let own = a.font_by_name("Macon Test Primary").unwrap();
    assert_ne!(foreign, own, "ids of different systems must differ");
    assert!(matches!(
        a.set_generic(FontFamily::Serif, foreign),
        Err(Error::Font(_))
    ));
    let bad = FontConfig::default().with_fallback(vec![foreign]);
    assert!(matches!(a.set_font_config(bad), Err(Error::Font(_))));
    a.set_font_config(FontConfig::default().with_mode(FontMode::Strict))
        .unwrap();
    // "a" có trong font của A: nếu id lạ bị dùng nhầm thành font 0 thì Strict sẽ cho qua.
    let st = TextStyle::new(16.0).with_family(FontFamily::Font(foreign));
    assert!(matches!(a.validate("a", &st), Err(Error::Font(_))));
    // Id của chính hệ thống vẫn dùng được.
    let ok = TextStyle::new(16.0).with_family(FontFamily::Font(own));
    assert_eq!(a.validate("a", &ok).unwrap().glyphs, 1);
}

#[test]
fn foreign_font_id_in_fallback_mode_uses_the_generic_not_the_other_font() {
    let mut a = TextSystem::with_font_data(PRIMARY.to_vec()).unwrap();
    let b = TextSystem::with_font_data(ONE.to_vec()).unwrap();
    let foreign = b.font_by_name("Macon Test Fallback One").unwrap();
    let st = TextStyle::new(16.0).with_family(FontFamily::Font(foreign));
    // Không có font yêu cầu: mọi glyph tính là dự phòng so với "không có font chính", không panic.
    let r = a.validate("a", &st).unwrap();
    assert_eq!((r.glyphs, r.missing), (1, 0));
    assert!(a.measure("a", &st).width > 0.0);
}

#[test]
fn font_count_is_bounded() {
    let mut system = TextSystem::deterministic();
    let mut loaded = 0usize;
    let result = loop {
        match system.load_font(TWO.to_vec()) {
            Ok(_) => loaded += 1,
            Err(e) => break e,
        }
        assert!(loaded <= 2_000, "no limit on loaded fonts");
    };
    assert!(matches!(result, Error::Budget(_)), "{result:?}");
    assert!(loaded >= 256, "limit too small to be useful: {loaded}");
    // Hệ thống vẫn dùng được sau khi chạm trần.
    let id = system.font_by_name("Macon Test Fallback Two").unwrap();
    let st = TextStyle::new(16.0).with_family(FontFamily::Font(id));
    assert_eq!(system.validate("x", &st).unwrap().glyphs, 1);
}

#[test]
fn system_without_fonts_never_panics() {
    let mut system = TextSystem::deterministic();
    let st = TextStyle::new(16.0);
    for mode in [FontMode::Fallback, FontMode::Strict] {
        system
            .set_font_config(FontConfig::default().with_mode(mode))
            .unwrap();
        assert!(
            matches!(system.validate("abc", &st), Err(Error::Font(_))),
            "{mode:?}"
        );
        let m = system.measure("abc", &st);
        assert_eq!(m.width, 0.0);
    }
}

/// Bảng hợp đồng Strict/Fallback: mỗi tình huống × mỗi chế độ trả gì và `GlyphReport` nói gì.
/// Font: Primary phủ `a-m A-M`, One phủ `n-z N-Z`, Two phủ `x y z`; fallback = [One].
#[test]
fn strict_and_fallback_contract_table() {
    let other = TextSystem::with_font_data(ONE.to_vec()).unwrap();
    let foreign = other.font_by_name("Macon Test Fallback One").unwrap();
    // (tên, family, text) → (Fallback: báo cáo glyphs/missing/fallback, hoặc None nếu Err; Strict: tương tự)
    type Case = (
        &'static str,
        Option<FontId>,
        &'static str,
        Option<(usize, usize, usize)>,
        Option<(usize, usize, usize)>,
    );
    let mut f = fonts();
    let table: Vec<Case> = vec![
        // Glyph có trong font yêu cầu.
        (
            "covered",
            Some(f.primary),
            "abc",
            Some((3, 0, 0)),
            Some((3, 0, 0)),
        ),
        // Glyph chỉ có trong font dự phòng của app: Fallback đếm, Strict lỗi.
        (
            "from fallback",
            Some(f.primary),
            "an",
            Some((2, 0, 1)),
            None,
        ),
        // Glyph không có ở đâu: Fallback đếm missing (vẽ .notdef), Strict lỗi.
        ("missing", Some(f.primary), "a1", Some((2, 1, 0)), None),
        // FontId của hệ thống khác: Fallback dùng họ generic, Strict lỗi.
        ("foreign id", None, "abc", Some((3, 0, 0)), None),
    ];
    for (name, id, text, want_fallback, want_strict) in table {
        let family = match (name, id) {
            ("foreign id", _) => FontFamily::Font(foreign),
            (_, Some(id)) => FontFamily::Font(id),
            _ => FontFamily::SansSerif,
        };
        let st = TextStyle::new(16.0).with_family(family);
        for (mode, want) in [
            (FontMode::Fallback, want_fallback),
            (FontMode::Strict, want_strict),
        ] {
            f.system
                .set_font_config(
                    FontConfig::default()
                        .with_fallback(vec![f.one])
                        .with_mode(mode),
                )
                .unwrap();
            let got = f.system.validate(text, &st);
            match (got, want) {
                (Ok(r), Some((g, m, fb))) => {
                    assert_eq!(
                        (r.glyphs, r.missing, r.fallback),
                        (g, m, fb),
                        "{name} {mode:?}"
                    );
                }
                (Err(Error::Font(_)), None) => {}
                (got, want) => panic!("{name} {mode:?}: got {got:?}, want {want:?}"),
            }
        }
    }
}

/// Mọi đường vào chữ theo CÙNG một hợp đồng: `validate` và `layout_text` (và `TextLayout::
/// glyph_report`) đồng ý về Ok/Err và số glyph; `measure` không có kênh lỗi nên luôn dàn như chế độ
/// Fallback; caret/hit-test/selection của một layout đã có không phụ thuộc chế độ.
#[test]
fn every_entry_point_follows_the_same_contract() {
    use macon_engine::text::TextLayoutError;
    let other = TextSystem::with_font_data(ONE.to_vec()).unwrap();
    let foreign = other.font_by_name("Macon Test Fallback One").unwrap();
    let mut f = fonts();
    let cases: Vec<(&str, FontFamily, &str)> = vec![
        ("covered", FontFamily::Font(f.primary), "abc"),
        ("from fallback", FontFamily::Font(f.primary), "an"),
        ("missing", FontFamily::Font(f.primary), "a1"),
        ("foreign id", FontFamily::Font(foreign), "abc"),
    ];
    for (name, family, text) in cases {
        let st = TextStyle::new(16.0).with_family(family);
        for mode in [FontMode::Fallback, FontMode::Strict] {
            f.system
                .set_font_config(
                    FontConfig::default()
                        .with_fallback(vec![f.one])
                        .with_mode(mode),
                )
                .unwrap();
            let validated = f.system.validate(text, &st);
            let laid_out = f.system.layout_text(text, &st, &[]);
            assert_eq!(validated.is_ok(), laid_out.is_ok(), "{name} {mode:?}");
            if let (Ok(v), Ok(l)) = (&validated, &laid_out) {
                // `validate` dàn không span: glyph/thiếu/dự phòng phải khớp layout.
                assert_eq!(*v, l.glyph_report(), "{name} {mode:?}");
            }
            if mode == FontMode::Strict && name != "covered" {
                let err = laid_out.err().unwrap_or_else(|| panic!("{name}: want Err"));
                assert!(
                    matches!(
                        err,
                        TextLayoutError::FontUnavailable | TextLayoutError::StrictGlyphs { .. }
                    ),
                    "{name}: {err:?}"
                );
            }
            // measure: không lỗi, luôn có kích thước (dàn theo Fallback).
            assert!(f.system.measure(text, &st).width > 0.0, "{name} {mode:?}");
        }
    }
    // Layout dựng ở Fallback (có glyph thiếu) vẫn trả caret/chọn dù sau đó chuyển Strict.
    f.system
        .set_font_config(FontConfig::default().with_mode(FontMode::Fallback))
        .unwrap();
    let layout = f.system.layout_text("a1b", &style(f.primary), &[]).unwrap();
    f.system
        .set_font_config(FontConfig::default().with_mode(FontMode::Strict))
        .unwrap();
    assert!(layout.caret_rect(1, Default::default()).is_ok());
    assert!(
        layout
            .hit_test(macon_engine::geometry::Point::new(1.0, 1.0))
            .is_ok()
    );
    assert!(layout.selection_rects(0..3).is_ok());
}

#[test]
fn layout_text_without_fonts_is_an_error_not_a_panic() {
    use macon_engine::text::TextLayoutError;
    let mut system = TextSystem::deterministic();
    for mode in [FontMode::Fallback, FontMode::Strict] {
        system
            .set_font_config(FontConfig::default().with_mode(mode))
            .unwrap();
        assert_eq!(
            system.layout_text("abc", &TextStyle::new(16.0), &[]).err(),
            Some(TextLayoutError::NoFonts)
        );
    }
}

#[test]
fn font_management_errors_do_not_depend_on_the_mode() {
    let other = TextSystem::with_font_data(ONE.to_vec()).unwrap();
    let foreign = other.font_by_name("Macon Test Fallback One").unwrap();
    for mode in [FontMode::Fallback, FontMode::Strict] {
        let mut s = TextSystem::with_font_data(PRIMARY.to_vec()).unwrap();
        s.set_font_config(FontConfig::default().with_mode(mode))
            .unwrap();
        assert!(
            matches!(s.load_font(vec![1, 2, 3]), Err(Error::Font(_))),
            "{mode:?}"
        );
        assert!(
            s.set_generic(FontFamily::Serif, foreign).is_err(),
            "{mode:?}"
        );
        assert!(
            s.set_generic(FontFamily::Font(foreign), foreign).is_err(),
            "{mode:?}"
        );
        let bad = FontConfig::default()
            .with_fallback(vec![foreign])
            .with_mode(mode);
        assert!(s.set_font_config(bad).is_err(), "{mode:?}");
        // Cấu hình cũ giữ nguyên sau lỗi.
        assert_eq!(s.font_config().mode, mode);
    }
}

#[test]
fn font_byte_budget_counts_loaded_fonts_and_refuses_overflow() {
    let mut s = TextSystem::deterministic();
    assert_eq!(s.stats().font_bytes, 0);
    assert_eq!(s.stats().system_font_bytes, 0);
    let total = (PRIMARY.len() + ONE.len()) as u64;
    s.set_font_byte_budget(total).unwrap();
    s.load_font(PRIMARY.to_vec()).unwrap();
    // Font hỏng không tính vào ngân sách.
    assert!(s.load_font(vec![0; 1000]).is_err());
    assert_eq!(s.stats().font_bytes, PRIMARY.len() as u64);
    s.load_font(ONE.to_vec()).unwrap();
    assert_eq!(s.stats().font_bytes, total);
    // Vượt ngân sách: Error::Budget, hệ thống không đổi và còn dùng được.
    let err = s.load_font(TWO.to_vec()).unwrap_err();
    assert!(matches!(err, Error::Budget(_)), "{err:?}");
    assert_eq!(s.stats().font_bytes, total);
    assert!(s.font_by_name("Macon Test Fallback Two").is_none());
    // Hạ ngân sách dưới mức đang dùng bị từ chối, ngân sách giữ nguyên.
    assert!(matches!(s.set_font_byte_budget(1), Err(Error::Budget(_))));
    assert_eq!(s.font_byte_budget(), total);
    // Nâng ngân sách thì nạp được.
    s.set_font_byte_budget(total + TWO.len() as u64).unwrap();
    s.load_font(TWO.to_vec()).unwrap();
}

#[test]
fn system_fonts_are_reported_not_budgeted() {
    let Ok(s) = TextSystem::new() else {
        assert!(
            std::env::var_os("MACON_REQUIRE_GPU").is_none(),
            "no system fonts"
        );
        return;
    };
    assert!(s.stats().system_font_bytes > 0);
    assert_eq!(s.stats().font_bytes, 0);
}
