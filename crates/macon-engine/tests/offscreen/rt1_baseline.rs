//! Số đo hiện trạng trước WP-RT1 (`changes/WP-RT1.md` mục 2): số pass theo số viewport, số texture viewport
//! tạo theo chu kỳ cỡ, thời gian CPU ghi lệnh cho 1.000 hình. Mọi test ở đây là `#[ignore]`: chỉ in dòng
//! `MEASURED`, không khẳng định gì về hành vi. Chạy bằng
//! `cargo test -p macon-engine --test offscreen rt1_baseline -- --ignored --nocapture`.
//! Module con của `tests/offscreen.rs` (tệp đã có trong danh sách test GPU của CI). Mỗi test in tên adapter
//! (dòng `MEASURED rt1 adapter`) để số đo ghi được adapter nào cho ra.

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::profile::ProfileLevel;

use super::{BACKGROUND, profiled_renderer};
use crate::common;

const AREA: Size = Size::new(320.0, 80.0);

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// `m` viewport 12×12 dp xếp hàng, mỗi cái chứa một hình; thêm một hình UI ngoài viewport.
fn viewports(m: usize) -> DisplayList {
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
        let (x, y) = ((i % 20) as f32 * 15.0, (i / 20) as f32 * 15.0);
        list.push_viewport(ViewportPrimitive::new(
            rect(x, y, 12.0, 12.0),
            Color::rgb(0.0, 0.0, 1.0),
            content,
        ));
    }
    list
}

/// Một viewport cỡ `w`×20 dp (hoặc không có khi `w == 0`).
fn one_viewport(w: f32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(0.0, 60.0, 30.0, 10.0),
        Color::WHITE,
    ));
    if w > 0.0 {
        list.push_viewport(ViewportPrimitive::new(
            rect(4.0, 4.0, w, 20.0),
            Color::rgb(0.0, 0.0, 1.0),
            DisplayList::new(),
        ));
    }
    list
}

fn draw(r: &mut OffscreenRenderer, list: &DisplayList) {
    r.render(list, AREA, 1.0, BACKGROUND, None).expect("render");
}

/// In tên adapter của bộ vẽ đo (`with_prefer_software(true)`), kèm tên test.
fn print_adapter(test: &str, r: &OffscreenRenderer) {
    println!(
        "MEASURED rt1 adapter test={test} prefer_software=true name={}",
        r.adapter_name()
    );
}

/// Bộ vẽ phần mềm có `R` bật. Chỉ bỏ qua khi thiếu adapter (`Error::NoAdapter`); lỗi khác (`Device`,
/// `Budget`, …) là lỗi thật nên panic, như `profiled_renderer`.
fn retained_renderer() -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_profile_level(ProfileLevel::Counters)
        .with_retained_target(true);
    match OffscreenRenderer::new(config) {
        Ok(renderer) => Some(renderer),
        Err(Error::NoAdapter(reason)) => {
            common::skip_required(&format!("no GPU adapter ({reason})"));
            None
        }
        Err(other) => panic!("unexpected error: {other}"),
    }
}

/// (a) `FrameStats::passes` theo số viewport M (Counters), và ở `GpuTimings` số pass không đo được.
#[test]
#[ignore = "đo hiện trạng cho kế hoạch WP-RT1; chạy tay với --ignored --nocapture"]
fn rt1_baseline_passes_by_viewport_count() {
    let _watchdog = common::watchdog!(300);
    for m in [0usize, 1, 2, 4, 8, 15, 16, 20] {
        let Some(mut r) = profiled_renderer(ProfileLevel::Counters) else {
            return;
        };
        if m == 0 {
            print_adapter("passes_by_viewport_count", &r);
        }
        let list = viewports(m);
        draw(&mut r, &list);
        draw(&mut r, &list);
        let s = r.last_frame_stats();
        let stats = r.resource_stats();
        println!(
            "MEASURED rt1 counters m={m} passes={} batches={} viewport_textures={} viewport_textures_created={}",
            s.passes, s.batches, stats.viewport_textures, stats.viewport_textures_created
        );
        let Some(mut t) = profiled_renderer(ProfileLevel::GpuTimings) else {
            return;
        };
        let supported = t.set_gpu_timing(false);
        for _ in 0..3 {
            draw(&mut t, &list);
        }
        let s = t.last_frame_stats();
        println!(
            "MEASURED rt1 gpu_timings m={m} timestamp_query={supported} passes={} gpu_passes_untimed={} gpu_sample={}",
            s.passes,
            s.gpu_passes_untimed,
            s.gpu.is_some()
        );
    }
}

