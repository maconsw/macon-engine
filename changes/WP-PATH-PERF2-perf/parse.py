"""Đọc log của `run.sh` (WP-PATH-PERF2 mục 7.2) và kết luận theo ngưỡng đăng ký ở `rules.py`.

  parse.py --report  <log>                                   kiểm một log và in số (không kết luận nghiệm thu)
  parse.py --verdict <log1> <log2> <probe.log> <b9-1.log> <b9-2.log>   T1..T6 của hai lượt ABBA, một lượt probe và hai lượt
                                                             ABBA `Off` của kit b9 (T6) trên cùng cặp cây
Mã thoát: 0 khi ĐẠT (hay log đọc được, `--report`), 1 KHÔNG ĐẠT, 4 CHƯA ĐỦ DỮ LIỆU, 2 dữ liệu sai.

Quy tắc một khoá (7.2): ĐẠT nếu trung vị A/B qua vòng sạch ≤ ngưỡng ở cả hai lượt; KHÔNG ĐẠT nếu trung vị và nhỏ nhất đều >
ngưỡng ở cả hai; còn lại CHƯA ĐỦ DỮ LIỆU. Chỗ kế hoạch để ngỏ, chốt ở đây trước khi đo:
- vòng sạch của một khoá: hai lần chạy cùng nhãn lệch ≤ 3 % trên p50 thô của cảnh VÀ của nền, `tải_ngoài` < 1,0;
- mỗi lượt cần ít nhất `MIN_CLEAN` vòng sạch, dưới đó là CHƯA ĐỦ DỮ LIỆU;
- vòng có Δ của B ≤ 0 (cảnh không đắt hơn nền) không cho tỉ số: tính là vòng nhiễm;
- A/A' chỉ in, không vào kết luận.
Ảnh chụp tải, KIT_META và quy tắc máy yên là của `changes/WP-PATH-perf/parse.py` (nạp, không chép).
"""
import contextlib
import hashlib
import importlib.util
import os
import re
import statistics
import sys
from fractions import Fraction

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import rules  # noqa: E402

_spec = importlib.util.spec_from_file_location("wp_path_b9_parse", os.path.join(HERE, "..", "WP-PATH-perf", "parse.py"))
b9 = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(b9)
DataError, PASS, FAIL, INSUFFICIENT = b9.DataError, b9.PASS, b9.FAIL, b9.INSUFFICIENT
PENDING = "CHỜ f2"
EXIT = {PASS: 0, FAIL: 1, INSUFFICIENT: 4, PENDING: 4}

# Cùng danh sách, cùng thứ tự với `KIT_FILES` của run.sh (test_parse.py so hai bên).
KIT_FILES = ["bench.rs", "parse.py", "pins.txt", "prepare.sh", "probe_chart.rs", "rules.py", "run.sh", "tree.sh"] + [
    f"../WP-PATH-perf/{n}" for n in ("inputs.py", "parse.py", "prepare.sh", "run.sh")]
STILL = ["base", "H1", "H2", "H3", "base4", "H4"]
TIME_KEYS = [f"hit:{s}" for s in STILL] + ["miss:empty", "miss:stroke1k", "miss:stroke10k", "scroll:S1"]
GPU_KEYS = [f"gpu:{s}" for s in ("H1", "H2", "H3", "H4", "S1")]
COUNT_SCENES = STILL + ["S1"]
FIELDS = {
    "start": {"round": "int", "adapter": "text"},
    "count": dict.fromkeys(["frame", "instance_bytes", "buffers", "batches", "encode_ns", "upload_ns", "frame_ns"], "int")
    | {"scene": "text"},
    "time": {"key": "text", "frames": "int", "instance_bytes": "range", "buffers": "range", "encode_ns": "int",
             "upload_ns": "int", "both_ns": "int"},
    "gpu": {"key": "text", "frames": "int", "samples": "int", "gpu_ns": "int"},
}
STAGE_LINE = re.compile(r"^P2_STAGE kind=(abba|trial|probe) a=(base|lone|store) b=(base|-)$")
PROBE_LINE = re.compile(r"^PROBE2 case=(\S+) result=(ok|err) verts=(\S+) indices=(\S+) units=([0-9]+) u_full=(\S+) "
                        r"reps=([0-9]+) ns_median_x2=([0-9]+)$")
