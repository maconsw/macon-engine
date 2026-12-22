"""SHADOW-b mutation kit (WP-SHADOW 4.5), kept in the repo so the patches can be checked against the report.

Same rules and verdicts as `changes/WP-GRAD-mutations/run.py` (copied; differs in the targets, the mutants and
the comparison-helper case of KILLED below).

Run from the root of a COPY of the worktree (e.g. the home1 build dir made by `remote-check.sh`), never from
the worktree itself: mutants patch source files in place (restored in `finally`). The kit refuses to run in a
directory that has `.git` (a checkout or worktree). It never deletes anything: cleaning the copy is the
launcher's job (`remote-check.sh` deletes `target`, old copies are removed by its age sweep).

    python3 changes/WP-SHADOW-mutations/run.py > mut.log      # run (needs a GPU adapter: lavapipe is fine)
    python3 changes/WP-SHADOW-mutations/run.py --report mut.log  # Markdown table from the kit + a run log

1. Base: every oracle test must be PASS on the unmutated tree.
2. Each mutant: check EVERY patch site in memory first (literal replace, exactly one match per site, applied in
   order), only then write the files; run each PREDICTED oracle test alone (`--exact`, with a timeout); restore
   the original bytes in `finally` and check them.
3. Each oracle run gets one verdict (`classify`):
   - KILLED: exit 101, exactly that one test ran and FAILED, and its test thread panicked at
     (a) a line of TEST code (a test file `*_tests.rs`, `tests.rs`, `tests/`, or below the `#[cfg(test)] mod
         tests {` of a source file) whose code (comment stripped) invokes an assert macro (`assert!`,
         `assert_eq!`, `assert_ne!`, `debug_assert*!`), or
     (b) one of the comparison `panic!` sites listed in `COMPARISON_PANICS` (file, function, text of the panic
         and the next two lines): the image comparison of CPU-REF `assert_matches_reference` and the plan
         comparison of `check_case` in `gpu/shadow/tests.rs`. Added after the first run (`shb-mut1`) classified
         10 real comparison failures of those helpers as INFRA_ERROR; narrowed after Codex shadowb-r1 (ý 2): any
         other `panic!` of a test file (e.g. `renderer()`'s `Err(e) => panic!("{e}")`) is NOT a comparison;
   - INFRA_ERROR first, whatever the panic site, when the panic message says the GPU could not be set up
     (`GPU_INIT_MARKERS`: `Error::NoAdapter`/`Error::Device`/`Error::DeviceLost` display text);
   - SURVIVED: exactly that one test ran and passed;
   - PASS: same as SURVIVED, on the base tree;
   - BUILD_ERROR: rustc errors, or a shader/wgpu validation panic;
   - TIMEOUT: the run exceeded `--timeout` seconds (process group killed);
   - INFRA_ERROR: anything else (test not found, SKIPPED, GPU setup failure, panic outside an assertion of test
     code or a listed comparison site, `unwrap`/`expect`, unexpected exit code).

Self-test of `classify` (no cargo, no GPU): `python -m unittest discover -s changes/WP-SHADOW-mutations -p
"test_*.py"` from the repo root.
4. Print a table; KIT_STATUS=0 only if every base run is PASS and every predicted oracle run is KILLED.

Predictions are written below BEFORE the run (the `oracles` list of each mutant). The random test
(`offscreen::shadow_random_tests`) uses its own copies of the domain constants and its own f64 model with 16
segments, so mutating `shadow.rs` or `shadow.wgsl` does not move its reference.
"""
import os
import re
import signal
import subprocess
import sys
import time

ENG = "crates/macon-engine"
SHADER = f"{ENG}/src/gpu/shadow.wgsl"
SHADOW = f"{ENG}/src/gpu/shadow.rs"
DRAW = f"{ENG}/src/gpu/draw.rs"
EFFECT = f"{ENG}/src/graphics/effect.rs"

# Default per-oracle timeout (s): covers rebuilding the lib test binary after a patch plus the slowest test
# (the random test takes about 25 s on home1 with lavapipe).
DEFAULT_TIMEOUT = 1200

