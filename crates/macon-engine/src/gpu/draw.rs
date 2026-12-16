//! Vẽ một lớp: dựng instance từ display list (hình, chữ, viewport lồng nhau), gộp lượt vẽ, ghi buffer
//! và submit. Dùng chung cho bề mặt cửa sổ và vẽ offscreen.
//!
//! Damage (ADR 0017 QĐ-8, E-D1): ở lớp chính, mỗi lệnh vừa dựng instance báo biên các quad nó phát ra
//! cho `DamageTracker` (qua `damage::quad_box`); sau khi dựng, `Gpu::draw_frame` tính damage so với khung
//! trước và ghi vào `FrameStats`.
//!
//! Hình tô gradient (WP-GRAD) đi pipeline riêng (`BatchKind::PaintRect`) với buffer paint của lớp
//! (`gpu/paint.rs`); không vẽ được thì tô `fill` như hình màu đặc và đếm `effects_skipped`
//! (`Gpu::add_gradient_rect`).
//!
//! Hình có bóng (WP-SHADOW) vẽ theo thứ tự bóng ngoài → hình → bóng trong, cùng scissor; bóng đi pipeline
//! riêng (`BatchKind::Shadow`, `gpu/shadow.rs`). Ngân sách không đủ cho hình cùng các bóng thì bỏ mọi bóng của
//! hình và đếm `effects_skipped`; sau đó hình đi đường của hình không bóng: chỉ được vẽ khi ngân sách còn đủ cho
//! quad của nó, không đủ thì cũng bị bỏ (`rects_dropped`, `over_budget`) (`Gpu::add_shadowed_rect`). Hình ngoài
//! miền số của bóng (`±2^15` px, rộng/cao `<= 2^15` px) thì bóng bị bỏ và đếm `effects_skipped`, hình vẫn đi
//! đường thường.
//!
//! Một khung đi theo thứ tự: dựng instance (`build_layer`) → damage → chọn đường (bộ vẽ có `R`, ADR 0017
//! QĐ-9.2; E-D3) → encode (`encode_layer`) lên đích (D) hoặc lên `R` rồi chép `R` sang đích (F) → submit.

use crate::damage::{FrameEnv, FrameEvents, PixelBox, quad_box, rect_raster_quad};
use crate::display_list::{ClipShape, DisplayList, Primitive, RectPrimitive};
use crate::geometry::Color;
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::Paint;
use crate::profile::{DirectReason, add_ns};
use crate::resource::{Accounting, Admission, BYTES_PER_QUAD, Demand};
use crate::text::TextSystem;
use crate::time::Instant;

use super::admit::{Admit, Item};
use super::batch::{BatchKind, BatchPlan, InstanceBuffers};
use super::clip::PixelRect;
use super::context::Gpu;
use super::instance::{clear_value, rect_instance, rect_instance_filled, write_floats};
use super::paint::{
    EncodedPaint, PaintFallback, PaintLayer, encode, exceeds_frame_cap, paint_instance, write_words,
};
use super::retained::policy::{Decision, FrameDamage, FrameInput, PathCaps, SceneBudget};
use super::shadow::{
    BYTES_PER_SHADOW, ShadowKind, clip_quad, effect_chain_bounds, plan_shadow, shadow_instance,
};
use super::target::viewport_placement;
use super::viewport::ViewportPool;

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
    /// Instance hình tô gradient (pipeline `paint_rect`).
    paint_rect_bytes: Vec<u8>,
    /// Buffer paint của lớp (dữ liệu gradient, dedupe trong lớp).
    paint: PaintLayer,
    /// Instance bóng (pipeline `shadow`, 96 B mỗi bóng).
    shadow_bytes: Vec<u8>,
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
    /// `R` có đang giữ lúc bắt đầu khung không (đọc MỘT lần mỗi khung ở `draw_frame`). `false` ⇒ `R` vắng
    /// suốt lúc dựng (chỉ bộ chọn, sau khi dựng, mới cấp `R`): mỗi bước kiểm chỗ như trước E-D3, không đọc
    /// `R`, không gọi phép nhận chỗ đầy đủ (`gpu/admit.rs`).
    scene_live: bool,
}

