//! Profiler khung (ADR 0017 QĐ-14, QĐ-14.1, QĐ-15): số đo của MỘT lần thử khung ([`FrameStats`]),
//! mức đo ([`ProfileLevel`]) và bảng p50/p95/p99 dựng từ một chuỗi `FrameStats` ([`FrameReport`]).
//!
//! Dữ liệu thuần: module này không biết `wgpu`/`winit`, nên `runtime`, `gpu`, `platform`, `headless` và
//! `offscreen` đều dùng được. Engine **không** giữ lịch sử khung: công cụ tự gom chuỗi `FrameStats` (đọc
//! `Context::frame_stats` ở mỗi sự kiện, hoặc `OffscreenRenderer::last_frame_stats` sau mỗi `render`) rồi
//! đưa cho [`FrameReport::from_stats`].
//!
//! Định danh khung (QĐ-14.1): `frame_attempt_id` tăng đúng một mỗi lần engine **bắt đầu** một lần thử
//! (đầu dispatch `RedrawRequested`, trước khi app được gọi; với `OffscreenRenderer` là mỗi lần gọi
//! `render`), kể cả lần thử bị bỏ, lỗi hay thử lại. `presented_frame_id` là bộ đếm thứ hai, chỉ tăng khi
//! lần thử gọi present (offscreen: khi `render` trả ảnh `Ok`). Id bắt đầu từ 1; `0` nghĩa là chưa có lần
//! thử nào kết thúc.

use std::fmt;
use std::time::Duration;

use crate::damage::Damage;
use crate::text::TextSystem;
use crate::time::Instant;

/// Mức đo của profiler. Đặt bằng `Context::set_profile_level` (lệnh hoãn, áp từ lần thử KẾ TIẾP) hoặc
/// `OffscreenConfig::with_profile_level`. Mặc định [`ProfileLevel::Counters`].
///
/// Định danh khung (`frame_attempt_id`, `presented_frame_id`) và `outcome` luôn được ghi ở mọi mức,
/// kể cả `Off`: UI cần chúng để ghép số của mình với số của engine.
///
/// ```
/// use macon_engine::profile::ProfileLevel;
///
/// assert_eq!(ProfileLevel::default(), ProfileLevel::Counters);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ProfileLevel {
    /// Không công bố bộ đếm hay thời gian: chỉ có id và `outcome`. Không gọi `Instant::now`, không đọc
    /// bộ đếm chữ, không dùng timestamp GPU. (Lời hứa này là của profiler; pool target đọc đồng hồ một lần
    /// cuối khung khi đang giữ target tạm, ADR 0015 QĐ-5.)
    Off,
    /// Bộ đếm tất định (số primitive, lượt vẽ, byte instance, byte tải lên, buffer tạo, shaping...).
    /// Không gọi `Instant::now`. (Lời hứa này là của profiler; pool target đọc đồng hồ một lần cuối khung
    /// khi đang giữ target tạm, ADR 0015 QĐ-5.)
    #[default]
    Counters,
    /// Như `Counters` cộng thời gian CPU từng pha (`Instant::now` quanh mỗi pha).
    Timings,
    /// Như `Timings` cộng thời gian GPU bằng timestamp query (chỉ khi device có `TIMESTAMP_QUERY`).
    /// Ở cửa sổ, số GPU về TRỄ 1–3 lần thử và không bao giờ chặn chờ GPU.
    GpuTimings,
}

impl ProfileLevel {
    /// Có công bố bộ đếm không (mọi mức trừ `Off`).
    pub(crate) const fn counts(self) -> bool {
        !matches!(self, Self::Off)
    }

    /// Có đo thời gian CPU không (`Timings`, `GpuTimings`).
    pub(crate) const fn times(self) -> bool {
        matches!(self, Self::Timings | Self::GpuTimings)
    }

    /// Có đo thời gian GPU không (`GpuTimings`).
    pub(crate) const fn gpu_times(self) -> bool {
        matches!(self, Self::GpuTimings)
    }
}

/// Kết quả của MỘT lần thử khung, chi tiết hơn `FrameOutcome` (QĐ-14.1). `FrameOutcome` công khai
/// không đổi; kiểu này chỉ phục vụ profiler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum FrameAttemptOutcome {
    /// Đã present, không lỗi. Có `presented_frame_id`.
    Presented,
    /// Đã present nhưng atlas glyph tràn: khung thiếu glyph và engine xin một lần thử nữa. Có
    /// `presented_frame_id`.
    PresentedNeedsRetry,
    /// Đã gọi present nhưng error scope báo lỗi (`GpuError`/`ResourceExhausted` sau present). Có
    /// `presented_frame_id`.
    PresentedWithError,
    /// App không gọi `draw`/`clear` trong `RedrawRequested`: giữ khung trước, không có gì để present.
    #[default]
    NotDrawn,
    /// Cửa sổ bị che hoặc có kích thước 0.
    SkippedHidden,
    /// Damage rỗng và engine bỏ present. Dành cho đường damage sau này; chủ dự án đã chọn vẫn present
    /// khi damage rỗng (ADR 0017 Q2), nên hiện engine không sinh biến thể này.
    SkippedNoDamage,
    /// Lấy texture bề mặt báo `Lost` (đã cấu hình lại bề mặt).
    SurfaceLost,
    /// Lấy texture bề mặt báo `Outdated` (đã cấu hình lại bề mặt).
    SurfaceOutdated,
    /// Lấy texture bề mặt hết thời gian chờ.
    SurfaceTimeout,
    /// Lỗi trước present: lỗi GPU/validation, hết bộ nhớ, vượt ngân sách, mất device. Offscreen: mọi
    /// lần `render` trả `Err`.
    Failed,
}

impl FrameAttemptOutcome {
    /// Mọi biến thể theo thứ tự khai báo (thứ tự in của [`FrameReport`]).
    const ALL: [Self; 10] = [
        Self::Presented,
        Self::PresentedNeedsRetry,
        Self::PresentedWithError,
        Self::NotDrawn,
        Self::SkippedHidden,
        Self::SkippedNoDamage,
        Self::SurfaceLost,
        Self::SurfaceOutdated,
        Self::SurfaceTimeout,
        Self::Failed,
    ];

    /// `true` nếu lần thử đã gọi present (ba biến thể `Presented*`).
    ///
    /// ```
    /// use macon_engine::profile::FrameAttemptOutcome;
    ///
    /// assert!(FrameAttemptOutcome::PresentedNeedsRetry.presented());
    /// assert!(!FrameAttemptOutcome::SurfaceLost.presented());
    /// ```
    pub const fn presented(self) -> bool {
        matches!(
            self,
            Self::Presented | Self::PresentedNeedsRetry | Self::PresentedWithError
        )
    }

    /// Tên ngắn, ổn định (dùng trong bảng của [`FrameReport`]).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Presented => "Presented",
            Self::PresentedNeedsRetry => "PresentedNeedsRetry",
            Self::PresentedWithError => "PresentedWithError",
            Self::NotDrawn => "NotDrawn",
            Self::SkippedHidden => "SkippedHidden",
            Self::SkippedNoDamage => "SkippedNoDamage",
            Self::SurfaceLost => "SurfaceLost",
            Self::SurfaceOutdated => "SurfaceOutdated",
            Self::SurfaceTimeout => "SurfaceTimeout",
            Self::Failed => "Failed",
        }
    }
}

/// How one frame was drawn (ADR 0017 QĐ-9). Every path puts the WHOLE frame in the destination.
///
/// The retained target `R` exists only with `OffscreenConfig::with_retained_target` (windows have no such
/// flag yet and always use [`RenderPath::Direct`]).
///
/// ```
/// use macon_engine::profile::RenderPath;
///
/// assert_eq!(RenderPath::default(), RenderPath::Direct);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum RenderPath {
    /// D: draws the whole list straight to the destination (`LoadOp::Clear`). No copy.
    #[default]
    Direct,
    /// F: draws the whole list to `R` (`LoadOp::Clear`), then copies `R` to the destination. `R` becomes valid.
    RetainedFull,
    /// P: clears and redraws only the damaged regions of `R` (`LoadOp::Load`), then copies `R`.
    RetainedPartial,
    /// C: draws nothing and only copies `R` (nothing changed).
    RetainedCopyOnly,
}

