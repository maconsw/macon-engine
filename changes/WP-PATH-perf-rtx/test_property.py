"""Kiểm thuộc tính của parse.py (đường đo GPU thật WP-PATH b9, issue #177): mô hình tham chiếu ngẫu nhiên và đột biến
hoá, theo cách của `changes/WP-PATH-perf/test_property.py`.

1. Bộ sinh log hợp lệ có đáp án biết trước, ĐỘC LẬP với run.py, fake_frame_report.py và parse.py (chỉ dùng chung lịch
   `kitlib.schedule`, mã hoá `kitlib.enc` và băm kit: lịch được kiểm riêng với nguồn frame_report ở test_run.py): mỗi
   log là một CẤU TRÚC (tải ngoài từng vòng, từng mẫu GPU của từng (vòng, cấu hình, cảnh), cờ hợp lệ, số `encode` của
   phần `hit`/`miss`) rồi mới in ra văn bản đúng dạng của driver (ảnh chụp CPU tính ngược từ tải ngoài đã chọn, băm
   stdout tự tính). Đáp án
   là của MÔ HÌNH THAM CHIẾU viết lại từ đặc tả số liệu (đầu parse.py): đọc cấu trúc, có trung vị, phân vị hạng gần
   nhất và cách làm tròn của riêng nó, không gọi hàm nào của parse.py. Parser phải cho đúng mọi dòng `RTX_DATA` của khoá
   GPU, mọi `RTX_ROW`, `RTX_VERDICT`, `VERDICT=` và mã thoát của mô hình. Parser chỉ kết luận MỘT hàng, `gpu_chart_10k` (khoá `Off:H3`,
   `changes/WP-PATH.md` mục 7.1); mọi khoá khác mang nhãn `CHƯA_ĐĂNG_KÝ`. Giá trị được chọn quanh 0,5 ms và quanh tải 1,0 lõi (cả đúng 1,0) để chạm
   biên của phép lọc vòng sạch.
2. Đột biến ở mức cấu trúc (một mẫu GPU, một cờ, tải một vòng): mô hình tính lại, parser phải khớp.
3. Đột biến ở mức văn bản (xoá, nhân đôi, hoán đổi hai dòng liền nhau, cắt cụt): mọi biến đổi đụng dòng máy đọc phải bị
   TỪ CHỐI (mã 2); không lần chạy nào được có lỗi nội bộ (Traceback) hay mã khác 0/1/2.

Seed cố định, đổi bằng `RTX_PROP_SEED`; số log: `RTX_PROP_SCALE` (hệ số, mặc định 1).
Chạy từ gốc repo: python3 -m unittest discover -s changes/WP-PATH-perf-rtx -p "test_*.py"
"""

import contextlib
import hashlib
import io
import os
import random
import re
import sys
import tempfile
import unittest
from fractions import Fraction as Fr

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import kitlib as K  # noqa: E402
import parse as P  # noqa: E402

SEED = int(os.environ.get("RTX_PROP_SEED", "20261221"))
SCALE = float(os.environ.get("RTX_PROP_SCALE", "1"))

# --- Hằng của mô hình (viết lại từ đăng ký, không đọc parse.py) -------------------------------------------------------
LOAD = Fr(1)
MIN_SAMPLES = 3
MODES = ["Off", "X4", "Auto"]
SCENES = ["blank", "H1", "H2", "H3"]
UNREG, OK3, SHORT = "CHƯA_ĐĂNG_KÝ", "ĐỦ_3_VÒNG", "THIẾU_VÒNG"
ROWS = ["gpu_chart_10k", "gpu_chart_10k_msaa", "gpu_path_modes", "cpu_path_modes"]
# Tiêu chí đăng ký của `gpu_chart_10k` (7.1, 2026-12-22), viết lại ở đây.
PASS, FAIL, INSUF = "ĐẠT", "KHÔNG_ĐẠT", "CHƯA_ĐỦ_DỮ_LIỆU"
CHART_NS = 500_000
# Khoá GPU của từng hàng (đặc tả ở đầu parse.py): (cấu hình, cảnh, Δ so blank).
GPU_ROWS = {
    "gpu_chart_10k": [("Off", "H3", False), ("Off", "H3", True)],
    "gpu_chart_10k_msaa": [("X4", "H3", False), ("X4", "H3", True), ("Auto", "H3", False), ("Auto", "H3", True)],
    "gpu_path_modes": [(m, s, d) for m in MODES for s, d in (("blank", False), ("H1", False), ("H2", False),
                                                             ("H1", True), ("H2", True))],
}
NCPU = 8
ROUND_WALL = 30 * 10**9  # ns
TICKS = ROUND_WALL // 100
HIT_V = {"base": "0", "H1": "6400", "H2": "10000", "H3": "-"}
HIT_P = {"base": 0, "H1": 100, "H2": 1, "H3": 1}
MISS = {"stroke1k": 1000, "stroke10k": 10000, "stroke100k": 99999}
BURSTS = {"B1": (100, "1", 3), "B2": (100, "1", 2), "B3": (100, "2", 4)}


