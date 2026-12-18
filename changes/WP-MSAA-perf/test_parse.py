"""Test của parse.py (WP-MSAA 7.3) với dữ liệu giả: đại lượng `tải_ngoài` (ca tính tay; loadavg thô không loại vòng),
quy tắc kết luận (ba kết luận, mỗi kết luận có ca cố định tính tay, ở hàm thuần và qua log đầy đủ), kết luận chung,
phép kiểm thước đo và lỗi dữ liệu của phần mới. Phần tách log chung với RT1 có test ở changes/WP-RT1-perf/test_parse.py;
ở đây chỉ giữ vài ca cho chắc phần chép không gãy.

Chạy từ gốc repo: python -m unittest discover -s changes/WP-MSAA-perf -p "test_*.py"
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


class RunShTest(unittest.TestCase):
    def read(self):
        with open(os.path.join(HERE, "run.sh"), encoding="utf-8") as f:
            return f.read()

    def test_run_sh_keeps_the_rt1_schedule_and_bench(self):
        text = self.read()
        self.assertIn('timeout -k 10 "$RUN_TIMEOUT" taskset -c "$CORES" "${BIN[$w]}" "$mode" --software --rounds 2',
                      text)
        self.assertIn("for mode in overhead viewports; do", text)
        self.assertIn("export LP_NUM_THREADS=4", text)
        self.assertIn('0) seq="A2 X Y Y X A2" ;;', text)

    def test_each_tree_builds_into_its_own_target_dir(self):
        text = self.read()
        self.assertIn('CARGO_TARGET_DIR="$top/target/$w" cargo build --release --locked', text)
        self.assertIn("declare -A TREE=([A]=. [B]=.bench/main [A2]=.bench/a2)", text)

    def test_snapshots_bracket_every_bench_run_of_the_round(self):
        text = self.read()
        start = text.index('snap start "$i"')
        done = text.index('snap done "$i"')
        bench = text.index('"${BIN[$w]}"', text.index("for i in $(seq 0"))
        self.assertLess(start, bench)
        self.assertLess(bench, done)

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
