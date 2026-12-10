//! Bề mặt wgpu: khởi tạo, resize, xoá màu và present.

use std::sync::Arc;

use winit::window::Window;

use crate::display_list::{DisplayList, Primitive};
use crate::error::Error;
use crate::geometry::Color;
use crate::resource::{Accounting, BYTES_PER_QUAD, Diagnostics, ResourceStats};
use crate::text::TextSystem;

use super::batch::{BatchKind, BatchPlan, InstanceBuffers};
use super::frame::{FrameOutcome, drawn_outcome, surface_failure_outcome};
use super::instance::{clear_value, rect_instance, write_floats};
use super::pipeline::create_rect_pipeline;
use super::recovery::{MAX_FRAME_RETRIES, recovery_after, should_retry};
use super::target::{is_drawable, viewport_placement};
use super::text_render::TextRenderer;
use super::viewport::ViewportPool;

/// Phần GPU không gắn với một bộ vẽ cụ thể: thiết bị, hàng đợi và pipeline hình. Tách riêng để một
/// thiết bị có thể phục vụ nhiều bộ vẽ về sau (xem E4_RESOURCE.md 3.5); hiện mỗi `Gpu` vẫn có một bản.
pub(crate) struct GpuCore {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    rect_pipeline: wgpu::RenderPipeline,
}

/// Một bộ vẽ: `GpuCore` cộng trạng thái RIÊNG của nó (atlas chữ, pool viewport, kế toán ngân sách).
/// Dùng chung cho bề mặt cửa sổ và vẽ offscreen.
pub(crate) struct Gpu {
    pub(crate) core: GpuCore,
    text: TextRenderer,
    viewports: ViewportPool,
    /// Đo thời gian GPU (chỉ benchmark); `None` nếu device không hỗ trợ.
    pub(crate) timer: Option<super::timer::GpuTimer>,
    pub(crate) acct: Accounting,
}

pub(crate) struct Renderer {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// Kích thước bề mặt đã cấu hình; `None` nếu chưa từng cấu hình (vd. tạo lúc đang minimized).
    configured: Option<(u32, u32)>,
    /// Khung trước đã vẽ lại vì atlas đầy mà vẫn đầy: cảnh quá lớn, ngừng thử lại.
    last_frame_overflowed: bool,
    /// Số lần liên tiếp không lấy được khung (để giới hạn vẽ lại).
    failed_frames: u32,
    gpu: Gpu,
}
impl Renderer {
    pub(crate) fn new(window: Arc<Window>) -> Result<Self, Error> {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(window)
            .map_err(|e| Error::Surface(e.to_string()))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| Error::NoAdapter(e.to_string()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .map_err(|e| Error::Device(e.to_string()))?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.remove_srgb_suffix() != *f)
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| Error::Surface("surface reports no supported formats".into()))?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        let mut renderer = Self {
            surface,
            config,
            configured: None,
            last_frame_overflowed: false,
            failed_frames: 0,
            gpu: Gpu::new(device, queue, format),
        };
        renderer.resize(size.width, size.height);
        Ok(renderer)
    }

    /// Cấu hình bề mặt theo kích thước vật lý mới; 0 (minimized) hoặc không đổi thì bỏ qua.
    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        let target = (width, height);
        if !needs_configure(self.configured, target) {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.gpu.core.device, &self.config);
        self.configured = Some(target);
    }

    /// Bề mặt đã lỗi liên tiếp tới giới hạn thử lại: vòng lặp không được tự vẽ tiếp.
    pub(crate) fn surface_stalled(&self) -> bool {
        self.failed_frames >= MAX_FRAME_RETRIES
    }

    /// Xoá bề mặt bằng `color`, vẽ `list` (dp, nhân `scale` ra pixel vật lý) rồi present. Bề mặt
    /// mất/lỗi thời thì cấu hình lại và bỏ khung này. Trả về `FrameOutcome` (`NeedsRetry` khi cần vẽ lại khung nữa:
    /// atlas glyph hết chỗ giữa khung nên khung thiếu glyph; khung sau xoá atlas và dựng lại). Chỉ
    /// thử lại một lần liên tiếp: cảnh lớn hơn cả atlas thì thiếu glyph chứ không vẽ lặp mãi.
    pub(crate) fn render(
        &mut self,
        color: Color,
        list: &DisplayList,
        text_system: &mut TextSystem,
        scale: f32,
        physical: (u32, u32),
    ) -> FrameOutcome {
        if !is_drawable(physical) {
            return FrameOutcome::Success { presented: false };
        }
        // Bề mặt có thể chưa từng được cấu hình hoặc lệch kích thước (vd. sự kiện resize đến muộn).
        self.resize(physical.0, physical.1);
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            other => {
                let recovery = recovery_after(&other, self.failed_frames);
                if recovery.reconfigure {
                    self.surface.configure(&self.gpu.core.device, &self.config);
                }
                let outcome = surface_failure_outcome(&other, self.failed_frames);
                self.failed_frames += 1;
                return outcome;
            }
        };
        self.failed_frames = 0;
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let over_before = self.gpu.acct.diagnostics.over_budget;
        let overflowed = self
            .gpu
            .draw(&view, color, list, Some(text_system), scale, physical);
        self.gpu.core.queue.present(frame);
        let retry = should_retry(self.last_frame_overflowed, overflowed);
        self.last_frame_overflowed = overflowed;
        let dropped = self.gpu.acct.diagnostics.over_budget - over_before;
        drawn_outcome(retry, overflowed, dropped)
    }
}

