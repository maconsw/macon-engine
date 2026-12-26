//! Golden GPU của bóng (WP-SHADOW, kế hoạch 4.2, 4.3): ảnh bộ vẽ offscreen (lavapipe ở home1/CI) so tham chiếu
//! CPU `graphics::shadow_ref` (rect sắc: lời giải đóng erf; rect bo góc: phép chập số) tính tại chỗ trên nền
//! đục, 4 scale; X11 (σ = 0 và ba ca bỏ), X4 (lùi vì ngân sách), bộ đếm bộ nhớ, ngưỡng `SIGMA_IDENTITY_PX`,
//! damage và `R`. Thêm theo Codex shadow-r1: spread hữu hạn rất lớn (kẹp), gradient chắc chắn lùi không giữ
//! byte paint của bóng, thang lùi bóng → paint → hình ở ngân sách sát mép (P-7), `R` bị thả khi nhận chỗ cho
//! bóng, damage qua segment, hai hình có bóng chồng nhau. Thêm theo Codex shadow-r2: bóng trên đích trong suốt
//! (so RGB alpha thẳng ở `a >= 0,25` và alpha). Dòng `MEASURED` in lệch tối đa thật (đơn vị 1/255, sRGB 8 bit).
//!
//! Test GPU trong thư viện chạy trong `cargo test --workspace` (cổng home1) và ở job `gpu-linux` của CI
//! (`cargo test -p macon-engine --lib`, lavapipe, `MACON_REQUIRE_GPU=1`). Mỗi test bật `test_watchdog`.

use std::sync::Arc;

use super::*;
use crate::damage::FullReason;
use crate::display_list::{
    ClipGroup, ClipShape, RectPrimitive, SegmentKey, SegmentPrimitive, ViewportPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::gpu::{AdmitItem, PaintFallback, admit_log};
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::{GradientStop, LinearGradient, Spread};
use crate::graphics::shadow_ref::{
    self as cref, RRect, RefImage, Shadow, inner_hole_shape, outer_shadow_shape,
    premultiplied_linear,
};

/// Nền đục của mọi ảnh (CPU-REF mục 3 ý 4: so trên nền đục).
const BG: Color = Color::rgb(0.55, 0.6, 0.65);
const CLEAR: Color = Color::new(0.0, 0.0, 0.0, 0.0);
const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const SIGMAS: [f32; 4] = [0.5, 4.0, 16.0, 48.0];
/// Dung sai (ADR 0019 mục 6; Q3: 6/255 là trần cho rect bo góc).
const SHARP_TOLERANCE: u8 = 3;
const ROUND_TOLERANCE: u8 = 6;

fn renderer_with(retained: bool) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(retained);
    match OffscreenRenderer::new(config) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

fn renderer() -> Option<OffscreenRenderer> {
    renderer_with(false)
}

fn rect_at(x: f32, y: f32, w: f32, h: f32, fill: Color) -> RectPrimitive {
    RectPrimitive::new(Rect::new(Point::new(x, y), Size::new(w, h)), fill)
}

fn single(shape: RectPrimitive) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(shape);
    list
}

/// Hình (dp) ở pixel vật lý cho tham chiếu.
fn shape_ref(rect: &RectPrimitive, scale: f32) -> RRect {
    let r = &rect.rect;
    RRect::new(
        f64::from(r.origin.x),
        f64::from(r.origin.y),
        f64::from(r.origin.x) + f64::from(r.size.width),
        f64::from(r.origin.y) + f64::from(r.size.height),
        f64::from(rect.corner_radius),
    )
    .scaled(f64::from(scale))
    .expect("hình hợp lệ")
}

/// Bóng (dp) ở pixel vật lý cho tham chiếu; σ dưới `SIGMA_IDENTITY_PX` thành 0 (bóng sắc), như bộ vẽ.
fn shadow_ref(s: &BoxShadow, scale: f32) -> Shadow {
    let mut out = Shadow::new(
        f64::from(s.offset.x),
        f64::from(s.offset.y),
        f64::from(s.sigma),
        s.color,
    )
    .with_spread(f64::from(s.spread))
    .scaled(f64::from(scale))
    .expect("bóng hợp lệ");
    if out.sigma < f64::from(crate::graphics::effect::SIGMA_IDENTITY_PX) {
        out.sigma = 0.0;
    }
    out
}

fn tinted(color: [f64; 4], coverage: impl Iterator<Item = f64>, w: u32, h: u32) -> RefImage {
    RefImage {
        width: w,
        height: h,
        rgba: coverage.map(|c| color.map(|v| v * c)).collect(),
    }
}

/// Bóng ngoài tham chiếu. `closed`: hình bóng sắc, dùng lời giải đóng erf thay phép chập số.
fn outer_reference(shape: &RRect, shadow: &Shadow, w: u32, h: u32, closed: bool) -> RefImage {
    if !closed {
        return cref::outer_shadow(shape, shadow, w, h).expect("tham chiếu bóng ngoài");
    }
    let target = outer_shadow_shape(shape, shadow);
    let blurred = cref::sharp_rect_closed_form(&target, shadow.sigma, w, h).expect("lời giải đóng");
    let mask = cref::pixel_mask(shape, w, h).expect("mặt nạ");
    let color = premultiplied_linear(shadow.color).expect("màu");
    tinted(
        color,
        blurred
            .values
            .iter()
            .zip(&mask.values)
            .map(|(b, m)| b * (1.0 - m)),
        w,
        h,
    )
}

/// Bóng trong tham chiếu, cắt theo vùng bên trong viền độ dày `border` px (P-4 (a)); `border = 0` là
/// `cref::inner_shadow`.
fn inner_reference(shape: &RRect, shadow: &Shadow, border: f64, w: u32, h: u32) -> RefImage {
    if border == 0.0 {
        return cref::inner_shadow(shape, shadow, w, h).expect("tham chiếu bóng trong");
    }
    let hole = cref::shadow_mask_numeric(&inner_hole_shape(shape, shadow), shadow.sigma, w, h)
        .expect("lỗ");
    let color = premultiplied_linear(shadow.color).expect("màu");
    let coverage = (0..h)
        .flat_map(|j| (0..w).map(move |i| (i, j)))
        .map(|(i, j)| {
            let d = shape.inside_distance(f64::from(i) + 0.5, f64::from(j) + 0.5);
            let k = (d - border + 0.5).clamp(0.0, 1.0);
            k * (1.0 - hole.at(i, j))
        });
    tinted(color, coverage, w, h)
}

/// So ảnh GPU với tham chiếu (hợp lên `BG`), dung sai `tolerance`; in và trả lệch tối đa.
fn check(image: &Image, reference: &RefImage, tolerance: u8, label: &str) -> u8 {
    let report = cref::assert_matches_reference(
        &image.rgba,
        image.width,
        image.height,
        reference,
        Some(BG),
        tolerance,
    );
    eprintln!("MEASURED {label}: {}/255", report.max_diff);
    report.max_diff
}

/// Canvas (dp) cho hình `rect` và bóng `σ`: hình cộng lề `min(3σ + 12, 40)` dp mỗi phía (ảnh có thể cắt đuôi
/// bóng; tham chiếu tính trên đúng canvas đó).
fn canvas(rect: &RectPrimitive, sigma: f32) -> Size {
    let margin = (3.0 * sigma + 12.0).min(40.0);
    Size::new(
        rect.rect.origin.x + rect.rect.size.width + margin,
        rect.rect.origin.y + rect.rect.size.height + margin,
    )
}

/// Hình (trong suốt: chỉ bóng nhìn thấy) đặt cách gốc `min(3σ + 12, 40)` dp.
fn placed(w: f32, h: f32, sigma: f32) -> RectPrimitive {
    let margin = (3.0 * sigma + 12.0).min(40.0);
    rect_at(margin, margin, w, h, CLEAR)
}

// ------------------------------------------------------------------------------------------ golden

/// Rect sắc, bóng ngoài, σ ∈ {0,5; 4; 16; 48} dp, offset (3, 5) dp, alpha 0,5, 4 scale: so lời giải đóng
/// `× (1 − M_S)` `<= 3/255`.
#[test]
fn sharp_rect_outer_shadow_matches_the_closed_form() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let mut worst = 0;
    for sigma in SIGMAS {
        for scale in SCALES {
            let shadow =
                BoxShadow::new(Point::new(3.0, 5.0), sigma, Color::new(0.0, 0.0, 0.0, 0.5));
            let shape = placed(24.0, 16.0, sigma).with_shadow(shadow);
            let image = r
                .render(
                    &single(shape.clone()),
                    canvas(&shape, sigma),
                    scale,
                    BG,
                    None,
                )
                .expect("render");
            assert_eq!(r.last_frame_stats().shadows, 1);
            let reference = outer_reference(
                &shape_ref(&shape, scale),
                &shadow_ref(&shadow, scale),
                image.width,
                image.height,
                true,
            );
            let label = format!("sharp outer σ {sigma} dp scale {scale}");
            worst = worst.max(check(&image, &reference, SHARP_TOLERANCE, &label));
        }
    }
    eprintln!("MEASURED sharp outer tối đa: {worst}/255");
}

/// Rect bo góc (`r` ∈ {4; 12 dp; nửa cạnh ngắn}), cùng σ, 4 scale: so tham chiếu số `<= 6/255` (trần Q3).
#[test]
fn rounded_rect_outer_shadow_matches_the_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let mut worst = 0;
    for radius in [4.0, 12.0, 14.0] {
        for sigma in SIGMAS {
            for scale in SCALES {
                let shadow =
                    BoxShadow::new(Point::new(3.0, 5.0), sigma, Color::new(0.1, 0.0, 0.3, 0.6));
                let shape = placed(40.0, 28.0, sigma)
                    .rounded(radius)
                    .with_shadow(shadow);
                let image = r
                    .render(
                        &single(shape.clone()),
                        canvas(&shape, sigma),
                        scale,
                        BG,
                        None,
                    )
                    .expect("render");
                let reference = outer_reference(
                    &shape_ref(&shape, scale),
                    &shadow_ref(&shadow, scale),
                    image.width,
                    image.height,
                    false,
                );
                let label = format!("rounded outer r {radius} σ {sigma} dp scale {scale}");
                worst = worst.max(check(&image, &reference, ROUND_TOLERANCE, &label));
            }
        }
    }
    eprintln!("MEASURED rounded outer tối đa: {worst}/255");
}

