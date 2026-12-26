//! Vẽ lớp `Primitive::Layer` MỘT TẦNG (WP-LAYER b4, `changes/WP-LAYER.md` 3.4–3.10, 3.13): lượt biên
//! (`gpu/layer_bounds.rs`), quyết định theo bảng D-L (`gpu/layer_decide.rs`, nguồn duy nhất), dựng nội dung vào target
//! lớp với gốc toạ độ `g`, ghép không hình (blit, tint `(1, 1, 1, o)`) lên cha, làm phẳng, cull và phương án lùi
//! (`alpha_scale`).
//!
//! # Trình tự cho một lớp (3.6)
//! Giai đoạn A (trước dựng): `decide` trả cull (L1–L3), làm phẳng (L4) hoặc dựng. Lớp cần target (`G` của D-L) có
//! `V ≠ ∅` thì kiểm ngân sách trước (`pre_ok`, (i), không `acquire`); thiếu ⇒ lùi trước dựng (L5). Dựng nội dung vào một
//! build mới có gốc `g` = góc trên-trái của hộp dựng `W` (`V`, hoặc `SKD` khi `V = ∅`), cỡ `W`. Giai đoạn B (sau dựng,
//! mực `I`): cull (L6, bỏ byte), `acquire` cỡ `V` (L7) sau lần kiểm cuối (`fin_ok`, (iii)), hoặc dựng lại một lần với
//! `W = V'` (L9/L10, (iv)); lần kiểm cuối thiếu ⇒ lùi sau dựng (L8, L10): lá phát lại vào cha.
//!
//! # Toạ độ (3.6, 3.7)
//! Mọi quyết định, clip, mực và damage ở toạ độ khung; build của lớp chỉ đổi toạ độ lúc ghi instance (trừ `g`) và lúc
//! đặt scissor (dời theo `g`, kẹp vào target). Ghép: quad = target cuối `T_L` trừ gốc của cha, uv phủ cả texture, tint
//! `(1, 1, 1, o · a)` với `a` là hệ số của build cha, scissor = clip hiện hành của cha. Lượt ghép dùng
//! `BatchKind::Viewport` (một lượt mỗi texture, cùng pipeline blit), nên texture ghép đi theo thứ tự nút của cây hậu tố
//! (`gpu/plan.rs`) như viewport.
//!
//! # Lùi (3.10)
//! Nội dung vẽ thẳng vào build cha với `alpha_scale` nhân thêm `o` (hệ số chỉ trong phạm vi nội dung lớp, rồi trả lại).
//! `effects_skipped` +1 mỗi lớp lùi, không `over_budget`, offscreen vẫn `Ok`. Lùi vì ngân sách (không phải `TooLarge`)
//! góp `drop_mark` (3.14). Hạch toán theo nội dung CUỐI CÙNG (`gpu/context/replay.rs`, bảng phân loại ở đó): trước lần
//! dựng đầu bộ vẽ chụp toàn bộ trạng thái hạch toán của khung; trước mỗi lần phát lại (dựng lại, lùi sau dựng) mọi
//! trường "khôi phục" (chẩn đoán, chữ, `primitives`, `shadows`, lớp bị bỏ, số stop, lần lùi/bỏ cộng dồn, bộ đếm và dấu
//! tập khoá path) về bản chụp rồi lần phát lại tự đếm; lượt tra cache (path `hits`/`misses`, `layout_cache_hits` của
//! `TextSystem`) của lần phát lại không cộng (3.6 (iv)); trạng thái và công thật (cache, atlas, công tessellation,
//! shaping) giữ. Cull sau dựng (L6) hoàn trả số stop của khung.
//!
//! # Ô 3D trong lớp
//! Ô 3D là nút con của lớp trong cây target (pass của nó chạy trước pass của lớp), hoặc của lớp chính khi lớp làm phẳng
//! hay lùi. Target của ô đã cấp ở một lần dựng bị bỏ được lần phát lại dùng tiếp (`LayerBuild::spare_cells`).
//!
//! # Tấm nền (lớp có `Backdrop`; WP-BACKDROP 3.6, 3.8, `bb3`)
//! Chưa có đường mờ (`bb5`): mọi tấm lùi về nền đặc. Nền đặc là hình của lớp tô `effective_fallback`, vẽ như lá ĐẦU TIÊN của
//! nội dung lớp ([`Gpu::add_slab`]), nên `o · (C' + (1 − a) · M · F)` có từ đường vẽ lớp thường, kể cả opacity nhóm, clip, phát
//! lại và damage. Tấm không nội dung không cần target. Tấm trong nội dung viewport cũng được vẽ, thẳng vào viewport với hệ số
//! `o` ở từng lá (lớp trong viewport chưa có target), không chiếm hạng.
//!
//! # Hạn chế của b4 (3.1)
//! Một tầng: lớp chỉ vẽ ở lớp chính. Viewport hay lớp trong nội dung lớp (dù lớp có target, làm phẳng hay lùi), và lớp
//! không phải tấm nền trong nội dung viewport, bị bỏ và đếm ở [`LayerCounters::nested_skipped`]; b6 vẽ được. Lá nào trong nội dung lớp
//! được vẽ do một định nghĩa quyết (`layer_bounds::DRAW_NESTING`), dùng chung cho đường vẽ và lượt biên: nội dung lồng
//! bị bỏ không góp biên, nên không làm `V` (và lần kiểm ngân sách trước dựng) lớn ra. Lớp có hình cần target ghép
//! không mặt nạ (nội dung đã cắt theo hộp hình `S`); mặt nạ SDF ở b5. Phép kiểm ngân sách dùng `Item::Viewport` của
//! phép nhận chỗ (b7 thêm `Item::Layer` và thả target lớp rảnh riêng); `B_eff` (bước 0) là vô hạn tới b10.

