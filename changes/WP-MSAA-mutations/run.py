"""WP-MSAA mutation kit (6.4), started at b1; kept in the repo so the patches can be checked against the report.

Copied from `changes/WP-RT1-mutations/run.py` (same rules, verdicts, classifier, timeout and restore path); differs
only in the targets, the oracles and the mutants. b1 oracles: CPU tests of the lib test binary (`gpu::plan::tests`,
`gpu::targets::tests`) and one GPU test of the lib (`gpu::format_tests`, software adapter). Every oracle run gets
`MACON_REQUIRE_GPU=1`, so a missing adapter fails the base run (INFRA_ERROR) instead of a silent `SKIPPED`. Oracles
run one at a time (one GPU test process, CLAUDE.md). b2 adds the tests of `gpu::pipeline_tests` (one CPU test of the
`PerSamples` table, two GPU tests on the software adapter). b3 adds the GPU tests of `offscreen::msaa_tests` (4-sample
direct path); its clip tests are not oracles: on an adapter with the known scissor leak they print
`SKIPPED-CAPABILITY`, which the classifier treats as INFRA_ERROR. A target left unwritten on an opaque background trips
a `debug_assert` of `read_back` (INFRA_ERROR), so the mutants that do that are judged by the transparent-target test.
b3 fix1 adds the redraw test of that file (MS-55 to MS-57).

POSIX only (home1 is Linux): a timeout kills the whole process group (`start_new_session` + `os.killpg`); the kit
checks the platform first and stops with INFRA_ERROR elsewhere. Run from the root of a COPY of the worktree (e.g.
the home1 build dir made by `remote-check.sh`), never from the worktree itself: mutants patch source files in place
(restored in `finally`). The kit refuses to run in a directory that has `.git` (a checkout or worktree). It never
deletes anything: cleaning the copy is the launcher's job.

    python3 changes/WP-MSAA-mutations/run.py > mut.log; rc=$?; cat mut.log; exit $rc
    python3 changes/WP-MSAA-mutations/run.py --only MS-18,MS-37 > mut.log   # those mutants and their oracles
    python3 changes/WP-MSAA-mutations/run.py --report mut.log   # Markdown table from the kit + a run log

1. Base: every oracle test must be PASS on the unmutated tree (with `--only`: every oracle predicted for the chosen
   mutants).
2. Each mutant: check EVERY patch site in memory first (literal replace, exactly one match per site, applied in
   order), only then write the files; run each PREDICTED oracle test alone (`--exact`, with a timeout); restore
   the original bytes in `finally` and check them.
3. Each oracle run gets one verdict (`classify`):
   - KILLED: exit 101, exactly that one test ran and FAILED, and its test thread panicked at a line of one of the
     oracle test files (`TEST_FILES`, whole files of test code; no inline `mod tests` is parsed) whose code
     (comment stripped) invokes an assert macro (`assert!`, `assert_eq!`, `assert_ne!`, `debug_assert*!`);
   - SURVIVED: exactly that one test ran and passed;
   - PASS: same as SURVIVED, on the base tree;
   - BUILD_ERROR: rustc errors;
   - TIMEOUT: the run exceeded `--timeout` seconds (process group killed; the output is then drained for at most
     `DRAIN_TIMEOUT` seconds);
   - INFRA_ERROR: anything else (test not found, SKIPPED, panic outside an assertion of test code, e.g. a wgpu
     validation error that escapes, a `debug_assert!` of the engine, an `unwrap`/`expect`, unexpected exit code).
     A validation error that the oracle captures in an error scope and then fails an assertion of its test file
     on is KILLED (6.4 of the plan: the two cases).
4. Print a table; KIT_STATUS=0 only if every base run is PASS and every predicted oracle run is KILLED.

Self-test of `classify` and of every patch site and oracle name against the real tree (no cargo):
`python -m unittest discover -s changes/WP-MSAA-mutations -p "test_*.py"` from the repo root.

Predictions are written below BEFORE the run (the `oracles` list of each mutant). Ids MS-1..MS-8 and MS-21 are those
of `changes/WP-MSAA.md` 6.4 that b1 can check (MS-21 at b1: the target byte count of the book and of the viewport
admission; its GPU oracle of 6.4, `wide_format_attachment_respects_the_hard_budget`, comes with b4); MS-18 is the one
of 6.4 that b2 can check. The other ids are extra mutants, one per behaviour that 6.4 does not list, numbered after
every id used so far by 6.4 and the kit (b1: MS-27..MS-36; b2: MS-37 and up); an id names ONE mutant (checked against
the 6.4 table by `test_classify.py`). MS-9..MS-26 except MS-18 and MS-21 belong to b3..b7.
Until msaab1-fix1 the kit named three extra mutants MS-24, MS-25, MS-26, ids that 6.4 now uses for other mutants;
they are MS-33, MS-34, MS-35 (`RENAMED`; `--report` maps the old ids of a saved log).
"""
import os
import re
import signal
import subprocess
import sys
import time

