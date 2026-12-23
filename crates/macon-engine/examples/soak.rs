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
use macon_engine::geometry::Color;
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::text::TextSystem;

mod soak_common;
use soak_common::{SIZE, arg_value, rss_mib, scene};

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
