"""So hai cây của kit A/B ảnh (WP-PATH-PERF2, mục 6.2) và đếm S-Q10 (mục 8.2).

  compare.py ab <hàng> <thư mục A> <thư mục B>     hàng: f0, f2, lone (cây f3) hay store (cây f4) của bảng kỳ vọng 6.2
  compare.py sweep <thư mục A> <thư mục B>         `R`, `B`, `N`, `effects_skipped` từng cảnh và điều kiện mở WP
  compare.py levels <sq10_levels.txt> <.bench/ab>  mức S-Q10 đã đăng ký đủ và đúng SHA của cây B
Mã thoát: 0 đúng kỳ vọng (sweep: chưa chạm ngưỡng), 1 lệch (sweep: chạm ngưỡng), 2 dữ liệu thiếu hay sai.

Kỳ vọng đăng ký trước mọi lượt chạy; lệch thì dừng và báo PM, không sửa bảng. Một chỗ làm rõ so với 6.2: bộ sinh b7 cố ý
sinh path sai (NaN, độ rộng âm) mà mọi cây phải bỏ, nên "Δ`Diagnostics` = 0" đọc là "`paths_dropped` đúng bằng số path sai
đã đăng ký (`invalid_paths`), mọi trường khác 0"; cảnh không có path sai vẫn đòi 0.
"""
import hashlib
import json
import os
import sys
from fractions import Fraction

ROWS = ("f0", "f2", "lone", "store")
MODES = ("Off", "X4", "Auto")
FRAMES = (1, 2, 3, 4, 5)
BUDGET_SCENES = ("lone_between", "gradient_then_rect", "shadow_then_rect")
# Cảnh ⇒ (path_batches_expected, non_path_batches) đăng ký ở f0.
BATCHES = {"H1": (1, 0), "H2": (1, 0), "H3": (1, 0), "H4": (100, 99), "S1": (1, 0),
           "H5-culled": (1, 0), "H5-text": (1, 0), "H5-clip": (1, 0)}
# `resident_len` khung 1..5 của cây f4 (A.8); cảnh khác chỉ ghi.
RESIDENT = {"H1": (0, 0, 0, 0, 0), "H2": (0, 1, 1, 0, 0), "H3": (0, 1, 1, 0, 0), "H4": (0, 100, 100, 0, 0)}
SWEEP_CASES, SWEEP_LEVELS = 53, 128
SCENE_LIMIT, TOTAL_LIMIT = Fraction(1, 100), Fraction(10, 100)


class DataError(Exception):
    pass


def expected_keys():
    """Mọi (cảnh, chế độ, scale, ngân sách, khung) mà kit phải ghi."""
    runs = [(s, m, 1, "full") for s in [*BATCHES, "alpha", "extreme"] for m in MODES]
    runs += [("golden", m, x, "full") for m in MODES for x in (1, 1.25, 1.5, 2)]
    runs += [("paint", m, x, "full") for m in MODES for x in (1, 2)]
    runs += [(f"rand-{i:03}", m, x, "full") for i in range(0, 500, 8) for m in MODES[:2] for x in (1, 2)]
    runs += [(s, "Off", 1, b) for s in BUDGET_SCENES for b in ("full", "tight")]
    return {(*run, f) for run in runs for f in FRAMES}


def read_lines(path):
    try:
        with open(path, encoding="utf-8") as f:
            return [json.loads(line) for line in f if line.strip()]
    except (OSError, ValueError) as e:
        raise DataError(f"{path}: {e}") from None


def load(folder):
    """`(meta, {khoá: dòng})`; mỗi dòng thêm `sha`: SHA-256 của ảnh, None khi khung không có ảnh."""
    lines = read_lines(os.path.join(folder, "run.jsonl"))
    if not lines or lines[0].get("meta") != 1:
        raise DataError(f"{folder}: thiếu dòng meta")
    rows = {}
    for x in lines[1:]:
        key = (x["scene"], x["mode"], x["scale"], x["budget"], x["frame"])
        if key in rows:
            raise DataError(f"{folder}: {key} lặp lại")
        if (x["image"] is None) == (x["result"] == "ok"):
            raise DataError(f"{folder}: {key}: ảnh không khớp result {x['result']}")
        x["sha"] = None
        if x["image"]:
            try:
                with open(os.path.join(folder, x["image"]), "rb") as f:
                    x["sha"] = hashlib.sha256(f.read()).hexdigest()
            except OSError as e:
                raise DataError(f"{folder}: {e}") from None
        rows[key] = x
    if set(rows) != expected_keys():
        missing, extra = expected_keys() - set(rows), set(rows) - expected_keys()
        raise DataError(f"{folder}: thiếu {len(missing)} khung {sorted(map(str, missing))[:3]}, thừa {len(extra)} "
                        f"{sorted(map(str, extra))[:3]}")
    return lines[0], rows


def nonzero(row):
    return {k: v for k, v in row["diagnostics"].items() if v}


