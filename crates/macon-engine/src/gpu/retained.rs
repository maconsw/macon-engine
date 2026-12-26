//! Render target bền vững `R` của một bộ vẽ (ADR 0017 QĐ-9, QĐ-9.1, QĐ-9.2; ADR 0015 QĐ-9; WP E-D3a).
//!
//! [`Retained`] giữ máy trạng thái thuần ([`policy::SceneMachine`]) và liên kết với sổ cái bộ nhớ (cache
//! `macon.scene_target`, loại `GpuLayer`, sàn hạn mức = byte của `R` khi giữ). Texture `R` là ô bền
//! `TargetOwner::Scene` của `TargetPool` (WP-RT1 3.9, bước b4), khớp trạng thái (có ô ⇔ trạng thái khác Vắng,
//! trừ lúc yêu cầu thả bị hoãn vì `R` đang bị pin, `TargetPool::drop_scene`). Mọi thao tác có thể thả `R` nhận
//! [`ScenePool`] (pool và pin của khung). Việc vẽ nằm ở `draw.rs` (`Gpu::draw_frame`): dựng instance, tính
//! damage, chọn đường, rồi vẽ thẳng lên đích (D) hoặc vẽ lên `R` và chép sang đích (F).
//!
//! `R` mô tả bằng `TargetDesc::scene` (cỡ đích, định dạng đích, 1 mẫu, usage `RENDER_ATTACHMENT |
//! TEXTURE_BINDING | COPY_SRC`, ngoại lệ E-D3a); máy trạng thái không đổi (`changes/E-D3.md` mục 2, A1).
//!
//! Bật qua `OffscreenConfig::with_retained_target`, hoặc cờ nội bộ của cửa sổ (`gpu/scene_output.rs`). Tắt (mặc định): khung không
//! có tấm nền không có texture, không đăng ký byte nào, đi D y hệt trước. Khung có tấm nền đọc cảnh (`gpu/scene_reads.rs`) có
//! `R` dù cờ tắt; `R` khi đó ở lại tới `policy::K_SCENE` khung hoặc `policy::T_SCENE` sau khung đọc cảnh cuối.
//!
//! # `R` của khung có tấm nền (ADR 0015 QĐ-4 bước 3)
//! `R` cấp trước khi dựng và không bị thả giữa khung: phép nhận chỗ nào chỉ vừa khi thả `R` thì bị từ chối và ghi lại
//! (`SceneHold::keep_scene`), rồi khung được dựng lại MỘT lần không có `R`, mọi tấm nền đặc (`Gpu::draw_with_scene`). Sau đó
//! `R` chỉ được thử lại khi hết hạn chờ, hoặc khi ngân sách hay cỡ khung đổi.

pub(crate) mod policy;
#[cfg(test)]
mod tests;

use crate::memory::{CacheDesc, CacheError, CacheKind, CacheLink, MemoryLedger};
use crate::profile::{DirectReason, SceneTargetState};
use crate::time::Instant;

use super::effect_budget::{T_RETRY_MAX, T_RETRY_MIN};
use super::targets::TargetPool;
use super::targets::book::{Ensured, FramePins, TargetFormat};
use policy::{Decision, FrameOutcome, SceneBudget, SceneCounters, SceneEvent, SceneMachine};

/// Tên cache của `R` trong sổ cái bộ nhớ (bản thể 0, loại `GpuLayer`).
pub(crate) const SCENE_TARGET_NAME: &str = "macon.scene_target";

/// `R` trong pool target của bộ vẽ (WP-RT1 3.9): ô bền `TargetOwner::Scene` của `targets` và pin của khung
/// đang vẽ (`FramePins::EMPTY` ngoài khung). Thả `R` đi qua `TargetPool::drop_scene` (hoãn nếu `R` bị pin).
pub(crate) struct ScenePool<'a> {
    pub(crate) targets: &'a mut TargetPool,
    pub(crate) pins: &'a FramePins,
}

