"""WP-RT1 mutation kit (7.4: RT1-a, extended for RT1-b), kept in the repo so the patches can be checked against the
report.

Same rules and verdicts as `changes/WP-SHADOW-mutations/run.py` (copied after its fix1; differs in the targets, the
mutants, and in having no comparison-helper `panic!` sites: every oracle fails through an assert macro). The RT1-a
oracles are CPU tests of the lib test binary (`gpu::plan::tests`, `gpu::targets::tests`). The RT1-b oracles (b8) run
on an adapter: the lib test modules `offscreen::*_tests` (software adapter) and the integration test binary
`headless` (`tests/headless.rs`). Every oracle run gets `MACON_REQUIRE_GPU=1`, so a missing adapter fails the base
run (INFRA_ERROR) instead of a silent `SKIPPED`. Oracles run one at a time (one GPU test process, CLAUDE.md).

POSIX only (home1 is Linux): a timeout kills the whole process group (`start_new_session` + `os.killpg`); the kit
checks the platform first and stops with INFRA_ERROR elsewhere. Run from the root of a COPY of the worktree (e.g.
the home1 build dir made by `remote-check.sh`), never from the worktree itself: mutants patch source files in place (restored in `finally`). The kit refuses to run in a directory
that has `.git` (a checkout or worktree). It never deletes anything: cleaning the copy is the launcher's job
(`remote-check.sh` deletes `target`, old copies are removed by its age sweep).

    python3 changes/WP-RT1-mutations/run.py > mut.log; rc=$?; cat mut.log; exit $rc
    python3 changes/WP-RT1-mutations/run.py --report mut.log   # Markdown table from the kit + a run log

1. Base: every oracle test must be PASS on the unmutated tree.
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
     `DRAIN_TIMEOUT` seconds, a process outside the group still holding the pipe does not block the kit);
   - INFRA_ERROR: anything else (test not found, SKIPPED, panic outside an assertion of test code, e.g. a
     `debug_assert!` of the engine, an `unwrap`/`expect`, an index out of bounds, unexpected exit code).

Self-test of `classify` and of every patch site and oracle name against the real tree (no cargo):
`python -m unittest discover -s changes/WP-RT1-mutations -p "test_*.py"` from the repo root.
4. Print a table; KIT_STATUS=0 only if every base run is PASS and every predicted oracle run is KILLED.

Predictions are written below BEFORE the run (the `oracles` list of each mutant). The ids M-1..M-9 and M-21..M-26
are those of `changes/WP-RT1.md` 7.4 that belong to RT1-a (M-24 is RT1-b: the host clock in `context.rs`); M-27 and
up are extra mutants of the same two files, one per rule or step that 7.4 does not list; M-43..M-50 cover the fixes
of the Codex review r1 (one per behaviour change: K12, K3 by physical slot, partial copies, the `TargetId` limit, the
pinned `R` kept by `ensure_persistent`, `TooLarge` in `acquire` and `ensure_persistent`, saturating byte sums).

RT1-b (b8): M-10..M-12, M-14..M-18, M-20 and M-24 are the RT1-b ids of 7.4; M-51..M-61 are extra mutants, one per
behaviour of b2..b7 that 7.4 does not list (the legacy timer query set of RA-12, the host clock of headless, the pin
of `R`, `scene_release_pending`, the idle policy, the three `FrameStats` fields, the repay of `R`, the pass groups,
the two fallbacks of a rejected plan). M-13 and M-19 are not in the kit (`changes/WP-RT1-mutations.md` gives the
reason: M-13 also names the golden `viewport_golden_1x`, a release-only case this kit does not run; M-19 is the E-1
`debug_assert`, which this kit classifies as INFRA_ERROR by design since KILLED needs an assertion of test code). K2
itself is M-1. fix1: M-62 and M-63 cover the idle deadline checked after every event (Codex rt1b-r2main A), M-64
the failed ledger change (Codex rt1b-r1).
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
# RT1-b (b8).
CONTEXT = f"{ENG}/src/gpu/context.rs"
DRAW = f"{ENG}/src/gpu/draw.rs"
TARGETS = f"{ENG}/src/gpu/targets.rs"
TIMER = f"{ENG}/src/gpu/timer.rs"
FRAME_TIMER = f"{ENG}/src/gpu/frame_timer.rs"
OFFSCREEN = f"{ENG}/src/offscreen.rs"
HEADLESS = f"{ENG}/src/headless.rs"

# Default per-oracle timeout (s): covers rebuilding the test binary after a patch plus the slowest oracle (the
# random models take about 2 s each on home1; the GPU oracles a few seconds on the software adapter).
DEFAULT_TIMEOUT = 1200
# After a timeout and the kill of the process group: how long (s) to drain the output before dropping the pipe.
DRAIN_TIMEOUT = 5

P = "gpu::plan::tests::"
T = "gpu::targets::tests::"
# Oracle tests: (binary, exact path). Every oracle is in the lib test binary.
P_RBW = ("lib", P + "validate_rejects_read_before_write")
P_RWS = ("lib", P + "validate_rejects_read_write_same")
P_LOAD = ("lib", P + "validate_rejects_load_without_content")
P_SURF = ("lib", P + "validate_rejects_surface_reads")
P_RESOLVE = ("lib", P + "validate_checks_resolve_targets")
P_ATTACH = ("lib", P + "validate_rejects_draws_into_non_attachments")
P_COPY = ("lib", P + "validate_checks_copies")
P_SAMPLED = ("lib", P + "validate_rejects_reads_without_sampled_usage")
P_UNUSED = ("lib", P + "validate_rejects_unused_transients")
P_DEAD = ("lib", P + "validate_rejects_dead_targets")
P_UNKNOWN = ("lib", P + "validate_rejects_unknown_target")
P_PC = ("lib", P + "partial_and_cached_plans_need_a_valid_scene")
P_SPAN = ("lib", P + "viewport_passes_precede_the_root_and_live_until_it")
P_ARB = ("lib", P + "arbitrary_plans_match_the_reference_checker")
P_SCENE = ("lib", P + "scene_plans_are_valid_exactly_when_their_inputs_are")
P_BREAK = ("lib", P + "broken_scene_plans_are_rejected_with_the_right_rule")
P_TWO = ("lib", P + "two_ids_on_one_slot_are_rejected")
P_PARTIAL = ("lib", P + "partial_copy_into_a_new_target_leaves_it_unwritten")
P_IDS = ("lib", P + "declare_stops_at_the_last_target_id")
T_KEY = ("lib", T + "acquire_matches_the_full_key")
T_ORDER = ("lib", T + "acquire_prefers_the_least_idle_then_the_lowest_slot")
T_LENT = ("lib", T + "persistent_is_never_lent")
T_TABLE = ("lib", T + "table_c_matches_the_plan_in_the_model_and_the_book")
T_AGES = ("lib", T + "s3_unused_slot_ages_keeps_since_and_drops_after_n_idle")
T_EXPIRE = ("lib", T + "idle_entries_expire_after_t_idle")
T_FIRST = ("lib", T + "t_idle_first_drops_at_frame_two")
T_PINS = ("lib", T + "release_idle_never_frees_pinned_slots")
T_TWO = ("lib", T + "t_idle_two_ages_drops_only_the_older")
T_REUSE = ("lib", T + "t_idle_reuse_keeps_a_slot_used_for_five_seconds")
T_NOCLOCK = ("lib", T + "t_no_clock_reads_nothing_without_transient_slots")
T_S0END = ("lib", T + "s0_end_frame_does_not_read_the_clock")
T_S0FIT = ("lib", T + "s0_fit_to_quota_does_not_read_the_clock")
T_DEBT = ("lib", T + "s2_end_frame_measures_debt_then_settles")
T_RESERVE = ("lib", T + "s1_end_frame_reserves_or_drops")
T_TRIM = ("lib", T + "s3_trim_drops_most_idle_then_highest_slot")
T_FIT = ("lib", T + "s3_fit_to_quota_drops_expired_slots_without_aging_the_rest")
T_DEFER = ("lib", T + "s4_drop_persistent_is_deferred_while_pinned")
T_SCENE_DEBT = ("lib", T + "pinned_over_quota_adds_the_scene_part_only_when_pinned")
T_RANDOM = ("lib", T + "random_pool_operations_match_the_model")
T_LIFE = ("lib", T + "frame_lifecycle_matches_the_model")
T_PINNED = ("lib", T + "s4_pinned_scene_keeps_its_slot_when_the_desc_changes")
T_HUGE = ("lib", T + "unrepresentable_descs_are_refused")
T_SAT = ("lib", T + "byte_sums_of_two_large_slots_saturate")
T_DEADLINE = ("lib", T + "idle_deadline_is_the_earliest_expiry_of_an_idle_slot")

# RT1-b oracles (b8): GPU tests (software adapter) of the lib test binary and of `tests/headless.rs`.
SUB = "offscreen::submit_tests::"
PLT = "offscreen::plan_tests::"
SPT = "offscreen::scene_pool_tests::"
RTT = "offscreen::retained_tests::"
IDT = "offscreen::idle_tests::"
STT = "offscreen::stats_tests::"
G_SUBMITS = ("lib", SUB + "offscreen_submits_by_viewport_count_and_level")
G_PROFILER = ("lib", SUB + "profiler_timer_samples_the_attempt_in_one_submit")
G_LEGACY = ("lib", SUB + "legacy_timer_times_every_pass_from_the_first_frame")
G_GROUPS = ("lib", SUB + "profiler_timer_splits_the_sample_by_pass_group")
G_T2 = ("lib", SUB + "a_discarded_draw_leaves_no_timestamp_pairs")
G_DEFERRED = ("lib", PLT + "viewport_instances_stay_counted_until_the_frame_is_submitted")
G_SKIP_VIEWPORT = ("lib", PLT + "a_rejected_viewport_pass_is_skipped_and_counted")
G_SKIP_ROOT = ("lib", PLT + "a_rejected_root_pass_falls_back_to_direct")
G_ONCE = ("lib", SPT + "scene_target_is_a_pool_slot_counted_once")
G_PINNED = ("lib", SPT + "scene_target_is_pinned_while_the_frame_uses_it")
G_PENDING = ("lib", SPT + "a_pinned_scene_release_waits_for_the_frame_end")
G_ATTACH = ("lib", SPT + "a_failed_ledger_change_leaves_every_ledger_and_can_be_retried")
G_LEDGER = ("lib", RTT + "retained_target_bytes_are_exact_in_the_ledger")
G_TABLE = ("lib", IDT + "table_c_on_the_gpu_matches_the_model")
G_T_IDLE = ("lib", IDT + "an_idle_target_older_than_t_idle_is_released_at_the_next_frame")
G_FIELDS = ("lib", STT + "frame_stats_count_created_targets_and_the_transient_peak")
G_DEBT = ("lib", STT + "pinned_debt_is_reported_and_repaid_before_the_next_frame")
H_IDLE = ("headless", "virtual_time_releases_an_idle_viewport_texture_after_t_idle")
H_EVENT = ("headless", "an_event_without_a_frame_releases_an_idle_viewport_texture_after_t_idle")

ALL_ORACLES = [P_RBW, P_RWS, P_LOAD, P_SURF, P_RESOLVE, P_ATTACH, P_COPY, P_SAMPLED, P_UNUSED, P_DEAD, P_UNKNOWN, P_PC,
               P_SPAN, P_ARB, P_SCENE, P_BREAK, T_KEY, T_ORDER, T_LENT, T_TABLE, T_AGES, T_EXPIRE, T_FIRST, T_PINS,
               T_TWO, T_REUSE, T_NOCLOCK, T_S0END, T_S0FIT, T_DEBT, T_RESERVE, T_TRIM, T_FIT, T_DEFER, T_SCENE_DEBT,
               T_RANDOM, T_LIFE, P_TWO, P_PARTIAL, P_IDS, T_PINNED, T_HUGE, T_SAT,
               G_SUBMITS, G_PROFILER, G_LEGACY, G_GROUPS, G_T2, G_DEFERRED, G_SKIP_VIEWPORT, G_SKIP_ROOT, G_ONCE,
               G_PINNED, G_PENDING, G_LEDGER, G_TABLE, G_T_IDLE, G_FIELDS, G_DEBT, H_IDLE,
               T_DEADLINE, H_EVENT, G_ATTACH]

# (id, description, [(file, old, new)], predicted oracles)
MUTANTS = [
    ("M-1", "K2 tắt: đọc target chưa có nội dung", [(PLAN,
        "            if pass.sources().any(|r| !content.has(r)) {",
        "            if false {")],
     [P_RBW, P_ARB]),
    ("M-2", "K3 tắt: pass đọc chính target nó ghi", [(PLAN,
        "                .any(|r| r == writes || Some(r) == resolves)",
        "                .any(|_| false)")],
     [P_RWS, P_BREAK]),
    ("M-3", "K4 tắt: Load khi chưa có nội dung", [(PLAN,
        "            if is_draw && pass.load == Load::Load && !content.has(pass.target) {",
        "            if false {")],
     [P_LOAD, P_PC]),
    ("M-4", "khoảng sống: dùng cuối = dùng đầu", [(PLAN,
        "                    last[id] = i;",
        "                    last[id] = first[id];")],
     [P_SPAN, P_SCENE]),
    ("M-5", "khoá tái dùng chỉ so cỡ (hành vi cũ)", [(BOOK,
        "                if slot.desc != desc {",
        "                if slot.desc.size != desc.size {")],
     [T_KEY, T_RANDOM]),
    ("M-6", "ô bền là ứng viên của acquire", [(BOOK,
        "                    SlotState::InUse { .. } | SlotState::Persistent(_) => None,",
        "                    SlotState::InUse { .. } => None,\n"
        "                    SlotState::Persistent(_) => Some((0, i)),")],
     [T_LENT, T_RANDOM]),
    ("M-7", "N_IDLE: idle > n_idle thành >=", [(BOOK,
        "            if idle > self.policy.n_idle || age >= self.policy.t_idle {",
        "            if idle >= self.policy.n_idle || age >= self.policy.t_idle {")],
     [T_TABLE, T_AGES]),
    ("M-8", "T_IDLE ở end_frame: tuổi không bao giờ hết hạn", [(BOOK,
        "            if idle > self.policy.n_idle || age >= self.policy.t_idle {",
        "            if idle > self.policy.n_idle || false {")],
     [T_EXPIRE, T_FIRST]),
    ("M-9", "release_idle bỏ kiểm pin", [(BOOK,
        "            if transient && !pins.contains(PoolSlot::at(i)) {",
        "            if transient {")],
     [T_PINS, T_RANDOM]),
    ("M-21", "tuổi tính từ mốc chung của pool (t của end_frame trước) thay since", [
        (BOOK,
         "    /// Giữa `begin_frame` và `end_frame`.\n    in_frame: bool,\n}",
         "    /// Giữa `begin_frame` và `end_frame`.\n    in_frame: bool,\n    mark: Option<Instant>,\n}"),
        (BOOK,
         "            in_frame: false,\n        }",
         "            in_frame: false,\n            mark: None,\n        }"),
        (BOOK,
         "            let age = t.saturating_duration_since(since);",
         "            let age = t.saturating_duration_since(self.mark.unwrap_or(since));"),
        (BOOK,
         "            self.trim(&FramePins::EMPTY);\n",
         "            self.trim(&FramePins::EMPTY);\n            self.mark = Some(t);\n")],
     [T_TWO, T_RANDOM]),
    ("M-22", "since = lúc pool chạm ô lần cuối (bước 1 đặt lại since = t)", [(BOOK,
        "            let age = t.saturating_duration_since(since);",
        "            let since = t;\n            let age = t.saturating_duration_since(since);")],
     [T_FIRST, T_RANDOM]),
    ("M-23", "không đặt lại since khi chuyển rảnh lần sau (trường ẩn trong ô)", [
        (BOOK,
         "    pub(crate) state: SlotState,\n}",
         "    pub(crate) state: SlotState,\n    pub(crate) kept: Option<Instant>,\n}"),
        (BOOK,
         "            serial: 0,\n            state,\n        }",
         "            serial: 0,\n            state,\n            kept: None,\n        }"),
        (BOOK,
         "            slot.state = SlotState::InUse { reserved };",
         "            if let SlotState::Idle { since, .. } = slot.state {\n"
         "                slot.kept = Some(since);\n"
         "            }\n"
         "            slot.state = SlotState::InUse { reserved };"),
        (BOOK,
         "                            since: t,",
         "                            since: slot.kept.unwrap_or(t),")],
     [T_REUSE, T_RANDOM]),
    ("M-25", "bước 2 (InUse → Idle) chạy trước bước 1 (tính tuổi)", [(BOOK,
        "            self.age_idle(t);\n            self.retire_in_use(t);",
        "            self.retire_in_use(t);\n            self.age_idle(t);")],
     [T_TABLE, T_RANDOM]),
    ("M-26", "end_frame đọc đồng hồ cả khi không có ô tạm", [(BOOK,
        "        if self.has_transient() {",
        "        if true {")],
     [T_NOCLOCK, T_S0END]),
    ("M-27", "K5 tắt: đọc Surface", [(PLAN,
        "            if pass.sources().any(|r| r == TargetRef::Surface) {",
        "            if false {")],
     [P_SURF, P_BREAK]),
    ("M-28", "K6 tắt: resolve sai vẫn qua", [(PLAN,
        "                    return fail(PlanErrorKind::ResolveMismatch);",
        "                    let _ = ok;")],
     [P_RESOLVE, P_BREAK]),
    ("M-29", "K7 tắt: vẽ vào target không phải attachment", [(PLAN,
        "                return fail(PlanErrorKind::AttachmentMismatch);",
        "                let _ = is_draw;")],
     [P_ATTACH, P_ARB]),
    ("M-30", "K8 tắt: chép sai usage/vùng", [(PLAN,
        "                    return fail(PlanErrorKind::CopyMismatch);",
        "                    let _ = ok;")],
     [P_COPY, P_BREAK]),
    ("M-31", "K9 tắt: lấy mẫu target thiếu SAMPLED", [(PLAN,
        "                return fail(PlanErrorKind::NotSampled);",
        "                let _ = is_draw;")],
     [P_SAMPLED, P_ARB]),
    ("M-32", "K10 chỉ đòi được ghi, không đòi được đọc", [(PLAN,
        # WP-MSAA b1: K10 nay tách theo số mẫu; cùng nghĩa ở nhánh 1 mẫu.
        "                !written[id] || !read[id]",
        "                !written[id]")],
     [P_UNUSED, P_ARB]),
    ("M-33", "K11 bỏ kiểm pin của ô", [(PLAN,
        "                env.pool.lent(decl.slot) == Some(decl.desc) && env.pins.contains(decl.slot)",
        "                env.pool.lent(decl.slot) == Some(decl.desc)")],
     [P_DEAD, P_BREAK]),
    ("M-34", "K1 tắt: id chưa khai rơi xuống K11", [(PLAN,
        "                return fail(PlanErrorKind::UnknownTarget);",
        "                let _ = n;")],
     [P_UNKNOWN, P_ARB]),
    ("M-35", "nợ pool tính cả phần trả được bằng ô rảnh (bỏ trừ hạn mức)", [(BOOK,
        "        pinned.saturating_sub(quota)",
        "        let _ = quota;\n        pinned")],
     [T_DEBT, T_RANDOM]),
    ("M-36", "bước 2 giữ ô mà không đặt trước ở sổ", [(BOOK,
        "                (Some(memory), false) => memory.try_reserve(slot.desc.bytes()).then_some(true),",
        "                (Some(_), false) => Some(true),")],
     [T_RESERVE]),
    ("M-37", "thứ tự cắt hạn mức đảo (idle nhỏ, chỉ số nhỏ trước)", [(BOOK,
        "                .max();",
        "                .min();")],
     [T_TRIM, T_RANDOM]),
    ("M-38", "acquire chọn idle lớn nhất, chỉ số lớn nhất", [(BOOK,
        "            .min();",
        "            .max();")],
     [T_ORDER, T_RANDOM]),
    ("M-39", "fit_to_quota đọc đồng hồ cả khi không có ô Idle", [(BOOK,
        "        if has_idle {",
        "        if true {")],
     [T_S0FIT, T_RANDOM]),
    ("M-40", "drop_persistent bỏ qua pin của R", [(BOOK,
        "\n        if owner_pinned(owner, pins) {\n            return DropOutcome::Deferred;",
        "\n        if false {\n            return DropOutcome::Deferred;")],
     [T_DEFER, T_RANDOM]),
    ("M-41", "pinned_over_quota cộng phần R cả khi R không bị pin", [(BOOK,
        "    let scene = if scene_pinned {",
        "    let scene = if true {")],
     [T_SCENE_DEBT, T_LIFE]),
    ("M-42", "fit_to_quota không thả ô quá T_IDLE", [(BOOK,
        "                    }) => t.saturating_duration_since(since) >= self.policy.t_idle,",
        "                    }) => false,")],
     [T_FIT, T_RANDOM]),
    ("M-43", "K12 tắt: declare nhận ô đã khai cho id khác", [(PLAN,
        "        if self.transients.iter().any(|decl| decl.slot == slot) {",
        "        if false {")],
     [P_TWO, P_ARB, P_BREAK]),
    ("M-44", "K3 so theo id thay vì ô vật lý (hành vi trước review r1)", [(PLAN,
        "                    .map_or(PoolSlot(u32::MAX), |decl| decl.slot),",
        "                    .map_or(PoolSlot(u32::MAX), |_| PoolSlot(u32::from(id.0))),")],
     [P_TWO, P_ARB, P_BREAK]),
    ("M-45", "Copy vùng con đánh dấu cả đích có nội dung (hành vi trước review r1)", [(PLAN,
        "                    rect == PixelRect::full(target.size) || content.has(pass.target)",
        "                    true")],
     [P_PARTIAL, P_ARB]),
    ("M-46", "declare hết TargetId vẫn nhận (id bão hoà, hành vi trước review r1)", [(PLAN,
        "        let Ok(index) = u16::try_from(self.transients.len()) else {",
        "        let Ok(index) = u16::try_from(self.transients.len().min(65_535)) else {")],
     [P_IDS]),
    ("M-47", "ensure_persistent thay R đang bị pin (hành vi trước review r1)", [(BOOK,
        "            if owner_pinned(owner, pins) {\n                return Ok(Ensured::Deferred {",
        "            if false {\n                return Ok(Ensured::Deferred {")],
     [T_PINNED, T_RANDOM]),
    ("M-48", "acquire nhận mô tả tràn u64", [(BOOK,
        "        debug_assert!(self.in_frame, \"acquire chỉ gọi trong khung\");\n"
        "        if desc.checked_bytes().is_none() {",
        "        debug_assert!(self.in_frame, \"acquire chỉ gọi trong khung\");\n"
        "        if false {")],
     [T_HUGE, T_RANDOM]),
    ("M-49", "ensure_persistent nhận mô tả tràn u64", [(BOOK,
        "    ) -> Result<Ensured, TooLarge> {\n        if desc.checked_bytes().is_none() {",
        "    ) -> Result<Ensured, TooLarge> {\n        if false {")],
     [T_HUGE, T_RANDOM]),
    ("M-50", "tổng byte của sổ cuộn khi tràn (như .sum() bản release)", [(BOOK,
        "    bytes.fold(0, u64::saturating_add)",
        "    bytes.fold(0, u64::wrapping_add)")],
     [T_SAT]),
    # RT1-b (b8): một đột biến cho mỗi hành vi của b2..b7; oracle là test GPU (adapter phần mềm).
    ("M-10", "pass viewport submit riêng sau khi encode (hành vi trước b3)", [(DRAW,
        "                        pass.group,\n"
        "                        built,\n"
        "                        viewports,\n"
        "                    );\n",
        "                        pass.group,\n"
        "                        built,\n"
        "                        viewports,\n"
        "                    );\n"
        "                    if pass.group == PassGroup::Viewport {\n"
        "                        let done = std::mem::replace(\n"
        "                            &mut encoder,\n"
        "                            self.core\n"
        "                                .device\n"
        "                                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default()),\n"
        "                        );\n"
        "                        self.work.submits += 1;\n"
        "                        self.core.queue.submit([done.finish()]);\n"
        "                    }\n")],
     [G_SUBMITS]),
    ("M-11", "chép ảnh về bằng encoder và submit riêng sau submit của khung (hành vi trước b3)", [
        (CONTEXT,
         "    pub(super) work: FrameWork,",
         "    pub(crate) work: FrameWork,"),
        (OFFSCREEN,
         "        self.gpu.encode_in_frame(|_, encoder| {\n"
         "            encoder.copy_texture_to_buffer(",
         "        self.gpu.submit_frame(now);\n"
         "        self.gpu.work.submits += 1;\n"
         "        let mut own = self\n"
         "            .gpu\n"
         "            .core\n"
         "            .device\n"
         "            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());\n"
         "        (|encoder: &mut wgpu::CommandEncoder| {\n"
         "            encoder.copy_texture_to_buffer("),
        (OFFSCREEN,
         "        });\n        self.gpu.submit_frame(now);\n\n        let (sender, receiver)",
         "        })(&mut own);\n        self.gpu.core.queue.submit([own.finish()]);\n\n        let (sender, receiver)")],
     [G_SUBMITS, G_PROFILER]),
    ("M-12", "resolve timestamp của profiler vào encoder riêng, submit riêng sau khung", [(CONTEXT,
        "        if let (Some(resolved), Some(timer)) = (&resolved, &self.frame_timer) {\n"
        "            timer.encode_resolve(resolved, &mut encoder);\n"
        "        }\n"
        "        if let Some(timer) = &mut self.timer {\n"
        "            timer.resolve(&mut encoder);\n"
        "        }\n"
        "        self.work.submits = self.work.submits.saturating_add(1);\n"
        "        self.core.queue.submit([encoder.finish()]);\n",
        "        if let Some(timer) = &mut self.timer {\n"
        "            timer.resolve(&mut encoder);\n"
        "        }\n"
        "        self.work.submits = self.work.submits.saturating_add(1);\n"
        "        self.core.queue.submit([encoder.finish()]);\n"
        "        if let (Some(resolved), Some(timer)) = (&resolved, &self.frame_timer) {\n"
        "            let mut own = self\n"
        "                .core\n"
        "                .device\n"
        "                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());\n"
        "            timer.encode_resolve(resolved, &mut own);\n"
        "            self.work.submits = self.work.submits.saturating_add(1);\n"
        "            self.core.queue.submit([own.finish()]);\n"
        "        }\n")],
     [G_SUBMITS, G_PROFILER]),
    ("M-14", "bỏ cộng byte instance của viewport đã dựng vào pending_instance (3.5)", [(DRAW,
        "                    self.acct.pending_instance += content.used();\n",
        "")],
     [G_DEFERRED]),
    ("M-15", "discard_frame không quay vòng timestamp của profiler về mốc", [(CONTEXT,
        "            frame_timer.rewind(mark);",
        "            let _ = (mark, frame_timer);")],
     [G_T2]),
    ("M-16", "timer cũ: mọi pass dùng cặp 0/1 (hành vi cũ)", [(TIMER,
        "            self.used += 1;\n            self.used - 1",
        "            self.used = 1;\n            0")],
     [G_LEGACY]),
    ("M-17", "gpu_bytes_held cộng R thêm một lần", [(CONTEXT,
        "    pub(super) fn gpu_bytes_held(&self) -> u64 {\n"
        "        self.fixed_bytes()\n"
        "            .saturating_add(self.targets.bytes())\n",
        "    pub(super) fn gpu_bytes_held(&self) -> u64 {\n"
        "        self.fixed_bytes()\n"
        "            .saturating_add(self.targets.bytes())\n"
        "            .saturating_add(self.targets.scene_bytes())\n")],
     [G_ONCE, G_LEDGER]),
    ("M-18", "thả R không thả ô Scene của pool (drop_persistent không được gọi)", [(TARGETS,
        "        match self.book.drop_persistent(TargetOwner::Scene, pins) {",
        "        let _ = pins;\n        match DropOutcome::Absent {")],
     [G_DEBT]),
    ("M-20", "pinned_over_quota_bytes luôn 0", [(CONTEXT,
        "        self.work.pinned_over_quota_bytes = self.work.pinned_over_quota_bytes.max(debt);",
        "        let _ = debt;")],
     [G_DEBT]),
    ("M-24", "pool đọc Instant::now thay nguồn thời gian của host ở cuối khung", [(CONTEXT,
        "        let end = self.targets.end_frame(now, pins);",
        "        let _ = now;\n        let end = self.targets.end_frame(Instant::now, pins);")],
     [G_T_IDLE, H_IDLE]),
    ("M-51", "timer cũ không lớn query set theo số pass của kế hoạch (RA-12)", [(CONTEXT,
        "            timer.reserve(&self.core.device, passes);",
        "            let _ = (timer, passes);")],
     [G_LEGACY]),
    ("M-52", "headless đưa đồng hồ thật thay thời gian ảo cho pool (hai chỗ)", [
        (HEADLESS,
         "            &|| pacer.now(),\n",
         "            &Instant::now,\n"),
        (HEADLESS,
         "            renderer.fit_memory(|| pacer.now());",
         "            renderer.fit_memory(Instant::now);")],
     [H_IDLE]),
    ("M-53", "khung F không pin R", [(DRAW,
        "            self.frame_pins.pin_scene();",
        "            let _ = &self.frame_pins;")],
     [G_PINNED]),
    ("M-54", "end_frame bỏ qua yêu cầu thả R đã hoãn", [(TARGETS,
        "        if std::mem::take(&mut self.scene_release_pending) {",
        "        if false {")],
     [G_PENDING]),
    ("M-55", "pool dùng chính sách cũ thay N_IDLE = 2, T_IDLE = 1 s", [(TARGETS,
        "            book: PoolBook::new(IdlePolicy::ADR),",
        "            book: PoolBook::new(IdlePolicy::LEGACY),")],
     [G_TABLE, G_T_IDLE]),
    ("M-56", "FrameStats::targets_created luôn 0", [(CONTEXT,
        "        work.targets_created = self.targets.created().saturating_sub(self.targets_mark);",
        "        work.targets_created = 0;")],
     [G_FIELDS]),
    ("M-57", "transient_peak_bytes không được ghi", [(CONTEXT,
        "        self.work.transient_peak_bytes = self.work.transient_peak_bytes.max(peak);",
        "        let _ = peak;")],
     [G_FIELDS]),
    ("M-58", "finish_scene không trả nợ hạn mức của R", [(CONTEXT,
        "        retained.end_attempt(scope_error, pool);\n"
        "        let (retained, pool) = self.scene_pool();\n"
        "        retained.fit_to_quota(pool);\n",
        "        retained.end_attempt(scope_error, pool);\n")],
     [G_DEBT]),
    ("M-59", "vòng profiler không ghi nhóm của pass", [(FRAME_TIMER,
        "                set.groups[*used as usize] = group;",
        "                let _ = group;")],
     [G_GROUPS]),
    ("M-60", "kế hoạch bị từ chối ở viewport: không bỏ nhóm của viewport đó", [(DRAW,
        "                skipped[child] = true;\n",
        "")],
     [G_SKIP_VIEWPORT]),
    ("M-61", "kế hoạch bị từ chối ở lớp chính: không rơi về D", [(DRAW,
        "            None => decision = Decision::direct(DirectReason::Disabled),",
        "            None => {}")],
     [G_SKIP_ROOT]),
    # fix1 (Codex rt1b-r2main A): texture rảnh quá T_IDLE được thả ở sự kiện kế tiếp, không chỉ ở khung.
    ("M-62", "điểm kiểm sau sự kiện bỏ kiểm hạn tuổi (chỉ cắt khi vượt hạn mức)", [(OFFSCREEN,
        "        if expired || self.gpu.memory_over_quota() {",
        "        let _ = expired;\n        if self.gpu.memory_over_quota() {")],
     [H_EVENT]),
    ("M-63", "end_frame không tính lại mốc hết tuổi lưu sẵn", [(BOOK,
        "        self.refresh_idle_deadline();\n"
        "        self.report();\n"
        "        FrameEnd { debt }",
        "        self.report();\n"
        "        FrameEnd { debt }")],
     [T_DEADLINE, T_RANDOM, H_EVENT]),
    # fix1 (Codex rt1b-r1 C): đổi sổ lỗi sau khi đã bỏ R thì pool và R rời mọi sổ.
    ("M-64", "attach_memory lỗi để R ở sổ cũ, pool không sổ (hành vi trước fix1)", [(CONTEXT,
        "        if attached.is_err() {",
        "        if false {")],
     [G_ATTACH]),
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
# own file, or an integration test file). A panic is test code only there: every oracle lives in one of them, and an
# assertion after the closing brace of an inline `mod tests` must not count as a test assertion.
TEST_FILES = (
    f"{ENG}/src/gpu/plan/tests.rs",
    f"{ENG}/src/gpu/targets/tests.rs",
    # RT1-b (b8).
    f"{ENG}/src/offscreen/submit_tests.rs",
    f"{ENG}/src/offscreen/plan_tests.rs",
    f"{ENG}/src/offscreen/scene_pool_tests.rs",
    f"{ENG}/src/offscreen/retained_tests.rs",
    f"{ENG}/src/offscreen/idle_tests.rs",
    f"{ENG}/src/offscreen/stats_tests.rs",
    f"{ENG}/tests/headless.rs",
)
# Test binary → (file of the oracles of each module prefix). Checked against the real tree by `test_classify.py`.
ORACLE_SOURCES = {
    ("lib", "gpu::plan::tests::"): f"{ENG}/src/gpu/plan/tests.rs",
    ("lib", "gpu::targets::tests::"): f"{ENG}/src/gpu/targets/tests.rs",
    ("lib", SUB): f"{ENG}/src/offscreen/submit_tests.rs",
    ("lib", PLT): f"{ENG}/src/offscreen/plan_tests.rs",
    ("lib", SPT): f"{ENG}/src/offscreen/scene_pool_tests.rs",
    ("lib", RTT): f"{ENG}/src/offscreen/retained_tests.rs",
    ("lib", IDT): f"{ENG}/src/offscreen/idle_tests.rs",
    ("lib", STT): f"{ENG}/src/offscreen/stats_tests.rs",
    ("headless", ""): f"{ENG}/tests/headless.rs",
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


def main(timeout):
    problem = platform_problem()
    if problem:
        print(f"INFRA_ERROR: {problem}")
        print("KIT_STATUS=1")
        return 1
    sys.stdout.reconfigure(line_buffering=True)
    if os.path.exists(".git"):
        print("REFUSED: .git here; run the kit from a copy of the tree (see the module doc)")
        print("KIT_STATUS=1")
        return 1
    pristine = {path: read(path) for path in {p for _, _, patches, _ in MUTANTS for p, _, _ in patches}}
    status = 0
    print(f"=== BASE (timeout {timeout} s per run)")
    for oracle in ALL_ORACLES:
        verdict = run("BASE", oracle, timeout, mutated=False)
        if verdict != "PASS":
            print(f"BASE {verdict} {oracle[1]}")
            status = 1
    if status:
        print("KIT_STATUS=1 (base not green)")
        return 1
    table = []
    for mid, desc, patches, oracles in MUTANTS:
        print(f"=== MUTANT {mid}: {desc}")
        try:
            files = patched(mid, patches)
        except ValueError as e:
            print(f"PATCH_ERROR {e}")
            table.append((mid, desc, [(o[1], "PATCH_ERROR") for o in oracles]))
            status = 1
            continue
        results = []
        try:
            for path, (_, text) in files.items():
                write(path, text)
            for oracle in oracles:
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
    """Blocks of a run log: {(label, test name): (exit code, ran, verdict, [detail lines])} plus KIT_STATUS."""
    blocks, status, key = {}, None, None
    head_re = re.compile(r"^--- (\S+) (\S+): exit (-?\d+), ran=(True|False), verdict=(\w+)")
    for line in open(path, encoding="utf-8", errors="replace").read().splitlines():
        m = head_re.match(line)
        if m:
            key = (m.group(1), m.group(2))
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
    if sys.argv[1:2] == ["--timeout"]:
        limit = int(sys.argv[2])
    sys.exit(main(limit))
