//! Ngữ cảnh GPU: thiết bị, hàng đợi, pipeline hình và trạng thái riêng của một bộ vẽ (atlas chữ, pool
//! target, kế toán ngân sách, chẩn đoán). Việc vẽ nằm ở `draw.rs`, bề mặt cửa sổ ở `surface.rs`.

use std::sync::Arc;
use std::sync::atomic::Ordering;

#[cfg(test)]
use crate::damage::Damage;
use crate::damage::DamageTracker;
use crate::error::Error;
use crate::graphics::image::DecodedImage;
use crate::graphics::msaa::Msaa;
use crate::graphics::texture::{ResourceDamage, StatusChange, TextureHandle, TextureInfo};
use crate::memory::{CacheError, MemoryLedger};
use crate::profile::{FrameWork, ProfileLevel, SceneTargetState, add_ns};
use crate::resource::{
    Accounting, Demand, Diagnostics, GpuHealth, Handover, ResourceBudget, ResourceStats,
};
use crate::time::Instant;

use super::admit::{Admit, Item};
use super::clip::pipelines::ClipPipelines;
use super::effect_draw::EffectState;
use super::frame_timer::{FrameTimer, GroupTimes, TimerMark};
use super::image::ImageState;
use super::paint::{PaintFallback, PaintState};
use super::path::{FRAME_TESSELLATION_UNITS, PathState};
use super::pipeline::{PerSamples, create_rect_pipeline};
use super::plan::{PassGroup, PlanPhase, PlanStep};
use super::retained::{Retained, SceneHold, ScenePool};
use super::samples::{AttachmentRetry, requested_samples};
use super::shadow::ShadowState;
use super::targets::book::{FramePins, pinned_over_quota};
#[cfg(test)]
use super::targets::book::{PoolSlot, TargetDesc};
use super::targets::{GpuDoneHook, TargetPool, output_format};
use super::text_render::TextRenderer;
use super::textures::TextureStore;

mod replay;
pub(super) use replay::ReplayMark;

/// Encoder của khung đang mở (WP-RT1 3.4): `Gpu::draw_frame` ghi mọi pass vào đây; người gọi thêm việc của khung
/// (chép ảnh về, pass chia alpha) qua [`Gpu::encode_in_frame`], rồi [`Gpu::submit_frame`] gửi MỘT lần, hoặc
/// [`Gpu::discard_frame`] bỏ (vẽ lại vì atlas đầy).
pub(super) struct FrameEncoder {
    pub(super) encoder: wgpu::CommandEncoder,
    /// Vị trí của vòng timestamp lúc lần vẽ bắt đầu (để `discard_frame` quay về, T-2).
    pub(super) timer: Option<TimerMark>,
}

/// Phần GPU không gắn với một bộ vẽ cụ thể: thiết bị, hàng đợi và pipeline hình. Tách riêng để một
/// thiết bị có thể phục vụ nhiều bộ vẽ về sau (xem E4_RESOURCE.md 3.5); hiện mỗi `Gpu` vẫn có một bản.
pub(crate) struct GpuCore {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    /// Pipeline hình màu đặc theo số mẫu (WP-MSAA 3.8): biến thể 1 mẫu tạo cùng bộ vẽ.
    pub(super) rect_pipelines: PerSamples<wgpu::RenderPipeline>,
    /// Như `rect_pipelines`, có thêm nhánh hình mỏng (`BatchKind::ThinRect`): tạo lười, ở lớp đầu tiên có lượt đó.
    pub(super) thin_rect_pipelines: PerSamples<wgpu::RenderPipeline>,
}

/// Một bộ vẽ: `GpuCore` cộng trạng thái RIÊNG của nó (atlas chữ, pool viewport, kế toán ngân sách).
/// Dùng chung cho bề mặt cửa sổ và vẽ offscreen.
pub(crate) struct Gpu {
    pub(crate) core: GpuCore,
    pub(super) text: TextRenderer,
    /// Pool target (WP-RT1 3.2): texture viewport, đặt trước ở `macon.viewport_pool`.
    pub(super) targets: TargetPool,
    /// Ô của pool bị pin trong khung đang vẽ (ADR 0015 QĐ-14): mọi ô cấp từ `draw_frame` tới
    /// `TargetPool::end_frame`. Rỗng ngoài khung.
    pub(super) frame_pins: FramePins,
    /// Encoder của khung đã vẽ mà chưa submit hay bỏ (`draw_frame` tới `submit_frame`/`discard_frame`). `None`
    /// ngoài khung (E-1).
    pub(super) frame: Option<FrameEncoder>,
    /// Trạng thái lần vẽ theo bảng 4.3 (E-1): `Building` từ đầu `draw_frame`, `Retired` sau `end_frame`. Bước bị
    /// cấm là lỗi lập trình (`debug_assert`); bản phát hành giữ trạng thái và chạy tiếp.
    pub(super) phase: PlanPhase,
    /// Gradient (WP-GRAD): hỗ trợ của device, pipeline tạo lười, stop của khung, bộ đếm lùi.
    pub(super) paint: PaintState,
    /// Bóng giải tích (WP-SHADOW): pipeline tạo lười, số bóng bỏ vì ngân sách.
    pub(super) shadow: ShadowState,
    /// Pipeline của pass hiệu ứng (`gpu/effect_draw.rs`), tạo lười.
    pub(super) effects: EffectState,
    /// Ảnh (WP-IMG): pipeline và sampler tạo lười.
    pub(super) image: ImageState,
    /// Pipeline có clip bo góc.
    pub(crate) clip: ClipPipelines,
    /// Path (WP-PATH): cache lưới, công tối đa mỗi khung, van redraw tự xin.
    pub(super) path: PathState,
    /// Texture của ứng dụng (ADR 0013): byte trong sổ của kho, cộng vào `gpu_bytes_held`.
    pub(crate) textures: TextureStore,
    /// Nhóm tứ giác của ứng dụng (ADR 0023).
    pub(crate) quads: super::quads::QuadState,
    /// Kho lưới 3D của ứng dụng: byte vào `fixed_bytes`.
    pub(super) meshes: super::meshes::MeshStore,
    /// Timer GPU đồng bộ cũ (chỉ benchmark offscreen, `OffscreenRenderer::set_gpu_timing`); chỉ
    /// `OffscreenRenderer` tạo nó. Cửa sổ luôn `None`: đường cửa sổ không bao giờ chặn chờ GPU (QĐ-15).
    pub(crate) timer: Option<super::timer::GpuTimer>,
    pub(crate) acct: Accounting,
    /// Số liệu của các bộ vẽ mà bộ vẽ này thay (`take_over`); `stats` nối tiếp chúng. Mặc định khi không thay ai.
    earlier: ResourceStats,
    /// Vòng timestamp không chặn của profiler; tạo lười ở lần thử đầu có `GpuTimings`.
    frame_timer: Option<FrameTimer>,
    /// Thời gian theo nhóm pass của mẫu GPU mới nhất mà vòng profiler thu (`attempt_id` của mẫu, nhóm); WP-RT1
    /// 3.7, nội bộ (Q-3).
    // Người nhận: WP-BLUR (thời gian theo nhóm công khai); hôm nay chỉ test đọc.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) gpu_groups: Option<(u64, GroupTimes)>,
    /// Mức đo của lần thử đang chạy.
    pub(super) attempt_level: ProfileLevel,
    /// Bộ đếm và thời gian của lần thử đang chạy.
    pub(super) work: FrameWork,
    /// `buffers_created`, byte atlas đã ghi và `Diagnostics::effects_skipped` lúc lần thử bắt đầu.
    buffers_mark: u64,
    /// `TargetPool::created` lúc lần thử bắt đầu (`FrameStats::targets_created` là hiệu).
    targets_mark: u64,
    atlas_mark: u64,
    effects_mark: u64,
    /// Mức MSAA của cấu hình: quyết số mẫu mà từng pass vẽ xin (`samples::requested_samples`). Khung vẽ nhiều mẫu ở các
    /// pass xin nhiều mẫu khi đủ chỗ cho mọi attachment của chúng (`Gpu::msaa_attachments`). Đặt bằng `Gpu::set_msaa`.
    pub(super) msaa: Msaa,
    /// Pass vẽ nào của khung đang encode xin nhiều mẫu, theo chỉ số lớp (các viewport theo thứ tự dựng, rồi lớp chính):
    /// `Gpu::msaa_attachments` đặt, `Gpu::frame_plan` chỉ gắn attachment cho các pass này.
    pub(super) msaa_layers: Vec<bool>,
    /// Chờ sau khi cấp attachment nhiều mẫu lỗi (WP-MSAA b4).
    pub(super) attachment_retry: AttachmentRetry,
    /// Bản ghi damage của lớp chính (ADR 0017 QĐ-8): khung trước và khung đang dựng.
    pub(super) damage: DamageTracker,
    /// Render target bền vững `R` (ADR 0017 QĐ-9, E-D3). Chỉ bộ vẽ offscreen bật; byte của nó nằm trong
    /// `gpu_bytes_held` nhưng KHÔNG trong phần giữ dùng để dựng instance (`R` bị bỏ trước primitive).
    pub(crate) retained: Retained,
    /// Đường P của `R` (E-D3b): pipeline xoá vùng, tạo lười.
    pub(super) partial: super::partial::ClearState,
    /// Blit `R` lên đích không nhận bản chép.
    pub(super) scene_output: super::scene_output::SceneOutput,
    /// Damage của lần vẽ gần nhất có ghi damage (mức đo khác `Off`): chỉ test đọc các hình chữ nhật ở
    /// đây (`FrameStats` chỉ có tổng).
    #[cfg(test)]
    pub(crate) last_damage: Damage,
    /// Số mẫu của từng pass vẽ đã encode ở lần vẽ gần nhất, theo thứ tự (chỉ test, WP-MSAA I-8).
    #[cfg(test)]
    pub(crate) drawn_samples: Vec<u32>,
    /// Đích thật của từng pass vẽ đã encode, theo TỪNG LẦN VẼ của lần thử gần nhất (chỉ test, WP-MSAA b3): phần tử
    /// thứ hai là lần vẽ lại vì atlas đầy; lần vẽ bị bỏ vẫn còn ở đây. `begin_attempt` xoá.
    #[cfg(test)]
    pub(crate) attempt_draws: Vec<Vec<super::draw::DrawnPass>>,
    /// Lỗi tiêm vào kế hoạch của lần vẽ kế tiếp (chỉ test; `draw_frame` lấy ra, dùng một lần).
    #[cfg(test)]
    pub(crate) plan_fault: Option<super::draw::PlanFault>,
    /// Số lần kế hoạch bị `validate` từ chối và khung đi đường lùi (chỉ test, Q-6: không công khai).
    #[cfg(test)]
    pub(crate) plan_fallbacks: u64,
    /// Trần số target tạm của mỗi kế hoạch khung (chỉ test, `FramePlan::limited`); `None`: `MAX_TRANSIENTS`.
    #[cfg(test)]
    pub(crate) target_ids: Option<usize>,
    /// Chỗ cắt pass của lớp chính ở đường F (chỉ test, tới khi bb5 cắt tại tấm): lượt vẽ và hộp của `R` được chép. Bản chép có
    /// thêm `COPY_SRC` để đọc ngược.
    #[cfg(test)]
    pub(crate) test_cuts: Vec<(u32, super::clip::PixelRect)>,
    /// Mọi pass không bị cắt chỉ vẽ chừng này lượt vẽ đầu của lớp (`None`: vẽ hết).
    #[cfg(test)]
    pub(crate) test_stop: Option<u32>,
    /// Năng lực đường P, C mà bộ chọn nhận (chỉ test: tắt P, C để ép F).
    #[cfg(test)]
    pub(crate) path_caps: super::retained::policy::PathCaps,
    /// Việc GPU của lớp chính ở lần vẽ gần nhất (chỉ test): vẽ cả list, và thật sự vẽ theo đường đã đi.
    /// Chỉ đếm khi test đặt `Some` trước: phép đếm duyệt mọi instance, và bản test cũng là bản dùng để đo thời gian khung.
    #[cfg(test)]
    pub(crate) draw_cost: Option<[super::partial::Cost; 2]>,
    /// Số khung mà `R` bị pin tới `end_frame` (chỉ test, C-18).
    #[cfg(test)]
    pub(crate) scene_pinned_frames: u64,
    /// Móc giữa khung (chỉ test, D-1, T-pin): chạy một lần ở lần vẽ kế tiếp, sau khi chọn đường và pin, trước
    /// encode (vd. hạ hạn mức của sổ cái giữa khung).
    #[cfg(test)]
    pub(crate) mid_frame: Option<Box<dyn FnOnce() + Send + Sync>>,
    /// Số lần `Gpu::frame_plan` chép cờ lớp (`msaa_layers`) để gắn attachment (chỉ test, review pathb5-r1: không chép khi
    /// khung không có attachment).
    #[cfg(test)]
    pub(crate) layer_flag_copies: u64,
    /// Số lần `begin_attempt` gọi `FrameTimer::new` (chỉ test, fix128: trên device đã mất `render` không được tạo timer
    /// GPU). Đếm lần GỌI, kể cả khi device không có `TIMESTAMP_QUERY` (`new` trả `None`). Cộng dồn.
    #[cfg(test)]
    pub(crate) frame_timer_inits: u64,
    /// Lỗi tiêm vào lần cấp attachment nhiều mẫu kế tiếp (chỉ test, review pathb5-r2): attachment thứ `n` (trong nhóm mô tả
    /// của khung, tăng dần theo cỡ) bị từ chối như `TooLarge`; dùng một lần.
    #[cfg(test)]
    pub(crate) attachment_fault: Option<usize>,
    /// Bộ đếm lớp của lần vẽ gần nhất (WP-LAYER 3.13; đặt lại ở đầu mỗi lần vẽ, như `FrameWork::shadows`) và số lớp
    /// lùi vì ngân sách cộng dồn (góp vào [`Gpu::drop_mark`], 3.14).
    pub(crate) layer_counts: super::draw::LayerCounters,
    /// `Vec` instance của lớp chính, dùng lại giữa các khung (N-1).
    pub(super) build_spare: super::batch::BuildSpare,
    /// Kế hoạch đã encode ở lần vẽ gần nhất.
    #[cfg(test)]
    pub(crate) last_plan: Option<super::plan::FramePlan>,
    /// Pass 3D (ADR 0020); pipeline tạo ở ô 3D đầu tiên.
    pub(super) scene3d: super::scene3d::ScenePass,
    /// Bộ đếm ô 3D của lần vẽ gần nhất.
    pub(crate) scene_counts: super::draw::SceneCounters,
    /// Trần buffer bản ghi của ô 3D thay cho `max_buffer_size` của device, để test nhánh quá nhiều vật.
    #[cfg(test)]
    pub(crate) scene_record_limit: Option<u64>,
}

