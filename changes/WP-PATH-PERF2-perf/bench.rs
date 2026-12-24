//! Bench của kit `changes/WP-PATH-PERF2-perf` (WP-PATH-PERF2 mục 7.1, 7.2). KHÔNG thuộc mã sản phẩm: `prepare.sh` chép tệp
//! này vào mỗi cây đo NGOÀI repo thành `crates/macon-engine/examples/path2_bench.rs`. Chỉ dùng API công khai có ở mọi cây.
//!
//! Dùng: `path2_bench --round <i> [--frames 60]`. Cảnh ở 1280 × 720 dp, scale 1, adapter phần mềm:
//! - `base`: 400 hình nền (như `viewport_scene(0)` của `frame_report`); `H1`, `H2`, `H3`: nền cộng cảnh b9 cùng tên;
//! - `H4`: nền cộng 100 path của `H1`, giữa hai path liền nhau có một hình 1 × 1 dp; `base4`: nền cộng 99 hình đó;
//! - `S1`: `H3` với `offset` tăng 1 dp mỗi khung (cùng `Path`, không bao giờ hai khung liền nhau cùng `offset`).
//!
//! Ba khối `hit`, `miss`, `scroll` đảo thứ tự theo vòng; mỗi cảnh có `WARMUP` khung khởi động không đo ngay trước khối
//! của nó, để cây có kho nâng xong lưới trước khung đo đầu tiên.

#[allow(dead_code)]
#[path = "frame_report/path_fixtures.rs"]
mod fixtures;

use std::process::ExitCode;

// Tệp fixture lấy các kiểu path qua `super`.
use macon_engine::display_list::{DisplayList, PathPrimitive, Primitive, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::path::{FillRule, LineCap, LineJoin, Path, PathBuilder, StrokeStyle};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::profile::{FrameStats, GpuSample, Percentiles, ProfileLevel};

const TARGET: Size = Size::new(fixtures::TARGET_W, fixtures::TARGET_H);
const CLEAR: Color = Color::rgb(0.95, 0.95, 0.95);
/// Khung khởi động trước mỗi cảnh (kế hoạch: ≥ 3).
const WARMUP: usize = 5;
/// Khung vẽ thêm tối đa để thu mẫu GPU về trễ.
const DRAIN: usize = 10;

fn base() -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..400 {
        let (col, row) = ((i % 20) as f32, (i / 20) as f32);
        list.push_rect(RectPrimitive::new(
            Rect::new(Point::new(col * 64.0, row * 36.0), Size::new(60.0, 32.0)),
            Color::rgb(0.2 + 0.03 * col, 0.25, 0.3 + 0.02 * row),
        ));
    }
    list
}

/// Hình xen giữa path `k` và `k + 1` của `H4`.
fn separator(k: usize) -> RectPrimitive {
    let c = fixtures::cell(k);
    RectPrimitive::new(
        Rect::new(Point::new(c.x, c.y), Size::new(1.0, 1.0)),
        fixtures::colour(k),
    )
}

fn with(list: &DisplayList, extra: impl IntoIterator<Item = Primitive>) -> DisplayList {
    let mut out = list.clone();
    for p in extra {
        out.push(p);
    }
    out
}

/// `list` với mọi path dịch `(dx, 0)` dp.
fn shifted(list: &DisplayList, dx: f32) -> Vec<Primitive> {
    let shift = |p: &Primitive| match p {
        Primitive::Path(p) => Primitive::Path(p.clone().with_offset(Point::new(dx, 0.0))),
        other => other.clone(),
    };
    list.iter().map(shift).collect()
}

struct Scenes {
    base: DisplayList,
    /// Tên, list đầy đủ: `base`, `H1`, `H2`, `H3`, `base4`, `H4`.
    still: Vec<(&'static str, DisplayList)>,
    /// Phần path của `H3`.
    chart: DisplayList,
}

impl Scenes {
    fn new() -> Result<Self, String> {
        let base = base();
        let mut still = vec![("base", base.clone())];
        let mut chart = DisplayList::new();
        let mut small = Vec::new();
        for (name, paths, _, _) in fixtures::hit_scenes()? {
            still.push((name, with(&base, paths.iter().cloned())));
            match name {
                "H1" => small = paths.iter().cloned().collect(),
                "H3" => chart = paths,
                _ => {}
            }
        }
        let gaps = small.len().saturating_sub(1);
        let mut mixed = Vec::new();
        for (k, p) in small.into_iter().enumerate() {
            if k > 0 {
                mixed.push(Primitive::Rect(separator(k - 1)));
            }
            mixed.push(p);
        }
        let only = (0..gaps).map(|k| Primitive::Rect(separator(k)));
        still.push(("base4", with(&base, only)));
        still.push(("H4", with(&base, mixed)));
        Ok(Self { base, still, chart })
    }

