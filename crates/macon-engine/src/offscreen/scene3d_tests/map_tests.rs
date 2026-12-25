//! Khung có cả bản đồ (`Primitive::Quads`, ADR 0023) và ô 3D (ADR 0020): thứ tự đè, bộ đếm, profiler, ngân sách, mất device.
//! Cùng cặp đó qua mọi đường của cửa sổ: `gpu/window_scene_tests.rs`; byte chờ giữa các kho: `gpu/reclaim/tests.rs`.

use super::*;
use crate::graphics::quads::{Camera2d, Quad, QuadGroupHandle, QuadGroupPrimitive};

const LOT: Color = Color::rgb(0.1, 0.2, 0.9);

/// 100 lô 24 × 24, bước 20, xoay: phủ khung quanh gốc bản đồ. Nhóm tốn 2.800 byte.
fn lots() -> Vec<Quad> {
    (0..100)
        .map(|i| {
            let center = [
                f64::from(i % 10) * 26.0 - 117.0,
                f64::from(i / 10) * 26.0 - 117.0,
            ];
            let color = Color::rgb((i % 7) as f32 / 7.0, (i % 5) as f32 / 5.0, 0.4);
            Quad::new(center, [24.0, 24.0], color).with_rotation(i as f32 * 0.3)
        })
        .collect()
}

/// Bản đồ phủ cả khung.
fn map(group: QuadGroupHandle) -> Primitive {
    let camera = Camera2d::new([3.0, -2.0], 1.2).with_rotation(0.2);
    let view = Rect::new(Point::new(0.0, 0.0), FRAME);
    Primitive::Quads(QuadGroupPrimitive::new(group, view, camera))
}

/// Ô 3D có nền đục.
fn cell(mesh: MeshHandle) -> Primitive {
    scene3d(small_scene(mesh, cell_rect(), 0.3).with_background(Color::rgb(0.2, 0.2, 0.3)))
}

/// Một lô đục trùng khít `OVERLAY`, vẽ bằng nhóm riêng. Không lấn ra ngoài khung nhìn: llvmpipe cũ lọt scissor ở 4 mẫu
/// (`changes/WP-MSAA.md` 3.9).
fn cover(group: QuadGroupHandle) -> Primitive {
    let camera = Camera2d::new([0.0, 0.0], 1.0);
    Primitive::Quads(QuadGroupPrimitive::new(group, OVERLAY, camera))
}

fn list(items: impl IntoIterator<Item = Primitive>) -> DisplayList {
    let mut list = DisplayList::new();
    for item in items {
        list.push(item);
    }
    list
}

/// Bản đồ dưới, ô 3D giữa, một nhóm nữa trên ô: mỗi pixel đúng là của lớp trên cùng, từng byte, ở mọi mức mẫu.
#[test]
fn a_cell_keeps_its_place_between_map_layers() {
    let _watchdog = crate::gpu::test_watchdog();
    for msaa in [Msaa::Off, Msaa::Auto, Msaa::X4] {
        let config = OffscreenConfig::new()
            .with_msaa(msaa)
            .with_profile_level(ProfileLevel::GpuTimings);
        let Some(mut r) = renderer(config) else {
            return;
        };
        let timed = r.set_gpu_timing(false);
        let group = r.create_quads(&lots()).unwrap();
        let lot = [Quad::new([0.0, 0.0], [10.0, 10.0], LOT)];
        let lot = r.create_quads(&lot).unwrap();
        let mesh = r.create_mesh(&cube(1.0)).unwrap();
        let under = render(&mut r, &list([map(group)]));
        let alone = render(&mut r, &list([cell(mesh)]));
        let top = render(&mut r, &list([cover(lot)]));
        let maps = render(&mut r, &list([map(group), cover(lot)]));
        let plain = r.last_frame_stats();
        let all = render(&mut r, &list([map(group), cell(mesh), cover(lot)]));
        let stats = r.last_frame_stats();
        for (x, y, got) in pixels(&all) {
            let want = if in_overlay(x, y) {
                &top
            } else if in_cell(x, y) {
                &alone
            } else {
                &under
            };
            assert_eq!(got, want.pixel(x, y), "{msaa:?} ({x}, {y})");
        }
        assert_ne!(all.rgba, maps.rgba, "ô 3D có hiện");
        assert_eq!(stats.passes, plain.passes + 1);
        assert_eq!(stats.instance_bytes, plain.instance_bytes + 144 + 64);
        let counted = r.resource_stats().diagnostics;
        assert_eq!((counted.quad_groups_skipped, counted.over_budget), (0, 0));
        assert_eq!((counted.scenes_skipped, counted.mesh_draws_skipped), (0, 0));
        if timed {
            let (_, groups) = r.gpu.gpu_groups.unwrap();
            assert_eq!(groups.passes, [1, 0, 0, 0, 1], "{msaa:?}");
        } else {
            eprintln!(
                "SKIPPED-CAPABILITY: adapter has no TIMESTAMP_QUERY (map and 3D pass groups)"
            );
        }
    }
}