impl Gpu {
    /// Bộ vẽ với tình trạng device riêng: chỉ gắn callback mất device (đường offscreen và test; cửa
    /// sổ dùng [`Gpu::with_health`] với tình trạng nó đã gắn đủ callback). Lỗi như [`Gpu::with_health`].
    pub(crate) fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<Self, Error> {
        let health = Arc::new(GpuHealth::default());
        let lost = Arc::clone(&health);
        device.set_device_lost_callback(move |reason, message| {
            lost.record_lost(&format!("{reason:?}: {message}"));
        });
        Self::with_health(device, queue, format, health)
    }

    /// Bộ vẽ mà kho texture theo dõi `health` (người gọi đã gắn callback mất device vào nó). Định dạng đích
    /// không có số byte mỗi pixel ⇒ `Error::Surface` (`targets::output_format`), TRƯỚC khi tạo texture nào
    /// (WP-MSAA 7.1: sổ không đếm đích bằng một số byte đoán).
    pub(crate) fn with_health(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        health: Arc<GpuHealth>,
    ) -> Result<Self, Error> {
        let output = output_format(format)?;
        let mut rect_pipelines = PerSamples::default();
        rect_pipelines.ensure(1, |samples| {
            create_rect_pipeline(&device, format, samples, false, None)
        });
        let text = TextRenderer::new(&device, format);
        let targets = TargetPool::new(&device, format, output, Arc::clone(&health));
        let paint = PaintState::new(&device, format);
        let meshes = super::meshes::MeshStore::new(&device, Arc::clone(&health));
        let quads = super::quads::QuadState::new(&device, format, Arc::clone(&health));
        let textures = TextureStore::new(
            &device,
            super::target::scene_texture_limit(&device.limits()),
            health,
        );
        Ok(Self {
            core: GpuCore {
                device,
                queue,
                rect_pipelines,
                thin_rect_pipelines: PerSamples::default(),
            },
            text,
            targets,
            frame_pins: FramePins::EMPTY,
            frame: None,
            phase: PlanPhase::Retired,
            paint,
            shadow: ShadowState::new(format),
            effects: EffectState::new(format),
            image: ImageState::new(format),
            clip: ClipPipelines::new(format),
            path: PathState::new(Some(FRAME_TESSELLATION_UNITS)),
            textures,
            quads,
            meshes,
            timer: None,
            acct: Accounting::default(),
            earlier: ResourceStats::default(),
            frame_timer: None,
            gpu_groups: None,
            attempt_level: ProfileLevel::default(),
            work: FrameWork::default(),
            buffers_mark: 0,
            targets_mark: 0,
            atlas_mark: 0,
            effects_mark: 0,
            msaa: Msaa::Off,
            msaa_layers: Vec::new(),
            attachment_retry: AttachmentRetry::default(),
            damage: DamageTracker::default(),
            retained: Retained::new(output),
            partial: super::partial::ClearState::new(format),
            scene_output: super::scene_output::SceneOutput::new(format),
            #[cfg(test)]
            last_damage: Damage::default(),
            #[cfg(test)]
            drawn_samples: Vec::new(),
            #[cfg(test)]
            attempt_draws: Vec::new(),
            #[cfg(test)]
            plan_fault: None,
            #[cfg(test)]
            plan_fallbacks: 0,
            #[cfg(test)]
            target_ids: None,
            #[cfg(test)]
            test_cuts: Vec::new(),
            #[cfg(test)]
            test_stop: None,
            #[cfg(test)]
            path_caps: super::retained::policy::PathCaps::ALL,
            #[cfg(test)]
            draw_cost: None,
            #[cfg(test)]
            scene_pinned_frames: 0,
            #[cfg(test)]
            mid_frame: None,
            #[cfg(test)]
            layer_flag_copies: 0,
            #[cfg(test)]
            frame_timer_inits: 0,
            #[cfg(test)]
            attachment_fault: None,
            layer_counts: super::draw::LayerCounters::default(),
            build_spare: super::batch::BuildSpare::default(),
            #[cfg(test)]
            last_plan: None,
            scene3d: super::scene3d::ScenePass::new(format),
            scene_counts: super::draw::SceneCounters::default(),
            #[cfg(test)]
            scene_record_limit: None,
        })
    }

    /// Tạo timer GPU đồng bộ cũ (`OffscreenRenderer::set_gpu_timing`); chỉ `OffscreenRenderer` gọi. Không
    /// có tác dụng nếu device không có `TIMESTAMP_QUERY`.
    pub(crate) fn create_benchmark_timer(&mut self) {
        self.timer = super::timer::GpuTimer::new(&self.core.device, &self.core.queue);
    }

