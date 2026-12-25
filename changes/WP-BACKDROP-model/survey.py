"""Khảo sát cách vẽ nền mờ cho #384 (cần numpy): với mỗi cách, bề rộng khoảng G-K2, sai số thật mô phỏng và số đột biến
bị khoảng đó bắt, trên sáu cảnh của WP-BACKDROP 6.1.

Chỉ báo số, không ghi tệp, không phải cổng. Cảnh, lọc và hằng lấy từ `model.py`; chuỗi mờ viết lại ở đây để mỗi lần ghi có
dạng lưu riêng. Hàng "8 bit mọi target" phải bằng cột 8 bit của `interval_rows` (tự kiểm lúc chạy, sai thì thoát mã 1).

Chạy: PYTHONIOENCODING=utf-8 python survey.py
"""
import functools
import math
import multiprocessing
import os
import sys

os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")  # song song theo tiến trình, trước khi nạp numpy
import numpy as np

import model as m

ADAPTERS = {"llvmpipe": (m.SRGB_DECODE_DELTA, m.INTERVAL_EPS_Q), "WARP": (m.WARP_DECODE_DELTA, m.WARP_EPS_Q)}
CODEC_EPS = 0.03  # sai số `pow` khi shader tự mã hoá sRGB (mã), giả định, chưa đo

# Dạng lưu của một target. f16: (cận tương đối dưới, trên) của một lần ghi.
S, V, D = "srgb8", "view8", "dither8"
# Cộng 0,02 ulp mỗi phía cho tổng `f32` của shader, như `HalfErrors` (Rust). llvmpipe đo được là cắt về 0; WARP đo trong CI
# cũng cắt về 0, nhưng dùng ±1 ulp cho rộng vì mới một bản đo, chưa siết theo số đo.
F_ULP, F_NEAR, F_CUT = ((a / 1024, b / 1024) for a, b in (m.HALF_WARP, (0.52, 0.52), m.HALF_LLVMPIPE))
HALF_WIDTHS = {a: (f, [row[col] for row in m.PINNED["interval_half_rows"]])  # ghim ở `backdrop_ref` và `model.py`
               for a, f, col in (("llvmpipe", F_CUT, 1), ("WARP", F_ULP, 5))}
F = F_ULP
VARIANTS = (  # (tên, nền đọc chính xác?, dạng lưu của `Down`, `H`, `V`)
    ("8 bit mọi target `*Srgb` (đã bỏ)", False, (S, S, S)),
    ("f16 chỉ `Down`", False, (F, S, S)),
    ("f16 chỉ `H`", False, (S, F, S)),
    ("f16 chỉ `V`", False, (S, S, F)),
    ("f16 `Down` và `V` (`L1`)", False, (F, S, F)),
    ("f16 mọi pass mờ, sai số ghi ±1 ulp", False, (F, F, F)),
    ("f16 mọi pass mờ, ghi làm tròn gần nhất", False, (F_NEAR,) * 3),
    ("f16 mọi pass mờ, ghi cắt về 0", False, (F_CUT,) * 3),
    ("8 bit, nhiễu ±0,5 mã trước lượng tử", False, (D, D, D)),
    ("8 bit `*Srgb`, chỉ đọc nền chính xác", True, (S, S, S)),
    ("8 bit, view unorm, shader giải mã và mã hoá", True, (V, V, V)),
    ("f16 mọi pass mờ (±1 ulp), đọc nền chính xác", True, (F, F, F)),
)
MUTANTS = (
    "PK-2 quên (1 − M)·B", "PK-6 đọc 0 ngoài G_P", "PK-7 kẹp vào T_P", "PK-8 lọc màu trên premultiplied",
    "PK-9 lọc màu trước khi mờ", "PK-10 tint dưới", "PK-21 vùng thu thiếu lề", "PK-25 tint không nhân alpha",
    "nhân cắt ở 2σ", "σ lớn hơn 5 %", "phóng lệch nửa texel", "`H` lệch một texel")