/// Ngân sách chật: khung lấy lại byte của cả nhóm lẫn lưới vừa huỷ. Còn một trong hai thì vẫn thiếu.
#[test]
fn a_frame_takes_the_bytes_of_a_destroyed_map_and_mesh() {
    let _watchdog = crate::gpu::test_watchdog();
    for mesh_first in [true, false] {
        let Some(mut r) = renderer(OffscreenConfig::new()) else {
            return;
        };
        let frame = sandwich(None);
        render(&mut r, &frame);
        let empty = r.resource_stats().gpu_bytes_held;
        let group = r.create_quads(&lots()).unwrap();
        let mesh = r.create_mesh(&cube(1.0)).unwrap();
        // Đích, buffer đọc về và instance vừa khi không còn cả hai.
        let room = 2 * frame_bytes() + 256;
        r.set_budget(ResourceBudget::new(empty + room, u64::MAX));
        let refused = |r: &mut OffscreenRenderer| {
            let result = r.render(&frame, FRAME, 1.0, Color::BLACK, None);
            assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
        };
        refused(&mut r);
        if mesh_first {
            r.destroy_mesh(mesh).unwrap();
            refused(&mut r);
            r.destroy_quads(group).unwrap();
        } else {
            r.destroy_quads(group).unwrap();
            refused(&mut r);
            r.destroy_mesh(mesh).unwrap();
        }
        render(&mut r, &frame);
    }
}

/// Tài nguyên của một lớp mất thì chỉ lớp đó mất, và mỗi bên đếm vào bộ đếm của mình.
#[test]
fn a_dead_map_and_a_dead_mesh_are_counted_apart() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(auto()) else {
        return;
    };
    let group = r.create_quads(&lots()).unwrap();
    let mesh = r.create_mesh(&cube(1.0)).unwrap();
    let both = list([map(group), cell(mesh)]);
    let whole = render(&mut r, &both);
    let counts = |r: &OffscreenRenderer| {
        let d = r.resource_stats().diagnostics;
        (
            d.quad_groups_skipped,
            d.mesh_draws_skipped,
            d.scenes_skipped,
        )
    };
    r.destroy_quads(group).unwrap();
    let image = render(&mut r, &both);
    assert_eq!(counts(&r), (1, 0, 0));
    for (x, y, got) in pixels(&image) {
        let want = if in_cell(x, y) {
            whole.pixel(x, y)
        } else {
            [0, 0, 0, 255]
        };
        assert_eq!(got, want, "({x}, {y})");
    }
    r.destroy_mesh(mesh).unwrap();
    render(&mut r, &both);
    assert_eq!(counts(&r), (2, 1, 0));
}

