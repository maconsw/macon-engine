//! Bề mặt cửa sổ wgpu: khởi tạo, cấu hình lại khi resize hoặc mất bề mặt, present.

use std::sync::Arc;

use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::Color;
use crate::graphics::msaa::Msaa;
use crate::profile::{FrameAttemptOutcome, FrameWork, ProfileLevel};
use crate::resource::{GpuHealth, Handover, ResourceBudget, ResourceStats, surface_bytes_estimate};
use crate::text::TextSystem;
use crate::time::Instant;

use super::context::Gpu;
use super::frame::{
    DrawReport, frame_after_draw, presented_attempt_outcome, surface_attempt_outcome,
    surface_failure_outcome,
};
use super::lock::lock_gpu;
use super::recovery::{FrameFailures, MAX_FRAME_RETRIES, Recovery, recovery_after, should_retry};
use super::release::{Retired, Running, may_leave_thread};
use super::scene_output::surface_usage;
use super::scope::{ScopeErrors, frame_scopes_async, with_frame_scopes};
use super::target::is_drawable;
use super::targets::require_msaa;
use super::unpremultiply::PostMultipliedOutput;
use crate::runtime::frame::FrameOutcome;
use crate::runtime::loop_state::Refusal;
use crate::runtime::resources::{ResourceService, TextureTurns};

/// `desired_maximum_frame_latency` của bề mặt; vòng timestamp của profiler có thêm một bộ
/// (`frame_timer::FRAME_TIMER_SETS`).
pub(super) const FRAME_LATENCY: u32 = 2;

/// Card và backend mà một bộ vẽ chạy trên đó.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Card {
    pub(crate) name: String,
    pub(crate) backend: String,
    /// Khe PCI, để phân biệt hai card cùng tên; rỗng nếu backend không cho biết.
    pub(crate) bus: String,
    /// Bộ vẽ phần mềm.
    pub(crate) software: bool,
}

impl Card {
    pub(crate) fn of(info: &wgpu::AdapterInfo) -> Self {
        Self {
            name: info.name.clone(),
            backend: info.backend.to_string(),
            bus: info.device_pci_bus_id.clone(),
            software: info.device_type == wgpu::DeviceType::Cpu,
        }
    }
}

impl std::fmt::Display for Card {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.name, self.backend)
    }
}

/// Không tạo được bộ vẽ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CreateError {
    pub(crate) error: Error,
    /// Card đã chọn, nếu đã tới bước đó.
    pub(crate) card: Option<Card>,
}

impl From<Error> for CreateError {
    fn from(error: Error) -> Self {
        Self { error, card: None }
    }
}

/// Bề mặt của một cửa sổ cộng `Gpu` vẽ lên nó.
pub(crate) struct Renderer {
    /// `None` khi ứng dụng bị treo trên Android (`release_surface`), hoặc không tạo lại được lúc chạy lại.
    surface: Option<wgpu::Surface<'static>>,
    /// Tạo bề mặt mới cho cùng cửa sổ: khi bề mặt đang dùng bị `Lost` (W-9), hoặc khi ứng dụng chạy lại sau lúc bị treo.
    create_surface: Box<dyn Fn() -> Result<wgpu::Surface<'static>, String>>,
    config: wgpu::SurfaceConfiguration,
    /// Định dạng của view vẽ khi khác định dạng bề mặt (chỉ web, `canvas_config`); `None`: view theo bề mặt.
    view_format: Option<wgpu::TextureFormat>,
    /// Để hỏi khả năng của bề mặt vừa tạo lại.
    adapter: wgpu::Adapter,
    /// Bề mặt hỏng mà tạo lại nó không cứu được, dù device còn sống: phải thay cả bộ vẽ (`rebuild_reason`,
    /// `restore_surface`).
    surface_broken: Option<String>,
    /// Kích thước bề mặt đã cấu hình; `None` nếu chưa từng cấu hình (vd. tạo lúc đang minimized).
    configured: Option<(u32, u32)>,
    /// Khung trước đã vẽ lại vì atlas đầy mà vẫn đầy: cảnh quá lớn, ngừng thử lại.
    last_frame_overflowed: bool,
    /// Các lần liên tiếp không lấy được khung (để giới hạn vẽ lại).
    failed_frames: FrameFailures,
    /// Số khung CỨNG liên tiếp (hết bộ nhớ, validation, vượt ngân sách giữ cố định): đủ giới hạn thì vòng liên tục
    /// dừng tự vẽ (xem `surface_stalled`).
    hard_failures: u32,
    /// Lỗi bắt được lúc cấu hình lại bề mặt ngoài khung (sự kiện resize); báo ở khung kế tiếp.
    deferred: Option<FrameOutcome>,
    /// Lỗi GPU lúc bắt đầu lần thử (`begin_attempt`); tính vào khung kế tiếp được vẽ.
    begin_errors: ScopeErrors,
    /// Chỉ web: số lỗi không vào scope nào đã tính vào khung (`late_errors`).
    seen_uncaptured: u64,
    /// Mất device đã báo ứng dụng chưa.
    loss: LossReport,
    /// Mất device và lỗi không bị scope bắt (callback của wgpu ghi vào đây).
    health: Arc<GpuHealth>,
    /// Chỉ bề mặt `PostMultiplied`: khung vẽ vào đích trung gian rồi pass cuối chia alpha lên bề mặt.
    post: Option<PostMultipliedOutput>,
    /// Khung cuối bị từ chối trước khi lấy texture của bề mặt (xem `acquire_within_budget`).
    refused: Option<Refusal>,
    card: Card,
    gpu: Gpu,
}

impl Renderer {
    /// `window` là đích của bề mặt (cửa sổ do `platform` sở hữu); `size` là kích thước vật lý hiện tại của nó; `msaa`
    /// là số mẫu của mọi khung (`WindowConfig::msaa`). `Error::Unsupported` nếu `msaa` là `Msaa::X4` mà adapter không vẽ
    /// được 4 mẫu ở định dạng mà bề mặt chọn (`window_gpu_async`). `accept_software`: xem `check_card`.
    ///
    /// Chỉ native: chặn luồng gọi tới khi [`open`](Self::open) xong. Web gọi thẳng `open`.
    pub(crate) fn new(
        window: impl Into<wgpu::SurfaceTarget<'static>> + Clone + 'static,
        size: (u32, u32),
        msaa: Msaa,
        accept_software: bool,
    ) -> Result<Self, CreateError> {
        // `block_on` không chạy được trên web (ADR 0018 QĐ-3): báo lỗi thay vì panic.
        if cfg!(target_arch = "wasm32") {
            return Err(Error::NoAdapter(crate::error::WEB_UNSUPPORTED.into()).into());
        }
        // Một `OffscreenRenderer` ở luồng khác có thể đang tạo hay huỷ device (`gpu/lock.rs`).
        let _creating = lock_gpu();
        pollster::block_on(Self::open(window, size, msaa, accept_software))
    }

    /// `Retired` của bộ vẽ này thả được ở luồng khác không.
    pub(crate) fn may_leave_thread(&self) -> bool {
        may_leave_thread(&self.adapter)
    }

    /// Bỏ bộ vẽ: phần còn lại giữ bề mặt và device, người gọi thả nó bằng [`Retired::release`].
    pub(crate) fn retire(self) -> Retired {
        Retired {
            surface: self.surface,
            post: self.post,
            adapter: self.adapter,
            gpu: self.gpu,
            running: Running::start(),
        }
    }

    /// Tạo bộ vẽ mà không chặn luồng (ADR 0018 QĐ-3); tham số và lỗi như [`new`](Self::new).
    pub(crate) async fn open(
        window: impl Into<wgpu::SurfaceTarget<'static>> + Clone + 'static,
        size: (u32, u32),
        msaa: Msaa,
        accept_software: bool,
    ) -> Result<Self, CreateError> {
        let instance = super::backend::wgpu_instance()?;
        let surfaces = instance.clone();
        let create_surface = Box::new(move || {
            surfaces
                .create_surface(window.clone())
                .map_err(|e| e.to_string())
        });
        let surface = create_surface().map_err(Error::Surface)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|e| Error::NoAdapter(e.to_string()))?;
        let card = Card::of(&adapter.get_info());
        let on_card = |error| CreateError {
            error,
            card: Some(card.clone()),
        };
        check_card(&card, accept_software).map_err(on_card)?;
        let health = Arc::new(GpuHealth::default());
        let mut caps = surface.get_capabilities(&adapter);
        if cfg!(target_arch = "wasm32") {
            caps.formats = canvas_draw_formats(&caps.formats);
        }
        let WindowGpu {
            gpu,
            format,
            alpha_mode,
            post,
        } = window_gpu_async(&adapter, &caps.formats, &caps.alpha_modes, msaa, &health)
            .await
            .map_err(on_card)?;
        let (format, view_format) = if cfg!(target_arch = "wasm32") {
            canvas_config(format)
        } else {
            (format, None)
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.0.max(1),
            height: size.1.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: FRAME_LATENCY,
            alpha_mode,
            view_formats: view_format.into_iter().collect(),
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        let mut renderer = Self {
            surface: Some(surface),
            create_surface,
            config,
            view_format,
            configured: None,
            last_frame_overflowed: false,
            failed_frames: FrameFailures::default(),
            hard_failures: 0,
            deferred: None,
            begin_errors: ScopeErrors::default(),
            seen_uncaptured: 0,
            loss: LossReport::default(),
            health,
            post,
            refused: None,
            card,
            adapter,
            surface_broken: None,
            gpu,
        };
        renderer.resize(size.0, size.1);
        Ok(renderer)
    }

    /// Thả bề mặt khi ứng dụng bị treo; device, atlas và texture giữ nguyên. Thả một bề mặt đã cấu hình thì wgpu chờ GPU
    /// rảnh. Từ đây tới `restore_surface` không được vẽ.
    pub(crate) fn release_surface(&mut self) {
        release_surface(&mut self.surface, &mut self.configured);
        self.gpu.acct.surface_bytes = 0;
    }

    /// Ứng dụng chạy lại với cửa sổ cỡ `width` x `height`: tạo lại bề mặt nếu đã thả, rồi cấu hình. `Some`: không tạo lại
    /// được, kết quả này phải tới ứng dụng đúng một lần, và bộ vẽ phải được thay (`broken`). Device đã mất thì cũng phải thay
    /// bộ vẽ, nên không tạo bề mặt cho nó.
    pub(crate) fn restore_surface(&mut self, width: u32, height: u32) -> Option<FrameOutcome> {
        let lost = self.health.lost_message().is_some();
        let (create, adapter, config) = (&self.create_surface, &self.adapter, &self.config);
        let failed = restore_surface(&mut self.surface, &mut self.surface_broken, lost, || {
            create_matching(create, adapter, config)
        });
        // Lỗi của bề mặt cũ không tính cho bề mặt mới.
        self.failed_frames = FrameFailures::default();
        self.hard_failures = 0;
        self.resize(width, height);
        failed.map(|e| FrameOutcome::GpuError(Error::Surface(e)))
    }

