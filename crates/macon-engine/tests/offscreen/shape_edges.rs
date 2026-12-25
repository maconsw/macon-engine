//! Mép của hình chữ nhật rỗng và hình rất dài, và clip rất lớn (issue #236, #237, #238). Module con của
//! `tests/offscreen.rs` (tệp đã có trong danh sách test GPU của CI).
//!
//! Kỳ vọng ở đây KHÔNG tính lại công thức độ phủ của shader (tham chiếu CPU của `paint.rs` chép đúng công thức đó nên
//! không thấy các lỗi này): hoặc là màu suy thẳng từ hình học (pixel nằm trọn trong hình thì đục, nằm trọn ngoài thì là
//! nền), hoặc là ảnh của một cảnh khác phải trông y hệt (list rỗng, hình ngắn hơn cùng mép).

use macon_engine::display_list::{ClipGroup, ClipShape, DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::effect::BoxShadow;
use macon_engine::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};
use macon_engine::offscreen::{Image, OffscreenRenderer};

use crate::common::{self, renderer};

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const RED: Color = Color::rgb(1.0, 0.0, 0.0);
/// Đích 100 × 300 px.
const TARGET: (u32, u32) = (100, 300);

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn one(shape: RectPrimitive) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(shape);
    list
}

/// Gradient đen sang đen: đi đường `paint_rect.wgsl`, ảnh phải như màu đen đặc.
fn black_gradient() -> Paint {
    let stops = vec![
        GradientStop::new(0.0, Color::BLACK),
        GradientStop::new(1.0, Color::BLACK),
    ];
    Paint::Linear(
        LinearGradient::new(
            Point::new(0.0, 0.0),
            Point::new(50.0, 30.0),
            stops,
            Spread::Clamp,
        )
        .expect("gradient"),
    )
}

/// Vẽ lên nền trắng, đích đúng [`TARGET`] pixel ở `scale` là luỹ thừa của 2.
fn draw(r: &mut OffscreenRenderer, list: &DisplayList, scale: f32) -> Image {
    let size = Size::new(TARGET.0 as f32 / scale, TARGET.1 as f32 / scale);
    let image = r
        .render(list, size, scale, Color::WHITE, None)
        .expect("render");
    assert_eq!((image.width, image.height), TARGET, "scale {scale}");
    image
}

/// Một pixel `(x, y, màu)`.
type Pixel = (u32, u32, [u8; 4]);

/// Số pixel mà `ok(x, y, pixel)` sai, và ca đầu tiên.
fn wrong_pixels(image: &Image, ok: impl Fn(u32, u32, [u8; 4]) -> bool) -> Option<(usize, Pixel)> {
    let mut wrong = (0..image.height)
        .flat_map(|y| (0..image.width).map(move |x| (x, y)))
        .map(|(x, y)| (x, y, image.pixel(x, y)))
        .filter(|&(x, y, p)| !ok(x, y, p));
    let first = wrong.next()?;
    Some((1 + wrong.count(), first))
}

