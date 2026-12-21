//! Test của biên cộng dồn (WP-BLUR bl2; ADR 0019 X14 (a), (c)): ca tay, thứ tự, lề `DropShadow` phủ vết thật ở mọi
//! bậc (A.1 (3)), và A/B quad bóng của hình so với công thức trước bl2 (chép nguyên văn từ `gpu/shadow.rs` ở
//! `2518887`).

use super::super::blur_plan::footprint::extents;
use super::super::shadow::{ShadowKind, plan_shadow};
use super::*;
use crate::geometry::{Color, Rect, Size};
use crate::graphics::effect::BoxShadow;

/// PRNG tất định (xorshift64*), như test bóng.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// Số nguyên đều trong `[lo, hi)`.
    fn int(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo) as u64) as i64
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
}

fn blur(sigma: f32) -> EffectStep {
    EffectStep::Blur { sigma }
}

fn drop_shadow(dx: f32, dy: f32, sigma: f32) -> EffectStep {
    EffectStep::DropShadow {
        offset: Point::new(dx, dy),
        sigma,
    }
}

fn insets(left: u32, top: u32, right: u32, bottom: u32) -> Insets {
    Insets {
        left,
        top,
        right,
        bottom,
    }
}

fn pixel_box(x0: i64, y0: i64, x1: i64, y1: i64) -> PixelBox {
    PixelBox::new(x0, y0, x1, y1).expect("hộp không rỗng")
}

fn rect_dp(x: f32, y: f32, w: f32, h: f32) -> RectPrimitive {
    RectPrimitive::new(Rect::new(Point::new(x, y), Size::new(w, h)), Color::WHITE)
}

