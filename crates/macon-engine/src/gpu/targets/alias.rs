//! Gán ô vật lý cho target tạm theo khoảng sống trong khung (WP-LAYER-POOL 3.2.2, pha 2 của A1; issue #174).
//!
//! Mỗi target logic của kế hoạch đã giữ sẵn một ô riêng (`held`). [`assign`] quét tuyến tính theo pass dùng đầu: target
//! nào có khoảng sống bắt đầu **sau** pass dùng cuối của một target cùng khoá đầy đủ (`TargetDesc`) thì dùng lại ô của
//! nó. Với mỗi khoá, số ô được dùng bằng độ chồng lớn nhất của các khoảng sống (đồ thị khoảng), nên là ít nhất có thể.
//!
//! Thuần CPU, không `wgpu`, không đổi sổ. Kế hoạch dùng ô đã gán được `FramePlan::validate` kiểm lại bằng K15 và K3.
//! Chưa có bộ vẽ gọi (pa2b nối); chỉ test dùng.

#![cfg_attr(not(test), allow(dead_code))]

use super::book::{PoolSlot, TargetDesc};

#[cfg(test)]
mod tests;

/// Một target logic cần ô.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AliasRequest {
    /// Khoá đầy đủ: chỉ target cùng khoá mới dùng chung ô.
    pub(crate) desc: TargetDesc,
    /// `(pass dùng đầu, pass dùng cuối)` của `FramePlan::spans`; đầu > cuối: không pass nào dùng.
    pub(crate) span: (usize, usize),
    /// Ô target đã giữ lúc dựng, mô tả đúng bằng `desc`; mỗi target một ô khác nhau.
    pub(crate) held: PoolSlot,
}

/// Ô của từng target, cùng thứ tự với `requests`. Duyệt theo pass dùng đầu (bằng nhau thì theo thứ tự khai); trước pass `p`,
/// ô của mọi target có pass cuối `< p` thành rảnh. Target mới lấy ô rảnh cùng khoá có chỉ số nhỏ nhất, không có thì dùng ô
/// đã giữ của chính nó. Target không pass nào dùng giữ ô của nó và không nhường ô đó. Ô đã giữ mà không có trong kết quả
/// là ô thừa (người gọi trả về sổ).
pub(crate) fn assign(requests: &[AliasRequest]) -> Vec<PoolSlot> {
    let mut slots: Vec<PoolSlot> = requests.iter().map(|request| request.held).collect();
    let mut order: Vec<usize> = (0..requests.len())
        .filter(|&i| requests[i].span.0 <= requests[i].span.1)
        .collect();
    order.sort_by_key(|&i| (requests[i].span.0, i));
    // Ô đang có chủ trong khung: `(khoá, pass cuối của chủ hiện tại, ô)`. Rảnh trước pass `p` khi pass cuối `< p`.
    let mut taken: Vec<(TargetDesc, usize, PoolSlot)> = Vec::new();
    for i in order {
        let AliasRequest {
            desc,
            span: (first, last),
            held,
        } = requests[i];
        let free = taken
            .iter_mut()
            .filter(|(key, until, _)| *key == desc && *until < first)
            .min_by_key(|(_, _, slot)| *slot);
        match free {
            Some((_, until, slot)) => {
                *until = last;
                slots[i] = *slot;
            }
            None => taken.push((desc, last, held)),
        }
    }
    slots
}
