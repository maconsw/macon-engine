//! `R` là ô bền của pool target (WP-RT1 b4, 3.9): byte `R` nằm trong pool và được đếm đúng một lần (B-1), `R`
//! bị pin suốt khung dùng nó (C-18), yêu cầu thả hay đổi cỡ `R` lúc đang bị pin được hoãn tới khi pin nhả (3.8,
//! P-12, `scene_release_pending`). Mỗi ca in một dòng `MEASURED rt1 b4` cho `changes/WP-RT1.md` mục 11.
//!
//! Test đơn vị của crate (đọc pool qua móc `cfg(test)` của `Gpu`), chạy trên adapter phần mềm như
//! `submit_tests`. Mỗi test bật `test_watchdog` ở dòng đầu.

use super::*;
use crate::display_list::{RectPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};

const AREA: Size = Size::new(320.0, 80.0);
/// Byte của `R` cỡ `AREA` ở scale 1 (4 byte mỗi pixel).
const SCENE_BYTES: u64 = 320 * 80 * 4;
/// Byte texture của một viewport 12×12 dp ở scale 1.
const VIEWPORT_BYTES: u64 = 12 * 12 * 4;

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

/// Một hình UI cộng `m` viewport 12×12 dp, mỗi cái một hình.
fn scene(m: u32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(0.0, 60.0, 30.0, 10.0),
        Color::WHITE,
    ));
    for i in 0..m {
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            rect(2.0, 2.0, 6.0, 6.0),
            Color::rgb(1.0, 0.0, 0.0),
        ));
        list.push_viewport(ViewportPrimitive::new(
            rect(i as f32 * 15.0, 0.0, 12.0, 12.0),
            Color::rgb(0.0, 0.0, 1.0),
            content,
        ));
    }
    list
}

fn render(r: &mut OffscreenRenderer, list: &DisplayList) {
    r.render(list, AREA, 1.0, Color::BLACK, None)
        .expect("render");
}

/// B-1: `R` là ô `Scene` của pool; byte của nó nằm trong tổng của pool và `gpu_bytes_held` đếm nó đúng một lần
/// (chênh lệch giữa bộ vẽ có `R` và bộ vẽ không có `R`, cùng cảnh, đúng bằng byte `R`).
#[test]
fn scene_target_is_a_pool_slot_counted_once() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut with), Some(mut without)) = (renderer(true), renderer(false)) else {
        return;
    };
    let list = scene(2);
    for _ in 0..3 {
        render(&mut with, &list);
        render(&mut without, &list);
    }
    let (scene_bytes, transient, total) = with.gpu.pool_bytes();
    let held_with = with.resource_stats().gpu_bytes_held;
    let held_without = without.resource_stats().gpu_bytes_held;
    println!(
        "MEASURED rt1 b4 pool scene={scene_bytes} transient={transient} total={total} \
         held_with={held_with} held_without={held_without} scene_target_bytes={}",
        with.resource_stats().scene_target_bytes
    );
    assert_eq!(scene_bytes, SCENE_BYTES, "R là ô Scene của pool");
    assert_eq!(transient, 2 * VIEWPORT_BYTES);
    assert_eq!(total, scene_bytes + transient);
    assert_eq!(with.resource_stats().scene_target_bytes, SCENE_BYTES);
    assert_eq!(held_with - held_without, SCENE_BYTES, "R đếm đúng một lần");
    assert_eq!(without.gpu.pool_bytes().0, 0);
}

/// C-18: khung đi F (ghi `R` rồi chép) pin `R` tới `end_frame`; bộ vẽ không có `R` không pin.
#[test]
fn scene_target_is_pinned_while_the_frame_uses_it() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut with), Some(mut without)) = (renderer(true), renderer(false)) else {
        return;
    };
    let list = scene(1);
    for _ in 0..3 {
        render(&mut with, &list);
        render(&mut without, &list);
    }
    println!(
        "MEASURED rt1 b4 pinned with={} without={}",
        with.gpu.scene_pinned_frames, without.gpu.scene_pinned_frames
    );
    assert_eq!(with.gpu.scene_pinned_frames, 3);
    assert_eq!(without.gpu.scene_pinned_frames, 0);
}