    /// Cấu hình bề mặt theo kích thước vật lý mới; 0 (minimized), không đổi, không có bề mặt, hoặc device đã mất thì bỏ qua.
    /// Lệnh GPU nằm trong error scope; lỗi (hết bộ nhớ, validation, không vào scope nào) được báo ở khung kế tiếp
    /// (`deferred`).
    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        let lost = self.health.lost_message().is_some();
        if self.surface.is_none() || !should_configure(self.configured, (width, height), lost) {
            return;
        }
        let device = self.gpu.core.device.clone();
        let health = Arc::clone(&self.health);
        let ((), errors) =
            with_counted_scopes(&device, &health, || self.apply_config(width, height));
        record_configure(&mut self.configured, &mut self.deferred, &errors);
    }

    /// Ghi kích thước mới và gọi `configure` (KHÔNG có scope: người gọi phải bao trong `with_counted_scopes`).
    fn apply_config(&mut self, width: u32, height: u32) {
        let Some(surface) = &self.surface else {
            return;
        };
        self.config.width = width;
        self.config.height = height;
        // `PostMultiplied`: đích trung gian cỡ cũ thả ngay (byte của nó ra khỏi sổ cùng lúc).
        if let Some(post) = &mut self.post {
            post.resized((width, height), &mut self.gpu.acct);
        }
        self.gpu.acct.surface_bytes = surface_estimate(&self.config);
        surface.configure(&self.gpu.core.device, &self.config);
        self.configured = Some((width, height));
    }

    /// Gắn cache của bộ vẽ (pool viewport) vào sổ cái của vòng lặp.
    pub(crate) fn attach_memory(
        &mut self,
        ledger: &crate::memory::MemoryLedger,
    ) -> Result<(), crate::memory::CacheError> {
        self.gpu.attach_memory(ledger)
    }

    /// Cho cache của bộ vẽ đuổi về dưới hạn mức hiện tại trong sổ (gọi ngay khi hạn mức giảm).
    pub(crate) fn fit_memory(&mut self) {
        // Cửa sổ chạy theo thời gian thật: đồng hồ của pool target là `Instant::now` (WP-RT1 3.2).
        self.gpu.fit_memory(crate::time::Instant::now);
    }

    /// Mốc vòng lặp phải gọi [`Renderer::maintain_idle`] (`Gpu::maintenance_deadline`); `None`: không cần thức.
    pub(crate) fn maintenance_deadline(&mut self, now: Instant) -> Option<Instant> {
        self.gpu.maintenance_deadline(now)
    }

    /// Chạy hẹn bảo trì nếu đã tới (`Gpu::maintain_idle`): không vẽ, không chờ GPU. Trả số byte vừa về.
    pub(crate) fn maintain_idle(&mut self, now: Instant) -> u64 {
        self.gpu.maintain_idle(now)
    }

    /// Rút tiến độ GPU sau tín hiệu của [`Renderer::on_gpu_done`].
    pub(crate) fn drain_progress(&mut self) {
        self.gpu.drain_target_progress();
    }

    /// `notify` chạy mỗi khi GPU xong một submit mà pool target theo dõi. Vòng lặp web dùng nó thay hẹn bảo trì.
    pub(crate) fn on_gpu_done(&mut self, notify: impl Fn() + Send + Sync + 'static) {
        self.gpu.set_gpu_done_hook(Arc::new(notify));
    }

    /// Đặt ngân sách cho các khung sau.
    pub(crate) fn set_budget(&mut self, budget: ResourceBudget) {
        self.gpu.acct.budget = budget;
    }

    /// Phần được chép sang bộ vẽ thay bộ vẽ này.
    pub(crate) fn handover(&self) -> Handover {
        self.gpu.handover()
    }

    /// Bộ vẽ này thay một bộ vẽ đã mất GPU: nhận phần chép sang, trước khung đầu tiên.
    pub(crate) fn take_over(&mut self, handover: &Handover) {
        self.gpu.take_over(handover);
    }

    /// Card đang dùng.
    pub(crate) fn card(&self) -> &Card {
        &self.card
    }

    /// Lý do bộ vẽ này không vẽ được nữa và phải được thay: mất device, hoặc bề mặt hỏng hẳn.
    pub(crate) fn broken(&self) -> Option<Error> {
        let lost = self.health.lost_message().map(Error::DeviceLost);
        lost.or_else(|| self.surface_broken.clone().map(Error::Surface))
    }

    /// Bộ vẽ cho các lời gọi texture của `Context`.
    pub(crate) fn resources(&mut self) -> &mut (dyn ResourceService + 'static) {
        &mut self.gpu
    }

    /// Nguồn sự kiện texture của lượt phát.
    pub(crate) fn texture_turns(&mut self) -> &mut dyn TextureTurns {
        &mut self.gpu
    }

    /// Bật `R` (cờ nội bộ `WindowConfig::damage_rendering`), ngay sau khi tạo bộ vẽ và gắn sổ. Bề mặt nhận bản chép thì được
    /// cấu hình lại với `COPY_DST`; không thì `R` được blit lên nó.
    pub(crate) fn enable_damage_rendering(&mut self) -> Result<(), crate::memory::CacheError> {
        self.gpu.retained.set_enabled(true)?;
        if let Some(surface) = &self.surface {
            let supported = surface.get_capabilities(&self.adapter).usages;
            let usage = surface_usage(supported, self.post.is_some());
            if usage != self.config.usage {
                self.config.usage = usage;
                if let Some((width, height)) = self.configured.take() {
                    self.resize(width, height);
                }
            }
        }
        Ok(())
    }

    /// Đường và trạng thái `R` có phải của một cửa sổ có `R` không (test với cửa sổ thật): (cờ, byte của `R`, số lần chép,
    /// số lần blit).
    #[cfg(test)]
    #[cfg(any(windows, target_os = "linux"))]
    pub(crate) fn scene_probe(&self) -> (bool, u64, u64, u64) {
        let (copied, blitted) = self.gpu.scene_output.outputs;
        let bytes = self.gpu.targets.scene_bytes();
        (self.gpu.retained.enabled(), bytes, copied, blitted)
    }

    /// Số liệu tài nguyên hiện tại.
    pub(crate) fn stats(&self) -> ResourceStats {
        self.gpu.stats()
    }

    /// Bắt đầu lần thử khung `attempt` ở mức đo `level` (profiler, QĐ-14.1).
    pub(crate) fn begin_attempt(&mut self, attempt: u64, level: ProfileLevel) {
        let errors = begin_attempt(&mut self.gpu, &self.health, attempt, level);
        self.begin_errors = std::mem::take(&mut self.begin_errors).then(errors);
    }

    /// Kết thúc lần thử: bộ đếm, thời gian các pha và mẫu GPU đã sẵn sàng. Không chờ GPU.
    pub(crate) fn end_attempt(&mut self) -> FrameWork {
        self.gpu.end_attempt()
    }

    /// Khung vừa vẽ có path bị hoãn mà van redraw còn cho xin khung tiếp (WP-PATH 3.5, I-P11). Hỏi giữa `render` và
    /// `end_attempt` (xem `path_frame_due`).
    pub(crate) fn wants_path_frame(&self) -> bool {
        path_frame_due(&self.gpu, self.surface_stalled())
    }

    /// Cửa sổ vừa hiện lại: khung submit cuối còn path bị hoãn. Lần thử lúc bị che không xin khung (`path_frame_due`), nên
    /// vòng lặp xin một khung ở đây để chuỗi path chạy tiếp.
    pub(crate) fn has_deferred_paths(&self) -> bool {
        !self.surface_stalled() && self.gpu.wants_path_frame()
    }

    /// Đăng ký `notify`, chạy một lần khi device mất (có thể trên luồng khác), kể cả khi nó đã mất. Người gọi nhờ đó đánh
    /// thức vòng lặp, rồi vòng lặp hỏi `take_loss_report`.
    pub(crate) fn on_device_lost(&self, notify: impl FnOnce() + Send + 'static) {
        self.health.on_lost(notify);
    }

    /// Móc test: huỷ device ngay, hoặc khi khung kế tiếp tới `stage`. Trả tình trạng device, để biết lúc nó bị thả hết.
    #[cfg(test)]
    #[cfg(any(windows, target_os = "linux"))]
    pub(crate) fn lose(
        &self,
        stage: Option<super::frame_fault::Stage>,
    ) -> std::sync::Weak<GpuHealth> {
        use super::frame_fault::{FrameFault, arm, lose};
        match stage {
            Some(stage) => arm(stage, FrameFault::Lost, Arc::clone(&self.health)),
            None => lose(&self.gpu.core.device, &self.health),
        }
        self.watch()
    }

    /// Móc test: tình trạng device, để biết lúc nó bị thả hết.
    #[cfg(test)]
    #[cfg(any(windows, target_os = "linux"))]
    pub(crate) fn watch(&self) -> std::sync::Weak<GpuHealth> {
        Arc::downgrade(&self.health)
    }

    /// Kết quả mất device mà chưa khung nào báo; chỉ trả `Some` một lần.
    pub(crate) fn take_loss_report(&mut self) -> Option<FrameOutcome> {
        self.loss.take(self.health.lost_message().as_deref())
    }

    /// Bề mặt đã lỗi liên tiếp tới giới hạn thử lại: vòng lặp không được tự vẽ tiếp.
    pub(crate) fn surface_stalled(&self) -> bool {
        self.failed_frames.exhausted()
            || hard_failures_stalled(self.hard_failures)
            || self.health.lost_message().is_some()
    }

    /// Khung vừa vẽ có bị từ chối vì ngân sách không. Vòng lặp hỏi sau `render` để hẹn khung kế tiếp (issue #315).
    pub(crate) fn refused(&self) -> Option<Refusal> {
        self.refused
    }

    /// Xoá bề mặt bằng `color`, vẽ `list` (dp, nhân `scale` ra pixel vật lý) rồi present. Bề mặt
    /// mất/lỗi thời thì cấu hình lại và bỏ khung này. Trả về `FrameOutcome` (`NeedsRetry` khi cần vẽ lại khung nữa:
    /// atlas glyph hết chỗ giữa khung nên khung thiếu glyph; khung sau xoá atlas và dựng lại). Chỉ
    /// thử lại một lần liên tiếp: cảnh lớn hơn cả atlas thì thiếu glyph chứ không vẽ lặp mãi.
    ///
    /// Trả kèm kết quả lần thử cho profiler (`FrameAttemptOutcome`, QĐ-14.1).
    pub(crate) fn render(
        &mut self,
        color: Color,
        list: &DisplayList,
        text_system: &mut TextSystem,
        scale: f32,
        physical: (u32, u32),
    ) -> (FrameOutcome, FrameAttemptOutcome) {
        // Trước phép kiểm cỡ: khung cỡ 0 không bị từ chối (issue #329).
        self.refused = None;
        self.gpu.begin_window_scene();
        if !is_drawable(physical) {
            return (
                FrameOutcome::Success { presented: false },
                FrameAttemptOutcome::SkippedHidden,
            );
        }
        // Trước mọi đường trả sớm vì mất device: lần thử trên device đã mất vẫn phân giải texture và trả sổ (WP-T3 L3).
        // Damage của texture đã được đánh dấu cho khung này (WP-IMG i3).
        self.gpu.open_texture_attempt();
        // Web: khung không có error scope (`with_frame_scopes`), nên lỗi của các khung trước tới đây.
        if cfg!(target_arch = "wasm32") {
            let late = late_errors(&self.health, &mut self.seen_uncaptured);
            self.begin_errors = std::mem::take(&mut self.begin_errors).then(late);
        }
        // Bề mặt có thể chưa từng được cấu hình hoặc lệch kích thước (vd. sự kiện resize đến muộn). Cấu hình TRƯỚC khung,
        // trong scope riêng của `resize`: phải biết kết quả trước khi lấy texture (`acquire_permit`).
        self.resize(physical.0, physical.1);
        let lost = self.health.lost_message();
        let permit = match acquire_permit(lost.as_deref(), self.configured, &mut self.deferred) {
            Ok(permit) => permit,
            Err(outcome) => {
                self.hard_failures = next_hard_failures(self.hard_failures, true);
                self.loss.note(lost.as_deref(), &outcome);
                return (outcome, FrameAttemptOutcome::Failed);
            }
        };
        let device = self.gpu.core.device.clone();
        let health = Arc::clone(&self.health);
        // Scope ĐỒNG BỘ bao lấy texture (và cấu hình lại khi bề mặt mất/lỗi thời), cấp phát và vẽ. `present` có scope riêng
        // (`present_checked`), sau khi `settle_frame` đã xử lý tài nguyên của khung.
        let (step, errors) = with_counted_scopes(&device, &health, || {
            self.prepare_and_draw(permit, color, list, text_system, scale, physical)
        });
        let errors = std::mem::take(&mut self.begin_errors).then(errors);
        let validation = errors.validation;
        let scope_failed = errors.out_of_memory || validation.is_some();
        settle_frame(&mut self.gpu, self.post.as_mut(), scope_failed);
        let presented = step.is_ok();
        let mut early_attempt = FrameAttemptOutcome::Failed;
        let mut early_hard = false;
        let mut present_failed = false;
        let outcome = match step {
            Err((early, surface, refusal)) => {
                early_hard = refusal == Some(Refusal::ForGood);
                let lost = self.health.lost_message();
                // Có lỗi GPU thì lỗi đó quyết định, không phải ngân sách.
                self.refused = refusal.filter(|_| lost.is_none() && !scope_failed);
                // Device mất hoặc scope báo lỗi thì lần thử là `Failed`, dù bề mặt báo gì.
                early_attempt = if lost.is_some() || scope_failed {
                    FrameAttemptOutcome::Failed
                } else {
                    surface
                };
                early_outcome(
                    lost.as_deref(),
                    errors.out_of_memory,
                    validation.as_deref(),
                    early,
                )
            }
            Ok(drawn) => {
                let frame_errors = ScopeErrors {
                    out_of_memory: errors.out_of_memory,
                    validation,
                };
                let queue = &self.gpu.core.queue;
                let started = self.gpu.times().then(Instant::now);
                let (errors, failed) = present_checked(&device, &health, frame_errors, || {
                    queue.present(drawn.frame);
                });
                present_failed = failed;
                if let Some(started) = started {
                    let now = Instant::now();
                    self.gpu.work.present_ns =
                        Some(u64::try_from((now - started).as_nanos()).unwrap_or(u64::MAX));
                    self.gpu.work.presented_at = Some(now);
                }
                let retry = should_retry(self.last_frame_overflowed, drawn.overflowed);
                self.last_frame_overflowed = drawn.overflowed;
                let lost = self.health.lost_message();
                frame_after_draw(DrawReport {
                    lost: lost.as_deref(),
                    out_of_memory: errors.out_of_memory,
                    validation: errors.validation.as_deref(),
                    held_over_budget: self.gpu.acct.gpu_over_budget(self.gpu.gpu_bytes_held()),
                    retry,
                    overflowed: drawn.overflowed,
                    over_budget_dropped: drawn.dropped,
                })
            }
        };
        // `present` lỗi: khung có thể không hiện, và bề mặt được cấu hình lại ở khung sau.
        let frame_failed = scope_failed || present_failed;
        self.configured = configured_after_scope(self.configured, frame_failed);
        // Khung bị bỏ sớm thì `early_hard` đã quyết: phần giữ có thể vượt trần chỉ vì byte đang chờ GPU (issue #281).
        let hard = frame_failed
            || early_hard
            || (presented
                && matches!(outcome, FrameOutcome::ResourceExhausted)
                && self.gpu.acct.gpu_over_budget(self.gpu.gpu_bytes_held()));
        self.hard_failures = next_hard_failures(self.hard_failures, hard);
        // Lỗi lúc resize (ngoài khung) thay thế một khung present bình thường; khung NeedsRetry/ẩn giữ nó lại.
        let (outcome, remaining) = merge_deferred(self.deferred.take(), outcome);
        self.deferred = remaining;
        self.loss
            .note(self.health.lost_message().as_deref(), &outcome);
        let attempt = if presented {
            presented_attempt_outcome(&outcome)
        } else {
            early_attempt
        };
        (outcome, attempt)
    }

    /// Phần của khung chạy trong error scope: lấy texture của bề mặt ĐÃ cấu hình, vẽ. `Err` là kết
    /// quả sớm (bề mặt chưa dùng được, hoặc đích trung gian `PostMultiplied` không vừa trần cứng) kèm kết quả
    /// lần thử (cho profiler) và lý do nếu khung bị từ chối vì ngân sách.
    fn prepare_and_draw(
        &mut self,
        _permit: AcquirePermit,
        color: Color,
        list: &DisplayList,
        text_system: &mut TextSystem,
        scale: f32,
        physical: (u32, u32),
    ) -> Result<Drawn, (FrameOutcome, FrameAttemptOutcome, Option<Refusal>)> {
        // Không xảy ra: có giấy phép thì bề mặt đã cấu hình, và thả bề mặt thì xoá `configured`.
        let Some(surface) = &self.surface else {
            return Err((
                FrameOutcome::GpuError(Error::Surface("the window has no surface".into())),
                FrameAttemptOutcome::Failed,
                None,
            ));
        };
        // Đích trung gian không vừa trần cứng: không lấy texture, không vẽ, không present.
        let refused = |refusal| {
            (
                FrameOutcome::ResourceExhausted,
                FrameAttemptOutcome::Failed,
                Some(refusal),
            )
        };
        let size = (self.config.width, self.config.height);
        let acquired = acquire_within_budget(&mut self.gpu, self.post.as_mut(), size, || {
            surface.get_current_texture()
        })
        .map_err(refused)?;
        let frame = match acquired {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            other => {
                let failures = self.failed_frames.before(&other);
                let recovery = recovery_after(&other, failures);
                let (create, adapter, config) = (&self.create_surface, &self.adapter, &self.config);
                let create = || create_matching(create, adapter, config);
                let recovered = recover_surface(recovery, &mut self.surface, create, |new| {
                    new.configure(&self.gpu.core.device, config);
                });
                self.surface_broken = rebuild_reason(recovery, recovered.as_ref().err());
                let outcome = surface_failure_outcome(&other, failures);
                self.failed_frames.note(&other);
                return Err(match recovered {
                    Ok(()) => (outcome, surface_attempt_outcome(&other), None),
                    // Không tự xin khung: khung do app hay hệ thống xin sau sẽ thử tạo lại lần nữa.
                    Err(e) => (
                        FrameOutcome::GpuError(Error::Surface(format!(
                            "the lost surface could not be recreated: {e}"
                        ))),
                        FrameAttemptOutcome::Failed,
                        None,
                    ),
                });
            }
        };
        self.failed_frames = FrameFailures::default();
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: self.view_format,
            ..Default::default()
        });
        let over_before = self.gpu.acct.diagnostics.over_budget;
        let overflowed = match &mut self.post {
            None => self.gpu.draw_to_surface(
                &view,
                &frame.texture,
                color,
                list,
                Some(text_system),
                scale,
                physical,
            ),
            // `PostMultiplied`: vẽ premultiplied vào đích trung gian cỡ bề mặt, rồi pass cuối chia alpha.
            Some(post) => {
                let drawn = post.draw(
                    &mut self.gpu,
                    &view,
                    size,
                    color,
                    list,
                    Some(text_system),
                    scale,
                    physical,
                );
                // Không xảy ra: `acquire_within_budget` đã giữ đích trung gian cỡ này.
                drawn.ok_or_else(|| refused(post.refusal(&self.gpu, size)))?
            }
        };
        let dropped = self.gpu.acct.diagnostics.over_budget - over_before;
        // Một submit cho cả khung (WP-RT1 3.6): mọi pass, pass chia alpha và resolve timestamp của profiler, trong
        // cùng error scope, trước present (không chờ GPU). Cửa sổ chạy theo thời gian thật: đồng hồ của pool
        // target là `Instant::now` (3.2).
        self.gpu.submit_frame(&Instant::now);
        Ok(Drawn {
            frame,
            overflowed,
            dropped,
        })
    }
}

