//! Bộ đo nội bộ của kit `changes/WP-PATH-perf` (WP-PATH b9), phần CPU: `tessellate_ns` so với `tessellate_units` từng
//! ca, và chi phí đếm `A` (`Prepared::sweep_activity`) mỗi bước so với `weights::ACTIVITY_COUNT`.
//!
//! KHÔNG thuộc mã sản phẩm và không nằm trong `crates/`: `prepare.sh path` chép tệp này vào cây đo NGOÀI repo thành
//! `src/graphics/path/perf_probe.rs` (module con `cfg(test)` của `graphics::path`, để gọi `Path::tessellate`,
//! `WorkMeter`, `Prepared`), rồi `run.sh` chạy `perf_probe_tess` trong bản test release. Lý do: `tessellate_ns` không có
//! trong mã (WP-PATH 3.15 định là bộ đếm `pub(crate)`, chưa cài), `tessellate_units` chỉ có qua móc `#[cfg(test)]`;
//! b9 không đổi mã sản phẩm. Hình lấy từ `examples/frame_report/path_fixtures.rs` (cùng tệp với chế độ `path`).
//!
//! Đo (quy tắc: `changes/WP-PATH.md` mục 7.1, "Đăng ký b9"): mỗi ca, lặp `tessellate` với `WorkMeter::unlimited()` (như
//! offscreen: không ngân sách khung, trần `U_PATH` vẫn áp), tolerance hiệu lực của renderer (`effective_tolerance`),
//! 3 tới 30 lần tới khi tổng ≥ 0,2 s; in trung vị và lần chậm nhất (ns), công đã tiêu (`units`, chính là
//! `tessellate_units` của path đó) và công đầy đủ của mô hình (`u_full`, `work_split` không trần; `-` khi kiểm trước
//! từ chối trước khi tính được).
//!
//! b9 fix2 (mục 4, 8 của Codex pathb9-r2): trung vị là trung bình hai phần tử giữa khi số lần lặp chẵn (như
//! `statistics.median` của `parse.py`; bản fix1 lấy phần tử giữa trên), in dạng số thực (`502000` hay `502000.5`). Kết
//! quả tất định của mọi lần lặp (`units`, kết quả, số đỉnh/chỉ số; `A` của `acount`) phải như nhau
//! (`same_every_rep`); khác ⇒ panic, bản test thoát khác 0, `run.sh` ghi `RUN_FAILED`.
//!
//! Phạm vi đo (sửa b9 fix1): khoảng đo của một lần chỉ gồm đúng lời gọi `Path::tessellate` (hay
//! `Prepared::sweep_activity`). Dựng `WorkMeter`, đọc công đã tiêu, định dạng kết quả và huỷ lưới nằm ngoài khoảng đo;
//! đối số và kết quả đi qua `std::hint::black_box` để trình biên dịch không bỏ hay dời lời gọi ra khỏi khoảng đo.

#![allow(dead_code)]

use std::hint::black_box;
use std::time::{Duration, Instant};

use super::{
    FillRule, LineCap, LineJoin, MeshStyle, Path, PathBuilder, StrokeStyle, WorkMeter, weights,
};
use crate::display_list::{DisplayList, PathPrimitive};
use crate::geometry::{Color, Point};
use crate::gpu::effective_tolerance;

#[allow(clippy::duplicate_mod)] // probe_frame.rs cũng nạp tệp hình này (cùng bản test).
#[path = "../../../examples/frame_report/path_fixtures.rs"]
mod fixtures;

use fixtures::{FULL, LINES_100K, bezier_chain, chart_fill, chart_stroke, convex_polygon};

const MIN_REPS: usize = 3;
const MAX_REPS: usize = 30;
const TARGET_NS: u128 = 200_000_000;

struct Case {
    name: String,
    path: Path,
    style: MeshStyle,
    scale: f32,
}

fn stroke(join: LineJoin, cap: LineCap) -> MeshStyle {
    MeshStyle::Stroke(
        StrokeStyle::new(fixtures::STROKE_WIDTH)
            .expect("width")
            .with_join(join)
            .with_cap(cap),
    )
}