# Oracle tests: (binary, exact path). Every oracle is in the lib test binary.
L_SKIP = ("lib", "gpu::shadow::tests::skip_conditions_follow_the_adr")
L_GEOM = ("lib", "gpu::shadow::tests::geometry_uses_scaled_spread_offset_and_radius")
L_BOUNDS = ("lib", "gpu::shadow::tests::effect_chain_bounds_by_hand")
L_BELOW = ("lib", "gpu::shadow::tests::shadow_outside_the_bounds_is_below_one_level")
L_CLAMPED = ("lib", "gpu::shadow::tests::codex_r2_extreme_offsets_draw_the_clamped_shadow")
L_DOMAIN = ("lib", "gpu::shadow::tests::out_of_domain_inputs_follow_the_table")
L_CSS = ("lib", "graphics::effect::tests::css_halves_the_blur_and_matches_new")
L_TEXT = ("lib", "gpu::pipeline::tests::shadow_fragment_reads_no_interpolated_varying")
O_SHARP = ("lib", "offscreen::shadow_tests::sharp_rect_outer_shadow_matches_the_closed_form")
O_ROUND = ("lib", "offscreen::shadow_tests::rounded_rect_outer_shadow_matches_the_reference")
O_SPREAD = ("lib", "offscreen::shadow_tests::outer_shadow_spread_offset_and_color_match_the_reference")
O_INNER = ("lib", "offscreen::shadow_tests::inner_shadow_matches_the_reference")
O_X11 = ("lib", "offscreen::shadow_tests::x11_sharp_shadows_and_skips")
O_X4 = ("lib", "offscreen::shadow_tests::x4_budget_drops_shadows_but_keeps_the_shape")
O_ORDER = ("lib", "offscreen::shadow_tests::shadow_then_paint_fallback_order_at_the_budget_edge")
O_DAMAGE = ("lib", "offscreen::shadow_tests::shadow_changes_are_damaged_and_r_matches_direct")
O_EDGE = ("lib", "offscreen::shadow_tests::large_shapes_at_the_domain_edge_match_the_reference")
O_RANDOM = ("lib", "offscreen::shadow_random_tests::random_shadows_match_the_reference")

ALL_ORACLES = [L_SKIP, L_GEOM, L_BOUNDS, L_BELOW, L_CLAMPED, L_DOMAIN, L_CSS, L_TEXT, O_SHARP, O_ROUND, O_SPREAD,
               O_INNER, O_X11, O_X4, O_ORDER, O_DAMAGE, O_EDGE, O_RANDOM]