/// Ngân sách của bộ vẽ khi cấp `R` (trần cứng, đuổi mục rảnh) cộng ô `R` của pool: bộ chọn đường
/// ([`Retained::select`]) và sự kiện ngoài lượt chọn ([`ScenePool`]) cùng thả `R` qua `drop_texture`.
pub(crate) trait SceneStore: SceneBudget {
    /// Pool và pin của khung.
    fn pool(&mut self) -> ScenePool<'_>;
}

impl SceneBudget for ScenePool<'_> {
    fn hard_fits(&mut self, _bytes: u64) -> bool {
        false
    }
    fn reserve(&mut self, _bytes: u64) -> bool {
        false
    }
    fn release(&mut self, _bytes: u64) {}
    fn drop_texture(&mut self) {
        self.targets.drop_scene(self.pins);
    }
    fn evict_idle(&mut self) {}
}

impl SceneStore for ScenePool<'_> {
    fn pool(&mut self) -> ScenePool<'_> {
        ScenePool {
            targets: self.targets,
            pins: self.pins,
        }
    }
}

/// `R` của một bộ vẽ: máy trạng thái và liên kết sổ cái; texture là ô `Scene` của `TargetPool`.
///
/// Thả `R` chỉ qua `SceneMachine::drop_scene` (thả ô của pool qua [`LedgerOnly`] RỒI trả byte về sổ). Khi bộ
/// vẽ bị huỷ, `Gpu::targets` (khai báo trước `Gpu::retained`) được thả trước, nên texture `R` cũng được thả
/// trước khi liên kết sổ hủy đăng ký.
pub(crate) struct Retained {
    machine: SceneMachine,
    /// Liên kết cache `macon.scene_target`; chỉ có khi cờ bật (hoặc `R` còn giữ ngay sau khi tắt).
    memory: Option<CacheLink>,
    /// Sổ đã gắn (`Gpu::attach_memory`), để đăng ký khi bật cờ.
    ledger: Option<MemoryLedger>,
    /// Cờ damage rendering của bộ vẽ (`OffscreenConfig::with_retained_target`).
    enabled: bool,
    /// Quyết định của lần vẽ gần nhất, chờ kết cục (lỗi scope chỉ biết sau khi bộ vẽ lấy kết quả scope).
    pending: Option<Pending>,
    /// `R` được giữ cho khung đang dựng: phép nhận chỗ không thả nó.
    holding: bool,
    /// Có phép nhận chỗ của khung đang dựng thiếu chỗ vì `R` được giữ.
    short: bool,
    /// Lần thử đang chạy đã dùng lượt dựng lại của nó.
    rebuilt: bool,
    /// Chờ sau lần khung phải bỏ `R` để đủ chỗ.
    wait: Option<Wait>,
    /// Lúc vẽ khung đọc cảnh gần nhất.
    last_read: Option<Instant>,
}

/// Lần chờ trước khi thử cấp lại `R` cho tấm nền (ADR 0015 QĐ-15: theo đồng hồ, không theo số khung).
#[derive(Debug, Clone, Copy)]
struct Wait {
    until: Instant,
    /// Số lần liên tiếp phải bỏ `R`.
    tries: u32,
    /// Đã tới hạn: khung này được thử.
    due: bool,
    /// Ngân sách và cỡ khung lúc bỏ `R`; đổi thì thử lại ngay.
    budget: (u64, u64),
    size: Option<(u32, u32)>,
}

/// Lần vẽ đã encode, chờ biết error scope.
#[derive(Clone, Copy)]
struct Pending {
    decision: Decision,
    dropped: bool,
    /// Số mẫu của pass lớp chính trong kế hoạch đã encode.
    samples: u32,
}

impl Retained {
    /// Chưa có `R`, cờ tắt; `format` là định dạng đích của bộ vẽ (định dạng của `R`).
    pub(crate) fn new(format: TargetFormat) -> Self {
        Self {
            machine: SceneMachine::new(format),
            memory: None,
            ledger: None,
            enabled: false,
            pending: None,
            holding: false,
            short: false,
            rebuilt: false,
            wait: None,
            last_read: None,
        }
    }