/// Spread ±, offset âm và lẻ pixel, màu có alpha, trên rect bo góc và rect sắc (spread dương làm góc bóng bo
/// bán kính `spread`, khác CSS): so tham chiếu số `<= 6/255`.
#[test]
fn outer_shadow_spread_offset_and_color_match_the_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let variants = [
        (
            6.0,
            Point::new(-4.5, 2.25),
            3.0,
            5.0,
            Color::new(0.9, 0.2, 0.1, 0.8),
        ),
        (
            6.0,
            Point::new(0.3, -0.7),
            2.0,
            -4.0,
            Color::new(0.0, 0.5, 1.0, 0.35),
        ),
        (
            0.0,
            Point::new(2.0, 2.0),
            1.0,
            3.0,
            Color::new(0.2, 0.2, 0.2, 1.0),
        ),
        (
            10.0,
            Point::new(-7.0, -3.0),
            8.0,
            0.0,
            Color::new(1.0, 1.0, 1.0, 0.5),
        ),
    ];
    let mut worst = 0;
    for (radius, offset, sigma, spread, color) in variants {
        for scale in SCALES {
            let shadow = BoxShadow::new(offset, sigma, color).with_spread(spread);
            let shape = placed(36.0, 24.0, sigma + 2.0)
                .rounded(radius)
                .with_shadow(shadow);
            let image = r
                .render(
                    &single(shape.clone()),
                    canvas(&shape, sigma + 2.0),
                    scale,
                    BG,
                    None,
                )
                .expect("render");
            let reference = outer_reference(
                &shape_ref(&shape, scale),
                &shadow_ref(&shadow, scale),
                image.width,
                image.height,
                false,
            );
            let label = format!(
                "outer variant r {radius} {offset:?} σ {sigma} spread {spread} scale {scale}"
            );
            worst = worst.max(check(&image, &reference, ROUND_TOLERANCE, &label));
        }
    }
    eprintln!("MEASURED outer variants tối đa: {worst}/255");
}

/// Bóng trong: σ đủ bốn giá trị, spread ±, lỗ rỗng, có/không viền (cắt theo vùng trong viền, P-4 (a)), 4
/// scale: so tham chiếu `<= 6/255`. Hình và viền trong suốt: chỉ bóng nhìn thấy.
#[test]
fn inner_shadow_matches_the_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let mut worst = 0;
    for sigma in SIGMAS {
        for (spread, border) in [
            (-3.0, 0.0),
            (3.0, 0.0),
            (3.0, 2.5),
            (30.0, 0.0),
            (-2.0, 1.0),
        ] {
            for scale in SCALES {
                let shadow =
                    BoxShadow::new(Point::new(2.0, 3.0), sigma, Color::new(0.0, 0.1, 0.2, 0.7))
                        .with_spread(spread);
                let mut shape = rect_at(6.0, 6.0, 40.0, 28.0, CLEAR)
                    .rounded(6.0)
                    .with_inner_shadow(shadow);
                if border > 0.0 {
                    shape = shape.bordered(border, CLEAR);
                }
                let image = r
                    .render(
                        &single(shape.clone()),
                        Size::new(52.0, 40.0),
                        scale,
                        BG,
                        None,
                    )
                    .expect("render");
                assert_eq!(r.last_frame_stats().shadows, 1);
                let reference = inner_reference(
                    &shape_ref(&shape, scale),
                    &shadow_ref(&shadow, scale),
                    f64::from(border) * f64::from(scale),
                    image.width,
                    image.height,
                );
                let label =
                    format!("inner σ {sigma} spread {spread} border {border} scale {scale}");
                worst = worst.max(check(&image, &reference, ROUND_TOLERANCE, &label));
            }
        }
    }
    eprintln!("MEASURED inner tối đa: {worst}/255");
}

/// Thứ tự vẽ: bóng ngoài → hình đục (màu đặc, viền) → bóng trong trên cùng một hình, ghép trên CPU theo
/// đúng thứ tự (premultiplied tuyến tính, `out = src + dst · (1 − a)`): `<= 6/255`.
#[test]
fn outer_shape_inner_compose_in_order() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let fill = Color::rgb(0.95, 0.9, 0.3);
    let outer = BoxShadow::css(2.0, 4.0, 8.0, 1.0, Color::new(0.0, 0.0, 0.0, 0.45));
    let inner = BoxShadow::new(Point::new(0.0, 2.0), 1.5, Color::new(1.0, 1.0, 1.0, 0.6));
    for scale in SCALES {
        let shape = rect_at(14.0, 12.0, 40.0, 26.0, fill)
            .rounded(7.0)
            .with_shadow(outer)
            .with_inner_shadow(inner);
        let image = r
            .render(
                &single(shape.clone()),
                Size::new(72.0, 60.0),
                scale,
                BG,
                None,
            )
            .expect("render");
        assert_eq!(r.last_frame_stats().shadows, 2);
        let (w, h) = (image.width, image.height);
        let s = shape_ref(&shape, scale);
        let o = outer_reference(&s, &shadow_ref(&outer, scale), w, h, false);
        let i = inner_reference(&s, &shadow_ref(&inner, scale), 0.0, w, h);
        let m = cref::pixel_mask(&s, w, h).expect("mặt nạ");
        let fill = premultiplied_linear(fill).expect("màu");
        let bg = premultiplied_linear(BG).expect("nền");
        let over = |dst: [f64; 4], src: [f64; 4]| {
            std::array::from_fn(|c| src[c] + dst[c] * (1.0 - src[3]))
        };
        let rgba = (0..(w * h) as usize)
            .map(|k| {
                let shape_px = fill.map(|v| v * m.values[k]);
                over(over(over(bg, o.rgba[k]), shape_px), i.rgba[k])
            })
            .collect();
        let reference = RefImage {
            width: w,
            height: h,
            rgba,
        };
        check(
            &image,
            &reference,
            ROUND_TOLERANCE,
            &format!("composed scale {scale}"),
        );
    }
}

/// Hình gradient mang bóng ngoài: ngoài hình (độ phủ 0) ảnh khớp bóng tham chiếu `<= 6/255`; hình vẽ bằng
/// gradient (đếm 1 bóng, 0 lùi).
#[test]
fn shadow_under_a_gradient_rect_matches_outside_the_shape() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let gradient = LinearGradient::new(
        Point::new(12.0, 0.0),
        Point::new(52.0, 0.0),
        vec![
            GradientStop::new(0.0, Color::rgb(1.0, 0.0, 0.0)),
            GradientStop::new(1.0, Color::rgb(0.0, 0.0, 1.0)),
        ],
        Spread::Clamp,
    )
    .expect("gradient");
    let shadow = BoxShadow::new(Point::new(3.0, 4.0), 4.0, Color::new(0.0, 0.0, 0.0, 0.5));
    let scale = 1.5;
    let shape = rect_at(12.0, 12.0, 40.0, 24.0, Color::rgb(1.0, 0.0, 0.0))
        .rounded(5.0)
        .with_paint(gradient)
        .with_shadow(shadow);
    let image = r
        .render(
            &single(shape.clone()),
            Size::new(72.0, 60.0),
            scale,
            BG,
            None,
        )
        .expect("render");
    let stats = r.last_frame_stats();
    assert_eq!((stats.shadows, stats.effects_skipped), (1, 0));
    let (w, h) = (image.width, image.height);
    let s = shape_ref(&shape, scale);
    let reference = outer_reference(&s, &shadow_ref(&shadow, scale), w, h, false);
    let expected = cref::encode_srgb8(&reference, Some(BG)).expect("mã hoá");
    let mut worst = 0;
    for j in 0..h {
        for i in 0..w {
            if s.inside_distance(f64::from(i) + 0.5, f64::from(j) + 0.5) > -0.5 {
                continue;
            }
            let k = ((j * w + i) * 4) as usize;
            for c in 0..4 {
                worst = worst.max(image.rgba[k + c].abs_diff(expected[k + c]));
            }
        }
    }
    eprintln!("MEASURED gradient + shadow (ngoài hình): {worst}/255");
    assert!(worst <= ROUND_TOLERANCE, "{worst}");
}

/// Bóng trong viewport (toạ độ cục bộ của nội dung, vẽ vào texture viewport, bị cắt theo viewport) và bóng bị
/// `ClipGroup` cắt (như CSS `overflow: hidden`): khớp tham chiếu với pixel ngoài vùng cắt là nền.
#[test]
fn shadow_in_a_viewport_and_under_a_clip() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let shadow = BoxShadow::new(Point::new(2.0, 3.0), 3.0, Color::new(0.0, 0.0, 0.0, 0.6));
    let local = rect_at(10.0, 8.0, 20.0, 14.0, CLEAR)
        .rounded(4.0)
        .with_shadow(shadow);
    // Viewport ở (8, 6) dp, cỡ 40 × 30, nền BG; cùng hình đặt ở toạ độ tuyệt đối, cắt theo cùng vùng.
    let mut content = DisplayList::new();
    content.push_rect(local.clone());
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(8.0, 6.0), Size::new(40.0, 30.0)),
        BG,
        content,
    ));
    let image = r
        .render(&list, Size::new(56.0, 44.0), 1.0, BG, None)
        .expect("render");
    assert_eq!(r.last_frame_stats().shadows, 1);
    let mut moved = local.clone();
    moved.rect.origin = Point::new(18.0, 14.0);
    let clip = Rect::new(Point::new(8.0, 6.0), Size::new(40.0, 30.0));
    let mut clipped = DisplayList::new();
    clipped.push_clip(ClipGroup::new(ClipShape::Rect(clip), single(moved.clone())).expect("clip"));
    let expected = r
        .render(&clipped, Size::new(56.0, 44.0), 1.0, BG, None)
        .expect("render");
    let diff = image.max_channel_diff(&expected).expect("cùng cỡ");
    eprintln!("MEASURED viewport vs clip: {diff}/255");
    assert!(diff <= 1, "{diff}");
    // Bóng bị clip cắt: khớp tham chiếu trong clip, nền ngoài clip.
    let (w, h) = (expected.width, expected.height);
    let mut reference = outer_reference(
        &shape_ref(&moved, 1.0),
        &shadow_ref(&shadow, 1.0),
        w,
        h,
        false,
    );
    for j in 0..h {
        for i in 0..w {
            let inside = (8..48).contains(&i) && (6..36).contains(&j);
            if !inside {
                reference.rgba[(j * w + i) as usize] = [0.0; 4];
            }
        }
    }
    check(&expected, &reference, ROUND_TOLERANCE, "clip group");
}

