//! Bộ đo nội bộ của kit `changes/WP-PATH-perf` (WP-PATH b9), phần khung: số đỉnh/chỉ số thật của cảnh H1..H3 (để tính
//! CPU mỗi đỉnh của chế độ `path`, phần `hit`) và I-P9 (công tessellation mỗi khung ≤ ngân sách + công của tối đa hai
//! path đơn lẻ) trên kịch bản B1..B4, với `tessellate_units` thật của bộ vẽ.
//!
//! KHÔNG thuộc mã sản phẩm và không nằm trong `crates/`: `prepare.sh path` chép tệp này vào cây đo NGOÀI repo thành
//! `src/offscreen/perf_probe.rs` (module con `cfg(test)` của `offscreen`, để đọc `Gpu::path_counters` và đặt ngân sách
//! khung bằng `set_path_frame_budget`), rồi `run.sh` chạy `perf_probe_frame` trong bản test release. Hình lấy từ
//! `examples/frame_report/path_fixtures.rs` (cùng tệp với chế độ `path`).

#![allow(dead_code)]

use super::path_tests::renderer;
use crate::Error;
use crate::display_list::{DisplayList, PathPrimitive, Primitive};
use crate::geometry::{Color, Point, Size};
use crate::gpu::{FRAME_TESSELLATION_UNITS, effective_tolerance};
use crate::graphics::path::{FillRule, LineCap, LineJoin, Path, PathBuilder, StrokeStyle};

#[allow(clippy::duplicate_mod)] // probe_tess.rs cũng nạp tệp hình này (cùng bản test).
#[path = "../../examples/frame_report/path_fixtures.rs"]
mod fixtures;

/// Trần công một path (`graphics::path::U_PATH`, `pub(crate)` ở module khác): chép số để chặn công của path mà
/// `work_split` không tính được (kiểm trước từ chối sớm).
const U_PATH: u64 = 16_000_000;

fn target() -> Size {
    Size::new(fixtures::TARGET_W, fixtures::TARGET_H)
}

/// Công (đơn vị 3.5) tối đa một path của list có thể tiêu: `min(u, U_PATH)`, `U_PATH` khi không tính được.
fn path_caps(list: &DisplayList, scale: f32) -> Vec<u64> {
    list.iter()
        .map(|p| {
            let Primitive::Path(p) = p else {
                panic!("list toàn path")
            };
            let tolerance = effective_tolerance(p.path.pixel_extent(scale));
            p.path
                .work_split(&p.style, scale, tolerance)
                .map_or(U_PATH, |s| (s.check + s.lyon).min(U_PATH))
        })
        .collect()
}

/// Khung cache trúng của H1..H3 (khung thứ hai của cùng list): bộ đếm của khung đó. `parse.py` chỉ dùng V, I khi
/// `hits` = số path, `misses` = 0, `culled` = 0 và không path nào bị bỏ (`dropped`, cả hai khung).
fn hitv(r: &mut super::OffscreenRenderer) {
    for (name, list, paths, closed) in fixtures::hit_scenes().expect("cảnh") {
        let dropped = r.resource_stats().diagnostics.paths_dropped;
        for _ in 0..2 {
            r.render(&list, target(), 1.0, Color::WHITE, None)
                .expect("render");
        }
        let dropped = r.resource_stats().diagnostics.paths_dropped - dropped;
        let c = r.gpu.path_counters();
        let s = r.last_frame_stats();
        println!(
            "PROBE hitv scene={name} paths={paths} verts={} indices={} hits={} misses={} culled={} dropped={dropped} \
             bytes={} instance_bytes={} closed_verts={}",
            c.vertices,
            c.indices,
            c.hits,
            c.misses,
            c.culled,
            12 * c.vertices + 4 * c.indices + 32 * paths as u64,
            s.instance_bytes,
            closed.map_or("-".into(), |v| v.to_string())
        );
    }
}

/// Số khung tối đa của một kịch bản I-P9; chạm mà còn path hoãn là lỗi (test đỏ, không in `ip9sum`).
const IP9_MAX_FRAMES: u64 = 1_000;

/// Hai công lớn nhất của các path (`cap1` ≥ `cap2`; thiếu path thì 0). Cận I-P9 = `FRAME_TESSELLATION_UNITS` + cap1 +
/// cap2; `parse.py` tính lại cận từ hai số này (mục 1 của Codex pathb9-r2).
fn top_two(caps: &[u64]) -> (u64, u64) {
    let mut sorted = caps.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    (
        sorted.first().copied().unwrap_or(0),
        sorted.get(1).copied().unwrap_or(0),
    )
}

/// Kết quả của một khung I-P9: `ok`, hay `budget` (`Error::Budget`) chỉ ở B4 (path bị trần từ chối, khung trả lỗi như
/// thiết kế, I-P4). Lỗi khác, hay lỗi Budget ở B1..B3 ⇒ `Err` (lỗi ngoài dự kiến).
fn ip9_result<T>(name: &str, frame: u64, result: Result<T, Error>) -> Result<&'static str, String> {
    match result {
        Ok(_) => Ok("ok"),
        Err(Error::Budget(_)) if name == "B4" => Ok("budget"),
        Err(e) => Err(format!(
            "{name} khung {frame}: render lỗi ngoài dự kiến: {e}"
        )),
    }
}

