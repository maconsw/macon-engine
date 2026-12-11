//! Dữ liệu gửi lên GPU: đổi màu sRGB sang tuyến tính và mã hoá instance (16 f32) của hình chữ nhật.

use crate::display_list::RectPrimitive;
use crate::geometry::Color;
use crate::resource::FLOATS_PER_QUAD;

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

/// Dữ liệu instance của một hình, đã đổi dp -> pixel vật lý (chỗ đổi đơn vị duy nhất của hình).
/// `params` = [bán kính, độ dày viền, rộng viewport, cao viewport]; viewport nằm trong instance
/// để pipeline không cần bind group.
pub(super) fn rect_instance(
    rect: &RectPrimitive,
    scale: f32,
    viewport: (u32, u32),
) -> [f32; FLOATS_PER_QUAD] {
    let border_color = rect.border.map_or(rect.fill, |b| b.color);
    let [fr, fg, fb, fa] = linear_rgba(rect.fill);
    let [br, bg, bb, ba] = linear_rgba(border_color);
    [
        rect.rect.origin.x * scale,
        rect.rect.origin.y * scale,
        rect.rect.size.width.max(0.0) * scale,
        rect.rect.size.height.max(0.0) * scale,
        fr,
        fg,
        fb,
        fa,
        br,
        bg,
        bb,
        ba,
        rect.effective_corner_radius() * scale,
        rect.effective_border_width() * scale,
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

/// Màu xoá dạng tuyến tính (alpha giữ nguyên) cho bề mặt định dạng sRGB.
pub(super) fn clear_value(color: Color) -> wgpu::Color {
    wgpu::Color {
        r: f64::from(srgb_to_linear(color.r)),
        g: f64::from(srgb_to_linear(color.g)),
        b: f64::from(srgb_to_linear(color.b)),
        a: f64::from(color.a),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_instance_converts_dp_to_physical_once() {
        use crate::geometry::{Point, Rect, Size};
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

    #[test]
    fn rect_without_border_uses_fill_as_border_color() {
        use crate::geometry::{Point, Rect, Size};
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
}
