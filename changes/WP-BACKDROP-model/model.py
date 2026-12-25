#!/usr/bin/env python3
"""Mô hình số của kế hoạch WP-BACKDROP và WP-GLASS/WP-REFRACT: nguồn duy nhất của mọi số "tính"/"mô hình".

Chạy (chỉ thư viện chuẩn, không ghi tệp):
    python3 changes/WP-BACKDROP-model/model.py           # in mọi số
    python3 changes/WP-BACKDROP-model/model.py --check   # thêm: so số ghim; mọi kết quả có ghim hoặc miễn có lý
                                                          # do; mọi bảng sinh trong kế hoạch đúng toàn văn; bảng
                                                          # viết tay có số đều miễn có lý do; mỗi số trích đúng ở
                                                          # khối (hàng bảng, đoạn) của nó; số sai cũ vắng; không
                                                          # khoảng trắng cuối dòng; rồi chạy đột biến (theo ô bảng
                                                          # sinh, theo loại) để chứng minh bộ kiểm đỏ khi sai
    python3 changes/WP-BACKDROP-model/model.py --tables  # in mọi khối bảng sinh để chép vào kế hoạch
Dòng cuối của --check: "MODEL OK: ..." (mã thoát 0) hoặc "MODEL FAIL: ..." (mã thoát 1).

Quy ước: pixel vật lý, toạ độ khung; byte là 4 B/px (định dạng đích), riêng target mờ của backdrop `BLUR_BPP`; số kiểu Việt (dấu chấm ngăn nghìn, dấu phẩy
thập phân) chỉ dùng khi tìm trong tệp kế hoạch.
"""

import ast
import functools
import inspect
import math
import operator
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
    """`box ∩ D`; giao rỗng (bề rộng hoặc bề cao ≤ 0) ⇒ `None` (review Codex r4). Dùng cho `Ŝ` và cho biên nội dung sau
    hiệu ứng (K-4)."""
    s = (max(box[0], 0), max(box[1], 0), min(box[2], dst[0]), min(box[3], dst[1]))
    return s if s[2] > s[0] and s[3] > s[1] else None


def size(box):
    return box[2] - box[0], box[3] - box[1]


CULLED = dict(path="cull", d=None, r=0, A=None, lvl=0, bhat=0, X=0, total=0, passes=0, reads=0, segments=0,
              backdrops=0, strip=0)


def m_delta(sigma_px, m_c):
    """`m_Δ` của WP-BACKDROP 3.3 (nguồn duy nhất): `m_c + [σ_px < 0,25]` khi `m_c > 0`, ngược lại 0. `+1` khi σ 0 là
    vết lọc song tuyến của `N_Δ` trên `X` (WP-GLASS B.2)."""
    return 0 if m_c == 0 else m_c + (1 if sigma_px < 0.25 else 0)


# Byte mỗi texel của target `Down`, `H`, `V` của backdrop: `Rgba16Float` (ADR 0019 mục 12). `B̂`, `X` của đường 3d và target
# nội dung giữ định dạng đích, 4 B.
BLUR_BPP = 8


def panel(box, dst, sigma_px, k=0, m_c=0, content=None):
    """Một lớp backdrop ở bậc `k` (P-K, WP-BACKDROP 3.4–3.5; K-4 của 3.7).

    `m_c` = `⌈Δmax × scale⌉` của WP-REFRACT (ký hiệu `m_c` của WP-BACKDROP 3.3, CHƯA gồm `+1` của σ 0; 0 khi không khúc
    xạ); lề thật `m_Δ` do `m_delta` tính (review Codex r6: bản trước gọi tham số này `m_refr` và cột bảng cull ghi
    `m_Δ`, lệch `+1` ở σ 0). `content`: biên nội dung **sau** hiệu ứng (bóng,
    mép mờ tràn ngoài hình; `None` khi không có nội dung tràn). Trả byte target, pass hiệu ứng, lần đọc, đoạn mới,
    `backdrops` (`strip` chỉ tính ở ca `Ŝ = ∅`, `None` khi backdrop chạy). `Ŝ = ∅` (K-4, review Codex r5) chỉ bỏ phần thu backdrop: biên nội dung sau hiệu ứng cắt theo đích còn
    khác rỗng ⇒ đường `tràn` (0 byte, 0 pass, 0 đoạn backdrop; `strip` px của `C'` vẽ như dải tràn); rỗng ⇒ cull.
    """
    s_hat = clip_to(box, dst)
    if s_hat is None:
        vis = clip_to(content, dst) if content is not None else None
        if vis is None:
            return dict(CULLED)
        return dict(CULLED, path="tràn", strip=size(vis)[0] * size(vis)[1])
    sw, sh = size(s_hat)
    sb = sw * sh
    bhat = 4 * sb
    md = m_delta(sigma_px, m_c)
    if sigma_px < 0.25:
        if md == 0:  # đường 3c: không pass, N đọc từ B̂
            return dict(path="3c", d=None, r=0, A=None, lvl=0, bhat=bhat, X=0, total=bhat, passes=0, reads=2 * sb,
                        segments=1, backdrops=1, strip=None)
        r = md  # đường 3d: `m_Δ` đã gồm +1 vết song tuyến (WP-BACKDROP 3.3)
        a = align8(s_hat, r)
        aw, ah = size(a)
        x = 4 * aw * ah
        return dict(path="3d", d=1, r=r, A=(aw, ah), box_A=a, lvl=0, bhat=bhat, X=x, total=bhat + x, passes=1,
                    reads=aw * ah + sb * (1 + 4), segments=1, backdrops=1, strip=None)
    ds = d_sigma(sigma_px)
    d = min(8, ds * 2 ** k)
    r = reach(sigma_px) + md
    a = align8(s_hat, r)
    aw, ah = size(a)
    lw, lh = aw // d, ah // d
    lvl = 2 * BLUR_BPP * lw * lh
    kk = kernel(sigma_px, d)
    reads = (0 if d == 1 else aw * ah) + 2 * (2 * kk + 1) * lw * lh + sb * (1 + (1 if d == 1 else 4))
    return dict(path="3a" if d == 1 else "3b", d=d, ds=ds, r=r, A=(aw, ah), box_A=a, level=(lw, lh), lvl=lvl,
                bhat=bhat, X=0, total=lvl + bhat, passes=2 if d == 1 else 3, reads=reads, segments=1, backdrops=1,
                strip=None)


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


V4, V2, S1 = (16, 16), (8, 8), (4, 4)
ALIGN = 256  # min_uniform_buffer_offset_alignment của Limits::default()

# BẢNG BỐ CỤC DUY NHẤT (review Codex r4): mọi offset, cỡ trường, raw và cỡ struct của uniform trong hai kế hoạch sinh
# từ bảng này qua `struct_layout`. Trường là `(tên, cỡ, align)` hoặc `(tên, "TênStruct")` (struct lồng, luật uniform:
# align = roundUp(16, align lớn nhất của struct), trường kế tiếp bắt đầu ở bội 16). Văn bản trích bảng sinh ra
# (`layout_table`, `--tables`) giữa hai dấu `<!-- model:layout Tên -->` … `<!-- /model:layout -->`; `--check` so toàn
# văn khối (`check_tables`).
STRUCTS = {
    # EffectParams của WP-BLUR 3.7 (bảng U-B).
    "EffectParams": [("weights", 528, 16), ("color", *V4), ("mask_rect", *V4), ("mask_radii", *V4), ("origin", *V2),
                     ("offset", *V2), ("dir", *V2), ("k", *S1), ("d", *S1), ("flags", *S1)],
    # BackdropParams của WP-BACKDROP 3.6.
    "BackdropParams": [("w_rows", 48, 16), ("tint", *V4), ("fallback", *V4), ("mask_rect", *V4), ("mask_radii", *V4),
                       ("bhat_origin", *V2), ("n_origin", *V2), ("c_origin", *V2), ("opacity", *S1), ("d", *S1),
                       ("flags", *S1)],
    # Đuôi bộ lọc có thẻ loại của WP-GLASS A.3.3: đúng ba trường; `count`, `anchor` thuộc struct chứa.
    "FilterTail": [("kinds", *V4), ("seeds", *V4), ("params", 320, 16)],
    "SingleFilterParams": [("kinds", *V4), ("seeds", *V4), ("params", 80, 16), ("anchor", *V2), ("src_origin", *V2),
                           ("mask_rect", *V4), ("mask_radii", *V4), ("flags", *S1)],
}
STRUCTS["EffectParamsBackdrop"] = STRUCTS["EffectParams"] + [("read_box", *V4), ("clamp_box", *V4)]
STRUCTS["BackdropParamsGlass"] = STRUCTS["BackdropParams"] + [("glass", *V4), ("tail", "FilterTail"), ("anchor", *V2),
                                                               ("count", *S1)]
STRUCTS["ComposeParams"] = [("tail", "FilterTail"), ("mask_rect", *V4), ("mask_radii", *V4), ("anchor", *V2),
                            ("c_origin", *V2), ("opacity", *S1), ("flags", *S1), ("count", *S1)]

# Struct có bảng trong kế hoạch: tên ⇒ tệp chứa (đúng một lần, không có ở tệp kia).
LAYOUT_DOCS = {"EffectParamsBackdrop": "WP-BACKDROP.md", "BackdropParams": "WP-BACKDROP.md",
               "FilterTail": "WP-GLASS.md", "BackdropParamsGlass": "WP-GLASS.md", "ComposeParams": "WP-GLASS.md",
               "SingleFilterParams": "WP-GLASS.md"}


def _field_offset(off, al):
    """Offset của trường: căn `off` lên `al` (đột biến loại offset thay hàm này)."""
    return ru(al, off)


def _struct_size(raw, al):
    """Cỡ struct: raw làm tròn lên align lớn nhất (đột biến loại cỡ thay hàm này)."""
    return ru(al, raw)


def struct_layout(name):
    """`(hàng, raw, cỡ, align)`; hàng `(tên, struct lồng hoặc None, offset, cỡ, align)`, struct lồng có thêm hàng
    `tên.trường` với offset tuyệt đối."""
    rows, off, maxal = [], 0, 1
    for f in STRUCTS[name]:
        if isinstance(f[1], str):
            sub_rows, _raw, sz, al = struct_layout(f[1])
            al = ru(16, al)
            o = _field_offset(off, al)
            rows.append((f[0], f[1], o, sz, al))
            rows += [(f"{f[0]}.{n}", s, o + so, ss, sa) for n, s, so, ss, sa in sub_rows]
            off = ru(16, o + sz)
        else:
            _n, sz, al = f
            o = _field_offset(off, al)
            rows.append((f[0], None, o, sz, al))
            off = o + sz
        maxal = max(maxal, al)
    return rows, off, _struct_size(off, maxal), maxal


def layout(name):
    _rows, raw, sz, _al = struct_layout(name)
    return raw, sz


def md_table(header, rows):
    """Dòng của một bảng markdown (đầu, phân cách, thân); ô là chuỗi."""
    line = lambda cells: "| " + " | ".join(cells) + " |"  # noqa: E731
    return [line(header), "|" + "---|" * len(header)] + [line(r) for r in rows]


def layout_table(name):
    """Bảng bố cục của một struct (thân của khối `<!-- model:layout Tên -->` trong kế hoạch)."""
    rows, raw, sz, al = struct_layout(name)
    body = [[f"`{n}`" + (f" (`{sub}`)" if sub else ""), str(o), str(s), str(a)] for n, sub, o, s, a in rows]
    return md_table([f"`{name}`", "offset", "cỡ", "align"], body + [["**raw / cỡ**", "—", f"{raw} / {sz}", str(al)]])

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
    """Hàm chuẩn hoá dùng chung của `ColorMatrix` (A.3.4): không hữu hạn ⇒ IDENTITY (ADR); hữu hạn kẹp ±2^64; `−0` ⇒ `+0`
    (cộng `+0`: để `then` với `IDENTITY` giữ bit, glassplan-fix5)."""
    if not all(math.isfinite(v) for v in m):
        return [1.0 if i in (0, 6, 12, 18) else 0.0 for i in range(20)]
    return [min(COLOR_MATRIX_COEFF_MAX, max(-COLOR_MATRIX_COEFF_MAX, v)) + 0.0 for v in m]


def _cm_arith(x):
    """Làm tròn của mỗi phép nhân/cộng trung gian trong `then`: `f64` (số thực Python). Đột biến PG-22 thay bằng `f32r`."""
    return x


def _then_clamp(m):
    """Bước (3) của `then`: kẹp kết quả bằng hàm chuẩn hoá chung (đột biến "không kẹp kết quả" thay hàm này)."""
    return normalize_color_matrix(m)


def cm_then_raw(a, b):
    """Bước (1)–(2) của `a.then(b)` (áp `a` rồi `b`, WP-GLASS A.3.4): chuẩn hoá hai đầu vào, rồi
    `r[i][k] = Σⱼ b[i][j] · a[j][k]` (+ `b[i][4]` ở cột hằng `k = 4`), nhân và cộng trái sang phải `j = 0..3` rồi cộng
    hằng, mỗi phép làm tròn bằng `_cm_arith`."""
    a, b = normalize_color_matrix(a), normalize_color_matrix(b)
    out = []
    for i in range(4):
        for k in range(5):
            acc = _cm_arith(b[5 * i] * a[k])
            for j in range(1, 4):
                acc = _cm_arith(acc + _cm_arith(b[5 * i + j] * a[5 * j + k]))
            if k == 4:
                acc = _cm_arith(acc + b[5 * i + 4])
            out.append(acc)
    return out


def _then_zero_sign(m):
    """Bước (5) của `then`: `−0` ⇒ `+0` trên giá trị ĐÃ ép `f32` (review Codex r6: ép `f32` làm tròn số `f64` rất nhỏ
    âm về `−0`, vd. `−2^-150` ⇒ `−0`; chuẩn hoá ở bước (3) không thấy số này vì nó khác 0 trong `f64`). Đột biến "chuẩn
    hoá dấu trước khi ép" thay hàm này bằng hàm đồng nhất."""
    return [v + 0.0 for v in m]


def cm_then(a, b):
    """`a.then(b)` đủ năm bước: (1) kẹp đầu vào, (2) nhân/cộng `f64`, (3) kẹp kết quả vào `[−2^64, 2^64]`, (4) ép
    `f32`, (5) `−0` ⇒ `+0` sau khi ép."""
    return _then_zero_sign([f32r(v) for v in _then_clamp(cm_then_raw(a, b))])


def _cm_with(**kv):
    """IDENTITY với một số phần tử đặt lại, khoá `m{chỉ số}`."""
    m = list(CM_IDENTITY)
    for k, v in kv.items():
        m[int(k[1:])] = v
    return m


P64 = 2.0 ** 64
# Ca của `then` (Q-G12, QC của chủ dự án; bảng sinh `table:cm_then`): (tên, a, b, phần tử (i, k), mô tả a, mô tả b).
CM_THEN_CASES = (
    ("`2^64 × 2^64`", _cm_with(m0=P64), _cm_with(m0=P64), (0, 0), "`IDENTITY`, `m[0] = 2^64`", "như `a`"),
    ("bốn tích cùng dấu", _cm_with(m0=P64, m5=P64, m10=P64, m15=P64), _cm_with(m0=P64, m1=P64, m2=P64, m3=P64, m4=P64),
     (0, 0), "cột 0 = `2^64`", "hàng 0 = `2^64`"),
    ("hai dương, hai âm", _cm_with(m0=P64, m5=P64, m10=P64, m15=P64), _cm_with(m0=P64, m1=P64, m2=-P64, m3=-P64),
     (0, 0), "cột 0 = `2^64`", "hàng 0 = `[2^64, 2^64, −2^64, −2^64, 0]`"),
    ("tổng gần trần", _cm_with(m5=1.0, m10=1.0, m15=1.0), _cm_with(m0=P64, m1=P64, m2=P64, m3=P64),
     (0, 0), "cột 0 = 1", "hàng 0 = `[2^64, 2^64, 2^64, 2^64, 0]`"),
    # Review Codex r6: tích `f64` khác 0 rất nhỏ âm, ép `f32` làm tròn (về chẵn) thành `−0`.
    ("underflow về `−0`", _cm_with(m0=-(2.0 ** -149)), _cm_with(m0=0.5), (0, 0), "`IDENTITY`, `m[0] = −2^-149`",
     "`IDENTITY`, `m[0] = 0,5`"),
)


def _f32_bits(m):
    return tuple(struct.unpack("<I", struct.pack("<f", v))[0] for v in m)


def cm_then_identity_matrices():
    """Ma trận kiểm `then` với `IDENTITY` từng bit (mỗi phần tử là `f32`)."""
    sat = [x for row in saturate_rows(1.8) for x in row]
    sat_m = [sat[0], sat[1], sat[2], 0.0, 0.0, sat[3], sat[4], sat[5], 0.0, 0.0, sat[6], sat[7], sat[8], 0.0, 0.0,
             0.0, 0.0, 0.0, 1.0, 0.0]
    mixed = [0.1, -0.3, 2.5, -0.0, 0.2, -0.0, 1.0, -7.25, 0.0, -0.0, 1e-30, -1e30, 3.0, 0.5, -1.0, 0.0, 0.0, -0.0, 0.75,
             0.25]
    huge = _cm_with(m0=P64, m1=P64, m2=-P64, m3=-P64, m4=-0.0)
    return [list(CM_IDENTITY), [f32r(v) for v in sat_m], _cm_with(m0=0.5, m6=0.5, m12=0.5), huge,
            [f32r(v) for v in mixed], [-0.0] * 20]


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


# Ca của K-4 (WP-BACKDROP 3.7, bảng sinh `table:cull`): (tên, hình `box(S)`, đích, σ px, `m_c`, biên nội dung sau hiệu
# ứng). Cột đầu vào của bảng mang đúng tên tham số của `panel` (`CULL_INPUT_COLUMNS`, kiểm ở `check_param_names`).
# Ca 6, 7: hình 40 × 40 ngoài mép phải đích 5 px, `DropShadow` σ 0 dời 12 px (ADR `0019:126`: bóng tràn ngoài hình).
CULL_CASES = (
    ("ngoài đích, σ 0", (100, 100, 120, 120), (10, 10), 0, 0, None),
    ("ngoài đích, σ 24", (100, 100, 120, 120), (10, 10), 24, 0, None),
    ("ngoài đích, σ 0, m_c 16", (100, 100, 120, 120), (10, 10), 0, 16, None),
    ("toạ độ âm", (-50, -50, -10, -10), (100, 100), 24, 0, None),
    ("rộng 0", (40, 0, 40, 50), (100, 100), 24, 0, None),
    ("hình ngoài đích 5 px, bóng dời 12 px vào đích", (105, 20, 145, 60), (100, 100), 24, 0, (93, 20, 145, 60)),
    ("hình ngoài đích 5 px, bóng dời 12 px ra xa", (105, 20, 145, 60), (100, 100), 24, 0, (105, 20, 157, 60)),
)
CULL_KEYS = ("path", "total", "passes", "reads", "segments", "backdrops", "strip")

# ---------------------------------------------------------------------------------------------
# Mốc API (WP-BACKDROP 3.1; review Codex r6 CHẶN): Rust không cho biến thể của enum công khai visibility riêng, nên
# biến thể chưa công khai sống trong `EffectEntry` (`pub(crate)`) tới bước công khai của nó. Bảng sinh `table:api` và
# luật `check_api_rules` là nguồn duy nhất của "biến thể nào công khai ở mốc nào".

# Thứ tự thực hiện (WP-BLUR `bl9`; WP-BACKDROP `bk2`; WP-GLASS A.5: `gl5` ⇒ `gl7` (M-V3) ⇒ `gl6`; WP-REFRACT B.3).
API_STEP_ORDER = ("bl9", "bk2", "gl2", "gl5", "gl7", "gl6", "rf2", "rf6")
# Bước được phép thêm API công khai, kèm nguồn quyết định. Q-K1 (chủ dự án 2026-12-21): "Công khai một đợt ở gl6, sau
# gl5 và WP-SCENE cửa sổ"; M-V3 (`gl7`) đứng trước theo Q-K15.
API_PUBLISH_STEPS = {"bl9": "WP-BLUR 3.1", "gl6": "Q-K1, Q-G3", "rf6": "WP-REFRACT `rf6`"}
# Biến thể của danh sách hiệu ứng: (bước có trong `EffectEntry` nội bộ hoặc None, bước vào `Effect` công khai).
API_VARIANTS = {"Blur": (None, "bl9"), "DropShadow": (None, "bl9"), "Backdrop": ("bk2", "gl6"),
                "ColorMatrix": ("gl2", "gl6"), "Noise": ("gl2", "gl6"), "Refraction": ("rf2", "rf6")}
# Mục công khai khác (ngoài biến thể): bước công khai. Trước bước đó chúng là `pub(crate)` (trường của `FrameStats`
# `#[non_exhaustive]`: `pub(crate)` rồi `pub`, cộng thêm).
API_ITEMS = {"`Effect`, `Blur`, `DropShadow`, `with_effects`, `effects()`, `MAX_EFFECTS_PER_LAYER`, "
             "`FrameStats::effect_passes`": "bl9",
             "`BackdropFilter` (gồm `glass`, `with_noise`, `with_highlight`), `MAX_BACKDROPS`, `FrameStats::backdrops`":
                 "gl6",
             "kiểu `ColorMatrix`, `Noise`": "gl6", "kiểu `Refraction`": "rf6"}


def api_rows():
    """Mỗi bước của `API_STEP_ORDER`: (bước, biến thể của `Effect`, biến thể riêng của `EffectEntry`, mục công khai mới
    ở bước, nguồn quyết định công khai hoặc '—')."""
    pos = {s: i for i, s in enumerate(API_STEP_ORDER)}
    rows = []
    for i, step in enumerate(API_STEP_ORDER):
        pub = tuple(v for v, (_a, p) in API_VARIANTS.items() if pos[p] <= i)
        internal = tuple(v for v, (a, p) in API_VARIANTS.items() if a is not None and pos[a] <= i < pos[p])
        new = tuple(f"`Effect::{v}`" for v, (_a, p) in API_VARIANTS.items() if p == step and _a is not None)
        new += tuple(name for name, p in API_ITEMS.items() if p == step)
        rows.append((step, pub, internal, new, API_PUBLISH_STEPS.get(step, "—")))
    return tuple(rows)


def check_api_rules():
    """Luật của mốc API (review Codex r6). Rỗng = đạt."""
    fails = []
    order = API_STEP_ORDER
    if len(set(order)) != len(order):
        return [f"thứ tự bước trùng: {order}"]
    pos = {s: i for i, s in enumerate(order)}
    for gate in ("gl5", "gl7"):  # Q-K1: sau gl5; Q-K15: M-V3 (gl7) trước công khai
        if pos["gl6"] < pos[gate]:
            fails.append(f"gl6 (công khai, Q-K1) đứng trước {gate}")
    for v, (a, p) in API_VARIANTS.items():
        if p not in API_PUBLISH_STEPS:
            fails.append(f"Effect::{v} công khai ở {p}, không phải bước công khai đã duyệt {sorted(API_PUBLISH_STEPS)}")
        if a is not None and pos[a] >= pos[p]:
            fails.append(f"Effect::{v}: bước nội bộ {a} không đứng trước bước công khai {p}")
    for name, p in API_ITEMS.items():
        if p not in API_PUBLISH_STEPS:
            fails.append(f"{name} công khai ở {p}, không phải bước công khai đã duyệt")
    prev = ()
    for step, pub, internal, _new, _src in api_rows():
        if set(pub) & set(internal):
            fails.append(f"{step}: biến thể vừa công khai vừa nội bộ {sorted(set(pub) & set(internal))}")
        if not set(prev) <= set(pub):
            fails.append(f"{step}: biến thể công khai bị rút lại {sorted(set(prev) - set(pub))}")
        if set(pub) != set(prev) and step not in API_PUBLISH_STEPS:
            fails.append(f"{step}: thêm biến thể công khai {sorted(set(pub) - set(prev))} ngoài bước công khai")
        prev = pub
    if api_rows()[-1][2]:
        fails.append(f"còn biến thể nội bộ sau bước cuối: {api_rows()[-1][2]}")
    g = step_graph()
    for i, a in enumerate(order):  # thứ tự của bảng phải là một thứ tự merge được phép (review Codex r7)
        for b in order[i + 1:]:
            if b in ancestors(a, g):
                fails.append(f"thứ tự bước của bảng api: {b} đứng sau {a} nhưng là tổ tiên của {a}")
    return fails


# ---------------------------------------------------------------------------------------------
# Giao và dùng (review Codex r7; lớp lỗi lặp của r6, r7: một test, móc hay API dùng ở bước sớm hơn bước giao nó). Nguồn
# duy nhất của "mục nào giao ở bước nào, bước nào dùng": bảng sinh `table:flow` (WP-BACKDROP 5.1), luật
# `check_flow_rules` (bước giao là tổ tiên, hoặc chính nó, của mọi bước dùng trong đồ thị phụ thuộc) và
# `check_flow_text` (cột "Cần" và hàng bước của kế hoạch khớp dữ liệu này, hai chiều).

# Chuỗi tuần tự của mỗi WP (WP-BACKDROP 5 "tuần tự", 5.1; WP-GLASS A.5 "`gl0` ⇒ … ⇒ `gl5` ⇒ `gl7` ⇒ `gl6`"; B.3). Bước
# đo (`bk0`, `gl0`, `rf0`) không nằm trong chuỗi; chúng giao KẾT QUẢ ĐO (nhãn `D-n`, `D-Gn`, `D-Rn` trong hàng; mục loại
# "kết quả đo" của `FLOW_ITEMS`, review Codex r9: bản fix8 không ép "bước đầu là đo", `bk0` không là tổ tiên của `bk2`,
# `gl0` không là tổ tiên của `gl6`) và cạnh tới bước dùng đi qua cột "Cần" (`bk0` ⇒ `bk2`, `gl0` ⇒ `gl1`, `rf0` ⇒
# `rf1`); `bk1` (tham chiếu CPU) không dùng kết quả đo nên không cần `bk0`. WP-BLUR không có
# chuỗi ở đây (cột "Cần" của nó chỉ ghi WP-LAYER, và `bl2` làm được trước `bl1`, WP-BLUR 5.1 (5)): bước `bl*` chỉ là tổ
# tiên qua cạnh "Cần" ghi rõ, nên luật không bao giờ coi một bước `bl*` là đã merge khi kế hoạch không buộc.
STEP_CHAINS = (tuple(f"bk{i}" for i in range(1, 15)), ("gl1", "gl2", "gl3", "gl4", "gl5", "gl7", "gl6"),
               tuple(f"rf{i}" for i in range(1, 7)))
# Cột "Cần" của các bảng bước (WP-BACKDROP 5, WP-GLASS A.5, B.3): mọi tên bước nêu trong ô, so với văn bản.
STEP_NEEDS = {
    "bk0": ("L-b4", "bl5", "L-b0"), "bk1": ("L-b1", "bl1"), "bk2": ("bk0", "bl3"), "bk3": ("bl4", "L-b3"),
    "bk4": ("bk3", "L-b4"), "bk5": ("bk4", "L-b5", "L-b7"), "bk6": ("bk5", "bl5"), "bk7": ("bk6", "bl6"),
    "bk8": ("bk7", "L-b6", "bl8"), "bk9": ("bk8", "bl7"), "bk10": ("bk9", "L-b8", "bl9"),
    "bk11": ("bk10", "L-b9", "L-b10", "bl10", "bl11"), "bk12": ("bk11", "L-b11", "bl12"),
    "bk13": ("bk12", "L-b12", "bl13"), "bk14": ("bk13", "L-b13", "bl14"),
    "gl0": ("bk6",), "gl1": ("gl0", "bk1"), "gl2": ("bk2",), "gl3": ("gl2", "bk7"), "gl4": ("gl3", "bk9"),
    "gl5": ("gl4", "bk13"), "gl7": ("gl5", "bk14"), "gl6": ("gl7",),
    "rf0": ("gl6",), "rf1": ("rf0",), "rf2": ("rf1",), "rf3": ("rf2",), "rf4": ("rf3",), "rf5": ("rf4",), "rf6": ("rf5",),
}
STEP_TOKEN_RE = re.compile(r"\b(?:bk|bl|gl|rf)\d+\b|\bL-b\d+\b")
STEP_ROW_RE = re.compile(r"^\| \*\*((?:bk|gl|rf)\d+)\*\* \|.*$", re.M)

