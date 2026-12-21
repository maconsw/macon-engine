#!/usr/bin/env python3
"""Mô hình số của kế hoạch WP-BACKDROP và WP-GLASS/WP-REFRACT: nguồn duy nhất của mọi số "tính"/"mô hình".

Chạy (chỉ thư viện chuẩn, không ghi tệp):
    python3 changes/WP-BACKDROP-model/model.py           # in mọi số
    python3 changes/WP-BACKDROP-model/model.py --check   # thêm: so số ghim; kiểm mỗi số trích trong hai tệp kế
                                                          # hoạch đúng ở khối (hàng bảng, đoạn) của nó; số sai cũ
                                                          # vắng; rồi chạy đột biến để chứng minh bộ kiểm đỏ khi sai
Dòng cuối của --check: "MODEL OK: ..." (mã thoát 0) hoặc "MODEL FAIL: ..." (mã thoát 1).

Quy ước: pixel vật lý, toạ độ khung; byte là 4 B/px (định dạng đích); số kiểu Việt (dấu chấm ngăn nghìn, dấu phẩy
thập phân) chỉ dùng khi tìm trong tệp kế hoạch.
"""

import math
import os
import re
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PLAN_DIR = os.path.dirname(HERE)
BACKDROP_MD = os.path.join(PLAN_DIR, "WP-BACKDROP.md")
GLASS_MD = os.path.join(PLAN_DIR, "WP-GLASS.md")

# ---------------------------------------------------------------------------------------------
# Hàm của WP-BLUR 3.3 và WP-BACKDROP 3.3 (σ tính bằng px).


def reach(s):
    """Tầm của chuỗi mờ ở bậc thô nhất (WP-BLUR 3.3); 0 khi σ dưới ngưỡng đồng nhất."""
    return 0 if s < 0.25 else 8 * math.ceil(s / 2) + 11


def d_sigma(s):
    """Bậc hạ mẫu gốc `d_σ`: bậc nhỏ nhất trong 1, 2, 4, 8 có σ/d ≤ 8."""
    for d in (1, 2, 4, 8):
        if s / d <= 8:
            return d
    return 8


def kernel(s, d):
    """Bán kính nhân `K = ⌈4σ/d⌉` (chỉ dùng cho số lần đọc, chỉ báo)."""
    return math.ceil(4 * s / d)


def align8(box, r):
    """`align8(box ⊕ r)`: nới hộp `r` px rồi ra lưới 8ℤ² của toạ độ khung (Q-K6)."""
    x0, y0, x1, y1 = box
    return (
        math.floor((x0 - r) / 8) * 8,
        math.floor((y0 - r) / 8) * 8,
        math.ceil((x1 + r) / 8) * 8,
        math.ceil((y1 + r) / 8) * 8,
    )


def clip_to(box, dst):
    """`Ŝ = box ∩ D`."""
    return (max(box[0], 0), max(box[1], 0), min(box[2], dst[0]), min(box[3], dst[1]))


def size(box):
    return box[2] - box[0], box[3] - box[1]


def panel(box, dst, sigma_px, k=0, m_refr=0):
    """Một lớp backdrop chạy thật ở bậc `k` (P-K, WP-BACKDROP 3.4–3.5).

    `m_refr` = `⌈Δmax × scale⌉` của WP-REFRACT (0 khi không khúc xạ). Trả byte target, pass hiệu ứng, lần đọc.
    """
    s_hat = clip_to(box, dst)
    sw, sh = size(s_hat)
    sb = sw * sh
    bhat = 4 * sb
    if sigma_px < 0.25:
        if m_refr == 0:  # đường 3c: không pass, N đọc từ B̂
            return dict(path="3c", d=None, r=0, A=None, lvl=0, bhat=bhat, X=0, total=bhat, passes=0, reads=2 * sb)
        r = m_refr + 1  # đường 3d: +1 vết song tuyến (WP-BACKDROP 3.3)
        a = align8(s_hat, r)
        aw, ah = size(a)
        x = 4 * aw * ah
        return dict(path="3d", d=1, r=r, A=(aw, ah), lvl=0, bhat=bhat, X=x, total=bhat + x, passes=1,
                    reads=aw * ah + sb * (1 + 4))
    ds = d_sigma(sigma_px)
    d = min(8, ds * 2 ** k)
    r = reach(sigma_px) + m_refr
    a = align8(s_hat, r)
    aw, ah = size(a)
    lw, lh = aw // d, ah // d
    lvl = 2 * 4 * lw * lh
    kk = kernel(sigma_px, d)
    reads = (0 if d == 1 else aw * ah) + 2 * (2 * kk + 1) * lw * lh + sb * (1 + (1 if d == 1 else 4))
    return dict(path="3a" if d == 1 else "3b", d=d, ds=ds, r=r, A=(aw, ah), level=(lw, lh), lvl=lvl, bhat=bhat,
                X=0, total=lvl + bhat, passes=2 if d == 1 else 3, reads=reads)


def quadrants(w, h):
    hw, hh = w // 2, h // 2
    return [(x, y, x + hw, y + hh) for x in (0, hw) for y in (0, hh)]


def sum_key(ps, key):
    return sum(p[key] for p in ps)


def gl1_box(s):
    """S-GL1: bảng 400 × 300 dp tại (100, 100) dp, hộp pixel làm tròn ra ngoài."""
    return (math.floor(100 * s), math.floor(100 * s), math.ceil(500 * s), math.ceil(400 * s))


def gl1_dst(s):
    return (1920, 1080) if s <= 1 else (2560, 1440)


# ---------------------------------------------------------------------------------------------
# Luật bố trí WGSL ở không gian địa chỉ uniform (offset căn theo align, cỡ struct làm tròn lên align lớn nhất).


def ru(a, x):
    return (x + a - 1) // a * a


def layout(fields):
    off, maxal = 0, 1
    for _name, sz, al in fields:
        off = ru(al, off) + sz
        maxal = max(maxal, al)
    return off, ru(maxal, off)


V4, V2, S1 = (16, 16), (8, 8), (4, 4)
ALIGN = 256  # min_uniform_buffer_offset_alignment của Limits::default()

# EffectParams của WP-BLUR 3.7 (bảng U-B), thêm hai trường của WP-BACKDROP 3.6.
EFFECT_PARAMS_BLUR = [("weights", 528, 16), ("color", *V4), ("mask_rect", *V4), ("mask_radii", *V4),
                      ("origin", *V2), ("offset", *V2), ("dir", *V2), ("k", *S1), ("d", *S1), ("flags", *S1)]
EFFECT_PARAMS_BACKDROP = EFFECT_PARAMS_BLUR + [("read_box", *V4), ("clamp_box", *V4)]
# BackdropParams của WP-BACKDROP 3.6.
BACKDROP_PARAMS = [("w_rows", 48, 16), ("tint", *V4), ("fallback", *V4), ("mask_rect", *V4), ("mask_radii", *V4),
                   ("bhat_origin", *V2), ("n_origin", *V2), ("c_origin", *V2), ("opacity", *S1), ("d", *S1),
                   ("flags", *S1)]
# Đuôi bộ lọc có thẻ loại của WP-GLASS A.3.3.
FILTER_TAIL = [("kinds", *V4), ("seeds", *V4), ("params", 320, 16)]
BACKDROP_PARAMS_GLASS = BACKDROP_PARAMS + [("glass", *V4)] + FILTER_TAIL + [("anchor", *V2), ("count", *S1)]
COMPOSE_PARAMS = FILTER_TAIL + [("mask_rect", *V4), ("mask_radii", *V4), ("anchor", *V2), ("c_origin", *V2),
                                ("opacity", *S1), ("flags", *S1), ("count", *S1)]
SINGLE_FILTER_PARAMS = [("kinds", *V4), ("seeds", *V4), ("params", 80, 16), ("anchor", *V2), ("src_origin", *V2),
                        ("mask_rect", *V4), ("mask_radii", *V4), ("flags", *S1)]

# ---------------------------------------------------------------------------------------------
# Lọc màu (WP-BACKDROP 3.6 bước 4–5) và công thức ghép `0019:134`.

LUMA = (0.2126, 0.7152, 0.0722)


def saturate_rows(s):
    return [tuple((1 - s) * LUMA[j] + (s if i == j else 0.0) for j in range(3)) for i in range(3)]


def backdrop_filter(n0, s, b, tint):
    r, g, bb, a = n0
    if a == 0:
        n1 = (0.0, 0.0, 0.0, 0.0)
    else:
        c = (r / a, g / a, bb / a)
        y = sum(l * x for l, x in zip(LUMA, c))
        c = [min(1.0, max(0.0, b * (y + s * (x - y)))) for x in c]
        n1 = (c[0] * a, c[1] * a, c[2] * a, a)
    return tuple(tint[i] + (1 - tint[3]) * n1[i] for i in range(4))


