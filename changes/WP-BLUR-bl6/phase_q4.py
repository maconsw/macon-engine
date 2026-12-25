"""Khảo sát #325 Q4: cách dựng trọng số của bóng `DropShadow` ở `d = 1` khi offset lẻ pixel (cần numpy). Số ở WP-BLUR 11.8.

Mô hình `f64`, không lượng tử trung gian, như `offset_q4.py`; chỉ báo số, không đổi giới hạn nào. Ảnh tách được theo hai
trục nên mỗi cách vẽ là một họ trọng số một trục `W(σ, r)`, `r` là phần lẻ của offset trên trục đó.

Chạy: python changes/WP-BLUR-bl6/phase_q4.py          in các bảng
      python changes/WP-BLUR-bl6/phase_q4.py --check  so với số ghim, sai thì thoát mã 1
"""
import functools
import math
import multiprocessing
import sys

import numpy as np

ID = 0.25  # SIGMA_IDENTITY_PX: dưới mức này bóng sắc (chỉ dịch song tuyến)
SPAN = 60  # trọng số giữ ở độ lệch -SPAN..SPAN
J = np.arange(-SPAN, SPAN + 1)
SIGMAS = (0.25, 0.3, 0.4, 0.5, 0.75, 1, 1.5, 2, 2.5, 3, 4, 8)
PHASES = tuple(i / 8 for i in range(8))


def phi(x):
    return 0.5 * (1 + np.vectorize(math.erf)(x / math.sqrt(2)))


def unit(w):
    return w / w.sum()


def tent(r):
    """Dịch song tuyến phần lẻ `r`."""
    return np.where(J == 0, 1 - r, np.where(J == 1, r, 0.0))


def gauss(s, r=0.0, cut=6.0):
    """Gauss rời rạc: lấy mẫu tại tâm pixel."""
    if s <= 0:
        return tent(r)
    x = J - r
    return unit(np.where(np.abs(x) <= math.ceil(cut * s), np.exp(-x * x / (2 * s * s)), 0.0))


def box(s, r):
    """Gauss liên tục tích phân trên từng pixel nguồn (`erf`), đọc tại tâm pixel đích."""
    return unit(phi((J + 0.5 - r) / s) - phi((J - 0.5 - r) / s))


def area(s, r):
    """Như `box` nhưng còn lấy trung bình trên pixel đích: `E[tent(j - r + σZ)]`; σ -> 0 là đúng song tuyến."""
    if s <= 0:
        return tent(r)

    def ramp(x):  # tích phân của Φ(x/σ)
        return x * phi(x / s) + s * np.exp(-x * x / (2 * s * s)) / math.sqrt(2 * math.pi)

    x = J - r
    return unit(np.maximum(ramp(x + 1) - 2 * ramp(x) + ramp(x - 1), 0.0))


def spread(w):
    m = (w * J).sum()
    return (w * (J - m) ** 2).sum()


@functools.lru_cache(maxsize=None)
def narrowed(s, r):
    """σ của nhân rời rạc sao cho nhân đó rồi dịch song tuyến có cùng phương sai với nhân rời rạc `s`."""
    want = spread(gauss(s, 0.0, 4.0)) - r * (1 - r)
    if r == 0 or want <= 0:
        return s if r == 0 else 0.0
    lo, hi = 0.0, s
    for _ in range(60):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if spread(gauss(mid, 0.0, 6.0) if mid > 0.05 else tent(0)) < want else (lo, mid)
    return hi


def bilinear(s, r):
    return np.convolve(gauss(s, 0.0, 4.0), tent(r), "same")


def ramped(s, r, end=0.5):
    """Trộn: song tuyến ở σ 0,25, nhân lệch pha từ σ `end` px."""
    t = min(1.0, max(0.0, (s - ID) / (end - ID)))
    t = t * t * (3 - 2 * t)
    return (1 - t) * bilinear(s, r) + t * gauss(s, r, 4.0)


