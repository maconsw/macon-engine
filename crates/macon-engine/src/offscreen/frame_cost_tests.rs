//! Giá của một khung chỉ có 2D, bằng số cố định (ADR 0020 QĐ-8). Các số ghi từ `main` `d2c46b6f`, trước khi API 3D vào: đổi một
//! số ở đây là khung 2D tốn thêm (hay bớt) pass, lượt vẽ, buffer, texture hoặc byte. Byte instance của hai cảnh có viewport
//! bớt 448 so với `d2c46b6f`: 7 trong 20 hình của viewport nằm ngoài nó và không còn ghi instance (`changes/REVIEW-CORE.md`).

use super::{OffscreenConfig, OffscreenRenderer};
use crate::Error;
use crate::display_list::{DisplayList, RectPrimitive, ViewportPrimitive};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::msaa::Msaa;
use crate::graphics::quads::{Camera2d, Quad, QuadGroupPrimitive};
use crate::profile::ProfileLevel;

const SIZE: Size = Size {
    width: 128.0,
    height: 64.0,
};

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Pass, lượt vẽ, buffer, texture tạo mới; byte instance, byte tải, byte target tạm; byte GPU đang giữ.
type Cost = ([u64; 4], [u64; 3], u64);

/// Giá của khung thứ hai (pool và pipeline đã có) cho ba cảnh: hình chữ nhật; thêm viewport; thêm bản đồ.
fn costs(msaa: Msaa) -> Option<[Cost; 3]> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_profile_level(ProfileLevel::Counters)
        .with_msaa(msaa);
    let mut r = match OffscreenRenderer::new(config) {
        Ok(renderer) => renderer,
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            return None;
        }
        Err(e) => panic!("{e}"),
    };
    let quads = [Quad::new([0.0, 0.0], [20.0, 10.0], Color::WHITE); 50];
    let group = r.create_quads(&quads).expect("nhóm");
    let shapes = |list: &mut DisplayList| {
        for i in 0..20 {
            let at = rect(i as f32 * 5.0, 4.0, 4.0, 20.0);
            list.push_rect(RectPrimitive::new(at, Color::rgb(0.2, 0.5, 0.8)));
        }
    };
    Some([0, 1, 2].map(|scene| {
        let mut list = DisplayList::new();
        shapes(&mut list);
        if scene >= 1 {
            let mut content = DisplayList::new();
            shapes(&mut content);
            let view = rect(10.0, 30.0, 60.0, 20.0);
            list.push_viewport(ViewportPrimitive::new(view, Color::BLACK, content));
        }
        if scene >= 2 {
            let camera = Camera2d::new([0.0, 0.0], 1.0);
            let view = rect(80.0, 30.0, 40.0, 30.0);
            list.push_quads(QuadGroupPrimitive::new(group, view, camera));
        }
        for _ in 0..2 {
            r.render(&list, SIZE, 1.0, Color::BLACK, None)
                .expect("khung");
        }
        let s = r.last_frame_stats();
        (
            [
                u64::from(s.passes),
                s.batches,
                s.buffers_created,
                s.targets_created,
            ],
            [s.instance_bytes, s.bytes_uploaded, s.transient_peak_bytes],
            r.resource_stats().gpu_bytes_held,
        )
    }))
}

#[test]
fn a_2d_frame_costs_what_it_cost_before_3d() {
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(one), Some(four)) = (costs(Msaa::Off), costs(Msaa::X4)) else {
        return;
    };
    assert_eq!(
        one,
        [
            ([1, 1, 1, 0], [1_280, 1_280, 0], 4_195_704),
            ([2, 3, 3, 0], [2_176, 2_176, 4_800], 4_200_504),
            ([2, 4, 4, 0], [2_432, 2_432, 4_800], 4_200_504),
        ],
        "1 mẫu"
    );
    assert_eq!(
        four,
        [
            ([1, 1, 1, 0], [1_280, 1_280, 131_072], 4_326_776),
            ([2, 3, 3, 0], [2_176, 2_176, 135_872], 4_350_776),
            ([2, 4, 4, 0], [2_432, 2_432, 135_872], 4_350_776),
        ],
        "4 mẫu"
    );
}