/// X14 (a): công thức tay. Ví dụ của ADR với `reach` thật (A.1 (4)): `base [0, 0, 100, 100]`, scale 1,
/// `[Blur(σ 10), DropShadow((0, 4), σ 8)]` ⇒ `reach(10) = 51`, `reach(8) = 43`, lề `(94, 90, 94, 98)` (ADR minh hoạ
/// `(54, 50, 54, 58)` với `reach = 3σ`). Thêm offset âm, lẻ pixel, scale 1,5 và 2, kẹp offset/σ, bước đồng nhất,
/// `base` rỗng, bóng trong (lề 0), bóng ngoài của hình có spread dương/âm. Đột biến X14 (d) (max thay tổng, chỉ bước
/// cuối, bỏ dịch, đổi dấu `dx`/`dy`, quên spread) đổi ít nhất một kỳ vọng ở đây.
#[test]
fn effect_bounds_hand_cases() {
    let base = pixel_box(0, 0, 100, 100);
    let b = effect_chain_bounds(Some(base), &[blur(10.0), drop_shadow(0.0, 4.0, 8.0)], 1.0);
    assert_eq!(b.insets, insets(94, 90, 94, 98));
    assert_eq!(b.paint, Some(pixel_box(-94, -90, 194, 198)));
    assert_eq!(b.outer, None);
    assert_ne!(
        b.insets,
        insets(54, 50, 54, 58),
        "reach phải là reach thật, không 3σ"
    );

    // (chuỗi, scale, lề kỳ vọng tính tay)
    let cases: [(&[EffectStep], f32, Insets); 10] = [
        // offset âm và lẻ: r = reach(4) = 27; (⌈27 + 3⌉, ⌈27 − 2,5⌉, ⌈27 − 3⌉, ⌈27 + 2,5⌉).
        (&[drop_shadow(-3.0, 2.5, 4.0)], 1.0, insets(30, 25, 24, 30)),
        // offset xa hơn r: phía đối diện về 0.
        (
            &[drop_shadow(-100.0, 0.0, 1.0)],
            1.0,
            insets(119, 19, 0, 19),
        ),
        // scale 1,5: Blur 2 dp = 3 px ⇒ 27; bóng sắc (σ 0) dịch (1,5, −1,5) px ⇒ (0, 2, 2, 0).
        (
            &[blur(2.0), drop_shadow(1.0, -1.0, 0.0)],
            1.5,
            insets(27, 29, 29, 27),
        ),
        // scale 2: Blur 5 dp = 10 px ⇒ 51; DropShadow σ 1 dp = 2 px ⇒ r 19, dx 0,5 px ⇒ (19, 19, 20, 19).
        (
            &[blur(5.0), drop_shadow(0.25, 0.0, 1.0)],
            2.0,
            insets(70, 70, 71, 70),
        ),
        // σ dưới ngưỡng ở scale 2 (0,1 dp = 0,2 px): Blur đồng nhất, lề 0; DropShadow sắc chỉ dịch.
        (&[blur(0.1)], 2.0, Insets::ZERO),
        (&[drop_shadow(2.0, 0.0, 0.1)], 2.0, insets(0, 0, 4, 0)),
        // σ ngay trên ngưỡng (0,13 dp × 2 = 0,26 px): reach 19.
        (&[blur(0.13)], 2.0, Insets::uniform(19)),
        // X13: σ 64 dp × 5 = 320 px kẹp 256 ⇒ reach 1.035.
        (&[blur(64.0)], 5.0, Insets::uniform(1035)),
        // offset 3e38 dp × 3 kẹp 2^14 px (không tràn ±∞).
        (
            &[drop_shadow(3e38, -3e38, 0.0)],
            3.0,
            insets(0, 16_384, 16_384, 0),
        ),
        // Bóng trong: lề 0.
        (
            &[EffectStep::BoxShadowInner, blur(1.0)],
            1.0,
            Insets::uniform(19),
        ),
    ];
    for (chain, scale, want) in cases {
        let b = effect_chain_bounds(Some(base), chain, scale);
        assert_eq!(b.insets, want, "{chain:?} scale {scale}");
        assert_eq!(b.paint, Some(want.grow(base)), "{chain:?} scale {scale}");
        assert_eq!(b.outer, None);
    }

    // `base` rỗng (lớp có hình mà không nội dung): `paint` rỗng, lề vẫn tính (cho vùng nguồn của target).
    let b = effect_chain_bounds(None, &[blur(10.0), drop_shadow(0.0, 4.0, 8.0)], 1.0);
    assert_eq!(b.paint, None);
    assert_eq!(b.insets, insets(94, 90, 94, 98));
    assert_eq!(b.insets.swapped(), insets(94, 98, 94, 90));

    // Bóng ngoài của hình (rect 10, 20, 40, 30 dp): quad = hình bóng nới ⌈3σ⌉ + 1, `paint` = hình ∪ quad (pixel).
    let rect = rect_dp(10.0, 20.0, 40.0, 30.0);
    let shadow_cases: [(f32, BoxShadow, [f32; 4], PixelBox); 3] = [
        // σ 2 ⇒ ⌈6⌉ + 1 = 7; offset (3, 5).
        (
            1.0,
            BoxShadow::new(Point::new(3.0, 5.0), 2.0, Color::BLACK),
            [6.0, 18.0, 54.0, 44.0],
            pixel_box(6, 18, 60, 62),
        ),
        // spread dương 2, offset (−2,5, −0,25), σ 1 ⇒ lề 3 + 1.
        (
            1.0,
            BoxShadow::new(Point::new(-2.5, -0.25), 1.0, Color::BLACK).with_spread(2.0),
            [1.5, 13.75, 52.0, 42.0],
            pixel_box(1, 13, 54, 56),
        ),
        // scale 2, spread âm −3 dp = −6 px, offset (0, 4) dp = (0, 8) px, σ 2 px ⇒ lề 7.
        (
            2.0,
            BoxShadow::new(Point::new(0.0, 4.0), 1.0, Color::BLACK).with_spread(-3.0),
            [19.0, 47.0, 82.0, 62.0],
            pixel_box(19, 40, 101, 109),
        ),
    ];
    for (scale, s, want_quad, want_paint) in shadow_cases {
        let g = plan_shadow(&rect, &s, ShadowKind::Outer, scale).expect("vẽ");
        let b = rect_shadow_bounds(&rect, scale, Some(&g));
        assert_eq!(b.outer, Some(want_quad), "{s:?} scale {scale}");
        let chain = effect_chain_bounds(
            quad_pixels(shape_px(&rect, scale)),
            &[EffectStep::box_shadow_outer(&g)],
            scale,
        );
        assert_eq!(chain.outer, Some(want_quad));
        assert_eq!(chain.paint, Some(want_paint), "{s:?} scale {scale}");
        assert_eq!(chain.insets, Insets::ZERO);
    }
    // Không bóng ngoài: không quad bóng; quad hình là quad rasterize.
    let b = rect_shadow_bounds(&rect, 1.0, None);
    assert_eq!(b.outer, None);
    assert_eq!(b.shape, [9.0, 19.0, 42.0, 32.0]);
}

/// Bước bóng ngoài của hình dựng thẳng (hình bóng `T` bất kỳ), cho các test tổ hợp.
fn box_outer(shadow: [f32; 4], sigma_px: f32) -> EffectStep {
    EffectStep::BoxShadowOuter { shadow, sigma_px }
}