# (id, description, [(file, old, new)], predicted oracles)
MUTANTS = [
    ("H1", "erf: bỏ hệ số 1/√2 (Φ sai thang)", [(SHADER,
        "    let x = min(abs(z), SHADOW_PHI_LIMIT) * 0.70710678;",
        "    let x = min(abs(z), SHADOW_PHI_LIMIT);")],
     [O_SHARP, O_RANDOM]),
    ("H2", "σ không nhân scale", [(SHADOW,
        "    let sigma = (shadow.sigma * scale).min(PARAM_CLAMP_PX as f32);",
        "    let sigma = shadow.sigma.min(PARAM_CLAMP_PX as f32);")],
     [L_GEOM, O_RANDOM]),
    ("H3", "offset đảo dấu", [(SHADOW,
        "    let (dx, dy) = (param(shadow.offset.x), param(shadow.offset.y));",
        "    let (dx, dy) = (-param(shadow.offset.x), -param(shadow.offset.y));")],
     [L_GEOM, O_SPREAD, O_RANDOM]),
    ("H4", "spread bóng ngoài đảo dấu", [(SHADOW,
        "        ShadowKind::Outer => param(shadow.spread),",
        "        ShadowKind::Outer => -param(shadow.spread),")],
     [L_GEOM, O_SPREAD, O_RANDOM]),
    ("H5", "bóng ngoài không bị cắt trong hình", [(SHADER,
        "        clip = 1.0 - clamp(0.5 - d, 0.0, 1.0);",
        "        clip = 1.0;")],
     [O_RANDOM]),
    ("H6", "bóng trong dùng mặt nạ thay phần bù", [(SHADER,
        "        cover = (1.0 - mask) * clip;",
        "        cover = mask * clip;")],
     [O_INNER, O_RANDOM]),
    ("H7", "bỏ dải góc (điều kiện r đảo)", [(SHADER,
        "    if r > 0.0 {\n        v = v + shadow_band(",
        "    if r < 0.0 {\n        v = v + shadow_band(")],
     [O_ROUND, O_RANDOM]),
    ("H8", "cầu phương 1 đoạn thay 8", [(SHADER,
        "const SHADOW_SEGMENTS: u32 = 8u;",
        "const SHADOW_SEGMENTS: u32 = 1u;")],
     [O_ROUND, O_RANDOM]),
    ("H9", "css: σ = blur thay blur / 2", [(EFFECT,
        "            sigma: blur / 2.0,",
        "            sigma: blur,")],
     [L_CSS]),
    ("H10", "tầm quad 1σ thay 3σ", [(SHADOW,
        "const REACH_SIGMAS: f32 = 3.0;",
        "const REACH_SIGMAS: f32 = 1.0;")],
     [L_BOUNDS, L_BELOW, O_RANDOM]),
    ("H11", "bán kính bóng ngoài bỏ spread (r thay r + s)", [(SHADOW,
        "        let rho2 = (2 * (r + grow)).max(0).min(tw.min(th));",
        "        let rho2 = (2 * (r + if kind == ShadowKind::Outer { 0 } else { grow })).max(0).min(tw.min(th));")],
     [L_GEOM, O_RANDOM]),
    ("H12", "bán kính lỗ r + s thay r − s", [(SHADOW,
        "        let rho2 = (2 * (r + grow)).max(0).min(tw.min(th));",
        "        let rho2 = (2 * (r + if kind == ShadowKind::Inner { -grow } else { grow })).max(0).min(tw.min(th));")],
     [L_GEOM, O_INNER, O_RANDOM]),
    ("H13", "màu bóng không nhân alpha", [(SHADOW,
        "        color: [cr * ca, cg * ca, cb * ca, ca],",
        "        color: [cr, cg, cb, ca],")],
     [L_GEOM, O_SPREAD, O_RANDOM]),
    ("H14", "không bỏ bóng đồng nhất (Identity)", [(SHADOW,
        "    if sharp && shadow.offset.x == 0.0 && shadow.offset.y == 0.0 && shadow.spread <= 0.0 {",
        "    if false && sharp && shadow.offset.x == 0.0 && shadow.offset.y == 0.0 && shadow.spread <= 0.0 {")],
     [L_SKIP, O_X11]),
    ("H15", "bỏ cả bóng mờ không offset/spread (thiếu `sharp &&`)", [(SHADOW,
        "    if sharp && shadow.offset.x == 0.0 && shadow.offset.y == 0.0 && shadow.spread <= 0.0 {",
        "    if shadow.offset.x == 0.0 && shadow.offset.y == 0.0 && shadow.spread <= 0.0 {")],
     [L_SKIP, O_X11, O_RANDOM]),
    ("H16a", "lùi ngân sách không đếm effects_skipped", [(DRAW,
        "                self.acct.diagnostics.effects_skipped += count;\n",
        "")],
     [O_X4, O_ORDER]),
    ("H16b", "lùi ngân sách không đếm budget_fallbacks", [(DRAW,
        "                self.shadow.record_budget_fallback(count);\n",
        "")],
     [O_X4, O_ORDER]),
    ("H17", "damage của hình có bóng chỉ phủ hình", [(DRAW,
        "                (Some(_), true) => bounds.paint(clip_box),",
        "                (Some(_), true) => quad_box(bounds.shape, clip_box),")],
     [O_DAMAGE]),
    ("H18", "toạ độ cục bộ nội suy từ đỉnh (varying)", [
        (SHADER,
         "    @location(4) @interpolate(flat) kind: f32,\n};",
         "    @location(4) @interpolate(flat) kind: f32,\n    @location(5) local: vec2<f32>,\n};"),
        (SHADER,
         "    out.kind = inst.extra.z;\n",
         "    out.kind = inst.extra.z;\n    out.local = pos - (inst.shape.xy + inst.shape.zw * 0.5);\n"),
        (SHADER,
         "    let local_shape = p - (in.shape.xy + shape_half);",
         "    let local_shape = in.local;")],
     [L_TEXT]),
    ("H19", "bóng trong không chừa viền", [(SHADER,
        "        clip = clamp(0.5 - (d + in.params.w), 0.0, 1.0);",
        "        clip = clamp(0.5 - d, 0.0, 1.0);")],
     [O_INNER, O_RANDOM]),
    ("H20", "cận kẹp tham số 2^15 thay 2^14", [(SHADOW,
        "pub(super) const PARAM_CLAMP_PX: f64 = 16_384.0;",
        "pub(super) const PARAM_CLAMP_PX: f64 = 32_768.0;")],
     [L_CLAMPED, O_RANDOM]),
    ("H21", "cận miền hình 2^14 thay 2^15", [(SHADOW,
        "pub(super) const SHAPE_DOMAIN_PX: f64 = 32_768.0;",
        "pub(super) const SHAPE_DOMAIN_PX: f64 = 16_384.0;")],
     [L_DOMAIN, O_EDGE, O_RANDOM]),
    # Codex shadowb-r1 ý 5: GPU bỏ bóng của ca tín hiệu thấp (bóng màu alpha < 0,1, khoảng 4 % số bóng của test
    # ngẫu nhiên) mà vẫn vẽ hình. Test ngẫu nhiên đòi mỗi ca có tín hiệu bóng > 2 × dung sai nên phải đỏ.
    ("H22", "bỏ bóng tín hiệu thấp: alpha < 0,1 coi như trong suốt", [(SHADOW,
        "    if alpha.is_nan() || alpha <= 0.0 {",
        "    if alpha.is_nan() || alpha < 0.1 {")],
     [O_RANDOM]),
]