use crate::damage::{PixelBox, union_opt};
use crate::display_list::layer::{LayerPrimitive, LayerShape};
use crate::display_list::{Primitive, RectPrimitive};
use crate::geometry::Color;
use crate::gpu::backdrop_plan::{Admission, BackdropRank};
use crate::gpu::batch::BatchKind;
use crate::gpu::clip::rounded::ClipRecords;
use crate::gpu::clip::{ClipState, PixelRect};
use crate::gpu::context::{Gpu, ReplayMark};
use crate::gpu::effect_bounds::quad_pixels;
use crate::gpu::instance::write_floats;
use crate::gpu::layer_bounds::{DRAW_NESTING, content_bounds, layer_shape_box, nested_skipped};
use crate::gpu::layer_decide::{
    ContentBounds, Ink, LayerFacts, OpacityClass, Row, Step, contains, decide,
};
use crate::gpu::plan::NodeKind;
use crate::gpu::targets::book::{TargetDesc, TargetKind};
use crate::resource::{BYTES_PER_QUAD, Demand};

use super::{BuiltLayer, ChildLayer, LayerBuild};

/// Số quad nhiều nhất mà nội dung của một lớp xin sẵn chỗ (CPU) trước khi dựng.
const RESERVED_QUADS: usize = 256;

/// Nền xoá của target lớp: trong suốt (3.5).
const CLEAR: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.0,
};

/// Lần kiểm ngân sách của lớp (3.6): (i) trước dựng, (iii) target cuối `V`, (iv) target cuối `V'` sau dựng lại.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    Pre,
    Final,
    Rebuilt,
}

/// Nguyên nhân một lần kiểm kết luận thiếu (3.8): `B_eff` (bước 0; vô hạn tới b10), `Demand` (bước 1–5), `TooLarge`
/// (bước T, hoặc `acquire` trả `TooLarge`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Denial {
    // Bước 0 chỉ có từ b10 (`B_eff` vô hạn tới đó): chưa nơi nào dựng, giữ chỗ cho chỉ số của `layer_denials`.
    #[allow(dead_code)]
    EffectBudget,
    Demand,
    TooLarge,
}

/// Bộ đếm lớp của MỘT lần vẽ (WP-LAYER 3.13; đặt lại ở đầu mỗi lần vẽ, như `FrameWork::shadows`), trừ
/// `budget_fallbacks` cộng dồn. Ba bộ đếm đầu ra `FrameStats` (`layers`, `layers_flattened`, `layers_culled`); phần còn
/// lại `pub(crate)` cho test (Q-L5). Bất biến đếm (I-L9): `layers + flattened + culled + fallbacks` = số lớp được gặp
/// trong phần vẽ (không gồm lớp bị bỏ vì lồng, `nested_skipped`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct LayerCounters {
    /// Lớp ghép qua target (D-L L7, L9).
    pub(crate) layers: u32,
    /// Lớp làm phẳng (L4).
    pub(crate) flattened: u32,
    /// Lớp bị bỏ không vẽ gì (L1, L2, L3, L6).
    pub(crate) culled: u32,
    /// Lớp lùi (L5, L8, L10).
    pub(crate) fallbacks: u32,
    /// Lần dựng lại (3.6 (iv)).
    pub(crate) rebuilds: u32,
    /// Lần dựng lại mà mực vẫn tràn `V'` (3.6 (vi); không xảy ra với cài đặt đúng).
    pub(crate) overflow_after_rebuild: u32,
    /// Viewport hay lớp bị bỏ vì lồng (b4 vẽ một tầng, 3.1).
    pub(crate) nested_skipped: u32,
    /// Lần kiểm kết luận thiếu: chỉ số `[lần kiểm][nguyên nhân]` theo thứ tự khai báo của [`Check`] và [`Denial`].
    pub(crate) denials: [[u32; 3]; 3],
    /// Target lớp lấy lại từ ô rảnh của pool (không tạo mới, 3.8).
    pub(crate) reused: u32,
    /// Lớp lùi vì ngân sách (không gồm `TooLarge`), cộng dồn qua mọi lần vẽ: góp `Gpu::drop_mark` (3.14).
    pub(crate) budget_fallbacks: u64,
    /// Hạng của các tấm nền đã gặp trong lần vẽ (ADR 0019 QĐ-8).
    pub(crate) backdrop_rank: BackdropRank,
    /// Tấm nền mờ thật. 0 tới `bb5`.
    pub(crate) backdrops: u32,
    /// Tấm lùi đặc vì quá [`MAX_BACKDROPS`](crate::gpu::backdrop_plan::MAX_BACKDROPS).
    pub(crate) backdrop_rank_skipped: u32,
}

impl LayerCounters {
    /// Đầu một lần vẽ: mọi bộ đếm của lần vẽ về 0, giữ phần cộng dồn.
    pub(crate) fn begin_draw(&mut self) {
        *self = Self {
            budget_fallbacks: self.budget_fallbacks,
            ..Self::default()
        };
    }

    /// Trước một lần phát lại nội dung lớp (3.6 (iv), (v); bảng phân loại ở `gpu/context/replay.rs`): bộ đếm của nội
    /// dung về `mark` (bản chụp trước lần dựng đầu). Destructure đầy đủ: thêm trường mà không xếp loại (khôi phục hay
    /// giữ) là lỗi biên dịch.
    pub(crate) fn begin_replay(&mut self, mark: &Self) {
        let Self {
            // Khôi phục: lớp và viewport lồng bị bỏ trong nội dung (b4 vẽ một tầng); lần phát lại gặp và đếm lại.
            nested_skipped,
            // Giữ: quyết định của chính lớp đang phát lại (`rebuilds` cộng TRƯỚC lần dựng lại; lùi và lần kiểm thiếu cộng
            // sau lần phát lại), và lớp con đã dựng trọn ở lần dựng đầu (3.6 (iv): giữ, không dựng lại, không đếm lại;
            // b6). `budget_fallbacks` cộng dồn qua mọi lần vẽ.
            layers: _,
            flattened: _,
            culled: _,
            fallbacks: _,
            rebuilds: _,
            overflow_after_rebuild: _,
            denials: _,
            reused: _,
            budget_fallbacks: _,
            // Tấm nền được xếp hạng một lần, trước lần dựng đầu.
            backdrop_rank: _,
            backdrops: _,
            backdrop_rank_skipped: _,
        } = self;
        *nested_skipped = mark.nested_skipped;
    }