UINT = re.compile(r"[0-9]+")
RANGE = re.compile(r"([0-9]+)\.\.([0-9]+)")


def own_kit_hash():
    lines = []
    for name in KIT_FILES:
        with open(os.path.join(HERE, name), "rb") as f:
            lines.append(f"{name} {hashlib.sha256(f.read()).hexdigest()}\n")
    return hashlib.sha256("".join(lines).encode()).hexdigest()


@contextlib.contextmanager
def this_kit():
    """`b9.check_meta` so `kit=` của log với băm của kit này thay vì của kit b9."""
    old, b9.own_kit_hash = b9.own_kit_hash, own_kit_hash
    try:
        yield
    finally:
        b9.own_kit_hash = old


def fields(where, section, text):
    want, out = FIELDS[section], {}
    for item in text.split():
        k, eq, v = item.partition("=")
        if not eq or k not in want or k in out:
            raise DataError(f"{where}: P2 {section}: mục lạ, lặp hay sai dạng {item!r}")
        if want[k] == "int" and UINT.fullmatch(v):
            out[k] = int(v)
        elif want[k] == "range" and (m := RANGE.fullmatch(v)):
            out[k] = (int(m.group(1)), int(m.group(2)))
        elif want[k] == "text" and v:
            out[k] = v
        else:
            raise DataError(f"{where}: P2 {section}: {k}={v!r} sai dạng")
    if missing := [k for k in want if k not in out]:
        raise DataError(f"{where}: P2 {section}: thiếu {', '.join(missing)}")
    return out