/// Ca của `tess` (đăng ký b9): biểu đồ (`FULL`, hạt giống 11) tô / nét Miter-Butt / nét Round-Round ở 1.000, 10.000,
/// 100.000 đoạn (`LINES_100K`; vùng tô 99.996 để tổng đoạn = 100.000), chuỗi Bézier (`FULL`, hạt giống 13) tô / nét
/// Miter-Butt / nét Round-Round ở 1.000 và 10.000 cubic; scale 1 và 2.
fn cases() -> Vec<Case> {
    let mut out = Vec::new();
    let styles = [
        ("fill", MeshStyle::Fill(FillRule::NonZero)),
        ("miter", stroke(LineJoin::Miter, LineCap::Butt)),
        ("round", stroke(LineJoin::Round, LineCap::Round)),
    ];
    for scale in [1.0_f32, 2.0] {
        for (tag, lines) in [("1k", 1_000), ("10k", 10_000), ("100k", LINES_100K)] {
            for (kind, style) in &styles {
                let path = if *kind == "fill" {
                    chart_fill(lines.min(99_996), 11, FULL)
                } else {
                    chart_stroke(lines, 11, FULL)
                }
                .expect("path");
                out.push(Case {
                    name: format!("poly-{kind}-{tag}-s{scale}"),
                    path,
                    style: *style,
                    scale,
                });
            }
        }
        for (tag, curves) in [("1k", 1_000), ("10k", 10_000)] {
            for (kind, style) in &styles {
                let path = bezier_chain(curves, 13, FULL, *kind == "fill").expect("path");
                out.push(Case {
                    name: format!("bez-{kind}-{tag}-s{scale}"),
                    path,
                    style: *style,
                    scale,
                });
            }
        }
    }
    out
}

/// Trung vị (ns): phần tử giữa khi số lần lẻ, trung bình hai phần tử giữa khi chẵn.
fn median(mut xs: Vec<u128>) -> f64 {
    xs.sort_unstable();
    let m = xs.len() / 2;
    if xs.len().is_multiple_of(2) {
        (xs[m - 1] + xs[m]) as f64 / 2.0
    } else {
        xs[m] as f64
    }
}

/// Giá trị chung của mọi lần lặp; lần nào khác lần đầu ⇒ panic (kết quả tất định không được đổi giữa các lần lặp).
fn same_every_rep<'a, T: PartialEq + std::fmt::Debug>(what: &str, values: &'a [T]) -> &'a T {
    let first = values.first().expect("ít nhất một lần lặp");
    if let Some((k, other)) = values.iter().enumerate().find(|(_, v)| *v != first) {
        panic!(
            "{what}: lần lặp {k} cho {other:?}, khác lần 0 {first:?}: khác nhau giữa các lần lặp"
        );
    }
    first
}

/// Lặp `f` 3..30 lần tới khi tổng ≥ 0,2 s; trả thời gian từng lần (ns). `f` tự đo khoảng của nó và trả độ dài
/// khoảng đó: phần chuẩn bị và xử lý kết quả của `f` không vào số đo.
fn repeat(mut f: impl FnMut() -> Duration) -> Vec<u128> {
    let mut times = Vec::new();
    let mut total = 0u128;
    while times.len() < MIN_REPS || (total < TARGET_NS && times.len() < MAX_REPS) {
        let ns = f().as_nanos();
        total += ns;
        times.push(ns);
    }
    times
}