    /// Khung `k` của `S1`.
    fn scroll(&self, k: usize) -> DisplayList {
        with(&self.base, shifted(&self.chart, k as f32))
    }
}

fn renderer(level: ProfileLevel) -> Result<OffscreenRenderer, String> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_profile_level(level);
    OffscreenRenderer::new(config).map_err(|e| e.to_string())
}

fn draw(r: &mut OffscreenRenderer, list: &DisplayList) -> Result<FrameStats, String> {
    r.render(list, TARGET, 1.0, CLEAR, None)
        .map_err(|e| e.to_string())?;
    Ok(r.last_frame_stats())
}

fn p50(values: Vec<u64>) -> Result<u64, String> {
    Percentiles::of(values)
        .map(|p| p.p50)
        .ok_or_else(|| "thiếu số đo thời gian".into())
}

fn ns(value: Option<u64>) -> Result<u64, String> {
    value.ok_or_else(|| "thiếu số đo thời gian".into())
}

/// Mọi primitive phải được vẽ: số đo của khung có path bị bỏ không dùng được.
fn nothing_dropped(r: &OffscreenRenderer, what: &str) -> Result<(), String> {
    let d = r.resource_stats().diagnostics;
    if d == macon_engine::Diagnostics::default() {
        return Ok(());
    }
    Err(format!("{what}: có primitive bị bỏ hay lùi: {d:?}"))
}

/// Bộ đếm (và thời gian, chỉ báo) của khung 1, 2, 3 trên một bộ vẽ mới: D1, D2, D3, D9.
fn count(scenes: &Scenes) -> Result<(), String> {
    let mut lists: Vec<(&str, Vec<DisplayList>)> = scenes
        .still
        .iter()
        .map(|(name, list)| (*name, vec![list.clone(); 3]))
        .collect();
    lists.push(("S1", (0..3).map(|k| scenes.scroll(k)).collect()));
    for (name, frames) in lists {
        let mut r = renderer(ProfileLevel::Timings)?;
        for (k, list) in frames.iter().enumerate() {
            let s = draw(&mut r, list)?;
            println!(
                "P2 count scene={name} frame={} instance_bytes={} buffers={} batches={} encode_ns={} upload_ns={} \
                 frame_ns={}",
                k + 1,
                s.instance_bytes,
                s.buffers_created,
                s.batches,
                ns(s.encode_ns)?,
                ns(s.upload_ns)?,
                ns(s.frame_ns)?
            );
        }
        nothing_dropped(&r, name)?;
    }
    Ok(())
}

/// Một cảnh của một khối: `WARMUP` khung khởi động rồi `frames` khung đo; `list(k)` dựng ngoài khoảng đo của `render`.
fn block(
    r: &mut OffscreenRenderer,
    key: &str,
    frames: usize,
    mut list: impl FnMut(usize) -> Result<DisplayList, String>,
) -> Result<(), String> {
    for k in 0..WARMUP {
        draw(r, &list(k)?)?;
    }
    let (mut encode, mut upload, mut both) = (Vec::new(), Vec::new(), Vec::new());
    let (mut bytes, mut buffers) = (Vec::new(), Vec::new());
    for k in 0..frames {
        let s = draw(r, &list(WARMUP + k)?)?;
        let (e, u) = (ns(s.encode_ns)?, ns(s.upload_ns)?);
        encode.push(e);
        upload.push(u);
        both.push(e + u);
        bytes.push(s.instance_bytes);
        buffers.push(s.buffers_created);
    }
    nothing_dropped(r, key)?;
    let range = |v: &[u64]| {
        format!(
            "{}..{}",
            v.iter().min().copied().unwrap_or(0),
            v.iter().max().copied().unwrap_or(0)
        )
    };
    println!(
        "P2 time key={key} frames={frames} instance_bytes={} buffers={} encode_ns={} upload_ns={} both_ns={}",
        range(&bytes),
        range(&buffers),
        p50(encode)?,
        p50(upload)?,
        p50(both)?
    );
    Ok(())
}

