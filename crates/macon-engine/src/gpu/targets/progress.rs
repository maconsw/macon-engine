//! Tiến độ GPU của sổ pool và hẹn bảo trì nội bộ (`changes/WP-LAYER-POOL.md` 3.3.3, Q-P16): khi nào byte chờ GPU của ô đã
//! thả được trả, và khi nào vòng lặp cửa sổ phải thức để trả chúng dù không có khung nào.
//!
//! Callback của wgpu chỉ ghi ô tiến độ (`SubmitMarks`); chủ sổ rút ô đó ở các mốc của mình. Mất device cũng vậy: callback
//! chỉ đặt cờ của `GpuHealth`, mọi mốc của chủ sổ gọi [`Progress::note_device_lost`] trước việc khác. Không đường nào ở đây
//! chờ GPU; `poll` không chặn chỉ có ở [`Progress::maintain_idle`], sau hẹn, tối đa một lần mỗi [`T_MIN`].

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::gpu::retry::T_MIN;
use crate::gpu::textures::{SubmitMarks, poll_checked};
use crate::resource::GpuHealth;
use crate::resource::ledger::ResourceLedger;
use crate::time::Instant;

/// Việc gọi sau khi callback GPU xong ghi ô tiến độ (chỉ web: đánh thức vòng lặp).
pub(crate) type GpuDoneHook = Arc<dyn Fn() + Send + Sync>;

/// Tiến độ GPU của một sổ pool.
pub(super) struct Progress {
    health: Arc<GpuHealth>,
    marks: SubmitMarks,
    /// Đã báo mất device cho sổ (đúng một lần).
    lost_noted: bool,
    /// Mốc submit lớn nhất đã có callback theo dõi.
    watched: u64,
    /// Hẹn bảo trì: đặt một lần khi thấy byte chờ, giữ tới khi chạy hoặc hết byte chờ.
    due: Option<Instant>,
    hook: Option<GpuDoneHook>,
    /// Coi như báo của GPU chưa tới (chỉ test).
    #[cfg(test)]
    pub(super) withheld: bool,
    /// Số lần `maintain_idle` đã `poll` device (chỉ test).
    #[cfg(test)]
    pub(super) polls: u64,
    /// Số lần báo mất device cho sổ (chỉ test).
    #[cfg(test)]
    pub(super) losses: u64,
}

impl Progress {
    pub(super) fn new(health: Arc<GpuHealth>) -> Self {
        Self {
            health,
            marks: SubmitMarks::default(),
            lost_noted: false,
            watched: 0,
            due: None,
            hook: None,
            #[cfg(test)]
            withheld: false,
            #[cfg(test)]
            polls: 0,
            #[cfg(test)]
            losses: 0,
        }
    }

    pub(super) fn set_hook(&mut self, hook: GpuDoneHook) {
        self.hook = Some(hook);
    }

    /// Ô mà callback của các submit hiện tại ghi vào (chỉ test).
    #[cfg(test)]
    pub(super) fn cell(&self) -> Arc<std::sync::atomic::AtomicU64> {
        self.marks.cell()
    }

    /// Cấp mốc cho submit vừa gửi.
    pub(super) fn issue(&mut self) -> u64 {
        self.marks.issue()
    }

    /// Ghi nhận mất device: lần đầu thấy cờ thì mọi byte chờ của device cũ rời `ledger` và hẹn bị huỷ. Trả `true` nếu
    /// device đã mất.
    pub(super) fn note_device_lost(&mut self, ledger: &mut ResourceLedger) -> bool {
        if !self.health.is_lost() {
            return false;
        }
        if !self.lost_noted {
            self.lost_noted = true;
            self.due = None;
            self.marks.device_lost();
            ledger.device_lost();
            #[cfg(test)]
            {
                self.losses += 1;
            }
        }
        true
    }

    /// Nhờ GPU báo khi xong submit cuối, nếu `ledger` còn byte chờ và chưa nhờ cho submit đó. Gọi sau khi khung đã đóng:
    /// ô của khung chỉ rời pool lúc đó.
    pub(super) fn watch(&mut self, queue: &wgpu::Queue, ledger: &ResourceLedger) {
        let mark = self.marks.issued();
        if self.watched == mark || ledger.pending_release() == 0 || self.health.is_lost() {
            return;
        }
        self.watched = mark;
        let cell = self.marks.cell();
        let hook = self.hook.clone();
        queue.on_submitted_work_done(move || {
            cell.fetch_max(mark, Ordering::Release);
            if let Some(hook) = hook {
                hook();
            }
        });
    }

    /// Rút tiến độ mà callback đã ghi vào `ledger`; trả số byte vừa về. Không chạm device.
    pub(super) fn drain(&mut self, ledger: &mut ResourceLedger) -> u64 {
        if self.note_device_lost(ledger) {
            return 0;
        }
        #[cfg(test)]
        if self.withheld {
            return 0;
        }
        self.marks.drain(ledger)
    }

    /// Người gọi vừa chờ GPU xong mọi submit.
    pub(super) fn gpu_idle(&mut self, ledger: &mut ResourceLedger) {
        if !self.note_device_lost(ledger) {
            self.marks.finish(self.marks.issued(), ledger);
        }
    }

    /// Mốc mà vòng lặp phải thức để bảo trì; `None` khi không còn byte chờ hoặc device đã mất. Đặt một lần, không dời.
    /// Trên web không có hẹn: callback GPU xong tự đánh thức vòng lặp, nên ở đây chỉ bảo đảm đã có callback.
    pub(super) fn deadline(
        &mut self,
        queue: &wgpu::Queue,
        ledger: &mut ResourceLedger,
        now: Instant,
    ) -> Option<Instant> {
        if self.note_device_lost(ledger) || ledger.pending_release() == 0 {
            self.due = None;
            return None;
        }
        if cfg!(target_arch = "wasm32") {
            self.watch(queue, ledger);
            return None;
        }
        if self.due.is_none() {
            self.due = now.checked_add(T_MIN);
        }
        self.due
    }

    /// Bảo trì khi tới hẹn: hỏi GPU một lần, không chờ, rồi rút tiến độ. Trả số byte vừa về; chưa tới hẹn thì không làm gì.
    /// Không xin khung nào.
    pub(super) fn maintain_idle(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ledger: &mut ResourceLedger,
        now: Instant,
    ) -> u64 {
        if self.due.is_none_or(|due| now < due) {
            return 0;
        }
        self.due = None;
        // Trước `poll`: không hỏi một device đã mất.
        if self.note_device_lost(ledger) {
            return 0;
        }
        self.watch(queue, ledger);
        #[cfg(test)]
        {
            self.polls += 1;
        }
        // Lỗi duy nhất đáng kể là mất device; `drain` đọc cờ của nó ngay sau đây (callback có thể vừa chạy trong `poll`).
        let _ = poll_checked(device, &self.health, wgpu::PollType::Poll);
        let freed = self.drain(ledger);
        if ledger.pending_release() > 0 {
            self.due = now.checked_add(T_MIN);
        }
        freed
    }
}
