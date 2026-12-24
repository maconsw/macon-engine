"""Đo N-1 (`n1-exe`, `n1-test`), N-2 (`n2`) và thời gian từng pha (`phases`) theo đăng ký ở `changes/WP-LAYER.md`, nhật ký layer-b4r.

Dùng (từ gốc cây do prepare.py dựng): python3 kit/run.py <n1-exe|n1-test|n2|phases> [--smoke]
     python3 changes/WP-LAYER-perf/run.py --self-test
`--smoke`: ít lượt, không chờ máy rảnh, KHÔNG in số đo. Lịch, khoảng tin cậy và kết luận dùng nguyên hàm của
`changes/BETA-BUDGETS-perf/run.py` (ở đây là `bb`) và `changes/WP-MSAA-perf/parse.py`; quy tắc là của `clip-p2-36`.
Mỗi lượt có thư mục riêng `~/macon-results/<tên cổng>-<loại>-<giờ>/`, ngoài `~/macon-build` vì remote-check.sh xoá `target/` khi
nối lại, xoá cả cây khi gửi lại cùng tên, và dọn cây cũ hơn 3 giờ. Trong đó: `bin/` (bản đang đo, xoá khi lượt xong), `raw.jsonl`
(số thô, thêm một dòng sau MỖI vòng) và `run.log` (mọi dòng in ra).
"""
import hashlib
import json
import os
import pathlib
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
if not (HERE / "bb.py").exists():  # chạy từ repo (--self-test)
    sys.path[:0] = [str(HERE.parent / "WP-MSAA-perf"), str(HERE.parent / "BETA-BUDGETS-perf")]
    sys.path.remove(str(HERE))
    import run as bb  # noqa: E402
else:
    import bb  # noqa: E402
import parse  # noqa: E402

SMOKE = bb.SMOKE
SCENES = ("direct", "s0")
KEYS = [(s, k) for s in SCENES for k in ("encode", "render")]
LIMIT = 2.0
ROUNDS, PROCESSES, NEED = (1, 2, 1) if SMOKE else (36, 15, 30)
TEST = "gpu::layer_plan_tests::s20_measure::measure"
N2_SCENES = ("s20", "s20flat", "s40", "s40flat", "direct")
N2_LIMIT_US, N2_CONTROL_US, N2_RATIO, N2_CONTROL_RATIO = 10.0, 0.5, 1.25, 0.05
PHASE_SCENES = ("r0", "r400", "r1600", "r6400")
OUT = None  # thư mục kết quả của lượt, do main() tạo


def say(*a):
    """In ra stdout và `run.log`: mất kết nối ssh thì lượt đo vẫn chạy hết và còn số."""
    if OUT:
        with open(OUT / "run.log", "a", encoding="utf-8") as f:
            print(*a, file=f)
    try:
        print(*a, flush=True)
    except BrokenPipeError:
        pass


bb.say = say


def save_round(out, r, load, runs, processes):
    """Thêm một dòng JSON cho vòng `r`: số của từng lần chạy (đúng số `report` dùng) và của từng tiến trình. `--smoke` ghi null."""
    def plain(v):
        return {" ".join(k): None if SMOKE else x for k, x in v.items()}

    row = {"round": r, "external": load.external, "seconds": load.seconds,
           "runs": {f"{t}.{n}": plain(v) for (q, t, n), v in runs.items() if q == r},
           "processes": {f"{t}.{n}": [plain(v) for v in vs] for (t, n), vs in processes.items()}}
    with open(out / "raw.jsonl", "a", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(row) + "\n")
        f.flush()
        os.fsync(f.fileno())


def build(tree, kind):
    where = bb.TOP / tree
    env = dict(os.environ, CARGO_TARGET_DIR=str(bb.TOP / "target" / tree), CARGO_TERM_COLOR="never",
               CARGO_BUILD_JOBS="3" if SMOKE else "8")
    base = ["--release", "--locked", "-p", "macon-engine"]
    cmd = (["cargo", "test", *base, "--lib", "--no-run"] if kind == "test"
           else ["cargo", "build", *base, "--example", "layer_probe"])
    p = subprocess.run(cmd, cwd=where, env=env, capture_output=True, text=True)
    if p.returncode != 0:
        say(p.stderr[-6000:])
        raise SystemExit(3)
    if f"({where}/crates/macon-engine)" not in p.stderr:
        raise SystemExit(f"TREE_CHECK_FAILED {tree}: cargo không biên dịch {where}")
    exe = (where / re.search(r"Executable unittests src/lib\.rs \((.*)\)", p.stderr).group(1) if kind == "test"
           else bb.TOP / "target" / tree / "release/examples/layer_probe")
    sha = hashlib.sha256(exe.read_bytes()).hexdigest()
    copy = OUT / "bin" / tree
    shutil.copy2(exe, copy)
    if hashlib.sha256(copy.read_bytes()).hexdigest() != sha:
        raise SystemExit(f"COPY_FAILED {tree}")
    say(f"{sha}  {tree} {kind}")
    return str(copy)