/// 3.8, P-12 (`scene_release_pending`): trong một khung có `R` bị pin, xin `R` cỡ khác trả `Deferred` và yêu cầu
/// thả `R` được hoãn (ô vẫn sống); `end_frame` nhả pin rồi thả ô.
#[test]
fn a_pinned_scene_release_waits_for_the_frame_end() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(true) else {
        return;
    };
    render(&mut r, &scene(0));
    assert_eq!(r.gpu.pool_bytes().0, SCENE_BYTES);
    let (deferred, during, after) = r.gpu.release_scene_while_pinned();
    println!("MEASURED rt1 b4 pinned_release deferred={deferred} during={during} after={after}");
    assert!(deferred, "đổi cỡ R đang bị pin phải hoãn");
    assert_eq!(during, SCENE_BYTES, "R bị pin không được thả giữa khung");
    assert_eq!(after, 0, "end_frame thả R sau khi nhả pin");
}

/// Cache của engine (`macon.*`) trong `ledger`: `(tên, byte giữ)`, theo tên.
fn engine_caches(ledger: &MemoryLedger) -> Vec<(&'static str, u64)> {
    let mut rows: Vec<_> = ledger
        .memory_stats()
        .caches
        .iter()
        .filter(|cache| cache.name.starts_with("macon."))
        .map(|cache| (cache.name, cache.held))
        .collect();
    rows.sort_unstable();
    rows
}

/// Codex rt1b-r1 (fix1 C): `Gpu::attach_memory` bỏ `R` TRƯỚC bước có thể lỗi. Lỗi (sổ mới đã có cache engine
/// cùng tên của chủ khác: chỉ dựng được trong crate) ở bước gắn pool hoặc gắn `R` thì `R` Vắng, byte của nó đã trả
/// về sổ cũ, và pool lẫn `R` rời MỌI sổ (không cache nào ở lại sổ cũ, không cache nào của bộ vẽ ở sổ mới). Vẽ vẫn
/// chạy; gọi lại với sổ hợp lệ thì gắn bình thường và byte `R` vào sổ mới.
#[test]
fn a_failed_ledger_change_leaves_every_ledger_and_can_be_retried() {
    let _watchdog = crate::gpu::test_watchdog();
    for blocked in ["macon.viewport_pool", crate::gpu::SCENE_TARGET_NAME] {
        let Some(mut r) = renderer(true) else {
            return;
        };
        let old = MemoryLedger::new();
        r.attach_memory(&old).expect("gắn sổ cũ");
        let list = scene(2);
        render(&mut r, &list);
        render(&mut r, &list);
        assert_eq!(r.resource_stats().scene_target_bytes, SCENE_BYTES);
        let new = MemoryLedger::new();
        let blocker = crate::memory::CacheLink::register(
            &new,
            crate::memory::CacheDesc::new(blocked, crate::memory::CacheKind::GpuLayer),
        )
        .expect("cache chặn");
        let failed = r.attach_memory(&new);
        println!(
            "MEASURED rt1 fix1 attach_error blocked={blocked} result={failed:?} old={:?} new={:?} scene={:?}",
            engine_caches(&old),
            engine_caches(&new),
            r.gpu.retained.state()
        );
        assert!(matches!(failed, Err(Error::Budget(_))), "{blocked}");
        assert_eq!(engine_caches(&old), [], "{blocked}: sổ cũ");
        assert_eq!(engine_caches(&new), [(blocked, 0)], "{blocked}: sổ mới");
        assert_eq!(
            r.gpu.retained.state(),
            crate::profile::SceneTargetState::Absent
        );
        assert_eq!(r.resource_stats().scene_target_bytes, 0);
        render(&mut r, &list);
        drop(blocker);
        r.attach_memory(&new).expect("gọi lại");
        render(&mut r, &list);
        render(&mut r, &list);
        let rows = engine_caches(&new);
        assert_eq!(
            rows.iter().map(|row| row.0).collect::<Vec<_>>(),
            [crate::gpu::SCENE_TARGET_NAME, "macon.viewport_pool"],
            "{blocked}: gọi lại"
        );
        assert_eq!(rows[0].1, SCENE_BYTES, "{blocked}: byte R ở sổ mới");
        assert_eq!(engine_caches(&old), [], "{blocked}: sổ cũ sau khi gọi lại");
    }
}
