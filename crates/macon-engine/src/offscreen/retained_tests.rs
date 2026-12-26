//! Render target bền vững `R` trên adapter thật (lavapipe/WARP; `MACON_REQUIRE_GPU=1` ở CI): oracle ảnh
//! (bộ vẽ có `R` và bộ vẽ cờ tắt cho cùng ảnh từng byte), cờ tắt không đổi gì, byte `R` trong sổ cái,
//! các sự kiện thật của bảng QĐ-9.1 (đổi cỡ, mất device, hạn mức tụt, trần cứng, lỗi scope, lỗi cấp `R`,
//! atlas đầy), thứ tự trần cứng/sổ, trạng thái ổn định; phép nhận chỗ (`gpu/admit.rs`): `R` bị thả TRƯỚC khi
//! tạo atlas màu / texture viewport / texture của ứng dụng hay bỏ primitive, kiểm bằng nhật ký thứ tự và đỉnh
//! tổng GPU, cùng đột biến. Bảng: `changes/E-D3.md` mục 5.2.
//!
//! Test GPU tích hợp mới cần một dòng trong `GPU_TESTS` của CI (cấm sửa `.github` trong WP này), nên các
//! test ở đây là test đơn vị của crate (chạy trong `cargo test --workspace`). Mỗi test bật
//! `test_watchdog` ở dòng đầu.

use super::*;
use crate::display_list::{ClipGroup, ClipShape, RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::AdmitItem;
use crate::gpu::admit_log::{self, Log, Step};
use crate::gpu::scene_drop_log::{self, Op as DropOp};
use crate::gpu::scene_select_log;
use crate::memory::{CacheKind, MemoryPressure};
use crate::profile::{DirectReason, RenderPath, SceneTargetState};
use crate::resource::ResourceStats;
use crate::text::TextStyle;

/// Font chỉ có emoji màu (CBDT): mọi glyph cần atlas màu 4 MiB.
const EMOJI: &[u8] = include_bytes!("../../tests/fonts/MaconTestEmoji.ttf");

/// `R` bị thả TRƯỚC bước đầu tiên khớp `pred` trong nhật ký nhận chỗ (và bước đó có mặt).
fn shed_before(log: &Log, pred: impl Fn(Step) -> bool) -> Result<(), String> {
    let step = log
        .first(pred)
        .ok_or_else(|| format!("thiếu bước trong nhật ký {:?}", log.steps))?;
    match log.first(|s| s == Step::Shed) {
        Some(shed) if shed < step => Ok(()),
        _ => Err(format!(
            "R không được thả trước bước {step}: {:?}",
            log.steps
        )),
    }
}

/// Không bước nào được nhận mà tổng GPU vượt trần, kể cả khi `R` còn giữ.
fn never_over(log: &Log) -> Result<(), String> {
    if log.over > 0 {
        return Err(format!("{} bước vượt trần: {:?}", log.over, log.steps));
    }
    if let Some((peak, max)) = log.peak_with_scene
        && peak > max
    {
        return Err(format!("đỉnh {peak} > trần {max} khi R còn"));
    }
    Ok(())
}

fn check(ok: bool, what: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what.to_owned()) }
}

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

/// Bộ vẽ có `R` và bộ vẽ cờ tắt, hoặc `None` khi không có adapter (đã in `SKIPPED`).
fn pair() -> Option<(OffscreenRenderer, OffscreenRenderer)> {
    Some((renderer(true)?, renderer(false)?))
}

fn rect(x: f32, y: f32, w: f32, h: f32, fill: Color) -> RectPrimitive {
    RectPrimitive::new(Rect::new(Point::new(x, y), Size::new(w, h)), fill)
}

/// Vài hình chồng nhau, có hình trong suốt.
fn small_list() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(rect(2.0, 2.0, 20.0, 10.0, Color::rgb(0.9, 0.2, 0.2)));
    list.push_rect(rect(8.0, 4.0, 20.0, 20.0, Color::new(0.2, 0.4, 0.9, 0.5)));
    list.push_rect(rect(30.0, 6.0, 9.0, 9.0, Color::WHITE).rounded(3.0));
    list.push_rect(rect(-4.0, 20.0, 50.0, 3.0, Color::new(1.0, 1.0, 1.0, 0.25)));
    list
}

/// `n` hình 2×2 dp xếp lưới (đo instance: 64 byte mỗi hình).
fn grid(n: usize, columns: usize) -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..n {
        let (x, y) = ((i % columns) as f32 * 3.0, (i / columns) as f32 * 3.0);
        list.push_rect(rect(x, y, 2.0, 2.0, Color::rgb(0.3, 0.7, 0.4)));
    }
    list
}

fn same(a: &Image, b: &Image, at: &str) {
    assert_eq!(
        a.max_channel_diff(b),
        Some(0),
        "{at}: ảnh có R khác ảnh vẽ thẳng"
    );
}

/// `(đường, lý do, trạng thái R, byte R)` của lần `render` gần nhất.
fn frame_of(r: &OffscreenRenderer) -> (RenderPath, Option<DirectReason>, SceneTargetState, u64) {
    let s = r.last_frame_stats();
    (
        s.render_path.expect("mức Counters có đường"),
        s.direct_reason,
        s.scene_target,
        s.scene_target_bytes,
    )
}

const FULL: RenderPath = RenderPath::RetainedFull;
const DIRECT: RenderPath = RenderPath::Direct;
const COPIED: RenderPath = RenderPath::RetainedCopyOnly;

/// Oracle ảnh (ADR 0017 7.5, brief E-D3 (5)): chuỗi khung ngẫu nhiên của `damage::model::Scene` (đổi nội
/// dung, di chuyển, clip, trong suốt, chồng lấn, đổi thứ tự, segment, viewport, chữ) ở scale 1 / 1,25 / 2,
/// nền đục và trong suốt, xen khung đổi cỡ, đổi màu xoá liên tiếp (chuỗi damage lớn ⇒ D), tắt rồi bật cờ,
/// và một hạt ở mức `Off` (`a = 1`). Mỗi khung: ảnh của bộ vẽ có `R` bằng ảnh bộ vẽ cờ tắt từng byte.
#[test]
fn retained_frames_equal_direct_frames() {
    use crate::damage::model::{Rng, Scene};
    use crate::gpu::damage_tests::FONT;
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut on, mut off)) = pair() else {
        return;
    };
    let mut text_on = TextSystem::with_font_data(FONT.to_vec()).unwrap();
    let mut text_off = TextSystem::with_font_data(FONT.to_vec()).unwrap();
    let clears = [
        Color::BLACK,
        Color::new(0.1, 0.2, 0.3, 0.0),
        Color::rgb(0.9, 0.9, 0.8),
        Color::new(0.8, 0.3, 0.1, 0.5),
    ];
    let mut transitions = std::collections::HashMap::<(RenderPath, RenderPath), u64>::new();
    let mut reasons = std::collections::HashSet::new();
    for seed in 0..9_u64 {
        let level = if seed == 8 {
            ProfileLevel::Off
        } else {
            ProfileLevel::Counters
        };
        on.set_profile_level(level);
        off.set_profile_level(level);
        let scale = [1.0, 1.25, 2.0][(seed % 3) as usize];
        let mut rng = Rng::new(7_000 + seed);
        let mut scene = Scene::random(&mut rng, Size::new(110.0, 80.0), true);
        let mut clear = clears[(seed % 2) as usize];
        let mut prev: Option<RenderPath> = None;
        for step in 0..18 {
            let op = match step {
                0 => "đầu",
                5 => {
                    scene.size.width += 7.0;
                    "đổi cỡ"
                }
                9..=12 => {
                    clear = clears[(step % 4) as usize];
                    "đổi màu xoá"
                }
                14 => {
                    on.set_retained_target(false);
                    "tắt cờ"
                }
                15 => {
                    on.set_retained_target(true);
                    "bật cờ"
                }
                _ => scene.mutate(&mut rng),
            };
            let list = scene.list();
            let at = format!("hạt {seed} bước {step} ({op}, scale {scale})");
            let a = on
                .render(&list, scene.size, scale, clear, Some(&mut text_on))
                .unwrap_or_else(|e| panic!("{at}: {e}"));
            let b = off
                .render(&list, scene.size, scale, clear, Some(&mut text_off))
                .unwrap_or_else(|e| panic!("{at}: {e}"));
            same(&a, &b, &at);
            let off_stats = off.last_frame_stats();
            let on_stats = on.last_frame_stats();
            if level == ProfileLevel::Counters {
                assert_eq!(off_stats.render_path, Some(DIRECT), "{at}");
                assert_eq!(off_stats.direct_reason, Some(DirectReason::Disabled));
                let path = on_stats.render_path.unwrap();
                reasons.extend(on_stats.direct_reason);
                if let Some(prev) = prev {
                    *transitions.entry((prev, path)).or_default() += 1;
                }
                prev = Some(path);
            }
        }
    }
    eprintln!("chuyển đường: {transitions:?}; lý do D: {reasons:?}");
    for t in [
        (DIRECT, FULL),
        (FULL, FULL),
        (FULL, DIRECT),
        (FULL, RenderPath::RetainedPartial),
    ] {
        assert!(transitions.get(&t).is_some_and(|&n| n > 0), "thiếu {t:?}");
    }
    for r in [
        DirectReason::Resizing,
        DirectReason::LargeDamageStreak,
        DirectReason::Disabled,
    ] {
        assert!(reasons.contains(&r), "thiếu D {r:?}");
    }
    // Không cấp `R` mỗi khung: chỉ khi Vắng (đầu, sau đổi cỡ, sau tắt cờ).
    let created = on.resource_stats().scene_targets_created;
    assert!((9..=9 * 4).contains(&created), "R cấp {created} lần");
}

/// Cờ tắt (mặc định): đường D `Disabled`, không `R`, số liệu `scene_*` bằng 0, và cache
/// `macon.scene_target` KHÔNG được đăng ký (một cache `GpuLayer` thêm vào sẽ chia lại hạn mức của pool
/// viewport): hạn mức pool viewport bằng cả hạn mức loại, như trước E-D3. Tắt cờ sau khi bật thì hủy đăng ký.
#[test]
fn retained_flag_off_changes_nothing() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    let ledger = MemoryLedger::new();
    r.attach_memory(&ledger).unwrap();
    let pool_quota = |ledger: &MemoryLedger| {
        let stats = ledger.memory_stats();
        let pool = stats.cache("macon.viewport_pool", 0).unwrap().quota;
        let limit = stats.kind(CacheKind::GpuLayer).unwrap().limit;
        (pool, limit)
    };
    let (pool, limit) = pool_quota(&ledger);
    assert_eq!(
        Some(pool),
        limit,
        "pool viewport phải có cả hạn mức GpuLayer"
    );
    assert!(
        ledger
            .memory_stats()
            .cache(crate::gpu::SCENE_TARGET_NAME, 0)
            .is_none(),
        "cờ tắt mà vẫn đăng ký cache R"
    );
    let size = Size::new(40.0, 30.0);
    for _ in 0..3 {
        r.render(&small_list(), size, 1.0, Color::BLACK, None)
            .unwrap();
        assert_eq!(
            frame_of(&r),
            (
                DIRECT,
                Some(DirectReason::Disabled),
                SceneTargetState::Absent,
                0
            )
        );
    }
    let s = r.resource_stats();
    assert_eq!(
        (
            s.scene_target_bytes,
            s.scene_targets_created,
            s.scene_seeds,
            s.scene_copies,
            s.direct_no_budget_frames
        ),
        (0, 0, 0, 0, 0)
    );
    assert_eq!(r.scene_ledger(), (None, false));
    assert!(!r.gpu.retained.enabled());
    // Bật: đăng ký (hạn mức chia lại); tắt khi `R` còn giữ: khung kế bỏ `R` rồi hủy đăng ký.
    r.set_retained_target(true);
    r.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    assert!(
        ledger
            .memory_stats()
            .cache(crate::gpu::SCENE_TARGET_NAME, 0)
            .is_some()
    );
    r.set_retained_target(false);
    r.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    assert!(
        ledger
            .memory_stats()
            .cache(crate::gpu::SCENE_TARGET_NAME, 0)
            .is_none()
    );
    assert_eq!(pool_quota(&ledger), (pool, limit));
}

