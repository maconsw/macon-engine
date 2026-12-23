//! Danh tính của tập clip bo góc trong damage (WP-CLIP 3.5): bảng đổi GIÁ TRỊ của tập (đủ bit của các số `f32`) thành một
//! số nguyên sống qua khung, để mục segment chỉ mang thêm 4 byte
//! thay vì cả tập (`damage::Child` lớn thêm 8 byte vì căn lề).
//!
//! Ngưỡng của bảng chỉ xét ở đầu khung ([`ClipInterner::is_over`]): xoá giữa khung sẽ cho hai tập khác nhau cùng một số.
//! Xoá bảng luôn đi cùng bỏ bản ghi khung trước ([`super::DamageTracker::forget`]), nên số cũ không bao giờ được so với
//! số mới.

use std::collections::HashMap;

use crate::display_list::MAX_ROUNDED_CLIP_DEPTH;

/// Ngưỡng nhỏ nhất của bảng (số tập).
const MIN_LIMIT: u32 = 1024;

/// Giá trị của một tập clip bo góc: bit của `x, y, w, h, r` (pixel) của từng hình, từ ngoài vào trong. `-0` khác `0`: chỉ
/// gây vẽ thừa.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct ClipKey {
    len: usize,
    shapes: [[u32; 5]; MAX_ROUNDED_CLIP_DEPTH],
}

impl ClipKey {
    /// Giá trị của các hình `shapes`, nhiều nhất [`MAX_ROUNDED_CLIP_DEPTH`].
    pub(crate) fn new(shapes: impl Iterator<Item = [u32; 5]>) -> Self {
        let mut key = Self::default();
        for (slot, shape) in key.shapes.iter_mut().zip(shapes) {
            *slot = shape;
            key.len += 1;
        }
        key
    }
}

/// Số của một tập clip bo góc ([`ClipInterner`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClipShapeId(u32);

impl ClipShapeId {
    /// Không có clip bo góc.
    pub(crate) const NONE: Self = Self(0);
}

/// Bảng số.
#[derive(Debug, Default)]
pub(super) struct ClipInterner {
    ids: HashMap<ClipKey, ClipShapeId>,
    /// Số tập mà từ đó đầu khung xoá bảng; đặt lại sau mỗi khung dựng bảng từ rỗng.
    limit: u32,
    /// Khung đang ghi bắt đầu với bảng rỗng.
    from_empty: bool,
}

impl ClipInterner {
    /// Bảng đã tới ngưỡng: đầu khung phải bỏ bản ghi khung trước cùng bảng.
    pub(super) fn is_over(&self) -> bool {
        !self.ids.is_empty() && self.ids.len() as u64 >= u64::from(self.limit)
    }

    /// Xoá bảng. Chỉ đúng khi không còn bản ghi nào giữ số cũ.
    pub(super) fn clear(&mut self) {
        self.ids.clear();
    }

    /// Đầu khung, sau khi đã xét ngưỡng.
    pub(super) fn begin(&mut self) {
        self.from_empty = self.ids.is_empty();
    }

    /// Cuối khung. Ngưỡng theo cỡ thật của cảnh: cảnh tĩnh nhiều hơn [`MIN_LIMIT`] tập không bị xoá bảng ở mọi khung.
    pub(super) fn finish(&mut self) {
        if self.from_empty {
            self.limit = limit_after(self.ids.len());
        }
    }

    /// Số của `key`; `None` khi hết số.
    pub(super) fn intern(&mut self, key: ClipKey) -> Option<ClipShapeId> {
        if let Some(&id) = self.ids.get(&key) {
            return Some(id);
        }
        let id = ClipShapeId(next_id(self.ids.len())?);
        self.ids.insert(key, id);
        Some(id)
    }

    /// Số tập trong bảng.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.ids.len()
    }
}

/// Số kế tiếp của bảng đang có `len` tập, bắt đầu từ 1; `None` khi đã cấp hết `u32`.
pub(super) fn next_id(len: usize) -> Option<u32> {
    u32::try_from(len).ok()?.checked_add(1)
}

/// Ngưỡng của bảng sau một khung dựng nó từ rỗng tới `len` tập.
pub(super) fn limit_after(len: usize) -> u32 {
    u32::try_from(len.saturating_mul(2)).map_or(u32::MAX, |twice| twice.max(MIN_LIMIT))
}