ENG = "crates/macon-engine"
PLAN = f"{ENG}/src/gpu/plan.rs"
BOOK = f"{ENG}/src/gpu/targets/book.rs"
TARGETS = f"{ENG}/src/gpu/targets.rs"
DRAW = f"{ENG}/src/gpu/draw.rs"
PIPELINE = f"{ENG}/src/gpu/pipeline.rs"
CONTEXT = f"{ENG}/src/gpu/context.rs"
POLICY = f"{ENG}/src/gpu/retained/policy.rs"

# Default per-oracle timeout (s): covers rebuilding the test binary after a patch plus the slowest oracle (the
# random models take a few seconds each on home1; the GPU oracle a few seconds on the software adapter).
DEFAULT_TIMEOUT = 1200
# After a timeout and the kill of the process group: how long (s) to drain the output before dropping the pipe.
DRAIN_TIMEOUT = 5

P = "gpu::plan::tests::"
T = "gpu::targets::tests::"
F = "gpu::format_tests::"
PT = "gpu::pipeline_tests::"
OM = "offscreen::msaa_tests::"
# Oracle tests: (binary, exact path). Every oracle is in the lib test binary.
P_ACCEPT = ("lib", P + "validate_accepts_a_resolved_multisampled_pass")
P_K13 = ("lib", P + "validate_rejects_load_store_or_read_of_multisampled")
P_LIMITS = ("lib", P + "validate_limits_sample_counts_usage_and_format")
P_ARB = ("lib", P + "arbitrary_plans_match_the_reference_checker")
P_RESOLVE = ("lib", P + "validate_rejects_a_transient_resolve_target")
T_BYTES = ("lib", T + "output_bytes_follow_the_target_format")
T_SIZE = ("lib", T + "target_bytes_follow_size_format_and_samples")
T_KEY = ("lib", T + "acquire_matches_the_full_key")
T_FLAGS = ("lib", T + "target_usage_flags_are_distinct_bits")
T_TRIM = ("lib", T + "idle_msaa_is_trimmed_before_viewports")
T_RANDOM = ("lib", T + "random_pool_operations_match_the_model")
G_WIDE = ("lib", F + "wide_format_viewport_respects_the_hard_budget")
PT_ONCE = ("lib", PT + "per_samples_creates_each_variant_once")
PT_OFF = ("lib", PT + "off_creates_only_single_sample_pipelines")
PT_BUILDS = ("lib", PT + "each_pipeline_builds_for_one_and_four_samples")
P_ROOT = ("lib", P + "root_draws_into_the_attachment_and_resolves")
T_SAVES = ("lib", T + "transient_attachments_need_a_certain_saving")
OM_DRAWS = ("lib", OM + "x4_draws_into_one_attachment_and_matches_off")
OM_CLEAR = ("lib", OM + "x4_resolves_and_stays_valid_on_a_transparent_target")
OM_COUNTS = ("lib", OM + "x4_keeps_passes_and_submits")
OM_SINGLE = ("lib", OM + "x4_frames_with_viewports_or_a_scene_stay_single_sampled")
OM_FALLBACK = ("lib", OM + "x4_rejected_root_falls_back_to_one_sample")
OM_TRANSIENT = ("lib", OM + "x4_attachment_is_transient_only_when_it_saves_memory")
OM_REDRAW = ("lib", OM + "x4_redraw_after_a_full_atlas_reuses_the_attachment")

ALL_ORACLES = [P_ACCEPT, P_K13, P_LIMITS, P_ARB, P_RESOLVE, T_BYTES, T_SIZE, T_KEY, T_FLAGS, T_TRIM, T_RANDOM,
               G_WIDE, PT_ONCE, PT_OFF, PT_BUILDS, P_ROOT, T_SAVES, OM_DRAWS, OM_CLEAR, OM_COUNTS, OM_SINGLE,
               OM_FALLBACK, OM_TRANSIENT, OM_REDRAW]

# Old kit id → current id (msaab1-fix1): the runs `msaab1-kit-1217`, `msaab1-kit2-1217`, `msaab1-kit3-1217` logged
# the old ids, which 6.4 of the plan now gives to other mutants.
RENAMED = {"MS-24": "MS-33", "MS-25": "MS-34", "MS-26": "MS-35"}