impl LayerBuild<'_> {
    /// Có đi phép nhận chỗ đầy đủ không (`scene_live`; dưới đột biến `AdmitEachPrimitive` luôn có).
    #[inline]
    fn live(&self) -> bool {
        #[cfg(test)]
        if super::retained::policy::mutated(super::retained::policy::Mutation::AdmitEachPrimitive) {
            return true;
        }
        self.scene_live
    }

    /// Byte instance đã dựng trong lớp này (gồm buffer paint và instance bóng).
    fn used(&self) -> u64 {
        (self.rect_bytes.len()
            + self.paint_rect_bytes.len()
            + self.paint.bytes.len()
            + self.shadow_bytes.len()
            + self.glyph_bytes.len()
            + self.color_bytes.len()
            + self.blit_bytes.len()) as u64
    }
}

/// Lớp đã dựng xong (instance và kế hoạch vẽ), chờ encode.
struct BuiltLayer {
    rect_bytes: Vec<u8>,
    paint_rect_bytes: Vec<u8>,
    paint: PaintLayer,
    shadow_bytes: Vec<u8>,
    glyph_bytes: Vec<u8>,
    color_bytes: Vec<u8>,
    blit_bytes: Vec<u8>,
    viewport_slots: Vec<usize>,
    plan: BatchPlan,
}

impl BuiltLayer {
    /// Byte instance của lớp, gồm buffer paint và instance bóng (bản CPU và buffer GPU cùng cỡ).
    fn used(&self) -> u64 {
        (self.rect_bytes.len()
            + self.paint_rect_bytes.len()
            + self.paint.bytes.len()
            + self.shadow_bytes.len()
            + self.glyph_bytes.len()
            + self.color_bytes.len()
            + self.blit_bytes.len()) as u64
    }
}

/// Trần cứng và phép đuổi của bộ vẽ khi cấp `R` (`SceneBudget`; sổ cái và texture do `Retained` tự giữ,
/// nên `reserve`/`release`/`drop_texture` ở đây không được gọi). Phần giữ tính lại sau mỗi lần đuổi.
struct SceneRoom<'a> {
    acct: &'a Accounting,
    viewports: &'a mut ViewportPool,
    /// Phần giữ không gồm `R` lẫn texture viewport.
    rest: u64,
    /// Byte instance của lớp chính vừa dựng.
    live: u64,
}

impl SceneBudget for SceneRoom<'_> {
    fn hard_fits(&mut self, bytes: u64) -> bool {
        // Cùng phép tính với phép nhận chỗ (`Accounting::admission`); `R` chưa có nên không có gì để thả.
        let held = self.rest.saturating_add(self.viewports.bytes());
        let demand = Demand {
            gpu: bytes,
            instance: 0,
        };
        self.acct.admission(held, 0, self.live, demand) == Admission::Fits
    }

    fn reserve(&mut self, _bytes: u64) -> bool {
        true
    }

    fn release(&mut self, _bytes: u64) {}

    fn drop_texture(&mut self) {}

    fn evict_idle(&mut self) {
        // Texture viewport chưa dùng trong khung này (ADR 0015 QĐ-4 bậc 1: pool rảnh trước `R`).
        self.viewports.release_idle();
    }
}

impl Gpu {
    /// Xoá `target` bằng `color` rồi vẽ `list` (dp, nhân `scale` ra pixel vật lý `physical`) và
    /// submit, luôn theo đường D (bộ vẽ cửa sổ: không có `R`). Trả về `true` nếu atlas glyph hết chỗ
    /// trong khung này (khung thiếu glyph, cần vẽ lại).
    pub(crate) fn draw(
        &mut self,
        target: &wgpu::TextureView,
        color: Color,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
    ) -> bool {
        self.draw_frame(target, None, color, list, text_system, scale, physical)
    }