    /// Bật/tắt damage rendering cho các khung sau (tắt: khung kế bỏ `R` rồi hủy đăng ký cache). Bật thì
    /// đăng ký cache `macon.scene_target` vào sổ đã gắn (nếu có).
    pub(crate) fn set_enabled(&mut self, enabled: bool) -> Result<(), CacheError> {
        self.enabled = enabled;
        if !enabled && self.machine.size().is_none() {
            // Không còn `R` để bỏ ở khung kế: hủy đăng ký ngay.
            self.memory = None;
        }
        self.link(false)
    }

    /// Đăng ký cache khi cờ bật hoặc khung đọc cảnh (`reads`), nếu chưa đăng ký. Ngoài ra KHÔNG đăng ký: một cache
    /// `GpuLayer` thêm vào sẽ chia lại hạn mức của pool viewport (trọng số), trái với "cờ tắt y như trước".
    fn link(&mut self, reads: bool) -> Result<(), CacheError> {
        if (self.enabled || reads)
            && self.memory.is_none()
            && let Some(ledger) = &self.ledger
        {
            self.memory = Some(CacheLink::register(
                ledger,
                CacheDesc::new(SCENE_TARGET_NAME, CacheKind::GpuLayer),
            )?);
        }
        Ok(())
    }

    pub(crate) fn enabled(&self) -> bool {
        self.enabled
    }

    /// Xem [`SceneMachine::scene_reads`].
    pub(crate) fn scene_reads(&self) -> bool {
        self.machine.scene_reads()
    }

    /// Trạng thái công khai của `R`.
    pub(crate) fn state(&self) -> SceneTargetState {
        self.machine.state()
    }

    /// Byte `R` đang giữ (0 khi Vắng).
    #[inline]
    pub(crate) fn bytes(&self) -> u64 {
        self.machine.bytes()
    }

    pub(crate) fn counters(&self) -> SceneCounters {
        self.machine.counters()
    }

    /// Chuyển sang sổ `ledger`: `R` đang giữ (byte ở sổ cũ) phải đã bị bỏ ([`Retained::leave_ledger`]), hủy
    /// đăng ký ở sổ cũ, rồi đăng ký cache `macon.scene_target` ở sổ mới nếu cờ bật.
    pub(crate) fn attach(&mut self, ledger: &MemoryLedger) -> Result<(), CacheError> {
        debug_assert_eq!(self.bytes(), 0, "R còn giữ khi đổi sổ");
        self.memory.take();
        self.ledger = Some(ledger.share());
        self.link(false)
    }

    /// Rời mọi sổ (sau khi `Gpu::attach_memory` lỗi): hủy đăng ký `macon.scene_target`, bỏ sổ, như trước lần
    /// `attach` đầu. `R` phải đã bị bỏ ([`Retained::leave_ledger`]).
    pub(crate) fn detach(&mut self) {
        debug_assert_eq!(self.bytes(), 0, "R còn giữ khi rời sổ");
        self.memory = None;
        self.ledger = None;
    }

    /// Byte `R` đang giữ và hạn mức của nó trong sổ, cho nợ hạn mức (3.8). Chưa gắn sổ: hạn mức `u64::MAX`
    /// (không nợ, RA-9).
    pub(crate) fn held_and_quota(&self) -> (u64, u64) {
        let quota = self.memory.as_ref().map_or(u64::MAX, CacheLink::quota);
        (self.bytes(), quota)
    }

    /// Hạn mức của `R` trong sổ đã tụt dưới byte của nó.
    pub(crate) fn over_quota(&self) -> bool {
        let bytes = self.bytes();
        bytes > 0
            && self
                .memory
                .as_ref()
                .is_some_and(|memory| memory.quota() < bytes)
    }

    /// Bước đầu của đổi sổ (`Gpu::attach_memory`, TRƯỚC khi pool đổi sổ): bỏ `R` đang giữ, trả byte về sổ cũ.
    pub(crate) fn leave_ledger(&mut self, pool: ScenePool<'_>) {
        self.event(SceneEvent::LedgerChanged, pool);
    }

