//! Bench CPU của đường VẼ chữ (`spans_for_draw` + `layout_spans`, đúng như bộ vẽ GPU gọi) trên tải
//! lưới terminal của ví dụ `term_grid_bench`, ở scale tuỳ ý (API công khai chỉ dàn ở scale 1).
//!
//! Không phải test hồi quy: `#[ignore]`, chỉ chạy tay và in bảng markdown:
//! `cargo test -p macon-engine --release --lib text::bench_draw -- --ignored --nocapture`.
//! Biến môi trường `BENCH_FRAMES` (mặc định 40) đặt số khung đo mỗi tổ hợp, `BENCH_ROWS` (mặc định 60)
//! đặt số hàng.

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
