//! Test kế hoạch hiệu ứng (WP-BLUR bl4a): chuỗi hiệu dụng `E*`, target `T`, thang H-B. Số cố định lấy từ phụ lục A
//! của `changes/WP-BLUR.md` (A.2, A.6, A.7); phần ngẫu nhiên so với mô hình độc lập `graphics/blur_ref.rs` (viết ở bl1,
//! không gọi mã sản phẩm).

use super::*;
use crate::geometry::Point;
use crate::graphics::blur_ref;
use crate::graphics::effect::{Blur, DropShadow};

const LIMITS: EffectLimits = EffectLimits {
    max_dimension: 8192,
    uniform_stride: 768,
    format: TargetFormat::Output { bytes_per_pixel: 4 },
};

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Số nguyên trong `[lo, hi)`.
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo) as u64) as i64
    }
}

fn px(x0: i64, y0: i64, x1: i64, y1: i64) -> PixelBox {
    PixelBox::new(x0, y0, x1, y1).expect("hộp khác rỗng")
}

fn blur(sigma: f32) -> Effect {
    Blur::new(sigma).into()
}

fn shadow(offset: (f32, f32), sigma: f32, alpha: f32) -> Effect {
    let color = Color::new(0.0, 0.0, 0.0, alpha);
    DropShadow::new(Point::new(offset.0, offset.1), sigma, color).into()
}

fn insets(e: [u32; 4]) -> Insets {
    let [left, top, right, bottom] = e;
    Insets {
        left,
        top,
        right,
        bottom,
    }
}

/// `T` của lớp có biên nội dung `v`, `KD` `kd`, gốc neo `anchor`.
fn target(
    v: PixelBox,
    kd: PixelBox,
    effects: &[Effect],
    scale: f32,
    anchor: (i64, i64),
) -> PixelBox {
    let chain = effective_chain(effects, scale);
    effect_target(v, kd, chain.insets, anchor).expect("T khác rỗng")
}

/// Bản đầu vào của mô hình tham chiếu. Màu chỉ cần alpha (mô hình bỏ bóng theo alpha).
fn model_effects(effects: &[Effect]) -> Vec<blur_ref::EffectDp> {
    effects
        .iter()
        .map(|e| match *e {
            Effect::Blur(b) => blur_ref::EffectDp::Blur { sigma: b.sigma },
            Effect::DropShadow(s) => blur_ref::EffectDp::DropShadow {
                offset: [s.offset.x, s.offset.y],
                sigma: s.sigma,
                color: [0.0, 0.0, 0.0, f64::from(s.color.a)],
            },
        })
        .collect()
}

/// Danh sách 1–4 hiệu ứng ngẫu nhiên. Tham số là bội của 1/8 để phép nhân scale chính xác ở cả hai cài đặt.
fn random_effects(rng: &mut Rng) -> Vec<Effect> {
    let sigmas = [
        0.0, 0.125, 0.25, 1.0, 4.0, 8.0, 8.125, 16.0, 20.0, 33.0, 64.0,
    ];
    (0..rng.range(1, 5))
        .map(|_| {
            let sigma = sigmas[rng.range(0, sigmas.len() as i64) as usize];
            if rng.range(0, 2) == 0 {
                blur(sigma)
            } else {
                let eighth = |v: i64| v as f32 / 8.0;
                let offset = (eighth(rng.range(-200, 201)), eighth(rng.range(-200, 201)));
                let alpha = [0.0, 0.5, 1.0][rng.range(0, 3) as usize];
                shadow(offset, sigma, alpha)
            }
        })
        .collect()
}

