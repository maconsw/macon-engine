//! Đếm trước tấm nền sẽ đọc cảnh (`R`) của một khung (WP-BACKDROP 3.9; Q-K14: `R` phải có trước khi dựng khung).
//!
//! Lượt duyệt thuần theo đúng quy tắc của đường vẽ (`Gpu::add_list`): tấm ở lớp chính, kể cả trong nhóm clip và segment. Tấm
//! không hiện (opacity 0, ngoài clip hay ngoài đích) không đọc gì. Tấm trong viewport luôn dùng nền đặc (ADR 0019 QĐ-5), tấm
//! lồng trong lớp chưa được vẽ (`layer_bounds::DRAW_NESTING`): cả hai không tính.

use crate::display_list::{DisplayList, Primitive};

use super::clip::PixelRect;
use super::layer_bounds::{DRAW_NESTING, layer_shape_box, nested_skipped};
use super::layer_decide::OpacityClass;

#[cfg(test)]
pub(crate) mod tests;

/// Số tấm nền của `list` sẽ đọc cảnh khi vẽ ở `scale` lên đích `physical`. Danh sách không có tấm nào: không duyệt.
pub(crate) fn scene_readers(list: &DisplayList, scale: f32, physical: (u32, u32)) -> u32 {
    if list.backdrop_count() == 0 {
        return 0;
    }
    let mut readers = 0_u32;
    let full = PixelRect::full(physical);
    nested_skipped(list, scale, full, DRAW_NESTING, &mut |leaf, clip| {
        if let Primitive::Layer(layer) = leaf
            && layer.backdrop().is_some()
            && OpacityClass::of(layer.opacity()) != OpacityClass::Zero
            && layer_shape_box(layer.shape(), scale)
                .pixel_box()
                .is_some_and(|shape| clip.pixel_box().intersect(shape).is_some())
        {
            readers = readers.saturating_add(1);
        }
    });
    readers
}
