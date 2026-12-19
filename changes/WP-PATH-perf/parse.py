"""Tách số của `changes/WP-PATH-perf/run.sh` (WP-PATH b9) và kết luận theo quy tắc đăng ký trước khi đo
(`changes/WP-PATH.md` mục 7.1, "Đăng ký b9"). Phần ABBA và kiểm thước đo chép NGUYÊN từ `changes/WP-MSAA-perf/parse.py`
(quy tắc WP-MSAA 7.3, không đổi hằng, không đổi cách tính); thêm `--verdict-one` (lượt `Auto` duy nhất) và phần
`--path`, `--path-verdict` (chế độ `path` của `frame_report` cộng probe nội bộ của kit), ở cuối tệp.

Dùng:
  python3 changes/WP-PATH-perf/parse.py <bench.log> --rounds N [--rows]          báo cáo một lượt ABBA
  python3 changes/WP-PATH-perf/parse.py --verdict <lượt1.log> <lượt2.log> --rounds N   kết luận 7.3 của hai lượt `Off`
  python3 changes/WP-PATH-perf/parse.py --verdict-one <lượt.log> --rounds N      kết luận một lượt (`Auto`, I-P1)
  python3 changes/WP-PATH-perf/parse.py --gauge <gauge.log> --rounds N           kiểm thước đo `tải_ngoài`
  python3 changes/WP-PATH-perf/parse.py --path <path.log> --rounds N             báo cáo một lượt `path`
  python3 changes/WP-PATH-perf/parse.py --path-verdict <p1.log> <p2.log> --rounds N   kết luận hai lượt `path`

Phần tách log (lịch ABBA, sáu lần chạy mỗi vòng, số đo, dòng "khung cuối", kiểm dữ liệu) chép từ
`changes/WP-RT1-perf/parse.py`. Hằng `NOISE = 0.03`, `LOAD = 1.0` giữ nguyên (`changes/WP-RT1-perf/parse.py:44-45`).
Chỉ đổi ĐẠI LƯỢNG so với `LOAD` (WP-MSAA 7.3, Q-M10):

    tải_ngoài(vòng) = (Δbusy của /proc/stat − ΔCPU của cây tiến trình bench) / Δt      [đơn vị: lõi]

- `busy` = tổng tám cột đầu của dòng `cpu` (user nice system idle iowait irq softirq steal) trừ idle và iowait, chia
  `CLK_TCK`. guest, guest_nice đã nằm trong user, nice nên không cộng.
- CPU của cây bench = utime + stime của chính shell `run.sh` cộng cutime + cstime (tiến trình con đã chờ xong, gồm
  `timeout`, bench và mọi luồng llvmpipe), cột 14 đến 17 của `/proc/<pid>/stat`, chia `CLK_TCK`.
- Δt = hiệu cột đầu của `/proc/uptime`.
- Mỗi vòng có hai ảnh chụp, dòng `== round <i> start, ...` và `== round <i> done, ...`, run.sh ghi bằng builtin của
  bash (không fork), ngoài mọi lần chạy bench của vòng.

loadavg 1 phút thô (lớn nhất của hai dòng start/done, như RT1) VẪN được đọc, in trong báo cáo, nhưng KHÔNG dùng để loại
vòng.

Vòng sạch cho một số đo và một phép so (X, Y): hai lần X chênh nhau ≤ 3 %, hai lần Y chênh nhau ≤ 3 % (`noisy`, như RT1)
VÀ `tải_ngoài < 1,0`. Chênh của vòng = mean(X₁, X₂) / mean(Y₁, Y₂) − 1, (X, Y) = (A, B) hay (A, A2).

Quy tắc kết luận (7.3), chỉ cho bảy số đo bị ràng buộc `BOUND` (p50 `render` của `overhead` ở bốn mức, p50 `render`
của `viewports` ở M = 0, 4, 15). Một lượt **đủ phân giải** cho một số đo khi có ≥ 8 vòng sạch ở A/B và ≥ 8 vòng sạch
ở A/A', và IQR của A/A' trên vòng sạch nằm trọn trong ±2 %. Hai lượt, xét từ trên xuống:

- KHÔNG ĐẠT: cả hai lượt đủ phân giải và cả hai trung vị A/B > +2 %; HOẶC cả hai lượt có ≥ 8 vòng sạch (ở A/B và ở
  A/A') và ở mỗi lượt trung vị A/B > +2 % và > chênh lớn nhất của A/A' trong lượt đó. "Chênh lớn nhất" đọc là độ lớn
  lớn nhất |chênh| trên các vòng sạch A/A' (bề rộng sàn nhiễu về cả hai phía; diễn giải đăng ký ở 7.3);
- ĐẠT: cả hai lượt đủ phân giải và cả hai trung vị A/B ≤ +2 %;
- CHƯA ĐỦ DỮ LIỆU: mọi trường hợp còn lại.

Kết luận chung = mức xấu nhất trong bảy số đo (KHÔNG ĐẠT, rồi CHƯA ĐỦ DỮ LIỆU, rồi ĐẠT).

Kiểm thước đo (`--gauge`): log của `MODE=gauge bash run.sh`, mỗi vòng có thêm dòng `== round <i> spinners <k>` (k tiến
trình bận một lõi chạy suốt vòng, ghim lõi ngoài lõi của bench). Đạt khi MỌI vòng nằm trong dải đăng ký `GAUGE_BANDS`:
k = 0 ⇒ `tải_ngoài` < 0,25 (gần 0); k = 1 ⇒ 0,75..1,25 (khoảng 1,0); k = 2 ⇒ 1,75..2,25 (khoảng 2,0, nên ≥ `LOAD`:
vòng bị loại); và có ít nhất một vòng cho mỗi k.

Lỗi dữ liệu (thiếu, thừa, sai dạng) ⇒ `PARSE_ERROR <tệp>:<dòng>: <lý do>` ra stderr và stdout, mã thoát 2, không in
bảng. Dòng "khung cuối" khác nhau giữa các lần chạy cùng mã (A với A2, B với B) ⇒ `FRAME_COUNTERS_SAME=0`, mã 1. Kết luận
7.3 không đổi mã thoát (in ở dòng `VERDICT=`); `--gauge` trả 1 khi thước đo không đạt.

`--verdict-one` (lượt `Auto`, chỉ một lượt nên quy tắc hai lượt không áp được; đăng ký b9): áp điều kiện của 7.3 cho một
lượt, xét từ trên xuống: KHÔNG ĐẠT nếu đủ phân giải và trung vị A/B > +2 %, hoặc ≥ 8 vòng sạch (A/B và A/A') và trung vị
A/B > +2 % và > |chênh| lớn nhất của A/A'; ĐẠT nếu đủ phân giải và trung vị A/B ≤ +2 %; còn lại CHƯA ĐỦ DỮ LIỆU.
"""

import math
import re
import statistics
import sys
from collections import namedtuple

LEVELS = ["Off", "Counters", "Timings", "GpuTimings"]
VIEWPORTS = [0, 4, 15]
KEYS = ([f"render:{lv}" for lv in LEVELS] + ["encode:Timings", "encode:GpuTimings"]
        + [f"vp:render:M{m}" for m in VIEWPORTS] + [f"vp:render95:M{m}" for m in VIEWPORTS]
        + [f"vp:encode:M{m}" for m in VIEWPORTS])