// ------------------------------------------------------------------------------------------ X11

/// X11: ba bóng σ = 0 nhìn thấy (`shadows` = 1 mỗi cảnh, khớp mặt nạ tham chiếu); ba ca bỏ ⇒ ảnh bằng hình
/// không bóng (`Some(0)`), `shadows` 0, `effects_skipped` 0; σ > 0, offset 0, spread 0 ⇒ vẽ, `shadows` 1.
#[test]
fn x11_sharp_shadows_and_skips() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let black = Color::new(0.0, 0.0, 0.0, 0.7);
    let size = Size::new(64.0, 52.0);
    let rounded = rect_at(16.0, 12.0, 28.0, 20.0, CLEAR).rounded(6.0);
    let sharp = rect_at(16.0, 12.0, 28.0, 20.0, CLEAR);
    // Nhìn thấy.
    let visible: [(RectPrimitive, BoxShadow, bool, u8); 3] = [
        (
            rounded.clone(),
            BoxShadow::new(Point::new(8.0, 8.0), 0.0, black),
            false,
            ROUND_TOLERANCE,
        ),
        (
            sharp.clone(),
            BoxShadow::new(Point::new(0.0, 0.0), 0.0, black).with_spread(4.0),
            false,
            ROUND_TOLERANCE,
        ),
        (
            sharp.clone(),
            BoxShadow::new(Point::new(4.0, 0.0), 0.0, black),
            true,
            SHARP_TOLERANCE,
        ),
    ];
    for (k, (shape, shadow, inner, tolerance)) in visible.into_iter().enumerate() {
        let drawn = if inner {
            shape.clone().with_inner_shadow(shadow)
        } else {
            shape.clone().with_shadow(shadow)
        };
        let image = r
            .render(&single(drawn), size, 1.0, BG, None)
            .expect("render");
        let stats = r.last_frame_stats();
        assert_eq!(
            (stats.shadows, stats.effects_skipped),
            (1, 0),
            "ca nhìn thấy {k}"
        );
        let (s, sh) = (shape_ref(&shape, 1.0), shadow_ref(&shadow, 1.0));
        let reference = if inner {
            inner_reference(&s, &sh, 0.0, image.width, image.height)
        } else {
            outer_reference(&s, &sh, image.width, image.height, false)
        };
        check(&image, &reference, tolerance, &format!("x11 visible {k}"));
    }
    // Bỏ.
    let plain = r
        .render(&single(rounded.clone()), size, 1.0, BG, None)
        .expect("render");
    let skipped = [
        rounded
            .clone()
            .with_shadow(BoxShadow::new(Point::new(5.0, 5.0), 3.0, CLEAR)),
        rounded
            .clone()
            .with_shadow(BoxShadow::new(Point::new(0.0, 0.0), 3.0, black).with_spread(-10.0)),
        rounded
            .clone()
            .with_shadow(BoxShadow::new(Point::new(0.0, 0.0), 0.0, black).with_spread(-1.0))
            .with_inner_shadow(BoxShadow::new(Point::new(0.0, 0.0), 0.0, black)),
    ];
    for (k, shape) in skipped.into_iter().enumerate() {
        let before = r.resource_stats().diagnostics.effects_skipped;
        let image = r
            .render(&single(shape), size, 1.0, BG, None)
            .expect("render");
        assert_eq!(image.max_channel_diff(&plain), Some(0), "ca bỏ {k}");
        assert_eq!(r.last_frame_stats().shadows, 0, "ca bỏ {k}");
        assert_eq!(
            r.resource_stats().diagnostics.effects_skipped,
            before,
            "ca bỏ {k}"
        );
    }
    // σ > 0, offset 0, spread 0: vẽ.
    let soft = rounded.with_shadow(BoxShadow::new(Point::new(0.0, 0.0), 2.0, black));
    let image = r
        .render(&single(soft), size, 1.0, BG, None)
        .expect("render");
    assert_eq!(r.last_frame_stats().shadows, 1);
    assert_ne!(image.max_channel_diff(&plain), Some(0));
}

/// Ngưỡng `SIGMA_IDENTITY_PX` (S-5): σ = 0,24 px (bóng sắc) và 0,26 px (Gaussian), rect sắc: mỗi bên khớp mô
/// hình của nó `<= 3/255`; in độ nhảy đo được ở pixel mép.
#[test]
fn sigma_threshold_each_side_matches_its_model() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let mut images = Vec::new();
    for sigma in [0.24, 0.26] {
        let shadow = BoxShadow::new(Point::new(0.75, 0.0), sigma, Color::BLACK);
        let shape = rect_at(10.0, 10.0, 20.0, 20.0, CLEAR).with_shadow(shadow);
        let image = r
            .render(&single(shape.clone()), Size::new(40.0, 40.0), 1.0, BG, None)
            .expect("render");
        let reference = outer_reference(
            &shape_ref(&shape, 1.0),
            &shadow_ref(&shadow, 1.0),
            image.width,
            image.height,
            true,
        );
        check(
            &image,
            &reference,
            SHARP_TOLERANCE,
            &format!("threshold σ {sigma} px"),
        );
        images.push(image);
    }
    let (a, b) = (images[0].pixel(30, 20), images[1].pixel(30, 20));
    eprintln!("MEASURED sigma jump GPU: pixel (30, 20) σ 0,24 {a:?} → σ 0,26 {b:?}");
    assert_ne!(a, b, "ngưỡng phải đổi pixel mép");
}

// ------------------------------------------------------------------------------------------ X4, bộ đếm

fn shadowed_scene() -> (RectPrimitive, RectPrimitive) {
    let plain = rect_at(12.0, 8.0, 30.0, 16.0, Color::rgb(0.2, 0.5, 0.9)).rounded(4.0);
    let shadowed = plain
        .clone()
        .with_shadow(BoxShadow::new(
            Point::new(2.0, 3.0),
            3.0,
            Color::new(0.0, 0.0, 0.0, 0.5),
        ))
        .with_inner_shadow(BoxShadow::new(
            Point::new(0.0, 1.0),
            1.0,
            Color::new(1.0, 1.0, 1.0, 0.5),
        ));
    (plain, shadowed)
}

/// X4 hàng bóng: ngân sách CPU vừa quad của hình nhưng không vừa hai bóng (64 + 2 · 96 B) ⇒ ảnh bằng cùng list
/// không bóng (`Some(0)`), `effects_skipped` +2, `over_budget` không tăng, `render` `Ok`, damage toàn khung
/// (`Dropped`); nới ngân sách ⇒ khung sau có bóng; với `R` bật, ảnh bằng ảnh vẽ mới từ đầu.
#[test]
fn x4_budget_drops_shadows_but_keeps_the_shape() {
    let _watchdog = crate::gpu::test_watchdog();
    for retained in [false, true] {
        let (Some(mut r), Some(mut fresh)) = (renderer_with(retained), renderer()) else {
            return;
        };
        let size = Size::new(56.0, 36.0);
        let (plain, shadowed) = shadowed_scene();
        let expected_plain = fresh
            .render(&single(plain), size, 1.0, BG, None)
            .expect("render");
        let expected_shadow = fresh
            .render(&single(shadowed.clone()), size, 1.0, BG, None)
            .expect("render");
        assert_ne!(expected_plain.max_channel_diff(&expected_shadow), Some(0));
        let list = single(shadowed);
        r.render(&list, size, 1.0, BG, None).expect("render");
        let pixels = 56 * 36 * 4;
        r.set_budget(ResourceBudget::new(1 << 30, pixels + 64 + 2 * 96 - 1));
        let before = r.resource_stats().diagnostics;
        let image = r
            .render(&list, size, 1.0, BG, None)
            .expect("lùi không phải lỗi");
        assert_eq!(
            image.max_channel_diff(&expected_plain),
            Some(0),
            "R {retained}"
        );
        let after = r.resource_stats().diagnostics;
        assert_eq!(
            after.effects_skipped - before.effects_skipped,
            2,
            "R {retained}"
        );
        assert_eq!(after.over_budget, before.over_budget, "R {retained}");
        assert_eq!(after.rects_dropped, before.rects_dropped, "R {retained}");
        let stats = r.last_frame_stats();
        assert_eq!(
            (stats.shadows, stats.effects_skipped),
            (0, 2),
            "R {retained}"
        );
        assert_eq!(r.gpu.shadow_budget_fallbacks(), 2);
        assert_eq!(r.last_damage().full, Some(FullReason::Dropped));
        r.set_budget(ResourceBudget::default());
        let back = r.render(&list, size, 1.0, BG, None).expect("render");
        assert_eq!(
            back.max_channel_diff(&expected_shadow),
            Some(0),
            "R {retained}"
        );
        assert_eq!(r.last_frame_stats().shadows, 2);
        assert_eq!(r.last_damage().full, Some(FullReason::PreviousDropped));
    }
}