# (khoá, tên, W(σ, r), số lần đọc bóng mỗi pixel: H + V + Merge theo K = ⌈4σ⌉)
METHODS = (
    ("A", "hiện nay: Gauss rời rạc rồi dịch song tuyến", bilinear, lambda k: 2 * (2 * k + 1) + 4),
    ("B", "Gauss rời rạc lệch pha", lambda s, r: gauss(s, r, 4.0), lambda k: 2 * (2 * k + 2) + 1),
    ("C", "`erf` trên pixel nguồn, lệch pha", box, lambda k: 2 * (2 * k + 2) + 1),
    ("D", "`erf` trên pixel nguồn và đích, lệch pha", area, lambda k: 2 * (2 * k + 4) + 1),
    ("E", "D với σ² trừ 1/6 (bù độ rộng pixel)", lambda s, r: area(math.sqrt(max(0.0, s * s - 1 / 6)), r),
     lambda k: 2 * (2 * k + 4) + 1),
    ("F", "trộn A sang B khi σ đi từ 0,25 tới 0,5", ramped, lambda k: 2 * (2 * k + 2) + 1),
    ("G", "hiện nay, nhưng σ của nhân bù phần song tuyến làm mờ thêm",
     lambda s, r: np.convolve(gauss(narrowed(s, r), 0.0, 4.0), tent(r), "same"), lambda k: 2 * (2 * k + 1) + 4),
)
IDEALS = (("rời rạc", lambda s, r: gauss(s, r)), ("liên tục (pixel nguồn)", box), ("liên tục (cả hai pixel)", area))

N = 160
A = 60


def scene(size):
    v = np.zeros(N)
    v[A:A + size] = 1.0
    return v


# rect 40 × 40 (như offset_q4.py), vạch 1 px, 2 px: (cỡ x, cỡ y)
SCENES = ((40, 40), (1, 40), (2, 40), (1, 1))


def line(w, size, whole):
    """Ảnh bóng một trục: nguồn chập trọng số, dịch phần nguyên."""
    return np.roll(np.convolve(scene(size), w, "same"), whole)


def codes(v):
    v = np.clip(v, 0, 1)
    c = np.where(v <= 0.0031308, 12.92 * v, 1.055 * v ** (1 / 2.4) - 0.055)
    return np.floor(255 * c + 0.5)


def columns(p, q, size, whole, phases):
    """Cột một trục khác nhau `(giá trị p, giá trị q, nằm dưới nội dung?)` qua mọi pha: cột trùng cho cùng pixel nên bỏ."""
    under = scene(size)
    rows = [np.stack([line(p[r], size, whole), line(q[r], size, whole), under]) for r in phases]
    return np.unique(np.concatenate(rows, axis=1), axis=1)


@functools.lru_cache(maxsize=None)
def weights(key, s):
    f = dict([(k, f) for k, _n, f, _r in METHODS] + list(IDEALS))[key]
    return {r: f(s, r) for r in PHASES}


def gap(p, q, phases=PHASES):
    """Lệch mã lớn nhất giữa hai họ trọng số, qua mọi cảnh, cặp pha và hai cặp màu (bóng đen nền trắng, bóng trắng nền
    đen); pixel dưới nội dung bị bỏ."""
    worst = 0
    for size in SCENES:
        x, y = (columns(p, q, n, whole, phases) for n, whole in zip(size, (5, -4)))
        u, v = np.outer(y[0], x[0]), np.outer(y[1], x[1])
        keep = (np.outer(y[2], x[2]) == 0) & (np.abs(u - v) > 1e-12)
        u, v = u[keep], v[keep]
        if u.size:
            worst = max(worst, int(max(np.abs(codes(u) - codes(v)).max(), np.abs(codes(1 - u) - codes(1 - v)).max())))
    return worst


SHARP = {r: tent(r) for r in PHASES}


