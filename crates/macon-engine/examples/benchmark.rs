//! Đo thời gian trên máy hiện tại (không phải máy tham chiếu): dựng DisplayList, đo chữ, vẽ
//! offscreen (gồm đọc ngược về CPU) ở 100/125/150/200%, bộ nhớ tiến trình, CPU% và khả năng đo GPU
//! (bộ nhớ và CPU chỉ đo được trên Windows).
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
    samples: usize,
    min: Duration,
    median: Duration,
    p95: Duration,
    p99: Duration,
    max: Duration,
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
    let at = |percent: usize| samples[(samples.len() * percent / 100).min(samples.len() - 1)];
    Stats {
        samples: samples.len(),
        min: samples[0],
        median: at(50),
        p95: at(95),
        p99: at(99),
        max: samples[samples.len() - 1],
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn report(label: &str, stats: &Stats) {
    println!(
        "{label:<46} n={:<4} min {:>8.3}  p50 {:>8.3}  p95 {:>8.3}  p99 {:>8.3}  max {:>8.3} ms  (~{:.0}/s theo p50)",
        stats.samples,
        ms(stats.min),
        ms(stats.median),
        ms(stats.p95),
        ms(stats.p99),
        ms(stats.max),
        1.0 / stats.median.as_secs_f64()
    );
}

/// Số đo tiến trình tại một thời điểm (Windows, đọc qua PowerShell `Get-Process`).
struct ProcessSample {
    working_set_mib: f64,
    peak_working_set_mib: f64,
    private_mib: f64,
    /// Đỉnh bộ nhớ riêng đã cấp (`PeakPagedMemorySize64`, xấp xỉ đỉnh private bytes).
    peak_private_mib: f64,
    cpu_seconds: f64,
}

impl ProcessSample {
    fn take() -> Option<Self> {
        let script = format!(
            "$p = Get-Process -Id {}; [string]::Join(';', @($p.WorkingSet64, $p.PeakWorkingSet64, $p.PrivateMemorySize64, $p.PeakPagedMemorySize64, $p.TotalProcessorTime.TotalSeconds.ToString([cultureinfo]::InvariantCulture)))",
            std::process::id()
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .ok()
            .filter(|o| o.status.success())?;
        let text = String::from_utf8_lossy(&out.stdout);
        let fields: Vec<f64> = text
            .trim()
            .split(';')
            .map(|f| f.parse().ok())
            .collect::<Option<_>>()?;
        let mib = |bytes: f64| bytes / (1024.0 * 1024.0);
        Some(Self {
            working_set_mib: mib(*fields.first()?),
            peak_working_set_mib: mib(*fields.get(1)?),
            private_mib: mib(*fields.get(2)?),
            peak_private_mib: mib(*fields.get(3)?),
            cpu_seconds: *fields.get(4)?,
        })
    }
}

fn memory_line(label: &str) {
    match ProcessSample::take() {
        Some(m) => println!(
            "RAM {label:<28} working set {:>6.1} MiB (đỉnh {:>6.1}) | private {:>6.1} MiB (đỉnh {:>6.1})",
            m.working_set_mib, m.peak_working_set_mib, m.private_mib, m.peak_private_mib
        ),
        None => println!("RAM {label}: không đo được (cần Windows + PowerShell)"),
    }
}

/// Chạy `work` trong ít nhất `window`, trả về (CPU% của một nhân, số lần lặp).
/// CPU% = chênh `TotalProcessorTime` / thời gian tường của vòng lặp (không tính lúc gọi PowerShell).
fn cpu_percent(window: Duration, mut work: impl FnMut()) -> Option<(f64, u64)> {
    let before = ProcessSample::take()?;
    let start = Instant::now();
    let mut iterations = 0;
    while start.elapsed() < window {
        work();
        iterations += 1;
    }
    let wall = start.elapsed().as_secs_f64();
    let after = ProcessSample::take()?;
    Some((
        (after.cpu_seconds - before.cpu_seconds) / wall * 100.0,
        iterations,
    ))
}

/// GPU time: engine tạo thiết bị mặc định (không bật `TIMESTAMP_QUERY`) và không lộ API đo, nên
/// chỉ báo adapter có hỗ trợ hay không.
fn gpu_timing_status() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    for (label, fallback) in [("GPU mặc định", false), ("WARP/phần mềm", true)] {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            force_fallback_adapter: fallback,
            ..Default::default()
        }));
        match adapter {
            Ok(a) => {
                let features = a.features();
                println!(
                    "GPU time {label} ({}): TIMESTAMP_QUERY={} ; BLOCKED cho đường vẽ của engine: OffscreenRenderer/Renderer tạo device mặc định không bật feature và không có API đo; sửa cần đụng offscreen.rs/render.rs",
                    a.get_info().name,
                    features.contains(wgpu::Features::TIMESTAMP_QUERY)
                );
            }
            Err(e) => println!("GPU time {label}: không có adapter ({e})"),
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    println!(
        "Cảnh: {RECTS} hình bo góc+viền, {TEXTS} dòng chữ, 1 viewport {VIEWPORT_RECTS} hình; cửa sổ {}x{} dp",
        SCENE_SIZE.width, SCENE_SIZE.height
    );
    memory_line("lúc bắt đầu");
    match cpu_percent(Duration::from_secs(3), || {
        std::thread::sleep(Duration::from_millis(50));
    }) {
        Some((cpu, _)) => println!("CPU idle (ngủ 3 s, không vẽ):  {cpu:.2} % của một nhân"),
        None => println!("CPU idle: không đo được (cần Windows + PowerShell)"),
    }
    memory_line("idle sau 3 s");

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
    memory_line("sau khi nạp font");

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
            let stats = measure(200, &mut run);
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
        if let Some((cpu, frames)) = cpu_percent(Duration::from_secs(3), || {
            renderer
                .render(&list, SCENE_SIZE, 1.0, BACKGROUND, Some(&mut text))
                .expect("render");
        }) {
            println!(
                "CPU vẽ offscreen 100% liên tục 3 s ({label}): {cpu:.1} % của một nhân, {frames} khung (tiến trình chờ GPU; không gồm thời gian GPU)"
            );
        }
        memory_line(&format!("active sau vẽ ({label})"));
    }
    println!();
    gpu_timing_status();
    memory_line("cuối (đỉnh = peak)");
    println!(
        "\nTính toán (không đo): atlas glyph R8 2048x2048 = 4 MiB VRAM; ảnh đích 1280x800 ở 200% = {:.1} MiB",
        (2560.0 * 1600.0 * 4.0) / (1024.0 * 1024.0)
    );
    Ok(())
}
