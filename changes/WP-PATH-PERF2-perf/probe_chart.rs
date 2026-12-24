//! Probe T4 của kit `changes/WP-PATH-PERF2-perf`: `Path::tessellate` của vùng tô biểu đồ 10.000 và 20.000 đoạn.
//!
//! KHÔNG thuộc mã sản phẩm: `prepare.sh probe` chép tệp này vào cây đo NGOÀI repo thành
//! `src/graphics/path/perf2_probe.rs` (`cfg(test)`). Probe gọi đúng mục có sẵn ở `main` (`tessellate`, `work_split`), không
//! ép hướng quét: trên cây chưa có f2 các ca này bị `U_PATH` từ chối và in `result=err` (trạng thái chờ đã đăng ký, bản
//! test vẫn thoát 0); trên cây có f2 `plan` tự chọn quét ngang.
//!
//! Khoảng đo chỉ gồm lời gọi `tessellate`; lặp 3 tới 30 lần tới khi tổng ≥ 0,2 s, như `probe_tess.rs` của b9.

use std::hint::black_box;
use std::time::Instant;

// Tệp fixture lấy các kiểu path, màu và list qua `super`.
use super::{FillRule, LineCap, LineJoin, MeshStyle, Path, PathBuilder, StrokeStyle, WorkMeter};
use crate::display_list::{DisplayList, PathPrimitive};
use crate::geometry::{Color, Point};
use crate::gpu::effective_tolerance;

#[allow(dead_code)]
#[allow(clippy::duplicate_mod)] // Probe của b9 trong cùng cây cũng nạp tệp hình này.
#[path = "../../../examples/frame_report/path_fixtures.rs"]
mod fixtures;

const MIN_REPS: usize = 3;
const MAX_REPS: usize = 30;
const TARGET_NS: u128 = 200_000_000;

/// Trung vị nhân 2 (số nguyên đúng): tổng hai phần tử giữa, hay hai lần phần tử giữa.
fn twice_median(mut xs: Vec<u128>) -> u128 {
    xs.sort_unstable();
    xs[(xs.len() - 1) / 2] + xs[xs.len() / 2]
}

#[test]
fn perf2_probe_chart() {
    println!();
    for (tag, lines) in [("10k", 10_000), ("20k", 20_000)] {
        let path = fixtures::chart_fill(lines, 11, fixtures::FULL).expect("path");
        for scale in [1.0_f32, 2.0] {
            let style = MeshStyle::Fill(FillRule::NonZero);
            let tolerance = effective_tolerance(path.pixel_extent(scale));
            let (mut times, mut outcomes) = (Vec::new(), Vec::new());
            while times.len() < MIN_REPS
                || (times.iter().sum::<u128>() < TARGET_NS && times.len() < MAX_REPS)
            {
                let mut meter = WorkMeter::unlimited();
                meter.begin_path(false);
                let t = Instant::now();
                let mesh = black_box(path.tessellate(
                    black_box(&style),
                    black_box(scale),
                    black_box(tolerance),
                    &mut meter,
                ));
                times.push(t.elapsed().as_nanos());
                let size = mesh.ok().map(|m| (m.positions.len(), m.indices.len()));
                outcomes.push((meter.path_units(), size));
            }
            assert!(
                outcomes.iter().all(|o| *o == outcomes[0]),
                "kết quả khác nhau giữa các lần lặp"
            );
            let (units, size) = outcomes[0];
            let full = path.work_split(&style, scale, tolerance);
            println!(
                "PROBE2 case=chart-fill-{tag}-s{scale} result={} verts={} indices={} units={units} u_full={} reps={} \
                 ns_median_x2={}",
                if size.is_some() { "ok" } else { "err" },
                size.map_or("-".into(), |s| s.0.to_string()),
                size.map_or("-".into(), |s| s.1.to_string()),
                full.map_or("-".into(), |s| (s.check + s.lyon).to_string()),
                times.len(),
                twice_median(times)
            );
        }
    }
    println!("PROBE2 done");
}

#[test]
fn kit2_twice_median_is_exact() {
    assert_eq!(twice_median(vec![5, 1, 3]), 6);
    assert_eq!(twice_median(vec![4, 1, 3, 2]), 5);
}
