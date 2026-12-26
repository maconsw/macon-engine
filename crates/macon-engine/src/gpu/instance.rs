//! Dữ liệu gửi lên GPU: đổi màu sRGB sang tuyến tính và mã hoá instance (16 f32) của hình chữ nhật.

use crate::display_list::RectPrimitive;
use crate::geometry::{Color, Rect};
use crate::resource::{BYTES_PER_QUAD, FLOATS_PER_QUAD};

/// Đổi một kênh sRGB sang tuyến tính.
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub(super) fn linear_rgba(color: Color) -> [f32; 4] {
    [
        srgb_to_linear(color.r),
        srgb_to_linear(color.g),
        srgb_to_linear(color.b),
        color.a,
    ]
}

/// Mép hình nằm ngoài đích quá khoảng này (px, cộng bán kính và viền) thì được kéo về đúng khoảng này. Bằng miền
/// của hình có bóng (`shadow::plan_shadow`), nên hình có bóng được vẽ luôn giữ nguyên toạ độ.
const FAR_PX: f32 = 32_768.0;

/// Gốc và cỡ (px) của hình trên một trục của đích dài `extent` px. Shader tính khoảng cách tới mép qua tâm hình bằng
/// `f32`: hình dài từ 2^23 px làm mất phần lẻ của tâm pixel và mép bị mờ (#238), nên mép xa hơn `margin` ngoài đích
/// được kéo về `margin`. `margin` lớn hơn bán kính cộng viền thì không pixel nào của đích đổi màu. Hình có hai mép
/// trong khoảng đó, và gốc không hữu hạn, giữ nguyên.
///
/// Đường nhanh (issue #318): hai mép trong [`FAR_PX`] quanh đích thì cũng trong `margin`, vì `margin >= FAR_PX`.
#[inline]
fn axis_px(start: f32, length: f32, scale: f32, extent: u32, margin: f32) -> (f32, f32) {
    let (x, w) = (start * scale, length.max(0.0) * scale);
    if x >= -FAR_PX && x + w <= extent as f32 + FAR_PX {
        return (x, w);
    }
    far_axis_px(start, length, scale, extent, margin)
}

/// Phần chậm của [`axis_px`], đúng cho mọi hình.
#[inline(never)]
fn far_axis_px(start: f32, length: f32, scale: f32, extent: u32, margin: f32) -> (f32, f32) {
    let (x, w) = (start * scale, length.max(0.0) * scale);
    let (low, high) = (-margin, extent as f32 + margin);
    if (x >= low && x + w <= high) || !start.is_finite() || !margin.is_finite() {
        return (x, w);
    }
    // `f64`: tích và tổng của toạ độ `f32` hữu hạn không tràn.
    let (low, high) = (f64::from(low), f64::from(high));
    let x0 = f64::from(start) * f64::from(scale);
    let x1 = x0 + f64::from(length.max(0.0)) * f64::from(scale);
    let x0 = x0.clamp(low, high) as f32;
    (x0, (x1.clamp(low, high) - f64::from(x0)) as f32)
}

/// Quad `[x, y, rộng, cao]` (px) của instance một hình trên đích cỡ `viewport`: bốn số đầu của [`rect_instance`].
#[inline]
pub(super) fn rect_quad(rect: &RectPrimitive, scale: f32, viewport: (u32, u32)) -> [f32; 4] {
    let radius = rect.effective_corner_radius() * scale;
    let border_width = rect.effective_border_width() * scale;
    let margin = FAR_PX + radius + border_width;
    let Rect { origin, size } = rect.rect;
    let (x, w) = axis_px(origin.x, size.width, scale, viewport.0, margin);
    let (y, h) = axis_px(origin.y, size.height, scale, viewport.1, margin);
    [x, y, w, h]
}

/// Dữ liệu instance của một hình, đã đổi dp -> pixel vật lý (chỗ đổi đơn vị duy nhất của hình), mép ở rất xa đích
/// được kéo về gần ([`axis_px`]).
/// `params` = [bán kính, độ dày viền, rộng viewport, cao viewport]; viewport nằm trong instance
/// để pipeline không cần bind group.
pub(super) fn rect_instance(
    rect: &RectPrimitive,
    scale: f32,
    viewport: (u32, u32),
) -> [f32; FLOATS_PER_QUAD] {
    rect_instance_filled(rect, rect.fill, scale, viewport)
}

