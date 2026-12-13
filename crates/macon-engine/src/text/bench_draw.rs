//! Bench CPU của đường VẼ chữ (`spans_for_draw` + `layout_spans`, đúng như bộ vẽ GPU gọi) trên tải
//! lưới terminal của ví dụ `term_grid_bench`, ở scale tuỳ ý (API công khai chỉ dàn ở scale 1).
//!
//! Không phải test hồi quy: `#[ignore]`, chỉ chạy tay và in bảng markdown:
//! `cargo test -p macon-engine --release --lib text::bench_draw -- --ignored --nocapture`.
//! Biến môi trường `BENCH_FRAMES` (mặc định 40) đặt số khung đo mỗi tổ hợp, `BENCH_ROWS` (mặc định 60)
//! đặt số hàng, `BENCH_LEDGER` (có đặt) gắn cache chữ vào một sổ cái bộ nhớ như đường cửa sổ/headless.
//!
//! `memory_profile_bench` đo đỉnh `H_k`/RSS theo hồ sơ bộ nhớ (R0-MEM), xem tài liệu của nó.

use std::hint::black_box;
use std::time::Instant;

use super::*;
use crate::geometry::Color;

// Dùng chung tệp tải với ví dụ; một phần hàm chỉ ví dụ mới gọi.
#[allow(dead_code)]
#[path = "../../examples/term_grid_bench/workload.rs"]
mod workload;

use workload::{Mode, RUNS, Scenario, frame_lines, median_p95, pieces};

const PALETTE: [Color; RUNS] = [
    Color::rgb(0.9, 0.9, 0.9),
    Color::rgb(0.4, 0.8, 0.5),
    Color::rgb(0.9, 0.7, 0.3),
    Color::rgb(0.5, 0.7, 1.0),
];