/// Sổ cái (brief (7), (d)): `held(macon.scene_target) = w × h × 4 = scene_target_bytes`, `gpu_bytes_held`
/// hơn bộ vẽ cờ tắt đúng chừng đó, sàn hạn mức bằng byte `R`; ổn định: không cấp lại `R`, số buffer mỗi
/// khung bằng đường D (brief (e)).
#[test]
fn retained_target_bytes_are_exact_in_the_ledger() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut on, mut off)) = pair() else {
        return;
    };
    // Chuỗi khung F: đếm số lần gieo và số buffer của đường D.
    on.gpu.path_caps = crate::gpu::PathCaps::default();
    let ledger = MemoryLedger::new();
    on.attach_memory(&ledger).unwrap();
    let size = Size::new(37.0, 23.0);
    let bytes = 37 * 23 * 4;
    let mut prev_on = on.resource_stats();
    let mut prev_off = off.resource_stats();
    for frame in 0..6 {
        let a = on
            .render(&small_list(), size, 1.0, Color::BLACK, None)
            .unwrap();
        let b = off
            .render(&small_list(), size, 1.0, Color::BLACK, None)
            .unwrap();
        same(&a, &b, &format!("khung {frame}"));
        assert_eq!(
            frame_of(&on),
            (FULL, None, SceneTargetState::Valid, bytes),
            "khung {frame}"
        );
        let (s_on, s_off) = (on.resource_stats(), off.resource_stats());
        assert_eq!(s_on.scene_target_bytes, bytes);
        assert_eq!(s_on.gpu_bytes_held, s_off.gpu_bytes_held + bytes);
        assert_eq!(on.scene_ledger(), (Some(bytes), true));
        let stats = ledger.memory_stats();
        let cache = stats.cache(crate::gpu::SCENE_TARGET_NAME, 0).unwrap();
        assert_eq!((cache.held, cache.min_bytes), (bytes, bytes));
        assert_eq!(
            s_on.scene_targets_created, 1,
            "trạng thái ổn định cấp lại R"
        );
        assert_eq!(s_on.scene_seeds, frame + 1);
        assert_eq!(s_on.scene_copies, frame + 1);
        // Mỗi khung tạo cùng số buffer instance như đường D.
        let made = |s: &ResourceStats, p: &ResourceStats| s.buffers_created - p.buffers_created;
        assert_eq!(
            made(&s_on, &prev_on),
            made(&s_off, &prev_off),
            "khung {frame}"
        );
        (prev_on, prev_off) = (s_on, s_off);
    }
}

/// QĐ-9.1/QĐ-12.3 bước 3: hạn mức `GpuLayer` dưới byte `R` (áp lực `Hidden`: hạn mức 0) ⇒ `R` bị bỏ
/// (`fit_memory`), mọi khung đi D `NoBudget`, `direct_no_budget_frames` +1 mỗi khung (cả sổ lẫn
/// `ResourceStats`), ảnh bằng oracle; áp lực về bình thường ⇒ khung kế F.
#[test]
fn retained_low_layer_quota_goes_direct_and_counts() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut on, mut off)) = pair() else {
        return;
    };
    let mut ledger = MemoryLedger::new();
    on.attach_memory(&ledger).unwrap();
    let size = Size::new(64.0, 32.0);
    let list = small_list();
    on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
    assert_eq!(frame_of(&on).2, SceneTargetState::Valid);
    ledger.set_memory_pressure(MemoryPressure::Hidden);
    on.fit_memory(crate::time::Instant::now);
    assert_eq!(on.scene_ledger(), (Some(0), false), "hạn mức tụt phải bỏ R");
    for n in 1..=3_u64 {
        let a = on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
        let b = off.render(&list, size, 1.0, Color::BLACK, None).unwrap();
        same(&a, &b, &format!("khung NoBudget {n}"));
        assert_eq!(
            frame_of(&on),
            (
                DIRECT,
                Some(DirectReason::NoBudget),
                SceneTargetState::Absent,
                0
            )
        );
        assert_eq!(ledger.memory_stats().direct_no_budget_frames, n);
        assert_eq!(on.resource_stats().direct_no_budget_frames, n);
        let stats = ledger.memory_stats();
        let cache = stats.cache(crate::gpu::SCENE_TARGET_NAME, 0).unwrap();
        assert_eq!((cache.held, cache.min_bytes), (0, 0));
    }
    ledger.set_memory_pressure(MemoryPressure::Normal);
    on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
    assert_eq!(
        frame_of(&on),
        (FULL, None, SceneTargetState::Valid, 64 * 32 * 4)
    );
}

/// Hạn mức tụt giữa hai khung mà runner chưa gọi `fit_memory`: đầu khung tự bỏ `R` (QĐ-9.1).
#[test]
fn retained_quota_drop_is_seen_at_frame_start() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut on) = renderer(true) else {
        return;
    };
    let mut ledger = MemoryLedger::new();
    on.attach_memory(&ledger).unwrap();
    let size = Size::new(16.0, 16.0);
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    assert_eq!(on.resource_stats().scene_targets_created, 1);
    ledger.set_memory_pressure(MemoryPressure::Hidden);
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    assert_eq!(frame_of(&on).1, Some(DirectReason::NoBudget));
    assert_eq!(on.scene_ledger(), (Some(0), false));
}

/// Ngân sách khung 256×256 vừa khít đích + buffer đọc về + `slack` byte, phần giữ như bộ vẽ cờ tắt.
fn tight_budget(off: &mut OffscreenRenderer, list: &DisplayList, slack: u64) -> ResourceBudget {
    off.render(list, Size::new(256.0, 256.0), 1.0, Color::BLACK, None)
        .unwrap();
    let held = off.resource_stats().gpu_bytes_held;
    // Đích 256 × 256 × 4 + buffer đọc về (hàng 1.024 byte, đã là bội 256).
    ResourceBudget::new(held + 2 * 256 * 256 * 4 + slack, 1 << 30)
}

const R256: u64 = 256 * 256 * 4;

/// ADR 0017 7.5 hàng E-D3 (5): `GpuLayer` đủ, `ResourceBudget` thiếu `bytes(R)` ⇒ D `NoBudget`, `R` Vắng,
/// đếm; sổ (`held`, `H_GpuLayer`) và `gpu_bytes_held` không tăng; primitive không bị bỏ. Ép thứ tự "sổ
/// trước" (móc test) ⇒ cùng kết quả (byte đã đặt được trả ngay).
#[test]
fn retained_hard_budget_is_checked_before_the_ledger() {
    let _watchdog = crate::gpu::test_watchdog();
    for reserve_first in [false, true] {
        let Some((mut on, mut off)) = pair() else {
            return;
        };
        let list = small_list();
        let budget = tight_budget(&mut off, &list, 64 * 1024);
        let expected = off
            .render(&list, Size::new(256.0, 256.0), 1.0, Color::BLACK, None)
            .unwrap();
        let ledger = MemoryLedger::new();
        on.attach_memory(&ledger).unwrap();
        on.set_budget(budget);
        crate::gpu::set_reserve_first(reserve_first);
        let image = on.render(&list, Size::new(256.0, 256.0), 1.0, Color::BLACK, None);
        crate::gpu::set_reserve_first(false);
        let at = format!("sổ trước: {reserve_first}");
        same(&image.unwrap(), &expected, &at);
        assert_eq!(
            frame_of(&on),
            (
                DIRECT,
                Some(DirectReason::NoBudget),
                SceneTargetState::Absent,
                0
            ),
            "{at}"
        );
        let stats = ledger.memory_stats();
        let cache = stats.cache(crate::gpu::SCENE_TARGET_NAME, 0).unwrap();
        assert_eq!((cache.held, cache.min_bytes), (0, 0), "{at}");
        assert_eq!(stats.kind(CacheKind::GpuLayer).unwrap().held, 0, "{at}");
        assert_eq!(stats.direct_no_budget_frames, 1, "{at}");
        let s = on.resource_stats();
        assert_eq!(
            s.gpu_bytes_held,
            off.resource_stats().gpu_bytes_held,
            "{at}"
        );
        assert_eq!(s.diagnostics, off.resource_stats().diagnostics, "{at}");
        assert_eq!(s.diagnostics.over_budget, 0, "{at}");
    }
}

/// Trần cứng hạ khi đang giữ `R` (thang QĐ-4 trong `render`): `R` bị bỏ trước, khung vẽ đủ (không primitive
/// nào bị bỏ vì nó vừa khi không có `R`), D `NoBudget`; trả ngân sách ⇒ F.
#[test]
fn retained_target_is_shed_before_any_primitive() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut on, mut off)) = pair() else {
        return;
    };
    let size = Size::new(256.0, 256.0);
    let list = small_list();
    on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
    assert_eq!(frame_of(&on), (FULL, None, SceneTargetState::Valid, R256));
    let budget = tight_budget(&mut off, &list, 64 * 1024);
    on.set_budget(budget);
    off.set_budget(budget);
    let a = on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
    let b = off.render(&list, size, 1.0, Color::BLACK, None).unwrap();
    same(&a, &b, "trần hẹp");
    assert_eq!(frame_of(&on).1, Some(DirectReason::NoBudget));
    assert_eq!(on.scene_ledger(), (Some(0), false));
    assert_eq!(
        on.resource_stats().diagnostics,
        off.resource_stats().diagnostics
    );
    on.set_budget(ResourceBudget::default());
    on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
    assert_eq!(frame_of(&on), (FULL, None, SceneTargetState::Valid, R256));
}

