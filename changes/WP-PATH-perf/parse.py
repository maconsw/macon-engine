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
k = 0 ⇒ `tải_ngoài` < 0,25 (gần 0; 0,25 là không đạt, sửa b9 fix1); k = 1 ⇒ 0,75..1,25 (khoảng 1,0, gồm hai đầu);
k = 2 ⇒ 1,75..2,25 (khoảng 2,0, gồm hai đầu, nên ≥ `LOAD`:
vòng bị loại); và có ít nhất một vòng cho mỗi k.

Lỗi dữ liệu (thiếu, thừa, sai dạng) ⇒ `PARSE_ERROR <tệp>:<dòng>: <lý do>` ra stderr và stdout, mã thoát 2, không in
bảng. Dòng "khung cuối" khác nhau giữa các lần chạy cùng mã (A với A2, B với B) ⇒ `FRAME_COUNTERS_SAME=0`, mã 1. Kết luận
7.3 không đổi mã thoát (in ở dòng `VERDICT=`); `--gauge` trả 1 khi thước đo không đạt.

Mọi ngoại lệ khác khi đọc log (lỗi nội bộ của parser) cũng in `PARSE_ERROR` và trả mã 2, không bao giờ 0 hay 1.

Phần `--path`, `--path-verdict` (b9 fix1): bảng đầy đủ (khoá bắt buộc, số mẫu hợp lệ tối thiểu, trường và miền, điều
kiện kết luận) ở đầu phần "Chế độ `path`" dưới.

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
# k có cận trên MỞ (đăng ký: k = 0 ⇒ `tải_ngoài` < 0,25); các cận còn lại đóng (0,75..1,25 và 1,75..2,25 gồm hai đầu).
GAUGE_OPEN_UPPER = {0}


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
        if (lo is not None and value < lo) or (value >= hi if k in GAUGE_OPEN_UPPER else value > hi):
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


# --- Chế độ `path` (đăng ký b9; viết lại ở b9 fix1 theo bảng dưới) -------------------------------------------------
#
# Log của `MODE=path bash run.sh`: mỗi vòng hai ảnh chụp như ABBA; giữa chúng `=== round <i> path frame_report` rồi đầu
# ra của `frame_report path --rounds 1 --first-round <i>` (dòng `PATHM <phần> k=v ...`, cuối là `PATHM done`), và
# `=== round <i> path probe` rồi đầu ra của bản test (dòng `PROBE <phần> k=v ...`, `PROBE end tess`, `PROBE end frame`).
#
# Hai loại lỗi, tách rõ:
# - Log sai (PARSE_ERROR, mã 2, không in kết luận): thiếu vòng, phần, dòng kết thúc hay dòng của một khoá đăng ký; trường
#   thiếu, thừa, lặp, sai kiểu hay ngoài miền (`SCHEMA`); dòng lặp; log tự mâu thuẫn (dòng tóm tắt khác các dòng khung,
#   khung thiếu, trùng, sai thứ tự, khung kết thúc còn path hoãn, số khung khác `--frames 60`, số lỗi lớn hơn số khung);
#   thứ tự khối `miss`/`hit` hay thứ tự cảnh `hit` không theo vòng (mục 4 của Codex pathb9-r1).
# - Thiếu bằng chứng (CHƯA ĐỦ DỮ LIỆU): log đúng dạng nhưng một khoá bắt buộc có < `MIN_CLEAN_PATH` mẫu hợp lệ, số tất
#   định lệch giữa các vòng (thêm mã 1), hay điều kiện dùng số của khoá không thoả (vd. V không chắc). KHÔNG ĐẠT của một
#   khoá đủ bằng chứng thắng CHƯA ĐỦ DỮ LIỆU của khoá khác.
#
# Mẫu của một khoá thời gian ở vòng r: chỉ khi r sạch (`tải_ngoài < LOAD`) và điều kiện hợp lệ của hàng ở vòng r thoả.
# Trạng thái khoá (`key_status`): < 3 mẫu ⇒ CHƯA ĐỦ DỮ LIỆU; trung vị > ngưỡng VÀ nhỏ nhất > ngưỡng ⇒ KHÔNG ĐẠT; trung vị
# ≤ ngưỡng ⇒ ĐẠT; còn lại CHƯA ĐỦ DỮ LIỆU. Hàng (`row_verdict`): có khoá KHÔNG ĐẠT ⇒ KHÔNG ĐẠT; mọi khoá bắt buộc ĐẠT ⇒
# ĐẠT; còn lại CHƯA ĐỦ DỮ LIỆU. Hai lượt: cùng ĐẠT ⇒ ĐẠT, cùng KHÔNG ĐẠT ⇒ KHÔNG ĐẠT, cùng BÁO SỐ ⇒ BÁO SỐ, còn lại CHƯA
# ĐỦ DỮ LIỆU. Bảng đầy đủ (khoá bắt buộc / mẫu tối thiểu / trường và miền / điều kiện):
#
# | hàng | (a) khoá bắt buộc | (b) mẫu hợp lệ tối thiểu | (c) điều kiện dùng số (ngoài `SCHEMA`) | (d) kết luận |
# |---|---|---|---|---|
# | `hit_cpu_per_vertex` | H1, H2, H3 (nền `base` là mốc) | 3 vòng sạch mỗi cảnh | tất định qua vòng: `hitv` (V, I, P, hits, misses, culled, dropped, bytes, instance_bytes, V đóng), Δ`instance_bytes`; hits = P = `paths` của `hit`, misses = culled = dropped = 0, V > 0, `12V+4I+32P` = `bytes` (sai ⇒ log sai) = `instance_bytes` của probe = Δ`instance_bytes`, V đóng và `verts` của ví dụ `-` hay = V; mẫu: `encode_p50_ns` của cảnh và nền là số, `dropped` = 0 ở cả hai | quy tắc khoá, ngưỡng 100 ns/đỉnh |
# | `miss_stroke_per_segment` | stroke1k, stroke10k; stroke100k: N/A nếu bị từ chối (dự kiến, D-2), không thì như khoá khác | 3 vòng sạch cho Δencode; 3 cho probe khi xét KHÔNG ĐẠT | mỗi vòng: ca "từ chối" = cả hai khối có `errors` = `budget_errors` = `frames` và `dropped` = `frames`; ca "sạch" = cả hai khối `errors` = `dropped` = 0, p50 là số; còn lại (lỗi một phần, lỗi khác `Budget`) ⇒ vòng đó không có mẫu. Từ chối ở mọi vòng nhưng không dự kiến ⇒ CHƯA ĐỦ; từ chối ở một số vòng ⇒ lệch tất định (mã 1), CHƯA ĐỦ. Probe: `tess` của `poly-miter-*-s1`, `result=ok` | KHÔNG ĐẠT chỉ khi CÙNG một ca có Δencode KHÔNG ĐẠT và probe KHÔNG ĐẠT; ĐẠT khi mọi khoá không N/A có Δencode ĐẠT; ngưỡng 2.000 ns/đoạn |
# | `ns_le_u` | 30 ca `TESS_CASES` | 3 vòng sạch mỗi ca | tất định: `result`, `units`, `u_full`, `segments`; `units` > 0 (không thì không có tỉ số ⇒ CHƯA ĐỦ); `reps` 3..30, `ns_max` ≥ `ns_median` (sai ⇒ log sai) | quy tắc khoá trên ns/u, ngưỡng 1 |
# | `acount` | 13 ca `ACOUNT_CASES` | 3 vòng sạch có `result=ok` mỗi ca | tất định: `result`, `steps`, `activity`; `ns_per_step` = `ns_median/steps` (± 0,006, sai ⇒ log sai), `weight` = 170; mẫu = `ns_median/steps` | quy tắc khoá, ngưỡng 170 ns/bước |
# | `ip9` | B1, B2, B3, B4, mọi vòng | mọi vòng (tất định) | dòng `ip9` của kịch bản: khung 1..N liền, không trùng, N = `frames` của `ip9sum` ≤ 1.000, khung N `deferred` = 0 và khung trước > 0, `bound` mỗi khung = `bound` tóm tắt, `max_units` = max, `over` = số khung `units > bound` (tính lại), `result` = ok (B4: ok hay budget), `paths` đúng kịch bản (sai ⇒ log sai); (frames, max_units, bound, over) giống mọi vòng (lệch ⇒ mã 1, kịch bản CHƯA ĐỦ) | KHÔNG ĐẠT nếu một kịch bản tất định có over > 0; ĐẠT nếu cả bốn tất định và over = 0 |
# | `ip11_frames` | B1, B2, B3, đợt 1, mọi vòng | mọi vòng (tất định) | mỗi (kịch bản, đợt 0/1): dòng `bframe` khung 1..N liền, không trùng, N = `frames` của `bsum`, khung N `deferred` = 0 và khung trước > 0, `paths` đúng kịch bản (sai ⇒ log sai); (frames, app_requested) của đợt 1 giống mọi vòng (lệch ⇒ mã 1, CHƯA ĐỦ); Σ hoãn, Σ bỏ báo số (lệch ⇒ mã 1) | KHÔNG ĐẠT nếu một kịch bản tất định có frames > P hay app_requested ≠ 0; ĐẠT nếu cả ba tất định và thoả |
# | `create_buffer_init` (báo số, không ngưỡng) | Δ`upload_ns` H1..H3 so nền; `upload_ns` lớn nhất đợt 1 của B1..B3 | 3 vòng sạch mỗi khoá | như mẫu của `hit` với `upload_p50_ns`; đợt 1 có ít nhất một `upload_ns` là số | BÁO SỐ nếu mọi khoá đủ mẫu, không thì CHƯA ĐỦ DỮ LIỆU; không bao giờ ĐẠT/KHÔNG ĐẠT |
#
# `reject` (B4 ở offscreen, báo số): `errors` ≤ `frames`, `budget_errors` ≤ `errors` (sai ⇒ log sai); bảng in "mọi path bị
# bỏ ở mọi khung, chỉ lỗi Budget" (có/KHÔNG).