class Log:
    """Một log đã kiểm: `meta`, `kind`, `stage`, `loads[vòng]`, `runs[(vòng, nhãn, lần)]` (abba) hay `probe[vòng]`."""

    def __init__(self, path, mode):
        self.path, self.mode = path, mode
        with this_kit():
            meta = b9.read_meta(path)
            rounds = int(meta["rounds"]) if meta else 0
            self.meta = b9.check_meta(path, mode, ("Off",) if mode == "abba" else ("path",), rounds)
        self.rounds, self.snaps, self.runs, self.probe, self.stage = rounds, {}, {}, {}, None
        clk = self._read()
        for r in range(rounds):
            if set(self.snaps.get(r, {})) != {"start", "done"}:
                raise DataError(f"{path}:1: vòng {r}: thiếu ảnh chụp")
            a, z = self.snaps[r]["start"], self.snaps[r]["done"]
            if z.uptime <= a.uptime or any(y < x for x, y in zip(a.cpu + a.tree, z.cpu + z.tree)):
                raise DataError(f"{path}:{z.line}: vòng {r}: ảnh chụp done lùi so với start")
        if set(self.snaps) != set(range(rounds)) or clk is None or self.stage is None:
            raise DataError(f"{path}:1: thừa vòng, thiếu CLK_TCK hay thiếu P2_STAGE")
        b9.check_snapshots(path, self.snaps, clk, rounds)
        b9.machine_check(path, self.snaps)
        self.loads = {r: b9.round_load(self.snaps[r], clk[0]) for r in range(rounds)}
        self._complete()

    def _read(self):
        clk = now = current = None
        with b9.read_text(self.path) as f:
            for n, raw in enumerate(f, 1):
                line, where = raw.rstrip("\n"), f"{self.path}:{n}"
                if line.startswith(("RUN_FAILED", "RUN_TIMEOUT")):
                    raise DataError(f"{where}: {line}")
                if m := b9.CLK_LINE.match(line):
                    if clk:
                        raise DataError(f"{where}: CLK_TCK lặp lại")
                    clk = (int(m.group(1)), n)
                elif line.startswith("P2_STAGE"):
                    m = STAGE_LINE.match(line)
                    if not m or self.stage:
                        raise DataError(f"{where}: P2_STAGE sai dạng hay lặp lại")
                    self.kind, self.stage = m.group(1), m.group(2)
                elif m := b9.SNAP_PREFIX.match(line):
                    now, current = self._snap(where, n, line, now), None
                elif m := b9.HEAD.match(line):
                    key = (int(m.group(1)), m.group(2), int(m.group(3)))
                    if self.mode != "abba" or key[0] != now or key in self.runs:
                        raise DataError(f"{where}: lần chạy sai chỗ hay lặp lại")
                    want = b9.schedule(now)
                    seen = [k[1] for k in self.runs if k[0] == now]
                    if m.group(4) != ",".join(want) or want[:len(seen) + 1] != seen + [key[1]] \
                            or key[2] != seen.count(key[1]) + 1:
                        raise DataError(f"{where}: thứ tự khác lịch ABBA {','.join(want)}")
                    current = self.runs[key] = {"count": {}, "time": {}, "gpu": {}, "order": [], "done": False,
                                                "start": None}
                elif m := b9.PATH_HEAD.match(line):
                    if self.mode != "path" or int(m.group(1)) != now or now in self.probe:
                        raise DataError(f"{where}: phần probe sai chỗ hay lặp lại")
                    current = self.probe[now] = {"cases": {}, "done": False}
                elif line.startswith("P2 ") or line.startswith("PROBE2"):
                    if current is None or current["done"]:
                        raise DataError(f"{where}: dòng số đo ngoài một lần chạy")
                    (self._bench if self.mode == "abba" else self._probe)(where, line, current)
        return clk

    def _snap(self, where, n, line, now):
        m = b9.SNAP_LINE.match(line)
        if not m:
            raise DataError(f"{where}: ảnh chụp sai dạng")
        r, kind = int(m.group(1)), m.group(2)
        pair = self.snaps.setdefault(r, {})
        if kind in pair or (kind == "start") != (now is None):
            raise DataError(f"{where}: ảnh chụp {kind} vòng {r} sai chỗ hay lặp lại")
        if kind == "done" and r != now:
            raise DataError(f"{where}: ảnh chụp done của vòng {r} trong vòng {now}")
        try:
            pair[kind] = b9.Snap(b9.decimal_value(m.group(3)), b9.decimal_value(m.group(4)),
                                 [int(x) for x in m.group(5).split()], [int(m.group(k)) for k in range(6, 10)], n)
        except ValueError as e:
            raise DataError(f"{where}: {e}") from None
        return r if kind == "start" else None

    def _bench(self, where, line, run):
        if line == "P2 done":
            run["done"] = True
            return
        section, _, text = line[3:].partition(" ")
        if section not in FIELDS:
            raise DataError(f"{where}: phần lạ {section!r}")
        f = fields(where, section, text)
        if section == "start":
            if run["start"] or "llvmpipe" not in f["adapter"]:
                raise DataError(f"{where}: start lặp lại, hay adapter không phải llvmpipe: {f['adapter']}")
            run["start"] = f
            return
        key = (f["scene"], f["frame"]) if section == "count" else f["key"]
        if key in run[section]:
            raise DataError(f"{where}: {section} {key} lặp lại")
        if section != "count" and f["frames"] != rules.FRAMES:
            raise DataError(f"{where}: {key}: {f['frames']} khung, cần {rules.FRAMES}")
        if section == "gpu" and 2 * f["samples"] < f["frames"]:
            raise DataError(f"{where}: {key}: chỉ {f['samples']} mẫu GPU")
        run[section][key] = f
        if section == "time":
            run["order"].append(key.split(":")[0])

    def _probe(self, where, line, part):
        if line == "PROBE2 done":
            part["done"] = True
            return
        m = PROBE_LINE.match(line)
        if not m or m.group(1) in part["cases"] or m.group(1) not in rules.T4_CASES:
            raise DataError(f"{where}: dòng PROBE2 sai dạng, lạ hay lặp lại")
        units, x2 = int(m.group(5)), int(m.group(8))
        if not units or not x2 or (m.group(2) == "ok") != (m.group(3) != "-"):
            raise DataError(f"{where}: PROBE2: units, thời gian hay verts không khớp result")
        part["cases"][m.group(1)] = (m.group(2) == "ok", units, Fraction(x2, 2))

    def _complete(self):
        for r in range(self.rounds):
            if self.mode == "path":
                part = self.probe.get(r)
                if not part or not part["done"] or set(part["cases"]) != set(rules.T4_CASES):
                    raise DataError(f"{self.path}:1: vòng {r}: thiếu ca probe")
                continue
            order = ["hit"] * 6 + ["miss"] * 3 + ["scroll"]
            order = order if r % 2 == 0 else order[::-1]
            for label in b9.LABELS:
                for k in (1, 2):
                    run = self.runs.get((r, label, k))
                    if not run or not run["done"] or not run["start"] or run["start"]["round"] != r:
                        raise DataError(f"{self.path}:1: vòng {r}: thiếu lần chạy {label} {k}")
                    if (set(run["time"]) != set(TIME_KEYS) or set(run["gpu"]) != set(GPU_KEYS)
                            or set(run["count"]) != {(s, f) for s in COUNT_SCENES for f in (1, 2, 3)}):
                        raise DataError(f"{self.path}:1: vòng {r} {label} {k}: thiếu hay thừa khoá")
                    if run["order"] != order:
                        raise DataError(f"{self.path}:1: vòng {r} {label} {k}: khối không đảo thứ tự theo vòng")