def in_scope(row):
    """Khung vẽ đủ: `ok` và chỉ bỏ đúng những path sai đã đăng ký."""
    want = {"paths_dropped": row["invalid_paths"]} if row["invalid_paths"] else {}
    return row["result"] == "ok" and nonzero(row) == want


def fallback(row):
    """Kết cục của `main` ở hai ca sát ngân sách: hiệu ứng lùi, mọi hình được vẽ."""
    return row["result"] == "ok" and nonzero(row) == {"effects_skipped": 1}


def rect_lost(row):
    """Kết cục của HEAD từ f3 (Q-F10 = A): giữ hiệu ứng, hình cuối không còn chỗ."""
    return row["result"] == "Budget" and nonzero(row) == {"over_budget": 1, "rects_dropped": 1}


def compare(row, a, b):
    """Danh sách chỗ lệch của cây A so với hàng `row` của bảng kỳ vọng 6.2."""
    if row not in ROWS:
        raise DataError(f"hàng lạ: {row}")
    (meta_a, rows_a), (meta_b, rows_b) = a, b
    out = []
    if meta_b["store_kind"] != "none" or (meta_a["store_kind"] == "store") != (row == "store"):
        raise DataError(f"store_kind A {meta_a['store_kind']}, B {meta_b['store_kind']} không hợp hàng {row}")
    if meta_a["adapter"] != meta_b["adapter"]:
        raise DataError("hai cây chạy trên hai adapter khác nhau")
    split = row in ("lone", "store")
    for key in sorted(rows_a, key=str):
        x, y = rows_a[key], rows_b[key]
        scene, mode, scale, budget, frame = key

        def bad(why):
            out.append(f"{scene} {mode} {scale}x {budget} khung {frame}: {why}")

        for tree, r in (("A", x), ("B", y)):
            if (r["invalid_paths"], r["path_batches_expected"]) != (y["invalid_paths"], y["path_batches_expected"]):
                raise DataError(f"{key}: hai cây đăng ký khác nhau")
            if budget == "tight" and r["gpu_bytes_held"] > r["max_gpu_bytes"]:
                bad(f"{tree} giữ {r['gpu_bytes_held']} B GPU, trần {r['max_gpu_bytes']}")
        if budget == "full":
            for tree, r in (("A", x), ("B", y)):
                if not in_scope(r):
                    bad(f"{tree} {r['result']} {nonzero(r)}: ngoài phạm vi I-F1")
            if x["sha"] != y["sha"]:
                bad("ảnh khác nhau")
            if x["batches"] != y["batches"]:
                bad(f"batches A {x['batches']}, B {y['batches']}")
            paths, others = BATCHES.get(scene, (None, None))
            if (y["path_batches_expected"], y["non_path_batches"]) != (paths, others):
                raise DataError(f"{key}: bảng cảnh của kit khác compare.py")
            if paths is not None and y["batches"] != paths + others:
                bad(f"B có {y['batches']} lượt, đăng ký {paths} + {others}")
            if split and paths is not None and x["path_draw_calls"] != paths:
                bad(f"A có {x['path_draw_calls']} lời gọi path, cần {paths}")
            if row == "store" and scene in RESIDENT and x["resident_len"] != RESIDENT[scene][frame - 1]:
                bad(f"kho có {x['resident_len']} mục, cần {RESIDENT[scene][frame - 1]}")
            continue
        control = rows_b[scene, mode, scale, "full", frame]
        if scene == "lone_between":
            if y["result"] != "Budget":
                bad(f"B phải là Budget: {y['result']}")
            if split and not (in_scope(x) and x["sha"] == control["sha"]):
                bad(f"A phải vẽ đủ như lượt đối chứng của B: {x['result']} {nonzero(x)}")
            if not split and (x["result"], x["diagnostics"]) != (y["result"], y["diagnostics"]):
                bad(f"A phải như B: {x['result']} {nonzero(x)}")
            continue
        if not fallback(y):
            bad(f"B phải lùi hiệu ứng và vẽ mọi hình: {y['result']} {nonzero(y)}")
        if not split and not (fallback(x) and x["sha"] == y["sha"]):
            bad(f"A phải như B: {x['result']} {nonzero(x)}")
        # Cây có kho: byte của kho có thể đổi kết cục từ khung 2, chỉ khẳng định khung 1.
        if split and (row == "lone" or frame == 1) and not rect_lost(x):
            bad(f"A phải giữ hiệu ứng và bỏ đúng hình cuối: {x['result']} {nonzero(x)}")
    return out


def load_sweep(folder):
    out = {}
    for x in read_lines(os.path.join(folder, "sweep.jsonl")):
        # Tổng các hiệu bằng `total` theo cách kit dựng chúng (hiệu của các tiền tố liền nhau), nên không so ở đây.
        if min(x["dropped"]) < 0:
            raise DataError(f"{folder}: {x['scene']} ở {x['budget']} B: có hiệu âm: phép nhận chỗ không theo thứ tự vẽ, "
                            f"dừng và báo PM")
        if out.setdefault(x["scene"], {}).setdefault(x["budget"], x) is not x:
            raise DataError(f"{folder}: {x['scene']} ở {x['budget']} B lặp lại")
    counted = [s for s in out if s not in BUDGET_SCENES]
    if len(counted) != SWEEP_CASES or any(not 1 <= len(v) <= SWEEP_LEVELS for v in out.values()):
        raise DataError(f"{folder}: {len(counted)} cảnh, cần {SWEEP_CASES}")
    return out


