"""Test của parse.py của kit WP-PATH b9 với dữ liệu giả. Phần ABBA, `tải_ngoài` và phép kiểm thước đo chép nguyên từ
changes/WP-MSAA-perf (test giữ nguyên để chắc phần chép không gãy); phần mới: kết luận một lượt (`--verdict-one`,
lượt `Auto`), chế độ `path` (mọi hàng đăng ký, mỗi kết luận có ca tính tay, số tất định lệch, lỗi dữ liệu), hai lượt
`path` (`--path-verdict`) và các dòng lệnh then chốt của run.sh.

Chạy từ gốc repo: python -m unittest discover -s changes/WP-PATH-perf -p "test_*.py"
"""

import contextlib
import io
import os
import re
import shutil
import subprocess
import tempfile
import unittest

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


def run_block(label, factor):
    """Đầu ra rút gọn của `frame_report overhead` rồi `viewports`; MỌI số đo = giá trị gốc × `factor`, nên chênh
    A/B của mọi số đo là fA / fB − 1."""
    lines = ["## overhead: lưới 60x200 (12000 ô), 60 khung x 2 vòng mỗi mức, adapter giả", "",
             "| mức | render p50 ms | p95 ms | p99 ms | n | p50 so với Off | trung bình ms | trung bình so với Off |",
             "|---|---:|---:|---:|---:|---:|---:|---:|"]
    for k, level in enumerate(parse.LEVELS):
        lines.append(f"| {level} | {(30 + k) * factor:.6f} | 41.0 | 45.0 | 120 | +0.00 % | 35.0 | +0.00 % |")
    lines.append("")
    for level in parse.LEVELS:
        text = OFF_FRAME if level == "Off" else FRAME
        lines += [f"### FrameReport mức {level} (khung cuối: {text})", "",
                  "| pha | n | p50 ms | p95 ms | p99 ms | max ms |", "|---|---:|---:|---:|---:|---:|"]
        timed = level in ("Timings", "GpuTimings")
        lines.append(f"| encode | 120 | {3.5 * factor:.6f} | 3.6 | 3.7 | 3.8 |" if timed
                     else "| encode | 0 | — | — | — | — |")
        lines.append("")
    lines += ["## viewports: cảnh UI 1280x720 (400 hình) cộng M viewport, mức Timings, adapter giả", "",
              "| viewports | render p50 ms | p95 ms | p99 ms | n | encode p50 ms | encode p95 ms | encode p99 ms | n |",
              "|---|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for m in parse.VIEWPORTS:
        lines.append(f"| M={m} | {(8 + m) * factor:.6f} | {(10 + m) * factor:.6f} | 20.0 | 120 | "
                     f"{(1 + m / 10) * factor:.6f} | 1.2 | 1.3 | 120 |")
    lines.append("")
    for m in parse.VIEWPORTS:
        lines.append(f"### viewports M={m} (khung cuối: {VP_FRAME[m]})")
    lines += ["", "## viewports, mức GpuTimings: 200 khung đo sau 5 khung khởi động mỗi cảnh", "",
              "| viewports | pass | GPU p50 ms | GPU p95 ms | GPU p99 ms | n | CPU p50 ms | CPU p95 ms | CPU p99 ms | n |",
              "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for m in parse.VIEWPORTS:
        lines.append(f"| M={m} | {1 + m} | 9.0 | 9.5 | 9.9 | 200 | 1.0 | 1.1 | 1.2 | 200 |")
    return lines


def snap_lines(i, external, loadavg=0.5, seconds=100.0, bench_cores=4.0):
    """Hai dòng ảnh chụp của vòng `i` cho `tải_ngoài` = `external` (lõi): Δbusy = (external + bench) · Δt,
    Δcây = bench · Δt, tính bằng tick (CLK_TCK = 100). Bộ đếm cộng dồn theo vòng."""
    t0 = 1000.0 + i * 1000.0
    busy0, tree0, idle0 = 10_000 + i * 1_000_000, 500 + i * 500_000, 50_000 + i * 2_000_000
    dbusy = round((external + bench_cores) * seconds * CLK)
    dtree = round(bench_cores * seconds * CLK)
    return (f"== round {i} start, loadavg {loadavg:.2f} 0.10 0.10 2/900 99, uptime {t0:.2f} 1.00, "
            f"cpu {busy0} 0 0 {idle0} 0 0 0 0, tree 3 2 {tree0} 0",
            f"== round {i} done, loadavg {loadavg:.2f} 0.10 0.10 2/900 99, uptime {t0 + seconds:.2f} 1.00, "
            f"cpu {busy0 + dbusy} 0 0 {idle0 + 12_345} 0 0 0 0, tree 3 2 {tree0 + dtree} 0")


def log_lines(rounds=24, factor=None, external=None, loadavg=None, spinners=None, clk=True):
    """Log giả của run.sh. `factor(vòng, nhãn, lần)` (mặc định 1), `external(vòng)` (mặc định 0,1), `loadavg(vòng)`
    (mặc định 0,5), `spinners(vòng)` (chỉ log gauge)."""
    factor = factor or (lambda i, w, n: 1.0)
    external = external or (lambda i: 0.1)
    loadavg = loadavg or (lambda i: 0.5)
    lines = ["== MODE giả"] + ([f"CLK_TCK {CLK}"] if clk else [])
    for i in range(rounds):
        seq = parse.schedule(i)
        count = {"A": 0, "B": 0, "A2": 0}
        if spinners:
            lines.append(f"== round {i} spinners {spinners(i)}")
        start, done = snap_lines(i, external(i), loadavg(i))
        lines.append(start)
        for w in seq:
            count[w] += 1
            lines.append(f"=== round {i} run {w} {count[w]} order {','.join(seq)}")
            lines += run_block(w, factor(i, w, count[w]))
        lines.append(done)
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
        with open(os.path.join(HERE, "..", "WP-RT1-perf", "parse.py"), encoding="utf-8") as f:
            rt1 = f.read().splitlines()
        self.assertEqual(rt1[43:45], ["NOISE = 0.03", "LOAD = 1.0"])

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
        p2 = write(self.folder, "l2.log", log_lines(24, **run2))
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
        lines = log_lines(24, factor=pattern(1.0, 1.0))
        label = None
        for k, line in enumerate(lines):
            h = parse.HEAD.match(line)
            if h:
                label = h.group(2)
            m = re.match(r"^(\| M=15 \| )(\S+)( \|.*\| 20\.0 \|.*)$", line)
            if m and label in ("A", "A2"):
                lines[k] = f"{m.group(1)}{float(m.group(2)) * 1.02:.6f}{m.group(3)}"
        p1 = write(self.folder, "l1.log", lines)
        p2 = write(self.folder, "l2.log", lines)
        code, text, err = call(["--verdict", p1, p2, "--rounds", "24"])
        self.assertEqual(code, 0, text + err)
        keys = dict(re.findall(r"^VERDICT_KEY (\S+)=(.+)$", text, re.M))
        self.assertEqual(keys.pop("vp:render:M15"), parse.FAIL)
        self.assertEqual(set(keys.values()), {parse.PASS})
        self.assertIn(f"VERDICT={parse.FAIL}", text)
        self.assertIn("| vp:render:M15 | 24 | +3.02 | 24 | -1.00..+1.00 |", text)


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
        path = write(self.folder, "gauge.log", log_lines(6, spinners=lambda i: self.K[i]))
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
        lines[k] = re.sub(r"uptime \S+", "uptime 2000.00", lines[k])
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
        broken = write(self.folder, "broken.log", log_lines(2, clk=False))
        code, out, err = call(["--verdict", good, broken, "--rounds", "2"])
        self.assertEqual(code, 2)
        self.assertNotIn("# Lượt 1", out)
        self.assertIn("thiếu dòng CLK_TCK", err)

    def test_bad_arguments(self):
        good = write(self.folder, "good.log", log_lines(2))
        for args in ([good], [good, "--rounds", "0"], ["--verdict", good, "--rounds", "2"],
                     ["--gauge", "--rounds", "2"], [good, good, "--rounds", "2"]):
            code, _, _ = call(args)
            self.assertEqual(code, 2, args)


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
        path = write(self.folder, "auto.log", log_lines(24, **run))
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
        path = write(self.folder, "auto.log", log_lines(2, clk=False))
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
TESS_SEGMENTS = {"1k": 1_000, "10k": 10_000, "100k": 100_000}


def hit_bytes(scene):
    v, i, p = HIT_VIP[scene]
    return 12 * v + 4 * i + 32 * p


class PathLog:
    """Log giả của `MODE=path bash run.sh`. Mặc định mọi hàng ĐẠT; mọi số là hàm của vòng để test đổi từng chỗ.

    - `hit_ns(vòng, cảnh)`: ns/đỉnh thêm vào `encode_ns` (mặc định H1 50, H2 30, H3 20);
    - `miss_ns(vòng, ca)`: ns/đoạn thêm vào `encode_ns` của khối miss (mặc định 150);
    - `ratio(vòng, ca)`: ns/u của probe (mặc định 0,5; units = 1000 · số đoạn);
    - `acount_ns(vòng, ca)`: ns/bước (mặc định 60);
    - `external(vòng)`: tải_ngoài (mặc định 0,1);
    - `bsum`, `ip9sum`: ghi đè trường theo (kịch bản, vòng).
    """

    def __init__(self, rounds=5, **kw):
        self.rounds = rounds
        self.hit_ns = kw.get("hit_ns", lambda r, s: {"H1": 50, "H2": 30, "H3": 20}[s])
        self.miss_ns = kw.get("miss_ns", lambda r, c: 150)
        self.ratio = kw.get("ratio", lambda r, c: 0.5)
        self.acount_ns = kw.get("acount_ns", lambda r, c: 60)
        self.external = kw.get("external", lambda r: 0.1)
        self.bsum = kw.get("bsum", lambda name, r: {})
        self.ip9sum = kw.get("ip9sum", lambda name, r: {})
        self.hitv = kw.get("hitv", lambda scene, r: {})

    @staticmethod
    def kv(head, fields):
        return head + " " + " ".join(f"{k}={v}" for k, v in fields.items())

    def frame_report(self, r):
        out = ["## path (WP-PATH b9): 60 khung x 1 vòng, mức Timings, đích 1280x720 dp, adapter giả", ""]
        out.append(self.kv("PATHM hit", {"scene": "base", "round": 0, "paths": 0, "verts": 0, "frames": 60,
                                         "encode_p50_ns": BASE_ENCODE, "upload_p50_ns": BASE_UPLOAD,
                                         "render_p50_ns": 5_000_000, "instance_bytes": BASE_BYTES,
                                         "bytes_uploaded": BASE_BYTES, "buffers": 2, "batches": 1, "passes": 1,
                                         "dropped": 0}))
        for scene, (v, _, p) in HIT_VIP.items():
            enc = BASE_ENCODE + self.hit_ns(r, scene) * v
            out.append(self.kv("PATHM hit", {
                "scene": scene, "round": 0, "paths": p, "verts": "-" if scene == "H3" else v, "frames": 60,
                "encode_p50_ns": enc, "upload_p50_ns": BASE_UPLOAD + 1_000_000, "render_p50_ns": 5_000_000 + 2 * v,
                "instance_bytes": BASE_BYTES + hit_bytes(scene), "bytes_uploaded": BASE_BYTES + hit_bytes(scene),
                "buffers": 4, "batches": 2, "passes": 1, "dropped": 0}))
        for case, lines in parse.MISS_CASES.items():
            rejected = case == "stroke100k"
            for kind in ("miss", "hit"):
                hit_enc = 100_000
                enc = "-" if rejected else hit_enc + (self.miss_ns(r, case) * lines if kind == "miss" else 0)
                out.append(self.kv("PATHM miss", {
                    "case": case, "kind": kind, "round": 0, "lines": lines, "segments": lines + 1, "frames": 60,
                    "encode_p50_ns": enc, "render_p50_ns": 300_000 + (200 * lines if kind == "miss" else 0),
                    "errors": 60 if rejected else 0, "dropped": 0, "instance_bytes": 0 if rejected else 32}))
        out.append(self.kv("PATHM reject", {"scenario": "B4", "round": 0, "paths": 10, "frames": 60,
                                            "encode_p50_ns": 2_000_000, "render_p50_ns": 3_000_000, "errors": 60,
                                            "dropped": 600}))
        for name in parse.HEADLESS_BURSTS:
            paths = parse.BURSTS[name]
            for burst in (0, 1):
                for f in range(1, 4):
                    out.append(self.kv("PATHM bframe", {
                        "scenario": name, "scale": 1, "burst": burst, "frame": f, "frame_ns": 9_000_000 + f,
                        "encode_ns": 4_000_000, "upload_ns": 1_000_000, "deferred": 0 if f == 3 else 40,
                        "dropped": 0, "instance_bytes": 1000, "outcome": "Presented"}))
            for burst in (0, 1):
                fields = {"scenario": name, "burst": burst, "paths": paths, "frames": 3, "app_requested": 0}
                fields.update(self.bsum(name, r) if burst == 1 else {})
                out.append(self.kv("PATHM bsum", fields))
        out.append("PATHM done")
        return out

    def probe(self, r):
        out = ["", "running 2 tests", ""]
        for case in parse.TESS_CASES:
            segs = TESS_SEGMENTS[case.split("-")[2]]
            units = 1000 * segs
            rejected = case.startswith("poly-miter-100k") or case.startswith("poly-round-100k")
            ns = round(self.ratio(r, case) * units)
            out.append(self.kv("PROBE tess", {
                "case": case, "segments": segs, "scale": case[-1], "tol": 0.05,
                "result": "err" if rejected else "ok", "verts": "-" if rejected else 3 * segs,
                "indices": "-" if rejected else 6 * segs, "reps": 5, "ns_median": ns, "ns_max": ns + 10,
                "units": units, "u_full": "-" if rejected else units}))
        for case in parse.ACOUNT_CASES:
            out.append(self.kv("PROBE acount", {
                "case": case, "result": "ok", "steps": 10_000, "activity": 5, "reps": 5,
                "ns_median": 600_000, "ns_per_step": f"{self.acount_ns(r, case):.2f}", "weight": 170}))
        out.append("PROBE end tess")
        for scene, (v, i, p) in HIT_VIP.items():
            fields = {"scene": scene, "paths": p, "verts": v, "indices": i, "hits": p, "misses": 0,
                      "bytes": hit_bytes(scene), "instance_bytes": hit_bytes(scene),
                      "closed_verts": "-" if scene == "H3" else v}
            fields.update(self.hitv(scene, r))
            out.append(self.kv("PROBE hitv", fields))
        for name, paths in parse.BURSTS.items():
            out.append(self.kv("PROBE ip9", {"scenario": name, "frame": 1, "units": 4_100_000,
                                             "bound": 5_000_000, "deferred": 40, "misses": 60, "hits": 0}))
            fields = {"scenario": name, "paths": paths, "frames": 3, "max_units": 4_100_000, "bound": 5_000_000,
                      "over": 0, "sum_caps": 40_000_000}
            fields.update(self.ip9sum(name, r))
            out.append(self.kv("PROBE ip9sum", fields))
        out += ["PROBE end frame", "test offscreen::perf_probe::perf_probe_frame ... ok"]
        return out

    def lines(self):
        out = ["== MODE path, config path", f"CLK_TCK {CLK}"]
        for r in range(self.rounds):
            start, done = snap_lines(r, self.external(r))
            out.append(start)
            out.append(f"=== round {r} path frame_report")
            out += self.frame_report(r)
            out.append(f"=== round {r} path probe")
            out += self.probe(r)
            out.append(done)
        return out


def path_call(folder, lines, rounds=5, name="path.log"):
    p = write(folder, name, lines)
    return call(["--path", p, "--rounds", str(rounds)])


def path_verdicts(out):
    return dict(re.findall(r"^PATH_VERDICT_KEY (\S+)=(.+)$", out, re.M))


class PathPureTest(unittest.TestCase):
    def test_limit_verdict_by_hand(self):
        lim = 100.0
        self.assertEqual(parse.limit_verdict({"a": [50, 60, 99], "b": [100]}, lim, True), parse.PASS)
        # trung vị 110 > 100 và nhỏ nhất 101 > 100 ⇒ KHÔNG ĐẠT dù khoá khác đạt.
        self.assertEqual(parse.limit_verdict({"a": [50], "b": [101, 110, 120]}, lim, True), parse.FAIL)
        # trung vị 110 > 100 nhưng nhỏ nhất 90 ≤ 100 ⇒ chưa đủ.
        self.assertEqual(parse.limit_verdict({"a": [90, 110, 120]}, lim, True), parse.INSUFFICIENT)
        # trung vị 100 (biên được nhận) ⇒ đạt.
        self.assertEqual(parse.limit_verdict({"a": [90, 100, 130]}, lim, True), parse.PASS)
        self.assertEqual(parse.limit_verdict({"a": [50]}, lim, False), parse.INSUFFICIENT)
        self.assertEqual(parse.limit_verdict({"a": []}, lim, True), parse.INSUFFICIENT)
        self.assertEqual(parse.limit_verdict({}, lim, True), parse.INSUFFICIENT)

    def test_combine(self):
        self.assertEqual(parse.combine(parse.PASS, parse.PASS), parse.PASS)
        self.assertEqual(parse.combine(parse.FAIL, parse.FAIL), parse.FAIL)
        self.assertEqual(parse.combine(parse.PASS, parse.FAIL), parse.INSUFFICIENT)
        self.assertEqual(parse.combine(parse.INSUFFICIENT, parse.INSUFFICIENT), parse.INSUFFICIENT)
        self.assertEqual(parse.combine(parse.PASS, parse.INSUFFICIENT), parse.INSUFFICIENT)

    def test_registered_limits(self):
        self.assertEqual((parse.HIT_LIMIT_NS, parse.MISS_LIMIT_NS, parse.RATIO_LIMIT, parse.ACTIVITY_COUNT,
                          parse.MIN_CLEAN_PATH, parse.FRAME_UNITS), (100.0, 2000.0, 1.0, 170, 3, 4_000_000))
        self.assertEqual(len(parse.TESS_CASES), 30)
        self.assertEqual(len(parse.ACOUNT_CASES), 13)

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


class PathReportTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def run_log(self, log, rounds=5, code=0):
        c, out, err = path_call(self.folder, log.lines(), rounds)
        self.assertEqual(c, code, out + err)
        return path_verdicts(out), out

    def test_default_log_passes_every_row(self):
        v, out = self.run_log(PathLog())
        self.assertEqual(v, {row: parse.PASS for row in parse.PATH_ROWS})
        self.assertIn("Vòng sạch (tải_ngoài < 1.0): 5/5", out)
        self.assertIn("PATH_DETERMINISTIC_SAME=1", out)
        # H1: Δencode = 50 · 6400 ns ⇒ 50 ns/đỉnh; Δupload = 1000 µs; Δbyte = 154400 = 12V + 4I + 32P.
        self.assertIn("| H1 | 100 | 6400 | 18600 | 154400 | 154400 | 6400 | có | 50.00 [50.00..50.00] |", out)
        # H3: V chỉ có từ probe (frame_report in `-`), không có V đóng.
        self.assertIn("| H3 | 1 | 40000 | 120000 | 960032 | 960032 | - | có | 20.00 [20.00..20.00] |", out)
        # Ca 100k bị từ chối: không vào kết luận; ca khác 150 ns/đoạn; probe 0,5 · 1000 = 500 ns/đoạn.
        self.assertIn("| stroke100k | 99999 | có (U_PATH, D-2) | — |", out)
        self.assertIn("| stroke1k | 1000 | không | 150.0 [150.0..150.0] | 200.0 [200.0..200.0] | "
                      "500.0 [500.0..500.0] |", out)
        self.assertIn("| poly-fill-1k-s1 | 1000 | ok | 1000000 | 1000000 | 500000 [500000..500000] | "
                      "0.500 [0.500..0.500] | 0.500 |", out)
        self.assertIn("| ring-1000-s1 | 10000 | 5 | 60.0 [60.0..60.0] |", out)
        self.assertIn("| B1 | 100 | 3 | 0 | 80 | 0 | 9.00 [9.00..9.00] |", out)
        self.assertIn("| B4 | 10 | — (phần `reject`) | — | — | — | — | — | — | 3 | 4100000 | 5000000 | 0 |", out)
        self.assertIn("`reject` (B4, offscreen, mỗi khung 10 path mới): 60 khung, khung lỗi 60, path bị bỏ 600, mọi path "
                      "bị bỏ ở mọi khung: có; p50 `encode_ns` ms 2.000 [2.000..2.000]; p50 `render` ms "
                      "3.000 [3.000..3.000].", out)

    def test_headless_bursts_skip_the_rejected_scenario(self):
        self.assertEqual(parse.HEADLESS_BURSTS, ["B1", "B2", "B3"])
        self.assertEqual(parse.REJECT, "B4")
        # B4 không có dòng bsum: ip11 chỉ xét B1..B3, kể cả khi B4 có 10 path và 1 khung nào đó.
        v, _ = self.run_log(PathLog())
        self.assertEqual(v["ip11_frames"], parse.PASS)

    def test_hit_above_the_limit_in_every_round_fails(self):
        v, out = self.run_log(PathLog(hit_ns=lambda r, s: 150 if s == "H2" else 50))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.FAIL)

    def test_hit_with_a_median_above_but_a_minimum_below_is_insufficient(self):
        # H1: 110, 110, 110, 90, 90 ⇒ trung vị 110 > 100, nhỏ nhất 90.
        v, _ = self.run_log(PathLog(hit_ns=lambda r, s: (110 if r < 3 else 90) if s == "H1" else 50))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)

    def test_hit_bytes_that_do_not_match_the_probe_are_insufficient(self):
        # Probe đếm thêm một đỉnh ở H2 ⇒ 12V + 4I + 32P khác Δbyte của frame_report ⇒ không biết V chắc chắn.
        v, out = self.run_log(PathLog(hitv=lambda s, r: {"bytes": hit_bytes("H2") + 12} if s == "H2" else {}))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)
        self.assertIn("| KHÔNG |", out)

    def test_miss_fail_needs_the_direct_probe_too(self):
        # Δencode 2500 ns/đoạn > 2000, probe 0,5 ns/u ⇒ 500 ns/đoạn ⇒ chưa đủ (Δencode gồm việc ngoài tessellate).
        v, _ = self.run_log(PathLog(miss_ns=lambda r, c: 2500))
        self.assertEqual(v["miss_stroke_per_segment"], parse.INSUFFICIENT)
        # Probe cũng 2,5 ns/u · 1000 u/đoạn = 2500 ns/đoạn ⇒ KHÔNG ĐẠT.
        v, _ = self.run_log(PathLog(miss_ns=lambda r, c: 2500, ratio=lambda r, c: 2.5))
        self.assertEqual(v["miss_stroke_per_segment"], parse.FAIL)
        self.assertEqual(v["ns_le_u"], parse.FAIL)

    def test_rejected_case_does_not_decide_the_miss_row(self):
        # Ca 100k bị từ chối: số của nó (dù lớn) không vào kết luận.
        v, _ = self.run_log(PathLog(miss_ns=lambda r, c: 5000 if c == "stroke100k" else 150))
        self.assertEqual(v["miss_stroke_per_segment"], parse.PASS)

    def test_one_case_above_one_ns_per_unit_fails(self):
        v, out = self.run_log(PathLog(ratio=lambda r, c: 1.2 if c == "bez-round-10k-s2" else 0.5))
        self.assertEqual(v["ns_le_u"], parse.FAIL)
        self.assertIn("| bez-round-10k-s2 | 10000 | ok | 10000000 | 10000000 | 12000000 [12000000..12000000] | "
                      "1.200 [1.200..1.200] |", out)

    def test_activity_count_above_the_weight_fails(self):
        v, _ = self.run_log(PathLog(acount_ns=lambda r, c: 180 if c == "ring-99999-s1" else 60))
        self.assertEqual(v["acount"], parse.FAIL)

    def test_ip9_over_the_bound_fails(self):
        v, _ = self.run_log(PathLog(ip9sum=lambda name, r: {"over": 1} if name == "B3" else {}))
        self.assertEqual(v["ip9"], parse.FAIL)

    def test_ip11_more_frames_than_paths_fails(self):
        v, _ = self.run_log(PathLog(bsum=lambda name, r: {"frames": 101} if name == "B3" else {}))
        self.assertEqual(v["ip11_frames"], parse.FAIL)
        v, _ = self.run_log(PathLog(bsum=lambda name, r: {"frames": 100} if name == "B3" else {}))
        self.assertEqual(v["ip11_frames"], parse.PASS)

    def test_ip11_app_requested_frames_fail(self):
        v, _ = self.run_log(PathLog(bsum=lambda name, r: {"app_requested": 1} if name == "B1" else {}))
        self.assertEqual(v["ip11_frames"], parse.FAIL)

    def test_deterministic_mismatch_returns_one_and_names_the_value(self):
        v, out = self.run_log(PathLog(hitv=lambda s, r: {"verts": 6401} if s == "H1" and r == 2 else {}), code=1)
        self.assertIn("PATH_DETERMINISTIC_SAME=0", out)
        self.assertIn("PATH_DETERMINISTIC_DIFF hitv H1 verts", out)
        self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)

    def test_ip9_and_ip11_mismatch_is_insufficient_not_fail(self):
        v, out = self.run_log(PathLog(ip9sum=lambda name, r: {"over": r % 2} if name == "B2" else {},
                                      bsum=lambda name, r: {"frames": 3 + r % 2} if name == "B2" else {}), code=1)
        self.assertEqual(v["ip9"], parse.INSUFFICIENT)
        self.assertEqual(v["ip11_frames"], parse.INSUFFICIENT)
        # Một kịch bản khác vượt rõ ràng ⇒ KHÔNG ĐẠT vẫn thắng.
        v, _ = self.run_log(PathLog(ip9sum=lambda name, r: {"over": r % 2} if name == "B2" else
                                    ({"over": 2} if name == "B1" else {})), code=1)
        self.assertEqual(v["ip9"], parse.FAIL)

    def test_loaded_rounds_leave_too_few_clean_rounds(self):
        # Vòng 0..2 tải_ngoài 1,5 ⇒ 2 vòng sạch < 3 ⇒ mọi hàng thời gian chưa đủ, hàng tất định vẫn kết luận.
        v, out = self.run_log(PathLog(external=lambda r: 1.5 if r < 3 else 0.1))
        self.assertIn("Vòng sạch (tải_ngoài < 1.0): 2/5 — ít hơn 3", out)
        for row in ("hit_cpu_per_vertex", "miss_stroke_per_segment", "ns_le_u", "acount"):
            self.assertEqual(v[row], parse.INSUFFICIENT, row)
        self.assertEqual((v["ip9"], v["ip11_frames"]), (parse.PASS, parse.PASS))

    def test_loaded_rounds_do_not_count(self):
        # Vòng 0, 1 tải nặng và số xấu; ba vòng sạch còn lại đạt ⇒ ĐẠT.
        v, _ = self.run_log(PathLog(external=lambda r: 1.5 if r < 2 else 0.1,
                                    hit_ns=lambda r, s: 500 if r < 2 else 50))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.PASS)


class PathDataErrorTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def bad(self, lines, *words, rounds=5):
        code, out, err = path_call(self.folder, lines, rounds)
        self.assertEqual(code, 2, out + err)
        self.assertNotIn("PATH_VERDICT_KEY", out)
        for word in words:
            self.assertIn(word, err)

    def without(self, text, round_=2):
        lines, r, out = PathLog().lines(), None, []
        for line in lines:
            m = re.match(r"^== round (\d+) start", line)
            if m:
                r = int(m.group(1))
            if r == round_ and line.startswith(text):
                continue
            out.append(line)
        return out

    def test_missing_end_lines(self):
        self.bad(self.without("PATHM done"), "vòng 2: thiếu dòng `PATHM done`")
        self.bad(self.without("PROBE end tess"), "vòng 2: thiếu dòng `PROBE end tess`")
        self.bad(self.without("PROBE end frame"), "vòng 2: thiếu dòng `PROBE end frame`")

    def test_missing_registered_key(self):
        self.bad(self.without("PROBE tess case=bez-fill-10k-s2 "), "vòng 2: thiếu tess bez-fill-10k-s2")
        self.bad(self.without("PATHM hit scene=H2 "), "vòng 2: thiếu hit H2")
        self.bad(self.without("PATHM bsum scenario=B3 burst=1 "), "vòng 2: thiếu bsum ('B3', '1')")
        self.bad(self.without("PROBE ip9sum scenario=B1 "), "vòng 2: thiếu ip9sum B1")

    def test_missing_field(self):
        lines = [line.replace(" ns_max=", " nsmax=") if "case=poly-fill-1k-s1 " in line else line
                 for line in PathLog().lines()]
        self.bad(lines, "tess poly-fill-1k-s1 thiếu trường ns_max")

    def test_missing_part(self):
        lines = [line for line in PathLog().lines() if line != "=== round 3 path probe"]
        self.bad(lines, "PROBE trong phần frame_report")

    def test_failed_run(self):
        lines = PathLog().lines()
        lines.insert(10, "RUN_FAILED round 0 path probe (exit 101)")
        self.bad(lines, "lần chạy lỗi")

    def test_duplicated_key(self):
        lines = PathLog().lines()
        k = next(k for k, line in enumerate(lines) if line.startswith("PATHM hit scene=H1 "))
        lines.insert(k, lines[k])
        self.bad(lines, "vòng 0: H1 lặp lại")

    def test_line_outside_a_part(self):
        lines = PathLog().lines()
        k = next(k for k, line in enumerate(lines) if line == "=== round 1 path frame_report")
        lines.insert(k, "PATHM hit scene=H9 round=0")
        self.bad(lines, "ngoài phần nào")

    def test_part_outside_its_round(self):
        lines = PathLog().lines()
        k = next(k for k, line in enumerate(lines) if line.startswith("== round 1 start"))
        lines.insert(k, "=== round 1 path frame_report")
        self.bad(lines, "phần của vòng 1 nằm ngoài khối của vòng đó")

    def test_malformed_line(self):
        lines = PathLog().lines()
        lines.insert(4, "PATHM hit scene H1")
        self.bad(lines, "dòng sai dạng")

    def test_unknown_section(self):
        lines = PathLog().lines()
        lines.insert(4, "PATHM nope a=1")
        self.bad(lines, "phần lạ: nope")

    def test_round_count(self):
        self.bad(PathLog(rounds=4).lines(), "vòng 4: thiếu dòng ảnh chụp start")
        code, out, err = path_call(self.folder, PathLog(rounds=6).lines(), 5)
        self.assertEqual(code, 2)
        self.assertIn("vòng 5 ngoài 5 vòng", err)

    def test_missing_reject(self):
        self.bad(self.without("PATHM reject "), "vòng 2: thiếu reject B4")

    def test_skipped_probe_is_not_a_pass(self):
        # Không adapter: bản test không in gì sau `println!()` ⇒ thiếu dòng kết thúc.
        lines = [line for line in PathLog().lines()
                 if not (line.startswith("PROBE hitv") or line.startswith("PROBE ip9") or line == "PROBE end frame")]
        self.bad(lines, "thiếu dòng `PROBE end frame`")


class PathVerdictTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = folder.name

    def both(self, log1, log2, code=0):
        p1 = write(self.folder, "p1.log", log1.lines())
        p2 = write(self.folder, "p2.log", log2.lines())
        c, out, err = call(["--path-verdict", p1, p2, "--rounds", "5"])
        self.assertEqual(c, code, out + err)
        return dict(re.findall(r"^PATH_VERDICT (\S+)=(.+)$", out, re.M)), out

    def test_two_passing_runs_pass(self):
        v, out = self.both(PathLog(), PathLog())
        self.assertEqual(v, {row: parse.PASS for row in parse.PATH_ROWS})
        self.assertIn("# Lượt path 1:", out)
        self.assertIn("# Lượt path 2:", out)

    def test_runs_that_disagree_are_insufficient(self):
        v, out = self.both(PathLog(), PathLog(hit_ns=lambda r, s: 150))
        self.assertEqual(v["hit_cpu_per_vertex"], parse.INSUFFICIENT)
        self.assertIn(f"| hit_cpu_per_vertex | {parse.PASS} | {parse.FAIL} | {parse.INSUFFICIENT} |", out)

    def test_two_failing_runs_fail(self):
        bad = PathLog(acount_ns=lambda r, c: 200)
        v, _ = self.both(bad, bad)
        self.assertEqual(v["acount"], parse.FAIL)

    def test_a_mismatch_in_one_run_returns_one(self):
        v, _ = self.both(PathLog(), PathLog(hitv=lambda s, r: {"verts": 1} if r == 0 and s == "H3" else {}), code=1)

    def test_a_broken_run_prints_no_verdict(self):
        p1 = write(self.folder, "p1.log", PathLog().lines())
        p2 = write(self.folder, "p2.log", [line for line in PathLog().lines() if line != "PATHM done"])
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


