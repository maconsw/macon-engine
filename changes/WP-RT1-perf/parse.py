"""Tách số ABBA của `changes/WP-RT1-perf/run.sh` theo quy tắc đăng ký (WP-RT1 RT1-b, PM: ABBA >= 24 vòng).

Dùng: python3 changes/WP-RT1-perf/parse.py <bench.log> --rounds N [--rows]

Mỗi vòng có hai lần A (nhánh), hai lần B (`main` cộng đúng tệp `frame_report.rs` của A) và hai lần A2 (A', bản chép
của cùng cây A). Mỗi lần chạy gồm `frame_report overhead` (khung không hiệu ứng: lưới chữ, không viewport) rồi
`frame_report viewports` (M viewport). Số đo:
- `render:<mức>`: p50 `render` của `overhead` ở bốn mức; `encode:Timings`, `encode:GpuTimings`: p50 pha `encode`
  (bản release) của `overhead`;
- `vp:render:M<m>`, `vp:render95:M<m>`: p50, p95 `render` của `viewports` (M = 0, 4, 15); `vp:encode:M<m>`: p50
  `encode_ns` của `viewports`.
Mỗi số đo, mỗi vòng: chênh = mean(X1, X2) / mean(Y1, Y2) − 1 với (X, Y) = (A, B) hoặc (A, A2).

Vòng nhiễm (quy tắc đăng ký): hai lần cùng loại chênh nhau > 3 % (|X1 − X2| / min(X1, X2) > 3 %, hoặc cùng điều kiện
cho hai lần Y; theo từng số đo), HOẶC tải của vòng >= 1,0 (loadavg 1 phút lớn nhất của hai dòng `== round i start`
và `== round i done`; loại mọi số đo của vòng đó). In bảng chưa lọc và bảng đã loại vòng nhiễm: số vòng, trung vị,
IQR, dải, số vòng X chậm hơn, trung vị ms. Bảng A/A' là sàn nhiễu của máy: chênh A/B nằm trong dải của A/A' là
không phân giải được.

Kiểm dữ liệu TRƯỚC khi in bảng: đúng `--rounds` vòng `0..N-1`, mỗi vòng đủ sáu lần chạy (A, B, A2 × 1, 2) cùng một
thứ tự khai báo, thứ tự khai báo đúng lịch ABBA của vòng (`schedule`, như hàm `order` của run.sh) và thứ tự chạy
THỰC TẾ (thứ tự các header trong log) đúng lịch đó, mỗi lần chạy nằm giữa dòng `start` và `done` của chính vòng nó,
không nhãn trùng, mỗi lần chạy đủ mọi số đo (thời gian hữu hạn và dương) và đủ bảy dòng "khung cuối" (bốn mức
`overhead`, ba cảnh `viewports`; mỗi thứ đúng một lần), mỗi vòng đúng một dòng tải `start` và một dòng `done` đọc
được (tải hữu hạn và không âm), không có dòng `RUN_FAILED` hay `RUN_TIMEOUT` (run.sh: lần chạy lỗi hay quá hạn).
Thiếu, thừa hay sai dạng ⇒ `PARSE_ERROR <tệp>:<dòng>: <lý do>` ra stderr và stdout, mã thoát 2,
không in bảng. Dữ liệu đủ: dòng "khung cuối" phải giống nhau giữa mọi lần chạy CÙNG nhãn và giữa A với A2 (cùng
mã); khác ⇒ in bảng, `FRAME_COUNTERS_SAME=0`, mỗi giá trị lệch kèm vị trí, mã thoát 1. Khác giữa A và B (mã khác
nhau) không phải lỗi: in `FRAME_COUNTERS_AB` từng dòng khác để báo cáo. Mã 0 chỉ khi dữ liệu đủ VÀ
`FRAME_COUNTERS_SAME=1`.
"""

import math
import re
import statistics
import sys

LEVELS = ["Off", "Counters", "Timings", "GpuTimings"]
VIEWPORTS = [0, 4, 15]
KEYS = ([f"render:{lv}" for lv in LEVELS] + ["encode:Timings", "encode:GpuTimings"]
        + [f"vp:render:M{m}" for m in VIEWPORTS] + [f"vp:render95:M{m}" for m in VIEWPORTS]
        + [f"vp:encode:M{m}" for m in VIEWPORTS])
FRAMES = LEVELS + [f"M{m}" for m in VIEWPORTS]
NOISE = 0.03
LOAD = 1.0
LABELS = ["A", "B", "A2"]


