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
b3 fix1 adds the redraw test of that file (MS-55 to MS-57). b4 adds the CPU model of `gpu::samples::tests`, the CPU tests
of `gpu::admit::attachment_tests`, the GPU tests of `offscreen::msaa_budget_tests` and one more of `gpu::format_tests`.
b6 adds the first oracles outside the lib test binary: `tests/offscreen/msaa.rs` (GPU, public API),
`tests/api_hygiene.rs` (CPU) and, for MS-129, one test of each image suite that now also runs at `X4`. b6 fix1 adds two
CPU tests of `tests/clip.rs` and drops `MACON_UPDATE_GOLDEN` from the environment of every oracle (`run_command`).
b7 adds `gpu::window_msaa_tests` (the window path without a window: `window_gpu`, `settle_frame`, the `PostMultiplied`
staging target; GPU tests on the software adapter, one CPU test) and two tests of `tests/api_hygiene.rs`; MS-20 of 6.4
is reached there. b7 fix1 adds one CPU test of that file that reads `platform/mod.rs` (MS-144). b8 adds the GPU random
suite `offscreen::msaa_random_tests` (2,000 cases `Off` vs `X4`), the CPU edge reference of `graphics::golden_cpu` (its
three CPU tests) and two tests of `gpu::msaa_probe_tests` (the constants of `scissor_probe.rs` against that reference,
CPU; random edges at 4 samples against it, GPU); two b8 mutants patch the random suite itself (its leak zone). b8 fix1
adds three CPU oracles (a half plane along a side of the square; the leak zone; the leak exception of the suite) and
`LEAK_ONLY`: a run of the random suite on a mutant of its leak zone applies only where the base run saw the known leak.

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
   - NOT_APPLICABLE (b8 fix1): not run; a pair of `LEAK_ONLY` whose base run saw a clean adapter (`applicability`).
4. Print a table; KIT_STATUS=0 only if every base run is PASS and every predicted oracle run is KILLED or
   NOT_APPLICABLE.

Self-test of `classify` and of every patch site and oracle name against the real tree (no cargo):
`python -m unittest discover -s changes/WP-MSAA-mutations -p "test_*.py"` from the repo root.

Predictions are written below BEFORE the run (the `oracles` list of each mutant). Ids MS-1..MS-8 and MS-21 are those
of `changes/WP-MSAA.md` 6.4 that b1 can check (MS-21 at b1: the target byte count of the book and of the viewport
admission; its GPU oracle of 6.4, `wide_format_attachment_respects_the_hard_budget`, comes with b4); MS-18 is the one
of 6.4 that b2 can check. b4 can check MS-9, MS-10, MS-11, MS-12, MS-13, MS-15, MS-22,
MS-23 and MS-25; b5 can check MS-14, MS-16, MS-17, MS-24 and MS-26; b6 can check MS-19. The other ids are extra
mutants, one per behaviour that 6.4 does not list, numbered after every id used so far by 6.4 and the kit (b1:
MS-27..MS-36; b2: MS-37 and up; b4: MS-58 and up; b4 fix1: MS-81 and up; b5: MS-90 and up; b5 fix1: MS-107 and up; b6: MS-106, kept for it by 6.4, and MS-112 and up; b6 fix1: MS-130 and up; b7: MS-134 and up; b7 fix1: MS-144; b8: MS-145 and up; b8 fix1: MS-155 and up); an id names ONE mutant (checked against the 6.4 table by
`test_classify.py`). MS-20 belongs to b7. Ids of mutants that no longer make sense
are in `RETIRED` and never come back.
Until msaab1-fix1 the kit named three extra mutants MS-24, MS-25, MS-26, ids that 6.4 now uses for other mutants;
they are MS-33, MS-34, MS-35 (`RENAMED`; `--report` maps the old ids of a saved log). b4 reaches MS-25 of 6.4, so every
log since b4 carries the line `KIT_IDS=6.4` and its ids are read as they are.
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
SAMPLES = f"{ENG}/src/gpu/samples.rs"
ADMIT = f"{ENG}/src/gpu/admit.rs"
TEXT = f"{ENG}/src/gpu/text_render.rs"
RESOURCE = f"{ENG}/src/resource/mod.rs"
PROFILE = f"{ENG}/src/profile.rs"
MSAA = f"{ENG}/src/graphics/msaa.rs"
OFFSCREEN = f"{ENG}/src/offscreen.rs"
HEADLESS = f"{ENG}/src/headless.rs"
SURFACE = f"{ENG}/src/gpu/surface.rs"
UNPREMULTIPLY = f"{ENG}/src/gpu/unpremultiply.rs"
EVENT = f"{ENG}/src/runtime/event.rs"
PLATFORM = f"{ENG}/src/platform/mod.rs"
RETAINED = f"{ENG}/src/gpu/retained.rs"
GOLDEN_CPU = f"{ENG}/src/graphics/golden_cpu.rs"
RANDOM_SUITE = f"{ENG}/src/offscreen/msaa_random_tests.rs"
CLIP = f"{ENG}/tests/clip.rs"
COMMON = f"{ENG}/tests/common/mod.rs"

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
OB = "offscreen::msaa_budget_tests::"
S = "gpu::samples::tests::"
A = "gpu::admit::attachment_tests::"
SC = "offscreen::msaa_scene_tests::"
R = "gpu::retained::tests::"
M = "msaa::"
W = "gpu::window_msaa_tests::"
RS = "offscreen::msaa_random_tests::"
IB = "offscreen::idle_budget_tests::"
GC = "graphics::golden_cpu::"
MP = "gpu::msaa_probe_tests::"
# Oracle tests: (binary, exact path): the lib test binary (`lib`), or since b6 an integration test file of `tests/`,
# for what only the public API shows.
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
OM_FALLBACK = ("lib", OM + "x4_rejected_root_falls_back_to_one_sample")
OM_CHILD = ("lib", OM + "x4_rejected_viewport_keeps_the_other_passes")
OM_TRANSIENT = ("lib", OM + "x4_attachment_is_transient_only_when_it_saves_memory")
OM_REDRAW = ("lib", OM + "x4_redraw_after_a_full_atlas_reuses_the_attachment")
S_MODEL = ("lib", S + "choose_samples_matches_the_model_around_every_threshold")
S_OVERFLOW = ("lib", S + "choose_samples_overflow_falls_back_to_one_sample")
S_RETRY = ("lib", S + "a_failed_attachment_blocks_a_fixed_number_of_frames")
S_DRAWS = ("lib", S + "every_draw_of_an_attempt_shares_one_waiting_decision")
A_ORDER = ("lib", A + "idle_attachments_are_released_before_the_scene_target")
A_STAY = ("lib", A + "idle_attachments_stay_when_releasing_them_cannot_help")
A_ROOM = ("lib", A + "reclaiming_attachments_widens_the_room_before_text_is_cut")
A_RANDOM = ("lib", A + "random_sessions_release_attachments_then_the_scene_target")
T_RELEASE = ("lib", T + "release_idle_msaa_frees_only_unpinned_attachments")
T_SCAN = ("lib", T + "release_idle_msaa_scans_nothing_without_attachments")
G_ATTACH = ("lib", F + "wide_format_attachment_respects_the_hard_budget")
OB_SHORT = ("lib", OB + "a_short_budget_draws_single_sample_and_counts_once")
OB_IDLE = ("lib", OB + "idle_msaa_never_drops_a_primitive")
OB_LONG = ("lib", OB + "idle_msaa_never_cuts_a_long_text")
OB_SAME = ("lib", OB + "x4_drops_the_primitives_that_off_drops")
OB_REDRAW = ("lib", OB + "a_redraw_spends_one_waiting_frame")
OB_SCENE = ("lib", OB + "idle_msaa_is_released_before_the_scene_target")
OB_RECT = ("lib", OB + "idle_viewports_yield_to_a_rect")
OB_VIEW = ("lib", OB + "a_viewport_takes_the_room_of_idle_msaa_first")
OB_HARD = ("lib", OB + "hard_budget_is_never_exceeded_mid_frame")
OB_RETRY = ("lib", OB + "a_failed_attachment_waits_before_it_is_retried")
OB_N4 = ("lib", OB + "a_refused_attachment_keeps_the_scene_target_and_other_idle_slots")
OB_N3 = ("lib", OB + "an_attachment_releases_idle_slots_then_the_scene_only_when_that_is_enough")