def compose(b, n, c, m, o):
    return tuple((1 - o) * b[i] + o * (c[i] + (1 - c[3]) * (m * n[i] + (1 - m) * b[i])) for i in range(4))


def compose_old_src_over(b, n, c, m, o):
    return tuple(o * (c[i] + (1 - c[3]) * m * n[i]) + (1 - o * (c[3] + (1 - c[3]) * m * n[3])) * b[i]
                 for i in range(4))


# ---------------------------------------------------------------------------------------------
# Hạt (WP-GLASS A.3.1) và đuôi bộ lọc (A.3.3).

M32 = 0xFFFFFFFF


def lowbias32(v):
    v &= M32
    v ^= v >> 16
    v = (v * 0x7FEB352D) & M32
    v ^= v >> 15
    v = (v * 0x846CA68B) & M32
    v ^= v >> 16
    return v


def noise_hash(x, y, seed):
    return lowbias32((x & M32) ^ lowbias32((y & M32) ^ lowbias32(seed)))


def noise_value(x, y, seed):
    return (noise_hash(x, y, seed) >> 8) * 2.0 ** -24 - 0.5


def apply_noise(px, amount, seed, x, y):
    r, g, b, a = px
    if a == 0:
        return px
    v = noise_value(x, y, seed)
    return tuple(min(a, max(0.0, ch + amount * v * a)) for ch in (r, g, b)) + (a,)


def apply_brightness_matrix(px, k):
    """`ColorMatrix::brightness(k)` theo năm bước QĐ-6: bỏ nhân alpha, nhân ma trận, kẹp, nhân lại."""
    r, g, b, a = px
    if a == 0:
        return px
    c = [min(1.0, max(0.0, k * ch / a)) for ch in (r, g, b)]
    return (c[0] * a, c[1] * a, c[2] * a, a)


CM_IDENTITY = tuple(1.0 if i in (0, 6, 12, 18) else 0.0 for i in range(20))


def apply_color_matrix(px, m):
    """`ColorMatrix` đủ 4 × 5 theo năm bước QĐ-6 trên pixel premultiplied: alpha 0 giữ trong suốt; bỏ nhân alpha, nhân
    ma trận (hàng chính, cột 5 là hằng), kẹp `[0, 1]`, nhân lại bằng alpha mới."""
    r, g, b, a = px
    if a == 0:
        return px
    c = (r / a, g / a, b / a, a)
    o = [min(1.0, max(0.0, sum(m[5 * i + j] * c[j] for j in range(4)) + m[5 * i + 4])) for i in range(4)]
    return (o[0] * o[3], o[1] * o[3], o[2] * o[3], o[3])


def over(s, b):
    """src-over premultiplied `s over b`."""
    return tuple(s[i] + (1 - s[3]) * b[i] for i in range(4))


def run_tail(px, tail, x, y):
    for op in tail:
        if op[0] == "noise":
            px = apply_noise(px, op[1], op[2], x, y)
        else:
            px = apply_brightness_matrix(px, op[1])
    return px


def srgb_code(lin):
    lin = min(1.0, max(0.0, lin))
    s = 12.92 * lin if lin <= 0.0031308 else 1.055 * lin ** (1 / 2.4) - 0.055
    return int(math.floor(255 * s + 0.5))


TAIL_AMOUNT, TAIL_BRIGHT = 0.5, 0.5
TAILS = {
    "T1 [Noise(1), CM, Noise(2)]": [("noise", TAIL_AMOUNT, 1), ("cm", TAIL_BRIGHT), ("noise", TAIL_AMOUNT, 2)],
    "T2 [CM, Noise(1), Noise(2)]": [("cm", TAIL_BRIGHT), ("noise", TAIL_AMOUNT, 1), ("noise", TAIL_AMOUNT, 2)],
    "T3 [Noise(1), CM, Noise(1)]": [("noise", TAIL_AMOUNT, 1), ("cm", TAIL_BRIGHT), ("noise", TAIL_AMOUNT, 1)],
}
TAIL_PIXELS = [(8, 8), (9, 8), (10, 8), (11, 8)]  # toạ độ tương đối gốc neo
TAIL_CONTENT_CODE = 231  # nội dung đục xám, mã sRGB 8 bit (lưu chính xác trong target C 8 bit)


def srgb_decode(code):
    s = code / 255
    return s / 12.92 if s <= 0.04045 else ((s + 0.055) / 1.055) ** 2.4


TAIL_CONTENT = (srgb_decode(TAIL_CONTENT_CODE),) * 3 + (1.0,)  # premultiplied tuyến tính
GLASS_NOISE = 0.03  # `noise` của preset `glass` (ADR 4.4)
NOISE_SRGB_BASES = (0, 32, 64, 128, 192, 255)  # nền xám đục (mã sRGB) của bảng biên độ hạt R-G2

# ---------------------------------------------------------------------------------------------
# Khúc xạ (ADR 0019 QĐ-7; WP-GLASS B.2, C-R1).

K_DISP = 0.5
MAX_OFFSET_DP = 64.0
MAX_THICKNESS_DP = 1024.0  # đề xuất của WP-GLASS B.2 (kẹp thickness nhất quán)
F32_MAX = struct.unpack("f", struct.pack("I", 0x7F7FFFFF))[0]


def f32(x):
    return struct.unpack("f", struct.pack("f", x))[0]


def dmax64(th, ior, bevel, disp):
    if bevel <= 0:
        return 0.0
    return min(MAX_OFFSET_DP, (1 + K_DISP * disp) * 2 * th * (1 - 1 / ior))


def dmax32(th, ior, bevel, disp):
    if bevel <= 0:
        return 0.0
    t = f32(f32(1) + f32(K_DISP * disp))
    t = f32(t * 2)
    t = f32(t * th)
    u = f32(1 - f32(1 / f32(ior)))
    return min(MAX_OFFSET_DP, f32(t * u))


def f32r(x):
    """Làm tròn về `f32` như phép tính `f32` của shader: tràn ⇒ ±∞, NaN giữ NaN."""
    if x != x or math.isinf(x):
        return x
    try:
        return struct.unpack("f", struct.pack("f", x))[0]
    except OverflowError:
        return math.copysign(math.inf, x)


COLOR_MATRIX_COEFF_MAX = 2.0 ** 64  # trần |hệ số| hữu hạn của `ColorMatrix` (WP-GLASS A.3.4, C-G10, Q-G12)


def normalize_color_matrix(m):
    """Hàm chuẩn hoá dùng chung của `ColorMatrix` (A.3.4): không hữu hạn ⇒ IDENTITY (ADR); hữu hạn kẹp ±2^64."""
    if not all(math.isfinite(v) for v in m):
        return [1.0 if i in (0, 6, 12, 18) else 0.0 for i in range(20)]
    return [min(COLOR_MATRIX_COEFF_MAX, max(-COLOR_MATRIX_COEFF_MAX, v)) for v in m]


def cm_row_f32(row, c, order):
    """Một hàng `c'_i = Σ m_j c_j + m_4` bằng `f32`: `ltr` cộng trái sang phải, `pair` cộng theo cặp (thứ tự khác)."""
    p = [f32r(row[j] * c[j]) for j in range(4)]
    if order == "ltr":
        s = p[0]
        for v in p[1:] + [row[4]]:
            s = f32r(s + v)
        return s
    return f32r(f32r(f32r(p[0] + p[1]) + f32r(p[2] + p[3])) + row[4])


def clamp_thickness(th):
    """Kẹp `thickness` của WP-GLASS B.2: NaN/âm ⇒ 0; mọi giá trị khác (gồm +∞) kẹp vào [0, MAX_THICKNESS_DP]."""
    if th != th or th < 0:
        return 0.0
    return min(th, MAX_THICKNESS_DP)


X17 = [  # (ca, thickness, ior, bevel, dispersion, scale, σ_b = 0?)
    ("1", 12, 1.5, 18, 0, 2, False), ("2", 12, 1.5, 18, 1, 2, False), ("3", 12, 1.5, 18, 0.5, 2, False),
    ("4", 60, 2, 18, 1, 1, False), ("5", 100, 3, 18, 0, 1, False), ("6", 12, 1.5, 0, 1, 2, False),
    ("7", 10, 1.33, 18, 0, 1.5, False), ("8", 12, 1.5, 18, 0, 2, True),
]

# ---------------------------------------------------------------------------------------------
# Tính mọi số.


