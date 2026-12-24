"""Test của kit WP-PATH-PERF2-perf: `python -m unittest discover -s changes/WP-PATH-PERF2-perf -p "test_*.py"`.

Log giả lập có đủ mọi dòng của một lượt thật (ảnh chụp 8 CPU, lịch ABBA, bộ đếm bảng 7.4), để mỗi test chỉ sửa một chỗ.
"""
import contextlib
import io
import os
import re
import sys
import tempfile
import unittest
from fractions import Fraction

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import parse  # noqa: E402
import rules  # noqa: E402

PLAN = os.path.join(HERE, "..", "WP-PATH-PERF2.md")
A_SHA, B_SHA = "a" * 40, "b" * 40
BASE_COUNT = (25_600, 1)


def plan_rows():
    """{(mục, ô đầu): cả hàng} của các bảng mục 7."""
    out, section = {}, None
    with open(PLAN, encoding="utf-8") as f:
        for line in f:
            if m := re.match(r"### (7\.[1-4]) ", line):
                section = m.group(1)
            elif line.startswith("## "):
                section = None
            elif section and line.startswith("| "):
                out[section, line.split("|")[1].strip()] = line
    return out


def bold(row):
    return [Fraction(x.replace(",", ".")) for x in re.findall(r"≤ \*\*([0-9],[0-9]{2})\*\*", row)]


def snap(r, kind, t0):
    """Ảnh chụp của 8 CPU rảnh; cây bench không dùng CPU."""
    t = t0 + 100 * r + (90 if kind == "done" else 0)
    return (f"== round {r} {kind}, loadavg 0.10 0.10 0.10 1/100 9, uptime {t}.00 1.00, cpu 0 0 0 {t * 800} 0 0 0 0, "
            f"tree 0 0 0 0")


def bench_run(label, r, stage, cost):
    """Dòng `P2` của một lần chạy; `cost(nhãn, vòng, khoá, đại lượng)` cho thời gian."""
    out = [f"P2 start round={r} adapter=llvmpipe"]
    want = rules.COUNTERS["base" if label == "B" else stage]
    total = {}
    for scene in parse.COUNT_SCENES:
        for f in (1, 2, 3):
            b, n, lots = *BASE_COUNT, 1
            if scene in want:
                b, n = b + want[scene][f - 1][0], n + want[scene][f - 1][1]
                lots += rules.PATH_BATCHES[scene] + (99 if scene == "H4" else 0)
            total[scene, f] = (b, n)
            out.append(f"P2 count scene={scene} frame={f} instance_bytes={b} buffers={n} batches={lots} encode_ns=9 "
                       f"upload_ns=9 frame_ns=99")
    k = r % 6
    hit = [f"hit:{s}" for s in (parse.STILL * 2)[k:k + 6]]
    miss = ["miss:empty", "miss:stroke1k", "miss:stroke10k"]
    blocks = [hit, miss, ["scroll:S1"]]
    for key in sum(blocks if r % 2 == 0 else blocks[::-1], []):
        b, n = total.get((key.split(":")[1], 3), (0, 1))
        e, u = (cost(label, r, key, w) for w in ("encode", "upload"))
        out.append(f"P2 time key={key} frames=60 instance_bytes={b}..{b} buffers={n}..{n} encode_ns={e} upload_ns={u} "
                   f"both_ns={e + u}")
    for key in parse.GPU_KEYS:
        out.append(f"P2 gpu key={key} frames=60 samples=60 gpu_ns={cost(label, r, key, 'gpu')}")
    return out + ["P2 done"]


def flat(ratio):
    """Nền 1.000.000 ns; phần thêm của B là 1.000.000 ns, của A và A' gấp `ratio(vòng, khoá)` lần."""
    def cost(label, r, key, what):
        extra = 0 if key in ("hit:base", "hit:base4", "miss:empty") else 1_000_000
        if what == "gpu":
            return int(1_000_000 * (1 if label == "B" else ratio(r, key)))
        return 1_000_000 + int(extra * (1 if label == "B" else ratio(r, key)))
    return cost