DOCTEST_VIS = "effect_variants_not_public_before_gl6"
# (mục, loại, chuỗi nhận diện trong hàng bước hoặc None, bước giao, {bước dùng: bằng chứng trong hàng, None = chuỗi nhận
# diện}, {bước thăm dò bản tạm (không commit, không tính luật): lý do}). Bước `bl*` không quét (WP-BLUR.md ngoài mô hình).
FLOW_ITEMS = (
    ("`Effect` công khai (`Effect::Blur`, `with_effects` gọi từ crate ngoài)", "API công khai", None, "bl9",
     {"bk10": DOCTEST_VIS, "gl5": DOCTEST_VIS, "gl6": DOCTEST_VIS, "rf2": DOCTEST_VIS}, {}),
    (f"doctest `{DOCTEST_VIS}` (cặp `compile_fail`/đối chứng, 3.1)", "test", DOCTEST_VIS, "bk10",
     {"gl5": None, "gl6": None, "rf2": None}, {}),
    ("`FORCE_BACKDROP_SOLID`", "móc kiểm thử", "FORCE_BACKDROP_SOLID", "bk7", {"bk8": None, "bk9": None, "gl3": None}, {}),
    ("`DENY_BACKDROP_BYTES`", "móc kiểm thử", "DENY_BACKDROP_BYTES", "bk9", {"bk10": "DM-K"}, {}),
    ("`DENY_SCENE_R`", "móc kiểm thử", "DENY_SCENE_R", "bk5", {"bk10": "DM-K", "gl3": None}, {}),
    ("`MAX_BACKDROPS`", "hằng", "MAX_BACKDROPS", "bk2",
     {"bk5": "backdrop_rank_ninth_falls_back", "bk9": "frame_stats_nine_backdrops", "gl6": None}, {}),
    ("`EffectEntry`", "API nội bộ", "EffectEntry", "bk2", {"gl2": None, "gl6": None, "rf2": None, "rf6": None},
     {"bk0": "D-2, bản tạm", "gl0": "đo cỡ, bản tạm"}),
    ("`BackdropFilter`", "API nội bộ (`gl6` công khai)", "BackdropFilter", "bk2", {"gl6": None}, {}),
    ("`FrameStats::backdrops`", "bộ đếm", "FrameStats::backdrops", "bk2", {"gl6": None}, {}),
    ("`DisplayList::backdrop_count`", "API nội bộ", "backdrop_count", "bk2", {"bk5": "scene_reads"}, {}),
    ("`COPY_SRC` của `TargetDesc::viewport`", "cờ target", "COPY_SRC", "bk4", {}, {"bk0": "D-4, bản vá tạm"}),
    ("`graphics/backdrop_ref.rs`", "tệp thử", "backdrop_ref", "bk1",
     {"bk3": "backdrop_plan_matches_model", "bk6": "backdrop_gpu_in_interval_", "gl1": None, "rf3": None}, {}),
    ("`gpu/backdrop_plan.rs`", "tệp", "gpu/backdrop_plan.rs", "bk3", {"rf3": None}, {}),
    ("`gpu/compose.wgsl`", "tệp", "gpu/compose.wgsl", "bk5", {"bk7": "fs_backdrop_solid"}, {}),
    ("bộ đo của `bk14` (7.2, 7.3)", "bộ đo", None, "bk14", {"gl7": "WP-BACKDROP 7.2, 7.3"}, {}),
    # Kết quả đo/dò của bước đo (review Codex r9): bước dùng phải là hậu duệ của bước đo.
    ("D-1 của `bk0` (chép hộp con có `dst_origin`, đúng byte)", "kết quả đo", "D-1", "bk0", {"bk4": None}, {}),
    ("D-2 của `bk0` (`size_of` với `Backdrop` bản tạm)", "kết quả đo", "D-2", "bk0", {"bk2": None}, {}),
    ("D-3 của `bk0` (baseline `render`, `encode_ns` của S-BD-thẳng)", "kết quả đo", "D-3", "bk0", {"bk14": None}, {}),
    ("D-4 của `bk0` (`COPY_SRC` của `TargetDesc::viewport`, A/B)", "kết quả đo", "D-4", "bk0", {"bk4": None}, {}),
    ("D-5 của `bk0` (pass 4 mẫu cắt hai đoạn)", "kết quả đo", "D-5", "bk0", {"bk8": None}, {}),
    ("D-6 của `bk0` (đối chiếu tên với mã đã merge, `device.limits()`)", "kết quả đo (sửa kế hoạch trong PR của `bk0`)",
     "D-6", "bk0", {}, {}),
    ("D-G1 của `gl0` (băm `lowbias32` CPU = WGSL)", "kết quả đo", "D-G1", "gl0", {"gl1": None, "gl3": None}, {}),
    ("D-G2 của `gl0` (`size_of` với `ColorMatrix` bản tạm)", "kết quả đo", "D-G2", "gl0", {"gl2": None}, {}),
    ("D-G3 của `gl0` (baseline S-GL4)", "kết quả đo", "D-G3", "gl0", {"gl7": None}, {}),
    ("D-R1 của `rf0` (ảnh `K_DISP`, `bevel`, `specular`)", "kết quả đo", "D-R1", "rf0", {"rf1": None}, {}),
    ("D-R2 của `rf0` (chi phí ba mẫu, chỉ tương đối)", "kết quả đo (báo cáo)", "D-R2", "rf0", {}, {}),
)
MEASURE_STEPS = ("bk0", "gl0", "rf0")
MEASURE_LABEL_RE = re.compile(r"\bD-[GR]?\d+\b")


def step_graph():
    """Cạnh "cần": cột "Cần" (`STEP_NEEDS`) cộng chuỗi tuần tự (`STEP_CHAINS`)."""
    g = {s: set(v) for s, v in STEP_NEEDS.items()}
    for chain in STEP_CHAINS:
        for a, b in zip(chain, chain[1:]):
            g.setdefault(b, set()).add(a)
    return g


def ancestors(step, g):
    """Tổ tiên của `step` (gồm chính nó): mọi bước phải merge trước nó ở mọi thứ tự merge được phép."""
    seen, todo = {step}, [step]
    while todo:
        for p in g.get(todo.pop(), ()):
            if p not in seen:
                seen.add(p)
                todo.append(p)
    return seen


def check_flow_rules():
    """Luật giao/dùng (review Codex r7). Rỗng = đạt."""
    fails, g = [], step_graph()
    for s in g:
        if any(s in ancestors(p, g) for p in g[s]):
            fails.append(f"đồ thị phụ thuộc có vòng qua {s}")
    for name, _kind, _tok, dlv, uses, probes in FLOW_ITEMS:
        for u in uses:
            if dlv not in ancestors(u, g):
                fails.append(f"{name}: dùng ở {u} nhưng giao ở {dlv}, không phải tổ tiên của {u} (thứ tự merge được phép "
                             f"cho {u} merge trước {dlv})")
        if dlv in uses or dlv in probes or set(uses) & set(probes):
            fails.append(f"{name}: bước giao/dùng/thăm dò trùng")
    return fails


def check_flow_text(texts):
    """Cột "Cần" khớp `STEP_NEEDS`; hàng bước giao và dùng chứa chuỗi nhận diện hay bằng chứng; mọi hàng bước chứa
    chuỗi nhận diện là bước giao, dùng hoặc thăm dò của mục (hai chiều)."""
    fails, rows = [], {}
    for path in (BACKDROP_MD, GLASS_MD):
        for mt in STEP_ROW_RE.finditer(texts[path]):
            rows[mt.group(1)] = (os.path.basename(path), mt.group(0))
    if set(rows) != set(STEP_NEEDS):
        fails.append(f"hàng bước của kế hoạch {sorted(rows)} != STEP_NEEDS {sorted(STEP_NEEDS)}")
    for s, (base, line) in rows.items():
        need = set(STEP_TOKEN_RE.findall(_cells(line)[-2]))
        if need != set(STEP_NEEDS.get(s, ())):
            fails.append(f"{base}: cột Cần của {s} {sorted(need)} != mô hình {sorted(STEP_NEEDS.get(s, ()))}")
    for name, _kind, tok, dlv, uses, probes in FLOW_ITEMS:
        if tok is not None and dlv in rows and tok not in rows[dlv][1]:
            fails.append(f"{name}: hàng {dlv} (bước giao) không nêu {tok!r}")
        for u, ev in uses.items():
            ev = ev or tok
            if u in rows and ev not in rows[u][1]:
                fails.append(f"{name}: hàng {u} (bước dùng) không nêu {ev!r}")
        if tok is not None:
            extra = sorted(s for s, (_b, line) in rows.items() if tok in line and s != dlv and s not in uses
                           and s not in probes)
            if extra:
                fails.append(f"{name}: hàng {extra} nêu {tok!r} mà không là bước giao/dùng/thăm dò của mô hình")
    for m in MEASURE_STEPS:  # mọi nhãn kết quả đo của hàng bước đo là một mục "kết quả đo" (review Codex r9)
        labels = set(MEASURE_LABEL_RE.findall(rows[m][1])) if m in rows else set()
        items = {tok for _n, _k, tok, dlv, _u, _p in FLOW_ITEMS if dlv == m and tok}
        if labels != items:
            fails.append(f"nhãn kết quả đo của hàng {m} {sorted(labels)} != mục của FLOW_ITEMS {sorted(items)}")
    return fails


# Đột biến bỏ cạnh từ bước đo tới bước dùng kết quả đo (review Codex r9): luật giao/dùng phải đỏ ở mục "kết quả đo".
MEASURE_EDGE_MUTANTS = (("bỏ cạnh bk0 ⇒ bk2 (D-2 dùng ở bk2 trước khi đo)", "bk2", ("bl3",)),
                        ("bỏ cạnh gl0 ⇒ gl1 (D-G1 dùng ở gl1 trước khi dò)", "gl1", ("bk1",)))


# Tham chiếu chéo TỰ TRÍCH từ văn bản (review Codex r8; lớp lỗi lặp r6, r7, r8: kiểm giao/dùng chỉ phủ mục viết tay
# trong `FLOW_ITEMS`, nên `gl7` dùng bộ đo của `bk14` mà không ai thấy). Quét MỌI ô của MỌI hàng bước (nội dung/phạm vi,
# test, tiêu chí, ngân sách nêu trong hàng, "Cần", cỡ) lấy mọi tên bước (`STEP_TOKEN_RE`) và tên mốc (`STEP_ALIASES`);
# mỗi tên phải là tổ tiên (hoặc chính bước) trong `step_graph`, hoặc nằm trong `STEP_REF_EXEMPT`. Miễn khoá theo
# (bước, tên nêu, đoạn trích chứa chỗ nêu) nên một tham chiếu MỚI tới cùng bước ở chỗ khác của hàng vẫn đỏ; miễn
# không lý do, miễn không còn khớp chỗ nêu nào, hay miễn cho tổ tiên đều là lỗi.
STEP_ALIASES = {"M-V3": "gl7", "M-V4": "rf6"}  # mốc của chủ dự án gắn với một bước (WP-GLASS A.5, B.3)
STEP_REF_RE = re.compile(STEP_TOKEN_RE.pattern + "|" + "|".join(rf"\b{re.escape(a)}\b" for a in STEP_ALIASES))
STEP_REF_EXEMPT = {  # (bước, bước nêu, đoạn trích chứa chỗ nêu): lý do (mọi chỗ là chuyển việc, phủ định hay bước sau)
    ("bk2", "bk10", "doctest kiểm visibility ở `bk10`"): "chỉ chỗ việc ở bước sau (`bk10` giao doctest), `bk2` không dùng",
    ("bk2", "bl9", "cần API công khai của `bl9`"): "nói vì sao doctest không ở `bk2`; `bk2` không cần `bl9` (5.1 (3))",
    ("bk5", "bk6", "trước `bk6` chưa có đường chạy"): "nói trạng thái trước bước sau; test của `bk5` không cần mã `bk6`",
    ("bk7", "bk8", "test của bước này và `bk8` dùng nó"): "bước sau dùng móc mà `bk7` giao (lý do chọn bước giao)",
    ("bk8", "gl7", "xem lại ở M-V3, WP-GLASS `gl7`"): "ảnh của `bk8` được xem lại ở mốc sau; `bk8` không chờ `gl7`",
    ("bk8", "gl6", "trước công khai `gl6`"): "nêu thứ tự của mốc sau, `bk8` không dùng gì của `gl6`",
    ("gl0", "gl2", "so cận trên hàng `gl2` của bảng `table:effect_ram`"):
        "chỉ hàng của bảng sinh (số mô hình); `gl0` đo bằng bản tạm, không dùng mã của `gl2`",
    ("gl2", "gl5", "ca visibility của `ColorMatrix`, `Noise` ở `gl5`"): "chỉ chỗ việc dời sang bước sau (review Codex r7)",
    ("gl2", "bl9", "cần API công khai của `bl9`, mà `gl2` không cần"): "phủ định: `gl2` không cần `bl9`",
    ("gl7", "gl6", "không sang `gl6`"): "cổng chặn bước sau, không dùng gì của `gl6`",
    ("gl6", "rf6", "giữ `compile_fail` tới `rf6`"): "ca của bước sau giữ nguyên tới `rf6`, `gl6` không dùng gì của `rf6`",
}


def step_rows(texts):
    """Hàng bước của hai kế hoạch: {bước: (tệp, dòng)}."""
    rows = {}
    for path in (BACKDROP_MD, GLASS_MD):
        for mt in STEP_ROW_RE.finditer(texts[path]):
            rows[mt.group(1)] = (os.path.basename(path), mt.group(0))
    return rows


def row_step_refs(step, line):
    """Mọi tham chiếu tới bước trong hàng (bỏ nhãn của chính hàng ở ô đầu): [(tên bước, đầu, cuối, chuỗi nêu)]."""
    head = f"| **{step}** |"
    body_at = len(head) if line.startswith(head) else 0
    return [(STEP_ALIASES.get(mt.group(0), mt.group(0)), mt.start(), mt.end(), mt.group(0))
            for mt in STEP_REF_RE.finditer(line, body_at)]


def row_ref_fails(step, base, line, g, exempt, used=None):
    """Lỗi của một hàng bước theo luật tham chiếu; `used` gom các miễn đã khớp."""
    fails, anc = [], ancestors(step, g)
    for ref, a, z, said in row_step_refs(step, line):
        if ref in anc:
            continue
        cov = [k for k in exempt if k[0] == step and k[1] == ref and any(
            i <= a and z <= i + len(k[2]) for i in (mt.start() for mt in re.finditer(re.escape(k[2]), line)))]
        if cov:
            if used is not None:
                used.update(cov)
            continue
        fails.append(f"{base}: hàng {step} nêu {said!r} (…{line[max(0, a - 50):z + 30]}…) mà {ref} không là tổ tiên của "
                     f"{step} trong đồ thị phụ thuộc và không có miễn")
    return fails


def check_step_refs(texts, exempt=None, g=None):
    """Luật tham chiếu tự trích (review Codex r8). Rỗng = đạt."""
    exempt = STEP_REF_EXEMPT if exempt is None else exempt
    g = step_graph() if g is None else g
    fails, used = [], set()
    for s, (base, line) in step_rows(texts).items():
        fails += row_ref_fails(s, base, line, g, exempt, used)
    for k, why in exempt.items():
        if not why.strip():
            fails.append(f"miễn tham chiếu {k} không lý do")
        if k[1] in ancestors(k[0], g):
            fails.append(f"miễn tham chiếu {k} thừa: {k[1]} là tổ tiên của {k[0]}")
        elif k not in used:
            fails.append(f"miễn tham chiếu {k} không khớp chỗ nêu nào (cũ)")
    return fails


def step_ref_mutants(texts):
    """Đột biến tự động của luật tham chiếu: với MỖI hàng bước và MỖI bước không phải tổ tiên của nó (mọi nút của đồ thị
    và mọi hàng), chèn "dùng bộ đo của `X`" vào ô nội dung. Trả (số đột biến, danh sách sống). Mỗi hàng còn một đột
    biến chạy qua toàn văn (`check_step_refs` trên văn bản sửa), các cặp còn lại chạy qua `row_ref_fails` của hàng."""
    g, rows = step_graph(), step_rows(texts)
    nodes = sorted(set(g) | {p for v in g.values() for p in v} | set(rows))
    total, survived = 0, []
    for s, (base, line) in sorted(rows.items()):
        head = f"| **{s}** | "
        others = [t for t in nodes if t not in ancestors(s, g)]
        for i, t in enumerate(others):
            bad = line.replace(head, head + f"dùng bộ đo của `{t}`; ", 1)
            total += 1
            if i == 0:
                path = BACKDROP_MD if base == os.path.basename(BACKDROP_MD) else GLASS_MD
                caught = check_step_refs(dict(texts, **{path: texts[path].replace(line, bad, 1)}), g=g)
            else:
                caught = row_ref_fails(s, base, bad, g, STEP_REF_EXEMPT)
            if not any(f"mà {t} không là tổ tiên của {s} trong" in f for f in caught):
                survived.append(f"tham chiếu {s} → {t}")
    return total, survived


def step_ref_regressions(texts):
    """Ca hồi quy: (tên, văn bản, vá mô hình, (bước, tên nêu phải bị bắt), kiểm giao/dùng cũ phải XANH). Ca r8 là văn bản và mô hình của bản fix7
    (`gl7` cần `gl5`, WP-SCENE; không mục bộ đo): kiểm cũ không thấy, kiểm tự trích phải đỏ."""
    g = texts[GLASS_MD]
    new, old = "| `gl5`, `bk14`, WP-SCENE (cửa sổ có `R`) | M |", "| `gl5`, WP-SCENE (cửa sổ có `R`) | M |"
    assert g.count(new) == 1, "hàng gl7 đổi: sửa ca hồi quy r8"
    yield ("hồi quy r8: gl7 dùng bộ đo của bk14, cột Cần không có bk14", dict(texts, **{GLASS_MD: g.replace(new, old)}),
           {"STEP_NEEDS": dict(STEP_NEEDS, gl7=("gl5",)),
            "FLOW_ITEMS": tuple(x for x in FLOW_ITEMS if x[3] != "bk14")}, ("gl7", "bk14"), True)


# Tên API trong đặc tả test (review Codex r9, CHẶN; lớp lỗi "test dùng accessor/API chưa có ở mốc của nó, hoặc accessor
# không trả loại phần tử test kiểm"). Bản fix8 đòi `effects()` của `gl2` chứa `ColorMatrix::IDENTITY` và `effects()` của
# `rf2` chứa `Refraction`, mà tới `gl6`/`rf6` hai biến thể đó chỉ có trong `EffectEntry`; kiểm giao/dùng và tham chiếu
# không thấy vì chỉ xét tên bước. Luật TỰ TRÍCH từ cột test của MỌI hàng bước (`check_test_api`): (1) mọi tên dạng
# `ident()`, `ident(..)` hay `a::b` trong khoảng mã, cùng tên hàm dựng danh sách (`TEST_API_BARE`), phải có trong `TEST_API`
# với bước giao là tổ tiên hoặc chính bước (bảng sinh `table:test_api`, WP-BACKDROP 5.1); tên của ca `compile_fail` thì
# ngược lại: phải nằm trong đặc tả có `compile_fail` và CHƯA giao; (2) loại phần tử: đặc tả của một test (đoạn tách bởi
# dấu phẩy ở mức ngoặc 0) dùng accessor hay hàm dựng loại `Effect` (kể cả trong tên test, vd. `with_effects_x`) mà nêu
# biến thể chưa vào `Effect` ở bước đó (theo `API_VARIANTS` và đồ thị) là lỗi: phải đi qua `effect_entries()`,
# `with_effect_entries`.
TEST_API = {  # tên: (bước giao, None = có sẵn trên `main` hay thư viện chuẩn; loại; nguồn)
    "effects()": ("bl3", "Effect", "WP-BLUR `bl3` (`pub(crate)`, công khai `bl9`); chỉ phần tử `EffectEntry::Effect(..)`"),
    "with_effects": ("bl3", "Effect", "WP-BLUR `bl3`; nhận `Effect`, bọc thành `EffectEntry::Effect`"),
    "effect_entries()": ("bk2", "EffectEntry", "3.1; mọi phần tử, gồm biến thể nội bộ"),
    "with_effect_entries": ("bk2", "EffectEntry", "3.1; cửa duy nhất vào danh sách"),
    "BackdropFilter::new": ("bk2", "mục", "3.1 (`pub(crate)` tới `gl6`)"),
    "FrameStats::backdrops": ("bk2", "mục", "3.1 (`pub(crate)` tới `gl6`)"),
    "BackdropFilter::glass": ("gl2", "mục", "WP-GLASS A.3.4"),
    "ColorMatrix::IDENTITY": ("gl2", "mục", "WP-GLASS A.3.4 (`pub(crate)` tới `gl6`)"),
    "ColorMatrix::brightness": ("gl2", "mục", "WP-GLASS A.3.4"),
    "ColorMatrix::grayscale": ("gl2", "mục", "WP-GLASS A.3.4"),
    "Noise::amount": ("gl2", "mục", "WP-GLASS A.3.4"),
    "Refraction::new": ("rf2", "mục", "WP-GLASS B.2 (`pub(crate)` tới `rf6`)"),
    "Effect::ColorMatrix": ("gl6", "compile_fail", "ca `compile_fail` (3.1) trước `gl6`"),
    "Effect::Noise": ("gl6", "compile_fail", "ca `compile_fail` (3.1) trước `gl6`"),
    "Effect::Refraction": ("rf6", "compile_fail", "ca `compile_fail` (3.1) trước `rf6`"),
    # Tên gọi có đối số, ghi `tên(..)` (review Codex r10: bản fix9 chỉ thấy `ident()`, nên bỏ qua im lặng các tên này).
    "Blur(..)": ("bl3", "mục", "WP-BLUR `bl3`; cách viết phần tử trong danh sách của `gl3`"),
    "DropShadow(..)": ("bl3", "mục", "WP-BLUR `bl3`; cách viết phần tử trong danh sách của `gl3`"),
    "ColorMatrix(..)": ("gl2", "mục", "WP-GLASS A.3.4; cách viết phần tử trong danh sách của `gl3`"),
    "Noise(..)": ("gl2", "mục", "WP-GLASS A.3.4; cách viết phần tử trong danh sách của `gl3`"),
    "brightness(..)": ("gl2", "mục", "`ColorMatrix::brightness` viết tắt, WP-GLASS A.3.4"),
    "then(..)": ("gl2", "mục", "`ColorMatrix::then`, WP-GLASS A.3.4"),
    "tail(..)": (None, "ký hiệu", "đuôi bộ lọc trong công thức ghép, WP-GLASS A.3.3"),
    "filters(..)": (None, "ký hiệu", "chuỗi bộ lọc trong công thức ghép, WP-GLASS A.3.3"),
    "f32::MAX": (None, "có sẵn", "`f32`"),
    "Msaa::X4": (None, "có sẵn", "`Msaa` trên `main`"),
    "clone()": (None, "có sẵn", "`Clone`"),
    "is_finite()": (None, "có sẵn", "`f32`"),
    "to_bits()": (None, "có sẵn", "`f32`"),
}
TEST_API_BARE = ("with_effects", "with_effect_entries")
# Nhóm 1: đường dẫn `a::b` (mọi độ dài, cả kiểu chữ thường như `f32::MAX`). Nhóm 2: tên đứng trước dấu mở ngoặc (hàm, phương
# thức, macro `x!(`, có hay không `::<T>`); nhóm 3 là `)` khi gọi không đối số. Tên trần không ngoặc, không `::` (trường,
# biến, tên kiểu, vd. `kinds`, `Refraction`) KHÔNG tự trích, trừ `TEST_API_BARE`: giới hạn ghi ở WP-BACKDROP 5.1.
TEST_API_RE = re.compile(r"\b([A-Za-z_]\w*(?:::[A-Za-z_]\w*)+)|\b([A-Za-z_]\w*!?)(?:::<[^>]*>)?\((\)?)")
# Chữ nhận biến thể trong đặc tả (cả trong tên test, nối bằng `_`).
VARIANT_WORDS = {"Backdrop": ("Backdrop", "BackdropFilter", "backdrop"),
                 "ColorMatrix": ("ColorMatrix", "color_matrix", "IDENTITY"), "Noise": ("Noise", "noise"),
                 "Refraction": ("Refraction", "refraction")}


def _word_re(w):
    """Tên `w` đứng riêng (ranh giới là ký tự không phải chữ, số; `_` tính là ranh giới để thấy tên trong tên test)."""
    return re.compile(rf"(?<![A-Za-z0-9]){re.escape(w)}(?![A-Za-z0-9])")


def _row_cells(line):
    """Ô của một hàng bảng, tách ở `|` không thoát (`\\|` trong ô giữ nguyên)."""
    return [c.strip() for c in re.split(r"(?<!\\)\|", line.strip().strip("|"))]


def test_specs(cell):
    """Đặc tả từng test của ô test: các đoạn tách bởi dấu phẩy ở mức ngoặc tròn 0, ngoài khoảng mã."""
    specs, depth, code, cur = [], 0, False, ""
    for ch in cell:
        code = (not code) if ch == "`" else code
        depth += (ch == "(" and not code) - (ch == ")" and not code)
        if ch == "," and depth == 0 and not code:
            specs.append(cur.strip())
            cur = ""
        else:
            cur += ch
    return [s for s in specs + [cur.strip()] if s]


def spec_api_tokens(spec):
    """Tên API của một đặc tả, chỉ trong khoảng mã, kèm chỗ nêu: [(tên, đầu, cuối)]. Tên: đường dẫn `a::b`, `ident()`,
    `ident(..)` (gọi có đối số, gồm lời gọi lồng trong đối số) và tên hàm dựng của `TEST_API_BARE` (một tên, có ngoặc hay
    không). Chỗ nêu là phần thay được bằng tên khác: cả `ident()`, nhưng chỉ `ident` khi có đối số."""
    toks = []
    for sp in re.finditer(r"`([^`]*)`", spec):
        at, span = sp.start(1), sp.group(1)
        for mt in TEST_API_RE.finditer(span):
            path, call, empty = mt.groups()
            if path is not None:
                toks.append((path, at + mt.start(), at + mt.end()))
            elif call not in TEST_API_BARE:
                toks.append((call + ("()" if empty else "(..)"), at + mt.start(), at + mt.end() if empty else at + mt.end(2)))
        toks += [(b, at + mt.start(), at + mt.end()) for b in TEST_API_BARE
                 for mt in re.finditer(rf"(?<!\w){b}(?!\w)", span)]
    return toks


def spec_api_names(spec):
    """Tên API của một đặc tả (`spec_api_tokens`, không chỗ nêu)."""
    return [nm for nm, _a, _z in spec_api_tokens(spec)]


def test_api_scan(texts, g=None, registry=None):
    """Quét cột test của mọi hàng bước. Trả (lỗi, số đặc tả, số chỗ nêu tên, tên khác nhau, số đặc tả dùng accessor
    loại `Effect`, số đặc tả dùng loại `EffectEntry`)."""
    g = step_graph() if g is None else g
    registry = TEST_API if registry is None else registry
    fails, n_specs, n_names, seen, n_eff, n_entry = [], 0, 0, set(), 0, 0
    for s, (base, line) in sorted(step_rows(texts).items()):
        anc = ancestors(s, g)
        outside = {v for v, (a, p) in API_VARIANTS.items() if a is not None and p not in anc}
        for spec in test_specs(_row_cells(line)[2]):
            n_specs += 1
            names = spec_api_names(spec)
            n_names += len(names)
            seen.update(names)
            for nm in names:
                dlv, kind, _src = registry.get(nm, ("?", "?", ""))
                if kind == "?":
                    fails.append(f"{base}: hàng {s}, test …{spec[:70]}…: tên {nm} không có trong TEST_API (chưa biết "
                                 f"bước giao)")
                elif kind == "compile_fail" and ("compile_fail" not in spec or dlv in anc):
                    fails.append(f"{base}: hàng {s}: {nm} chỉ được nêu trong ca `compile_fail` trước bước giao {dlv}")
                elif kind != "compile_fail" and dlv is not None and dlv not in anc:
                    fails.append(f"{base}: hàng {s}, test …{spec[:70]}…: dùng {nm} giao ở {dlv}, không là tổ tiên "
                                 f"của {s}")
            eff = [nm for nm, (_d, kind, _x) in registry.items() if kind == "Effect" and _word_re(nm).search(spec)]
            n_eff += bool(eff)
            n_entry += any(_word_re(nm).search(spec) for nm, (_d, kind, _x) in registry.items()
                           if kind == "EffectEntry")
            bad = sorted(v for v in outside if any(_word_re(w).search(spec) for w in VARIANT_WORDS[v]))
            if eff and bad:
                fails.append(f"{base}: hàng {s}, test …{spec[:70]}…: dùng {eff} (chỉ phần tử `Effect`) mà kiểm "
                             f"{bad}, chưa vào `Effect` ở {s}: phải dùng `effect_entries()`/`with_effect_entries`")
    return fails, n_specs, n_names, seen, n_eff, n_entry


def check_test_api(texts, g=None, registry=None):
    """Luật tên API trong đặc tả test (review Codex r9). Rỗng = đạt."""
    return test_api_scan(texts, g, registry)[0]


def test_api_mutants(texts):
    """Đột biến tự động: (a) mỗi chỗ nêu tên API trong cột test của mỗi hàng đổi thành MỖI tên đăng ký giao muộn hơn
    (bước giao không là tổ tiên, không phải ca `compile_fail`); (b) mỗi đặc tả dùng accessor loại `EffectEntry` mà nêu
    biến thể chưa vào `Effect` đổi `effect_entries()` ⇒ `effects()`, `with_effect_entries` ⇒ `with_effects`. Trả (số đột
    biến, danh sách sống)."""
    g, total, survived = step_graph(), 0, []
    for s, (base, line) in sorted(step_rows(texts).items()):
        anc = ancestors(s, g)
        cell = _row_cells(line)[2]
        later = [x for x, (d, kind, _src) in TEST_API.items() if d is not None and d not in anc and kind != "compile_fail"]
        for spec in test_specs(cell):
            first = {}
            for nm, a, z in spec_api_tokens(spec):
                first.setdefault(nm, (a, z))
            for nm, (a, z) in sorted(first.items()):
                for x in later:
                    total += 1
                    mut = spec[:a] + x + spec[z:]
                    bad = line.replace(cell, cell.replace(spec, mut, 1), 1)
                    if not any(f"dùng {x} giao ở" in f for f in row_test_api_fails(s, base, bad, g)):
                        survived.append(f"tên API {s}: {nm} ⇒ {x}")
            outside = {v for v, (a, p) in API_VARIANTS.items() if a is not None and p not in anc}
            if any(_word_re(w).search(spec) for v in outside for w in VARIANT_WORDS[v]):
                for a, b in (("effect_entries()", "effects()"), ("with_effect_entries", "with_effects")):
                    if a in spec:
                        total += 1
                        bad = line.replace(cell, cell.replace(spec, spec.replace(a, b), 1), 1)
                        if not any("chỉ phần tử `Effect`" in f for f in row_test_api_fails(s, base, bad, g)):
                            survived.append(f"loại phần tử {s}: {a} ⇒ {b}")
    return total, survived


# Tên lạ chèn vào cột test: (khoảng mã, tên phải bị báo). Dạng đầu là phản ví dụ của review Codex r10.
UNKNOWN_API_FORMS = (("nonexistent_api(42)", "nonexistent_api(..)"), ("nonexistent_api()", "nonexistent_api()"),
                     ("layer.nonexistent_api(a, b)", "nonexistent_api(..)"),
                     ("is_finite(nonexistent_api(42))", "nonexistent_api(..)"),
                     ("nonexistent::api(42)", "nonexistent::api"), ("nonexistent_api::<f32>(42)", "nonexistent_api(..)"),
                     ("nonexistent_api!(42)", "nonexistent_api!(..)"))
