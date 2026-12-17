//! Chọn số mẫu của khung theo ngân sách (WP-MSAA b4, `changes/WP-MSAA.md` 3.5): phần thuần CPU, không `wgpu`, chỉ đọc sổ
//! của pool và [`Accounting`]. Hành động theo kết quả (thả ô, thả `R`, cấp attachment, đếm hạ mẫu) ở `draw.rs`
//! (`Gpu::grant_attachments`).
//!
//! [`AttachmentRetry`]: thời gian chờ sau khi GPU hết bộ nhớ thật lúc tạo attachment, như của `R`.

use super::retained::policy::RETRY_AFTER_FRAMES;
use super::targets::book::{FramePins, PoolBook, Quota, TargetDesc, TargetOwner};
use crate::resource::{Accounting, Admission, Demand};

/// Nhánh của một khung xin attachment nhiều mẫu. Ba nhánh đầu vẽ nhiều mẫu; thứ tự là thang ADR 0015 QĐ-4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SampleChoice {
    /// N1: vừa khi giữ nguyên mọi thứ.
    Keep,
    /// N2: vừa khi thả mọi ô rảnh của pool.
    ReleaseIdle,
    /// N3: chỉ vừa khi thả ô rảnh rồi thả `R`.
    ReleaseIdleAndScene,
    /// N4: không vừa kể cả khi thả hết, hoặc có tổng tràn `u64`: cả khung 1 mẫu. GIỮ `R` và ô rảnh khác (không
    /// primitive nào bị bỏ nên không có lý do thả chúng), chỉ thả attachment rảnh.
    Single,
}

/// Chọn nhánh cho khung cần các attachment `attachments` (mỗi pass nhiều mẫu một mô tả; mô tả trùng dùng chung MỘT ô,
/// vì mỗi attachment chỉ sống trong pass của nó). `outside`: byte GPU bộ vẽ giữ ngoài pool (`held_without_scene` trừ ô
/// tạm); `live`: byte instance của lớp chính (của viewport con đã nằm trong `pending_instance`). Mọi phép so đi qua
/// [`Accounting::checked_admission`], nên gồm cả `reserved_gpu`, `pending_instance` và phía CPU. Chỉ đọc.
///
/// Không đi qua `Admit::admit`: hàm đó thả `R` cả khi từ chối (đúng cho primitive, vì bỏ primitive là mất nội dung);
/// ở đây làm vậy thì mỗi khung thiếu chỗ sẽ thả rồi cấp lại `R`.
///
/// Tiền đề (I-11):
/// - mọi tổng cộng bằng phép có kiểm tràn; tràn ở bất kỳ phép nào ⇒ [`SampleChoice::Single`];
/// - `rảnh ≤ giữ`: hai số lấy từ cùng một lần duyệt sổ ([`PoolBook::transient_bytes`]);
/// - cỡ khác 0: `TargetDesc::msaa` đã chặn (bản debug);
/// - không ai khác xin chỗ giữa lúc so và lúc tạo: bộ vẽ giữ `&mut Gpu` và `Accounting` thuộc một bộ vẽ. Nếu về sau dựng
///   lớp song song thì hàm này phải thành "lập kế hoạch → giữ chỗ cả nhóm → tạo".
pub(crate) fn choose_samples<Q: Quota>(
    acct: &Accounting,
    book: &PoolBook<Q>,
    pins: &FramePins,
    outside: u64,
    live: u64,
    attachments: &[TargetDesc],
) -> SampleChoice {
    branch(acct, book, pins, outside, live, attachments).unwrap_or(SampleChoice::Single)
}