def compute():
    out = {}

    def put(k, v):
        assert k not in out, k
        out[k] = v

    # S-BD4 (bốn ô góc phần tư, σ 24 px) ở 1080p và 1440p, k = 0..3.
    for (w, h), tag in (((1920, 1080), "1080"), ((2560, 1440), "1440")):
        for k in range(4):
            ps = [panel(b, (w, h), 24, k) for b in quadrants(w, h)]
            pre = f"sbd4_{tag}_k{k}"
            put(pre + "_total", sum_key(ps, "total"))
            put(pre + "_reads", sum_key(ps, "reads"))
            if k == 0:
                put(pre + "_panel", (ps[0]["d"], ps[0]["r"], ps[0]["A"], ps[0]["level"], ps[0]["lvl"], ps[0]["bhat"]))
                put(pre + "_lvl_sum", sum_key(ps, "lvl"))
                put(pre + "_bhat_sum", sum_key(ps, "bhat"))
                put(pre + "_effect_passes", sum_key(ps, "passes"))
                put(pre + "_capture_copy_per_panel", 4 * ps[0]["A"][0] * ps[0]["A"][1])
    p1080 = panel(quadrants(1920, 1080)[0], (1920, 1080), 24)
    put("sbd4_1080_mib", round(out["sbd4_1080_k0_total"] / 2 ** 20, 2))
    put("sbd4_1440_mib", round(out["sbd4_1440_k0_total"] / 2 ** 20, 2))
    put("sbd4_1080_bhat_share_k0_pct", round(100 * out["sbd4_1080_k0_bhat_sum"] / out["sbd4_1080_k0_total"]))
    put("sbd4_1080_bhat_share_k1_pct", round(100 * out["sbd4_1080_k0_bhat_sum"] / out["sbd4_1080_k1_total"]))
    put("sbd4_1080_lvl_mib", round(out["sbd4_1080_k0_lvl_sum"] / 2 ** 20, 2))
    put("sbd4_render_passes", 5 + out["sbd4_1080_k0_effect_passes"])  # 5 đoạn gốc + pass mờ
    put("sbd4_extra_passes", 4 + out["sbd4_1080_k0_effect_passes"])  # 4 đoạn mới + pass mờ
    put("sbd4_capture_copy_mb", round(p1080["A"][0] * p1080["A"][1] * 4 / 1e6, 1))
    # MSAA (A.6): B̂ theo mẫu.
    per_sample = 4 * out["sbd4_1080_k0_bhat_sum"]
    put("sbd4_1080_bhat_per_sample", per_sample)
    put("sbd4_1080_bhat_per_sample_extra", per_sample - out["sbd4_1080_k0_bhat_sum"])
    bg = [0.0, 0.0, 1.0, 1.0]
    b_res = sum(bg) / 4
    after = [b_res] * 4
    prim = [1.0, 1.0, None, None]
    put("msaa_resolve_before", b_res)
    put("msaa_with_backdrop", sum((p if p is not None else a) for p, a in zip(prim, after)) / 4)
    put("msaa_without_backdrop", sum((p if p is not None else a) for p, a in zip(prim, bg)) / 4)
    # R (N-K5).
    put("r_1080", 4 * 1920 * 1080)
    put("r_1440", 4 * 2560 * 1440)
    # S-GL1 scale 1; 1,5; 2.
    for s in (1, 1.5, 2):
        p = panel(gl1_box(s), gl1_dst(s), 20 * s)
        put(f"sgl1_s{s}_total", p["total"])
        put(f"sgl1_s{s}_panel", (p["d"], p["r"], p["A"], p["lvl"], p["bhat"], p["passes"]))
    # S-BDFS (tấm phủ cả đích, σ 20 px).
    for (w, h), tag in (((1920, 1080), "1080"), ((2560, 1440), "1440")):
        p = panel((0, 0, w, h), (w, h), 20)
        put(f"sbdfs_{tag}_total", p["total"])
        put(f"sbdfs_{tag}_reads", p["reads"])
    # S-BD4σ4 (N-K7).
    ps = [panel(b, (1920, 1080), 4) for b in quadrants(1920, 1080)]
    put("sbd4s4_total", sum_key(ps, "total"))
    put("sbd4s4_mib", round(sum_key(ps, "total") / 2 ** 20, 2))
    put("sbd4s4_reads", sum_key(ps, "reads"))
    put("sbd4s4_reads_ratio", round(sum_key(ps, "reads") / out["sbd4_1080_k0_reads"], 1))
    # σ 0 không khúc xạ (đường 3c): B̂ cỡ Ŝ.
    put("sigma0_quadrant_total", panel((0, 0, 960, 540), (1920, 1080), 0)["total"])
    # Ca cố định của thang H-K (3.8).
    lad = [panel((0, 0, 256, 256), (512, 512), 24, k) for k in range(4)]
    put("ladder_r", lad[0]["r"])
    put("ladder_A_box", align8((0, 0, 256, 256), lad[0]["r"]))
    put("ladder_A", lad[0]["A"])
    put("ladder_bhat", lad[0]["bhat"])
    put("ladder_lvl", tuple(p["lvl"] for p in lad))
    put("ladder_total", tuple(p["total"] for p in lad))
    put("ladder_d", tuple(p["d"] for p in lad))
    put("ladder_uniform", (3 + 1) * ru(ALIGN, layout(EFFECT_PARAMS_BACKDROP)[1]))
    # Giới hạn cạnh texture theo bậc (3.12): A/d chứ không phải A.
    limit = 8192
    for name, box, dst, sig in (("toolarge_s4", (0, 0, 8192, 512), (8192, 1024), 4),
                                ("toolarge_s256", (0, 0, 8192, 512), (8192, 1024), 256)):
        rows = []
        for k in range(4):
            p = panel(box, dst, sig, k)
            edge = max(p["A"]) if p["d"] == 1 else max(p["level"])
            rows.append((k, p["d"], max(p["A"]), edge, edge <= limit))
        put(name, tuple(rows))
    put("reach_256", reach(256))
    # Uniform (3.6, WP-GLASS A.3.3).
    for name, fields in (("effect_params", EFFECT_PARAMS_BLUR), ("effect_params_backdrop", EFFECT_PARAMS_BACKDROP),
                         ("backdrop_params", BACKDROP_PARAMS), ("backdrop_params_glass", BACKDROP_PARAMS_GLASS),
                         ("compose_params", COMPOSE_PARAMS), ("single_filter_params", SINGLE_FILTER_PARAMS)):
        raw, sz = layout(fields)
        put(name, (raw, sz, ru(ALIGN, sz)))
    put("ub_slot_stride", ru(ALIGN, layout(EFFECT_PARAMS_BACKDROP)[1]))
    # BackdropFilter: 5 f32 + tint (4 f32) + Option<Color> (thẻ 4 + 4 f32), căn 4.
    put("backdrop_filter_bytes", 5 * 4 + 16 + (4 + 16))
    # ColorMatrix của WP-GLASS: [f32; 20].
    put("color_matrix_bytes", 20 * 4)
    # Lọc màu: ca tay A.4 và hệ số khuếch đại của ma trận bão hoà 1,8.
    t = (0.12, 0.12, 0.12, 0.12)
    zero = (0.0, 0.0, 0.0, 0.0)
    rnd = lambda v: tuple(round(x, 6) for x in v)  # noqa: E731
    put("filter_case1", rnd(backdrop_filter((0.5, 0.25, 0.125, 1), 1.8, 1, t)))
    put("filter_case2", rnd(backdrop_filter((0.1, 0.05, 0.025, 0.2), 1.8, 1, zero)))
    put("filter_case3", rnd(backdrop_filter((0.4, 0.4, 0.4, 0.5), 1, 2, zero)))
    y = 0.2126 * 0.5 + 0.7152 * 0.25 + 0.0722 * 0.125
    put("filter_case1_blue_before_clamp", round(y + 1.8 * (0.125 - y), 4))
    bk, m, o, c = (0.2, 0.2, 0.2, 0.4), 0.5, 0.5, (0.3, 0, 0, 0.5)
    n = backdrop_filter((0.5, 0.25, 0.125, 1), 1.8, 1, t)
    put("compose_case4", rnd(compose(bk, n, c, m, o)))
    put("compose_case4_old", rnd(compose_old_src_over(bk, n, c, m, o)))
    n = backdrop_filter((0.1, 0.05, 0.025, 0.2), 1.8, 1, zero)
    put("compose_case5", rnd(compose(bk, n, c, m, o)))
    put("compose_case5_old", rnd(compose_old_src_over(bk, n, c, m, o)))
    rows = saturate_rows(1.8)
    put("sat18_rows", tuple(tuple(round(x, 5) for x in r) for r in rows))
    put("sat18_row_abs_sums", tuple(round(sum(abs(x) for x in r), 2) for r in rows))
    # Hạt: trung bình phân bố; biên độ của amount 0,03 (R-G2). Đơn vị tuyến tính: amount · 0,5 trên kênh premultiplied
    # tuyến tính; "× 255" chỉ là bước lượng tử TUYẾN TÍNH 8 bit, không phải mã sRGB của ảnh kiểm chứng.
    put("noise_mean", -(2.0 ** -25))
    put("noise_mean_below_bound", 2.0 ** -25 < 2.0 ** -17 / 255)
    amp = GLASS_NOISE * 0.5
    put("noise_003_linear", amp)
    put("noise_003_linear_code_amplitude", round(amp * 255, 1))
    # Trong không gian mã sRGB 8 bit (ảnh kiểm chứng): nền xám đục mã c, hạt ±amp ⇒ (c, số mã lên, số mã xuống).
    steps = {c: (srgb_code(srgb_decode(c) + amp) - c, c - srgb_code(srgb_decode(c) - amp)) for c in range(256)}
    put("noise_003_srgb_steps", tuple((c,) + steps[c] for c in NOISE_SRGB_BASES))
    worst = max(range(256), key=lambda c: max(steps[c]))
    best = min(range(256), key=lambda c: max(steps[c]))
    put("noise_003_srgb_max", (max(steps[worst]), worst))
    put("noise_003_srgb_min", (max(steps[best]), best))
    # Ca cụ thể: pixel (9, 8), seed 1, nền đen đục: mã sRGB sau hạt.
    put("noise_003_case_9_8", srgb_code(apply_noise((0.0, 0.0, 0.0, 1.0), GLASS_NOISE, 1, 9, 8)[0]))
    # Đuôi bộ lọc trộn loại (gl3 compose_mixed_tail_order_gpu).
    put("tail_hashes", tuple((x, y, noise_hash(x, y, 1), noise_hash(x, y, 2)) for x, y in TAIL_PIXELS))
    codes = {}
    for name, tail in TAILS.items():
        codes[name] = tuple(srgb_code(run_tail(TAIL_CONTENT, tail, x, y)[0]) for x, y in TAIL_PIXELS)
    put("tail_codes", tuple((name, codes[name]) for name in TAILS))
    names = list(TAILS)
    min_gap = min(max(abs(a - b) for a, b in zip(codes[p], codes[q]))
                  for i, p in enumerate(names) for q in names[i + 1:])
    put("tail_min_pair_gap_codes", min_gap)
    # Thứ tự mặt nạ (ADR 0019 bước 2: `M` nhân khi `C` được đọc lần đầu, TRƯỚC bộ lọc đầu tiên): pixel mép `M = 0,5`,
    # nội dung đục, ma trận `IDENTITY` với hàng alpha `a' = 0,5·a + 0,25`. Đúng: `filters(M·C)`; sai: `M·filters(C)`.
    mm = list(CM_IDENTITY)
    mm[18], mm[19] = 0.5, 0.25
    cm_c, cm_m = (0.6, 0.3, 0.1, 1.0), 0.5
    put("mask_order_case", (cm_m, rnd(apply_color_matrix(tuple(cm_m * v for v in cm_c), mm)),
                            rnd(tuple(cm_m * v for v in apply_color_matrix(cm_c, mm)))))
    # Dải tràn ngoài hình (WP-BACKDROP 3.4 pass 5): `C'` sau `Blur` tại một pixel ngoài `Ŝ`, đuôi `[brightness(0,5)]`,
    # nền xanh đục, `o = 1`. Đúng: `(o·tail(C')) over B`; blit thẳng (bỏ đuôi): `(o·C') over B`.
    st_c, st_b = (0.4, 0.4, 0.4, 0.5), (0.0, 0.0, 1.0, 1.0)
    put("strip_tail_case", (rnd(over(apply_brightness_matrix(st_c, 0.5), st_b)), rnd(over(st_c, st_b))))
    # ColorMatrix: hệ số f32::MAX trái dấu (A.3.4, C-G10, test `color_matrix_gpu_huge_coeffs`). Nội dung trắng đục
    # (c = (1, 1, 1, 1)), hàng R = [MAX, MAX, −MAX, −MAX, 0]: đúng toán học là 0.
    row = [F32_MAX, F32_MAX, -F32_MAX, -F32_MAX, 0.0]
    white = (1.0, 1.0, 1.0, 1.0)
    nrow = normalize_color_matrix(row + [0.0] * 15)[:5]
    put("cm_overflow_exact", sum(int(v) for v in row))  # số nguyên chính xác: 0
    put("cm_overflow_raw", (repr(cm_row_f32(row, white, "ltr")), repr(cm_row_f32(row, white, "pair"))))
    put("cm_overflow_normalized_row", tuple(repr(v) for v in nrow))
    put("cm_overflow_normalized", (repr(cm_row_f32(nrow, white, "ltr")), repr(cm_row_f32(nrow, white, "pair"))))
    put("cm_coeff_max_is_f32", f32r(COLOR_MATRIX_COEFF_MAX) == COLOR_MATRIX_COEFF_MAX)
    # Chặn trên |c'| khi |m| ≤ 2^64 và |c| ≤ 255 (c = R/A, A ≥ 1/255 trên target 8 bit): 4 · 2^64 · 255 + 2^64.
    put("cm_bound_worst_log2", round(math.log2(4 * COLOR_MATRIX_COEFF_MAX * 255 + COLOR_MATRIX_COEFF_MAX), 2))
    put("f32_max_log2", round(math.log2(F32_MAX), 2))
    # Biên an toàn: k lớn nhất để |c| ≤ 2^k vẫn giữ 4 · 2^64 · 2^k + 2^64 ≤ f32::MAX.
    put("cm_safe_c_log2", max(k for k in range(200) if 4 * COLOR_MATRIX_COEFF_MAX * 2.0 ** k + COLOR_MATRIX_COEFF_MAX
                              <= F32_MAX))
    # Khúc xạ: bảng X17 (a), biến thể làm tròn (PR-1..PR-4).
    x17 = []
    for case, th, ior, bevel, disp, sc, sigma0 in X17:
        dm = dmax64(th, ior, bevel, disp)
        cc = dm * sc
        m_ = math.ceil(cc) + (1 if sigma0 and cc > 0 else 0)
        fc = f32(dmax32(th, ior, bevel, disp) * sc)
        x17.append((case, repr(dm), repr(cc), m_, math.floor(cc), round(cc), math.ceil(cc - 1e-6), math.ceil(fc)))
    put("x17", tuple(x17))
    # Nguồn sai số của ca (2): thừa số `1 − 1/1,5` trong `f64` lớn hơn 1/3; `1,5 × 8` thì đúng 12 (review Codex r4).
    put("x17_case2_factors", (repr(1 - 1 / 1.5), repr((1 + K_DISP * 1) * 2 * 12), repr(1.5 * 8)))
    put("rounding_rule_inputs", tuple((v, math.ceil(v)) for v in
                                      (16.0, 24.000000000000004, 20.000000000000004, 7.443609022556393, 0.0,
                                       23.999999999999996)))
    # Byte khi có khúc xạ: S-GL1 scale 2 (σ 40 px và σ 0), R25 1080p σ 8 px và σ 0.
    for disp in (0, 1):
        mpx = math.ceil(dmax64(12, 1.5, 18, disp) * 2)
        p = panel(gl1_box(2), gl1_dst(2), 40, 0, mpx)
        put(f"sgl1_s2_refr_d{disp}", (mpx, p["A"], p["total"]))
        p0 = panel(gl1_box(2), gl1_dst(2), 0, 0, mpx)
        put(f"sgl1_s2_sigma0_refr_d{disp}", (p0["r"], p0["A"], p0["bhat"], p0["X"], p0["total"], p0["reads"]))
        mpx1 = math.ceil(dmax64(12, 1.5, 18, disp) * 1)
        p = panel((480, 270, 1440, 810), (1920, 1080), 8, 0, mpx1)
        put(f"r25_refr_d{disp}", (mpx1, p["total"], p["reads"]))
    p = panel((480, 270, 1440, 810), (1920, 1080), 8)
    put("r25_norefr", (p["total"], p["reads"]))
    put("sgl1_s2_sigma0_norefr", panel(gl1_box(2), gl1_dst(2), 0)["total"])
    p0 = panel((480, 270, 1440, 810), (1920, 1080), 0, 0, math.ceil(dmax64(12, 1.5, 18, 0)))
    put("r25_sigma0_refr_d0", (p0["r"], p0["A"], p0["total"], p0["reads"]))
    # thickness: bước nhảy của quy tắc cũ (+∞ ⇒ 64) và tính đơn điệu của quy tắc mới.
    put("thickness_jump_old", (round(dmax64(100, 1.1, 18, 0), 2), round(dmax64(64, 1.1, 18, 0), 2)))
    ths = [0, 1, 12, 64, 100, 1000, 1024, 1025, 1e6, F32_MAX, math.inf]
    mono = True
    for ior in (1.0, 1.0001, 1.01, 1.1, 1.5, 3.0):
        for disp in (0, 0.5, 1):
            seq = [dmax64(clamp_thickness(t), ior, 18, disp) for t in ths]
            mono &= all(a <= b for a, b in zip(seq, seq[1:])) and all(math.isfinite(v) for v in seq)
            mono &= seq[-1] == seq[-2] == seq[-3]
    put("thickness_new_monotone", mono)
    put("thickness_new_inf_ior11", round(dmax64(clamp_thickness(math.inf), 1.1, 18, 0), 2))
    put("thickness_new_x17_5", dmax64(clamp_thickness(100), 3, 18, 0))
    return out


