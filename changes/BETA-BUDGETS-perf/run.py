"""Đo và kết luận P1, P2, P6 (WP-T3) hoặc P2, P7 (WP-CLIP) theo đăng ký ở `docs/research/beta-budgets.md`.

Dùng (từ gốc cây do prepare.py dựng): python3 kit/run.py <texture|clip|clip-p2|clip-p2-36> [--smoke]
     python3 run.py --self-test        kiểm các quy tắc kết luận bằng số giả
`clip-p2`: như `clip` trên cùng cây đo, nhưng không dựng và không chạy P7.
`clip-p2-36`: thiết kế ở mục 1.6 của bản đăng ký (36 vòng, khoảng tin cậy của trung vị). Mọi dòng in ra cũng ghi vào `run.log`.
`--smoke`: ít lượt, không chờ máy rảnh, KHÔNG in số đo; chỉ để biết cây dựng và chạy được.
"""

import hashlib
import math
import os
import pathlib
import re
import statistics
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.path.insert(1, str(pathlib.Path(__file__).resolve().parent.parent / "WP-MSAA-perf"))
import parse  # noqa: E402

TOP = pathlib.Path.cwd()
SMOKE = "--smoke" in sys.argv
CORES = "24-27"
ENV = dict(os.environ, LP_NUM_THREADS="4", MACON_REQUIRE_GPU="1")
CLK = os.sysconf("SC_CLK_TCK") if hasattr(os, "sysconf") else 100
OK, FAIL, OPEN = "ĐẠT", "CHƯA ĐẠT", "KHÔNG KẾT LUẬN ĐƯỢC"


def say(*a):
    """In ra stdout; cũng ghi `run.log` ở gốc cây đo để mất kết nối ssh thì lượt đo vẫn chạy hết và còn số."""
    if (TOP / "kit/commits").exists():
        with open(TOP / "run.log", "a", encoding="utf-8") as f:
            print(*a, file=f)
    try:
        print(*a, flush=True)
    except BrokenPipeError:
        pass


def build(tree, what):
    """Dựng một mục tiêu của cây `tree` (target riêng), kiểm cargo biên dịch đúng cây, trả đường dẫn nhị phân."""
    where = TOP / tree
    env = dict(os.environ, CARGO_TARGET_DIR=str(TOP / "target" / tree), CARGO_TERM_COLOR="never",
               CARGO_BUILD_JOBS="3" if SMOKE else "8")
    base = ["--release", "--locked", "-p", "macon-engine"]
    cmd = (["cargo", "test", *base, "--lib", "--no-run"] if what == "lib"
           else ["cargo", "build", *base, "--example", "frame_report"])
    p = subprocess.run(cmd, cwd=where, env=env, capture_output=True, text=True)
    if p.returncode != 0:
        say(p.stderr[-6000:])
        raise SystemExit(3)
    if f"({where}/crates/macon-engine)" not in p.stderr:
        raise SystemExit(f"TREE_CHECK_FAILED {tree}: cargo không biên dịch {where}")
    if what == "lib":
        exe = re.search(r"Executable unittests src/lib\.rs \((.*)\)", p.stderr).group(1)
        exe = where / exe
    else:
        exe = TOP / "target" / tree / "release/examples/frame_report"
    say(f"{hashlib.sha256(exe.read_bytes()).hexdigest()}  {tree} {what}")
    return str(exe)


def build_all(kinds):
    """Dựng ba cây song song (mỗi cây một target riêng), xong hết mới đo. Trả `{loại: {cây: nhị phân}}`."""
    trees = ("A", "B", "A2")
    with ThreadPoolExecutor(len(trees)) as pool:
        built = list(pool.map(lambda t: [build(t, k) for k in kinds], trees))
    return {k: {t: b[i] for t, b in zip(trees, built)} for i, k in enumerate(kinds)}


def smoke_lock():
    """Hai lượt chạy thử gửi cùng lúc không dùng GPU cùng lúc. Khoá nhả khi tiến trình thoát."""
    if not SMOKE:
        return None
    import fcntl
    f = open(TOP.parent / "beta-budgets-smoke.lock", "w")
    fcntl.flock(f, fcntl.LOCK_EX)
    return f


