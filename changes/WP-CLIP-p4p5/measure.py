"""Đo và kết luận P4, P5 của WP-CLIP theo đăng ký ở `docs/research/clip-p4-p5.md`. Chạy từ gốc repo.

    python3 changes/WP-CLIP-p4p5/measure.py p4 --source <commit>   home1 (lavapipe), cổng tên có "measure"
    python changes/WP-CLIP-p4p5/measure.py p5                      Windows, RTX 5060, qua gpu-run.sh
    python3 changes/WP-CLIP-p4p5/measure.py --self-test            quy tắc kết luận trên số giả

`--smoke` (p4, p5): một vòng ngắn trên adapter phần mềm, kiểm bộ đếm của cảnh, KHÔNG in số đo nào.
"""

import hashlib
import importlib.util
import os
import pathlib
import re
import shutil
import statistics
import subprocess
import sys
from types import SimpleNamespace

HERE = pathlib.Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("beta_run", HERE.parent / "BETA-BUDGETS-perf/run.py")
base = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(base)

SMOKE = "--smoke" in sys.argv
ROUNDS, NEED = 36, 30
P4_PROCESSES = 5
P4_LIMIT = 10.0  # %
P5_LIMIT = 100.0  # µs = 0,1 ms
P5_GPU = "RTX 5060"
SHAPE = {"A": "rounded", "B": "rect", "A2": "rounded"}
EXAMPLE = "crates/macon-engine/examples/clip_budget.rs"
LOG = None


def say(*a):
    """In ra stdout và ghi thêm vào `LOG`, để mất kết nối thì số vẫn còn."""
    if LOG:
        with open(LOG, "a", encoding="utf-8") as f:
            print(*a, file=f)
    try:
        print(*a, flush=True)
    except BrokenPipeError:
        pass


base.say = say


def fields(line):
    """`khoá=giá trị ...` của một dòng; `adapter` là phần còn lại của dòng."""
    head, adapter = line.split(" adapter=", 1)
    out = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", head)}
    return out | {"adapter": adapter.strip()}


def check_scene(rounded, rect, clips, commands):
    """Hai cảnh phải cùng khối lượng; bản bo góc thêm đúng một bản ghi 256 B mỗi clip (P3)."""
    for s in (rounded, rect):
        want = {"primitives": clips * (commands + 1), "batches": clips, "passes": 1, "skipped": 0, "untimed": 0}
        got = {k: s[k] for k in want}
        if got != want:
            raise SystemExit(f"SCENE_CHECK_FAILED {got} != {want}")
    extra = rounded["instance_bytes"] - rect["instance_bytes"]
    if extra != 256 * clips:
        raise SystemExit(f"SCENE_CHECK_FAILED instance_bytes thêm {extra} != {256 * clips}")


def report(name, unit, ab, aa, limit, need=NEED):
    """Trung vị và khoảng tin cậy 95 % theo thứ hạng của chênh A/B và A/A'. Trả kết luận."""
    if len(ab) < need:
        say(f"\n{name}: chỉ {len(ab)} vòng dùng được, cần {need}\nVERDICT_{name}={base.OPEN}")
        return base.OPEN
    m, low, high = base.median_ci(ab)
    cm, cl, ch = base.median_ci(aa)
    verdict = base.judge_ci(low, high, limit, -limit <= cl and ch <= limit)
    say(f"\n| số đo | ngưỡng | vòng dùng | trung vị A/B | KTC A/B | trung vị A/A' | KTC A/A' | kết luận |\n"
        f"|---|---:|---:|---:|---:|---:|---:|---|\n"
        f"| {name}, {unit} | +{limit:g} | {len(ab)} | {m:+.2f} | {low:+.2f}..{high:+.2f} | {cm:+.2f} | "
        f"{cl:+.2f}..{ch:+.2f} | {verdict} |\n\nVERDICT_{name}={verdict}")
    return verdict


def build():
    """Dựng ví dụ ở bản release, in sha256 của nguồn và của tệp chạy."""
    p = subprocess.run(["cargo", "build", "--release", "--locked", "-p", "macon-engine", "--example", "clip_budget"],
                       capture_output=True, text=True, encoding="utf-8", errors="replace")
    if p.returncode != 0:
        say(p.stderr[-6000:])
        raise SystemExit(3)
    exe = pathlib.Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve() / "release/examples/clip_budget"
    if os.name == "nt":
        exe = exe.with_suffix(".exe")
    for path in (pathlib.Path(EXAMPLE), HERE / "measure.py", exe):
        say(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path.name}")
    return str(exe)