/// Tổ hợp bước được hỗ trợ (codex blurbl2 r1): bóng của hình đứng đầu, mỗi loại tối đa một lần, rồi chỉ bộ lọc. Ngoài
/// tổ hợp: bóng của hình sau bộ lọc (hình bóng `T` tuyệt đối không nở theo bộ lọc đứng trước), hai bóng ngoài (`outer`
/// chỉ giữ một quad), hai bóng trong.
#[test]
fn effect_chain_supported_combinations() {
    let outer = box_outer([0.0, 0.0, 10.0, 10.0], 2.0);
    let inner = EffectStep::BoxShadowInner;
    let supported: [&[EffectStep]; 9] = [
        &[],
        &[outer],
        &[inner],
        &[outer, inner],
        &[inner, outer],
        &[blur(1.0), drop_shadow(1.0, 2.0, 3.0), blur(0.0)],
        &[outer, blur(1.0)],
        &[inner, blur(1.0)],
        &[inner, outer, drop_shadow(0.0, 4.0, 8.0), blur(10.0)],
    ];
    let unsupported: [&[EffectStep]; 7] = [
        &[blur(1.0), outer],
        &[drop_shadow(1.0, 0.0, 0.0), inner],
        &[outer, outer],
        &[inner, inner],
        &[inner, outer, inner],
        &[outer, blur(1.0), outer],
        &[inner, blur(1.0), drop_shadow(0.0, 0.0, 1.0), outer],
    ];
    for chain in supported {
        assert!(is_supported_chain(chain), "{chain:?}");
    }
    for chain in unsupported {
        assert!(!is_supported_chain(chain), "{chain:?}");
    }
}

/// Chuỗi ngoài tổ hợp là lỗi lập trình: `effect_chain_bounds` dừng ở `debug_assert!` (đột biến bỏ kiểm tra ⇒ đỏ).
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "ngoài tổ hợp được hỗ trợ")]
fn effect_chain_rejects_shape_step_after_filter() {
    let chain = [blur(1.0), box_outer([0.0, 0.0, 10.0, 10.0], 2.0)];
    let _ = effect_chain_bounds(Some(pixel_box(0, 0, 10, 10)), &chain, 1.0);
}

/// Chuỗi trộn bóng của hình và bộ lọc (hình có bóng nằm trong lớp có hiệu ứng). Kỳ vọng tính tay, không qua mã đang
/// kiểm: quad bóng `T ⊕ (⌈3σ⌉ + 1)` (số của `effect_bounds_hand_cases`), vùng trước bộ lọc = pixel của hình ∪ pixel của
/// quad, rồi nới **tổng** lề bộ lọc với `reach(σ) = 8·⌈σ_px / 2⌉ + 11` (A.1 (2)) và lề `DropShadow` `⌈r ∓ d⌉⁺`.
/// `outer` giữ quad trước bộ lọc; thứ tự các bộ lọc sau bóng không đổi biên.
#[test]
fn effect_chain_mixes_shape_shadow_and_filters() {
    // reach theo công thức đóng, σ px nguyên: ⌈σ/2⌉ = (σ + 1) / 2.
    let reach = |sigma_px: i64| 8 * ((sigma_px + 1) / 2) + 11;
    assert_eq!((reach(10), reach(8), reach(2)), (51, 43, 19));
    assert_eq!(
        (
            blur_plan::reach(10.0),
            blur_plan::reach(8.0),
            blur_plan::reach(2.0)
        ),
        (51, 43, 19)
    );
    let rect = rect_dp(10.0, 20.0, 40.0, 30.0);
    let shadow = |scale: f32, s: &BoxShadow| {
        let g = plan_shadow(&rect, s, ShadowKind::Outer, scale).expect("vẽ");
        EffectStep::box_shadow_outer(&g)
    };
    // Bóng (3, 5) dp, σ 2, scale 1: quad [6, 18, 54, 44]; hình px [10, 20, 50, 50]; hợp [6, 18, 60, 62].
    let a = shadow(
        1.0,
        &BoxShadow::new(Point::new(3.0, 5.0), 2.0, Color::BLACK),
    );
    // Bóng (0, 4) dp, σ 1, spread −3, scale 2: quad [19, 47, 82, 62]; hình px [20, 40, 100, 100]; hợp [19, 40, 101, 109].
    let c = shadow(
        2.0,
        &BoxShadow::new(Point::new(0.0, 4.0), 1.0, Color::BLACK).with_spread(-3.0),
    );
    // (chuỗi, scale, quad bóng, tổng lề bộ lọc, paint)
    let cases = [
        // Blur σ 10 px: r 51 mọi cạnh.
        (
            vec![a, blur(10.0)],
            1.0,
            [6.0, 18.0, 54.0, 44.0],
            Insets::uniform(51),
            pixel_box(6 - 51, 18 - 51, 60 + 51, 62 + 51),
        ),
        // Bóng trong (lề 0) + DropShadow (0, 4) σ 8 (r 43: 43, 39, 43, 47) + Blur σ 10 (51): (94, 90, 94, 98).
        (
            vec![
                EffectStep::BoxShadowInner,
                a,
                drop_shadow(0.0, 4.0, 8.0),
                blur(10.0),
            ],
            1.0,
            [6.0, 18.0, 54.0, 44.0],
            insets(94, 90, 94, 98),
            pixel_box(6 - 94, 18 - 90, 60 + 94, 62 + 98),
        ),
        // Scale 2: Blur 5 dp = 10 px (51); DropShadow σ 1 dp = 2 px (r 19), dx 0,5 px: (19, 19, 20, 19).
        (
            vec![c, blur(5.0), drop_shadow(0.25, 0.0, 1.0)],
            2.0,
            [19.0, 47.0, 82.0, 62.0],
            insets(70, 70, 71, 70),
            pixel_box(19 - 70, 40 - 70, 101 + 71, 109 + 70),
        ),
        (
            vec![c, drop_shadow(0.25, 0.0, 1.0), blur(5.0)],
            2.0,
            [19.0, 47.0, 82.0, 62.0],
            insets(70, 70, 71, 70),
            pixel_box(19 - 70, 40 - 70, 101 + 71, 109 + 70),
        ),
    ];
    for (chain, scale, quad, want_insets, want_paint) in cases {
        let base = quad_pixels(shape_px(&rect, scale));
        let b = effect_chain_bounds(base, &chain, scale);
        assert_eq!(b.outer, Some(quad), "{chain:?}: quad bóng trước bộ lọc");
        assert_eq!(b.insets, want_insets, "{chain:?}");
        assert_eq!(b.paint, Some(want_paint), "{chain:?}");
    }
}