/// Device mất ngay trước submit của khung có cả hai: `DeviceLost`, không panic, không còn chỗ nào bị giữ; huỷ vẫn được và byte về
/// ngay. Bộ vẽ mới coi tay cầm cũ là lạ, và vẽ lại đúng ảnh sau khi ứng dụng tạo lại.
#[test]
fn a_device_lost_under_a_map_and_a_cell_leaves_nothing_held() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(auto()) else {
        return;
    };
    let data = cube(1.0);
    let group = r.create_quads(&lots()).unwrap();
    let mesh = r.create_mesh(&data).unwrap();
    let both = list([map(group), cell(mesh)]);
    let whole = render(&mut r, &both);
    arm(Stage::Submit, FrameFault::Lost, r.gpu.textures.health());
    let result = r.render(&both, FRAME, 1.0, Color::BLACK, None);
    assert!(!disarm(), "chặng Submit chưa chạy");
    assert!(matches!(result, Err(Error::DeviceLost(_))), "{result:?}");
    let acct = &r.gpu.acct;
    assert_eq!((acct.reserved_gpu, acct.pending_instance), (0, 0));
    let held = r.resource_stats().gpu_bytes_held;
    assert!(matches!(r.create_quads(&lots()), Err(Error::DeviceLost(_))));
    assert!(matches!(r.create_mesh(&data), Err(Error::DeviceLost(_))));
    r.destroy_quads(group).unwrap();
    r.destroy_mesh(mesh).unwrap();
    let freed = held - r.resource_stats().gpu_bytes_held;
    assert_eq!(freed, 2_800 + data.gpu_bytes(), "byte về ngay");

    let Some(mut r) = renderer(auto()) else {
        return;
    };
    assert!(matches!(
        r.destroy_quads(group),
        Err(Error::InvalidHandle(_))
    ));
    assert!(matches!(r.destroy_mesh(mesh), Err(Error::InvalidHandle(_))));
    let group = r.create_quads(&lots()).unwrap();
    let mesh = r.create_mesh(&data).unwrap();
    let again = render(&mut r, &list([map(group), cell(mesh)]));
    assert_eq!(again.rgba, whole.rgba);
}

/// Khung chỉ có 2D (kể cả bản đồ) không tốn thêm gì sau khi 3D đã được dùng rồi huỷ: cùng ảnh, bộ đếm và byte. Kế hoạch:
/// `a_frame_without_3d_uses_nothing_of_3d`.
#[test]
fn a_map_frame_costs_the_same_after_3d_was_used() {
    let _watchdog = crate::gpu::test_watchdog();
    for msaa in [Msaa::Off, Msaa::Auto, Msaa::X4] {
        let config = OffscreenConfig::new()
            .with_msaa(msaa)
            .with_profile_level(ProfileLevel::Counters);
        let Some(mut r) = renderer(config) else {
            return;
        };
        let group = r.create_quads(&lots()).unwrap();
        let rects = RectPrimitive::new(OVERLAY, BACK);
        let frame = list([map(group), Primitive::Rect(rects)]);
        let cost = |r: &mut OffscreenRenderer| {
            render(r, &frame);
            let image = render(r, &frame);
            let s = r.last_frame_stats();
            let held = r.resource_stats().gpu_bytes_held;
            let work = (s.passes, s.batches, s.buffers_created, s.targets_created);
            let bytes = (s.instance_bytes, s.bytes_uploaded, s.transient_peak_bytes);
            (image.rgba, work, bytes, held)
        };
        let before = cost(&mut r);
        assert!(!r.gpu.scene3d_used(), "{msaa:?}: pipeline 3D");
        let mesh = r.create_mesh(&cube(1.0)).unwrap();
        render(&mut r, &list([map(group), cell(mesh)]));
        assert!(r.gpu.scene3d_used());
        r.destroy_mesh(mesh).unwrap();
        // Ô rảnh của khung 3D nằm trong pool tới khi hết tuổi; thả chúng để so byte.
        r.gpu.release_idle_viewports();
        let after = cost(&mut r);
        assert!(before == after, "{msaa:?}: {:?} {:?}", before.1, after.1);
    }
}
