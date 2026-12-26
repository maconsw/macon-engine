//! Pool target của bộ vẽ (ADR 0015 QĐ-7, WP-RT1 3.2): `TargetPool` giữ texture, view và bind group của từng
//! ô cùng pipeline ghép viewport; sổ thuần CPU (`book`) quyết ô nào được cấp, giữ hay thả. Thay `ViewportPool`
//! (RT1-b bước b2). Từ bước b4, render target bền vững `R` cũng là một ô của pool: ô bền `TargetOwner::Scene`
//! (3.9), do `Retained` quyết sống chết; pool giữ texture của nó và đếm byte của nó đúng một lần (B-1).
//!
//! Đối tượng GPU nằm trong một mảng song song với mảng ô của sổ, cùng chỉ số. Sau mỗi thao tác của sổ có thể
//! thả hay dồn ô, `TargetPool::sync` ghép lại hai mảng theo `Slot::serial` (sổ giữ thứ tự tương đối của ô khi
//! thả và dồn, và ô mới luôn được đặt đối tượng GPU ngay ở chỉ số của nó). Thả đối tượng GPU chỉ thả handle,
//! không gọi `Texture::destroy()`: wgpu giữ tài nguyên mà lệnh đã ghi còn tham chiếu (3.4).

pub(super) mod alias;
pub(super) mod book;
mod progress;
mod shadow;
#[cfg(test)]
mod tests;

use super::clip::PixelRect;
use super::pipeline::{PerSamples, create_textured_quad_pipeline, texture_sampler_layout};
use super::web;
use crate::error::Error;
use crate::memory::{CacheDesc, CacheError, CacheKind, CacheLink, MemoryLedger};
use crate::resource::GpuHealth;
use crate::resource::ledger::EngineCache;
use crate::time::Instant;
use std::sync::Arc;

pub(crate) use progress::GpuDoneHook;

use book::{
    Acquired, DropOutcome, Ensured, FrameEnd, FramePins, IdlePolicy, PoolBook, PoolSlot,
    TargetDesc, TargetFormat, TargetKind, TargetOwner, TargetUsage, TooLarge,
};
use progress::Progress;

/// Tên của pool trong sổ cái bộ nhớ (bản thể 0, loại `GpuLayer`). Giữ tên của `ViewportPool` cũ.
pub(crate) const VIEWPORT_POOL_NAME: &str = "macon.viewport_pool";

/// Định dạng target của đích `format`, mang số byte mỗi pixel THẬT (`block_copy_size`, cùng hàm mà byte của
/// surface và đích trung gian dùng; WP-MSAA 7.1). Định dạng không có số byte mỗi pixel (depth/stencil gộp,
/// định dạng nén: số của chúng là byte mỗi khối) bị từ chối bằng `Error::Surface` nêu tên định dạng: người tạo
/// bộ vẽ gọi hàm này TRƯỚC khi tạo texture nào, và không bao giờ lùi âm thầm về một số byte đoán.
pub(crate) fn output_format(format: wgpu::TextureFormat) -> Result<TargetFormat, Error> {
    match format.block_copy_size(None) {
        Some(bytes_per_pixel) if bytes_per_pixel > 0 && format.block_dimensions() == (1, 1) => {
            Ok(TargetFormat::Output { bytes_per_pixel })
        }
        _ => Err(Error::Surface(format!(
            "output format {format:?} has no per-pixel byte size; target memory cannot be counted"
        ))),
    }
}

/// Chép hộp `rect` của `src` vào hộp cùng cỡ của `dst` có góc `origin` (pass `Copy` giữa hai target, WP-BACKDROP 3.4). Hai
/// texture cùng định dạng, hộp nằm trong cả hai (K8).
pub(crate) fn copy_box(
    encoder: &mut wgpu::CommandEncoder,
    src: &wgpu::Texture,
    rect: PixelRect,
    dst: &wgpu::Texture,
    origin: (u32, u32),
) {
    let (x, y, width, height) = rect.scissor();
    let at = |texture, (x, y)| wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgpu::Origin3d { x, y, z: 0 },
        aspect: wgpu::TextureAspect::All,
    };
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    encoder.copy_texture_to_texture(at(src, (x, y)), at(dst, origin), size);
}

