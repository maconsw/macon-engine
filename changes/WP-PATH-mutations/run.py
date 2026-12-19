"""Kit đột biến WP-PATH (6.5 của `changes/WP-PATH.md`, bước b8), giữ trong repo để đối chiếu bản vá với báo cáo.

Dựng theo kit WP-MSAA (`changes/WP-MSAA-mutations/run.py`) và WP-GRAD: cùng cách vá (thay chuỗi, đúng một lần khớp mỗi
điểm, kiểm mọi điểm trong bộ nhớ trước khi ghi), cùng cách chạy (mỗi oracle một lần `cargo test --exact`, nhóm tiến trình
riêng, timeout giết cả nhóm), cùng loại kết quả. Khác ở bốn điểm (bài học b7, mục 10 của WP-PATH):

1. Kit TỰ chép cây vào một thư mục tạm ngoài repo (`tempfile.mkdtemp`, bỏ `target` và `.git`), vá và chạy cargo ở đó với
   `CARGO_TARGET_DIR` riêng trong bản chép, rồi xoá bản chép ở `finally` (`--keep` để giữ lại xem). Cây gọi kit không bao
   giờ bị ghi.
2. `KILLED` chỉ khi luồng test panic ở một dòng `assert!`/`assert_eq!`/`assert_ne!` (KHÔNG `debug_assert*!`, không
   `expect`/`unwrap`/`panic!` thuần) nằm trong MÃ TEST của crate: mọi tệp dưới `tests/` (kể cả `tests/offscreen/...` và
   `tests/common/...`; ở b7 kit chỉ nhận `src/` nên PA16 bị xếp sai), và ở `src/`: phần `#[cfg(test)]` của tệp (mục hay
   module nội tuyến) hoặc cả tệp khi module của nó được khai dưới `#[cfg(test)]` ở tệp cha, xét lên tới `lib.rs`
   (`in_test_code`, dùng bộ quét `tools/rust_scan.py` của cổng).
3. Panic ở dòng `debug_assert*!` (của engine hay của test) là `DEBUG_ASSERT_GAP`: khoảng trống kiểm chứng, báo riêng,
   KHÔNG tính vào cổng (6.5: "đột biến chỉ wgpu hay `debug_assert` bắt ghi là khoảng trống, không tính").
4. Cổng 6.5: `KIT_STATUS=0` chỉ khi mọi lượt nền `PASS`, mọi lần chạy oracle dự kiến `KILLED`, và số đột biến `KILLED`
   (mọi oracle dự kiến của nó `KILLED`) ≥ `GATE_KILLED` (15).

Chỉ POSIX (home1 là Linux): timeout giết cả nhóm tiến trình (`start_new_session` + `os.killpg`).

    python3 changes/WP-PATH-mutations/run.py > mut.log; rc=$?; cat mut.log; exit $rc
    python3 changes/WP-PATH-mutations/run.py --only PA-1,PA-5 > mut.log   # các đột biến đó và oracle của chúng
    python3 changes/WP-PATH-mutations/run.py --report mut.log             # bảng Markdown từ kit + log
    python3 changes/WP-PATH-mutations/run.py --compare a.log b.log        # hai lượt cho cùng kết quả không

Các bước:

1. Nền: mọi oracle (với `--only`: mọi oracle dự kiến của các đột biến được chọn) phải `PASS` trên cây không đột biến.
2. Mỗi đột biến: kiểm MỌI điểm vá trong bộ nhớ (thay chuỗi, đúng một lần khớp mỗi điểm, theo thứ tự), rồi mới ghi tệp
   của bản chép; chạy riêng từng oracle DỰ KIẾN (`--exact`, có timeout); khôi phục byte gốc ở `finally` và kiểm lại.
3. Mỗi lần chạy oracle một loại (`classify`):
   - `KILLED`: exit 101, đúng một test chạy và `FAILED`, luồng test panic ở dòng `assert*!` (không `debug_`) trong mã
     test (điểm 2 ở trên);
   - `SURVIVED`: đúng một test chạy và qua; `PASS`: như vậy trên cây không đột biến;
   - `DEBUG_ASSERT_GAP`: như `KILLED` nhưng dòng panic là `debug_assert*!`;
   - `BUILD_ERROR`: lỗi rustc trước khi test chạy;
   - `TIMEOUT`: vượt `--timeout` giây (giết cả nhóm, rồi đọc nốt đầu ra tối đa `DRAIN_TIMEOUT` giây);
   - `INFRA_ERROR`: mọi trường hợp khác (không tìm thấy test, `SKIPPED`, panic ngoài macon-engine như lỗi validation của
     wgpu, `assert*!` ngoài mã test, `expect`/`unwrap`/`panic!`, mã thoát lạ).
4. In bảng, số đột biến `KILLED`, các khoảng trống và `KIT_STATUS`.

Self-test của bộ phân loại, của mọi điểm vá và tên oracle trên cây thật (không cargo), chạy từ gốc repo:
`python -m unittest discover -s changes/WP-PATH-mutations -p "test_*.py"`.

Dự đoán (danh sách oracle của từng đột biến) ghi TRƯỚC lượt chạy. Mã PA-1..PA-44 là của bảng 6.5; PA-45 trở đi là đột
biến thêm của kit, mỗi mã một hành vi mà bảng không có.
"""
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time

KIT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(KIT_DIR, "..", ".."))
sys.path.insert(0, os.path.join(REPO, "tools"))
import rust_scan  # noqa: E402  (bộ quét Rust dùng chung với `check_boundaries.py`)

ENG = "crates/macon-engine"
SRC = f"{ENG}/src"
TESTS = f"{ENG}/tests"
GPU_PATH = f"{SRC}/gpu/path.rs"
DRAW = f"{SRC}/gpu/draw.rs"
SAMPLES = f"{SRC}/gpu/samples.rs"
POLICY = f"{SRC}/gpu/retained/policy.rs"
GRAPHICS_PATH = f"{SRC}/graphics/path.rs"
PATH_REF = f"{SRC}/graphics/path_ref.rs"
BATCH = f"{SRC}/gpu/batch.rs"
PIPELINE = f"{SRC}/gpu/pipeline.rs"

# Thời gian tối đa của một lần chạy oracle (s): gồm dựng lại binary test sau bản vá và test chậm nhất (bộ ngẫu nhiên 1x
# khoảng 80–90 s trên llvmpipe home1, mục 10 b7).
DEFAULT_TIMEOUT = 1500
# Sau timeout và khi đã giết nhóm: đọc nốt đầu ra tối đa chừng ấy giây rồi bỏ pipe.
DRAIN_TIMEOUT = 5
# Cổng b8 (6.5): số đột biến bị bắt tối thiểu.
GATE_KILLED = 15

