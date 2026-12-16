//! Render target bền vững `R` của một bộ vẽ (ADR 0017 QĐ-9, QĐ-9.1, QĐ-9.2; ADR 0015 QĐ-9; WP E-D3a).
//!
//! [`Retained`] giữ máy trạng thái thuần ([`policy::SceneMachine`]), texture `R` khớp trạng thái (có
//! texture ⇔ trạng thái khác Vắng) và liên kết với sổ cái bộ nhớ (cache `macon.scene_target`, loại
//! `GpuLayer`, sàn hạn mức = byte của `R` khi giữ). Việc vẽ nằm ở `draw.rs` (`Gpu::draw_frame`): dựng
//! instance, tính damage, chọn đường, rồi vẽ thẳng lên đích (D) hoặc vẽ lên `R` và chép sang đích (F).
//!
//! `R` mô tả bằng đúng các trường `TargetDesc` của ADR 0015 QĐ-7 (cỡ đích, định dạng đích, 1 mẫu, usage
//! `RENDER_ATTACHMENT | TEXTURE_BINDING | COPY_SRC`) để WP-RT1 chuyển nó thành target `TargetOwner::Scene`
//! của `TargetPool` mà không đổi máy trạng thái (`changes/E-D3.md` mục 2, A1).
//!
//! Chỉ bật qua `OffscreenConfig::with_retained_target`; tắt (mặc định, và mọi bộ vẽ cửa sổ) thì không có
//! texture, không đăng ký byte nào, khung đi D y hệt trước.

pub(crate) mod policy;
#[cfg(test)]
mod tests;

use crate::memory::{CacheDesc, CacheError, CacheKind, CacheLink, MemoryLedger};
use crate::profile::SceneTargetState;

use policy::{Decision, FrameOutcome, SceneBudget, SceneCounters, SceneEvent, SceneMachine};

/// Tên cache của `R` trong sổ cái bộ nhớ (bản thể 0, loại `GpuLayer`).
pub(crate) const SCENE_TARGET_NAME: &str = "macon.scene_target";

/// Texture `R` đang giữ.
struct SceneTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: (u32, u32),
}

/// `R` của một bộ vẽ: máy trạng thái, texture và liên kết sổ cái.
///
/// Thả `R` chỉ qua `SceneMachine::drop_scene` (thả texture qua [`LedgerOnly`] RỒI trả byte về sổ). Khi bộ
/// vẽ bị huỷ, trường `texture` khai báo TRƯỚC `memory` nên cũng được thả trước khi liên kết sổ hủy đăng ký.
pub(crate) struct Retained {
    machine: SceneMachine,
    texture: Option<SceneTexture>,
    /// Liên kết cache `macon.scene_target`; chỉ có khi cờ bật (hoặc `R` còn giữ ngay sau khi tắt).
    memory: Option<CacheLink>,
    /// Sổ đã gắn (`Gpu::attach_memory`), để đăng ký khi bật cờ.
    ledger: Option<MemoryLedger>,
    format: wgpu::TextureFormat,
    /// Cờ damage rendering của bộ vẽ (`OffscreenConfig::with_retained_target`).
    enabled: bool,
    /// Quyết định của lần vẽ gần nhất, chờ kết cục (lỗi scope chỉ biết sau khi bộ vẽ lấy kết quả scope).
    pending: Option<(Decision, bool)>,
}

impl Retained {
    pub(crate) fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            machine: SceneMachine::default(),
            texture: None,
            memory: None,
            ledger: None,
            format,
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