/// Vì sao một lần vẽ đi [`RenderPath::Direct`] (ADR 0017 QĐ-9.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DirectReason {
    /// Damage rendering tắt (mặc định; mọi khung cửa sổ ở bản này), hoặc device của bộ vẽ đã mất: từ đó
    /// `R` không được cấp lại (tạo bộ vẽ mới để có lại). Cũng là lý do của đường lùi khi kế hoạch khung nội
    /// bộ bị từ chối (lỗi của engine, bản debug dừng bằng `debug_assert`): bản phát hành vẽ thẳng khung đó
    /// thay vì bỏ khung; không có lý do riêng cho trường hợp này.
    Disabled,
    /// Không cấp được `R`: trần cứng `ResourceBudget` hoặc hạn mức `GpuLayer` của sổ cái từ chối, kể cả
    /// sau khi đuổi mục rảnh và hỏi lại (ADR 0017 QĐ-12.3 bước 3). Khung sau tự hỏi lại.
    NoBudget,
    /// Damage lớn (`a ≥ T_partial`) kéo dài nhiều khung liên tiếp: vẽ thẳng, khỏi chép. `T_partial` và số
    /// khung là tham số nội bộ tạm, không cấu hình được và không thuộc API ổn định.
    LargeDamageStreak,
    /// Khung đổi cỡ: không cấp `R` cho cỡ có thể sắp đổi tiếp; khung đầu không đổi cỡ cấp lại.
    Resizing,
}

/// Trạng thái của render target bền vững `R` (ADR 0017 QĐ-9.1).
///
/// ```
/// use macon_engine::profile::SceneTargetState;
///
/// assert_eq!(SceneTargetState::default(), SceneTargetState::Absent);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum SceneTargetState {
    /// Không có texture, không giữ byte nào.
    #[default]
    Absent,
    /// Có texture nhưng nội dung không khớp khung đã vẽ gần nhất (vd. khung vừa đi D, lỗi GPU, có
    /// primitive bị bỏ): khung kế vẽ toàn khung lên `R`.
    Stale,
    /// Nội dung `R` bằng ảnh vẽ toàn bộ của khung gần nhất.
    Valid,
}

/// Thời gian GPU của một lần thử đã submit lệnh vẽ. Ở cửa sổ, số về TRỄ: mẫu được gắn vào `FrameStats`
/// của lần thử đang kết thúc lúc số về, còn `attempt_id` là id của lần thử ĐÃ submit (QĐ-14.1). Công cụ
/// ghép theo `attempt_id`, không theo vị trí.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct GpuSample {
    /// `frame_attempt_id` của lần thử đã submit các pass được đo.
    pub attempt_id: u64,
    /// Tổng thời gian GPU (ns) của các render pass được đo trong lần thử đó (pass chính và mỗi pass
    /// viewport, mỗi pass từ timestamp đầu tới timestamp cuối của nó).
    pub ns: u64,
}