/// Bộ đếm bộ nhớ: `instance_bytes` thêm đúng 96 B mỗi bóng, lớp có bóng tạo thêm đúng một buffer, không
/// texture, byte GPU đang giữ không đổi; khung không bóng không tạo buffer hay pipeline bóng.
#[test]
fn counters_add_one_buffer_and_ninety_six_bytes_per_shadow() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let size = Size::new(56.0, 36.0);
    let (plain, shadowed) = shadowed_scene();
    r.render(&single(plain.clone()), size, 1.0, BG, None)
        .expect("render");
    let base = r.last_frame_stats();
    let held = r.resource_stats().gpu_bytes_held;
    assert!(
        !r.gpu.shadow_pipeline_created(),
        "khung không bóng không tạo pipeline bóng"
    );
    assert_eq!(
        (base.shadows, base.instance_bytes, base.buffers_created),
        (0, 64, 1)
    );
    r.render(&single(shadowed.clone()), size, 1.0, BG, None)
        .expect("render");
    let with = r.last_frame_stats();
    assert_eq!(with.shadows, 2);
    assert_eq!(with.instance_bytes, base.instance_bytes + 2 * 96);
    assert_eq!(with.buffers_created, base.buffers_created + 1);
    assert_eq!(
        r.resource_stats().gpu_bytes_held,
        held,
        "bóng không giữ texture hay buffer bền"
    );
    assert!(r.gpu.shadow_pipeline_created());
    // Hình và bóng cùng nằm ngoài clip: không instance (chỉ còn `plain`), không đếm, không lùi.
    let mut list = DisplayList::new();
    let far = rect_at(-200.0, -200.0, 10.0, 10.0, CLEAR).with_shadow(BoxShadow::new(
        Point::new(0.0, 0.0),
        2.0,
        Color::BLACK,
    ));
    list.push_rect(far);
    list.push_rect(plain);
    r.render(&list, size, 1.0, BG, None).expect("render");
    let culled = r.last_frame_stats();
    assert_eq!((culled.shadows, culled.effects_skipped), (0, 0));
    assert_eq!(culled.instance_bytes, 64);
    assert_eq!(culled.buffers_created, 1);
    // Mức `Off`: không công bố.
    r.set_profile_level(crate::profile::ProfileLevel::Off);
    r.render(&single(shadowed), size, 1.0, BG, None)
        .expect("render");
    assert_eq!(r.last_frame_stats().shadows, 0);
}

// ------------------------------------------------------------------------------------------ damage, R

/// 4.3 (cơ bản): bộ vẽ có `R` và bộ vẽ cờ tắt qua chuỗi khung đổi σ, offset, spread, màu, thêm/bỏ bóng
/// ngoài/trong: hai ảnh bằng nhau từng byte, hai bộ vẽ báo cùng damage, mọi pixel đổi so với khung trước nằm
/// trong damage (gồm phần bóng ngoài hình).
#[test]
fn shadow_changes_are_damaged_and_r_matches_direct() {
    use crate::gpu::damage_tests::damage_mask;
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut on), Some(mut off)) = (renderer_with(true), renderer()) else {
        return;
    };
    let size = Size::new(160.0, 96.0);
    let base = rect_at(60.0, 34.0, 30.0, 20.0, Color::rgb(0.9, 0.9, 0.95)).rounded(5.0);
    let other = rect_at(8.0, 8.0, 12.0, 12.0, Color::rgb(0.1, 0.6, 0.2));
    let outer = BoxShadow::new(Point::new(3.0, 4.0), 3.0, Color::new(0.0, 0.0, 0.0, 0.5));
    let inner = BoxShadow::new(Point::new(0.0, 1.0), 1.0, Color::new(0.0, 0.0, 0.0, 0.4));
    let mut frames: Vec<(&str, RectPrimitive)> = vec![(
        "đầu",
        base.clone().with_shadow(outer).with_inner_shadow(inner),
    )];
    let mut s = outer;
    s.sigma = 6.0;
    frames.push(("σ", base.clone().with_shadow(s).with_inner_shadow(inner)));
    s.offset = Point::new(-5.0, 2.5);
    frames.push((
        "offset",
        base.clone().with_shadow(s).with_inner_shadow(inner),
    ));
    s = s.with_spread(3.0);
    frames.push((
        "spread",
        base.clone().with_shadow(s).with_inner_shadow(inner),
    ));
    s.color = Color::new(0.5, 0.0, 0.0, 0.7);
    frames.push(("màu", base.clone().with_shadow(s).with_inner_shadow(inner)));
    frames.push(("bỏ ngoài", base.clone().with_inner_shadow(inner)));
    frames.push((
        "thêm ngoài",
        base.clone().with_shadow(s).with_inner_shadow(inner),
    ));
    frames.push(("bỏ trong", base.clone().with_shadow(s)));
    frames.push((
        "thêm trong",
        base.clone().with_shadow(s).with_inner_shadow(inner),
    ));
    let mut previous: Option<Image> = None;
    for (at, shape) in frames {
        let mut list = DisplayList::new();
        list.push_rect(other.clone());
        list.push_rect(shape);
        let a = on
            .render(&list, size, 1.0, BG, None)
            .unwrap_or_else(|e| panic!("{at}: {e}"));
        let b = off
            .render(&list, size, 1.0, BG, None)
            .unwrap_or_else(|e| panic!("{at}: {e}"));
        assert_eq!(
            a.max_channel_diff(&b),
            Some(0),
            "{at}: ảnh có R khác ảnh vẽ thẳng"
        );
        let damage = off.last_damage();
        assert_eq!(
            on.last_damage(),
            damage,
            "{at}: hai bộ vẽ báo damage khác nhau"
        );
        if let Some(before) = &previous {
            let mask =
                damage_mask(&damage, (a.width, a.height)).unwrap_or_else(|e| panic!("{at}: {e}"));
            let mut changed = 0;
            for y in 0..a.height {
                for x in 0..a.width {
                    if before.pixel(x, y) != a.pixel(x, y) {
                        changed += 1;
                        assert!(
                            mask[(y * a.width + x) as usize],
                            "{at}: pixel ({x}, {y}) đổi ngoài damage"
                        );
                    }
                }
            }
            assert!(changed > 0, "{at}: khung phải đổi ảnh");
            assert!(damage.full.is_none(), "{at}: damage phải là một phần khung");
        }
        previous = Some(a);
    }
}

/// Số pixel đổi giữa `before` và `after`; mọi pixel đổi phải nằm trong `damage`.
fn changed_inside_damage(
    before: &Image,
    after: &Image,
    damage: &crate::damage::Damage,
    at: &str,
) -> usize {
    let mask = crate::gpu::damage_tests::damage_mask(damage, (after.width, after.height))
        .unwrap_or_else(|e| panic!("{at}: {e}"));
    let mut changed = 0;
    for y in 0..after.height {
        for x in 0..after.width {
            if before.pixel(x, y) != after.pixel(x, y) {
                changed += 1;
                assert!(
                    mask[(y * after.width + x) as usize],
                    "{at}: pixel ({x}, {y}) đổi ngoài damage"
                );
            }
        }
    }
    changed
}

/// Codex shadow-r1 #3 (b): damage qua segment. Segment A đổi (chỉ bóng, cùng số hình; thêm/bớt hình có bóng;
/// bóng ↔ không bóng), segment B giữ nguyên `Arc` (hình có bóng ngoài lớn nằm trên vùng của A); rồi lặp lại
/// nguyên khung (không damage) và chỉ B đổi bóng. Mỗi khung: bộ vẽ có `R` (F ở khung đầu, C khi lặp lại, còn lại P) cho ảnh bằng
/// từng byte bộ vẽ cờ tắt (vẽ lại cả list từ đầu), hai bộ vẽ báo cùng damage, damage là một phần khung và phủ
/// mọi pixel đổi.
#[test]
fn shadow_damage_through_segments_and_r_matches_direct() {
    use crate::profile::{RenderPath, SceneTargetState};
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut on), Some(mut off)) = (renderer_with(true), renderer()) else {
        return;
    };
    // Canvas rộng để damage mỗi khung dưới `T_PARTIAL_PCT` (25 %) của đích: chuỗi damage lớn sẽ chuyển sang
    // đường D (`LargeDamageStreak`) và test không còn kiểm đường P.
    let size = Size::new(320.0, 200.0);
    let outer = BoxShadow::new(Point::new(3.0, 4.0), 3.0, Color::new(0.0, 0.0, 0.0, 0.5));
    let inner = BoxShadow::new(Point::new(0.0, 1.0), 1.0, Color::new(0.0, 0.0, 0.0, 0.4));
    let mut moved = outer;
    moved.sigma = 6.0;
    moved.offset = Point::new(-4.0, 2.5);
    let a1 = rect_at(20.0, 20.0, 30.0, 20.0, Color::rgb(0.9, 0.9, 0.95)).rounded(5.0);
    let a2 = rect_at(96.0, 60.0, 24.0, 16.0, Color::rgb(0.8, 0.3, 0.3)).rounded(3.0);
    let b = rect_at(44.0, 30.0, 40.0, 24.0, Color::rgb(0.2, 0.6, 0.9)).rounded(6.0);
    let b_shadow = BoxShadow::new(Point::new(-6.0, 4.0), 6.0, Color::new(0.1, 0.0, 0.2, 0.6));
    let arc = |shapes: Vec<RectPrimitive>| {
        let mut list = DisplayList::new();
        for s in shapes {
            list.push_rect(s);
        }
        Arc::new(list)
    };
    let a_first = arc(vec![a1.clone().with_shadow(outer)]);
    let a_shadow_only = arc(vec![a1.clone().with_shadow(moved)]);
    let a_added = arc(vec![
        a1.clone().with_shadow(moved),
        a2.clone().with_shadow(outer).with_inner_shadow(inner),
    ]);
    let a_removed = arc(vec![a1.clone().with_shadow(moved)]);
    let a_plain = arc(vec![a1.clone()]);
    let a_back = arc(vec![a1.clone().with_shadow(outer)]);
    let b_first = arc(vec![b.clone().with_shadow(b_shadow)]);
    let mut b_moved = b_shadow;
    b_moved.offset = Point::new(5.0, -3.0);
    let b_changed = arc(vec![b.clone().with_shadow(b_moved)]);
    let frames: [(&str, &Arc<DisplayList>, &Arc<DisplayList>); 8] = [
        ("đầu", &a_first, &b_first),
        ("chỉ bóng", &a_shadow_only, &b_first),
        ("thêm hình có bóng", &a_added, &b_first),
        ("bớt hình có bóng", &a_removed, &b_first),
        ("bóng → không bóng", &a_plain, &b_first),
        ("không bóng → bóng", &a_back, &b_first),
        ("lặp lại", &a_back, &b_first),
        ("chỉ B đổi bóng", &a_back, &b_changed),
    ];
    let mut previous: Option<Image> = None;
    for (at, a, b) in frames {
        let mut list = DisplayList::new();
        list.push_segment(SegmentPrimitive::new(SegmentKey(1), Arc::clone(a)));
        list.push_segment(SegmentPrimitive::new(SegmentKey(2), Arc::clone(b)));
        let image = on
            .render(&list, size, 1.0, BG, None)
            .unwrap_or_else(|e| panic!("{at}: {e}"));
        let stats = on.last_frame_stats();
        let path = match at {
            "đầu" => RenderPath::RetainedFull,
            "lặp lại" => RenderPath::RetainedCopyOnly,
            _ => RenderPath::RetainedPartial,
        };
        assert_eq!(
            (stats.render_path, stats.direct_reason, stats.scene_target),
            (Some(path), None, SceneTargetState::Valid),
            "{at}: đường của khung, với R Hợp lệ"
        );
        let direct = off
            .render(&list, size, 1.0, BG, None)
            .unwrap_or_else(|e| panic!("{at}: {e}"));
        assert_eq!(
            image.max_channel_diff(&direct),
            Some(0),
            "{at}: ảnh khác ảnh vẽ lại từ đầu"
        );
        let damage = off.last_damage();
        assert_eq!(
            on.last_damage(),
            damage,
            "{at}: hai bộ vẽ báo damage khác nhau"
        );
        if let Some(before) = &previous {
            let changed = changed_inside_damage(before, &image, &damage, at);
            assert!(damage.full.is_none(), "{at}: damage phải là một phần khung");
            if at == "lặp lại" {
                assert_eq!((changed, damage.px), (0, 0), "{at}: không đổi gì");
            } else {
                assert!(changed > 0, "{at}: khung phải đổi ảnh");
            }
        }
        previous = Some(image);
    }
}