    /// Số lần kiểm thiếu ở lần kiểm `check` vì `cause`.
    #[cfg(test)]
    pub(crate) fn denied(&self, check: Check, cause: Denial) -> u32 {
        self.denials[check as usize][cause as usize]
    }
}

/// Mực một lá (pixel nguyên, toạ độ khung) của quad `[x, y, rộng, cao]` đã vẽ, cắt theo clip của lá: cùng quy tắc
/// `[floor(x), ceil(x + w))` của lượt biên (`gpu/layer_bounds.rs`), để lá đã chứng minh không bao giờ vượt `E_p`.
pub(super) fn leaf_ink(quad: [f32; 4], clip: ClipState) -> Option<PixelBox> {
    quad_pixels(quad).and_then(|b| b.intersect(clip.scissor.pixel_box()))
}

/// Một lần dựng nội dung lớp: phần đã dựng và mực của nó.
struct Content {
    built: BuiltLayer,
    /// Ô 3D trong nội dung, theo thứ tự lượt ghép: nút con của lớp.
    cells: Vec<ChildLayer>,
    ink: Option<PixelBox>,
}

impl Gpu {
    /// Đếm viewport hay lớp `leaf` bị bỏ vì lồng trong nội dung lớp (3.1), và các ô 3D mất theo nó. `clip`: clip của lá.
    pub(super) fn skip_nested(&mut self, leaf: &Primitive, scale: f32, clip: PixelRect) {
        self.layer_counts.nested_skipped += 1;
        match leaf {
            Primitive::Viewport(viewport) => self.count_viewport_scene3d(viewport, scale, clip),
            Primitive::Layer(layer) => self.count_layer_scene3d(layer, scale, clip),
            _ => {}
        }
    }

    /// Một lớp gặp trong `build` với clip tổ tiên `clip` (toạ độ khung), theo bảng D-L; ghi đúng MỘT lá damage với
    /// biên kết quả `Out(L)` (3.14, I-L5): `None` khi cull, target cuối khi có target, mực đã phát khi làm phẳng hay
    /// lùi.
    pub(super) fn add_layer(
        &mut self,
        build: &mut LayerBuild<'_>,
        layer: &LayerPrimitive,
        clip: ClipState,
    ) {
        // b4 vẽ lớp một tầng (3.1): chỉ ở lớp chính. Lớp trong nội dung lớp đã bị bỏ ở `Gpu::add_list`
        // (`DRAW_NESTING`, cùng quy tắc với lượt biên); lớp trong nội dung viewport bị bỏ ở đây.
        debug_assert!(!build.in_layer, "lớp lồng trong lớp đã bị bỏ ở add_list");
        if !build.allow_viewports {
            if layer.backdrop().is_some() {
                self.add_viewport_panel(build, layer, clip);
                return;
            }
            self.layer_counts.nested_skipped += 1;
            self.count_layer_scene3d(layer, build.scale, clip.scissor);
            self.record_leaf(build, || None);
            return;
        }
        let scale = build.scale;
        let k = clip.scissor.pixel_box();
        let opacity = OpacityClass::of(layer.opacity());
        let shape = layer_shape_box(layer.shape(), scale);
        let mut facts = LayerFacts {
            bounds: ContentBounds::default(),
            ink: Ink::NotBuilt,
            opacity,
            shape,
            clip: Some(k),
            target: PixelBox::full(build.physical),
            pre_ok: true,
            fin_ok: true,
            rebuilt: None,
            // Hiệu ứng của lớp chưa vẽ (WP-BLUR bl5): lớp vẽ như không có hiệu ứng.
            effects: None,
        };
        // L1 (`o = 0`) và L2 (`SKD = S ∩ K ∩ D` rỗng: lớp ngoài vùng vẽ) không duyệt nội dung (3.14): hai dòng không đọc
        // biên, nên lượt biên (dàn chữ) chỉ chạy khi `o > 0` và `SKD ≠ ∅` (Codex layerb4-r7 mục 2). Chữ trong lượt biên
        // cắt theo hạn ngân sách: chỗ của mọi phiên nhận chỗ trong khung không vượt hạn này
        // (`Accounting::headroom_split`), nên đường vẽ không dàn quá phần đầu đó.
        if opacity != OpacityClass::Zero && facts.geometry().skd.is_some() {
            let room = (
                self.acct.budget.max_gpu_bytes,
                self.acct.budget.max_cpu_bytes,
            );
            facts.bounds = content_bounds(
                layer.content(),
                scale,
                k,
                build.text_system.as_deref_mut(),
                room,
                DRAW_NESTING,
            );
        }
        #[cfg(test)]
        hooks::adjust_bounds(&mut facts.bounds, layer);
        // Clip của nội dung lớp: clip tổ tiên ∩ hộp hình (scissor khi làm phẳng hay lùi, 3.4). Clip bo góc tổ tiên theo
        // từng lá khi làm phẳng hay lùi; khi có target nó cắt MỘT lần, ở lượt ghép.
        let inner = shape
            .pixel_box()
            .and_then(|s| k.intersect(s))
            .map(|b| ClipState {
                scissor: PixelRect::from_box(Some(b)),
                ..clip
            });
        // Tấm nền: nền đặc là lá đầu tiên của nội dung. Đếm trước mọi bản chụp phát lại.
        let mut slab_only = false;
        if layer.backdrop().is_some() {
            let visible = opacity != OpacityClass::Zero && facts.geometry().skd.is_some();
            if self.layer_counts.backdrop_rank.enter(visible) == Admission::OverRank {
                self.layer_counts.backdrop_rank_skipped += 1;
            }
            if visible {
                self.acct.diagnostics.effects_skipped += 1;
                slab_only = facts.geometry().v.is_none() && !facts.bounds.has_text;
                facts.bounds.proven = union_opt(facts.bounds.proven, shape.pixel_box());
            }
        }
        let mut log = LayerLog::new(layer, facts.geometry().v);
        let out = match decide(&facts) {
            _ if slab_only => {
                // Một lá duy nhất: opacity nhân vào lá cho đúng ảnh của target.
                self.layer_counts.flattened += 1;
                log.row = Row::L4;
                self.layer_into_parent(build, layer, inner, layer.opacity(), None, Vec::new())
            }
            Step::Cull => {
                self.layer_counts.culled += 1;
                let g = facts.geometry();
                log.row = if opacity == OpacityClass::Zero {
                    Row::L1
                } else if g.skd.is_none() {
                    Row::L2
                } else {
                    // Biên rỗng nhưng nội dung nằm trong vùng vẽ: lá lồng mà b4 bỏ (3.1) vẫn bị bỏ và đếm như khi nội
                    // dung được vẽ (L4–L10 qua `add_list`), dù L3 không dựng (Codex layerb4-r6 mục 2). L1 (`o = 0`) và
                    // L2 (ngoài vùng vẽ) không duyệt nội dung: vẽ thẳng cũng không thấy gì.
                    if let Some(inner) = inner {
                        nested_skipped(
                            layer.content(),
                            scale,
                            inner.scissor,
                            DRAW_NESTING,
                            &mut |leaf, clip| self.skip_nested(leaf, scale, clip),
                        );
                    }
                    Row::L3
                };
                None
            }
            Step::Flatten => {
                self.layer_counts.flattened += 1;
                log.row = Row::L4;
                self.layer_into_parent(build, layer, inner, 1.0, None, Vec::new())
            }
            Step::Build { v } => {
                self.layer_target(build, layer, &mut facts, inner, v, clip, &mut log)
            }
            other => {
                debug_assert!(false, "giai đoạn A của D-L trả {other:?}");
                None
            }
        };
        log.out = out;
        log.finish();
        self.record_leaf(build, || out);
    }

