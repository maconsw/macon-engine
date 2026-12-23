"""Test của parse.py của kit WP-PATH b9 với dữ liệu giả. Phần ABBA, `tải_ngoài` và phép kiểm thước đo chép nguyên từ
changes/WP-MSAA-perf (test giữ nguyên để chắc phần chép không gãy); phần mới: kết luận một lượt (`--verdict-one`,
lượt `Auto`), chế độ `path` (mọi hàng đăng ký, mỗi kết luận có ca tính tay, số tất định lệch, lỗi dữ liệu), hai lượt
`path` (`--path-verdict`) và các dòng lệnh then chốt của run.sh.

Chạy từ gốc repo: python -m unittest discover -s changes/WP-PATH-perf -p "test_*.py"
"""

import ast
import builtins
import contextlib
import hashlib
import io
import itertools
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from decimal import Decimal
from unittest import mock

import parse

HERE = os.path.dirname(os.path.abspath(__file__))
FRAME = "60 primitive, 1 lượt vẽ, 1 pass, 630720 byte instance, 630720 byte tải lên"
OFF_FRAME = "0 primitive, 0 lượt vẽ, 0 pass, 0 byte instance, 0 byte tải lên"
VP_FRAME = {0: "400 primitive, 1 lượt vẽ, 1 pass, 25600 byte instance",
            4: "524 primitive, 9 lượt vẽ, 5 pass, 33536 byte instance",
            15: "865 primitive, 31 lượt vẽ, 16 pass, 55360 byte instance"}
CLK = 100
# Ca tính tay của tải_ngoài (CLK_TCK 100, Δt = 100 s):
#   Δbusy = (46000 + 0 + 500) − (1000 + 0 + 500) = 45000 tick = 450 s (idle 90000 → 290000, iowait 100 → 300 không tính)
#   Δcây  = (1 + 1 + 40100 + 100) − (1 + 1 + 100 + 100) = 40000 tick = 400 s
#   tải_ngoài = (450 − 400) / 100 = 0,5 lõi; loadavg thô 12,5 (lớn hơn LOAD nhiều) nhưng không dùng để loại.
HAND_START = "== round 0 start, loadavg 12.00 11.00 10.00 3/900 4242, uptime 1000.00 5000.00, " \
             "cpu 1000 0 500 90000 100 0 0 0, tree 1 1 100 100"
HAND_DONE = "== round 0 done, loadavg 12.50 11.10 10.00 3/900 4243, uptime 1100.00 5300.00, " \
            "cpu 46000 0 500 290000 300 0 0 0, tree 1 1 40100 100"


