//! Chọn số mẫu của khung theo ngân sách (WP-MSAA b4, `changes/WP-MSAA.md` 3.5): phần thuần CPU, không `wgpu`, chỉ đọc sổ
//! của pool và [`Accounting`]. Hành động theo kết quả (thả ô, thả `R`, cấp attachment, đếm hạ mẫu) ở `draw.rs`
//! (`Gpu::grant_attachments`).
//!
//! [`AttachmentRetry`]: thời gian chờ sau khi GPU hết bộ nhớ thật lúc tạo attachment, như của `R`.

use super::retained::policy::RETRY_AFTER_FRAMES;
use super::targets::book::{FramePins, PoolBook, Quota, TargetDesc, TargetOwner};
use crate::graphics::msaa::Msaa;
use crate::resource::{Accounting, Admission, Demand};

/// Số mẫu mà một pass vẽ XIN theo cấu hình `msaa` (WP-PATH 3.10); `has_path`: pass có ít nhất một lượt path. `Off`: 1;
/// `X4`: 4 cho mọi pass; `Auto`: 4 chỉ cho pass có path.
pub(crate) fn requested_samples(msaa: Msaa, has_path: bool) -> u32 {
    match msaa {
        Msaa::Auto if !has_path => 1,
        _ => msaa.samples(),
    }
}

/// Số mẫu HIỆU LỰC của một pass: số nó xin ([`requested_samples`]) sau nhánh `choice` của khung. Pass gốc cho số mẫu mà
/// bộ chọn đường của `R` nhận (I-9, WP-PATH 3.10).
pub(crate) fn pass_samples(msaa: Msaa, choice: SampleChoice, has_path: bool) -> u32 {
    choice.samples(requested_samples(msaa, has_path))
}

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

impl SampleChoice {
    /// Số mẫu HIỆU LỰC của khung xin `requested` mẫu: 1 ở nhánh [`SampleChoice::Single`], không thì đúng số đã xin. Đây là
    /// số mẫu mà bộ chọn đường của `R` nhận (I-9, `FrameInput::samples`), không phải cấu hình.
    pub(crate) fn samples(self, requested: u32) -> u32 {
        match self {
            Self::Single => 1,
            Self::Keep | Self::ReleaseIdle | Self::ReleaseIdleAndScene => requested,
        }
    }
}

/// Chọn nhánh cho khung cần các attachment `attachments`: mỗi CỠ một mô tả, tăng dần theo cỡ ([`distinct`]), vì các pass
/// cùng cỡ dùng chung một ô (mỗi attachment chỉ sống trong pass của nó). `outside`: byte GPU bộ vẽ giữ ngoài pool
/// (`held_without_scene` trừ ô tạm); `live`: byte instance của lớp chính (của viewport con đã nằm trong `pending_instance`). `scene_reads`: xem [`room_for`]. Mọi phép so đi qua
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
    scene_reads: bool,
) -> SampleChoice {
    debug_assert!(
        attachments.is_sorted_by(|a, b| a.size < b.size),
        "mỗi cỡ một mô tả, tăng dần: {attachments:?}"
    );
    room_for(acct, book, pins, outside, live, attachments, scene_reads)
        .unwrap_or(SampleChoice::Single)
}

/// Các phần tử khác nhau của `items`, tăng dần: `O(n log n)` phép so, không so từng đôi (3.5: số viewport của một khung
/// không bị chặn).
pub(super) fn distinct<T: Ord>(mut items: Vec<T>) -> Vec<T> {
    items.sort_unstable();
    items.dedup();
    items
}

/// Nhánh N1–N3 đầu tiên có chỗ cho mọi target của `targets` (khác nhau từng đôi, mỗi mô tả một ô); `None` là tràn số hoặc
/// không vừa nhánh nào (N4). Tham số khác như [`choose_samples`]; ô 3D (`gpu/scene3d.rs`) cũng dùng hàm này.
/// `scene_reads`: khung đọc `R` (backdrop), nên `R` là phần đang giữ và không nhánh nào thả nó (ADR 0015 QĐ-4 bước 3).
pub(super) fn room_for<Q: Quota>(
    acct: &Accounting,
    book: &PoolBook<Q>,
    pins: &FramePins,
    outside: u64,
    live: u64,
    targets: &[TargetDesc],
    scene_reads: bool,
) -> Option<SampleChoice> {
    // `mới`: target chưa có ô rảnh cùng khoá; `đủ`: mọi target (sau khi thả ô rảnh thì phải tạo lại hết).
    let (mut missing, mut all) = (0_u64, 0_u64);
    for desc in targets {
        let bytes = desc.checked_bytes()?;
        all = all.checked_add(bytes)?;
        if !book.has_idle(desc) {
            missing = missing.checked_add(bytes)?;
        }
    }
    let transient = book.transient_bytes(pins)?;
    let mut scene = book.bytes_of(TargetOwner::Scene);
    let mut held = outside.checked_add(transient.total)?;
    if scene_reads {
        held = held.checked_add(scene)?;
        scene = 0;
    }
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

    /// Còn phải chờ, nếu ngân sách không đổi (chỉ test).
    #[cfg(test)]
    pub(crate) fn waits(&self) -> bool {
        self.wait > 0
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
