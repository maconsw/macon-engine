//! `Blur` của lớp trên GPU (WP-BLUR bl5, `changes/WP-BLUR.md` 3.4–3.7, 5): khoảng 8 bit (G-B2), bất biến dịch và clip, số
//! pass, ô uniform của nhiều lớp, chia khối. `DropShadow` (bl6) ở `shadow_tests`; hai bất biến ở đây chạy cả hai loại.
//!
//! Oracle của G-B2 là `graphics::blur_ref` (viết từ văn bản kế hoạch, không gọi mã `gpu/`): nội dung mép nguyên màu đục nên
//! target nội dung là đúng mã đã cho, chạy bảng P-B với khoảng [`MODEL`] mỗi lần ghi và đọc, ghép lên nền đục. Nền đục cho alpha 255
//! nên mã đọc về là mã của target, so thẳng, không nới.

use super::*;
use crate::gpu::{PlanFault, effect_hooks};
use crate::graphics::blur_ref::{self as br, Bounds, StepPx, Store};
use crate::graphics::effect::{Blur, DropShadow, Effect};

mod shadow_tests;

/// Cặp màu nội dung / nền (6.1).
const RED_WHITE: ([u8; 3], [u8; 3]) = ([220, 40, 40], [255; 3]);
const BLACK_WHITE: ([u8; 3], [u8; 3]) = ([0; 3], [255; 3]);
const WHITE_BLACK: ([u8; 3], [u8; 3]) = ([255; 3], [0; 3]);
/// σ của cổng (6.1), px ở scale 1.
const SIGMAS: [f32; 7] = [1.0, 4.0, 8.0, 12.0, 24.0, 48.0, 128.0];

/// Mô hình 8 bit của cổng (quyết 2026-12-24, issue #325): sai số ghi và đọc `*Srgb` của adapter;
/// `adapter_srgb_error_within_model` canh hai hằng.
const MODEL: Store = Store::Adapter {
    eps: br::STORE_EPS,
    load: br::LOAD_EPS,
};

/// Khoảng của ảnh nội dung `w x h`: hình `r` màu đục `c`, như pass đầu đọc được.
fn content_bounds(w: usize, h: usize, r: [usize; 4], c: [u8; 3]) -> Bounds {
    let image = |upper| br::rect_image(w, h, r, br::read_color(opaque(c), upper, br::LOAD_EPS));
    Bounds {
        lo: image(false),
        hi: image(true),
    }
}

/// Đưa móc khối uniform về mặc định khi test kết thúc.
struct Chunks;

impl Chunks {
    fn of(slots: u32) -> Self {
        effect_hooks::set_slots_per_chunk(Some(slots));
        Self
    }
}

impl Drop for Chunks {
    fn drop(&mut self) {
        effect_hooks::set_slots_per_chunk(None);
    }
}

fn opaque(c: [u8; 3]) -> Code {
    [c[0], c[1], c[2], 255]
}

fn blurred(content: DisplayList, sigmas: &[f32]) -> LayerPrimitive {
    layer(content, 1.0)
        .with_effects(sigmas.iter().map(|&s| Effect::from(Blur::new(s))))
        .expect("chuỗi hợp lệ")
}

/// Lớp mờ chứa một hình chữ nhật đặc.
fn blurred_rect(r: Rect, c: [u8; 3], sigmas: &[f32]) -> LayerPrimitive {
    blurred(list_of(&[solid(r, color(c))]), sigmas)
}

fn scene(layers: impl IntoIterator<Item = LayerPrimitive>) -> DisplayList {
    let mut list = DisplayList::new();
    for layer in layers {
        list.push_layer(layer);
    }
    list
}

/// Bước và bậc `d_σ` của chuỗi `Blur` ở scale 1.
fn steps(sigmas: &[f32]) -> Vec<(StepPx, u32)> {
    sigmas
        .iter()
        .map(|&s| {
            let step = StepPx::Blur {
                sigma: f64::from(s),
            };
            (step, step.full_level())
        })
        .collect()
}

