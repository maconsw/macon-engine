//! Khung vẽ qua kế hoạch (WP-RT1 b2): kế toán instance khi hoãn encode (3.5), đường lùi của bản phát hành khi
//! `FramePlan::validate` từ chối (3.3 "Sai trong bản phát hành"), và nguồn thời gian của host nối vào pool (3.2
//! "Đồng hồ", P-11).
//!
//! Test đơn vị của crate trên adapter phần mềm, như `submit_tests`. Lỗi kế hoạch được tiêm qua
//! `Gpu::plan_fault` (chỉ test); khi có lỗi tiêm, `draw_frame` không `debug_assert` để đi được đường lùi của bản
//! phát hành trong bản debug.

use std::cell::Cell;

use super::*;
use crate::display_list::{RectPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::PlanFault;
use crate::profile::{DirectReason, RenderPath, SceneTargetState};

const AREA: Size = Size::new(64.0, 32.0);

fn renderer(retained: bool) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(retained);
    match OffscreenRenderer::new(config) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Viewport 12×12 dp ở `x`, nền xanh, `k` hình 2×2 dp bên trong.
fn viewport(x: f32, k: usize, fill: Color) -> ViewportPrimitive {
    let mut content = DisplayList::new();
    for i in 0..k {
        content.push_rect(RectPrimitive::new(
            rect(1.0 + 2.5 * i as f32, 1.0, 2.0, 2.0),
            fill,
        ));
    }
    ViewportPrimitive::new(rect(x, 2.0, 12.0, 12.0), Color::rgb(0.0, 0.0, 1.0), content)
}

/// Nền xám phủ đích, rồi các viewport của `viewports`.
fn scene(viewports: &[ViewportPrimitive]) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(0.0, 0.0, 64.0, 32.0),
        Color::rgb(0.5, 0.5, 0.5),
    ));
    for v in viewports {
        list.push_viewport(v.clone());
    }
    list
}

fn attempt(
    r: &mut OffscreenRenderer,
    id: u64,
    list: &DisplayList,
    now: &dyn Fn() -> Instant,
) -> (Result<Image, Error>, FrameWork) {
    r.render_attempt(
        id,
        ProfileLevel::Counters,
        list,
        AREA,
        1.0,
        Color::BLACK,
        None,
        now,
    )
}

/// 3.5: byte instance của viewport đã dựng nằm trong `pending_instance` tới khi khung submit, nên viewport sau
/// nhận chỗ trên tổng đó. Phép tính (scale 1, đích 64×32 ⇒ CPU giữ sẵn 8.192 B ảnh trả về; mỗi quad 64 B):
/// hạn CPU = 8.192 + 448. V1 (4 hình, 256 B) vừa như trước. Trước b2, lúc dựng V2 phần sống là blit của V1 và
/// chỗ dành cho blit của V2 (128 B) nên đủ chỗ cho 4 hình (128 + 256 ≤ 448). Từ b2 phần sống còn 256 B của V1
/// (chưa submit): 384 + 64 ≤ 448 cho đúng 1 hình, 3 hình bị bỏ ⇒ lỗi `Budget`.
#[test]
fn viewport_instances_stay_counted_until_the_frame_is_submitted() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    r.set_budget(ResourceBudget::new(1 << 40, 64 * 32 * 4 + 448));
    let red = Color::rgb(1.0, 0.0, 0.0);
    // Không nền xám: lớp chính chỉ có hai lượt ghép viewport (nền là một quad, đổi phép tính).
    let mut list = DisplayList::new();
    list.push_viewport(viewport(2.0, 4, red));
    list.push_viewport(viewport(20.0, 4, red));
    let before = r.resource_stats().diagnostics;
    let (result, _) = attempt(&mut r, 1, &list, &Instant::now);
    let after = r.resource_stats().diagnostics;
    println!(
        "MEASURED rt1 b2 deferred_instances rects_dropped={} over_budget={} result_ok={}",
        after.rects_dropped - before.rects_dropped,
        after.over_budget - before.over_budget,
        result.is_ok()
    );
    assert_eq!(after.rects_dropped - before.rects_dropped, 3);
    assert_eq!(after.over_budget - before.over_budget, 3);
    assert!(
        matches!(result, Err(Error::Budget(_))),
        "{:?}",
        result.as_ref().err()
    );
}