# ---------------------------------------------------------------------------------------------
# Số ghim (kế hoạch trích các số này; đổi một số ở đây phải sửa kế hoạch cùng commit).

PINNED = {
    "sbd4_1080_k0_total": 10094080, "sbd4_1080_k1_total": 8744320, "sbd4_1080_k2_total": 8744320,
    "sbd4_1080_k3_total": 8744320, "sbd4_1080_k0_reads": 36013440, "sbd4_1080_k1_reads": 16779360,
    "sbd4_1080_k0_panel": (4, 107, (1184, 760), (296, 190), 449920, 2073600),
    "sbd4_1080_k0_lvl_sum": 1799680, "sbd4_1080_k0_bhat_sum": 8294400, "sbd4_1080_k0_effect_passes": 12,
    "sbd4_1080_k0_capture_copy_per_panel": 3599360,
    "sbd4_1440_k0_total": 17585152, "sbd4_1440_k1_total": 15455488, "sbd4_1440_k0_reads": 58895616,
    "sbd4_1440_k1_reads": 28547904,
    "sbd4_1080_mib": 9.63, "sbd4_1440_mib": 16.77, "sbd4_1080_lvl_mib": 1.72,
    "sbd4_1080_bhat_share_k0_pct": 82, "sbd4_1080_bhat_share_k1_pct": 95,
    "sbd4_render_passes": 17, "sbd4_extra_passes": 16, "sbd4_capture_copy_mb": 3.6,
    "sbd4_1080_bhat_per_sample": 33177600, "sbd4_1080_bhat_per_sample_extra": 24883200,
    "msaa_resolve_before": 0.5, "msaa_with_backdrop": 0.75, "msaa_without_backdrop": 1.0,
    "r_1080": 8294400, "r_1440": 14745600,
    "sgl1_s1_total": 622496, "sgl1_s1.5_total": 1393920, "sgl1_s2_total": 2057088,
    "sbdfs_1080_total": 9637632, "sbdfs_1440_total": 16991232, "sbdfs_1080_reads": 26822592,
    "sbd4s4_total": 27955200, "sbd4s4_mib": 26.66, "sbd4s4_reads": 166348800, "sbd4s4_reads_ratio": 4.6,
    "sigma0_quadrant_total": 2073600,
    "ladder_r": 107, "ladder_A_box": (-112, -112, 368, 368), "ladder_A": (480, 480), "ladder_bhat": 262144,
    "ladder_lvl": (115200, 28800, 28800, 28800), "ladder_total": (377344, 290944, 290944, 290944),
    "ladder_d": (4, 8, 8, 8), "ladder_uniform": 3072,
    "toolarge_s4": ((0, 1, 8256, 8256, False), (1, 2, 8256, 4128, True), (2, 4, 8256, 2064, True),
                    (3, 8, 8256, 1032, True)),
    "toolarge_s256": ((0, 8, 10272, 1284, True), (1, 8, 10272, 1284, True), (2, 8, 10272, 1284, True),
                      (3, 8, 10272, 1284, True)),
    "reach_256": 1035,
    "effect_params": (612, 624, 768), "effect_params_backdrop": (656, 656, 768),
    "backdrop_params": (148, 160, 256), "backdrop_params_glass": (540, 544, 768),
    "compose_params": (412, 416, 512), "single_filter_params": (164, 176, 256), "ub_slot_stride": 768,
    "backdrop_filter_bytes": 56, "color_matrix_bytes": 80,
    "filter_case1": (0.704936, 0.308936, 0.12, 1.0), "filter_case2": (0.13294, 0.04294, 0.0, 0.2),
    "filter_case3": (0.5, 0.5, 0.5, 0.5), "filter_case1_blue_before_clamp": -0.0103,
    "compose_case4": (0.363117, 0.163617, 0.14, 0.625), "compose_case4_old": (0.363117, 0.163617, 0.14, 0.625),
    "compose_case5": (0.291617, 0.130367, 0.125, 0.525), "compose_case5_old": (0.311617, 0.150367, 0.145, 0.565),
    "sat18_row_abs_sums": (2.26, 1.46, 2.48),
    "noise_mean_below_bound": True, "noise_003_linear": 0.015, "noise_003_linear_code_amplitude": 3.8,
    "noise_003_srgb_steps": ((0, 33, 0), (32, 16, 32), (64, 9, 10), (128, 4, 4), (192, 2, 2), (255, 0, 2)),
    "noise_003_srgb_max": (33, 0), "noise_003_srgb_min": (2, 190), "noise_003_case_9_8": 32,
    "x17": (
        ("1", "8.0", "16.0", 16, 16, 16, 16, 16),
        ("2", "12.000000000000002", "24.000000000000004", 25, 24, 24, 24, 24),
        ("3", "10.000000000000002", "20.000000000000004", 21, 20, 20, 20, 20),
        ("4", "64.0", "64.0", 64, 64, 64, 64, 64),
        ("5", "64.0", "64.0", 64, 64, 64, 64, 64),
        ("6", "0.0", "0.0", 0, 0, 0, 0, 0),
        ("7", "4.962406015037595", "7.443609022556393", 8, 7, 7, 8, 8),
        ("8", "8.0", "16.0", 17, 16, 16, 16, 16),
    ),
    "sgl1_s2_refr_d0": (16, (1184, 984), 2065632), "sgl1_s2_refr_d1": (25, (1200, 1000), 2070000),
    "sgl1_s2_sigma0_refr_d0": (17, (848, 648), 1920000, 2198016, 4118016, 2949504),
    "sgl1_s2_sigma0_refr_d1": (26, (864, 664), 1920000, 2294784, 4214784, 2973696),
    "sgl1_s2_sigma0_norefr": 1920000,
    "r25_refr_d0": (8, 7630848, 91342080), "r25_refr_d1": (13, 7768064, 93571840), "r25_norefr": (7412736, 87797760),
    "r25_sigma0_refr_d0": (9, (992, 568), 4327424, 3155456),
    "thickness_jump_old": (18.18, 11.64), "thickness_new_monotone": True, "thickness_new_inf_ior11": 64.0,
    "thickness_new_x17_5": 64.0,
    "tail_hashes": ((8, 8, 2351804864, 1419336289), (9, 8, 4197016453, 3030610178), (10, 8, 400712650, 2937866286),
                    (11, 8, 371428690, 3572801512)),
    "tail_codes": (("T1 [Noise(1), CM, Noise(2)]", (155, 204, 168, 181)),
                   ("T2 [CM, Noise(1), Noise(2)]", (157, 223, 146, 161)),
                   ("T3 [Noise(1), CM, Noise(1)]", (176, 223, 87, 84))),
    "tail_min_pair_gap_codes": 22,
    "cm_overflow_exact": 0, "cm_overflow_raw": ("inf", "nan"),
    "cm_overflow_normalized_row": ("1.8446744073709552e+19", "1.8446744073709552e+19", "-1.8446744073709552e+19",
                                   "-1.8446744073709552e+19", "0.0"),
    "cm_overflow_normalized": ("0.0", "0.0"), "cm_coeff_max_is_f32": True, "cm_bound_worst_log2": 74.0,
    "f32_max_log2": 128.0, "cm_safe_c_log2": 61,
}