/// Số đo của MỘT lần thử khung đã kết thúc. Đọc bằng `Context::frame_stats` (lần thử gần nhất đã kết
/// thúc, ảnh chụp đầu sự kiện) hoặc `OffscreenRenderer::last_frame_stats`.
///
/// Bộ đếm (`primitives` … `layout_cache_hits`) là tất định cho cùng cảnh và cùng trạng thái cache: dùng
/// được làm cổng trong test. Thời gian (`*_ns`) là `None` khi mức đo thấp hơn [`ProfileLevel::Timings`]
/// hoặc pha không xảy ra ở đường này (vd. `acquire_ns`/`present_ns` ở offscreen). Không dùng thời gian
/// làm cổng CI (ADR 0017 QĐ-16).
///
/// `#[non_exhaustive]`: bên ngoài crate chỉ đọc; dùng `FrameStats::default()` khi cần giá trị rỗng.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct FrameStats {
    /// Id của lần thử (từ 1, tăng đúng một mỗi lần thử, kể cả bị bỏ, lỗi hay thử lại). `0`: chưa có
    /// lần thử nào kết thúc.
    pub frame_attempt_id: u64,
    /// `Some(id)` nếu CHÍNH lần thử này present (id từ 1, chỉ tăng khi present); `None` nếu không.
    pub presented_frame_id: Option<u64>,
    /// Kết quả của lần thử.
    pub outcome: FrameAttemptOutcome,
    /// Mức đo lúc lần thử bắt đầu (bộ đếm bằng 0 ở `Off` nghĩa là "không đo", không phải "không có").
    pub level: ProfileLevel,
    /// Số primitive đã duyệt khi dựng instance (gồm `Clip` và mọi primitive lồng trong clip/viewport;
    /// kể cả primitive bị bỏ vì ngân sách).
    pub primitives: u64,
    /// Số lượt vẽ (draw call đã gộp) của mọi pass.
    pub batches: u64,
    /// Number of render passes: one for the main layer plus one per viewport drawn. A window surface whose
    /// compositor multiplies alpha itself (`PostMultiplied`) adds one last pass that divides by alpha.
    ///
    /// With a retained target the count depends on [`FrameStats::render_path`]. A
    /// [`RenderPath::RetainedPartial`] frame draws only the viewports that touch the damage and adds one 1 × 1
    /// pass that prepares the clear color. A [`RenderPath::RetainedCopyOnly`] frame has 0 passes. Copying the
    /// retained target is not a render pass and is never counted.
    pub passes: u32,
    /// Byte dữ liệu instance đã dựng (hình, glyph, glyph màu, blit viewport), cộng byte dữ liệu gradient
    /// (buffer paint: 16 B mỗi gradient cộng 20 B mỗi stop, gradient dùng chung trong một lớp tính một lần), cộng
    /// byte path (mỗi path vẽ: 12 B mỗi đỉnh, 4 B mỗi chỉ số và bản ghi màu 32 B trong buffer paint).
    pub instance_bytes: u64,
    /// Byte tải lên GPU: dữ liệu instance (gồm buffer paint và đỉnh, chỉ số của path) cộng byte texel ghi vào atlas
    /// glyph.
    pub bytes_uploaded: u64,
    /// Số buffer INSTANCE, buffer paint (dữ liệu gradient hay bản ghi màu path, một buffer mỗi lớp có gradient hay
    /// path) và buffer đỉnh, chỉ số của path (hai buffer mỗi lớp có path) GPU tạo trong lần thử (cùng bộ đếm với `ResourceStats::buffers_created`, tính hiệu trong lần thử). Không gồm
    /// buffer đọc ảnh về của offscreen và buffer của chính profiler.
    pub buffers_created: u64,
    /// Số hiệu ứng vẽ bằng phương án lùi trong lần thử (cùng nghĩa với `Diagnostics::effects_skipped`,
    /// tính hiệu trong lần thử; lần thử vẽ lại sau khi atlas glyph đầy chỉ đếm lần vẽ sau).
    pub effects_skipped: u64,
    /// 1 when the attempt asked for several samples (`Msaa::X4`, or `Msaa::Auto` in a frame with a path) but had to draw the
    /// whole 2D part with 1 sample, plus 1 for each 3D cell drawn with fewer samples than it asked for. The same meaning as
    /// `Diagnostics::effects_degraded`, for this attempt only; an attempt that draws again because the glyph atlas was full
    /// counts only the last draw. Always 0 at `Msaa::Off`, and in frames with neither a path nor a 3D cell at `Msaa::Auto`.
    pub effects_degraded: u64,
    /// Số bóng giải tích (`RectPrimitive::shadow`, `inner_shadow`; ngoài + trong) đã vẽ trong lần thử. Bóng bị
    /// bỏ (alpha 0, hình bóng rỗng, bóng sắc không lệch; quad nằm ngoài clip) hay đi phương án lùi vì ngân
    /// sách (`effects_skipped`) không tính. Lần thử vẽ lại sau khi atlas glyph đầy chỉ đếm lần vẽ sau.
    pub shadows: u32,
    /// Số lần shaping chữ thật trong lần thử (gồm `Context::measure_text` của app trong
    /// `RedrawRequested` và đường vẽ; bố cục lấy từ bộ nhớ đệm không tính).
    pub shapes: u64,
    /// Số lần bố cục chữ lấy từ bộ nhớ đệm trong lần thử.
    pub layout_cache_hits: u64,
    /// Thời gian CPU (ns) của cả lần thử: cửa sổ tính từ đầu dispatch `RedrawRequested` (trước khi app
    /// được gọi) tới sau present; offscreen là cả lời gọi `render` (gồm đọc ảnh về CPU).
    pub frame_ns: Option<u64>,
    /// Thời gian CPU (ns) dựng instance, ghi lệnh và submit, trừ phần `upload_ns`. Gồm cả ghi atlas glyph.
    pub encode_ns: Option<u64>,
    /// Thời gian CPU (ns) tạo buffer instance và chép dữ liệu instance lên GPU.
    pub upload_ns: Option<u64>,
    /// Thời gian CPU (ns) chờ `get_current_texture` (chỉ cửa sổ; gồm chờ vsync/khung trống).
    pub acquire_ns: Option<u64>,
    /// Thời gian CPU (ns) của lời gọi present (chỉ cửa sổ).
    pub present_ns: Option<u64>,
    /// Khoảng (ns) giữa lần present này và lần present trước (cùng bộ vẽ); `None` nếu lần thử không
    /// present, là lần present đầu, hoặc lần present trước không được đo thời gian.
    pub present_interval_ns: Option<u64>,
    /// Mẫu GPU MỚI NHẤT về trong lần thử này (có thể của một lần thử trước, xem [`GpuSample`]). Chỉ có
    /// ở mức `GpuTimings`: mẫu về trễ sau khi hạ xuống mức thấp hơn được thu nhưng không công bố.
    pub gpu: Option<GpuSample>,
    /// Số mẫu GPU đã submit nhưng không công bố ở lần thử này: mẫu cũ hơn về cùng lúc với `gpu` (chỉ
    /// giữ mẫu mới nhất), mẫu đọc về lỗi (map lỗi hoặc không lấy được vùng nhớ), và mẫu chưa thu khi khung
    /// cửa sổ gặp lỗi GPU (cả vòng query bị bỏ). Các loại chưa tách bộ đếm. KHÔNG gồm pass không được đo vì
    /// vòng query đầy hay vượt số pass tối đa: những pass đó không có mẫu và đếm ở `gpu_passes_untimed`. Chỉ
    /// đếm ở `GpuTimings`.
    pub gpu_samples_dropped: u32,
    /// Số pass của lần thử này không được đo GPU vì vượt số pass tối đa mỗi lần thử, hoặc vì cả vòng
    /// query còn bận (GPU chậm hơn CPU nhiều khung).
    pub gpu_passes_untimed: u32,
    /// Damage (ADR 0017 QĐ-8): `true` if the damage of this attempt is the WHOLE frame: the first frame of the
    /// renderer (or the first after an attempt at level `Off`), a new size, scale or clear color, a new text
    /// system or text generation, a glyph atlas that was cleared or is full, a primitive dropped in the previous
    /// or this draw, or duplicate segment keys. Only a renderer with a retained target
    /// (`OffscreenConfig::with_retained_target`) uses damage to draw less; every other renderer reports it and
    /// still draws the whole frame. `false` when the attempt draws nothing (`NotDrawn`, `Skipped*`, `Surface*`).
    pub full_redraw: bool,
    /// Số hình chữ nhật damage (pixel vật lý) so với lần vẽ trước của cùng bộ vẽ, SAU KHI GỘP: các vùng
    /// hỏng được gộp thành nhiều nhất K hình (K = 8; ngưỡng gộp 25 % còn tạm), có thể chồng nhau,
    /// cùng phủ mọi pixel hỏng. Toàn khung: 1. Không có gì đổi hoặc lần thử không vẽ: 0.
    pub damage_rects: u32,
    /// Số pixel vật lý trong HỢP các vùng hỏng TRƯỚC khi gộp (mỗi pixel đếm một lần): diện tích hỏng thật,
    /// không gồm phần thừa của phép gộp. Toàn khung: rộng × cao.
    pub damage_px: u64,
    /// Số pixel vật lý trong hợp các hình damage SAU khi gộp (`damage_rects` hình, mỗi pixel đếm một lần):
    /// `damage_px` cộng phần thừa của phép gộp, luôn `>= damage_px`. Toàn khung: rộng × cao. Lần thử không
    /// vẽ hoặc mức `Off`: 0.
    pub damage_px_merged: u64,
    /// Số khoá segment trùng trong list của lần thử này (ADR 0017 QĐ-8): ở mỗi mức (gốc list hoặc nội
    /// dung một segment; segment trong nhóm clip thuộc mức chứa nhóm đó), mỗi segment có khoá đã gặp ở một
    /// segment đứng trước nó trong cùng mức đếm một; cộng mọi mức. Khác 0 thì damage là toàn khung
    /// (`full_redraw`), ở MỌI lần thử còn khoá trùng, kể cả khi dãy khoá không đổi so với lần trước và khi
    /// khoá trùng nằm trong nhánh không đổi. Không gồm segment trong nội dung viewport (khối nguyên) và
    /// segment trong nhóm clip nằm hẳn ngoài đích (bộ vẽ bỏ qua, không vẽ gì). Chỉ tính ở mức đo khác `Off`.
    /// Lần thử vẽ list hai lần (offscreen vẽ lại một lần khi atlas glyph đầy giữa khung) báo số của lần vẽ
    /// sau, không cộng hai lần: vẫn là số khoá trùng của chính list đó.
    pub duplicate_segment_keys: u32,
    /// Số vùng (hộp pixel khác nhau, TRƯỚC khi gộp) cộng vào damage vì texture của ảnh đã vẽ ở lần trước đổi nội dung,
    /// hỏng (`TextureStatus::Failed`) hoặc bị huỷ (ADR 0015 QĐ-12, QĐ-13), dù danh sách có đổi hay không. Ảnh trong
    /// viewport tính hộp của cả viewport. Đếm trước khi gộp nên có thể lớn hơn `damage_rects`. `Pending` sang `Ready` và lời gọi trả lỗi không sinh vùng nào. 0 khi damage là
    /// toàn khung (`full_redraw`), khi lần thử không vẽ và ở mức `Off`.
    pub resource_damage_rects: u32,
    /// Đường vẽ của lần vẽ cuối trong lần thử (ADR 0017 QĐ-9.2). `None` nếu lần thử không vẽ hoặc ở mức
    /// `Off`.
    pub render_path: Option<RenderPath>,
    /// Lý do khi `render_path` là `Some(RenderPath::Direct)`; `None` ở mọi trường hợp khác.
    pub direct_reason: Option<DirectReason>,
    /// `a` of ADR 0017 QĐ-9: `damage_px_merged / (physical width × height)`, in `[0, 1]`; `1.0` when the damage
    /// is the whole frame (`full_redraw`). It describes the damage, not the path: a
    /// [`RenderPath::RetainedFull`] frame can have any value, even `0.0` when nothing changed but the retained
    /// target could not be reused. For diagnosis only: the path is chosen with exact integers. `0.0` when the
    /// attempt draws nothing or at level `Off`.
    pub damage_fraction: f32,
    /// Trạng thái của `R` sau lần thử (luôn `Absent` khi không bật `R`). `Absent` ở mức `Off`.
    pub scene_target: SceneTargetState,
    /// Byte của `R` đang giữ sau lần thử (`rộng × cao × 4`; 0 khi Vắng hoặc ở mức `Off`).
    pub scene_target_bytes: u64,
    /// Số texture render target bộ vẽ tạo trong lần thử (ADR 0015 QĐ-12): texture viewport, attachment nhiều mẫu (chỉ ở
    /// `Msaa::X4`, và ở pass có path của `Msaa::Auto`) và `R` (mọi ô của pool target, tạm và bền). Khung dùng lại texture giữ từ khung trước không tạo gì (`0`). `0` ở mức `Off`.
    pub targets_created: u64,
    /// Đỉnh byte target tạm (texture viewport, và attachment nhiều mẫu ở `Msaa::X4` hay `Msaa::Auto`) mà kế hoạch của lần thử cần cùng lúc (ADR 0015 QĐ-12): tại mỗi
    /// pass, tổng byte các target tạm đang trong khoảng sống của nó (từ lần dùng đầu tới lần dùng cuối trong
    /// kế hoạch), lấy lớn nhất; lần thử vẽ lại (atlas glyph đầy) lấy lớn nhất của hai lần vẽ. `R` không tính.
    /// `0` ở mức `Off`, và ở `Msaa::Off` khi không có viewport.
    pub transient_peak_bytes: u64,
    /// Nợ hạn mức của target bị pin (ADR 0015 QĐ-14), đo cuối khung TRƯỚC khi trả: phần byte vượt hạn mức
    /// `GpuLayer` mà không trả được trong khung vì target đang được khung dùng, tức `max(0, held − quota)` của
    /// `R` khi `R` bị pin cộng phần vượt hạn mức của pool viewport nằm ở texture đang dùng. Hạn mức chỉ giảm
    /// giữa khung khi sổ cái đổi (áp lực, cache khác đăng ký); bình thường là `0`. Nợ được trả ngay sau đó, cuối
    /// lần thử: texture rảnh vượt hạn mức bị thả, `R` vượt hạn mức bị bỏ (khung sau vẽ thẳng). `0` ở mức `Off`.
    pub pinned_over_quota_bytes: u64,
    /// Số lớp ghép qua target trong lần vẽ cuối của lần thử (WP-LAYER 3.13, bảng D-L dòng L7, L9). `pub(crate)` tới
    /// đợt công khai của WP-LAYER (b8). `0` ở mức `Off`.
    pub(crate) layers: u32,
    /// Số lớp làm phẳng (vẽ thẳng vào cha, D-L L4) trong lần vẽ cuối của lần thử. `pub(crate)` tới b8.
    pub(crate) layers_flattened: u32,
    /// Số lớp bị bỏ vì không vẽ gì (`opacity == 0`, ngoài clip/đích, nội dung rỗng, mực rỗng sau dựng; D-L L1, L2, L3,
    /// L6) trong lần vẽ cuối của lần thử. Lớp lùi không vào ba bộ đếm lớp mà cộng `effects_skipped`. `pub(crate)` tới b8.
    pub(crate) layers_culled: u32,
}

