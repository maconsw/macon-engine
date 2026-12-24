//! Ngân sách hiệu dụng `B_eff` của target hiệu ứng sau OOM thật (WP-LAYER b10, `changes/WP-LAYER.md` 3.11; ADR 0019 8.2):
//! máy trạng thái Bình thường → Hạ sau OOM thật → Phục hồi, nhãn ngân sách của khung và quy tắc xét kết quả tới muộn.
//!
//! Thuần dữ liệu: không wgpu, không đọc đồng hồ (người gọi đưa `now`). Người gọi lập mỗi khung bằng
//! [`EffectBudget::plan`], giữ [`BudgetLabel`] trong bản ghi khung, rồi báo kết quả GPU của khung kèm chính nhãn đó bằng
//! [`EffectBudget::settle`]. Số byte `U_k` đi kèm kết quả là của bản ghi khung lúc submit, không phải của sổ lúc kết quả tới.
//! Máy không thu hồi gì và không đổi `max_gpu_bytes`: nó chỉ cho biết khung lập sau được dùng bao nhiêu.
//!
//! Chưa nối vào khung (phần còn lại của b10, sau b9); chỉ test dùng.

#![cfg_attr(not(test), allow(dead_code))]

use std::time::Duration;

use crate::time::Instant;

#[cfg(test)]
mod tests;

/// Hệ số hạ `α`, phần nghìn. Chưa nghiệm thu: ĐO-OOM (ADR 0019 8.1) đo và chốt.
pub(crate) const LOWERING_PERMILLE: u64 = 750;

/// `T_RETRY(1)`: khoảng tối thiểu từ lần đổi `B_eff` hay lần thử trước tới lần thử kế, và hạn của lần thử đầu.
pub(crate) const T_RETRY_MIN: Duration = Duration::from_millis(500);

/// Trần của `T_RETRY(n)`.
pub(crate) const T_RETRY_MAX: Duration = Duration::from_secs(8);

/// Số lần thử nâng thất bại liên tiếp mà sau đó máy thôi thử theo hạn.
pub(crate) const N_RETRY_MAX: u32 = 6;

/// Nhãn ngân sách của một khung, ghi lúc lập kế hoạch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BudgetLabel {
    /// Thứ tự lập kế hoạch.
    frame: u64,
    /// `h_k`: thế hệ hạ.
    lowering: u64,
    /// `p_k`: lần thử nâng chưa chốt lúc lập khung.
    probe: Option<u64>,
    /// `B_k`: ngân sách khung đã dùng (`None`: không giới hạn).
    budget: Option<u64>,
    /// `e_k`: thế hệ device.
    device: u64,
}

impl BudgetLabel {
    /// Trần byte target hiệu ứng nhóm Khung của khung này; `None`: không giới hạn (`FrameStats::effect_budget_bytes`).
    pub(crate) fn budget(&self) -> Option<u64> {
        self.budget
    }

    /// Khung thuộc một lần thử nâng (`FrameStats::effect_budget_probe`).
    pub(crate) fn is_probe(&self) -> bool {
        self.probe.is_some()
    }
}

/// Kết quả GPU của một khung. `used` là `U_k`: byte các ô vật lý khác nhau mà khung giữ cho target hiệu ứng lúc submit.
/// Từ chối của sổ, `held_over_budget` và OOM của thao tác texture không phải kết quả loại này: không báo chúng ở đây.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameResult {
    /// Không lỗi.
    Clean { used: u64 },
    /// OOM thật bắt được ở error scope của khung.
    Oom { used: u64 },
    /// Lỗi validation.
    Validation,
}

/// Bộ đếm cộng dồn (`Diagnostics::effect_budget_*`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct EffectBudgetCounters {
    pub(crate) lowerings: u64,
    pub(crate) restores: u64,
    pub(crate) probe_failures: u64,
    pub(crate) floor_hits: u64,
}