    /// Tấm nền trong nội dung viewport: nền đặc rồi nội dung, thẳng vào `build` với hệ số `o` ở từng lá (ADR 0019 QĐ-5, QĐ-8 hàng
    /// "Cả `Layer`"). Không chiếm hạng. Đếm một lần lùi cho nền, thêm một cho nội dung nếu có.
    fn add_viewport_panel(
        &mut self,
        build: &mut LayerBuild<'_>,
        layer: &LayerPrimitive,
        clip: ClipState,
    ) {
        let k = clip.scissor.pixel_box();
        let inner = layer_shape_box(layer.shape(), build.scale)
            .pixel_box()
            .and_then(|s| k.intersect(s))
            .filter(|_| OpacityClass::of(layer.opacity()) != OpacityClass::Zero)
            .map(|b| ClipState {
                scissor: PixelRect::from_box(Some(b)),
                ..clip
            });
        let mut out = None;
        if inner.is_some() {
            out = self.layer_into_parent(build, layer, inner, layer.opacity(), None, Vec::new());
            self.acct.diagnostics.effects_skipped += 1;
            if layer.content().is_empty() {
                self.layer_counts.flattened += 1;
            } else {
                self.layer_counts.fallbacks += 1;
                self.acct.diagnostics.effects_skipped += 1;
            }
        } else {
            self.layer_counts.culled += 1;
        }
        self.record_leaf(build, || out);
    }

    /// Nền đặc của tấm nền `layer` (không phải tấm: không gì): hình của lớp tô màu lùi đục, vào build của nội dung lớp.
    fn add_slab(&mut self, build: &mut LayerBuild<'_>, layer: &LayerPrimitive, clip: ClipState) {
        if let (Some(filter), Some(LayerShape::RoundedRect { rect, radius })) =
            (layer.backdrop(), layer.shape())
        {
            let mut slab = RectPrimitive::new(*rect, filter.effective_fallback());
            slab.corner_radius = *radius;
            self.add_layer_leaf(build, &slab, clip);
        }
    }

    /// Lớp cần target (`G` của D-L) từ bước `Build { v }` của giai đoạn A: kiểm trước, dựng, quyết giai đoạn B (và C
    /// sau dựng lại). Trả `Out(L)`.
    #[allow(clippy::too_many_arguments)]
    fn layer_target(
        &mut self,
        build: &mut LayerBuild<'_>,
        layer: &LayerPrimitive,
        facts: &mut LayerFacts,
        inner: Option<ClipState>,
        v: Option<PixelBox>,
        clip: ClipState,
        log: &mut LayerLog,
    ) -> Option<PixelBox> {
        // (i) Kiểm trước khi `V ≠ ∅`: không `acquire`, không pin.
        if let Some(v) = v
            && let Err(cause) = self.layer_room(build, layer, v, Check::Pre)
        {
            facts.pre_ok = false;
            debug_assert_eq!(decide(facts), Step::Fallback, "L5");
            log.row = Row::L5;
            log.denial = Some((Check::Pre, cause));
            return self.layer_fallback(build, layer, inner, Check::Pre, cause, None, Vec::new());
        }
        let skd = facts.geometry().skd;
        // `W = V`, hoặc `SKD` khi `V = ∅` (chỉ khi có chữ; `G` bảo đảm `SKD ≠ ∅`).
        let Some(w) = v.or(skd) else {
            debug_assert!(false, "lớp cần target có SKD rỗng");
            return None;
        };
        // Trạng thái hạch toán trước lần dựng đầu (`gpu/context/replay.rs`): lần phát lại và cull sau dựng hạch toán lại
        // từ bản chụp này.
        let mark = self.replay_mark(build.text_system.as_deref());
        let first = self.layer_content(build, layer, inner, w, None, Vec::new(), log);
        facts.ink = Ink::Built(first.ink);
        match decide(facts) {
            Step::Cull => {
                // L6: mực thật rỗng, bỏ byte đã dựng. Stop của nội dung bị bỏ không được tải: hoàn trả trần stop của
                // khung (`gpu/paint.rs`), như lớp cull ở giai đoạn A. Chẩn đoán của lần dựng (lá bỏ vì ngân sách) giữ
                // nguyên: lần dựng này là kết quả cuối của lớp.
                self.refund_frame_stops(&mark);
                debug_assert!(first.cells.is_empty(), "ô 3D đã vẽ thì mực khác rỗng");
                self.release_cells(first.cells);
                self.layer_counts.culled += 1;
                log.row = Row::L6;
                None
            }
            Step::Acquire { rect } => {
                log.row = Row::L7;
                self.layer_finish(
                    build,
                    layer,
                    facts,
                    first,
                    rect,
                    inner,
                    clip,
                    Check::Final,
                    &mark,
                    log,
                )
            }
            Step::Rebuild { v2 } => {
                // (iv) Tràn: dựng lại MỘT lần với `W = V'`, ở chế độ phát lại.
                self.layer_counts.rebuilds += 1;
                let Content { built, cells, .. } = first;
                drop(built);
                let second = self.layer_content(build, layer, inner, v2, Some(&mark), cells, log);
                let ink = second.ink.and_then(|i| skd.and_then(|s| i.intersect(s)));
                if !contains(Some(v2), ink) {
                    // (vi): không xảy ra với cài đặt đúng; scissor (= target) cắt phần tràn.
                    self.layer_counts.overflow_after_rebuild += 1;
                }
                facts.rebuilt = Some(v2);
                match decide(facts) {
                    Step::Acquire { rect } => {
                        log.row = Row::L9;
                        self.layer_finish(
                            build,
                            layer,
                            facts,
                            second,
                            rect,
                            inner,
                            clip,
                            Check::Rebuilt,
                            &mark,
                            log,
                        )
                    }
                    other => {
                        debug_assert!(false, "giai đoạn C của D-L trả {other:?}");
                        None
                    }
                }
            }
            other => {
                debug_assert!(false, "giai đoạn B của D-L trả {other:?}");
                None
            }
        }
    }