/// [`check_rect`] với hình vuông 64 px.
fn check_gpu(rig: &mut Rig, pair: ([u8; 3], [u8; 3]), sigmas: &[f32]) {
    check_rect(rig, pair, sigmas, [64, 64]);
}

/// Ảnh lý tưởng (6.2 (a)) của hình chữ nhật đục `[x0, y0, x1, y1]` màu `fg` mờ một lần trên `T` cỡ `w x h`, ghép lên `bg`. Cảnh
/// tách được theo hai trục nên tính bằng tích ngoài: `br::ideal` 2D từ chối σ lớn vì vượt trần công việc.
fn ideal_rect(
    (w, h): (usize, usize),
    [x0, y0, x1, y1]: [usize; 4],
    (fg, bg): ([u8; 3], [u8; 3]),
    sigma: f32,
) -> br::CodeImage {
    let axis = |n: usize, from: usize, to: usize| {
        let line: Vec<f64> = (0..n)
            .map(|i| if (from..to).contains(&i) { 1.0 } else { 0.0 })
            .collect();
        br::ideal_line(&line, f64::from(sigma))
    };
    let (ax, ay) = (axis(w, x0, x1), axis(h, y0, y1));
    let alpha: Vec<f64> = ay
        .iter()
        .flat_map(|v| ax.iter().map(move |u| u * v))
        .collect();
    let image = lr::load(opaque(fg))
        .map(|c| br::Plane::new(w, h, alpha.iter().map(|a| (a * c).min(1.0)).collect()));
    br::composite(opaque(bg), &Bounds::exact(image), 1.0, Store::Exact).expect("ghép")
}

/// G-B2 một cảnh: hình `rw x rh` px đặt ở (16, 16) trong đích 96 px, σ tính bằng px. In độ lệch mã so lý tưởng (ĐO-B3, chỉ
/// báo số, cảnh một bước) và số pixel ngoài khoảng `EPS_Q` đọc chính xác (mô hình cũ của kế hoạch).
fn check_rect(rig: &mut Rig, (fg, bg): ([u8; 3], [u8; 3]), sigmas: &[f32], [rw, rh]: [usize; 2]) {
    let what = format!("{fg:?} trên {bg:?}, {rw} x {rh}, σ {sigmas:?}");
    // σ dp kẹp ở 64: σ px lớn hơn vẽ ở scale 2.
    let scale = if sigmas.iter().any(|s| *s > 64.0) {
        2.0
    } else {
        1.0
    };
    let dp: Vec<f32> = sigmas.iter().map(|s| s / scale).collect();
    let (near, side) = (16.0 / scale, 96.0 / scale);
    let far = [rw, rh].map(|len| near + len as f32 / scale);
    let list = scene([blurred_rect(rect(near, near, far[0], far[1]), fg, &dp)]);
    let (image, work) = rig.draw(&list, (side, side), scale, color(bg));
    let chain = steps(sigmas);
    let passes: u32 = chain.iter().map(|(s, d)| s.passes(*d)).sum();
    let counts = rig.r.gpu.layer_counts;
    assert_eq!((counts.layers, counts.fallbacks), (1, 0), "{what}");
    assert_eq!(counts.effect_passes, passes, "{what}: effect_passes");
    assert_eq!(work.passes, 2 + passes, "{what}: passes");
    assert_eq!(work.effects_degraded, 0, "{what}");
    let t = only_record(&what).target.expect("T");
    let (w, h) = ((t.x1 - t.x0) as usize, (t.y1 - t.y0) as usize);
    let (x, y) = ((16 - t.x0) as usize, (16 - t.y0) as usize);
    let square = [x, y, x + rw, y + rh];
    let content = br::rect_image(w, h, square, lr::load(opaque(fg)));
    let interval = |content: &Bounds, store| {
        let run = br::run(content, None, &chain, store).expect("mô hình");
        assert_eq!(run.passes, passes, "{what}: mô hình");
        br::composite(opaque(bg), &run.image, 1.0, store).expect("ghép")
    };
    let model = interval(&content_bounds(w, h, square, fg), MODEL);
    let planned = interval(
        &Bounds::exact(content.clone()),
        Store::Quantize { eps: lr::EPS_Q },
    );
    let ideal = match sigmas {
        [sigma] => Some(ideal_rect((w, h), square, (fg, bg), *sigma)),
        _ => None,
    };
    let (mut bad, mut diffs, mut beyond) = (Vec::new(), Vec::new(), 0);
    for py in 0..96u32 {
        for px in 0..96u32 {
            let got = image.pixel(px, py);
            let i = (i64::from(py) - t.y0) as usize * w + (i64::from(px) - t.x0) as usize;
            let inside = contains(t, px, py);
            let (lo, hi) = if inside {
                (model.lo[i], model.hi[i])
            } else {
                (opaque(bg), opaque(bg))
            };
            if (0..4).any(|c| got[c] < lo[c] || got[c] > hi[c]) {
                bad.push((px, py, got, lo, hi));
            }
            beyond += usize::from(
                inside && (0..4).any(|c| got[c] < planned.lo[i][c] || got[c] > planned.hi[i][c]),
            );
            if let Some(ideal) = ideal.as_ref().filter(|_| inside) {
                diffs.extend((0..3).map(|c| got[c].abs_diff(ideal.lo[i][c])));
            }
        }
    }
    diffs.sort_unstable();
    let report = if diffs.is_empty() {
        "không đo (chuỗi nhiều bước)".to_owned()
    } else {
        let sum: u64 = diffs.iter().map(|d| u64::from(*d)).sum();
        let count = diffs.len() as f64;
        let over = diffs.iter().filter(|d| **d > 3).count() as f64;
        format!(
            "max {}, trung bình {:.4}, p99 {}, trên 3 mã {:.3} %",
            diffs[diffs.len() - 1],
            sum as f64 / count,
            diffs[(diffs.len() - 1) * 99 / 100],
            100.0 * over / count
        )
    };
    println!(
        "MEASURED blur gpu {what}: T {w} x {h}, lệch lý tưởng: {report}; ngoài khoảng cũ {beyond} px"
    );
    assert!(
        bad.is_empty(),
        "{what}: {} pixel ngoài khoảng (G-B2), đầu: {:?}",
        bad.len(),
        &bad[..bad.len().min(4)]
    );
}