/// Q-B8: `Blur` có σ px dưới 0,25 và `DropShadow` alpha `<= 0` bị bỏ (không lề); σ xét SAU khi nhân scale; bóng σ nhỏ
/// (sắc) giữ lại. Thứ tự các bước còn lại không đổi.
#[test]
fn effect_chain_identity_dropped() {
    assert_eq!(effective_chain(&[], 1.0), EffectChain::default());
    let dropped = [
        blur(0.0),
        blur(0.2),
        shadow((50.0, 0.0), 8.0, 0.0),
        shadow((50.0, 0.0), 8.0, -0.0),
        shadow((50.0, 0.0), 8.0, -0.5),
    ];
    for effect in dropped {
        assert_eq!(
            effective_chain(&[effect], 1.0),
            EffectChain::default(),
            "{effect:?}"
        );
    }
    assert_eq!(
        effective_chain(&[blur(0.2)], 2.0).steps,
        [StepPx::Blur { sigma: 0.4 }],
        "0,2 dp ở scale 2 là 0,4 px: không đồng nhất"
    );
    let faint = f32::MIN_POSITIVE;
    let chain = effective_chain(
        &[
            blur(0.1),
            shadow((1.0, -2.0), 0.0, faint),
            blur(10.0),
            shadow((0.0, 4.0), 8.0, -0.0),
        ],
        1.0,
    );
    assert_eq!(
        chain.steps,
        [
            StepPx::DropShadow {
                offset: [1.0, -2.0],
                sigma: 0.0,
                color: Color::new(0.0, 0.0, 0.0, faint),
            },
            StepPx::Blur { sigma: 10.0 },
        ]
    );
    // Bóng sắc: lề chỉ là độ dịch (phải 1, trên 2); `Blur` 10 px: reach 51 mỗi phía.
    assert_eq!(chain.insets, insets([51, 53, 52, 51]));
}

/// Các số của A.2b, A.2c, A.2d và ví dụ X14 (a); căn lưới theo gốc neo; `T` bị cắt theo vùng còn thấy được.
#[test]
fn effect_target_formula_cases() {
    let full = px(0, 0, 1920, 1080);
    for (effects, size) in [
        (vec![blur(4.0)], (1984, 1144)),
        (vec![blur(8.0)], (2016, 1176)),
        (vec![blur(16.0)], (2080, 1240)),
        (vec![blur(64.0)], (2464, 1624)),
        (vec![shadow((0.0, 4.0), 8.0, 1.0)], (2016, 1160)),
        (vec![shadow((0.0, 8.0), 16.0, 1.0)], (2080, 1224)),
    ] {
        let t = target(full, full, &effects, 1.0, (0, 0));
        assert_eq!((t.x1 - t.x0, t.y1 - t.y0), size, "{effects:?}");
    }
    let line = target(
        px(0, 0, 320, 24),
        px(-1000, -1000, 1280, 720),
        &[shadow((0.0, 2.0), 4.0, 1.0)],
        1.0,
        (0, 0),
    );
    assert_eq!((line.x1 - line.x0, line.y1 - line.y0), (384, 88), "S-DS");
    let chain = effective_chain(&[blur(10.0), shadow((0.0, 4.0), 8.0, 1.0)], 1.0);
    assert_eq!(chain.insets, insets([94, 90, 94, 98]), "X14 (a)");

    // Gốc neo: hộp đúng bội 8 tính từ neo thì không nới; neo khác thì nới ra ngoài, kể cả toạ độ âm và neo rất xa.
    let v = px(-5, 3, 11, 19);
    let far = px(-1000, -1000, 1000, 1000);
    assert_eq!(effect_target(v, far, Insets::ZERO, (-5, 3)), Some(v));
    let aligned = Some(px(-8, 0, 16, 24));
    assert_eq!(effect_target(v, far, Insets::ZERO, (0, 0)), aligned);
    assert_eq!(
        effect_target(v, far, Insets::ZERO, (i64::MIN, i64::MIN)),
        aligned
    );

    // Bóng dịch sang phải 100 px (sắc): nội dung ở ngoài mép TRÁI của `KD` vẫn cần, tới 100 px.
    let kd = px(0, 0, 64, 64);
    let effects = [shadow((100.0, 0.0), 0.0, 1.0)];
    let t = target(px(-160, 0, 200, 64), kd, &effects, 1.0, (0, 0));
    assert_eq!(t, px(-104, 0, 64, 64));
    // Không pixel nào thấy được: `T` rỗng.
    let chain = effective_chain(&effects, 1.0);
    assert_eq!(
        effect_target(px(200, 0, 300, 64), kd, chain.insets, (0, 0)),
        None
    );
}