/// (b) Với `R` bật: đường và số pass của khung đầu, khung lặp lại, và khung có viewport.
#[test]
#[ignore = "đo hiện trạng cho kế hoạch WP-RT1; chạy tay với --ignored --nocapture"]
fn rt1_baseline_passes_with_retained_target() {
    let _watchdog = common::watchdog!(300);
    let Some(mut r) = retained_renderer() else {
        return;
    };
    print_adapter("passes_with_retained_target", &r);
    for (name, list) in [
        ("m0_first", viewports(0)),
        ("m0_again", viewports(0)),
        ("m2_first", viewports(2)),
        ("m2_again", viewports(2)),
    ] {
        draw(&mut r, &list);
        let s = r.last_frame_stats();
        println!(
            "MEASURED rt1 retained frame={name} path={:?} reason={:?} passes={} scene_target_bytes={}",
            s.render_path, s.direct_reason, s.passes, s.scene_target_bytes
        );
    }
}

/// (c) 60 khung, một viewport có cỡ đổi theo chu kỳ `p` (p cỡ khác nhau); và một viewport có/không xen kẽ.
#[test]
#[ignore = "đo hiện trạng cho kế hoạch WP-RT1; chạy tay với --ignored --nocapture"]
fn rt1_baseline_viewport_textures_by_size_cycle() {
    let _watchdog = common::watchdog!(300);
    for p in [1usize, 2, 3, 5, 60] {
        let Some(mut r) = profiled_renderer(ProfileLevel::Counters) else {
            return;
        };
        if p == 1 {
            print_adapter("viewport_textures_by_size_cycle", &r);
        }
        for frame in 0..60 {
            draw(&mut r, &one_viewport(20.0 + 4.0 * (frame % p) as f32));
        }
        let stats = r.resource_stats();
        println!(
            "MEASURED rt1 size_cycle p={p} frames=60 viewport_textures_created={} viewport_textures_end={}",
            stats.viewport_textures_created, stats.viewport_textures
        );
    }
    for gap in [1usize, 2, 3] {
        let Some(mut r) = profiled_renderer(ProfileLevel::Counters) else {
            return;
        };
        // Có viewport ở khung chia hết cho (gap + 1), vắng `gap` khung xen giữa.
        for frame in 0..60 {
            let w = if frame % (gap + 1) == 0 { 20.0 } else { 0.0 };
            draw(&mut r, &one_viewport(w));
        }
        let stats = r.resource_stats();
        println!(
            "MEASURED rt1 presence_gap gap={gap} frames=60 viewport_textures_created={} viewport_textures_end={}",
            stats.viewport_textures_created, stats.viewport_textures
        );
    }
}

/// (d) 1.000 hình, mức `Timings`: `encode_ns` p50/p95/max trên 200 khung (sau 10 khung khởi động).
#[test]
#[ignore = "đo hiện trạng cho kế hoạch WP-RT1; chạy tay với --ignored --nocapture"]
fn rt1_baseline_encode_time_for_1000_rects() {
    let _watchdog = common::watchdog!(300);
    let Some(mut r) = profiled_renderer(ProfileLevel::Timings) else {
        return;
    };
    print_adapter("encode_time_for_1000_rects", &r);
    let mut list = DisplayList::new();
    for i in 0..1000 {
        let (x, y) = ((i % 50) as f32 * 6.0, (i / 50) as f32 * 4.0);
        list.push_rect(RectPrimitive::new(
            rect(x, y, 5.0, 3.0),
            Color::rgb(0.3, 0.7, 0.4),
        ));
    }
    for _ in 0..10 {
        draw(&mut r, &list);
    }
    let mut encode = Vec::new();
    let mut frame = Vec::new();
    for _ in 0..200 {
        draw(&mut r, &list);
        let s = r.last_frame_stats();
        encode.push(s.encode_ns.expect("Timings có encode_ns"));
        frame.push(s.frame_ns.expect("Timings có frame_ns"));
    }
    encode.sort_unstable();
    frame.sort_unstable();
    let pick = |v: &[u64], q: usize| v[(v.len() * q / 100).min(v.len() - 1)];
    println!(
        "MEASURED rt1 encode_1000 frames=200 primitives={} encode_ns_p50={} encode_ns_p95={} encode_ns_max={} frame_ns_p50={} frame_ns_p95={}",
        r.last_frame_stats().primitives,
        pick(&encode, 50),
        pick(&encode, 95),
        encode[encode.len() - 1],
        pick(&frame, 50),
        pick(&frame, 95)
    );
}
