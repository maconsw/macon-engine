//! Test của kế hoạch tầng nền (WP-BACKDROP bk3): ca số của kế hoạch (3.7, 3.8, A.1, A.3), vét cạn bảng D-K, và so với
//! mô hình liệt kê `graphics/backdrop_ref.rs`.

use super::*;
use crate::display_list::layer::LayerShape;
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::backdrop_ref;
use crate::graphics::blur_ref::{self, IRect};
use crate::graphics::effect::{Blur, DropShadow, Effect};

use super::super::effect_plan::{effect_target, effective_chain};
use super::super::layer_bounds::layer_shape_box;
use super::super::layer_decide::{ContentBounds, Ink};

const FORMAT: TargetFormat = TargetFormat::Output { bytes_per_pixel: 4 };
const STRIDE: u64 = 768;
const LIMITS: EffectLimits = EffectLimits {
    max_dimension: 8192,
    uniform_stride: STRIDE,
    format: FORMAT,
};

fn px(x0: i64, y0: i64, x1: i64, y1: i64) -> PixelBox {
    PixelBox::new(x0, y0, x1, y1).expect("hộp khác rỗng")
}

fn irect(b: PixelBox) -> IRect {
    IRect::new(b.x0, b.y0, b.x1, b.y1)
}

/// Tấm trơn được thử chạy.
fn slab(shape: PixelBox, sigma_px: f32) -> BackdropInput<'static> {
    BackdropInput {
        shape: Some(shape),
        sigma_px,
        capture: true,
        content: None,
    }
}

fn plan_of(outcome: BackdropOutcome) -> BackdropPlan {
    match outcome {
        BackdropOutcome::Plan(plan) => plan,
        other @ BackdropOutcome::LayerFallback { .. } => panic!("{other:?}"),
    }
}

/// `Ŝ` là giao ba hộp; `A` nới `r` rồi căn lưới khung (A.1).
#[test]
fn backdrop_capture_region_cases() {
    let dst = Some(px(0, 0, 512, 512));
    let shape = LayerShapeBox::Other(Some(px(-20, 100, 300, 600)));
    assert_eq!(
        composite_box(shape, Some(px(10, 0, 900, 900)), dst),
        Some(px(10, 100, 300, 512))
    );
    assert_eq!(composite_box(shape, Some(px(300, 0, 400, 400)), dst), None);
    assert_eq!(composite_box(shape, None, dst), None);
    assert_eq!(composite_box(LayerShapeBox::Other(None), dst, dst), None);
    // Gốc không hình: `G_P = K ∩ D`.
    assert_eq!(composite_box(LayerShapeBox::None, dst, dst), dst);

    for (shape, sigma, want) in [
        // `r = 8·12 + 11 = 107`.
        (px(0, 0, 256, 256), 24.0, px(-112, -112, 368, 368)),
        // Trượt 1 px: cùng vùng thu, vì lưới neo theo khung (I-K5).
        (px(1, 0, 257, 256), 24.0, px(-112, -112, 368, 368)),
        (px(0, 0, 960, 540), 24.0, px(-112, -112, 1072, 648)),
        // σ đồng nhất: chỉ căn lưới.
        (px(3, 3, 10, 17), 0.2, px(0, 0, 16, 24)),
        (px(8, 8, 16, 16), 0.0, px(8, 8, 16, 16)),
    ] {
        assert_eq!(capture_region(shape, sigma), want, "{shape:?}, σ {sigma}");
    }
}

/// `read_P` (3.3): kẹp vào `G_P`; trong `G_P` mà ngoài `T_P` là trong suốt.
#[test]
fn backdrop_read_rule_cases() {
    let layer_root = ReadRule {
        target: px(20, 30, 60, 70),
        region: px(10, 10, 100, 100),
    };
    for (q, want) in [
        ((20, 30), Some((0, 0))),
        ((59, 69), Some((39, 39))),
        ((15, 40), None),
        ((60, 40), None),
        // Kẹp về (10, 40), ngoài `T_P`.
        ((-50, 40), None),
    ] {
        assert_eq!(layer_root.texel(q), want, "{q:?}");
    }
    let r = ReadRule {
        target: px(0, 0, 100, 80),
        region: px(0, 0, 100, 80),
    };
    assert_eq!(r.texel((-5, 200)), Some((0, 79)));
    assert_eq!(r.texel((130, 40)), Some((99, 40)));
}