def run(cmd, pattern):
    p = subprocess.run(["taskset", "-c", CORES, *cmd], env=ENV, capture_output=True, text=True, timeout=600)
    found = re.findall(pattern, p.stdout)
    if p.returncode != 0 or len(found) != 1:
        say(p.stdout[-3000:], p.stderr[-3000:])
        raise SystemExit(f"RUN_FAILED rc={p.returncode} khớp={len(found)}: {cmd}")
    return found[0] if isinstance(found[0], tuple) else (found[0],)


def test(exe, name, pattern):
    return run([exe, name, "--ignored", "--nocapture"], pattern)


class Load:
    """tải_ngoài = (CPU bận của máy − CPU của chính cây đo) / thời gian, đơn vị lõi, như WP-MSAA 7.3."""

    def snap(self):
        with open("/proc/stat") as f:
            busy = parse.busy([int(x) for x in f.readline().split()[1:9]])
        t = os.times()
        return busy / CLK, sum(t[:4]), time.monotonic()

    def __enter__(self):
        os.utime(TOP)  # remote-check.sh xoá cây cũ hơn 3 giờ
        self.start = self.snap()
        return self

    def __exit__(self, *_):
        a, b = self.start, self.snap()
        self.seconds = b[2] - a[2]
        self.external = ((b[0] - a[0]) - (b[1] - a[1])) / self.seconds


def median_ci(xs):
    """Trung vị và khoảng tin cậy 95 % theo thứ hạng (cách của `texture_overhead`)."""
    xs, n = sorted(xs), len(xs)
    k = max(0, int((n - 1.96 * math.sqrt(n)) / 2) - 1)
    return statistics.median(xs), xs[k], xs[n - 1 - k]


def judge_ci(low, high, limit, control_ok):
    """Đạt khi cận trên ≤ ngưỡng, chưa đạt khi cận dưới > ngưỡng; đối chứng A/A phải nằm trong ± ngưỡng."""
    if not control_ok:
        return OPEN
    return OK if high <= limit else FAIL if low > limit else OPEN


def judge_all(verdicts, need):
    """Mọi tiến trình sạch cùng một kết luận, và đủ số tiến trình sạch."""
    return verdicts[0] if len(verdicts) >= need and len(set(verdicts)) == 1 else OPEN


def trimmed_mean(xs):
    """Trung bình sau khi bỏ 20 % nhỏ nhất và 20 % lớn nhất."""
    xs, cut = sorted(xs), len(xs) // 5
    return statistics.mean(xs[cut:len(xs) - cut])


def wait_idle():
    if SMOKE:
        return
    for _ in range(90):
        if os.getloadavg()[0] < 0.30:
            say("LOAD_WAIT=ok")
            return
        os.utime(TOP)
        time.sleep(20)
    say("LOAD_WAIT=timeout")


