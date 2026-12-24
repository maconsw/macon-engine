//! Vùng clip theo pixel vật lý cho scissor (E5.1) và trạng thái clip của một lệnh (WP-CLIP).

use super::target::{SIZE_TOLERANCE_PX, ceil_size};
use crate::geometry::Rect;

pub(crate) mod pipelines;
pub(crate) mod rounded;

/// Số của một tập clip bo góc trong lớp đang dựng: bản ghi thứ `n - 1` của lớp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClipSetId(u32);

impl ClipSetId {
    /// Không có clip bo góc nào còn tác dụng.
    pub(crate) const NONE: Self = Self(0);

    /// Vị trí bản ghi của tập trong lớp; `None` nếu không có clip bo góc.
    fn index(self) -> Option<u32> {
        self.0.checked_sub(1)
    }

    /// Dynamic offset của bản ghi trong uniform buffer của pass; `None` nếu không có clip bo góc.
    pub(crate) fn offset(self) -> Option<u32> {
        // Không tràn: `rounded::records_fit` đã kiểm offset của bản ghi cuối.
        self.index()
            .map(|index| index.saturating_mul(rounded::RECORD_STRIDE as u32))
    }
}

/// Clip của một lệnh: scissor (giao của mọi clip cha, nằm trong đích) và tập clip bo góc còn tác dụng trong đó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClipState {
    pub(crate) scissor: PixelRect,
    pub(crate) set: ClipSetId,
}

impl ClipState {
    /// Chỉ có scissor.
    pub(crate) const fn scissor_only(scissor: PixelRect) -> Self {
        Self {
            scissor,
            set: ClipSetId::NONE,
        }
    }
}

/// Hình chữ nhật pixel vật lý `[x0, x1) x [y0, y1)` (gốc trên-trái), dùng cho scissor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PixelRect {
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
}

/// Trần số đo (px) của đường nhanh trong [`PixelRect::from_clip`].
const NEAR_PX: f32 = 1_073_741_824.0;

/// `px.round()` cho `|px| < NEAR_PX`, không gọi hàm thư viện: cộng nửa đơn vị ra xa 0 rồi cắt. Tổng `f64` chỉ bị làm
/// tròn khi `px` nhỏ hơn nhiều so với 0,5, lúc đó cắt vẫn cho 0.
fn near_round(px: f32) -> i64 {
    (f64::from(px) + 0.5_f64.copysign(f64::from(px))) as i64
}

/// [`ceil_size`] cho `|px| < NEAR_PX`, không gọi hàm thư viện.
fn near_ceil_size(px: f32) -> i64 {
    if px <= 0.0 {
        return 0;
    }
    let px = f64::from(px) - SIZE_TOLERANCE_PX;
    let whole = px as i64;
    (whole + i64::from(px > whole as f64)).max(1)
}

impl PixelRect {
    #[cfg(test)]
    pub(crate) const fn new(x0: i64, y0: i64, x1: i64, y1: i64) -> Self {
        Self { x0, y0, x1, y1 }
    }