fn check_all(pair: ([u8; 3], [u8; 3])) {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for sigma in SIGMAS {
        check_gpu(&mut rig, pair, &[sigma]);
    }
}

#[test]
fn blur_gpu_in_interval_red_on_white() {
    check_all(RED_WHITE);
}

#[test]
fn blur_gpu_in_interval_black_on_white() {
    check_all(BLACK_WHITE);
}

#[test]
fn blur_gpu_in_interval_white_on_black() {
    check_all(WHITE_BLACK);
}

/// Cạnh phải và dưới lệch lưới hạ mẫu (gốc neo là góc trên-trái), nên trung bình hộp khác mẫu điểm (PB-3).
#[test]
fn blur_gpu_in_interval_odd_edges() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for sigma in [12.0, 24.0, 48.0] {
        for pair in [BLACK_WHITE, WHITE_BLACK] {
            check_rect(&mut rig, pair, &[sigma], [61, 53]);
        }
    }
}

/// Số pass (3.5): 2 ở `d = 1`, 4 ở `d > 1`, cộng dồn theo bước; ảnh của chuỗi cũng trong khoảng.
#[test]
fn blur_passes_counted() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for (sigmas, passes) in [
        (&[2.0][..], 2),
        (&[12.0], 4),
        (&[2.0, 12.0], 6),
        (&[12.0, 14.0, 3.0], 10),
    ] {
        check_gpu(&mut rig, WHITE_BLACK, sigmas);
        assert_eq!(rig.r.gpu.layer_counts.effect_passes, passes, "{sigmas:?}");
    }
}