/// Máy trạng thái của `B_eff`. Bình thường khi `budget` là `None`; Phục hồi khi `open` có lần thử.
#[derive(Debug, Clone, Default)]
pub(crate) struct EffectBudget {
    /// `B_eff`; `None`: không giới hạn.
    budget: Option<u64>,
    /// `S`: giá trị `B_eff` trước mỗi lần hạ chưa được phục hồi.
    stack: Vec<Option<u64>>,
    /// `g_B`: tăng mỗi lần `B_eff` đổi.
    generation: u64,
    /// `h_B`: tăng mỗi lần hạ và khi mất device.
    lowering: u64,
    /// `e_D`: tăng khi mất device.
    device: u64,
    /// `P_sạch`: `U` của khung sạch lập muộn nhất trên device hiện hành.
    clean: u64,
    /// Khung làm nguồn của `clean`.
    clean_frame: Option<u64>,
    /// `n`: số lần thử nâng thất bại liên tiếp.
    failures: u32,
    /// `p`: số lần thử nâng đã bắt đầu.
    probes: u64,
    /// Lần thử chưa chốt.
    open: Option<u64>,
    /// Ngân sách của ứng dụng đổi vì nguyên nhân khác `B_eff` từ lần thử gần nhất.
    outside_change: bool,
    /// Lần đổi `B_eff` hoặc lần thử thất bại gần nhất: mốc của `T_RETRY(n + 1)`.
    since: Option<Instant>,
    /// Lần đổi `B_eff` hoặc lần thử (bắt đầu hay thất bại) gần nhất: mốc của khoảng tối thiểu.
    last: Option<Instant>,
    /// Số khung đã lập.
    frames: u64,
    counters: EffectBudgetCounters,
}

impl EffectBudget {
    /// Lập một khung lúc `now` và trả nhãn của nó. `deficient`: khung trước để lại phần tử bị hạ hay lùi **và** được phép
    /// thử theo hạn (cửa sổ ẩn thì người gọi đưa `false`). Tới hạn thì khung này mở một lần thử nâng: nó, và mọi khung lập
    /// trước khi lần thử chốt, dùng ngân sách trước lần hạ gần nhất.
    pub(crate) fn plan(&mut self, now: Instant, deficient: bool) -> BudgetLabel {
        if deficient && self.due(now) {
            self.probes += 1;
            self.open = Some(self.probes);
            self.outside_change = false;
            self.last = Some(now);
        }
        self.frames += 1;
        BudgetLabel {
            frame: self.frames,
            lowering: self.lowering,
            probe: self.open,
            budget: match self.open {
                Some(_) => self.stack.last().copied().flatten(),
                None => self.budget,
            },
            device: self.device,
        }
    }

    /// Nhận kết quả GPU của khung mang nhãn `label`, tới lúc `now`. Kết quả của các khung đang bay được tới theo thứ tự
    /// bất kỳ. Kết quả của khung lập trên device cũ bị bỏ hoàn toàn. Lần thử chốt bởi kết quả tới đầu tiên của một khung
    /// mang nhãn của nó, kể cả OOM của khung không có target hiệu ứng.
    pub(crate) fn settle(&mut self, label: BudgetLabel, result: FrameResult, now: Instant) {
        if label.device != self.device {
            return;
        }
        let settles = self.open.is_some() && label.probe == self.open;
        match result {
            FrameResult::Clean { used } => {
                if settles {
                    self.open = None;
                    let restored = self.stack.pop().flatten();
                    self.counters.restores += 1;
                    self.change(restored, now);
                }
                if self.clean_frame.is_none_or(|frame| label.frame > frame) {
                    self.clean = used;
                    self.clean_frame = Some(label.frame);
                }
            }
            FrameResult::Oom { .. } if settles => {
                self.open = None;
                self.failures = self.failures.saturating_add(1);
                self.counters.probe_failures += 1;
                self.since = Some(now);
                self.last = Some(now);
            }
            FrameResult::Oom { used } => {
                // OOM cũ: khung lập trước lần hạ gần nhất, hoặc dùng ngân sách lớn hơn ngân sách hiện hành (lần thử đã
                // thất bại hay đã huỷ).
                let current =
                    label.lowering == self.lowering && bytes(label.budget) <= bytes(self.budget);
                if used > 0 && current {
                    self.open = None;
                    self.lower(used, now);
                }
            }
            FrameResult::Validation => {
                if settles {
                    self.open = None;
                }
            }
        }
    }

