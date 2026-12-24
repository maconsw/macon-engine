//! Bộ đo S20 tạm (WP-LAYER Phụ lục C), KHÔNG commit: con của `gpu::layer_plan_tests` trong bản sao ngoài repo.
//! Cùng một tệp, giống từng byte, cho cây `main` và cây HEAD. Một tiến trình đo một cảnh (`S20_SCENE`):
//! - `s20`: 20 lớp `o = 0,9` của `s20()`; `s20flat`: cùng nội dung, `o = 1` (D-L L4);
//! - `s40`, `s40flat`: danh sách của `s20`, `s20flat` lặp hai lần (N-2b);
//! - `direct`: cùng nội dung đặt thẳng, không `Layer` (S20-thẳng, 7.2);
//! - `s0`: cảnh `viewports` M = 0 của `examples/frame_report.rs` (S0, 7.2), chép nguyên.
//!
//! Số đo: `render` (đồng hồ tường), `encode`, `upload`, và `cpu` = `encode + upload` cộng theo từng khung (N-2).
//! Mức `Timings` chứ không `Counters`: `encode_ns` là `None` dưới `Timings` (`profile.rs`).

use std::time::Instant;

use crate::display_list::{DisplayList, Primitive, RectPrimitive};
use crate::geometry::{Color, Point, Rect, Size};
use crate::offscreen::{OffscreenConfig, OffscreenRenderer};
use crate::profile::{FrameStats, ProfileLevel};

const WARMUP: usize = 20;
const RUNS: usize = 3;

fn scene(name: &str) -> (DisplayList, Size, f32, Color) {
    let mut list = DisplayList::new();
    match name {
        "s20" | "s20flat" | "s40" | "s40flat" => {
            let copies = if name.starts_with("s40") { 2 } else { 1 };
            for _ in 0..copies {
                for layer in super::s20() {
                    let layer = if name.ends_with("flat") { layer.with_opacity(1.0) } else { layer };
                    list.push(Primitive::Layer(layer));
                }
            }
        }
        "direct" => {
            for layer in super::s20() {
                for primitive in layer.content().iter() {
                    list.push(primitive.clone());
                }
            }
        }
        "s0" => {
            for i in 0..400 {
                let (col, row) = ((i % 20) as f32, (i / 20) as f32);
                list.push_rect(RectPrimitive::new(
                    Rect::new(Point::new(col * 64.0, row * 36.0), Size::new(60.0, 32.0)),
                    Color::rgb(0.2 + 0.03 * col, 0.25, 0.3 + 0.02 * row),
                ));
            }
            return (list, Size::new(1280.0, 720.0), 1.0, Color::rgb(0.95, 0.95, 0.95));
        }
        other => panic!("S20_SCENE lạ: {other}"),
    }
    (list, Size::new(1280.0, 720.0), 1.5, Color::WHITE)
}