/// C-B18: σ dưới 0,25 px như không có bước (làm phẳng, không pass); ở đúng ngưỡng, ảnh lệch tối đa 1 mã.
#[test]
fn blur_identity_threshold_jump() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let r = rect(16.0, 16.0, 48.0, 48.0);
    for (fg, bg) in [BLACK_WHITE, WHITE_BLACK] {
        let size = (64.0, 64.0);
        let (plain, _) = rig.draw(&list_of(&[solid(r, color(fg))]), size, 1.0, color(bg));
        let (below, _) = rig.draw(
            &scene([blurred_rect(r, fg, &[0.2499])]),
            size,
            1.0,
            color(bg),
        );
        let counts = rig.r.gpu.layer_counts;
        assert_eq!((counts.flattened, counts.effect_passes), (1, 0));
        same(&below, &plain, "dưới ngưỡng");
        let (at, _) = rig.draw(&scene([blurred_rect(r, fg, &[0.25])]), size, 1.0, color(bg));
        assert_eq!(rig.r.gpu.layer_counts.effect_passes, 2);
        let worst = at
            .rgba
            .iter()
            .zip(&plain.rgba)
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(worst <= Some(1), "bước nhảy {worst:?}");
    }
}

/// Lớp có `effects` chứa một hình chữ nhật đặc.
fn effect_rect(r: Rect, c: [u8; 3], effects: &[Effect]) -> LayerPrimitive {
    layer(list_of(&[solid(r, color(c))]), 1.0)
        .with_effects(effects.iter().copied())
        .expect("chuỗi hợp lệ")
}

/// Chuỗi của hai bất biến I-B5, I-B8: `Blur` và `DropShadow` (sắc, `d = 1`, `d > 1`, offset lẻ), và chuỗi hai bước.
fn blurs_and_shadows() -> Vec<Vec<Effect>> {
    let shadow = |x: f32, y: f32, sigma: f32| {
        Effect::from(DropShadow::new(Point::new(x, y), sigma, color(RED_WHITE.0)))
    };
    let blur = |sigma: f32| Effect::from(Blur::new(sigma));
    vec![
        vec![blur(3.0)],
        vec![blur(12.0)],
        vec![blur(30.0)],
        vec![blur(48.0)],
        vec![shadow(9.5, -6.25, 0.0)],
        vec![shadow(9.5, -6.25, 4.0)],
        vec![shadow(-14.0, 11.75, 12.0)],
        vec![blur(3.0), shadow(20.0, 8.0, 6.0)],
    ]
}

/// I-B8: dịch nội dung nguyên pixel thì ảnh dịch đúng bấy nhiêu, từng byte, ở mọi bậc.
#[test]
fn blur_translation_invariant_integer() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let side = 128u32;
    let size = (side as f32, side as f32);
    for effects in blurs_and_shadows() {
        let mut at = |dx: f32, dy: f32| {
            let r = rect(40.0 + dx, 44.0 + dy, 71.0 + dx, 77.0 + dy);
            let list = scene([effect_rect(r, WHITE_BLACK.0, &effects)]);
            let (image, _) = rig.draw(&list, size, 1.0, color(WHITE_BLACK.1));
            assert!(rig.r.gpu.layer_counts.effect_passes > 0, "{effects:?}");
            image
        };
        let base = at(0.0, 0.0);
        for (dx, dy) in [(1u32, 0u32), (5, 3), (13, 8)] {
            let moved = at(dx as f32, dy as f32);
            for y in 0..side - dy {
                for x in 0..side - dx {
                    assert_eq!(
                        base.pixel(x, y),
                        moved.pixel(x + dx, y + dy),
                        "{effects:?} dịch ({dx}, {dy}) tại ({x}, {y})"
                    );
                }
            }
        }
    }
}