/// Đích vừa cả khi có `R`, nhưng instance của khung thì chỉ vừa khi không có `R`: hình đầu tiên cần chỗ của
/// `R` làm `R` bị thả (phép nhận chỗ) rồi được nhận, không hình nào bị bỏ, khung đi D.
#[test]
fn retained_target_is_shed_while_building_when_instances_need_room() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut on, mut off)) = pair() else {
        return;
    };
    let size = Size::new(256.0, 256.0);
    // 2.000 hình = 128.000 byte instance > 64 KiB chỗ thừa khi còn `R`.
    let list = grid(2_000, 80);
    on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
    assert_eq!(frame_of(&on).2, SceneTargetState::Valid);
    let budget = tight_budget(&mut off, &list, R256 + 64 * 1024);
    on.set_budget(budget);
    off.set_budget(budget);
    admit_log::start();
    let a = on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
    let log = admit_log::take();
    let b = off.render(&list, size, 1.0, Color::BLACK, None).unwrap();
    same(&a, &b, "instance cần chỗ của R");
    assert_eq!(log.count(|s| s == Step::Shed), 1, "{:?}", log.steps);
    assert_eq!(
        log.count(|s| matches!(s, Step::Deny(_))),
        0,
        "{:?}",
        log.steps
    );
    never_over(&log).unwrap();
    assert_eq!(frame_of(&on).1, Some(DirectReason::NoBudget));
    assert_eq!(on.scene_ledger(), (Some(0), false));
    let s = on.resource_stats();
    assert_eq!(s.diagnostics.rects_dropped, 0);
    assert_eq!(s.diagnostics, off.resource_stats().diagnostics);
}

/// Texture viewport chỉ vừa khi không có `R`: `R` bị bỏ TRƯỚC khi tạo texture (viewport không bị bỏ).
#[test]
fn retained_target_is_shed_before_a_viewport_texture() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut on, mut off)) = pair() else {
        return;
    };
    let size = Size::new(256.0, 256.0);
    let plain = small_list();
    let mut content = DisplayList::new();
    content.push_rect(rect(2.0, 2.0, 30.0, 30.0, Color::rgb(0.9, 0.5, 0.1)));
    let mut with_viewport = small_list();
    with_viewport.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(100.0, 100.0), Size::new(64.0, 64.0)),
        Color::rgb(0.1, 0.1, 0.4),
        content,
    ));
    on.render(&plain, size, 1.0, Color::BLACK, None).unwrap();
    assert_eq!(frame_of(&on).2, SceneTargetState::Valid);
    // Đích + `R` vừa (còn 8 KiB), texture viewport 64 × 64 × 4 = 16 KiB thì không.
    let budget = tight_budget(&mut off, &plain, R256 + 8 * 1024);
    on.set_budget(budget);
    off.set_budget(budget);
    admit_log::start();
    let a = on
        .render(&with_viewport, size, 1.0, Color::BLACK, None)
        .unwrap();
    let log = admit_log::take();
    let b = off
        .render(&with_viewport, size, 1.0, Color::BLACK, None)
        .unwrap();
    same(&a, &b, "viewport cần chỗ của R");
    shed_before(&log, |s| s == Step::Grant(AdmitItem::Viewport)).unwrap();
    never_over(&log).unwrap();
    let s = on.resource_stats();
    assert_eq!(
        s.diagnostics.viewports_skipped, 0,
        "viewport bị bỏ thay vì R"
    );
    assert_eq!(s.viewport_textures, 1);
    assert_eq!(on.scene_ledger(), (Some(0), false));
    assert_eq!(frame_of(&on).1, Some(DirectReason::NoBudget));
}

/// Đổi cỡ (QĐ-9.1): khung đổi cỡ đi D `Resizing`, `R` Vắng; khung kế cùng cỡ cấp lại `R` cỡ mới và đi F.
#[test]
fn retained_resize_goes_direct_then_reseeds() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut on, mut off)) = pair() else {
        return;
    };
    let list = small_list();
    let sizes = [(64.0, 32.0), (48.0, 32.0), (48.0, 32.0), (48.0, 40.0)];
    let expected = [
        (FULL, None, SceneTargetState::Valid, 64 * 32 * 4),
        (
            DIRECT,
            Some(DirectReason::Resizing),
            SceneTargetState::Absent,
            0,
        ),
        (FULL, None, SceneTargetState::Valid, 48 * 32 * 4),
        (
            DIRECT,
            Some(DirectReason::Resizing),
            SceneTargetState::Absent,
            0,
        ),
    ];
    for (i, ((w, h), want)) in sizes.into_iter().zip(expected).enumerate() {
        let size = Size::new(w, h);
        let a = on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
        let b = off.render(&list, size, 1.0, Color::BLACK, None).unwrap();
        same(&a, &b, &format!("khung {i}"));
        assert_eq!(frame_of(&on), want, "khung {i}");
        assert_eq!(on.scene_ledger().0, Some(want.3), "khung {i}");
    }
}

/// Lỗi scope trong khung chép `R` (móc test) ⇒ `R` Cũ; khung kế gieo lại (F) và Hợp lệ.
#[test]
fn retained_scope_error_invalidates() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut on) = renderer(true) else {
        return;
    };
    let size = Size::new(32.0, 32.0);
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    assert_eq!(frame_of(&on).2, SceneTargetState::Valid);
    OffscreenRenderer::force_scope_error();
    let _ = on.render(&small_list(), size, 1.0, Color::BLACK, None);
    assert_eq!(
        frame_of(&on),
        (COPIED, None, SceneTargetState::Stale, 32 * 32 * 4)
    );
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    assert_eq!(
        frame_of(&on),
        (FULL, None, SceneTargetState::Valid, 32 * 32 * 4)
    );
    assert_eq!(on.resource_stats().scene_targets_created, 1);
}

/// Byte `R` theo sổ `ledger` (cache `macon.scene_target`; `None`: chưa đăng ký).
fn ledger_scene_bytes(ledger: &MemoryLedger) -> Option<u64> {
    ledger
        .memory_stats()
        .cache(crate::gpu::SCENE_TARGET_NAME, 0)
        .map(|cache| cache.held)
}

/// Lần `render` trả `Error::DeviceLost` có lý do (hợp đồng ở `docs/SDK.md`, issue #128); khác (kể cả `Ok`) ⇒ lỗi
/// nêu `what`.
fn device_error(result: Result<Image, Error>, what: &str) -> Result<(), String> {
    match result {
        Err(Error::DeviceLost(reason)) if !reason.is_empty() => Ok(()),
        other => Err(format!(
            "{what}: phải Error::DeviceLost(lý do), được {:?}",
            other.map(|_| ())
        )),
    }
}

/// Codex ed3a-r4 #1, sửa theo issue #128: mất device (móc ghi `GpuHealth` như callback của wgpu; device thật vẫn
/// chạy, xem `destroyed_device_render_returns_device_error` cho device hỏng thật) ⇒ `R` bị bỏ và trả sổ ở đầu lần
/// thử kế, và mọi lần `render` từ đó trả `Error::DeviceLost` (lần thử `Failed`, không vẽ): `R` Vắng, sổ 0 byte,
/// `scene_targets_created` không tăng.
fn device_lost_scenario() -> Result<(), String> {
    let Some(mut on) = renderer(true) else {
        return Ok(());
    };
    let err = |e: Error| e.to_string();
    let ledger = MemoryLedger::new();
    on.attach_memory(&ledger).map_err(|e| format!("{e:?}"))?;
    let size = Size::new(32.0, 16.0);
    let list = small_list();
    on.render(&list, size, 1.0, Color::BLACK, None)
        .map_err(err)?;
    check(
        frame_of(&on) == (FULL, None, SceneTargetState::Valid, 32 * 16 * 4),
        "trước khi mất device: R Hợp lệ",
    )?;
    let created = on.resource_stats().scene_targets_created;
    let buffers = on.resource_stats().buffers_created;
    on.simulate_device_lost();
    for frame in 0..3 {
        device_error(
            on.render(&list, size, 1.0, Color::BLACK, None),
            &format!("khung {frame} sau mất device"),
        )?;
        let last = on.last_frame_stats();
        check(
            last.outcome == FrameAttemptOutcome::Failed
                && last.scene_target == SceneTargetState::Absent
                && last.scene_target_bytes == 0,
            &format!(
                "khung {frame} sau mất device: {:?}, {:?}, {} byte (phải Failed, Vắng, 0 byte)",
                last.outcome, last.scene_target, last.scene_target_bytes
            ),
        )?;
        let stats = on.resource_stats();
        check(
            stats.buffers_created == buffers,
            &format!("khung {frame}: vẽ trên device đã mất"),
        )?;
        check(
            stats.scene_targets_created == created && stats.scene_target_bytes == 0,
            &format!(
                "khung {frame} sau mất device: cấp lại R (created {} → {}, {} byte)",
                created, stats.scene_targets_created, stats.scene_target_bytes
            ),
        )?;
        check(
            on.scene_ledger() == (Some(0), false) && ledger_scene_bytes(&ledger) == Some(0),
            &format!(
                "khung {frame} sau mất device: sổ/texture R {:?}",
                on.scene_ledger()
            ),
        )?;
    }
    Ok(())
}

#[test]
fn retained_device_lost_drops_the_target() {
    let _watchdog = crate::gpu::test_watchdog();
    device_lost_scenario().unwrap();
}

/// Huỷ device THẬT của `on` (`device.destroy()`) rồi `poll` để wgpu gọi callback mất device (wgpu-core 31
/// `Device::destroy` chỉ đánh dấu device không hợp lệ; callback chạy ở lần `maintain` kế, khi hàng đợi rỗng). Callback
/// chưa ghi nhận mất device ⇒ lỗi nêu `at` kèm kết quả của `poll` (Ok/Err nguyên văn) để chẩn đoán.
fn destroy_device(on: &OffscreenRenderer, at: &str) -> Result<(), String> {
    let polled = {
        let _gpu = lock_gpu();
        on.gpu.core.device.destroy();
        on.gpu.core.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(10)),
        })
    };
    check(
        on.gpu.textures.device_lost(),
        &format!("{at}: callback mất device của wgpu chưa chạy sau destroy (poll: {polled:?})"),
    )
}