def base_of(scene):
    return "base4" if scene == "H4" else "base"


def counter_problems(log):
    """D1..D4, D9 trên mọi lần chạy: Δ(cảnh − nền) của ba khung đầu và mọi khung đo so bảng 7.4 theo giai đoạn của cây."""
    out = []
    for (r, label, k), run in sorted(log.runs.items()):
        want = rules.COUNTERS["base" if label == "B" else log.stage]
        for scene, frames in want.items():
            for f, expected in enumerate(frames, 1):
                s, b = run["count"][scene, f], run["count"][base_of(scene), f]
                got = (s["instance_bytes"] - b["instance_bytes"], s["buffers"] - b["buffers"])
                if got != expected:
                    out.append(f"vòng {r} {label}{k} {scene} khung {f}: {got}, cần {expected}")
                # `base4` gộp 400 hình nền và 99 hình xen thành một lượt; ở H4 mỗi hình xen là một lượt riêng.
                extra = rules.PATH_BATCHES[scene] + (99 if scene == "H4" else 0)
                if s["batches"] - b["batches"] != extra:
                    out.append(f"vòng {r} {label}{k} {scene} khung {f}: {s['batches'] - b['batches']} lượt thêm, "
                               f"cần {extra}")
            key = "scroll:S1" if scene == "S1" else f"hit:{scene}"
            s, b = run["time"][key], run["time"][f"hit:{base_of(scene)}"]
            got = [(s["instance_bytes"][i] - b["instance_bytes"][i], s["buffers"][i] - b["buffers"][i]) for i in (0, 1)]
            if got != [frames[2]] * 2:
                out.append(f"vòng {r} {label}{k} {key}: {got}, cần {frames[2]} ở mọi khung")
    return out


def ratios(log, row, x="A", y="B"):
    """`[tỉ số]` X/Y của các vòng sạch của hàng `row`."""
    out = []
    section = "gpu" if row.what == "gpu" else "time"
    for r in range(log.rounds):
        clean, mean = not b9.loaded(log.loads[r]), {}
        for label in (x, y):
            sides = []
            for key in (row.key, row.base):
                if key is None:
                    sides.append(Fraction(0))
                    continue
                v = [Fraction(log.runs[r, label, k][section][key][row.what + "_ns"]) for k in (1, 2)]
                clean = clean and min(v) > 0 and abs(v[0] - v[1]) <= rules.NOISE * min(v)
                sides.append(sum(v) / 2)
            mean[label] = sides[0] - sides[1]
        if clean and mean[y] > 0:
            out.append(mean[x] / mean[y])
    return out