/// Như [`rect_instance`] nhưng nền tô `fill` thay `rect.fill` (`paint` là `Paint::Solid(fill)` gán thẳng).
pub(super) fn rect_instance_filled(
    rect: &RectPrimitive,
    fill: Color,
    scale: f32,
    viewport: (u32, u32),
) -> [f32; FLOATS_PER_QUAD] {
    let border_color = rect.border.map_or(fill, |b| b.color);
    let [fr, fg, fb, fa] = linear_rgba(fill);
    let [br, bg, bb, ba] = linear_rgba(border_color);
    let radius = rect.effective_corner_radius() * scale;
    let border_width = rect.effective_border_width() * scale;
    let [x, y, w, h] = rect_quad(rect, scale, viewport);
    [
        x,
        y,
        w,
        h,
        fr,
        fg,
        fb,
        fa,
        br,
        bg,
        bb,
        ba,
        radius,
        border_width,
        viewport.0 as f32,
        viewport.1 as f32,
    ]
}

/// Ghi các f32 vào `out` dạng little-endian.
pub(super) fn write_floats(values: &[f32], out: &mut Vec<u8>) {
    for value in values {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

/// Như [`write_floats`] cho đúng một instance quad, thêm vào `out` một lần thay vì mười sáu lần: chạy cho mọi hình của mọi
/// khung, mỗi lần thêm lại xét dung lượng của `out`.
#[inline]
pub(super) fn write_quad(quad: &[f32; FLOATS_PER_QUAD], out: &mut Vec<u8>) {
    let mut bytes = [0; BYTES_PER_QUAD];
    for (to, value) in bytes.as_chunks_mut().0.iter_mut().zip(quad) {
        *to = value.to_le_bytes();
    }
    out.extend_from_slice(&bytes);
}

/// Màu xoá premultiplied tuyến tính (RGB tuyến tính nhân alpha, alpha giữ nguyên) cho đích định dạng
/// sRGB: cùng hợp đồng với đầu ra shader, nên texture viewport nền bán trong suốt chứa premultiplied.
pub(super) fn clear_value(color: Color) -> wgpu::Color {
    let [r, g, b, a] = linear_rgba(color);
    wgpu::Color {
        r: f64::from(r * a),
        g: f64::from(g * a),
        b: f64::from(b * a),
        a: f64::from(a),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_instance_converts_dp_to_physical_once() {
        use crate::geometry::{Point, Size};
        let prim = RectPrimitive::new(
            Rect::new(Point::new(10.0, 20.0), Size::new(100.0, 40.0)),
            Color::WHITE,
        )
        .rounded(8.0)
        .bordered(2.0, Color::BLACK);
        let data = rect_instance(&prim, 1.5, (1200, 800));
        assert_eq!(&data[0..4], &[15.0, 30.0, 150.0, 60.0]);
        assert_eq!(&data[4..8], &[1.0, 1.0, 1.0, 1.0]); // fill trắng
        assert_eq!(&data[8..12], &[0.0, 0.0, 0.0, 1.0]); // viền đen
        assert_eq!(&data[12..16], &[12.0, 3.0, 1200.0, 800.0]);
    }

    /// Hình trong khoảng [`FAR_PX`] quanh đích là đúng tích `dp · scale`, từng bit; xa hơn thì chỉ mép ở xa bị kéo.
    #[test]
    fn only_edges_far_outside_the_target_are_pulled_in() {
        for (start, length) in [(0.1_f32, 7.3), (-20_000.7, 40_001.3), (26_000.0, 5.1)] {
            for scale in [1.0_f32, 1.25] {
                let got = axis_px(start, length, scale, 300, FAR_PX);
                let want = (start * scale, length * scale);
                assert_eq!(
                    (got.0.to_bits(), got.1.to_bits()),
                    (want.0.to_bits(), want.1.to_bits())
                );
            }
        }
        let far = FAR_PX;
        assert_eq!(
            axis_px(10.5, 1e10, 1.0, 300, far),
            (10.5, 300.0 + far - 10.5)
        );
        assert_eq!(
            axis_px(-24_000_000.0, 24_000_200.0, 1.0, 300, far),
            (-far, far + 200.0)
        );
        assert_eq!(
            axis_px(-f32::MAX, f32::INFINITY, 2.0, 300, far),
            (-far, 300.0 + 2.0 * far)
        );
        // Hẳn ngoài đích: vẫn ngoài đích.
        assert_eq!(axis_px(1e10, 5.0, 1.0, 300, far), (300.0 + far, 0.0));
        assert!(axis_px(f32::NAN, 5.0, 1.0, 300, far).0.is_nan());
    }

    /// Đường nhanh của [`axis_px`] trả đúng từng bit như phần chậm, kể cả ở hai biên của nó.
    #[test]
    fn the_near_path_matches_the_far_path() {
        let edge = FAR_PX;
        let starts = [
            0.0,
            -0.0,
            0.1,
            299.9,
            -7.3,
            edge,
            -edge,
            -edge - 0.01,
            edge + 300.0,
            1e10,
            -1e10,
            f32::MAX,
            f32::MIN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
        ];
        let lengths = [
            0.0,
            -5.0,
            0.3,
            64.0,
            300.0,
            edge,
            2.0 * edge + 300.0,
            1e10,
            f32::MAX,
            f32::INFINITY,
            f32::NAN,
        ];
        for start in starts {
            for length in lengths {
                for scale in [0.5_f32, 1.0, 1.25, 3.0] {
                    for extra in [0.0, 12.5, 1e6, f32::INFINITY, f32::NAN] {
                        let margin = FAR_PX + extra;
                        let got = axis_px(start, length, scale, 300, margin);
                        let want = far_axis_px(start, length, scale, 300, margin);
                        let same = |a: f32, b: f32| {
                            a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
                        };
                        assert!(
                            same(got.0, want.0) && same(got.1, want.1),
                            "{start} {length} {scale} {margin}: {got:?} {want:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn rect_without_border_uses_fill_as_border_color() {
        use crate::geometry::{Point, Size};
        let prim = RectPrimitive::new(
            Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 10.0)),
            Color::new(0.5, 0.5, 0.5, 0.5),
        );
        let data = rect_instance(&prim, 1.0, (10, 10));
        assert_eq!(&data[4..8], &data[8..12]);
        assert_eq!(data[13], 0.0);
    }

    #[test]
    fn write_floats_is_little_endian() {
        let mut out = Vec::new();
        write_floats(&[1.0], &mut out);
        assert_eq!(out, 1.0_f32.to_le_bytes());
    }

    #[test]
    fn write_quad_appends_the_same_bytes_as_write_floats() {
        let quad = std::array::from_fn(|i| 0.1 + i as f32 * -3.7);
        let (mut once, mut each) = (vec![7], vec![7]);
        write_quad(&quad, &mut once);
        write_floats(&quad, &mut each);
        assert_eq!(once, each);
    }

    #[test]
    fn srgb_endpoints_are_fixed() {
        assert_eq!(srgb_to_linear(0.0), 0.0);
        assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn srgb_midpoint_is_darker_in_linear() {
        let linear = srgb_to_linear(0.5);
        assert!((linear - 0.214).abs() < 0.001);
    }

    #[test]
    fn clear_value_keeps_alpha_linear() {
        assert_eq!(clear_value(Color::new(0.0, 0.0, 0.0, 0.25)).a, 0.25);
    }

    /// Giá trị xoá là premultiplied tuyến tính: `lin(c) · a` trên RGB (giá trị tính tay: `lin(0,5)` =
    /// 0,2140 nên nhân 0,25 là 0,0535; `lin(1) · 0,25` = 0,25), alpha 0 ⇒ RGB 0, alpha 1 giữ nguyên.
    #[test]
    fn clear_value_is_premultiplied_linear() {
        let half = clear_value(Color::new(1.0, 0.5, 0.0, 0.25));
        assert!((half.r - 0.25).abs() < 1e-6, "{half:?}");
        assert!((half.g - 0.0535).abs() < 1e-4, "{half:?}");
        assert_eq!(half.b, 0.0);
        let zero = clear_value(Color::new(1.0, 0.5, 0.25, 0.0));
        assert_eq!([zero.r, zero.g, zero.b, zero.a], [0.0; 4]);
        let opaque = clear_value(Color::new(1.0, 0.5, 0.0, 1.0));
        assert!((opaque.g - f64::from(srgb_to_linear(0.5))).abs() < 1e-9);
    }
}