/// Issue #128, device hỏng THẬT ở một cấu hình (`msaa`, cờ `R` là `retained`): `device.destroy()` (như
/// `offscreen_texture_device_loss_contract`) rồi `poll` để wgpu gọi callback mất device (wgpu-core 31
/// `Device::destroy` chỉ đánh dấu device không hợp lệ; callback chạy ở lần `maintain` kế, khi hàng đợi rỗng). Rồi
/// HAI lần `render` hợp lệ: mỗi lần trả `Error::DeviceLost`, KHÔNG panic (không
/// `catch_unwind`: panic là đỏ), bộ chọn không chạy (kiểm mất device trước mọi việc chạm device, nên nhật ký bộ chọn
/// rỗng), lần thử `Failed` với `frame_attempt_id` tăng đúng một, `R` Vắng, sổ 0 byte, không texture,
/// `scene_targets_created` không tăng. `Ok(false)`: adapter không có cấu hình này (in `SKIPPED`).
fn destroyed_device_case(msaa: Msaa, retained: bool) -> Result<bool, String> {
    let at = format!("{msaa:?}, cờ R {retained}");
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(retained)
        .with_msaa(msaa);
    let mut on = match OffscreenRenderer::new(config) {
        Ok(renderer) => renderer,
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED ({at}): {e}");
            return Ok(false);
        }
        Err(e @ Error::Unsupported(_)) if msaa != Msaa::Off => {
            eprintln!("SKIPPED ({at}): {e}");
            return Ok(false);
        }
        Err(e) => return Err(format!("{at}: tạo bộ vẽ: {e}")),
    };
    let ledger = MemoryLedger::new();
    on.attach_memory(&ledger)
        .map_err(|e| format!("{at}: {e:?}"))?;
    let size = Size::new(32.0, 16.0);
    let list = small_list();
    on.render(&list, size, 1.0, Color::BLACK, None)
        .map_err(|e| format!("{at}: trước destroy: {e}"))?;
    let want = if retained {
        SceneTargetState::Valid
    } else {
        SceneTargetState::Absent
    };
    check(
        on.last_frame_stats().scene_target == want,
        &format!("{at}: trước destroy: R phải {want:?}"),
    )?;
    let created = on.resource_stats().scene_targets_created;
    destroy_device(&on, &at)?;
    for attempt in 1..=2 {
        let what = format!("{at}: lần render {attempt} sau destroy");
        let before = on.last_frame_stats().frame_attempt_id;
        scene_select_log::start();
        let result = on.render(&list, size, 1.0, Color::BLACK, None);
        let selected = scene_select_log::take();
        device_error(result, &what)?;
        check(
            selected.is_empty(),
            &format!("{what}: bộ chọn đã chạy ({selected:?}): render chạm device trước khi kiểm"),
        )?;
        let last = on.last_frame_stats();
        check(
            last.outcome == FrameAttemptOutcome::Failed
                && last.frame_attempt_id == before + 1
                && last.presented_frame_id.is_none()
                && last.scene_target == SceneTargetState::Absent
                && last.scene_target_bytes == 0,
            &format!(
                "{what}: FrameStats {:?}, id {} (trước {before}), present {:?}, R {:?} {} byte",
                last.outcome,
                last.frame_attempt_id,
                last.presented_frame_id,
                last.scene_target,
                last.scene_target_bytes
            ),
        )?;
        let stats = on.resource_stats();
        // Cờ tắt: cache `R` chưa từng đăng ký trong sổ (`None`).
        let books = if retained {
            on.scene_ledger() == (Some(0), false) && ledger_scene_bytes(&ledger) == Some(0)
        } else {
            on.scene_ledger() == (None, false) && ledger_scene_bytes(&ledger).is_none()
        };
        check(
            stats.scene_targets_created == created && stats.scene_target_bytes == 0 && books,
            &format!(
                "{what}: R sau destroy: created {} (trước {created}), {} byte, {:?}",
                stats.scene_targets_created,
                stats.scene_target_bytes,
                on.scene_ledger()
            ),
        )?;
    }
    Ok(true)
}

/// [`destroyed_device_case`] ở `Msaa::Off` và `Msaa::X4` (nếu adapter có), mỗi mức với cờ `R` bật và tắt. Cả bốn
/// đều phải chạy khi có adapter, trừ `X4` khi adapter không vẽ được 4 mẫu.
fn destroyed_device_scenario() -> Result<(), String> {
    for msaa in [Msaa::Off, Msaa::X4] {
        for retained in [true, false] {
            let ran = destroyed_device_case(msaa, retained)?;
            if !ran && msaa == Msaa::Off {
                return Ok(());
            }
        }
    }
    Ok(())
}

#[test]
fn destroyed_device_render_returns_device_error() {
    let _watchdog = crate::gpu::test_watchdog();
    destroyed_device_scenario().unwrap();
}

/// Codex fix128-r1 #3: mức `GpuTimings` trên device huỷ THẬT. `Gpu::begin_attempt` tạo timer GPU (`FrameTimer::new`:
/// query set, buffer) ở lần thử đầu có `GpuTimings`, nên kiểm mất device phải chạy TRƯỚC nó. Hai cách tới
/// `GpuTimings` khi chưa có timer: `late` = bộ vẽ ở `Counters` vẽ một lần, device bị huỷ, RỒI mới bật `GpuTimings`;
/// không `late` = bộ vẽ dựng ở `GpuTimings`, device bị huỷ trước lần vẽ đầu. Cả hai: hai lần `render` hợp lệ đều
/// `Error::DeviceLost`, không panic, lần thử `Failed`, và bộ đếm `cfg(test)` `Gpu::frame_timer_inits` (số lần GỌI
/// `FrameTimer::new`, đếm cả khi adapter không có `TIMESTAMP_QUERY`) vẫn 0, không có vòng timer
/// (`frame_timer_pairs` là `None`). Quan sát trực tiếp lời gọi tạo timer, không phụ thuộc năng lực timestamp của
/// adapter. `Ok(false)`: không có adapter (in `SKIPPED`).
fn destroyed_device_timer_case(late: bool) -> Result<bool, String> {
    let at = if late {
        "Counters, GpuTimings bật sau destroy"
    } else {
        "dựng ở GpuTimings"
    };
    let level = if late {
        ProfileLevel::Counters
    } else {
        ProfileLevel::GpuTimings
    };
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_profile_level(level);
    let mut on = match OffscreenRenderer::new(config) {
        Ok(renderer) => renderer,
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED ({at}): {e}");
            return Ok(false);
        }
        Err(e) => return Err(format!("{at}: tạo bộ vẽ: {e}")),
    };
    let size = Size::new(32.0, 16.0);
    let list = small_list();
    if late {
        on.render(&list, size, 1.0, Color::BLACK, None)
            .map_err(|e| format!("{at}: trước destroy: {e}"))?;
    }
    check(
        on.gpu.frame_timer_inits == 0 && on.gpu.frame_timer_pairs().is_none(),
        &format!(
            "{at}: trước destroy đã có timer GPU (frame_timer_inits {})",
            on.gpu.frame_timer_inits
        ),
    )?;
    destroy_device(&on, at)?;
    if late {
        on.set_profile_level(ProfileLevel::GpuTimings);
    }
    for attempt in 1..=2 {
        let what = format!("{at}: lần render {attempt} sau destroy");
        let before = on.last_frame_stats().frame_attempt_id;
        device_error(on.render(&list, size, 1.0, Color::BLACK, None), &what)?;
        check(
            on.gpu.frame_timer_inits == 0 && on.gpu.frame_timer_pairs().is_none(),
            &format!(
                "{what}: render tạo timer GPU trên device đã mất (frame_timer_inits {})",
                on.gpu.frame_timer_inits
            ),
        )?;
        let last = on.last_frame_stats();
        check(
            last.outcome == FrameAttemptOutcome::Failed
                && last.frame_attempt_id == before + 1
                && last.presented_frame_id.is_none(),
            &format!(
                "{what}: FrameStats {:?}, id {} (trước {before}), present {:?}",
                last.outcome, last.frame_attempt_id, last.presented_frame_id
            ),
        )?;
    }
    Ok(true)
}

/// [`destroyed_device_timer_case`] với cả hai cách tới `GpuTimings`.
fn destroyed_device_timer_scenario() -> Result<(), String> {
    for late in [true, false] {
        if !destroyed_device_timer_case(late)? {
            return Ok(());
        }
    }
    Ok(())
}

#[test]
fn destroyed_device_render_creates_no_gpu_timer() {
    let _watchdog = crate::gpu::test_watchdog();
    destroyed_device_timer_scenario().unwrap();
}

/// Codex ed3a-r4 #2: sự kiện đầu lần thử (hạn mức tụt, mất device) được xử lý cả khi `render` trả lỗi TRƯỚC
/// khi vẽ: thiếu `TextSystem` (`Error::Font`), kích thước sai (`Error::InvalidSize`), thiếu ngân sách CPU
/// (`Error::Budget`, nhánh không qua thang đuổi nên không gì khác thả `R`). Mỗi lần: đúng một lần [thả texture,
/// trả byte], `R` Vắng, sổ 0 byte. Mất device thắng lỗi ngân sách (issue #128: `Error::DeviceLost`, kiểm trước mọi việc
/// chạm device), và mọi lần vẽ hợp lệ sau đó cũng trả `Error::DeviceLost` mà không cấp lại `R`.
fn early_return_scenario() -> Result<(), String> {
    let Some(mut on) = renderer(true) else {
        return Ok(());
    };
    let mut ledger = MemoryLedger::new();
    on.attach_memory(&ledger).map_err(|e| format!("{e:?}"))?;
    let size = Size::new(256.0, 256.0);
    let list = small_list();
    let mut with_text = small_list();
    with_text.push_text(TextPrimitive::new(
        Point::new(2.0, 10.0),
        "x",
        Color::WHITE,
        TextStyle::new(8.0),
    ));
    let dropped = |on: &OffscreenRenderer, ledger: &MemoryLedger, what: &str| {
        one_drop_in_order(&scene_drop_log::take(), what)?;
        let stats = on.last_frame_stats();
        check(
            on.scene_ledger() == (Some(0), false)
                && ledger_scene_bytes(ledger) == Some(0)
                && on.resource_stats().scene_target_bytes == 0
                && stats.scene_target == SceneTargetState::Absent
                && stats.scene_target_bytes == 0,
            &format!("{what}: R còn ({:?})", on.scene_ledger()),
        )
    };

    // Hạn mức tụt, rồi lần thử lỗi trước khi vẽ (hai đường trả sớm).
    let invalid: [(&str, &DisplayList, Size); 2] = [
        ("thiếu TextSystem", &with_text, size),
        ("kích thước sai", &list, Size::new(0.0, 0.0)),
    ];
    for (what, bad_list, bad_size) in invalid {
        seed_scene(&mut on, size)?;
        ledger.set_memory_pressure(MemoryPressure::Hidden);
        scene_drop_log::start();
        let result = on.render(bad_list, bad_size, 1.0, Color::BLACK, None);
        check(
            matches!(result, Err(Error::Font(_) | Error::InvalidSize(_))),
            &format!(
                "{what}: phải lỗi trước khi vẽ, được {:?}",
                result.map(|_| ())
            ),
        )?;
        dropped(&on, &ledger, &format!("hạn mức tụt + {what}"))?;
        ledger.set_memory_pressure(MemoryPressure::Normal);
    }

    // Mất device, rồi lần thử thiếu ngân sách CPU (GPU đủ nên thang đuổi không chạy).
    seed_scene(&mut on, size)?;
    let created = on.resource_stats().scene_targets_created;
    let buffers = on.resource_stats().buffers_created;
    on.simulate_device_lost();
    on.set_budget(ResourceBudget::new(1 << 40, 1024));
    scene_drop_log::start();
    device_error(
        on.render(&list, size, 1.0, Color::BLACK, None),
        "mất device + thiếu ngân sách CPU",
    )?;
    dropped(&on, &ledger, "mất device + thiếu ngân sách CPU")?;
    on.set_budget(ResourceBudget::default());
    for frame in 0..2 {
        let what = format!("khung {frame} sau mất device");
        device_error(on.render(&list, size, 1.0, Color::BLACK, None), &what)?;
        check(
            on.resource_stats().buffers_created == buffers,
            &format!("{what}: vẽ trên device đã mất"),
        )?;
        let last = on.last_frame_stats();
        check(
            last.scene_target == SceneTargetState::Absent
                && last.scene_target_bytes == 0
                && on.resource_stats().scene_targets_created == created,
            &format!("{what}: {:?}, cấp lại R?", last.scene_target),
        )?;
    }
    Ok(())
}