/// Lấy texture của bề mặt cỡ `size` bằng `acquire`, chỉ khi khung vừa ngân sách: bề mặt `PostMultiplied` phải giữ được đích
/// trung gian TRƯỚC. Texture đã lấy mà không present thì không trả lại được cho swapchain trên Vulkan: vài khung bị từ chối là
/// hết ảnh, và lần lấy sau chặn luồng giao diện (issue #315).
pub(super) fn acquire_within_budget<T>(
    gpu: &mut Gpu,
    post: Option<&mut PostMultipliedOutput>,
    size: (u32, u32),
    acquire: impl FnOnce() -> T,
) -> Result<T, Refusal> {
    if let Some(post) = post
        && post.staging(gpu, size).is_none()
    {
        return Err(post.refusal(gpu, size));
    }
    Ok(gpu.timed(|work| &mut work.acquire_ns, |_| acquire()))
}

/// Bộ vẽ của một cửa sổ và cách bề mặt sẽ được cấu hình, trước khi có cấu hình bề mặt.
pub(super) struct WindowGpu {
    pub(super) gpu: Gpu,
    /// Định dạng của bề mặt, cũng là định dạng đích của `gpu`.
    pub(super) format: wgpu::TextureFormat,
    pub(super) alpha_mode: wgpu::CompositeAlphaMode,
    /// Chỉ bề mặt `PostMultiplied` (`needs_unpremultiply`).
    pub(super) post: Option<PostMultipliedOutput>,
}

/// Có dùng `card` không. Lúc tạo lại GPU, card thật có thể tạm vắng mặt mà không báo lỗi (wgpu bỏ qua card tạo
/// lỗi khi liệt kê), khi đó chỉ còn bộ vẽ phần mềm: chưa nhận nó (`accept_software` là `false`) để lần thử sau gặp lại card.
pub(crate) fn check_card(card: &Card, accept_software: bool) -> Result<(), Error> {
    if card.software && !accept_software {
        return Err(Error::NoAdapter(format!(
            "only the software adapter {card} is available"
        )));
    }
    Ok(())
}

/// Định dạng của bề mặt có `formats` (capabilities): định dạng sRGB đầu tiên, không có thì định dạng đầu tiên.
fn surface_format(formats: &[wgpu::TextureFormat]) -> Result<wgpu::TextureFormat, Error> {
    formats
        .iter()
        .copied()
        .find(|f| f.remove_srgb_suffix() != *f)
        .or_else(|| formats.first().copied())
        .ok_or_else(|| Error::Surface("surface reports no supported formats".into()))
}

/// Định dạng vẽ cho canvas của trình duyệt có `formats` (capabilities). WebGPU không liệt kê định dạng sRGB nào cho canvas,
/// còn engine xuất màu tuyến tính và để đích tự mã hoá sRGB: vẽ qua view sRGB của cùng định dạng (`canvas_config`). Giữ
/// thứ tự, nên định dạng trình duyệt ưu tiên vẫn đứng đầu.
fn canvas_draw_formats(formats: &[wgpu::TextureFormat]) -> Vec<wgpu::TextureFormat> {
    formats.iter().map(|f| f.add_srgb_suffix()).collect()
}

/// Canvas vẽ bằng `draw`: định dạng để cấu hình (bỏ sRGB, WebGPU không nhận nó ở canvas) và định dạng của view nếu khác.
fn canvas_config(draw: wgpu::TextureFormat) -> (wgpu::TextureFormat, Option<wgpu::TextureFormat>) {
    let canvas = draw.remove_srgb_suffix();
    (canvas, (canvas != draw).then_some(draw))
}

/// Lỗi mà callback của device đã ghi vào `health` từ lần hỏi trước (`seen`), như lỗi validation của khung sắp vẽ. Chỉ web:
/// native bắt lỗi bằng scope của chính khung.
fn late_errors(health: &GpuHealth, seen: &mut u64) -> ScopeErrors {
    let count = health.uncaptured_count();
    let new = count - std::mem::replace(seen, count);
    ScopeErrors {
        out_of_memory: false,
        validation: (new > 0).then(|| format!("{new} GPU error(s) reported by the browser")),
    }
}

/// Khả năng của định dạng `format` trên `adapter`. Bản test có móc `NO_MSAA_FORMAT`: adapter coi như không có 4 mẫu ở
/// đúng định dạng đó (adapter thật nào cũng có, WP-MSAA 3.1).
fn surface_features(
    adapter: &wgpu::Adapter,
    format: wgpu::TextureFormat,
) -> wgpu::TextureFormatFeatureFlags {
    let flags = adapter.get_texture_format_features(format).flags;
    #[cfg(test)]
    if NO_MSAA_FORMAT.with(std::cell::Cell::get) == Some(format) {
        return flags - wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4;
    }
    flags
}

#[cfg(test)]
thread_local! {
    /// Móc test của `surface_features`: định dạng mà adapter coi như không vẽ được 4 mẫu.
    pub(super) static NO_MSAA_FORMAT: std::cell::Cell<Option<wgpu::TextureFormat>> = const { std::cell::Cell::new(None) };
}