HIT_LIMIT_NS = 100.0  # 0,1 µs/đỉnh (mục 7, "Khung có path, cache trúng")
MISS_LIMIT_NS = 2000.0  # 2 µs/đoạn (mục 7, "Tessellation khi trượt cache", nét Butt/Miter polyline, chốt)
RATIO_LIMIT = 1.0  # ns ≤ u (D-4)
ACTIVITY_COUNT = 170  # ns/bước, `weights::ACTIVITY_COUNT` (b2); không nới
MIN_CLEAN_PATH = 3
FRAME_UNITS = 4_000_000  # `FRAME_TESSELLATION_UNITS`
PATH_FRAMES = 60  # `frame_report path --frames 60` (7.1)
IP9_MAX_FRAMES = 1_000  # probe_frame.rs `IP9_MAX_FRAMES`
TESS_REPS = (3, 30)  # probe_tess.rs `MIN_REPS`, `MAX_REPS`
HIT_SCENES = ["H1", "H2", "H3"]
HIT_ALL = ["base"] + HIT_SCENES
MISS_CASES = {"stroke1k": 1_000, "stroke10k": 10_000, "stroke100k": 99_999}
MISS_PROBE = {"stroke1k": "poly-miter-1k-s1", "stroke10k": "poly-miter-10k-s1", "stroke100k": "poly-miter-100k-s1"}
MISS_EXPECTED_REJECT = {"stroke100k"}  # 7.1: 99.999 đoạn dự kiến `U_PATH` từ chối (D-2) ⇒ "không áp dụng"
BURSTS = {"B1": 100, "B2": 100, "B3": 100, "B4": 10}
HEADLESS_BURSTS = ["B1", "B2", "B3"]  # B4: path bị trần từ chối ⇒ khung `Err(Budget)`, headless dừng; đo ở `reject`
REJECT = "B4"
BURST_IDS = [0, 1]  # 1 đợt khởi động + 1 đợt đo (`--rounds 1`)
STYLES = ["fill", "miter", "round"]
TESS_CASES = ([f"poly-{k}-{n}-s{s}" for s in (1, 2) for n in ("1k", "10k", "100k") for k in STYLES]
              + [f"bez-{k}-{n}-s{s}" for s in (1, 2) for n in ("1k", "10k") for k in STYLES])
ACOUNT_CASES = [c for c in TESS_CASES if "-fill-" in c] + [f"ring-{n}-s1" for n in (1000, 10000, 99999)]
PATH_HEAD = re.compile(r"^=== round (\d+) path (frame_report|probe)\s*$")
KV = re.compile(r"^(PATHM|PROBE) (\w+)((?: \S+=\S*)+)\s*$")
END_LINE = re.compile(r"^(PATHM|PROBE) (done|end tess|end frame)\s*$")
PATH_ROWS = ["hit_cpu_per_vertex", "miss_stroke_per_segment", "ns_le_u", "acount", "ip9", "ip11_frames",
             "create_buffer_init"]
REPORT = "BÁO SỐ"
NA = "không áp dụng"


def _uint(text):
    if not re.fullmatch(r"\d+", text):
        raise ValueError("cần số nguyên không âm")
    return int(text)


def _pint(text):
    v = _uint(text)
    if v == 0:
        raise ValueError("cần số nguyên dương")
    return v


def _uint_or_dash(text):
    return None if text == "-" else _uint(text)


def _real(text, positive=False):
    try:
        v = float(text)
    except ValueError:
        raise ValueError("cần số thực") from None
    if not math.isfinite(v) or v < 0 or (positive and v == 0):
        raise ValueError("cần số hữu hạn " + ("dương" if positive else "không âm"))
    return v


def _preal(text):
    return _real(text, positive=True)


def _text(text):
    if not text:
        raise ValueError("rỗng")
    return text


def _enum(values):
    allowed = [str(v) for v in values]

    def check(text):
        if text not in allowed:
            raise ValueError(f"ngoài {allowed}")
        return text
    return check


