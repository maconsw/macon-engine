//! `DropShadow` của lớp không hình trên GPU (WP-BLUR bl6, `changes/WP-BLUR.md` 3.4–3.7, 5): khoảng 8 bit (G-B2) của bóng sắc,
//! bóng mờ ở mọi bậc và chuỗi tới bốn bước, bộ đếm, byte, lùi. Oracle là `graphics::blur_ref` như ở module cha: cả `T`, số
//! pass và byte target cũng tính bằng mô hình, không bằng mã `gpu/`.

use super::*;
use crate::graphics::blur_ref::{EffectDp, IRect};

/// Nội dung của các cảnh màu: khác cả màu bóng lẫn màu nền, nên lẫn vai là thấy.
const FILL: [u8; 3] = [40, 80, 200];
/// Offset của cổng (px): lẻ ở cả hai trục, khác dấu.
const OFFSET: [f32; 2] = [5.5, -3.25];
/// Cạnh đích của cổng, px.
const SIDE: u32 = 96;

/// Bóng đổ, tham số bằng px ở scale 1.
fn shadow(offset: [f32; 2], sigma: f32, c: Color) -> Effect {
    DropShadow::new(Point::new(offset[0], offset[1]), sigma, c).into()
}

fn blur(sigma: f32) -> Effect {
    Blur::new(sigma).into()
}

fn translucent(c: [u8; 3], a: f32) -> Color {
    Color { a, ..color(c) }
}

fn with_effects(content: DisplayList, effects: Vec<Effect>) -> LayerPrimitive {
    layer(content, 1.0)
        .with_effects(effects)
        .expect("chuỗi hợp lệ")
}

/// Màu tuyến tính premultiplied của `c`.
fn linear(c: Color) -> lr::Lin {
    let a = f64::from(c.a);
    [c.r, c.g, c.b]
        .map(|v| lr::decode(f64::from(v)) * a)
        .into_iter()
        .chain([a])
        .collect::<Vec<_>>()
        .try_into()
        .expect("bốn kênh")
}

/// `E*` của mô hình và bậc `d_σ` của từng bước.
fn model_chain(effects: &[Effect], scale: f32) -> Vec<(StepPx, u32)> {
    let dp: Vec<EffectDp> = effects
        .iter()
        .map(|e| match *e {
            Effect::Blur(b) => EffectDp::Blur { sigma: b.sigma },
            Effect::DropShadow(s) => EffectDp::DropShadow {
                offset: [s.offset.x, s.offset.y],
                sigma: s.sigma,
                color: linear(s.color),
            },
        })
        .collect();
    br::effective_chain(&dp, scale)
        .into_iter()
        .map(|s| (s, s.full_level()))
        .collect()
}

/// Khoảng của ảnh nội dung mà pass đầu đọc được: hình `r` màu `c` (có thể nửa trong suốt), ghi rồi đọc theo [`MODEL`].
fn stored_content(w: usize, h: usize, r: [usize; 4], c: lr::Lin) -> Bounds {
    let codes: [(u8, u8); 4] = std::array::from_fn(|i| {
        let v = if i == 3 { c[3] } else { lr::encode(c[i]) };
        lr::round_options(255.0 * v, br::STORE_EPS)
    });
    let image = |upper: bool| {
        let code = codes.map(|(lo, hi)| if upper { hi } else { lo });
        br::rect_image(w, h, r, br::read_color(code, upper, br::LOAD_EPS))
    };
    Bounds {
        lo: image(false),
        hi: image(true),
    }
}