    /// Dựng nội dung lớp vào một build mới có gốc và cỡ của hộp dựng `w` (3.6). Trong lúc dựng, build cha giữ instance
    /// đã dựng và chỗ cho instance ghép (như nhánh viewport). `replay`: lần phát lại, trạng thái hạch toán về bản chụp
    /// trước lần dựng đầu TRƯỚC khi dựng (bỏ phần của lần dựng bị loại), rồi đếm phần của lần này, trừ lượt tra cache
    /// (`gpu/context/replay.rs`). `cells`: ô 3D của lần dựng vừa bị bỏ, dùng lại ở đây (`LayerBuild::spare_cells`).
    #[allow(clippy::too_many_arguments)]
    fn layer_content(
        &mut self,
        build: &mut LayerBuild<'_>,
        layer: &LayerPrimitive,
        inner: Option<ClipState>,
        w: PixelBox,
        replay: Option<&ReplayMark>,
        cells: Vec<ChildLayer>,
        log: &mut LayerLog,
    ) -> Content {
        log.builds.push(w);
        let size = (
            u32::try_from(w.x1 - w.x0).unwrap_or(u32::MAX),
            u32::try_from(w.y1 - w.y0).unwrap_or(u32::MAX),
        );
        let reserved = build.used() + BYTES_PER_QUAD as u64;
        #[cfg(test)]
        let uploaded = self.text.uploaded_bytes();
        let before = replay.map(|mark| self.begin_replay(mark, build.text_system.as_deref_mut()));
        #[cfg(test)]
        let reserved = reserved + hooks::squeeze(replay.is_some());
        self.acct.pending_instance += reserved;
        let mut content = LayerBuild::new(
            build.text_system.as_deref_mut(),
            build.scale,
            size,
            false,
            false,
            build.scene_live,
        );
        content.origin = (w.x0, w.y0);
        content.clips = ClipRecords::at(content.origin);
        content.tracks_ink = true;
        content.in_layer = true;
        content.layer_target = true;
        content.spare_cells = cells.into();
        // Một lần cấp phát cho nội dung thường gặp (đa số lệnh là hình), thay vì lớn dần từ rỗng ở mỗi lớp (N-2).
        content.rect_bytes =
            Vec::with_capacity(layer.content().len().min(RESERVED_QUADS) * BYTES_PER_QUAD);
        if let Some(inner) = inner {
            let clip = ClipState::scissor_only(inner.scissor);
            self.add_slab(&mut content, layer, clip);
            self.add_list(&mut content, layer.content(), clip);
        }
        let ink = content.ink;
        let unused = std::mem::take(&mut content.spare_cells);
        let (built, cells) = content.finish();
        debug_assert!(unused.is_empty(), "lần phát lại bỏ sót ô 3D");
        debug_assert!(
            cells.iter().all(|cell| !cell.kind.is_2d()),
            "b4: nút con trong nội dung lớp chỉ là ô 3D"
        );
        self.release_cells(unused);
        self.acct.pending_instance -= reserved;
        if let Some(before) = before {
            self.end_replay(before, build.text_system.as_deref_mut());
        }
        #[cfg(test)]
        hooks::note_uploads(self.text.uploaded_bytes() - uploaded);
        Content { built, cells, ink }
    }