def texture():
    exe = build_all(["lib"])["lib"]
    lock = smoke_lock()  # noqa: F841 (giữ tới hết hàm)
    wait_idle()
    say("loadavg", os.getloadavg())
    p1 = r"context_event_overhead: p50 ([\d.]+) ns p95 ([\d.]+) ns"
    rows, ab, aa = [], [], []
    for r in range(2 if SMOKE else 24):
        order = parse.schedule(r)
        v = {t: [] for t in exe}
        with Load() as load:
            for t in order:
                v[t].append(float(test(exe[t], "context_event_overhead_timing", p1)[0]))
        clean = load.external < parse.LOAD
        m = {t: statistics.mean(x) for t, x in v.items()}
        rows.append(f"| {r} | {','.join(order)} | {load.external:.3f} | " + " | ".join(
            f"{v[t][0]:.1f}, {v[t][1]:.1f}" for t in ("A", "B", "A2")) + f" | {m['A'] - m['B']:+.1f} | "
            f"{m['A'] - m['A2']:+.1f} | {'có' if clean else 'KHÔNG'} |")
        if clean:
            ab.append(m["A"] - m["B"])
            aa.append(m["A"] - m["A2"])
    p2 = (r"direct p50 ([\d.]+) us, context p50 ([\d.]+) us, median difference (-?[\d.]+) us, "
          r"95% CI \[(-?[\d.]+), (-?[\d.]+)\]")
    names = ["control_texture_overhead_timing", "texture_service_overhead_timing", "public_texture_call_overhead_timing"]
    p2_rows, p2_out = [], {n: [] for n in names}
    p6_rows, p6_out = [], []
    for r in range(1 if SMOKE else 7):
        for n in names[r % 3:] + names[:r % 3]:
            with Load() as load:
                v = [float(x) for x in test(exe["A"], n, p2)]
            clean = load.external < parse.LOAD
            p2_rows.append(f"| {r} | `{n}` | {load.external:.3f} | " + " | ".join(f"{x:.3f}" for x in v)
                           + f" | {'có' if clean else 'KHÔNG'} |")
            if clean:
                p2_out[n].append(v)
        with Load() as load:
            v = [float(x) for x in test(exe["A"], "texture_progress_poll_timing",
                                        r"texture_progress: p50 ([\d.]+) us, p95 ([\d.]+) us, max ([\d.]+) us")]
        clean = load.external < parse.LOAD
        p6_rows.append(f"| {r} | {load.external:.3f} | {v[0]:.2f} | {v[1]:.2f} | {v[2]:.2f} | "
                       f"{'có' if clean else 'KHÔNG'} |")
        if clean:
            p6_out.append(v[1])
    if SMOKE:
        return
    say("\n### P1 (ns mỗi sự kiện, p50 của từng tiến trình)\n")
    say("| vòng | thứ tự | tải_ngoài | A | B | A' | A − B | A − A' | sạch |\n|---:|---|---:|---|---|---|---:|---:|---|")
    say("\n".join(rows))
    if len(ab) >= 18:
        m, low, high = median_ci(ab)
        cm, cl, ch = median_ci(aa)
        say(f"\nP1: vòng sạch {len(ab)}; A − B trung vị {m:+.1f} ns, KTC 95 % [{low:+.1f}, {high:+.1f}]; "
            f"A − A' trung vị {cm:+.1f} ns, KTC [{cl:+.1f}, {ch:+.1f}]")
        say(f"VERDICT_P1={judge_ci(low, high, 100.0, -100.0 <= cl and ch <= 100.0)}")
    else:
        say(f"\nP1: chỉ {len(ab)} vòng sạch\nVERDICT_P1={OPEN}")
    say("\n### P2 (µs mỗi lần tạo rồi huỷ; hiệu = bên kia − gọi thẳng)\n")
    say("| lượt | phép đo | tải_ngoài | gọi thẳng p50 | bên kia p50 | trung vị hiệu | KTC dưới | KTC trên | sạch |\n"
        "|---:|---|---:|---:|---:|---:|---:|---:|---|")
    say("\n".join(p2_rows))
    control = [v for v in p2_out[names[0]]]
    control_ok = len(control) >= 5 and all(-1.0 <= v[3] and v[4] <= 1.0 for v in control)
    parts = [judge_all([judge_ci(v[3], v[4], 1.0, control_ok) for v in p2_out[n]], 5) for n in names[1:]]
    say(f"\nP2: đối chứng A/A trong ±1 µs: {control_ok}; service {parts[0]}; Context công khai {parts[1]}")
    say(f"VERDICT_P2={next(v for v in (FAIL, OPEN, OK) if v in parts)}")
    say("\n### P6 (µs mỗi lần rút tiến độ)\n")
    say("| lượt | tải_ngoài | p50 | p95 | lớn nhất | sạch |\n|---:|---:|---:|---:|---:|---|")
    say("\n".join(p6_rows))
    say(f"\nVERDICT_P6={judge_all([OK if x <= 50.0 else FAIL for x in p6_out], 5)}")


# (tên, khoá, ngưỡng %)
CLIP = [("P2 lưới 12.000 ô chữ, encode", "grid", 2.0), ("P2 400 hình (M = 0), encode", "m0", 2.0),
        ("P7 damage 10.000 segment", "p7", 5.0)]


def judge_clip(s, limit):
    return OPEN if not parse.resolved(s) else OK if s.med_ab <= limit else FAIL


CI_ROUNDS, CI_NEED = 36, 30