/// Codex shadow-r1 #3 (d): hai hình đục có bóng chồng nhau (bóng ngoài của B rơi lên A, B có thêm bóng trong),
/// 4 scale: ghép trên CPU theo đúng thứ tự vẽ (bóng ngoài A → A → bóng ngoài B → B → bóng trong B,
/// premultiplied tuyến tính) so ảnh `<= 6/255`.
#[test]
fn overlapping_shadowed_shapes_match_the_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let (fill_a, fill_b) = (Color::rgb(0.95, 0.9, 0.3), Color::rgb(0.3, 0.7, 0.9));
    let outer_a = BoxShadow::css(2.0, 4.0, 8.0, 1.0, Color::new(0.0, 0.0, 0.0, 0.45));
    let outer_b = BoxShadow::new(Point::new(-3.0, 5.0), 4.0, Color::new(0.1, 0.0, 0.3, 0.6));
    let inner_b = BoxShadow::new(Point::new(0.0, 2.0), 1.5, Color::new(1.0, 1.0, 1.0, 0.6));
    let a = rect_at(10.0, 10.0, 40.0, 26.0, fill_a)
        .rounded(6.0)
        .with_shadow(outer_a);
    let b = rect_at(34.0, 24.0, 36.0, 24.0, fill_b)
        .rounded(8.0)
        .with_shadow(outer_b)
        .with_inner_shadow(inner_b);
    let mut list = DisplayList::new();
    list.push_rect(a.clone());
    list.push_rect(b.clone());
    let mut worst = 0;
    for scale in SCALES {
        let image = r
            .render(&list, Size::new(84.0, 64.0), scale, BG, None)
            .expect("render");
        assert_eq!(r.last_frame_stats().shadows, 3);
        let (w, h) = (image.width, image.height);
        let (sa, sb) = (shape_ref(&a, scale), shape_ref(&b, scale));
        let oa = outer_reference(&sa, &shadow_ref(&outer_a, scale), w, h, false);
        let ob = outer_reference(&sb, &shadow_ref(&outer_b, scale), w, h, false);
        let ib = inner_reference(&sb, &shadow_ref(&inner_b, scale), 0.0, w, h);
        let ma = cref::pixel_mask(&sa, w, h).expect("mặt nạ");
        let mb = cref::pixel_mask(&sb, w, h).expect("mặt nạ");
        let (pa, pb) = (
            premultiplied_linear(fill_a).expect("màu"),
            premultiplied_linear(fill_b).expect("màu"),
        );
        let bg = premultiplied_linear(BG).expect("nền");
        let over = |dst: [f64; 4], src: [f64; 4]| {
            std::array::from_fn(|c| src[c] + dst[c] * (1.0 - src[3]))
        };
        let rgba = (0..(w * h) as usize)
            .map(|k| {
                let mut px = over(bg, oa.rgba[k]);
                px = over(px, pa.map(|v| v * ma.values[k]));
                px = over(px, ob.rgba[k]);
                px = over(px, pb.map(|v| v * mb.values[k]));
                over(px, ib.rgba[k])
            })
            .collect();
        let reference = RefImage {
            width: w,
            height: h,
            rgba,
        };
        let label = format!("overlap scale {scale}");
        worst = worst.max(check(&image, &reference, ROUND_TOLERANCE, &label));
    }
    eprintln!("MEASURED overlap tối đa: {worst}/255");
}

/// So ảnh GPU vẽ trên ĐÍCH TRONG SUỐT (nền xoá alpha 0) với tham chiếu, theo quy ước đọc ảnh của engine:
/// `offscreen::Image` là sRGB 8 bit, alpha THẲNG; bên trong là premultiplied tuyến tính mã hoá sRGB 8 bit, đổi
/// sang alpha thẳng ở biên (`premultiplied_to_straight`: giải mã, chia alpha, mã hoá). Tham chiếu mã hoá bằng
/// `encode_srgb8(.., None)` (alpha thẳng, không nền). Alpha so ở MỌI pixel; RGB chỉ ở pixel có alpha kỳ vọng
/// `>= 64/255` (`a >= 0,25`, kế hoạch 2.6): RGB thẳng là mã premultiplied 8 bit chia `a`, sai số lượng tử hoá bị
/// phóng khi `a` nhỏ nên dưới ngưỡng đó không có nghĩa ở dung sai này. Trả (lệch lớn nhất, số pixel đã so RGB).
fn check_transparent(
    image: &Image,
    reference: &RefImage,
    tolerance: u8,
    label: &str,
) -> (u8, usize) {
    assert_eq!(
        (image.width, image.height),
        (reference.width, reference.height),
        "{label}: kích thước"
    );
    let expected = cref::encode_srgb8(reference, None).expect("mã hoá tham chiếu");
    let w = image.width as usize;
    let (mut worst, mut rgb_pixels) = (0u8, 0usize);
    for (k, (got, want)) in image
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(expected.as_chunks::<4>().0)
        .enumerate()
    {
        let first = if want[3] >= 64 {
            rgb_pixels += 1;
            0
        } else {
            3
        };
        for c in first..4 {
            let diff = got[c].abs_diff(want[c]);
            worst = worst.max(diff);
            assert!(
                diff <= tolerance,
                "{label}: pixel ({}, {}) kênh {c} lệch {diff}/255 > {tolerance}: thật {got:?}, kỳ vọng {want:?}",
                k % w,
                k / w
            );
        }
    }
    eprintln!("MEASURED {label}: {worst}/255 ({rgb_pixels} pixel so RGB)");
    (worst, rgb_pixels)
}

/// Codex shadow-r2 #3 (kế hoạch 2.6): bóng trên đích trong suốt (nền xoá alpha 0), màu bóng có RGB khác 0 và
/// alpha bán trong suốt (0,5; 0,25), hình trong suốt nên chỉ bóng tạo alpha: bóng ngoài (bo góc), bóng trong (bo
/// góc), hai bóng ngoài chồng nhau (rect sắc; B vẽ sau A, vùng chồng có alpha 0,625 và RGB trộn), 4 scale. So
/// từng kênh RGB (alpha thẳng sau đọc ảnh, ở pixel `a >= 0,25`) và alpha (mọi pixel) với CPU-REF sau lượng tử
/// hoá: `<= 6/255` (bo góc, trần Q3), `<= 3/255` (rect sắc, lời giải đóng). Đột biến: bỏ nhân premultiply (RGB
/// thẳng thành `c / a`) hoặc sai kênh alpha ⇒ test đỏ.
#[test]
fn shadows_on_a_transparent_target_match_rgb_and_alpha() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let warm = Color::new(0.9, 0.35, 0.1, 0.5);
    let cool = Color::new(0.1, 0.45, 0.85, 0.25);
    let outer = BoxShadow::new(Point::new(3.0, 4.0), 4.0, warm).with_spread(1.0);
    let inner = BoxShadow::new(Point::new(2.0, 3.0), 3.0, warm).with_spread(2.0);
    let shadow_a = BoxShadow::new(Point::new(4.0, 4.0), 3.0, warm);
    let shadow_b = BoxShadow::new(Point::new(-3.0, 4.0), 3.0, cool);
    let (mut worst, mut rgb_pixels) = (0u8, 0usize);
    let mut tally = |(diff, n): (u8, usize)| {
        worst = worst.max(diff);
        rgb_pixels += n;
    };
    for scale in SCALES {
        // Bóng ngoài của hình bo góc trong suốt.
        let shape = rect_at(14.0, 12.0, 36.0, 24.0, CLEAR)
            .rounded(6.0)
            .with_shadow(outer);
        let image = r
            .render(
                &single(shape.clone()),
                Size::new(68.0, 56.0),
                scale,
                CLEAR,
                None,
            )
            .expect("render");
        assert_eq!(r.last_frame_stats().shadows, 1);
        let reference = outer_reference(
            &shape_ref(&shape, scale),
            &shadow_ref(&outer, scale),
            image.width,
            image.height,
            false,
        );
        tally(check_transparent(
            &image,
            &reference,
            ROUND_TOLERANCE,
            &format!("transparent outer scale {scale}"),
        ));
        // Bóng trong: ngoài hình alpha 0.
        let shape = rect_at(8.0, 8.0, 40.0, 28.0, CLEAR)
            .rounded(6.0)
            .with_inner_shadow(inner);
        let image = r
            .render(
                &single(shape.clone()),
                Size::new(56.0, 44.0),
                scale,
                CLEAR,
                None,
            )
            .expect("render");
        assert_eq!(r.last_frame_stats().shadows, 1);
        let reference = inner_reference(
            &shape_ref(&shape, scale),
            &shadow_ref(&inner, scale),
            0.0,
            image.width,
            image.height,
        );
        tally(check_transparent(
            &image,
            &reference,
            ROUND_TOLERANCE,
            &format!("transparent inner scale {scale}"),
        ));
        // Hai bóng ngoài chồng nhau (rect sắc): ghép premultiplied theo thứ tự vẽ, B trên A.
        let a = rect_at(10.0, 10.0, 26.0, 18.0, CLEAR).with_shadow(shadow_a);
        let b = rect_at(26.0, 20.0, 26.0, 18.0, CLEAR).with_shadow(shadow_b);
        let mut list = DisplayList::new();
        list.push_rect(a.clone());
        list.push_rect(b.clone());
        let image = r
            .render(&list, Size::new(64.0, 56.0), scale, CLEAR, None)
            .expect("render");
        assert_eq!(r.last_frame_stats().shadows, 2);
        let (w, h) = (image.width, image.height);
        let oa = outer_reference(
            &shape_ref(&a, scale),
            &shadow_ref(&shadow_a, scale),
            w,
            h,
            true,
        );
        let ob = outer_reference(
            &shape_ref(&b, scale),
            &shadow_ref(&shadow_b, scale),
            w,
            h,
            true,
        );
        let rgba = oa
            .rgba
            .iter()
            .zip(&ob.rgba)
            .map(|(under, over)| std::array::from_fn(|c| over[c] + under[c] * (1.0 - over[3])))
            .collect();
        let reference = RefImage {
            width: w,
            height: h,
            rgba,
        };
        tally(check_transparent(
            &image,
            &reference,
            SHARP_TOLERANCE,
            &format!("transparent overlap scale {scale}"),
        ));
    }
    eprintln!("MEASURED transparent tối đa: {worst}/255, {rgb_pixels} pixel so RGB");
    assert!(
        rgb_pixels >= 1_000,
        "quá ít pixel a >= 0,25 để so RGB: {rgb_pixels}"
    );
}

