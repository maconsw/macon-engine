//! Test CPU của bóng (chạy ở mọi job CI, không cần GPU): điều kiện bỏ, mã hoá instance theo byte, biên
//! (`rect_shadow_bounds`, tức `effect_chain_bounds` của `gpu/effect_bounds.rs`), chọn số đoạn cầu phương
//! `SEGMENTS` bằng đo so với tham chiếu CPU (`graphics::shadow_ref`), kiểm chéo mô hình `f64` (`n = 4.096`) với
//! tham chiếu, và mô hình `f32` của shader (đọc đúng byte instance) so với mô hình `f64` trên ca ngẫu nhiên.

use super::super::effect_bounds::rect_shadow_bounds;
use super::model::{self, Real};
use super::*;
use crate::damage::{PixelBox, union_opt};
use crate::display_list::RectPrimitive;
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::effect::BoxShadow;
use crate::graphics::shadow_ref::{
    self as cref, RRect, Shadow, inner_hole_shape, outer_shadow_shape, premultiplied_linear,
};

const BLACK_HALF: Color = Color::new(0.0, 0.0, 0.0, 0.5);

fn rect_dp(x: f32, y: f32, w: f32, h: f32) -> RectPrimitive {
    RectPrimitive::new(Rect::new(Point::new(x, y), Size::new(w, h)), Color::WHITE)
}

/// Instance `f32` đọc lại từ byte (little-endian) do bộ mã hoá ghi: mô hình của shader đọc đúng thứ GPU đọc.
fn decoded(instance: &[f32; SHADOW_FLOATS]) -> [f32; SHADOW_FLOATS] {
    let mut bytes = Vec::new();
    super::super::instance::write_floats(instance, &mut bytes);
    assert_eq!(bytes.len(), BYTES_PER_SHADOW);
    let mut out = [0.0; SHADOW_FLOATS];
    for (v, c) in out.iter_mut().zip(bytes.as_chunks::<4>().0) {
        *v = f32::from_le_bytes(*c);
    }
    out
}

/// Instance `f64` dựng độc lập từ hình học của tham chiếu CPU (pixel vật lý): `shape` và `shadow` đã nhân scale.
fn instance_f64(
    shape: &RRect,
    shadow: &Shadow,
    kind: ShadowKind,
    border: f64,
) -> [f64; SHADOW_FLOATS] {
    let target = match kind {
        ShadowKind::Outer => outer_shadow_shape(shape, shadow),
        ShadowKind::Inner => inner_hole_shape(shape, shadow),
    };
    let color = premultiplied_linear(shadow.color).expect("màu hợp lệ");
    let sigma = if shadow.sigma < f64::from(crate::graphics::effect::SIGMA_IDENTITY_PX) {
        0.0
    } else {
        shadow.sigma
    };
    let mut out = [0.0; SHADOW_FLOATS];
    out[0..4].copy_from_slice(&[shape.x0, shape.y0, shape.x1 - shape.x0, shape.y1 - shape.y0]);
    out[4..8].copy_from_slice(&[
        target.x0,
        target.y0,
        target.x1 - target.x0,
        target.y1 - target.y0,
    ]);
    out[8..12].copy_from_slice(&color);
    out[12..16].copy_from_slice(&[
        shape.effective_radius(),
        target.effective_radius(),
        sigma,
        border,
    ]);
    out[22] = match kind {
        ShadowKind::Outer => 0.0,
        ShadowKind::Inner => 1.0,
    };
    out
}

/// Mặt nạ mờ của mô hình (kẹp `[0, 1]`) cho `shape` (px) tại tâm pixel `(i, j)`.
fn model_mask<R: Real>(shape: &RRect, sigma: f64, i: u32, j: u32, n: u32) -> f64 {
    let half = [0.5 * (shape.x1 - shape.x0), 0.5 * (shape.y1 - shape.y0)];
    let x = f64::from(i) + 0.5 - (shape.x0 + half[0]);
    let y = f64::from(j) + 0.5 - (shape.y0 + half[1]);
    let v = model::blur(
        R::of(x),
        R::of(y),
        R::of(half[0]),
        R::of(half[1]),
        R::of(shape.effective_radius()),
        R::of(sigma),
        n,
    );
    v.wide().clamp(0.0, 1.0)
}

/// PRNG tất định (xorshift64*), như test gradient.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    fn log_range(&mut self, lo: f64, hi: f64) -> f64 {
        (lo.ln() + (hi.ln() - lo.ln()) * self.unit()).exp()
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

// ------------------------------------------------------------------------------------------ Φ

/// `Φ` của mô hình (A&S 7.1.28, `|ε_erf| <= 3·10⁻⁷`) so với `erf` của tham chiếu CPU: trong `|z| <= 5`,
/// `f64` lệch `<= 1,5·10⁻⁷` (nửa sai số của `erf`); ngoài đó `Φ` bão hoà ở giá trị tại `±5` nên lệch thêm
/// tới `Φ(−5)` ≈ 2,87·10⁻⁷: toàn miền `<= 3,5·10⁻⁷`. `f32` `<= 1·10⁻⁶`.
#[test]
fn phi_matches_the_reference_erf() {
    let (mut inside, mut wide, mut narrow) = (0.0f64, 0.0f64, 0.0f64);
    for k in -2_000..=2_000 {
        let z = f64::from(k) * 0.004;
        let exact = 0.5 * (1.0 + cref::erf(z / std::f64::consts::SQRT_2));
        let diff = (model::phi(z) - exact).abs();
        wide = wide.max(diff);
        if z.abs() <= 5.0 {
            inside = inside.max(diff);
        }
        narrow = narrow.max((f64::from(model::phi(z as f32)) - exact).abs());
    }
    eprintln!(
        "MEASURED phi: f64 lệch {inside:.2e} (|z| <= 5), {wide:.2e} (|z| <= 8), f32 lệch {narrow:.2e}"
    );
    assert!(inside <= 1.5e-7, "{inside}");
    assert!(wide <= 3.5e-7, "{wide}");
    assert!(narrow <= 1e-6, "{narrow}");
    // Bão hoà và đối xứng (`1 − Φ(z)` làm tròn thêm một lần: so tới vài ulp).
    assert_eq!(model::phi(1e30_f32), model::phi(5.0_f32));
    assert!(model::phi(-1e30_f64) < 1e-6);
    for z in [0.5_f64, 2.0, 4.5] {
        let gap = (model::phi(-z) - (1.0 - model::phi(z))).abs();
        assert!(gap <= 1e-15, "Φ(−{z}) lệch 1 − Φ({z}) {gap:e}");
    }
}

// ------------------------------------------------------------------------------------------ quy về pixel, bỏ

/// ADR 0019 4.2 (X11 phần CPU): ba điều kiện bỏ (không đếm), các ca σ = 0 vẫn vẽ, kẹp tham số `±2^14` px và hình
/// ngoài miền (bỏ, ĐẾM `effects_skipped`). Kỳ vọng viết bằng số, không qua `SHAPE_DOMAIN_PX`/`PARAM_CLAMP_PX`: nới
/// một trong hai hằng (đột biến) thì đỏ.
#[test]
fn skip_conditions_follow_the_adr() {
    let rect = rect_dp(10.0, 10.0, 40.0, 30.0).rounded(6.0);
    let plan = |s: BoxShadow, kind| plan_shadow(&rect, &s, kind, 1.5);
    let skip = |s: BoxShadow, kind| plan(s, kind).err();
    let origin = Point::new(0.0, 0.0);
    // (1) alpha 0 hoặc NaN.
    let clear = BoxShadow::new(Point::new(4.0, 4.0), 3.0, Color::new(0.0, 0.0, 0.0, 0.0));
    assert_eq!(skip(clear, ShadowKind::Outer), Some(Skip::Transparent));
    assert_eq!(skip(clear, ShadowKind::Inner), Some(Skip::Transparent));
    let nan = BoxShadow::new(
        Point::new(4.0, 4.0),
        3.0,
        Color::new(0.0, 0.0, 0.0, f32::NAN),
    );
    assert_eq!(skip(nan, ShadowKind::Outer), Some(Skip::Transparent));
    // (2) bóng ngoài: spread làm hình bóng rỗng (cạnh ngắn 30 dp, spread −15 ⇒ cao 0).
    let shrunk = BoxShadow::new(origin, 3.0, BLACK_HALF).with_spread(-15.0);
    assert_eq!(skip(shrunk, ShadowKind::Outer), Some(Skip::Empty));
    // Bóng trong cùng spread: lỗ rỗng nhưng vẫn vẽ (cả vùng trong tô màu bóng).
    assert!(plan(shrunk, ShadowKind::Inner).is_ok());
    // (3) σ dưới ngưỡng, offset 0, spread <= 0: bỏ cả hai loại; −0 bằng 0.
    for sigma in [0.0, 0.1] {
        for spread in [0.0, -2.0] {
            let s = BoxShadow::new(Point::new(-0.0, 0.0), sigma, BLACK_HALF).with_spread(spread);
            assert_eq!(skip(s, ShadowKind::Outer), Some(Skip::Identity), "{s:?}");
            assert_eq!(skip(s, ShadowKind::Inner), Some(Skip::Identity), "{s:?}");
        }
    }
    // σ = 0 nhìn thấy (X11): offset (8, 8); offset 0 + spread 4; bóng trong offset (4, 0).
    let sharp_offset = BoxShadow::new(Point::new(8.0, 8.0), 0.0, BLACK_HALF);
    let g = plan(sharp_offset, ShadowKind::Outer).expect("vẽ");
    assert_eq!(g.sigma, 0.0);
    let sharp_spread = BoxShadow::new(origin, 0.0, BLACK_HALF).with_spread(4.0);
    assert!(plan(sharp_spread, ShadowKind::Outer).is_ok());
    let inner = BoxShadow::new(Point::new(4.0, 0.0), 0.0, BLACK_HALF);
    assert!(plan(inner, ShadowKind::Inner).is_ok());
    // σ > 0, offset 0, spread 0: vẽ (phần mờ tràn ra ngoài mép hình).
    let soft = BoxShadow::new(origin, 2.0, BLACK_HALF);
    assert_eq!(plan(soft, ShadowKind::Outer).expect("vẽ").sigma, 3.0);
    // Ngưỡng tính ở pixel: σ = 0,2 dp ở scale 1,5 là 0,3 px >= 0,25 ⇒ bóng mờ, không bỏ.
    let thin = BoxShadow::new(origin, 0.2, BLACK_HALF);
    assert!((plan(thin, ShadowKind::Outer).expect("vẽ").sigma - 0.3).abs() < 1e-6);
    // Trường gán thẳng được kẹp lúc vẽ: σ NaN ⇒ 0 ⇒ (3) bỏ.
    let mut raw = soft;
    raw.sigma = f32::NAN;
    assert_eq!(skip(raw, ShadowKind::Outer), Some(Skip::Identity));
    // Kẹp `±2^14` px (hình ở 15 px, cỡ 60 × 45 px, bán kính 9 px): spread `f32::MAX` ⇒ nới 16.384 px; offset
    // `f32::MAX` (tràn `f32` khi nhân scale) ⇒ dịch 16.384 px. Bóng ngoài dời ra ngoài mọi đích vẫn là `Ok` (quad
    // ngoài clip ⇒ culling, không instance, không đếm); lỗ bóng trong dời xa: vẽ, mặt nạ bão hoà 0.
    let huge = BoxShadow::new(origin, 1.0, BLACK_HALF).with_spread(f32::MAX);
    let g = plan(huge, ShadowKind::Outer).expect("spread kẹp: vẽ");
    assert_eq!(
        g.target,
        [15.0 - 16_384.0, 15.0 - 16_384.0, 32_828.0, 32_813.0]
    );
    assert_eq!(g.target_radius, 9.0 + 16_384.0);
    let far = BoxShadow::new(Point::new(f32::MAX, 0.0), 1.0, BLACK_HALF);
    let g = plan(far, ShadowKind::Outer).expect("offset kẹp: Ok, culling bỏ quad");
    assert_eq!(g.target, [15.0 + 16_384.0, 15.0, 60.0, 45.0]);
    let g = plan(far, ShadowKind::Inner).expect("lỗ dời xa: vẽ, không bỏ");
    assert_eq!(
        (g.target, g.target_radius),
        ([15.0 + 16_384.0, 15.0, 60.0, 45.0], 9.0)
    );
    // Tham số đúng cận không đổi; vừa vượt cận thì bằng cận.
    let at_bound = BoxShadow::new(Point::new(16_384.0, 0.0), 1.0, BLACK_HALF);
    let above = BoxShadow::new(Point::new(16_385.0, 0.0), 1.0, BLACK_HALF);
    let small = rect_dp(0.0, 0.0, 10.0, 10.0);
    let g = plan_shadow(&small, &at_bound, ShadowKind::Outer, 1.0).expect("vẽ");
    assert_eq!(g.target, [16_384.0, 0.0, 10.0, 10.0]);
    assert_eq!(plan_shadow(&small, &above, ShadowKind::Outer, 1.0), Ok(g));
    // σ px kẹp `2^14`: σ 64 dp ở scale 512 là 32.768 px ⇒ 16.384 px (hình 1 dp = 512 px, trong miền).
    let wide = BoxShadow::new(Point::new(1.0, 0.0), 64.0, BLACK_HALF);
    let small = rect_dp(0.0, 0.0, 1.0, 1.0);
    let g = plan_shadow(&small, &wide, ShadowKind::Outer, 512.0).expect("vẽ");
    assert_eq!(g.sigma, 16_384.0);
    // Hình ngoài miền (`|x|, |y|, |x + w|, |y + h| > 2^15` px, rộng hay cao `> 2^15` px, hoặc không hữu hạn): bỏ,
    // ĐẾM. Bước `f32` ở `2^15` là `2^-8`: `edge + 2^-8` là số `f32` ngay sau cận.
    let soft = BoxShadow::new(Point::new(4.0, 4.0), 2.0, BLACK_HALF);
    let edge = 32_768.0_f32;
    let ulp = 2.0_f32.powi(-8);
    for (shape, scale, inside) in [
        (rect_dp(edge - 40.0, 0.0, 40.0, 30.0), 1.0, true),
        (rect_dp(-edge, -edge, edge, edge), 1.0, true),
        (rect_dp(-edge / 2.0, 0.0, edge, 30.0), 1.0, true),
        (rect_dp(edge - 40.0, 0.0, 40.0 + ulp, 30.0), 1.0, false),
        (rect_dp(-edge - ulp, 0.0, 40.0, 30.0), 1.0, false),
        (rect_dp(0.0, -edge - ulp, 40.0, 30.0), 1.0, false),
        // Rộng `2^15 + 2^-8` (cả hai biên trong `±2^15`): ngoài miền vì cỡ.
        (
            rect_dp(-edge / 2.0 - ulp, 0.0, edge + ulp, 30.0),
            1.0,
            false,
        ),
        (
            rect_dp(0.0, -edge / 2.0, 30.0, edge + 2.0 * ulp),
            1.0,
            false,
        ),
        (rect_dp(0.0, edge / 4.0, 40.0, 30.0), 4.0, false),
        (rect_dp(0.0, edge / 4.0 - 10.0, 40.0, 10.0), 4.0, true),
        // Ca Codex shadow-r4 ở miền cũ (`2^24`): nay ngoài miền.
        (rect_dp(-16_777_216.0, 0.0, 16_777_216.0, 30.0), 1.0, false),
        (rect_dp(f32::NAN, 0.0, 40.0, 30.0), 1.0, false),
        (rect_dp(0.0, 0.0, f32::INFINITY, 30.0), 1.0, false),
        (rect_dp(0.0, 0.0, 40.0, 30.0), f32::MAX, false),
    ] {
        for kind in [ShadowKind::Outer, ShadowKind::Inner] {
            let got = plan_shadow(&shape, &soft, kind, scale).err();
            let want = (!inside).then_some(Skip::OutOfDomain);
            assert_eq!(got, want, "{shape:?} scale {scale} {kind:?}");
        }
    }
    // Viền không hữu hạn của bóng trong (viền kẹp nửa cạnh ngắn nên chỉ khi cạnh không hữu hạn): đã có ở trên.
    // Chỉ hình ngoài miền được đếm.
    assert!(Skip::OutOfDomain.counted());
    for s in [Skip::Transparent, Skip::Identity, Skip::Empty] {
        assert!(!s.counted(), "{s:?}");
    }
}

