//! Ba trường `FrameStats` của WP-RT1 (3.10, QĐ-12, QĐ-14): `targets_created`, `transient_peak_bytes`,
//! `pinned_over_quota_bytes`; và D-1: nợ hạn mức của ô bị pin được trả cuối lần thử, trước khung sau. Mỗi ca in
//! một dòng `MEASURED rt1 b6` cho `changes/WP-RT1.md` mục 11.
//!
//! Test đơn vị của crate (móc giữa khung `Gpu::mid_frame`), chạy trên adapter phần mềm như `submit_tests`. Mỗi
//! test bật `test_watchdog` ở dòng đầu.

use super::*;
use crate::display_list::{RectPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::memory::{MemoryLedger, MemoryPressure};
use crate::profile::SceneTargetState;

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

fn render(r: &mut OffscreenRenderer, list: &DisplayList) -> Image {
    r.render(list, AREA, 1.0, Color::BLACK, None)
        .expect("render")
}

/// `(targets_created, transient_peak_bytes, pinned_over_quota_bytes)` của lần thử gần nhất.
fn fields(r: &OffscreenRenderer) -> (u64, u64, u64) {
    let s = r.last_frame_stats();
    (
        s.targets_created,
        s.transient_peak_bytes,
        s.pinned_over_quota_bytes,
    )
}

/// `(held, quota)` của cache `name` (bản thể 0) trong sổ.
fn cache(ledger: &MemoryLedger, name: &str) -> (u64, u64) {
    let stats = ledger.memory_stats();
    let cache = stats.cache(name, 0).expect("cache");
    (cache.held, cache.quota)
}

/// RA-15: ở `Counters`, khung đầu đếm texture pool tạo (hai viewport và `R`) và đỉnh byte tạm của kế hoạch (hai
/// viewport sống tới pass cha); khung sau không tạo gì (có `R`: chỉ chép, không có target tạm); bộ vẽ không `R` chỉ tạo viewport. Không
/// có hạn mức hạ: nợ 0.
#[test]
fn frame_stats_count_created_targets_and_the_transient_peak() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut with), Some(mut without)) = (renderer(true), renderer(false)) else {
        return;
    };
    let list = scene(2);
    let mut seen = Vec::new();
    for _ in 0..2 {
        render(&mut with, &list);
        render(&mut without, &list);
        seen.push((fields(&with), fields(&without)));
    }
    render(&mut with, &scene(0));
    let empty = fields(&with);
    println!(
        "MEASURED rt1 b6 fields m=2 (with R, without R) per frame={seen:?} m=0 after={empty:?}"
    );
    let peak = 2 * VIEWPORT_BYTES;
    assert_eq!(seen[0], ((3, peak, 0), (2, peak, 0)), "khung đầu");
    assert_eq!(seen[1], ((0, 0, 0), (0, peak, 0)), "khung sau dùng lại");
    assert_eq!(empty, (0, 0, 0), "khung không viewport");
}

/// RA-15: ở mức `Off` ba trường là 0 như các bộ đếm khác, kể cả khung đầu có tạo texture.
#[test]
fn frame_stats_fields_are_zero_when_profiling_is_off() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(true) else {
        return;
    };
    r.set_profile_level(ProfileLevel::Off);
    render(&mut r, &scene(2));
    let created = r.resource_stats().viewport_textures_created;
    println!(
        "MEASURED rt1 b6 off fields={:?} viewport_textures_created={created}",
        fields(&r)
    );
    assert_eq!(fields(&r), (0, 0, 0));
    assert_eq!(created, 2, "texture vẫn được tạo");
}

/// D-1, T-pin: hạn mức `GpuLayer` về 0 GIỮA khung (áp lực `Hidden` qua móc), khi hai texture viewport dùng lại
/// (đã đặt trước) và `R` đều bị pin. Nợ = byte viewport đặt trước + byte `R`; cuối lần thử mọi cache của bộ vẽ
/// có `held ≤ quota`, `R` Vắng, ảnh vẫn bằng bộ vẽ không `R`. Khung sau (áp lực còn): không còn nợ.
#[test]
fn pinned_debt_is_reported_and_repaid_before_the_next_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut with), Some(mut without)) = (renderer(true), renderer(false)) else {
        return;
    };
    let ledger = MemoryLedger::new();
    with.attach_memory(&ledger).unwrap();
    let list = scene(2);
    for _ in 0..2 {
        render(&mut with, &list);
        render(&mut without, &list);
    }
    let pool = "macon.viewport_pool";
    let scene_cache = crate::gpu::SCENE_TARGET_NAME;
    let before = (cache(&ledger, pool), cache(&ledger, scene_cache));
    assert_eq!(before.0.0, 2 * VIEWPORT_BYTES, "pool giữ hai texture");
    assert_eq!(before.1.0, SCENE_BYTES, "R đặt trước");
    let mut shared = ledger.share();
    with.gpu.mid_frame = Some(Box::new(move || {
        shared.set_memory_pressure(MemoryPressure::Hidden);
    }));
    let a = render(&mut with, &list);
    let b = render(&mut without, &list);
    let stats = with.last_frame_stats();
    let after = (cache(&ledger, pool), cache(&ledger, scene_cache));
    let pinned = with.gpu.scene_pinned_frames;
    println!(
        "MEASURED rt1 b6 debt fields={:?} scene={:?} before={before:?} after={after:?} pinned_frames={pinned}",
        fields(&with),
        stats.scene_target
    );
    assert!(with.gpu.mid_frame.is_none(), "móc đã chạy");
    assert_eq!(a.max_channel_diff(&b), Some(0), "ảnh như bộ vẽ không R");
    assert_eq!(
        stats.pinned_over_quota_bytes,
        2 * VIEWPORT_BYTES + SCENE_BYTES,
        "nợ = viewport đặt trước + R"
    );
    assert_eq!(pinned, 3, "R bị pin ở cả ba khung");
    assert!(after.0.0 <= after.0.1, "pool: held ≤ quota sau lần thử");
    assert!(after.1.0 <= after.1.1, "R: held ≤ quota sau lần thử");
    assert_eq!((after.0.0, after.1.0), (0, 0));
    assert_eq!(stats.scene_target, SceneTargetState::Absent, "R đã trả");
    assert_eq!(with.gpu.pool_bytes().0, 0, "ô R đã thả");
    // Khung sau, áp lực còn: texture mới không đặt trước được, `R` không cấp: không nợ.
    let a = render(&mut with, &list);
    let b = render(&mut without, &list);
    println!("MEASURED rt1 b6 debt next fields={:?}", fields(&with));
    assert_eq!(a.max_channel_diff(&b), Some(0));
    assert_eq!(with.last_frame_stats().pinned_over_quota_bytes, 0);
}