/// Có đặt `TRANSIENT_ATTACHMENT` cho attachment nhiều mẫu không, theo câu trả lời của adapter (WP-MSAA 3.3): chỉ
/// khi nó báo chắc chắn tiết kiệm. `Some(false)` hay không biết (`None`): cờ không đem lại gì mà thêm ràng buộc.
fn saves_memory(transient_saves_memory: Option<bool>) -> bool {
    transient_saves_memory == Some(true)
}

/// Định dạng có `flags` vẽ được 4 mẫu rồi resolve không (WP-MSAA 3.2): cần CẢ `MULTISAMPLE_X4` lẫn
/// `MULTISAMPLE_RESOLVE`.
fn msaa_supported(flags: wgpu::TextureFormatFeatureFlags) -> bool {
    use wgpu::TextureFormatFeatureFlags as Flags;
    flags.contains(Flags::MULTISAMPLE_X4 | Flags::MULTISAMPLE_RESOLVE)
}

/// `Error::Unsupported` nêu `adapter` và `format` nếu đích `format`, có `flags` trên adapter đó, không vẽ được 4 mẫu. Người
/// tạo bộ vẽ gọi một lần khi cấu hình là `Msaa::X4`, TRƯỚC khi tạo device; `Msaa::Off` không hỏi gì.
pub(crate) fn require_msaa(
    flags: wgpu::TextureFormatFeatureFlags,
    adapter: &str,
    format: wgpu::TextureFormat,
) -> Result<(), Error> {
    if msaa_supported(flags) {
        return Ok(());
    }
    Err(Error::Unsupported(format!(
        "4x MSAA with resolve for target format {format:?} on adapter {adapter:?}"
    )))
}

/// Đối tượng GPU của một ô.
struct GpuTarget {
    /// `Slot::serial` của ô sở hữu.
    serial: u64,
    /// Texture của ô (nguồn chép của `R`); view và bind group giữ tham chiếu tới nó.
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// Chỉ có khi `usage` có `SAMPLED`.
    bind_group: Option<wgpu::BindGroup>,
}

impl Drop for GpuTarget {
    /// Mọi ô mà encoder đang mở dùng đều nằm trong `FramePins`, và pin chỉ nhả ở `end_frame` (sau submit, hoặc sau khi bỏ encoder), nên
    /// ô bị thả không còn lệnh nào chưa gửi.
    fn drop(&mut self) {
        web::free_texture(&self.texture);
    }
}

/// Pool target: sổ `PoolBook` (chính sách mục rảnh, đặt trước ở `macon.viewport_pool`) cộng đối tượng GPU.
///
/// Chính sách `IdlePolicy::ADR` (ADR 0015 QĐ-5, bước b5): ô tạm không dùng được giữ tới `N_IDLE = 2` lần
/// `end_frame` và chưa quá `T_IDLE = 1 s` kể từ lúc chuyển rảnh (tuổi đo bằng nguồn thời gian của host). b2–b4
/// dùng `IdlePolicy::LEGACY` (hành vi `ViewportPool` cũ) để tách đổi cấu trúc khỏi đổi hành vi.
pub(crate) struct TargetPool {
    /// Pipeline ghép viewport theo số mẫu của lớp CHA (WP-MSAA 3.8): biến thể 1 mẫu tạo cùng pool.
    pub(super) pipelines: PerSamples<wgpu::RenderPipeline>,
    pub(super) layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    /// `format` kèm số byte mỗi pixel thật (`output_format`): định dạng của mọi target màu trừ target mờ của backdrop.
    output: TargetFormat,
    /// Adapter báo `TRANSIENT_ATTACHMENT` giảm bộ nhớ thật (`transient_saves_memory == Some(true)`): chỉ khi đó
    /// attachment nhiều mẫu mang cờ `TRANSIENT` (WP-MSAA 3.3).
    transient_attachments: bool,
    book: PoolBook<EngineCache>,
    /// Cùng độ dài và chỉ số với mảng ô của sổ; `None` ở chỗ trống.
    gpu: Vec<Option<GpuTarget>>,
    /// Yêu cầu thả `R` khi `R` đang bị pin (3.8, QĐ-14): ô giữ nguyên tới khi pin nhả, `end_frame` thả nó.
    scene_release_pending: bool,
    /// Tiến độ GPU của sổ bóng (`PoolBook::ledger`) và hẹn bảo trì nội bộ.
    progress: Progress,
}