fn assert_no_failures(failures: &[String]) {
    assert!(
        failures.is_empty(),
        "{} ca sai:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// #236: hình có cạnh không dương (hay NaN) không phủ pixel nào, dù mép của nó rơi giữa pixel.
#[test]
fn empty_rects_draw_nothing_at_every_scale() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(true) else { return };
    let sizes = [
        (0.0, 20.0),
        (20.0, 0.0),
        (0.0, 0.0),
        (-5.0, 20.0),
        (20.0, -5.0),
        (f32::NAN, 20.0),
    ];
    let canvas = Size::new(40.0, 40.0);
    let mut failures = Vec::new();
    for scale in [1.0, 1.25, 1.5, 1.75] {
        for (w, h) in sizes {
            // 7,5 dp ở scale 1 và 7 dp ở các scale lẻ đều cho mép giữa pixel.
            for origin in [7.0, 7.5] {
                let base = RectPrimitive::new(rect(origin, origin, w, h), Color::BLACK);
                let shapes = [
                    ("đặc", base.clone()),
                    ("đặc, viền", base.clone().bordered(2.0, RED)),
                    ("gradient", base.clone().with_paint(black_gradient())),
                    (
                        "gradient, viền",
                        base.with_paint(black_gradient()).bordered(2.0, RED),
                    ),
                ];
                for (label, shape) in shapes {
                    let image = r
                        .render(&one(shape), canvas, scale, Color::WHITE, None)
                        .expect("render");
                    if let Some((n, first)) = wrong_pixels(&image, |_, _, p| p == WHITE) {
                        failures.push(format!(
                            "{label} {w} x {h} tại {origin} dp, scale {scale}: {n} pixel khác nền, đầu tiên {first:?}"
                        ));
                    }
                }
            }
        }
    }
    assert_no_failures(&failures);
}

/// #236: bỏ hình rỗng không bỏ bóng ngoài có `spread` dương của nó (hình bóng 8 × 28 px quanh đường x = 20,
/// góc bo 4 px vì bán kính cộng `spread`: không xét bốn góc).
#[test]
fn outer_shadow_with_spread_survives_an_empty_rect() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(true) else { return };
    let shadow = BoxShadow::new(Point::new(0.0, 0.0), 0.0, Color::BLACK).with_spread(4.0);
    let shape = RectPrimitive::new(rect(20.0, 20.0, 0.0, 20.0), RED).with_shadow(shadow);
    let image = draw(&mut r, &one(shape), 1.0);
    let wrong = wrong_pixels(&image, |x, y, p| {
        let inside = (16..24).contains(&x) && (16..44).contains(&y);
        let corner = inside && !(20..40).contains(&y);
        corner || p == if inside { BLACK } else { WHITE }
    });
    assert_eq!(wrong, None);
}

/// #262: hình rỗng nằm trên tâm pixel (gốc 20,5 px) không khoét khe vào bóng ngoài của nó. `spread` 4,5 px đưa mép hình
/// bóng về đúng ranh pixel: từ 16 tới 25 px cộng cạnh của hình; bốn góc bo không xét.
#[test]
fn an_empty_rect_leaves_no_seam_in_its_outer_shadow() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(true) else { return };
    let mut failures = Vec::new();
    for (w, h) in [(0.0, 20.0), (20.0, 0.0), (0.0, 0.0), (-5.0, 20.0)] {
        let shadow = BoxShadow::new(Point::new(0.0, 0.0), 0.0, Color::BLACK).with_spread(4.5);
        let shape = RectPrimitive::new(rect(20.5, 20.5, w, h), RED).with_shadow(shadow);
        let image = draw(&mut r, &one(shape), 1.0);
        let (w, h) = (w.max(0.0) as u32, h.max(0.0) as u32);
        let wrong = wrong_pixels(&image, |x, y, p| {
            let inside = (16..25 + w).contains(&x) && (16..25 + h).contains(&y);
            let straight = (21..20 + w).contains(&x) || (21..20 + h).contains(&y);
            if inside && !straight && (x, y) != (20, 20) {
                return true;
            }
            p == if inside { BLACK } else { WHITE }
        });
        if let Some((n, first)) = wrong {
            failures.push(format!("{w} x {h}: {n} pixel sai, đầu tiên {first:?}"));
        }
    }
    assert_no_failures(&failures);
}

/// #238: hình phủ kín đích thì mọi pixel đục, dù hình dài bao nhiêu và về phía nào.
#[test]
fn huge_rects_cover_the_whole_target() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(true) else { return };
    let mut areas = Vec::new();
    for length in [2.4e7, 3e8, 1e10, 1e30, f32::MAX, f32::INFINITY] {
        areas.push(rect(0.0, 0.0, 100.0, length));
        areas.push(rect(0.0, 0.0, length, 300.0));
        areas.push(rect(0.0, 0.0, length, length));
    }
    for far in [2.4e7, 1e10, 1e30, f32::MAX / 2.0] {
        areas.push(rect(-far, -far, 2.0 * far, 2.0 * far));
    }
    let mut failures = Vec::new();
    for scale in [1.0, 2.0] {
        for area in &areas {
            let solid = RectPrimitive::new(*area, Color::BLACK);
            let gradient = solid.clone().with_paint(black_gradient());
            for (label, shape) in [("đặc", solid), ("gradient", gradient)] {
                let image = draw(&mut r, &one(shape), scale);
                if let Some((n, first)) = wrong_pixels(&image, |_, _, p| p == BLACK) {
                    failures.push(format!(
                        "{label} {area:?}, scale {scale}: {n} pixel không đục, đầu tiên {first:?}"
                    ));
                }
            }
        }
    }
    assert_no_failures(&failures);
}