# Trường của mỗi loại dòng: đúng tập này (thiếu, thừa hay lặp ⇒ log sai), mỗi trường qua hàm kiểu/miền.
SCHEMA = {
    ("PATHM", "hit"): {"scene": _enum(HIT_ALL), "round": _uint, "paths": _uint, "verts": _uint_or_dash,
                       "frames": _pint, "encode_p50_ns": _uint_or_dash, "upload_p50_ns": _uint_or_dash,
                       "render_p50_ns": _uint_or_dash, "instance_bytes": _uint, "bytes_uploaded": _uint,
                       "buffers": _uint, "batches": _uint, "passes": _uint, "dropped": _uint},
    ("PATHM", "miss"): {"case": _enum(MISS_CASES), "kind": _enum(["miss", "hit"]), "round": _uint, "lines": _pint,
                        "segments": _pint, "frames": _pint, "encode_p50_ns": _uint_or_dash,
                        "render_p50_ns": _uint_or_dash, "errors": _uint, "budget_errors": _uint, "dropped": _uint,
                        "instance_bytes": _uint},
    ("PATHM", "reject"): {"scenario": _enum([REJECT]), "round": _uint, "paths": _pint, "frames": _pint,
                          "encode_p50_ns": _uint_or_dash, "render_p50_ns": _uint_or_dash, "errors": _uint,
                          "budget_errors": _uint, "dropped": _uint},
    ("PATHM", "bframe"): {"scenario": _enum(HEADLESS_BURSTS), "scale": _preal, "burst": _uint, "frame": _pint,
                          "frame_ns": _uint_or_dash, "encode_ns": _uint_or_dash, "upload_ns": _uint_or_dash,
                          "deferred": _uint, "dropped": _uint, "instance_bytes": _uint, "outcome": _text},
    ("PATHM", "bsum"): {"scenario": _enum(HEADLESS_BURSTS), "burst": _uint, "paths": _pint, "frames": _pint,
                        "app_requested": _uint},
    ("PROBE", "tess"): {"case": _enum(TESS_CASES), "segments": _pint, "scale": _preal, "tol": _preal,
                        "result": _enum(["ok", "err"]), "verts": _uint_or_dash, "indices": _uint_or_dash,
                        "reps": _pint, "ns_median": _pint, "ns_max": _pint, "units": _uint, "u_full": _uint_or_dash},
    ("PROBE", "acount", "ok"): {"case": _enum(ACOUNT_CASES), "result": _enum(["ok"]), "steps": _pint,
                                "activity": _uint, "reps": _pint, "ns_median": _pint, "ns_per_step": _real,
                                "weight": _uint},
    ("PROBE", "acount", "err"): {"case": _enum(ACOUNT_CASES), "result": _enum(["err"]), "reason": _text},
    ("PROBE", "hitv"): {"scene": _enum(HIT_SCENES), "paths": _pint, "verts": _uint, "indices": _uint, "hits": _uint,
                        "misses": _uint, "culled": _uint, "dropped": _uint, "bytes": _uint,
                        "instance_bytes": _uint, "closed_verts": _uint_or_dash},
    ("PROBE", "ip9"): {"scenario": _enum(BURSTS), "frame": _pint, "units": _uint, "bound": _uint,
                       "deferred": _uint, "misses": _uint, "hits": _uint, "result": _enum(["ok", "budget"])},
    ("PROBE", "ip9sum"): {"scenario": _enum(BURSTS), "paths": _pint, "frames": _pint, "max_units": _uint,
                          "bound": _uint, "over": _uint, "sum_caps": _uint},
}


def new_round():
    return {"parts": {}, "flags": {}, "hit": [], "miss": [], "reject": [], "bframe": [], "bsum": [], "tess": {},
            "acount": {}, "hitv": {}, "ip9": [], "ip9sum": {}}


def parse_fields(path, n, source, section, text):
    """Trường của một dòng `PATHM|PROBE <phần> k=v ...` theo `SCHEMA`: dict trường → giá trị đã đổi kiểu."""
    def fail(reason):
        raise DataError(f"{path}:{n}: {source} {section}: {reason}")
    raw = {}
    for item in text.split():
        k, eq, v = item.partition("=")
        if not eq or not k:
            fail(f"mục sai dạng {item!r}")
        if k in raw:
            fail(f"trường {k} lặp lại")
        raw[k] = v
    key = (source, section)
    if key == ("PROBE", "acount"):
        key = (source, section, raw.get("result"))
    if key not in SCHEMA:
        if source == "PROBE" and section == "acount":
            fail(f"result phải là ok hay err: {raw.get('result')!r}")
        if (source, section) not in {k[:2] for k in SCHEMA}:
            raise DataError(f"{path}:{n}: phần lạ: {section}")
        fail("dòng sai chỗ")
    schema = SCHEMA[key]
    missing = [k for k in schema if k not in raw]
    if missing:
        fail(f"thiếu trường {', '.join(missing)}")
    extra = [k for k in raw if k not in schema]
    if extra:
        fail(f"trường lạ {', '.join(extra)}")
    out = {}
    for k, check in schema.items():
        try:
            out[k] = check(raw[k])
        except ValueError as e:
            fail(f"trường {k}={raw[k]!r}: {e}")
    return out