/// [`choose_samples`], với `None` là tràn số hoặc không vừa nhánh nào (N4).
fn branch<Q: Quota>(
    acct: &Accounting,
    book: &PoolBook<Q>,
    pins: &FramePins,
    outside: u64,
    live: u64,
    attachments: &[TargetDesc],
) -> Option<SampleChoice> {
    // `mới`: attachment chưa có ô rảnh cùng khoá; `đủ`: mọi cỡ (sau khi thả ô rảnh thì phải tạo lại hết).
    let (mut missing, mut all) = (0_u64, 0_u64);
    for (i, desc) in attachments.iter().enumerate() {
        // Tới v(v − 1)/2 phép so khi `v` mô tả khác nhau hết; b4 chỉ truyền một. b5 phải xét lại (WP-MSAA 3.5).
        if attachments[..i].contains(desc) {
            continue;
        }
        let bytes = desc.checked_bytes()?;
        all = all.checked_add(bytes)?;
        if !book.has_idle(desc) {
            missing = missing.checked_add(bytes)?;
        }
    }
    let transient = book.transient_bytes(pins)?;
    let scene = book.bytes_of(TargetOwner::Scene);
    let held = outside.checked_add(transient.total)?;
    let demand = |gpu| Demand { gpu, instance: 0 };
    if acct.checked_admission(held, scene, live, demand(missing))? == Admission::Fits {
        return Some(SampleChoice::Keep);
    }
    debug_assert!(
        transient.idle <= held,
        "ô rảnh nhiều hơn phần giữ ({} > {held})",
        transient.idle
    );
    let held = held.checked_sub(transient.idle)?;
    match acct.checked_admission(held, scene, live, demand(all))? {
        Admission::Fits => Some(SampleChoice::ReleaseIdle),
        Admission::FitsAfterShed => Some(SampleChoice::ReleaseIdleAndScene),
        Admission::NoFit { .. } => None,
    }
}

/// Chờ sau khi cấp attachment lỗi: sổ còn chỗ mà GPU báo lỗi ở lần thử vừa TẠO attachment (hết bộ nhớ thật), thì
/// [`RETRY_AFTER_FRAMES`] lần thử sau đi 1 mẫu thay vì lỗi lại y hệt mỗi khung; `ResourceBudget` đổi thì thử lại ngay.
/// Cùng luật với `R` (`SceneMachine::end_attempt`), nhưng đếm theo LẦN THỬ khung: lần thử vẽ hai lượt (atlas glyph đầy)
/// hỏi hai lần, được cùng một câu trả lời và chỉ bớt một.
#[derive(Debug, Default)]
pub(crate) struct AttachmentRetry {
    /// Lần thử đang chạy đã tạo attachment mới.
    fresh: bool,
    /// Số lần thử còn phải chờ.
    wait: u32,
    /// Câu trả lời của lần thử đang chạy; `None`: chưa hỏi.
    decided: Option<bool>,
    /// Ngân sách `(GPU, CPU)` lúc lỗi.
    failed_budget: (u64, u64),
}

impl AttachmentRetry {
    /// Đầu lần thử (`Gpu::begin_attempt`): lượt vẽ đầu tiên xin nhiều mẫu sẽ quyết lại.
    pub(crate) fn begin_attempt(&mut self) {
        self.decided = None;
    }

    /// Lần thử này có phải chờ không. Gọi ở mỗi lượt vẽ xin nhiều mẫu; chỉ lần gọi đầu của lần thử quyết và bớt một.
    pub(crate) fn blocks(&mut self, budget: (u64, u64)) -> bool {
        if let Some(waiting) = self.decided {
            return waiting;
        }
        if budget != self.failed_budget {
            self.wait = 0;
        }
        let waiting = self.wait > 0;
        self.wait = self.wait.saturating_sub(1);
        self.decided = Some(waiting);
        waiting
    }

    /// Lần thử này vừa tạo một attachment mới.
    pub(crate) fn created(&mut self) {
        self.fresh = true;
    }

    /// Kết cục của lần thử; `true`: cấp attachment lỗi, người gọi thả attachment rảnh (texture có thể hỏng).
    pub(crate) fn end_attempt(&mut self, scope_error: bool, budget: (u64, u64)) -> bool {
        let failed = std::mem::take(&mut self.fresh) && scope_error;
        if failed {
            self.wait = RETRY_AFTER_FRAMES;
            self.failed_budget = budget;
        }
        failed
    }
}

#[cfg(test)]
mod tests;
