"""GRAD-b mutation kit (WP-GRAD 4.4), kept in the repo so the patches can be checked against the report.

Run from the root of a COPY of the worktree (e.g. the home1 build dir made by `remote-check.sh`), never from
the worktree itself: mutants patch source files in place (restored in `finally`). The kit refuses to run in a
directory that has `.git` (a checkout or worktree). It never deletes anything: cleaning the copy is the
launcher's job (`remote-check.sh` deletes `target`, old copies are removed by its age sweep).

    python3 changes/WP-GRAD-mutations/run.py > mut.log      # run (needs a GPU adapter: lavapipe is fine)
    python3 changes/WP-GRAD-mutations/run.py --report mut.log  # Markdown table from the kit + a run log

1. Base: every oracle test must be PASS on the unmutated tree.
2. Each mutant: check EVERY patch site in memory first (literal replace, exactly one match per site, applied in
   order), only then write the files; run each PREDICTED oracle test alone (`--exact`, with a timeout); restore
   the original bytes in `finally` and check them.
3. Each oracle run gets one verdict (`classify`):
   - KILLED: exit 101, exactly that one test ran and FAILED, and its test thread panicked at an `assert*!` line
     of the macon-engine sources (an assertion of the test, not a crash elsewhere);
   - SURVIVED: exactly that one test ran and passed;
   - PASS: same as SURVIVED, on the base tree;
   - BUILD_ERROR: rustc errors, or a shader/wgpu validation panic;
   - TIMEOUT: the run exceeded `--timeout` seconds (process group killed);
   - INFRA_ERROR: anything else (test not found, SKIPPED, panic outside an assertion, unexpected exit code).
4. Print a table; KIT_STATUS=0 only if every base run is PASS and every predicted oracle run is KILLED.

Predictions are written below BEFORE the run (the `oracles` list of each mutant).
"""
import os
import re
import signal
import subprocess
import sys
import time

ENG = "crates/macon-engine"
SHADER = f"{ENG}/src/gpu/paint_rect.wgsl"
PAINT = f"{ENG}/src/gpu/paint.rs"
DRAW = f"{ENG}/src/gpu/draw.rs"
DAMAGE = f"{ENG}/src/damage.rs"

# Default per-oracle timeout (s): covers rebuilding the lib or test binary after a patch plus the slowest test
# (the random test has its own 600 s watchdog).
DEFAULT_TIMEOUT = 1800

# Oracle tests: (binary, exact path).
L_ENCODE = ("lib", "gpu::paint::tests::linear_gradient_encodes_header_and_stops_exactly")
L_MODEL = ("lib", "gpu::paint::tests::buffer_model_matches_cpu_sample_on_random_cases")
L_DEDUPE = ("lib", "gpu::paint::tests::dedupe_needs_the_same_arc_and_the_same_geometry")
L_CAP = ("lib", "gpu::paint::tests::frame_cap_allows_exactly_the_cap")
L_INSTANCE = ("lib", "gpu::paint::tests::paint_instance_keeps_geometry_and_border_and_sets_the_paint_words")
L_UNSUPPORTED = ("lib", "offscreen::paint_tests::device_without_storage_buffers_falls_back_to_fill")
L_REASONS = ("lib", "offscreen::paint_tests::fallback_reasons_are_counted_and_cap_and_budget_mark_the_frame")
L_STOP_DAMAGE = ("lib", "offscreen::paint_tests::stop_only_changes_are_damaged")
L_PRESENCE = ("lib", "offscreen::paint_tests::stop_count_and_gradient_presence_changes_are_damaged")
G_GOLDEN = ("offscreen", "paint::gradient_rects_match_the_cpu_golden_at_every_scale")
G_EXTRA = ("offscreen", "paint::extra_gradient_cases_match_the_cpu_reference_at_every_scale")
G_RANDOM = ("offscreen", "paint::random::random_gradient_rects_match_the_cpu_reference")
G_CAP = ("offscreen", "paint::gradients_over_the_frame_stop_cap_fall_back_to_fill")
G_BUDGET = ("offscreen", "paint::gradient_over_budget_falls_back_and_recovers")
G_CAP_EXACT = ("offscreen", "paint::frame_stop_cap_is_exact_for_a_two_stop_gradient")

