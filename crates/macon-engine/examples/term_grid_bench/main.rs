//! Bench lưới terminal (WP E-PERF-TXT, pha A): đo chi phí chữ khi vẽ một lưới R×C ký tự mỗi khung.
//!
//! Bốn chế độ dựng display list: `rows` (một `TextPrimitive` mỗi hàng), `runs` (4 primitive khác màu
//! mỗi hàng, giống `Seg` của app terminal), `cells` (một primitive mỗi ô) và `spans` (một primitive
//! mỗi hàng mang 4 span khác màu). Bốn kịch bản: `steady`, `scroll`, `churn`, `partial` (đổi 10% số hàng mỗi khung).
//!
//! Hai phần:
//! 1. Đường CPU (luôn chạy, không cần GPU): mỗi khung gọi `TextSystem::layout_text` cho từng
//!    primitive, ở scale 1 (API công khai chỉ dàn được ở scale 1), rồi in ms/khung (trung vị, p95) và
//!    số lần shape mỗi khung. Thêm phép đo 1000 chuỗi khác nhau lặp hai lượt.
//! 2. Đường GPU (bỏ bằng `--cpu-only`): vẽ cùng tải bằng `OffscreenRenderer::render` ở `--scale`,
//!    kèm `Diagnostics`. Cần adapter; thiếu adapter thì in `SKIPPED` rồi thoát bình thường.
//!
//! `cargo run --release --example term_grid_bench -- [--rows 60] [--cols 200] [--frames 120]
//! [--scale 1.5] [--modes rows,runs,cells,spans] [--scenarios steady,scroll,churn,partial] [--software]
//! [--cpu-only] [--system-font] [--profile off|counters|timings|gpu]`
//!
//! `--profile` đặt mức đo của profiler (ADR 0017 R0-PROFILE) cho `OffscreenRenderer` ở đường GPU; không
//! đặt thì dùng mặc định của engine (`Counters`). Dùng để so chi phí profiler với bản trước khi có nó.
//!
//! Số đo là của máy chạy và bị nhiễu bởi tải nền; chạy lại vài lần. Cấp phát bộ nhớ không đo được
//! ở đây (`unsafe_code = forbid` cấm cài bộ cấp phát đếm); số lần shape là chỉ số thay thế.

mod workload;

use std::hint::black_box;
use std::process::ExitCode;
use std::time::Instant;

use macon_engine::Error;
use macon_engine::display_list::{DisplayList, TextPrimitive};
use macon_engine::geometry::{Color, Point, Size};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::profile::ProfileLevel;
use macon_engine::text::{FontFamily, Span, TextStyle, TextSystem};
use workload::{Mode, RUNS, Scenario, frame_lines, line, median_p95, pieces};

/// Cỡ chữ (dp) của lưới.
const FONT_DP: f32 = 14.0;
/// Số chuỗi khác nhau của phép đo hai lượt.
const UNIQUE: usize = 1000;

const PALETTE: [Color; RUNS] = [
    Color::rgb(0.9, 0.9, 0.9),
    Color::rgb(0.4, 0.8, 0.5),
    Color::rgb(0.9, 0.7, 0.3),
    Color::rgb(0.5, 0.7, 1.0),
];

