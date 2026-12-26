//! Vẽ một khung: dựng instance từ display list (hình, chữ, viewport lồng nhau), gộp lượt vẽ, dựng và kiểm kế
//! hoạch khung (`FramePlan`, WP-RT1), ghi buffer và encode mọi pass vào một encoder, submit một lần. Dùng chung
//! cho bề mặt cửa sổ và vẽ offscreen.
//!
//! Damage (ADR 0017 QĐ-8, E-D1): ở lớp chính, mỗi lệnh vừa dựng instance báo biên các quad nó phát ra
//! cho `DamageTracker` (qua `damage::quad_box`); sau khi dựng, `Gpu::draw_frame` tính damage so với khung
//! trước và ghi vào `FrameStats`. Ảnh còn báo texture của nó (`Gpu::record_image`), kể cả trong nhánh dùng lại và trong
//! viewport, để texture đổi nội dung cũng thành damage.
//!
//! Hình tô gradient (WP-GRAD) đi pipeline riêng (`BatchKind::PaintRect`) với buffer paint của lớp
//! (`gpu/paint.rs`); không vẽ được thì tô `fill` như hình màu đặc và đếm `effects_skipped`
//! (`Gpu::add_gradient_rect`).
//!
//! Path (WP-PATH) đi pipeline riêng (`BatchKind::Path`): lưới tam giác lấy từ cache (`gpu/path.rs`), đỉnh và chỉ số
//! trong hai buffer của lớp, bản ghi màu 32 B trong buffer paint của lớp, vẽ bằng `draw_indexed` (`Gpu::add_path`).
//!
//! Ảnh (WP-IMG) đi pipeline riêng (`BatchKind::Image`, `gpu/image.rs`): mỗi lượt một texture và một cách lấy mẫu
//! (`Gpu::add_image`).
//!
//! Hình có bóng (WP-SHADOW) vẽ theo thứ tự bóng ngoài → hình → bóng trong, cùng scissor; bóng đi pipeline
//! riêng (`BatchKind::Shadow`, `gpu/shadow.rs`). Ngân sách không đủ cho hình cùng các bóng thì bỏ mọi bóng của
//! hình và đếm `effects_skipped`; sau đó hình đi đường của hình không bóng: chỉ được vẽ khi ngân sách còn đủ cho
//! quad của nó, không đủ thì cũng bị bỏ (`rects_dropped`, `over_budget`) (`Gpu::add_shadowed_rect`). Hình ngoài
//! miền số của bóng (`±2^15` px, rộng/cao `<= 2^15` px) thì bóng bị bỏ và đếm `effects_skipped`, hình vẫn đi
//! đường thường.
//!
//! Một khung đi theo thứ tự (WP-RT1 3.4): dựng instance (`build_layer`; viewport con được DỰNG, chưa encode,
//! texture của nó cấp từ `TargetPool` và pin tới hết khung) → damage → chọn đường (bộ vẽ có `R`, ADR 0017
//! QĐ-9.2; E-D3) → kế hoạch (`FramePlan`: pass của từng viewport, rồi lớp chính lên đích (D) hoặc lên `R` và
//! chép `R` sang đích (F)) → `FramePlan::validate` (K1–K14) TRƯỚC encode → encode mọi pass vào encoder của khung
//! (`Gpu::frame`) → người gọi thêm việc của khung (chép ảnh về, pass chia alpha) → một submit
//! (`Gpu::submit_frame`, cả resolve timestamp) → `TargetPool::end_frame`. Kế hoạch bị từ chối (bản phát hành): bỏ nhóm
//! của viewport lỗi (`viewports_skipped`), lỗi ở lớp chính thì khung đi D (3.3); bản debug `debug_assert`.
//!
//! Vẽ nhiều mẫu (WP-MSAA): mỗi pass vẽ XIN nhiều mẫu của khung (mọi pass ở `Msaa::X4`; ở `Msaa::Auto` chỉ pass của lớp có
//! path, WP-PATH 3.10) vẽ vào một attachment 4 mẫu của pool rồi resolve vào đích thật của nó (texture viewport, đích, hay
//! `R`) trong cùng pass; pass cùng cỡ dùng chung một attachment (`Gpu::msaa_attachments`, cấp và pin ngay trước khi chọn
//! đường; kế hoạch không khai được nó thì cả khung 1 mẫu, `Gpu::single_sample_plan`); số pass và số submit không đổi.
//! Pass khác vẽ 1 mẫu. Mặc định `Msaa::Off`: mọi pass 1 mẫu. Attachment xin chỗ trong `ResourceBudget` SAU khi dựng (`gpu/samples.rs`): thiếu chỗ
//! thì cả khung 1 mẫu, đếm `effects_degraded`, không bao giờ bỏ primitive vì nó; attachment rảnh của khung trước được thả
//! trước khi bỏ bất kỳ hình, glyph hay viewport nào.
//!
//! Byte instance của viewport đã dựng nằm trong `pending_instance` tới khi khung submit (WP-RT1 3.5): dữ liệu
//! CPU của mọi lớp sống tới encode, nên lớp dựng sau nhận chỗ trên tổng đó.

use std::collections::VecDeque;

use crate::damage::{
    ClipShapeId, FrameEnv, FrameEvents, PixelBox, quad_box, quad_misses, rect_raster_quad,
    union_opt,
};
use crate::display_list::{
    ClipShape, DisplayList, ImagePrimitive, PathPrimitive, Primitive, RectPrimitive,
};
use crate::error::Error;
use crate::geometry::Color;
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::Paint;
use crate::graphics::msaa::Msaa;
use crate::graphics::path::offset_pixels;
use crate::graphics::texture::TextureHandle;
use crate::profile::{DirectReason, RenderPath, SceneTargetState, add_ns};
use crate::resource::{Accounting, Admission, BYTES_PER_QUAD, Demand};
use crate::text::TextSystem;
use crate::time::Instant;

use super::admit::{Admit, Item, SceneHolder};
use super::batch::{
    BatchKind, BatchPlan, ImageSource, InstanceBuffers, filled_buffer, filled_buffer_parts,
};
use super::clip::pipelines::{CLIP_GROUP, SharedLayouts};
use super::clip::rounded::{ClipRecords, RECORD_STRIDE, clip_px};
use super::clip::{ClipSetId, ClipState, PixelRect};
use super::context::Gpu;
use super::effect_bounds::rect_shadow_bounds;
use super::image::{BYTES_PER_IMAGE, ImageQuad, clamp_source};
use super::instance::{
    clear_value, linear_rgba, rect_instance, rect_instance_filled, rect_quad, write_floats,
    write_quad,
};
use super::layer_bounds::DRAW_NESTING;
use super::paint::{
    EncodedPaint, PaintFallback, PaintLayer, Place, encode_placed, encode_translated,
    exceeds_frame_cap, paint_instance, write_words,
};
use super::partial::{self, PartialDraw, Quads};
use super::path::{
    Drawn, FrameRoom, INDEX_BYTES, PathCache, PathRequest, RECORD_BYTES, VERTEX_BYTES, frame_bytes,
    write_mesh,
};
use super::plan::{
    DeclareError, FramePlan, LayerIndex, Load, MAX_TRANSIENTS, NodeKind, PassGroup, PassWork,
    PlanEnv, PlanError, PlanPath, PlanStep, Segment, Store, TargetId, TargetRef, TreeNode,
    tree_parents,
};
use super::retained::policy::{Decision, FrameDamage, FrameInput, PathCaps, SceneBudget};
use super::retained::{SceneHold, ScenePool, SceneStore};
use super::samples::{SampleChoice, choose_samples, distinct, pass_samples, requested_samples};
use super::scene_reads::scene_readers;
use super::shadow::{BYTES_PER_SHADOW, ShadowKind, clip_quad, plan_shadow, shadow_instance};
use super::target::viewport_placement;
use super::targets::book::{
    FramePins, PoolSlot, PoolState, TargetDesc, TargetKind, TargetOwner, TargetUsage, TooLarge,
};
use super::targets::copy_box;
use super::text_render::GlyphPlace;

mod layer;
pub(crate) use layer::LayerCounters;
#[cfg(test)]
pub(crate) use layer::{Check as LayerCheck, Denial as LayerDenial, hooks as layer_hooks};

mod quads;
mod scene3d;
pub(crate) use scene3d::SceneCounters;

#[cfg(test)]
mod effect_tests;

/// Số mẫu của đích `Surface` trong kế hoạch (mô tả `surface` của `sealed_plan`): swapchain và đích offscreen luôn 1
/// mẫu; khi vẽ nhiều mẫu, chúng là đích resolve (WP-MSAA 3.3).
const SURFACE_SAMPLES: u32 = 1;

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

/// Lỗi tiêm vào kế hoạch khung (chỉ test, `Gpu::plan_fault`, dùng một lần) để chạy đường lùi của bản phát
/// hành khi `FramePlan::validate` từ chối (WP-RT1 3.3): pass đầu của một loại nút, pass của lớp chính, hoặc phép chép `R`.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlanFault {
    FirstViewport,
    FirstLayer,
    FirstScene3d,
    Root,
    Copy,
}

/// Đích THẬT của một pass vẽ đã encode (chỉ test, `Gpu::attempt_draws`): đọc từ chính texture của view gắn vào pass,
/// không từ mô tả trong kế hoạch. Không giữ handle nào, nên không đổi lúc texture bị thả.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DrawnPass {
    /// `sample_count` và `usage` của texture wgpu.
    pub(crate) samples: u32,
    pub(crate) usage: wgpu::TextureUsages,
    /// Ô của pool sở hữu texture đó: số thứ tự lần tạo (`Slot::serial`) và mô tả trong sổ. `None`: texture không của
    /// pool (đích của khung).
    pub(crate) slot: Option<(u64, TargetDesc)>,
}

/// Vùng pixel của khung phụ thuộc texture của một ảnh trong lớp đang dựng (WP-IMG 4.4).
#[derive(Debug, Clone, Copy)]
enum ImageArea {
    /// Lớp chính: hộp của chính ảnh.
    Own,
    /// Nội dung viewport: hộp của cả viewport trên khung (ADR 0015 QĐ-13), từ quad ghép và clip của nó. Chỉ tính khi có
    /// ảnh để ghi.
    Viewport { quad: [f32; 4], clip: PixelBox },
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
    /// Đỉnh path (12 B mỗi đỉnh, `gpu/path.rs`) và chỉ số path (`u32`, đã cộng gốc) của lớp.
    path_vertices: Vec<u8>,
    path_indices: Vec<u8>,
    /// Instance ảnh (pipeline `image`, 64 B mỗi ảnh).
    image_bytes: Vec<u8>,
    /// Lệnh vẽ nhóm tứ giác (ADR 0023).
    quads: quads::QuadDraws,
    /// Bản ghi clip bo góc (256 B mỗi bản ghi).
    clips: ClipRecords,
    /// Viewport con đã dựng, theo thứ tự lượt ghép `BatchKind::Viewport` của lớp này (lượt thứ `k` ghép con
    /// thứ `k`). Chỉ lớp chính có (viewport không lồng), trừ ô 3D, vốn được nằm trong viewport và lớp.
    children: Vec<ChildLayer>,
    plan: BatchPlan,
    text_system: Option<&'a mut TextSystem>,
    scale: f32,
    physical: (u32, u32),
    allow_viewports: bool,
    /// Vùng ghi cho mỗi ảnh của lớp.
    image_area: ImageArea,
    /// Lớp chính ở mức đo có bộ đếm: báo biên quad cho `Gpu::damage`. Nội dung viewport không ghi
    /// (viewport là khối nguyên, ADR 0017 QĐ-10).
    records_damage: bool,
    /// `R` có đang giữ lúc bắt đầu khung không (đọc MỘT lần mỗi khung ở `draw_frame`). `false` ⇒ `R` vắng
    /// suốt lúc dựng (chỉ bộ chọn, sau khi dựng, mới cấp `R`): mỗi bước kiểm chỗ như trước E-D3, không đọc
    /// `R`, không gọi phép nhận chỗ đầy đủ (`gpu/admit.rs`).
    scene_live: bool,
    /// Gốc `g` của target trong toạ độ khung (pixel nguyên, WP-LAYER 3.6): mọi lá ghi instance với toạ độ pixel trừ
    /// `g`, scissor dời theo `g` rồi kẹp vào target. `(0, 0)` ở lớp chính và nội dung viewport (không đổi gì).
    origin: (i64, i64),
    /// Hệ số `alpha_scale` của lớp lùi (3.10): nhân vào alpha của mọi lá ghi vào build này trong phạm vi nội dung
    /// lớp lùi. Build mới luôn bắt đầu với 1 (không kế thừa của cha).
    alpha: f32,
    /// Có tính mực của lá (3.6) không: build của một lớp, hoặc trong lúc nội dung lớp làm phẳng hay lùi phát vào cha.
    tracks_ink: bool,
    /// Mực của lá đã phát khi `tracks_ink` (toạ độ khung, cắt theo clip của lá, không cắt theo target).
    ink: Option<PixelBox>,
    /// Đang dựng nội dung một lớp (target, làm phẳng hay lùi): b4 vẽ lớp một tầng, nên viewport và lớp gặp trong đó
    /// bị bỏ và đếm (`LayerCounters::nested_skipped`, 3.1). `false` thì mọi trường lớp khác ở giá trị mặc định
    /// ([`LayerBuild::is_plain`]), nên đường vẽ hình của khung không lớp chỉ xét cờ này (N-1).
    in_layer: bool,
    /// Build của MỘT target lớp: clip (toạ độ khung, chỉ nằm trong đích của cha) phải kẹp vào target, kể cả khi gốc là
    /// `(0, 0)`.
    layer_target: bool,
    /// Ô 3D của lần dựng vừa bị bỏ của lớp đang phát lại, theo thứ tự danh sách ([`Gpu::reuse_cell`]): target của chúng
    /// không bỏ pin được trong khung, nên lần phát lại dùng tiếp thay vì xin thêm chỗ. Rỗng ở mọi lúc khác.
    spare_cells: VecDeque<ChildLayer>,
}

impl<'a> LayerBuild<'a> {
    /// Lớp rỗng chưa dựng gì.
    fn new(
        text_system: Option<&'a mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
        allow_viewports: bool,
        records_damage: bool,
        scene_live: bool,
    ) -> Self {
        Self {
            rect_bytes: Vec::new(),
            paint_rect_bytes: Vec::new(),
            paint: PaintLayer::default(),
            shadow_bytes: Vec::new(),
            glyph_bytes: Vec::new(),
            color_bytes: Vec::new(),
            blit_bytes: Vec::new(),
            path_vertices: Vec::new(),
            path_indices: Vec::new(),
            image_bytes: Vec::new(),
            quads: quads::QuadDraws::default(),
            clips: ClipRecords::default(),
            children: Vec::new(),
            plan: BatchPlan::default(),
            text_system,
            scale,
            physical,
            allow_viewports,
            image_area: ImageArea::Own,
            records_damage,
            scene_live,
            origin: (0, 0),
            alpha: 1.0,
            tracks_ink: false,
            ink: None,
            in_layer: false,
            layer_target: false,
            spare_cells: VecDeque::new(),
        }
    }

    /// Hình `rect` không chạm pixel nào của `clip` (toạ độ khung, chưa qua [`LayerBuild::local`]), kể cả dải khử răng cưa:
    /// hỏi trước khi xin chỗ và mã hoá gradient. So với clip của khung chứ không với target của lớp: lá ngoài target vẫn phải
    /// báo mực để lớp dựng lại đủ rộng. Đúng thì biên damage và mực của hình cũng là `None`.
    #[inline]
    fn misses(&self, rect: &RectPrimitive, clip: ClipState) -> bool {
        let quad = rect_quad(rect, self.scale, self.physical);
        quad_misses(rect_raster_quad(quad), clip.scissor.pixel_box())
    }

    /// Scissor của một lệnh có clip `clip` (toạ độ khung) trong target của build: clip dời theo gốc rồi kẹp vào
    /// target. Lớp chính và nội dung viewport: đúng `clip` (clip đã nằm trong đích, không đổi gì). Kẹp rỗng (lá nằm
    /// ngoài hộp dựng): scissor rỗng, lệnh không vẽ pixel nào.
    fn local(&self, clip: ClipState) -> ClipState {
        if !self.layer_target {
            return clip;
        }
        let b = clip.scissor.pixel_box();
        let (gx, gy) = self.origin;
        let scissor = PixelRect::from_box(
            PixelBox {
                x0: b.x0.saturating_sub(gx),
                y0: b.y0.saturating_sub(gy),
                x1: b.x1.saturating_sub(gx),
                y1: b.y1.saturating_sub(gy),
            }
            .intersect(PixelBox::full(self.physical).unwrap_or(PixelBox::EVERYTHING)),
        );
        ClipState { scissor, ..clip }
    }

    /// Gốc 0, hệ số 1, không kẹp scissor, không tính mực: lá ghi nguyên như trước WP-LAYER.
    fn is_plain(&self) -> bool {
        self.origin == (0, 0) && self.alpha == 1.0 && !self.layer_target && !self.tracks_ink
    }

    /// Instance hình (16 `f32`, toạ độ khung) dời về target và nhân hệ số vào alpha của nền và viền (alpha thẳng,
    /// `rect.wgsl` tự nhân). Gốc 0 và hệ số 1: không tính gì.
    fn place_rect(&self, instance: &mut [f32; crate::resource::FLOATS_PER_QUAD]) {
        if self.origin != (0, 0) {
            instance[0] -= self.origin.0 as f32;
            instance[1] -= self.origin.1 as f32;
        }
        if self.alpha != 1.0 {
            instance[7] *= self.alpha;
            instance[11] *= self.alpha;
        }
    }