def table(key):
    out = {}
    for key, _name, f, _reads in [m for m in METHODS if m[0] == key]:
        for ideal, _g in IDEALS:
            out[key, ideal] = [gap(weights(key, s), weights(ideal, s)) for s in SIGMAS]
        # ngưỡng: bóng sắc ngay dưới 0,25 px so nhân ở đúng 0,25 px
        out[key, "ngưỡng"] = gap(SHARP, weights(key, ID))
        # bước lớn nhất khi σ tăng 1/32 px, từ 0,25 tới 1,5 px
        grid = [ID + i / 32 for i in range(41)]
        steps = [gap(weights(key, a), weights(key, b)) for a, b in zip(grid, grid[1:])]
        out[key, "bước"] = (max(steps), grid[steps.index(max(steps))])
        # như trên nhưng chia 1/128 px quanh chỗ dốc nhất; và riêng offset nguyên (với A là chính `Blur`)
        fine = [ID + i / 128 for i in range(33)]
        out[key, "bước mịn"] = max(gap(weights(key, a), weights(key, b)) for a, b in zip(fine, fine[1:]))
        out[key, "bước nguyên"] = max(gap(weights(key, a), weights(key, b), (0.0,)) for a, b in zip(grid, grid[1:]))
        # offset nguyên: bóng so `Blur` hiện nay cùng σ
        out[key, "Blur"] = [gap(weights(key, s), weights("A", s), (0.0,)) for s in SIGMAS]
    return out


# Cách M (WP-BLUR 11.8): B từ σ 0,25 px; dưới đó vẫn hai texel như bóng sắc, chỉ đổi phần lẻ `r` thành `m'`.
FINE = tuple(i / 32 for i in range(32))
SIZES = (1, 2, 40)  # ba cỡ bóng, mọi cặp hai trục
SWEEP = tuple(i / 64 for i in range(161)) + tuple(s for s in SIGMAS if s > 2.5)  # σ 0 tới 2,5 px mỗi 1/64 px


def fraction(s, r):
    """`m'`: phần lẻ dùng để dịch bóng `0 <= σ < 0,25`; σ = 0 cho `r`, σ -> 0,25 cho trọng số texel xa của B."""
    m = min(r, 1 - r)
    if m == 0:
        return r
    t = s / ID
    q = 1 / (1 + math.exp(8 * (1 - 2 * m)))
    v = ((1 - t) * m ** (1 / 2.4) + t * q ** (1 / 2.4)) ** 2.4
    return v if r <= 0.5 else 1 - v


def merged(s, r):
    return tent(fraction(s, r)) if s < ID else gauss(s, r, 4.0)


def apart(f, a, g, b):
    """Như `gap` nhưng mọi pha 1/32, mọi cặp cỡ của `SIZES`, tính cả pixel dưới nội dung. `f(a, r)` so với `g(b, r)`."""
    rows = [np.stack([np.convolve(scene(n), w, "same") for w in (f(a, r), g(b, r))]) for r in FINE for n in SIZES]
    u, v = np.unique(np.concatenate(rows, axis=1).round(13), axis=1)
    i, j = np.triu_indices(u.size)
    u, v = u[i] * u[j], v[i] * v[j]
    return int(max(np.abs(codes(u) - codes(v)).max(), np.abs(codes(1 - u) - codes(1 - v)).max()))


def sweep(s):
    """Cách M ở một σ: (lệch so Gauss rời rạc, lệch so hiện nay, bước tới σ + 1/32, sai tổng 1, sai đối xứng, offset
    nguyên có đúng `Blur` hay bóng sắc không)."""
    now = tent(0.0) if s < ID else gauss(s, 0.0, 4.0)
    own = {r: merged(s, r) for r in FINE}
    return (apart(merged, s, gauss, s), apart(merged, s, lambda x, r: tent(r) if x < ID else bilinear(x, r), s),
            apart(merged, s, merged, s + 1 / 32) if s <= 2.5 else 0,
            max(abs(w.sum() - 1) for w in own.values()),
            max(np.abs(np.roll(merged(s, 1 - r)[::-1], 1) - w).max() for r, w in own.items()),
            bool((own[0.0] == now).all()) and all((w >= 0).all() for w in own.values()))