K13_OPS = ("                && !(matches!(pass.load, Load::Clear(_))\n"
           "                    && pass.store == Store::Discard\n"
           "                    && pass.resolve_to.is_some())\n")

# (id, description, [(file, old, new)], predicted oracles).
MUTANTS = [
    ("MS-1", "K7 nhận mọi số mẫu (2, 8 như 4)", [(PLAN,
        "                _ => false,\n            };",
        "                _ => TargetUsage::ATTACHMENT\n"
        "                    .union(TargetUsage::TRANSIENT)\n"
        "                    .contains(target.usage),\n            };")],
     [P_LIMITS, P_ARB]),
    # Lượt 1 (`msaab1-kit-1217`) dự đoán thêm `validate_rejects_unused_transients`: INFRA_ERROR, vì ca đầu của nó
    # (target khai mà không ghi) làm `validate` panic chỉ số ở `plan.rs` (`first[id]` = `usize::MAX`, K10 là chốt
    # chặn) trước khi tới khẳng định. Bỏ dự đoán đó; xem `changes/WP-MSAA.md` mục 10.
    ("MS-2", "K10 miễn luôn target 1 mẫu", [(PLAN,
        "                !written[id] || !read[id]",
        "                false")],
     [P_ARB]),
    ("MS-3", "K13 bỏ kiểm `Discard`", [(PLAN,
        "                    && pass.store == Store::Discard\n                    && pass.resolve_to.is_some())",
        "                    && pass.resolve_to.is_some())")],
     [P_K13, P_ARB]),
    ("MS-4", "K13 bỏ kiểm resolve", [(PLAN,
        "                    && pass.store == Store::Discard\n                    && pass.resolve_to.is_some())",
        "                    && pass.store == Store::Discard)")],
     [P_K13, P_ARB]),
    ("MS-5", "K13 bỏ kiểm đọc (attachment trong `reads`)", [(PLAN,
        "                .any(|&r| self.desc(r, env).is_some_and(|d| d.samples > 1))",
        "                .any(|_| false)")],
     [P_K13, P_ARB]),
    ("MS-6", "Byte của target tính như 1 mẫu (`TargetDesc::msaa` ở 1080p, 8 B/px phải là 66.355.200 B)", [(BOOK,
        "            .and_then(|b| b.checked_mul(u64::from(self.samples)))",
        "            .and_then(|b| b.checked_mul(1))")],
     [T_BYTES, T_SIZE, P_ACCEPT]),
    ("MS-7", "Thứ tự cắt: không ưu tiên attachment rảnh trước viewport", [(BOOK,
        "                        Some((desc.samples > 1, *idle, Reverse(*since), i))",
        "                        Some((false, *idle, Reverse(*since), i))")],
     [T_TRIM, T_RANDOM]),
    ("MS-8", "Khoá pool bỏ `samples`", [(BOOK,
        "                if slot.desc != desc {",
        "                if (slot.desc.size, slot.desc.format, slot.desc.usage) != (desc.size, desc.format, desc.usage) {")],
     [T_KEY]),
    ("MS-21", "Byte đích lấy hằng 4 B/px thay vì định dạng thật (sổ)", [(BOOK,
        "            Self::Output { bytes_per_pixel } => bytes_per_pixel as u64,",
        "            Self::Output { .. } => 4,")],
     [T_BYTES, G_WIDE]),
    ("MS-27", "`output_format` nhận định dạng nén (byte mỗi khối coi như mỗi pixel)", [(TARGETS,
        "        Some(bytes_per_pixel) if bytes_per_pixel > 0 && format.block_dimensions() == (1, 1) => {",
        "        Some(bytes_per_pixel) if bytes_per_pixel > 0 => {")],
     [T_BYTES]),
    ("MS-28", "K7 cho `TRANSIENT` trên target 1 mẫu", [(PLAN,
        "                1 => !target.usage.contains(TargetUsage::TRANSIENT),",
        "                1 => true,")],
     [P_LIMITS, P_ARB]),
    ("MS-29", "K7 cho target 4 mẫu mọi usage (vd. `SAMPLED`, `COPY_SRC`)", [(PLAN,
        "                MSAA_SAMPLES => TargetUsage::ATTACHMENT\n"
        "                    .union(TargetUsage::TRANSIENT)\n"
        "                    .contains(target.usage),",
        "                MSAA_SAMPLES => true,")],
     [P_LIMITS, P_ARB]),
    # Lượt 1 dùng `false` (không đòi gì): attachment khai mà không vẽ thì `validate` panic chỉ số ở `plan.rs`
    # (INFRA_ERROR), còn attachment được vẽ thì luôn đã resolve (K13), nên đột biến đó chỉ lộ bằng panic của engine.
    # Nay: target nhiều mẫu dùng luật của target 1 mẫu (đòi được đọc), quan sát được qua kế hoạch hợp lệ.
    ("MS-30", "K10 của target nhiều mẫu dùng luật 1 mẫu (đòi được đọc thay vì được resolve)", [(PLAN,
        "                !resolved[id]",
        "                !written[id] || !read[id]")],
     [P_ACCEPT, P_ARB]),
    ("MS-31", "K13 bỏ kiểm `Clear` (cho `Load` vào attachment nhiều mẫu)", [(PLAN,
        K13_OPS,
        "                && !(pass.store == Store::Discard\n"
        "                    && pass.resolve_to.is_some())\n")],
     [P_K13, P_ARB]),
    ("MS-32", "Cờ `TRANSIENT` trùng bit với `COPY_DST`", [(BOOK,
        "    pub(crate) const TRANSIENT: Self = Self(16);",
        "    pub(crate) const TRANSIENT: Self = Self(8);")],
     [T_FLAGS]),
    # MS-33..MS-35: MS-24..MS-26 của kit tới lượt `msaab1-kit3-1217` (`RENAMED`), cùng điểm vá.
    ("MS-33", "Phép xin chỗ viewport lấy hằng 4 B/px (`draw.rs`)", [(DRAW,
        "                    let new_bytes = desc.bytes();",
        "                    let new_bytes = u64::from(size.0) * u64::from(size.1) * 4;")],
     [G_WIDE]),
    ("MS-34", "Byte của `R` lấy hằng 4 B/px (`scene_bytes`)", [(POLICY,
        "    TargetDesc::scene(size, format).bytes()",
        "    let _ = format;\n    TargetDesc::scene(size, TargetFormat::Output { bytes_per_pixel: 4 }).bytes()")],
     [T_BYTES]),
    ("MS-35", "`output_format` lùi âm thầm về 4 B/px khi định dạng không có số byte", [(TARGETS,
        "        Some(bytes_per_pixel) if bytes_per_pixel > 0 && format.block_dimensions() == (1, 1) => {",
        "        None => Ok(TargetFormat::Output { bytes_per_pixel: 4 }),\n"
        "        Some(bytes_per_pixel) if bytes_per_pixel > 0 && format.block_dimensions() == (1, 1) => {")],
     [T_BYTES]),
    # msaab1-fix1 (Codex b1 vòng 1): K6 không kiểm `TRANSIENT` của đích resolve.
    ("MS-36", "K6 cho `TRANSIENT` trên đích resolve 1 mẫu", [(PLAN,
        "                            && !r.usage.contains(TargetUsage::TRANSIENT)\n",
        "")],
     [P_RESOLVE, P_ARB]),
    # b2 (`PerSamples`, tham số `samples` của `create_*_pipeline`). MS-18 là id của 6.4; MS-37.. là đột biến thêm.
    ("MS-18", "`Off` vẫn tạo pipeline 4x (bộ vẽ tạo thêm biến thể 4 mẫu của pipeline hình)", [(CONTEXT,
        "        rect_pipelines.ensure(1, |samples| create_rect_pipeline(&device, format, samples));\n",
        "        rect_pipelines.ensure(1, |samples| create_rect_pipeline(&device, format, samples));\n"
        "        rect_pipelines.ensure(super::targets::book::MSAA_SAMPLES, |samples| {\n"
        "            create_rect_pipeline(&device, format, samples)\n"
        "        });\n")],
     [PT_OFF]),
    ("MS-37", "`PerSamples::ensure` tạo lại biến thể ở mỗi lần hỏi (không nhớ)", [(PIPELINE,
        "        Some(slot.get_or_insert_with(|| create(samples)))",
        "        *slot = Some(create(samples));\n        slot.as_ref()")],
     [PT_ONCE, PT_OFF]),
    ("MS-38", "`PerSamples::ensure` 4 mẫu dùng ô của 1 mẫu", [(PIPELINE,
        "            MSAA_SAMPLES => Some(&mut self.four),",
        "            MSAA_SAMPLES => Some(&mut self.one),")],
     [PT_ONCE]),
    ("MS-39", "Trạng thái multisample bỏ qua số mẫu (mọi pipeline 1 mẫu)", [(PIPELINE,
        "        count: samples,\n",
        "        count: 1,\n")],
     [PT_BUILDS]),
    ("MS-40", "Pipeline quad có texture (chữ, chữ màu, ghép) bỏ qua số mẫu", [(PIPELINE,
        "    wgsl: &str,\n    samples: u32,\n) -> wgpu::RenderPipeline {\n",
        "    wgsl: &str,\n    samples: u32,\n) -> wgpu::RenderPipeline {\n    let _ = samples;\n    let samples = 1;\n")],
     [PT_BUILDS]),
    ("MS-41", "Pass có bóng không tạo biến thể pipeline bóng của số mẫu của nó", [(DRAW,
        "        if !shadow_bytes.is_empty() {\n"
        "            self.shadow.ensure_pipeline(&self.core.device, samples);\n"
        "        }\n",
        "")],
     [PT_OFF]),
    # msaab2-fix1 (Codex b2 vòng 1): oracle cũ chỉ đếm sau ba khung (vẫn 6), nên không thấy pipeline tạo lười bị
    # chuyển sang tạo cùng bộ vẽ; oracle nay khẳng định số đếm ngay sau `Gpu::new`.
    ("MS-42", "Gradient và bóng tạo biến thể 1 mẫu ngay khi dựng bộ vẽ (không chờ khung đầu cần chúng)", [
        (CONTEXT,
         "        let paint = PaintState::new(&device, format);\n",
         "        let mut paint = PaintState::new(&device, format);\n"
         "        paint.ensure_pipeline(&device, 1);\n"
         "        let mut shadow = ShadowState::new(format);\n"
         "        shadow.ensure_pipeline(&device, 1);\n"),
        (CONTEXT,
         "            shadow: ShadowState::new(format),\n",
         "            shadow,\n")],
     [PT_OFF]),
    # b3: vẽ 4 mẫu offscreen trên đường D.
    ("MS-43", "Pass vẽ vào attachment mà không resolve (`resolve_target: None`)", [(DRAW,
        "                    resolve_target: target.resolve.as_ref(),",
        "                    resolve_target: None,")],
     [OM_CLEAR]),
    ("MS-44", "Khung có viewport cũng vẽ lớp chính 4 mẫu (phạm vi b5)", [(DRAW,
        "        if self.samples != MSAA_SAMPLES || retained || !children.is_empty() {",
        "        let _ = children;\n        if self.samples != MSAA_SAMPLES || retained {")],
     [OM_SINGLE, OM_COUNTS]),
    ("MS-45", "Khung có `R` cũng vẽ lớp chính 4 mẫu (phạm vi b5)", [(DRAW,
        "        if self.samples != MSAA_SAMPLES || retained || !children.is_empty() {",
        "        let _ = retained;\n        if self.samples != MSAA_SAMPLES || !children.is_empty() {")],
     [OM_SINGLE, OM_COUNTS]),
    ("MS-46", "Kế hoạch lùi vì lỗi ở lớp chính vẫn giữ attachment (3.4: D và 1 mẫu)", [(DRAW,
        "        let attachment = attachment.filter(|_| child.is_some());\n",
        "")],
     [OM_FALLBACK]),
    ("MS-47", "Pass lớp chính lưu attachment (`Store`) thay vì `Discard`", [(PLAN,
        "(TargetRef::Transient(id), Store::Discard, Some(output))",
        "(TargetRef::Transient(id), Store::Store, Some(output))")],
     [P_ROOT]),
    ("MS-48", "Kế hoạch bỏ đích resolve của pass lớp chính", [(PLAN,
        "(TargetRef::Transient(id), Store::Discard, Some(output))",
        "(TargetRef::Transient(id), Store::Discard, Some(output).filter(|_| false))")],
     [P_ROOT]),
    ("MS-49", "Adapter không biết cờ có tiết kiệm không (`None`) vẫn đặt `TRANSIENT`", [(TARGETS,
        "    transient_saves_memory == Some(true)\n",
        "    transient_saves_memory != Some(false)\n")],
     [T_SAVES]),
    ("MS-50", "Attachment không bao giờ mang `TRANSIENT`", [(TARGETS,
        "        if self.transient_attachments {\n",
        "        if self.transient_attachments && cfg!(any()) {\n")],
     [OM_TRANSIENT]),
    ("MS-51", "Pipeline theo số mẫu bộ vẽ xin, không theo đích của pass trong kế hoạch (I-8)", [(DRAW,
        "        let samples = target.samples;\n",
        "        let samples = self.samples;\n")],
     [OM_CLEAR]),
    ("MS-52", "Attachment cấp dưới loại `Viewport` (sai thống kê)", [(DRAW,
        "                TargetKind::MsaaAttachment,\n                &mut self.frame_pins,",
        "                TargetKind::Viewport,\n                &mut self.frame_pins,")],
     [OM_DRAWS]),
    # b3 fix1 (Codex b3 r1). The oracles of 202c7fb let MS-53, MS-54 and MS-56 survive (see the report).
    ("MS-53", "Attachment giữ cờ `TRANSIENT` của lượt trước: dùng lại ô cũ có cờ khi lượt này không xin cờ", [(DRAW,
        "        let desc = self.targets.msaa_desc(physical);\n",
        "        let desc = self.targets.msaa_desc(physical);\n"
        "        let book = self.targets.book();\n"
        "        let desc = (0..book.slot_count())\n"
        "            .filter_map(|i| book.slot(PoolSlot(i as u32)))\n"
        "            .map(|slot| slot.desc)\n"
        "            .find(|old| {\n"
        "                (old.size, old.samples) == (desc.size, desc.samples)\n"
        "                    && old.usage.contains(TargetUsage::TRANSIENT)\n"
        "            })\n"
        "            .unwrap_or(desc);\n")],
     [OM_TRANSIENT]),
    ("MS-54", "Texture của ô không nhận cờ `TRANSIENT_ATTACHMENT` dù mô tả có cờ", [(TARGETS,
        "                wgpu::TextureUsages::TRANSIENT_ATTACHMENT,\n",
        "                wgpu::TextureUsages::empty(),\n")],
     [OM_TRANSIENT]),
    ("MS-55", "Lần vẽ lại vì atlas đầy rơi về 1 mẫu", [(DRAW,
        "        let attachment = self.msaa_attachment(&children, retained, physical);\n",
        "        let attachment = if atlas_reset {\n"
        "            None\n"
        "        } else {\n"
        "            self.msaa_attachment(&children, retained, physical)\n"
        "        };\n")],
     [OM_REDRAW]),
    ("MS-56", "Lần vẽ đầu (atlas đầy giữa khung, bị bỏ) vẽ 1 mẫu, lần vẽ lại 4 mẫu", [(DRAW,
        "        if self.samples != MSAA_SAMPLES || retained || !children.is_empty() {",
        "        if self.samples != MSAA_SAMPLES || retained || !children.is_empty() || self.text.overflowed() {")],
     [OM_REDRAW]),
    ("MS-57", "Lần vẽ lại không dùng lại ô vừa rảnh mà tạo attachment mới", [(DRAW,
        "        let attachment = self.msaa_attachment(&children, retained, physical);\n",
        "        if atlas_reset {\n"
        "            self.targets.release_idle(&self.frame_pins);\n"
        "        }\n"
        "        let attachment = self.msaa_attachment(&children, retained, physical);\n")],
     [OM_REDRAW]),
]

