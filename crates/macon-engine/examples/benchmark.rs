//! Đo thời gian trên máy hiện tại (không phải máy tham chiếu): dựng DisplayList, đo chữ, vẽ
//! offscreen (gồm đọc ngược về CPU) ở 100/125/150/200%, và bộ nhớ tiến trình (Windows).
//!
//! `cargo run --release --example benchmark` (nên dùng --release; debug chậm hơn nhiều lần)
//! Số đo phụ thuộc máy, driver, và tải nền; chạy lại vài lần và đọc cả min lẫn median.

use std::process::Command;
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

struct Stats {
    min: Duration,
    median: Duration,
    p95: Duration,
}

fn measure(iterations: usize, mut f: impl FnMut()) -> Stats {
    let mut samples: Vec<Duration> = (0..iterations)
        .map(|_| {
            let start = Instant::now();
            f();
            start.elapsed()
        })
        .collect();
    samples.sort();
    Stats {
        min: samples[0],
        median: samples[samples.len() / 2],
        p95: samples[(samples.len() * 95 / 100).min(samples.len() - 1)],
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn report(label: &str, stats: &Stats) {
    println!(
        "{label:<46} min {:>8.3} ms  median {:>8.3} ms  p95 {:>8.3} ms  (~{:.0}/s theo median)",
        ms(stats.min),
        ms(stats.median),
        ms(stats.p95),
        1.0 / stats.median.as_secs_f64()
    );
}

/// Working set hiện tại và đỉnh (MiB) của tiến trình này, qua PowerShell (chỉ Windows).
fn process_memory() -> String {
    let script = format!(
        "$p = Get-Process -Id {}; '{{0:N0}} MiB (peak {{1:N0}} MiB)' -f ($p.WorkingSet64/1MB), ($p.PeakWorkingSet64/1MB)",
        std::process::id()
    );
    match Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
    {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_owned(),
        _ => "không đo được (cần Windows + PowerShell)".into(),
    }
}

fn main() -> Result<(), macon_engine::Error> {
    println!(
        "Cảnh: {RECTS} hình bo góc+viền, {TEXTS} dòng chữ, 1 viewport {VIEWPORT_RECTS} hình; cửa sổ {}x{} dp",
        SCENE_SIZE.width, SCENE_SIZE.height
    );
    println!("Bộ nhớ lúc bắt đầu:            {}", process_memory());

    let build = measure(1000, || {
        std::hint::black_box(scene());
    });
    report("dựng DisplayList (CPU)", &build);

    let started = Instant::now();
    let mut text = TextSystem::new()?;
    println!(
        "TextSystem::new (nạp font hệ thống): {:.1} ms",
        ms(started.elapsed())
    );
    let sample = "Dòng 7: Tiếng Việt Ặ ữ Đ đ — Nguyễn Thị Ánh Tuyết";
    let style = TextStyle::new(11.0);
    text.measure(sample, &style);
    let measure_stats = measure(1000, || {
        std::hint::black_box(text.measure(sample, &style));
    });
    report("đo 1 dòng chữ (shape lại mỗi lần)", &measure_stats);
    println!("Bộ nhớ sau khi nạp font:       {}", process_memory());

    let list = scene();
    for (label, prefer_software) in [("GPU mặc định", false), ("WARP/phần mềm", true)] {
        let mut renderer = OffscreenRenderer::new(OffscreenConfig { prefer_software })?;
        println!("\n== {label}: {} ==", renderer.adapter_name());
        for scale in [1.0_f32, 1.25, 1.5, 2.0] {
            let mut run = || {
                renderer
                    .render(&list, SCENE_SIZE, scale, BACKGROUND, Some(&mut text))
                    .expect("render");
            };
            for _ in 0..5 {
                run(); // khởi động: nạp glyph vào atlas, tạo texture
            }
            let stats = measure(60, run);
            let pixels = (SCENE_SIZE.width * scale).ceil() as u32
                * (SCENE_SIZE.height * scale).ceil() as u32;
            report(
                &format!(
                    "vẽ offscreen + đọc về CPU, {:>3.0}% ({pixels} px)",
                    scale * 100.0
                ),
                &stats,
            );
            if renderer.set_gpu_timing(true) {
                let _ = renderer.take_gpu_time_ns();
                for _ in 0..60 {
                    renderer
                        .render(&list, SCENE_SIZE, scale, BACKGROUND, Some(&mut text))
                        .expect("render");
                }
                let ns = renderer.take_gpu_time_ns().unwrap_or(0.0);
                println!(
                    "    thời gian GPU (timestamp), {:>3.0}%: {:.3} ms/khung trung bình",
                    scale * 100.0,
                    ns / 60.0 / 1.0e6
                );
                renderer.set_gpu_timing(false);
            } else {
                println!("    thời gian GPU: adapter không hỗ trợ timestamp query");
            }
        }
        println!("Bộ nhớ sau khi vẽ ({label}): {}", process_memory());
    }
    println!(
        "\nTính toán (không đo): atlas glyph R8 2048x2048 = 4 MiB VRAM; ảnh đích 1280x800 ở 200% = {:.1} MiB",
        (2560.0 * 1600.0 * 4.0) / (1024.0 * 1024.0)
    );
    Ok(())
}