/// Offset hữu hạn cực lớn nhân scale bị kẹp `2^14` px, nên `T` hữu hạn; cạnh vượt giới hạn device thì lùi cả lớp mà
/// không hỏi ngân sách.
#[test]
fn effect_target_too_large_falls_back_without_asking() {
    let full = px(0, 0, 1920, 1080);
    let effects = [shadow((3e38, 0.0), 8.0, 1.0), blur(1.0)];
    let chain = effective_chain(&effects, 3.0);
    let StepPx::DropShadow { offset, .. } = chain.steps[0] else {
        panic!("{chain:?}");
    };
    assert_eq!(offset, [16384.0, 0.0]);
    let wide = px(-20_000, 0, 1920, 1080);
    let t = effect_target(wide, full, chain.insets, (0, 0)).expect("T");
    assert!(t.x1 - t.x0 > 8192, "{t:?}");
    let refuse = |_| panic!("không được hỏi ngân sách");
    assert_eq!(
        plan_effects(t, &chain.steps, LIMITS, refuse),
        EffectOutcome::LayerFallback {
            too_large: true,
            skipped: 3,
        }
    );
    // Giới hạn tính cả hai chiều; đúng bằng giới hạn thì được.
    let steps = [StepPx::Blur { sigma: 1.0 }];
    for (size, ok) in [
        ((8192, 8), true),
        ((8, 8192), true),
        ((8200, 8), false),
        ((8, 8200), false),
    ] {
        let outcome = plan_effects(px(0, 0, size.0, size.1), &steps, LIMITS, |_| true);
        assert_eq!(
            matches!(outcome, EffectOutcome::Plan(_)),
            ok,
            "{size:?}: {outcome:?}"
        );
    }
}

/// `E*`, lề và `T` khớp mô hình tham chiếu trên 20.000 lớp ngẫu nhiên.
#[test]
fn effect_target_matches_model() {
    let mut rng = Rng(20_261_222);
    let mut compared = 0;
    for n in 0..20_000 {
        let effects = random_effects(&mut rng);
        let scale = [1.0, 1.25, 1.5, 2.0, 3.0][rng.range(0, 5) as usize];
        let chain = effective_chain(&effects, scale);
        let model = blur_ref::effective_chain(&model_effects(&effects), scale);
        assert_eq!(chain.steps.len(), model.len(), "ca {n}: {effects:?}");
        for (step, want) in chain.steps.iter().zip(&model) {
            let same = match (*step, *want) {
                (StepPx::Blur { sigma }, blur_ref::StepPx::Blur { sigma: s }) => {
                    f64::from(sigma) == s
                }
                (
                    StepPx::DropShadow { offset, sigma, .. },
                    blur_ref::StepPx::DropShadow {
                        offset: o,
                        sigma: s,
                        ..
                    },
                ) => offset.map(f64::from) == o && f64::from(sigma) == s,
                _ => false,
            };
            assert!(same, "ca {n}: {step:?} khác {want:?}");
        }
        let ins = blur_ref::chain_insets(&model);
        let i = chain.insets;
        assert_eq!([i.left, i.top, i.right, i.bottom].map(i64::from), ins);
        let mut random_box = || {
            let (x, y) = (rng.range(-300, 300), rng.range(-300, 300));
            (x, y, x + rng.range(1, 600), y + rng.range(1, 600))
        };
        let (v, kd) = (random_box(), random_box());
        let anchor = (rng.range(-50, 50), rng.range(-50, 50));
        let got = effect_target(
            px(v.0, v.1, v.2, v.3),
            px(kd.0, kd.1, kd.2, kd.3),
            chain.insets,
            anchor,
        );
        let rect = |b: (i64, i64, i64, i64)| blur_ref::IRect::new(b.0, b.1, b.2, b.3);
        let want = blur_ref::target(rect(v), rect(kd), ins, [anchor.0, anchor.1]);
        assert_eq!(
            got.map(|t| (t.x0, t.y0, t.x1, t.y1)),
            want.map(|t| (t.x0, t.y0, t.x1, t.y1)),
            "ca {n}: v {v:?} kd {kd:?} {effects:?}"
        );
        compared += usize::from(got.is_some());
    }
    assert!(compared > 10_000, "{compared}");
}

