//! ĐO bộ nhớ bị rò mỗi lần mất GPU (issue #311, ADR 0014 mục 9.14). Không khẳng định con số nào, nên `#[ignore]`.
//!
//! Mỗi ca chạy trong một tiến trình riêng, một luồng test:
//!
//! ```sh
//! cargo test -p macon-engine --lib -- --exact offscreen::leak_measure_tests::<ca> --ignored --nocapture
//! ```
//!
//! Biến môi trường: `MACON_LEAK_ROUNDS` (số lần, mặc định 60), `MACON_LEAK_CAP_MIB` (tăng quá chừng này thì dừng, mặc định 2048),
//! `MACON_LEAK_HARDWARE=1` (card thật thay vì adapter phần mềm), `WGPU_BACKEND`.
//!
//! Mất GPU là `device.destroy()`: driver bên dưới vẫn khoẻ, nên số đo là phần wgpu và driver giữ cho một device còn sống. Bộ nhớ của
//! một device bị driver gỡ thật có thể khác. Trong test, `Queue` bị rò nằm trong một danh sách thay vì `forget`; nó sống như nhau.

use std::fmt::Write as _;
use std::sync::{Arc, Weak};

use super::{Image, OffscreenConfig, OffscreenRenderer};
use crate::display_list::{DisplayList, ImagePrimitive, TextPrimitive};
use crate::error::Error;
use crate::geometry::{Color, Point, Rect, Size};
use crate::gpu::frame_fault::{FrameFault, Stage, arm, disarm};
use crate::gpu::{drop_kept_queues, kept_queues};
use crate::graphics::image::DecodedImage;
use crate::text::{TextStyle, TextSystem};

const FONT: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
const FRAME: Size = Size::new(640.0, 480.0);
/// Cạnh của ảnh ứng dụng nạp lại sau mỗi lần có GPU mới (1 MiB).
const IMAGE_SIDE: u32 = 512;
const FRAMES: u32 = 3;
/// Các lần đầu không vào hồi quy: driver, bộ cấp phát và bộ dịch shader còn đang khởi động.
const WARM_UP: usize = 10;
const MIB: f64 = 1024.0 * 1024.0;

#[derive(Clone, Copy, PartialEq)]
enum Ending {
    /// Thả device còn tốt.
    Healthy,
    /// Mất lúc rảnh.
    Idle,
    /// Mất giữa khung: ảnh vừa nạp và lệnh của khung chưa gửi.
    MidFrame,
}

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |v| v.parse().expect("a number"))
}

/// Bộ nhớ của tiến trình, byte. `gpu`: bộ nhớ riêng của card mà hệ điều hành tính cho tiến trình (chỉ Windows).
#[derive(Clone, Copy, Default)]
struct Memory {
    rss: u64,
    private: u64,
    gpu: u64,
    threads: u64,
}

#[cfg(target_os = "linux")]
struct Probe;

#[cfg(target_os = "linux")]
impl Probe {
    fn new() -> Self {
        Self
    }

    fn read(&mut self) -> Memory {
        let field = |text: &str, name: &str| -> u64 {
            let line = text.lines().find(|l| l.starts_with(name));
            let value = line.and_then(|l| l.split_whitespace().nth(1));
            value.expect(name).parse().expect(name)
        };
        let maps = std::fs::read_to_string("/proc/self/smaps_rollup").expect("smaps_rollup");
        let status = std::fs::read_to_string("/proc/self/status").expect("status");
        let kib = |name| field(&maps, name) * 1024;
        Memory {
            rss: kib("Rss:"),
            private: kib("Private_Clean:") + kib("Private_Dirty:") + kib("Swap:"),
            gpu: 0,
            threads: field(&status, "Threads:"),
        }
    }
}

/// Đo từ ngoài tiến trình bằng một PowerShell chạy suốt phép đo: đọc trong tiến trình cần FFI (`unsafe`) hoặc crate mới.
#[cfg(windows)]
struct Probe {
    child: std::process::Child,
    lines: std::io::Lines<std::io::BufReader<std::process::ChildStdout>>,
}

#[cfg(windows)]
impl Probe {
    fn new() -> Self {
        use std::io::BufRead as _;
        use std::process::{Command, Stdio};
        let id = std::process::id();
        let script = format!(
            "while ($null -ne [Console]::In.ReadLine()) {{ \
             $p = Get-Process -Id {id}; \
             $g = (Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory \
             -ErrorAction SilentlyContinue | Where-Object {{ $_.Name -like 'pid_{id}_*' }} | \
             Measure-Object DedicatedUsage -Sum).Sum; \
             [Console]::Out.WriteLine(\"$($p.WorkingSet64) $($p.PrivateMemorySize64) $([int64]$g) $($p.Threads.Count)\") }}"
        );
        let mut child = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("powershell");
        let out = child.stdout.take().expect("stdout");
        let lines = std::io::BufReader::new(out).lines();
        Self { child, lines }
    }