def build_all(trees, kind):
    with ThreadPoolExecutor(len(trees)) as pool:
        exe = dict(zip(trees, pool.map(lambda t: build(t, kind), trees)))
    say(f"BIN_READY {OUT / 'bin'}")
    return exe


def one(exe, kind):
    """Một tiến trình đo (bản test: một tiến trình mỗi cảnh) -> `{(cảnh, số đo): trung vị ns}`."""
    out = {}
    if kind == "exe":
        found = bb.run([exe, "50", *SCENES], "(?s)" + r".*?".join(
            rf"PROBE scene={s} encode=(\d+) upload=\d+ render=(\d+) n=50 adapter=llvmpipe" for s in SCENES))
        return dict(zip(KEYS, map(int, found)))
    for s in SCENES:
        for k, v in scene(exe, s, ("encode", "render"), frames=17, warmup=20).items():
            out[(s, k)] = v
    return out


def scene(exe, s, kinds, frames, warmup):
    """Một tiến trình của bản test đo cảnh `s` -> `{số đo: trung vị ns của 3 × frames khung}`."""
    bb.ENV.update(S20_SCENE=s, S20_FRAMES=str(frames), S20_WARMUP=str(warmup))
    raw = bb.run([exe, "--exact", TEST, "--ignored", "--nocapture", "--test-threads=1"], r"(?s)(S20RAW.*)")[0]
    out = {}
    for k in kinds:
        rows = re.findall(rf"S20RAW scene={s} luot=\d kind={k} ns=([\d,]+)", raw)
        if len(rows) != 3 or "adapter=llvmpipe" not in raw:
            raise SystemExit(f"RUN_FAILED {s} {k}: {len(rows)} dòng")
        out[k] = statistics.median(int(x) for row in rows for x in row.split(","))
    return out


def n1(kind):
    exe = build_all(("A", "B", "A2"), kind)
    lock = bb.smoke_lock()  # noqa: F841 (giữ tới hết hàm)
    bb.wait_idle()
    runs, loads = {}, {}
    for r in range(ROUNDS):
        seen, processes = dict.fromkeys(exe, 0), {}
        with bb.Load() as load:
            for t in parse.schedule(r):
                seen[t] += 1
                got = processes[t, seen[t]] = [one(exe[t], kind) for _ in range(PROCESSES)]
                runs[(r, t, seen[t])] = {k: bb.trimmed_mean([g[k] for g in got]) for k in KEYS}
        loads[r] = load
        save_round(OUT, r, load, runs, processes)
        say(f"vòng {r} xong, {load.seconds:.0f} s, tải_ngoài {load.external:.3f}")
    if not SMOKE:
        report(kind, runs, loads)


def report(kind, runs, loads):
    head = " | ".join(f"{s} {k}" for s, k in KEYS)
    say(f"\n### Số của từng lần chạy (µs)\n\n| vòng | lần | tải_ngoài | {head} |\n|---:|---|---:|" + "---:|" * 4)
    for (r, t, n), v in runs.items():
        say(f"| {r} | {t}.{n} | {loads[r].external:.3f} | " + " | ".join(f"{v[k] / 1e3:.2f}" for k in KEYS) + " |")
    return conclude(kind, runs, loads)