    /// Chuyển sang sổ `ledger`: `R` đang giữ (byte ở sổ cũ) bị bỏ, hủy đăng ký ở sổ cũ, rồi đăng ký cache
    /// `macon.scene_target` ở sổ mới nếu cờ bật.
    pub(crate) fn attach(&mut self, ledger: &MemoryLedger) -> Result<(), CacheError> {
        self.event(SceneEvent::LedgerChanged);
        self.memory.take();
        self.ledger = Some(ledger.share());
        self.link()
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

    /// Một sự kiện ngoài lượt chọn đường; thả `R` là thả texture rồi trả byte (`SceneMachine::drop_scene`).
    /// Mọi sự kiện chỉ bỏ hoặc giữ `R` nên chỉ cần sổ cái và texture, không cần trần cứng.
    pub(crate) fn event(&mut self, event: SceneEvent) {
        let mut ledger = LedgerOnly {
            outer: &mut NoBudget,
            memory: self.memory.as_ref(),
            texture: &mut self.texture,
        };
        self.machine.event(event, &mut ledger);
    }

    /// Bỏ `R` nếu hạn mức của nó trong sổ tụt dưới byte của nó (QĐ-9.1). Trả `true` nếu đã bỏ.
    pub(crate) fn fit_to_quota(&mut self) -> bool {
        if self.over_quota() {
            self.event(SceneEvent::QuotaBelow);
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
    pub(crate) fn frame_events(&mut self, device_lost: bool, budget: (u64, u64)) {
        self.settle_pending(false);
        self.machine.budget_key(budget);
        if device_lost && !self.machine.device_lost() {
            self.event(SceneEvent::DeviceLost);
        }
        self.fit_to_quota();
        let mut ledger = LedgerOnly {
            outer: &mut NoBudget,
            memory: self.memory.as_ref(),
            texture: &mut self.texture,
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
    pub(crate) fn begin_frame(&mut self, size: (u32, u32)) {
        let mut ledger = LedgerOnly {
            outer: &mut NoBudget,
            memory: self.memory.as_ref(),
            texture: &mut self.texture,
        };
        // E-D3 chưa có pass đọc cảnh (backdrop).
        self.machine
            .begin_frame(self.enabled, false, size, &mut ledger);
        self.unlink_if_unused();
    }

    /// Chọn đường (QĐ-9.2) và tạo texture nếu vừa cấp `R`. `budget` là trần cứng và phép đuổi của bộ vẽ.
    pub(crate) fn select(
        &mut self,
        device: &wgpu::Device,
        input: policy::FrameInput,
        budget: &mut impl SceneBudget,
    ) -> Decision {
        let mut ledger = LedgerOnly {
            outer: budget,
            memory: self.memory.as_ref(),
            texture: &mut self.texture,
        };
        let decision = self.machine.select(input, &mut ledger);
        if decision.reason == Some(crate::profile::DirectReason::NoBudget)
            && let Some(memory) = &self.memory
        {
            memory.note_direct_no_budget();
        }
        self.sync_texture(device);
        #[cfg(test)]
        select_log::push(select_log::Entry {
            path: decision.path,
            reason: decision.reason,
            copy: decision.copy,
            state: self.state(),
            texture: self.texture.is_some(),
        });
        decision
    }

    /// Ghi nhận quyết định của lần vẽ vừa encode; kết cục chốt ở [`Retained::settle_pending`].
    pub(crate) fn record(&mut self, decision: Decision, dropped: bool) {
        self.settle_pending(false);
        self.pending = Some((decision, dropped));
    }

    /// Chốt kết cục của lần vẽ đang chờ (`scope_error`: error scope báo lỗi trong lần thử).
    pub(crate) fn settle_pending(&mut self, scope_error: bool) {
        if let Some((decision, dropped)) = self.pending.take() {
            self.machine.finish(
                decision,
                FrameOutcome {
                    scope_error,
                    dropped,
                },
            );
        }
    }

    /// Cuối lần thử, khi đã biết error scope: chốt lần vẽ đang chờ, rồi xử lý lỗi cấp `R` (`R` vừa cấp
    /// trong lần thử mà scope báo lỗi ⇒ thả texture và trả sổ, Vắng; xem `SceneMachine::end_attempt`).
    pub(crate) fn end_attempt(&mut self, scope_error: bool) {
        self.settle_pending(scope_error);
        let mut ledger = LedgerOnly {
            outer: &mut NoBudget,
            memory: self.memory.as_ref(),
            texture: &mut self.texture,
        };
        self.machine.end_attempt(scope_error, &mut ledger);
    }

    /// View của `R` (đường F); `None` khi Vắng.
    pub(crate) fn view(&self) -> Option<&wgpu::TextureView> {
        self.texture.as_ref().map(|t| &t.view)
    }

    /// Mô tả của texture `R` đang giữ (ngoại lệ E-D3a, `TargetDesc::scene`), cho phép kiểm kế hoạch khung
    /// (`PlanEnv`, K11); `None` khi Vắng. Tới RT1-b bước b4 `R` vẫn nằm ở đây, chưa thành ô bền của pool.
    pub(crate) fn scene_desc(&self) -> Option<super::targets::book::TargetDesc> {
        self.texture
            .as_ref()
            .map(|t| super::targets::book::TargetDesc::scene(t.size))
    }

    /// Chép cả `R` sang `dst` (cùng cỡ, cùng định dạng, `dst` có `COPY_DST`) trong `encoder`.
    pub(crate) fn copy_to(&self, encoder: &mut wgpu::CommandEncoder, dst: &wgpu::Texture) {
        let Some(scene) = &self.texture else {
            debug_assert!(false, "chép R khi R Vắng");
            return;
        };
        encoder.copy_texture_to_texture(
            scene.texture.as_image_copy(),
            dst.as_image_copy(),
            wgpu::Extent3d {
                width: scene.size.0,
                height: scene.size.1,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Có cỡ mà chưa có texture (vừa cấp) ⇒ tạo. Thả không ở đây: mọi đường về Vắng đã thả texture qua
    /// `SceneMachine::drop_scene` (trước khi trả byte).
    fn sync_texture(&mut self, device: &wgpu::Device) {
        let Some(size) = self.machine.size() else {
            debug_assert!(self.texture.is_none(), "R Vắng mà texture còn sống");
            return;
        };
        if self.texture.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene target"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.texture = Some(SceneTexture {
            texture,
            view,
            size,
        });
    }

    /// Byte `R` đang giữ theo sổ (chỉ test).
    #[cfg(test)]
    pub(crate) fn ledger_held(&self) -> Option<u64> {
        self.memory.as_ref().map(CacheLink::held)
    }

    /// Có texture `R` không (chỉ test: kiểm bất biến "có texture ⇔ khác Vắng").
    #[cfg(test)]
    pub(crate) fn has_texture(&self) -> bool {
        self.texture.is_some()
    }
}

/// Móc test (luồng này): cấp `R` theo thứ tự "đặt trước ở sổ rồi mới kiểm trần cứng" (ADR 0017 7.5 hàng
/// E-D3 (5)); kết quả phải như thứ tự chuẩn.
#[cfg(test)]
pub(crate) fn set_reserve_first(on: bool) {
    policy::RESERVE_FIRST.with(|r| r.set(on));
}

impl super::admit::SceneHolder for Retained {
    fn scene_bytes(&self) -> u64 {
        self.bytes()
    }

    /// Phép nhận chỗ quyết thả `R` (`FitsAfterShed`, hoặc `NoFit` mà `R` góp vào phần thiếu GPU; xem
    /// `gpu/admit.rs`): thả `R`, trả sổ, TRƯỚC khi tạo/thêm hay bỏ bước đó.
    fn shed_scene(&mut self) {
        self.event(SceneEvent::HardBudget);
    }
}

/// Ngân sách rỗng cho sự kiện chỉ bỏ `R` (không cấp nên không cần trần cứng hay đuổi).
struct NoBudget;

impl SceneBudget for NoBudget {
    fn hard_fits(&mut self, _bytes: u64) -> bool {
        false
    }
    fn reserve(&mut self, _bytes: u64) -> bool {
        false
    }
    fn release(&mut self, _bytes: u64) {}
    fn drop_texture(&mut self) {}
    fn evict_idle(&mut self) {}
}

/// Ngân sách của `Retained`: trần cứng và đuổi lấy từ `outer` (bộ vẽ), sổ cái qua liên kết của `R`,
/// texture `R` của chính `Retained` (thả ở [`SceneBudget::drop_texture`], trước khi trả byte). Không gắn
/// sổ thì luôn cấp (như pool viewport chưa gắn sổ).
struct LedgerOnly<'a, B: SceneBudget> {
    outer: &'a mut B,
    memory: Option<&'a CacheLink>,
    texture: &'a mut Option<SceneTexture>,
}

impl<B: SceneBudget> SceneBudget for LedgerOnly<'_, B> {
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
            live: self
                .texture
                .as_ref()
                .map_or(0, |scene| policy::scene_bytes(scene.size)),
        });
    }

    fn drop_texture(&mut self) {
        if let Some(scene) = self.texture.take() {
            #[cfg(test)]
            {
                super::lock::before_destroy();
                drop_log::push(drop_log::Op::Free(policy::scene_bytes(scene.size)));
            }
            drop(scene);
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
/// gì, kể cả khi lần vẽ panic về sau (vd. trong wgpu khi encode trên device đã huỷ, issue #128).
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