# b5: viewports and the scene target at 4 samples.
S_DISTINCT = ("lib", S + "distinct_sizes_do_not_cost_a_comparison_per_pair")
S_EFFECTIVE = ("lib", S + "only_the_single_branch_lowers_the_samples")
P_SHARED = ("lib", P + "viewports_of_one_size_resolve_from_one_attachment")
T_LAST = ("lib", T + "attachments_ask_for_the_quota_last")
T_YIELD = ("lib", T + "an_attachment_in_use_gives_its_reservation_back")
R_CHANGE = ("lib", R + "a_sample_change_never_reuses_the_scene_content")
R_DEGRADED = ("lib", R + "a_degraded_root_pass_may_take_the_partial_path")
R_DRAWN = ("lib", R + "the_scene_remembers_the_samples_it_was_drawn_with")
R_MODEL = ("lib", R + "reference_model_matches_on_random_sequences")
SC_SHARE = ("lib", SC + "same_size_viewports_share_one_attachment")
SC_DIRECT = ("lib", SC + "x4_retained_equals_x4_direct")
SC_PARTIAL = ("lib", SC + "x4_never_takes_the_partial_path")
SC_QUOTA = ("lib", SC + "scene_target_wins_the_layer_quota_over_idle_msaa")
SC_TABLE = ("lib", SC + "attachments_stay_between_frames_as_the_layer_quota_allows")
SC_N4 = ("lib", SC + "a_refused_attachment_keeps_the_scene_target")
SC_N3 = ("lib", SC + "an_attachment_sheds_the_scene_only_when_that_is_enough")
SC_FOUR = ("lib", SC + "four_to_one_samples_redraws_everything")
SC_BUDGET = ("lib", SC + "the_budget_counts_each_attachment_size_once")
SC_APP = ("lib", SC + "an_app_texture_takes_the_room_of_idle_msaa")
SC_RANDOM = ("lib", SC + "random_frames_with_viewports_and_a_scene_match_off")
SC_IDS = ("lib", SC + "a_refused_target_id_draws_the_whole_frame_at_one_sample")
SC_STAY = ("lib", SC + "a_frame_lowered_by_target_ids_stays_at_one_sample")

# b6: the public option and the public counter.
T_UNSUPPORTED = ("lib", T + "unsupported_format_is_a_named_error")
OM_UNSUPPORTED = ("lib", OM + "x4_without_adapter_support_is_unsupported_and_off_still_draws")
M_COUNTS = ("offscreen", M + "effects_degraded_is_public_and_counts_each_frame_once")
M_LEVEL = ("offscreen", M + "diagnostics_count_a_degraded_frame_at_profile_level_off")
M_ALLOC = ("offscreen", M + "x4_allocates_one_attachment_per_pass_size_and_off_allocates_none")
M_HEADLESS = ("offscreen", M + "headless_draws_with_the_configured_msaa")
# Image tests that also run at `X4` since b6 (the golden ones panic in the shared helper, `HELPER_FILES`).
I_AB = ("offscreen", "rt1_ab::x4_matches_off_in_every_ab_case")
I_SHAPES = ("offscreen", "shapes_match_golden_at_1x")
I_GRADIENT = ("offscreen", "paint::gradient_rects_match_the_cpu_golden_at_every_scale")
I_EMOJI = ("text_color", "colour_emoji_matches_golden_at_1x")
I_RTL = ("text_rtl_golden", "hebrew_matches_golden_at_100_125_150_200_percent")
I_CLIP = ("clip", "x4_scissor_leak_is_only_the_top_row_and_left_column")
# b6 fix1: the rules of the clip tests, on fixed pixels and fake adapters (CPU).
C_JUDGE = ("clip", "an_x4_pixel_is_judged_by_the_off_pixel_of_the_same_adapter")
C_PROBE = ("clip", "a_probe_result_is_only_used_for_the_adapter_it_ran_on")
H_DEFAULT = ("api_hygiene", "msaa_defaults_to_off")
H_OFFSCREEN = ("api_hygiene", "offscreen_config_with_msaa")
H_HEADLESS = ("api_hygiene", "headless_config_each_setter_changes_only_its_field")
# b7: the window path (no window: the functions `Renderer` calls, on the software adapter) and the public option.
W_FORMAT = ("lib", W + "window_x4_asks_the_real_surface_format")
W_FAILED = ("lib", W + "a_failed_window_frame_releases_its_new_attachment")
W_POST = ("lib", W + "post_multiplied_x4_matches_off")
W_STAGING = ("lib", W + "staging_releases_idle_msaa_before_refusing")
W_BYTES = ("lib", W + "staging_format_without_a_byte_size_is_a_named_error")
H_WINDOW = ("api_hygiene", "window_config_with_msaa")
# b7 fix1: the call of `Renderer::new` in `platform`, read from the source (CPU, no window).
W_PLATFORM = ("lib", W + "platform_passes_the_window_msaa_to_the_renderer")
# b8: the random suite (GPU, 2,000 cases), the CPU edge reference and the tests that use it.
RS_RANDOM = ("lib", RS + "random_cases_match_off_within_one_texel_code")
GC_LEVELS = ("lib", GC + "resolve_levels_are_the_linear_mean_encoded")
GC_MASKS = ("lib", GC + "sample_masks_follow_the_standard_positions")
GC_EXACT = ("lib", GC + "half_planes_and_edge_images_are_exact")
MP_CONSTANTS = ("lib", MP + "probe_constants_match_the_cpu_reference")
MP_EDGES = ("lib", MP + "edges_match_the_cpu_reference_at_four_samples")
# b8 fix1 (Codex b8 round 1): CPU tests of the half plane along a side, of the leak zone and of the leak exception.
GC_SIDE = ("lib", GC + "half_planes_along_a_side_cover_the_whole_square")
RS_ZONE = ("lib", RS + "leak_zone_is_the_row_above_and_the_column_left_of_each_scissor")
RS_PIXEL = ("lib", RS + "only_a_partial_cover_inside_the_zone_is_excused")
# 2026-12-25: idle viewports yield at every MSAA level, without 3D cells and with `R` and a cell that waits for its depth.
IB_YIELD = ("lib", IB + "idle_viewports_yield_before_anything_is_dropped")
IB_CELL = ("lib", IB + "idle_viewports_yield_before_the_scene_target_and_a_waiting_cell")

ALL_ORACLES = [P_ACCEPT, P_K13, P_LIMITS, P_ARB, P_RESOLVE, T_BYTES, T_SIZE, T_KEY, T_FLAGS, T_TRIM, T_RANDOM,
               G_WIDE, PT_ONCE, PT_OFF, PT_BUILDS, P_ROOT, T_SAVES, OM_DRAWS, OM_CLEAR, OM_COUNTS, OM_CHILD,
               OM_FALLBACK, OM_TRANSIENT, OM_REDRAW, S_MODEL, S_OVERFLOW, S_RETRY, S_DRAWS, A_ORDER, A_STAY, A_ROOM,
               A_RANDOM, T_RELEASE, T_SCAN, G_ATTACH, OB_SHORT, OB_IDLE, OB_LONG, OB_SCENE, OB_RECT, OB_VIEW, OB_HARD,
               OB_SAME, OB_RETRY, OB_REDRAW, OB_N4, OB_N3, S_DISTINCT, S_EFFECTIVE, P_SHARED, T_LAST, T_YIELD, R_CHANGE,
               R_DEGRADED, R_DRAWN, R_MODEL, SC_SHARE, SC_DIRECT, SC_PARTIAL, SC_QUOTA, SC_TABLE, SC_N4, SC_N3, SC_FOUR,
               SC_BUDGET, SC_APP, SC_RANDOM, SC_IDS, SC_STAY, T_UNSUPPORTED, OM_UNSUPPORTED, M_COUNTS, M_LEVEL, M_ALLOC,
               M_HEADLESS, H_DEFAULT, H_OFFSCREEN, H_HEADLESS, I_AB, I_SHAPES, I_GRADIENT, I_EMOJI, I_RTL, I_CLIP,
               C_JUDGE, C_PROBE, W_FORMAT, W_FAILED, W_POST, W_STAGING, W_BYTES, H_WINDOW,
               W_PLATFORM, RS_RANDOM, GC_LEVELS, GC_MASKS, GC_EXACT, MP_CONSTANTS, MP_EDGES, GC_SIDE, RS_ZONE,
               RS_PIXEL, IB_YIELD, IB_CELL]

# Old kit id → current id (msaab1-fix1): the runs `msaab1-kit-1217`, `msaab1-kit2-1217`, `msaab1-kit3-1217` logged
# the old ids, which 6.4 of the plan now gives to other mutants. Only for logs without `KIT_IDS` (b4).
RENAMED = {"MS-24": "MS-33", "MS-25": "MS-34", "MS-26": "MS-35"}
# Ids used once and never again: the mutants asked frames with a viewport (MS-44) or with `R` (MS-45) to draw at 4 samples,
# which is what the code does since b5; their oracle went away with that limit.
# `--report` still shows their runs of an old log, with these descriptions.
RETIRED = {"MS-44": "Khung có viewport cũng vẽ lớp chính 4 mẫu (phạm vi b5)",
           "MS-45": "Khung có `R` cũng vẽ lớp chính 4 mẫu (phạm vi b5)"}
