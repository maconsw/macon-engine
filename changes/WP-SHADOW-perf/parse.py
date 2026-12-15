"""Tách số ABBA của `changes/WP-SHADOW-perf/run.sh` theo quy tắc đăng ký trong `changes/WP-SHADOW.md` mục 5.

Dùng: python3 changes/WP-SHADOW-perf/parse.py <bench.log> --rounds N [--rows]

Mỗi vòng có hai lần A (nhánh), hai lần B (`main` 64be8e5) và hai lần A2 (A', `git archive` của cùng cây A). Số đo
(khoá như `changes/E-D3a-fix2-perf/parse.py`): p50 `render` ở bốn mức (`render:Off` ...) và p50 pha `encode` ở
mức `Timings`, `GpuTimings`. Mỗi số đo, mỗi vòng: chênh = mean(X1, X2) / mean(Y1, Y2) − 1 với (X, Y) = (A, B) hoặc
(A, A2). Vòng nhiễm (theo từng số đo): |X1 − X2| / min(X1, X2) > 3 % hoặc cùng điều kiện cho hai lần Y. In bảng chưa
lọc và bảng đã loại vòng nhiễm: số vòng, trung vị, IQR, dải, số vòng X chậm hơn. In thêm dòng "khung cuối" (số
primitive, lượt vẽ, pass, byte instance, byte tải lên) của mọi lần chạy và kiểm A, B, A2 giống nhau. --rows in
số thô từng lần chạy.

Kiểm dữ liệu TRƯỚC khi in bảng (Codex shadowb-r1 ý 1): đúng `--rounds` vòng `0..N-1`, mỗi vòng đủ sáu lần chạy
(A, B, A2 × 1, 2) cùng một thứ tự khai báo, không lần chạy nào trùng nhãn, mỗi lần chạy có đủ sáu số đo và đủ bốn
dòng "khung cuối" (mỗi thứ đúng một lần), không có dòng `RUN_FAILED`. Thiếu hay thừa ⇒ `PARSE_ERROR <tệp>:<dòng>:
<lý do>` ra stderr, mã thoát 2, không in bảng. Dữ liệu đủ nhưng dòng "khung cuối" của một mức khác nhau giữa các
lần chạy ⇒ in bảng, `FRAME_COUNTERS_SAME=0`, mỗi giá trị lệch kèm vị trí (`<tệp>:<dòng>`, vòng, lần chạy), mã thoát
1. Mã 0 chỉ khi dữ liệu đủ VÀ `FRAME_COUNTERS_SAME=1`.
"""

import re
import statistics
import sys

LEVELS = ["Off", "Counters", "Timings", "GpuTimings"]
KEYS = [f"render:{lv}" for lv in LEVELS] + ["encode:Timings", "encode:GpuTimings"]
NOISE = 0.03
LABELS = ["A", "B", "A2"]


class DataError(Exception):
    """Log thiếu, thừa hay sai dạng; thông báo bắt đầu bằng `<tệp>:<dòng>:`."""


def parse(path):
    """Đọc log, kiểm từng dòng. Trả `(runs, frames, orders, where)`:
    `runs[(vòng, nhãn, lần)] = {khoá: ms}`, `frames[(vòng, nhãn, lần)] = {mức: dòng khung cuối}`,
    `orders[vòng] = (thứ tự, dòng)`, `where[(vòng, nhãn, lần)] = {"head": dòng, khoá/mức: dòng}`."""
    runs, frames, orders, where = {}, {}, {}, {}
    cur = None
    section = None
    head = re.compile(r"^=== round (\d+) run (A2|A|B) ([12]) order (\S+)")
    last = re.compile(r"^### FrameReport mức (\w+) \(khung cuối: (.*)\)")

    def fail(n, reason):
        raise DataError(f"{path}:{n}: {reason}")

    n = 0
    with open(path, encoding="utf-8", errors="replace") as f:
        for n, line in enumerate(f, 1):
            if line.startswith("RUN_FAILED"):
                fail(n, f"lần chạy lỗi: {line.strip()}")
            m = head.match(line)
            if m:
                key = (int(m.group(1)), m.group(2), int(m.group(3)))
                if key in runs:
                    fail(n, f"vòng {key[0]}: nhãn trùng {key[1]} {key[2]} (đã có ở dòng {where[key]['head']})")
                order, first = orders.setdefault(key[0], (m.group(4), n))
                if order != m.group(4):
                    fail(n, f"vòng {key[0]}: thứ tự {m.group(4)} khác thứ tự {order} ở dòng {first}")
                cur = key
                runs[key], frames[key], where[key] = {}, {}, {"head": n}
                section = None
                continue
            if line.startswith("=== ") or line.startswith("== "):
                cur = None
                continue
            if cur is None:
                continue
            m = last.match(line)
            if m:
                section = m.group(1)
                if section not in LEVELS:
                    fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: mức lạ {section}")
                if section in frames[cur]:
                    fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: dòng khung cuối mức {section} lặp lại")
                frames[cur][section] = m.group(2)
                where[cur][section] = n
                continue
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            key = None
            if len(cells) >= 2 and section is None and cells[0] in LEVELS:
                key, text = "render:" + cells[0], cells[1]
            elif section and len(cells) >= 3 and cells[0] == "encode" and cells[2] != "—":
                key, text = "encode:" + section, cells[2]
            if key is None or key not in KEYS:
                continue
            if key in runs[cur]:
                fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: số đo {key} lặp lại (dòng {where[cur][key]})")
            try:
                runs[cur][key] = float(text)
            except ValueError:
                fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: số đo {key} không phải số: {text!r}")
            where[cur][key] = n
    where["eof"] = n
    return runs, frames, orders, where