    /// Lần kiểm cuối ((iii) cỡ `V`, (iv) cỡ `V'`) rồi `acquire` và ghép (L7, L9); thiếu ⇒ lùi sau dựng (L8, L10), phát
    /// lại từ bản chụp `mark` trước lần dựng đầu.
    #[allow(clippy::too_many_arguments)]
    fn layer_finish(
        &mut self,
        build: &mut LayerBuild<'_>,
        layer: &LayerPrimitive,
        facts: &mut LayerFacts,
        content: Content,
        rect: PixelBox,
        inner: Option<ClipState>,
        clip: ClipState,
        check: Check,
        mark: &ReplayMark,
        log: &mut LayerLog,
    ) -> Option<PixelBox> {
        let size = (
            u32::try_from(rect.x1 - rect.x0).unwrap_or(u32::MAX),
            u32::try_from(rect.y1 - rect.y0).unwrap_or(u32::MAX),
        );
        // Byte instance của nội dung sống tới khi khung submit (3.5, như viewport); `draw_frame` trừ lại.
        let used = content.built.used();
        self.acct.pending_instance += used;
        let slot = self.layer_room(build, layer, rect, check).and_then(|()| {
            let desc = TargetDesc::viewport(size, self.targets.output());
            let created = self.targets.created();
            let slot = self
                .targets
                .acquire(
                    &self.core.device,
                    desc,
                    TargetKind::Layer,
                    &mut self.frame_pins,
                )
                .map_err(|_| Denial::TooLarge)?;
            if self.targets.created() == created {
                self.layer_counts.reused += 1;
            }
            Ok(slot)
        });
        let slot = match slot {
            Ok(slot) => slot,
            Err(cause) => {
                self.acct.pending_instance -= used;
                facts.fin_ok = false;
                debug_assert_eq!(decide(facts), Step::Fallback, "L8/L10");
                log.row = if check == Check::Rebuilt {
                    Row::L10
                } else {
                    Row::L8
                };
                log.denial = Some((check, cause));
                let Content { built, cells, .. } = content;
                drop(built);
                return self.layer_fallback(build, layer, inner, check, cause, Some(mark), cells);
            }
        };
        self.layer_counts.layers += 1;
        // Ô 3D là lá, nên mọi nút của `cells` là con trực tiếp; byte của chúng đã nằm trong `pending_instance`.
        let inner = content.cells.len() as u32;
        build.children.extend(content.cells);
        build.children.push(ChildLayer {
            built: content.built,
            slot,
            size,
            clear: CLEAR,
            kind: NodeKind::Layer,
            children: inner,
            scene: None,
        });
        // Ghép (3.7): quad = `T_L` trừ gốc của cha, uv cả texture, tint `(1, 1, 1, o · a)`.
        let quad = [
            (rect.x0 - build.origin.0) as f32,
            (rect.y0 - build.origin.1) as f32,
            size.0 as f32,
            size.1 as f32,
        ];
        let tint = layer.opacity() * build.alpha;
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
                1.0,
                1.0,
                1.0,
                tint,
                build.physical.0 as f32,
                build.physical.1 as f32,
                0.0,
                0.0,
            ],
            &mut build.blit_bytes,
        );
        let scissor = build.local(clip);
        build.plan.push(BatchKind::Viewport, 1, scissor);
        build.note_ink(rect.intersect(clip.scissor.pixel_box()));
        log.target = Some(rect);
        log.quad = Some(quad);
        Some(rect)
    }

    /// Phương án lùi (3.10, D-L L5, L8, L10): nội dung vẽ thẳng vào build cha với hệ số nhân thêm `o`, đếm. `replay`:
    /// lùi sau dựng (lá phát lại từ bản chụp trước lần dựng đầu, ô 3D `cells` của lần đó dùng lại).
    #[allow(clippy::too_many_arguments)]
    fn layer_fallback(
        &mut self,
        build: &mut LayerBuild<'_>,
        layer: &LayerPrimitive,
        inner: Option<ClipState>,
        check: Check,
        cause: Denial,
        replay: Option<&ReplayMark>,
        cells: Vec<ChildLayer>,
    ) -> Option<PixelBox> {
        let out = self.layer_into_parent(build, layer, inner, layer.opacity(), replay, cells);
        let counts = &mut self.layer_counts;
        counts.fallbacks += 1;
        counts.denials[check as usize][cause as usize] += 1;
        if cause != Denial::TooLarge {
            counts.budget_fallbacks += 1;
        }
        self.acct.diagnostics.effects_skipped += 1;
        out
    }

    /// Nội dung lớp vẽ thẳng vào `build` (làm phẳng: `factor = 1`; lùi: `factor = o`), cắt theo `inner` = `K ∩ S`, không
    /// ghi damage từng lá; trả mực đã phát (`Out(L)` = `ink ∩ S ∩ K`, mực đã cắt theo clip của lá nằm trong `inner`).
    /// `replay`: lá phát lại sau một lần dựng bị bỏ; trạng thái hạch toán về bản chụp trước khi phát (kể cả khi `inner`
    /// rỗng), lượt tra cache của lần phát lại không đếm (`gpu/context/replay.rs`).
    fn layer_into_parent(
        &mut self,
        build: &mut LayerBuild<'_>,
        layer: &LayerPrimitive,
        inner: Option<ClipState>,
        factor: f32,
        replay: Option<&ReplayMark>,
        cells: Vec<ChildLayer>,
    ) -> Option<PixelBox> {
        #[cfg(test)]
        let uploaded = self.text.uploaded_bytes();
        let before = replay.map(|mark| self.begin_replay(mark, build.text_system.as_deref_mut()));
        #[cfg(test)]
        let squeeze = hooks::squeeze(replay.is_some());
        #[cfg(test)]
        {
            self.acct.pending_instance += squeeze;
        }
        build.spare_cells = cells.into();
        let ink = inner.and_then(|inner| self.leaves_into_parent(build, layer, inner, factor));
        let unused = std::mem::take(&mut build.spare_cells);
        debug_assert!(unused.is_empty(), "lần phát lại bỏ sót ô 3D");
        self.release_cells(unused);
        #[cfg(test)]
        {
            self.acct.pending_instance -= squeeze;
        }
        if let Some(before) = before {
            self.end_replay(before, build.text_system.as_deref_mut());
        }
        #[cfg(test)]
        hooks::note_uploads(self.text.uploaded_bytes() - uploaded);
        ink
    }

    /// Phần vẽ của [`Gpu::layer_into_parent`] khi `inner` khác rỗng.
    fn leaves_into_parent(
        &mut self,
        build: &mut LayerBuild<'_>,
        layer: &LayerPrimitive,
        inner: ClipState,
        factor: f32,
    ) -> Option<PixelBox> {
        let saved = (
            build.records_damage,
            build.in_layer,
            build.alpha,
            build.tracks_ink,
            build.ink,
        );
        build.records_damage = false;
        build.in_layer = true;
        build.alpha *= factor;
        build.tracks_ink = true;
        build.ink = None;
        self.add_slab(build, layer, inner);
        self.add_list(build, layer.content(), inner);
        let ink = build.ink;
        let (records_damage, in_layer, alpha, tracks_ink, outer_ink) = saved;
        build.records_damage = records_damage;
        build.in_layer = in_layer;
        build.alpha = alpha;
        build.tracks_ink = tracks_ink;
        build.ink = if tracks_ink {
            union_opt(outer_ink, ink)
        } else {
            outer_ink
        };
        ink
    }

    /// Hàm `kiểm(c)` của 3.8 cho target lớp cỡ `rect` ở lần kiểm `check`: bước T (`TooLarge`), bước 0 (`B_eff`, vô
    /// hạn tới b10), rồi phép nhận chỗ của target như viewport (`Gpu::target_room`: thả attachment rảnh, ô rảnh của
    /// pool, rồi `R`). Không `acquire`, không pin. Móc test `DENY` thay kết quả mà không chạy thang.
    fn layer_room(
        &mut self,
        build: &LayerBuild<'_>,
        layer: &LayerPrimitive,
        rect: PixelBox,
        check: Check,
    ) -> Result<(), Denial> {
        #[cfg(test)]
        if let Some(cause) = hooks::denied(check, layer) {
            return Err(cause);
        }
        let _ = (layer, check);
        let max = self.core.device.limits().max_texture_dimension_2d;
        let size = (
            u32::try_from(rect.x1 - rect.x0).unwrap_or(u32::MAX),
            u32::try_from(rect.y1 - rect.y0).unwrap_or(u32::MAX),
        );
        if size.0 > max || size.1 > max {
            return Err(Denial::TooLarge);
        }
        let desc = TargetDesc::viewport(size, self.targets.output());
        let demand = Demand {
            gpu: desc.bytes(),
            instance: BYTES_PER_QUAD as u64,
        };
        if self.target_room(build, demand) {
            Ok(())
        } else {
            Err(Denial::Demand)
        }
    }
}