def report_ci(runs, loads, rounds):
    """Kết luận P2 theo mục 1.6: chỉ loại vòng vì tải, xét khoảng tin cậy của trung vị. Trả kết luận chung."""
    say("\n### Kết luận theo quy tắc đăng ký 1.6\n")
    say("| số đo | ngưỡng % | vòng dùng | trung vị A/B % | KTC A/B % | trung vị A/A' % | KTC A/A' % | kết luận |\n"
        "|---|---:|---:|---:|---:|---:|---:|---|")
    out = []
    for name, key, limit in CLIP[:2]:
        ab, aa = ([d for r, d, _, _, _ in parse.compare(runs, loads, range(rounds), "A", y, key)
                   if not parse.loaded(loads[r])] for y in ("B", "A2"))
        if len(ab) < CI_NEED:
            out.append(OPEN)
            say(f"| {name} | +{limit:.0f} | {len(ab)} | — | — | — | — | {OPEN} |")
            continue
        m, low, high = median_ci(ab)
        cm, cl, ch = median_ci(aa)
        out.append(judge_ci(low, high, limit, -limit <= cl and ch <= limit))
        say(f"| {name} | +{limit:.0f} | {len(ab)} | {m:+.2f} | {low:+.2f}..{high:+.2f} | {cm:+.2f} | "
            f"{cl:+.2f}..{ch:+.2f} | {out[-1]} |")
    verdict = next(v for v in (FAIL, OPEN, OK) if v in out)
    say(f"\nVERDICT_CLIP_P2={verdict}")
    return verdict


def clip(with_p7=True, ci=False):
    trees = ("A", "B", "A2")
    built = build_all(["example", "lib"] if with_p7 else ["example"])
    exe, lib = built["example"], built.get("lib")
    lock = smoke_lock()  # noqa: F841 (giữ tới hết hàm)
    wait_idle()
    say("loadavg", os.getloadavg())
    rounds, k2, k7 = (1, 2, 2) if SMOKE else (CI_ROUNDS if ci else 12, 31, 75)
    specs = CLIP if with_p7 else [c for c in CLIP if c[1] != "p7"]
    runs, loads = {}, {}
    for r in range(rounds):
        seen = {t: 0 for t in trees}
        with Load() as load:
            for t in parse.schedule(r):
                seen[t] += 1
                v = {key: [] for _, key, _ in specs}
                for _ in range(k2):
                    g, m = run([exe[t], "clip-p2", "--software"],
                               r"P2_GRID_NS=(\d+) n=30\nP2_M0_NS=(\d+) n=60 adapter=.*llvmpipe")
                    v["grid"].append(int(g))
                    v["m0"].append(int(m))
                for _ in range(k7 if with_p7 else 0):
                    v["p7"].append(int(run([lib[t], "--exact", "damage::tests::p7_probe_damage_unchanged_segments",
                                            "--nocapture"], r"P7_NS=(\d+)")[0]))
                runs[(r, t, seen[t])] = {k: trimmed_mean(x) for k, x in v.items()}
        loads[r] = load
        say(f"vòng {r} xong, {load.seconds:.0f} s, tải_ngoài {load.external:.3f}")
    if SMOKE:
        return
    say("\n### Số của từng lần chạy (µs)\n")
    say("| vòng | lần | tải_ngoài | lưới | M = 0 |" + (" P7 |" if with_p7 else "") + "\n|---:|---|---:|---:|---:|"
        + ("---:|" if with_p7 else ""))
    for (r, t, n), v in runs.items():
        say(f"| {r} | {t}.{n} | {loads[r].external:.3f} | " + " | ".join(f"{v[k] / 1e3:.2f}" for k in v) + " |")
    if ci:
        report_ci(runs, loads, rounds)
        return
    say("\n### Kết luận theo quy tắc đăng ký\n")
    say("| số đo | ngưỡng % | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | trung vị A/B chưa lọc % | "
        "kết luận |\n|---|---:|---:|---:|---:|---:|---:|---|")
    out = {}
    for name, key, limit in specs:
        full = parse.compare(runs, loads, range(rounds), "A", "B", key)
        ab = [d for _, d, bad, _, _ in full if not bad]
        aa = [d for _, d, bad, _, _ in parse.compare(runs, loads, range(rounds), "A", "A2", key) if not bad]
        s = parse.summarize(ab, aa)
        out[key] = judge_clip(s, limit)
        iqr = "—" if s.q25_aa is None else f"{s.q25_aa:+.2f}..{s.q75_aa:+.2f}"
        say(f"| {name} | +{limit:.0f} | {s.n_ab} | {parse.fmt(s.med_ab)} | {s.n_aa} | {iqr} | "
            f"{statistics.median(d for _, d, _, _, _ in full):+.2f} | {out[key]} |")
    say(f"\nVERDICT_CLIP_P2={next(v for v in (FAIL, OPEN, OK) if v in (out['grid'], out['m0']))}")
    if with_p7:
        say(f"VERDICT_CLIP_P7={out['p7']}")