/// I-B5: clip tổ tiên không đổi pixel nào trong clip, kể cả khi nội dung nằm hẳn ngoài clip hay ngoài đích.
#[test]
fn blur_clip_cut_matches_unclipped() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (128.0, 128.0);
    let (fg, bg) = WHITE_BLACK;
    for effects in blurs_and_shadows() {
        for r in [rect(37.0, 41.0, 90.0, 83.0), rect(-30.0, 10.0, 5.0, 60.0)] {
            let content = || scene([effect_rect(r, fg, &effects)]);
            let (whole, _) = rig.draw(&content(), size, 1.0, color(bg));
            assert!(
                rig.r.gpu.layer_counts.effect_passes > 0,
                "{effects:?} {r:?}"
            );
            for clip in [[50, 50, 70, 99], [6, 3, 33, 40], [91, 0, 128, 128]] {
                let [x0, y0, x1, y1] = clip;
                let mut list = DisplayList::new();
                let area = rect(x0 as f32, y0 as f32, x1 as f32, y1 as f32);
                list.push_clip(clipped(area, content()));
                let (cut, _) = rig.draw(&list, size, 1.0, color(bg));
                for y in 0..128 {
                    for x in 0..128 {
                        let inside = (x0..x1).contains(&x) && (y0..y1).contains(&y);
                        let want = if inside {
                            whole.pixel(x, y)
                        } else {
                            opaque(bg)
                        };
                        assert_eq!(
                            cut.pixel(x, y),
                            want,
                            "{effects:?} {r:?} {clip:?} ({x}, {y})"
                        );
                    }
                }
            }
        }
    }
}

/// X13 (phần ảnh): ở scale 5 σ px kẹp 256, nên hai σ dp trên trần cho cùng ảnh; σ dưới trần cho ảnh khác.
#[test]
fn blur_large_sigma_scale5_clamped() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let mut draw = |sigma: f32| {
        let list = scene([blurred_rect(
            rect(4.0, 4.0, 20.0, 20.0),
            WHITE_BLACK.0,
            &[sigma],
        )]);
        let (image, _) = rig.draw(&list, (24.0, 24.0), 5.0, color(WHITE_BLACK.1));
        assert_eq!(rig.r.gpu.layer_counts.effect_passes, 4, "σ {sigma}");
        image
    };
    let clamped = draw(52.0);
    same(&draw(64.0), &clamped, "trên trần");
    assert!(draw(30.0).rgba != clamped.rgba, "dưới trần");
}

/// X13, σ 128 px (64 dp ở scale 2): chạy ở `d = 8`, không hạ bậc, không bỏ bước, cùng số pass với σ 64 px. Ảnh trong khoảng
/// do ba test `blur_gpu_in_interval_*_on_*` kiểm; ảnh và số pass không phân biệt được `d = 4` với `d = 8`, đỉnh byte thì có:
/// target nội dung cộng cặp cỡ `T / d`.
#[test]
fn blur_d8_large_sigma() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for sigma in [32.0, 64.0] {
        let list = scene([blurred_rect(
            rect(8.0, 8.0, 40.0, 40.0),
            WHITE_BLACK.0,
            &[sigma],
        )]);
        let (_, work) = rig.draw(&list, (48.0, 48.0), 2.0, color(WHITE_BLACK.1));
        let what = format!("σ {sigma} dp ở scale 2");
        let t = bytes(only_record(&what).target.expect("T"));
        assert_eq!(rig.r.gpu.layer_counts.effect_passes, 4, "{what}");
        assert_eq!(
            (work.effects_degraded, work.effects_skipped),
            (0, 0),
            "{what}"
        );
        assert_eq!(
            work.transient_peak_bytes,
            t + 2 * (t / 64),
            "{what}: đỉnh byte ở d = 8"
        );
    }
}

/// Bốn ô, mỗi ô một lớp σ khác nhau trong clip riêng.
fn cells(only: Option<usize>) -> DisplayList {
    let mut list = DisplayList::new();
    for (i, sigma) in [2.0f32, 6.0, 12.0, 40.0].into_iter().enumerate() {
        if only.is_none_or(|k| k == i) {
            let x = i as f32 * 48.0;
            let content =
                blurred_rect(rect(x + 9.0, 11.0, x + 38.0, 40.0), WHITE_BLACK.0, &[sigma]);
            list.push_clip(clipped(rect(x, 0.0, x + 48.0, 48.0), scene([content])));
        }
    }
    list
}

