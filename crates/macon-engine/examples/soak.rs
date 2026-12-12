//! Soak: vẽ offscreen liên tục trong N giây, in RSS và bộ đếm tài nguyên theo chu kỳ để tìm rò rỉ bộ nhớ.
//!
//! `cargo run --release --example soak -- [--seconds 60] [--report 10] [--software] [--max-growth-mib 32]`
//!
//! - Cảnh mỗi khung: 200 hình bo góc + 50 dòng chữ tiếng Việt (số khung nằm trong chữ, nên chuỗi đổi mỗi khung) +
//!   một viewport chứa 100 hình. Tương đương cảnh của `benchmark`.
//! - Mỗi `--report` giây in: số khung, khung/giây, RSS (MiB), bộ nhớ GPU engine giữ, số mục cache glyph.
//! - Kết thúc: đo RSS MỚI ngay lúc thoát (không dùng lại mẫu báo cáo cũ) và so với RSS sau 20% thời gian đầu (đã khởi động xong). Tăng hơn `--max-growth-mib` thì thoát mã 1.
//! - RSS chỉ đo được trên Windows (`tasklist`) và Linux (`/proc/self/status`); nơi khác in `n/a` và không kết luận.
//! - VRAM của tiến trình KHÔNG đo được từ engine (ngân sách là ước tính engine tự quản lý). Muốn xem bộ nhớ GPU toàn máy, lấy mẫu
//!   `nvidia-smi` song song (cách làm: `docs/research/stress-long-run.md`).
//! - Không có adapter: in `SKIPPED` và thoát 0, trừ khi đặt `MACON_REQUIRE_GPU` (khi đó là lỗi).

use std::time::{Duration, Instant};

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::text::{TextStyle, TextSystem};

const SIZE: Size = Size::new(1280.0, 800.0);

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn scene(frame: u64) -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..200 {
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
    for i in 0..50 {
        list.push_text(TextPrimitive::new(
            Point::new(10.0 + (i % 2) as f32 * 600.0, 400.0 + (i / 2) as f32 * 14.0),
            format!("Tiếng Việt {frame}: Nguyễn Thị Ánh Tuyết ở Hà Nội, dòng {i}"),
            Color::WHITE,
            TextStyle::new(12.0),
        ));
    }
    let mut inner = DisplayList::new();
    for i in 0..100 {
        inner.push_rect(RectPrimitive::new(
            rect((i % 10) as f32 * 20.0, (i / 10) as f32 * 20.0, 16.0, 16.0),
            Color::rgb(0.9, 0.4, 0.2),
        ));
    }
    list.push_viewport(ViewportPrimitive::new(
        rect(900.0, 20.0, 360.0, 300.0),
        Color::BLACK,
        inner,
    ));
    list
}

/// RSS hiện tại của tiến trình (MiB).
#[cfg(windows)]
fn rss_mib() -> Option<f64> {
    let pid = std::process::id().to_string();
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let kib: String = text
        .trim()
        .rsplit("\",\"")
        .next()?
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    kib.parse::<f64>().ok().map(|k| k / 1024.0)
}

#[cfg(target_os = "linux")]
fn rss_mib() -> Option<f64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kib: f64 = status
        .lines()
        .find(|l| l.starts_with("VmRSS:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    Some(kib / 1024.0)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn rss_mib() -> Option<f64> {
    None
}

fn arg_value<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds: u64 = arg_value(&args, "--seconds", 60);
    let report: u64 = arg_value(&args, "--report", 10).max(1);
    let max_growth: f64 = arg_value(&args, "--max-growth-mib", 32.0);
    let software = args.iter().any(|a| a == "--software");

    let mut renderer =
        match OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(software)) {
            Ok(r) => r,
            Err(Error::NoAdapter(reason)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
                println!("SKIPPED: no GPU adapter ({reason})");
                return Ok(());
            }
            Err(e) => return Err(e),
        };
    let mut text = TextSystem::new()?;
    println!(
        "adapter: {}; {seconds} s, báo cáo mỗi {report} s",
        renderer.adapter_name()
    );

    let start = Instant::now();
    let warmup_end = start + Duration::from_secs(seconds) / 5;
    let mut next_report = start + Duration::from_secs(report);
    let (mut frames, mut window_frames) = (0u64, 0u64);
    let mut window_start = start;
    let (mut baseline, mut peak): (Option<f64>, f64) = (None, 0.0);
    while start.elapsed() < Duration::from_secs(seconds) {
        renderer.render(&scene(frames), SIZE, 1.0, Color::BLACK, Some(&mut text))?;
        frames += 1;
        window_frames += 1;
        let now = Instant::now();
        if baseline.is_none() && now >= warmup_end {
            baseline = rss_mib();
        }
        if now >= next_report {
            let rss = rss_mib();
            if let Some(r) = rss {
                peak = peak.max(r);
            }
            let stats = renderer.resource_stats();
            println!(
                "t={:>4.0}s frames={frames} fps={:.1} rss={} MiB gpu_bytes_held={} glyph_cache={}",
                start.elapsed().as_secs_f64(),
                window_frames as f64 / (now - window_start).as_secs_f64(),
                rss.map_or("n/a".into(), |r| format!("{r:.0}")),
                stats.gpu_bytes_held,
                stats.glyph_cache_entries,
            );
            window_frames = 0;
            window_start = now;
            next_report += Duration::from_secs(report);
        }
    }
    println!(
        "{frames} khung trong {:.1} s",
        start.elapsed().as_secs_f64()
    );
    // RSS cuối LUÔN là mẫu mới đo ngay lúc thoát vòng lặp, không dùng lại mẫu của chu kỳ báo cáo trước.
    let final_rss = rss_mib();
    match (baseline, final_rss) {
        (Some(base), Some(end)) => {
            let growth = end - base;
            println!(
                "RSS sau khởi động {base:.0} MiB -> cuối (đo lúc thoát) {end:.0} MiB (đỉnh quan sát {:.0}): tăng {growth:+.0} MiB, ngưỡng {max_growth:.0}",
                peak.max(end)
            );
            if growth > max_growth {
                eprintln!("FAIL: RSS tăng quá ngưỡng");
                std::process::exit(1);
            }
            println!("SOAK OK");
        }
        _ => println!("RSS không đo được trên nền tảng này: không kết luận về rò rỉ"),
    }
    Ok(())
}