/// Codex shadow-r2 #1, hai ca của review, theo quy tắc kẹp `±2^14` px (ngữ nghĩa là bóng ĐÚNG của tham số đã kẹp;
/// biên và độ phủ kỳ vọng tính tay dưới đây, không qua oracle). (a) Hình 40 × 30 dp ở (10, 10), bán kính 6, scale
/// 1, σ 1, `offset.x = 2^127 ⇒ 2^14`, `spread = f32::MAX ⇒ 2^14`: `T = [10 − 2^14 + 2^14, 10 − 2^14] + cỡ
/// (40 + 2^15, 30 + 2^15)`, bán kính `6 + 2^14`. (b) Scale 1,5, bóng trong `offset.x = f32::MAX ⇒ 2^14`: lỗ `H` là
/// hình dịch 16.384 px (xa), nên vùng trong hình tô kín màu bóng. Mô hình `f32` của shader đọc byte instance.
#[test]
fn codex_r2_extreme_offsets_draw_the_clamped_shadow() {
    let color = Color::new(0.2, 0.4, 0.6, 0.5);
    let tint = linear_rgba(color);
    let tint = [
        tint[0] * tint[3],
        tint[1] * tint[3],
        tint[2] * tint[3],
        tint[3],
    ];
    let rect = rect_dp(10.0, 10.0, 40.0, 30.0).rounded(6.0);
    let check = |g: &ShadowGeometry, points: &[([f32; 2], bool)], label: &str| {
        let inst = decoded(&shadow_instance(g, [0.0; 4], (256, 256)));
        for &(p, lit) in points {
            let got = model::fragment(&inst, p, SEGMENTS);
            let want = if lit { tint } else { [0.0; 4] };
            for c in 0..4 {
                let diff = (got[c] - want[c]).abs() * 255.0;
                assert!(
                    diff <= 1.0,
                    "{label}: pixel {p:?} kênh {c}: {got:?} ≠ {want:?}"
                );
            }
        }
    };
    let a = BoxShadow::new(Point::new(2.0_f32.powi(127), 0.0), 1.0, color).with_spread(f32::MAX);
    let g = plan_shadow(&rect, &a, ShadowKind::Outer, 1.0).expect("(a) kẹp: vẽ");
    assert_eq!(g.target, [10.0, -16_374.0, 32_808.0, 32_798.0]);
    assert_eq!(g.target_radius, 16_390.0);
    // Mép trái của `T` ở x = 10 (dải thẳng y ∈ [16, 34]; ngoài đó là cung tâm (16.400, 16) và (16.400, 34), bán
    // kính 16.390). (3,5; 3,5) cách mép 6,5 px ⇒ 0; (90,5; 0,5) cách tâm cung trên ≈ 16.309,5 px ⇒ trong ≈ 80,5 px
    // ⇒ màu; tâm hình ⇒ 0 (cắt bởi hình); hai điểm rìa vùng vẽ ngoài `T` ⇒ 0.
    check(
        &g,
        &[
            ([3.5, 3.5], false),
            ([90.5, 0.5], true),
            ([30.5, 25.5], false),
            ([-65_000.5, 65_000.5], false),
            ([65_535.5, -65_535.5], false),
        ],
        "(a) bóng ngoài offset 2^127 spread f32::MAX",
    );
    let b = BoxShadow::new(Point::new(f32::MAX, 0.0), 1.0, color);
    let g = plan_shadow(&rect, &b, ShadowKind::Inner, 1.5).expect("(b) lỗ dời xa: vẽ");
    assert_eq!(
        (g.target, g.target_radius),
        ([15.0 + 16_384.0, 15.0, 60.0, 45.0], 9.0)
    );
    check(
        &g,
        &[
            ([45.5, 37.5], true),
            ([5.5, 5.5], false),
            ([90.5, 37.5], false),
        ],
        "(b) bóng trong offset f32::MAX scale 1,5",
    );
}

/// Codex shadow-r3 #1: hình ở `x = 2^60` dp, offset `−2^60`. Trước đây `x + 40` làm tròn về `x` trong `f64` nên
/// hình bóng rỗng bị bỏ. Nay (a) hình ngoài miền (`> 2^15` px) ⇒ bỏ, đếm (quy tắc A); (b) biến thể `x = 2^15 − 40`:
/// offset `−(2^15 − 40)` bị kẹp về `−2^14` ⇒ hình bóng ở `x = 2^14 − 40` (quy tắc B; KHÔNG phải `[0, 40]`); (c) biến
/// thể trong cận kẹp `x = 2^14`, offset `−2^14` ⇒ hình bóng đúng `[0, 40]`; (d) bẫy "dựng hai biên rồi trừ": hình
/// `x = 2^15`, rộng 0, spread `2^-30` ⇒ hình bóng rộng `2^-29` (hai biên `2^15 ± 2^-30` cùng làm tròn về `2^15` trong
/// `f32`, nên dựng biên bằng `f32` rồi trừ cho rộng 0 và bỏ). Mọi kỳ vọng tính tay.
#[test]
fn codex_r3_far_shape_with_a_cancelling_offset() {
    let color = Color::new(0.0, 0.0, 0.0, 1.0);
    let at = |x: f32, w: f32, dx: f32, spread: f32, kind| {
        let rect = rect_dp(x, 0.0, w, 40.0);
        let s = BoxShadow::new(Point::new(dx, 0.0), 1.0, color).with_spread(spread);
        plan_shadow(&rect, &s, kind, 1.0)
    };
    let p60 = 2.0_f32.powi(60);
    for kind in [ShadowKind::Outer, ShadowKind::Inner] {
        assert_eq!(
            at(p60, 40.0, -p60, 0.0, kind).err(),
            Some(Skip::OutOfDomain)
        );
    }
    let near = 32_768.0_f32 - 40.0;
    let g = at(near, 40.0, -near, 0.0, ShadowKind::Outer).expect("(b) vẽ");
    assert_eq!(g.target, [near - 16_384.0, 0.0, 40.0, 40.0]);
    let p14 = 16_384.0_f32;
    let g = at(p14, 40.0, -p14, 0.0, ShadowKind::Outer).expect("(c) vẽ");
    assert_eq!((g.target, g.target_radius), ([0.0, 0.0, 40.0, 40.0], 0.0));
    // Mô hình `f32` của shader: giữa hình bóng ⇒ màu (hình ở 2^14, xa); cách mép trái 6,5 px ⇒ 0.
    let inst = decoded(&shadow_instance(&g, [0.0; 4], (64, 64)));
    let mid = model::fragment(&inst, [20.5, 20.5], SEGMENTS);
    assert!((mid[3] - 1.0).abs() < 1e-5, "{mid:?}");
    let off = model::fragment(&inst, [-6.5, 20.5], SEGMENTS);
    assert!(off[3] < 1e-6, "{off:?}");
    let tiny = 2.0_f32.powi(-30);
    let g = at(32_768.0, 0.0, 0.0, tiny, ShadowKind::Outer).expect("(d) rộng 2^-29: vẽ");
    assert_eq!(g.target, [32_768.0, -tiny, 2.0 * tiny, 40.0]);
    assert_eq!(g.target_radius, tiny);
}

/// Codex shadow-r3 #2: hình sắc 20 × 20 tại gốc, σ 0, spread `2^20`, offset `(786.432, 786.432)`, scale 1. Bản cũ hạ
/// bán kính `2^20 → 2^19` khi cắt, làm tâm pixel (32,5; 32,5) đổi từ "ngoài" sang "trong". Nay: tham số kẹp `2^14`
/// ⇒ `T = [0, 0]` cỡ `20 + 2^15`, bán kính `2^14` (không cắt, không hạ bán kính). Tính tay: tâm cung trên-trái
/// (16.384, 16.384), (32,5; 32,5) cách tâm `16.351,5 · √2 ≈ 23.124` px ⇒ ngoài cung ≈ 6.740 px ⇒ độ phủ 0;
/// (16.383,5; 10,5) cách tâm `≈ 16.373,5` ⇒ trong 10,5 px ⇒ 1. Biến thể không chạm kẹp: spread `2^13`, offset
/// `(6.144, 6.144)` ⇒ `T = [−2.048, −2.048]` cỡ 16.404, bán kính 8.192; (32,5; 32,5) cách tâm (6.144, 6.144)
/// `6.111,5 · √2 ≈ 8.643` ⇒ ngoài ≈ 451 px ⇒ 0; (6.146,5; −2.037,5) trong mép trên 10,5 px ⇒ 1. Thêm hình tròn
/// đường kính `2^15` px (cỡ lớn nhất của miền): bán kính `2^14` giữ nguyên.
#[test]
fn codex_r3_huge_spread_keeps_its_radius() {
    let rect = rect_dp(0.0, 0.0, 20.0, 20.0);
    let check = |spread: f32, offset: f32, target: [f32; 4], radius: f32, lit: [f32; 2]| {
        let s = BoxShadow::new(Point::new(offset, offset), 0.0, Color::BLACK).with_spread(spread);
        let g = plan_shadow(&rect, &s, ShadowKind::Outer, 1.0).expect("vẽ");
        assert_eq!(
            (g.target, g.target_radius),
            (target, radius),
            "spread {spread}"
        );
        let inst = decoded(&shadow_instance(&g, [0.0; 4], (64, 64)));
        let dark = model::fragment(&inst, [32.5, 32.5], SEGMENTS);
        assert!(dark.iter().all(|v| *v == 0.0), "spread {spread}: {dark:?}");
        let full = model::fragment(&inst, lit, SEGMENTS);
        assert_eq!(full[3], 1.0, "spread {spread}: {full:?}");
    };
    let side = 20.0 + 32_768.0;
    check(
        1_048_576.0,
        786_432.0,
        [0.0, 0.0, side, side],
        16_384.0,
        [16_383.5, 10.5],
    );
    check(
        8_192.0,
        6_144.0,
        [-2_048.0, -2_048.0, 16_404.0, 16_404.0],
        8_192.0,
        [6_146.5, -2_037.5],
    );
    let p14 = 16_384.0_f32;
    let disc = rect_dp(-p14, -p14, 2.0 * p14, 2.0 * p14).rounded(p14);
    let s = BoxShadow::new(Point::new(0.0, 0.0), 4.0, Color::BLACK);
    let g = plan_shadow(&disc, &s, ShadowKind::Outer, 1.0).expect("vẽ");
    assert_eq!(
        (g.target, g.target_radius),
        ([-p14, -p14, 2.0 * p14, 2.0 * p14], p14)
    );
}

/// Codex shadow-r4 (chặn): ở miền cũ `±2^24` px, hình `x = −2^24`, rộng `2^24`, `offset.x = 0,5` cho gốc bóng chính
/// xác `−16.777.215,5`, nhưng `f32` làm tròn về `−16.777.216` (bước `f32` ở đó 1 px) và rộng vẫn `2^24`: mép phải mã
/// hoá ở 0 thay vì 0,5. Nay (a) ca đó ngoài miền: bỏ, ĐẾM; (b) cùng ca ở cận miền mới (`x = −2^15`, rộng `2^15`, mép
/// phải của hình ở 0): gốc `−32.767,5`, rộng `2^15`, mép phải đã mã hoá đúng 0,5 (trần `2^-9` px), bóng ngoài và bóng
/// trong, σ 0 (sắc), 0,25 và 1 px. Mô hình `f32` của shader, bóng ngoài sắc đen đặc: pixel 0 (tâm 0,5, đúng trên mép)
/// độ phủ 0,5; pixel 1 độ phủ 0 (mép mất offset thì pixel 0 cũng 0). Kỳ vọng tính tay.
#[test]
fn codex_r4_offset_survives_the_f32_encoding() {
    let at = |x: f32, w: f32, sigma: f32, kind| {
        let rect = rect_dp(x, 0.0, w, 40.0);
        let s = BoxShadow::new(Point::new(0.5, 0.0), sigma, Color::BLACK);
        plan_shadow(&rect, &s, kind, 1.0)
    };
    let p24 = 16_777_216.0_f32;
    let p15 = 32_768.0_f32;
    for kind in [ShadowKind::Outer, ShadowKind::Inner] {
        let old = at(-p24, p24, 1.0, kind);
        assert_eq!(old.err(), Some(Skip::OutOfDomain), "(a) {kind:?}");
        assert!(Skip::OutOfDomain.counted());
        for sigma in [0.0, 0.25, 1.0] {
            let g = at(-p15, p15, sigma, kind).expect("(b) vẽ");
            assert_eq!(g.target, [-32_767.5, 0.0, p15, 40.0], "{kind:?} σ {sigma}");
            let right = f64::from(g.target[0]) + f64::from(g.target[2]);
            assert!(
                (right - 0.5).abs() <= ENCODE_BOUND_PX,
                "{kind:?} σ {sigma}: mép phải đã mã hoá {right} ≠ 0,5"
            );
        }
    }
    let g = at(-p15, p15, 0.0, ShadowKind::Outer).expect("vẽ");
    let inst = decoded(&shadow_instance(&g, [0.0; 4], (64, 64)));
    let edge = model::fragment(&inst, [0.5_f32, 20.5], SEGMENTS);
    assert!((edge[3] - 0.5).abs() < 1e-6, "pixel 0: {edge:?}");
    let outside = model::fragment(&inst, [1.5_f32, 20.5], SEGMENTS);
    assert_eq!(outside[3], 0.0, "pixel 1: {outside:?}");
}

