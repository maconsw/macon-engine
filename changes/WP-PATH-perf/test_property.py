"""Kiểm thuộc tính của parse.py (b9 fix3, phần B của yêu cầu pathb9-fix3): mô hình tham chiếu ngẫu nhiên và đột biến
hoá tự động, cho cả đường ABBA (`--verdict`, `--verdict-one`, `--gauge`) lẫn đường `path` (`--path`, `--path-verdict`).

Ba lớp kiểm:

1. Bộ sinh log hợp lệ có đáp án biết trước. Mỗi log là một CẤU TRÚC (vòng, ảnh chụp, từng trường của từng dòng, viết
   sẵn thành chữ) rồi mới in ra văn bản, mỗi dòng mang vai trò: `ignore` (parser không đọc), `data` (dòng số liệu),
   `marker` (dòng cấu trúc: ảnh chụp, đầu phần, dòng kết thúc, CLK_TCK, OTHERS_*). Đáp án là của MÔ HÌNH THAM CHIẾU
   viết lại độc lập từ quy tắc đăng ký (7.3 cho ABBA, 7.1 và bảng ràng buộc chéo cho `path`): nó đọc cấu trúc chứ không
   đọc văn bản, không gọi hàm nào của parse.py, có hằng, kiểu trường, phép làm tròn, trung vị, phân vị của riêng nó.
   Parser phải cho đúng các dòng máy đọc, bảng 7.3 của từng lượt, cột tải và mã thoát của mô hình.
2. Đột biến hoá: mỗi lần đúng MỘT biến đổi, trên một dòng hay một trường, của một log hợp lệ.
   - Mức văn bản (xoá, nhân đôi, di chuyển dòng cấu trúc, hoán đổi hai dòng liền nhau, cắt cụt, lặp cả tệp, chèn dòng
     lạ, hai đầu vào là cùng một lượt): định luật (a) TỪ CHỐI (mã 2) cho mọi biến đổi đụng dòng `data`/`marker`;
     (c) ĐÚNG KẾT LUẬN GỐC (cùng dòng máy đọc, cùng mã) khi chỉ đụng dòng `ignore`; di chuyển/hoán đổi chỉ qua dòng
     `ignore`/`marker` thì (a) hoặc (c).
   - Mức trường (thay một giá trị bằng 0, -1, nan, inf, 1e30, số rất lớn, chữ, rỗng, 1.5, `-`, giá trị hợp lệ khác
     của khoá/scale/tên ca, đổi tên trường): mô hình đọc cấu trúc đã đổi và cho đáp án (E = phải từ chối, hay kết luận
     đầy đủ); parser phải khớp. Thêm định luật (b): nếu không từ chối thì không hàng nào được TỐT HƠN log gốc (không
     bao giờ nâng CHƯA ĐỦ/KHÔNG ĐẠT lên ĐẠT, CHƯA ĐỦ lên BÁO SỐ), trừ các trường trong `LEGIT_BETTER` (danh sách nhỏ,
     mỗi mục có lý do theo quy tắc đăng ký; mô hình vẫn phải khớp đúng). Trường trong `MEANINGLESS` (danh sách nhỏ,
     mỗi mục có lý do) phải cho (a) hoặc (c).
   - Mọi lần chạy: không bao giờ có lỗi nội bộ (Traceback); có mã 0/1 thì in đủ mọi hàng kết luận.
   - Quét có hệ thống (`SweepTest`, đường `path`): mọi lớp trường (loại dòng × kết quả ok/err × trường, mọi cột ảnh chụp)
     nhận mọi giá trị đúng kiểu gần giá trị cũ (`near_values`: ±1 đơn vị, 0, `-` ↔ số, giá trị khác của enum); cùng
     mô hình và định luật. Đột biến ngẫu nhiên hiếm khi chạm trường hiếm (vd. `cap1` của `ip9sum`), lượt quét thì luôn.
3. Ca của các vòng review trước bị các định luật này khoá: xem bảng "tái tạo lỗi cũ" ở `changes/WP-PATH-perf.md`.
4. Metadata (b9 fix5, mục chặn 2 của Codex): mọi log sinh ra mang dòng `KIT_META` (vai trò `marker`) hợp lệ cho chế độ
   của nó, hai lượt của một kết luận cùng metadata. Mô hình có luật metadata riêng (`model_meta`, `model_metas`). Đột
   biến hoá thêm biến đổi của dòng này (`meta_mutation`); `SweepTest.test_meta` quét mọi khoá × mọi giá trị ở cả năm chế
   độ, từng lượt. Định luật cho lớp `("meta", …)`: từ chối hay ĐÚNG kết luận gốc (metadata không vào số đo). Đọc lại
   bằng `--legacy-log` (log bỏ dòng `KIT_META`) phải cho đúng kết luận gốc, mỗi dòng máy đọc thành `LEGACY ` + dòng với
   `=` đổi thành `: ` (b9 fix6: không token `VERDICT=` nào), mã = mã gốc + 3; log có `KIT_META` kèm cờ đó bị từ chối.
   b9 fix6: thêm khoá `fr`; `kit` phải bằng băm kit của chính parser được kiểm (`PARSER_KIT`).
5. Định danh lượt (b9 fix6, mục 2, 3, 10 của QC pathb9-fix5): mô hình coi hai lượt là một khi chúng dùng chung BẤT KỲ
   ảnh chụp nào (cùng uptime hay cùng 8 bộ đếm cpu, so theo giá trị), và từ chối khoảng giữa hai vòng > 10 s
   ([snap.gap]); bộ sinh có một khoảng đúng 10 s ở mỗi lượt lẻ. Biến đổi hai lượt thêm: cùng lượt khác dạng số, cùng
   lượt đổi một ảnh chụp, log ghép từ hai lượt (`SameRunTest` chạy đủ ba loại trên mọi log gốc; đáp án [run.distinct]).
   b9 fix7 (mục 2, 3 của QC pathb9-fix6 r2): bộ sinh cho bộ đếm liền qua khoảng giữa hai vòng (Σ tick = CPU · khoảng ·
   100, cây không đổi), mô hình có luật [snap.span] riêng; `SameRunTest` thêm log ghép ĐỨNG MỘT MÌNH, dịch để chỉ một ô
   bắt được: bộ đếm liền mạch với khoảng uptime thật ⇒ [snap.gap]; uptime và cây dịch, cpu như lượt chạy sau ⇒
   [snap.span].

Seed cố định, in ra stderr; đổi bằng biến môi trường `WP_PATH_PROP_SEED`. Số log và số biến đổi: `WP_PATH_PROP_SCALE`
(hệ số, mặc định 1). Parser được kiểm: `WP_PATH_PARSE` (đường dẫn tệp, mặc định parse.py cùng thư mục), để chạy cùng
bộ kiểm trên bản chép có lỗi cũ.

Chạy từ gốc repo: python -m unittest discover -s changes/WP-PATH-perf -p "test_*.py"
"""

import contextlib
import importlib.util
import io
import os
import random
import re
import sys
import tempfile
import unittest
from fractions import Fraction as Fr

HERE = os.path.dirname(os.path.abspath(__file__))
SEED = int(os.environ.get("WP_PATH_PROP_SEED", "20261220"))
SCALE = float(os.environ.get("WP_PATH_PROP_SCALE", "1"))


