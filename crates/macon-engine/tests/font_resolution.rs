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
    TextStyle::new(16.0).family(FontFamily::Font(id))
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
    let foreign_style = TextStyle::new(16.0).family(FontFamily::Font(foreign));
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
            a.measure("abc", &TextStyle::new(16.0).family(family)),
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
    let serif = TextStyle::new(16.0).family(FontFamily::Serif);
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
    let bad = TextStyle::new(f32::NAN).family(FontFamily::Font(p));
    assert_eq!(f.system.validate("abc", &bad), Ok(GlyphReport::default()));
}