def ends():
    """Cách F theo σ kết thúc trộn: (bước lớn nhất mỗi 1/32 px, σ nhỏ nhất từ đó mọi lệch so Gauss rời rạc <= 3 mã)."""
    grid = [ID + i / 32 for i in range(41)]
    out = {}
    for end in (0.375, 0.5, 0.625, 0.75, 1.0):
        w = [{r: ramped(s, r, end) for r in PHASES} for s in grid]
        off = [gap(a, weights(IDEALS[0][0], s)) for a, s in zip(w, grid)]
        out[end] = (max(gap(a, b) for a, b in zip(w, w[1:])), next(s for i, s in enumerate(grid) if max(off[i:]) <= 3))
    return out


def coarse(s, d):
    """Bậc `d > 1`, không đổi ở mọi cách: hạ mẫu, nhân, dịch song tuyến ở mức `d`; lệch lớn nhất so Gauss rời rạc."""
    n, at = 1280, 592  # n / d phải dài hơn nhân: `np.convolve(.., "same")` trả dãy dài hơn trong hai dãy
    p = np.arange(n)
    w = gauss(s / d, 0.0, 4.0)
    cols = {}
    for size in (1, 2, 40):
        src = ((p >= at) & (p < at + size)).astype(float)
        low = np.convolve(src.reshape(-1, d).mean(axis=1), w, "same")
        rows = []
        for off in np.arange(0, d, 0.75):
            u = (p + 0.5 - off) / d - 0.5
            i = np.floor(u).astype(int)
            alg = (1 - (u - i)) * low[np.clip(i, 0, len(low) - 1)] + (u - i) * low[np.clip(i + 1, 0, len(low) - 1)]
            x = p[:, None] - off - p[None, at:at + size]
            t = np.arange(-n, n + 1) - off % 1
            total = np.exp(-t * t / (2 * s * s))[np.abs(t) <= math.ceil(6 * s)].sum()
            ideal = np.where(np.abs(x) <= math.ceil(6 * s), np.exp(-x * x / (2 * s * s)), 0.0).sum(axis=1) / total
            rows.append(np.stack([alg, ideal]))
        cols[size] = np.unique(np.concatenate(rows, axis=1).round(12), axis=1)
    worst = 0
    for a, b in SCENES:
        u, v = (np.outer(cols[b][i], cols[a][i]) for i in (0, 1))
        worst = max(worst, int(max(np.abs(codes(u) - codes(v)).max(), np.abs(codes(1 - u) - codes(1 - v)).max())))
    return worst


