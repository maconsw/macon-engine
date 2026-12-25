//! Tiến độ GPU của sổ pool (`changes/WP-LAYER-POOL.md` 3.3.3): khi nào byte chờ GPU của ô đã thả được trả.
//!
//! Callback của wgpu chỉ ghi ô tiến độ (`SubmitMarks`); chủ sổ rút ô đó ở các mốc của mình. Mất device cũng vậy: callback
//! chỉ đặt cờ của `GpuHealth`, mọi mốc của chủ sổ gọi [`Progress::note_device_lost`] trước việc khác. Không đường nào ở đây
//! chờ hay hỏi GPU.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::gpu::textures::SubmitMarks;
use crate::resource::GpuHealth;
use crate::resource::ledger::ResourceLedger;

/// Tiến độ GPU của một sổ pool.
pub(super) struct Progress {
    health: Arc<GpuHealth>,
    marks: SubmitMarks,
    /// Đã báo mất device cho sổ (đúng một lần).
    lost_noted: bool,
    /// Mốc submit lớn nhất đã có callback theo dõi.
    watched: u64,
    /// Coi như báo của GPU chưa tới (chỉ test).
    #[cfg(test)]
    pub(super) withheld: bool,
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
            #[cfg(test)]
            withheld: false,
            #[cfg(test)]
            losses: 0,
        }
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

    /// Ghi nhận mất device: lần đầu thấy cờ thì mọi byte chờ của device cũ rời `ledger`. Trả `true` nếu
    /// device đã mất.
    pub(super) fn note_device_lost(&mut self, ledger: &mut ResourceLedger) -> bool {
        if !self.health.is_lost() {
            return false;
        }
        if !self.lost_noted {
            self.lost_noted = true;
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
        queue.on_submitted_work_done(move || {
            cell.fetch_max(mark, Ordering::Release);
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
}