    /// Như [`LayerBuild::place_rect`] cho instance hình đã ghi ở byte `at` của `rect_bytes`; không có instance ở đó
    /// (hình rỗng, bị bỏ, hay vẽ bằng gradient) thì không làm gì.
    fn place_written_rect(&mut self, at: usize) {
        let Some(bytes) = self.rect_bytes.get_mut(at..at + BYTES_PER_QUAD) else {
            return;
        };
        let mut edit = |word: usize, new: &dyn Fn(f32) -> f32| {
            if let Some(value) = bytes[4 * word..].first_chunk_mut::<4>() {
                *value = new(f32::from_le_bytes(*value)).to_le_bytes();
            }
        };
        if self.origin != (0, 0) {
            let (gx, gy) = (self.origin.0 as f32, self.origin.1 as f32);
            edit(0, &|x| x - gx);
            edit(1, &|y| y - gy);
        }
        if self.alpha != 1.0 {
            let alpha = self.alpha;
            edit(7, &|a| a * alpha);
            edit(11, &|a| a * alpha);
        }
    }

    /// Chỗ đặt gradient của build ([`Place`]).
    fn paint_place(&self) -> Place {
        Place {
            origin: [self.origin.0 as f64, self.origin.1 as f64],
            alpha: self.alpha,
        }
    }

    /// Chỗ đặt glyph của build ([`GlyphPlace`]). Gốc nằm trong đích (`<= 2^13` mỗi trục, 3.6) nên vừa `i32`.
    fn glyph_place(&self) -> GlyphPlace {
        GlyphPlace {
            origin: (
                i32::try_from(self.origin.0).unwrap_or(i32::MAX),
                i32::try_from(self.origin.1).unwrap_or(i32::MAX),
            ),
            alpha: self.alpha,
        }
    }

    /// Phần đã dựng (instance và kế hoạch vẽ) cùng các nút con có target, theo thứ tự lượt ghép.
    fn finish(self) -> (BuiltLayer, Vec<ChildLayer>) {
        let LayerBuild {
            rect_bytes,
            paint_rect_bytes,
            paint,
            shadow_bytes,
            glyph_bytes,
            color_bytes,
            blit_bytes,
            path_vertices,
            path_indices,
            image_bytes,
            quads,
            clips,
            children,
            plan,
            ..
        } = self;
        let built = BuiltLayer {
            rect_bytes,
            paint_rect_bytes,
            paint,
            shadow_bytes,
            glyph_bytes,
            color_bytes,
            blit_bytes,
            path_vertices,
            path_indices,
            image_bytes,
            quads,
            clips,
            plan,
        };
        (built, children)
    }

    /// Cộng mực của một lá (đã cắt theo clip của lá) khi build đang tính mực.
    fn note_ink(&mut self, ink: Option<PixelBox>) {
        if self.tracks_ink {
            self.ink = union_opt(self.ink, ink);
        }
    }

    /// Có đi phép nhận chỗ đầy đủ không (`scene_live`; dưới đột biến `AdmitEachPrimitive` luôn có).
    #[inline]
    fn live(&self) -> bool {
        #[cfg(test)]
        if super::retained::policy::mutated(super::retained::policy::Mutation::AdmitEachPrimitive) {
            return true;
        }
        self.scene_live
    }

    /// Byte instance đã dựng trong lớp này (gồm buffer paint, instance bóng, đỉnh và chỉ số path).
    fn used(&self) -> u64 {
        (self.rect_bytes.len()
            + self.paint_rect_bytes.len()
            + self.paint.bytes.len()
            + self.shadow_bytes.len()
            + self.glyph_bytes.len()
            + self.color_bytes.len()
            + self.blit_bytes.len()
            + self.path_vertices.len()
            + self.path_indices.len()
            + self.image_bytes.len()
            + self.quads.bytes()
            + self.clips.bytes()) as u64
    }
}

/// Chỗ của khung cho một lưới path (`gpu/path.rs`, `FrameRoom`, 3.5) cài trên giới hạn buffer của lớp và phép nhận chỗ
/// thật của lớp, với `here` byte đã dựng của lớp lúc hỏi. Trước hết kiểm giới hạn của device (chỉ đọc, không tác dụng
/// phụ): buffer đỉnh hay chỉ số path của lớp vượt `max_buffer_size`, hay chỉ số đỉnh vượt `u32`, thì trả "không" và ghi
/// `over_limit`, KHÔNG gọi phép nhận chỗ (Codex pathb3-r2 mục 2: path bị loại vì giới hạn không được làm thả tài nguyên).
/// Sau đó xin chỗ ([`Gpu::instance_fits`]) cho `12·V + 4·I + 32` byte, có thể thả tài nguyên rảnh (ô rảnh của pool, rồi
/// `R`) trước khi trả lời, không giữ chỗ: byte được ghi nhận khi bên gọi ghi lưới vào lớp ngay sau lần xin được nhận, nên
/// `used()` của lớp tăng đúng ngần ấy. Kiểm chỗ ([`Gpu::instance_room`], 3.4) chỉ đọc: cùng đáp án mà không thả gì.
///
/// Path có gradient chưa có trong lớp (3.8 bước 4): lần xin chỗ KIỂM trước (chỉ đọc, [`Gpu::instance_room`])
/// `12·V + 4·I + 32 + paint_bytes`, và chỉ khi vừa mới xin chỗ cho cả gradient (có thể thả); không vừa thì xin chỗ không có
/// `paint_bytes`, vừa thì nhận và ghi `paint_refused` (gradient lùi `Budget`, path vẽ bằng `color`). Nhờ vậy tài nguyên chỉ
/// bị thả cho cấu hình được chọn: gradient thiếu chỗ (vd. ngân sách CPU) không làm thả `R` hay ô rảnh khi lưới và bản ghi
/// màu đặc vốn vừa. Kiểm chỗ của path bị hoãn chỉ hỏi phần không có gradient: path vẽ được khi phần đó vừa.
struct LayerRoom<'g, 'b, 't> {
    gpu: &'g mut Gpu,
    build: &'b LayerBuild<'t>,
    here: u64,
    /// Có lần hỏi nào bị từ chối vì giới hạn buffer của lớp (không phải vì chỗ).
    over_limit: bool,
    /// Byte gradient mới mà path cần thêm vào buffer paint của lớp (0: màu đặc, gradient đã có trong lớp hay chắc chắn lùi).
    paint_bytes: u64,
    /// Lần nhận chỗ gần nhất chỉ vừa khi bỏ `paint_bytes`.
    paint_refused: bool,
}

impl LayerRoom<'_, '_, '_> {
    /// Lưới `vertices` đỉnh, `indices` chỉ số có làm buffer đỉnh hay chỉ số path của lớp vượt giới hạn của device, hay chỉ
    /// số đỉnh vượt `u32`, không (chỉ đọc). Ghi `over_limit` khi vượt.
    fn exceeds_limits(&mut self, vertices: u64, indices: u64) -> bool {
        let max = self.gpu.path_buffer_limit();
        let base = self.build.path_vertices.len() as u64 / VERTEX_BYTES;
        let vertex_bytes = (self.build.path_vertices.len() as u64)
            .saturating_add(VERTEX_BYTES.saturating_mul(vertices));
        let index_bytes = (self.build.path_indices.len() as u64)
            .saturating_add(INDEX_BYTES.saturating_mul(indices));
        let over = vertex_bytes > max
            || index_bytes > max
            || base.saturating_add(vertices) > u64::from(u32::MAX);
        self.over_limit |= over;
        over
    }
}

impl FrameRoom for LayerRoom<'_, '_, '_> {
    fn fits(&mut self, vertices: u64, indices: u64) -> bool {
        !self.exceeds_limits(vertices, indices)
            && self
                .gpu
                .instance_room(self.build, self.here, frame_bytes(vertices, indices))
    }

    fn admit(&mut self, vertices: u64, indices: u64) -> bool {
        self.paint_refused = false;
        if self.exceeds_limits(vertices, indices) {
            return false;
        }
        let bytes = frame_bytes(vertices, indices);
        // Cả gradient chỉ được xin (có thể thả tài nguyên) khi phép kiểm chỉ đọc đã thấy vừa: thiếu chỗ cho gradient (vd.
        // CPU) thì không thả gì vì nó trước khi xin chỗ cho lưới và bản ghi màu đặc (Codex pathb4-r1 mục 1).
        if self.paint_bytes > 0 {
            let with_paint = bytes.saturating_add(self.paint_bytes);
            if self.gpu.instance_room(self.build, self.here, with_paint)
                && self.gpu.instance_fits(self.build, self.here, with_paint)
            {
                return true;
            }
        }
        let fits = self.gpu.instance_fits(self.build, self.here, bytes);
        self.paint_refused = fits && self.paint_bytes > 0;
        fits
    }
}

/// Kết quả của [`Gpu::probe_path_room`] (chỉ test): đáp án, và `(byte R, byte GPU đang giữ)` trước và sau lần hỏi.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RoomProbe {
    pub(crate) answer: bool,
    pub(crate) before: (u64, u64),
    pub(crate) after: (u64, u64),
}

#[cfg(test)]
impl Gpu {
    /// Tổng GPU mà phép nhận chỗ tính cho lớp chính rỗng, KHÔNG gồm `R`, cũng không trừ ô rảnh thả được (chỉ test):
    /// trần GPU `base + bytes` thì `bytes` byte khung chỉ vừa khi thả `R`.
    pub(crate) fn path_room_base(&self) -> u64 {
        self.acct
            .reserved_gpu
            .saturating_add(self.held_without_scene())
            .saturating_add(self.acct.pending_instance)
    }

    /// Móc test của [`LayerRoom`] (WP-PATH 3.4): hỏi chỗ cho lưới `vertices` đỉnh, `indices` chỉ số của một path ở lớp
    /// chính rỗng (`R` sống nếu đang giữ, như `draw_frame`) bằng `FrameRoom::fits` (`admit = false`: path bị hoãn chỉ kiểm
    /// chỗ) hay `FrameRoom::admit`, ngoài khung.
    pub(crate) fn probe_path_room(
        &mut self,
        vertices: u64,
        indices: u64,
        admit: bool,
    ) -> RoomProbe {
        let state = |gpu: &Self| (gpu.targets.scene_bytes(), gpu.gpu_bytes_held());
        let before = state(self);
        let live = self.targets.scene_bytes() > 0;
        let build = LayerBuild::new(None, 1.0, (1, 1), true, false, live);
        let mut room = LayerRoom {
            gpu: self,
            build: &build,
            here: 0,
            over_limit: false,
            paint_bytes: 0,
            paint_refused: false,
        };
        let answer = if admit {
            room.admit(vertices, indices)
        } else {
            room.fits(vertices, indices)
        };
        RoomProbe {
            answer,
            before,
            after: state(self),
        }
    }

    /// Móc test của [`Gpu::add_path`] (WP-PATH 3.5): vẽ `path` vào lớp chính rỗng cỡ `physical` ở scale 1 (`R` sống nếu
    /// đang giữ, như `draw_frame`), ngoài khung, trong một khung path riêng không submit. `answer`: path được ghi vào lớp.
    pub(crate) fn probe_add_path(
        &mut self,
        path: &PathPrimitive,
        physical: (u32, u32),
    ) -> RoomProbe {
        let state = |gpu: &Self| (gpu.targets.scene_bytes(), gpu.gpu_bytes_held());
        let before = state(self);
        let live = self.targets.scene_bytes() > 0;
        let mut build = LayerBuild::new(None, 1.0, physical, true, false, live);
        self.path.begin_frame();
        self.add_path(
            &mut build,
            path,
            ClipState::scissor_only(PixelRect::full(physical)),
        );
        self.path.end_frame(1.0, physical);
        self.path.discarded();
        RoomProbe {
            answer: !build.path_indices.is_empty(),
            before,
            after: state(self),
        }
    }
}

/// Lớp đã dựng xong (instance và kế hoạch vẽ), chờ encode.
#[derive(Default)]
struct BuiltLayer {
    rect_bytes: Vec<u8>,
    paint_rect_bytes: Vec<u8>,
    paint: PaintLayer,
    shadow_bytes: Vec<u8>,
    glyph_bytes: Vec<u8>,
    color_bytes: Vec<u8>,
    blit_bytes: Vec<u8>,
    path_vertices: Vec<u8>,
    path_indices: Vec<u8>,
    /// Instance ảnh (pipeline `image`, 64 B mỗi ảnh).
    image_bytes: Vec<u8>,
    /// Lệnh vẽ nhóm tứ giác (ADR 0023).
    quads: quads::QuadDraws,
    /// Bản ghi clip bo góc (256 B mỗi bản ghi).
    clips: ClipRecords,
    plan: BatchPlan,
}

/// Nút có target đã dựng (viewport; lớp từ WP-LAYER b4), chờ encode trong encoder của khung: lớp nội dung, ô của pool
/// (pin tới hết khung), cỡ texture, nền xoá, loại và số con trực tiếp. Các nút của khung trải theo thứ tự hậu tố
/// (`plan::TreeNode`, WP-LAYER 3.5): `children` nút đứng ngay trước (cùng cây con của chúng) là con của nút này.
struct ChildLayer {
    built: BuiltLayer,
    slot: PoolSlot,
    size: (u32, u32),
    clear: Color,
    kind: NodeKind,
    children: u32,
    /// Cảnh của ô 3D (`NodeKind::Scene3d`; `built` của nó rỗng).
    scene: Option<scene3d::CellNode>,
}

impl ChildLayer {
    /// Byte instance của nút sống tới khi khung submit (3.5): nội dung đã dựng, hoặc bản ghi vật của ô 3D.
    fn used(&self) -> u64 {
        if let Some(node) = &self.scene {
            return scene3d::record_bytes(&node.scene);
        }
        self.built.used()
    }
}

/// Attachment nhiều mẫu của MỘT cỡ trong khung, mọi pass cùng cỡ dùng chung (WP-MSAA 3.3): mô tả và ô của pool, pin tới hết
/// khung.
#[derive(Clone, Copy)]
struct MsaaAttachment {
    desc: TargetDesc,
    slot: PoolSlot,
}

/// Đích của một pass vẽ lúc encode, theo kế hoạch: view được vẽ vào, số mẫu của nó, và view 1 mẫu mà pass resolve
/// vào (chỉ khi đích nhiều mẫu, K13).
struct DrawTarget {
    view: wgpu::TextureView,
    samples: u32,
    resolve: Option<wgpu::TextureView>,
}

/// Mọi pass của khung xin nhiều mẫu, kể cả pass không path (`X4`): khi đó không cần biết lớp nào có path, nên không đặt
/// hay chép cờ từng lớp (`Gpu::msaa_layers`, review pathb5-r3).
fn every_pass_requests(msaa: Msaa) -> bool {
    requested_samples(msaa, false) > 1
}

/// Màu xoá của kế hoạch (premultiplied tuyến tính, QĐ-8): đúng giá trị `clear_value` mà render pass dùng.
pub(super) fn clear_rgba(color: Color) -> [f64; 4] {
    let c = clear_value(color);
    [c.r, c.g, c.b, c.a]
}

/// Thao tác nạp của render pass theo kế hoạch.
pub(super) fn load_op(load: Load) -> wgpu::LoadOp<wgpu::Color> {
    match load {
        Load::Clear([r, g, b, a]) => wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
        Load::Load => wgpu::LoadOp::Load,
    }
}

/// Thao tác lưu của render pass theo kế hoạch.
pub(super) fn store_op(store: Store) -> wgpu::StoreOp {
    match store {
        Store::Store => wgpu::StoreOp::Store,
        Store::Discard => wgpu::StoreOp::Discard,
    }
}

/// Nút con không phải vẽ ở khung này vì `R` đã có nội dung của nó: C không vẽ gì; P chỉ vẽ viewport được ghép trong vùng
/// hỏng. Con cháu theo nút cha. Đường khác: vẽ hết.
fn culled_children(
    children: &[ChildLayer],
    decision: Decision,
    partial: Option<&PartialDraw>,
) -> Vec<bool> {
    let mut culled = vec![decision.path == RenderPath::RetainedCopyOnly; children.len()];
    let (Some(partial), Some(parents)) = (
        partial,
        tree_parents(children.iter().map(|child| child.children)),
    ) else {
        return culled;
    };
    #[cfg(test)]
    let keep_old = partial::mutated(partial::Mutation::KeepOldViewports);
    #[cfg(not(test))]
    let keep_old = false;
    let mut number = parents.iter().filter(|parent| parent.is_none()).count();
    debug_assert_eq!(
        number, partial.blits,
        "mỗi nút con của lớp chính phải có đúng một lượt ghép"
    );
    for i in (0..children.len()).rev() {
        culled[i] = if let Some(parent) = parents[i] {
            culled[parent]
        } else {
            number -= 1;
            keep_old || !partial.viewports.contains(&number)
        };
    }
    culled
}

/// Đường của lớp chính trong kế hoạch theo quyết định của máy trạng thái `R`. `damaged`: hộp bao vùng hỏng của P.
fn plan_path(decision: Decision, damaged: PixelRect) -> PlanPath {
    match decision.path {
        RenderPath::Direct => PlanPath::Direct,
        RenderPath::RetainedFull => PlanPath::Full,
        RenderPath::RetainedPartial => PlanPath::Partial(damaged),
        RenderPath::RetainedCopyOnly => PlanPath::Cached,
    }
}

/// Instance loại quad của một nút, thứ tự như [`BuiltLayer::quad_bytes`]: hình, glyph, glyph màu, ghép.
type LayerQuads = [Option<InstanceBuffers>; 4];

/// Lớp đã lên GPU ([`Gpu::upload_layer`]), để vẽ một hay nhiều đoạn. `None`: lớp không có loại đó.
struct UploadedLayer {
    plan: BatchPlan,
    quads: quads::QuadDraws,
    quad_cameras: Option<wgpu::BindGroup>,
    rect_buffer: Option<InstanceBuffers>,
    glyph_buffer: Option<InstanceBuffers>,
    color_buffer: Option<InstanceBuffers>,
    blit_buffer: Option<InstanceBuffers>,
    paint_rect_buffer: Option<InstanceBuffers>,
    paint_group: Option<wgpu::BindGroup>,
    shadow_buffer: Option<InstanceBuffers>,
    image_buffer: Option<InstanceBuffers>,
    path_buffers: Option<(wgpu::Buffer, wgpu::Buffer)>,
    clip_group: Option<wgpu::BindGroup>,
    /// Hai `Vec` trả về `BuildSpare` sau đoạn cuối.
    rect_bytes: Vec<u8>,
    glyph_bytes: Vec<u8>,
}

