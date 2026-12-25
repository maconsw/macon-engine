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
//! Chỉ bật qua `OffscreenConfig::with_retained_target`, hoặc cờ nội bộ của cửa sổ (`gpu/scene_output.rs`); tắt (mặc định) thì không có
//! texture, không đăng ký byte nào, khung đi D y hệt trước.

pub(crate) mod policy;
#[cfg(test)]
mod tests;

use crate::memory::{CacheDesc, CacheError, CacheKind, CacheLink, MemoryLedger};
use crate::profile::{DirectReason, SceneTargetState};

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
        self.link()
    }

    /// Đăng ký cache khi cờ bật và chưa đăng ký. Cờ tắt thì KHÔNG đăng ký: một cache `GpuLayer` thêm vào
    /// sẽ chia lại hạn mức của pool viewport (trọng số), trái với "cờ tắt y như trước".
    fn link(&mut self) -> Result<(), CacheError> {
        if self.enabled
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
    #[cfg(test)]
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
        self.link()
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

    /// Đầu khung cỡ `size`, sau [`Retained::frame_events`] (`Gpu::scene_events`): cờ, đổi cỡ (QĐ-9.1).
    /// Trước khi dựng instance.
    pub(crate) fn begin_frame(&mut self, size: (u32, u32), mut pool: ScenePool<'_>) {
        let mut ledger = LedgerOnly {
            outer: &mut pool,
            memory: self.memory.as_ref(),
        };
        // E-D3 chưa có pass đọc cảnh (backdrop).
        self.machine
            .begin_frame(self.enabled, false, size, &mut ledger);
        self.unlink_if_unused();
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
        let mut ledger = LedgerOnly {
            outer: &mut pool,
            memory: self.memory.as_ref(),
        };
        self.machine.end_attempt(scope_error, &mut ledger);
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
    /// Số mẫu mà bộ vẽ xin (`Gpu::samples`): chọn bậc ô rảnh được thả (`TargetPool::release_next_idle`).
    pub(crate) samples: u32,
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

    fn shed_idle(&mut self) -> u64 {
        let ScenePool { targets, pins } = self.pool.pool();
        targets.release_next_idle(self.samples, pins)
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
