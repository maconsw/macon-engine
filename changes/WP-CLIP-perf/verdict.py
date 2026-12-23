"""Kết luận P2 và P7 của WP-CLIP từ log ABBA của `run.sh`, theo đăng ký ở `changes/WP-CLIP.md`.

Dùng: python3 changes/WP-CLIP-perf/verdict.py <bench.log> [--rounds 12]

Vòng sạch, tóm tắt và điều kiện đủ phân giải lấy nguyên từ `changes/WP-MSAA-perf/parse.py`.
"""

import pathlib
import re
import statistics
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "WP-MSAA-perf"))
import parse  # noqa: E402

P7 = "p7"
# (tên, khoá, ngưỡng %)
METRICS = [("P2 viewports M=0 encode", "vp:encode:M0", 2.0),
           ("P2 overhead Timings encode", "encode:Timings", 2.0),
           ("P7 damage 10.000 segment", P7, 5.0)]
P7_LINE = re.compile(r"P7_NS=(\d+)")


def add_p7(path, runs):
    """Gắn số P7 (ms) vào đúng lần chạy đứng trước nó trong log; mỗi lần chạy đúng một số."""
    cur = None
    with open(path, encoding="utf-8", errors="replace") as f:
        for n, line in enumerate(f, 1):
            m = parse.HEAD.match(line)
            if m:
                cur = (int(m.group(1)), m.group(2), int(m.group(3)))
                continue
            m = P7_LINE.search(line)
            if m:
                if cur is None or P7 in runs[cur] or int(m.group(1)) <= 0:
                    raise parse.DataError(f"{path}:{n}: số P7 thừa hoặc sai")
                runs[cur][P7] = int(m.group(1)) / 1e6
    missing = sorted(k for k, v in runs.items() if P7 not in v)
    if missing:
        raise parse.DataError(f"{path}: thiếu số P7 ở {missing[:5]}")


def judge(s, budget):
    """"đạt", "trượt" hoặc "không kết luận" của một số đo từ `Summary`."""
    if not parse.resolved(s):
        return "không kết luận"
    return "đạt" if s.med_ab <= budget else "trượt"


def overall(verdicts):
    return next(v for v in ("trượt", "không kết luận", "đạt") if v in verdicts)


def main(argv):
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    args = argv[1:]
    rounds_wanted = 12
    if "--rounds" in args:
        i = args.index("--rounds")
        rounds_wanted = int(args[i + 1])
        del args[i:i + 2]
    if len(args) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        runs, _, orders, loads, _, _ = parse.load_abba(args[0], rounds_wanted)
        add_p7(args[0], runs)
    except parse.DataError as e:
        print(f"PARSE_ERROR {e}")
        return 2
    rounds = list(range(rounds_wanted))
    print("## Số thô (ms)\n")
    print("| vòng | thứ tự | tải_ngoài | lần | vp:encode:M0 | encode:Timings | p7 |")
    print("|---:|---|---:|---|---:|---:|---:|")
    for r in rounds:
        for label in parse.LABELS:
            for n in (1, 2):
                v = runs[(r, label, n)]
                print(f"| {r} | {orders[r][0]} | {loads[r].external:.3f} | {label}{n} | {v['vp:encode:M0']:.3f} | "
                      f"{v['encode:Timings']:.3f} | {v[P7]:.6f} |")
    print("\n## Quy tắc đăng ký (chỉ vòng sạch)\n")
    print("| số đo | ngưỡng % | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | trung vị A/B chưa lọc % "
          "| kết luận |")
    print("|---|---:|---:|---:|---:|---:|---:|---|")
    verdicts = []
    for name, key, budget in METRICS:
        ab_all = parse.compare(runs, loads, rounds, "A", "B", key)
        ab = [d for _, d, bad, _, _ in ab_all if not bad]
        aa = [d for _, d, bad, _, _ in parse.compare(runs, loads, rounds, "A", "A2", key) if not bad]
        s = parse.summarize(ab, aa)
        v = judge(s, budget)
        verdicts.append(v)
        iqr = "—" if s.q25_aa is None else f"{s.q25_aa:+.2f}..{s.q75_aa:+.2f}"
        print(f"| {name} | {budget:+.0f} | {s.n_ab} | {parse.fmt(s.med_ab)} | {s.n_aa} | {iqr} | "
              f"{statistics.median(d for _, d, _, _, _ in ab_all):+.2f} | {v} |")
    print(f"\nVERDICT_P2={overall(verdicts[:2])}")
    print(f"VERDICT_P7={verdicts[2]}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
