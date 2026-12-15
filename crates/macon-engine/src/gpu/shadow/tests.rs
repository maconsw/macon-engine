//! Test CPU của bóng (chạy ở mọi job CI, không cần GPU): điều kiện bỏ, mã hoá instance theo byte, biên
//! (`effect_chain_bounds`), chọn số đoạn cầu phương `SEGMENTS` bằng đo so với tham chiếu CPU
//! (`graphics::shadow_ref`), kiểm chéo mô hình `f64` (`n = 4.096`) với tham chiếu, và mô hình `f32` của shader
//! (đọc đúng byte instance) so với mô hình `f64` trên ca ngẫu nhiên.

use super::model::{self, Real};
use super::*;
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

/// ADR 0019 4.2 (X11 phần CPU): ba điều kiện bỏ, và các ca σ = 0 vẫn vẽ.
#[test]
fn skip_conditions_follow_the_adr() {
    let rect = rect_dp(10.0, 10.0, 40.0, 30.0).rounded(6.0);
    let plan = |s: BoxShadow, kind| plan_shadow(&rect, &s, kind, 1.5);
    let origin = Point::new(0.0, 0.0);
    // (1) alpha 0 hoặc NaN.
    let clear = BoxShadow::new(Point::new(4.0, 4.0), 3.0, Color::new(0.0, 0.0, 0.0, 0.0));
    assert!(plan(clear, ShadowKind::Outer).is_none());
    assert!(plan(clear, ShadowKind::Inner).is_none());
    let nan = BoxShadow::new(
        Point::new(4.0, 4.0),
        3.0,
        Color::new(0.0, 0.0, 0.0, f32::NAN),
    );
    assert!(plan(nan, ShadowKind::Outer).is_none());
    // (2) bóng ngoài: spread làm hình bóng rỗng (cạnh ngắn 30 dp, spread −15 ⇒ cao 0).
    let shrunk = BoxShadow::new(origin, 3.0, BLACK_HALF).with_spread(-15.0);
    assert!(plan(shrunk, ShadowKind::Outer).is_none());
    // Bóng trong cùng spread: lỗ rỗng nhưng vẫn vẽ (cả vùng trong tô màu bóng).
    assert!(plan(shrunk, ShadowKind::Inner).is_some());
    // (3) σ dưới ngưỡng, offset 0, spread <= 0: bỏ cả hai loại; −0 bằng 0.
    for sigma in [0.0, 0.1] {
        for spread in [0.0, -2.0] {
            let s = BoxShadow::new(Point::new(-0.0, 0.0), sigma, BLACK_HALF).with_spread(spread);
            assert!(plan(s, ShadowKind::Outer).is_none(), "{s:?}");
            assert!(plan(s, ShadowKind::Inner).is_none(), "{s:?}");
        }
    }
    // σ = 0 nhìn thấy (X11): offset (8, 8); offset 0 + spread 4; bóng trong offset (4, 0).
    let sharp_offset = BoxShadow::new(Point::new(8.0, 8.0), 0.0, BLACK_HALF);
    let g = plan(sharp_offset, ShadowKind::Outer).expect("vẽ");
    assert_eq!(g.sigma, 0.0);
    let sharp_spread = BoxShadow::new(origin, 0.0, BLACK_HALF).with_spread(4.0);
    assert!(plan(sharp_spread, ShadowKind::Outer).is_some());
    let inner = BoxShadow::new(Point::new(4.0, 0.0), 0.0, BLACK_HALF);
    assert!(plan(inner, ShadowKind::Inner).is_some());
    // σ > 0, offset 0, spread 0: vẽ (phần mờ tràn ra ngoài mép hình).
    let soft = BoxShadow::new(origin, 2.0, BLACK_HALF);
    assert_eq!(plan(soft, ShadowKind::Outer).expect("vẽ").sigma, 3.0);
    // Ngưỡng tính ở pixel: σ = 0,2 dp ở scale 1,5 là 0,3 px >= 0,25 ⇒ bóng mờ, không bỏ.
    let thin = BoxShadow::new(origin, 0.2, BLACK_HALF);
    assert!((plan(thin, ShadowKind::Outer).expect("vẽ").sigma - 0.3).abs() < 1e-6);
    // Trường gán thẳng được kẹp lúc vẽ: σ NaN ⇒ 0 ⇒ (3) bỏ.
    let mut raw = soft;
    raw.sigma = f32::NAN;
    assert!(plan(raw, ShadowKind::Outer).is_none());
    // Spread khổng lồ được kẹp (không bỏ, xem `huge_spread_is_clamped_to_the_saturated_geometry`); offset
    // khổng lồ làm toạ độ không hữu hạn sau khi nhân ⇒ bỏ, không NaN trong instance.
    let huge = BoxShadow::new(origin, 1.0, BLACK_HALF).with_spread(f32::MAX);
    assert!(plan(huge, ShadowKind::Outer).is_some());
    let far = BoxShadow::new(Point::new(f32::MAX, 0.0), 1.0, BLACK_HALF);
    assert!(plan(far, ShadowKind::Outer).is_none());
    assert!(plan(far, ShadowKind::Inner).is_none());
}