GP = "gpu::path::tests::"
GR = "graphics::path::tests::"
PR = "graphics::path_ref::tests::"
OP = "offscreen::path_tests::"
OM = "offscreen::path_msaa_tests::"
OG = "offscreen::path_paint_tests::"
RT = "gpu::retained::tests::"
TR = "path_random::"

# Oracle: (binary, đường dẫn đầy đủ của test). `lib` là binary test của thư viện; `offscreen` là `tests/offscreen.rs`.
GP_SCALE_STYLE = ("lib", GP + "cache_key_separates_scale_and_style")
GP_CAP = ("lib", GP + "cache_stays_within_cap_or_working_set")
GP_OVERSIZED = ("lib", GP + "an_oversized_mesh_does_not_starve_the_next_path")
GP_FAILED = ("lib", GP + "failed_tessellation_is_cached_and_not_rerun")
GP_DEAD = ("lib", GP + "a_new_path_never_hits_a_dead_paths_entry")
GP_CHARGED = ("lib", GP + "pinned_error_and_size_entries_are_charged")
GP_BUDGET = ("lib", GP + "frame_budget_defers_misses_and_counts_them")
GP_STARVE = ("lib", GP + "a_changing_list_does_not_starve_an_old_miss")
GP_VALVE = ("lib", GP + "new_paths_every_frame_still_stop_the_valve")
GP_CULL = ("lib", GP + "culled_path_is_never_tessellated")
GP_HUGE = ("lib", GP + "huge_path_gets_a_coarser_tolerance_not_an_error")
GP_OFFSET = ("lib", GP + "vertices_carry_the_offset_and_rebased_indices")
GP_WORK_LEFT = ("lib", GP + "a_miss_is_deferred_only_for_the_work_left")
GR_RULE = ("lib", GR + "even_odd_and_non_zero_differ_on_a_nested_same_direction_hole")
GR_WIDTH = ("lib", GR + "stroke_width_scales_with_dpi_and_supports_thin_lines")
GR_CAP = ("lib", GR + "stroke_line_area_depends_on_cap")
GR_MITER = ("lib", GR + "miter_over_the_limit_becomes_a_bevel")
GR_SNAP = ("lib", GR + "fill_meshes_keep_one_orientation_after_snapping")
GR_EQ = ("lib", GR + "equality_uses_the_id_first_then_the_content")
GR_PAIRS = ("lib", GR + "overlap_count_stops_at_the_remaining_budget")
PR_DIAGONAL = ("lib", PR + "shared_diagonal_counts_each_centre_once")
PR_EDGE = ("lib", PR + "edge_function_is_exact_at_the_coordinate_limit")
PR_ALPHA = ("lib", PR + "alpha_channel_is_stored_linear")
PR_ODD = ("lib", PR + "fill_overlaps_at_odd_offsets_are_the_recorded_ones")
PR_SAME_SIDE = ("lib", PR + "same_side_shared_edge_is_a_boundary_edge")
PR_INTERVAL = ("lib", PR + "blend_interval_contains_every_rounding")
OP_ALIASED = ("lib", OP + "path_cells_match_the_aliased_reference")
OP_FAINT = ("lib", OP + "many_faint_layers_stay_in_the_blend_interval")
OP_TWO = ("lib", OP + "two_paths_share_one_draw_and_keep_colours")
# Oracle thêm ở b8 (PA-11 sống sót với `path_cells_match_the_aliased_reference` ở lượt `pathb8-mut2`).
OP_FOLDED = ("lib", OP + "folded_stroke_draws_triangles_of_both_orientations")
OP_OFFSET = ("lib", OP + "offset_moves_the_mesh_not_the_cache")
OP_SEGMENT = ("lib", OP + "changed_path_in_segment_damages_only_its_bounds")
OP_GEOMETRY = ("lib", OP + "path_geometry_alone_damages_old_and_new_mesh_bounds")
OP_ARC = ("lib", OP + "unchanged_path_arc_skips_content_compare")
OM_AUTO = ("lib", OM + "auto_gives_attachments_only_to_path_layers")
OM_MSAA4 = ("lib", OM + "path_cells_match_the_msaa4_reference")
# Oracle thêm ở b8 (test clip một mẫu): bộ ngẫu nhiên và `path_clips_at_four_samples` in `SKIPPED-CAPABILITY` trên
# llvmpipe (phần 4 mẫu), nên không dùng được làm oracle (`INFRA_ERROR` ở lượt nền `pathb8-mut1`).
OM_CLIP1 = ("lib", OM + "path_clips_at_one_sample")
OG_OFFSET = ("lib", OG + "gradient_follows_the_offset")
OG_FALLBACK = ("lib", OG + "path_gradient_falls_back_to_colour")
OG_31 = ("lib", OG + "paint_buffer_with_31_bytes_left_drops_the_path")
RT_ROOT = ("lib", RT + "root_samples_decide_the_retained_path")
RT_SELECTOR = ("lib", RT + "selector_branches")
TR_DOMAIN = ("offscreen", TR + "out_of_domain_paths_are_dropped_and_counted")

ALL_ORACLES = [GP_SCALE_STYLE, GP_CAP, GP_OVERSIZED, GP_FAILED, GP_DEAD, GP_CHARGED, GP_BUDGET, GP_STARVE, GP_VALVE,
               GP_CULL, GP_HUGE, GP_OFFSET, GP_WORK_LEFT, GR_RULE, GR_WIDTH, GR_CAP, GR_MITER, GR_SNAP, GR_EQ, GR_PAIRS,
               PR_DIAGONAL, PR_EDGE, PR_ALPHA, PR_ODD, PR_SAME_SIDE, PR_INTERVAL, OP_ALIASED, OP_FAINT, OP_TWO,
               OP_FOLDED, OP_OFFSET, OP_SEGMENT, OP_GEOMETRY, OP_ARC, OM_AUTO, OM_MSAA4, OM_CLIP1, OG_OFFSET,
               OG_FALLBACK, OG_31, RT_ROOT, RT_SELECTOR, TR_DOMAIN]

# Tệp chứa các oracle của từng tiền tố (binary, tiền tố): `test_classify.py` kiểm mỗi oracle là một hàm `#[test]` có thật.
ORACLE_SOURCES = {
    ("lib", GP): GPU_PATH,
    ("lib", GR): GRAPHICS_PATH,
    ("lib", PR): PATH_REF,
    ("lib", OP): f"{SRC}/offscreen/path_tests.rs",
    ("lib", OM): f"{SRC}/offscreen/path_msaa_tests.rs",
    ("lib", OG): f"{SRC}/offscreen/path_paint_tests.rs",
    ("lib", RT): f"{SRC}/gpu/retained/tests.rs",
    ("offscreen", TR): f"{TESTS}/offscreen/path_random.rs",
}