/// Giá trị trường `name` qua `Debug` (trường lớp chưa có trên `main`: `NA`), để tệp này biên dịch ở cả hai cây.
fn field(stats: &FrameStats, name: &str) -> String {
    let text = format!("{stats:?}");
    let key = format!(" {name}: ");
    match text.find(&key) {
        Some(at) => text[at + key.len()..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect(),
        None => "NA".into(),
    }
}

/// Cảnh hợp lệ (đăng ký N-2): mọi lớp có target hoặc được làm phẳng đúng như tên cảnh, không lùi, không `over_budget`.
fn check_layers(name: &str, stats: &FrameStats, over_budget: u64) {
    let (layers, flat) = match name {
        "s20" => ("20", "0"),
        "s40" => ("40", "0"),
        "s20flat" => ("0", "20"),
        "s40flat" => ("0", "40"),
        _ => return,
    };
    assert_eq!(field(stats, "layers"), layers, "{name}: lớp có target");
    assert_eq!(field(stats, "layers_flattened"), flat, "{name}: lớp làm phẳng");
    assert_eq!(field(stats, "layers_culled"), "0", "{name}: lớp bị bỏ");
    assert_eq!(field(stats, "effects_skipped"), "0", "{name}: lớp lùi");
    assert_eq!(over_budget, 0, "{name}: over_budget");
}

/// Phân vị nội suy tuyến tính, trả về bốn lần giá trị × mẫu số chung để không làm tròn: `q4 / 4` là phân vị.
/// `num/4` với `num` = 1, 2, 3.
fn quantile_x4(sorted: &[u64], num: usize) -> u64 {
    let pos = (sorted.len() - 1) * num;
    let (lo, frac) = (pos / 4, (pos % 4) as u64);
    let hi = (lo + 1).min(sorted.len() - 1);
    sorted[lo] * (4 - frac) + sorted[hi] * frac
}

#[test]
#[ignore = "phép đo, chỉ chạy khi gọi tên"]
fn measure() {
    let name = std::env::var("S20_SCENE").expect("S20_SCENE");
    let frames: usize = std::env::var("S20_FRAMES").map_or(200, |v| v.parse().expect("S20_FRAMES"));
    let warmup: usize = std::env::var("S20_WARMUP").map_or(WARMUP, |v| v.parse().expect("S20_WARMUP"));
    let (list, size, scale, clear) = scene(&name);
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_profile_level(ProfileLevel::Timings);
    let mut renderer = OffscreenRenderer::new(config).expect("adapter phần mềm");
    let mut text = super::test_text_system();
    let mut warm_targets = 0u64;
    for _ in 0..warmup {
        renderer
            .render(&list, size, scale, clear, Some(&mut text))
            .expect("khung khởi động");
        warm_targets += field(&renderer.last_frame_stats(), "targets_created")
            .parse::<u64>()
            .expect("targets_created");
    }
    for run in 1..=RUNS {
        let (mut wall, mut encode) = (Vec::new(), Vec::new());
        let (mut upload, mut cpu) = (Vec::new(), Vec::new());
        let mut created = 0u64;
        let mut seen: Option<String> = None;
        for _ in 0..frames {
            let started = Instant::now();
            let image = renderer.render(&list, size, scale, clear, Some(&mut text));
            let elapsed = started.elapsed();
            let image = image.expect("khung đo");
            std::hint::black_box(&image);
            wall.push(u64::try_from(elapsed.as_nanos()).expect("ns"));
            let stats = renderer.last_frame_stats();
            let (e, u) = (
                stats.encode_ns.expect("encode_ns ở mức Timings"),
                stats.upload_ns.expect("upload_ns ở mức Timings"),
            );
            encode.push(e);
            upload.push(u);
            cpu.push(e + u);
            check_layers(&name, &stats, renderer.resource_stats().diagnostics.over_budget);
            created += field(&stats, "targets_created").parse::<u64>().expect("số");
            let mut counters = String::new();
            for key in [
                "primitives",
                "batches",
                "passes",
                "instance_bytes",
                "effects_skipped",
                "layers",
                "layers_flattened",
                "layers_culled",
                "transient_peak_bytes",
            ] {
                counters.push_str(&format!(" {key}={}", field(&stats, key)));
            }
            // Bộ đếm phải giống nhau ở mọi khung đo.
            if let Some(first) = &seen {
                assert_eq!(first, &counters, "bộ đếm đổi giữa các khung");
            }
            seen = Some(counters);
        }
        for (kind, values) in [
            ("render", &wall),
            ("encode", &encode),
            ("upload", &upload),
            ("cpu", &cpu),
        ] {
            let raw: Vec<String> = values.iter().map(u64::to_string).collect();
            println!("\nS20RAW scene={name} luot={run} kind={kind} ns={}", raw.join(","));
        }
        wall.sort_unstable();
        encode.sort_unstable();
        let q = |v: &[u64], n| quantile_x4(v, n);
        println!(
            "\nS20LINE scene={name} luot={run} frames={frames} render_q1_x4={} render_med_x4={} render_q3_x4={} \
             render_iqr_x4={} encode_q1_x4={} encode_med_x4={} encode_q3_x4={} encode_iqr_x4={}{} \
             targets_created={created} targets_created_warmup={warm_targets} adapter={}",
            q(&wall, 1),
            q(&wall, 2),
            q(&wall, 3),
            q(&wall, 3) - q(&wall, 1),
            q(&encode, 1),
            q(&encode, 2),
            q(&encode, 3),
            q(&encode, 3) - q(&encode, 1),
            seen.expect("có khung"),
            renderer.adapter_name().replace(' ', "_"),
        );
    }
}