/// I-B13 trên GPU: bốn lớp σ khác nhau trong một khung, mỗi lớp bằng từng byte ảnh của nó vẽ một mình; khối uniform 3 ô
/// cho cùng ảnh.
#[test]
fn effect_uniform_slots_multi_layer() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (192.0, 48.0);
    let bg = color(WHITE_BLACK.1);
    let (all, _) = rig.draw(&cells(None), size, 1.0, bg);
    assert_eq!(rig.r.gpu.layer_counts.effect_passes, 2 + 2 + 4 + 4);
    for i in 0..4 {
        let (one, _) = rig.draw(&cells(Some(i)), size, 1.0, bg);
        for y in 0..48 {
            for x in 48 * i as u32..48 * (i as u32 + 1) {
                assert_eq!(all.pixel(x, y), one.pixel(x, y), "ô {i} ({x}, {y})");
            }
        }
    }
    let _chunks = Chunks::of(3);
    let (split, _) = rig.draw(&cells(None), size, 1.0, bg);
    same(&split, &all, "khối 3 ô");
}

/// 3.9: lùi cả lớp đếm `1 + n`, ảnh như lớp không hiệu ứng bị lùi.
#[test]
fn fallback_layer_with_blur_counts_one_plus_n() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let r = rect(16.0, 16.0, 48.0, 48.0);
    let size = (64.0, 64.0);
    let bg = color(WHITE_BLACK.1);
    let (plain, _) = rig.draw(&list_of(&[solid(r, color(WHITE_BLACK.0))]), size, 1.0, bg);
    for check in [LayerCheck::Pre, LayerCheck::Final] {
        layer_hooks::set_deny(Some(Deny {
            check,
            cause: LayerDenial::Demand,
            select: Select::All,
        }));
        let list = scene([blurred_rect(r, WHITE_BLACK.0, &[4.0, 12.0])]);
        let (image, work) = rig.draw(&list, size, 1.0, bg);
        let counts = rig.r.gpu.layer_counts;
        assert_eq!((counts.fallbacks, counts.effect_passes), (1, 0));
        assert_eq!(work.effects_skipped, 3, "{check:?}");
        same(&image, &plain, "lùi cả lớp");
    }
}

/// Thang H-B trên khung thật (3.6): thiếu ngân sách cho `d = 1` thì hạ một nấc (`effects_degraded`), chỉ đủ target nội dung
/// thì bỏ bước (`effects_skipped`) và lớp vẽ như không hiệu ứng; không lần nào là `over_budget`.
#[test]
fn blur_ladder_follows_the_budget() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let r = rect(16.0, 16.0, 80.0, 80.0);
    let (size, px) = ((96.0, 96.0), (96, 96));
    let bg = color(WHITE_BLACK.1);
    let list = scene([blurred_rect(r, WHITE_BLACK.0, &[4.0])]);
    let (plain, _) = rig.draw(&list_of(&[solid(r, color(WHITE_BLACK.0))]), size, 1.0, bg);
    let (full, work) = rig.draw(&list, size, 1.0, bg);
    assert_eq!((work.effects_degraded, work.effects_skipped), (0, 0));
    let t = bytes(only_record("đủ").target.expect("T"));
    assert_eq!(t, 128 * 128 * 4, "T của σ 4 px");
    let over = rig.r.resource_stats().diagnostics.over_budget;
    // C + X = 2t ở `d = 1`; C + cặp cỡ T/2 = 1,5t ở `d = 2`; T/8 còn thêm t/32.
    for (extra, degraded, skipped, passes) in [(t * 3 / 2 + 8192, 1, 0, 4), (t + 1024, 0, 1, 0)] {
        let budget = rig.base_bytes(px) + extra;
        rig.r.set_budget(ResourceBudget::new(budget, u64::MAX));
        let (image, work) = rig.draw(&list, size, 1.0, bg);
        let counts = rig.r.gpu.layer_counts;
        assert_eq!((counts.layers, counts.fallbacks), (1, 0), "{extra}");
        assert_eq!(counts.effect_passes, passes, "{extra}: effect_passes");
        assert_eq!(work.effects_degraded, degraded, "{extra}: degraded");
        assert_eq!(work.effects_skipped, skipped, "{extra}: skipped");
        if skipped == 1 {
            same(&image, &plain, "bỏ bước mờ");
        } else {
            assert!(image.rgba != plain.rgba && image.rgba != full.rgba);
        }
        rig.r.set_budget(ResourceBudget::default());
    }
    let after = rig.r.resource_stats().diagnostics.over_budget;
    assert_eq!(after, over, "over_budget");
    let (again, _) = rig.draw(&list, size, 1.0, bg);
    same(&again, &full, "đủ ngân sách trở lại");
}