struct Args {
    rows: usize,
    cols: usize,
    frames: usize,
    scale: f32,
    modes: Vec<Mode>,
    scenarios: Vec<Scenario>,
    software: bool,
    cpu_only: bool,
    system_font: bool,
    profile: Option<ProfileLevel>,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        rows: 60,
        cols: 200,
        frames: 120,
        scale: 1.0,
        modes: Mode::ALL.to_vec(),
        scenarios: Scenario::ALL.to_vec(),
        software: false,
        cpu_only: false,
        system_font: false,
        profile: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = |name: &str| it.next().ok_or(format!("{name} cần một giá trị"));
        match flag.as_str() {
            "--rows" => {
                args.rows = value("--rows")?
                    .parse()
                    .map_err(|e| format!("--rows: {e}"))?
            }
            "--cols" => {
                args.cols = value("--cols")?
                    .parse()
                    .map_err(|e| format!("--cols: {e}"))?
            }
            "--frames" => {
                args.frames = value("--frames")?
                    .parse()
                    .map_err(|e| format!("--frames: {e}"))?;
            }
            "--scale" => {
                args.scale = value("--scale")?
                    .parse()
                    .map_err(|e| format!("--scale: {e}"))?
            }
            "--modes" => {
                args.modes = value("--modes")?
                    .split(',')
                    .map(|m| {
                        Mode::ALL
                            .into_iter()
                            .find(|x| x.name() == m)
                            .ok_or(format!("chế độ lạ: {m}"))
                    })
                    .collect::<Result<_, _>>()?;
            }
            "--scenarios" => {
                args.scenarios = value("--scenarios")?
                    .split(',')
                    .map(|s| {
                        Scenario::ALL
                            .into_iter()
                            .find(|x| x.name() == s)
                            .ok_or(format!("kịch bản lạ: {s}"))
                    })
                    .collect::<Result<_, _>>()?;
            }
            "--software" => args.software = true,
            "--cpu-only" => args.cpu_only = true,
            "--system-font" => args.system_font = true,
            "--profile" => {
                args.profile = Some(match value("--profile")?.as_str() {
                    "off" => ProfileLevel::Off,
                    "counters" => ProfileLevel::Counters,
                    "timings" => ProfileLevel::Timings,
                    "gpu" => ProfileLevel::GpuTimings,
                    other => return Err(format!("mức đo lạ: {other}")),
                });
            }
            other => return Err(format!("đối số lạ: {other}")),
        }
    }
    if args.rows == 0
        || args.cols == 0
        || args.frames == 0
        || !args.scale.is_finite()
        || args.scale <= 0.0
    {
        return Err("rows, cols, frames, scale phải > 0".into());
    }
    Ok(args)
}

/// Một primitive chữ của khung (chưa thành `TextPrimitive` để dùng chung cho đường CPU).
struct Prim {
    origin: Point,
    text: String,
    color: Color,
    spans: Vec<Span>,
}

/// Dựng các primitive của một khung theo `mode`. Không tính vào thời gian đo.
fn build_prims(mode: Mode, lines: &[String], cell_w: f32, row_h: f32) -> Vec<Prim> {
    pieces(mode, lines)
        .into_iter()
        .map(|p| Prim {
            origin: Point::new(p.col as f32 * cell_w, p.row as f32 * row_h),
            color: PALETTE[p.color % RUNS],
            spans: p
                .spans
                .into_iter()
                .map(|(r, c)| Span::new(r).with_color(PALETTE[c % RUNS]))
                .collect(),
            text: p.text,
        })
        .collect()
}

fn style() -> TextStyle {
    TextStyle::new(FONT_DP).family(FontFamily::Monospace)
}

fn text_system(system_font: bool) -> Result<TextSystem, String> {
    if system_font {
        TextSystem::new().map_err(|e| e.to_string())
    } else {
        let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
        TextSystem::with_font_data(font).map_err(|e| e.to_string())
    }
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1e3
}

/// Kết quả của một tổ hợp (chế độ, kịch bản).
struct Row {
    mode: Mode,
    scenario: Scenario,
    prims: usize,
    warmup_shapes: u64,
    ms_median: f64,
    ms_p95: f64,
    shapes_median: f64,
    shapes_max: u64,
    notes: String,
}

fn print_header(title: &str) {
    println!("\n### {title}\n");
    println!(
        "| chế độ | kịch bản | primitive/khung | shape khung đầu | ms/khung trung vị | ms/khung p95 | shape/khung trung vị | shape/khung max | ghi chú |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|---|");
}

fn print_row(r: &Row) {
    println!(
        "| {} | {} | {} | {} | {:.3} | {:.3} | {:.1} | {} | {} |",
        r.mode.name(),
        r.scenario.name(),
        r.prims,
        r.warmup_shapes,
        r.ms_median,
        r.ms_p95,
        r.shapes_median,
        r.shapes_max,
        r.notes
    );
}