/// Bản ghi một lớp của lần vẽ (móc test, 3.6 "bản ghi lớp"). Bản không test giữ đủ các trường mà bộ vẽ ghi (dòng D-L,
/// lần kiểm thiếu, target cuối, quad ghép, `Out(L)`), để đường vẽ dùng chung một mã với bản test, nhưng không ai đọc
/// (`finish` bỏ đi); danh sách hộp dựng là `NoBuilds` (không cấp phát). Bản test là `hooks::LayerLog`.
#[cfg(not(test))]
struct LayerLog {
    row: Row,
    denial: Option<(Check, Denial)>,
    builds: NoBuilds,
    target: Option<PixelBox>,
    quad: Option<[f32; 4]>,
    out: Option<PixelBox>,
}

/// Danh sách hộp dựng rỗng của bản không test (không cấp phát).
#[cfg(not(test))]
struct NoBuilds;

#[cfg(not(test))]
impl NoBuilds {
    fn push(&mut self, _: PixelBox) {}
}

#[cfg(not(test))]
impl LayerLog {
    fn new(_: &LayerPrimitive, _: Option<PixelBox>) -> Self {
        Self {
            row: Row::L1,
            denial: None,
            builds: NoBuilds,
            target: None,
            quad: None,
            out: None,
        }
    }

    fn finish(self) {
        let _ = (self.row, self.denial, self.target, self.quad, self.out);
    }
}

#[cfg(test)]
use hooks::LayerLog;

/// Móc test của lớp (WP-LAYER 3.6, 3.10, 3.12): từ chối ngân sách (`DENY_LAYER_TARGETS`), thu biên
/// (`BOUNDS_SHRINK_PX`), dời ước lượng chữ (`TEXT_BOUNDS_SHIFT_PX`, áp trong lượt biên trước khi cắt clip) và bản ghi
/// lớp của lần vẽ gần nhất. Móc đặt trên luồng của test, giữ tới khi đặt lại ([`hooks::reset`]).
#[cfg(test)]
pub(crate) mod hooks {
    use std::cell::RefCell;

    use super::{Check, Denial};
    use crate::damage::PixelBox;
    use crate::display_list::layer::LayerPrimitive;
    use crate::gpu::layer_decide::{ContentBounds, Row};

