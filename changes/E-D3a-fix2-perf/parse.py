"""Tách số của `changes/E-D3a-fix2-perf/bench.sh`: p50 `render` mỗi mức và p50 pha `encode` (Timings, GpuTimings).

Dùng: python3 changes/E-D3a-fix2-perf/parse.py <log> [--rows]
In: với mỗi so sánh (A/B: sửa vs main, C/B: HEAD cũ vs main), chênh % theo vòng (cặp cùng vòng), trung vị,
IQR, dải, số vòng bản kia chậm hơn; --rows in số từng vòng (bảng markdown).
"""

import re
import statistics
import sys

LEVELS = ["Off", "Counters", "Timings", "GpuTimings"]


def parse(path):
    runs = {}
    cur = None
    section = None
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            m = re.match(r"=== round (\d+) run ([ABC])", line)
            if m:
                cur = {}
                runs[(int(m.group(1)), m.group(2))] = cur
                section = None
                continue
            if cur is None:
                continue
            m = re.match(r"### FrameReport mức (\w+)", line)
            if m:
                section = m.group(1)
                continue
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if len(cells) >= 2 and section is None and cells[0] in LEVELS:
                cur["render:" + cells[0]] = float(cells[1])
            elif section and cells and cells[0] == "encode" and cells[2] != "—":
                cur["encode:" + section] = float(cells[2])
    return runs


def quantile(xs, q):
    xs = sorted(xs)
    pos = (len(xs) - 1) * q
    lo = int(pos)
    hi = min(lo + 1, len(xs) - 1)
    return xs[lo] + (xs[hi] - xs[lo]) * (pos - lo)


def main():
    path = sys.argv[1]
    runs = parse(path)
    rounds = sorted({r for r, _ in runs})
    keys = [f"render:{lv}" for lv in LEVELS] + ["encode:Timings", "encode:GpuTimings"]
    print(f"{len(rounds)} vòng đủ ba bản" if rounds else "không có vòng nào")
    for x in ["A", "C"]:
        name = {"A": "A (sửa) / B (main)", "C": "C (HEAD cũ) / B (main)"}[x]
        print(f"\n## {name}\n")
        print("| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng chậm hơn | trung vị ms X / B |")
        print("|---|---:|---:|---:|---:|---:|---:|")
        for k in keys:
            diffs, xs, bs = [], [], []
            for r in rounds:
                a, b = runs.get((r, x), {}), runs.get((r, "B"), {})
                if k in a and k in b:
                    diffs.append((a[k] - b[k]) / b[k] * 100)
                    xs.append(a[k])
                    bs.append(b[k])
            if not diffs:
                continue
            slower = sum(d > 0 for d in diffs)
            print(
                f"| {k} | {len(diffs)} | {statistics.median(diffs):+.2f} | "
                f"{quantile(diffs, 0.25):+.2f}..{quantile(diffs, 0.75):+.2f} | "
                f"{min(diffs):+.2f}..{max(diffs):+.2f} | {slower}/{len(diffs)} | "
                f"{statistics.median(xs):.3f} / {statistics.median(bs):.3f} |"
            )
    if "--rows" in sys.argv:
        print("\n| vòng | thứ tự | " + " | ".join(f"{k} A/B/C" for k in keys) + " |")
        print("|---|---|" + "---|" * len(keys))
        perms = ["ABC", "BCA", "CAB", "ACB", "BAC", "CBA"]
        for r in rounds:
            cells = []
            for k in keys:
                vals = [runs.get((r, v), {}).get(k) for v in "ABC"]
                cells.append(" / ".join("—" if v is None else f"{v:.3f}" for v in vals))
            print(f"| {r} | {perms[r % 6]} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