def validate(path, rounds, runs, frames, orders, where):
    """Đủ `rounds` vòng `0..rounds-1`, mỗi vòng đủ sáu lần chạy, mỗi lần đủ số đo và dòng khung cuối; ngược lại
    `DataError` (vị trí: dòng đầu của lần chạy; thiếu cả lần chạy: dòng đầu của vòng, hoặc dòng cuối tệp)."""
    extra = sorted(r for r in orders if not 0 <= r < rounds)
    if extra:
        r = extra[0]
        raise DataError(f"{path}:{orders[r][1]}: vòng {r} ngoài {rounds} vòng đã cấu hình (0..{rounds - 1})")
    for r in range(rounds):
        for label in LABELS:
            for n in (1, 2):
                key = (r, label, n)
                if key not in runs:
                    at = orders[r][1] if r in orders else where["eof"]
                    raise DataError(f"{path}:{at}: vòng {r}: thiếu lần chạy {label} {n}")
                at = where[key]["head"]
                missing = [k for k in KEYS if k not in runs[key]]
                if missing:
                    raise DataError(f"{path}:{at}: vòng {r} lần {label} {n}: thiếu số đo {', '.join(missing)}")
                missing = [lv for lv in LEVELS if lv not in frames[key]]
                if missing:
                    raise DataError(
                        f"{path}:{at}: vòng {r} lần {label} {n}: thiếu dòng khung cuối mức {', '.join(missing)}")


def quantile(xs, q):
    xs = sorted(xs)
    pos = (len(xs) - 1) * q
    lo = int(pos)
    hi = min(lo + 1, len(xs) - 1)
    return xs[lo] + (xs[hi] - xs[lo]) * (pos - lo)


def noisy(vals):
    return abs(vals[0] - vals[1]) / min(vals) > NOISE


def compare(runs, rounds, x, y, key):
    """[(vòng, chênh %, nhiễm?, mean X, mean Y)] của mọi vòng (`validate` đã bảo đảm đủ số đo)."""
    out = []
    for r in rounds:
        xs = [runs[(r, x, n)][key] for n in (1, 2)]
        ys = [runs[(r, y, n)][key] for n in (1, 2)]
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


def counter_mismatches(path, frames, where):
    """Thông báo (có vị trí) cho mỗi mức mà dòng khung cuối không giống nhau ở mọi lần chạy."""
    out = []
    for level in LEVELS:
        seen = {}
        for key, f in sorted(frames.items()):
            seen.setdefault(f[level], []).append(key)
        if len(seen) > 1:
            for text, keys in seen.items():
                places = ", ".join(f"{path}:{where[k][level]} (vòng {k[0]} lần {k[1]} {k[2]})" for k in keys[:5])
                more = f" và {len(keys) - 5} lần khác" if len(keys) > 5 else ""
                out.append(f"mức {level}: `{text}` ở {len(keys)} lần chạy: {places}{more}")
    return out


def main(argv):
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    args = argv[1:]
    usage = "dùng: parse.py <bench.log> --rounds N [--rows]"
    if not args or "--rounds" not in args:
        print(usage, file=sys.stderr)
        return 2
    i = args.index("--rounds")
    try:
        rounds_wanted = int(args[i + 1])
    except (IndexError, ValueError):
        print(usage, file=sys.stderr)
        return 2
    if rounds_wanted < 1:
        print(usage, file=sys.stderr)
        return 2
    path = args[0]
    try:
        runs, frames, orders, where = parse(path)
        validate(path, rounds_wanted, runs, frames, orders, where)
    except DataError as e:
        print(f"PARSE_ERROR {e}", file=sys.stderr)
        print(f"PARSE_ERROR {e}")
        return 2
    rounds = list(range(rounds_wanted))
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
    for level in LEVELS:
        seen = {}
        for (r, label, n), f in sorted(frames.items()):
            seen.setdefault(f[level], set()).add(label)
        for text, labels in seen.items():
            print(f"- mức {level}: `{text}` ở {', '.join(sorted(labels))}")
    mismatches = counter_mismatches(path, frames, where)
    print(f"FRAME_COUNTERS_SAME={int(not mismatches)}")
    if "--rows" in args:
        print("\n## Số thô (ms) từng lần chạy\n")
        print("| vòng | thứ tự | lần | " + " | ".join(KEYS) + " |")
        print("|---|---|---|" + "---:|" * len(KEYS))
        for r in rounds:
            order = orders[r][0]
            for label in LABELS:
                for n in (1, 2):
                    vals = runs[(r, label, n)]
                    cells = [f"{vals[k]:.3f}" for k in KEYS]
                    print(f"| {r} | {order} | {label}{n} | " + " | ".join(cells) + " |")
    if mismatches:
        for m in mismatches:
            print(f"FRAME_COUNTERS_DIFF {m}", file=sys.stderr)
            print(f"FRAME_COUNTERS_DIFF {m}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