/// Bảng ca cố định của 3.6 (A.6b) ở mức thuần; bản GPU là `effect_ladder_fixed_budgets` (bl7).
#[test]
fn effect_ladder_fixed_budget_table() {
    let t = px(0, 0, 256, 256);
    let steps = effective_chain(&[blur(12.0), shadow((0.0, 4.0), 4.0, 1.0)], 1.0).steps;
    let run = |available: u64| plan_effects(t, &steps, LIMITS, |d| d.gpu <= available);
    for (available, level, divisors, bytes, passes, degraded, skipped) in [
        (10_000_000, 0, vec![2, 1], 917_504, 7, 0, 0),
        (917_504, 0, vec![2, 1], 917_504, 7, 0, 0),
        (917_503, 1, vec![4, 2], 688_128, 8, 2, 0),
        (600_000, 2, vec![8, 4], 565_248, 8, 4, 0),
        (550_000, 3, vec![8, 8], 532_480, 8, 5, 0),
        (532_480, 3, vec![8, 8], 532_480, 8, 5, 0),
        (532_479, 0, vec![2], 393_216, 4, 0, 1),
        (500_000, 0, vec![2], 393_216, 4, 0, 1),
        (300_000, 1, vec![4], 294_912, 4, 1, 1),
        (270_000, 0, vec![], 262_144, 0, 0, 2),
        (262_144, 0, vec![], 262_144, 0, 0, 2),
    ] {
        let demand = Demand {
            gpu: bytes,
            instance: u64::from(passes) * 768,
        };
        assert_eq!(
            run(available),
            EffectOutcome::Plan(EffectPlan {
                level,
                divisors,
                demand,
                passes,
                degraded,
                skipped,
            }),
            "còn trống {available}"
        );
    }
    assert_eq!(
        run(262_143),
        EffectOutcome::LayerFallback {
            too_large: false,
            skipped: 3,
        }
    );
}