impl Gpu {
    pub(crate) fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self {
        let rect_pipeline = create_rect_pipeline(&device, format);
        let text = TextRenderer::new(&device, format);
        let viewports = ViewportPool::new(&device, format);
        let timer = super::timer::GpuTimer::new(&device, &queue);
        Self {
            core: GpuCore {
                device,
                queue,
                rect_pipeline,
            },
            text,
            viewports,
            timer,
            acct: Accounting::default(),
        }
    }

    /// Trả texture viewport đang rảnh cho GPU (khung trước dùng, khung này chưa cần).
    pub(crate) fn release_idle_viewports(&mut self) {
        self.viewports.release_idle();
    }

    /// Byte GPU đang giữ cố định: atlas glyph R8 + texture viewport.
    fn gpu_bytes_held(&self) -> u64 {
        super::text_render::ATLAS_BYTES + self.viewports.bytes()
    }

    /// Byte instance còn có thể thêm vào lớp hiện tại (xem `Accounting::headroom`); tính lại mỗi lần gọi
    /// nên phản ánh texture viewport vừa tạo giữa chừng.
    fn headroom(&self, used_here: u64) -> u64 {
        self.acct.headroom(self.gpu_bytes_held(), used_here)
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

    pub(crate) fn stats(&self) -> ResourceStats {
        ResourceStats {
            glyph_cache_entries: self.text.cache_entries(),
            viewport_textures: self.viewports.len(),
            viewport_textures_created: self.viewports.created(),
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
        }
    }

    /// Xoá `target` bằng `color` rồi vẽ `list` (dp, nhân `scale` ra pixel vật lý `physical`) và
    /// submit. Trả về `true` nếu atlas glyph hết chỗ trong khung này (khung thiếu glyph, cần vẽ lại).
    pub(crate) fn draw(
        &mut self,
        target: &wgpu::TextureView,
        color: Color,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
    ) -> bool {
        self.text.reset_if_overflowed();
        self.draw_layer(target, color, list, text_system, scale, physical, true);
        self.viewports.end_frame();
        self.text.overflowed()
    }

    /// Vẽ một lớp (khung chính hoặc nội dung một viewport) và submit. Viewport được vẽ vào texture
    /// riêng và submit trước, nên khi lệnh của lớp này chạy thì texture đã sẵn sàng. Atlas glyph
    /// chỉ được xoá ở đầu khung (`draw`), không ở giữa, để glyph đã xếp trong khung không bị mất.
    #[allow(clippy::too_many_arguments)]
    fn draw_layer(
        &mut self,
        target: &wgpu::TextureView,
        color: Color,
        list: &DisplayList,
        mut text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
        allow_viewports: bool,
    ) {
        let mut rect_bytes = Vec::new();
        let mut glyph_bytes = Vec::new();
        let mut blit_bytes = Vec::new();
        let mut viewport_slots = Vec::new();
        let mut plan = BatchPlan::default();
        let used = |rect: &Vec<u8>, glyph: &Vec<u8>, blit: &Vec<u8>| {
            (rect.len() + glyph.len() + blit.len()) as u64
        };
        for primitive in list.iter() {
            match primitive {
                Primitive::Rect(rect) => {
                    let here = used(&rect_bytes, &glyph_bytes, &blit_bytes);
                    if self.headroom(here) < BYTES_PER_QUAD as u64 {
                        self.acct.diagnostics.rects_dropped += 1;
                        self.acct.diagnostics.over_budget += 1;
                        continue;
                    }
                    write_floats(&rect_instance(rect, scale, physical), &mut rect_bytes);
                    plan.push(BatchKind::Rect, 1);
                }
                Primitive::Text(text) => {
                    // Gọi `draw` với `None` chỉ hợp lệ khi list không có chữ (người gọi đã kiểm).
                    if let Some(system) = text_system.as_deref_mut() {
                        let here = used(&rect_bytes, &glyph_bytes, &blit_bytes);
                        let room = self.headroom(here);
                        let queued = self.text.queue_text(
                            &self.core.queue,
                            system,
                            text,
                            scale,
                            physical,
                            &mut glyph_bytes,
                            room,
                        );
                        self.acct.diagnostics.over_budget += queued.over_budget;
                        let glyphs = queued.glyphs;
                        plan.push(BatchKind::Glyph, glyphs);
                    }
                }
                Primitive::Viewport(viewport) => {
                    if !allow_viewports {
                        continue;
                    }
                    let Some((dst, size)) = viewport_placement(
                        &viewport.rect,
                        scale,
                        self.core.device.limits().max_texture_dimension_2d,
                    ) else {
                        self.acct.diagnostics.viewports_skipped += 1;
                        continue;
                    };
                    let new_bytes = u64::from(size.0) * u64::from(size.1) * 4;
                    // Texture mới cùng tồn tại với atlas, texture khác, và instance đã dựng (của lớp
                    // này và các lớp ngoài): kiểm tổng, không kiểm riêng từng giai đoạn.
                    // Cả instance blit của chính viewport này (64 B, ghi sau khi vẽ xong viewport con)
                    // được dành chỗ TRƯỚC khi vẽ con, ở cả ngân sách GPU lẫn CPU.
                    let blit = BYTES_PER_QUAD as u64;
                    let fits = |gpu: &Self, here: u64| {
                        gpu.acct
                            .viewport_fits(gpu.gpu_bytes_held(), here, new_bytes)
                    };
                    let here = used(&rect_bytes, &glyph_bytes, &blit_bytes);
                    if !fits(self, here) {
                        // Texture rảnh của khung trước có thể đang chiếm chỗ: trả lại rồi thử lại.
                        self.release_idle_viewports();
                    }
                    if !fits(self, here) {
                        self.acct.diagnostics.viewports_skipped += 1;
                        self.acct.diagnostics.over_budget += 1;
                        continue;
                    }
                    let slot = self.viewports.acquire(&self.core.device, size);
                    let view = self.viewports.view(slot);
                    // Trong lúc vẽ lớp con, lớp này giữ instance đã dựng VÀ chỗ đã dành cho blit.
                    let reserved_here = used(&rect_bytes, &glyph_bytes, &blit_bytes) + blit;
                    self.acct.pending_instance += reserved_here;
                    self.draw_layer(
                        &view,
                        viewport.background,
                        &viewport.content,
                        text_system.as_deref_mut(),
                        scale,
                        size,
                        false,
                    );
                    self.acct.pending_instance -= reserved_here;
                    write_floats(
                        &[
                            dst.0 as f32,
                            dst.1 as f32,
                            size.0 as f32,
                            size.1 as f32,
                            0.0,
                            0.0,
                            1.0,
                            1.0,
                            1.0,
                            1.0,
                            1.0,
                            1.0,
                            physical.0 as f32,
                            physical.1 as f32,
                            0.0,
                            0.0,
                        ],
                        &mut blit_bytes,
                    );
                    viewport_slots.push(slot);
                    plan.push(BatchKind::Viewport, 1);
                }
            }
        }
        let rect_buffer = self.instance_buffers("rect instances", &rect_bytes);
        let glyph_buffer = self.instance_buffers("glyph instances", &glyph_bytes);
        let blit_buffer = self.instance_buffers("viewport instances", &blit_bytes);

        let mut encoder = self
            .core
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_value(color)),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: self.timer.as_ref().and_then(|t| t.pass_writes()),
                ..Default::default()
            });
            let mut next_viewport = 0;
            for batch in &plan.batches {
                let range = batch.first..batch.first + batch.count;
                match (batch.kind, &rect_buffer, &glyph_buffer) {
                    (BatchKind::Viewport, _, _) => {
                        let slot = viewport_slots[next_viewport];
                        next_viewport += 1;
                        if let Some(buffers) = &blit_buffer {
                            pass.set_pipeline(&self.viewports.pipeline);
                            pass.set_bind_group(0, self.viewports.bind_group(slot), &[]);
                            buffers.draw(&mut pass, range);
                        }
                    }
                    (BatchKind::Rect, Some(buffers), _) => {
                        pass.set_pipeline(&self.core.rect_pipeline);
                        buffers.draw(&mut pass, range);
                    }
                    (BatchKind::Glyph, _, Some(buffers)) => {
                        pass.set_pipeline(&self.text.pipeline);
                        pass.set_bind_group(0, &self.text.bind_group, &[]);
                        buffers.draw(&mut pass, range);
                    }
                    _ => {}
                }
            }
        }
        if let Some(timer) = &self.timer {
            timer.resolve(&mut encoder);
        }
        self.core.queue.submit([encoder.finish()]);
        if let Some(timer) = &mut self.timer {
            timer.collect(&self.core.device);
        }
    }

    /// Instance chia thành nhiều buffer, mỗi buffer không vượt `max_buffer_size` của device.
    fn instance_buffers(&self, label: &str, bytes: &[u8]) -> Option<InstanceBuffers> {
        InstanceBuffers::create(&self.core.device, &self.acct.buffers_created, label, bytes)
    }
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

    #[test]
    fn never_configured_surface_is_configured_before_first_draw() {
        assert!(needs_configure(None, (1, 1)));
        assert!(!needs_configure(None, (0, 0)));
    }
}
