//! Đo nhóm tứ giác (`graphics::quads`) so với cùng số `RectPrimitive`, vẽ offscreen 1920 × 1080, camera đổi mỗi khung.
//!
//! `cargo run -p macon-engine --release --example quad_bench -- [--software] [--frames N]`
//!
//! Mỗi dòng: trung vị thời gian CPU dựng và ghi lệnh (dựng danh sách + encode + upload), thời gian GPU của pass vẽ, byte ghi
//! mỗi khung. Dòng `update` là thời gian CPU của lời gọi cập nhật nhóm. Không tính lượt chép ảnh về.

use std::time::Instant;

use macon_engine::display_list::{DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::quads::{Camera2d, Quad, QuadGroupPrimitive};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::profile::ProfileLevel;
use macon_engine::{Error, ResourceBudget};

const VIEW: Rect = Rect::new(Point::new(0.0, 0.0), Size::new(1920.0, 1080.0));
const WARMUP: usize = 5;

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(f64::NAN)
}

/// Lưới `count` lô gần vuông, mỗi lô 10 × 10 trên bước 12.
fn lots(count: usize, rotation: f32) -> Vec<Quad> {
    let columns = (count as f64).sqrt().ceil() as usize;
    (0..count)
        .map(|i| {
            let center = [(i % columns) as f64 * 12.0, (i / columns) as f64 * 12.0];
            let color = Color::rgb((i % 7) as f32 / 7.0, (i % 11) as f32 / 11.0, 0.5);
            Quad::new(center, [10.0, 10.0], color).with_rotation(rotation)
        })
        .collect()
}

/// Camera của khung `frame`: thấy cả lưới, dịch nhẹ mỗi khung.
fn camera(count: usize, frame: usize) -> Camera2d {
    let side = (count as f64).sqrt() * 12.0;
    let shift = side / 2.0 + (frame % 10) as f64;
    Camera2d::new([shift, shift], 1080.0 / side)
}

fn run(
    renderer: &mut OffscreenRenderer,
    label: &str,
    frames: usize,
    mut list_of: impl FnMut(&mut OffscreenRenderer, usize) -> Result<DisplayList, Error>,
) -> Result<(), Error> {
    let (mut cpu, mut gpu) = (Vec::new(), Vec::new());
    for frame in 0..WARMUP + frames {
        let start = Instant::now();
        let list = list_of(renderer, frame)?;
        let built = start.elapsed().as_nanos() as f64;
        renderer.render(&list, VIEW.size, 1.0, Color::WHITE, None)?;
        let gpu_ns = renderer.take_gpu_time_ns();
        if frame >= WARMUP {
            let stats = renderer.last_frame_stats();
            let drawn = stats.encode_ns.unwrap_or(0) + stats.upload_ns.unwrap_or(0);
            cpu.push((built + drawn as f64) / 1e6);
            gpu.extend(gpu_ns.map(|ns| ns / 1e6));
        }
    }
    let gpu = if gpu.is_empty() {
        "n/a".to_owned()
    } else {
        format!("{:.3}", median(gpu))
    };
    println!(
        "{label:<28} cpu_ms={:<9.3} gpu_ms={gpu:<9} frame_bytes={}",
        median(cpu),
        renderer.last_frame_stats().instance_bytes
    );
    Ok(())
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let frames = args
        .iter()
        .position(|a| a == "--frames")
        .and_then(|i| args.get(i + 1)?.parse().ok())
        .unwrap_or(60);
    let config = OffscreenConfig::new()
        .with_prefer_software(args.iter().any(|a| a == "--software"))
        .with_profile_level(ProfileLevel::Timings);
    let mut renderer = OffscreenRenderer::new(config)?;
    renderer.set_budget(ResourceBudget::new(1 << 30, 1 << 30));
    let timed = renderer.set_gpu_timing(true);
    println!(
        "adapter: {} | gpu timing: {timed} | frames: {frames}",
        renderer.adapter_name()
    );
    for count in [1_000, 10_000, 100_000] {
        let quads = lots(count, 0.0);
        run(
            &mut renderer,
            &format!("rects {count}"),
            frames,
            |_, frame| {
                let camera = camera(count, frame);
                let mut list = DisplayList::new();
                for quad in &quads {
                    let half = [0, 1].map(|a| f64::from(quad.size[a]) / 2.0);
                    let corner = [quad.center[0] - half[0], quad.center[1] - half[1]];
                    let size = quad.size.map(|s| (f64::from(s) * camera.zoom) as f32);
                    let rect =
                        Rect::new(camera.to_screen(VIEW, corner), Size::new(size[0], size[1]));
                    list.push_rect(RectPrimitive::new(rect, quad.color));
                }
                Ok(list)
            },
        )?;
        for (name, rotation) in [("quads", 0.0), ("quads rotated", 0.3)] {
            let group = renderer.create_quads(&lots(count, rotation))?;
            let draw = |frame| {
                let mut list = DisplayList::new();
                list.push_quads(QuadGroupPrimitive::new(group, VIEW, camera(count, frame)));
                list
            };
            run(
                &mut renderer,
                &format!("{name} {count}"),
                frames,
                |_, frame| Ok(draw(frame)),
            )?;
            if rotation == 0.0 {
                let colors = vec![Color::BLACK; 10];
                run(
                    &mut renderer,
                    &format!("quads {count} + 10 colors"),
                    frames,
                    |renderer, frame| {
                        renderer.set_quad_colors(group, frame % (count - 10), &colors)?;
                        Ok(draw(frame))
                    },
                )?;
            }
            renderer.destroy_quads(group)?;
        }
    }
    Ok(())
}