impl BuiltLayer {
    /// Byte instance loại quad (`BYTES_PER_QUAD` mỗi instance), thứ tự của [`LayerQuads`].
    fn quad_bytes(&self) -> [&[u8]; 4] {
        [
            &self.rect_bytes,
            &self.glyph_bytes,
            &self.color_bytes,
            &self.blit_bytes,
        ]
    }

    /// Quad của từng instance, cho đường P.
    fn quads(&self) -> Quads<'_> {
        Quads {
            rects: &self.rect_bytes,
            paint_rects: &self.paint_rect_bytes,
            shadows: &self.shadow_bytes,
            glyphs: &self.glyph_bytes,
            color_glyphs: &self.color_bytes,
            viewports: &self.blit_bytes,
            images: &self.image_bytes,
        }
    }

    /// Byte instance của lớp, gồm buffer paint, instance bóng, đỉnh và chỉ số path (bản CPU và buffer GPU cùng cỡ).
    fn used(&self) -> u64 {
        (self.rect_bytes.len()
            + self.paint_rect_bytes.len()
            + self.paint.bytes.len()
            + self.shadow_bytes.len()
            + self.glyph_bytes.len()
            + self.color_bytes.len()
            + self.blit_bytes.len()
            + self.path_vertices.len()
            + self.path_indices.len()
            + self.image_bytes.len()
            + self.quads.bytes()
            + self.clips.bytes()) as u64
    }
}

/// Trần cứng, phép đuổi và pool của bộ vẽ khi cấp `R` (`SceneStore`; sổ cái do `Retained` tự giữ, nên
/// `reserve`/`release` ở đây không được gọi). Phần giữ tính lại sau mỗi lần đuổi.
struct SceneRoom<'a> {
    acct: &'a Accounting,
    /// Pool (texture viewport và ô `R`) cùng pin của khung (viewport đã dựng): phép đuổi không thả ô bị pin
    /// (QĐ-14).
    pool: ScenePool<'a>,
    /// Phần giữ không gồm `R` lẫn texture của pool.
    rest: u64,
    /// Byte instance của lớp chính vừa dựng.
    live: u64,
}

impl SceneStore for SceneRoom<'_> {
    fn pool(&mut self) -> ScenePool<'_> {
        self.pool.pool()
    }
}

impl SceneBudget for SceneRoom<'_> {
    fn hard_fits(&mut self, bytes: u64) -> bool {
        // Cùng phép tính với phép nhận chỗ (`Accounting::admission`); `R` chưa có nên không có gì để thả.
        let held = self
            .rest
            .saturating_add(self.pool.targets.bytes_transient());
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

    fn drop_texture(&mut self) {
        self.pool.drop_texture();
    }

    fn evict_idle(&mut self) {
        // Texture viewport chưa dùng trong khung này (ADR 0015 QĐ-4 bậc 1: pool rảnh trước `R`).
        self.pool.targets.release_idle(self.pool.pins);
        // Attachment nhiều mẫu của khung này bị pin nên không thả được, nhưng nó không được giữ phần hạn mức lớp mà `R`
        // đang xin (WP-MSAA 3.7: `R` luôn thắng); cuối khung nó xin lại sau `R`.
        self.pool.targets.unreserve_msaa();
    }
}

impl Gpu {
    /// Xoá `target` bằng `color` rồi vẽ `list` (dp, nhân `scale` ra pixel vật lý `physical`) vào encoder của
    /// khung, luôn theo đường D (bộ vẽ cửa sổ khi cờ `R` tắt); người gọi submit (`Gpu::submit_frame`). Trả về
    /// `true` nếu atlas glyph hết chỗ trong khung này (khung thiếu glyph, cần vẽ lại).
    ///
    /// Phần giữ đã vượt trần từ trước khung (trần giảm, bề mặt to ra) thì ô rảnh của pool nhường ngay, như lần kiểm đích của
    /// offscreen: khung không xin thêm gì (list rỗng) cũng không bị báo vượt ngân sách vì texture thừa.
    pub(crate) fn draw(
        &mut self,
        target: &wgpu::TextureView,
        color: Color,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
    ) -> bool {
        self.release_idle_over_budget();
        self.draw_frame(target, None, color, list, text_system, scale, physical)
    }

    /// Phần giữ vượt trần: thả từng bậc ô rảnh của pool tới khi hết vượt hoặc hết ô rảnh.
    pub(super) fn release_idle_over_budget(&mut self) {
        while self.acct.gpu_over_budget(self.gpu_bytes_held()) && self.release_next_idle() > 0 {}
    }