/// Codex shadow-r4 (e): ca biên ở đúng giới hạn của miền, scale 1 và 2: hình có biên ở `±2^15` px và cỡ tới `2^15`
/// px (có phần lẻ `2^-9`), offset và spread ở `±2^14` px và ngay trong cận (phần lẻ lẻ `2^-10`), σ 0,25 và 1 px,
/// ngoài và trong. `plan_shadow` khớp oracle chính xác; hộp bóng đã mã hoá lệch lưới số nguyên `<= 2^-9` px mỗi số,
/// `<= 2^-8` px mỗi biên xa; có ca thật sự làm tròn (lệch `> 0`) và chạm độ lớn `2^16`. Cận viết bằng số: nới miền
/// hay cận kẹp (đột biến) thì oracle không khớp.
#[test]
fn domain_boundaries_encode_on_the_grid() {
    let p15 = 32_768.0_f64;
    let p14 = 16_384.0_f64;
    let tick = 2.0_f64.powi(-10);
    // (gốc, cỡ) px của một trục.
    let axes = [
        (-p15, p15),
        (0.0, p15),
        (p15 - 40.0, 40.0),
        (-p15, 40.0),
        (-p15 + 6.0 * tick, p15 - 10.0 * tick),
        (-p14 - 2.0 * tick, p15 - 2.0 * tick),
    ];
    let params = [
        -p14,
        -(p14 - 3.0 * tick),
        -0.5,
        0.0,
        0.75,
        p14 - 5.0 * tick,
        p14,
    ];
    let spreads = [-p14, -p14 + 7.0 * tick, -1.25, 0.0, p14 - tick, p14];
    let (mut cases, mut drawn, mut worst_one, mut worst_edge, mut largest) =
        (0usize, 0usize, 0.0f64, 0.0f64, 0.0f64);
    for scale in [1.0_f32, 2.0] {
        let k = f64::from(scale);
        for (x, w) in axes {
            for (y, h) in [axes[0], axes[4], (-20.0, 40.0)] {
                let rect = rect_dp(
                    (x / k) as f32,
                    (y / k) as f32,
                    (w / k) as f32,
                    (h / k) as f32,
                )
                .rounded((w.min(h) / (4.0 * k)) as f32);
                for (i, dx) in params.into_iter().enumerate() {
                    let dy = params[params.len() - 1 - i];
                    for spread in spreads {
                        for sigma in [0.25, 1.0] {
                            for kind in [ShadowKind::Outer, ShadowKind::Inner] {
                                let s = BoxShadow::new(
                                    Point::new((dx / k) as f32, (dy / k) as f32),
                                    (sigma / k) as f32,
                                    BLACK_HALF,
                                )
                                .with_spread((spread / k) as f32);
                                let plan = plan_shadow(&rect, &s, kind, scale);
                                let expected = oracle(&rect, &s, kind, scale);
                                let at = || format!("{rect:?} {s:?} scale {scale} {kind:?}");
                                if let Err(why) = agrees(&plan, &expected) {
                                    panic!("{}: {why}", at());
                                }
                                cases += 1;
                                let (Ok(g), Expect::Draw(e)) = (plan, expected) else {
                                    continue;
                                };
                                assert!(!e.clamped, "{}: ca biên không được chạm kẹp", at());
                                drawn += 1;
                                let (one, edge) = encoding_error(g.target, g.target_radius, &e);
                                assert!(
                                    one <= ENCODE_BOUND_PX && edge <= 2.0 * ENCODE_BOUND_PX,
                                    "{}: mã hoá lệch lưới {one:e} px (một số), {edge:e} px (biên)",
                                    at()
                                );
                                worst_one = worst_one.max(one);
                                worst_edge = worst_edge.max(edge);
                                largest =
                                    g.target.iter().fold(largest, |m, v| m.max(v.abs().into()));
                            }
                        }
                    }
                }
            }
        }
    }
    eprintln!(
        "MEASURED domain boundaries: {cases} ca, vẽ {drawn}; mã hoá lệch lưới tối đa {worst_one:e} px (một số), \
         {worst_edge:e} px (biên); số mã hoá lớn nhất {largest} px"
    );
    assert!(drawn >= cases / 2, "{drawn}/{cases}");
    assert!(
        worst_one > 0.0,
        "không ca nào làm tròn: bộ ca không còn thử bước mã hoá"
    );
    assert_eq!(largest, 65_536.0, "không ca nào chạm độ lớn 2^16");
}

/// Codex shadow-r1 #2: spread hữu hạn rất lớn (kể cả khi `spread × scale` hay `2 · spread` tràn `f32`) bị kẹp về
/// `±2^14` px nên cho đúng một hình học (cùng instance, cùng ảnh); mô hình `f32` của shader cho bóng ngoài màu bóng
/// ngoài hình, lỗ bóng trong rỗng (màu bóng trong vùng hình), bóng trong spread âm lớn trong suốt, đúng như spread
/// lớn bình thường trên vùng quanh hình. Đột biến (bỏ kẹp) ⇒ hình học khác nhau giữa các spread: test đỏ.
#[test]
fn huge_spread_is_clamped_to_the_saturated_geometry() {
    let color = Color::new(0.2, 0.4, 0.6, 0.5);
    for (rect, scale) in [
        (rect_dp(10.0, 12.0, 40.0, 30.0).rounded(6.0), 1.0_f32),
        (rect_dp(10.0, 12.0, 40.0, 30.0).rounded(6.0), 2.0),
        // Hình hẹp (rộng 1 dp), bo góc tối đa.
        (rect_dp(20.0, 8.0, 1.0, 30.0).rounded(0.5), 1.5),
    ] {
        let at = |spread: f32, kind| {
            let s = BoxShadow::new(Point::new(3.0, -2.0), 4.0, color).with_spread(spread);
            plan_shadow(&rect, &s, kind, scale)
        };
        for kind in [ShadowKind::Outer, ShadowKind::Inner] {
            // Mọi spread từ `2^14` px trở lên: kẹp về `2^14` px, cùng hình học, hữu hạn.
            let clamped = at(f32::MAX, kind).expect("spread lớn: vẽ, không bỏ");
            assert!(clamped.target.iter().all(|v| v.is_finite()), "{clamped:?}");
            for spread in [1e30, f32::MAX / 2.0, 1e7, 16_384.0 / scale] {
                assert_eq!(
                    at(spread, kind),
                    Ok(clamped),
                    "{kind:?} spread {spread} scale {scale}"
                );
            }
            // Spread âm rất lớn: bóng ngoài rỗng (bỏ, như spread âm thường), bóng trong cùng một hình học.
            let negative = at(-f32::MAX, kind);
            for spread in [-1e30, -f32::MAX / 2.0, -1e7] {
                assert_eq!(
                    at(spread, kind),
                    negative,
                    "{kind:?} spread {spread} scale {scale}"
                );
            }
            assert_eq!(negative.is_err(), kind == ShadowKind::Outer);
        }
        // Đối chiếu mô hình `f32` của shader (đọc byte instance) với spread lớn bình thường trên mọi pixel quanh
        // hình: bóng ngoài 200 dp phủ vùng đó, lỗ bóng trong rỗng từ spread 20 dp (cạnh ngắn <= 40 dp), bóng
        // trong spread −200 dp phủ kín lỗ.
        let normal = |spread: f32, kind| at(spread, kind).expect("vẽ");
        let pairs = [
            (
                at(1e30, ShadowKind::Outer),
                normal(200.0, ShadowKind::Outer),
            ),
            (at(1e30, ShadowKind::Inner), normal(20.0, ShadowKind::Inner)),
            (
                at(-1e30, ShadowKind::Inner),
                normal(-200.0, ShadowKind::Inner),
            ),
        ];
        for (k, (huge, normal)) in pairs.into_iter().enumerate() {
            let huge = decoded(&shadow_instance(&huge.expect("vẽ"), [0.0; 4], (256, 256)));
            let normal = decoded(&shadow_instance(&normal, [0.0; 4], (256, 256)));
            let mut worst = 0.0f32;
            for j in 0..(64.0 * scale) as u32 {
                for i in 0..(64.0 * scale) as u32 {
                    let p = [i as f32 + 0.5, j as f32 + 0.5];
                    let a = model::fragment(&huge, p, SEGMENTS);
                    let b = model::fragment(&normal, p, SEGMENTS);
                    for c in 0..4 {
                        worst = worst.max((a[c] - b[c]).abs() * 255.0);
                    }
                }
            }
            assert!(worst <= 0.01, "cặp {k} scale {scale}: lệch {worst}/255");
        }
    }
}

/// Hình bóng/lỗ và bán kính theo ADR (`max(0, r ± spread)`), dp → px một chỗ.
#[test]
fn geometry_uses_scaled_spread_offset_and_radius() {
    let rect = rect_dp(10.0, 20.0, 40.0, 30.0)
        .rounded(6.0)
        .bordered(2.0, Color::BLACK);
    let s =
        BoxShadow::new(Point::new(3.0, -1.0), 4.0, Color::new(1.0, 0.0, 0.0, 0.5)).with_spread(2.0);
    let outer = plan_shadow(&rect, &s, ShadowKind::Outer, 2.0).expect("vẽ");
    assert_eq!(outer.shape, [20.0, 40.0, 80.0, 60.0]);
    assert_eq!(
        outer.target,
        [20.0 - 4.0 + 6.0, 40.0 - 4.0 - 2.0, 88.0, 68.0]
    );
    assert_eq!((outer.shape_radius, outer.target_radius), (12.0, 16.0));
    assert_eq!((outer.sigma, outer.border), (8.0, 0.0));
    assert_eq!(outer.color, [0.5, 0.0, 0.0, 0.5]);
    let inner = plan_shadow(&rect, &s, ShadowKind::Inner, 2.0).expect("vẽ");
    assert_eq!(
        inner.target,
        [20.0 + 4.0 + 6.0, 40.0 + 4.0 - 2.0, 72.0, 52.0]
    );
    assert_eq!((inner.target_radius, inner.border), (8.0, 4.0));
    // Spread âm lớn hơn bán kính: bán kính bóng 0; spread dương với hình sắc: bán kính = spread (khác CSS).
    let sharp = rect_dp(0.0, 0.0, 20.0, 20.0);
    let grow = BoxShadow::new(Point::new(0.0, 0.0), 1.0, BLACK_HALF).with_spread(3.0);
    assert_eq!(
        plan_shadow(&sharp, &grow, ShadowKind::Outer, 1.0)
            .expect("vẽ")
            .target_radius,
        3.0
    );
    let shrink = BoxShadow::new(Point::new(0.0, 0.0), 1.0, BLACK_HALF).with_spread(-3.0);
    assert_eq!(
        plan_shadow(&rect, &shrink, ShadowKind::Outer, 1.0)
            .expect("vẽ")
            .target_radius,
        3.0
    );
    let more = BoxShadow::new(Point::new(0.0, 0.0), 1.0, BLACK_HALF).with_spread(-8.0);
    assert_eq!(
        plan_shadow(&rect, &more, ShadowKind::Outer, 1.0)
            .expect("vẽ")
            .target_radius,
        0.0
    );
    // Lỗ rỗng: mã hoá lỗ rỗng chuẩn (rộng, cao 0; shader coi là rỗng), bán kính 0.
    let gone = BoxShadow::new(Point::new(0.0, 0.0), 1.0, BLACK_HALF).with_spread(25.0);
    let hole = plan_shadow(&rect, &gone, ShadowKind::Inner, 1.0).expect("vẽ");
    assert_eq!((hole.target, hole.target_radius), ([0.0; 4], 0.0));
}

/// Bố cục instance theo byte (96 B, little-endian) cho một bóng ngoài và một bóng trong biết trước.
#[test]
fn shadow_instance_bytes_are_exact() {
    let rect = rect_dp(10.0, 20.0, 40.0, 30.0)
        .rounded(6.0)
        .bordered(2.0, Color::BLACK);
    let s =
        BoxShadow::new(Point::new(3.0, -1.0), 4.0, Color::new(1.0, 0.0, 0.0, 0.5)).with_spread(2.0);
    let outer = plan_shadow(&rect, &s, ShadowKind::Outer, 2.0).expect("vẽ");
    let words = shadow_instance(&outer, [1.0, 2.0, 300.0, 200.0], (320, 240));
    let expected: [f32; SHADOW_FLOATS] = [
        20.0, 40.0, 80.0, 60.0, // S
        22.0, 34.0, 88.0, 68.0, // T
        0.5, 0.0, 0.0, 0.5, // màu premultiplied
        12.0, 16.0, 8.0, 0.0, // bán kính S, T, σ, viền (bóng ngoài: 0)
        1.0, 2.0, 300.0, 200.0, // quad
        320.0, 240.0, 0.0, 0.0, // đích, loại ngoài
    ];
    assert_eq!(words, expected);
    let mut bytes = Vec::new();
    super::super::instance::write_floats(&words, &mut bytes);
    assert_eq!(bytes.len(), BYTES_PER_SHADOW);
    assert_eq!(&bytes[0..4], &20.0_f32.to_le_bytes());
    assert_eq!(&bytes[88..92], &0.0_f32.to_le_bytes());
    let inner = plan_shadow(&rect, &s, ShadowKind::Inner, 2.0).expect("vẽ");
    let words = shadow_instance(&inner, [0.0, 0.0, 10.0, 10.0], (64, 32));
    assert_eq!(&words[4..8], &[30.0, 42.0, 72.0, 52.0]);
    assert_eq!(&words[12..16], &[12.0, 8.0, 8.0, 4.0]);
    assert_eq!(&words[20..24], &[64.0, 32.0, 1.0, 0.0]);
    assert_eq!(decoded(&words), words);
}

// ------------------------------------------------------------------------------------------ biên