#[test]
fn retained_early_return_handles_frame_events() {
    let _watchdog = crate::gpu::test_watchdog();
    early_return_scenario().unwrap();
}

/// Đột biến trên bộ vẽ thật: bỏ xử lý sự kiện đầu lần thử trước các đường trả sớm (`NoEventsBeforeEarlyReturn`,
/// Codex ed3a-r4) và bỏ kiểm mất device đầu lần thử (`NoDeviceCheck`, issue #128: `render` vẫn trả
/// `Error::DeviceLost` nhờ lần kiểm ở cuối lần thử, issue #202, nhưng đã vẽ) phải làm kịch bản đỏ. `NoDeviceCheck` chỉ chạy với mất device giả lập: trên device huỷ thật, bỏ kiểm
/// làm wgpu panic (đột biến tay, ghi ở `changes/fix128-device-lost.md`). Kiểm mất device SAU `begin_attempt`
/// (`DeviceCheckAfterBeginAttempt`) chạy trên device huỷ thật ở `GpuTimings`: vẫn trả `Error::DeviceLost` nhưng đã gọi
/// `FrameTimer::new`, bộ đếm `frame_timer_inits` phải bắt. `ReallocateAfterDeviceLost` không còn
/// kiểm được qua `render`: sau mất device `render` trả lỗi trước bộ chọn; chốt "device mất" của máy trạng thái giữ
/// test CPU (`gpu/retained/tests.rs`).
#[test]
fn device_lost_and_early_return_mutations_are_caught_on_the_gpu() {
    use crate::gpu::{MUTATION, Mutation};
    let _watchdog = crate::gpu::test_watchdog();
    if renderer(true).is_none() {
        return;
    }
    type Scenario = fn() -> Result<(), String>;
    // `(đột biến, kịch bản, chuỗi lỗi phải chứa)`; chuỗi rỗng: lỗi nào cũng được.
    let cases: [(Mutation, Scenario, &str); 4] = [
        (
            Mutation::NoDeviceCheck,
            device_lost_scenario,
            "vẽ trên device đã mất",
        ),
        (
            Mutation::NoDeviceCheck,
            early_return_scenario,
            "vẽ trên device đã mất",
        ),
        (
            Mutation::NoEventsBeforeEarlyReturn,
            early_return_scenario,
            "",
        ),
        (
            Mutation::DeviceCheckAfterBeginAttempt,
            destroyed_device_timer_scenario,
            "render tạo timer GPU",
        ),
    ];
    for (m, scenario, needle) in cases {
        MUTATION.with(|c| c.set(m));
        let result = scenario();
        MUTATION.with(|c| c.set(Mutation::None));
        let err = result.expect_err(&format!("đột biến {m:?} không bị bắt"));
        eprintln!("{m:?}: {err}");
        assert!(
            err.contains(needle),
            "đột biến {m:?} bị bắt sai chỗ (thiếu {needle:?}): {err}"
        );
    }
}

/// Atlas glyph đầy giữa khung (`NeedsRetry(AtlasReset)`): lần vẽ đầu làm `R` Cũ, lần vẽ lại (khung riêng của
/// máy trạng thái) gieo lại, ảnh bằng oracle.
#[test]
fn retained_atlas_retry_reseeds() {
    use crate::display_list::TextPrimitive;
    use crate::gpu::damage_tests::FONT;
    use crate::text::TextStyle;
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut on, mut off)) = pair() else {
        return;
    };
    let mut text_on = TextSystem::with_font_data(FONT.to_vec()).unwrap();
    let mut text_off = TextSystem::with_font_data(FONT.to_vec()).unwrap();
    let size = Size::new(48.0, 32.0);
    let mut list = small_list();
    on.render(&list, size, 1.0, Color::BLACK, Some(&mut text_on))
        .unwrap();
    list.push_text(TextPrimitive::new(
        Point::new(2.0, 10.0),
        "Đặng",
        Color::WHITE,
        TextStyle::new(14.0),
    ));
    on.gpu.fill_glyph_atlas();
    let seeds = on.resource_stats().scene_seeds;
    let a = on
        .render(&list, size, 1.0, Color::BLACK, Some(&mut text_on))
        .unwrap();
    let b = off
        .render(&list, size, 1.0, Color::BLACK, Some(&mut text_off))
        .unwrap();
    same(&a, &b, "atlas đầy");
    assert_eq!(
        on.resource_stats().scene_seeds,
        seeds + 2,
        "vẽ lại là khung F thứ hai"
    );
    assert_eq!(frame_of(&on).2, SceneTargetState::Valid);
}

/// Primitive bị bỏ vì ngân sách: `R` đã bị thả TRƯỚC hình đầu tiên bị bỏ (nhật ký: `Shed` trước `Deny`),
/// khung lỗi `Budget` như trước; trả ngân sách ⇒ khung kế F.
fn dropped_rects_scenario() -> Result<(), String> {
    let Some(mut on) = renderer(true) else {
        return Ok(());
    };
    let size = Size::new(16.0, 16.0);
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .map_err(|e| e.to_string())?;
    const MIB: u64 = 1024 * 1024;
    on.set_budget(ResourceBudget::new(8 * MIB, 8 * MIB));
    // Mọi hình nằm trong khung 16 × 16: hình ngoài khung không xin chỗ nên không bao giờ bị bỏ.
    let mut big = DisplayList::new();
    for i in 0..200_000 {
        let (x, y) = ((i % 5) as f32 * 3.0, (i / 5 % 5) as f32 * 3.0);
        big.push_rect(rect(x, y, 2.0, 2.0, Color::rgb(0.3, 0.7, 0.4)));
    }
    admit_log::start();
    let result = on.render(&big, size, 1.0, Color::BLACK, None);
    let log = admit_log::take();
    check(matches!(result, Err(Error::Budget(_))), "phải lỗi Budget")?;
    check(
        on.resource_stats().diagnostics.rects_dropped > 0,
        "phải có hình bị bỏ",
    )?;
    shed_before(&log, |s| s == Step::Deny(AdmitItem::Rect))?;
    never_over(&log)?;
    check(
        on.scene_ledger() == (Some(0), false),
        "R phải bị bỏ trước primitive",
    )?;
    on.set_budget(ResourceBudget::default());
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .map_err(|e| e.to_string())?;
    check(
        frame_of(&on) == (FULL, None, SceneTargetState::Valid, 16 * 16 * 4),
        "trả ngân sách phải F",
    )
}

#[test]
fn retained_dropped_primitives_shed_the_target_first() {
    let _watchdog = crate::gpu::test_watchdog();
    dropped_rects_scenario().unwrap();
}

/// Chữ dài bị cắt trước khi dàn (ký tự vượt chỗ còn lại kể cả khi thả `R`) khi `R` góp vào phần thiếu GPU:
/// ký tự bị cắt cũng xin chỗ qua phép nhận chỗ, nên `R` bị thả TRƯỚC (nhật ký: `Shed` trước `Deny(Glyph)`
/// đầu tiên), tổng GPU không vượt trần lúc nào.
fn cut_text_scenario() -> Result<(), String> {
    use crate::gpu::damage_tests::FONT;
    let Some(mut on) = renderer(true) else {
        return Ok(());
    };
    let mut text = TextSystem::with_font_data(FONT.to_vec()).unwrap();
    let size = Size::new(256.0, 256.0);
    let err = |e: Error| e.to_string();
    on.render(&small_list(), size, 1.0, Color::BLACK, Some(&mut text))
        .map_err(err)?;
    check(
        frame_of(&on) == (FULL, None, SceneTargetState::Valid, R256),
        "khung đầu phải F",
    )?;
    // Phần giữ (gồm `R`) + đích + buffer đọc về + 8 KiB: chỗ instance khi giữ `R` cỡ 8 KiB (128 instance),
    // khi thả `R` thêm 256 KiB (4.096 instance). Chuỗi 10.000 ký tự vượt cả hai nên bị cắt trước khi dàn.
    let held = on.resource_stats().gpu_bytes_held;
    on.set_budget(ResourceBudget::new(held + 2 * R256 + 8 * 1024, 1 << 30));
    let mut list = small_list();
    list.push_text(TextPrimitive::new(
        Point::new(2.0, 20.0),
        "a".repeat(10_000),
        Color::WHITE,
        TextStyle::new(14.0),
    ));
    admit_log::start();
    let _ = on.render(&list, size, 1.0, Color::BLACK, Some(&mut text));
    let log = admit_log::take();
    check(
        on.resource_stats().diagnostics.over_budget > 0,
        "phải có ký tự bị cắt",
    )?;
    shed_before(&log, |s| s == Step::Deny(AdmitItem::Glyph))?;
    never_over(&log)
}

#[test]
fn retained_cut_text_sheds_the_target_first() {
    let _watchdog = crate::gpu::test_watchdog();
    cut_text_scenario().unwrap();
}

/// Atlas màu (4 MiB, tạo lười ở glyph màu đầu tiên) chỉ vừa khi không có `R` (Codex ed3a-r1 #1): `R` bị thả
/// TRƯỚC khi tạo atlas (nhật ký: `Shed` trước `Grant(ColorAtlas)`), tổng GPU không vượt trần lúc nào; không
/// glyph nào bị bỏ, ảnh và chẩn đoán bằng bộ vẽ cờ tắt.
fn color_atlas_scenario() -> Result<(), String> {
    let Some((mut on, mut off)) = pair() else {
        return Ok(());
    };
    let mut text_on = TextSystem::with_font_data(EMOJI.to_vec()).unwrap();
    let mut text_off = TextSystem::with_font_data(EMOJI.to_vec()).unwrap();
    let size = Size::new(256.0, 256.0);
    let mut list = small_list();
    list.push_text(TextPrimitive::new(
        Point::new(4.0, 30.0),
        "😀",
        Color::BLACK,
        TextStyle::new(24.0),
    ));
    let err = |e: Error| e.to_string();
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .map_err(err)?;
    check(
        frame_of(&on) == (FULL, None, SceneTargetState::Valid, R256),
        "R phải Hợp lệ trước",
    )?;
    // Bộ vẽ cờ tắt đã có atlas màu: phần giữ của nó là phần giữ của bộ vẽ có `R` sau khi tạo atlas, trừ `R`.
    off.render(&list, size, 1.0, Color::BLACK, Some(&mut text_off))
        .map_err(err)?;
    let held = off.resource_stats().gpu_bytes_held;
    // Đích + buffer đọc về + 64 KiB cho instance: atlas vừa, atlas + `R` (256 KiB) thì không.
    let budget = ResourceBudget::new(held + 2 * R256 + 64 * 1024, 1 << 30);
    on.set_budget(budget);
    off.set_budget(budget);
    admit_log::start();
    let a = on.render(&list, size, 1.0, Color::BLACK, Some(&mut text_on));
    let log = admit_log::take();
    let b = off
        .render(&list, size, 1.0, Color::BLACK, Some(&mut text_off))
        .map_err(err)?;
    let a = a.map_err(err)?;
    check(a.max_channel_diff(&b) == Some(0), "ảnh khác bộ vẽ cờ tắt")?;
    shed_before(&log, |s| s == Step::Grant(AdmitItem::ColorAtlas))?;
    never_over(&log)?;
    let (s_on, s_off) = (on.resource_stats(), off.resource_stats());
    check(
        s_on.diagnostics == s_off.diagnostics,
        "glyph bị bỏ thay vì R",
    )?;
    check(s_on.diagnostics.glyphs_dropped == 0, "glyph bị bỏ")?;
    check(
        s_on.gpu_bytes_held == s_off.gpu_bytes_held,
        "phải có atlas màu và không còn R",
    )?;
    check(!on.scene_ledger().1, "R phải bị thả")?;
    Ok(())
}