# Số ghim cho `--check`: lệch so Gauss rời rạc theo SIGMAS, nhảy ở ngưỡng, bước mỗi 1/32 px.
PINNED = {
    "A": ([124, 86, 59, 65, 33, 18, 8, 5, 3, 2, 1, 1], 4, 25),
    "B": ([1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1], 124, 27),
    "C": ([95, 85, 55, 29, 13, 7, 3, 2, 1, 1, 1, 1], 84, 22),
    "D": ([158, 141, 83, 52, 23, 12, 6, 3, 2, 2, 1, 1], 162, 11),
}
# Cách M: lệch lớn nhất từ σ 0,25 px; nhảy ở ngưỡng; bước mỗi 1/32 px khi đích ở dưới hoặc đúng 0,25 / khi vắt qua / khi
# gốc từ 0,25; lệch lớn nhất so bóng sắc hiện nay (σ 15/64 px).
PINNED_M = (1, 4, 17, 11, 27, 119)


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    with multiprocessing.Pool(4) as pool:
        fine = pool.map_async(sweep, SWEEP, chunksize=4)
        t = {k: v for part in pool.map(table, [m[0] for m in METHODS], chunksize=1) for k, v in part.items()}
        fine = dict(zip(SWEEP, fine.get()))
    head = "| Cách | " + " | ".join(f"{s}" for s in SIGMAS) + " |"
    for ideal, _g in IDEALS:
        print(f"\nLệch lớn nhất (mã) so Gauss {ideal}, theo σ px")
        print(head)
        for key, name, _f, _r in METHODS:
            print(f"| {key} | " + " | ".join(map(str, t[key, ideal])) + " |")
    print("\nOffset nguyên: lệch so `Blur` hiện nay cùng σ (mã)")
    print(head)
    for key, *_ in METHODS:
        print(f"| {key} | " + " | ".join(map(str, t[key, "Blur"])) + " |")
    print("\n| Cách | tên | nhảy ở ngưỡng 0,25 | bước lớn nhất mỗi 1/32 px (tại σ) | đọc bóng mỗi pixel σ 0,5 / 1 / 2 / 8 |")
    for key, name, _f, reads in METHODS:
        big, at = t[key, "bước"]
        r = " / ".join(str(reads(math.ceil(4 * s))) for s in (0.5, 1, 2, 8))
        print(f"| {key} | {name} | {t[key, 'ngưỡng']} | {big} ({at:g}) | {r} |")
    print("\nBước lớn nhất mỗi 1/128 px, σ 0,25 tới 0,5; bước mỗi 1/32 px khi offset nguyên")
    for key, *_ in METHODS:
        print(f"| {key} | {t[key, 'bước mịn']} | {t[key, 'bước nguyên']} |")
    print("\nCách F theo σ kết thúc trộn: bước lớn nhất mỗi 1/32 px; σ nhỏ nhất từ đó mọi lệch so Gauss rời rạc <= 3 mã")
    for end, (step, first) in ends().items():
        print(f"| {end} | {step} | {first:g} |")
    low = {s: coarse(s, d) for s, d in ((9, 2), (12, 2), (17, 4), (24, 4), (33, 8), (48, 8))}
    print(f"\nBậc d > 1, offset lẻ, cách hiện nay (trần Q4 là 8 mã): {low}")
    low_m = [s for s in SWEEP if s < ID]
    got = (max(v[0] for s, v in fine.items() if s >= ID), apart(merged, ID - 1e-9, merged, ID),
           max(fine[s][2] for s in SWEEP if s + 1 / 32 <= ID), max(fine[s][2] for s in SWEEP if s < ID < s + 1 / 32),
           max(fine[s][2] for s in SWEEP if s >= ID), max(fine[s][1] for s in low_m))
    print("\nCách M (σ mỗi 1/64 px, offset mỗi 1/32 px, cỡ 1, 2, 40 px): lệch lớn nhất từ 0,25 px; nhảy ở ngưỡng; bước mỗi "
          "1/32 px dưới / vắt qua / trên ngưỡng; lệch so bóng sắc hiện nay")
    print("| " + " | ".join(map(str, got)) + " |")
    print("Lệch so bóng sắc hiện nay theo σ: " + ", ".join(f"{s:g}: {fine[s][1]}" for s in low_m))
    print(f"Sai tổng 1: {max(v[3] for v in fine.values()):.1e}; sai đối xứng: {max(v[4] for v in fine.values()):.1e}")
    if "--check" not in sys.argv:
        return 0
    bad = [k for k in PINNED if PINNED[k] != (t[k, "rời rạc"], t[k, "ngưỡng"], t[k, "bước"][0])]
    # F: trong Q4 từ σ 0,5 px, bằng `Blur` khi offset nguyên, không nhảy hơn hiện nay
    f = t["F", "rời rạc"]
    if max(f[SIGMAS.index(0.5):]) > 3 or any(t["F", "Blur"]) or t["F", "ngưỡng"] > 4 or t["F", "bước"][0] > 25:
        bad.append("F")
    # M: Q4 (3 mã) từ σ 0,25 px, không nhảy hơn hiện nay ở ngưỡng, tổng 1, đối xứng, offset nguyên không đổi
    if got != PINNED_M or got[0] > 3 or got[1] > 4 or any(v[3] > 1e-12 or v[4] > 1e-12 or not v[5] for v in fine.values()):
        bad.append("M")
    if fine[0.0][1] != 0:
        bad.append("M ở σ 0")
    if max(low.values()) > 8:
        bad.append("d > 1")
    print(f"CHECK FAIL: {bad}" if bad else "CHECK OK")
    return int(bool(bad))


if __name__ == "__main__":
    sys.exit(main())