/// #238: mép nằm trong đích của hình rất dài giữ đúng chỗ: hình dài trông y hệt hình 1.000 px có cùng mép đó, kể cả
/// mép giữa pixel, viền và góc bo.
#[test]
fn a_huge_rect_keeps_its_visible_edges() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(true) else { return };
    let mut failures = Vec::new();
    let mut compare = |label: &str, long: Rect, short: Rect| {
        let base = |area| RectPrimitive::new(area, Color::BLACK);
        type Style = fn(RectPrimitive) -> RectPrimitive;
        let styles: [(&str, Style); 4] = [
            ("trơn", |s| s),
            ("viền", |s| s.bordered(4.0, RED)),
            ("bo góc, viền", |s| s.rounded(20.0).bordered(4.0, RED)),
            ("gradient, bo góc, viền", |s| {
                s.rounded(20.0)
                    .bordered(4.0, RED)
                    .with_paint(black_gradient())
            }),
        ];
        for (style, apply) in styles {
            let want = draw(&mut r, &one(apply(base(short))), 1.0);
            let got = draw(&mut r, &one(apply(base(long))), 1.0);
            // Một mã: làm tròn f32 của chính phép tính trong shader ở hai cỡ hình khác nhau.
            let same = |x, y, p: [u8; 4]| {
                let w = want.pixel(x, y);
                p.iter().zip(w).all(|(a, b)| a.abs_diff(b) <= 1)
            };
            if let Some((n, first)) = wrong_pixels(&got, same) {
                failures.push(format!(
                    "{label}, {style}: {n} pixel lệch, đầu tiên {first:?}"
                ));
            }
        }
    };
    compare(
        "mép trên ở 10,5",
        rect(10.0, 10.5, 60.0, 2.4e7),
        rect(10.0, 10.5, 60.0, 1000.0),
    );
    compare(
        "mép trên ở 10,5, dài vô cực",
        rect(10.0, 10.5, 60.0, f32::INFINITY),
        rect(10.0, 10.5, 60.0, 1000.0),
    );
    // -24.000.000 + 24.000.200 = 200, cả hai số đúng trong f32.
    compare(
        "mép dưới ở 200",
        rect(10.0, -24_000_000.0, 60.0, 24_000_200.0),
        rect(10.0, -800.0, 60.0, 1000.0),
    );
    compare(
        "mép trái ở 10,5",
        rect(10.5, 10.0, 2.4e7, 200.0),
        rect(10.5, 10.0, 1000.0, 200.0),
    );
    assert_no_failures(&failures);
}

/// #237: clip kiểu "không giới hạn" không cắt gì.
#[test]
fn an_enormous_clip_keeps_its_content() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(true) else { return };
    let mut failures = Vec::new();
    for far in [1e9, 1e10, 1.7e38] {
        for scale in [1.0, 2.0, 4.0] {
            let content = one(RectPrimitive::new(
                rect(0.0, 0.0, 100.0, 300.0),
                Color::BLACK,
            ));
            let shape = ClipShape::Rect(rect(-far, -far, 2.0 * far, 2.0 * far));
            let mut list = DisplayList::new();
            list.push_clip(ClipGroup::new(shape, content).expect("valid clip"));
            let image = draw(&mut r, &list, scale);
            if let Some((n, first)) = wrong_pixels(&image, |_, _, p| p == BLACK) {
                failures.push(format!(
                    "±{far:e} dp, scale {scale}: mất {n} pixel, đầu tiên {first:?}"
                ));
            }
        }
    }
    assert_no_failures(&failures);
}

