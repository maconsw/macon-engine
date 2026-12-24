//! Cảnh đo hai ngân sách P4 và P5 của clip bo góc (`changes/WP-CLIP.md` mục 8). Quy tắc đo và kết luận đăng ký ở
//! `docs/research/clip-p4-p5.md`; công cụ chạy là `changes/WP-CLIP-p4p5/measure.py`.
//!
//! - `p4 <rounded|rect>`: 200 thẻ, mỗi thẻ một nhóm clip chứa 10 hình chữ nhật, đích 1920 × 1080 px, scale 1, mức
//!   `Timings`. Một tiến trình một cảnh; in p50 `encode_ns` và `upload_ns` của 30 khung sau 10 khung khởi động.
//! - `p5 <rounded|rect> ...`: 20 vùng 400 × 300 dp, mỗi vùng một nhóm clip chứa một hình phủ kín vùng, scale 1,5, đích
//!   1920 × 1080 px, mức `GpuTimings`. Mỗi đối số là một khối 30 khung khởi động rồi 120 khung đo; in p50 thời gian
//!   GPU (timestamp) của từng khối. Các khối cùng một bộ vẽ, theo đúng thứ tự đối số.
//!
//! Hai biến thể của một cảnh chỉ khác hình clip: `rounded` là `ClipShape::rounded_rect` bán kính 12 dp, `rect` là
//! `ClipShape::Rect` cùng vùng. Mỗi khối in kèm bộ đếm của khung cuối để công cụ kiểm hai cảnh cùng khối lượng.
//!
//! `cargo run --release --example clip_budget -- <p4|p5> <rounded|rect>... [--software]`
//!
//! Số trên adapter phần mềm không phải ms của GPU thật.

use std::process::ExitCode;

use macon_engine::display_list::{ClipGroup, ClipShape, DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::profile::{FrameStats, Percentiles, ProfileLevel};

/// Bán kính góc của mọi clip bo góc (dp).
const RADIUS: f32 = 12.0;
/// Nền của khung.
const PAGE: Color = Color::rgb(0.92, 0.93, 0.94);

/// Nhóm clip của vùng `rect`; hai biến thể chỉ khác hình clip.
fn clipped(rect: Rect, rounded: bool, content: DisplayList) -> Result<ClipGroup, String> {
    let shape = if rounded {
        ClipShape::rounded_rect(rect, RADIUS)
    } else {
        ClipShape::Rect(rect)
    };
    ClipGroup::new(shape, content).map_err(|e| e.to_string())
}

/// P4: lưới 20 × 10 thẻ 88 × 100 dp. Mỗi thẻ: nền phủ kín thẻ, dải tiêu đề chạm hai góc trên và 8 hàng.
fn card_scene(rounded: bool) -> Result<DisplayList, String> {
    let mut list = DisplayList::new();
    for i in 0..200 {
        let (col, row) = ((i % 20) as f32, (i / 20) as f32);
        let (x, y) = (4.0 + col * 96.0, 4.0 + row * 108.0);
        let card = Rect::new(Point::new(x, y), Size::new(88.0, 100.0));
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(card, Color::rgb(1.0, 1.0, 1.0)));
        content.push_rect(RectPrimitive::new(
            Rect::new(card.origin, Size::new(88.0, 16.0)),
            Color::rgb(0.2 + 0.03 * col, 0.35, 0.7),
        ));
        for k in 0..8 {
            let k = k as f32;
            content.push_rect(RectPrimitive::new(
                Rect::new(Point::new(x, y + 20.0 + k * 10.0), Size::new(88.0, 8.0)),
                Color::rgb(0.85 - 0.04 * k, 0.88, 0.9),
            ));
        }
        list.push_clip(clipped(card, rounded, content)?);
    }
    Ok(list)
}

/// P5: 20 vùng 400 × 300 dp (lưới 5 × 4, chồng nhau, nằm trọn trong đích 1280 × 720 dp), mọi cạnh trên lưới pixel ở
/// scale 1,5.
fn region_scene(rounded: bool) -> Result<DisplayList, String> {
    let mut list = DisplayList::new();
    for i in 0..20 {
        let (col, row) = ((i % 5) as f32, (i / 5) as f32);
        let region = Rect::new(
            Point::new(col * 220.0, row * 140.0),
            Size::new(400.0, 300.0),
        );
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            region,
            Color::rgb(0.2 + 0.15 * col, 0.4, 0.3 + 0.2 * row),
        ));
        list.push_clip(clipped(region, rounded, content)?);
    }
    Ok(list)
}