    /// Hạ một bậc theo `U_k` = `used`, không dưới `P_sạch`; đã ở sàn thì chỉ đếm.
    fn lower(&mut self, used: u64, now: Instant) {
        let from = bytes(self.budget).min(used);
        let share = u128::from(from) * u128::from(LOWERING_PERMILLE) / 1000;
        let lowered = u64::try_from(share).unwrap_or(from).max(self.clean);
        if lowered >= bytes(self.budget) {
            self.counters.floor_hits += 1;
            return;
        }
        self.stack.push(self.budget);
        self.lowering += 1;
        self.counters.lowerings += 1;
        self.change(Some(lowered), now);
    }

    /// Đổi `B_eff` và đặt lại lịch thử.
    fn change(&mut self, budget: Option<u64>, now: Instant) {
        self.budget = budget;
        self.generation += 1;
        self.failures = 0;
        self.since = Some(now);
        self.last = Some(now);
    }

    /// Mất device: về Bình thường, bỏ sàn; kết quả tới muộn của device cũ sẽ bị bỏ.
    pub(crate) fn device_lost(&mut self) {
        *self = Self {
            generation: self.generation + u64::from(self.budget.is_some()),
            lowering: self.lowering + 1,
            device: self.device + 1,
            probes: self.probes,
            frames: self.frames,
            counters: self.counters,
            ..Self::default()
        };
    }

    /// `budget_generation` đổi vì nguyên nhân khác `B_eff` (`set_budget`, thả tài nguyên, `R` về hay đi, đổi cỡ): cho phép
    /// một lần thử không chờ `T_RETRY(n + 1)` và không tính trần số lần, vẫn cách lần đổi hay thử trước `T_RETRY(1)`.
    pub(crate) fn outside_budget_changed(&mut self) {
        self.outside_change = self.budget.is_some();
    }

    /// Hạn của lần thử nâng kế; `None`: không bị hạ, đang có lần thử chưa chốt, hoặc đã hết lượt thử theo hạn.
    pub(crate) fn next_retry_at(&self) -> Option<Instant> {
        if self.budget.is_none() || self.open.is_some() {
            return None;
        }
        let spaced = self.last?.checked_add(T_RETRY_MIN)?;
        if self.outside_change {
            return Some(spaced);
        }
        if self.failures >= N_RETRY_MAX {
            return None;
        }
        let timed = self.since?.checked_add(retry_delay(self.failures))?;
        Some(timed.max(spaced))
    }

    /// Đã tới hạn thử nâng.
    fn due(&self, now: Instant) -> bool {
        self.next_retry_at().is_some_and(|at| now >= at)
    }

    /// `g_B`, thế hệ của `B_eff`: người gọi gộp vào `budget_generation` (đổi `B_eff` không tự gọi
    /// [`EffectBudget::outside_budget_changed`]).
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// Bộ đếm cộng dồn.
    pub(crate) fn counters(&self) -> EffectBudgetCounters {
        self.counters
    }
}

/// Ngân sách thành số để so: không giới hạn là số lớn nhất.
fn bytes(budget: Option<u64>) -> u64 {
    budget.unwrap_or(u64::MAX)
}

/// `T_RETRY(failures + 1)`: 0,5 s nhân đôi sau mỗi lần thất bại, trần 8 s.
fn retry_delay(failures: u32) -> Duration {
    T_RETRY_MIN
        .saturating_mul(1u32.checked_shl(failures).unwrap_or(u32::MAX))
        .min(T_RETRY_MAX)
}