/// Đỉnh byte target tạm của lớp có `chain`, liệt kê theo bảng P-B (3.5): mỗi target sống từ pass đầu tới pass cuối dùng nó,
/// kể cả pass nội dung ghi `C` và pass của cha đọc ảnh cuối.
fn peak_bytes(w: u64, h: u64, chain: &[(StepPx, u32)]) -> u64 {
    // (tên, bậc): `C`, `X`, `Z`, hai ảnh `L` của mỗi bậc.
    type Target = (char, u32);
    let (mut cur, mut oth): (Target, Target) = (('c', 1), ('x', 1));
    let mut passes: Vec<Vec<Target>> = vec![vec![cur]];
    for &(step, d) in chain {
        let (l1, l2) = (('1', d), ('2', d));
        let shade = match step {
            StepPx::Blur { .. } if d == 1 => {
                passes.extend([vec![cur, oth], vec![oth, cur]]);
                None
            }
            StepPx::DropShadow { .. } if step.is_sharp() => Some(cur),
            StepPx::DropShadow { .. } if d == 1 => {
                passes.extend([vec![cur, oth], vec![oth, ('z', 1)]]);
                Some(('z', 1))
            }
            _ => {
                passes.extend([vec![cur, l1], vec![l1, l2], vec![l2, l1]]);
                if let StepPx::Blur { .. } = step {
                    passes.push(vec![l1, cur]);
                    None
                } else {
                    Some(l1)
                }
            }
        };
        if let Some(shade) = shade {
            passes.push(vec![cur, shade, oth]);
            (cur, oth) = (oth, cur);
        }
    }
    passes.push(vec![cur]);
    let mut all: Vec<Target> = passes.concat();
    all.sort_unstable();
    all.dedup();
    let live = |at: usize| {
        let alive = |t: &&Target| {
            passes[..=at].iter().any(|p| p.contains(t))
                && passes[at..].iter().any(|p| p.contains(t))
        };
        let size = |t: &Target| (w / u64::from(t.1)) * (h / u64::from(t.1)) * br::BYTES_PER_TEXEL;
        all.iter().filter(alive).map(size).sum::<u64>()
    };
    (0..passes.len()).map(live).max().unwrap_or(0)
}

/// Ảnh lý tưởng (6.2 (a)) của hình `[x0, y0, x1, y1]` màu `fill` có một bóng `step`. Bóng mờ tính bằng tích ngoài của hai
/// chập 1D (cảnh tách được), vì `br::ideal` 2D từ chối σ lớn.
fn ideal_shadow(w: usize, h: usize, r: [usize; 4], fill: lr::Lin, step: StepPx) -> br::Rgba {
    let content = br::rect_image(w, h, r, fill);
    let StepPx::DropShadow {
        offset,
        sigma,
        color,
    } = step
    else {
        panic!("chỉ cho bóng đổ");
    };
    if step.is_sharp() {
        return br::ideal(&content, None, &[step]).expect("lý tưởng");
    }
    let axis = |n: usize, from: usize, to: usize, off: f64| {
        let line: Vec<f64> = (0..n)
            .map(|i| if (from..to).contains(&i) { 1.0 } else { 0.0 })
            .collect();
        br::ideal_shift_line(&line, sigma, off)
    };
    let (ax, ay) = (
        axis(w, r[0], r[2], offset[0]),
        axis(h, r[1], r[3], offset[1]),
    );
    std::array::from_fn(|c| {
        let v = (0..w * h)
            .map(|i| {
                let shade = fill[3] * ax[i % w] * ay[i / w];
                (content[c].v[i] + (1.0 - content[3].v[i]) * color[c] * shade).min(1.0)
            })
            .collect();
        br::Plane::new(w, h, v)
    })
}

/// Một cảnh của cổng: hình `r` (px, mép nguyên) màu `fill` trong lớp có `effects` (px), trên nền `bg` mã 0 hoặc 255.
struct Scene {
    r: [u32; 4],
    fill: Color,
    bg: [u8; 3],
    effects: Vec<Effect>,
}

impl Scene {
    /// σ dp kẹp ở 64: cảnh có σ px lớn hơn vẽ ở scale 2.
    fn scale(&self) -> f32 {
        let wide = |e: &Effect| match e {
            Effect::Blur(b) => b.sigma > 64.0,
            Effect::DropShadow(s) => s.sigma > 64.0,
        };
        // Hàm dựng đã kẹp σ, nên σ lớn chỉ tới đây bằng gán thẳng trường.
        if self.effects.iter().any(wide) {
            2.0
        } else {
            1.0
        }
    }

    fn effects_dp(&self, scale: f32) -> Vec<Effect> {
        let dp = |e: &Effect| match *e {
            Effect::Blur(b) => blur(b.sigma / scale),
            Effect::DropShadow(s) => shadow(
                [s.offset.x / scale, s.offset.y / scale],
                s.sigma / scale,
                s.color,
            ),
        };
        self.effects.iter().map(dp).collect()
    }