# ---------------------------------------------------------------------------------------------
# Số trích trong kế hoạch: mỗi số gắn vào ĐÚNG khối của nó (hàng bảng, đoạn, mục danh sách) bằng một chuỗi neo.
#
# Khối: một hàng bảng; một tiêu đề; một dòng trong khối mã; hoặc một đoạn/mục danh sách (dòng bắt đầu bằng "- " hay
# "N. " mở khối mới, dòng tiếp nối thụt lề thuộc khối đang mở; dòng trống đóng khối). Neo là chuỗi con khớp ĐÚNG MỘT
# khối của tệp. Mỗi mục `(tệp, neo, giá trị, n)`: khối của neo chứa giá trị đúng `n` lần. Thêm nữa, với mỗi giá trị,
# số lần nó xuất hiện trong CẢ tệp phải bằng tổng `n` của mọi mục cùng giá trị: không bản sao nào của một số nằm ngoài
# kiểm. So khớp coi mọi khoảng trắng (gồm xuống dòng của đoạn bị ngắt) là một; số không khớp khi dính chữ số khác
# ("10.094.080" không khớp trong "110.094.080" hay "10.094.0801").


class Rx:
    """Giá trị dạng biểu thức chính quy (khi ô bảng có thể in đậm); `label` để in lỗi."""

    def __init__(self, pattern, label):
        self.pattern = re.compile(pattern)
        self.label = label