def _load_parser():
    path = os.environ.get("WP_PATH_PARSE", os.path.join(HERE, "parse.py"))
    spec = importlib.util.spec_from_file_location("parse_under_test", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


P = _load_parser()


def count(n):
    return max(1, int(n * SCALE))


# --- Số học riêng của mô hình (không dùng parse.py) ------------------------------------------------------------------

DEC = re.compile(r"[0-9]+(?:\.[0-9]+)?")


class Reject(Exception):
    """Mô hình: log phải bị từ chối (ô E)."""


def dec(text):
    """Số thập phân không âm viết trong log ⇒ Fraction; dạng khác ⇒ None."""
    return Fr(text) if DEC.fullmatch(text) else None


def median(xs):
    s = sorted(xs)
    n = len(s)
    return s[n // 2] if n % 2 else (s[n // 2 - 1] + s[n // 2]) / 2


def quantile7(xs, q):
    s = sorted(xs)
    pos = (len(s) - 1) * q
    lo = pos.numerator // pos.denominator
    hi = min(lo + 1, len(s) - 1)
    return s[lo] + (s[hi] - s[lo]) * (pos - lo)


def show(x, digits, plus=False):
    """In `x` (Fraction) với `digits` chữ số thập phân, làm tròn nửa ra xa 0 từ giá trị đúng; dấu theo `x`."""
    x = Fr(x)
    a = abs(x) * 10 ** digits
    r = (a + Fr(1, 2)).numerator // (a + Fr(1, 2)).denominator
    body = str(r // 10 ** digits) + (f".{r % 10 ** digits:0{digits}d}" if digits else "")
    return ("-" if x < 0 else "+" if plus else "") + body


# --- Kết quả của parser ----------------------------------------------------------------------------------------------

def run_parser(args):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = P.main(["parse.py"] + args)
    return code, out.getvalue(), err.getvalue()


def write(folder, name, lines, raw=None):
    path = os.path.join(folder, name)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(raw if raw is not None else "\n".join(lines) + "\n")
    return path


LOAD_ROW = re.compile(r"^\| ([0-9]+) \| (?:[0-9]+ \| )?(-?[0-9.]+) \| -?[0-9.]+ \| -?[0-9.]+ \| -?[0-9.]+ \| -?[0-9.]+ \| "
                      r"(có|không) \|$")
MACHINE = re.compile(r"^(VERDICT_KEY|VERDICT_ONE_KEY|VERDICT_ONE|VERDICT|FRAME_COUNTERS_SAME|GAUGE_K[0-9]|GAUGE_BAD|GAUGE|"
                     r"PATH_KEY|PATH_VERDICT_KEY|PATH_VERDICT|PATH_DETERMINISTIC_SAME|PATH_DETERMINISTIC_DIFF)\b[ =]?(.*)$")


def chunks(out, header):
    """Tách đầu ra theo dòng tiêu đề của từng lượt (`# Lượt `); phần sau lượt cuối thuộc phần chung."""
    parts, cur = [], []
    for line in out.splitlines():
        if line.startswith(header) and cur:
            parts.append(cur)
            cur = []
        cur.append(line)
    parts.append(cur)
    return parts


def signature(code, out):
    """Phần so sánh được của một lần chạy: mã, cột tải, hàng bảng 7.3, dòng máy đọc (PATH_KEY bỏ lý do, DIFF chỉ giữ mã
    ô, GAUGE_BAD chỉ đếm)."""
    loads, rules, machine = [], [], []
    bad = 0
    for line in out.splitlines():
        m = LOAD_ROW.match(line)
        if m:
            loads.append((int(m.group(1)), m.group(2), m.group(3)))
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")] if line.startswith("| ") else []
        if len(cells) == 7 and cells[-1] in ("có", "không") and re.fullmatch(r"(render:\w+|vp:render:M[0-9]+)", cells[0]):
            rules.append(line)
            continue
        m = MACHINE.match(line)
        if not m:
            continue
        kind, rest = m.group(1), m.group(2)
        if kind == "GAUGE_BAD":
            bad += 1
        elif kind == "PATH_KEY":
            k = re.match(r"(\S+) (\S+)=(.+?) mẫu=([0-9]+)", rest)
            machine.append(("PATH_KEY", k.groups()))
        elif kind == "PATH_DETERMINISTIC_DIFF":
            machine.append((kind, re.findall(r"\[([\w.]+)\]$", rest)[0]))
        else:
            machine.append((kind, rest))
    return {"code": code, "loads": loads, "rules": rules, "machine": sorted(machine), "gauge_bad": bad}


def fenced(out):
    """Các dòng trong khối mã ```text của đầu ra (nơi parser in dòng máy đọc)."""
    lines, inside = [], False
    for line in out.splitlines():
        if line.startswith("```"):
            inside = not inside
        elif inside:
            lines.append(line)
    return lines


def internal_error(out, err):
    return "Traceback" in err or "lỗi nội bộ" in out


# --- ABBA: hằng đăng ký (7.3) và định dạng log của run.sh -------------------------------------------------------------

A_LEVELS = ["Off", "Counters", "Timings", "GpuTimings"]
A_VPS = [0, 4, 15]
A_KEYS = ([f"render:{lv}" for lv in A_LEVELS] + ["encode:Timings", "encode:GpuTimings"]
          + [f"vp:render:M{m}" for m in A_VPS] + [f"vp:render95:M{m}" for m in A_VPS] + [f"vp:encode:M{m}" for m in A_VPS])
A_BOUND = [f"render:{lv}" for lv in A_LEVELS] + [f"vp:render:M{m}" for m in A_VPS]
A_ITEMS = A_LEVELS + [f"M{m}" for m in A_VPS]
A_BASE = {"render:Off": 30, "render:Counters": 31, "render:Timings": 32, "render:GpuTimings": 33,
          "encode:Timings": Fr(7, 2), "encode:GpuTimings": Fr(7, 2), "vp:render:M0": 8, "vp:render:M4": 12,
          "vp:render:M15": 23, "vp:render95:M0": 10, "vp:render95:M4": 14, "vp:render95:M15": 25, "vp:encode:M0": 1,
          "vp:encode:M4": Fr(7, 5), "vp:encode:M15": Fr(5, 2)}
A_FRAME = {"Off": "0 primitive, 0 lượt vẽ, 0 pass, 0 byte instance, 0 byte tải lên",
           "Counters": "60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên",
           "Timings": "60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên",
           "GpuTimings": "60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên",
           "M0": "400 primitive, 1 lượt vẽ, 1 pass, 25600 byte instance",
           "M4": "524 primitive, 9 lượt vẽ, 5 pass, 33536 byte instance",
           "M15": "865 primitive, 31 lượt vẽ, 16 pass, 55360 byte instance"}
NOISE, LOAD, BUDGET, MIN_CLEAN = Fr(3, 100), Fr(1), Fr(2), 8
PASS, FAIL, INSUF, REPORT, NA = "ĐẠT", "KHÔNG ĐẠT", "CHƯA ĐỦ DỮ LIỆU", "BÁO SỐ", "không áp dụng"
GAUGE = {0: (None, Fr(1, 4), True), 1: (Fr(3, 4), Fr(5, 4), False), 2: (Fr(7, 4), Fr(9, 4), False)}


def abba_order(i):
    """Lịch sáu lần chạy của vòng i (hàm `order` của run.sh): X Y Y X với (X, Y) = (A, B) ở vòng chẵn, (B, A) ở vòng
    lẻ; hai lần A2 chiếm cặp vị trí đối xứng (0, 5), (1, 4), (2, 3) xoay theo (i // 2) % 3."""
    x, y = ("A", "B") if i % 2 == 0 else ("B", "A")
    pair = [(0, 5), (1, 4), (2, 3)][(i // 2) % 3]
    seq = [None] * 6
    for p in pair:
        seq[p] = "A2"
    for p, w in zip([p for p in range(6) if p not in pair], (x, y, y, x)):
        seq[p] = w
    return seq


# --- Ảnh chụp (chung hai đường) ---------------------------------------------------------------------------------------

# Trần khoảng giữa hai vòng (đăng ký b9 fix6 [snap.gap]): uptime(start r + 1) − uptime(done r) ≤ 10 s.
GAP_MAX = Fr(10)
# Bộ đếm liền qua khoảng giữa hai vòng (đăng ký b9 fix7 [snap.span]): sai số 0,1 s của Σ tick; cây tăng ≤ 10 tick.
SPAN_SLACK = Fr(1, 10)
TREE_GAP = 10


def gen_snaps(rng, rounds, run_id, externals, cpus=None):
    """Ảnh chụp start/done của mỗi vòng cho `tải_ngoài` = externals[i] (Fraction, lõi), như máy thật: số CPU cố định,
    Σ tick tám cột = CPU · Δt · CLK, cây bench nằm trong busy, uptime không giảm qua các vòng."""
    clk = 100
    # `cpus` ghi đè số CPU (b9 fix7: hai lượt ghép cùng một máy); vẫn lấy số ngẫu nhiên như trước.
    drawn = rng.choice([8, 16, 28, 28])
    cpus = cpus or drawn
    bench = rng.choice([Fr(5, 2), Fr(3), Fr(4)])
    up = Fr(rng.randrange(1_000, 900_000)) + run_id * 10_000_000
    cols = [rng.randrange(10 ** 6, 10 ** 8) for _ in range(8)]
    tree = [rng.randrange(0, 5), rng.randrange(0, 5), rng.randrange(0, 10 ** 6), rng.randrange(0, 1000)]
    snaps = []
    for i in range(rounds):
        cs = rng.randrange(10_000, 18_000)
        if clk == 250 and cs % 2:
            cs += 1
        dt = Fr(cs, 100)
        ticks = dt * clk
        start = {"load": show(Fr(rng.randrange(0, 300), 100), 2), "up": show(up, 2), "up2": "1.00",
                 "cpu": [str(c) for c in cols], "tree": [str(t) for t in tree]}
        dtree = int(bench * ticks)
        ext = externals[i] * ticks
        x = ext.numerator // ext.denominator
        dbusy = dtree + x
        total = int(cpus * ticks)
        iowait = rng.randrange(0, 50)
        sys_ = rng.randrange(0, max(1, dbusy // 10))
        user = dbusy - sys_
        idle = total - dbusy - iowait
        assert idle > 0
        cols = [cols[0] + user, cols[1], cols[2] + sys_, cols[3] + idle, cols[4] + iowait] + cols[5:]
        tree = [tree[0], tree[1], tree[2] + dtree, tree[3]]
        up += dt
        done = {"load": show(Fr(rng.randrange(0, 300), 100), 2), "up": show(up, 2), "up2": "1.00",
                "cpu": [str(c) for c in cols], "tree": [str(t) for t in tree]}
        snaps.append((start, done))
        gap = Fr(rng.randrange(0, 300), 100)
        # b9 fix6: lượt lẻ có đúng một khoảng bằng trần [snap.gap] (10 s, vẫn hợp lệ); không lấy thêm số ngẫu nhiên nào,
        # nên mọi log khác của bộ sinh giữ nguyên.
        gap = GAP_MAX if run_id % 2 == 1 and i == 0 else gap
        up += gap
        # b9 fix7 [snap.span]: qua khoảng, Σ tick tám cột tăng đúng CPU · khoảng · CLK như máy thật (vẫn đúng tám số ngẫu
        # nhiên như trước; idle bù phần còn lại), cây bench không đổi.
        incs = [rng.randrange(0, 50) for _ in cols]
        target = int(cpus * clk * gap)
        if sum(incs) > target:
            incs = [0] * len(cols)
        incs[3] += target - sum(incs)
        cols = [c + d for c, d in zip(cols, incs)]
    return clk, snaps


def pick_external(rng, clean_bias=0.85):
    if rng.random() < clean_bias:
        return rng.choice([Fr(3, 100), Fr(1, 10), Fr(1, 5), Fr(1, 2), Fr(9, 10), Fr(99, 100)])
    return rng.choice([Fr(1), Fr(1), Fr(101, 100), Fr(3, 2), Fr(3)])


def snap_text(r, kind, s):
    return (f"== round {r} {kind}, loadavg {s['load']} 0.10 0.10 2/900 99, uptime {s['up']} {s['up2']}, "
            f"cpu {' '.join(s['cpu'])}, tree {' '.join(s['tree'])}")


SNAP = re.compile(r"^== round ([0-9]+) (start|done), loadavg (\S+)[^,]*, uptime (\S+)[^,]*, cpu ((?:[0-9]+ ){7}[0-9]+), "
                  r"tree ([0-9]+) ([0-9]+) ([0-9]+) ([0-9]+)\s*$")


def model_snaps(run):
    """Mô hình đọc ảnh chụp (định dạng dòng của run.sh) và kiểm: dạng dòng, loadavg ≥ 0, uptime > 0, done sau start,
    uptime tăng, bộ đếm không giảm trong vòng; CLK_TCK = 100; giữa hai vòng không lùi và cách nhau ≤ 10 s; cây ≤ busy;
    số CPU suy ra gần cùng một số nguyên ≥ 1 ở mọi vòng; bộ đếm liền với uptime qua khoảng giữa hai vòng (b9 fix7). Trả
    [(Δt, Δbusy tick, Δtree tick, Σ tick)]."""
    clk = run["clk"]
    if not re.fullmatch(r"[0-9]+", clk) or int(clk) != 100:
        raise Reject("CLK_TCK")
    out, seen = [], []
    last = None
    ncpu = None
    for r, (start, done) in enumerate(run["snaps"]):
        vals = []
        for kind, s in (("start", start), ("done", done)):
            m = SNAP.match(snap_text(r, kind, s))
            if not m:
                raise Reject("snap form")
            load, up = dec(m.group(3)), dec(m.group(4))
            if load is None or up is None or up == 0:
                raise Reject("snap number")
            vals.append((up, [int(x) for x in m.group(5).split()], [int(m.group(k)) for k in range(6, 10)]))
        (u0, c0, t0), (u1, c1, t1) = vals
        if not u1 > u0:
            raise Reject("uptime")
        if any(b < a for a, b in zip(c0 + t0, c1 + t1)):
            raise Reject("counter")
        if last is not None and (u0 < last[0] or any(b < a for a, b in zip(last[1], c0 + t0))):
            raise Reject("snap.order")
        if last is not None and u0 - last[0] > GAP_MAX:
            raise Reject("snap.gap")
        last = (u1, c1 + t1)
        busy = lambda c: sum(c) - c[3] - c[4]  # noqa: E731
        if sum(t1) - sum(t0) > busy(c1) - busy(c0):
            raise Reject("snap.tree")
        n = Fr(sum(c1) - sum(c0), 100) / (u1 - u0)
        k = (n + Fr(1, 2)).numerator // (n + Fr(1, 2)).denominator
        if k < 1 or 50 * abs(n - k) > k or ncpu not in (None, k):
            raise Reject("snap.cpus")
        ncpu = k
        out.append((u1 - u0, busy(c1) - busy(c0), sum(t1) - sum(t0), sum(c1) - sum(c0)))
        seen.append(vals)
    # b9 fix7 [snap.span], sau khi số CPU đã như nhau ở mọi vòng: qua khoảng giữa hai vòng (done r − 1 → start r), Σ tick
    # tám cột lệch CPU · 100 · Δuptime không quá CPU · 100 · 0,1 s; cây tăng ≤ 10 tick, trừ khi vòng r − 1 có q tiến
    # trình bận (dòng spinners đọc được thành số): khi đó thêm q · 100 · (uptime start r − mốc sinh), mốc sinh = uptime
    # done vòng r − 2, hay start vòng 0 trừ 10 s khi r = 1.
    for r in range(1, len(seen)):
        (u_prev, c_prev, t_prev), (u0, c0, t0) = seen[r - 1][1], seen[r][0]
        if abs(sum(c0) - sum(c_prev) - ncpu * 100 * (u0 - u_prev)) > ncpu * 100 * SPAN_SLACK:
            raise Reject("snap.span cpu")
        tok = run["rounds"][r - 1].get("spin") if r - 1 < len(run["rounds"]) else None
        q = int(tok) if tok is not None and re.fullmatch(r"[0-9]+", tok) else 0
        cap = TREE_GAP
        if q:
            born = seen[r - 2][1][0] if r >= 2 else seen[0][0][0] - GAP_MAX
            cap += q * 100 * (u0 - born)
        if sum(t0) - sum(t_prev) > cap:
            raise Reject("snap.span tree")
    return int(clk), out


def model_loads(run):
    clk, snaps = model_snaps(run)
    return [Fr(db - dt_, clk) / dt for dt, db, dt_, _ in snaps]


def model_others(run):
    for tok in run["others"]:
        if not re.fullmatch(r"[0-9]+", tok) or int(tok) != 0:
            raise Reject("OTHERS")


def load_rows(loads):
    return [(r, show(x, 3), "có" if x >= LOAD else "không") for r, x in enumerate(loads)]


# --- Metadata của lượt đo (b9 fix5, mục chặn 2 của Codex; chung hai đường) ------------------------------------------
# Dòng `KIT_META` do run.sh ghi ở đầu log bench. Cấu trúc: `run["meta"]` = danh sách cặp [khoá, chữ] (giữ thứ tự, cho
# phép trùng, thiếu, thừa khi đột biến) hay None (log lịch sử). Luật của mô hình viết lại từ đăng ký fix5: đúng tám
# khoá, mỗi khoá một lần; meta = 1; mode và cấu hình theo kết luận (`--verdict` abba/Off, `--verdict-one` abba/Auto,
# `--gauge` gauge/Off, path path/path); a, tools 40 chữ số hex thường; b như vậy và khác a (abba, gauge) hay `-` (path);
# kit 64 chữ số hex thường; rounds viết chuẩn và bằng `--rounds`; hai lượt của một kết luận: cùng mọi khoá.
# b9 fix6 (mục 5 của QC pathb9-fix5): thêm khoá `fr` (SHA-256 của frame_report.rs, 64 chữ số hex thường), và `kit` phải
# bằng băm kit của chính parser được kiểm (`PARSER_KIT`, mô hình tự tính từ các tệp cạnh parser theo `KIT_FILES` của
# run.sh: SHA-256 của các dòng `<tên> <SHA-256 của tệp>`).
# b9 fix8: meta = 2, thêm khoá `inputs` (băm mọi đầu vào thật, 64 chữ số hex thường).

META_KEYS = ["meta", "mode", "config", "a", "b", "tools", "kit", "fr", "inputs", "rounds"]
META_OF_MODE = {"--verdict": ("abba", "Off"), "--verdict-one": ("abba", "Auto"), "--gauge": ("gauge", "Off"),
                "--path": ("path", "path"), "--path-verdict": ("path", "path")}
HEX = "0123456789abcdef"


def parser_kit():
    """Băm kit của thư mục chứa parser được kiểm; None khi thiếu tệp."""
    import hashlib
    folder = os.path.dirname(os.path.abspath(P.__file__))
    try:
        with open(os.path.join(folder, "run.sh"), encoding="utf-8") as f:
            names = re.search(r'(?m)^KIT_FILES="([^"]*)"$', f.read()).group(1).split()
        h = hashlib.sha256()
        for name in names:
            with open(os.path.join(folder, name), "rb") as f:
                h.update(f"{name} {hashlib.sha256(f.read()).hexdigest()}\n".encode())
        return h.hexdigest()
    except (OSError, AttributeError):
        return None


PARSER_KIT = parser_kit()


def hexs(rng, n):
    return "".join(rng.choice(HEX) for _ in range(n))


def gen_meta(rng, mode, rounds):
    kind, config = META_OF_MODE[mode]
    return [["meta", "2"], ["mode", kind], ["config", config], ["a", hexs(rng, 40)],
            ["b", "-" if kind == "path" else hexs(rng, 40)], ["tools", hexs(rng, 40)], ["kit", PARSER_KIT or "0" * 64],
            ["fr", hexs(rng, 64)], ["inputs", hexs(rng, 64)], ["rounds", str(rounds)]]


def with_meta(mode, runs, rounds, rng):
    """Bản chép của các lượt với cùng MỘT metadata hợp lệ cho `mode` (lượt thật của một kết luận dùng cùng kit, cấu hình,
    cặp SHA)."""
    import copy
    meta = gen_meta(rng, mode, rounds)
    out = copy.deepcopy(runs)
    for run in out:
        run["meta"] = copy.deepcopy(meta)
    return out


def add_meta(run, add):
    if run.get("meta") is not None:
        add("KIT_META " + " ".join(f"{k}={v}" for k, v in run["meta"]), "marker")


def model_meta(run, mode, rounds):
    pairs = run.get("meta")
    if pairs is None:
        raise Reject("meta.missing")
    if sorted(k for k, _ in pairs) != sorted(META_KEYS):
        raise Reject("meta.fields")
    m = dict(pairs)
    kind, config = META_OF_MODE[mode]
    hex_ok = lambda t, n: len(t) == n and all(c in HEX for c in t)  # noqa: E731
    ok = (m["meta"] == "2" and m["mode"] == kind and m["config"] == config and hex_ok(m["a"], 40)
          and hex_ok(m["tools"], 40) and m["kit"] == PARSER_KIT and hex_ok(m["fr"], 64) and hex_ok(m["inputs"], 64)
          and m["rounds"] == str(rounds))
    ok = ok and (m["b"] == "-" if kind == "path" else hex_ok(m["b"], 40) and m["b"] != m["a"])
    if not ok:
        raise Reject("meta")
    return m


def model_metas(mode, runs, rounds):
    ms = [model_meta(run, mode, rounds) for run in runs]
    if any(m != ms[0] for m in ms):
        raise Reject("meta.same")


# --- ABBA: bộ sinh ---------------------------------------------------------------------------------------------------

def gen_abba(rng, rounds, run_id, gauge=False, knobs=None, cpus=None):
    """Một lượt ABBA (hay kiểm thước đo) dưới dạng cấu trúc."""
    kn = random.Random(knobs) if knobs is not None else rng
    good = kn.random() < 0.3
    if gauge:
        ks = [rng.choice([0, 1, 2]) for _ in range(rounds)]
        if rng.random() < 0.85:
            for k, pos in zip((0, 1, 2), rng.sample(range(rounds), 3)):
                ks[pos] = k
        band = {0: [Fr(0), Fr(1, 10), Fr(249, 1000), Fr(1, 4), Fr(3, 10)],
                1: [Fr(74, 100), Fr(3, 4), Fr(1), Fr(5, 4), Fr(126, 100)],
                2: [Fr(174, 100), Fr(7, 4), Fr(2), Fr(9, 4), Fr(226, 100)]}
        externals = [rng.choice(band[k][1:4]) if rng.random() < 0.7 else rng.choice(band[k]) for k in ks]
    else:
        ks = None
        externals = [pick_external(rng, 0.97 if good else 0.5 if kn.random() < 0.15 else 0.85) for _ in range(rounds)]
    clk, snaps = gen_snaps(rng, rounds, run_id, externals, cpus)
    digits = kn.choice([3, 3, 3, 6, 9])
    exact = kn.random() < 0.5
    effect, spread = {}, {}
    for k in A_KEYS:
        regime = "good" if good else kn.choice(["good", "good", "edge", "bad"])
        effect[k] = kn.choice({"good": [Fr(-1, 100), Fr(0), Fr(1, 100), Fr(19, 1000)],
                               "edge": [Fr(19, 1000), Fr(2, 100), Fr(2, 100), Fr(21, 1000)],
                               "bad": [Fr(3, 100), Fr(5, 100)]}[regime])
        spread[k] = kn.choice({"good": [Fr(1, 1000), Fr(1, 100)], "edge": [Fr(2, 100), Fr(1, 100)],
                               "bad": [Fr(25, 1000), Fr(4, 100)]}[regime])
    p_noise = kn.choice([0.0, 0.0, 0.03] if good else [0.0, 0.03, 0.1, 0.25])
    rounds_out = []
    for i in range(rounds):
        order = abba_order(i)
        values = {}
        for key in A_KEYS:
            b = Fr(A_BASE[key]) * (Fr(5, 3) if exact else 1)
            d = effect[key] if rng.random() < 0.7 else effect[key] + rng.choice([Fr(-1, 100), Fr(1, 100)])
            g = rng.choice([spread[key], -spread[key], Fr(0)]) if exact else Fr(rng.randint(-1000, 1000), 1000) * spread[key]
            a = b * (1 + d)
            a2 = a / (1 + g)
            vals = {}
            for label, v in (("A", a), ("B", b), ("A2", a2)):
                pair = [v, v]
                if not exact:
                    pair = [v * (1 + Fr(rng.randint(-40, 40), 10000)) for _ in range(2)]
                if rng.random() < p_noise:
                    pair[1] = pair[0] * (1 + rng.choice([Fr(3, 100), Fr(31, 1000), Fr(2, 100), Fr(5, 100)]))
                vals[label] = [show(x, digits) for x in pair]
            values[key] = vals
        runs = []
        count = {"A": 0, "B": 0, "A2": 0}
        for w in order:
            count[w] += 1
            runs.append({"label": w, "n": str(count[w]),
                         "vals": {key: values[key][w][count[w] - 1] for key in A_KEYS},
                         "frames": dict(A_FRAME)})
        rounds_out.append({"spin": None if ks is None else str(ks[i]), "order": ",".join(order), "runs": runs})
    run = {"mode": "== MODE giả", "others": ["0", "0"], "clk": str(clk), "snaps": snaps, "rounds": rounds_out}
    if rng.random() < 0.04:
        rd = rng.choice(rounds_out)
        rd["runs"][rng.randrange(6)]["frames"][rng.choice(A_ITEMS)] = "61 primitive, 1 lượt vẽ, 1 pass"
    if rng.random() < 0.1:
        item = rng.choice(A_ITEMS)
        for rd in rounds_out:
            for rn in rd["runs"]:
                if rn["label"] == "B":
                    rn["frames"][item] = "59 primitive, 1 lượt vẽ, 1 pass"
    return run


def render_abba(run):
    """Văn bản và vai trò từng dòng: [(dòng, vai trò, chỗ)] với chỗ = (vòng, lần chạy) hay None."""
    out = []

    def add(line, role, where=None):
        out.append((line, role, where))
    add(run["mode"], "ignore")
    add_meta(run, add)
    add(f"OTHERS_START={run['others'][0]}", "marker")
    add(f"CLK_TCK {run['clk']}", "marker")
    for i, rd in enumerate(run["rounds"]):
        start, done = run["snaps"][i]
        if rd["spin"] is not None:
            add(f"== round {i} spinners {rd['spin']}", "marker", (i, None))
        add(snap_text(i, "start", start), "marker", (i, None))
        for k, rn in enumerate(rd["runs"]):
            w = (i, k)
            v = rn["vals"]
            add(f"=== round {i} run {rn['label']} {rn['n']} order {rd['order']}", "marker", w)
            add("## overhead: lưới 60x200 (12000 ô), 60 khung x 2 vòng mỗi mức, adapter giả", "marker", w)
            for line in ["",
                         "| mức | render p50 ms | p95 ms | p99 ms | n | p50 so với Off | trung bình ms | trung bình so với Off |",
                         "|---|---:|---:|---:|---:|---:|---:|---:|"]:
                add(line, "ignore", w)
            for lv in A_LEVELS:
                add(f"| {lv} | {v['render:' + lv]} | 41.0 | 45.0 | 120 | +0.00 % | 35.0 | +0.00 % |", "data", w)
            add("", "ignore", w)
            for lv in A_LEVELS:
                add(f"### FrameReport mức {lv} (khung cuối: {rn['frames'][lv]})", "marker", w)
                for line in ["", "| pha | n | p50 ms | p95 ms | p99 ms | max ms |", "|---|---:|---:|---:|---:|---:|"]:
                    add(line, "ignore", w)
                if lv in ("Timings", "GpuTimings"):
                    add(f"| encode | 120 | {v['encode:' + lv]} | 3.6 | 3.7 | 3.8 |", "data", w)
                else:
                    add("| encode | 0 | — | — | — | — |", "ignore", w)
                add("", "ignore", w)
            add("## viewports: cảnh UI 1280x720 (400 hình) cộng M viewport, mức Timings, adapter giả", "marker", w)
            for line in ["", "| viewports | render p50 ms | p95 ms | p99 ms | n | encode p50 ms | encode p95 ms | "
                             "encode p99 ms | n |", "|---|---:|---:|---:|---:|---:|---:|---:|---:|"]:
                add(line, "ignore", w)
            for m in A_VPS:
                add(f"| M={m} | {v[f'vp:render:M{m}']} | {v[f'vp:render95:M{m}']} | 20.0 | 120 | {v[f'vp:encode:M{m}']} | "
                    f"1.2 | 1.3 | 120 |", "data", w)
            add("", "ignore", w)
            for m in A_VPS:
                add(f"### viewports M={m} (khung cuối: {rn['frames'][f'M{m}']})", "data", w)
            add("", "ignore", w)
            add("## viewports, mức GpuTimings: 200 khung đo sau 5 khung khởi động mỗi cảnh", "marker", w)
            for line in ["", "| viewports | pass | GPU p50 ms | GPU p95 ms | GPU p99 ms | n | CPU p50 ms | CPU p95 ms | "
                             "CPU p99 ms | n |", "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]:
                add(line, "ignore", w)
            for m in A_VPS:
                add(f"| M={m} | {1 + m} | 9.0 | 9.5 | 9.9 | 200 | 1.0 | 1.1 | 1.2 | 200 |", "data", w)
        add(snap_text(i, "done", done), "marker", (i, None))
    add(f"OTHERS_END={run['others'][1]}", "marker")
    return out


# --- ABBA: mô hình tham chiếu (7.3) -----------------------------------------------------------------------------------

def model_abba_read(run, rounds, gauge):
    """Kiểm của mô hình (ô E): OTHERS = 0, CLK_TCK > 0, ảnh chụp, số vòng, lịch ABBA, số đo là số thập phân dương.
    Trả `(tải từng vòng, giá trị {(vòng, nhãn, lần): {khoá: Fraction}}, khung {…: {mục: chữ}})`."""
    model_others(run)
    if len(run["rounds"]) != rounds:
        raise Reject("rounds")
    loads = model_loads(run)
    values, frames = {}, {}
    for i, rd in enumerate(run["rounds"]):
        if gauge:
            if rd["spin"] is None or not re.fullmatch(r"[0-9]+", rd["spin"]) or int(rd["spin"]) not in GAUGE:
                raise Reject("spinners")
        elif rd["spin"] is not None:
            raise Reject("spinners in ABBA")
        if rd["order"] != ",".join(abba_order(i)):
            raise Reject("order")
        for rn in rd["runs"]:
            key = (i, rn["label"], int(rn["n"]))
            vals = {}
            for k, tok in rn["vals"].items():
                x = dec(tok)
                if x is None or x == 0:
                    raise Reject(f"value {k}")
                vals[k] = x
            values[key] = vals
            frames[key] = rn["frames"]
    return loads, values, frames


def model_abba(run, rounds, gauge=False):
    """Đáp án của mô hình cho một lượt: tải, tóm tắt 7.3 mỗi số đo, bộ đếm khung, kiểm thước đo."""
    loads, values, frames = model_abba_read(run, rounds, gauge)
    noisy = lambda xs: abs(xs[0] - xs[1]) / min(xs) > NOISE  # noqa: E731
    summ = {}
    for key in A_BOUND:
        diffs = {"B": [], "A2": []}
        for i in range(rounds):
            xa = [values[(i, "A", n)][key] for n in (1, 2)]
            for other in ("B", "A2"):
                xo = [values[(i, other, n)][key] for n in (1, 2)]
                if noisy(xa) or noisy(xo) or loads[i] >= LOAD:
                    continue
                diffs[other].append(((xa[0] + xa[1]) / (xo[0] + xo[1]) - 1) * 100)
        ab, aa = diffs["B"], diffs["A2"]
        summ[key] = {"n_ab": len(ab), "n_aa": len(aa), "med": median(ab) if ab else None,
                     "q25": quantile7(aa, Fr(1, 4)) if aa else None, "q75": quantile7(aa, Fr(3, 4)) if aa else None,
                     "max": max(abs(d) for d in aa) if aa else None}
    same = 1
    for group in (("A", "A2"), ("B",)):
        for item in A_ITEMS:
            if len({f[item] for k, f in frames.items() if k[1] in group}) > 1:
                same = 0
    return {"loads": loads, "summ": summ, "same": same}


def enough(s):
    return s["n_ab"] >= MIN_CLEAN and s["n_aa"] >= MIN_CLEAN


def resolved(s):
    return enough(s) and -BUDGET <= s["q25"] and s["q75"] <= BUDGET


def verdict_two(s1, s2):
    ss = (s1, s2)
    if all(resolved(s) and s["med"] > BUDGET for s in ss):
        return FAIL
    if all(enough(s) and s["med"] > BUDGET and s["med"] > s["max"] for s in ss):
        return FAIL
    if all(resolved(s) and s["med"] <= BUDGET for s in ss):
        return PASS
    return INSUF


def verdict_one(s):
    return verdict_two(s, s)


def worst(vs):
    return FAIL if FAIL in vs else INSUF if INSUF in vs else PASS


def rule_rows(m):
    rows = []
    for key in A_BOUND:
        s = m["summ"][key]
        med = "—" if s["med"] is None else show(s["med"], 2, plus=True)
        iqr = "—" if s["q25"] is None else f"{show(s['q25'], 2, plus=True)}..{show(s['q75'], 2, plus=True)}"
        mx = "—" if s["max"] is None else show(s["max"], 2)
        rows.append(f"| {key} | {s['n_ab']} | {med} | {s['n_aa']} | {iqr} | {mx} | {'có' if resolved(s) else 'không'} |")
    return rows


def expect_abba(mode, runs, rounds):
    """Chữ ký mong đợi (như `signature`) của `parse.py <mode>` trên các lượt `runs`; Reject nếu phải từ chối."""
    model_metas(mode, runs, rounds)
    if mode == "--gauge":
        return expect_gauge(runs[0], rounds)
    ms = [model_abba(run, rounds) for run in runs]
    loads, rules, machine = [], [], []
    for m in ms:
        loads += load_rows(m["loads"])
        rules += rule_rows(m)
        machine.append(("FRAME_COUNTERS_SAME", str(m["same"])))
    if mode == "--verdict":
        if shares_snapshot(runs[0], runs[1]):
            raise Reject("run.distinct")
        vs = [verdict_two(ms[0]["summ"][k], ms[1]["summ"][k]) for k in A_BOUND]
        machine += [("VERDICT_KEY", f"{k}={v}") for k, v in zip(A_BOUND, vs)] + [("VERDICT", worst(vs))]
    else:
        vs = [verdict_one(ms[0]["summ"][k]) for k in A_BOUND]
        machine += [("VERDICT_ONE_KEY", f"{k}={v}") for k, v in zip(A_BOUND, vs)] + [("VERDICT_ONE", worst(vs))]
    code = max(0 if m["same"] else 1 for m in ms)
    return {"code": code, "loads": loads, "rules": rules, "machine": sorted(machine), "gauge_bad": 0}


def snapshot_values(run):
    """Định danh lượt của mô hình (đăng ký b9 fix6): GIÁ TRỊ đã đọc của MỌI ảnh chụp, mỗi ảnh chụp hai khoá: uptime
    (số thập phân) và 8 bộ đếm `cpu` (số nguyên). Chữ không đọc được không thành khoá (log đó bị từ chối vì lý do khác)."""
    out = set()
    for pair in run["snaps"]:
        for s in pair:
            up = dec(s["up"])
            if up is not None:
                out.add(("up", up))
            if all(re.fullmatch(r"[0-9]+", t) for t in s["cpu"]):
                out.add(("cpu", tuple(int(t) for t in s["cpu"])))
    return out


def shares_snapshot(a, b):
    """Hai lượt dùng chung một ảnh chụp (cùng uptime hay cùng 8 bộ đếm cpu) ⇒ là một lượt [run.distinct]."""
    return bool(snapshot_values(a) & snapshot_values(b))


def expect_gauge(run, rounds):
    m = model_abba(run, rounds, gauge=True)
    ks = [int(rd["spin"]) for rd in run["rounds"]]
    bad = 0
    machine = []
    for x, k in zip(m["loads"], ks):
        lo, hi, open_hi = GAUGE[k]
        if (lo is not None and x < lo) or (x >= hi if open_hi else x > hi):
            bad += 1
        if k == 2 and not x >= LOAD:
            bad += 1
    for k in sorted(GAUGE):
        xs = [x for x, kk in zip(m["loads"], ks) if kk == k]
        if not xs:
            bad += 1
        else:
            machine.append((f"GAUGE_K{k}", f"vòng={len(xs)} tải_ngoài={', '.join(show(x, 3) for x in xs)}"))
    machine.append(("GAUGE", "PASS" if not bad else "FAIL"))
    loads = [(r, show(x, 3), "có" if x >= LOAD else "không") for r, x in enumerate(m["loads"])]
    return {"code": 0 if not bad else 1, "loads": loads, "rules": [], "machine": sorted(machine), "gauge_bad": bad}


# --- path: hằng đăng ký (7.1) và định dạng log ----------------------------------------------------------------------

HIT_SCENES = ["H1", "H2", "H3"]
HIT_ALL = ["base"] + HIT_SCENES
HIT_P = {"base": 0, "H1": 100, "H2": 1, "H3": 1}
HIT_CLOSED = {"base": 0, "H1": 6400, "H2": 10000, "H3": None}
MISS = {"stroke1k": 1000, "stroke10k": 10000, "stroke100k": 99999}
MISS_PROBE = {"stroke1k": "poly-miter-1k-s1", "stroke10k": "poly-miter-10k-s1", "stroke100k": "poly-miter-100k-s1"}
EXPECT_REJECT = {"stroke100k"}
BURSTS = {"B1": 100, "B2": 100, "B3": 100, "B4": 10}
HEADLESS = ["B1", "B2", "B3"]
SCALES = {"B1": 1, "B2": 1, "B3": 2}
STYLES = ["fill", "miter", "round"]
TESS = ([f"poly-{k}-{n}-s{s}" for s in (1, 2) for n in ("1k", "10k", "100k") for k in STYLES]
        + [f"bez-{k}-{n}-s{s}" for s in (1, 2) for n in ("1k", "10k") for k in STYLES])
ACOUNT = [c for c in TESS if "-fill-" in c] + [f"ring-{n}-s1" for n in (1000, 10000, 99999)]
FRAME_UNITS, U_PATH, FRAMES, IP9_MAX = 4_000_000, 16_000_000, 60, 1000
PROBE_TARGET = 200_000_000  # ns: probe lặp tới khi tổng đạt mức này (3..30 lần)
LIM_HIT, LIM_MISS, LIM_RATIO, LIM_ACOUNT, MIN_PATH = 100, 2000, 1, 170, 3
PATH_ROWS = ["hit_cpu_per_vertex", "miss_stroke_per_segment", "ns_le_u", "acount", "ip9", "ip11_frames",
             "create_buffer_init"]


def segments(case):
    _, kind, size, _ = case.split("-")
    n = {"1k": 1000, "10k": 10000, "100k": 100000}[size]
    return min(n, 99996) + 4 if kind == "fill" else min(n, 99999) + 1


def t_uint(t):
    if not re.fullmatch(r"[0-9]+", t):
        raise Reject("uint")
    return int(t)


def t_pint(t):
    v = t_uint(t)
    if v == 0:
        raise Reject("pint")
    return v


def t_udash(t):
    return None if t == "-" else t_uint(t)


def t_real(t):
    v = dec(t)
    if v is None:
        raise Reject("real")
    return v


def t_preal(t):
    v = t_real(t)
    if v == 0:
        raise Reject("preal")
    return v


def t_text(t):
    if not t:
        raise Reject("text")
    return t


def t_enum(*vals):
    def f(t):
        if t not in vals:
            raise Reject("enum")
        return t
    return f


M_SCHEMA = {
    "hit": dict(scene=t_enum(*HIT_ALL), round=t_uint, paths=t_uint, verts=t_udash, frames=t_pint, encode_p50_ns=t_udash,
                upload_p50_ns=t_udash, render_p50_ns=t_udash, instance_bytes=t_uint, bytes_uploaded=t_uint,
                buffers=t_uint, batches=t_uint, passes=t_uint, dropped=t_uint),
    "miss": dict(case=t_enum(*MISS), kind=t_enum("miss", "hit"), round=t_uint, lines=t_pint, segments=t_pint,
                 frames=t_pint, encode_p50_ns=t_udash, render_p50_ns=t_udash, errors=t_uint, budget_errors=t_uint,
                 dropped=t_uint, instance_bytes=t_uint),
    "reject": dict(scenario=t_enum("B4"), round=t_uint, paths=t_pint, frames=t_pint, encode_p50_ns=t_udash,
                   render_p50_ns=t_udash, errors=t_uint, budget_errors=t_uint, dropped=t_uint),
    "bframe": dict(scenario=t_enum(*HEADLESS), scale=t_preal, burst=t_uint, frame=t_pint, frame_ns=t_udash,
                   encode_ns=t_udash, upload_ns=t_udash, deferred=t_uint, dropped=t_uint, instance_bytes=t_uint,
                   outcome=t_text),
    "bsum": dict(scenario=t_enum(*HEADLESS), burst=t_uint, paths=t_pint, frames=t_pint, app_requested=t_uint),
    "tess": dict(case=t_enum(*TESS), segments=t_pint, scale=t_preal, tol=t_preal, result=t_enum("ok", "err"),
                 verts=t_udash, indices=t_udash, reps=t_pint, ns_median=t_preal, ns_max=t_pint, units=t_uint,
                 u_full=t_udash),
    "acount:ok": dict(case=t_enum(*ACOUNT), result=t_enum("ok"), steps=t_pint, activity=t_uint, reps=t_pint,
                      ns_median=t_preal, ns_per_step=t_real, weight=t_uint),
    "acount:err": dict(case=t_enum(*ACOUNT), result=t_enum("err"), reason=t_text),
    "hitv": dict(scene=t_enum(*HIT_SCENES), paths=t_pint, verts=t_uint, indices=t_uint, hits=t_uint, misses=t_uint,
                 culled=t_uint, dropped=t_uint, bytes=t_uint, instance_bytes=t_uint, closed_verts=t_udash),
    "ip9": dict(scenario=t_enum(*BURSTS), frame=t_pint, units=t_uint, bound=t_uint, deferred=t_uint, misses=t_uint,
                hits=t_uint, result=t_enum("ok", "budget")),
    "ip9sum": dict(scenario=t_enum(*BURSTS), paths=t_pint, frames=t_pint, max_units=t_uint, bound=t_uint, over=t_uint,
                   sum_caps=t_uint, cap1=t_uint, cap2=t_uint),
}


# --- path: bộ sinh ----------------------------------------------------------------------------------------------------

def slowest(reps, med):
    """Lần chậm nhất nhỏ nhất (> trung vị) để probe dừng được ở `reps` lần."""
    half = (reps - 1) // 2
    need = 0 if reps == 30 else -((med * (reps - half) - PROBE_TARGET) // half)
    return max(med.numerator // med.denominator + 1, int(need))


def gen_path(rng, rounds, run_id, knobs=None, cpus=None):
    """Một lượt `path` dưới dạng cấu trúc: `rounds[r]` = {"fr": [(phần, {trường: chữ})], "pt": [...], "pf": [...]},
    với biến thể I (lệch ở mọi vòng), D (lệch ở một vòng), vòng bẩn, `-`, lỗi một phần, từ chối, biên ngưỡng đúng."""
    kn = random.Random(knobs) if knobs is not None else rng

    def kc(p):
        return kn.random() < p

    def ch(p):
        return rng.random() < p
    # Lượt "nặng": nhiều vòng bị loại vì tải (đột biến ảnh chụp làm vòng bẩn thành sạch phải bị bắt).
    externals = [pick_external(rng, 0.4 if kc(0.15) else 0.9) for _ in range(rounds)]
    clk, snaps = gen_snaps(rng, rounds, run_id, externals, cpus)
    jitter = kn.choice([0, 0, 1, 2, 5])
    messy = kc(0.35)
    good = kc(0.35)

    def regime(table, name=None):
        """Một chế độ cho cả hàng (tốt, sát ngưỡng, xấu), rồi mỗi phần tử chọn trong bảng của chế độ đó."""
        name = name or ("good" if good else kn.choice(["good", "good", "edge", "bad"]))
        return (lambda: kn.choice(table[name])), name

    def one():
        return kn.randrange(rounds)
    # hit
    V = {"H1": 6400, "H2": 10000, "H3": kn.choice([40000, 39999, 40002])}
    I3 = {"H1": 18600, "H2": 29994, "H3": kn.choice([120000, 119994])}
    if messy and kc(0.15):
        V[kn.choice(["H1", "H2"])] += 1
    cache_bad = {s: messy and kc(0.1) for s in HIT_SCENES}
    pbytes_bad = {s: messy and kc(0.1) for s in HIT_SCENES}
    dbytes_bad = {s: messy and kc(0.1) for s in HIT_SCENES}
    table = {"good": [20, 50, 99], "edge": [99, 100, 100, 101], "bad": [101, 150, 300]}
    pick, _ = regime(table)
    center = {s: pick() for s in HIT_SCENES}
    d_hitv = (one(), kn.choice(HIT_SCENES), kn.choice(["hits", "misses", "culled", "dropped", "instance_bytes"])) \
        if messy and kc(0.15) else None
    d_buf = (one(), kn.choice(HIT_SCENES)) if messy and kc(0.12) else None
    d_ib = (one(), kn.choice(HIT_SCENES)) if messy and kc(0.12) else None
    p_dash, p_drop, p_updash = ((kn.choice([0, 0, 0.05, 0.15]) if messy else 0) for _ in range(3))
    # miss
    mode = {}
    for c in MISS:
        if not messy:
            mode[c] = "rejected" if c in EXPECT_REJECT else "clean"
        elif c in EXPECT_REJECT:
            mode[c] = kn.choices(["rejected", "clean", "rejected_some"], [70, 20, 10])[0]
        else:
            mode[c] = kn.choices(["clean", "dash", "partial", "rejected_some", "rejected", "other"],
                                 [60, 8, 8, 8, 8, 8])[0]
    if rounds == 1:
        mode = {c: ("rejected" if m == "rejected_some" else m) for c, m in mode.items()}
    rej_some = set(kn.sample(range(rounds), kn.randrange(1, rounds))) if rounds > 1 else set()
    special = {c: one() for c in MISS}
    table = {"good": [150, 1999], "edge": [1999, 2000, 2000, 2001], "bad": [2001, 2500]}
    pick, miss_regime = regime(table)
    mcenter = {c: pick() for c in MISS}
    # tess
    result = {c: "err" if c.startswith(("poly-miter-100k", "poly-round-100k")) else "ok" for c in TESS}
    for c in TESS:
        if messy and kc(0.05):
            result[c] = "ok" if result[c] == "err" else "err"
    units, ufull = {}, {}
    for c in TESS:
        segs = segments(c)
        if result[c] == "ok":
            units[c] = 0 if messy and kc(0.03) else (150 if segs >= 100_000 else 1000) * segs
            ufull[c] = str(units[c])
        else:
            units[c] = kn.choice([16_000_000, 15_000_000] + ([0] if messy else []))
            ufull[c] = kn.choice(["-", "20000000"])
    table = {"good": [Fr(3, 10), Fr(1, 2), Fr(99, 100)], "edge": [Fr(1, 2), Fr(1, 2), Fr(1), Fr(101, 100)],
             "bad": [Fr(1, 2), Fr(1, 2), Fr(3, 2)]}
    pick, _ = regime(table)
    ratio = {c: pick() for c in TESS}
    # ns/đoạn của probe đo thẳng: tốt ⇒ cũng thoả ns ≤ u (u ≈ 1.000/đoạn); ca 100k chỉ khi stroke100k không bị từ chối.
    table = {"good": [150, 400, 900], "edge": [1999, 2000, 2001], "bad": [2500, 3000]}
    pick, _ = regime(table, miss_regime)
    probe_c = {MISS_PROBE[c]: (pick() if kc(0.6) and (c not in EXPECT_REJECT or mode[c] == "clean") else None)
               for c in MISS}
    probe_lines = {MISS_PROBE[c]: n for c, n in MISS.items()}
    d_tess = (one(), kn.choice(TESS), kn.choice(["tol", "verts", "units"])) if messy and kc(0.2) else None
    # acount
    a_err = {c: messy and kc(0.05) for c in ACOUNT}
    d_acount = (one(), kn.choice(ACOUNT), kn.choice(["err", "activity"])) if messy and kc(0.15) else None
    table = {"good": [60, 120, 169], "edge": [60, 169, 170, 171], "bad": [60, 171, 250]}
    pick, _ = regime(table)
    a_center = {c: pick() for c in ACOUNT}
    a_steps = {c: kn.choice([10_000, 1_004, 99_999, 7]) for c in ACOUNT}
    # ip9
    caps = {s: (kn.choice([(500_000, 500_000), (600_000, 400_000)]) if s != "B4" else (U_PATH, U_PATH)) for s in BURSTS}
    over_p = regime({"good": [0], "edge": [0, 0.05], "bad": [0.2]})[0]()
    seqs = {}
    for s in BURSTS:
        bound = FRAME_UNITS + sum(caps[s])
        if s == "B4":
            seqs[s] = [kn.choice([749_300, 12_000_000])]
        else:
            n = kn.choice([1, 2, 3, 3, 5])
            seqs[s] = [kn.choice([4_100_000, 4_900_000, bound]) if not kc(over_p) else bound + 1 for _ in range(n)]
    b4_result = kn.choice(["budget", "budget", "ok"])
    d_ip9 = (one(), kn.choice(list(BURSTS))) if messy and kc(0.15) else None
    # đợt
    bad11 = regime({"good": [0], "edge": [0, 0.1], "bad": [0.3]})[0]()
    n1 = {s: (101 if kc(bad11 / 2) else kn.choice([1, 2, 3, 3, 5])) for s in HEADLESS}
    app = {s: (1 if kc(bad11 / 2) else 0) for s in HEADLESS}
    d_burst = (one(), kn.choice(HEADLESS), kn.choice(["frames", "deferred", "app"])) if messy and kc(0.15) else None
    p_bup = kn.choice([0, 0, 0.1]) if messy else 0
    d_reject = one() if messy and kc(0.1) else None

    out = []
    for r in range(rounds):
        fr = []
        base_enc = 1_000_000 + rng.randrange(0, 3000)
        base_up = 200_000 + rng.randrange(0, 3000)
        rows = {"base": dict(scene="base", round=r, paths=0, verts=0, frames=60, encode_p50_ns=base_enc,
                             upload_p50_ns=base_up, render_p50_ns=5_000_000, instance_bytes=25_600,
                             bytes_uploaded=25_600, buffers=2, batches=1, passes=1, dropped=0)}
        for s in HIT_SCENES:
            p = HIT_P[s]
            bts = 12 * V[s] + 4 * I3[s] + 32 * p
            d = center[s] + (rng.randint(-jitter, jitter) if jitter else 0)
            row = dict(scene=s, round=r, paths=p, verts="-" if HIT_CLOSED[s] is None else HIT_CLOSED[s], frames=60,
                       encode_p50_ns=base_enc + d * V[s], upload_p50_ns=base_up + rng.randrange(500_000, 2_000_000),
                       render_p50_ns=5_000_000 + 2 * V[s], instance_bytes=25_600 + bts + (4 if dbytes_bad[s] else 0),
                       bytes_uploaded=25_600 + bts, buffers=5, batches=2, passes=1, dropped=0)
            if ch(p_dash):
                row["encode_p50_ns"] = "-"
            if ch(p_drop):
                row["dropped"] = rng.randrange(1, 60 * p + 1)
            if ch(p_updash):
                row["upload_p50_ns"] = "-"
            if d_buf == (r, s):
                row["buffers"] = 6
            if d_ib == (r, s):
                row["instance_bytes"] += 4
            rows[s] = row
        if ch(p_dash / 2):
            rows["base"]["encode_p50_ns"] = "-"
        for k in range(4):
            fr.append(("hit", rows[HIT_ALL[(k + r) % 4]]))
        hb = 100_000 + rng.randrange(0, 1000)
        kinds = ("miss", "hit") if r % 2 == 0 else ("hit", "miss")
        for c, lines in MISS.items():
            m = mode[c]
            rejected = m == "rejected" or (m == "rejected_some" and r in rej_some)
            d = mcenter[c] + (rng.randint(-1, 1) if jitter else 0)
            for kind in kinds:
                f = dict(case=c, kind=kind, round=r, lines=lines, segments=lines + 1, frames=60)
                if rejected:
                    f.update(encode_p50_ns="-", render_p50_ns="-", errors=60, budget_errors=60, dropped=60,
                             instance_bytes=0)
                else:
                    f.update(encode_p50_ns=hb + (d * lines if kind == "miss" else 0),
                             render_p50_ns=300_000 + (200 * lines if kind == "miss" else 0), errors=0, budget_errors=0,
                             dropped=0, instance_bytes=32)
                    if kind == "miss" and r == special[c]:
                        if m == "partial":
                            f.update(errors=5, budget_errors=5, dropped=5)
                        elif m == "other":
                            f.update(errors=60, budget_errors=0, dropped=60)
                        elif m == "dash":
                            f.update(encode_p50_ns="-")
                fr.append(("miss", f))
        rj = dict(scenario="B4", round=r, paths=10, frames=60, encode_p50_ns=2_000_000 + rng.randrange(0, 9999),
                  render_p50_ns=3_000_000, errors=60, budget_errors=60, dropped=600)
        if d_reject == r:
            rj.update(errors=59, budget_errors=59, dropped=590)
        fr.append(("reject", rj))
        for s in HEADLESS:
            sums = []
            up_dash = ch(p_bup)
            for burst in (0, 1):
                frames = 3 if burst == 0 else n1[s]
                asked = app[s] if burst == 1 else 0
                if burst == 1 and d_burst and d_burst[:2] == (r, s):
                    if d_burst[2] == "frames":
                        frames += 1
                    elif d_burst[2] == "app":
                        asked += 1
                for k in range(1, frames + 1):
                    deferred = 0 if k == frames else 40
                    if burst == 1 and d_burst == (r, s, "deferred") and k == 1 and frames > 1:
                        deferred = 41
                    fr.append(("bframe", dict(scenario=s, scale=SCALES[s], burst=burst, frame=k,
                                              frame_ns=9_000_000 + rng.randrange(0, 99_999), encode_ns=4_000_000,
                                              upload_ns="-" if (up_dash and burst == 1) else 1_000_000 + k,
                                              deferred=deferred, dropped=0, instance_bytes=1000, outcome="Presented")))
                sums.append(dict(scenario=s, burst=burst, paths=BURSTS[s], frames=frames, app_requested=asked))
            fr += [("bsum", x) for x in sums]
        pt = []
        for c in TESS:
            segs = segments(c)
            reps = rng.randint(3, 30)
            if probe_c.get(c) is not None:
                ns = Fr(probe_c[c] * probe_lines[c])
            elif units[c]:
                ns = ratio[c] * units[c]
            else:
                ns = Fr(rng.randrange(1000, 10 ** 6))
            if jitter:
                ns = ns * (1 + rng.choice([0, 0, Fr(1, 1000), Fr(-1, 1000)]))
            ns = max(Fr(1), Fr((ns + Fr(1, 2)).numerator // (ns + Fr(1, 2)).denominator))
            while not stops_there(reps, ns + 1):
                reps -= 1
            if reps % 2 == 0 and ch(0.5):
                ns += Fr(1, 2)
            f = dict(case=c, segments=segs, scale=c[-1], tol="0.05", result=result[c],
                     verts=3 * segs if result[c] == "ok" else "-", indices=6 * segs if result[c] == "ok" else "-",
                     reps=reps, ns_median=show(ns, 1) if ns.denominator == 2 else str(ns.numerator),
                     ns_max=slowest(reps, ns) + rng.randrange(0, 1000), units=units[c], u_full=ufull[c])
            if d_tess and d_tess[:2] == (r, c):
                if d_tess[2] == "tol":
                    f["tol"] = "0.06"
                elif d_tess[2] == "verts" and result[c] == "ok":
                    f["verts"] += 1
                elif d_tess[2] == "units" and result[c] == "ok" and units[c]:
                    f["units"] = f["u_full"] = units[c] - 1
            pt.append(("tess", f))
        for c in ACOUNT:
            if a_err[c] or d_acount == (r, c, "err"):
                pt.append(("acount", dict(case=c, result="err", reason="invalid_path:_quá_lớn")))
                continue
            reps = rng.randint(3, 30)
            per = a_center[c] + (rng.randint(-1, 1) if jitter else 0)
            ns = Fr(per * a_steps[c])
            while not stops_there(reps, ns + 1):
                reps -= 1
            if reps % 2 == 0 and ch(0.3):
                ns += Fr(1, 2)
            pt.append(("acount", dict(case=c, result="ok", steps=a_steps[c],
                                      activity=6 if d_acount == (r, c, "activity") else 5, reps=reps,
                                      ns_median=show(ns, 1) if ns.denominator == 2 else str(ns.numerator),
                                      ns_per_step=show(ns / a_steps[c], 2), weight=170)))
        pf = []
        for s in HIT_SCENES:
            p = HIT_P[s]
            bts = 12 * V[s] + 4 * I3[s] + 32 * p
            f = dict(scene=s, paths=p, verts=V[s], indices=I3[s], hits=p - 1 if cache_bad[s] else p,
                     misses=1 if cache_bad[s] else 0, culled=0, dropped=0, bytes=bts,
                     instance_bytes=bts + (4 if pbytes_bad[s] else 0),
                     closed_verts="-" if HIT_CLOSED[s] is None else HIT_CLOSED[s])
            if d_hitv and d_hitv[:2] == (r, s):
                f[d_hitv[2]] += 1
            pf.append(("hitv", f))
        for s, paths in BURSTS.items():
            seq = list(seqs[s])
            if d_ip9 == (r, s):
                seq[-1] += 1
            cap1, cap2 = caps[s]
            bound = FRAME_UNITS + cap1 + cap2
            for k, u in enumerate(seq, 1):
                pf.append(("ip9", dict(scenario=s, frame=k, units=u, bound=bound, deferred=0 if k == len(seq) else 40,
                                       misses=paths, hits=0, result=b4_result if s == "B4" else "ok")))
            pf.append(("ip9sum", dict(scenario=s, paths=paths, frames=len(seq), max_units=max(seq), bound=bound,
                                      over=sum(u > bound for u in seq), sum_caps=40_000_000, cap1=cap1, cap2=cap2)))

        def tok(rows_):
            return [(sec, {k: str(v) for k, v in f.items()}) for sec, f in rows_]
        out.append({"fr": tok(fr), "pt": tok(pt), "pf": tok(pf)})
    return {"mode": "== MODE path, config path", "others": ["0", "0"], "clk": str(clk), "snaps": snaps, "rounds": out}


def kv(head, fields):
    return head + " " + " ".join(f"{k}={v}" for k, v in fields.items())


def render_path(run):
    out = []

    def add(line, role, where=None):
        out.append((line, role, where))
    add(run["mode"], "ignore")
    add_meta(run, add)
    add(f"OTHERS_START={run['others'][0]}", "marker")
    add(f"CLK_TCK {run['clk']}", "marker")
    for r, rd in enumerate(run["rounds"]):
        start, done = run["snaps"][r]
        add(snap_text(r, "start", start), "marker", (r, None))
        add(f"=== round {r} path frame_report", "marker", (r, "fr"))
        add("## path (WP-PATH b9): 60 khung x 1 vòng, mức Timings, đích 1280x720 dp, adapter giả", "ignore", (r, "fr"))
        add("", "ignore", (r, "fr"))
        for k, (sec, f) in enumerate(rd["fr"]):
            add(kv(f"PATHM {sec}", f), "data", (r, "fr", k))
        add("PATHM done", "marker", (r, "fr"))
        add(f"=== round {r} path probe", "marker", (r, "pt"))
        for line in ["", "running 2 tests", "test graphics::path::perf_probe::perf_probe_tess ... "]:
            add(line, "ignore", (r, "pt"))
        for k, (sec, f) in enumerate(rd["pt"]):
            add(kv(f"PROBE {sec}", f), "data", (r, "pt", k))
        add("PROBE end tess", "marker", (r, "pt"))
        for line in ["ok", "test offscreen::perf_probe::perf_probe_frame ... "]:
            add(line, "ignore", (r, "pf"))
        for k, (sec, f) in enumerate(rd["pf"]):
            add(kv(f"PROBE {sec}", f), "data", (r, "pf", k))
        add("PROBE end frame", "marker", (r, "pf"))
        add("ok", "ignore", (r, "pf"))
        add(snap_text(r, "done", done), "marker", (r, None))
    add(f"OTHERS_END={run['others'][1]}", "marker")
    return out


# --- path: mô hình tham chiếu (7.1 và bảng ràng buộc chéo) ----------------------------------------------------------

def typed(sec, f):
    """Kiểu và miền của từng trường (cột "trường: kiểu" của bảng ràng buộc chéo); đúng tập trường."""
    if sec == "acount":
        sec = "acount:" + f.get("result", "")
    schema = M_SCHEMA.get(sec)
    if schema is None or set(f) != set(schema):
        raise Reject(f"fields {sec}")
    return {k: fn(f[k]) for k, fn in schema.items()}


def fits_reps(f):
    m = f["ns_median"]
    return m.denominator == 1 if f["reps"] % 2 else (2 * m).denominator == 1


def stops_there(reps, med, top=None):
    """Có dãy thời gian nào với trung vị `med` (lớn nhất `top`) làm vòng lặp của probe dừng đúng ở `reps` lần không: dựng
    dãy dài nhất (phải đạt 0,2 s nếu reps < 30) và dãy ngắn nhất (bỏ lần dài nhất, phải chưa đạt nếu reps > 3)."""
    half = (reps - 1) // 2
    if top is not None and reps < 30 and sum([med] * (reps - half) + [top] * half) < PROBE_TARGET:
        return False
    return reps == 3 or sum([0] * (reps - 1 - half) + [med] * half) < PROBE_TARGET


def frames_ok(rows, n, max_frames=None):
    """Dãy khung 1..N liền theo thứ tự log, N = tóm tắt, khung N hết hoãn, các khung trước còn hoãn."""
    if not rows or [f["frame"] for f in rows] != list(range(1, len(rows) + 1)) or len(rows) != n:
        return False
    if max_frames is not None and n > max_frames:
        return False
    return rows[-1]["deferred"] == 0 and all(f["deferred"] > 0 for f in rows[:-1])


def model_path_read(run, rounds):
    """Mọi ô E của mô hình. Trả `(dữ liệu từng vòng, tải từng vòng)`."""
    model_others(run)
    if len(run["rounds"]) != rounds:
        raise Reject("rounds")
    loads = model_loads(run)
    data = []
    for r, rd in enumerate(run["rounds"]):
        fr = [(sec, typed(sec, f)) for sec, f in rd["fr"]]
        pt = [(sec, typed(sec, f)) for sec, f in rd["pt"]]
        pf = [(sec, typed(sec, f)) for sec, f in rd["pf"]]
        for rows, allowed in ((fr, ("hit", "miss", "reject", "bframe", "bsum")), (pt, ("tess", "acount")),
                              (pf, ("hitv", "ip9", "ip9sum"))):
            if any(sec not in allowed for sec, _ in rows):
                raise Reject("group")

        def keyed(rows, sec, keyf, want):
            got = [keyf(f) for s, f in rows if s == sec]
            if len(set(got)) != len(got) or set(got) != set(want):
                raise Reject(f"keys {sec}")
            return {keyf(f): f for s, f in rows if s == sec}
        hit = keyed(fr, "hit", lambda f: f["scene"], HIT_ALL)
        miss = keyed(fr, "miss", lambda f: (f["case"], f["kind"]), [(c, k) for c in MISS for k in ("miss", "hit")])
        rej = keyed(fr, "reject", lambda f: f["scenario"], ["B4"])["B4"]
        if [f["scene"] for s, f in fr if s == "hit"] != [HIT_ALL[(k + r) % 4] for k in range(4)]:
            raise Reject("fr.order")
        kinds = ["miss", "hit"] if r % 2 == 0 else ["hit", "miss"]
        if [(f["case"], f["kind"]) for s, f in fr if s == "miss"] != [(c, k) for c in MISS for k in kinds]:
            raise Reject("fr.order")
        if any(s in ("hit", "miss", "reject") and f["round"] != r for s, f in fr):
            raise Reject("fr.round")
        for s, f in hit.items():
            if f["frames"] != FRAMES or f["paths"] != HIT_P[s] or f["verts"] != HIT_CLOSED[s]:
                raise Reject("hit")
        for f in list(miss.values()) + [rej]:
            if f["frames"] != FRAMES or not f["budget_errors"] <= f["errors"] <= f["frames"]:
                raise Reject("errors")
        for (c, _), f in miss.items():
            if f["lines"] != MISS[c] or f["segments"] != f["lines"] + 1 or f["dropped"] > f["frames"]:
                raise Reject("miss")
        if rej["paths"] != BURSTS["B4"] or rej["dropped"] > rej["frames"] * rej["paths"]:
            raise Reject("reject")
        bsum_rows = [f for s, f in fr if s == "bsum"]
        keys = [(f["scenario"], f["burst"]) for f in bsum_rows]
        want = {(s, b) for s in HEADLESS for b in (0, 1)}
        if len(set(keys)) != len(keys) or not want <= set(keys) or any(f["burst"] not in (0, 1) for f in bsum_rows):
            raise Reject("bsum")
        bsum = {(f["scenario"], f["burst"]): f for f in bsum_rows}
        if any(f["paths"] != BURSTS[f["scenario"]] for f in bsum_rows):
            raise Reject("bsum.paths")
        bframes = {k: [] for k in bsum}
        for s, f in fr:
            if s != "bframe":
                continue
            k = (f["scenario"], f["burst"])
            if k not in bsum or f["scale"] != SCALES[k[0]] or f["deferred"] > BURSTS[k[0]] or f["dropped"] > BURSTS[k[0]]:
                raise Reject("bframe")
            bframes[k].append(f)
        if any(not frames_ok(bframes[k], f["frames"]) for k, f in bsum.items()):
            raise Reject("bframe.frames")
        tess = keyed(pt, "tess", lambda f: f["case"], TESS)
        for c, f in tess.items():
            if not 3 <= f["reps"] <= 30 or f["ns_max"] < f["ns_median"] or not fits_reps(f):
                raise Reject("tess")
            if not stops_there(f["reps"], f["ns_median"], f["ns_max"]):
                raise Reject("tess.target")
            if f["scale"] != int(c[-1]) or f["segments"] != segments(c):
                raise Reject("tess")
            v, i = f["verts"], f["indices"]
            if f["result"] == "ok":
                if not v or not i or i % 3 or f["u_full"] != f["units"] or f["units"] > U_PATH:
                    raise Reject("tess.ok")
            elif v is not None or i is not None or f["units"] > U_PATH or (f["u_full"] is not None
                                                                           and f["u_full"] <= U_PATH):
                raise Reject("tess.err")
        acount = keyed(pt, "acount", lambda f: f["case"], ACOUNT)
        for f in acount.values():
            if f["result"] == "ok":
                if f["weight"] != LIM_ACOUNT or not 3 <= f["reps"] <= 30 or not fits_reps(f):
                    raise Reject("acount")
                if not stops_there(f["reps"], f["ns_median"]):
                    raise Reject("acount.target")
                if abs(f["ns_per_step"] - f["ns_median"] / f["steps"]) > Fr(6, 1000):
                    raise Reject("acount.ns_per_step")
        hitv = keyed(pf, "hitv", lambda f: f["scene"], HIT_SCENES)
        for s, f in hitv.items():
            if f["paths"] != HIT_P[s] or f["closed_verts"] != HIT_CLOSED[s]:
                raise Reject("hitv")
            if f["bytes"] != 12 * f["verts"] + 4 * f["indices"] + 32 * f["paths"]:
                raise Reject("hitv.bytes")
            if f["indices"] % 3 or (f["verts"] == 0) != (f["indices"] == 0):
                raise Reject("hitv.mesh")
        ip9sum = keyed(pf, "ip9sum", lambda f: f["scenario"], list(BURSTS))
        ip9 = {}
        for s, summ in ip9sum.items():
            rows = [f for sec, f in pf if sec == "ip9" and f["scenario"] == s]
            if not frames_ok(rows, summ["frames"], IP9_MAX):
                raise Reject("ip9.frames")
            for f in rows:
                if f["bound"] != summ["bound"] or (f["result"] != "ok" and s != "B4"):
                    raise Reject("ip9")
                if f["hits"] + f["misses"] > BURSTS[s] or f["deferred"] > f["misses"]:
                    raise Reject("ip9.counts")
            if summ["paths"] != BURSTS[s] or summ["max_units"] != max(f["units"] for f in rows):
                raise Reject("ip9sum")
            if summ["over"] != sum(f["units"] > f["bound"] for f in rows):
                raise Reject("ip9sum.over")
            c1, c2, tot, paths = summ["cap1"], summ["cap2"], summ["sum_caps"], summ["paths"]
            if tot > paths * U_PATH or summ["bound"] != FRAME_UNITS + c1 + c2:
                raise Reject("ip9sum.bound")
            ok = (c2 == 0 and c1 == tot and c1 <= U_PATH) if paths == 1 else \
                (c2 <= c1 <= U_PATH and c1 + c2 <= tot <= c1 + (paths - 1) * c2)
            if not ok:
                raise Reject("ip9sum.caps")
            ip9[s] = rows
        data.append(dict(hit=hit, miss=miss, reject=rej, bsum=bsum, bframes=bframes, tess=tess, acount=acount,
                         hitv=hitv, ip9=ip9, ip9sum=ip9sum))
    return data, loads


DIFF = object()


def key_status(xs, limit):
    if len(xs) < MIN_PATH:
        return INSUF
    m = median(xs)
    if m > limit and min(xs) > limit:
        return FAIL
    return PASS if m <= limit else INSUF


def row_of(statuses, required):
    if FAIL in statuses.values():
        return FAIL
    return PASS if all(statuses.get(k) == PASS for k in required) else INSUF


def model_path(run, rounds):
    """Kết luận một lượt `path` của mô hình: `(dòng máy đọc, kết luận từng hàng, số lệch, tải)`."""
    data, loads = model_path_read(run, rounds)
    R = range(rounds)
    clean = [r for r in R if loads[r] < LOAD]
    diffs, keys, verdict = [], {}, {}

    def same(tag, fn):
        vals = [fn(r) for r in R]
        if any(v != vals[0] for v in vals):
            diffs.append(tag)
            return DIFF
        return vals[0]

    def note(row, key, status, n):
        keys[(row, key)] = (status, n)
        return status
    det_keys = ("segments", "scale", "tol", "result", "verts", "indices", "units", "u_full")
    tdet = {c: same("tess.det", lambda r: tuple(data[r]["tess"][c][k] for k in det_keys)) for c in TESS}
    # hit_cpu_per_vertex, create_buffer_init (cảnh)
    hit_st, up_st = {}, {}
    for s in HIT_SCENES:
        probe = same("hitv.det", lambda r: tuple(sorted(data[r]["hitv"][s].items())))
        dbytes = same("hit.det", lambda r: data[r]["hit"][s]["instance_bytes"] - data[r]["hit"]["base"]["instance_bytes"])
        paths = same("hit.det", lambda r: data[r]["hit"][s]["paths"])
        exv = same("hit.det", lambda r: data[r]["hit"][s]["verts"])
        dbuf = same("hit.det", lambda r: data[r]["hit"][s]["buffers"] - data[r]["hit"]["base"]["buffers"])
        bad = probe is DIFF or any(x is DIFF for x in (dbytes, paths, exv, dbuf))
        p = dict(probe) if probe is not DIFF else None
        if p is not None:
            if not (p["hits"] == p["paths"] and p["misses"] == p["culled"] == p["dropped"] == 0) or p["verts"] == 0:
                bad = True
            if paths is not DIFF and paths != p["paths"]:
                bad = True
            if dbytes is not DIFF and not dbytes == p["bytes"] == p["instance_bytes"]:
                bad = True
            if p["closed_verts"] is not None and p["closed_verts"] != p["verts"]:
                bad = True
            if exv is not DIFF and exv is not None and exv != p["verts"]:
                bad = True
        verts = p["verts"] if p else None
        enc, up = [], []
        for r in clean:
            h, b = data[r]["hit"][s], data[r]["hit"]["base"]
            if h["dropped"] or b["dropped"]:
                continue
            if h["upload_p50_ns"] is not None and b["upload_p50_ns"] is not None:
                up.append(Fr(h["upload_p50_ns"] - b["upload_p50_ns"], 1000))
            if h["encode_p50_ns"] is not None and b["encode_p50_ns"] is not None and verts:
                enc.append(Fr(h["encode_p50_ns"] - b["encode_p50_ns"], verts))
        hit_st[s] = note("hit_cpu_per_vertex", s, INSUF if bad else key_status(enc, LIM_HIT), len(enc))
        up_st[s] = note("create_buffer_init", s, REPORT if len(up) >= MIN_PATH else INSUF, len(up))
    verdict["hit_cpu_per_vertex"] = row_of(hit_st, HIT_SCENES)
    # miss_stroke_per_segment
    miss_st, probe_st, required = {}, {}, []
    for c, lines in MISS.items():
        cls = {}
        for r in R:
            pair = (data[r]["miss"][(c, "miss")], data[r]["miss"][(c, "hit")])
            if all(x["errors"] == x["budget_errors"] == x["frames"] == x["dropped"] for x in pair):
                cls[r] = "rejected"
            elif all(x["errors"] == 0 == x["dropped"] for x in pair):
                cls[r] = "clean"
            else:
                cls[r] = "other"
        enc = []
        for r in clean:
            m, h = data[r]["miss"][(c, "miss")], data[r]["miss"][(c, "hit")]
            if cls[r] == "clean" and m["encode_p50_ns"] is not None and h["encode_p50_ns"] is not None:
                enc.append(Fr(m["encode_p50_ns"] - h["encode_p50_ns"], lines))
        fixed = tdet[MISS_PROBE[c]]
        probe = [] if fixed is DIFF or fixed[3] != "ok" else \
            [data[r]["tess"][MISS_PROBE[c]]["ns_median"] / lines for r in clean]
        rej = [r for r in R if cls[r] == "rejected"]
        if rej and len(rej) != rounds:
            diffs.append("miss.det")
            miss_st[c] = note("miss_stroke_per_segment", c, INSUF, len(enc))
            required.append(c)
        elif rej:
            if c in EXPECT_REJECT:
                miss_st[c] = note("miss_stroke_per_segment", c, NA, 0)
            else:
                miss_st[c] = note("miss_stroke_per_segment", c, INSUF, 0)
                required.append(c)
        else:
            required.append(c)
            miss_st[c] = note("miss_stroke_per_segment", c, key_status(enc, LIM_MISS), len(enc))
            if fixed is DIFF:
                probe_st[c] = note("miss_stroke_per_segment", f"{c}:probe", INSUF, 0)
            else:
                probe_st[c] = note("miss_stroke_per_segment", f"{c}:probe", key_status(probe, LIM_MISS), len(probe))
    if any(miss_st[c] == FAIL and probe_st.get(c) == FAIL for c in MISS):
        verdict["miss_stroke_per_segment"] = FAIL
    elif required and all(miss_st[c] == PASS for c in required):
        verdict["miss_stroke_per_segment"] = PASS
    else:
        verdict["miss_stroke_per_segment"] = INSUF
    # ns_le_u
    st = {}
    for c in TESS:
        det = tdet[c]
        units = None if det is DIFF else det[6]
        ratios = [data[r]["tess"][c]["ns_median"] / units for r in clean] if units else []
        st[c] = note("ns_le_u", c, key_status(ratios, LIM_RATIO) if units else INSUF, len(ratios))
    verdict["ns_le_u"] = row_of(st, TESS)
    # acount
    st = {}
    for c in ACOUNT:
        det = same("acount.det", lambda r: tuple(data[r]["acount"][c].get(k) for k in ("result", "steps", "activity")))
        xs = [data[r]["acount"][c]["ns_median"] / data[r]["acount"][c]["steps"] for r in clean
              if data[r]["acount"][c]["result"] == "ok"]
        if det is DIFF:
            st[c] = note("acount", c, INSUF, len(xs))
        elif det[0] != "ok":
            st[c] = note("acount", c, INSUF, 0)
        else:
            st[c] = note("acount", c, key_status(xs, LIM_ACOUNT), len(xs))
    verdict["acount"] = row_of(st, ACOUNT)
    # ip9, ip11_frames, create_buffer_init (đợt)
    st9, st11 = {}, {}
    for s, paths in BURSTS.items():
        s9 = same("ip9sum.det", lambda r: tuple(data[r]["ip9sum"][s][k] for k in ("frames", "max_units", "bound", "over",
                                                                                   "sum_caps", "cap1", "cap2")))
        seq = same("ip9.det", lambda r: tuple(tuple(f[k] for k in ("units", "deferred", "misses", "hits", "result"))
                                              for f in data[r]["ip9"][s]))
        st9[s] = note("ip9", s, INSUF if DIFF in (s9, seq) else FAIL if s9[3] else PASS, rounds)
        if s not in HEADLESS:
            continue
        s11 = same("bsum.det", lambda r: (data[r]["bsum"][(s, 1)]["frames"], data[r]["bsum"][(s, 1)]["app_requested"]))
        sdef = same("bframe.det", lambda r: sum(f["deferred"] for f in data[r]["bframes"][(s, 1)]))
        sdrop = same("bframe.det", lambda r: sum(f["dropped"] for f in data[r]["bframes"][(s, 1)]))
        if DIFF in (s11, sdef, sdrop):
            st11[s] = note("ip11_frames", s, INSUF, rounds)
        else:
            st11[s] = note("ip11_frames", s, FAIL if s11[0] > paths or s11[1] != 0 else PASS, rounds)
        n_up = sum(1 for r in clean if any(f["upload_ns"] is not None for f in data[r]["bframes"][(s, 1)]))
        up_st[s] = note("create_buffer_init", s, REPORT if n_up >= MIN_PATH else INSUF, n_up)
    verdict["ip9"] = row_of(st9, list(BURSTS))
    verdict["ip11_frames"] = row_of(st11, HEADLESS)
    verdict["create_buffer_init"] = REPORT if all(up_st[k] == REPORT for k in HIT_SCENES + HEADLESS) else INSUF
    same("reject.det", lambda r: tuple(data[r]["reject"][k] for k in ("paths", "frames", "errors", "budget_errors",
                                                                       "dropped")))
    machine = [("PATH_KEY", (row, key, st_, str(n))) for (row, key), (st_, n) in keys.items()]
    machine += [("PATH_VERDICT_KEY", f"{row}={verdict[row]}") for row in PATH_ROWS]
    machine += [("PATH_DETERMINISTIC_SAME", str(int(not diffs)))] + [("PATH_DETERMINISTIC_DIFF", t) for t in diffs]
    return machine, verdict, len(diffs), loads


def expect_path(mode, runs, rounds):
    """Chữ ký mong đợi của `--path` (một lượt) hay `--path-verdict` (hai lượt, 5 vòng)."""
    model_metas(mode, runs, rounds)
    if mode == "--path-verdict":
        if rounds != 5:
            raise Reject("run.registered_rounds")
        if shares_snapshot(runs[0], runs[1]):
            raise Reject("run.distinct")
    machine, loads, verdicts, code = [], [], [], 0
    for run in runs:
        m, v, nd, ld = model_path(run, rounds)
        machine += m
        loads += load_rows(ld)
        verdicts.append(v)
        code = max(code, 1 if nd else 0)
    if mode == "--path-verdict":
        for row in PATH_ROWS:
            a, b = verdicts[0][row], verdicts[1][row]
            machine.append(("PATH_VERDICT", f"{row}={a if a == b and a in (PASS, FAIL, REPORT) else INSUF}"))
    return {"code": code, "loads": loads, "rules": [], "machine": sorted(machine), "gauge_bad": 0}


# --- Đột biến hoá ----------------------------------------------------------------------------------------------------

# Giá trị biên thay vào MỘT trường: 0, âm, nan, inf, dạng mũ, rất lớn, chữ, rỗng, số lẻ, dấu `-` ("không có số").
TOKENS = ["0", "-1", "nan", "inf", "1e30", "1" + "0" * 30, "abc", "", "1.5", "-"]

# Trường VÔ NGHĨA cho kết luận (chỉ in ở bảng báo số hay không dùng): thay giá trị chỉ được cho (a) từ chối hay (c) đúng
# kết luận gốc. Mỗi mục một lý do; danh sách này được duyệt ở báo cáo (changes/WP-PATH-perf.md, b9 fix3).
MEANINGLESS = {
    ("snap", "load"): "loadavg 1 phút thô: chỉ in ở bảng tải (7.3: không dùng để loại vòng)",
    ("snap", "up2"): "cột thứ hai của /proc/uptime (giây rảnh): run.sh ghi nhưng không đại lượng nào dùng",
    ("abba", "encode:Timings"): "p50 `encode`: chỉ báo số, không thuộc bảy số đo bị ràng buộc của 7.3",
    ("abba", "encode:GpuTimings"): "như trên",
    ("abba", "vp:render95:M0"): "p95 `render` của viewports: chỉ báo số",
    ("abba", "vp:render95:M4"): "như trên",
    ("abba", "vp:render95:M15"): "như trên",
    ("abba", "vp:encode:M0"): "p50 `encode` của viewports: chỉ báo số",
    ("abba", "vp:encode:M4"): "như trên",
    ("abba", "vp:encode:M15"): "như trên",
    ("hit", "render_p50_ns"): "chỉ cột Δrender ns/đỉnh (báo số)",
    ("hit", "bytes_uploaded"): "không dùng (byte tải lên là cột báo số của ví dụ)",
    ("hit", "batches"): "không dùng",
    ("hit", "passes"): "không dùng",
    ("miss", "render_p50_ns"): "chỉ cột Δrender ns/đoạn (báo số)",
    ("miss", "instance_bytes"): "không dùng",
    ("reject", "encode_p50_ns"): "`reject` chỉ báo số (B4 ở offscreen)",
    ("reject", "render_p50_ns"): "như trên",
    ("bframe", "frame_ns"): "chỉ cột `frame_ns` lớn nhất (báo số)",
    ("bframe", "encode_ns"): "chỉ cột `encode_ns` lớn nhất (báo số)",
    ("bframe", "instance_bytes"): "không dùng",
    ("bframe", "outcome"): "chữ trạng thái khung, chỉ báo",
    ("tess", "ns_max"): "lần chậm nhất: chỉ báo số (7.1 kết luận theo trung vị); vẫn phải ≥ ns_median [tess.ns], đủ lớn cho reps [tess.target]",
    ("acount", "ns_per_step"): "bản in sẵn của ns_median/steps; parser tính lại từ ns_median, steps [acount.ns_per_step]",
    ("acount", "reason"): "lý do lỗi của `prepare`, chỉ báo",
}

# Trường mà một giá trị HỢP LỆ khác có thể làm kết luận tốt lên đúng theo quy tắc đăng ký (định luật (b) không áp được;
# mô hình vẫn phải khớp đúng). Mỗi mục một lý do; duyệt ở báo cáo.
LEGIT_BETTER = {
    ("abba", "render:Off"): "7.3: hai lần cùng loại chênh > 3 % ⇒ vòng nhiễu, bỏ; bỏ một vòng có thể đổi trung vị/IQR",
    ("abba", "render:Counters"): "như trên",
    ("abba", "render:Timings"): "như trên",
    ("abba", "render:GpuTimings"): "như trên",
    ("abba", "vp:render:M0"): "như trên",
    ("abba", "vp:render:M4"): "như trên",
    ("abba", "vp:render:M15"): "như trên",
    ("snap", "tree:start0"): "giá trị đầu của 4 cột cây bench (ảnh chụp start vòng đầu): không có ảnh chụp trước làm mốc; "
                             "giá trị nhỏ hơn mà vẫn ≤ done và qua [snap.tree] là log hợp lệ, tải_ngoài tính đúng từ nó",
}


def rows_of(out, mode):
    """Kết luận theo hàng (định luật b): {(phạm vi, hàng): giá trị}."""
    rows = {}
    if mode == "--gauge":
        for v in re.findall(r"^GAUGE=(\w+)$", out, re.M):
            rows[("gauge", "GAUGE")] = PASS if v == "PASS" else FAIL
    elif mode in ("--verdict", "--verdict-one"):
        for k, v in re.findall(r"^(?:VERDICT_KEY|VERDICT_ONE_KEY) (\S+)=(.+)$", out, re.M):
            rows[("run", k)] = v
    else:
        for i, part in enumerate(chunks(out, "# Lượt path ")):
            for line in part:
                m = re.match(r"^PATH_VERDICT_KEY (\S+)=(.+)$", line)
                if m:
                    rows[(i, m.group(1))] = m.group(2)
        for row, v in re.findall(r"^PATH_VERDICT (\S+)=(.+)$", out, re.M):
            rows[("final", row)] = v
    return rows


def want_rows(mode, nruns):
    if mode == "--gauge":
        return 1
    if mode in ("--verdict", "--verdict-one"):
        return len(A_BOUND)
    return len(PATH_ROWS) * (nruns + (1 if mode == "--path-verdict" else 0))


def better(old, new):
    """Hàng nào tốt lên: không ĐẠT ⇒ ĐẠT, không BÁO SỐ ⇒ BÁO SỐ."""
    return [k for k, v in old.items() if (v != PASS and new.get(k) == PASS) or (v != REPORT and new.get(k) == REPORT)]


class Case:
    """Một log gốc hợp lệ (một hay hai lượt) với kết quả gốc đã đối chiếu mô hình."""

    def __init__(self, folder, mode, runs, rounds, render, expect):
        self.folder, self.mode, self.runs, self.rounds, self.render, self.expect = \
            folder, mode, runs, rounds, render, expect
        self.texts = [render(run) for run in runs]
        self.base = self.call([[line for line, _, _ in t] for t in self.texts])
        self.want = expect(mode, runs, rounds)

    def call(self, files, raw=None, names=None, extra=()):
        names = names or [f"run{k}.log" for k in range(len(files))]
        paths = []
        for k, (name, lines) in enumerate(zip(names, files)):
            paths.append(write(self.folder, name, lines, raw[k] if raw else None))
        code, out, err = run_parser([self.mode] + paths + ["--rounds", str(self.rounds)] + list(extra))
        return {"code": code, "out": out, "err": err, "sig": signature(code, out), "rows": rows_of(out, self.mode)}


def model_problem(case, runs, res):
    """So kết quả parser `res` với mô hình trên cấu trúc `runs`: chuỗi mô tả sai lệch hay None."""
    try:
        want = case.expect(case.mode, runs, case.rounds)
    except Reject as e:
        return None if res["code"] == 2 else f"mô hình từ chối ({e}), parser mã {res['code']}"
    if res["sig"] != want:
        diff = {k: (res["sig"][k], want[k]) for k in want if res["sig"][k] != want[k]}
        if "machine" in diff:
            a, b = set(map(str, diff["machine"][0])), set(map(str, diff["machine"][1]))
            diff["machine"] = (sorted(a - b)[:4], sorted(b - a)[:4])
        return f"khác mô hình: {str(diff)[:600]}"
    return None


def law_problem(case, law, res, nruns):
    """Định luật cho một kết quả đã đổi: chuỗi mô tả vi phạm hay None."""
    if internal_error(res["out"], res["err"]):
        return "lỗi nội bộ (Traceback)"
    if res["code"] in (0, 1) and len(res["rows"]) != want_rows(case.mode, nruns):
        return f"mã {res['code']} nhưng thiếu dòng kết luận ({len(res['rows'])})"
    rejected = res["code"] == 2 and "PARSE_ERROR" in res["out"]
    if law == "reject":
        return None if rejected else f"(a) phải từ chối, có mã {res['code']}"
    if law == "same":
        return None if res["sig"] == case.base["sig"] else "(c) phải đúng kết luận gốc"
    if law == "reject_or_same":
        return None if rejected or res["sig"] == case.base["sig"] else "(a)/(c): không từ chối mà kết luận khác gốc"
    if law == "not_better":
        up = [] if rejected else better(case.base["rows"], res["rows"])
        return f"(b) tốt lên: {up}" if up else None
    raise ValueError(law)


def text_mutation(rng, text, kind):
    """Một biến đổi mức văn bản trên `text` = [(dòng, vai trò, chỗ)]: `(mô tả, định luật, dòng mới)`."""
    lines = [line for line, _, _ in text]
    roles = [role for _, role, _ in text]
    n = len(lines)
    if kind == "delete":
        i = rng.randrange(n)
        return f"xoá dòng {i + 1} ({roles[i]})", "same" if roles[i] == "ignore" else "reject", lines[:i] + lines[i + 1:]
    if kind == "dup":
        i = rng.randrange(n)
        return (f"nhân đôi dòng {i + 1} ({roles[i]})", "same" if roles[i] == "ignore" else "reject",
                lines[:i + 1] + [lines[i]] + lines[i + 1:])
    if kind == "move":
        i = rng.choice([k for k in range(n) if roles[k] == "marker"])
        j = min(n - 1, max(0, i + rng.choice([-6, -4, -3, -2, -1, 1, 2, 3, 4, 6])))
        crossed = roles[min(i, j):max(i, j) + 1]
        crossed = [r for k, r in zip(range(min(i, j), max(i, j) + 1), crossed) if k != i]
        new = lines[:i] + lines[i + 1:]
        new.insert(j, lines[i])
        return (f"di chuyển dòng {i + 1} ({lines[i][:40]!r}) tới {j + 1}",
                "reject" if "data" in crossed else "reject_or_same", new)
    if kind == "swap":
        i = rng.randrange(n - 1)
        pair = {roles[i], roles[i + 1]}
        new = lines[:i] + [lines[i + 1], lines[i]] + lines[i + 2:]
        law = "reject" if pair == {"marker", "data"} else "reject_or_same"
        return f"hoán đổi dòng {i + 1}, {i + 2} ({roles[i]}, {roles[i + 1]})", law, new
    if kind == "truncate":
        i = rng.randrange(1, n)
        return f"cắt cụt sau dòng {i}", "reject", lines[:i]
    if kind == "cut_last":
        last = lines[-1]
        return "cắt dở dòng cuối", "reject", lines[:-1] + [last[:rng.randrange(0, len(last))]]
    if kind == "repeat":
        return "lặp cả tệp", "reject", lines + lines
    if kind == "foreign":
        i = rng.randrange(3, n - 1)
        line = rng.choice(["RUN_FAILED frame_report status=101", "RUN_TIMEOUT frame_report"])
        return f"chèn {line!r} trước dòng {i + 1}", "reject", lines[:i] + [line] + lines[i:]
    raise ValueError(kind)


TEXT_KINDS = ["delete", "delete", "delete", "dup", "dup", "dup", "move", "move", "move", "swap", "swap", "truncate",
              "cut_last", "repeat", "foreign"]


def numeric_form(rng, run):
    """Cùng lượt, khác dạng số (b9 fix6, mục 10 của QC pathb9-fix5): ở một số ảnh chụp (ít nhất một), uptime thêm số 0
    ở hai đầu, cột cpu hay tree thêm số 0 đứng đầu. Giá trị không đổi. Sửa `run` tại chỗ; trả mô tả."""
    fields = rng.sample(["up", "cpu", "tree"], rng.randrange(1, 4))
    places = [(r, k) for r in range(len(run["snaps"])) for k in (0, 1)]
    picked = rng.sample(places, rng.randrange(1, len(places) + 1))
    for r, k in picked:
        s = run["snaps"][r][k]
        for field in fields:
            if field == "up":
                s["up"] = "0" + s["up"] + ("0" if "." in s["up"] else "")
            else:
                s[field] = ["0" * rng.randrange(1, 3) + t for t in s[field]]
    return f"khác dạng số ({'+'.join(fields)}) ở {len(picked)} ảnh chụp"


def one_snapshot(rng, run):
    """Cùng lượt, MỘT ảnh chụp đổi giá trị (mục 2 của QC: sửa uptime start vòng 0 từ 1000.00 thành 1000.01): uptime
    +0,01 s, hay một cột cpu/tree +1. Sửa `run` tại chỗ; trả mô tả."""
    r, k = rng.randrange(len(run["snaps"])), rng.randrange(2)
    s = run["snaps"][r][k]
    field = rng.choice(["up", "cpu", "tree"])
    if field == "up":
        s["up"] = show(dec(s["up"]) + Fr(1, 100), 2)
    else:
        j = rng.randrange(len(s[field]))
        s[field][j] = str(int(s[field][j]) + 1)
    return f"một ảnh chụp đổi (vòng {r} {'start' if k == 0 else 'done'} {field})"


def spliced(rng, first, second):
    """Log ghép (mục 3 của QC): vòng 0..k − 1 của `first`, vòng k.. của `second` (một KIT_META, OTHERS_START của
    `first`, OTHERS_END của `second`)."""
    import copy
    k = rng.randrange(1, len(first["snaps"]))
    out = copy.deepcopy(first)
    out["snaps"][k:] = copy.deepcopy(second["snaps"][k:])
    out["rounds"][k:] = copy.deepcopy(second["rounds"][k:])
    out["others"][1] = second["others"][1]
    return k, out


def spliced_alone(rng, first, second, kind):
    """Log ghép ĐỨNG MỘT MÌNH (b9 fix7, mục 3 của QC pathb9-fix6 r2: ca ghép của `SameRunTest` bị [run.distinct] chặn
    trước, nên lớp thuộc tính không phủ riêng [snap.gap]). Phần sau (vòng ≥ k, của `second`) được dịch một hằng để chỉ
    MỘT ô bắt được chỗ ghép:
    - `gap`: 8 cột cpu và 4 cột cây liền mạch với khoảng uptime thật ở chỗ ghép (hai lượt của bộ sinh cách nhau hàng
      triệu giây; Σ tick = CPU · 100 · Δuptime, cây không đổi) ⇒ chỉ [snap.gap];
    - `span`: uptime và cây dịch cho khoảng 0,01 s, cây không đổi; cpu như lượt sau chạy sau lượt trước một giờ (kiểu
      ghép log thật của QC: không sửa bộ đếm cpu nào, chúng vốn lớn hơn) ⇒ chỉ [snap.span].
    Trả `(k, lượt ghép)`; bộ sinh cho trường hợp lệ nên đọc được thẳng."""
    at, out = spliced(rng, first, second)
    (s0, d0), prev, nxt = out["snaps"][0], out["snaps"][at - 1][1], out["snaps"][at][0]
    cpus = (sum(map(int, d0["cpu"])) - sum(map(int, s0["cpu"]))) / (100 * (dec(d0["up"]) - dec(s0["up"])))
    assert cpus.denominator == 1
    up_p, up_n = dec(prev["up"]), dec(nxt["up"])
    dcpu = [int(a) - int(b) for a, b in zip(prev["cpu"], nxt["cpu"])]
    dtree = [int(a) - int(b) for a, b in zip(prev["tree"], nxt["tree"])]
    if kind == "gap":
        du = Fr(0)
        dcpu[3] += int(cpus * 100 * (up_n - up_p))
    else:
        du = up_p + Fr(1, 100) - up_n
        dcpu[3] += int(cpus * 100 * 3600)
    for pair in out["snaps"][at:]:
        for s in pair:
            s["up"] = show(dec(s["up"]) + du, 2)
            s["cpu"] = [str(int(x) + d) for x, d in zip(s["cpu"], dcpu)]
            s["tree"] = [str(int(x) + d) for x, d in zip(s["tree"], dtree)]
    return at, out


TWO_RUN_KINDS = ["same_path", "copy", "copy_edit", "numeric_form", "one_snapshot", "splice"]


def two_run_mutation(rng, case, kind=None):
    """Hai đầu vào của kết luận hai lượt là CÙNG một lượt (hay có chung vòng): cùng tệp, bản chép, bản chép đổi một dòng
    `ignore`; và (b9 fix6) cùng lượt khác dạng số, cùng lượt đổi một ảnh chụp, log ghép từ hai lượt đặt cạnh một lượt
    có chung vòng với nó. Trả `(mô tả, kết quả, chữ phải có trong stderr hay None)`."""
    import copy
    lines = [line for line, _, _ in case.texts[0]]
    kind = kind or rng.choice(TWO_RUN_KINDS)
    need = None
    if kind == "same_path":
        p = write(case.folder, "same.log", lines)
        code, out, err = run_parser([case.mode, p, p, "--rounds", str(case.rounds)])
    elif kind in ("copy", "copy_edit"):
        other = list(lines)
        if kind == "copy_edit":
            other[0] = other[0] + " (chép lại)"
        p1, p2 = write(case.folder, "one.log", lines), write(case.folder, "two.log", other)
        code, out, err = run_parser([case.mode, p1, p2, "--rounds", str(case.rounds)])
    else:
        need = "[run.distinct]"
        if kind == "splice":
            pick = rng.randrange(2)
            at, mixed = spliced(rng, case.runs[0], case.runs[1])
            pair = [mixed, case.runs[pick]] if rng.random() < 0.5 else [case.runs[pick], mixed]
            kind = f"log ghép tại vòng {at}, cạnh lượt {pick + 1}"
        else:
            other = copy.deepcopy(case.runs[0])
            kind = (numeric_form if kind == "numeric_form" else one_snapshot)(rng, other)
            pair = [case.runs[0], other] if rng.random() < 0.5 else [other, case.runs[0]]
        texts = [[line for line, _, _ in case.render(run)] for run in pair]
        p1, p2 = write(case.folder, "one.log", texts[0]), write(case.folder, "two.log", texts[1])
        code, out, err = run_parser([case.mode, p1, p2, "--rounds", str(case.rounds)])
    res = {"code": code, "out": out, "err": err, "sig": signature(code, out), "rows": rows_of(out, case.mode)}
    return f"hai đầu vào cùng một lượt ({kind})", res, need


def path_field_targets(run):
    """Mọi trường của dòng dữ liệu `path`: [(vòng, phần, chỉ số dòng, trường)]."""
    out = []
    for r, rd in enumerate(run["rounds"]):
        for area in ("fr", "pt", "pf"):
            for k, (_, f) in enumerate(rd[area]):
                out += [(r, area, k, name) for name in f]
    return out


ALT = {"scene": HIT_ALL, "case": list(MISS) + TESS + ACOUNT, "kind": ["miss", "hit"], "scenario": list(BURSTS),
       "result": ["ok", "err", "budget"], "scale": ["1", "2", "1.0", "2.0"], "burst": ["0", "1", "2"]}


def field_token(rng, name, old):
    if name in ALT and rng.random() < 0.5:
        return rng.choice([v for v in ALT[name] if v != old] or [old + "x"])
    return rng.choice(TOKENS)


def snap_mutation(rng, run):
    """Thay một trường của ảnh chụp, CLK_TCK hay OTHERS_*: `(lớp trường, mô tả)`; sửa `run` tại chỗ."""
    what = rng.choice(["snap"] * 8 + ["clk", "others"])
    if what == "clk":
        run["clk"] = rng.choice(TOKENS + ["0"])
        return ("meta", "clk"), f"CLK_TCK={run['clk']!r}"
    if what == "others":
        k = rng.randrange(2)
        run["others"][k] = rng.choice(TOKENS + ["1", "00"])
        return ("meta", "others"), f"OTHERS_{'START' if k == 0 else 'END'}={run['others'][k]!r}"
    r = rng.randrange(len(run["snaps"]))
    kind = rng.randrange(2)
    s = run["snaps"][r][kind]
    field = rng.choice(["load", "up", "up", "up2", "cpu", "cpu", "cpu", "tree", "tree"])
    tok = rng.choice(TOKENS)
    if field in ("cpu", "tree"):
        j = rng.randrange(len(s[field]))
        s[field][j] = tok
        cls = ("snap", "tree:start0") if (field, r, kind) == ("tree", 0, 0) else ("snap", field)
        return cls, f"vòng {r} {'start' if kind == 0 else 'done'} {field}[{j}]={tok!r}"
    s[field] = tok
    return ("snap", field), f"vòng {r} {'start' if kind == 0 else 'done'} {field}={tok!r}"


def path_field_mutation(rng, run):
    """Một trường của một dòng `path` (hay ảnh chụp/CLK/OTHERS, KIT_META): `(lớp trường, mô tả)`; sửa `run` tại chỗ."""
    if rng.random() < 0.1:
        return meta_mutation(rng, run)
    if rng.random() < 0.25:
        return snap_mutation(rng, run)
    r, area, k, name = rng.choice(path_field_targets(run))
    sec, f = run["rounds"][r][area][k]
    if rng.random() < 0.08:
        new = {(name + "x" if key == name else key): v for key, v in f.items()}
        run["rounds"][r][area][k] = (sec, new)
        return (sec, name), f"vòng {r} {sec} dòng {k}: đổi tên trường {name}"
    tok = field_token(rng, name, f[name])
    f[name] = tok
    return (sec, name), f"vòng {r} {sec} dòng {k}: {name}={tok!r}"


def abba_field_mutation(rng, run, gauge):
    """Một trường của lượt ABBA: số đo, ảnh chụp, CLK/OTHERS, KIT_META, lịch, dòng khung cuối, số tiến trình bận
    (gauge)."""
    if rng.random() < 0.1:
        return meta_mutation(rng, run)
    pick = rng.random()
    if pick < 0.25:
        return snap_mutation(rng, run)
    i = rng.randrange(len(run["rounds"]))
    rd = run["rounds"][i]
    if gauge and pick < 0.35:
        rd["spin"] = rng.choice(TOKENS + ["3", "0", "1", "2"])
        return ("gauge", "spin"), f"vòng {i} spinners={rd['spin']!r}"
    if pick < 0.27:
        rd["order"] = rng.choice(["A,B,B,A,A2,A2", ""] + TOKENS)
        return ("abba", "order"), f"vòng {i} order={rd['order']!r}"
    rn = rng.choice(rd["runs"])
    if pick < 0.35:
        item = rng.choice(A_ITEMS)
        rn["frames"][item] = rng.choice(["", "61 primitive", rn["frames"][item] + " "])
        return ("abba", "frame"), f"vòng {i} {rn['label']}{rn['n']} khung cuối {item}={rn['frames'][item]!r}"
    key = rng.choice(A_KEYS)
    rn["vals"][key] = rng.choice(TOKENS)
    return ("abba", key), f"vòng {i} {rn['label']}{rn['n']} {key}={rn['vals'][key]!r}"


def meta_values(rng, key, old, pairs):
    """Giá trị thay cho một khoá KIT_META: biên chung (`TOKENS`), giá trị hợp lệ khác (mode, cấu hình, SHA, kit khác; SHA
    của khoá kia), dạng gần đúng (chữ hoa, thiếu/thừa một chữ số, số vòng ±1, số 0 đứng đầu)."""
    m = dict((k, v) for k, v in pairs if k in META_KEYS)
    near = {"meta": ["1", "02", "0"], "mode": ["abba", "gauge", "path", "ABBA"],
            "config": ["Off", "Auto", "path", "off", "auto"],
            "kit": [hexs(rng, 64), hexs(rng, 40), old.upper(), old[:-1], old + "0"]}
    if key in ("fr", "inputs"):
        near[key] = [hexs(rng, 64), hexs(rng, 40), old.upper(), old[:-1], old + "0", m.get("kit", "-")]
    if key in ("a", "b", "tools"):
        near[key] = [hexs(rng, 40), old.upper(), old[:-1], old + "0", "-"] + [m[k] for k in ("a", "b", "tools") if k in m]
    if key == "rounds" and re.fullmatch(r"[0-9]+", old):
        near[key] = [str(int(old) + 1), str(max(0, int(old) - 1)), "0" + old, "0"]
    return near.get(key, []) + TOKENS


def meta_mutation(rng, run):
    """Một biến đổi của dòng KIT_META (b9 fix5): thay giá trị một khoá, đổi tên, bỏ, nhân đôi khoá, thêm khoá lạ, đảo thứ
    tự (hợp lệ), bỏ cả dòng. Sửa `run` tại chỗ; trả `(lớp trường, mô tả)`."""
    pairs = run["meta"]
    what = rng.choice(["value"] * 8 + ["rename", "drop", "dup", "extra", "shuffle", "none"])
    if what == "none":
        run["meta"] = None
        return ("meta", "line"), "bỏ dòng KIT_META"
    if what == "extra":
        pairs.insert(rng.randrange(len(pairs) + 1), ["extra", "1"])
        return ("meta", "extra"), "KIT_META thêm khoá lạ extra=1"
    if what == "shuffle":
        rng.shuffle(pairs)
        return ("meta", "order"), "KIT_META đảo thứ tự khoá"
    j = rng.randrange(len(pairs))
    key, old = pairs[j]
    if what == "rename":
        pairs[j] = [key + "x", old]
    elif what == "drop":
        del pairs[j]
    elif what == "dup":
        pairs.insert(j + 1, [key, rng.choice([old, old + "0"])])
    else:
        pairs[j][1] = rng.choice(meta_values(rng, key, old, pairs))
    return ("meta", key), f"KIT_META {what} {key}: {old!r} → {pairs[j][1]!r}" if what == "value" else \
        f"KIT_META {what} {key}"


class Tally:
    def __init__(self):
        self.n = {}
        self.problems = []
        self.legit = {}
        self.last = None

    def add(self, group, problem, where):
        self.n[group] = self.n.get(group, 0) + 1
        if problem:
            self.problems.append(f"{where}: {problem}")


def mutate_case(rng, case, tally, n_text, n_field, field_mutation, label):
    """`n_text` biến đổi mức văn bản và `n_field` biến đổi mức trường trên một log gốc."""
    import copy
    nruns = len(case.runs)
    for _ in range(n_text):
        target = rng.randrange(nruns)
        descr, law, new = text_mutation(rng, case.texts[target], rng.choice(TEXT_KINDS))
        files = [[line for line, _, _ in t] for t in case.texts]
        files[target] = new
        res = case.call(files)
        tally.add("văn bản", law_problem(case, law, res, nruns), f"{label} lượt {target + 1}: {descr}")
    if nruns == 2 and rng.random() < 0.3:
        descr, res, need = two_run_mutation(rng, case)
        problem = law_problem(case, "reject", res, nruns)
        if not problem and need and need not in res["err"]:
            problem = f"từ chối nhưng không phải {need}: {res['err'][:200]}"
        tally.add("hai lượt", problem, f"{label}: {descr}")
    for _ in range(n_field):
        runs = copy.deepcopy(case.runs)
        target = rng.randrange(nruns)
        cls, descr = field_mutation(rng, runs[target])
        field_check(case, runs, cls, f"{label} lượt {target + 1}: {descr}", tally,
                    "metadata" if cls[0] == "meta" else "trường")


def field_check(case, runs, cls, where, tally, group="trường"):
    """Một biến đổi mức trường (đã áp lên `runs`): mô hình làm đáp án, rồi định luật (b)/(c)."""
    res = case.call([[line for line, _, _ in case.render(run)] for run in runs])
    tally.last = res
    problem = model_problem(case, runs, res)
    if not problem:
        law = "reject_or_same" if cls in MEANINGLESS or cls[0] == "meta" else "not_better"
        problem = law_problem(case, law, res, len(runs))
        if problem and law == "not_better" and cls in LEGIT_BETTER:
            tally.legit[cls] = tally.legit.get(cls, 0) + 1
            problem = None
    tally.add(group, problem, where)


INT_TEXT = re.compile(r"^[0-9]+$")
REAL_TEXT = re.compile(r"^([0-9]+)\.([0-9]+)$")


def near_values(name, old):
    """Giá trị ĐÚNG KIỂU, gần giá trị cũ (lượt quét): lệch một đơn vị, 0, `-` ↔ số, giá trị khác của enum."""
    if name in ALT:
        return [v for v in ALT[name] if v != old][:2]
    if old == "-":
        return ["0", "1"]
    m = REAL_TEXT.match(old)
    if m:
        unit = Fr(1, 10 ** len(m.group(2)))
        return [show(Fr(old) + unit, len(m.group(2))), "0"]
    if INT_TEXT.match(old):
        v = int(old)
        out = [str(v + 1)] + ([str(v - 1)] if v > 0 else []) + (["0"] if v > 1 else [])
        return out + ["-"]
    return [old + "x"]


def sweep_classes(run):
    """Mọi lớp trường của một lượt `path`: {(phần, loại dòng, kết quả, trường): [(vòng, phần, chỉ số)]}."""
    out = {}
    for r, rd in enumerate(run["rounds"]):
        for area in ("fr", "pt", "pf"):
            for k, (sec, f) in enumerate(rd[area]):
                for name in f:
                    out.setdefault((area, sec, f.get("result", ""), name), []).append((r, area, k))
    return out


# --- Test ------------------------------------------------------------------------------------------------------------

def _report(text):
    print(text, file=sys.stderr)


class ModelAgreementTest(unittest.TestCase):
    """(1) Parser = mô hình trên log hợp lệ sinh ngẫu nhiên (≥ 300 log mỗi đường, seed in ra)."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def agree(self, case, label, problems):
        if case.base["sig"] != case.want:
            problems.append(f"{label}: {model_problem(case, case.runs, case.base)}")

    def legacy(self, case, label, problems):
        """b9 fix5, đổi ở fix6: cùng log KHÔNG có KIT_META đọc bằng `--legacy-log` cho đúng kết luận gốc (cùng bảng),
        nhưng mỗi dòng máy đọc thành `LEGACY ` + dòng với mọi `=` thành `: ` (không token `VERDICT=` nào, kể cả với bộ đọc
        không neo đầu dòng), mã thoát = mã gốc + 3; log CÓ KIT_META kèm cờ bị từ chối."""
        files = [[line for line, _, _ in case.render(dict(run, meta=None))] for run in case.runs]
        res = case.call(files, extra=["--legacy-log", "prop"])
        # Dòng `*_DIFF` nêu tệp:dòng (log lịch sử ngắn hơn một dòng): chỉ so tên dòng.
        diff = ("FRAME_COUNTERS_DIFF", "PATH_DETERMINISTIC_DIFF")
        want = ["LEGACY " + (line.split(" ")[0] if line.startswith(diff) else line.replace("=", ": "))
                for line in fenced(case.base["out"])]
        got = [line.split(" ")[0] + " " + line.split(" ")[1] if line.startswith(tuple("LEGACY " + d for d in diff))
               else line for line in fenced(res["out"]) if line != "EVIDENCE=legacy label=prop"]
        sig = signature(res["code"] - 3, res["out"])
        if res["code"] != case.base["code"] + 3 or res["sig"]["machine"] or got != want or \
                (sig["loads"], sig["rules"]) != (case.base["sig"]["loads"], case.base["sig"]["rules"]) or \
                "VERDICT=" in res["out"] or "EVIDENCE=legacy label=prop" not in res["out"]:
            problems.append(f"{label} --legacy-log: mã {res['code']}, khác kết luận gốc hay có dòng máy đọc dạng `KEY=`")
        res = case.call([[line for line, _, _ in t] for t in case.texts], extra=["--legacy-log", "prop"])
        if res["code"] != 2 or "[meta.legacy]" not in res["out"]:
            problems.append(f"{label}: log có KIT_META đọc bằng --legacy-log không bị từ chối (mã {res['code']})")
        return 1

    def test_abba(self):
        _report(f"[test_property] seed {SEED} (WP_PATH_PROP_SEED)")
        problems, seen, logs, legacy = [], set(), 0, 0
        for i in range(count(150)):
            rng = random.Random(f"{SEED}:abba:{i}")
            rounds = rng.choice([8, 9, 10, 12])
            knobs = rng.random()
            a = gen_abba(rng, rounds, 0, knobs=knobs)
            b = gen_abba(rng, rounds, 1, knobs=knobs if rng.random() < 0.7 else None)
            mrng = random.Random(f"{SEED}:abba-meta:{i}")
            for mode, runs in (("--verdict", [a, b]), ("--verdict-one", [a])):
                case = Case(self.folder, mode, with_meta(mode, runs, rounds, mrng), rounds, render_abba, expect_abba)
                self.agree(case, f"abba {i} {mode}", problems)
                if i % 4 == 0:
                    legacy += self.legacy(case, f"abba {i} {mode}", problems)
                seen |= {v for k, v in case.want["machine"] if k in ("VERDICT", "VERDICT_ONE")}
                seen |= {(mode, k, v) for k, v in case.want["machine"] if k.endswith("_KEY")}
            logs += 2
            if i % 3 == 0:
                g = gen_abba(rng, rng.choice([3, 4, 6]), 2, gauge=True)
                case = Case(self.folder, "--gauge", with_meta("--gauge", [g], len(g["rounds"]), mrng), len(g["rounds"]),
                            render_abba, expect_abba)
                self.agree(case, f"gauge {i}", problems)
                if i % 4 == 0:
                    legacy += self.legacy(case, f"gauge {i}", problems)
                seen |= {"gauge:" + v for k, v in case.want["machine"] if k == "GAUGE"}
                logs += 1
        _report(f"[test_property] ABBA: {logs} log hợp lệ, parser = mô hình ở {logs - len(problems)}; "
                f"{legacy} lần đọc lại bằng --legacy-log")
        self.assertEqual(problems[:5], [])
        self.assertGreaterEqual(logs, count(300))
        for v in (PASS, FAIL, INSUF, "gauge:PASS", "gauge:FAIL"):
            self.assertIn(v, seen, "bộ sinh phải phủ mọi kết luận")

    def test_path(self):
        problems, seen, logs, legacy = [], set(), 0, 0
        for i in range(count(150)):
            rng = random.Random(f"{SEED}:path:{i}")
            mrng = random.Random(f"{SEED}:path-meta:{i}")
            knobs = rng.random()
            a = gen_path(rng, 5, 0, knobs=knobs)
            b = gen_path(rng, 5, 1, knobs=knobs if rng.random() < 0.7 else None)
            case = Case(self.folder, "--path-verdict", with_meta("--path-verdict", [a, b], 5, mrng), 5, render_path,
                        expect_path)
            self.agree(case, f"path {i}", problems)
            if i % 4 == 0:
                legacy += self.legacy(case, f"path {i}", problems)
            seen |= {v for k, v in case.want["machine"] if k == "PATH_VERDICT"}
            seen.add(("code", case.want["code"]))
            logs += 2
            if i % 3 == 0:
                rounds = rng.choice([1, 2, 3, 4, 6])
                case = Case(self.folder, "--path", with_meta("--path", [gen_path(rng, rounds, 2)], rounds, mrng), rounds,
                            render_path, expect_path)
                self.agree(case, f"path1 {i}", problems)
                logs += 1
        _report(f"[test_property] path: {logs} log hợp lệ, parser = mô hình ở {logs - len(problems)}; "
                f"{legacy} lần đọc lại bằng --legacy-log")
        self.assertEqual(problems[:5], [])
        self.assertGreaterEqual(logs, count(300))
        for row in PATH_ROWS:
            for v in ((REPORT, INSUF) if row == "create_buffer_init" else (PASS, FAIL, INSUF)):
                self.assertIn(f"{row}={v}", seen, "bộ sinh phải phủ mọi kết luận của mọi hàng")
        self.assertIn(("code", 1), seen)


class MutationTest(unittest.TestCase):
    """(2) Đột biến hoá: ≥ 2.000 biến đổi, mỗi lần một biến đổi; định luật (a)/(b)/(c) và mô hình."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def finish(self, tally, name, minimum):
        total = sum(tally.n.values())
        _report(f"[test_property] {name}: {total} biến đổi {tally.n}, vi phạm {len(tally.problems)}, tốt lên hợp lệ "
                f"(LEGIT_BETTER) {tally.legit}")
        self.assertEqual(tally.problems[:8], [])
        self.assertGreaterEqual(total, minimum)

    def test_abba(self):
        tally = Tally()
        for i in range(count(60)):
            rng = random.Random(f"{SEED}:abba-mut:{i}")
            rounds = rng.choice([8, 9, 10])
            mrng = random.Random(f"{SEED}:abba-mut-meta:{i}")
            if i % 4 == 3:
                g = gen_abba(rng, rng.choice([3, 4]), 0, gauge=True)
                case = Case(self.folder, "--gauge", with_meta("--gauge", [g], len(g["rounds"]), mrng), len(g["rounds"]),
                            render_abba, expect_abba)
                fm = lambda rng_, run: abba_field_mutation(rng_, run, True)  # noqa: E731
            elif i % 4 == 2:
                runs = with_meta("--verdict", [gen_abba(rng, rounds, 0), gen_abba(rng, rounds, 1)], rounds, mrng)
                case = Case(self.folder, "--verdict", runs, rounds, render_abba, expect_abba)
                fm = lambda rng_, run: abba_field_mutation(rng_, run, False)  # noqa: E731
            else:
                runs = with_meta("--verdict-one", [gen_abba(rng, rounds, 0)], rounds, mrng)
                case = Case(self.folder, "--verdict-one", runs, rounds, render_abba, expect_abba)
                fm = lambda rng_, run: abba_field_mutation(rng_, run, False)  # noqa: E731
            self.assertEqual(case.base["sig"], case.want, f"log gốc {i}")
            mutate_case(rng, case, tally, 8, 10, fm, f"abba {i} {case.mode}")
        self.finish(tally, "ABBA", count(1000))

    def test_path(self):
        tally = Tally()
        for i in range(count(60)):
            rng = random.Random(f"{SEED}:path-mut:{i}")
            knobs = rng.random()
            runs = with_meta("--path-verdict", [gen_path(rng, 5, 0, knobs=knobs), gen_path(rng, 5, 1)], 5,
                             random.Random(f"{SEED}:path-mut-meta:{i}"))
            case = Case(self.folder, "--path-verdict", runs, 5, render_path, expect_path)
            self.assertEqual(case.base["sig"], case.want, f"log gốc {i}")
            mutate_case(rng, case, tally, 8, 12, path_field_mutation, f"path {i}")
        self.finish(tally, "path", count(1000))


class SameRunTest(unittest.TestCase):
    """(2'') b9 fix6, mục 2, 3, 10 của QC pathb9-fix5: định danh lượt từng chỉ là ảnh chụp start đầu, và bộ sinh không
    tạo hai bản của cùng một lượt, nên đột biến đưa định danh về chuỗi thô vẫn XANH. Ở đây mọi log gốc hai lượt nhận đủ
    ba biến đổi (mỗi loại hai lần): cùng lượt khác dạng số (uptime, cpu, tree có số 0 đầu), cùng lượt đổi đúng một ảnh
    chụp, log ghép từ hai lượt đặt cạnh một lượt có chung vòng. Đáp án: từ chối (mã 2) với [run.distinct]. b9 fix7 (mục
    3 của QC pathb9-fix6 r2: bỏ hẳn [snap.gap] vẫn XANH ở lớp này): thêm log ghép ĐỨNG MỘT MÌNH (`spliced_alone`), mỗi
    loại hai lần: bộ đếm liền mạch với khoảng uptime thật ⇒ [snap.gap]; uptime và cây dịch, cpu lớn như lượt chạy sau
    ⇒ [snap.span]."""

    KINDS = ("numeric_form", "one_snapshot", "splice")
    ALONE = {"alone_gap": ("gap", "[snap.gap]"), "alone_span": ("span", "[snap.span]")}

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def check(self, label, make_case):
        tally = Tally()
        for i in range(count(15)):
            case = make_case(i)
            self.assertEqual(case.base["sig"], case.want, f"log gốc {label} {i}")
            rng = random.Random(f"{SEED}:same-run:{label}:{i}")
            for kind in self.KINDS:
                for _ in range(2):
                    descr, res, need = two_run_mutation(rng, case, kind)
                    problem = law_problem(case, "reject", res, 2)
                    if not problem and need not in res["err"]:
                        problem = f"từ chối nhưng không phải {need}: {res['err'][:200]}"
                    tally.add(kind, problem, f"{label} {i}: {descr}")
            single = [] if case.mode == "--verdict" else ["--path"]
            for name, (kind, need) in self.ALONE.items():
                for _ in range(2):
                    at, mixed = spliced_alone(rng, case.runs[0], case.runs[1], kind)
                    p = write(case.folder, "alone.log", [line for line, _, _ in case.render(mixed)])
                    code, out, err = run_parser(single + [p, "--rounds", str(case.rounds)])
                    res = {"code": code, "out": out, "err": err, "sig": signature(code, out),
                           "rows": rows_of(out, case.mode)}
                    problem = law_problem(case, "reject", res, 1)
                    if not problem and need not in err:
                        problem = f"từ chối nhưng không phải {need}: {err[:200]}"
                    tally.add(name, problem, f"{label} {i}: log ghép đứng một mình tại vòng {at} ({kind})")
        _report(f"[test_property] cùng lượt {label}: {sum(tally.n.values())} cặp {tally.n}, vi phạm "
                f"{len(tally.problems)}")
        self.assertEqual(tally.problems[:8], [])
        self.assertEqual(set(tally.n), set(self.KINDS) | set(self.ALONE))

    def test_abba(self):
        def make(i):
            rng = random.Random(f"{SEED}:same-run-abba:{i}")
            rounds = rng.choice([8, 9])
            # Cùng số CPU (cùng một máy) để log ghép đứng một mình chỉ hỏng ở chỗ ghép (b9 fix7).
            cpus = rng.choice([8, 16, 28])
            runs = with_meta("--verdict", [gen_abba(rng, rounds, 0, cpus=cpus), gen_abba(rng, rounds, 1, cpus=cpus)],
                             rounds, rng)
            return Case(self.folder, "--verdict", runs, rounds, render_abba, expect_abba)
        self.check("abba", make)

    def test_path(self):
        def make(i):
            rng = random.Random(f"{SEED}:same-run-path:{i}")
            cpus = rng.choice([8, 16, 28])
            runs = with_meta("--path-verdict", [gen_path(rng, 5, 0, cpus=cpus), gen_path(rng, 5, 1, cpus=cpus)], 5, rng)
            return Case(self.folder, "--path-verdict", runs, 5, render_path, expect_path)
        self.check("path", make)


class SweepTest(unittest.TestCase):
    """(2') Quét có hệ thống (b9 fix3): đột biến ngẫu nhiên hiếm khi chạm một trường hiếm với giá trị đúng kiểu (vd. `cap1`
    của `ip9sum`, `verts` của dòng `tess` `result=err`), nên lỗi cũ ở đó không bị bắt (bảng "tái tạo lỗi cũ"). Ở đây MỌI
    lớp trường (loại dòng × kết quả ok/err × trường, và mọi cột ảnh chụp) bị thay bằng mọi giá trị gần đúng của
    `near_values` trên một dòng chọn ngẫu nhiên; mô hình làm đáp án, định luật như MutationTest."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def test_path(self):
        import copy
        tally, classes = Tally(), set()
        for i in range(max(1, round(2 * SCALE))):
            rng = random.Random(f"{SEED}:path-sweep:{i}")
            case = Case(self.folder, "--path", with_meta("--path", [gen_path(rng, 5, 0, knobs=rng.random())], 5,
                                                         random.Random(f"{SEED}:path-sweep-meta:{i}")), 5,
                        render_path, expect_path)
            self.assertEqual(case.base["sig"], case.want, f"log gốc {i}")
            for cls, places in sorted(sweep_classes(case.runs[0]).items()):
                classes.add(cls)
                r, area, k = rng.choice(places)
                sec, f = case.runs[0]["rounds"][r][area][k]
                name = cls[3]
                for tok in near_values(name, f[name]):
                    runs = copy.deepcopy(case.runs)
                    runs[0]["rounds"][r][area][k][1][name] = tok
                    field_check(case, runs, (sec, name), f"quét {i}: vòng {r} {sec} dòng {k}: {name}={tok!r}", tally,
                                "quét")
            for r in range(5):
                for kind in (0, 1):
                    s = case.runs[0]["snaps"][r][kind]
                    for field in ("load", "up", "up2", "cpu", "tree"):
                        cols = range(len(s[field])) if field in ("cpu", "tree") else [None]
                        for j in cols:
                            old = s[field] if j is None else s[field][j]
                            for tok in near_values(field, old):
                                runs = copy.deepcopy(case.runs)
                                t = runs[0]["snaps"][r][kind]
                                if j is None:
                                    t[field] = tok
                                else:
                                    t[field][j] = tok
                                cls = (("snap", "tree:start0") if (field, r, kind) == ("tree", 0, 0) else
                                       ("snap", field))
                                field_check(case, runs, cls, f"quét {i}: vòng {r} {'start' if kind == 0 else 'done'} "
                                            f"{field}{'' if j is None else [j]}={tok!r}", tally, "quét")
        total = sum(tally.n.values())
        _report(f"[test_property] quét path: {len(classes)} lớp trường, {total} biến đổi, vi phạm {len(tally.problems)}, "
                f"tốt lên hợp lệ (LEGIT_BETTER) {tally.legit}")
        self.assertEqual(tally.problems[:8], [])

    def test_meta(self):
        """b9 fix5: MỌI khoá KIT_META × MỌI giá trị của `meta_values` (biên, giá trị hợp lệ khác, dạng gần đúng) và mọi
        biến đổi cấu trúc của dòng (đổi tên, bỏ, nhân đôi khoá, khoá lạ, đảo thứ tự, bỏ cả dòng), ở cả năm chế độ và trên
        TỪNG lượt của kết luận hai lượt. Mô hình làm đáp án; định luật: từ chối hay đúng kết luận gốc (metadata không vào số
        đo nên không biến đổi nào được đổi kết luận, càng không được làm nó tốt lên)."""
        import copy
        tally, kept, rejected = Tally(), 0, 0
        rng = random.Random(f"{SEED}:meta-sweep")
        bases = [("--verdict", [gen_abba(rng, 8, 0), gen_abba(rng, 8, 1)], 8, render_abba, expect_abba),
                 ("--verdict-one", [gen_abba(rng, 8, 0)], 8, render_abba, expect_abba),
                 ("--gauge", [gen_abba(rng, 4, 0, gauge=True)], 4, render_abba, expect_abba),
                 ("--path", [gen_path(rng, 5, 0)], 5, render_path, expect_path),
                 ("--path-verdict", [gen_path(rng, 5, 0), gen_path(rng, 5, 1)], 5, render_path, expect_path)]
        for mode, runs, rounds, render, expect in bases:
            case = Case(self.folder, mode, with_meta(mode, runs, rounds, rng), rounds, render, expect)
            self.assertEqual(case.base["sig"], case.want, mode)
            for t in range(len(case.runs)):
                pairs = case.runs[t]["meta"]
                edits = []
                for j, (key, old) in enumerate(pairs):
                    vrng = random.Random(f"{SEED}:meta-sweep:{mode}:{t}:{key}")
                    for tok in dict.fromkeys(meta_values(vrng, key, old, pairs)):
                        edits.append((key, f"{key}={tok!r}", lambda p, j=j, tok=tok: p[:j] + [[p[j][0], tok]] + p[j + 1:]))
                    edits += [(key, f"đổi tên {key}", lambda p, j=j: p[:j] + [[p[j][0] + "x", p[j][1]]] + p[j + 1:]),
                              (key, f"bỏ {key}", lambda p, j=j: p[:j] + p[j + 1:]),
                              (key, f"nhân đôi {key}", lambda p, j=j: p[:j + 1] + [list(p[j])] + p[j + 1:])]
                edits += [("extra", "khoá lạ", lambda p: p + [["extra", "1"]]),
                          ("order", "đảo thứ tự", lambda p: [list(x) for x in reversed(p)]),
                          ("line", "bỏ cả dòng", lambda p: None)]
                for key, descr, fn in edits:
                    new = copy.deepcopy(case.runs)
                    new[t]["meta"] = fn(copy.deepcopy(pairs))
                    field_check(case, new, ("meta", key), f"quét metadata {mode} lượt {t + 1}: {descr}", tally,
                                "metadata")
                    if tally.last["code"] == 2:
                        rejected += 1
                    else:
                        kept += 1
        total = sum(tally.n.values())
        _report(f"[test_property] quét metadata: {total} biến đổi ({rejected} từ chối, {kept} đúng kết luận gốc), vi phạm "
                f"{len(tally.problems)}")
        self.assertEqual(tally.problems[:8], [])
        self.assertGreater(kept, 0)
        self.assertGreater(rejected, kept)


if __name__ == "__main__":
    unittest.main()