# Vùng của 6.5 mà mỗi đột biến thuộc về (cột "vùng" của bảng).
AREAS = {
    "snap": "snap, luật hoà",
    "winding": "vòng quấn, luật tô",
    "stroke": "nét: join, cap, miter, độ rộng",
    "cache": "cache: trúng, thu hồi",
    "budget": "ngân sách, cull, bộ đếm bỏ",
    "offset": "offset, làm tròn 1/256, ghi đỉnh",
    "paint": "gradient trên path, màu bản ghi",
    "msaa": "MSAA X4/Auto, đường P/F của R",
    "damage": "damage, bộ đếm so nội dung",
    "clip": "scissor, clip",
}

# (mã, vùng, mô tả, [(tệp, cũ, mới)], oracle dự kiến).
MUTANTS = [
    # --- snap, luật hoà (tham chiếu CPU và lọc I-P8 của sản phẩm)
    ("PA-31", "snap", "Tham chiếu coi điểm trên cạnh là \"trong\" ở mọi cạnh (bỏ luật hoà top-left)", [(PATH_REF,
        "        e > 0 || (e == 0 && owns_edge(u, v))\n",
        "        e > 0 || e == 0\n")],
     [PR_DIAGONAL]),
    ("PA-38", "snap", "Hàm cạnh của tham chiếu dùng `i64` quấn vòng thay `i128`", [(PATH_REF,
        "    d(b[0], a[0]) * d(p[1], a[1]) - d(b[1], a[1]) * d(p[0], a[0])\n",
        "    let _ = d;\n"
        "    i128::from(\n"
        "        (b[0].wrapping_sub(a[0]))\n"
        "            .wrapping_mul(p[1].wrapping_sub(a[1]))\n"
        "            .wrapping_sub((b[1].wrapping_sub(a[1])).wrapping_mul(p[0].wrapping_sub(a[0]))),\n"
        "    )\n")],
     [PR_EDGE]),
    ("PA-45", "snap", "Lọc I-P8 giữ cả tam giác đổi hướng sau snap 1/256 px", [(GRAPHICS_PATH,
        "        if o == 0 || (o > 0) == positive {\n",
        "        if o == 0 || (o > 0) == positive || cfg!(all()) {\n")],
     [GR_SNAP]),
    ("PA-37", "snap", "Cạnh dùng hai lần luôn là cạnh trong, không xét phía", [(PATH_REF,
        "                        if side(*w0) != side(*w1) {\n",
        "                        if side(*w0) != side(*w1) || cfg!(all()) {\n")],
     [PR_SAME_SIDE]),
    ("PA-11", "winding", "Pipeline path bỏ mặt sau (`cull_mode: Back`)", [(PIPELINE,
        "            topology: wgpu::PrimitiveTopology::TriangleList,\n            cull_mode: None,\n",
        "            topology: wgpu::PrimitiveTopology::TriangleList,\n            cull_mode: Some(wgpu::Face::Back),\n")],
     [OP_FOLDED]),
    # --- vòng quấn, luật tô
    ("PA-1", "winding", "Đổi chỗ ánh xạ `NonZero`/`EvenOdd` sang lyon", [(GRAPHICS_PATH,
        "                    FillRule::NonZero => lyon::path::FillRule::NonZero,\n"
        "                    FillRule::EvenOdd => lyon::path::FillRule::EvenOdd,\n",
        "                    FillRule::NonZero => lyon::path::FillRule::EvenOdd,\n"
        "                    FillRule::EvenOdd => lyon::path::FillRule::NonZero,\n")],
     [GR_RULE]),
    # --- nét
    ("PA-2", "stroke", "Không nhân `scale` vào độ rộng nét", [(GRAPHICS_PATH,
        "    let width = checked.width * scale;\n",
        "    let width = checked.width;\n")],
     [GR_WIDTH]),
    ("PA-46", "stroke", "Đầu nét `Square` thành `Butt`", [(GRAPHICS_PATH,
        "                    LineCap::Square => lyon::LineCap::Square,\n",
        "                    LineCap::Square => lyon::LineCap::Butt,\n")],
     [GR_CAP]),
    ("PA-47", "stroke", "Bỏ qua `miter_limit` nhỏ (lyon luôn nhận giới hạn ≥ 50)", [(GRAPHICS_PATH,
        "                    .with_miter_limit(style.miter_limit);\n",
        "                    .with_miter_limit(style.miter_limit.max(50.0));\n")],
     [GR_MITER]),
    # --- cache
    ("PA-5", "cache", "Khoá cache bỏ `scale`", [(GPU_PATH,
        "            scale: scale.to_bits(),\n            tolerance: TOLERANCE_PX.to_bits(),\n",
        "            scale: scale.to_bits() & 0,\n            tolerance: TOLERANCE_PX.to_bits(),\n")],
     [GP_SCALE_STYLE]),
    ("PA-6", "cache", "Khoá cache bỏ kiểu (tô, nét và mọi thông số nét chung một mục)", [(GPU_PATH,
        "            style,\n            scale: scale.to_bits(),\n",
        "            style: style.map(|_| 0),\n            scale: scale.to_bits(),\n")],
     [GP_SCALE_STYLE]),
    ("PA-7", "cache", "Bỏ thu hồi LRU (cache vượt trần)", [(GPU_PATH,
        "    fn evict_to(&mut self, cap: u64) {\n        if self.bytes <= cap {\n",
        "    fn evict_to(&mut self, cap: u64) {\n        if true || self.bytes <= cap {\n")],
     [GP_CAP]),
    ("PA-32", "cache", "LRU thu hồi cả mục dùng ở khung này (bỏ ghim)", [(GPU_PATH,
        "            .filter(|(_, entry)| entry.last_used != self.frame)\n",
        "            .filter(|_| true)\n")],
     [GP_OVERSIZED]),
    ("PA-29", "cache", "Kết quả `Err` của tessellation không vào cache", [(GPU_PATH,
        "                self.insert(key, Value::Failed(error.clone()), units, false);\n",
        "")],
     [GP_FAILED]),
    ("PA-33", "cache", "Khoá bằng địa chỉ dữ liệu (móc `cache_address`) thay `PathId`", [(GPU_PATH,
        "            id: path.id(),\n",
        "            id: cache_address(path) as u64,\n")],
     [GP_DEAD]),
    ("PA-44", "cache", "Mục lỗi và mục cỡ tính 0 byte vào cache", [(GPU_PATH,
        "            Value::Failed(_) | Value::Size { .. } => PATH_ENTRY_BYTES,\n",
        "            Value::Failed(_) | Value::Size { .. } => 0,\n")],
     [GP_CHARGED]),
    # --- ngân sách, cull, bộ đếm bỏ
    ("PA-28", "budget", "Bỏ ngân sách công cộng dồn của khung (mọi path trượt đều chạy)", [(GPU_PATH,
        "        self.meter = budget.map_or_else(WorkMeter::unlimited, WorkMeter::frame);\n",
        "        self.meter = budget.map_or_else(WorkMeter::unlimited, |_| WorkMeter::unlimited());\n")],
     [GP_BUDGET]),
    ("PA-35", "budget", "Bỏ ngoại lệ `DEFER_MAX` (path bị hoãn lâu không được miễn)", [(GPU_PATH,
        "        !self.missed || self.starved == Some(*key)\n",
        "        !self.missed || (self.starved == Some(*key) && cfg!(any()))\n")],
     [GP_STARVE]),
    ("PA-36", "budget", "Bỏ van redraw (xin khung tiếp mãi khi còn path hoãn)", [(GPU_PATH,
        "        self.asked = deferred > 0 && self.asked_in_chain < self.chain_deferred;\n",
        "        self.asked = deferred > 0;\n")],
     [GP_VALVE]),
    ("PA-17", "budget", "Cull nét không nở theo độ rộng nét", [(GPU_PATH,
        "                    Ok(width) => {\n"
        "                        f64::from(width) / 2.0\n"
        "                            * f64::from(stroke.miter_limit).max(std::f64::consts::SQRT_2)\n"
        "                    }\n",
        "                    Ok(_) => 0.0,\n")],
     [GP_CULL]),
    ("PA-18", "budget", "Không nâng tolerance cho path rất lớn", [(GPU_PATH,
        "        .max(relative)\n",
        "        .max(relative * 0.0)\n")],
     [GP_HUGE]),
    ("PA-34", "budget", "Đếm cặp không dừng theo ngân sách còn lại (chạy hết rồi mới tính công)", [(GRAPHICS_PATH,
        "        let affordable = meter.allowance() / weights::TEST;\n",
        "        let affordable = u64::MAX;\n")],
     [GR_PAIRS]),
    ("PA-43", "budget", "Bước 3 của ngân sách so cả `u` (công kiểm đã tiêu cộng `u_lyon`) thay vì chỉ `u_lyon`", [(GRAPHICS_PATH,
        "        meter.charge(lyon_units)?;\n",
        "        meter.charge(lyon_units.saturating_add(meter.path))?;\n")],
     [GP_WORK_LEFT]),
    ("PA-15", "budget", "Path bỏ vì ngân sách không cộng `over_budget` (offscreen phải `Err`)", [(DRAW,
        "                d.paths_dropped += 1;\n                d.over_budget += 1;\n",
        "                d.paths_dropped += 1;\n")],
     [TR_DOMAIN]),
    ("PA-16", "budget", "`InvalidPath` cộng `over_budget`", [(DRAW,
        "            Drawn::Failed(_) => d.paths_dropped += 1,\n",
        "            Drawn::Failed(_) => {\n"
        "                d.paths_dropped += 1;\n"
        "                d.over_budget += 1;\n"
        "            }\n")],
     [TR_DOMAIN]),
    # --- offset, làm tròn 1/256, ghi đỉnh
    ("PA-3", "offset", "Bỏ `offset` khi ghi đỉnh", [(GPU_PATH,
        "        let x = f64::from(p[0]) + offset_px[0];\n        let y = f64::from(p[1]) + offset_px[1];\n",
        "        let x = f64::from(p[0]) + offset_px[0] * 0.0;\n        let y = f64::from(p[1]) + offset_px[1] * 0.0;\n")],
     [GP_OFFSET, OP_OFFSET]),
    ("PA-4", "offset", "Cộng `offset` hai lần khi ghi đỉnh", [(GPU_PATH,
        "        let x = f64::from(p[0]) + offset_px[0];\n        let y = f64::from(p[1]) + offset_px[1];\n",
        "        let x = f64::from(p[0]) + offset_px[0] * 2.0;\n        let y = f64::from(p[1]) + offset_px[1] * 2.0;\n")],
     [GP_OFFSET, OP_OFFSET]),
    ("PA-48", "offset", "Dịch pixel của `offset` không làm tròn về lưới 1/256 px", [(GRAPHICS_PATH,
        ".map(|v| (f64::from(v) * scale * OFFSET_STEPS_PER_PX).round() / OFFSET_STEPS_PER_PX)",
        ".map(|v| (f64::from(v) * scale * OFFSET_STEPS_PER_PX) / OFFSET_STEPS_PER_PX)")],
     [PR_ODD]),
    ("PA-25", "offset", "NDC không lật trục y", [(GPU_PATH,
        "        let ndc_y = (1.0 - y / height * 2.0) as f32;\n",
        "        let ndc_y = (y / height * 2.0 - 1.0) as f32;\n")],
     [OP_ALIASED]),
    ("PA-8", "offset", "Không cộng gốc chỉ số của path thứ hai trong lớp", [(DRAW,
        "            base as u32,\n",
        "            0,\n")],
     [OP_TWO]),
    ("PA-9", "offset", "Chỉ số bản ghi của đỉnh lệch một bản ghi (path dùng màu của path sau)", [(DRAW,
        "            record,\n            base as u32,\n",
        "            record + 8,\n            base as u32,\n")],
     [OP_TWO]),
    # --- gradient trên path, màu bản ghi
    ("PA-23", "paint", "Gradient không dịch theo `offset`", [(DRAW,
        "            Some(paint) => encode_translated(paint, build.scale, path.offset),\n",
        "            Some(paint) => {\n"
        "                encode_translated(paint, build.scale, crate::geometry::Point::new(0.0, 0.0))\n"
        "            }\n")],
     [OG_OFFSET]),
    ("PA-24", "paint", "Gradient lùi vẽ trong suốt thay `color`", [(DRAW,
        "                self.paint.record_fallback(reason);\n"
        "                build.paint.push_record(premultiplied, None)\n",
        "                self.paint.record_fallback(reason);\n"
        "                build.paint.push_record([0.0; 4], None)\n")],
     [OG_FALLBACK]),
    ("PA-26", "paint", "Kiểm chỗ bản ghi đòi 31 B thay 32 B", [(DRAW,
        "        if build.paint.len().saturating_add(RECORD_BYTES) > self.paint.byte_cap() {\n",
        "        if build.paint.len().saturating_add(RECORD_BYTES - 1) > self.paint.byte_cap() {\n")],
     [OG_31]),
    ("PA-10", "paint", "Màu bản ghi không nhân alpha", [(DRAW,
        "        let premultiplied = [r * a, g * a, b * a, a];\n",
        "        let premultiplied = [r, g, b, a];\n")],
     [OP_FAINT]),
    # --- MSAA X4/Auto, đường P/F của R
    ("PA-21", "msaa", "`Auto` bỏ qua cờ có path (mọi pass 4 mẫu)", [(SAMPLES,
        "        Msaa::Auto if !has_path => 1,\n",
        "        Msaa::Auto if !has_path && cfg!(any()) => 1,\n")],
     [OM_AUTO]),
    ("PA-22", "msaa", "`Auto` không đặt cờ (pass có path vẽ 1 mẫu)", [(SAMPLES,
        "        Msaa::Auto if !has_path => 1,\n",
        "        Msaa::Auto => 1,\n")],
     [OM_MSAA4]),
    ("PA-42", "msaa", "Bộ chọn đường nhận \"có pass 4 mẫu\" thay số mẫu của pass gốc", [(DRAW,
        "        (attachments, pass_samples(msaa, choice, root_path))\n",
        "        (attachments, pass_samples(msaa, choice, true))\n")],
     [OM_AUTO]),
    ("PA-49", "msaa", "Pass gốc 4 mẫu được đi đường P của `R`", [(POLICY,
        "        if input.samples > 1 || !input.caps.partial {\n",
        "        if !input.caps.partial {\n")],
     [RT_ROOT, RT_SELECTOR]),
    # --- damage, bộ đếm so nội dung
    ("PA-19", "damage", "Biên damage là hộp điểm điều khiển, không nở theo nét", [(DRAW,
        "        let [x0, y0, x1, y1] = cached.bounds();\n",
        "        let [x0, y0, x1, y1] = path.path.control_bounds().map(|v| v * build.scale);\n")],
     [OP_SEGMENT]),
    ("PA-20", "damage", "`Path::eq` trả `true` khi khác `PathId` mà không so nội dung", [(GRAPHICS_PATH,
        "        self.data.segments == other.data.segments\n",
        "        let _ = &other.data.segments;\n        true\n")],
     [OP_GEOMETRY, GR_EQ]),
    ("PA-50", "damage", "`Path::eq` bỏ lối tắt cùng `PathId` (so nội dung cả path giữ nguyên)", [(GRAPHICS_PATH,
        "        if self.data.id == other.data.id {\n",
        "        if self.data.id == other.data.id && cfg!(any()) {\n")],
     [OP_ARC]),
    ("PA-30", "damage", "Path đã vẽ báo damage `None` (`record_leaf` không có biên)", [(DRAW,
        "        self.record_leaf(build, || quad.and_then(|q| quad_box(q, clip.pixel_box())));\n",
        "        self.record_leaf(build, || {\n"
        "            quad.and_then(|q| quad_box(q, clip.pixel_box()))\n"
        "                .filter(|_| false)\n"
        "        });\n")],
     [OP_GEOMETRY]),
    # --- scissor, clip
    ("PA-12", "clip", "Lượt `Path` không đặt scissor của clip (scissor cả đích)", [(DRAW,
        "        build.plan.push(BatchKind::Path, indices as u32, clip);\n",
        "        build.plan.push(BatchKind::Path, indices as u32, PixelRect::full(build.physical));\n")],
     [OM_CLIP1]),
    ("PA-13", "clip", "Gộp lượt `Path` qua chỗ đổi clip (lượt sau dùng scissor của lượt trước)", [(BATCH,
        "                if last.kind == kind && last.scissor == scissor && kind != BatchKind::Viewport =>\n",
        "                if last.kind == kind\n"
        "                    && (last.scissor == scissor || kind == BatchKind::Path)\n"
        "                    && kind != BatchKind::Viewport =>\n")],
     [OM_CLIP1]),
    # --- tham chiếu: kênh alpha
    ("PA-40", "paint", "Tham chiếu lưu alpha bằng mã sRGB", [(PATH_REF,
        "    let alpha = 255.0 * (src[3] + keep * f64::from(dst[3]) / 255.0);\n",
        "    let alpha = encode(src[3] + keep * f64::from(dst[3]) / 255.0);\n")],
     [PR_ALPHA]),
    ("PA-51", "paint", "Cận dưới của khoảng trộn không dời ngưỡng `ε_q` (`Round::Lo` làm tròn gần nhất)", [(PATH_REF,
        "        Round::Lo => (x - 0.5 - eps).ceil(),\n",
        "        Round::Lo => (x - 0.5).ceil(),\n")],
     [PR_INTERVAL]),
]