class RunShTest(unittest.TestCase):
    def read(self, name="run.sh"):
        with open(os.path.join(HERE, name), encoding="utf-8") as f:
            return f.read()

    def test_run_sh_keeps_the_rt1_schedule_and_bench(self):
        text = self.read()
        self.assertIn('timeout -k 10 "$RUN_TIMEOUT" taskset -c "$CORES" "$@"', text)
        self.assertIn('bench "round $i run $w ${count[$w]} mode $mode" "${BIN[$w]}" "$mode" --software --rounds 2',
                      text)
        self.assertIn("for mode in overhead viewports; do", text)
        self.assertIn("export LP_NUM_THREADS=4", text)
        self.assertIn('0) seq="A2 X Y Y X A2" ;;', text)

    def test_path_mode_runs_frame_report_and_the_probe(self):
        text = self.read()
        self.assertIn('bench "round $i path frame_report" "${BIN[P]}" path --software --rounds 1 --frames 60', text)
        self.assertIn('env MACON_REQUIRE_GPU=1 "${BIN[T]}" perf_probe --nocapture --test-threads=1', text)
        self.assertIn('echo "=== round $i path frame_report"', text)
        self.assertIn('echo "=== round $i path probe"', text)
        self.assertIn("path) ROUNDS=${ROUNDS:-5} ;;", text)
        self.assertIn('parse.py --path "$tmp/bench.log" --rounds "$ROUNDS"', text)

    def test_auto_run_gets_the_one_run_verdict(self):
        text = self.read()
        self.assertIn('parse.py --verdict-one "$tmp/bench.log" --rounds "$ROUNDS"', text)
        self.assertIn("path/path|abba/Off|abba/Auto|gauge/Off", text)

    def test_other_process_check_ignores_the_cargo_env_line(self):
        text = self.read()
        pattern_line = next(line for line in text.splitlines() if line.startswith("OTHERS="))
        others = re.compile(pattern_line.split("=", 1)[1].strip('"').replace("\\\\", "\\"))
        self.assertIsNone(others.search("bash -c . ~/.cargo/env && cd ~/macon-build/x && MODE=path bash run.sh"))
        self.assertIsNotNone(others.search("/home/u/.cargo/bin/cargo test --workspace"))
        self.assertIsNotNone(others.search("rustc --crate-name macon_engine"))
        self.assertIsNotNone(others.search("target/release/examples/frame_report overhead"))
        self.assertEqual(text.count('OTHERS_START='), 1)
        self.assertEqual(text.count('OTHERS_END='), 1)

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

    def test_kit_has_no_absolute_paths_or_addresses(self):
        for name in ("run.sh", "prepare.sh", "parse.py", "probe_tess.rs", "probe_frame.rs"):
            text = self.read(name)
            self.assertNotRegex(text, r"\b\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\b", name)
            self.assertNotRegex(text, r"(/home/|/d/maconsw|[A-Z]:[\\/])", name)

    @unittest.skipUnless(os.path.exists("/proc/stat") and shutil.which("bash"), "cần Linux /proc và bash")
    def test_snap_function_writes_a_line_the_parser_reads(self):
        text = self.read()
        body = text[text.index("snap() {"):]
        body = body[:body.index("\n}\n") + 3]
        out = subprocess.run(["bash", "-c", body + 'snap start 0; sleep 0.2; snap done 0'],
                             capture_output=True, text=True, check=True).stdout.splitlines()
        self.assertEqual(len(out), 2, out)
        for line in out:
            self.assertRegex(line, parse.SNAP_LINE)


if __name__ == "__main__":
    unittest.main()