/// X14 (c): lề không phụ thuộc thứ tự (tổng giao hoán) và bằng tổng lề từng bước; tính tuần tự bằng tính tổng. Ví
/// dụ ADR đảo thứ tự, rồi 2.000 chuỗi ngẫu nhiên 1..4 bước (σ dp ∈ [0, 64], offset ∈ [−40, 40] dp có phần lẻ, scale
/// ∈ {1; 1,25; 1,5; 2; 3}) qua mọi hoán vị.
#[test]
fn effect_bounds_order_independent() {
    let base = pixel_box(-7, 3, 120, 64);
    let a = effect_chain_bounds(Some(base), &[blur(10.0), drop_shadow(0.0, 4.0, 8.0)], 1.0);
    let b = effect_chain_bounds(Some(base), &[drop_shadow(0.0, 4.0, 8.0), blur(10.0)], 1.0);
    assert_eq!(a, b);
    assert_eq!(a.insets, insets(94, 90, 94, 98));
    // Ca âm: đổi dấu offset thì lề đổi (phép thử không hằng đúng).
    let c = effect_chain_bounds(Some(base), &[drop_shadow(0.0, -4.0, 8.0), blur(10.0)], 1.0);
    assert_eq!(c.insets, insets(94, 98, 94, 90));

    const SEED: u64 = 0x5eed_0019_b1b2_0002;
    let mut rng = Rng(SEED);
    let scales = [1.0_f32, 1.25, 1.5, 2.0, 3.0];
    let mut permutations = 0usize;
    for case in 0..2_000 {
        let scale = scales[case % scales.len()];
        let n = 1 + (rng.next() % 4) as usize;
        let chain: Vec<EffectStep> = (0..n)
            .map(|_| {
                let sigma = rng.range(0.0, 64.0) as f32;
                if rng.next().is_multiple_of(2) {
                    blur(sigma)
                } else {
                    let dx = rng.range(-40.0, 40.0) as f32;
                    let dy = rng.range(-40.0, 40.0) as f32;
                    drop_shadow(dx, dy, sigma)
                }
            })
            .collect();
        let sum = chain
            .iter()
            .map(|s| s.insets(scale).expect("lề nguyên"))
            .fold(Insets::ZERO, Insets::plus);
        let want = effect_chain_bounds(Some(base), &chain, scale);
        assert_eq!(want.insets, sum, "seed {SEED:#x} ca {case}: {chain:?}");
        assert_eq!(want.paint, Some(sum.grow(base)), "seed {SEED:#x} ca {case}");
        // Mọi hoán vị (Heap).
        let mut order: Vec<usize> = (0..n).collect();
        let mut counters = vec![0usize; n];
        let mut check = |order: &[usize]| {
            let permuted: Vec<EffectStep> = order.iter().map(|&i| chain[i]).collect();
            let got = effect_chain_bounds(Some(base), &permuted, scale);
            assert_eq!(got, want, "seed {SEED:#x} ca {case}: thứ tự {order:?}");
            permutations += 1;
        };
        check(&order);
        let mut i = 0;
        while i < n {
            if counters[i] < i {
                let j = if i.is_multiple_of(2) { 0 } else { counters[i] };
                order.swap(j, i);
                check(&order);
                counters[i] += 1;
                i = 0;
            } else {
                counters[i] = 0;
                i += 1;
            }
        }
    }
    assert!(permutations > 2_000 * 5, "{permutations}");
}

