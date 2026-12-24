//! P1.2: chỉ số slot của pool viewport phải ổn định suốt khung kể cả khi pool bị ép giải phóng texture
//! rảnh bằng `ResourceBudget`. Viewport không nhìn thấy không chiếm slot hay ngân sách (issue #239).

mod common;

use macon_engine::ResourceBudget;
use macon_engine::display_list::{ClipGroup, ClipShape, DisplayList, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};

/// Byte của atlas glyph R8 2048x2048 (luôn được giữ).
const ATLAS: u64 = 2048 * 2048;
const BLIT: u64 = 64;
const HUGE: u64 = 1 << 40;

fn viewport_at(x: f32, w: f32, h: f32, background: Color) -> ViewportPrimitive {
    ViewportPrimitive::new(
        Rect::new(Point::new(x, 0.0), Size::new(w, h)),
        background,
        DisplayList::new(),
    )
}

const RED: Color = Color::rgb(1.0, 0.0, 0.0);
const BLUE: Color = Color::rgb(0.0, 0.0, 1.0);

/// Nhiều khung với hai viewport (đỏ rồi xanh), cỡ đổi theo khung, và ngân sách vừa đủ cho hai viewport
/// đang dùng nhưng KHÔNG đủ khi còn texture rảnh của khung trước. Viewport đầu đã giữ slot khi viewport
/// sau buộc pool giải phóng texture rảnh (nằm ở chỉ số thấp hơn): chỉ số slot lệch sẽ vẽ nhầm texture
/// hoặc panic.
#[test]
fn viewport_slots_stay_valid_when_the_pool_evicts_idle_textures_mid_frame() {
    let _wd = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let target = Size::new(64.0, 32.0);
    // Đích 64x32: 8192 B đích + 8192 B đọc về (32 hàng x 256 B) = 16384 B GPU.
    let most_in_use = 28 * 28 * 4 + 24 * 24 * 4;
    r.set_budget(ResourceBudget::new(
        16384 + ATLAS + most_in_use + 5 * BLIT,
        HUGE,
    ));
    // Khung khởi động: một texture 20x20 sẽ thành "rảnh" ở khung sau, nằm ở chỉ số 0.
    let mut warm = DisplayList::new();
    warm.push_viewport(viewport_at(0.0, 20.0, 20.0, Color::BLACK));
    r.render(&warm, target, 1.0, Color::BLACK, None)
        .expect("warm");
    for frame in 0..9u32 {
        let (red_size, blue_size) = (28.0 - (frame % 3) as f32, 24.0 - (frame % 3) as f32);
        let mut list = DisplayList::new();
        list.push_viewport(viewport_at(0.0, red_size, red_size, RED));
        list.push_viewport(viewport_at(30.0, blue_size, blue_size, BLUE));
        let image = r
            .render(&list, target, 1.0, Color::BLACK, None)
            .unwrap_or_else(|e| panic!("khung {frame}: {e}"));
        assert_eq!(
            &image.pixel(5, 5)[..3],
            &[255, 0, 0],
            "khung {frame}: viewport đỏ vẽ sai texture"
        );
        assert_eq!(
            &image.pixel(40, 5)[..3],
            &[0, 0, 255],
            "khung {frame}: viewport xanh vẽ sai texture"
        );
    }
}

/// Ngân sách của đích 64x32, atlas và đúng MỘT texture viewport 28x28.
fn room_for_one_viewport() -> ResourceBudget {
    ResourceBudget::new(16384 + ATLAS + 28 * 28 * 4 + 5 * BLIT, HUGE)
}

/// Vẽ viewport đỏ 28x28 bị che (`hidden`) rồi viewport xanh 28x28 nhìn thấy, khi ngân sách chỉ đủ một: viewport xanh phải
/// được vẽ, và không texture nào được tạo cho viewport đỏ.
fn assert_hidden_viewport_is_free(case: &str, hidden: DisplayList) {
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    r.set_budget(room_for_one_viewport());
    let mut list = hidden;
    list.push_viewport(viewport_at(30.0, 28.0, 28.0, BLUE));
    let image = r
        .render(&list, Size::new(64.0, 32.0), 1.0, Color::BLACK, None)
        .unwrap_or_else(|e| panic!("{case}: {e}"));
    assert_eq!(&image.pixel(40, 5)[..3], &[0, 0, 255], "{case}");
    let stats = r.resource_stats();
    assert_eq!(stats.viewport_textures_created, 1, "{case}");
    assert_eq!(stats.diagnostics.viewports_skipped, 0, "{case}");
    assert_eq!(stats.diagnostics.over_budget, 0, "{case}");
}