#[test]
fn retained_target_is_shed_before_the_color_atlas() {
    let _watchdog = crate::gpu::test_watchdog();
    color_atlas_scenario().unwrap();
}

/// Texture viewport không vừa kể cả khi thả `R` (`R` góp vào phần thiếu GPU): `R` bị thả TRƯỚC khi viewport
/// bị bỏ (nhật ký: `Shed` trước `Deny(Viewport)`), chẩn đoán bằng bộ vẽ cờ tắt. Sau khi dựng, `R` vừa trở lại
/// (viewport đã bị bỏ) nên bộ chọn có thể cấp lại `R`; khung có primitive bị bỏ nên `R` không Hợp lệ.
fn denied_viewport_scenario() -> Result<(), String> {
    let Some((mut on, mut off)) = pair() else {
        return Ok(());
    };
    let size = Size::new(256.0, 256.0);
    let plain = small_list();
    let mut content = DisplayList::new();
    content.push_rect(rect(2.0, 2.0, 30.0, 30.0, Color::rgb(0.9, 0.5, 0.1)));
    let mut with_viewport = small_list();
    // 300 × 300 × 4 = 360.000 byte > `R` (256 KiB) + 8 KiB.
    with_viewport.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(300.0, 300.0)),
        Color::rgb(0.1, 0.1, 0.4),
        content,
    ));
    let err = |e: Error| e.to_string();
    on.render(&plain, size, 1.0, Color::BLACK, None)
        .map_err(err)?;
    let budget = tight_budget(&mut off, &plain, R256 + 8 * 1024);
    on.set_budget(budget);
    off.set_budget(budget);
    admit_log::start();
    let a = on.render(&with_viewport, size, 1.0, Color::BLACK, None);
    let log = admit_log::take();
    let b = off.render(&with_viewport, size, 1.0, Color::BLACK, None);
    check(
        matches!((&a, &b), (Err(Error::Budget(_)), Err(Error::Budget(_)))),
        "viewport bị bỏ ⇒ lỗi Budget ở cả hai",
    )?;
    shed_before(&log, |s| s == Step::Deny(AdmitItem::Viewport))?;
    never_over(&log)?;
    check(
        on.resource_stats().diagnostics == off.resource_stats().diagnostics,
        "chẩn đoán khác bộ vẽ cờ tắt",
    )?;
    check(
        on.last_frame_stats().scene_target != SceneTargetState::Valid,
        "khung có viewport bị bỏ mà R Hợp lệ",
    )
}

#[test]
fn retained_target_is_shed_before_a_viewport_is_denied() {
    let _watchdog = crate::gpu::test_watchdog();
    denied_viewport_scenario().unwrap();
}

/// Đột biến của phép nhận chỗ trên đường thật: mỗi đột biến làm ít nhất một kịch bản (atlas màu, hình bị bỏ,
/// viewport bị bỏ) đỏ.
#[test]
fn admission_mutations_are_caught_on_the_gpu() {
    use crate::gpu::{MUTATION, Mutation};
    let _watchdog = crate::gpu::test_watchdog();
    if renderer(true).is_none() {
        return;
    }
    for m in [
        Mutation::AdmitAfterCreate,
        Mutation::AdmitCountsScene,
        Mutation::ShedAfterDeny,
    ] {
        MUTATION.with(|c| c.set(m));
        let errors = [
            color_atlas_scenario(),
            dropped_rects_scenario(),
            denied_viewport_scenario(),
            cut_text_scenario(),
        ];
        MUTATION.with(|c| c.set(Mutation::None));
        let caught: Vec<_> = errors.iter().filter_map(|r| r.as_ref().err()).collect();
        eprintln!("{m:?}: {caught:?}");
        assert!(!caught.is_empty(), "đột biến {m:?} không bị bắt");
    }
}

/// Mô hình trên GPU (khung ngẫu nhiên, ngân sách ngẫu nhiên): bộ vẽ có `R` bỏ ĐÚNG những gì bộ vẽ cờ tắt bỏ
/// (oracle: không có `R` thì bỏ chỉ khi không vừa kể cả khi không có `R`), cùng kết quả và ảnh; sau mỗi khung
/// nhật ký không có bước vượt trần, và khung bắt đầu với `R` mà có bước bị bỏ thì `R` bị thả trước. Mỗi hạt
/// một cặp bộ vẽ mới và một list cố định (hình + có thể emoji cần atlas màu); chỉ ngân sách đổi theo khung
/// (list đổi mỗi khung thì damage lớn liên tục ⇒ đi D `LargeDamageStreak`, `R` không được cấp lại).
#[test]
fn retained_random_budgets_drop_exactly_like_direct() {
    use crate::damage::model::Rng;
    let _watchdog = crate::gpu::test_watchdog();
    let size = Size::new(128.0, 96.0);
    let r_bytes: u64 = 128 * 96 * 4;
    let (mut sheds, mut denies, mut held_frames) = (0, 0, 0);
    for seed in 0..24_u64 {
        let Some((mut on, mut off)) = pair() else {
            return;
        };
        let mut text_on = TextSystem::with_font_data(EMOJI.to_vec()).unwrap();
        let mut text_off = TextSystem::with_font_data(EMOJI.to_vec()).unwrap();
        let mut rng = Rng::new(9_100 + seed);
        let n = rng.below(2_500);
        let mut list = grid(n, 40);
        if rng.below(2) == 0 {
            list.push_text(TextPrimitive::new(
                Point::new(4.0, 40.0),
                "😀😂",
                Color::BLACK,
                TextStyle::new(20.0),
            ));
        }
        for frame in 0..6 {
            let at = format!("hạt {seed} khung {frame}");
            // Khung chẵn: ngân sách rộng (cấp lại `R`); khung lẻ: hẹp quanh nhu cầu + `R`.
            let budget = if frame % 2 == 0 {
                ResourceBudget::default()
            } else {
                let held = off.resource_stats().gpu_bytes_held;
                let atlas = if rng.below(4) == 0 { 4 << 20 } else { 0 };
                let range = n as u64 * 64 + 256 + r_bytes + atlas;
                let slack = rng.next_u64() % range;
                ResourceBudget::new(held + 2 * r_bytes + slack, 1 << 30)
            };
            on.set_budget(budget);
            off.set_budget(budget);
            let had_scene = on.resource_stats().scene_target_bytes > 0;
            admit_log::start();
            let a = on.render(&list, size, 1.0, Color::BLACK, Some(&mut text_on));
            let log = admit_log::take();
            let b = off.render(&list, size, 1.0, Color::BLACK, Some(&mut text_off));
            match (&a, &b) {
                (Ok(a), Ok(b)) => same(a, b, &at),
                (Err(Error::Budget(_)), Err(Error::Budget(_))) => {}
                _ => panic!(
                    "{at}: kết quả khác nhau: {:?} / {:?}",
                    a.as_ref().err(),
                    b.as_ref().err()
                ),
            }
            assert_eq!(
                on.resource_stats().diagnostics,
                off.resource_stats().diagnostics,
                "{at}: bộ vẽ có R bỏ khác bộ vẽ cờ tắt"
            );
            never_over(&log).unwrap_or_else(|e| panic!("{at}: {e}"));
            let deny = log.first(|s| matches!(s, Step::Deny(_)));
            if had_scene && deny.is_some() {
                shed_before(&log, |s| matches!(s, Step::Deny(_)))
                    .unwrap_or_else(|e| panic!("{at}: {e}"));
            }
            held_frames += usize::from(had_scene && frame % 2 == 1);
            sheds += log.count(|s| s == Step::Shed);
            denies += usize::from(deny.is_some());
        }
    }
    eprintln!(
        "khung hẹp bắt đầu với R: {held_frames}; khung có bước bị bỏ: {denies}; lần thả R: {sheds}"
    );
    assert!(
        sheds >= 10 && denies > 0,
        "mô hình không phủ thả R / bỏ bước"
    );
}

/// Texture của ứng dụng chỉ vừa khi không có `R`: `R` bị thả TRƯỚC khi tạo (nhánh `Gpu::with_texture_budget`,
/// changes/E-D3.md 9.2 (5)).
#[test]
fn retained_target_is_shed_before_an_app_texture() {
    use crate::graphics::image::DecodedImage;
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut on) = renderer(true) else {
        return;
    };
    let size = Size::new(256.0, 256.0);
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    let held = on.resource_stats().gpu_bytes_held;
    assert_eq!(on.resource_stats().scene_target_bytes, R256);
    // Texture 128 × 128 (64 KiB) vừa phần giữ trừ `R`, không vừa khi còn `R`.
    let tex = 128 * 128 * 4;
    on.set_budget(ResourceBudget::new(held - R256 + tex + 1024, 1 << 30));
    let image = DecodedImage::from_rgba8(128, 128, vec![200; tex as usize]).unwrap();
    admit_log::start();
    let texture = on.create_texture(&image);
    let log = admit_log::take();
    assert!(texture.is_ok(), "{texture:?}");
    shed_before(&log, |s| s == Step::Grant(AdmitItem::AppTexture)).unwrap();
    never_over(&log).unwrap();
    assert!(!on.scene_ledger().1);
    assert_eq!(on.resource_stats().scene_target_bytes, 0);
}

/// Như trên cho lưới 3D: `R` bị thả TRƯỚC khi tạo, qua cùng phép nhận chỗ. Lưới đã huỷ trả byte ngay sau lần vẽ kế
/// tiếp, vì lần vẽ đó chờ GPU để đọc ảnh.
#[test]
fn retained_target_is_shed_before_an_app_mesh() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut on) = renderer(true) else {
        return;
    };
    let size = Size::new(256.0, 256.0);
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    let held = on.resource_stats().gpu_bytes_held;
    assert_eq!(on.resource_stats().scene_target_bytes, R256);
    let cube = crate::graphics::scene3d::tests::cube(1.0);
    let bytes = cube.gpu_bytes();
    on.set_budget(ResourceBudget::new(held - R256 + bytes, 1 << 30));
    admit_log::start();
    let mesh = on.create_mesh(&cube);
    let log = admit_log::take();
    shed_before(&log, |s| s == Step::Grant(AdmitItem::AppMesh)).unwrap();
    never_over(&log).unwrap();
    assert_eq!(on.resource_stats().scene_target_bytes, 0);
    assert_eq!(on.resource_stats().gpu_bytes_held, held - R256 + bytes);

    on.set_budget(ResourceBudget::default());
    on.destroy_mesh(mesh.unwrap()).unwrap();
    let before = on.resource_stats();
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    let after = on.resource_stats();
    assert_eq!(
        after.gpu_bytes_held - after.scene_target_bytes,
        before.gpu_bytes_held - before.scene_target_bytes - bytes
    );
}