def conclude(kind, runs, loads):
    """Quy tắc `clip-p2-36`: chỉ loại vòng vì tải; xét khoảng tin cậy 95 % của trung vị, đối chứng A/A' nằm trọn trong ± trần."""
    say("\n| số đo | vòng dùng | trung vị A/B % | KTC A/B % | trung vị A/A' % | KTC A/A' % | main → nhánh µs | kết luận |\n"
        "|---|---:|---:|---:|---:|---:|---|---|")
    verdicts = []
    for key in KEYS:
        ab, aa = ([d for r, d, _, _, _ in parse.compare(runs, loads, range(ROUNDS), "A", y, key) if not parse.loaded(loads[r])]
                  for y in ("B", "A2"))
        if len(ab) < NEED:
            verdicts.append(bb.OPEN)
            say(f"| {' '.join(key)} | {len(ab)} | — | — | — | — | — | {bb.OPEN} |")
            continue
        (m, low, high), (cm, cl, ch) = bb.median_ci(ab), bb.median_ci(aa)
        verdicts.append(bb.judge_ci(low, high, LIMIT, -LIMIT <= cl and ch <= LIMIT))
        mid = {t: statistics.median(v[key] for (_, u, _), v in runs.items() if u == t) / 1e3 for t in "AB"}
        say(f"| {' '.join(key)} | {len(ab)} | {m:+.2f} | {low:+.2f}..{high:+.2f} | {cm:+.2f} | {cl:+.2f}..{ch:+.2f} | "
            f"{mid['B']:.1f} → {mid['A']:.1f} | {verdicts[-1]} |")
    say(f"\nVERDICT_N1_{kind.upper()}={worst(verdicts)}")
    return worst(verdicts)


def n2():
    exe = build_all(("A", "A2"), "test")
    lock = bb.smoke_lock()  # noqa: F841 (giữ tới hết hàm)
    bb.wait_idle()
    runs, loads = {}, {}
    for r in range(ROUNDS):
        seen, processes = dict.fromkeys(exe, 0), {}
        with bb.Load() as load:
            for t in (("A", "A2", "A2", "A"), ("A2", "A", "A", "A2"))[r % 2]:
                seen[t] += 1
                got = {s: [] for s in N2_SCENES}
                for p in range(PROCESSES):
                    at = p % len(N2_SCENES)
                    for s in N2_SCENES[at:] + N2_SCENES[:at]:
                        got[s].append(scene(exe[t], s, ("cpu", "encode", "upload"), frames=7, warmup=8))
                runs[(r, t, seen[t])] = {(s, k): bb.trimmed_mean([g[k] for g in v]) / 1e3
                                         for s, v in got.items() for k in v[0]}
                processes[t, seen[t]] = [{(s, k): x for s in N2_SCENES for k, x in got[s][p].items()} for p in range(PROCESSES)]
        loads[r] = load
        save_round(OUT, r, load, runs, processes)
        say(f"vòng {r} xong, {load.seconds:.0f} s, tải_ngoài {load.external:.3f}")
    if not SMOKE:
        report_n2(runs, loads)


def per_layer(v):
    """(c20, c40 / c20, (S20 − S20-thẳng) / 20, encode S20 so S20-phẳng %) từ số µs của một cây trong một vòng."""
    c20 = (v["s20", "cpu"] - v["s20flat", "cpu"]) / 20
    c40 = (v["s40", "cpu"] - v["s40flat", "cpu"]) / 40
    return (c20, c40 / c20, (v["s20", "cpu"] - v["direct", "cpu"]) / 20,
            (v["s20", "encode"] / v["s20flat", "encode"] - 1) * 100)


def report_n2(runs, loads):
    keys = [(s, k) for s in N2_SCENES for k in ("cpu", "encode", "upload")]
    say("\n### Số của từng lần chạy (µs)\n\n| vòng | lần | tải_ngoài | " + " | ".join(f"{s} {k}" for s, k in keys)
        + " |\n|---:|---|---:|" + "---:|" * len(keys))
    for (r, t, n), v in runs.items():
        say(f"| {r} | {t}.{n} | {loads[r].external:.3f} | " + " | ".join(f"{v[k]:.2f}" for k in keys) + " |")
    used = [r for r in range(ROUNDS) if not parse.loaded(loads[r])]
    if len(used) < NEED:
        say(f"\nchỉ {len(used)} vòng dùng được\nVERDICT_N2={bb.OPEN}")
        return bb.OPEN
    mean = {(r, t): {k: statistics.mean(runs[(r, t, n)][k] for n in (1, 2)) for k in keys} for r in used for t in ("A", "A2")}
    a, a2 = ([per_layer(mean[(r, t)]) for r in used] for t in ("A", "A2"))
    say("\n| số đo | vòng dùng | trung vị | KTC 95 % | KTC A − A' | trần | kết luận |\n|---|---:|---:|---:|---:|---:|---|")
    verdicts = []
    for i, name, limit, control in ((0, "N-2a µs mỗi lớp, 20 lớp", N2_LIMIT_US, N2_CONTROL_US),
                                    (1, "N-2b mỗi lớp 40 / 20", N2_RATIO, N2_CONTROL_RATIO),
                                    (2, "S20 − S20-thẳng, µs mỗi lớp", None, None),
                                    (3, "encode S20 so S20-phẳng % (trần cũ +20)", None, None)):
        m, low, high = bb.median_ci([x[i] for x in a])
        _, cl, ch = bb.median_ci([x[i] - y[i] for x, y in zip(a, a2)])
        verdict = "chỉ báo số"
        if limit is not None:
            verdict = bb.judge_ci(low, high, limit, -control <= cl and ch <= control)
            verdicts.append(verdict)
        say(f"| {name} | {len(used)} | {m:.3f} | {low:.3f}..{high:.3f} | {cl:+.3f}..{ch:+.3f} | {limit or '—'} | {verdict} |")
    say(f"\nVERDICT_N2={worst(verdicts)}")
    return worst(verdicts)