/// Bộ vẽ của cửa sổ trên `adapter`, cho bề mặt có `formats` và `alpha_modes` (capabilities). Chọn định dạng
/// (`surface_format`); `Msaa::X4` hỏi khả năng của CHÍNH định dạng đó (`require_msaa`, WP-MSAA 3.2: cửa sổ có thể chọn
/// định dạng khác của offscreen) TRƯỚC khi xin device, không hỗ trợ thì `Error::Unsupported` nêu tên adapter và định
/// dạng; `Msaa::Off` không hỏi gì. Rồi xin device, gắn `health`, tạo `Gpu` (định dạng không có số byte mỗi pixel bị
/// từ chối ở đó, trước texture nào: 7.1, không có đường tính byte riêng cho cửa sổ), đặt số mẫu, và tạo pass chia
/// alpha nếu bề mặt là `PostMultiplied`. Lỗi GPU lúc tạo hai thứ sau là `Err` (`build_checked`).
pub(super) async fn window_gpu_async(
    adapter: &wgpu::Adapter,
    formats: &[wgpu::TextureFormat],
    alpha_modes: &[wgpu::CompositeAlphaMode],
    msaa: Msaa,
    health: &Arc<GpuHealth>,
) -> Result<WindowGpu, Error> {
    let format = surface_format(formats)?;
    if msaa != Msaa::Off {
        require_msaa(
            surface_features(adapter, format),
            &adapter.get_info().name,
            format,
        )?;
    }
    // Profiler (ADR 0017 Q4): xin `TIMESTAMP_QUERY` khi adapter có, như offscreen; hồ sơ device của
    // ADR 0014 (mục 9.7) coi nó là feature tuỳ chọn. Không có thì `FrameStats::gpu` luôn `None`.
    let timestamps = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            required_features: timestamps,
            // Bề mặt được rộng tới giới hạn thật của adapter, không phải 8192 mặc định (W-13). Texture của app và viewport
            // giữ 8192 (`target::scene_texture_limit`).
            required_limits: wgpu::Limits {
                max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d,
                ..wgpu::Limits::default()
            },
            ..Default::default()
        })
        .await
        .map_err(|e| Error::Device(e.to_string()))?;
    attach_health(&device, health);
    let alpha_mode = choose_alpha_mode(alpha_modes);
    // Bộ vẽ trước mọi đối tượng khác: định dạng không có số byte mỗi pixel bị từ chối ở đây, trước khi tạo
    // texture nào (WP-MSAA 7.1).
    // `Gpu` nhận quyền sở hữu `device`; error scope cần một tay cầm riêng của cùng device.
    let scope_device = device.clone();
    let built = build_checked_async(&scope_device, health, || {
        let mut gpu = Gpu::with_health(device, queue, format, Arc::clone(health))?;
        gpu.set_msaa(msaa);
        let post = needs_unpremultiply(alpha_mode)
            .then(|| PostMultipliedOutput::new(&gpu.core.device, format))
            .transpose()?;
        Ok((gpu, post))
    })
    .await;
    let (gpu, post) = keep_or_destroy(&scope_device, built, cfg!(target_arch = "wasm32"))?;
    Ok(WindowGpu {
        gpu,
        format,
        alpha_mode,
        post,
    })
}

/// `built` dựng trên `device`. Hỏng thì trên web phải huỷ hẳn `device`: thả nó ở đó không trả gì (`Retired::release`).
fn keep_or_destroy<T>(
    device: &wgpu::Device,
    built: Result<T, Error>,
    web: bool,
) -> Result<T, Error> {
    if web && built.is_err() {
        device.destroy();
    }
    built
}

/// `window_gpu_async` chặn luồng, cho test.
#[cfg(test)]
pub(super) fn window_gpu(
    adapter: &wgpu::Adapter,
    formats: &[wgpu::TextureFormat],
    alpha_modes: &[wgpu::CompositeAlphaMode],
    msaa: Msaa,
    health: &Arc<GpuHealth>,
) -> Result<WindowGpu, Error> {
    pollster::block_on(window_gpu_async(
        adapter,
        formats,
        alpha_modes,
        msaa,
        health,
    ))
}

/// `with_frame_scopes` cộng lưới an toàn của `health`: lỗi `f` gây ra mà không vào scope nào thì tính như lỗi validation.
/// Dùng cho khung và cho `configure`. `health` phải đã gắn vào `device` (`attach_health`).
fn with_counted_scopes<T>(
    device: &wgpu::Device,
    health: &GpuHealth,
    f: impl FnOnce() -> T,
) -> (T, ScopeErrors) {
    let uncaptured_before = health.uncaptured_count();
    let (value, mut errors) = with_frame_scopes(device, f);
    let uncaptured = health.uncaptured_count() - uncaptured_before;
    if uncaptured > 0 && errors.validation.is_none() {
        errors.validation = Some(format!("{uncaptured} uncaptured GPU error(s)"));
    }
    (value, errors)
}

/// Present khung có lỗi `frame`, trong scope riêng (W-12). Trả lỗi của cả khung lẫn `present` (lỗi của khung có trước nên
/// đứng trước), và `present` có lỗi không. wgpu 31 bỏ trạng thái `Lost`/`Outdated` của `present`: lần lấy texture kế mới thấy.
fn present_checked(
    device: &wgpu::Device,
    health: &GpuHealth,
    frame: ScopeErrors,
    present: impl FnOnce(),
) -> (ScopeErrors, bool) {
    let ((), errors) = with_counted_scopes(device, health, present);
    let failed = errors != ScopeErrors::default();
    (frame.then(errors), failed)
}

/// Chạy `build` (tạo đối tượng GPU của bộ vẽ) và đổi mọi lỗi GPU của nó thành `Err`. Error scope không đủ: lỗi
/// `Internal` của wgpu (vd. driver không biên dịch được pipeline) chỉ tới lưới an toàn của `health`, còn mất device chỉ
/// tới callback của nó. `health` phải đã gắn vào `device` (`attach_health`).
async fn build_checked_async<T>(
    device: &wgpu::Device,
    health: &GpuHealth,
    build: impl FnOnce() -> Result<T, Error>,
) -> Result<T, Error> {
    let uncaptured_before = health.uncaptured_count();
    let (built, errors) = frame_scopes_async(device, build).await;
    let uncaptured = health.uncaptured_count() - uncaptured_before;
    match build_error(&errors, uncaptured, health.lost_message().as_deref()) {
        Some(error) => Err(error),
        None => built,
    }
}

/// `build_checked_async` chặn luồng, cho test.
#[cfg(test)]
fn build_checked<T>(
    device: &wgpu::Device,
    health: &GpuHealth,
    build: impl FnOnce() -> Result<T, Error>,
) -> Result<T, Error> {
    pollster::block_on(build_checked_async(device, health, build))
}

/// Lỗi GPU lúc tạo bộ vẽ; `None` nếu sạch. Hết bộ nhớ đứng trước (như offscreen): nó kéo theo mất device hoặc lỗi
/// validation của đối tượng dùng tài nguyên hỏng, nên là nguyên nhân gốc.
fn build_error(errors: &ScopeErrors, uncaptured: u64, lost: Option<&str>) -> Option<Error> {
    if errors.out_of_memory {
        return Some(Error::Budget(
            "GPU out of memory while creating the window renderer".into(),
        ));
    }
    if let Some(reason) = lost {
        return Some(Error::DeviceLost(reason.to_owned()));
    }
    let detail = if let Some(message) = &errors.validation {
        format!("GPU validation error: {message}")
    } else if uncaptured > 0 {
        format!(
            "{uncaptured} uncaptured GPU error(s) while creating the window renderer, see stderr"
        )
    } else {
        return None;
    };
    Some(Error::Device(detail))
}

/// Sau error scope của khung (`scope_failed`: scope báo lỗi): đích trung gian `PostMultiplied` tạo trong scope lỗi bị thả
/// (`PostMultipliedOutput::settle`), và attachment nhiều mẫu vừa tạo trong scope lỗi bị thả rồi vài khung vẽ 1 mẫu
/// (`Gpu::finish_attachments`, như offscreen). `R` ghi trong khung lỗi thành Cũ (`Gpu::settle_window_scene`). Mọi tài nguyên khác sống qua khung có thể hỏng cũng bị bỏ
/// (`Gpu::distrust_frame_resources`), nếu không các khung sau dùng lại chúng và lỗi mãi. Khung phải đã submit hoặc chưa
/// mở. `Renderer::render` và test của đường cửa sổ cùng gọi hàm này.
pub(super) fn settle_frame(
    gpu: &mut Gpu,
    post: Option<&mut PostMultipliedOutput>,
    scope_failed: bool,
) {
    if let Some(post) = post {
        post.settle(scope_failed, &mut gpu.acct);
    }
    gpu.settle_window_scene(scope_failed);
    gpu.finish_attachments(scope_failed);
    if scope_failed {
        gpu.distrust_frame_resources();
    }
}

/// Vòng lặp có tự xin khung tiếp cho path bị hoãn không. Hỏi trước `Gpu::end_attempt`. Van path chỉ đổi khi có khung
/// submit, nên lần thử không submit (mất device, bề mặt chưa cấu hình được, bị che) không được đọc lại lời xin của khung
/// cũ: engine sẽ xin khung mãi (issue #226). `stalled`: `Renderer::surface_stalled`, vòng lặp đang dừng tự vẽ.
pub(super) fn path_frame_due(gpu: &Gpu, stalled: bool) -> bool {
    !stalled && gpu.work.submits > 0 && gpu.wants_path_frame()
}

/// `Gpu::begin_attempt` của cửa sổ; trả lỗi GPU của nó để tính vào khung của lần thử. Chỉ mức `GpuTimings` chạm device
/// (tạo vòng timer). Vòng tạo lỗi bị bỏ ngay: lần thử không được đo nhưng vẽ bình thường, lần sau tạo lại.
pub(super) fn begin_attempt(
    gpu: &mut Gpu,
    health: &GpuHealth,
    attempt: u64,
    level: ProfileLevel,
) -> ScopeErrors {
    if !level.gpu_times() {
        gpu.begin_attempt(attempt, level);
        return ScopeErrors::default();
    }
    let device = gpu.core.device.clone();
    let ((), errors) = with_counted_scopes(&device, health, || gpu.begin_attempt(attempt, level));
    if errors != ScopeErrors::default() {
        gpu.drop_frame_timer();
    }
    errors
}

/// Mất device đã tới ứng dụng chưa. Khung vẽ trên device đã mất tự báo; ngoài ra vòng lặp phát đúng một `Frame` khi
/// callback mất device đánh thức nó (W-10).
#[derive(Debug, Default)]
struct LossReport {
    reported: bool,
}

impl LossReport {
    /// Khung vừa cho `outcome`, kết quả sẽ tới ứng dụng.
    fn note(&mut self, lost: Option<&str>, outcome: &FrameOutcome) {
        self.reported |= lost.is_some_and(|lost| *outcome == lost_outcome(lost));
    }

    /// Kết quả cần phát nếu device đã mất mà chưa báo; từ đó coi như đã báo.
    fn take(&mut self, lost: Option<&str>) -> Option<FrameOutcome> {
        let outcome = lost_outcome(lost?);
        (!std::mem::replace(&mut self.reported, true)).then_some(outcome)
    }
}

/// Kết quả báo mất device (lý do `lost`).
fn lost_outcome(lost: &str) -> FrameOutcome {
    frame_after_draw(DrawReport {
        lost: Some(lost),
        ..DrawReport::default()
    })
}

/// Chuẩn bị bề mặt cho lần thử sau theo `recovery`. Bề mặt cũ được thả ngay khi có bề mặt mới, trước khi cấu hình: một cửa sổ
/// không nhận hai swapchain cùng lúc. `Err`: không tạo lại được, bề mặt cũ giữ nguyên.
fn recover_surface<S>(
    recovery: Recovery,
    surface: &mut Option<S>,
    create: impl FnOnce() -> Result<S, String>,
    configure: impl FnOnce(&S),
) -> Result<(), String> {
    if recovery.recreate {
        *surface = Some(create()?);
    }
    if recovery.reconfigure
        && let Some(surface) = surface
    {
        configure(surface);
    }
    Ok(())
}

/// Thả bề mặt khi ứng dụng bị treo: Android huỷ cửa sổ gốc ngay sau đó. Bề mặt mới phải được cấu hình lại từ đầu.
fn release_surface<S>(surface: &mut Option<S>, configured: &mut Option<(u32, u32)>) {
    *surface = None;
    *configured = None;
}