    /// Một sự kiện ngoài lượt chọn đường; thả `R` là thả ô của pool rồi trả byte (`SceneMachine::drop_scene`).
    /// Mọi sự kiện chỉ bỏ hoặc giữ `R` nên chỉ cần sổ cái và pool, không cần trần cứng.
    pub(crate) fn event(&mut self, event: SceneEvent, mut pool: ScenePool<'_>) {
        let mut ledger = LedgerOnly {
            outer: &mut pool,
            memory: self.memory.as_ref(),
        };
        self.machine.event(event, &mut ledger);
    }

    /// Bỏ `R` nếu hạn mức của nó trong sổ tụt dưới byte của nó (QĐ-9.1). Trả `true` nếu đã bỏ.
    pub(crate) fn fit_to_quota(&mut self, pool: ScenePool<'_>) -> bool {
        if self.over_quota() {
            self.event(SceneEvent::QuotaBelow, pool);
            self.unlink_if_unused();
            true
        } else {
            false
        }
    }

    /// Sự kiện đầu lần thử không cần cỡ khung (QĐ-9.1): chốt lần vẽ đang chờ, `ResourceBudget` hiện tại
    /// (`budget` = `(max_gpu, max_cpu)`; đổi ⇒ hết chờ sau lỗi cấp `R`), mất device, hạn mức tụt, cờ tắt.
    /// Chỉ gọi qua `Gpu::scene_events`: điểm duy nhất, chạy ở đầu lần thử offscreen TRƯỚC mọi đường trả sớm
    /// (lần thử lỗi vì thiếu `TextSystem`, kích thước sai, thiếu ngân sách vẫn thả `R`), và ở đầu mỗi lần vẽ
    /// có `R` (lần vẽ lại sau atlas đầy). Gọi lại trong cùng lần thử không đổi gì thêm.
    ///
    /// Mất device phát [`SceneEvent::DeviceLost`] một lần; máy chốt trạng thái đó nên `R` không được cấp lại
    /// trên device đã mất (khung đó lẫn mọi khung sau đi D `Disabled`; Codex ed3a-r4).
    pub(crate) fn frame_events(
        &mut self,
        device_lost: bool,
        budget: (u64, u64),
        mut pool: ScenePool<'_>,
    ) {
        self.settle_pending(false);
        self.machine.budget_key(budget);
        if device_lost && !self.machine.device_lost() {
            self.event(SceneEvent::DeviceLost, pool.pool());
        }
        self.fit_to_quota(pool.pool());
        let mut ledger = LedgerOnly {
            outer: &mut pool,
            memory: self.memory.as_ref(),
        };
        self.machine.drop_if_unwanted(self.enabled, &mut ledger);
        self.unlink_if_unused();
    }

    /// Cờ tắt và `R` đã bỏ: hủy đăng ký (sổ chia lại hạn mức như khi chưa bật).
    fn unlink_if_unused(&mut self) {
        if !self.enabled && self.machine.size().is_none() {
            self.memory = None;
        }
    }

    /// Đầu khung cỡ `size`, sau [`Retained::frame_events`] (`Gpu::scene_events`): cờ, khung có pass đọc cảnh (`reads`, khi đó
    /// đăng ký sổ trước khi cấp `R`), đổi cỡ (QĐ-9.1). Trước khi dựng instance. Không đăng ký được: khung như không có `R`.
    pub(crate) fn begin_frame(&mut self, size: (u32, u32), reads: bool, mut pool: ScenePool<'_>) {
        self.holding = false;
        self.short = false;
        let _ = self.link(reads);
        let mut ledger = LedgerOnly {
            outer: &mut pool,
            memory: self.memory.as_ref(),
        };
        self.machine
            .begin_frame(self.enabled, reads, size, &mut ledger);
        if !reads {
            self.unlink_if_unused();
        }
    }