def p4():
    say("source", sys.argv[sys.argv.index("--source") + 1])
    exe = build()
    base.wait_idle()
    say("loadavg", os.getloadavg(), "ghim lõi", base.CORES)
    rounds, processes = (1, 1) if SMOKE else (ROUNDS, P4_PROCESSES)
    runs, loads, seen_scene, adapters = {}, {}, {}, set()
    for r in range(rounds):
        seen = dict.fromkeys(SHAPE, 0)
        with base.Load() as load:
            for t in base.parse.schedule(r):
                seen[t] += 1
                enc, up = [], []
                for _ in range(processes):
                    v = fields(base.run([exe, "p4", SHAPE[t], "--software"], r"(P4 .*)")[0])
                    if v["n"] != 30 or "llvmpipe" not in v["adapter"]:
                        raise SystemExit(f"RUN_CHECK_FAILED {v['n']} {v['adapter']}")
                    enc.append(v["encode_ns"])
                    up.append(v["upload_ns"])
                    seen_scene[SHAPE[t]] = v
                    if len(seen_scene) == 2:
                        check_scene(seen_scene["rounded"], seen_scene["rect"], 200, 10)
                    adapters.add(v["adapter"])
                runs[(r, t, seen[t])] = {"encode": base.trimmed_mean(enc), "upload": base.trimmed_mean(up)}
        loads[r] = load
        say(f"vòng {r} xong, {load.seconds:.0f} s, tải_ngoài {load.external:.3f}")
    say("adapter", *adapters)
    if SMOKE:
        return
    say("\n| vòng | lần | tải_ngoài | encode µs | upload µs |\n|---:|---|---:|---:|---:|")
    for (r, t, n), v in runs.items():
        say(f"| {r} | {t}.{n} | {loads[r].external:.3f} | {v['encode'] / 1e3:.2f} | {v['upload'] / 1e3:.2f} |")
    p4_verdict(runs, loads)


def p4_verdict(runs, loads):
    def deltas(y, key):
        return [d for r, d, *_ in base.parse.compare(runs, loads, sorted(loads), "A", y, key)
                if not base.parse.loaded(loads[r])]

    verdict = report("P4", "encode_ns %", deltas("B", "encode"), deltas("A2", "encode"), P4_LIMIT)
    up = deltas("B", "upload")
    if up:
        m, low, high = base.median_ci(up)
        say(f"Tham khảo, không xét: upload_ns A/B {m:+.2f} %, KTC {low:+.2f}..{high:+.2f} %")
    return verdict


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True, encoding="utf-8").stdout.strip()


def gpu_state():
    """Trạng thái card để đọc kèm, không dùng để loại vòng."""
    if SMOKE or not shutil.which("nvidia-smi"):
        return
    p = subprocess.run(["nvidia-smi", "--query-gpu=name,driver_version,pstate,clocks.gr,clocks.mem,utilization.gpu",
                        "--format=csv"], capture_output=True, text=True)
    say(p.stdout.strip())