/// Tạo lại bề mặt đã thả khi ứng dụng chạy lại; đang có bề mặt, hoặc device đã mất, thì không làm gì. Được thì bề mặt mới
/// thay cho cả bề mặt cũ đã hỏng: xoá `broken`. Không được thì ghi lý do vào `broken` và trả nó.
fn restore_surface<S>(
    surface: &mut Option<S>,
    broken: &mut Option<String>,
    device_lost: bool,
    create: impl FnOnce() -> Result<S, String>,
) -> Option<String> {
    if surface.is_some() || device_lost {
        return None;
    }
    let created = create().map_err(|e| format!("no usable surface after resuming: {e}"));
    *broken = created.as_ref().err().cloned();
    *surface = created.ok();
    broken.clone()
}

/// Bề mặt mới từ `create`, nếu bộ vẽ đang có dùng được nó (`check_surface`).
fn create_matching(
    create: impl FnOnce() -> Result<wgpu::Surface<'static>, String>,
    adapter: &wgpu::Adapter,
    config: &wgpu::SurfaceConfiguration,
) -> Result<wgpu::Surface<'static>, String> {
    let new = create()?;
    let caps = new.get_capabilities(adapter);
    check_surface(&caps.formats, &caps.alpha_modes, caps.usages, config)?;
    Ok(new)
}

/// Bề mặt vừa tạo lại có dùng được với bộ vẽ đang có không: pipeline của nó gắn với định dạng và cách ghép alpha cũ.
fn check_surface(
    formats: &[wgpu::TextureFormat],
    alpha_modes: &[wgpu::CompositeAlphaMode],
    usages: wgpu::TextureUsages,
    config: &wgpu::SurfaceConfiguration,
) -> Result<(), String> {
    if !formats.contains(&config.format) {
        return Err(format!("it no longer supports {:?}", config.format));
    }
    let auto = config.alpha_mode == wgpu::CompositeAlphaMode::Auto;
    if !auto && !alpha_modes.contains(&config.alpha_mode) {
        return Err(format!("it no longer supports {:?}", config.alpha_mode));
    }
    if !usages.contains(config.usage) {
        return Err(format!("it no longer supports {:?}", config.usage));
    }
    Ok(())
}

/// Lý do phải thay cả bộ vẽ sau khi xử lý một lần lấy texture hỏng theo `recovery`; `None`: bề mặt còn cứu được. `error`: lỗi
/// lúc tạo lại bề mặt. Bề mặt mới mà vẫn `Lost` tới hết số lần thử thì hỏng ở tầng dưới, có thể là device mất mà wgpu không
/// báo. `Outdated` và hết giờ không tính: thay bộ vẽ làm mất texture của ứng dụng.
fn rebuild_reason(recovery: Recovery, error: Option<&String>) -> Option<String> {
    if let Some(error) = error {
        return Some(format!("the lost surface could not be recreated: {error}"));
    }
    (recovery.recreate && !recovery.redraw)
        .then(|| "the surface is still lost after being recreated".into())
}

/// Khung đã vẽ xong nhưng chưa present.
struct Drawn {
    frame: wgpu::SurfaceTexture,
    overflowed: bool,
    dropped: u64,
}

/// Lỗi scope (hết bộ nhớ, validation) thành kết quả khung; `None` nếu không có lỗi.
fn scope_failure(out_of_memory: bool, validation: Option<&str>) -> Option<FrameOutcome> {
    frame_after_draw(DrawReport {
        out_of_memory,
        validation,
        ..DrawReport::default()
    })
    .into_failure()
}

/// Lỗi bắt được lúc resize (ngoài khung) chỉ thay thế một khung thành công bình thường; kết quả khác giữ nguyên.
/// Kết quả khi chưa lấy được texture: device lost thắng mọi thứ (không `NeedsRetry` thêm), rồi lỗi scope, rồi
/// kết quả sớm của bề mặt.
fn early_outcome(
    lost: Option<&str>,
    out_of_memory: bool,
    validation: Option<&str>,
    early: FrameOutcome,
) -> FrameOutcome {
    if let Some(lost) = lost {
        return lost_outcome(lost);
    }
    scope_failure(out_of_memory, validation).unwrap_or(early)
}

/// Giữ lỗi hoãn ĐẦU TIÊN: resize sạch sau không xoá lỗi của resize trước (chưa có khung nào báo).
fn keep_first_failure(
    old: Option<FrameOutcome>,
    new: Option<FrameOutcome>,
) -> Option<FrameOutcome> {
    old.or(new)
}

fn merge_deferred(
    deferred: Option<FrameOutcome>,
    outcome: FrameOutcome,
) -> (FrameOutcome, Option<FrameOutcome>) {
    match (deferred, outcome) {
        // Khung present bình thường: lỗi hoãn thay thế nó.
        (Some(deferred), FrameOutcome::Success { presented: true }) => (deferred, None),
        // Khung đã là lỗi cứng: nó là kết quả báo, lỗi hoãn coi như đã báo.
        (_, outcome @ (FrameOutcome::GpuError(_) | FrameOutcome::ResourceExhausted)) => {
            (outcome, None)
        }
        // NeedsRetry / không present: giữ lỗi hoãn cho khung sau, không làm mất.
        (deferred, outcome) => (outcome, deferred),
    }
}

/// Kết quả của khung khi bề mặt chưa dùng được, `None` nếu lấy texture được. Hỏi SAU `Renderer::resize` và TRƯỚC
/// `get_current_texture`: với bề mặt chưa `configure` thành công lần nào, wgpu không có device để báo lỗi nên panic
/// (`SurfaceError::NotConfigured`). Mất device đứng trước `configured`: `configure` gặp mất device không báo vào scope
/// nào, nên `configured` vẫn có thể là `Some`. Lỗi của lần cấu hình (`deferred`) được lấy ra: khung này báo nó.
fn unready_outcome(
    lost: Option<&str>,
    configured: Option<(u32, u32)>,
    deferred: &mut Option<FrameOutcome>,
) -> Option<FrameOutcome> {
    if let Some(lost) = lost {
        // Mất device: chỉ báo, không quay vòng thử lại (Q3). Vòng lặp cửa sổ thay cả bộ vẽ (`platform::gpu_slot`).
        return Some(lost_outcome(lost));
    }
    if configured.is_some() {
        return None;
    }
    Some(deferred.take().unwrap_or_else(|| {
        FrameOutcome::GpuError(Error::Surface("the surface is not configured".into()))
    }))
}

/// Bằng chứng bề mặt lấy texture được: `prepare_and_draw` đòi nó, nên `render` không thể đi tiếp khi `acquire_permit` từ
/// chối (mã không biên dịch). Chỉ `acquire_permit` tạo.
struct AcquirePermit(());

/// `unready_outcome` dưới dạng giấy phép lấy texture: `Err` là kết quả của khung, không được lấy texture.
fn acquire_permit(
    lost: Option<&str>,
    configured: Option<(u32, u32)>,
    deferred: &mut Option<FrameOutcome>,
) -> Result<AcquirePermit, FrameOutcome> {
    match unready_outcome(lost, configured, deferred) {
        Some(outcome) => Err(outcome),
        None => Ok(AcquirePermit(())),
    }
}

/// Ghi kết quả một lần cấu hình (`errors`): lỗi thì huỷ `configured` và hoãn lỗi tới khung kế tiếp.
fn record_configure(
    configured: &mut Option<(u32, u32)>,
    deferred: &mut Option<FrameOutcome>,
    errors: &ScopeErrors,
) {
    let new = scope_failure(errors.out_of_memory, errors.validation.as_deref());
    *configured = configured_after_scope(*configured, new.is_some());
    *deferred = keep_first_failure(deferred.take(), new);
}

/// Giá trị `configured` sau một bước có error scope: scope báo lỗi (OOM/validation) thì kích thước vừa
/// cấu hình không được coi là đã áp dụng, để khung sau cấu hình lại.
fn configured_after_scope(
    configured: Option<(u32, u32)>,
    scope_failed: bool,
) -> Option<(u32, u32)> {
    if scope_failed { None } else { configured }
}

/// Cấu hình lại bề mặt chỉ khi cần và device còn sống (gọi GPU sau khi mất device là lỗi).
fn should_configure(configured: Option<(u32, u32)>, target: (u32, u32), device_lost: bool) -> bool {
    !device_lost && needs_configure(configured, target)
}

/// Số khung cứng liên tiếp sau một khung nữa (bão hoà, không tràn).
pub(super) fn next_hard_failures(previous: u32, hard: bool) -> u32 {
    if hard { previous.saturating_add(1) } else { 0 }
}

/// Đủ khung cứng liên tiếp để vòng liên tục ngừng tự vẽ (một sự kiện bên ngoài vẫn gây khung mới).
pub(super) fn hard_failures_stalled(count: u32) -> bool {
    count >= MAX_FRAME_RETRIES
}

/// Gắn callback mất device và lưới an toàn lỗi không bị scope bắt vào `health` (chỉ đường cửa sổ).
fn attach_health(device: &wgpu::Device, health: &Arc<GpuHealth>) {
    let lost = health.clone();
    device.set_device_lost_callback(move |reason, message| {
        lost.record_lost(&format!("{reason:?}: {message}"));
    });
    let uncaptured = health.clone();
    device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
        uncaptured.record_uncaptured(&error.to_string());
    }));
}

/// ƯỚC TÍNH byte texture swapchain của `config` (`độ trễ khung + 1` ảnh; tràn thì coi như vô hạn để mọi thứ
/// khác bị bỏ). KHÔNG gồm đích trung gian `PostMultiplied`: byte thực của nó nằm riêng trong
/// `Accounting::staging_bytes`, ghi lúc tạo và thả.
fn surface_estimate(config: &wgpu::SurfaceConfiguration) -> u64 {
    // Định dạng không có số byte đã bị `Gpu::with_health` từ chối; ở đây vẫn không đoán số byte (WP-MSAA 7.1):
    // không biết thì coi như vô hạn.
    let Some(bpp) = config.format.block_copy_size(None) else {
        return u64::MAX;
    };
    let images = config.desired_maximum_frame_latency.saturating_add(1);
    surface_bytes_estimate(config.width, config.height, bpp, images).unwrap_or(u64::MAX)
}

/// Alpha mode của bề mặt (ADR 0015 QĐ-8, "Surface — alpha mode"), cửa sổ có ý định đục: `Opaque` nếu có;
/// không thì `PreMultiplied`; không thì `PostMultiplied` (khung qua pass chia alpha, `unpremultiply`); không
/// thì `Inherit` (coi như `Opaque`, chưa kiểm). Không phụ thuộc thứ tự capabilities liệt kê. Danh sách rỗng
/// (wgpu không hứa không xảy ra) thì `Auto`.
fn choose_alpha_mode(modes: &[wgpu::CompositeAlphaMode]) -> wgpu::CompositeAlphaMode {
    use wgpu::CompositeAlphaMode::{Auto, Inherit, Opaque, PostMultiplied, PreMultiplied};
    [Opaque, PreMultiplied, PostMultiplied, Inherit]
        .into_iter()
        .find(|mode| modes.contains(mode))
        .unwrap_or(Auto)
}

/// Bề mặt mode `mode` cần khung alpha THẲNG (trình ghép tự nhân alpha), tức vẽ qua đích trung gian và pass
/// chia alpha. `Opaque`/`Inherit` (trình ghép bỏ alpha) và `PreMultiplied` dùng thẳng giá trị premultiplied.
fn needs_unpremultiply(mode: wgpu::CompositeAlphaMode) -> bool {
    mode == wgpu::CompositeAlphaMode::PostMultiplied
}