    /// Khung có pass đọc cảnh: có `R` và giữ nó tới khi khung được encode ([`SceneMachine::ensure_for_scene_reads`]). Gọi sau
    /// [`Retained::begin_frame`], trước khi dựng; `true` thì người gọi pin `R`.
    pub(crate) fn ensure_for_scene_reads(
        &mut self,
        device: &wgpu::Device,
        budget: &mut impl SceneStore,
    ) -> bool {
        let unlinked = self.memory.is_none() && self.ledger.is_some();
        let wait = unlinked || self.wait.is_some_and(|wait| !wait.due);
        let before = self.machine.counters().created;
        let mut ledger = LedgerOnly {
            outer: &mut *budget,
            memory: self.memory.as_ref(),
        };
        self.holding = self.machine.ensure_for_scene_reads(wait, &mut ledger);
        let granted = self.machine.counters().created != before;
        if self.holding && !self.sync_texture(device, granted, budget.pool()) {
            // `TooLarge`: không xảy ra với cỡ đích của device.
            self.event(SceneEvent::HardBudget, budget.pool());
            self.holding = false;
        }
        self.holding
    }

    /// Đầu lần vẽ: hạn chờ của tấm nền đã tới chưa. Không chờ thì không đọc đồng hồ. `budget` là ngân sách hiện tại do
    /// người gọi đưa: máy trạng thái chỉ biết nó từ [`Retained::frame_events`], ở cửa sổ chạy sau hàm này.
    pub(crate) fn check_wait(
        &mut self,
        budget: (u64, u64),
        size: (u32, u32),
        now: &dyn Fn() -> Instant,
    ) {
        if let Some(wait) = &mut self.wait {
            if wait.budget != budget || wait.size != Some(size) {
                self.wait = None;
            } else {
                wait.due = now() >= wait.until;
            }
        }
    }

    /// Khung vừa vẽ thiếu chỗ vì `R` được giữ, và lần thử còn lượt dựng lại: dùng lượt đó.
    pub(crate) fn take_rebuild(&mut self) -> bool {
        let short = std::mem::take(&mut self.short) && !self.rebuilt;
        self.rebuilt |= short;
        short
    }

    /// Lần vẽ lại sau atlas glyph đầy là lượt dựng lại của lần thử (ADR 0015 QĐ-14).
    pub(crate) fn spend_rebuild(&mut self) {
        self.rebuilt = true;
    }

    /// Bỏ `R` cho lần dựng lại, và hẹn lần thử sau: lần thứ `n` liên tiếp chờ `min(0,5 s × 2^(n−1), 8 s)`.
    pub(crate) fn give_way(&mut self, now: Instant, pool: ScenePool<'_>) {
        let tries = self.wait.map_or(0, |wait| wait.tries).saturating_add(1);
        let doubled = 1_u32.checked_shl(tries - 1).unwrap_or(u32::MAX);
        self.wait = Some(Wait {
            until: now + T_RETRY_MIN.saturating_mul(doubled).min(T_RETRY_MAX),
            tries,
            due: false,
            budget: self.machine.current_budget(),
            size: self.machine.frame_size(),
        });
        self.event(SceneEvent::HardBudget, pool);
    }

    /// Khung vừa vẽ xong lúc `now`: khung đọc cảnh thì ghi giờ và hết chờ.
    pub(crate) fn note_drawn(&mut self, now: &dyn Fn() -> Instant) {
        if self.machine.scene_reads() {
            self.last_read = Some(now());
            self.wait = None;
        }
    }

    /// Mốc phải thả `R` khi cờ tắt ([`policy::T_SCENE`] sau khung đọc cảnh gần nhất); `None`: không có `R` hoặc cờ bật.
    pub(crate) fn release_at(&mut self, now: Instant) -> Option<Instant> {
        if self.enabled || self.machine.size().is_none() {
            return None;
        }
        self.last_read
            .get_or_insert(now)
            .checked_add(policy::T_SCENE)
    }

    /// Thả `R` nếu đã tới [`Retained::release_at`], ngoài khung.
    pub(crate) fn release_due(&mut self, now: Instant, mut pool: ScenePool<'_>) {
        if self.release_at(now).is_none_or(|at| now < at) {
            return;
        }
        let mut ledger = LedgerOnly {
            outer: &mut pool,
            memory: self.memory.as_ref(),
        };
        self.machine.forget_scene_reads(&mut ledger);
        self.last_read = None;
        self.unlink_if_unused();
    }