ALL_ORACLES = [L_ENCODE, L_MODEL, L_DEDUPE, L_CAP, L_INSTANCE, L_UNSUPPORTED, L_REASONS, L_STOP_DAMAGE,
               L_PRESENCE, G_GOLDEN, G_EXTRA, G_RANDOM, G_CAP, G_BUDGET, G_CAP_EXACT]

SRGB_FNS = """
fn mut_to_srgb(c: vec4<f32>) -> vec4<f32> {
    return vec4(pow(max(c.rgb, vec3(0.0)), vec3(1.0 / 2.2)), c.a);
}
fn mut_to_linear(c: vec4<f32>) -> vec4<f32> {
    return vec4(pow(max(c.rgb, vec3(0.0)), vec3(2.2)), c.a);
}
"""

# (id, description, [(file, old, new)], predicted oracles)
MUTANTS = [
    ("D1", "Repeat làm như Clamp", [(SHADER,
        "    if spread == 1u {\n        return t - floor(t);\n    }",
        "    if spread == 1u {\n        return clamp(t, 0.0, 1.0);\n    }")],
     [G_GOLDEN, G_RANDOM]),
    ("D2", "Reflect làm như Repeat", [(SHADER,
        "    return select(m, 2.0 - m, m > 1.0);",
        "    return t - floor(t);")],
     [G_GOLDEN, G_RANDOM]),
    ("D3", "chuyển cứng lấy stop trước (>= thay >)", [(SHADER,
        "        if paint_f32(first + i * STOP_WORDS) > t {",
        "        if paint_f32(first + i * STOP_WORDS) >= t {")],
     [G_EXTRA, G_RANDOM]),
    ("D4", "đảo thứ tự stop khi mã hoá", [(PAINT,
        "        for (stop, color) in paint.stops.iter().zip(paint.colors) {",
        "        for (stop, color) in paint.stops.iter().rev().zip(paint.colors.iter().rev()) {")],
     [L_ENCODE, L_MODEL, G_GOLDEN]),
    ("D5", "tải màu thẳng, nhân alpha sau nội suy", [
        (PAINT,
         "            for channel in color {\n",
         "            let a = color[3];\n"
         "            let straight = if a > 0.0 { [color[0] / a, color[1] / a, color[2] / a, a] } else { [0.0; 4] };\n"
         "            for channel in &straight {\n"),
        (SHADER,
         "    var color = gradient_color(in.position.xy, in.paint);\n",
         "    var color = gradient_color(in.position.xy, in.paint);\n    color = vec4(color.rgb * color.a, color.a);\n")],
     [L_ENCODE, G_GOLDEN, G_RANDOM]),
    ("D6", "nội suy trong sRGB", [
        (SHADER,
         "    let ca = stop_color(a);\n    return ca + (stop_color(b) - ca) * f;",
         "    let ca = mut_to_srgb(stop_color(a));\n    return mut_to_linear(ca + (mut_to_srgb(stop_color(b)) - ca) * f);"),
        (SHADER, "@fragment\nfn fs_paint", SRGB_FNS + "\n@fragment\nfn fs_paint")],
     [G_GOLDEN, G_RANDOM]),
    ("D7", "Clamp bỏ kẹp t", [(SHADER,
        "        return clamp(t, 0.0, 1.0);",
        "        return t;")],
     [G_EXTRA]),
    ("D8", "header_word lệch 1 từ", [(PAINT,
        "    words[4..8].copy_from_slice(&[header_word, paint.stop_count(), flags, 0]);",
        "    words[4..8].copy_from_slice(&[header_word + 1, paint.stop_count(), flags, 0]);")],
     [L_INSTANCE, G_GOLDEN, G_RANDOM]),
    ("D9", "stride stop 4 từ thay 5 (shader)", [(SHADER,
        "const STOP_WORDS: u32 = 5u;",
        "const STOP_WORDS: u32 = 4u;")],
     [G_GOLDEN, G_RANDOM]),
    ("D10", "count - 1 (shader)", [(SHADER,
        "    let count = min(paint.y, MAX_STOPS);",
        "    let count = min(paint.y - 1u, MAX_STOPS);")],
     [G_GOLDEN, G_RANDOM]),
    ("D11", "hình học tuyến tính không chia scale", [(PAINT,
        "    let per_px = scale * length_squared;",
        "    let per_px = length_squared;")],
     [L_ENCODE, L_MODEL, G_GOLDEN, G_RANDOM]),
    ("D12", "tâm pixel lệch 0,5", [(SHADER,
        "    var color = gradient_color(in.position.xy, in.paint);",
        "    var color = gradient_color(in.position.xy - vec2(0.5), in.paint);")],
     [G_GOLDEN, G_RANDOM]),
    ("D13", "xuyên tâm dùng khoảng cách bình phương", [(SHADER,
        "        t = length(p * h.z - h.xy) * h.w;",
        "        t = dot(p * h.z - h.xy, p * h.z - h.xy) * h.w;")],
     [G_GOLDEN, G_RANDOM]),
    ("D14", "khoá dedupe bỏ hình học (header)", [
        (PAINT,
         "        self.index.get(&paint.key).copied()",
         "        self.index.get(&PaintKey { header: [0; HEADER_WORDS], ..paint.key }).copied()"),
        (PAINT,
         "        self.index.insert(paint.key, word);",
         "        self.index.insert(PaintKey { header: [0; HEADER_WORDS], ..paint.key }, word);")],
     [L_DEDUPE]),
    ("D15", "lùi vẽ trong suốt thay fill", [(DRAW,
        "            write_floats(&solid, &mut build.rect_bytes);\n            build.plan.push(BatchKind::Rect, 1, clip);\n        } else {",
        "            let mut clear = solid;\n            clear[4..12].copy_from_slice(&[0.0; 8]);\n"
        "            write_floats(&clear, &mut build.rect_bytes);\n            build.plan.push(BatchKind::Rect, 1, clip);\n        } else {")],
     [L_UNSUPPORTED, G_CAP, G_BUDGET]),
    ("D16a", "trần lệch một (thấp: 65.535)", [(PAINT,
        "    frame_stops.saturating_add(new_stops) > MAX_FRAME_PAINT_STOPS",
        "    frame_stops.saturating_add(new_stops) >= MAX_FRAME_PAINT_STOPS")],
     [L_CAP, L_REASONS, G_CAP, G_CAP_EXACT]),
    ("D16b", "trần lệch một (cao: 65.537)", [(PAINT,
        "    frame_stops.saturating_add(new_stops) > MAX_FRAME_PAINT_STOPS",
        "    frame_stops.saturating_add(new_stops) > MAX_FRAME_PAINT_STOPS + 1")],
     [L_CAP, G_CAP_EXACT]),
    ("D17", "viền bị gradient đè ở dải viền", [(SHADER,
        "        color = mix(border, color, inner_cover);",
        "        color = mix(border, color, 1.0);")],
     [G_EXTRA, G_RANDOM]),
    ("D18", "damage: loose_eq bỏ paint", [(DAMAGE,
        "            (Some(x), Some(y)) => {\n                if x != y {",
        "            (Some(x), Some(y)) => {\n"
        "                let strip = |p: &Primitive| match p {\n"
        "                    Primitive::Rect(r) => {\n"
        "                        let mut r = r.clone();\n"
        "                        r.paint = None;\n"
        "                        Primitive::Rect(r)\n"
        "                    }\n"
        "                    other => other.clone(),\n"
        "                };\n"
        "                if strip(x) != strip(y) {")],
     [L_STOP_DAMAGE, L_PRESENCE]),
    ("D19", "trần stop không đặt lại đầu khung", [(DRAW,
        "        self.paint.begin_frame();\n",
        "")],
     [L_REASONS, G_CAP]),
]

VERDICTS = ["PASS", "KILLED", "SURVIVED", "BUILD_ERROR", "TIMEOUT", "INFRA_ERROR"]
# Panic messages of a shader or wgpu validation failure: the mutant did not build, it was not caught by a test.
VALIDATION_MARKERS = ("Validation Error", "wgpu error", "Shader validation", "naga::", "Parse error")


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
    if code != 101:
        return "INFRA_ERROR", f"unexpected exit {code} (crash?)"
    if not path.startswith(f"{ENG}/"):
        return "INFRA_ERROR", f"panic outside macon-engine at {path}:{line}"
    text = source_line(path, line)
    if "assert" not in text:
        return "INFRA_ERROR", f"panic at {path}:{line} is not an assertion: {text.strip()[:80]}"
    return "KILLED", f"assertion at {path}:{line}"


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
