"""Chốt `ε_M` của WP-LAYER b5 (`changes/WP-LAYER.md` 6.1) bằng phép tính trên CPU, TRƯỚC mọi test GPU có hình.

`ε_M` (`CHOSEN`) đã chốt trước khi có số GPU và KHÔNG đổi nữa. Lúc chốt, script này lấy sai số của `length` là 5,5 ULP; số
đó thiếu (b5b): cận đúng theo WGSL là 8,5 ULP. Vì vậy script nay kiểm `ε_M` đã chốt trong giới hạn áp dụng `LIMITS`, không
chọn lại nó.

Trên các pixel ngẫu nhiên ở dải mép của hình nằm trong miền `[0, D]` px mỗi trục, theo `length` nhỏ hơn 32, 64... px (ở dải
mép, `length` cách bán kính góc dưới 0,51 px):
- `f32`: sai số lớn nhất của `M` tính `f32` so với `f64`; luật của 6.1 nhân 2;
- `length`: sai số của mọi phép khác khi làm tròn gần nhất, cộng `LENGTH_ULP` ULP của `length`;
- `mọi phép`: cột trước, cộng 1 ULP cho mỗi phép cộng, trừ không chính xác (WGSL chỉ đòi một trong hai số kề).
WGSL (mục "Floating Point Accuracy"): `inverseSqrt` 2 ULP, phép chia 2,5 ULP, `length` theo `sqrt(dot)`, `sqrt` theo
`1 / inverseSqrt`. Đổi về ULP của `length` khi phần định trị của nó gần 2 (ca xấu nhất: sai số tương đối `2⁻²³` là 2 ULP):
`inverseSqrt` 2 × 2 = 4; phép chia 2,5; `dot` (nhân rồi cộng, mỗi phép `2⁻²³`, căn chia đôi) 2. Tổng 8,5.

Đường `f32` theo đúng thứ tự phép toán của mã:
- CPU (`clip_px`): `x, y, w, h, r` (dp, `f32`) nhân `scale`, mỗi tích làm tròn một lần; trừ gốc nguyên `g` của target cha;
- WGSL (`shape_mask`, `shape_distance` trong `gpu/filter.wgsl`): nửa cạnh, tâm, `|p| − nửa cạnh + r`, `length`, trừ `r`, kẹp.
Đường `f64` là `layer_ref::RoundedBox` trên cùng các số dp `f32` (đổi sang `f64` chính xác). Quét ngẫu nhiên: số trong bảng là
giá trị lớn nhất gặp được, không phải cận chứng minh.

Dùng: python eps_mask.py            in bảng
      python eps_mask.py --check    thoát 1 nếu số đã chốt không đúng trong giới hạn áp dụng
"""
import sys

import numpy as np

F = np.float32
SEED = 0x4D41534B
CASES = 4_000_000
LENGTH_ULP = 8.5
# Miền (px) -> `ε_M` đã chốt. Miền 256: mọi cảnh của test b5 (`layer_ref::EPS_M`). Miền 8.192: cạnh đích lớn nhất.
CHOSEN = {256: 7e-5, 8192: 2e-3}
# Miền -> `length` (px) phải nhỏ hơn số này thì cột `length` không quá `ε_M` đã chốt.
LIMITS = {256: 64, 8192: 2048}
STEPS = (32, 64, 128, 512, 1024, 2048, 4096)


def ulp(v):
    return np.spacing(np.abs(v)).astype(float)


def slack(exact, got):
    """Khoảng thêm (ULP của `got`) khi phép toán không chính xác: WGSL cho trả số kề ở phía kia."""
    return np.where(exact != got.astype(float), ulp(got), 0.0)


def mask32(p, rect, r):
    """`(M, sai số thêm của length, sai số thêm của các phép cộng trừ, length)`; `M` tính với `length` chính xác ở cột hai."""
    half = rect[2:] * F(0.5)
    center = rect[:2] + half
    local = p - center
    side = np.abs(local) - half
    q = side + r
    a = np.maximum(q, F(0))
    length = np.sqrt(a[0] * a[0] + a[1] * a[1])
    inner = np.minimum(np.maximum(q[0], q[1]), F(0))
    d = length + inner - r
    half_minus = F(0.5) - d
    assert d.dtype == np.float32
    m = np.clip(half_minus, F(0), F(1))
    exact = np.hypot(a[0].astype(float), a[1].astype(float))
    m_exact = np.clip(0.5 - (exact + inner - r.astype(float)), 0.0, 1.0)
    # Sai số của tâm và của `q` đi vào khoảng cách theo pháp tuyến; ở cạnh thẳng là trục có `q` lớn hơn.
    axis = (slack(rect[:2].astype(float) + half, center) + slack(p.astype(float) - center, local)
            + slack(np.abs(local).astype(float) - half, side) + slack(side.astype(float) + r, q))
    corner = (a[0] * axis[0] + a[1] * axis[1]) / np.maximum(exact, 1e-9)
    ops = np.where((q > 0).all(0), corner, np.where(q[0] > q[1], axis[0], axis[1]))
    ops += slack((length + inner).astype(float) - r, d) + slack(0.5 - d.astype(float), half_minus)
    return m, m_exact, ops, length


def mask64(p, rect, r):
    c = rect[:2] + 0.5 * rect[2:]
    q = np.abs(p - c) - 0.5 * rect[2:] + r
    a = np.maximum(q, 0.0)
    d = np.hypot(a[0], a[1]) + np.minimum(np.maximum(q[0], q[1]), 0.0) - r
    return np.clip(0.5 - d, 0.0, 1.0), d


def sweep(domain, rng, n):
    """`{giới hạn length: (f32, length, mọi phép)}` lớn nhất, và số điểm trong dải."""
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
    m32, m_exact, ops, length = mask32((p - origin).astype(F), rect32, r_dp * scale)
    m64, d64 = mask64(p, rect64, r64)
    band = np.abs(d64) < 0.51
    error = np.abs(m32.astype(float) - m64)
    with_length = np.abs(m_exact - m64) + LENGTH_ULP * ulp(length)
    rows = {}
    for limit in STEPS:
        at = band & (length < limit)
        rows[limit] = tuple(v[at].max() for v in (error, with_length, with_length + ops))
    return rows, int(band.sum())


def main():
    ok = True
    for domain in (256, 1024, 8192):
        rng = np.random.default_rng(SEED + domain)
        parts = [sweep(domain, rng, CASES // 8) for _ in range(8)]
        chosen, bound = CHOSEN.get(domain), LIMITS.get(domain)
        print(f"D={domain} điểm={sum(p[1] for p in parts)} chốt={chosen} giới_hạn_length={bound}")
        for limit in STEPS:
            if limit > domain // 2:
                break
            error, length, ops = (max(p[0][limit][k] for p in parts) for k in range(3))
            line = f"  length<{limit}: f32={error:.3e} x2={2 * error:.3e} length={length:.3e} mọi_phép={ops:.3e}"
            if chosen is not None:
                fits = max(2 * error, length) <= chosen
                # Trong giới hạn phải đạt; giới hạn cũng phải là mức lớn nhất còn đạt.
                ok &= fits == (limit <= bound)
                line += " trong ε_M" if fits else " VƯỢT ε_M"
            print(line)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    code = main()
    sys.exit(code if "--check" in sys.argv else 0)