    /// Lần thử đang chạy dùng tới `R`: đang giữ nó, hoặc đã vẽ qua máy trạng thái.
    pub(crate) fn in_use(&self) -> bool {
        self.machine.size().is_some() || self.pending.is_some()
    }

    /// Chọn đường (QĐ-9.2), rồi lấy ô `R` của pool nếu máy giữ `R` ([`Retained::sync_texture`], TRƯỚC khi
    /// người gọi pin `R`, C-18). `budget` là trần cứng, phép đuổi và pool của bộ vẽ.
    pub(crate) fn select(
        &mut self,
        device: &wgpu::Device,
        input: policy::FrameInput,
        budget: &mut impl SceneStore,
    ) -> Decision {
        let created_before = self.machine.counters().created;
        let mut ledger = LedgerOnly {
            outer: &mut *budget,
            memory: self.memory.as_ref(),
        };
        let mut decision = self.machine.select(input, &mut ledger);
        if decision.reason == Some(DirectReason::NoBudget)
            && let Some(memory) = &self.memory
        {
            memory.note_direct_no_budget();
        }
        let granted = self.machine.counters().created != created_before;
        if !self.sync_texture(device, granted, budget.pool()) {
            // Ô `R` không có được (`TooLarge`; không xảy ra với cỡ đích của device): bỏ `R`, khung đi D.
            self.event(SceneEvent::HardBudget, budget.pool());
            decision = Decision::direct(DirectReason::NoBudget);
        }
        #[cfg(test)]
        select_log::push(select_log::Entry {
            path: decision.path,
            reason: decision.reason,
            copy: decision.copy,
            state: self.state(),
            texture: budget.pool().targets.scene_bytes() > 0,
        });
        decision
    }

    /// Ghi nhận quyết định của lần vẽ vừa encode, với số mẫu `samples` của pass lớp chính trong kế hoạch CUỐI; kết cục
    /// chốt ở [`Retained::settle_pending`].
    pub(crate) fn record(&mut self, decision: Decision, dropped: bool, samples: u32) {
        self.settle_pending(false);
        self.holding = false;
        self.pending = Some(Pending {
            decision,
            dropped,
            samples,
        });
    }

    /// Chốt kết cục của lần vẽ đang chờ (`scope_error`: error scope báo lỗi trong lần thử).
    pub(crate) fn settle_pending(&mut self, scope_error: bool) {
        if let Some(pending) = self.pending.take() {
            self.machine.finish(
                pending.decision,
                FrameOutcome {
                    scope_error,
                    dropped: pending.dropped,
                },
                pending.samples,
            );
        }
    }

    /// Cuối lần thử, khi đã biết error scope: chốt lần vẽ đang chờ, rồi xử lý lỗi cấp `R` (`R` vừa cấp
    /// trong lần thử mà scope báo lỗi ⇒ thả texture và trả sổ, Vắng; xem `SceneMachine::end_attempt`).
    pub(crate) fn end_attempt(&mut self, scope_error: bool, mut pool: ScenePool<'_>) {
        self.settle_pending(scope_error);
        self.holding = false;
        self.rebuilt = false;
        let mut ledger = LedgerOnly {
            outer: &mut pool,
            memory: self.memory.as_ref(),
        };
        self.machine.end_attempt(scope_error, &mut ledger);
        self.unlink_if_unused();
    }