def text(mode, stage, body, rounds, t0=1_000, kind=None):
    b = B_SHA if mode == "abba" else "-"
    kind = kind or ("abba" if mode == "abba" else "probe")
    head = [f"KIT_META meta=2 mode={mode} config={'Off' if mode == 'abba' else 'path'} a={A_SHA} b={b} tools={A_SHA} "
            f"kit={parse.own_kit_hash()} fr={'1' * 64} inputs={'2' * 64} rounds={rounds}",
            f"P2_STAGE kind={kind} a={stage} b={'base' if mode == 'abba' else '-'}", "OTHERS_START=0", "CLK_TCK 100"]
    for r in range(rounds):
        head += [snap(r, "start", t0)] + body(r) + [snap(r, "done", t0)]
    return "\n".join(head + ["OTHERS_END=0"]) + "\n"


def abba(stage="store", cost=flat(lambda r, key: 0.05), rounds=2, **kw):
    def body(r):
        out, count = [], {}
        for w in parse.b9.schedule(r):
            count[w] = count.get(w, 0) + 1
            out.append(f"=== round {r} run {w} {count[w]} order {','.join(parse.b9.schedule(r))}")
            out += bench_run(w, r, stage, cost)
        return out
    return text("abba", stage, body, rounds, **kw)


def probe(ns_per_unit=Fraction(1, 2), ok=True, rounds=5, units=rules.D5_UNITS):
    def body(r):
        out = [f"=== round {r} path probe"]
        for c in rules.T4_CASES:
            size = "result=ok verts=10 indices=30" if ok else "result=err verts=- indices=-"
            out.append(f"PROBE2 case={c} {size} units={units} u_full=- reps=3 ns_median_x2={int(2 * units * ns_per_unit)}")
        return out + ["PROBE2 done"]
    return text("path", "store", body, rounds)