/// Một ca của A.1 (3): bước `DropShadow` σ px `n/16` (sắc nếu `n < 4`), offset px `(mx/den, my/den)` ở `scale`
/// (`den`, `scale` luỹ thừa 2: tham số dp chọn để các số px này chính xác). Lề so với công thức nguyên độc lập
/// `⌈(den·r ∓ m)/den⌉⁺`, rồi với vết thật ở mọi bậc. Trả `(số tổ hợp bậc × trục, số tổ hợp chặt)`; chặt: `d = 8`, `m`
/// nguyên, lề bằng đúng vết.
fn check_dropshadow_cover(
    scale: f32,
    n: i64,
    mx: i64,
    my: i64,
    den: i64,
    what: &str,
) -> (usize, usize) {
    let is_sharp = n < 4;
    let step = drop_shadow(
        mx as f32 / den as f32 / scale,
        my as f32 / den as f32 / scale,
        n as f32 / 16.0 / scale,
    );
    let got = step.insets(scale).expect("lề nguyên");
    // Bậc và K độc lập: sắc ⇒ (1, 0); mờ ⇒ K = ⌈4·(n/16)/d⌉ = ⌈n/(4d)⌉.
    let levels: Vec<(i64, i64)> = if is_sharp {
        vec![(1, 0)]
    } else {
        [1_i64, 2, 4, 8]
            .into_iter()
            .map(|d| (d, (n + 4 * d - 1) / (4 * d)))
            .collect()
    };
    let r = if is_sharp {
        0
    } else {
        8 * ((n + 31) / 32) + 11
    };
    // Lề tính độc lập (số nguyên): ⌈r ∓ m/den⌉⁺.
    let pos = |x: i64| x.max(0) as u32;
    let ceil_den = |x: i64| x.div_euclid(den) + i64::from(x.rem_euclid(den) != 0);
    assert_eq!(
        got,
        insets(
            pos(ceil_den(den * r - mx)),
            pos(ceil_den(den * r - my)),
            pos(ceil_den(den * r + mx)),
            pos(ceil_den(den * r + my)),
        ),
        "{what}"
    );
    let (mut combos, mut tight) = (0, 0);
    for (d, k) in levels {
        for (m, lo, hi) in [(mx, got.left, got.right), (my, got.top, got.bottom)] {
            let (left, right) = extents(d, k, m, den);
            assert!(
                left.max(0) <= i64::from(lo) && right.max(0) <= i64::from(hi),
                "{what}: d {d} K {k} dịch {m}/{den} px: vết ({left}, {right}) vượt lề ({lo}, {hi})"
            );
            if d == 8
                && m % den == 0
                && (left.max(0), right.max(0)) == (i64::from(lo), i64::from(hi))
            {
                tight += 1;
            }
            combos += 1;
        }
    }
    (combos, tight)
}

/// A.1 (3): lề `DropShadow` `(⌈r − dx⌉⁺, ⌈r − dy⌉⁺, ⌈r + dx⌉⁺, ⌈r + dy⌉⁺)` phủ vết thật của cài đặt ở MỌI bậc `d`
/// (vết vét cạn bằng số hữu tỉ, `footprint::extents`), `dx`, `dy` hữu tỉ ngẫu nhiên (âm, dương, nguyên, lẻ `1/8`
/// px), 25 % bóng sắc (vết: dịch song tuyến, `d = 1`, `K = 0`). Scale 1, 2, 4 với tham số chọn để σ px = `n/16`,
/// offset px = `m/8` chính xác. Lề bằng đúng vết ở `d = 8`, `dx` nguyên ở một số ca (cận chặt, không thừa vô ích).
/// Thêm ca ngoài lưới `m/8` (codex blurbl2 r2): offset px `m/1024` cực nhỏ (`±1`, `±2`) và sát số nguyên
/// (`k·1024 ± 1`, k = 1, 19, 20, 27, cạnh `r` 19 và 27). Offset nhỏ hơn nữa (`2^-50`) vượt sức vét cạn của
/// `extents` (chu kỳ `d·2^50`): test `dropshadow_insets_exact_near_integers` kiểm lề của chúng bằng số học chính xác.
/// Ca âm (PB-8, đổi dấu): bóng sắc dịch `+10` px tràn sang phải 10 px, lề đổi dấu cho phải 0.
#[test]
fn dropshadow_insets_cover_footprint() {
    // Ca âm tay: vết của bóng sắc dịch 10 px (d = 1, K = 0): nguồn ở trái 10 px ⇒ (trái −10, phải 10).
    assert_eq!(extents(1, 0, 80, 8), (-10, 10));
    let sharp = drop_shadow(10.0, 0.0, 0.0).insets(1.0).expect("lề");
    assert_eq!(sharp, insets(0, 0, 10, 0));

    const SEED: u64 = 0x5eed_0019_b1b2_0003;
    let mut rng = Rng(SEED);
    let mut combos = 0usize;
    let mut tight = 0usize;
    for case in 0..3_000 {
        let scale = [1.0_f32, 2.0, 4.0][case % 3];
        let is_sharp = rng.next().is_multiple_of(4);
        // σ px = n/16; bóng sắc: n < 4 (dưới 0,25 px).
        let n = if is_sharp {
            rng.int(0, 4)
        } else {
            rng.int(4, 64 * 16)
        };
        let mx = rng.int(-320, 321);
        let my = rng.int(-320, 321);
        let (c, t) =
            check_dropshadow_cover(scale, n, mx, my, 8, &format!("seed {SEED:#x} ca {case}"));
        combos += c;
        tight += t;
    }
    assert!(combos > 15_000, "{combos}");
    assert!(tight > 0, "không ca nào chặt");

    // Ngoài lưới m/8: σ px 0 (sắc), 0,25 (r 19), 3 (r 27); dx = m/1024, dy = −dx.
    const DEN: i64 = 1024;
    let mut extra = 0usize;
    for scale in [1.0_f32, 2.0, 4.0] {
        for n in [0_i64, 4, 48] {
            for m in [
                1,
                2,
                DEN - 1,
                DEN + 1,
                19 * DEN - 1,
                19 * DEN + 1,
                20 * DEN - 1,
                27 * DEN + 1,
            ] {
                for m in [m, -m] {
                    let what = format!("scale {scale} n {n} dịch {m}/{DEN}");
                    extra += check_dropshadow_cover(scale, n, m, -m, DEN, &what).0;
                }
            }
        }
    }
    // 3 scale × 16 offset × (sắc: 1 bậc, hai σ mờ: 4 bậc) × 2 trục.
    assert_eq!(extra, 3 * 16 * (1 + 4 + 4) * 2);
}

