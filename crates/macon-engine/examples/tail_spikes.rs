//! Điều tra đột biến đuôi của benchmark (H7): chạy lặp nhiều lần một cấu hình, ghi từng khung
//! vượt 3x median (chỉ số khung, thời điểm trong lần chạy), kèm tải CPU toàn máy (Windows) lúc bắt đầu lần chạy.
//!
//! `cargo run --release --example tail_spikes -- [--software] [--scale 1.25] [--runs 8] [--frames 200]`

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

fn arg<T: std::str::FromStr>(name: &str, default: T) -> T {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Tải CPU toàn máy (%) tại thời điểm gọi, qua WMI; None nếu không đo được.
fn system_load() -> Option<u32> {
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average",
        ])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .map(|v| v as u32)
}

fn main() -> Result<(), macon_engine::Error> {
    let software = std::env::args().any(|a| a == "--software");
    let scale: f32 = arg("--scale", 1.25);
    let runs: usize = arg("--runs", 8);
    let frames: usize = arg("--frames", 200);
    let mut text = TextSystem::new()?;
    let mut renderer =
        OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(software))?;
    println!(
        "adapter {} scale {scale} runs {runs} x {frames} khung",
        renderer.adapter_name()
    );
    let list = scene();
    let mut render = |renderer: &mut OffscreenRenderer| {
        let start = Instant::now();
        renderer
            .render(&list, SCENE_SIZE, scale, BACKGROUND, Some(&mut text))
            .expect("render");
        start.elapsed()
    };
    for _ in 0..5 {
        render(&mut renderer);
    }
    let mut total_spikes = 0;
    for run in 1..=runs {
        let load = system_load();
        let run_start = Instant::now();
        let mut durations: Vec<(Duration, Duration)> = Vec::with_capacity(frames);
        for _ in 0..frames {
            let at = run_start.elapsed();
            durations.push((at, render(&mut renderer)));
        }
        let mut sorted: Vec<Duration> = durations.iter().map(|d| d.1).collect();
        sorted.sort();
        let median = sorted[sorted.len() / 2];
        let spikes: Vec<String> = durations
            .iter()
            .enumerate()
            .filter(|(_, (_, d))| *d > median * 3)
            .map(|(i, (at, d))| {
                format!(
                    "#{i}@{:.2}s={:.1}ms",
                    at.as_secs_f64(),
                    d.as_secs_f64() * 1000.0
                )
            })
            .collect();
        total_spikes += spikes.len();
        println!(
            "lần {run}: tải CPU toàn máy lúc bắt đầu {} %, median {:.2} ms, p99 {:.2} ms, max {:.2} ms, đột biến >3x median: {} {}",
            load.map_or("?".into(), |l| l.to_string()),
            median.as_secs_f64() * 1000.0,
            sorted[sorted.len() * 99 / 100].as_secs_f64() * 1000.0,
            sorted[sorted.len() - 1].as_secs_f64() * 1000.0,
            spikes.len(),
            spikes.join(" ")
        );
    }
    println!(
        "tổng đột biến: {total_spikes} trong {} khung",
        runs * frames
    );
    Ok(())
}