fn tess(c: &Case) {
    let tolerance = effective_tolerance(c.path.pixel_extent(c.scale));
    let mut outcomes = Vec::new();
    let times = repeat(|| {
        let mut meter = WorkMeter::unlimited();
        meter.begin_path(false);
        let t = Instant::now();
        let result = black_box(c.path.tessellate(
            black_box(&c.style),
            black_box(c.scale),
            black_box(tolerance),
            &mut meter,
        ));
        let elapsed = t.elapsed();
        let outcome = match &result {
            Ok(mesh) => format!(
                "result=ok verts={} indices={}",
                mesh.positions.len(),
                mesh.indices.len()
            ),
            Err(_) => "result=err verts=- indices=-".into(),
        };
        outcomes.push((meter.path_units(), outcome));
        drop(result);
        elapsed
    });
    let (units, outcome) = same_every_rep(&format!("tess {}", c.name), &outcomes);
    let u_full = c
        .path
        .work_split(&c.style, c.scale, tolerance)
        .map_or("-".into(), |s| (s.check + s.lyon).to_string());
    let reps = times.len();
    let max = times.iter().copied().max().unwrap_or(0);
    println!(
        "PROBE tess case={} segments={} scale={} tol={} {outcome} reps={reps} ns_median={} ns_max={max} units={units} \
         u_full={u_full}",
        c.name,
        c.path.segment_count(),
        c.scale,
        tolerance,
        median(times)
    );
}

/// Chi phí đếm `A` của mã sản phẩm (`Prepared::sweep_activity`, b2 fix2) mỗi bước làm phẳng ước lượng: mọi ca tô của
/// `cases()` cộng đa giác đều 1.000 / 10.000 / 99.999 đỉnh ("vòng" của b2), scale 1.
fn acount(name: &str, path: &Path, scale: f32) {
    let tolerance = effective_tolerance(path.pixel_extent(scale));
    let prepared = match path.prepare(scale, tolerance) {
        Ok(p) => p,
        Err(e) => {
            println!(
                "PROBE acount case={name} result=err reason={}",
                e.to_string().replace(' ', "_")
            );
            return;
        }
    };
    let mut activities = Vec::new();
    let times = repeat(|| {
        let t = Instant::now();
        let a = black_box(prepared.sweep_activity(black_box(tolerance)));
        let elapsed = t.elapsed();
        activities.push(a);
        elapsed
    });
    let activity = same_every_rep(&format!("acount {name}"), &activities);
    let ns = median(times.clone());
    println!(
        "PROBE acount case={name} result=ok steps={} activity={activity} reps={} ns_median={ns} ns_per_step={:.2} \
         weight={}",
        prepared.steps,
        times.len(),
        ns / prepared.steps.max(1) as f64,
        weights::ACTIVITY_COUNT
    );
}

#[test]
fn perf_probe_tess() {
    // libtest in `test ... ` không xuống dòng trước đầu ra của test (`--nocapture`): dòng đầu phải đứng riêng.
    println!();
    let all = cases();
    for c in &all {
        tess(c);
    }
    for c in all.iter().filter(|c| matches!(c.style, MeshStyle::Fill(_))) {
        acount(&c.name, &c.path, c.scale);
    }
    for n in [1_000, 10_000, 99_999] {
        let ring = convex_polygon(n, 640.0, 360.0, 300.0).expect("path");
        acount(&format!("ring-{n}-s1"), &ring, 1.0);
    }
    println!("PROBE end tess");
}

#[test]
fn kit_median_is_the_middle_or_the_mean_of_the_two_middles() {
    assert_eq!(median(vec![5, 1, 3]), 3.0);
    assert_eq!(median(vec![4, 1, 3, 2]), 2.5);
    assert_eq!(median(vec![10, 30]), 20.0);
    // Dạng in mà parse.py đọc (`ns_median`, số thực dương).
    assert_eq!(format!("{}", median(vec![502_000, 502_001])), "502000.5");
    assert_eq!(format!("{}", median(vec![502_000, 502_000, 9])), "502000");
}

#[test]
fn kit_same_every_rep_returns_the_common_value() {
    assert_eq!(*same_every_rep("x", &[(7u64, "ok"), (7, "ok")]), (7, "ok"));
    assert_eq!(*same_every_rep("x", &[3]), 3);
}

#[test]
#[should_panic(expected = "tess c: lần lặp 2 cho 9, khác lần 0 7: khác nhau giữa các lần lặp")]
fn kit_same_every_rep_panics_when_a_rep_differs() {
    same_every_rep("tess c", &[7, 7, 9]);
}