def p5():
    if not SMOKE:
        if git("status", "--porcelain", "--untracked-files=no"):
            raise SystemExit("DIRTY_TREE: chỉ đo trên cây đã commit")
        say("source", git("rev-parse", "HEAD"))
    exe = build()
    gpu_state()
    rows = []
    for r in range(1 if SMOKE else ROUNDS):
        order = base.parse.schedule(r)
        cmd = [exe, "p5", *(SHAPE[t] for t in order), *(["--software"] if SMOKE else [])]
        p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", timeout=600)
        blocks = [fields(line) for line in p.stdout.splitlines() if line.startswith("P5 ")]
        if p.returncode != 0 or len(blocks) != len(order):
            raise SystemExit(f"RUN_FAILED rc={p.returncode}, {len(blocks)} khối\n{p.stderr[-3000:]}")
        values = {t: [] for t in SHAPE}
        for i, (t, b) in enumerate(zip(order, blocks)):
            if b["block"] != i or b["rounded"] != (t != "B") or b["n"] < 108:
                raise SystemExit(f"RUN_CHECK_FAILED vòng {r} khối {i}: {b['block']} {b['rounded']} n={b['n']}")
            if not SMOKE and P5_GPU not in b["adapter"]:
                raise SystemExit(f"ADAPTER_CHECK_FAILED {b['adapter']}")
            values[t].append(b["gpu_ns"] / 1e3)
        check_scene(blocks[order.index("A")], blocks[order.index("B")], 20, 1)
        rows.append(values)
        say(f"vòng {r} xong")
    say("adapter", blocks[0]["adapter"])
    gpu_state()
    if SMOKE:
        return
    say("\n| vòng | A bo góc µs | B chữ nhật µs | A' µs |\n|---:|---|---|---|")
    for r, v in enumerate(rows):
        say(f"| {r} | " + " | ".join(", ".join(f"{x:.2f}" for x in v[t]) for t in SHAPE) + " |")
    p5_verdict(rows)


def p5_verdict(rows):
    ab, aa = ([statistics.mean(v["A"]) - statistics.mean(v[y]) for v in rows] for y in ("B", "A2"))
    return report("P5", "GPU thêm µs", ab, aa, P5_LIMIT, ROUNDS)


def self_test():
    ok, fail, unsure = base.OK, base.FAIL, base.OPEN

    def v4(ab, aa=lambda r: 0.1 * (-1) ** r, busy=()):
        runs, loads = {}, {}
        for r in range(ROUNDS):
            loads[r] = SimpleNamespace(external=1.0 if r in busy else 0.5)
            for n in (1, 2):
                for t, d in (("A", 0), ("B", ab(r)), ("A2", aa(r))):
                    runs[(r, t, n)] = dict.fromkeys(("encode", "upload"), 1e6 / (1 + d / 100))
        return p4_verdict(runs, loads)

    assert v4(lambda r: 9.9) == ok
    assert v4(lambda r: 10.1) == fail
    assert v4(lambda r: 5.0 if r % 2 else 15.0) == unsure
    assert v4(lambda r: 1.0, aa=lambda r: 11.0 * (-1) ** r) == unsure
    assert v4(lambda r: 50.0 if r < 6 else 1.0, busy=range(6)) == ok
    assert v4(lambda r: 1.0, busy=range(7)) == unsure

    def v5(ab, aa=lambda r: 0.0, rounds=ROUNDS):
        return p5_verdict([{"A": [500.0, 500.0], "B": [500.0 - ab(r)] * 2, "A2": [500.0 - aa(r)] * 2}
                           for r in range(rounds)])

    assert v5(lambda r: 99.0) == ok
    assert v5(lambda r: 101.0) == fail
    assert v5(lambda r: 50.0 if r % 2 else 150.0) == unsure
    assert v5(lambda r: 1.0, aa=lambda r: 101.0) == unsure
    assert v5(lambda r: 1.0, rounds=ROUNDS - 1) == unsure

    line = "P5 block=0 rounded=1 gpu_ns=7 n=120 primitives=40 batches=20 passes=1 instance_bytes=9 skipped=0 untimed=0 " \
           "adapter=NVIDIA GeForce RTX 5060 (x=1)"
    good = fields(line)
    assert good["gpu_ns"] == 7 and P5_GPU in good["adapter"] and "x" not in good
    check_scene(good | {"instance_bytes": 9 + 5120}, good, 20, 1)
    for bad in ({"batches": 19}, {"skipped": 1}, {"instance_bytes": 9}):
        try:
            check_scene(good | {"instance_bytes": 9 + 5120} | bad, good, 20, 1)
        except SystemExit:
            continue
        raise AssertionError(bad)
    say("SELF_TEST_OK")


def main():
    global LOG
    sys.stdout.reconfigure(encoding="utf-8")
    if "--self-test" in sys.argv:
        return self_test()
    mode = {"p4": p4, "p5": p5}[sys.argv[1]]
    if not SMOKE and sys.argv[1] == "p4":
        LOG = pathlib.Path.cwd() / "clip-p4.log"
    say(f"{sys.argv[1]} smoke={SMOKE}")
    mode()
    say("RUN_DONE")


if __name__ == "__main__":
    main()