COLOR = np.array([1, 1, 1, 0], bool)[:, None, None]


def decode(code):
    s = np.clip(code, 0, 255) / 255
    return np.where(s <= 0.04045, s / 12.92, ((s + 0.055) / 1.055) ** 2.4)


def to_code(v):
    """Mã trước làm tròn của ảnh `[kênh][hàng][cột]`: ba kênh sRGB, alpha tuyến tính."""
    v = np.clip(v, 0, 1)
    return 255 * np.where(COLOR, np.where(v <= 0.0031308, 12.92 * v, 1.055 * v ** (1 / 2.4) - 0.055), v)


def from_code(code, shift=0.0):
    return np.where(COLOR, decode(code + shift), code / 255)


def rounded(code, eps, side):
    """`layer_ref::round_options`; `side` 0 là cận dưới, 1 là cận trên."""
    fl = np.floor(code)
    near = np.abs(code - fl - 0.5) < eps
    return np.clip(np.where(near, fl + side, np.floor(code + 0.5)), 0, 255)


@functools.lru_cache(maxsize=None)
def noise(shape):
    return np.array([[m.lowbias32(x | y << 16) / 2.0 ** 32 - 0.5 for x in range(shape[2])] for y in range(shape[1])])


def store_bounds(kind, side, v, delta, eps):
    sign = 1 if side else -1
    if isinstance(kind, tuple):
        return np.maximum(0.0, v + sign * (v * kind[side] + 2.0 ** -24))
    code = to_code(v)
    if kind == V:
        return from_code(np.where(COLOR, rounded(code, CODEC_EPS, side), rounded(code, 0.0, side)))
    if kind == D:
        code = np.clip(code + noise(v.shape), 0, 255)
    return from_code(rounded(code, eps, side), sign * delta)


def store_point(kind, v, table):
    """Một lần ghi thật: làm tròn đúng; giải mã theo bảng đo của adapter. `None`: không lượng tử."""
    if kind is None:
        return v
    if isinstance(kind, tuple):
        return np.clip(v, 0, None).astype(np.float16).astype(np.float64)
    code = to_code(v) + (noise(v.shape) if kind == D else 0.0)
    code = np.clip(np.floor(code + 0.5), 0, 255)
    return from_code(code, 0.0 if kind == V else table[code.astype(int)])


@functools.lru_cache(maxsize=None)
def target_codes(scene):
    _region, (x0, y0, x1, y1), at, _shape = m.INTERVAL_SCENES[scene]
    return np.array([[at(x, y) for x in range(x0, x1)] for y in range(y0, y1)]).transpose(2, 0, 1)


def root_codes(scene, box, bug=None):
    """Mã của gốc trên hộp `box`, đọc qua `read_P`."""
    region, target, _at, _shape = m.INTERVAL_SCENES[scene]
    limit = target if bug == MUTANTS[2] else region
    x, y = np.arange(box[0], box[2]), np.arange(box[1], box[3])
    p, q = np.clip(x, limit[0], limit[2] - 1), np.clip(y, limit[1], limit[3] - 1)
    ok = ((q >= target[1]) & (q < target[3]))[:, None] & ((p >= target[0]) & (p < target[2]))
    if bug == MUTANTS[1]:
        ok &= (q == y)[:, None] & (p == x)
    i, j = np.clip(p, target[0], target[2] - 1) - target[0], np.clip(q, target[1], target[3] - 1) - target[1]
    return target_codes(scene)[:, j[:, None], i[None, :]] * ok


def read_root(codes, shift):
    """Giải mã texel gốc; `shift`: độ lệch theo mã, một số hoặc bảng 256 số."""
    table = decode(np.arange(256) + shift)
    return np.concatenate([table[codes[:3]], codes[3:] / 255])