def _value_re(v):
    if isinstance(v, Rx):
        return v.pattern
    p = re.escape(v).replace(r"\ ", r"\s+")
    if v[0].isdigit():
        p = r"(?<!\d)(?<!\d[.,])" + p
    if v[-1].isdigit():
        p += r"(?!\d)(?![.,]\d)"
    return re.compile(p)


def _value_key(v):
    return "re:" + v.pattern.pattern if isinstance(v, Rx) else v


def _value_label(v):
    return v.label if isinstance(v, Rx) else v


def blocks(text):
    """Danh sách khối `[dòng đầu, offset đầu, offset cuối, trong khối mã?]` của văn bản (định nghĩa ở trên)."""
    out, cur, fence, off = [], None, False, 0
    for no, line in enumerate(text.split("\n"), 1):
        a, b = off, off + len(line)
        off = b + 1
        s = line.strip()
        if s.startswith("```"):
            fence, cur = not fence, None
            continue
        if fence:
            out.append([no, a, b, True])
            cur = None
            continue
        if s.startswith("|") or s.startswith("#"):
            out.append([no, a, b, False])
            cur = None
            continue
        if not s:
            cur = None
            continue
        if cur is None or re.match(r"(- |\d+\. )", s):
            cur = [no, a, b, False]
            out.append(cur)
            continue
        cur[2] = b
    return out


def vi_int(n):
    return f"{n:,}".replace(",", ".")


def vi_float(x, nd):
    return f"{x:.{nd}f}".replace(".", ",")


def vi_repr(s):
    """repr `f64` của mô hình (chuỗi) sang cách viết của kế hoạch: dấu phẩy thập phân; 0.0 viết 0."""
    return "0" if float(s) == 0 else s.replace(".", ",")


def pow2(x):
    """±2^k khi x là luỹ thừa của 2 (cách viết của kế hoạch)."""
    k = int(math.log2(abs(x)))
    assert abs(x) == 2.0 ** k, x
    return ("−" if x < 0 else "") + f"2^{k}"