/// `v` (`f32` hữu hạn) dạng `(m, e)` với `v = m · 2^e` chính xác, tách từ bit (không phép tính dấu phẩy động).
fn dyadic(v: f32) -> (i128, i32) {
    let bits = v.to_bits();
    let biased = ((bits >> 23) & 0xff) as i32;
    assert!(biased != 0xff, "{v} không hữu hạn");
    let frac = i128::from(bits & 0x7f_ffff);
    let (m, e) = if biased == 0 {
        (frac, -149)
    } else {
        (frac | 1 << 23, biased - 150)
    };
    (if bits >> 31 == 1 { -m } else { m }, e)
}

/// Dạng rút gọn của `(m, e)`: `m` lẻ, hoặc `(0, 0)`.
fn dyadic_norm((m, e): (i128, i32)) -> (i128, i32) {
    if m == 0 {
        (0, 0)
    } else {
        let tz = m.trailing_zeros() as i32;
        (m >> tz, e + tz)
    }
}

/// Tích chính xác (rút gọn) của hai số dạng `(m, e)`.
fn dyadic_mul((a, ea): (i128, i32), (b, eb): (i128, i32)) -> (i128, i32) {
    dyadic_norm((a * b, ea + eb))
}

/// `2^e` (`f32` chuẩn), dựng từ bit.
fn pow2(e: i32) -> f32 {
    assert!((-126..=127).contains(&e), "{e}");
    f32::from_bits(((127 + e) as u32) << 23)
}

/// `⌈r + m · 2^e⌉` bằng số nguyên, chính xác.
fn ceil_sum(r: i128, x: (i128, i32)) -> i128 {
    let (m, e) = dyadic_norm(x);
    if e >= 0 {
        r + (m << e)
    } else {
        assert!(-e <= 100, "{e}");
        let den = 1_i128 << -e;
        let num = (r << -e) + m;
        num.div_euclid(den) + i128::from(num.rem_euclid(den) != 0)
    }
}

/// `reach` của σ px chính xác `s >= 0` (`<= 256`; bảng 3.3, ADR 0019 QĐ-12): 0 nếu `σ < 1/4`, ngược lại
/// `8·⌈σ/2⌉ + 11`.
fn reach_exact(s: (i128, i32)) -> i128 {
    let (m, e) = dyadic_norm(s);
    // ⌊4σ⌋ = −⌈−4σ⌉.
    if -ceil_sum(0, (-m, e + 2)) < 1 {
        0
    } else {
        8 * ceil_sum(0, (m, e - 1)) + 11
    }
}

