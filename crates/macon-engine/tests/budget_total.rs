//! P1.3 (vòng 5): ngân sách TỔNG qua nhiều lớp trong một khung (viewport + rect + glyph + đích).

use macon_engine::display_list::{DisplayList, RectPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::{Error, ResourceBudget};

const MIB: u64 = 1 << 20;

/// Bỏ qua vì thiếu GPU; với `MACON_REQUIRE_GPU` (CI) thì là lỗi, tránh xanh giả.
fn skip(reason: &str) {
    assert!(
        std::env::var_os("MACON_REQUIRE_GPU").is_none(),
        "MACON_REQUIRE_GPU set but test would be skipped: {reason}"
    );
    eprintln!("SKIPPED: {reason}");
}

fn renderer() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(OffscreenConfig {
        prefer_software: true,
    }) {
        Ok(r) => Some(r),
        Err(Error::NoAdapter(reason)) => {
            skip(&format!("no GPU adapter ({reason})"));
            None
        }
        Err(other) => panic!("unexpected error: {other}"),
    }
}

fn rects(n: usize) -> DisplayList {
    let mut list = DisplayList::new();
    let cell = Rect::new(Point::new(0.0, 0.0), Size::new(2.0, 2.0));
    for _ in 0..n {
        list.push_rect(RectPrimitive::new(cell, Color::WHITE));
    }
    list
}

fn viewport(w: f32, h: f32, content: DisplayList) -> ViewportPrimitive {
    ViewportPrimitive::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(w, h)),
        Color::BLACK,
        content,
    )
}

fn budget(gpu_mib: u64, cpu_mib: u64) -> ResourceBudget {
    ResourceBudget {
        max_gpu_bytes: gpu_mib * MIB,
        max_cpu_bytes: cpu_mib * MIB,
    }
}

const TARGET: Size = Size::new(64.0, 64.0);

/// Hai viewport 1024x1024 (4 MiB mỗi cái), rect đứng TRƯỚC viewport trong list: lúc dựng rect chưa có
/// texture viewport, nhưng lúc cấp phát cả hai cùng tồn tại.
fn rects_then_viewports(rect_count: usize) -> DisplayList {
    let mut list = rects(rect_count);
    list.push_viewport(viewport(1024.0, 1024.0, DisplayList::new()));
    list.push_viewport(viewport(1000.0, 1000.0, DisplayList::new()));
    list
}

#[test]
fn rects_plus_viewport_textures_over_total_gpu_budget_is_an_error() {
    let Some(mut r) = renderer() else { return };
    // GPU 20 MiB: atlas 4 + 2 viewport ~8 + đích/readback ~0,03 => còn ~8 MiB cho instance.
    r.set_budget(budget(20, 512));
    // Riêng rect: 140.000 x 64 B = 8,5 MiB (< 16 MiB còn lại khi không có viewport) nhưng cộng với 8 MiB viewport thì vượt.
    let alone = r.render(&rects(140_000), TARGET, 1.0, Color::BLACK, None);
    assert!(
        alone.is_ok(),
        "riêng rect phải vừa: {:?}",
        alone.map(|_| ())
    );
    let total = r.render(
        &rects_then_viewports(140_000),
        TARGET,
        1.0,
        Color::BLACK,
        None,
    );
    assert!(
        matches!(total, Err(Error::Budget(_))),
        "tổng vượt ngân sách GPU phải là Err(Budget): {:?}",
        total.map(|_| ())
    );
}

#[test]
fn total_just_under_budget_is_ok() {
    let Some(mut r) = renderer() else { return };
    r.set_budget(budget(20, 512));
    // 60.000 rect = 3,7 MiB: tổng ~ 4 + 8 + 3,7 = 15,7 MiB < 20 MiB.
    let result = r.render(
        &rects_then_viewports(60_000),
        TARGET,
        1.0,
        Color::BLACK,
        None,
    );
    assert!(result.is_ok(), "{:?}", result.map(|_| ()));
}

#[test]
fn outer_layer_instances_count_while_a_nested_viewport_builds_its_own() {
    let Some(mut r) = renderer() else { return };
    // CPU 10 MiB: mỗi lớp 100.000 rect = 6,1 MiB vừa riêng, nhưng lớp ngoài còn giữ bản sao instance
    // khi lớp trong dựng: tổng 12,2 MiB > 10 MiB.
    r.set_budget(budget(512, 10));
    let alone = r.render(&rects(100_000), TARGET, 1.0, Color::BLACK, None);
    assert!(alone.is_ok(), "{:?}", alone.map(|_| ()));
    let mut outer = rects(100_000);
    outer.push_viewport(viewport(32.0, 32.0, rects(100_000)));
    let total = r.render(&outer, TARGET, 1.0, Color::BLACK, None);
    assert!(
        matches!(total, Err(Error::Budget(_))),
        "{:?}",
        total.map(|_| ())
    );
}