/// X14 (phần bóng), ca tay: quad bóng ngoài = hình bóng nới `⌈3σ⌉ + 1` px; bóng sắc nới 1 px; bóng trong
/// lề 0 (quad của hình); biên damage là hợp hai quad, làm tròn ra pixel như `quad_box`.
#[test]
fn effect_chain_bounds_by_hand() {
    let rect = rect_dp(10.0, 20.0, 40.0, 30.0);
    let shadow = |dx, dy, sigma, spread| {
        BoxShadow::new(Point::new(dx, dy), sigma, BLACK_HALF).with_spread(spread)
    };
    let everything = PixelBox::EVERYTHING;
    let cases: [(f32, BoxShadow, [f32; 4]); 6] = [
        // scale 1, offset dương, σ = 2 ⇒ reach 6, lề 7.
        (
            1.0,
            shadow(3.0, 5.0, 2.0, 0.0),
            [13.0 - 7.0, 25.0 - 7.0, 54.0, 44.0],
        ),
        // offset âm, lẻ pixel, spread dương.
        (
            1.0,
            shadow(-2.5, -0.25, 1.0, 2.0),
            [10.0 - 2.0 - 2.5 - 4.0, 20.0 - 2.0 - 0.25 - 4.0, 52.0, 42.0],
        ),
        // scale 1,5: σ 1,5 dp = 2,25 px ⇒ reach ⌈6,75⌉ = 7, lề 8.
        (
            1.5,
            shadow(2.0, 0.0, 1.5, 0.0),
            [15.0 + 3.0 - 8.0, 30.0 - 8.0, 76.0, 61.0],
        ),
        // scale 2, spread âm.
        (
            2.0,
            shadow(0.0, 4.0, 1.0, -3.0),
            [20.0 + 6.0 - 7.0, 40.0 + 6.0 + 8.0 - 7.0, 82.0, 62.0],
        ),
        // σ dưới ngưỡng (0,1 dp ⇒ 0,1 px): bóng sắc, reach 0, lề 1.
        (
            1.0,
            shadow(4.0, 4.0, 0.1, 0.0),
            [14.0 - 1.0, 24.0 - 1.0, 42.0, 32.0],
        ),
        // σ ngay trên ngưỡng ở scale 2 (0,13 dp ⇒ 0,26 px): reach ⌈0,78⌉ = 1, lề 2.
        (
            2.0,
            shadow(0.0, 0.0, 0.13, 0.0),
            [20.0 - 2.0, 40.0 - 2.0, 84.0, 64.0],
        ),
    ];
    for (scale, s, expected) in cases {
        let g = plan_shadow(&rect, &s, ShadowKind::Outer, scale).expect("vẽ");
        let b = rect_shadow_bounds(&rect, scale, Some(&g));
        let got = b.outer.expect("quad bóng");
        for (a, e) in got.iter().zip(expected) {
            assert!(
                (a - e).abs() < 1e-4,
                "scale {scale} {s:?}: {got:?} ≠ {expected:?}"
            );
        }
        assert_eq!(
            b.shape,
            crate::damage::rect_raster_quad([
                10.0 * scale,
                20.0 * scale,
                40.0 * scale,
                30.0 * scale
            ])
        );
        let paint = b.paint(everything).expect("biên");
        let union = union_opt(
            crate::damage::quad_box(b.shape, everything),
            crate::damage::quad_box(got, everything),
        );
        assert_eq!(Some(paint), union);
    }
    // Bóng trong: không lề thêm; không có bóng ngoài thì biên là quad hình.
    let b = rect_shadow_bounds(&rect, 1.0, None);
    assert_eq!(b.outer, None);
    assert_eq!(
        b.paint(everything),
        crate::damage::quad_box(b.shape, everything)
    );
    // Culling: quad giao clip rỗng ⇒ không quad.
    let clip = PixelRect::new(0, 0, 5, 5);
    assert_eq!(clip_quad([10.0, 10.0, 4.0, 4.0], clip), None);
    assert_eq!(
        clip_quad([3.5, -2.0, 4.0, 4.0], clip),
        Some([3.0, 0.0, 5.0, 2.0])
    );
    assert_eq!(clip_quad([f32::NAN, 0.0, 4.0, 4.0], clip), None);
}

/// X14 (phần bóng), ngẫu nhiên: mọi pixel mà mô hình `f64` cho bóng ngoài `>= 1/255` nằm trong biên
/// (`paint`). Kiểm trên vòng 2 px ngay ngoài quad bóng (bóng giảm dần ra xa hình bóng).
#[test]
fn shadow_outside_the_bounds_is_below_one_level() {
    const SEED: u64 = 0x5eed_0019_5ad0_0001;
    let mut rng = Rng(SEED);
    let mut checked = 0usize;
    let mut worst = 0.0f64;
    for case in 0..300 {
        let scale = [1.0_f32, 1.25, 1.5, 2.0][case % 4];
        let w = rng.range(2.0, 60.0) as f32;
        let h = rng.range(2.0, 60.0) as f32;
        let rect = rect_dp(
            rng.range(0.0, 50.0) as f32,
            rng.range(0.0, 50.0) as f32,
            w,
            h,
        )
        .rounded(rng.range(0.0, 30.0) as f32);
        let s = BoxShadow::new(
            Point::new(rng.range(-10.0, 10.0) as f32, rng.range(-10.0, 10.0) as f32),
            rng.log_range(0.05, 20.0) as f32,
            Color::new(0.0, 0.0, 0.0, 1.0),
        )
        .with_spread(rng.range(-4.0, 6.0) as f32);
        let Ok(g) = plan_shadow(&rect, &s, ShadowKind::Outer, scale) else {
            continue;
        };
        let quad = rect_shadow_bounds(&rect, scale, Some(&g))
            .outer
            .expect("quad");
        let pb = crate::damage::quad_box(quad, PixelBox::EVERYTHING).expect("biên");
        let inst = decoded(&shadow_instance(&g, [0.0; 4], (1, 1))).map(f64::from);
        let mut ring = |i: i64, j: i64| {
            let p = [i as f64 + 0.5, j as f64 + 0.5];
            let v = model::fragment(&inst, p, SEGMENTS)[3];
            worst = worst.max(v);
            checked += 1;
            assert!(
                v < 1.0 / 255.0,
                "seed {SEED:#x} ca {case}: pixel ({i}, {j}) ngoài biên {pb:?} có bóng {v}; {s:?} scale {scale}"
            );
        };
        for k in 0..2 {
            for i in pb.x0 - 2..pb.x1 + 2 {
                ring(i, pb.y0 - 1 - k);
                ring(i, pb.y1 + k);
            }
            for j in pb.y0..pb.y1 {
                ring(pb.x0 - 1 - k, j);
                ring(pb.x1 + k, j);
            }
        }
    }
    eprintln!(
        "MEASURED bounds: {checked} pixel ngoài biên, bóng lớn nhất {:.3}/255",
        worst * 255.0
    );
    assert!(checked > 10_000, "{checked}");
}

// ------------------------------------------------------------------------------------------ chọn N

/// Một ca của lưới chọn N: hình bo góc (px) với góc trên-trái nằm giữa ảnh `size × size` (điểm 45° hoặc 15°
/// của cung ở giữa ảnh), σ px.
struct GridCase {
    shape: RRect,
    sigma: f64,
    size: u32,
}

fn grid_cases() -> Vec<GridCase> {
    let mut cases = Vec::new();
    for sigma in [0.25, 0.5, 1.0, 2.0, 4.0, 16.0, 64.0, 256.0] {
        for ratio in [
            0.0, 0.25, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 32.0, 64.0, 128.0, 512.0,
        ] {
            // σ lớn: ảnh 8 × 8 và một góc nhìn để công việc của tham chiếu nằm trong trần.
            let (size, angles): (u32, &[f64]) = if sigma > 64.0 {
                (8, &[45.0])
            } else {
                (16, &[45.0, 15.0])
            };
            for &angle in angles {
                let rho = ratio * sigma;
                let (c, s) = (angle.to_radians().cos(), angle.to_radians().sin());
                let mid = f64::from(size) * 0.5;
                // Điểm của cung ở góc `angle` (tính từ trục x, về phía trên-trái) đặt ở giữa ảnh.
                let x0 = mid - (rho - rho * c);
                let y0 = mid - (rho - rho * s);
                let far = 2.0 * rho + 16.0 * sigma + 4.0 * f64::from(size);
                cases.push(GridCase {
                    shape: RRect::new(x0, y0, x0 + far, y0 + 0.75 * far, rho),
                    sigma,
                    size,
                });
            }
        }
    }
    cases
}

/// Lệch lớn nhất (đơn vị 1/255 của độ phủ) giữa mô hình `f64` với `n` đoạn và tham chiếu CPU trên ca.
fn grid_error(case: &GridCase, reference: &cref::Field, n: u32) -> f64 {
    let mut worst = 0.0f64;
    for j in 0..case.size {
        for i in 0..case.size {
            let m = model_mask::<f64>(&case.shape, case.sigma, i, j, n);
            worst = worst.max((m - reference.at(i, j)).abs() * 255.0);
        }
    }
    worst
}

/// Chọn `SEGMENTS` bằng đo (kế hoạch 2.4, PM P-3): `n` nhỏ nhất (luỹ thừa của 2, `<= 16`) để mô hình `f64`
/// lệch tham chiếu CPU `<= 4/255` trên mọi ca của lưới (`ρ/σ ∈ [0, 512]`, `σ ∈ [0,25; 256]` px, quanh góc).
/// In bảng lệch tối đa theo `σ` và `n`. Hằng của shader phải bằng số được chọn.
#[test]
fn segment_count_is_the_smallest_that_meets_the_budget() {
    const BUDGET: f64 = 4.0;
    let ns = [1u32, 2, 4, 8, 16];
    let mut worst = [0.0f64; 5];
    let mut by_sigma: Vec<(f64, [f64; 5])> = Vec::new();
    for case in grid_cases() {
        let reference = cref::shadow_mask_numeric(&case.shape, case.sigma, case.size, case.size)
            .unwrap_or_else(|e| panic!("tham chiếu {e:?}: σ {} {:?}", case.sigma, case.shape));
        let row = match by_sigma.last_mut() {
            Some((s, row)) if *s == case.sigma => row,
            _ => {
                by_sigma.push((case.sigma, [0.0; 5]));
                &mut by_sigma.last_mut().expect("vừa thêm").1
            }
        };
        for (k, &n) in ns.iter().enumerate() {
            let e = grid_error(&case, &reference, n);
            row[k] = row[k].max(e);
            worst[k] = worst[k].max(e);
        }
    }
    for (sigma, row) in &by_sigma {
        eprintln!(
            "MEASURED segments σ {sigma:>6} px: n=1 {:.3}, n=2 {:.3}, n=4 {:.3}, n=8 {:.3}, n=16 {:.3} (/255)",
            row[0], row[1], row[2], row[3], row[4]
        );
    }
    eprintln!(
        "MEASURED segments tối đa: n=1 {:.3}, n=2 {:.3}, n=4 {:.3}, n=8 {:.3}, n=16 {:.3} (/255)",
        worst[0], worst[1], worst[2], worst[3], worst[4]
    );
    let chosen = ns
        .iter()
        .zip(worst)
        .find(|(_, e)| *e <= BUDGET)
        .map(|(n, _)| *n)
        .unwrap_or_else(|| panic!("không n <= 16 nào đạt {BUDGET}/255: {worst:?}"));
    assert_eq!(
        SEGMENTS, chosen,
        "SEGMENTS phải là n nhỏ nhất đạt {BUDGET}/255"
    );
    let wgsl = include_str!("../shadow.wgsl");
    assert!(
        wgsl.contains(&format!("const SHADOW_SEGMENTS: u32 = {SEGMENTS}u;")),
        "shadow.wgsl phải dùng cùng SEGMENTS"
    );
}

/// Kiểm chéo tham chiếu (PM P-8): (a) rect sắc, phần dải thẳng của mô hình so lời giải đóng erf của tham
/// chiếu `<= 1/255` (mọi σ của lưới); (b) mô hình `f64` với `n = 4.096` hội tụ (`n = 2.048` lệch `<= 0,05/255`)
/// và khớp tham chiếu số `<= 1/255` trên các ca bo góc của lưới (mẫu pixel). Sau kiểm chéo, mô hình `n =
/// 4.096` dùng được làm tham chiếu ở nơi tham chiếu số vượt trần công việc.
#[test]
fn model_cross_checks_the_cpu_reference() {
    let (mut sharp_worst, mut converge, mut numeric) = (0.0f64, 0.0f64, 0.0f64);
    let mut sampled = 0usize;
    for case in grid_cases() {
        if case.shape.radius == 0.0 {
            let closed =
                cref::sharp_rect_closed_form(&case.shape, case.sigma, case.size, case.size)
                    .expect("lời giải đóng");
            for j in 0..case.size {
                for i in 0..case.size {
                    let m = model_mask::<f64>(&case.shape, case.sigma, i, j, 1);
                    sharp_worst = sharp_worst.max((m - closed.at(i, j)).abs() * 255.0);
                }
            }
            continue;
        }
        // Bo góc: chỉ một phần ca và bốn pixel mỗi ca (n = 4.096 đắt ở bản debug).
        let ratio = case.shape.radius / case.sigma;
        if ![0.5, 2.0, 8.0, 32.0, 512.0].contains(&ratio) {
            continue;
        }
        let reference = cref::shadow_mask_numeric(&case.shape, case.sigma, case.size, case.size)
            .expect("tham chiếu");
        let last = case.size - 1;
        for (i, j) in [
            (0, 0),
            (last / 2, last / 2),
            (last / 2 + 1, last / 3),
            (last, last),
        ] {
            let fine = model_mask::<f64>(&case.shape, case.sigma, i, j, 4_096);
            let half = model_mask::<f64>(&case.shape, case.sigma, i, j, 2_048);
            converge = converge.max((fine - half).abs() * 255.0);
            numeric = numeric.max((fine - reference.at(i, j)).abs() * 255.0);
            sampled += 1;
        }
    }
    eprintln!(
        "MEASURED cross-check: rect sắc vs lời giải đóng {sharp_worst:.4}/255; n=2048 vs 4096 {converge:.5}/255; \
         n=4096 vs tham chiếu số {numeric:.3}/255 ({sampled} pixel)"
    );
    assert!(sharp_worst <= 1.0, "{sharp_worst}");
    assert!(converge <= 0.05, "{converge}");
    assert!(numeric <= 1.0, "{numeric}");
    assert!(sampled >= 100, "{sampled}");
}

