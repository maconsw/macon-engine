//! Vẽ một lớp: dựng instance từ display list (hình, chữ, viewport lồng nhau), gộp lượt vẽ, ghi buffer
//! và submit. Dùng chung cho bề mặt cửa sổ và vẽ offscreen.
//!
//! Damage (ADR 0017 QĐ-8, E-D1): ở lớp chính, mỗi lệnh vừa dựng instance báo biên các quad nó phát ra
//! cho `DamageTracker` (qua `damage::quad_box`); cuối khung `Gpu::draw` tính damage so với khung trước
//! và ghi vào `FrameStats`. Chỉ báo: cách vẽ không đổi.

use crate::damage::{FrameEnv, FrameEvents, PixelBox, quad_box, rect_raster_quad};
use crate::display_list::{ClipShape, DisplayList, Primitive};
use crate::geometry::Color;
use crate::profile::add_ns;
use crate::resource::BYTES_PER_QUAD;
use crate::text::TextSystem;
use crate::time::Instant;

use super::batch::{BatchKind, BatchPlan, InstanceBuffers};
use super::clip::PixelRect;
use super::context::Gpu;
use super::instance::{clear_value, rect_instance, write_floats};
use super::target::viewport_placement;

/// Tint của instance blit viewport: màu alpha thẳng nhân vào texel premultiplied (`blit.wgsl`), trắng đục
/// là ghép nguyên. Chưa có API đặt opacity cho viewport nên là hằng; test trong crate đổi được qua
/// `set_test_blit_tint` để đo shader và blend với tint `< 1`.
const BLIT_TINT: [f32; 4] = [1.0; 4];

#[cfg(test)]
thread_local! {
    static TEST_BLIT_TINT: std::cell::Cell<[f32; 4]> = const { std::cell::Cell::new(BLIT_TINT) };
}

/// Đặt tint blit viewport cho các lần vẽ sau TRÊN LUỒNG NÀY (chỉ test); `BLIT_TINT` là giá trị gốc.
#[cfg(test)]
pub(crate) fn set_test_blit_tint(tint: [f32; 4]) {
    TEST_BLIT_TINT.with(|t| t.set(tint));
}

/// Dữ liệu instance và kế hoạch vẽ của một lớp đang được dựng.
struct LayerBuild<'a> {
    rect_bytes: Vec<u8>,
    glyph_bytes: Vec<u8>,
    /// Instance glyph màu (atlas RGBA, pipeline riêng).
    color_bytes: Vec<u8>,
    blit_bytes: Vec<u8>,
    viewport_slots: Vec<usize>,
    plan: BatchPlan,
    text_system: Option<&'a mut TextSystem>,
    scale: f32,
    physical: (u32, u32),
    allow_viewports: bool,
    /// Lớp chính ở mức đo có bộ đếm: báo biên quad cho `Gpu::damage`. Nội dung viewport không ghi
    /// (viewport là khối nguyên, ADR 0017 QĐ-10).
    records_damage: bool,
}

impl LayerBuild<'_> {
    /// Byte instance đã dựng trong lớp này.
    fn used(&self) -> u64 {
        (self.rect_bytes.len()
            + self.glyph_bytes.len()
            + self.color_bytes.len()
            + self.blit_bytes.len()) as u64
    }
}

