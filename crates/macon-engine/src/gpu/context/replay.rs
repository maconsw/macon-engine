//! Hạch toán khi phát lại nội dung lớp (WP-LAYER 3.6 (iv), (v); 3.10; sửa ở layerb4-fix2): một lớp cần target có thể
//! dựng nội dung nhiều lần trong một khung (dựng lại với `V'`, lùi sau dựng phát lại vào cha), nhưng chỉ lần cuối là
//! nội dung được giữ. Trước lần dựng đầu bộ vẽ chụp TOÀN BỘ trạng thái hạch toán của khung ([`Gpu::replay_mark`]);
//! trước mỗi lần phát lại trả về bản chụp đó ([`Gpu::begin_replay`]); sau lần phát lại trả phần "không cộng" về giá trị
//! ngay trước nó ([`Gpu::end_replay`]).
//!
//! # Ba loại trường
//! - **Khôi phục** (mặc định): số đếm của nội dung đã dựng. Về mốc trước lần dựng đầu, lần phát lại tự đếm: kết quả
//!   theo nội dung CUỐI CÙNG, không trùng (phần của lần dựng bị bỏ), không mất (phần của lần phát lại). Cùng loại này
//!   (layerb4-fix8): trạng thái mà quyết định vẽ hay bỏ glyph của lần phát lại đọc, tức tập mục của cache glyph (mục
//!   chèn sau lúc chụp ra khỏi cache) và bộ xếp của hai atlas glyph, lùi về bản chụp (`TextRenderer::begin_replay`,
//!   `gpu/text_render.rs`), nên lần phát lại quyết định như đường `main` từ trạng thái lúc chụp.
//! - **Không cộng** (3.6 (iv): "bộ đếm đã cộng ở lần một (… đếm cache layout) không cộng lần nữa"): lượt tra cache. Lần
//!   dựng đầu tra như đường không lớp; lần phát lại tra lại cache đã có kết quả của lần dựng đầu mà không đếm.
//! - **Giữ** (cộng dồn qua phát lại): trạng thái hay công THẬT, không phải số đếm của nội dung: tài nguyên và cache đã
//!   nạp (lần phát lại dùng lại), công tessellation và shaping đã tiêu, sự kiện của lần thử, quyết định của chính lớp.
//!   Riêng cache glyph chỉ GIỮ texture atlas, texel đã ghi và atlas màu đã tạo (glyph mà lần dựng bị bỏ đã nạp, được
//!   cấp lại đúng chỗ cũ, không tải lại); tập mục và bộ xếp của nó thuộc loại khôi phục ở trên.
//!
//! | Struct (tệp) | Khôi phục | Không cộng | Giữ (lý do) |
//! |---|---|---|---|
//! | `Accounting` (`resource/mod.rs`) | `diagnostics` (cả trường thêm sau của `Diagnostics`) | — | cấu hình, byte giữ ngoài phần dựng, `pending_instance` (chỗ giữ thật, cân bằng quanh mỗi lần dựng), `buffers_created` |
//! | `FrameWork` (`profile.rs`) | `primitives`, `shadows`, bộ đếm và damage đặt sau phần dựng, `layers*` | — | `submits`, byte tải, buffer và target tạo, đỉnh target, thời gian, mẫu GPU |
//! | `LayerCounters` (`gpu/draw/layer.rs`) | `nested_skipped` | — | quyết định của chính lớp (`rebuilds` cộng trước lần dựng lại), lớp con đã dựng (3.6 (iv), b6), `budget_fallbacks` |
//! | `SceneCounters` (`gpu/draw/scene3d.rs`) | mọi trường (`skipped`, `short`; phần còn lại đếm sau phần dựng) | — | target và chỗ giữ của ô đã nhận (`LayerBuild::spare_cells`) |
//! | `TextRenderer` (`gpu/text_render.rs`) | `glyphs_dropped`, `glyphs_unsupported`, `texts_skipped`, `over_budget`, `atlas_full` (cờ glyph mới bị từ chối); cache glyph (mục chèn sau lúc chụp ra khỏi cache, sang `stale`) và bộ xếp của hai atlas: mọi quyết định vẽ hay bỏ của lần phát lại là của đường `main` từ trạng thái lúc chụp | — | texture atlas và texel đã ghi (glyph cấp lại đúng chỗ cũ không tải lại), atlas màu đã tạo, `uploaded_bytes`, khoá glyph màu chưa hỗ trợ hay bị từ chối, bảng của hệ chữ khác, ảnh COLR v1 ở CPU, pipeline |
//! | `PaintState` (`gpu/paint.rs`) | `frame_stops`, `fallbacks` | — | hỗ trợ của device, giới hạn, pipeline |
//! | `ShadowState` (`gpu/shadow.rs`) | `budget_fallbacks` | — | định dạng, pipeline |
//! | `PathState` (`gpu/path.rs`) | `room_drops` | — | cấu hình, van và khung chờ submit (đổi sau phần dựng), sổ bộ nhớ |
//! | `PathCache` (`gpu/path.rs`) | `keys`; `culled`, `deferred`, `vertices`, `indices` | `hits`, `misses`, `screens` | nội dung cache, lịch sử hoãn, đồng hồ công (`units`), quyền miễn đã dùng, byte giữ |
//! | `TextSystem` (`text/mod.rs`) | `glyphs_missing`, `glyphs_fallback` | `layout_cache_hits` | `shapes` (shaping thật), font, cache bố cục, thế hệ |
//! | `Gpu` (`gpu/context.rs`) | các struct trên | — | thiết bị, pool target và pin (không bỏ pin được), encoder, texture, pipeline ảnh, damage (nội dung lớp không ghi lá; hộp ảnh báo lại thì trùng, khử khi so), số liệu của bộ vẽ trước, `R`, mốc của lần thử, cấu hình MSAA, móc test |
//!
//! # Phát hiện trường mới
//! Mỗi hàm chụp (hay hàm khôi phục của struct `Copy` chụp nguyên giá trị) destructure ĐẦY ĐỦ struct của nó, không `..`:
//! thêm trường vào một struct ở bảng mà không xếp loại là lỗi biên dịch (E0027). Struct chỉ gồm số đếm của nội dung
//! (`Diagnostics`) được chụp nguyên giá trị: trường thêm sau tự được khôi phục (loại mặc định).