def doc_spec(r):
    """Mục `(tệp, neo, giá trị, n)`: số do mô hình sinh, trích trong kế hoạch, gắn vào khối của neo."""
    b, g = BACKDROP_MD, GLASS_MD
    i = vi_int
    nk2 = f"S-BD4 {i(r['sbd4_1080_k0_total'])} B ({vi_float(r['sbd4_1080_mib'], 2)} MiB)"
    mib = vi_float(r["sbd4_1080_mib"], 2) + " MiB"
    spec = {
        (b, "| C-K1 |"): [i(r["sbd4_1080_k0_capture_copy_per_panel"])],
        (b, "| C-K3 |"): [i(r["sbd4_1080_k0_total"]), mib, i(r["sbd4_1080_k0_lvl_sum"]),
                          vi_float(r["sbd4_1080_lvl_mib"], 2) + " MiB", i(r["sbd4_1080_k0_panel"][5])],
        (b, "| C-K11 |"): [f"{r['sbd4_render_passes']} render pass"],
        (b, "| Chuỗi mờ |"): [f"stride {r['ub_slot_stride']}"],
        (b, "| `size_of::<Effect>()`, `size_of::<LayerPrimitive>()`"): [f"{r['backdrop_filter_bytes']} B"],
        (b, "- **Hợp đồng MSAA cho primitive vẽ sau backdrop"): [
            i(r["sbd4_1080_bhat_per_sample"]), i(r["sbd4_1080_k0_bhat_sum"]),
            "resolve " + vi_float(r["msaa_resolve_before"], 1),
            "resolve **" + vi_float(r["msaa_with_backdrop"], 2) + "**",
            "resolve **" + str(int(r["msaa_without_backdrop"])) + "**",
            "lệch " + vi_float(r["msaa_with_backdrop"] - r["msaa_resolve_before"], 2)],
        (b, "`bytes_bd(k) = 4·"): [
            i(r["sgl1_s2_sigma0_refr_d0"][4]), i(r["sgl1_s2_sigma0_refr_d1"][4]), i(r["sgl1_s2_sigma0_refr_d0"][3]),
            "{} × {}".format(*map(i, r["sgl1_s2_sigma0_refr_d0"][1])), i(r["sgl1_s2_sigma0_refr_d0"][2]),
            i(r["sgl1_s2_sigma0_norefr"])],
        (b, "Ví dụ (tính, A.1): S-BD4"): [
            i(r["sbd4_1080_k0_total"]), mib, i(r["sbd4_1080_k1_total"]), i(r["sbd4_1080_k0_bhat_sum"]),
            i(r["sbd4_1080_k0_panel"][4]), i(r["sbd4_1080_k0_panel"][5]),
            "{} × {}".format(*map(i, r["sbd4_1080_k0_panel"][2])),
            "{} × {}".format(*map(i, r["sbd4_1080_k0_panel"][3])),
            f"`r = {r['sbd4_1080_k0_panel'][1]}`"],
        (b, "- **`Down`/`H` đọc gốc.**"): [f"`SIZE` {r['effect_params_backdrop'][1]}"],
        (b, "- **Uniform của lệnh ghép:**"): [
            f"`SIZE` {r['effect_params_backdrop'][1]}", f"= {r['backdrop_params'][1]}", f"= {r['backdrop_params'][1]}",
            f"raw {r['backdrop_params_glass'][0]}", f"**{r['backdrop_params_glass'][1]} B**"],
        (b, "**Giới hạn cạnh texture theo bậc"): [
            i(r["toolarge_s4"][0][2]), i(r["toolarge_s4"][1][3]), i(r["toolarge_s256"][0][2]),
            i(r["toolarge_s256"][0][3]), i(r["reach_256"])],
        (b, "- **Ca cố định của thang**"): [
            f"`r = {r['ladder_r']}`",
            "`[{}, {})²`, {} × {}".format(vi_int(r["ladder_A_box"][0]).replace("-", "−"), r["ladder_A_box"][2],
                                          *r["ladder_A"]),
            i(r["ladder_bhat"]), i(r["ladder_bhat"]), i(r["ladder_total"][0]), i(r["ladder_total"][0]),
            i(r["ladder_total"][1]), i(r["ladder_total"][1]), i(r["ladder_total"][0] - 1), i(r["ladder_total"][1] - 1),
            i(r["ladder_uniform"]) + " B"],
        (b, "| **bk0** |"): [f"{r['backdrop_filter_bytes']} B"],
        (b, "- **Vì sao G-K1 đặt ở `N_blur`"): [
            vi_float(r["sat18_row_abs_sums"][2], 2) + " lần", "hàng R " + vi_float(r["sat18_row_abs_sums"][0], 2),
            "hàng G " + vi_float(r["sat18_row_abs_sums"][1], 2),
            "({})".format(", ".join(vi_float(x, 2).replace("-", "−") for x in r["sat18_rows"][0]))],
        (b, "| N-K2 |"): [
            nk2, i(r["sbd4_1080_k0_total"]), mib, i(r["sgl1_s1_total"]), i(r["sbdfs_1080_total"]),
            i(r["sbd4_1440_k0_total"]), vi_float(r["sbd4_1440_mib"], 2) + " MiB", i(r["sbdfs_1440_total"]),
            i(r["sgl1_s1.5_total"]), i(r["sgl1_s2_total"])],
        (b, "| N-K5 |"): [i(r["r_1080"]), i(r["r_1440"])],
        (b, "| N-K6 |"): [i(r["sbd4_1080_k0_reads"]), i(r["sbd4_1440_k0_reads"]), i(r["sbd4_1080_k1_reads"]),
                          i(r["sbd4_1440_k1_reads"]), i(r["sbdfs_1080_reads"])],
        (b, "| N-K7 |"): [i(r["sbd4s4_total"]), vi_float(r["sbd4s4_mib"], 2) + " MiB", i(r["sbd4s4_reads"]),
                          "gấp " + vi_float(r["sbd4s4_reads_ratio"], 1) + " lần"],
        (b, "- **So với ADR mục 6** (C-K3)"): [i(r["sbd4_1080_k0_lvl_sum"]), i(r["sbd4_1080_k0_bhat_sum"]),
                                               i(r["sbd4_1080_k0_total"]), mib],
        (b, "- **`B̂` chiếm phần lớn byte"): [f"{r['sbd4_1080_bhat_share_k0_pct']} % ở `k = 0`",
                                             f"{r['sbd4_1080_bhat_share_k1_pct']} % ở `k = 1`"],
        (b, "- **S-BD4** (1920 × 1080 và 2560 × 1440"): [f"{r['sbd4_render_passes']} render pass"],
        (b, "| R-K4 |"): [f"+{r['sbd4_extra_passes']} so S-BD4-0"],
        (b, "| Q-K7 |"): [vi_float(r["sbd4_capture_copy_mb"], 1) + " MB"],
        (b, "| Q-K10 |"): [i(r["sbd4_1080_k0_total"]), mib, mib],
        (b, "| Q-K15 |"): ["+" + i(r["sbd4_1080_bhat_per_sample_extra"]) + " B",
                           "lệch " + vi_float(r["msaa_with_backdrop"] - r["msaa_resolve_before"], 2)],
        (b, "- `size_of::<Effect>()` khi có `BackdropFilter`"): [f"{r['backdrop_filter_bytes']} B"],
        (b, "- **WP-GLASS:** `gpu/backdrop.wgsl`"): [
            f"`BackdropParams` ({r['backdrop_params'][1]} B", f"raw {r['backdrop_params_glass'][0]}",
            f"**{r['backdrop_params_glass'][1]} B**", f"`SIZE` {r['effect_params_backdrop'][1]}"],
        (b, "Từ glassplan-fix2 mọi số"): [i(r["sbd4_1080_k0_total"]), mib],
        (b, "Khoá `filter_case1..3`"): [vi_float(r["filter_case1_blue_before_clamp"], 4).replace("-", "−")],
        (b, "Khoá `sgl1_s2_sigma0_refr_d0`, `sgl1_s2_sigma0_refr_d1` (`m_Δ`"): [vi_repr(r["x17"][1][1])],
        (g, "- **Uniform: đuôi bộ lọc có thẻ loại"): [
            f"**{r['compose_params'][1]} B**", f"**{r['backdrop_params_glass'][1]} B**",
            f"**{r['single_filter_params'][1]} B**", f"raw {r['backdrop_params_glass'][0]} ⇒",
            f"raw {r['compose_params'][0]} ⇒", f"raw {r['single_filter_params'][0]} ⇒",
            f"`SIZE` {r['effect_params_backdrop'][1]}", f"(raw {r['backdrop_params'][0]}",
            f"`roundUp(256, {r['effect_params_backdrop'][1]}) = {r['ub_slot_stride']}`"],
        (g, "Khoá `compose_params` ("): [f"`SIZE` {r['effect_params_backdrop'][1]}"],
        (g, "| C-G10 |"): [
            "hàng `[f32::MAX, f32::MAX, −f32::MAX, −f32::MAX, 0]` trên trắng đục, đúng toán học là "
            + str(r["cm_overflow_exact"]),
            "cho `+∞` khi cộng trái sang phải và NaN khi cộng theo cặp"
            if r["cm_overflow_raw"] == ("inf", "nan") else repr(r["cm_overflow_raw"]),
            f"= {pow2(COLOR_MATRIX_COEFF_MAX)}"],
        (g, "- Kẹp: `amount`, `noise`, `highlight` NaN"): [f"`[{pow2(-COLOR_MATRIX_COEFF_MAX)}, "
                                                           f"{pow2(COLOR_MATRIX_COEFF_MAX)}]`"],
        (g, "- **Tràn số học của `ColorMatrix` (C-G10).**"): [
            "(đúng là " + str(r["cm_overflow_exact"]) + ")",
            "cho `+∞` (cộng trái sang phải) hoặc NaN (cộng theo cặp)"
            if r["cm_overflow_raw"] == ("inf", "nan") else repr(r["cm_overflow_raw"]),
            f"`[{pow2(-COLOR_MATRIX_COEFF_MAX)}, {pow2(COLOR_MATRIX_COEFF_MAX)}]`",
            f"`cm_overflow_normalized`: {vi_repr(r['cm_overflow_normalized'][0])} cả hai"
            if r["cm_overflow_normalized"][0] == r["cm_overflow_normalized"][1] else "?",
            "log₂ ≈ " + vi_float(r["cm_bound_worst_log2"], 0) + " < " + vi_float(r["f32_max_log2"], 0),
            f"`|cⱼ| ≤ 2^{r['cm_safe_c_log2']}`", f"(khoá `cm_safe_c_log2` = {r['cm_safe_c_log2']})"],
        (g, "- **Trường công khai gán thẳng"): [f"`[{pow2(-COLOR_MATRIX_COEFF_MAX)}, "
                                               f"{pow2(COLOR_MATRIX_COEFF_MAX)}]`"],
        (g, "| **gl2** |"): [
            f"`[{pow2(-COLOR_MATRIX_COEFF_MAX)}, {pow2(COLOR_MATRIX_COEFF_MAX)}]`",
            "lưu `" + ", ".join(pow2(float(x)) for x in r["cm_overflow_normalized_row"][:4]) + "`"],
        (g, "| Q-G12 |"): [f"`[{pow2(-COLOR_MATRIX_COEFF_MAX)}, {pow2(COLOR_MATRIX_COEFF_MAX)}]`"],
        (g, "- **Ca cố định của đuôi trộn loại**"): [f"ít nhất {r['tail_min_pair_gap_codes']} mã"] + [
            "`" + ", ".join(str(c) for c in codes) + "`" for _n, codes in r["tail_codes"]],
        (g, "| R-G2 |"): [
            "±" + vi_float(r["noise_003_linear"], 3) + " **tuyến tính**",
            "±" + vi_float(r["noise_003_linear_code_amplitude"], 1) + " bước",
            "; ".join(("`c` = " if k == 0 else "") + f"{c}: +{u}/−{d}" for k, (c, u, d) in
                      enumerate(r["noise_003_srgb_steps"])),
            f"lớn nhất {r['noise_003_srgb_max'][0]} mã ở nền đen",
            f"nhỏ nhất {r['noise_003_srgb_min'][0]} mã từ nền mã {r['noise_003_srgb_min'][1]}",
            f"đục ⇒ mã sRGB {r['noise_003_case_9_8']}"],
        (g, "| C-R1 |"): [vi_repr(r["x17"][1][1]), vi_repr(r["x17"][1][2]), vi_repr(r["x17"][2][1])],
        (g, "| C-R2 |"): [i(r["r25_refr_d0"][1])],
        (g, "- **API** (ADR 4.4): `Refraction {"): [
            vi_float(r["thickness_jump_old"][0], 2), vi_float(r["thickness_jump_old"][1], 2),
            f"`MAX_REFRACTION_THICKNESS_DP = {int(MAX_THICKNESS_DP)}`"],
        (g, "- **Ngân sách:** RF-1"): [
            i(r["sgl1_s2_refr_d0"][2]), i(r["sgl1_s2_total"]), i(r["sgl1_s2_refr_d1"][2]),
            i(r["sgl1_s2_sigma0_refr_d0"][4]), i(r["sgl1_s2_sigma0_refr_d1"][4]), i(r["sgl1_s2_sigma0_norefr"])],
        (g, "| **rf1** |"): ["; ".join(f"{vi_repr(repr(float(v)))} ⇒ {c}" for v, c in r["rounding_rule_inputs"])],
        (g, "Khoá `sgl1_s2_refr_d0`, `sgl1_s2_refr_d1` (lề px"): [vi_repr(r["x17"][1][1])],
    }
    for case in r["x17"]:
        c, dm, cc, m_ = case[0], vi_repr(case[1]), vi_repr(case[2]), math.ceil(float(case[2]))
        # Mẫu bắt đầu ngay sau ô tham số (kết thúc bằng σ_b), để hàng toàn số 0 như ca (6) không trượt sang ô khác.
        row = (r"(?:(?<=σ_b > 0 )|(?<=σ_b = 0\*\* ))\| " + re.escape(dm) + r"(?: \([^|]*\))? \| " + re.escape(cc)
               + r" \| (?:\*\*)?" + str(m_) + r"(?:\*\*)? \|")
        spec[(g, f"  | ({c}) |")] = [Rx(row, f"X17 ({c}): {dm} | {cc} | {m_}")]
        spec[(g, f"  | ({c}) |")] += [s for s in (dm, cc) if len(re.sub(r"\D", "", s)) >= 6]
    items = []
    for (path, anchor), values in spec.items():
        uniq = {}
        for v in values:
            uniq.setdefault(_value_key(v), [v, 0])[1] += 1
        for key in sorted(uniq):
            items.append((path, anchor, uniq[key][0], uniq[key][1]))
    return items


