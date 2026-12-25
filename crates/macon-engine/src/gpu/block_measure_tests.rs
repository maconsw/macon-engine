//! ĐO giá của cỡ khối bộ nhớ (`backend::memory_hints`, issue #311) và của vòng bộ đệm nạp (`uploads`, issue #452): bộ nhớ lúc rảnh,
//! và thời gian CPU mỗi khung khi đổi cỡ hay nạp ảnh lớn liên tục. Phép đo là `#[ignore]`; cách chạy và cách đọc ở `changes/ISSUE-311-blocks/README.md`.
//!
//! Không mở cửa sổ: bộ vẽ dựng bằng `window_gpu`, vẽ lên một texture thay cho bề mặt. Texture đó lấy bộ nhớ từ wgpu, còn bề mặt
//! thật lấy từ driver, nên mỗi lần đổi cỡ ở đây xin THÊM một texture cỡ cửa sổ so với thật. Việc kéo cửa sổ thật chưa được đo.
//!
//! Khối mới đếm bằng cách so danh sách cỡ khối ở vài thời điểm trong khung, nên là cận dưới: khối sinh rồi mất giữa hai thời điểm,
//! hay thay đúng một khối cùng cỡ, thì không thấy.
//!
//! Biến môi trường: `MACON_BLOCKS_HARDWARE=1` (card thật), `MACON_BLOCKS_STEPS` (200), `MACON_BLOCKS_ROUNDS` (4),
//! `MACON_BLOCKS_CAP_MIB` (1536), `MACON_BLOCKS_PACE_US` (5000: 200 khung mỗi giây), `WGPU_BACKEND`. Riêng `idle_renderer`:
//! `MACON_BLOCKS_ARM`, `MACON_BLOCKS_SIZE`, `MACON_BLOCKS_MSAA`.

#![cfg(any(windows, target_os = "linux"))]

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::backend::{HINTS, wgpu_instance};
use super::context::Gpu;
use super::lock::lock_gpu;
use super::scope::with_frame_scopes;
use super::surface::{Card, FRAME_LATENCY, settle_frame, window_gpu};
use super::unpremultiply::{FORMAT, read_rgba, surface_stand_in};
use crate::display_list::{
    ClipGroup, ClipShape, DisplayList, ImagePrimitive, PathPrimitive, RectPrimitive, TextPrimitive,
    ViewportPrimitive,
};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::image::DecodedImage;
use crate::graphics::msaa::Msaa;
use crate::graphics::path::{FillRule, PathBuilder};
use crate::graphics::texture::TextureHandle;
use crate::memory::MemoryLedger;
use crate::resource::GpuHealth;
use crate::text::{TextStyle, TextSystem};
use crate::time::Instant;

const FONT: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
const MIB: u64 = 1024 * 1024;
/// Khung vẽ trước khi đo: atlas chữ, pipeline và buffer đã có đủ.
const WARM_UP: u32 = 10;
/// Cạnh của ảnh nạp mỗi khung (16 MiB).
const UPLOAD_SIDE: u32 = 2048;
const SIZES: [(&str, (u32, u32)); 3] = [
    ("1080p", (1920, 1080)),
    ("1440p", (2560, 1440)),
    ("4k", (3840, 2160)),
];
/// Đuôi `-ring`: có vòng bộ đệm nạp. `performance` là engine trước issue #452. `performance-2` là đối chứng, giống hệt
/// `performance`, nên chênh lệch giữa hai bên là nhiễu của phép đo.
const ARMS: [&str; 4] = [
    "performance",
    "usage-ring",
    "performance-ring",
    "performance-2",
];
/// Thứ tự bốn lựa chọn của mỗi vòng: sau bốn vòng, mỗi lựa chọn đứng mỗi vị trí một lần và theo sau mỗi lựa chọn khác một lần.
const ORDERS: [[usize; 4]; 4] = [[0, 1, 3, 2], [1, 2, 0, 3], [2, 3, 1, 0], [3, 0, 2, 1]];
/// Mức tăng được chấp nhận so với `performance`, mili giây.
const P95_LIMIT: f64 = 1.0;
const MAX_LIMIT: f64 = 4.0;