fn hit(scenes: &Scenes, round: usize, frames: usize) -> Result<(), String> {
    let mut r = renderer(ProfileLevel::Timings)?;
    let n = scenes.still.len();
    for k in 0..n {
        let (name, list) = &scenes.still[(k + round) % n];
        block(&mut r, &format!("hit:{name}"), frames, |_| Ok(list.clone()))?;
    }
    Ok(())
}

fn miss(round: usize, frames: usize) -> Result<(), String> {
    let mut r = renderer(ProfileLevel::Timings)?;
    let mut cases = [("empty", 0), ("stroke1k", 1_000), ("stroke10k", 10_000)];
    cases.rotate_left(round % 3);
    for (name, lines) in cases {
        block(&mut r, &format!("miss:{name}"), frames, |_| {
            let mut list = DisplayList::new();
            if lines > 0 {
                list.push_path(fixtures::miss_path(lines)?);
            }
            Ok(list)
        })?;
    }
    Ok(())
}

fn scroll(scenes: &Scenes, frames: usize) -> Result<(), String> {
    let mut r = renderer(ProfileLevel::Timings)?;
    block(&mut r, "scroll:S1", frames, |k| Ok(scenes.scroll(k)))
}

/// T5: trung vị thời gian GPU của lần thử (một pass) trên `frames` khung sau khởi động, ghép mẫu theo `attempt_id`.
fn gpu(scenes: &Scenes, round: usize, frames: usize) -> Result<(), String> {
    let names = ["H1", "H2", "H3", "H4", "S1"];
    for k in 0..names.len() {
        let name = names[(k + round) % names.len()];
        let still = scenes.still.iter().find(|(n, _)| *n == name);
        let list = |k: usize| still.map_or_else(|| scenes.scroll(k), |(_, l)| l.clone());
        let mut r = renderer(ProfileLevel::GpuTimings)?;
        for k in 0..WARMUP {
            draw(&mut r, &list(k))?;
        }
        let mut samples: Vec<GpuSample> = Vec::new();
        let (mut first, mut last) = (None, 0);
        for k in 0..frames {
            let s = draw(&mut r, &list(WARMUP + k))?;
            first.get_or_insert(s.frame_attempt_id);
            last = s.frame_attempt_id;
            samples.extend(s.gpu);
        }
        for k in 0..DRAIN {
            if samples.iter().any(|s| s.attempt_id >= last) {
                break;
            }
            samples.extend(draw(&mut r, &list(WARMUP + frames + k))?.gpu);
        }
        nothing_dropped(&r, name)?;
        let window = first.unwrap_or(0)..=last;
        samples.retain(|s| window.contains(&s.attempt_id));
        samples.sort_unstable_by_key(|s| s.attempt_id);
        samples.dedup_by_key(|s| s.attempt_id);
        println!(
            "P2 gpu key=gpu:{name} frames={frames} samples={} gpu_ns={}",
            samples.len(),
            p50(samples.iter().map(|s| s.ns).collect())?
        );
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let (mut round, mut frames) = (None, 60);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().and_then(|v| v.parse::<usize>().ok());
        let value = value.ok_or_else(|| format!("{flag}: cần một số nguyên"))?;
        match flag.as_str() {
            "--round" => round = Some(value),
            "--frames" => frames = value,
            _ => return Err(format!("cờ lạ: {flag}")),
        }
    }
    let round = round.ok_or("thiếu --round")?;
    if frames == 0 {
        return Err("--frames phải lớn hơn 0".into());
    }
    let scenes = Scenes::new()?;
    let adapter = renderer(ProfileLevel::Off)?.adapter_name().to_string();
    println!(
        "P2 start round={round} adapter={}",
        adapter.replace(' ', "_")
    );
    count(&scenes)?;
    let blocks: [&dyn Fn() -> Result<(), String>; 3] = [
        &|| hit(&scenes, round, frames),
        &|| miss(round, frames),
        &|| scroll(&scenes, frames),
    ];
    for k in 0..blocks.len() {
        let at = if round.is_multiple_of(2) { k } else { 2 - k };
        blocks[at]()?;
    }
    gpu(&scenes, round, frames)?;
    println!("P2 done");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("path2_bench: {e}");
            ExitCode::FAILURE
        }
    }
}