    /// Như [`Gpu::draw`]; `output` là texture của `target` khi bộ vẽ có `R` (bật
    /// `OffscreenConfig::with_retained_target`, texture có `COPY_DST`). Khi đó khung đi qua máy trạng
    /// thái của `R` (ADR 0017 QĐ-9.1, QĐ-9.2): dựng instance, tính damage, chọn đường, rồi vẽ thẳng lên
    /// `target` (D) hoặc vẽ toàn khung lên `R` và chép `R` sang `output` trong cùng lần submit (F).
    /// `output = None`: luôn D, như trước E-D3.
    ///
    /// Profiler (QĐ-14): bộ đếm cộng vào `self.work` của lần thử đang chạy; ở mức `Timings` trở lên,
    /// `encode_ns` nhận thời gian cả lời gọi trừ phần `upload_ns` phát sinh trong nó.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_frame(
        &mut self,
        target: &wgpu::TextureView,
        output: Option<&wgpu::Texture>,
        color: Color,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
    ) -> bool {
        let started = self.times().then(Instant::now);
        let upload_before = self.work.upload_ns.unwrap_or(0);
        let atlas_reset = self.text.reset_if_overflowed();
        let retained = output.is_some();
        if retained {
            // Sự kiện đầu khung qua điểm duy nhất (`scene_events`; lần thử offscreen đã gọi trước các đường trả
            // sớm, gọi lại ở đây chỉ bắt sự kiện xảy ra sau đó), rồi cờ và đổi cỡ.
            self.scene_events();
            self.retained.begin_frame(physical);
        }
        // Mức `Off`: không ghi và không tính gì cho damage (kể cả biên quad, xem `record_leaf`).
        let tracking = self.attempt_level.counts();
        if tracking {
            let text_identity = text_system.as_deref().map(TextSystem::identity);
            self.damage
                .begin(FrameEnv::new(physical, scale, color, text_identity));
        } else {
            // Không ghi ở mức `Off`: bản ghi cũ sẽ lệch, nên bỏ hẳn (khung ghi kế tiếp là toàn khung).
            self.damage.forget();
        }
        // Trần stop gradient tính cho cả khung (mọi lớp: lớp chính và nội dung viewport).
        self.paint.begin_frame();
        // Bóng đã vẽ: lần vẽ lại của cùng lần thử (atlas glyph đầy) chỉ đếm lần vẽ sau, như `effects_skipped`.
        self.work.shadows = 0;
        let watch_drops = tracking || retained;
        let drops_before = if watch_drops { self.drop_mark() } else { 0 };
        // Đọc `R` MỘT lần mỗi khung, sau `begin_frame` (có thể vừa bỏ `R`). Không có `output` (cửa sổ, cờ
        // tắt) thì `R` không bao giờ có: không đọc.
        debug_assert!(
            retained || self.retained.bytes() == 0,
            "R còn giữ khi không có output"
        );
        let scene_live = retained && self.holds_scene();
        let built = self.build_layer(list, text_system, scale, physical, true, scene_live);
        // Primitive chỉ bị bỏ và atlas chỉ đầy khi dựng instance, nên sự kiện đã đủ ở đây.
        let events = FrameEvents {
            atlas: atlas_reset || self.text.overflowed(),
            dropped: watch_drops && self.drop_mark() != drops_before,
        };
        let total = u64::from(physical.0) * u64::from(physical.1);
        // Không biết damage (mức `Off`) hoặc kích hoạt toàn khung: `a = 1`.
        let mut frame_damage = FrameDamage::full(total);
        if tracking {
            let damage = self.damage.finish(list, events);
            self.work.add_damage(
                damage.full.is_some(),
                damage.rects.len(),
                damage.px,
                damage.px_merged,
                damage.duplicate_keys,
            );
            if damage.full.is_none() {
                frame_damage = FrameDamage {
                    full: false,
                    px: damage.px_merged,
                    total,
                };
            }
            #[cfg(test)]
            {
                self.last_damage = damage;
            }
        }
        let decision = if retained {
            self.choose_path(frame_damage, built.used())
        } else {
            Decision::direct(DirectReason::Disabled)
        };
        self.work.render_path = Some(decision.path);
        self.work.direct_reason = decision.reason;
        self.work.damage_fraction = frame_damage.fraction();
        let scene = if decision.writes_scene() {
            self.retained.view().cloned()
        } else {
            None
        };
        let mut encoder = self.encode_layer(scene.as_ref().unwrap_or(target), color, built);
        if decision.copy
            && let Some(output) = output
        {
            self.retained.copy_to(&mut encoder, output);
        }
        self.submit_layer(encoder);
        if retained {
            // `R` thiếu nội dung khi khung này bỏ primitive hoặc atlas đầy GIỮA khung (glyph thiếu). Atlas đã
            // xoá ở ĐẦU khung (`atlas_reset`, lần vẽ lại) không làm thiếu gì: khung vẽ đủ lên `R`.
            self.retained
                .record(decision, events.dropped || self.text.overflowed());
        }
        self.viewports.end_frame();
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

    /// Chọn đường cho khung (bộ vẽ có `R`), sau khi dựng instance (`live` byte) và tính damage.
    ///
    /// Kiểm cuối qua phép nhận chỗ (trước khi encode tạo buffer instance GPU): tổng (phần giữ + `R` +
    /// instance vừa dựng) vượt `ResourceBudget` thì thả `R`. Mỗi bước dựng đã xin chỗ có tính `R`, nên đây
    /// chỉ là lưới an toàn.
    fn choose_path(&mut self, damage: FrameDamage, live: u64) -> Decision {
        #[cfg(test)]
        if self.textures.device_lost()
            && super::retained::policy::mutated(
                super::retained::policy::Mutation::PanicBeforeSelect,
            )
        {
            panic!(
                "Failed to get mapped range for buffer created with mapped_at_creation \
                 (đột biến PanicBeforeSelect)"
            );
        }
        self.admit(Item::Frame, live, Demand::default());
        let rest = self
            .held_without_scene()
            .saturating_sub(self.viewports.bytes());
        let mut room = SceneRoom {
            acct: &self.acct,
            viewports: &mut self.viewports,
            rest,
            live,
        };
        let input = FrameInput {
            damage,
            // Engine chưa có MSAA (QĐ-10); E-D3a chưa có đường P, C.
            msaa: false,
            caps: PathCaps::default(),
        };
        self.retained.select(&self.core.device, input, &mut room)
    }

    /// Vẽ nội dung một viewport vào texture của nó và submit (trước lớp chứa nó, nên khi lệnh của lớp
    /// đó chạy thì texture đã sẵn sàng). Atlas glyph chỉ được xoá ở đầu khung (`draw_frame`), không ở
    /// giữa, để glyph đã xếp trong khung không bị mất.
    #[allow(clippy::too_many_arguments)]
    fn draw_layer(
        &mut self,
        target: &wgpu::TextureView,
        color: Color,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
        scene_live: bool,
    ) {
        let built = self.build_layer(list, text_system, scale, physical, false, scene_live);
        let encoder = self.encode_layer(target, color, built);
        self.submit_layer(encoder);
    }

    /// Dựng instance và kế hoạch vẽ của một lớp (khung chính khi `allow_viewports`, hoặc nội dung một
    /// viewport). Viewport con được vẽ và submit ngay trong lúc dựng. `scene_live`: xem
    /// `LayerBuild::scene_live`.
    #[allow(clippy::too_many_arguments)]
    fn build_layer(
        &mut self,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
        allow_viewports: bool,
        scene_live: bool,
    ) -> BuiltLayer {
        let mut build = LayerBuild {
            rect_bytes: Vec::new(),
            paint_rect_bytes: Vec::new(),
            paint: PaintLayer::default(),
            shadow_bytes: Vec::new(),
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
            scene_live,
        };
        self.add_list(&mut build, list, PixelRect::full(physical));
        let LayerBuild {
            rect_bytes,
            paint_rect_bytes,
            paint,
            shadow_bytes,
            glyph_bytes,
            color_bytes,
            blit_bytes,
            viewport_slots,
            plan,
            ..
        } = build;
        BuiltLayer {
            rect_bytes,
            paint_rect_bytes,
            paint,
            shadow_bytes,
            glyph_bytes,
            color_bytes,
            blit_bytes,
            viewport_slots,
            plan,
        }
    }

    /// Ghi buffer instance của `built` và encode một render pass xoá `target` bằng `color` rồi vẽ lớp. Trả
    /// encoder chưa submit (người gọi có thể thêm lệnh chép, vd. `R` → đích).
    fn encode_layer(
        &mut self,
        target: &wgpu::TextureView,
        color: Color,
        built: BuiltLayer,
    ) -> wgpu::CommandEncoder {
        let BuiltLayer {
            rect_bytes,
            paint_rect_bytes,
            paint,
            shadow_bytes,
            glyph_bytes,
            color_bytes,
            blit_bytes,
            viewport_slots,
            plan,
        } = built;
        self.work.passes += 1;
        self.work.batches += plan.batches.len() as u64;
        self.work.instance_bytes += (rect_bytes.len()
            + paint_rect_bytes.len()
            + paint.bytes.len()
            + shadow_bytes.len()
            + glyph_bytes.len()
            + color_bytes.len()
            + blit_bytes.len()) as u64;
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
        // Lớp không có gradient: không buffer, không bind group (hai `Vec` rỗng, không gọi gì).
        let (paint_rect_buffer, paint_group) = if paint.bytes.is_empty() {
            (None, None)
        } else {
            self.timed(
                |work| &mut work.upload_ns,
                |gpu| {
                    (
                        gpu.instance_buffers("paint rect instances", &paint_rect_bytes),
                        gpu.paint_bind_group(&paint.bytes),
                    )
                },
            )
        };
        // Lớp không có bóng: không buffer (`InstanceBuffers::create` trả `None` cho `Vec` rỗng, không đếm).
        let shadow_buffer = if shadow_bytes.is_empty() {
            None
        } else {
            self.timed(
                |work| &mut work.upload_ns,
                |gpu| {
                    InstanceBuffers::create(
                        &gpu.core.device,
                        &gpu.acct.buffers_created,
                        "shadow instances",
                        &shadow_bytes,
                        BYTES_PER_SHADOW,
                    )
                },
            )
        };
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
                    (BatchKind::PaintRect, _, _) => {
                        if let (Some(buffers), Some(group), Some(paint)) =
                            (&paint_rect_buffer, &paint_group, self.paint.pipeline())
                        {
                            pass.set_pipeline(&paint.pipeline);
                            pass.set_bind_group(0, group, &[]);
                            buffers.draw(&mut pass, range);
                        }
                    }
                    (BatchKind::Shadow, _, _) => {
                        if let (Some(buffers), Some(pipeline)) =
                            (&shadow_buffer, self.shadow.pipeline())
                        {
                            pass.set_pipeline(pipeline);
                            buffers.draw(&mut pass, range);
                        }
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
        encoder
    }

    /// Resolve timer đồng bộ cũ (nếu bật) và submit `encoder` qua `Gpu::submit_frame`.
    fn submit_layer(&mut self, mut encoder: wgpu::CommandEncoder) {
        if let Some(timer) = &self.timer {
            timer.resolve(&mut encoder);
        }
        self.submit_frame(encoder);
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
                    if rect.shadow.is_some() || rect.inner_shadow.is_some() {
                        self.add_shadowed_rect(build, rect, clip);
                    } else {
                        let quad = self.add_rect_shape(build, rect, clip);
                        self.record_leaf(build, || {
                            quad.and_then(|q| quad_box(rect_raster_quad(q), clip.pixel_box()))
                        });
                    }
                }
                Primitive::Text(text) => {
                    // Gọi `draw` với `None` chỉ hợp lệ khi list không có chữ (người gọi đã kiểm).
                    let here = build.used();
                    let live = build.live();
                    if let Some(system) = build.text_system.as_deref_mut() {
                        // Mỗi glyph và atlas màu (nếu cần tạo) xin chỗ trong phiên này; `R` vắng thì phiên
                        // không đọc `R` và mỗi glyph chỉ so với chỗ tính một lần ở đây.
                        let held = self.held_without_scene();
                        let mut admit = if live {
                            Admit::new(&self.acct, &mut self.retained, held, here)
                        } else {
                            Admit::absent(&self.acct, &mut self.retained, held, here)
                        };
                        let queued = self.text.queue_text(
                            &self.core.device,
                            &self.core.queue,
                            system,
                            text,
                            build.scale,
                            build.physical,
                            &mut build.glyph_bytes,
                            &mut build.color_bytes,
                            &mut admit,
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
                    // Texture mới cùng tồn tại với atlas, texture khác, `R` và instance đã dựng (của lớp
                    // này và các lớp ngoài): kiểm tổng, không kiểm riêng từng giai đoạn.
                    // Cả instance blit của chính viewport này (64 B, ghi sau khi vẽ xong viewport con)
                    // được dành chỗ TRƯỚC khi vẽ con, ở cả ngân sách GPU lẫn CPU.
                    let blit = BYTES_PER_QUAD as u64;
                    let demand = Demand {
                        gpu: new_bytes,
                        instance: blit,
                    };
                    let here = build.used();
                    let fits = if build.live() {
                        let held = self.held_without_scene();
                        let scene = super::admit::scene_bytes(&self.retained);
                        if self.acct.admission(held, scene, here, demand) != Admission::Fits {
                            // Thang ADR 0015 QĐ-4: texture rảnh của khung trước trả lại TRƯỚC khi thả `R`.
                            self.release_idle_viewports();
                        }
                        // Chỉ vừa khi không có `R` ⇒ `R` bị thả TRƯỚC khi tạo texture.
                        self.admit(Item::Viewport, here, demand)
                    } else {
                        // `R` vắng: như trước E-D3 (texture rảnh của khung trước trả lại rồi thử lại).
                        let fits =
                            |gpu: &Self| gpu.acct.fits(gpu.held_without_scene(), here, demand);
                        fits(self) || {
                            self.release_idle_viewports();
                            fits(self)
                        }
                    };
                    if !fits {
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
                        build.scene_live,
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

    /// Có chỗ cho `bytes` byte instance mới ở lớp `build` (đã dựng `here` byte) không: phép nhận chỗ đầy đủ
    /// khi `R` sống (có thể thả `R`), phép kiểm trước E-D3 khi `R` vắng (không đọc `R`).
    #[inline]
    fn instance_fits(&mut self, build: &LayerBuild<'_>, here: u64, bytes: u64) -> bool {
        if build.live() {
            self.admit(Item::Rect, here, Demand::instance(bytes))
        } else {
            self.acct.headroom(self.held_without_scene(), here) >= bytes
        }
    }

    /// Ghi hình `rect` (tô màu đặc, hoặc gradient qua [`Gpu::add_gradient_rect`]), chưa báo damage. Trả quad
    /// instance `[x, y, rộng, cao]` của hình đã ghi; `None` nếu hình bị bỏ vì ngân sách (`rects_dropped`,
    /// `over_budget`).
    fn add_rect_shape(
        &mut self,
        build: &mut LayerBuild<'_>,
        rect: &RectPrimitive,
        clip: PixelRect,
    ) -> Option<[f32; 4]> {
        let paint = rect.paint.as_deref();
        if let Some(gradient) = paint.and_then(|p| encode(p, build.scale)) {
            return self.add_gradient_rect(build, rect, &gradient, clip);
        }
        // Không có paint, hoặc `Paint::Solid(c)` gán thẳng vào trường: tô màu đặc (`c` thay `fill`).
        let fill = match paint {
            Some(Paint::Solid(color)) => *color,
            _ => rect.fill,
        };
        let here = build.used();
        if !self.instance_fits(build, here, BYTES_PER_QUAD as u64) {
            self.acct.diagnostics.rects_dropped += 1;
            self.acct.diagnostics.over_budget += 1;
            return None;
        }
        let instance = rect_instance_filled(rect, fill, build.scale, build.physical);
        write_floats(&instance, &mut build.rect_bytes);
        build.plan.push(BatchKind::Rect, 1, clip);
        Some([instance[0], instance[1], instance[2], instance[3]])
    }

    /// Byte paint MỚI mà hình `rect` thật sự cần: phần của hình trong nhu cầu chung với bóng. 0 nếu không
    /// gradient, gradient đã có trong lớp, hoặc gradient CHẮC CHẮN lùi không vì ngân sách
    /// ([`Gpu::paint_cap_fallback`]: device không hỗ trợ, trần stop của khung, trần buffer của lớp; cùng điều
    /// kiện mà [`Gpu::add_gradient_rect`] xét sau đó, trên cùng trạng thái vì vẽ bóng không đổi trạng thái
    /// paint). Hình lùi về `fill` chỉ cần quad.
    fn new_paint_bytes(&self, build: &LayerBuild<'_>, rect: &RectPrimitive) -> u64 {
        let Some(paint) = rect.paint.as_deref().and_then(|p| encode(p, build.scale)) else {
            return 0;
        };
        if build.paint.find(&paint).is_some() {
            return 0;
        }
        let (bytes, stops) = (paint.bytes(), u64::from(paint.stop_count()));
        if self.paint_cap_fallback(build, bytes, stops).is_some() {
            0
        } else {
            bytes
        }
    }

    /// Lý do gradient CHẮC CHẮN lùi, không phụ thuộc ngân sách instance, khi thêm `new_bytes` byte và
    /// `new_stops` stop mới (0 và 0 nếu gradient đã có trong lớp): bước 1 và 2 của
    /// [`Gpu::add_gradient_rect`]. `None`: gradient vẽ được nếu ngân sách đủ.
    fn paint_cap_fallback(
        &self,
        build: &LayerBuild<'_>,
        new_bytes: u64,
        new_stops: u64,
    ) -> Option<PaintFallback> {
        if !self.paint.supported() {
            Some(PaintFallback::Unsupported)
        } else if exceeds_frame_cap(self.paint.frame_stops, new_stops)
            || build.paint.len().saturating_add(new_bytes) > self.paint.byte_cap()
        {
            Some(PaintFallback::FrameStopCap)
        } else {
            None
        }
    }

    /// Hình có bóng (WP-SHADOW): bóng ngoài → hình → bóng trong, cùng `clip`. Mỗi bóng: quy về pixel, kẹp tham
    /// số, áp điều kiện bỏ và mã hoá hình học (`shadow::plan_shadow`): ba điều kiện của ADR 4.2 ⇒ không vẽ, không
    /// đếm; hình ngoài miền (không hữu hạn hoặc vượt `2^15` px) ⇒ không vẽ, `effects_skipped += 1` (không góp vào
    /// `drop_mark`: kết quả chỉ phụ thuộc list và scale). Rồi culling (quad của `effect_chain_bounds` giao `clip`
    /// rỗng ⇒ không instance, không đếm). Ngân sách: nhu cầu chung = quad hình + byte paint mới thật sự cần
    /// ([`Gpu::new_paint_bytes`]: 0 nếu gradient chắc chắn lùi vì device hay trần) + 96 B mỗi bóng; không vừa ⇒
    /// bỏ MỌI bóng của hình (`effects_skipped += số bóng`, góp vào `drop_mark`: khung coi như có primitive bị
    /// bỏ), rồi hình đi đúng đường của hình không bóng: gradient có thể lùi tiếp về `fill`; quad không vừa ⇒ bỏ
    /// hình (`rects_dropped`, `over_budget`), các bóng đã đếm `effects_skipped` ở bước trước vẫn được tính. Không
    /// cộng `over_budget` vì bóng. Damage: biên `effect_chain_bounds(..).paint` (hình ∪ quad bóng ngoài, cắt
    /// clip).
    fn add_shadowed_rect(
        &mut self,
        build: &mut LayerBuild<'_>,
        rect: &RectPrimitive,
        clip: PixelRect,
    ) {
        let scale = build.scale;
        let mut plan =
            |shadow: Option<&BoxShadow>, kind| match plan_shadow(rect, shadow?, kind, scale) {
                Ok(g) => Some(g),
                Err(skip) => {
                    if skip.counted() {
                        self.acct.diagnostics.effects_skipped += 1;
                    }
                    None
                }
            };
        let outer = plan(rect.shadow.as_deref(), ShadowKind::Outer);
        let inner = plan(rect.inner_shadow.as_deref(), ShadowKind::Inner);
        let bounds = effect_chain_bounds(rect, scale, outer.as_ref());
        let mut outer = outer.and_then(|g| Some((g, clip_quad(bounds.outer?, clip)?)));
        let mut inner = inner.and_then(|g| Some((g, clip_quad(bounds.shape, clip)?)));
        let count = u64::from(outer.is_some()) + u64::from(inner.is_some());
        if count > 0 {
            let here = build.used();
            let demand = BYTES_PER_QUAD as u64
                + self.new_paint_bytes(build, rect)
                + BYTES_PER_SHADOW as u64 * count;
            if self.instance_fits(build, here, demand) {
                self.shadow.ensure_pipeline(&self.core.device);
            } else {
                self.acct.diagnostics.effects_skipped += count;
                self.shadow.record_budget_fallback(count);
                outer = None;
                inner = None;
            }
        }
        let outer_drawn = outer.is_some();
        if let Some((g, quad)) = outer {
            self.push_shadow(build, &g, quad, clip);
        }
        let shape = self.add_rect_shape(build, rect, clip);
        if let (Some((g, quad)), Some(_)) = (inner, shape) {
            self.push_shadow(build, &g, quad, clip);
        }
        self.record_leaf(build, || {
            let clip_box = clip.pixel_box();
            match (shape, outer_drawn) {
                (Some(_), true) => bounds.paint(clip_box),
                (Some(_), false) => quad_box(bounds.shape, clip_box),
                (None, true) => bounds.outer.and_then(|q| quad_box(q, clip_box)),
                (None, false) => None,
            }
        });
    }

    /// Ghi instance của một bóng (đã quy, đã qua culling và ngân sách) và đếm `FrameStats::shadows`.
    fn push_shadow(
        &mut self,
        build: &mut LayerBuild<'_>,
        geometry: &super::shadow::ShadowGeometry,
        quad: [f32; 4],
        clip: PixelRect,
    ) {
        let instance = shadow_instance(geometry, quad, build.physical);
        write_floats(&instance, &mut build.shadow_bytes);
        build.plan.push(BatchKind::Shadow, 1, clip);
        self.work.shadows = self.work.shadows.saturating_add(1);
    }

    /// Thêm hình tô gradient `paint` (đã quy về pixel của lớp). Thứ tự quyết định:
    /// 1. device không hỗ trợ ⇒ lùi (`Unsupported`);
    /// 2. gradient chưa có trong lớp (dedupe) làm tổng stop của khung vượt `MAX_FRAME_PAINT_STOPS`, hoặc buffer
    ///    paint của lớp vượt giới hạn binding ⇒ lùi (`FrameStopCap`);
    /// 3. xin chỗ cho quad cộng byte paint mới qua cùng phép nhận chỗ với hình màu đặc; không vừa ⇒ lùi
    ///    (`Budget`).
    ///
    /// Lùi: hình tô `fill` (đúng instance màu đặc, cùng viền) nếu quad vừa, `effects_skipped += 1`, không cộng
    /// `over_budget`; quad cũng không vừa ⇒ bỏ hình như hình màu đặc (`rects_dropped`, `over_budget`), không
    /// đếm `effects_skipped`. Trả quad instance `[x, y, rộng, cao]` của hình đã ghi (`None`: bỏ); người gọi báo
    /// damage.
    fn add_gradient_rect(
        &mut self,
        build: &mut LayerBuild<'_>,
        rect: &RectPrimitive,
        paint: &EncodedPaint<'_>,
        clip: PixelRect,
    ) -> Option<[f32; 4]> {
        let here = build.used();
        let quad = BYTES_PER_QUAD as u64;
        let existing = build.paint.find(paint);
        let (new_bytes, new_stops) = match existing {
            Some(_) => (0, 0),
            None => (paint.bytes(), u64::from(paint.stop_count())),
        };
        let fallback = self
            .paint_cap_fallback(build, new_bytes, new_stops)
            .or_else(|| {
                (!self.instance_fits(build, here, quad + new_bytes))
                    .then_some(PaintFallback::Budget)
            });
        if fallback.is_some() && !self.instance_fits(build, here, quad) {
            self.acct.diagnostics.rects_dropped += 1;
            self.acct.diagnostics.over_budget += 1;
            return None;
        }
        let solid = rect_instance(rect, build.scale, build.physical);
        if let Some(reason) = fallback {
            self.acct.diagnostics.effects_skipped += 1;
            self.paint.record_fallback(reason);
            write_floats(&solid, &mut build.rect_bytes);
            build.plan.push(BatchKind::Rect, 1, clip);
        } else {
            let header = match existing {
                Some(header) => header,
                None => {
                    self.paint.frame_stops += new_stops;
                    build.paint.push(paint)
                }
            };
            self.paint.ensure_pipeline(&self.core.device);
            let words = paint_instance(&solid, header, paint, rect.border.is_some());
            write_words(&words, &mut build.paint_rect_bytes);
            build.plan.push(BatchKind::PaintRect, 1, clip);
        }
        Some([solid[0], solid[1], solid[2], solid[3]])
    }

    /// Buffer paint (`STORAGE`, chỉ đọc ở fragment) của một lớp và bind group của nó; `None` nếu lớp không
    /// có gradient hoặc pipeline chưa có. Buffer tính vào `buffers_created`.
    fn paint_bind_group(&self, bytes: &[u8]) -> Option<wgpu::BindGroup> {
        use wgpu::util::DeviceExt;
        let pipeline = self.paint.pipeline().filter(|_| !bytes.is_empty())?;
        self.acct
            .buffers_created
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let buffer = self
            .core
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("paint buffer"),
                contents: bytes,
                usage: wgpu::BufferUsages::STORAGE,
            });
        Some(
            self.core
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("paint buffer"),
                    layout: &pipeline.layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                }),
        )
    }

    /// Instance chia thành nhiều buffer, mỗi buffer không vượt `max_buffer_size` của device.
    fn instance_buffers(&self, label: &str, bytes: &[u8]) -> Option<InstanceBuffers> {
        InstanceBuffers::create(
            &self.core.device,
            &self.acct.buffers_created,
            label,
            bytes,
            BYTES_PER_QUAD,
        )
    }
}