    /// Bắt đầu lần thử `attempt` ở mức `level`: đặt lại bộ đếm; với `GpuTimings` (và device có
    /// `TIMESTAMP_QUERY`, timer đồng bộ cũ không bật) nhận một bộ của vòng timestamp.
    pub(crate) fn begin_attempt(&mut self, attempt: u64, level: ProfileLevel) {
        self.attempt_level = level;
        self.work = FrameWork::default();
        // Lần thử trả sớm, chưa vẽ gì, không được cộng lại bộ đếm của lần vẽ trước.
        self.scene_counts = super::draw::SceneCounters::default();
        self.attachment_retry.begin_attempt();
        #[cfg(test)]
        self.attempt_draws.clear();
        self.buffers_mark = self.acct.buffers_created.load(Ordering::Relaxed);
        self.targets_mark = self.targets.created();
        self.atlas_mark = self.text.uploaded_bytes();
        self.effects_mark = self.acct.diagnostics.effects_skipped;
        if level.gpu_times() && !self.legacy_timer() {
            if self.frame_timer.is_none() {
                #[cfg(test)]
                {
                    self.frame_timer_inits += 1;
                }
                self.frame_timer = FrameTimer::new(&self.core.device, &self.core.queue);
            }
            if let Some(timer) = &mut self.frame_timer {
                timer.begin(attempt);
            }
        }
    }

    /// Có đo thời gian CPU ở lần thử này không.
    pub(super) fn times(&self) -> bool {
        self.attempt_level.times()
    }

    /// Timer đồng bộ cũ có đang bật không (benchmark offscreen). Khi bật, nó đo mọi pass và vòng của profiler
    /// không chạy (quy tắc loại trừ giữ nguyên ở WP-RT1, 7.2 T-timer).
    pub(super) fn legacy_timer(&self) -> bool {
        self.timer.as_ref().is_some_and(|t| t.enabled)
    }

    /// Chỗ ghi timestamp cho render pass kế tiếp, thuộc nhóm `group`: cặp của timer đồng bộ cũ nếu bật (timer cũ
    /// không chia nhóm), không thì chỗ của vòng profiler; `None` nếu không đo (pass vượt trần hay vòng bận được
    /// đếm là không đo ở vòng profiler).
    pub(super) fn next_timed_pass(&mut self, group: PassGroup) -> Option<u32> {
        if let Some(timer) = self.timer.as_mut().filter(|t| t.enabled) {
            return timer.next_pass();
        }
        if !self.attempt_level.gpu_times() {
            return None;
        }
        self.frame_timer
            .as_mut()
            .and_then(|timer| timer.next_pass(group))
    }