/// Issue #239: viewport ngoài đích, kể cả khi chỉ chạm mép đích.
#[test]
fn viewport_outside_the_target_takes_no_texture_or_budget() {
    let _wd = common::watchdog!();
    for x in [-500.0, -28.0, 64.0, 500.0] {
        let mut hidden = DisplayList::new();
        hidden.push_viewport(viewport_at(x, 28.0, 28.0, RED));
        assert_hidden_viewport_is_free(&format!("x = {x}"), hidden);
    }
}

/// Issue #239: viewport trong đích nhưng ngoài clip, kể cả khi chỉ chạm mép clip.
#[test]
fn viewport_outside_its_clip_takes_no_texture_or_budget() {
    let _wd = common::watchdog!();
    for x in [10.0, 20.0] {
        let mut content = DisplayList::new();
        content.push_viewport(viewport_at(x, 28.0, 28.0, RED));
        let shape = ClipShape::Rect(Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 32.0)));
        let mut hidden = DisplayList::new();
        hidden.push_clip(ClipGroup::new(shape, content).expect("clip"));
        assert_hidden_viewport_is_free(&format!("clip rộng 10, x = {x}"), hidden);
    }
}

/// Viewport chỉ còn một cột pixel trong đích vẫn được vẽ.
#[test]
fn viewport_with_one_visible_column_is_drawn() {
    let _wd = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    r.set_budget(room_for_one_viewport());
    let mut list = DisplayList::new();
    list.push_viewport(viewport_at(-27.0, 28.0, 28.0, RED));
    let image = r
        .render(&list, Size::new(64.0, 32.0), 1.0, Color::BLACK, None)
        .expect("render");
    assert_eq!(&image.pixel(0, 5)[..3], &[255, 0, 0]);
    assert_eq!(&image.pixel(1, 5)[..3], &[0, 0, 0]);
}

/// Clip chữ nhật (`radius == 0`) hay bo góc, cột `[x, x + width)` cao 32.
fn column(x: f32, width: f32, radius: f32) -> ClipShape {
    let rect = Rect::new(Point::new(x, 0.0), Size::new(width, 32.0));
    if radius == 0.0 {
        ClipShape::Rect(rect)
    } else {
        ClipShape::rounded_rect(rect, radius)
    }
}

/// Viewport đỏ 28x28 tại `x` bên trong chuỗi clip `chain` (ngoài cùng trước).
fn clipped_viewport(chain: &[ClipShape], x: f32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_viewport(viewport_at(x, 28.0, 28.0, RED));
    for shape in chain.iter().rev() {
        let mut outer = DisplayList::new();
        outer.push_clip(ClipGroup::new(shape.clone(), list).expect("clip"));
        list = outer;
    }
    list
}

/// Viewport ngoài MỘT trong hai clip lồng nhau (ngoài hay trong), hoặc dưới hai clip rời nhau, không chiếm gì.
#[test]
fn viewport_outside_nested_clips_takes_no_texture_or_budget() {
    let _wd = common::watchdog!();
    for (case, chain, x) in [
        (
            "ngoài clip trong",
            [column(0.0, 40.0, 0.0), column(0.0, 10.0, 0.0)],
            10.0,
        ),
        (
            "ngoài clip ngoài",
            [column(0.0, 10.0, 0.0), column(0.0, 40.0, 0.0)],
            12.0,
        ),
        (
            "hai clip rời nhau",
            [column(0.0, 10.0, 0.0), column(20.0, 20.0, 0.0)],
            0.0,
        ),
    ] {
        assert_hidden_viewport_is_free(case, clipped_viewport(&chain, x));
    }
}

/// Viewport ngoài hộp ngoài của clip bo góc, kể cả khi clip đó lồng với clip chữ nhật, không chiếm gì.
#[test]
fn viewport_outside_a_rounded_clip_takes_no_texture_or_budget() {
    let _wd = common::watchdog!();
    for x in [10.0, 20.0] {
        let case = format!("clip bo góc, x = {x}");
        assert_hidden_viewport_is_free(&case, clipped_viewport(&[column(0.0, 10.0, 4.0)], x));
    }
    for (case, chain) in [
        (
            "bo góc trong chữ nhật",
            [column(0.0, 40.0, 0.0), column(0.0, 10.0, 4.0)],
        ),
        (
            "chữ nhật trong bo góc",
            [column(0.0, 10.0, 4.0), column(0.0, 40.0, 0.0)],
        ),
    ] {
        assert_hidden_viewport_is_free(case, clipped_viewport(&chain, 12.0));
    }
}