VERDICTS = ["PASS", "KILLED", "SURVIVED", "DEBUG_ASSERT_GAP", "BUILD_ERROR", "TIMEOUT", "INFRA_ERROR"]
# Lời gọi macro khẳng định tính cho `KILLED` (sau khi bỏ comment `//`): `assert!`, `assert_eq!`, `assert_ne!`, không có
# chữ cái/số/`_` ngay trước (nên không khớp `debug_assert!`).
ASSERT_RE = re.compile(r"(?<![\w])assert(?:_eq|_ne)?!\s*[(\[{]")
DEBUG_ASSERT_RE = re.compile(r"\bdebug_assert(?:_eq|_ne)?!\s*[(\[{]")


def test_cmd(oracle):
    binary, name = oracle
    cmd = ["cargo", "test", "-p", "macon-engine", "--locked"]
    cmd += ["--lib"] if binary == "lib" else ["--test", binary]
    return cmd + ["--", "--exact", name, "--nocapture"]


def read(path):
    with open(path, encoding="utf-8", newline="") as f:
        return f.read()


def write(path, text):
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def panic_site(out, name):
    """(đường dẫn, dòng, [dòng panic + tối đa 3 dòng thông báo]) của panic đầu tiên của luồng test `name`, hay None."""
    lines = out.splitlines()
    pat = re.compile(r"^thread '" + re.escape(name) + r"' (?:\(\d+\) )?panicked at (.+?):(\d+):\d+:")
    for i, line in enumerate(lines):
        m = pat.match(line)
        if m:
            return m.group(1).replace("\\", "/"), int(m.group(2)), lines[i:i + 4]
    return None


