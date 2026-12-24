//! Kích thước đích vẽ theo pixel vật lý: đổi từ dp (một lần), kiểm giới hạn texture, đặt viewport.

use crate::geometry::Rect;

/// Phần dư (pixel) trên một số nguyên được coi là sai số `f32`, không phải nội dung (issue #240). Cỡ của hình có hai mép đã
/// đặt vào lưới pixel lệch tới 1/1024 px ở toạ độ 8192 px (mô phỏng scale 1,1 đến 3). Riêng việc bỏ phần dư này làm cỡ
/// hụt tối đa 1/256 px.
///
/// Gốc của viewport và clip chữ nhật lại được làm tròn riêng (lệch tới 0,5 px), nên mép phải hay mép dưới có thể hụt tới
/// 0,5 + 1/256 px: pixel ở mép mất tới khoảng 0,504 độ phủ. Vì vậy hai hộp liền nhau theo dp có thể hở 1 px (hiếm: cần
/// phần lẻ của cỡ, tính bằng pixel, không quá 1/256 và gốc rơi ngay dưới nửa pixel).
pub(super) const SIZE_TOLERANCE_PX: f64 = 1.0 / 256.0;

/// Cỡ `px` (pixel, chưa nguyên) làm tròn lên, bỏ phần dư tới [`SIZE_TOLERANCE_PX`]. Không âm (NaN cho 0); cỡ dương luôn ít
/// nhất 1. Quy tắc chung của đích, viewport, clip và ảnh.
pub(super) fn ceil_size(px: f64) -> f64 {
    if px > 0.0 {
        (px - SIZE_TOLERANCE_PX).ceil().max(1.0)
    } else {
        0.0
    }
}

/// Kích thước pixel vật lý của vùng `size` dp ở `scale_factor`: làm tròn lên theo [`ceil_size`].
pub(super) fn physical_size(size: crate::geometry::Size, scale_factor: f32) -> (u32, u32) {
    let to_pixels = |dp: f32| ceil_size(f64::from(dp * scale_factor)) as u32;
    (to_pixels(size.width), to_pixels(size.height))
}

/// Kích thước pixel của một đích vẽ ngoài màn hình, hoặc lỗi nếu `size`/`scale_factor` không hữu
/// hạn, không dương, hoặc vượt `max_dimension` (giới hạn texture của GPU).
pub(crate) fn checked_target_size(
    size: crate::geometry::Size,
    scale_factor: f32,
    max_dimension: u32,
) -> Result<(u32, u32), String> {
    let finite = size.width.is_finite() && size.height.is_finite() && scale_factor.is_finite();
    if !finite || scale_factor <= 0.0 {
        return Err(format!(
            "size {}x{} dp at scale {scale_factor} is not valid",
            size.width, size.height
        ));
    }
    let (width, height) = physical_size(size, scale_factor);
    if width == 0 || height == 0 {
        return Err(format!("{width}x{height} pixels"));
    }
    if width > max_dimension || height > max_dimension {
        return Err(format!(
            "{width}x{height} pixels exceeds the GPU texture limit of {max_dimension}"
        ));
    }
    Ok((width, height))
}

/// Cạnh lớn nhất của texture của app và của viewport. Cửa sổ xin giới hạn thật của adapter để bề mặt được rộng hơn (W-13),
/// nhưng nội dung cảnh giữ giới hạn mặc định của wgpu ở mọi đường: cùng một cảnh vẽ như nhau trên mọi máy và khi offscreen.
const MAX_SCENE_TEXTURE: u32 = 8192;

/// Cạnh lớn nhất của texture của app và của viewport trên device có `limits`.
pub(super) fn scene_texture_limit(limits: &wgpu::Limits) -> u32 {
    limits.max_texture_dimension_2d.min(MAX_SCENE_TEXTURE)
}

/// Vị trí (pixel vật lý, làm tròn) và kích thước texture của một viewport; `None` nếu viewport
/// rỗng hoặc lớn hơn giới hạn texture của GPU (khi đó bỏ qua, không vẽ).
pub(super) fn viewport_placement(
    rect: &Rect,
    scale: f32,
    max_dimension: u32,
) -> Option<((i32, i32), (u32, u32))> {
    let size = physical_size(rect.size, scale);
    if !is_drawable(size) || size.0 > max_dimension || size.1 > max_dimension {
        return None;
    }
    let origin = (
        (rect.origin.x * scale).round() as i32,
        (rect.origin.y * scale).round() as i32,
    );
    Some((origin, size))
}