/// Lớp có hình chờ mặt nạ của WP-LAYER b5: mọi chuỗi vẽ như lớp không hiệu ứng.
#[test]
fn shaped_layer_effects_draw_the_plain_layer() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let r = rect(16.0, 16.0, 48.0, 48.0);
    let (size, bg) = ((64.0, 64.0), color(WHITE_BLACK.1));
    let shape = LayerShape::rounded_rect(rect(8.0, 8.0, 40.0, 40.0), 0.0).expect("hình");
    let plain = layer(list_of(&[solid(r, color(WHITE_BLACK.0))]), 0.5).with_shape(shape);
    let (want, _) = rig.draw(&scene([plain.clone()]), size, 1.0, bg);
    let shadow = Effect::from(DropShadow::new(Point::new(4.0, 4.0), 3.0, Color::WHITE));
    let blur = Effect::from(Blur::new(4.0));
    for effects in [vec![blur], vec![shadow], vec![blur, shadow]] {
        let what = format!("{effects:?}");
        let with = plain.clone().with_effects(effects).expect("chuỗi hợp lệ");
        let (got, work) = rig.draw(&scene([with]), size, 1.0, bg);
        assert_eq!(rig.r.gpu.layer_counts.effect_passes, 0, "{what}");
        assert_eq!(work.passes, 2, "{what}: passes");
        same(&got, &want, &what);
    }
}

/// Kế hoạch bị từ chối ở một pass hiệu ứng (lỗi tiêm): chỉ lớp có pass đó bị bỏ, phần còn lại của khung vẫn vẽ.
#[test]
fn rejected_effect_pass_drops_its_layer_only() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (192.0, 48.0);
    let bg = color(WHITE_BLACK.1);
    let (all, _) = rig.draw(&cells(None), size, 1.0, bg);
    let before = rig.r.gpu.plan_fallbacks;
    rig.r.gpu.plan_fault = Some(PlanFault::LastEffect);
    let (image, _) = rig.draw(&cells(None), size, 1.0, bg);
    assert_eq!(rig.r.gpu.plan_fallbacks, before + 1);
    assert_eq!(rig.r.gpu.layer_counts.effect_passes, 2 + 2 + 4);
    for y in 0..48 {
        for x in 0..192 {
            let want = if x < 144 {
                all.pixel(x, y)
            } else {
                opaque(WHITE_BLACK.1)
            };
            assert_eq!(image.pixel(x, y), want, "({x}, {y})");
        }
    }
}

/// Hai hằng của [`MODEL`] đúng trên chính adapter chạy cổng G-B2: ghi 1.024 giá trị giữa mỗi cặp mã vào target `*Srgb` và
/// đọc cả 256 mã, đối chiếu công thức sRGB `f64`. Đỏ thì mô hình không phủ adapter đó: báo, không tăng hằng.
#[test]
fn adapter_srgb_error_within_model() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(rig) = Rig::new() else {
        return;
    };
    let core = &rig.r.gpu.core;
    let info = core.device.adapter_info();
    for format in [
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wgpu::TextureFormat::Bgra8UnormSrgb,
    ] {
        let [load, load_alpha, store, store_alpha] =
            crate::gpu::srgb_errors((&core.device, &core.queue), format);
        println!(
            "MEASURED sRGB \"{}\" {:?} {format:?}: đọc {load:.4} (alpha {load_alpha:.6}), ghi {store:.4} (alpha \
             {store_alpha:.6})",
            info.name, info.backend
        );
        assert!(load <= br::LOAD_EPS, "{format:?}: đọc màu lệch {load} mã");
        assert!(
            store <= br::STORE_EPS,
            "{format:?}: ghi màu lệch {store} mã"
        );
        assert!(load_alpha < 1e-3, "{format:?}: đọc alpha lệch {load_alpha}");
        assert!(
            store_alpha <= br::STORE_EPS,
            "{format:?}: ghi alpha lệch {store_alpha}"
        );
    }
}
