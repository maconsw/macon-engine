//! P2.5: ảnh hưởng của khoá toàn cục trong `OffscreenRenderer` và kiểm nhiều renderer đồng thời.
//!
//! `cargo run --release --example offscreen_threads -- [--software] [--frames 60]`
//! Với 1/2/4/8 luồng, mỗi luồng tạo `OffscreenRenderer` + `TextSystem` riêng, vẽ cùng một cảnh
//! `--frames` lần; in tổng khung/s và so ảnh của mọi luồng với ảnh tham chiếu (phải giống từng pixel).
//! Cuối cùng in bảng GPU timestamp so với wall-clock cho 1 luồng (nếu adapter hỗ trợ).

use std::sync::mpsc;
use std::time::{Duration, Instant};

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::text::{TextStyle, TextSystem};

const SCENE_SIZE: Size = Size::new(1280.0, 800.0);
const BACKGROUND: Color = Color::rgb(0.12, 0.13, 0.17);
const RECTS: usize = 200;
const TEXTS: usize = 50;
const VIEWPORT_RECTS: usize = 100;

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Cảnh mẫu: 200 hình bo góc có viền + 50 dòng chữ tiếng Việt + một viewport chứa 100 hình.
fn scene() -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..RECTS {
        let (col, row) = ((i % 20) as f32, (i / 20) as f32);
        list.push_rect(
            RectPrimitive::new(
                rect(10.0 + col * 62.0, 10.0 + row * 36.0, 56.0, 30.0),
                Color::rgb(0.3 + 0.02 * (i % 10) as f32, 0.5, 0.8),
            )
            .rounded(6.0)
            .bordered(1.5, Color::WHITE),
        );
    }
    for i in 0..TEXTS {
        list.push_text(TextPrimitive::new(
            Point::new(10.0 + (i % 2) as f32 * 620.0, 380.0 + (i / 2) as f32 * 14.0),
            format!("Dòng {i}: Tiếng Việt Ặ ữ Đ đ — Nguyễn Thị Ánh Tuyết"),
            Color::WHITE,
            TextStyle::new(11.0),
        ));
    }
    let mut content = DisplayList::new();
    for i in 0..VIEWPORT_RECTS {
        let (col, row) = ((i % 10) as f32, (i / 10) as f32);
        content.push_rect(
            RectPrimitive::new(
                rect(8.0 + col * 40.0, 8.0 + row * 20.0, 34.0, 14.0),
                Color::rgb(0.9, 0.5, 0.3),
            )
            .rounded(4.0),
        );
    }
    list.push_viewport(ViewportPrimitive::new(
        rect(860.0, 380.0, 410.0, 410.0),
        Color::rgb(0.07, 0.08, 0.11),
        content,
    ));
    list
}

fn arg<T: std::str::FromStr>(name: &str, default: T) -> T {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn percentile(sorted: &[Duration], percent: usize) -> f64 {
    sorted[(sorted.len() * percent / 100).min(sorted.len() - 1)].as_secs_f64() * 1000.0
}

fn main() -> Result<(), macon_engine::Error> {
    let software = std::env::args().any(|a| a == "--software");
    let frames: usize = arg("--frames", 60);
    let config = OffscreenConfig {
        prefer_software: software,
    };
    let list = scene();
    let mut text = TextSystem::new()?;
    let mut reference_renderer = OffscreenRenderer::new(config)?;
    println!(
        "adapter: {}, {frames} khung mỗi luồng, cảnh {}x{} dp, 100%",
        reference_renderer.adapter_name(),
        SCENE_SIZE.width,
        SCENE_SIZE.height
    );
    let reference =
        reference_renderer.render(&list, SCENE_SIZE, 1.0, BACKGROUND, Some(&mut text))?;
    drop(reference_renderer);

    println!(
        "| Luồng | Tổng thời gian | Tổng khung/s | Tăng so với 1 luồng | Ảnh khác tham chiếu | Tạo renderer (tối đa) |"
    );
    println!("|---|---|---|---|---|---|");
    let mut baseline = 0.0;
    for threads in [1usize, 2, 4, 8] {
        let (tx, rx) = mpsc::channel();
        let started = Instant::now();
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                let (tx, list, reference) = (tx.clone(), list.clone(), reference.clone());
                std::thread::spawn(move || -> Result<(), macon_engine::Error> {
                    let created = Instant::now();
                    let mut renderer = OffscreenRenderer::new(config)?;
                    let mut text = TextSystem::new()?;
                    let create_time = created.elapsed();
                    let mut mismatches = 0usize;
                    for _ in 0..frames {
                        let image =
                            renderer.render(&list, SCENE_SIZE, 1.0, BACKGROUND, Some(&mut text))?;
                        if image.max_channel_diff(&reference) != Some(0) {
                            mismatches += 1;
                        }
                    }
                    let _ = tx.send((mismatches, create_time));
                    Ok(())
                })
            })
            .collect();
        drop(tx);
        for handle in handles {
            handle.join().expect("thread panicked")?;
        }
        let elapsed = started.elapsed().as_secs_f64();
        let results: Vec<_> = rx.iter().collect();
        let mismatches: usize = results.iter().map(|r| r.0).sum();
        let slowest_create = results.iter().map(|r| r.1).max().unwrap_or_default();
        let throughput = (threads * frames) as f64 / elapsed;
        if threads == 1 {
            baseline = throughput;
        }
        println!(
            "| {threads} | {elapsed:.2} s | {throughput:.0} | {:.2}x | {mismatches}/{} | {:.0} ms |",
            throughput / baseline,
            threads * frames,
            slowest_create.as_secs_f64() * 1000.0
        );
    }

    println!("\nGPU timestamp so với wall-clock (1 luồng, {frames} khung mỗi mức):");
    println!("| Mức | wall p50 | wall p95 | wall p50 khi bật timestamp | GPU trung bình |");
    println!("|---|---|---|---|---|");
    let mut renderer = OffscreenRenderer::new(config)?;
    for scale in [1.0_f32, 2.0] {
        let mut run = |renderer: &mut OffscreenRenderer| {
            let start = Instant::now();
            renderer
                .render(&list, SCENE_SIZE, scale, BACKGROUND, Some(&mut text))
                .expect("render");
            start.elapsed()
        };
        for _ in 0..5 {
            run(&mut renderer);
        }
        let mut wall: Vec<Duration> = (0..frames).map(|_| run(&mut renderer)).collect();
        wall.sort();
        if renderer.set_gpu_timing(true) {
            let _ = renderer.take_gpu_time_ns();
            let mut timed: Vec<Duration> = (0..frames).map(|_| run(&mut renderer)).collect();
            timed.sort();
            let gpu_ms = renderer.take_gpu_time_ns().unwrap_or(0.0) / frames as f64 / 1.0e6;
            renderer.set_gpu_timing(false);
            println!(
                "| {:.0}% | {:.2} ms | {:.2} ms | {:.2} ms | {gpu_ms:.3} ms |",
                scale * 100.0,
                percentile(&wall, 50),
                percentile(&wall, 95),
                percentile(&timed, 50)
            );
        } else {
            println!(
                "| {:.0}% | {:.2} ms | {:.2} ms | BLOCKED: adapter không hỗ trợ timestamp | BLOCKED |",
                scale * 100.0,
                percentile(&wall, 50),
                percentile(&wall, 95)
            );
        }
    }
    Ok(())
}
