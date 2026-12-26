//! Đo thời gian GPU của khung có ô 3D trên bản dựng KHÔNG `cfg(test)` (issue #506): test đơn vị dựng thư viện với `cfg(test)`,
//! nên không thấy được chỗ mà bản sản phẩm khác đi. Test tích hợp liên kết đúng bản người dùng nhận.

use macon_engine::display_list::{DisplayList, Primitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::{Camera3d, Light3d, MeshData, Object3d, Scene3dPrimitive};
use macon_engine::offscreen::OffscreenConfig;
use macon_engine::profile::ProfileLevel;

use super::common;

/// Khung có ô 3D ở `GpuTimings`: vẽ được, mọi pass (cả pass 3D) đều được đo, và mẫu GPU về sau vài khung.
#[test]
fn a_timed_frame_with_a_3d_cell_reports_a_gpu_sample() {
    let _watchdog = common::watchdog!();
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_profile_level(ProfileLevel::GpuTimings);
    let Some(mut r) = common::renderer_with(config) else {
        return;
    };
    // Chỉ hỏi adapter có timestamp query không; bộ đo đồng bộ cũ vẫn tắt.
    if !r.set_gpu_timing(false) {
        common::skip_capability("adapter không có TIMESTAMP_QUERY");
        return;
    }
    let corners = vec![[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]];
    let data = MeshData::new(corners, vec![[0.0, 0.0, 1.0]; 3], vec![0, 1, 2]).expect("mesh");
    let mesh = r.create_mesh(&data).expect("create mesh");
    let up = [0.0, 1.0, 0.0];
    let camera = Camera3d::new([0.0, 0.0, 3.0], [0.0; 3], up, 0.8, 0.1, 100.0).expect("camera");
    let mut list = DisplayList::new();
    list.push(Primitive::Scene3d(Scene3dPrimitive::new(
        Rect::new(Point::new(4.0, 4.0), Size::new(40.0, 40.0)),
        camera,
        Light3d::new([0.0, 0.0, 1.0], 0.75, 0.25),
        vec![Object3d::new(mesh, Color::WHITE)],
    )));

    let mut samples = 0;
    for frame in 0..16 {
        r.render(&list, Size::new(48.0, 48.0), 1.0, Color::BLACK, None)
            .unwrap_or_else(|e| panic!("khung {frame}: {e}"));
        let stats = r.last_frame_stats();
        assert_eq!(stats.passes, 2, "khung {frame}: một pass 3D, một pass cảnh");
        assert_eq!(stats.gpu_passes_untimed, 0, "khung {frame}");
        samples += u32::from(stats.gpu.is_some());
    }
    assert_eq!(r.resource_stats().diagnostics.scenes_skipped, 0);
    assert!(samples > 0, "không mẫu GPU nào về sau 16 khung");
}