# First line of every run log since b4: its ids are those of 6.4 and of `MUTANTS`.
KIT_IDS = "KIT_IDS=6.4"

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
     [T_BYTES, G_WIDE, G_ATTACH]),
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
    ("MS-46", "Kế hoạch lùi vì lỗi ở lớp chính vẫn giữ attachment (3.4: D và 1 mẫu)", [(DRAW,
        "        if child.is_none() {\n            attachments = &[];\n        }\n",
        "")],
     [OM_FALLBACK]),
    ("MS-47", "Pass lớp chính lưu attachment (`Store`) thay vì `Discard`", [(PLAN,
        "                store: Store::Discard,\n                ..self\n",
        "                store: Store::Store,\n                ..self\n")],
     [P_ROOT, P_SHARED]),
    ("MS-48", "Kế hoạch bỏ đích resolve của pass lớp chính", [(PLAN,
        "                resolve_to: Some(self.target),\n",
        "                resolve_to: None,\n")],
     [P_ROOT, P_SHARED]),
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
        "        let samples = self.msaa.samples();\n")],
     # Since b5 every pass of OM_CLEAR has the samples the renderer asks for; only a lowered frame tells the two apart.
     [OB_SHORT, SC_FOUR]),
    ("MS-52", "Attachment cấp dưới loại `Viewport` (sai thống kê)", [(DRAW,
        "                TargetKind::MsaaAttachment,\n                &mut self.frame_pins,\n            ) else {",
        "                TargetKind::Viewport,\n                &mut self.frame_pins,\n            ) else {")],
     [OM_DRAWS]),
    # b3 fix1 (Codex b3 r1). The oracles of 202c7fb let MS-53, MS-54 and MS-56 survive (see the report).
    ("MS-53", "Attachment giữ cờ `TRANSIENT` của lượt trước: dùng lại ô cũ có cờ khi lượt này không xin cờ", [(DRAW,
        "            .map(|size| self.targets.msaa_desc(size))\n",
        "            .map(|size| {\n"
        "                let desc = self.targets.msaa_desc(size);\n"
        "                let book = self.targets.book();\n"
        "                (0..book.slot_count())\n"
        "                    .filter_map(|i| book.slot(PoolSlot(i as u32)))\n"
        "                    .map(|slot| slot.desc)\n"
        "                    .find(|old| {\n"
        "                        (old.size, old.samples) == (desc.size, desc.samples)\n"
        "                            && old.usage.contains(TargetUsage::TRANSIENT)\n"
        "                    })\n"
        "                    .unwrap_or(desc)\n"
        "            })\n")],
     [OM_TRANSIENT]),
    ("MS-54", "Texture của ô không nhận cờ `TRANSIENT_ATTACHMENT` dù mô tả có cờ", [(TARGETS,
        "                wgpu::TextureUsages::TRANSIENT_ATTACHMENT,\n",
        "                wgpu::TextureUsages::empty(),\n")],
     [OM_TRANSIENT]),
    ("MS-55", "Lần vẽ lại vì atlas đầy rơi về 1 mẫu", [(DRAW,
        "        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());\n",
        "        let (attachments, samples) = if atlas_reset {\n"
        "            (Vec::new(), 1)\n"
        "        } else {\n"
        "            self.msaa_attachments(&children, physical, built.used())\n"
        "        };\n")],
     [OM_REDRAW]),
    ("MS-56", "Lần vẽ đầu (atlas đầy giữa khung, bị bỏ) vẽ 1 mẫu, lần vẽ lại 4 mẫu", [(DRAW,
        "        if self.samples != MSAA_SAMPLES {",
        "        if self.samples != MSAA_SAMPLES || self.text.overflowed() {")],
     [OM_REDRAW]),
    ("MS-57", "Lần vẽ lại không dùng lại ô vừa rảnh mà tạo attachment mới", [(DRAW,
        "        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());\n",
        "        if atlas_reset {\n"
        "            self.targets.release_idle(&self.frame_pins);\n"
        "        }\n"
        "        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());\n")],
     [OM_REDRAW]),
    # b4: ngân sách. MS-9..MS-13, MS-15, MS-22, MS-23, MS-25 là id của 6.4; MS-58.. là đột biến thêm.
    ("MS-9", "`choose_samples` chỉ tính attachment đầu tiên (quên cỡ của viewport)", [(SAMPLES,
        "    for desc in attachments {\n",
        "    for desc in attachments.iter().take(1) {\n")],
     # b4 had no frame with two attachments: S_MODEL and S_OVERFLOW stood in for the oracle of 6.4, OB_HARD (b5).
     [S_MODEL, S_OVERFLOW, SC_BUDGET, OB_HARD]),
    # b5 moved the merge of equal sizes out of `choose_samples` (`distinct`), so the mutant counts them where they merge.
    ("MS-10", "Phép chọn số mẫu đếm cỡ trùng nhiều lần (mỗi viewport một attachment)", [(DRAW,
        "        let samples = self.grant_attachments(&descs, live);\n",
        "        let all = children.iter().map(|child| child.size).chain([physical]);\n"
        "        let all: u64 = all.map(|size| self.targets.msaa_desc(size).bytes()).sum();\n"
        "        let once: u64 = descs.iter().map(TargetDesc::bytes).sum();\n"
        "        let samples = self.grant_attachments(&descs, live + all - once);\n")],
     [SC_BUDGET]),
    ("MS-11", "Attachment rảnh không được thả khi dựng hình", [(DRAW,
        "                if !self.acct.gpu_short(held, 0, here, demand) ",
        "                if cfg!(all()) || !self.acct.gpu_short(held, 0, here, demand) ")],
     # b8: also the I-6 counters of the random suite.
     [OB_IDLE, RS_RANDOM]),
    ("MS-12", "Chuỗi chữ dài bị cắt trước khi thả attachment rảnh", [(TEXT,
        "        if cut.is_some() && admit.reclaim(past(fits)) {\n",
        "        if cut.is_some() && cfg!(any()) && admit.reclaim(past(fits)) {\n")],
     # b4 fix1: OB_LONG runs the long string alone; OB_IDLE stops at its glyph case (also cut, 1 glyph short).
     [OB_LONG, OB_IDLE]),
    ("MS-13", "Hạ mẫu không đếm", [(DRAW,
        "                self.release_idle_attachments();\n                self.work.effects_degraded = 1;\n",
        "                self.release_idle_attachments();\n")],
     [OB_SHORT, G_ATTACH]),
    ("MS-15", "Hạ mẫu nhưng vẫn tạo attachment", [(DRAW,
        "        if samples == 1 {\n            return (Vec::new(), 1);\n",
        "        if samples == 1 {\n"
        "            for desc in descs {\n"
        "                let _ = self.targets.acquire(\n"
        "                    &self.core.device,\n"
        "                    desc,\n"
        "                    TargetKind::MsaaAttachment,\n"
        "                    &mut self.frame_pins,\n"
        "                );\n"
        "            }\n"
        "            return (Vec::new(), 1);\n")],
     [OB_SHORT, G_ATTACH]),
    ("MS-22", "Nhánh N4 thả `R`", [(DRAW,
        "            SampleChoice::Single => {\n",
        "            SampleChoice::Single => {\n                self.scene_hold().shed_scene();\n")],
     # b8: also the 6.5 case `B = đủ − 1` of the random suite.
     [OB_N4, SC_N4, RS_RANDOM]),
    ("MS-23", "Nhánh N3 không thả `R`", [(DRAW,
        "                self.release_idle_viewports();\n                self.scene_hold().shed_scene();\n",
        "                self.release_idle_viewports();\n")],
     # b8: also the 6.5 case `B = đủ` of the random suite.
     [OB_N3, SC_N3, RS_RANDOM]),
    ("MS-25", "Tổng attachment của `choose_samples` cộng quấn vòng", [
        (SAMPLES, "        all = all.checked_add(bytes)?;\n", "        all = all.wrapping_add(bytes);\n"),
        (SAMPLES, "            missing = missing.checked_add(bytes)?;\n",
         "            missing = missing.wrapping_add(bytes);\n")],
     [S_OVERFLOW]),
    ("MS-58", "Hạ mẫu đếm mỗi lần vẽ: lần vẽ lại vì atlas đầy đếm hai", [
        (DRAW, "        self.work.effects_degraded = 0;\n", ""),
        (DRAW, "                self.release_idle_attachments();\n                self.work.effects_degraded = 1;\n",
         "                self.release_idle_attachments();\n                self.work.effects_degraded += 1;\n")],
     [OB_SHORT]),
    ("MS-59", "Phép so của số mẫu cộng bão hoà (bỏ kiểm tràn của `checked_admission`)", [(RESOURCE,
        "        self.reserved_cpu.checked_add(live)?;\n"
        "        self.reserved_gpu\n"
        "            .checked_add(held)?\n"
        "            .checked_add(scene)?\n"
        "            .checked_add(live)?\n"
        "            .checked_add(demand.gpu)?;\n",
        "        let _ = live;\n")],
     [S_OVERFLOW]),
    ("MS-60", "N1 đếm cả attachment đã có ô rảnh cùng khoá", [(SAMPLES,
        "        if !book.has_idle(desc) {\n",
        "        if !book.has_idle(desc) || cfg!(all()) {\n")],
     [S_MODEL]),
    ("MS-61", "Ô đang cấp (bị pin) tính như ô rảnh dùng lại được", [(BOOK,
        "            .any(|slot| slot.desc == *desc && matches!(slot.state, SlotState::Idle { .. }))",
        "            .any(|slot| slot.desc == *desc)")],
     [S_MODEL, T_RELEASE]),
    ("MS-62", "N2 và N3 không trừ ô rảnh", [(SAMPLES,
        "    let held = held.checked_sub(transient.idle)?;\n",
        "")],
     [S_MODEL]),
    ("MS-63", "Phần rảnh gồm cả ô bị pin", [(BOOK,
        "            if !pins.contains(PoolSlot::at(i)) {\n                out.idle",
        "            if !pins.contains(PoolSlot::at(i)) || cfg!(all()) {\n                out.idle")],
     [S_MODEL, T_RELEASE]),
    ("MS-64", "N2 chỉ thả attachment rảnh, không thả ô rảnh khác", [(DRAW,
        "            SampleChoice::ReleaseIdle => self.release_idle_viewports(),\n",
        "            SampleChoice::ReleaseIdle => {\n"
        "                self.release_idle_attachments();\n"
        "            }\n")],
     [OB_N3]),
    ("MS-65", "N4 thả mọi ô rảnh, không chỉ attachment", [(DRAW,
        "                self.release_idle_attachments();\n                self.work",
        "                self.release_idle_viewports();\n                self.work")],
     [OB_N4]),
    ("MS-66", "N4 giữ attachment rảnh", [(DRAW,
        "                self.release_idle_attachments();\n                self.work",
        "                self.work")],
     [OB_N4]),
    ("MS-67", "Cấp attachment lỗi thì khung sau thử lại ngay", [(SAMPLES,
        "            self.wait = RETRY_AFTER_FRAMES;\n",
        "            self.wait = RETRY_AFTER_FRAMES - RETRY_AFTER_FRAMES;\n")],
     [S_RETRY, OB_RETRY]),
    ("MS-68", "Attachment của lần cấp lỗi được giữ để dùng lại", [(CONTEXT,
        "        if self.attachment_retry.end_attempt(failed, budget) {\n",
        "        if self.attachment_retry.end_attempt(failed, budget) && cfg!(any()) {\n")],
     [OB_RETRY]),
    ("MS-69", "Mọi lỗi scope đều tính là lỗi cấp attachment", [(SAMPLES,
        "        let failed = std::mem::take(&mut self.fresh) && scope_error;\n",
        "        let failed = (std::mem::take(&mut self.fresh) || cfg!(all())) && scope_error;\n")],
     [S_RETRY, OB_RETRY]),
    ("MS-70", "Ngân sách đổi không kết thúc thời gian chờ", [(SAMPLES,
        "        if budget != self.failed_budget {\n",
        "        if budget != self.failed_budget && cfg!(any()) {\n")],
     [S_RETRY, OB_RETRY]),
    ("MS-71", "`R` đang giữ: thả `R` mà không thử ô rảnh trước", [(ADMIT,
        "        if verdict != Admission::Fits && self.reclaim(demand) {\n",
        "        if verdict != Admission::Fits && cfg!(any()) && self.reclaim(demand) {\n")],
     [A_ORDER, A_RANDOM, OB_SCENE]),
    ("MS-72", "Chỉ thiếu CPU cũng thả attachment rảnh", [(RESOURCE,
        "        gpu.saturating_add(scene) > self.budget.max_gpu_bytes\n    }\n",
        "        gpu.saturating_add(scene) > self.budget.max_gpu_bytes\n"
        "            || self.headroom_split(held, used_here).1 < demand.instance\n    }\n")],
     [A_STAY, A_RANDOM]),
    # 2026-12-25: `Off` releases idle viewports too, so the ladder has no `samples` left. MS-73 was the mutant that gave `Off`
    # that behaviour; it is now the ladder without its second step (what MS-74 did at 4 samples only). MS-74 is now the order
    # of the two steps. Logs before that date show the old mutants under these two ids.
    ("MS-73", "Thang dừng sau attachment rảnh: bỏ nội dung thay vì thả texture viewport rảnh", [(TARGETS,
        "            0 => self.release_idle(pins),\n",
        "            0 => 0,\n")],
     [OB_RECT, IB_YIELD, IB_CELL, W_STAGING]),
    ("MS-74", "Thang thả mọi ô rảnh ngay, không thử attachment trước texture viewport", [(TARGETS,
        "        match self.release_idle_msaa(pins) {\n            0 => self.release_idle(pins),\n",
        "        match self.release_idle(pins) {\n            0 => self.release_idle_msaa(pins),\n")],
     [W_STAGING]),
    ("MS-75", "Instance đã dựng không tính vào chỗ của attachment", [(DRAW,
        "                live,\n                attachments,\n",
        "                live - live,\n                attachments,\n")],
     [OB_SHORT, G_ATTACH]),
    ("MS-76", "`R` vắng: viewport thả mọi ô rảnh ngay, không thử attachment trước", [(DRAW,
        "                        fits(self) || (self.release_idle_attachments() > 0 && fits(self)) || {\n",
        "                        fits(self) || {\n")],
     [OB_VIEW]),
    ("MS-77", "`R` còn: viewport thả mọi ô rảnh ngay, không thử attachment trước", [(DRAW,
        "                            && (self.release_idle_attachments() == 0\n",
        "                            && (cfg!(all())\n                                || self.release_idle_attachments() == 0\n")],
     [OB_VIEW]),
    ("MS-78", "Attachment được cấp dù phép chọn từ chối (b3: không xin chỗ)", [(DRAW,
        "        let samples = self.grant_attachments(&descs, live);\n",
        "        let samples = self.grant_attachments(&descs, live).max(self.samples);\n")],
     [OB_HARD, OB_SHORT, G_ATTACH, SC_RANDOM]),
    ("MS-79", "Phiên chữ không tính lại chỗ sau khi thả ô rảnh", [(ADMIT,
        "        if released {\n            self.room = session_room(self.acct, self.held, self.used_here);\n        }\n",
        "")],
     [A_ROOM, OB_LONG, OB_IDLE]),
    ("MS-80", "`release_idle_msaa` thả cả attachment đang bị pin", [(BOOK,
        "            if transient && !pins.contains(PoolSlot::at(i)) {\n",
        "            let pinned = pins.contains(PoolSlot::at(i));\n"
        "            let multisampled = self.slots[i].is_some_and(|slot| slot.desc.samples > 1);\n"
        "            if transient && (!pinned || multisampled) {\n")],
     [T_RELEASE]),
    # b4 fix1 (Codex b4 r1).
    ("MS-81", "Mỗi lượt vẽ bớt một khung chờ: lượt vẽ lại của lần thử quyết lại", [(SAMPLES,
        "        self.decided = Some(waiting);\n",
        "")],
     [S_DRAWS, OB_REDRAW]),
    ("MS-82", "Quyết định chờ của lần thử trước không bị xoá ở đầu lần thử", [(SAMPLES,
        "        self.decided = None;\n",
        "")],
     [S_RETRY, S_DRAWS, OB_RETRY]),
    ("MS-83", "`R` vắng: phép nhận chỗ bỏ glyph mà không thả ô rảnh", [(ADMIT,
        "(self.reclaim(demand) && self.fits_room(demand))",
        "(cfg!(any()) && self.reclaim(demand) && self.fits_room(demand))")],
     [A_RANDOM, OB_IDLE]),
    ("MS-84", "Bộ đếm ô nhiều mẫu luôn 0: attachment rảnh không bao giờ được thả riêng", [
        (BOOK, "        self.msaa_slots += usize::from(slot.desc.samples > 1);\n", ""),
        (BOOK, "            self.msaa_slots -= usize::from(slot.desc.samples > 1);\n", "")],
     # Run 1 also predicted OB_IDLE: it survived. The 4-sample renderer then frees every idle slot at the next step of the
     # ladder, attachments included, so nothing is dropped; only the release ORDER changes (OB_N4).
     [T_RELEASE, T_SCAN, T_RANDOM, OB_N4]),
    ("MS-85", "Thả ô nhiều mẫu không trừ bộ đếm", [(BOOK,
        "            self.msaa_slots -= usize::from(slot.desc.samples > 1);\n",
        "")],
     [T_SCAN, T_RANDOM]),
    ("MS-86", "Ô bị hạn mức từ chối cuối khung bị bỏ mà không qua `free`", [(BOOK,
        "                None => self.free(i),\n",
        "                None => self.slots[i] = None,\n")],
     [T_SCAN, T_RANDOM]),
    ("MS-87", "`release_idle_msaa` luôn duyệt mọi ô, kể cả ở `Off`", [(BOOK,
        "        if self.msaa_slots == 0 {\n            return 0;\n",
        "        if self.msaa_slots == 0 && cfg!(any()) {\n            return 0;\n")],
     # Its second oracle measured that `Off` scans no slot when it drops a shape; `Off` now looks for idle viewports there.
     [T_SCAN]),
    ("MS-88", "Bộ vẽ 4 mẫu đòi dư một quad cho mỗi hình: bỏ một hình để vẽ một glyph sau nó", [(DRAW,
        "                if self.acct.headroom(held, here) >= bytes {\n",
        "                if self.acct.headroom(held, here) >= bytes + u64::from(self.msaa.samples() - 1) * 22 {\n")],
     [OB_SAME, OB_HARD]),
    # The total stays equal, so only the per-counter comparison of OB_HARD can see it.
    ("MS-89", "Bộ vẽ 4 mẫu đếm glyph bị bỏ vì ngân sách vào cả bộ đếm hình (tổng không đổi)", [(DRAW,
        "                        self.acct.diagnostics.over_budget += queued.over_budget;\n",
        "                        self.acct.diagnostics.over_budget += queued.over_budget;\n"
        "                        if self.msaa.samples() > 1 {\n"
        "                            self.acct.diagnostics.rects_dropped += queued.over_budget;\n"
        "                        }\n")],
     [OB_HARD]),
    # b5: viewports and `R`. MS-14, MS-16, MS-17, MS-24, MS-26 are ids of 6.4; MS-90.. are extra.
    ("MS-14", "Hạ mẫu đếm mỗi pass thay vì mỗi khung", [(DRAW,
        "        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());\n",
        "        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());\n"
        "        self.work.effects_degraded *= children.len() as u64 + 1;\n")],
     [SC_BUDGET, SC_RANDOM]),
    # Sending 1 alone is hidden by I-10 (the content of `R` is at 4 samples: F anyway), so the recorded number is 1 too.
    ("MS-16", "Bộ chọn đường và nội dung `R` đều nhận 1 mẫu (`msaa: false`)", [
        (DRAW, "            samples,\n            caps,\n", "            samples: samples.min(1),\n            caps,\n"),
        (DRAW, "        let root_samples = plan.root_samples();\n",
         "        let root_samples = plan.root_samples().min(1);\n")],
     [SC_PARTIAL]),
    ("MS-17", "Cấp attachment SAU khi chọn đường", [(DRAW,
        "        let (attachments, samples) = self.msaa_attachments(&children, physical, built.used());\n"
        "        let decision = if retained {\n"
        "            self.choose_path(frame_damage, built.used(), samples)\n"
        "        } else {\n"
        "            Decision::direct(DirectReason::Disabled)\n"
        "        };\n",
        "        let decision = if retained {\n"
        "            self.choose_path(frame_damage, built.used(), self.samples)\n"
        "        } else {\n"
        "            Decision::direct(DirectReason::Disabled)\n"
        "        };\n"
        "        let (attachments, _) = self.msaa_attachments(&children, physical, built.used());\n")],
     [SC_N3]),
    ("MS-24", "`select` bỏ qua số mẫu của nội dung `R`", [(POLICY,
        "        if self.content_samples != input.samples && !reuse_across_samples {\n",
        "        if self.content_samples != input.samples && !reuse_across_samples && cfg!(any()) {\n")],
     [R_CHANGE, R_DEGRADED, R_MODEL, SC_FOUR]),
    # R_DEGRADED (6.4) runs the selector alone and cannot see what `draw.rs` sends; MS-91 is the form it sees.
    ("MS-26", "Bộ chọn đường nhận số mẫu cấu hình, không phải số mẫu hiệu lực", [(DRAW,
        "            self.choose_path(frame_damage, built.used(), samples, whole)\n",
        "            self.choose_path(frame_damage, built.used(), self.msaa.samples(), whole)\n")],
     [SC_FOUR]),
    ("MS-90", "`select` cho đường P ở lớp chính nhiều mẫu (bỏ điều kiện của I-9)", [(POLICY,
        "        if input.samples > 1 || !input.caps.partial {\n",
        "        if !input.caps.partial {\n")],
     [SC_PARTIAL, R_DEGRADED, R_MODEL]),
    ("MS-91", "Số mẫu hiệu lực của nhánh N4 là số mẫu đã xin", [(SAMPLES,
        "            Self::Single => 1,\n",
        "            Self::Single => requested,\n")],
     [S_EFFECTIVE, R_DEGRADED]),
    ("MS-92", "Khung ghi `R` không ghi lại số mẫu của nội dung", [(POLICY,
        "            self.content_samples = samples;\n",
        "            let _ = samples;\n")],
     [R_CHANGE, R_MODEL]),
    ("MS-93", "Attachment đang dùng không nhường hạn mức khi `R` xin chỗ", [(DRAW,
        "        self.pool.targets.unreserve_msaa();\n",
        "")],
     [SC_QUOTA]),
    ("MS-94", "Cuối khung attachment giữ đặt trước cũ thay vì xin lại sau ô 1 mẫu", [(BOOK,
        "        self.unreserve_msaa();\n        self.retire_where(t, |desc| desc.samples == 1);\n",
        "        self.retire_where(t, |desc| desc.samples == 1);\n")],
     [T_LAST, T_RANDOM]),
    ("MS-95", "Cuối khung attachment xin hạn mức trước ô 1 mẫu", [(BOOK,
        "        self.retire_where(t, |desc| desc.samples == 1);\n",
        "        self.retire_where(t, |desc| desc.samples > 1);\n"
        "        self.retire_where(t, |desc| desc.samples == 1);\n")],
     [T_LAST, T_RANDOM]),
    ("MS-96", "`unreserve_msaa` trả cả đặt trước của texture viewport đang dùng", [(BOOK,
        "            if slot.desc.samples > 1 && slot.state == (SlotState::InUse { reserved: true }) {\n",
        "            if slot.state == (SlotState::InUse { reserved: true }) {\n")],
     [T_YIELD, T_RANDOM]),
    ("MS-97", "Khử trùng cỡ so từng đôi", [(SAMPLES,
        "    items.sort_unstable();\n    items.dedup();\n",
        "    let mut out: Vec<T> = Vec::new();\n"
        "    for item in items.drain(..) {\n"
        "        if !out.contains(&item) {\n"
        "            out.push(item);\n"
        "        }\n"
        "    }\n"
        "    out.sort_unstable();\n"
        "    items = out;\n")],
     [S_DISTINCT]),
    ("MS-98", "Mỗi viewport một attachment riêng dù cùng cỡ", [(DRAW,
        "        let mut attachments = Vec::with_capacity(descs.len());\n",
        "        let all = children.iter().map(|child| child.size).chain([physical]);\n"
        "        let mut descs: Vec<TargetDesc> = all.map(|size| self.targets.msaa_desc(size)).collect();\n"
        "        descs.sort_unstable_by_key(|desc| desc.size);\n"
        "        let mut attachments = Vec::with_capacity(descs.len());\n")],
     [SC_SHARE, SC_BUDGET]),
    ("MS-99", "Viewport vẽ 1 mẫu trong khung 4 mẫu", [(DRAW,
        "                if let Some(id) = attach(&mut plan, child.size)? {\n",
        "                if let Some(id) = None::<TargetId> {\n")],
     [SC_SHARE, SC_DIRECT, OM_COUNTS]),
    ("MS-100", "Lớp chính vẽ lên `R` (F) ở 1 mẫu", [(DRAW,
        "            PlanPath::Cached => Ok(None),\n",
        "            PlanPath::Cached | PlanPath::Full => Ok(None),\n")],
     [SC_SHARE, SC_DIRECT]),
    ("MS-101", "Lỗi kế hoạch ở một viewport hạ cả khung xuống 1 mẫu", [(DRAW,
        "        if child.is_none() {\n            attachments = &[];\n        }\n",
        "        attachments = &[];\n")],
     [OM_CHILD]),
    ("MS-102", "Tạo texture ứng dụng không thả attachment rảnh (không qua phép nhận chỗ)", [(CONTEXT,
        "        self.admit(Item::AppTexture, 0, Demand { gpu, instance: 0 });\n",
        "        let _ = (gpu, Item::AppTexture);\n")],
     [SC_APP]),
    ("MS-103", "Khi chọn số mẫu, texture viewport đã dựng trong khung không tính vào phần giữ", [(DRAW,
        "                self.held_outside_pool(),\n",
        "                self.held_outside_pool()\n"
        "                    .saturating_sub(self.targets.bytes_transient()),\n")],
     [SC_BUDGET, OB_HARD]),
    ("MS-104", "Attachment không được giữ sang khung sau dù còn hạn mức", [(BOOK,
        "            self.retire_where(t, |desc| desc.samples > 1);\n",
        "            self.retire_where(t, |desc| desc.samples > 1);\n"
        "            self.release_idle_msaa(&FramePins::EMPTY);\n")],
     [SC_TABLE, SC_SHARE]),
    ("MS-105", "Nội dung `R` ghi theo số mẫu mà bộ chọn nhận, không theo số mẫu đã encode", [
        (POLICY, "            self.content_samples = samples;\n", "            let _ = samples;\n"),
        (POLICY, "        if self.content_samples != input.samples && !reuse_across_samples {\n",
         "        let drawn = std::mem::replace(&mut self.content_samples, input.samples);\n"
         "        if drawn != input.samples && !reuse_across_samples {\n")],
     [R_DRAWN]),
    # MS-106 is the id that 6.4 gave to b6 before b5 fix1 took the next ones; the rest of b6 is at the end.
    ("MS-106", "`effects_degraded` không được cộng vào `Diagnostics`", [(CONTEXT,
        "            .saturating_add(work.effects_degraded);\n",
        "            .saturating_add(0);\n")],
     [M_COUNTS, M_LEVEL]),
    # b5 fix1 (Codex b5 round 1).
    ("MS-107", "Lỗi khai báo attachment bị nuốt: pass đó vẽ 1 mẫu trong khung 4 mẫu", [(DRAW,
        "                declared[i] = Some(plan.declare(desc, TargetKind::MsaaAttachment, slot)?);\n",
        "                declared[i] = plan.declare(desc, TargetKind::MsaaAttachment, slot).ok();\n")],
     [SC_IDS, SC_STAY]),
    ("MS-108", "Hạ mẫu vì không khai được target mà không đếm", [(DRAW,
        "        *attachments = &[];\n        self.work.effects_degraded = 1;\n",
        "        *attachments = &[];\n")],
     [SC_IDS, SC_STAY]),
    ("MS-109", "Kế hoạch 4 mẫu không khai được một viewport thì bỏ viewport đó, không hạ mẫu", [(DRAW,
        "                Err(_) if !list.is_empty() => {\n",
        "                Err(_) if !list.is_empty() && cfg!(any()) => {\n")],
     [SC_IDS]),
    ("MS-110", "Kế hoạch lùi sau `validate` thử lại 4 mẫu dù khung đã hạ mẫu", [(DRAW,
        "        *attachments = &[];\n        self.work.effects_degraded = 1;\n"
        "        self.frame_plan(children, skipped, path, color, physical, attachments)\n",
        "        let _ = attachments;\n        self.work.effects_degraded = 1;\n"
        "        self.frame_plan(children, skipped, path, color, physical, &mut &[][..])\n")],
     [SC_STAY]),
    ("MS-111", "Đường P không vẽ gì lên `R` (chỉ chép nội dung cũ) dù bộ chọn báo P", [(PLAN,
        "            PlanPath::Partial(region) => self.push(draw(scene, Load::Load, region, reads)),\n",
        "            PlanPath::Partial(_) => {}\n")],
     [SC_FOUR]),
    # b6: the public option (MS-19 of 6.4) and the wiring of the public counter. MS-106 is above, in id order.
    ("MS-19", "Không hỗ trợ mà vẫn trả `true`", [(TARGETS,
        "    flags.contains(Flags::MULTISAMPLE_X4 | Flags::MULTISAMPLE_RESOLVE)\n",
        "    let _ = (flags, Flags::MULTISAMPLE_X4);\n    true\n")],
     [T_UNSUPPORTED, OM_UNSUPPORTED]),
    ("MS-112", "`FrameStats::effects_degraded` không được nối (luôn 0)", [(PROFILE,
        "            effects_degraded: pick(work.effects_degraded),\n",
        "            effects_degraded: pick(0),\n")],
     [M_COUNTS]),
    ("MS-113", "`FrameStats::effects_degraded` là số cộng dồn của `Diagnostics`, không phải của lần thử", [(CONTEXT,
        "            .saturating_add(work.effects_degraded);\n",
        "            .saturating_add(work.effects_degraded);\n"
        "        work.effects_degraded = diagnostics.effects_degraded;\n")],
     [M_COUNTS]),
    ("MS-114", "`Diagnostics::effects_degraded` chỉ đếm khi profiler bật", [(CONTEXT,
        "            .saturating_add(work.effects_degraded);\n",
        "            .saturating_add(if self.attempt_level.counts() { work.effects_degraded } else { 0 });\n")],
     [M_LEVEL]),
    ("MS-115", "Khung hạ mẫu cũng cộng vào `over_budget`", [(CONTEXT,
        "            .saturating_add(work.effects_degraded);\n",
        "            .saturating_add(work.effects_degraded);\n"
        "        diagnostics.over_budget += work.effects_degraded;\n")],
     [M_COUNTS]),
    ("MS-116", "Bộ vẽ offscreen bỏ qua `msaa` của cấu hình", [(OFFSCREEN,
        "        gpu.set_samples(config.msaa.samples());\n",
        "        gpu.set_samples(Msaa::Off.samples());\n")],
     [M_ALLOC, M_COUNTS]),
    ("MS-117", "Headless không truyền `msaa` cho bộ vẽ", [(HEADLESS,
        "                    .with_msaa(self.config.msaa);\n",
        "                    .with_msaa(Msaa::Off);\n")],
     [M_HEADLESS, OM_UNSUPPORTED]),
    ("MS-118", "Tạo bộ vẽ `X4` không hỏi adapter có hỗ trợ không", [(OFFSCREEN,
        "        if config.msaa != Msaa::Off {\n",
        "        if config.msaa != Msaa::Off && cfg!(any()) {\n")],
     [OM_UNSUPPORTED]),
    ("MS-119", "Bộ vẽ `Off` cũng đòi adapter có 4 mẫu", [(OFFSCREEN,
        "        if config.msaa != Msaa::Off {\n",
        "        if config.msaa != Msaa::Off || cfg!(all()) {\n")],
     [OM_UNSUPPORTED]),
    ("MS-120", "Chỉ đòi `MULTISAMPLE_X4`, không đòi resolve", [(TARGETS,
        "    flags.contains(Flags::MULTISAMPLE_X4 | Flags::MULTISAMPLE_RESOLVE)\n",
        "    flags.contains(Flags::MULTISAMPLE_X4)\n")],
     [T_UNSUPPORTED]),
    ("MS-121", "Chỉ đòi resolve, không đòi `MULTISAMPLE_X4`", [(TARGETS,
        "    flags.contains(Flags::MULTISAMPLE_X4 | Flags::MULTISAMPLE_RESOLVE)\n",
        "    flags.contains(Flags::MULTISAMPLE_RESOLVE)\n")],
     [T_UNSUPPORTED, OM_UNSUPPORTED]),
    ("MS-122", "`Error::Unsupported` không nêu tên adapter", [(TARGETS,
        "for target format {format:?} on adapter {adapter:?}\"\n",
        "for target format {format:?} on adapter {}\", adapter.len()\n")],
     [T_UNSUPPORTED, OM_UNSUPPORTED]),
    ("MS-123", "`Error::Unsupported` không nêu định dạng", [(TARGETS,
        "for target format {format:?} on adapter {adapter:?}\"\n",
        "for the target format ({} bytes) on adapter {adapter:?}\", size_of_val(&format)\n")],
     [T_UNSUPPORTED, OM_UNSUPPORTED]),
    ("MS-124", "`Msaa::default()` là `X4`", [(MSAA,
        "    #[default]\n    Off,\n", "    Off,\n"), (MSAA,
        "    X4,\n}\n", "    #[default]\n    X4,\n}\n")],
     [H_DEFAULT]),
    ("MS-125", "`OffscreenConfig::new()` bật `X4`", [(OFFSCREEN,
        "            msaa: Msaa::Off,\n", "            msaa: Msaa::X4,\n")],
     [H_DEFAULT]),
    ("MS-126", "`HeadlessConfig::new()` bật `X4`", [(HEADLESS,
        "            msaa: Msaa::Off,\n", "            msaa: Msaa::X4,\n")],
     [H_DEFAULT]),
    ("MS-127", "`OffscreenConfig::with_msaa` không đặt gì", [(OFFSCREEN,
        "        self.msaa = msaa;\n", "        let _ = msaa;\n        self.msaa = self.msaa;\n")],
     [H_OFFSCREEN]),
    ("MS-128", "`HeadlessConfig::with_msaa` không đặt gì", [(HEADLESS,
        "        self.msaa = msaa;\n", "        let _ = msaa;\n        self.msaa = self.msaa;\n")],
     [H_HEADLESS]),
    ("MS-129", "Pipeline 4 mẫu chỉ ghi 3 trong 4 mẫu", [(PIPELINE,
        "        count: samples,\n",
        "        count: samples,\n        mask: if samples == 1 { !0 } else { 0b0111 },\n")],
     [I_AB, I_SHAPES, I_GRADIENT, I_EMOJI, I_RTL, I_CLIP]),
    # b6 fix1 (Codex b6 round 1, and the red Windows job). MS-130 and MS-131 are invisible to a test that reads no stats
    # of the headless frames; MS-132 and MS-133 patch the rules of the clip tests themselves, because the 4-sample half
    # of those tests is skipped on home1 (known scissor leak).
    ("MS-130", "Khung headless thứ 24 (khung cuối của ca hạn mức thiếu) không đủ ngân sách cho attachment", [(HEADLESS,
        "        let list = commands.list.take().unwrap_or_default();\n",
        "        let list = commands.list.take().unwrap_or_default();\n"
        "        if attempt == 24 {\n"
        "            let held = renderer.resource_stats().gpu_bytes_held;\n"
        "            renderer.set_budget(ResourceBudget::new(held + 60_000, u64::MAX));\n"
        "        }\n")],
     [I_AB]),
    ("MS-131", "Khung headless ở `X4` báo thừa một pass", [(HEADLESS,
        "        (result.map(Some), work)\n",
        "        let extra = u32::from(self.config.msaa != Msaa::Off);\n"
        "        let passes = work.passes + extra;\n"
        "        (result.map(Some), FrameWork { passes, ..work })\n")],
     [I_AB]),
    ("MS-132", "Test clip nhận pixel `X4` lệch `Off` hai mã", [(CLIP,
        "    (0..4).all(|c| a[c].abs_diff(b[c]) <= 1)\n",
        "    (0..4).all(|c| a[c].abs_diff(b[c]) <= 2)\n")],
     [C_JUDGE]),
    ("MS-133", "Kết quả dò scissor của adapter đầu tiên dùng cho mọi adapter", [(COMMON,
        "        if let Some((_, known)) = self.0.iter().find(|(known, _)| known == id) {\n",
        "        if let Some((_, known)) = self.0.iter().find(|(known, _)| known == id || cfg!(all())) {\n")],
     [C_PROBE]),
    # b7: the window path. MS-20 is the id of 6.4; the extra ids follow MS-133.
    ("MS-20", "Đích trung gian `PostMultiplied` từ chối trước khi thả ô rảnh", [(UNPREMULTIPLY,
        "        while over(gpu) && gpu.release_next_idle() > 0 {}\n",
        "")],
     [W_STAGING]),
    ("MS-134", "Cửa sổ `X4` không hỏi khả năng 4 mẫu của định dạng", [(SURFACE,
        "    if msaa != Msaa::Off {\n",
        "    if msaa != Msaa::Off && cfg!(any()) {\n")],
     [W_FORMAT]),
    ("MS-135", "Cửa sổ hỏi khả năng của định dạng offscreen thay vì định dạng bề mặt", [(SURFACE,
        "            surface_features(adapter, format),\n",
        "            surface_features(adapter, wgpu::TextureFormat::Rgba8UnormSrgb),\n")],
     [W_FORMAT]),
    ("MS-136", "Cửa sổ không đặt số mẫu của cấu hình", [(SURFACE,
        "    gpu.set_samples(msaa.samples());\n",
        "    gpu.set_samples(Msaa::Off.samples());\n")],
     [W_FORMAT]),
    ("MS-137", "Đường cửa sổ không gọi `finish_attachments` sau error scope", [(SURFACE,
        "    gpu.finish_attachments(scope_failed);\n",
        "")],
     [W_FAILED]),
    ("MS-138", "Đích trung gian thả mọi ô rảnh (cả texture viewport) dù thả attachment là đủ", [(UNPREMULTIPLY,
        "        while over(gpu) && gpu.release_next_idle() > 0 {}\n",
        "        if over(gpu) {\n            gpu.release_idle_viewports();\n        }\n")],
     [W_STAGING]),
    ("MS-139", "Đích trung gian thả ô rảnh rồi vẫn từ chối", [
        (UNPREMULTIPLY,
         "        while over(gpu) && gpu.release_next_idle() > 0 {}\n        if over(gpu) {\n",
         "        let short = over(gpu);\n        while over(gpu) && gpu.release_next_idle() > 0 {}\n        if short {\n"),
        (UNPREMULTIPLY,
         "            if over(gpu) {\n                return None;\n",
         "            if short {\n                return None;\n")],
     [W_STAGING]),
    ("MS-140", "Byte mỗi pixel của đích trung gian lùi về 4 khi định dạng không có số byte", [(UNPREMULTIPLY,
        "    Ok(output_format(format)?.bytes_per_pixel())\n",
        "    Ok(output_format(format).map_or(4, |f| f.bytes_per_pixel()))\n")],
     [W_BYTES]),
    ("MS-141", "Bề mặt `PostMultiplied` ở `X4` vẽ thẳng lên bề mặt, bỏ qua đích trung gian", [(UNPREMULTIPLY,
        "        let overflowed = gpu.draw(&staging, color, list, text_system, scale, physical);\n",
        "        let into = if gpu.msaa.samples() == 4 { target } else { &staging };\n"
        "        let overflowed = gpu.draw(into, color, list, text_system, scale, physical);\n")],
     [W_POST]),
    ("MS-142", "`WindowConfig::with_msaa` không đổi trường", [(EVENT,
        "        self.msaa = msaa;\n",
        "        let _ = msaa;\n")],
     [H_WINDOW]),
    ("MS-143", "`WindowConfig` mặc định `X4`", [(EVENT,
        "            msaa: Msaa::Off,\n",
        "            msaa: Msaa::X4,\n")],
     [H_DEFAULT]),
    # b7 fix1 (Codex b7 round 1): no test opened a window, so a `platform` that passed `Off` stayed green.
    ("MS-144", "`platform` tạo bộ vẽ cửa sổ bằng `Msaa::Off` thay vì `WindowConfig::msaa`", [(PLATFORM,
        "Renderer::new(window.clone(), (size.width, size.height), self.config.msaa)?;\n",
        "Renderer::new(window.clone(), (size.width, size.height), crate::graphics::msaa::Msaa::Off)?;\n")],
     [W_PLATFORM]),
    # b8: the random suite and the CPU edge reference. Each mutant is new (a site or a change no earlier id has).
    ("MS-145", "Nhánh N3 (`ReleaseIdleAndScene`) vẽ 1 mẫu", [(SAMPLES,
        "            Self::Keep | Self::ReleaseIdle | Self::ReleaseIdleAndScene => requested,\n",
        "            Self::ReleaseIdleAndScene => 1,\n"
        "            Self::Keep | Self::ReleaseIdle => requested,\n")],
     [RS_RANDOM]),
    ("MS-146", "Nhánh N2 cũng thả `R`", [(DRAW,
        "            SampleChoice::ReleaseIdle => self.release_idle_viewports(),\n",
        "            SampleChoice::ReleaseIdle => {\n"
        "                self.release_idle_viewports();\n"
        "                self.scene_hold().shed_scene();\n"
        "            }\n")],
     [RS_RANDOM]),
    ("MS-147", "Phép nhận chỗ khi `R` sống không thả ô rảnh nào", [(RETAINED,
        "        targets.release_next_idle(pins)\n",
        "        let _ = (targets, pins);\n        0\n")],
     [RS_RANDOM, IB_CELL]),
    ("MS-148", "Hạ mẫu chỉ đếm khi khung có attachment của viewport", [(DRAW,
        "                self.release_idle_attachments();\n                self.work.effects_degraded = 1;\n",
        "                self.release_idle_attachments();\n"
        "                self.work.effects_degraded = u64::from(attachments.len() > 1);\n")],
     [RS_RANDOM]),
    ("MS-149", "Tham chiếu CPU đặt mẫu 0 ở (2, 6) thay vì (6, 2)", [(GOLDEN_CPU,
        "[(6, 2), (14, 6), (2, 10), (10, 14)];\n",
        "[(2, 6), (14, 6), (2, 10), (10, 14)];\n")],
     [GC_MASKS, MP_EDGES]),
    ("MS-150", "Tham chiếu CPU resolve sRGB bằng trung bình trên mã", [(GOLDEN_CPU,
        "            encoded * 255.0\n",
        "            mean * 255.0\n")],
     [GC_LEVELS, GC_EXACT, MP_CONSTANTS]),
    ("MS-151", "Tham chiếu CPU đo vị trí mẫu theo 1/8 pixel", [(GOLDEN_CPU,
        "pub(crate) const SAMPLE_UNIT: i64 = 16;\n",
        "pub(crate) const SAMPLE_UNIT: i64 = 8;\n")],
     [MP_EDGES]),
    # b8 fix1: RS_ZONE kills these two on every adapter; RS_RANDOM only where the leak zone is used (`LEAK_ONLY`).
    ("MS-152", "Bộ ngẫu nhiên không trừ pixel nào trên adapter lọt scissor", [(RANDOM_SUITE,
        "            mark(x, y0 - 1);\n",
        "            let _ = (x, y0);\n"),
        (RANDOM_SUITE, "            mark(x0 - 1, y);\n", "            let _ = (x0, y);\n")],
     [RS_ZONE, RS_RANDOM]),
    ("MS-153", "Vùng trừ của bộ ngẫu nhiên dời xuống một hàng (hàng trên cùng của scissor thay vì hàng kề trên)",
     [(RANDOM_SUITE, "            mark(x, y0 - 1);\n", "            mark(x, y0);\n")],
     [RS_ZONE, RS_RANDOM]),
    ("MS-154", "Tham chiếu CPU coi mẫu nằm đúng trên cạnh là được phủ (không bỏ ca hoà)", [(GOLDEN_CPU,
        "            (false, true) => None,\n",
        "            (false, true) => Some(true),\n")],
     [GC_MASKS]),
    # b8 fix1 (Codex b8 round 1). The GPU edge test draws the polygon the CPU returns, so only a CPU test with a mask
    # computed by hand sees MS-155; the random suite never sees MS-156, MS-157 (a wider zone or a looser exception only
    # excuses more), so CPU tests of the zone and of the exception are their oracles.
    ("MS-155", "Nửa mặt phẳng của tham chiếu CPU bỏ góc nằm trên đường cắt (hai đầu mút cùng một cạnh)", [(GOLDEN_CPU,
        "        points.extend(corners.into_iter().filter(|&c| edge(p, q, c) >= 0));\n",
        "        points.extend(corners.into_iter().filter(|&c| edge(p, q, c) > 0));\n")],
     [GC_SIDE]),
    ("MS-156", "Vùng trừ của bộ ngẫu nhiên rộng hơn: thêm cả hàng trên cùng của scissor", [(RANDOM_SUITE,
        "            mark(x, y0 - 1);\n",
        "            mark(x, y0 - 1);\n            mark(x, y0);\n")],
     [RS_ZONE]),
    ("MS-157", "Bộ ngẫu nhiên tha mọi lệch trong vùng trừ (không đòi độ phủ một phần)", [(RANDOM_SUITE,
        "    } else if in_zone && leak_like(off, x4) {\n",
        "    } else if in_zone {\n")],
     [RS_PIXEL]),
]