    /// G-B2: mọi pixel-kênh của đích nằm trong khoảng; `T`, số pass, đỉnh byte bằng mô hình. In ĐO-B3 cho cảnh một bóng.
    fn check(&self, rig: &mut Rig, what: &str) -> Image {
        let scale = self.scale();
        let effects = self.effects_dp(scale);
        let chain = model_chain(&effects, scale);
        let what = format!("{what}: {:?} trên {:?}, {chain:?}", self.fill, self.bg);
        let [x0, y0, x1, y1] = self.r.map(|v| v as f32 / scale);
        let content = list_of(&[solid(rect(x0, y0, x1, y1), self.fill)]);
        let side = SIDE as f32 / scale;
        let list = scene([with_effects(content, effects)]);
        let (image, work) = rig.draw(&list, (side, side), scale, color(self.bg));

        let passes = br::plan_passes(&chain);
        let counts = rig.r.gpu.layer_counts;
        assert_eq!((counts.layers, counts.fallbacks), (1, 0), "{what}");
        assert_eq!(counts.effect_passes, passes, "{what}: effect_passes");
        assert_eq!(work.passes, 2 + passes, "{what}: passes");
        assert_eq!(
            (work.effects_degraded, work.effects_skipped),
            (0, 0),
            "{what}"
        );

        let r = self.r.map(i64::from);
        let steps: Vec<StepPx> = chain.iter().map(|(s, _)| *s).collect();
        let want = br::target(
            IRect::new(r[0], r[1], r[2], r[3]),
            IRect::new(0, 0, i64::from(SIDE), i64::from(SIDE)),
            br::chain_insets(&steps),
            [r[0], r[1]],
        )
        .expect("T của mô hình");
        let t = only_record(&what).target.expect("T");
        assert_eq!(
            [t.x0, t.y0, t.x1, t.y1],
            [want.x0, want.y0, want.x1, want.y1],
            "{what}: T"
        );
        let (w, h) = (want.width() as usize, want.height() as usize);
        assert_eq!(
            work.transient_peak_bytes,
            peak_bytes(w as u64, h as u64, &chain),
            "{what}: đỉnh byte"
        );

        let at = [r[0] - t.x0, r[1] - t.y0, r[2] - t.x0, r[3] - t.y0].map(|v| v as usize);
        let fill = linear(self.fill);
        let run = br::run(&stored_content(w, h, at, fill), None, &chain, MODEL).expect("mô hình");
        assert_eq!(run.passes, passes, "{what}: mô hình");
        let bg = opaque(self.bg);
        let model = br::composite(bg, &run.image, 1.0, MODEL).expect("ghép");
        let ideal = match steps[..] {
            [step @ StepPx::DropShadow { .. }] => {
                let image = Bounds::exact(ideal_shadow(w, h, at, fill, step));
                Some(br::composite(bg, &image, 1.0, Store::Exact).expect("ghép"))
            }
            _ => None,
        };
        let (mut bad, mut diffs, mut width) = (Vec::new(), Vec::new(), 0);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let got = image.pixel(x, y);
                // Chỉ số trong `T`; ngoài `T` là nền.
                let i = contains(t, x, y)
                    .then(|| (i64::from(y) - t.y0) as usize * w + (i64::from(x) - t.x0) as usize);
                let (lo, hi) = i.map_or((bg, bg), |i| (model.lo[i], model.hi[i]));
                width = (0..4).map(|c| hi[c] - lo[c]).max().unwrap_or(0).max(width);
                if (0..4).any(|c| got[c] < lo[c] || got[c] > hi[c]) {
                    bad.push((x, y, got, lo, hi));
                }
                if let (Some(ideal), Some(i)) = (&ideal, i) {
                    diffs.extend((0..3).map(|c| got[c].abs_diff(ideal.lo[i][c])));
                }
            }
        }
        diffs.sort_unstable();
        let report = if diffs.is_empty() {
            "không đo (chuỗi nhiều bước)".to_owned()
        } else {
            let count = diffs.len() as f64;
            let sum: f64 = diffs.iter().map(|d| f64::from(*d)).sum();
            format!(
                "max {}, trung bình {:.4}, p99 {}, trên 3 mã {:.3} %",
                diffs[diffs.len() - 1],
                sum / count,
                diffs[(diffs.len() - 1) * 99 / 100],
                100.0 * diffs.iter().filter(|d| **d > 3).count() as f64 / count
            )
        };
        println!(
            "MEASURED shadow gpu {what}: T {w} x {h}, khoảng rộng nhất {width}, lệch lý tưởng: {report}"
        );
        assert!(
            bad.is_empty(),
            "{what}: {} pixel ngoài khoảng (G-B2), đầu: {:?}",
            bad.len(),
            &bad[..bad.len().min(4)]
        );
        image
    }
}