    /// Mô tả ghi timestamp cho render pass nhận chỗ `pass` (từ [`Gpu::next_timed_pass`]).
    pub(super) fn pass_timestamps(
        &self,
        pass: Option<u32>,
    ) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let pass = pass?;
        match self.timer.as_ref().filter(|t| t.enabled) {
            Some(timer) => timer.writes(pass),
            None => self.frame_timer.as_ref().and_then(|t| t.writes(pass)),
        }
    }

    /// Bắt đầu lần vẽ (`draw_frame`): lần vẽ trước phải đã `Retired` (E-1).
    pub(super) fn begin_plan(&mut self) {
        debug_assert_eq!(
            self.phase,
            PlanPhase::Retired,
            "lần vẽ trước chưa submit hay bỏ (E-1)"
        );
        self.phase = PlanPhase::Building;
    }

    /// Chuyển trạng thái lần vẽ theo bảng 4.3; bước bị cấm: `debug_assert`, trạng thái giữ nguyên.
    pub(super) fn advance(&mut self, step: PlanStep) {
        match self.phase.step(step) {
            Ok(next) => self.phase = next,
            Err(forbidden) => debug_assert!(
                false,
                "bước {:?} bị cấm ở trạng thái {:?} (bảng 4.3)",
                forbidden.step, forbidden.phase
            ),
        }
    }

    /// Mở encoder của khung (`draw_frame`, trước pass đầu): ghi vị trí của vòng timestamp; timer cũ bật thì
    /// query set của nó đủ cho `passes` pass của kế hoạch TRƯỚC khi pass đầu ghi (RA-12).
    pub(super) fn open_frame(&mut self, passes: u32) -> wgpu::CommandEncoder {
        debug_assert!(self.frame.is_none(), "khung trước chưa submit hay bỏ (E-1)");
        self.advance(PlanStep::Encode);
        if let Some(timer) = self.timer.as_mut().filter(|t| t.enabled) {
            timer.reserve(&self.core.device, passes);
        }
        self.core
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            })
    }

    /// Giữ encoder đã ghi mọi pass của khung tới `submit_frame`/`discard_frame`. `timer`: vị trí của vòng
    /// timestamp lấy trước pass đầu.
    pub(super) fn hold_frame(&mut self, encoder: wgpu::CommandEncoder, timer: Option<TimerMark>) {
        debug_assert!(self.frame.is_none(), "hai khung mở cùng lúc (E-1)");
        self.frame = Some(FrameEncoder { encoder, timer });
    }

    /// Vị trí hiện tại của vòng timestamp (trước pass đầu của lần vẽ).
    pub(super) fn timer_mark(&self) -> Option<TimerMark> {
        self.frame_timer.as_ref().map(FrameTimer::mark)
    }

    /// Ghi thêm việc của khung vào encoder của khung đang mở (chép ảnh về của offscreen, pass chia alpha của
    /// cửa sổ `PostMultiplied`). Không có khung mở: không làm gì (`debug_assert`).
    pub(crate) fn encode_in_frame(&mut self, f: impl FnOnce(&Self, &mut wgpu::CommandEncoder)) {
        let Some(mut frame) = self.frame.take() else {
            debug_assert!(false, "không có khung mở");
            return;
        };
        f(self, &mut frame.encoder);
        self.frame = Some(frame);
    }

    /// Chỗ DUY NHẤT gửi lệnh của khung lên queue (WP-RT1 3.4, bất biến S-1): mọi pass của khung (`draw.rs`),
    /// chép `R`, pass chia alpha (`unpremultiply.rs`), chép ảnh về (`offscreen.rs`), rồi ở đây resolve timestamp
    /// của vòng profiler và của timer cũ, đều trong MỘT encoder và MỘT `queue.submit`, đếm
    /// `FrameWork::submits`. Sau submit: `map_async` của vòng profiler (không chờ), rồi `TargetPool::end_frame`
    /// nhả pin của khung (E-1). `now`: nguồn thời gian của host cho pool (3.2). Ngoài lệnh của khung chỉ còn
    /// `queue.submit([])` của thang thu hồi texture (`textures.rs`, `wait_idle`) và của khung bị từ chối trước khi mở
    /// (`submit_release`, issue #276), không đếm (RA-17). Test
    /// `queue_submit_lives_only_in_submit_frame_and_wait_idle` quét nguồn giữ điều này.
    pub(crate) fn submit_frame(&mut self, now: &dyn Fn() -> Instant) {
        let Some(FrameEncoder { mut encoder, .. }) = self.frame.take() else {
            debug_assert!(false, "submit_frame không có khung mở");
            return;
        };
        let resolved = self
            .frame_timer
            .as_mut()
            .and_then(FrameTimer::finish_recording);
        if let (Some(resolved), Some(timer)) = (&resolved, &self.frame_timer) {
            timer.encode_resolve(resolved, &mut encoder);
        }
        if let Some(timer) = &mut self.timer {
            timer.resolve(&mut encoder);
        }
        #[cfg(test)]
        super::frame_fault::submit(&self.core.device, &mut encoder);
        self.work.submits = self.work.submits.saturating_add(1);
        self.core.queue.submit([encoder.finish()]);
        self.textures.note_submit(&self.core.queue);
        self.quads.note_submit(&self.core.queue);
        self.meshes.note_submit(&self.core.queue);
        self.targets.note_submit(&self.frame_pins);
        self.advance(PlanStep::Submit);
        self.path.submitted();
        if let (Some(resolved), Some(timer)) = (resolved, &mut self.frame_timer) {
            timer.after_submit(resolved);
        }
        self.end_targets(now);
        self.targets.watch(&self.core.queue);
    }

    /// Bỏ khung đang mở mà không submit (vẽ lại vì atlas đầy, 3.4): encoder bị huỷ, vòng timestamp quay về vị
    /// trí trước lần vẽ, timer cũ trả cặp đã cấp (T-2), rồi `TargetPool::end_frame` nhả pin như thường.
    pub(crate) fn discard_frame(&mut self, now: &dyn Fn() -> Instant) {
        let Some(FrameEncoder { encoder, timer }) = self.frame.take() else {
            debug_assert!(false, "discard_frame không có khung mở");
            return;
        };
        drop(encoder);
        self.advance(PlanStep::Discard);
        self.path.discarded();
        if let (Some(mark), Some(frame_timer)) = (timer, &mut self.frame_timer) {
            frame_timer.rewind(mark);
        }
        if let Some(legacy) = &mut self.timer {
            legacy.rewind();
        }
        self.end_targets(now);
    }

    /// Sau `submit_frame`/`discard_frame` (E-1): kế hoạch không còn tham chiếu ô nào; nhả pin của khung. Nợ hạn
    /// mức của ô bị pin (3.8, QĐ-14) đo TRƯỚC khi nhả pin: nợ pool (bước 0 của `end_frame`) cộng phần vượt
    /// hạn mức của `R` nếu `R` bị pin; ghi `FrameWork::pinned_over_quota_bytes` (lớn nhất qua các lần vẽ của
    /// lần thử). Pool trả nợ trong `end_frame`; `R` trả ở [`Gpu::finish_scene`].
    fn end_targets(&mut self, now: &dyn Fn() -> Instant) {
        let pins = std::mem::take(&mut self.frame_pins);
        let scene_pinned = pins.scene();
        #[cfg(test)]
        if scene_pinned {
            self.scene_pinned_frames += 1;
        }
        let (scene_held, scene_quota) = self.retained.held_and_quota();
        let end = self.targets.end_frame(now, pins);
        let debt = pinned_over_quota(end.debt, scene_pinned, scene_held, scene_quota);
        self.work.pinned_over_quota_bytes = self.work.pinned_over_quota_bytes.max(debt);
        self.advance(PlanStep::EndFrame);
    }

    /// Đỉnh byte target tạm của kế hoạch vừa kiểm (3.3) vào `FrameWork::transient_peak_bytes` (lớn nhất qua
    /// các lần vẽ của lần thử).
    pub(super) fn note_transient_peak(&mut self, peak: u64) {
        self.work.transient_peak_bytes = self.work.transient_peak_bytes.max(peak);
    }

    /// Đọc timestamp của timer đồng bộ cũ (nếu bật) của khung đã submit. Chỉ offscreen gọi, sau lần chờ đọc ảnh
    /// về (C-10: không thêm lần chờ); đường cửa sổ không có timer cũ.
    pub(crate) fn collect_legacy_timer(&mut self) {
        if let Some(timer) = &mut self.timer {
            timer.collect(&self.core.device, |device| {
                self.textures.wait_submitted(device)
            });
        }
    }

    /// Đo thời gian CPU của `f` vào `field` nếu lần thử có đo thời gian.
    pub(super) fn timed<T>(
        &mut self,
        field: fn(&mut FrameWork) -> &mut Option<u64>,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let started = self.times().then(Instant::now);
        let out = f(self);
        if let Some(started) = started {
            add_ns(field(&mut self.work), started.elapsed());
        }
        out
    }

    /// Kết thúc lần thử: thu mẫu GPU đã sẵn sàng (KHÔNG chờ) và trả bộ đếm. Mọi khung của lần thử đã submit hay
    /// bỏ (E-1); khung còn mở là lỗi lập trình: bản phát hành vẫn submit nó (lệnh đã ghi, `R` đã ghi nhận).
    pub(crate) fn end_attempt(&mut self) -> FrameWork {
        if self.frame.is_some() {
            debug_assert!(false, "lần thử kết thúc khi khung chưa submit (E-1)");
            self.submit_frame(&Instant::now);
        }
        if let Some(timer) = &mut self.frame_timer
            && let Some(resolved) = timer.finish_recording()
        {
            // Pass có chỗ mà khung không được submit: không xảy ra (pass chỉ ghi vào encoder của khung).
            debug_assert!(false, "cặp query của lần thử chưa submit");
            timer.release(resolved);
        }
        let mut work = self.work;
        if let Some(timer) = &mut self.frame_timer {
            // Chỉ lần thử ở `GpuTimings` có pass "không đo"; mức thấp hơn không đếm gì.
            let untimed = timer.take_untimed();
            if self.attempt_level.gpu_times() {
                work.gpu_passes_untimed = untimed;
            }
            // Luôn thu mẫu đã sẵn sàng, kể cả sau khi hạ mức (vòng query không rò); `FrameProfiler::finish`
            // quyết định mức nào được công bố chúng.
            let harvest = timer.harvest();
            if let Some(sample) = harvest.newest {
                self.gpu_groups = Some((sample.attempt_id, harvest.groups));
            }
            work.gpu = harvest.newest;
            work.gpu_samples_dropped = harvest.dropped;
        }
        work.buffers_created = self
            .acct
            .buffers_created
            .load(Ordering::Relaxed)
            .saturating_sub(self.buffers_mark);
        work.targets_created = self.targets.created().saturating_sub(self.targets_mark);
        // Hiệu của bộ đếm cộng dồn: lần vẽ bị bỏ để vẽ lại (atlas đầy) đã được trả bộ đếm về trước nó
        // (`restore_diagnostics`), nên chỉ lần vẽ sau được tính.
        work.effects_skipped = self
            .acct
            .diagnostics
            .effects_skipped
            .saturating_sub(self.effects_mark);
        // Cộng ở đây, không lúc vẽ: lần thử vẽ lại chỉ đếm một lần, và `restore_diagnostics` không trả lại nó.
        let diagnostics = &mut self.acct.diagnostics;
        diagnostics.effects_degraded = diagnostics
            .effects_degraded
            .saturating_add(work.effects_degraded);
        let scenes = self.scene_counts;
        diagnostics.scenes_skipped = diagnostics
            .scenes_skipped
            .saturating_add(u64::from(scenes.skipped));
        diagnostics.mesh_draws_skipped = diagnostics
            .mesh_draws_skipped
            .saturating_add(scenes.objects_skipped);
        work.bytes_uploaded = work
            .instance_bytes
            .saturating_add(self.text.uploaded_bytes().saturating_sub(self.atlas_mark));
        self.work = FrameWork::default();
        work
    }

    /// Gắn pool target và `R` (cache `GpuLayer` của engine) vào sổ cái `ledger`. `R` đang giữ bị bỏ
    /// trước (byte của nó ở sổ cũ). Cache lưới path theo sổ mới (mức áp lực; đăng ký `macon.path_mesh` lười, ở
    /// khung đầu có path).
    ///
    /// Lỗi (chỉ `CacheError::DuplicateName`: `ledger` đã có `macon.viewport_pool` hay `macon.scene_target` của
    /// một chủ khác còn sống; API công khai không gây được, vì `register_cache` từ chối tên `macon.`): `R` đã bị
    /// bỏ (byte trả về sổ cũ), pool và `R` rời MỌI sổ, như trước lần gắn đầu (không cache nào ở hai sổ khác
    /// nhau; cache lưới path cũng rời sổ). Gọi lại với một sổ hợp lệ thì gắn bình thường (Codex rt1b-r1).
    pub(crate) fn attach_memory(&mut self, ledger: &MemoryLedger) -> Result<(), CacheError> {
        // `R` là ô của pool (WP-RT1 3.9): bỏ nó qua máy trạng thái TRƯỚC khi pool đổi sổ, để byte của nó trả
        // về sổ cũ của chính nó. Thứ tự đăng ký vào sổ mới giữ như trước (pool rồi `R`).
        self.retained.leave_ledger(ScenePool {
            targets: &mut self.targets,
            pins: &FramePins::EMPTY,
        });
        let attached = self
            .targets
            .attach(ledger)
            .and_then(|()| self.retained.attach(ledger));
        if attached.is_err() {
            self.targets.detach();
            self.retained.detach();
            self.path.detach();
            self.text.images.detach();
        } else {
            self.path.attach(ledger);
            self.text.images.attach(ledger);
        }
        attached
    }

    /// `R` cùng pool và pin của khung đang vẽ (ngoài khung: không pin), cho thao tác có thể thả `R`.
    pub(super) fn scene_pool(&mut self) -> (&mut Retained, ScenePool<'_>) {
        (
            &mut self.retained,
            ScenePool {
                targets: &mut self.targets,
                pins: &self.frame_pins,
            },
        )
    }

    /// Bỏ texture rảnh của pool cho tới khi vừa hạn mức hiện tại trong sổ (hạn mức vừa giảm); bỏ `R` nếu hạn
    /// mức của nó tụt dưới byte của nó (QĐ-9.1). `now`: nguồn thời gian của host (WP-RT1 3.2), pool đọc nó
    /// tối đa một lần và chỉ khi có ô rảnh. Ngoài khung: không ô nào bị pin. Cache lưới path theo mức áp lực
    /// của sổ ([`Gpu::fit_cpu_memory`]).
    pub(crate) fn fit_memory(&mut self, now: impl FnOnce() -> Instant) {
        self.targets.drain_progress();
        self.targets.fit_to_quota(&FramePins::EMPTY, now);
        let (retained, pool) = self.scene_pool();
        retained.fit_to_quota(pool);
        self.fit_cpu_memory();
    }

    /// Mốc vòng lặp cửa sổ phải gọi [`Gpu::maintain_idle`]: khi còn byte target đã thả mà GPU chưa xong và device còn
    /// (Q-P16), hoặc khi `R` ở lại sau tấm nền cuối cùng mà cờ tắt (`Retained::release_at`). `None`: không cần thức.
    pub(crate) fn maintenance_deadline(&mut self, now: Instant) -> Option<Instant> {
        let targets = self.targets.maintenance_deadline(&self.core.queue, now);
        let scene = self.retained.release_at(now);
        targets.into_iter().chain(scene).min()
    }

    /// Hẹn bảo trì đã tới: hỏi GPU một lần, không chờ, và trả byte của target đã thả mà GPU đã xong. Chưa tới thì không làm gì.
    /// Không vẽ, không xin khung.
    pub(crate) fn maintain_idle(&mut self, now: Instant) -> u64 {
        self.release_due_scene(now);
        self.targets
            .maintain_idle(&self.core.device, &self.core.queue, now)
    }

    /// Người gọi vừa chờ GPU xong mọi việc đã gửi: byte của target đã thả về.
    pub(crate) fn targets_gpu_idle(&mut self) {
        self.targets.gpu_idle();
    }

    /// Rút tiến độ GPU mà callback đã ghi (vòng lặp web, sau tín hiệu của [`Gpu::set_gpu_done_hook`]); không chạm device.
    pub(crate) fn drain_target_progress(&mut self) -> u64 {
        self.targets.drain_progress()
    }

    /// `hook` chạy trong callback GPU xong của pool, ở luồng wgpu chọn.
    pub(crate) fn set_gpu_done_hook(&mut self, hook: GpuDoneHook) {
        self.targets.set_gpu_done_hook(hook);
    }

    /// Cache chỉ ở CPU (lưới path `macon.path_mesh`, WP-PATH 3.4; ảnh glyph `macon.glyph_image`) áp mức áp lực của sổ và
    /// báo byte cho sổ. Không đụng GPU, nên không cần khoá GPU; chỉ lần chuyển mức mới thu hồi.
    pub(crate) fn fit_cpu_memory(&mut self) {
        self.path.fit_memory();
        self.text.images.fit_memory();
    }

    /// `true` nếu [`Gpu::fit_memory`] sẽ bỏ texture của pool hoặc `R` (phần giữ vượt hạn mức hiện tại).
    pub(crate) fn memory_over_quota(&self) -> bool {
        self.targets.over_quota() || self.retained.over_quota()
    }

    /// Mốc sớm nhất một texture rảnh của pool có thể hết tuổi (`T_IDLE`); trước mốc đó (hoặc `None`)
    /// [`Gpu::fit_memory`] không thả gì vì tuổi. O(1), không đọc đồng hồ, không đụng GPU.
    pub(crate) fn idle_deadline(&self) -> Option<Instant> {
        self.targets.idle_deadline()
    }

    /// Phép nhận chỗ duy nhất (`gpu/admit.rs`) cho một bước của lớp đang dựng (`used_here` byte instance
    /// đã dựng): thả `R` TRƯỚC nếu thả giúp được hoặc `R` góp vào phần thiếu GPU; `false` ⇒ bỏ bước này.
    pub(crate) fn admit(&mut self, item: Item, used_here: u64, demand: Demand) -> bool {
        let held = self.held_without_scene();
        let mut scene = SceneHold {
            retained: &mut self.retained,
            pool: ScenePool {
                targets: &mut self.targets,
                pins: &self.frame_pins,
            },
        };
        Admit::new(&self.acct, &mut scene, held, used_here).admit(item, demand)
    }

    /// Thả `R` ở lại sau tấm nền cuối cùng khi đã tới hạn (`Retained::release_due`), ngoài khung.
    pub(crate) fn release_due_scene(&mut self, now: Instant) {
        let (retained, pool) = self.scene_pool();
        retained.release_due(now, pool);
    }

    /// Sự kiện đầu lần thử của `R` (mất device, `ResourceBudget` hiện tại, hạn mức tụt, cờ tắt; ADR 0017
    /// QĐ-9.1): ĐIỂM DUY NHẤT xử lý chúng (`Retained::frame_events`). Offscreen gọi ở đầu lần thử
    /// (`OffscreenRenderer::render_attempt`), TRƯỚC mọi đường trả sớm của `render_locked`; `draw_frame` gọi
    /// lại ở đầu mỗi lần vẽ có `R` (lần vẽ lại sau atlas đầy là một khung riêng của máy trạng thái). Codex
    /// ed3a-r4 #2.
    pub(crate) fn scene_events(&mut self) {
        let lost = self.textures.device_lost();
        let budget = self.budget_key();
        let (retained, pool) = self.scene_pool();
        retained.frame_events(lost, budget, pool);
    }

    /// Device đã mất (callback `set_device_lost_callback` của wgpu đã ghi `GpuHealth`, issue #128) ⇒
    /// `Error::DeviceLost` mang lý do của wgpu. Device còn: một lần đọc nguyên tử, không khoá, không cấp phát. Gọi TRƯỚC mọi việc chạm device của một lần vẽ: trên device đã mất, wgpu 31 không báo lỗi cho
    /// lệnh tạo tài nguyên (lỗi loại `DeviceLost` chỉ đi qua callback) mà trả tài nguyên hỏng.
    /// Gọi lại MỘT lần sau lần vẽ (`render_attempt`, trước khi dựng ảnh): device mất giữa chừng cũng chỉ lộ ra ở đây.
    pub(crate) fn check_device(&self) -> Result<(), Error> {
        match self.textures.lost_message() {
            None => Ok(()),
            Some(reason) => Err(Error::DeviceLost(reason)),
        }
    }

    /// Ngân sách hiện tại `(GPU, CPU)`: đổi thì phép cấp vừa lỗi (`R`, attachment) được thử lại ngay.
    pub(super) fn budget_key(&self) -> (u64, u64) {
        let budget = self.acct.budget;
        (budget.max_gpu_bytes, budget.max_cpu_bytes)
    }

    /// `R` có đang giữ không: lần đọc `R` để quyết định (đếm ở `admit::probe` khi test). Bộ vẽ đọc nhiều
    /// nhất một lần mỗi khung khi cờ tắt (đầu lần thử offscreen), không đọc trong vòng dựng.
    pub(crate) fn holds_scene(&mut self) -> bool {
        super::admit::scene_bytes(&self.scene_hold()) > 0
    }

    /// `R` cùng pool, cho phép nhận chỗ (`gpu/admit.rs`).
    pub(super) fn scene_hold(&mut self) -> SceneHold<'_> {
        let (retained, pool) = self.scene_pool();
        SceneHold { retained, pool }
    }

    /// Kết cục của lần thử đối với `R` (`failed`: lần thử gặp lỗi GPU, từ error scope hoặc mất device; lỗi ở lần thử vừa
    /// cấp `R` là lỗi cấp `R`), rồi trả nợ hạn mức của `R` (3.8, D-1: pin đã nhả, `R` vượt hạn mức thì bị bỏ,
    /// khung sau vẽ thẳng), rồi trạng thái và byte của `R` sau đó, cho `FrameStats`.
    pub(crate) fn finish_scene(&mut self, failed: bool) -> (SceneTargetState, u64) {
        let (retained, pool) = self.scene_pool();
        retained.end_attempt(failed, pool);
        let (retained, pool) = self.scene_pool();
        retained.fit_to_quota(pool);
        (self.retained.state(), self.targets.scene_bytes())
    }

    /// Kết cục của lần thử đối với attachment nhiều mẫu (`failed`: lần thử gặp lỗi GPU, từ error scope hoặc, ở offscreen,
    /// mất device). Lần thử vừa TẠO attachment mà lỗi: coi là lỗi cấp (GPU hết bộ nhớ dù sổ còn chỗ), thả attachment rảnh (texture có thể hỏng) và vẽ
    /// 1 mẫu một số khung (`AttachmentRetry`). Pipeline 4 mẫu đã tạo ở lần thử đó do
    /// [`Gpu::distrust_frame_resources`] bỏ. `Off` không tạo attachment: không làm gì.
    pub(crate) fn finish_attachments(&mut self, failed: bool) {
        let budget = self.budget_key();
        if self.attachment_retry.end_attempt(failed, budget) {
            self.release_idle_attachments();
        }
    }

    /// Bỏ vòng timer vừa tạo lỗi, trước khi lần thử ghi gì vào nó; lần thử sau ở `GpuTimings` tạo lại.
    pub(crate) fn drop_frame_timer(&mut self) {
        self.frame_timer = None;
    }

    /// Lượt vẽ vừa gặp lỗi GPU (error scope hoặc mất device; issue #202): tài nguyên tạo trong lượt có thể hỏng mà wgpu
    /// không cho hỏi từng cái, nên bỏ mọi thứ sống qua khung có thể đã được tạo trong lượt; lượt sau tạo lại. Gọi khi
    /// khung đã đóng, không ô nào bị pin: offscreen gọi sau `end_attempt`, cửa sổ gọi trước nó (`surface::settle_frame`),
    /// khi đó lần thử lỗi không có mẫu thời gian GPU và `end_attempt` trả số mẫu bị bỏ theo vòng timer. `R` do
    /// `finish_scene` xử lý.
    pub(crate) fn distrust_frame_resources(&mut self) {
        self.release_idle_viewports();
        self.partial.distrust();
        self.scene_output.distrust();
        self.quads.distrust();
        self.scene3d.distrust();
        self.paint.distrust();
        self.shadow.distrust();
        self.image.distrust();
        self.clip.distrust();
        self.effects.distrust();
        self.core.thin_rect_pipelines = PerSamples::default();
        // Bốn pipeline tạo cùng bộ vẽ: biến thể 1 mẫu không do lượt vẽ nào tạo nên giữ, biến thể 4 mẫu có thể vừa được tạo
        // trong lượt (`Auto`); lượt sau cấp được attachment thì `msaa_attachments` tạo lại.
        for table in [
            &mut self.core.rect_pipelines,
            &mut self.text.pipelines,
            &mut self.text.color_pipelines,
            &mut self.targets.pipelines,
        ] {
            table.drop_multisampled();
        }
        self.text.distrust();
        if let Some(timer) = self.frame_timer.take() {
            self.work.gpu_samples_dropped += timer.in_flight();
        }
        if let Some(timer) = &mut self.timer {
            timer.distrust();
        }
    }

    /// Thả attachment nhiều mẫu rảnh (không bị pin) của pool, trả số byte đã thả: bậc đầu của thang khi thiếu chỗ
    /// (WP-MSAA 3.5), trước texture viewport rảnh và trước `R`.
    pub(super) fn release_idle_attachments(&mut self) -> u64 {
        self.targets.release_idle_msaa(&self.frame_pins)
    }

    /// Thả bậc ô rảnh kế tiếp của pool (`TargetPool::release_next_idle`), trả số byte đã thả; 0: hết ô rảnh.
    pub(super) fn release_next_idle(&mut self) -> u64 {
        self.targets.release_next_idle(&self.frame_pins)
    }

    /// Lần vẽ kế tiếp còn vẽ 1 mẫu vì vừa cấp attachment lỗi (chỉ test).
    #[cfg(test)]
    pub(crate) fn attachments_wait(&self) -> bool {
        self.attachment_retry.waits()
    }

    /// Trả texture viewport đang rảnh cho GPU (khung trước dùng, khung này chưa cần): mọi ô của pool không bị
    /// pin trong khung đang vẽ (ngoài khung: mọi ô tạm), gồm cả attachment nhiều mẫu rảnh.
    pub(crate) fn release_idle_viewports(&mut self) {
        self.targets.release_idle(&self.frame_pins);
    }

    /// Byte GPU đang giữ cố định: atlas glyph R8 + atlas màu RGBA (nếu đã tạo) + texture viewport + ước tính
    /// texture surface (cửa sổ) + đích trung gian của bề mặt `PostMultiplied` (byte thực, nếu đang giữ) +
    /// texture của ứng dụng (sổ của kho: sống, chờ kết quả tạo, đã huỷ mà GPU có thể chưa xong) + `R`. `R` là
    /// ô của pool nên được đếm đúng một lần, qua `targets.bytes()` (B-1, WP-RT1 3.2).
    pub(super) fn gpu_bytes_held(&self) -> u64 {
        self.fixed_bytes()
            .saturating_add(self.targets.bytes())
            .saturating_add(self.textures.bytes())
    }

    /// [`Gpu::gpu_bytes_held`] trừ `R` (phần thả được): đầu vào của phép nhận chỗ [`Gpu::admit`]. Pool chỉ góp
    /// ô tạm (`held_without_scene = gpu_bytes_held − bytes(R)`, 3.2).
    pub(super) fn held_without_scene(&self) -> u64 {
        self.held_outside_pool()
            .saturating_add(self.targets.bytes_transient())
    }

    /// Byte GPU giữ ngoài pool target: phần cố định và texture của ứng dụng.
    pub(super) fn held_outside_pool(&self) -> u64 {
        self.fixed_bytes().saturating_add(self.textures.bytes())
    }

    /// Byte GPU cố định ngoài pool và ngoài texture của ứng dụng: atlas glyph, atlas màu, surface, staging, nhóm tứ giác và
    /// kho lưới 3D.
    fn fixed_bytes(&self) -> u64 {
        super::text_render::ATLAS_BYTES
            .saturating_add(self.text.color_atlas_bytes())
            .saturating_add(self.acct.surface_bytes)
            .saturating_add(self.acct.staging_bytes)
            .saturating_add(self.quads.bytes())
            .saturating_add(self.meshes.bytes())
    }

    /// Ngân sách cho sổ của kho texture: phần ngân sách tổng chưa dùng bởi tài nguyên khác của bộ vẽ
    /// (kể cả `R`).
    fn texture_budget(&self) -> ResourceBudget {
        let budget = self.acct.budget;
        ResourceBudget::new(
            budget
                .max_gpu_bytes
                .saturating_sub(self.fixed_bytes().saturating_add(self.targets.bytes())),
            budget.max_cpu_bytes,
        )
    }

    /// Chạy một thao tác texture cần `gpu` byte GPU mới, sau phép nhận chỗ [`Gpu::admit`]: chỉ vừa khi
    /// không có `R`, hoặc `R` góp vào phần thiếu ⇒ `R` bị thả TRƯỚC (ADR 0015 QĐ-4: `R` bị đuổi trước khi
    /// lấy lại texture đã huỷ hay từ chối). Kho tự quyết phần còn lại (lấy lại byte chờ, CPU tạm) với ngân
    /// sách đã trừ `R` còn giữ, nên không bao giờ cấp vượt trần khi `R` còn.
    fn with_texture_budget<T>(
        &mut self,
        gpu: u64,
        op: impl FnOnce(&mut TextureStore, &GpuCore, ResourceBudget) -> Result<T, Error>,
    ) -> Result<T, Error> {
        // `false` không chặn ở đây: kho có thể lấy lại byte của texture đã huỷ rồi vừa.
        self.admit(Item::AppTexture, 0, Demand { gpu, instance: 0 });
        let budget = self.texture_budget();
        op(&mut self.textures, &self.core, budget)
    }

    /// Tạo texture của ứng dụng (xem `TextureStore::create`). Người gọi giữ khoá GPU.
    pub(crate) fn create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error> {
        self.reclaim_for_texture(image)?;
        self.with_texture_budget(image_bytes(image), |textures, core, budget| {
            textures.create(&core.device, &core.queue, budget, image)
        })
    }

    /// Cập nhật một vùng texture (xem `TextureStore::update`). Người gọi giữ khoá GPU.
    pub(crate) fn update_texture(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        // Cập nhật không cấp GPU mới (chỉ CPU tạm, `R` không giúp được).
        self.with_texture_budget(0, |textures, core, budget| {
            textures.update(&core.device, &core.queue, budget, texture, origin, image)
        })
    }

    /// Bản blocking của [`Gpu::create_texture`] (xem `TextureStore::create_blocking`). Người gọi giữ khoá GPU.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn create_texture_blocking(
        &mut self,
        image: &DecodedImage,
    ) -> Result<TextureHandle, Error> {
        self.reclaim_for_texture(image)?;
        self.with_texture_budget(image_bytes(image), |textures, core, budget| {
            textures.create_blocking(&core.device, &core.queue, budget, image)
        })
    }

    /// Bản blocking của [`Gpu::update_texture`] (xem `TextureStore::update_blocking`). Người gọi giữ khoá GPU.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn update_texture_blocking(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        self.with_texture_budget(0, |textures, core, budget| {
            textures.update_blocking(&core.device, &core.queue, budget, texture, origin, image)
        })
    }

    /// Huỷ texture (xem `TextureStore::destroy`). Người gọi giữ khoá GPU.
    pub(crate) fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), Error> {
        self.textures.destroy(texture)
    }

    /// Trả byte của texture, nhóm tứ giác và lưới đã huỷ mà GPU đã xong (chờ GPU nếu còn khoản chờ; xem
    /// `TextureStore::reclaim`). Người gọi giữ khoá GPU.
    pub(crate) fn reclaim_textures(&mut self) -> Result<bool, Error> {
        if self.pending_elsewhere(super::reclaim::Store::Textures) {
            self.wait_for_stores()?;
            return Ok(true);
        }
        self.textures.reclaim(&self.core.device, &self.core.queue)
    }

    /// Thông tin texture (xem `TextureStore::info`).
    pub(crate) fn texture_info(&self, texture: TextureHandle) -> Result<TextureInfo, Error> {
        self.textures.info(texture)
    }

    /// Đầu MỌI lần thử vẽ, ở mọi máy chủ và trước phép kiểm mất device (WP-T3 D3, L3): rút tiến độ GPU
    /// (byte chờ mà GPU đã báo xong về sổ; không `poll`, W-7), phân giải kết quả GPU của các thao tác texture, RỒI lấy bản ghi
    /// damage. Đảo thứ tự thì khung bỏ ảnh vừa `Failed` mà không có damage cho nó. Damage đã được đánh dấu cho khung kế
    /// tiếp ([`Gpu::take_texture_damage`]); giá trị trả về chỉ để xem, người gọi không phải chuyển nó đi đâu.
    /// Báo cáo trạng thái ở lại trong hàng ([`Gpu::next_texture_report`]). Người gọi giữ khoá GPU (offscreen).
    pub(crate) fn open_texture_attempt(&mut self) -> Vec<ResourceDamage> {
        self.textures.drain_progress();
        self.quads.drain_progress();
        self.meshes.drain_progress();
        self.targets.drain_progress();
        self.take_texture_damage()
    }

    /// Phân giải, lấy damage của kho và báo từng texture đổi cho `DamageTracker`. Điểm DUY NHẤT lấy damage của kho: dấu nằm
    /// trên bản ghi của khung trước tới khi một khung khép xong, nên lần thử lỗi trước khi vẽ không làm mất nó (WP-IMG D3).
    /// `draw_frame` gọi lại ở đầu (S1): kết quả tới sau khi lần thử mở không đưa texture hỏng tới lệnh vẽ, và khung bỏ ảnh
    /// có ngay damage của nó.
    pub(super) fn take_texture_damage(&mut self) -> Vec<ResourceDamage> {
        self.settle_textures();
        let damage = self.textures.take_damage();
        for change in &damage {
            self.damage.texture_changed(change.texture);
        }
        damage
    }

    /// Phân giải mọi kết quả GPU đã biết của các thao tác texture; không lấy damage (xem `TextureStore::settle`).
    pub(crate) fn settle_textures(&mut self) {
        self.textures.settle();
    }

    /// Báo cáo trạng thái texture kế tiếp tới mốc `until` của `TextureStore::report_mark` (xem `Textures::next_report`).
    pub(crate) fn next_texture_report(&mut self, until: u64) -> Option<StatusChange> {
        self.textures.next_report(until)
    }

    /// Số cặp query của lần resolve gần nhất của vòng profiler (chỉ test, T-2); `None` nếu chưa có vòng.
    #[cfg(test)]
    pub(crate) fn frame_timer_pairs(&self) -> Option<u32> {
        self.frame_timer.as_ref().map(|t| t.last_submitted)
    }

    /// Pool có ô `R` không (chỉ test: kiểm bất biến "có texture ⇔ khác Vắng").
    #[cfg(test)]
    pub(crate) fn has_scene_texture(&self) -> bool {
        self.targets.scene_bytes() > 0
    }

    /// Byte `macon.viewport_pool` đang giữ theo sổ của pool và hạn mức hiện hành (`u64::MAX` khi chưa gắn sổ;
    /// chỉ test, P-1).
    #[cfg(test)]
    pub(crate) fn pool_held_and_quota(&self) -> (u64, u64) {
        let book = self.targets.book();
        (book.held(), book.quota().unwrap_or(u64::MAX))
    }

    /// Số ô mà các lần thả ô rảnh của pool đã duyệt, cộng dồn (chỉ test: khối lượng việc tất định).
    #[cfg(test)]
    pub(crate) fn pool_slots_scanned(&self) -> u64 {
        self.targets.book().slots_scanned()
    }

    /// Byte sổ của pool theo `ResourceKind::index` (chỉ test).
    #[cfg(test)]
    pub(crate) fn pool_ledger_held(&self) -> [u64; crate::resource::ledger::KIND_COUNT] {
        self.targets.book().ledger().snapshot().held
    }

    /// Byte ô `R` của pool, byte ô tạm và byte mọi ô (chỉ test, B-1).
    #[cfg(test)]
    pub(crate) fn pool_bytes(&self) -> (u64, u64, u64) {
        (
            self.targets.scene_bytes(),
            self.targets.bytes_transient(),
            self.targets.bytes(),
        )
    }

    /// Đặt mức MSAA mà các lần vẽ sau dùng và tạo biến thể số mẫu của pass không path cho bốn pipeline tạo sớm (WP-MSAA
    /// 3.8). `Auto` chỉ tạo biến thể 1 mẫu ở đây: biến thể 4 mẫu tạo lười ở khung đầu tiên cấp ĐỒNG BỘ được mọi attachment
    /// cho các pass có path, sau lần cấp cuối và trước khi encode (`Gpu::ensure_scene_pipelines`), tức trước khi error scope
    /// của lần thử có thể báo lỗi GPU bất đồng bộ của các attachment đó; gradient, path và bóng tạo lười ở pass đầu cần chúng.
    /// Gọi khi tạo bộ vẽ, sau khi `require_msaa` đã chấp nhận định dạng đích.
    pub(crate) fn set_msaa(&mut self, msaa: Msaa) {
        self.ensure_scene_pipelines(requested_samples(msaa, false));
        self.msaa = msaa;
    }

    /// `set_msaa` theo số mẫu: 1 là `Off`, còn lại là `X4` (chỉ test: ca đổi số mẫu giữa hai khung).
    #[cfg(test)]
    pub(crate) fn set_samples(&mut self, samples: u32) {
        self.set_msaa(if samples == 1 { Msaa::Off } else { Msaa::X4 });
    }

    /// Tạo biến thể `samples` mẫu của bốn pipeline tạo sớm (hình, chữ, chữ màu, ghép) nếu chưa có.
    pub(super) fn ensure_scene_pipelines(&mut self, samples: u32) {
        let format = self.targets.format();
        let device = &self.core.device;
        self.core.rect_pipelines.ensure(samples, |n| {
            create_rect_pipeline(device, format, n, false, None)
        });
        self.text.ensure_pipelines(device, format, samples);
        self.targets.ensure_pipeline(device, samples);
    }

    /// Tạo biến thể `samples` mẫu của pipeline hình mỏng nếu chưa có.
    pub(super) fn ensure_thin_rect_pipeline(&mut self, samples: u32) {
        let (format, device) = (self.targets.format(), &self.core.device);
        self.core.thin_rect_pipelines.ensure(samples, |n| {
            create_rect_pipeline(device, format, n, true, None)
        });
    }

    /// Coi như adapter báo `TRANSIENT_ATTACHMENT` có (hay không) tiết kiệm bộ nhớ (chỉ test, WP-MSAA 3.3).
    #[cfg(test)]
    pub(crate) fn set_transient_attachments(&mut self, enabled: bool) {
        self.targets.set_transient_attachments(enabled);
    }

    /// Mô tả của mọi ô nhiều mẫu trong pool (chỉ test).
    #[cfg(test)]
    pub(crate) fn msaa_targets(&self) -> Vec<TargetDesc> {
        let book = self.targets.book();
        (0..book.slot_count())
            .filter_map(|i| book.slot(PoolSlot(i as u32)))
            .map(|slot| slot.desc)
            .filter(|desc| desc.samples > 1)
            .collect()
    }

    /// Một khung giả pin `R` (chỉ test, 3.8, P-12): trong khung xin `R` cỡ khác rồi thả `R`; trả (đổi cỡ bị hoãn,
    /// byte `R` còn trong khung, byte `R` sau `end_frame`). Đi thẳng vào pool, không qua máy trạng thái: bộ vẽ
    /// không dùng được nữa sau lời gọi này.
    #[cfg(test)]
    pub(crate) fn release_scene_while_pinned(&mut self) -> (bool, u64, u64) {
        use super::targets::book::Ensured;
        self.targets.begin_frame();
        let mut pins = FramePins::EMPTY;
        pins.pin_scene();
        let deferred = matches!(
            self.targets.ensure_scene(&self.core.device, (1, 1), &pins),
            Ok(Ensured::Deferred { .. })
        );
        self.targets.drop_scene(&pins);
        let during = self.targets.scene_bytes();
        self.targets.end_frame(Instant::now, pins);
        (deferred, during, self.targets.scene_bytes())
    }

    /// Lần vẽ gần nhất đã `Retired` (bảng 4.3: submit hay bỏ, rồi `end_frame`; chỉ test, E-1).
    #[cfg(test)]
    pub(crate) fn plan_retired(&self) -> bool {
        self.phase == PlanPhase::Retired
    }

    /// Số nhánh segment damage đã dùng lại nguyên từ khung trước (chỉ test).
    #[cfg(test)]
    pub(crate) fn damage_reused(&self) -> u64 {
        self.damage.reused
    }

    /// Làm atlas glyph hết chỗ (chỉ test): glyph CHƯA có trong atlas ở lần vẽ sau làm atlas đầy giữa khung.
    #[cfg(test)]
    pub(crate) fn fill_glyph_atlas(&mut self) {
        self.text.fill_atlas();
    }

    /// Tổng các bộ đếm "đã bỏ" (cộng dồn, chỉ tăng trong một lần vẽ): khác nhau trước/sau một lần vẽ nghĩa
    /// là lần vẽ đó có primitive/glyph bị bỏ vì ngân sách, atlas hoặc cache glyph đầy, hoặc gradient vẽ bằng
    /// màu lùi vì ngân sách hay vì trần stop của khung, hoặc path bị hoãn (hết công của khung) hay bị bỏ vì chỗ của lớp
    /// (buffer paint, `max_buffer_size`), hoặc lớp lùi vì ngân sách (WP-LAYER 3.14; lùi vì `TooLarge` không tính) (khung
    /// coi như thiếu: damage toàn khung, `R` Cũ).
    /// Ngân sách phụ thuộc trạng thái ngoài list. Trần stop phụ thuộc số stop mà các hình TRƯỚC đã tải trong
    /// cả khung, nên gradient trong một nhánh không đổi (damage dùng lại nguyên nhánh) vẫn đổi giữa `fill`
    /// và gradient khi nhánh khác đổi; damage theo nhánh không thấy điều đó. KHÔNG gồm `glyphs_unsupported`,
    /// `images_skipped` (ảnh thiếu ngân sách đã nằm trong `over_budget`; ảnh khác bị bỏ tất định theo list và trạng thái
    /// texture), viewport bỏ vì rỗng/quá cỡ/lồng, gradient lùi vì device không hỗ trợ, và path lỗi (`InvalidPath`) hay bỏ vì
    /// device không có storage buffer (tất định theo từng hình và device, không làm ảnh lệch giữa hai khung).
    ///
    /// Không gồm ô 3D bị bỏ hay hạ mẫu vì thiếu chỗ: ô được thử lại ở mỗi khung, và damage so số mẫu của nó giữa hai khung
    /// (`damage/cells.rs`).
    pub(super) fn drop_mark(&self) -> u64 {
        let d = &self.acct.diagnostics;
        d.over_budget
            .saturating_add(d.rects_dropped)
            .saturating_add(d.glyphs_dropped)
            .saturating_add(self.text.glyphs_dropped())
            .saturating_add(self.text.texts_skipped())
            .saturating_add(self.paint.fallbacks(PaintFallback::Budget))
            .saturating_add(self.paint.fallbacks(PaintFallback::FrameStopCap))
            .saturating_add(self.shadow.budget_fallbacks())
            .saturating_add(d.paths_deferred)
            .saturating_add(self.path.room_drops)
            .saturating_add(self.layer_counts.budget_fallbacks)
    }

    /// Đặt công tessellation tối đa mỗi khung (đơn vị của WP-PATH 3.5) cho các lần vẽ sau; `None`: không giới hạn.
    pub(crate) fn set_path_frame_budget(&mut self, budget: Option<u64>) {
        self.path.budget = budget;
    }

    /// Khung đã submit gần nhất có path bị hoãn mà van còn cho xin khung tiếp (3.5, I-P11).
    pub(crate) fn wants_path_frame(&self) -> bool {
        self.path.valve.wants()
    }

    /// Số gradient đã vẽ bằng màu lùi vì `reason` (cộng dồn; chỉ test, công khai chỉ có
    /// `Diagnostics::effects_skipped`).
    #[cfg(test)]
    pub(crate) fn paint_fallbacks(&self, reason: PaintFallback) -> u64 {
        self.paint.fallbacks(reason)
    }

    /// Có biến thể nào (1 hay 4 mẫu) của pipeline bóng đã được tạo chưa (chỉ test).
    #[cfg(test)]
    pub(crate) fn shadow_pipeline_created(&self) -> bool {
        [1, super::targets::book::MSAA_SAMPLES]
            .into_iter()
            .any(|samples| self.shadow.pipeline(samples).is_some())
    }

    /// Số bóng bỏ vì ngân sách (cộng dồn; chỉ test).
    #[cfg(test)]
    pub(crate) fn shadow_budget_fallbacks(&self) -> u64 {
        self.shadow.budget_fallbacks()
    }

    /// Bộ đếm path của lần vẽ khung gần nhất (chỉ test, 3.15).
    #[cfg(test)]
    pub(crate) fn path_counters(&self) -> super::PathCounters {
        self.path.cache.counters()
    }

    /// Dấu tập khoá path của lần vẽ khung gần nhất (chỉ test, 3.5).
    #[cfg(test)]
    pub(crate) fn path_frame_keys(&self) -> u64 {
        self.path.cache.frame_keys()
    }

    /// Van redraw tự xin sau khung đã submit gần nhất (chỉ test, 3.5).
    #[cfg(test)]
    pub(crate) fn path_valve(&self) -> super::RedrawValve {
        self.path.valve
    }

    /// Hạ giới hạn byte của buffer đỉnh và chỉ số path của lớp thay `max_buffer_size` của device (`None`: giới hạn của
    /// device; chỉ test).
    #[cfg(test)]
    pub(crate) fn set_path_buffer_limit(&mut self, limit: Option<u64>) {
        self.path.buffer_limit = limit;
    }

    /// Đặt byte buffer paint tối đa của một lớp thay giới hạn binding của device (`None`: giới hạn của device; chỉ test,
    /// WP-PATH 3.8).
    #[cfg(test)]
    pub(crate) fn set_paint_byte_cap(&mut self, cap: Option<u64>) {
        self.paint.set_byte_cap(cap);
    }

    /// Dung lượng byte hình giữ cho khung sau (chỉ test, N-1).
    #[cfg(test)]
    pub(crate) fn spare_rect_capacity(&self) -> usize {
        self.build_spare.rects.capacity()
    }

    /// Số glyph của lần phát bị bỏ còn chờ lần phát lại dùng lại (chỉ test): 0 ngoài lần phát lại nội dung lớp.
    #[cfg(test)]
    pub(crate) fn stale_glyphs(&self) -> usize {
        self.text.stale_glyphs()
    }

    /// Số path đã bỏ vì chỗ của lớp, cộng dồn (chỉ test).
    #[cfg(test)]
    pub(crate) fn path_room_drops(&self) -> u64 {
        self.path.room_drops
    }

    /// Số loại pipeline (hình, chữ, chữ màu, ghép, gradient, path, bóng) đã có biến thể 4 mẫu (chỉ test, WP-PATH 3.10:
    /// `Msaa::Auto` tạo lười khi lần đầu cấp được attachment cho pass có path, khung không path không tạo gì).
    #[cfg(test)]
    pub(crate) fn four_sample_pipelines(&self) -> usize {
        let n = super::targets::book::MSAA_SAMPLES;
        [
            self.core.rect_pipelines.get(n).is_some(),
            self.text.pipelines.get(n).is_some(),
            self.text.color_pipelines.get(n).is_some(),
            self.targets.pipelines.get(n).is_some(),
            self.paint.pipeline(n).is_some(),
            self.paint.path_pipeline(n).is_some(),
            self.shadow.pipeline(n).is_some(),
        ]
        .into_iter()
        .filter(|&made| made)
        .count()
    }

    /// Dung lượng của vector cờ lớp `msaa_layers` (chỉ test): 0 khi chưa khung nào đặt cờ (`Off` không đặt).
    #[cfg(test)]
    pub(crate) fn layer_flags_capacity(&self) -> usize {
        self.msaa_layers.capacity()
    }

    /// Có biến thể nào (1 hay 4 mẫu) của pipeline path đã được tạo chưa (chỉ test).
    #[cfg(test)]
    pub(crate) fn path_pipeline_created(&self) -> bool {
        [1, super::targets::book::MSAA_SAMPLES]
            .into_iter()
            .any(|samples| self.paint.path_pipeline(samples).is_some())
    }

    /// Có biến thể nào (1 hay 4 mẫu) của pipeline gradient đã được tạo chưa (chỉ test).
    #[cfg(test)]
    pub(crate) fn paint_pipeline_created(&self) -> bool {
        [1, super::targets::book::MSAA_SAMPLES]
            .into_iter()
            .any(|samples| self.paint.pipeline(samples).is_some())
    }

    /// Tên các bảng đang giữ pipeline mà một lượt vẽ có thể đã tạo (chỉ test, #493). Bốn pipeline tạo cùng bộ vẽ chỉ tính
    /// biến thể 4 mẫu. Không gồm pipeline hiệu ứng, blit và màu xoá (có test riêng).
    #[cfg(test)]
    pub(crate) fn pipelines_made_in_frames(&self) -> Vec<&'static str> {
        let many = super::targets::book::MSAA_SAMPLES;
        let thin = &self.core.thin_rect_pipelines;
        let any = |made: &dyn Fn(u32) -> bool| made(1) || made(many);
        [
            ("rect", self.core.rect_pipelines.get(many).is_some()),
            ("text", self.text.pipelines.get(many).is_some()),
            ("color text", self.text.color_pipelines.get(many).is_some()),
            ("viewport", self.targets.pipelines.get(many).is_some()),
            ("thin rect", any(&|n| thin.get(n).is_some())),
            ("gradient", self.paint_pipeline_created()),
            ("path", self.path_pipeline_created()),
            ("shadow", self.shadow_pipeline_created()),
            ("image", any(&|n| self.image.pipeline(n).is_some())),
            ("quads", any(&|n| self.quads.pipeline(n).is_some())),
            (
                "quad edges",
                any(&|n| self.quads.edge_pipeline(n).is_some()),
            ),
            ("clip", self.clip.created() > 0),
            ("3d", self.scene3d_used()),
        ]
        .into_iter()
        .filter_map(|(name, made)| made.then_some(name))
        .collect()
    }

    /// Đặt lại bộ đếm chẩn đoán về `snapshot` (lấy từ `stats().diagnostics`): dùng khi một lần vẽ
    /// bị bỏ để vẽ lại, để cùng một glyph thiếu không bị đếm hai lần.
    pub(crate) fn restore_diagnostics(&mut self, snapshot: Diagnostics) {
        self.text.set_counters(
            snapshot.glyphs_dropped,
            snapshot.glyphs_unsupported,
            snapshot.texts_skipped,
        );
        self.acct.diagnostics = Diagnostics {
            glyphs_dropped: 0,
            glyphs_unsupported: 0,
            texts_skipped: 0,
            ..snapshot
        };
    }

    /// Phần được chép sang bộ vẽ thay bộ vẽ này.
    pub(crate) fn handover(&self) -> Handover {
        Handover {
            budget: self.acct.budget,
            counters: self.stats(),
        }
    }

    /// Bộ vẽ này thay một bộ vẽ đã mất GPU: nhận phần chép sang, trước khung đầu tiên.
    pub(crate) fn take_over(&mut self, handover: &Handover) {
        self.acct.budget = handover.budget;
        self.earlier = handover.counters;
    }

    pub(crate) fn stats(&self) -> ResourceStats {
        let counters = self.retained.counters();
        ResourceStats {
            glyph_cache_entries: self.text.cache_entries(),
            viewport_textures: self.targets.viewport_count(),
            viewport_textures_created: self.targets.viewport_created(),
            buffers_created: self
                .acct
                .buffers_created
                .load(std::sync::atomic::Ordering::Relaxed),
            diagnostics: Diagnostics {
                glyphs_dropped: self.acct.diagnostics.glyphs_dropped + self.text.glyphs_dropped(),
                glyphs_unsupported: self.text.glyphs_unsupported(),
                texts_skipped: self.text.texts_skipped(),
                ..self.acct.diagnostics
            },
            gpu_bytes_held: self.gpu_bytes_held(),
            textures: self.textures.len() as u64,
            texture_bytes: self.textures.live_bytes(),
            pending_release_bytes: self.textures.pending_release(),
            scene_target_bytes: self.targets.scene_bytes(),
            scene_targets_created: counters.created,
            scene_seeds: counters.seeds,
            scene_copies: counters.copies,
            direct_no_budget_frames: counters.direct_no_budget,
        }
        .continuing(&self.earlier)
    }
}