def parse_path(path):
    """Đọc log `path`. Trả `(rounds, snaps, clk, eof)`: `rounds[vòng]` như `new_round()`; các phần có thứ tự là list
    `(dòng, trường)`, các phần theo khoá là dict khoá → `(dòng, trường)`."""
    rounds, snaps, clk = {}, {}, None
    open_round, part = None, None
    n = 0

    def fail(n, reason):
        raise DataError(f"{path}:{n}: {reason}")

    with open(path, encoding="utf-8", errors="replace") as f:
        for n, line in enumerate(f, 1):
            if line.startswith("RUN_FAILED") or line.startswith("RUN_TIMEOUT"):
                fail(n, f"lần chạy lỗi: {line.strip()}")
            m = CLK_LINE.match(line)
            if m:
                if clk is not None or snaps:
                    fail(n, "dòng CLK_TCK lặp lại hay đứng sau vòng đầu")
                value = int(m.group(1))
                if value <= 0:
                    fail(n, f"CLK_TCK phải dương: {value}")
                clk = (value, n)
                continue
            if SNAP_PREFIX.match(line):
                m = SNAP_LINE.match(line)
                if not m:
                    fail(n, f"dòng ảnh chụp sai dạng: {line.strip()}")
                r, kind = int(m.group(1)), m.group(2)
                seen = snaps.setdefault(r, {})
                if kind in seen or (kind == "done" and "start" not in seen):
                    fail(n, f"vòng {r}: dòng {kind} lặp lại hay sai thứ tự")
                if kind == "start" and open_round is not None:
                    fail(n, f"vòng {r} bắt đầu khi vòng {open_round} chưa có dòng done")
                try:
                    load, up = _real(m.group(3)), _preal(m.group(4))
                except ValueError as e:
                    fail(n, f"vòng {r}: loadavg/uptime sai: {e}")
                seen[kind] = Snap(load, up, [int(x) for x in m.group(5).split()],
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
            ends = {"frame_report": ["done"], "probe": ["end_tess", "end_frame"]}[part]
            if m.re is END_LINE:
                flag = m.group(2).replace(" ", "_")
                if flag in data["flags"]:
                    fail(n, f"vòng {open_round}: {flag} lặp lại")
                data["flags"][flag] = n
                continue
            if any(e in data["flags"] for e in ends[-1:]):
                fail(n, f"vòng {open_round}: dòng {m.group(1)} sau dòng kết thúc của phần {part}")
            section = m.group(2)
            fields = parse_fields(path, n, m.group(1), section, m.group(3))
            table = data.get(section)
            if section in ("hit", "miss", "reject", "bframe", "bsum", "ip9"):
                table.append((n, fields))
                continue
            key = {"tess": "case", "acount": "case", "hitv": "scene", "ip9sum": "scenario"}[section]
            if fields[key] in table:
                fail(n, f"vòng {open_round}: {section} {fields[key]} lặp lại (dòng {table[fields[key]][0]})")
            table[fields[key]] = (n, fields)
    return rounds, snaps, clk, n


def _frames_of(path, rows, label, want_frames, max_frames=None):
    """Dòng khung (`bframe` hay `ip9`) của một chuỗi: khung 1..N liền, không trùng, theo thứ tự log; N = `want_frames`;
    khung N `deferred` = 0, khung trước > 0. Sai ⇒ `DataError`. Trả danh sách trường."""
    if not rows:
        raise DataError(f"{path}:{want_frames[1]}: {label}: không có dòng khung nào (tóm tắt khai {want_frames[0]})")
    frames = [f for _, f in rows]
    numbers = [f["frame"] for f in frames]
    n_sum, at = want_frames
    if numbers != list(range(1, len(numbers) + 1)):
        raise DataError(f"{path}:{rows[0][0]}: {label}: khung phải là 1..N liền, không trùng, theo thứ tự; có {numbers[:12]}"
                        + (" ..." if len(numbers) > 12 else ""))
    if len(numbers) != n_sum:
        raise DataError(f"{path}:{at}: {label}: tóm tắt khai {n_sum} khung, log có {len(numbers)} dòng khung")
    if max_frames is not None and n_sum > max_frames:
        raise DataError(f"{path}:{at}: {label}: {n_sum} khung > {max_frames}")
    if frames[-1]["deferred"] != 0:
        raise DataError(f"{path}:{rows[-1][0]}: {label}: khung kết thúc {n_sum} còn {frames[-1]['deferred']} path hoãn")
    early = [f["frame"] for f in frames[:-1] if f["deferred"] == 0]
    if early:
        raise DataError(f"{path}:{rows[0][0]}: {label}: khung {early[0]} đã hết path hoãn nhưng chuỗi chưa kết thúc")
    return frames


def validate_path(path, rounds_wanted, rounds, snaps, clk, eof, check_order=True):
    """Kiểm cấu trúc và tính nhất quán của log (cột (c) của bảng phần "log sai"). Sai ⇒ `DataError`. Trả
    `{vòng: dữ liệu đã chuẩn hoá}`: `hit[cảnh]`, `miss[(ca, khối)]`, `reject`, `bsum[(kịch bản, đợt)]`,
    `bframes[(kịch bản, đợt)]`, `tess[ca]`, `acount[ca]`, `hitv[cảnh]`, `ip9[kịch bản]`, `ip9sum[kịch bản]`.
    `check_order=False` chỉ để đọc lại log cũ của b9 (trước sửa thứ tự): bỏ kiểm số vòng và thứ tự của `hit`/`miss`."""
    if clk is None:
        raise DataError(f"{path}:1: thiếu dòng CLK_TCK")
    extra = sorted(r for r in set(rounds) | set(snaps) if not 0 <= r < rounds_wanted)
    if extra:
        raise DataError(f"{path}:{eof}: vòng {extra[0]} ngoài {rounds_wanted} vòng đã cấu hình")
    out = {}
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
        for flag, text in [("done", "PATHM done"), ("end_tess", "PROBE end tess"), ("end_frame", "PROBE end frame")]:
            if flag not in d["flags"]:
                raise DataError(f"{where}: thiếu dòng `{text}` (lần chạy dừng giữa chừng hay SKIPPED?)")
        o = {}

        def one_each(rows, keyf, keys, label):
            table = {}
            for n, f in rows:
                k = keyf(f)
                if k in table:
                    raise DataError(f"{path}:{n}: vòng {r}: {label} {k} lặp lại (dòng {table[k][0]})")
                table[k] = (n, f)
            for k in keys:
                if k not in table:
                    raise DataError(f"{where}: thiếu {label} {k}")
            return table

        # hit: bốn cảnh, thứ tự xoay theo vòng (frame_report: cảnh thứ k là HIT_ALL[(k + vòng) % 4]).
        hit = one_each(d["hit"], lambda f: f["scene"], HIT_ALL, "hit")
        miss = one_each(d["miss"], lambda f: (f["case"], f["kind"]), [(c, k) for c in MISS_CASES for k in ("miss", "hit")],
                        "miss")
        reject = one_each(d["reject"], lambda f: f["scenario"], [REJECT], "reject")
        if check_order:
            want = [HIT_ALL[(k + r) % len(HIT_ALL)] for k in range(len(HIT_ALL))]
            got = [f["scene"] for _, f in d["hit"]]
            if got != want:
                raise DataError(f"{path}:{d['hit'][0][0]}: vòng {r}: thứ tự cảnh hit {got}, cần {want} (xoay theo vòng)")
            kinds = ["miss", "hit"] if r % 2 == 0 else ["hit", "miss"]
            want = [(c, k) for c in MISS_CASES for k in kinds]
            got = [(f["case"], f["kind"]) for _, f in d["miss"]]
            if got != want:
                raise DataError(f"{path}:{d['miss'][0][0]}: vòng {r}: thứ tự khối miss/hit {got}, cần {want} (đảo theo "
                                f"vòng, 7.1)")
            for n, f in d["hit"] + d["miss"] + d["reject"]:
                if f["round"] != r:
                    raise DataError(f"{path}:{n}: vòng {r}: dòng ghi round={f['round']} (thiếu --first-round?)")
        for n, f in d["hit"]:
            if f["frames"] != PATH_FRAMES:
                raise DataError(f"{path}:{n}: vòng {r}: hit {f['scene']} frames={f['frames']}, cần {PATH_FRAMES}")
        if hit["base"][1]["paths"] != 0:
            raise DataError(f"{path}:{hit['base'][0]}: vòng {r}: cảnh base phải có paths=0")
        for n, f in d["miss"] + d["reject"]:
            label = f"miss {f['case']} {f['kind']}" if "case" in f else f"reject {f['scenario']}"
            if f["frames"] != PATH_FRAMES:
                raise DataError(f"{path}:{n}: vòng {r}: {label} frames={f['frames']}, cần {PATH_FRAMES}")
            if not f["budget_errors"] <= f["errors"] <= f["frames"]:
                raise DataError(f"{path}:{n}: vòng {r}: {label}: cần budget_errors ≤ errors ≤ frames "
                                f"({f['budget_errors']}, {f['errors']}, {f['frames']})")
            if "case" in f and f["lines"] != MISS_CASES[f["case"]]:
                raise DataError(f"{path}:{n}: vòng {r}: {label}: lines={f['lines']}, cần {MISS_CASES[f['case']]}")
        if reject[REJECT][1]["paths"] != BURSTS[REJECT]:
            raise DataError(f"{path}:{reject[REJECT][0]}: vòng {r}: reject paths={reject[REJECT][1]['paths']}, cần "
                            f"{BURSTS[REJECT]}")
        o["hit"] = {k: f for k, (_, f) in hit.items()}
        o["miss"] = {k: f for k, (_, f) in miss.items()}
        o["reject"] = reject[REJECT][1]
        # burst: bsum cho mỗi (kịch bản, đợt), khung bframe khớp tóm tắt.
        bsum = one_each(d["bsum"], lambda f: (f["scenario"], f["burst"]),
                        [(s, b) for s in HEADLESS_BURSTS for b in BURST_IDS], "bsum")
        for n, f in d["bsum"]:
            if f["burst"] not in BURST_IDS:
                raise DataError(f"{path}:{n}: vòng {r}: bsum đợt {f['burst']} ngoài {BURST_IDS}")
            if f["paths"] != BURSTS[f["scenario"]]:
                raise DataError(f"{path}:{n}: vòng {r}: bsum {f['scenario']} paths={f['paths']}, cần "
                                f"{BURSTS[f['scenario']]}")
        groups = {}
        for n, f in d["bframe"]:
            if (f["scenario"], f["burst"]) not in bsum:
                raise DataError(f"{path}:{n}: vòng {r}: bframe của ({f['scenario']}, đợt {f['burst']}) không có bsum")
            groups.setdefault((f["scenario"], f["burst"]), []).append((n, f))
        o["bsum"] = {k: f for k, (_, f) in bsum.items()}
        o["bframes"] = {k: _frames_of(path, groups.get(k, []), f"vòng {r}: bframe {k[0]} đợt {k[1]}",
                                      (f["frames"], n))
                        for k, (n, f) in bsum.items()}
        # probe: tess, acount, hitv theo khoá; ip9 khớp ip9sum.
        tess = d["tess"]
        for c in TESS_CASES:
            if c not in tess:
                raise DataError(f"{where}: thiếu tess {c}")
            n, f = tess[c]
            if not TESS_REPS[0] <= f["reps"] <= TESS_REPS[1]:
                raise DataError(f"{path}:{n}: vòng {r}: tess {c} reps={f['reps']} ngoài {TESS_REPS}")
            if f["ns_max"] < f["ns_median"]:
                raise DataError(f"{path}:{n}: vòng {r}: tess {c} ns_max < ns_median")
            if (f["result"] == "ok") != (f["verts"] is not None and f["indices"] is not None):
                raise DataError(f"{path}:{n}: vòng {r}: tess {c}: verts/indices phải là số khi và chỉ khi result=ok")
        for c in ACOUNT_CASES:
            if c not in d["acount"]:
                raise DataError(f"{where}: thiếu acount {c}")
            n, f = d["acount"][c]
            if f["result"] == "ok":
                if f["weight"] != ACTIVITY_COUNT:
                    raise DataError(f"{path}:{n}: vòng {r}: acount {c} weight={f['weight']}, cần {ACTIVITY_COUNT}")
                if not TESS_REPS[0] <= f["reps"] <= TESS_REPS[1]:
                    raise DataError(f"{path}:{n}: vòng {r}: acount {c} reps={f['reps']} ngoài {TESS_REPS}")
                if abs(f["ns_per_step"] - f["ns_median"] / f["steps"]) > 0.006:
                    raise DataError(f"{path}:{n}: vòng {r}: acount {c} ns_per_step={f['ns_per_step']} khác "
                                    f"ns_median/steps = {f['ns_median'] / f['steps']:.4f}")
        for s in HIT_SCENES:
            if s not in d["hitv"]:
                raise DataError(f"{where}: thiếu hitv {s}")
            n, f = d["hitv"][s]
            if f["bytes"] != 12 * f["verts"] + 4 * f["indices"] + 32 * f["paths"]:
                raise DataError(f"{path}:{n}: vòng {r}: hitv {s} bytes={f['bytes']} khác 12V+4I+32P = "
                                f"{12 * f['verts'] + 4 * f['indices'] + 32 * f['paths']}")
        o["tess"] = {k: f for k, (_, f) in tess.items()}
        o["acount"] = {k: f for k, (_, f) in d["acount"].items()}
        o["hitv"] = {k: f for k, (_, f) in d["hitv"].items()}
        ip9rows = {}
        for n, f in d["ip9"]:
            ip9rows.setdefault(f["scenario"], []).append((n, f))
        o["ip9"], o["ip9sum"] = {}, {}
        for s in BURSTS:
            if s not in d["ip9sum"]:
                raise DataError(f"{where}: thiếu ip9sum {s}")
            n, summ = d["ip9sum"][s]
            if summ["paths"] != BURSTS[s]:
                raise DataError(f"{path}:{n}: vòng {r}: ip9sum {s} paths={summ['paths']}, cần {BURSTS[s]}")
            frames = _frames_of(path, ip9rows.get(s, []), f"vòng {r}: ip9 {s}", (summ["frames"], n), IP9_MAX_FRAMES)
            for f in frames:
                if f["bound"] != summ["bound"]:
                    raise DataError(f"{path}:{n}: vòng {r}: ip9 {s} khung {f['frame']} bound={f['bound']} khác tóm tắt "
                                    f"{summ['bound']}")
                if f["result"] != "ok" and s != REJECT:
                    raise DataError(f"{path}:{n}: vòng {r}: ip9 {s} khung {f['frame']} result={f['result']}: chỉ B4 "
                                    f"được lỗi Budget")
            if summ["max_units"] != max(f["units"] for f in frames):
                raise DataError(f"{path}:{n}: vòng {r}: ip9sum {s} max_units={summ['max_units']} khác max của khung "
                                f"{max(f['units'] for f in frames)}")
            over = sum(f["units"] > f["bound"] for f in frames)
            if summ["over"] != over:
                raise DataError(f"{path}:{n}: vòng {r}: ip9sum {s} over={summ['over']} khác số khung vượt cận tính lại "
                                f"{over}")
            o["ip9"][s], o["ip9sum"][s] = frames, summ
        out[r] = o
    return out


def key_status(values, limit):
    """Trạng thái một khoá thời gian từ mẫu hợp lệ của nó (xem đầu phần)."""
    if len(values) < MIN_CLEAN_PATH:
        return INSUFFICIENT
    med = statistics.median(values)
    if med > limit and min(values) > limit:
        return FAIL
    if med <= limit:
        return PASS
    return INSUFFICIENT


def row_verdict(statuses, required):
    """Kết luận một hàng từ trạng thái các khoá: KHÔNG ĐẠT thắng; ĐẠT khi mọi khoá bắt buộc ĐẠT."""
    if any(s == FAIL for s in statuses.values()):
        return FAIL
    if required and all(statuses.get(k) == PASS for k in required):
        return PASS
    return INSUFFICIENT


def limit_verdict(values_by_key, limit, required):
    """Quy tắc một lượt của hàng thời gian: `values_by_key[khoá]` = mẫu hợp lệ; khoá bắt buộc thiếu ⇒ không có mẫu."""
    return row_verdict({k: key_status(values_by_key.get(k, []), limit) for k in required}, required)


def combine(first, second):
    """Hai lượt của một hàng: cùng ĐẠT, cùng KHÔNG ĐẠT, cùng BÁO SỐ ⇒ giữ; còn lại CHƯA ĐỦ DỮ LIỆU."""
    if first == second and first in (PASS, FAIL, REPORT):
        return first
    return INSUFFICIENT


def stats(values):
    """`(trung vị, nhỏ nhất, lớn nhất)`; rỗng ⇒ `(None, None, None)`."""
    if not values:
        return None, None, None
    return statistics.median(values), min(values), max(values)


def rng(st, spec=".1f"):
    med, lo, hi = st
    if med is None:
        return "—"
    return f"{format(med, spec)} [{format(lo, spec)}..{format(hi, spec)}]"


def dash(v):
    return "-" if v is None else v


def path_analysis(data, loads):
    """Mọi bảng và kết luận một lượt `path` từ dữ liệu đã kiểm (`validate_path`). Trả `(dòng in, kết luận theo hàng,
    số lệch tất định)`."""
    out = []
    order = sorted(data)
    clean = [r for r in order if not loaded(loads[r])]
    mismatches = []
    verdicts = {}
    keylines = []

    def same(label, values):
        """Giá trị tất định qua mọi vòng; lệch ⇒ ghi lệch, trả `None`."""
        vals = [values(r) for r in order]
        if any(v != vals[0] for v in vals[1:]):
            mismatches.append(label)
            return None
        return vals[0]

    def note(row, key, status, n, reason=""):
        keylines.append(f"PATH_KEY {row} {key}={status} mẫu={n}" + (f" ({reason})" if reason else ""))
        return status

    out.append(f"Vòng sạch (tải_ngoài < {LOAD:.1f}): {len(clean)}/{len(order)}"
               + ("" if len(clean) >= MIN_CLEAN_PATH else
                  f" — ít hơn {MIN_CLEAN_PATH}: mọi hàng thời gian là {INSUFFICIENT}"))

    # --- hit_cpu_per_vertex, create_buffer_init (phần cảnh) ---
    out += ["", "## Khung có path, cache trúng (`hit`): CPU thêm mỗi đỉnh = (p50 `encode_ns` cảnh − p50 nền) / V", "",
            "| cảnh | path | V (probe) | I (probe) | Δ byte instance | 12V+4I+32P (probe) | V đóng | khớp | mẫu | "
            "Δencode ns/đỉnh | Δ(encode+upload) ns/đỉnh | Δrender ns/đỉnh | Δupload µs/khung | Δupload µs/MiB | Δbuffer |",
            "|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|"]
    hit_status, upload_status = {}, {}
    for scene in HIT_SCENES:
        probe = same(f"hitv {scene}", lambda r: tuple(sorted(data[r]["hitv"][scene].items())))
        dbytes = same(f"hit {scene} Δinstance_bytes",
                      lambda r: data[r]["hit"][scene]["instance_bytes"] - data[r]["hit"]["base"]["instance_bytes"])
        paths = same(f"hit {scene} paths", lambda r: data[r]["hit"][scene]["paths"])
        ex_verts = same(f"hit {scene} verts", lambda r: data[r]["hit"][scene]["verts"])
        dbuf = same(f"hit {scene} Δbuffers",
                    lambda r: data[r]["hit"][scene]["buffers"] - data[r]["hit"]["base"]["buffers"])
        p = dict(probe) if probe is not None else None
        reasons = []
        if p is None:
            reasons.append("probe lệch giữa các vòng")
        else:
            if not (p["hits"] == p["paths"] and p["misses"] == 0 and p["culled"] == 0 and p["dropped"] == 0):
                reasons.append(f"probe hits={p['hits']} misses={p['misses']} culled={p['culled']} "
                               f"dropped={p['dropped']} (cần hits = {p['paths']} path, còn lại 0)")
            if p["verts"] == 0:
                reasons.append("V = 0")
            if paths is None or paths != p["paths"]:
                reasons.append(f"số path của ví dụ {paths} khác probe {p['paths']}")
            if dbytes is None or not dbytes == p["bytes"] == p["instance_bytes"]:
                reasons.append(f"Δbyte {dbytes} / 12V+4I+32P {p['bytes']} / byte probe {p['instance_bytes']} không khớp")
            if p["closed_verts"] is not None and p["closed_verts"] != p["verts"]:
                reasons.append(f"V đóng {p['closed_verts']} khác V {p['verts']}")
            if ex_verts is not None and ex_verts != p["verts"]:
                reasons.append(f"V của ví dụ {ex_verts} khác probe {p['verts']}")
        ok = not reasons
        verts = p["verts"] if p else None
        rows = {"enc": [], "eu": [], "ren": [], "up": [], "upmib": []}
        for r in clean:
            h, b = data[r]["hit"][scene], data[r]["hit"]["base"]
            if h["dropped"] or b["dropped"]:
                continue
            if h["upload_p50_ns"] is not None and b["upload_p50_ns"] is not None:
                up = h["upload_p50_ns"] - b["upload_p50_ns"]
                rows["up"].append(up / 1000)
                if dbytes:
                    rows["upmib"].append(up / 1000 / (dbytes / 2**20))
            if h["encode_p50_ns"] is None or b["encode_p50_ns"] is None or not verts:
                continue
            enc = h["encode_p50_ns"] - b["encode_p50_ns"]
            rows["enc"].append(enc / verts)
            if h["upload_p50_ns"] is not None and b["upload_p50_ns"] is not None:
                rows["eu"].append((enc + h["upload_p50_ns"] - b["upload_p50_ns"]) / verts)
            if h["render_p50_ns"] is not None and b["render_p50_ns"] is not None:
                rows["ren"].append((h["render_p50_ns"] - b["render_p50_ns"]) / verts)
        if ok:
            hit_status[scene] = note("hit_cpu_per_vertex", scene, key_status(rows["enc"], HIT_LIMIT_NS),
                                     len(rows["enc"]))
        else:
            hit_status[scene] = note("hit_cpu_per_vertex", scene, INSUFFICIENT, len(rows["enc"]), "; ".join(reasons))
        n_up = len(rows["up"])
        upload_status[scene] = note("create_buffer_init", scene, REPORT if n_up >= MIN_CLEAN_PATH else INSUFFICIENT,
                                    n_up)
        out.append(f"| {scene} | {dash(paths)} | {dash(verts)} | {dash(p['indices'] if p else None)} | {dash(dbytes)} | "
                   f"{dash(p['bytes'] if p else None)} | {dash(p['closed_verts'] if p else None)} | "
                   f"{'có' if ok else 'KHÔNG'} | {len(rows['enc'])} | {rng(stats(rows['enc']), '.2f')} | "
                   f"{rng(stats(rows['eu']), '.2f')} | {rng(stats(rows['ren']), '.2f')} | {rng(stats(rows['up']), '.1f')} | "
                   f"{rng(stats(rows['upmib']), '.1f')} | {dash(dbuf)} |")
        if not ok:
            out.append(f"- {scene}: không dùng số: {'; '.join(reasons)}.")
    verdicts["hit_cpu_per_vertex"] = row_verdict(hit_status, HIT_SCENES)

    # --- miss_stroke_per_segment ---
    out += ["", "## Trượt cache một path mỗi khung (`miss`): ns/đoạn = (p50 `encode_ns` miss − p50 hit) / số đoạn vẽ", "",
            "| ca | đoạn vẽ | từ chối | vòng không hợp lệ | mẫu Δ / probe | Δencode ns/đoạn | Δrender ns/đoạn | "
            "probe `tessellate` ns/đoạn | probe units | trạng thái Δ / probe |",
            "|---|---:|---|---|---:|---:|---:|---:|---:|---|"]
    miss_status, direct_status, required = {}, {}, []
    for case, lines in MISS_CASES.items():
        cls = {}
        for r in order:
            m, h = data[r]["miss"][(case, "miss")], data[r]["miss"][(case, "hit")]
            if all(x["errors"] == x["budget_errors"] == x["frames"] and x["dropped"] == x["frames"] for x in (m, h)):
                cls[r] = "từ chối"
            elif all(x["errors"] == 0 and x["dropped"] == 0 for x in (m, h)):
                cls[r] = "sạch"
            else:
                cls[r] = (f"lỗi ngoài dự kiến hay một phần (miss {m['errors']}/{m['budget_errors']}/{m['dropped']}, "
                          f"hit {h['errors']}/{h['budget_errors']}/{h['dropped']})")
        rejected = {r for r in order if cls[r] == "từ chối"}
        bad = [f"{r}: {cls[r]}" for r in order if cls[r] not in ("từ chối", "sạch")]
        enc, ren, probe = [], [], []
        for r in clean:
            m, h = data[r]["miss"][(case, "miss")], data[r]["miss"][(case, "hit")]
            if cls[r] == "sạch" and m["encode_p50_ns"] is not None and h["encode_p50_ns"] is not None:
                enc.append((m["encode_p50_ns"] - h["encode_p50_ns"]) / lines)
                if m["render_p50_ns"] is not None and h["render_p50_ns"] is not None:
                    ren.append((m["render_p50_ns"] - h["render_p50_ns"]) / lines)
            t = data[r]["tess"][MISS_PROBE[case]]
            if t["result"] == "ok":
                probe.append(t["ns_median"] / lines)
        units = same(f"tess {MISS_PROBE[case]} units", lambda r: data[r]["tess"][MISS_PROBE[case]]["units"])
        if rejected and len(rejected) != len(order):
            mismatches.append(f"miss {case} từ chối ở {len(rejected)}/{len(order)} vòng")
            label = "≠"
            miss_status[case] = note("miss_stroke_per_segment", case, INSUFFICIENT, len(enc), "từ chối ở một số vòng")
            required.append(case)
        elif rejected:
            label = "có (U_PATH, D-2)" if case in MISS_EXPECTED_REJECT else "có, NGOÀI DỰ KIẾN"
            if case in MISS_EXPECTED_REJECT:
                miss_status[case] = note("miss_stroke_per_segment", case, NA, 0, "bị từ chối như dự kiến")
            else:
                miss_status[case] = note("miss_stroke_per_segment", case, INSUFFICIENT, 0, "bị từ chối ngoài dự kiến")
                required.append(case)
        else:
            label = "không"
            required.append(case)
            miss_status[case] = note("miss_stroke_per_segment", case, key_status(enc, MISS_LIMIT_NS), len(enc),
                                     "; ".join(bad))
            direct_status[case] = note("miss_stroke_per_segment", f"{case}:probe", key_status(probe, MISS_LIMIT_NS),
                                       len(probe))
        out.append(f"| {case} | {lines} | {label} | {'; '.join(bad) if bad else '—'} | {len(enc)} / {len(probe)} | "
                   f"{rng(stats(enc))} | {rng(stats(ren))} | {rng(stats(probe))} | {dash(units)} | "
                   f"{miss_status[case]} / {direct_status.get(case, '—')} |")
    # Δencode gồm cả việc ngoài tessellation: KHÔNG ĐẠT chỉ khi cùng ca có probe đo thẳng cũng KHÔNG ĐẠT.
    if any(miss_status[c] == FAIL and direct_status.get(c) == FAIL for c in MISS_CASES):
        v = FAIL
    elif required and all(miss_status[c] == PASS for c in required):
        v = PASS
    else:
        v = INSUFFICIENT
    verdicts["miss_stroke_per_segment"] = v

    # --- ns_le_u ---
    out += ["", "## `tessellate_ns` so với `tessellate_units` (probe, mọi ca; D-4: ns ≤ u)", "",
            "| ca | đoạn | kết quả | units | u đầy đủ | mẫu | ns trung vị | ns/u | ns/u lần chậm nhất | ns/đoạn | trạng thái |",
            "|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---|"]
    ratio_status = {}
    for case in TESS_CASES:
        det = same(f"tess {case} result/units/u_full/segments",
                   lambda r: tuple(data[r]["tess"][case][k] for k in ("result", "units", "u_full", "segments")))
        ns = [data[r]["tess"][case]["ns_median"] for r in clean]
        slow = [data[r]["tess"][case]["ns_max"] for r in clean]
        if det is None:
            ratios, reason, units, segs, result, u_full = [], "lệch giữa các vòng", None, None, "≠", None
        else:
            result, units, u_full, segs = det
            ratios = [x / units for x in ns] if units else []
            reason = "" if units else "units = 0: không có tỉ số"
        status = key_status(ratios, RATIO_LIMIT) if not reason else INSUFFICIENT
        ratio_status[case] = note("ns_le_u", case, status, len(ratios), reason)
        slow_ratio = max(slow) / units if slow and units else None
        out.append(f"| {case} | {dash(segs)} | {result} | {dash(units)} | {dash(u_full)} | {len(ratios)} | "
                   f"{rng(stats(ns), '.0f')} | {rng(stats(ratios), '.3f')} | "
                   f"{'—' if slow_ratio is None else format(slow_ratio, '.3f')} | "
                   f"{rng(stats([x / segs for x in ns] if segs else []), '.1f')} | {status} |")
    verdicts["ns_le_u"] = row_verdict(ratio_status, TESS_CASES)

    # --- acount ---
    out += ["", f"## Chi phí đếm `A` (`Prepared::sweep_activity`) mỗi bước, so với `ACTIVITY_COUNT` = {ACTIVITY_COUNT}",
            "", "| ca | kết quả | bước | A | mẫu | ns/bước | trạng thái |", "|---|---|---:|---:|---:|---:|---|"]
    step_status = {}
    for case in ACOUNT_CASES:
        det = same(f"acount {case} result/steps/activity",
                   lambda r: tuple(data[r]["acount"][case].get(k) for k in ("result", "steps", "activity")))
        values = [data[r]["acount"][case]["ns_median"] / data[r]["acount"][case]["steps"] for r in clean
                  if data[r]["acount"][case]["result"] == "ok"]
        if det is None:
            status = note("acount", case, INSUFFICIENT, len(values), "lệch giữa các vòng")
            det = ("≠", None, None)
        elif det[0] != "ok":
            status = note("acount", case, INSUFFICIENT, 0, "prepare lỗi (result=err): không có số")
        else:
            status = note("acount", case, key_status(values, ACTIVITY_COUNT), len(values))
        step_status[case] = status
        out.append(f"| {case} | {det[0]} | {dash(det[1])} | {dash(det[2])} | {len(values)} | "
                   f"{rng(stats(values), '.1f')} | {status} |")
    verdicts["acount"] = row_verdict(step_status, ACOUNT_CASES)

    # --- ip9, ip11_frames, create_buffer_init (phần đợt) ---
    out += ["", "## Nhiều path trượt cache cùng khung (`burst`, đợt đo; B1..B3 headless, ngân sách cửa sổ; B4 offscreen)",
            "", "| kịch bản | path | khung tới hết hàng | app tự xin | Σ hoãn | Σ bỏ | `frame_ns` lớn nhất ms | "
            "`encode_ns` lớn nhất ms | `upload_ns` lớn nhất ms | probe: khung | công lớn nhất | cận I-P9 | vượt |",
            "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
    ip9_status, ip11_status = {}, {}
    for name, paths in BURSTS.items():
        s9 = same(f"ip9sum {name}", lambda r: tuple(data[r]["ip9sum"][name][k]
                                                    for k in ("frames", "max_units", "bound", "over")))
        if s9 is None:
            ip9_status[name] = note("ip9", name, INSUFFICIENT, len(order), "lệch giữa các vòng")
            probe_cols = "≠ | ≠ | ≠ | ≠ |"
        else:
            ip9_status[name] = note("ip9", name, FAIL if s9[3] else PASS, len(order))
            probe_cols = f"{s9[0]} | {s9[1]} | {s9[2]} | {s9[3]} |"
        if name not in HEADLESS_BURSTS:
            out.append(f"| {name} | {paths} | — (phần `reject`) | — | — | — | — | — | — | {probe_cols}")
            continue
        s11 = same(f"bsum {name} đợt 1", lambda r: (data[r]["bsum"][(name, 1)]["frames"],
                                                    data[r]["bsum"][(name, 1)]["app_requested"]))
        sdef = same(f"bframe {name} Σ hoãn", lambda r: sum(f["deferred"] for f in data[r]["bframes"][(name, 1)]))
        sdrop = same(f"bframe {name} Σ bỏ", lambda r: sum(f["dropped"] for f in data[r]["bframes"][(name, 1)]))
        if s11 is None:
            ip11_status[name] = note("ip11_frames", name, INSUFFICIENT, len(order), "lệch giữa các vòng")
        else:
            bad11 = s11[0] > paths or s11[1] != 0
            ip11_status[name] = note("ip11_frames", name, FAIL if bad11 else PASS, len(order))
        mx = {"frame_ns": [], "encode_ns": [], "upload_ns": []}
        for r in clean:
            fs = data[r]["bframes"][(name, 1)]
            for k in mx:
                vals = [f[k] for f in fs if f[k] is not None]
                if vals:
                    mx[k].append(max(vals) / 1e6)
        upload_status[name] = note("create_buffer_init", name,
                                   REPORT if len(mx["upload_ns"]) >= MIN_CLEAN_PATH else INSUFFICIENT,
                                   len(mx["upload_ns"]))
        frames, asked = s11 if s11 is not None else ("≠", "≠")
        out.append(f"| {name} | {paths} | {frames} | {asked} | {dash(sdef) if sdef is not None else '≠'} | "
                   f"{dash(sdrop) if sdrop is not None else '≠'} | {rng(stats(mx['frame_ns']), '.2f')} | "
                   f"{rng(stats(mx['encode_ns']), '.2f')} | {rng(stats(mx['upload_ns']), '.2f')} | {probe_cols}")
    verdicts["ip9"] = row_verdict(ip9_status, list(BURSTS))
    verdicts["ip11_frames"] = row_verdict(ip11_status, HEADLESS_BURSTS)
    keys = HIT_SCENES + HEADLESS_BURSTS
    verdicts["create_buffer_init"] = REPORT if all(upload_status[k] == REPORT for k in keys) else INSUFFICIENT

    # B4 ở offscreen: mỗi khung một list mới, path bị trần chặn ⇒ khung `Err(Budget)`; báo số, không ngưỡng.
    rj = same(f"reject {REJECT}", lambda r: tuple(data[r]["reject"][k]
                                                  for k in ("paths", "frames", "errors", "budget_errors", "dropped")))
    if rj is None:
        all_dropped = "≠"
        rj = ("≠",) * 5
    else:
        all_dropped = "có" if rj[2] == rj[3] == rj[1] and rj[4] == rj[0] * rj[1] else "KHÔNG"
    rj_enc = [data[r]["reject"]["encode_p50_ns"] / 1e6 for r in clean if data[r]["reject"]["encode_p50_ns"] is not None]
    rj_ren = [data[r]["reject"]["render_p50_ns"] / 1e6 for r in clean if data[r]["reject"]["render_p50_ns"] is not None]
    out += ["", f"`reject` ({REJECT}, offscreen, mỗi khung {rj[0]} path mới): {rj[1]} khung, khung lỗi {rj[2]} (lỗi Budget "
            f"{rj[3]}), path bị bỏ {rj[4]}, mọi path bị bỏ ở mọi khung, chỉ lỗi Budget: {all_dropped}; p50 `encode_ns` ms "
            f"{rng(stats(rj_enc), '.3f')}; p50 `render` ms {rng(stats(rj_ren), '.3f')}."]
    out += ["", "## Trạng thái từng khoá (bảng đầy đủ của parser, b9 fix1)", ""] + keylines
    out += ["", "## Kết luận một lượt (quy tắc đăng ký b9)", "", "| hàng | ngưỡng | kết luận |", "|---|---|---|"]
    limits = {"hit_cpu_per_vertex": "≤ 100 ns/đỉnh (0,1 µs), mọi cảnh H1..H3",
              "miss_stroke_per_segment": "≤ 2.000 ns/đoạn, mọi ca không bị từ chối như dự kiến",
              "ns_le_u": "ns/u ≤ 1, mọi ca", "acount": f"≤ {ACTIVITY_COUNT} ns/bước, mọi ca",
              "ip9": "công mỗi khung ≤ ngân sách + hai path (tất định)",
              "ip11_frames": "khung tới hết hàng ≤ số path, app tự xin = 0 (tất định)",
              "create_buffer_init": "báo số, không ngưỡng (đủ mẫu ⇒ BÁO SỐ)"}
    for row in PATH_ROWS:
        out.append(f"| {row} | {limits[row]} | {verdicts[row]} |")
        out.append(f"PATH_VERDICT_KEY {row}={verdicts[row]}")
    out.append(f"PATH_DETERMINISTIC_SAME={int(not mismatches)}")
    for m in mismatches:
        out.append(f"PATH_DETERMINISTIC_DIFF {m}")
    return out, verdicts, len(mismatches)


def load_path(path, rounds_wanted, check_order=True):
    rounds, snaps, clk, eof = parse_path(path)
    data = validate_path(path, rounds_wanted, rounds, snaps, clk, eof, check_order)
    loads = {r: round_load(snaps[r], clk[0]) for r in range(rounds_wanted)}
    return data, loads


def path_report(path, rounds_wanted):
    """Báo cáo một lượt `path`. Mã 0, hay 1 khi số tất định khác nhau giữa các vòng."""
    data, loads = load_path(path, rounds_wanted)
    print_load_table(loads, list(range(rounds_wanted)))
    print()
    lines, _, bad = path_analysis(data, loads)
    print("\n".join(lines))
    return 1 if bad else 0


def path_verdict_report(paths, rounds_wanted, check_order=True):
    """Hai lượt `path`: báo cáo từng lượt rồi kết luận theo hàng (`combine`). Mã: lớn nhất của các lượt."""
    loaded_runs = [load_path(p, rounds_wanted, check_order) for p in paths]
    per_run, codes = [], []
    for k, (path, (data, loads)) in enumerate(zip(paths, loaded_runs), 1):
        print(f"# Lượt path {k}: {path}\n")
        print_load_table(loads, list(range(rounds_wanted)))
        print()
        lines, verdicts, bad = path_analysis(data, loads)
        print("\n".join(lines))
        print()
        per_run.append(verdicts)
        codes.append(1 if bad else 0)
    print("# Kết luận hai lượt `path` (đăng ký b9)\n")
    print("| hàng | lượt 1 | lượt 2 | kết luận |")
    print("|---|---|---|---|")
    for row in PATH_ROWS:
        v = combine(per_run[0][row], per_run[1][row])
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
    except Exception as e:  # noqa: BLE001 - lỗi ngoài dự kiến cũng không được thành mã 0/1 (cam kết mã 2 ở đầu tệp)
        import traceback
        traceback.print_exc()
        print(f"PARSE_ERROR lỗi nội bộ khi đọc log: {type(e).__name__}: {e}", file=sys.stderr)
        print(f"PARSE_ERROR lỗi nội bộ khi đọc log: {type(e).__name__}: {e}")
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