/// Bóng px với σ có thể trên 64: gán thẳng trường, [`Scene`] chia lại theo scale.
fn wide_shadow(offset: [f32; 2], sigma: f32, c: Color) -> Effect {
    let mut s = DropShadow::new(Point::new(offset[0], offset[1]), 0.0, c);
    s.sigma = sigma;
    s.into()
}

/// Cặp (màu bóng, màu nền), mọi σ của cổng và bóng sắc.
fn check_pair((shade, bg): ([u8; 3], [u8; 3])) {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for sigma in [0.0].into_iter().chain(SIGMAS) {
        let scene = Scene {
            r: [24, 32, 64, 72],
            fill: color(FILL),
            bg,
            effects: vec![wide_shadow(OFFSET, sigma, color(shade))],
        };
        scene.check(&mut rig, "một bóng");
    }
}

#[test]
fn dropshadow_gpu_in_interval_red_on_white() {
    check_pair(RED_WHITE);
}

#[test]
fn dropshadow_gpu_in_interval_black_on_white() {
    check_pair(BLACK_WHITE);
}

#[test]
fn dropshadow_gpu_in_interval_white_on_black() {
    check_pair(WHITE_BLACK);
}

/// Cạnh phải và dưới lệch lưới hạ mẫu: trung bình hộp khác mẫu điểm (PB-3).
#[test]
fn dropshadow_gpu_in_interval_odd_edges() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for sigma in [12.0, 24.0, 48.0] {
        for (shade, bg) in [BLACK_WHITE, WHITE_BLACK] {
            let scene = Scene {
                r: [24, 32, 61, 61],
                fill: color(FILL),
                bg,
                effects: vec![shadow(OFFSET, sigma, color(shade))],
            };
            scene.check(&mut rig, "cạnh lẻ");
        }
    }
}

/// Bóng thấy được dưới nội dung nửa trong suốt, giảm theo `1 − a_Cm` (PB-20), và đậm theo alpha của nội dung.
#[test]
fn dropshadow_gpu_in_interval_translucent_content() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for sigma in [0.0, 4.0, 12.0] {
        for (shade, bg) in [RED_WHITE, WHITE_BLACK] {
            let scene = Scene {
                r: [24, 32, 64, 72],
                fill: translucent(FILL, 0.4),
                bg,
                effects: vec![shadow(OFFSET, sigma, translucent(shade, 0.7))],
            };
            scene.check(&mut rig, "nội dung nửa trong suốt");
        }
    }
}

/// `image` tại `(x, y)` là xám `linear` (tuyến tính) sai tối đa 1 mã: alpha của ảnh bóng lưu 8 bit rồi mới ghép.
fn assert_gray(image: &Image, (x, y): (u32, u32), linear: f64, what: &str) {
    let want = lr::round_exact(255.0 * lr::encode(linear));
    let got = image.pixel(x, y);
    assert!(
        got[..3].iter().all(|c| c.abs_diff(want) <= 1),
        "{what} ({x}, {y}): {got:?}, tính tay {want}"
    );
}

/// PB-21: phần lẻ của offset không bị làm tròn. Bóng sắc đen của hình `[16, 48)²` trên nền trắng, offset (1/4, 3/4): cột
/// `x = 48` nhận `Ã = 1/4`, hàng `y = 48` nhận `3/4` (tính tay).
#[test]
fn dropshadow_fractional_offset() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let mut at = |offset: [f32; 2]| {
        let scene = Scene {
            r: [16, 16, 48, 48],
            fill: color(FILL),
            bg: [255; 3],
            effects: vec![shadow(offset, 0.0, Color::BLACK)],
        };
        scene.check(&mut rig, "offset lẻ")
    };
    let image = at([0.25, 0.75]);
    assert_gray(&image, (48, 30), 0.75, "cạnh phải");
    assert_gray(&image, (30, 48), 0.25, "cạnh dưới");
    assert_gray(&image, (48, 48), 1.0 - 0.25 * 0.75, "góc");
    assert_gray(&image, (49, 30), 1.0, "ngoài bóng");
    let image = at([-0.5, 0.0]);
    assert_gray(&image, (15, 30), 0.5, "offset âm");
    assert_gray(&image, (48, 30), 1.0, "offset âm, phía kia");
}

