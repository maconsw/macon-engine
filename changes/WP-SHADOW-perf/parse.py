"""Tách số ABBA của `changes/WP-SHADOW-perf/run.sh` theo quy tắc đăng ký trong `changes/WP-SHADOW.md` mục 5.

Dùng: python3 changes/WP-SHADOW-perf/parse.py <bench.log> [--rows]

Mỗi vòng có hai lần A (nhánh), hai lần B (`main` 64be8e5) và hai lần A2 (A', `git archive` của cùng cây A). Số đo
(khoá như `changes/E-D3a-fix2-perf/parse.py`): p50 `render` ở bốn mức (`render:Off` ...) và p50 pha `encode` ở
mức `Timings`, `GpuTimings`. Mỗi số đo, mỗi vòng: chênh = mean(X1, X2) / mean(Y1, Y2) − 1 với (X, Y) = (A, B) hoặc
(A, A2). Vòng nhiễm (theo từng số đo): |X1 − X2| / min(X1, X2) > 3 % hoặc cùng điều kiện cho hai lần Y. In bảng chưa
lọc và bảng đã loại vòng nhiễm: số vòng, trung vị, IQR, dải, số vòng X chậm hơn. In thêm dòng "khung cuối" (số
primitive, lượt vẽ, pass, byte instance, byte tải lên) của mọi lần chạy và kiểm A, B, A2 giống nhau. --rows in
số thô từng lần chạy.
"""

import re
import statistics
import sys

LEVELS = ["Off", "Counters", "Timings", "GpuTimings"]
KEYS = [f"render:{lv}" for lv in LEVELS] + ["encode:Timings", "encode:GpuTimings"]
NOISE = 0.03
LABELS = ["A", "B", "A2"]


def parse(path):
    """({(vòng, nhãn, lần): {khoá: ms}}, {(vòng, nhãn, lần): {mức: dòng khung cuối}}, {vòng: thứ tự})."""
    runs, frames, orders = {}, {}, {}
    cur = cur_frames = None
    section = None
    head = re.compile(r"^=== round (\d+) run (A2|A|B) ([12]) order (\S+)")
    last = re.compile(r"^### FrameReport mức (\w+) \(khung cuối: (.*)\)")
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            m = head.match(line)
            if m:
                key = (int(m.group(1)), m.group(2), int(m.group(3)))
                cur, cur_frames = {}, {}
                runs[key], frames[key] = cur, cur_frames
                orders[key[0]] = m.group(4)
                section = None
                continue
            if line.startswith("=== ") or line.startswith("== "):
                cur = cur_frames = None
                continue
            if cur is None:
                continue
            m = last.match(line)
            if m:
                section = m.group(1)
                cur_frames[section] = m.group(2)
                continue
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if len(cells) >= 2 and section is None and cells[0] in LEVELS:
                cur["render:" + cells[0]] = float(cells[1])
            elif section and len(cells) >= 3 and cells[0] == "encode" and cells[2] != "—":
                cur["encode:" + section] = float(cells[2])
    return runs, frames, orders


def quantile(xs, q):
    xs = sorted(xs)
    pos = (len(xs) - 1) * q
    lo = int(pos)
    hi = min(lo + 1, len(xs) - 1)
    return xs[lo] + (xs[hi] - xs[lo]) * (pos - lo)


def pair(runs, r, label, key):
    vals = [runs.get((r, label, n), {}).get(key) for n in (1, 2)]
    return None if None in vals else vals


def noisy(vals):
    return abs(vals[0] - vals[1]) / min(vals) > NOISE


def compare(runs, rounds, x, y, key):
    """[(vòng, chênh %, nhiễm?, mean X, mean Y)] của các vòng có đủ hai lần X và hai lần Y."""
    out = []
    for r in rounds:
        xs, ys = pair(runs, r, x, key), pair(runs, r, y, key)
        if xs is None or ys is None:
            continue
        mx, my = statistics.mean(xs), statistics.mean(ys)
        out.append((r, (mx / my - 1) * 100, noisy(xs) or noisy(ys), mx, my))
    return out


def row(key, rows, excluded):
    if not rows:
        return f"| {key} | 0 | — | — | — | — | — | {excluded} |"
    diffs = [d for _, d, _, _, _ in rows]
    slower = sum(d > 0 for d in diffs)
    mx = statistics.median([m for _, _, _, m, _ in rows])
    my = statistics.median([m for _, _, _, _, m in rows])
    return (
        f"| {key} | {len(diffs)} | {statistics.median(diffs):+.2f} | "
        f"{quantile(diffs, 0.25):+.2f}..{quantile(diffs, 0.75):+.2f} | {min(diffs):+.2f}..{max(diffs):+.2f} | "
        f"{slower}/{len(diffs)} | {mx:.3f} / {my:.3f} | {excluded} |"
    )


def main():
    path = sys.argv[1]
    runs, frames, orders = parse(path)
    rounds = sorted({r for r, label, _ in runs if all((r, l, n) in runs for l in LABELS for n in (1, 2))})
    print(f"{len(rounds)} vòng đủ 6 lần chạy (2 A, 2 B, 2 A2); ngưỡng vòng nhiễm {NOISE * 100:.0f} %")
    for x, y, name in [("A", "B", "A (nhánh) / B (main 64be8e5)"), ("A", "A2", "A / A' (sàn nhiễu A/A)")]:
        for filtered in (False, True):
            title = "đã loại vòng nhiễm" if filtered else "chưa lọc"
            print(f"\n## {name}, {title}\n")
            print("| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |")
            print("|---|---:|---:|---:|---:|---:|---:|---:|")
            for key in KEYS:
                rows = compare(runs, rounds, x, y, key)
                kept = [t for t in rows if not t[2]] if filtered else rows
                print(row(key, kept, len(rows) - len(kept) if filtered else 0))
    print("\n## Dòng `khung cuối` của `FrameReport` (mọi lần chạy)\n")
    same = True
    for level in LEVELS:
        seen = {}
        for (r, label, n), f in sorted(frames.items()):
            seen.setdefault(f.get(level, "—"), set()).add(label)
        for text, labels in seen.items():
            print(f"- mức {level}: `{text}` ở {', '.join(sorted(labels))}")
        same &= len(seen) == 1
    print(f"FRAME_COUNTERS_SAME={int(same)}")
    if "--rows" in sys.argv:
        print("\n## Số thô (ms) từng lần chạy\n")
        print("| vòng | thứ tự | lần | " + " | ".join(KEYS) + " |")
        print("|---|---|---|" + "---:|" * len(KEYS))
        for r in rounds:
            order = orders.get(r, "?")
            for label in LABELS:
                for n in (1, 2):
                    vals = runs.get((r, label, n), {})
                    cells = ["—" if k not in vals else f"{vals[k]:.3f}" for k in KEYS]
                    print(f"| {r} | {order} | {label}{n} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