    /// [`Gpu::draw_frame`] của bộ vẽ có `R`, lên texture `output` (view `target`). Khung có tấm nền mà một bước dựng chỉ vừa
    /// khi thả `R` (`Retained::take_rebuild`): bỏ lần vẽ đó, thả `R`, và vẽ lại một lần không có `R`, mọi tấm nền đặc (ADR 0015
    /// QĐ-4 bước 3). `now`: nguồn thời gian của host.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_with_scene(
        &mut self,
        target: &wgpu::TextureView,
        output: &wgpu::Texture,
        color: Color,
        list: &DisplayList,
        mut text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
        now: &dyn Fn() -> Instant,
    ) -> bool {
        let budget = self.budget_key();
        self.retained.check_wait(budget, physical, now);
        let diagnostics = self.stats().diagnostics;
        let text = text_system.as_deref_mut();
        let output = Some(output);
        let mut overflowed = self.draw_frame(target, output, color, list, text, scale, physical);
        if self.retained.take_rebuild() {
            self.discard_frame(now);
            self.restore_diagnostics(diagnostics);
            let (retained, pool) = self.scene_pool();
            retained.give_way(now(), pool);
            overflowed = self.draw_frame(target, output, color, list, text_system, scale, physical);
        }
        self.retained.note_drawn(now);
        overflowed
    }

    /// Như [`Gpu::draw`]; `output` là texture của `target` khi bộ vẽ có `R` (bật
    /// `OffscreenConfig::with_retained_target`, hoặc cờ nội bộ của cửa sổ, `Gpu::draw_to_surface`). Khi đó khung đi qua máy trạng
    /// thái của `R` (ADR 0017 QĐ-9.1, QĐ-9.2): dựng instance, tính damage, chọn đường, rồi vẽ thẳng lên
    /// `target` (D) hoặc vẽ toàn khung lên `R` và chép `R` sang `output` trong cùng lần submit (F).
    /// `output = None`: luôn D, như trước E-D3.
    ///
    /// Profiler (QĐ-14): bộ đếm cộng vào `self.work` của lần thử đang chạy; ở mức `Timings` trở lên,
    /// `encode_ns` nhận thời gian cả lời gọi trừ phần `upload_ns` phát sinh trong nó.
    ///
    /// Mọi pass của khung (viewport, lớp chính, chép `R`) vào MỘT encoder (WP-RT1 3.4), kể cả khi timer đồng
    /// bộ cũ bật (mỗi pass một cặp query, `GpuTimer::reserve`). Hàm không submit: encoder nằm ở `Gpu::frame` tới
    /// khi người gọi thêm việc của khung rồi `Gpu::submit_frame` (một submit) hoặc `Gpu::discard_frame` (vẽ lại
    /// vì atlas đầy); hai hàm đó gọi `TargetPool::end_frame` (E-1).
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
        debug_assert!(
            self.frame_pins == FramePins::EMPTY && self.frame.is_none(),
            "khung trước chưa submit hay bỏ (E-1)"
        );
        self.take_texture_damage();
        self.begin_plan();
        self.targets.begin_frame();
        #[cfg(test)]
        {
            self.drawn_samples.clear();
            self.attempt_draws.push(Vec::new());
        }
        let atlas_reset = self.text.reset_if_overflowed();
        let retained = output.is_some();
        if retained {
            // Sự kiện đầu khung qua điểm duy nhất (`scene_events`; lần thử offscreen đã gọi trước các đường trả
            // sớm, gọi lại ở đây chỉ bắt sự kiện xảy ra sau đó), rồi cờ và đổi cỡ.
            self.scene_events();
            let reads = scene_readers(list, scale, physical) > 0;
            let (retained, pool) = self.scene_pool();
            retained.begin_frame(physical, reads, pool);
            if reads {
                self.ensure_scene();
            }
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
        // Công tessellation và ghim cache path tính cho cả khung (mọi lớp), như trần stop.
        self.path.begin_frame();
        // Bóng đã vẽ: lần vẽ lại của cùng lần thử (atlas glyph đầy) chỉ đếm lần vẽ sau, như `effects_skipped`.
        self.work.shadows = 0;
        self.work.effects_degraded = 0;
        // Bộ đếm lớp của lần vẽ (WP-LAYER 3.13): lần vẽ lại chỉ đếm lần sau, như `shadows`.
        self.layer_counts.begin_draw();
        #[cfg(test)]
        layer::hooks::begin_draw();
        self.scene_counts = SceneCounters::default();
        let watch_drops = tracking || retained;
        let drops_before = if watch_drops { self.drop_mark() } else { 0 };
        // Đọc `R` MỘT lần mỗi khung, sau `begin_frame` (có thể vừa bỏ `R`). Không có `output` thì
        // không có `R`: đường cửa sổ còn giữ `R` luôn đưa `output` (`Gpu::draw_to_surface`).
        debug_assert!(
            retained || self.targets.scene_bytes() == 0,
            "R còn giữ khi không có output"
        );
        let scene_live = retained && self.holds_scene();
        let (built, children) = self.build_layer(
            list,
            text_system,
            scale,
            physical,
            true,
            ImageArea::Own,
            scene_live,
        );
        self.work.layers = self.layer_counts.layers;
        self.work.layers_flattened = self.layer_counts.flattened;
        self.work.layers_culled = self.layer_counts.culled;
        self.path.end_frame(scale, physical);
        self.text.end_frame();
        // 3.5: byte instance của viewport đã dựng, giữ trong `pending_instance` tới sau submit.
        let deferred: u64 = children.iter().map(ChildLayer::used).sum();
        // 3.5: chọn số mẫu và pin attachment TRƯỚC khi chọn đường.
        let (attachments, samples) = self.msaa_attachments(&children, &built, physical);
        // Ô 3D xin nhiều mẫu sau phần 2D, và trước khi tính damage (số mẫu của ô nằm trong bản ghi).
        let children = self.settle_scene3d(children, built.used());
        // Primitive chỉ bị bỏ và atlas chỉ đầy khi dựng instance, nên sự kiện đã đủ ở đây.
        let events = FrameEvents {
            atlas: atlas_reset || self.text.overflowed(),
            dropped: watch_drops && self.drop_mark() != drops_before,
        };
        let total = u64::from(physical.0) * u64::from(physical.1);
        // Không biết damage (mức `Off`) hoặc kích hoạt toàn khung: `a = 1`.
        let mut frame_damage = FrameDamage::full(total);
        let mut regions = Vec::new();
        if tracking {
            let damage = self.damage.finish(list, events);
            self.work.add_damage(&damage);
            if damage.full.is_none() {
                frame_damage = FrameDamage {
                    full: false,
                    px: damage.px_merged,
                    total,
                };
                regions.clone_from(&damage.rects);
            }
            #[cfg(test)]
            {
                self.last_damage = damage;
            }
        }
        let decision = if retained {
            let nodes: usize = children.iter().map(|child| child.kind.targets()).sum();
            let whole = self.keeps_samples(nodes + attachments.len());
            self.choose_path(frame_damage, built.used(), samples, whole)
        } else {
            Decision::direct(DirectReason::Disabled)
        };
        self.work.damage_fraction = frame_damage.fraction();
        // Đường P: lượt vẽ theo vùng hỏng, và viewport nào còn được ghép (viewport khác không vẽ lại, QĐ-10).
        let partial = (decision.path == RenderPath::RetainedPartial)
            .then(|| partial::prepare(&built.plan, &built.quads(), &regions, physical));
        let mut culled = culled_children(&children, decision, partial.as_ref());
        #[cfg(test)]
        if self.draw_cost.is_some() {
            let quads = built.quads();
            let whole = partial::Cost::of(&built.plan.batches, &quads);
            self.draw_cost = Some([
                whole,
                match (decision.path, &partial) {
                    (RenderPath::RetainedCopyOnly, _) => partial::Cost::default(),
                    (_, Some(partial)) => partial::Cost::of(&partial.batches, &quads),
                    _ => whole,
                },
            ]);
        }
        let damaged = partial
            .as_ref()
            .map_or(PixelRect::full(physical), |p| p.bounds);
        let (plan, decision, skipped) = self.sealed_plan(
            &children,
            decision,
            output,
            color,
            physical,
            &attachments,
            (damaged, &culled),
        );
        let partial = partial.filter(|_| decision.path == RenderPath::RetainedPartial);
        // Màu xoá, đúng giá trị mà pass của lớp chính ở D và F nhận.
        let partial = partial.map(|partial| (partial, load_op(Load::Clear(clear_rgba(color)))));
        // Khung lùi về D vẽ mọi nút: không nút nào còn được bỏ vì `R` đã có nó.
        if decision.path == RenderPath::Direct {
            culled.fill(false);
        }
        // Chỉ nút mà KẾ HOẠCH bỏ là nội dung mất; nút của `culled` vẫn còn nguyên trong `R`.
        let lost = skipped != culled;
        if lost {
            // Kế hoạch bỏ nút SAU khi damage đã tính: bản ghi không còn đúng, khung sau là toàn khung.
            self.damage.forget();
        }
        // Đáp án số mẫu của phần 2D, đọc TRƯỚC khi ô 3D góp vào `effects_degraded`: số mẫu của ô nằm trong damage của nó.
        let degraded = self.work.effects_degraded != 0;
        self.count_scene3d(&children, &skipped, &culled);
        self.work.render_path = Some(decision.path);
        self.work.direct_reason = decision.reason;
        #[cfg(test)]
        if let Some(hook) = self.mid_frame.take() {
            hook();
        }
        #[cfg(test)]
        {
            self.last_plan = Some(plan.clone());
        }
        let root_samples = plan.root_samples();
        self.encode_plan(
            &plan, target, output, decision, built, children, &skipped, partial,
        );
        self.acct.pending_instance = self.acct.pending_instance.saturating_sub(deferred);
        if retained {
            // `R` thiếu nội dung khi khung này bỏ primitive, kế hoạch bỏ một nút, hoặc atlas đầy GIỮA khung (glyph thiếu). Atlas
            // đã xoá ở ĐẦU khung (`atlas_reset`, lần vẽ lại) không làm thiếu gì: khung vẽ đủ lên `R`.
            self.retained.record(
                decision,
                events.dropped || lost || self.text.overflowed(),
                root_samples,
            );
            self.partial.degraded = degraded;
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

    /// Attachment nhiều mẫu của khung, cấp từ pool và pin tới hết khung, cùng số mẫu HIỆU LỰC của pass lớp chính (I-9). Chỉ
    /// các pass XIN nhiều mẫu (`requested_samples`: mọi pass ở `X4`, pass có path ở `Auto`) cần attachment: mỗi cỡ của chúng
    /// một attachment, tăng dần theo cỡ; các pass encode nối tiếp, mỗi attachment chỉ sống trong pass của nó (WP-MSAA 3.3).
    /// Xin chỗ cho CẢ nhóm qua [`Gpu::grant_attachments`], với byte instance của lớp chính `root`; không đủ: rỗng và 1 mẫu
    /// cho cả khung. `Off`: trả ngay, không đặt cờ lớp (như trước WP-PATH b5). `X4` (mọi pass xin, [`every_pass_requests`]):
    /// không đặt cờ lớp, mọi cỡ pass đều cần attachment. Chỉ `Auto` đặt cờ cho từng lớp ở `Gpu::msaa_layers` (vector cờ
    /// dùng lại qua khung, chỉ cấp phát khi số lớp vượt dung lượng đã có); khung không path ở đó không hỏi ngân sách, không cấp
    /// attachment. Cấp được ĐỒNG BỘ cả nhóm (pool nhận, texture đã tạo; GPU chưa xác nhận): tạo biến thể nhiều mẫu của
    /// pipeline tạo sớm nếu chưa có (`Auto`, WP-PATH 3.10), SAU lần cấp cuối và TRƯỚC khi encode; thiếu chỗ hay một lần cấp
    /// lỗi thì không tạo. Lỗi GPU bất đồng bộ của attachment chỉ đọc được ở error scope cuối lần thử
    /// (`Gpu::finish_attachments`), khi pipeline đã tạo: chúng cũng bị bỏ (`Gpu::distrust_frame_resources`) và lần thử lại
    /// tạo lại.
    fn msaa_attachments(
        &mut self,
        children: &[ChildLayer],
        root: &BuiltLayer,
        physical: (u32, u32),
    ) -> (Vec<MsaaAttachment>, u32) {
        let msaa = self.msaa;
        self.msaa_layers.clear();
        if msaa == Msaa::Off {
            return (Vec::new(), 1);
        }
        let root_path = root.plan.has_path();
        let every = every_pass_requests(msaa);
        if !every {
            self.msaa_layers.extend(
                children
                    .iter()
                    .map(|child| child.built.plan.has_path())
                    .chain([root_path])
                    .map(|has_path| requested_samples(msaa, has_path) > 1),
            );
        }
        let flags = &self.msaa_layers;
        let sizes: Vec<(u32, u32)> = children
            .iter()
            .map(|child| child.kind.is_2d().then_some(child.size))
            .chain([Some(physical)])
            .enumerate()
            .filter_map(|(layer, size)| size.filter(|_| every || flags[layer]))
            .collect();
        if sizes.is_empty() {
            return (Vec::new(), 1);
        }
        let descs: Vec<TargetDesc> = distinct(sizes)
            .into_iter()
            .map(|size| self.targets.msaa_desc(size))
            .collect();
        let choice = self.grant_attachments(&descs, root.used());
        if choice == SampleChoice::Single {
            return (Vec::new(), 1);
        }
        let mut attachments = Vec::with_capacity(descs.len());
        for (index, desc) in descs.into_iter().enumerate() {
            let created = self.targets.created();
            let Ok(slot) = self.acquire_attachment(index, desc) else {
                // `TooLarge` (không xảy ra: `choose_samples` đã cộng byte của mọi mô tả): cả khung 1 mẫu, đếm.
                self.work.effects_degraded = 1;
                return (Vec::new(), 1);
            };
            if self.targets.created() != created {
                self.attachment_retry.created();
            }
            #[cfg(test)]
            {
                let total = self.acct.reserved_gpu
                    + self.gpu_bytes_held()
                    + self.acct.pending_instance
                    + root.used();
                super::admit::note_attachment(total, self.acct.budget.max_gpu_bytes);
            }
            attachments.push(MsaaAttachment { desc, slot });
        }
        // Chỉ khi đã cấp ĐỒNG BỘ được CẢ nhóm: nhánh thiếu chỗ và nhánh cấp lỗi ở trên không tạo pipeline 4 mẫu nào. Lỗi
        // GPU bất đồng bộ của các texture vừa tạo chỉ đọc được ở error scope cuối lần thử (`Gpu::finish_attachments`), sau
        // lời gọi này: pipeline đã tạo bị bỏ cùng khung lỗi (test `async_attachment_error_drops_the_four_sample_pipelines`).
        self.ensure_scene_pipelines(requested_samples(msaa, true));
        (attachments, pass_samples(msaa, choice, root_path))
    }

    /// Cấp và pin attachment nhiều mẫu `desc`, thứ `index` trong nhóm của khung. Bản test: lỗi tiêm ở `attachment_fault`
    /// (đúng chỉ số đó, dùng một lần) trả `TooLarge` mà không đụng pool, để test được nhánh lỗi của `msaa_attachments`.
    fn acquire_attachment(&mut self, index: usize, desc: TargetDesc) -> Result<PoolSlot, TooLarge> {
        #[cfg(test)]
        if self.attachment_fault.take_if(|at| *at == index).is_some() {
            return Err(TooLarge);
        }
        let _ = index;
        self.targets.acquire(
            &self.core.device,
            desc,
            TargetKind::MsaaAttachment,
            &mut self.frame_pins,
        )
    }

    /// Nhánh của khung cần các attachment `attachments` (mỗi cỡ một mô tả): nhánh nhiều mẫu nếu có chỗ cho mọi attachment
    /// (`gpu/samples.rs`, nhánh N1–N3 của WP-MSAA 3.5, gồm phần thả của nhánh đó, TRƯỚC khi người gọi cấp và pin), không thì
    /// `SampleChoice::Single`. `live`: byte instance của lớp chính. 1 mẫu (N4, hoặc đang chờ sau một lần cấp lỗi,
    /// `AttachmentRetry`: một quyết định cho mọi lượt vẽ của lần thử): `R` và ô rảnh khác giữ nguyên, chỉ attachment rảnh bị
    /// thả, hạ mẫu đếm một lần mỗi lần thử (`FrameWork::effects_degraded`; lần vẽ lại đặt lại trước).
    fn grant_attachments(&mut self, attachments: &[TargetDesc], live: u64) -> SampleChoice {
        let choice = if self.attachment_retry.blocks(self.budget_key()) {
            SampleChoice::Single
        } else {
            choose_samples(
                &self.acct,
                self.targets.book(),
                &self.frame_pins,
                self.held_outside_pool(),
                live,
                attachments,
                self.retained.scene_reads(),
            )
        };
        match choice {
            SampleChoice::Keep => {}
            SampleChoice::ReleaseIdle => self.release_idle_viewports(),
            SampleChoice::ReleaseIdleAndScene => {
                self.release_idle_viewports();
                self.scene_hold().shed_scene();
            }
            SampleChoice::Single => {
                // Ô 3D đã nhận chỗ còn xin nhiều mẫu sau phần 2D: attachment rảnh có thể là của nó, thả ở đây thì mỗi khung lại
                // tạo lại. Thiếu chỗ thì `settle_scene3d` tự thả.
                let wanted = self.targets.holds_depth();
                if !wanted {
                    self.release_idle_attachments();
                }
                self.work.effects_degraded = 1;
            }
        }
        choice
    }

    /// Khung có tấm nền đọc cảnh: cấp `R` trước khi dựng và pin nó tới hết khung (Q-K14). Không cấp được thì khung không có `R`.
    fn ensure_scene(&mut self) {
        let rest = self
            .held_without_scene()
            .saturating_sub(self.targets.bytes_transient());
        let mut room = SceneRoom {
            acct: &self.acct,
            pool: ScenePool {
                targets: &mut self.targets,
                pins: &self.frame_pins,
            },
            rest,
            live: 0,
        };
        if self
            .retained
            .ensure_for_scene_reads(&self.core.device, &mut room)
        {
            self.frame_pins.pin_scene();
        }
    }

    /// Chọn đường cho khung (bộ vẽ có `R`), sau khi dựng instance (`live` byte) và tính damage.
    ///
    /// Kiểm cuối qua phép nhận chỗ (trước khi encode tạo buffer instance GPU): tổng (phần giữ + `R` +
    /// instance vừa dựng) vượt `ResourceBudget` thì thả `R`. Mỗi bước dựng đã xin chỗ có tính `R`, nên đây
    /// chỉ là lưới an toàn.
    /// `samples`: số mẫu HIỆU LỰC của pass lớp chính (I-9, I-10). `whole`: phần không hỏng của `R` dùng lại được
    /// ([`Gpu::keeps_samples`]); không thì khung vẽ đủ (F).
    fn choose_path(
        &mut self,
        damage: FrameDamage,
        live: u64,
        samples: u32,
        whole: bool,
    ) -> Decision {
        self.admit(Item::Frame, live, Demand::default());
        let caps = PathCaps {
            partial: whole,
            copy_only: whole,
        };
        #[cfg(test)]
        let caps = PathCaps {
            partial: caps.partial && self.path_caps.partial,
            copy_only: caps.copy_only && self.path_caps.copy_only,
        };
        let rest = self
            .held_without_scene()
            .saturating_sub(self.targets.bytes_transient());
        let mut room = SceneRoom {
            acct: &self.acct,
            pool: ScenePool {
                targets: &mut self.targets,
                pins: &self.frame_pins,
            },
            rest,
            live,
        };
        let input = FrameInput {
            damage,
            samples,
            caps,
        };
        let decision = self.retained.select(&self.core.device, input, &mut room);
        if decision.copy {
            // F, P, C ghi hoặc đọc `R`: pin tới hết khung (C-18), SAU khi bộ chọn đã lấy ô của nó
            // (`Retained::sync_texture` gọi `TargetPool::ensure_scene`).
            self.frame_pins.pin_scene();
        }
        decision
    }

    /// Mọi pass của khung này có cùng đáp án số mẫu với khung đã ghi `R` không. Hạ mẫu áp cho CẢ khung, kể cả viewport ngoài
    /// vùng hỏng (nội dung không đổi, số mẫu đổi), nên đáp án khác nhau thì phần không hỏng của `R` khác ảnh vẽ thẳng. Chỉ
    /// tính phần 2D: ô 3D có số mẫu riêng, đổi thì ô nằm trong damage. Vì vậy hàm chạy trước [`Gpu::count_scene3d`].
    /// `targets`: số target tạm nhiều nhất của kế hoạch; vượt trần thì kế hoạch hạ mẫu SAU khi chọn đường, nên coi như khác.
    fn keeps_samples(&self, targets: usize) -> bool {
        #[cfg(test)]
        if partial::mutated(partial::Mutation::IgnoreDegraded) {
            return true;
        }
        #[cfg(not(test))]
        let limit = MAX_TRANSIENTS;
        #[cfg(test)]
        let limit = self.target_ids.unwrap_or(MAX_TRANSIENTS);
        targets <= limit && self.partial.degraded == (self.work.effects_degraded != 0)
    }

    /// Kế hoạch của khung đã qua `FramePlan::validate` (3.3, PL-1), cùng quyết định cuối và viewport bị bỏ.
    /// Kế hoạch bị từ chối là lỗi của bộ vẽ: bản debug `debug_assert`; bản phát hành bỏ NHÓM chứa pass lỗi
    /// (viewport: pass của nó và lượt ghép trong lớp chính, đếm `viewports_skipped`; lớp chính hoặc chép `R`:
    /// khung đi D, `R` về Cũ qua `Retained::record`) rồi kiểm lại đúng một lần; còn lỗi thì khung đi D không
    /// viewport (bảng 4.3). Lý do D của đường lùi là `DirectReason::Disabled` (Q-6: không thêm lý do công khai).
    /// `attachments`: attachment nhiều mẫu của khung; lỗi ở lớp chính thì kế hoạch lùi bỏ hết (D và cả khung 1 mẫu,
    /// WP-MSAA 3.4), lỗi ở một viewport thì các pass còn lại giữ số mẫu. Khai không được một target của kế hoạch nhiều mẫu
    /// thì `frame_plan` bỏ `attachments` cho mọi kế hoạch còn lại của khung: khung có MỘT quyết định số mẫu.
    /// `(damaged, culled)`: hộp bao vùng hỏng của P, và nút con không vẽ ở đường P, C ([`culled_children`]); khung lùi về D
    /// thì vẽ lại chúng.
    #[allow(clippy::too_many_arguments)]
    fn sealed_plan(
        &mut self,
        children: &[ChildLayer],
        decision: Decision,
        output: Option<&wgpu::Texture>,
        color: Color,
        physical: (u32, u32),
        attachments: &[MsaaAttachment],
        (damaged, culled): (PixelRect, &[bool]),
    ) -> (FramePlan, Decision, Vec<bool>) {
        let mut attachments = attachments;
        let mut decision = decision;
        let mut skipped = culled.to_vec();
        // Đích không nhận bản chép thì pass `Copy` là một blit (`Gpu::output_scene`), nên có `output` là đủ.
        let copy_dst = output.is_some();
        let surface = TargetDesc {
            size: physical,
            format: self.targets.output(),
            samples: SURFACE_SAMPLES,
            usage: if copy_dst {
                TargetUsage::ATTACHMENT.union(TargetUsage::COPY_DST)
            } else {
                TargetUsage::ATTACHMENT
            },
        };
        let path = plan_path(decision, damaged);
        let mut plan = self.frame_plan(
            children,
            &mut skipped,
            path,
            color,
            physical,
            &mut attachments,
        );
        self.advance(PlanStep::Edit);
        let injected = self.inject_plan_fault(&mut plan);
        let checked = self.check_plan(&plan, surface);
        self.advance(PlanStep::Validate {
            ok: checked.is_ok(),
        });
        let error = match checked {
            Ok(peak) => {
                self.note_transient_peak(peak);
                return (plan, decision, skipped);
            }
            Err(error) => error,
        };
        debug_assert!(injected, "kế hoạch khung bị từ chối: {error:?}");
        #[cfg(test)]
        {
            self.plan_fallbacks += 1;
        }
        let child = error.pass.and_then(|pass| match plan.passes()[pass].work {
            PassWork::Draw(LayerIndex(layer)) if (layer as usize) < children.len() => {
                Some(layer as usize)
            }
            PassWork::Scene3d(LayerIndex(layer)) => Some(layer as usize),
            _ => None,
        });
        match child {
            Some(child) => {
                // Cả cây con của nút bị bỏ theo (`FramePlan::tree`); chỉ viewport đếm `viewports_skipped`.
                skipped[child] = true;
                self.count_skipped_node(children[child].kind);
            }
            None => {
                decision = Decision::direct(DirectReason::Disabled);
                for (skip, culled) in skipped.iter_mut().zip(culled) {
                    *skip &= !culled;
                }
            }
        }
        // Lỗi ở lớp chính: kế hoạch lùi 1 mẫu, để nó là kế hoạch đơn giản nhất (WP-MSAA 3.4).
        if child.is_none() {
            attachments = &[];
        }
        let path = plan_path(decision, damaged);
        plan = self.frame_plan(
            children,
            &mut skipped,
            path,
            color,
            physical,
            &mut attachments,
        );
        match self.check_plan(&plan, surface) {
            Ok(peak) => self.note_transient_peak(peak),
            Err(error) => {
                debug_assert!(injected, "kế hoạch khung bị từ chối lần hai: {error:?}");
                for ((skip, culled), child) in skipped.iter_mut().zip(culled).zip(children) {
                    if !*skip || *culled {
                        self.count_skipped_node(child.kind);
                    }
                    *skip = true;
                }
                decision = Decision::direct(DirectReason::Disabled);
                // Kế hoạch không viewport, 1 mẫu: không có target tạm, đỉnh 0.
                let path = PlanPath::Direct;
                attachments = &[];
                plan = self.frame_plan(
                    children,
                    &mut skipped,
                    path,
                    color,
                    physical,
                    &mut attachments,
                );
            }
        }
        self.advance(PlanStep::Revalidate);
        (plan, decision, skipped)
    }

    /// Đếm một nút có target bị bỏ khỏi kế hoạch theo loại của nó; lớp không có bộ đếm riêng ở đây.
    fn count_skipped_node(&mut self, kind: NodeKind) {
        match kind {
            NodeKind::Viewport => self.acct.diagnostics.viewports_skipped += 1,
            NodeKind::Layer => {}
            // Đếm một lần theo kế hoạch cuối (`Gpu::count_scene3d`), gồm cả ô mất theo viewport.
            NodeKind::Scene3d(_) => {}
        }
    }

    /// Bản sao cờ lớp (`Gpu::msaa_layers`) cho [`Gpu::frame_plan`]: closure gắn attachment đọc nó trong lúc `self` bị mượn
    /// `&mut`. Không có attachment (`Off`, khung không path hay hạ 1 mẫu ở `Auto`): rỗng, không chép, không cấp phát, vì
    /// không pass nào gắn attachment. `X4` ([`every_pass_requests`]): rỗng, không chép; mọi pass gắn attachment cùng cỡ.
    /// Chỉ test đếm số lần chép.
    fn layer_flags(&mut self, attachments: &[MsaaAttachment]) -> Vec<bool> {
        if attachments.is_empty() || every_pass_requests(self.msaa) {
            return Vec::new();
        }
        #[cfg(test)]
        {
            self.layer_flag_copies += 1;
        }
        self.msaa_layers.clone()
    }

    /// Kế hoạch của khung (3.3): pass của từng nút có target chưa bị bỏ (viewport; lớp từ WP-LAYER b4), theo cây hậu
    /// tố của `children` (`FramePlan::tree`, WP-LAYER 3.5: con trước cha, cha lấy mẫu target của con), rồi pass của lớp
    /// chính theo `path`. Pass xin nhiều mẫu (`Gpu::msaa_layers`) vẽ vào attachment cùng cỡ trong `attachments` (tăng
    /// dần theo cỡ; rỗng: cả khung 1 mẫu; pass không xin nhiều mẫu vẽ thẳng 1 mẫu) rồi resolve vào đích thật của nó: texture viewport, đích của khung (D) hay `R` (F). Attachment khai ở pass đầu
    /// tiên dùng nó, nên không attachment nào thừa (K10). Khai không được (`DeclareError`: hết `TargetId`, hay ô đã khai) một
    /// attachment hay một viewport của kế hoạch nhiều mẫu: dựng lại kế hoạch CẢ KHUNG ở 1 mẫu ([`Gpu::single_sample_plan`]),
    /// vì mọi pass của khung cùng số mẫu và attachment không được làm mất viewport nào. Ở 1 mẫu, nút khai không được bị
    /// bỏ cùng cả cây con của nó; viewport đếm `viewports_skipped`.
    fn frame_plan(
        &mut self,
        children: &[ChildLayer],
        skipped: &mut [bool],
        path: PlanPath,
        color: Color,
        physical: (u32, u32),
        attachments: &mut &[MsaaAttachment],
    ) -> FramePlan {
        let list = *attachments;
        #[cfg(not(test))]
        let mut plan = FramePlan::new();
        #[cfg(test)]
        let mut plan = FramePlan::limited(self.target_ids);
        let mut declared: Vec<Option<TargetId>> = vec![None; list.len()];
        let every = every_pass_requests(self.msaa);
        let wants = self.layer_flags(list);
        let mut attach = |plan: &mut FramePlan, layer: usize, size: (u32, u32)| {
            if !every && !wants.get(layer).copied().unwrap_or(false) {
                return Ok(None);
            }
            let Ok(i) = list.binary_search_by_key(&size, |a| a.desc.size) else {
                return Ok(None);
            };
            if declared[i].is_none() {
                let MsaaAttachment { desc, slot } = list[i];
                declared[i] = Some(plan.declare(desc, TargetKind::MsaaAttachment, slot)?);
            }
            Ok::<_, DeclareError>(declared[i])
        };
        // Cây nút có target, hậu tố (WP-LAYER 3.5): pass của con trước pass của cha, cha đọc target của con.
        let output = self.targets.output();
        // Nút mà P hay C không vẽ lại đã có trong `skipped` (`culled_children`).
        let nodes: Vec<TreeNode> = children
            .iter()
            .map(|child| TreeNode {
                kind: child.kind,
                desc: TargetDesc::viewport(child.size, output),
                slot: child.slot,
                clear: clear_rgba(child.clear),
                children: child.children,
            })
            .collect();
        let reads = match plan.tree(&nodes, skipped, !list.is_empty(), &mut attach) {
            Ok(tree) => {
                for &i in &tree.failed {
                    self.count_skipped_node(children[i].kind);
                }
                tree.root_reads
            }
            Err(_) => {
                return self.single_sample_plan(
                    children,
                    skipped,
                    path,
                    color,
                    physical,
                    attachments,
                );
            }
        };
        // C không vẽ lớp chính: không pass nào dùng attachment của nó.
        let attachment = match path {
            PlanPath::Cached => Ok(None),
            _ => attach(&mut plan, children.len(), physical),
        };
        let Ok(attachment) = attachment else {
            return self.single_sample_plan(children, skipped, path, color, physical, attachments);
        };
        let layer = LayerIndex(children.len() as u32);
        #[cfg(test)]
        if path == PlanPath::Full && !self.test_cuts.is_empty() {
            let cuts = self.declare_test_cuts(&mut plan);
            let clear = clear_rgba(color);
            plan.root_cut(layer, clear, reads, physical, attachment, &cuts);
            return plan;
        }
        plan.root(path, layer, clear_rgba(color), reads, physical, attachment);
        plan
    }

    /// Cấp và khai bản chép của từng chỗ cắt trong `Gpu::test_cuts`.
    #[cfg(test)]
    fn declare_test_cuts(&mut self, plan: &mut FramePlan) -> Vec<super::plan::RootCut> {
        let format = self.targets.output();
        let mut cuts = Vec::new();
        for &(at, rect) in &self.test_cuts {
            let (_, _, w, h) = rect.scissor();
            let mut desc = TargetDesc::backdrop_copy((w, h), format);
            desc.usage = desc.usage.union(TargetUsage::COPY_SRC);
            let kind = TargetKind::EffectTransient;
            let slot = self
                .targets
                .acquire(&self.core.device, desc, kind, &mut self.frame_pins)
                .expect("cấp bản chép");
            let copy = plan.declare(desc, kind, slot).expect("khai bản chép");
            cuts.push(super::plan::RootCut { at, rect, copy });
        }
        cuts
    }

    /// Kế hoạch CẢ KHUNG ở 1 mẫu, thay cho kế hoạch nhiều mẫu không khai được một target (I-8, I-9): bỏ `attachments` cho
    /// mọi kế hoạch còn lại của khung và đếm hạ mẫu một lần mỗi lần thử (như [`Gpu::grant_attachments`]). Attachment đã cấp
    /// vẫn bị pin và trở thành ô rảnh ở cuối khung. Danh sách rỗng thì [`Gpu::frame_plan`] không gọi lại hàm này.
    fn single_sample_plan(
        &mut self,
        children: &[ChildLayer],
        skipped: &mut [bool],
        path: PlanPath,
        color: Color,
        physical: (u32, u32),
        attachments: &mut &[MsaaAttachment],
    ) -> FramePlan {
        *attachments = &[];
        self.work.effects_degraded = 1;
        self.frame_plan(children, skipped, path, color, physical, attachments)
    }

    /// `FramePlan::validate` với sổ của pool, pin của khung, `R` của `Retained` và mô tả đích `surface`. Kế hoạch
    /// hợp lệ: trả đỉnh byte target tạm của nó (`Lifetimes::peak_bytes`, 3.3).
    fn check_plan(&self, plan: &FramePlan, surface: TargetDesc) -> Result<u64, PlanError> {
        let env = PlanEnv {
            surface,
            scene_valid: self.retained.state() == SceneTargetState::Valid,
            pool: self.targets.book(),
            pins: &self.frame_pins,
        };
        plan.validate(&env).map(|lifetimes| lifetimes.peak_bytes())
    }

    /// Tiêm lỗi của `Gpu::plan_fault` (chỉ test, dùng một lần) vào `plan`: pass mà lỗi nêu đọc `Surface` (K5). Trả `true` nếu đã tiêm; bản không test luôn `false`.
    fn inject_plan_fault(&mut self, plan: &mut FramePlan) -> bool {
        #[cfg(test)]
        if let Some(fault) = self.plan_fault.take() {
            let passes = plan.passes_mut();
            let pass = match fault {
                PlanFault::FirstViewport => passes
                    .iter_mut()
                    .find(|pass| pass.group == super::plan::PassGroup::Viewport),
                PlanFault::FirstLayer => passes
                    .iter_mut()
                    .find(|pass| pass.group == super::plan::PassGroup::Layer),
                PlanFault::Copy => passes
                    .iter_mut()
                    .find(|pass| matches!(pass.work, PassWork::Copy { .. })),
                PlanFault::FirstScene3d => passes
                    .iter_mut()
                    .find(|pass| pass.group == super::plan::PassGroup::Scene3d),
                PlanFault::Root => passes.iter_mut().rev().find(|pass| {
                    pass.group == super::plan::PassGroup::Scene
                        && matches!(pass.work, PassWork::Draw(_) | PassWork::Segment(_))
                }),
            };
            if let Some(pass) = pass {
                pass.reads.push(TargetRef::Surface);
            }
            return true;
        }
        let _ = plan;
        false
    }

    /// Encode mọi pass của `plan` (đã kiểm) vào encoder của khung theo thứ tự (3.4) rồi giữ encoder ở
    /// `Gpu::frame` (chưa submit). Lớp `i < children.len()` là viewport con thứ `i`; lớp cuối là lớp chính, mà
    /// lượt ghép viewport thứ `k` vẽ texture của con thứ `k` (bỏ qua nếu con đó bị bỏ, `skipped`). `partial`: lượt vẽ của
    /// đường P, thay cho các lượt của lớp chính, và phép xoá mà D, F dùng.
    #[allow(clippy::too_many_arguments)]
    fn encode_plan(
        &mut self,
        plan: &FramePlan,
        target: &wgpu::TextureView,
        output: Option<&wgpu::Texture>,
        decision: Decision,
        mut built: BuiltLayer,
        children: Vec<ChildLayer>,
        skipped: &[bool],
        partial: Option<(PartialDraw, wgpu::LoadOp<wgpu::Color>)>,
    ) {
        let root = children.len();
        // Lượt ghép thứ `k` của một lớp vẽ target của con trực tiếp thứ `k` của nó (cây hậu tố, WP-LAYER 3.5); con bị
        // bỏ thì lượt đó không vẽ.
        let parents = tree_parents(children.iter().map(|child| child.children))
            .unwrap_or_else(|| vec![None; root]);
        let mut blits: Vec<Vec<Option<PoolSlot>>> = vec![Vec::new(); root + 1];
        for ((child, &skip), parent) in children.iter().zip(skipped).zip(&parents) {
            blits[parent.unwrap_or(root)].push((!skip).then_some(child.slot));
        }
        let mut quads = self.layer_quads(&children, skipped);
        let mut cleared = None;
        if let Some((partial, load)) = partial {
            cleared = Some(load);
            built.plan.batches = partial.batches;
            let slots = &blits[root];
            blits[root] = partial
                .viewports
                .iter()
                .map(|&k| slots.get(k).copied().flatten())
                .collect();
        }
        let scenes: Vec<_> = children.iter().map(|child| child.scene.clone()).collect();
        let mut layers: Vec<Option<BuiltLayer>> = children
            .into_iter()
            .map(|child| Some(child.built))
            .chain([Some(built)])
            .collect();
        let scene = if decision.writes_scene() {
            self.targets.scene_view().cloned()
        } else {
            None
        };
        let draws = plan
            .passes()
            .iter()
            .filter(|pass| !matches!(pass.work, PassWork::Copy { .. }))
            .count();
        let uniforms = self.effect_uniforms(plan);
        let mark = self.timer_mark();
        let mut encoder = self.open_frame(u32::try_from(draws).unwrap_or(u32::MAX));
        if let Some(wgpu::LoadOp::Clear(color)) = cleared {
            self.partial.begin(&self.core.device, &mut encoder, color);
            self.work.passes += 1;
        }
        // Lớp đang vẽ dở giữa hai đoạn (K16: nhiều nhất một).
        let mut cut: Option<UploadedLayer> = None;
        for pass in plan.passes() {
            match pass.work {
                PassWork::Draw(LayerIndex(layer))
                | PassWork::Segment(Segment {
                    layer: LayerIndex(layer),
                    ..
                }) => {
                    let layer = layer as usize;
                    // View và số mẫu của một target theo mô tả trong kế hoạch.
                    let view_of = |r: TargetRef| match r {
                        TargetRef::Surface => Some((target.clone(), SURFACE_SAMPLES)),
                        TargetRef::Persistent(owner @ TargetOwner::Scene) => scene
                            .clone()
                            .zip(self.targets.book().persistent_desc(owner))
                            .map(|(view, desc)| (view, desc.samples)),
                        TargetRef::Transient(id) => plan
                            .transients()
                            .get(usize::from(id.0))
                            .map(|decl| (self.targets.view(decl.slot).clone(), decl.desc.samples)),
                    };
                    // Số mẫu của pass là số mẫu của đích nó vẽ vào (I-8), không phải của đích resolve.
                    let drawn = view_of(pass.target).map(|(view, samples)| DrawTarget {
                        view,
                        samples,
                        resolve: pass.resolve_to.and_then(view_of).map(|(view, _)| view),
                    });
                    let Some(drawn) = drawn else {
                        debug_assert!(false, "pass vẽ không có đích (PL-1)");
                        continue;
                    };
                    let ops = wgpu::Operations {
                        load: load_op(pass.load),
                        store: store_op(pass.store),
                    };
                    let viewports = blits.get(layer).map_or(&[][..], Vec::as_slice);
                    let built = layers.get_mut(layer).and_then(Option::take);
                    let shared = quads.get_mut(layer).and_then(Option::take);
                    let encoder = &mut encoder;
                    if let PassWork::Segment(segment) = pass.work {
                        if let Some(built) = built {
                            cut = Some(self.upload_layer(built, shared, drawn.samples));
                        }
                        let Some(layer) = cut.take() else {
                            debug_assert!(false, "đoạn không có lớp (K16)");
                            continue;
                        };
                        let range = (segment.first, segment.end);
                        self.encode_batches(
                            encoder, &drawn, ops, pass.group, &layer, range, viewports,
                        );
                        if segment.last {
                            self.build_spare.give_back(
                                layer.rect_bytes,
                                layer.glyph_bytes,
                                layer.plan.batches,
                            );
                        } else {
                            cut = Some(layer);
                        }
                        continue;
                    }
                    let Some(built) = built else {
                        debug_assert!(false, "pass vẽ không có lớp (PL-1)");
                        continue;
                    };
                    self.encode_pass(encoder, &drawn, ops, pass.group, built, shared, viewports);
                }
                PassWork::Copy {
                    src,
                    rect,
                    dst_origin,
                } => match (src, pass.target) {
                    // `R` lên đích của khung: chép hay blit (`Gpu::output_scene`).
                    (_, TargetRef::Surface) => {
                        if let Some(output) = output {
                            self.output_scene(&mut encoder, target, output);
                        }
                    }
                    (src, dst) => {
                        let texture = |r: TargetRef| match r {
                            TargetRef::Surface => None,
                            TargetRef::Persistent(TargetOwner::Scene) => self.targets.scene_view(),
                            TargetRef::Transient(id) => plan
                                .transients()
                                .get(usize::from(id.0))
                                .map(|decl| self.targets.view(decl.slot)),
                        };
                        let (Some(src), Some(dst)) = (texture(src), texture(dst)) else {
                            debug_assert!(false, "pass chép không có texture (PL-1)");
                            continue;
                        };
                        copy_box(&mut encoder, src.texture(), rect, dst.texture(), dst_origin);
                    }
                },
                PassWork::Scene3d(LayerIndex(layer)) => {
                    if let Some(Some(node)) = scenes.get(layer as usize) {
                        self.encode_scene3d(&mut encoder, plan, pass, &node.scene);
                    } else {
                        debug_assert!(false, "pass 3D không có cảnh");
                    }
                }
                PassWork::Effect(effect) => {
                    self.encode_effect(&mut encoder, plan, pass, effect, uniforms.as_ref());
                }
            }
        }
        self.hold_frame(encoder, mark);
    }

    /// Dựng instance và kế hoạch vẽ của một lớp (khung chính khi `allow_viewports`, hoặc nội dung một
    /// viewport). Viewport con được DỰNG (không encode) trong lúc dựng và trả về theo thứ tự lượt ghép;
    /// texture của nó cấp từ pool và pin tới hết khung. `scene_live`: xem `LayerBuild::scene_live`.
    #[allow(clippy::too_many_arguments)]
    fn build_layer(
        &mut self,
        list: &DisplayList,
        text_system: Option<&mut TextSystem>,
        scale: f32,
        physical: (u32, u32),
        allow_viewports: bool,
        image_area: ImageArea,
        scene_live: bool,
    ) -> (BuiltLayer, Vec<ChildLayer>) {
        let mut build = LayerBuild::new(
            text_system,
            scale,
            physical,
            allow_viewports,
            allow_viewports && self.attempt_level.counts(),
            scene_live,
        );
        build.image_area = image_area;
        #[cfg(test)]
        let kept = (
            self.build_spare.rects.as_ptr(),
            self.build_spare.rects.capacity(),
        );
        if allow_viewports {
            let spare = std::mem::take(&mut self.build_spare);
            build.rect_bytes = spare.rects;
            build.glyph_bytes = spare.glyphs;
            build.plan = BatchPlan::reusing(spare.batches);
        }
        self.add_list(
            &mut build,
            list,
            ClipState::scissor_only(PixelRect::full(physical)),
        );
        #[cfg(test)]
        if allow_viewports && (build.rect_bytes.as_ptr(), build.rect_bytes.capacity()) != kept {
            super::batch::ROOT_RECT_ALLOCS.with(|n| n.set(n.get() + 1));
        }
        build.finish()
    }

    /// Instance loại quad của mọi lớp (`NodeKind::Layer`) sẽ vẽ, trong MỘT buffer của khung thay vì hai buffer trở lên mỗi
    /// lớp (WP-LAYER N-2: tạo buffer là phần lớn `upload_ns` của lớp). Trả theo chỉ số nút; rỗng khi khung không có lớp hay
    /// tổng không vừa một buffer, và nút là viewport thì `None`: `encode_pass` tạo buffer riêng như trước.
    fn layer_quads(
        &mut self,
        children: &[ChildLayer],
        skipped: &[bool],
    ) -> Vec<Option<LayerQuads>> {
        let drawn = |i: usize| children[i].kind == NodeKind::Layer && !skipped[i];
        if !(0..children.len()).any(drawn) {
            return Vec::new();
        }
        self.timed(
            |work| &mut work.upload_ns,
            |gpu| {
                let parts: Vec<&[u8]> = (0..children.len())
                    .filter(|&i| drawn(i))
                    .flat_map(|i| children[i].built.quad_bytes())
                    .collect();
                let Some(shared) = InstanceBuffers::shared(
                    &gpu.core.device,
                    &gpu.acct.buffers_created,
                    "layer instances",
                    &parts,
                    BYTES_PER_QUAD,
                ) else {
                    return Vec::new();
                };
                let mut shared = shared.into_iter();
                (0..children.len())
                    .map(|i| drawn(i).then(|| std::array::from_fn(|_| shared.next().flatten())))
                    .collect()
            },
        )
    }

    /// Ghi buffer instance của `built` và encode vào `encoder` một render pass lên `target`, resolve vào
    /// `target.resolve` nếu có (`load`, `store` theo kế hoạch; timestamp của pass vào nhóm `group`, 3.7), rồi vẽ lớp
    /// bằng biến thể `target.samples` mẫu của mọi pipeline (WP-MSAA 3.8, I-8). Biến thể gradient và bóng tạo lười ở
    /// đây, ở pass đầu tiên cần chúng với số mẫu đó; bốn pipeline còn lại có biến thể 1 mẫu từ lúc tạo bộ vẽ, biến
    /// thể 4 mẫu từ lúc số mẫu được bật. `viewports`: ô texture
    /// của lượt ghép viewport thứ `k` (`None`: viewport bị bỏ, lượt ghép không vẽ). Buffer của lớp tạo ở đây và
    /// `Vec` CPU của lớp thả ngay sau (3.5), trừ dung lượng nhỏ mà `BuildSpare` giữ cho lớp chính của khung sau. `shared`:
    /// instance loại quad đã nằm trong buffer chung của khung ([`Gpu::layer_quads`]); `None`: tạo buffer riêng ở đây.
    #[allow(clippy::too_many_arguments)]
    fn encode_pass(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &DrawTarget,
        ops: wgpu::Operations<wgpu::Color>,
        group: PassGroup,
        built: BuiltLayer,
        shared: Option<LayerQuads>,
        viewports: &[Option<PoolSlot>],
    ) {
        let layer = self.upload_layer(built, shared, target.samples);
        let end = u32::MAX;
        #[cfg(test)]
        let end = self.test_stop.unwrap_or(end);
        let range = (0, end);
        self.encode_batches(encoder, target, ops, group, &layer, range, viewports);
        self.build_spare
            .give_back(layer.rect_bytes, layer.glyph_bytes, layer.plan.batches);
    }

    /// Phần tải của [`Gpu::encode_pass`]: pipeline `samples` mẫu, buffer và bind group của lớp, đếm một lần dù lớp được vẽ
    /// bằng nhiều đoạn (WP-BACKDROP 3.4).
    fn upload_layer(
        &mut self,
        built: BuiltLayer,
        shared: Option<LayerQuads>,
        samples: u32,
    ) -> UploadedLayer {
        let BuiltLayer {
            rect_bytes,
            paint_rect_bytes,
            paint,
            shadow_bytes,
            glyph_bytes,
            color_bytes,
            blit_bytes,
            path_vertices,
            path_indices,
            image_bytes,
            quads,
            clips,
            plan,
        } = built;
        self.work.batches += plan.batches.len() as u64;
        self.work.instance_bytes += (rect_bytes.len()
            + paint_rect_bytes.len()
            + paint.bytes.len()
            + shadow_bytes.len()
            + glyph_bytes.len()
            + color_bytes.len()
            + blit_bytes.len()
            + path_vertices.len()
            + path_indices.len()
            + image_bytes.len()
            + quads.bytes()
            + clips.bytes()) as u64;
        // Buffer paint có thể chỉ chứa bản ghi path: pipeline gradient chỉ tạo khi lớp có hình gradient, pipeline path
        // khi lớp có lưới (I-P1: list không path không tạo pipeline path).
        if !paint_rect_bytes.is_empty() {
            self.paint.ensure_pipeline(&self.core.device, samples);
        }
        if !path_indices.is_empty() {
            self.paint.ensure_path_pipeline(&self.core.device, samples);
        }
        if !shadow_bytes.is_empty() {
            self.shadow.ensure_pipeline(&self.core.device, samples);
        }
        if !image_bytes.is_empty() {
            self.image
                .ensure_pipeline(&self.core.device, self.textures.bind_layout(), samples);
        }
        if plan.batches.iter().any(|b| b.kind == BatchKind::ThinRect) {
            self.ensure_thin_rect_pipeline(samples);
        }
        let quad_cameras = self.prepare_quads(&quads, samples);
        if clips.bytes() > 0 {
            self.ensure_clip_pipelines(&plan, samples);
        }
        debug_assert!(
            self.core.rect_pipelines.get(samples).is_some()
                && self.text.pipelines.get(samples).is_some()
                && self.text.color_pipelines.get(samples).is_some()
                && self.targets.pipelines.get(samples).is_some(),
            "pass {samples} mẫu: bộ vẽ chưa tạo biến thể này của pipeline hình, chữ, ghép"
        );
        let [rect_buffer, glyph_buffer, color_buffer, blit_buffer] = match shared {
            Some(shared) => shared,
            None => self.timed(
                |work| &mut work.upload_ns,
                |gpu| {
                    [
                        gpu.instance_buffers("rect instances", &rect_bytes),
                        gpu.instance_buffers("glyph instances", &glyph_bytes),
                        gpu.instance_buffers("color glyph instances", &color_bytes),
                        gpu.instance_buffers("viewport instances", &blit_bytes),
                    ]
                },
            ),
        };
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
        // Lớp không có ảnh: như bóng.
        let image_buffer = if image_bytes.is_empty() {
            None
        } else {
            self.timed(
                |work| &mut work.upload_ns,
                |gpu| {
                    InstanceBuffers::create(
                        &gpu.core.device,
                        &gpu.acct.buffers_created,
                        "image instances",
                        &image_bytes,
                        BYTES_PER_IMAGE,
                    )
                },
            )
        };
        // Lớp không có path: không buffer (hai `Vec` rỗng). Một buffer đỉnh và một buffer chỉ số cho cả lớp: phép nhận
        // chỗ của path đã giữ mỗi buffer `<= max_buffer_size` (`Gpu::add_path`).
        let path_buffers = if path_indices.is_empty() {
            None
        } else {
            self.timed(
                |work| &mut work.upload_ns,
                |gpu| {
                    Some((
                        gpu.path_buffer(
                            "path vertices",
                            &path_vertices,
                            wgpu::BufferUsages::VERTEX,
                        ),
                        gpu.path_buffer("path indices", &path_indices, wgpu::BufferUsages::INDEX),
                    ))
                },
            )
        };
        // Lớp không có clip bo góc: không buffer, không bind group.
        let clip_group = if clips.bytes() == 0 {
            None
        } else {
            self.timed(
                |work| &mut work.upload_ns,
                |gpu| gpu.clip_bind_group(&clips),
            )
        };
        UploadedLayer {
            plan,
            quads,
            quad_cameras,
            rect_buffer,
            glyph_buffer,
            color_buffer,
            blit_buffer,
            paint_rect_buffer,
            paint_group,
            shadow_buffer,
            image_buffer,
            path_buffers,
            clip_group,
            rect_bytes,
            glyph_bytes,
        }
    }

    /// Phần vẽ của [`Gpu::encode_pass`]: một render pass với các lượt vẽ `[first, end)` của lớp đã tải (`end` vượt số lượt: tới
    /// hết).
    #[allow(clippy::too_many_arguments)]
    fn encode_batches(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &DrawTarget,
        ops: wgpu::Operations<wgpu::Color>,
        group: PassGroup,
        layer: &UploadedLayer,
        (first, end): (u32, u32),
        viewports: &[Option<PoolSlot>],
    ) {
        let UploadedLayer {
            plan,
            quads,
            quad_cameras,
            rect_buffer,
            glyph_buffer,
            color_buffer,
            blit_buffer,
            paint_rect_buffer,
            paint_group,
            shadow_buffer,
            image_buffer,
            path_buffers,
            clip_group,
            ..
        } = layer;
        let samples = target.samples;
        self.work.passes += 1;
        #[cfg(test)]
        {
            self.drawn_samples.push(samples);
            let texture = target.view.texture();
            let drawn = DrawnPass {
                samples: texture.sample_count(),
                usage: texture.usage(),
                slot: self.targets.slot_of(texture),
            };
            if let Some(passes) = self.attempt_draws.last_mut() {
                passes.push(drawn);
            }
        }
        let end = (end as usize).min(plan.batches.len());
        let (before, batches) = plan.batches[..end].split_at((first as usize).min(end));
        let timed_pass = self.next_timed_pass(group);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.view,
                    depth_slice: None,
                    resolve_target: target.resolve.as_ref(),
                    ops,
                })],
                timestamp_writes: self.pass_timestamps(timed_pass),
                ..Default::default()
            });
            let mut next_viewport = before
                .iter()
                .filter(|batch| batch.kind == BatchKind::Viewport)
                .count();
            for batch in batches {
                let range = batch.first..batch.first + batch.count;
                let (x, y, width, height) = batch.scissor.scissor();
                pass.set_scissor_rect(x, y, width, height);
                // Lượt có clip bo góc dùng biến thể có mặt nạ của pipeline cùng loại; bản ghi chọn bằng offset.
                let record = batch.clip.offset();
                if let (Some(offset), Some(group)) = (record, clip_group) {
                    pass.set_bind_group(CLIP_GROUP, group, &[offset]);
                }
                let masked = self.clip.get(batch.kind, samples);
                let choose = |plain| if record.is_some() { masked } else { plain };
                match (batch.kind, rect_buffer, glyph_buffer) {
                    (BatchKind::ColorGlyph, _, _) => {
                        if let (Some(buffers), Some(bind_group), Some(pipeline)) = (
                            color_buffer,
                            self.text.color_bind_group(),
                            choose(self.text.color_pipelines.get(samples)),
                        ) {
                            pass.set_pipeline(pipeline);
                            pass.set_bind_group(0, bind_group, &[]);
                            buffers.draw(&mut pass, range);
                        }
                    }
                    (BatchKind::Viewport, _, _) => {
                        let slot = viewports.get(next_viewport).copied().flatten();
                        next_viewport += 1;
                        if let (Some(slot), Some(buffers), Some(pipeline)) = (
                            slot,
                            blit_buffer,
                            choose(self.targets.pipelines.get(samples)),
                        ) {
                            pass.set_pipeline(pipeline);
                            pass.set_bind_group(0, self.targets.bind_group(slot), &[]);
                            buffers.draw(&mut pass, range);
                        }
                    }
                    (BatchKind::Rect, Some(buffers), _) => {
                        if let Some(pipeline) = choose(self.core.rect_pipelines.get(samples)) {
                            pass.set_pipeline(pipeline);
                            buffers.draw(&mut pass, range);
                        }
                    }
                    (BatchKind::ThinRect, Some(buffers), _) => {
                        if let Some(pipeline) = choose(self.core.thin_rect_pipelines.get(samples)) {
                            pass.set_pipeline(pipeline);
                            buffers.draw(&mut pass, range);
                        }
                    }
                    (BatchKind::PaintRect, _, _) => {
                        if let (Some(buffers), Some(group), Some(paint)) = (
                            paint_rect_buffer,
                            paint_group,
                            choose(self.paint.pipeline(samples)),
                        ) {
                            pass.set_pipeline(paint);
                            pass.set_bind_group(0, group, &[]);
                            buffers.draw(&mut pass, range);
                        }
                    }
                    (BatchKind::Shadow, _, _) => {
                        if let (Some(buffers), Some(pipeline)) =
                            (shadow_buffer, choose(self.shadow.pipeline(samples)))
                        {
                            pass.set_pipeline(pipeline);
                            buffers.draw(&mut pass, range);
                        }
                    }
                    (BatchKind::Glyph, _, Some(buffers)) => {
                        if let Some(pipeline) = choose(self.text.pipelines.get(samples)) {
                            pass.set_pipeline(pipeline);
                            pass.set_bind_group(0, &self.text.bind_group, &[]);
                            buffers.draw(&mut pass, range);
                        }
                    }
                    (BatchKind::Path, _, _) => {
                        if let (Some((vertices, indices)), Some(group), Some(pipeline)) = (
                            path_buffers,
                            paint_group,
                            choose(self.paint.path_pipeline(samples)),
                        ) {
                            pass.set_pipeline(pipeline);
                            pass.set_bind_group(0, group, &[]);
                            pass.set_vertex_buffer(0, vertices.slice(..));
                            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                            pass.draw_indexed(range, 0, 0..1);
                        }
                    }
                    (BatchKind::Image { source }, _, _) => {
                        let source = plan.image_source(source);
                        debug_assert!(source.is_some(), "lượt ảnh không có nguồn trong bảng");
                        if let (Some(buffers), Some(pipeline), Some((texture, sampler))) = (
                            image_buffer,
                            choose(self.image.pipeline(samples)),
                            source.and_then(|s| Some((s.texture, self.image.sampler(s.sampling)?))),
                        ) {
                            pass.set_pipeline(pipeline);
                            pass.set_bind_group(1, sampler, &[]);
                            // Tay cầm đã kiểm lúc dựng, và không gì huỷ texture giữa dựng và encode.
                            let bound = self.textures.bind(&mut pass, texture);
                            debug_assert!(bound, "texture của lượt ảnh đã chết");
                            if bound {
                                buffers.draw(&mut pass, range);
                            }
                        }
                    }
                    (kind @ (BatchKind::QuadGroup | BatchKind::QuadEdges), _, _) => {
                        let plain = if kind == BatchKind::QuadEdges {
                            self.quads.edge_pipeline(samples)
                        } else {
                            self.quads.pipeline(samples)
                        };
                        if let (Some(cameras), Some(pipeline)) = (quad_cameras, choose(plain)) {
                            pass.set_pipeline(pipeline);
                            self.draw_quads(&mut pass, cameras, quads, batch.first);
                        }
                    }
                    (BatchKind::Clear, _, _) => self.partial.draw(&mut pass),
                    // Lớp không có buffer của loại đó. Không dùng `_`: loại lượt mới phải có nhánh ở trên.
                    (BatchKind::Rect | BatchKind::ThinRect | BatchKind::Glyph, _, _) => {}
                }
            }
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

    /// Báo ảnh vừa vẽ với biên `ink` (`None`: không vẽ) cho damage theo texture. Khác [`Self::record_leaf`], chạy cả trong
    /// nhánh dùng lại và nội dung viewport, nơi phép so theo danh sách không thấy texture đổi.
    fn record_image(
        &mut self,
        build: &LayerBuild<'_>,
        texture: TextureHandle,
        ink: Option<PixelBox>,
    ) {
        if let Some(area) = self.dependent_area(build, ink) {
            self.damage.image(texture, area);
        }
    }

    /// Vùng của khung phụ thuộc một ảnh hay ô 3D có biên `ink` trong `build`: chính biên đó, hoặc cả viewport chứa nó. `None`:
    /// không vẽ, hoặc khung không ghi damage.
    fn dependent_area(&self, build: &LayerBuild<'_>, ink: Option<PixelBox>) -> Option<PixelBox> {
        if ink.is_none() || !self.attempt_level.counts() {
            return None;
        }
        match build.image_area {
            ImageArea::Own => ink,
            ImageArea::Viewport { quad, clip } => quad_box(quad, clip),
        }
    }

    /// Thêm các lệnh của `list` vào `build`, mỗi lệnh bị cắt bởi `clip` (giao của mọi clip cha, đã
    /// nằm trong đích). Nhóm clip và segment đệ quy (nhóm clip với vùng giao nhỏ hơn), viewport dựng lớp con
    /// qua `build_layer`: độ sâu đệ quy không quá độ sâu của list, mà list luôn có độ sâu `<=`
    /// [`MAX_SEGMENT_DEPTH`](crate::display_list::MAX_SEGMENT_DEPTH) (kẹp lúc dựng, không kiểm ở đây).
    fn add_list(&mut self, build: &mut LayerBuild<'_>, list: &DisplayList, clip: ClipState) {
        #[cfg(test)]
        crate::damage::stack_probe::note();
        // Lệnh lồng bị kẹp khỏi list này lúc dựng (sâu hơn trần): không còn gì để vẽ, chỉ đếm, mỗi lần vẽ.
        self.acct.diagnostics.nested_too_deep += list.too_deep() as u64;
        // Đọc một lần: `leaves_into_parent` trả cờ về như cũ, nên cờ không đổi trong suốt list này.
        let in_layer = build.in_layer;
        debug_assert!(in_layer || build.is_plain(), "trạng thái lớp ngoài lớp");
        for primitive in list.iter() {
            self.work.primitives += 1;
            if in_layer && !DRAW_NESTING.draws(primitive) {
                // Nội dung lớp (target, làm phẳng hay lùi): lá lồng mà b4 không vẽ (3.1; b6 vẽ được) bị bỏ, đếm, ghi
                // một lá damage rỗng. Cùng một quy tắc với lượt biên (`gpu/layer_bounds.rs`), nên lá bị bỏ ở đây
                // không bao giờ góp biên của lớp.
                self.skip_nested(primitive, build.scale, clip.scissor);
                self.record_leaf(build, || None);
                continue;
            }
            match primitive {
                Primitive::Rect(rect) => {
                    if rect.shadow.is_some() || rect.inner_shadow.is_some() {
                        self.add_shadowed_rect(build, rect, clip);
                    } else if in_layer {
                        self.add_layer_leaf(build, rect, clip);
                    } else {
                        self.add_rect_leaf(build, rect, clip);
                    }
                }
                Primitive::Text(text) => {
                    // Gọi `draw` với `None` chỉ hợp lệ khi list không có chữ (người gọi đã kiểm).
                    let here = build.used();
                    let live = build.live();
                    let record_ink = build.records_damage || build.tracks_ink;
                    let place = build.glyph_place();
                    if let Some(system) = build.text_system.as_deref_mut() {
                        // Mỗi glyph và atlas màu (nếu cần tạo) xin chỗ trong phiên này; `R` vắng thì phiên
                        // không đọc `R` và mỗi glyph chỉ so với chỗ tính một lần ở đây.
                        let held = self.held_without_scene();
                        let mut scene = SceneHold {
                            retained: &mut self.retained,
                            pool: ScenePool {
                                targets: &mut self.targets,
                                pins: &self.frame_pins,
                            },
                        };
                        let mut admit = if live {
                            Admit::new(&self.acct, &mut scene, held, here)
                        } else {
                            Admit::absent(&self.acct, &mut scene, held, here)
                        };
                        let queued = self.text.queue_text(
                            &self.core.device,
                            &self.core.queue,
                            system,
                            text,
                            build.scale,
                            build.physical,
                            clip.scissor.pixel_box(),
                            &mut build.glyph_bytes,
                            &mut build.color_bytes,
                            &mut admit,
                            record_ink,
                            place,
                        );
                        self.acct.diagnostics.over_budget += queued.over_budget;
                        let scissor = build.local(clip);
                        build.plan.push(BatchKind::Glyph, queued.glyphs, scissor);
                        build
                            .plan
                            .push(BatchKind::ColorGlyph, queued.color_glyphs, scissor);
                        let ink = queued
                            .ink
                            .and_then(|ink| ink.intersect(clip.scissor.pixel_box()));
                        build.note_ink(ink);
                        self.record_leaf(build, || ink);
                    } else {
                        self.record_leaf(build, || None);
                    }
                }
                Primitive::Viewport(viewport) => {
                    // Viewport trong nội dung lớp đã bị bỏ ở đầu vòng (`DRAW_NESTING`).
                    if !build.allow_viewports {
                        // Viewport lồng trong viewport: bỏ qua (chỉ một tầng) nhưng đếm, để không bỏ im lặng
                        // (ADR 0017 QĐ-10).
                        self.acct.diagnostics.viewports_skipped += 1;
                        self.count_viewport_scene3d(viewport, build.scale, clip.scissor);
                        continue;
                    }
                    let Some((dst, size)) = viewport_placement(
                        &viewport.rect,
                        build.scale,
                        super::target::scene_texture_limit(&self.core.device.limits()),
                    ) else {
                        self.acct.diagnostics.viewports_skipped += 1;
                        self.count_viewport_scene3d(viewport, build.scale, clip.scissor);
                        self.record_leaf(build, || None);
                        continue;
                    };
                    // Ngoài clip hoặc ngoài đích (`clip` đã nằm trong đích): không có pixel nào để vẽ, nên không xin texture
                    // hay ngân sách và không dựng nội dung (issue #239). Không đếm là bị bỏ, như nhóm clip có giao rỗng.
                    let placed = PixelRect::from_clip(&viewport.rect, build.scale);
                    if clip.scissor.intersect(placed).is_none() {
                        self.record_leaf(build, || None);
                        continue;
                    }
                    // Byte theo định dạng thật của đích (WP-MSAA 7.1), cùng mô tả mà pool cấp bên dưới.
                    let desc = TargetDesc::viewport(size, self.targets.output());
                    let new_bytes = desc.bytes();
                    // Texture mới cùng tồn tại với atlas, texture khác, `R` và instance đã dựng (của lớp
                    // này và các lớp ngoài): kiểm tổng, không kiểm riêng từng giai đoạn.
                    // Cả instance blit của chính viewport này (64 B, ghi sau khi vẽ xong viewport con)
                    // được dành chỗ TRƯỚC khi vẽ con, ở cả ngân sách GPU lẫn CPU.
                    let blit = BYTES_PER_QUAD as u64;
                    let demand = Demand {
                        gpu: new_bytes,
                        instance: blit,
                    };
                    let fits = self.target_room(build, demand);
                    if !fits {
                        self.acct.diagnostics.viewports_skipped += 1;
                        self.count_viewport_scene3d(viewport, build.scale, clip.scissor);
                        self.acct.diagnostics.over_budget += 1;
                        self.record_leaf(build, || None);
                        continue;
                    }
                    let Ok(slot) = self.targets.acquire(
                        &self.core.device,
                        desc,
                        TargetKind::Viewport,
                        &mut self.frame_pins,
                    ) else {
                        // `TooLarge` (không xảy ra: `viewport_placement` kẹp cạnh theo device): xử như vượt
                        // ngân sách (WP-RT1 3.2).
                        self.acct.diagnostics.viewports_skipped += 1;
                        self.count_viewport_scene3d(viewport, build.scale, clip.scissor);
                        self.acct.diagnostics.over_budget += 1;
                        self.record_leaf(build, || None);
                        continue;
                    };
                    let quad = [dst.0 as f32, dst.1 as f32, size.0 as f32, size.1 as f32];
                    // Trong lúc dựng lớp con, lớp này giữ instance đã dựng VÀ chỗ đã dành cho blit.
                    let reserved_here = build.used() + blit;
                    self.acct.pending_instance += reserved_here;
                    let (content, nested) = self.build_layer(
                        &viewport.content,
                        build.text_system.as_deref_mut(),
                        build.scale,
                        size,
                        false,
                        ImageArea::Viewport {
                            quad,
                            clip: clip.scissor.pixel_box(),
                        },
                        build.scene_live,
                    );
                    debug_assert!(
                        nested.iter().all(|child| !child.kind.is_2d()),
                        "viewport lồng đã bị bỏ khi dựng"
                    );
                    self.acct.pending_instance -= reserved_here;
                    // 3.5: byte instance của con sống tới khi khung submit (encode sau); `draw_frame` trừ lại.
                    // Blit của nó ghi ngay dưới đây vào lớp này, nên không cộng lần nữa.
                    self.acct.pending_instance += content.used();
                    // Viewport lồng và lớp trong viewport bị bỏ khi dựng nội dung (WP-LAYER b4): nút con chỉ có thể là ô 3D,
                    // và ô 3D là lá, nên mọi nút của `nested` là con trực tiếp.
                    let inner = nested.len() as u32;
                    build.children.extend(nested);
                    build.children.push(ChildLayer {
                        built: content,
                        slot,
                        size,
                        clear: viewport.background,
                        kind: NodeKind::Viewport,
                        children: inner,
                        scene: None,
                    });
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
                    let scissor = build.local(clip);
                    build.plan.push(BatchKind::Viewport, 1, scissor);
                    self.record_leaf(build, || quad_box(quad, clip.scissor.pixel_box()));
                }
                Primitive::Clip(group) => {
                    if build.records_damage {
                        self.damage.clip_group();
                    }
                    // Giao rỗng: cả nhóm không nhìn thấy, bỏ luôn (không dựng chữ/viewport).
                    if let Some(inner) = self.enter_clip(build, group.shape(), clip) {
                        self.add_list(build, group.content(), inner);
                    }
                }
                // Segment vẽ đúng như nội dung đặt tại chỗ: cùng clip, cùng thứ tự.
                Primitive::Segment(segment) => {
                    if !build.records_damage {
                        self.add_list(build, segment.content(), clip);
                        continue;
                    }
                    let (clip, shape) = self.clip_identity(build, clip);
                    if self.damage.enter(segment, clip.scissor.pixel_box(), shape) {
                        self.add_list(build, segment.content(), clip);
                        self.damage.leave();
                    } else {
                        // Nhánh không đổi: bản ghi khung trước được dùng lại nguyên, vẽ mà không ghi.
                        build.records_damage = false;
                        self.add_list(build, segment.content(), clip);
                        build.records_damage = true;
                    }
                }
                Primitive::Path(path) => self.add_path(build, path, clip),
                Primitive::Quads(quads) => self.add_quads(build, quads, clip),
                Primitive::Image(image) => {
                    let ink = self.add_image(build, image, clip);
                    self.record_image(build, image.texture, ink);
                    self.record_leaf(build, || ink);
                }
                // WP-LAYER b4: lớp theo bảng D-L (`gpu/draw/layer.rs`).
                Primitive::Layer(layer) => self.add_layer(build, layer, clip),
                Primitive::Scene3d(scene) => self.add_scene3d(build, scene, clip),
            }
        }
    }

    /// Có chỗ cho texture của một nút có target (viewport; lớp từ WP-LAYER b4) cùng instance ghép của nó (`demand`) ở
    /// build `build` không. Thang ADR 0015 QĐ-4: attachment rảnh, rồi texture rảnh của khung trước, rồi `R` (chỉ vừa
    /// khi không có `R` ⇒ `R` bị thả TRƯỚC khi tạo texture). Không cấp, không pin.
    fn target_room(&mut self, build: &LayerBuild<'_>, demand: Demand) -> bool {
        let here = build.used();
        if build.live() {
            let held = self.held_without_scene();
            let scene = super::admit::scene_bytes(&self.scene_hold());
            let short =
                |gpu: &Self, held| gpu.acct.admission(held, scene, here, demand) != Admission::Fits;
            if short(self, held)
                && (self.release_idle_attachments() == 0 || short(self, self.held_without_scene()))
            {
                // Thang ADR 0015 QĐ-4: texture rảnh của khung trước trả lại TRƯỚC khi thả `R`; attachment
                // rảnh trước nữa (WP-MSAA 3.5).
                self.release_idle_viewports();
            }
            // Chỉ vừa khi không có `R` ⇒ `R` bị thả TRƯỚC khi tạo texture.
            self.admit(Item::Viewport, here, demand)
        } else {
            // `R` vắng: như trước E-D3 (texture rảnh của khung trước trả lại rồi thử lại), attachment rảnh
            // đi trước.
            let fits = |gpu: &Self| gpu.acct.fits(gpu.held_without_scene(), here, demand);
            fits(self) || (self.release_idle_attachments() > 0 && fits(self)) || {
                self.release_idle_viewports();
                fits(self)
            }
        }
    }

    /// Clip của nội dung một nhóm clip hình `shape` đặt dưới `clip` (WP-CLIP 3.3); `None` nếu giao rỗng. Tập clip bo góc
    /// đổi thì xin chỗ cho một bản ghi. Thiếu chỗ (ngân sách hay giới hạn buffer): hình của nhóm chỉ cắt theo hộp của nó, clip
    /// bo góc bên ngoài vẫn giữ, và `over_budget` tăng (góp vào [`Gpu::drop_mark`], nên khung này và khung sau vẽ toàn khung).
    ///
    /// Hàm riêng, không inline: tập clip không nằm trong khung stack của `add_list` đệ quy.
    #[inline(never)]
    fn enter_clip(
        &mut self,
        build: &mut LayerBuild<'_>,
        shape: &ClipShape,
        clip: ClipState,
    ) -> Option<ClipState> {
        let outer = build.clips.get(clip.set).copied();
        let (scissor, set) = match (shape, outer) {
            (ClipShape::Rect(rect), None) => {
                let rect = PixelRect::from_clip(rect, build.scale);
                return clip.scissor.intersect(rect).map(ClipState::scissor_only);
            }
            (ClipShape::Rect(rect), Some(outer)) => {
                outer.enter_rect(clip.scissor, PixelRect::from_clip(rect, build.scale))?
            }
            (ClipShape::RoundedRect { rect, radius }, outer) => outer
                .unwrap_or_default()
                .enter_rounded(clip.scissor, clip_px(rect, *radius, build.scale))?,
        };
        let here = build.used();
        let fits =
            !build.clips.needs_record(&set) || self.instance_fits(build, here, RECORD_STRIDE);
        let limit = self.core.device.limits().max_buffer_size;
        let id = fits.then(|| build.clips.push(set, limit)).flatten();
        if id.is_none() {
            self.acct.diagnostics.over_budget += 1;
        }
        Some(ClipState {
            scissor,
            set: id.unwrap_or(clip.set),
        })
    }

    /// Danh tính của tập clip bo góc trong damage của một segment đặt dưới `clip` (WP-CLIP 3.5), và clip để vẽ segment đó. Hết
    /// số thì segment lùi về scissor, `over_budget` tăng như khi thiếu ngân sách.
    #[inline(never)]
    fn clip_identity(
        &mut self,
        build: &LayerBuild<'_>,
        clip: ClipState,
    ) -> (ClipState, ClipShapeId) {
        let Some(set) = build.clips.get(clip.set) else {
            return (clip, ClipShapeId::NONE);
        };
        if let Some(shape) = self.damage.clip_shape(set.key()) {
            return (clip, shape);
        }
        self.acct.diagnostics.over_budget += 1;
        (ClipState::scissor_only(clip.scissor), ClipShapeId::NONE)
    }

    /// Ghi ảnh `image`, chưa báo damage; trả biên pixel đã vẽ. `None`: không vẽ, và nếu ảnh nhìn thấy được thì đếm
    /// `images_skipped` (WP-IMG 4.2, theo đúng thứ tự: nhìn thấy, tay cầm, vùng nguồn, ngân sách).
    fn add_image(
        &mut self,
        build: &mut LayerBuild<'_>,
        image: &ImagePrimitive,
        clip: ClipState,
    ) -> Option<PixelBox> {
        let opacity = image.effective_opacity();
        if opacity <= 0.0 {
            return None;
        }
        let quad = ImageQuad::place(&image.rect, build.scale, clip.scissor)?;
        let source = self
            .textures
            .drawable(image.texture)
            .and_then(|size| clamp_source(image.source, size));
        let Some(source) = source else {
            self.acct.diagnostics.images_skipped += 1;
            return None;
        };
        let here = build.used();
        if !self.instance_fits(build, here, BYTES_PER_IMAGE as u64) {
            self.acct.diagnostics.images_skipped += 1;
            self.acct.diagnostics.over_budget += 1;
            return None;
        }
        let mut instance = quad.instance(source, image.sampling, opacity, build.physical);
        // Gốc của target (WP-LAYER 3.6): dời bốn cạnh quad (pixel nguyên); toạ độ texel tính từ góc quad nên không đổi.
        // Hệ số lùi (3.10) nhân vào opacity, tức cả bốn kênh premultiplied.
        if build.origin != (0, 0) {
            let (gx, gy) = (build.origin.0 as f32, build.origin.1 as f32);
            for (x, y) in [(0, 1), (2, 3)] {
                instance[x] -= gx;
                instance[y] -= gy;
            }
        }
        if build.alpha != 1.0 {
            instance[12] *= build.alpha;
        }
        write_floats(&instance, &mut build.image_bytes);
        let source = ImageSource {
            texture: image.texture,
            sampling: image.sampling,
        };
        let local = build.local(clip);
        build.plan.push_image(source, local);
        let ink = Some(quad.visible());
        build.note_ink(ink);
        ink
    }

    /// Có chỗ cho `bytes` byte instance mới ở lớp `build` (đã dựng `here` byte) không: phép nhận chỗ đầy đủ
    /// khi `R` sống (có thể thả `R`), phép kiểm trước E-D3 khi `R` vắng (không đọc `R`). Thiếu chỗ GPU thì ô rảnh
    /// của pool được thả từng bậc rồi xét lại (WP-MSAA I-6, `TargetPool::release_next_idle`; nhánh `R` sống: trong `Admit`).
    #[inline]
    fn instance_fits(&mut self, build: &LayerBuild<'_>, here: u64, bytes: u64) -> bool {
        if build.live() {
            self.admit(Item::Rect, here, Demand::instance(bytes))
        } else {
            let demand = Demand::instance(bytes);
            loop {
                let held = self.held_without_scene();
                if self.acct.headroom(held, here) >= bytes {
                    return true;
                }
                if !self.acct.gpu_short(held, 0, here, demand) || self.release_next_idle() == 0 {
                    return false;
                }
            }
        }
    }

    /// Phép KIỂM chỉ đọc của [`Gpu::instance_fits`] (WP-PATH 3.4, `FrameRoom::fits` của path bị hoãn): trả đúng đáp án
    /// mà `instance_fits` sẽ trả cho cùng `bytes`, nhưng không thả gì (không thả `R`, không thả ô rảnh của pool, không đọc
    /// `R`). Đáp án của phép nhận chỗ đơn điệu theo phần giữ, và phép nhận chỗ chỉ thả khi còn thiếu chỗ GPU, nên đáp án
    /// bằng phép so với phần giữ đã trừ mọi byte mà thang thả ô rảnh sẽ thả (`TargetPool::idle_reclaimable`). `R` thả được
    /// nên không tính: "chỉ vừa khi thả `R`" (`Admission::FitsAfterShed`) là vừa, như phép nhận chỗ. Nhánh `R` sống so như
    /// `Admit` (`Accounting::fits`), nhánh `R` vắng so như phép trước E-D3 (`Accounting::headroom`).
    fn instance_room(&self, build: &LayerBuild<'_>, here: u64, bytes: u64) -> bool {
        let held = self
            .held_without_scene()
            .saturating_sub(self.targets.idle_reclaimable(&self.frame_pins));
        if build.live() {
            self.acct.fits(held, here, Demand::instance(bytes))
        } else {
            self.acct.headroom(held, here) >= bytes
        }
    }

    /// Ghi hình `rect` (tô màu đặc, hoặc gradient qua [`Gpu::add_gradient_rect`]), chưa báo damage. Trả quad
    /// instance `[x, y, rộng, cao]` của hình đã ghi; `None` nếu hình rỗng (không vẽ, không đếm: độ phủ của shader ở
    /// mép hình rỗng là 0,5 chứ không phải 0) hoặc bị bỏ vì ngân sách (`rects_dropped`, `over_budget`).
    ///
    /// Không biết gì về lớp (N-1): `clip` là scissor ghi vào lượt vẽ, instance màu đặc ghi ở toạ độ khung. Trong nội
    /// dung lớp phải gọi [`Gpu::add_layer_rect`].
    fn add_rect_shape(
        &mut self,
        build: &mut LayerBuild<'_>,
        rect: &RectPrimitive,
        clip: ClipState,
    ) -> Option<[f32; 4]> {
        self.add_rect_shape_then(build, rect, clip, |_, _, quad| quad)
    }

    /// [`Gpu::add_rect_shape`], đưa quad cho `then` ngay tại chỗ thay vì trả về. Hàm chạy cho mọi hình của mọi khung: quad
    /// trả qua bộ nhớ thì có thể được ghi bằng bốn lệnh 4 byte rồi đọc lại ngay bằng một lệnh 16 byte, CPU không chuyển
    /// tiếp được dữ liệu và phải chờ (đã xảy ra ở N-1, `changes/WP-LAYER.md`).
    fn add_rect_shape_then<R>(
        &mut self,
        build: &mut LayerBuild<'_>,
        rect: &RectPrimitive,
        clip: ClipState,
        then: impl FnOnce(&mut Self, &LayerBuild<'_>, Option<[f32; 4]>) -> R,
    ) -> R {
        let size = rect.rect.size;
        if !(size.width * build.scale > 0.0 && size.height * build.scale > 0.0) {
            return then(self, build, None);
        }
        let paint = rect.paint.as_deref();
        // Chỗ đặt chỉ tính khi hình có paint.
        if let Some(gradient) =
            paint.and_then(|p| encode_placed(p, build.scale, build.paint_place()))
        {
            let quad = self.add_gradient_rect(build, rect, &gradient, clip);
            return then(self, build, quad);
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
            return then(self, build, None);
        }
        let instance = rect_instance_filled(rect, fill, build.scale, build.physical);
        write_quad(&instance, &mut build.rect_bytes);
        build.plan.push_rect(instance[2], instance[3], clip);
        let quad = [instance[0], instance[1], instance[2], instance[3]];
        then(self, build, Some(quad))
    }

    /// [`Gpu::add_rect_shape`] cho hình trong nội dung lớp (`build.in_layer`): scissor dời về target, rồi instance màu đặc
    /// vừa ghi (kể cả gradient lùi về `fill`) dời theo gốc và nhân hệ số. Quad trả về vẫn ở toạ độ khung.
    fn add_layer_rect(
        &mut self,
        build: &mut LayerBuild<'_>,
        rect: &RectPrimitive,
        clip: ClipState,
    ) -> Option<[f32; 4]> {
        debug_assert!(build.in_layer);
        let at = build.rect_bytes.len();
        let quad = self.add_rect_shape(build, rect, build.local(clip));
        build.place_written_rect(at);
        quad
    }

    /// Hình không bóng ngoài nội dung lớp: vẽ rồi báo damage. Hàm riêng để thân của nó không tranh thanh ghi với vòng lặp
    /// của `add_list`.
    #[inline(never)]
    fn add_rect_leaf(&mut self, build: &mut LayerBuild<'_>, rect: &RectPrimitive, clip: ClipState) {
        if build.misses(rect, clip) {
            self.record_leaf(build, || None);
            return;
        }
        self.add_rect_shape_then(build, rect, clip, |gpu, build, quad| {
            gpu.record_leaf(build, || {
                quad.and_then(|q| quad_box(rect_raster_quad(q), clip.scissor.pixel_box()))
            });
        });
    }

    /// Hình không bóng trong nội dung lớp: vẽ, ghi mực (3.6) và báo damage. Tách khỏi `add_list` để vòng lặp của khung
    /// không lớp giữ đúng mã như khi chưa có lớp (N-1).
    #[inline(never)]
    fn add_layer_leaf(
        &mut self,
        build: &mut LayerBuild<'_>,
        rect: &RectPrimitive,
        clip: ClipState,
    ) {
        if build.misses(rect, clip) {
            self.record_leaf(build, || None);
            return;
        }
        let quad = self.add_layer_rect(build, rect, clip);
        build.note_ink(quad.and_then(|q| layer::leaf_ink(q, clip)));
        self.record_leaf(build, || {
            quad.and_then(|q| quad_box(rect_raster_quad(q), clip.scissor.pixel_box()))
        });
    }

    /// Byte paint MỚI mà hình `rect` thật sự cần: phần của hình trong nhu cầu chung với bóng. 0 nếu không
    /// gradient, gradient đã có trong lớp, hoặc gradient CHẮC CHẮN lùi không vì ngân sách
    /// ([`Gpu::paint_cap_fallback`]: device không hỗ trợ, trần stop của khung, trần buffer của lớp; cùng điều
    /// kiện mà [`Gpu::add_gradient_rect`] xét sau đó, trên cùng trạng thái vì vẽ bóng không đổi trạng thái
    /// paint). Hình lùi về `fill` chỉ cần quad.
    fn new_paint_bytes(&self, build: &LayerBuild<'_>, rect: &RectPrimitive) -> u64 {
        let place = build.paint_place();
        let Some(paint) = rect
            .paint
            .as_deref()
            .and_then(|p| encode_placed(p, build.scale, place))
        else {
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
    /// `drop_mark`: kết quả chỉ phụ thuộc list và scale). Rồi culling (quad bóng của `rect_shadow_bounds`, tức
    /// `effect_chain_bounds` của `gpu/effect_bounds.rs`, giao `clip` rỗng ⇒ không instance, không đếm). Ngân
    /// sách: nhu cầu chung = quad hình + byte paint mới thật sự cần
    /// ([`Gpu::new_paint_bytes`]: 0 nếu gradient chắc chắn lùi vì device hay trần) + 96 B mỗi bóng; không vừa ⇒
    /// bỏ MỌI bóng của hình (`effects_skipped += số bóng`, góp vào `drop_mark`: khung coi như có primitive bị
    /// bỏ), rồi hình đi đúng đường của hình không bóng: gradient có thể lùi tiếp về `fill`; quad không vừa ⇒ bỏ
    /// hình (`rects_dropped`, `over_budget`), các bóng đã đếm `effects_skipped` ở bước trước vẫn được tính. Không
    /// cộng `over_budget` vì bóng. Damage: biên `rect_shadow_bounds(..).paint` (hình ∪ quad bóng ngoài, cắt
    /// clip).
    fn add_shadowed_rect(
        &mut self,
        build: &mut LayerBuild<'_>,
        rect: &RectPrimitive,
        clip: ClipState,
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
        let bounds = rect_shadow_bounds(rect, scale, outer.as_ref());
        let mut outer = outer.and_then(|g| Some((g, clip_quad(bounds.outer?, clip.scissor)?)));
        let mut inner = inner.and_then(|g| Some((g, clip_quad(bounds.shape, clip.scissor)?)));
        let count = u64::from(outer.is_some()) + u64::from(inner.is_some());
        // Bóng ngoài có thể chạm `clip` khi hình thì không: chỉ bóng xin chỗ và được vẽ.
        let shape_misses = build.misses(rect, clip);
        if count > 0 {
            let here = build.used();
            let shape = if shape_misses {
                0
            } else {
                BYTES_PER_QUAD as u64 + self.new_paint_bytes(build, rect)
            };
            let demand = shape + BYTES_PER_SHADOW as u64 * count;
            if !self.instance_room(build, here, demand) || !self.instance_fits(build, here, demand)
            {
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
        let shape = if shape_misses {
            None
        } else if build.in_layer {
            self.add_layer_rect(build, rect, clip)
        } else {
            self.add_rect_shape(build, rect, clip)
        };
        if let (Some((g, quad)), Some(_)) = (inner, shape) {
            self.push_shadow(build, &g, quad, clip);
        }
        // Mực của lớp (3.6): cùng quy tắc với lượt biên (`layer_bounds::rect_bounds`) cho phần thật sự vẽ.
        if build.tracks_ink {
            let shape_ink = shape.and_then(|q| {
                let q = if rect.inner_shadow.is_some() {
                    rect_raster_quad(q)
                } else {
                    q
                };
                layer::leaf_ink(q, clip)
            });
            let outer_ink = bounds
                .outer
                .filter(|_| outer_drawn)
                .and_then(|q| layer::leaf_ink(q, clip));
            build.note_ink(union_opt(shape_ink, outer_ink));
        }
        self.record_leaf(build, || {
            let clip_box = clip.scissor.pixel_box();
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
        clip: ClipState,
    ) {
        let mut instance = shadow_instance(geometry, quad, build.physical);
        // Gốc của target (3.6): trừ ở hình `S`, hình bóng/lỗ (lỗ rỗng có cạnh 0, shader xét cạnh, nên dời vô hại) và
        // quad; hệ số lùi (3.10) nhân cả bốn kênh của màu premultiplied.
        if build.origin != (0, 0) {
            let (gx, gy) = (build.origin.0 as f32, build.origin.1 as f32);
            for (x, y) in [(0, 1), (4, 5), (16, 17), (18, 19)] {
                instance[x] -= gx;
                instance[y] -= gy;
            }
        }
        if build.alpha != 1.0 {
            for channel in &mut instance[8..12] {
                *channel *= build.alpha;
            }
        }
        write_floats(&instance, &mut build.shadow_bytes);
        let scissor = build.local(clip);
        build.plan.push(BatchKind::Shadow, 1, scissor);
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
    /// damage. `clip` đã ở toạ độ target; instance lùi ghi ở toạ độ khung như màu đặc ([`Gpu::add_layer_rect`] dời).
    fn add_gradient_rect(
        &mut self,
        build: &mut LayerBuild<'_>,
        rect: &RectPrimitive,
        paint: &EncodedPaint<'_>,
        clip: ClipState,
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
                (!(self.instance_room(build, here, quad + new_bytes)
                    && self.instance_fits(build, here, quad + new_bytes)))
                .then_some(PaintFallback::Budget)
            });
        if fallback.is_some() && !self.instance_fits(build, here, quad) {
            self.acct.diagnostics.rects_dropped += 1;
            self.acct.diagnostics.over_budget += 1;
            return None;
        }
        let mut solid = rect_instance(rect, build.scale, build.physical);
        let quad = [solid[0], solid[1], solid[2], solid[3]];
        if let Some(reason) = fallback {
            self.acct.diagnostics.effects_skipped += 1;
            self.paint.record_fallback(reason);
            write_floats(&solid, &mut build.rect_bytes);
            build.plan.push_rect(solid[2], solid[3], clip);
        } else {
            let header = match existing {
                Some(header) => header,
                None => {
                    self.paint.frame_stops += new_stops;
                    build.paint.push(paint)
                }
            };
            build.place_rect(&mut solid);
            let words = paint_instance(&solid, header, paint, rect.border.is_some());
            write_words(&words, &mut build.paint_rect_bytes);
            build.plan.push(BatchKind::PaintRect, 1, clip);
        }
        Some(quad)
    }

    /// Một path của lớp (WP-PATH 3.8, 3.12, 3.15), theo thứ tự: dịch hợp lệ và cull (`PathCache::screen`); thứ tự quyết
    /// định của 3.8 ([`Gpu::place_path`]); cache (tessellate trong công của khung, rồi [`LayerRoom`]: buffer đỉnh và chỉ
    /// số của lớp không vượt `max_buffer_size`, kiểm TRƯỚC khi xin chỗ `12·V + 4·I + 32` byte, cộng byte gradient mới nếu
    /// có, bằng phép nhận chỗ của lớp). Vẽ thì ghi đỉnh (đã dịch), chỉ số, gradient (nếu chưa có trong lớp), bản ghi và báo
    /// hộp bao lưới đã dịch cho damage; không vẽ thì đếm theo 3.15 và báo `None`.
    fn add_path(&mut self, build: &mut LayerBuild<'_>, path: &PathPrimitive, clip: ClipState) {
        let b = clip.scissor.pixel_box();
        let request = PathRequest {
            path: &path.path,
            style: path.style,
            scale: build.scale,
            offset: path.offset,
            scissor: [b.x0, b.y0, b.x1, b.y1].map(|v| v as f32),
        };
        // Cache ra khỏi `self` trong lúc vẽ: phép nhận chỗ của lớp cần `&mut self`. `PathCache::new` không cấp phát.
        let mut cache = std::mem::replace(&mut self.path.cache, PathCache::new());
        let quad = self.place_path(build, path, &request, &mut cache, clip);
        self.path.cache = cache;
        if build.tracks_ink {
            build.note_ink(quad.and_then(|q| layer::leaf_ink(q, clip)));
        }
        self.record_leaf(build, || {
            quad.and_then(|q| quad_box(q, clip.scissor.pixel_box()))
        });
    }

    /// Phần quyết định của [`Gpu::add_path`]; trả quad `[x, y, rộng, cao]` (pixel) của hộp bao lưới đã dịch nếu vẽ. Thứ tự
    /// quyết định của 3.8 (sau cull):
    /// 1. device không có storage buffer ở fragment ⇒ bỏ path (`paths_dropped`): bản ghi màu nằm trong buffer paint;
    /// 2. buffer paint của lớp không còn 32 B cho bản ghi ⇒ bỏ path (`paths_dropped`, góp `drop_mark`), trước tessellation;
    /// 3. gradient (không phải `Solid`), quy về pixel của lớp và dịch theo `offset` (`encode_translated`), dedupe trong lớp:
    ///    device có storage nhưng không hỗ trợ gradient (binding nhỏ hơn gradient lớn nhất) ⇒ lùi `Unsupported`; gradient
    ///    chưa có trong lớp làm tổng stop của khung vượt trần, hay `byte paint + 32 + byte gradient` vượt trần của lớp ⇒ lùi
    ///    `FrameStopCap` (cùng một lý do cho cả hai trần, [`Gpu::paint_cap_fallback`]);
    /// 4. ngân sách instance `12·V + 4·I + 32 + byte gradient mới` ([`LayerRoom`]): chỉ vừa khi bỏ byte gradient ⇒ lùi
    ///    `Budget`; không vừa cả khi bỏ ⇒ bỏ path (`paths_dropped`, `over_budget`).
    ///
    /// Lùi = cùng lưới, bản ghi màu đặc `color`, `effects_skipped += 1` (lý do đếm ở `PaintState`; `Budget` và
    /// `FrameStopCap` góp `drop_mark`, nên cả trần stop lẫn trần byte của lớp làm damage toàn khung; `Unsupported` thì
    /// không), chỉ đếm khi path thật sự được vẽ. Bước 1 và 2 không có màu lùi: path bị bỏ. `Some(Paint::Solid(c))` gán thẳng vẽ như `color = c`,
    /// không đếm.
    fn place_path(
        &mut self,
        build: &mut LayerBuild<'_>,
        path: &PathPrimitive,
        request: &PathRequest<'_>,
        cache: &mut PathCache,
        clip: ClipState,
    ) -> Option<[f32; 4]> {
        if let Some(early) = cache.screen(request) {
            return self.path_not_drawn(early);
        }
        // 1. Bản ghi màu nằm trong buffer paint: device không có storage buffer thì không vẽ được cả màu đặc.
        if !self.paint.storage() {
            self.acct.diagnostics.paths_dropped += 1;
            return None;
        }
        // 2. Kiểm trước gradient và trước tessellation: path không vẽ được thì không tốn công lưới.
        if build.paint.len().saturating_add(RECORD_BYTES) > self.paint.byte_cap() {
            self.acct.diagnostics.paths_dropped += 1;
            self.path.room_drops += 1;
            return None;
        }
        // 3. Gradient: dữ liệu cần thêm vào lớp, hay lý do chắc chắn lùi (không phụ thuộc ngân sách instance).
        let gradient = match path.paint.as_deref() {
            None | Some(Paint::Solid(_)) => None,
            Some(paint) => encode_translated(paint, build.scale, path.offset, build.paint_place()),
        };
        let existing = gradient.as_ref().and_then(|g| build.paint.find(g));
        let (new_bytes, new_stops) = match (&gradient, existing) {
            (Some(g), None) => (g.bytes(), u64::from(g.stop_count())),
            _ => (0, 0),
        };
        let mut fallback = gradient.as_ref().and_then(|_| {
            self.paint_cap_fallback(build, RECORD_BYTES.saturating_add(new_bytes), new_stops)
        });
        let here = build.used();
        // Đã sàng lọc ở đầu hàm: không sàng lọc lại.
        let mut room = LayerRoom {
            gpu: self,
            build: &*build,
            here,
            over_limit: false,
            paint_bytes: if fallback.is_some() { 0 } else { new_bytes },
            paint_refused: false,
        };
        let drawn = cache.draw_screened(request, &mut room);
        let (over_limit, paint_refused) = (room.over_limit, room.paint_refused);
        let cached = match drawn {
            Drawn::Mesh(cached) => cached,
            // Từ chối vì giới hạn buffer của lớp (đã kiểm trước phép nhận chỗ): giới hạn device, tất định theo list, không
            // `over_budget` (3.5); góp `drop_mark` vì chỗ còn lại phụ thuộc các path trước trong lớp.
            Drawn::Refused if over_limit => {
                self.acct.diagnostics.paths_dropped += 1;
                self.path.room_drops += 1;
                return None;
            }
            other => return self.path_not_drawn(other),
        };
        let mesh = cached.mesh();
        let indices = mesh.indices.len() as u64;
        // `LayerRoom` đã kiểm buffer của lớp và chỉ số đỉnh không vượt `u32` cho đúng lưới này, trước khi nhận chỗ.
        let base = build.path_vertices.len() as u64 / VERTEX_BYTES;
        if indices == 0 {
            return None;
        }
        if gradient.is_some() && fallback.is_none() && paint_refused {
            fallback = Some(PaintFallback::Budget);
        }
        let color = match path.paint.as_deref() {
            // Gán thẳng `Some(Solid(c))` vào trường công khai: vẽ như `color = c`, không đếm (3.8).
            Some(Paint::Solid(color)) => *color,
            _ => path.color,
        };
        let [r, g, b, a] = linear_rgba(color);
        let mut premultiplied = [r * a, g * a, b * a, a];
        // Hệ số lùi (3.10): nhân cả bốn kênh premultiplied. 1: không tính gì.
        if build.alpha != 1.0 {
            for channel in &mut premultiplied {
                *channel *= build.alpha;
            }
        }
        let record = match (&gradient, fallback) {
            (Some(encoded), None) => {
                let header = match existing {
                    Some(header) => header,
                    None => {
                        self.paint.frame_stops += new_stops;
                        build.paint.push(encoded)
                    }
                };
                build
                    .paint
                    .push_record(premultiplied, Some((header, encoded)))
            }
            (Some(_), Some(reason)) => {
                self.acct.diagnostics.effects_skipped += 1;
                self.paint.record_fallback(reason);
                build.paint.push_record(premultiplied, None)
            }
            (None, _) => build.paint.push_record(premultiplied, None),
        };
        let offset = offset_pixels(path.offset, build.scale);
        // Gốc của target (3.6): đỉnh ghi ở toạ độ target; quad trả về (damage, mực) vẫn ở toạ độ khung.
        let placed = if build.origin == (0, 0) {
            offset
        } else {
            [
                offset[0] - build.origin.0 as f64,
                offset[1] - build.origin.1 as f64,
            ]
        };
        write_mesh(
            mesh,
            placed,
            build.physical,
            record,
            base as u32,
            &mut build.path_vertices,
            &mut build.path_indices,
        );
        let scissor = build.local(clip);
        build.plan.push(BatchKind::Path, indices as u32, scissor);
        let [x0, y0, x1, y1] = cached.bounds();
        Some([
            (f64::from(x0) + offset[0]) as f32,
            (f64::from(y0) + offset[1]) as f32,
            x1 - x0,
            y1 - y0,
        ])
    }

    /// Byte tối đa của buffer đỉnh hay buffer chỉ số path của một lớp: `max_buffer_size` của device (test hạ được qua
    /// `PathState::buffer_limit`).
    fn path_buffer_limit(&self) -> u64 {
        #[cfg(test)]
        if let Some(limit) = self.path.buffer_limit {
            return limit;
        }
        self.core.device.limits().max_buffer_size
    }

    /// Đếm một path không vẽ theo 3.15 (cull: không đếm); trả `None` cho damage.
    fn path_not_drawn(&mut self, drawn: Drawn<'_>) -> Option<[f32; 4]> {
        let d = &mut self.acct.diagnostics;
        match drawn {
            Drawn::Culled | Drawn::Mesh(_) => {}
            // Thiếu ngân sách (lưới hay công quá lớn, hay không vừa chỗ của khung): như hình không vừa ngân sách.
            Drawn::Failed(Error::Budget(_)) | Drawn::Refused => {
                d.paths_dropped += 1;
                d.over_budget += 1;
            }
            // Lỗi tất định theo list (`InvalidPath`): không `over_budget`, offscreen vẫn `Ok`.
            Drawn::Failed(_) => d.paths_dropped += 1,
            Drawn::Deferred => d.paths_deferred += 1,
        }
        None
    }

    /// Tạo các biến thể có clip bo góc mà `plan` cần ở `samples` mẫu. Gọi sau khi pipeline thường của lớp đã có (chúng mang
    /// layout dùng chung).
    fn ensure_clip_pipelines(&mut self, plan: &BatchPlan, samples: u32) {
        let shared = SharedLayouts {
            paint: self.paint.layout(),
            text: &self.text.layout,
            viewport: &self.targets.layout,
            image: self.textures.bind_layout(),
            sampler: self.image.sampler_layout(),
            quads: self.quads.layout(),
        };
        for batch in &plan.batches {
            if batch.clip != ClipSetId::NONE {
                self.clip
                    .ensure(&self.core.device, batch.kind, samples, &shared);
            }
        }
    }

    /// Uniform buffer của các bản ghi clip `clips` và bind group của nó. Buffer sống tới khi GPU xong khung, như buffer paint,
    /// và tính vào `buffers_created`. `None` nếu không lượt nào của lớp dùng clip bo góc.
    fn clip_bind_group(&self, clips: &ClipRecords) -> Option<wgpu::BindGroup> {
        self.acct
            .buffers_created
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let usage = wgpu::BufferUsages::UNIFORM;
        #[cfg(test)]
        let usage = super::frame_fault::buffer_usage(
            super::frame_fault::Stage::Clip,
            &self.core.device,
            usage,
        );
        let buffer = filled_buffer_parts(
            &self.core.device,
            "clip records",
            clips.bytes(),
            clips.parts(),
            usage,
        );
        self.clip.bind_group(&self.core.device, &buffer)
    }

    /// Buffer paint (`STORAGE`, chỉ đọc ở fragment) của một lớp và bind group của nó, theo layout dùng chung của
    /// pipeline gradient và path; `None` nếu lớp không có gradient hay bản ghi path, hoặc chưa có pipeline nào dùng
    /// layout. Buffer tính vào `buffers_created`.
    fn paint_bind_group(&self, bytes: &[u8]) -> Option<wgpu::BindGroup> {
        let layout = self.paint.layout().filter(|_| !bytes.is_empty())?;
        self.acct
            .buffers_created
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let usage = wgpu::BufferUsages::STORAGE;
        #[cfg(test)]
        let usage = super::frame_fault::buffer_usage(
            super::frame_fault::Stage::Paint,
            &self.core.device,
            usage,
        );
        let buffer = filled_buffer(&self.core.device, "paint buffer", &[bytes], usage);
        Some(
            self.core
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("paint buffer"),
                    layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                }),
        )
    }

    /// Một buffer `usage` chứa `bytes` (đỉnh hay chỉ số path của lớp, không rỗng); tính vào `buffers_created`.
    fn path_buffer(&self, label: &str, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.acct
            .buffers_created
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        #[cfg(test)]
        let usage = super::frame_fault::buffer_usage(
            super::frame_fault::Stage::Path,
            &self.core.device,
            usage,
        );
        filled_buffer(&self.core.device, label, &[bytes], usage)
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