/// Phần của pixel thứ `i` (đoạn `[i, i + 1]`) mà đoạn `[from, from + length]` phủ.
fn overlap(i: u32, from: f32, length: f32) -> f32 {
    let (lo, hi) = (i as f32, i as f32 + 1.0);
    ((from + length).min(hi) - from.max(lo)).max(0.0)
}

/// Mã sRGB 8 bit của giá trị tuyến tính `l`.
fn srgb_code(l: f32) -> u8 {
    let l = l.clamp(0.0, 1.0);
    let c = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0).round() as u8
}

/// #263: hình có cạnh dưới 1 px phủ mỗi pixel đúng bằng diện tích của nó trong pixel đó, không phải khoảng một nửa.
/// Hình đen, viền đỏ, nền trắng: kênh đỏ còn lại là `1 − (phủ hình − phủ viền)`, hai kênh kia là `1 − phủ hình`.
#[test]
fn thin_rects_cover_their_exact_area() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(true) else { return };
    let mut failures = Vec::new();
    for scale in [1.0, 2.0] {
        for thin in [0.01, 0.1, 0.5, 0.9] {
            // Giữa pixel, sát ranh pixel, vắt qua ranh pixel.
            for start in [20.5 - thin * 0.5, 20.0, 20.75] {
                // Đứng, ngang (đầu nằm giữa pixel), và nhỏ ở cả hai chiều.
                for (x, y, w, h) in [
                    (start, 30.25, thin, 40.5),
                    (30.25, start, 40.5, thin),
                    (start, start, thin, thin),
                ] {
                    for border in [0.0, thin * 0.25] {
                        let area = rect(x / scale, y / scale, w / scale, h / scale);
                        let mut solid = RectPrimitive::new(area, Color::BLACK);
                        if border > 0.0 {
                            solid = solid.bordered(border / scale, RED);
                        }
                        let gradient = solid.clone().with_paint(black_gradient());
                        for (label, shape) in [("đặc", solid), ("gradient", gradient)] {
                            let image = draw(&mut r, &one(shape), scale);
                            let wrong = wrong_pixels(&image, |px, py, p| {
                                let outer = overlap(px, x, w) * overlap(py, y, h);
                                let inner = overlap(px, x + border, w - 2.0 * border)
                                    * overlap(py, y + border, h - 2.0 * border);
                                let red = srgb_code(1.0 - inner);
                                let other = srgb_code(1.0 - outer);
                                let want = [red, other, other, 255];
                                p.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 1)
                            });
                            if let Some((n, first)) = wrong {
                                failures.push(format!(
                                    "{label} {w} x {h} px tại ({x}, {y}), viền {border}, scale {scale}: {n} pixel sai, đầu tiên {first:?}"
                                ));
                            }
                        }
                    }
                }
            }
        }
    }
    assert_no_failures(&failures);
}

/// #263: bóng của hình gần như không có bề rộng (1/4096 px, trên tâm pixel) trông như bóng của hình rỗng: bóng ngoài không
/// bị khoét khe, bóng trong không thành vạch.
#[test]
fn a_nearly_empty_rect_neither_cuts_nor_shows_its_shadows() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(true) else { return };
    let thin = 1.0 / 4096.0;
    let mut failures = Vec::new();
    for (w, h) in [(thin, 20.0), (20.0, thin), (thin, thin)] {
        let empty = |v: f32| if v < 1.0 { 0.0 } else { v };
        let outer = BoxShadow::new(Point::new(0.0, 0.0), 0.0, Color::BLACK).with_spread(4.5);
        let inner = BoxShadow::new(Point::new(3.0, 3.0), 0.0, Color::BLACK).with_spread(4.5);
        let base = |w, h| RectPrimitive::new(rect(20.5, 20.5, w, h), RED);
        for (label, shape, reference) in [
            (
                "bóng ngoài",
                base(w, h).with_shadow(outer),
                base(empty(w), empty(h)).with_shadow(outer),
            ),
            (
                "bóng trong",
                base(w, h).with_inner_shadow(inner),
                base(empty(w), empty(h)),
            ),
        ] {
            let want = draw(&mut r, &one(reference), 1.0);
            let got = draw(&mut r, &one(shape), 1.0);
            let wrong = wrong_pixels(&got, |x, y, p| {
                let w = want.pixel(x, y);
                p.iter().zip(w).all(|(a, b)| a.abs_diff(b) <= 2)
            });
            if let Some((n, first)) = wrong {
                failures.push(format!(
                    "{label}, {w} x {h}: {n} pixel sai, đầu tiên {first:?}"
                ));
            }
        }
    }
    assert_no_failures(&failures);
}