def median(xs):
    s = sorted(xs)
    n = len(s)
    return s[n // 2] if n % 2 else Fr(s[n // 2 - 1] + s[n // 2], 2)


def rank50(xs):
    s = sorted(xs)
    k = (50 * len(s) + 99) // 100
    return s[max(k, 1) - 1]


def rank(xs, p):
    s = sorted(xs)
    k = -(-p * len(s) // 100)
    return s[max(k, 1) - 1]


def tenth(x):
    """Một chữ số thập phân, làm tròn nửa ra xa 0 trên giá trị đúng; giữ dấu `-` của số âm tròn về 0."""
    x = Fr(x)
    a = abs(x) * 10
    q = (2 * a.numerator + a.denominator) // (2 * a.denominator)
    return ("-" if x < 0 else "") + f"{q // 10}.{q % 10}"


# --- Bộ sinh ---------------------------------------------------------------------------------------------------------


def gen_run(rng, label, centre):
    """Cấu trúc một lượt: tải mỗi vòng, mẫu GPU, cờ, số CPU."""
    run = {"label": label, "load": [], "gpu": {}, "valid": {}, "hit": {}, "miss": {}, "seed": rng.random()}
    for r in range(K.ROUNDS):
        run["load"].append(rng.choice([Fr(0), Fr(1, 5), Fr(99, 100), Fr(1), Fr(3, 2), Fr(1, 10)]))
        for mode in MODES:
            for s in SCENES:
                base = {"blank": 30_000, "H1": 60_000, "H2": 50_000, "H3": centre[mode]}[s]
                c = base + rng.choice([-40_000, -2_000, 0, 0, 1, 2_000, 40_000]) if s == "H3" else base
                spread = rng.choice([0, 0, 500, 20_000])
                run["gpu"][(r, mode, s)] = [max(0, c + rng.randint(-spread, spread)) for _ in range(200)]
                run["valid"][(r, mode, s)] = rng.random() > 0.08
            for s in ("base", "H1", "H2", "H3"):
                run["hit"][(r, mode, s)] = rng.randint(100_000, 400_000)
            for c in MISS:
                run["miss"][(r, mode, c)] = (rng.randint(40_000, 3_000_000), rng.randint(10_000, 30_000))
    return run


def gpu_line(run, r, mode, s):
    ns = run["gpu"][(r, mode, s)]
    valid = run["valid"][(r, mode, s)]
    f = [("scene", s), ("msaa", mode), ("round", r), ("width", 1920), ("height", 1080), ("scale", "1.5"),
         ("warmup", 5), ("frames", 200), ("samples", 200), ("warmup_excluded", 5), ("drained", 0),
         ("gpu_p50_ns", rank50(ns)), ("gpu_min_ns", min(ns)), ("gpu_max_ns", max(ns)),
         ("gpu_ns", ",".join(map(str, ns))), ("cpu_p50_ns", 1000), ("paths", {"blank": 0, "H1": 100}.get(s, 1)),
         ("primitives", 1), ("batches", 1), ("passes", 1), ("instance_bytes", 64), ("skipped_frames", 0),
         ("degraded_frames", 0), ("samples_dropped", 0), ("untimed_passes", 0 if valid else 1), ("paths_dropped", 0)]
    return "PATHG gpu " + " ".join(f"{k}={v}" for k, v in f)


CONFIG_NAME = "NVIDIA GeForce RTX 5060"
# SHA-256 của `rustc -Vv` + `cargo -V` mà dòng VERDICT ghi (`rustc`, `cargo` của `render`), tính độc lập với parser.
TOOLCHAIN = hashlib.sha256(b"rustc\ncargo\n").hexdigest()


def config(kind, mode):
    """Dòng `PATHG config` của `frame_report`: tên adapter do bộ vẽ báo, backend không xác minh."""
    return f"PATHG config mode={kind} msaa={mode} adapter={K.enc(CONFIG_NAME)} backend=unverified software_flag=0"


def path_stdout(run, r, mode):
    out = [f"## path (WP-PATH b9): 60 khung x 1 vòng, mức Timings, đích 1280x720 dp, adapter {CONFIG_NAME}", "",
           config("path", mode)]
    for k in range(4):
        s = ["base", "H1", "H2", "H3"][(k + r) % 4]
        out.append(f"PATHM hit scene={s} round={r} paths={HIT_P[s]} verts={HIT_V[s]} frames=60 "
                   f"encode_p50_ns={run['hit'][(r, mode, s)]} upload_p50_ns=1 render_p50_ns=1 instance_bytes="
                   f"{100 + 7 * HIT_P[s]} bytes_uploaded=1 buffers=1 batches=1 passes=1 dropped=0")
    for c, lines in MISS.items():
        for kind in (["miss", "hit"] if r % 2 == 0 else ["hit", "miss"]):
            rej = c == "stroke100k"
            enc = run["miss"][(r, mode, c)][0 if kind == "miss" else 1]
            bad = 60 if rej else 0
            out.append(f"PATHM miss case={c} kind={kind} round={r} lines={lines} segments={lines + 1} frames=60 "
                       f"encode_p50_ns={enc} render_p50_ns=1 errors={bad} budget_errors={bad} dropped={bad} "
                       f"instance_bytes=0")
    out.append(f"PATHM reject scenario=B4 round={r} paths=10 frames=60 encode_p50_ns=1 render_p50_ns=1 errors=60 "
               f"budget_errors=60 dropped=600")
    for s, (paths, scale, frames) in BURSTS.items():
        # Bộ vẽ của `headless::run`: không có tên qua API công khai ⇒ không có bằng chứng định danh.
        out.append(f"PATHG burst scenario={s} adapter=unverified backend=unverified")
        for b in (0, 1):
            for f in range(1, frames + 1):
                out.append(f"PATHM bframe scenario={s} scale={scale} burst={b} frame={f} frame_ns=1 encode_ns=1 "
                           f"upload_ns=1 deferred={0 if f == frames else 10} dropped=0 instance_bytes=1 "
                           f"outcome=Presented")
        for b in (0, 1):
            out.append(f"PATHM bsum scenario={s} burst={b} paths={paths} frames={frames} app_requested=0")
    out.append("PATHM done")
    return out


def gpu_stdout(run, r, mode):
    out = [config("path-gpu", mode), f"## path-gpu (WP-PATH b9, GPU thật): adapter {CONFIG_NAME}", ""]
    for k in range(4):
        out.append(gpu_line(run, r, mode, SCENES[(k + r) % 4]))
    out.append("PATHG done")
    return out


def render(run, started, ended=None):
    """Văn bản log của một lượt (dạng driver), ảnh chụp tính ngược từ tải đã chọn; chạy trong khoá đúng thẻ."""
    ended = ended or started.replace(":00:00Z", ":30:00Z")  # nửa giờ sau: P1 01:00–01:30, P2 02:00–02:30
    tag = K.enc(f"gpu-prop-{run['label']} 10:00:00 pid=1")
    meta = {"meta": 1, "kind": "measure", "run": run["label"], "rounds": 5, "modes": "Off,X4,Auto", "frames": 60,
            "seconds": "-",
            "head": "b" * 40, "tree": "a" * 40, "tree_clean": 1, "kit": K.kit_hash(), "linux_parse": P.LINUX_PARSE_SHA256,
            "workload": "c" * 64, "bin": "e" * 64, "fake": 0, "counters": "windows", "host": "may", "os": "Windows",
            "python": "3", "cpu_name": "cpu", "ncpu": NCPU, "rustc": "rustc", "cargo": "cargo", "power_plan": "x", "ac_power": 1,
            "expect_adapter": K.enc("RTX 5060"), "lock": tag, "lock_tag": tag, "target_dir": "t", "wgpu_backend": "-", "started": started}
    out = ["RTX_META " + " ".join(f"{k}={v}" for k, v in meta.items())]
    check = [config("path-gpu", "Off"), "PATHG done"]
    out.append(f"ADAPTER_CHECK begin argv={K.enc('fr path-gpu --adapter-only --msaa off')}")
    out += check
    out.append(f"ADAPTER_CHECK end exit=0 stdout_sha256={sha(check)}")
    out.append("OTHERS_START=0 names=-")
    out.append(f"LOCK_CHECK phase=start tag={tag}")
    wall, idle, kernel, user, self_, children = 10**12 + int(run["seed"] * 10**9), 10**9, 2 * 10**9, 10**9, 10**6, 0
    for r in range(K.ROUNDS):
        out.append(snap(r, "start", wall, idle, kernel, user, self_, children))
        cpu_round = 0
        for i, (mode, kind) in enumerate(K.schedule(r)):
            frames = " --frames 60" if kind == "path" else ""
            argv = f"fr {kind} --rounds 1{frames} --first-round {r} --msaa {K.MODE_FLAG[mode]}"
            out.append(f"=== round {r} run {i} mode {mode} kind {kind} argv={K.enc(argv)}")
            body = path_stdout(run, r, mode) if kind == "path" else gpu_stdout(run, r, mode)
            out += body
            cpu = 1_000_000 + i
            cpu_round += cpu
            out.append(f"RUN_END round={r} run={i} mode={mode} kind={kind} exit=0 timeout=0 cpu={cpu} wall_ns=5 "
                       f"stdout_lines={len(body)} final_newline=1 stdout_sha256={sha(body)} stderr_lines=0")
        # Δtổng = ncpu · Δt; Δbusy = Δcây + tải · Δt (đơn vị 100 ns).
        dtree = cpu_round + 1000
        dbusy = dtree + int(run["load"][r] * TICKS)
        dtotal = NCPU * TICKS
        wall += ROUND_WALL
        self_ += 1000
        children += cpu_round
        idle += dtotal - dbusy
        kernel += (dtotal - dbusy) + dbusy // 2
        user += dbusy - dbusy // 2
        out.append(snap(r, "done", wall, idle, kernel, user, self_, children))
        out.append(f"NVSMI phase=round{r} ok=0 text=-")
        out.append(f"LOCK_CHECK phase=round{r} tag={tag}")
        wall += 10**9
    out += ["OTHERS_END=0 names=-", f"LOCK_CHECK phase=end tag={tag}", f"RTX_END status=ok ended={ended}"]
    return ("\n".join(out) + "\n").encode("utf-8")


def snap(r, kind, wall, idle, kernel, user, self_, children, ncpu=NCPU):
    return (f"== round {r} {kind} wall_ns={wall} idle={idle} kernel={kernel} user={user} self={self_} "
            f"children={children} ncpu={ncpu}")


def sha(lines):
    return hashlib.sha256("".join(x + "\n" for x in lines).encode("utf-8")).hexdigest()


def tree_check_text(host="may", os_="Windows", python="3", head="b" * 40, tree="a" * 40,
                    started="2026-12-20T00:00:00.000000Z", ended="2026-12-20T00:02:00.000000Z",
                    left=("2026-12-20T00:02:01.000000Z", "2026-12-20T00:02:03.000000Z")):
    """Bằng chứng bước 6 đạt, đúng kit này; `host`, `os_`, `python` đã mã hoá; `left`: giờ bắt đầu, xong của lệnh tìm tiến trình còn sót."""
    lines = [f"TREE_META kit={K.kit_hash()} head={head} tree={tree} platform=win32 host={host} os={os_} python={python} "
             f"started={started}"]
    lines += [f"TREE_CHECK {name} ok" for name in K.TREE_CHECK_NAMES]
    lines += [f"TREE_CHECK_ALL ok platform=win32 ended={ended}", "mã=0",
              "LEFTOVER_ALL none mark=rtx-tree- left=0 unclear=0 total=300 unreadable=120 platform=win32 "
              f"started={left[0]} ended={left[1]}"]
    return "\n".join(lines) + "\n"


EVIDENCE = {}


def tree_args(log):
    """`["--tree-check", <tệp>]` đạt cho máy, HEAD và tree ghi ở dòng đầu của `log` (test của những ô khác đi qua cổng
    [tree.gate])."""
    try:
        with open(log, encoding="utf-8", errors="replace") as f:
            first = f.readline()
    except OSError:
        first = ""
    key = []
    for name, default in (("host", "may"), ("os", "Windows"), ("python", "3"), ("head", "b" * 40), ("tree", "a" * 40)):
        m = re.search(rf" {name}=(\S+)", first)
        key.append(m.group(1) if m else default)
    if tuple(key) not in EVIDENCE:
        EVIDENCE[tuple(key)] = write(f"tree-{len(EVIDENCE)}.txt", tree_check_text(*key).encode("utf-8"))
    return ["--tree-check", EVIDENCE[tuple(key)]]


def gauge_text(host="may", cpu_name="cpu", ncpu=NCPU, os_="Windows", python="3", head="b" * 40, tree="a" * 40):
    """Log thước đo THẬT hợp lệ (fake=0, 10 s mỗi lần chạy busy như đăng ký), mọi vòng trong dải; `host`, `cpu_name`
    (đã mã hoá), `ncpu` để khớp [gauge.pair], `head`, `tree` để khớp [tree.gate] với log của test khác."""
    meta = ("RTX_META meta=1 kind=gauge run=G rounds=6 modes=- frames=- seconds=10.0 head=" + head
            + " tree=" + tree + " tree_clean=1 kit=" + K.kit_hash() + " linux_parse=" + P.LINUX_PARSE_SHA256
            + f" workload=- bin=- fake=0 counters=windows host={host} os={os_} python={python} cpu_name={cpu_name} "
            f"ncpu={ncpu} rustc=rustc cargo=cargo power_plan=x ac_power=1 expect_adapter=x lock=- lock_tag=- target_dir=t "
            "wgpu_backend=- started=2026-12-21T00:00:00Z")
    out = [meta, "OTHERS_START=0 names=-"]
    wall, idle, kernel, user, children = 10**12, 10**9, 2 * 10**9, 10**9, 0
    for r, k in enumerate(K.GAUGE_SPINNERS):
        out.append(f"== round {r} spinners {k}")
        out.append(snap(r, "start", wall, idle, kernel, user, 0, children, ncpu))
        body = [f"BUSY seconds=10.0 loops=5 elapsed_ns={10**10 + 1234 + r}"]
        out.append(f"=== round {r} run 0 mode - kind busy argv=x")
        out += body
        cpu = TICKS // 3
        out.append(f"RUN_END round={r} run=0 mode=- kind=busy exit=0 timeout=0 cpu={cpu} wall_ns={10**10 + 90_000_000} "
                   f"stdout_lines=1 final_newline=1 stdout_sha256={sha(body)} stderr_lines=0")
        dbusy = cpu + k * TICKS + TICKS // 20
        dtotal = ncpu * TICKS
        wall += ROUND_WALL
        children += cpu
        idle += dtotal - dbusy
        kernel += (dtotal - dbusy) + dbusy // 2
        user += dbusy - dbusy // 2
        out.append(snap(r, "done", wall, idle, kernel, user, 0, children, ncpu))
        wall += 10**9
    out += ["OTHERS_END=0 names=-", "RTX_END status=ok ended=2026-12-21T00:05:00Z"]
    return ("\n".join(out) + "\n").encode("utf-8")


# --- Mô hình tham chiếu ----------------------------------------------------------------------------------------------


def model_chart(run):
    """Kết luận một lượt của `gpu_chart_10k`: quy tắc hàng thời gian của 7.1 trên p50 từng vòng dùng được."""
    p50 = [rank50(run["gpu"][(r, "Off", "H3")]) for r in range(K.ROUNDS)
           if run["load"][r] < LOAD and run["valid"][(r, "Off", "H3")]]
    if len(p50) < MIN_SAMPLES:
        return INSUF
    if median(p50) <= CHART_NS:
        return PASS
    return FAIL if min(p50) > CHART_NS else INSUF


def model_pair(a, b):
    return a if a == b else INSUF


def row_label(run, row):
    return model_chart(run) if row == "gpu_chart_10k" else UNREG


def model_run(run):
    """`({hàng: tình trạng số liệu}, [dòng RTX_DATA của mọi khoá GPU])` của một lượt."""
    clean = [r for r in range(K.ROUNDS) if run["load"][r] < LOAD]
    rows, lines = {}, []
    for row, keys in GPU_ROWS.items():
        enough = True
        for mode, scene, delta in keys:
            used = [r for r in clean if run["valid"][(r, mode, scene)]
                    and (not delta or run["valid"][(r, mode, "blank")])]
            p50 = {r: rank50(run["gpu"][(r, mode, scene)]) for r in used}
            if delta:
                vals = [p50[r] - rank50(run["gpu"][(r, mode, "blank")]) for r in used]
                pooled, name = None, f"{mode}:{scene}-blank"
            else:
                vals = [p50[r] for r in used]
                pooled, name = [x for r in used for x in run["gpu"][(r, mode, scene)]], f"{mode}:{scene}"
            n = len(vals) if pooled is None else len(pooled)
            pct = [tenth(rank(pooled, p)) if pooled else "-" for p in (50, 95, 99)]
            rv = [tenth(median(vals)), tenth(min(vals)), tenth(max(vals))] if vals else ["-"] * 3
            label = model_chart(run) if name == "Off:H3" and row == "gpu_chart_10k" else UNREG
            lines.append(f"RTX_DATA run={run['label']} row={row} key={name} label={label} used={len(used)}/{K.ROUNDS} "
                         f"n={n} p50={pct[0]} p95={pct[1]} p99={pct[2]} round_median={rv[0]} round_min={rv[1]} "
                         f"round_max={rv[2]} det=0")
            enough = enough and len(used) >= MIN_SAMPLES
        rows[row] = OK3 if enough else SHORT
    # Bộ sinh không có `dropped` hay `-` ở `hit`, `miss` stroke1k/10k luôn sạch: mỗi vòng sạch là một mẫu của mọi khoá CPU.
    rows["cpu_path_modes"] = OK3 if len(clean) >= MIN_SAMPLES else SHORT
    return rows, lines


# --- Chạy parser -----------------------------------------------------------------------------------------------------

TMP = tempfile.TemporaryDirectory()


def parse(*args):
    buf, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(err):
        code = P.main(["parse.py", *args, *tree_args(args[1])])
    return code, buf.getvalue(), err.getvalue()


def write(name, data):
    path = os.path.join(TMP.name, name)
    with open(path, "wb") as f:
        f.write(data)
    return path


class ModelTest(unittest.TestCase):
    def test_random_runs_match_the_model(self):
        rng = random.Random(SEED)
        g = write("g.log", gauge_text())
        with open(tree_args(g)[1], "rb") as f:
            evidence = hashlib.sha256(f.read()).hexdigest()
        for case in range(max(1, int(30 * SCALE))):
            centre = {m: rng.choice([400_000, 480_000, 500_000, 520_000, 540_000, 600_000]) for m in MODES}
            a, b = gen_run(rng, "P1", centre), gen_run(rng, "P2", centre)
            pa = write("a.log", render(a, "2026-12-21T01:00:00Z"))
            pb = write("b.log", render(b, "2026-12-21T02:00:00Z"))
            code, out, err = parse("--verdict", pa, pb, "--gauge", g)
            with self.subTest(case=case):
                self.assertEqual(code, 0, out + err)
                self.assertNotIn("Traceback", err)
                (ma, la), (mb, lb) = model_run(a), model_run(b)
                for line in la + lb:
                    self.assertIn(line + "\n", out)
                for row in ROWS:
                    self.assertIn(f"RTX_ROW run=P1 row={row} label={row_label(a, row)} data={ma[row]}\n", out, row)
                    self.assertIn(f"RTX_ROW run=P2 row={row} label={row_label(b, row)} data={mb[row]}\n", out, row)
                both = model_pair(model_chart(a), model_chart(b))
                self.assertIn(f"RTX_VERDICT row=gpu_chart_10k label={both} p1={model_chart(a)} p2={model_chart(b)}\n", out)
                for row in ROWS[1:]:
                    self.assertIn(f"RTX_VERDICT row={row} label={UNREG} p1={ma[row]} p2={mb[row]}\n", out)
                self.assertIn(f"VERDICT={both} concluded=gpu_chart_10k data_only={','.join(ROWS[1:])} "
                              f"adapter={K.enc(CONFIG_NAME)} identity=renderer_name backend=unverified wgpu_backend=- "
                              f"burst_identity=none head={'b' * 40} "
                              f"tree={'a' * 40} workload={'c' * 64} bin={'e' * 64} toolchain={TOOLCHAIN} tree_check={evidence}\n", out)

    def test_structural_mutations_follow_the_model(self):
        rng = random.Random(SEED + 1)
        for case in range(max(1, int(30 * SCALE))):
            run = gen_run(rng, "P1", {m: rng.choice([450_000, 500_000, 550_000]) for m in MODES})
            r, mode = rng.randrange(K.ROUNDS), rng.choice(MODES)
            what = rng.choice(["sample", "valid", "load"])
            if what == "sample":
                s = rng.choice(SCENES)
                ns = run["gpu"][(r, mode, s)]
                ns[rng.randrange(len(ns))] = rng.choice([0, 499_999, 500_000, 500_001, 10**7])
            elif what == "valid":
                run["valid"][(r, mode, rng.choice(SCENES))] ^= True
            else:
                run["load"][r] = rng.choice([Fr(99, 100), Fr(1), Fr(101, 100)])
            code, out, err = parse("--run", write("s.log", render(run, "2026-12-21T01:00:00Z")))
            with self.subTest(case=case, what=what):
                self.assertEqual(code, 0, out + err)
                rows, lines = model_run(run)
                for line in lines:
                    self.assertIn(line + "\n", out)
                for row, v in rows.items():
                    self.assertIn(f"RTX_ROW run=P1 row={row} label={row_label(run, row)} data={v}\n", out)


def chart_run(label, p50):
    """Một lượt mà mọi vòng sạch; p50 `Off:H3` của vòng r là `p50[r]`, None là vòng có mẫu không hợp lệ."""
    run = gen_run(random.Random(f"{SEED}-{label}"), label, {m: 400_000 for m in MODES})
    run["load"] = [Fr(0)] * K.ROUNDS
    run["valid"] = dict.fromkeys(run["valid"], True)
    for r, ns in enumerate(p50):
        run["gpu"][(r, "Off", "H3")] = [ns or 0] * 200
        run["valid"][(r, "Off", "H3")] = ns is not None
    return run


class ChartCriterionTest(unittest.TestCase):
    """Bảng quyết định của 7.1 cho `gpu_chart_10k` (ngưỡng 0,5 ms, đăng ký 2026-12-22), đáp án chép tay."""

    OK, BAD, HIGH = [400_000] * 5, [600_000] * 5, 500_001
    ONE_RUN = [
        ([400_000] * 5, PASS),
        ([500_000] * 5, PASS),
        ([HIGH] * 5, FAIL),
        ([400_000, 500_000, 500_000, 900_000, 900_000], PASS),
        ([500_000, HIGH, HIGH, HIGH, HIGH], INSUF),
        ([600_000, 600_000, 600_000, None, None], FAIL),
        ([400_000, 400_000, 400_000, None, None], PASS),
        ([400_000, 400_000, None, None, None], INSUF),
        ([600_000, 600_000, None, None, None], INSUF),
    ]

    def verdict(self, a, b):
        g = write("chart-g.log", gauge_text())
        pa = write("chart-a.log", render(chart_run("P1", a), "2026-12-21T01:00:00Z"))
        pb = write("chart-b.log", render(chart_run("P2", b), "2026-12-21T02:00:00Z"))
        code, out, err = parse("--verdict", pa, pb, "--gauge", g)
        self.assertEqual(code, 0, out + err)
        return out

    def test_one_run(self):
        for p50, want in self.ONE_RUN:
            with self.subTest(p50=p50):
                out = self.verdict(p50, self.OK)
                self.assertRegex(out, rf"RTX_ROW run=P1 row=gpu_chart_10k label={want} data=")
                self.assertRegex(out, rf"RTX_DATA run=P1 row=gpu_chart_10k key=Off:H3 label={want} ")
                self.assertRegex(out, r"RTX_DATA run=P1 row=gpu_chart_10k key=Off:H3-blank label=CHƯA_ĐĂNG_KÝ ")

    def test_two_runs(self):
        short = [400_000, None, None, None, None]
        for a, b, want in [(self.OK, self.OK, PASS), (self.BAD, self.BAD, FAIL), (self.OK, self.BAD, INSUF),
                           (self.BAD, self.OK, INSUF), (self.OK, short, INSUF), (short, self.BAD, INSUF),
                           (short, short, INSUF)]:
            with self.subTest(a=a, b=b):
                out = self.verdict(a, b)
                self.assertRegex(out, rf"(?m)^RTX_VERDICT row=gpu_chart_10k label={want} p1=")
                self.assertRegex(out, rf"(?m)^VERDICT={want} concluded=gpu_chart_10k data_only=gpu_chart_10k_msaa,")


class TextMutationTest(unittest.TestCase):
    def test_touching_a_machine_line_is_rejected(self):
        rng = random.Random(SEED + 2)
        base = render(gen_run(rng, "P1", {m: 300_000 for m in MODES}), "2026-12-21T01:00:00Z")
        lines = base.decode("utf-8").split("\n")[:-1]
        # Mọi dòng trừ NVSMI (tuỳ chọn, chỉ để báo cáo) mang cấu trúc: trong khối stdout thì băm khoá, ngoài khối thì là
        # dòng của driver có vị trí đăng ký.
        optional = {i for i, x in enumerate(lines) if x.startswith("NVSMI ")}
        machine = [i for i in range(len(lines)) if i not in optional]
        for case in range(max(1, int(60 * SCALE))):
            i = rng.choice(machine)
            op = rng.choice(["delete", "duplicate", "swap", "truncate"])
            new = list(lines)
            if op == "delete":
                del new[i]
            elif op == "duplicate":
                new.insert(i, new[i])
            elif op == "swap":
                j = i + 1 if i + 1 < len(new) else i - 1
                if new[i] == new[j] or j in optional:
                    continue
                new[i], new[j] = new[j], new[i]
            else:
                new = new[:i]
            code, out, err = parse("--run", write("t.log", ("\n".join(new) + "\n").encode("utf-8")))
            with self.subTest(case=case, op=op, line=lines[i][:60]):
                self.assertNotIn("Traceback", err)
                self.assertEqual(code, 2, out[-300:])

    def test_generator_baseline_is_valid(self):
        rng = random.Random(SEED + 3)
        code, out, err = parse("--run", write("ok.log", render(gen_run(rng, "P1", {m: 300_000 for m in MODES}),
                                                              "2026-12-21T01:00:00Z")))
        self.assertIn(code, (0, 1), out + err)
        code, out, err = parse("--gauge", write("gauge.log", gauge_text()))
        self.assertEqual(code, 0, out + err)
        self.assertIn("GAUGE=PASS", out)


if __name__ == "__main__":
    unittest.main()