# Chuỗi phải có (không phải số: đường dẫn mô hình), chỉ kiểm có mặt.
PATH_REFS = [(BACKDROP_MD, "changes/WP-BACKDROP-model/model.py"), (GLASS_MD, "changes/WP-BACKDROP-model/model.py")]

# Chuỗi của các bản sai trước (review Codex r2b và lỗi cùng loại): không được còn trong kế hoạch.
MUST_NOT_CONTAIN = [
    (GLASS_MD, "380 ⇒"), (GLASS_MD, "**384 B**"), (GLASS_MD, "raw 380"), (GLASS_MD, "384 B đều có stride 512"),
    (BACKDROP_MD, "384 B ≤"), (BACKDROP_MD, "612 + 32"), (BACKDROP_MD, "644 ⇒"),
    (BACKDROP_MD, "≈ 2,26 lần"), (BACKDROP_MD, "P == F == D từng byte ở mọi dòng"),
    (BACKDROP_MD, "`A` vượt cạnh"), (GLASS_MD, "`+∞` ⇒ `MAX_REFRACTION_OFFSET_DP`"),
    (GLASS_MD, "exec(open("), (GLASS_MD, "biên độ ±3,8 mã"),
]


def check_docs(texts, items):
    """Lỗi của phần văn bản (danh sách rỗng = đạt). `texts`: {tệp: nội dung}."""
    fails = []
    bl = {path: blocks(t) for path, t in texts.items()}

    def find_block(path, anchor):
        pat = re.compile(re.escape(anchor).replace(r"\ ", r"\s+"))
        # Neo không khớp dòng trong khối mã (A.0 chép nguyên văn đầu ra của mô hình).
        return [blk for blk in bl[path] if not blk[3] and pat.search(texts[path], blk[1], blk[2] + 1)]

    covered = {path: [] for path in texts}
    values = {}
    for path, anchor, v, n in items:
        name = os.path.basename(path)
        values[(path, _value_key(v))] = v
        hits = find_block(path, anchor)
        if len(hits) != 1:
            fails.append(f"{name}: neo {anchor!r} khớp {len(hits)} khối (cần 1)")
            continue
        no, a, z, _code = hits[0]
        found = list(_value_re(v).finditer(texts[path], a, z + 1))
        covered[path] += [(mt.start(), mt.end()) for mt in found]
        if len(found) != n:
            fails.append(f"{name}:{no} (neo {anchor!r}): {_value_label(v)!r} xuất hiện {len(found)} lần, cần {n}")
    # Mọi lần xuất hiện của một giá trị được kiểm phải nằm trong vùng khớp của một mục có neo.
    for (path, _key), v in values.items():
        for mt in _value_re(v).finditer(texts[path]):
            if not any(s <= mt.start() and mt.end() <= e for s, e in covered[path]):
                line = texts[path].count("\n", 0, mt.start()) + 1
                fails.append(f"{os.path.basename(path)}:{line}: {_value_label(v)!r} không thuộc neo nào")
    for path, s in PATH_REFS:
        if s not in texts[path]:
            fails.append(f"{os.path.basename(path)} thiếu {s!r}")
    for path, s in MUST_NOT_CONTAIN:
        if s in texts[path]:
            fails.append(f"{os.path.basename(path)} còn chuỗi sai cũ: {s!r}")
    return fails


def _bump(ch):
    return str((int(ch) + 1) % 10)


def doc_mutants(texts, items):
    """Đột biến văn bản trong bộ nhớ: với mỗi mục và mỗi lần giá trị xuất hiện trong khối của neo, đổi chữ số đầu của
    TỪNG cụm chữ số trong lần xuất hiện đó (mỗi cụm một đột biến). Trả (tên, texts đột biến)."""
    bl = {path: blocks(t) for path, t in texts.items()}
    seen = set()
    for path, anchor, v, _n in items:
        pat = re.compile(re.escape(anchor).replace(r"\ ", r"\s+"))
        hits = [blk for blk in bl[path] if not blk[3] and pat.search(texts[path], blk[1], blk[2] + 1)]
        if len(hits) != 1:
            continue
        _no, a, z, _code = hits[0]
        for mt in _value_re(v).finditer(texts[path], a, z + 1):
            for dg in re.finditer(r"\d+", mt.group(0)):
                pos = mt.start() + dg.start()
                if (path, pos) in seen:
                    continue
                seen.add((path, pos))
                t = texts[path]
                mutated = dict(texts)
                mutated[path] = t[:pos] + _bump(t[pos]) + t[pos + 1:]
                yield f"{os.path.basename(path)}:{_no} {_value_label(v)!r} cụm {dg.group(0)!r}", mutated


# Đột biến có tên: review Codex r3 (N-K2 sửa thành 1 B (0 MiB), mọi bản sao khác giữ nguyên).
NAMED_MUTANTS = [
    (BACKDROP_MD, "| N-K2 |", "10.094.080 B (9,63 MiB)", "1 B (0 MiB)"),
]


def _perturb(v):
    if isinstance(v, bool):
        return not v
    if isinstance(v, (int, float)):
        return v + 1
    if isinstance(v, str):
        return v + "x"
    return (_perturb(v[0]),) + tuple(v[1:])


def check_pinned(r):
    fails = []
    for k, v in PINNED.items():
        if k not in r:
            fails.append(f"ghim không có trong mô hình: {k}")
        elif r[k] != v:
            fails.append(f"lệch ghim {k}: mô hình {r[k]!r} != ghim {v!r}")
    if r["tail_min_pair_gap_codes"] < 3:
        fails.append("hai hoán vị đuôi cách nhau < 3 mã: test gl3 không phân biệt được trong khoảng ±1")
    return fails


def fmt(v):
    return repr(v)


def main(argv):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    r = compute()
    for k, v in r.items():
        print(f"{k} = {fmt(v)}")
    if "--check" not in argv:
        return 0
    texts = {}
    for path in (BACKDROP_MD, GLASS_MD):
        with open(path, encoding="utf-8") as f:
            texts[path] = f.read()
    items = doc_spec(r)
    fails = check_pinned(r) + check_docs(texts, items)
    # Đột biến: bộ kiểm phải đỏ với từng sửa sai có chủ đích (trong bộ nhớ, không ghi tệp).
    survived, doc_total = [], 0
    for name, mutated in doc_mutants(texts, items):
        doc_total += 1
        if not check_docs(mutated, items):
            survived.append(f"văn bản {name}")
    doc_killed = doc_total - len(survived)
    named_killed = 0
    for path, anchor, old, new in NAMED_MUTANTS:
        blk = [x for x in blocks(texts[path]) if not x[3] and anchor in texts[path][x[1]:x[2] + 1]]
        assert len(blk) == 1 and old in texts[path][blk[0][1]:blk[0][2] + 1], (anchor, old)
        a, z = blk[0][1], blk[0][2] + 1
        mutated = dict(texts)
        mutated[path] = texts[path][:a] + texts[path][a:z].replace(old, new, 1) + texts[path][z:]
        caught = check_docs(mutated, items)
        if caught:
            named_killed += 1
            print(f"ĐỘT BIẾN có tên (hàng {anchor.strip('| ')}, giá trị thay bằng {new!r}): bị bắt, {len(caught)} lỗi, "
                  f"lỗi đầu ở "
                  f"{caught[0].split(' ')[0]}")
        else:
            survived.append(f"có tên: {anchor} {old!r} ⇒ {new!r}")
    pin_killed = 0
    for k in PINNED:
        rr = dict(r)
        rr[k] = _perturb(r[k])
        if check_pinned(rr):
            pin_killed += 1
        else:
            survived.append(f"ghim {k}")
    print(f"ĐỘT BIẾN: văn bản {doc_killed}/{doc_total} bị bắt; có tên {named_killed}/{len(NAMED_MUTANTS)}; "
          f"ghim {pin_killed}/{len(PINNED)}")
    for s in survived:
        fails.append(f"đột biến sống: {s}")
    if fails:
        for f in fails:
            print("FAIL", f)
        print(f"MODEL FAIL: {len(fails)} lỗi")
        return 1
    print(f"MODEL OK: {len(PINNED)} số ghim, {len(items)} mục số gắn neo "
          f"({len({(p, a) for p, a, _v, _n in items})} neo), {len(MUST_NOT_CONTAIN)} chuỗi sai cũ vắng, "
          f"{doc_total + len(NAMED_MUTANTS) + len(PINNED)} đột biến đều bị bắt")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