/// Byte và pass của A.1 và A.3.
#[test]
fn backdrop_bytes_fixed() {
    let total = |shapes: &[PixelBox], sigma: f32, k: u32| -> u64 {
        shapes
            .iter()
            .map(|s| backdrop_level(*s, sigma, k, FORMAT).bytes)
            .sum()
    };
    let quarters = |w: i64, h: i64| {
        [
            px(0, 0, w / 2, h / 2),
            px(w / 2, 0, w, h / 2),
            px(0, h / 2, w / 2, h),
            px(w / 2, h / 2, w, h),
        ]
    };
    let (hd, qhd) = (quarters(1920, 1080), quarters(2560, 1440));
    assert_eq!(total(&hd, 24.0, 0), 11_893_760);
    assert_eq!(total(&hd, 24.0, 1), 9_194_240);
    assert_eq!(total(&qhd, 24.0, 0), 20_424_704);
    assert_eq!(total(&qhd, 24.0, 1), 16_165_376);
    assert_eq!(total(&hd, 4.0, 0), 47_616_000);
    assert_eq!(total(&hd, 0.0, 0), 8_294_400);
    assert_eq!(total(&[px(100, 100, 500, 400)], 20.0, 0), 764_992);
    assert_eq!(total(&[px(150, 150, 750, 600)], 30.0, 0), 1_707_840);
    assert_eq!(total(&[px(200, 200, 1000, 800)], 40.0, 0), 2_194_176);
    assert_eq!(total(&[px(0, 0, 1920, 1080)], 20.0, 0), 10_980_864);
    assert_eq!(total(&[px(0, 0, 2560, 1440)], 20.0, 0), 19_236_864);

    let at = |sigma: f32, k: u32| {
        let l = backdrop_level(px(0, 0, 256, 256), sigma, k, FORMAT);
        (l.divisor, l.side, l.bytes, l.passes, l.degraded)
    };
    assert_eq!(at(24.0, 0), (Some(4), 120, 492_544, 3, 0));
    for k in 1..4 {
        assert_eq!(at(24.0, k), (Some(8), 60, 319_744, 3, 1));
    }
    // `d = 1`: hai pass, target cỡ `A` (`r = 27`, `A` 320 × 320).
    assert_eq!(at(4.0, 0), (Some(1), 320, 262_144 + 1_638_400, 2, 0));
    for k in 0..4 {
        assert_eq!(at(0.0, k), (None, 0, 262_144, 0, 0));
    }
}

/// Hạng đếm lớp đủ điều kiện theo thứ tự gặp; lớp không đủ điều kiện không chiếm chỗ (Q-K5).
#[test]
fn backdrop_rank_preorder() {
    let mut rank = BackdropRank::default();
    for n in 1..=8 {
        assert_eq!(rank.enter(false), Admission::Ineligible, "trước {n}");
        assert_eq!(rank.enter(true), Admission::Ranked, "hạng {n}");
    }
    assert_eq!(rank.enter(true), Admission::OverRank);
    assert_eq!(rank.enter(false), Admission::Ineligible);
    assert_eq!(rank.enter(true), Admission::OverRank);
}