impl Gpu {
    /// Xoá `target` bằng `color` rồi vẽ `list` (dp, nhân `scale` ra pixel vật lý `physical`) và
    /// submit. Trả về `true` nếu atlas glyph hết chỗ trong khung này (khung thiếu glyph, cần vẽ lại).
    ///
    /// Profiler (QĐ-14): bộ đếm cộng vào `self.work` của lần thử đang chạy; ở mức `Timings` trở lên,
    /// `encode_ns` nhận thời gian cả lời gọi trừ phần `upload_ns` phát sinh trong nó.
    pub(crate) fn draw(
        &mut self,
        target: &wgpu::TextureView,
        color: Color,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
    ) -> bool {
        let started = self.times().then(Instant::now);
        let upload_before = self.work.upload_ns.unwrap_or(0);
        let atlas_reset = self.text.reset_if_overflowed();
        // Mức `Off`: không ghi và không tính gì cho damage (kể cả biên quad, xem `record_leaf`).
        let tracking = self.attempt_level.counts();
        let drops_before = if tracking {
            let text_identity = text_system.as_deref().map(TextSystem::identity);
            self.damage
                .begin(FrameEnv::new(physical, scale, color, text_identity));
            self.drop_mark()
        } else {
            // Không ghi ở mức `Off`: bản ghi cũ sẽ lệch, nên bỏ hẳn (khung ghi kế tiếp là toàn khung).
            self.damage.forget();
            0
        };
        self.draw_layer(target, color, list, text_system, scale, physical, true);
        self.viewports.end_frame();
        if tracking {
            let events = FrameEvents {
                atlas: atlas_reset || self.text.overflowed(),
                dropped: self.drop_mark() != drops_before,
            };
            let damage = self.damage.finish(list, events);
            self.work.add_damage(
                damage.full.is_some(),
                damage.rects.len(),
                damage.px,
                damage.px_merged,
                damage.duplicate_keys,
            );
            #[cfg(test)]
            {
                self.last_damage = damage;
            }
        }
        if let Some(started) = started {
            let upload = self
                .work
                .upload_ns
                .unwrap_or(0)
                .saturating_sub(upload_before);
            let total = started.elapsed();
            add_ns(
                &mut self.work.encode_ns,
                total.saturating_sub(std::time::Duration::from_nanos(upload)),
            );
        }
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
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
        allow_viewports: bool,
    ) {
        let mut build = LayerBuild {
            rect_bytes: Vec::new(),
            glyph_bytes: Vec::new(),
            color_bytes: Vec::new(),
            blit_bytes: Vec::new(),
            viewport_slots: Vec::new(),
            plan: BatchPlan::default(),
            text_system,
            scale,
            physical,
            allow_viewports,
            records_damage: allow_viewports && self.attempt_level.counts(),
        };
        self.add_list(&mut build, list, PixelRect::full(physical));
        let LayerBuild {
            rect_bytes,
            glyph_bytes,
            color_bytes,
            blit_bytes,
            viewport_slots,
            plan,
            ..
        } = build;
        self.work.passes += 1;
        self.work.batches += plan.batches.len() as u64;
        self.work.instance_bytes +=
            (rect_bytes.len() + glyph_bytes.len() + color_bytes.len() + blit_bytes.len()) as u64;
        let (rect_buffer, glyph_buffer, color_buffer, blit_buffer) = self.timed(
            |work| &mut work.upload_ns,
            |gpu| {
                (
                    gpu.instance_buffers("rect instances", &rect_bytes),
                    gpu.instance_buffers("glyph instances", &glyph_bytes),
                    gpu.instance_buffers("color glyph instances", &color_bytes),
                    gpu.instance_buffers("viewport instances", &blit_bytes),
                )
            },
        );
        let timed_pass = self.next_timed_pass();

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
                timestamp_writes: self.pass_timestamps(timed_pass),
                ..Default::default()
            });
            let mut next_viewport = 0;
            for batch in &plan.batches {
                let range = batch.first..batch.first + batch.count;
                let (x, y, width, height) = batch.scissor.scissor();
                pass.set_scissor_rect(x, y, width, height);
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

    /// Báo một lệnh rời (hình, chữ, viewport) cho damage, với biên quad đã cắt theo clip (`None`: lệnh
    /// không phát quad nào). Biên `ink` chỉ được tính khi đang ghi damage (không ở mức `Off`, không trong
    /// nội dung viewport hay nhánh segment dùng lại).
    fn record_leaf(&mut self, build: &LayerBuild<'_>, ink: impl FnOnce() -> Option<PixelBox>) {
        if build.records_damage {
            self.damage.leaf(ink());
        }
    }

    /// Thêm các lệnh của `list` vào `build`, mỗi lệnh bị cắt bởi `clip` (giao của mọi clip cha, đã
    /// nằm trong đích). Nhóm clip và segment đệ quy (nhóm clip với vùng giao nhỏ hơn), viewport vẽ lớp con
    /// qua `draw_layer`: độ sâu đệ quy không quá độ sâu của list, mà list luôn có độ sâu `<=`
    /// [`MAX_SEGMENT_DEPTH`](crate::display_list::MAX_SEGMENT_DEPTH) (kẹp lúc dựng, không kiểm ở đây).
    fn add_list(&mut self, build: &mut LayerBuild<'_>, list: &DisplayList, clip: PixelRect) {
        #[cfg(test)]
        crate::damage::stack_probe::note();
        // Lệnh lồng bị kẹp khỏi list này lúc dựng (sâu hơn trần): không còn gì để vẽ, chỉ đếm, mỗi lần vẽ.
        self.acct.diagnostics.nested_too_deep += list.too_deep() as u64;
        for primitive in list.iter() {
            self.work.primitives += 1;
            match primitive {
                Primitive::Rect(rect) => {
                    let here = build.used();
                    if self.headroom(here) < BYTES_PER_QUAD as u64 {
                        self.acct.diagnostics.rects_dropped += 1;
                        self.acct.diagnostics.over_budget += 1;
                        self.record_leaf(build, || None);
                        continue;
                    }
                    let instance = rect_instance(rect, build.scale, build.physical);
                    write_floats(&instance, &mut build.rect_bytes);
                    build.plan.push(BatchKind::Rect, 1, clip);
                    self.record_leaf(build, || {
                        let quad = [instance[0], instance[1], instance[2], instance[3]];
                        quad_box(rect_raster_quad(quad), clip.pixel_box())
                    });
                }
                Primitive::Text(text) => {
                    // Gọi `draw` với `None` chỉ hợp lệ khi list không có chữ (người gọi đã kiểm).
                    let here = build.used();
                    if let Some(system) = build.text_system.as_deref_mut() {
                        let room = self.headroom_split(here);
                        // Atlas màu mới chỉ được tạo khi còn ngân sách (cùng phép kiểm với texture viewport).
                        let color_fits = self.color_atlas_fits(here);
                        let queued = self.text.queue_text(
                            &self.core.device,
                            &self.core.queue,
                            system,
                            text,
                            build.scale,
                            build.physical,
                            &mut build.glyph_bytes,
                            &mut build.color_bytes,
                            room,
                            color_fits,
                            build.records_damage,
                        );
                        self.acct.diagnostics.over_budget += queued.over_budget;
                        build.plan.push(BatchKind::Glyph, queued.glyphs, clip);
                        build
                            .plan
                            .push(BatchKind::ColorGlyph, queued.color_glyphs, clip);
                        self.record_leaf(build, || {
                            queued.ink.and_then(|ink| ink.intersect(clip.pixel_box()))
                        });
                    } else {
                        self.record_leaf(build, || None);
                    }
                }
                Primitive::Viewport(viewport) => {
                    if !build.allow_viewports {
                        // Viewport lồng trong viewport: bỏ qua (chỉ một tầng) nhưng đếm, để không bỏ im lặng
                        // (ADR 0017 QĐ-10).
                        self.acct.diagnostics.viewports_skipped += 1;
                        continue;
                    }
                    let Some((dst, size)) = viewport_placement(
                        &viewport.rect,
                        build.scale,
                        self.core.device.limits().max_texture_dimension_2d,
                    ) else {
                        self.acct.diagnostics.viewports_skipped += 1;
                        self.record_leaf(build, || None);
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
                    let here = build.used();
                    if !fits(self, here) {
                        // Texture rảnh của khung trước có thể đang chiếm chỗ: trả lại rồi thử lại.
                        self.release_idle_viewports();
                    }
                    if !fits(self, here) {
                        self.acct.diagnostics.viewports_skipped += 1;
                        self.acct.diagnostics.over_budget += 1;
                        self.record_leaf(build, || None);
                        continue;
                    }
                    let slot = self.viewports.acquire(&self.core.device, size);
                    let view = self.viewports.view(slot);
                    // Trong lúc vẽ lớp con, lớp này giữ instance đã dựng VÀ chỗ đã dành cho blit.
                    let reserved_here = build.used() + blit;
                    self.acct.pending_instance += reserved_here;
                    self.draw_layer(
                        &view,
                        viewport.background,
                        &viewport.content,
                        build.text_system.as_deref_mut(),
                        build.scale,
                        size,
                        false,
                    );
                    self.acct.pending_instance -= reserved_here;
                    let quad = [dst.0 as f32, dst.1 as f32, size.0 as f32, size.1 as f32];
                    #[cfg(not(test))]
                    let [tr, tg, tb, ta] = BLIT_TINT;
                    #[cfg(test)]
                    let [tr, tg, tb, ta] = TEST_BLIT_TINT.with(std::cell::Cell::get);
                    write_floats(
                        &[
                            quad[0],
                            quad[1],
                            quad[2],
                            quad[3],
                            0.0,
                            0.0,
                            1.0,
                            1.0,
                            tr,
                            tg,
                            tb,
                            ta,
                            build.physical.0 as f32,
                            build.physical.1 as f32,
                            0.0,
                            0.0,
                        ],
                        &mut build.blit_bytes,
                    );
                    build.viewport_slots.push(slot);
                    build.plan.push(BatchKind::Viewport, 1, clip);
                    self.record_leaf(build, || quad_box(quad, clip.pixel_box()));
                }
                Primitive::Clip(group) => match group.shape() {
                    ClipShape::Rect(rect) => {
                        if build.records_damage {
                            self.damage.clip_group();
                        }
                        // Giao rỗng: cả nhóm không nhìn thấy, bỏ luôn (không dựng chữ/viewport).
                        if let Some(inner) = clip.intersect(PixelRect::from_clip(rect, build.scale))
                        {
                            self.add_list(build, group.content(), inner);
                        }
                    }
                },
                // Segment vẽ đúng như nội dung đặt tại chỗ: cùng clip, cùng thứ tự.
                Primitive::Segment(segment) => {
                    if !build.records_damage {
                        self.add_list(build, segment.content(), clip);
                    } else if self.damage.enter(segment, clip.pixel_box()) {
                        self.add_list(build, segment.content(), clip);
                        self.damage.leave();
                    } else {
                        // Nhánh không đổi: bản ghi khung trước được dùng lại nguyên, vẽ mà không ghi.
                        build.records_damage = false;
                        self.add_list(build, segment.content(), clip);
                        build.records_damage = true;
                    }
                }
            }
        }
    }

    /// Instance chia thành nhiều buffer, mỗi buffer không vượt `max_buffer_size` của device.
    fn instance_buffers(&self, label: &str, bytes: &[u8]) -> Option<InstanceBuffers> {
        InstanceBuffers::create(&self.core.device, &self.acct.buffers_created, label, bytes)
    }
}