/// Có cần cấu hình lại bề mặt để vẽ ở kích thước `target` không: chỉ khi `target` vẽ được và khác
/// kích thước đã cấu hình. Chuỗi minimized (0x0) rồi khôi phục không cấu hình thừa, và bề mặt
/// chưa từng cấu hình (tạo lúc minimized) luôn được cấu hình trước khi lấy texture.
fn needs_configure(configured: Option<(u32, u32)>, target: (u32, u32)) -> bool {
    is_drawable(target) && configured != Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recreated_surface_must_match_the_renderer() {
        use wgpu::CompositeAlphaMode::{Auto, Opaque, PreMultiplied};
        use wgpu::TextureFormat::{Bgra8UnormSrgb, Rgba8UnormSrgb, Rgba16Float};
        let config = |alpha_mode| wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: Bgra8UnormSrgb,
            width: 1,
            height: 1,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: FRAME_LATENCY,
            alpha_mode,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        let same = [Rgba8UnormSrgb, Bgra8UnormSrgb];
        let draw = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let check =
            |formats: &[_], modes: &[_], config: &_| check_surface(formats, modes, draw, config);
        assert_eq!(check(&same, &[Opaque], &config(Opaque)), Ok(()));
        // `Auto` chỉ được chọn khi bề mặt không liệt kê mode nào.
        assert_eq!(check(&same, &[], &config(Auto)), Ok(()));
        assert!(check(&[Rgba16Float], &[Opaque], &config(Opaque)).is_err());
        assert!(check(&same, &[PreMultiplied], &config(Opaque)).is_err());
        assert!(check(&[], &[], &config(Opaque)).is_err());
        // Bộ vẽ có `R` chép vào bề mặt: bề mặt mới không nhận bản chép thì phải thay cả bộ vẽ.
        let mut copied = config(Opaque);
        copied.usage |= wgpu::TextureUsages::COPY_DST;
        assert!(check(&same, &[Opaque], &copied).is_err());
    }

    #[test]
    fn only_a_hopeless_surface_replaces_the_renderer() {
        use wgpu::CurrentSurfaceTexture as T;
        let failed = "no window".to_owned();
        let last = MAX_FRAME_RETRIES;
        assert!(rebuild_reason(recovery_after(&T::Lost, 0), Some(&failed)).is_some());
        for failures in 0..last {
            let recovery = recovery_after(&T::Lost, failures);
            assert_eq!(rebuild_reason(recovery, None), None, "{failures}");
        }
        assert!(rebuild_reason(recovery_after(&T::Lost, last), None).is_some());
        for other in [T::Outdated, T::Timeout, T::Occluded, T::Validation] {
            let recovery = recovery_after(&other, last);
            assert_eq!(rebuild_reason(recovery, None), None, "{other:?}");
        }
    }

    /// Tạo bộ vẽ cửa sổ (lúc mở, lúc phục hồi) phải giữ khoá GPU: `OffscreenRenderer` ở luồng khác có thể đang tạo device. Cửa sổ
    /// giả từ chối trao tay cầm, nên không cần màn hình hay adapter.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn a_window_renderer_is_created_under_the_gpu_lock() {
        use wgpu::rwh;
        thread_local! {
            static HELD: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        let note = || HELD.with(|h| h.borrow_mut().push(crate::gpu::lock::holds_gpu_lock()));
        #[derive(Clone)]
        struct NoWindow(fn());
        impl rwh::HasWindowHandle for NoWindow {
            fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> {
                (self.0)();
                Err(rwh::HandleError::Unavailable)
            }
        }
        impl rwh::HasDisplayHandle for NoWindow {
            fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> {
                (self.0)();
                Err(rwh::HandleError::Unavailable)
            }
        }
        let created = Renderer::new(NoWindow(note), (8, 8), Msaa::Off, true);
        assert!(matches!(
            created.map(drop).map_err(|e| e.error),
            Err(Error::Surface(_))
        ));
        let held = HELD.with(std::cell::RefCell::take);
        assert!(
            !held.is_empty() && held.iter().all(|held| *held),
            "{held:?}"
        );
        assert!(!crate::gpu::lock::holds_gpu_lock(), "khoá được trả");
    }

    #[test]
    fn a_software_adapter_is_taken_only_when_accepted() {
        use wgpu::DeviceType::{Cpu, DiscreteGpu, IntegratedGpu, Other, VirtualGpu};
        for device in [Cpu, DiscreteGpu, IntegratedGpu, Other, VirtualGpu] {
            let card = Card::of(&wgpu::AdapterInfo::new(device, wgpu::Backend::Vulkan));
            assert_eq!(check_card(&card, true), Ok(()), "{device:?}");
            let refused = check_card(&card, false);
            assert_eq!(
                matches!(refused, Err(Error::NoAdapter(_))),
                device == Cpu,
                "{device:?}: {refused:?}"
            );
        }
    }

    #[test]
    fn surface_lifecycle_minimize_restore_resize() {
        let mut configured = None;
        let mut configures = 0;
        // Tạo lúc minimized, khôi phục, resize trùng lặp, minimize, khôi phục cùng cỡ, đổi cỡ.
        let sizes = [
            (0, 0),
            (800, 600),
            (800, 600),
            (0, 0),
            (800, 600),
            (1024, 768),
            (0, 768),
            (1024, 768),
        ];
        for target in sizes {
            if needs_configure(configured, target) {
                configured = Some(target);
                configures += 1;
            }
        }
        assert_eq!(configured, Some((1024, 768)));
        assert_eq!(configures, 2); // chỉ 800x600 và 1024x768
    }

    /// Bảng đủ 16 tập con của 4 mode (kể cả rỗng ⇒ `Auto`), mỗi tập thử theo thứ tự xuôi và ngược: mode chọn
    /// theo ưu tiên của QĐ-8, không theo vị trí trong capabilities. Cột `want` viết tay theo bit
    /// (1 = `Opaque`, 2 = `PreMultiplied`, 4 = `PostMultiplied`, 8 = `Inherit`).
    #[test]
    fn alpha_mode_follows_the_contract_priority_for_every_capability_set() {
        use wgpu::CompositeAlphaMode::{Auto, Inherit, Opaque, PostMultiplied, PreMultiplied};
        let all = [Opaque, PreMultiplied, PostMultiplied, Inherit];
        let want = [
            Auto,           // 0: rỗng
            Opaque,         // 1
            PreMultiplied,  // 2
            Opaque,         // 3
            PostMultiplied, // 4
            Opaque,         // 5
            PreMultiplied,  // 6
            Opaque,         // 7
            Inherit,        // 8
            Opaque,         // 9
            PreMultiplied,  // 10
            Opaque,         // 11
            PostMultiplied, // 12
            Opaque,         // 13
            PreMultiplied,  // 14
            Opaque,         // 15
        ];
        for (mask, want) in want.into_iter().enumerate() {
            let mut modes: Vec<_> = (0..4)
                .filter(|bit| mask & (1 << bit) != 0)
                .map(|bit| all[bit])
                .collect();
            assert_eq!(choose_alpha_mode(&modes), want, "tập {mask}: {modes:?}");
            modes.reverse();
            assert_eq!(
                choose_alpha_mode(&modes),
                want,
                "tập {mask} ngược: {modes:?}"
            );
            assert_eq!(needs_unpremultiply(want), want == PostMultiplied);
        }
    }

    /// Ước tính swapchain là `độ trễ + 1` ảnh và KHÔNG gồm đích trung gian `PostMultiplied` (byte thực của
    /// nó nằm riêng trong `staging_bytes`, ghi lúc tạo/thả: `unpremultiply` tests), nên sau đổi cỡ sổ không
    /// còn tính một ảnh theo cỡ MỚI cho texture chưa tạo. Tính tay: 1920 × 1080 × 4 × 3 = 24 883 200 B.
    #[test]
    fn surface_estimate_counts_swapchain_images_only() {
        let mut config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: wgpu::TextureFormat::Bgra8UnormSrgb,
            width: 1920,
            height: 1080,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: FRAME_LATENCY,
            alpha_mode: wgpu::CompositeAlphaMode::PostMultiplied,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        assert_eq!(surface_estimate(&config), 24_883_200);
        config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
        assert_eq!(surface_estimate(&config), 24_883_200);
        (config.width, config.height) = (u32::MAX, u32::MAX);
        assert_eq!(surface_estimate(&config), u64::MAX);
    }

    #[test]
    fn never_configured_surface_is_configured_before_first_draw() {
        assert!(needs_configure(None, (1, 1)));
        assert!(!needs_configure(None, (0, 0)));
    }

    #[test]
    fn destroyed_device_is_recorded_as_lost() {
        let _gpu = crate::gpu::test_gpu();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                force_fallback_adapter: true,
                ..Default::default()
            }))
        else {
            assert!(
                std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                "MACON_REQUIRE_GPU set but no software adapter"
            );
            return;
        };
        let (device, _queue) =
            pollster::block_on(adapter.request_device(&Default::default())).expect("device");
        let health = Arc::new(GpuHealth::default());
        attach_health(&device, &health);
        assert_eq!(health.lost_message(), None);
        device.destroy();
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let message = health.lost_message().expect("device lost recorded");
        assert!(message.contains("Destroyed"), "{message}");
    }

    /// Issue #459: dựng bộ vẽ hỏng sau khi đã có device thì web phải huỷ device; native để `Drop` lo như cũ.
    #[test]
    fn a_device_without_a_renderer_is_destroyed_on_the_web() {
        let _gpu = crate::gpu::test_gpu();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                force_fallback_adapter: true,
                ..Default::default()
            }))
        else {
            assert!(
                std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                "MACON_REQUIRE_GPU set but no software adapter"
            );
            println!("SKIPPED: no software adapter");
            return;
        };
        let (device, _queue) =
            pollster::block_on(adapter.request_device(&Default::default())).expect("device");
        let health = Arc::new(GpuHealth::default());
        attach_health(&device, &health);
        let lost = || {
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            health.lost_message().is_some()
        };
        let failed = || Err::<(), _>(Error::Device("no pipeline".into()));
        assert_eq!(keep_or_destroy(&device, Ok(7), true), Ok(7));
        assert_eq!(keep_or_destroy(&device, failed(), false), failed());
        assert!(!lost(), "bộ vẽ dựng được, hoặc native");
        assert_eq!(keep_or_destroy(&device, failed(), true), failed());
        assert!(lost());
    }

    /// P1-d: device đã mất thì không được gọi GPU (cấu hình bề mặt) nữa.
    #[test]
    fn no_configure_after_device_lost() {
        assert!(should_configure(None, (800, 600), false));
        assert!(!should_configure(None, (800, 600), true));
        assert!(!should_configure(Some((1, 1)), (800, 600), true));
        assert!(!should_configure(None, (0, 0), false));
    }

    /// W-10: mất device thật đánh thức vòng lặp (không `Woken`) và cho đúng một kết quả để phát. Khung đã báo mất device
    /// thì lời đánh thức không phát thêm.
    #[test]
    fn a_lost_device_wakes_the_loop_and_is_reported_once() {
        use crate::runtime::scheduler::{Proxy, Requests, Waker};
        struct Open;
        impl Waker for Open {
            fn wake(&self) -> bool {
                true
            }
        }
        let _gpu = crate::gpu::test_gpu();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                force_fallback_adapter: true,
                ..Default::default()
            }))
        else {
            assert!(
                std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                "MACON_REQUIRE_GPU set but no software adapter"
            );
            println!("SKIPPED: no software adapter");
            return;
        };
        let (device, _queue) =
            pollster::block_on(adapter.request_device(&Default::default())).expect("device");
        let health = Arc::new(GpuHealth::default());
        attach_health(&device, &health);
        let proxy = Proxy::new(Open);
        let notifier = proxy.clone();
        health.on_lost(move || notifier.device_lost());
        let mut idle = LossReport::default();
        assert_eq!(idle.take(health.lost_message().as_deref()), None);
        assert_eq!(proxy.take(), Requests::default());

        device.destroy();
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        assert_eq!(
            proxy.take(),
            Requests {
                device_lost: true,
                ..Requests::default()
            }
        );
        let lost = health.lost_message();
        let first = idle.take(lost.as_deref());
        assert!(
            matches!(&first, Some(FrameOutcome::GpuError(Error::DeviceLost(m))) if m.contains("Destroyed")),
            "{first:?}"
        );
        assert_eq!(idle.take(lost.as_deref()), None, "chỉ phát một lần");

        let mut drawing = LossReport::default();
        // Khung báo kết quả khác không tính là đã báo mất device.
        drawing.note(lost.as_deref(), &FrameOutcome::ResourceExhausted);
        drawing.note(None, first.as_ref().expect("có kết quả"));
        assert!(!drawing.reported);
        drawing.note(lost.as_deref(), first.as_ref().expect("có kết quả"));
        assert_eq!(drawing.take(lost.as_deref()), None, "khung đã báo rồi");
    }

    /// P2-e: chỉ lỗi cứng liên tiếp (OOM, validation, vượt ngân sách giữ cố định) mới làm vòng liên tục dừng.
    #[test]
    fn hard_failures_stall_after_the_retry_limit_and_reset_on_success() {
        let mut n = 0;
        for _ in 0..MAX_FRAME_RETRIES {
            assert!(!hard_failures_stalled(n));
            n = next_hard_failures(n, true);
        }
        assert!(hard_failures_stalled(n));
        // Khung tốt đặt lại: bề mặt phục hồi thì vòng liên tục chạy tiếp.
        assert_eq!(next_hard_failures(n, false), 0);
        assert!(!hard_failures_stalled(next_hard_failures(n, false)));
        // Không tràn số khi lỗi kéo dài.
        assert_eq!(next_hard_failures(u32::MAX, true), u32::MAX);
    }

    /// PM #867(2): device lost giữa chừng khi chưa lấy được texture thì báo lỗi, không `NeedsRetry` thêm.
    #[test]
    fn device_lost_beats_an_early_surface_retry() {
        let retry =
            FrameOutcome::NeedsRetry(crate::runtime::frame::RetryReason::SurfaceReconfigured);
        assert!(matches!(
            early_outcome(Some("lost"), false, None, retry.clone()),
            FrameOutcome::GpuError(Error::DeviceLost(_))
        ));
        assert_eq!(early_outcome(None, false, None, retry.clone()), retry);
        assert_eq!(
            early_outcome(None, true, None, retry),
            FrameOutcome::ResourceExhausted
        );
    }

    /// Review #875(1): khung NeedsRetry hoặc không present KHÔNG được làm mất lỗi resize đã hoãn.
    #[test]
    fn deferred_failure_survives_retry_and_hidden_frames() {
        let failure = Some(FrameOutcome::ResourceExhausted);
        let retry =
            FrameOutcome::NeedsRetry(crate::runtime::frame::RetryReason::SurfaceReconfigured);
        let hidden = FrameOutcome::Success { presented: false };
        assert_eq!(
            merge_deferred(failure.clone(), retry.clone()),
            (retry, failure.clone())
        );
        assert_eq!(
            merge_deferred(failure.clone(), hidden.clone()),
            (hidden, failure.clone())
        );
        // Khung đã là lỗi cứng thì nó là kết quả báo, lỗi hoãn coi như đã báo.
        let err = FrameOutcome::GpuError(Error::Device("x".into()));
        assert_eq!(merge_deferred(failure, err.clone()), (err, None));
    }

    /// Review #875(2): scope báo lỗi lúc configure thì `configured` bị huỷ để khung sau cấu hình lại.
    #[test]
    fn a_failed_configure_is_not_remembered_as_configured() {
        let size = Some((800, 600));
        assert_eq!(configured_after_scope(size, true), None);
        assert_eq!(configured_after_scope(size, false), size);
        assert!(needs_configure(
            configured_after_scope(size, true),
            (800, 600)
        ));
    }

    /// W-5: bề mặt chưa cấu hình được thì khung báo lỗi của lần cấu hình (đúng một lần) và KHÔNG lấy texture; mất device
    /// ngay trong lần cấu hình đầu cũng vậy, dù `configured` đã là `Some`.
    #[test]
    fn an_unconfigured_surface_is_never_acquired() {
        let size = Some((800, 600));
        let mut deferred = Some(FrameOutcome::ResourceExhausted);
        assert_eq!(unready_outcome(None, size, &mut deferred), None);
        assert_eq!(deferred, Some(FrameOutcome::ResourceExhausted));
        assert_eq!(
            unready_outcome(None, None, &mut deferred),
            Some(FrameOutcome::ResourceExhausted)
        );
        assert_eq!(deferred, None);
        assert!(matches!(
            unready_outcome(None, None, &mut deferred),
            Some(FrameOutcome::GpuError(Error::Surface(_)))
        ));
        for configured in [None, size] {
            assert!(matches!(
                unready_outcome(Some("gone"), configured, &mut None),
                Some(FrameOutcome::GpuError(Error::DeviceLost(m))) if m == "gone"
            ));
        }
    }

    /// W-5, cả chuỗi như `Renderer::new` rồi các khung: cửa sổ rộng hơn giới hạn nên mọi `configure` lỗi và vòng liên tục
    /// dừng; thu nhỏ thì khung kế tiếp lấy texture, present và vòng chạy tiếp. Chỉ `configure` và lấy texture là giả.
    #[test]
    fn a_surface_too_large_from_the_start_reports_until_it_shrinks() {
        use crate::runtime::loop_state::{Commands, LoopState};
        let (mut configured, mut deferred, mut hard) = (None, None, 0);
        let mut acquired = 0;
        let resize = |configured: &mut _, deferred: &mut _, size: (u32, u32)| {
            if should_configure(*configured, size, false) {
                *configured = Some(size);
                let errors = ScopeErrors {
                    validation: (size.0 > 8192).then(|| "too large".into()),
                    ..ScopeErrors::default()
                };
                record_configure(configured, deferred, &errors);
            }
        };
        let mut frame = |size| {
            resize(&mut configured, &mut deferred, size);
            let outcome = match acquire_permit(None, configured, &mut deferred) {
                Err(outcome) => {
                    hard = next_hard_failures(hard, true);
                    outcome
                }
                Ok(AcquirePermit(())) => {
                    acquired += 1;
                    hard = next_hard_failures(hard, false);
                    let drawn = frame_after_draw(DrawReport::default());
                    let (outcome, remaining) = merge_deferred(deferred.take(), drawn);
                    deferred = remaining;
                    outcome
                }
            };
            (outcome, acquired, hard_failures_stalled(hard))
        };
        let mut state = LoopState::default();
        let continuous = Commands {
            mode: Some(crate::runtime::event::RedrawMode::Continuous),
            ..Commands::default()
        };
        assert!(state.apply(&continuous, true, false).request_redraw);
        for n in 1..=MAX_FRAME_RETRIES {
            let (outcome, acquired, stalled) = frame((9000, 600));
            assert!(
                matches!(&outcome, FrameOutcome::GpuError(Error::Device(m)) if m.contains("too large")),
                "{outcome:?}"
            );
            assert_eq!(acquired, 0, "lấy texture của bề mặt chưa cấu hình");
            state.set_surface_stalled(stalled);
            assert_eq!(
                state.wants_continuous_frame(true),
                n < MAX_FRAME_RETRIES,
                "khung lỗi thứ {n}"
            );
        }
        let (outcome, acquired, stalled) = frame((800, 600));
        assert_eq!(outcome, FrameOutcome::Success { presented: true });
        assert_eq!(acquired, 1);
        state.set_surface_stalled(stalled);
        assert!(state.wants_continuous_frame(true));
    }

    /// Cấu hình vừa hết bộ nhớ vừa có lỗi khác (validation, hoặc lỗi không vào scope nào mà `with_counted_scopes` đếm): khung
    /// kế tiếp báo hết bộ nhớ, nguyên nhân gốc, và bề mặt coi như chưa cấu hình.
    #[test]
    fn out_of_memory_while_configuring_beats_the_error_it_causes() {
        let (mut configured, mut deferred) = (Some((800, 600)), None);
        let errors = ScopeErrors {
            out_of_memory: true,
            validation: Some("1 uncaptured GPU error(s)".into()),
        };
        record_configure(&mut configured, &mut deferred, &errors);
        assert_eq!(configured, None);
        assert!(matches!(
            acquire_permit(None, configured, &mut deferred),
            Err(FrameOutcome::ResourceExhausted)
        ));
    }

    /// Lỗi không vào scope nào trong lúc cấu hình (ghi thẳng vào `health` như handler của wgpu) làm hỏng lần cấu hình đó, và
    /// khung kế tiếp báo nó. Lỗi cũ hơn không tính; lỗi scope vẫn giữ thông điệp của wgpu.
    #[test]
    fn an_uncaptured_error_while_configuring_fails_the_configuration() {
        let _gpu = crate::gpu::test_gpu();
        let Some((device, _queue)) = super::super::unpremultiply::software_device() else {
            return;
        };
        let health = Arc::new(GpuHealth::default());
        attach_health(&device, &health);
        health.record_uncaptured("older than the configuration");
        let size = Some((800, 600));
        let (mut configured, mut deferred) = (size, None);
        let ((), clean) = with_counted_scopes(&device, &health, || ());
        record_configure(&mut configured, &mut deferred, &clean);
        assert_eq!((configured, &deferred), (size, &None));

        let ((), errors) =
            with_counted_scopes(&device, &health, || health.record_uncaptured("internal"));
        record_configure(&mut configured, &mut deferred, &errors);
        assert_eq!(configured, None);
        assert!(matches!(
            acquire_permit(None, configured, &mut deferred),
            Err(FrameOutcome::GpuError(Error::Device(m))) if m.contains("1 uncaptured")
        ));

        let ((), both) = with_counted_scopes(&device, &health, || {
            health.record_uncaptured("internal");
            let _ = device.create_sampler(&wgpu::SamplerDescriptor {
                lod_min_clamp: -1.0,
                ..Default::default()
            });
        });
        let message = both.validation.expect("lỗi validation");
        assert!(!message.contains("uncaptured"), "{message}");
    }

    /// Web (E-W1): canvas không có định dạng sRGB, nên vẽ qua view sRGB của định dạng trình duyệt ưu tiên; định dạng không có
    /// bản sRGB (`Rgba16Float`) dùng thẳng, không cần view riêng.
    #[test]
    fn a_canvas_is_drawn_through_an_srgb_view() {
        use wgpu::TextureFormat::{
            Bgra8Unorm, Bgra8UnormSrgb, Rgba8Unorm, Rgba8UnormSrgb, Rgba16Float,
        };
        for (listed, canvas, view) in [
            (
                vec![Bgra8Unorm, Rgba8Unorm, Rgba16Float],
                Bgra8Unorm,
                Some(Bgra8UnormSrgb),
            ),
            (
                vec![Rgba8Unorm, Bgra8Unorm],
                Rgba8Unorm,
                Some(Rgba8UnormSrgb),
            ),
            (vec![Rgba16Float], Rgba16Float, None),
        ] {
            let draw = surface_format(&canvas_draw_formats(&listed)).expect("định dạng");
            assert_eq!(draw, view.unwrap_or(canvas));
            assert_eq!(canvas_config(draw), (canvas, view));
        }
    }

    /// Web (E-W1): mỗi lỗi mà device báo muộn làm hỏng đúng một khung, không lặp lại ở các khung sau.
    #[test]
    fn a_late_error_is_counted_once() {
        let health = GpuHealth::default();
        let mut seen = 0;
        assert_eq!(late_errors(&health, &mut seen), ScopeErrors::default());
        health.record_uncaptured("first");
        health.record_uncaptured("second");
        let errors = late_errors(&health, &mut seen);
        assert!(!errors.out_of_memory);
        assert!(errors.validation.is_some_and(|m| m.starts_with("2 GPU")));
        assert_eq!(late_errors(&health, &mut seen), ScopeErrors::default());
    }

    /// W-12: lỗi GPU của `present` thành kết quả của chính khung đó, không chỉ ra stderr. Lỗi của khung, có trước, vẫn là
    /// nguyên nhân được báo. Không có bề mặt thật: một lỗi validation thật của device đứng thay lỗi của `Queue::present`.
    #[test]
    fn a_present_error_is_reported_by_its_frame() {
        let _gpu = crate::gpu::test_gpu();
        let Some((device, _queue)) = super::super::unpremultiply::software_device() else {
            return;
        };
        let health = Arc::new(GpuHealth::default());
        attach_health(&device, &health);
        let broken = || {
            let _ = device.create_sampler(&wgpu::SamplerDescriptor {
                lod_min_clamp: -1.0,
                ..Default::default()
            });
        };
        let clean = ScopeErrors::default;
        assert_eq!(
            present_checked(&device, &health, clean(), || ()),
            (clean(), false)
        );
        let (errors, failed) = present_checked(&device, &health, clean(), broken);
        assert!(failed, "present lỗi mà không ai biết");
        assert_eq!(health.uncaptured_count(), 0, "lỗi phải nằm trong scope");
        let outcome = scope_failure(errors.out_of_memory, errors.validation.as_deref());
        assert!(
            matches!(&outcome, Some(FrameOutcome::GpuError(Error::Device(m))) if m.contains("validation")),
            "{outcome:?}"
        );
        // Lỗi không vào scope nào (`Internal` của wgpu) cũng tính.
        let (errors, failed) = present_checked(&device, &health, clean(), || {
            health.record_uncaptured("internal");
        });
        assert!(failed && errors.validation.is_some());

        let own = ScopeErrors {
            out_of_memory: false,
            validation: Some("own".into()),
        };
        let (errors, failed) = present_checked(&device, &health, own, broken);
        assert_eq!((errors.validation.as_deref(), failed), (Some("own"), true));
    }

    /// Điểm nối của W-12, kiểm bằng quét nguồn: `render` chỉ present qua `present_checked`, và một `present` lỗi làm khung là
    /// lỗi cứng, bề mặt được cấu hình lại ở khung sau.
    #[test]
    fn render_checks_the_present() {
        let code: String = super::super::non_test_lines(include_str!("surface.rs"))
            .iter()
            .flat_map(|line| {
                line.split("//")
                    .next()
                    .unwrap_or_default()
                    .split_whitespace()
            })
            .collect();
        assert_eq!(code.matches("queue.present(").count(), 1);
        let call = code
            .find("=present_checked(&device,&health,")
            .expect("lời gọi");
        let present = code.find("queue.present(").expect("present");
        let after = code.find("letframe_failed=scope_failed||present_failed;");
        assert!(call < present && Some(present) < after);
        assert!(code.contains("configured_after_scope(self.configured,frame_failed)"));
        assert!(code.contains("lethard=frame_failed||early_hard"));
    }

    /// W-9: bề mặt `Lost` được tạo lại từ cửa sổ rồi mới cấu hình, và bề mặt cũ được thả TRƯỚC lần cấu hình đó (một cửa sổ
    /// không nhận hai swapchain cùng lúc). Bề mặt giả ghi lại thứ tự việc làm.
    #[test]
    fn a_lost_surface_is_replaced_before_it_is_configured() {
        type Log = std::rc::Rc<std::cell::RefCell<Vec<String>>>;
        struct Fake(&'static str, Log);
        impl Drop for Fake {
            fn drop(&mut self) {
                self.1.borrow_mut().push(format!("thả {}", self.0));
            }
        }
        let run = |texture: wgpu::CurrentSurfaceTexture, created: bool| {
            let log = Log::default();
            let mut surface = Some(Fake("cũ", log.clone()));
            let result = recover_surface(
                recovery_after(&texture, 0),
                &mut surface,
                || {
                    log.borrow_mut().push("tạo".into());
                    let new = Fake("mới", log.clone());
                    if created {
                        Ok(new)
                    } else {
                        Err("no window".into())
                    }
                },
                |s| log.borrow_mut().push(format!("cấu hình {}", s.0)),
            );
            let steps = log.borrow().join(", ");
            (result, surface.as_ref().map(|s| s.0), steps)
        };
        use wgpu::CurrentSurfaceTexture::{Lost, Outdated, Timeout};
        assert_eq!(
            run(Lost, true),
            (Ok(()), Some("mới"), "tạo, thả cũ, cấu hình mới".into())
        );
        let (failed, kept, steps) = run(Lost, false);
        assert_eq!((failed, kept), (Err("no window".into()), Some("cũ")));
        assert!(!steps.contains("cấu hình"), "{steps}");
        assert_eq!(
            run(Outdated, true),
            (Ok(()), Some("cũ"), "cấu hình cũ".into())
        );
        assert_eq!(run(Timeout, true), (Ok(()), Some("cũ"), String::new()));
    }

    #[test]
    fn a_suspended_surface_is_dropped_and_forgets_its_configuration() {
        let alive = std::rc::Rc::new(());
        let (mut surface, mut configured) = (Some(alive.clone()), Some((800, 600)));
        release_surface(&mut surface, &mut configured);
        assert_eq!(std::rc::Rc::strong_count(&alive), 1, "bề mặt chưa bị thả");
        assert_eq!((surface, configured), (None, None));
    }

    /// Bề mặt cũ hỏng trước lúc treo không làm mất texture nếu bề mặt mới dùng được; không dùng được thì bộ vẽ phải được thay.
    #[test]
    fn a_resumed_surface_is_created_only_when_it_is_missing_and_usable() {
        let run = |old: Option<u8>, was_broken: bool, lost: bool, new: Result<u8, String>| {
            let (mut surface, mut created) = (old, false);
            let mut broken = was_broken.then(|| "old".to_owned());
            let failed = restore_surface(&mut surface, &mut broken, lost, || {
                created = true;
                new
            });
            (surface, created, broken, failed)
        };
        let old = || Some("old".to_owned());
        assert_eq!(run(None, false, false, Ok(2)), (Some(2), true, None, None));
        assert_eq!(run(None, true, false, Ok(2)), (Some(2), true, None, None));
        // Bề mặt không được thả (iOS): nó vẫn hỏng.
        assert_eq!(
            run(Some(1), true, false, Ok(2)),
            (Some(1), false, old(), None)
        );
        assert_eq!(run(None, false, true, Ok(2)), (None, false, None, None));
        let (surface, created, broken, failed) = run(None, false, false, Err("no window".into()));
        assert_eq!((surface, created), (None, true));
        assert!(failed.as_ref().is_some_and(|e| e.contains("no window")));
        assert_eq!(broken, failed);
    }

    /// Điểm nối của W-9, kiểm bằng quét nguồn: `prepare_and_draw` phục hồi qua `recover_surface` với chính hàm đã tạo bề mặt
    /// lúc mở cửa sổ.
    #[test]
    fn a_lost_surface_is_recreated_from_the_window() {
        let code: String = super::super::non_test_lines(include_str!("surface.rs"))
            .iter()
            .flat_map(|line| {
                line.split("//")
                    .next()
                    .unwrap_or_default()
                    .split_whitespace()
            })
            .collect();
        assert_eq!(code.matches(".create_surface(").count(), 1);
        assert!(code.contains("let(create,adapter,config)=(&self.create_surface,"));
        assert!(code.contains("recover_surface(recovery,&mutself.surface,create,"));
    }

    /// Điểm nối của vòng đời di động, kiểm bằng quét nguồn vì không có vòng lặp thật: callback của winit đi thẳng vào
    /// `platform/suspend.rs`, nơi thứ tự các bước được test, và Android thả bề mặt.
    #[test]
    fn the_window_loop_suspends_and_resumes_through_the_tested_steps() {
        let code: String = super::super::non_test_lines(include_str!("../platform/mod.rs"))
            .iter()
            .flat_map(|line| {
                line.split("//")
                    .next()
                    .unwrap_or_default()
                    .split_whitespace()
            })
            .collect();
        for wired in [
            "fnsuspended(&mutself,event_loop:&ActiveEventLoop){suspend::suspend(&mutself.host(event_loop),SUSPEND_DROPS_SURFACE);}",
            "fnresumed(&mutself,event_loop:&ActiveEventLoop){ifself.state.is_some(){suspend::resume(&mutself.host(event_loop));return;}",
        ] {
            assert_eq!(code.matches(wired).count(), 1, "{wired}");
        }
    }

    /// Điểm nối của W-5, kiểm bằng quét nguồn vì không có cửa sổ thật: `render` cấu hình rồi mới xin giấy phép, và
    /// `prepare_and_draw` là nơi DUY NHẤT lấy texture (kiểu `AcquirePermit` ép phần còn lại). Cấu hình và khung đều đếm lỗi
    /// không vào scope: scope chỉ được mở trong `with_counted_scopes` và `build_checked_async`.
    #[test]
    fn render_checks_the_surface_before_acquiring() {
        let code = super::super::non_test_lines(include_str!("surface.rs"))
            .iter()
            .map(|line| line.split("//").next().unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(code.matches(".get_current_texture()").count(), 1);
        assert_eq!(code.matches("with_frame_scopes(").count(), 1);
        assert_eq!(code.matches("frame_scopes_async(").count(), 1);
        assert_eq!(code.matches("Ok(AcquirePermit(()))").count(), 1);
        let after = |from: usize, what: &str| {
            let at = code[from..].find(what);
            from + at.unwrap_or_else(|| panic!("thiếu `{what}` sau vị trí {from}"))
        };
        let render = after(0, "fn render(");
        let resize = after(render, "self.resize(physical.0, physical.1);");
        let permit = after(resize, "acquire_permit(");
        let body = after(permit, "fn prepare_and_draw(");
        let budget = after(body, "acquire_within_budget(");
        after(budget, ".get_current_texture()");
    }

    /// W-6: mọi loại lỗi GPU lúc tạo bộ vẽ thành `Err`, trên device thật: validation (scope), lỗi không vào scope nào
    /// (`Internal`, ghi thẳng vào `health` như handler của wgpu), mất device (callback). Lỗi cũ hơn `build` không tính.
    #[test]
    fn gpu_errors_while_building_are_returned() {
        let _gpu = crate::gpu::test_gpu();
        let Some((device, _queue)) = super::super::unpremultiply::software_device() else {
            return;
        };
        let health = Arc::new(GpuHealth::default());
        attach_health(&device, &health);
        health.record_uncaptured("older than the build");
        assert_eq!(build_checked(&device, &health, || Ok(7)), Ok(7));
        let own = Error::Surface("own".into());
        assert_eq!(
            build_checked(&device, &health, || Err::<(), _>(own.clone())),
            Err(own)
        );
        let device_error = |built: Result<(), Error>, what: &str| {
            assert!(
                matches!(&built, Err(Error::Device(m)) if m.contains(what)),
                "kỳ vọng Error::Device nêu {what:?}, được {built:?}"
            );
        };
        let invalid = build_checked(&device, &health, || {
            let _ = device.create_sampler(&wgpu::SamplerDescriptor {
                lod_min_clamp: -1.0,
                ..Default::default()
            });
            Ok(())
        });
        device_error(invalid, "validation");
        let internal = build_checked(&device, &health, || {
            health.record_uncaptured("internal");
            Ok(())
        });
        device_error(internal, "1 uncaptured");
        let lost = build_checked(&device, &health, || {
            crate::gpu::frame_fault::lose(&device, &health);
            Ok(())
        });
        assert!(
            matches!(&lost, Err(Error::DeviceLost(m)) if m.contains("Destroyed")),
            "{lost:?}"
        );
    }

    /// Hết bộ nhớ là nguyên nhân gốc: thắng mất device và validation mà nó kéo theo.
    #[test]
    fn out_of_memory_while_building_is_a_budget_error() {
        let errors = ScopeErrors {
            out_of_memory: true,
            validation: Some("bad texture".into()),
        };
        assert!(matches!(
            build_error(&errors, 1, Some("lost")),
            Some(Error::Budget(_))
        ));
    }

    /// QA #866: hai resize liên tiếp (lỗi rồi sạch) không được ghi đè lỗi đầu bằng `None`.
    #[test]
    fn a_later_clean_resize_does_not_erase_an_earlier_failure() {
        let failure = Some(FrameOutcome::ResourceExhausted);
        assert_eq!(keep_first_failure(failure.clone(), None), failure);
        assert_eq!(keep_first_failure(None, failure.clone()), failure);
        assert_eq!(keep_first_failure(None, None), None);
        let first = Some(FrameOutcome::ResourceExhausted);
        let second = Some(FrameOutcome::GpuError(Error::Device("x".into())));
        assert_eq!(keep_first_failure(first.clone(), second), first);
    }

    /// P1-b: lỗi lúc cấu hình lại bề mặt ngoài khung (resize) không bị mất: báo ở khung thành công kế tiếp.
    #[test]
    fn resize_scope_error_is_reported_by_the_next_frame() {
        let ok = FrameOutcome::Success { presented: true };
        assert_eq!(
            merge_deferred(Some(FrameOutcome::ResourceExhausted), ok.clone()),
            (FrameOutcome::ResourceExhausted, None)
        );
        assert_eq!(merge_deferred(None, ok.clone()), (ok, None));
        assert_eq!(
            scope_failure(true, None),
            Some(FrameOutcome::ResourceExhausted)
        );
        assert!(matches!(
            scope_failure(false, Some("bad")),
            Some(FrameOutcome::GpuError(_))
        ));
        assert_eq!(scope_failure(false, None), None);
    }
}