fn hints(arm: &str) -> wgpu::MemoryHints {
    match arm.trim_end_matches("-ring") {
        "performance" | "performance-2" => wgpu::MemoryHints::Performance,
        "usage" => wgpu::MemoryHints::MemoryUsage,
        "manual-32-256" => wgpu::MemoryHints::Manual {
            suballocated_device_memory_block_size: 32 * MIB..256 * MIB,
        },
        _ => panic!("lựa chọn {arm}"),
    }
}

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |v| v.parse().expect("a number"))
}

/// Bộ nhớ của tiến trình, byte. `gpu`: bộ nhớ riêng của card mà hệ điều hành tính cho tiến trình (chỉ Windows).
#[derive(Clone, Copy)]
struct Memory {
    private: u64,
    gpu: u64,
}

#[cfg(target_os = "linux")]
struct Probe;

#[cfg(target_os = "linux")]
impl Probe {
    fn new() -> Self {
        Self
    }

    fn read(&mut self) -> Memory {
        let maps = std::fs::read_to_string("/proc/self/smaps_rollup").expect("smaps_rollup");
        let kib = |name: &str| -> u64 {
            let line = maps.lines().find(|l| l.starts_with(name));
            let value = line.and_then(|l| l.split_whitespace().nth(1));
            value.expect(name).parse().expect(name)
        };
        Memory {
            private: (kib("Private_Clean:") + kib("Private_Dirty:") + kib("Swap:")) * 1024,
            gpu: 0,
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
             [Console]::Out.WriteLine(\"$($p.PrivateMemorySize64) $([int64]$g)\") }}"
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
        let values: Vec<u64> = line
            .split_whitespace()
            .map(|v| v.parse().expect("a number"))
            .collect();
        let [private, gpu] = values[..] else {
            panic!("hai số: {line}");
        };
        Memory { private, gpu }
    }
}

#[cfg(windows)]
impl Drop for Probe {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

fn image(side: u32, shade: u8) -> DecodedImage {
    let pixels = vec![shade; (side * side * 4) as usize];
    DecodedImage::from_rgba8(side, side, pixels).expect("image")
}

/// Một màn hình giao diện phủ `size`: ô, chữ, một viewport chiếm 3/4 mỗi chiều (đích riêng, đổi cỡ theo cửa sổ), một clip bo góc,
/// một path và `texture`. `step` làm nó động.
fn screen(size: (u32, u32), step: u32, texture: TextureHandle) -> DisplayList {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let mut list = DisplayList::new();
    for i in 0..400_u32 {
        let at = Point::new((i % 40) as f32 * w / 40.0, (i / 40) as f32 * h / 10.0);
        let shade = ((i + step) % 10) as f32 / 10.0;
        let cell = Rect::new(at, Size::new(24.0, 30.0));
        list.push_rect(RectPrimitive::new(cell, Color::rgb(shade, 0.4, 0.6)).rounded(6.0));
    }
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        Rect::new(Point::new((step % 200) as f32, 10.0), Size::new(60.0, 60.0)),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    let inside = Rect::new(
        Point::new((w / 8.0).floor(), (h / 8.0).floor()),
        Size::new((w * 0.75).floor(), (h * 0.75).floor()),
    );
    let blue = Color::rgb(0.0, 0.0, 0.4);
    list.push_viewport(ViewportPrimitive::new(inside, blue, content));
    for i in 0..40_u32 {
        list.push_text(TextPrimitive::new(
            Point::new(20.0 + (i % 4) as f32 * 300.0, 420.0 + (i / 4) as f32 * 24.0),
            format!("Dòng {i}: phở bò tái {}", (step + i) % 100),
            Color::WHITE,
            TextStyle::new(16.0),
        ));
    }
    let area = Rect::new(Point::new(600.0, 420.0), Size::new(300.0, 200.0));
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(area, Color::rgb(1.0, 0.0, 1.0)));
    list.push_clip(ClipGroup::new(ClipShape::rounded_rect(area, 20.0), content).expect("clip"));
    let mut path = PathBuilder::new();
    path.move_to(Point::new(940.0, 420.0));
    path.line_to(Point::new(1180.0, 440.0 + (step % 50) as f32));
    path.line_to(Point::new(1000.0, 640.0));
    path.close();
    let path = path.finish().expect("path");
    let yellow = Color::rgb(1.0, 1.0, 0.0);
    list.push_path(PathPrimitive::fill(path, FillRule::NonZero, yellow));
    let area = Rect::new(Point::new(300.0, 100.0), Size::new(256.0, 256.0));
    list.push_image(ImagePrimitive::new(texture, area));
    list
}

/// Cỡ cửa sổ ở bước `step` của một lần kéo quanh `base`: mỗi bước 16x9 pixel, tới ±160x90 rồi quay lại.
fn dragged(base: (u32, u32), step: u32) -> (u32, u32) {
    let k = step % 40;
    let k = if k < 20 { k } else { 40 - k };
    (base.0 - 160 + 16 * k, base.1 - 90 + 9 * k)
}

/// Các khối có ở `now` mà không có ở `before`.
fn added(before: &[u64], now: &[u64]) -> Vec<u64> {
    let mut rest = before.to_vec();
    let mut new = now.to_vec();
    new.retain(|size| match rest.iter().position(|r| r == size) {
        Some(i) => {
            rest.swap_remove(i);
            false
        }
        None => true,
    });
    new
}

/// Một khung đã đo.
struct Sample {
    /// Thời gian CPU của cả khung: dọn, thay texture thay bề mặt, nạp ảnh, vẽ và gửi lệnh. Không tính lúc chờ GPU và lúc đếm khối.
    total: Duration,
    /// Riêng phần thay texture thay bề mặt.
    surface: Duration,
    new_blocks: Vec<u64>,
    /// Byte wgpu dành nhiều nhất trong khung.
    reserved: u64,
    /// Khung phải chờ GPU: phần dọn của lần chờ đó không nằm trong `total`.
    waited: bool,
}

/// Bộ vẽ cửa sổ, vẽ lên texture thay cho bề mặt. Người dùng giữ khoá GPU.
struct Window {
    gpu: Gpu,
    target: wgpu::Texture,
    text: TextSystem,
    texture: TextureHandle,
    sent: u32,
    done: Arc<AtomicU32>,
}

impl Window {
    fn open(arm: &str, size: (u32, u32), msaa: Msaa) -> Self {
        let hardware = setting("MACON_BLOCKS_HARDWARE", 0) != 0;
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: !hardware,
            ..Default::default()
        };
        let instance = wgpu_instance().expect("instance");
        let adapter = pollster::block_on(instance.request_adapter(&options)).expect("adapter");
        let card = Card::of(&adapter.get_info());
        assert_eq!(card.software, !hardware, "{card}");
        let opaque = [wgpu::CompositeAlphaMode::Opaque];
        let health = Arc::new(GpuHealth::default());
        HINTS.set(Some(hints(arm)));
        let built = window_gpu(&adapter, &[FORMAT], &opaque, msaa, &health);
        HINTS.set(None);
        let mut gpu = built.expect("bộ vẽ").gpu;
        gpu.attach_memory(&MemoryLedger::new()).expect("ledger");
        gpu.textures.uploads.off = !arm.ends_with("-ring");
        Self {
            target: surface_stand_in(&gpu.core.device, size),
            text: TextSystem::with_font_data(FONT.to_vec()).expect("font"),
            texture: gpu.create_texture(&image(512, 200)).expect("texture"),
            gpu,
            sent: 0,
            done: Arc::default(),
        }
    }

    fn blocks(&self) -> Vec<u64> {
        let report = self.gpu.core.device.generate_allocator_report();
        report.map_or_else(Vec::new, |r| r.blocks.iter().map(|b| b.size).collect())
    }

    /// Số bộ đệm tạm đã tạo cho các lần nạp lớn: của vòng, và của wgpu khi lần nạp không qua vòng.
    fn upload_buffers(&self) -> u64 {
        self.gpu.textures.uploads.created + self.gpu.textures.uploads.bypassed
    }

    fn wait(&self) {
        let how = wgpu::PollType::wait_indefinitely();
        self.gpu.core.device.poll(how).expect("poll");
    }

    fn pending(&self) -> u32 {
        self.sent - self.done.load(Ordering::SeqCst)
    }

    /// Một khung cỡ `size`, nạp `upload` thay cho ảnh cũ nếu có. Texture thay bề mặt chỉ tạo lại khi cỡ đổi.
    fn frame(&mut self, size: (u32, u32), step: u32, upload: Option<&DecodedImage>) -> Sample {
        let device = self.gpu.core.device.clone();
        let mut seen = vec![self.blocks()];

        let start = Instant::now();
        device.poll(wgpu::PollType::Poll).expect("poll");
        let mut total = start.elapsed();
        // Như bề mặt thật: không có quá `FRAME_LATENCY` khung đang chờ GPU.
        let waited = self.pending() >= FRAME_LATENCY;
        if waited {
            self.wait();
        }

        let start = Instant::now();
        if (self.target.width(), self.target.height()) != size {
            self.target.destroy();
            self.target = surface_stand_in(&device, size);
        }
        let surface = start.elapsed();
        total += surface;
        seen.push(self.blocks());

        if let Some(image) = upload {
            let start = Instant::now();
            self.gpu.destroy_texture(self.texture).expect("destroy");
            self.texture = self.gpu.create_texture(image).expect("texture");
            total += start.elapsed();
            seen.push(self.blocks());
        }

        let list = screen(size, step, self.texture);
        // Đếm khối giữa khung, và trừ thời gian đếm.
        let middle = Arc::new(Mutex::new((Vec::new(), Duration::ZERO)));
        let (note, probe) = (Arc::clone(&middle), device.clone());
        self.gpu.mid_frame = Some(Box::new(move || {
            let start = Instant::now();
            let report = probe.generate_allocator_report();
            let blocks =
                report.map_or_else(Vec::new, |r| r.blocks.iter().map(|b| b.size).collect());
            *note.lock().expect("blocks") = (blocks, start.elapsed());
        }));
        let start = Instant::now();
        self.gpu.open_texture_attempt();
        let view = self.target.create_view(&Default::default());
        let (gpu, text) = (&mut self.gpu, &mut self.text);
        let ((), errors) = with_frame_scopes(&device, || {
            gpu.draw(&view, Color::BLACK, &list, Some(text), 1.0, size);
            gpu.submit_frame(&Instant::now);
        });
        assert_eq!(errors, Default::default());
        settle_frame(gpu, None, false);
        gpu.end_attempt();
        let drawn = start.elapsed();
        let (blocks, counting) = std::mem::take(&mut *middle.lock().expect("blocks"));
        total += drawn.saturating_sub(counting);
        seen.push(blocks);
        seen.push(self.blocks());

        self.sent += 1;
        let done = Arc::clone(&self.done);
        self.gpu.core.queue.on_submitted_work_done(move || {
            done.fetch_add(1, Ordering::SeqCst);
        });
        let new_blocks = seen.windows(2).flat_map(|w| added(&w[0], &w[1]));
        Sample {
            total,
            surface,
            new_blocks: new_blocks.collect(),
            reserved: seen.iter().map(|s| s.iter().sum()).max().unwrap_or(0),
            waited,
        }
    }
}

/// Việc lặp lại ở mỗi khung.
#[derive(Clone, Copy, PartialEq)]
enum Load {
    Resize,
    Upload,
}

/// Mọi khung của một lựa chọn trong một ca.
#[derive(Default)]
struct Series {
    /// Mili giây của mỗi khung.
    total: Vec<f64>,
    surface: Vec<f64>,
    /// Khung chậm nhất của mỗi vòng.
    round_max: Vec<f64>,
    new_blocks: Vec<u64>,
    /// Bộ đệm tạm tạo cho các lần nạp lớn, trong các khung được đo.
    upload_buffers: u64,
    busy: u32,
    waited: u32,
    reserved: u64,
    stopped: Option<String>,
}

/// Phân vị `p` (0 tới 1) theo hạng gần nhất.
fn percentile(values: &[f64], p: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = (p * sorted.len() as f64).ceil() as usize;
    sorted.get(rank.max(1) - 1).copied().unwrap_or(f64::NAN)
}

/// Mức tăng của p95 và max so với `base`, và có trong hạn không.
fn compare(base: &Series, arm: &Series) -> (f64, f64, bool) {
    let grown = |p| percentile(&arm.total, p) - percentile(&base.total, p);
    let (p95, max) = (grown(0.95), grown(1.0));
    let whole = base.stopped.is_none() && arm.stopped.is_none();
    (p95, max, whole && p95 <= P95_LIMIT && max <= MAX_LIMIT)
}

/// Cỡ khối gộp theo cỡ, vd. `3x64.00MiB`.
fn sizes(blocks: &[u64]) -> String {
    let mut sorted = blocks.to_vec();
    sorted.sort_unstable();
    let groups = sorted.chunk_by(|a, b| a == b);
    let names: Vec<_> = groups
        .map(|g| format!("{}x{:.2}MiB", g.len(), g[0] as f64 / MIB as f64))
        .collect();
    names.join(" ")
}

impl Series {
    fn note(&mut self, sample: Sample) {
        self.total.push(sample.total.as_secs_f64() * 1e3);
        self.surface.push(sample.surface.as_secs_f64() * 1e3);
        self.busy += u32::from(!sample.new_blocks.is_empty());
        self.new_blocks.extend(sample.new_blocks);
        self.waited += u32::from(sample.waited);
        self.reserved = self.reserved.max(sample.reserved);
    }