/// Lỗi cấp `R` (Codex ed3a-r1 #3; móc giả lỗi scope ở lần thử VỪA cấp `R`): `R` bị thả và trả sổ (Vắng),
/// `RETRY_AFTER_FRAMES` khung kế đi D `NoBudget` mà không cấp lại, khung sau đó cấp lại và F; ảnh mọi khung
/// bằng bộ vẽ cờ tắt. Đổi `ResourceBudget` trong lúc chờ ⇒ cấp lại ngay. Lỗi ở lần thử ghi vào `R` đã có thì
/// vẫn Cũ (`retained_scope_error_invalidates`).
#[test]
fn retained_allocation_failure_drops_and_waits() {
    use crate::gpu::RETRY_AFTER_FRAMES;
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut on, mut off)) = pair() else {
        return;
    };
    let ledger = MemoryLedger::new();
    on.attach_memory(&ledger).unwrap();
    let size = Size::new(32.0, 24.0);
    let bytes = 32 * 24 * 4;
    let list = small_list();
    let held = || {
        let stats = ledger.memory_stats();
        let cache = stats.cache(crate::gpu::SCENE_TARGET_NAME, 0).unwrap();
        (cache.held, cache.min_bytes)
    };
    for round in 0..2 {
        OffscreenRenderer::force_scope_error();
        let _ = on.render(&list, size, 1.0, Color::BLACK, None);
        assert_eq!(
            frame_of(&on),
            (FULL, None, SceneTargetState::Absent, 0),
            "vòng {round}: lỗi ở lần thử vừa cấp R ⇒ Vắng"
        );
        assert_eq!(on.scene_ledger(), (Some(0), false));
        assert_eq!(held(), (0, 0));
        let created = on.resource_stats().scene_targets_created;
        let waits = if round == 0 { RETRY_AFTER_FRAMES } else { 1 };
        for n in 0..waits {
            if round == 1 {
                // Đổi ngân sách trong lúc chờ: hết chờ.
                on.set_budget(ResourceBudget::new(1 << 40, 1 << 40));
            }
            let a = on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
            let b = off.render(&list, size, 1.0, Color::BLACK, None).unwrap();
            same(&a, &b, &format!("vòng {round} khung chờ {n}"));
            if round == 0 {
                assert_eq!(
                    frame_of(&on),
                    (
                        DIRECT,
                        Some(DirectReason::NoBudget),
                        SceneTargetState::Absent,
                        0
                    ),
                    "khung chờ {n}"
                );
                assert_eq!(on.resource_stats().scene_targets_created, created);
            }
        }
        if round == 0 {
            on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
        }
        assert_eq!(
            frame_of(&on),
            (FULL, None, SceneTargetState::Valid, bytes),
            "vòng {round}: cấp lại"
        );
        assert_eq!(held(), (bytes, bytes));
        // Đưa `R` về Vắng mà khung kế (cùng cỡ) cấp lại: đổi cỡ đi rồi về (hai khung D `Resizing`).
        on.render(&list, Size::new(33.0, 24.0), 1.0, Color::BLACK, None)
            .unwrap();
        on.render(&list, size, 1.0, Color::BLACK, None).unwrap();
        assert_eq!(frame_of(&on).2, SceneTargetState::Absent);
    }
}

/// Tắt cờ khi đang giữ `R` ⇒ khung đó D `Disabled`, `R` Vắng, sổ trả byte; bật lại ⇒ F.
#[test]
fn retained_disable_drops_and_enable_reseeds() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut on) = renderer(true) else {
        return;
    };
    let ledger = MemoryLedger::new();
    on.attach_memory(&ledger).unwrap();
    let layer_held = || {
        ledger
            .memory_stats()
            .kind(CacheKind::GpuLayer)
            .unwrap()
            .held
    };
    let size = Size::new(20.0, 20.0);
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    assert_eq!(layer_held(), 20 * 20 * 4);
    on.set_retained_target(false);
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    assert_eq!(
        frame_of(&on),
        (
            DIRECT,
            Some(DirectReason::Disabled),
            SceneTargetState::Absent,
            0
        )
    );
    assert_eq!(
        on.scene_ledger(),
        (None, false),
        "tắt cờ: bỏ R, hủy đăng ký"
    );
    assert_eq!(layer_held(), 0, "sổ phải nhận lại byte của R");
    on.set_retained_target(true);
    on.render(&small_list(), size, 1.0, Color::BLACK, None)
        .unwrap();
    assert_eq!(
        frame_of(&on),
        (FULL, None, SceneTargetState::Valid, 20 * 20 * 4)
    );
}

/// Đưa `on` tới `R` Hợp lệ ở cỡ `size` (tối đa 3 khung: đổi cỡ, cấp, gieo).
fn seed_scene(on: &mut OffscreenRenderer, size: Size) -> Result<(), String> {
    for _ in 0..3 {
        on.render(&small_list(), size, 1.0, Color::BLACK, None)
            .map_err(|e| e.to_string())?;
        if frame_of(on).2 == SceneTargetState::Valid {
            return Ok(());
        }
    }
    Err(format!("R không Hợp lệ sau 3 khung: {:?}", frame_of(on)))
}

/// Nhật ký thả `R` của bước `what` có đúng MỘT lần thả, theo thứ tự thật: `Free(b)` (thả texture) RỒI ngay
/// sau đó `Release` đúng `b` byte; ở mỗi lần trả, sổ còn giữ ≥ byte texture còn sống.
fn one_drop_in_order(log: &[DropOp], what: &str) -> Result<(), String> {
    for op in log {
        if let DropOp::Release {
            held: Some(held),
            live,
            ..
        } = *op
            && held < live
        {
            return Err(format!(
                "{what}: sổ giữ {held} < texture sống {live}: {log:?}"
            ));
        }
    }
    match log {
        [
            DropOp::Free(freed),
            DropOp::Release {
                bytes,
                held: Some(_),
                live: 0,
            },
        ] if freed == bytes && *bytes > 0 => Ok(()),
        _ => Err(format!(
            "{what}: phải đúng một lần [thả texture, trả byte]: {log:?}"
        )),
    }
}

/// Codex ed3a-r2: mọi đường thả `R` trên bộ vẽ thật (đổi cỡ, tắt cờ, hạn mức tụt, mất device, trần cứng,
/// lỗi cấp `R`, đổi sổ) thả texture TRƯỚC khi trả byte về sổ (nhật ký `cfg(test)` `gpu::scene_drop_log`), và
/// sổ không nhỏ hơn byte texture còn sống ở lần trả nào.
fn drop_order_scenario() -> Result<(), String> {
    let Some((mut on, mut off)) = pair() else {
        return Ok(());
    };
    let err = |e: Error| e.to_string();
    let mut ledger = MemoryLedger::new();
    on.attach_memory(&ledger).map_err(|e| format!("{e:?}"))?;
    let size = Size::new(256.0, 256.0);
    let other = Size::new(255.0, 256.0);
    let list = small_list();
    let gone = |on: &OffscreenRenderer, what: &str| check(!on.scene_ledger().1, what);
    seed_scene(&mut on, size)?;

    scene_drop_log::start();
    on.render(&list, other, 1.0, Color::BLACK, None)
        .map_err(err)?;
    one_drop_in_order(&scene_drop_log::take(), "đổi cỡ")?;
    gone(&on, "đổi cỡ: texture còn")?;
    seed_scene(&mut on, size)?;

    on.set_retained_target(false);
    scene_drop_log::start();
    on.render(&list, size, 1.0, Color::BLACK, None)
        .map_err(err)?;
    one_drop_in_order(&scene_drop_log::take(), "tắt cờ")?;
    check(
        on.scene_ledger() == (None, false),
        "tắt cờ: R hoặc cache còn",
    )?;
    on.set_retained_target(true);
    seed_scene(&mut on, size)?;

    ledger.set_memory_pressure(MemoryPressure::Hidden);
    scene_drop_log::start();
    on.fit_memory(crate::time::Instant::now);
    one_drop_in_order(&scene_drop_log::take(), "hạn mức tụt")?;
    gone(&on, "hạn mức tụt: texture còn")?;
    ledger.set_memory_pressure(MemoryPressure::Normal);
    seed_scene(&mut on, size)?;

    on.set_budget(tight_budget(&mut off, &list, 64 * 1024));
    scene_drop_log::start();
    on.render(&list, size, 1.0, Color::BLACK, None)
        .map_err(err)?;
    one_drop_in_order(&scene_drop_log::take(), "trần cứng")?;
    gone(&on, "trần cứng: texture còn")?;
    on.set_budget(ResourceBudget::default());
    seed_scene(&mut on, size)?;

    // Lỗi cấp `R`: đưa `R` về Vắng (đổi cỡ đi rồi về), rồi lỗi scope ở lần thử vừa cấp `R`.
    on.render(&list, other, 1.0, Color::BLACK, None)
        .map_err(err)?;
    on.render(&list, size, 1.0, Color::BLACK, None)
        .map_err(err)?;
    check(
        frame_of(&on).2 == SceneTargetState::Absent,
        "R phải Vắng trước lỗi cấp",
    )?;
    OffscreenRenderer::force_scope_error();
    scene_drop_log::start();
    let _ = on.render(&list, size, 1.0, Color::BLACK, None);
    one_drop_in_order(&scene_drop_log::take(), "lỗi cấp R")?;
    gone(&on, "lỗi cấp R: texture còn")?;
    // Đổi ngân sách: hết chờ, cấp lại ngay.
    on.set_budget(ResourceBudget::new(1 << 40, 1 << 40));
    seed_scene(&mut on, size)?;

    let next = MemoryLedger::new();
    scene_drop_log::start();
    on.attach_memory(&next).map_err(|e| format!("{e:?}"))?;
    one_drop_in_order(&scene_drop_log::take(), "đổi sổ")?;
    gone(&on, "đổi sổ: texture còn")?;
    seed_scene(&mut on, size)?;

    // Mất device (cuối cùng: trạng thái "mất" chốt lại): thả một lần ở đầu lần thử, và không cấp lại `R`.
    on.simulate_device_lost();
    scene_drop_log::start();
    let _ = on.render(&list, size, 1.0, Color::BLACK, None);
    one_drop_in_order(&scene_drop_log::take(), "mất device")
}

#[test]
fn retained_every_drop_frees_the_texture_before_release() {
    let _watchdog = crate::gpu::test_watchdog();
    drop_order_scenario().unwrap();
}