def verdict(per_run, limit, min_clean):
    """Quy tắc 7.2 cho một khoá: `per_run` là danh sách giá trị vòng sạch của từng lượt."""
    if any(len(v) < min_clean for v in per_run):
        return INSUFFICIENT
    if all(statistics.median(v) <= limit for v in per_run):
        return PASS
    if all(statistics.median(v) > limit and min(v) > limit for v in per_run):
        return FAIL
    return INSUFFICIENT


def probe_verdicts(log, before_f2=False):
    """T4 và D5: `[(ca, kết luận, ghi chú)]`. `before_f2`: cây A chưa có f2, `result=err` là trạng thái chờ."""
    out = []
    for case in rules.T4_CASES:
        rows = [log.probe[r]["cases"][case] for r in range(log.rounds)]
        if len({(ok, units) for ok, units, _ in rows}) != 1:
            raise DataError(f"{log.path}:1: {case}: kết quả hay công khác nhau giữa các vòng")
        ok, units, _ = rows[0]
        if not ok:
            out.append((case, PENDING if before_f2 else FAIL, f"result=err, units {units}"))
            continue
        values = [ns / units for r, (_, _, ns) in enumerate(rows) if not b9.loaded(log.loads[r])]
        v = verdict([values], rules.T4_LIMIT, rules.MIN_CLEAN_PROBE)
        if case == "chart-fill-10k-s1" and units != rules.D5_UNITS:
            v = FAIL
        shown = b9.num(statistics.median(values), ".4f") if values else "—"
        out.append((case, v, f"ns/u {shown}, {len(values)} vòng sạch, units {units}"))
    return out


def distinct(logs):
    seen = []
    for log in logs:
        keys = set(b9.snapshot_keys(log.snaps))
        if any(keys & k for k in seen):
            raise DataError(f"{log.path}:1: hai lượt dùng chung ảnh chụp: cần hai lượt đo khác nhau")
        seen.append(keys)


def t6_verdicts(paths):
    """T6: bảy khoá `BOUND` của hai lượt ABBA `Off` do kit b9 đo, theo quy tắc 7.2 của PERF2."""
    b9.distinct_runs(paths)
    metas = [b9.check_meta(p, "abba", ("Off",), rules.ROUNDS) for p in paths]
    b9.same_meta(paths, metas)
    per_run = []
    for p in paths:
        runs, _, _, loads, _, _ = b9.load_abba(p, rules.ROUNDS, ("Off",))
        per_run.append({key: [1 + d / 100 for _, d, bad, _, _ in
                              b9.compare(runs, loads, range(rules.ROUNDS), "A", "B", key) if not bad] for key in b9.BOUND})
    return metas[0], [(key, verdict([p[key] for p in per_run], rules.T6_LIMIT, rules.MIN_CLEAN),
                       [p[key] for p in per_run]) for key in b9.BOUND]


def med(values):
    return b9.num(statistics.median(values), ".4f") if values else "—"