#[test]
#[ignore = "bench thủ công, in số đo"]
fn draw_path_cpu_bench() {
    let frames: usize = std::env::var("BENCH_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(40);
    let rows: usize = std::env::var("BENCH_ROWS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);
    let cols = 200;
    let style = TextStyle::new(14.0).family(FontFamily::Monospace);
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    println!(
        "| scale | chế độ | kịch bản | primitive/khung | shape khung đầu | ms/khung trung vị | ms/khung p95 | shape/khung trung vị | shape/khung max |"
    );
    println!("|---:|---|---|---:|---:|---:|---:|---:|---:|");
    for scale in [1.0_f32, 1.5] {
        for mode in Mode::ALL {
            for scenario in Scenario::ALL {
                let mut system = TextSystem::with_font_data(font.clone()).unwrap();
                let ledger = crate::memory::MemoryLedger::new();
                if std::env::var_os("BENCH_LEDGER").is_some() {
                    system.attach_memory(&ledger).unwrap();
                }
                let (mut times, mut shapes) = (Vec::new(), Vec::new());
                let (mut prims, mut warmup) = (0, 0);
                for frame in 0..=frames {
                    let lines = frame_lines(scenario, frame, rows, cols);
                    let list: Vec<(String, Vec<Span>)> = pieces(mode, &lines)
                        .into_iter()
                        .map(|p| {
                            let spans = p
                                .spans
                                .into_iter()
                                .map(|(r, c)| Span::new(r).with_color(PALETTE[c % RUNS]))
                                .collect();
                            (p.text, spans)
                        })
                        .collect();
                    prims = list.len();
                    let before = system.stats().shapes;
                    let t = Instant::now();
                    for (text, spans) in &list {
                        let spans = spans_for_draw(text, spans);
                        black_box(system.layout_spans(text, &style, &spans, scale));
                    }
                    if std::env::var_os("BENCH_LEDGER").is_some() {
                        system.reconcile_memory();
                    }
                    let elapsed = t.elapsed().as_secs_f64() * 1e3;
                    let delta = system.stats().shapes - before;
                    if frame == 0 {
                        warmup = delta;
                    } else {
                        times.push(elapsed);
                        shapes.push(delta as f64);
                    }
                }
                let (median, p95) = median_p95(&mut times);
                let (shape_median, _) = median_p95(&mut shapes);
                let shape_max = shapes.iter().copied().fold(0.0, f64::max);
                println!(
                    "| {scale} | {} | {} | {prims} | {warmup} | {median:.3} | {p95:.3} | {shape_median:.0} | {shape_max:.0} |",
                    mode.name(),
                    scenario.name()
                );
            }
        }
    }
}

/// Biến môi trường chọn một trường hợp `run:scenario` cho tiến trình con của `memory_profile_bench`.
const MEM_CASE_ENV: &str = "MACON_MEM_BENCH_CASE";

/// Một trường `kB` của `/proc/self/status` (vd. `VmHWM:` là RSS đỉnh), byte. `None` nếu không phải Linux.
fn status_bytes(field: &str) -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with(field))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

const MIB_F: f64 = 1024.0 * 1024.0;

/// Một trường hợp: cache chữ thật trên tải terminal 60x200 (chế độ `runs`) cộng một cache
/// `DisplayList` MÔ PHỎNG chủ cache UI (mỗi khung đặt trước rồi cấp 1 MiB thật; đầu khung tự đuổi về
/// dưới hạn mức), 120 khung. `switch`: Balanced, đổi sang LowMemory ở khung 60.
fn memory_case(run: &str, scenario: Scenario) {
    use crate::memory::{CacheDesc, CacheKind, MemoryLedger, MemoryProfile};
    const FRAMES: usize = 120;
    const MIB: u64 = 1024 * 1024;
    let (rows, cols) = (60, 200);
    let profile = match run {
        "low" => MemoryProfile::LowMemory,
        "performance" => MemoryProfile::Performance,
        _ => MemoryProfile::Balanced,
    };
    let style = TextStyle::new(14.0).family(FontFamily::Monospace);
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    let mut ledger = MemoryLedger::with_profile(profile);
    let mut system = TextSystem::with_font_data(font).unwrap();
    system.attach_memory(&ledger).unwrap();
    let ui = ledger
        .register_cache(CacheDesc::new("ui.display_list", CacheKind::DisplayList))
        .unwrap();
    let mut blocks: Vec<Vec<u8>> = Vec::new();
    let kinds = [CacheKind::TextLayout, CacheKind::DisplayList];
    let mut peak = [0_u64; 2];
    let (mut times, mut excess_at_switch, mut settled_after) = (Vec::new(), None, None);
    for frame in 0..FRAMES {
        if run == "switch" && frame == FRAMES / 2 {
            let before = ledger.kind_limit(CacheKind::DisplayList).unwrap();
            ledger.set_memory_profile(MemoryProfile::LowMemory);
            // Cache của engine đuổi đồng bộ trong cùng lần áp mức mới.
            system.fit_memory();
            let stats = ledger.memory_stats();
            let dl = stats.kind(CacheKind::DisplayList).unwrap();
            let after = dl.limit.unwrap();
            assert!(dl.held.saturating_sub(after) <= before - after, "(I2)");
            excess_at_switch = Some(dl.held.saturating_sub(after));
        }
        let t = Instant::now();
        // Chủ cache UI: đuổi về dưới hạn mức (chậm nhất ở khung kế tiếp), rồi đặt trước TRƯỚC khi cấp.
        let quota = ledger.cache_quota(&ui);
        while (blocks.len() as u64) * MIB > quota {
            blocks.pop();
            ledger.release(&ui, MIB);
        }
        if ledger.try_reserve(&ui, MIB).is_granted() {
            blocks.push(vec![1; MIB as usize]);
        }
        let lines = frame_lines(scenario, frame, rows, cols);
        for piece in pieces(Mode::Runs, &lines) {
            let spans: Vec<Span> = piece
                .spans
                .into_iter()
                .map(|(r, c)| Span::new(r).with_color(PALETTE[c % RUNS]))
                .collect();
            let spans = spans_for_draw(&piece.text, &spans);
            black_box(system.layout_spans(&piece.text, &style, &spans, 1.0));
        }
        system.reconcile_memory();
        times.push(t.elapsed().as_secs_f64() * 1e3);
        let stats = ledger.memory_stats();
        let mut all_within = true;
        for (k, kind) in kinds.iter().enumerate() {
            let s = stats.kind(*kind).unwrap();
            peak[k] = peak[k].max(s.held);
            all_within &= s.limit.is_none_or(|l| s.held <= l);
        }
        if excess_at_switch.is_some() && settled_after.is_none() && all_within {
            settled_after = Some(frame + 1 - FRAMES / 2);
        }
    }
    let stats = ledger.memory_stats();
    let limit = |kind| stats.kind(kind).unwrap().limit.unwrap() as f64 / MIB_F;
    let (p50, p95) = median_p95(&mut times);
    let hwm = status_bytes("VmHWM:").unwrap_or(0) as f64 / MIB_F;
    println!(
        "| {run} | {} | {:.1} | {:.0} | {:.1} | {:.0} | {} | {} | {:.0} | {p50:.2} | {p95:.2} |",
        scenario.name(),
        peak[0] as f64 / MIB_F,
        limit(CacheKind::TextLayout),
        peak[1] as f64 / MIB_F,
        limit(CacheKind::DisplayList),
        excess_at_switch.map_or("-".into(), |e| format!("{:.0}", e as f64 / MIB_F)),
        settled_after.map_or("-".into(), |f| f.to_string()),
        hwm,
    );
    drop(blocks);
    ledger.unregister_cache(ui).unwrap();
}

/// Bench R0-MEM (ADR 0017 QĐ-12.4, mục 7.1 (8)): đỉnh `H_k` theo loại và RSS đỉnh (VmHWM) dưới ba hồ
/// sơ, cộng một lần chuyển Balanced -> LowMemory giữa kịch bản (phần vượt lúc chuyển và số khung tới
/// khi `H_k ≤ L_k`). Mỗi trường hợp chạy trong một tiến trình con. Không phải test hồi quy:
/// `cargo test -p macon-engine --release --lib text::bench_draw::memory_profile_bench -- --ignored --nocapture`.
#[test]
#[ignore = "bench thủ công, in số đo; cần Linux cho RSS"]
fn memory_profile_bench() {
    if let Ok(case) = std::env::var(MEM_CASE_ENV) {
        let (run, scenario) = case.split_once(':').expect("run:scenario");
        let scenario = Scenario::ALL
            .into_iter()
            .find(|s| s.name() == scenario)
            .expect("scenario");
        memory_case(run, scenario);
        return;
    }
    println!(
        "| chạy | kịch bản | H_TextLayout đỉnh (MiB) | L_TextLayout cuối (MiB) | H_DisplayList đỉnh (MiB) | L_DisplayList cuối (MiB) | vượt lúc chuyển (MiB) | khung tới H≤L | RSS đỉnh (MiB) | ms/khung p50 | ms/khung p95 |"
    );
    println!("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    let exe = std::env::current_exe().expect("current_exe");
    for run in ["low", "balanced", "performance", "switch"] {
        for scenario in Scenario::ALL {
            let out = std::process::Command::new(&exe)
                .args([
                    "text::bench_draw::memory_profile_bench",
                    "--exact",
                    "--ignored",
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env(MEM_CASE_ENV, format!("{run}:{}", scenario.name()))
                .output()
                .expect("chạy tiến trình con");
            assert!(out.status.success(), "tiến trình con thất bại");
            let stdout = String::from_utf8_lossy(&out.stdout);
            let marker = format!("| {run} | {} |", scenario.name());
            let row = stdout
                .lines()
                .find_map(|l| l.find(&marker).map(|i| &l[i..]));
            println!("{}", row.expect("tiến trình con không in dòng đo"));
        }
    }
}
