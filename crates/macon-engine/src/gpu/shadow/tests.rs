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
    // Spread khổng lồ: hình bóng phủ kín, vẽ (xem `huge_spread_is_clamped_to_the_saturated_geometry`). Offset
    // `f32::MAX` ở scale 1,5 (tràn `f32` khi nhân): bóng ngoài nằm ngoài mọi đích ⇒ bỏ (không thấy, như culling);
    // bóng trong có lỗ dời ra xa ⇒ VẼ, lỗ rỗng (tô kín vùng trong viền), không bỏ (Codex shadow-r2 #1).
    let huge = BoxShadow::new(origin, 1.0, BLACK_HALF).with_spread(f32::MAX);
    assert!(plan(huge, ShadowKind::Outer).is_some());
    let far = BoxShadow::new(Point::new(f32::MAX, 0.0), 1.0, BLACK_HALF);
    assert!(plan(far, ShadowKind::Outer).is_none());
    let inner = plan(far, ShadowKind::Inner).expect("lỗ dời xa: vẽ, không bỏ");
    assert_eq!((inner.target, inner.target_radius), ([0.0; 4], 0.0));
}

/// Codex shadow-r2 #1, đúng hai ca của review. (a) Hình 40 × 30 dp ở (10, 10), scale 1, `offset.x = 2^127`,
/// `spread = f32::MAX`: hình bóng (tính bằng `f64`) gần như đĩa bán kính `f32::MAX` chứa cả vùng vẽ ⇒ vẽ, mặt nạ 1:
/// màu bóng ở mọi pixel ngoài hình, 0 trong hình. (b) Scale 1,5, `offset.x = f32::MAX` (hữu hạn; tràn `f32` khi
/// nhân): lỗ của bóng trong dời ra xa ⇒ vẽ, tô kín vùng trong viền. Mô hình `f32` của shader đọc byte instance.
/// Đột biến (tính hình học bằng `f32` như trước) ⇒ cả hai trả `None`: test đỏ.
#[test]
fn codex_r2_extreme_offsets_draw_the_saturated_shadow() {
    let color = Color::new(0.2, 0.4, 0.6, 0.5);
    let tint = linear_rgba(color);
    let tint = [
        tint[0] * tint[3],
        tint[1] * tint[3],
        tint[2] * tint[3],
        tint[3],
    ];
    let rect = rect_dp(10.0, 10.0, 40.0, 30.0).rounded(6.0);
    let check = |g: &ShadowGeometry, scale: f32, label: &str| {
        let inst = decoded(&shadow_instance(g, [0.0; 4], (256, 256)));
        // Pixel xa mép hình (ngoài, trong) và hai pixel ở rìa vùng vẽ `D`.
        let lo = 10.0 * scale;
        let (x1, y1) = (50.0 * scale, 40.0 * scale);
        let points = [
            ([lo - 6.5, lo - 6.5], false),
            ([x1 + 40.5, 0.5], false),
            ([-65_000.5, 65_000.5], false),
            ([65_535.5, -65_535.5], false),
            ([0.5 * (lo + x1), 0.5 * (lo + y1)], true),
        ];
        for (p, inside) in points {
            let got = model::fragment(&inst, p, SEGMENTS);
            let want = match (g.kind, inside) {
                (ShadowKind::Outer, false) | (ShadowKind::Inner, true) => tint,
                _ => [0.0; 4],
            };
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
    assert_eq!(judge(&rect, &a, ShadowKind::Outer, 1.0).0, Verdict::Draw);
    let g = plan_shadow(&rect, &a, ShadowKind::Outer, 1.0).expect("(a) phủ kín: phải vẽ");
    check(&g, 1.0, "(a) bóng ngoài offset 2^127 spread f32::MAX");
    let b = BoxShadow::new(Point::new(f32::MAX, 0.0), 1.0, color);
    assert_eq!(judge(&rect, &b, ShadowKind::Inner, 1.5).0, Verdict::Draw);
    let g = plan_shadow(&rect, &b, ShadowKind::Inner, 1.5).expect("(b) lỗ dời xa: phải vẽ");
    check(&g, 1.5, "(b) bóng trong offset f32::MAX scale 1,5");
}

/// Codex shadow-r1 #2: spread hữu hạn rất lớn (kể cả khi `spread × scale` hay `2 · spread` tràn `f32`) cho
/// đúng một hình học hữu hạn (nên cùng instance, cùng ảnh): bóng ngoài phủ kín và bóng trong spread âm phủ kín
/// mã hoá cùng một hộp phủ kín, lỗ rỗng mã hoá lỗ rỗng; mô hình `f32` của shader cho bóng ngoài phủ kín (màu bóng
/// ngoài hình), lỗ bóng trong rỗng (màu bóng trong vùng hình), bóng trong spread âm lớn trong suốt, đúng như
/// spread lớn bình thường. Đột biến (tính bằng `f32`) ⇒ `f32::MAX / 2` ở scale 2 tràn và bị bỏ: test đỏ.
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
            // Mọi spread đủ lớn để phủ kín (hay làm lỗ rỗng): cùng hình học, hữu hạn.
            let clamped = at(f32::MAX, kind).expect("spread lớn: vẽ, không bỏ");
            assert!(clamped.target.iter().all(|v| v.is_finite()), "{clamped:?}");
            for spread in [1e30, f32::MAX / 2.0, 1e7] {
                assert_eq!(
                    at(spread, kind),
                    Some(clamped),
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
/// đoạn không dùng).
///
/// Codex shadow-r2 #2: số lượt sinh có trần (`ATTEMPTS`); mỗi lý do loại đếm riêng. Ca bị bỏ phải đúng là ca
/// mà mô hình `f64` độc lập (`judge`) nói bỏ, ngược lại lỗi ngay (kèm seed, số ca); ca tham chiếu từ chối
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
        let verdict = judge(&c.rect, &c.shadow, c.kind, c.scale).0;
        let drawn = plan_shadow(&c.rect, &c.shadow, c.kind, c.scale).is_some();
        match (verdict, drawn) {
            (Verdict::Skip(_), false) => {
                skipped += 1;
                continue;
            }
            (Verdict::Draw, true) => {}
            (verdict, drawn) => panic!(
                "seed {SEED:#x} ca {case}: mô hình f64 {verdict:?}, plan_shadow vẽ = {drawn}; {:?} {:?} scale {} \
                 {:?}",
                c.rect, c.shadow, c.scale, c.kind
            ),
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

// ------------------------------------------------------------------------------------------ mô hình f64 độc lập

/// Cận `|x|, |y|` của mọi tâm pixel của mọi đích (cạnh texture `<= 2^16`), viết lại ở đây cho mô hình độc lập.
const DRAWABLE_BOUND: f64 = 65_536.0;
/// Bán kính lớn nhất mà hình học đã mã hoá còn đúng chính xác (bảng ngữ nghĩa của `plan_shadow`): ngoài đó,
/// khi hình bóng vượt vùng cắt, ảnh là xấp xỉ có công bố nên mô hình không so giá trị (chỉ so phân loại).
const EXACT_RADIUS_PX: f64 = 524_288.0;

/// Kết luận của mô hình `f64` độc lập ([`judge`]) về một bóng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// Phải bỏ (`plan_shadow` trả `None`), kèm lý do.
    Skip(&'static str),
    /// Phải vẽ (`plan_shadow` trả `Some`).
    Draw,
    /// Dải ranh giới giữa "chắc thấy" và "chắc không thấy": được cả hai.
    Either,
}

/// Hình học thật của một bóng (pixel vật lý, `f64`) theo ngữ nghĩa công bố: hộp `[x0, y0, x1, y1]`.
#[derive(Debug, Clone, Copy)]
struct Truth {
    kind: ShadowKind,
    /// Hình `S`: instance `f32` của hình (`rect × scale`), đổi sang `f64`.
    shape: [f64; 4],
    shape_radius: f64,
    /// Viền px (bóng trong), 0 với bóng ngoài.
    border: f64,
    /// Hình bóng `T` hoặc lỗ `H` (có thể rỗng).
    target: [f64; 4],
    target_radius: f64,
    /// σ px; 0 ⇒ bóng sắc.
    sigma: f64,
    /// Màu tuyến tính premultiplied (tham chiếu CPU).
    color: [f64; 4],
}

/// Khoảng cách có dấu tới hình bo góc hộp `b`, bán kính `radius`, tại `p` (công thức `rounded_box_distance`
/// của `rect.wgsl`, bằng `f64`).
fn signed_distance(b: [f64; 4], radius: f64, p: [f64; 2]) -> f64 {
    let half = [0.5 * (b[2] - b[0]), 0.5 * (b[3] - b[1])];
    let qx = (p[0] - (b[0] + half[0])).abs() - half[0] + radius;
    let qy = (p[1] - (b[1] + half[1])).abs() - half[1] + radius;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
}

/// Khoảng cách theo trục (lớn nhất của hai trục) từ hộp `b` tới vùng vẽ `[−2^16, 2^16]²`; 0 nếu giao.
fn gap_to_drawable(b: [f64; 4]) -> f64 {
    let axis = |lo: f64, hi: f64| (lo - DRAWABLE_BOUND).max(-DRAWABLE_BOUND - hi).max(0.0);
    axis(b[0], b[2]).max(axis(b[1], b[3]))
}

/// Mô hình `f64` độc lập (không gọi mã của `plan_shadow`): kẹp lại tham số như công bố (P-9), dựng hình học
/// thật bằng `f64` và kết luận bóng phải bỏ, phải vẽ hay ở dải ranh giới. Phải bỏ: alpha, ADR 4.2 (3), hình
/// suy biến (instance `f32` của hình hay σ px không hữu hạn), hình bóng ngoài rỗng, hình bóng ngoài cách mọi
/// đích quá `8σ + 3` px (mặt nạ `<= Φ(−8)`), bóng trong của hình cách mọi đích quá 2 px. Phải vẽ: hình bóng
/// ngoài cách vùng vẽ `<= 3σ` (tầm của QĐ-12), bóng trong của hình giao vùng vẽ. Mọi thứ khác (phủ kín, lỗ
/// rỗng, lỗ dời xa, offset/spread cỡ `f32::MAX`) KHÔNG phải lý do bỏ.
fn judge(
    rect: &RectPrimitive,
    shadow: &BoxShadow,
    kind: ShadowKind,
    scale: f32,
) -> (Verdict, Option<Truth>) {
    let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
    let (ox, oy, spread) = (
        finite(shadow.offset.x),
        finite(shadow.offset.y),
        finite(shadow.spread),
    );
    let sigma_dp = if shadow.sigma >= 0.0 {
        shadow
            .sigma
            .min(crate::graphics::effect::MAX_EFFECT_SIGMA_DP)
    } else {
        0.0
    };
    if shadow.color.a.is_nan() || shadow.color.a <= 0.0 {
        return (Verdict::Skip("alpha"), None);
    }
    let sigma_px = sigma_dp * scale;
    let sharp = sigma_px < crate::graphics::effect::SIGMA_IDENTITY_PX;
    if sharp && ox == 0.0 && oy == 0.0 && spread <= 0.0 {
        return (Verdict::Skip("bóng sắc không dịch, spread <= 0"), None);
    }
    let r = &rect.rect;
    let instance = [
        r.origin.x * scale,
        r.origin.y * scale,
        r.size.width.max(0.0) * scale,
        r.size.height.max(0.0) * scale,
    ];
    let radius = rect.effective_corner_radius() * scale;
    let border = match kind {
        ShadowKind::Outer => 0.0,
        ShadowKind::Inner => rect.effective_border_width() * scale,
    };
    if !(instance.iter().all(|v| v.is_finite())
        && radius.is_finite()
        && border.is_finite()
        && sigma_px.is_finite())
    {
        return (Verdict::Skip("hình suy biến"), None);
    }
    let k = f64::from(scale);
    let [x, y, w, h] = instance.map(f64::from);
    let (dx, dy, s) = (f64::from(ox) * k, f64::from(oy) * k, f64::from(spread) * k);
    // Bóng ngoài: hình dịch `d`, nới `s`; bóng trong: hình co `s`, dịch `d`.
    let grow = match kind {
        ShadowKind::Outer => s,
        ShadowKind::Inner => -s,
    };
    let target = [
        x - grow + dx,
        y - grow + dy,
        x + w + grow + dx,
        y + h + grow + dy,
    ];
    let empty = !(target[0] < target[2] && target[1] < target[3]);
    let half_short = if empty {
        0.0
    } else {
        0.5 * (target[2] - target[0]).min(target[3] - target[1])
    };
    let truth = Truth {
        kind,
        shape: [x, y, x + w, y + h],
        shape_radius: f64::from(radius),
        border: f64::from(border),
        target,
        target_radius: (f64::from(radius) + grow).max(0.0).min(half_short),
        sigma: if sharp { 0.0 } else { f64::from(sigma_px) },
        color: premultiplied_linear(shadow.color).expect("màu hợp lệ"),
    };
    let sigma = truth.sigma;
    let verdict = match kind {
        ShadowKind::Outer if empty => Verdict::Skip("hình bóng rỗng"),
        ShadowKind::Outer => {
            let gap = gap_to_drawable(target);
            if gap > 8.0 * sigma + 3.0 {
                Verdict::Skip("hình bóng ngoài mọi đích")
            } else if gap <= 3.0 * sigma {
                Verdict::Draw
            } else {
                Verdict::Either
            }
        }
        ShadowKind::Inner => {
            let gap = gap_to_drawable(truth.shape);
            if gap > 2.0 {
                Verdict::Skip("hình ngoài mọi đích")
            } else if gap <= 0.0 {
                Verdict::Draw
            } else {
                Verdict::Either
            }
        }
    };
    (verdict, Some(truth))
}

/// Cách mô hình biết giá trị kỳ vọng ở một pixel.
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
/// để biết (toạ độ rất lớn, pixel nằm trong dải chuyển) hay ca thuộc vùng xấp xỉ có công bố.
fn expected_at(t: &Truth, p: [f64; 2]) -> Option<([f64; 4], Probe)> {
    let scale_of = |b: &[f64; 4], r: f64| {
        b.iter()
            .fold(p[0].abs().max(p[1].abs()).max(r), |m, v| m.max(v.abs()))
    };
    let ramp = |v: f64| (0.5 - v).clamp(0.0, 1.0);
    // Hệ số của hình: ngoài `1 − M_S`, trong `K` (độ phủ bên trong viền).
    let edge = signed_distance(t.shape, t.shape_radius, p) + t.border;
    let err = scale_of(&t.shape, t.shape_radius.max(t.border)) * 1e-14;
    if err > 1e-7 && (-0.5 - err..=0.5 + err).contains(&edge) {
        return None;
    }
    let k = ramp(edge);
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
        // Vùng xấp xỉ (`ρ > 2^19` px, hình bị cắt): hình đã mã hoá CHỨA hình thật trên vùng vẽ (bán kính nhỏ
        // hơn), nên chỉ "bão hoà ở 1" còn chắc chắn.
        let approximate = t.target_radius > EXACT_RADIUS_PX;
        if d <= -(reach + err) {
            (1.0, Probe::Full)
        } else if d >= reach + err && !approximate {
            (0.0, Probe::Empty)
        } else if err <= 1e-7 && !approximate {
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

/// Ca cực trị theo bốn tầng (`rng.below(8)`):
/// - 0..=3 (một nửa, đúng yêu cầu Codex shadow-r2): offset, spread, σ, rộng, cao log-đều `[10⁻⁶, f32::MAX]` cả
///   dấu (σ âm kẹp về 0, rộng/cao âm là 0); vị trí hình mỗi toạ độ nửa gần gốc, nửa log-đều.
/// - 4 "thẳng mép": hình vừa phải gần gốc, spread `±10^0..10^6` dp, offset `±spread + u` (`|u| <= 300` dp) trên
///   một hay hai trục, để mép hình bóng/lỗ rơi gần mép hình còn phần kia rất xa.
/// - 5 tham số vừa: hình vừa phải gần gốc, offset và spread log-đều `[10⁻⁶, 10^4]` cả dấu.
/// - 6..=7 "dải rộng": hình rộng (hoặc cao) log-đều `[1,5·10^5, 4·10^6]` dp vắt qua gốc, cạnh kia và bán kính vừa
///   phải, offset và spread như tầng 5: hình bóng/lỗ vượt vùng cắt với bán kính nhỏ (ca CẮT CHÍNH XÁC).
///
/// σ luôn log-đều `[10⁻⁶, f32::MAX]` cả dấu (đa số bị kẹp 64 dp hoặc thành 0, phần còn lại trải mọi cỡ).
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
    let tier = rng.below(8);
    let (x, y, w, h) = match tier {
        0..=3 => (place(rng), place(rng), signed_log(rng), signed_log(rng)),
        6 | 7 => {
            let long = rng.log_range(1.5e5, 4e6);
            let across = (-0.5 * long + rng.range(-300.0, 300.0)) as f32;
            if rng.below(2) == 0 {
                (across, near(rng), long as f32, size(rng))
            } else {
                (near(rng), across, size(rng), long as f32)
            }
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
        _ => (
            Point::new(signed_log_in(rng, 1e-6, 1e4), signed_log_in(rng, 1e-6, 1e4)),
            signed_log_in(rng, 1e-6, 1e4),
        ),
    };
    let shadow = BoxShadow::new(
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
/// của trục đã bão hoà cả trong `f32` và sai số của nó không tới đầu ra. Hình rất lớn (toạ độ cỡ `10^15`) mất
/// độ chính xác `f32` ngay trong instance của chính nó (`rect.wgsl` vẽ hình cùng sai số): dung sai nới theo.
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

/// Codex shadow-r2 #1: 12.000 ca cực trị (một nửa: offset, spread, σ, rộng, cao log-đều `[10⁻⁶, f32::MAX]` cả
/// dấu; nửa kia: ca thẳng mép, tham số vừa, dải rộng bị cắt; xem `extreme_case`; 4 scale; ngoài và trong), so
/// `plan_shadow` với mô hình `f64` độc lập (`judge`): mô hình nói phải vẽ mà `plan_shadow` bỏ ⇒ lỗi ngay; nói phải bỏ mà vẽ ⇒ lỗi. Bóng được vẽ: instance
/// (đọc lại từ byte) hữu hạn, hình bóng/lỗ trong miền an toàn công bố (`|toạ độ| <= 2^16 + 1 + 8σ + 2 + 2^20`),
/// và ở 6 pixel mỗi ca mô hình `f32` của shader khớp giá trị kỳ vọng (`expected_at`: bão hoà 0/1 ở mọi độ lớn,
/// mô hình `f64` của thuật toán trên hình học thật khi toạ độ vừa phải), dung sai `2/255 + 16 ulp_f32(M)` của độ
/// phủ, `M` là toạ độ lớn nhất trên các trục quyết định khoảng cách tại pixel đó (`relevant_scale`). Seed cố định, số ca cố định (không vòng lặp không trần); lỗi in seed, số ca và lý do.
/// Đột biến (tính hình học bằng `f32` như trước) ⇒ ca phải vẽ bị bỏ: test đỏ.
#[test]
fn extreme_parameters_are_drawn_unless_the_f64_model_says_invisible() {
    const SEED: u64 = 0x5eed_0019_5ad0_0004;
    const CASES: usize = 12_000;
    let mut rng = Rng(SEED);
    let mut skips: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    let (mut draw, mut either, mut drawn) = (0usize, 0usize, 0usize);
    let (mut full, mut empty, mut exact, mut cut_exact, mut unknown) = (0usize, 0, 0, 0, 0);
    let (mut worst, mut worst_tight, mut tight) = (0.0f64, 0.0f64, 0usize);
    for case in 0..CASES {
        let c = extreme_case(&mut rng, case);
        let at = || {
            format!(
                "seed {SEED:#x} ca {case}: {:?} {:?} scale {} {:?}",
                c.rect, c.shadow, c.scale, c.kind
            )
        };
        let (verdict, truth) = judge(&c.rect, &c.shadow, c.kind, c.scale);
        let plan = plan_shadow(&c.rect, &c.shadow, c.kind, c.scale);
        match (verdict, &plan) {
            (Verdict::Draw, None) => panic!("{}: mô hình f64 nói phải vẽ, plan_shadow bỏ", at()),
            (Verdict::Skip(why), Some(g)) => {
                panic!("{}: mô hình f64 nói bỏ ({why}), plan_shadow vẽ {g:?}", at())
            }
            (Verdict::Skip(why), None) => *skips.entry(why).or_default() += 1,
            (Verdict::Draw, Some(_)) => draw += 1,
            (Verdict::Either, _) => either += 1,
        }
        let Some(g) = plan else {
            continue;
        };
        drawn += 1;
        let truth = truth.expect("ca được vẽ có hình học thật");
        let inst = decoded(&shadow_instance(&g, [0.0; 4], (1, 1)));
        assert!(
            inst.iter().all(|v| v.is_finite()),
            "{}: instance không hữu hạn {inst:?}",
            at()
        );
        let limit = DRAWABLE_BOUND + 1.0 + 8.0 * f64::from(g.sigma) + 2.0 + 1_048_576.0;
        let [tx, ty, tw, th] = [inst[4], inst[5], inst[6], inst[7]].map(f64::from);
        let positive = c.kind == ShadowKind::Inner || (tw > 0.0 && th > 0.0);
        assert!(
            tx.abs() <= limit
                && ty.abs() <= limit
                && (0.0..=2.0 * limit).contains(&tw)
                && (0.0..=2.0 * limit).contains(&th)
                && f64::from(inst[13]) <= limit
                && positive,
            "{}: hình bóng/lỗ ngoài miền an toàn (trần {limit}): {:?}",
            at(),
            &inst[4..8]
        );
        for p in probe_points(&mut rng, &truth) {
            let Some((want, probe)) = expected_at(&truth, p) else {
                unknown += 1;
                continue;
            };
            match probe {
                Probe::Full => full += 1,
                Probe::Empty => empty += 1,
                Probe::Exact => {
                    exact += 1;
                    let reach = 8.0 * truth.sigma + 3.0 + (2.0 * truth.target_radius).max(64.0);
                    if truth
                        .target
                        .iter()
                        .any(|v| v.abs() > DRAWABLE_BOUND + reach)
                    {
                        cut_exact += 1;
                    }
                }
            }
            let got = model::fragment(&inst, [p[0] as f32, p[1] as f32], SEGMENTS);
            let scale = relevant_scale(&inst[0..4], inst[12], truth.sigma, p).max(relevant_scale(
                &inst[4..8],
                inst[13],
                truth.sigma,
                p,
            ));
            let tolerance = 2.0 + 255.0 * 16.0 * f32_step(scale);
            let diff = got
                .iter()
                .zip(want)
                .map(|(a, b)| (f64::from(*a) - b).abs())
                .fold(0.0, f64::max)
                * 255.0;
            worst = worst.max(diff);
            if tolerance <= 3.0 {
                worst_tight = worst_tight.max(diff);
                tight += 1;
            }
            assert!(
                diff <= tolerance,
                "{}: pixel {p:?} ({probe:?}): shader {got:?} kỳ vọng {want:?} lệch {diff}/255 > {tolerance}; \
                 instance {g:?}; thật {truth:?}",
                at()
            );
        }
    }
    eprintln!(
        "MEASURED extreme: {CASES} ca, phải vẽ {draw}, ranh giới {either}, bỏ {skips:?}, đã vẽ {drawn}; pixel: \
         bão hoà 1 {full}, bão hoà 0 {empty}, chính xác {exact} (bị cắt {cut_exact}), không biết {unknown}; lệch \
         lớn nhất {worst_tight:.3}/255 ở {tight} pixel dung sai <= 3/255, {worst:.3}/255 mọi pixel"
    );
    let skipped: usize = skips.values().sum();
    let floor = |name: &str, n: usize, min: usize| {
        assert!(
            n >= min,
            "seed {SEED:#x}: {name} = {n} < {min}: bộ sinh không còn phủ ca này"
        );
    };
    floor("phải vẽ", draw, 3_000);
    floor("bỏ", skipped, 1_000);
    floor("pixel bão hoà 1", full, 1_000);
    floor("pixel bão hoà 0", empty, 1_000);
    floor("pixel chính xác", exact, 1_000);
    floor("pixel chính xác của hình bị cắt", cut_exact, 1_000);
    floor("pixel dung sai <= 3/255", tight, 5_000);
}
