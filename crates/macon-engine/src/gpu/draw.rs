//! Vẽ một lớp: dựng instance từ display list (hình, chữ, viewport lồng nhau), gộp lượt vẽ, ghi buffer
//! và submit. Dùng chung cho bề mặt cửa sổ và vẽ offscreen.

use crate::display_list::{DisplayList, Primitive};
use crate::geometry::Color;
use crate::resource::BYTES_PER_QUAD;
use crate::text::TextSystem;

use super::batch::{BatchKind, BatchPlan, InstanceBuffers};
use super::context::Gpu;
use super::instance::{clear_value, rect_instance, write_floats};
use super::target::viewport_placement;

impl Gpu {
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
        let mut color_bytes = Vec::new();
        let mut blit_bytes = Vec::new();
        let mut viewport_slots = Vec::new();
        let mut plan = BatchPlan::default();
        let used = |rect: &Vec<u8>, glyph: &Vec<u8>, color: &Vec<u8>, blit: &Vec<u8>| {
            (rect.len() + glyph.len() + color.len() + blit.len()) as u64
        };
        for primitive in list.iter() {
            match primitive {
                Primitive::Rect(rect) => {
                    let here = used(&rect_bytes, &glyph_bytes, &color_bytes, &blit_bytes);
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
                        let here = used(&rect_bytes, &glyph_bytes, &color_bytes, &blit_bytes);
                        let room = self.headroom(here);
                        // Atlas màu mới chỉ được tạo khi còn ngân sách (cùng phép kiểm với texture viewport).
                        let color_fits = self.text.has_color_atlas()
                            || self.acct.viewport_fits(
                                self.gpu_bytes_held(),
                                here,
                                super::text_render::COLOR_ATLAS_BYTES,
                            );
                        let queued = self.text.queue_text(
                            &self.core.device,
                            &self.core.queue,
                            system,
                            text,
                            scale,
                            physical,
                            &mut glyph_bytes,
                            &mut color_bytes,
                            room,
                            color_fits,
                        );
                        self.acct.diagnostics.over_budget += queued.over_budget;
                        plan.push(BatchKind::Glyph, queued.glyphs);
                        plan.push(BatchKind::ColorGlyph, queued.color_glyphs);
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
                    let here = used(&rect_bytes, &glyph_bytes, &color_bytes, &blit_bytes);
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
                    let reserved_here =
                        used(&rect_bytes, &glyph_bytes, &color_bytes, &blit_bytes) + blit;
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
        let color_buffer = self.instance_buffers("color glyph instances", &color_bytes);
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
                    (BatchKind::ColorGlyph, _, _) => {
                        if let (Some(buffers), Some(bind_group)) =
                            (&color_buffer, self.text.color_bind_group())
                        {
                            pass.set_pipeline(&self.text.color_pipeline);
                            pass.set_bind_group(0, bind_group, &[]);
                            buffers.draw(&mut pass, range);
                        }
                    }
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