/// Đột biến `ReleaseBeforeFree` (trả byte rồi mới thả texture) làm kịch bản thứ tự thả trên GPU đỏ.
#[test]
fn drop_order_mutation_is_caught_on_the_gpu() {
    use crate::gpu::{MUTATION, Mutation};
    let _watchdog = crate::gpu::test_watchdog();
    if renderer(true).is_none() {
        return;
    }
    MUTATION.with(|c| c.set(Mutation::ReleaseBeforeFree));
    let result = drop_order_scenario();
    MUTATION.with(|c| c.set(Mutation::None));
    eprintln!("ReleaseBeforeFree: {result:?}");
    assert!(result.is_err(), "đột biến ReleaseBeforeFree không bị bắt");
}

/// Việc thêm của cờ tắt (E-D3a fix2), đo bằng bộ đếm tất định `admit_probe` (không đồng hồ): mỗi lần
/// `render` của bộ vẽ cờ tắt đọc `R` NHIỀU NHẤT một lần (đầu lần thử) và KHÔNG gọi phép nhận chỗ đầy đủ lần
/// nào, với list 400 hình + 20 hàng chữ (1.600 ký tự) + viewport có chữ, ở mức `Off` lẫn `Counters`, và cả
/// khi ngân sách hẹp làm bỏ hình/glyph. `R` không được cấp, sổ không có cache `R`. Đối chứng (bộ đếm sống):
/// bộ vẽ có `R` Hợp lệ đọc `R` và gọi phép nhận chỗ cho mỗi glyph.
fn flag_off_work_scenario() -> Result<(), String> {
    use crate::gpu::admit_probe::Work;
    use crate::gpu::damage_tests::FONT;
    let Some((mut on, mut off)) = pair() else {
        return Ok(());
    };
    let mut text_on = TextSystem::with_font_data(FONT.to_vec()).unwrap();
    let mut text_off = TextSystem::with_font_data(FONT.to_vec()).unwrap();
    let size = Size::new(256.0, 256.0);
    let mut list = grid(400, 40);
    for row in 0..20 {
        list.push_text(TextPrimitive::new(
            Point::new(0.0, 130.0 + row as f32 * 6.0),
            "0123456789abcdefghij".repeat(4),
            Color::WHITE,
            TextStyle::new(6.0),
        ));
    }
    let mut content = DisplayList::new();
    content.push_rect(rect(1.0, 1.0, 20.0, 10.0, Color::rgb(0.9, 0.5, 0.1)));
    content.push_text(TextPrimitive::new(
        Point::new(1.0, 12.0),
        "viewport",
        Color::WHITE,
        TextStyle::new(8.0),
    ));
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(180.0, 10.0), Size::new(60.0, 40.0)),
        Color::rgb(0.1, 0.1, 0.4),
        content,
    ));
    let err = |e: Error| e.to_string();
    off.render(&list, size, 1.0, Color::BLACK, Some(&mut text_off))
        .map_err(err)?;
    let held = off.resource_stats().gpu_bytes_held;
    // Đích + buffer đọc về + 16 KiB cho instance (256 instance < 400 hình + 1.600 glyph): có bước bị bỏ.
    let tight = ResourceBudget::new(held + 2 * R256 + 16 * 1024, 1 << 30);
    let cases = [
        (ProfileLevel::Off, ResourceBudget::default()),
        (ProfileLevel::Counters, ResourceBudget::default()),
        (ProfileLevel::Counters, tight),
    ];
    for (level, budget) in cases {
        off.set_profile_level(level);
        off.set_budget(budget);
        let dropped_before = off.resource_stats().diagnostics.over_budget;
        for frame in 0..3 {
            let before = Work::now();
            let result = off.render(&list, size, 1.0, Color::BLACK, Some(&mut text_off));
            let work = Work::since(before);
            check(
                work.admissions == 0 && work.scene_reads <= 1,
                &format!(
                    "cờ tắt {level:?} khung {frame}: {work:?} (phải ≤ 1 lần đọc R, 0 lần admission)"
                ),
            )?;
            if budget == ResourceBudget::default() {
                result.map_err(err)?;
            }
        }
        if budget == tight {
            check(
                off.resource_stats().diagnostics.over_budget > dropped_before,
                "ngân sách hẹp phải làm bỏ hình/glyph",
            )?;
        } else if level == ProfileLevel::Counters {
            // Hơn 1.000 instance đã dựng mà bộ đếm vẫn 0.
            check(
                off.last_frame_stats().instance_bytes > 1_000 * 64,
                "khung phải dựng hơn 1.000 instance",
            )?;
        }
    }
    check(
        off.resource_stats().scene_targets_created == 0 && off.scene_ledger() == (None, false),
        "cờ tắt mà có R hoặc cache R",
    )?;
    // Đối chứng: `R` Hợp lệ ⇒ mỗi khung đọc `R` và gọi phép nhận chỗ cho mỗi glyph (hơn 1.000 lần).
    for frame in 0..3 {
        let before = Work::now();
        on.render(&list, size, 1.0, Color::BLACK, Some(&mut text_on))
            .map_err(err)?;
        let work = Work::since(before);
        if frame > 0 {
            check(
                frame_of(&on) == (COPIED, None, SceneTargetState::Valid, R256),
                "đối chứng phải C với R Hợp lệ",
            )?;
            check(
                work.scene_reads >= 1 && work.admissions > 1_000,
                &format!("đối chứng R Hợp lệ: {work:?} (bộ đếm phải thấy việc)"),
            )?;
        }
    }
    Ok(())
}

#[test]
fn retained_flag_off_reads_the_target_at_most_once_per_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    flag_off_work_scenario().unwrap();
}

/// Đột biến bộ đếm trên đường thật: phiên `R` vắng gọi phép nhận chỗ cho mỗi glyph
/// (`AbsentUsesAdmission`), hoặc bộ vẽ bỏ cờ "`R` vắng" đầu khung và mở phiên đầy đủ cho mỗi hình/primitive
/// chữ (`AdmitEachPrimitive`, tức gọi phép nhận chỗ trong vòng lặp hình): kết quả đúng, thừa việc, phải bị bắt.
#[test]
fn flag_off_work_mutations_are_caught() {
    use crate::gpu::{MUTATION, Mutation};
    let _watchdog = crate::gpu::test_watchdog();
    if renderer(false).is_none() {
        return;
    }
    for m in [Mutation::AbsentUsesAdmission, Mutation::AdmitEachPrimitive] {
        MUTATION.with(|c| c.set(m));
        let result = flag_off_work_scenario();
        MUTATION.with(|c| c.set(Mutation::None));
        let err = result.expect_err(&format!("đột biến {m:?} không bị bộ đếm bắt"));
        eprintln!("{m:?}: {err}");
    }
}

/// Số đo (c) của E-D3a: cùng khung đi D (cờ tắt) và đi F (vẽ lên `R` + chép) ở 1920×1080 và 800×600;
/// thời gian `render` p50/p95/p99 và `encode_ns`, thứ tự ABBA. Chạy tay:
/// `cargo test --release -p macon-engine --lib retained_copy_cost -- --ignored --nocapture`.
#[test]
#[ignore = "bench: chạy tay ở bản release"]
fn retained_copy_cost() {
    use std::time::Instant as Clock;
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut on, mut off)) = pair() else {
        return;
    };
    on.set_profile_level(ProfileLevel::Timings);
    off.set_profile_level(ProfileLevel::Timings);
    eprintln!("adapter: {}", on.adapter_name());
    for (w, h) in [(1920.0, 1080.0), (800.0, 600.0)] {
        let size = Size::new(w, h);
        let list = grid(6_000, 120);
        let mut times: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
        let mut encode: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
        // Hâm nóng.
        for r in [&mut on, &mut off] {
            for _ in 0..3 {
                r.render(&list, size, 1.0, Color::BLACK, None).unwrap();
            }
        }
        for round in 0..40 {
            // ABBA: thứ tự đổi mỗi vòng.
            let order: [usize; 2] = if round % 2 == 0 { [0, 1] } else { [1, 0] };
            for which in order {
                let r = if which == 0 { &mut on } else { &mut off };
                let started = Clock::now();
                r.render(&list, size, 1.0, Color::BLACK, None).unwrap();
                times[which].push(started.elapsed().as_secs_f64() * 1e3);
                let stats = r.last_frame_stats();
                encode[which].push(stats.encode_ns.unwrap_or(0) as f64 / 1e6);
            }
        }
        assert_eq!(on.last_frame_stats().render_path, Some(FULL));
        let pct = |v: &mut Vec<f64>, p: f64| {
            v.sort_by(f64::total_cmp);
            v[((v.len() - 1) as f64 * p).round() as usize]
        };
        for (which, name) in [(0, "F (R + chép)"), (1, "D")] {
            let t = &mut times[which];
            let e = &mut encode[which];
            eprintln!(
                "{w}x{h} {name}: render p50 {:.3} p95 {:.3} p99 {:.3} ms; encode p50 {:.3} ms",
                pct(t, 0.5),
                pct(t, 0.95),
                pct(t, 0.99),
                pct(e, 0.5)
            );
        }
    }
}

/// Viewport ra, vào và thò một phần khỏi vùng clip: damage chỉ gồm hộp nhìn thấy cũ và mới (0 khi nó đi trong chỗ
/// khuất), và ảnh của bộ vẽ có `R` bằng ảnh vẽ thẳng.
#[test]
fn viewport_moving_in_and_out_of_view_damages_only_its_visible_box() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some((mut on, mut off)) = pair() else {
        return;
    };
    on.set_profile_level(ProfileLevel::Counters);
    let size = Size::new(100.0, 100.0);
    let scene = |x: f32| {
        let mut content = DisplayList::new();
        content.push_viewport(ViewportPrimitive::new(
            Rect::new(Point::new(x, 10.0), Size::new(30.0, 20.0)),
            Color::rgb(1.0, 0.0, 0.0),
            DisplayList::new(),
        ));
        let shape = ClipShape::Rect(Rect::new(Point::new(0.0, 0.0), Size::new(50.0, 50.0)));
        let mut list = DisplayList::new();
        list.push_clip(ClipGroup::new(shape, content).expect("clip"));
        list
    };
    // Hộp viewport 30x20 nới 1 px mỗi phía là 32x22, rồi cắt theo clip 50x50.
    for (step, x, damage) in [
        ("đầu", 10.0, None),
        ("ra ngoài clip", 60.0, Some(32 * 22)),
        ("đi trong chỗ khuất", 70.0, Some(0)),
        ("vào lại", 10.0, Some(32 * 22)),
        // [9, 41) ∪ [39, 50) = [9, 50).
        ("thò một phần", 40.0, Some(41 * 22)),
        ("ra ngoài đích", 200.0, Some(11 * 22)),
        ("vào từ ngoài đích", 10.0, Some(32 * 22)),
    ] {
        let list = scene(x);
        let a = on.render(&list, size, 1.0, Color::BLACK, None).expect(step);
        let b = off
            .render(&list, size, 1.0, Color::BLACK, None)
            .expect(step);
        same(&a, &b, step);
        if let Some(damage) = damage {
            assert_eq!(on.last_frame_stats().damage_px, damage, "{step}");
        }
    }
}
