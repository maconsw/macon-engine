"""Chốt `ε_M` của WP-LAYER b5 (`changes/WP-LAYER.md` 6.1) bằng phép tính trên CPU, TRƯỚC mọi test GPU có hình.

`ε_M(D)` = số lớn hơn trong hai số dưới, làm tròn LÊN một chữ số có nghĩa, trên các pixel ở dải mép (nới 1 px) của hình
nằm trong miền `[0, D]` px mỗi trục:
- 2 × sai số lớn nhất của `M` khi tính `f32` so với `f64` (luật của 6.1);
- sai số `f32` đó cộng sai số xấu nhất mà WGSL cho phép ở `length` (`LENGTH_ULP`: `inverseSqrt` 2 ULP, phép chia 2,5 ULP,
  `dot` và phép nhân 1 ULP).
 Đường `f32` theo đúng thứ tự phép toán của mã:
- CPU (`clip_px`): `x, y, w, h, r` (dp, `f32`) nhân `scale`, mỗi tích làm tròn một lần; trừ gốc nguyên `g` của target cha;
- WGSL (`shape_mask`, `shape_distance` trong `gpu/filter.wgsl`): nửa cạnh, tâm, `|p| − nửa cạnh + r`, `length`, trừ `r`, kẹp.
Đường `f64` là `layer_ref::RoundedBox` trên cùng các số dp `f32` (đổi sang `f64` chính xác).

Dùng: python eps_mask.py            in bảng
      python eps_mask.py --check    thoát 1 nếu số đã chốt (`CHOSEN`) không còn đúng luật trên
"""
import math
import sys

import numpy as np

F = np.float32
SEED = 0x4D41534B
CASES = 4_000_000
LENGTH_ULP = 5.5
# Miền (px) -> `ε_M` đã chốt. Miền 256: mọi cảnh của test b5 (`layer_ref::EPS_M`). Miền 8.192: cạnh đích lớn nhất.
CHOSEN = {256: 7e-5, 8192: 2e-3}


def mask32(p, rect, r):
    half = rect[2:] * F(0.5)
    local = p - (rect[:2] + half)
    q = np.abs(local) - half + r
    a = np.maximum(q, F(0))
    length = np.sqrt(a[0] * a[0] + a[1] * a[1])
    d = length + np.minimum(np.maximum(q[0], q[1]), F(0)) - r
    assert d.dtype == np.float32
    return np.clip(F(0.5) - d, F(0), F(1)), length


def mask64(p, rect, r):
    c = rect[:2] + 0.5 * rect[2:]
    q = np.abs(p - c) - 0.5 * rect[2:] + r
    a = np.maximum(q, 0.0)
    d = np.hypot(a[0], a[1]) + np.minimum(np.maximum(q[0], q[1]), 0.0) - r
    return np.clip(0.5 - d, 0.0, 1.0), d


def sweep(domain, rng, n):
    """(sai số `f32` lớn nhất, tổng xấu nhất với `length` của WGSL, số điểm trong dải)."""
    scale = rng.choice(np.array([1, 1.25, 1.5, 2, 3], dtype=F), n)
    fresh = rng.random(n) < 0.5
    scale = np.where(fresh, rng.uniform(0.5, 4, n).astype(F), scale)
    side = domain / scale.astype(float)
    # Cạnh từ 1 px tới cả miền, dày ở cỡ nhỏ; hình nằm trọn trong miền.
    wh = np.exp(rng.uniform(np.log(1.0), np.log(domain), (2, n))) / scale
    xy = rng.random((2, n)) * np.maximum(side - wh, 0)
    r = rng.random(n) * wh.min(0) / 2
    r = np.where(rng.random(n) < 0.2, wh.min(0) / 2, r)
    rect_dp = np.concatenate([xy, wh]).astype(F)
    r_dp = np.minimum(r.astype(F), rect_dp[2:].min(0) / F(2))
    s64 = scale.astype(float)
    rect64, r64 = rect_dp.astype(float) * s64, r_dp.astype(float) * s64
    # Một điểm trên mép (cung góc hoặc cạnh thẳng), lệch tới 1 px theo pháp tuyến, rồi về tâm pixel chứa nó.
    angle = rng.random(n) * np.pi / 2
    corner = rng.integers(0, 2, (2, n)) * 2 - 1
    direction = np.stack([np.cos(angle), np.sin(angle)])
    half = rect64[2:] / 2
    at = half - r64 + direction * (r64 + rng.uniform(-1, 1, n))
    slide = rng.random(n) < 0.3
    axis = rng.integers(0, 2, n)
    for k in (0, 1):
        on = slide & (axis == k)
        at[k] = np.where(on, half[k] + rng.uniform(-1, 1, n), at[k])
        at[1 - k] = np.where(on, rng.random(n) * (half[1 - k] - r64), at[1 - k])
    p = np.floor(rect64[:2] + half + corner * at) + 0.5
    origin = np.floor(rng.random((2, n)) * np.maximum(rect64[:2], 0)) * (rng.random(n) < 0.5)
    rect32 = np.concatenate([rect_dp[:2] * scale - origin.astype(F), rect_dp[2:] * scale])
    m32, length = mask32((p - origin).astype(F), rect32, r_dp * scale)
    m64, d64 = mask64(p, rect64, r64)
    band = np.abs(d64) < 0.5 + 1
    error = np.abs(m32.astype(float) - m64)[band]
    allowed = (error + LENGTH_ULP * np.spacing(length)[band]) * (np.abs(d64[band]) < 0.51)
    return error.max(), allowed.max(), int(band.sum())


def round_up(v):
    unit = 10.0 ** math.floor(math.log10(v))
    return math.ceil(v / unit) * unit


def main():
    ok = True
    for domain in (256, 1024, 8192):
        rng = np.random.default_rng(SEED + domain)
        parts = [sweep(domain, rng, CASES // 8) for _ in range(8)]
        error, allowed = max(p[0] for p in parts), max(p[1] for p in parts)
        chosen = CHOSEN.get(domain)
        line = f"D={domain} điểm={sum(p[2] for p in parts)} sai_số_f32={error:.3e} x2={2 * error:.3e} "
        line += f"xấu_nhất_WGSL={allowed:.3e} chốt={chosen}"
        if chosen is not None:
            good = math.isclose(round_up(max(2 * error, allowed)), chosen, rel_tol=1e-9)
            ok &= good
            line += " ĐẠT" if good else " KHÔNG ĐẠT"
        print(line)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    code = main()
    sys.exit(code if "--check" in sys.argv else 0)