/// Sau khung thứ `frames` còn `deferred` path hoãn: `Ok(true)` vẽ tiếp, `Ok(false)` xong (không còn path hoãn), `Err`
/// khi đã tới `IP9_MAX_FRAMES` khung mà vẫn còn hoãn (không hội tụ).
fn ip9_next(name: &str, frames: u64, deferred: u64) -> Result<bool, String> {
    if deferred == 0 {
        Ok(false)
    } else if frames < IP9_MAX_FRAMES {
        Ok(true)
    } else {
        Err(format!(
            "{name}: còn {deferred} path hoãn sau {IP9_MAX_FRAMES} khung (không hội tụ)"
        ))
    }
}

/// I-P9 trên đợt 1 của mỗi kịch bản (list như đợt đo đầu tiên của `frame_report path`), offscreen với ngân sách khung
/// của cửa sổ: vẽ lại cùng list tới khi một khung không còn path hoãn (tối đa `IP9_MAX_FRAMES` khung). Mỗi khung ghi
/// kết quả của `render` (`ip9_result`). Lỗi ngoài dự kiến hay không hội tụ (`ip9_next`) ⇒ panic: test đỏ, bản test
/// thoát khác 0, `run.sh` ghi `RUN_FAILED` và `parse.py` báo lỗi dữ liệu.
fn ip9(r: &mut super::OffscreenRenderer) {
    r.set_path_frame_budget(Some(FRAME_TESSELLATION_UNITS));
    for (name, scale, paths) in fixtures::BURSTS {
        let list = fixtures::burst_list(name, 1).expect("list");
        let caps = path_caps(&list, scale);
        let (cap1, cap2) = top_two(&caps);
        let bound = FRAME_TESSELLATION_UNITS + cap1 + cap2;
        let mut frames = 0;
        let mut max_units = 0;
        let mut worst = 0u64;
        loop {
            frames += 1;
            let rendered = r.render(&list, target(), scale, Color::WHITE, None);
            let result = ip9_result(name, frames, rendered).unwrap_or_else(|e| panic!("{e}"));
            let c = r.gpu.path_counters();
            max_units = max_units.max(c.units);
            if c.units > bound {
                worst += 1;
            }
            println!(
                "PROBE ip9 scenario={name} frame={frames} units={} bound={bound} deferred={} misses={} hits={} \
                 result={result}",
                c.units, c.deferred, c.misses, c.hits
            );
            if !ip9_next(name, frames, c.deferred).unwrap_or_else(|e| panic!("{e}")) {
                break;
            }
        }
        println!(
            "PROBE ip9sum scenario={name} paths={paths} frames={frames} max_units={max_units} bound={bound} \
             over={worst} sum_caps={} cap1={cap1} cap2={cap2}",
            caps.iter().sum::<u64>()
        );
    }
    r.set_path_frame_budget(None);
}

#[test]
fn perf_probe_frame() {
    // libtest in `test ... ` không xuống dòng trước đầu ra của test (`--nocapture`): dòng đầu phải đứng riêng.
    println!();
    let Some(mut r) = renderer() else {
        return;
    };
    hitv(&mut r);
    ip9(&mut r);
    println!("PROBE end frame");
}

#[test]
fn kit_top_two_takes_the_two_largest_caps() {
    assert_eq!(top_two(&[3, 9, 5, 9]), (9, 9));
    assert_eq!(top_two(&[4, 1, 7]), (7, 4));
    assert_eq!(top_two(&[5]), (5, 0));
    assert_eq!(top_two(&[]), (0, 0));
}

#[test]
fn kit_ip9_result_accepts_budget_errors_only_in_b4() {
    let budget = || Err::<(), _>(Error::Budget("trần".into()));
    assert_eq!(ip9_result("B1", 1, Ok::<(), Error>(())), Ok("ok"));
    assert_eq!(ip9_result("B4", 1, budget()), Ok("budget"));
    for name in ["B1", "B2", "B3"] {
        let e = ip9_result(name, 2, budget()).unwrap_err();
        assert!(
            e.starts_with(&format!("{name} khung 2: render lỗi ngoài dự kiến")),
            "{e}"
        );
    }
    let other = Err::<(), _>(Error::InvalidPath("x".into()));
    assert!(ip9_result("B4", 3, other).is_err());
}

#[test]
fn kit_ip9_next_stops_when_nothing_is_deferred_and_fails_at_the_frame_limit() {
    assert_eq!(ip9_next("B1", 1, 0), Ok(false));
    assert_eq!(ip9_next("B1", 1, 5), Ok(true));
    assert_eq!(ip9_next("B1", IP9_MAX_FRAMES - 1, 5), Ok(true));
    assert_eq!(ip9_next("B1", IP9_MAX_FRAMES, 0), Ok(false));
    let e = ip9_next("B2", IP9_MAX_FRAMES, 3).unwrap_err();
    assert!(e.contains("còn 3 path hoãn sau 1000 khung"), "{e}");
}