def tally(head, main):
    """`{cảnh: (R, B, N, vừa R vừa B, R_ok)}`; R_ok: mức hồi quy mà `main` trả `Ok`."""
    out = {}
    if {s: list(v) for s, v in head.items()} != {s: list(v) for s, v in main.items()}:
        raise DataError("hai cây quét khác cảnh hay khác mức")
    for scene, levels in head.items():
        if len({len(x["dropped"]) for tree in (levels, main[scene]) for x in tree.values()}) != 1:
            raise DataError(f"{scene}: số hiệu không bằng nhau ở mọi mức của hai cây (mỗi primitive đúng một hiệu)")
        r = b = both = r_ok = 0
        for level, x in levels.items():
            pairs = list(zip(x["dropped"], main[scene][level]["dropped"], strict=True))
            lost, won = any(p > q for p, q in pairs), any(p < q for p, q in pairs)
            r, b, both = r + lost, b + won, both + (lost and won)
            r_ok += lost and main[scene][level]["result"] == "ok"
        out[scene] = (r, b, len(levels), both, r_ok)
    return out


def opens_wp(counts):
    """Điều kiện (1), (2) của QC 3 trên 53 cảnh: danh sách lý do, rỗng khi chưa chạm."""
    inside = {s: c for s, c in counts.items() if s not in BUDGET_SCENES}
    why = [f"(1) {s}: R {r} trên N {n}" for s, (r, _, n, *_) in inside.items() if r > SCENE_LIMIT * n]
    total_r, total_b = (sum(c[k] for c in inside.values()) for k in (0, 1))
    if total_r > TOTAL_LIMIT * total_b:
        why.append(f"(2) tổng R {total_r}, tổng B {total_b}")
    return why


def skipped_effects(counts, head, main):
    """Thêm vào mỗi hàng `effects_skipped` cộng mọi mức ở A rồi ở B: báo riêng, không vào ngưỡng (8.2)."""
    return {s: (*c, *(sum(x["effects_skipped"] for x in tree[s].values()) for tree in (head, main)))
            for s, c in counts.items()}


def sweep_report(counts):
    print("| cảnh | R | B | N | vừa R vừa B | R mà main Ok | effects_skipped A | effects_skipped B |\n"
          "|---|---:|---:|---:|---:|---:|---:|---:|")
    for scene, c in counts.items():
        note = " (báo riêng, không tính)" if scene in BUDGET_SCENES else ""
        print(f"| {scene}{note} | " + " | ".join(map(str, c)) + " |")
    inside = [c for s, c in counts.items() if s not in BUDGET_SCENES]
    print("| tổng 53 cảnh | " + " | ".join(str(sum(column)) for column in zip(*inside)) + " |")
    why = opens_wp(counts)
    print("S-Q10: " + ("chạm ngưỡng mở WP, báo PM: " + "; ".join(why) if why else "chưa chạm ngưỡng (1), (2)"))
    return 1 if why else 0


def check_levels(levels, ab):
    """`sq10_levels.txt` đã đăng ký đủ, và `H`, `D` trong đó đọc ở đúng cây B của `.bench/ab`."""
    try:
        with open(levels, encoding="utf-8") as f:
            lines = f.read().splitlines()
        with open(ab, encoding="utf-8") as f:
            b = dict(line.split("=", 1) for line in f.read().splitlines())["b"]
    except (OSError, ValueError, KeyError) as e:
        raise DataError(f"{levels}, {ab}: {e!r}") from None
    if "SQ10_LEVELS done" not in lines:
        raise DataError(f"{levels}: chưa đăng ký H, D")
    got = [line.split(" ", 1)[1] for line in lines if line.startswith("SQ10_B ")]
    if got != [b]:
        raise DataError(f"{levels}: mức đăng ký ở cây B {got}, cây B của lượt này là {b}: chạy lại MODE=register")


def main(argv):
    try:
        if len(argv) == 4 and argv[0] == "ab":
            problems = compare(argv[1], load(argv[2]), load(argv[3]))
            for p in problems[:50]:
                print(p)
            print(f"A/B hàng {argv[1]}: {len(expected_keys())} khung mỗi cây, {len(problems)} chỗ lệch")
            return 1 if problems else 0
        if len(argv) == 3 and argv[0] == "sweep":
            head, base = load_sweep(argv[1]), load_sweep(argv[2])
            return sweep_report(skipped_effects(tally(head, base), head, base))
        if len(argv) == 3 and argv[0] == "levels":
            check_levels(argv[1], argv[2])
            return 0
    except DataError as e:
        print(f"compare.py: {e}", file=sys.stderr)
        return 2
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