class Kit(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.n = 0

    def log(self, content, mode="abba"):
        self.n += 1
        path = os.path.join(self.dir.name, f"{self.n}.log")
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(content)
        return parse.Log(path, mode)

    def rejects(self, content, needle, mode="abba"):
        with self.assertRaises(parse.DataError) as c:
            self.log(content, mode)
        self.assertIn(needle, str(c.exception))


class Registered(unittest.TestCase):
    """`rules.py` chép đúng mục 7 của kế hoạch."""

    def test_time_limits(self):
        rows = plan_rows()
        limits = {}
        for stage in rules.TIMING.values():
            for row in stage:
                limits.setdefault(row.rule, set()).add(row.limit)
        for rule, section in [("T1", "7.2"), ("T1'", "7.2"), ("T2", "7.2"), ("T3", "7.2"), ("T5", "7.2"), ("T1-f3", "7.3")]:
            self.assertEqual(set(bold(rows[section, rule])), limits[rule], rule)
        self.assertEqual(bold(rows["7.2", "T4"]), [rules.T4_LIMIT])
        self.assertEqual(bold(rows["7.2", "T6"]), [rules.T6_LIMIT])
        by_scene = {(r.key, r.limit) for r in rules.COMMON if r.rule == "T1'"}
        self.assertEqual(by_scene, {("hit:H4", Fraction(1)), ("hit:H1", Fraction(102, 100))})
        self.assertIn("H4 ≤ **1,00**; H1 ≤ **1,02**", rows["7.2", "T1'"])

    def test_d5_and_d7(self):
        rows = plan_rows()
        self.assertIn(f"**{rules.D5_UNITS:,}**".replace(",", "."), rows["7.1", "D5"])
        self.assertIn("> 0,25 px", rows["7.1", "D7"])
        self.assertEqual(rules.D7_LIMIT_PX, Fraction(1, 4))
        grids = len(rules.D7_FIXTURES) * len(rules.D7_WIDTHS) * len(rules.D7_SCALES)
        self.assertEqual((len(rules.D7_FIXTURES), grids), (11, 220))
        with open(PLAN, encoding="utf-8") as f:
            plan = f.read()
        for name in rules.D7_FIXTURES:
            self.assertIn(f"`{name}`", plan)

    def test_counters_match_table_7_4(self):
        cells = {}
        for (section, _), row in plan_rows().items():
            if section == "7.4" and (m := re.search(r"\(`(\w+)(?:\.(\w+))?`\)", row)):
                c = [x.strip().replace(".", "") for x in row.split("|")]
                main = [int(x) for x in c[9].split(" / ")]
                cells[m.group(1), m.group(2)] = ((int(c[4]), int(c[5])), (main[0], main[1]))
        for scene in ("H1", "H2", "H3", "H4"):
            for f in (1, 2, 3):
                store, main = cells[scene, str(f)]
                self.assertEqual(rules.COUNTERS["store"][scene][f - 1], store, (scene, f))
                self.assertEqual(rules.COUNTERS["base"][scene][f - 1], main, (scene, f))
            self.assertEqual(rules.COUNTERS["lone"][scene], [cells[scene, "1"][0]] * 3)
        self.assertEqual((rules.LONE["S1"], rules.MAIN["S1"]), cells["S1", None])

    def test_protocol(self):
        with open(PLAN, encoding="utf-8") as f:
            plan = f.read()
        self.assertIn("(`NOISE = 0,03`, `LOAD = 1,0`), 24 vòng, hai lượt", plan)
        self.assertEqual((rules.NOISE, rules.LOAD, rules.ROUNDS), (parse.b9.NOISE_Q, parse.b9.LOAD_Q, 24))
        self.assertEqual(rules.MIN_CLEAN, parse.b9.MIN_CLEAN)

    def test_kit_files_match_run_sh(self):
        with open(os.path.join(HERE, "run.sh"), encoding="utf-8") as f:
            listed = re.search(r'^KIT_FILES="([^"]*)"', f.read(), re.M).group(1).replace("\\\n", "").split()
        self.assertEqual(listed, parse.KIT_FILES)


class Verdict(unittest.TestCase):
    def test_three_conclusions(self):
        limit, ok, bad = Fraction(1), [Fraction(9, 10)] * 8, [Fraction(11, 10)] * 8
        self.assertEqual(parse.verdict([ok, ok], limit, 8), parse.PASS)
        self.assertEqual(parse.verdict([[limit] * 8] * 2, limit, 8), parse.PASS)
        self.assertEqual(parse.verdict([bad, bad], limit, 8), parse.FAIL)
        self.assertEqual(parse.verdict([ok, bad], limit, 8), parse.INSUFFICIENT)
        self.assertEqual(parse.verdict([bad[1:] + [limit]] * 2, limit, 8), parse.INSUFFICIENT)
        self.assertEqual(parse.verdict([ok, ok[1:]], limit, 8), parse.INSUFFICIENT)


class Abba(Kit):
    def test_a_clean_run_reads_back(self):
        for stage, ratio in (("store", 0.05), ("lone", 0.75), ("base", 1)):
            log = self.log(abba(stage, flat(lambda r, key: ratio)))
            self.assertEqual(parse.counter_problems(log), [])
            for row in rules.TIMING["lone"]:
                self.assertEqual(parse.ratios(log, row), [Fraction(str(ratio))] * 2, row)

    def test_noise_on_the_scene_or_its_base_drops_the_round(self):
        row = rules.TIMING["store"][0]
        good = abba()
        for key in (row.key, row.base):
            head, tail = good.split("=== round 0 run A 1 ", 1)
            old = re.search(rf"P2 time key={key} .* encode_ns=([0-9]+)", tail)
            noisy = old.group(0).replace(f" encode_ns={old.group(1)}", f" encode_ns={int(old.group(1)) * 104 // 100}")
            log = self.log(head + "=== round 0 run A 1 " + tail.replace(old.group(0), noisy, 1))
            self.assertEqual(len(parse.ratios(log, row)), 1, key)

    def test_a_round_where_b_costs_nothing_extra_has_no_ratio(self):
        log = self.log(abba(cost=lambda *_: 1_000_000))
        self.assertEqual(parse.ratios(log, rules.TIMING["store"][0]), [])

    def test_wrong_counters_are_reported(self):
        self.assertTrue(parse.counter_problems(self.log(abba("lone").replace(" a=lone ", " a=store "))))

    def test_bad_logs_are_refused(self):
        good = abba()
        self.rejects(good.replace("P2 done\n", "", 1), "thiếu lần chạy")
        self.rejects(good.replace("P2 gpu key=gpu:H1", "P2 gpu key=gpu:H9", 1), "thiếu hay thừa khoá")
        self.rejects(good.replace("samples=60", "samples=29", 1), "mẫu GPU")
        self.rejects(good.replace("frames=60", "frames=6", 1), "khung, cần 60")
        self.rejects(good.replace("adapter=llvmpipe", "adapter=NVIDIA", 1), "llvmpipe")
        self.rejects(good.replace("run A2 1", "run A 1", 1), "lịch ABBA")
        self.rejects(good.replace("OTHERS_END=0", "OTHERS_END=1"), "OTHERS_END=1")
        self.rejects(good.replace(parse.own_kit_hash(), "0" * 64), "[meta.kit]")
        self.rejects(good + "RUN_FAILED round 1\n", "RUN_FAILED")
        swapped = good.split("\n")
        first = [i for i, x in enumerate(swapped) if x.startswith("P2 time")][:10]
        swapped[first[0]], swapped[first[9]] = swapped[first[9]], swapped[first[0]]
        self.rejects("\n".join(swapped), "đảo thứ tự")

    def test_two_runs_must_differ(self):
        a, b, c = self.log(abba()), self.log(abba()), self.log(abba(t0=50_000))
        parse.distinct([a, c])
        with self.assertRaises(parse.DataError):
            parse.distinct([a, b])

    def test_the_verdict_refuses_trials_and_trees_without_f3(self):
        for kw, needle in (({"kind": "trial"}, "lượt thử"), ({}, "lượt thử"), ({"stage": "base", "rounds": 24}, "f3")):
            paths = [self.log(abba(t0=t, **kw)).path for t in (1_000, 50_000)] + [self.log(probe(), "path").path]
            with self.assertRaises(parse.DataError) as c:
                parse.verdict_report(paths + ["x", "y"])
            self.assertIn(needle, str(c.exception))

    def test_the_verdict_covers_every_registered_row(self):
        paths = [self.log(abba(rounds=24, t0=t)).path for t in (1_000, 50_000)] + [self.log(probe(), "path").path]
        t6 = [(key, parse.PASS, [[Fraction(1)]] * 2) for key in parse.b9.BOUND]
        for t6_rows, code in ((t6, 0), ([(t6[0][0], parse.FAIL, t6[0][2])] + t6[1:], 1)):
            old, parse.t6_verdicts = parse.t6_verdicts, lambda _: ({"a": A_SHA, "b": B_SHA}, t6_rows)
            out = io.StringIO()
            try:
                with contextlib.redirect_stdout(out):
                    self.assertEqual(parse.verdict_report(paths + ["x", "y"]), code)
            finally:
                parse.t6_verdicts = old
            for rule in ("T1", "T1'", "T2", "T3", "T4", "T5", "T6"):
                self.assertIn(f"| {rule} |", out.getvalue())


class Probe(Kit):
    def test_an_accepted_chart_is_judged_by_ns_per_unit(self):
        for speed, want in ((Fraction(1), parse.PASS), (Fraction(3, 2), parse.FAIL)):
            got = {v for _, v, _ in parse.probe_verdicts(self.log(probe(speed), "path"))}
            self.assertEqual(got, {want})

    def test_a_rejected_chart_is_pending_before_f2_and_a_failure_after(self):
        log = self.log(probe(ok=False), "path")
        self.assertEqual({v for _, v, _ in parse.probe_verdicts(log, before_f2=True)}, {parse.PENDING})
        self.assertEqual({v for _, v, _ in parse.probe_verdicts(log)}, {parse.FAIL})
        self.assertNotEqual(parse.EXIT[parse.PENDING], 0)

    def test_d5_checks_the_exact_work(self):
        got = dict((c, v) for c, v, _ in parse.probe_verdicts(self.log(probe(units=rules.D5_UNITS + 1), "path")))
        self.assertEqual(got["chart-fill-10k-s1"], parse.FAIL)
        self.assertEqual(got["chart-fill-20k-s1"], parse.PASS)

    def test_missing_cases_are_refused(self):
        self.rejects(probe().replace("PROBE2 done\n", "", 1), "thiếu ca", "path")


if __name__ == "__main__":
    unittest.main()