/// Lề `DropShadow` chính xác khi `r + dx` không biểu diễn được trong `f64` (codex blurbl2 r2): `⌈r + dx⌉` với `r`
/// nguyên phải là `r + ⌈dx⌉`, không phải trần của tổng đã làm tròn (`19 + 2^-50` trong `f64` là `19`). Kỳ vọng tính
/// bằng số học nhị phân chính xác trên số nguyên (`dyadic`, `ceil_sum`, `reach_exact`), không qua công thức của mã.
/// Offset px: `±2^-50`, `±2^-30` (nhân `S` ở scale `S · 2^t` lẻ), sát số nguyên `k ± 2^-F` (`F` lớn nhất có tử
/// `< 2^24` chia hết cho `S`: đúng `k ± 1 ulp` của `f32` ở scale luỹ thừa 2), và số nguyên; `k` quanh `r` (19, 20,
/// 1.035) tới `16.383`; σ dp 0 (sắc), 0,5 (r 19 ở mọi scale), 16; scale 0,5, 1, 1,25, 1,5, 2, 3, 4. Mỗi ca kiểm cả
/// bốn cạnh (`dy = −dx`). Đột biến cộng-rồi-trần (M-ceil-after-add) đỏ ở đây.
#[test]
fn dropshadow_insets_exact_near_integers() {
    // Ca tay: r = reach(1 px) = 19; ⌈19 + 2^-50⌉ = 20, ⌈19 − 2^-50⌉ = 19.
    let tiny = pow2(-50);
    let at = |dx: f32, dy: f32, sigma: f32| drop_shadow(dx, dy, sigma).insets(1.0);
    assert_eq!(at(tiny, -tiny, 1.0), Some(insets(19, 20, 20, 19)));
    assert_eq!(at(-tiny, 0.0, 1.0), Some(insets(20, 19, 19, 19)));
    // Bóng sắc (r = 0): ⌈±2^-50⌉⁺ = (0, 1).
    assert_eq!(at(tiny, -tiny, 0.0), Some(insets(0, 1, 1, 0)));
    // Bộ tính độc lập tự kiểm: reach của 0,2 / 0,25 / 1 / 2 / 3 / 64 px.
    let reaches = [0.2_f32, 0.25, 1.0, 2.0, 3.0, 64.0].map(|s| reach_exact(dyadic(s)));
    assert_eq!(reaches, [0, 19, 19, 19, 27, 267]);

    let ks: [i128; 11] = [1, 2, 3, 7, 18, 19, 20, 100, 1_035, 4_096, 16_383];
    let (mut cases, mut lossy) = (0usize, 0usize);
    for scale in [0.5_f32, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0] {
        // scale = S · 2^t, S lẻ.
        let (s_odd, t) = dyadic_norm(dyadic(scale));
        // Offset px mục tiêu `P / 2^F`.
        let mut targets: Vec<(i128, i32)> = Vec::new();
        for f in [50, 30] {
            targets.extend([(s_odd, f), (-s_odd, f)]);
        }
        for k in ks {
            targets.push((k - k % s_odd, 0));
            for delta in [1_i128, -1] {
                let near = (1..=24).rev().find_map(|f| {
                    let p = (k << f) + delta;
                    (p < 1 << 24 && p % s_odd == 0).then_some((p, f))
                });
                if let Some((p, f)) = near {
                    targets.extend([(p, f), (-p, f)]);
                }
            }
        }
        for (p, f) in targets {
            // dp = P / 2^F / scale = (P / S) · 2^(−F − t), dựng từ số nguyên `< 2^24` và luỹ thừa 2 (chính xác).
            let dp = (p / s_odd) as f32 * pow2(-f - t);
            let px = dyadic_mul(dyadic(dp), dyadic(scale));
            assert_eq!(px, dyadic_norm((p, -f)), "scale {scale} P {p} F {f}");
            assert!(px.0.unsigned_abs() < 1 << 24, "px là f32 chính xác: {px:?}");
            let neg = (-px.0, px.1);
            for sigma in [0.0_f32, 0.5, 16.0] {
                let r = reach_exact(dyadic_mul(dyadic(sigma), dyadic(scale)));
                let side = |x| u32::try_from(ceil_sum(r, x).max(0)).expect("vừa u32");
                let want = insets(side(neg), side(px), side(px), side(neg));
                assert_eq!(
                    drop_shadow(dp, -dp, sigma).insets(scale),
                    Some(want),
                    "scale {scale} σ {sigma} dp dx {p}/2^{f}"
                );
                // Ca mà `r + dx` trong `f64` không chính xác (nơi cộng-rồi-trần có thể sai).
                let (rf, xf) = (r as f64, f64::from(dp * scale));
                if r > 0 && (rf + xf) - rf != xf {
                    lossy += 1;
                }
                cases += 1;
            }
        }
    }
    // Chỉ `±S · 2^-50` làm tròn trong `f64` (7 scale × 2 dấu × 2 σ mờ); ca sát số nguyên `f32` cộng chính xác.
    assert!(cases > 900, "{cases}");
    assert_eq!(lossy, 28);
}

/// Công thức quad bóng TRƯỚC bl2, chép nguyên văn từ `gpu/shadow.rs` ở `2518887` (`reach_px`, `effect_chain_bounds`):
/// gốc A/B của `box_shadow_bounds_unchanged`.
mod before_bl2 {
    use crate::damage::RECT_AA_PX;
    use crate::display_list::RectPrimitive;