use crate::profile::FrameWork;
use crate::resource::AccountingMark;
use crate::text::{TextReplayMark, TextSystem};

use super::super::draw::{LayerCounters, SceneCounters};
use super::super::paint::PaintMark;
use super::super::path::{PathCounters, PathMark};
use super::super::shadow::ShadowMark;
use super::super::text_render::TextMark;
use super::Gpu;

/// Bản chụp trạng thái hạch toán của khung trước lần dựng đầu của một lớp cần target (mọi trường "khôi phục" và
/// "không cộng" của bảng).
#[derive(Debug, Clone)]
pub(in crate::gpu) struct ReplayMark {
    acct: AccountingMark,
    work: FrameWork,
    layer_counts: LayerCounters,
    scene_counts: SceneCounters,
    text: TextMark,
    paint: PaintMark,
    shadow: ShadowMark,
    path: PathMark,
    /// Hệ thống chữ của lần vẽ (`None`: list không có chữ).
    text_system: Option<TextReplayMark>,
}

/// Giá trị "không cộng" ngay trước một lần phát lại ([`Gpu::begin_replay`]), trả lại ở [`Gpu::end_replay`].
#[derive(Debug)]
pub(in crate::gpu) struct ReplayBefore {
    path: PathCounters,
    text_system: Option<TextReplayMark>,
}