/// Bộ đếm và thời gian phía GPU của một lần thử, do bộ vẽ (`gpu`/`offscreen`) điền.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct FrameWork {
    pub(crate) primitives: u64,
    pub(crate) batches: u64,
    pub(crate) passes: u32,
    /// Số lần gửi lệnh lên queue trong lần thử (`Gpu::submit_frame`, WP-RT1 3.4, 3.6). Nội bộ, không ra
    /// `FrameStats` (Q-1). Không gồm `queue.submit([])` của thang thu hồi texture (`gpu/textures.rs`,
    /// `wait_idle`): việc đó nằm ngoài lệnh vẽ của khung (RA-17).
    pub(crate) submits: u32,
    pub(crate) instance_bytes: u64,
    pub(crate) bytes_uploaded: u64,
    pub(crate) buffers_created: u64,
    pub(crate) effects_skipped: u64,
    /// 1 nếu lần vẽ cuối của lần thử xin nhiều mẫu mà vẽ 1 mẫu vì thiếu chỗ hoặc đang chờ sau lỗi cấp attachment
    /// (WP-MSAA b4; đặt lại ở đầu mỗi lần vẽ, như `shadows`).
    pub(crate) effects_degraded: u64,
    /// Bóng đã vẽ trong lần vẽ cuối của lần thử (đặt lại ở đầu mỗi lần vẽ, `Gpu::draw_frame`).
    pub(crate) shadows: u32,
    pub(crate) encode_ns: Option<u64>,
    pub(crate) upload_ns: Option<u64>,
    pub(crate) acquire_ns: Option<u64>,
    pub(crate) present_ns: Option<u64>,
    /// Lúc present xong (chỉ đo ở `Timings` trở lên), để tính `present_interval_ns`.
    pub(crate) presented_at: Option<Instant>,
    pub(crate) gpu: Option<GpuSample>,
    pub(crate) gpu_samples_dropped: u32,
    pub(crate) gpu_passes_untimed: u32,
    /// Damage của lần vẽ cuối trong lần thử (toàn khung thắng nếu lần thử vẽ nhiều lần, xem
    /// [`FrameWork::add_damage`]).
    pub(crate) full_redraw: bool,
    pub(crate) damage_rects: u32,
    pub(crate) damage_px: u64,
    pub(crate) damage_px_merged: u64,
    pub(crate) duplicate_segment_keys: u32,
    pub(crate) resource_damage_rects: u32,
    /// Đường, lý do và `a` của lần vẽ cuối trong lần thử; trạng thái và byte của `R` sau lần vẽ đó.
    pub(crate) render_path: Option<RenderPath>,
    pub(crate) direct_reason: Option<DirectReason>,
    pub(crate) damage_fraction: f32,
    pub(crate) scene_target: SceneTargetState,
    pub(crate) scene_target_bytes: u64,
    /// Texture target pool tạo trong lần thử (hiệu bộ đếm của pool).
    pub(crate) targets_created: u64,
    /// Đỉnh byte target tạm của kế hoạch (lớn nhất qua các lần vẽ của lần thử).
    pub(crate) transient_peak_bytes: u64,
    /// Nợ hạn mức của target bị pin, đo cuối khung trước khi trả (lớn nhất qua các lần vẽ của lần thử).
    pub(crate) pinned_over_quota_bytes: u64,
    /// Ba bộ đếm lớp của lần vẽ cuối (WP-LAYER 3.13; ghi đè ở mỗi lần vẽ, như `shadows`).
    pub(crate) layers: u32,
    pub(crate) layers_flattened: u32,
    pub(crate) layers_culled: u32,
}

impl FrameWork {
    /// Ghi damage của một lần vẽ. Một lần thử có thể vẽ hai lần (offscreen vẽ lại khi atlas đầy); ảnh trả
    /// về là của lần sau, nhưng nếu một lần là toàn khung thì cả lần thử là toàn khung. Số khoá trùng là
    /// của list vẽ lần sau (cùng list với lần đầu): ghi đè, KHÔNG cộng, để một khoá trùng không bị đếm hai
    /// lần khi vẽ lại.
    ///
    /// Các số là của `Damage` cùng tên; `damage.rects` là các hình SAU gộp.
    pub(crate) fn add_damage(&mut self, damage: &Damage) {
        self.duplicate_segment_keys = damage.duplicate_keys;
        let full = damage.full.is_some();
        if self.full_redraw && !full {
            return;
        }
        self.full_redraw = full;
        self.damage_rects = u32::try_from(damage.rects.len()).unwrap_or(u32::MAX);
        self.damage_px = damage.px;
        self.damage_px_merged = damage.px_merged;
        self.resource_damage_rects = damage.resource_rects;
    }

    /// Trước một lần phát lại nội dung lớp (WP-LAYER 3.6 (iv), (v); bảng phân loại ở `gpu/context/replay.rs`): bộ đếm
    /// của nội dung về `mark` (bản chụp trước lần dựng đầu), lần phát lại tự đếm phần của nó. Destructure đầy đủ: thêm
    /// trường mà không xếp loại (khôi phục hay giữ) là lỗi biên dịch.
    pub(crate) fn begin_replay(&mut self, mark: &FrameWork) {
        let Self {
            // Khôi phục: số đếm của nội dung đã dựng (`primitives`, `shadows` tăng trong lúc dựng; phần còn lại chỉ đặt
            // sau phần dựng, khôi phục không đổi gì).
            primitives,
            shadows,
            batches,
            passes,
            instance_bytes,
            effects_skipped,
            effects_degraded,
            full_redraw,
            damage_rects,
            damage_px,
            damage_px_merged,
            resource_damage_rects,
            duplicate_segment_keys,
            render_path,
            direct_reason,
            damage_fraction,
            scene_target,
            scene_target_bytes,
            layers,
            layers_flattened,
            layers_culled,
            // Giữ: sự kiện và thời gian thật của lần thử (submit, byte tải, buffer và target tạo, thời gian, mẫu GPU).
            submits: _,
            bytes_uploaded: _,
            buffers_created: _,
            targets_created: _,
            transient_peak_bytes: _,
            pinned_over_quota_bytes: _,
            encode_ns: _,
            upload_ns: _,
            acquire_ns: _,
            present_ns: _,
            presented_at: _,
            gpu: _,
            gpu_samples_dropped: _,
            gpu_passes_untimed: _,
        } = self;
        *primitives = mark.primitives;
        *shadows = mark.shadows;
        *batches = mark.batches;
        *passes = mark.passes;
        *instance_bytes = mark.instance_bytes;
        *effects_skipped = mark.effects_skipped;
        *effects_degraded = mark.effects_degraded;
        *full_redraw = mark.full_redraw;
        *damage_rects = mark.damage_rects;
        *damage_px = mark.damage_px;
        *damage_px_merged = mark.damage_px_merged;
        *resource_damage_rects = mark.resource_damage_rects;
        *duplicate_segment_keys = mark.duplicate_segment_keys;
        *render_path = mark.render_path;
        *direct_reason = mark.direct_reason;
        *damage_fraction = mark.damage_fraction;
        *scene_target = mark.scene_target;
        *scene_target_bytes = mark.scene_target_bytes;
        *layers = mark.layers;
        *layers_flattened = mark.layers_flattened;
        *layers_culled = mark.layers_culled;
    }
}

/// Cộng `elapsed` vào một trường thời gian (ns, bão hoà).
pub(crate) fn add_ns(field: &mut Option<u64>, elapsed: Duration) {
    let ns = u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX);
    *field = Some(field.unwrap_or(0).saturating_add(ns));
}

/// Bộ đếm chữ cộng dồn của `TextSystem` tại một thời điểm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TextCounters {
    shapes: u64,
    hits: u64,
}

impl TextCounters {
    /// Đọc bộ đếm của `text` nếu mức đo có bộ đếm; ngược lại số 0 (không đọc gì).
    pub(crate) fn read(text: Option<&TextSystem>, level: ProfileLevel) -> Self {
        match text {
            Some(text) if level.counts() => Self {
                shapes: text.stats().shapes,
                hits: text.layout_cache_hits(),
            },
            _ => Self::default(),
        }
    }
}

