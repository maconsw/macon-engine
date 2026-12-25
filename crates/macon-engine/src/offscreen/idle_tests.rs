//! Chính sách mục rảnh của pool target trên GPU (WP-RT1 b5, 3.2, 7.2): `N_IDLE = 2`, `T_IDLE = 1 s`, tuổi đo bằng
//! nguồn thời gian của host (`render_attempt` nhận `now`), ở đây là đồng hồ giả. Bảng 2.3 (c) trên GPU phải bằng
//! dòng "Mô hình" của kế hoạch (cũng là số của mô hình CPU, `gpu::targets::tests`); T-idle-first: ô rảnh quá
//! `T_IDLE` bị thả ở khung kế dù `idle ≤ N_IDLE`. Sau mỗi khung phần pool giữ ≤ hạn mức (P-1). Mỗi ca in một dòng
//! `MEASURED rt1 b5` cho `changes/WP-RT1.md` mục 11.
//!
//! Test đơn vị của crate (`render_attempt` không công khai), chạy trên adapter phần mềm như `submit_tests`. Mỗi
//! test bật `test_watchdog` ở dòng đầu.

use std::time::Duration;

use super::*;
use crate::display_list::{RectPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};

const AREA: Size = Size::new(320.0, 80.0);
/// Khoảng cách giữa hai khung của bảng (c) (như mô hình CPU, `table_c_frames`).
const FRAME: Duration = Duration::from_millis(16);
/// Dòng "Mô hình" của bảng 2.3 (c) (`N_IDLE = 2`, hạn mức đủ): p = 1, 2, 3, 5, 60; vắng 1, 2, 3 khung.
const TABLE_C_MODEL: [u64; 8] = [1, 2, 3, 60, 60, 1, 1, 15];

fn renderer() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true)) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// Một hình UI, cộng một viewport `w × 20` dp nếu `width` có.
fn scene(width: Option<u32>) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(0.0, 60.0), Size::new(30.0, 10.0)),
        Color::WHITE,
    ));
    if let Some(w) = width {
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            Rect::new(Point::new(2.0, 2.0), Size::new(6.0, 6.0)),
            Color::rgb(1.0, 0.0, 0.0),
        ));
        list.push_viewport(ViewportPrimitive::new(
            Rect::new(Point::new(0.0, 0.0), Size::new(w as f32, 20.0)),
            Color::rgb(0.0, 0.0, 1.0),
            content,
        ));
    }
    list
}

/// Khung `id` lúc `at` (nguồn thời gian giả của host); ảnh phải ra, pool trong hạn mức sau khung (P-1).
fn frame(r: &mut OffscreenRenderer, id: u64, at: Instant, width: Option<u32>) {
    let (result, _) = r.render_attempt(
        id,
        ProfileLevel::Counters,
        &scene(width),
        AREA,
        1.0,
        Color::BLACK,
        None,
        &move || at,
    );
    result.expect("render");
    let (held, quota) = r.gpu.pool_held_and_quota();
    assert!(
        held <= quota,
        "khung {id}: pool giữ {held} > hạn mức {quota}"
    );
}

/// Cột `column` của bảng (c): cỡ viewport của 60 khung (`None` = khung không viewport), như `table_c_frames` của
/// mô hình CPU.
fn table_c_widths(column: usize) -> Vec<Option<u32>> {
    (0..60u32)
        .map(|i| match column {
            0..=4 => {
                let p = [1, 2, 3, 5, 60][column];
                Some(20 + 4 * (i % p))
            }
            _ => {
                let gap = column as u32 - 4;
                (i % (gap + 1) == 0).then_some(20)
            }
        })
        .collect()
}

/// Bảng 2.3 (c) trên GPU với đồng hồ giả (khung cách 16 ms): `viewport_textures_created` bằng dòng "Mô hình".
#[test]
fn table_c_on_the_gpu_matches_the_model() {
    let _watchdog = crate::gpu::test_watchdog();
    let mut created = [0u64; 8];
    for (column, slot) in created.iter_mut().enumerate() {
        let Some(mut r) = renderer() else {
            return;
        };
        let start = Instant::now();
        for (i, width) in table_c_widths(column).into_iter().enumerate() {
            frame(&mut r, i as u64 + 1, start + FRAME * i as u32, width);
        }
        *slot = r.resource_stats().viewport_textures_created;
    }
    println!("MEASURED rt1 b5 table_c gpu={created:?} model={TABLE_C_MODEL:?}");
    assert_eq!(created, TABLE_C_MODEL);
}

/// T-idle-first (3.2, 7.2): khung 1 có viewport lúc `t0`, khung 2 không viewport lúc `t0 + gap`, khung 3 có lại.
/// `gap = 1,5 s ≥ T_IDLE`: ô bị thả ở khung 2 (`viewport_textures = 0`, `macon.viewport_pool` giữ 0), khung 3 tạo
/// lại (tổng 2). `gap = 0,5 s`: ô giữ qua khung 2, khung 3 dùng lại (tổng 1).
#[test]
fn an_idle_target_older_than_t_idle_is_released_at_the_next_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    for (gap, kept, created) in [(1500, 0, 2), (500, 1, 1)] {
        let Some(mut r) = renderer() else {
            return;
        };
        let t0 = Instant::now();
        let t1 = t0 + Duration::from_millis(gap);
        frame(&mut r, 1, t0, Some(20));
        frame(&mut r, 2, t1, None);
        let after_two = r.resource_stats().viewport_textures;
        let (held, _) = r.gpu.pool_held_and_quota();
        frame(&mut r, 3, t1 + FRAME, Some(20));
        let total = r.resource_stats().viewport_textures_created;
        println!(
            "MEASURED rt1 b5 t_idle_first gap_ms={gap} textures_after_frame2={after_two} held_after_frame2={held} \
             created={total}"
        );
        assert_eq!(after_two, kept, "gap {gap} ms");
        if kept == 0 {
            assert_eq!(
                held, 0,
                "gap {gap} ms: macon.viewport_pool không còn giữ gì"
            );
        }
        assert_eq!(total, created, "gap {gap} ms");
    }
}

/// Nạp ảnh lớn rồi KHÔNG vẽ khung nào: điểm kiểm đầu tiên sau lần nạp (`fit_memory`) bắt đầu tính tuổi của vòng bộ đệm nạp, và
/// điểm kiểm sau `T_IDLE` thả nó (issue #452). Điểm kiểm đọc đồng hồ, nhưng chỉ khi vòng còn giữ gì.
#[test]
fn an_upload_without_a_frame_releases_its_buffer_after_t_idle() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let t0 = Instant::now();
    r.fit_memory(|| panic!("chưa có gì để tính tuổi"));
    let pixels = vec![255; 1024 * 1024 * 4];
    let image = crate::graphics::image::DecodedImage::from_rgba8(1024, 1024, pixels);
    r.create_texture(&image.expect("image")).expect("texture");
    let held = |r: &OffscreenRenderer| r.resource_stats().upload_buffer_bytes;
    assert!(held(&r) > 0, "lần nạp lớn đi qua vòng");

    r.fit_memory(|| t0);
    r.fit_memory(|| t0 + Duration::from_millis(999));
    assert!(held(&r) > 0, "chưa tới hạn");
    r.fit_memory(|| t0 + Duration::from_secs(1));
    assert_eq!(held(&r), 0, "quá T_IDLE mà không có khung nào");
    r.fit_memory(|| panic!("vòng đã rỗng"));
}