# (mutant id, oracle) runs that only apply where the base run of that oracle saw the known scissor leak: the mutant only
# changes the leak zone of the random suite, and on a clean adapter the suite excuses nothing, so the mutant cannot change
# its result there (6.4). The kit reads the probe verdict of the base run (`probe_verdict`): `KnownLeak` ⇒ the run must be
# KILLED; `Clean` ⇒ NOT_APPLICABLE, not run, KIT_STATUS unaffected; anything else ⇒ INFRA_ERROR. Every such mutant also
# has an oracle that does not depend on the adapter (`test_classify.py`).
LEAK_ONLY = {("MS-152", RS_RANDOM), ("MS-153", RS_RANDOM)}
PROBE_RE = re.compile(r"^MEASURED msaa-random test=\S+ .*? probe=\[([^\]]*)\]", re.M)


def probe_verdict(out):
    """`KnownLeak` or `Clean` if every probe of the random suite's final `MEASURED` line in `out` says so, else None
    (no such line, mixed or other verdicts)."""
    m = PROBE_RE.search(out)
    if not m:
        return None
    verdicts = set(re.findall(r'"([^"]*)"', m.group(1)))
    return verdicts.pop() if verdicts in ({"KnownLeak"}, {"Clean"}) else None


def applicability(mid, oracle, probes):
    """`run` (the oracle must be KILLED), `not_applicable` or `infra` for the run of `oracle` on mutant `mid`, given
    `probes`: {oracle: probe verdict of its base run}."""
    if (mid, oracle) not in LEAK_ONLY:
        return "run"
    return {"KnownLeak": "run", "Clean": "not_applicable"}.get(probes.get(oracle), "infra")

