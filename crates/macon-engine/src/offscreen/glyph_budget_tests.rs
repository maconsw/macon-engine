//! Glyph màu bị từ chối vì atlas màu không vừa ngân sách: hỏi ngân sách trước khi rasterize lại, và quên khoá đúng
//! lúc (issue #396).

use super::*;
use crate::display_list::TextPrimitive;
use crate::geometry::Point;
use crate::resource::ResourceBudget;
use crate::text::TextStyle;

const COLR_V1: &[u8] = include_bytes!("../../tests/fonts/MaconTestColrV1Paint.ttf");
const LATIN: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
const MIB: u64 = 1 << 20;
/// Atlas mặt nạ (4 MiB) và đích thì vừa, thêm atlas màu (4 MiB) thì không.
const TIGHT: ResourceBudget = ResourceBudget::new(5 * MIB, 64 * MIB);

fn renderer() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true)) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// Vẽ `text`; trả kết quả và số lần rasterize của lượt này.
fn draw(
    r: &mut OffscreenRenderer,
    system: &mut TextSystem,
    text: &str,
) -> (Result<Image, Error>, u64) {
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        text,
        Color::BLACK,
        TextStyle::new(24.0),
    ));
    let before = system.rasterized;
    let result = r.render(
        &list,
        Size::new(128.0, 48.0),
        1.0,
        Color::rgb(1.0, 1.0, 1.0),
        Some(system),
    );
    (result, system.rasterized - before)
}

fn refused(result: &Result<Image, Error>) -> bool {
    matches!(result, Err(Error::Budget(_)))
}

#[test]
fn a_refused_colour_glyph_is_not_rasterized_again_until_the_budget_grows() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut system = TextSystem::with_font_data(COLR_V1.to_vec()).unwrap();
    r.set_budget(TIGHT);
    let text = "\u{E000}\u{E001}\u{E000}";
    let (first, count) = draw(&mut r, &mut system, text);
    assert!(refused(&first), "{first:?}");
    assert_eq!(count, 2, "hai glyph khác nhau, mỗi glyph một lần");
    for frame in 1..4 {
        let (again, count) = draw(&mut r, &mut system, text);
        assert!(refused(&again), "{again:?}");
        assert_eq!(
            count, 0,
            "khung {frame}: đã biết là glyph màu, không vẽ lại"
        );
    }
    let d = r.resource_stats().diagnostics;
    assert_eq!(
        (d.glyphs_dropped, d.over_budget, d.glyphs_unsupported),
        (12, 12, 0),
        "mỗi lần bị bỏ đều đếm"
    );

    r.set_budget(ResourceBudget::default());
    let (drawn, count) = draw(&mut r, &mut system, text);
    assert_eq!(count, 2);
    let image = drawn.unwrap();
    assert!(
        image.rgba.as_chunks::<4>().0.iter().any(|p| p[1] < 100),
        "nới ngân sách thì vẽ được ngay"
    );
    assert_eq!(draw(&mut r, &mut system, text).1, 0, "đã nằm trong atlas");
}

#[test]
fn refused_colour_glyphs_are_forgotten_with_the_atlas_and_with_the_fonts() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    let mut system = TextSystem::with_font_data(COLR_V1.to_vec()).unwrap();
    r.set_budget(TIGHT);
    let text = "\u{E000}";
    assert_eq!(draw(&mut r, &mut system, text).1, 1);
    assert_eq!(draw(&mut r, &mut system, text).1, 0);
    r.gpu.distrust_frame_resources();
    assert_eq!(draw(&mut r, &mut system, text).1, 1, "atlas bị dọn");
    assert_eq!(draw(&mut r, &mut system, text).1, 0);
    system.load_font(LATIN.to_vec()).unwrap();
    assert_eq!(draw(&mut r, &mut system, text).1, 1, "bộ font đổi");
    assert_eq!(draw(&mut r, &mut system, text).1, 0);
}

/// `TextSystem` khác có thể cấp cùng khoá cho một glyph khác: chữ thường không được bị coi là glyph màu bị từ chối.
#[test]
fn a_refusal_does_not_carry_over_to_another_text_system() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else { return };
    r.set_budget(TIGHT);
    let mut colour = TextSystem::with_font_data(COLR_V1.to_vec()).unwrap();
    // Mọi glyph màu của font: phủ các chỉ số glyph đầu của font Latin.
    let all: String = ('\u{E000}'..='\u{E00A}').collect();
    assert!(refused(&draw(&mut r, &mut colour, &all).0));
    let mut latin = TextSystem::with_font_data(LATIN.to_vec()).unwrap();
    let letters: String = ('A'..='K').collect();
    let (result, _) = draw(&mut r, &mut latin, &letters);
    assert!(result.is_ok(), "{result:?}");
}