/// Lần thử đang chạy.
#[derive(Debug, Clone, Copy)]
struct Attempt {
    id: u64,
    level: ProfileLevel,
    started: Option<Instant>,
    text: TextCounters,
}

/// Cấp id khung và dựng `FrameStats` cho một bộ vẽ (cửa sổ, headless hoặc `OffscreenRenderer`). Không
/// biết GPU: bộ vẽ đưa phần của nó qua [`FrameWork`]. Không giữ lịch sử, chỉ lần thử gần nhất.
#[derive(Debug, Default)]
pub(crate) struct FrameProfiler {
    level: ProfileLevel,
    attempts: u64,
    presents: u64,
    /// Lúc present gần nhất ĐÃ ĐO (mức `Timings` trở lên); `None` khi lần present trước không đo.
    last_present: Option<Instant>,
    current: Option<Attempt>,
    last: FrameStats,
}

impl FrameProfiler {
    pub(crate) fn new(level: ProfileLevel) -> Self {
        Self {
            level,
            ..Self::default()
        }
    }

    /// Mức đo của lần thử kế tiếp.
    pub(crate) fn level(&self) -> ProfileLevel {
        self.level
    }

    /// Đổi mức đo; lần thử đang chạy (nếu có) giữ mức cũ.
    pub(crate) fn set_level(&mut self, level: ProfileLevel) {
        self.level = level;
    }

    /// Bắt đầu một lần thử và trả id của nó. `now` chỉ được gọi khi mức đo có thời gian. Lần thử trước
    /// chưa kết thúc (không xảy ra ở engine) bị bỏ, không có `FrameStats`; id của nó vẫn đã dùng.
    pub(crate) fn begin(&mut self, now: impl FnOnce() -> Instant, text: TextCounters) -> u64 {
        self.attempts += 1;
        self.current = Some(Attempt {
            id: self.attempts,
            level: self.level,
            started: self.level.times().then(now),
            text,
        });
        self.attempts
    }

    /// Id của lần thử đang chạy (giữa `begin` và `finish`).
    pub(crate) fn current(&self) -> Option<u64> {
        self.current.map(|a| a.id)
    }

    /// Mức đo của lần thử đang chạy (mức của lần thử kế tiếp nếu không có lần nào đang chạy). Dùng để đọc
    /// bộ đếm chữ lúc kết thúc theo đúng mức lúc bắt đầu, dù app vừa đổi mức trong lần thử này.
    pub(crate) fn attempt_level(&self) -> ProfileLevel {
        self.current.map_or(self.level, |a| a.level)
    }

    /// Kết thúc lần thử đang chạy với `outcome` và phần GPU `work`; trả `FrameStats` của nó (cũng là
    /// giá trị [`FrameProfiler::last`] từ giờ). Không có lần thử đang chạy thì không đổi gì.
    pub(crate) fn finish(
        &mut self,
        outcome: FrameAttemptOutcome,
        work: FrameWork,
        text: TextCounters,
        now: impl FnOnce() -> Instant,
    ) -> FrameStats {
        let Some(attempt) = self.current.take() else {
            return self.last;
        };
        let presented_frame_id = outcome.presented().then(|| {
            self.presents += 1;
            self.presents
        });
        let level = attempt.level;
        let end = level.times().then(now);
        let mut present_interval_ns = None;
        if presented_frame_id.is_some() {
            // Lần thử không đo thời gian cắt chuỗi: lần present đo kế tiếp không có khoảng.
            let at = if level.times() {
                work.presented_at.or(end)
            } else {
                None
            };
            if let (Some(at), Some(previous)) = (at, self.last_present) {
                present_interval_ns = Some(nanos(at.saturating_duration_since(previous)));
            }
            self.last_present = at;
        }
        let counted = level.counts();
        let pick = |value: u64| if counted { value } else { 0 };
        let stats = FrameStats {
            frame_attempt_id: attempt.id,
            presented_frame_id,
            outcome,
            level,
            primitives: pick(work.primitives),
            batches: pick(work.batches),
            passes: if counted { work.passes } else { 0 },
            instance_bytes: pick(work.instance_bytes),
            bytes_uploaded: pick(work.bytes_uploaded),
            buffers_created: pick(work.buffers_created),
            effects_skipped: pick(work.effects_skipped),
            effects_degraded: pick(work.effects_degraded),
            shadows: if counted { work.shadows } else { 0 },
            shapes: pick(text.shapes.saturating_sub(attempt.text.shapes)),
            layout_cache_hits: pick(text.hits.saturating_sub(attempt.text.hits)),
            frame_ns: attempt
                .started
                .zip(end)
                .map(|(start, end)| nanos(end.saturating_duration_since(start))),
            encode_ns: work.encode_ns.filter(|_| level.times()),
            upload_ns: work.upload_ns.filter(|_| level.times()),
            acquire_ns: work.acquire_ns.filter(|_| level.times()),
            present_ns: work.present_ns.filter(|_| level.times()),
            present_interval_ns,
            // Mẫu GPU chỉ được công bố ở `GpuTimings`. Hạ mức khi còn mẫu đang bay thì bộ vẽ vẫn thu mẫu
            // về (vòng query không rò) nhưng bản ghi mức thấp hơn không mang chúng (`Off`: chỉ id và outcome).
            gpu: work.gpu.filter(|_| level.gpu_times()),
            gpu_samples_dropped: if level.gpu_times() {
                work.gpu_samples_dropped
            } else {
                0
            },
            gpu_passes_untimed: work.gpu_passes_untimed,
            full_redraw: counted && work.full_redraw,
            damage_rects: if counted { work.damage_rects } else { 0 },
            damage_px: pick(work.damage_px),
            damage_px_merged: pick(work.damage_px_merged),
            duplicate_segment_keys: if counted {
                work.duplicate_segment_keys
            } else {
                0
            },
            resource_damage_rects: if counted {
                work.resource_damage_rects
            } else {
                0
            },
            render_path: work.render_path.filter(|_| counted),
            direct_reason: work.direct_reason.filter(|_| counted),
            damage_fraction: if counted { work.damage_fraction } else { 0.0 },
            scene_target: if counted {
                work.scene_target
            } else {
                SceneTargetState::Absent
            },
            scene_target_bytes: pick(work.scene_target_bytes),
            targets_created: pick(work.targets_created),
            transient_peak_bytes: pick(work.transient_peak_bytes),
            pinned_over_quota_bytes: pick(work.pinned_over_quota_bytes),
            layers: if counted { work.layers } else { 0 },
            layers_flattened: if counted { work.layers_flattened } else { 0 },
            layers_culled: if counted { work.layers_culled } else { 0 },
        };
        self.last = stats;
        stats
    }

    /// `FrameStats` của lần thử gần nhất đã kết thúc (`default()` nếu chưa có).
    pub(crate) fn last(&self) -> FrameStats {
        self.last
    }
}

fn nanos(d: Duration) -> u64 {
    u64::try_from(d.as_nanos()).unwrap_or(u64::MAX)
}

/// p50/p95/p99 (hạng gần nhất: phần tử thứ `⌈p·n/100⌉` của dãy đã sắp) và max của một dãy số ns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Percentiles {
    /// Số mẫu.
    pub count: u64,
    /// Trung vị (ns).
    pub p50: u64,
    /// Phân vị 95 (ns).
    pub p95: u64,
    /// Phân vị 99 (ns).
    pub p99: u64,
    /// Lớn nhất (ns).
    pub max: u64,
}

impl Percentiles {
    /// Phân vị của `values` (thứ tự bất kỳ); `None` nếu rỗng.
    ///
    /// ```
    /// use macon_engine::profile::Percentiles;
    ///
    /// let p = Percentiles::of((1..=100).collect()).unwrap();
    /// assert_eq!((p.p50, p.p95, p.p99, p.max), (50, 95, 99, 100));
    /// assert!(Percentiles::of(Vec::new()).is_none());
    /// ```
    pub fn of(mut values: Vec<u64>) -> Option<Self> {
        if values.is_empty() {
            return None;
        }
        values.sort_unstable();
        let n = values.len();
        let rank = |p: usize| values[(p * n).div_ceil(100).max(1) - 1];
        Some(Self {
            count: n as u64,
            p50: rank(50),
            p95: rank(95),
            p99: rank(99),
            max: values[n - 1],
        })
    }
}