impl Gpu {
    /// Chụp trước lần dựng đầu của một lớp cần target; `text_system` là hệ thống chữ của lần vẽ. Destructure đầy đủ:
    /// thêm trường vào `Gpu` mà không xếp loại là lỗi biên dịch.
    pub(in crate::gpu) fn replay_mark(&self, text_system: Option<&TextSystem>) -> ReplayMark {
        let Self {
            // Khôi phục (theo bảng phân loại của từng struct).
            acct,
            work,
            layer_counts,
            scene_counts,
            text,
            paint,
            shadow,
            path,
            // Giữ: thiết bị, pool target và pin của khung (`FramePins` không bỏ pin được, 3.6 (iv)), encoder và trạng
            // thái kế hoạch, texture của ứng dụng, pipeline và sampler ảnh (`ImageState` không đếm gì), pipeline của clip bo
            // góc và của hiệu ứng (không đếm gì), timer.
            core: _,
            targets: _,
            frame_pins: _,
            frame: _,
            phase: _,
            textures: _,
            image: _,
            clip: _,
            effects: _,
            timer: _,
            frame_timer: _,
            gpu_groups: _,
            // Giữ: mức đo và mốc của lần thử (đặt ở đầu lần thử, không đổi trong lúc dựng).
            attempt_level: _,
            buffers_mark: _,
            targets_mark: _,
            atlas_mark: _,
            effects_mark: _,
            // Giữ: cấu hình MSAA và cờ pass (đặt sau phần dựng), lần chờ sau lỗi cấp attachment.
            msaa: _,
            msaa_layers: _,
            attachment_retry: _,
            // Giữ: số liệu của bộ vẽ trước (đặt một lần khi thay GPU, không đổi trong lúc dựng).
            earlier: _,
            // Giữ: damage (nội dung lớp không ghi lá: `records_damage` tắt; lớp ghi một lá sau lần dựng cuối, 3.14; hộp
            // ảnh theo texture ở toạ độ khung, lần phát lại báo lại đúng hộp đó và phép so khử trùng) và `R` (thả `R`
            // trong phép nhận chỗ là việc thật).
            damage: _,
            retained: _,
            // Giữ: dung lượng `Vec` rỗng của khung trước, không phải số đếm.
            build_spare: _,
            // Giữ: bản ghi và móc của test.
            #[cfg(test)]
                last_damage: _,
            #[cfg(test)]
                drawn_samples: _,
            #[cfg(test)]
                attempt_draws: _,
            #[cfg(test)]
                plan_fault: _,
            #[cfg(test)]
                plan_fallbacks: _,
            #[cfg(test)]
                target_ids: _,
            #[cfg(test)]
                test_cuts: _,
            #[cfg(test)]
                test_stop: _,
            #[cfg(test)]
                path_caps: _,
            #[cfg(test)]
                scene_pinned_frames: _,
            #[cfg(test)]
                mid_frame: _,
            #[cfg(test)]
                layer_flag_copies: _,
            #[cfg(test)]
                frame_timer_inits: _,
            #[cfg(test)]
                attachment_fault: _,
            // Giữ: nhóm tứ giác và lưới 3D của ứng dụng (dựng khung không tạo, đổi hay huỷ chúng).
            quads: _,
            meshes: _,
            // Giữ: pipeline xoá vùng của đường P và đáp án số mẫu của khung đã ghi `R` (đặt sau phần dựng).
            partial: _,
            // Giữ: pipeline blit `R` lên bề mặt và số lần đưa `R` ra (đều đổi sau phần dựng).
            scene_output: _,
            // Giữ: pipeline 3D và bản ghi của test. Ô 3D đã nhận chỗ ở lần dựng bị bỏ được dùng lại (`LayerBuild::spare_cells`).
            scene3d: _,
            #[cfg(test)]
                scene_record_limit: _,
            #[cfg(test)]
                last_plan: _,
            #[cfg(test)]
                draw_cost: _,
        } = self;
        ReplayMark {
            acct: acct.replay_mark(),
            work: *work,
            layer_counts: *layer_counts,
            scene_counts: *scene_counts,
            text: text.replay_mark(),
            paint: paint.replay_mark(),
            shadow: shadow.replay_mark(),
            path: path.replay_mark(),
            text_system: text_system.map(TextSystem::replay_mark),
        }
    }

    /// Trước một lần phát lại (dựng lại, lùi sau dựng): mọi trường "khôi phục" về `mark`; trả giá trị "không cộng"
    /// ngay trước lần phát lại.
    pub(in crate::gpu) fn begin_replay(
        &mut self,
        mark: &ReplayMark,
        text_system: Option<&mut TextSystem>,
    ) -> ReplayBefore {
        let ReplayMark {
            acct,
            work,
            layer_counts,
            scene_counts,
            text,
            paint,
            shadow,
            path,
            text_system: text_mark,
        } = mark;
        self.acct.begin_replay(acct);
        self.work.begin_replay(work);
        self.layer_counts.begin_replay(layer_counts);
        self.scene_counts = *scene_counts;
        self.text.begin_replay(text);
        self.paint.begin_replay(paint);
        self.shadow.begin_replay(shadow);
        let path = self.path.begin_replay(path);
        let text_system = text_system
            .zip(text_mark.as_ref())
            .map(|(system, mark)| system.begin_replay(mark));
        ReplayBefore { path, text_system }
    }

    /// Sau một lần phát lại: mọi trường "không cộng" về `before` (lần phát lại không đếm lượt tra cache); bỏ glyph cũ
    /// của lần phát bị bỏ (`stale` của `TextRenderer`).
    pub(in crate::gpu) fn end_replay(
        &mut self,
        before: ReplayBefore,
        text_system: Option<&mut TextSystem>,
    ) {
        let ReplayBefore {
            path,
            text_system: text_before,
        } = before;
        self.path.end_replay(&path);
        self.text.end_replay();
        if let (Some(system), Some(before)) = (text_system, text_before) {
            system.end_replay(&before);
        }
    }

    /// Cull sau dựng (D-L L6): nội dung bị bỏ không được tải, stop của khung về `mark` (như lớp cull trước dựng); chẩn
    /// đoán và bộ đếm khác của lần dựng giữ (lần dựng đó là kết quả cuối của lớp).
    pub(in crate::gpu) fn refund_frame_stops(&mut self, mark: &ReplayMark) {
        self.paint.refund_stops(&mark.paint);
    }
}