def worst(verdicts):
    return next(v for v in (bb.FAIL, bb.OPEN, bb.OK) if v in verdicts)


def phases():
    """Chẩn đoán, không kết luận: trung vị từng pha của main (B), nhánh (A), nhánh không giữ `Vec` (C)."""
    exe = build_all(("A", "B", "C"), "exe")
    lock = bb.smoke_lock()  # noqa: F841
    bb.wait_idle()
    got = {}
    with bb.Load() as load:
        for r in range(1 if SMOKE else 10):
            for t in ("ABC", "CBA", "BCA", "ACB")[r % 4]:
                rows = bb.run([exe[t], "60", *PHASE_SCENES], "(?s)" + r".*?".join(
                    rf"PROBE scene={s} (encode=\d+ upload=\d+ render=\d+) .*?PHASES scene={s} ([^\n]*)"
                    for s in PHASE_SCENES))
                for i, s in enumerate(PHASE_SCENES):
                    for k, v in re.findall(r"(\w+)=(\d+)", rows[2 * i] + " " + rows[2 * i + 1]):
                        got.setdefault((s, k), {}).setdefault(t, []).append(int(v))
    if SMOKE:
        return
    say(f"tải_ngoài {load.external:.3f}\n\n| hình | pha | main µs | nhánh µs | không giữ Vec µs | nhánh − main | "
        "không giữ − main | A lớn nhất − nhỏ nhất |\n|---:|---|---:|---:|---:|---:|---:|---:|")
    for (s, k), v in got.items():
        m = {t: statistics.median(xs) / 1e3 for t, xs in v.items()}
        say(f"| {s[1:]} | {k} | {m['B']:.2f} | {m['A']:.2f} | {m['C']:.2f} | {m['A'] - m['B']:+.2f} | {m['C'] - m['B']:+.2f} | "
            f"{(max(v['A']) - min(v['A'])) / 1e3:.2f} |")