/// Bảng tổng hợp một chuỗi [`FrameStats`] (công cụ `frame_report`, QĐ-14.1).
///
/// - Bản ghi trùng `frame_attempt_id` (vd. công cụ đọc `Context::frame_stats` ở nhiều sự kiện liên tiếp)
///   chỉ tính một lần; bản ghi id `0` (chưa có lần thử) bị bỏ.
/// - Khoảng trống trong dãy id là lần thử công cụ lỡ đọc: đếm ở `missing_attempts`, không nội suy.
/// - Thời gian CPU chỉ tính trên lần thử có `presented_frame_id`; lần thử khác đếm riêng theo `outcome`.
/// - Thời gian GPU ghép theo `GpuSample::attempt_id`: mẫu của lần thử đã present có trong chuỗi vào
///   `gpu_ns`, mẫu còn lại đếm ở `gpu_samples_unmatched`.
/// - Mẫu GPU chỉ phủ các pass được đo (tối đa 16 mỗi lần thử). Số pass không đo nằm ở
///   `gpu_passes_untimed` của lần thử gốc (không phải của lần thử mang mẫu về trễ); mẫu của lần thử
///   có pass không đo vẫn vào `gpu_ns` nhưng được đếm ở `gpu_partial` và `gpu_passes_untimed` để người
///   đọc biết `gpu_ns` ở đó là một phần.
/// - Lần thử có pass không đo mà KHÔNG có mẫu GPU nào trong chuỗi (vd. cả vòng query bận nên không pass
///   nào được đo, hoặc mẫu bị bỏ hay chưa về) không vào `gpu_ns`; chúng được tổng hợp riêng ở
///   `gpu_unsampled` và `gpu_unsampled_passes_untimed`, để số pass bỏ đo không biến mất khỏi báo cáo.
///
/// ```
/// use macon_engine::profile::{FrameReport, FrameStats};
///
/// let report = FrameReport::from_stats(&[FrameStats::default()]);
/// assert_eq!(report.attempts, 0);
/// println!("{report}");
/// ```
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct FrameReport {
    /// Số lần thử khác nhau trong chuỗi.
    pub attempts: u64,
    /// Số lần thử đã present.
    pub presented: u64,
    /// Số lần thử theo `outcome` (chỉ các kết quả có xuất hiện, theo thứ tự khai báo của enum).
    pub outcomes: Vec<(FrameAttemptOutcome, u64)>,
    /// Số id bị thiếu giữa id nhỏ nhất và lớn nhất của chuỗi.
    pub missing_attempts: u64,
    /// Thời gian CPU cả lần thử (`frame_ns`).
    pub frame_ns: Option<Percentiles>,
    /// Khoảng giữa hai lần present liên tiếp.
    pub present_interval_ns: Option<Percentiles>,
    /// Pha encode.
    pub encode_ns: Option<Percentiles>,
    /// Pha upload.
    pub upload_ns: Option<Percentiles>,
    /// Pha acquire (cửa sổ).
    pub acquire_ns: Option<Percentiles>,
    /// Pha present (cửa sổ).
    pub present_ns: Option<Percentiles>,
    /// Thời gian GPU của lần thử đã present, ghép theo `GpuSample::attempt_id`.
    pub gpu_ns: Option<Percentiles>,
    /// Mẫu GPU khác nhau đã thấy.
    pub gpu_samples: u64,
    /// Mẫu GPU không ghép được với lần thử đã present trong chuỗi.
    pub gpu_samples_unmatched: u64,
    /// Tổng `gpu_samples_dropped` của chuỗi.
    pub gpu_samples_dropped: u64,
    /// Số mẫu trong `gpu_ns` mà lần thử gốc có pass không được đo GPU: `gpu_ns` của chúng chỉ là thời
    /// gian một phần của khung, không so thẳng được với mẫu đủ pass.
    pub gpu_partial: u64,
    /// Tổng số pass không được đo (`FrameStats::gpu_passes_untimed`) của các lần thử gốc đếm ở
    /// `gpu_partial`.
    pub gpu_passes_untimed: u64,
    /// Số lần thử (mọi `outcome`) có pass không được đo GPU mà không có mẫu GPU nào mang `attempt_id` của
    /// chúng trong chuỗi: cả vòng query bận nên không pass nào được đo, hoặc mẫu bị bỏ hay chưa về kịp
    /// lúc chuỗi kết thúc. Khác `gpu_partial` (lần thử CÓ mẫu nhưng chỉ phủ một phần pass).
    pub gpu_unsampled: u64,
    /// Tổng `FrameStats::gpu_passes_untimed` của các lần thử đếm ở `gpu_unsampled`.
    pub gpu_unsampled_passes_untimed: u64,
}

impl FrameReport {
    /// Tổng hợp `stats` (theo thứ tự bất kỳ, có thể trùng).
    pub fn from_stats(stats: &[FrameStats]) -> Self {
        let mut seen = std::collections::BTreeMap::new();
        for s in stats.iter().filter(|s| s.frame_attempt_id != 0) {
            seen.entry(s.frame_attempt_id).or_insert(*s);
        }
        let mut samples = std::collections::BTreeMap::new();
        for s in stats {
            if let Some(gpu) = s.gpu {
                samples.entry(gpu.attempt_id).or_insert(gpu.ns);
            }
        }
        let unique: Vec<FrameStats> = seen.values().copied().collect();
        let presented: Vec<&FrameStats> = unique
            .iter()
            .filter(|s| s.presented_frame_id.is_some())
            .collect();
        let series = |field: fn(&FrameStats) -> Option<u64>| {
            Percentiles::of(presented.iter().filter_map(|&s| field(s)).collect())
        };
        let missing_attempts = match (seen.keys().next(), seen.keys().next_back()) {
            (Some(first), Some(last)) => (last - first + 1) - unique.len() as u64,
            _ => 0,
        };
        let mut gpu = Vec::new();
        let mut unmatched = 0;
        let mut gpu_partial = 0;
        let mut gpu_passes_untimed = 0;
        for (attempt, ns) in &samples {
            match seen.get(attempt) {
                Some(s) if s.presented_frame_id.is_some() => {
                    gpu.push(*ns);
                    // Số pass không đo thuộc lần thử gốc `attempt`, không thuộc bản ghi mang mẫu về.
                    if s.gpu_passes_untimed > 0 {
                        gpu_partial += 1;
                        gpu_passes_untimed += u64::from(s.gpu_passes_untimed);
                    }
                }
                _ => unmatched += 1,
            }
        }
        let (mut gpu_unsampled, mut gpu_unsampled_passes_untimed) = (0, 0);
        for s in unique
            .iter()
            .filter(|s| s.gpu_passes_untimed > 0 && !samples.contains_key(&s.frame_attempt_id))
        {
            gpu_unsampled += 1;
            gpu_unsampled_passes_untimed += u64::from(s.gpu_passes_untimed);
        }
        Self {
            attempts: unique.len() as u64,
            presented: presented.len() as u64,
            outcomes: FrameAttemptOutcome::ALL
                .iter()
                .map(|&o| (o, unique.iter().filter(|s| s.outcome == o).count() as u64))
                .filter(|&(_, n)| n > 0)
                .collect(),
            missing_attempts,
            frame_ns: series(|s| s.frame_ns),
            present_interval_ns: series(|s| s.present_interval_ns),
            encode_ns: series(|s| s.encode_ns),
            upload_ns: series(|s| s.upload_ns),
            acquire_ns: series(|s| s.acquire_ns),
            present_ns: series(|s| s.present_ns),
            gpu_ns: Percentiles::of(gpu),
            gpu_samples: samples.len() as u64,
            gpu_samples_unmatched: unmatched,
            gpu_samples_dropped: unique
                .iter()
                .map(|s| u64::from(s.gpu_samples_dropped))
                .sum(),
            gpu_partial,
            gpu_passes_untimed,
            gpu_unsampled,
            gpu_unsampled_passes_untimed,
        }
    }
}