# Bảy số đo bị ràng buộc của 7.3; p95 và `encode` chỉ báo số.
BOUND = [f"render:{lv}" for lv in LEVELS] + [f"vp:render:M{m}" for m in VIEWPORTS]
FRAMES = LEVELS + [f"M{m}" for m in VIEWPORTS]
NOISE = 0.03
LOAD = 1.0
BUDGET = 2.0
MIN_CLEAN = 8
RUNS = 2
LABELS = ["A", "B", "A2"]
FAIL, INSUFFICIENT, PASS = "KHÔNG ĐẠT", "CHƯA ĐỦ DỮ LIỆU", "ĐẠT"
# Thứ tự từ xấu nhất: kết luận chung là phần tử đầu tiên có mặt.
SEVERITY = [FAIL, INSUFFICIENT, PASS]
# Dải đăng ký của phép kiểm thước đo: số tiến trình bận ⇒ (dưới, trên), `None` là không chặn.
GAUGE_BANDS = {0: (None, 0.25), 1: (0.75, 1.25), 2: (1.75, 2.25)}


def schedule(i):
    """Thứ tự sáu lần chạy của vòng `i` (lịch ABBA), như hàm `order` của run.sh: vòng chẵn A B B A, vòng lẻ B A A B,
    hai lần A2 đối xứng ở vị trí xoay theo `(i // 2) % 3`."""
    seq = [["A2", "X", "Y", "Y", "X", "A2"], ["X", "A2", "Y", "Y", "A2", "X"], ["X", "Y", "A2", "A2", "Y", "X"]]
    x, y = ("A", "B") if i % 2 == 0 else ("B", "A")
    return [{"X": x, "Y": y}.get(w, w) for w in seq[(i // 2) % 3]]


class DataError(Exception):
    """Log thiếu, thừa hay sai dạng; thông báo bắt đầu bằng `<tệp>:<dòng>:`."""


# Ảnh chụp đầu/cuối vòng: loadavg 1 phút, uptime (s), tám cột `cpu` (tick), bốn cột thời gian của cây bench (tick).
Snap = namedtuple("Snap", "loadavg uptime cpu tree line")

HEAD = re.compile(r"^=== round (\d+) run (A2|A|B) ([12]) order (\S+)")
SNAP_LINE = re.compile(r"^== round (\d+) (start|done), loadavg (\S+)[^,]*, uptime (\S+)[^,]*, cpu ((?:\d+ ){7}\d+), "
                       r"tree (\d+) (\d+) (\d+) (\d+)\s*$")
# Dòng `== round <i> start|done` không khớp `SNAP_LINE` là sai dạng (vd. thiếu cột của cây bench).
SNAP_PREFIX = re.compile(r"^== round (\d+) (start|done)\b")
SPIN_LINE = re.compile(r"^== round (\d+) spinners (\d+)\s*$")
CLK_LINE = re.compile(r"^CLK_TCK (\d+)\s*$")
LAST = re.compile(r"^### FrameReport mức (\w+) \(khung cuối: (.*)\)")
VP_LAST = re.compile(r"^### viewports M=(\d+) \(khung cuối: (.*)\)")


def parse(path):
    """Đọc log, kiểm từng dòng. Trả `(runs, frames, orders, snaps, where, clk, spinners)`:
    `runs[(vòng, nhãn, lần)] = {khoá: ms}`, `frames[(vòng, nhãn, lần)] = {mục: dòng khung cuối}`,
    `orders[vòng] = (thứ tự, dòng)`, `snaps[vòng] = {"start"|"done": Snap}`, `where[(vòng, nhãn, lần)] =
    {"head": dòng, khoá/mục: dòng}`, `clk = (CLK_TCK, dòng)` hay `None`, `spinners[vòng] = (k, dòng)`."""
    runs, frames, orders, snaps, where, spinners = {}, {}, {}, {}, {}, {}
    clk = None
    cur = None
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
        if not (math.isfinite(value) and value > 0):
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: số đo {key} phải hữu hạn và dương: {text!r}")
        runs[cur][key] = value
        where[cur][key] = n

    def frame(n, item, text):
        if item in frames[cur]:
            fail(n, f"vòng {cur[0]} lần {cur[1]} {cur[2]}: dòng khung cuối {item} lặp lại")
        frames[cur][item] = text
        where[cur][item] = n

    def number(n, r, kind, name, text, positive=False):
        try:
            value = float(text)
        except ValueError:
            fail(n, f"vòng {r}: {name} của dòng {kind} không phải số: {text!r}")
        if not (math.isfinite(value) and (value > 0 if positive else value >= 0)):
            fail(n, f"vòng {r}: {name} của dòng {kind} phải hữu hạn và {'dương' if positive else 'không âm'}: "
                    f"{text!r}")
        return value

    n = 0
    open_round = None
    with open(path, encoding="utf-8", errors="replace") as f:
        for n, line in enumerate(f, 1):
            if line.startswith("RUN_FAILED"):
                fail(n, f"lần chạy lỗi: {line.strip()}")
            if line.startswith("RUN_TIMEOUT"):
                fail(n, f"lần chạy quá hạn: {line.strip()}")
            m = CLK_LINE.match(line)
            if m:
                if clk is not None:
                    fail(n, f"dòng CLK_TCK lặp lại (dòng {clk[1]})")
                if snaps:
                    fail(n, "dòng CLK_TCK phải đứng trước vòng đầu tiên")
                value = int(m.group(1))
                if value <= 0:
                    fail(n, f"CLK_TCK phải dương: {value}")
                clk = (value, n)
                continue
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
            m = SPIN_LINE.match(line)
            if m:
                r = int(m.group(1))
                if r in spinners:
                    fail(n, f"vòng {r}: dòng spinners lặp lại (dòng {spinners[r][1]})")
                if r in snaps:
                    fail(n, f"vòng {r}: dòng spinners phải đứng trước dòng start")
                spinners[r] = (int(m.group(2)), n)
                cur = None
                continue
            if SNAP_PREFIX.match(line):
                m = SNAP_LINE.match(line)
                r = int(SNAP_PREFIX.match(line).group(1))
                if not m:
                    fail(n, f"vòng {r}: dòng ảnh chụp sai dạng (cần loadavg, uptime, cpu 8 cột, tree 4 cột): "
                            f"{line.strip()}")
                kind = m.group(2)
                load = number(n, r, kind, "loadavg", m.group(3))
                uptime = number(n, r, kind, "uptime", m.group(4), positive=True)
                cpu = [int(x) for x in m.group(5).split()]
                tree = [int(m.group(k)) for k in range(6, 10)]
                seen = snaps.setdefault(r, {})
                if kind in seen:
                    fail(n, f"vòng {r}: dòng {kind} lặp lại (dòng {seen[kind].line})")
                if kind == "done" and "start" not in seen:
                    fail(n, f"vòng {r}: dòng done trước dòng start")
                seen[kind] = Snap(load, uptime, cpu, tree, n)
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
    return runs, frames, orders, snaps, where, clk, spinners


def validate(path, rounds, runs, frames, orders, snaps, where, clk):
    """Như RT1: đủ `rounds` vòng, mỗi vòng đủ sáu lần chạy theo lịch ABBA, mỗi lần đủ số đo và dòng khung cuối. Thêm:
    có đúng một dòng `CLK_TCK`; mỗi vòng đủ hai ảnh chụp; giữa start và done, uptime tăng và mọi bộ đếm (8 cột `cpu`,
    4 cột của cây bench) không giảm. Sai ⇒ `DataError`."""
    if clk is None:
        raise DataError(f"{path}:1: thiếu dòng CLK_TCK (run.sh ghi trước vòng đầu tiên)")
    extra = sorted(r for r in set(orders) | set(snaps) if not 0 <= r < rounds)
    if extra:
        r = extra[0]
        at = orders[r][1] if r in orders else min(s.line for s in snaps[r].values())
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
            if kind not in snaps.get(r, {}):
                at = orders[r][1] if r in orders else where["eof"]
                raise DataError(f"{path}:{at}: vòng {r}: thiếu dòng ảnh chụp {kind}")
        start, done = snaps[r]["start"], snaps[r]["done"]
        if not done.uptime > start.uptime:
            raise DataError(f"{path}:{done.line}: vòng {r}: uptime không tăng ({start.uptime} → {done.uptime})")
        for name, a, b in (("cpu", start.cpu, done.cpu), ("tree", start.tree, done.tree)):
            if any(y < x for x, y in zip(a, b)):
                raise DataError(f"{path}:{done.line}: vòng {r}: bộ đếm {name} giảm ({a} → {b})")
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


def busy(cpu):
    """Tick bận của dòng `cpu`: tám cột trừ idle (cột 4) và iowait (cột 5)."""
    return sum(cpu) - cpu[3] - cpu[4]


Load = namedtuple("Load", "external raw seconds bench busy")


def round_load(snap, clk):
    """`Load` của một vòng: `external` = tải_ngoài (lõi), `raw` = loadavg 1 phút lớn nhất của start/done (chỉ báo
    cáo), `seconds` = Δt, `bench` = CPU của cây bench chia Δt (lõi), `busy` = Δbusy chia Δt (lõi)."""
    start, done = snap["start"], snap["done"]
    dt = done.uptime - start.uptime
    dbusy = (busy(done.cpu) - busy(start.cpu)) / clk
    dtree = (sum(done.tree) - sum(start.tree)) / clk
    return Load((dbusy - dtree) / dt, max(start.loadavg, done.loadavg), dt, dtree / dt, dbusy / dt)


def quantile(xs, q):
    xs = sorted(xs)
    pos = (len(xs) - 1) * q
    lo = int(pos)
    hi = min(lo + 1, len(xs) - 1)
    return xs[lo] + (xs[hi] - xs[lo]) * (pos - lo)


def noisy(vals):
    return abs(vals[0] - vals[1]) / min(vals) > NOISE


def loaded(load):
    """Vòng bị loại vì tải: `tải_ngoài >= LOAD` (không dùng loadavg thô)."""
    return load.external >= LOAD


def compare(runs, loads, rounds, x, y, key):
    """[(vòng, chênh %, nhiễm?, mean X, mean Y)] của mọi vòng."""
    out = []
    for r in rounds:
        xs = [runs[(r, x, n)][key] for n in (1, 2)]
        ys = [runs[(r, y, n)][key] for n in (1, 2)]
        mx, my = statistics.mean(xs), statistics.mean(ys)
        out.append((r, (mx / my - 1) * 100, noisy(xs) or noisy(ys) or loaded(loads[r]), mx, my))
    return out


# Tóm tắt một lượt cho một số đo (chỉ vòng sạch): số vòng sạch A/B, A/A'; trung vị A/B; IQR A/A'; |chênh| lớn nhất A/A'.
Summary = namedtuple("Summary", "n_ab n_aa med_ab q25_aa q75_aa max_aa")


def summarize(ab, aa):
    """`Summary` từ danh sách chênh % của vòng sạch A/B (`ab`) và A/A' (`aa`). Rỗng ⇒ trường số là `None`."""
    return Summary(
        len(ab), len(aa),
        statistics.median(ab) if ab else None,
        quantile(aa, 0.25) if aa else None,
        quantile(aa, 0.75) if aa else None,
        max(abs(d) for d in aa) if aa else None,
    )


def enough_rounds(s):
    return s.n_ab >= MIN_CLEAN and s.n_aa >= MIN_CLEAN


def resolved(s):
    """Lượt đủ phân giải: ≥ 8 vòng sạch ở A/B và ở A/A', IQR của A/A' nằm trọn trong ±2 %."""
    return enough_rounds(s) and -BUDGET <= s.q25_aa and s.q75_aa <= BUDGET


def verdict(summaries):
    """Kết luận 7.3 cho một số đo từ tóm tắt của đúng `RUNS` lượt, xét từ trên xuống."""
    if len(summaries) != RUNS:
        raise ValueError(f"cần đúng {RUNS} lượt, có {len(summaries)}")
    if all(resolved(s) and s.med_ab > BUDGET for s in summaries):
        return FAIL
    if all(enough_rounds(s) and s.med_ab > BUDGET and s.med_ab > s.max_aa for s in summaries):
        return FAIL
    if all(resolved(s) and s.med_ab <= BUDGET for s in summaries):
        return PASS
    return INSUFFICIENT


def overall(verdicts):
    """Mức xấu nhất trong các kết luận."""
    return next(v for v in SEVERITY if v in verdicts)


def run_summaries(runs, loads, rounds):
    """`{số đo bị ràng buộc: Summary}` của một lượt."""
    out = {}
    for key in BOUND:
        ab = [d for _, d, bad, _, _ in compare(runs, loads, rounds, "A", "B", key) if not bad]
        aa = [d for _, d, bad, _, _ in compare(runs, loads, rounds, "A", "A2", key) if not bad]
        out[key] = summarize(ab, aa)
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
    """Thông báo cho mỗi mục mà dòng khung cuối khác nhau giữa các lần chạy cùng mã (A với A2, B với B)."""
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


def load_and_check(path, rounds_wanted):
    """Đọc và kiểm một log; trả `(runs, frames, orders, loads, where, spinners)` với `loads[vòng] = Load`."""
    runs, frames, orders, snaps, where, clk, spinners = parse(path)
    validate(path, rounds_wanted, runs, frames, orders, snaps, where, clk)
    loads = {r: round_load(snaps[r], clk[0]) for r in range(rounds_wanted)}
    return runs, frames, orders, loads, where, spinners


def fmt(value, spec="+.2f"):
    return "—" if value is None else format(value, spec)


def print_load_table(loads, rounds, spinners=None):
    print("| vòng | " + ("tiến trình bận | " if spinners is not None else "")
          + "tải_ngoài (lõi) | loadavg thô | Δt s | CPU bench (lõi) | busy (lõi) | loại vì tải |")
    print("|---:|" + ("---:|" if spinners is not None else "") + "---:|---:|---:|---:|---:|---|")
    for r in rounds:
        ld = loads[r]
        spin = f"{spinners[r][0]} | " if spinners is not None else ""
        print(f"| {r} | {spin}{ld.external:.3f} | {ld.raw:.2f} | {ld.seconds:.1f} | {ld.bench:.3f} | {ld.busy:.3f} | "
              f"{'có' if loaded(ld) else 'không'} |")


def print_rule_table(summaries):
    print("| số đo | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | max abs A/A' % | đủ phân giải |")
    print("|---|---:|---:|---:|---:|---:|---|")
    for key in BOUND:
        s = summaries[key]
        iqr = "—" if s.q25_aa is None else f"{s.q25_aa:+.2f}..{s.q75_aa:+.2f}"
        print(f"| {key} | {s.n_ab} | {fmt(s.med_ab)} | {s.n_aa} | {iqr} | {fmt(s.max_aa, '.2f')} | "
              f"{'có' if resolved(s) else 'không'} |")


def load_abba(path, rounds_wanted):
    """`load_and_check` cho log ABBA: thêm lỗi khi log có dòng spinners (log của `MODE=gauge`)."""
    data = load_and_check(path, rounds_wanted)
    spinners = data[5]
    if spinners:
        _, line = min(spinners.values(), key=lambda v: v[1])
        raise DataError(f"{path}:{line}: log ABBA có dòng spinners (log của MODE=gauge?)")
    return data


def report(path, rounds_wanted, rows):
    """Báo cáo một lượt (như RT1, đại lượng tải mới, cộng bảng 7.3). Trả `(mã, summaries)`."""
    runs, frames, orders, loads, where, _ = load_abba(path, rounds_wanted)
    rounds = list(range(rounds_wanted))
    heavy = [r for r in rounds if loaded(loads[r])]
    print(f"{len(rounds)} vòng đủ 6 lần chạy (2 A, 2 B, 2 A2); vòng nhiễm: hai lần cùng loại chênh > "
          f"{NOISE * 100:.0f} % (theo số đo) hoặc tải_ngoài >= {LOAD:.1f} lõi (loadavg thô chỉ báo cáo)")
    print(f"Vòng tải_ngoài >= {LOAD:.1f} (loại mọi số đo): {len(heavy)}/{len(rounds)}"
          + (f" ({', '.join(map(str, heavy))})" if heavy else ""))
    print()
    print_load_table(loads, rounds)
    for x, y, name in [("A", "B", "A (nhánh) / B (main)"), ("A", "A2", "A / A' (sàn nhiễu A/A)")]:
        for filtered in (False, True):
            title = "đã loại vòng nhiễm" if filtered else "chưa lọc"
            print(f"\n## {name}, {title}\n")
            print("| số đo | vòng | trung vị chênh % | IQR % | dải % | vòng X chậm hơn | trung vị ms X / Y | vòng loại |")
            print("|---|---:|---:|---:|---:|---:|---:|---:|")
            for key in KEYS:
                rws = compare(runs, loads, rounds, x, y, key)
                kept = [t for t in rws if not t[2]] if filtered else rws
                print(row(key, kept, len(rws) - len(kept) if filtered else 0))
    summaries = run_summaries(runs, loads, rounds)
    print("\n## Quy tắc 7.3 của lượt này (bảy số đo bị ràng buộc, chỉ vòng sạch)\n")
    print_rule_table(summaries)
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
    if rows:
        print("\n## Số thô (ms) từng lần chạy\n")
        print("| vòng | thứ tự | tải_ngoài | loadavg | lần | " + " | ".join(KEYS) + " |")
        print("|---|---|---:|---:|---|" + "---:|" * len(KEYS))
        for r in rounds:
            order = orders[r][0]
            for label in LABELS:
                for n in (1, 2):
                    vals = runs[(r, label, n)]
                    cells = [f"{vals[k]:.3f}" for k in KEYS]
                    print(f"| {r} | {order} | {loads[r].external:.3f} | {loads[r].raw:.2f} | {label}{n} | "
                          + " | ".join(cells) + " |")
    if mismatches:
        for m in mismatches:
            print(f"FRAME_COUNTERS_DIFF {m}", file=sys.stderr)
            print(f"FRAME_COUNTERS_DIFF {m}")
        return 1, summaries
    return 0, summaries


def verdict_report(paths, rounds_wanted):
    """Báo cáo từng lượt rồi kết luận 7.3. Mã: lớn nhất của các lượt (2 lỗi dữ liệu, 1 bộ đếm lệch)."""
    codes, per_run = [], []
    # Kiểm dữ liệu của mọi lượt trước khi in bảng nào (lỗi ⇒ không in bảng, như một lượt).
    for path in paths:
        load_abba(path, rounds_wanted)
    for k, path in enumerate(paths, 1):
        print(f"# Lượt {k}: {path}\n")
        code, summaries = report(path, rounds_wanted, rows=False)
        codes.append(code)
        per_run.append(summaries)
        print()
    print("# Kết luận theo WP-MSAA 7.3 (hai lượt)\n")
    print("| số đo | lượt 1: trung vị A/B % | lượt 1 đủ phân giải | lượt 2: trung vị A/B % | lượt 2 đủ phân giải "
          "| kết luận |")
    print("|---|---:|---|---:|---|---|")
    verdicts = []
    for key in BOUND:
        ss = [p[key] for p in per_run]
        v = verdict(ss)
        verdicts.append(v)
        cells = " | ".join(f"{fmt(s.med_ab)} | {'có' if resolved(s) else 'không'}" for s in ss)
        print(f"| {key} | {cells} | {v} |")
        print(f"VERDICT_KEY {key}={v}")
    print(f"VERDICT={overall(verdicts)}")
    return max(codes)


def gauge_report(path, rounds_wanted):
    """Kiểm thước đo: mọi vòng nằm trong dải đăng ký theo số tiến trình bận. Mã 0 đạt, 1 không đạt."""
    runs, frames, orders, loads, where, spinners = load_and_check(path, rounds_wanted)
    rounds = list(range(rounds_wanted))
    for r in rounds:
        if r not in spinners:
            at = orders[r][1] if r in orders else where["eof"]
            raise DataError(f"{path}:{at}: vòng {r}: thiếu dòng spinners")
        if spinners[r][0] not in GAUGE_BANDS:
            raise DataError(f"{path}:{spinners[r][1]}: vòng {r}: số tiến trình bận {spinners[r][0]} ngoài "
                            f"{sorted(GAUGE_BANDS)}")
    print_load_table(loads, rounds, spinners)
    bad = []
    for r in rounds:
        k = spinners[r][0]
        lo, hi = GAUGE_BANDS[k]
        value = loads[r].external
        if (lo is not None and value < lo) or value > hi:
            bad.append(f"vòng {r} (k = {k}): tải_ngoài {value:.3f} ngoài dải "
                       f"{'-∞' if lo is None else lo}..{hi}")
        if k == 2 and not loaded(loads[r]):
            bad.append(f"vòng {r} (k = 2): không bị loại (tải_ngoài {value:.3f} < {LOAD})")
    for k in sorted(GAUGE_BANDS):
        vals = [loads[r].external for r in rounds if spinners[r][0] == k]
        if not vals:
            bad.append(f"không có vòng nào với k = {k}")
        else:
            print(f"GAUGE_K{k} vòng={len(vals)} tải_ngoài={', '.join(f'{v:.3f}' for v in vals)}")
    for b in bad:
        print(f"GAUGE_BAD {b}")
    print(f"GAUGE={'PASS' if not bad else 'FAIL'}")
    return 0 if not bad else 1


# --- Lượt `Auto` duy nhất (đăng ký b9) ------------------------------------------------------------------------------


def verdict_one(s):
    """Kết luận một lượt cho một số đo (điều kiện 7.3 áp cho đúng một lượt), xét từ trên xuống."""
    if resolved(s) and s.med_ab > BUDGET:
        return FAIL
    if enough_rounds(s) and s.med_ab > BUDGET and s.med_ab > s.max_aa:
        return FAIL
    if resolved(s) and s.med_ab <= BUDGET:
        return PASS
    return INSUFFICIENT


def verdict_one_report(path, rounds_wanted):
    """Báo cáo một lượt rồi kết luận một lượt (`Auto`). Mã như `report`."""
    load_abba(path, rounds_wanted)
    code, summaries = report(path, rounds_wanted, rows=False)
    print("\n# Kết luận một lượt (lượt `Auto`, I-P1 về thời gian; đăng ký b9)\n")
    print("| số đo | trung vị A/B % | đủ phân giải | kết luận |")
    print("|---|---:|---|---|")
    verdicts = []
    for key in BOUND:
        s = summaries[key]
        v = verdict_one(s)
        verdicts.append(v)
        print(f"| {key} | {fmt(s.med_ab)} | {'có' if resolved(s) else 'không'} | {v} |")
        print(f"VERDICT_ONE_KEY {key}={v}")
    print(f"VERDICT_ONE={overall(verdicts)}")
    return code


# --- Chế độ `path` (đăng ký b9) -------------------------------------------------------------------------------------
#
# Log của `MODE=path bash run.sh`: mỗi vòng hai ảnh chụp như ABBA; giữa chúng `=== round <i> path frame_report` rồi đầu
# ra của `frame_report path --rounds 1` (dòng `PATHM <phần> k=v ...`, cuối là `PATHM done`), và `=== round <i> path
# probe` rồi đầu ra của bản test (dòng `PROBE <phần> k=v ...`, `PROBE end tess`, `PROBE end frame`). Vòng có
# `tải_ngoài >= LOAD` không dùng cho số thời gian; cần >= `MIN_CLEAN_PATH` vòng sạch, nếu không mọi hàng thời gian là
# CHƯA ĐỦ DỮ LIỆU. Số tất định (đỉnh, công, số khung, I-P9) phải giống nhau ở mọi vòng (khác ⇒ mã 1).
#
# Quy tắc mỗi hàng thời gian (một lượt): giá trị của một khoá ở một vòng sạch; ĐẠT nếu với MỌI khoá, trung vị qua vòng
# sạch ≤ ngưỡng; KHÔNG ĐẠT nếu có khoá có trung vị > ngưỡng VÀ giá trị nhỏ nhất qua vòng sạch cũng > ngưỡng; còn lại
# CHƯA ĐỦ DỮ LIỆU. Hai lượt: cùng ĐẠT ⇒ ĐẠT, cùng KHÔNG ĐẠT ⇒ KHÔNG ĐẠT, còn lại CHƯA ĐỦ DỮ LIỆU.

HIT_LIMIT_NS = 100.0  # 0,1 µs/đỉnh (mục 7, "Khung có path, cache trúng")
MISS_LIMIT_NS = 2000.0  # 2 µs/đoạn (mục 7, "Tessellation khi trượt cache", nét Butt/Miter polyline, chốt)
RATIO_LIMIT = 1.0  # ns ≤ u (D-4)
ACTIVITY_COUNT = 170  # ns/bước, `weights::ACTIVITY_COUNT` (b2); không nới
MIN_CLEAN_PATH = 3
FRAME_UNITS = 4_000_000  # `FRAME_TESSELLATION_UNITS`
HIT_SCENES = ["H1", "H2", "H3"]
HIT_ALL = ["base"] + HIT_SCENES
MISS_CASES = {"stroke1k": 1_000, "stroke10k": 10_000, "stroke100k": 99_999}
MISS_PROBE = {"stroke1k": "poly-miter-1k-s1", "stroke10k": "poly-miter-10k-s1", "stroke100k": "poly-miter-100k-s1"}
BURSTS = {"B1": 100, "B2": 100, "B3": 100, "B4": 10}
HEADLESS_BURSTS = ["B1", "B2", "B3"]  # B4: path bị trần từ chối ⇒ khung `Err(Budget)`, headless dừng; đo ở `reject`
REJECT = "B4"
STYLES = ["fill", "miter", "round"]
TESS_CASES = ([f"poly-{k}-{n}-s{s}" for s in (1, 2) for n in ("1k", "10k", "100k") for k in STYLES]
              + [f"bez-{k}-{n}-s{s}" for s in (1, 2) for n in ("1k", "10k") for k in STYLES])
ACOUNT_CASES = [c for c in TESS_CASES if "-fill-" in c] + [f"ring-{n}-s1" for n in (1000, 10000, 99999)]
PATH_HEAD = re.compile(r"^=== round (\d+) path (frame_report|probe)\s*$")
KV = re.compile(r"^(PATHM|PROBE) (\w+)((?: \S+=\S*)+)\s*$")
END_LINE = re.compile(r"^(PATHM|PROBE) (done|end tess|end frame)\s*$")
PATH_ROWS = ["hit_cpu_per_vertex", "miss_stroke_per_segment", "ns_le_u", "acount", "ip9", "ip11_frames"]


def new_round():
    return {"parts": {}, "hit": {}, "miss": {}, "reject": {}, "bframe": [], "bsum": {}, "tess": {}, "acount": {},
            "hitv": {}, "ip9": [], "ip9sum": {}, "flags": set()}


def num(text):
    """Số của một trường: `-` ⇒ None; số nguyên hay thực."""
    if text == "-":
        return None
    try:
        return int(text)
    except ValueError:
        return float(text)


def parse_path(path):
    """Đọc log `path`. Trả `(rounds, snaps, clk, eof)`: `rounds[vòng]` như `new_round()`, giá trị là dict trường."""
    rounds, snaps, clk = {}, {}, None
    open_round, part = None, None
    n = 0

    def fail(n, reason):
        raise DataError(f"{path}:{n}: {reason}")

    def keyed(n, table, key, fields):
        if key in table:
            fail(n, f"vòng {open_round}: {key} lặp lại")
        table[key] = fields

    with open(path, encoding="utf-8", errors="replace") as f:
        for n, line in enumerate(f, 1):
            if line.startswith("RUN_FAILED") or line.startswith("RUN_TIMEOUT"):
                fail(n, f"lần chạy lỗi: {line.strip()}")
            m = CLK_LINE.match(line)
            if m:
                if clk is not None or snaps:
                    fail(n, "dòng CLK_TCK lặp lại hay đứng sau vòng đầu")
                clk = (int(m.group(1)), n)
                continue
            if SNAP_PREFIX.match(line):
                m = SNAP_LINE.match(line)
                if not m:
                    fail(n, f"dòng ảnh chụp sai dạng: {line.strip()}")
                r, kind = int(m.group(1)), m.group(2)
                seen = snaps.setdefault(r, {})
                if kind in seen or (kind == "done" and "start" not in seen):
                    fail(n, f"vòng {r}: dòng {kind} lặp lại hay sai thứ tự")
                seen[kind] = Snap(float(m.group(3)), float(m.group(4)), [int(x) for x in m.group(5).split()],
                                  [int(m.group(k)) for k in range(6, 10)], n)
                open_round = r if kind == "start" else None
                part = None
                continue
            m = PATH_HEAD.match(line)
            if m:
                r = int(m.group(1))
                if open_round != r:
                    fail(n, f"phần của vòng {r} nằm ngoài khối của vòng đó")
                part = m.group(2)
                data = rounds.setdefault(r, new_round())
                if part in data["parts"]:
                    fail(n, f"vòng {r}: phần {part} lặp lại")
                data["parts"][part] = n
                continue
            m = END_LINE.match(line) or KV.match(line)
            if not m:
                if line.startswith("PATHM") or line.startswith("PROBE"):
                    fail(n, f"dòng sai dạng: {line.strip()}")
                continue
            if part is None:
                fail(n, f"dòng {m.group(1)} ngoài phần nào: {line.strip()}")
            want = "PATHM" if part == "frame_report" else "PROBE"
            if m.group(1) != want:
                fail(n, f"dòng {m.group(1)} trong phần {part}")
            data = rounds[open_round]
            if m.re is END_LINE:
                flag = m.group(2).replace(" ", "_")
                if flag in data["flags"]:
                    fail(n, f"vòng {open_round}: {flag} lặp lại")
                data["flags"].add(flag)
                continue
            section = m.group(2)
            fields = {}
            for item in m.group(3).split():
                k, _, v = item.partition("=")
                fields[k] = v
            if section == "hit":
                keyed(n, data["hit"], fields.get("scene"), fields)
            elif section == "miss":
                keyed(n, data["miss"], (fields.get("case"), fields.get("kind")), fields)
            elif section == "reject":
                keyed(n, data["reject"], fields.get("scenario"), fields)
            elif section == "bframe":
                data["bframe"].append(fields)
            elif section == "bsum":
                keyed(n, data["bsum"], (fields.get("scenario"), fields.get("burst")), fields)
            elif section == "tess":
                keyed(n, data["tess"], fields.get("case"), fields)
            elif section == "acount":
                keyed(n, data["acount"], fields.get("case"), fields)
            elif section == "hitv":
                keyed(n, data["hitv"], fields.get("scene"), fields)
            elif section == "ip9":
                data["ip9"].append(fields)
            elif section == "ip9sum":
                keyed(n, data["ip9sum"], fields.get("scenario"), fields)
            else:
                fail(n, f"phần lạ: {section}")
    return rounds, snaps, clk, n


def validate_path(path, rounds_wanted, rounds, snaps, clk, eof):
    """Đủ vòng, đủ phần, đủ mọi khoá đăng ký; ảnh chụp hợp lệ. Sai ⇒ `DataError`."""
    if clk is None:
        raise DataError(f"{path}:1: thiếu dòng CLK_TCK")
    extra = sorted(r for r in set(rounds) | set(snaps) if not 0 <= r < rounds_wanted)
    if extra:
        raise DataError(f"{path}:{eof}: vòng {extra[0]} ngoài {rounds_wanted} vòng đã cấu hình")
    for r in range(rounds_wanted):
        where = f"{path}:{eof}: vòng {r}"
        for kind in ("start", "done"):
            if kind not in snaps.get(r, {}):
                raise DataError(f"{where}: thiếu dòng ảnh chụp {kind}")
        start, done = snaps[r]["start"], snaps[r]["done"]
        if not done.uptime > start.uptime:
            raise DataError(f"{path}:{done.line}: vòng {r}: uptime không tăng")
        for a, b in ((start.cpu, done.cpu), (start.tree, done.tree)):
            if any(y < x for x, y in zip(a, b)):
                raise DataError(f"{path}:{done.line}: vòng {r}: bộ đếm giảm")
        d = rounds.get(r)
        if d is None or set(d["parts"]) != {"frame_report", "probe"}:
            raise DataError(f"{where}: thiếu phần frame_report hay probe")
        need = [("done", "PATHM done"), ("end_tess", "PROBE end tess"), ("end_frame", "PROBE end frame")]
        for flag, text in need:
            if flag not in d["flags"]:
                raise DataError(f"{where}: thiếu dòng `{text}` (lần chạy dừng giữa chừng hay SKIPPED?)")
        checks = [("hit", HIT_ALL, ["encode_p50_ns", "upload_p50_ns", "render_p50_ns", "instance_bytes", "buffers"]),
                  ("miss", [(c, k) for c in MISS_CASES for k in ("miss", "hit")],
                   ["encode_p50_ns", "render_p50_ns", "errors", "frames", "lines"]),
                  ("reject", [REJECT], ["paths", "frames", "encode_p50_ns", "render_p50_ns", "errors", "dropped"]),
                  ("bsum", [(s, b) for s in HEADLESS_BURSTS for b in ("0", "1")], ["frames", "app_requested", "paths"]),
                  ("tess", TESS_CASES, ["result", "ns_median", "ns_max", "units", "segments"]),
                  ("acount", ACOUNT_CASES, ["result"]),
                  ("hitv", HIT_SCENES, ["verts", "indices", "bytes", "instance_bytes", "closed_verts"]),
                  ("ip9sum", list(BURSTS), ["frames", "max_units", "bound", "over"])]
        for table, keys, fields in checks:
            for key in keys:
                if key not in d[table]:
                    raise DataError(f"{where}: thiếu {table} {key}")
                missing = [f for f in fields if f not in d[table][key]]
                if missing:
                    raise DataError(f"{where}: {table} {key} thiếu trường {', '.join(missing)}")
        for key, fields in d["acount"].items():
            if fields["result"] == "ok" and "ns_per_step" not in fields:
                raise DataError(f"{where}: acount {key} thiếu ns_per_step")
        for f in d["bframe"]:
            for k in ("scenario", "burst", "frame", "frame_ns", "encode_ns", "upload_ns", "deferred"):
                if k not in f:
                    raise DataError(f"{where}: dòng bframe thiếu {k}")


def stats(values):
    """`(trung vị, nhỏ nhất, lớn nhất)`; rỗng ⇒ `(None, None, None)`."""
    if not values:
        return None, None, None
    return statistics.median(values), min(values), max(values)


def limit_verdict(values_by_key, limit, clean_ok):
    """Quy tắc một lượt của hàng thời gian (xem đầu phần): `values_by_key[khoá]` = giá trị ở các vòng sạch."""
    keys = [k for k, v in values_by_key.items() if v]
    if not clean_ok or not keys:
        return INSUFFICIENT
    if any(statistics.median(values_by_key[k]) > limit and min(values_by_key[k]) > limit for k in keys):
        return FAIL
    if all(statistics.median(values_by_key[k]) <= limit for k in keys):
        return PASS
    return INSUFFICIENT


def combine(first, second):
    """Hai lượt của một hàng: cùng ĐẠT ⇒ ĐẠT, cùng KHÔNG ĐẠT ⇒ KHÔNG ĐẠT, còn lại CHƯA ĐỦ DỮ LIỆU."""
    if first == second and first in (PASS, FAIL):
        return first
    return INSUFFICIENT


def same_across_rounds(rounds, table, key, field):
    """Giá trị tất định phải giống nhau ở mọi vòng; trả giá trị hay `None` khi khác."""
    values = {rounds[r][table][key][field] for r in rounds}
    return values.pop() if len(values) == 1 else None


def rng(st, spec=".1f"):
    med, lo, hi = st
    if med is None:
        return "—"
    return f"{format(med, spec)} [{format(lo, spec)}..{format(hi, spec)}]"


def path_analysis(rounds, loads):
    """Mọi bảng và kết luận một lượt `path`. Trả `(dòng in, kết luận theo hàng, số lệch tất định)`."""
    out = []
    order = sorted(rounds)
    clean = [r for r in order if not loaded(loads[r])]
    clean_ok = len(clean) >= MIN_CLEAN_PATH
    mismatches = []
    verdicts = {}

    def det(table, key, field):
        v = same_across_rounds(rounds, table, key, field)
        if v is None:
            mismatches.append(f"{table} {key} {field}")
        return v

    out.append(f"Vòng sạch (tải_ngoài < {LOAD:.1f}): {len(clean)}/{len(order)}"
               + ("" if clean_ok else f" — ít hơn {MIN_CLEAN_PATH}: mọi hàng thời gian là {INSUFFICIENT}"))

    # Khung cache trúng: CPU thêm mỗi đỉnh (Δ encode_ns), byte và đỉnh khớp probe; R-10 (Δ upload_ns).
    out += ["", "## Khung có path, cache trúng (`hit`): CPU thêm mỗi đỉnh = (p50 `encode_ns` cảnh − p50 nền) / V", "",
            "| cảnh | path | V (probe) | I (probe) | Δ byte instance | 12V+4I+32P (probe) | V đóng | khớp | "
            "Δencode ns/đỉnh | Δ(encode+upload) ns/đỉnh | Δrender ns/đỉnh | Δupload µs/khung | Δupload µs/MiB | Δbuffer |",
            "|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|"]
    per_vertex = {}
    for scene in HIT_SCENES:
        verts = num(det("hitv", scene, "verts") or "-")
        indices = num(det("hitv", scene, "indices") or "-")
        pbytes = num(det("hitv", scene, "bytes") or "-")
        pinst = num(det("hitv", scene, "instance_bytes") or "-")
        closed = num(det("hitv", scene, "closed_verts") or "-")
        paths = num(det("hit", scene, "paths") or "-")
        base_b, scene_b = det("hit", "base", "instance_bytes"), det("hit", scene, "instance_bytes")
        dbytes = None if base_b is None or scene_b is None else num(scene_b) - num(base_b)
        ok = (verts is not None and dbytes is not None and pbytes == dbytes == pinst
              and (closed is None or closed == verts))
        rows = {"enc": [], "eu": [], "ren": [], "up": [], "upmib": []}
        for r in clean:
            h, b = rounds[r]["hit"][scene], rounds[r]["hit"]["base"]
            enc = num(h["encode_p50_ns"]) - num(b["encode_p50_ns"])
            up = num(h["upload_p50_ns"]) - num(b["upload_p50_ns"])
            ren = num(h["render_p50_ns"]) - num(b["render_p50_ns"])
            if verts:
                rows["enc"].append(enc / verts)
                rows["eu"].append((enc + up) / verts)
                rows["ren"].append(ren / verts)
            rows["up"].append(up / 1000)
            if dbytes:
                rows["upmib"].append(up / 1000 / (dbytes / 2**20))
        per_vertex[scene] = rows["enc"] if ok else []
        dbuf = None
        if det("hit", scene, "buffers") is not None and det("hit", "base", "buffers") is not None:
            dbuf = num(det("hit", scene, "buffers")) - num(det("hit", "base", "buffers"))
        out.append(f"| {scene} | {paths} | {verts} | {indices} | {dbytes} | {pbytes} | {'-' if closed is None else closed} "
                   f"| {'có' if ok else 'KHÔNG'} | {rng(stats(rows['enc']), '.2f')} | {rng(stats(rows['eu']), '.2f')} | "
                   f"{rng(stats(rows['ren']), '.2f')} | {rng(stats(rows['up']), '.1f')} | "
                   f"{rng(stats(rows['upmib']), '.1f')} | {dbuf} |")
    if not all(per_vertex.values()):
        out.append("Cảnh có `khớp` = KHÔNG (hay không có vòng sạch): không biết V chắc chắn hay không có số ⇒ hàng "
                   f"{INSUFFICIENT}.")
        verdicts["hit_cpu_per_vertex"] = INSUFFICIENT
    else:
        verdicts["hit_cpu_per_vertex"] = limit_verdict(per_vertex, HIT_LIMIT_NS, clean_ok)

    # Trượt cache một path mỗi khung: Δ encode_ns (miss − hit) / đoạn; probe đo thẳng `tessellate`.
    out += ["", "## Trượt cache một path mỗi khung (`miss`): ns/đoạn = (p50 `encode_ns` miss − p50 hit) / số đoạn vẽ", "",
            "| ca | đoạn vẽ | từ chối | Δencode ns/đoạn | Δrender ns/đoạn | probe `tessellate` ns/đoạn | probe units |",
            "|---|---:|---|---:|---:|---:|---:|"]
    per_segment = {}
    for case, lines in MISS_CASES.items():
        rejected = {rounds[r]["miss"][(case, "miss")]["errors"] == rounds[r]["miss"][(case, "miss")]["frames"]
                    for r in order}
        is_rejected = rejected == {True}
        if len(rejected) != 1:
            mismatches.append(f"miss {case} errors")
        enc, ren, probe = [], [], []
        for r in clean:
            m, h = rounds[r]["miss"][(case, "miss")], rounds[r]["miss"][(case, "hit")]
            if m["encode_p50_ns"] != "-" and h["encode_p50_ns"] != "-":
                enc.append((num(m["encode_p50_ns"]) - num(h["encode_p50_ns"])) / lines)
            ren.append((num(m["render_p50_ns"]) - num(h["render_p50_ns"])) / lines)
            probe.append(num(rounds[r]["tess"][MISS_PROBE[case]]["ns_median"]) / lines)
        units = det("tess", MISS_PROBE[case], "units")
        if not is_rejected:
            per_segment[case] = enc
        out.append(f"| {case} | {lines} | {'có (U_PATH, D-2)' if is_rejected else 'không'} | {rng(stats(enc))} | "
                   f"{rng(stats(ren))} | {rng(stats(probe))} | {units} |")
    v = limit_verdict(per_segment, MISS_LIMIT_NS, clean_ok)
    if v == FAIL:
        # Δencode gồm cả việc ngoài tessellation (chèn cache, thu hồi): KHÔNG ĐẠT chỉ khi probe đo thẳng cũng vượt.
        direct = {c: [num(rounds[r]["tess"][MISS_PROBE[c]]["ns_median"]) / MISS_CASES[c] for r in clean]
                  for c in per_segment}
        if limit_verdict(direct, MISS_LIMIT_NS, clean_ok) != FAIL:
            v = INSUFFICIENT
    verdicts["miss_stroke_per_segment"] = v

    # ns ≤ u mọi ca (D-4): trung vị ns của `tessellate` so với công đã tiêu (`units`).
    out += ["", "## `tessellate_ns` so với `tessellate_units` (probe, mọi ca; D-4: ns ≤ u)", "",
            "| ca | đoạn | kết quả | units | u đầy đủ | ns trung vị | ns/u | ns/u lần chậm nhất | ns/đoạn |",
            "|---|---:|---|---:|---:|---:|---:|---:|---:|"]
    ratios = {}
    for case in TESS_CASES:
        result = det("tess", case, "result")
        units = num(det("tess", case, "units") or "-")
        u_full = det("tess", case, "u_full")
        segs = num(det("tess", case, "segments") or "-")
        ns = [num(rounds[r]["tess"][case]["ns_median"]) for r in clean]
        slow = [num(rounds[r]["tess"][case]["ns_max"]) for r in clean]
        ratios[case] = [x / units for x in ns] if units else []
        rs = stats(ratios[case])
        slow_ratio = max(slow) / units if slow and units else None
        out.append(f"| {case} | {segs} | {result} | {units} | {u_full} | {rng(stats(ns), '.0f')} | {rng(rs, '.3f')} | "
                   f"{'—' if slow_ratio is None else format(slow_ratio, '.3f')} | "
                   f"{rng(stats([x / segs for x in ns] if segs else []), '.1f')} |")
    verdicts["ns_le_u"] = limit_verdict(ratios, RATIO_LIMIT, clean_ok)

    # Công đếm `A` trong mã sản phẩm: ns mỗi bước so với ACTIVITY_COUNT.
    out += ["", f"## Chi phí đếm `A` (`Prepared::sweep_activity`) mỗi bước, so với `ACTIVITY_COUNT` = {ACTIVITY_COUNT}",
            "", "| ca | bước | A | ns/bước |", "|---|---:|---:|---:|"]
    per_step = {}
    for case in ACOUNT_CASES:
        if det("acount", case, "result") != "ok":
            out.append(f"| {case} | — | — | prepare lỗi |")
            continue
        values = [num(rounds[r]["acount"][case]["ns_per_step"]) for r in clean]
        per_step[case] = values
        out.append(f"| {case} | {det('acount', case, 'steps')} | {det('acount', case, 'activity')} | "
                   f"{rng(stats(values), '.1f')} |")
    verdicts["acount"] = limit_verdict(per_step, ACTIVITY_COUNT, clean_ok)

    # Nhiều path trượt cache: headless B1..B3 (số khung, hoãn, thời gian), offscreen B4 (`reject`), probe (I-P9).
    out += ["", "## Nhiều path trượt cache cùng khung (`burst`, đợt đo; B1..B3 headless, ngân sách cửa sổ; B4 offscreen)",
            "", "| kịch bản | path | khung tới hết hàng | app tự xin | Σ hoãn | Σ bỏ | `frame_ns` lớn nhất ms | "
            "`encode_ns` lớn nhất ms | `upload_ns` lớn nhất ms | probe: khung | công lớn nhất | cận I-P9 | vượt |",
            "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
    ip9_ok, ip11_ok, ip9_known, ip11_known = True, True, True, True
    for name, paths in BURSTS.items():
        pf = num(det("ip9sum", name, "frames") or "-")
        pmax = det("ip9sum", name, "max_units")
        bound = det("ip9sum", name, "bound")
        over = num(det("ip9sum", name, "over") or "-")
        # Số tất định khác nhau giữa các vòng (`None`) ⇒ hàng không kết luận được từ kịch bản này (mã 1 đã báo).
        if over is None:
            ip9_known = False
        elif over != 0:
            ip9_ok = False
        probe_cols = f"{pf} | {pmax} | {bound} | {over} |"
        if name not in HEADLESS_BURSTS:
            out.append(f"| {name} | {paths} | — (phần `reject`) | — | — | — | — | — | — | {probe_cols}")
            continue
        frames = num(det("bsum", (name, "1"), "frames") or "-")
        asked = num(det("bsum", (name, "1"), "app_requested") or "-")
        mx = {"frame_ns": [], "encode_ns": [], "upload_ns": []}
        deferred, dropped = set(), set()
        for r in order:
            fs = [f for f in rounds[r]["bframe"] if f["scenario"] == name and f["burst"] == "1"]
            deferred.add(sum(num(f["deferred"]) for f in fs))
            dropped.add(sum(num(f.get("dropped", "0")) for f in fs))
            if r in clean:
                for k in mx:
                    vals = [num(f[k]) for f in fs if f[k] != "-"]
                    if vals:
                        mx[k].append(max(vals) / 1e6)
        if len(deferred) != 1:
            mismatches.append(f"bframe {name} deferred")
        if len(dropped) != 1:
            mismatches.append(f"bframe {name} dropped")
        if frames is None or asked is None:
            ip11_known = False
        elif frames > paths or asked != 0:
            ip11_ok = False
        out.append(f"| {name} | {paths} | {frames} | {asked} | {deferred.pop() if len(deferred) == 1 else '≠'} | "
                   f"{dropped.pop() if len(dropped) == 1 else '≠'} | {rng(stats(mx['frame_ns']), '.2f')} | "
                   f"{rng(stats(mx['encode_ns']), '.2f')} | {rng(stats(mx['upload_ns']), '.2f')} | {probe_cols}")
    # B4 ở offscreen: mỗi khung một list mới, path bị trần chặn ⇒ khung `Err(Budget)`; báo số, không ngưỡng.
    rj_paths = num(det("reject", REJECT, "paths") or "-")
    rj_frames = num(det("reject", REJECT, "frames") or "-")
    rj_errors = num(det("reject", REJECT, "errors") or "-")
    rj_dropped = num(det("reject", REJECT, "dropped") or "-")
    all_dropped = (None if None in (rj_paths, rj_frames, rj_errors, rj_dropped)
                   else rj_errors == rj_frames and rj_dropped == rj_paths * rj_frames)
    rj_enc = [num(rounds[r]["reject"][REJECT]["encode_p50_ns"]) / 1e6 for r in clean
              if rounds[r]["reject"][REJECT]["encode_p50_ns"] != "-"]
    rj_ren = [num(rounds[r]["reject"][REJECT]["render_p50_ns"]) / 1e6 for r in clean]
    out += ["", f"`reject` ({REJECT}, offscreen, mỗi khung {rj_paths} path mới): {rj_frames} khung, khung lỗi {rj_errors}, "
            f"path bị bỏ {rj_dropped}, mọi path bị bỏ ở mọi khung: "
            f"{'—' if all_dropped is None else ('có' if all_dropped else 'KHÔNG')}; p50 `encode_ns` ms "
            f"{rng(stats(rj_enc), '.3f')}; p50 `render` ms {rng(stats(rj_ren), '.3f')}."]
    verdicts["ip9"] = FAIL if not ip9_ok else (PASS if ip9_known else INSUFFICIENT)
    verdicts["ip11_frames"] = FAIL if not ip11_ok else (PASS if ip11_known else INSUFFICIENT)
    out += ["", "## Kết luận một lượt (quy tắc đăng ký b9)", "", "| hàng | ngưỡng | kết luận |", "|---|---|---|"]
    limits = {"hit_cpu_per_vertex": "≤ 100 ns/đỉnh (0,1 µs), mọi cảnh H1..H3",
              "miss_stroke_per_segment": "≤ 2.000 ns/đoạn, mọi ca không bị từ chối",
              "ns_le_u": "ns/u ≤ 1, mọi ca", "acount": f"≤ {ACTIVITY_COUNT} ns/bước, mọi ca",
              "ip9": "công mỗi khung ≤ ngân sách + hai path (tất định)",
              "ip11_frames": "khung tới hết hàng ≤ số path, app tự xin = 0 (tất định)"}
    for row in PATH_ROWS:
        out.append(f"| {row} | {limits[row]} | {verdicts[row]} |")
        out.append(f"PATH_VERDICT_KEY {row}={verdicts[row]}")
    out.append(f"PATH_DETERMINISTIC_SAME={int(not mismatches)}")
    for m in mismatches:
        out.append(f"PATH_DETERMINISTIC_DIFF {m}")
    return out, verdicts, len(mismatches)


def load_path(path, rounds_wanted):
    rounds, snaps, clk, eof = parse_path(path)
    validate_path(path, rounds_wanted, rounds, snaps, clk, eof)
    loads = {r: round_load(snaps[r], clk[0]) for r in range(rounds_wanted)}
    return rounds, loads


def path_report(path, rounds_wanted):
    """Báo cáo một lượt `path`. Mã 0, hay 1 khi số tất định khác nhau giữa các vòng."""
    rounds, loads = load_path(path, rounds_wanted)
    print_load_table(loads, list(range(rounds_wanted)))
    print()
    lines, _, bad = path_analysis(rounds, loads)
    print("\n".join(lines))
    return 1 if bad else 0


def path_verdict_report(paths, rounds_wanted):
    """Hai lượt `path`: báo cáo từng lượt rồi kết luận theo hàng (`combine`). Mã: lớn nhất của các lượt."""
    data = [load_path(p, rounds_wanted) for p in paths]
    per_run, codes = [], []
    for k, (path, (rounds, loads)) in enumerate(zip(paths, data), 1):
        print(f"# Lượt path {k}: {path}\n")
        print_load_table(loads, list(range(rounds_wanted)))
        print()
        lines, verdicts, bad = path_analysis(rounds, loads)
        print("\n".join(lines))
        print()
        per_run.append(verdicts)
        codes.append(1 if bad else 0)
    print("# Kết luận hai lượt `path` (đăng ký b9)\n")
    print("| hàng | lượt 1 | lượt 2 | kết luận |")
    print("|---|---|---|---|")
    final = []
    for row in PATH_ROWS:
        v = combine(per_run[0][row], per_run[1][row])
        final.append(v)
        print(f"| {row} | {per_run[0][row]} | {per_run[1][row]} | {v} |")
        print(f"PATH_VERDICT {row}={v}")
    return max(codes)


def main(argv):
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    args = argv[1:]
    usage = ("dùng: parse.py <bench.log> --rounds N [--rows] | parse.py --verdict <lượt1.log> <lượt2.log> --rounds N"
             " | parse.py --verdict-one <lượt.log> --rounds N | parse.py --gauge <gauge.log> --rounds N"
             " | parse.py --path <path.log> --rounds N | parse.py --path-verdict <p1.log> <p2.log> --rounds N")
    if "--rounds" not in args:
        print(usage, file=sys.stderr)
        return 2
    i = args.index("--rounds")
    try:
        rounds_wanted = int(args[i + 1])
    except (IndexError, ValueError):
        print(usage, file=sys.stderr)
        return 2
    rest = args[:i] + args[i + 2:]
    if rounds_wanted < 1:
        print(usage, file=sys.stderr)
        return 2
    rows = "--rows" in rest
    rest = [a for a in rest if a != "--rows"]
    try:
        if rest[:1] == ["--verdict"]:
            if len(rest) != 1 + RUNS:
                print(usage, file=sys.stderr)
                return 2
            return verdict_report(rest[1:], rounds_wanted)
        if rest[:1] == ["--gauge"]:
            if len(rest) != 2:
                print(usage, file=sys.stderr)
                return 2
            return gauge_report(rest[1], rounds_wanted)
        if rest[:1] == ["--verdict-one"]:
            if len(rest) != 2:
                print(usage, file=sys.stderr)
                return 2
            return verdict_one_report(rest[1], rounds_wanted)
        if rest[:1] == ["--path"]:
            if len(rest) != 2:
                print(usage, file=sys.stderr)
                return 2
            return path_report(rest[1], rounds_wanted)
        if rest[:1] == ["--path-verdict"]:
            if len(rest) != 1 + RUNS:
                print(usage, file=sys.stderr)
                return 2
            return path_verdict_report(rest[1:], rounds_wanted)
        if len(rest) != 1 or rest[0].startswith("--"):
            print(usage, file=sys.stderr)
            return 2
        return report(rest[0], rounds_wanted, rows)[0]
    except DataError as e:
        print(f"PARSE_ERROR {e}", file=sys.stderr)
        print(f"PARSE_ERROR {e}")
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