    /// Máy giữ `R` (vừa cấp hoặc giữ từ trước) ⇒ ô `Scene` của pool cho cỡ của nó (`TargetPool::ensure_scene`):
    /// cùng cỡ thì dùng lại, vừa cấp thì pool tạo texture (`granted` phải trùng `created`, RA-14). Thả không ở
    /// đây: mọi đường về Vắng đã thả ô qua `SceneMachine::drop_scene` (trước khi trả byte). `false` nếu pool
    /// từ chối mô tả (`TooLarge`).
    fn sync_texture(&mut self, device: &wgpu::Device, granted: bool, pool: ScenePool<'_>) -> bool {
        let Some(size) = self.machine.size() else {
            return true;
        };
        match pool.targets.ensure_scene(device, size, pool.pins) {
            Ok(Ensured::Ready(acquired)) => {
                debug_assert_eq!(
                    acquired.created, granted,
                    "ô R tạo mới đúng khi máy vừa cấp R"
                );
                true
            }
            Ok(Ensured::Deferred { .. }) => {
                // `R` chỉ bị pin SAU bộ chọn (C-18), nên ô cũ không thể đang bị pin ở đây.
                debug_assert!(false, "ô R bị pin trước bộ chọn");
                true
            }
            Err(_) => false,
        }
    }

    /// Byte `R` đang giữ theo sổ (chỉ test).
    #[cfg(test)]
    pub(crate) fn ledger_held(&self) -> Option<u64> {
        self.memory.as_ref().map(CacheLink::held)
    }
}

/// `R` cùng pool của bộ vẽ, cho phép nhận chỗ (`gpu/admit.rs`): byte `R` đọc từ pool (B-1), thả `R` qua máy
/// trạng thái rồi pool.
pub(crate) struct SceneHold<'a> {
    pub(crate) retained: &'a mut Retained,
    pub(crate) pool: ScenePool<'a>,
}

/// Móc test (luồng này): cấp `R` theo thứ tự "đặt trước ở sổ rồi mới kiểm trần cứng" (ADR 0017 7.5 hàng
/// E-D3 (5)); kết quả phải như thứ tự chuẩn.
#[cfg(test)]
pub(crate) fn set_reserve_first(on: bool) {
    policy::RESERVE_FIRST.with(|r| r.set(on));
}

impl super::admit::SceneHolder for SceneHold<'_> {
    fn scene_bytes(&self) -> u64 {
        let bytes = self.pool.targets.scene_bytes();
        debug_assert_eq!(bytes, self.retained.bytes(), "byte R của pool khác máy");
        bytes
    }

    /// Phép nhận chỗ quyết thả `R` (`FitsAfterShed`, hoặc `NoFit` mà `R` góp vào phần thiếu GPU; xem
    /// `gpu/admit.rs`): thả `R`, trả sổ, TRƯỚC khi tạo/thêm hay bỏ bước đó.
    fn shed_scene(&mut self) {
        self.retained
            .event(SceneEvent::HardBudget, self.pool.pool());
    }

    fn keep_scene(&mut self) -> bool {
        let keep = self.retained.holding;
        self.retained.short |= keep;
        keep
    }

    fn shed_idle(&mut self) -> u64 {
        let ScenePool { targets, pins } = self.pool.pool();
        targets.release_next_idle(pins)
    }
}

/// Ngân sách của `Retained`: trần cứng, đuổi và ô `R` lấy từ `outer` (bộ vẽ và pool; ô thả ở
/// [`SceneBudget::drop_texture`], trước khi trả byte), sổ cái qua liên kết của `R`. Không gắn sổ thì luôn cấp
/// (như pool viewport chưa gắn sổ).
struct LedgerOnly<'a, B: SceneStore> {
    outer: &'a mut B,
    memory: Option<&'a CacheLink>,
}