// ------------------------------------------------------------------------------------------ Codex shadow-r1

/// Gradient tuyến tính `n` stop (bảng riêng mỗi lần gọi: không dedupe), ngang 12..42 dp.
fn linear(n: usize, seed: usize) -> LinearGradient {
    let stops = (0..n)
        .map(|s| {
            let f = s as f32 / (n - 1) as f32;
            GradientStop::new(f, Color::rgb(f, (seed % 7) as f32 / 6.0, 1.0 - f))
        })
        .collect();
    LinearGradient::new(
        Point::new(12.0, 0.0),
        Point::new(42.0, 0.0),
        stops,
        Spread::Clamp,
    )
    .expect("gradient")
}

/// Byte paint của gradient `n` stop: `16 + 20n`.
const fn paint_bytes(n: u64) -> u64 {
    16 + 20 * n
}

/// Byte ảnh đọc về (CPU) của canvas 64 × 40 dp ở scale 1.
const PIXELS_64X40: u64 = 64 * 40 * 4;

/// Codex shadow-r1 #1, device không hỗ trợ gradient: gradient chắc chắn lùi về `fill`, nên nhu cầu chung của
/// hình có bóng chỉ là quad + hai bóng (không byte paint). Ngân sách CPU vừa đúng 64 + 2 · 96 B ⇒ hai bóng vẫn
/// vẽ (`shadows` 2), gradient lùi (`effects_skipped` +1, lý do `Unsupported`), ảnh bằng cùng list không gradient
/// trên cùng device. Thiếu 1 byte ⇒ bỏ bóng trước (P-7): `effects_skipped` +3 (2 bóng + gradient), ảnh bằng
/// hình không gradient không bóng. Có và không có `R`.
#[test]
fn unsupported_gradient_does_not_reserve_paint_bytes_for_shadows() {
    let _watchdog = crate::gpu::test_watchdog();
    for retained in [false, true] {
        OffscreenRenderer::request_no_storage_buffers(true);
        let limited = renderer_with(retained);
        OffscreenRenderer::request_no_storage_buffers(false);
        let Some(mut r) = limited else {
            return;
        };
        let size = Size::new(64.0, 40.0);
        let (plain, shadowed) = shadowed_scene();
        let with_shadows = r
            .render(&single(shadowed.clone()), size, 1.0, BG, None)
            .expect("render");
        let without = r
            .render(&single(plain), size, 1.0, BG, None)
            .expect("render");
        let list = single(shadowed.with_paint(linear(4, 0)));
        for (budget, image_expected, frame, delta) in [
            (PIXELS_64X40 + 64 + 2 * 96, &with_shadows, (2, 1), (1, 0)),
            (PIXELS_64X40 + 64 + 2 * 96 - 1, &without, (0, 3), (3, 2)),
        ] {
            let at = format!("R {retained} ngân sách {budget}");
            r.set_budget(ResourceBudget::new(1 << 30, budget));
            let before = r.resource_stats().diagnostics;
            let unsupported = r.gpu.paint_fallbacks(PaintFallback::Unsupported);
            let shadow_fallbacks = r.gpu.shadow_budget_fallbacks();
            let image = r
                .render(&list, size, 1.0, BG, None)
                .expect("lùi không phải lỗi");
            assert_eq!(image.max_channel_diff(image_expected), Some(0), "{at}");
            let stats = r.last_frame_stats();
            assert_eq!((stats.shadows, stats.effects_skipped), frame, "{at}");
            let after = r.resource_stats().diagnostics;
            assert_eq!(
                (
                    after.effects_skipped - before.effects_skipped,
                    after.over_budget - before.over_budget,
                    after.rects_dropped - before.rects_dropped,
                ),
                (delta.0, 0, 0),
                "{at}"
            );
            assert_eq!(
                (
                    r.gpu.paint_fallbacks(PaintFallback::Unsupported) - unsupported,
                    r.gpu.shadow_budget_fallbacks() - shadow_fallbacks,
                ),
                (1, delta.1),
                "{at}"
            );
            assert_eq!(r.gpu.paint_fallbacks(PaintFallback::Budget), 0, "{at}");
        }
    }
}

/// Codex shadow-r1 #1, trần stop của khung: 2.048 gradient 32 stop (bảng riêng, hình 1 × 1 dp) dùng đúng trần
/// 65.536 stop, nên gradient 4 stop của hình có bóng chắc chắn lùi (`FrameStopCap`). Ngân sách CPU vừa đúng
/// phần của 2.048 hình (64 + 656 B mỗi hình) + 64 + 2 · 96 B ⇒ hai bóng vẫn vẽ, ảnh bằng cùng list mà hình đó
/// không gradient; thiếu 1 byte ⇒ bỏ hai bóng trước, hình vẫn vẽ bằng `fill`.
#[test]
fn stop_capped_gradient_does_not_reserve_paint_bytes_for_shadows() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let size = Size::new(64.0, 40.0);
    let (plain, shadowed) = shadowed_scene();
    let fillers: Vec<RectPrimitive> = (0..2_048)
        .map(|i| rect_at(0.0, 0.0, 1.0, 1.0, CLEAR).with_paint(linear(32, i)))
        .collect();
    let with = |last: RectPrimitive| {
        let mut list = DisplayList::new();
        for s in &fillers {
            list.push_rect(s.clone());
        }
        list.push_rect(last);
        list
    };
    let with_shadows = r
        .render(&with(shadowed.clone()), size, 1.0, BG, None)
        .expect("render");
    let without = r.render(&with(plain), size, 1.0, BG, None).expect("render");
    assert_eq!(r.gpu.paint_fallbacks(PaintFallback::FrameStopCap), 0);
    let list = with(shadowed.with_paint(linear(4, 0)));
    let fillers_bytes = 2_048 * (64 + paint_bytes(32));
    for (budget, image_expected, frame, skipped) in [
        (
            PIXELS_64X40 + fillers_bytes + 64 + 2 * 96,
            &with_shadows,
            (2, 1),
            1,
        ),
        (
            PIXELS_64X40 + fillers_bytes + 64 + 2 * 96 - 1,
            &without,
            (0, 3),
            3,
        ),
    ] {
        let at = format!("ngân sách {budget}");
        r.set_budget(ResourceBudget::new(1 << 30, budget));
        let before = r.resource_stats().diagnostics;
        let capped = r.gpu.paint_fallbacks(PaintFallback::FrameStopCap);
        let image = r
            .render(&list, size, 1.0, BG, None)
            .expect("lùi không phải lỗi");
        assert_eq!(image.max_channel_diff(image_expected), Some(0), "{at}");
        let stats = r.last_frame_stats();
        assert_eq!((stats.shadows, stats.effects_skipped), frame, "{at}");
        let after = r.resource_stats().diagnostics;
        assert_eq!(
            (
                after.effects_skipped - before.effects_skipped,
                after.over_budget - before.over_budget,
                after.rects_dropped - before.rects_dropped,
            ),
            (skipped, 0, 0),
            "{at}"
        );
        assert_eq!(
            r.gpu.paint_fallbacks(PaintFallback::FrameStopCap) - capped,
            1,
            "{at}"
        );
        assert_eq!(r.gpu.paint_fallbacks(PaintFallback::Budget), 0, "{at}");
    }
}

