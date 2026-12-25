"""Độ dư của G-K2 khi target mờ là `Rgba16Float` (#384, cần numpy): cảnh nào vượt hay sát 24 mã nếu đổi opacity, nội dung
và σ so với bảng 6.1. Số ở WP-BACKDROP 11.5. Chỉ báo số, không đổi ngưỡng; chuỗi mờ và cận lấy từ `survey.py`.
Dòng đầu phải bằng số ghim ở `survey.py`, sai thì thoát mã 1.

Chạy: python changes/WP-BACKDROP-model/margin_f16.py
"""
import multiprocessing
import sys

import numpy as np

import model as m
import survey as s

SIGMAS = (0.0, 4.0, 6.0, 8.0, 9.0, 12.0, 16.0, 20.0, 24.0, 48.0, 128.0)
GATE = (0.0, 4.0, 12.0, 24.0, 48.0, 128.0)  # σ của bảng 6.1
# (tên, opacity, có chấm nội dung?). Dòng đầu là cách ghép của bảng 6.1 và phải ra đúng `HALF_WIDTHS`.
PANES = (("o 0,75, có nội dung (bảng 6.1)", 0.75, True), ("o 0,75, tấm trơn", 0.75, False), ("o 1, tấm trơn", 1.0, False), ("o 1, có nội dung", 1.0, True))
CASES = (("llvmpipe", "cắt về 0", s.F_CUT), ("WARP", "±1 ulp (đang dùng)", s.F_ULP), ("WARP", "cắt về 0 (đo được)", s.F_CUT))


def compose(scene, b, n, opacity, content):
    mask, c = s.pane(scene)
    c = c * content
    return (1 - opacity) * b + opacity * (c + (1 - c[3]) * (mask * n + (1 - mask) * b))


def job(args):
    """Bề rộng lớn nhất và số pixel-kênh vượt 24, theo [cách ghép][σ] kèm lọc."""
    (adapter, _name, half), scene = args
    delta, eps = s.ADAPTERS[adapter]
    out = {}
    for sigma in SIGMAS:
        ends = [s.blur(scene, sigma, (half,) * 3, lambda q, g=g: s.read_root(q, g * delta),
                       lambda kind, v, i=i: s.store_bounds(kind, i, v, delta, eps)) for i, g in enumerate((-1, 1))]
        own = s.root_codes(scene, m.INTERVAL_SCENES[scene][3])
        root = [s.read_root(own, g * delta) for g in (-1, 1)]
        for t, tone in enumerate(m.INTERVAL_TONES):
            n = s.toned_bounds(*ends, tone)
            for p, (_pane, opacity, content) in enumerate(PANES):
                lo, hi = (s.rounded(s.to_code(compose(scene, root[i], n[i], opacity, content)), eps, i) for i in (0, 1))
                w = hi - lo
                out[p, sigma, t] = (int(w.max()), int((w > m.INTERVAL_LIMIT).sum()), int((w >= m.INTERVAL_LIMIT - 4).sum()))
    return out


def split(case, scene, opacity):
    """Hai số ở σ của bảng 6.1, tấm trơn: bề rộng khi đọc nền chính xác, và bề rộng của riêng lệnh ghép khi target mờ
    đọc lại từ GPU (không còn khoảng cộng dồn; chỉ còn sai số đọc nền và ghi cuối)."""
    adapter, _name, half = case
    delta, eps = s.ADAPTERS[adapter]
    own = s.root_codes(scene, m.INTERVAL_SCENES[scene][3])
    exact = alone = 0
    for sigma in GATE:
        ends = [s.blur(scene, sigma, (half,) * 3, lambda q: s.read_root(q, 0.0),
                       lambda kind, v, i=i: s.store_bounds(kind, i, v, delta, eps)) for i in (0, 1)]
        real = s.blur(scene, sigma, (half,) * 3, lambda q: s.read_root(q, 0.0), lambda kind, v: s.store_point(kind, v, None))
        for tone in m.INTERVAL_TONES:
            n, point = s.toned_bounds(*ends, tone), s.toned(real, tone)
            for which in (0, 1):
                lo, hi = (s.rounded(s.to_code(compose(scene, s.read_root(own, which * g * delta), (n[i], point)[which],
                                                      opacity, False)), eps, i) for i, g in enumerate((-1, 1)))
                w = int((hi - lo).max())
                exact, alone = (exact, max(alone, w)) if which else (max(exact, w), alone)
    return exact, alone


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    scenes = list(m.INTERVAL_SCENES)
    jobs = [(case, scene) for case in CASES for scene in scenes]
    with multiprocessing.Pool(4) as pool:
        got = dict(zip([(c[:2], x) for c, x in jobs], pool.map(job, jobs, chunksize=1)))
        keys = [(case, scene, o) for case in CASES for o in (0.75, 1.0) for scene in scenes]
        parts = dict(zip(keys, pool.starmap(split, keys, chunksize=1)))
    fails = 0
    for case in CASES:
        print(f"\n{case[0]}, ghi f16 {case[1]}: rộng nhất (σ, lọc; pixel-kênh > 24; >= 20)")
        for p, (pane, *_r) in enumerate(PANES):
            for label, sigmas in (("σ của 6.1", GATE), ("mọi σ", SIGMAS)):
                cells, widths = [], []
                for scene in scenes:
                    r = got[case[:2], scene]
                    keys = [k for k in r if k[0] == p and k[1] in sigmas]
                    best = max(keys, key=lambda k: r[k][0])
                    over, near = (sum(r[k][i] for k in keys) for i in (1, 2))
                    widths.append(r[best][0])
                    cells.append(f"{r[best][0]} (σ {best[1]:g}, {m.INTERVAL_TONES[best[2]][0]}; {over}; {near})")
                print(f"| {pane} | {label} | " + " | ".join(cells) + " |")
                if p == 0 and sigmas is GATE and s.HALF_WIDTHS[case[0]][0] == case[2]:
                    want = s.HALF_WIDTHS[case[0]][1]
                    if widths != want:
                        fails += 1
                        print(f"FAIL: {widths}, ghim ở `survey.py` {want}")
    print("\nTấm trơn, σ của 6.1, a tới f: rộng nhất khi đọc nền chính xác / của riêng lệnh ghép")
    for case in CASES:
        for o in (0.75, 1.0):
            cells = [parts[case, scene, o] for scene in scenes]
            print(f"| {case[0]}, {case[1]}, o {o:g} | {[a for a, _b in cells]} | {[b for _a, b in cells]} |")
    return fails


if __name__ == "__main__":
    sys.exit(main())