/// PB-19: màu bóng nhân alpha. Bóng sắc đỏ alpha 0,5 dịch hẳn khỏi nội dung, tính tay trên nền trắng và đen.
#[test]
fn dropshadow_color_alpha_premultiplied() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for bg in [[255; 3], [0; 3]] {
        let scene = Scene {
            r: [8, 8, 32, 32],
            fill: color(FILL),
            bg,
            effects: vec![shadow([40.0, 40.0], 0.0, translucent(RED_WHITE.0, 0.5))],
        };
        let image = scene.check(&mut rig, "alpha màu bóng");
        let got = image.pixel(60, 60);
        for c in 0..3 {
            let tone = lr::decode(f64::from(RED_WHITE.0[c]) / 255.0);
            let under = lr::decode(f64::from(bg[c]) / 255.0);
            let want = lr::round_exact(255.0 * lr::encode(0.5 * tone + 0.5 * under));
            assert!(
                got[c].abs_diff(want) <= 1,
                "nền {bg:?} kênh {c}: {got:?}, tính tay {want}"
            );
        }
    }
}

/// X14 (c), vế ảnh: cùng hai bước, thứ tự khác cho cùng `T` và số pass nhưng ảnh khác; mỗi thứ tự đúng ảnh của nó.
#[test]
fn effect_chain_order_changes_image() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let steps = [blur(4.0), shadow([12.0, 9.0], 0.0, color(RED_WHITE.0))];
    let mut draw = |effects: Vec<Effect>| {
        let scene = Scene {
            r: [24, 24, 56, 56],
            fill: color(FILL),
            bg: [255; 3],
            effects,
        };
        let image = scene.check(&mut rig, "thứ tự");
        (image, only_record("thứ tự").target, rig.r.gpu.layer_counts)
    };
    let (blur_first, t0, counts0) = draw(steps.to_vec());
    let (shadow_first, t1, counts1) = draw(vec![steps[1], steps[0]]);
    assert_eq!(t0, t1, "lề không phụ thuộc thứ tự");
    assert_eq!(counts0.effect_passes, counts1.effect_passes);
    assert!(blur_first.rgba != shadow_first.rgba, "thứ tự không đổi ảnh");
}

/// Chuỗi dài nhất (`MAX_EFFECTS_PER_LAYER`): bóng xen mờ, và bốn bóng (hai ảnh đổi vai bốn lần).
#[test]
fn chain_four_steps_in_interval() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let red = translucent(RED_WHITE.0, 0.6);
    for bg in [[255; 3], [0; 3]] {
        for (effects, passes) in [
            (
                vec![
                    blur(2.0),
                    shadow([3.0, 4.0], 5.0, Color::BLACK),
                    blur(12.0),
                    shadow([-6.5, 0.0], 0.0, red),
                ],
                2 + 3 + 4 + 1,
            ),
            (
                vec![
                    shadow([9.0, 0.0], 0.0, red),
                    shadow([0.0, 7.5], 3.0, Color::WHITE),
                    shadow([-5.25, -4.0], 12.0, Color::BLACK),
                    shadow([2.0, 2.0], 0.0, color(FILL)),
                ],
                1 + 3 + 4 + 1,
            ),
            // Số bóng lẻ sau một bước mờ: ảnh cuối ở `X`.
            (vec![shadow([6.0, 5.0], 3.0, red), blur(3.0)], 3 + 2),
        ] {
            let scene = Scene {
                r: [28, 28, 60, 60],
                fill: color(FILL),
                bg,
                effects,
            };
            scene.check(&mut rig, "chuỗi");
            assert_eq!(rig.r.gpu.layer_counts.effect_passes, passes);
        }
    }
}

/// Q-B8: bóng có alpha màu `<= 0` không phải một bước (lớp làm phẳng, không pass); σ dưới ngưỡng thì vẫn là bóng sắc.
#[test]
fn dropshadow_identity_only_when_invisible() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let (size, bg) = ((64.0, 64.0), color([255; 3]));
    let content = || list_of(&[solid(rect(16.0, 16.0, 40.0, 40.0), color(FILL))]);
    let (plain, _) = rig.draw(&content(), size, 1.0, bg);
    let mut draw = |sigma: f32, a: f32| {
        let mut s = DropShadow::new(Point::new(6.0, 6.0), sigma, Color::BLACK);
        s.color.a = a;
        let layer = with_effects(content(), vec![s.into()]);
        let (image, _) = rig.draw(&scene([layer]), size, 1.0, bg);
        let counts = rig.r.gpu.layer_counts;
        (image, counts.flattened, counts.effect_passes)
    };
    for a in [0.0, -0.0, -0.5] {
        let (image, flattened, passes) = draw(4.0, a);
        assert_eq!((flattened, passes), (1, 0), "alpha {a}");
        same(&image, &plain, "bóng vô hình");
    }
    let (sharp, _, passes) = draw(0.2499, 1.0);
    assert_eq!(passes, 1, "bóng sắc");
    assert!(sharp.rgba != plain.rgba);
}