/// Codex shadow-r1 #3 (a), thang lùi P-7 ở ngân sách sát mép (device hỗ trợ gradient, gradient 4 stop = 96 B
/// paint): đủ cả ⇒ hai bóng + gradient; thiếu 1 byte cho cả ba ⇒ bỏ hai bóng TRƯỚC, gradient vẫn vẽ; thiếu 1
/// byte cho quad + paint ⇒ bỏ bóng, gradient lùi về `fill` (`Budget`); thiếu 1 byte cho quad ⇒ bỏ bóng, bỏ
/// hình (`rects_dropped`, `over_budget`; gradient không đếm `effects_skipped`; `render` trả `Error::Budget` như
/// mọi khung bỏ primitive). Mỗi bậc còn ảnh: ảnh bằng ảnh vẽ với ngân sách mặc định của đúng list kết quả; mọi
/// bậc: bộ đếm cụ thể.
#[test]
fn shadow_then_paint_fallback_order_at_the_budget_edge() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let size = Size::new(64.0, 40.0);
    let (plain, shadowed) = shadowed_scene();
    let gradient = linear(4, 0);
    let render = |r: &mut OffscreenRenderer, list: &DisplayList| {
        r.render(list, size, 1.0, BG, None).expect("render")
    };
    let full = single(shadowed.clone().with_paint(gradient.clone()));
    let expected_full = render(&mut r, &full);
    let expected_gradient = render(&mut r, &single(plain.clone().with_paint(gradient)));
    let expected_fill = render(&mut r, &single(plain));
    assert_ne!(expected_gradient.max_channel_diff(&expected_fill), Some(0));
    let all = 64 + paint_bytes(4) + 2 * 96;
    // (chỗ instance, ảnh (`None`: khung bỏ hình, `Error::Budget`), effects_skipped của khung, (Δ bóng lùi,
    // Δ `Budget`, Δ rects_dropped, Δ over_budget)).
    let steps = [
        (all, Some(&expected_full), 0, (0, 0, 0, 0)),
        (all - 1, Some(&expected_gradient), 2, (2, 0, 0, 0)),
        (
            64 + paint_bytes(4) - 1,
            Some(&expected_fill),
            3,
            (2, 1, 0, 0),
        ),
        (64 - 1, None, 2, (2, 0, 1, 1)),
    ];
    for (instance, image_expected, skipped, delta) in steps {
        let at = format!("chỗ instance {instance}");
        r.set_budget(ResourceBudget::new(1 << 30, PIXELS_64X40 + instance));
        let before = r.resource_stats().diagnostics;
        let (shadow_fallbacks, budget) = (
            r.gpu.shadow_budget_fallbacks(),
            r.gpu.paint_fallbacks(PaintFallback::Budget),
        );
        let result = r.render(&full, size, 1.0, BG, None);
        match image_expected {
            Some(expected) => {
                let image = result.unwrap_or_else(|e| panic!("{at}: lùi không phải lỗi: {e}"));
                assert_eq!(image.max_channel_diff(expected), Some(0), "{at}");
                let stats = r.last_frame_stats();
                let shadows = if instance == all { 2 } else { 0 };
                assert_eq!(
                    (stats.shadows, stats.effects_skipped),
                    (shadows, skipped),
                    "{at}"
                );
            }
            None => assert!(
                matches!(result, Err(Error::Budget(_))),
                "{at}: bỏ hình phải là Error::Budget"
            ),
        }
        let after = r.resource_stats().diagnostics;
        assert_eq!(
            (
                r.gpu.shadow_budget_fallbacks() - shadow_fallbacks,
                r.gpu.paint_fallbacks(PaintFallback::Budget) - budget,
                after.rects_dropped - before.rects_dropped,
                after.over_budget - before.over_budget,
            ),
            delta,
            "{at}"
        );
        assert_eq!(
            after.effects_skipped - before.effects_skipped,
            skipped,
            "{at}"
        );
    }
}

/// Thiếu CPU cho gradient hoặc bóng nhưng quad vẫn vừa: lần thử cấu hình lớn không được thả `R`.
#[test]
fn cpu_short_rect_effect_keeps_retained_target() {
    use crate::gpu::admit_log::Step;

    let _watchdog = crate::gpu::test_watchdog();
    for with_shadow in [false, true] {
        let Some(mut r) = renderer_with(true) else {
            return;
        };
        let size = Size::new(64.0, 40.0);
        let (plain, shadowed) = shadowed_scene();
        r.render(&single(plain.clone()), size, 1.0, BG, None)
            .expect("render");
        assert_eq!(r.scene_ledger(), (Some(PIXELS_64X40), true));
        let held = r.resource_stats().gpu_bytes_held;
        r.set_budget(ResourceBudget::new(
            held + 2 * PIXELS_64X40 + 64,
            PIXELS_64X40 + 64,
        ));
        let shape = if with_shadow {
            shadowed
        } else {
            plain.with_paint(linear(4, 0))
        };
        let before = r.resource_stats().diagnostics;
        let paint_before = r.gpu.paint_fallbacks(PaintFallback::Budget);
        let shadow_before = r.gpu.shadow_budget_fallbacks();
        admit_log::start();
        let result = r.render(&single(shape), size, 1.0, BG, None);
        let log = admit_log::take();
        result.expect("quad vừa, hiệu ứng lùi");
        assert!(
            log.first(|s| s == Step::Shed).is_none(),
            "không được thả R: {:?}",
            log.steps
        );
        assert_eq!(r.scene_ledger().0, Some(PIXELS_64X40));
        let after = r.resource_stats().diagnostics;
        assert_eq!(after.rects_dropped - before.rects_dropped, 0);
        assert_eq!(after.over_budget - before.over_budget, 0);
        if with_shadow {
            assert_eq!(r.gpu.shadow_budget_fallbacks() - shadow_before, 2);
        } else {
            assert_eq!(
                r.gpu.paint_fallbacks(PaintFallback::Budget) - paint_before,
                1
            );
        }
    }
}

/// Codex shadow-r1 #3 (c): `R` bị thả trong phép nhận chỗ của bóng. Trần GPU = phần giữ (gồm `R`) + đích + buffer
/// đọc về + 64 + 2 · 96 − 1 B: khi giữ `R` quad của hình vừa nhưng quad + hai bóng thì không; thả `R` (10.240 B)
/// thì vừa. Phép nhận chỗ của hình có bóng thả `R` TRƯỚC (nhật ký: `Shed`, không `Deny(Rect)`, không bước nào
/// vượt trần), hai bóng vẫn vẽ (`shadows` 2, không lùi, không bỏ), ảnh bằng ảnh bộ vẽ cờ tắt, `R` không còn
/// trong sổ.
#[test]
fn shadow_admission_sheds_r_first() {
    use crate::gpu::admit_log::Step;
    let _watchdog = crate::gpu::test_watchdog();
    let (Some(mut on), Some(mut off)) = (renderer_with(true), renderer()) else {
        return;
    };
    let size = Size::new(64.0, 40.0);
    let (plain, shadowed) = shadowed_scene();
    on.render(&single(plain), size, 1.0, BG, None)
        .expect("render");
    assert_eq!(
        on.scene_ledger(),
        (Some(PIXELS_64X40), true),
        "R phải Hợp lệ"
    );
    let held = on.resource_stats().gpu_bytes_held;
    on.set_budget(ResourceBudget::new(
        held + 2 * PIXELS_64X40 + 64 + 2 * 96 - 1,
        1 << 30,
    ));
    let before = on.resource_stats().diagnostics;
    let shadow_fallbacks = on.gpu.shadow_budget_fallbacks();
    let list = single(shadowed);
    admit_log::start();
    let image = on.render(&list, size, 1.0, BG, None);
    let log = admit_log::take();
    let image = image.expect("render");
    let expected = off.render(&list, size, 1.0, BG, None).expect("render");
    assert_eq!(image.max_channel_diff(&expected), Some(0));
    assert!(
        log.first(|s| s == Step::Shed).is_some(),
        "R phải bị thả: {:?}",
        log.steps
    );
    assert_eq!(
        log.count(|s| s == Step::Deny(AdmitItem::Rect)),
        0,
        "không bỏ gì: {:?}",
        log.steps
    );
    assert_eq!(log.over, 0, "không bước nào vượt trần: {:?}", log.steps);
    let stats = on.last_frame_stats();
    assert_eq!((stats.shadows, stats.effects_skipped), (2, 0));
    let after = on.resource_stats().diagnostics;
    assert_eq!(
        (
            after.effects_skipped,
            after.rects_dropped,
            after.over_budget
        ),
        (
            before.effects_skipped,
            before.rects_dropped,
            before.over_budget
        )
    );
    assert_eq!(on.gpu.shadow_budget_fallbacks(), shadow_fallbacks);
    assert_eq!(on.scene_ledger(), (Some(0), false), "R phải bị thả");
}