/// 3.3: pass của một viewport bị `validate` từ chối ⇒ bản phát hành bỏ nhóm của nó (pass con và lượt ghép
/// trong lớp cha), đếm `viewports_skipped`, kiểm lại kế hoạch rồi vẽ phần còn lại; không panic. Ảnh bằng ảnh
/// của cùng cảnh không có viewport đó.
#[test]
fn a_rejected_viewport_pass_is_skipped_and_counted() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    let red = Color::rgb(1.0, 0.0, 0.0);
    let green = Color::rgb(0.0, 1.0, 0.0);
    let both = scene(&[viewport(2.0, 2, red), viewport(20.0, 2, green)]);
    let second_only = scene(&[viewport(20.0, 2, green)]);
    let (expected, _) = attempt(&mut r, 1, &second_only, &Instant::now);
    let expected = expected.expect("ảnh không có viewport đầu");
    let (full, _) = attempt(&mut r, 2, &both, &Instant::now);
    assert_ne!(full.expect("ảnh đủ").rgba, expected.rgba, "cảnh phải khác");

    let skipped = r.resource_stats().diagnostics.viewports_skipped;
    let fallbacks = r.gpu.plan_fallbacks;
    r.gpu.plan_fault = Some(PlanFault::FirstViewport);
    let (image, work) = attempt(&mut r, 3, &both, &Instant::now);
    let image = image.expect("khung vẫn ra ảnh");
    assert_eq!(r.gpu.plan_fault, None, "lỗi tiêm dùng một lần");
    assert_eq!(r.gpu.plan_fallbacks, fallbacks + 1);
    assert_eq!(
        r.resource_stats().diagnostics.viewports_skipped,
        skipped + 1
    );
    assert_eq!(work.passes, 2, "lớp chính + viewport còn lại");
    assert!(
        image.rgba == expected.rgba,
        "ảnh phải bằng cảnh không có V1"
    );
}

/// 3.3: pass của lớp chính bị từ chối (có `R`, đường F) ⇒ khung rơi về D, `R` về Cũ, không đếm
/// `viewports_skipped`; ảnh vẫn đúng. Khung sau gieo lại `R` (F).
#[test]
fn a_rejected_root_pass_falls_back_to_direct() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(true) else {
        return;
    };
    // Khung không đổi phải có pass lớp chính để từ chối (C không có; P: `a_refused_partial_plan_draws_every_viewport`).
    r.gpu.path_caps = crate::gpu::PathCaps::default();
    let list = scene(&[viewport(2.0, 2, Color::rgb(1.0, 0.0, 0.0))]);
    let (first, work) = attempt(&mut r, 1, &list, &Instant::now);
    let first = first.expect("khung F");
    assert_eq!(work.render_path, Some(RenderPath::RetainedFull));
    assert_eq!(work.scene_target, SceneTargetState::Valid);

    let skipped = r.resource_stats().diagnostics.viewports_skipped;
    let fallbacks = r.gpu.plan_fallbacks;
    r.gpu.plan_fault = Some(PlanFault::Root);
    let (image, work) = attempt(&mut r, 2, &list, &Instant::now);
    assert!(image.expect("khung D").rgba == first.rgba);
    assert_eq!(work.render_path, Some(RenderPath::Direct));
    assert_eq!(work.direct_reason, Some(DirectReason::Disabled));
    assert_eq!(work.scene_target, SceneTargetState::Stale);
    assert_eq!(r.gpu.plan_fallbacks, fallbacks + 1);
    assert_eq!(r.resource_stats().diagnostics.viewports_skipped, skipped);
    assert_eq!(work.passes, 2);

    let (again, work) = attempt(&mut r, 3, &list, &Instant::now);
    assert!(again.expect("khung F lại").rgba == first.rgba);
    assert_eq!(work.render_path, Some(RenderPath::RetainedFull));
}

/// 3.2, P-11: pool đọc nguồn thời gian của host (tham số `now` của `render_attempt`) đúng một lần cuối khung khi
/// đang giữ target tạm, và không đọc khi không có. Từ b5 (`IdlePolicy::ADR`) ô không dùng được giữ `N_IDLE = 2`
/// khung; đồng hồ đứng yên (RA-3) nên chỉ `N_IDLE` thả nó, không phụ thuộc tốc độ adapter.
#[test]
fn the_pool_reads_the_host_clock_only_while_it_holds_targets() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    let calls = Cell::new(0u32);
    let frozen = Instant::now();
    let now = || {
        calls.set(calls.get() + 1);
        frozen
    };
    let empty = scene(&[]);
    let with = scene(&[viewport(2.0, 1, Color::WHITE)]);
    let mut frame = |id, list: &DisplayList| {
        calls.set(0);
        let (result, _) = attempt(&mut r, id, list, &now);
        result.expect("render");
        (calls.get(), r.resource_stats().viewport_textures)
    };
    assert_eq!(frame(1, &empty), (0, 0), "pool rỗng: không đọc đồng hồ");
    assert_eq!(frame(2, &with), (1, 1), "một ô tạm: đọc một lần");
    assert_eq!(frame(3, &with), (1, 1), "dùng lại ô rảnh");
    assert_eq!(frame(4, &empty), (1, 1), "ô rảnh 1 khung: đọc, giữ");
    assert_eq!(frame(5, &empty), (1, 1), "ô rảnh 2 khung: đọc, giữ");
    assert_eq!(
        frame(6, &empty),
        (1, 0),
        "ô rảnh 3 khung > N_IDLE: đọc, thả"
    );
    assert_eq!(frame(7, &empty), (0, 0));
}
