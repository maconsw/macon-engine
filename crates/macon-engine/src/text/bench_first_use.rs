//! Bench CPU: chi phí LẦN ĐẦU dùng từng độ đậm/kiểu nghiêng, có và không có ký tự phải lấy từ font dự
//! phòng (issue #396).
//!
//! Không phải test hồi quy: `#[ignore]`, chỉ chạy tay và in bảng markdown:
//! `cargo test -p macon-engine --release --lib text::bench_first_use -- --ignored --nocapture`.
//! Biến môi trường `BENCH_SAMPLES` (mặc định 10) đặt số `TextSystem` mới dựng cho mỗi dòng bảng.
//! Dòng "font hệ thống" phụ thuộc máy: ghi hệ điều hành và số face cùng với kết quả.

use std::hint::black_box;
use std::time::Instant;

use super::*;

/// Chỉ có chữ mà font chính vẽ được.
const PLAIN: [&str; 2] = ["Tiếng Việt có dấu", "Một câu khác hẳn"];
/// Có chữ Hán: font chính thiếu, phải lấy từ font dự phòng.
const FALLBACK: [&str; 2] = ["Tiếng Việt 中文", "Một câu 中文 khác"];

/// Dựng một `TextSystem` mới, chưa dàn chữ lần nào.
type Build = fn() -> Option<TextSystem>;

fn styles() -> [(&'static str, TextStyle); 5] {
    let base = TextStyle::new(14.0);
    [
        ("thường", base),
        ("600", base.with_weight(FontWeight::new(600))),
        ("đậm", base.with_weight(FontWeight::BOLD)),
        ("nghiêng", base.with_style(FontStyle::Italic)),
        (
            "đậm nghiêng",
            base.with_weight(FontWeight::BOLD)
                .with_style(FontStyle::Italic),
        ),
    ]
}

fn embedded() -> Option<TextSystem> {
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
    let cjk = include_bytes!("../../tests/fonts/MaconTestCjk.ttf");
    let mut system = TextSystem::with_font_data(font.to_vec()).ok()?;
    let cjk = system.load_font(cjk.to_vec()).ok()?;
    let config = FontConfig::default().with_fallback(vec![cjk]);
    system.set_font_config(config).ok()?;
    Some(system)
}

fn median(samples: &mut [f64]) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}

#[test]
#[ignore = "bench thủ công, in số đo"]
fn first_use_of_each_weight_and_style_bench() {
    let samples: usize = std::env::var("BENCH_SAMPLES")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|n| *n > 0)
        .unwrap_or(10);
    println!(
        "| font | face | chữ | kiểu | lần đầu, ms trung vị | chuỗi khác cùng kiểu, ms trung vị | shape lần đầu |"
    );
    println!("|---|---:|---|---|---:|---:|---:|");
    let sources: [(&str, Build); 2] =
        [("nhúng", embedded), ("hệ thống", || TextSystem::new().ok())];
    for (source, build) in sources {
        for (kind, [first_text, next_text]) in [("một font", PLAIN), ("có dự phòng", FALLBACK)]
        {
            for (name, style) in styles() {
                let (mut first, mut next) = (Vec::new(), Vec::new());
                let (mut shapes, mut faces) = (0, 0);
                for _ in 0..samples {
                    let Some(mut system) = build() else {
                        println!("SKIPPED: không dựng được font {source}");
                        return;
                    };
                    faces = system.fonts.db().len();
                    let before = system.stats().shapes;
                    let t = Instant::now();
                    black_box(system.measure(first_text, &style));
                    first.push(t.elapsed().as_secs_f64() * 1e3);
                    shapes = system.stats().shapes - before;
                    let t = Instant::now();
                    black_box(system.measure(next_text, &style));
                    next.push(t.elapsed().as_secs_f64() * 1e3);
                }
                println!(
                    "| {source} | {faces} | {kind} | {name} | {:.3} | {:.3} | {shapes} |",
                    median(&mut first),
                    median(&mut next)
                );
            }
        }
    }
}
