//! Phần riêng của cây chưa có bộ đếm lời gọi path và chưa có kho (`main`, cây f2) của `path_ab.rs`; `prepare_ab.sh` chép
//! thành `src/offscreen/path_ab/hooks.rs`. f3 thêm `ab_hooks_lone.rs`, f4 thêm `ab_hooks_store.rs`, cùng bốn hàm.

use crate::offscreen::OffscreenRenderer;

/// Số mục sống của kho lưới GPU; `None`: cây không có kho.
pub(super) fn resident_len(_: &OffscreenRenderer) -> Option<usize> {
    None
}

/// Thu hồi mọi mục rảnh của kho; không có kho thì không làm gì.
pub(super) fn evict_resident(_: &mut OffscreenRenderer) {}

/// Số lời gọi `draw_indexed` của path trong khung vừa vẽ; `None`: cây không có bộ đếm.
pub(super) fn path_draw_calls(_: &OffscreenRenderer) -> Option<u64> {
    None
}

pub(super) fn store_kind() -> &'static str {
    "none"
}