VERDICTS = ["PASS", "KILLED", "SURVIVED", "BUILD_ERROR", "TIMEOUT", "INFRA_ERROR"]
# An assert macro invocation (in code, after stripping a `//` comment).
ASSERT_RE = re.compile(r"\b(?:debug_)?assert(?:_eq|_ne)?!\s*[(\[{]")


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
    """(path, line, [panic line + up to 3 message lines]) of the first panic of the test thread `name`, or None."""
    lines = out.splitlines()
    pat = re.compile(r"^thread '" + re.escape(name) + r"' (?:\(\d+\) )?panicked at (.+?):(\d+):\d+:")
    for i, line in enumerate(lines):
        m = pat.match(line)
        if m:
            return m.group(1).replace("\\", "/"), int(m.group(2)), lines[i:i + 4]
    return None


def source_line(path, line):
    """Line `line` (1-based) of `path` in the tree as it is NOW (patched, while the mutant is applied)."""
    try:
        return read(path).split("\n")[line - 1]
    except (OSError, IndexError):
        return ""


def classify(out, code, timed_out, name, mutated):
    """(verdict, reason) of one oracle run; see the module doc. `mutated`: the run is on a mutant."""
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
    text = source_line(path, line)
    if ASSERT_RE.search(text.split("//")[0]):
        if in_test_code(path, line):
            return "KILLED", f"assertion at {path}:{line}"
        return "INFRA_ERROR", f"assertion outside test code at {path}:{line}"
    return "INFRA_ERROR", f"panic at {path}:{line} is not an assertion: {text.strip()[:80]}"


