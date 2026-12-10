//! P1.1: instance blit của viewport phải nằm trong ngân sách GPU và CPU, được dành chỗ TRƯỚC khi vẽ
//! viewport con.

mod common;

use macon_engine::display_list::{DisplayList, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::{Error, ResourceBudget};

/// Byte của atlas glyph R8 2048x2048 (luôn được giữ).
const ATLAS: u64 = 2048 * 2048;
const BLIT: u64 = 64;

fn viewport_at(x: f32, w: f32, h: f32, background: Color) -> ViewportPrimitive {
    ViewportPrimitive::new(
        Rect::new(Point::new(x, 0.0), Size::new(w, h)),
        background,
        DisplayList::new(),
    )
}

fn one_viewport() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_viewport(viewport_at(0.0, 16.0, 16.0, Color::BLACK));
    list
}

fn render_with(gpu: u64, cpu: u64) -> Result<(), Error> {
    let Some(mut r) = common::renderer(true) else {
        return Ok(());
    };
    r.set_budget(ResourceBudget {
        max_gpu_bytes: gpu,
        max_cpu_bytes: cpu,
    });
    r.render(
        &one_viewport(),
        Size::new(8.0, 8.0),
        1.0,
        Color::BLACK,
        None,
    )
    .map(|_| ())
}

// Đích 8x8: 256 B ảnh (CPU) + 256 B đích + 2048 B đọc về (8 hàng x 256 B đã đệm) (GPU).
// Viewport 16x16: 1024 B texture. Blit: 64 B (CPU và GPU).
const EXACT_GPU: u64 = 256 + 2048 + ATLAS + 16 * 16 * 4 + BLIT;
const EXACT_CPU: u64 = 256 + BLIT;
const HUGE: u64 = 1 << 40;

#[test]
fn viewport_blit_instance_exact_gpu_budget_fits() {
    let _wd = common::watchdog!();
    assert_eq!(render_with(EXACT_GPU, HUGE), Ok(()));
}

#[test]
fn viewport_blit_instance_gpu_budget_minus_one_byte_is_an_error() {
    let _wd = common::watchdog!();
    if common::renderer(true).is_none() {
        return;
    }
    let result = render_with(EXACT_GPU - 1, HUGE);
    assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
}

#[test]
fn viewport_blit_instance_exact_cpu_budget_fits() {
    let _wd = common::watchdog!();
    assert_eq!(render_with(HUGE, EXACT_CPU), Ok(()));
}

#[test]
fn viewport_blit_instance_cpu_only_overflow_is_an_error() {
    let _wd = common::watchdog!();
    if common::renderer(true).is_none() {
        return;
    }
    // GPU rộng rãi; chỉ CPU thiếu đúng 1 byte.
    let result = render_with(HUGE, EXACT_CPU - 1);
    assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
}