def source_line(path, line):
    """Dòng `line` (từ 1) của `path` trong cây HIỆN TẠI (đang vá, khi đột biến được áp)."""
    try:
        return read(path).replace("\r\n", "\n").split("\n")[line - 1]
    except (OSError, IndexError):
        return ""


def _masked(path):
    """Văn bản đã che comment/chuỗi (`rust_scan.mask`), xuống dòng LF; None nếu không đọc được."""
    try:
        return rust_scan.mask(read(path).replace("\r\n", "\n"))
    except OSError:
        return None


def _parents(path):
    """Tệp có thể khai module của `path` (dưới `SRC`) và tên module, theo luật tệp của Rust 2018+; `lib.rs` không có."""
    rel = path[len(SRC) + 1:-len(".rs")].split("/")
    if rel == ["lib"]:
        return [], None
    if rel[-1] == "mod":
        rel = rel[:-1]
    name, folder = rel[-1], rel[:-1]
    if not folder:
        return [f"{SRC}/lib.rs"], name
    base = f"{SRC}/{'/'.join(folder)}"
    return [f"{base}.rs", f"{base}/mod.rs"], name


def module_is_test(path, depth=0):
    """Cả tệp `path` (dưới `SRC`) là mã test: `#![cfg(test)]` đầu tệp, hoặc module của nó khai (`mod tên;`) trong phần
    `#[cfg(test)]` của tệp cha, hoặc tệp cha là mã test (xét lên tới `lib.rs`). Khai bằng `#[path = ..]` thì không nhận ra:
    coi là không phải mã test (bảo thủ: panic ở đó thành `INFRA_ERROR`, không thành `KILLED`)."""
    masked = _masked(path)
    if masked is None or depth > 32:
        return False
    if rust_scan.file_is_cfg_test(masked):
        return True
    parents, name = _parents(path)
    decl = re.compile(r"\bmod\s+" + re.escape(name) + r"\s*;") if name else None
    for parent in parents:
        text = _masked(parent)
        if text is None:
            continue
        hits = [m.start() for m in decl.finditer(text)]
        if not hits:
            continue
        spans = rust_scan.cfg_test_spans(text)
        if any(rust_scan.in_spans(spans, pos) for pos in hits):
            return True
        return module_is_test(parent, depth + 1)
    return False