@functools.lru_cache(maxsize=None)
def conv_matrix(n, sigma, bug, cut):
    r = math.ceil(4 * sigma)
    j = np.arange(-r, r + 1)
    w = np.exp(-j * j / (2 * sigma * sigma)) * (np.abs(j) <= cut * sigma)
    w /= w.sum()
    shift = 1 if bug == MUTANTS[11] else 0
    at = np.arange(n)[None, :] - np.arange(n)[:, None] - shift + r  # chỉ số trọng số của texel cột cho hàng
    return np.where((at >= 0) & (at <= 2 * r), w[np.clip(at, 0, 2 * r)], 0.0)


@functools.lru_cache(maxsize=None)
def up_matrix(n, d, lo, hi, bug):
    k = np.zeros((hi - lo, n + 2))
    for row, p in enumerate(range(lo, hi)):
        u = (p + (0.0 if bug == MUTANTS[10] and d > 1 else 0.5)) / d - 0.5
        i = math.floor(u)
        k[row, i + 1] += 1 - (u - i)
        k[row, i + 2] += u - i
    return k[:, 1:-1]


def blur(scene, sigma, kinds, load, store, bug=None):
    """Chuỗi `Down`, `H`, `V`, song tuyến ở bậc đầy đủ. `load(mã)` đọc gốc, `store(dạng, ảnh)` ghi rồi đọc lại."""
    shape = m.INTERVAL_SCENES[scene][3]
    if sigma < 0.25:
        return load(root_codes(scene, shape, bug))
    d = m.d_sigma(sigma)
    a = m.align8(shape, 0 if bug == MUTANTS[6] else m.reach(sigma))
    img = load(root_codes(scene, a, bug))
    if d > 1:
        c, h, w = img.shape
        img = store(kinds[0], img.reshape(c, h // d, d, w // d, d).mean(axis=(2, 4)))
    real_sigma = sigma / d * (1.05 if bug == MUTANTS[9] else 1.0)
    cut = 2.0 if bug == MUTANTS[8] else math.inf
    img = store(kinds[1], img @ conv_matrix(img.shape[2], real_sigma, bug, cut).T)
    img = store(kinds[2], conv_matrix(img.shape[1], real_sigma, None, cut) @ img)
    ux = up_matrix(img.shape[2], d, shape[0] - a[0], shape[2] - a[0], bug)
    uy = up_matrix(img.shape[1], d, shape[1] - a[1], shape[3] - a[1], bug)
    return uy @ img @ ux.T


def tone_matrix(sat, bright):
    return bright * np.array(m.saturate_rows(sat))


def toned(n, tone, bug=None):
    _name, sat, bright, tint = tone
    k = tone_matrix(sat, bright)
    a = n[3]
    if bug == MUTANTS[3]:
        rgb = np.clip(np.tensordot(k, n[:3], 1), 0, 1)
    else:
        rgb = np.clip(np.tensordot(k, np.divide(n[:3], a, out=np.zeros_like(n[:3]), where=a > 0), 1), 0, 1) * a
    n1 = np.concatenate([rgb, a[None]])
    t = np.array([1.0 if bug == MUTANTS[7] and tint else tint] * 3 + [tint])[:, None, None]
    return n1 + (1 - a) * t if bug == MUTANTS[5] else t + (1 - tint) * n1


def toned_bounds(lo, hi, tone):
    _name, sat, bright, tint = tone
    k = tone_matrix(sat, bright)
    least = np.divide(lo[:3], hi[3], out=np.zeros_like(lo[:3]), where=hi[3] > 0)
    most = np.divide(hi[:3], lo[3], out=np.full_like(hi[:3], 1e12), where=lo[3] > 0)
    pos, neg = np.maximum(k, 0), np.minimum(k, 0)
    ends = (np.tensordot(pos, least, 1) + np.tensordot(neg, most, 1),
            np.tensordot(pos, most, 1) + np.tensordot(neg, least, 1))
    return [tint + (1 - tint) * np.concatenate([np.clip(e, 0, 1) * s[3], s[3:]]) for e, s in zip(ends, (lo, hi))]


@functools.lru_cache(maxsize=None)
def pane(scene):
    """Mặt nạ và chấm nội dung của lệnh ghép trên `Ŝ`."""
    x0, y0, x1, y1 = m.INTERVAL_SCENES[scene][3]
    hx, hy = (x1 - x0) / 2, (y1 - y0) / 2
    y, x = np.mgrid[y0:y1, x0:x1]
    qx, qy = np.abs(x + 0.5 - x0 - hx) - hx + 8, np.abs(y + 0.5 - y0 - hy) - hy + 8
    dist = 8 - np.hypot(np.maximum(qx, 0), np.maximum(qy, 0)) - np.minimum(np.maximum(qx, qy), 0)
    mask = np.clip(dist + 0.5, 0, 1)
    c = np.array([0.3, 0.05, 0.0, 0.5])[:, None, None] * ((x < x0 + 12) & (y < y0 + 20))
    return mask, c


def compose(scene, b, n, bug=None):
    mask, c = pane(scene)
    behind = 0.0 if bug == MUTANTS[0] else (1 - mask) * b
    return 0.25 * b + 0.75 * (c + (1 - c[3]) * (mask * n + behind))


def bounds(scene, sigma, exact, kinds, adapter):
    delta, eps = ADAPTERS[adapter]
    first = 0.0 if exact else delta
    signs = (-1, 1)
    n0 = [blur(scene, sigma, kinds, lambda q, s=s: read_root(q, signs[s] * first),
               lambda kind, v, s=s: store_bounds(kind, s, v, delta, eps)) for s in (0, 1)]
    own = root_codes(scene, m.INTERVAL_SCENES[scene][3])
    for tone in m.INTERVAL_TONES:
        n = toned_bounds(n0[0], n0[1], tone)
        yield [rounded(to_code(compose(scene, read_root(own, signs[s] * first), n[s])), eps, s) for s in (0, 1)]


def image(scene, sigma, exact, kinds, table, bug=None):
    """Ảnh cuối (mã chưa làm tròn) của mỗi lọc, theo một adapter ghi đúng và giải mã theo `table`."""
    zero = np.zeros(256)

    def load(q):
        return read_root(q, zero if exact else table)

    own = load(root_codes(scene, m.INTERVAL_SCENES[scene][3]))
    n0 = blur(scene, sigma, kinds, load, lambda kind, v: store_point(kind, v, table), bug)
    for tone in m.INTERVAL_TONES:
        n = toned(n0, tone, bug)
        if bug == MUTANTS[4]:
            n = blur(scene, sigma, kinds, lambda q: toned(load(q), tone), lambda kind, v: store_point(kind, v, table))
        yield to_code(compose(scene, own, n, bug))


def survey(job):
    adapter, (_name, exact, kinds) = job
    table = np.array(m.SRGB_DECODE_MEASURED if adapter == "llvmpipe" else (0.0,) * 256)
    rows, caught, outside = [], {bug: dict.fromkeys((s[0] for s in m.INTERVAL_SCENES), 0) for bug in MUTANTS}, 0
    for scene in m.INTERVAL_SCENES:
        most = over = err = bad = 0
        for sigma in m.INTERVAL_SIGMAS:
            box = list(bounds(scene, sigma, exact, kinds, adapter))
            width = np.array([hi - lo for lo, hi in box])
            most, over = max(most, int(width.max())), over + int((width > m.INTERVAL_LIMIT).sum())
            got = [np.floor(v + 0.5) for v in image(scene, sigma, exact, kinds, table)]
            ideal = image(scene, sigma, True, (None,) * 3, np.zeros(256))
            e = np.array([np.abs(g - w) for g, w in zip(got, ideal)])
            err, bad = max(err, e.max()), bad + int((e > 3).sum())
            outside += sum(int(((g < lo) | (g > hi)).sum()) for g, (lo, hi) in zip(got, box))
            for bug in MUTANTS if sigma <= 24 else ():
                for g, (lo, hi) in zip(image(scene, sigma, exact, kinds, table, bug), box):
                    g = np.floor(g + 0.5)
                    n = int(((g < lo - 1) | (g > hi + 1)).sum())  # G-K2: [lo − 1, hi + 1]
                    caught[bug][scene[0]] += n
        rows.append((most, over, err, bad))
    return rows, caught, outside


def target_bytes():
    """Byte target của ba cảnh ngân sách với target mờ 4 B (cách đã bỏ) và 8 B mỗi texel (`B̂` luôn 4)."""
    cases = [("S-BD4 1080p, σ 24", (1920, 1080), 24), ("S-BD4 1440p, σ 24", (2560, 1440), 24),
             ("S-BD4 1080p, σ 4 (`d` = 1)", (1920, 1080), 4)]
    for name, dst, sigma in cases:
        for k in range(4):
            ps = [m.panel(b, dst, sigma, k) for b in m.quadrants(*dst)]
            lvl, bhat = m.sum_key(ps, "lvl"), m.sum_key(ps, "bhat")
            yield name, k, bhat, bhat + lvl * 4 // m.BLUR_BPP, bhat + lvl


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    fails = 0
    jobs = [(a, v) for a in ADAPTERS for v in VARIANTS]
    with multiprocessing.Pool(6) as pool:
        results = dict(zip(((a, v[0]) for a, v in jobs), pool.map(survey, jobs, chunksize=1)))
    for adapter, col in (("llvmpipe", 3), ("WARP", 7)):
        done = [(name, *results[adapter, name]) for name, *_rest in VARIANTS]
        print(f"\nBề rộng khoảng (mã), cặp của {adapter}; trong ngoặc: pixel-kênh rộng hơn {m.INTERVAL_LIMIT} mã")
        for name, rows, _c, _o in done:
            print(f"| {name} | " + " | ".join(f"{w} ({n})" if n else str(w) for w, n, _e, _b in rows) + " |")
        want = [row[col] for row in m.PINNED["interval_rows"]]
        if [r[0] for r in done[0][1]] != want:
            fails += 1
            print(f"FAIL: hàng 8 bit khác `interval_rows` {want}")
        half, pinned = HALF_WIDTHS[adapter]
        got = next([r[0] for r in rows] for (_n, exact, kinds), (_d, rows, _c, _o) in zip(VARIANTS, done)
                   if not exact and kinds == (half,) * 3)
        if got != pinned:
            fails += 1
            print(f"FAIL: f16 của {adapter} rộng {got}, ghim ở `backdrop_ref` {pinned}")
        print(f"\nSai số thật mô phỏng so thuật toán f64 (mã), giải mã của {adapter}: lớn nhất / pixel-kênh lệch > 3 mã")
        for name, rows, _c, out in done:
            print(f"| {name} | " + " | ".join(f"{e:.2f} / {b}" for _w, _n, e, b in rows) + f" | ngoài khoảng: {out} |")
        print(f"\nĐột biến bị G-K2 bắt ({adapter}): số bắt ở mọi cảnh, số bắt ở riêng cảnh (c), đột biến sống")
        for name, _r, caught, _o in done:
            alive = [b for b in MUTANTS if not any(caught[b].values())]
            in_c = sum(caught[b]["c"] > 0 for b in MUTANTS)
            total = sum(sum(caught[b].values()) for b in MUTANTS)
            print(f"| {name} | {len(MUTANTS) - len(alive)}/{len(MUTANTS)} | {in_c} | pixel-kênh bắt được {total} | "
                  f"{', '.join(alive) or '—'} |")
    print("\nByte target của khung")
    for name, k, bhat, narrow, f16 in target_bytes():
        print(f"| {name} | k = {k} | `B̂` {bhat} | 8 bit {narrow} | f16 {f16} | +{100 * (f16 - narrow) / narrow:.1f} % |")
    print("SURVEY FAIL" if fails else "SURVEY OK")
    return fails


if __name__ == "__main__":
    sys.exit(main())