VERDICTS = ["PASS", "KILLED", "SURVIVED", "BUILD_ERROR", "TIMEOUT", "INFRA_ERROR"]
# Panic messages of a shader or wgpu validation failure: the mutant did not build, it was not caught by a test.
VALIDATION_MARKERS = ("Validation Error", "wgpu error", "Shader validation", "naga::", "Parse error")
# Panic messages of a GPU that could not be set up or was lost (`Display` of `Error::NoAdapter`, `Error::Device` and
# `Error::DeviceLost`): the test did not compare anything.
GPU_INIT_MARKERS = ("no suitable GPU adapter", "NoAdapter", "GPU device: ", "GPU device lost: ")
# An assert macro invocation (in code, after stripping a `//` comment).
ASSERT_RE = re.compile(r"\b(?:debug_)?assert(?:_eq|_ne)?!\s*[(\[{]")
# Comparison `panic!` sites counted as KILLED: (file, enclosing function, text that must appear in the panic line
# or the two lines after it). Every other explicit `panic!` is not a comparison.
COMPARISON_PANICS = [
    (f"{ENG}/src/graphics/shadow_ref.rs", "assert_matches_reference", '"lệch {}/255 > dung sai {}/255 tại'),
    (f"{ENG}/src/graphics/shadow_ref.rs", "assert_matches_reference", '"kích thước ảnh {width}x{height} khác'),
    (f"{ENG}/src/gpu/shadow/tests.rs", "check_case", 'panic!("{}: {why}", at());'),
]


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
        return "INFRA_ERROR", "test printed SKIPPED (no adapter?)"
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
    path, line, message = site
    if any(m in l for l in message[1:] for m in VALIDATION_MARKERS):
        return "BUILD_ERROR", f"validation panic at {path}:{line}"
    if any(m in l for l in message[1:] for m in GPU_INIT_MARKERS):
        return "INFRA_ERROR", f"GPU setup failed (panic at {path}:{line}): {message[1].strip()[:80]}"
    if code != 101:
        return "INFRA_ERROR", f"unexpected exit {code} (crash?)"
    if not path.startswith(f"{ENG}/"):
        return "INFRA_ERROR", f"panic outside macon-engine at {path}:{line}"
    text = source_line(path, line)
    if ASSERT_RE.search(text.split("//")[0]):
        if in_test_code(path, line):
            return "KILLED", f"assertion at {path}:{line}"
        return "INFRA_ERROR", f"assertion outside test code at {path}:{line}"
    fn_name = enclosing_fn(path, line)
    if "panic!(" in text:
        window = "\n".join(source_line(path, n) for n in (line, line + 1, line + 2))
        for site_path, site_fn, marker in COMPARISON_PANICS:
            if path == site_path and fn_name == site_fn and marker in window:
                return "KILLED", f"comparison panic! of `{fn_name}` at {path}:{line}"
    return "INFRA_ERROR", f"panic at {path}:{line} (fn `{fn_name}`) is not an assertion: {text.strip()[:80]}"