/// Kích thước vật lý khác 0 (cửa sổ minimized có kích thước 0 thì không vẽ, không cấu hình).
pub(super) fn is_drawable((width, height): (u32, u32)) -> bool {
    width > 0 && height > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_placement_rounds_origin_and_ceils_size() {
        use crate::geometry::{Point, Size};
        let rect = Rect::new(Point::new(10.4, 20.5), Size::new(100.0, 50.0));
        assert_eq!(
            viewport_placement(&rect, 1.25, 4096),
            Some(((13, 26), (125, 63)))
        );
    }

    #[test]
    fn viewport_placement_rejects_empty_and_oversized() {
        use crate::geometry::{Point, Size};
        let at = |w, h| Rect::new(Point::new(0.0, 0.0), Size::new(w, h));
        assert_eq!(viewport_placement(&at(0.0, 10.0), 1.0, 4096), None);
        assert_eq!(viewport_placement(&at(5000.0, 10.0), 1.0, 4096), None);
        assert!(viewport_placement(&at(4096.0, 4096.0), 1.0, 4096).is_some());
    }

    #[test]
    fn physical_size_rounds_up() {
        use crate::geometry::Size;
        assert_eq!(physical_size(Size::new(100.0, 50.0), 1.25), (125, 63));
        assert_eq!(physical_size(Size::new(10.0, 10.0), 1.0), (10, 10));
        assert_eq!(physical_size(Size::new(-5.0, 0.0), 2.0), (0, 0));
    }

    /// Issue #240: `25 · 1,2` là 30 pixel, nhưng tích `f32` là 30,000002.
    #[test]
    fn physical_size_ignores_f32_error_above_an_integer() {
        use crate::geometry::Size;
        assert_eq!(physical_size(Size::new(25.0, 10.0), 1.2), (30, 12));
        assert_eq!(
            checked_target_size(Size::new(25.0, 10.0), 1.2, 4096),
            Ok((30, 12))
        );
    }

    /// Cỡ của hình có hai mép đã đặt vào lưới pixel (`mép / scale`, rồi trừ nhau trong `f32`) là đúng số pixel đó.
    #[test]
    fn snapped_edges_keep_their_pixel_size() {
        use crate::geometry::Size;
        for scale in [1.0_f32, 1.1, 1.2, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
            for start in (0..8192_u32).step_by(61) {
                for length in [1_u32, 2, 3, 7, 30, 101, 640, 1999] {
                    let end = start + length;
                    let width = end as f32 / scale - start as f32 / scale;
                    assert_eq!(
                        physical_size(Size::new(width, width), scale),
                        (length, length),
                        "{start}..{end} px, scale {scale}"
                    );
                }
            }
        }
    }

    /// Phần lẻ thật vẫn làm tròn lên, và cỡ dương không bao giờ thành 0.
    #[test]
    fn real_fractions_still_round_up() {
        use crate::geometry::Size;
        assert_eq!(physical_size(Size::new(30.01, 0.001), 1.0), (31, 1));
    }

    /// Giới hạn đã ghi ở [`SIZE_TOLERANCE_PX`]: hộp `b` bắt đầu đúng chỗ `a` kết thúc (dp) vẫn có thể hở 1 px.
    #[test]
    fn adjacent_boxes_can_leave_a_one_pixel_gap() {
        use crate::geometry::{Point, Size};
        let at = |x| Rect::new(Point::new(x, 0.0), Size::new(20.003, 10.0));
        let (a, b) = (at(10.4999), at(10.4999 + 20.003));
        let ((ax, _), (width, _)) = viewport_placement(&a, 1.0, 4096).expect("a");
        let ((bx, _), _) = viewport_placement(&b, 1.0, 4096).expect("b");
        assert_eq!((ax + width as i32, bx), (30, 31));
    }

    #[test]
    fn zero_sized_surface_is_not_drawable() {
        assert!(!is_drawable((0, 600)));
        assert!(!is_drawable((800, 0)));
        assert!(is_drawable((1, 1)));
    }
}