    use super::super::super::shadow::{ShadowGeometry, shape_px};

    const REACH_SIGMAS: f32 = 3.0;

    fn reach_px(sigma: f32) -> f32 {
        if sigma == 0.0 {
            0.0
        } else {
            (REACH_SIGMAS * sigma).ceil()
        }
    }

    pub(super) fn bounds(
        rect: &RectPrimitive,
        scale: f32,
        outer: Option<&ShadowGeometry>,
    ) -> ([f32; 4], Option<[f32; 4]>) {
        let shape = crate::damage::rect_raster_quad(shape_px(rect, scale));
        let outer = outer.map(|g| {
            let pad = reach_px(g.sigma) + RECT_AA_PX;
            let [x, y, w, h] = g.target;
            [x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad]
        });
        (shape, outer)
    }
}

/// I-B1 phần bóng (A/B quad bóng): bóng của hình đi qua `effect_chain_bounds` mới cho ĐÚNG từng bit quad hình và quad
/// bóng của công thức trước bl2 (giữ `⌈3σ⌉`, không dùng `reach` của blur), và cùng biên damage `paint(clip)`, trên
/// 20.000 ca ngẫu nhiên (rect, bo góc, offset, spread, σ tới trần, scale lẻ, cả bóng sắc và bóng trong) cộng ca
/// tay. Ca âm: nếu bóng dùng `reach` của blur thì quad khác (σ 2 px: lề 19 + 1 thay 6 + 1).
#[test]
fn box_shadow_bounds_unchanged() {
    let bits = |q: [f32; 4]| q.map(f32::to_bits);
    let rect = rect_dp(10.0, 20.0, 40.0, 30.0);
    let g = plan_shadow(
        &rect,
        &BoxShadow::new(Point::new(3.0, 5.0), 2.0, Color::BLACK),
        ShadowKind::Outer,
        1.0,
    )
    .expect("vẽ");
    let quad = rect_shadow_bounds(&rect, 1.0, Some(&g))
        .outer
        .expect("quad");
    assert_eq!(quad, [6.0, 18.0, 54.0, 44.0]);
    let pad = blur_plan::reach(2.0) as f32 + RECT_AA_PX;
    assert_ne!(
        quad[0],
        g.target[0] - pad,
        "bóng của hình không dùng reach của blur"
    );

    const SEED: u64 = 0x5eed_0019_b1b2_0004;
    let mut rng = Rng(SEED);
    let scales = [1.0_f32, 1.25, 1.5, 1.75, 2.0, 3.0];
    let clips = [
        PixelBox::EVERYTHING,
        pixel_box(0, 0, 320, 240),
        pixel_box(40, 30, 90, 70),
    ];
    let mut drawn = 0usize;
    for case in 0..20_000 {
        let scale = scales[case % scales.len()];
        let rect = rect_dp(
            rng.range(-60.0, 200.0) as f32,
            rng.range(-60.0, 200.0) as f32,
            rng.range(0.0, 120.0) as f32,
            rng.range(0.0, 120.0) as f32,
        )
        .rounded(rng.range(0.0, 40.0) as f32);
        let sigma = match rng.next() % 4 {
            0 => rng.range(0.0, 0.2) as f32, // phần lớn là bóng sắc
            1 => rng.range(0.0, 2.0) as f32,
            2 => rng.range(0.0, 64.0) as f32,
            _ => rng.range(60.0, 80.0) as f32, // kẹp 64 dp
        };
        let s = BoxShadow::new(
            Point::new(rng.range(-30.0, 30.0) as f32, rng.range(-30.0, 30.0) as f32),
            sigma,
            Color::new(0.1, 0.2, 0.3, 0.8),
        )
        .with_spread(rng.range(-20.0, 20.0) as f32);
        for kind in [ShadowKind::Outer, ShadowKind::Inner] {
            let g = plan_shadow(&rect, &s, kind, scale).ok();
            let outer = g.as_ref().filter(|_| kind == ShadowKind::Outer);
            let new = rect_shadow_bounds(&rect, scale, outer);
            let (old_shape, old_outer) = before_bl2::bounds(&rect, scale, outer);
            assert_eq!(bits(new.shape), bits(old_shape), "seed {SEED:#x} ca {case}");
            assert_eq!(
                new.outer.map(bits),
                old_outer.map(bits),
                "seed {SEED:#x} ca {case}: {s:?} scale {scale}"
            );
            for clip in clips {
                let old_paint = union_opt(
                    crate::damage::quad_box(old_shape, clip),
                    old_outer.and_then(|q| crate::damage::quad_box(q, clip)),
                );
                assert_eq!(new.paint(clip), old_paint, "seed {SEED:#x} ca {case}");
            }
            drawn += usize::from(outer.is_some());
        }
    }
    assert!(drawn > 10_000, "{drawn}");
}