/// Bước nhảy ở `SIGMA_IDENTITY_PX` (S-5, P-5): σ = 0,24 px là bóng sắc (mặt nạ khử răng cưa), σ = 0,26 px là
/// Gaussian; ở pixel có tâm cách mép 0,25 px về phía trong, lệch ≈ 0,09 (≈ 23/255).
#[test]
fn sigma_threshold_jump_is_measured() {
    let rect = rect_dp(10.0, 10.0, 20.0, 20.0);
    // Bóng ngoài dịch 0,25 px sang phải trên hình trong suốt; pixel 30 (tâm 30,5) nằm ngoài hình, trong bóng
    // 0,25 px (mép phải của hình bóng ở 30,75).
    let at = |sigma: f32| {
        let s = BoxShadow::new(Point::new(0.75, 0.0), sigma, Color::BLACK);
        let g = plan_shadow(&rect, &s, ShadowKind::Outer, 1.0).expect("vẽ");
        let inst = decoded(&shadow_instance(&g, [0.0; 4], (64, 64)));
        model::fragment(&inst, [30.5_f32, 20.5], SEGMENTS)[3]
    };
    let (below, above) = (at(0.24), at(0.26));
    eprintln!(
        "MEASURED sigma jump: σ 0,24 px {below:.4}, σ 0,26 px {above:.4}, lệch {:.4} ({:.1}/255)",
        above - below,
        (above - below) * 255.0
    );
    assert!((below - 0.75).abs() < 1e-5, "{below}");
    assert!((0.07..0.11).contains(&(above - below)), "{above}");
}

// ------------------------------------------------------------------------------------------ ngẫu nhiên

/// Một ca ngẫu nhiên: hình, bóng (dp), scale, loại.
struct RandomCase {
    rect: RectPrimitive,
    shadow: BoxShadow,
    scale: f32,
    kind: ShadowKind,
}

fn random_case(rng: &mut Rng, case: usize, max_sigma_px: f64) -> RandomCase {
    let scale = [1.0_f32, 1.25, 1.5, 2.0][case % 4];
    let s = f64::from(scale);
    let w = rng.range(2.0, 300.0);
    let h = rng.range(2.0, 300.0);
    let radius = match rng.below(3) {
        0 => 0.0,
        1 => 0.5 * w.min(h),
        _ => rng.range(0.0, 0.5 * w.min(h)),
    };
    let mut rect = rect_dp(
        rng.range(0.0, 700.0) as f32,
        rng.range(0.0, 700.0) as f32,
        w as f32,
        h as f32,
    )
    .rounded(radius as f32);
    if rng.below(4) == 0 {
        rect = rect.bordered(rng.range(0.0, 6.0) as f32, Color::BLACK);
    }
    let sigma = rng.log_range(0.1, max_sigma_px) / s;
    let shadow = BoxShadow::new(
        Point::new(rng.range(-16.0, 16.0) as f32, rng.range(-16.0, 16.0) as f32),
        sigma as f32,
        Color::new(
            rng.unit() as f32,
            rng.unit() as f32,
            rng.unit() as f32,
            rng.range(0.05, 1.0) as f32,
        ),
    )
    .with_spread(rng.range(-8.0, 8.0) as f32);
    let kind = if rng.below(2) == 0 {
        ShadowKind::Outer
    } else {
        ShadowKind::Inner
    };
    RandomCase {
        rect,
        shadow,
        scale,
        kind,
    }
}

/// Hình học `f64` của ca (pixel vật lý) như tham chiếu CPU dựng.
fn reference_geometry(c: &RandomCase) -> (RRect, Shadow) {
    let r = &c.rect.rect;
    let shape = RRect::new(
        f64::from(r.origin.x),
        f64::from(r.origin.y),
        f64::from(r.origin.x) + f64::from(r.size.width),
        f64::from(r.origin.y) + f64::from(r.size.height),
        f64::from(c.rect.corner_radius),
    )
    .scaled(f64::from(c.scale))
    .expect("hình");
    let s = c.shadow;
    let shadow = Shadow::new(
        f64::from(s.offset.x),
        f64::from(s.offset.y),
        f64::from(s.sigma),
        s.color,
    )
    .with_spread(f64::from(s.spread))
    .scaled(f64::from(c.scale))
    .expect("bóng");
    (shape, shadow)
}

/// Tâm pixel quanh vùng đáng chú ý của ca: mép hình bóng/lỗ (góc và cạnh), mép hình.
fn interesting_pixels(rng: &mut Rng, target: [f64; 4], count: usize) -> Vec<(i64, i64)> {
    let [x, y, w, h] = target;
    (0..count)
        .map(|_| {
            let (px, py) = match rng.below(3) {
                0 => (
                    x + w * f64::from(rng.below(2) as u32),
                    y + h * f64::from(rng.below(2) as u32),
                ),
                1 => (
                    x + rng.range(0.0, w.max(0.0)),
                    y + h * f64::from(rng.below(2) as u32),
                ),
                _ => (
                    x + w * f64::from(rng.below(2) as u32),
                    y + rng.range(0.0, h.max(0.0)),
                ),
            };
            let jitter = 12.0;
            (
                (px + rng.range(-jitter, jitter)).floor() as i64,
                (py + rng.range(-jitter, jitter)).floor() as i64,
            )
        })
        .collect()
}

/// 4.1: 2.000 ca ngẫu nhiên (seed cố định) × 8 pixel: mô hình `f32` của shader (đọc byte instance do bộ mã
/// hoá sinh) lệch mô hình `f64` (dựng độc lập từ hình học của tham chiếu, cùng `SEGMENTS`) `<= 1/255` mỗi
/// kênh premultiplied; cộng 200 ca σ tới 256 px. Toạ độ tới khoảng 2.100 px. Mỗi kênh của cả hai mô hình
/// phải hữu hạn TRƯỚC khi tính lệch (Codex shadow-r3 #3: `f64::max` bỏ qua NaN).
#[test]
fn shader_model_matches_the_f64_model_on_random_cases() {
    const SEED: u64 = 0x5eed_0019_5ad0_0002;
    let mut rng = Rng(SEED);
    let (mut compared, mut worst) = (0usize, 0.0f64);
    for case in 0..2_200 {
        let max_sigma = if case < 2_000 { 32.0 } else { 256.0 };
        let c = random_case(&mut rng, case, max_sigma);
        let Ok(g) = plan_shadow(&c.rect, &c.shadow, c.kind, c.scale) else {
            continue;
        };
        let narrow = decoded(&shadow_instance(&g, [0.0; 4], (4096, 4096)));
        let (shape, shadow) = reference_geometry(&c);
        let wide = instance_f64(&shape, &shadow, c.kind, f64::from(g.border));
        let target = [wide[4], wide[5], wide[6], wide[7]];
        for (i, j) in interesting_pixels(&mut rng, target, 8) {
            let p = [i as f64 + 0.5, j as f64 + 0.5];
            let a = model::fragment(&narrow, [p[0] as f32, p[1] as f32], SEGMENTS);
            let b = model::fragment(&wide, p, SEGMENTS);
            let at = || {
                format!(
                    "seed {SEED:#x} ca {case} pixel ({i}, {j}): f32 {a:?} f64 {b:?}; {:?} {:?} scale {} {:?}",
                    c.rect, c.shadow, c.scale, c.kind
                )
            };
            assert!(
                b.iter().all(|v| v.is_finite()),
                "{}: f64 không hữu hạn",
                at()
            );
            let diff =
                channel_error(&a, &b).unwrap_or_else(|| panic!("{}: f32 không hữu hạn", at()));
            worst = worst.max(diff);
            compared += 1;
            assert!(diff <= 1.0, "{}: lệch {diff}/255", at());
        }
    }
    eprintln!("MEASURED f32 vs f64: {compared} pixel, lệch tối đa {worst:.3}/255");
    assert!(compared >= 14_000, "{compared}");
}

/// 4.1: 2.000 ca ngẫu nhiên (hình không viền, σ `<= 32` px) × ảnh 6 × 6 quanh mép bóng: mô hình `f64`
/// (`SEGMENTS`) so tham chiếu CPU (`outer_shadow`/`inner_shadow`, màu trắng đục nên giá trị là độ phủ):
/// `<= 4/255` với hình bo góc, `<= 1/255` với rect sắc (hình bóng/lỗ sắc: tham chiếu là lời giải đóng khi số
/// đoạn không dùng).
///
/// Codex shadow-r2 #2: số lượt sinh có trần (`ATTEMPTS`); mỗi lý do loại đếm riêng. `plan_shadow` phải khớp oracle
/// chính xác ([`oracle`]) ở mọi ca, ngược lại lỗi ngay (kèm seed, số ca); ca tham chiếu từ chối
/// (`OutOfDomain`: hình bo góc hẹp hơn bước lưới) không so. Thiếu 2.000 ca sau trần, hay tỉ lệ loại vượt 10 %,
/// thì lỗi kèm seed, số lượt và từng lý do.
#[test]
fn f64_model_matches_the_cpu_reference_on_random_cases() {
    const SEED: u64 = 0x5eed_0019_5ad0_0003;
    const WANTED: usize = 2_000;
    const ATTEMPTS: usize = 20_000;
    let mut rng = Rng(SEED);
    let (mut cases, mut skipped, mut refused, mut attempts) = (0usize, 0usize, 0usize, 0usize);
    let (mut worst_round, mut worst_sharp) = (0.0f64, 0.0f64);
    for case in 1..=ATTEMPTS {
        if cases == WANTED {
            break;
        }
        attempts = case;
        let mut c = random_case(&mut rng, case, 32.0);
        c.rect.border = None;
        c.shadow.color = Color::WHITE;
        let plan = plan_shadow(&c.rect, &c.shadow, c.kind, c.scale);
        let expected = oracle(&c.rect, &c.shadow, c.kind, c.scale);
        if let Err(why) = agrees(&plan, &expected) {
            panic!(
                "seed {SEED:#x} ca {case}: {why}; {:?} {:?} scale {} {:?}",
                c.rect, c.shadow, c.scale, c.kind
            );
        }
        if plan.is_err() {
            skipped += 1;
            continue;
        }
        let (shape, shadow) = reference_geometry(&c);
        let shadow = if shadow.sigma < f64::from(crate::graphics::effect::SIGMA_IDENTITY_PX) {
            Shadow {
                sigma: 0.0,
                ..shadow
            }
        } else {
            shadow
        };
        let inst = instance_f64(&shape, &shadow, c.kind, 0.0);
        let target = [inst[4], inst[5], inst[6], inst[7]];
        let (ox, oy) = interesting_pixels(&mut rng, target, 1)[0];
        let (ox, oy) = ((ox - 3) as f64, (oy - 3) as f64);
        // Dịch hình học để ô 6 × 6 nằm ở gốc ảnh tham chiếu (dịch nguyên, chính xác trong `f64`).
        let moved = RRect::new(
            shape.x0 - ox,
            shape.y0 - oy,
            shape.x1 - ox,
            shape.y1 - oy,
            shape.radius,
        );
        let reference = match c.kind {
            ShadowKind::Outer => cref::outer_shadow(&moved, &shadow, 6, 6),
            ShadowKind::Inner => cref::inner_shadow(&moved, &shadow, 6, 6),
        };
        let reference = match reference {
            Ok(image) => image,
            Err(cref::RefError::OutOfDomain) => {
                refused += 1;
                continue;
            }
            Err(e) => panic!("seed {SEED:#x} ca {case}: tham chiếu {e:?}"),
        };
        cases += 1;
        let moved_inst = instance_f64(&moved, &shadow, c.kind, 0.0);
        let rounded = moved_inst[13] > 0.0 && moved_inst[14] > 0.0;
        for j in 0..6u32 {
            for i in 0..6u32 {
                let p = [f64::from(i) + 0.5, f64::from(j) + 0.5];
                let got = model::fragment(&moved_inst, p, SEGMENTS)[3];
                let diff = (got - reference.at(i, j)[3]).abs() * 255.0;
                let limit = if rounded { 4.0 } else { 1.0 };
                if rounded {
                    worst_round = worst_round.max(diff);
                } else {
                    worst_sharp = worst_sharp.max(diff);
                }
                assert!(
                    diff <= limit,
                    "seed {SEED:#x} ca {case} pixel ({i}, {j}) + ({ox}, {oy}): mô hình {got} tham chiếu {} \
                     lệch {diff}/255 > {limit}; {:?} {:?} scale {} {:?}",
                    reference.at(i, j)[3],
                    c.rect,
                    c.shadow,
                    c.scale,
                    c.kind
                );
            }
        }
    }
    eprintln!(
        "MEASURED f64 vs CPU-REF: {cases} ca sau {attempts} lượt (bỏ {skipped}, từ chối {refused}), bo góc \
         {worst_round:.3}/255, sắc {worst_sharp:.3}/255"
    );
    assert_eq!(
        cases, WANTED,
        "seed {SEED:#x}: {cases}/{WANTED} ca sau {attempts} lượt (bỏ {skipped}, từ chối {refused})"
    );
    assert!(
        10 * (skipped + refused) <= attempts,
        "seed {SEED:#x}: loại {} / {attempts} lượt > 10 % (bỏ {skipped}, từ chối {refused})",
        skipped + refused
    );
}

// ------------------------------------------------------------------------------------------ oracle chính xác

/// Cận `|x|, |y|` của mọi tâm pixel của mọi đích (cạnh texture `<= 2^16`).
const DRAWABLE_BOUND: f64 = 65_536.0;
/// Cạnh của đích dùng để PHÂN LOẠI vị trí bóng (`Truth::placement`, chỉ để đếm độ phủ của bộ sinh): `[0, 2^14]²`,
/// đích lớn nhất thường gặp. Miền `±2^15` px và kẹp `2^14` px giữ hình bóng trong `±2^16`, nên với vùng
/// `[−2^16, 2^16]²` loại "xa vùng vẽ" không còn xảy ra.
const PLACEMENT_BOUND: f64 = 16_384.0;
/// Số mũ của cận miền hình (`2^15` px, cả biên và cỡ), viết lại ở đây cho oracle độc lập (KHÔNG đọc
/// `SHAPE_DOMAIN_PX`: nới hằng đó là đột biến mà oracle phải bắt).
const ORACLE_SHAPE_LOG2: i32 = 15;
/// Số mũ của cận kẹp tham số (`2^14` px), độc lập với `PARAM_CLAMP_PX`.
const ORACLE_CLAMP_LOG2: i32 = 14;
/// Trần sai số mã hoá `f32` của mỗi số hình học của hộp bóng (`2^-9` px, chứng minh (c) của `plan_shadow`).
const ENCODE_BOUND_PX: f64 = 1.0 / 512.0;
/// Số mũ của lưới (`2^-32` px).
const ORACLE_GRID_LOG2: i32 = 32;

/// Số nhị phân chính xác `m · 2^e` (`m` nguyên có dấu).
#[derive(Debug, Clone, Copy)]
struct Dyadic {
    m: i128,
    e: i32,
}

impl Dyadic {
    /// Giá trị chính xác của một `f32` hữu hạn, đọc từ bit (dấu, mũ, phần định trị); không phép `f64` nào.
    fn of(v: f32) -> Self {
        assert!(v.is_finite(), "{v}");
        let bits = v.to_bits();
        let exponent = ((bits >> 23) & 0xff) as i32;
        let fraction = i128::from(bits & 0x7f_ffff);
        let (m, e) = if exponent == 0 {
            (fraction, -149)
        } else {
            (fraction | (1 << 23), exponent - 150)
        };
        Self {
            m: if bits >> 31 == 1 { -m } else { m },
            e,
        }
    }