/// Bảng Markdown: dòng tóm tắt, rồi mỗi pha một hàng (ms, 3 chữ số thập phân). Pha không có số in `—`.
impl fmt::Display for FrameReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let outcomes: Vec<String> = self
            .outcomes
            .iter()
            .map(|(o, n)| format!("{} {n}", o.as_str()))
            .collect();
        writeln!(
            f,
            "lần thử {}, present {}, id thiếu {}; kết quả: {}",
            self.attempts,
            self.presented,
            self.missing_attempts,
            if outcomes.is_empty() {
                "—".to_string()
            } else {
                outcomes.join(", ")
            }
        )?;
        writeln!(
            f,
            "mẫu GPU {}, không ghép được {}, bị bỏ {}",
            self.gpu_samples, self.gpu_samples_unmatched, self.gpu_samples_dropped
        )?;
        if self.gpu_partial > 0 {
            writeln!(
                f,
                "GPU đo MỘT PHẦN: {} mẫu thiếu pass (tổng {} pass không đo); số GPU của các mẫu đó \
                 thấp hơn thời gian thật của khung",
                self.gpu_partial, self.gpu_passes_untimed
            )?;
        }
        if self.gpu_unsampled > 0 {
            writeln!(
                f,
                "GPU BỎ ĐO: {} lần thử có pass không đo mà không có mẫu GPU (tổng {} pass không đo); \
                 các lần thử đó không có mặt trong hàng GPU",
                self.gpu_unsampled, self.gpu_unsampled_passes_untimed
            )?;
        }
        writeln!(f)?;
        writeln!(f, "| pha | n | p50 ms | p95 ms | p99 ms | max ms |")?;
        writeln!(f, "|---|---:|---:|---:|---:|---:|")?;
        let rows = [
            ("khung (CPU)", self.frame_ns),
            ("khoảng present", self.present_interval_ns),
            ("encode", self.encode_ns),
            ("upload", self.upload_ns),
            ("acquire", self.acquire_ns),
            ("present", self.present_ns),
            ("GPU", self.gpu_ns),
        ];
        let ms = |ns: u64| ns as f64 / 1e6;
        for (name, p) in rows {
            let name = if name == "GPU" && self.gpu_partial > 0 {
                format!(
                    "GPU (một phần: {}/{})",
                    self.gpu_partial,
                    self.gpu_ns.map_or(0, |g| g.count)
                )
            } else {
                name.to_string()
            };
            match p {
                Some(p) => writeln!(
                    f,
                    "| {name} | {} | {:.3} | {:.3} | {:.3} | {:.3} |",
                    p.count,
                    ms(p.p50),
                    ms(p.p95),
                    ms(p.p99),
                    ms(p.max)
                )?,
                None => writeln!(f, "| {name} | 0 | — | — | — | — |")?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(base: Instant, ms: u64) -> Instant {
        base + Duration::from_millis(ms)
    }

    fn work_presented(at: Instant) -> FrameWork {
        FrameWork {
            primitives: 3,
            presented_at: Some(at),
            ..FrameWork::default()
        }
    }

    #[test]
    fn ids_count_every_attempt_and_only_presents_get_a_present_id() {
        let base = Instant::now();
        let mut p = FrameProfiler::new(ProfileLevel::Timings);
        let script = [
            (FrameAttemptOutcome::Presented, Some(1)),
            (FrameAttemptOutcome::SurfaceLost, None),
            (FrameAttemptOutcome::NotDrawn, None),
            (FrameAttemptOutcome::PresentedNeedsRetry, Some(2)),
            (FrameAttemptOutcome::Failed, None),
            (FrameAttemptOutcome::PresentedWithError, Some(3)),
        ];
        for (i, (outcome, present)) in script.into_iter().enumerate() {
            let t = at(base, i as u64 * 10);
            let id = p.begin(|| t, TextCounters::default());
            assert_eq!(id, i as u64 + 1);
            assert_eq!(p.current(), Some(id));
            let s = p.finish(
                outcome,
                work_presented(at(base, i as u64 * 10 + 4)),
                TextCounters::default(),
                || at(base, i as u64 * 10 + 5),
            );
            assert_eq!(p.current(), None);
            assert_eq!((s.frame_attempt_id, s.presented_frame_id), (id, present));
            assert_eq!(s.outcome, outcome);
            assert_eq!(s.frame_ns, Some(5_000_000));
            assert_eq!(p.last(), s);
        }
    }

    #[test]
    fn present_interval_spans_skipped_attempts_and_needs_two_measured_presents() {
        let base = Instant::now();
        let mut p = FrameProfiler::new(ProfileLevel::Timings);
        let run = |p: &mut FrameProfiler, outcome, present_ms: u64| {
            p.begin(|| base, TextCounters::default());
            p.finish(
                outcome,
                work_presented(at(base, present_ms)),
                TextCounters::default(),
                || at(base, present_ms),
            )
        };
        assert_eq!(
            run(&mut p, FrameAttemptOutcome::Presented, 0).present_interval_ns,
            None
        );
        let skipped = run(&mut p, FrameAttemptOutcome::SkippedHidden, 8);
        assert_eq!(skipped.present_interval_ns, None);
        let second = run(&mut p, FrameAttemptOutcome::Presented, 16);
        assert_eq!(second.present_interval_ns, Some(16_000_000));
        // Một lần present không đo (mức Counters) cắt chuỗi: lần đo kế tiếp không có khoảng.
        p.set_level(ProfileLevel::Counters);
        let unmeasured = run(&mut p, FrameAttemptOutcome::Presented, 33);
        assert_eq!(unmeasured.present_interval_ns, None);
        assert_eq!(unmeasured.frame_ns, None);
        p.set_level(ProfileLevel::Timings);
        assert_eq!(
            run(&mut p, FrameAttemptOutcome::Presented, 50).present_interval_ns,
            None
        );
        assert_eq!(
            run(&mut p, FrameAttemptOutcome::Presented, 66).present_interval_ns,
            Some(16_000_000)
        );
    }

    #[test]
    fn off_keeps_ids_and_outcome_but_publishes_no_counters_or_times() {
        let mut p = FrameProfiler::new(ProfileLevel::Off);
        let mut called = false;
        p.begin(
            || {
                called = true;
                Instant::now()
            },
            TextCounters::default(),
        );
        let work = FrameWork {
            primitives: 9,
            batches: 2,
            passes: 1,
            encode_ns: Some(7),
            ..FrameWork::default()
        };
        let s = p.finish(
            FrameAttemptOutcome::Presented,
            work,
            TextCounters { shapes: 4, hits: 2 },
            || panic!("Off không được đọc đồng hồ"),
        );
        assert!(!called, "Off không được đọc đồng hồ");
        assert_eq!(s.frame_attempt_id, 1);
        assert_eq!(s.presented_frame_id, Some(1));
        assert_eq!((s.primitives, s.batches, s.passes, s.shapes), (0, 0, 0, 0));
        assert_eq!((s.encode_ns, s.frame_ns), (None, None));
    }

    #[test]
    fn level_change_applies_from_the_next_attempt() {
        let mut p = FrameProfiler::new(ProfileLevel::Counters);
        p.begin(Instant::now, TextCounters::default());
        p.set_level(ProfileLevel::Off);
        let s = p.finish(
            FrameAttemptOutcome::NotDrawn,
            FrameWork {
                primitives: 1,
                ..FrameWork::default()
            },
            TextCounters::default(),
            Instant::now,
        );
        assert_eq!((s.level, s.primitives), (ProfileLevel::Counters, 1));
        p.begin(Instant::now, TextCounters::default());
        let s = p.finish(
            FrameAttemptOutcome::NotDrawn,
            FrameWork::default(),
            TextCounters::default(),
            Instant::now,
        );
        assert_eq!(s.level, ProfileLevel::Off);
    }

    /// Mẫu GPU về trễ sau khi hạ mức: chỉ `GpuTimings` công bố; mức thấp hơn (nhất là `Off`: chỉ id và
    /// outcome) không mang mẫu hay số mẫu bị bỏ.
    #[test]
    fn a_late_gpu_sample_is_only_published_at_gpu_timings() {
        let late = FrameWork {
            gpu: Some(GpuSample {
                attempt_id: 1,
                ns: 500,
            }),
            gpu_samples_dropped: 2,
            ..FrameWork::default()
        };
        for (level, published) in [
            (ProfileLevel::Off, false),
            (ProfileLevel::Counters, false),
            (ProfileLevel::Timings, false),
            (ProfileLevel::GpuTimings, true),
        ] {
            let mut p = FrameProfiler::new(ProfileLevel::GpuTimings);
            p.begin(Instant::now, TextCounters::default());
            p.set_level(level);
            // Lần thử 1 bắt đầu ở `GpuTimings`; đổi mức chỉ áp từ lần thử kế tiếp.
            p.finish(
                FrameAttemptOutcome::NotDrawn,
                FrameWork::default(),
                TextCounters::default(),
                Instant::now,
            );
            p.begin(Instant::now, TextCounters::default());
            let s = p.finish(
                FrameAttemptOutcome::NotDrawn,
                late,
                TextCounters::default(),
                Instant::now,
            );
            assert_eq!(s.level, level);
            assert_eq!(s.gpu.is_some(), published, "{level:?}");
            assert_eq!(
                s.gpu_samples_dropped,
                if published { 2 } else { 0 },
                "{level:?}"
            );
        }
    }

    #[test]
    fn text_counters_are_deltas_over_the_attempt() {
        let mut p = FrameProfiler::new(ProfileLevel::Counters);
        p.begin(
            Instant::now,
            TextCounters {
                shapes: 10,
                hits: 5,
            },
        );
        let s = p.finish(
            FrameAttemptOutcome::Presented,
            FrameWork::default(),
            TextCounters {
                shapes: 13,
                hits: 9,
            },
            Instant::now,
        );
        assert_eq!((s.shapes, s.layout_cache_hits), (3, 4));
    }

    #[test]
    fn finish_without_begin_changes_nothing() {
        let mut p = FrameProfiler::default();
        let s = p.finish(
            FrameAttemptOutcome::Presented,
            FrameWork::default(),
            TextCounters::default(),
            Instant::now,
        );
        assert_eq!(s, FrameStats::default());
    }

    #[test]
    fn percentiles_use_nearest_rank() {
        let p = Percentiles::of(vec![5]).unwrap();
        assert_eq!((p.count, p.p50, p.p95, p.p99, p.max), (1, 5, 5, 5, 5));
        let p = Percentiles::of(vec![4, 1, 3, 2]).unwrap();
        assert_eq!((p.p50, p.p95, p.p99, p.max), (2, 4, 4, 4));
        let p = Percentiles::of((1..=1000).rev().collect()).unwrap();
        assert_eq!((p.p50, p.p95, p.p99), (500, 950, 990));
    }

    fn stats(id: u64, present: Option<u64>, outcome: FrameAttemptOutcome) -> FrameStats {
        FrameStats {
            frame_attempt_id: id,
            presented_frame_id: present,
            outcome,
            frame_ns: Some(id * 1_000_000),
            ..FrameStats::default()
        }
    }

    #[test]
    fn report_dedups_counts_gaps_and_matches_gpu_samples_by_attempt() {
        use FrameAttemptOutcome as O;
        let mut s1 = stats(1, Some(1), O::Presented);
        let s2 = stats(2, None, O::SurfaceLost);
        let mut s4 = stats(4, Some(2), O::Presented);
        let mut s5 = stats(5, None, O::NotDrawn);
        // Mẫu về trễ: lần thử 4 mang mẫu của lần thử 1; lần thử 5 mang mẫu của 4 và bỏ một mẫu.
        s4.gpu = Some(GpuSample {
            attempt_id: 1,
            ns: 700,
        });
        s5.gpu = Some(GpuSample {
            attempt_id: 4,
            ns: 900,
        });
        s5.gpu_samples_dropped = 1;
        // Mẫu của một lần thử không có trong chuỗi (công cụ bắt đầu đọc muộn).
        s1.gpu = Some(GpuSample {
            attempt_id: 0,
            ns: 5,
        });
        let report = FrameReport::from_stats(&[s1, s1, s2, s4, s5, s5, FrameStats::default()]);
        assert_eq!(report.attempts, 4);
        assert_eq!(report.presented, 2);
        assert_eq!(report.missing_attempts, 1, "id 3 bị lỡ, không nội suy");
        assert_eq!(
            report.outcomes,
            vec![(O::Presented, 2), (O::NotDrawn, 1), (O::SurfaceLost, 1)]
        );
        let frame = report.frame_ns.unwrap();
        assert_eq!(
            (frame.count, frame.p50, frame.max),
            (2, 1_000_000, 4_000_000)
        );
        let gpu = report.gpu_ns.unwrap();
        assert_eq!((gpu.count, gpu.p50, gpu.max), (2, 700, 900));
        assert_eq!(report.gpu_samples, 3);
        assert_eq!(report.gpu_samples_unmatched, 1);
        assert_eq!(report.gpu_samples_dropped, 1);
        let text = report.to_string();
        assert!(text.contains("| khung (CPU) | 2 | 1.000 |"), "{text}");
        assert!(text.contains("| acquire | 0 | — |"), "{text}");
        assert!(text.contains("SurfaceLost 1"), "{text}");
    }

    #[test]
    fn report_flags_gpu_samples_whose_origin_attempt_had_untimed_passes() {
        use FrameAttemptOutcome as O;
        // Lần thử 1 có 20 pass: 16 được đo, 4 không. Mẫu của nó về trễ ở lần thử 2 (bản ghi 2 không có
        // pass nào bị bỏ): số pass không đo phải lấy từ lần thử gốc 1, không từ bản ghi mang mẫu.
        let mut s1 = stats(1, Some(1), O::Presented);
        s1.gpu_passes_untimed = 4;
        let mut s2 = stats(2, Some(2), O::Presented);
        s2.gpu = Some(GpuSample {
            attempt_id: 1,
            ns: 100,
        });
        let mut s3 = stats(3, Some(3), O::Presented);
        s3.gpu = Some(GpuSample {
            attempt_id: 2,
            ns: 300,
        });
        let report = FrameReport::from_stats(&[s1, s2, s3]);
        assert_eq!(report.gpu_ns.unwrap().count, 2);
        assert_eq!((report.gpu_partial, report.gpu_passes_untimed), (1, 4));
        let text = report.to_string();
        assert!(text.contains("GPU đo MỘT PHẦN: 1 mẫu"), "{text}");
        assert!(text.contains("tổng 4 pass không đo"), "{text}");
        assert!(text.contains("| GPU (một phần: 1/2) | 2 |"), "{text}");
        // Mọi pass được đo thì không có cờ và hàng giữ tên cũ.
        let full = FrameReport::from_stats(&[stats(1, Some(1), O::Presented), s2]);
        assert_eq!((full.gpu_partial, full.gpu_passes_untimed), (0, 0));
        let text = full.to_string();
        assert!(!text.contains("MỘT PHẦN"), "{text}");
        assert!(text.contains("| GPU | 1 |"), "{text}");
    }

    /// Cả vòng query bận: `FrameTimer::begin` trả `false`, mọi pass của lần thử đếm vào
    /// `gpu_passes_untimed` và không có mẫu nào mang id của nó. Số này không được biến mất khỏi báo cáo.
    #[test]
    fn report_counts_untimed_passes_of_attempts_that_have_no_gpu_sample() {
        use FrameAttemptOutcome as O;
        let mut s1 = stats(1, Some(1), O::Presented);
        s1.gpu_passes_untimed = 3; // vòng đầy: không mẫu nào của lần thử 1
        let mut s2 = stats(2, Some(2), O::Presented);
        s2.gpu_passes_untimed = 2; // cũng không mẫu
        let mut s3 = stats(3, Some(3), O::Presented);
        s3.gpu_passes_untimed = 4; // có mẫu về trễ ở lần thử 4 và chỉ phủ một phần
        let mut s4 = stats(4, Some(4), O::Presented);
        s4.gpu = Some(GpuSample {
            attempt_id: 3,
            ns: 50,
        });
        let report = FrameReport::from_stats(&[s1, s2, s3, s4]);
        assert!(report.gpu_ns.is_some());
        assert_eq!((report.gpu_partial, report.gpu_passes_untimed), (1, 4));
        assert_eq!(
            (report.gpu_unsampled, report.gpu_unsampled_passes_untimed),
            (2, 5),
            "lần thử 1 và 2 không có mẫu; lần thử 3 đã có mẫu một phần nên không đếm lại"
        );
        let text = report.to_string();
        assert!(text.contains("GPU BỎ ĐO: 2 lần thử"), "{text}");
        assert!(text.contains("tổng 5 pass không đo"), "{text}");
        // Không mẫu GPU nào trong cả chuỗi: hàng GPU rỗng nhưng số pass bỏ đo vẫn hiện.
        let only = FrameReport::from_stats(&[s1, s2]);
        assert!(only.gpu_ns.is_none());
        assert_eq!(
            (
                only.gpu_partial,
                only.gpu_unsampled,
                only.gpu_unsampled_passes_untimed
            ),
            (0, 2, 5)
        );
        assert!(only.to_string().contains("| GPU | 0 | —"));
        // Không có pass bỏ đo thì không có dòng cảnh báo.
        let clean = FrameReport::from_stats(&[stats(1, Some(1), O::Presented)]);
        assert_eq!(clean.gpu_unsampled, 0);
        assert!(!clean.to_string().contains("BỎ ĐO"));
    }

    #[test]
    fn all_outcomes_are_listed_once_and_presented_matches_the_table() {
        use std::collections::HashSet;
        let names: HashSet<_> = FrameAttemptOutcome::ALL
            .iter()
            .map(|o| o.as_str())
            .collect();
        assert_eq!(names.len(), FrameAttemptOutcome::ALL.len());
        let presented: Vec<_> = FrameAttemptOutcome::ALL
            .iter()
            .filter(|o| o.presented())
            .collect();
        assert_eq!(presented.len(), 3);
    }
}