fn median_u64(v: &mut [u64]) -> f64 {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0) as f64
}

/// Đường CPU: `layout_text` cho từng primitive của từng khung.
fn run_cpu(args: &Args) -> Result<(), String> {
    print_header(&format!(
        "Đường CPU (layout_text, scale 1), lưới {}x{}, {} khung đo",
        args.rows, args.cols, args.frames
    ));
    let style = style();
    for &mode in &args.modes {
        for &scenario in &args.scenarios {
            let mut text = text_system(args.system_font)?;
            let cell_w = text.measure("M", &style).width;
            let row_h = text.measure("M", &style).height;
            let base = text.stats().shapes;
            let (mut times, mut shapes) = (Vec::new(), Vec::new());
            let (mut prims_per_frame, mut warmup_shapes) = (0, 0);
            for frame in 0..=args.frames {
                let lines = frame_lines(scenario, frame, args.rows, args.cols);
                let prims = build_prims(mode, &lines, cell_w, row_h);
                prims_per_frame = prims.len();
                let before = text.stats().shapes;
                let t = Instant::now();
                for p in &prims {
                    let layout = text
                        .layout_text(&p.text, &style, &p.spans)
                        .map_err(|e| e.to_string())?;
                    black_box(layout.size());
                }
                let elapsed = ms(t);
                let delta = text.stats().shapes - before;
                if frame == 0 {
                    warmup_shapes = delta;
                } else {
                    times.push(elapsed);
                    shapes.push(delta);
                }
            }
            let (ms_median, ms_p95) = median_p95(&mut times);
            let shapes_max = shapes.iter().copied().max().unwrap_or(0);
            print_row(&Row {
                mode,
                scenario,
                prims: prims_per_frame,
                warmup_shapes,
                ms_median,
                ms_p95,
                shapes_median: median_u64(&mut shapes),
                shapes_max,
                notes: format!("tổng shape {}", text.stats().shapes - base),
            });
        }
    }
    Ok(())
}

/// Phép đo 1000 chuỗi khác nhau, hai lượt: lượt hai trúng bộ nhớ đệm thì không shape lại.
fn run_unique(args: &Args) -> Result<(), String> {
    println!("\n### {UNIQUE} chuỗi khác nhau (40 ký tự), hai lượt `measure` liên tiếp (scale 1)\n");
    println!("| lượt | tổng ms | µs/chuỗi | shape trong lượt |");
    println!("|---|---:|---:|---:|");
    let style = style();
    let mut text = text_system(args.system_font)?;
    let strings: Vec<String> = (0..UNIQUE as u64)
        .map(|i| line(1_000_000 + i, 40))
        .collect();
    for pass in 1..=2 {
        let before = text.stats().shapes;
        let t = Instant::now();
        for s in &strings {
            black_box(text.measure(s, &style));
        }
        let total = ms(t);
        println!(
            "| {pass} | {total:.2} | {:.2} | {} |",
            total * 1e3 / UNIQUE as f64,
            text.stats().shapes - before
        );
    }
    Ok(())
}

/// Dựng một `OffscreenRenderer` sạch (bộ nhớ đệm glyph rỗng). `Ok(None)` khi không có adapter.
fn new_renderer(args: &Args) -> Result<Option<OffscreenRenderer>, String> {
    let mut config = OffscreenConfig::new().with_prefer_software(args.software);
    if let Some(level) = args.profile {
        config = config.with_profile_level(level);
    }
    match OffscreenRenderer::new(config) {
        Ok(r) => Ok(Some(r)),
        // Chỉ thiếu adapter mới được bỏ qua; lỗi khởi tạo khác phải làm benchmark thất bại.
        Err(e @ Error::NoAdapter(_)) => {
            println!("\nSKIPPED đường GPU: {e}");
            Ok(None)
        }
        Err(e) => Err(format!("OffscreenRenderer::new: {e}")),
    }
}