# The test files of the oracles, each one test code from its first line to its last (a `#[cfg(test)]` module in its
# own file). A panic is test code only there: every oracle lives in one of them.
TEST_FILES = (
    f"{ENG}/src/gpu/plan/tests.rs",
    f"{ENG}/src/gpu/targets/tests.rs",
    f"{ENG}/src/gpu/format_tests.rs",
    f"{ENG}/src/gpu/pipeline_tests.rs",
    f"{ENG}/src/offscreen/msaa_tests.rs",
)
# Test binary → (file of the oracles of each module prefix). Checked against the real tree by `test_classify.py`.
ORACLE_SOURCES = {
    ("lib", P): f"{ENG}/src/gpu/plan/tests.rs",
    ("lib", T): f"{ENG}/src/gpu/targets/tests.rs",
    ("lib", F): f"{ENG}/src/gpu/format_tests.rs",
    ("lib", PT): f"{ENG}/src/gpu/pipeline_tests.rs",
    ("lib", OM): f"{ENG}/src/offscreen/msaa_tests.rs",
}


def in_test_code(path, line):
    """Line `line` of `path` is test code: `path` is one of `TEST_FILES` (the line does not matter)."""
    del line
    return path in TEST_FILES


def platform_problem(name=os.name, has_killpg=hasattr(os, "killpg")):
    """None if the kit can run here (POSIX with process groups), else why not."""
    if name != "posix" or not has_killpg:
        return f"the kit runs on POSIX only (process groups, os.killpg); this is {sys.platform}"
    return None