    fn read(&mut self) -> Memory {
        use std::io::Write as _;
        let stdin = self.child.stdin.as_mut().expect("stdin");
        writeln!(stdin, "?").expect("powershell đã thoát");
        let line = self.lines.next().expect("một dòng").expect("một dòng");
        let mut values = line
            .split_whitespace()
            .map(|v| v.parse().expect("a number"));
        let mut next = || values.next().expect("bốn số");
        Memory {
            rss: next(),
            private: next(),
            gpu: next(),
            threads: next(),
        }
    }
}

#[cfg(windows)]
impl Drop for Probe {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

/// Đường thẳng khớp nhất qua `(số thứ tự, byte)`.
struct Fit {
    slope: f64,
    /// Sai số chuẩn của `slope`.
    error: f64,
    /// Độ lệch chuẩn của phần dư.
    spread: f64,
    r2: f64,
}

fn fit(points: &[(f64, f64)]) -> Fit {
    let n = points.len() as f64;
    let mean_x = points.iter().map(|p| p.0).sum::<f64>() / n;
    let mean_y = points.iter().map(|p| p.1).sum::<f64>() / n;
    let sum = |f: &dyn Fn(f64, f64) -> f64| -> f64 {
        points.iter().map(|&(x, y)| f(x - mean_x, y - mean_y)).sum()
    };
    let (xx, xy, yy) = (sum(&|x, _| x * x), sum(&|x, y| x * y), sum(&|_, y| y * y));
    let slope = xy / xx;
    let rest = sum(&|x, y| (y - slope * x).powi(2));
    let spread = (rest / (n - 2.0)).sqrt();
    Fit {
        slope,
        error: spread / xx.sqrt(),
        spread,
        r2: if yy > 0.0 { 1.0 - rest / yy } else { 1.0 },
    }
}

/// Hồi quy sau khi bỏ [`WARM_UP`] lần đầu; hai nửa có độ dốc gần nhau thì mức rò là tuyến tính.
fn report(name: &str, samples: &[Memory], value: fn(&Memory) -> u64) {
    let points: Vec<(f64, f64)> = samples
        .iter()
        .enumerate()
        .skip(WARM_UP)
        .map(|(i, m)| (i as f64, value(m) as f64))
        .collect();
    // Đủ dùng khi trần dừng phép đo sớm; bỏ lần đầu, vốn gồm cả phần khởi động.
    if let [_, second, .., last] = samples {
        let grown = value(last) as f64 - value(second) as f64;
        let each = grown / (samples.len() - 2) as f64;
        println!("MEAN {name}: {each:.0} byte/lần ({:.3} MiB)", each / MIB);
    }
    if points.len() < 8 {
        return println!("FIT {name}: chỉ {} điểm, không tính", points.len());
    }
    let (first, second) = points.split_at(points.len() / 2);
    let all = fit(&points);
    println!(
        "FIT {name}: {:.0} ± {:.0} byte/lần ({:.3} MiB), phần dư {:.0} byte, R² {:.4}, nửa đầu {:.0}, nửa sau {:.0}, {} điểm",
        all.slope,
        all.error,
        all.slope / MIB,
        all.spread,
        all.r2,
        fit(first).slope,
        fit(second).slope,
        points.len()
    );
}

/// Nạp ảnh rồi vẽ một khung có ảnh và chữ.
fn draw(renderer: &mut OffscreenRenderer, text: &mut TextSystem) -> Result<Image, Error> {
    let pixels = vec![200; (IMAGE_SIDE * IMAGE_SIDE * 4) as usize];
    let image = DecodedImage::from_rgba8(IMAGE_SIDE, IMAGE_SIDE, pixels).expect("image");
    let texture = renderer.create_texture(&image).expect("texture");
    let mut list = DisplayList::new();
    let area = Rect::new(Point::new(20.0, 60.0), Size::new(400.0, 400.0));
    list.push_image(ImagePrimitive::new(texture, area));
    list.push_text(TextPrimitive::new(
        Point::new(20.0, 10.0),
        "Phở bò tái chín",
        Color::WHITE,
        TextStyle::new(24.0),
    ));
    renderer.render(&list, FRAME, 1.0, Color::BLACK, Some(text))
}

/// Một vòng: tạo bộ vẽ, vẽ, kết thúc theo `ending`, thả. Trả vật canh của device và số byte bộ cấp phát của wgpu còn giữ sau khi thả.
fn round(
    config: OffscreenConfig,
    text: &mut TextSystem,
    ending: Ending,
) -> Result<(Weak<()>, u64), Error> {
    let mut renderer = OffscreenRenderer::new(config)?;
    let canary = renderer.device_canary();
    for _ in 0..FRAMES {
        draw(&mut renderer, text)?;
    }
    let device = renderer.gpu.core.device.clone();
    match ending {
        Ending::Healthy => {}
        Ending::Idle => {
            device.destroy();
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
        }
        Ending::MidFrame => {
            let health = Arc::clone(&renderer.gpu.textures.health());
            arm(Stage::Submit, FrameFault::Lost, health);
            let lost = draw(&mut renderer, text).err();
            assert!(matches!(lost, Some(Error::DeviceLost(_))), "{lost:?}");
            assert!(!disarm(), "khung không tới điểm tiêm");
        }
    }
    renderer.release().map_err(Error::Device)?;
    let reserved = device.generate_allocator_report();
    Ok((canary, reserved.map_or(0, |r| r.total_reserved_bytes)))
}

fn measure(ending: Ending) {
    let rounds = setting("MACON_LEAK_ROUNDS", 60) as usize;
    let cap = setting("MACON_LEAK_CAP_MIB", 2048) * 1024 * 1024;
    let hardware = setting("MACON_LEAK_HARDWARE", 0) != 0;
    let config = OffscreenConfig::new().with_prefer_software(!hardware);
    let card = OffscreenRenderer::new(config).expect("renderer");
    println!("CARD {}", card.card());
    drop(card);
    let mut text = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let mut probe = Probe::new();
    let start = probe.read();
    let (mut samples, mut canaries) = (Vec::new(), Vec::new());
    let mut table =
        String::from("lần rss_kib private_kib gpu_kib luồng device queue wgpu_giữ_kib\n");
    let mut stopped = None;
    for i in 1..=rounds {
        let reserved = match round(config, &mut text, ending) {
            Ok((canary, reserved)) => {
                canaries.push(canary);
                reserved
            }
            Err(e) => {
                stopped = Some(format!("lần {i}: {e}"));
                break;
            }
        };
        let now = probe.read();
        let devices = canaries.iter().filter(|c| c.strong_count() > 0).count();
        let kib = |bytes: u64| bytes / 1024;
        writeln!(
            table,
            "{i} {} {} {} {} {devices} {} {}",
            kib(now.rss),
            kib(now.private),
            kib(now.gpu),
            now.threads,
            kept_queues(),
            kib(reserved)
        )
        .expect("a string");
        samples.push(now);
        let grown = |now: u64, start: u64| now.saturating_sub(start);
        let worst = grown(now.rss, start.rss)
            .max(grown(now.private, start.private))
            .max(grown(now.gpu, start.gpu));
        if worst > cap {
            stopped = Some(format!("lần {i}: tăng {} MiB, quá trần", worst >> 20));
            break;
        }
    }
    print!("{table}");
    if let Some(why) = &stopped {
        println!("STOPPED {why}");
    }
    report("rss", &samples, |m| m.rss);
    report("private", &samples, |m| m.private);
    report("gpu", &samples, |m| m.gpu);
    report("luồng", &samples, |m| m.threads);
    let alive = canaries.iter().filter(|c| c.strong_count() > 0).count();
    let lost = if ending == Ending::Healthy {
        0
    } else {
        canaries.len()
    };
    assert_eq!((alive, kept_queues()), (lost, lost), "số device, số queue");
    drop_kept_queues(true);
    let end = probe.read();
    println!(
        "AFTER thả hết queue bị rò: rss {} KiB, private {} KiB, gpu {} KiB, {} luồng",
        end.rss / 1024,
        end.private / 1024,
        end.gpu / 1024,
        end.threads
    );
    assert!(canaries.iter().all(|c| c.strong_count() == 0));
    println!("DONE {} lần", samples.len());
}

#[test]
#[ignore = "đo bộ nhớ: chạy riêng một tiến trình"]
fn no_loss() {
    measure(Ending::Healthy);
}

#[test]
#[ignore = "đo bộ nhớ: chạy riêng một tiến trình"]
fn lost_while_idle() {
    measure(Ending::Idle);
}

#[test]
#[ignore = "đo bộ nhớ: chạy riêng một tiến trình"]
fn lost_in_a_frame() {
    measure(Ending::MidFrame);
}

#[test]
fn the_fit_finds_a_known_line() {
    let line: Vec<_> = (0..20)
        .map(|i| (f64::from(i), 5.0 + 3.0 * f64::from(i)))
        .collect();
    let exact = fit(&line);
    assert!((exact.slope - 3.0).abs() < 1e-9 && exact.r2 > 0.999_999);
    let flat = fit(&[(0.0, 1.0), (1.0, 2.0), (2.0, 1.0), (3.0, 2.0), (4.0, 1.0)]);
    assert!(flat.slope.abs() < 1e-9 && flat.r2 < 1e-9 && flat.spread > 0.5);
}