# Biểu thức của bản fix9, giữ để chứng minh phản ví dụ r10 lọt qua nó (thêm nhóm cho cùng dạng kết quả với `TEST_API_RE`).
TEST_API_RE_FIX9 = re.compile(r"\b([A-Z]\w*::[A-Za-z_]\w*)|\b([A-Za-z_]\w*)\((\))")


def unknown_api_mutants(texts):
    """Đột biến (review Codex r10): (a) mỗi dạng của `UNKNOWN_API_FORMS` thêm vào cuối ô test của MỖI hàng bước; (b) bỏ
    đăng ký từng tên đang nêu. Mỗi cái phải bị báo tên lạ. Trả (số đột biến, danh sách sống)."""
    g, total, survived = step_graph(), 0, []
    for s, (base, line) in sorted(step_rows(texts).items()):
        cell = _row_cells(line)[2]
        for form, name in UNKNOWN_API_FORMS:
            total += 1
            bad = line.replace(f"| {cell} |", f"| {cell}, `{form}` |", 1)
            if not any(f"tên {name} không có trong TEST_API" in f for f in row_test_api_fails(s, base, bad, g)):
                survived.append(f"tên lạ {s}: {form}")
    for nm in sorted(test_api_scan(texts)[3]):
        total += 1
        reg = {k: v for k, v in TEST_API.items() if k != nm}
        if not any(f"tên {nm} không có trong TEST_API" in f for f in check_test_api(texts, registry=reg)):
            survived.append(f"bỏ đăng ký {nm}")
    return total, survived


def row_test_api_fails(step, base, line, g):
    """`check_test_api` trên một hàng (văn bản chỉ có hàng đó)."""
    path = BACKDROP_MD if base == os.path.basename(BACKDROP_MD) else GLASS_MD
    other = GLASS_MD if path == BACKDROP_MD else BACKDROP_MD
    return check_test_api({path: line + "\n", other: ""}, g)


def test_api_regressions(texts):
    """Ca hồi quy r9: đặc tả của `gl2`, `rf2` bản glassplan-fix8 (đọc `effects()`, dựng bằng `with_effects`). Trả (tên,
    văn bản, bước phải bị bắt); kiểm giao/dùng và tham chiếu tự trích của fix8 phải xanh trên cùng văn bản."""
    g = texts[GLASS_MD]
    pairs = (("gl2", "`with_effect_entries_normalizes_direct_fields` (lớp dựng bằng `with_effect_entries` qua `From`, "
                     "đọc lại bằng `effect_entries()`; gán thẳng `m[0]`, `m[4]`, `m[19]` = NaN, `+∞`, `−∞` lần lượt ⇒ "
                     "`effect_entries()` chứa `ColorMatrix::IDENTITY`;",
              "`with_effects_normalizes_direct_fields` (gán thẳng `m[0]`, `m[4]`, `m[19]` = NaN, `+∞`, `−∞` lần lượt "
              "⇒ `effects()` chứa `IDENTITY`;"),
             ("rf2", "`refraction_with_effect_entries_renormalizes` (gán thẳng từng đầu vào của bảng "
                     "`table:refraction_normalize`, gồm NaN, `−∞`, `+∞`, `f32::MAX`, vào từng trường rồi "
                     "`with_effect_entries` (qua `From`) ⇒ (i) **mọi** trường `f32` của phần tử `Refraction` trong "
                     "`effect_entries()` có `is_finite()`;",
              "`refraction_with_effects_renormalizes` (gán thẳng từng đầu vào của bảng `table:refraction_normalize`, "
              "gồm NaN, `−∞`, `+∞`, `f32::MAX`, vào từng trường rồi `with_effects` ⇒ (i) **mọi** trường `f32` của "
              "`Refraction` trong `effects()` có `is_finite()`;"))
    for step, new, old in pairs:
        assert g.count(new) == 1, f"đặc tả test của {step} đổi: sửa ca hồi quy r9"
        yield f"hồi quy r9: {step} đọc `effects()` (bản fix8)", dict(texts, **{GLASS_MD: g.replace(new, old)}), step


# Tên test duy nhất toàn kế hoạch (review Codex r9, nhỏ: `refraction_ctor_clamps` hai lần trong hàng `rf2` của bản
# fix8). Tên test là khoảng mã đầu của một đặc tả (sau nhãn ca như `X16 (d)`, `G-K2`). Mỗi tên đúng một đặc tả trên mọi
# hàng bước, trừ test mở rộng theo mốc có miễn có lý do (`TEST_NAME_SHARED`, vẫn tối đa một lần mỗi hàng).
TEST_HEAD_RE = re.compile(r"^(?:[A-ZĐ][\w\-]*(?: \([a-z]\))? )?`([a-z][a-z0-9_]*\*?)`")
TEST_NAME_SHARED = {DOCTEST_VIS: "doctest mở rộng theo mốc (3.1): `bk10` giao, `gl5` và `rf2` thêm ca"}


def test_heads(texts):
    """[(bước, tên test)] của mọi đặc tả có tên trong cột test của mọi hàng bước."""
    return [(s, mt.group(1)) for s, (_b, line) in sorted(step_rows(texts).items())
            for spec in test_specs(_row_cells(line)[2]) for mt in (TEST_HEAD_RE.match(spec),) if mt]


def check_test_names(texts, shared=None):
    """Luật tên test duy nhất (review Codex r9). Rỗng = đạt."""
    shared = TEST_NAME_SHARED if shared is None else shared
    fails, where = [], {}
    for s, name in test_heads(texts):
        where.setdefault(name, []).append(s)
    for name, steps in sorted(where.items()):
        if len(set(steps)) != len(steps):
            fails.append(f"tên test {name} lặp trong cùng hàng {sorted(steps)}")
        elif len(steps) > 1 and not shared.get(name, "").strip():
            fails.append(f"tên test {name} ở nhiều hàng {steps} mà không có miễn có lý do")
    fails += [f"miễn tên test {n} thừa hoặc không lý do" for n, why in shared.items()
              if len(where.get(n, ())) < 2 or not why.strip()]
    return fails


def test_name_mutants(texts):
    """Đột biến: mỗi tên test chép thêm một lần vào cuối ô test của chính hàng nó (lặp trong hàng), và vào hàng bước kế
    tiếp (lặp giữa hai hàng; trừ tên dùng chung). Trả (số đột biến, danh sách sống)."""
    rows = sorted(step_rows(texts).items())
    heads = test_heads(texts)
    total, survived = 0, []
    for i, (s, (base, line)) in enumerate(rows):
        nxt, (nbase, nline) = rows[(i + 1) % len(rows)]
        for name in [n for st, n in heads if st == s]:
            targets = [(s, base, line)] + ([(nxt, nbase, nline)] if name not in TEST_NAME_SHARED else [])
            for t, tbase, tline in targets:
                cell = _row_cells(tline)[2]
                bad = tline.replace(cell, cell + f", `{name}`", 1)
                path = BACKDROP_MD if tbase == "WP-BACKDROP.md" else GLASS_MD
                total += 1
                mutated = dict(texts, **{path: texts[path].replace(tline, bad, 1)})
                if not any(f"tên test {name} " in f for f in check_test_names(mutated)):
                    survived.append(f"tên test {name}: chép vào {t}")
    return total, survived


# ---------------------------------------------------------------------------------------------
# Lề khúc xạ pixel và miền của vùng thu (WP-GLASS B.2; review Codex r7, r8). `checked_target_size` (`gpu/target.rs:13`)
# chỉ đòi `scale` hữu hạn, dương và đích hợp lệ, nên `c = Δmax × scale` không bị chặn (scale `1e8`, `Δmax` 64 ⇒ 6,4 tỷ
# px). `c` và `⌈c⌉` tính trong `f64`; `m_c = ⌈c⌉` chỉ khi `⌈c⌉ ≤ PARAM_CLAMP_PX` (so TRƯỚC khi đổi kiểu và trước khi cộng
# vào hộp), ngược lại khúc xạ LÙI (bước 2 của thang H-K, `m_Δ = 0`; hàng `Refraction` của bảng lùi `0019`, "thiếu tài
# nguyên cho vùng thu mở rộng"). Lý do (review Codex r8): shader dịch mẫu tới `c` px, nên kẹp `m_c` dưới `c` rồi vẫn chạy
# (bản fix7) làm mẫu ra ngoài vùng thu; kiểm cạnh texture không cứu được vì ở `d = 8` cạnh `L1`/`L2` chỉ ~`A/8` (Δmax 64,
# scale 512, σ 256: 4.388 < 8.192). Bất biến: khúc xạ chạy ⇒ dịch chuyển lấy mẫu lớn nhất `c ≤ m_c ≤ PARAM_CLAMP_PX`.
PARAM_CLAMP_PX = 2 ** 14
I32_MIN, I32_MAX = -2 ** 31, 2 ** 31 - 1
MAX_TEXTURE_DIM = 8192  # `max_texture_dimension_2d` của `Limits::default()` (WP-BLUR 3.7)
# `Ŝ` của bảng lề: 256 × 256 sát góc phải dưới của đích 8.192 × 8.192 (toạ độ lớn nhất có thể; hai trục như nhau).
MARGIN_BOX, MARGIN_DST = (8192 - 256, 8192 - 256, 8192, 8192), (8192, 8192)


def _margin_domain(m, clamp):
    """`m` (= `⌈c⌉`, nguyên trong `f64`) nếu trong miền `[0, clamp]` của vùng thu; None ⇒ khúc xạ lùi."""
    return m if m <= clamp else None


def refraction_margin_px(dmax, scale, clamp=None):
    """`m_c` (px) = `⌈Δmax × scale⌉` (tích và `⌈⌉` trong `f64`) khi `≤ PARAM_CLAMP_PX`; None ⇒ khúc xạ lùi (bước 2).
    `scale` là `f32` hữu hạn dương và `Δmax ≤ MAX_OFFSET_DP`, nên tích hữu hạn trong `f64` (trong `f32` thì tràn `+∞`)."""
    clamp = PARAM_CLAMP_PX if clamp is None else clamp
    c = dmax * scale
    return _margin_domain(math.ceil(c), clamp) if c > 0 else 0


def target_edge(p):
    """Cạnh lớn nhất của target thật của đường (WP-BACKDROP 3.8 "Giới hạn cạnh texture theo bậc"): 3a, 3d ⇒ `A`
    (`X`/`Y`); 3b ⇒ `A/d` (`L1`/`L2`); 3c, tràn, cull ⇒ 0 (`B̂ ⊆ D`)."""
    if p["path"] == "3b":
        return max(p["level"])
    return max(p["A"]) if p["path"] in ("3a", "3d") else 0


def _edge_ok(p, lim):
    return target_edge(p) <= lim


def refraction_decision(box, dst, sigma_px, dmax, scale, lim=None, clamp=None):
    """Bước 1, 2 của thang H-K (WP-BACKDROP 3.8) cho lớp `[Backdrop σ, Refraction Δmax]` khi ngân sách đủ (chỉ miền của
    lề và giới hạn cạnh quyết định). Trả (bước, k, `m_c`, panel): "1" khúc xạ chạy; "2" khúc xạ lùi (`m_c` None khi vì
    miền); "3" mọi bậc của bước 1, 2 vượt cạnh (backdrop lùi đặc, F3)."""
    lim = MAX_TEXTURE_DIM if lim is None else lim
    mc = refraction_margin_px(dmax, scale, clamp)
    for step, m in (("1", mc), ("2", 0)):
        if m is None:
            continue
        for k in range(4):
            p = panel(box, dst, sigma_px, backdrop_level(sigma_px, k), m)
            if _edge_ok(p, lim):
                return step, k, mc, p
    return "3", None, mc, None


def margin_case(dmax, scale, sigma=0):
    """Một ca của bảng `table:refraction_margin` (`Ŝ` = `MARGIN_BOX`): (`c`, `m_c` hoặc None (lùi vì miền), `A` trục x
    của bước 1 hoặc None, rộng `A`, cạnh target của bước 1 ở bậc chạy hoặc `k = 3`, đường, `m_c` nếu không kiểm (đổi
    `as i32` bão hoà), `Ŝ.max + m_Δ` không kiểm hoặc None khi tràn `i32`). Đường lấy từ bước mà `refraction_decision`
    chọn thật, không suy từ `m_c` (review Codex r10: bản fix9 gán cứng "bước 2 (miền)" khi `m_c` None)."""
    c = dmax * scale
    step, k, mc, p = refraction_decision(MARGIN_BOX, MARGIN_DST, sigma, dmax, scale)
    path = {"1": f"{p['path'] if p else '—'}, k {k}", "2": "bước 2 (miền)" if mc is None else "bước 2 (cạnh)",
            "3": "bước 3"}[step]
    if mc is None:
        a, edge = None, None
    else:
        tried = p if step == "1" else panel(MARGIN_BOX, MARGIN_DST, sigma, backdrop_level(sigma, 3), mc)
        a, edge = tried["box_A"], target_edge(tried)
    naive = min(math.ceil(c), I32_MAX) if c > 0 else 0
    s = MARGIN_BOX[2] + m_delta(sigma, naive)
    return (c, mc, (a[0], a[2]) if a else None, a[2] - a[0] if a else None, edge, path, naive,
            (s if s <= I32_MAX else None))


MARGIN_CASES = (  # (ca, Δmax dp, scale, σ px)
    ("X17 (1)", 8.0, 2.0, 0), ("trần − 1", 16383 / 256, 256.0, 0), ("đúng trần", 64.0, 256.0, 0),
    ("trần + 0,5", 64.0, 256.0078125, 0),
    # Biên của phép cộng không kiểm: `Ŝ.max + m_Δ` đúng `i32::MAX` (σ 0: `m_Δ = m_c + 1`), rồi thêm 1 thì tràn.
    ("`Ŝ.max + m_Δ` = `i32::MAX`", (I32_MAX - 8192 - 1) / 2 ** 25, 2.0 ** 25, 0),
    ("`Ŝ.max + m_Δ` = `i32::MAX` + 1", (I32_MAX - 8192) / 2 ** 25, 2.0 ** 25, 0),
    ("`c` = `i32::MAX`", I32_MAX / 2 ** 25, 2.0 ** 25, 0), ("`c` = `i32::MAX` + 1", 64.0, 2.0 ** 25, 0),
    ("scale `1e8`", 64.0, 1e8, 0), ("scale `f32::MAX`", 64.0, F32_MAX, 0),
    # σ > 0 (review Codex r8): `d = 8` (σ 256) có `L1`/`L2` ~`A/8`, vừa giới hạn ở mọi lề trong miền.
    ("σ 256, đúng trần", 64.0, 256.0, 256), ("σ 256, trần + 0,5", 64.0, 256.0078125, 256),
    ("σ 256, scale 512 (r8)", 64.0, 512.0, 256), ("σ 8, đúng trần", 64.0, 256.0, 8),
)


def check_margin_rules():
    """Mọi toạ độ của `A` (và rộng) biểu diễn được bằng `i32` của hộp shader (`vec4<i32>`), `c ≤ m_c ≤ PARAM_CLAMP_PX`
    khi khúc xạ chạy, `m_c` không giảm theo `c`, miền đơn điệu (đã lùi vì miền thì `c` lớn hơn cũng lùi), và oracle độc
    lập của `check_refraction_reads` đạt ở mọi ca, kể cả ca lề vượt miền (review Codex r10). Rỗng = đạt."""
    fails, prev, out_of_domain = [], None, False
    for name, dmax, scale, sig in sorted(MARGIN_CASES, key=lambda x: x[1] * x[2]):
        c, mc, ax, w, _e, path, _n, _s = margin_case(dmax, scale, sig)
        dec = refraction_decision(MARGIN_BOX, MARGIN_DST, sig, dmax, scale)
        fails += refraction_read_oracle(MARGIN_BOX, MARGIN_DST, sig, dmax, scale, dec, MAX_TEXTURE_DIM, PARAM_CLAMP_PX)
        if mc is None:
            out_of_domain = True
            if path != "bước 2 (miền)":
                fails.append(f"lề khúc xạ ca {name}: ngoài miền mà đường {path}")
            continue
        if out_of_domain:
            fails.append(f"lề khúc xạ ca {name}: miền không đơn điệu theo c")
        if not all(I32_MIN <= v <= I32_MAX for v in (mc, m_delta(sig, mc), ax[0], ax[1], w)):
            fails.append(f"lề khúc xạ ca {name}: m_c {mc}, A {ax} không biểu diễn được bằng i32")
        if not c <= mc <= PARAM_CLAMP_PX:
            fails.append(f"lề khúc xạ ca {name}: m_c {mc} ngoài [c, PARAM_CLAMP_PX] (c {c})")
        if prev is not None and mc < prev:
            fails.append(f"lề khúc xạ ca {name}: m_c giảm khi c tăng")
        prev = mc
    return fails


def _dec_out_of_domain_step3(only=None):
    """Đột biến (review Codex r10): `m_c` None ⇒ bước 3 thay bước 2, ở mọi ca hoặc chỉ ở `only` = (σ, scale)."""
    def f(box, dst, sigma_px, dmax, scale, lim=None, clamp=None):
        dec = _ORIG["refraction_decision"](box, dst, sigma_px, dmax, scale, lim, clamp)
        return ("3", None, None, None) if dec[2] is None and only in (None, (sigma_px, scale)) else dec
    return f


# (tên, ca bị sửa (σ, scale) hoặc None = mọi ca, số ca lề phải đỏ hoặc None = mọi ca ngoài miền).
MARGIN_DOMAIN_MUTANTS = (
    ("ngoài miền ⇒ bước 3 thay bước 2, chỉ ca σ 256, scale 512 (review Codex r10)", (256, 512.0), 1),
    ("ngoài miền ⇒ bước 3 thay bước 2, mọi ca (review Codex r10)", None, None),
)


# Vét cạn phần khúc xạ (review Codex r8, lớp lỗi "giới hạn chỉ kiểm ở đường nghĩ tới", cùng họ PERF2): hằng NHỎ cấu hình
# được thay `PARAM_CLAMP_PX` (`clamp`) và giới hạn texture (`lim`) để mọi đường (3a, 3b ở `d` 2..8, 3c, 3d, lùi vì miền,
# lùi vì cạnh, cull) đều xảy ra trên lưới nhỏ; mỗi quyết định của `refraction_decision` được kiểm NGAY bằng oracle độc
# lập `refraction_read_oracle`. Thô: `Δ` thô trước trần (cả trên `MAX_OFFSET_DP`), σ (0 và dương, `d` 1..8), scale (lưới
# chung cộng biên `c` = clamp − 1, clamp, clamp + 0,5 cho mỗi `Δmax`), hộp `Ŝ` (góc, mép, giữa, tràn đích, cả đích,
# ngoài đích).
REFR_ENUM_CLAMPS = (24, 40)
REFR_ENUM_LIMS = (48, 96, 160)
REFR_ENUM_SIGMAS = (0, 0.2, 0.25, 3, 8.5, 16, 33, 40, 70)
REFR_ENUM_DMAX = (0, 0.3, 2.5, 8, 12.000000000000002, 63.75, 64, 64.5, 1000)
REFR_ENUM_SCALES = (0.25, 0.5, 1, 1.5, 3, 4)


def _shader_disp_cap(dmax_raw):
    """Trần `|Δ_c(p)|` (dp, sau tán sắc) mà shader áp mỗi pixel (QĐ-7, `MAX_REFRACTION_OFFSET_DP`)."""
    return min(dmax_raw, MAX_OFFSET_DP)


def _plan_dmax(dmax_raw):
    """`Δmax` (dp) mà kế hoạch dùng cho lề (QĐ-7, cùng trần)."""
    return min(dmax_raw, MAX_OFFSET_DP)


# Oracle của thang khúc xạ (review Codex r9; lớp lỗi lặp r8, r9: oracle thoát sớm, thiếu kiểm độc lập). Bản fix8
# (`_refraction_read_oracle_fix8`, giữ làm ca hồi quy) trả rỗng ngay khi quyết định không phải bước 1 sau khi chỉ hỏi
# "bước 1 có khả thi không", và trả rỗng khi dịch 0, nên chấp nhận bước 2 có target cạnh 75 > giới hạn 48, bước 3 khi
# bước 2 hợp lệ, và bước 1 dịch 0 có target vượt giới hạn. Thiết kế lại: `ladder_target` tính target thật từ hình học
# thô (không gọi `panel`, `align8`, `d_sigma`, `m_delta`); `ladder_valid` cho TRẠNG THÁI hợp lệ của MỖI (bước, bậc) theo
# thứ tự ưu tiên `LADDER_ORDER` (bước 1 `k` 0..3 ⇒ bước 2 `k` 0..3 ⇒ bước 3); oracle tính mọi trạng thái cho MỌI đầu
# vào (cả dịch 0, cả `Ŝ` rỗng), lấy bước hợp lệ đầu tiên làm quyết định mong đợi rồi so với quyết định của mô hình, rồi
# mới kiểm an toàn của panel đã chọn. Luật nguồn `oracle_source_fails` (AST): mỗi hàm của `ORACLE_FUNCS` có đúng một
# `return`, là câu cuối thân hàm.
LADDER_ORDER = tuple(("1", k) for k in range(4)) + tuple(("2", k) for k in range(4)) + (("3", None),)
ORACLE_FUNCS = ("ladder_target", "ladder_valid", "refraction_read_oracle")


def _o_floor8(v):
    return v // 8 * 8