/// Bộ đếm của một khung, dạng `khoá=giá trị`.
fn counters(s: &FrameStats) -> String {
    format!(
        "primitives={} batches={} passes={} instance_bytes={} skipped={} untimed={}",
        s.primitives,
        s.batches,
        s.passes,
        s.instance_bytes,
        s.effects_skipped,
        s.gpu_passes_untimed
    )
}

fn renderer(software: bool, level: ProfileLevel) -> Result<OffscreenRenderer, String> {
    OffscreenRenderer::new(
        OffscreenConfig::new()
            .with_prefer_software(software)
            .with_profile_level(level),
    )
    .map_err(|e| e.to_string())
}

fn run_p4(rounded: bool, software: bool) -> Result<(), String> {
    let mut r = renderer(software, ProfileLevel::Timings)?;
    let list = card_scene(rounded)?;
    let (mut encode, mut upload) = (Vec::new(), Vec::new());
    for i in 0..40 {
        r.render(&list, Size::new(1920.0, 1080.0), 1.0, PAGE, None)
            .map_err(|e| e.to_string())?;
        if i >= 10 {
            let s = r.last_frame_stats();
            encode.extend(s.encode_ns);
            upload.extend(s.upload_ns);
        }
    }
    let encode = Percentiles::of(encode).ok_or("không có encode_ns")?;
    let upload = Percentiles::of(upload).ok_or("không có upload_ns")?;
    println!(
        "P4 encode_ns={} upload_ns={} n={} {} adapter={}",
        encode.p50,
        upload.p50,
        encode.count,
        counters(&r.last_frame_stats()),
        r.adapter_name()
    );
    Ok(())
}

fn run_p5(blocks: &[bool], software: bool) -> Result<(), String> {
    let mut r = renderer(software, ProfileLevel::GpuTimings)?;
    let scenes = [region_scene(false)?, region_scene(true)?];
    let draw = |r: &mut OffscreenRenderer, rounded: bool| -> Result<FrameStats, String> {
        r.render(
            &scenes[usize::from(rounded)],
            Size::new(1280.0, 720.0),
            1.5,
            PAGE,
            None,
        )
        .map_err(|e| e.to_string())?;
        Ok(r.last_frame_stats())
    };
    for (index, &rounded) in blocks.iter().enumerate() {
        for _ in 0..30 {
            draw(&mut r, rounded)?;
        }
        let mut samples = Vec::new();
        let mut last = draw(&mut r, rounded)?;
        samples.extend(last.gpu);
        let first = last.frame_attempt_id;
        for _ in 1..120 {
            last = draw(&mut r, rounded)?;
            samples.extend(last.gpu);
        }
        let window = first..=last.frame_attempt_id;
        // Mẫu GPU có thể về trễ: vẽ thêm vài khung cùng cảnh (không đo) tới khi có mẫu của khung đo cuối.
        for _ in 0..8 {
            if samples.iter().any(|s| s.attempt_id >= *window.end()) {
                break;
            }
            samples.extend(draw(&mut r, rounded)?.gpu);
        }
        let gpu: Vec<u64> = samples
            .iter()
            .filter(|s| window.contains(&s.attempt_id))
            .map(|s| s.ns)
            .collect();
        let gpu = Percentiles::of(gpu).ok_or("không có mẫu GPU (adapter thiếu timestamp?)")?;
        println!(
            "P5 block={index} rounded={} gpu_ns={} n={} {} adapter={}",
            u8::from(rounded),
            gpu.p50,
            gpu.count,
            counters(&last),
            r.adapter_name()
        );
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let before = args.len();
    args.retain(|a| a != "--software");
    let software = args.len() != before;
    let Some((mode, shapes)) = args.split_first() else {
        return Err("cần p4 hoặc p5".into());
    };
    let blocks = shapes
        .iter()
        .map(|s| match s.as_str() {
            "rounded" => Ok(true),
            "rect" => Ok(false),
            other => Err(format!("hình clip lạ: {other}")),
        })
        .collect::<Result<Vec<_>, _>>()?;
    match (mode.as_str(), blocks.as_slice()) {
        ("p4", [rounded]) => run_p4(*rounded, software),
        ("p5", [_, ..]) => run_p5(&blocks, software),
        _ => Err("dùng: p4 <rounded|rect> hoặc p5 <rounded|rect>...".into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("clip_budget: {e}");
            ExitCode::FAILURE
        }
    }
}
