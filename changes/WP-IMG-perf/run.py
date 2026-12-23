"""Đo P3 của changes/WP-IMG.md mục 7: khung không ảnh, head (b) so với số nền 596ff9e (a).

Chạy trong một thư mục có hai cây `git archive`: a/ (596ff9e) và b/ (head). Dựng `lifecycle` bản release của mỗi cây
(mỗi cây một target/), rồi chạy `rect_frame_baseline_timing` xen kẽ A B B A đủ 24 vòng. In mọi số thô.

Số quyết định, chốt trước khi đo: mỗi cảnh, trung vị p95 của 48 lượt b chia trung vị p95 của 48 lượt a; đạt khi <= 1,05
ở CẢ HAI cảnh.
"""

import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import time

ROUNDS = 24
LIMIT = 1.05
BENCH = "rect_frame_baseline_timing"
ROOT = os.getcwd()
LINE = re.compile(BENCH + r" (\w+): batches (\d+) p50 ([\d.]+) us p95 ([\d.]+) us \((\d+) samples\)")


def build(tree):
    out = subprocess.run(
        ["cargo", "test", "--release", "--locked", "-p", "macon-engine", "--test", "lifecycle", "--no-run",
         "--message-format=json"],
        cwd=os.path.join(ROOT, tree), check=True, stdout=subprocess.PIPE, text=True,
    ).stdout
    for line in out.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message.get("executable"):
            if message["target"]["name"] == "lifecycle":
                print(f"binary {tree}: {message['executable']} fresh={message['fresh']}", flush=True)
                return message["executable"]
    raise SystemExit(f"không thấy binary của {tree}")


def foreign():
    """Số tiến trình cargo, rustc hay test của cổng khác (lúc gọi, script này không chạy tiến trình nào như vậy)."""
    out = subprocess.run(["ps", "-e", "-o", "args="], check=True, stdout=subprocess.PIPE, text=True).stdout
    count = 0
    for args in out.splitlines():
        program = args.split(" ", 1)[0]
        if os.path.basename(program) in ("cargo", "rustc", "rustdoc", "clippy-driver") or "/deps/" in program:
            count += 1
    return count


def wait_quiet():
    start, quiet = time.time(), 0
    while quiet < 2:
        quiet = quiet + 1 if foreign() == 0 else 0
        if time.time() - start > 1800:
            raise SystemExit("máy không yên sau 30 phút: không đo")
        if quiet < 2:
            time.sleep(15)
    print(f"yên sau {time.time() - start:.0f} s, loadavg {os.getloadavg()}", flush=True)


def run(tree, binary):
    env = dict(os.environ, MACON_REQUIRE_GPU="1")
    out = subprocess.run(
        [binary, BENCH, "--exact", "--ignored", "--nocapture", "--test-threads=1"],
        cwd=os.path.join(ROOT, tree, "crates", "macon-engine"), env=env, check=True, stdout=subprocess.PIPE, text=True,
    ).stdout
    found = {m[1]: (int(m[2]), float(m[3]), float(m[4]), int(m[5])) for m in LINE.finditer(out)}
    adapter = next((line.split("adapter: ", 1)[1] for line in out.splitlines() if "adapter: " in line), "?")
    if set(found) != {"rects", "clipped"}:
        raise SystemExit(f"thiếu số của {tree}:\n{out}")
    return adapter, found


def main():
    binaries = {tree: build(tree) for tree in ("a", "b")}
    wait_quiet()
    data = {(tree, scene): [] for tree in "ab" for scene in ("rects", "clipped")}
    disturbed = 0
    for round_ in range(1, ROUNDS + 1):
        before = foreign()
        for slot, tree in enumerate("abba"):
            adapter, found = run(tree, binaries[tree])
            for scene, (batches, p50, p95, samples) in found.items():
                data[tree, scene].append((p50, p95))
                print(f"RAW round {round_} slot {slot} tree {tree} {scene} batches {batches} p50 {p50} p95 {p95} "
                      f"samples {samples} adapter {adapter}", flush=True)
        after = foreign()
        disturbed += bool(before or after)
        print(f"ROUND {round_} foreign_before {before} foreign_after {after} loadavg {os.getloadavg()}", flush=True)
    verdict = True
    for scene in ("rects", "clipped"):
        medians = {}
        for tree in "ab":
            p50s, p95s = zip(*data[tree, scene])
            medians[tree] = (statistics.median(p50s), statistics.median(p95s))
            print(f"SUM {scene} {tree} n {len(p95s)} p50_med {medians[tree][0]:.1f} p95_med {medians[tree][1]:.1f} "
                  f"p95_min {min(p95s):.1f} p95_max {max(p95s):.1f}")
        ratio50 = medians["b"][0] / medians["a"][0]
        ratio95 = medians["b"][1] / medians["a"][1]
        passed = ratio95 <= LIMIT
        verdict &= passed
        print(f"P3 {scene} p50 b/a {ratio50:.4f} p95 b/a {ratio95:.4f} limit {LIMIT} {'ĐẠT' if passed else 'KHÔNG ĐẠT'}")
    print(f"P3 rounds {ROUNDS} disturbed_rounds {disturbed} verdict {'ĐẠT' if verdict else 'KHÔNG ĐẠT'}")
    for tree in "ab":
        shutil.rmtree(os.path.join(ROOT, tree, "target"), ignore_errors=True)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
