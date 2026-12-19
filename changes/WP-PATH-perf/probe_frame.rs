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

/// I-P9 trên đợt 1 của mỗi kịch bản (list như đợt đo đầu tiên của `frame_report path`), offscreen với ngân sách khung
/// của cửa sổ: vẽ lại cùng list tới khi một khung không còn path hoãn (tối đa `IP9_MAX_FRAMES` khung). Mỗi khung ghi
/// kết quả của `render`: `ok`, hay `budget` (`Error::Budget`) chỉ được nhận ở B4 (path bị trần từ chối, khung trả lỗi
/// như thiết kế, I-P4). Lỗi khác, lỗi ở B1..B3, hay chạm `IP9_MAX_FRAMES` mà còn path hoãn ⇒ panic: test đỏ, bản test
/// thoát khác 0, `run.sh` ghi `RUN_FAILED` và `parse.py` báo lỗi dữ liệu.
fn ip9(r: &mut super::OffscreenRenderer) {
    r.set_path_frame_budget(Some(FRAME_TESSELLATION_UNITS));
    for (name, scale, paths) in fixtures::BURSTS {
        let list = fixtures::burst_list(name, 1).expect("list");
        let mut caps = path_caps(&list, scale);
        caps.sort_unstable_by(|a, b| b.cmp(a));
        let bound = FRAME_TESSELLATION_UNITS + caps.iter().take(2).sum::<u64>();
        let mut frames = 0;
        let mut max_units = 0;
        let mut worst = 0u64;
        loop {
            frames += 1;
            let result = match r.render(&list, target(), scale, Color::WHITE, None) {
                Ok(_) => "ok",
                Err(Error::Budget(_)) if name == "B4" => "budget",
                Err(e) => panic!("{name} khung {frames}: render lỗi ngoài dự kiến: {e}"),
            };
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
            if c.deferred == 0 {
                break;
            }
            assert!(
                frames < IP9_MAX_FRAMES,
                "{name}: còn {} path hoãn sau {IP9_MAX_FRAMES} khung (không hội tụ)",
                c.deferred
            );
        }
        println!(
            "PROBE ip9sum scenario={name} paths={paths} frames={frames} max_units={max_units} bound={bound} \
             over={worst} sum_caps={}",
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