def self_test():
    assert median_ci(range(401)) == (200, 179, 221)
    assert median_ci(range(24)) == (11.5, 6, 17)
    assert [judge_ci(a, b, 1.0, True) for a, b in ((0, 1), (1.1, 2), (0.5, 1.5))] == [OK, FAIL, OPEN]
    assert judge_ci(0, 0.1, 1.0, False) == OPEN
    assert judge_all([OK] * 5, 5) == OK and judge_all([OK] * 4, 5) == OPEN and judge_all([OK] * 5 + [FAIL], 5) == OPEN
    assert judge_all([], 5) == OPEN and judge_all([FAIL] * 5, 5) == FAIL
    assert trimmed_mean([1, 2, 3, 4, 1000]) == 3
    good = [0.1] * 8
    assert judge_clip(parse.summarize([1.9] * 8, good), 2.0) == OK
    assert judge_clip(parse.summarize([2.1] * 8, good), 2.0) == FAIL
    assert judge_clip(parse.summarize([1.0] * 7, good), 2.0) == OPEN
    assert judge_clip(parse.summarize([1.0] * 8, [-9.0, 9.0] * 4), 2.0) == OPEN
    self_test_ci()
    say("SELF_TEST_OK")


def self_test_ci():
    """`report_ci` trên số giả: `ab`, `aa` là chênh % của từng vòng, `busy` là các vòng có tải ngoài."""
    from types import SimpleNamespace

    def verdict(ab, aa=lambda r: 0.1 * (-1) ** r, busy=(), m0=0.3):
        runs, loads = {}, {}
        for r in range(CI_ROUNDS):
            loads[r] = SimpleNamespace(external=1.0 if r in busy else 0.99)
            for n, wobble in ((1, 1.05), (2, 0.95)):  # hai lần lệch 10 %: quy tắc 3 % cũ sẽ loại hết
                for t, grid, small in (("A", 0, 0), ("B", ab(r), m0), ("A2", aa(r), 0)):
                    runs[(r, t, n)] = {"grid": 1e6 * wobble / (1 + grid / 100), "m0": 1e5 * wobble / (1 + small / 100)}
        return report_ci(runs, loads, CI_ROUNDS)

    assert verdict(lambda r: 1.9) == OK
    assert verdict(lambda r: 2.1) == FAIL
    assert verdict(lambda r: 0.0 if r % 2 else 4.0) == OPEN
    assert verdict(lambda r: 1.0, m0=2.1) == FAIL
    assert verdict(lambda r: 1.0, aa=lambda r: 2.5 * (-1) ** r) == OPEN
    assert verdict(lambda r: 1.0, busy=range(6)) == OK
    assert verdict(lambda r: 1.0, busy=range(7)) == OPEN
    assert verdict(lambda r: 9.0 if r < 6 else 1.0, busy=range(6)) == OK


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    if "--self-test" in sys.argv:
        return self_test()
    mode = {"texture": texture, "clip": clip, "clip-p2": lambda: clip(with_p7=False),
            "clip-p2-36": lambda: clip(with_p7=False, ci=True)}[sys.argv[1]]
    say((pathlib.Path(__file__).parent / "commits").read_text())
    say(f"nproc {os.cpu_count()}, ghim lõi {CORES}, smoke {SMOKE}")
    mode()
    say("loadavg cuối", os.getloadavg())
    say("RUN_DONE")


if __name__ == "__main__":
    main()