def run_block(label, factor, digits=6):
    """Đầu ra rút gọn của `frame_report overhead` rồi `viewports`; MỌI số đo = giá trị gốc × `factor`, nên chênh
    A/B của mọi số đo là fA / fB − 1. `digits`: số chữ số thập phân in ra (b9 fix3: test biên chính xác cần > 6)."""
    d = f".{digits}f"
    lines = ["## overhead: lưới 60x200 (12000 ô), 60 khung x 2 vòng mỗi mức, adapter giả", "",
             "| mức | render p50 ms | p95 ms | p99 ms | n | p50 so với Off | trung bình ms | trung bình so với Off |",
             "|---|---:|---:|---:|---:|---:|---:|---:|"]
    for k, level in enumerate(parse.LEVELS):
        lines.append(f"| {level} | {(30 + k) * factor:{d}} | 41.0 | 45.0 | 120 | +0.00 % | 35.0 | +0.00 % |")
    lines.append("")
    for level in parse.LEVELS:
        text = OFF_FRAME if level == "Off" else FRAME
        lines += [f"### FrameReport mức {level} (khung cuối: {text})", "",
                  "| pha | n | p50 ms | p95 ms | p99 ms | max ms |", "|---|---:|---:|---:|---:|---:|"]
        timed = level in ("Timings", "GpuTimings")
        lines.append(f"| encode | 120 | {3.5 * factor:{d}} | 3.6 | 3.7 | 3.8 |" if timed
                     else "| encode | 0 | — | — | — | — |")
        lines.append("")
    lines += ["## viewports: cảnh UI 1280x720 (400 hình) cộng M viewport, mức Timings, adapter giả", "",
              "| viewports | render p50 ms | p95 ms | p99 ms | n | encode p50 ms | encode p95 ms | encode p99 ms | n |",
              "|---|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for m in parse.VIEWPORTS:
        lines.append(f"| M={m} | {(8 + m) * factor:{d}} | {(10 + m) * factor:{d}} | 20.0 | 120 | "
                     f"{(1 + m / 10) * factor:{d}} | 1.2 | 1.3 | 120 |")
    lines.append("")
    for m in parse.VIEWPORTS:
        lines.append(f"### viewports M={m} (khung cuối: {VP_FRAME[m]})")
    lines += ["", "## viewports, mức GpuTimings: 200 khung đo sau 5 khung khởi động mỗi cảnh", "",
              "| viewports | pass | GPU p50 ms | GPU p95 ms | GPU p99 ms | n | CPU p50 ms | CPU p95 ms | CPU p99 ms | n |",
              "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for m in parse.VIEWPORTS:
        lines.append(f"| M={m} | {1 + m} | 9.0 | 9.5 | 9.9 | 200 | 1.0 | 1.1 | 1.2 | 200 |")
    return lines


def snap_rounds(rounds, external, loadavg=None, seconds=100.0, bench_cores=4.0, run=0, gap=1.0):
    """Hai dòng ảnh chụp (start, done) của mỗi vòng trong `rounds` vòng, cho `tải_ngoài` = `external(vòng)` (lõi):
    Δbusy = (external + bench) · Δt, Δcây = bench · Δt, tính bằng tick (CLK_TCK = 100). Giữa hai vòng `gap` giây
    ([snap.gap], b9 fix6: log thật 0,00..2,01 s). Bộ đếm liền nhau như máy thật (b9 fix7, [snap.span]): qua khoảng giữa
    hai vòng, Σ tick tám cột tăng đúng 28 · gap · CLK_TCK (1 tick bận, còn lại idle) và cột cây bench tăng 1 tick (shell
    run.sh `touch`; log thật ≤ 2 tick). `run`: số thứ tự lượt giả; mỗi lượt có uptime và bộ đếm `cpu` khác (hai lượt thật
    không bao giờ có chung ảnh chụp nào, b9 fix3, fix6)."""
    loadavg = loadavg or (lambda i: 0.5)
    busy, idle, tree = 10_000, 50_000 + run * 1_000, 500
    out = []
    for i in range(rounds):
        t0 = 1000.0 + run * 1_000_000.0 + i * (seconds + gap)

        def line(kind, t):
            return (f"== round {i} {kind}, loadavg {loadavg(i):.2f} 0.10 0.10 2/900 99, uptime {t:.2f} 1.00, "
                    f"cpu {busy} 0 0 {idle} 0 0 0 0, tree 3 2 {tree} 0")
        start = line("start", t0)
        # Máy giả có 28 CPU như home1: Σ tick tám cột của vòng = 28 · Δt · CLK_TCK [snap.cpus].
        dbusy = round((external(i) + bench_cores) * seconds * CLK)
        busy, idle = busy + dbusy, idle + round(28 * seconds * CLK) - dbusy
        tree += round(bench_cores * seconds * CLK)
        out.append((start, line("done", t0 + seconds)))
        ticks = round(28 * gap * CLK)
        busy, idle, tree = busy + min(1, ticks), idle + ticks - min(1, ticks), tree + 1
    return out


def kit_files(folder=HERE):
    """Danh sách `KIT_FILES` của run.sh trong `folder`."""
    with open(os.path.join(folder, "run.sh"), encoding="utf-8") as f:
        return re.search(r'(?m)^KIT_FILES="([^"]*)"$', f.read()).group(1).split()


def kit_hash(folder=HERE):
    """Băm kit theo đặc tả của `kit_meta` (run.sh): SHA-256 của các dòng `<tên> <SHA-256 của tệp>` theo `KIT_FILES`."""
    h = hashlib.sha256()
    for name in kit_files(folder):
        with open(os.path.join(folder, name), "rb") as f:
            h.update(f"{name} {hashlib.sha256(f.read()).hexdigest()}\n".encode())
    return h.hexdigest()


# Metadata giả (b9 fix5): SHA đầy đủ của A, B, công cụ, băm frame_report.rs, như `kit_meta` của run.sh ghi. Băm kit là
# băm THẬT của kit này (b9 fix6: parser đòi `kit` = kit của chính nó).
SHA_A = "a" * 39 + "1"
SHA_B = "b" * 39 + "2"
SHA_T = "c" * 39 + "3"
KIT_HASH = kit_hash()
FR_HASH = "e" * 63 + "5"
IN_HASH = "f" * 63 + "6"
OTHER_KIT = "1" * 64


def meta_line(mode="abba", config="Off", rounds=24, over=None):
    """Dòng `KIT_META` của run.sh; `over` (dict) ghi đè trường (giá trị `None` ⇒ bỏ trường đó)."""
    fields = {"meta": 2, "mode": mode, "config": config, "a": SHA_A, "b": "-" if mode == "path" else SHA_B,
              "tools": SHA_T, "kit": KIT_HASH, "fr": FR_HASH, "inputs": IN_HASH, "rounds": rounds}
    fields.update(over or {})
    return "KIT_META " + " ".join(f"{k}={v}" for k, v in fields.items() if v is not None)


def log_lines(rounds=24, factor=None, external=None, loadavg=None, spinners=None, clk=True, others=(0, 0), digits=6,
              run=0, config="Off", meta=True, gap=1.0):
    """Log giả của run.sh. `factor(vòng, nhãn, lần)` (mặc định 1), `external(vòng)` (mặc định 0,1), `loadavg(vòng)`
    (mặc định 0,5), `spinners(vòng)` (chỉ log gauge), `others` = (OTHERS_START, OTHERS_END) (b9 fix2: run.sh ghi hai dòng
    này vào log bench; `None` ⇒ không ghi dòng đó), `run`: số thứ tự lượt (uptime khác nhau giữa các lượt). Dòng đầu
    `KIT_META` (b9 fix5): MODE `gauge` khi có `spinners`, không thì `abba`, cấu hình `config`; `meta` = dict ghi đè
    trường, `None` ⇒ không có dòng (log lịch sử)."""
    factor = factor or (lambda i, w, n: 1.0)
    external = external or (lambda i: 0.1)
    loadavg = loadavg or (lambda i: 0.5)
    head = []
    if meta is not None:
        mode = "gauge" if spinners else "abba"
        head = [meta_line(mode, config, rounds, meta if isinstance(meta, dict) else None)]
    lines = (["== MODE giả"] + head + ([] if others[0] is None else [f"OTHERS_START={others[0]}"])
             + ([f"CLK_TCK {CLK}"] if clk else []))
    snaps = snap_rounds(rounds, external, loadavg, run=run, gap=gap)
    for i in range(rounds):
        seq = parse.schedule(i)
        count = {"A": 0, "B": 0, "A2": 0}
        if spinners:
            lines.append(f"== round {i} spinners {spinners(i)}")
        start, done = snaps[i]
        lines.append(start)
        for w in seq:
            count[w] += 1
            lines.append(f"=== round {i} run {w} {count[w]} order {','.join(seq)}")
            lines += run_block(w, factor(i, w, count[w]), digits)
        lines.append(done)
    if others[1] is not None:
        lines.append(f"OTHERS_END={others[1]}")
    return lines


def pattern(ab, aa):
    """Hệ số cho chênh A/B = `ab` % ở mọi vòng và chênh A/A' = +`aa` % ở vòng chẵn, −`aa` % ở vòng lẻ.
    Trên 2k vòng sạch: trung vị A/B = ab, IQR A/A' = −aa..+aa, |chênh| lớn nhất A/A' = aa (tính tay: các vị trí
    phân vị 0,25 và 0,75 rơi giữa hai giá trị bằng nhau)."""
    fa = 1 + ab / 100

    def f(i, w, n):
        if w == "B":
            return 1.0
        if w == "A":
            return fa
        return fa / (1 + (aa if i % 2 == 0 else -aa) / 100)
    return f


def write(folder, name, lines):
    path = os.path.join(folder, name)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    return path


def call(args):
    out, err = io.StringIO(), io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        code = parse.main(["parse.py"] + args)
    return code, out.getvalue(), err.getvalue()


def S(n_ab, n_aa, med_ab, q25, q75, max_aa):
    return parse.Summary(n_ab, n_aa, med_ab, q25, q75, max_aa)


class ConstantsTest(unittest.TestCase):
    def test_thresholds_are_the_registered_ones(self):
        # 7.3: ngưỡng không đổi so với changes/WP-RT1-perf/parse.py:44-45; chỉ đổi đại lượng.
        self.assertEqual((parse.NOISE, parse.LOAD, parse.BUDGET, parse.MIN_CLEAN, parse.RUNS), (0.03, 1.0, 2.0, 8, 2))
        # Đọc hằng theo TÊN (AST), không theo vị trí dòng: thêm dòng hay comment ở kit RT1 không làm đỏ test này.
        with open(os.path.join(HERE, "..", "WP-RT1-perf", "parse.py"), encoding="utf-8") as f:
            tree = ast.parse(f.read())
        rt1 = {t.id: node.value.value for node in tree.body if isinstance(node, ast.Assign)
               for t in node.targets if isinstance(t, ast.Name) and isinstance(node.value, ast.Constant)}
        self.assertEqual((rt1["NOISE"], rt1["LOAD"]), (parse.NOISE, parse.LOAD))

    def test_bound_keys_are_the_seven_render_p50(self):
        self.assertEqual(parse.BOUND, ["render:Off", "render:Counters", "render:Timings", "render:GpuTimings",
                                       "vp:render:M0", "vp:render:M4", "vp:render:M15"])
        self.assertTrue(set(parse.BOUND) <= set(parse.KEYS))


class ExternalLoadTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def loads_of(self, lines, rounds):
        path = write(self.folder, "bench.log", lines)
        return parse.load_and_check(path, rounds)[3]

    def hand_log(self, start=HAND_START, done=HAND_DONE):
        lines = log_lines(1)
        k0 = next(k for k, line in enumerate(lines) if line.startswith("== round 0 start"))
        k1 = next(k for k, line in enumerate(lines) if line.startswith("== round 0 done"))
        lines[k0], lines[k1] = start, done
        return lines

    def test_hand_computed_round(self):
        ld = self.loads_of(self.hand_log(), 1)[0]
        self.assertAlmostEqual(ld.external, 0.5, places=12)
        self.assertAlmostEqual(ld.raw, 12.5, places=12)
        self.assertAlmostEqual(ld.seconds, 100.0, places=12)
        self.assertAlmostEqual(ld.bench, 4.0, places=12)
        self.assertAlmostEqual(ld.busy, 4.5, places=12)
        self.assertFalse(parse.loaded(ld))

    def test_exactly_one_external_core_is_rejected(self):
        # Δbusy = 50000 tick = 500 s ⇒ tải_ngoài = (500 − 400) / 100 = 1,0 ≥ LOAD (loadavg thô chỉ 0,10).
        start = HAND_START.replace("loadavg 12.00", "loadavg 0.10")
        done = HAND_DONE.replace("cpu 46000", "cpu 51000").replace("loadavg 12.50", "loadavg 0.10")
        ld = self.loads_of(self.hand_log(start, done), 1)[0]
        self.assertAlmostEqual(ld.external, 1.0, places=12)
        self.assertTrue(parse.loaded(ld))

    def test_irq_softirq_steal_count_as_busy_but_iowait_does_not(self):
        # +1000 tick ở mỗi cột irq, softirq, steal (= 30 s ⇒ +0,3 lõi); +9000 tick iowait không đổi gì.
        done = HAND_DONE.replace("cpu 46000 0 500 290000 300 0 0 0", "cpu 46000 0 500 290000 9300 1000 1000 1000")
        ld = self.loads_of(self.hand_log(done=done), 1)[0]
        self.assertAlmostEqual(ld.external, 0.8, places=12)

    def test_raw_loadavg_never_rejects_a_round(self):
        # loadavg thô 20 ở mọi vòng (RT1 sẽ loại hết), tải_ngoài 0,1 ⇒ mọi vòng sạch.
        path = write(self.folder, "bench.log", log_lines(24, loadavg=lambda i: 20.0))
        code, out, err = call([path, "--rounds", "24"])
        self.assertEqual(code, 0, out + err)
        self.assertIn("Vòng tải_ngoài >= 1.0 (loại mọi số đo): 0/24", out)
        self.assertIn("| render:Off | 24 | +0.00 |", out)
        self.assertIn("| 0 | 0.100 | 20.00 |", out)

    def test_external_load_rejects_every_measure_of_the_round(self):
        path = write(self.folder, "bench.log", log_lines(24, external=lambda i: 1.0 if i in (3, 7) else 0.99))
        code, out, err = call([path, "--rounds", "24"])
        self.assertEqual(code, 0, out + err)
        self.assertIn("Vòng tải_ngoài >= 1.0 (loại mọi số đo): 2/24 (3, 7)", out)
        filtered = out.split("## A (nhánh) / B (main), đã loại vòng nhiễm")[1].split("##")[0]
        for key in parse.KEYS:
            self.assertIn(f"| {key} | 22 | +0.00 | +0.00..+0.00 | +0.00..+0.00 | 0/22 |", filtered)


class SummaryAndVerdictTest(unittest.TestCase):
    """Hàm thuần; mọi số tính tay."""

    def test_summary_by_hand(self):
        # ab sắp xếp: 0,5 1,5 2,5 3,5 ⇒ trung vị (1,5 + 2,5) / 2 = 2,0.
        # aa sắp xếp: −3 −1 0 1 2; q25 ở vị trí 4 · 0,25 = 1 ⇒ −1; q75 ở vị trí 3 ⇒ 1; |max| = 3.
        s = parse.summarize([3.5, 0.5, 2.5, 1.5], [0, 2, -3, 1, -1])
        self.assertEqual(s, S(4, 5, 2.0, -1.0, 1.0, 3))

    def test_empty_summary(self):
        self.assertEqual(parse.summarize([], []), S(0, 0, None, None, None, None))
        self.assertFalse(parse.resolved(parse.summarize([], [])))

    def test_pass(self):
        # Hai lượt: 8 vòng sạch mỗi phía, IQR A/A' đúng bằng ±2 (biên được nhận), trung vị A/B đúng +2 (≤ +2).
        s = S(8, 8, 2.0, -2.0, 2.0, 5.0)
        self.assertTrue(parse.resolved(s))
        self.assertEqual(parse.verdict([s, S(20, 20, -0.4, -1.1, 0.9, 3.0)]), parse.PASS)

    def test_fail_both_resolved_above_budget(self):
        s = S(10, 12, 2.01, -1.0, 1.0, 9.0)
        self.assertEqual(parse.verdict([s, S(8, 8, 3.5, -1.5, 1.5, 4.0)]), parse.FAIL)

    def test_fail_large_regression_over_a_wide_floor(self):
        # Không lượt nào đủ phân giải (IQR A/A' tới ±6), nhưng trung vị A/B 12 > 2 và > |A/A'| lớn nhất (8, rồi 11,9).
        s1, s2 = S(8, 8, 12.0, -6.0, 6.0, 8.0), S(9, 11, 12.0, -5.0, 5.5, 11.9)
        self.assertFalse(parse.resolved(s1) or parse.resolved(s2))
        self.assertEqual(parse.verdict([s1, s2]), parse.FAIL)

    def test_large_regression_needs_more_than_the_floor_in_both_runs(self):
        # Lượt 2: trung vị 12 bằng (không lớn hơn) |A/A'| lớn nhất ⇒ không có hồi quy lớn ⇒ chưa đủ dữ liệu.
        self.assertEqual(parse.verdict([S(8, 8, 12.0, -6.0, 6.0, 8.0), S(8, 8, 12.0, -6.0, 6.0, 12.0)]),
                         parse.INSUFFICIENT)
        # Lượt 2 chỉ có 7 vòng sạch A/A' ⇒ chưa đủ.
        self.assertEqual(parse.verdict([S(8, 8, 12.0, -6.0, 6.0, 8.0), S(8, 7, 12.0, -6.0, 6.0, 8.0)]),
                         parse.INSUFFICIENT)

    def test_insufficient_few_clean_rounds(self):
        self.assertEqual(parse.verdict([S(7, 20, 0.0, -0.5, 0.5, 1.0), S(20, 20, 0.0, -0.5, 0.5, 1.0)]),
                         parse.INSUFFICIENT)

    def test_insufficient_wide_floor(self):
        # IQR A/A' trên lớn hơn +2 một chút ở lượt 1; trung vị A/B nhỏ ⇒ không phân giải, không hồi quy lớn.
        self.assertFalse(parse.resolved(S(20, 20, 0.5, -1.0, 2.01, 3.0)))
        self.assertEqual(parse.verdict([S(20, 20, 0.5, -1.0, 2.01, 3.0), S(20, 20, 0.5, -1.0, 1.0, 3.0)]),
                         parse.INSUFFICIENT)
        self.assertEqual(parse.verdict([S(20, 20, 0.5, -2.01, 1.0, 3.0), S(20, 20, 0.5, -1.0, 1.0, 3.0)]),
                         parse.INSUFFICIENT)

    def test_insufficient_when_the_runs_disagree(self):
        self.assertEqual(parse.verdict([S(20, 20, 1.0, -1.0, 1.0, 3.0), S(20, 20, 3.0, -1.0, 1.0, 3.0)]),
                         parse.INSUFFICIENT)

    def test_verdict_needs_exactly_two_runs(self):
        with self.assertRaises(ValueError):
            parse.verdict([S(20, 20, 1.0, -1.0, 1.0, 3.0)])

    def test_overall_is_the_worst(self):
        self.assertEqual(parse.overall([parse.PASS] * 7), parse.PASS)
        self.assertEqual(parse.overall([parse.PASS] * 6 + [parse.INSUFFICIENT]), parse.INSUFFICIENT)
        self.assertEqual(parse.overall([parse.INSUFFICIENT, parse.FAIL] + [parse.PASS] * 5), parse.FAIL)


class VerdictFromLogsTest(unittest.TestCase):
    """Ba kết luận qua log đầy đủ (24 vòng, hai lượt), số tính tay từ `pattern`."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def verdict_of(self, run1, run2):
        p1 = write(self.folder, "l1.log", log_lines(24, **run1))
        p2 = write(self.folder, "l2.log", log_lines(24, run=1, **run2))
        code, out, err = call(["--verdict", p1, p2, "--rounds", "24"])
        self.assertEqual(code, 0, out + err)
        keys = dict(re.findall(r"^VERDICT_KEY (\S+)=(.+)$", out, re.M))
        self.assertEqual(sorted(keys), sorted(parse.BOUND))
        return keys, re.search(r"^VERDICT=(.+)$", out, re.M).group(1), out

    def test_pass_at_one_percent(self):
        # A/B +1 % mọi vòng, A/A' ±1 % ⇒ 24 vòng sạch, IQR −1..+1, trung vị +1 ≤ 2 ở cả hai lượt.
        run = {"factor": pattern(1.0, 1.0)}
        keys, overall, out = self.verdict_of(run, run)
        self.assertEqual(set(keys.values()), {parse.PASS})
        self.assertEqual(overall, parse.PASS)
        self.assertIn("| render:Off | 24 | +1.00 | 24 | -1.00..+1.00 | 1.00 | có |", out)

    def test_fail_at_three_percent(self):
        run = {"factor": pattern(3.0, 1.0)}
        keys, overall, _ = self.verdict_of(run, run)
        self.assertEqual(set(keys.values()), {parse.FAIL})
        self.assertEqual(overall, parse.FAIL)

    def test_fail_by_a_large_regression_over_a_wide_floor(self):
        # A/B +10 %, A/A' ±5 % ⇒ IQR −5..+5 không phân giải, nhưng 10 > 2 và 10 > 5.
        run = {"factor": pattern(10.0, 5.0)}
        keys, overall, _ = self.verdict_of(run, run)
        self.assertEqual(set(keys.values()), {parse.FAIL})

    def test_insufficient_over_a_wide_floor(self):
        # A/B +3 %, A/A' ±5 % ⇒ không phân giải, 3 < 5 ⇒ không phải hồi quy lớn.
        run = {"factor": pattern(3.0, 5.0)}
        keys, overall, _ = self.verdict_of(run, run)
        self.assertEqual(set(keys.values()), {parse.INSUFFICIENT})
        self.assertEqual(overall, parse.INSUFFICIENT)

    def test_insufficient_with_seven_clean_rounds(self):
        # 17 vòng tải_ngoài 1,5 ⇒ 7 vòng sạch < 8, dù số đẹp.
        run1 = {"factor": pattern(1.0, 1.0), "external": lambda i: 1.5 if i < 17 else 0.1}
        keys, overall, out = self.verdict_of(run1, {"factor": pattern(1.0, 1.0)})
        self.assertEqual(set(keys.values()), {parse.INSUFFICIENT})
        self.assertIn("| render:Off | 7 | +1.00 | 7 |", out)

    def test_insufficient_when_the_two_runs_disagree(self):
        keys, overall, _ = self.verdict_of({"factor": pattern(1.0, 1.0)}, {"factor": pattern(3.0, 1.0)})
        self.assertEqual(set(keys.values()), {parse.INSUFFICIENT})

    def test_noisy_pairs_leave_seven_clean_rounds(self):
        # Hai lần A chênh 4 % (> 3 %) ở 17 vòng ⇒ mọi số đo còn 7 vòng sạch ở A/B lẫn A/A'; không vòng nào bị loại
        # vì tải.
        def f(i, w, n):
            base = pattern(1.0, 1.0)(i, w, n)
            return base * (1.04 if (w == "A" and n == 2 and i < 17) else 1.0)
        keys, _, out = self.verdict_of({"factor": f}, {"factor": pattern(1.0, 1.0)})
        self.assertEqual(set(keys.values()), {parse.INSUFFICIENT})
        self.assertIn("Vòng tải_ngoài >= 1.0 (loại mọi số đo): 0/24", out)
        self.assertIn("| render:Off | 7 | +1.00 | 7 |", out)

    def test_overall_is_the_worst_key(self):
        # Chỉ p50 render của M=15 ở A và A2 nhân thêm 1,02: A/B = 1,01 · 1,02 − 1 = +3,02 % (KHÔNG ĐẠT), A/A' giữ
        # ±1 %; sáu số đo còn lại ĐẠT ⇒ kết luận chung KHÔNG ĐẠT.
        def run(run_id):
            lines = log_lines(24, factor=pattern(1.0, 1.0), run=run_id)
            label = None
            for k, line in enumerate(lines):
                h = parse.HEAD.match(line)
                if h:
                    label = h.group(2)
                m = re.match(r"^(\| M=15 \| )(\S+)( \|.*\| 20\.0 \|.*)$", line)
                if m and label in ("A", "A2"):
                    lines[k] = f"{m.group(1)}{float(m.group(2)) * 1.02:.6f}{m.group(3)}"
            return lines
        p1 = write(self.folder, "l1.log", run(0))
        p2 = write(self.folder, "l2.log", run(1))
        code, text, err = call(["--verdict", p1, p2, "--rounds", "24"])
        self.assertEqual(code, 0, text + err)
        keys = dict(re.findall(r"^VERDICT_KEY (\S+)=(.+)$", text, re.M))
        self.assertEqual(keys.pop("vp:render:M15"), parse.FAIL)
        self.assertEqual(set(keys.values()), {parse.PASS})
        self.assertIn(f"VERDICT={parse.FAIL}", text)
        self.assertIn("| vp:render:M15 | 24 | +3.02 | 24 | -1.00..+1.00 |", text)


class ExactBoundaryTest(unittest.TestCase):
    """Mục 2 của Codex pathb9-r3: mọi so sánh với ngưỡng tính bằng số hữu tỉ chính xác từ chữ số của log, xuyên suốt
    từ log. Bản float: 30,6 / 30 − 1 = 2,0000000000000018 % > 2 % (KHÔNG ĐẠT), 0,9 / 30 = 0,030000000000000072 > 3 %
    (nhiễu), tải_ngoài đúng 1,0 lõi tính ra 0,99999999999968 (vòng sạch)."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def both(self, factor, digits=6, code=0):
        p1 = write(self.folder, "l1.log", log_lines(8, factor=factor, digits=digits))
        p2 = write(self.folder, "l2.log", log_lines(8, factor=factor, digits=digits, run=1))
        c, out, err = call(["--verdict", p1, p2, "--rounds", "8"])
        self.assertEqual(c, code, out + err)
        return dict(re.findall(r"^VERDICT_KEY (\S+)=(.+)$", out, re.M)), out

    def test_exactly_two_percent_passes(self):
        # A/B đúng +2,000000 % ở mọi vòng (30,600000 / 30,000000), A/A' ±1 % ⇒ trung vị đúng ngưỡng ⇒ ĐẠT.
        keys, out = self.both(pattern(2.0, 1.0))
        self.assertEqual(keys["render:Off"], parse.PASS, out)
        self.assertIn("| render:Off | 8 | +2.00 | 8 |", out)

    def test_just_above_two_percent_fails(self):
        # +2,0000001 % (in 9 chữ số thập phân để giữ phần lẻ) ⇒ KHÔNG ĐẠT.
        keys, out = self.both(pattern(2.0000001, 1.0), digits=9)
        self.assertEqual(keys["render:Off"], parse.FAIL, out)

    def test_exactly_three_percent_noise_is_clean(self):
        # Hai lần A (và A') chênh đúng 3 % (33,000000 và 33,990000) ở mọi vòng: không nhiễu (> 3 % mới nhiễu) ⇒ 8 vòng
        # sạch; A/B = +1,5 %, A/A' = 0 ⇒ ĐẠT. Bản float: 0,99 / 33 = 0,03000000000000006 ⇒ mọi vòng nhiễm ⇒ CHƯA ĐỦ.
        def f(i, w, n):
            return 1.1 if w == "B" else (1.1 if n == 1 else 1.133)
        keys, out = self.both(f)
        self.assertEqual(keys["render:Off"], parse.PASS, out)
        self.assertIn("| render:Off | 8 | +1.50 | 8 | +0.00..+0.00 |", out)

    def test_just_above_three_percent_noise_is_noisy(self):
        def f(i, w, n):
            return 1.0 if w == "B" else (1.0 if n == 1 else 1.0300001)
        keys, out = self.both(f, digits=9)
        self.assertEqual(keys["render:Off"], parse.INSUFFICIENT, out)
        self.assertIn("| render:Off | 0 | — | 0 |", out)

    def test_external_load_of_exactly_one_core_is_loaded(self):
        # uptime 634071,21 → 634202,38 (Δt 131,17 s), Δbusy − Δcây = 13117 tick = đúng 131,17 s ⇒ tải_ngoài = 1 lõi.
        start = ("== round 0 start, loadavg 0.10 0.10 0.10 1/9 9, uptime 634071.21 1.00, "
                 "cpu 1000 0 0 50000 0 0 0 0, tree 0 0 1000 0")
        done = ("== round 0 done, loadavg 0.10 0.10 0.10 1/9 9, uptime 634202.38 1.00, "
                "cpu 66585 0 0 351691 0 0 0 0, tree 0 0 53468 0")
        lines = log_lines(1)
        k0 = next(k for k, line in enumerate(lines) if line.startswith("== round 0 start"))
        k1 = next(k for k, line in enumerate(lines) if line.startswith("== round 0 done"))
        lines[k0], lines[k1] = start, done
        path = write(self.folder, "one.log", lines)
        load = parse.load_and_check(path, 1)[3][0]
        self.assertEqual(load.external, 1)
        self.assertTrue(parse.loaded(load))


class DistinctRunsTest(unittest.TestCase):
    """Mục 3 của Codex pathb9-r3: kết luận hai lượt từng đếm cùng một log truyền hai lần là hai lượt xác nhận."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def check(self, mode, run0, run1, rounds):
        a = write(self.folder, "a.log", run0)
        copy = write(self.folder, "copy.log", run0)
        # Cùng lượt, khác nội dung: log bench tách từ đầu ra đầy đủ (thêm dòng đầu và cuối của run.sh).
        extract = write(self.folder, "full.log", ["== MODE x, nproc 28", "TREE_CHECK_OK"] + run0 + ["BENCH_RC=0"])
        equivalent = list(run0)
        for i, line in enumerate(equivalent):
            if parse.SNAP_LINE.match(line) and " start," in line:
                equivalent[i] = re.sub(r"(uptime \d+\.\d+)", r"\g<1>0", line, count=1)
                self.assertNotEqual(equivalent[i], line)
                break
        else:
            self.fail("thiếu ảnh chụp start")
        numeric_copy = write(self.folder, "numeric.log", equivalent)
        b = write(self.folder, "b.log", run1)
        for label, pair in (("cùng tệp", [a, a]), ("bản chép", [a, copy]), ("đầu ra đầy đủ của cùng lượt", [a, extract]),
                            ("bản chép, thứ tự ngược", [copy, a]), ("cùng giá trị số", [a, numeric_copy])):
            with self.subTest(mode=mode, pair=label):
                code, out, err = call([mode] + pair + ["--rounds", str(rounds)])
                self.assertEqual(code, 2, out + err)
                self.assertIn("[run.distinct]", err)
                self.assertNotIn("VERDICT", out)
        code, out, err = call([mode, a, b, "--rounds", str(rounds)])
        self.assertEqual(code, 0, out + err)

    def test_abba_needs_two_runs(self):
        self.check("--verdict", log_lines(8, factor=pattern(1.0, 1.0)), log_lines(8, factor=pattern(1.0, 1.0), run=1), 8)

    def test_path_needs_two_runs(self):
        self.check("--path-verdict", PathLog().lines(), PathLog(run=1).lines(), 5)

    # Hai chế độ hai lượt: (cờ, log lượt 1, log lượt 2, cờ một lượt, số vòng).
    def modes(self):
        return (("--verdict", log_lines(8, factor=pattern(1.0, 1.0)), log_lines(8, factor=pattern(1.0, 1.0), run=1),
                 [], 8),
                ("--path-verdict", PathLog().lines(), PathLog(run=1).lines(), ["--path"], 5))

    def valid_alone(self, one, lines, rounds):
        code, out, err = call(one + [write(self.folder, "alone.log", lines), "--rounds", str(rounds)])
        self.assertEqual(code, 0, out + err)

    def same_run(self, mode, a, b, rounds):
        code, out, err = call([mode, write(self.folder, "a.log", a), write(self.folder, "b.log", b),
                               "--rounds", str(rounds)])
        self.assertEqual(code, 2, out + err)
        self.assertIn("[run.distinct]", err)
        self.assertNotRegex(out, r"(?m)^(PATH_)?VERDICT")

    def test_one_changed_snapshot_is_still_the_same_run(self):
        # b9 fix6, mục 2 của QC pathb9-fix5: định danh từng chỉ là ảnh chụp start đầu; sửa uptime start vòng 0 từ
        # `1000.00` thành `1000.01` (15/16 ảnh chụp còn lại trùng) ⇒ `VERDICT=ĐẠT`, mã 0. Nay mọi ảnh chụp được so.
        edits = (("== round 0 start", lambda u, c, t: (u + 0.01, c, t)),
                 ("== round 1 done", lambda u, c, t: (u + 0.01, c, t)),
                 ("== round 2 done", lambda u, c, t: (u, c[:3] + [c[3] + 1] + c[4:], t)),
                 ("== round 3 start", lambda u, c, t: (u, c, t[:2] + [t[2] - 1, t[3]])))
        for mode, a, _, one, rounds in self.modes():
            for head, fn in edits:
                with self.subTest(mode=mode, edit=head):
                    changed = edit_snap(list(a), head, fn)
                    self.assertNotEqual(changed, a)
                    self.valid_alone(one, changed, rounds)
                    self.same_run(mode, a, changed, rounds)

    def test_numeric_forms_of_every_snapshot_are_the_same_run(self):
        # Mục 10 của QC: cùng lượt viết số khác dạng ở MỌI ảnh chụp (uptime có số 0 ở hai đầu; cpu, tree có số 0 đứng
        # đầu) là cùng giá trị ⇒ cùng lượt.
        def reform(line):
            m = re.match(r"^(== round [0-9]+ (?:start|done), loadavg [^,]*, uptime )(\S+)( [^,]*, cpu )([0-9 ]+)"
                         r"(, tree )([0-9 ]+)$", line)
            if not m:
                return line
            zeros = lambda s: " ".join("00" + x for x in s.split())  # noqa: E731
            return f"{m.group(1)}0{m.group(2)}0{m.group(3)}{zeros(m.group(4))}{m.group(5)}{zeros(m.group(6))}"

        for mode, a, _, one, rounds in self.modes():
            with self.subTest(mode=mode):
                changed = [reform(line) for line in a]
                self.assertEqual(sum(x != y for x, y in zip(a, changed)), 2 * rounds)
                self.valid_alone(one, changed, rounds)
                self.same_run(mode, a, changed, rounds)

    def test_identity_compares_values_not_text(self):
        # Kiểm hành vi (không chép biểu thức của mã): chỉ cột `tree` khác ở mọi ảnh chụp ⇒ vẫn cùng lượt (cùng uptime,
        # cùng bộ đếm cpu); uptime VÀ cpu khác ở mọi ảnh chụp ⇒ hai lượt (đối chứng, mã 0). b9 fix7 (mục 3 của QC
        # pathb9-fix6 r2: đột biến chỉ giữ khoá uptime, hay chỉ giữ khoá cpu, từng XANH): chỉ uptime khác ở mọi ảnh chụp
        # (cùng cpu) ⇒ cùng lượt; chỉ cpu khác ở mọi ảnh chụp (cùng uptime) ⇒ cùng lượt.
        for mode, a, _, one, rounds in self.modes():
            heads = [f"== round {r} {kind}" for r in range(rounds) for kind in ("start", "done")]
            tree_only, shifted, uptime_only, cpu_only = list(a), list(a), list(a), list(a)
            for head in heads:
                edit_snap(tree_only, head, lambda u, c, t: (u, c, [t[0] + 1] + t[1:]))
                edit_snap(shifted, head, lambda u, c, t: (u + 0.01, [c[0] + 1] + c[1:], t))
                edit_snap(uptime_only, head, lambda u, c, t: (u + 0.01, c, t))
                edit_snap(cpu_only, head, lambda u, c, t: (u, [c[0] + 1] + c[1:], t))
            for change, lines in (("tree", tree_only), ("chỉ uptime", uptime_only), ("chỉ cpu", cpu_only)):
                with self.subTest(mode=mode, change=change):
                    self.assertTrue(all(x != y for x, y in zip(a, lines) if parse.SNAP_LINE.match(x)))
                    self.valid_alone(one, lines, rounds)
                    self.same_run(mode, a, lines, rounds)
            with self.subTest(mode=mode, change="uptime và cpu"):
                code, out, err = call([mode, write(self.folder, "a.log", a), write(self.folder, "s.log", shifted),
                                       "--rounds", str(rounds)])
                self.assertEqual(code, 0, out + err)


def splice(first, second, at):
    """Log ghép: phần đầu của `first` tới hết vòng `at` − 1, rồi phần của `second` từ vòng `at` tới cuối (QC pathb9-fix5,
    mục 3: một dòng KIT_META, OTHERS_START của lượt 1, OTHERS_END của lượt 2)."""
    def cut(lines):
        return next(k for k, line in enumerate(lines) if re.match(rf"^== round {at} (start|spinners)", line))
    return first[:cut(first)] + second[cut(second):]


class SpliceTest(unittest.TestCase):
    """b9 fix6, mục 3 của QC pathb9-fix5: log ghép vòng 0..3 của lượt 1 với vòng 4..7 của lượt 2 qua `--rows` (mã 0) và
    `--verdict ghép lượt2` (`VERDICT=ĐẠT`). Nay: [snap.gap] (khoảng giữa hai vòng ≤ 10 s) cho log ghép, [run.distinct]
    cho kết luận hai lượt có chung ảnh chụp."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def call_on(self, args, *logs):
        return call(args[:1] + [write(self.folder, f"s{k}.log", lines) for k, lines in enumerate(logs)] + args[1:])

    def test_spliced_log_is_rejected(self):
        for label, one, x, y, rounds, at in (
                ("abba", [], log_lines(8, factor=pattern(1.0, 1.0)), log_lines(8, factor=pattern(1.0, 1.0), run=1), 8, 4),
                ("path", ["--path"], PathLog().lines(), PathLog(run=1).lines(), 5, 3)):
            with self.subTest(mode=label, order="lượt 1 rồi lượt 2"):
                code, out, err = call(one + [write(self.folder, "g.log", splice(x, y, at)), "--rounds", str(rounds)])
                self.assertEqual(code, 2, out + err)
                self.assertIn(f"vòng {at}: ảnh chụp start cách ảnh chụp done của vòng {at - 1}", err)
                self.assertIn("[snap.gap]", err)
            with self.subTest(mode=label, order="lượt 2 rồi lượt 1"):
                code, out, err = call(one + [write(self.folder, "g.log", splice(y, x, at)), "--rounds", str(rounds)])
                self.assertEqual(code, 2, out + err)
                self.assertIn("[snap.order]", err)
        # Kết luận hai lượt: log ghép với lượt có chung vòng ⇒ không bao giờ là hai lượt.
        for mode, x, y, rounds, at in (
                ("--verdict", log_lines(8, factor=pattern(1.0, 1.0)), log_lines(8, factor=pattern(1.0, 1.0), run=1), 8, 4),
                ("--path-verdict", PathLog().lines(), PathLog(run=1).lines(), 5, 3)):
            with self.subTest(mode=mode):
                code, out, err = call([mode, write(self.folder, "g.log", splice(x, y, at)),
                                       write(self.folder, "y.log", y), "--rounds", str(rounds)])
                self.assertEqual(code, 2, out + err)
                self.assertIn("[run.distinct]", err)
                self.assertNotRegex(out, r"(?m)^(PATH_)?VERDICT")

    def test_round_gap_ceiling(self):
        # Trần 10 s (log thật: 0,00..0,01 s ABBA/path, 2,00..2,01 s gauge): 10,00 s và khoảng của gauge qua, 10,01 s
        # bị từ chối; cùng luật ở ABBA và path (cùng ảnh chụp trên log path hợp lệ).
        for gap, ok in ((0.0, True), (2.01, True), (10.0, True), (10.01, False), (600.0, False)):
            lines = log_lines(3, gap=gap)
            for label, args in (("abba", [write(self.folder, "b.log", lines)]),
                                ("path", ["--path", write(self.folder, "p.log", SnapshotRuleTest.path_variant(lines))])):
                with self.subTest(gap=gap, mode=label):
                    code, out, err = call(args + ["--rounds", "3"])
                    if ok:
                        self.assertEqual(code, 0, out + err)
                    else:
                        self.assertEqual(code, 2, out + err)
                        self.assertIn("[snap.gap]", err)
        # gauge thật: `sleep 2` giữa hai vòng.
        g = log_lines(6, spinners=lambda i: GaugeTest.K[i], gap=2.01)
        code, out, err = call(["--gauge", write(self.folder, "g.log", g), "--rounds", "6"])
        self.assertIn(code, (0, 1), out + err)
        self.assertNotIn("[snap.gap]", err)


class AsciiDigitsTest(unittest.TestCase):
    """b9 fix6, mục 9 của QC pathb9-fix5: `\\d` của Python khớp chữ số Unicode (`rounds=1٠` với `--rounds 10` từng ra mã
    0). Parser chỉ nhận chữ số ASCII ở mọi chỗ đọc số."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def rejected(self, lines, rounds, *needles):
        code, out, err = call([write(self.folder, "u.log", lines), "--rounds", rounds])
        self.assertEqual(code, 2, out + err)
        for needle in needles:
            self.assertIn(needle, err)

    def test_unicode_digits_are_not_numbers(self):
        zero = "\u0660"  # ARABIC-INDIC DIGIT ZERO
        self.rejected(log_lines(10, meta={"rounds": "1" + zero}), "10", "[meta.fields]")
        lines = log_lines(2)
        k = next(k for k, line in enumerate(lines) if line.startswith("== round 1 done"))
        for label, new in (("cpu", re.sub(r"cpu ([0-9]+)", lambda m: "cpu " + m.group(1) + zero, lines[k])),
                           ("uptime", re.sub(r"uptime ([0-9]+)\.", lambda m: "uptime " + m.group(1) + zero + ".",
                                             lines[k]))):
            with self.subTest(field=label):
                self.assertNotEqual(new, lines[k])
                self.rejected(lines[:k] + [new] + lines[k + 1:], "2", "vòng 1")
        # Đối chứng và `--rounds` viết bằng chữ số Unicode: lỗi dùng (mã 2), không đọc log.
        good = write(self.folder, "g.log", log_lines(8))
        self.assertEqual(call([good, "--rounds", "8"])[0], 0)
        for rounds in ("\u0668", "08", "+8", " 8", "8 "):
            with self.subTest(rounds=rounds):
                code, out, err = call([good, "--rounds", rounds])
                self.assertEqual(code, 2, out + err)
                self.assertIn("dùng: parse.py", err)


MACHINE = re.compile(r"^(LEGACY_|LEGACY )?(VERDICT|VERDICT_KEY|VERDICT_ONE|VERDICT_ONE_KEY|PATH_VERDICT|"
                     r"PATH_VERDICT_KEY|PATH_KEY|PATH_DETERMINISTIC_\w+|GAUGE\w*|FRAME_COUNTERS_\w+|EVIDENCE)[ =:]")
# Tên dòng máy đọc ở BẤT KỲ chỗ nào của dòng (bộ đọc không neo đầu dòng, mục 4 của QC pathb9-fix5).
MACHINE_ANYWHERE = re.compile(r"(VERDICT|GAUGE|PATH_KEY|PATH_DETERMINISTIC|FRAME_COUNTERS)\w*")


def legacy_line(line):
    """Dòng máy đọc của log lịch sử như đăng ký b9 fix6: `LEGACY ` + dòng, mọi `=` thành `: `."""
    return "LEGACY " + line.replace("=", ": ")


def kit_mismatch_line(line):
    """Dòng máy đọc khi kit của log khác kit của parser (`--allow-kit-mismatch`, b9 fix7): `KIT-MISMATCH ` + dòng, mọi
    `=` thành `: `."""
    return "KIT-MISMATCH " + line.replace("=", ": ")


def fenced(out):
    """Các dòng trong khối mã ```text của đầu ra."""
    lines, inside = [], False
    for line in out.splitlines():
        if line.startswith("```"):
            inside = not inside
        elif inside:
            lines.append(line)
    return lines


def layout_problems(text):
    """Mục 10 của Codex pathb9-r3: dòng máy đọc chỉ nằm trong khối mã; bảng Markdown (các dòng `|` liền nhau) kết thúc
    bằng dòng trống hay hết tệp, không bị dòng văn bản nối vào (GFM coi dòng đó là một hàng nữa)."""
    problems, fence, prev_table = [], False, False
    for k, line in enumerate(text.splitlines(), 1):
        if line.startswith("```"):
            if prev_table:
                problems.append(f"{k}: khối mã dính ngay sau bảng")
            fence, prev_table = not fence, False
            continue
        if fence:
            continue
        if MACHINE.match(line):
            problems.append(f"{k}: dòng máy đọc ngoài khối mã: {line}")
        table = line.startswith("|")
        if prev_table and not table and line.strip():
            problems.append(f"{k}: dòng văn bản nối vào bảng: {line}")
        prev_table = table
    return problems


class LayoutTest(unittest.TestCase):
    """Mục 10 của Codex pathb9-r3: in cả bảng trước, rồi các dòng máy đọc trong khối mã riêng, ở mọi chế độ."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def check(self, args, code=0):
        c, out, err = call(args)
        self.assertEqual(c, code, out + err)
        self.assertEqual(layout_problems(out), [])
        self.assertRegex(out, r"(?m)^```text$")
        return out

    def test_every_mode(self):
        a = write(self.folder, "a.log", log_lines(8, factor=pattern(1.0, 1.0)))
        b = write(self.folder, "b.log", log_lines(8, factor=pattern(1.0, 1.0), run=1))
        self.check([a, "--rounds", "8", "--rows"])
        self.check(["--verdict", a, b, "--rounds", "8"])
        auto = write(self.folder, "auto.log", log_lines(8, factor=pattern(1.0, 1.0), config="Auto"))
        self.check(["--verdict-one", auto, "--rounds", "8"])
        g = write(self.folder, "g.log", log_lines(6, spinners=lambda i: GaugeTest.K[i],
                                                  external=lambda i: [0.05, 1.0, 2.0, 2.0, 1.0, 0.1][i]))
        self.check(["--gauge", g, "--rounds", "6"])
        p1 = write(self.folder, "p1.log", PathLog().lines())
        p2 = write(self.folder, "p2.log", PathLog(run=1, hitv=lambda s, r: _only(s == "H1" and r == 2, {
            "indices": 18603, "instance_bytes": hit_bytes("H1") + 12})).lines())
        self.check(["--path", p1, "--rounds", "5"])
        self.check(["--path-verdict", p1, p2, "--rounds", "5"], code=1)
        # Bộ đếm khung lệch (mã 1): dòng FRAME_COUNTERS_DIFF cũng trong khối mã.
        lines = log_lines(8, factor=pattern(1.0, 1.0))
        k = next(k for k, line in enumerate(lines) if line.startswith("### FrameReport mức Timings"))
        lines[k] = lines[k].replace("60 primitive", "61 primitive")
        self.check([write(self.folder, "c.log", lines), "--rounds", "8", "--rows"], code=1)

    def test_committed_report(self):
        # Báo cáo đã commit chép đầu ra của parser: cùng bố cục (chỉ đổi bố cục, không đổi số).
        with open(os.path.join(HERE, "..", "WP-PATH-perf.md"), encoding="utf-8") as f:
            self.assertEqual(layout_problems(f.read()), [])


class GaugeTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    K = [0, 1, 2, 2, 1, 0]

    def gauge(self, values):
        path = write(self.folder, "gauge.log",
                     log_lines(6, spinners=lambda i: self.K[i], external=lambda i: values[i]))
        return call(["--gauge", path, "--rounds", "6"])

    def test_pass(self):
        code, out, err = self.gauge([0.05, 1.02, 2.01, 1.98, 0.97, 0.12])
        self.assertEqual(code, 0, out + err)
        self.assertIn("GAUGE=PASS", out)
        self.assertIn("GAUGE_K2 vòng=2 tải_ngoài=2.010, 1.980", out)

    def test_idle_round_above_a_quarter_core_fails(self):
        code, out, _ = self.gauge([0.05, 1.02, 2.01, 1.98, 0.97, 0.26])
        self.assertEqual(code, 1)
        self.assertIn("GAUGE_BAD vòng 5 (k = 0)", out)
        self.assertIn("GAUGE=FAIL", out)

    def test_band_edges(self):
        # Đăng ký: k = 0 ⇒ < 0,25 (cận trên mở); k = 1 ⇒ 0,75..1,25 và k = 2 ⇒ 1,75..2,25 (gồm hai đầu). Số tick của
        # `snap_rounds` cho đúng các giá trị này (Δ = 100 s, CLK_TCK 100).
        code, out, _ = self.gauge([0.05, 1.25, 2.25, 1.75, 0.75, 0.25])
        self.assertEqual(code, 1, out)
        self.assertEqual(out.count("GAUGE_BAD"), 1, out)
        self.assertIn("GAUGE_BAD vòng 5 (k = 0)", out)
        code, out, _ = self.gauge([0.05, 1.25, 2.25, 1.75, 0.75, 0.2499])
        self.assertEqual(code, 0, out)
        code, out, _ = self.gauge([0.05, 1.2501, 2.25, 1.7499, 0.7499, 0.1])
        self.assertEqual(code, 1)
        for r in (1, 3, 4):
            self.assertIn(f"GAUGE_BAD vòng {r} ", out)

    def test_one_spinner_outside_the_band_fails(self):
        code, out, _ = self.gauge([0.05, 0.70, 2.01, 1.98, 0.97, 0.12])
        self.assertEqual(code, 1)
        self.assertIn("GAUGE_BAD vòng 1 (k = 1)", out)

    def test_two_spinners_outside_the_band_fails(self):
        code, out, _ = self.gauge([0.05, 1.0, 2.30, 1.98, 0.97, 0.12])
        self.assertEqual(code, 1)
        self.assertIn("GAUGE_BAD vòng 2 (k = 2)", out)

    def test_missing_spinner_line_is_a_data_error(self):
        lines = log_lines(6, spinners=lambda i: self.K[i])
        lines = [line for line in lines if line != "== round 4 spinners 1"]
        path = write(self.folder, "gauge.log", lines)
        code, out, err = call(["--gauge", path, "--rounds", "6"])
        self.assertEqual(code, 2)
        self.assertIn("vòng 4: thiếu dòng spinners", err)

    def test_every_k_must_be_present(self):
        path = write(self.folder, "gauge.log",
                     log_lines(2, spinners=lambda i: 0, external=lambda i: 0.0))
        code, out, _ = call(["--gauge", path, "--rounds", "2"])
        self.assertEqual(code, 1)
        self.assertIn("không có vòng nào với k = 1", out)

    def test_abba_log_must_not_carry_spinner_lines(self):
        # Metadata ghi MODE abba (b9 fix5: log gauge thật bị [meta.mode] từ chối trước).
        path = write(self.folder, "gauge.log", log_lines(6, spinners=lambda i: self.K[i], meta={"mode": "abba"}))
        code, out, err = call([path, "--rounds", "6"])
        self.assertEqual(code, 2)
        self.assertIn("log ABBA có dòng spinners", err)


class DataErrorTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def bad(self, lines, *words, rounds=2):
        path = write(self.folder, "bench.log", lines)
        code, out, err = call([path, "--rounds", str(rounds)])
        self.assertEqual(code, 2, out + err)
        self.assertNotIn("## A (nhánh)", out)
        for word in words:
            self.assertIn(word, err)

    def test_complete_log_is_accepted(self):
        path = write(self.folder, "bench.log", log_lines(2))
        code, out, err = call([path, "--rounds", "2", "--rows"])
        self.assertEqual(code, 0, out + err)
        self.assertIn("FRAME_COUNTERS_SAME=1", out)
        self.assertIn("## Quy tắc 7.3 của lượt này", out)

    def test_missing_clk_tck(self):
        self.bad(log_lines(2, clk=False), "thiếu dòng CLK_TCK")

    def test_snapshot_without_tree_columns(self):
        lines = log_lines(2)
        k = next(k for k, line in enumerate(lines) if line.startswith("== round 1 done"))
        lines[k] = lines[k].split(", tree")[0]
        self.bad(lines, f":{k + 1}: vòng 1: dòng ảnh chụp sai dạng")

    def test_raw_loadavg_line_of_rt1_is_rejected(self):
        lines = log_lines(2)
        k = next(k for k, line in enumerate(lines) if line.startswith("== round 0 start"))
        lines[k] = "== round 0 start, loadavg 0.10 0.10 0.10 1/9 9"
        self.bad(lines, f":{k + 1}: vòng 0: dòng ảnh chụp sai dạng")

    def test_uptime_must_grow(self):
        lines = log_lines(2)
        k = next(k for k, line in enumerate(lines) if line.startswith("== round 1 done"))
        start = next(line for line in lines if line.startswith("== round 1 start"))
        lines[k] = re.sub(r"uptime \S+", re.search(r"uptime \S+", start).group(0), lines[k])
        self.bad(lines, f":{k + 1}: vòng 1: uptime không tăng")

    def test_counters_must_not_go_down(self):
        lines = log_lines(2)
        k = next(k for k, line in enumerate(lines) if line.startswith("== round 1 done"))
        lines[k] = re.sub(r"tree (\d+) (\d+) (\d+) (\d+)$", "tree 3 2 1 0", lines[k])
        self.bad(lines, f":{k + 1}: vòng 1: bộ đếm tree giảm")

    def test_missing_done_snapshot(self):
        lines = [line for line in log_lines(2) if not line.startswith("== round 1 done")]
        self.bad(lines, "vòng 1: thiếu dòng ảnh chụp done")

    def test_duplicated_snapshot(self):
        lines = log_lines(2)
        k = next(k for k, line in enumerate(lines) if line.startswith("== round 0 done"))
        lines.insert(k + 1, lines[k])
        self.bad(lines, "vòng 0: dòng done lặp lại")

    def test_failed_run(self):
        lines = log_lines(2)
        lines.insert(5, "RUN_FAILED round 0 run A 1 mode overhead (exit 101)")
        self.bad(lines, "lần chạy lỗi")

    def test_changed_order(self):
        lines = [line.replace("order A2,A,B,B,A,A2", "order A,A2,B,B,A,A2") for line in log_lines(2)]
        self.bad(lines, "khác lịch ABBA")

    def test_verdict_checks_both_logs_before_printing(self):
        good = write(self.folder, "good.log", log_lines(2))
        broken = write(self.folder, "broken.log", log_lines(2, clk=False, run=1))
        code, out, err = call(["--verdict", good, broken, "--rounds", "2"])
        self.assertEqual(code, 2)
        self.assertNotIn("# Lượt 1", out)
        self.assertIn("thiếu dòng CLK_TCK", err)

    def test_other_processes_make_the_run_unusable(self):
        # Mục 6 của Codex pathb9-r2: 7.1 "Máy": OTHERS_START hay OTHERS_END khác 0 ⇒ lượt không dùng, mọi chế độ.
        for others in ((1, 0), (0, 2)):
            with self.subTest(others=others):
                self.bad(log_lines(2, others=others), "[run.others_zero]", "lượt không dùng")
        gauge = write(self.folder, "g.log", log_lines(6, spinners=lambda i: GaugeTest.K[i], others=(0, 1)))
        code, out, err = call(["--gauge", gauge, "--rounds", "6"])
        self.assertEqual(code, 2, out + err)
        self.assertNotIn("GAUGE=", out)
        auto = write(self.folder, "a.log", log_lines(2, others=(3, 0), config="Auto"))
        code, out, err = call(["--verdict-one", auto, "--rounds", "2"])
        self.assertEqual(code, 2, out + err)
        self.assertNotIn("VERDICT_ONE=", out)

    def test_other_process_lines_must_be_there_once_and_around_the_rounds(self):
        self.bad(log_lines(2, others=(None, 0)), "[run.others_lines]", "OTHERS_START")
        self.bad(log_lines(2, others=(0, None)), "[run.others_lines]", "OTHERS_END")
        lines = log_lines(2)
        self.bad(lines + ["OTHERS_END=0"], "[run.others_lines]", "lặp lại")
        # OTHERS_END giữa các vòng: không chứng minh được "cuối lượt".
        k = next(k for k, line in enumerate(lines) if line.startswith("== round 1 start"))
        moved = [line for line in lines if not line.startswith("OTHERS_END")]
        moved.insert(k, "OTHERS_END=0")
        self.bad(moved, "[run.others_lines]", "sau vòng cuối")

    def test_bad_arguments(self):
        good = write(self.folder, "good.log", log_lines(2))
        for args in ([good], [good, "--rounds", "0"], ["--verdict", good, "--rounds", "2"],
                     ["--gauge", "--rounds", "2"], [good, good, "--rounds", "2"]):
            code, _, _ = call(args)
            self.assertEqual(code, 2, args)


def edit_snap(lines, head, fn):
    """Sửa dòng ảnh chụp bắt đầu bằng `head` (vd. "== round 1 start"): `fn(uptime, cpu, tree)` trả bộ mới."""
    k = next(k for k, line in enumerate(lines) if line.startswith(head))
    m = re.match(r"^(.*uptime )(\S+)( .*cpu )([\d ]+)(, tree )([\d ]+)$", lines[k])
    up, cpu, tree = fn(float(m.group(2)), [int(x) for x in m.group(4).split()], [int(x) for x in m.group(6).split()])
    lines[k] = (f"{m.group(1)}{up:.2f}{m.group(3)}{' '.join(map(str, cpu))}{m.group(5)}"
                f"{' '.join(map(str, tree))}")
    return lines


class SectionHeaderTest(unittest.TestCase):
    """Ba phần của một lần chạy ABBA (overhead → viewports → viewports GpuTimings), mỗi phần đúng một lần, đúng thứ tự
    [abba.sections] (b9 fix3, phần B: định luật đột biến tìm ra)."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def test_repeated_or_misplaced_section_header(self):
        # Đột biến tìm ra: dòng `## viewports, mức GpuTimings` nhân đôi vẫn được nhận.
        lines = log_lines(3)
        for head in ("## viewports, mức GpuTimings", "## viewports:"):
            with self.subTest(head=head):
                k = next(k for k, line in enumerate(lines) if line.startswith(head))
                path = write(self.folder, "bench.log", lines[:k + 1] + [lines[k]] + lines[k + 1:])
                code, out, err = call([path, "--rounds", "3"])
                self.assertEqual(code, 2, out + err)
                self.assertIn("[abba.sections]", err)

    HEADS = ("## overhead:", "## viewports:", "## viewports, mức GpuTimings")

    def edit_run(self, fn, head="=== round 1 run B 1 "):
        """Log ba vòng với đầu ra của đúng một lần chạy (sau dòng `head`) thay bằng `fn(ba phần)`; mỗi phần là list
        dòng bắt đầu bằng dòng đầu phần của nó."""
        lines = log_lines(3)
        a = next(k for k, line in enumerate(lines) if line.startswith(head)) + 1
        z = next(k for k in range(a, len(lines)) if lines[k].startswith("=="))
        block = lines[a:z]
        at = [next(k for k, line in enumerate(block) if line.startswith(h)) for h in self.HEADS] + [len(block)]
        self.assertEqual(at[0], 0)
        parts = [block[i:j] for i, j in zip(at, at[1:])]
        return lines[:a] + [line for part in fn(parts) for line in part] + lines[z:]

    def rejected(self, lines, tag="[abba.sections]"):
        code, out, err = call([write(self.folder, "bench.log", lines), "--rounds", "3"])
        self.assertEqual(code, 2, out[-600:] + err)
        self.assertIn(tag, err)

    def test_whole_parts_in_another_order(self):
        # #176 mục 1: đảo nguyên khối. Giữ nguyên thứ tự ⇒ nhận (mốc của chính phép dựng log).
        code, out, err = call([write(self.folder, "bench.log", self.edit_run(lambda p: p)), "--rounds", "3"])
        self.assertEqual(code, 0, out + err)
        for order in itertools.permutations(range(3)):
            if order != (0, 1, 2):
                with self.subTest(order=order):
                    self.rejected(self.edit_run(lambda p: [p[k] for k in order]))

    def test_missing_or_cut_part(self):
        for k, head in enumerate(self.HEADS):
            with self.subTest(missing_header=head):
                # Mất đầu phần GpuTimings: các hàng M= của nó thành số đo lặp của phần viewports.
                self.rejected(self.edit_run(lambda p: p[:k] + [p[k][1:]] + p[k + 1:]),
                              "số đo vp:render:M0 lặp lại" if k == 2 else "[abba.sections]")
            with self.subTest(missing_part=head):
                self.rejected(self.edit_run(lambda p: p[:k] + p[k + 1:]))
        with self.subTest("overhead lặp"):
            self.rejected(self.edit_run(lambda p: [p[0][:1]] + p))
        # Phần cuối cắt cụt: mất hàng M=15, rồi mất mọi hàng.
        for keep in (-1, -3):
            with self.subTest(cut=keep):
                self.rejected(self.edit_run(lambda p: p[:2] + [p[2][:keep]]))
        # Lần chạy cuối của lượt (kết thúc bằng dòng ảnh chụp done, không phải đầu lần chạy khác).
        with self.subTest("lần chạy cuối vòng"):
            last = f"=== round 2 run {parse.schedule(2)[-1]} 2 "
            self.rejected(self.edit_run(lambda p: p[:2], head=last))

    def test_rounds_must_not_overlap(self):
        # start 1 đứng trước done 0: mỗi vòng vẫn đủ cặp ảnh chụp và đủ sáu lần chạy của nó.
        lines = log_lines(3)
        k = next(k for k, line in enumerate(lines) if line.startswith("== round 0 done"))
        z = next(k for k, line in enumerate(lines) if line.startswith("== round 1 done"))
        self.rejected(lines[:k] + lines[k + 1:z + 1] + [lines[k]] + lines[z + 1:], "[snap.order]")


class SnapshotRuleTest(unittest.TestCase):
    """Ô ảnh chụp mới của b9 fix3 (phần B: định luật đột biến tìm ra; các vòng trước chưa thấy). Một trường ảnh chụp hỏng
    làm vòng bị loại vì tải thành vòng sạch, nên kết luận có thể TỐT LÊN: CLK_TCK khác 100, cây bench lớn hơn busy, bộ
    đếm hay uptime lùi giữa hai vòng, số CPU suy ra (Σ tick / (Δt · CLK_TCK)) đổi giữa các vòng. Chung ABBA và `path`."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def bad(self, lines, cell, rounds=3):
        path = write(self.folder, "bench.log", lines)
        code, out, err = call([path, "--rounds", str(rounds)])
        self.assertEqual(code, 2, out + err)
        self.assertIn(f"[{cell}]", err)
        p = write(self.folder, "path.log", self.path_variant(lines))
        code, out, err = call(["--path", p, "--rounds", str(rounds)])
        self.assertEqual(code, 2, out + err)
        self.assertIn(f"[{cell}]", err)

    @staticmethod
    def path_variant(abba_lines):
        """Cùng ảnh chụp và dòng CLK_TCK trên log `path` hợp lệ (thay dòng ảnh chụp, CLK_TCK của PathLog)."""
        snaps = [line for line in abba_lines if re.match(r"^== round \d+ (start|done)|^CLK_TCK", line)]
        out, it = [], iter(snaps)
        for line in PathLog(rounds=3).lines():
            out.append(next(it) if re.match(r"^== round \d+ (start|done)|^CLK_TCK", line) else line)
        return out

    def test_valid_snapshots_pass(self):
        lines = log_lines(3)
        self.assertEqual(call([write(self.folder, "b.log", lines), "--rounds", "3"])[0], 0)
        self.assertEqual(call(["--path", write(self.folder, "p.log", self.path_variant(lines)), "--rounds", "3"])[0], 0)

    def test_clk_tck_is_linux_user_hz(self):
        # Đột biến tìm ra: CLK_TCK rất lớn ⇒ tải_ngoài ≈ 0 ở mọi vòng ⇒ vòng bị loại thành sạch, kết luận tốt lên.
        for value in ("1000", "1000000000000000000000000000000"):
            with self.subTest(value=value):
                self.bad([f"CLK_TCK {value}" if line.startswith("CLK_TCK") else line for line in log_lines(3)],
                         "snap.clk")

    def test_bench_tree_never_exceeds_busy(self):
        self.bad(edit_snap(log_lines(3), "== round 1 done", lambda u, c, t: (u, c, t[:2] + [t[2] + 10 ** 7, t[3]])),
                 "snap.tree")

    def test_counters_and_uptime_never_go_back_between_rounds(self):
        # Đột biến tìm ra: cột cây bench của ảnh chụp start đặt về 0 ⇒ Δcây lớn hơn ⇒ tải_ngoài nhỏ hơn.
        self.bad(edit_snap(log_lines(3), "== round 1 start", lambda u, c, t: (u, c, [0, 0, 0, 0])), "snap.order")
        self.bad(edit_snap(log_lines(3), "== round 2 start", lambda u, c, t: (u - 150, c, t)), "snap.order")

    def test_cpu_count_is_the_same_every_round(self):
        # uptime của start lùi xa ⇒ Δt lớn ⇒ tải_ngoài nhỏ; số CPU suy ra của vòng đó lệch.
        self.bad(edit_snap(log_lines(3), "== round 0 start", lambda u, c, t: (u - 50, c, t)), "snap.cpus")
        self.bad(edit_snap(log_lines(3), "== round 1 done", lambda u, c, t: (u, c[:3] + [c[3] + 10 ** 6] + c[4:], t)),
                 "snap.cpus")
        # Một vòng: số CPU suy ra phải gần một số nguyên ≥ 1.
        self.bad(edit_snap(log_lines(3), "== round 2 done", lambda u, c, t: (u, c[:3] + [c[3] + 140_000] + c[4:], t)),
                 "snap.cpus")

    @staticmethod
    def shift_from(lines, first, fn, rounds=3):
        """Đổi MỌI ảnh chụp của vòng ≥ `first` bằng `fn(uptime, cpu, tree)` (dịch một hằng: trong các vòng đó và giữa
        chúng không đổi gì, chỉ khoảng giữa vòng `first` − 1 và `first` đổi)."""
        lines = list(lines)
        for r in range(first, rounds):
            for kind in ("start", "done"):
                edit_snap(lines, f"== round {r} {kind}", fn)
        return lines

    def good(self, lines, rounds=3):
        code, out, err = call([write(self.folder, "b.log", lines), "--rounds", str(rounds)])
        self.assertEqual(code, 0, out + err)
        code, out, err = call(["--path", write(self.folder, "p.log", self.path_variant(lines)), "--rounds", str(rounds)])
        self.assertEqual(code, 0, out + err)

    def test_counters_are_continuous_between_rounds(self):
        # b9 fix7, mục 2 của QC pathb9-fix6 r2: log thật `off1` + `off2` ghép, phần sau dịch uptime và 4 cột cây một
        # hằng (không sửa bộ đếm cpu nào) qua [snap.order], [snap.gap] ở 23/23 điểm cắt, dù Σ tick cpu qua khoảng 0,01 s
        # ở chỗ ghép là 12 891 750 (28 CPU chỉ cho ≈ 28). [snap.span]: Σ tick tám cột qua khoảng giữa hai vòng = k · CLK_TCK
        # · Δuptime, sai số ≤ k · CLK_TCK · 0,1 s (k = 28: 280 tick); cây bench tăng ≤ 10 tick qua khoảng (run.sh chỉ
        # `touch`). Biên gồm hai đầu. Log giả: khoảng 1 s, Σ tick đúng 2800, cây +1.
        idle = lambda d: lambda u, c, t: (u, c[:3] + [c[3] + d] + c[4:], t)  # noqa: E731
        up = lambda d: lambda u, c, t: (u + d, c, t)  # noqa: E731
        tree = lambda d: lambda u, c, t: (u, c, t[:2] + [t[2] + d, t[3]])  # noqa: E731
        for label, fn, ok in (("cpu +280", idle(280), True), ("cpu −280", idle(-280), True),
                              ("cpu +281", idle(281), False), ("cpu −281", idle(-281), False),
                              ("uptime +0,10", up(0.10), True), ("uptime −0,10", up(-0.10), True),
                              ("uptime +0,11", up(0.11), False), ("uptime −0,11", up(-0.11), False),
                              ("cây +9", tree(9), True), ("cây +10", tree(10), False)):
            for first in (1, 2):
                with self.subTest(change=label, first=first):
                    lines = self.shift_from(log_lines(3), first, fn)
                    if ok:
                        self.good(lines)
                    else:
                        self.bad(lines, "snap.span")

    def test_bench_tree_may_reap_busy_processes_of_the_gauge(self):
        # Log thật `gauge`: sau vòng có tiến trình bận, run.sh `kill` + `wait` chúng nên cột cutime của shell tăng 16 713..
        # 33 757 tick qua khoảng (≈ một lõi mỗi tiến trình suốt vòng). Trần: k_bận · CLK_TCK · thời gian sống (từ ảnh chụp
        # done hai vòng trước, hay start vòng 0 trừ 10 s, tới ảnh chụp start sau khoảng) + 10 tick. Log giả: vòng 100 s,
        # khoảng 1 s ⇒ sống ≤ 102 s; sau vòng 1 (k = 1) trần 10 210 tick, sau vòng 0 (k = 0) 10 tick.
        external = lambda i: [0.05, 1.0, 2.0, 2.0, 1.0, 0.1][i]  # noqa: E731

        def run(spin, first, d):
            lines = self.shift_from(log_lines(6, spinners=lambda i: spin[i], external=external), first,
                                    lambda u, c, t: (u, c, t[:2] + [t[2] + d, t[3]]), rounds=6)
            return call(["--gauge", write(self.folder, "g.log", lines), "--rounds", "6"])
        for spin, first, d, ok in ((GaugeTest.K, 2, 10_209, True), (GaugeTest.K, 2, 10_210, False),
                                   (GaugeTest.K, 3, 20_409, True), (GaugeTest.K, 3, 20_410, False),
                                   (GaugeTest.K, 1, 9, True), (GaugeTest.K, 1, 10, False),
                                   # Vòng 0 có tiến trình bận: sống từ start vòng 0 trừ 10 s ⇒ 111 s, trần 11 110.
                                   ([1, 1, 2, 2, 1, 0], 1, 11_109, True), ([1, 1, 2, 2, 1, 0], 1, 11_110, False)):
            with self.subTest(spinners=spin, first=first, d=d):
                code, out, err = run(spin, first, d)
                if ok:
                    self.assertIn(code, (0, 1), out + err)
                    self.assertNotIn("PARSE_ERROR", out + err)
                else:
                    self.assertEqual(code, 2, out + err)
                    self.assertIn("[snap.span]", err)
                    self.assertIn("cây bench", err)


# Ảnh chụp của 9 lượt đo thật b9 (b9 fix7): xem đầu tệp real_snaps.txt.
REAL_SNAPS = os.path.join(HERE, "real_snaps.txt")
REAL_LABELS = ["off1", "off2", "off2b", "auto1", "gauge", "p1", "p2", "pfix1", "pfix2"]


def real_logs():
    """{nhãn: [dòng]} của real_snaps.txt (CLK_TCK, spinners, ảnh chụp; bỏ dòng chú thích)."""
    logs, cur = {}, None
    with open(REAL_SNAPS, encoding="utf-8") as f:
        for line in f.read().splitlines():
            m = re.match(r"^# log (\S+) ", line)
            if m:
                cur = logs.setdefault(m.group(1), [])
            elif not line.startswith("#"):
                cur.append(line)
    return logs


def snap_fields(line):
    """(uptime Decimal, cpu, tree) của một dòng ảnh chụp."""
    m = parse.SNAP_LINE.match(line)
    return Decimal(m.group(4)), [int(x) for x in m.group(5).split()], [int(m.group(k)) for k in range(6, 10)]


def shift_snap(line, du=Decimal(0), dcpu=(0,) * 8, dtree=(0,) * 4):
    """Dòng ảnh chụp với uptime + `du`, mỗi cột cpu, tree cộng một hằng."""
    u, c, t = snap_fields(line)
    line = re.sub(r"uptime \S+,", f"uptime {u + du},", line, count=1)
    line = re.sub(r"cpu [0-9 ]+,", "cpu " + " ".join(str(x + d) for x, d in zip(c, dcpu)) + ",", line, count=1)
    return re.sub(r"tree [0-9 ]+$", "tree " + " ".join(str(x + d) for x, d in zip(t, dtree)), line, count=1)


class RealSnapshotTest(unittest.TestCase):
    """b9 fix7, mục 2 của QC pathb9-fix6 r2, trên ảnh chụp THẬT (real_snaps.txt): mọi lượt thật qua mọi ô ảnh chụp (kể
    cả [snap.span] mới), và log ghép thật `off1` + `off2` (cùng lần khởi động home1) bị từ chối ở mọi điểm cắt, kể cả khi
    phần sau được dịch uptime và cây bench một hằng (kiểu ghép của QC lọt fix6 ở 23/23 điểm cắt)."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def error(self, lines):
        """Lỗi ô ảnh chụp (`check_snapshots`) của log chỉ có dòng ảnh chụp, hay None."""
        path = write(self.folder, "real.log", lines)
        _, _, _, snaps, _, clk, spinners = parse.parse(path)
        try:
            parse.check_snapshots(path, snaps, clk, len(snaps), spinners)
        except parse.DataError as e:
            return str(e)
        return None

    def test_every_real_run_passes(self):
        logs = real_logs()
        self.assertEqual(list(logs), REAL_LABELS)
        gaps, worst = 0, 0
        for label, lines in logs.items():
            with self.subTest(log=label):
                self.assertIsNone(self.error(lines))
                snaps = [snap_fields(line) for line in lines if parse.SNAP_LINE.match(line)]
                for done, start in zip(snaps[1::2], snaps[2::2]):
                    gaps += 1
                    worst = max(worst, abs(sum(start[1]) - sum(done[1]) - 28 * 100 * (start[0] - done[0])))
        # 113 khoảng; Σ tick lệch k · CLK_TCK · Δuptime nhiều nhất 27 tick (≈ 0,01 s, độ phân giải của uptime), dưới
        # một phần mười trần 280 tick.
        self.assertEqual(gaps, 113)
        self.assertLessEqual(worst, 28)

    def test_real_splices_are_rejected_at_every_cut(self):
        logs = real_logs()
        x = [line for line in logs["off1"] if parse.SNAP_LINE.match(line)]
        y = [line for line in logs["off2"] if parse.SNAP_LINE.match(line)]
        self.assertEqual((len(x), len(y)), (48, 48))
        tally = {}
        for at in range(1, 24):
            (u0, c0, t0), (u1, c1, t1) = snap_fields(x[2 * at - 1]), snap_fields(y[2 * at])
            same_cpu = [a - b for a, b in zip(c0, c1)]
            same_tree = [a - b for a, b in zip(t0, t1)]
            close = u0 + Decimal("0.01") - u1
            # Biến thể: (tên, uptime, cpu, cây của phần sau, mã phải có).
            variants = (
                ("thô", Decimal(0), [0] * 8, [0] * 4, ("[snap.order]", "[snap.gap]", "[snap.span]")),
                ("dịch uptime", close, [0] * 8, [0] * 4, ("[snap.order]", "[snap.span]")),
                ("dịch uptime và cây (kiểu QC)", close, [0] * 8, same_tree, ("[snap.span]",)),
                ("dịch uptime và cpu", close, same_cpu[:3] + [same_cpu[3] + 28] + same_cpu[4:], [0] * 4,
                 ("[snap.order]", "[snap.span]")),
                # Bộ đếm liền mạch với khoảng uptime thật (≥ 756 s): chỉ [snap.gap] bắt được.
                ("khoảng dài liền mạch", Decimal(0),
                 same_cpu[:3] + [same_cpu[3] + int(2800 * (u1 - u0))] + same_cpu[4:], same_tree, ("[snap.gap]",)))
            for name, du, dc, dt, need in variants:
                with self.subTest(at=at, variant=name):
                    lines = (["CLK_TCK 100"] + x[:2 * at]
                             + [shift_snap(line, du, dc, dt) for line in y[2 * at:]])
                    err = self.error(lines)
                    self.assertIsNotNone(err)
                    self.assertTrue(any(tag in err for tag in need), err)
                    tally[name] = tally.get(name, 0) + 1
        self.assertEqual(set(tally.values()), {23})


class VerdictOneTest(unittest.TestCase):
    """Kết luận một lượt (`Auto`, đăng ký b9): điều kiện 7.3 áp cho đúng một lượt."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def test_pure_rule(self):
        self.assertEqual(parse.verdict_one(S(8, 8, 2.0, -2.0, 2.0, 5.0)), parse.PASS)
        self.assertEqual(parse.verdict_one(S(8, 8, 2.01, -2.0, 2.0, 5.0)), parse.FAIL)
        # Không phân giải (IQR tới ±6) nhưng 12 > 2 và 12 > 8 ⇒ hồi quy lớn.
        self.assertEqual(parse.verdict_one(S(8, 8, 12.0, -6.0, 6.0, 8.0)), parse.FAIL)
        # 12 bằng |A/A'| lớn nhất ⇒ không hồi quy lớn; không phân giải ⇒ chưa đủ.
        self.assertEqual(parse.verdict_one(S(8, 8, 12.0, -6.0, 6.0, 12.0)), parse.INSUFFICIENT)
        self.assertEqual(parse.verdict_one(S(7, 20, 0.0, -0.5, 0.5, 1.0)), parse.INSUFFICIENT)
        self.assertEqual(parse.verdict_one(S(20, 20, 0.5, -1.0, 2.01, 3.0)), parse.INSUFFICIENT)
        self.assertEqual(parse.verdict_one(S(0, 0, None, None, None, None)), parse.INSUFFICIENT)

    def one(self, run):
        path = write(self.folder, "auto.log", log_lines(24, config="Auto", **run))
        code, out, err = call(["--verdict-one", path, "--rounds", "24"])
        self.assertEqual(code, 0, out + err)
        keys = dict(re.findall(r"^VERDICT_ONE_KEY (\S+)=(.+)$", out, re.M))
        self.assertEqual(sorted(keys), sorted(parse.BOUND))
        return keys, re.search(r"^VERDICT_ONE=(.+)$", out, re.M).group(1), out

    def test_pass_at_one_percent(self):
        keys, overall, out = self.one({"factor": pattern(1.0, 1.0)})
        self.assertEqual(set(keys.values()), {parse.PASS})
        self.assertEqual(overall, parse.PASS)
        self.assertIn("| render:Off | +1.00 | có | ĐẠT |", out)

    def test_fail_at_three_percent(self):
        keys, overall, _ = self.one({"factor": pattern(3.0, 1.0)})
        self.assertEqual(overall, parse.FAIL)

    def test_insufficient_over_a_wide_floor(self):
        keys, overall, _ = self.one({"factor": pattern(3.0, 5.0)})
        self.assertEqual(set(keys.values()), {parse.INSUFFICIENT})

    def test_broken_log_is_a_data_error(self):
        path = write(self.folder, "auto.log", log_lines(2, clk=False, config="Auto"))
        code, out, err = call(["--verdict-one", path, "--rounds", "2"])
        self.assertEqual(code, 2)
        self.assertNotIn("VERDICT_ONE=", out)


# --- chế độ path ------------------------------------------------------------------------------------------------------

# Cảnh hit (tính tay): V, I, P; byte = 12V + 4I + 32P.
#   H1: 12·6400 + 4·18600 + 32·100 = 76800 + 74400 + 3200 = 154400
#   H2: 12·10000 + 4·29994 + 32 = 120000 + 119976 + 32 = 240008
#   H3: 12·40000 + 4·120000 + 32 = 480000 + 480000 + 32 = 960032
HIT_VIP = {"H1": (6400, 18600, 100), "H2": (10000, 29994, 1), "H3": (40000, 120000, 1)}
BASE_BYTES = 25600
BASE_ENCODE = 1_000_000
BASE_UPLOAD = 200_000
ACOUNT_STEPS = 10_000
# Cận I-P9 của log giả (b9 fix2: probe in hai cap lớn nhất): B1..B3 hai cap 500.000 ⇒ cận 5.000.000; B4 hai cap U_PATH
# ⇒ 36.000.000; Σcap 40.000.000 (B1..B3: 2·500.000 ≤ 40 triệu ≤ 500.000 + 99·500.000; B4: 32 triệu ≤ 40 triệu ≤ 10·U_PATH).
IP9_CAPS = {"B1": (500_000, 500_000), "B2": (500_000, 500_000), "B3": (500_000, 500_000), "B4": (16_000_000, 16_000_000)}
SUM_CAPS = 40_000_000


def tess_segments(case):
    """Số đoạn của ca `tess` như probe thật (b9 fix1, `pfix1`): tô = n + 4 (n ≤ 99.996), nét = n + 1 (n ≤ 99.999)."""
    _, kind, size, _ = case.split("-")
    n = {"1k": 1_000, "10k": 10_000, "100k": 100_000}[size]
    return min(n, 99_996) + 4 if kind == "fill" else min(n, 99_999) + 1


def tess_units(case):
    """Công giả của ca: 1.000 · đoạn (ca 100k: 150 · đoạn = 15 triệu ≤ `U_PATH`)."""
    segs = tess_segments(case)
    return 150 * segs if segs >= 100_000 else 1000 * segs


def probe_reps(ns):
    """Số lần lặp của probe khi mọi lần dài `ns` (vòng lặp `repeat` của probe_tess.rs): ít nhất 3, dừng khi tổng ≥ 0,2 s
    hay đủ 30 lần."""
    n = 3
    while n < 30 and n * ns < 200_000_000:
        n += 1
    return n


def hit_bytes(scene):
    v, i, p = HIT_VIP[scene]
    return 12 * v + 4 * i + 32 * p


class PathLog:
    """Log giả, HỢP LỆ ĐẦY ĐỦ, của `MODE=path bash run.sh` (b9 fix2): mỗi dòng thoả mọi ô của bảng ràng buộc chéo ở
    đầu phần `path` của parse.py (tóm tắt khớp dòng khung, thứ tự `hit`/`miss` theo vòng, scale theo kịch bản và theo
    tên ca, số đoạn theo ca, cận I-P9 theo hai cap, hai dòng `OTHERS_*` quanh các vòng). Mặc định mọi hàng ĐẠT
    (`create_buffer_init`: BÁO SỐ). Mọi số là hàm của vòng để test đổi từng chỗ:

    - `hit_ns(vòng, cảnh)`: ns/đỉnh thêm vào `encode_ns` (mặc định H1 50, H2 30, H3 20);
    - `hit(vòng, cảnh)`, `hitv(cảnh, vòng)`: ghi đè trường dòng `hit` của ví dụ / `hitv` của probe (`bytes` của
      `hitv` tính lại từ V, I, P trừ khi ghi đè);
    - `miss_ns(vòng, ca)`: ns/đoạn thêm vào `encode_ns` của khối miss (mặc định 150);
    - `miss(vòng, ca, khối)`: ghi đè trường dòng `miss` (ca stroke100k mặc định bị từ chối: 60 lỗi Budget mỗi khối);
    - `ratio(vòng, ca)`: ns/u của probe (mặc định 0,5; units = `tess_units(ca)`); `tess(vòng, ca)`: ghi đè;
    - `acount_ns(vòng, ca)`: ns/bước (mặc định 60); `acount(vòng, ca)`: ghi đè (vd. `{"result": "err"}`);
    - `burst(kịch bản, vòng)`: `(số khung, app tự xin)` của đợt 1 (mặc định (3, 0)); khung bframe sinh khớp;
      `bframe(kịch bản, đợt, khung, vòng)`: ghi đè trường một dòng `bframe`;
    - `ip9_units(kịch bản, vòng)`: công từng khung (mặc định 3 khung 4,1 triệu; B4 1 khung, `result=budget`);
      `ip9sum` tính từ đó, `ip9sum(kịch bản, vòng)` ghi đè; `ip9(kịch bản, khung, vòng)` ghi đè một dòng `ip9`;
    - `external(vòng)`: tải_ngoài (mặc định 0,1);
    - `others`: (OTHERS_START, OTHERS_END), `None` ⇒ không ghi dòng đó (mặc định (0, 0));
    - `fix1`: dạng log của kit b9 fix1 (`ip9sum` không có `cap1`, `cap2`), chỉ đọc với `--fix1-log --legacy-log`;
    - `legacy_order`: như log cũ của b9 (mọi dòng `round=0`, khối miss luôn trước, cảnh hit không xoay);
    - `run`: số thứ tự lượt giả (uptime của ảnh chụp khác nhau giữa các lượt, b9 fix3);
    - `meta`: dòng `KIT_META` (b9 fix5): mặc định có (MODE `path`, cấu hình `path`), trừ log `fix1` (lịch sử); dict ghi đè
      trường, `None` ⇒ không có dòng.
    """

    def __init__(self, rounds=5, **kw):
        self.rounds = rounds
        self.hit_ns = kw.get("hit_ns", lambda r, s: {"H1": 50, "H2": 30, "H3": 20}[s])
        self.hit = kw.get("hit", lambda r, s: {})
        self.hitv = kw.get("hitv", lambda s, r: {})
        self.miss_ns = kw.get("miss_ns", lambda r, c: 150)
        self.miss = kw.get("miss", lambda r, c, k: {})
        self.ratio = kw.get("ratio", lambda r, c: 0.5)
        self.tess = kw.get("tess", lambda r, c: {})
        self.acount_ns = kw.get("acount_ns", lambda r, c: 60)
        self.acount = kw.get("acount", lambda r, c: {})
        self.burst = kw.get("burst", lambda name, r: (3, 0))
        self.ip9_units = kw.get("ip9_units", lambda name, r: [749_300] if name == "B4" else [4_100_000] * 3)
        self.ip9sum = kw.get("ip9sum", lambda name, r: {})
        self.ip9 = kw.get("ip9", lambda name, frame, r: {})
        self.bframe = kw.get("bframe", lambda name, burst, frame, r: {})
        self.external = kw.get("external", lambda r: 0.1)
        self.others = kw.get("others", (0, 0))
        self.fix1 = kw.get("fix1", False)
        self.legacy_order = kw.get("legacy_order", False)
        self.run = kw.get("run", 0)
        self.meta = kw.get("meta", None if self.fix1 else True)

    @staticmethod
    def kv(head, fields):
        return head + " " + " ".join(f"{k}={v}" for k, v in fields.items())

    def frame_report(self, r):
        rr = 0 if self.legacy_order else r
        out = ["## path (WP-PATH b9): 60 khung x 1 vòng, mức Timings, đích 1280x720 dp, adapter giả", ""]
        rows = {"base": {"scene": "base", "round": rr, "paths": 0, "verts": 0, "frames": 60,
                         "encode_p50_ns": BASE_ENCODE, "upload_p50_ns": BASE_UPLOAD, "render_p50_ns": 5_000_000,
                         "instance_bytes": BASE_BYTES, "bytes_uploaded": BASE_BYTES, "buffers": 2, "batches": 1,
                         "passes": 1, "dropped": 0}}
        for scene, (v, _, p) in HIT_VIP.items():
            rows[scene] = {
                "scene": scene, "round": rr, "paths": p, "verts": "-" if scene == "H3" else v, "frames": 60,
                "encode_p50_ns": BASE_ENCODE + self.hit_ns(r, scene) * v, "upload_p50_ns": BASE_UPLOAD + 1_000_000,
                "render_p50_ns": 5_000_000 + 2 * v, "instance_bytes": BASE_BYTES + hit_bytes(scene),
                "bytes_uploaded": BASE_BYTES + hit_bytes(scene), "buffers": 5, "batches": 2, "passes": 1, "dropped": 0}
        for scene in rows:
            rows[scene].update(self.hit(r, scene))
        n = len(parse.HIT_ALL)
        for k in range(n):
            out.append(self.kv("PATHM hit", rows[parse.HIT_ALL[(k + rr) % n]]))
        for case, lines in parse.MISS_CASES.items():
            rejected = case == "stroke100k"
            kinds = ("miss", "hit") if rr % 2 == 0 else ("hit", "miss")
            for kind in kinds:
                enc = "-" if rejected else 100_000 + (self.miss_ns(r, case) * lines if kind == "miss" else 0)
                fields = {"case": case, "kind": kind, "round": rr, "lines": lines, "segments": lines + 1,
                          "frames": 60, "encode_p50_ns": enc,
                          "render_p50_ns": 300_000 + (200 * lines if kind == "miss" else 0),
                          "errors": 60 if rejected else 0, "budget_errors": 60 if rejected else 0,
                          "dropped": 60 if rejected else 0, "instance_bytes": 0 if rejected else 32}
                fields.update(self.miss(r, case, kind))
                out.append(self.kv("PATHM miss", fields))
        out.append(self.kv("PATHM reject", {"scenario": "B4", "round": rr, "paths": 10, "frames": 60,
                                            "encode_p50_ns": 2_000_000, "render_p50_ns": 3_000_000, "errors": 60,
                                            "budget_errors": 60, "dropped": 600}))
        for name in parse.HEADLESS_BURSTS:
            paths = parse.BURSTS[name]
            sums = []
            for burst in (0, 1):
                frames, asked = (3, 0) if burst == 0 else self.burst(name, r)
                for f in range(1, frames + 1):
                    fields = {"scenario": name, "scale": {"B1": 1, "B2": 1, "B3": 2}[name], "burst": burst,
                              "frame": f, "frame_ns": 9_000_000 + f, "encode_ns": 4_000_000, "upload_ns": 1_000_000,
                              "deferred": 0 if f == frames else 40, "dropped": 0, "instance_bytes": 1000,
                              "outcome": "Presented"}
                    fields.update(self.bframe(name, burst, f, r))
                    out.append(self.kv("PATHM bframe", fields))
                sums.append({"scenario": name, "burst": burst, "paths": paths, "frames": frames,
                             "app_requested": asked})
            out += [self.kv("PATHM bsum", s) for s in sums]
        out.append("PATHM done")
        return out

    def probe(self, r):
        out = ["", "running 2 tests", "test graphics::path::perf_probe::perf_probe_tess ... "]
        for case in parse.TESS_CASES:
            segs = tess_segments(case)
            units = tess_units(case)
            rejected = case.startswith("poly-miter-100k") or case.startswith("poly-round-100k")
            ns = round(self.ratio(r, case) * units)
            fields = {"case": case, "segments": segs, "scale": case[-1], "tol": 0.05,
                      "result": "err" if rejected else "ok", "verts": "-" if rejected else 3 * segs,
                      "indices": "-" if rejected else 6 * segs, "reps": probe_reps(ns), "ns_median": ns, "ns_max": ns + 10,
                      "units": units, "u_full": "-" if rejected else units}
            fields.update(self.tess(r, case))
            out.append(self.kv("PROBE tess", fields))
        for case in parse.ACOUNT_CASES:
            ns_per_step = self.acount_ns(r, case)
            fields = {"case": case, "result": "ok", "steps": ACOUNT_STEPS, "activity": 5,
                      "reps": probe_reps(ns_per_step * ACOUNT_STEPS),
                      "ns_median": ns_per_step * ACOUNT_STEPS, "ns_per_step": f"{ns_per_step:.2f}", "weight": 170}
            over = self.acount(r, case)
            if over.get("result") == "err":
                fields = {"case": case, "result": "err", "reason": "invalid_path:_quá_lớn"}
            fields.update({k: v for k, v in over.items() if k != "result" or v != "err"})
            out.append(self.kv("PROBE acount", fields))
        out += ["PROBE end tess", "ok", "test offscreen::perf_probe::perf_probe_frame ... "]
        for scene, (v, i, p) in HIT_VIP.items():
            fields = {"scene": scene, "paths": p, "verts": v, "indices": i, "hits": p, "misses": 0, "culled": 0,
                      "dropped": 0, "bytes": None, "instance_bytes": hit_bytes(scene),
                      "closed_verts": "-" if scene == "H3" else v}
            fields.update(self.hitv(scene, r))
            if fields["bytes"] is None:
                fields["bytes"] = 12 * fields["verts"] + 4 * fields["indices"] + 32 * fields["paths"]
            out.append(self.kv("PROBE hitv", fields))
        for name, paths in parse.BURSTS.items():
            units = self.ip9_units(name, r)
            cap1, cap2 = IP9_CAPS[name]
            bound = parse.FRAME_UNITS + cap1 + cap2
            for k, u in enumerate(units, 1):
                fields = {"scenario": name, "frame": k, "units": u, "bound": bound,
                          "deferred": 0 if k == len(units) else 40, "misses": paths, "hits": 0,
                          "result": "budget" if name == "B4" else "ok"}
                fields.update(self.ip9(name, k, r))
                out.append(self.kv("PROBE ip9", fields))
            fields = {"scenario": name, "paths": paths, "frames": len(units), "max_units": max(units),
                      "bound": bound, "over": sum(u > bound for u in units), "sum_caps": SUM_CAPS}
            if not self.fix1:
                fields.update({"cap1": cap1, "cap2": cap2})
            fields.update(self.ip9sum(name, r))
            out.append(self.kv("PROBE ip9sum", fields))
        out += ["PROBE end frame", "ok"]
        return out

    def lines(self):
        start_others, end_others = self.others
        head = []
        if self.meta is not None:
            head = [meta_line("path", "path", self.rounds, self.meta if isinstance(self.meta, dict) else None)]
        out = (["== MODE path, config path"] + head + ([] if start_others is None else [f"OTHERS_START={start_others}"])
               + [f"CLK_TCK {CLK}"])
        snaps = snap_rounds(self.rounds, self.external, run=self.run)
        for r in range(self.rounds):
            start, done = snaps[r]
            out.append(start)
            out.append(f"=== round {r} path frame_report")
            out += self.frame_report(r)
            out.append(f"=== round {r} path probe")
            out += self.probe(r)
            out.append(done)
        if end_others is not None:
            out.append(f"OTHERS_END={end_others}")
        return out


def path_call(folder, lines, rounds=5, name="path.log", fix1=False):
    p = write(folder, name, lines)
    return call(["--path", p, "--rounds", str(rounds)] + (["--fix1-log", "--legacy-log", "pfix1"] if fix1 else []))


def path_verdicts(out):
    return dict(re.findall(r"^PATH_VERDICT_KEY (\S+)=(.+)$", out, re.M))


def path_keys(out):
    """`{(hàng, khoá): (trạng thái, số mẫu)}` từ các dòng `PATH_KEY`."""
    return {(row, key): (status, int(n))
            for row, key, status, n in re.findall(r"^PATH_KEY (\S+) (\S+)=(.+?) mẫu=(\d+)", out, re.M)}


def drop_lines(lines, predicate, round_=None):
    """Bỏ các dòng thoả `predicate` (chỉ trong vòng `round_` nếu có)."""
    out, r = [], None
    for line in lines:
        m = re.match(r"^== round (\d+) start", line)
        if m:
            r = int(m.group(1))
        if (round_ is None or r == round_) and predicate(line):
            continue
        out.append(line)
    return out


def edit_line(lines, startswith, old, new, round_=None, count=1):
    """Thay `old` bằng `new` trong `count` dòng đầu bắt đầu bằng `startswith` (chỉ vòng `round_` nếu có)."""
    out, r, done = [], None, 0
    for line in lines:
        m = re.match(r"^== round (\d+) start", line)
        if m:
            r = int(m.group(1))
        if done < count and (round_ is None or r == round_) and line.startswith(startswith):
            assert old in line, (old, line)
            line = line.replace(old, new)
            done += 1
        out.append(line)
    assert done == count, (startswith, old, done)
    return out


class PathPureTest(unittest.TestCase):
    def test_key_status_by_hand(self):
        lim = 100.0
        self.assertEqual(parse.key_status([50, 60, 99], lim), parse.PASS)
        # trung vị 110 > 100 và nhỏ nhất 101 > 100 ⇒ KHÔNG ĐẠT.
        self.assertEqual(parse.key_status([101, 110, 120], lim), parse.FAIL)
        # trung vị 110 > 100 nhưng nhỏ nhất 90 ≤ 100 ⇒ chưa đủ.
        self.assertEqual(parse.key_status([90, 110, 120], lim), parse.INSUFFICIENT)
        # trung vị 100 (biên được nhận) ⇒ đạt.
        self.assertEqual(parse.key_status([90, 100, 130], lim), parse.PASS)
        # ít hơn 3 mẫu hợp lệ ⇒ chưa đủ, kể cả khi mọi mẫu rất xa ngưỡng.
        self.assertEqual(parse.key_status([500, 500], lim), parse.INSUFFICIENT)
        self.assertEqual(parse.key_status([1, 1], lim), parse.INSUFFICIENT)
        self.assertEqual(parse.key_status([], lim), parse.INSUFFICIENT)

    def test_limit_verdict_needs_every_required_key(self):
        lim = 100.0
        req = ["a", "b"]
        self.assertEqual(parse.limit_verdict({"a": [50] * 3, "b": [60] * 3}, lim, req), parse.PASS)
        # Khoá b thiếu (hay rỗng) ⇒ không còn bị loại như trước fix1: CHƯA ĐỦ DỮ LIỆU.
        self.assertEqual(parse.limit_verdict({"a": [50] * 3}, lim, req), parse.INSUFFICIENT)
        self.assertEqual(parse.limit_verdict({"a": [50] * 3, "b": []}, lim, req), parse.INSUFFICIENT)
        self.assertEqual(parse.limit_verdict({"a": [50] * 3, "b": [60] * 2}, lim, req), parse.INSUFFICIENT)
        # Khoá khác đủ bằng chứng KHÔNG ĐẠT ⇒ KHÔNG ĐẠT thắng khoá thiếu.
        self.assertEqual(parse.limit_verdict({"a": [150] * 3}, lim, req), parse.FAIL)
        self.assertEqual(parse.limit_verdict({}, lim, req), parse.INSUFFICIENT)
        self.assertEqual(parse.row_verdict({}, []), parse.INSUFFICIENT)

    def test_combine(self):
        self.assertEqual(parse.combine(parse.PASS, parse.PASS), parse.PASS)
        self.assertEqual(parse.combine(parse.FAIL, parse.FAIL), parse.FAIL)
        self.assertEqual(parse.combine(parse.REPORT, parse.REPORT), parse.REPORT)
        self.assertEqual(parse.combine(parse.PASS, parse.FAIL), parse.INSUFFICIENT)
        self.assertEqual(parse.combine(parse.INSUFFICIENT, parse.INSUFFICIENT), parse.INSUFFICIENT)
        self.assertEqual(parse.combine(parse.PASS, parse.INSUFFICIENT), parse.INSUFFICIENT)
        self.assertEqual(parse.combine(parse.REPORT, parse.INSUFFICIENT), parse.INSUFFICIENT)

    def test_registered_limits(self):
        self.assertEqual((parse.HIT_LIMIT_NS, parse.MISS_LIMIT_NS, parse.RATIO_LIMIT, parse.ACTIVITY_COUNT,
                          parse.MIN_CLEAN_PATH, parse.FRAME_UNITS, parse.PATH_FRAMES, parse.IP9_MAX_FRAMES),
                         (100.0, 2000.0, 1.0, 170, 3, 4_000_000, 60, 1_000))
        self.assertEqual(len(parse.TESS_CASES), 30)
        self.assertEqual(len(parse.ACOUNT_CASES), 13)
        self.assertEqual(parse.MISS_EXPECTED_REJECT, {"stroke100k"})

    def test_cases_match_the_fixtures_and_the_probe(self):
        root = os.path.join(HERE, "..", "..")
        with open(os.path.join(root, "crates", "macon-engine", "examples", "frame_report", "path_fixtures.rs"),
                  encoding="utf-8") as f:
            fixtures = f.read()
        self.assertIn("pub(crate) const LINES_100K: usize = 99_999;", fixtures)
        miss = re.search(r"MISS_CASES: \[\(&str, usize\); 3\] =\s*\[(.*?)\];", fixtures, re.S).group(1)
        values = {"1_000": 1000, "10_000": 10000, "LINES_100K": 99999}
        self.assertEqual({k: values[v] for k, v in re.findall(r'\("(\w+)", (\w+)\)', miss)}, parse.MISS_CASES)
        bursts = re.search(r"BURSTS: \[\(&str, f32, usize\); 4\] =\s*\[(.*?)\];", fixtures, re.S).group(1)
        self.assertEqual({k: int(n) for k, _, n in re.findall(r'\("(\w+)", ([\d.]+), (\d+)\)', bursts)},
                         parse.BURSTS)
        with open(os.path.join(HERE, "probe_tess.rs"), encoding="utf-8") as f:
            probe = f.read()
        self.assertIn('format!("poly-{kind}-{tag}-s{scale}")', probe)
        self.assertIn('format!("bez-{kind}-{tag}-s{scale}")', probe)
        self.assertIn('format!("ring-{n}-s1")', probe)
        self.assertIn("const MIN_REPS: usize = 3;", probe)
        self.assertIn("const MAX_REPS: usize = 30;", probe)
        with open(os.path.join(HERE, "probe_frame.rs"), encoding="utf-8") as f:
            self.assertIn("const IP9_MAX_FRAMES: u64 = 1_000;", f.read())

    def test_registered_constants_match_the_sources(self):
        # Bảng ràng buộc chéo, cột "7.1" (b9 fix2): scale từng kịch bản, path và V đóng từng cảnh, trần U_PATH của
        # parser phải là của fixture và mã thật, không chép tay lệch.
        root = os.path.join(HERE, "..", "..", "crates", "macon-engine")
        with open(os.path.join(root, "examples", "frame_report", "path_fixtures.rs"), encoding="utf-8") as f:
            fixtures = f.read()
        bursts = re.search(r"BURSTS: \[\(&str, f32, usize\); 4\] =\s*\[(.*?)\];", fixtures, re.S).group(1)
        self.assertEqual({k: float(x) for k, x, _ in re.findall(r'\("(\w+)", ([\d.]+), (\d+)\)', bursts)},
                         parse.BURST_SCALES)
        scenes = dict((k, (int(p), c)) for k, p, c in
                      re.findall(r'\("(H\d)", h\d, (\d+), (Some\([\d_]+\)|None)\)', fixtures))
        self.assertEqual(set(scenes), {"H1", "H2", "H3"})
        for k, (paths, closed) in scenes.items():
            self.assertEqual(parse.HIT_PATHS[k], paths, k)
            want = None if closed == "None" else int(closed[5:-1].replace("_", ""))
            self.assertEqual(parse.HIT_CLOSED[k], want, k)
        # `miss` của ví dụ và ca probe `poly-miter-*-s1` cùng hình: segments = lines + 1 ở cả hai bảng.
        for case, lines in parse.MISS_CASES.items():
            self.assertEqual(parse.tess_segments(parse.MISS_PROBE[case]), lines + 1, case)
        with open(os.path.join(root, "src", "graphics", "path.rs"), encoding="utf-8") as f:
            self.assertIn(f"pub(crate) const U_PATH: u64 = {parse.U_PATH:_};", f.read())
        # Probe dùng thẳng hằng của crate, không chép số (#176 mục 5).
        with open(os.path.join(HERE, "probe_frame.rs"), encoding="utf-8") as f:
            probe = f.read()
        self.assertNotRegex(probe, r"\bconst U_PATH\b|16_?000_?000")
        self.assertRegex(probe, r"(?m)^use crate::graphics::path::\{[^}]*\bU_PATH\b[^}]*\};")


class PathCase(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def run_lines(self, lines, rounds=5, code=0):
        c, out, err = path_call(self.folder, lines, rounds)
        self.assertEqual(c, code, out + err)
        return path_verdicts(out), path_keys(out), out

    def run_log(self, log, rounds=5, code=0):
        return self.run_lines(log.lines(), rounds, code)

    def bad(self, lines, *words, rounds=5):
        code, out, err = path_call(self.folder, lines, rounds)
        self.assertEqual(code, 2, out + err)
        self.assertNotIn("PATH_VERDICT_KEY", out)
        self.assertNotIn("Traceback", err)
        for word in words:
            self.assertIn(word, err)
        return err


def L(**kw):
    return PathLog(**kw).lines()


def _only(cond, value):
    return value if cond else {}


def _insert_after(lines, marker, text):
    out = list(lines)
    out.insert(out.index(marker) + 1, text)
    return out


def _all_ip9_bounds(value):
    """Mọi dòng `ip9` và `ip9sum` ghi cùng một cận `value` (tự nhất quán giữa dòng khung và tóm tắt)."""
    return L(ip9=lambda n, k, r: {"bound": value}, ip9sum=lambda n, r: {"bound": value})


def swap_parts(lines, r):
    """Đảo nguyên hai khối `frame_report` và `probe` (kèm dòng đầu phần, dòng kết thúc) của vòng `r`."""
    a, b = lines.index(f"=== round {r} path frame_report"), lines.index(f"=== round {r} path probe")
    z = next(k for k in range(b, len(lines)) if lines[k].startswith(f"== round {r} done"))
    return lines[:a] + lines[b:z] + lines[a:b] + lines[z:]


# Bảng ràng buộc chéo (b9 fix2): MỖI ô của `parse.CROSS_RULES` có đúng một đột biến ở đây. Loại: "E" = log sai
# (PARSE_ERROR, mã 2, không kết luận), "D" = số tất định lệch giữa các vòng (mã 1, dòng `PATH_DETERMINISTIC_DIFF`
# mang mã ô), "I" = log đúng dạng nhưng điều kiện dùng số không thoả (mã 0, khoá CHƯA ĐỦ DỮ LIỆU mang mã ô).
# Giá trị: (loại, hàm trả các dòng log, hàng phải thành CHƯA ĐỦ DỮ LIỆU với "D"/"I").
CROSS_MUTATIONS = {
    "run.others_lines": ("E", lambda: L(others=(None, 0)), None),
    "run.others_zero": ("E", lambda: L(others=(0, 1)), None),
    "run.skipped": ("E", lambda: _insert_after(L(), "=== round 1 path probe", "SKIPPED: không có adapter"), None),
    "probe.order": ("E", lambda: move_line(L(), "PROBE end tess", -1, round_=2), None),
    "part.order": ("E", lambda: swap_parts(L(), 1), None),
    "run.registered_rounds": ("V", lambda: PathLog(rounds=4).lines(), None),
    "run.distinct": ("V", lambda: L(), None),
    "snap.clk": ("E", lambda: [("CLK_TCK 1000" if line.startswith("CLK_TCK") else line) for line in L()], None),
    "snap.tree": ("E", lambda: edit_snap(L(), "== round 1 done", lambda u, c, t: (u, c, t[:2] + [t[2] + 10 ** 7, t[3]])),
                  None),
    "snap.order": ("E", lambda: edit_snap(L(), "== round 2 start", lambda u, c, t: (u, c, [0, 0, 0, 0])), None),
    "snap.cpus": ("E", lambda: edit_snap(L(), "== round 1 done", lambda u, c, t: (u, c[:3] + [c[3] + 10 ** 6] + c[4:], t)),
                  None),
    "fr.round": ("E", lambda: edit_line(L(), "PATHM reject ", "round=2", "round=0", round_=2), None),
    "fr.order": ("E", lambda: L(legacy_order=True), None),
    "fr.frames": ("E", lambda: edit_line(L(), "PATHM hit scene=H2 ", "frames=60", "frames=59"), None),
    "hit.paths": ("E", lambda: L(hit=lambda r, s: _only(s == "H1", {"paths": 99})), None),
    "hit.verts": ("E", lambda: L(hit=lambda r, s: _only(s == "H1" and r == 2, {"verts": 6401})), None),
    "hit.bytes": ("I", lambda: L(hit=lambda r, s: _only(s == "H1", {"instance_bytes": BASE_BYTES + hit_bytes("H1") + 4})),
                  "hit_cpu_per_vertex"),
    "hit.det": ("D", lambda: L(hit=lambda r, s: _only(s == "H1" and r == 2, {"buffers": 6})), "hit_cpu_per_vertex"),
    "hitv.paths": ("E", lambda: L(hitv=lambda s, r: _only(s == "H2", {"paths": 2, "hits": 2})), None),
    "hitv.closed": ("E", lambda: L(hitv=lambda s, r: _only(s == "H1", {"closed_verts": 6401})), None),
    "hitv.bytes": ("E", lambda: L(hitv=lambda s, r: _only(s == "H2", {"bytes": hit_bytes("H2") + 12})), None),
    "hitv.mesh": ("E", lambda: L(hitv=lambda s, r: _only(s == "H1", {"indices": 18601,
                                                                       "instance_bytes": hit_bytes("H1") + 4})), None),
    "hitv.cache": ("I", lambda: L(hitv=lambda s, r: _only(s == "H2", {"hits": 0, "misses": 1})), "hit_cpu_per_vertex"),
    "hitv.v_closed": ("I", lambda: L(hitv=lambda s, r: _only(s == "H1", {"verts": 6403,
                                                                         "instance_bytes": hit_bytes("H1") + 36})),
                      "hit_cpu_per_vertex"),
    "hitv.det": ("D", lambda: L(hitv=lambda s, r: _only(s == "H1" and r == 2, {"indices": 18603,
                                                                                "instance_bytes": hit_bytes("H1") + 12})),
                 "hit_cpu_per_vertex"),
    "miss.lines": ("E", lambda: L(miss=lambda r, c, k: _only(c == "stroke1k", {"lines": 999})), None),
    "miss.segments": ("E", lambda: L(miss=lambda r, c, k: _only(c == "stroke1k", {"segments": 1000})), None),
    "miss.errors": ("E", lambda: L(miss=lambda r, c, k: _only(c == "stroke1k", {"errors": 61})), None),
    "miss.dropped": ("E", lambda: L(miss=lambda r, c, k: _only(c == "stroke1k" and k == "hit", {"dropped": 61})), None),
    "miss.det": ("D", lambda: L(miss=lambda r, c, k: _only(c == "stroke10k" and r == 4, {
        "errors": 60, "budget_errors": 60, "dropped": 60, "encode_p50_ns": "-"})), "miss_stroke_per_segment"),
    "reject.paths": ("E", lambda: edit_line(L(), "PATHM reject ", "paths=10", "paths=9"), None),
    "reject.errors": ("E", lambda: edit_line(L(), "PATHM reject ", "budget_errors=60", "budget_errors=61"), None),
    "reject.dropped": ("E", lambda: edit_line(L(), "PATHM reject ", "dropped=600", "dropped=601"), None),
    "reject.det": ("D", lambda: edit_line(L(), "PATHM reject ", "dropped=600", "dropped=599", round_=2), None),
    "bframe.scale": ("E", lambda: L(bframe=lambda n, b, f, r: _only(n == "B3", {"scale": 1})), None),
    "bframe.burst": ("E", lambda: L(bframe=lambda n, b, f, r: _only(n == "B1" and b == 1 and f == 1, {"burst": 2})),
                     None),
    "bframe.frames": ("E", lambda: drop_lines(L(), lambda l: l.startswith("PATHM bframe scenario=B2 scale=1 burst=1 frame=3 ")),
                      None),
    "bframe.counts": ("E", lambda: L(bframe=lambda n, b, f, r: _only(n == "B1" and b == 1 and f == 1, {"deferred": 101})),
                      None),
    "bframe.det": ("D", lambda: L(bframe=lambda n, b, f, r: _only(n == "B1" and b == 1 and f == 1 and r == 2,
                                                                   {"deferred": 41})), "ip11_frames"),
    "bsum.paths": ("E", lambda: edit_line(L(), "PATHM bsum scenario=B1 burst=1 ", "paths=100", "paths=99"), None),
    "bsum.det": ("D", lambda: L(burst=lambda name, r: (3 + r % 2, 0) if name == "B2" else (3, 0)), "ip11_frames"),
    "tess.scale": ("E", lambda: L(tess=lambda r, c: _only(c == "poly-miter-1k-s2", {"scale": 1})), None),
    "tess.segments": ("E", lambda: L(tess=lambda r, c: _only(c == "poly-fill-1k-s1", {"segments": 1000})), None),
    "tess.result": ("E", lambda: L(tess=lambda r, c: _only(c == "bez-fill-1k-s1", {
        "result": "err", "verts": 123, "indices": "-", "u_full": "-"})), None),
    "tess.units": ("E", lambda: L(tess=lambda r, c: _only(c == "poly-fill-1k-s1", {"u_full": 1_004_001})), None),
    "tess.reps": ("E", lambda: L(tess=lambda r, c: _only(c == "poly-fill-1k-s1", {"reps": 31})), None),
    "tess.ns": ("E", lambda: L(tess=lambda r, c: _only(c == "poly-fill-1k-s1", {"ns_max": 1})), None),
    "tess.median": ("E", lambda: L(tess=lambda r, c: _only(c == "poly-fill-1k-s1", {"ns_median": "502000.25"})), None),
    "tess.target": ("E", lambda: L(tess=lambda r, c: _only(c == "poly-fill-1k-s1", {"reps": 5})), None),
    "tess.det": ("D", lambda: L(tess=lambda r, c: _only(c == "poly-fill-1k-s1" and r == 2, {"verts": 3013})), "ns_le_u"),
    "acount.weight": ("E", lambda: L(acount=lambda r, c: _only(c == "ring-1000-s1", {"weight": 171})), None),
    "acount.reps": ("E", lambda: L(acount=lambda r, c: _only(c == "ring-1000-s1", {"reps": 2})), None),
    "acount.median": ("E", lambda: L(acount=lambda r, c: _only(c == "ring-1000-s1", {"ns_median": "600000.25"})), None),
    "acount.target": ("E", lambda: L(acount=lambda r, c: _only(c == "ring-1000-s1", {
        "steps": 10 ** 6, "ns_median": 60 * 10 ** 6, "reps": 9})), None),
    "acount.ns_per_step": ("E", lambda: L(acount=lambda r, c: _only(c == "ring-1000-s1", {"ns_per_step": "61.00"})), None),
    "acount.det": ("D", lambda: L(acount=lambda r, c: _only(c == "ring-1000-s1" and r == 1, {
        "steps": 20_000, "ns_median": 60 * 20_000})), "acount"),
    "ip9.frames": ("E", lambda: drop_lines(L(), lambda l: l.startswith("PROBE ip9 scenario=B2 frame=2 "), 3), None),
    "ip9.bound_line": ("E", lambda: L(ip9=lambda n, k, r: _only(n == "B1" and k == 2, {"bound": 5_000_001})), None),
    "ip9.result": ("E", lambda: edit_line(L(), "PROBE ip9 scenario=B2 frame=1 ", "result=ok", "result=budget"), None),
    "ip9.counts": ("E", lambda: L(ip9=lambda n, k, r: _only(n == "B1" and k == 1, {"hits": 1})), None),
    "ip9.det": ("D", lambda: L(ip9=lambda n, k, r: _only(n == "B1" and k == 1 and r == 2, {"misses": 99, "hits": 1})),
                "ip9"),
    "ip9sum.paths": ("E", lambda: L(ip9sum=lambda n, r: _only(n == "B1", {"paths": 99})), None),
    "ip9sum.max": ("E", lambda: L(ip9sum=lambda n, r: _only(n == "B1", {"max_units": 1})), None),
    "ip9sum.over": ("E", lambda: L(ip9sum=lambda n, r: _only(n == "B3", {"over": 1})), None),
    "ip9sum.bound": ("E", lambda: _all_ip9_bounds(999_999_999), None),
    "ip9sum.caps": ("E", lambda: L(ip9sum=lambda n, r: _only(n == "B1", {"cap1": 400_000, "cap2": 600_000})), None),
    "ip9sum.det": ("D", lambda: L(ip9sum=lambda n, r: _only(n == "B2" and r == 2, {"sum_caps": 39_000_000})), "ip9"),
}


class CrossRuleTest(PathCase):
    """Bảng ràng buộc chéo của parser (b9 fix2, bài học PM sau pathb9-r2): mỗi ô một đột biến, mã ô phải hiện trong
    thông báo. Log mặc định thoả mọi ô (`test_default_log_passes_every_row`)."""

    def test_every_rule_has_a_mutation_and_every_mutation_a_rule(self):
        self.assertEqual(set(CROSS_MUTATIONS), set(parse.CROSS_RULES))
        for rule, (kind, _, _) in CROSS_MUTATIONS.items():
            self.assertEqual(kind, parse.CROSS_RULES[rule][0], rule)

    def test_each_rule(self):
        for rule, (kind, build, row) in sorted(CROSS_MUTATIONS.items()):
            with self.subTest(rule=rule):
                tag = f"[{rule}]"
                if rule == "run.distinct":
                    # Hai đầu vào là cùng một lượt (hai bản chép giống hệt): không kết luận; `--path` từng bản vẫn đọc.
                    p1 = write(self.folder, "v1.log", build())
                    p2 = write(self.folder, "v2.log", build())
                    code, out, err = call(["--path-verdict", p1, p2, "--rounds", "5"])
                    self.assertEqual(code, 2, out + err)
                    self.assertIn(tag, err)
                    self.assertNotIn("PATH_VERDICT ", out)
                    code, out, err = call(["--path", p2, "--rounds", "5"])
                    self.assertEqual(code, 0, out + err)
                    continue
                if kind == "V":
                    # Kết luận hai lượt chỉ theo số vòng đăng ký (5); `--path` một lượt vẫn đọc được lượt thử ngắn.
                    p1 = write(self.folder, "v1.log", build())
                    p2 = write(self.folder, "v2.log", PathLog(rounds=4, run=1).lines())
                    code, out, err = call(["--path-verdict", p1, p2, "--rounds", "4"])
                    self.assertEqual(code, 2, out + err)
                    self.assertIn(tag, err)
                    self.assertNotIn("PATH_VERDICT ", out)
                    code, out, err = call(["--path", p1, "--rounds", "4"])
                    self.assertEqual(code, 0, out + err)
                    continue
                code, out, err = path_call(self.folder, build())
                if kind == "E":
                    self.assertEqual(code, 2, out + err)
                    self.assertIn(tag, err)
                    self.assertNotIn("PATH_VERDICT_KEY", out)
                    self.assertNotIn("Traceback", err)
                    continue
                self.assertEqual(code, 1 if kind == "D" else 0, out + err)
                if kind == "D":
                    self.assertRegex(out, rf"(?m)^PATH_DETERMINISTIC_DIFF .*{re.escape(tag)}")
                else:
                    self.assertRegex(out, rf"(?m)^PATH_KEY .*{re.escape(tag)}")
                if row is not None:
                    self.assertEqual(path_verdicts(out)[row], parse.INSUFFICIENT, out)


class PathFix2Test(PathCase):
    """Mục 1..8 của Codex pathb9-r2, từng ca đỏ trước / xanh sau."""

    def test_item1_bound_must_be_the_registered_formula(self):
        # Cận vô lý ở MỌI dòng khung và tóm tắt (tự nhất quán) trước đây vẫn ĐẠT.
        err = self.bad(_all_ip9_bounds(999_999_999), "[ip9sum.bound]")
        self.assertIn("4000000 + cap1 + cap2", err)
        # Cận lệch một đơn vị so với 4.000.000 + hai cap ⇒ log sai, kể cả khi mọi khung vẫn dưới cận.
        self.bad(_all_ip9_bounds(5_000_001), "[ip9sum.bound]")
        for caps in ({"cap1": 16_000_001, "cap2": 0}, {"cap1": 600_000, "cap2": 400_000, "sum_caps": 900_000},
                     {"cap1": 500_000, "cap2": 500_000, "sum_caps": 50_000_001}):
            with self.subTest(caps=caps):
                fields = dict(caps)
                bound = parse.FRAME_UNITS + fields["cap1"] + fields["cap2"]
                self.bad(L(ip9=lambda n, k, r: _only(n == "B1", {"bound": bound}),
                           ip9sum=lambda n, r: _only(n == "B1", dict(fields, bound=bound))), "[ip9sum.caps]")

    def test_item1_fix1_logs_get_the_range_check(self):
        # Log b9 fix1 (không cap): đọc được chỉ với --fix1-log (log lịch sử: cùng --legacy-log, b9 fix5), và cận vẫn
        # phải nằm trong khoảng suy ra từ Σcap.
        code, out, err = path_call(self.folder, L(fix1=True), fix1=True)
        self.assertEqual(code, 3, out + err)  # lượt lịch sử đọc xong (b9 fix6: 3, không 0)
        self.assertIn("--fix1-log", out)
        self.bad(L(fix1=True, meta=True), "thiếu trường cap1")
        code, out, err = path_call(self.folder, L(meta=None), fix1=True)
        self.assertEqual(code, 2, out + err)
        self.assertIn("trường lạ cap1", err)
        for bound in (999_999_999, parse.FRAME_UNITS + 799_999):
            with self.subTest(bound=bound):
                lines = PathLog(fix1=True, ip9=lambda n, k, r: _only(n == "B1", {"bound": bound}),
                                ip9sum=lambda n, r: _only(n == "B1", {"bound": bound})).lines()
                code, out, err = path_call(self.folder, lines, fix1=True)
                self.assertEqual(code, 2, out + err)
                self.assertIn("[ip9sum.bound]", err)

    def test_item2_b3_must_be_at_scale_two(self):
        self.bad(L(bframe=lambda n, b, f, r: _only(n == "B3", {"scale": 1})), "[bframe.scale]", "B3")
        self.bad(L(bframe=lambda n, b, f, r: _only(n == "B1" and f == 2, {"scale": 2})), "[bframe.scale]")
        v, _, _ = self.run_log(PathLog())
        self.assertEqual(v["ip11_frames"], parse.PASS)

    def test_item3_scale_must_match_the_case_name(self):
        self.bad(L(tess=lambda r, c: _only(c == "poly-miter-1k-s2", {"scale": 1})), "[tess.scale]")
        self.bad(L(tess=lambda r, c: _only(c == "bez-round-10k-s1", {"scale": 2})), "[tess.scale]")
        # Tất định gồm scale, tol, V, I: một vòng khác tol ⇒ lệch (mã 1).
        v, _, out = self.run_log(PathLog(tess=lambda r, c: _only(c == "poly-round-1k-s2" and r == 3, {"tol": 0.06})),
                                 code=1)
        self.assertIn("PATH_DETERMINISTIC_DIFF tess poly-round-1k-s2", out)
        self.assertEqual(v["ns_le_u"], parse.INSUFFICIENT)

    def test_item5_a_mismatch_is_not_a_missing_value(self):
        # Mục 5: `same()` trả `None` khi lệch; với V của ví dụ, `None` lại là "không có V" hợp lệ (H3) ⇒ hàng vẫn ĐẠT.
        # Ở log, V của ví dụ đổi giữa vòng nay là log sai ([hit.verts]); ở tầng phân tích (dữ liệu đã qua kiểm), lệch
        # phải dùng dấu riêng và làm khoá CHƯA ĐỦ DỮ LIỆU.
        p = write(self.folder, "p.log", L())
        data, loads = parse.load_path(p, 5)
        data[2]["hit"]["H1"]["verts"] = 6401
        lines, verdicts, bad = parse.path_analysis(data, loads)
        text = "\n".join(lines)
        self.assertGreater(bad, 0)
        self.assertIn("PATH_DETERMINISTIC_SAME=0", text)
        self.assertIn("PATH_DETERMINISTIC_DIFF hit H1 verts", text)
        self.assertEqual(verdicts["hit_cpu_per_vertex"], parse.INSUFFICIENT)
        self.assertRegex(text, r"(?m)^PATH_KEY hit_cpu_per_vertex H1=CHƯA ĐỦ DỮ LIỆU .*lệch giữa các vòng")
        # H3: V của ví dụ là `-` ở MỌI vòng (hợp lệ) ⇒ không phải lệch.
        data, loads = parse.load_path(p, 5)
        lines, verdicts, bad = parse.path_analysis(data, loads)
        self.assertEqual((bad, verdicts["hit_cpu_per_vertex"]), (0, parse.PASS))

    def test_item5_same_returns_a_sentinel(self):
        self.assertIsNot(parse.DIFF, None)
        self.assertEqual(parse.dash(parse.DIFF), "≠")

    def test_item7_ok_and_err_are_checked_separately(self):
        cases = {"err với verts": {"result": "err", "verts": 123, "indices": "-", "u_full": "-"},
                 "err với indices": {"result": "err", "verts": "-", "indices": 6, "u_full": "-"},
                 "err với cả hai": {"result": "err", "verts": 3, "indices": 3, "u_full": "-"},
                 "ok thiếu verts": {"verts": "-"},
                 "ok thiếu indices": {"indices": "-"},
                 "ok chỉ số không chia hết cho 3": {"indices": 3013}}
        for label, over in cases.items():
            with self.subTest(label=label):
                self.bad(L(tess=lambda r, c: _only(c == "bez-fill-1k-s1", over)), "[tess.result]")

    def test_tess_units_rules(self):
        cases = {"ok: u_full khác units": {"u_full": 1_004_001},
                 "ok: units vượt U_PATH": {"units": 16_000_001, "u_full": 16_000_001},
                 "ok: không có u_full": {"u_full": "-"},
                 "err: units vượt U_PATH": {"result": "err", "verts": "-", "indices": "-", "units": 16_000_001,
                                            "u_full": "-"},
                 "err: u_full không vượt U_PATH": {"result": "err", "verts": "-", "indices": "-", "u_full": 2_000_000}}
        for label, over in cases.items():
            with self.subTest(label=label):
                self.bad(L(tess=lambda r, c: _only(c == "poly-fill-1k-s1", over)), "[tess.units]")

    def test_item8_ns_median_may_be_a_half(self):
        # Mục 8: probe lấy trung bình hai phần tử giữa khi số lần lặp CHẴN ⇒ `ns_median` có thể là x,5 (b9 fix3, mục 8
        # của Codex pathb9-r3: test cũ dùng reps=5, số lần lẻ thì probe thật chỉ cho số nguyên).
        v, _, out = self.run_log(PathLog(tess=lambda r, c: _only(c == "poly-fill-1k-s1",
                                                                  {"reps": 30, "ns_median": "502000.5", "ns_max": 502011})))
        self.assertEqual(v["ns_le_u"], parse.PASS)
        v, _, _ = self.run_log(PathLog(acount=lambda r, c: _only(c == "ring-1000-s1", {
            "reps": 6, "ns_median": "600000.5", "ns_per_step": "60.00"})))
        self.assertEqual(v["acount"], parse.PASS)

    def test_rep_count_must_be_where_the_probe_stops(self):
        # #176 mục 2: probe lặp tới khi tổng ≥ TARGET_NS (0,2 s) hay đủ 30 lần. Log giả cũ (5 lần, lần chậm nhất 502.010
        # ns, tổng ≤ 2,6 ms) không thể do probe in ra. Tính tay với trung vị m, lớn nhất M, n lần:
        #   tổng ≤ (⌊n/2⌋ + 1)·m + ⌊(n − 1)/2⌋·M  phải ≥ 0,2 s khi n < 30;
        #   tổng của n − 1 lần đầu ≥ ⌊(n − 1)/2⌋·m  phải < 0,2 s khi n > 3.
        case = "poly-fill-1k-s1"

        def log(**f):
            return L(tess=lambda r, c: _only(c == case, f))
        for f in (dict(reps=5, ns_median=502_000, ns_max=502_010),
                  dict(reps=29, ns_median=502_000, ns_max=502_010),
                  dict(reps=3, ns_median=50_000_000, ns_max=99_999_999),    # 2·50 + 99,999999 ms < 200 ms
                  dict(reps=4, ns_median=40_000_000, ns_max=79_999_999),    # 3·40 + 79,999999 ms
                  dict(reps=5, ns_median=100_000_000, ns_max=100_000_000),  # 4 lần đầu đã ≥ 2·100 ms
                  dict(reps=30, ns_median=15_000_000, ns_max=15_000_000)):  # 29 lần đầu ≥ 14·15 ms
            with self.subTest(**f):
                self.bad(log(**f), "[tess.target]")
        for f in (dict(reps=3, ns_median=50_000_000, ns_max=100_000_000),
                  dict(reps=4, ns_median=40_000_000, ns_max=80_000_000),
                  dict(reps=5, ns_median=99_999_999, ns_max=99_999_999),
                  dict(reps=3, ns_median=900_000_000, ns_max=900_000_000),
                  dict(reps=30, ns_median=1, ns_max=1)):
            with self.subTest(ok=True, **f):
                code, out, err = path_call(self.folder, log(**f))
                self.assertEqual(code, 0, out + err)
        # `acount` không in lần chậm nhất: chỉ kiểm được chiều "lặp thừa".
        self.bad(L(acount=lambda r, c: _only(c == "ring-1000-s1", {
            "steps": 10 ** 6, "ns_median": 60 * 10 ** 6, "reps": 9})), "[acount.target]")

    def test_target_is_the_one_of_the_probe(self):
        with open(os.path.join(HERE, "probe_tess.rs"), encoding="utf-8") as f:
            text = f.read()
        self.assertIn(f"const TARGET_NS: u128 = {parse.TARGET_NS:_};", text)
        self.assertIn("while times.len() < MIN_REPS || (total < TARGET_NS && times.len() < MAX_REPS) {", text)

    def test_median_must_be_possible_for_the_rep_count(self):
        # Số lần lẻ ⇒ trung vị là một phần tử (u128) ⇒ số nguyên; chẵn ⇒ trung bình hai phần tử ⇒ bội của 0,5.
        self.bad(L(tess=lambda r, c: _only(c == "poly-fill-1k-s1", {"reps": 5, "ns_median": "502000.5",
                                                                     "ns_max": 502011})), "[tess.median]")
        self.bad(L(tess=lambda r, c: _only(c == "poly-fill-1k-s1", {"reps": 6, "ns_median": "502000.25",
                                                                     "ns_max": 502011})), "[tess.median]")
        self.bad(L(acount=lambda r, c: _only(c == "ring-1000-s1", {"reps": 7, "ns_median": "600000.5",
                                                                    "ns_per_step": "60.00"})), "[acount.median]")

    def test_full_run_output_is_read(self):
        # Đầu ra đầy đủ của run.sh (phần dựng, `BENCH_RC`, đầu ra parser của chính lượt) đọc được như log bench: đây
        # là cách đọc lại lượt cũ có chứng cứ `OTHERS_*` (mục 6).
        lines = L()
        head = ["== MODE path, config path, nproc 28, ghim lõi 24-27, 5 vòng, CLK_TCK 100", "A  9e3c9eb",
                " 17:36:43 up 22 days,  1 user,  load average: 1.59, 2.39, 1.83",
                "== other cargo/rustc/bench processes at start:", "(none)"]
        k = lines.index(f"CLK_TCK {CLK}")
        tail = ["BENCH_RC=0", "loadavg at end: 3.64 3.48 2.90 8/937 1419898",
                "== other cargo/rustc/bench processes at end:", "(none)"]
        parse_out = ["== parse", "| vòng | tải_ngoài (lõi) |", "PATH_KEY ns_le_u poly-fill-1k-s1=ĐẠT mẫu=5",
                     "PATH_VERDICT_KEY ip9=ĐẠT", "PARSE_RC=0", "RUN_DONE status=0", "REMOTE_EXIT=0"]
        full = head + lines[1:3] + ["== build path tree in x", "TREE_CHECK_OK", "LOAD_WAIT=ok"] + lines[k:-1] + tail \
            + lines[-1:] + parse_out
        v, _, _ = self.run_lines(full)
        self.assertEqual(v["ip9"], parse.PASS)


class PathReportTest(PathCase):
    """Log mặc định hợp lệ và số tính tay."""

    def test_default_log_passes_every_row(self):
        v, keys, out = self.run_log(PathLog())
        want = {row: parse.PASS for row in parse.PATH_ROWS}
        want["create_buffer_init"] = parse.REPORT
        self.assertEqual(v, want)
        self.assertIn("Vòng sạch (tải_ngoài < 1.0): 5/5", out)
        self.assertIn("PATH_DETERMINISTIC_SAME=1", out)
        # H1: Δencode = 50 · 6400 ns ⇒ 50 ns/đỉnh; Δupload = 1000 µs; Δbyte = 154400 = 12V + 4I + 32P.
        self.assertIn("| H1 | 100 | 6400 | 18600 | 154400 | 154400 | 6400 | có | 5 | 50.00 [50.00..50.00] |", out)
        # H3: V chỉ có từ probe (frame_report in `-`), không có V đóng.
        self.assertIn("| H3 | 1 | 40000 | 120000 | 960032 | 960032 | - | có | 5 | 20.00 [20.00..20.00] |", out)
        # Ca 100k bị từ chối như dự kiến: không áp dụng; ca khác 150 ns/đoạn; probe 0,5 · 1000 = 500 ns/đoạn.
        self.assertIn("| stroke100k | 99999 | có (U_PATH, D-2) | — | 0 / 0 | — |", out)
        # Probe: 0,5 ns/u · 1.001.000 u (1.001 đoạn của nét) = 500.500 ns ⇒ 500,5 ns/đoạn vẽ.
        self.assertIn("| stroke1k | 1000 | không | — | 5 / 5 | 150.0 [150.0..150.0] | 200.0 [200.0..200.0] | "
                      "500.5 [500.5..500.5] |", out)
        # Ca tô 1k: 1.004 đoạn (n + 4), units 1.004.000, ns = 0,5 · units.
        self.assertIn("| poly-fill-1k-s1 | 1004 | ok | 1004000 | 1004000 | 5 | 502000 [502000..502000] | "
                      "0.500 [0.500..0.500] | 0.500 |", out)
        self.assertIn("| ring-1000-s1 | ok | 10000 | 5 | 5 | 60.0 [60.0..60.0] | ĐẠT |", out)
        self.assertIn("| B1 | 100 | 3 | 0 | 80 | 0 | 9.00 [9.00..9.00] |", out)
        self.assertIn("| B4 | 10 | — (phần `reject`) | — | — | — | — | — | — | 1 | 749300 | 36000000 | 0 |", out)
        self.assertIn("`reject` (B4, offscreen, mỗi khung 10 path mới): 60 khung, khung lỗi 60 (lỗi Budget 60), path bị "
                      "bỏ 600, mọi path bị bỏ ở mọi khung, chỉ lỗi Budget: có; p50 `encode_ns` ms 2.000 [2.000..2.000]; "
                      "p50 `render` ms 3.000 [3.000..3.000].", out)
        self.assertEqual(keys[("miss_stroke_per_segment", "stroke100k")], (parse.NA, 0))
        self.assertEqual(keys[("hit_cpu_per_vertex", "H2")], (parse.PASS, 5))
        self.assertEqual(len([k for k in keys if k[0] == "ns_le_u"]), 30)
        self.assertEqual(len([k for k in keys if k[0] == "acount"]), 13)

    def test_internal_error_is_a_parse_error_not_a_traceback_exit(self):
        p = write(self.folder, "p.log", PathLog().lines())
        old = parse.path_analysis
        parse.path_analysis = lambda *a: 1 / 0
        try:
            code, out, err = call(["--path", p, "--rounds", "5"])
        finally:
            parse.path_analysis = old
        self.assertEqual(code, 2)
        self.assertIn("PARSE_ERROR lỗi nội bộ", out)


class PathSchemaTest(PathCase):
    """Cột (c) chung: schema, miền, trường bắt buộc, khoá trùng (mục 7 của Codex pathb9-r1)."""

    def test_clk_tck_zero_is_a_parse_error_not_a_division_by_zero(self):
        lines = PathLog().lines()
        lines[lines.index(f"CLK_TCK {CLK}")] = "CLK_TCK 0"
        self.bad(lines, "CLK_TCK phải dương")

    def test_non_numeric_field_is_a_parse_error(self):
        lines = edit_line(PathLog().lines(), "PROBE tess case=poly-fill-1k-s1 ", "ns_median=502000", "ns_median=abc")
        self.bad(lines, "trường ns_median='abc'")

    def test_nan_and_negative_values_are_rejected(self):
        self.bad(edit_line(PathLog().lines(), "PROBE acount case=ring-1000-s1 ", "ns_per_step=60.00",
                           "ns_per_step=nan"), "ns_per_step='nan'")
        self.bad(edit_line(PathLog().lines(), "PATHM hit scene=H1 ", "dropped=0", "dropped=-1"), "dropped='-1'")
        lines = PathLog().lines()
        k = next(k for k, line in enumerate(lines) if line.startswith("== round 0 start"))
        lines[k] = lines[k].replace("loadavg 0.50", "loadavg nan")
        self.bad(lines, "loadavg/uptime sai")

    def test_required_fields(self):
        for start, field in (("PATHM hit scene=H2 ", " paths=1"), ("PROBE tess case=bez-fill-10k-s2 ", " u_full=10004000"),
                             ("PROBE acount case=ring-99999-s1 ", " steps=10000"),
                             ("PROBE acount case=ring-99999-s1 ", " activity=5"),
                             ("PATHM miss case=stroke1k kind=miss ", " budget_errors=0"),
                             ("PROBE hitv scene=H1 ", " culled=0"), ("PROBE ip9 scenario=B2 ", " result=ok")):
            with self.subTest(field=field):
                lines = edit_line(PathLog().lines(), start, field, "")
                self.bad(lines, f"thiếu trường {field.strip().split('=')[0]}")

    def test_duplicate_and_unknown_fields(self):
        self.bad(edit_line(PathLog().lines(), "PATHM hit scene=H1 ", " dropped=0", " dropped=0 dropped=0"),
                 "trường dropped lặp lại")
        self.bad(edit_line(PathLog().lines(), "PATHM hit scene=H1 ", " dropped=0", " dropped=0 extra=1"),
                 "trường lạ extra")

    def test_enum_domains(self):
        self.bad(edit_line(PathLog().lines(), "PROBE tess case=poly-fill-1k-s1 ", "result=ok", "result=maybe"),
                 "trường result='maybe'")
        self.bad(edit_line(PathLog().lines(), "PROBE acount case=ring-1000-s1 ", "result=ok", "result=maybe"),
                 "result phải là ok hay err")

    def test_missing_end_lines(self):
        self.bad(drop_lines(PathLog().lines(), lambda l: l == "PATHM done", 2),
                 "vòng 2: phần probe bắt đầu khi phần frame_report chưa có dòng `PATHM done`", "[part.order]")
        # Thiếu `PROBE end tess`: dòng hitv đầu tiên rơi vào nhóm tess còn mở (b9 fix3: nhóm theo thứ tự).
        self.bad(drop_lines(PathLog().lines(), lambda l: l == "PROBE end tess", 2),
                 "vòng 2: dòng PROBE hitv trước dòng kết thúc `end_tess`", "[probe.order]")
        self.bad(drop_lines(PathLog().lines(), lambda l: l == "PROBE end frame", 2),
                 "vòng 2: thiếu dòng `PROBE end frame`")

    def test_line_after_the_end_line(self):
        lines = PathLog().lines()
        k = lines.index("PATHM done")
        lines.insert(k + 1, lines[k - 1])
        self.bad(lines, "sau dòng kết thúc")

    def test_missing_part(self):
        lines = [line for line in PathLog().lines() if line != "=== round 3 path probe"]
        self.bad(lines, "PROBE trong phần frame_report")

    def test_failed_run(self):
        lines = PathLog().lines()
        lines.insert(10, "RUN_FAILED round 0 path probe (exit 101)")
        self.bad(lines, "lần chạy lỗi")

    def test_line_outside_a_part(self):
        lines = PathLog().lines()
        k = lines.index("=== round 1 path frame_report")
        lines.insert(k, "PATHM hit scene=H9 round=0")
        self.bad(lines, "ngoài phần nào")

    def test_part_outside_its_round(self):
        lines = PathLog().lines()
        k = next(k for k, line in enumerate(lines) if line.startswith("== round 1 start"))
        lines.insert(k, "=== round 1 path frame_report")
        self.bad(lines, "phần của vòng 1 nằm ngoài khối của vòng đó")

    def test_malformed_line(self):
        lines = PathLog().lines()
        lines.insert(5, "PATHM hit scene H1")
        self.bad(lines, "dòng sai dạng")

    def test_unknown_section(self):
        lines = PathLog().lines()
        lines.insert(lines.index("=== round 0 path frame_report") + 2, "PATHM nope a=1")
        self.bad(lines, "phần lạ: nope")

    def test_round_count(self):
        # Metadata ghi đúng 5 vòng (b9 fix5: không thì [meta.rounds] từ chối trước).
        self.bad(PathLog(rounds=4, meta={"rounds": 5}).lines(), "vòng 4: thiếu dòng ảnh chụp start")
        code, out, err = path_call(self.folder, PathLog(rounds=6, meta={"rounds": 5}).lines(), 5)
        self.assertEqual(code, 2)
        self.assertIn("vòng 5 ngoài 5 vòng", err)

    def test_skipped_probe_is_not_a_pass(self):
        # Không adapter: bản test không in gì sau `println!()` ⇒ thiếu dòng kết thúc.
        lines = [line for line in PathLog().lines()
                 if not (line.startswith("PROBE hitv") or line.startswith("PROBE ip9") or line == "PROBE end frame")]
        self.bad(lines, "thiếu dòng `PROBE end frame`")

    def test_frames_must_be_the_registered_sixty(self):
        self.bad(edit_line(PathLog().lines(), "PATHM hit scene=H2 ", "frames=60", "frames=59"), "frames=59, cần 60")
        self.bad(edit_line(PathLog().lines(), "PATHM miss case=stroke1k kind=hit ", "frames=60", "frames=61"),
                 "frames=61, cần 60")


def move_line(lines, startswith, offset, round_=None):
    """Chuyển dòng đầu tiên bắt đầu bằng `startswith` (trong vòng `round_` nếu có) đi `offset` vị trí."""
    out, r = list(lines), None
    for k, line in enumerate(out):
        m = re.match(r"^== round (\d+) start", line)
        if m:
            r = int(m.group(1))
        if (round_ is None or r == round_) and line.startswith(startswith):
            item = out.pop(k)
            out.insert(k + offset, item)
            return out
    raise AssertionError(startswith)


class PathMarkerTest(PathCase):
    """Mục 4 của Codex pathb9-r3: dòng kết thúc là trạng thái RIÊNG của từng nhóm; dòng dữ liệu sau dòng kết thúc của
    đúng nhóm (hay trước dòng kết thúc của nhóm trước), dòng kết thúc sai phần, sai thứ tự hay lặp ⇒ log sai (mã 2)."""

    def test_tess_group_line_after_its_end_line(self):
        # `PROBE end tess` lên trước dòng acount cuối: dòng acount nằm sau dòng kết thúc của nhóm tess.
        self.bad(move_line(L(), "PROBE end tess", -1, round_=2), "[probe.order]")
        self.bad(move_line(L(), "PROBE end tess", -14, round_=1), "[probe.order]")

    def test_frame_group_line_before_the_tess_end_line(self):
        self.bad(move_line(L(), "PROBE hitv scene=H1 ", -3, round_=3), "[probe.order]")

    def test_end_lines_out_of_order(self):
        lines = L()
        k1 = next(k for k, line in enumerate(lines) if line == "PROBE end tess")
        k2 = next(k for k, line in enumerate(lines) if line == "PROBE end frame")
        lines[k1], lines[k2] = lines[k2], lines[k1]
        self.bad(lines, "[probe.order]")

    def test_probe_starts_only_after_the_report_is_done(self):
        # #176 mục 1: `PATHM done` phải đứng trước đầu phần probe; đảo nguyên hai khối ở mọi vòng cũng bị từ chối.
        lines = PathLog().lines()
        for r in range(5):
            with self.subTest(round=r):
                self.bad(swap_parts(lines, r), "[part.order]")
        self.bad(drop_lines(lines, lambda x: x == "PATHM done", 2), "[part.order]")

    def test_end_line_of_another_part(self):
        # Phần frame_report mất `PATHM done`, phần probe có `PROBE done`: bản cũ lưu cờ `done` bất kể phần ⇒ ĐẠT.
        lines = drop_lines(L(), lambda l: l == "PATHM done", 2)
        k = next(k for k, line in enumerate(lines) if line == "=== round 2 path probe")
        lines.insert(k + 1, "PROBE done")
        self.bad(lines, "[part.order]")
        self.bad(_insert_after(L(), "=== round 2 path probe", "PROBE done"), "[probe.order]")
        self.bad(edit_line(L(), "PATHM done", "PATHM done", "PATHM end tess", round_=1), "[probe.order]")

    def test_data_line_after_the_last_end_line(self):
        self.bad(move_line(L(), "PROBE end frame", -1, round_=0), "[probe.order]")
        self.bad(move_line(L(), "PATHM done", -1, round_=4), "[probe.order]")


class PathOrderTest(PathCase):
    """Mục 4 của Codex pathb9-r1: thứ tự khối miss/hit và cảnh hit phải đổi theo vòng ngoài."""

    def test_alternating_order_is_accepted(self):
        lines = PathLog().lines()
        r1 = lines.index("=== round 1 path frame_report")
        first_miss = next(line for line in lines[r1:] if line.startswith("PATHM miss"))
        self.assertIn("kind=hit round=1", first_miss)
        first_hit = next(line for line in lines[r1:] if line.startswith("PATHM hit"))
        self.assertIn("scene=H1 round=1", first_hit)
        self.run_lines(lines)

    def test_legacy_order_of_the_old_b9_logs_is_a_parse_error(self):
        # Log cũ: mỗi vòng ngoài là tiến trình mới `--rounds 1` ⇒ round=0, khối miss luôn trước.
        err = self.bad(PathLog(legacy_order=True).lines(), "vòng 1: thứ tự")
        self.assertIn("xoay theo vòng", err)

    def test_round_field_must_be_the_outer_round(self):
        self.bad(edit_line(PathLog().lines(), "PATHM reject ", "round=2", "round=0", round_=2),
                 "dòng ghi round=0 (thiếu --first-round?)")

    def test_order_check_can_be_skipped_only_for_rereading_old_logs(self):
        p = write(self.folder, "old.log", PathLog(legacy_order=True).lines())
        data, _ = parse.load_path(p, 5, check_order=False)
        self.assertEqual(sorted(data), [0, 1, 2, 3, 4])


class PathHitRowTest(PathCase):
    """Hàng `hit_cpu_per_vertex` (và cột "khớp")."""

    def test_a_missing_scene_line_is_a_parse_error(self):
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PATHM hit scene=H2 "), 2), "vòng 2: thiếu hit H2")
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PROBE hitv scene=H1 "), 2),
                 "vòng 2: thiếu hitv H1")

    def test_duplicated_scene_line(self):
        lines = PathLog().lines()
        k = next(k for k, line in enumerate(lines) if line.startswith("PATHM hit scene=H1 "))
        lines.insert(k, lines[k])
        self.bad(lines, "hit H1 lặp lại")

    def test_three_valid_samples_are_enough_two_are_not(self):
        # Khung có path bị bỏ (`dropped` > 0) ⇒ vòng đó không có mẫu.
        v, keys, _ = self.run_log(PathLog(hit=lambda r, s: {"dropped": 1} if s == "H1" and r < 2 else {}))
        self.assertEqual(keys[("hit_cpu_per_vertex", "H1")], (parse.PASS, 3))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.PASS)
        v, keys, _ = self.run_log(PathLog(hit=lambda r, s: {"dropped": 1} if s == "base" and r < 3 else {}))
        self.assertEqual(keys[("hit_cpu_per_vertex", "H1")], (parse.INSUFFICIENT, 2))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)

    def test_missing_encode_p50_is_not_a_sample(self):
        v, keys, _ = self.run_log(PathLog(hit=lambda r, s: {"encode_p50_ns": "-"} if s == "H3" and r != 4 else {}))
        self.assertEqual(keys[("hit_cpu_per_vertex", "H3")], (parse.INSUFFICIENT, 1))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)

    def test_probe_misses_mean_the_cache_did_not_hit(self):
        # Mục 11 của Codex: hits=0, misses>0 không còn được dùng cho số "cache trúng".
        v, keys, out = self.run_log(PathLog(hitv=lambda s, r: {"hits": 0, "misses": 1} if s == "H2" else {}))
        self.assertEqual(keys[("hit_cpu_per_vertex", "H2")][0], parse.INSUFFICIENT)
        self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)
        self.assertIn("probe hits=0 misses=1", out)

    def test_culled_or_dropped_paths_in_the_probe(self):
        for over in ({"culled": 1}, {"dropped": 1}, {"hits": 99}):
            with self.subTest(over=over):
                v, _, _ = self.run_log(PathLog(hitv=lambda s, r: over if s == "H1" else {}))
                self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)

    def test_probe_bytes_must_be_its_own_formula(self):
        self.bad(PathLog(hitv=lambda s, r: {"bytes": hit_bytes("H2") + 12} if s == "H2" else {}).lines(),
                 "hitv H2 bytes=240020 khác 12V+4I+32P = 240008")

    def test_example_bytes_that_do_not_match_the_probe_are_insufficient(self):
        # Probe đếm thêm một đỉnh ở H2 (V, byte của probe tự nhất quán) ⇒ khác Δbyte của ví dụ ⇒ V không chắc.
        # (b9 fix2: V đóng của H2 là số đăng ký 10.000, nên probe đổi I thay vì V: +3 chỉ số = +12 byte.)
        v, _, out = self.run_log(PathLog(hitv=lambda s, r: {"indices": 29997, "instance_bytes": hit_bytes("H2") + 12}
                                         if s == "H2" else {}))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)
        self.assertIn("| KHÔNG |", out)

    def test_probe_mismatch_across_rounds_returns_one(self):
        v, _, out = self.run_log(PathLog(hitv=lambda s, r: {"indices": 18603, "instance_bytes": hit_bytes("H1") + 12}
                                         if s == "H1" and r == 2 else {}), code=1)
        self.assertIn("PATH_DETERMINISTIC_SAME=0", out)
        self.assertIn("PATH_DETERMINISTIC_DIFF hitv H1", out)
        self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)

    def test_above_the_limit_in_every_round_fails(self):
        v, _, _ = self.run_log(PathLog(hit_ns=lambda r, s: 150 if s == "H2" else 50))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.FAIL)

    def test_a_median_above_but_a_minimum_below_is_insufficient(self):
        # H1: 110, 110, 110, 90, 90 ⇒ trung vị 110 > 100, nhỏ nhất 90.
        v, _, _ = self.run_log(PathLog(hit_ns=lambda r, s: (110 if r < 3 else 90) if s == "H1" else 50))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)

    def test_a_clear_fail_wins_over_a_key_without_evidence(self):
        v, _, _ = self.run_log(PathLog(hit_ns=lambda r, s: 150 if s == "H2" else 50,
                                       hitv=lambda s, r: {"hits": 0, "misses": 100} if s == "H1" else {}))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.FAIL)


class PathMissRowTest(PathCase):
    """Hàng `miss_stroke_per_segment` (mục 1, 5, 6 của Codex pathb9-r1)."""

    def test_a_missing_block_is_a_parse_error(self):
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PATHM miss case=stroke10k kind=hit "), 1),
                 "vòng 1: thiếu miss ('stroke10k', 'hit')")

    def test_error_counts_must_be_consistent(self):
        self.bad(PathLog(miss=lambda r, c, k: {"errors": 3, "budget_errors": 4} if c == "stroke1k" else {}).lines(),
                 "cần budget_errors ≤ errors ≤ frames")
        self.bad(PathLog(miss=lambda r, c, k: {"errors": 61} if c == "stroke1k" else {}).lines(),
                 "cần budget_errors ≤ errors ≤ frames")
        self.bad(PathLog(miss=lambda r, c, k: {"lines": 999} if c == "stroke1k" else {}).lines(),
                 "lines=999, cần 1000")

    def test_non_budget_errors_are_not_a_rejection(self):
        # Mọi khung lỗi nhưng KHÔNG phải lỗi Budget (vd. lỗi thiết bị): trước fix1 là "có (U_PATH, D-2)".
        v, keys, out = self.run_log(PathLog(miss=lambda r, c, k: {"budget_errors": 0} if c == "stroke100k" else {}))
        self.assertEqual(keys[("miss_stroke_per_segment", "stroke100k")][0], parse.INSUFFICIENT)
        self.assertEqual(v["miss_stroke_per_segment"], parse.INSUFFICIENT)
        self.assertIn("lỗi ngoài dự kiến hay một phần", out)

    def test_partial_errors_drop_the_sample(self):
        # stroke1k: khối miss lỗi Budget ở 30/60 khung trong vòng 0..2 ⇒ còn 2 mẫu ⇒ CHƯA ĐỦ (trước fix1: vẫn đo).
        v, keys, _ = self.run_log(PathLog(miss=lambda r, c, k: {"errors": 30, "budget_errors": 30, "dropped": 30}
                                          if c == "stroke1k" and k == "miss" and r < 3 else {}))
        self.assertEqual(keys[("miss_stroke_per_segment", "stroke1k")], (parse.INSUFFICIENT, 2))
        self.assertEqual(v["miss_stroke_per_segment"], parse.INSUFFICIENT)
        # Chỉ vòng 0, 1 ⇒ còn 3 mẫu ⇒ ĐẠT.
        v, keys, _ = self.run_log(PathLog(miss=lambda r, c, k: {"errors": 30, "budget_errors": 30, "dropped": 30}
                                          if c == "stroke1k" and k == "miss" and r < 2 else {}))
        self.assertEqual(keys[("miss_stroke_per_segment", "stroke1k")], (parse.PASS, 3))

    def test_rejection_needs_both_blocks(self):
        # stroke100k: khối hit không lỗi ⇒ không phải "từ chối", cũng không "sạch".
        v, keys, _ = self.run_log(PathLog(miss=lambda r, c, k: {"errors": 0, "budget_errors": 0, "dropped": 0}
                                          if c == "stroke100k" and k == "hit" else {}))
        self.assertEqual(keys[("miss_stroke_per_segment", "stroke100k")][0], parse.INSUFFICIENT)
        self.assertEqual(v["miss_stroke_per_segment"], parse.INSUFFICIENT)

    def test_unexpected_rejection_is_insufficient(self):
        rej = {"errors": 60, "budget_errors": 60, "dropped": 60, "encode_p50_ns": "-"}
        v, keys, out = self.run_log(PathLog(miss=lambda r, c, k: rej if c == "stroke10k" else {}))
        self.assertEqual(keys[("miss_stroke_per_segment", "stroke10k")], (parse.INSUFFICIENT, 0))
        self.assertEqual(v["miss_stroke_per_segment"], parse.INSUFFICIENT)
        self.assertIn("có, NGOÀI DỰ KIẾN", out)

    def test_rejection_in_some_rounds_only_returns_one(self):
        rej = {"errors": 60, "budget_errors": 60, "dropped": 60, "encode_p50_ns": "-"}
        v, _, out = self.run_log(PathLog(miss=lambda r, c, k: rej if c == "stroke10k" and r == 4 else {}), code=1)
        self.assertIn("PATH_DETERMINISTIC_DIFF miss stroke10k từ chối ở 1/5 vòng", out)
        self.assertEqual(v["miss_stroke_per_segment"], parse.INSUFFICIENT)

    def test_accepted_100k_case_is_measured(self):
        ok = {"errors": 0, "budget_errors": 0, "dropped": 0}

        def miss(r, c, k):
            if c != "stroke100k":
                return {}
            return dict(ok, encode_p50_ns=100_000 + (150 * 99_999 if k == "miss" else 0))
        v, keys, _ = self.run_log(PathLog(miss=miss))
        self.assertEqual(keys[("miss_stroke_per_segment", "stroke100k")], (parse.PASS, 5))
        self.assertEqual(v["miss_stroke_per_segment"], parse.PASS)

    def test_fail_needs_the_direct_probe_too(self):
        # Δencode 2500 ns/đoạn > 2000, probe 0,5 ns/u ⇒ 500 ns/đoạn ⇒ chưa đủ (Δencode gồm việc ngoài tessellate).
        v, _, _ = self.run_log(PathLog(miss_ns=lambda r, c: 2500))
        self.assertEqual(v["miss_stroke_per_segment"], parse.INSUFFICIENT)
        # Probe cũng 2,5 ns/u · 1000 u/đoạn = 2500 ns/đoạn ⇒ KHÔNG ĐẠT.
        v, _, _ = self.run_log(PathLog(miss_ns=lambda r, c: 2500, ratio=lambda r, c: 2.5))
        self.assertEqual(v["miss_stroke_per_segment"], parse.FAIL)
        self.assertEqual(v["ns_le_u"], parse.FAIL)

    def test_crossed_failures_in_different_cases_are_insufficient(self):
        # Mục 5 của Codex: Δencode vượt chỉ ở stroke1k, probe đo thẳng vượt chỉ ở stroke10k ⇒ không ca nào được xác
        # nhận bằng cả hai phép ⇒ CHƯA ĐỦ DỮ LIỆU (trước fix1: KHÔNG ĐẠT).
        v, keys, _ = self.run_log(PathLog(miss_ns=lambda r, c: 2500 if c == "stroke1k" else 150,
                                          ratio=lambda r, c: 2.5 if c == "poly-miter-10k-s1" else 0.5))
        self.assertEqual(keys[("miss_stroke_per_segment", "stroke1k")][0], parse.FAIL)
        self.assertEqual(keys[("miss_stroke_per_segment", "stroke10k:probe")][0], parse.FAIL)
        self.assertEqual(v["miss_stroke_per_segment"], parse.INSUFFICIENT)

    def test_probe_without_three_samples_cannot_confirm_a_fail(self):
        v, _, _ = self.run_log(PathLog(miss_ns=lambda r, c: 2500, ratio=lambda r, c: 2.5,
                                       external=lambda r: 1.5 if r < 2 else 0.1))
        self.assertEqual(v["miss_stroke_per_segment"], parse.FAIL)
        v, _, _ = self.run_log(PathLog(miss_ns=lambda r, c: 2500, ratio=lambda r, c: 2.5,
                                       tess=lambda r, c: {"result": "err", "verts": "-", "indices": "-", "u_full": "-"}
                                       if c == "poly-miter-1k-s1" and r < 3 else {}), code=1)
        # stroke1k: probe chỉ còn 2 mẫu (result=err ở 3 vòng); stroke10k vẫn vượt ở cả hai phép ⇒ KHÔNG ĐẠT.
        self.assertEqual(v["miss_stroke_per_segment"], parse.FAIL)

    def test_a_probe_that_differs_between_rounds_confirms_nothing(self):
        # Mục 5 của Codex pathb9-r3: CHỈ stroke1k vượt (Δencode 2500 ns/đoạn, probe 2,5 ns/u ⇒ 2502,5 ns/đoạn) và chính
        # probe của nó (`poly-miter-1k-s1`) lệch giữa các vòng (V ở vòng 2). Probe lệch không được xác nhận KHÔNG ĐẠT
        # (bản cũ: KHÔNG ĐẠT, vì mẫu probe và trạng thái khoá tính trước phần kiểm `[tess.det]` đầy đủ).
        v, keys, out = self.run_log(PathLog(
            miss_ns=lambda r, c: 2500 if c == "stroke1k" else 150,
            ratio=lambda r, c: 2.5 if c == "poly-miter-1k-s1" else 0.5,
            tess=lambda r, c: {"verts": 3 * 1001 + 3} if c == "poly-miter-1k-s1" and r == 2 else {}), code=1)
        self.assertEqual(keys[("miss_stroke_per_segment", "stroke1k")][0], parse.FAIL)
        self.assertEqual(keys[("miss_stroke_per_segment", "stroke1k:probe")][0], parse.INSUFFICIENT)
        self.assertRegex(out, r"(?m)^PATH_KEY miss_stroke_per_segment stroke1k:probe=CHƯA ĐỦ DỮ LIỆU .*\[tess\.det\]")
        self.assertEqual(v["miss_stroke_per_segment"], parse.INSUFFICIENT)
        self.assertEqual(out.count("PATH_DETERMINISTIC_DIFF tess poly-miter-1k-s1"), 1, out)
        # Cùng log, probe KHÔNG lệch ⇒ KHÔNG ĐẠT (cả hai phép cùng ca).
        v, _, _ = self.run_log(PathLog(miss_ns=lambda r, c: 2500 if c == "stroke1k" else 150,
                                       ratio=lambda r, c: 2.5 if c == "poly-miter-1k-s1" else 0.5))
        self.assertEqual(v["miss_stroke_per_segment"], parse.FAIL)

    def test_rejected_case_does_not_decide_the_row(self):
        v, _, _ = self.run_log(PathLog(miss_ns=lambda r, c: 5000 if c == "stroke100k" else 150))
        self.assertEqual(v["miss_stroke_per_segment"], parse.PASS)


class PathRatioRowTest(PathCase):
    """Hàng `ns_le_u`."""

    def test_a_missing_case_is_a_parse_error(self):
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PROBE tess case=bez-fill-10k-s2 "), 2),
                 "vòng 2: thiếu tess bez-fill-10k-s2")

    def test_duplicated_case(self):
        lines = PathLog().lines()
        k = next(k for k, line in enumerate(lines) if line.startswith("PROBE tess case=poly-fill-1k-s1 "))
        lines.insert(k, lines[k])
        self.bad(lines, "tess poly-fill-1k-s1 lặp lại")

    def test_field_domains(self):
        self.bad(PathLog(tess=lambda r, c: {"reps": 31} if c == "poly-fill-1k-s1" else {}).lines(), "reps=31 ngoài")
        self.bad(PathLog(tess=lambda r, c: {"ns_max": 1} if c == "poly-fill-1k-s1" else {}).lines(),
                 "ns_max < ns_median")
        self.bad(PathLog(tess=lambda r, c: {"verts": "-"} if c == "poly-fill-1k-s1" else {}).lines(), "[tess.result]")

    def test_zero_units_has_no_ratio_and_is_not_a_pass(self):
        v, keys, _ = self.run_log(PathLog(tess=lambda r, c: {"units": 0, "u_full": 0} if c == "bez-fill-1k-s1" else {}))
        self.assertEqual(keys[("ns_le_u", "bez-fill-1k-s1")], (parse.INSUFFICIENT, 0))
        self.assertEqual(v["ns_le_u"], parse.INSUFFICIENT)

    def test_units_that_differ_between_rounds_return_one(self):
        v, keys, out = self.run_log(PathLog(tess=lambda r, c: {"units": 999, "u_full": 999}
                                            if c == "bez-fill-1k-s1" and r == 1 else {}), code=1)
        self.assertEqual(keys[("ns_le_u", "bez-fill-1k-s1")][0], parse.INSUFFICIENT)
        self.assertIn("PATH_DETERMINISTIC_DIFF tess bez-fill-1k-s1", out)

    def test_few_clean_rounds(self):
        v, keys, _ = self.run_log(PathLog(external=lambda r: 1.5 if r < 3 else 0.1))
        self.assertEqual(keys[("ns_le_u", "poly-fill-1k-s1")], (parse.INSUFFICIENT, 2))

    def test_one_case_above_one_ns_per_unit_fails(self):
        v, _, out = self.run_log(PathLog(ratio=lambda r, c: 1.2 if c == "bez-round-10k-s2" else 0.5))
        self.assertEqual(v["ns_le_u"], parse.FAIL)
        self.assertIn("| bez-round-10k-s2 | 10001 | ok | 10001000 | 10001000 | 5 | 12001200 [12001200..12001200] | "
                      "1.200 [1.200..1.200] |", out)


class PathAcountRowTest(PathCase):
    """Hàng `acount` (mục 1 của Codex: 12/13 ca ok, ca còn lại lỗi `prepare`)."""

    def test_a_case_that_failed_to_prepare_is_not_a_pass(self):
        v, keys, out = self.run_log(PathLog(acount=lambda r, c: {"result": "err"} if c == "bez-fill-10k-s2" else {}))
        self.assertEqual(keys[("acount", "bez-fill-10k-s2")], (parse.INSUFFICIENT, 0))
        self.assertEqual(v["acount"], parse.INSUFFICIENT)
        self.assertIn("| bez-fill-10k-s2 | err |", out)

    def test_result_that_differs_between_rounds_returns_one(self):
        v, keys, out = self.run_log(PathLog(acount=lambda r, c: {"result": "err"} if c == "ring-1000-s1" and r < 2
                                            else {}), code=1)
        self.assertEqual(keys[("acount", "ring-1000-s1")][0], parse.INSUFFICIENT)
        self.assertIn("PATH_DETERMINISTIC_DIFF acount ring-1000-s1", out)
        self.assertEqual(v["acount"], parse.INSUFFICIENT)

    def test_three_clean_rounds_are_enough_two_are_not(self):
        v, keys, _ = self.run_log(PathLog(external=lambda r: 1.5 if r < 2 else 0.1))
        self.assertEqual(keys[("acount", "ring-1000-s1")], (parse.PASS, 3))
        v, keys, _ = self.run_log(PathLog(external=lambda r: 1.5 if r < 3 else 0.1))
        self.assertEqual(keys[("acount", "ring-1000-s1")], (parse.INSUFFICIENT, 2))

    def test_a_missing_case_is_a_parse_error(self):
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PROBE acount case=ring-10000-s1 "), 3),
                 "vòng 3: thiếu acount ring-10000-s1")

    def test_printed_ns_per_step_must_match(self):
        self.bad(PathLog(acount=lambda r, c: {"ns_per_step": "61.00"} if c == "ring-1000-s1" else {}).lines(),
                 "ns_per_step=61.0 khác ns_median/steps")
        self.bad(PathLog(acount=lambda r, c: {"weight": 171} if c == "ring-1000-s1" else {}).lines(),
                 "weight=171, cần 170")

    def test_steps_that_differ_between_rounds_return_one(self):
        def over(r, c):
            if c == "ring-1000-s1" and r == 1:
                return {"steps": 20_000, "ns_median": 60 * 20_000}
            return {}
        v, keys, out = self.run_log(PathLog(acount=over), code=1)
        self.assertEqual(keys[("acount", "ring-1000-s1")][0], parse.INSUFFICIENT)
        self.assertIn("PATH_DETERMINISTIC_DIFF acount ring-1000-s1", out)

    def test_activity_count_above_the_weight_fails(self):
        v, _, _ = self.run_log(PathLog(acount_ns=lambda r, c: 180 if c == "ring-99999-s1" else 60))
        self.assertEqual(v["acount"], parse.FAIL)

    def test_a_clear_fail_wins_over_a_missing_case(self):
        v, _, _ = self.run_log(PathLog(acount_ns=lambda r, c: 180 if c == "ring-99999-s1" else 60,
                                       acount=lambda r, c: {"result": "err"} if c == "ring-1000-s1" else {}))
        self.assertEqual(v["acount"], parse.FAIL)


class PathIp9RowTest(PathCase):
    """Hàng `ip9` (mục 2, 3 của Codex: khung bị bỏ, trùng, tóm tắt sai, khung cuối còn hoãn)."""

    def test_missing_summary(self):
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PROBE ip9sum scenario=B1 "), 2),
                 "vòng 2: thiếu ip9sum B1")

    def test_all_frames_removed_but_summary_kept(self):
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PROBE ip9 scenario=B1 ")),
                 "ip9 B1: không có dòng khung nào")

    def test_one_frame_removed(self):
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PROBE ip9 scenario=B2 frame=2 "), 3),
                 "vòng 3: ip9 B2: khung phải là 1..N liền")

    def test_duplicated_frame(self):
        lines = PathLog().lines()
        k = next(k for k, line in enumerate(lines) if line.startswith("PROBE ip9 scenario=B3 frame=2 "))
        lines.insert(k, lines[k])
        self.bad(lines, "ip9 B3: khung phải là 1..N liền, không trùng")

    def test_summary_must_match_the_frames(self):
        self.bad(PathLog(ip9sum=lambda n, r: {"over": 1} if n == "B3" else {}).lines(),
                 "ip9sum B3 over=1 khác số khung vượt cận tính lại 0")
        self.bad(PathLog(ip9sum=lambda n, r: {"max_units": 1} if n == "B1" else {}).lines(),
                 "ip9sum B1 max_units=1 khác max của khung")
        self.bad(PathLog(ip9sum=lambda n, r: {"frames": 4} if n == "B1" else {}).lines(),
                 "tóm tắt khai 4 khung, log có 3 dòng khung")
        self.bad(PathLog(ip9sum=lambda n, r: {"paths": 99} if n == "B1" else {}).lines(), "paths=99, cần 100")

    def test_last_frame_with_deferred_paths(self):
        # Chạm giới hạn khung mà còn hoãn: dòng tóm tắt vẫn in (probe cũ) ⇒ log sai, không phải ĐẠT.
        self.bad(edit_line(PathLog().lines(), "PROBE ip9 scenario=B2 frame=3 ", "deferred=0", "deferred=5"),
                 "ip9 B2: khung kết thúc 3 còn 5 path hoãn")

    def test_frames_over_the_cap(self):
        self.bad(PathLog(ip9_units=lambda n, r: [4_000_000] * 1001 if n == "B3" else
                         ([749_300] if n == "B4" else [4_100_000] * 3)).lines(), "1001 khung > 1000")

    def test_only_b4_may_have_budget_errors(self):
        self.bad(edit_line(PathLog().lines(), "PROBE ip9 scenario=B2 frame=1 ", "result=ok", "result=budget"),
                 "chỉ B4 được lỗi Budget")

    def test_a_frame_over_the_bound_fails(self):
        v, keys, _ = self.run_log(PathLog(ip9_units=lambda n, r: [4_100_000, 5_000_001, 1] if n == "B3" else
                                          ([749_300] if n == "B4" else [4_100_000] * 3)))
        self.assertEqual(keys[("ip9", "B3")][0], parse.FAIL)
        self.assertEqual(v["ip9"], parse.FAIL)

    def test_mismatch_is_insufficient_unless_another_scenario_fails(self):
        units = (lambda n, r: [4_100_000, 5_000_001 if r % 2 else 1, 1] if n == "B2" else
                 ([749_300] if n == "B4" else [4_100_000] * 3))
        v, _, _ = self.run_log(PathLog(ip9_units=units), code=1)
        self.assertEqual(v["ip9"], parse.INSUFFICIENT)
        units2 = (lambda n, r: [4_100_000, 9_000_000, 1] if n == "B1" else units(n, r))
        v, _, _ = self.run_log(PathLog(ip9_units=units2), code=1)
        self.assertEqual(v["ip9"], parse.FAIL)


class PathIp11RowTest(PathCase):
    """Hàng `ip11_frames` (mục 2 của Codex: bỏ toàn bộ `bframe` mà giữ tóm tắt)."""

    def test_missing_summary(self):
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PATHM bsum scenario=B3 burst=1 "), 2),
                 "vòng 2: thiếu bsum ('B3', 1)")

    def test_all_frames_removed_but_summary_kept(self):
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PATHM bframe ")),
                 "bframe B1 đợt 0: không có dòng khung nào")

    def test_frames_of_one_burst_removed(self):
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PATHM bframe scenario=B2 scale=1 burst=1 frame=3 ")),
                 "bframe B2 đợt 1: tóm tắt khai 3 khung, log có 2 dòng khung")

    def test_duplicated_frame(self):
        lines = PathLog().lines()
        k = next(k for k, line in enumerate(lines) if line.startswith("PATHM bframe scenario=B1 scale=1 burst=1 frame=2 "))
        lines.insert(k, lines[k])
        self.bad(lines, "bframe B1 đợt 1: khung phải là 1..N liền, không trùng")

    def test_last_frame_with_deferred_paths(self):
        self.bad(edit_line(PathLog().lines(), "PATHM bframe scenario=B1 scale=1 burst=1 frame=3 ", "deferred=0",
                           "deferred=7"), "bframe B1 đợt 1: khung kết thúc 3 còn 7 path hoãn")

    def test_an_early_drained_frame_is_inconsistent(self):
        self.bad(edit_line(PathLog().lines(), "PATHM bframe scenario=B1 scale=1 burst=1 frame=2 ", "deferred=40",
                           "deferred=0"), "khung 2 đã hết path hoãn nhưng chuỗi chưa kết thúc")

    def test_wrong_path_count(self):
        self.bad(edit_line(PathLog().lines(), "PATHM bsum scenario=B1 burst=1 ", "paths=100", "paths=99"),
                 "bsum B1 paths=99, cần 100")

    def test_more_frames_than_paths_fails(self):
        v, _, _ = self.run_log(PathLog(burst=lambda name, r: (101, 0) if name == "B3" else (3, 0)))
        self.assertEqual(v["ip11_frames"], parse.FAIL)
        v, _, _ = self.run_log(PathLog(burst=lambda name, r: (100, 0) if name == "B3" else (3, 0)))
        self.assertEqual(v["ip11_frames"], parse.PASS)

    def test_app_requested_frames_fail(self):
        v, _, _ = self.run_log(PathLog(burst=lambda name, r: (3, 1) if name == "B1" else (3, 0)))
        self.assertEqual(v["ip11_frames"], parse.FAIL)

    def test_mismatch_is_insufficient_unless_another_scenario_fails(self):
        v, _, out = self.run_log(PathLog(burst=lambda name, r: (3 + r % 2, 0) if name == "B2" else (3, 0)), code=1)
        self.assertEqual(v["ip11_frames"], parse.INSUFFICIENT)
        self.assertIn("PATH_DETERMINISTIC_DIFF bsum B2 đợt 1", out)
        v, _, _ = self.run_log(PathLog(burst=lambda name, r: (3 + r % 2, 0) if name == "B2" else
                                       ((3, 2) if name == "B1" else (3, 0))), code=1)
        self.assertEqual(v["ip11_frames"], parse.FAIL)

    def test_b4_is_measured_by_reject_only(self):
        self.assertEqual(parse.HEADLESS_BURSTS, ["B1", "B2", "B3"])
        self.assertEqual(parse.REJECT, "B4")
        lines = PathLog().lines()
        lines.insert(lines.index("PATHM done"), "PATHM bsum scenario=B4 burst=1 paths=10 frames=1 app_requested=0")
        self.bad(lines, "trường scenario='B4'")


class PathReportRowTest(PathCase):
    """Hàng `create_buffer_init` (báo số) và phần `reject`."""

    def test_missing_upload_numbers_are_insufficient(self):
        v, keys, _ = self.run_log(PathLog(hit=lambda r, s: {"upload_p50_ns": "-"} if s == "H1" and r < 3 else {}))
        self.assertEqual(keys[("create_buffer_init", "H1")], (parse.INSUFFICIENT, 2))
        self.assertEqual(v["create_buffer_init"], parse.INSUFFICIENT)
        self.assertEqual(v["hit_cpu_per_vertex"], parse.PASS)

    def test_reject_counts_must_be_consistent(self):
        self.bad(edit_line(PathLog().lines(), "PATHM reject ", "budget_errors=60", "budget_errors=61"),
                 "cần budget_errors ≤ errors ≤ frames")
        self.bad(drop_lines(PathLog().lines(), lambda l: l.startswith("PATHM reject "), 2), "vòng 2: thiếu reject B4")

    def test_reject_with_other_errors_is_reported(self):
        _, _, out = self.run_lines(edit_line(PathLog().lines(), "PATHM reject ", "budget_errors=60", "budget_errors=0",
                                             count=5))
        self.assertIn("chỉ lỗi Budget: KHÔNG", out)


class PathLoadTest(PathCase):
    def test_loaded_rounds_leave_too_few_clean_rounds(self):
        # Vòng 0..2 tải_ngoài 1,5 ⇒ 2 vòng sạch < 3 ⇒ mọi hàng thời gian chưa đủ, hàng tất định vẫn kết luận.
        v, _, out = self.run_log(PathLog(external=lambda r: 1.5 if r < 3 else 0.1))
        self.assertIn("Vòng sạch (tải_ngoài < 1.0): 2/5 — ít hơn 3", out)
        for row in ("hit_cpu_per_vertex", "miss_stroke_per_segment", "ns_le_u", "acount", "create_buffer_init"):
            self.assertEqual(v[row], parse.INSUFFICIENT, row)
        self.assertEqual((v["ip9"], v["ip11_frames"]), (parse.PASS, parse.PASS))

    def test_loaded_rounds_do_not_count(self):
        # Vòng 0, 1 tải nặng và số xấu; ba vòng sạch còn lại đạt ⇒ ĐẠT.
        v, _, _ = self.run_log(PathLog(external=lambda r: 1.5 if r < 2 else 0.1,
                                       hit_ns=lambda r, s: 500 if r < 2 else 50))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.PASS)


class PathVerdictTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def both(self, log1, log2, code=0):
        # Hai lượt thật luôn có ảnh chụp khác nhau (`run.distinct`): lượt 2 mặc định là lượt giả số 1.
        if log2.run == log1.run:
            log2.run = log1.run + 1
        p1 = write(self.folder, "p1.log", log1.lines())
        p2 = write(self.folder, "p2.log", log2.lines())
        c, out, err = call(["--path-verdict", p1, p2, "--rounds", "5"])
        self.assertEqual(c, code, out + err)
        return dict(re.findall(r"^PATH_VERDICT (\S+)=(.+)$", out, re.M)), out

    def test_two_passing_runs_pass(self):
        v, out = self.both(PathLog(), PathLog())
        want = {row: parse.PASS for row in parse.PATH_ROWS}
        want["create_buffer_init"] = parse.REPORT
        self.assertEqual(v, want)
        self.assertIn("# Lượt path 1:", out)
        self.assertIn("# Lượt path 2:", out)

    def test_runs_that_disagree_are_insufficient(self):
        v, out = self.both(PathLog(), PathLog(hit_ns=lambda r, s: 150))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)
        self.assertIn(f"| hit_cpu_per_vertex | {parse.PASS} | {parse.FAIL} | {parse.INSUFFICIENT} |", out)

    def test_two_failing_runs_fail(self):
        v, _ = self.both(PathLog(acount_ns=lambda r, c: 200), PathLog(acount_ns=lambda r, c: 200))
        self.assertEqual(v["acount"], parse.FAIL)

    def test_a_mismatch_in_one_run_returns_one(self):
        self.both(PathLog(), PathLog(hitv=lambda s, r: {"verts": 1, "closed_verts": "-"} if r == 0 and s == "H3"
                                     else {}), code=1)

    def test_a_broken_run_prints_no_verdict(self):
        p1 = write(self.folder, "p1.log", PathLog().lines())
        p2 = write(self.folder, "p2.log", [line for line in PathLog(run=1).lines() if line != "PATHM done"])
        code, out, err = call(["--path-verdict", p1, p2, "--rounds", "5"])
        self.assertEqual(code, 2)
        self.assertNotIn("PATH_VERDICT ", out)
        self.assertNotIn("# Lượt path 1", out)

    def test_bad_arguments(self):
        p1 = write(self.folder, "p1.log", PathLog().lines())
        for args in (["--path-verdict", p1, "--rounds", "5"], ["--path", p1, p1, "--rounds", "5"],
                     ["--verdict-one", "--rounds", "5"]):
            code, _, _ = call(args)
            self.assertEqual(code, 2, args)


class ReadOnceTest(unittest.TestCase):
    """#176 mục 4: mỗi log chỉ được đọc MỘT lần trong một lần gọi parser, nên dữ liệu được kiểm và dữ liệu được báo cáo là
    một, kể cả khi tệp đổi giữa chừng."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def cases(self):
        """(đối số, {đường dẫn: các dòng của log khác, cũng hợp lệ, thay vào sau lần đọc đầu})."""
        w = lambda name, lines: write(self.folder, name, lines)  # noqa: E731
        slow = pattern(3, 0.5)
        off = [w(f"off{k}.log", log_lines(run=k)) for k in (0, 1)]
        path = [w(f"path{k}.log", PathLog(run=k).lines()) for k in (0, 1)]
        bad_path = [PathLog(run=k, hit_ns=lambda r, s: 150).lines() for k in (0, 1)]
        ks = [0, 1, 2]
        yield [off[0], "--rows", "--rounds", "24"], {off[0]: log_lines(factor=slow)}
        yield ["--verdict", *off, "--rounds", "24"], {p: log_lines(run=k, factor=slow) for k, p in enumerate(off)}
        auto = w("auto.log", log_lines(config="Auto"))
        yield ["--verdict-one", auto, "--rounds", "24"], {auto: log_lines(config="Auto", factor=slow)}
        gauge = w("gauge.log", log_lines(3, spinners=lambda i: ks[i], external=lambda i: ks[i] + 0.0))
        yield (["--gauge", gauge, "--rounds", "3"],
               {gauge: log_lines(3, spinners=lambda i: ks[i], external=lambda i: ks[i] + 0.4)})
        yield ["--path", path[0], "--rounds", "5"], {path[0]: bad_path[0]}
        yield ["--path-verdict", *path, "--rounds", "5"], dict(zip(path, bad_path))

    def test_every_mode_reads_each_log_once(self):
        real = builtins.open
        for args, swaps in self.cases():
            with self.subTest(mode=args[0] if args[0].startswith("--") else "báo cáo"):
                want = call(args)
                self.assertEqual(want[0], 0, want[1] + want[2])
                reads = {p: 0 for p in swaps}

                def spy(file, *a, **kw):
                    if file in reads:
                        reads[file] += 1
                        if reads[file] > 1:
                            data = "\n".join(swaps[file]) + "\n"
                            return io.BytesIO(data.encode()) if "b" in "".join(a[:1]) else io.StringIO(data)
                    return real(file, *a, **kw)
                with mock.patch.object(builtins, "open", spy):
                    got = call(args)
                self.assertEqual(set(reads.values()), {1}, reads)
                self.assertEqual(got, want)

    def test_the_next_call_reads_the_file_again(self):
        path = write(self.folder, "a.log", PathLog().lines())
        first = call(["--path", path, "--rounds", "5"])
        write(self.folder, "a.log", PathLog(hit_ns=lambda r, s: 150).lines())
        second = call(["--path", path, "--rounds", "5"])
        self.assertIsNone(parse._RUN["logs"])
        self.assertEqual(path_verdicts(first[1])["hit_cpu_per_vertex"], parse.PASS)
        self.assertEqual(path_verdicts(second[1])["hit_cpu_per_vertex"], parse.FAIL)


class DocstringTest(unittest.TestCase):
    """#176 mục 4: docstring của parse.py đối chiếu với chính mã."""

    DOC = parse.__doc__

    def test_no_stale_claim_about_the_msaa_copy(self):
        # Từ b9 fix3 phần ABBA khác bản WP-MSAA ở nhiều chỗ hơn "đúng hai chỗ".
        self.assertNotIn("đúng hai chỗ khác", self.DOC)

    def test_usage_lists_every_flag(self):
        _, _, err = call([])
        flags = set(re.findall(r"--[a-z0-9-]+", err))
        self.assertIn("--verdict-one", flags)
        usage = self.DOC[self.DOC.index("Dùng:"):self.DOC.index("Metadata của lượt đo")]
        self.assertEqual(flags - set(re.findall(r"--[a-z0-9-]+", usage)), set())

    def test_metadata_fields_and_rule_tags_exist(self):
        text = re.search(r"`(KIT_META meta=[^`]*)`", self.DOC).group(1)
        self.assertEqual(re.findall(r"(\w+)=", text), parse.META_FIELDS)
        known = set(parse.META_RULES) | set(parse.CROSS_RULES) | {"abba.sections"}
        tags = set(re.findall(r"\[([a-z0-9]+\.[a-z_]+)\]", self.DOC))
        self.assertEqual(tags - known, set())
        self.assertLessEqual({"abba.sections", "part.order", "tess.target", "acount.target"}, tags)


class MetadataTest(unittest.TestCase):
    """b9 fix5, mục chặn 2 của Codex: `load_abba` chỉ phân biệt log có `spinners`, không kiểm cấu hình `Off`/`Auto`, cặp
    SHA hay phiên bản kit; `--verdict-one` luôn in tiêu đề `Auto`. Nay mọi chế độ đòi dòng `KIT_META` của run.sh; log lịch
    sử chỉ đọc qua `--legacy-log`, dòng máy đọc thành `LEGACY <dòng>` không có `=` (b9 fix6), mã thoát 3/4."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name
        self.n = 0

    def w(self, lines):
        self.n += 1
        return write(self.folder, f"m{self.n}.log", lines)

    # Log hợp lệ của từng chế độ (8 vòng ABBA, 6 vòng gauge, 5 vòng path), `run` khác nhau cho hai lượt.
    def abba(self, config="Off", run=0, meta=True):
        return log_lines(8, factor=pattern(1.0, 1.0), config=config, run=run, meta=meta)

    def gauge(self, meta=True):
        return log_lines(6, spinners=lambda i: GaugeTest.K[i], external=lambda i: [0.05, 1.0, 2.0, 2.0, 1.0, 0.1][i],
                         meta=meta)

    def invocations(self, meta=True, second=None):
        """Mọi chế độ trên log hợp lệ: [(nhãn, đối số, dòng máy đọc của kết luận)]. `second` ghi đè metadata của lượt 2."""
        sec = meta if second is None else second
        return [
            ("rows Off", [self.w(self.abba("Off", meta=meta)), "--rounds", "8", "--rows"], "FRAME_COUNTERS_SAME="),
            ("rows Auto", [self.w(self.abba("Auto", meta=meta)), "--rounds", "8"], "FRAME_COUNTERS_SAME="),
            ("verdict", ["--verdict", self.w(self.abba("Off", meta=meta)), self.w(self.abba("Off", 1, meta=sec)),
                         "--rounds", "8"], "VERDICT="),
            ("verdict-one", ["--verdict-one", self.w(self.abba("Auto", meta=meta)), "--rounds", "8"], "VERDICT_ONE="),
            ("gauge", ["--gauge", self.w(self.gauge(meta=meta)), "--rounds", "6"], "GAUGE="),
            ("path", ["--path", self.w(PathLog(meta=meta).lines()), "--rounds", "5"], "PATH_VERDICT_KEY"),
            ("path-verdict", ["--path-verdict", self.w(PathLog(meta=meta).lines()),
                              self.w(PathLog(run=1, meta=sec).lines()), "--rounds", "5"], "PATH_VERDICT "),
        ]

    def rejected(self, args, tag):
        code, out, err = call(args)
        self.assertEqual(code, 2, out + err)
        self.assertIn(f"[{tag}]", err)
        self.assertIsNone(MACHINE_ANYWHERE.search(out), out)
        self.assertNotIn("Traceback", err)
        return err

    def test_valid_logs_pass_and_titles_come_from_the_metadata(self):
        for label, args, line in self.invocations():
            with self.subTest(mode=label):
                code, out, err = call(args)
                self.assertEqual(code, 0, out + err)
                self.assertIn(line, out)
                self.assertIn(f"A `{SHA_A}`", out)
                self.assertIn(f"công cụ `{SHA_T}`, kit `{KIT_HASH}`", out)
                self.assertEqual(layout_problems(out), [])
                self.assertNotIn("LEGACY", out)
        _, out, _ = call(self.invocations()[3][1])
        self.assertIn("# Kết luận một lượt (lượt cấu hình `Auto`,", out)
        self.assertIn("MODE `abba`, cấu hình `Auto`", out)
        _, out, _ = call(self.invocations()[2][1])
        self.assertIn("# Kết luận theo WP-MSAA 7.3 (hai lượt, cấu hình `Off`)", out)
        self.assertEqual(out.count(f"B `{SHA_B}`"), 2)
        _, out, _ = call(self.invocations()[6][1])
        self.assertIn("cấu hình `path`, A", out)
        self.assertIn("B — (không có cây B)", out)

    def test_off_log_is_not_an_auto_verdict(self):
        # Lỗi cũ 1: log `Off` hợp lệ cho `--verdict-one` ⇒ VERDICT_ONE dưới tiêu đề "lượt `Auto`".
        err = self.rejected(["--verdict-one", self.w(self.abba("Off")), "--rounds", "8"], "meta.config")
        self.assertIn("cấu hình Off, kết luận này cần Auto", err)
        # Chiều ngược: lượt `Auto` không vào kết luận hai lượt `Off`; log gauge (Off) cũng không phải lượt Auto.
        self.rejected(["--verdict", self.w(self.abba("Auto")), self.w(self.abba("Auto", 1)), "--rounds", "8"],
                      "meta.config")
        self.rejected(["--verdict-one", self.w(self.gauge()), "--rounds", "6"], "meta.mode")

    def test_off_and_auto_are_not_two_runs(self):
        # Lỗi cũ 2: log `Off` ghép với log `Auto` thành "hai lượt" của --verdict.
        for pair in ((self.abba("Off"), self.abba("Auto", 1)), (self.abba("Auto"), self.abba("Off", 1))):
            with self.subTest(first=pair[0][1]):
                code, out, err = call(["--verdict", self.w(pair[0]), self.w(pair[1]), "--rounds", "8"])
                self.assertEqual(code, 2, out + err)
                self.assertIn("[meta.config]", err)
                self.assertNotIn("# Lượt 1", out)

    def test_two_runs_must_share_the_metadata(self):
        # `kit` khác kit của parser bị [meta.kit] trước (b9 fix6); cho phép kit khác thì vẫn phải cùng kit giữa hai lượt.
        other = {"a": "e" * 40, "b": "f" * 40, "tools": "0" * 40, "kit": OTHER_KIT, "fr": "2" * 64,
                 "inputs": "3" * 64}
        for field, value in other.items():
            with self.subTest(field=field):
                extra = ["--allow-kit-mismatch"] if field == "kit" else []
                err = self.rejected(["--verdict", self.w(self.abba()), self.w(self.abba(run=1, meta={field: value})),
                                     "--rounds", "8"] + extra, "meta.same")
                self.assertIn(f"{field} ", err)
                if field != "b":
                    self.rejected(["--path-verdict", self.w(PathLog().lines()),
                                   self.w(PathLog(run=1, meta={field: value}).lines()), "--rounds", "5"] + extra,
                                  "meta.same")
        # Cùng metadata, khác lượt đo: qua (đã có ở test_valid_logs...); thứ tự hai lượt không đổi kết quả.
        code, out, err = call(["--verdict", self.w(self.abba(run=1)), self.w(self.abba()), "--rounds", "8"])
        self.assertEqual(code, 0, out + err)

    def test_missing_metadata_is_rejected_in_every_mode(self):
        for label, args, _ in self.invocations(meta=None):
            with self.subTest(mode=label):
                err = self.rejected(args, "meta.missing")
                self.assertIn("--legacy-log", err)
        # Chỉ lượt 2 thiếu: cũng từ chối.
        args = ["--verdict", self.w(self.abba()), self.w(self.abba(run=1, meta=None)), "--rounds", "8"]
        self.rejected(args, "meta.missing")
        args = ["--path-verdict", self.w(PathLog().lines()), self.w(PathLog(run=1, meta=None).lines()), "--rounds", "5"]
        self.rejected(args, "meta.missing")

    def meta_cases(self):
        """Mỗi luật của `parse.META_RULES`: các log một lượt (`--rows` ABBA, `--gauge` hay `--path`) phải bị từ chối."""
        abba = self.abba()
        k_others = abba.index("OTHERS_START=0")
        k_snap = next(k for k, line in enumerate(abba) if line.startswith("== round 0 start"))
        head = abba[1]
        rows = lambda lines: [self.w(lines), "--rounds", "8"]  # noqa: E731
        bad_values = {"meta": ["1", "", "02"], "mode": ["ABBA", "x", ""], "config": ["off", "AUTO", ""],
                      "a": ["a" * 39, "A" * 40, "g" * 40, "-", ""], "b": ["b" * 41, "B" * 40, ""],
                      "tools": ["c" * 39, "-"], "kit": ["d" * 40, "D" * 64, "-"], "fr": ["e" * 63, "E" * 64, "-", ""],
                      "inputs": ["f" * 63, "F" * 64, "-", ""],
                      "rounds": ["08", "0", "-1", "8.0", ""]}
        return {
            "meta.missing": [rows(self.abba(meta=None))],
            "meta.lines": [rows(abba[:k_others] + [head] + abba[k_others:]),
                           rows([abba[0]] + abba[2:k_others + 1] + [head] + abba[k_others + 1:]),
                           rows(abba[:1] + abba[2:k_snap] + [head] + abba[k_snap:]),
                           rows(abba[:1] + abba[2:] + [head]),
                           rows(abba[:1] + ["KIT_META"] + abba[2:]),
                           rows(abba[:1] + ["KIT_METAX meta=2"] + abba[2:]),
                           rows(abba[:1] + [head, head] + abba[2:])],
            "meta.fields": ([rows(self.abba(meta={f: v})) for f, vs in bad_values.items() for v in vs]
                            + [rows(self.abba(meta={f: None})) for f in parse.META_FIELDS]
                            + [rows(abba[:1] + [head + " extra=1"] + abba[2:]),
                               rows(abba[:1] + [head + " a=" + SHA_A] + abba[2:]),
                               rows(abba[:1] + [head.replace(" kit=", "  kit=")] + abba[2:]),
                               rows(abba[:1] + [head.replace(" kit=", " kit")] + abba[2:])]),
            "meta.mode": [rows(self.abba(meta={"mode": "gauge"})), rows(self.abba(meta={"mode": "path"})),
                          ["--gauge", self.w(log_lines(6, spinners=lambda i: GaugeTest.K[i], meta={"mode": "abba"})),
                           "--rounds", "6"],
                          ["--path", self.w(PathLog(meta={"mode": "abba", "b": SHA_B}).lines()), "--rounds", "5"]],
            "meta.config": [rows(self.abba(meta={"config": "path"})),
                            ["--gauge", self.w(log_lines(6, spinners=lambda i: GaugeTest.K[i], config="Auto")),
                             "--rounds", "6"],
                            ["--path", self.w(PathLog(meta={"config": "Off"}).lines()), "--rounds", "5"]],
            "meta.commits": [rows(self.abba(meta={"b": "-"})), rows(self.abba(meta={"b": SHA_A})),
                             ["--gauge", self.w(log_lines(6, spinners=lambda i: GaugeTest.K[i], meta={"b": SHA_A})),
                              "--rounds", "6"],
                             ["--path", self.w(PathLog(meta={"b": SHA_B}).lines()), "--rounds", "5"]],
            "meta.rounds": [rows(self.abba(meta={"rounds": 9})), rows(self.abba(meta={"rounds": 7})),
                            ["--path", self.w(PathLog(meta={"rounds": 4}).lines()), "--rounds", "5"]],
            "meta.kit": [rows(self.abba(meta={"kit": OTHER_KIT})),
                         ["--gauge", self.w(log_lines(6, spinners=lambda i: GaugeTest.K[i], meta={"kit": OTHER_KIT})),
                          "--rounds", "6"],
                         ["--path", self.w(PathLog(meta={"kit": OTHER_KIT}).lines()), "--rounds", "5"]],
            "meta.same": [["--verdict", self.w(abba), self.w(self.abba(run=1, meta={"tools": "0" * 40})), "--rounds",
                           "8"],
                          ["--verdict", self.w(abba), self.w(self.abba(run=1, meta={"fr": "2" * 64})), "--rounds",
                           "8"]],
            "meta.legacy": [[self.w(abba), "--rounds", "8", "--legacy-log", "x"],
                            ["--path", self.w(PathLog().lines()), "--rounds", "5", "--legacy-log", "x"]],
        }

    def test_every_meta_rule(self):
        cases = self.meta_cases()
        self.assertEqual(set(cases), set(parse.META_RULES))
        total = 0
        for rule, argss in sorted(cases.items()):
            for args in argss:
                with self.subTest(rule=rule, args=args[-3:]):
                    self.rejected(args, rule)
                    total += 1
        self.assertGreaterEqual(total, 60)

    def test_the_kit_of_the_log_is_the_kit_of_the_parser(self):
        # b9 fix6, mục 5 của QC pathb9-fix5: hai lượt `kit=111…1` (kit thật khác) ⇒ `--verdict` mã 0; kết luận có thể do
        # một parse.py khác parse.py của kit đã đo. Nay: [meta.kit] ở mọi chế độ.
        self.assertEqual(parse.KIT_FILES, kit_files())
        for label, args, line in self.invocations(meta={"kit": OTHER_KIT}):
            with self.subTest(mode=label):
                err = self.rejected(args, "meta.kit")
                self.assertIn(f"khác kit của parser này (`{KIT_HASH}`)", err)
                # b9 fix7: thông báo chỉ cách đọc bằng parser của kit đã đo, không gợi ý cờ đọc đối chiếu.
                self.assertNotIn("--allow-kit-mismatch", err)
                self.assertIn(f"worktree add <thư mục> {SHA_T}`", err)
                # Cờ tường minh: đọc được để đối chiếu, cảnh báo ra stderr, tiêu đề và cuối đầu ra ghi rõ kit khác; dòng
                # máy đọc như log lịch sử (b9 fix7: không token `KEY=`, mã riêng 5, không bao giờ 0).
                code, out, err = call(args + ["--allow-kit-mismatch"])
                self.assertEqual(code, 5, out + err)
                self.assertIn(kit_mismatch_line(line), out)
                self.assertIn("CẢNH BÁO", err)
                self.assertIn(f"kit `{OTHER_KIT}` (KHÁC kit của parser này `{KIT_HASH}`", out)
                self.assertIn("**KIT KHÁC** (`--allow-kit-mismatch`)", out)
                self.assertIn(f"EVIDENCE=kit-mismatch parser={KIT_HASH} log={OTHER_KIT}", out)
                self.assertNotIn("VERDICT=", out)
                for text in out.splitlines():
                    if MACHINE_ANYWHERE.search(text):
                        self.assertTrue(text.startswith("KIT-MISMATCH ") and "=" not in text, text)
                self.assertEqual(layout_problems(out), [])
        # Đúng kit: tiêu đề nói rõ khớp, không cảnh báo; cờ không đổi gì.
        for args in (self.invocations()[0][1], self.invocations()[0][1] + ["--allow-kit-mismatch"]):
            code, out, err = call(args)
            self.assertEqual(code, 0, out + err)
            self.assertIn(f"kit `{KIT_HASH}` (= kit của parser này)", out)
            self.assertNotIn("KIT KHÁC", out)
            self.assertNotIn("CẢNH BÁO", err)
        code, out, err = call(self.invocations()[0][1] + ["--allow-kit-mismatch"] * 2)
        self.assertEqual(code, 2, out + err)

    def test_kit_mismatch_is_never_a_verdict(self):
        # b9 fix7, mục 1 của QC pathb9-fix6 r2: hai log hợp lệ `kit=111…1` + `--allow-kit-mismatch` ⇒ mã 0 và dòng
        # `VERDICT=ĐẠT` neo đầu dòng, trong khi WP-PATH.md mục 10 định nghĩa "ĐẠT khi và chỉ khi `VERDICT=ĐẠT`": kết luận
        # của một parser KHÁC kit đã đo. Nay: mã riêng khác 0 (5 = đọc xong, mã gốc 0; 6 = mã gốc 1), không `VERDICT=`.
        other = {"kit": OTHER_KIT}
        args = ["--verdict", self.w(self.abba(meta=other)), self.w(self.abba(run=1, meta=other)), "--rounds", "8"]
        code, out, err = call(args + ["--allow-kit-mismatch"])
        self.assertNotEqual(code, 0, out + err)
        self.assertEqual(code, 5, out + err)
        self.assertNotRegex(out, r"(?m)^VERDICT")
        self.assertNotIn("VERDICT=", out + err)
        self.assertIn("KIT-MISMATCH VERDICT: ĐẠT", out)
        # Đối chứng: cùng số liệu, kit đúng ⇒ mã 0, `VERDICT=ĐẠT`; cùng dòng máy đọc sau phép đổi dạng.
        good = ["--verdict", self.w(self.abba()), self.w(self.abba(run=1)), "--rounds", "8"]
        code0, out0, _ = call(good)
        self.assertEqual(code0, 0, out0)
        self.assertRegex(out0, r"(?m)^VERDICT=ĐẠT$")
        plain = lambda o: [l for l in fenced(o) if not l.startswith("EVIDENCE=")]  # noqa: E731
        self.assertEqual([kit_mismatch_line(line) for line in plain(out0)], plain(out))
        # Mã gốc 1 (bộ đếm khung lệch) ⇒ 6.
        lines = log_lines(8, factor=pattern(1.0, 1.0), meta=other)
        k = next(k for k, line in enumerate(lines) if line.startswith("### FrameReport mức Counters"))
        lines[k] = lines[k].replace("60 primitive", "61 primitive")
        code, out, err = call([self.w(lines), "--rounds", "8", "--allow-kit-mismatch"])
        self.assertEqual(code, 6, out + err)
        self.assertIn("KIT-MISMATCH FRAME_COUNTERS_SAME: 0", out)
        # Lỗi dữ liệu vẫn là 2; trạng thái không rò sang lần gọi sau.
        code, out, err = call([self.w(log_lines(2, clk=False, meta=other)), "--rounds", "2", "--allow-kit-mismatch"])
        self.assertEqual(code, 2, out + err)
        code, out, _ = call(good)
        self.assertEqual(code, 0, out)
        self.assertNotIn("KIT-MISMATCH", out)

    def test_a_different_parser_rejects_the_log(self):
        # Parser của một kit khác (một tệp kit đổi một byte, hay thiếu tệp) chạy như CLI thật trên log hợp lệ của kit này.
        log = self.w(self.abba())
        for label, change in (("đổi test_property.py", "edit"), ("thiếu probe_tess.rs", "drop")):
            with self.subTest(kit=label):
                folder = tempfile.TemporaryDirectory()
                self.addCleanup(folder.cleanup)
                for name in kit_files():
                    if change == "drop" and name == "probe_tess.rs":
                        continue
                    shutil.copy(os.path.join(HERE, name), folder.name)
                if change == "edit":
                    with open(os.path.join(folder.name, "test_property.py"), "a", encoding="utf-8") as f:
                        f.write("# khác\n")
                proc = subprocess.run([sys.executable, "-I", os.path.join(folder.name, "parse.py"), log, "--rounds", "8"],
                                      capture_output=True, text=True, encoding="utf-8", timeout=120)
                self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
                self.assertIn("[meta.kit]", proc.stderr)
                if change == "drop":
                    self.assertIn("không tính được", proc.stderr)
                else:
                    self.assertIn(f"`{kit_hash(folder.name)}`", proc.stderr)

    def test_legacy_log_is_read_but_never_acceptance_evidence(self):
        for label, args, line in self.invocations(meta=None):
            with self.subTest(mode=label):
                code, out, err = call(args + ["--legacy-log", "path-b9-old"])
                # b9 fix6, mục 4 của QC pathb9-fix5: lượt lịch sử không bao giờ trả 0 (bản fix5: mã 0).
                self.assertEqual(code, 3, out + err)
                self.assertTrue(out.startswith("**LỊCH SỬ, KHÔNG CÓ METADATA** (`--legacy-log path-b9-old`)"), out[:200])
                self.assertIn("KHÔNG dùng làm bằng chứng nghiệm thu", out)
                self.assertIn("EVIDENCE=legacy label=path-b9-old", out)
                self.assertIn(legacy_line(line), out)
                # Không token máy đọc nào, kể cả với bộ đọc không neo đầu dòng (bản fix5 in `LEGACY_VERDICT=ĐẠT`, bộ
                # đọc `VERDICT=(\S+)` lấy được `ĐẠT`): mọi dòng có tên dòng máy đọc không chứa `=`.
                self.assertNotIn("VERDICT=", out)
                for text in out.splitlines():
                    if MACHINE_ANYWHERE.search(text):
                        self.assertTrue(text.startswith("LEGACY ") and "=" not in text, text)
                self.assertIn("cấu hình, cặp SHA, phiên bản kit không kiểm được", out)
                self.assertEqual(layout_problems(out), [])
        _, out, _ = call(self.invocations(meta=None)[3][1] + ["--legacy-log", "auto1"])
        self.assertIn("# Kết luận một lượt (lượt cấu hình không rõ (log lịch sử),", out)
        self.assertNotIn("lượt `Auto`", out)
        # Kết quả lịch sử = kết quả của cùng số liệu có metadata, chỉ khác dạng dòng máy đọc (kiểm số như log thường);
        # mã = mã gốc + 3. Gồm một ca mã gốc 1 (bộ đếm khung lệch ⇒ 4).
        pairs = [(a, b) for (_, a, _), (_, b, _) in zip(self.invocations(meta=True), self.invocations(meta=None))]
        mismatched = []
        for meta in (True, None):
            lines = log_lines(8, factor=pattern(1.0, 1.0), meta=meta)
            k = next(k for k, line in enumerate(lines) if line.startswith("### FrameReport mức Counters"))
            lines[k] = lines[k].replace("60 primitive", "61 primitive")
            mismatched.append([self.w(lines), "--rounds", "8"])
        pairs.append(tuple(mismatched))
        codes = set()
        for a, b in pairs:
            ca, oa, _ = call(a)
            cb, ob, _ = call(b + ["--legacy-log", "x"])
            codes.add(ca)
            self.assertEqual(cb, ca + 3, ob)
            # `FRAME_COUNTERS_DIFF` nêu tệp và số dòng (log lịch sử ngắn hơn một dòng): so phần còn lại.
            plain = lambda o: [l for l in fenced(o) if not l.startswith(("EVIDENCE=", "FRAME_COUNTERS_DIFF"))]  # noqa
            self.assertEqual([legacy_line(line) for line in plain(oa)],
                             [line for line in plain(ob) if not line.startswith("LEGACY FRAME_COUNTERS_DIFF")])
            self.assertEqual(sum(l.startswith("FRAME_COUNTERS_DIFF") for l in fenced(oa)),
                             sum(l.startswith("LEGACY FRAME_COUNTERS_DIFF") for l in fenced(ob)))
        self.assertEqual(codes, {0, 1})
        # Log lịch sử hỏng vẫn bị từ chối như log thường.
        broken = log_lines(2, clk=False, meta=None)
        code, out, err = call([self.w(broken), "--rounds", "2", "--legacy-log", "x"])
        self.assertEqual(code, 2, out + err)
        self.assertIn("thiếu dòng CLK_TCK", err)

    def test_legacy_flag_arguments(self):
        good = self.w(self.abba(meta=None))
        for args in ([good, "--rounds", "8", "--legacy-log"], [good, "--rounds", "8", "--legacy-log", ""],
                     [good, "--rounds", "8", "--legacy-log", "-x"], [good, "--rounds", "8", "--legacy-log", "a b"],
                     [good, "--rounds", "8", "--legacy-log", "a", "--legacy-log", "b"]):
            with self.subTest(args=args[3:]):
                code, out, err = call(args)
                self.assertEqual(code, 2, out + err)
                self.assertIn("--legacy-log NHÃN", err)
        # --fix1-log chỉ cùng --legacy-log (log fix1 có trước metadata).
        p = self.w(PathLog(fix1=True).lines())
        code, out, err = call(["--path", p, "--rounds", "5", "--fix1-log"])
        self.assertEqual(code, 2, out + err)
        code, out, err = call(["--path", p, "--rounds", "5", "--fix1-log", "--legacy-log", "pfix1"])
        self.assertEqual(code, 3, out + err)
        self.assertIn("LEGACY PATH_VERDICT_KEY ", out)
        # Trạng thái lịch sử không rò sang lần gọi sau (main dùng lại trong cùng tiến trình).
        code, out, err = call([good, "--rounds", "8"])
        self.assertEqual(code, 2, out + err)
        self.assertIn("[meta.missing]", err)


BASH = shutil.which("bash")


class RunShTest(unittest.TestCase):
    """run.sh. Hành vi (mục 9 của Codex pathb9-r2) kiểm bằng cách nạp phần hàm (`RUN_SH_FUNCTIONS_ONLY=1 source
    run.sh`) và gọi hàm thật: lịch vòng, phân loại lỗi/quá hạn của `bench`, lọc tiến trình khác, đếm dòng, cổng 7.1
    "Máy". Kiểm chuỗi chỉ còn ở chỗ không có cách chạy: thân lượt đo cần cây dựng sẵn, cargo, taskset và /proc của
    home1; `frame_report.rs` là ví dụ `test = false` (Cargo.toml không được đổi) nên không có test Rust; khoảng đo của
    probe không quan sát được từ ngoài. Mỗi tiến trình con có hạn giờ."""

    def read(self, name="run.sh"):
        with open(os.path.join(HERE, name), encoding="utf-8") as f:
            return f.read()

    def sh(self, script, env=None, code=0):
        """Chạy `script` trong bash sau khi nạp phần hàm của run.sh; trả stdout."""
        full = 'RUN_SH_FUNCTIONS_ONLY=1 source ./run.sh\n' + script
        proc = subprocess.run([BASH, "-c", full], cwd=HERE, capture_output=True, text=True, encoding="utf-8",
                              timeout=60,
                              env={**os.environ, **(env or {})})
        self.assertEqual(proc.returncode, code, proc.stdout + proc.stderr)
        return proc.stdout

    # --- hành vi ---

    @unittest.skipUnless(BASH, "cần bash")
    def test_sourcing_loads_only_the_functions(self):
        out = self.sh("echo LOADED; for f in order snap bench proc_records others_in count_lines eligible kit_meta; do "
                      "type $f >/dev/null && echo $f; done")
        self.assertEqual(out.split(), ["LOADED", "order", "snap", "bench", "proc_records", "others_in", "count_lines",
                                       "eligible", "kit_meta"])
        # Chạy (không nạp) với cờ: thoát 0, không làm gì (không dựng, không đo).
        proc = subprocess.run([BASH, "run.sh"], cwd=HERE, capture_output=True, text=True, encoding="utf-8", timeout=60,
                              env={**os.environ, "RUN_SH_FUNCTIONS_ONLY": "1"})
        self.assertEqual((proc.returncode, proc.stdout, proc.stderr), (0, "", ""))

    @unittest.skipUnless(BASH, "cần bash")
    def test_round_order_is_the_parser_schedule(self):
        out = self.sh("for i in $(seq 0 11); do order $i; done").splitlines()
        self.assertEqual(out, [" ".join(parse.schedule(i)) for i in range(12)])

    @unittest.skipUnless(BASH and shutil.which("timeout"), "cần bash và timeout")
    def test_bench_classifies_success_failure_and_timeout(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        stub = os.path.join(folder.name, "bin")
        os.mkdir(stub)
        # `taskset` giả: bỏ `-c <lõi>` rồi chạy lệnh (máy dev không có taskset; ghim lõi không phải điều được kiểm).
        with open(os.path.join(stub, "taskset"), "w", encoding="utf-8", newline="\n") as f:
            f.write('#!/bin/sh\nshift 2\nexec "$@"\n')
        os.chmod(os.path.join(stub, "taskset"), 0o755)
        tmp = folder.name.replace("\\", "/")
        # PATH của bash cần dạng POSIX (Git Bash trên Windows: `cygpath`; Linux: giữ nguyên).
        script = ('stub=$(cygpath -u "$STUB" 2>/dev/null || printf "%s" "$STUB")\n'
                  'export PATH="$stub:$PATH" tmp="$TMPDIR_B" RUN_TIMEOUT=1 CORES=4-7\n'
                  'bench ok sh -c "echo out-ok; echo err-ok >&2"; echo "rc_ok=$?"\n'
                  'bench bad sh -c "echo out-bad; exit 3"; echo "rc_bad=$?"\n'
                  'bench slow sleep 5; echo "rc_slow=$?"\n')
        out = self.sh(script, env={"STUB": stub.replace("\\", "/"), "TMPDIR_B": tmp})
        self.assertEqual(out.split(), ["rc_ok=0", "rc_bad=1", "rc_slow=1"])
        with open(os.path.join(folder.name, "bench.log"), encoding="utf-8") as f:
            log = f.read().splitlines()
        self.assertEqual(log, ["out-ok", "err-ok", "out-bad", "RUN_FAILED bad (exit 3)",
                               "RUN_TIMEOUT slow after 1s (exit 124)"])
        # Dòng RUN_* làm parser từ chối log (mã 2), không bao giờ thành số đo.
        for line in log[3:]:
            self.assertTrue(line.startswith(("RUN_FAILED", "RUN_TIMEOUT")))

    # Bảng tiến trình giả (định dạng `proc_records`: pid, ppid, tuổi, tên, đối số; tab). run.sh có PID 100.
    PROCS = [
        ("1", "0", "9000", "systemd", "/sbin/init"),
        ("100", "90", "60", "bash", "bash changes/WP-PATH-perf/run.sh"),
        ("101", "100", "50", "cargo", "cargo build --release -p macon-engine"),
        ("102", "101", "40", "rustc", "rustc --crate-name macon_engine"),
        ("103", "100", "0", "awk", "awk -F \\t -v root=100"),
        ("90", "1", "61", "bash", "bash -c . ~/.cargo/env; cd ~/macon-build/x && cargo clippy --workspace && MODE=path bash run.sh"),
        ("200", "1", "30", "cargo", "cargo test -p macon-engine grep_filter"),
        ("201", "1", "29", "bash", "bash -c . ~/.cargo/env; cd ~/macon-build/y && cargo clippy --workspace"),
        ("202", "1", "28", "rustc", "rustc --crate-name other"),
        ("203", "1", "27", "frame_report", "target/release/examples/frame_report overhead --software"),
        ("204", "1", "26", "macon_engine-1a", "target/P/release/deps/macon_engine-1a2b perf_probe --nocapture"),
        ("205", "1", "25", "bash", "bash /home/u/measure.sh"),
        ("206", "1", "24", "bash", "bash -x bisect.sh good bad"),
        ("207", "1", "23", "grep", "grep -E cargo (build|test)"),
        ("208", "1", "22", "cargo", "cargo --version"),
        ("209", "1", "21", "cargo", "cargo +nightly build"),
        ("210", "1", "20", "vim", "vim notes.txt"),
        ("211", "1", "19", "cargo", "cargo run -- --token=SECRET123"),
        ("212", "1", "18", "sshd", "sshd: u@notty"),
        ("213", "1", "17", "macon_engine-1a", "target/debug/deps/macon_engine-1a2b offscreen_"),
        ("214", "1", "16", "measure.sh", "/home/u/measure.sh"),
    ]

    @unittest.skipUnless(BASH, "cần bash")
    def test_other_process_filter_and_count(self):
        # Mục 6, 7 của Codex pathb9-r3. Bản cũ (`grep -E "$OTHERS" | grep -v grep` trên `ps -eo etime,user,cmd`) bỏ
        # `cargo test ... grep_filter` (có chữ grep) và đếm dòng `bash -c ... cargo clippy` của ssh; còn in nguyên dòng
        # lệnh. Nay: theo tên chương trình và đối số thật, loại đúng run.sh (PID 100) và cây con của nó.
        # Đối số cách nhau bằng byte US như `proc_records` ghi (b9 fix9).
        table = "\n".join("\t".join(row[:4] + (row[4].replace(" ", "\x1f"),)) for row in self.PROCS)
        out = self.sh('lines=$(printf "%s\\n" "$PROCS" | others_in 100); printf "%s\\n" "$lines"; '
                      'echo "N=$(count_lines "$lines")"; echo "E=$(count_lines "")"', env={"PROCS": table})
        got = out.splitlines()
        self.assertEqual(got[-2:], ["N=9", "E=0"])
        self.assertEqual(got[:-2], ["pid=200 comm=cargo age=30s", "pid=202 comm=rustc age=28s",
                                    "pid=203 comm=frame_report age=27s", "pid=204 comm=macon_engine-1a age=26s",
                                    "pid=205 comm=bash age=25s", "pid=206 comm=bash age=24s",
                                    "pid=209 comm=cargo age=21s", "pid=211 comm=cargo age=19s",
                                    "pid=214 comm=measure.sh age=16s"])
        # Mục 7: không bao giờ in đối số (có thể chứa bí mật).
        self.assertNotIn("SECRET123", out)
        self.assertNotIn("--", out)

    def counted(self, procs):
        """PID mà `proc_records | others_in` đếm, trên một /proc giả: `procs` = [(pid, comm, argv)], ppid 1."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        with open(os.path.join(folder.name, "uptime"), "w", newline="\n") as f:
            f.write("5000.00 1.00\n")
        for pid, comm, argv in procs:
            d = os.path.join(folder.name, str(pid))
            os.mkdir(d)
            for name, data in (("comm", comm + "\n"), ("stat", f"{pid} ({comm}) S 1" + " 0" * 17 + " 400000 0\n"),
                               ("cmdline", "".join(a + "\0" for a in argv))):
                with open(os.path.join(d, name), "wb") as f:
                    f.write(data.encode("utf-8"))
        out = self.sh('proc_records "$FAKE_PROC" | others_in 100', env={"FAKE_PROC": folder.name.replace("\\", "/")})
        self.assertNotIn("SECRET", out)
        return [int(p) for p in re.findall(r"(?m)^pid=([0-9]+) comm=\S+ age=[0-9]+s$", out)]

    @unittest.skipUnless(BASH, "cần bash")
    def test_other_processes_are_classified_by_real_arguments(self):
        # #176 mục 3: `argv` gộp bằng dấu cách làm mất ranh giới đối số, và giá trị của cờ cargo bị nhận là lệnh con.
        yes = [
            ("cargo", ["cargo", "--color", "always", "test"]),
            ("cargo", ["cargo", "--config", "net.offline = true", "build", "--release"]),
            ("cargo", ["cargo", "--config", "/home/u/my dir/c.toml", "clippy"]),
            ("cargo", ["cargo", "+stable", "-C", "/tmp/a b", "-Z", "unstable-options", "check"]),
            ("cargo", ["cargo", "--color=always", "-q", "doc"]),
            ("cargo", ["/opt/rust tools/bin/cargo", "run", "--", "--token=SECRET"]),
            ("cargo", ["cargo", "t"]), ("cargo", ["cargo", "b", "-r"]), ("cargo", ["cargo", "bench"]),
            ("bash", ["bash", "/home/u/my dir/measure.sh"]),
            ("bash", ["bash", "-o", "pipefail", "bisect.sh", "SECRET"]),
            ("bash", ["bash", "--rcfile", "/dev/null", "-x", "measure.sh"]),
            ("macon_engine-1a", ["/t/my dir/macon_engine-1a2b", "--nocapture", "perf_probe"]),
        ]
        no = [
            ("cargo", ["cargo", "--color", "build", "metadata"]),
            ("cargo", ["cargo", "--config", "build.jobs = 2", "tree"]),
            ("cargo", ["cargo", "--config", "test", "--version"]),
            ("cargo", ["cargo", "metadata", "test"]), ("cargo", ["cargo"]), ("cargo", []),
            ("cargo", ["cargo", "-q\x1ftest"]), ("cargo", ["cargo", "--config=a\n9999\t1\t1\trustc\tx"]),
            ("bash", ["bash", "-lc", "cd /x && ./measure.sh"]),
            ("bash", ["bash", "-c", "cargo test", "measure.sh"]),
            ("bash", ["bash", "notes.txt measure.sh"]),
            ("macon_engine-1a", ["/t/perf_probe dir/macon_engine-1a2b", "not perf_probe"]),
        ]
        procs = [(1000 + k, comm, argv) for k, (comm, argv) in enumerate(yes + no)]
        got = set(self.counted(procs))
        self.assertNotIn(9999, got)  # đối số có xuống dòng và tab không giả được một dòng của bảng
        for pid, _, argv in procs:
            with self.subTest(argv=argv):
                self.assertEqual(pid in got, pid < 1000 + len(yes))

    # --- chọn lõi (#176 mục 3) ---

    @unittest.skipUnless(BASH, "cần bash")
    def test_cores_come_from_the_allowed_list(self):
        def pick(allowed, code=0):
            return self.sh('pick_cores "$ALLOWED"; rc=$?; echo "$CORES|${SPIN_CORES[*]}"; exit $rc', env={"ALLOWED": allowed},
                           code=code).splitlines()[-1]
        self.assertEqual(pick("0-27"), "24,25,26,27|0 1")          # home1: như trước (24-27, spinner 0 và 1)
        self.assertEqual(pick("8-15"), "12,13,14,15|8 9")          # nproc = 8 từng chọn 4-7 và 0, 1: ngoài affinity
        self.assertEqual(pick("0,2,4-6,9,12-14"), "9,12,13,14|0 2")
        # Dưới 8 lõi, hay danh sách sai dạng: không chọn gì.
        for bad in ("3-9", "0-2,5", "", "a-b", "0-7,x", "9-2,0-7"):
            with self.subTest(bad=bad):
                self.assertEqual(pick(bad, code=1), "|")

    @unittest.skipUnless(BASH and shutil.which("taskset") and os.path.exists("/proc/self/status"), "cần Linux, taskset")
    def test_allowed_list_follows_the_real_affinity(self):
        cpus = sorted(os.sched_getaffinity(0))
        some = cpus[-1:]
        proc = subprocess.run(["taskset", "-c", ",".join(map(str, some)), BASH, "-c",
                               "RUN_SH_FUNCTIONS_ONLY=1 source ./run.sh; expand_cpus \"$(allowed_cpus)\""], cwd=HERE,
                              capture_output=True, text=True, timeout=60)
        self.assertEqual(proc.stdout.split(), [str(c) for c in some], proc.stderr)

    @unittest.skipUnless(BASH, "cần bash")
    def test_spinners_must_be_alive(self):
        # `b` tự thoát (không dùng kill: Git Bash có thể làm rơi tín hiệu gửi ngay sau khi tạo tiến trình).
        out = self.sh('sleep 20 & a=$!; sh -c "exit 0" & b=$!; wait $b; all_alive; echo "none=$?"\n'
                      'all_alive $a; echo "live=$?"; all_alive $a $b; echo "dead_last=$?"; all_alive $b $a; '
                      'echo "dead_first=$?"; kill $a; true')
        self.assertEqual(out.split(), ["none=0", "live=0", "dead_last=1", "dead_first=1"])

    def test_run_uses_the_picked_cores(self):
        text = self.read()
        body = text[text.index("set -euo pipefail"):]
        self.assertNotIn("$(nproc)", body)
        self.assertIn('ALLOWED=$(allowed_cpus) ||', body)
        self.assertIn('pick_cores "$ALLOWED" ||', body)
        self.assertIn('taskset -c "${SPIN_CORES[$c]}" bash -c "while :; do :; done" &', body)
        self.assertLess(body.index('all_alive "${spin_pids[@]}"'), body.index('snap start "$i"'))

    def test_run_sh_never_prints_command_lines(self):
        text = self.read()
        self.assertNotIn("ps -eo", text)
        self.assertNotRegex(text, r"\bcmd\b|\bargs=\)")
        self.assertEqual(text.count('others=$(proc_records | others_in "$$")'), 2)

    @unittest.skipUnless(os.path.exists("/proc/self/stat") and BASH, "cần Linux /proc và bash")
    def test_proc_records_reads_the_real_process_table(self):
        out = self.sh('sleep 30 & sp=$!; proc_records | awk -F "\\t" -v p=$$ -v s=$sp '
                      '"\\$1 == p || \\$1 == s"; kill $sp')
        rows = [line.split("\t") for line in out.splitlines()]
        self.assertEqual(len(rows), 2, out)
        self.assertTrue(all(len(r) == 5 for r in rows), out)
        sleep = next(r for r in rows if r[3] == "sleep")
        self.assertEqual(sleep[4], "sleep\x1f30")
        self.assertTrue(sleep[2].isdigit(), sleep)

    @unittest.skipUnless(BASH, "cần bash")
    def test_eligibility_needs_zero_other_processes_at_both_ends(self):
        self.assertEqual(self.sh("eligible 0 0"), "RUN_ELIGIBLE=1\n")
        for start, end in ((1, 0), (0, 2), (3, 1)):
            out = self.sh(f"eligible {start} {end} || echo rc=$?")
            self.assertRegex(out, rf"^RUN_ELIGIBLE=0 OTHERS_START={start} OTHERS_END={end}: .*không dùng được")
            self.assertTrue(out.endswith("rc=1\n"), out)
            # Dòng này không bắt đầu bằng OTHERS_, nên không làm parser thấy dòng OTHERS_* thứ hai trong đầu ra đầy đủ.
            self.assertIsNone(parse.OTHERS_LINE.match(out.splitlines()[0]))

    def kit_files(self):
        return re.search(r'(?m)^KIT_FILES="([^"]*)"$', self.read()).group(1).split()

    @unittest.skipUnless(BASH and shutil.which("sha256sum"), "cần bash và sha256sum")
    def test_kit_meta_writes_the_line_the_parser_checks(self):
        # b9 fix5: hàm thật của run.sh, trên chính các tệp kit này; parser đọc lại dòng và nhận nó cho đúng chế độ.
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        abba = os.path.join(folder.name, "commits-abba")
        path = os.path.join(folder.name, "commits-path")
        with open(abba, "w", encoding="utf-8", newline="\n") as f:
            f.write(f"A  {SHA_A}\nB  {SHA_B}\nA2 {SHA_A}\ntools {SHA_T}\n")
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(f"A  {SHA_A}\nHEAD {SHA_T}\ntools {SHA_T}\n")
        fr = os.path.join(folder.name, "frame_report.rs")
        with open(fr, "w", encoding="utf-8", newline="\n") as f:
            f.write("fn main() {}\n")
        fr_hash = hashlib.sha256(b"fn main() {}\n").hexdigest()
        conv = 'c() { cygpath -u "$1" 2>/dev/null || printf "%s" "$1"; }\n'
        env = {"ABBA": abba, "PATHC": path, "FR": fr}
        for mode, config, commits, b in (("abba", "Auto", "ABBA", SHA_B), ("gauge", "Off", "ABBA", SHA_B),
                                          ("path", "path", "PATHC", "-")):
            with self.subTest(mode=mode):
                out = self.sh(conv + f'kit_meta {mode} {config} "$(c "${commits}")" . 7 "$(c "$FR")" {IN_HASH}', env=env)
                self.assertEqual(out, f"KIT_META meta=2 mode={mode} config={config} a={SHA_A} b={b} tools={SHA_T} "
                                      f"kit={KIT_HASH} fr={fr_hash} inputs={IN_HASH} rounds=7\n")
                p = write(folder.name, "meta.log", [out.strip()])
                # b9 fix6: parser nhận dòng vì `kit` là kit của chính nó (cùng thư mục kit).
                meta = parse.check_meta(p, mode, parse.META_MODES[mode], 7)
                self.assertEqual((meta["kit"], meta["fr"]), (KIT_HASH, fr_hash))
        # Thiếu tệp kit, thiếu SHA hay thiếu frame_report.rs: trả 1, không in dòng nào ra stdout.
        for args in ('"$(c "$ABBA")" /no/such/kit 7 "$(c "$FR")" ' + IN_HASH,
                     '/dev/null . 7 "$(c "$FR")" ' + IN_HASH, '"$(c "$ABBA")" . 7 "$(c "$FR")"',
                     '"$(c "$ABBA")" . 7 "$(c "$FR")" ' + IN_HASH[1:],
                     '"$(c "$ABBA")" . 7 /no/such/frame_report.rs ' + IN_HASH, '"$(c "$ABBA")" . 7'):
            with self.subTest(args=args):
                out = self.sh(conv + f'kit_meta abba Off {args} || echo rc=$?', env=env)
                self.assertEqual(out, "rc=1\n")

    @unittest.skipUnless(BASH and shutil.which("sha256sum"), "cần bash và sha256sum")
    def test_kit_meta_checks_every_value_before_the_build(self):
        # b9 fix6, mục 7, 8 của QC pathb9-fix5: `ROUNDS=08` và SHA ngắn từng ra dòng KIT_META (K3, K4 mã 0) mà parser
        # từ chối sau khi đã dựng hay đo. Nay kit_meta trả 1 (run.sh: KIT_META_FAILED, mã 3) trước khi dựng.
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        conv = 'c() { cygpath -u "$1" 2>/dev/null || printf "%s" "$1"; }\n'

        def commits(text):
            p = os.path.join(folder.name, "commits")
            with open(p, "w", encoding="utf-8", newline="\n") as f:
                f.write(text)
            return p

        good = f"A  {SHA_A}\nB  {SHA_B}\nA2 {SHA_A}\ntools {SHA_T}\n"
        cases = [("abba", good, "08"), ("abba", good, "0"), ("abba", good, ""), ("abba", good, "7x"),
                 ("abba", good, "1\u0660"), ("abba", good.replace(SHA_A, "abc"), "7"),
                 ("abba", good.replace(SHA_B, SHA_B.upper()), "7"), ("abba", good.replace(SHA_T, SHA_T + "0"), "7"),
                 ("abba", f"A  {SHA_A}\ntools {SHA_T}\n", "7"),
                 ("path", f"A  {SHA_A}\nB  {SHA_B}\ntools {SHA_T}\n", "7")]
        for mode, text, rounds in cases:
            with self.subTest(mode=mode, rounds=rounds, commits=text.splitlines()[0][:12]):
                out = self.sh(conv + f'kit_meta {mode} Off "$(c "$CM")" . "$R" ./run.sh {IN_HASH} || echo rc=$?',
                              env={"CM": commits(text), "R": rounds})
                self.assertEqual(out, "rc=1\n")
        # Đối chứng: cùng tệp commits hợp lệ ⇒ một dòng KIT_META.
        out = self.sh(conv + f'kit_meta abba Off "$(c "$CM")" . 7 ./run.sh {IN_HASH}', env={"CM": commits(good)})
        self.assertTrue(out.startswith("KIT_META meta=2 mode=abba"), out)
        # sha256sum lỗi (không đọc được tệp): bản cũ in `kit=` của nội dung rỗng với mã 0.
        stub = os.path.join(folder.name, "bin")
        os.mkdir(stub)
        with open(os.path.join(stub, "sha256sum"), "w", encoding="utf-8", newline="\n") as f:
            f.write("#!/bin/sh\necho 'sha256sum: -: Input/output error' >&2\nexit 1\n")
        os.chmod(os.path.join(stub, "sha256sum"), 0o755)
        out = self.sh(conv + 'export PATH="$(c "$STUB"):$PATH"; kit_meta abba Off "$(c "$CM")" . 7 ./run.sh '
                      + IN_HASH + ' || echo rc=$?',
                      env={"CM": commits(good), "STUB": stub})
        self.assertEqual(out, "rc=1\n")

    @unittest.skipUnless(BASH and shutil.which("sha256sum") and hasattr(os, "geteuid") and os.geteuid() != 0,
                         "cần bash, sha256sum và người dùng không phải root (quyền tệp có tác dụng)")
    def test_kit_meta_fails_on_an_unreadable_kit_file(self):
        # Đúng ca K2 của QC: `chmod 000 test_property.py` ⇒ bản cũ báo Permission denied mà vẫn in KIT_META, mã 0.
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        for name in self.kit_files():
            shutil.copy(os.path.join(HERE, name), folder.name)
        locked = os.path.join(folder.name, "test_property.py")
        os.chmod(locked, 0)
        self.addCleanup(os.chmod, locked, 0o644)
        cm = os.path.join(folder.name, "commits")
        with open(cm, "w", encoding="utf-8", newline="\n") as f:
            f.write(f"A  {SHA_A}\nB  {SHA_B}\ntools {SHA_T}\n")
        out = self.sh(f'kit_meta abba Off "$CM" "$KIT" 7 "$KIT/run.sh" {IN_HASH} || echo rc=$?', env={"CM": cm, "KIT": folder.name})
        self.assertEqual(out, "rc=1\n")

    @unittest.skipUnless(BASH, "cần bash")
    def test_rounds_are_checked_before_anything(self):
        # Mục 8 của QC: `ROUNDS=08` ⇒ mã 2 ngay, trước dòng `== MODE` (không tạo log, không dựng).
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        kit = os.path.join(folder.name, "changes", "WP-PATH-perf")
        os.makedirs(kit)
        for name in self.kit_files():
            shutil.copy(os.path.join(HERE, name), kit)
        for rounds in ("08", "0", "x", "1\u0660", ""):
            with self.subTest(rounds=rounds):
                env = {**os.environ, "MODE": "path", "ROUNDS": rounds}
                proc = subprocess.run([BASH, "changes/WP-PATH-perf/run.sh"], cwd=folder.name, capture_output=True,
                                      text=True, encoding="utf-8", errors="replace", timeout=60, env=env)
                if rounds == "":
                    # Rỗng ⇒ mặc định của MODE (5 với path): qua phép kiểm, dừng sau vì cây giả không có .bench.
                    self.assertNotIn("ROUNDS phải", proc.stdout)
                    continue
                self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
                self.assertIn("ROUNDS phải là số nguyên dương viết chuẩn", proc.stdout)
                self.assertNotIn("== MODE", proc.stdout)

    @unittest.skipUnless(BASH, "cần bash")
    def test_kit_with_carriage_returns_stops_before_anything(self):
        # b9 fix6, mục 1 của QC pathb9-fix5: kit CRLF (prepare.sh fix4 trên máy dev) làm run.sh lỗi cú pháp ở dòng 46
        # trên home1. Nay: một tệp kit có CR, hay cả kit CRLF (kể cả run.sh) ⇒ KIT_CRLF, mã 3, trước dòng `== MODE`.
        def tree(crlf):
            folder = tempfile.TemporaryDirectory()
            self.addCleanup(folder.cleanup)
            kit = os.path.join(folder.name, "changes", "WP-PATH-perf")
            os.makedirs(kit)
            for name in self.kit_files():
                with open(os.path.join(HERE, name), "rb") as f:
                    data = f.read()
                with open(os.path.join(kit, name), "wb") as f:
                    f.write(data.replace(b"\n", b"\r\n") if name in crlf else data)
            return folder.name

        def run(top):
            return subprocess.run([BASH, "changes/WP-PATH-perf/run.sh"], cwd=top, capture_output=True, text=True,
                                  encoding="utf-8", errors="replace", timeout=60, env={**os.environ, "MODE": "abba"})

        for label, crlf in (("parse.py", {"parse.py"}), ("cả kit", set(self.kit_files()))):
            with self.subTest(crlf=label):
                proc = run(tree(crlf))
                self.assertEqual(proc.returncode, 3, proc.stdout + proc.stderr)
                self.assertTrue(proc.stdout.startswith("KIT_CRLF: "), proc.stdout + proc.stderr)
                self.assertNotIn("== MODE", proc.stdout)
        # Đối chứng: cùng cây, kit LF ⇒ qua phép kiểm (dừng sau vì cây giả không có .bench, không phải mã 3).
        proc = run(tree(set()))
        self.assertNotIn("KIT_CRLF", proc.stdout + proc.stderr)
        self.assertNotEqual(proc.returncode, 3, proc.stdout + proc.stderr)

    def test_kit_files_are_the_files_of_the_kit(self):
        tracked = sorted(n for n in os.listdir(HERE) if n.endswith((".py", ".sh", ".rs")))
        self.assertEqual(self.kit_files(), tracked)

    def test_metadata_is_the_first_line_of_the_bench_log(self):
        # b9 fix5: dòng KIT_META tạo log bench (`>`), mọi dòng khác nối thêm (`>>`) sau nó; dựng lỗi ⇒ mã 3.
        text = self.read()
        body = text[text.index("set -euo pipefail"):]
        self.assertEqual(re.findall(r'[^>]> "\$tmp/bench\.log"', body), [' > "$tmp/bench.log"'])
        call = 'kit_meta "$MODE" "$CONFIG" .bench/commits changes/WP-PATH-perf "$ROUNDS" "$fr" '
        # b9 fix8: gọi hai lần: trước khi dựng chỉ để kiểm, sau khi dựng với băm đầu vào thật.
        self.assertEqual(body.count(call), 2)
        check, meta = body.index(call), body.index("meta=$(" + call)
        self.assertEqual(body.count('{ echo "KIT_META_FAILED"; exit 3; }'), 2)
        build = body.index("cargo build --release")
        self.assertLess(check, body.index('"$inputs" verify .'))
        self.assertLess(body.index('"$inputs" verify .'), build)
        self.assertLess(body.rindex("cargo build --release"), body.index('"$inputs" collect .'))
        self.assertLess(body.index('"$inputs" collect .'), meta)
        self.assertLess(body.index("fr=crates/macon-engine/examples/frame_report.rs"), check)
        first = body.index('echo "$meta" > "$tmp/bench.log"')
        appends = [m.start() for m in re.finditer(r'>> "\$tmp/bench\.log"', body)]
        self.assertLess(meta, first)
        self.assertLess(first, min(appends))
        self.assertLess(body.index('case "$MODE/$CONFIG" in'), check)
        # run.sh không bao giờ đọc lượt của chính nó như log lịch sử (chỉ chú thích nhắc tới cờ).
        self.assertEqual(re.findall(r"(?m)^[^#\n]*--legacy-log.*$", text), [])

    @unittest.skipUnless(os.path.exists("/proc/stat") and BASH, "cần Linux /proc và bash")
    def test_snap_function_writes_a_line_the_parser_reads(self):
        out = self.sh("snap start 0; sleep 0.2; snap done 0").splitlines()
        self.assertEqual(len(out), 2, out)
        for line in out:
            self.assertRegex(line, parse.SNAP_LINE)

    # --- chuỗi: thân lượt đo (cần cây dựng sẵn, cargo, taskset, /proc của home1) ---

    def test_machine_lines_go_into_the_bench_log_and_gate_the_parser(self):
        # Mục 6: hai dòng OTHERS_* chỉ ghi vào log bench (đầu ra đầy đủ có đúng một dòng mỗi loại); cổng 7.1 "Máy"
        # đứng sau BENCH_RC (chạy xong) và trước parser (dùng được), mã 10 riêng.
        text = self.read()
        self.assertEqual(text.count('echo "OTHERS_START=$others_start" >> "$tmp/bench.log"'), 1)
        self.assertEqual(text.count('echo "OTHERS_END=$others_end" >> "$tmp/bench.log"'), 1)
        self.assertEqual(len(re.findall(r'(?m)^\s*echo "OTHERS_', text)), 2)
        body = text[text.index("set -euo pipefail"):]
        start, loop = body.index('echo "OTHERS_START='), body.index("for i in $(seq 0")
        end, cat = body.index('echo "OTHERS_END='), body.index('cat "$tmp/bench.log"')
        rc, gate, parse_ = (body.index('echo "BENCH_RC=$rc"'), body.index('eligible "$others_start" "$others_end" '
                                                                          '|| exit 10'), body.index('echo "== parse"'))
        self.assertLess(start, loop)
        self.assertLess(loop, end)
        self.assertLess(end, cat)
        self.assertLess(rc, gate)
        self.assertLess(gate, parse_)

    def test_run_sh_keeps_the_rt1_schedule_and_bench(self):
        text = self.read()
        self.assertIn('timeout -k 10 "$RUN_TIMEOUT" taskset -c "$CORES" "$@"', text)
        self.assertIn('bench "round $i run $w ${count[$w]} mode $mode" "${BIN[$w]}" "$mode" --software --rounds 2',
                      text)
        self.assertIn("for mode in overhead viewports; do", text)
        self.assertIn("export LP_NUM_THREADS=4", text)
        self.assertIn("seq=$(order \"$i\")", text)

    def test_path_mode_runs_frame_report_and_the_probe(self):
        text = self.read()
        self.assertIn('bench "round $i path frame_report" "${BIN[P]}" path --software --rounds 1 --first-round "$i" '
                      '--frames 60', text)
        self.assertIn('env MACON_REQUIRE_GPU=1 "${BIN[T]}" perf_probe --nocapture --test-threads=1 \\\n'
                      '      --skip kit_ || { rc=1; break; }', text)
        self.assertIn('echo "=== round $i path frame_report"', text)
        self.assertIn('echo "=== round $i path probe"', text)
        self.assertIn("path) ROUNDS=${ROUNDS:-5} ;;", text)
        self.assertIn('parse.py --path "$tmp/bench.log" --rounds "$ROUNDS"', text)

    def test_auto_run_gets_the_one_run_verdict(self):
        text = self.read()
        self.assertIn('parse.py --verdict-one "$tmp/bench.log" --rounds "$ROUNDS"', text)
        self.assertIn("path/path|abba/Off|abba/Auto|gauge/Off", text)

    def test_each_tree_builds_into_its_own_target_dir(self):
        text = self.read()
        self.assertIn('CARGO_TARGET_DIR="$top/target/$w" cargo build --release --locked', text)
        self.assertIn("declare -A TREE=([A]=. [B]=.bench/main [A2]=.bench/a2)", text)

    def test_snapshots_bracket_every_bench_run_of_the_round(self):
        text = self.read()
        loop = text.index("for i in $(seq 0")
        start = text.index('snap start "$i"', loop)
        done = text.index('snap done "$i"', loop)
        for needle in ('"${BIN[$w]}"', '"${BIN[P]}"', '"${BIN[T]}"'):
            k = text.index(needle, loop)
            self.assertLess(start, k, needle)
            self.assertLess(k, done, needle)

    @unittest.skipUnless(BASH and shutil.which("git"), "cần bash và git")
    def test_prepare_rejects_a_bad_output_dir_before_touching_anything(self):
        # Mục 1 của Codex pathb9-r3: `out=$2` rỗng từng thành `/.bench/main` và `rm -rf /changes/WP-PATH-perf`. Chạy
        # prepare.sh THẬT trong một repo git tạm. Với thư mục ra sai, mọi lệnh ghi (mkdir, rm, tar, cp, sed) là bản giả
        # ghi lại lời gọi rồi trả lỗi: script phải thoát 2 TRƯỚC lời gọi đầu tiên (bản cũ gọi `mkdir -p /.bench/main`).
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = folder.name
        repo = os.path.join(root, "repo")
        os.makedirs(os.path.join(repo, "changes", "WP-PATH-perf"))
        with open(os.path.join(repo, "changes", "WP-PATH-perf", "kit.txt"), "w", encoding="utf-8", newline="\n") as f:
            f.write("kit\n")
        git = ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"]
        for args in (["init", "-q"], ["add", "."], ["commit", "-q", "-m", "init"]):
            subprocess.run(git + args, cwd=repo, check=True, capture_output=True, timeout=60)
        stub = os.path.join(root, "stub")
        os.mkdir(stub)
        for name in ("mkdir", "rm", "tar", "cp", "sed"):
            with open(os.path.join(stub, name), "w", encoding="utf-8", newline="\n") as f:
                f.write(f'#!/bin/sh\necho "{name} $*" >> "$STUB_LOG"\nexit 1\n')
            os.chmod(os.path.join(stub, name), 0o755)
        os.mkdir(os.path.join(root, "exists"))
        log = os.path.join(root, "calls.log")
        prepare = os.path.join(HERE, "prepare.sh").replace("\\", "/")

        def run(out, stubbed=True):
            script = ('p() { cygpath -u "$1" 2>/dev/null || printf "%s" "$1"; }\n'
                      'if [ -n "$STUBBED" ]; then export PATH="$(p "$STUB"):$PATH"; fi\n'
                      'export STUB_LOG="$(p "$LOG")"\n'
                      'out=$OUT_RAW; case $out in @*) out="$(p "$ROOT")/${out#@}" ;; esac\n'
                      'bash "$(p "$PREPARE")" abba "$out" HEAD HEAD\n')
            env = {**os.environ, "STUB": stub, "LOG": log, "ROOT": root, "PREPARE": prepare, "OUT_RAW": out,
                   "STUBBED": "1" if stubbed else ""}
            proc = subprocess.run([BASH, "-c", script], cwd=repo, capture_output=True, text=True, encoding="utf-8",
                                  timeout=60, env=env)
            calls = ""
            if os.path.exists(log):
                with open(log, encoding="utf-8") as f:
                    calls = f.read()
                os.remove(log)
            return proc.returncode, proc.stdout + proc.stderr, calls

        bad = {"rỗng": "", "tương đối": "rel/out", "chỉ /": "/", "trong repo": "@repo/sub",
               "trong repo qua ..": "@exists/../repo/sub2", "đã tồn tại": "@exists", "cha chưa có": "@no/such/out",
               "chính gốc repo": "@repo"}
        for label, out in bad.items():
            with self.subTest(out=label):
                code, text, calls = run(out)
                self.assertEqual(code, 2, text)
                self.assertEqual(calls, "", f"{label}: lệnh ghi đã chạy trước khi từ chối:\n{calls}")
        # Thư mục ra hợp lệ (tuyệt đối, ngoài repo, chưa có, cha có): dựng đủ bằng lệnh thật.
        code, text, calls = run("@exists/../tree", stubbed=False)
        self.assertEqual(code, 0, text)
        tree = os.path.join(root, "tree")
        with open(os.path.join(tree, ".bench", "config"), encoding="utf-8") as f:
            self.assertEqual(f.read(), "Off\n")
        self.assertTrue(os.path.isfile(os.path.join(tree, ".bench", "main", "changes", "WP-PATH-perf", "kit.txt")))
        self.assertTrue(os.path.isfile(os.path.join(tree, "changes", "WP-PATH-perf", "kit.txt")))
        # Dựng lần hai vào cùng chỗ: đã tồn tại ⇒ 2.
        code, text, calls = run("@tree")
        self.assertEqual((code, calls), (2, ""), text)

    def test_prepare_never_removes_anything(self):
        # b9 fix4 (mục chặn của Codex pathb9-r4): không còn lệnh xoá nào; kit của A bị loại ngay trong archive.
        text = self.read("prepare.sh")
        self.assertEqual(re.findall(r"(?m)^\s*[^#\n]*\b(?:rm|rmdir|unlink)\b.*$", text), [])
        self.assertIn('archive "$a" -- . ":(exclude)$kit" | tar -x -C "$out"', text)
        self.assertNotRegex(text, r'mkdir -p "\$out"(\s|$)')
        body = text[text.index("set -euo pipefail"):]
        self.assertLess(body.index('mkdir -- "$out"'), body.index("| tar -x"))
        # b9 fix6: mọi `git archive` qua hàm `archive` (không đổi xuống dòng theo cấu hình của máy).
        self.assertEqual(re.findall(r"(?m)^[^#\n]*\bgit archive\b.*$", text), [])
        self.assertEqual(len(re.findall(r"(?m)^\s*archive .*\| tar -x", text)), 5)

    def test_prepare_copies_the_probes_from_the_archived_tree(self):
        # Mục 8 của Codex pathb9-r1: probe phải là của `git archive $tools`, không của cây làm việc.
        text = self.read("prepare.sh")
        self.assertIn('cp "$out/changes/WP-PATH-perf/probe_tess.rs" "$out/$src/graphics/path/perf_probe.rs"', text)
        self.assertIn('cp "$out/changes/WP-PATH-perf/probe_frame.rs" "$out/$src/offscreen/perf_probe.rs"', text)
        self.assertNotRegex(text, r"(?m)^\s*cp changes/")

    def test_frame_report_takes_the_outer_round_and_counts_budget_errors(self):
        # Mục 4, 6 của pathb9-r1: số vòng ngoài vào ví dụ; lỗi `Budget` đếm riêng ở `miss` và `reject`. Chuỗi vì ví dụ
        # không có test (test = false); thứ tự thật được parser kiểm trên mỗi lượt đo (`check_order`).
        with open(os.path.join(HERE, "..", "..", "crates", "macon-engine", "examples", "frame_report.rs"),
                  encoding="utf-8") as f:
            text = f.read()
        self.assertIn('"--first-round" =>', text)
        self.assertIn('return Err("--first-round chỉ dùng cho chế độ path".into());', text)
        self.assertEqual(text.count("let round = args.first_round.unwrap_or(0) + local;"), 3)
        self.assertEqual(text.count("if matches!(e, Error::Budget(_)) {"), 2)
        self.assertEqual(text.count('("budget_errors", budget_errors.to_string()),'), 2)

    def test_probes_have_rust_tests_for_their_pure_parts(self):
        # Mục 4, 8, 9 của pathb9-r2: trung vị, các lần lặp cùng kết quả, giới hạn khung và phân loại kết quả của I-P9
        # là hàm thuần có test Rust `kit_*` (chạy trên cây path: `cargo test --lib perf_probe::kit_`).
        for name, fns in (("probe_tess.rs", ("median", "same_every_rep")),
                          ("probe_frame.rs", ("top_two", "ip9_next", "ip9_result"))):
            text = self.read(name)
            for fn in fns:
                self.assertRegex(text, rf"(?m)^fn {fn}\b", name)
                self.assertRegex(text, rf"(?m)^fn kit_\w+\(\) \{{\n(?:    .*\n)*?    .*\b{fn}\(", name)
            self.assertRegex(text, r"(?m)^\s*fn kit_\w+\(\)", name)
        self.assertNotIn("let _ = r.render", self.read("probe_frame.rs"))

    def test_probe_tess_times_only_the_call(self):
        # Mục 9 của pathb9-r1: khoảng đo chỉ gồm `tessellate` / `sweep_activity`; định dạng và huỷ kết quả nằm sau
        # `elapsed`. Chuỗi vì khoảng đo không quan sát được từ ngoài.
        text = self.read("probe_tess.rs")
        body = text[text.index("fn tess(c: &Case)"):text.index("fn acount(")]
        meter, start, call_, stop = (body.index("WorkMeter::unlimited()"), body.index("Instant::now()"),
                                     body.index("c.path.tessellate("), body.index("t.elapsed()"))
        self.assertLess(meter, start)
        self.assertLess(start, call_)
        self.assertLess(call_, stop)
        self.assertLess(stop, body.index("format!("))
        self.assertLess(stop, body.index("drop(result)"))
        self.assertIn("black_box(c.path.tessellate(", body)
        acount = text[text.index("fn acount("):]
        self.assertIn("black_box(prepared.sweep_activity(black_box(tolerance)))", acount)

    def test_kit_has_no_absolute_paths_or_addresses(self):
        for name in ("run.sh", "prepare.sh", "parse.py", "inputs.py", "probe_tess.rs", "probe_frame.rs"):
            text = self.read(name)
            self.assertNotRegex(text, r"\b\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\b", name)
            self.assertNotRegex(text, r"(/home/|/d/maconsw|[A-Z]:[\\/])", name)


@unittest.skipUnless(BASH and shutil.which("git") and shutil.which("tar"), "cần bash, git và tar")
class PrepareTreeTest(unittest.TestCase):
    """b9 fix4, mục chặn của Codex pathb9-r4: cây do `git archive` giải nén có thể chứa symlink (vd. `changes` trỏ ra
    ngoài). prepare.sh cũ `rm -rf "$out/changes/WP-PATH-perf"` đi xuyên symlink và xoá ngoài thư mục ra. Mỗi test dựng
    một repo git tạm, chạy prepare.sh THẬT, rồi khẳng định thư mục đánh dấu NGOÀI cây đo (có tệp canary) không đổi."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = folder.name
        self.repo = os.path.join(self.root, "repo")
        os.mkdir(self.repo)
        self.git("init", "-q")
        # Thư mục đánh dấu ngoài cây đo, có canary ở đúng chỗ mà bản cũ xoá hay ghi qua symlink.
        self.victim = os.path.join(self.root, "victim")
        for rel, text in (("canary.txt", "canary\n"), ("WP-PATH-perf/canary.txt", "canary kit\n"),
                          ("frame_report.rs", "    let r = R::new()\n        .with_profile_level(level);\n")):
            self.put(os.path.join(self.victim, rel), text)

    def git(self, *args):
        cmd = ["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false",
               "-c", "core.autocrlf=false", *args]
        return subprocess.run(cmd, cwd=self.repo, check=True, capture_output=True, text=True, timeout=60).stdout

    @staticmethod
    def put(path, text):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)

    def base_tree(self, kit="tools"):
        files = {"Cargo.toml": "[workspace]\n", "Cargo.lock": "# lock\n",
                 "crates/macon-engine/Cargo.toml": "[package]\n",
                 "crates/macon-engine/src/graphics/path.rs": "// path\n",
                 "crates/macon-engine/src/offscreen.rs": "// offscreen\n",
                 "crates/macon-engine/src/offscreen/gpu.rs": "// gpu\n",
                 "crates/macon-engine/examples/frame_report.rs":
                     "fn renderer() {\n    let r = R::new()\n        .with_profile_level(level);\n}\n",
                 "changes/WP-PATH-perf.md": "doc\n",
                 f"changes/WP-PATH-perf/{kit}.txt": f"{kit}\n",
                 "changes/WP-PATH-perf/probe_tess.rs": f"// tess {kit}\n",
                 "changes/WP-PATH-perf/probe_frame.rs": f"// frame {kit}\n"}
        for rel, text in files.items():
            self.put(os.path.join(self.repo, rel), text)

    def commit(self, msg):
        self.git("add", "-A")
        self.git("commit", "-q", "-m", msg)
        return self.git("rev-parse", "HEAD").strip()

    def symlink(self, rel, target):
        path = os.path.join(self.repo, rel)
        if os.path.isdir(path) and not os.path.islink(path):
            shutil.rmtree(path)
        elif os.path.lexists(path):
            os.remove(path)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        os.symlink(target, path)

    def unlink(self, rel):
        path = os.path.join(self.repo, rel)
        if os.path.islink(path) or os.path.isfile(path):
            os.remove(path)

    def prepare(self, *args, env=None):
        script = ('p() { cygpath -u "$1" 2>/dev/null || printf "%s" "$1"; }\n'
                  'bash "$(p "$PREPARE")" "$KIND" "$(p "$OUT")" "$@"\n')
        env = {**os.environ, **(env or {}), "PREPARE": os.path.join(HERE, "prepare.sh"), "KIND": args[0],
               "OUT": os.path.join(self.root, "out")}
        proc = subprocess.run([BASH, "-c", script, "prepare", *args[1:]], cwd=self.repo, capture_output=True,
                              text=True, encoding="utf-8", timeout=120, env=env)
        return proc.returncode, proc.stdout + proc.stderr

    @staticmethod
    def snapshot(top):
        seen = {}
        for d, dirs, files in os.walk(top):
            for name in dirs + files:
                path = os.path.join(d, name)
                rel = os.path.relpath(path, top)
                if os.path.islink(path):
                    seen[rel] = "-> " + os.readlink(path)
                elif os.path.isfile(path):
                    with open(path, encoding="utf-8") as f:
                        seen[rel] = f.read()
                else:
                    seen[rel] = "<dir>"
        return seen

    def assert_refused_and_victim_intact(self, code, text, before):
        self.assertEqual(self.snapshot(self.victim), before, text)
        self.assertEqual(code, 2, text)
        self.assertIn("symlink", text)

    def read_out(self, rel):
        with open(os.path.join(self.root, "out", rel), encoding="utf-8") as f:
            return f.read()

    def test_builds_every_kind_with_the_kit_of_head_and_no_kit_of_a(self):
        # Dựng thật cả ba chế độ: gốc có kit của HEAD, không còn tệp kit nào chỉ có ở A; `.bench/main` và `.bench/a2`
        # nguyên archive của B và A; tài liệu `changes/WP-PATH-perf.md` của A không bị loại theo kit.
        self.base_tree("b_only")
        b = self.commit("B")
        self.unlink("changes/WP-PATH-perf/b_only.txt")
        self.base_tree("a_only")
        a = self.commit("A")
        self.unlink("changes/WP-PATH-perf/a_only.txt")
        self.base_tree("tools")
        self.commit("tools")
        out = os.path.join(self.root, "out")
        for kind in ("abba", "auto"):
            with self.subTest(kind=kind):
                code, text = self.prepare(kind, a, b)
                self.assertEqual(code, 0, text)
                kit = sorted(os.listdir(os.path.join(out, "changes", "WP-PATH-perf")))
                self.assertEqual(kit, ["probe_frame.rs", "probe_tess.rs", "tools.txt"])
                self.assertEqual(self.read_out("changes/WP-PATH-perf.md"), "doc\n")
                self.assertTrue(os.path.isfile(os.path.join(out, ".bench", "main", "changes", "WP-PATH-perf",
                                                            "b_only.txt")))
                self.assertTrue(os.path.isfile(os.path.join(out, ".bench", "a2", "changes", "WP-PATH-perf",
                                                            "a_only.txt")))
                self.assertEqual(self.read_out(".bench/config"), "Auto\n" if kind == "auto" else "Off\n")
                patched = "with_msaa(macon_engine::graphics::msaa::Msaa::Auto);"
                for rel in ("crates/macon-engine/examples/frame_report.rs",
                            ".bench/a2/crates/macon-engine/examples/frame_report.rs"):
                    self.assertEqual(self.read_out(rel).count(patched), 1 if kind == "auto" else 0, rel)
                self.assertNotIn(patched, self.read_out(".bench/main/crates/macon-engine/examples/frame_report.rs"))
                shutil.rmtree(out)
        code, text = self.prepare("path", "HEAD")
        self.assertEqual(code, 0, text)
        self.assertEqual(self.read_out("crates/macon-engine/src/graphics/path/perf_probe.rs"), "// tess tools\n")
        self.assertEqual(self.read_out("crates/macon-engine/src/offscreen/perf_probe.rs"), "// frame tools\n")
        self.assertTrue(self.read_out("crates/macon-engine/src/offscreen.rs").endswith("mod perf_probe;\n"))
        self.assertEqual(self.read_out(".bench/config"), "path\n")

    # Cấu hình git của máy dev Windows (QC pathb9-fix5, mục 1), đặt qua môi trường cho mọi lệnh git của prepare.sh.
    AUTOCRLF = {"GIT_CONFIG_COUNT": "1", "GIT_CONFIG_KEY_0": "core.autocrlf", "GIT_CONFIG_VALUE_0": "true"}

    def test_kit_keeps_lf_on_a_machine_that_converts_line_endings(self):
        # b9 fix6, mục 1 của QC pathb9-fix5: `git archive "$tools:$kit"` không mang `.gitattributes` của gốc; với
        # `core.autocrlf=true` kit ra CRLF và run.sh lỗi cú pháp trên home1. Repo tạm có `.gitattributes` như repo thật.
        self.base_tree("tools")
        self.put(os.path.join(self.repo, ".gitattributes"), "* text=auto eol=lf\n")
        self.put(os.path.join(self.repo, "changes", "WP-PATH-perf", "run.sh"), "#!/usr/bin/env bash\necho a\necho b\n")
        self.commit("tools")
        # Phép thử có nghĩa: dưới cấu hình này, archive thư mục con của kit ra CR (đúng điều kiện của lỗi).
        raw = subprocess.run(["git", "archive", "HEAD:changes/WP-PATH-perf", "run.sh"], cwd=self.repo, check=True,
                             capture_output=True, timeout=60, env={**os.environ, **self.AUTOCRLF}).stdout
        self.assertIn(b"\r", raw)
        out = os.path.join(self.root, "out")
        for kind, args in (("abba", ("HEAD", "HEAD")), ("auto", ("HEAD", "HEAD")), ("path", ("HEAD",))):
            with self.subTest(kind=kind):
                code, text = self.prepare(kind, *args, env=self.AUTOCRLF)
                self.assertEqual(code, 0, text)
                kit = os.path.join(out, "changes", "WP-PATH-perf")
                names = sorted(os.listdir(kit))
                self.assertIn("run.sh", names)
                for name in names:
                    with open(os.path.join(kit, name), "rb") as f:
                        self.assertNotIn(b"\r", f.read(), f"{kind}: {name}")
                shutil.rmtree(out)

    @unittest.skipIf(os.name == "nt", "symlink trong git archive cần hệ POSIX")
    def test_changes_symlink_in_a_is_refused_and_not_followed(self):
        # Đúng ca của Codex: ở A, `changes` là symlink tới thư mục ngoài cây đo. Bản cũ xoá victim/WP-PATH-perf.
        self.base_tree()
        b = self.commit("B")
        self.symlink("changes", self.victim)
        a = self.commit("A")
        self.unlink("changes")
        self.base_tree()
        self.commit("tools")
        before = self.snapshot(self.victim)
        code, text = self.prepare("abba", a, b)
        self.assert_refused_and_victim_intact(code, text, before)

    @unittest.skipIf(os.name == "nt", "symlink trong git archive cần hệ POSIX")
    def test_kit_symlink_in_a_is_excluded_and_not_followed(self):
        # Ở A, chính `changes/WP-PATH-perf` là symlink: bị loại ngay trong archive, kit của HEAD vào thư mục thật.
        self.base_tree()
        b = self.commit("B")
        self.symlink("changes/WP-PATH-perf", os.path.join(self.victim, "WP-PATH-perf"))
        a = self.commit("A")
        self.unlink("changes/WP-PATH-perf")
        self.base_tree()
        self.commit("tools")
        before = self.snapshot(self.victim)
        code, text = self.prepare("abba", a, b)
        self.assertEqual(self.snapshot(self.victim), before, text)
        self.assertEqual(code, 0, text)
        kit = os.path.join(self.root, "out", "changes", "WP-PATH-perf")
        self.assertFalse(os.path.islink(kit))
        self.assertEqual(sorted(os.listdir(kit)), ["probe_frame.rs", "probe_tess.rs", "tools.txt"])

    @unittest.skipIf(os.name == "nt", "symlink trong git archive cần hệ POSIX")
    def test_examples_symlink_in_a_is_refused_before_the_auto_patch(self):
        # `sed -i` của chế độ auto không được sửa frame_report.rs ngoài cây qua thư mục `examples` là symlink.
        self.base_tree()
        b = self.commit("B")
        self.symlink("crates/macon-engine/examples", self.victim)
        a = self.commit("A")
        self.unlink("crates/macon-engine/examples")
        self.base_tree()
        self.commit("tools")
        before = self.snapshot(self.victim)
        code, text = self.prepare("auto", a, b)
        self.assert_refused_and_victim_intact(code, text, before)

    @unittest.skipIf(os.name == "nt", "symlink trong git archive cần hệ POSIX")
    def test_bench_symlink_in_a_is_refused(self):
        # `.bench` của A là symlink: không được giải nén B vào đó hay ghi `.bench/commits` ra ngoài.
        self.base_tree()
        b = self.commit("B")
        self.symlink(".bench", self.victim)
        a = self.commit("A")
        self.unlink(".bench")
        self.base_tree()
        self.commit("tools")
        before = self.snapshot(self.victim)
        code, text = self.prepare("abba", a, b)
        self.assert_refused_and_victim_intact(code, text, before)

    @unittest.skipIf(os.name == "nt", "symlink trong git archive cần hệ POSIX")
    def test_path_tree_symlink_is_refused_before_copying_the_probes(self):
        # Chế độ path: `src/offscreen` của HEAD là symlink; bản cũ chép probe vào victim/perf_probe.rs.
        self.base_tree()
        self.symlink("crates/macon-engine/src/offscreen", self.victim)
        self.commit("tools")
        before = self.snapshot(self.victim)
        code, text = self.prepare("path", "HEAD")
        self.assert_refused_and_victim_intact(code, text, before)


if __name__ == "__main__":
    unittest.main()