def enclosing_fn(path, line):
    """Name of the nearest `fn` at or above line `line` (1-based) of `path`, or ""."""
    try:
        lines = read(path).split("\n")[:line]
    except OSError:
        return ""
    for text in reversed(lines):
        m = re.match(r"\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+(\w+)", text)
        if m:
            return m.group(1)
    return ""


def is_test_file(path):
    return path.endswith("_tests.rs") or path.endswith("/tests.rs") or "/tests/" in path


def in_test_code(path, line):
    """Line `line` (1-based) of `path` is test code: a test file, or below a `#[cfg(test)]` + `mod tests {`."""
    if is_test_file(path):
        return True
    try:
        lines = read(path).split("\n")[:line]
    except OSError:
        return False
    return any(lines[i].strip() == "#[cfg(test)]" and lines[i + 1].strip() == "mod tests {"
               for i in range(len(lines) - 1))


def run(label, oracle, timeout, mutated):
    started = time.time()
    proc = subprocess.Popen(test_cmd(oracle), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                            encoding="utf-8", errors="replace", env=dict(os.environ, MACON_REQUIRE_GPU="1"),
                            start_new_session=True)
    timed_out = False
    try:
        out, _ = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        timed_out = True
        # cargo and the test binary share the new session: kill the whole group, not only cargo.
        if hasattr(os, "killpg"):
            os.killpg(proc.pid, signal.SIGKILL)
        else:
            proc.kill()
        out, _ = proc.communicate()
    verdict, reason = classify(out, proc.returncode, timed_out, oracle[1], mutated)
    ran = "running 1 test" in out
    lines = [l for l in out.splitlines()
             if l.startswith("MEASURED") or "panicked" in l or l.startswith("test result")
             or l.startswith("error") or "SKIPPED" in l]
    site = panic_site(out, oracle[1])
    msg = site[2] if site else []
    print(f"--- {label} {oracle[1]}: exit {proc.returncode}, ran={ran}, verdict={verdict} ({reason}), "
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
    out += ["## Lượt nền (cây không đột biến)", ""]
    out += ["| oracle | nhị phân | exit | chạy 1 test | loại | dòng `test result` |", "|---|---|---:|---|---|---|"]
    for binary, name in ALL_ORACLES:
        code, ran, verdict, lines = blocks.get(("BASE", name), (None, False, "KHÔNG CHẠY", []))
        result = next((l for l in lines if l.startswith("test result")), "—")
        out.append(f"| `{name}` | `{binary}` | {code} | {'có' if ran else 'KHÔNG'} | `{verdict}` | `{result}` |")
    measured = [l for (label, _), (_, _, _, ls) in blocks.items() if label == "BASE" for l in ls
                if l.startswith("MEASURED")]
    if measured:
        out += ["", "Các dòng `MEASURED` của lượt nền:", ""] + fenced(measured)
    out += ["", "## Đột biến", ""]
    for mid, desc, patches, oracles in MUTANTS:
        out += [f"### {mid}: {desc}", ""]
        for path_, old, new in patches:
            out += [f"Tệp `{path_}`, thay đúng một lần khớp (dòng `-` cũ, dòng `+` mới):", ""]
            out += fenced([f"-{l}" for l in old.rstrip("\n").split("\n")]
                          + [f"+{l}" for l in new.rstrip("\n").split("\n")], "diff")
            out.append("")
        for oracle in oracles:
            cmd = "MACON_REQUIRE_GPU=1 " + " ".join(test_cmd(oracle))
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