    /// Tích chính xác (hai `f32`: `|m| < 2^48`).
    fn times(self, other: Self) -> Self {
        Self {
            m: self.m * other.m,
            e: self.e + other.e,
        }
    }

    /// `|self| <= 2^k`.
    fn within(self, k: i32) -> bool {
        let room = k - self.e;
        if room < 0 {
            self.m == 0
        } else {
            room >= 100 || self.m.abs() <= 1i128 << room
        }
    }

    /// Kẹp vào `[−2^k, 2^k]`.
    fn clamped(self, k: i32) -> Self {
        if self.within(k) {
            self
        } else {
            Self {
                m: self.m.signum(),
                e: k,
            }
        }
    }

    /// Số đơn vị lưới (`2^-32` px) gần nhất, nửa làm tròn ra xa 0, bằng dịch bit trên số nguyên. Cần
    /// `|self| <= 2^25`.
    fn grid(self) -> i128 {
        let shift = self.e + ORACLE_GRID_LOG2;
        let magnitude = self.m.abs();
        let units = if shift >= 0 {
            magnitude << shift
        } else if shift < -100 {
            0
        } else {
            (magnitude + (1i128 << (-shift - 1))) >> -shift
        };
        self.m.signum() * units
    }
}

/// `f32` gần nhất của `u · 2^-32` (`i128 as f32` làm tròn đúng; chia luỹ thừa 2 không làm tròn).
fn grid_f32(u: i128) -> f32 {
    u as f32 / 4_294_967_296.0
}

/// Bóng được vẽ theo oracle: instance kỳ vọng (màu so riêng) và hình học chính xác (đơn vị lưới `2^-32` px).
#[derive(Debug, Clone, Copy)]
struct Exact {
    kind: ShadowKind,
    shape: [f32; 4],
    shape_radius: f32,
    border: f32,
    sigma: f32,
    target: [f32; 4],
    target_radius: f32,
    /// Màu premultiplied tuyến tính của tham chiếu CPU (`f64`).
    color: [f64; 4],
    /// Hộp `[x0, y0, x1, y1]` của `T`/`H`; `None`: lỗ rỗng.
    edges: Option<[i128; 4]>,
    /// `2ρ`.
    rho2: i128,
    /// Có tham số (offset, spread, σ px) chạm kẹp `2^14` px.
    clamped: bool,
}

/// Kết luận của oracle.
#[derive(Debug, Clone, Copy)]
enum Expect {
    Skip(Skip),
    Draw(Exact),
}

/// Oracle CHÍNH XÁC, độc lập với mã của `plan_shadow`: kẹp P-9 và kẹp `±2^14` px như công bố; kiểm miền, nhân
/// `offset × scale` và lượng tử về lưới `2^-32` px bằng số học nguyên `i128` trên bit của `f32` (không phép `f64`
/// nào); dựng HAI BIÊN của hình bóng/lỗ theo định nghĩa (`x − g + d` và `x + w + g + d`, khác cách `plan_shadow`
/// tính gốc rồi cỡ); rồi làm tròn đúng về `f32`. Trong miền không còn sai số: `plan_shadow` phải khớp từng số.
fn oracle(rect: &RectPrimitive, shadow: &BoxShadow, kind: ShadowKind, scale: f32) -> Expect {
    use crate::graphics::effect::{MAX_EFFECT_SIGMA_DP, SIGMA_IDENTITY_PX};
    let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
    let (ox, oy, spread) = (
        finite(shadow.offset.x),
        finite(shadow.offset.y),
        finite(shadow.spread),
    );
    let sigma_dp = if shadow.sigma >= 0.0 {
        shadow.sigma.min(MAX_EFFECT_SIGMA_DP)
    } else {
        0.0
    };
    if shadow.color.a.is_nan() || shadow.color.a <= 0.0 {
        return Expect::Skip(Skip::Transparent);
    }
    let sigma = (sigma_dp * scale).min(16_384.0);
    let sharp = sigma < SIGMA_IDENTITY_PX;
    if sharp && ox == 0.0 && oy == 0.0 && spread <= 0.0 {
        return Expect::Skip(Skip::Identity);
    }
    let r = &rect.rect;
    let shape = [
        r.origin.x * scale,
        r.origin.y * scale,
        r.size.width.max(0.0) * scale,
        r.size.height.max(0.0) * scale,
    ];
    let shape_radius = rect.effective_corner_radius() * scale;
    let border = match kind {
        ShadowKind::Outer => 0.0,
        ShadowKind::Inner => rect.effective_border_width() * scale,
    };
    if !(shape.iter().all(|v| v.is_finite()) && shape_radius.is_finite() && border.is_finite()) {
        return Expect::Skip(Skip::OutOfDomain);
    }
    let [x, y, w, h] = shape.map(Dyadic::of);
    let radius = Dyadic::of(shape_radius);
    let n = ORACLE_SHAPE_LOG2;
    if !(x.within(n) && y.within(n) && w.within(n) && h.within(n) && radius.within(n)) {
        return Expect::Skip(Skip::OutOfDomain);
    }
    let [x, y, w, h, radius] = [x, y, w, h, radius].map(Dyadic::grid);
    let bound = 1i128 << (n + ORACLE_GRID_LOG2);
    if (x + w).abs() > bound || (y + h).abs() > bound {
        return Expect::Skip(Skip::OutOfDomain);
    }
    let k = Dyadic::of(scale);
    let mut clamped = sigma_dp * scale > 16_384.0;
    let mut param = |v: f32| {
        let px = Dyadic::of(v).times(k);
        clamped |= !px.within(ORACLE_CLAMP_LOG2);
        px.clamped(ORACLE_CLAMP_LOG2).grid()
    };
    let (dx, dy, s) = (param(ox), param(oy), param(spread));
    // Định nghĩa: bóng ngoài dịch `d`, nới `s` mỗi cạnh; bóng trong co `s` mỗi cạnh, dịch `d`. Hai biên mỗi trục.
    let g = match kind {
        ShadowKind::Outer => s,
        ShadowKind::Inner => -s,
    };
    let edges = [x - g + dx, y - g + dy, x + w + g + dx, y + h + g + dy];
    let (target, target_radius, edges, rho2) = if edges[0] < edges[2] && edges[1] < edges[3] {
        let short = (edges[2] - edges[0]).min(edges[3] - edges[1]);
        let rho2 = (2 * (radius + g)).clamp(0, short);
        (
            [
                grid_f32(edges[0]),
                grid_f32(edges[1]),
                grid_f32(edges[2] - edges[0]),
                grid_f32(edges[3] - edges[1]),
            ],
            grid_f32(rho2) / 2.0,
            Some(edges),
            rho2,
        )
    } else if kind == ShadowKind::Outer {
        return Expect::Skip(Skip::Empty);
    } else {
        ([0.0; 4], 0.0, None, 0)
    };
    Expect::Draw(Exact {
        kind,
        shape,
        shape_radius,
        border,
        sigma: if sharp { 0.0 } else { sigma },
        target,
        target_radius,
        color: premultiplied_linear(shadow.color).expect("màu hợp lệ"),
        edges,
        rho2,
        clamped,
    })
}

/// `Ok` nếu `plan` khớp `expected`: cùng lý do bỏ, hoặc cùng TỪNG số hình học của instance (`==`, không dung
/// sai) và màu lệch `<= 1e-5` (màu đổi sRGB → tuyến tính bằng `f32` ở bộ mã hoá, `f64` ở tham chiếu).
fn agrees(plan: &Result<ShadowGeometry, Skip>, expected: &Expect) -> Result<(), String> {
    match (plan, expected) {
        (Err(a), Expect::Skip(b)) if a == b => Ok(()),
        (Ok(g), Expect::Draw(e)) => {
            let geometry = g.kind == e.kind
                && g.shape == e.shape
                && g.shape_radius == e.shape_radius
                && g.border == e.border
                && g.sigma == e.sigma
                && g.target == e.target
                && g.target_radius == e.target_radius;
            let color = g
                .color
                .iter()
                .zip(e.color)
                .all(|(a, b)| (f64::from(*a) - b).abs() <= 1e-5);
            if geometry && color {
                Ok(())
            } else {
                Err(format!("plan_shadow {g:?} ≠ oracle {e:?}"))
            }
        }
        (plan, expected) => Err(format!("plan_shadow {plan:?} ≠ oracle {expected:?}")),
    }
}

/// Lệch lớn nhất (đơn vị 1/255) giữa đầu ra mô hình shader `got` và kỳ vọng `want`; `None` nếu một kênh của
/// `got` không hữu hạn. Kiểm TỪNG kênh trước khi so: `f64::max` giữ toán hạng hữu hạn nên NaN sẽ lọt (Codex
/// shadow-r3 #3).
fn channel_error<R: Real>(got: &[R; 4], want: &[f64; 4]) -> Option<f64> {
    let mut worst = 0.0f64;
    for (a, b) in got.iter().zip(want) {
        let a = a.wide();
        if !a.is_finite() {
            return None;
        }
        worst = worst.max((a - b).abs());
    }
    Some(worst * 255.0)
}

// ------------------------------------------------------------------------------------------ giá trị kỳ vọng ở pixel

/// Bóng thật (pixel vật lý, `f64`) dựng từ oracle: hộp `[x0, y0, x1, y1]`.
#[derive(Debug, Clone, Copy)]
struct Truth {
    kind: ShadowKind,
    /// Hình `S`: instance `f32` của hình, đổi sang `f64`.
    shape: [f64; 4],
    shape_radius: f64,
    /// Hình có cạnh dưới 1 px (gồm hình rỗng): độ phủ là diện tích phần chung với pixel (issue #263). Xét trên `f32`,
    /// vì `x + w` bằng `f64` có thể làm tròn mất `w`.
    shape_thin: bool,
    /// Viền px (bóng trong), 0 với bóng ngoài.
    border: f64,
    /// Hình bóng `T` hoặc lỗ `H` (`[0, 0, 0, 0]`: lỗ rỗng).
    target: [f64; 4],
    target_radius: f64,
    /// σ px; 0 ⇒ bóng sắc.
    sigma: f64,
    /// Màu tuyến tính premultiplied (tham chiếu CPU).
    color: [f64; 4],
}

impl Truth {
    fn of(e: &Exact) -> Self {
        let [x, y, w, h] = e.shape.map(f64::from);
        let unit = 2.0_f64.powi(-ORACLE_GRID_LOG2);
        Self {
            kind: e.kind,
            shape: [x, y, x + w, y + h],
            shape_radius: f64::from(e.shape_radius),
            shape_thin: w.min(h) < 1.0,
            border: f64::from(e.border),
            target: e.edges.map_or([0.0; 4], |b| b.map(|v| v as f64 * unit)),
            target_radius: e.rho2 as f64 * unit * 0.5,
            sigma: f64::from(e.sigma),
            color: e.color,
        }
    }

    /// Vị trí của bóng so với vùng vẽ `D = [0, PLACEMENT_BOUND]²` (chỉ để đếm độ phủ của bộ sinh).
    fn placement(&self) -> &'static str {
        let b = self.target;
        if !(b[0] < b[2] && b[1] < b[3]) {
            return "lỗ rỗng";
        }
        let d = PLACEMENT_BOUND;
        let region = match self.kind {
            ShadowKind::Outer => [0.0, 0.0, d, d],
            ShadowKind::Inner => {
                let s = self.shape;
                [
                    (s[0] - 1.0).max(0.0),
                    (s[1] - 1.0).max(0.0),
                    (s[2] + 1.0).min(d),
                    (s[3] + 1.0).min(d),
                ]
            }
        };
        if !(region[0] < region[2] && region[1] < region[3]) {
            return "hình ngoài mọi đích";
        }
        let pad = 3.0 * self.sigma + 1.0;
        if b[0] - pad > region[2]
            || b[2] + pad < region[0]
            || b[1] - pad > region[3]
            || b[3] + pad < region[1]
        {
            return "xa vùng vẽ";
        }
        let corners = [
            [region[0], region[1]],
            [region[2], region[1]],
            [region[0], region[3]],
            [region[2], region[3]],
        ];
        if corners
            .iter()
            .all(|&p| signed_distance(b, self.target_radius, p) < -pad)
        {
            "phủ kín"
        } else {
            "cắt qua"
        }
    }
}

/// Khoảng cách có dấu tới hình bo góc hộp `b`, bán kính `radius`, tại `p` (công thức `rounded_box_distance`
/// của `rect.wgsl`, bằng `f64`).
fn signed_distance(b: [f64; 4], radius: f64, p: [f64; 2]) -> f64 {
    let half = [0.5 * (b[2] - b[0]), 0.5 * (b[3] - b[1])];
    let qx = (p[0] - (b[0] + half[0])).abs() - half[0] + radius;
    let qy = (p[1] - (b[1] + half[1])).abs() - half[1] + radius;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
}

/// Diện tích phần chung của pixel tâm `p` và hộp `b` thu vào `inset` ở mỗi mép.
fn pixel_overlap(b: [f64; 4], inset: f64, p: [f64; 2]) -> f64 {
    let along = |i: usize| {
        let (lo, hi) = (b[i] + inset, b[i + 2] - inset);
        (hi.min(p[i] + 0.5) - lo.max(p[i] - 0.5)).max(0.0)
    };
    along(0) * along(1)
}

/// Cách biết giá trị kỳ vọng ở một pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Probe {
    /// Mặt nạ bão hoà ở 1 (pixel sâu trong hình bóng/lỗ `>= 6σ + 1` px, tính được ở mọi độ lớn toạ độ).
    Full,
    /// Mặt nạ bão hoà ở 0.
    Empty,
    /// Toạ độ vừa phải (`<= 10^7`): mô hình `f64` của thuật toán trên hình học thật.
    Exact,
}

