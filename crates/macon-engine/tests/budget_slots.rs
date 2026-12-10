//! P1.2: chỉ số slot của pool viewport phải ổn định suốt khung kể cả khi pool bị ép giải phóng texture
//! rảnh bằng `ResourceBudget`.

mod common;

use macon_engine::ResourceBudget;
use macon_engine::display_list::{DisplayList, ViewportPrimitive};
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
    r.set_budget(ResourceBudget {
        max_gpu_bytes: 16384 + ATLAS + most_in_use + 5 * BLIT,
        max_cpu_bytes: HUGE,
    });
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