/// Đường GPU: vẽ offscreen cùng tải ở `args.scale`.
///
/// Mỗi tổ hợp (chế độ, kịch bản) dùng một `TextSystem` VÀ một `OffscreenRenderer` mới, nên bộ nhớ
/// đệm glyph của renderer không bị kế thừa từ tổ hợp trước và kết quả không phụ thuộc thứ tự chạy.
/// Mỗi tổ hợp đo từ trạng thái nguội (khung 0 là khởi động); đây là cố ý, không đo trạng thái ấm
/// qua nhiều tổ hợp.
fn run_gpu(args: &Args) -> Result<(), String> {
    // Renderer thăm dò chỉ để in tên adapter và phát hiện thiếu adapter; bỏ trước vòng lặp.
    let Some(probe) = new_renderer(args)? else {
        return Ok(());
    };
    println!(
        "\nadapter: {}, profiler: {}",
        probe.adapter_name(),
        args.profile
            .map_or("mặc định".to_string(), |level| format!("{level:?}"))
    );
    drop(probe);
    print_header(&format!(
        "Đường GPU (OffscreenRenderer::render, gồm đọc ngược), scale {}, lưới {}x{}, {} khung đo",
        args.scale, args.rows, args.cols, args.frames
    ));
    let style = style();
    for &mode in &args.modes {
        for &scenario in &args.scenarios {
            let Some(mut renderer) = new_renderer(args)? else {
                return Ok(());
            };
            let mut text = text_system(args.system_font)?;
            let cell_w = text.measure("M", &style).width;
            let row_h = text.measure("M", &style).height;
            let size = Size::new(
                (args.cols as f32 * cell_w).ceil(),
                (args.rows as f32 * row_h).ceil(),
            );
            let diag0 = renderer.resource_stats().diagnostics;
            let (mut times, mut shapes) = (Vec::new(), Vec::new());
            let (mut prims_per_frame, mut warmup_shapes) = (0, 0);
            for frame in 0..=args.frames {
                let lines = frame_lines(scenario, frame, args.rows, args.cols);
                let prims = build_prims(mode, &lines, cell_w, row_h);
                prims_per_frame = prims.len();
                let mut list = DisplayList::new();
                for p in prims {
                    let prim = TextPrimitive::new(p.origin, p.text, p.color, style)
                        .with_spans(p.spans)
                        .map_err(|e| e.to_string())?;
                    list.push_text(prim);
                }
                let before = text.stats().shapes;
                let t = Instant::now();
                renderer
                    .render(&list, size, args.scale, Color::BLACK, Some(&mut text))
                    .map_err(|e| e.to_string())?;
                let elapsed = ms(t);
                let delta = text.stats().shapes - before;
                if frame == 0 {
                    warmup_shapes = delta;
                } else {
                    times.push(elapsed);
                    shapes.push(delta);
                }
            }
            let stats = renderer.resource_stats();
            let d = stats.diagnostics;
            let (ms_median, ms_p95) = median_p95(&mut times);
            print_row(&Row {
                mode,
                scenario,
                prims: prims_per_frame,
                warmup_shapes,
                ms_median,
                ms_p95,
                shapes_median: median_u64(&mut shapes),
                shapes_max: shapes.iter().copied().max().unwrap_or(0),
                notes: format!(
                    "glyph bỏ {}, text bỏ {}, ngoài ngân sách {}, glyph cache {}",
                    d.glyphs_dropped - diag0.glyphs_dropped,
                    d.texts_skipped - diag0.texts_skipped,
                    d.over_budget - diag0.over_budget,
                    stats.glyph_cache_entries
                ),
            });
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("lỗi: {e}");
            return ExitCode::from(2);
        }
    };
    println!(
        "term_grid_bench: lưới {}x{}, {} khung, font {}",
        args.rows,
        args.cols,
        args.frames,
        if args.system_font {
            "hệ thống (Monospace)"
        } else {
            "Be Vietnam Pro nhúng"
        }
    );
    let result = run_cpu(&args)
        .and_then(|()| run_unique(&args))
        .and_then(|()| {
            if args.cpu_only {
                Ok(())
            } else {
                run_gpu(&args)
            }
        });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lỗi: {e}");
            ExitCode::FAILURE
        }
    }
}