def in_test_code(path, line):
    """Dòng `line` của `path` là mã test của crate: tệp dưới `tests/`, hay tệp dưới `src/` mà cả tệp là mã test
    (`module_is_test`), hay dòng nằm trong một phạm vi `#[cfg(test)]` của tệp (`rust_scan.cfg_test_spans`)."""
    if path.startswith(f"{TESTS}/"):
        return True
    if not path.startswith(f"{SRC}/") or not path.endswith(".rs"):
        return False
    if module_is_test(path):
        return True
    masked = _masked(path)
    if masked is None:
        return False
    starts = [0] + [m.end() for m in re.finditer("\n", masked)]
    if not 1 <= line <= len(starts):
        return False
    text = masked[starts[line - 1]:].split("\n", 1)[0]
    # Vị trí của ký tự đầu tiên không trống của dòng (đầu lời gọi macro).
    pos = starts[line - 1] + len(text) - len(text.lstrip())
    return rust_scan.in_spans(rust_scan.cfg_test_spans(masked), pos)


def classify(out, code, timed_out, name, mutated):
    """(loại, lý do) của một lần chạy oracle; xem đầu tệp. `mutated`: lần chạy trên đột biến."""
    if timed_out:
        return "TIMEOUT", "process group killed after the timeout"
    if re.search(r"^error(\[E\d+\])?: ", out, re.M) and "running 1 test" not in out:
        return "BUILD_ERROR", "rustc error before the test ran"
    if "SKIPPED" in out:
        return "INFRA_ERROR", "test printed SKIPPED"
    ran_one = "running 1 test" in out
    if code == 0:
        if ran_one and re.search(r"^test " + re.escape(name) + r" \.\.\. ok$", out, re.M) \
                and "test result: ok. 1 passed" in out:
            return ("SURVIVED" if mutated else "PASS"), "the one test passed"
        return "INFRA_ERROR", "exit 0 but the test did not run exactly once"
    if not (ran_one and re.search(r"^test " + re.escape(name) + r" \.\.\. FAILED$", out, re.M)):
        return "INFRA_ERROR", f"exit {code} without the test failing (did it run?)"
    site = panic_site(out, name)
    if site is None:
        return "INFRA_ERROR", "test failed without a panic of its thread"
    path, line, _message = site
    if code != 101:
        return "INFRA_ERROR", f"unexpected exit {code} (crash?)"
    if not path.startswith(f"{ENG}/"):
        return "INFRA_ERROR", f"panic outside macon-engine at {path}:{line}"
    code_text = source_line(path, line).split("//")[0]
    if DEBUG_ASSERT_RE.search(code_text):
        return "DEBUG_ASSERT_GAP", f"debug_assert at {path}:{line} (not counted)"
    if ASSERT_RE.search(code_text):
        if in_test_code(path, line):
            return "KILLED", f"assertion at {path}:{line}"
        return "INFRA_ERROR", f"assertion outside test code at {path}:{line}"
    return "INFRA_ERROR", f"panic at {path}:{line} is not an assertion: {code_text.strip()[:80]}"


def platform_problem(name=os.name, has_killpg=hasattr(os, "killpg")):
    """None nếu kit chạy được ở đây (POSIX, có nhóm tiến trình), không thì lý do."""
    if name != "posix" or not has_killpg:
        return f"the kit runs on POSIX only (process groups, os.killpg); this is {sys.platform}"
    return None


def child_env(target_dir):
    """Môi trường của mọi lần chạy oracle: `MACON_REQUIRE_GPU=1` (thiếu adapter là lỗi, không `SKIPPED` rồi qua),
    `CARGO_TARGET_DIR` trong bản chép (không chạm thư mục `target` dùng chung), không `MACON_UPDATE_GOLDEN` (oracle golden
    không được ghi đè ảnh chuẩn), không biến chọn ca của bộ ngẫu nhiên (`MACON_PATH_RANDOM_*`: oracle chạy đủ ca)."""
    env = dict(os.environ, MACON_REQUIRE_GPU="1", CARGO_TARGET_DIR=target_dir)
    for key in list(env):
        if key == "MACON_UPDATE_GOLDEN" or key.startswith("MACON_PATH_RANDOM"):
            env.pop(key)
    return env


