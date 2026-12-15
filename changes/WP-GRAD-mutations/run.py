"""GRAD-b mutation kit (WP-GRAD 4.4), kept in the repo so the patches can be checked against the report.

Run from the root of a COPY of the worktree (e.g. the home1 build dir made by `remote-check.sh`), never from
the worktree itself: mutants patch files in place.

    python3 changes/WP-GRAD-mutations/run.py > mut.log      # run (needs a GPU adapter: lavapipe is fine)
    python3 changes/WP-GRAD-mutations/run.py --report mut.log  # Markdown table from the kit + a run log

1. Base: every oracle test passes on the unmutated tree.
2. Each mutant: patch (literal replace, exactly one match per site), run each PREDICTED oracle test alone
   (`--exact`), record KILLED (test red) / SURVIVED, restore the files.
3. Print a table; KIT_STATUS=0 only if the base is green and every predicted oracle killed its mutant.
4. Inside `~/macon-build/` (remote-check copy, outside the repo) delete the copy's sources at the end.

Predictions are written below BEFORE the run (the `oracles` list of each mutant).
"""
import os
import shutil
import subprocess
import sys
import time

ENG = "crates/macon-engine"
SHADER = f"{ENG}/src/gpu/paint_rect.wgsl"
PAINT = f"{ENG}/src/gpu/paint.rs"
DRAW = f"{ENG}/src/gpu/draw.rs"
DAMAGE = f"{ENG}/src/damage.rs"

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

# (id, description, [(file, old, new)], predicted oracles, note)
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


def test_cmd(oracle):
    binary, name = oracle
    cmd = ["cargo", "test", "-p", "macon-engine", "--locked"]
    cmd += ["--lib"] if binary == "lib" else ["--test", binary]
    return cmd + ["--", "--exact", name, "--nocapture"]


def run(label, oracle):
    started = time.time()
    proc = subprocess.run(test_cmd(oracle), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                          env=dict(os.environ, MACON_REQUIRE_GPU="1"))
    out = proc.stdout
    ran = "running 1 test" in out
    lines = [l for l in out.splitlines()
             if l.startswith("MEASURED") or "panicked" in l or l.startswith("test result")
             or l.startswith("error") or "SKIPPED" in l]
    # The panic message (first lines after `panicked at`).
    msg = []
    for i, l in enumerate(out.splitlines()):
        if "panicked at" in l:
            msg = out.splitlines()[i:i + 3]
            break
    print(f"--- {label} {oracle[1]}: exit {proc.returncode}, ran={ran}, {time.time() - started:.0f} s", flush=True)
    for l in lines[-6:]:
        print("    " + l[:400])
    for l in msg:
        print("    | " + l[:600])
    return proc.returncode, ran


def main():
    sys.stdout.reconfigure(line_buffering=True)
    status = 0
    print("=== BASE")
    for oracle in ALL_ORACLES:
        code, ran = run("BASE", oracle)
        if code != 0 or not ran:
            print(f"BASE FAILED {oracle[1]}")
            status = 1
    if status:
        print("KIT_STATUS=1 (base red)")
        return 1
    table = []
    for mid, desc, patches, oracles in MUTANTS:
        originals = {}
        for path, old, new in patches:
            src = originals.setdefault(path, open(path, encoding="utf-8").read())
            cur = open(path, encoding="utf-8").read()
            n = cur.count(old)
            assert n == 1, f"{mid}: {n} matches in {path} for {old!r}"
            open(path, "w", encoding="utf-8").write(cur.replace(old, new, 1))
        print(f"=== MUTANT {mid}: {desc}")
        results = []
        for oracle in oracles:
            code, ran = run(mid, oracle)
            verdict = "KILLED" if code != 0 else ("SURVIVED" if ran else "NOT-RUN")
            results.append((oracle[1], verdict))
            if verdict != "KILLED":
                status = 1
        for path, src in originals.items():
            open(path, "w", encoding="utf-8").write(src)
        table.append((mid, desc, results))
    print("\n=== TABLE")
    for mid, desc, results in table:
        for name, verdict in results:
            print(f"MUTANT {mid} | {desc} | {name} | {verdict}")
    print(f"KIT_STATUS={status}")
    return status


def parse_log(path):
    """Blocks of a run log: {(label, test name): (exit code, ran, [detail lines])} plus the KIT_STATUS line."""
    blocks, status, key = {}, None, None
    for line in open(path, encoding="utf-8", errors="replace").read().splitlines():
        if line.startswith("--- "):
            head, _, rest = line[4:].partition(": exit ")
            label, _, name = head.partition(" ")
            code = int(rest.split(",")[0])
            key = (label, name)
            blocks[key] = (code, "ran=True" in rest, [])
        elif line.startswith("    ") and key:
            blocks[key][2].append(line[4:])
        else:
            key = None
            if line.startswith("KIT_STATUS="):
                status = line
    return blocks, status


def fenced(lines, lang=""):
    return [f"```{lang}"] + [l.replace("```", "'''") for l in lines] + ["```"]


def report(path):
    """Markdown: every mutant with its exact patches, commands and the real outcome from the log `path`."""
    blocks, status = parse_log(path)
    out = ["## Lượt nền (cây không đột biến)", ""]
    out += ["| oracle | nhị phân | exit | chạy 1 test | dòng `test result` |", "|---|---|---:|---|---|"]
    for binary, name in ALL_ORACLES:
        code, ran, lines = blocks.get(("BASE", name), (None, False, []))
        result = next((l for l in lines if l.startswith("test result")), "—")
        out.append(f"| `{name}` | `{binary}` | {code} | {'có' if ran else 'KHÔNG'} | `{result}` |")
    measured = [l for (label, _), (_, _, ls) in blocks.items() if label == "BASE" for l in ls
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
            code, ran, lines = blocks.get((mid, oracle[1]), (None, False, []))
            verdict = "KILLED (đỏ)" if code not in (None, 0) else ("SURVIVED" if ran else "KHÔNG CHẠY")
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
    rc = main()
    # Bản sao trên home1 nằm ngoài repo: xoá mã nguồn sau lượt (target do remote-check xoá).
    here = os.getcwd()
    if "/macon-build/" in here:
        for entry in os.listdir(here):
            if entry != "target":
                p = os.path.join(here, entry)
                shutil.rmtree(p) if os.path.isdir(p) else os.remove(p)
        print("COPY_SOURCES_DELETED", here)
    sys.exit(rc)