def self_test():
    def verdict(ab, aa=lambda r: 0.1 * (-1) ** r, busy=(), last=None):
        """`ab`, `aa`: chênh % từng vòng; `busy`: các vòng có tải ngoài; `last`: chênh % riêng của số đo cuối."""
        runs, loads = {}, {}
        for r in range(ROUNDS):
            loads[r] = type("L", (), {"external": 1.0 if r in busy else 0.99})()
            for n, wobble in ((1, 1.05), (2, 0.95)):  # hai lần lệch 10 %: quy tắc 3 % cũ sẽ loại hết
                for t, d in (("A", 0), ("B", ab(r)), ("A2", aa(r))):
                    v = dict.fromkeys(KEYS, 1e6 * wobble / (1 + d / 100))
                    if t == "B" and last is not None:
                        v[KEYS[-1]] = 1e6 * wobble / (1 + last / 100)
                    runs[(r, t, n)] = v
        return report("self", runs, loads)

    assert verdict(lambda r: 1.9) == bb.OK
    assert verdict(lambda r: -9.0) == bb.OK
    assert verdict(lambda r: 2.1) == bb.FAIL
    assert verdict(lambda r: 1.0, last=2.1) == bb.FAIL
    assert verdict(lambda r: 0.0 if r % 2 else 4.0) == bb.OPEN
    assert verdict(lambda r: 1.0, aa=lambda r: 2.5 * (-1) ** r) == bb.OPEN
    assert verdict(lambda r: 9.0 if r < 6 else 1.0, busy=range(6)) == bb.OK
    assert verdict(lambda r: 1.0, busy=range(7)) == bb.OPEN
    def verdict_n2(c20, c40, a2=lambda r: (0.0, 0.0), busy=()):
        """`c20`, `c40`: µs mỗi lớp theo vòng; `a2`: phần A' lệch thêm của hai số đó; `busy`: vòng có tải ngoài."""
        runs, loads = {}, {}
        for r in range(ROUNDS):
            loads[r] = type("L", (), {"external": 1.0 if r in busy else 0.99})()
            for t in ("A", "A2"):
                d20, d40 = a2(r) if t == "A2" else (0.0, 0.0)
                cpu = {"direct": 100.0, "s20flat": 150.0, "s40flat": 300.0,
                       "s20": 150.0 + 20 * (c20(r) + d20), "s40": 300.0 + 40 * (c40(r) + d40)}
                for n, wobble in ((1, 1.0), (2, -1.0)):  # hai lần lệch nhau, trung bình giữ nguyên
                    runs[(r, t, n)] = {(s, k): x + wobble for s, x in cpu.items() for k in ("cpu", "encode", "upload")}
        return report_n2(runs, loads)

    assert verdict_n2(lambda r: 9.9, lambda r: 9.9) == bb.OK
    assert verdict_n2(lambda r: 10.1, lambda r: 10.1) == bb.FAIL
    assert verdict_n2(lambda r: 8.0, lambda r: 9.9) == bb.OK
    assert verdict_n2(lambda r: 8.0, lambda r: 10.2) == bb.FAIL
    assert verdict_n2(lambda r: 9.0 if r % 2 else 11.0, lambda r: 9.0) == bb.OPEN
    assert verdict_n2(lambda r: 8.0, lambda r: 8.0, a2=lambda r: (0.6 * (-1) ** r,) * 2) == bb.OPEN
    assert verdict_n2(lambda r: 8.0, lambda r: 8.0, a2=lambda r: (0.0, 0.5 * (-1) ** r)) == bb.OPEN
    assert verdict_n2(lambda r: 99.0 if r < 6 else 8.0, lambda r: 8.0, busy=range(6)) == bb.OK
    assert verdict_n2(lambda r: 8.0, lambda r: 8.0, busy=range(7)) == bb.OPEN

    with tempfile.TemporaryDirectory() as tmp:
        tmp, load = pathlib.Path(tmp), type("L", (), {"external": 0.5, "seconds": 2.0})()
        runs = {(r, "A", 1): {("s0", "encode"): r + 1 / 3} for r in range(2)}
        for r in range(2):
            save_round(tmp, r, load, runs, {("A", 1): [{("s0", "encode"): 7}, {("s0", "encode"): 8}]})
            rows = [json.loads(x) for x in (tmp / "raw.jsonl").read_text(encoding="utf-8").splitlines()]
            assert len(rows) == r + 1  # có trên đĩa ngay sau vòng
        assert rows[1] == {"round": 1, "external": 0.5, "seconds": 2.0, "runs": {"A.1": {"s0 encode": 1 + 1 / 3}},
                           "processes": {"A.1": [{"s0 encode": 7}, {"s0 encode": 8}]}}
    say("SELF_TEST_OK")


def main():
    global OUT
    sys.stdout.reconfigure(encoding="utf-8")
    if "--self-test" in sys.argv:
        return self_test()
    mode = {"n1-exe": lambda: n1("exe"), "n1-test": lambda: n1("test"), "n2": n2, "phases": phases}[sys.argv[1]]
    OUT = pathlib.Path.home() / "macon-results" / f"{bb.TOP.name}-{sys.argv[1]}-{time.strftime('%Y%m%d-%H%M%S')}"
    (OUT / "bin").mkdir(parents=True)
    say(f"RESULTS {OUT}")
    say((HERE / "commits").read_text())
    say(f"ghim lõi {bb.CORES}, vòng {ROUNDS}, tiến trình {PROCESSES}, smoke {SMOKE}")
    mode()
    say("loadavg cuối", os.getloadavg())
    shutil.rmtree(OUT / "bin")
    say("RUN_DONE")


if __name__ == "__main__":
    main()