VERDICTS = ["PASS", "KILLED", "SURVIVED", "BUILD_ERROR", "TIMEOUT", "INFRA_ERROR", "NOT_APPLICABLE"]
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
# own file). A panic is test code only there: every oracle lives in one of them, or calls `HELPER_FILES`.
TEST_FILES = (
    f"{ENG}/src/gpu/plan/tests.rs",
    f"{ENG}/src/gpu/targets/tests.rs",
    f"{ENG}/src/gpu/format_tests.rs",
    f"{ENG}/src/gpu/pipeline_tests.rs",
    f"{ENG}/src/offscreen/msaa_tests.rs",
    f"{ENG}/src/offscreen/msaa_budget_tests.rs",
    f"{ENG}/src/gpu/samples/tests.rs",
    f"{ENG}/src/gpu/admit/attachment_tests.rs",
    f"{ENG}/src/offscreen/msaa_scene_tests.rs",
    f"{ENG}/src/gpu/retained/tests.rs",
    f"{ENG}/tests/offscreen/msaa.rs",
    f"{ENG}/tests/api_hygiene.rs",
    f"{ENG}/tests/offscreen/rt1_ab.rs",
    f"{ENG}/tests/offscreen/paint.rs",
    f"{ENG}/tests/offscreen.rs",
    f"{ENG}/tests/text_color.rs",
    f"{ENG}/tests/text_rtl_golden.rs",
    f"{ENG}/tests/clip.rs",
    f"{ENG}/tests/common/golden.rs",
    f"{ENG}/src/gpu/window_msaa_tests.rs",
    f"{ENG}/src/offscreen/msaa_random_tests.rs",
    f"{ENG}/src/offscreen/idle_budget_tests.rs",
    f"{ENG}/src/graphics/golden_cpu.rs",
    f"{ENG}/src/gpu/msaa_probe_tests.rs",
)
# Files of `TEST_FILES` that hold no oracle, only assertions the oracles call.
HELPER_FILES = (f"{ENG}/tests/common/golden.rs",)
# Test binary → (file of the oracles of each module prefix). Checked against the real tree by `test_classify.py`.
ORACLE_SOURCES = {
    ("lib", P): f"{ENG}/src/gpu/plan/tests.rs",
    ("lib", T): f"{ENG}/src/gpu/targets/tests.rs",
    ("lib", F): f"{ENG}/src/gpu/format_tests.rs",
    ("lib", PT): f"{ENG}/src/gpu/pipeline_tests.rs",
    ("lib", OM): f"{ENG}/src/offscreen/msaa_tests.rs",
    ("lib", OB): f"{ENG}/src/offscreen/msaa_budget_tests.rs",
    ("lib", S): f"{ENG}/src/gpu/samples/tests.rs",
    ("lib", A): f"{ENG}/src/gpu/admit/attachment_tests.rs",
    ("lib", SC): f"{ENG}/src/offscreen/msaa_scene_tests.rs",
    ("lib", R): f"{ENG}/src/gpu/retained/tests.rs",
    ("lib", W): f"{ENG}/src/gpu/window_msaa_tests.rs",
    ("lib", RS): f"{ENG}/src/offscreen/msaa_random_tests.rs",
    ("lib", IB): f"{ENG}/src/offscreen/idle_budget_tests.rs",
    ("lib", GC): f"{ENG}/src/graphics/golden_cpu.rs",
    ("lib", MP): f"{ENG}/src/gpu/msaa_probe_tests.rs",
    ("offscreen", M): f"{ENG}/tests/offscreen/msaa.rs",
    ("api_hygiene", ""): f"{ENG}/tests/api_hygiene.rs",
    ("offscreen", "rt1_ab::"): f"{ENG}/tests/offscreen/rt1_ab.rs",
    ("offscreen", "paint::"): f"{ENG}/tests/offscreen/paint.rs",
    ("offscreen", ""): f"{ENG}/tests/offscreen.rs",
    ("text_color", ""): f"{ENG}/tests/text_color.rs",
    ("text_rtl_golden", ""): f"{ENG}/tests/text_rtl_golden.rs",
    ("clip", ""): f"{ENG}/tests/clip.rs",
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
    without an adapter fails instead of printing `SKIPPED` and passing. `MACON_UPDATE_GOLDEN` never reaches the child:
    with it the golden oracles would overwrite the reference images instead of only comparing with them."""
    env = dict(os.environ, MACON_REQUIRE_GPU="1")
    env.pop("MACON_UPDATE_GOLDEN", None)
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
    """Verdict of one oracle run (printed with its details)."""
    return run_out(label, oracle, timeout, mutated)[0]


def run_out(label, oracle, timeout, mutated):
    """(verdict, output) of one oracle run, printed like `run`."""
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
    return verdict, out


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
    print(KIT_IDS)
    if only is not None:
        print(f"=== ONLY {','.join(m[0] for m in mutants)}")
    print(f"=== BASE (timeout {timeout} s per run)")
    probes = {}
    leak_oracles = {o for _, o in LEAK_ONLY}
    for oracle in oracles:
        verdict, out = run_out("BASE", oracle, timeout, mutated=False)
        if verdict != "PASS":
            print(f"BASE {verdict} {oracle[1]}")
            status = 1
        if oracle in leak_oracles:
            probes[oracle] = probe_verdict(out)
            print(f"PROBE {oracle[1]}: {probes[oracle]}")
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
                applies = applicability(mid, oracle, probes)
                if applies == "run":
                    verdict = run(mid, oracle, timeout, mutated=True)
                elif applies == "not_applicable":
                    verdict = "NOT_APPLICABLE"
                    print(f"--- {mid} {oracle[1]}: exit -1, ran=False, verdict={verdict} (base run saw a clean adapter: "
                          "the leak zone excuses nothing there, so this mutant cannot change the result)")
                else:
                    verdict = "INFRA_ERROR"
                    print(f"--- {mid} {oracle[1]}: exit -1, ran=False, verdict={verdict} (no probe verdict in the base "
                          f"run: {probes.get(oracle)!r})")
                results.append((oracle[1], verdict))
                if verdict not in ("KILLED", "NOT_APPLICABLE"):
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
    with an old id (`RENAMED`, logs before msaab1-fix1, which have no `KIT_IDS` line) is read as its current id."""
    blocks, status, key = {}, None, None
    head_re = re.compile(r"^--- (\S+) (\S+): exit (-?\d+), ran=(True|False), verdict=(\w+)")
    with open(path, encoding="utf-8", errors="replace") as f:
        text = f.read()
    renamed = {} if KIT_IDS in text.splitlines() else RENAMED
    for line in text.splitlines():
        m = head_re.match(line)
        if m:
            key = (renamed.get(m.group(1), m.group(1)), m.group(2))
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


def past_runs(blocks):
    """[(id, description, test name)] of the mutant runs of a log that the current kit does not predict: ids in
    `RETIRED`, or an oracle the mutant no longer has. The report lists them, so its totals are those of its rows."""
    now = {(mid, oracle[1]) for mid, _, _, oracles in MUTANTS for oracle in oracles}
    known = {**{mid: desc for mid, desc, _, _ in MUTANTS}, **RETIRED}
    return [(mid, f"{known.get(mid, 'không rõ')} (lượt cũ, không còn trong kit)", name)
            for mid, name in blocks if mid != "BASE" and (mid, name) not in now]


def report(path):
    """Markdown: every mutant with its exact patches, commands and the verdict recorded in the log `path`, then the
    runs of the log that are no longer in the kit (`past_runs`)."""
    blocks, status = parse_log(path)
    past = past_runs(blocks)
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
    out += [f"| {mid} | {desc} | `{name}` | `{blocks[(mid, name)][2]}` |" for mid, desc, name in past]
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
    for mid, desc, name in past:
        code, ran, verdict, lines = blocks[(mid, name)]
        out += [f"### {mid}: {desc}", "",
                f"- `{name}`: **{verdict}**, exit {code}, chạy 1 test: {'có' if ran else 'không'}.", ""]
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