/// Codex shadow-r1 #2: spread hữu hạn rất lớn (kể cả khi `spread × scale` hay `2 · spread` tràn `f32`) được
/// kẹp về trần `spread_limit` TRƯỚC khi dựng hình học: mọi spread vượt trần cho đúng một hình học hữu hạn (nên
/// cùng instance, cùng ảnh); mô hình `f32` của shader cho bóng ngoài phủ kín (màu bóng ngoài hình), lỗ bóng
/// trong rỗng (màu bóng trong vùng hình), bóng trong spread âm lớn trong suốt, đúng như spread lớn bình thường.
/// Bỏ kẹp (đột biến) ⇒ `f32::MAX / 2` ở scale 2 tràn thành vô cực và bị bỏ: test đỏ.
#[test]
fn huge_spread_is_clamped_to_the_saturated_geometry() {
    let color = Color::new(0.2, 0.4, 0.6, 0.5);
    for (rect, scale) in [
        (rect_dp(10.0, 12.0, 40.0, 30.0).rounded(6.0), 1.0_f32),
        (rect_dp(10.0, 12.0, 40.0, 30.0).rounded(6.0), 2.0),
        // Hình hẹp (rộng 1 dp), bo góc tối đa.
        (rect_dp(20.0, 8.0, 1.0, 30.0).rounded(0.5), 1.5),
    ] {
        let shape = shape_px(&rect, scale);
        let at = |spread: f32, kind| {
            let s = BoxShadow::new(Point::new(3.0, -2.0), 4.0, color).with_spread(spread);
            plan_shadow(&rect, &s, kind, scale)
        };
        let limit = spread_limit(shape, 3.0 * scale, -2.0 * scale);
        for kind in [ShadowKind::Outer, ShadowKind::Inner] {
            // Mọi spread vượt trần: cùng hình học, hữu hạn.
            let clamped = at(f32::MAX, kind).expect("spread lớn được kẹp, không bỏ");
            assert!(clamped.target.iter().all(|v| v.is_finite()), "{clamped:?}");
            for spread in [1e30, f32::MAX / 2.0, 2.0 * limit / scale] {
                assert_eq!(
                    at(spread, kind),
                    Some(clamped),
                    "{kind:?} spread {spread} scale {scale}"
                );
            }
            // Spread âm vượt trần: bóng ngoài rỗng (bỏ, như spread âm thường), bóng trong cùng một hình học.
            let negative = at(-f32::MAX, kind);
            for spread in [-1e30, -f32::MAX / 2.0] {
                assert_eq!(
                    at(spread, kind),
                    negative,
                    "{kind:?} spread {spread} scale {scale}"
                );
            }
            assert_eq!(negative.is_none(), kind == ShadowKind::Outer);
        }
        // Đối chiếu mô hình `f32` của shader (đọc byte instance) với spread lớn bình thường trên mọi pixel quanh
        // hình: bóng ngoài 200 dp phủ kín, lỗ bóng trong rỗng từ spread 20 dp (cạnh ngắn <= 40 dp), bóng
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
    // Lỗ rỗng: bán kính 0, cạnh âm giữ nguyên (shader coi là rỗng).
    let gone = BoxShadow::new(Point::new(0.0, 0.0), 1.0, BLACK_HALF).with_spread(25.0);
    let hole = plan_shadow(&rect, &gone, ShadowKind::Inner, 1.0).expect("vẽ");
    assert!(hole.target[2] < 0.0 && hole.target[3] < 0.0);
    assert_eq!(hole.target_radius, 0.0);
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
        let b = effect_chain_bounds(&rect, scale, Some(&g));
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
    let b = effect_chain_bounds(&rect, 1.0, None);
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
        let Some(g) = plan_shadow(&rect, &s, ShadowKind::Outer, scale) else {
            continue;
        };
        let quad = effect_chain_bounds(&rect, scale, Some(&g))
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
/// kênh premultiplied; cộng 200 ca σ tới 256 px. Toạ độ tới khoảng 2.100 px.
#[test]
fn shader_model_matches_the_f64_model_on_random_cases() {
    const SEED: u64 = 0x5eed_0019_5ad0_0002;
    let mut rng = Rng(SEED);
    let (mut compared, mut worst) = (0usize, 0.0f64);
    for case in 0..2_200 {
        let max_sigma = if case < 2_000 { 32.0 } else { 256.0 };
        let c = random_case(&mut rng, case, max_sigma);
        let Some(g) = plan_shadow(&c.rect, &c.shadow, c.kind, c.scale) else {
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
            let diff = a
                .iter()
                .zip(b)
                .map(|(x, y)| (f64::from(*x) - y).abs())
                .fold(0.0, f64::max)
                * 255.0;
            worst = worst.max(diff);
            compared += 1;
            assert!(
                diff <= 1.0,
                "seed {SEED:#x} ca {case} pixel ({i}, {j}): f32 {a:?} f64 {b:?} lệch {diff}/255; \
                 {:?} {:?} scale {} {:?}",
                c.rect,
                c.shadow,
                c.scale,
                c.kind
            );
        }
    }
    eprintln!("MEASURED f32 vs f64: {compared} pixel, lệch tối đa {worst:.3}/255");
    assert!(compared >= 14_000, "{compared}");
}

/// 4.1: 2.000 ca ngẫu nhiên (hình không viền, σ `<= 32` px) × ảnh 6 × 6 quanh mép bóng: mô hình `f64`
/// (`SEGMENTS`) so tham chiếu CPU (`outer_shadow`/`inner_shadow`, màu trắng đục nên giá trị là độ phủ):
/// `<= 4/255` với hình bo góc, `<= 1/255` với rect sắc (hình bóng/lỗ sắc: tham chiếu là lời giải đóng khi số
/// đoạn không dùng). Ca mà tham chiếu từ chối (`OutOfDomain`: hình bo góc hẹp hơn bước lưới) không so, đếm.
#[test]
fn f64_model_matches_the_cpu_reference_on_random_cases() {
    const SEED: u64 = 0x5eed_0019_5ad0_0003;
    let mut rng = Rng(SEED);
    let (mut cases, mut refused) = (0usize, 0usize);
    let (mut worst_round, mut worst_sharp) = (0.0f64, 0.0f64);
    let mut case = 0usize;
    while cases < 2_000 {
        case += 1;
        let mut c = random_case(&mut rng, case, 32.0);
        c.rect.border = None;
        c.shadow.color = Color::WHITE;
        if plan_shadow(&c.rect, &c.shadow, c.kind, c.scale).is_none() {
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
        "MEASURED f64 vs CPU-REF: {cases} ca (từ chối {refused}), bo góc {worst_round:.3}/255, sắc {worst_sharp:.3}/255"
    );
}