    /// Toàn bộ đích `size`.
    pub(crate) fn full(size: (u32, u32)) -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: i64::from(size.0),
            y1: i64::from(size.1),
        }
    }

    /// Vùng clip `rect` (dp) ở `scale`: cùng quy tắc `viewport_placement` (gốc làm tròn, kích thước
    /// `ceil_size`), để clip và viewport khớp nhau ở 125%/150%. Mép xa tính trong `f64` nên clip rất lớn không bị cụt.
    ///
    /// Đường nhanh (issue #318): clip có mọi số đo dưới [`NEAR_PX`] tính bằng số nguyên, cùng kết quả.
    #[inline]
    pub(crate) fn from_clip(rect: &Rect, scale: f32) -> Self {
        let (x, y) = (rect.origin.x * scale, rect.origin.y * scale);
        let (w, h) = (rect.size.width * scale, rect.size.height * scale);
        // NaN và vô cực không qua phép so nào.
        if x.abs() < NEAR_PX && y.abs() < NEAR_PX && w.abs() < NEAR_PX && h.abs() < NEAR_PX {
            let (x0, y0) = (near_round(x), near_round(y));
            return Self {
                x0,
                y0,
                x1: x0 + near_ceil_size(w),
                y1: y0 + near_ceil_size(h),
            };
        }
        Self::from_far_clip(rect, scale)
    }

    /// Phần chậm của [`PixelRect::from_clip`], đúng cho mọi clip.
    #[inline(never)]
    fn from_far_clip(rect: &Rect, scale: f32) -> Self {
        // Tích `f32` như `physical_size`; chỉ khi nó tràn mới lấy tích `f64`.
        let px = |dp: f32| match dp * scale {
            p if p.is_finite() => f64::from(p),
            _ => f64::from(dp) * f64::from(scale),
        };
        // Kẹp ở ±2^61: hiệu hai mép không tràn `i64`.
        let edge = |v: f64| v.clamp(-(2f64.powi(61)), 2f64.powi(61)) as i64;
        let span = |start: f32, length: f32| {
            let start = px(start).round();
            (edge(start), edge(start + ceil_size(px(length))))
        };
        let (x0, x1) = span(rect.origin.x, rect.size.width);
        let (y0, y1) = span(rect.origin.y, rect.size.height);
        Self { x0, y0, x1, y1 }
    }

    /// Vùng của biên `b` (WP-LAYER 3.6: scissor trong target lớp); `None` cho vùng rỗng `[0, 0) × [0, 0)`, scissor
    /// cỡ 0 (lệnh không vẽ pixel nào).
    pub(crate) fn from_box(b: Option<crate::damage::PixelBox>) -> Self {
        b.map_or(
            Self {
                x0: 0,
                y0: 0,
                x1: 0,
                y1: 0,
            },
            |b| Self {
                x0: b.x0,
                y0: b.y0,
                x1: b.x1,
                y1: b.y1,
            },
        )
    }

    /// Cùng vùng dưới dạng biên damage (`damage::PixelBox`); đích cỡ 0 cho hình rỗng, giao với nó là `None`.
    pub(crate) fn pixel_box(self) -> crate::damage::PixelBox {
        crate::damage::PixelBox {
            x0: self.x0,
            y0: self.y0,
            x1: self.x1,
            y1: self.y1,
        }
    }

    /// Phần giao; `None` nếu rỗng.
    pub(crate) fn intersect(self, other: Self) -> Option<Self> {
        let x0 = self.x0.max(other.x0);
        let y0 = self.y0.max(other.y0);
        let x1 = self.x1.min(other.x1);
        let y1 = self.y1.min(other.y1);
        (x0 < x1 && y0 < y1).then_some(Self { x0, y0, x1, y1 })
    }

    /// `(x, y, rộng, cao)` cho `set_scissor_rect`. Chỉ gọi với vùng đã giao với đích (không âm).
    pub(crate) fn scissor(self) -> (u32, u32, u32, u32) {
        let to_u32 = |v: i64| u32::try_from(v.max(0)).unwrap_or(u32::MAX);
        (
            to_u32(self.x0),
            to_u32(self.y0),
            to_u32(self.x1 - self.x0),
            to_u32(self.y1 - self.y0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_rect_rounds_origin_and_ceils_size_like_viewport() {
        use crate::geometry::{Point, Size};
        let rect = Rect::new(Point::new(10.4, 20.5), Size::new(100.0, 50.0));
        let px = PixelRect::from_clip(&rect, 1.25);
        // Gốc (13, 26), kích thước (125, 63); khớp viewport_placement (kiểm ở test dưới).
        assert_eq!(
            px,
            PixelRect {
                x0: 13,
                y0: 26,
                x1: 138,
                y1: 89
            }
        );
        let px = PixelRect::from_clip(&rect, 1.5);
        assert_eq!(
            (px.x0, px.y0, px.x1 - px.x0, px.y1 - px.y0),
            (16, 31, 150, 75)
        );
    }

    /// `content_bounds` cắt theo hộp ngoài của clip bo góc (WP-CLIP 3.3), không theo cách làm tròn của clip chữ nhật.
    #[test]
    fn content_bounds_use_the_outer_box_of_a_rounded_clip() {
        use crate::damage::PixelBox;
        use crate::display_list::{ClipGroup, ClipShape, DisplayList, RectPrimitive};
        use crate::geometry::{Color, Point, Size};
        use crate::gpu::layer_bounds::{Nesting, content_bounds};
        let at = |x, y, w, h| Rect::new(Point::new(x, y), Size::new(w, h));
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            at(-50.0, -50.0, 200.0, 200.0),
            Color::BLACK,
        ));
        let shape = ClipShape::rounded_rect(at(10.6, 4.4, 20.2, 8.7), 3.0);
        let mut list = DisplayList::new();
        list.push_clip(ClipGroup::new(shape, content).expect("clip"));
        let room = (u64::MAX, u64::MAX);
        let bounds = content_bounds(&list, 1.0, PixelBox::EVERYTHING, None, room, Nesting::Full);
        assert_eq!(bounds.proven, PixelBox::new(10, 4, 31, 14));
    }

    /// Issue #240: clip bỏ sai số `f32` như viewport.
    #[test]
    fn clip_rect_ignores_f32_error_above_an_integer() {
        use crate::geometry::{Point, Size};
        let rect = Rect::new(Point::new(0.0, 5.0), Size::new(25.0, 10.0));
        assert_eq!(
            PixelRect::from_clip(&rect, 1.2),
            PixelRect::new(0, 6, 30, 18)
        );
    }

    #[test]
    fn clip_rect_matches_viewport_placement_rounding() {
        use crate::geometry::{Point, Size};
        use crate::gpu::target::viewport_placement;
        for scale in [1.0, 1.2, 1.25, 1.5, 2.0] {
            let rect = Rect::new(Point::new(10.4, 20.5), Size::new(100.0, 25.0));
            let ((x, y), (w, h)) = viewport_placement(&rect, scale, 4096).expect("placement");
            let px = PixelRect::from_clip(&rect, scale);
            let want = PixelRect::new(
                i64::from(x),
                i64::from(y),
                i64::from(x) + i64::from(w),
                i64::from(y) + i64::from(h),
            );
            assert_eq!(px, want, "scale {scale}");
        }
    }

    #[test]
    fn nested_clips_intersect_and_empty_intersection_is_none() {
        let a = PixelRect {
            x0: 0,
            y0: 0,
            x1: 50,
            y1: 50,
        };
        let b = PixelRect {
            x0: 30,
            y0: 40,
            x1: 80,
            y1: 90,
        };
        assert_eq!(
            a.intersect(b),
            Some(PixelRect {
                x0: 30,
                y0: 40,
                x1: 50,
                y1: 50
            })
        );
        let far = PixelRect {
            x0: 50,
            y0: 0,
            x1: 60,
            y1: 10,
        };
        assert_eq!(a.intersect(far), None); // chỉ chạm cạnh
        // Clip lệch ra ngoài đích được kẹp bởi giao với đích; scissor không âm.
        let target = PixelRect::full((40, 40));
        let off = PixelRect {
            x0: -10,
            y0: -5,
            x1: 20,
            y1: 20,
        };
        assert_eq!(
            target.intersect(off).map(PixelRect::scissor),
            Some((0, 0, 20, 20))
        );
    }

    /// Đường nhanh của `from_clip` trùng phần chậm: quanh số nguyên, nửa đơn vị, dung sai cỡ, biên của nó và số đặc biệt.
    #[test]
    fn the_near_path_matches_the_far_path() {
        use crate::geometry::{Point, Size};
        let mut values = vec![0.0_f32, f32::MIN_POSITIVE, 1e-45, 1e-9, 1e30, f32::MAX];
        values.extend([f32::INFINITY, f32::NAN]);
        for base in [
            0.5_f32,
            1.0,
            1.5,
            2.0,
            63.5,
            64.0,
            1919.5,
            8192.0,
            8_388_607.5,
            NEAR_PX,
        ] {
            for offset in [0.0, 1.0 / 256.0, 1.0 / 128.0, 0.25] {
                for value in [base - offset, base + offset] {
                    values.extend([value.next_down(), value, value.next_up()]);
                }
            }
        }
        values.extend(values.clone().iter().map(|v| -v));
        for &start in &values {
            for &length in &values {
                for scale in [0.5, 1.0, 1.2, 1.25, 1.5, 3.0] {
                    let rect = Rect::new(Point::new(start, length), Size::new(length, start));
                    assert_eq!(
                        PixelRect::from_clip(&rect, scale),
                        PixelRect::from_far_clip(&rect, scale),
                        "{start} {length} scale {scale}"
                    );
                }
            }
        }
    }

    #[test]
    fn huge_clip_rect_does_not_overflow() {
        use crate::geometry::{Point, Size};
        let rect = Rect::new(Point::new(1e30, -1e30), Size::new(1e30, 1e30));
        let px = PixelRect::from_clip(&rect, 2.0);
        assert!(PixelRect::full((100, 100)).intersect(px).is_none());
    }

    #[test]
    fn huge_clip_rect_around_the_target_keeps_all_of_it() {
        use crate::geometry::{Point, Size};
        let full = PixelRect::full((100, 100));
        for far in [1e9, 5e9, 1e10, 1e30, 1.7e38] {
            for scale in [0.5, 1.0, 1.25, 2.0, 8.0] {
                let rect = Rect::new(Point::new(-far, -far), Size::new(2.0 * far, 2.0 * far));
                let px = PixelRect::from_clip(&rect, scale);
                assert_eq!(full.intersect(px), Some(full), "±{far:e} dp, scale {scale}");
                // Người dùng hộp (`ImageQuad::instance`) lấy hiệu hai mép.
                assert!(px.x1.checked_sub(px.x0).is_some(), "±{far:e} dp");
            }
        }
    }
}