    /// Lớp chịu móc: mọi lớp, hoặc lớp có nội dung là `Arc` này (`Arc::as_ptr`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Select {
        All,
        Content(usize),
    }

    impl Select {
        /// Lớp có nội dung `content` (con trỏ của `Arc`).
        pub(crate) fn content(list: &std::sync::Arc<crate::display_list::DisplayList>) -> Self {
            Self::Content(std::sync::Arc::as_ptr(list) as usize)
        }

        fn matches(self, layer: &LayerPrimitive) -> bool {
            match self {
                Self::All => true,
                Self::Content(ptr) => std::sync::Arc::as_ptr(layer.content()) as usize == ptr,
            }
        }
    }

    /// Từ chối lần kiểm `check` với nguyên nhân `cause` (không chạy thang thả).
    #[derive(Debug, Clone, Copy)]
    pub(crate) struct Deny {
        pub(crate) check: Check,
        pub(crate) cause: Denial,
        pub(crate) select: Select,
    }

    /// Cạnh bị thu của `E_p` và `E_t`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Edges {
        Right,
        LeftTop,
    }

    /// Thu `E_p` và `E_t` lại `px` pixel ở `edges` (ép tràn tất định, 3.6).
    #[derive(Debug, Clone, Copy)]
    pub(crate) struct Shrink {
        pub(crate) px: i64,
        pub(crate) edges: Edges,
        pub(crate) select: Select,
    }

    /// Bản ghi một lớp của lần vẽ: dòng D-L, `V` của giai đoạn A, hộp dựng `W` từng lần, target cuối `T_L`, quad ghép
    /// (toạ độ của cha), biên kết quả `Out(L)`, lần kiểm thiếu (nếu có) và byte glyph tải lên atlas ở từng lần nội dung
    /// được phát (dựng, dựng lại, làm phẳng, lùi; theo thứ tự).
    #[derive(Debug, Clone, PartialEq)]
    pub(crate) struct LayerLog {
        pub(crate) content: usize,
        pub(crate) row: Row,
        pub(crate) v: Option<PixelBox>,
        pub(crate) builds: Vec<PixelBox>,
        pub(crate) target: Option<PixelBox>,
        pub(crate) quad: Option<[f32; 4]>,
        pub(crate) out: Option<PixelBox>,
        pub(crate) denial: Option<(Check, Denial)>,
        pub(crate) uploads: Vec<u64>,
    }

    impl LayerLog {
        pub(super) fn new(layer: &LayerPrimitive, v: Option<PixelBox>) -> Self {
            UPLOADS.with(|u| u.borrow_mut().clear());
            Self {
                content: std::sync::Arc::as_ptr(layer.content()) as usize,
                row: Row::L1,
                v,
                builds: Vec::new(),
                target: None,
                quad: None,
                out: None,
                denial: None,
                uploads: Vec::new(),
            }
        }

        pub(super) fn finish(mut self) {
            self.uploads = UPLOADS.with(|u| u.take());
            RECORDS.with(|r| r.borrow_mut().push(self));
        }
    }

    /// Bớt chỗ instance CPU của các lần phát nội dung lớp (ngân sách khác giữa lần dựng đầu và lần phát lại): `bytes`
    /// byte giữ thêm trong suốt mỗi lần phát lại (`replay`) hoặc mỗi lần phát không phải phát lại (dựng đầu, lùi trước
    /// dựng, làm phẳng; `!replay`).
    #[derive(Debug, Clone, Copy)]
    pub(crate) struct Squeeze {
        pub(crate) replay: bool,
        pub(crate) bytes: u64,
    }

    thread_local! {
        static DENY: RefCell<Option<Deny>> = const { RefCell::new(None) };
        static SHRINK: RefCell<Option<Shrink>> = const { RefCell::new(None) };
        static TEXT_SHIFT: RefCell<Option<(i64, i64)>> = const { RefCell::new(None) };
        static SQUEEZE: RefCell<Option<Squeeze>> = const { RefCell::new(None) };
        static REPLAY_SKEW: RefCell<bool> = const { RefCell::new(false) };
        static RECORDS: RefCell<Vec<LayerLog>> = const { RefCell::new(Vec::new()) };
        static UPLOADS: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    }

    /// Đặt (hoặc bỏ) móc bớt chỗ instance.
    pub(crate) fn set_squeeze(squeeze: Option<Squeeze>) {
        SQUEEZE.with(|s| *s.borrow_mut() = squeeze);
    }

    /// Byte móc bớt chỗ giữ thêm trong một lần phát nội dung lớp (`replay`: lần đó là phát lại).
    pub(super) fn squeeze(replay: bool) -> u64 {
        SQUEEZE.with(|s| {
            s.borrow()
                .filter(|s| s.replay == replay)
                .map_or(0, |s| s.bytes)
        })
    }

    /// Đặt (hoặc bỏ) móc lệch bộ xếp atlas: đầu mỗi lần phát lại, sau khi cache glyph về bản chụp, atlas đơn sắc cấp
    /// trước một ô 1 × 1 nên glyph được cấp lại ở chỗ khác lần dựng đầu (`gpu/text_render.rs`).
    pub(crate) fn set_replay_skew(skew: bool) {
        REPLAY_SKEW.with(|s| *s.borrow_mut() = skew);
    }

    /// Móc lệch bộ xếp atlas có đặt không.
    pub(in crate::gpu) fn replay_skew() -> bool {
        REPLAY_SKEW.with(|s| *s.borrow())
    }

    /// Byte glyph tải lên atlas trong một lần phát nội dung của lớp đang xử lý (vào bản ghi của nó ở `finish`).
    pub(super) fn note_uploads(bytes: u64) {
        UPLOADS.with(|u| u.borrow_mut().push(bytes));
    }

    /// Đặt (hoặc bỏ) móc từ chối cho các lần vẽ sau trên luồng này.
    pub(crate) fn set_deny(deny: Option<Deny>) {
        DENY.with(|d| *d.borrow_mut() = deny);
    }

    /// Đặt (hoặc bỏ) móc thu biên.
    pub(crate) fn set_shrink(shrink: Option<Shrink>) {
        SHRINK.with(|s| *s.borrow_mut() = shrink);
    }

    /// Đặt (hoặc bỏ) móc dời `E_t` theo `(dx, dy)` pixel.
    pub(crate) fn set_text_shift(shift: Option<(i64, i64)>) {
        TEXT_SHIFT.with(|s| *s.borrow_mut() = shift);
    }

    /// Bỏ mọi móc và bản ghi trên luồng này.
    pub(crate) fn reset() {
        set_deny(None);
        set_shrink(None);
        set_text_shift(None);
        set_squeeze(None);
        set_replay_skew(false);
        RECORDS.with(|r| r.borrow_mut().clear());
    }

    /// Bản ghi lớp của lần vẽ gần nhất trên luồng này.
    pub(crate) fn records() -> Vec<LayerLog> {
        RECORDS.with(|r| r.borrow().clone())
    }

    /// Đầu một lần vẽ: xoá bản ghi của lần vẽ trước.
    pub(crate) fn begin_draw() {
        RECORDS.with(|r| r.borrow_mut().clear());
    }

    /// Kết quả móc từ chối cho lần kiểm `check` của `layer`.
    pub(super) fn denied(check: Check, layer: &LayerPrimitive) -> Option<Denial> {
        DENY.with(|d| {
            d.borrow()
                .filter(|d| d.check == check && d.select.matches(layer))
                .map(|d| d.cause)
        })
    }

    /// Áp móc thu biên lên kết quả lượt biên của `layer`.
    pub(super) fn adjust_bounds(bounds: &mut ContentBounds, layer: &LayerPrimitive) {
        if let Some(s) = SHRINK.with(|s| *s.borrow())
            && s.select.matches(layer)
        {
            let shrink = |b: Option<PixelBox>| {
                b.and_then(|b| match s.edges {
                    Edges::Right => PixelBox::new(b.x0, b.y0, b.x1 - s.px, b.y1),
                    Edges::LeftTop => PixelBox::new(b.x0 + s.px, b.y0 + s.px, b.x1, b.y1),
                })
            };
            bounds.proven = shrink(bounds.proven);
            bounds.text_estimate = shrink(bounds.text_estimate);
        }
    }

    /// Móc dời ước lượng chữ của một lá (gọi trong lượt biên, trước khi cắt clip; `gpu/layer_bounds.rs`).
    pub(crate) fn shift_text(estimate: Option<PixelBox>) -> Option<PixelBox> {
        match TEXT_SHIFT.with(|s| *s.borrow()) {
            Some((dx, dy)) => {
                estimate.and_then(|b| PixelBox::new(b.x0 + dx, b.y0 + dy, b.x1 + dx, b.y1 + dy))
            }
            None => estimate,
        }
    }
}