impl<B: SceneStore> SceneBudget for LedgerOnly<'_, B> {
    fn hard_fits(&mut self, bytes: u64) -> bool {
        self.outer.hard_fits(bytes)
    }

    fn reserve(&mut self, bytes: u64) -> bool {
        let Some(memory) = self.memory else {
            return true;
        };
        memory.set_min_bytes(bytes);
        if memory.try_reserve(bytes).is_granted() {
            true
        } else {
            memory.set_min_bytes(0);
            false
        }
    }

    fn release(&mut self, bytes: u64) {
        if let Some(memory) = self.memory {
            memory.release(bytes);
            memory.set_min_bytes(0);
        }
        #[cfg(test)]
        drop_log::push(drop_log::Op::Release {
            bytes,
            held: self.memory.map(CacheLink::held),
            live: self.outer.pool().targets.scene_bytes(),
        });
    }

    fn drop_texture(&mut self) {
        // `TargetPool::sync` kiểm khoá GPU trước khi thả texture (`lock::before_destroy`, chỉ test).
        #[cfg(test)]
        let before = self.outer.pool().targets.scene_bytes();
        self.outer.drop_texture();
        #[cfg(test)]
        if before > 0 && self.outer.pool().targets.scene_bytes() == 0 {
            drop_log::push(drop_log::Op::Free(before));
        }
    }

    fn evict_idle(&mut self) {
        self.outer.evict_idle();
    }
}

/// Nhật ký thả `R` của luồng này (chỉ test; Codex ed3a-r2): thứ tự thật giữa thả texture và trả byte về sổ,
/// kèm byte sổ còn giữ và byte texture `R` còn sống ngay sau mỗi lần trả.
#[cfg(test)]
pub(crate) mod drop_log {
    use std::cell::RefCell;

    /// Một bước trong nhật ký.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Op {
        /// Texture `R` (byte của nó) bị thả.
        Free(u64),
        /// `bytes` byte trả về sổ; `held`: byte sổ còn giữ sau khi trả (`None`: chưa gắn sổ); `live`: byte
        /// texture `R` còn sống lúc đó.
        Release {
            bytes: u64,
            held: Option<u64>,
            live: u64,
        },
    }

    thread_local! {
        static LOG: RefCell<Option<Vec<Op>>> = const { RefCell::new(None) };
    }

    /// Bắt đầu ghi (xoá nhật ký cũ) trên luồng này.
    pub(crate) fn start() {
        LOG.with(|l| *l.borrow_mut() = Some(Vec::new()));
    }

    /// Dừng ghi và trả nhật ký.
    pub(crate) fn take() -> Vec<Op> {
        LOG.with(|l| l.borrow_mut().take()).unwrap_or_default()
    }

    pub(super) fn push(op: Op) {
        LOG.with(|l| {
            if let Some(log) = l.borrow_mut().as_mut() {
                log.push(op);
            }
        });
    }
}

/// Nhật ký bộ chọn của luồng này (chỉ test; Codex ed3a-r5): mỗi lần [`Retained::select`] ghi quyết định và
/// trạng thái `R` ngay sau đó (sau cả lúc tạo texture nếu vừa cấp). Cho test biết bộ chọn ĐÃ chạy và chọn
/// gì, kể cả khi lần vẽ panic về sau; nhật ký rỗng sau một lần `render` nghĩa là bộ chọn không chạy (vd. mất
/// device được phát hiện trước khi vẽ, issue #128).
#[cfg(test)]
pub(crate) mod select_log {
    use std::cell::RefCell;

    use crate::profile::{DirectReason, RenderPath, SceneTargetState};

    /// Một lần chọn đường.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) struct Entry {
        pub(crate) path: RenderPath,
        pub(crate) reason: Option<DirectReason>,
        pub(crate) copy: bool,
        /// Trạng thái `R` ngay sau bộ chọn.
        pub(crate) state: SceneTargetState,
        /// Có texture `R` ngay sau bộ chọn không.
        pub(crate) texture: bool,
    }

    thread_local! {
        static LOG: RefCell<Option<Vec<Entry>>> = const { RefCell::new(None) };
    }

    /// Bắt đầu ghi (xoá nhật ký cũ) trên luồng này.
    pub(crate) fn start() {
        LOG.with(|l| *l.borrow_mut() = Some(Vec::new()));
    }

    /// Dừng ghi và trả nhật ký.
    pub(crate) fn take() -> Vec<Entry> {
        LOG.with(|l| l.borrow_mut().take()).unwrap_or_default()
    }

    pub(super) fn push(entry: Entry) {
        LOG.with(|l| {
            if let Some(log) = l.borrow_mut().as_mut() {
                log.push(entry);
            }
        });
    }
}