def report(path):
    with open(path, "rb") as f:
        mode = "path" if b" mode=path " in f.read(4096) else "abba"
    log = Log(path, mode)
    print(f"# {path}: cây {log.kind}, giai đoạn A {log.stage}, {log.rounds} vòng")
    if mode == "path":
        for case, v, note in probe_verdicts(log, before_f2=True):
            print(f"{case}: {note} ({v if v == PENDING else 'chưa kết luận'})")
        return 0
    problems = counter_problems(log)
    print(f"bộ đếm D1..D4, D9: {'đúng bảng 7.4' if not problems else f'{len(problems)} chỗ lệch'}")
    for p in problems[:20]:
        print(f"  {p}")
    print("| hàng | khoá | đại lượng | vòng sạch A/B | trung vị A/B | trung vị A/A' |\n|---|---|---|---:|---:|---:|")
    for row in rules.TIMING["store" if log.stage == "store" else "lone"]:
        ab, aa = ratios(log, row), ratios(log, row, "A", "A2")
        print(f"| {row.rule} | {row.key} | {row.what} | {len(ab)} | {med(ab)} | {med(aa)} |")
    promo = [log.runs[r, "A", k]["count"]["H4", 2] for r in range(log.rounds) for k in (1, 2)]
    print("khung nâng lên H4 (khung 2) của A, lớn nhất: "
          + ", ".join(f"{w} {max(p[w] for p in promo)}" for w in ("encode_ns", "upload_ns", "frame_ns")))
    return 2 if problems else 0


def verdict_report(paths):
    logs = [Log(p, "abba") for p in paths[:2]]
    probe = Log(paths[2], "path")
    distinct(logs)
    for log in logs:
        if log.kind != "abba" or log.rounds != rules.ROUNDS:
            raise DataError(f"{log.path}:1: lượt thử hay sai số vòng ({log.kind}, {log.rounds}): không kết luận")
        if log.stage == "base":
            raise DataError(f"{log.path}:1: cây A chưa có f3: không có bộ nghiệm thu nào")
        if problems := counter_problems(log):
            raise DataError(f"{log.path}:1: bộ đếm lệch bảng 7.4: {problems[0]} (và {len(problems) - 1} chỗ khác)")
    if probe.rounds != rules.PROBE_ROUNDS or probe.stage != logs[0].stage or probe.meta["a"] != logs[0].meta["a"]:
        raise DataError(f"{probe.path}:1: lượt probe không cùng A, cùng giai đoạn hay không đủ {rules.PROBE_ROUNDS} vòng")
    b9.same_meta(paths[:2], [log.meta for log in logs])
    t6_meta, t6 = t6_verdicts(paths[3:])
    if any(t6_meta[k] != logs[0].meta[k] for k in ("a", "b")):
        raise DataError(f"{paths[3]}:1: lượt b9 (T6) không cùng cặp A, B")
    stage = logs[0].stage
    print("Bộ nghiệm thu: " + ("đầy đủ (7.1, 7.2)" if stage == "store" else
                               "dừng ở f3 (7.3): lợi ích kho (D1, D3, T1) chưa giao"))
    print("| hàng | khoá | đại lượng | ngưỡng | trung vị lượt 1 | lượt 2 | kết luận |\n|---|---|---|---:|---:|---:|---|")
    verdicts = []
    for row in rules.TIMING[stage]:
        runs = [ratios(log, row) for log in logs]
        verdicts.append(verdict(runs, row.limit, rules.MIN_CLEAN))
        print(f"| {row.rule} | {row.key} | {row.what} | {b9.num(row.limit, '.2f')} | {med(runs[0])} | {med(runs[1])} | "
              f"{verdicts[-1]} |")
    for case, v, note in probe_verdicts(probe):
        verdicts.append(v)
        print(f"| T4 | {case} | ns/u | {b9.num(rules.T4_LIMIT, '.2f')} | {note} | — | {v} |")
    for key, v, runs in t6:
        verdicts.append(v)
        print(f"| T6 | {key} | p50 | {b9.num(rules.T6_LIMIT, '.2f')} | {med(runs[0])} | {med(runs[1])} | {v} |")
    result = b9.overall(verdicts)
    print(f"\nVERDICT={result}")
    return EXIT[result]


def main(argv):
    try:
        if len(argv) == 2 and argv[0] == "--report":
            return report(argv[1])
        if len(argv) == 6 and argv[0] == "--verdict":
            return verdict_report(argv[1:])
    except DataError as e:
        print(f"parse.py: {e}", file=sys.stderr)
        return 2
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