/// Bốn ô, mỗi ô một lớp có chuỗi khác nhau trong clip riêng.
fn shadow_cells(only: Option<usize>) -> DisplayList {
    let mut list = DisplayList::new();
    for (i, effects) in [
        vec![shadow([4.0, 3.0], 0.0, color(RED_WHITE.0))],
        vec![shadow([-3.5, 2.0], 3.0, Color::WHITE)],
        vec![
            shadow([5.0, 5.0], 12.0, Color::WHITE),
            shadow([-4.0, 0.0], 0.0, color(FILL)),
        ],
        vec![blur(3.0), shadow([2.0, 6.0], 2.0, color(RED_WHITE.0))],
    ]
    .into_iter()
    .enumerate()
    {
        if only.is_none_or(|k| k == i) {
            let x = i as f32 * 48.0;
            let content = list_of(&[solid(rect(x + 11.0, 9.0, x + 34.0, 33.0), color(FILL))]);
            let layer = with_effects(content, effects);
            list.push_clip(clipped(rect(x, 0.0, x + 48.0, 48.0), scene([layer])));
        }
    }
    list
}

/// Nhiều lớp có bóng trong một khung: mỗi lớp ghép đúng ảnh cuối của nó (`C` hay `X`), như khi vẽ một mình.
#[test]
fn shadow_layers_share_a_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let (size, bg) = ((192.0, 48.0), color([0; 3]));
    let (all, _) = rig.draw(&shadow_cells(None), size, 1.0, bg);
    assert_eq!(
        rig.r.gpu.layer_counts.effect_passes,
        1 + 3 + (4 + 1) + (2 + 3)
    );
    for i in 0..4u32 {
        let (one, _) = rig.draw(&shadow_cells(Some(i as usize)), size, 1.0, bg);
        for y in 0..48 {
            for x in 48 * i..48 * (i + 1) {
                assert_eq!(all.pixel(x, y), one.pixel(x, y), "ô {i} ({x}, {y})");
            }
        }
    }
}

/// Thang H-B với bóng (3.6): thiếu cho `d = 1` thì hạ một nấc, chỉ đủ target nội dung thì bỏ bóng và ảnh như lớp không bóng.
#[test]
fn shadow_ladder_follows_the_budget() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let (size, px) = ((96.0, 96.0), (96, 96));
    let bg = color([255; 3]);
    let content = || list_of(&[solid(rect(24.0, 24.0, 72.0, 72.0), color(FILL))]);
    let (plain, _) = rig.draw(&content(), size, 1.0, bg);
    let list = scene([with_effects(
        content(),
        vec![shadow([6.0, 6.0], 4.0, Color::BLACK)],
    )]);
    let (full, _) = rig.draw(&list, size, 1.0, bg);
    let t = bytes(only_record("đủ").target.expect("T"));
    let over = rig.r.resource_stats().diagnostics.over_budget;
    // C + X + Z = 3t ở `d = 1`; C + X + cặp cỡ T/2 = 2,5t ở `d = 2`; C một mình = t.
    for (extra, degraded, skipped, passes) in [(t * 5 / 2 + 8192, 1, 0, 4), (t + 1024, 0, 1, 0)] {
        let budget = rig.base_bytes(px) + extra;
        rig.r.set_budget(ResourceBudget::new(budget, u64::MAX));
        let (image, work) = rig.draw(&list, size, 1.0, bg);
        let counts = rig.r.gpu.layer_counts;
        assert_eq!((counts.layers, counts.fallbacks), (1, 0), "{extra}");
        assert_eq!(counts.effect_passes, passes, "{extra}: effect_passes");
        assert_eq!(
            (work.effects_degraded, work.effects_skipped),
            (degraded, skipped),
            "{extra}"
        );
        if skipped == 1 {
            same(&image, &plain, "bỏ bóng");
        } else {
            assert!(image.rgba != plain.rgba && image.rgba != full.rgba);
        }
        rig.r.set_budget(ResourceBudget::default());
    }
    let after = rig.r.resource_stats().diagnostics.over_budget;
    assert_eq!(after, over, "over_budget");
}