def schedule(i):
    """Thứ tự sáu lần chạy của vòng `i` (lịch ABBA), như hàm `order` của run.sh: vòng chẵn A B B A, vòng lẻ B A A B,
    hai lần A2 đối xứng ở vị trí xoay theo `(i // 2) % 3`."""
    seq = [["A2", "X", "Y", "Y", "X", "A2"], ["X", "A2", "Y", "Y", "A2", "X"], ["X", "Y", "A2", "A2", "Y", "X"]]
    x, y = ("A", "B") if i % 2 == 0 else ("B", "A")
    return [{"X": x, "Y": y}.get(w, w) for w in seq[(i // 2) % 3]]


class DataError(Exception):
    """Log thiếu, thừa hay sai dạng; thông báo bắt đầu bằng `<tệp>:<dòng>:`."""


HEAD = re.compile(r"^=== round (\d+) run (A2|A|B) ([12]) order (\S+)")
LOAD_LINE = re.compile(r"^== round (\d+) (start|done), loadavg (\S+)")
LAST = re.compile(r"^### FrameReport mức (\w+) \(khung cuối: (.*)\)")
VP_LAST = re.compile(r"^### viewports M=(\d+) \(khung cuối: (.*)\)")


def parse(path):
    """Đọc log, kiểm từng dòng. Trả `(runs, frames, orders, loads, where)`:
    `runs[(vòng, nhãn, lần)] = {khoá: ms}`, `frames[(vòng, nhãn, lần)] = {mục: dòng khung cuối}` (mục: mức hay
    `M<m>`), `orders[vòng] = (thứ tự, dòng)`, `loads[vòng] = {"start"|"done": (tải, dòng)}`,
    `where[(vòng, nhãn, lần)] = {"head": dòng, khoá/mục: dòng}`."""
    runs, frames, orders, loads, where = {}, {}, {}, {}, {}
    cur = None
    # Phần của lần chạy đang đọc: "overhead" (trước bảng viewports), "vp" (bảng Timings của viewports),
    # "vpgpu" (bảng GpuTimings của viewports, không đo ABBA).
    part = None
    section = None

    def fail(n, reason):
        raise DataError(f"{path}:{n}: {reason}")

    def put(n, key, text):
        if key in runs[cur]:
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: số đo {key} lặp lại (dòng {where[cur][key]})")
        try:
            value = float(text)
        except ValueError:
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: số đo {key} không phải số: {text!r}")
        # `float` nhận `nan`, `inf`; 0 làm phép chia của quy tắc nhiễm và của chênh lỗi (Codex rt1b-r1).
        if not (math.isfinite(value) and value > 0):
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: số đo {key} phải hữu hạn và dương: {text!r}")
        runs[cur][key] = value
        where[cur][key] = n

    def frame(n, item, text):
        if item in frames[cur]:
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: dòng khung cuối {item} lặp lại")
        frames[cur][item] = text
        where[cur][item] = n

    n = 0
    # Vòng có dòng `start` gần nhất chưa có `done`: lần chạy phải nằm trong khối của chính vòng nó.
    open_round = None
    with open(path, encoding="utf-8", errors="replace") as f:
        for n, line in enumerate(f, 1):
            if line.startswith("RUN_FAILED"):
                fail(n, f"lần chạy lỗi: {line.strip()}")
            if line.startswith("RUN_TIMEOUT"):
                fail(n, f"lần chạy quá hạn: {line.strip()}")
            m = HEAD.match(line)
            if m:
                key = (int(m.group(1)), m.group(2), int(m.group(3)))
                if key in runs:
                    fail(n, f"vòng {key[0]}: nhãn trùng {key[1]} {key[2]} (đã có ở dòng {where[key]['head']})")
                if open_round != key[0]:
                    fail(n, f"lần chạy của vòng {key[0]} nằm ngoài khối của vòng {key[0]} (giữa dòng start và done)")
                order, first = orders.setdefault(key[0], (m.group(4), n))
                if order != m.group(4):
                    fail(n, f"vòng {key[0]}: thứ tự {m.group(4)} khác thứ tự {order} ở dòng {first}")
                cur = key
                runs[key], frames[key], where[key] = {}, {}, {"head": n}
                part, section = "overhead", None
                continue
            m = LOAD_LINE.match(line)
            if m:
                r, kind = int(m.group(1)), m.group(2)
                try:
                    value = float(m.group(3))
                except ValueError:
                    fail(n, f"vòng {r}: tải {kind} không phải số: {m.group(3)!r}")
                if not (math.isfinite(value) and value >= 0):
                    fail(n, f"vòng {r}: tải {kind} phải hữu hạn và không âm: {m.group(3)!r}")
                seen = loads.setdefault(r, {})
                if kind in seen:
                    fail(n, f"vòng {r}: dòng tải {kind} lặp lại (dòng {seen[kind][1]})")
                seen[kind] = (value, n)
                open_round = r if kind == "start" else None
                cur = None
                continue
            if line.startswith("=== ") or line.startswith("== "):
                cur = None
                continue
            if cur is None:
                continue
            if line.startswith("## viewports, mức GpuTimings"):
                part = "vpgpu"
                continue
            if line.startswith("## viewports:"):
                part, section = "vp", None
                continue
            m = LAST.match(line)
            if m:
                section = m.group(1)
                if part != "overhead" or section not in LEVELS:
                    fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: dòng khung cuối lạ: {line.strip()}")
                frame(n, section, m.group(2))
                continue
            m = VP_LAST.match(line)
            if m:
                item = f"M{m.group(1)}"
                if part != "vp" or item not in FRAMES:
                    fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: dòng khung cuối lạ: {line.strip()}")
                frame(n, item, m.group(2))
                continue
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if part == "overhead":
                if len(cells) >= 2 and section is None and cells[0] in LEVELS:
                    put(n, "render:" + cells[0], cells[1])
                elif section in ("Timings", "GpuTimings") and len(cells) >= 3 and cells[0] == "encode":
                    put(n, "encode:" + section, cells[2])
            elif part == "vp" and cells and cells[0].startswith("M="):
                item = "M" + cells[0][2:]
                if item not in FRAMES or len(cells) < 9:
                    fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: hàng viewports lạ: {line.strip()}")
                put(n, f"vp:render:{item}", cells[1])
                put(n, f"vp:render95:{item}", cells[2])
                put(n, f"vp:encode:{item}", cells[5])
    where["eof"] = n
    return runs, frames, orders, loads, where


def validate(path, rounds, runs, frames, orders, loads, where):
    """Đủ `rounds` vòng `0..rounds-1`, mỗi vòng đủ sáu lần chạy và hai dòng tải, mỗi lần đủ số đo và dòng khung
    cuối; ngược lại `DataError` (vị trí: dòng đầu của lần chạy; thiếu cả lần chạy: dòng đầu của vòng, hoặc dòng
    cuối tệp)."""
    extra = sorted(r for r in set(orders) | set(loads) if not 0 <= r < rounds)
    if extra:
        r = extra[0]
        at = orders[r][1] if r in orders else min(v[1] for v in loads[r].values())
        raise DataError(f"{path}:{at}: vòng {r} ngoài {rounds} vòng đã cấu hình (0..{rounds - 1})")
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
                missing = [item for item in FRAMES if item not in frames[key]]
                if missing:
                    raise DataError(
                        f"{path}:{at}: vòng {r} lần {label} {n}: thiếu dòng khung cuối {', '.join(missing)}")
        for kind in ("start", "done"):
            if kind not in loads.get(r, {}):
                at = orders[r][1] if r in orders else where["eof"]
                raise DataError(f"{path}:{at}: vòng {r}: thiếu dòng tải {kind}")
        # Thứ tự khai báo (đã đồng nhất giữa các header) và thứ tự chạy thực tế phải đúng lịch ABBA (Codex rt1b-r1:
        # header đồng nhất nhưng sai, hay hai khối chạy hoàn chỉnh đổi chỗ, đều không được qua).
        want = schedule(r)
        declared, at = orders[r]
        if declared != ",".join(want):
            raise DataError(f"{path}:{at}: vòng {r}: thứ tự khai báo {declared} khác lịch ABBA {','.join(want)}")
        actual = sorted((where[(r, label, n)]["head"], label, n) for label in LABELS for n in (1, 2))
        for pos, (head, label, n) in enumerate(actual):
            need = (want[pos], want[:pos + 1].count(want[pos]))
            if (label, n) != need:
                raise DataError(f"{path}:{head}: vòng {r}: lần chạy thứ {pos + 1} là {label} {n}, lịch ABBA cần "
                                f"{need[0]} {need[1]}")


def quantile(xs, q):
    xs = sorted(xs)
    pos = (len(xs) - 1) * q
    lo = int(pos)
    hi = min(lo + 1, len(xs) - 1)
    return xs[lo] + (xs[hi] - xs[lo]) * (pos - lo)


def noisy(vals):
    return abs(vals[0] - vals[1]) / min(vals) > NOISE


def loaded(loads, r):
    """Tải lớn nhất của vòng `r` (hai dòng start/done) và vòng có bị loại vì tải không."""
    peak = max(v[0] for v in loads[r].values())
    return peak, peak >= LOAD


def compare(runs, loads, rounds, x, y, key):
    """[(vòng, chênh %, nhiễm?, mean X, mean Y)] của mọi vòng (`validate` đã bảo đảm đủ số đo)."""
    out = []
    for r in rounds:
        xs = [runs[(r, x, n)][key] for n in (1, 2)]
        ys = [runs[(r, y, n)][key] for n in (1, 2)]
        mx, my = statistics.mean(xs), statistics.mean(ys)
        out.append((r, (mx / my - 1) * 100, noisy(xs) or noisy(ys) or loaded(loads, r)[1], mx, my))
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
    """Thông báo (có vị trí) cho mỗi mục mà dòng khung cuối khác nhau giữa các lần chạy cùng mã (A với A2, B với
    B). Khác giữa A và B không ở đây (xem `ab_differences`)."""
    out = []
    for group in (("A", "A2"), ("B",)):
        for item in FRAMES:
            seen = {}
            for key, f in sorted(frames.items()):
                if key[1] in group:
                    seen.setdefault(f[item], []).append(key)
            if len(seen) > 1:
                for text, keys in seen.items():
                    places = ", ".join(f"{path}:{where[k][item]} (vòng {k[0]} lần {k[1]} {k[2]})" for k in keys[:5])
                    more = f" và {len(keys) - 5} lần khác" if len(keys) > 5 else ""
                    out.append(f"{'/'.join(group)} {item}: `{text}` ở {len(keys)} lần chạy: {places}{more}")
    return out


def ab_differences(frames):
    """Mục mà dòng khung cuối của A khác của B (chỉ khi mỗi bên đã đồng nhất): `[(mục, A, B)]`."""
    out = []
    for item in FRAMES:
        a = {f[item] for k, f in frames.items() if k[1] == "A"}
        b = {f[item] for k, f in frames.items() if k[1] == "B"}
        if len(a) == 1 and len(b) == 1 and a != b:
            out.append((item, a.pop(), b.pop()))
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
        runs, frames, orders, loads, where = parse(path)
        validate(path, rounds_wanted, runs, frames, orders, loads, where)
    except DataError as e:
        print(f"PARSE_ERROR {e}", file=sys.stderr)
        print(f"PARSE_ERROR {e}")
        return 2
    rounds = list(range(rounds_wanted))
    heavy = [r for r in rounds if loaded(loads, r)[1]]
    print(f"{len(rounds)} vòng đủ 6 lần chạy (2 A, 2 B, 2 A2); vòng nhiễm: hai lần cùng loại chênh > "
          f"{NOISE * 100:.0f} % (theo số đo) hoặc tải >= {LOAD:.1f}")
    print(f"Vòng tải >= {LOAD:.1f} (loại mọi số đo): {len(heavy)}/{len(rounds)}"
          + (f" ({', '.join(map(str, heavy))})" if heavy else ""))
    print("Tải từng vòng (lớn nhất của start/done): "
          + ", ".join(f"{r}:{loaded(loads, r)[0]:.2f}" for r in rounds))
    for x, y, name in [("A", "B", "A (nhánh) / B (main)"), ("A", "A2", "A / A' (sàn nhiễu A/A)")]:
        for filtered in (False, True):
            title = "đã loại vòng nhiễm" if filtered else "chưa lọc"
            print(f"\n## {name}, {title}\n")
            print("| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |")
            print("|---|---:|---:|---:|---:|---:|---:|---:|")
            for key in KEYS:
                rows = compare(runs, loads, rounds, x, y, key)
                kept = [t for t in rows if not t[2]] if filtered else rows
                print(row(key, kept, len(rows) - len(kept) if filtered else 0))
    print("\n## Dòng `khung cuối` (mọi lần chạy)\n")
    for item in FRAMES:
        seen = {}
        for (r, label, n), f in sorted(frames.items()):
            seen.setdefault(f[item], set()).add(label)
        for text, labels in seen.items():
            print(f"- {item}: `{text}` ở {', '.join(sorted(labels))}")
    mismatches = counter_mismatches(path, frames, where)
    print(f"FRAME_COUNTERS_SAME={int(not mismatches)}")
    for item, a, b in ab_differences(frames):
        print(f"FRAME_COUNTERS_AB {item}: A `{a}` / B `{b}`")
    if "--rows" in args:
        print("\n## Số thô (ms) từng lần chạy\n")
        print("| vòng | thứ tự | tải | lần | " + " | ".join(KEYS) + " |")
        print("|---|---|---:|---|" + "---:|" * len(KEYS))
        for r in rounds:
            order = orders[r][0]
            for label in LABELS:
                for n in (1, 2):
                    vals = runs[(r, label, n)]
                    cells = [f"{vals[k]:.3f}" for k in KEYS]
                    print(f"| {r} | {order} | {loaded(loads, r)[0]:.2f} | {label}{n} | " + " | ".join(cells) + " |")
    if mismatches:
        for m in mismatches:
            print(f"FRAME_COUNTERS_DIFF {m}", file=sys.stderr)
            print(f"FRAME_COUNTERS_DIFF {m}")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