def run_command(cmd, timeout, env):
    """(đầu ra, mã thoát, có timeout) của `cmd` chạy trong phiên mới. Timeout: SIGKILL cả nhóm (cargo và binary test),
    rồi đọc nốt đầu ra tối đa `DRAIN_TIMEOUT` s; tiến trình ngoài nhóm còn giữ pipe thì giữ phần đã đọc và đóng pipe."""
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True, env=env)
    try:
        out, _ = proc.communicate(timeout=timeout)
        return out.decode("utf-8", "replace"), proc.returncode, False
    except subprocess.TimeoutExpired:
        pass
    try:
        os.killpg(proc.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    try:
        out, _ = proc.communicate(timeout=DRAIN_TIMEOUT)
    except subprocess.TimeoutExpired as e:
        out = e.output or b""
        proc.stdout.close()
        try:
            proc.wait(timeout=DRAIN_TIMEOUT)
        except subprocess.TimeoutExpired:
            pass
    return out.decode("utf-8", "replace"), proc.returncode, True


def run(label, oracle, timeout, mutated, env):
    """Loại của một lần chạy oracle (in kèm chi tiết)."""
    started = time.time()
    out, code, timed_out = run_command(test_cmd(oracle), timeout, env)
    verdict, reason = classify(out, code, timed_out, oracle[1], mutated)
    ran = "running 1 test" in out
    lines = [l for l in out.splitlines()
             if l.startswith("MEASURED") or "panicked" in l or l.startswith("test result")
             or l.startswith("error") or "SKIPPED" in l]
    site = panic_site(out, oracle[1])
    msg = site[2] if site else []
    print(f"--- {label} {oracle[1]}: exit {code}, ran={ran}, verdict={verdict} ({reason}), "
          f"{time.time() - started:.0f} s", flush=True)
    for l in lines[-6:]:
        print("    " + l[:400])
    for l in msg:
        print("    | " + l[:600])
    return verdict


def patched(mid, patches):
    """{tệp: (gốc, đã vá)} sau khi kiểm MỌI điểm trong bộ nhớ; ValueError (không chạm tệp nào) nếu một điểm không khớp
    đúng một lần."""
    files = {}
    for path, old, new in patches:
        original, cur = files.get(path, (None, None))
        if original is None:
            original = cur = read(path)
        n = cur.count(old)
        if n != 1:
            raise ValueError(f"{mid}: {n} matches in {path} for {old!r}")
        files[path] = (original, cur.replace(old, new, 1))
    return files


def only_ids(text):
    """Mã của giá trị `--only`: tách bằng dấu phẩy, bỏ mục rỗng (`--only ""` cho `[]`, `select` từ chối)."""
    return [i for i in text.split(",") if i]


def select(only):
    """(đột biến, oracle nền) của một lượt: tất cả, hay (`only`) các đột biến đó và oracle chúng dự đoán, theo thứ tự của
    kit. ValueError với mã lạ hay `only` rỗng (lượt 0 đột biến sẽ in `KIT_STATUS=0`)."""
    if only is None:
        return MUTANTS, ALL_ORACLES
    if not only:
        raise ValueError("--only names no mutant id")
    unknown = sorted(set(only) - {m[0] for m in MUTANTS})
    if unknown:
        raise ValueError(f"unknown mutant ids: {', '.join(unknown)}")
    mutants = [m for m in MUTANTS if m[0] in only]
    predicted = {o for m in mutants for o in m[4]}
    return mutants, [o for o in ALL_ORACLES if o in predicted]


def copy_tree(source, dest):
    """Chép cây `source` vào `dest` (chưa tồn tại), bỏ `target` và `.git` ở mọi cấp."""
    shutil.copytree(source, dest, ignore=shutil.ignore_patterns("target", ".git"), symlinks=True)


def gate(table, full):
    """(trạng thái, số đột biến KILLED, khoảng trống, sống sót) của bảng `[(mã, mô tả, [(oracle, loại)])]`. Đột biến
    KILLED khi mọi oracle dự kiến của nó KILLED. Trạng thái 0 khi mọi lần chạy KILLED và (lượt đầy đủ, `full`) số đột
    biến KILLED ≥ `GATE_KILLED`."""
    killed = [mid for mid, _, results in table if results and all(v == "KILLED" for _, v in results)]
    gaps = [mid for mid, _, results in table if any(v == "DEBUG_ASSERT_GAP" for _, v in results)]
    survived = [mid for mid, _, results in table if any(v == "SURVIVED" for _, v in results)]
    status = 0 if all(v == "KILLED" for _, _, results in table for _, v in results) else 1
    if full and len(killed) < GATE_KILLED:
        status = 1
    return status, killed, gaps, survived


def main(timeout, only=None, keep=False):
    problem = platform_problem()
    if problem:
        print(f"INFRA_ERROR: {problem}")
        print("KIT_STATUS=1")
        return 1
    try:
        mutants, oracles = select(only)
    except ValueError as e:
        print(f"INFRA_ERROR: {e}")
        print("KIT_STATUS=1")
        return 1
    sys.stdout.reconfigure(line_buffering=True)
    started = time.time()
    # Nguồn là cây chứa kit (không phải thư mục hiện tại), để kit không bao giờ chép hay vá nhầm cây.
    cwd = os.getcwd()
    copy = tempfile.mkdtemp(prefix="wp-path-mut-")
    tree = os.path.join(copy, "tree")
    print(f"=== COPY {REPO} -> {tree} (target: {tree}/target)")
    try:
        copy_tree(REPO, tree)
        os.chdir(tree)
        return run_kit(mutants, oracles, timeout, child_env(os.path.join(tree, "target")), only is None, started)
    finally:
        os.chdir(cwd)
        if keep:
            print(f"=== KEPT {copy}")
        else:
            shutil.rmtree(copy, ignore_errors=True)
            print(f"=== REMOVED {copy} (exists afterwards: {os.path.exists(copy)})")


def run_kit(mutants, oracles, timeout, env, full, started):
    """Lượt nền rồi từng đột biến, trong thư mục hiện tại (bản chép); trả `KIT_STATUS`."""
    pristine = {path: read(path) for path in {p for _, _, _, patches, _ in mutants for p, _, _ in patches}}
    status = 0
    if not full:
        print(f"=== ONLY {','.join(m[0] for m in mutants)}")
    print(f"=== BASE (timeout {timeout} s per run)")
    for oracle in oracles:
        verdict = run("BASE", oracle, timeout, False, env)
        if verdict != "PASS":
            print(f"BASE {verdict} {oracle[1]}")
            status = 1
    if status:
        print("KIT_STATUS=1 (base not green)")
        return 1
    table = []
    for mid, _area, desc, patches, predicted in mutants:
        print(f"=== MUTANT {mid}: {desc}")
        try:
            files = patched(mid, patches)
        except ValueError as e:
            print(f"PATCH_ERROR {e}")
            table.append((mid, desc, [(o[1], "PATCH_ERROR") for o in predicted]))
            continue
        results = []
        try:
            for path, (_, text) in files.items():
                write(path, text)
            for oracle in predicted:
                results.append((oracle[1], run(mid, oracle, timeout, True, env)))
        finally:
            for path, (original, _) in files.items():
                try:
                    write(path, original)
                except OSError as e:
                    print(f"RESTORE_ERROR {path}: {e}")
        for path, (original, _) in files.items():
            if read(path) != original:
                print(f"RESTORE_FAILED {path}")
                print("KIT_STATUS=1 (restore failed)")
                return 1
        table.append((mid, desc, results))
    for path, text in pristine.items():
        if read(path) != text:
            print(f"RESTORE_FAILED {path}")
            print("KIT_STATUS=1 (restore failed)")
            return 1
    print("\n=== TABLE")
    counts = {}
    for mid, desc, results in table:
        for name, verdict in results:
            counts[verdict] = counts.get(verdict, 0) + 1
            print(f"MUTANT {mid} | {desc} | {name} | {verdict}")
    print("COUNTS " + ", ".join(f"{v}={counts[v]}" for v in VERDICTS + ["PATCH_ERROR"] if v in counts))
    status, killed, gaps, survived = gate(table, full)
    print(f"KILLED_MUTANTS={len(killed)}/{len(table)} (gate {GATE_KILLED}{'' if full else ', not applied with --only'})")
    print(f"DEBUG_ASSERT_GAPS={','.join(gaps) or '-'}")
    print(f"SURVIVED_MUTANTS={','.join(survived) or '-'}")
    print(f"ELAPSED={time.time() - started:.0f} s")
    print(f"KIT_STATUS={status}")
    return status


HEAD_RE = re.compile(r"^--- (\S+) (\S+): exit (-?\d+), ran=(True|False), verdict=(\w+) \((.*)\), (\d+) s$")


def parse_log(path):
    """Các khối của log: {(nhãn, tên test): (mã thoát, đã chạy, loại, lý do, giây, [dòng chi tiết])} và dòng
    `KIT_STATUS`."""
    blocks, status, key = {}, None, None
    with open(path, encoding="utf-8", errors="replace") as f:
        text = f.read()
    for line in text.splitlines():
        m = HEAD_RE.match(line)
        if m:
            key = (m.group(1), m.group(2))
            blocks[key] = (int(m.group(3)), m.group(4) == "True", m.group(5), m.group(6), int(m.group(7)), [])
        elif line.startswith("    ") and key:
            blocks[key][5].append(line[4:])
        else:
            key = None
            if line.startswith("KIT_STATUS="):
                status = line
    return blocks, status


def compare_logs(a, b):
    """Dòng khác nhau giữa hai log về (loại, lý do) của mọi lần chạy (nền và đột biến); rỗng là tất định. Lý do gồm chỗ
    panic (tệp:dòng), nên cùng loại mà đỏ ở khẳng định khác cũng là khác."""
    left, _ = parse_log(a)
    right, _ = parse_log(b)
    diffs = []
    for key in sorted(set(left) | set(right)):
        x = left.get(key, (None, None, "KHÔNG CHẠY", "", 0, []))[2:4]
        y = right.get(key, (None, None, "KHÔNG CHẠY", "", 0, []))[2:4]
        if x != y:
            diffs.append(f"{key[0]} {key[1]}: {x} != {y}")
    return diffs


def fenced(lines, lang=""):
    return [f"```{lang}"] + [l.replace("```", "'''") for l in lines] + ["```"]


def report(path):
    """Markdown: bảng tóm tắt (mã, vùng, oracle, loại, chỗ panic), lượt nền, rồi từng đột biến với bản vá chính xác, lệnh và
    chi tiết ghi trong log `path`."""
    blocks, status = parse_log(path)
    counts = {}
    for (label, _), value in blocks.items():
        if label != "BASE":
            counts[value[2]] = counts.get(value[2], 0) + 1
    out = ["Đếm theo loại (lần chạy oracle dự kiến trên đột biến): "
           + ", ".join(f"`{v}` {counts[v]}" for v in VERDICTS if v in counts) + ".", ""]
    out += ["## Bảng tóm tắt", "", "| đột biến | vùng | mô tả | oracle | kết quả | chỗ đỏ |", "|---|---|---|---|---|---|"]
    for mid, area, desc, _, oracles in MUTANTS:
        for oracle in oracles:
            block = blocks.get((mid, oracle[1]))
            verdict = block[2] if block else "KHÔNG CHẠY"
            where = re.sub(r"^(assertion|debug_assert) at ", "", block[3]) if block else ""
            where = where.replace(f"{ENG}/", "")
            out.append(f"| {mid} | {AREAS[area]} | {desc} | `{oracle[1]}` | `{verdict}` | `{where}` |")
    out += ["", "## Lượt nền (cây không đột biến)", ""]
    out += ["| oracle | nhị phân | exit | loại | giây | dòng `test result` |", "|---|---|---:|---|---:|---|"]
    for binary, name in ALL_ORACLES:
        code, _ran, verdict, _reason, secs, lines = blocks.get(("BASE", name), (None, False, "KHÔNG CHẠY", "", 0, []))
        result = next((l for l in lines if l.startswith("test result")), "—")
        out.append(f"| `{name}` | `{binary}` | {code} | `{verdict}` | {secs} | `{result}` |")
    out += ["", "## Đột biến", ""]
    for mid, area, desc, patches, oracles in MUTANTS:
        out += [f"### {mid}: {desc}", "", f"Vùng: {AREAS[area]}.", ""]
        for path_, old, new in patches:
            out += [f"Tệp `{path_}`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):", ""]
            out += fenced([f"-{l}" for l in old.rstrip("\n").split("\n")]
                          + [f"+{l}" for l in new.rstrip("\n").split("\n")], "diff")
            out.append("")
        for oracle in oracles:
            cmd = "MACON_REQUIRE_GPU=1 " + " ".join(test_cmd(oracle))
            code, ran, verdict, reason, secs, lines = blocks.get((mid, oracle[1]),
                                                                 (None, False, "KHÔNG CHẠY", "", 0, []))
            out += [f"- `{cmd}`: **{verdict}** ({reason}), exit {code}, chạy 1 test: {'có' if ran else 'không'}, "
                    f"{secs} s.", ""]
            detail = [l[2:] if l.startswith("| ") else l for l in lines]
            if detail:
                out += ["  " + l for l in fenced(detail)] + [""]
    out += [f"Dòng kết luận của lượt: `{status}`."]
    return "\n".join(out) + "\n"


def parse_args(args):
    """(lệnh, tham số) của dòng lệnh: ("report", log), ("compare", (a, b)), ("run", (timeout, only, keep)); ValueError
    với tham số lạ."""
    if args[:1] == ["--report"] and len(args) == 2:
        return "report", args[1]
    if args[:1] == ["--compare"] and len(args) == 3:
        return "compare", (args[1], args[2])
    timeout, only, keep = DEFAULT_TIMEOUT, None, False
    while args:
        if args[0] == "--timeout" and len(args) > 1:
            timeout, args = int(args[1]), args[2:]
        elif args[0] == "--only" and len(args) > 1:
            only, args = only_ids(args[1]), args[2:]
        elif args[0] == "--keep":
            keep, args = True, args[1:]
        else:
            raise ValueError(f"unknown arguments {args}")
    return "run", (timeout, only, keep)


if __name__ == "__main__":
    try:
        command, value = parse_args(sys.argv[1:])
    except ValueError as e:
        print(f"INFRA_ERROR: {e}")
        print("KIT_STATUS=1")
        sys.exit(1)
    if command == "report":
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stdout.write(report(value))
        sys.exit(0)
    if command == "compare":
        differences = compare_logs(*value)
        for d in differences:
            print("DIFF " + d)
        print(f"SAME={'yes' if not differences else 'no'} ({len(differences)} differences)")
        sys.exit(1 if differences else 0)
    sys.exit(main(*value))