/// Giá trị premultiplied kỳ vọng của bóng thật `t` tại tâm pixel `p`, hoặc `None` khi `f64` không đủ chính xác
/// để biết (toạ độ rất lớn và pixel nằm trong dải chuyển).
fn expected_at(t: &Truth, p: [f64; 2]) -> Option<([f64; 4], Probe)> {
    let scale_of = |b: &[f64; 4], r: f64| {
        b.iter()
            .fold(p[0].abs().max(p[1].abs()).max(r), |m, v| m.max(v.abs()))
    };
    let ramp = |v: f64| (0.5 - v).clamp(0.0, 1.0);
    // Hệ số của hình: ngoài `1 − M_S`, trong `K` (độ phủ bên trong viền).
    let edge = signed_distance(t.shape, t.shape_radius, p) + t.border;
    let err = scale_of(&t.shape, t.shape_radius.max(t.border)) * 1e-14;
    if !t.shape_thin && err > 1e-7 && (-0.5 - err..=0.5 + err).contains(&edge) {
        return None;
    }
    let k = if t.shape_thin {
        pixel_overlap(t.shape, t.border, p)
    } else {
        ramp(edge)
    };
    let clip = match t.kind {
        ShadowKind::Outer => 1.0 - k,
        ShadowKind::Inner => k,
    };
    let b = t.target;
    let (mask, probe) = if !(b[0] < b[2] && b[1] < b[3]) {
        (0.0, Probe::Empty)
    } else {
        let d = signed_distance(b, t.target_radius, p);
        let err = scale_of(&b, t.target_radius) * 1e-14;
        let reach = if t.sigma > 0.0 {
            6.0 * t.sigma + 1.0
        } else {
            0.5
        };
        if d <= -(reach + err) {
            (1.0, Probe::Full)
        } else if d >= reach + err {
            (0.0, Probe::Empty)
        } else if err <= 1e-7 {
            let m = if t.sigma == 0.0 {
                ramp(d)
            } else {
                let half = [0.5 * (b[2] - b[0]), 0.5 * (b[3] - b[1])];
                model::blur(
                    p[0] - (b[0] + half[0]),
                    p[1] - (b[1] + half[1]),
                    half[0],
                    half[1],
                    t.target_radius,
                    t.sigma,
                    SEGMENTS,
                )
                .clamp(0.0, 1.0)
            };
            (m, Probe::Exact)
        } else {
            return None;
        }
    };
    let cover = match t.kind {
        ShadowKind::Outer => mask * clip,
        ShadowKind::Inner => (1.0 - mask) * clip,
    };
    Some((t.color.map(|c| c * cover), probe))
}

/// Tâm pixel để so giá trị: hai pixel gần mép hình bóng/lỗ, hai gần mép hình (kẹp vào vùng vẽ, lệch
/// `±(2σ + 3)` px), một gần gốc, một bất kỳ trong vùng vẽ.
fn probe_points(rng: &mut Rng, t: &Truth) -> Vec<[f64; 2]> {
    let pixel = |v: f64| v.clamp(-DRAWABLE_BOUND, DRAWABLE_BOUND - 1.0).floor() + 0.5;
    let jitter = 2.0 * t.sigma + 3.0;
    let mut out = Vec::new();
    for b in [t.target, t.shape] {
        for _ in 0..2 {
            let along = |rng: &mut Rng, lo: f64, hi: f64| {
                rng.range(lo.max(-DRAWABLE_BOUND), hi.min(DRAWABLE_BOUND))
            };
            let side = |rng: &mut Rng, lo: f64, hi: f64| if rng.below(2) == 0 { lo } else { hi };
            let (x, y) = if rng.below(2) == 0 {
                (side(rng, b[0], b[2]), along(rng, b[1], b[3]))
            } else {
                (along(rng, b[0], b[2]), side(rng, b[1], b[3]))
            };
            out.push([
                pixel(x + rng.range(-jitter, jitter)),
                pixel(y + rng.range(-jitter, jitter)),
            ]);
        }
    }
    out.push([
        pixel(rng.range(-64.0, 600.0)),
        pixel(rng.range(-64.0, 600.0)),
    ]);
    out.push([
        pixel(rng.range(-DRAWABLE_BOUND, DRAWABLE_BOUND)),
        pixel(rng.range(-DRAWABLE_BOUND, DRAWABLE_BOUND)),
    ]);
    out
}

/// Độ lớn toạ độ mà phép tính `f32` của shader thật sự dùng tại `p` cho hộp `b = [x, y, rộng, cao]` (bán kính
/// `radius`): `|p|`, cộng `|x|, |rộng|` (hay `|y|, |cao|`) của trục nào `p` không nằm sâu trong dải của hộp theo
/// trục đó. Sâu: `> 8σ + 2 + radius` cộng sai số `f32` của chính trục đó (`16 ulp` của toạ độ trục), nên số hạng
/// của trục đã bão hoà cả trong `f32` và sai số của nó không tới đầu ra. Toạ độ lớn (hình tới `2^15` px, hình bóng
/// tới `2^16` px, pixel tới `2^16` px) có bước `f32` tới `2^-7` px trong phép tính của shader: dung sai nới theo.
fn relevant_scale(b: &[f32], radius: f32, sigma: f64, p: [f64; 2]) -> f64 {
    let mut m = p[0].abs().max(p[1].abs());
    for axis in 0..2 {
        let (o, size) = (f64::from(b[axis]), f64::from(b[axis + 2]));
        if size <= 0.0 {
            continue;
        }
        let q = (p[axis] - (o + 0.5 * size)).abs() - 0.5 * size;
        let own = 16.0 * f32_step(o.abs().max(size));
        if q > -(8.0 * sigma + 2.0 + f64::from(radius) + own) {
            m = m.max(o.abs()).max(size.abs());
        }
    }
    m
}

/// Bước `f32` (ulp) ở độ lớn `m`.
fn f32_step(m: f64) -> f64 {
    if m < 1.0 {
        2.0_f64.powi(-23)
    } else {
        2.0_f64.powi(m.log2().floor() as i32 - 23)
    }
}

/// Sai số mã hoá `f32` (px) của hộp bóng/lỗ đã mã hoá (`target`, `target_radius`) so hình học chính xác `e` trên
/// lưới số nguyên: `(lớn nhất của một số: gốc, cỡ, bán kính; lớn nhất của một biên xa: x + w, y + h)`. Lỗ rỗng:
/// `(0, 0)`. Mọi phép `f64` ở đây chính xác (đơn vị lưới `<= 2^49`, tổng hai `f32` có độ lớn `<= 2^16`).
fn encoding_error(target: [f32; 4], target_radius: f32, e: &Exact) -> (f64, f64) {
    let Some(b) = e.edges else {
        return (0.0, 0.0);
    };
    let unit = 2.0_f64.powi(-ORACLE_GRID_LOG2);
    let exact = [b[0], b[1], b[2] - b[0], b[3] - b[1]].map(|u| u as f64 * unit);
    let got = target.map(f64::from);
    let mut one = (f64::from(target_radius) - e.rho2 as f64 * unit * 0.5).abs();
    for (a, b) in got.iter().zip(exact) {
        one = one.max((a - b).abs());
    }
    let far = |i: usize| ((got[i] + got[i + 2]) - b[i + 2] as f64 * unit).abs();
    (one, far(0).max(far(1)))
}

/// Bộ đếm của một lượt so với oracle.
#[derive(Default)]
struct Tally {
    /// Số ca theo kết luận: `bỏ <lý do>` hoặc `vẽ <vị trí>`.
    outcomes: std::collections::BTreeMap<String, usize>,
    /// Ca được vẽ có tham số chạm kẹp `2^14` px.
    clamped: usize,
    /// Sai số mã hoá lớn nhất (px) của một số hình học của hộp bóng (gốc, cỡ, bán kính) so lưới số nguyên.
    worst_encode: f64,
    /// Sai số mã hoá lớn nhất (px) của một biên (`x + w`, `y + h`) của hộp bóng đã mã hoá.
    worst_edge: f64,
    drawn: usize,
    full: usize,
    empty: usize,
    exact: usize,
    unknown: usize,
    worst: f64,
    worst_tight: f64,
    tight: usize,
}

impl Tally {
    fn count(&self, key: &str) -> usize {
        self.outcomes.get(key).copied().unwrap_or(0)
    }

    /// Sàn số ca: bộ sinh hỏng (không còn phủ loại ca này) thì đỏ.
    fn floor(&self, seed: u64, name: &str, n: usize, min: usize) {
        assert!(
            n >= min,
            "seed {seed:#x}: {name} = {n} < {min}: bộ sinh không còn phủ ca này; {:?}",
            self.outcomes
        );
    }
}

/// So `plan_shadow` với [`oracle`] ở ca `c` (khác ⇒ lỗi ngay, in `at()`), rồi với bóng được vẽ: instance (đọc lại
/// từ byte) hữu hạn; ở 6 pixel, MỖI kênh của mô hình `f32` của shader hữu hạn và khớp giá trị kỳ vọng
/// (`expected_at`) với dung sai `2/255 + 16 ulp_f32(M)` của độ phủ, `M` là toạ độ lớn nhất trên các trục quyết định
/// khoảng cách tại pixel đó (`relevant_scale`).
fn check_case(c: &RandomCase, rng: &mut Rng, at: &dyn Fn() -> String, tally: &mut Tally) {
    let plan = plan_shadow(&c.rect, &c.shadow, c.kind, c.scale);
    let expected = oracle(&c.rect, &c.shadow, c.kind, c.scale);
    if let Err(why) = agrees(&plan, &expected) {
        panic!("{}: {why}", at());
    }
    let (g, exact) = match (plan, expected) {
        (Ok(g), Expect::Draw(exact)) => (g, exact),
        (Err(skip), _) => {
            *tally.outcomes.entry(format!("bỏ {skip:?}")).or_default() += 1;
            return;
        }
        _ => unreachable!("đã khớp oracle"),
    };
    tally.drawn += 1;
    tally.clamped += usize::from(exact.clamped);
    // Chứng minh (c) của `plan_shadow`: mỗi số hình học `<= 2^-9` px, mỗi biên xa `<= 2^-8` px so lưới số nguyên.
    let (one, edge) = encoding_error(g.target, g.target_radius, &exact);
    tally.worst_encode = tally.worst_encode.max(one);
    tally.worst_edge = tally.worst_edge.max(edge);
    assert!(
        one <= ENCODE_BOUND_PX && edge <= 2.0 * ENCODE_BOUND_PX,
        "{}: mã hoá f32 lệch lưới {one:e} px (một số, trần 2^-9), {edge:e} px (biên, trần 2^-8); instance {g:?}",
        at()
    );
    let truth = Truth::of(&exact);
    *tally
        .outcomes
        .entry(format!("vẽ {}", truth.placement()))
        .or_default() += 1;
    let inst = decoded(&shadow_instance(&g, [0.0; 4], (1, 1)));
    assert!(
        inst.iter().all(|v| v.is_finite()),
        "{}: instance không hữu hạn {inst:?}",
        at()
    );
    for p in probe_points(rng, &truth) {
        let Some((want, probe)) = expected_at(&truth, p) else {
            tally.unknown += 1;
            continue;
        };
        match probe {
            Probe::Full => tally.full += 1,
            Probe::Empty => tally.empty += 1,
            Probe::Exact => tally.exact += 1,
        }
        let got = model::fragment(&inst, [p[0] as f32, p[1] as f32], SEGMENTS);
        let scale = relevant_scale(&inst[0..4], inst[12], truth.sigma, p).max(relevant_scale(
            &inst[4..8],
            inst[13],
            truth.sigma,
            p,
        ));
        let tolerance = 2.0 + 255.0 * 16.0 * f32_step(scale);
        let diff = channel_error(&got, &want).unwrap_or_else(|| {
            panic!(
                "{}: pixel {p:?} ({probe:?}): đầu ra shader không hữu hạn {got:?}; instance {g:?}",
                at()
            )
        });
        tally.worst = tally.worst.max(diff);
        if tolerance <= 3.0 {
            tally.worst_tight = tally.worst_tight.max(diff);
            tally.tight += 1;
        }
        assert!(
            diff <= tolerance,
            "{}: pixel {p:?} ({probe:?}): shader {got:?} kỳ vọng {want:?} lệch {diff}/255 > {tolerance}; \
             instance {g:?}; thật {truth:?}",
            at()
        );
    }
}

/// In bộ đếm của một lượt.
fn report(name: &str, cases: usize, tally: &Tally) {
    eprintln!(
        "MEASURED {name}: {cases} ca, {:?}; đã vẽ {} (chạm kẹp {}); mã hoá f32 lệch lưới tối đa {:.3e} px (một số), \
         {:.3e} px (biên); pixel: bão hoà 1 {}, bão hoà 0 {}, chính xác {}, không biết {}; lệch lớn nhất {:.3}/255 ở \
         {} pixel dung sai <= 3/255, {:.3}/255 mọi pixel",
        tally.outcomes,
        tally.drawn,
        tally.clamped,
        tally.worst_encode,
        tally.worst_edge,
        tally.full,
        tally.empty,
        tally.exact,
        tally.unknown,
        tally.worst_tight,
        tally.tight,
        tally.worst
    );
}

// ------------------------------------------------------------------------------------------ bộ sinh cực trị

/// Số `f32` có dấu, độ lớn log-đều trong `[10⁻⁶, f32::MAX]`.
fn signed_log(rng: &mut Rng) -> f32 {
    let m = rng
        .log_range(1e-6, f64::from(f32::MAX))
        .min(f64::from(f32::MAX)) as f32;
    if rng.below(2) == 0 { m } else { -m }
}

/// Số có dấu, độ lớn log-đều trong `[lo, hi]`.
fn signed_log_in(rng: &mut Rng, lo: f64, hi: f64) -> f32 {
    let m = rng.log_range(lo, hi) as f32;
    if rng.below(2) == 0 { m } else { -m }
}

/// Một trục (gốc, cỡ) dp của ca trong miền, `edge` là cận dp của toạ độ và của cỡ; `aligned`: hình xa gốc tới
/// cận kẹp.
fn domain_axis(rng: &mut Rng, edge: f64, clamp: f64, aligned: bool) -> (f64, f64) {
    if aligned {
        return (
            f64::from(signed_log_in(rng, 1e3, clamp - 400.0)),
            rng.range(0.0, 400.0),
        );
    }
    match rng.below(3) {
        0 => (rng.range(-200.0, 800.0), rng.range(0.0, 400.0)),
        1 => {
            let a = f64::from(signed_log_in(rng, 2.0_f64.powi(-12), edge));
            let mut b = f64::from(signed_log_in(rng, 2.0_f64.powi(-12), edge));
            if (a - b).abs() > edge {
                // Hai biên khác dấu cách nhau quá cận cỡ: lấy cùng dấu (`|a − b| <= max(|a|, |b|) <= edge`).
                b = -b;
            }
            (a.min(b), (a - b).abs())
        }
        _ => {
            let long = rng.log_range(4e3, edge);
            (rng.range(-edge, edge - long), long)
        }
    }
}