/// Codex shadow-r1 #2 (GPU): spread hữu hạn rất lớn (1e30, `f32::MAX / 2`, `f32::MAX` dp; ở scale 2 tích
/// `spread × scale` hay `2 · spread` tràn `f32`) bị kẹp về `±2^14` px (miền số của `gpu::shadow::plan_shadow`) nên
/// vẽ như spread lớn bình thường trên đích nhỏ này, trên hình thường và hình
/// hẹp (rộng 1 dp), hình trong suốt: bóng ngoài phủ kín đích ngoài hình (so CPU-REF `màu · (1 − M_S)`); bóng
/// trong lỗ rỗng tô kín hình (so CPU-REF `màu · M_S`); bóng trong spread âm lớn và bóng ngoài spread âm lớn
/// không để lại gì. Mọi spread rất lớn cho cùng một ảnh (`Some(0)`), lệch spread lớn bình thường `<= 1/255`.
/// Bỏ kẹp (đột biến) ⇒ hình học tràn: test đỏ.
#[test]
fn huge_spread_draws_like_a_large_spread() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let size = Size::new(48.0, 36.0);
    let color = Color::new(0.1, 0.2, 0.5, 0.6);
    let shapes = [
        rect_at(10.0, 8.0, 26.0, 18.0, CLEAR).rounded(5.0),
        rect_at(20.0, 6.0, 1.0, 22.0, CLEAR).rounded(0.5),
    ];
    let mut worst = 0;
    for shape in shapes {
        for scale in [1.0, 2.0] {
            let draw = |r: &mut OffscreenRenderer, spread: f32, inner: bool| {
                let shadow = BoxShadow::new(Point::new(2.0, 3.0), 3.0, color).with_spread(spread);
                let s = if inner {
                    shape.clone().with_inner_shadow(shadow)
                } else {
                    shape.clone().with_shadow(shadow)
                };
                let image = r.render(&single(s), size, scale, BG, None).expect("render");
                (image, r.last_frame_stats().shadows)
            };
            let plain = r
                .render(&single(shape.clone()), size, scale, BG, None)
                .expect("render");
            for (inner, sign, normal) in
                [(false, 1.0, 200.0), (true, 1.0, 30.0), (true, -1.0, -200.0)]
            {
                let at = format!(
                    "{shape:?} scale {scale} {} spread {sign}·lớn",
                    if inner { "trong" } else { "ngoài" }
                );
                let (normal_image, count) = draw(&mut r, normal, inner);
                assert_eq!(count, 1, "{at}: spread {normal}");
                let mut first: Option<Image> = None;
                for huge in [1e30, f32::MAX / 2.0, f32::MAX] {
                    let (image, count) = draw(&mut r, sign * huge, inner);
                    assert_eq!(count, 1, "{at}: spread {huge} không được bỏ");
                    if let Some(first) = &first {
                        assert_eq!(image.max_channel_diff(first), Some(0), "{at}: {huge}");
                    }
                    let diff = image.max_channel_diff(&normal_image).expect("cùng cỡ");
                    assert!(diff <= 1, "{at}: {huge} lệch spread {normal} {diff}/255");
                    worst = worst.max(diff);
                    first.get_or_insert(image);
                }
                let first = first.expect("ảnh");
                let (w, h) = (first.width, first.height);
                let mask = cref::pixel_mask(&shape_ref(&shape, scale), w, h).expect("mặt nạ");
                let tint = premultiplied_linear(color).expect("màu");
                if sign < 0.0 {
                    let diff = first.max_channel_diff(&plain).expect("cùng cỡ");
                    assert!(
                        diff <= 1,
                        "{at}: lỗ phủ kín phải không để lại gì, lệch {diff}/255"
                    );
                } else {
                    let coverage = mask.values.iter().map(|m| if inner { *m } else { 1.0 - m });
                    let reference = tinted(tint, coverage, w, h);
                    check(&first, &reference, ROUND_TOLERANCE, &at);
                }
            }
            // Bóng ngoài spread âm rất lớn: hình bóng rỗng ⇒ bỏ, như spread âm thường.
            for huge in [-1e30, -f32::MAX / 2.0, -f32::MAX] {
                let (image, count) = draw(&mut r, huge, false);
                assert_eq!(count, 0, "bóng ngoài spread {huge}");
                assert_eq!(
                    image.max_channel_diff(&plain),
                    Some(0),
                    "bóng ngoài spread {huge}"
                );
            }
        }
    }
    eprintln!("MEASURED spread rất lớn vs spread lớn thường: {worst}/255");
}

/// Miền số (Codex shadow-r3 quy tắc A, cận `±2^15` px sau r4): hình ngoài miền ở scale của lần vẽ ⇒ bóng ngoài và bóng
/// trong của nó bị bỏ, mỗi bóng `effects_skipped` +1 (`FrameStats` của lần thử và `Diagnostics`), `shadows` 0, không
/// phải lùi vì ngân sách (`shadow_budget_fallbacks` không đổi), `render` `Ok`, ảnh bằng cùng list không bóng. Cùng hình
/// ở scale 1 nằm trong miền: bóng được xét bình thường (ngoài clip ⇒ culling), không đếm.
#[test]
fn shapes_outside_the_domain_skip_their_shadows_and_count() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let size = Size::new(48.0, 36.0);
    let shadow = BoxShadow::new(Point::new(2.0, 3.0), 3.0, Color::new(0.0, 0.0, 0.0, 0.5));
    let visible = rect_at(10.0, 8.0, 20.0, 14.0, Color::rgb(0.2, 0.5, 0.9)).rounded(3.0);
    // `2^14 − 10` dp ở scale 2 là `2^15 − 20` px: biên phải `2^15 + 20` px vượt miền. Ở scale 1 cùng hình (biên phải
    // `2^14 + 10` px) nằm trong miền.
    let far = rect_at(16_374.0, 4.0, 20.0, 14.0, Color::rgb(0.9, 0.2, 0.1));
    let build = |shadows: bool| {
        let mut list = DisplayList::new();
        list.push_rect(visible.clone());
        list.push_rect(if shadows {
            far.clone().with_shadow(shadow).with_inner_shadow(shadow)
        } else {
            far.clone()
        });
        list
    };
    let fallbacks = r.gpu.shadow_budget_fallbacks();
    for (scale, counted) in [(2.0, 2), (1.0, 0)] {
        let plain = r
            .render(&build(false), size, scale, BG, None)
            .expect("render");
        let before = r.resource_stats().diagnostics.effects_skipped;
        let image = r
            .render(&build(true), size, scale, BG, None)
            .expect("hình ngoài miền không phải lỗi");
        let stats = r.last_frame_stats();
        assert_eq!(
            (stats.shadows, stats.effects_skipped),
            (0, counted),
            "scale {scale}"
        );
        assert_eq!(
            r.resource_stats().diagnostics.effects_skipped - before,
            counted,
            "scale {scale}"
        );
        assert_eq!(image.max_channel_diff(&plain), Some(0), "scale {scale}");
    }
    assert_eq!(r.gpu.shadow_budget_fallbacks(), fallbacks);
}

/// Codex shadow-r4 (e), GPU: hình lớn ở cận miền mới có mép (của hình bóng/lỗ) gần cạnh `x = 0` của đích, scale 1, đích
/// 48 × 36, hình trong suốt: ảnh GPU (lavapipe) so CPU-REF tính trên hình học `f64` chính xác của tham số (không qua bộ
/// mã hoá), `<= 3/255` với rect sắc, `<= 6/255` với rect bo góc. Các ca: (1) đúng ca Codex ở cận mới: hình `x = −2^15`,
/// rộng `2^15` (mép phải ở 0), `offset = (0,5; 2)`, σ 0, 0,25, 1 px (mép bóng ở 0,5: mất offset khi mã hoá thì cột 0
/// lệch cỡ nửa màu bóng); (2) offset đúng cận kẹp `2^14`: hình mép phải ở `−2^14 + 10,5`, bóng dời về `10,5`; (3)
/// spread đúng cận `2^14`: mép bóng ở `10,5` (góc bóng bo bán kính `2^14`); (4) trục y: hình `y = −2^15 + 10`, cao
/// `2^15`, mép dưới ở 10; (5) rect bo góc rộng `2^15`, mép phải ở 20, bán kính 8, bóng ngoài và bóng trong, σ 0,25 và 1
/// px.
#[test]
fn large_shapes_at_the_domain_edge_match_the_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let size = Size::new(48.0, 36.0);
    let black = Color::new(0.0, 0.0, 0.0, 0.8);
    let p15 = 32_768.0_f32;
    let p14 = 16_384.0_f32;
    let edge_at_zero = rect_at(-p15, 6.0, p15, 20.0, CLEAR);
    let rounded = rect_at(-p15 + 20.0, 8.0, p15, 20.0, CLEAR).rounded(8.0);
    // (hình, bóng, bóng trong?, hình bóng sắc dùng lời giải đóng?, dung sai, nhãn)
    let mut cases: Vec<(RectPrimitive, BoxShadow, bool, bool, u8, String)> = Vec::new();
    for sigma in [0.0, 0.25, 1.0] {
        cases.push((
            edge_at_zero.clone(),
            BoxShadow::new(Point::new(0.5, 2.0), sigma, black),
            false,
            sigma > 0.0,
            SHARP_TOLERANCE,
            format!("(1) Codex r4 ở cận mới, σ {sigma}"),
        ));
    }
    cases.push((
        rect_at(-p15, 6.0, p14 + 10.5, 20.0, CLEAR),
        BoxShadow::new(Point::new(p14, 2.0), 1.0, black),
        false,
        true,
        SHARP_TOLERANCE,
        "(2) offset 2^14".to_string(),
    ));
    cases.push((
        rect_at(-p15, 10.0, p14 + 10.5, 16.0, CLEAR),
        BoxShadow::new(Point::new(0.0, 0.0), 1.0, black).with_spread(p14),
        false,
        // Hình sắc có spread > 0: góc bóng bo bán kính spread (`2^14`), nên so tham chiếu số của rect bo góc.
        false,
        ROUND_TOLERANCE,
        "(3) spread 2^14".to_string(),
    ));
    cases.push((
        rect_at(6.0, -p15 + 10.0, 20.0, p15, CLEAR),
        BoxShadow::new(Point::new(2.0, 0.5), 1.0, black),
        false,
        true,
        SHARP_TOLERANCE,
        "(4) trục y".to_string(),
    ));
    for sigma in [0.25, 1.0] {
        for inner in [false, true] {
            cases.push((
                rounded.clone(),
                BoxShadow::new(Point::new(0.5, 2.0), sigma, black),
                inner,
                false,
                ROUND_TOLERANCE,
                format!("(5) bo góc σ {sigma} trong {inner}"),
            ));
        }
    }
    let mut worst = 0;
    for (shape, shadow, inner, closed, tolerance, label) in cases {
        let drawn = if inner {
            shape.clone().with_inner_shadow(shadow)
        } else {
            shape.clone().with_shadow(shadow)
        };
        let image = r
            .render(&single(drawn), size, 1.0, BG, None)
            .expect("render");
        let stats = r.last_frame_stats();
        assert_eq!((stats.shadows, stats.effects_skipped), (1, 0), "{label}");
        let (s, sh) = (shape_ref(&shape, 1.0), shadow_ref(&shadow, 1.0));
        let reference = if inner {
            inner_reference(&s, &sh, 0.0, image.width, image.height)
        } else {
            outer_reference(&s, &sh, image.width, image.height, closed)
        };
        worst = worst.max(check(&image, &reference, tolerance, &label));
    }
    eprintln!("MEASURED hình lớn ở cận miền: tối đa {worst}/255");
}