    fn print(&self, case: &str, arm: &str) {
        let of = |p| percentile(&self.total, p);
        println!(
            "TIME {case} {arm}: p50 {:.3} p95 {:.3} p99 {:.3} max {:.3} ms, trung vị max mỗi vòng {:.3} ms, riêng texture thay bề mặt \
             p95 {:.3} max {:.3} ms, {} khung, {} khung chờ GPU",
            of(0.5),
            of(0.95),
            of(0.99),
            of(1.0),
            percentile(&self.round_max, 0.5),
            percentile(&self.surface, 0.95),
            percentile(&self.surface, 1.0),
            self.total.len(),
            self.waited,
        );
        println!(
            "BLOCKS {case} {arm}: {} khối mới ở {} khung, dành nhiều nhất {} MiB [{}]",
            self.new_blocks.len(),
            self.busy,
            self.reserved / MIB,
            sizes(&self.new_blocks)
        );
        println!(
            "BUFFERS {case} {arm}: {} bộ đệm nạp tạo mới trong {} khung",
            self.upload_buffers,
            self.total.len()
        );
        if let Some(why) = &self.stopped {
            println!("STOPPED {case} {arm}: {why}");
        }
    }
}

/// Một vòng của một lựa chọn: bộ vẽ mới, làm ấm, các khung được đo, rồi một khung ở cỡ `base`. Trả ảnh của khung đó.
fn round(
    arm: &str,
    base: (u32, u32),
    msaa: Msaa,
    load: Load,
    series: &mut Series,
) -> Option<Vec<u8>> {
    let steps = setting("MACON_BLOCKS_STEPS", 200) as u32;
    let cap = setting("MACON_BLOCKS_CAP_MIB", 1536) * MIB;
    let pace = Duration::from_micros(setting("MACON_BLOCKS_PACE_US", 5000));
    let mut window = Window::open(arm, base, msaa);
    for step in 0..WARM_UP {
        let upload = (load == Load::Upload).then(|| image(UPLOAD_SIDE, step as u8));
        window.frame(base, step, upload.as_ref());
    }
    window.wait();
    let first = series.total.len();
    let buffers = window.upload_buffers();
    let mut next = Instant::now();
    for step in 0..steps {
        let size = match load {
            Load::Resize => dragged(base, step),
            Load::Upload => base,
        };
        let upload = (load == Load::Upload).then(|| image(UPLOAD_SIDE, step as u8));
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
        next = Instant::now() + pace;
        let sample = window.frame(size, step, upload.as_ref());
        let reserved = sample.reserved;
        series.note(sample);
        if reserved > cap {
            series.stopped = Some(format!(
                "bước {step}: dành {} MiB, quá trần",
                reserved / MIB
            ));
            break;
        }
    }
    series.upload_buffers += window.upload_buffers() - buffers;
    series
        .round_max
        .push(percentile(&series.total[first..], 1.0));
    if series.stopped.is_some() {
        window.wait();
        return None;
    }
    window.frame(base, steps, None);
    window.wait();
    let core = &window.gpu.core;
    Some(read_rgba(&core.device, &core.queue, &window.target))
}

fn measure(load: Load) {
    let _gpu = lock_gpu();
    let rounds = setting("MACON_BLOCKS_ROUNDS", 4) as usize;
    let name = if load == Load::Resize {
        "đổi-cỡ"
    } else {
        "nạp-ảnh"
    };
    let mut different = 0;
    for (size_name, size) in SIZES {
        for (samples, msaa) in [(1, Msaa::Off), (4, Msaa::X4)] {
            let case = format!("{name} {size_name} {samples}x");
            let mut series: [Series; ARMS.len()] = Default::default();
            let mut first: Option<Vec<u8>> = None;
            let (mut same, mut images) = (0, 0);
            for i in 0..rounds {
                for arm in ORDERS[i % ORDERS.len()] {
                    let series = &mut series[arm];
                    if series.stopped.is_some() {
                        continue;
                    }
                    let Some(drawn) = round(ARMS[arm], size, msaa, load, series) else {
                        continue;
                    };
                    images += 1;
                    same += i32::from(*first.get_or_insert_with(|| drawn.clone()) == drawn);
                }
            }
            for (arm, series) in ARMS.iter().zip(&series) {
                series.print(&case, arm);
            }
            for (arm, series_of_arm) in ARMS.iter().zip(&series).skip(1) {
                let (p95, max, good) = compare(&series[0], series_of_arm);
                let verdict = if good { "ĐẠT" } else { "TRƯỢT" };
                println!("VERDICT {case} {arm}: p95 {p95:+.3} ms, max {max:+.3} ms: {verdict}");
            }
            println!("IMAGE {case}: {same}/{images} ảnh giống từng byte");
            different += images - same;
        }
    }
    assert_eq!(different, 0, "có ảnh khác nhau");
}

#[test]
#[ignore = "đo"]
fn resize_every_frame() {
    measure(Load::Resize);
}

#[test]
#[ignore = "đo"]
fn upload_every_frame() {
    measure(Load::Upload);
}

/// Bộ nhớ của một bộ vẽ đã vẽ vài khung rồi đứng yên. Mỗi ca một tiến trình, để ca trước không để lại gì.
#[test]
#[ignore = "đo"]
fn idle_renderer() {
    let _gpu = lock_gpu();
    let text = |name: &str, default: &str| std::env::var(name).unwrap_or(default.to_owned());
    let arm = text("MACON_BLOCKS_ARM", "usage-ring");
    let size_name = text("MACON_BLOCKS_SIZE", "1080p");
    let samples = setting("MACON_BLOCKS_MSAA", 1);
    let msaa = if samples == 4 { Msaa::X4 } else { Msaa::Off };
    let found = SIZES.iter().find(|(name, _)| *name == size_name);
    let size = found.expect("MACON_BLOCKS_SIZE").1;

    let mut probe = Probe::new();
    // Lần đọc đầu làm ấm chính bộ đọc.
    probe.read();
    let start = probe.read();
    let mut window = Window::open(&arm, size, msaa);
    for step in 0..WARM_UP {
        window.frame(size, step, None);
        window.wait();
    }
    let mut print = |window: &Window, what: &str| {
        let now = probe.read();
        let grown = |now: u64, start: u64| (now as i64 - start as i64) as f64 / MIB as f64;
        let report = window.gpu.core.device.generate_allocator_report();
        let (reserved, used) = report.map_or((0, 0), |r| {
            (r.total_reserved_bytes, r.total_allocated_bytes)
        });
        println!(
            "IDLE {size_name} {samples}x {arm} {what}: dành {:.1} dùng {:.1} VRAM {:+.1} private {:+.1} MiB, khối [{}]",
            reserved as f64 / MIB as f64,
            used as f64 / MIB as f64,
            grown(now.gpu, start.gpu),
            grown(now.private, start.private),
            sizes(&window.blocks())
        );
    };
    print(&window, "cả-texture-thay-bề-mặt");
    // Bề mặt thật không lấy bộ nhớ của wgpu, nên đọc lại khi không có nó.
    window.target.destroy();
    window.wait();
    print(&window, "không-bề-mặt");
}

#[test]
fn added_blocks_are_counted_by_size() {
    assert_eq!(added(&[1, 2, 2], &[2, 2, 1]), [0_u64; 0]);
    assert_eq!(added(&[1, 2], &[2, 2, 3]), [2, 3]);
    assert_eq!(added(&[], &[4]), [4]);
}

#[test]
fn a_slower_or_stopped_arm_fails_the_comparison() {
    let series = |slow: f64, slowest: f64| {
        let mut total = vec![1.0; 90];
        total.extend([slow; 9]);
        total.push(slowest);
        Series {
            total,
            ..Default::default()
        }
    };
    let base = series(2.0, 5.0);
    assert_eq!(percentile(&base.total, 0.5), 1.0);
    assert_eq!(compare(&base, &series(3.0, 9.0)), (1.0, 4.0, true));
    assert!(!compare(&base, &series(3.5, 9.0)).2, "p95");
    assert!(!compare(&base, &series(3.0, 9.5)).2, "max");
    let stopped = Series {
        stopped: Some("quá trần".into()),
        ..series(2.0, 5.0)
    };
    assert!(!compare(&base, &stopped).2, "dừng giữa chừng");
}

/// Mỗi lựa chọn đứng mỗi vị trí đúng một lần, và theo sau mỗi lựa chọn khác đúng một lần.
#[test]
fn the_order_of_the_arms_is_balanced() {
    for position in 0..ARMS.len() {
        let mut arms: Vec<_> = ORDERS.iter().map(|order| order[position]).collect();
        arms.sort_unstable();
        assert_eq!(arms, [0, 1, 2, 3], "vị trí {position}");
    }
    let pairs = ORDERS
        .iter()
        .flat_map(|o| o.windows(2).map(|w| (w[0], w[1])));
    let pairs: std::collections::BTreeSet<_> = pairs.collect();
    assert_eq!(pairs.len(), 12);
}

#[test]
fn a_drag_changes_the_size_at_every_step_around_the_base() {
    let base = (1920, 1080);
    let steps: Vec<_> = (0..200).map(|step| dragged(base, step)).collect();
    assert!(steps.windows(2).all(|w| w[0] != w[1]));
    assert_eq!(steps.iter().min(), Some(&(1760, 990)));
    assert_eq!(steps.iter().max(), Some(&(2080, 1170)));
}