impl TargetPool {
    /// Pool cho đích `format`; `output` là `output_format(format)` (người tạo bộ vẽ đã kiểm trước khi tạo
    /// texture nào). `health`: tình trạng device mà người gọi đã gắn callback.
    pub(crate) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        output: TargetFormat,
        health: Arc<GpuHealth>,
    ) -> Self {
        debug_assert_eq!(
            output_format(format).ok(),
            Some(output),
            "output khác định dạng"
        );
        let layout = texture_sampler_layout(device);
        // Ghép 1:1 nên lọc tuyến tính hay gần nhất cho cùng kết quả; dùng mặc định (gần nhất).
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let mut pool = Self {
            pipelines: PerSamples::default(),
            layout,
            sampler,
            format,
            output,
            transient_attachments: saves_memory(device.adapter_info().transient_saves_memory),
            book: PoolBook::new(IdlePolicy::ADR),
            gpu: Vec::new(),
            scene_release_pending: false,
            progress: Progress::new(health),
        };
        pool.ensure_pipeline(device, 1);
        pool
    }

    /// Tạo biến thể `samples` mẫu của pipeline ghép viewport nếu chưa có (WP-MSAA 3.8).
    pub(super) fn ensure_pipeline(&mut self, device: &wgpu::Device, samples: u32) {
        self.pipelines.ensure(samples, |samples| {
            create_textured_quad_pipeline(
                device,
                self.format,
                &self.layout,
                "viewport blit",
                include_str!("blit.wgsl"),
                samples,
                None,
            )
        });
    }

    /// Mô tả attachment nhiều mẫu cỡ `size` (khác 0) của pool: `TargetDesc::msaa` theo định dạng đích, thêm
    /// `TRANSIENT` khi adapter báo cờ đó tiết kiệm bộ nhớ thật. Byte tính đủ trong cả hai trường hợp (QĐ-10).
    pub(crate) fn msaa_desc(&self, size: (u32, u32)) -> TargetDesc {
        let mut desc = TargetDesc::msaa(size, self.output);
        if self.transient_attachments {
            desc.usage = desc.usage.union(TargetUsage::TRANSIENT);
        }
        desc
    }

    /// Gắn pool vào `ledger` (ngoài khung): mọi ô bị thả (đặt trước thuộc sổ cũ), hủy đăng ký cũ TRƯỚC (cùng
    /// sổ thì tên mới không bị coi là trùng), rồi đăng ký `macon.viewport_pool`. Khung sau tạo lại texture.
    /// Chủ của ô bền (`R`) đã thả nó trước (`Gpu::attach_memory`), để trả byte về đúng sổ cũ.
    pub(crate) fn attach(&mut self, ledger: &MemoryLedger) -> Result<(), CacheError> {
        debug_assert!(
            self.book.persistent(TargetOwner::Scene).is_none(),
            "R còn trong pool khi đổi sổ"
        );
        self.detach();
        let link = CacheLink::register(
            ledger,
            CacheDesc::new(VIEWPORT_POOL_NAME, CacheKind::GpuLayer),
        )?;
        self.book.attach(EngineCache::new(link));
        self.sync();
        Ok(())
    }

    /// Rời sổ đang gắn (ngoài khung): mọi ô bị thả, hủy đăng ký `macon.viewport_pool`. Sau đó pool không gắn sổ
    /// nào (như trước lần `attach` đầu) cho tới `attach` kế tiếp.
    pub(crate) fn detach(&mut self) {
        self.book.detach();
        self.sync();
    }

    /// Mở khung (`Gpu::draw_frame`); `end_frame` đóng nó đúng một lần (E-1).
    pub(crate) fn begin_frame(&mut self) {
        debug_assert!(
            !self.scene_release_pending,
            "yêu cầu thả R hoãn từ khung trước chưa xử lý"
        );
        self.book.begin_frame();
    }

    /// Cấp ô tạm cho `desc` (dùng lại ô rảnh cùng khoá đầy đủ, không có thì tạo texture) và pin nó trong
    /// `pins`. `TooLarge`: mô tả không biểu diễn được, không đổi gì.
    pub(crate) fn acquire(
        &mut self,
        device: &wgpu::Device,
        desc: TargetDesc,
        kind: TargetKind,
        pins: &mut FramePins,
    ) -> Result<PoolSlot, TooLarge> {
        let Acquired { slot, created } = self.book.acquire(desc, kind, pins)?;
        if created {
            let serial = self
                .book
                .slot(slot)
                .map(book::Slot::serial)
                .expect("ô vừa tạo có trong sổ");
            let target = self.create(device, desc, serial, kind);
            self.place(slot, target);
        }
        Ok(slot)
    }

    /// Ô bền của `R` cho cỡ `size` (3.9, mô tả `TargetDesc::scene`), gọi TRƯỚC khi pin `R` (C-18): cùng mô tả
    /// thì dùng lại; khác thì thả ô cũ rồi tạo texture mới (`created`), trừ khi `R` đang bị pin (`Deferred`).
    /// `TooLarge`: mô tả không biểu diễn được, không đổi gì.
    pub(crate) fn ensure_scene(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
        pins: &FramePins,
    ) -> Result<Ensured, TooLarge> {
        let desc = TargetDesc::scene(size, self.output);
        let ensured = self
            .book
            .ensure_persistent(TargetOwner::Scene, desc, pins)?;
        if let Ensured::Ready(Acquired {
            slot,
            created: true,
        }) = ensured
        {
            let serial = self
                .book
                .slot(slot)
                .map(book::Slot::serial)
                .expect("ô vừa tạo có trong sổ");
            let target = self.create(device, desc, serial, TargetKind::Scene);
            // Ô cũ (đổi cỡ) đã rời sổ: đối tượng của nó, kể cả nếu nằm ở chỉ số của ô mới, được thả ở đây.
            if let Some(stale) = self.gpu.get_mut(slot.0 as usize).and_then(Option::take) {
                Self::drop_target(stale);
            }
            self.place(slot, target);
            self.sync();
        }
        Ok(ensured)
    }

    /// Thả ô của `R` (máy trạng thái về Vắng). `R` đang bị pin: hoãn (`scene_release_pending`), `end_frame`
    /// thả nó sau khi nhả pin (3.8, QĐ-14).
    pub(crate) fn drop_scene(&mut self, pins: &FramePins) {
        match self.book.drop_persistent(TargetOwner::Scene, pins) {
            DropOutcome::Dropped => self.sync(),
            DropOutcome::Deferred => self.scene_release_pending = true,
            DropOutcome::Absent => {}
        }
    }

    /// Byte của ô `R` (0 khi không có). Nguồn duy nhất của byte `R` (B-1).
    pub(crate) fn scene_bytes(&self) -> u64 {
        self.book.bytes_of(TargetOwner::Scene)
    }

    /// Ô của `R`, nếu có.
    fn scene_target(&self) -> Option<&GpuTarget> {
        self.book
            .persistent(TargetOwner::Scene)
            .map(|slot| self.target(slot))
    }

    /// View của `R` (đích của pass vẽ lớp chính ở đường F); `None` khi không có.
    pub(crate) fn scene_view(&self) -> Option<&wgpu::TextureView> {
        self.scene_target().map(|target| &target.view)
    }

    /// Chép cả `R` sang `dst` (cùng cỡ, cùng định dạng, `dst` có `COPY_DST`) trong `encoder`: pass `Copy` của
    /// kế hoạch.
    pub(crate) fn copy_scene_to(&self, encoder: &mut wgpu::CommandEncoder, dst: &wgpu::Texture) {
        let Some(scene) = self.scene_target() else {
            debug_assert!(false, "chép R khi R Vắng");
            return;
        };
        encoder.copy_texture_to_texture(
            scene.texture.as_image_copy(),
            dst.as_image_copy(),
            scene.texture.size(),
        );
    }

    /// Đặt đối tượng GPU của ô vừa tạo ở chỉ số của nó.
    fn place(&mut self, slot: PoolSlot, target: GpuTarget) {
        let i = slot.0 as usize;
        if self.gpu.len() <= i {
            self.gpu.resize_with(i + 1, || None);
        }
        debug_assert!(self.gpu[i].is_none(), "ô mới đè đối tượng GPU còn sống");
        self.gpu[i] = Some(target);
    }

    /// Texture, view và bind group (nếu `SAMPLED`) cho `desc`; `kind` cho nhãn debug (và chặng tiêm lỗi của test).
    fn create(
        &self,
        device: &wgpu::Device,
        desc: TargetDesc,
        serial: u64,
        kind: TargetKind,
    ) -> GpuTarget {
        let label = match kind {
            TargetKind::Viewport => "viewport",
            TargetKind::Scene => "scene target",
            TargetKind::MsaaAttachment => "msaa attachment",
            TargetKind::Layer => "layer",
            TargetKind::EffectTransient => "effect transient",
            TargetKind::Depth => "depth",
        };
        let mut usage = wgpu::TextureUsages::empty();
        for (flag, wgpu_flag) in [
            (
                TargetUsage::ATTACHMENT,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            ),
            (TargetUsage::SAMPLED, wgpu::TextureUsages::TEXTURE_BINDING),
            (TargetUsage::COPY_SRC, wgpu::TextureUsages::COPY_SRC),
            (TargetUsage::COPY_DST, wgpu::TextureUsages::COPY_DST),
            (
                TargetUsage::TRANSIENT,
                wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
            ),
        ] {
            if desc.usage.contains(flag) {
                usage |= wgpu_flag;
            }
        }
        #[cfg_attr(not(test), allow(unused_mut))]
        let mut mips = 1;
        #[cfg(test)]
        {
            use super::frame_fault::{Stage, texture_mips};
            let stage = match kind {
                TargetKind::Viewport => Some(Stage::Viewport),
                TargetKind::Scene => Some(Stage::Scene),
                TargetKind::MsaaAttachment => Some(Stage::Attachment),
                TargetKind::Layer | TargetKind::EffectTransient | TargetKind::Depth => None,
            };
            if let Some(stage) = stage {
                mips = texture_mips(stage, device);
            }
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: desc.size.0,
                height: desc.size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: mips,
            sample_count: desc.samples,
            dimension: wgpu::TextureDimension::D2,
            format: self.texture_format(desc.format),
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = desc.usage.contains(TargetUsage::SAMPLED).then(|| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        });
        GpuTarget {
            serial,
            texture,
            view,
            bind_group,
        }
    }

    /// Bậc 1 của thang từ chối (ADR 0015 QĐ-4): thả mọi ô tạm không có trong `pins` (ô rảnh của khung trước).
    /// Trả số byte đã thả.
    pub(crate) fn release_idle(&mut self, pins: &FramePins) -> u64 {
        let freed = self.book.release_idle(pins);
        if freed > 0 {
            self.sync();
        }
        freed
    }

    /// Thả bậc ô rảnh kế tiếp khi một bước bất kỳ thiếu chỗ GPU, ở mọi mức MSAA. Thứ tự nhường: (1) attachment nhiều mẫu
    /// rảnh, (2) mọi ô rảnh khác (texture viewport của khung trước), rồi mới tới (3) `R`, do người gọi thả
    /// (`gpu/admit.rs`), và cuối cùng mới bỏ nội dung. Không bao giờ thả ô trong `pins`. Trả số byte đã thả, 0 khi hết bậc
    /// (khi đó O(1)).
    pub(crate) fn release_next_idle(&mut self, pins: &FramePins) -> u64 {
        match self.release_idle_msaa(pins) {
            0 => self.release_idle(pins),
            freed => freed,
        }
    }

    /// Tổng byte mà các lần [`TargetPool::release_next_idle`] liên tiếp sẽ thả, không thả gì (`PoolBook::idle_reclaimable`).
    pub(crate) fn idle_reclaimable(&self, pins: &FramePins) -> u64 {
        self.book.idle_reclaimable(pins)
    }

    /// Bậc 0 của thang (WP-MSAA 3.5): thả attachment nhiều mẫu rảnh, trả số byte đã thả (0: không có, không làm gì thêm).
    pub(crate) fn release_idle_msaa(&mut self, pins: &FramePins) -> u64 {
        let freed = self.book.release_idle_msaa(pins);
        if freed > 0 {
            self.sync();
        }
        freed
    }

    /// Trả đặt trước của attachment nhiều mẫu đang dùng trong khung (`PoolBook::unreserve_msaa`): nhường hạn mức lớp cho
    /// `R` mà không thả texture nào.
    pub(crate) fn unreserve_msaa(&mut self) {
        self.book.unreserve_msaa();
    }

    /// Xem [`PoolBook::hold_depth`].
    pub(crate) fn hold_depth(&mut self, size: (u32, u32)) {
        self.book.hold_depth(size);
    }

    /// Xem [`PoolBook::unhold_depth`].
    pub(crate) fn unhold_depth(&mut self, size: (u32, u32)) {
        self.book.unhold_depth(size);
    }

    /// Còn depth nào đang được giữ chỗ không.
    pub(crate) fn holds_depth(&self) -> bool {
        self.book.holds_depth()
    }

    /// Khung vừa submit: mọi ô trong `pins` chờ submit này. Gọi TRƯỚC [`TargetPool::end_frame`] của khung.
    pub(crate) fn note_submit(&mut self, pins: &FramePins) {
        let mark = self.progress.issue();
        self.book.note_submit(mark, pins);
    }

    /// Còn byte chờ GPU thì nhờ GPU báo khi xong submit gần nhất. Gọi sau `end_frame` của khung đã submit: ô của khung chỉ
    /// rời pool ở đó.
    pub(crate) fn watch(&mut self, queue: &wgpu::Queue) {
        self.progress.watch(queue, self.book.ledger());
    }

    /// Mốc của chủ sổ: ghi nhận mất device, rồi rút tiến độ GPU mà callback đã ghi. Không chạm device. Trả số byte vừa về.
    pub(crate) fn drain_progress(&mut self) -> u64 {
        self.progress.drain(self.book.ledger_mut())
    }

    /// GPU đã xong mọi việc đã submit (người gọi vừa chờ nó).
    pub(crate) fn gpu_idle(&mut self) {
        self.progress.gpu_idle(self.book.ledger_mut());
    }

    /// Hẹn bảo trì nội bộ (Q-P16): mốc vòng lặp cửa sổ phải thức để trả byte chờ GPU khi không có khung nào.
    pub(crate) fn maintenance_deadline(
        &mut self,
        queue: &wgpu::Queue,
        now: Instant,
    ) -> Option<Instant> {
        self.progress.deadline(queue, self.book.ledger_mut(), now)
    }

    /// Chạy hẹn bảo trì nếu đã tới; trả số byte vừa về.
    pub(crate) fn maintain_idle(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        now: Instant,
    ) -> u64 {
        self.progress
            .maintain_idle(device, queue, self.book.ledger_mut(), now)
    }

    /// Việc gọi khi GPU xong submit được theo dõi (vòng lặp web).
    pub(crate) fn set_gpu_done_hook(&mut self, hook: GpuDoneHook) {
        self.progress.set_hook(hook);
    }

    /// Cuối khung, sau submit (3.2, E-1): nhả `pins`, chuyển ô đã dùng sang rảnh (đặt trước được thì giữ),
    /// thả ô rảnh theo chính sách, cắt theo hạn mức, dồn ô. `now` là nguồn thời gian của host, đọc tối đa một
    /// lần và chỉ khi pool có ô tạm (P-11). Trả nợ hạn mức của pool đo trước khi nhả pin (đã trả trong cùng
    /// lần gọi, 3.8).
    pub(crate) fn end_frame(&mut self, now: impl FnOnce() -> Instant, pins: FramePins) -> FrameEnd {
        let end = self.book.end_frame(now, pins);
        if std::mem::take(&mut self.scene_release_pending) {
            // Pin đã nhả: yêu cầu thả `R` hoãn trong khung được làm ngay (3.8).
            self.book
                .drop_persistent(TargetOwner::Scene, &FramePins::EMPTY);
        }
        self.sync();
        end
    }

    /// Điểm kiểm ngoài khung (sau sự kiện app, áp lực): thả ô rảnh quá tuổi rồi cắt theo hạn mức hiện tại.
    pub(crate) fn fit_to_quota(&mut self, pins: &FramePins, now: impl FnOnce() -> Instant) {
        self.book.fit_to_quota(pins, now);
        self.sync();
    }

    /// Mốc sớm nhất một ô rảnh có thể hết tuổi (`PoolBook::idle_deadline`, O(1)). Chỉ đọc, không đụng GPU.
    pub(crate) fn idle_deadline(&self) -> Option<Instant> {
        self.book.idle_deadline()
    }

    /// `true` nếu phần giữ vượt hạn mức hiện tại, tức [`TargetPool::fit_to_quota`] sẽ thả texture. Chỉ đọc,
    /// không đụng GPU (người gọi quyết có cần khoá GPU không).
    pub(crate) fn over_quota(&self) -> bool {
        self.book.over_quota()
    }

    /// Định dạng wgpu của đích (`Gpu::set_samples` tạo biến thể pipeline hình cùng định dạng).
    pub(super) fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Định dạng wgpu của target có định dạng `format` trong pool này.
    pub(super) fn texture_format(&self, format: TargetFormat) -> wgpu::TextureFormat {
        match format {
            TargetFormat::Output { .. } => self.format,
            TargetFormat::Rgba16Float => wgpu::TextureFormat::Rgba16Float,
            TargetFormat::Depth32Float => wgpu::TextureFormat::Depth32Float,
        }
    }

    /// Coi như adapter báo cờ `TRANSIENT_ATTACHMENT` có (hay không) tiết kiệm bộ nhớ (chỉ test: adapter phần mềm
    /// luôn báo không).
    #[cfg(test)]
    pub(super) fn set_transient_attachments(&mut self, enabled: bool) {
        self.transient_attachments = enabled;
    }

    /// Coi như báo của GPU chưa tới (chỉ test).
    #[cfg(test)]
    pub(super) fn withhold_reports(&mut self, withheld: bool) {
        self.progress.withheld = withheld;
    }

    /// Số lần hẹn bảo trì đã `poll` device, và số lần báo mất device cho sổ (chỉ test).
    #[cfg(test)]
    pub(super) fn progress_counts(&self) -> (u64, u64) {
        (self.progress.polls, self.progress.losses)
    }

    /// Ô mà callback GPU xong của các submit hiện tại ghi vào (chỉ test).
    #[cfg(test)]
    pub(super) fn progress_cell(&self) -> Arc<std::sync::atomic::AtomicU64> {
        self.progress.cell()
    }

    /// Ô đang sở hữu `texture` (chỉ test): số thứ tự lần tạo và mô tả trong sổ; `None` nếu texture không của pool.
    #[cfg(test)]
    pub(super) fn slot_of(&self, texture: &wgpu::Texture) -> Option<(u64, TargetDesc)> {
        let i = self
            .gpu
            .iter()
            .position(|target| target.as_ref().is_some_and(|t| t.texture == *texture))?;
        let slot = self.book.slot(PoolSlot(i as u32))?;
        Some((slot.serial(), slot.desc))
    }

    /// Định dạng đích, số byte mỗi pixel thật: định dạng của mọi target màu trừ target mờ của backdrop.
    pub(crate) fn output(&self) -> TargetFormat {
        self.output
    }

    /// Tổng byte texture của mọi ô (theo định dạng thật và số mẫu), gồm `R`.
    pub(crate) fn bytes(&self) -> u64 {
        self.book.bytes()
    }

    /// Byte của mọi ô tạm (viewport), không gồm `R`.
    pub(crate) fn bytes_transient(&self) -> u64 {
        self.book.bytes_transient()
    }

    /// Số ô tạm loại `Viewport` (`ResourceStats::viewport_textures`).
    pub(crate) fn viewport_count(&self) -> usize {
        self.book.transient_count(TargetKind::Viewport)
    }

    /// Texture tạo cho mọi ô, tạm và bền (`FrameStats::targets_created` tính hiệu trong lần thử).
    pub(crate) fn created(&self) -> u64 {
        self.book.created()
    }

    /// Texture tạo cho ô loại `Viewport` (`ResourceStats::viewport_textures_created`).
    pub(crate) fn viewport_created(&self) -> u64 {
        self.book.viewport_created()
    }

    /// Sổ của pool (phép kiểm kế hoạch đọc nó qua `PoolState`, K11).
    pub(crate) fn book(&self) -> &PoolBook<EngineCache> {
        &self.book
    }

    fn target(&self, slot: PoolSlot) -> &GpuTarget {
        self.gpu
            .get(slot.0 as usize)
            .and_then(Option::as_ref)
            .expect("slot trỏ tới texture đã bị giải phóng")
    }

    /// View của ô `slot` (ô sống).
    pub(crate) fn view(&self, slot: PoolSlot) -> &wgpu::TextureView {
        &self.target(slot).view
    }

    /// Bind group lấy mẫu của ô `slot` (ô sống, có `SAMPLED`).
    pub(crate) fn bind_group(&self, slot: PoolSlot) -> &wgpu::BindGroup {
        self.target(slot)
            .bind_group
            .as_ref()
            .expect("ô không có SAMPLED")
    }

    /// Ghép lại mảng đối tượng GPU với mảng ô của sổ theo `serial`: thả đối tượng của ô sổ đã thả, theo chỉ
    /// số mới sau khi sổ dồn ô.
    fn sync(&mut self) {
        let mut old = std::mem::take(&mut self.gpu).into_iter().flatten();
        let mut gpu = Vec::with_capacity(self.book.slot_count());
        for i in 0..self.book.slot_count() {
            let Some(serial) = self.book.slot(PoolSlot(i as u32)).map(book::Slot::serial) else {
                gpu.push(None);
                continue;
            };
            let target = loop {
                let target = old.next().expect("ô của sổ có đối tượng GPU");
                if target.serial == serial {
                    break target;
                }
                Self::drop_target(target);
            };
            gpu.push(Some(target));
        }
        old.for_each(Self::drop_target);
        self.gpu = gpu;
    }

    /// Thả đối tượng GPU của một ô đã rời sổ (chỉ handle).
    fn drop_target(target: GpuTarget) {
        #[cfg(test)]
        super::lock::before_destroy();
        drop(target);
    }
}