/// Một tham số (offset hay spread, dp) ở scale `s`: nhỏ, log-đều `[2^-30, cận]` cả dấu, hoặc đúng cận; cận là `f32`
/// lớn nhất có `cận × s <= PARAM_CLAMP_PX` (không chạm kẹp kể cả sau làm tròn `f32`).
fn domain_param(rng: &mut Rng, s: f64, small: f64) -> f32 {
    let mut limit = (PARAM_CLAMP_PX / s) as f32;
    if f64::from(limit) * s > PARAM_CLAMP_PX {
        limit = f32::from_bits(limit.to_bits() - 1);
    }
    let v = match rng.below(4) {
        0 => rng.range(-small, small) as f32,
        1 | 2 => signed_log_in(rng, 2.0_f64.powi(-30), f64::from(limit)),
        _ => limit,
    };
    let v = v.clamp(-limit, limit);
    if rng.below(2) == 0 { v } else { -v }
}

/// Ca TRONG miền (quy tắc A và B): hình (px) trong `±2^15`, cỡ `<= 2^15`, `|offset|`, `|spread|`, σ (px) `<= 2^14` (trừ
/// làm tròn `f32` ở đúng cận). Mỗi trục: vừa phải gần gốc; hai biên log-đều `[2^-12, 2^15)` px (hình từ rất nhỏ tới rất
/// lớn, ở mọi chỗ); hình dài log-đều `[4·10^3, 2^15)` px. Một phần tư số ca "thẳng mép" trên trục x (Codex r3 #1 trong
/// cận kẹp): hình xa gốc tới `2^14` px, offset `−x + u` kéo hình bóng về gần gốc. Một phần sáu số ca là ca HOÀ: hình
/// nguyên (dp, nên `toạ độ × scale` chính xác) và spread `±w/2`, `±h/2` hay `−r`, để hình bóng rỗng, lỗ rỗng và bán
/// kính 0 rơi đúng ranh giới.
fn domain_case(rng: &mut Rng, case: usize) -> RandomCase {
    let scale = [1.0_f32, 1.25, 1.5, 2.0][case % 4];
    let s = f64::from(scale);
    let edge = 0.999 * SHAPE_DOMAIN_PX / s;
    let clamp = PARAM_CLAMP_PX / s;
    let tie = rng.below(6) == 0;
    let aligned = !tie && rng.below(4) == 0;
    let ((x, w), (y, h)) = if tie {
        let int = |rng: &mut Rng, lo: f64, hi: f64| rng.range(lo, hi).round();
        (
            (int(rng, -500.0, 500.0), int(rng, 1.0, 400.0)),
            (int(rng, -500.0, 500.0), int(rng, 1.0, 400.0)),
        )
    } else {
        (
            domain_axis(rng, edge, clamp, aligned),
            domain_axis(rng, edge, clamp, false),
        )
    };
    let short = 0.5 * w.min(h);
    let radius = match rng.below(3) {
        0 => 0.0,
        1 => short,
        _ if tie => (short * rng.unit()).round(),
        _ => short * rng.unit(),
    };
    let mut rect = rect_dp(x as f32, y as f32, w as f32, h as f32).rounded(radius as f32);
    if rng.below(4) == 0 {
        rect = rect.bordered(rng.log_range(1e-3, 50.0) as f32, Color::BLACK);
    }
    let mut dx = if aligned {
        (-x + rng.range(-300.0, 300.0)) as f32
    } else {
        domain_param(rng, s, 16.0)
    };
    let mut dy = domain_param(rng, s, 16.0);
    if rng.below(16) == 0 {
        // Offset 0: với σ 0 và spread <= 0 là điều kiện bỏ (3) của ADR 4.2.
        (dx, dy) = (0.0, 0.0);
    }
    let spread = if tie {
        let sign = if rng.below(2) == 0 { 1.0 } else { -1.0 };
        match rng.below(3) {
            0 => sign * 0.5 * w,
            1 => sign * 0.5 * h,
            _ => -radius,
        }
    } else {
        f64::from(domain_param(rng, s, 8.0))
    };
    let sigma = if rng.below(4) == 0 {
        0.0
    } else {
        rng.log_range(2.0_f64.powi(-10), 64.0) as f32
    };
    let shadow = BoxShadow::new(
        Point::new(dx, dy),
        sigma,
        Color::new(
            rng.unit() as f32,
            rng.unit() as f32,
            rng.unit() as f32,
            rng.range(0.05, 1.0) as f32,
        ),
    )
    .with_spread(spread as f32);
    let kind = if rng.below(2) == 0 {
        ShadowKind::Outer
    } else {
        ShadowKind::Inner
    };
    RandomCase {
        rect,
        shadow,
        scale,
        kind,
    }
}

/// Ca NGOÀI miền (Codex shadow-r2 và r3), mười tầng (`rng.below(10)`):
/// - 0..=3: offset, spread, σ, rộng, cao log-đều `[10⁻⁶, f32::MAX]` cả dấu (σ âm kẹp về 0, rộng/cao âm là 0); vị
///   trí hình mỗi toạ độ nửa gần gốc, nửa log-đều.
/// - 4 "thẳng mép": hình vừa phải gần gốc, spread `±10^0..10^6` dp, offset `±spread + u` (`|u| <= 300` dp).
/// - 5: hình vừa phải gần gốc, offset và spread log-đều `[10⁻⁶, 10^4]` cả dấu.
/// - 6: hình dài log-đều `[10^4, 10^5]` dp vắt qua gốc (trong hay ngoài miền tuỳ cỡ và scale).
/// - 7: hình sát cận miền: một biên ở `±2^15` px cộng/trừ vài lần `2^-7` dp.
/// - 8: hình vừa phải, tham số vượt cận kẹp (`2^14` tới `f32::MAX` px).
/// - 9: một trường không hữu hạn (NaN, ±∞) ở toạ độ, cỡ, bán kính, viền, offset, spread, σ, hoặc alpha NaN.
fn extreme_case(rng: &mut Rng, case: usize) -> RandomCase {
    let scale = [1.0_f32, 1.25, 1.5, 2.0][case % 4];
    let place = |rng: &mut Rng| {
        if rng.below(2) == 0 {
            rng.range(-200.0, 800.0) as f32
        } else {
            signed_log(rng)
        }
    };
    let near = |rng: &mut Rng| rng.range(-200.0, 800.0) as f32;
    let size = |rng: &mut Rng| rng.range(0.0, 400.0) as f32;
    let tier = rng.below(10);
    let (x, y, w, h) = match tier {
        0..=3 => (place(rng), place(rng), signed_log(rng), signed_log(rng)),
        6 => {
            let long = rng.log_range(1e4, 1e5);
            let across = (-0.5 * long + rng.range(-300.0, 300.0)) as f32;
            if rng.below(2) == 0 {
                (across, near(rng), long as f32, size(rng))
            } else {
                (near(rng), across, size(rng), long as f32)
            }
        }
        7 => {
            let bound = SHAPE_DOMAIN_PX / f64::from(scale);
            let step = rng.range(-8.0, 8.0).round() * 2.0_f64.powi(-7);
            let sign = if rng.below(2) == 0 { 1.0 } else { -1.0 };
            let w = f64::from(size(rng));
            let x = if sign > 0.0 {
                bound - w + step
            } else {
                -bound + step
            };
            (x as f32, near(rng), w as f32, size(rng))
        }
        _ => (near(rng), near(rng), size(rng), size(rng)),
    };
    let short = 0.5 * w.max(0.0).min(h.max(0.0));
    let radius = match rng.below(3) {
        0 => 0.0,
        1 => short,
        _ => short * rng.unit() as f32,
    };
    let mut rect = rect_dp(x, y, w, h).rounded(radius);
    if rng.below(4) == 0 {
        rect = rect.bordered(rng.log_range(1e-6, 1e6) as f32, Color::BLACK);
    }
    let (offset, spread) = match tier {
        0..=3 => (
            Point::new(signed_log(rng), signed_log(rng)),
            signed_log(rng),
        ),
        4 => {
            let sign = |rng: &mut Rng| if rng.below(2) == 0 { 1.0 } else { -1.0 };
            let s = sign(rng) * rng.log_range(1.0, 1e6);
            let aligned = |rng: &mut Rng| (sign(rng) * s + rng.range(-300.0, 300.0)) as f32;
            let dx = aligned(rng);
            let dy = if rng.below(2) == 0 {
                aligned(rng)
            } else {
                rng.range(-300.0, 300.0) as f32
            };
            (Point::new(dx, dy), s as f32)
        }
        8 => {
            let big = |rng: &mut Rng| signed_log_in(rng, PARAM_CLAMP_PX, f64::from(f32::MAX));
            (Point::new(big(rng), big(rng)), big(rng))
        }
        _ => (
            Point::new(signed_log_in(rng, 1e-6, 1e4), signed_log_in(rng, 1e-6, 1e4)),
            signed_log_in(rng, 1e-6, 1e4),
        ),
    };
    let mut shadow = BoxShadow::new(
        offset,
        signed_log(rng),
        Color::new(
            rng.unit() as f32,
            rng.unit() as f32,
            rng.unit() as f32,
            rng.range(0.05, 1.0) as f32,
        ),
    )
    .with_spread(spread);
    if tier == 9 {
        // Gán thẳng sau hàm dựng (trường công khai): bộ vẽ phải kẹp lại hoặc bỏ đúng lý do.
        let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY][rng.below(3) as usize];
        match rng.below(10) {
            0 => rect.rect.origin.x = bad,
            1 => rect.rect.origin.y = bad,
            2 => rect.rect.size.width = bad,
            3 => rect.rect.size.height = bad,
            4 => rect.corner_radius = bad,
            5 => rect = rect.bordered(bad, Color::BLACK),
            6 => shadow.offset.x = bad,
            7 => shadow.spread = bad,
            8 => shadow.sigma = bad,
            _ => shadow.color.a = f32::NAN,
        }
    }
    let kind = if rng.below(2) == 0 {
        ShadowKind::Outer
    } else {
        ShadowKind::Inner
    };
    RandomCase {
        rect,
        shadow,
        scale,
        kind,
    }
}

/// Codex shadow-r3 (E-i): 12.000 ca TRONG miền (`domain_case`; 4 scale; ngoài và trong). `plan_shadow` phải khớp oracle
/// chính xác ([`oracle`]) ở MỌI ca: cùng lý do bỏ, hoặc cùng từng số hình học của instance (không dung sai). Bóng được
/// vẽ: hình học đã mã hoá lệch lưới số nguyên `<= 2^-9` px mỗi số (Codex r4), instance hữu hạn, mô hình `f32` của
/// shader hữu hạn từng kênh và khớp giá trị kỳ vọng ở 6 pixel ([`check_case`]). Không ca nào được ra "hình ngoài miền".
/// Seed và số ca cố định; lỗi in seed, ca, pixel. Sàn số ca mỗi loại (bộ sinh hỏng thì đỏ). Đột biến bắt được: bỏ kẹp
/// tham số, bỏ kiểm miền, dựng hai biên rồi trừ, hạ bán kính (nhánh cắt cũ).
#[test]
fn plan_matches_the_exact_oracle_in_the_domain() {
    const SEED: u64 = 0x5eed_0019_5ad0_0005;
    const CASES: usize = 12_000;
    let mut rng = Rng(SEED);
    let mut tally = Tally::default();
    for case in 0..CASES {
        let c = domain_case(&mut rng, case);
        let at = || {
            format!(
                "seed {SEED:#x} ca {case}: {:?} {:?} scale {} {:?}",
                c.rect, c.shadow, c.scale, c.kind
            )
        };
        check_case(&c, &mut rng, &at, &mut tally);
    }
    report("in-domain", CASES, &tally);
    assert_eq!(
        (tally.count("bỏ OutOfDomain"), tally.clamped),
        (0, 0),
        "seed {SEED:#x}: bộ sinh trong miền ra ca ngoài miền hay chạm kẹp"
    );
    let floor = |name: &str, n: usize, min: usize| tally.floor(SEED, name, n, min);
    floor("đã vẽ", tally.drawn, 6_000);
    floor("vẽ cắt qua", tally.count("vẽ cắt qua"), 2_000);
    floor("vẽ phủ kín", tally.count("vẽ phủ kín"), 100);
    floor("vẽ xa vùng vẽ", tally.count("vẽ xa vùng vẽ"), 100);
    floor("vẽ lỗ rỗng", tally.count("vẽ lỗ rỗng"), 100);
    floor("bỏ Empty", tally.count("bỏ Empty"), 100);
    floor("bỏ Identity", tally.count("bỏ Identity"), 10);
    floor("pixel bão hoà 1", tally.full, 1_000);
    floor("pixel bão hoà 0", tally.empty, 1_000);
    floor("pixel chính xác", tally.exact, 1_000);
    floor("pixel dung sai <= 3/255", tally.tight, 5_000);
}

/// Codex shadow-r2 #1 và r3 (E-ii): 12.000 ca NGOÀI miền (`extreme_case`: tham số và hình tới `f32::MAX` cả dấu, sát
/// cận miền, vượt cận kẹp, không hữu hạn, NaN; 4 scale; ngoài và trong). Không panic; kết quả đúng bảng ngữ nghĩa, tức
/// khớp oracle chính xác ở MỌI ca (kẹp `±2^14` px, hình ngoài miền ⇒ bỏ và đếm); bóng được vẽ thì mã hoá lệch lưới `<=
/// 2^-9` px mỗi số, instance hữu hạn và mô hình `f32` của shader hữu hạn từng kênh, khớp giá trị kỳ vọng
/// ([`check_case`]). Đếm riêng từng lý do; sàn số ca mỗi loại.
#[test]
fn out_of_domain_inputs_follow_the_table() {
    const SEED: u64 = 0x5eed_0019_5ad0_0004;
    const CASES: usize = 12_000;
    let mut rng = Rng(SEED);
    let mut tally = Tally::default();
    for case in 0..CASES {
        let c = extreme_case(&mut rng, case);
        let at = || {
            format!(
                "seed {SEED:#x} ca {case}: {:?} {:?} scale {} {:?}",
                c.rect, c.shadow, c.scale, c.kind
            )
        };
        check_case(&c, &mut rng, &at, &mut tally);
    }
    report("out-of-domain", CASES, &tally);
    let floor = |name: &str, n: usize, min: usize| tally.floor(SEED, name, n, min);
    floor("đã vẽ", tally.drawn, 3_000);
    floor("chạm kẹp", tally.clamped, 1_000);
    floor("bỏ OutOfDomain", tally.count("bỏ OutOfDomain"), 1_000);
    floor("bỏ Empty", tally.count("bỏ Empty"), 500);
    floor("bỏ Transparent", tally.count("bỏ Transparent"), 10);
    floor("vẽ phủ kín", tally.count("vẽ phủ kín"), 100);
    floor("vẽ xa vùng vẽ", tally.count("vẽ xa vùng vẽ"), 100);
    floor("pixel bão hoà 1", tally.full, 1_000);
    floor("pixel bão hoà 0", tally.empty, 1_000);
    floor("pixel chính xác", tally.exact, 1_000);
}