/// #241: hình mỏng làm cả lượt vẽ đổi sang pipeline có nhánh hình mỏng. Hình thường trong lượt đó phải giống từng byte lúc
/// không có hình mỏng, và hình mỏng vẽ như nhau dù đứng trước hay sau chúng, có hay không có clip bo góc.
#[test]
fn a_thin_rect_does_not_change_the_rects_drawn_with_it() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer(true) else { return };
    let mut shapes = Vec::new();
    for (i, size) in [1.0, 1.01, 1.5, 2.0, 7.3, 18.0].into_iter().enumerate() {
        for (j, (radius, border)) in [(0.0, 0.0), (0.4, 0.3), (3.0, 0.0), (3.0, 1.25)]
            .into_iter()
            .enumerate()
        {
            let area = rect(
                3.0 + 23.0 * j as f32 + 0.13 * i as f32,
                5.37 + 24.0 * i as f32,
                18.6,
                size,
            );
            let mut shape =
                RectPrimitive::new(area, Color::new(0.1, 0.4, 0.8, 0.7)).rounded(radius);
            if border > 0.0 {
                shape = shape.bordered(border, RED);
            }
            shapes.push(shape);
        }
    }
    // Hàng y = 200..241: chỉ hình mỏng, rộng 0,5 px, nằm giữa cột pixel 50.
    let thin = RectPrimitive::new(rect(50.25, 200.0, 0.5, 41.0), Color::BLACK);
    let scene = |before: bool, normal: bool, after: bool, clipped: bool| {
        let mut list = DisplayList::new();
        let thin_if = |wanted: bool| wanted.then(|| thin.clone());
        for shape in thin_if(before)
            .into_iter()
            .chain(shapes.iter().filter(|_| normal).cloned())
            .chain(thin_if(after))
        {
            list.push_rect(shape);
        }
        if !clipped {
            return list;
        }
        let shape = ClipShape::rounded_rect(rect(0.0, 0.0, 100.0, 300.0), 9.0);
        let mut outer = DisplayList::new();
        outer.push_clip(ClipGroup::new(shape, list).expect("valid clip"));
        outer
    };
    let mut failures = Vec::new();
    for clipped in [false, true] {
        let normal = draw(&mut r, &scene(false, true, false, clipped), 1.0);
        let alone = draw(&mut r, &scene(true, false, false, clipped), 1.0);
        // Nửa pixel đen trên nền trắng là 187,52 mã, sát ranh làm tròn nên adapter ra 187 hoặc 188. Chọn nhầm pipeline
        // (phủ 0,75) ra 137.
        let half = alone.pixel(50, 220);
        assert!(
            half[3] == 255 && half[..3].iter().all(|c| c.abs_diff(188) <= 1),
            "nửa pixel đen: {half:?}"
        );
        for (before, after) in [(true, false), (false, true)] {
            let image = draw(&mut r, &scene(before, true, after, clipped), 1.0);
            let wrong = wrong_pixels(&image, |x, y, p| {
                let want = if y >= 200 { &alone } else { &normal };
                p == want.pixel(x, y)
            });
            if let Some((n, first)) = wrong {
                failures.push(format!(
                    "mỏng trước {before}, sau {after}, clip {clipped}: {n} pixel sai, đầu tiên {first:?}"
                ));
            }
        }
    }
    assert_no_failures(&failures);
}