/// Vét cạn bảng D-K: hình × clip (thấy, chỉ thấy phần tràn, không thấy) × lề hiệu ứng × nội dung × mực × ngân sách.
/// Kỳ vọng viết từ chữ của 3.7, không từ `decide`.
#[test]
fn backdrop_decision_table_exhaustive() {
    let s = px(100, 0, 140, 40);
    let dst = px(0, 0, 200, 200);
    let spill = Insets {
        left: 12,
        ..Insets::ZERO
    };
    let part = px(100, 0, 104, 40);
    let over = px(100, 0, 106, 40);
    let bounds = |proven, text_estimate, has_text| ContentBounds {
        proven,
        text_estimate,
        has_text,
    };
    let contents = [
        bounds(None, None, false),
        bounds(Some(s), None, false),
        bounds(Some(part), None, false),
        bounds(None, Some(part), true),
        bounds(None, None, true),
    ];
    let mut seen = [0_u32; 7];
    let mut cases = 0;
    for opacity in [OpacityClass::Zero, OpacityClass::Partial, OpacityClass::One] {
        for shape in [
            LayerShapeBox::GridRect(s),
            LayerShapeBox::Other(Some(s)),
            LayerShapeBox::Other(None),
        ] {
            for (reach, clip) in [(2, dst), (1, px(0, 0, 95, 200)), (0, px(0, 0, 50, 200))] {
                for effects in [None, Some(Insets::ZERO), Some(spill)] {
                    for content in contents {
                        for ink in [None, Some(None), Some(Some(part)), Some(Some(over))] {
                            for bits in 0..8 {
                                let (pre_ok, fin_ok, again) =
                                    (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
                                let has_shape = shape != LayerShapeBox::Other(None);
                                let covered = has_shape && reach == 2;
                                let visible =
                                    covered || (has_shape && reach == 1 && effects == Some(spill));
                                // Phần của hình mà pixel thấy được còn phụ thuộc.
                                let seen_box = if reach == 2 { s } else { px(100, 0, 107, 40) };
                                let v = content
                                    .proven
                                    .or(content.text_estimate)
                                    .and_then(|b| b.intersect(seen_box));
                                let inside =
                                    |i: PixelBox| v.is_some_and(|v| v.intersect(i) == Some(i));
                                // Lần dựng lại chỉ có khi mực đã tràn `V`.
                                if again && !matches!(ink, Some(Some(i)) if !inside(i)) {
                                    continue;
                                }
                                let bare = if covered {
                                    BackdropStep::Slab
                                } else {
                                    BackdropStep::Cull
                                };
                                let empty = content.proven.is_none() && !content.has_text;
                                let want = if opacity == OpacityClass::Zero {
                                    BackdropStep::Cull
                                } else if !visible || empty {
                                    bare
                                } else if v.is_some() && !pre_ok {
                                    BackdropStep::Content(Step::Fallback)
                                } else {
                                    match ink {
                                        None => BackdropStep::Content(Step::Build { v }),
                                        Some(None) => bare,
                                        Some(Some(i)) if !inside(i) && !again => {
                                            BackdropStep::Content(Step::Rebuild { v2: i })
                                        }
                                        Some(Some(_)) if !fin_ok => {
                                            BackdropStep::Content(Step::Fallback)
                                        }
                                        Some(Some(i)) => BackdropStep::Content(Step::Acquire {
                                            rect: if again { i } else { v.expect("V") },
                                        }),
                                    }
                                };
                                let facts = LayerFacts {
                                    bounds: content,
                                    ink: ink.map_or(Ink::NotBuilt, Ink::Built),
                                    opacity,
                                    shape,
                                    clip: Some(clip),
                                    target: Some(dst),
                                    pre_ok,
                                    fin_ok,
                                    // `V ⊆ mực` ở mọi ca tràn, nên `V' = mực`.
                                    rebuilt: ink.flatten().filter(|_| again),
                                    effects,
                                };
                                assert_eq!(decide_backdrop(&facts), want, "{facts:?}");
                                seen[match want {
                                    BackdropStep::Cull => 0,
                                    BackdropStep::Slab => 1,
                                    BackdropStep::Content(Step::Build { .. }) => 2,
                                    BackdropStep::Content(Step::Acquire { .. }) => 3,
                                    BackdropStep::Content(Step::Rebuild { .. }) => 4,
                                    BackdropStep::Content(Step::Fallback) => 5,
                                    BackdropStep::Content(_) => 6,
                                }] += 1;
                                cases += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    println!("MEASURED backdrop decisions {cases}, theo kết cục {seen:?}");
    assert!(seen[..6].iter().all(|n| *n > 0), "{seen:?}");
    assert_eq!(seen[6], 0);
}

/// Bảng `table:cull` (3.7): hình ngoài đích bỏ hẳn phần backdrop, chỉ còn phần nội dung tràn vào đích nếu có.
#[test]
fn backdrop_offscreen_shape_cases() {
    let small = px(0, 0, 10, 10);
    let dst = px(0, 0, 100, 100);
    let right = LayerShapeBox::Other(Some(px(105, 20, 145, 60)));
    let far = LayerShapeBox::Other(Some(px(100, 100, 120, 120)));
    let negative = LayerShapeBox::Other(Some(px(-50, -50, -10, -10)));
    // (hình, đích, độ dời của bóng sắc, pixel dải tràn)
    for (shape, dst, shadow_dx, strip) in [
        (far, small, None, 0),
        (negative, dst, None, 0),
        (LayerShapeBox::Other(None), dst, None, 0),
        (right, dst, Some(-12.0), 280),
        (right, dst, Some(12.0), 0),
    ] {
        let effects: Vec<Effect> = shadow_dx
            .map(|dx| DropShadow::new(Point::new(dx, 0.0), 0.0, Color::BLACK).into())
            .into_iter()
            .collect();
        let chain = effective_chain(&effects, 1.0);
        let content = shadow_dx.and_then(|_| shape.pixel_box());
        let facts = LayerFacts {
            bounds: ContentBounds {
                proven: content,
                ..ContentBounds::default()
            },
            ink: Ink::Built(content),
            opacity: OpacityClass::One,
            shape,
            clip: Some(dst),
            target: Some(dst),
            pre_ok: true,
            fin_ok: true,
            rebuilt: None,
            effects: (!chain.steps.is_empty()).then_some(chain.insets),
        };
        let what = format!("{shape:?}, bóng {shadow_dx:?}");
        assert_eq!(composite_box(shape, Some(dst), Some(dst)), None, "{what}");
        let step = decide_backdrop(&facts);
        if strip == 0 {
            assert_eq!(step, BackdropStep::Cull, "{what}");
            continue;
        }
        let BackdropStep::Content(Step::Acquire { rect }) = step else {
            panic!("{what}: {step:?}");
        };
        let painted: u64 = spill_strips(chain.insets.grow(rect), dst, None)
            .map(PixelBox::area)
            .sum();
        assert_eq!(painted, strip, "{what}");
        // Không byte, pass hay lượt bỏ nào của backdrop; chỉ `C`, ảnh kia của bóng, một pass và một ô ghép.
        let t = effect_target(rect, dst, chain.insets, (105, 20)).expect("T");
        let input = BackdropInput {
            shape: None,
            sigma_px: 24.0,
            capture: true,
            content: Some((t, &chain.steps)),
        };
        let plan = plan_of(plan_backdrop_layer(&input, LIMITS, |_| true));
        assert_eq!(plan.backdrop, None);
        assert_eq!(
            (plan.passes, plan.degraded, plan.skipped),
            (1, 0, 0),
            "{what}"
        );
        assert_eq!(
            plan.demand,
            Demand {
                gpu: 2 * 4 * t.area(),
                instance: 2 * STRIDE,
            }
        );
        assert_eq!(
            plan_backdrop_layer(&input, LIMITS, |_| false),
            BackdropOutcome::LayerFallback {
                too_large: false,
                skipped: 2,
            }
        );
    }
}

/// Dải tràn: phần của ảnh nội dung ngoài `Ŝ`, phủ mỗi pixel đúng một lần.
#[test]
fn backdrop_spill_strips_cover_once() {
    let shape = px(10, 10, 20, 20);
    let kd = px(0, 0, 30, 30);
    for content in [
        px(4, 4, 26, 26),
        px(10, 4, 20, 26),
        px(12, 12, 18, 18),
        px(-8, 15, 40, 40),
        px(22, 0, 28, 30),
    ] {
        let strips: Vec<PixelBox> = spill_strips(content, kd, Some(shape)).collect();
        assert!(strips.len() <= 4);
        for y in -10..45 {
            for x in -10..45 {
                let hits = strips.iter().filter(|s| s.contains(x, y)).count();
                let want = content.contains(x, y) && kd.contains(x, y) && !shape.contains(x, y);
                assert_eq!(hits, usize::from(want), "{content:?} ({x}, {y})");
            }
        }
    }
}

/// Ca cố định của thang ở tấm trơn (3.8, A.3).
#[test]
fn backdrop_ladder_fixed_budget_table() {
    let input = slab(px(0, 0, 256, 256), 24.0);
    let run = |available: u64| plan_of(plan_backdrop_layer(&input, LIMITS, |d| d.gpu <= available));
    for (available, divisor, gpu, passes, degraded, skipped) in [
        (492_544, Some(4), 492_544, 3, 0, 0),
        (492_543, Some(8), 319_744, 3, 1, 0),
        (319_744, Some(8), 319_744, 3, 1, 0),
        (319_743, None, 0, 0, 0, 1),
        (0, None, 0, 0, 0, 1),
    ] {
        let plan = run(available);
        assert_eq!(plan.content, None);
        assert_eq!(
            (
                plan.backdrop.and_then(|b| b.divisor),
                plan.demand.gpu,
                plan.demand.instance,
                plan.passes,
                plan.degraded,
                plan.skipped
            ),
            (
                divisor,
                gpu,
                (u64::from(passes) + 1) * STRIDE,
                passes,
                degraded,
                skipped
            ),
            "còn trống {available}"
        );
    }
    // Không được thử (hạng, thiếu `R`, gốc lùi): lùi đặc dù còn chỗ.
    let denied = BackdropInput {
        capture: false,
        ..input
    };
    let plan = plan_of(plan_backdrop_layer(&denied, LIMITS, |_| true));
    assert_eq!((plan.backdrop, plan.demand.gpu, plan.skipped), (None, 0, 1));
    assert_eq!(
        plan_backdrop_layer(&input, LIMITS, |_| false),
        BackdropOutcome::LayerFallback {
            too_large: false,
            skipped: 2,
        }
    );
}

/// Giới hạn cạnh xét target thật của từng nấc, không xét `A` (3.8, A.7); nấc vượt không hỏi ngân sách.
#[test]
fn backdrop_ladder_texture_limit_per_level() {
    let wide = px(0, 0, 8192, 512);
    let run = |sigma: f32, max_dimension: u32| {
        let mut asked = Vec::new();
        let limits = EffectLimits {
            max_dimension,
            ..LIMITS
        };
        let plan = plan_of(plan_backdrop_layer(&slab(wide, sigma), limits, |d| {
            asked.push(d);
            true
        }));
        assert_eq!(asked, [plan.demand]);
        let level = plan.backdrop.map(|b| (b.divisor, b.side));
        (level, plan.degraded, plan.skipped)
    };
    assert_eq!(backdrop_level(wide, 4.0, 0, FORMAT).side, 8256);
    assert_eq!(run(4.0, 8192), (Some((Some(2), 4128)), 1, 0));
    assert_eq!(run(256.0, 8192), (Some((Some(8), 1284)), 0, 0));
    assert_eq!(run(4.0, 1024), (None, 0, 1));
}

/// Target nội dung vượt giới hạn cạnh: lùi cả lớp, không hỏi ngân sách.
#[test]
fn backdrop_ladder_content_too_large() {
    let input = BackdropInput {
        content: Some((px(0, 0, 8200, 8), &[])),
        ..slab(px(0, 0, 64, 64), 8.0)
    };
    assert_eq!(
        plan_backdrop_layer(&input, LIMITS, |_| panic!("không hỏi")),
        BackdropOutcome::LayerFallback {
            too_large: true,
            skipped: 2,
        }
    );
}

/// Bảng `table:hk_bytes`: một nấc chung cho backdrop và nội dung khi backdrop mờ; σ 0 thì chỉ nội dung hạ (PK-35).
#[test]
fn backdrop_ladder_levels_split() {
    let shape = px(64, 64, 320, 320);
    let chain = effective_chain(&[Blur::new(8.0).into()], 1.0);
    let run = |sigma_px: f32, capture: bool, available: u64| {
        let input = BackdropInput {
            capture,
            content: Some((shape, &chain.steps)),
            ..slab(shape, sigma_px)
        };
        let plan = plan_of(plan_backdrop_layer(&input, LIMITS, |d| d.gpu <= available));
        let content = plan.content.expect("nội dung").divisors;
        (
            plan.backdrop.map(|b| b.divisor),
            content,
            plan.demand.gpu,
            plan.degraded,
            plan.skipped,
        )
    };
    for (k, d) in [1, 2, 4, 8].into_iter().enumerate() {
        let blurred = [1_016_832, 712_960, 614_656, 590_080][k];
        let lowered = u32::from(k > 0);
        assert_eq!(
            run(24.0, true, blurred),
            (
                Some(Some([4, 8, 8, 8][k])),
                vec![d],
                blurred,
                k as u32 + lowered,
                0
            )
        );
        let sharp = [786_432, 655_360, 557_056, 532_480][k];
        assert_eq!(
            run(0.0, true, sharp),
            (Some(None), vec![d], sharp, k as u32, 0)
        );
        let solid = [524_288, 393_216, 294_912, 270_336][k];
        assert_eq!(run(24.0, false, solid), (None, vec![d], solid, k as u32, 1));
    }
    // Hàng cuối của `table:hk_ladder`.
    assert_eq!(
        run(24.0, true, 800_000),
        (Some(Some(8)), vec![2], 712_960, 2, 0)
    );
    // Backdrop lùi trước, nội dung còn đủ hai bước ở nấc đầy đủ.
    assert_eq!(run(24.0, true, 590_079), (None, vec![1], 524_288, 0, 1));
}

// ---------------------------------------------------------------- so với mô hình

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

    fn chance(&mut self, percent: i64) -> bool {
        self.range(0, 100) < percent
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.range(0, items.len() as i64) as usize]
    }

    /// Hiệu ứng nội dung; tham số bội 1/8 nên phép nhân scale chính xác ở cả hai phía.
    fn effects(&mut self) -> Vec<Effect> {
        (0..self.range(0, 4))
            .map(|_| {
                let sigma = self.pick(&[0.0, 0.125, 1.0, 4.0, 8.125, 20.0, 33.0]);
                if self.chance(50) {
                    return Blur::new(sigma).into();
                }
                let eighth = |v: i64| v as f32 / 8.0;
                let offset =
                    Point::new(eighth(self.range(-200, 201)), eighth(self.range(-200, 201)));
                let alpha = self.pick(&[0.0, 0.5, 1.0]);
                DropShadow::new(offset, sigma, Color::new(0.0, 0.0, 0.0, alpha)).into()
            })
            .collect()
    }
}

/// Bản đầu vào của mô hình; màu chỉ cần alpha.
fn model_chain(effects: &[Effect], scale: f32) -> Vec<blur_ref::StepPx> {
    let effects: Vec<blur_ref::EffectDp> = effects
        .iter()
        .map(|e| match *e {
            Effect::Blur(b) => blur_ref::EffectDp::Blur { sigma: b.sigma },
            Effect::DropShadow(s) => blur_ref::EffectDp::DropShadow {
                offset: [s.offset.x, s.offset.y],
                sigma: s.sigma,
                color: [0.0, 0.0, 0.0, f64::from(s.color.a)],
            },
        })
        .collect();
    blur_ref::effective_chain(&effects, scale)
}

fn assert_same(got: &BackdropOutcome, want: &backdrop_ref::Plan, what: &str) {
    match (got, &want.running) {
        (BackdropOutcome::Plan(p), Some((backdrop, content))) => {
            let divisor = p.backdrop.map(|b| b.divisor.unwrap_or(0));
            let divisors = p.content.as_ref().map_or(&[][..], |c| &c.divisors);
            assert_eq!((divisor, divisors), (*backdrop, &content[..]), "{what}");
            assert_eq!(
                (p.demand.gpu, p.demand.instance),
                (want.demand.gpu, want.demand.instance),
                "{what}"
            );
            assert_eq!(
                (p.passes, p.degraded, p.skipped),
                (want.effect_passes, want.degraded, want.skipped),
                "{what}"
            );
        }
        (BackdropOutcome::LayerFallback { skipped, .. }, None) => {
            assert_eq!(*skipped, want.skipped, "{what}");
        }
        _ => panic!("{what}: {got:?} khác {want:?}"),
    }
}

/// A.3: thang thủ tục khớp thang liệt kê trên 20.000 ca, nhu cầu hai phần và giới hạn cạnh nhỏ.
#[test]
fn backdrop_ladder_matches_enumeration() {
    let mut rng = Rng(20_261_224);
    let (mut run, mut lowered, mut solid, mut whole) = (0, 0, 0, 0);
    for n in 0..20_000 {
        let (x, y) = (rng.range(0, 200), rng.range(0, 200));
        let shape = px(x, y, x + rng.range(1, 300), y + rng.range(1, 300));
        let sigma = rng.pick(&[0.0_f32, 0.2, 0.25, 4.0, 8.5, 24.0, 40.0, 100.0, 256.0]);
        let capture = rng.chance(90);
        let shown = rng.chance(90);
        let effects = rng.effects();
        let steps = effective_chain(&effects, 1.0).steps;
        let model_steps = model_chain(&effects, 1.0);
        let t = px(-8, 16, 8 * rng.range(1, 48), 16 + 8 * rng.range(1, 48));
        let has_content = !shown || rng.chance(70);
        let max_dimension = rng.pick(&[8192_u32, 400, 200]);
        let (gpu, slots) = (rng.range(0, 1_600_000) as u64, rng.range(0, 24) as u64);
        let input = BackdropInput {
            shape: shown.then_some(shape),
            sigma_px: sigma,
            capture,
            content: has_content.then_some((t, &steps[..])),
        };
        let limits = EffectLimits {
            max_dimension,
            ..LIMITS
        };
        let got = plan_backdrop_layer(&input, limits, |d| {
            d.gpu <= gpu && d.instance <= slots * STRIDE
        });
        let want = backdrop_ref::plan(
            shown.then_some(irect(shape)).as_ref(),
            f64::from(sigma),
            capture,
            has_content
                .then_some(irect(t))
                .as_ref()
                .map(|t| (t, &model_steps[..])),
            backdrop_ref::Limits {
                max_dim: i64::from(max_dimension),
                stride: STRIDE,
            },
            |d| d.gpu <= gpu && d.instance <= slots * STRIDE,
        );
        assert_same(&got, &want, &format!("ca {n}: {input:?}"));
        match got {
            BackdropOutcome::Plan(p) => {
                run += u32::from(p.backdrop.is_some());
                solid += u32::from(p.backdrop.is_none());
                lowered += u32::from(p.degraded > 0);
            }
            BackdropOutcome::LayerFallback { .. } => whole += 1,
        }
    }
    println!("MEASURED H-K chạy {run}, hạ {lowered}, lùi đặc {solid}, lùi cả lớp {whole}");
    assert!(run > 0 && lowered > 0 && solid > 0 && whole > 0);
}

/// Một lớp đã quyết trong khung ngẫu nhiên: thứ mà lớp con cần.
struct Open {
    /// `K ∩ S ∩ D` của lớp, tính ở mỗi phía.
    inner: (Option<PixelBox>, Option<IRect>),
    /// Có target để lớp con đọc.
    readable: bool,
}

/// 6.4 phần `bk3`: 10.000 khung, 1–12 lớp backdrop lồng tới 3 tầng, so từng trường với mô hình 6.2 (d).
#[test]
fn backdrop_plan_matches_model() {
    let mut rng = Rng(2_026_122_401);
    let dst = px(0, 0, 256, 256);
    let mut totals = [0_u64; 5];
    for frame in 0..10_000 {
        let scale = rng.pick(&[1.0_f32, 1.25, 1.5, 2.0, 3.0]);
        let has_r = rng.chance(85);
        let available = rng.range(0, 1_500_000) as u64;
        let mut rank = BackdropRank::default();
        let mut eligible = Vec::new();
        let mut stack: Vec<Open> = Vec::new();
        let mut backdrops = 0;
        for layer in 0..rng.range(1, 13) {
            let what = format!("khung {frame}, lớp {layer}");
            while !stack.is_empty() && rng.chance(20) {
                stack.pop();
            }
            // Hình có cạnh lẻ pixel.
            let eighth = |rng: &mut Rng, lo, hi| rng.range(lo, hi) as f32 / 8.0;
            let (x, y) = (eighth(&mut rng, -200, 900), eighth(&mut rng, -200, 900));
            let (w, h) = (eighth(&mut rng, 1, 1600), eighth(&mut rng, 1, 1600));
            let rect = Rect::new(Point::new(x, y), Size::new(w, h));
            let shape = LayerShape::rounded_rect(rect, 4.0).expect("hình");
            let shape = layer_shape_box(Some(&shape), scale);
            let s = f64::from(scale);
            let [x, y, w, h] = [x, y, w, h].map(f64::from);
            let model_shape = IRect::new(
                (x * s).floor() as i64,
                (y * s).floor() as i64,
                ((x + w) * s).ceil() as i64,
                ((y + h) * s).ceil() as i64,
            );
            let (clip, model_clip) = stack
                .last()
                .map_or((Some(dst), Some(irect(dst))), |p| p.inner);
            let shown = composite_box(shape, clip, Some(dst));
            let model_shown =
                model_clip.and_then(|k| backdrop_ref::composite_box(&model_shape, &k, &irect(dst)));
            assert_eq!(shown.map(irect), model_shown, "{what}");

            let zero = rng.chance(5);
            let root = stack.last().map_or(has_r, |_| true);
            let ok = !zero && model_shown.is_some() && root;
            eligible.push(ok);
            let admission = rank.enter(!zero && shown.is_some() && root);
            let tried = backdrop_ref::ranks(&eligible)[eligible.len() - 1];
            assert_eq!(admission == Admission::Ranked, tried, "{what}");
            assert_eq!(admission == Admission::Ineligible, !ok, "{what}");
            let capture = tried && stack.last().is_none_or(|p| p.readable);

            let effects = rng.effects();
            let chain = effective_chain(&effects, scale);
            let model_steps = model_chain(&effects, scale);
            let content = rng.chance(75).then(|| {
                let (x, y) = (rng.range(-50, 200), rng.range(-50, 200));
                px(x, y, x + rng.range(1, 300), y + rng.range(1, 300))
            });
            let facts = LayerFacts {
                bounds: ContentBounds {
                    proven: content,
                    ..ContentBounds::default()
                },
                // Mực phủ đúng biên: một lần dựng.
                ink: Ink::Built(content),
                opacity: if zero {
                    OpacityClass::Zero
                } else {
                    rng.pick(&[OpacityClass::Partial, OpacityClass::One])
                },
                shape,
                clip,
                target: Some(dst),
                pre_ok: true,
                fin_ok: true,
                rebuilt: None,
                effects: (!chain.steps.is_empty()).then_some(chain.insets),
            };
            let anchor = (model_shape.x0, model_shape.y0);

            // `V` của mô hình: nội dung trong hình và trong clip nới theo lề đảo; `T` theo công thức của `blur_ref`.
            let ins = blur_ref::chain_insets(&model_steps);
            let v = content.zip(model_clip).and_then(|(c, k)| {
                let kd = k.intersect(&irect(dst))?;
                let reach = IRect::new(
                    kd.x0 - ins[2],
                    kd.y0 - ins[3],
                    kd.x1 + ins[0],
                    kd.y1 + ins[1],
                );
                let v = irect(c).intersect(&model_shape)?.intersect(&reach)?;
                if model_steps.is_empty() {
                    Some(v)
                } else {
                    blur_ref::target(v, kd, ins, [anchor.0, anchor.1])
                }
            });

            let step = decide_backdrop(&facts);
            let target = match step {
                BackdropStep::Cull => {
                    assert!(zero || (model_shown.is_none() && v.is_none()), "{what}");
                    totals[0] += 1;
                    continue;
                }
                BackdropStep::Slab => {
                    assert!(!zero && model_shown.is_some() && v.is_none(), "{what}");
                    None
                }
                BackdropStep::Content(Step::Acquire { rect }) => {
                    let kd = clip.and_then(|k| k.intersect(dst)).expect("KD");
                    let t = if chain.steps.is_empty() {
                        Some(rect)
                    } else {
                        effect_target(rect, kd, chain.insets, anchor)
                    };
                    assert!(!zero && t.is_some(), "{what}");
                    assert_eq!(t.map(irect), v, "{what}");
                    t
                }
                other @ BackdropStep::Content(_) => panic!("{what}: {other:?}"),
            };

            let sigma_dp = rng.range(0, 513) as f32 / 8.0;
            let sigma = blur_plan::sigma_px(sigma_dp, scale);
            let input = BackdropInput {
                shape: shown,
                sigma_px: sigma,
                capture,
                content: target.map(|t| (t, &chain.steps[..])),
            };
            let got = plan_backdrop_layer(&input, LIMITS, |d| d.gpu <= available);
            let want = backdrop_ref::plan(
                model_shown.as_ref(),
                f64::from((sigma_dp * scale).min(blur_ref::MAX_BLUR_SIGMA_PX)),
                capture,
                v.as_ref().map(|t| (t, &model_steps[..])),
                backdrop_ref::Limits {
                    max_dim: 8192,
                    stride: STRIDE,
                },
                |d| d.gpu <= available,
            );
            assert_same(&got, &want, &what);
            let (runs, readable) = match &got {
                BackdropOutcome::Plan(p) => (p.backdrop.is_some(), p.content.is_some()),
                BackdropOutcome::LayerFallback { .. } => (false, false),
            };
            backdrops += u32::from(runs);
            totals[1] += u64::from(runs);
            totals[2] += u64::from(admission == Admission::OverRank);
            totals[3] += u64::from(target.is_some());
            totals[4] += u64::from(stack.len() == 2);
            // Lớp có nội dung mới có lớp con; lồng tối đa 3 tầng.
            if target.is_some() && stack.len() < 2 {
                stack.push(Open {
                    inner: (shown, model_shown),
                    readable,
                });
            }
        }
        assert!(backdrops <= MAX_BACKDROPS, "khung {frame}");
    }
    println!("MEASURED khung ngẫu nhiên: cull, chạy, quá hạng, có nội dung, tầng 3 = {totals:?}");
    assert!(totals.iter().all(|n| *n > 0), "{totals:?}");
}

/// Hàm đọc gốc khớp mô hình trên lưới điểm quanh các hộp ngẫu nhiên.
#[test]
fn backdrop_read_rule_matches_model() {
    let mut rng = Rng(7);
    for _ in 0..500 {
        let (x, y) = (rng.range(-10, 10), rng.range(-10, 10));
        let region = px(x, y, x + rng.range(1, 20), y + rng.range(1, 20));
        let (x, y) = (rng.range(-10, 15), rng.range(-10, 15));
        let target = px(x, y, x + rng.range(1, 20), y + rng.range(1, 20));
        let rule = ReadRule { target, region };
        for qy in -20..40 {
            for qx in -20..40 {
                assert_eq!(
                    rule.texel((qx, qy)).map(|(x, y)| [x, y]),
                    backdrop_ref::read_rule([qx, qy], &irect(region), &irect(target)),
                    "{rule:?} ({qx}, {qy})"
                );
            }
        }
    }
}