def _o_ceil8(v):
    return -(-v // 8) * 8


def _o_dsig(sigma_px):
    """`d_σ` tính lại (bậc nhỏ nhất trong 1, 2, 4, 8 có σ ≤ 8d)."""
    d = 1
    while d < 8 and sigma_px > 8 * d:
        d *= 2
    return d


def ladder_target(box, dst, sigma_px, m, k):
    """Target thật của một bước chạy với lề `m` px (`⌈c⌉` hoặc 0) ở bậc `k`, tính lại từ hình học thô (không gọi
    `panel`, `align8`, `d_sigma`, `m_delta`): (hộp `A` hoặc None, `d` hoặc None, (cạnh x, cạnh y) texel, đường). Không
    target ngoài `B̂ ⊆ D` (`Ŝ` rỗng: "cull"; σ < 0,25 không lề: "3c") ⇒ (None, None, (0, 0), đường). σ < 0,25: lề
    `m + 1` (vết song tuyến), `d = 1`, target `X` cỡ `A` ("3d"); σ ≥ 0,25: lề `reach(σ) + m`, `d = min(8, d_σ · 2^k)`,
    target cỡ `A/d` (`X`/`Y` khi `d = 1`: "3a"; `L1`/`L2` khi `d > 1`: "3b")."""
    x0, y0, x1, y1 = max(box[0], 0), max(box[1], 0), min(box[2], dst[0]), min(box[3], dst[1])
    empty = x1 <= x0 or y1 <= y0
    none = empty or (sigma_px < 0.25 and m == 0)
    r = m + 1 if sigma_px < 0.25 else reach(sigma_px) + m
    d = 1 if sigma_px < 0.25 else min(8, _o_dsig(sigma_px) * 2 ** k)
    path = "cull" if empty else "3c" if none else "3d" if sigma_px < 0.25 else "3a" if d == 1 else "3b"
    a = None if none else (_o_floor8(x0 - r), _o_floor8(y0 - r), _o_ceil8(x1 + r), _o_ceil8(y1 + r))
    edges = (0, 0) if none else ((a[2] - a[0]) // d, (a[3] - a[1]) // d)
    return a, (None if none else d), edges, path


def ladder_valid(step, k, box, dst, sigma_px, need, lim, clamp):
    """Lý do (bước, bậc) của thang H-K (WP-BACKDROP 3.8) KHÔNG hợp lệ cho lớp `[Backdrop σ, Refraction]` khi ngân sách
    đủ; rỗng = hợp lệ. Bước 1: khúc xạ chạy với lề `need = ⌈c⌉` (miền `need ≤ clamp`, `A` trong `i32`, cạnh target ≤
    `lim`); bước 2: khúc xạ lùi, backdrop chạy với lề 0 (`A` trong `i32`, cạnh ≤ `lim`); bước 3: backdrop lùi đặc, luôn
    hợp lệ. Tính cho mọi đầu vào, không điều kiện theo dịch chuyển."""
    m = need if step == "1" else 0
    a, _d, edges, _path = ladder_target(box, dst, sigma_px, m, k or 0)
    edge, why = max(edges), []
    if step == "1" and need > clamp:
        why.append(f"⌈c⌉ {need} > clamp {clamp}")
    if step != "3" and a is not None and not all(I32_MIN <= v <= I32_MAX for v in a + (a[2] - a[0], a[3] - a[1])):
        why.append(f"A {a} ngoài i32")
    if step != "3" and edge > lim:
        why.append(f"cạnh {edge} > {lim}")
    return why


def refraction_read_oracle(box, dst, sigma_px, dmax_raw, scale, dec, lim, clamp):
    """Oracle ĐỘC LẬP từ hình học thô (không gọi `panel`, `align8`, `m_delta`, `refraction_margin_px`,
    `refraction_decision`): rỗng = đạt. Không `return` sớm (luật `oracle_source_fails`).
    (1) Thang: trạng thái hợp lệ của mọi (bước, bậc) theo `LADDER_ORDER` (`ladder_valid`), quyết định mong đợi là phần
    tử hợp lệ đầu tiên; quyết định của mô hình phải bằng nó (bước và `k`), kèm lý do bỏ mọi bước trước. (2) `m_c` = `⌈c⌉`
    khi `⌈c⌉ ≤ clamp`, ngược lại None. (3) Panel đã chọn (bước 1, 2): từng trường mà bước chạy dùng (`d`, đường, cạnh x và
    cạnh y của target thật, cỡ `A`; review Codex r10: bản fix9 tính `d`, cạnh rồi bỏ qua) và hộp `A` bằng giá trị của
    `ladder_target`, toạ độ trong `i32`, target chia hết cho `d` và cạnh ≤ `lim`; bước 3 không panel. (4) Khúc xạ
    chạy với dịch chuyển `D = trần(Δ thô) × scale > 0` ⇒ có vùng thu mở rộng và mọi texel shader có thể đọc nằm trong
    `A`: σ < 0,25 (3d) mẫu tại `p + Δ` (`p` tâm texel nguyên, `|Δ| ≤ D` mỗi trục), song tuyến chạm `⌊u⌋` và `⌊u⌋ + 1`;
    σ ≥ 0,25 điểm mẫu nới `reach(σ)` (tầm của chuỗi mờ ở bậc thô nhất, hợp đồng WP-BLUR; phần dư của `reach` phủ vết
    song tuyến, X17 (b))."""
    step, k, mc, p = dec
    tag = f"(Ŝ {box}, đích {dst}, σ {sigma_px}, Δ thô {dmax_raw}, scale {scale}, lim {lim}, clamp {clamp})"
    x0, y0, x1, y1 = max(box[0], 0), max(box[1], 0), min(box[2], dst[0]), min(box[3], dst[1])
    empty = x1 <= x0 or y1 <= y0
    disp = _shader_disp_cap(dmax_raw) * scale
    c = _plan_dmax(dmax_raw) * scale
    need = math.ceil(c) if c > 0 else 0
    status = {sk: ladder_valid(sk[0], sk[1], box, dst, sigma_px, need, lim, clamp) for sk in LADDER_ORDER}
    want = next(sk for sk in LADDER_ORDER if not status[sk])
    fails = []
    if (step, k) != want:
        why = "; ".join(f"{s}/{kk}: {', '.join(status[(s, kk)])}" for s, kk in LADDER_ORDER[:LADDER_ORDER.index(want)])
        fails.append(f"thang khúc xạ: mô hình chọn bước {step} k {k}, oracle chọn bước {want[0]} k {want[1]} (bỏ các "
                     f"bước trước vì: {why or '—'}) {tag}")
    if mc != (need if need <= clamp else None):
        fails.append(f"khúc xạ: m_c {mc} khác ⌈c⌉ {need} trong miền clamp {clamp} {tag}")
    if (step == "3") != (p is None):
        fails.append(f"khúc xạ: bước {step} mà panel {'không có' if p is None else 'có'} {tag}")
    if p is not None:
        oa, od, oe, opath = ladder_target(box, dst, sigma_px, need if step == "1" else 0, k or 0)
        pa, pe = p.get("box_A"), p.get("level") or p["A"] or (0, 0)  # target thật: `level` (3a, 3b), `A` (3d)
        for label, got, exp in (("d", p["d"], od), ("đường", p["path"], opath), ("cạnh target x", pe[0], oe[0]),
                                ("cạnh target y", pe[1], oe[1]),
                                ("cỡ A", p["A"], (oa[2] - oa[0], oa[3] - oa[1]) if oa is not None else None)):
            if got != exp:
                fails.append(f"khúc xạ: trường {label} của mô hình {got} khác oracle {exp} (bước {step}, k {k}) {tag}")
        if pa != oa:
            fails.append(f"khúc xạ: A của mô hình {pa} khác oracle {oa} (bước {step}, k {k}) {tag}")
        if pa is not None:
            pd, w, h = (1 if sigma_px < 0.25 else p["d"]), pa[2] - pa[0], pa[3] - pa[1]
            if mc is not None and step == "1" and mc > clamp or not all(I32_MIN <= v <= I32_MAX for v in pa + (w, h)):
                fails.append(f"khúc xạ: m_c {mc} ngoài miền clamp hoặc A {pa} ngoài i32 {tag}")
            if w % pd or h % pd or max(w, h) // pd > lim:
                fails.append(f"khúc xạ: target {w} × {h} / d {pd} vượt giới hạn {lim} (bước {step}, k {k}) {tag}")
    if step == "1" and disp > 0 and not empty:
        pa = p.get("box_A") if p is not None else None
        if pa is None:
            fails.append(f"khúc xạ chạy, dịch {disp} px mà đường {p and p['path']} không có vùng thu mở rộng {tag}")
        for lo, hi, amin, amax, ax in (((x0, x1, pa[0], pa[2], "x"), (y0, y1, pa[1], pa[3], "y")) if pa else ()):
            if sigma_px < 0.25:
                first, last = math.floor(lo - disp), math.floor(hi - 1 + disp) + 1
            else:
                first, last = lo - disp - reach(sigma_px), hi - 1 + disp + reach(sigma_px)
            if first < amin or last > amax - 1:
                fails.append(f"khúc xạ: trục {ax} đọc [{first}, {last}] ngoài A [{amin}, {amax - 1}] (dịch {disp} px, "
                             f"m_c {mc}, đường {p['path']}, k {k}) {tag}")
    return fails


def oracle_source_fails(src=None):
    """Luật nguồn của oracle khúc xạ (review Codex r9): mỗi hàm của `ORACLE_FUNCS` có đúng một `return`, là câu cuối
    của thân hàm (không `return` sớm, không `return` trong nhánh hay vòng lặp); oracle gọi `ladder_valid` trên
    `LADDER_ORDER`. Rỗng = đạt."""
    if src is None:
        with open(os.path.abspath(__file__), encoding="utf-8") as f:
            src = f.read()
    fns = {n.name: n for n in ast.parse(src).body if isinstance(n, ast.FunctionDef)}
    fails = []
    for name in ORACLE_FUNCS:
        fn = fns.get(name)
        rets = [n for n in ast.walk(fn) if isinstance(n, ast.Return)] if fn is not None else []
        if fn is None or len(rets) != 1 or fn.body[-1] is not rets[0]:
            fails.append(f"oracle {name}: {len(rets)} câu return, phải đúng một và là câu cuối (cấm return sớm)")
    names = {n.id for n in ast.walk(fns["refraction_read_oracle"]) if isinstance(n, ast.Name)} \
        if "refraction_read_oracle" in fns else set()
    fails += [f"oracle refraction_read_oracle không dùng {x}" for x in ("ladder_valid", "LADDER_ORDER") if x not in names]
    return fails


def duplicate_name_fails(src):
    """Luật nguồn (review Codex r10, nhỏ: `F32_MAX` định nghĩa hai lần, cái sau ghi đè im lặng cái trước): mỗi tên cấp
    mô-đun (hằng, kể cả trong bộ gán và có chú kiểu; hàm; lớp) chỉ được gán một lần. Rỗng = đạt."""
    lines = {}
    for node in ast.parse(src).body:
        if isinstance(node, (ast.FunctionDef, ast.ClassDef)):
            names = [node.name]
        elif isinstance(node, (ast.Assign, ast.AnnAssign, ast.AugAssign)):
            targets = node.targets if isinstance(node, ast.Assign) else [node.target]
            names = [n.id for t in targets for n in ast.walk(t)
                     if isinstance(n, ast.Name) and isinstance(n.ctx, ast.Store)]
        else:
            names = []
        for name in names:
            lines.setdefault(name, []).append(node.lineno)
    return [f"tên cấp mô-đun {name} gán {len(at)} lần (dòng {at})" for name, at in lines.items() if len(at) > 1]


def duplicate_name_mutants(src):
    """Đột biến nguồn của `duplicate_name_fails`: (tên, nguồn đột biến, tên phải bị bắt)."""
    yield "F32_MAX gán lần hai (bản fix9)", src + "\nF32_MAX = 3.4028234663852886e38\n", "F32_MAX"
    yield "I32_MAX gán lần hai trong bộ gán", src + "\n_X, I32_MAX = 0, 1\n", "I32_MAX"
    yield "hàm reach định nghĩa lần hai", src + "\ndef reach(s):\n    return 0\n", "reach"


def _mutate_fn(src, fname, old, new):
    """Nguồn mô-đun với `old` ⇒ `new` chỉ trong thân hàm `fname` (đúng một chỗ)."""
    node = next(n for n in ast.parse(src).body if isinstance(n, ast.FunctionDef) and n.name == fname)
    seg = ast.get_source_segment(src, node)
    assert src.count(seg) == 1 and seg.count(old) == 1, f"{fname} đổi: sửa đột biến nguồn"
    return src.replace(seg, seg.replace(old, new))


def oracle_source_mutants(src):
    """Đột biến nguồn của oracle (review Codex r9): (tên, nguồn đột biến). Mỗi cái phải làm `oracle_source_fails` đỏ."""
    anchor = "    c = _plan_dmax(dmax_raw) * scale\n"
    yield "oracle thoát sớm khi dịch 0 (`if disp == 0: return []`)", _mutate_fn(
        src, "refraction_read_oracle", anchor, anchor + "    if disp == 0:\n        return []\n")
    head = "    m = need if step == \"1\" else 0\n"
    yield "ladder_valid trả hợp lệ ngay cho bước 2 (bỏ kiểm cạnh bước 2)", _mutate_fn(
        src, "ladder_valid", head, "    if step == \"2\":\n        return []\n" + head)
    yield "oracle không đánh giá thang (mọi bước coi như hợp lệ)", _mutate_fn(
        src, "refraction_read_oracle", "ladder_valid(sk[0], sk[1], box, dst, sigma_px, need, lim, clamp)", "[]")


def oracle_from_source(src):
    """Hàm `refraction_read_oracle` dựng từ nguồn (đột biến): mọi hàm của `ORACLE_FUNCS` lấy từ `src`, các tên khác từ
    mô-đun."""
    ns = dict(globals())
    for node in ast.parse(src).body:
        if isinstance(node, ast.FunctionDef) and node.name in ORACLE_FUNCS:
            exec(compile(ast.get_source_segment(src, node), "<oracle đột biến>", "exec"), ns)
    return ns["refraction_read_oracle"]


# Ca hồi quy r9 (phản ví dụ của review Codex r9, tái hiện trong bộ nhớ): (tên, hộp, đích, σ, Δ thô, scale, lim, clamp,
# quyết định SAI dựng tay). Oracle phải đỏ; quyết định thật của mô hình phải xanh và bằng bước ghi ở tên.
def oracle_regressions():
    box, dst = (0, 0, 8, 8), (48, 24)
    yield ("r9 (a): bước 2 có target cạnh 75 > giới hạn 48 (σ 70, đúng: bước 3)", box, dst, 70, 8.0, 1.0, 48, 24,
           ("2", 3, 8, panel(box, dst, 70, 3, 0)), "3")
    yield ("r9 (a): bước 3 khi bước 2 hợp lệ (σ 0, ⌈c⌉ 64 > clamp 24; đúng: bước 2)", box, dst, 0, 64.0, 1.0, 48, 24,
           ("3", None, None, None), "2")
    yield ("r9 (b): khúc xạ dịch 0, σ 70, bước 1 với target cạnh 75 > giới hạn 48 (đúng: bước 3)", box, dst, 70, 0.0,
           1.0, 48, 24, ("1", 3, 0, panel(box, dst, 70, 3, 0)), "3")


# Đột biến theo TỪNG trường của panel đã chọn (review Codex r10): quyết định thật của mô hình ở một ca mỗi đường có target
# (3b, 3a, 3d), sửa đúng một trường; oracle phải đỏ ở chính trường đó. (đường, σ, Δ thô, lim, target thật chờ đợi); `Ŝ`
# (0, 0, 8, 8), đích 48 × 24, scale 1, clamp 24. Ca 3b là phản ví dụ r10: `(26, 26)` ⇒ `(49, 49)` với giới hạn 48.
ORACLE_FIELD_CASES = (("3b", 8, 0.0, 48, (26, 26)), ("3a", 3, 0.0, 96, (72, 72)), ("3d", 0, 8.0, 48, (40, 40)))
ORACLE_FIELD_PATHS = {"3b": "3a", "3a": "3b", "3d": "3c"}  # đường sai thay vào


def oracle_field_mutants():
    """(tên, đối số của oracle, quyết định thật, quyết định đột biến, trường phải bị bắt)."""
    box, dst, clamp = (0, 0, 8, 8), (48, 24), 24
    for path, sig, raw, lim, target in ORACLE_FIELD_CASES:
        good = refraction_decision(box, dst, sig, _plan_dmax(raw), 1.0, lim, clamp)
        p, key = good[3], "A" if path == "3d" else "level"
        assert p["path"] == path and p[key] == target, f"ca trường {path} đổi: {p}"
        x, y = target
        muts = [("d", {"d": p["d"] * 2}), ("đường", {"path": ORACLE_FIELD_PATHS[path]}),
                ("cạnh target x", {key: (x + 1, y)}), ("cạnh target y", {key: (x, y + 1)})]
        if key == "level":
            muts.append(("cỡ A", {"A": (p["A"][0] + 8, p["A"][1] + 8)}))
        if path == "3b":
            muts += [("cạnh target x", {key: (49, 49)}), ("cạnh target y", {key: (49, 49)})]
        for label, kw in muts:
            (f, v), = kw.items()
            yield (f"{path}, trường {label}: {p[f]} ⇒ {v}", (box, dst, sig, raw, 1.0), good,
                   good[:3] + (dict(p, **kw),), label, lim, clamp)


def _refraction_read_oracle_fix8(box, dst, sigma_px, dmax_raw, scale, dec, lim, clamp):
    """Oracle của bản glassplan-fix8 (giữ nguyên văn để làm ca hồi quy r9; KHÔNG dùng để kiểm)."""
    step, k, mc, p = dec
    tag = f"(Ŝ {box}, đích {dst}, σ {sigma_px}, Δ thô {dmax_raw}, scale {scale}, lim {lim}, clamp {clamp})"
    x0, y0, x1, y1 = max(box[0], 0), max(box[1], 0), min(box[2], dst[0]), min(box[3], dst[1])
    if x1 <= x0 or y1 <= y0:
        return [] if p is not None and p["path"] in ("cull", "tràn") else [f"khúc xạ: Ŝ rỗng mà quyết định {dec[:3]} {tag}"]
    disp = _shader_disp_cap(dmax_raw) * scale
    c = _plan_dmax(dmax_raw) * scale
    if step != "1":
        need = math.ceil(c) if c > 0 else 0
        if need <= clamp and any(target_edge(panel(box, dst, sigma_px, backdrop_level(sigma_px, kk), need)) <= lim
                                 for kk in range(4)):
            return [f"khúc xạ lùi thừa ở bước {step}: ⌈c⌉ {need} trong miền và có bậc vừa {tag}"]
        return []
    if disp == 0:
        return []
    if p["path"] not in ("3a", "3b", "3d"):
        return [f"khúc xạ chạy, dịch {disp} px mà đường {p['path']} không có vùng thu mở rộng {tag}"]
    fails = []
    a0, b0, a1, b1 = p["box_A"]
    if mc is None or mc > clamp or not all(I32_MIN <= v <= I32_MAX for v in (mc, a0, b0, a1, b1, a1 - a0, b1 - b0)):
        fails.append(f"khúc xạ: m_c {mc} ngoài miền clamp hoặc A {p['box_A']} ngoài i32 {tag}")
    d = 1 if sigma_px < 0.25 else p["d"]
    if (a1 - a0) % d or (b1 - b0) % d or max(a1 - a0, b1 - b0) // d > lim:
        fails.append(f"khúc xạ: target {a1 - a0} × {b1 - b0} / d {d} vượt giới hạn {lim} {tag}")
    for lo, hi, amin, amax, ax in ((x0, x1, a0, a1, "x"), (y0, y1, b0, b1, "y")):
        if sigma_px < 0.25:
            first, last = math.floor(lo - disp), math.floor(hi - 1 + disp) + 1
        else:
            first, last = lo - disp - reach(sigma_px), hi - 1 + disp + reach(sigma_px)
        if first < amin or last > amax - 1:
            fails.append(f"khúc xạ: trục {ax} đọc [{first}, {last}] ngoài A [{amin}, {amax - 1}] (dịch {disp} px, "
                         f"m_c {mc}, đường {p['path']}, k {k}) {tag}")
    return fails


def refr_enum_boxes(lim):
    """Đích `lim × lim/2` và các hộp `Ŝ` thô của lưới vét cạn."""
    w, h = lim, lim // 2
    return (w, h), ((0, 0, 8, 8), (w - 8, h - 8, w, h), (16, 8, 40, 24), (-5, -5, 13, 13), (0, 0, w, h),
                    (w + 3, 0, w + 9, 4))


def refr_enum_scales(clamp):
    """Lưới scale chung cộng biên của miền: `Δmax × scale` = clamp − 1, clamp, clamp + 0,5 với mỗi `Δmax > 0`."""
    dms = {_plan_dmax(x) for x in REFR_ENUM_DMAX if x > 0}
    return tuple(sorted(set(REFR_ENUM_SCALES) | {(clamp + e) / dm for dm in dms for e in (-1, 0, 0.5)}))


def check_refraction_reads(first=False):
    """Vét cạn lưới hằng nhỏ. Trả (lỗi, số trạng thái, số trạng thái khúc xạ chạy có dịch chuyển, đường đã gặp)."""
    fails, n, n_run, paths = [], 0, 0, set()
    for clamp in REFR_ENUM_CLAMPS:
        scales = refr_enum_scales(clamp)
        for lim in REFR_ENUM_LIMS:
            dst, boxes = refr_enum_boxes(lim)
            for box in boxes:
                for sig in REFR_ENUM_SIGMAS:
                    for raw in REFR_ENUM_DMAX:
                        for sc in scales:
                            n += 1
                            dec = refraction_decision(box, dst, sig, _plan_dmax(raw), sc, lim, clamp)
                            f = refraction_read_oracle(box, dst, sig, raw, sc, dec, lim, clamp)
                            run = dec[0] == "1" and raw * sc > 0
                            n_run += run
                            paths.add(f"{dec[0]}:{dec[3]['path'] if dec[3] else '—'}"
                                      + (":miền" if dec[2] is None else "")
                                      + (":dịch0" if dec[0] == "3" and raw * sc == 0 else ""))
                            if f:
                                fails += f
                                if first:
                                    return fails, n, n_run, paths
    return fails, n, n_run, paths


def _dec_step2_no_edge(box, dst, sigma_px, dmax, scale, lim=None, clamp=None):
    """Đột biến (review Codex r9): bước 1 như mô hình, bước 2 nhận bậc 0 không kiểm cạnh texture."""
    lim = MAX_TEXTURE_DIM if lim is None else lim
    mc = refraction_margin_px(dmax, scale, clamp)
    hit = [(k, p) for k in (range(4) if mc is not None else ())
           for p in (panel(box, dst, sigma_px, backdrop_level(sigma_px, k), mc),) if _edge_ok(p, lim)]
    return ("1", hit[0][0], mc, hit[0][1]) if hit else ("2", 0, mc, panel(box, dst, sigma_px, 0, 0))


def _dec_skip_step2(box, dst, sigma_px, dmax, scale, lim=None, clamp=None):
    """Đột biến (review Codex r9): bước 1 không vừa ⇒ bước 3 ngay (bỏ backdrop quá sớm, không thử bước 2)."""
    lim = MAX_TEXTURE_DIM if lim is None else lim
    mc = refraction_margin_px(dmax, scale, clamp)
    hit = [(k, p) for k in (range(4) if mc is not None else ())
           for p in (panel(box, dst, sigma_px, backdrop_level(sigma_px, k), mc),) if _edge_ok(p, lim)]
    return ("1", hit[0][0], mc, hit[0][1]) if hit else ("3", None, mc, None)


def _dec_zero_disp_no_edge(box, dst, sigma_px, dmax, scale, lim=None, clamp=None):
    """Đột biến (review Codex r9, phía mô hình của "oracle thoát sớm khi dịch 0"): `m_c = 0` ⇒ bước 1 bậc 0 không kiểm
    cạnh; còn lại như mô hình."""
    lim = MAX_TEXTURE_DIM if lim is None else lim
    mc = refraction_margin_px(dmax, scale, clamp)
    hit = [(s, k, p) for s, m in (("1", mc), ("2", 0)) for k in (range(4) if m is not None else ())
           for p in (panel(box, dst, sigma_px, backdrop_level(sigma_px, k), m),) if _edge_ok(p, lim)]
    return (("1", 0, 0, panel(box, dst, sigma_px, 0, 0)) if mc == 0 else
            (hit[0][0], hit[0][1], mc, hit[0][2]) if hit else ("3", None, mc, None))


# Đột biến của phần khúc xạ: (tên, vá, ca của `MARGIN_CASES` phải đỏ riêng hoặc None). Ba đột biến r9 đầu cũng chạy
# với oracle của bản fix8 (`_refraction_read_oracle_fix8`); `R9_FIX8_SEES` ghi oracle cũ có thấy từng đột biến không
# (đo trên home1: hai đột biến bỏ kiểm cạnh oracle cũ không thấy; "bỏ backdrop quá sớm" oracle cũ đã thấy).
REFRACT_R9_MUTANTS = (
    ("bỏ kiểm cạnh ở bước 2 (review Codex r9)", {"refraction_decision": _dec_step2_no_edge}, None),
    ("bỏ backdrop quá sớm: bước 1 không vừa ⇒ bước 3, không thử bước 2 (review Codex r9)",
     {"refraction_decision": _dec_skip_step2}, None),
    ("dịch 0 ⇒ bước 1 không kiểm cạnh (review Codex r9)", {"refraction_decision": _dec_zero_disp_no_edge}, None),
)
R9_FIX8_SEES = {name: name.startswith("bỏ backdrop quá sớm") for name, _, _ in REFRACT_R9_MUTANTS}
REFRACT_MUTANTS = REFRACT_R9_MUTANTS + (
    ("bỏ lùi: kẹp m_c ở PARAM_CLAMP_PX rồi vẫn chạy (bản fix7; review Codex r8)",
     {"_margin_domain": lambda m, cl: min(m, cl)}, "σ 256, scale 512 (r8)"),
    ("bỏ kẹp lề: m_c = ⌈c⌉ không kiểm miền", {"_margin_domain": lambda m, cl: m}, None),
    ("bỏ kẹp dịch chuyển: shader không kẹp Δ_c vào trần MAX_OFFSET_DP", {"_shader_disp_cap": lambda d: d}, None),
    ("bỏ kiểm giới hạn texture ở đường 3b", {"_edge_ok": lambda p, lim: p["path"] == "3b" or target_edge(p) <= lim},
     None),
    ("bỏ +1 song tuyến ở σ 0 (m_Δ = m_c)", {"m_delta": lambda s, m: m}, None),
    ("luôn lùi khúc xạ", {"refraction_margin_px": lambda *a, **kw: None}, None),
)


def refract_mutant_fails(patches, case):
    """Lỗi của vét cạn (dừng ở lỗi đầu) và, nếu có, của ca thật `case` dưới vá."""
    def run():
        f = check_refraction_reads(first=True)[0]
        if case is not None:
            name, dmax, scale, sig = next(x for x in MARGIN_CASES if x[0] == case)
            dec = refraction_decision(MARGIN_BOX, MARGIN_DST, sig, dmax, scale)
            g = refraction_read_oracle(MARGIN_BOX, MARGIN_DST, sig, dmax, scale, dec, MAX_TEXTURE_DIM, PARAM_CLAMP_PX)
            if not g:  # ca thật phải đỏ riêng: không đỏ ⇒ đột biến sống
                return []
            f = f + g
        return f
    return _run_patched(patches, run)


# ---------------------------------------------------------------------------------------------
# Bộ nhớ của danh sách hiệu ứng theo mốc (WP-BACKDROP 3.1, WP-GLASS R-G4; review Codex r7). CẬN TRÊN ước theo x86_64:
# payload của biến thể (B), enum = payload lớn nhất + 4 (thẻ, căn 4; không tính tối ưu niche), `Vec`/`Box<[_]>` 24 B,
# đầu `Arc` 16 B. Mỗi lớp có hiệu ứng: `Arc<EffectList>` = đầu `Arc` + `EffectList { entries, public }` (hai `Vec`) +
# `entries` × cỡ `EffectEntry` + `public` × cỡ `Effect`; `rf6` gộp về một danh sách `Effect`.
EFFECT_PAYLOAD = {"Blur": 4, "DropShadow": 8 + 4 + 16, "Backdrop": 5 * 4 + 16 + (4 + 16), "ColorMatrix": 20 * 4,
                  "Noise": 4 + 4, "Refraction": 5 * 4}
VEC_BYTES, ARC_HEADER_BYTES, ENUM_TAG_BYTES = 24, 16, 4
MAX_EFFECTS_PER_LAYER = 4  # WP-BLUR 3.1; `Backdrop`, `Refraction` không tính vào trần (`0019:478`)


def effect_ram_rows():
    """Mỗi mốc của `api_rows` (từ `bk2`, bỏ mốc không đổi biến thể): (bước, cỡ `Effect`, cỡ `EffectEntry` hoặc None,
    phần tử tối đa (`entries`, `public`), byte cấp phát mỗi lớp, trong đó byte của `public`)."""
    rows, last = [], None
    for step, pub, internal, _new, _src in api_rows():
        if step == "bl9" or (pub, internal) == last:
            continue
        last = (pub, internal)
        e = max(EFFECT_PAYLOAD[v] for v in pub) + ENUM_TAG_BYTES
        allv = set(pub) | set(internal)
        n = MAX_EFFECTS_PER_LAYER + sum(1 for v in ("Backdrop", "Refraction") if v in allv)
        if step == API_STEP_ORDER[-1]:  # gộp về một danh sách `Effect` (WP-BACKDROP 3.1)
            rows.append((step, e, None, (n, 0), ARC_HEADER_BYTES + VEC_BYTES + n * e, 0))
            continue
        ee = max([e] + [EFFECT_PAYLOAD[v] for v in internal]) + ENUM_TAG_BYTES
        n_pub = MAX_EFFECTS_PER_LAYER + sum(1 for v in ("Backdrop", "Refraction") if v in pub)
        rows.append((step, e, ee, (n, n_pub), ARC_HEADER_BYTES + 2 * VEC_BYTES + n * ee + n_pub * e, n_pub * e))
    return tuple(rows)


# ---------------------------------------------------------------------------------------------
# Thang H-K (WP-BACKDROP 3.8; review Codex r6): bậc của backdrop và bậc của `E*` theo bước.


def content_bytes(t, sigma_c, k):
    """Byte target của lớp có `E* = [Blur σ_c]` ở bậc `k` theo P-B của WP-BLUR 3.5 (rút gọn: `T` cho sẵn, chia hết cho 8,
    không lề): `C` cỡ `T`, cộng `X` cỡ `T` khi `d = 1`, hoặc `L1_d`, `L2_d` cỡ `T/d` khi `d > 1`. Trả (byte, `d`)."""
    w, h = t
    d = min(8, d_sigma(sigma_c) * 2 ** k)
    return 4 * w * h + (4 * w * h if d == 1 else 2 * 4 * (w // d) * (h // d)), d


def backdrop_level(sigma_b, k):
    """Bậc của backdrop khi bước của thang chạy `E*` ở bậc `k`: σ_b ≥ 0,25 ⇒ cùng `k` (một chiều hạ, như H-B của
    WP-BLUR); σ_b < 0,25 ⇒ 0 (đường 3c/3d không có bậc: không mờ thì không hạ mẫu, thu ở độ phân giải đầy đủ)."""
    return k if sigma_b >= 0.25 else 0


def _step1_levels(sigma_b, m_c):
    """Các `k` của bước 1 (và 2): luôn 0..3. Bản glassplan-fix5 chỉ xét `k = 0` khi σ_b = 0 có khúc xạ (đột biến)."""
    return range(4)


def hk_ladder(box, dst, sigma_b, m_c, t, sigma_c, budget):
    """Thang H-K của WP-BACKDROP 3.8 cho lớp `[Blur σ_c, Backdrop σ_b, Refraction (m_c > 0)]`, `kiểm` = byte target
    `<= budget` (bỏ byte uniform cho gọn; thứ tự thang không đổi). Trả (bước, k, byte, degraded, skipped)."""
    d_sb = d_sigma(sigma_b) if sigma_b >= 0.25 else None
    n_fx = 2 + (1 if m_c > 0 else 0)  # Blur, Backdrop, Refraction?

    def degr(kb, dc):
        return (int(math.log2(min(8, d_sb * 2 ** kb) // d_sb)) if d_sb else 0) + int(math.log2(dc // d_sigma(sigma_c)))

    steps = [("1", m_c, 0)] + ([("2", 0, 1)] if m_c > 0 else [])
    for name, mc, skipped in steps:
        for k in _step1_levels(sigma_b, mc):
            kb = backdrop_level(sigma_b, k)
            cb, dc = content_bytes(t, sigma_c, k)
            total = panel(box, dst, sigma_b, kb, mc)["total"] + cb
            if total <= budget:
                return name, k, total, degr(kb, dc), skipped
    for k in range(4):  # bước 3: backdrop (và khúc xạ) lùi đặc, H-B cho E*
        cb, dc = content_bytes(t, sigma_c, k)
        if cb <= budget:
            return "3", k, cb, int(math.log2(dc // d_sigma(sigma_c))), n_fx - 1
    if 4 * t[0] * t[1] <= budget:  # bước 3, m = 0: mọi bước của E* bỏ
        return "3", "—", 4 * t[0] * t[1], 0, n_fx
    return "4", "—", 0, 0, 1 + n_fx


# Cảnh của thang (review Codex r6): `Ŝ` 256 × 256 tại (64, 64), đích 512 × 512, `T` = `Ŝ`, `E* = [Blur 8 px]`.
HK_BOX, HK_DST, HK_T, HK_SIGMA_C = (64, 64, 320, 320), (512, 512), (256, 256), 8
# (σ_b px, `m_c`, ngân sách byte).
HK_CASES = ((0, 16, 1200000), (0, 16, 1100000), (0, 16, 910000), (0, 16, 800000), (0, 16, 540000), (0, 16, 300000),
            (0, 16, 200000), (24, 0, 800000))

MAX_BEVEL_DP = 1024.0  # `MAX_REFRACTION_BEVEL_DP` của WP-GLASS B.2 (review Codex r5)


def clamp_bevel(b):
    """Kẹp `bevel` NGAY KHI DỰNG (WP-GLASS B.2, review Codex r5): NaN/âm ⇒ 0; mọi giá trị khác (gồm +∞) kẹp vào
    [0, MAX_BEVEL_DP], cùng quy tắc `thickness`. Lúc vẽ kẹp tiếp vào [0, min(w, h)/2] (không thuộc mô hình)."""
    if b != b or b < 0:
        return 0.0
    return min(b, MAX_BEVEL_DP)


def normalize_refraction_field(name, v):
    """Hàm chuẩn hoá một trường `f32` của `Refraction` (hàm dựng và `with_effect_entries` gọi chung, WP-GLASS B.2)."""
    if name == "thickness":
        return clamp_thickness(v)
    if name == "bevel":
        return clamp_bevel(v)
    if name == "ior":
        return 1.0 if v != v else min(3.0, max(1.0, v))
    return 0.0 if v != v else min(1.0, max(0.0, v))  # dispersion, specular


REFRACTION_FIELDS = ("thickness", "ior", "bevel", "dispersion", "specular")
# Đầu vào của bảng chuẩn hoá (nhãn trong kế hoạch, giá trị `f32`).
REFRACTION_INPUTS = (("NaN", math.nan), ("`−∞`", -math.inf), ("−1", -1.0), ("0,5", 0.5), ("18", 18.0),
                     ("1.025", 1025.0), ("`1e6`", 1e6), ("`f32::MAX`", None), ("`+∞`", math.inf))

X17 = [  # (ca, thickness, ior, bevel, dispersion, scale, σ_b = 0?)
    ("1", 12, 1.5, 18, 0, 2, False), ("2", 12, 1.5, 18, 1, 2, False), ("3", 12, 1.5, 18, 0.5, 2, False),
    ("4", 60, 2, 18, 1, 1, False), ("5", 100, 3, 18, 0, 1, False), ("6", 12, 1.5, 0, 1, 2, False),
    ("7", 10, 1.33, 18, 0, 1.5, False), ("8", 12, 1.5, 18, 0, 2, True),
]
# Số minh hoạ của ADR `0019:725` cho cột "ADR" của bảng X17 (không tính; ca (7), (8) không có trong ADR).
X17_ADR = {"1": 16, "2": 24, "3": 20, "4": 64, "5": 64, "6": 0}

# ---------------------------------------------------------------------------------------------
# Tính mọi số.


# ---------------------------------------------------------------------------------------------
# Khoảng 8 bit của G-K2 (WP-BACKDROP 6.1, 6.2 (c)) có sai số giải mã sRGB. Bản `δ = 0` làm lại đúng `backdrop_ref`
# (Rust: `blurred`, `composite`, `Tone::apply_interval`, năm cảnh và bốn lọc của `backdrop_ref/tests.rs`).
# Số đo của `gpu::srgb_probe_tests` (Rust, chạy trong CI; #384), làm tròn lên. Mỗi adapter đã đo có một cặp `δ`, `ε_q`
# riêng (`SrgbErrors` của `backdrop_ref`). llvmpipe Mesa 25.2.8, LLVM 20.1.2:
INTERVAL_EPS_Q = 0.16  # chỗ làm tròn khi ghi target `*Srgb` không trộn; đo 0,1577 (alpha 0)
INTERVAL_EPS_Q_REF = 0.4  # `layer_ref::EPS_Q` (ghi có trộn); cổng của `backdrop_ref` dùng nó trước #384
# Sai số giải mã tính theo mã sRGB: texel mã `c` được đọc ra một giá trị trong `[decode(c − δ), decode(c + δ)]`. Đo đủ 256
# mã: từ −0,3424 (mã 30) tới +0,3206 (mã 96).
SRGB_DECODE_DELTA = 0.35
# WARP (D3D12, `Microsoft Basic Render Driver`), đo trong CI của PR #430: `δ` 0,00004; `ε_q` 0,34326 (alpha 0).
WARP_DECODE_DELTA = 0.001
WARP_EPS_Q = 0.35
# Độ lệch có dấu đo được của từng mã: mã `c` được đọc ra `decode(c + SRGB_DECODE_MEASURED[c])`. Chỉ dùng cho cột đề xuất
# của bảng (11.3), không phải cổng.
SRGB_DECODE_MEASURED = (
    0.0, 0.0254, 0.0508, 0.0762, 0.1016, 0.127, 0.1524, 0.1778, 0.2032, 0.2286, 0.254, 0.2385, 0.1712, 0.0596, -0.091, -0.2763,
    0.2673, 0.1519, 0.0537, -0.0293, -0.099, -0.157, -0.2048, -0.2436, -0.2745, -0.2986, -0.3166, -0.3294, -0.3376, -0.3417, -0.3424, -0.34,
    -0.335, -0.3278, -0.3185, -0.3076, -0.2953, -0.2818, -0.2673, -0.2519, -0.2359, -0.2193, -0.2023, -0.185, -0.1675, -0.1499, -0.1322, -0.1145,
    -0.097, -0.0795, -0.0622, -0.0452, -0.0284, -0.0118, 0.0044, 0.0202, 0.0358, 0.0509, 0.0657, 0.08, 0.094, 0.1075, 0.1206, 0.1332,
    0.1455, 0.1572, 0.1686, 0.1795, 0.1899, 0.2, 0.2095, 0.2187, 0.2274, 0.2357, 0.2435, 0.251, 0.258, 0.2646, 0.2708, 0.2766,
    0.282, 0.287, 0.2917, 0.2959, 0.2998, 0.3034, 0.3066, 0.3094, 0.3119, 0.3141, 0.316, 0.3175, 0.3187, 0.3196, 0.3202, 0.3206,
    0.3206, 0.3204, 0.3199, 0.3192, 0.3181, 0.3169, 0.3154, 0.3137, 0.3117, 0.3095, 0.3071, 0.3045, 0.3017, 0.2987, 0.2956, 0.2922,
    0.2887, 0.2849, 0.2811, 0.277, 0.2729, 0.2685, 0.2641, 0.2595, 0.2547, 0.2499, 0.2449, 0.2398, 0.2346, 0.2294, 0.224, 0.2185,
    0.2129, 0.2073, 0.2016, 0.1958, 0.1899, 0.184, 0.178, 0.172, 0.1659, 0.1598, 0.1537, 0.1475, 0.1413, 0.135, 0.1287, 0.1224,
    0.1161, 0.1098, 0.1035, 0.0972, 0.0909, 0.0846, 0.0783, 0.072, 0.0657, 0.0595, 0.0533, 0.0471, 0.0409, 0.0348, 0.0287, 0.0227,
    0.0166, 0.0107, 0.0048, -0.0011, -0.0069, -0.0126, -0.0183, -0.0239, -0.0294, -0.0349, -0.0403, -0.0456, -0.0508, -0.056, -0.061, -0.066,
    -0.0709, -0.0757, -0.0804, -0.085, -0.0895, -0.0939, -0.0982, -0.1024, -0.1065, -0.1104, -0.1143, -0.118, -0.1216, -0.1251, -0.1285, -0.1317,
    -0.1348, -0.1378, -0.1406, -0.1434, -0.146, -0.1484, -0.1507, -0.1529, -0.1549, -0.1568, -0.1585, -0.1601, -0.1615, -0.1628, -0.1639, -0.1649,
    -0.1657, -0.1663, -0.1668, -0.1672, -0.1673, -0.1673, -0.1672, -0.1668, -0.1663, -0.1656, -0.1648, -0.1638, -0.1626, -0.1612, -0.1596, -0.1579,
    -0.156, -0.1539, -0.1516, -0.1491, -0.1465, -0.1436, -0.1406, -0.1374, -0.1339, -0.1303, -0.1265, -0.1226, -0.1184, -0.114, -0.1094, -0.1046,
    -0.0996, -0.0944, -0.089, -0.0834, -0.0776, -0.0716, -0.0654, -0.059, -0.0523, -0.0455, -0.0385, -0.0312, -0.0237, -0.016, -0.0081, -0.0,
)
# Sai số một lần ghi `Rgba16Float` (kể cả 0,02 ulp mỗi phía cho tổng `f32` của shader), `(dưới, trên)` theo `2^-10` của giá
# trị, như `HalfErrors` của `backdrop_ref`. cả hai cắt về 0 (đo).
HALF_LLVMPIPE = (1.02, 0.02)
HALF_WARP = (1.02, 0.02)
INTERVAL_LIMIT = 24  # ngưỡng bề rộng của 6.1; không nới
INTERVAL_DST = (0, 0, 128, 96)
INTERVAL_MIDDLE = (40, 28, 88, 68)
INTERVAL_SIGMAS = (0.0, 4.0, 12.0, 24.0, 48.0, 128.0)
INTERVAL_TONES = (  # (tên, saturation, brightness, tint premultiplied tuyến tính)
    ("không đổi", 1.0, 1.0, 0.0), ("`s` 1,8", 1.8, 1.0, 0.0), ("`b` 0,6, tint 0,12", 1.0, 0.6, 0.12),
    ("`s` 1,8, `b` 0,6, tint 0,12", 1.8, 0.6, 0.12))


def _checker(x, y):
    return (0, 0, 0, 255) if (x // 16 + y // 16) % 2 == 0 else (255, 255, 255, 255)


# tên: (`G_P`, `T_P`, mã tại pixel khung, `Ŝ`)
INTERVAL_SCENES = {
    "a: bàn cờ": (INTERVAL_DST, INTERVAL_DST, _checker, INTERVAL_MIDDLE),
    "b: gradient tối": (INTERVAL_DST, INTERVAL_DST, lambda x, y: (x // 6, y // 6, (x + y) // 9, 255), INTERVAL_MIDDLE),
    "c: sát mép đích": (INTERVAL_DST, INTERVAL_DST, lambda x, y: (_checker(x, y)[0], (2 * x) % 256, 96, 255),
                        (96, 60, 128, 96)),
    "d: nền trong suốt một phần": (INTERVAL_DST, INTERVAL_DST, lambda x, y: (
        (0, 0, 0, 128) if x < 60 else (0, 0, 0, 0) if x < 80 else (200, 60, 20, 255)), INTERVAL_MIDDLE),
    "e: gốc lớp có nội dung lệch": ((8, 4, 120, 92), (24, 20, 72, 60),
                                    lambda x, y: (250, (3 * (x - 24)) % 256, 40, 255), INTERVAL_MIDDLE),
    "f: dải hẹp": (INTERVAL_DST, INTERVAL_DST, lambda x, y: (160 + x // 8, 176 + y // 8, 192, 255), INTERVAL_MIDDLE),
}


def _encode255(v):
    v = min(1.0, max(0.0, v))
    return 255 * (12.92 * v if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055)


def _round_options(v, eps):
    """`layer_ref::round_options`: hai mã kề khi phần lẻ cách 0,5 ít hơn `eps`, ngược lại mã làm tròn đúng."""
    fl = math.floor(v)
    if abs(v - fl - 0.5) < eps:
        lo = min(255, max(0, fl))
        return lo, min(255, lo + 1)
    r = min(255, max(0, math.floor(v + 0.5)))
    return r, r


def _decode_tables(delta):
    """(cận dưới, cận trên) của giá trị tuyến tính đọc từ mỗi mã màu. `delta` là bộ 256 độ lệch có dấu (bảng đo)
    thì hai cận trùng nhau."""
    if isinstance(delta, tuple):
        table = [srgb_decode(min(255.0, max(0.0, c + e))) for c, e in enumerate(delta)]
        return table, table
    return tuple([srgb_decode(min(255.0, max(0.0, c + sign * delta))) for c in range(256)] for sign in (-1, 1))


def _interval_blur(root, shape, sigma, decode, eps, half):
    """`backdrop_ref::blurred` ở bậc đầy đủ: trả `[cận][kênh][hàng][cột]` trên `Ŝ`. `half` là `None` (target mờ 8 bit): mỗi
    lần ghi là một lần làm tròn hai phía, mỗi lần đọc lại là một lần giải mã hai cận. Ngược lại target mờ là
    `Rgba16Float`, mỗi lần ghi nới hai cận theo `half`."""
    region, target, at, _shape = root
    sx0, sy0, sx1, sy1 = shape
    d = 1 if sigma < 0.25 else d_sigma(sigma)
    r = reach(sigma)
    ax0, ay0, ax1, ay1 = shape if sigma < 0.25 else align8(shape, r)
    xs = [min(max(x, region[0]), region[2] - 1) for x in range(ax0, ax1)]
    ys = [min(max(y, region[1]), region[3] - 1) for y in range(ay0, ay1)]
    codes = {}
    for y in set(ys):
        for x in set(xs):
            inside = target[0] <= x < target[2] and target[1] <= y < target[3]
            codes[x, y] = at(x, y) if inside else (0, 0, 0, 0)

    def load(side, c, code):
        return code / 255 if c == 3 else decode[side][code]

    def write(side, c, v):
        if half is not None:
            slack = v * half[side] / 1024 + 2.0 ** -24
            return v + slack if side else max(0.0, v - slack)
        code = 255 * min(1.0, max(0.0, v)) if c == 3 else _encode255(v)
        return load(side, c, _round_options(code, eps)[side])

    out = []
    for side in (0, 1):
        channels = []
        for c in range(4):
            rows = {y: [load(side, c, codes[x, y][c]) for x in xs] for y in set(ys)}
            img = [rows[y] for y in ys]
            if sigma < 0.25:
                channels.append(img)
                continue
            if d > 1:
                short = {y: [sum(rows[y][i:i + d]) / d for i in range(0, len(xs), d)] for y in rows}
                img = [[write(side, c, sum(col) / d) for col in zip(*(short[y] for y in ys[j:j + d]))]
                       for j in range(0, len(ys), d)]
            radius = math.ceil(4 * sigma / d)
            w = [math.exp(-(j * j) / (2 * (sigma / d) ** 2)) for j in range(-radius, radius + 1)]
            total = sum(w)
            w = [v / total for v in w]

            def taps(lo, hi):
                """Texel mức `d` mà phép phóng song tuyến đọc cho pixel `lo..hi` (tính từ gốc vùng thu)."""
                points = []
                for p in range(lo, hi):
                    u = (p + 0.5) / d - 0.5
                    i = math.floor(u)
                    points.append((i, u - i))
                return points

            tx, ty = taps(sx0 - ax0, sx1 - ax0), taps(sy0 - ay0, sy1 - ay0)
            need_x = range(tx[0][0], tx[-1][0] + 2)
            need_y = range(ty[0][0], ty[-1][0] + 2)

            def conv(line, i):
                a, z = max(0, i - radius), min(len(line), i + radius + 1)
                return sum(map(operator.mul, w[a - i + radius:z - i + radius], line[a:z]))

            flat = {}
            h = []
            for row in img:
                key = tuple(row)
                if key not in flat:
                    flat[key] = [write(side, c, conv(row, i)) for i in need_x]
                h.append(flat[key])
            cols = list(zip(*h))
            v = [[write(side, c, conv(col, j)) for col in cols] for j in need_y]
            bx, by = need_x.start, need_y.start
            wide = [[(1 - t) * row[i - bx] + t * row[i - bx + 1] for i, t in tx] for row in v]
            channels.append([[(1 - t) * a + t * b for a, b in zip(wide[j - by], wide[j - by + 1])] for j, t in ty])
        out.append(channels)
    return out


def _tone_interval(lo, hi, sat, bright, tint):
    """`Tone::apply_interval`: số học khoảng của lọc màu rồi `tint`."""
    matrix = [[bright * k for k in row] for row in saturate_rows(sat)]
    straight = [(lo[c] / hi[3] if hi[3] > 0 else 0.0, hi[c] / lo[3] if lo[3] > 0 else 1e12) for c in range(3)]
    ends = []
    for row in matrix:
        least = sum(min(k * a, k * b) for k, (a, b) in zip(row, straight))
        most = sum(max(k * a, k * b) for k, (a, b) in zip(row, straight))
        ends.append((min(1.0, max(0.0, least)) * lo[3], min(1.0, max(0.0, most)) * hi[3]))
    tint = (tint,) * 4
    return (over(tint, tuple(e[0] for e in ends) + (lo[3],)), over(tint, tuple(e[1] for e in ends) + (hi[3],)))


@functools.lru_cache(maxsize=None)
def interval_case(name, sigma, delta, eps, half=None):
    """Một cảnh ở một σ: với mỗi lọc, (bề rộng lớn nhất theo mã, số pixel-kênh rộng hơn `INTERVAL_LIMIT`)."""
    root = INTERVAL_SCENES[name]
    region, target, at, shape = root
    decode = _decode_tables(delta)
    n0 = _interval_blur(root, shape, sigma, decode, eps, half)
    x0, y0, x1, y1 = shape
    hx, hy = (x1 - x0) / 2, (y1 - y0) / 2
    out = []
    for _tone, sat, bright, tint in INTERVAL_TONES:
        most, over_limit = 0, 0
        for y in range(y0, y1):
            for x in range(x0, x1):
                qx = abs(x + 0.5 - (x0 + hx)) - hx + 8
                qy = abs(y + 0.5 - (y0 + hy)) - hy + 8
                dist = -(math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - 8)
                m = min(1.0, max(0.0, dist + 0.5))
                inside = target[0] <= x < target[2] and target[1] <= y < target[3]
                code = at(x, y) if inside else (0, 0, 0, 0)
                content = (0.3, 0.05, 0.0, 0.5) if x < x0 + 12 and y < y0 + 20 else (0.0,) * 4
                pick = [tuple(n0[s][c][y - y0][x - x0] for c in range(4)) for s in (0, 1)]
                n = _tone_interval(pick[0], pick[1], sat, bright, tint)
                ends = []
                for s in (0, 1):
                    b = tuple(decode[s][v] for v in code[:3]) + (code[3] / 255,)
                    v = compose(b, n[s], content, m, 0.75)
                    ends.append([_round_options(255 * min(1.0, max(0.0, v[c])) if c == 3 else _encode255(v[c]),
                                                eps)[s] for c in range(4)])
                for lo, hi in zip(*ends):
                    most = max(most, hi - lo)
                    over_limit += hi - lo > INTERVAL_LIMIT
        out.append((most, over_limit))
    return tuple(out)


def interval_rows():
    """Mỗi cảnh: (tên, rộng nhất trước khi đo (`δ` = 0, `INTERVAL_EPS_Q_REF`), với bảng giải mã đo từng mã, rồi cho cặp
    của llvmpipe và cặp của WARP: rộng nhất, σ, lọc của ca đó và số pixel-kênh vượt ngưỡng)."""
    rows = []
    for name in INTERVAL_SCENES:
        ref, table = (max(w for s in INTERVAL_SIGMAS for w, _n in interval_case(name, s, d, e))
                      for d, e in ((0.0, INTERVAL_EPS_Q_REF), (SRGB_DECODE_MEASURED, INTERVAL_EPS_Q)))
        row = (name, ref, table)
        for delta, eps in ((SRGB_DECODE_DELTA, INTERVAL_EPS_Q), (WARP_DECODE_DELTA, WARP_EPS_Q)):
            cases = [(w, n, s, t) for s in INTERVAL_SIGMAS
                     for (w, n), (t, *_rest) in zip(interval_case(name, s, delta, eps), INTERVAL_TONES)]
            worst = max(cases, key=lambda c: c[0])
            row += (worst[0], int(worst[2]), worst[3], sum(c[1] for c in cases))
        rows.append(row)
    return tuple(rows)


def interval_half_rows():
    """Cổng của `bk6`: như bốn số cuối của `interval_rows` nhưng target mờ là `Rgba16Float` (cặp của llvmpipe rồi WARP)."""
    rows = []
    for name in INTERVAL_SCENES:
        row = (name,)
        for pair in ((SRGB_DECODE_DELTA, INTERVAL_EPS_Q, HALF_LLVMPIPE), (WARP_DECODE_DELTA, WARP_EPS_Q, HALF_WARP)):
            cases = [(w, n, s, t) for s in INTERVAL_SIGMAS
                     for (w, n), (t, *_rest) in zip(interval_case(name, s, *pair), INTERVAL_TONES)]
            worst = max(cases, key=lambda c: c[0])
            row += (worst[0], int(worst[2]), worst[3], sum(c[1] for c in cases))
        rows.append(row)
    return tuple(rows)


def interval_half_table(r):
    """Bề rộng khoảng của cổng G-K2 khi target mờ là `Rgba16Float` (WP-BACKDROP 6.1, khoá `interval_half_rows`)."""
    return md_table(["Cảnh", "cổng llvmpipe (mã)", "σ px (llvmpipe)", "lọc (llvmpipe)",
                     "pixel-kênh rộng hơn 24 mã (llvmpipe)", "cổng WARP (mã)", "σ px (WARP)", "lọc (WARP)",
                     "pixel-kênh rộng hơn 24 mã (WARP)"],
                    [[n, str(c), str(s), t, vi_int(k), str(c2), str(s2), t2, vi_int(k2)]
                     for n, c, s, t, k, c2, s2, t2, k2 in r["interval_half_rows"]])


def interval_table(r):
    """Bề rộng khoảng khi mọi target mờ là 8 bit, cách vẽ đã bỏ (WP-BACKDROP 6.1, khoá `interval_rows`)."""
    return md_table(["Cảnh", "trước khi đo (#384): `δ` = 0, `ε_q` = 0,4 (mã)",
                     "đã bác: bảng giải mã từng mã, `ε_q` = 0,16 (mã)",
                     "llvmpipe: `δ` = 0,35, `ε_q` = 0,16 (mã)", "σ px (llvmpipe)", "lọc (llvmpipe)",
                     "pixel-kênh rộng hơn 24 mã (llvmpipe)",
                     "WARP: `δ` = 0,001, `ε_q` = 0,35 (mã)", "σ px (WARP)", "lọc (WARP)",
                     "pixel-kênh rộng hơn 24 mã (WARP)"],
                    [[n, str(a), str(b), str(c), str(s), t, vi_int(k), str(c2), str(s2), t2, vi_int(k2)]
                     for n, a, b, c, s, t, k, c2, s2, t2, k2 in r["interval_rows"]])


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
    # Số trước khi target mờ thành `Rgba16Float`: chỉ để kiểm câu trích nguyên văn của Q-K10.
    old = out["sbd4_1080_k0_bhat_sum"] + out["sbd4_1080_k0_lvl_sum"] * 4 // BLUR_BPP
    put("sbd4_1080_k0_total_8bit", old)
    put("sbd4_1080_mib_8bit", round(old / 2 ** 20, 2))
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
    # I-K17 (b) (review Codex r5): dải tràn `S = o·C'` blend src-over trên từng mẫu của nền `bg` rồi resolve, so blend lên
    # nền đã resolve: bằng nhau (phép blend tuyến tính theo nền), nên oracle là "ảnh không lớp đã resolve + phần tràn".
    sp = (0.4, 0.4, 0.4, 0.5)
    spill_samples = [over(sp, (v, v, v, 1.0)) for v in bg]
    resolved = tuple(sum(px[i] for px in spill_samples) / 4 for i in range(4))
    on_resolved = over(sp, (b_res, b_res, b_res, 1.0))
    put("msaa_spill_case", (tuple(round(x, 6) for x in resolved), tuple(round(x, 6) for x in on_resolved),
                            all(abs(a - b) < 1e-12 for a, b in zip(resolved, on_resolved))))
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
    put("ladder_uniform", (3 + 1) * ru(ALIGN, layout("EffectParamsBackdrop")[1]))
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
    for name, struct in (("effect_params", "EffectParams"), ("effect_params_backdrop", "EffectParamsBackdrop"),
                         ("backdrop_params", "BackdropParams"), ("backdrop_params_glass", "BackdropParamsGlass"),
                         ("compose_params", "ComposeParams"), ("single_filter_params", "SingleFilterParams")):
        raw, sz = layout(struct)
        put(name, (raw, sz, ru(ALIGN, sz)))
    put("ub_slot_stride", ru(ALIGN, layout("EffectParamsBackdrop")[1]))
    put("filter_tail", layout("FilterTail"))
    # K-4 (review Codex r5): `Ŝ = ∅` chỉ bỏ phần thu backdrop; cull khi biên nội dung sau hiệu ứng cắt theo đích cũng rỗng.
    put("cull_cases", tuple((name,) + tuple(panel(box, dst, sig, 0, m, content)[k] for k in CULL_KEYS)
                            for name, box, dst, sig, m, content in CULL_CASES))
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
    # `then` (Q-G12, QC của chủ dự án): mỗi ca (giá trị f64 trung gian, kết quả sau kẹp và ép f32, f32 trung gian thô,
    # f32 trung gian sau chuẩn hoá, mọi phần tử hữu hạn, bit f32 của kết quả, bit f32 khi chuẩn hoá dấu TRƯỚC ép như bản
    # glassplan-fix5); ghi `repr`, bit dạng hex 8 chữ số.
    rows = []
    for _n, a, b, (i, k), _da, _db in CM_THEN_CASES:
        raw64 = cm_then_raw(a, b)[5 * i + k]
        res = cm_then(a, b)
        sign_first = [f32r(v) for v in _then_clamp(cm_then_raw(a, b))][5 * i + k]
        old = globals()["_cm_arith"]
        globals()["_cm_arith"] = f32r
        try:
            raw32 = cm_then_raw(a, b)[5 * i + k]
            fin32 = [f32r(v) for v in normalize_color_matrix(cm_then_raw(a, b))][5 * i + k]
        finally:
            globals()["_cm_arith"] = old
        rows.append((repr(raw64), repr(res[5 * i + k]), repr(raw32), repr(fin32), all(math.isfinite(v) for v in res),
                     f"{_f32_bits([res[5 * i + k]])[0]:08X}", f"{_f32_bits([sign_first])[0]:08X}"))
    put("cm_then_cases", tuple(rows))
    mats = cm_then_identity_matrices()
    ok = all(_f32_bits(cm_then(CM_IDENTITY, m)) == _f32_bits(normalize_color_matrix(m))
             == _f32_bits(cm_then(m, CM_IDENTITY)) for m in mats)
    put("cm_then_identity_bitwise", (len(mats), ok))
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
        m_ = m_delta(0.0 if sigma0 else 1.0, math.ceil(cc))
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
    # Chuẩn hoá `Refraction` (B.2, review Codex r5): giá trị lưu trong `effect_entries()` của mỗi trường với mỗi đầu vào; kỳ
    # vọng độc lập của `refraction_ctor_clamps`, `refraction_with_effect_entries_renormalizes`.
    vals = tuple(tuple(normalize_refraction_field(f, F32_MAX if v is None else v) for _l, v in REFRACTION_INPUTS)
                 for f in REFRACTION_FIELDS)
    put("refraction_normalize", tuple((f,) + row for f, row in zip(REFRACTION_FIELDS, vals)))
    put("refraction_normalized_finite", all(math.isfinite(v) for row in vals for v in row))
    # Thang H-K (3.8, review Codex r6): byte theo (bước, k) của cảnh σ_b = 0 có khúc xạ, và kết cục của từng ca; cột
    # "bản fix5" chạy lại với bước 1 chỉ `k = 0` khi σ_b = 0 có khúc xạ.
    rows = []
    for name, sb, mc in (("1 (3d)", 0, 16), ("2 (3c)", 0, 0), ("1 (σ_b 24 px)", 24, 0)):
        rows.append((name,) + tuple(panel(HK_BOX, HK_DST, sb, backdrop_level(sb, k), mc)["total"]
                                    + content_bytes(HK_T, HK_SIGMA_C, k)[0] for k in range(4)))
    rows.append(("3 (lùi đặc)",) + tuple(content_bytes(HK_T, HK_SIGMA_C, k)[0] for k in range(4)))
    put("hk_bytes", tuple(rows))
    old = globals()["_step1_levels"]
    cases = []
    for sb, mc, budget in HK_CASES:
        new = hk_ladder(HK_BOX, HK_DST, sb, mc, HK_T, HK_SIGMA_C, budget)
        globals()["_step1_levels"] = lambda s, m: [0] if s < 0.25 and m > 0 else range(4)
        try:
            fix5 = hk_ladder(HK_BOX, HK_DST, sb, mc, HK_T, HK_SIGMA_C, budget)
        finally:
            globals()["_step1_levels"] = old
        cases.append((sb, mc, budget) + new + (fix5[:2],))
    put("hk_cases", tuple(cases))
    put("api_milestones", api_rows())
    put("refraction_margin_cases", tuple((name,) + margin_case(d, s, sig) for name, d, s, sig in MARGIN_CASES))
    put("effect_ram_rows", effect_ram_rows())
    put("interval_exact_decode_c", tuple(max(w for w, _n in interval_case("c: sát mép đích", s, 0.0, INTERVAL_EPS_Q_REF)[1:2])
                                         for s in (4.0, 12.0)))
    put("interval_rows", interval_rows())
    put("interval_half_rows", interval_half_rows())
    return out


# ---------------------------------------------------------------------------------------------
# Số ghim (kế hoạch trích các số này; đổi một số ở đây phải sửa kế hoạch cùng commit).

PINNED = {
    # Cảnh (c), lọc bão hoà 1,8, giải mã chính xác: phải tái hiện số mà `backdrop_ref` (Rust) đo (11.3).
    "interval_exact_decode_c": (23, 30),
    "interval_rows": (
        ("a: bàn cờ", 6, 5, 10, 24, "`s` 1,8", 0, 6, 4, "`s` 1,8", 0),
        ("b: gradient tối", 6, 3, 12, 12, "`s` 1,8", 0, 5, 48, "`s` 1,8", 0),
        ("c: sát mép đích", 30, 22, 53, 12, "`s` 1,8", 54, 29, 12, "`s` 1,8", 1),
        ("d: nền trong suốt một phần", 13, 9, 12, 4, "`s` 1,8", 0, 13, 4, "`s` 1,8", 0),
        ("e: gốc lớp có nội dung lệch", 20, 12, 19, 12, "`s` 1,8", 0, 20, 4, "không đổi", 0),
        ("f: dải hẹp", 3, 3, 12, 12, "`s` 1,8", 0, 3, 4, "`s` 1,8", 0),
    ),
    "interval_half_rows": (
        ("a: bàn cờ", 3, 12, "`s` 1,8", 0, 3, 12, "`s` 1,8", 0),
        ("b: gradient tối", 2, 0, "không đổi", 0, 1, 0, "không đổi", 0),
        ("c: sát mép đích", 24, 12, "`s` 1,8", 0, 14, 12, "`s` 1,8", 0),
        ("d: nền trong suốt một phần", 2, 0, "không đổi", 0, 2, 4, "không đổi", 0),
        ("e: gốc lớp có nội dung lệch", 6, 4, "`s` 1,8", 0, 3, 4, "`s` 1,8", 0),
        ("f: dải hẹp", 3, 4, "`s` 1,8", 0, 2, 4, "không đổi", 0),
    ),
    "sbd4_1080_k0_total_8bit": 10094080, "sbd4_1080_mib_8bit": 9.63,
    "sbd4_1080_k0_total": 11893760, "sbd4_1080_k1_total": 9194240, "sbd4_1080_k2_total": 9194240,
    "sbd4_1080_k3_total": 9194240, "sbd4_1080_k0_reads": 36013440, "sbd4_1080_k1_reads": 16779360,
    "sbd4_1080_k0_panel": (4, 107, (1184, 760), (296, 190), 899840, 2073600),
    "sbd4_1080_k0_lvl_sum": 3599360, "sbd4_1080_k0_bhat_sum": 8294400, "sbd4_1080_k0_effect_passes": 12,
    "sbd4_1080_k0_capture_copy_per_panel": 3599360,
    "sbd4_1440_k0_total": 20424704, "sbd4_1440_k1_total": 16165376, "sbd4_1440_k0_reads": 58895616,
    "sbd4_1440_k1_reads": 28547904,
    "sbd4_1080_mib": 11.34, "sbd4_1440_mib": 19.48, "sbd4_1080_lvl_mib": 3.43,
    "sbd4_1080_bhat_share_k0_pct": 70, "sbd4_1080_bhat_share_k1_pct": 90,
    "sbd4_render_passes": 17, "sbd4_extra_passes": 16, "sbd4_capture_copy_mb": 3.6,
    "sbd4_1080_bhat_per_sample": 33177600, "sbd4_1080_bhat_per_sample_extra": 24883200,
    "msaa_resolve_before": 0.5, "msaa_with_backdrop": 0.75, "msaa_without_backdrop": 1.0,
    "msaa_spill_case": ((0.65, 0.65, 0.65, 1.0), (0.65, 0.65, 0.65, 1.0), True),
    "r_1080": 8294400, "r_1440": 14745600,
    "sgl1_s1_total": 764992, "sgl1_s1.5_total": 1707840, "sgl1_s2_total": 2194176,
    "sbdfs_1080_total": 10980864, "sbdfs_1440_total": 19236864, "sbdfs_1080_reads": 26822592,
    "sbd4s4_total": 47616000, "sbd4s4_mib": 45.41, "sbd4s4_reads": 166348800, "sbd4s4_reads_ratio": 4.6,
    "sigma0_quadrant_total": 2073600,
    "ladder_r": 107, "ladder_A_box": (-112, -112, 368, 368), "ladder_A": (480, 480), "ladder_bhat": 262144,
    "ladder_lvl": (230400, 57600, 57600, 57600), "ladder_total": (492544, 319744, 319744, 319744),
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
    "sgl1_s2_refr_d0": (16, (1184, 984), 2211264), "sgl1_s2_refr_d1": (25, (1200, 1000), 2220000),
    "sgl1_s2_sigma0_refr_d0": (17, (848, 648), 1920000, 2198016, 4118016, 2949504),
    "sgl1_s2_sigma0_refr_d1": (26, (864, 664), 1920000, 2294784, 4214784, 2973696),
    "sgl1_s2_sigma0_norefr": 1920000,
    "r25_refr_d0": (8, 13188096, 91342080), "r25_refr_d1": (13, 13462528, 93571840), "r25_norefr": (12751872, 87797760),
    "r25_sigma0_refr_d0": (9, (992, 568), 4327424, 3155456),
    "thickness_jump_old": (18.18, 11.64), "thickness_new_monotone": True, "thickness_new_inf_ior11": 64.0,
    "thickness_new_x17_5": 64.0,
    "refraction_normalize": (("thickness", 0.0, 0.0, 0.0, 0.5, 18.0, 1024.0, 1024.0, 1024.0, 1024.0),
                             ("ior", 1.0, 1.0, 1.0, 1.0, 3.0, 3.0, 3.0, 3.0, 3.0),
                             ("bevel", 0.0, 0.0, 0.0, 0.5, 18.0, 1024.0, 1024.0, 1024.0, 1024.0),
                             ("dispersion", 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0),
                             ("specular", 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0)),
    "refraction_normalized_finite": True,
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
    "cm_then_cases": (("3.402823669209385e+38", "1.8446744073709552e+19", "inf", "1.0", True, "5F800000", "5F800000"),
                      ("1.361129467683754e+39", "1.8446744073709552e+19", "inf", "1.0", True, "5F800000", "5F800000"),
                      ("0.0", "0.0", "nan", "1.0", True, "00000000", "00000000"),
                      ("7.378697629483821e+19", "1.8446744073709552e+19", "7.378697629483821e+19",
                       "1.8446744073709552e+19", True, "5F800000", "5F800000"),
                      ("-7.006492321624085e-46", "0.0", "0.0", "0.0", True, "00000000", "80000000")),
    "cm_then_identity_bitwise": (6, True),
    # glassplan-fix4 (review Codex r4): 18 kết quả trước đây không ghim, và các ca mới.
    "sbd4_1080_k2_reads": 16779360, "sbd4_1080_k3_reads": 16779360,
    "sbd4_1440_k0_panel": (4, 107, (1504, 944), (376, 236), 1419776, 3686400),
    "sbd4_1440_k0_lvl_sum": 5679104, "sbd4_1440_k0_bhat_sum": 14745600, "sbd4_1440_k0_effect_passes": 12,
    "sbd4_1440_k0_capture_copy_per_panel": 5679104, "sbd4_1440_k2_total": 16165376, "sbd4_1440_k2_reads": 28547904,
    "sbd4_1440_k3_total": 16165376, "sbd4_1440_k3_reads": 28547904,
    "sgl1_s1_panel": (4, 91, (584, 488), 284992, 480000, 3), "sgl1_s1.5_panel": (4, 131, (872, 720), 627840, 1080000, 3),
    "sgl1_s2_panel": (8, 171, (1152, 952), 274176, 1920000, 3), "sbdfs_1440_reads": 45940992,
    "sat18_rows": ((1.62992, -0.57216, -0.05776), (-0.17008, 1.22784, -0.05776), (-0.17008, -0.57216, 1.74224)),
    "noise_mean": -2.9802322387695312e-08,
    "rounding_rule_inputs": ((16.0, 16), (24.000000000000004, 25), (20.000000000000004, 21), (7.443609022556393, 8),
                             (0.0, 0), (23.999999999999996, 24)),
    "filter_tail": (352, 352),
    "cull_cases": (("ngoài đích, σ 0", "cull", 0, 0, 0, 0, 0, 0), ("ngoài đích, σ 24", "cull", 0, 0, 0, 0, 0, 0),
                   ("ngoài đích, σ 0, m_c 16", "cull", 0, 0, 0, 0, 0, 0), ("toạ độ âm", "cull", 0, 0, 0, 0, 0, 0),
                   ("rộng 0", "cull", 0, 0, 0, 0, 0, 0),
                   ("hình ngoài đích 5 px, bóng dời 12 px vào đích", "tràn", 0, 0, 0, 0, 0, 280),
                   ("hình ngoài đích 5 px, bóng dời 12 px ra xa", "cull", 0, 0, 0, 0, 0, 0)),
    "mask_order_case": (0.5, (0.3, 0.15, 0.05, 0.5), (0.225, 0.1125, 0.0375, 0.375)),
    "strip_tail_case": ((0.2, 0.2, 0.7, 1.0), (0.4, 0.4, 0.9, 1.0)),
    "x17_case2_factors": ("0.33333333333333337", "36.0", "12.0"),
    # glassplan-fix6 (review Codex r6): thang H-K tách bậc backdrop (σ 0 không hạ) và bậc `E*`.
    "hk_bytes": (("1 (3d)", 1156096, 1025024, 926720, 902144), ("2 (3c)", 786432, 655360, 557056, 532480),
                 ("1 (σ_b 24 px)", 1016832, 712960, 614656, 590080), ("3 (lùi đặc)", 524288, 393216, 294912, 270336)),
    "hk_cases": ((0, 16, 1200000, "1", 0, 1156096, 0, 0, ("1", 0)), (0, 16, 1100000, "1", 1, 1025024, 1, 0, ("2", 0)),
                 (0, 16, 910000, "1", 3, 902144, 3, 0, ("2", 0)), (0, 16, 800000, "2", 0, 786432, 0, 1, ("2", 0)),
                 (0, 16, 540000, "2", 3, 532480, 3, 1, ("2", 3)), (0, 16, 300000, "3", 2, 294912, 2, 2, ("3", 2)),
                 (0, 16, 200000, "4", "—", 0, 0, 4, ("4", "—")), (24, 0, 800000, "1", 1, 712960, 2, 0, ("1", 1))),
    "api_milestones": (
        ("bl9", ("Blur", "DropShadow"), (),
         ("`Effect`, `Blur`, `DropShadow`, `with_effects`, `effects()`, `MAX_EFFECTS_PER_LAYER`, "
          "`FrameStats::effect_passes`",), "WP-BLUR 3.1"),
        ("bk2", ("Blur", "DropShadow"), ("Backdrop",), (), "—"),
        ("gl2", ("Blur", "DropShadow"), ("Backdrop", "ColorMatrix", "Noise"), (), "—"),
        ("gl5", ("Blur", "DropShadow"), ("Backdrop", "ColorMatrix", "Noise"), (), "—"),
        ("gl7", ("Blur", "DropShadow"), ("Backdrop", "ColorMatrix", "Noise"), (), "—"),
        ("gl6", ("Blur", "DropShadow", "Backdrop", "ColorMatrix", "Noise"), (),
         ("`Effect::Backdrop`", "`Effect::ColorMatrix`", "`Effect::Noise`",
          "`BackdropFilter` (gồm `glass`, `with_noise`, `with_highlight`), `MAX_BACKDROPS`, `FrameStats::backdrops`",
          "kiểu `ColorMatrix`, `Noise`"), "Q-K1, Q-G3"),
        ("rf2", ("Blur", "DropShadow", "Backdrop", "ColorMatrix", "Noise"), ("Refraction",), (), "—"),
        ("rf6", ("Blur", "DropShadow", "Backdrop", "ColorMatrix", "Noise", "Refraction"), (),
         ("`Effect::Refraction`", "kiểu `Refraction`"), "WP-REFRACT `rf6`")),
    "refraction_margin_cases": (
        ('X17 (1)', 16.0, 16, (7912, 8216), 304, 304, '3d, k 0', 16, 8209),
        ('trần − 1', 16383.0, 16383, (-8448, 24576), 33024, 33024, 'bước 2 (cạnh)', 16383, 24576),
        ('đúng trần', 16384.0, 16384, (-8456, 24584), 33040, 33040, 'bước 2 (cạnh)', 16384, 24577),
        ('trần + 0,5', 16384.5, None, None, None, None, 'bước 2 (miền)', 16385, 24578),
        ('`Ŝ.max + m_Δ` = `i32::MAX`', 2147475454.0, None, None, None, None, 'bước 2 (miền)', 2147475454, 2147483647),
        ('`Ŝ.max + m_Δ` = `i32::MAX` + 1', 2147475455.0, None, None, None, None, 'bước 2 (miền)', 2147475455, None),
        ('`c` = `i32::MAX`', 2147483647.0, None, None, None, None, 'bước 2 (miền)', 2147483647, None),
        ('`c` = `i32::MAX` + 1', 2147483648.0, None, None, None, None, 'bước 2 (miền)', 2147483647, None),
        ('scale `1e8`', 6400000000.0, None, None, None, None, 'bước 2 (miền)', 2147483647, None),
        ('scale `f32::MAX`', 2.1778070184865847e+40, None, None, None, None, 'bước 2 (miền)', 2147483647, None),
        ('σ 256, đúng trần', 16384.0, 16384, (-9488, 25616), 35104, 4388, '3b, k 0', 16384, 24576),
        ('σ 256, trần + 0,5', 16384.5, None, None, None, None, 'bước 2 (miền)', 16385, 24577),
        ('σ 256, scale 512 (r8)', 32768.0, None, None, None, None, 'bước 2 (miền)', 32768, 40960),
        ('σ 8, đúng trần', 16384.0, 16384, (-8496, 24624), 33120, 4140, '3b, k 3', 16384, 24576)),
    "effect_ram_rows": (("bk2", 32, 60, (5, 4), 492, 128), ("gl2", 32, 84, (5, 4), 612, 128),
                        ("gl6", 84, 88, (5, 5), 924, 420), ("rf2", 84, 88, (6, 5), 1012, 420),
                        ("rf6", 84, None, (6, 0), 544, 0)),
}

# Kết quả tính được KHÔNG ghim, mỗi khoá một lý do (chuỗi khác rỗng). `check_pin_coverage` đỏ nếu một khoá của
# `compute()` không ở `PINNED` cũng không ở đây, nếu khoá ở cả hai, hay khoá miễn không còn trong mô hình. Hiện rỗng: mọi
# kết quả đều ghim.
PIN_EXEMPT = {}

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


def vi_g(x):
    """Số thực ngắn gọn kiểu Việt (`0.15` ⇒ `0,15`, `1.0` ⇒ `1`)."""
    return format(x, "g").replace(".", ",")


def vi_tuple(t):
    return "`(" + ", ".join(vi_g(x) for x in t) + ")`"


# ---------------------------------------------------------------------------------------------
# Bảng sinh (review Codex r5, thiết kế lại sau ba vòng cùng lớp lỗi r3/r4/r5): MỌI bảng số của kế hoạch là văn bản do
# hàm dưới sinh từ kết quả mô hình, đặt giữa `<!-- model:KIND TÊN -->` … `<!-- /model:KIND -->` (thụt lề như dòng dấu
# mở). `--check` so TOÀN BỘ văn bản khối (mọi hàng, mọi cột, cả đầu bảng) với văn bản sinh; không ghim từng cột.


def _x17_read_margin(m):
    """Lề px của `backdrop_read` ở cột cuối bảng X17 (đột biến loại "bảng" thay hàm này)."""
    return m


def x17_table(r):
    """Bảng kỳ vọng X17 (a) của WP-GLASS B.2: một hàng mỗi ca, mọi ô từ `X17`, `X17_ADR` và khoá `x17`."""
    rows = []
    for (case, th, ior, bevel, disp, sc, sigma0), res in zip(X17, r["x17"]):
        _c, dm, cc, m_ = res[:4]
        note = ""
        if bevel > 0 and (1 + K_DISP * disp) * 2 * th * (1 - 1 / ior) > MAX_OFFSET_DP:
            note = " (trần sau tán sắc)" if disp > 0 else " (trần)"
        adr = X17_ADR.get(case)
        m_cell = f"**{m_}**" if adr is not None and adr != m_ else str(m_)
        mr = _x17_read_margin(m_)
        if sigma0:
            read = f"`{math.ceil(float(cc))} + 1 = {mr}` (đường 3d)"
        else:
            read = f"`reach(σ_b) + {mr}`" if mr else "`reach(σ_b)`"
        params = "; ".join(vi_g(v) for v in (th, ior, bevel, disp, sc)) + ("; **σ_b = 0**" if sigma0 else "; σ_b > 0")
        rows.append([f"({case})", params, vi_repr(dm) + note, vi_repr(cc), m_cell,
                     "—" if adr is None else str(adr), read])
    return md_table(["Ca", "Tham số (`thickness` dp, `ior`, `bevel` dp, `dispersion`, scale, σ_b)", "`Δmax` dp (`f64`)",
                     "`c = Δmax × scale`", "`m_Δ` kỳ vọng (px)", "ADR", "lề của `backdrop_read`"], rows)


def _box(b):
    return "∅" if b is None else "`(" + ", ".join(str(v).replace("-", "−") for v in b) + ")`"


# Cột đầu vào của bảng cull: (đầu cột, tên tham số của `panel`). Đầu cột phải là tên của tham số trong kế hoạch
# (`PARAM_DOC_NAME`), và tên có dấu `` ` `` phải là ký hiệu định nghĩa ở bảng ký hiệu WP-BACKDROP 3.3 (review Codex r6:
# cột ghi `m_Δ` trong khi giá trị truyền vào là `m_c`, chưa gồm `+1`).
PARAM_DOC_NAME = {"sigma_px": "σ px", "m_c": "`m_c`"}
CULL_INPUT_COLUMNS = (("σ px", "sigma_px"), ("`m_c`", "m_c"))
CULL_DERIVED_COLUMN = "`m_Δ`"  # cột tính bằng `m_delta(σ px, m_c)`, không phải đầu vào


def cull_table(r):
    """Bảng K-4 của WP-BACKDROP 3.7: mỗi ca của `CULL_CASES`, kết cục và số từ khoá `cull_cases`."""
    rows = []
    for (name, box, dst, sig, m, content), res in zip(CULL_CASES, r["cull_cases"]):
        path, total, passes, reads, seg, nbd, strip = res[1:]
        vis = clip_to(content, dst) if content is not None else None
        rows.append([name, _box(box), "{} × {}".format(*dst), vi_g(sig), str(m), str(m_delta(sig, m)),
                     "—" if content is None else _box(content), _box(clip_to(box, dst)),
                     _box(vis), {"cull": "cull", "tràn": "chỉ `C'` (dải tràn)"}.get(path, path), vi_int(total),
                     str(passes), vi_int(reads), str(seg), str(nbd), "—" if strip is None else vi_int(strip)])
    return md_table(["Ca", "hình `box(S)`", "đích"] + [h for h, _p in CULL_INPUT_COLUMNS] + [
        CULL_DERIVED_COLUMN, "nội dung sau hiệu ứng", "`Ŝ`", "nội dung ∩ đích", "kết cục", "byte backdrop",
        "pass backdrop", "lần đọc", "đoạn mới", "`backdrops`", "px dải tràn"], rows)


def check_param_names(texts):
    """Tên cột đầu vào của bảng cull = tên tham số của mô hình (review Codex r6)."""
    fails = []
    params = inspect.signature(panel).parameters
    symbols = set(re.findall(r"^\| (`[^`|]+`) \|", texts[BACKDROP_MD], re.M))
    for head, param in CULL_INPUT_COLUMNS:
        if param not in params:
            fails.append(f"cột {head!r} của bảng cull: {param!r} không là tham số của panel{tuple(params)}")
        if PARAM_DOC_NAME.get(param) != head:
            fails.append(f"cột {head!r} của bảng cull mang tên khác tham số {param!r} ({PARAM_DOC_NAME.get(param)!r})")
        if head.startswith("`") and head not in symbols:
            fails.append(f"cột {head!r} của bảng cull không là ký hiệu của bảng ký hiệu WP-BACKDROP 3.3")
    if CULL_DERIVED_COLUMN not in symbols:
        fails.append(f"cột tính {CULL_DERIVED_COLUMN!r} không là ký hiệu của bảng ký hiệu WP-BACKDROP 3.3")
    return fails


def _vnum(x):
    """Số của bảng chuẩn hoá: nguyên ⇒ kiểu Việt có dấu chấm nghìn; không nguyên ⇒ dấu phẩy thập phân; ±∞, NaN viết chữ."""
    if x != x:
        return "NaN"
    if math.isinf(x):
        return "`+∞`" if x > 0 else "`−∞`"
    return vi_int(int(x)) if x == int(x) else vi_g(x)


def refraction_normalize_table(r):
    """Bảng chuẩn hoá `Refraction` của WP-GLASS B.2: giá trị lưu (hàm dựng = `with_effect_entries`) theo trường và đầu vào."""
    rows = [[f"`{row[0]}`"] + [_vnum(v) for v in row[1:]] for row in r["refraction_normalize"]]
    return md_table(["trường / đầu vào"] + [lbl for lbl, _v in REFRACTION_INPUTS], rows)


def _cmv(rs):
    """Giá trị `repr` của bảng `then`: NaN, `+∞`, 0, luỹ thừa của 2 (`2^k`), số khác kiểu Việt."""
    x = float(rs)
    if x != x:
        return "NaN"
    if math.isinf(x):
        return "`+∞`" if x > 0 else "`−∞`"
    if x == 0:
        return "0"
    k = math.log2(abs(x))
    if k == int(k) and k != 0:
        return f"`{pow2(x)}`"
    return vi_g(x)


def cm_then_table(r):
    """Bảng `then` của WP-GLASS A.3.4 (Q-G12): ca `CM_THEN_CASES` với khoá `cm_then_cases`, rồi hàng `IDENTITY`."""
    rows = []
    for (name, _a, _b, (i, k), da, db), (raw64, res, raw32, fin32, fin, bits, bits_first) in zip(
            CM_THEN_CASES, r["cm_then_cases"]):
        rows.append([name, da, db, f"`r[{i}][{k}]`", _cmv(raw64), _cmv(res) + ("" if fin else " (không hữu hạn)"),
                     f"`{bits}`", f"`{bits_first}`", f"{_cmv(raw32)} ⇒ {_cmv(fin32)}"])
    n, ok = r["cm_then_identity_bitwise"]
    rows.append(["`IDENTITY` hai phía", f"{n} ma trận `f32` (gồm `±2^64`, `−0`)", "`IDENTITY`", "mọi", "—",
                 "bằng `m` đã chuẩn hoá từng bit" if ok else "KHÔNG bằng từng bit", "—", "—", "—"])
    return md_table(["Ca", "`a`", "`b`", "phần tử của `a.then(b)`", "trung gian `f64`", "kết quả (bước 1–5)",
                     "bit `f32` của kết quả", "bit nếu `−0` ⇒ `+0` trước khi ép (bản fix5)",
                     "trung gian `f32` (PG-22): thô ⇒ sau chuẩn hoá"], rows)


def hk_bytes_table(r):
    """Byte target (backdrop + `E*`) của cảnh thang H-K theo bước và `k` (WP-BACKDROP 3.8, khoá `hk_bytes`)."""
    return md_table(["Bước (đường backdrop)"] + [f"`k = {k}`" for k in range(4)],
                    [[name] + [vi_int(v) for v in vals] for name, *vals in r["hk_bytes"]])


def hk_ladder_table(r):
    """Kết cục của thang H-K theo ngân sách (WP-BACKDROP 3.8, khoá `hk_cases`); cột cuối là luật của bản fix5."""
    rows = []
    for sb, mc, budget, step, k, total, degr, skipped, (ostep, ok) in r["hk_cases"]:
        rows.append([vi_g(sb), str(mc), vi_int(budget), step, str(k), vi_int(total), str(degr), str(skipped),
                     f"{ostep}, {ok}"])
    return md_table(["σ_b px", "`m_c`", "ngân sách (B)", "bước", "`k`", "byte", "`effects_degraded`",
                     "`effects_skipped`", "bản fix5 (bước, `k`)"], rows)


def api_table(r):
    """Mốc API (WP-BACKDROP 3.1, khoá `api_milestones`): biến thể của `Effect` công khai, biến thể riêng của
    `EffectEntry` nội bộ, mục công khai mới, nguồn quyết định."""
    def names(vs):
        return ", ".join(f"`{v}`" for v in vs) if vs else "—"
    return md_table(["Bước (một thứ tự merge được phép)", "biến thể của `Effect` (công khai khi `Effect` công khai, từ `bl9`)",
                     "biến thể riêng của `EffectEntry` "
                     "(`pub(crate)`)", "mục công khai mới", "công khai theo"],
                    [[f"`{s}`", names(pub), names(internal), "; ".join(new) if new else "— (không mục công khai mới)",
                      src] for s, pub, internal, new, src in r["api_milestones"]])


def flow_table(_r):
    """Giao và dùng (WP-BACKDROP 5.1): sinh từ `FLOW_ITEMS`; bằng chứng ghi khi khác chuỗi nhận diện của mục."""
    def uses(u):
        return ", ".join(f"`{s}`" + (f" (`{ev}`)" if ev else "") for s, ev in u.items()) or "—"
    return md_table(["Mục", "loại", "bước giao", "bước dùng (bằng chứng trong hàng bước)", "thăm dò bản tạm (ngoài luật)"],
                    [[name, kind, f"`{dlv}`", uses(u), ", ".join(f"`{s}` ({why})" for s, why in pr.items()) or "—"]
                     for name, kind, _tok, dlv, u, pr in FLOW_ITEMS])


def test_api_table(_r):
    """Tên API được phép trong đặc tả test (WP-BACKDROP 5.1, review Codex r9): sinh từ `TEST_API`."""
    kinds = {"Effect": "chỉ phần tử `Effect`", "EffectEntry": "mọi phần tử (`EffectEntry`)", "mục": "mục nội bộ",
             "compile_fail": "chỉ trong ca `compile_fail`, trước bước giao", "có sẵn": "có sẵn",
             "ký hiệu": "ký hiệu công thức, không phải API"}
    return md_table(["Tên trong đặc tả test", "loại", "bước giao", "nguồn"],
                    [[f"`{n}`", kinds[k], f"`{d}`" if d else "—" if k == "ký hiệu" else "— (`main`, thư viện chuẩn)", src]
                     for n, (d, k, src) in TEST_API.items()])


def _vbig(x):
    """Số của bảng lề, đúng giá trị `f64`: nguyên ⇒ `vi_int`; ngoài `2^53` ⇒ dạng mũ `a,bcd·10^n` (làm tròn, chỉ để
    đọc); còn lại phần nguyên nhóm nghìn và mọi chữ số thập phân của `repr`."""
    if x >= 2 ** 53:
        m, e = f"{x:.3e}".split("e")
        return f"{m.replace('.', ',')}·10^{int(e)}"
    if x == int(x):
        return vi_int(int(x))
    i, f = repr(x).split(".")
    return f"{vi_int(int(i))},{f}"


def refraction_margin_table(r):
    """Lề khúc xạ có kiểm giới hạn (WP-GLASS B.2, khoá `refraction_margin_cases`)."""
    rows = []
    label = {"bước 2 (miền)": "bước 2 (bỏ khúc xạ: `⌈c⌉ > 2^14`)", "bước 2 (cạnh)": "bước 2 (bỏ khúc xạ: cạnh)"}
    for (name, c, mc, ax, w, edge, path, naive, s), (_n, dmax, scale, sig) in zip(r["refraction_margin_cases"],
                                                                                  MARGIN_CASES):
        rows.append([name, vi_int(sig), _vbig(dmax), _vbig(scale), _vbig(c),
                     vi_int(mc) if mc is not None else "— (ngoài miền)",
                     f"[{vi_int(ax[0])}, {vi_int(ax[1])})" if ax else "—", vi_int(w) if ax else "—",
                     vi_int(edge) if ax else "—", label.get(path, path.replace(", k ", ", `k` = ")), vi_int(naive),
                     vi_int(s) if s is not None else "tràn `i32`"])
    return md_table(["Ca", "σ px", "`Δmax` dp", "scale", "`c = Δmax × scale` (`f64`)",
                     "`m_c` (kiểm miền trước khi đổi kiểu)", "`A` trục x (bước 1)", "rộng `A`",
                     "cạnh target bước 1 (`A` hoặc `A/d`)", "đường (giới hạn 8.192)",
                     "không kiểm: `m_c` (`as i32` bão hoà)", "không kiểm: `Ŝ.max + m_Δ`"], rows)


def effect_ram_table(r):
    """Bộ nhớ danh sách hiệu ứng theo mốc (WP-BACKDROP 3.1, khoá `effect_ram_rows`): cận trên ước, x86_64."""
    return md_table(["Mốc", "`size_of::<Effect>()` (B)", "`size_of::<EffectEntry>()` (B)",
                     "phần tử tối đa (`entries`, `public`)", "byte cấp phát mỗi lớp", "trong đó bản sao `public`"],
                    [[f"`{s}`", str(e), str(ee) if ee is not None else "— (gộp về `Effect`)",
                      f"{n}, {p}" if ee is not None else f"{n} (một danh sách)", vi_int(tot), vi_int(pb)]
                     for s, e, ee, (n, p), tot, pb in r["effect_ram_rows"]])


# (kind, tên) ⇒ (tệp chứa, hàm sinh thân bảng từ kết quả `r`). Mỗi khoá có đúng một khối ở đúng tệp.
GENERATED = {("layout", n): (LAYOUT_DOCS[n], (lambda r, n=n: layout_table(n))) for n in LAYOUT_DOCS}
GENERATED[("table", "x17")] = ("WP-GLASS.md", x17_table)
GENERATED[("table", "cull")] = ("WP-BACKDROP.md", cull_table)
GENERATED[("table", "refraction_normalize")] = ("WP-GLASS.md", lambda r: refraction_normalize_table(r))
GENERATED[("table", "cm_then")] = ("WP-GLASS.md", lambda r: cm_then_table(r))
GENERATED[("table", "hk_bytes")] = ("WP-BACKDROP.md", hk_bytes_table)
GENERATED[("table", "hk_ladder")] = ("WP-BACKDROP.md", hk_ladder_table)
GENERATED[("table", "api")] = ("WP-BACKDROP.md", api_table)
GENERATED[("table", "flow")] = ("WP-BACKDROP.md", flow_table)
GENERATED[("table", "test_api")] = ("WP-BACKDROP.md", test_api_table)
GENERATED[("table", "interval")] = ("WP-BACKDROP.md", interval_table)
GENERATED[("table", "interval_half")] = ("WP-BACKDROP.md", interval_half_table)
GENERATED[("table", "effect_ram")] = ("WP-BACKDROP.md", effect_ram_table)
GENERATED[("table", "refraction_margin")] = ("WP-GLASS.md", refraction_margin_table)

GEN_RE = re.compile(r"^( *)<!-- model:(\w+) (\w+) -->\n(.*?)\n\1<!-- /model:\2 -->$", re.S | re.M)


def render_block(kind, name, r, indent=""):
    """Toàn văn khối sinh (dấu mở, bảng, dấu đóng), mỗi dòng thụt `indent`: đúng văn bản kế hoạch phải chứa."""
    lines = [f"<!-- model:{kind} {name} -->"] + GENERATED[(kind, name)][1](r) + [f"<!-- /model:{kind} -->"]
    return "\n".join(indent + x for x in lines)


def gen_spans(text):
    """Khoảng `[đầu, cuối)` của các khối sinh trong văn bản."""
    return [(mt.start(), mt.end()) for mt in GEN_RE.finditer(text)]


def _cells(line):
    return [c.strip() for c in line.strip().strip("|").split("|")]


def check_tables(texts, r):
    """So từng khối sinh trong kế hoạch với văn bản mô hình sinh, toàn văn. Lỗi nêu tệp:dòng, hàng (ô đầu), cột (đầu
    cột) và hai giá trị. Khối lạ, thiếu, trùng hay sai tệp đều là lỗi."""
    fails, found = [], {}
    for path, t in texts.items():
        for mt in GEN_RE.finditer(t):
            found.setdefault((mt.group(2), mt.group(3)), []).append(
                (os.path.basename(path), t.count("\n", 0, mt.start()) + 1, mt))
    for key in sorted(set(found) | set(GENERATED)):
        locs = found.get(key, [])
        label = f"bảng sinh {key[0]}:{key[1]}"
        if key not in GENERATED:
            fails.append(f"{label} lạ ở {locs[0][0]}:{locs[0][1]}")
            continue
        if len(locs) != 1 or locs[0][0] != GENERATED[key][0]:
            fails.append(f"{label}: {[(b, n) for b, n, _m in locs]}, cần đúng một ở {GENERATED[key][0]}")
            continue
        base, line0, mt = locs[0]
        want = render_block(key[0], key[1], r, mt.group(1)).split("\n")
        got = mt.group(0).split("\n")
        if want == got:
            continue
        head = _cells(want[1]) if len(want) > 1 else []
        for i in range(max(len(want), len(got))):
            w = want[i] if i < len(want) else None
            g = got[i] if i < len(got) else None
            if w == g:
                continue
            if w is None or g is None:
                fails.append(f"{base}:{line0 + i}: {label} {'thừa' if w is None else 'thiếu'} dòng {(g or w)!r}")
                continue
            wc, gc = _cells(w), _cells(g)
            diffs = [(head[j] if j < len(head) else f"cột {j + 1}", gc[j] if j < len(gc) else None, wc[j])
                     for j in range(len(wc)) if j >= len(gc) or gc[j] != wc[j]]
            if len(wc) != len(gc) or not diffs:
                fails.append(f"{base}:{line0 + i}: {label} dòng: văn bản {g!r} != mô hình {w!r}")
            for col, gv, wv in diffs:
                fails.append(f"{base}:{line0 + i}: {label} hàng {wc[0]!r} cột {col!r}: văn bản {gv!r} != mô hình {wv!r}")
    return fails


def table_cell_mutants(texts):
    """Mỗi ô có chữ số của mỗi bảng sinh (đầu bảng, thân): đổi chữ số đầu của ô. Trả (bảng, mô tả, texts đột biến)."""
    for path, t in texts.items():
        for mt in GEN_RE.finditer(t):
            name = f"{mt.group(2)}:{mt.group(3)}"
            pos = mt.start(4)
            for line in mt.group(4).split("\n"):
                if not re.match(r"^\s*\|[-|]+\|$", line):
                    for cell in re.finditer(r"(?<=\|)[^|]+(?=\|)", line):
                        dg = re.search(r"\d", cell.group(0))
                        if dg:
                            a = pos + cell.start() + dg.start()
                            mutated = dict(texts)
                            mutated[path] = t[:a] + _bump(t[a]) + t[a + 1:]
                            yield name, f"{line.strip()[:40]}… ô {cell.group(0).strip()!r}", mutated
                pos += len(line) + 1


# Bảng viết tay (không sinh) có chữ số: mỗi bảng phải ở đây, khoá (tệp, ô đầu của hàng thân đầu, cắt 24 ký tự), kèm lý
# do (bảng văn xuôi: số tính trong ô kiểm bằng neo của `doc_spec`) và mẫu của ô thuần số được phép (số thứ tự, số mục).
# Bảng mới có chữ số mà không sinh, không miễn là `MODEL FAIL`; ô thuần số khác mẫu trong bảng miễn cũng là lỗi.
NUM_CELL_RE = re.compile(r"^[\d\s.,;:()×/+−\-±≈~%²]*\d[\d\s.,;:()×/+−\-±≈~%²]*$")
SEC_REF = r"\d+(\.\d+)+(, \d+(\.\d+)+)*"  # số mục (vd. 6.4; "6.1, 6.4")
DATE = r"\d{4}-\d{2}-\d{2}"  # ngày của bảng lịch sử
TABLE_EXEMPT = {
    ("WP-BACKDROP.md", "C-K1"): ("mâu thuẫn nguồn, văn xuôi; số tính có neo (C-K1, C-K3, C-K11)", None),
    ("WP-BACKDROP.md", "Tham số hiệu ứng"): ("hiện trạng mã, văn xuôi (số là tệp:dòng)", None),
    ("WP-BACKDROP.md", "`copy_texture_to_texture"): ("bước dò D-x, văn xuôi", None),
    ("WP-BACKDROP.md", "`P`"): ("ký hiệu và định nghĩa, văn xuôi (công thức)", None),
    ("WP-BACKDROP.md", "0"): ("pass của 3.4: cột # là số thứ tự pass, không tính", r"\d"),
    ("WP-BACKDROP.md", "`B̂`"): ("target và khoảng sống, văn xuôi", None),
    ("WP-BACKDROP.md", "K-1"): ("bảng D-K, văn xuôi; ca số của K-4 ở bảng sinh `table:cull` ngay dưới", None),
    ("WP-BACKDROP.md", "F1"): ("phương án lùi, văn xuôi", None),
    ("WP-BACKDROP.md", "DM-K1"): ("damage, văn xuôi", None),
    ("WP-BACKDROP.md", "`FrameStats::backdrops` "): ("bộ đếm, văn xuôi; cột nguồn là số mục", SEC_REF),
    ("WP-BACKDROP.md", "I-K1"): ("bất biến, văn xuôi; số là số mục", SEC_REF),
    ("WP-BACKDROP.md", "**bk0**"): ("bước và test, văn xuôi", None),
    ("WP-BACKDROP.md", "`L-b4`, `bl5` (và `L-b0`"): ("bảng mở khoá, tên bước", None),
    ("WP-BACKDROP.md", "**G-K1**"): ("cổng dung sai Q4 (hằng của nguồn, không tính)", None),
    ("WP-BACKDROP.md", "PK-1"): ("kit đột biến, văn xuôi; số tính có neo", None),
    ("WP-BACKDROP.md", "N-K1"): ("ngân sách, văn xuôi; số tính có neo (N-K2, N-K5..N-K7); cột nguồn là số mục", SEC_REF),
    ("WP-BACKDROP.md", "R-K1"): ("rủi ro, văn xuôi; số tính có neo (R-K4)", None),
    ("WP-BACKDROP.md", "Q-K1"): ("câu hỏi và quyết định nguyên văn, văn xuôi; số tính có neo", None),
    ("WP-BACKDROP.md", "NK-1 Vẽ một phần khung c"): ("nợ kỹ thuật, cột nguồn là số mục", SEC_REF),
    ("WP-BACKDROP.md", "2026-12-20"): ("lịch sử, văn xuôi; cột ngày", DATE),
    ("WP-BACKDROP.md", "`bk0`"): ("trạng thái bước, văn xuôi", None),
    ("WP-GLASS.md", "`gl0`"): ("trạng thái bước, văn xuôi", None),
    ("WP-GLASS.md", "C-G1"): ("mâu thuẫn nguồn, văn xuôi; số tính có neo (C-G10)", None),
    ("WP-GLASS.md", "`Backdrop`/`glass` lùi ("): ("phương án lùi, văn xuôi", None),
    ("WP-GLASS.md", "N-G1"): ("ngân sách ADR mục 6 (hằng của nguồn, không tính)", None),
    ("WP-GLASS.md", "I-G1"): ("bất biến, văn xuôi", None),
    ("WP-GLASS.md", "**gl0**"): ("bước và test, văn xuôi", None),
    ("WP-GLASS.md", "PG-1"): ("kit đột biến, văn xuôi", None),
    ("WP-GLASS.md", "R-G1"): ("rủi ro, văn xuôi; số tính có neo (R-G2)", None),
    ("WP-GLASS.md", "Q-G1"): ("câu hỏi và quyết định nguyên văn, văn xuôi; số tính có neo (Q-G12)", None),
    ("WP-GLASS.md", "C-R1"): ("mâu thuẫn nguồn, văn xuôi; số tính có neo (C-R1, C-R2)", None),
    ("WP-GLASS.md", "**rf0**"): ("bước và test, văn xuôi; số tính có neo (rf1)", None),
    ("WP-GLASS.md", "PR-1"): ("kit đột biến, văn xuôi", None),
    ("WP-GLASS.md", "Q-G7"): ("câu hỏi, văn xuôi", None),
    ("WP-GLASS.md", "2026-12-20"): ("lịch sử, văn xuôi; cột ngày", DATE),
}


def hand_tables(text):
    """Bảng markdown viết tay (ngoài khối mã, ngoài khối sinh): [(dòng đầu, khoá ô đầu, [hàng thân (ô)])]."""
    spans = gen_spans(text)
    lines, out, fence, off, i = text.split("\n"), [], False, [], 0
    for line in lines:
        off.append(i)
        i += len(line) + 1
    i = 0
    while i < len(lines):
        s = lines[i].strip()
        if s.startswith("```"):
            fence = not fence
        inside = any(a <= off[i] < b for a, b in spans)
        if (not fence and not inside and s.startswith("|") and i + 1 < len(lines)
                and re.match(r"^\|[-| :]+\|$", lines[i + 1].strip())):
            j = i + 2
            while j < len(lines) and lines[j].strip().startswith("|"):
                j += 1
            body = [_cells(x) for x in lines[i + 2:j]]
            out.append((i + 1, body[0][0][:24] if body else "", body))
            i = j
            continue
        i += 1
    return out


def check_hand_tables(texts, exempt=None):
    """Bảng viết tay có chữ số phải được miễn có lý do; ô thuần số trong bảng miễn phải khớp mẫu được phép."""
    exempt = TABLE_EXEMPT if exempt is None else exempt
    fails, seen = [], set()
    for path, t in texts.items():
        base = os.path.basename(path)
        for line0, key, body in hand_tables(t):
            if not any(re.search(r"\d", c) for row in body for c in row):
                continue
            k = (base, key)
            if k not in exempt:
                fails.append(f"{base}:{line0}: bảng có số viết tay, không sinh từ mô hình, không miễn (ô đầu {key!r})")
                continue
            seen.add(k)
            why, allow = exempt[k]
            if not (isinstance(why, str) and why.strip()):
                fails.append(f"{base}:{line0}: bảng miễn thiếu lý do (ô đầu {key!r})")
            for n, row in enumerate(body):
                for c in row:
                    v = re.sub(r"[`*]", "", c).strip()
                    if NUM_CELL_RE.match(v) and not (allow and re.fullmatch(allow, v)):
                        fails.append(f"{base}:{line0 + 2 + n}: ô số {v!r} trong bảng viết tay (ô đầu {key!r})")
    for k in exempt:
        if k not in seen:
            fails.append(f"miễn bảng không còn khớp bảng nào: {k}")
    return fails


def doc_spec(r):
    """Mục `(tệp, neo, giá trị, n)`: số do mô hình sinh, trích trong kế hoạch, gắn vào khối của neo."""
    b, g = BACKDROP_MD, GLASS_MD
    i = vi_int
    x17f = ["`" + vi_repr(r["x17_case2_factors"][0]) + "`", "`" + r["x17_case2_factors"][1].replace(".", ",") + "`",
            "`" + r["x17_case2_factors"][2].replace(".", ",") + "`"]
    triple = lambda k: "({}, {}, {})".format(*r[k])  # noqa: E731
    nk2 = f"S-BD4 {i(r['sbd4_1080_k0_total'])} B ({vi_float(r['sbd4_1080_mib'], 2)} MiB)"
    mib = vi_float(r["sbd4_1080_mib"], 2) + " MiB"
    spec = {
        (b, "| C-K1 |"): [i(r["sbd4_1080_k0_capture_copy_per_panel"])],
        (b, "| C-K3 |"): [i(r["sbd4_1080_k0_total"]), mib, i(r["sbd4_1080_k0_lvl_sum"]),
                          vi_float(r["sbd4_1080_lvl_mib"], 2) + " MiB", i(r["sbd4_1080_k0_panel"][5])],
        (b, "| C-K11 |"): [f"{r['sbd4_render_passes']} render pass"],
        (b, "| Chuỗi mờ |"): [f"stride {r['ub_slot_stride']}"],
        (b, "| `size_of::<EffectEntry>()`, `size_of::<LayerPrimitive>()`"): [f"{r['backdrop_filter_bytes']} B"],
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
        (b, "| Q-K10 |"): [i(r["sbd4_1080_k0_total_8bit"]), i(r["sbd4_1080_k0_total"]), mib]
        + [vi_float(r["sbd4_1080_mib_8bit"], 2) + " MiB"] * 2,
        (b, "| Q-K15 |"): ["+" + i(r["sbd4_1080_bhat_per_sample_extra"]) + " B",
                           "lệch " + vi_float(r["msaa_with_backdrop"] - r["msaa_resolve_before"], 2)],
        (b, "- `size_of::<EffectEntry>()` khi có `BackdropFilter`"): [f"{r['backdrop_filter_bytes']} B"],
        (b, "- **WP-GLASS:** `gpu/compose.wgsl`"): [
            f"`BackdropParams` ({r['backdrop_params'][1]} B", f"raw {r['backdrop_params_glass'][0]}",
            f"**{r['backdrop_params_glass'][1]} B**", f"`SIZE` {r['effect_params_backdrop'][1]}"],
        (b, "9. **Đột biến** trong bộ nhớ"): [i(r["sbd4_1080_k0_total"]), mib],
        (b, "Khoá `filter_case1..3`"): [vi_float(r["filter_case1_blue_before_clamp"], 4).replace("-", "−")],
        (b, "Khoá `sgl1_s2_sigma0_refr_d0`, `sgl1_s2_sigma0_refr_d1` (`m_Δ`"): [vi_repr(r["x17"][1][1])] + x17f,
        (b, "**Ca số của thang**"): [
            "`Ŝ` {} × {} tại `({}, {})`".format(HK_BOX[2] - HK_BOX[0], HK_BOX[3] - HK_BOX[1], HK_BOX[0], HK_BOX[1]),
            "đích\n{} × {}".format(*HK_DST), f"`E* = [Blur {HK_SIGMA_C} px]`"],
        (b, "Test `backdrop_ladder_levels_split`"): [f"`m_c = {HK_CASES[0][1]}`", f"σ_b {HK_CASES[-1][0]} px"],
        (g, "| **rf3** |"): [f"`m_c = {HK_CASES[0][1]}`"],
        (g, "- **Uniform: đuôi bộ lọc có thẻ loại"): [
            f"**{r['compose_params'][1]} B**", f"**{r['backdrop_params_glass'][1]} B**",
            f"**{r['single_filter_params'][1]} B**", f"raw {r['backdrop_params_glass'][0]} ⇒",
            f"raw {r['compose_params'][0]} ⇒", f"raw {r['single_filter_params'][0]} ⇒",
            f"`SIZE` {r['effect_params_backdrop'][1]}", f"(raw {r['backdrop_params'][0]}",
            f"`roundUp(256, {r['effect_params_backdrop'][1]}) = {r['ub_slot_stride']}`"],
        (g, "Khoá `compose_params` ("): [
            f"`SIZE` {r['effect_params_backdrop'][1]}", "`compose_params` " + triple("compose_params"),
            "`backdrop_params` " + triple("backdrop_params"), "`backdrop_params_glass` " + triple("backdrop_params_glass"),
            "`single_filter_params` " + triple("single_filter_params"), f"`ub_slot_stride` {r['ub_slot_stride']}",
            "`filter_tail` ({}, {})".format(*r["filter_tail"])],
        (g, "Khoá `mask_order_case` ("): [f"`M = {vi_g(r['mask_order_case'][0])}`", vi_tuple(r["mask_order_case"][1]),
                                          vi_tuple(r["mask_order_case"][2])],
        (g, "Khoá `strip_tail_case` ("): [vi_tuple(r["strip_tail_case"][0]), vi_tuple(r["strip_tail_case"][1])],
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
        (g, "- **`then` tính trung gian bằng `f64`**"): [
            f"`[{pow2(-COLOR_MATRIX_COEFF_MAX)}, {pow2(COLOR_MATRIX_COEFF_MAX)}]`",
            # Ca underflow (review Codex r6): hàng cuối của `CM_THEN_CASES`.
            f"`{pow2(CM_THEN_CASES[-1][1][0])} · {vi_g(CM_THEN_CASES[-1][2][0])} = "
            f"{pow2(float(r['cm_then_cases'][-1][0]))}`",
            f"`{pow2(CM_THEN_CASES[-1][1][0])}` và `−0`", f"bit `{r['cm_then_cases'][-1][6]}`"],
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
        (g, "- **API** (ADR 4.4): `Refraction {"): [f"`MAX_REFRACTION_THICKNESS_DP = {int(MAX_THICKNESS_DP)}`",
                                                   f"`MAX_REFRACTION_BEVEL_DP = {int(MAX_BEVEL_DP)}`"],
        (g, "**Vì sao một trần cho mọi `thickness`**"): [vi_float(r["thickness_jump_old"][0], 2),
                                                        vi_float(r["thickness_jump_old"][1], 2)],
        (g, "- **Ngân sách:** RF-1"): [
            i(r["sgl1_s2_refr_d0"][2]), i(r["sgl1_s2_total"]), i(r["sgl1_s2_refr_d1"][2]),
            i(r["sgl1_s2_sigma0_refr_d0"][4]), i(r["sgl1_s2_sigma0_refr_d1"][4]), i(r["sgl1_s2_sigma0_norefr"])],
        (g, "| **rf1** |"): ["; ".join(f"{vi_repr(repr(float(v)))} ⇒ {c}" for v, c in r["rounding_rule_inputs"])],
        (g, "Khoá `sgl1_s2_refr_d0`, `sgl1_s2_refr_d1` (lề px"): [vi_repr(r["x17"][1][1])] + x17f,
    }
    # Bảng X17 (B.2) không còn ở đây: là bảng sinh `table:x17`, so toàn văn (`check_tables`).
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
    # Review Codex r4: offset trong văn xuôi (nay chỉ ở bảng bố cục), `count` trong `FilterTail`, `M` sau bộ lọc, dải tràn
    # bằng blit, nguyên nhân sai số quy cho `1,5 × 8`.
    (GLASS_MD, "208..528"), (GLASS_MD, "offset cuối `flags`"), (GLASS_MD, "(offset 0, 352 B)"),
    (GLASS_MD, "phần còn lại 0), `count: u32`"), (GLASS_MD, "`out = o · M? · filters(C)`"),
    (BACKDROP_MD, "blit src-over `(1, 1, 1, o)` có sẵn"), (BACKDROP_MD, "`mask_radii` (32)"),
    (GLASS_MD, "vì `1,5 × 8` trong `f64` là"), (BACKDROP_MD, "vì `1,5 × 8` trong `f64` là"),
    # Review Codex r5: K-4 cull cả lớp khi `Ŝ = ∅` (bỏ bóng nhìn thấy); `bevel` chỉ chuẩn hoá NaN/âm.
    (GLASS_MD, "`bevel` NaN/âm ⇒ 0 (kẹp lúc vẽ vào"),
    (BACKDROP_MD, "bằng `out` tính trên `B` đã resolve; ngoài `Ŝ` ảnh bằng ảnh không có lớp từng byte; backdrop"),
    (BACKDROP_MD, "L2 (`Ŝ = ∅`, tức `SKD = ∅`) giữ nguyên: cull"),
    # Review Codex r6: `then` chuẩn hoá dấu trước khi ép `f32` (bốn bước).
    # Review Codex r6 (CHẶN): biến thể chưa công khai thêm thẳng vào `Effect` công khai.
    (BACKDROP_MD, "pub enum Effect { Blur(Blur), DropShadow(DropShadow), Backdrop(BackdropFilter) }"),
    (BACKDROP_MD, "| **bk2** | API `pub(crate)` (3.1): `Effect::Backdrop`,"),
    (GLASS_MD, "| **gl2** | API `pub(crate)`: `ColorMatrix`, `Noise`, `glass`"),
    (GLASS_MD, "| **rf2** | API `pub(crate)` `Refraction`, kẹp"),
    # Review Codex r6: thang H-K chỉ xét `k = 0` ở bước 1 khi σ 0 có khúc xạ.
    (BACKDROP_MD, "Khi σ 0 có khúc xạ, bước 1 chỉ có `k = 0`"), (GLASS_MD, "Thang: bước 1 chỉ `k = 0`"),
    (GLASS_MD, "gồm σ 0: bước 1 chỉ `k = 0`"),
    (GLASS_MD, "theo bốn bước của A.3.4"), (GLASS_MD, "(3) **kẹp kết quả** bằng cùng hàm chuẩn hoá"),
    # Review Codex r9 (CHẶN): test trước mốc công khai đọc `effects()` (chỉ phần tử `Effect`) cho biến thể nội bộ.
    (GLASS_MD, "lần lượt ⇒ `effects()` chứa `IDENTITY`"), (GLASS_MD, "trường `f32` của `Refraction` trong `effects()`"),
    (BACKDROP_MD, "`with_effects_rejects_non_finite_backdrop_color`"), (GLASS_MD, "`with_effects_refraction_errors`"),
    # Review Codex r9: "bước đầu là đo" mà đồ thị không ép (bước đo không giao gì).
    (GLASS_MD, "Bước đầu của mỗi WP là đo/dò"), (BACKDROP_MD, "không nằm trong chuỗi và không giao mục nào"),
    (GLASS_MD, "`Refraction`), `refraction_ctor_clamps`, `refraction_thickness_clamp_monotone`"),
]


def check_docs(texts, items):
    """Lỗi của phần văn bản (danh sách rỗng = đạt). `texts`: {tệp: nội dung}."""
    fails = []
    bl = {path: blocks(t) for path, t in texts.items()}

    def find_block(path, anchor):
        pat = re.compile(re.escape(anchor).replace(r"\ ", r"\s+"))
        # Neo không khớp dòng trong khối mã (A.0 chép nguyên văn đầu ra của mô hình).
        return [blk for blk in bl[path] if not blk[3] and pat.search(texts[path], blk[1], blk[2] + 1)]

    # Khối sinh đã so toàn văn (`check_tables`): số trong đó không cần neo.
    covered = {path: gen_spans(t) for path, t in texts.items()}
    # Khối mã chép nguyên văn đầu ra chạy trên home1 (A.0, kết thúc bằng `REMOTE_EXIT=`) là bản ghi, không là số của kế
    # hoạch: dòng đột biến trong đó trích lại giá trị (vd. r3 nêu `10.094.080`).
    for path, t in texts.items():
        covered[path] += [mt.span() for mt in re.finditer(r"^```\n(?:(?!```).*\n)*?REMOTE_EXIT=\d+\n```$", t, re.M)]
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


def check_pin_coverage(r, pinned=None, exempt=None):
    """Mọi kết quả tính được có ghim HOẶC nằm trong `PIN_EXEMPT` có lý do, không cả hai (review Codex r4)."""
    pinned = PINNED if pinned is None else pinned
    exempt = PIN_EXEMPT if exempt is None else exempt
    fails = []
    for k in r:
        if k in pinned and k in exempt:
            fails.append(f"khoá vừa ghim vừa miễn: {k}")
        elif k not in pinned and k not in exempt:
            fails.append(f"kết quả không ghim, không miễn: {k}")
    for k, why in exempt.items():
        if k not in r:
            fails.append(f"khoá miễn không có trong mô hình: {k}")
        if not (isinstance(why, str) and why.strip()):
            fails.append(f"khoá miễn thiếu lý do: {k}")
    return fails


def check_whitespace(texts):
    """Như `git diff --check` (review Codex r5: bốn dòng thừa khoảng trắng trong đầu ra chép nguyên văn ở A.0): không
    khoảng trắng cuối dòng, không dấu cách trước tab trong thụt lề, không dòng trống cuối tệp."""
    fails = []
    for path, t in texts.items():
        base = os.path.basename(path)
        for no, line in enumerate(t.split("\n"), 1):
            if line != line.rstrip(" \t"):
                fails.append(f"{base}:{no}: khoảng trắng cuối dòng")
            if re.match(r"^\t* +\t", line):
                fails.append(f"{base}:{no}: dấu cách trước tab")
        if t.endswith("\n\n"):
            fails.append(f"{base}: dòng trống cuối tệp")
    return fails


def fmt(v):
    return repr(v)


def out(s=""):
    """In, bỏ khoảng trắng cuối mỗi dòng (A.0 chép nguyên văn đầu ra này; `git diff --check` phải sạch)."""
    print("\n".join(x.rstrip() for x in str(s).split("\n")))


# ---------------------------------------------------------------------------------------------
# Đột biến theo loại số (review Codex r4, r5): mỗi đột biến sửa sai có chủ đích MỘT chỗ của mô hình (hàm, bảng
# `STRUCTS`, hàm sinh bảng) hoặc MỘT chỗ của văn bản; bộ kiểm (ghim, phủ ghim, bảng sinh, quét bảng, số gắn neo,
# khoảng trắng) phải đỏ.

_ORIG = {"panel": panel, "sum_key": sum_key, "effect_ram_rows": effect_ram_rows,
         "refraction_decision": refraction_decision}


def _flow_with(i, **kw):
    """`FLOW_ITEMS` với mục `i` đổi `dlv` (bước giao) và/hoặc `uses` (bước dùng)."""
    name, kind, tok, dlv, uses, probes = FLOW_ITEMS[i]
    items = list(FLOW_ITEMS)
    items[i] = (name, kind, tok, kw.get("dlv", dlv), kw.get("uses", uses), probes)
    return tuple(items)


def _clip_to_no_empty(box, dst):
    """Bản cũ (trước review r4): không xử lý giao rỗng, trả hộp đảo biên."""
    return (max(box[0], 0), max(box[1], 0), min(box[2], dst[0]), min(box[3], dst[1]))


def _align8_inward(box, r):
    x0, y0, x1, y1 = box
    return (math.ceil((x0 - r) / 8) * 8, math.ceil((y0 - r) / 8) * 8, math.floor((x1 + r) / 8) * 8,
            math.floor((y1 + r) / 8) * 8)


def _panel_post(fix):
    def f(*a, **kw):
        p = _ORIG["panel"](*a, **kw)
        fix(p)
        return p
    return f


def _panel_no_refr_margin(box, dst, sigma_px, k=0, m_c=0, content=None):
    return _ORIG["panel"](box, dst, sigma_px, k, 0 if sigma_px >= 0.25 else m_c, content)


def _panel_old_name(box, dst, sigma_px, k=0, m_refr=0, content=None):
    """Bản trước review Codex r6: tham số tên `m_refr` (bảng ghi `m_Δ`)."""
    return _ORIG["panel"](box, dst, sigma_px, k, m_refr, content)


def _set(p, **kw):
    p.update(kw)


def _structs_with(name, fields):
    s = dict(STRUCTS)
    s[name] = fields
    return s


def _swap(fields, a, b):
    f = list(fields)
    i = [x[0] for x in f].index(a)
    j = [x[0] for x in f].index(b)
    f[i], f[j] = f[j], f[i]
    return f


MODEL_MUTANTS = [
    ("khoảng", "bỏ sai số giải mã sRGB (bản trước glass-model)", {"SRGB_DECODE_DELTA": 0.0}),
    ("khoảng", "`ε_q` 0,4 thay số đo khi ghi không trộn", {"INTERVAL_EPS_Q": INTERVAL_EPS_Q_REF}),
    ("khoảng", "cặp số của llvmpipe cho WARP",
     {"WARP_DECODE_DELTA": SRGB_DECODE_DELTA, "WARP_EPS_Q": INTERVAL_EPS_Q}),
    ("khoảng", "tham số trước khi đo cho WARP", {"WARP_DECODE_DELTA": 0.0, "WARP_EPS_Q": INTERVAL_EPS_Q_REF}),
    ("khoảng", "bảng giải mã từng mã bằng 0", {"SRGB_DECODE_MEASURED": (0.0,) * 256}),
    ("khoảng", "f16 trên llvmpipe ghi lệch ±1 ulp hai phía (cảnh (c) vượt 24)", {"HALF_LLVMPIPE": (1.02, 1.02)}),
    ("khoảng", "f16 trên WARP ghi lệch ±1 ulp hai phía (trần trước khi siết)", {"HALF_WARP": (1.02, 1.02)}),
    ("tổng", "target mờ 4 B mỗi texel (cách vẽ 8 bit đã bỏ)", {"BLUR_BPP": 4}),
    ("offset", "trường không căn theo align", {"_field_offset": lambda off, al: off}),
    ("offset", "BackdropParamsGlass: đổi chỗ anchor/count (cỡ 544 giữ)",
     {"STRUCTS": _structs_with("BackdropParamsGlass", _swap(STRUCTS["BackdropParamsGlass"], "anchor", "count"))}),
    ("offset", "ComposeParams: đổi chỗ mask_rect/mask_radii (cỡ không đổi)",
     {"STRUCTS": _structs_with("ComposeParams", _swap(STRUCTS["ComposeParams"], "mask_rect", "mask_radii"))}),
    ("cỡ", "cỡ struct không làm tròn lên align", {"_struct_size": lambda raw, al: raw}),
    ("cỡ", "FilterTail.params 21 ô (336 B)",
     {"STRUCTS": _structs_with("FilterTail", [("kinds", *V4), ("seeds", *V4), ("params", 336, 16)])}),
    ("cỡ", "BackdropParams.w_rows 4 hàng (64 B)",
     {"STRUCTS": _structs_with("BackdropParams", [("w_rows", 64, 16)] + STRUCTS["BackdropParams"][1:])}),
    ("tổng", "tổng byte bỏ B̂ (3a/3b)",
     {"panel": _panel_post(lambda p: p["path"] in ("3a", "3b") and _set(p, total=p["lvl"]))}),
    ("tổng", "tổng byte 3d bỏ X", {"panel": _panel_post(lambda p: p["path"] == "3d" and _set(p, total=p["bhat"]))}),
    ("tổng", "tổng byte mức đếm một target thay hai",
     {"panel": _panel_post(lambda p: p["path"] in ("3a", "3b") and _set(p, total=p["lvl"] // 2 + p["bhat"]))}),
    ("tổng", "cộng các ô bỏ ô cuối", {"sum_key": lambda ps, key: sum(p[key] for p in ps[:-1])}),
    ("diện tích", "giao rỗng không xử lý (clip_to cũ)", {"clip_to": _clip_to_no_empty}),
    ("diện tích", "Ŝ không cắt theo đích", {"clip_to": lambda box, dst: box}),
    ("diện tích", "align8 làm tròn vào trong", {"align8": _align8_inward}),
    ("diện tích", "A không cộng lề khúc xạ m_Δ", {"panel": _panel_no_refr_margin}),
    ("bảng", "X17: lề cột backdrop_read lệch 1 (hàm sinh bảng)", {"_x17_read_margin": lambda m: m - 1 if m else m}),
    ("then", "then tính trung gian bằng f32 (PG-22; QC của chủ dự án)", {"_cm_arith": f32r}),
    ("then", "then không kẹp kết quả (chỉ ép f32)", {"_then_clamp": lambda m: m}),
    ("then", "chuẩn hoá dấu số 0 trước khi ép f32 (bản fix5; review Codex r6)", {"_then_zero_sign": lambda m: m}),
    ("then", "hàm chuẩn hoá giữ −0 (PG-23)",
     {"normalize_color_matrix": lambda m: (list(CM_IDENTITY) if not all(math.isfinite(v) for v in m) else
                                           [min(P64, max(-P64, v)) for v in m])}),
    ("chuẩn hoá", "bỏ chuẩn hoá bevel +∞ khi dựng (chỉ NaN/âm, trần lúc vẽ; review Codex r5)",
     {"clamp_bevel": lambda b: 0.0 if b != b or b < 0 else b}),
    ("tên", "cột cull ghi `m_Δ` cho tham số m_c (bản fix5; review Codex r6)",
     {"CULL_INPUT_COLUMNS": (("σ px", "sigma_px"), ("`m_Δ`", "m_c"))}),
    ("tên", "tham số của panel mang tên cũ m_refr", {"panel": _panel_old_name}),
    ("tên", "m_Δ không cộng +1 ở σ 0 (dùng m_c làm m_Δ)", {"m_delta": lambda s, m: m}),
    ("API", "Effect::Backdrop công khai sớm ở bk2 (review Codex r6)",
     {"API_VARIANTS": dict(API_VARIANTS, Backdrop=("bk2", "bk2"))}),
    ("API", "Effect::Backdrop thêm vào Effect ở bk2, công khai coi như gl6 (không bước nội bộ)",
     {"API_VARIANTS": dict(API_VARIANTS, Backdrop=(None, "bk2"))}),
    ("API", "ColorMatrix, Noise công khai ở gl2", {"API_VARIANTS": dict(API_VARIANTS, ColorMatrix=("gl2", "gl2"),
                                                                         Noise=("gl2", "gl2"))}),
    ("API", "Refraction công khai cùng đợt gl6 (trước rf2)", {"API_VARIANTS": dict(API_VARIANTS,
                                                                                    Refraction=("rf2", "gl6"))}),
    ("API", "FrameStats::backdrops công khai ở bk2",
     {"API_ITEMS": {k: ("bk2" if "MAX_BACKDROPS" in k else v) for k, v in API_ITEMS.items()}}),
    ("API", "gl6 trước gl7 (công khai trước M-V3)",
     {"API_STEP_ORDER": ("bl9", "bk2", "gl2", "gl5", "gl6", "gl7", "rf2", "rf6")}),
    ("thang", "bước 1 chỉ k = 0 khi σ_b = 0 có khúc xạ (bản fix5; review Codex r6)",
     {"_step1_levels": lambda s, m: [0] if s < 0.25 and m > 0 else range(4)}),
    ("thang", "bỏ khúc xạ/backdrop trước khi hạ bậc E* (bước 1 chỉ k = 0 với mọi σ_b)",
     {"_step1_levels": lambda s, m: [0]}),
    ("thang", "backdrop σ_b > 0 không hạ theo k", {"backdrop_level": lambda s, k: 0}),
    ("luồng", "hồi quy r7: doctest đối chứng ở bk2 (Effect công khai giao ở bl9)",
     {"FLOW_ITEMS": _flow_with(0, uses={"bk2": DOCTEST_VIS, "gl2": DOCTEST_VIS, "gl6": DOCTEST_VIS, "rf2": DOCTEST_VIS})}),
    ("luồng", "hồi quy r7: FORCE_BACKDROP_SOLID giao ở bk9, dùng ở bk7, bk8",
     {"FLOW_ITEMS": _flow_with(2, dlv="bk9", uses={"bk7": None, "bk8": None, "gl3": None})}),
    ("luồng", "doctest mở rộng ở gl2 (gl2 merge được trước bl9)",
     {"FLOW_ITEMS": _flow_with(0, uses={"bk10": DOCTEST_VIS, "gl2": DOCTEST_VIS, "gl6": DOCTEST_VIS, "rf2": DOCTEST_VIS})}),
    ("luồng", "đổi bước giao: MAX_BACKDROPS giao ở bk5", {"FLOW_ITEMS": _flow_with(5, dlv="bk5", uses={
        "bk2": None, "bk9": "frame_stats_nine_backdrops", "gl6": None})}),
    ("luồng", "đổi bước dùng: DENY_SCENE_R dùng ở bk4 (trước bước giao bk5)",
     {"FLOW_ITEMS": _flow_with(4, uses={"bk4": "DENY_SCENE_R", "bk10": "DM-K", "gl3": None})}),
    ("luồng", "bỏ chuỗi tuần tự của WP-BACKDROP (chỉ cột Cần)", {"STEP_CHAINS": STEP_CHAINS[1:]}),
    ("luồng", "cột Cần của bk2 thêm bl9 trong mô hình (lệch văn bản)",
     {"STEP_NEEDS": dict(STEP_NEEDS, bk2=("bk0", "bl3", "bl9"))}),
    ("luồng", "bảng api xếp bk3 trước bk2", {"API_STEP_ORDER": ("bl9", "bk3", "bk2", "gl2", "gl5", "gl7", "gl6", "rf2",
                                                               "rf6")}),
    ("lề", "bỏ kiểm: m_c chỉ đổi `as i32` bão hoà (bản trước review Codex r7)",
     {"_margin_domain": lambda m, cl: min(m, I32_MAX)}),
    ("lề", "bỏ lùi: kẹp m_c ở PARAM_CLAMP_PX rồi vẫn chạy (bản fix7; review Codex r8)",
     {"_margin_domain": lambda m, cl: min(m, cl)}),
    ("lề", "kẹp lề vào `i32::MAX` thay `PARAM_CLAMP_PX`", {"PARAM_CLAMP_PX": I32_MAX}),
    ("RAM", "bỏ bản sao `public` khỏi byte cấp phát", {"effect_ram_rows": lambda: tuple(
        (s, e, ee, n, t - pb, 0) for s, e, ee, n, t, pb in _ORIG["effect_ram_rows"]())}),
    ("cull", "K-4 cũ: Ŝ = ∅ cull cả lớp, bỏ bóng tràn vào đích (review Codex r5)",
     {"panel": lambda box, dst, sig, k=0, m=0, content=None: _ORIG["panel"](box, dst, sig, k, m)}),
    ("cull", "Ŝ = ∅ mà nội dung thấy vẫn chụp B̂ (đếm backdrop)",
     {"panel": _panel_post(lambda p: p["path"] == "tràn" and _set(p, backdrops=1, segments=1))}),
]

# Đột biến văn bản có tên: (tệp, neo của khối, chuỗi cũ, chuỗi mới, nhãn). Mỗi cái phải làm bộ kiểm văn bản đỏ.
NAMED_MUTANTS = [
    (BACKDROP_MD, "| N-K2 |", "11.893.760 B (11,34 MiB)", "1 B (0 MiB)", "r3: N-K2 sửa thành 1 B (0 MiB)"),
    (GLASS_MD, "| `tail.params` | 208 |", "| 208 |", "| 209 |", "r4: BackdropParamsGlass tail.params 208 ⇒ 209"),
    (GLASS_MD, "`reach(σ_b) + 25`", "`reach(σ_b) + 25`", "`reach(σ_b) + 24`", "r5: X17 (2) backdrop_read +25 ⇒ +24"),
    (BACKDROP_MD, "| **bk2** |", "| `effect_entry_projection`,", "| `effect_variants_not_public_before_gl6`, "
     "`effect_entry_projection`,", "r7: doctest visibility trả về hàng bk2"),
    (BACKDROP_MD, "| **bk2** |", "| bk0, `bl3` | S |", "| bk0, `bl3`, `bl9` | S |", "r7: cột Cần của bk2 thêm bl9 (lệch mô hình)"),
]


def _run_patched(patches, fn):
    g = globals()
    old = {k: g[k] for k in patches}
    g.update(patches)
    try:
        return fn()
    finally:
        g.update(old)


def doc_fails(texts, r, items):
    """Mọi kiểm của văn bản: bảng sinh, quét bảng viết tay, số gắn neo, khoảng trắng."""
    return (check_tables(texts, r) + check_hand_tables(texts) + check_docs(texts, items) + check_whitespace(texts)
            + check_flow_text(texts) + check_step_refs(texts) + check_test_api(texts) + check_test_names(texts))


def _model_fails(texts):
    r = compute()
    fails = (check_pinned(r) + check_pin_coverage(r) + check_api_rules() + check_flow_rules() + check_margin_rules()
             + check_param_names(texts) + check_flow_text(texts) + check_step_refs(texts) + check_test_api(texts)
             + check_test_names(texts)
             + check_tables(texts, r))
    if not fails:
        fails = check_docs(texts, doc_spec(r))
    return fails


def _named_mutant(texts, path, anchor, old, new):
    blk = [x for x in blocks(texts[path]) if not x[3] and anchor in texts[path][x[1]:x[2] + 1]]
    assert len(blk) == 1 and old in texts[path][blk[0][1]:blk[0][2] + 1], (anchor, old)
    a, z = blk[0][1], blk[0][2] + 1
    mutated = dict(texts)
    mutated[path] = texts[path][:a] + texts[path][a:z].replace(old, new, 1) + texts[path][z:]
    return mutated


def scan_mutants(texts):
    """Đột biến của quét bảng và khoảng trắng: (tên, texts đột biến, miễn bảng dùng)."""
    b = texts[BACKDROP_MD]
    yield "bảng số mới viết tay (chưa sinh, chưa miễn)", dict(texts, **{BACKDROP_MD: b + "\n| Ca | byte |\n|---|---|\n| X | 1 |\n"}), None
    k0 = next(iter(TABLE_EXEMPT))
    yield "bỏ một mục miễn bảng", texts, {k: v for k, v in TABLE_EXEMPT.items() if k != k0}
    yield "miễn bảng không lý do", texts, {**TABLE_EXEMPT, k0: ("", None)}
    i = b.index("| K-5 |")
    yield "ô thuần số trong bảng miễn (D-K)", dict(texts, **{BACKDROP_MD: b[:i] + "| K-9 | 12.345 | x |\n" + b[i:]}), None
    i = b.index("\n", b.index("| K-5 |"))
    yield "khoảng trắng cuối dòng", dict(texts, **{BACKDROP_MD: b[:i] + " " + b[i:]}), None


# Số đếm của bộ kiểm (không phải số của kế hoạch), ghim để không đổi im lặng (glassplan-fix10). Đổi số nào thì ghi lý do ở
# đây và ở A.0. Lý do của các số fix10 (review Codex r10):
# - tên API: bộ trích thấy cả `ident(..)` và `a::b` chữ thường, nên thêm chín tên đăng ký (19 ⇒ 28); số tên lạ phải bằng 0.
# - "đột biến tên API" 32 ⇒ 284: 210 (bảy dạng tên lạ × 30 hàng bước) + 22 (bỏ từng đăng ký đang dùng) + 1 (hồi quy r10) + 19
#   (chỗ nêu mới đổi thành tên giao muộn hơn). "ca lề ngoài miền" 9: số ca của `MARGIN_CASES` mà oracle fix9 không chạy.
# - "đột biến khúc xạ" 15 ⇒ 32: mười sáu đột biến trường (3b bảy, 3a năm, 3d bốn), một đột biến nguồn (oracle bỏ so trường).
# - "đột biến lề" 3 ⇒ 5: ngoài miền ⇒ bước 3 (một ca, mọi ca). "đột biến nguồn" 0 ⇒ 3: tên cấp mô-đun gán hai lần.
COUNT_PINNED = {
    "chỗ nêu tên API": 42, "tên API khác nhau": 22, "tên API đăng ký": 28, "tên API lạ": 0,
    "đột biến tên API": 284, "đột biến lề": 5, "đột biến khúc xạ": 32, "đột biến nguồn": 3,
    "ca lề ngoài miền": 9,
}


def main(argv):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    r = compute()
    if "--tables" in argv or "--layouts" in argv:  # in khối sinh để chép vào kế hoạch (không ghi tệp)
        for kind, name in GENERATED:
            out(f"{GENERATED[(kind, name)][0]}:\n{render_block(kind, name, r)}\n")
        return 0
    for k, v in r.items():
        out(f"{k} = {fmt(v)}")
    if "--check" not in argv:
        return 0
    texts = {}
    for path in (BACKDROP_MD, GLASS_MD):
        with open(path, encoding="utf-8") as f:
            texts[path] = f.read()
    with open(os.path.abspath(__file__), encoding="utf-8") as f:
        own = f.read()
    items = doc_spec(r)
    fails = (check_pinned(r) + check_pin_coverage(r) + check_api_rules() + check_flow_rules() + check_margin_rules()
             + check_param_names(texts) + doc_fails(texts, r, items)
             + check_whitespace({__file__: own}) + oracle_source_fails(own) + duplicate_name_fails(own))
    refr_fails, n_states, n_run, refr_paths = check_refraction_reads()
    fails += refr_fails
    out(f"KHÚC XẠ vét cạn: {n_states} trạng thái (hằng nhỏ: clamp {REFR_ENUM_CLAMPS}, giới hạn {REFR_ENUM_LIMS}), "
        f"{n_run} khúc xạ chạy có dịch chuyển, đường gặp: {', '.join(sorted(refr_paths))}")
    # Mỗi lớp quyết định của thang phải xảy ra trên lưới (review Codex r9: bước 2 vì cạnh, bước 3 khi dịch 0, bước 3
    # sau lùi vì miền).
    for need in ("1:3a", "1:3b", "1:3d", "2:3c:miền", "2:3b:miền", "2:3c", "2:3b", "3:—", "3:—:miền", "3:—:dịch0"):
        if need not in refr_paths:
            fails.append(f"vét cạn khúc xạ không gặp đường {need}")
    n_refs = sum(len(row_step_refs(s, line)) for s, (_b, line) in step_rows(texts).items())
    out(f"THAM CHIẾU bước tự trích: {n_refs} chỗ nêu trong {len(step_rows(texts))} hàng bước, "
        f"{len(STEP_REF_EXEMPT)} miễn có lý do")
    _f, n_specs, n_api, api_seen, n_eff, n_entry = test_api_scan(texts)
    out(f"API TRONG TEST tự trích: {n_specs} đặc tả test trong cột test của {len(step_rows(texts))} hàng bước, "
        f"{n_api} chỗ nêu tên API ({len(api_seen)} tên khác nhau, {len(TEST_API)} tên đăng ký, "
        f"{len(api_seen - set(TEST_API))} tên lạ); {n_eff} đặc tả dùng "
        f"accessor loại `Effect`, {n_entry} loại `EffectEntry`")
    heads = test_heads(texts)
    out(f"TÊN TEST: {len(heads)} đặc tả có tên trong cột test của {len(step_rows(texts))} hàng bước, "
        f"{len({n for _s, n in heads})} tên khác nhau; tên dùng chung có miễn: {len(TEST_NAME_SHARED)}")
    meas = [x for x in FLOW_ITEMS if x[3] in MEASURE_STEPS]
    out(f"KẾT QUẢ ĐO: {len(meas)} mục của {', '.join(MEASURE_STEPS)}, {sum(len(x[4]) for x in meas)} cặp (kết quả, "
        f"bước dùng), mọi bước dùng là hậu duệ của bước đo (luật giao/dùng)")
    # Đột biến: bộ kiểm phải đỏ với từng sửa sai có chủ đích (trong bộ nhớ, không ghi tệp).
    survived, doc_total = [], 0
    for name, mutated in doc_mutants(texts, items):
        doc_total += 1
        if not check_docs(mutated, items):
            survived.append(f"văn bản {name}")
    doc_killed = doc_total - len(survived)
    named_killed = 0
    for path, anchor, old, new, label in NAMED_MUTANTS:
        caught = doc_fails(_named_mutant(texts, path, anchor, old, new), r, items)
        if caught:
            named_killed += 1
            out(f"ĐỘT BIẾN có tên ({label}): bị bắt, {len(caught)} lỗi, đầu: {caught[0][:100]}")
        else:
            survived.append(f"có tên: {label}")
    pin_killed = 0
    for k in PINNED:
        rr = dict(r)
        rr[k] = _perturb(r[k])
        if check_pinned(rr):
            pin_killed += 1
        else:
            survived.append(f"ghim {k}")
    # Đột biến theo ô của mọi bảng sinh: số bị bắt phải bằng số ô có chữ số.
    per_table = {}
    for tname, desc, mutated in table_cell_mutants(texts):
        cell = per_table.setdefault(tname, [0, 0])
        cell[1] += 1
        if check_tables(mutated, r):
            cell[0] += 1
        else:
            survived.append(f"ô bảng sinh {tname}: {desc}")
    if set(per_table) != {f"{k}:{n}" for k, n in GENERATED}:
        fails.append(f"đột biến ô không phủ mọi bảng sinh: {sorted(per_table)}")
    # Đột biến theo loại.
    cats = {c: [0, 0] for c in ("offset", "cỡ", "tổng", "diện tích", "bảng", "cull", "chuẩn hoá", "then", "tên", "thang", "API",
                                "luồng", "khoảng", "tham chiếu", "tên API", "tên test", "lề", "khúc xạ", "RAM", "phủ ghim", "quét",
                                "nguồn")}

    def tally(cat, name, caught):
        cats[cat][1] += 1
        if caught:
            cats[cat][0] += 1
        else:
            survived.append(f"{cat}: {name}")

    for cat, name, patches in MODEL_MUTANTS:
        caught = _run_patched(patches, lambda: _model_fails(texts))
        tally(cat, f"mô hình: {name}", caught)
        out(f"ĐỘT BIẾN mô hình [{cat}] {name}: " + (f"bị bắt, {len(caught)} lỗi, đầu: {caught[0][:60]}" if caught
                                                    else "SỐNG"))
    for name, step, needs in MEASURE_EDGE_MUTANTS:  # luật giao/dùng (không phải so văn bản) phải đỏ ở mục kết quả đo
        caught = [f for f in _run_patched({"STEP_NEEDS": dict(STEP_NEEDS, **{step: needs})}, check_flow_rules)
                  if "D-" in f]
        tally("luồng", name, caught)
        out(f"ĐỘT BIẾN luồng: {name}: " + (f"bị bắt, {len(caught)} lỗi, đầu: {caught[0][:90]}" if caught else "SỐNG"))
    # QC của chủ dự án (Q-G12): đột biến "then bằng f32" phải đỏ ĐÚNG ở ca 2^64 × 2^64 (hàng đầu của `cm_then_cases`).
    r32 = _run_patched({"_cm_arith": f32r}, compute)
    pg22 = r32["cm_then_cases"][0]
    if pg22 != PINNED["cm_then_cases"][0]:
        out(f"ĐỘT BIẾN PG-22 (then bằng f32) ở ca 2^64 × 2^64: đỏ, r[0][0] = {pg22[1]} thay "
            f"{PINNED['cm_then_cases'][0][1]} (trung gian f32 {pg22[2]})")
    else:
        survived.append("PG-22 ở ca 2^64 × 2^64")
    for k in PINNED:
        tally("phủ ghim", f"bỏ ghim {k}", check_pin_coverage(r, {x: v for x, v in PINNED.items() if x != k}))
    tally("phủ ghim", "kết quả mới không ghim", check_pin_coverage(dict(r, khoa_moi_chua_ghim=1)))
    k0 = next(iter(PINNED))
    tally("phủ ghim", "miễn không lý do", check_pin_coverage(r, {x: v for x, v in PINNED.items() if x != k0}, {k0: ""}))
    for name, mutated, exempt in scan_mutants(texts):
        caught = check_hand_tables(mutated, exempt) + check_whitespace(mutated)
        tally("quét", name, caught)
        out(f"ĐỘT BIẾN quét: {name}: " + (f"bị bắt: {caught[0][:80]}" if caught else "SỐNG"))
    # Tham chiếu tự trích (review Codex r8): đột biến tự động mọi (hàng, bước không tổ tiên) và hồi quy r8.
    n_ref_mut, ref_survived = step_ref_mutants(texts)
    cats["tham chiếu"][1] += n_ref_mut
    cats["tham chiếu"][0] += n_ref_mut - len(ref_survived)
    survived += ref_survived
    for name, mutated, patches, (step, must), must_old_green in step_ref_regressions(texts):
        caught = _run_patched(patches, lambda: check_step_refs(mutated))
        old = _run_patched(patches, lambda: check_flow_rules() + check_flow_text(mutated))
        hit = [f for f in caught if f"mà {must} không là tổ tiên của {step} trong" in f]
        tally("tham chiếu", name, hit and not (must_old_green and old))
        out(f"ĐỘT BIẾN tham chiếu: {name}: " + (f"bị bắt: {hit[0][:90]}" if hit else "SỐNG")
            + (f"; kiểm giao/dùng cũ: {'đỏ' if old else 'xanh (không thấy)'}"))
    # Tên API trong đặc tả test (review Codex r9): đột biến tự động và hồi quy r9.
    n_api_mut, api_survived = test_api_mutants(texts)
    cats["tên API"][1] += n_api_mut
    cats["tên API"][0] += n_api_mut - len(api_survived)
    survived += api_survived
    for name, mutated, step in test_api_regressions(texts):
        hit = [f for f in check_test_api(mutated) if f": hàng {step}," in f and "chỉ phần tử `Effect`" in f]
        old = check_flow_rules() + check_flow_text(mutated) + check_step_refs(mutated)
        tally("tên API", name, hit and not old)
        out(f"ĐỘT BIẾN tên API: {name}: " + (f"bị bắt: {hit[0][:110]}" if hit else "SỐNG")
            + f"; kiểm giao/dùng và tham chiếu của fix8: {'đỏ' if old else 'xanh (không thấy)'}")
    # Tên lạ (review Codex r10): mọi dạng ở mọi hàng, bỏ từng đăng ký; phản ví dụ r10 phải lọt qua biểu thức của fix9.
    n_unk_mut, unk_survived = unknown_api_mutants(texts)
    cats["tên API"][1] += n_unk_mut
    cats["tên API"][0] += n_unk_mut - len(unk_survived)
    survived += unk_survived
    r10_form = f"`{UNKNOWN_API_FORMS[0][0]}`"
    new10, old10 = spec_api_names(r10_form), _run_patched({"TEST_API_RE": TEST_API_RE_FIX9}, lambda: spec_api_names(r10_form))
    tally("tên API", f"hồi quy r10: {r10_form}", new10 == [UNKNOWN_API_FORMS[0][1]] and not old10)
    out(f"ĐỘT BIẾN tên API: hồi quy r10: {r10_form}: trích {new10}, biểu thức fix9 trích {old10}; tên lạ: "
        f"{n_unk_mut - len(unk_survived)}/{n_unk_mut} bị bắt ({len(UNKNOWN_API_FORMS)} dạng ở mỗi hàng, bỏ từng đăng ký)")
    # Tên test duy nhất (review Codex r9, nhỏ): đột biến tự động, hồi quy r9 (hàng `rf2` của fix8), miễn không lý do.
    n_name_mut, name_survived = test_name_mutants(texts)
    cats["tên test"][1] += n_name_mut
    cats["tên test"][0] += n_name_mut - len(name_survived)
    survived += name_survived
    g9 = texts[GLASS_MD]
    new9 = "`Refraction`), `refraction_thickness_clamp_monotone`"
    assert g9.count(new9) == 1, "hàng rf2 đổi: sửa ca hồi quy tên test r9"
    hit = [f for f in check_test_names(dict(texts, **{GLASS_MD: g9.replace(
        new9, "`Refraction`), `refraction_ctor_clamps`, `refraction_thickness_clamp_monotone`")})) if "refraction_ctor_clamps" in f]
    tally("tên test", "hồi quy r9: refraction_ctor_clamps hai lần ở rf2", hit)
    out("ĐỘT BIẾN tên test: hồi quy r9 (rf2 bản fix8): " + (f"bị bắt: {hit[0]}" if hit else "SỐNG"))
    tally("tên test", "miễn tên test không lý do", check_test_names(texts, {k: "" for k in TEST_NAME_SHARED}))
    r9_names = {x[0] for x in REFRACT_R9_MUTANTS}
    for name, patches, case in REFRACT_MUTANTS:
        caught = refract_mutant_fails(patches, case)
        old = (refract_mutant_fails(dict(patches, refraction_read_oracle=_refraction_read_oracle_fix8), case)
               if name in r9_names else [])
        tally("khúc xạ", name, caught and (name not in r9_names or bool(old) == R9_FIX8_SEES[name]))
        out(f"ĐỘT BIẾN khúc xạ: {name}: " + (f"bị bắt: {caught[0][:110]}" if caught else "SỐNG")
            + (f"; oracle fix8: {'đỏ' if old else 'xanh (không thấy)'}" if name in r9_names else "")
            + ("" if name not in r9_names or bool(old) == R9_FIX8_SEES[name] else " (khác R9_FIX8_SEES)"))
    # Oracle khúc xạ (review Codex r9): ca hồi quy (phản ví dụ của r9) và đột biến nguồn (luật không `return` sớm).
    for name, box, dst, sig, raw, sc, lim, clamp, bad, want in oracle_regressions():
        caught = refraction_read_oracle(box, dst, sig, raw, sc, bad, lim, clamp)
        good = refraction_decision(box, dst, sig, _plan_dmax(raw), sc, lim, clamp)
        good_ok = good[0] == want and not refraction_read_oracle(box, dst, sig, raw, sc, good, lim, clamp)
        old = _refraction_read_oracle_fix8(box, dst, sig, raw, sc, bad, lim, clamp)
        tally("khúc xạ", f"hồi quy {name}", caught and good_ok and not old)
        out(f"ĐỘT BIẾN khúc xạ: hồi quy {name}: " + (f"bị bắt: {caught[0][:100]}" if caught else "SỐNG")
            + f"; quyết định thật: bước {good[0]} ({'oracle xanh' if good_ok else 'SAI'}); oracle fix8: "
            + ("đỏ" if old else "xanh (không thấy)"))
    for name, msrc in oracle_source_mutants(own):
        caught = oracle_source_fails(msrc)
        mut = oracle_from_source(msrc)
        missed = sum(not mut(box, dst, sig, raw, sc, bad, lim, clamp)
                     for _n, box, dst, sig, raw, sc, lim, clamp, bad, _w in oracle_regressions())
        tally("khúc xạ", f"nguồn: {name}", caught)
        out(f"ĐỘT BIẾN khúc xạ: nguồn: {name}: " + (f"bị bắt: {caught[0][:90]}" if caught else "SỐNG")
            + f"; oracle đột biến bỏ lọt {missed}/3 ca hồi quy r9")
    # Ca lề vượt miền (review Codex r10): cả oracle (thang) lẫn so đường của `check_margin_rules` phải đỏ ở mọi ca bị sửa.
    n_out = sum(refraction_margin_px(d, s) is None for _n, d, s, _sig in MARGIN_CASES)
    for name, only, want in MARGIN_DOMAIN_MUTANTS:
        f = _run_patched({"refraction_decision": _dec_out_of_domain_step3(only)}, check_margin_rules)
        by_oracle = [x for x in f if x.startswith("thang khúc xạ: mô hình chọn bước 3")]
        by_path = [x for x in f if x.endswith("ngoài miền mà đường bước 3")]
        need = n_out if want is None else want
        tally("lề", name, len(by_oracle) == len(by_path) == need)
        out(f"ĐỘT BIẾN lề: {name}: oracle đỏ {len(by_oracle)}/{need}, so đường đỏ {len(by_path)}/{need} ca"
            + (f", đầu: {by_oracle[0][:80]}" if by_oracle else ""))
    # Từng trường của panel đã chọn (review Codex r10); oracle bỏ phép so trường (bản fix9) phải bỏ lọt mọi ca.
    fix9_oracle = oracle_from_source(_mutate_fn(own, "refraction_read_oracle", "if got != exp:", "if False:"))
    n_field = n_field_missed = 0
    for name, args, good, bad, label, lim, clamp in oracle_field_mutants():
        caught = [f for f in refraction_read_oracle(*args, bad, lim, clamp) if f"trường {label} của" in f]
        good_ok = not refraction_read_oracle(*args, good, lim, clamp)
        old = fix9_oracle(*args, bad, lim, clamp)
        n_field, n_field_missed = n_field + 1, n_field_missed + (not old)
        tally("khúc xạ", name, caught and good_ok)
        out(f"ĐỘT BIẾN khúc xạ: {name} (giới hạn {lim}): " + (f"bị bắt: {caught[0][:80]}" if caught else "SỐNG")
            + f"; quyết định thật: {'oracle xanh' if good_ok else 'SAI'}; oracle bỏ so trường: "
            + ("đỏ" if old else "xanh (không thấy)"))
    tally("khúc xạ", "nguồn: oracle bỏ so từng trường", n_field_missed == n_field)
    out(f"ĐỘT BIẾN khúc xạ: nguồn: oracle bỏ so từng trường: bỏ lọt {n_field_missed}/{n_field} đột biến trường")
    for name, msrc, must in duplicate_name_mutants(own):  # review Codex r10
        caught = [f for f in duplicate_name_fails(msrc) if f"mô-đun {must} gán" in f]
        tally("nguồn", name, caught)
        out(f"ĐỘT BIẾN nguồn: {name}: " + (f"bị bắt: {caught[0]}" if caught else "SỐNG"))
    for name, exempt in (("miễn không lý do", {k: "" for k in STEP_REF_EXEMPT}),
                         ("miễn thừa cho tổ tiên", {**STEP_REF_EXEMPT, ("gl7", "gl5", "`gl5`"): "thử"})):
        tally("tham chiếu", name, check_step_refs(texts, exempt))
    counts = {"chỗ nêu tên API": n_api, "tên API khác nhau": len(api_seen), "tên API đăng ký": len(TEST_API),
              "tên API lạ": len(api_seen - set(TEST_API)), "ca lề ngoài miền": n_out,
              **{f"đột biến {c}": cats[c][1] for c in ("tên API", "lề", "khúc xạ", "nguồn")}}
    out("SỐ ĐẾM bộ kiểm (ghim ở `COUNT_PINNED`): " + "; ".join(f"{k} {v}" for k, v in counts.items()))
    fails += [f"số đếm bộ kiểm {k}: chạy {counts.get(k)} != ghim {COUNT_PINNED.get(k)}"
              for k in sorted(set(counts) | set(COUNT_PINNED)) if counts.get(k) != COUNT_PINNED.get(k)]
    cat_total = sum(t for _c, t in cats.values())
    cell_total = sum(t for _k, t in per_table.values())
    out(f"ĐỘT BIẾN: văn bản {doc_killed}/{doc_total} bị bắt; có tên {named_killed}/{len(NAMED_MUTANTS)}; "
        f"ghim {pin_killed}/{len(PINNED)}")
    out("ĐỘT BIẾN theo ô bảng sinh: " + "; ".join(f"{k} {c}/{t}" for k, (c, t) in sorted(per_table.items())))
    out("ĐỘT BIẾN theo loại: " + "; ".join(f"{c} {k}/{t}" for c, (k, t) in cats.items()))
    for s in survived:
        fails.append(f"đột biến sống: {s}")
    if fails:
        for f in fails:
            out(f"FAIL {f}")
        out(f"MODEL FAIL: {len(fails)} lỗi")
        return 1
    n_hand = sum(1 for t in texts.values() for _l, _k, body in hand_tables(t)
                 if any(re.search(r"\d", c) for row in body for c in row))
    out(f"MODEL OK: {len(r)} kết quả ({len(PINNED)} ghim, {len(PIN_EXEMPT)} miễn), {len(GENERATED)} bảng sinh "
        f"({cell_total} ô số), {n_hand} bảng viết tay có số đều miễn có lý do, {len(items)} mục số gắn neo "
        f"({len({(p, a) for p, a, _v, _n in items})} neo), {len(MUST_NOT_CONTAIN)} chuỗi sai cũ vắng, "
        f"{doc_total + len(NAMED_MUTANTS) + len(PINNED) + cell_total + cat_total} đột biến đều bị bắt")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