def run_command(cmd, timeout):
    """(output, exit code, timed out) of `cmd`, started in a new session. On timeout: SIGKILL to the whole group
    (cargo and the test binary), then drain the output for at most `DRAIN_TIMEOUT` s; if a process outside the
    group still holds the pipe, keep the output read so far and close the pipe. `MACON_REQUIRE_GPU=1`: a GPU oracle
    without an adapter fails instead of printing `SKIPPED` and passing."""
    env = dict(os.environ, MACON_REQUIRE_GPU="1")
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


def run(label, oracle, timeout, mutated):
    started = time.time()
    out, code, timed_out = run_command(test_cmd(oracle), timeout)
    verdict, reason = classify(out, code, timed_out, oracle[1], mutated)
    ran = "running 1 test" in out
    lines = [l for l in out.splitlines()
             if l.startswith("MODEL") or "panicked" in l or l.startswith("test result")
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
    """{path: (original, mutated)} after checking EVERY site in memory; raises ValueError, touching nothing."""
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
    """Ids of an `--only` value: comma-separated, empty items dropped (`--only ""` and `--only ",,,"` give `[]`,
    which `select` rejects)."""
    return [i for i in text.split(",") if i]


def select(only):
    """(mutants, base oracles) of a run: every mutant and every oracle, or (`only`: ids) those mutants and the
    oracles they predict, in kit order. Raises ValueError on an unknown id and on an empty `only` (a run of 0
    mutants and 0 oracles would print KIT_STATUS=0)."""
    if only is None:
        return MUTANTS, ALL_ORACLES
    if not only:
        raise ValueError("--only names no mutant id")
    known = {m[0] for m in MUTANTS}
    unknown = sorted(set(only) - known)
    if unknown:
        raise ValueError(f"unknown mutant ids: {', '.join(unknown)}")
    mutants = [m for m in MUTANTS if m[0] in only]
    predicted = {o for m in mutants for o in m[3]}
    return mutants, [o for o in ALL_ORACLES if o in predicted]


def main(timeout, only=None):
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
    if os.path.exists(".git"):
        print("REFUSED: .git here; run the kit from a copy of the tree (see the module doc)")
        print("KIT_STATUS=1")
        return 1
    pristine = {path: read(path) for path in {p for _, _, patches, _ in mutants for p, _, _ in patches}}
    status = 0
    if only is not None:
        print(f"=== ONLY {','.join(m[0] for m in mutants)}")
    print(f"=== BASE (timeout {timeout} s per run)")
    for oracle in oracles:
        verdict = run("BASE", oracle, timeout, mutated=False)
        if verdict != "PASS":
            print(f"BASE {verdict} {oracle[1]}")
            status = 1
    if status:
        print("KIT_STATUS=1 (base not green)")
        return 1
    table = []
    for mid, desc, patches, predicted in mutants:
        print(f"=== MUTANT {mid}: {desc}")
        try:
            files = patched(mid, patches)
        except ValueError as e:
            print(f"PATCH_ERROR {e}")
            table.append((mid, desc, [(o[1], "PATCH_ERROR") for o in predicted]))
            status = 1
            continue
        results = []
        try:
            for path, (_, text) in files.items():
                write(path, text)
            for oracle in predicted:
                verdict = run(mid, oracle, timeout, mutated=True)
                results.append((oracle[1], verdict))
                if verdict != "KILLED":
                    status = 1
        finally:
            # Every file, even if one write fails; checked just below and again against `pristine` at the end.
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
            status = 1
    print("\n=== TABLE")
    counts = {}
    for mid, desc, results in table:
        for name, verdict in results:
            counts[verdict] = counts.get(verdict, 0) + 1
            print(f"MUTANT {mid} | {desc} | {name} | {verdict}")
    print("COUNTS " + ", ".join(f"{v}={counts[v]}" for v in VERDICTS + ["PATCH_ERROR"] if v in counts))
    print(f"KIT_STATUS={status}")
    return status


def parse_log(path):
    """Blocks of a run log: {(label, test name): (exit code, ran, verdict, [detail lines])} plus KIT_STATUS. A label
    with an old id (`RENAMED`, logs before msaab1-fix1) is read as its current id."""
    blocks, status, key = {}, None, None
    head_re = re.compile(r"^--- (\S+) (\S+): exit (-?\d+), ran=(True|False), verdict=(\w+)")
    with open(path, encoding="utf-8", errors="replace") as f:
        text = f.read()
    for line in text.splitlines():
        m = head_re.match(line)
        if m:
            key = (RENAMED.get(m.group(1), m.group(1)), m.group(2))
            blocks[key] = (int(m.group(3)), m.group(4) == "True", m.group(5), [])
        elif line.startswith("    ") and key:
            blocks[key][3].append(line[4:])
        else:
            key = None
            if line.startswith("KIT_STATUS="):
                status = line
    return blocks, status


def fenced(lines, lang=""):
    return [f"```{lang}"] + [l.replace("```", "'''") for l in lines] + ["```"]


def report(path):
    """Markdown: every mutant with its exact patches, commands and the verdict recorded in the log `path`."""
    blocks, status = parse_log(path)
    counts = {}
    for (label, _), (_, _, verdict, _) in blocks.items():
        if label != "BASE":
            counts[verdict] = counts.get(verdict, 0) + 1
    out = ["Đếm theo loại (lần chạy oracle dự kiến trên đột biến): "
           + ", ".join(f"`{v}` {counts[v]}" for v in VERDICTS if v in counts) + ".", ""]
    out += ["## Bảng tóm tắt", "", "| đột biến | mô tả | oracle | kết quả |", "|---|---|---|---|"]
    for mid, desc, _, oracles in MUTANTS:
        for oracle in oracles:
            verdict = blocks.get((mid, oracle[1]), (None, False, "KHÔNG CHẠY", []))[2]
            out.append(f"| {mid} | {desc} | `{oracle[1]}` | `{verdict}` |")
    out += ["", "## Lượt nền (cây không đột biến)", ""]
    out += ["| oracle | nhị phân | exit | chạy 1 test | loại | dòng `test result` |", "|---|---|---:|---|---|---|"]
    for binary, name in ALL_ORACLES:
        code, ran, verdict, lines = blocks.get(("BASE", name), (None, False, "KHÔNG CHẠY", []))
        result = next((l for l in lines if l.startswith("test result")), "—")
        out.append(f"| `{name}` | `{binary}` | {code} | {'có' if ran else 'KHÔNG'} | `{verdict}` | `{result}` |")
    out += ["", "## Đột biến", ""]
    for mid, desc, patches, oracles in MUTANTS:
        out += [f"### {mid}: {desc}", ""]
        for path_, old, new in patches:
            out += [f"Tệp `{path_}`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):", ""]
            out += fenced([f"-{l}" for l in old.rstrip("\n").split("\n")]
                          + [f"+{l}" for l in new.rstrip("\n").split("\n")], "diff")
            out.append("")
        for oracle in oracles:
            cmd = " ".join(test_cmd(oracle))
            code, ran, verdict, lines = blocks.get((mid, oracle[1]), (None, False, "KHÔNG CHẠY", []))
            out += [f"- `{cmd}`: **{verdict}**, exit {code}, chạy 1 test: {'có' if ran else 'không'}.", ""]
            detail = [l[2:] if l.startswith("| ") else l for l in lines]
            if detail:
                out += ["  " + l for l in fenced(detail)] + [""]
    out += [f"Dòng kết luận của lượt: `{status}`."]
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    if sys.argv[1:2] == ["--report"]:
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stdout.write(report(sys.argv[2]))
        sys.exit(0)
    limit = DEFAULT_TIMEOUT
    chosen = None
    args = sys.argv[1:]
    while args:
        if args[0] == "--timeout" and len(args) > 1:
            limit = int(args[1])
        elif args[0] == "--only" and len(args) > 1:
            chosen = only_ids(args[1])
        else:
            print(f"INFRA_ERROR: unknown arguments {args}")
            print("KIT_STATUS=1")
            sys.exit(1)
        args = args[2:]
    sys.exit(main(limit, chosen))