/// A.6c và A.7 (8): thang thủ tục khớp mô hình liệt kê trên 20.000 ca, nhu cầu hai phần (target + uniform).
#[test]
fn effect_ladder_matches_enumeration() {
    let mut rng = Rng(20_261_220);
    let (mut plans, mut degraded, mut skipped, mut fallbacks) = (0, 0, 0, 0);
    for n in 0..20_000 {
        let effects = random_effects(&mut rng);
        let steps = effective_chain(&effects, 1.0).steps;
        let model = blur_ref::effective_chain(&model_effects(&effects), 1.0);
        let (w, h) = (8 * rng.range(1, 64), 8 * rng.range(1, 64));
        let available = rng.range(0, w * h * 4 * 5) as u64;
        let t = px(-8, 16, w - 8, h + 16);
        let got = plan_effects(t, &steps, LIMITS, |d| d.gpu + d.instance <= available);
        let want = blur_ref::ladder(w as u64, h as u64, &model, 768, |d| {
            d.gpu + d.instance <= available
        });
        match (&got, &want) {
            (
                EffectOutcome::Plan(p),
                blur_ref::Outcome::Plan {
                    levels,
                    demand,
                    effect_passes,
                    effects_degraded,
                    effects_skipped,
                },
            ) => {
                assert_eq!(&p.divisors, levels, "ca {n}: {effects:?}");
                assert_eq!(
                    (p.demand.gpu, p.demand.instance),
                    (demand.gpu, demand.instance)
                );
                assert_eq!(
                    (p.passes, p.degraded, p.skipped),
                    (*effect_passes, *effects_degraded, *effects_skipped),
                    "ca {n}: {effects:?}"
                );
                plans += 1;
                degraded += usize::from(p.degraded > 0);
                skipped += usize::from(p.skipped > 0);
            }
            (
                EffectOutcome::LayerFallback {
                    too_large: false,
                    skipped,
                },
                blur_ref::Outcome::LayerFallback { effects_skipped },
            ) => {
                assert_eq!(skipped, effects_skipped, "ca {n}: {effects:?}");
                fallbacks += 1;
            }
            _ => panic!("ca {n}: {got:?} khác {want:?}"),
        }
    }
    println!(
        "MEASURED ladder plans {plans}, degraded {degraded}, skipped {skipped}, fallbacks {fallbacks}"
    );
    assert!(plans > 0 && degraded > 0 && skipped > 0 && fallbacks > 0);
}

/// A.7 (6), (8): byte uniform (số pass × stride) đi vào `Demand::instance`. `T` 8 × 8: hạ bậc làm TĂNG tổng (2.048 lên
/// 3.456 B), nên thiếu 1 byte thì bỏ bước, không dừng ở bậc hạ.
#[test]
fn effect_ladder_counts_uniform_bytes() {
    let t = px(0, 0, 8, 8);
    let steps = [StepPx::Blur { sigma: 4.0 }];
    let mut asked = Vec::new();
    let outcome = plan_effects(t, &steps, LIMITS, |d| {
        asked.push(d.gpu + d.instance);
        d.gpu + d.instance <= 2047
    });
    assert_eq!(asked[..2], [2048, 3456]);
    assert_eq!(asked.last(), Some(&256));
    assert_eq!(
        outcome,
        EffectOutcome::Plan(EffectPlan {
            level: 0,
            divisors: vec![],
            demand: Demand {
                gpu: 256,
                instance: 0,
            },
            passes: 0,
            degraded: 0,
            skipped: 1,
        })
    );
    for (alignment, stride) in [(32, 640), (64, 640), (128, 640), (256, 768)] {
        assert_eq!(uniform_stride(alignment), stride);
        assert_eq!(blur_ref::slot_stride(u64::from(alignment)), stride);
    }
    assert_eq!(blur_ref::effect_params_layout().1, EFFECT_PARAMS_SIZE);
}

/// Byte target theo số byte mỗi pixel THẬT của định dạng đích (WP-MSAA 7.1), không giả định 4: đích 8 B/px tốn gấp đôi
/// ở mọi nấc; byte uniform không đổi.
#[test]
fn effect_ladder_uses_the_format_size() {
    let t = px(0, 0, 256, 256);
    let steps = effective_chain(&[blur(12.0), shadow((0.0, 4.0), 4.0, 1.0)], 1.0).steps;
    let wide = EffectLimits {
        format: TargetFormat::Output { bytes_per_pixel: 8 },
        ..LIMITS
    };
    let ask = |limits| {
        let mut asked = Vec::new();
        plan_effects(t, &steps, limits, |d| {
            asked.push(d);
            false
        });
        asked
    };
    let (narrow, wide) = (ask(LIMITS), ask(wide));
    assert_eq!(narrow[0].gpu, 917_504);
    assert_eq!(narrow.len(), wide.len());
    for (n, w) in narrow.iter().zip(&wide) {
        assert_eq!((2 * n.gpu, n.instance), (w.gpu, w.instance));
    }
}