/// Byte GPU của texture sẽ tạo từ `image`.
pub(super) fn image_bytes(image: &DecodedImage) -> u64 {
    u64::from(image.width())
        .saturating_mul(u64::from(image.height()))
        .saturating_mul(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// S-1 (WP-RT1 4.1, 3.6): mã không test chỉ gửi lệnh lên queue ở ba chỗ: `Gpu::submit_frame` (lệnh vẽ của
    /// khung, đếm `FrameWork::submits`), `wait_idle` của kho texture (`queue.submit([])` của thang thu hồi) và
    /// `submit_release` (submit rỗng của khung bị từ chối, issue #276).
    /// Quét MỌI tệp `.rs` dưới `src/` (tệp mới cũng bị quét), bỏ tệp chỉ có test (`tests.rs`, `*_tests.rs`) và
    /// module test cuối tệp.
    #[test]
    fn queue_submit_lives_only_in_submit_frame_and_wait_idle() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        let mut dirs = vec![root.clone()];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).expect("đọc thư mục src") {
                let path = entry.expect("mục thư mục").path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default();
                if !name.ends_with(".rs") || name == "tests.rs" || name.ends_with("_tests.rs") {
                    continue;
                }
                let source = std::fs::read_to_string(&path).expect("đọc tệp nguồn");
                let relative = path
                    .strip_prefix(&root)
                    .expect("dưới src")
                    .to_string_lossy()
                    .replace('\\', "/");
                let lines = crate::gpu::non_test_lines(&source);
                for (i, line) in lines.iter().enumerate() {
                    let code = line.trim_start();
                    if code.starts_with("//") {
                        continue;
                    }
                    if code.contains("queue.submit(") || code.contains(".submit([") {
                        // Hàm chứa dòng này: dòng `fn` gần nhất phía trên.
                        let function = lines[..i]
                            .iter()
                            .rev()
                            .find_map(|l| {
                                let l = l.trim_start();
                                if l.starts_with("//") {
                                    return None;
                                }
                                let at = l.find("fn ")?;
                                let rest = &l[at + 3..];
                                Some(rest[..rest.find('(').unwrap_or(rest.len())].to_owned())
                            })
                            .unwrap_or_default();
                        found.push(format!("{relative}::{function}"));
                    }
                }
            }
        }
        found.sort();
        assert_eq!(
            found,
            [
                "gpu/context.rs::submit_frame",
                "gpu/meshes.rs::submit_release",
                "gpu/quads.rs::submit_release",
                "gpu/textures.rs::submit_release",
                "gpu/textures.rs::wait_idle"
            ],
            "queue.submit ngoài Gpu::submit_frame, submit_release và wait_idle"
        );
    }

    /// QĐ-15: bộ vẽ dựng bằng `Gpu::new` (đường cửa sổ dùng đúng hàm này) không có timer đồng bộ cũ,
    /// nên `GpuTimer::collect` (chờ GPU) không bao giờ chạy trên đường cửa sổ; profiler chỉ dùng vòng không
    /// chặn, kể cả ở `GpuTimings`.
    #[test]
    fn window_gpu_has_no_blocking_timer() {
        // Khoá GPU toàn cục + watchdog (khai báo trước nên huỷ sau cùng, sau cả device): xem `gpu::lock`.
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
            eprintln!("SKIPPED: no software adapter");
            return;
        };
        let timestamps = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: timestamps,
            ..Default::default()
        }))
        .expect("device");
        let mut gpu = Gpu::new(device, queue, wgpu::TextureFormat::Rgba8UnormSrgb).expect("bộ vẽ");
        assert!(gpu.timer.is_none(), "Gpu::new không được tạo timer đồng bộ");
        gpu.begin_attempt(1, ProfileLevel::GpuTimings);
        let work = gpu.end_attempt();
        assert!(gpu.timer.is_none());
        assert_eq!(work.passes, 0);
        assert_eq!(work.gpu, None, "lần thử không vẽ gì thì không có mẫu");
    }
}
