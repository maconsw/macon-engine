//! Kế toán tài nguyên GPU/CPU của một bộ vẽ: ngân sách, bộ đếm bỏ/chẩn đoán, số liệu công khai.
//! Chỉ chứa dữ liệu và phép tính thuần (không gọi wgpu), để test trực tiếp; đồ họa ở `gpu/`.
//!
//! Hợp đồng tài nguyên của ADR 0015 (WP-T1, phần thuần CPU): bảng tay cầm có thế hệ
//! (`table::ResourceTable`, QĐ-2) và sổ byte (`ledger::ResourceLedger`, QĐ-4: tầng 1 và tầng 3; tầng 2
//! thuộc G2.5 sau khi M-4 được duyệt). Chưa nối vào
//! bộ vẽ: kho texture trong `Gpu` là WP-T2, `TargetPool`/`FramePins` là WP-RT1.

// Chưa có người gọi ngoài test cho tới WP-T2 (kho texture trong `Gpu`) và WP-RT1 (`TargetPool`).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) mod ledger;
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) mod table;

/// Số f32 mỗi instance (hình hoặc glyph): 4 vec4. Hằng này thuộc kế toán tài nguyên (`resource`
/// đứng dưới `gpu`); `gpu` dùng lại, nên `resource` không phụ thuộc `gpu`.
pub(crate) const FLOATS_PER_QUAD: usize = 16;
/// Số byte mỗi instance.
pub(crate) const BYTES_PER_QUAD: usize = FLOATS_PER_QUAD * 4;

/// Ngân sách TỔNG cho tài nguyên của một bộ vẽ: GPU (buffer instance + texture đích + texture
/// viewport + attachment nhiều mẫu + atlas glyph + buffer đọc về) và CPU (bản sao instance + ảnh trả
/// về). Vượt ngân sách thì bộ vẽ offscreen trả `Error::Budget`; đường cửa sổ không có kênh lỗi nên bỏ
/// phần vượt và đếm trong `Diagnostics`.
///
/// Mặc định 1 GiB mỗi loại: dưới nửa dung lượng bộ nhớ GPU dùng chung của máy tối thiểu mục tiêu
/// (2 GiB) và đủ cho cảnh 4,2 triệu hình (268 MB) hay ảnh 8000x8000; không phải số đã đo trên máy
/// tham chiếu.
///
/// GIỚI HẠN (đọc kỹ): đây là ƯỚC TÍNH tài nguyên mà Engine tự quản lý (đích + buffer đọc về + ảnh trả
/// về + atlas + texture viewport + instance), KHÔNG phải giới hạn tuyệt đối RAM/VRAM của cả tiến trình
/// (driver, font, ứng dụng, hệ điều hành nằm ngoài). Ở ĐƯỜNG CỬA SỔ ngân sách tính texture của surface
/// (swapchain) theo ƯỚC TÍNH `rộng × cao × byte/pixel × (độ trễ khung + 1)` và đặt bằng
/// `Context::set_budget`; đường offscreen đặt bằng `OffscreenRenderer::set_budget`. Bề mặt chỉ hỗ trợ
/// alpha mode `PostMultiplied` tính thêm byte THỰC của một ảnh trung gian cỡ bề mặt khi đang giữ nó; ảnh
/// đó được kiểm với ngân sách TRƯỚC khi tạo, không vừa thì khung không vẽ và báo
/// `FrameOutcome::ResourceExhausted`.
///
/// Attachment nhiều mẫu (`Msaa::X4`, `Msaa::Auto`) tính theo byte DANH NGHĨA `rộng × cao × byte/pixel × 4`, kể cả trên GPU giữ chúng
/// trong bộ nhớ tile mà không tốn VRAM thật. Chúng không bao giờ làm khung lỗi hay mất primitive: không vừa thì khung vẽ
/// ở 1 mẫu và đếm ở [`Diagnostics::effects_degraded`].
///
/// LƯU Ý: ngân sách KHÔNG biết VRAM thật; GPU nhỏ hơn ngân sách vẫn có thể hết bộ nhớ trước. Bộ vẽ
/// offscreen bắt lỗi hết bộ nhớ của wgpu (error scope) và trả `Error::Budget`; đường cửa sổ bắt bằng
/// scope đồng bộ quanh cấp phát/vẽ và báo `FrameOutcome::ResourceExhausted` (chưa kiểm với cửa sổ present
/// thật).
///
/// `#[non_exhaustive]`: bên ngoài crate không dựng bằng struct literal (kể cả `..mặc định`); dùng
/// `ResourceBudget::new(..)`, để thêm trường sau này không làm hỏng mã dùng.
///
/// ```compile_fail,E0639
/// use macon_engine::ResourceBudget;
///
/// let _ = ResourceBudget { max_gpu_bytes: 1, max_cpu_bytes: 1 };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ResourceBudget {
    /// Tổng byte GPU tối đa.
    pub max_gpu_bytes: u64,
    /// Tổng byte CPU tối đa cho dữ liệu của bộ vẽ.
    pub max_cpu_bytes: u64,
}

impl ResourceBudget {
    /// Ngân sách với `max_gpu_bytes` byte GPU và `max_cpu_bytes` byte CPU.
    ///
    /// ```
    /// use macon_engine::ResourceBudget;
    ///
    /// let budget = ResourceBudget::new(1 << 20, 2 << 20).with_max_cpu_bytes(4 << 20);
    /// assert_eq!(budget.max_gpu_bytes, 1 << 20);
    /// assert_eq!(budget.max_cpu_bytes, 4 << 20);
    /// ```
    pub const fn new(max_gpu_bytes: u64, max_cpu_bytes: u64) -> Self {
        Self {
            max_gpu_bytes,
            max_cpu_bytes,
        }
    }

    /// Đổi tổng byte GPU tối đa.
    #[must_use]
    pub const fn with_max_gpu_bytes(mut self, max_gpu_bytes: u64) -> Self {
        self.max_gpu_bytes = max_gpu_bytes;
        self
    }

    /// Đổi tổng byte CPU tối đa.
    #[must_use]
    pub const fn with_max_cpu_bytes(mut self, max_cpu_bytes: u64) -> Self {
        self.max_cpu_bytes = max_cpu_bytes;
        self
    }
}

impl Default for ResourceBudget {
    fn default() -> Self {
        Self::new(1 << 30, 1 << 30)
    }
}

/// Bộ đếm những thứ đã bị BỎ (không vẽ), vẽ bằng phương án lùi (`effects_skipped`) hoặc vẽ ở chất lượng thấp hơn
/// (`effects_degraded`) vì giới hạn, để không mất âm thầm. Cộng dồn từ khi tạo.
///
/// `#[non_exhaustive]`: bên ngoài crate không dựng bằng struct literal (kể cả `..mặc định`); dùng
/// `Diagnostics::default()`, để thêm trường sau này không làm hỏng mã dùng.
///
/// ```compile_fail,E0639
/// use macon_engine::Diagnostics;
///
/// let _ = Diagnostics { glyphs_dropped: 1, ..Diagnostics::default() };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Diagnostics {
    /// Glyph không vẽ được: atlas đầy / cache đầy / vượt ngân sách (kể cả atlas màu RGBA 4 MiB không vừa
    /// ngân sách khi gặp glyph màu đầu tiên).
    pub glyphs_dropped: u64,
    /// Primitive chữ bỏ nguyên khối vì cache glyph đã đầy giữa khung (không dàn chữ, nên không biết
    /// số glyph); khung kế tiếp xoá cache và được báo vẽ lại.
    pub texts_skipped: u64,
    /// Glyphs left blank because they cannot be drawn, counted at every appearance: colour glyphs in an
    /// unsupported format (SVG, unknown content), COLR v1 glyphs that are broken or too complex, glyphs larger
    /// than their atlas (2048 pixels on a side, 1024 for colour glyphs), and glyphs whose nested components
    /// exceed the fixed work limit (a broken or hostile font). Bitmap emoji (CBDT, sbix) and COLR (v0, v1) are drawn and NOT counted here.
    pub glyphs_unsupported: u64,
    /// Viewport bị bỏ: rỗng, quá lớn so với giới hạn texture, hoặc vượt ngân sách.
    pub viewports_skipped: u64,
    /// Hình (rect) bị bỏ vì vượt ngân sách instance.
    pub rects_dropped: u64,
    /// Trong các mục bị bỏ ở trên, số bị bỏ RIÊNG vì vượt `ResourceBudget`.
    pub over_budget: u64,
    /// Lệnh lồng (segment, nhóm clip, viewport) đã bị kẹp khỏi list lúc dựng vì sâu hơn
    /// [`crate::display_list::MAX_SEGMENT_DEPTH`] (cả nội dung của nó), trong phần list được vẽ: mỗi lệnh
    /// ngoài cùng vượt trần đếm một, mỗi lần vẽ. Tất định theo list (như viewport lồng), không làm khung
    /// thành "có primitive bị bỏ" của damage.
    pub nested_too_deep: u64,
    /// Hiệu ứng không vẽ được nên đi phương án lùi, mỗi lần vẽ đếm một. Hiện chỉ có gradient của hình
    /// chữ nhật (`RectPrimitive::paint`): hình vẫn được vẽ, tô bằng `fill` (cùng hình, cùng viền), khi
    /// tổng stop gradient của khung vượt trần, khi ngân sách không đủ chỗ cho dữ liệu gradient (nhưng đủ
    /// cho hình), hoặc khi device không có storage buffer ở fragment shader. Khác các bộ đếm trên: không
    /// có gì bị bỏ, nên KHÔNG cộng vào `over_budget` và bộ vẽ offscreen không trả lỗi vì nó. Hình không đủ
    /// chỗ cho chính nó thì bị bỏ như hình tô đặc (`rects_dropped`), không đếm ở đây.
    pub effects_skipped: u64,
    /// Draws that asked for several samples (`Msaa::X4`, or `Msaa::Auto` in a frame with a path) but had to draw the **whole**
    /// 2D part with 1 sample, one per draw: the multisampled attachments do not fit `ResourceBudget`, the GPU has just refused
    /// to allocate them (the renderer waits some frames and tries again), or the frame needs more targets than a frame plan can
    /// hold. The 2D image of that frame is the same as at `Msaa::Off`, byte for byte, and no primitive is left out, so this is
    /// **not** added to `over_budget` and offscreen rendering returns no error because of it. Counted at every profiler level.
    /// Always 0 at `Msaa::Off`, and in frames without a path at `Msaa::Auto` except for the 3D cells below.
    ///
    /// **Experimental.** Each 3D cell (`Primitive::Scene3d`) has its own sample count, apart from the 2D part: a cell that asks
    /// for several samples (`Msaa::X4` or `Msaa::Auto`) but is drawn with 1 adds one here at every draw. Cells left out are
    /// counted in `scenes_skipped`, not here.
    pub effects_degraded: u64,
    /// Path (`Primitive::Path`) không vẽ, mỗi lần vẽ đếm một: toạ độ tràn sau scale hay trường
    /// `StrokeStyle` gán thẳng không hợp lệ (tất định theo list: không cộng `over_budget`, offscreen vẫn
    /// `Ok`), lưới quá lớn hay thiếu ngân sách (cộng `over_budget`, offscreen trả lỗi), vượt cỡ buffer
    /// của device hay buffer dữ liệu tô của lớp đã đầy, hoặc device không có storage buffer ở fragment
    /// shader. Path nằm ngoài clip thì không vẽ và KHÔNG đếm.
    pub paths_dropped: u64,
    /// Path chưa vẽ ở khung này vì công tessellation của khung đã hết, mỗi lần vẽ đếm một. Bộ vẽ tự xin
    /// khung tiếp (có giới hạn) để vẽ nó; không phải lỗi, không cộng `over_budget`. Chỉ cửa sổ và headless
    /// đặt công tối đa mỗi khung; `OffscreenRenderer::render` không hoãn path nên luôn 0 ở đó.
    pub paths_deferred: u64,
    /// Ảnh (`Primitive::Image`) nhìn thấy được mà không vẽ, mỗi lần vẽ đếm một: texture đã huỷ, của bộ vẽ khác hay
    /// `Failed`, vùng nguồn rỗng sau khi kẹp vào texture (ba ca này không phải lỗi, offscreen vẫn `Ok`), hoặc thiếu
    /// ngân sách (cộng `over_budget`, offscreen trả lỗi). Ảnh không nhìn thấy (đích rỗng, opacity 0, ngoài clip hay
    /// ngoài đích) thì KHÔNG đếm.
    pub images_skipped: u64,
    /// Visible quad groups (`Primitive::Quads`) that were not drawn, counted once per draw: the group was destroyed or
    /// belongs to another renderer, the camera is not usable (neither is an error, the frame is still `Ok`), or the
    /// budget has no room (also counted in `over_budget`). **Experimental.**
    pub quad_groups_skipped: u64,
    /// **Experimental.** Objects left out of 3D cells that were drawn, counted at every draw: the mesh handle is dead or
    /// belongs to another renderer, the mesh is `Failed`, or the transform cannot be used (see
    /// [`Object3d::transform`](crate::graphics::Object3d::transform)). This is not an error: it is not added to
    /// `over_budget`, and offscreen rendering still returns `Ok`. Objects of a cell that was left out are not counted here,
    /// nor are those of an unchanged cell that the frame did not redraw.
    pub mesh_draws_skipped: u64,
    /// **Experimental.** 3D cells ([`Primitive::Scene3d`](crate::display_list::Primitive::Scene3d)) left out, counted at
    /// every draw: the cell is empty or larger than a texture may be, `ResourceBudget` has no room for it even at 1 sample,
    /// the frame needs more targets than a frame plan can hold, or the viewport or layer around it was left out (for example
    /// because it is nested in a layer, where viewports and layers are not drawn yet). It is **not** added to
    /// `over_budget`, even when the budget is the reason, and offscreen rendering still returns `Ok`. A cell that cannot be
    /// seen (outside the clip or the target), or that did not change and was not redrawn, is not counted.
    pub scenes_skipped: u64,
}

/// Số liệu tài nguyên GPU/cache đang giữ và đã cấp phát; để đo vòng đời, không phải API vẽ.
///
/// `#[non_exhaustive]`: bên ngoài crate không dựng bằng struct literal (kể cả `..mặc định`); dùng
/// `ResourceStats::default()`, để thêm trường sau này không làm hỏng mã dùng.
///
/// ```compile_fail,E0639
/// use macon_engine::ResourceStats;
///
/// let _ = ResourceStats { buffers_created: 1, ..ResourceStats::default() };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ResourceStats {
    /// Số mục trong cache glyph (kể cả glyph rỗng như khoảng trắng).
    pub glyph_cache_entries: usize,
    /// Số texture viewport đang giữ trong pool.
    pub viewport_textures: usize,
    /// Tổng số texture viewport đã tạo từ đầu.
    pub viewport_textures_created: u64,
    /// Tổng số buffer instance, buffer paint (dữ liệu gradient hay bản ghi màu path: mỗi khung, mỗi lớp có gradient
    /// hay path một buffer) và buffer đỉnh, chỉ số của path (mỗi khung, mỗi lớp có path hai buffer) đã tạo từ đầu. Mỗi ô 3D
    /// có vật thêm một buffer mỗi khung; buffer của lưới 3D KHÔNG tính.
    pub buffers_created: u64,
    /// Những gì đã bị bỏ vì giới hạn.
    pub diagnostics: Diagnostics,
    /// Byte GPU cố định/đang giữ do bộ vẽ ước tính (atlas mặt nạ + atlas màu RGBA 4 MiB, tạo lười khi
    /// có glyph màu đầu tiên + texture viewport + attachment nhiều mẫu ở `Msaa::X4`/`Msaa::Auto` + render target bền vững `R` nếu
    /// đang giữ + texture của ứng dụng + lưới 3D của ứng dụng, kể cả lưới đã huỷ mà GPU chưa xong). Gồm cả `texture_bytes` và
    /// `pending_release_bytes`; lưới 3D chưa có số riêng.
    pub gpu_bytes_held: u64,
    /// **Experimental.** Số texture của ứng dụng chưa huỷ, kể cả texture `Pending` và `Failed`.
    pub textures: u64,
    /// **Experimental.** Byte GPU của các texture đếm ở `textures`. Không gồm texture đã huỷ (xem
    /// `pending_release_bytes`). Đã gồm trong `gpu_bytes_held`.
    pub texture_bytes: u64,
    /// **Experimental.** Byte của tài nguyên đã huỷ mà engine chưa trả về ngân sách: GPU chưa xong, hoặc đã xong nhưng engine
    /// chưa xử lý (việc đó xảy ra ở một lần vẽ sau; đọc số liệu không làm số này đổi). Hiện chỉ gồm texture của ứng
    /// dụng. Không chồng với `texture_bytes`; đã gồm trong `gpu_bytes_held`.
    pub pending_release_bytes: u64,
    /// Byte của render target bền vững `R` đang giữ (`rộng × cao × 4`; 0 khi không có). Đã gồm trong
    /// `gpu_bytes_held`. `R` chỉ có khi bật `OffscreenConfig::with_retained_target` (ADR 0017 QĐ-9).
    pub scene_target_bytes: u64,
    /// Tổng số lần cấp `R` (texture mới) từ đầu.
    pub scene_targets_created: u64,
    /// Tổng số lần vẽ toàn khung lên `R` (đường `RenderPath::RetainedFull`, "gieo lại" `R`) từ đầu.
    pub scene_seeds: u64,
    /// Tổng số lần chép `R` sang đích từ đầu.
    pub scene_copies: u64,
    /// Tổng số lần vẽ đi đường thẳng vì không cấp được `R` (`DirectReason::NoBudget`) từ đầu.
    pub direct_no_budget_frames: u64,
}

impl ResourceStats {
    /// Số liệu của bộ vẽ này nối tiếp bộ vẽ trước ở cùng cửa sổ: bộ đếm cộng thêm `earlier`, để ứng dụng lấy hiệu số không
    /// bị âm khi GPU được tạo lại; số đang giữ là của riêng bộ vẽ này.
    pub(crate) fn continuing(self, earlier: &Self) -> Self {
        // Liệt kê đủ trường, không `..`: thêm trường mà quên quyết định nó cộng dồn hay không thì không biên dịch.
        let Self {
            glyph_cache_entries: _,
            viewport_textures: _,
            viewport_textures_created,
            buffers_created,
            diagnostics,
            gpu_bytes_held: _,
            textures: _,
            texture_bytes: _,
            pending_release_bytes: _,
            scene_target_bytes: _,
            scene_targets_created,
            scene_seeds,
            scene_copies,
            direct_no_budget_frames,
        } = *earlier;
        Self {
            viewport_textures_created: self.viewport_textures_created + viewport_textures_created,
            buffers_created: self.buffers_created + buffers_created,
            diagnostics: self.diagnostics.continuing(&diagnostics),
            scene_targets_created: self.scene_targets_created + scene_targets_created,
            scene_seeds: self.scene_seeds + scene_seeds,
            scene_copies: self.scene_copies + scene_copies,
            direct_no_budget_frames: self.direct_no_budget_frames + direct_no_budget_frames,
            ..self
        }
    }
}

impl Diagnostics {
    /// Như [`ResourceStats::continuing`]; mọi trường ở đây đều là bộ đếm.
    fn continuing(self, earlier: &Self) -> Self {
        let Self {
            glyphs_dropped,
            texts_skipped,
            glyphs_unsupported,
            viewports_skipped,
            rects_dropped,
            over_budget,
            nested_too_deep,
            effects_skipped,
            effects_degraded,
            paths_dropped,
            paths_deferred,
            images_skipped,
            quad_groups_skipped,
            mesh_draws_skipped,
            scenes_skipped,
        } = *earlier;
        Self {
            glyphs_dropped: self.glyphs_dropped + glyphs_dropped,
            texts_skipped: self.texts_skipped + texts_skipped,
            glyphs_unsupported: self.glyphs_unsupported + glyphs_unsupported,
            viewports_skipped: self.viewports_skipped + viewports_skipped,
            rects_dropped: self.rects_dropped + rects_dropped,
            over_budget: self.over_budget + over_budget,
            nested_too_deep: self.nested_too_deep + nested_too_deep,
            effects_skipped: self.effects_skipped + effects_skipped,
            effects_degraded: self.effects_degraded + effects_degraded,
            paths_dropped: self.paths_dropped + paths_dropped,
            paths_deferred: self.paths_deferred + paths_deferred,
            images_skipped: self.images_skipped + images_skipped,
            quad_groups_skipped: self.quad_groups_skipped + quad_groups_skipped,
            mesh_draws_skipped: self.mesh_draws_skipped + mesh_draws_skipped,
            scenes_skipped: self.scenes_skipped + scenes_skipped,
        }
    }
}

/// Phần của một bộ vẽ được chép sang bộ vẽ thay nó khi GPU mất. Mọi thứ khác dựng lại từ đầu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Handover {
    /// Ngân sách ứng dụng đã đặt.
    pub(crate) budget: ResourceBudget,
    /// Số liệu lúc thả; chỉ các bộ đếm được dùng tiếp ([`ResourceStats::continuing`]).
    pub(crate) counters: ResourceStats,
}

/// ƯỚC TÍNH byte của texture surface: `width × height × bytes_per_pixel × images`, với `images` =
/// `desired_maximum_frame_latency + 1`. Driver/compositor có thể cấp khác; `None` nếu tràn `u64`.
pub(crate) fn surface_bytes_estimate(
    width: u32,
    height: u32,
    bytes_per_pixel: u32,
    images: u32,
) -> Option<u64> {
    u64::from(width)
        .checked_mul(u64::from(height))?
        .checked_mul(u64::from(bytes_per_pixel))?
        .checked_mul(u64::from(images))
}

/// Phần của [`GpuHealth`] sau khoá.
#[derive(Default)]
struct Loss {
    /// Lý do mất device.
    reason: Option<String>,
    /// Lời báo chưa dùng ([`GpuHealth::on_lost`]).
    notify: Option<Box<dyn FnOnce() + Send>>,
}

/// Tình trạng thiết bị GPU của bộ vẽ cửa sổ: mất device (chỉ ghi nhận, `platform::gpu_slot` thay bộ vẽ) và số lỗi
/// không bị scope bắt (lưới an toàn bất đồng bộ; không biết thuộc khung nào). Chia sẻ qua `Arc` với các
/// callback của wgpu (chạy ở luồng khác).
///
/// Mất device có hai trường: cờ nguyên tử `is_lost` (đọc mỗi khung, một lần đọc `Acquire`, không khoá, không cấp
/// phát) và lý do (sau `Mutex`, chỉ đọc khi cờ đã bật). Cờ bật SAU khi lý do đã ghi (`Release`), nên thấy cờ là
/// thấy lý do.
#[derive(Default)]
pub(crate) struct GpuHealth {
    lost: std::sync::Mutex<Loss>,
    is_lost: std::sync::atomic::AtomicBool,
    uncaptured: std::sync::atomic::AtomicU64,
}

impl GpuHealth {
    fn loss(&self) -> std::sync::MutexGuard<'_, Loss> {
        self.lost
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Ghi nhận mất device; lần đầu thắng (lý do gốc) và chạy lời báo của `on_lost`.
    pub(crate) fn record_lost(&self, message: &str) {
        let mut loss = self.loss();
        loss.reason.get_or_insert_with(|| message.to_owned());
        let notify = loss.notify.take();
        // Bật cờ khi còn giữ khoá: `on_lost` thấy lý do thì bên được báo cũng thấy cờ.
        self.is_lost
            .store(true, std::sync::atomic::Ordering::Release);
        drop(loss);
        if let Some(notify) = notify {
            notify();
        }
    }

    /// Đăng ký `notify`: chạy đúng một lần khi device mất, trên luồng ghi nhận nó; device đã mất thì chạy ngay. Chỉ giữ
    /// lời báo đăng ký sau cùng.
    pub(crate) fn on_lost(&self, notify: impl FnOnce() + Send + 'static) {
        let mut loss = self.loss();
        if loss.reason.is_none() {
            loss.notify = Some(Box::new(notify));
            return;
        }
        drop(loss);
        notify();
    }

    /// Device đã mất chưa: một lần đọc nguyên tử, không khoá, không cấp phát (gọi được mỗi khung).
    pub(crate) fn is_lost(&self) -> bool {
        self.is_lost.load(std::sync::atomic::Ordering::Acquire)
    }

    /// Lý do mất device nếu đã mất. Device còn: chỉ đọc cờ (như [`GpuHealth::is_lost`]).
    pub(crate) fn lost_message(&self) -> Option<String> {
        if !self.is_lost() {
            return None;
        }
        self.loss().reason.clone()
    }

    /// Đếm một lỗi lọt ra ngoài mọi error scope và ghi ra stderr.
    pub(crate) fn record_uncaptured(&self, message: &str) {
        self.uncaptured
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        eprintln!("macon-engine: uncaptured GPU error: {message}");
    }

    /// Số lỗi không bị scope bắt từ khi tạo.
    pub(crate) fn uncaptured_count(&self) -> u64 {
        self.uncaptured.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// Trạng thái kế toán của MỘT bộ vẽ (không dùng chung giữa các bộ vẽ): ngân sách, phần đang giữ ngoài
/// bộ vẽ trong khung này, chẩn đoán và bộ đếm buffer. Mọi phép cộng dùng `saturating_*`.
#[derive(Debug, Default)]
pub(crate) struct Accounting {
    pub(crate) budget: ResourceBudget,
    /// Byte GPU/CPU đã giữ ngoài bộ vẽ (đích offscreen, buffer đọc về, ảnh trả về) trong khung này.
    pub(crate) reserved_gpu: u64,
    pub(crate) reserved_cpu: u64,
    /// Byte instance (bản sao CPU) mà các lớp NGOÀI đang giữ trong khi một viewport lồng dựng lớp trong.
    pub(crate) pending_instance: u64,
    /// ƯỚC TÍNH byte texture của surface (swapchain) ở đường cửa sổ; 0 ở offscreen (đích đã tính riêng).
    pub(crate) surface_bytes: u64,
    /// Byte THỰC của đích trung gian của bề mặt `PostMultiplied` đang giữ (0 nếu không có, và luôn 0 ở mode
    /// khác và ở offscreen). Chỉ `PostMultipliedOutput` ghi, cùng lúc với lúc nó thả hay tạo texture đó.
    pub(crate) staging_bytes: u64,
    pub(crate) diagnostics: Diagnostics,
    /// Số buffer instance đã tạo từ đầu (mỗi khung/lớp tạo mới; đo chi phí cấp phát).
    pub(crate) buffers_created: std::sync::atomic::AtomicU64,
}

/// Phần của [`Accounting`] mà lần phát lại nội dung lớp trả về mốc trước lần dựng đầu (WP-LAYER 3.6 (iv), (v); bảng
/// phân loại ở `gpu/context/replay.rs`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct AccountingMark {
    diagnostics: Diagnostics,
}

impl Accounting {
    /// Chụp trước lần dựng đầu của một lớp cần target. Destructure đầy đủ: thêm trường mà không xếp loại (khôi phục
    /// hay giữ) là lỗi biên dịch.
    pub(crate) fn replay_mark(&self) -> AccountingMark {
        let Self {
            // Khôi phục: mọi chẩn đoán là số đếm của nội dung (cả trường thêm sau này của `Diagnostics`).
            diagnostics,
            // Giữ: cấu hình và byte giữ ngoài lần dựng (đặt ngoài phần dựng instance).
            budget: _,
            reserved_gpu: _,
            reserved_cpu: _,
            surface_bytes: _,
            staging_bytes: _,
            // Giữ: chỗ đang giữ thật của build cha (cộng rồi trừ cân bằng quanh mỗi lần dựng), không phải số đếm.
            pending_instance: _,
            // Giữ: buffer tạo thật (không tạo trong lúc dựng).
            buffers_created: _,
        } = self;
        AccountingMark {
            diagnostics: *diagnostics,
        }
    }

    /// Trước một lần phát lại: phần khôi phục về `mark`.
    pub(crate) fn begin_replay(&mut self, mark: &AccountingMark) {
        let AccountingMark { diagnostics } = *mark;
        self.diagnostics = diagnostics;
    }
}

/// Nhu cầu chỗ của MỘT bước sắp làm trong lúc vẽ (xem [`Accounting::admission`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Demand {
    /// Byte GPU cố định sẽ cấp (texture viewport, atlas màu, đích, texture của ứng dụng).
    pub(crate) gpu: u64,
    /// Byte instance sẽ thêm vào lớp đang dựng (nằm cả ở CPU lẫn GPU).
    pub(crate) instance: u64,
}

impl Demand {
    /// Chỉ instance (`bytes` byte).
    pub(crate) const fn instance(bytes: u64) -> Self {
        Self {
            gpu: 0,
            instance: bytes,
        }
    }
}

/// Kết quả của [`Accounting::admission`]: phép kiểm xét cả render target bền vững `R` (byte thả được).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Admission {
    /// Vừa khi vẫn giữ `R`.
    Fits,
    /// Chỉ vừa khi thả `R`.
    FitsAfterShed,
    /// Không vừa kể cả khi thả `R`. `scene_short`: phần GPU cộng `R` cũng vượt trần (đang giữ `R` thì `R`
    /// góp vào phần thiếu).
    NoFit {
        /// Phần GPU cộng `R` vượt trần.
        scene_short: bool,
    },
}

impl Accounting {
    /// Phép kiểm chỗ DUY NHẤT của bộ vẽ (bất biến E-D3: thả `R` trước khi tạo hay bỏ): `demand` có vừa
    /// trần `ResourceBudget` cùng mọi thứ đang cùng tồn tại không. `held`: byte GPU đang giữ KHÔNG gồm
    /// `R`; `scene`: byte `R` (0 khi không có); `used_here`: instance đã dựng của lớp này. Tổng GPU = phần
    /// giữ ngoài bộ vẽ + `held` + instance của các lớp ngoài + `used_here` + nhu cầu; CPU chỉ nhìn instance
    /// (`R` không tốn CPU, nên thả `R` không bao giờ giúp phía CPU).
    ///
    /// Khi `R` vắng (`scene = 0`) kết quả chỉ là `Fits` hoặc `NoFit` và trùng [`Accounting::fits`]; bộ vẽ
    /// khi đó KHÔNG gọi hàm này (nhánh "`R` vắng" của `gpu/admit.rs` dùng phép so có sẵn trước E-D3).
    #[inline]
    pub(crate) fn admission(
        &self,
        held: u64,
        scene: u64,
        used_here: u64,
        demand: Demand,
    ) -> Admission {
        #[cfg(test)]
        ADMISSIONS.with(|n| n.set(n.get() + 1));
        let (gpu, cpu_ok) = self.totals(held, used_here, demand);
        let fits_without = cpu_ok && gpu <= self.budget.max_gpu_bytes;
        let fits_with_scene = gpu.saturating_add(scene) <= self.budget.max_gpu_bytes;
        match (fits_without, fits_with_scene) {
            (true, true) => Admission::Fits,
            (true, false) => Admission::FitsAfterShed,
            (false, with) => Admission::NoFit { scene_short: !with },
        }
    }

    /// [`Accounting::admission`] cho phép chọn số mẫu (`gpu/samples.rs`, I-11 của WP-MSAA): `None` nếu tổng GPU (gồm
    /// `R`) hay tổng CPU tràn `u64`. `admission` cộng bão hoà, nên với trần `u64::MAX` nó coi tổng tràn là vừa.
    pub(crate) fn checked_admission(
        &self,
        held: u64,
        scene: u64,
        used_here: u64,
        demand: Demand,
    ) -> Option<Admission> {
        let live = self
            .pending_instance
            .checked_add(used_here)?
            .checked_add(demand.instance)?;
        self.reserved_cpu.checked_add(live)?;
        self.reserved_gpu
            .checked_add(held)?
            .checked_add(scene)?
            .checked_add(live)?
            .checked_add(demand.gpu)?;
        Some(self.admission(held, scene, used_here, demand))
    }

    /// Phía GPU có thiếu chỗ cho `demand` khi vẫn giữ `R` (`scene` byte) không: chỉ khi đó thả byte GPU mới giúp được.
    pub(crate) fn gpu_short(&self, held: u64, scene: u64, used_here: u64, demand: Demand) -> bool {
        let (gpu, _) = self.totals(held, used_here, demand);
        gpu.saturating_add(scene) > self.budget.max_gpu_bytes
    }

    /// `demand` có vừa trần khi KHÔNG có `R` không: cùng phép tính với [`Accounting::admission`] (`scene =
    /// 0`), không bộ đếm. Phép kiểm texture viewport của bộ vẽ khi `R` vắng (như trước E-D3).
    pub(crate) fn fits(&self, held: u64, used_here: u64, demand: Demand) -> bool {
        let (gpu, cpu_ok) = self.totals(held, used_here, demand);
        cpu_ok && gpu <= self.budget.max_gpu_bytes
    }

    /// Tổng GPU (không gồm `R`) sau `demand`, và phía CPU có vừa không. Phép tính chung của
    /// [`Accounting::admission`] và [`Accounting::fits`].
    #[inline]
    fn totals(&self, held: u64, used_here: u64, demand: Demand) -> (u64, bool) {
        let live = self
            .pending_instance
            .saturating_add(used_here)
            .saturating_add(demand.instance);
        let gpu = self
            .reserved_gpu
            .saturating_add(held)
            .saturating_add(live)
            .saturating_add(demand.gpu);
        let cpu_ok = self.reserved_cpu.saturating_add(live) <= self.budget.max_cpu_bytes;
        (gpu, cpu_ok)
    }

    /// Byte instance còn có thể thêm vào lớp hiện tại khi KHÔNG có `R` (nhỏ hơn của hai chỗ trong
    /// [`Accounting::headroom_split`]). Phép kiểm mỗi hình của bộ vẽ khi `R` vắng (như trước E-D3).
    pub(crate) fn headroom(&self, gpu_held: u64, used_here: u64) -> u64 {
        let (gpu, cpu) = self.headroom_split(gpu_held, used_here);
        gpu.min(cpu)
    }

    /// Byte instance còn ghi được vào lớp hiện tại (KHÔNG tính `R`), tách RIÊNG chỗ GPU và chỗ CPU (theo
    /// thứ tự `(gpu, cpu)`): để cắt trước chuỗi chữ dài (ký tự vượt chỗ này không bao giờ vừa), và là chỗ
    /// của phiên nhận chỗ khi `R` vắng (`gpu/admit.rs`, tính một lần mỗi phiên).
    pub(crate) fn headroom_split(&self, gpu_held: u64, used_here: u64) -> (u64, u64) {
        let live = self.pending_instance.saturating_add(used_here);
        let gpu = self
            .budget
            .max_gpu_bytes
            .saturating_sub(self.reserved_gpu.saturating_add(gpu_held));
        let cpu = self.budget.max_cpu_bytes.saturating_sub(self.reserved_cpu);
        (gpu.saturating_sub(live), cpu.saturating_sub(live))
    }

    /// Phần giữ cố định (`gpu_held`: atlas + viewport + ƯỚC TÍNH surface) cộng phần giữ ngoài bộ vẽ đã vượt
    /// hạn GPU chưa. Khác `headroom`: kể cả khi khung rỗng (không có gì để bỏ) vẫn báo vượt.
    pub(crate) fn gpu_over_budget(&self, gpu_held: u64) -> bool {
        self.reserved_gpu.saturating_add(gpu_held) > self.budget.max_gpu_bytes
    }

    /// Quên phần giữ ngoài bộ vẽ sau mỗi lần `render`.
    pub(crate) fn clear_reservations(&mut self) {
        self.reserved_gpu = 0;
        self.reserved_cpu = 0;
    }
}

#[cfg(test)]
thread_local! {
    /// Số lần luồng này gọi [`Accounting::admission`] (đo khối lượng việc tất định, không theo đồng hồ).
    static ADMISSIONS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Số lần luồng này đã gọi [`Accounting::admission`] (chỉ test; cộng dồn, người đọc lấy hiệu).
#[cfg(test)]
pub(crate) fn admission_calls() -> u64 {
    ADMISSIONS.with(std::cell::Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accounting(max_gpu: u64, max_cpu: u64) -> Accounting {
        Accounting {
            budget: ResourceBudget {
                max_gpu_bytes: max_gpu,
                max_cpu_bytes: max_cpu,
            },
            ..Accounting::default()
        }
    }

    const NO_FIT: Admission = Admission::NoFit { scene_short: true };

    #[test]
    fn admission_subtracts_reserved_held_and_live() {
        let mut a = accounting(1000, 1000);
        a.reserved_gpu = 100;
        a.pending_instance = 50;
        // GPU: 1000 - (100 + 200 held) = 700; trừ live (50 + 30) còn 620 byte instance.
        assert_eq!(
            a.admission(200, 0, 30, Demand::instance(620)),
            Admission::Fits
        );
        assert_eq!(a.admission(200, 0, 30, Demand::instance(621)), NO_FIT);
        assert_eq!(a.headroom_split(200, 30), (620, 920));
    }

    #[test]
    fn admission_uses_both_gpu_and_cpu_and_never_overflows() {
        let mut a = accounting(1000, 100);
        a.reserved_cpu = 90;
        assert_eq!(a.admission(0, 0, 0, Demand::instance(10)), Admission::Fits);
        // Thiếu CPU: phần GPU (kể cả `R`) vẫn vừa nên `R` không góp vào phần thiếu.
        assert_eq!(
            a.admission(0, 500, 0, Demand::instance(11)),
            Admission::NoFit { scene_short: false }
        );
        assert_eq!(a.admission(u64::MAX, 0, 0, Demand::instance(1)), NO_FIT);
        assert_eq!(
            a.admission(0, u64::MAX, 0, Demand::default()),
            Admission::FitsAfterShed
        );
    }

    /// `R` là phần thả được: vừa khi có `R` ⇒ `Fits`; chỉ vừa khi không có ⇒ `FitsAfterShed`; không vừa cả
    /// khi không có ⇒ `NoFit`, kèm `R` có góp vào phần thiếu GPU không.
    #[test]
    fn admission_classifies_the_scene_target() {
        let a = accounting(1000, 1000);
        let d = Demand {
            gpu: 300,
            instance: 100,
        };
        assert_eq!(a.admission(500, 100, 0, d), Admission::Fits);
        assert_eq!(a.admission(500, 101, 0, d), Admission::FitsAfterShed);
        assert_eq!(a.admission(601, 100, 0, d), NO_FIT);
        assert_eq!(
            a.admission(601, 0, 0, d),
            Admission::NoFit { scene_short: true }
        );
    }

    #[test]
    fn viewport_demand_counts_the_blit_instance_on_both_sides() {
        let blit = BYTES_PER_QUAD as u64;
        let a = accounting(1000 + blit, 1000);
        let viewport = |bytes| Demand {
            gpu: bytes,
            instance: blit,
        };
        assert_eq!(a.admission(0, 0, 0, viewport(1000)), Admission::Fits);
        assert_eq!(a.admission(0, 0, 0, viewport(1001)), NO_FIT);
        // CPU chỉ nhìn instance (blit + đã dựng), không nhìn texture.
        let b = accounting(u64::MAX, blit - 1);
        assert_eq!(
            b.admission(0, 0, 0, viewport(0)),
            Admission::NoFit { scene_short: false }
        );
    }

    #[test]
    fn clearing_reservations_keeps_budget_and_diagnostics() {
        let mut a = accounting(10, 10);
        a.reserved_gpu = 5;
        a.reserved_cpu = 6;
        a.diagnostics.over_budget = 3;
        a.clear_reservations();
        assert_eq!((a.reserved_gpu, a.reserved_cpu), (0, 0));
        assert_eq!(a.budget.max_gpu_bytes, 10);
        assert_eq!(a.diagnostics.over_budget, 3);
    }

    /// Mọi trường mang giá trị khác nhau, để trường nào chép nhầm cũng lộ.
    #[test]
    fn counters_continue_and_held_amounts_do_not() {
        let stats = |k: u64| ResourceStats {
            glyph_cache_entries: k as usize,
            viewport_textures: 2 * k as usize,
            viewport_textures_created: 3 * k,
            buffers_created: 4 * k,
            diagnostics: Diagnostics {
                glyphs_dropped: 5 * k,
                texts_skipped: 6 * k,
                glyphs_unsupported: 7 * k,
                viewports_skipped: 8 * k,
                rects_dropped: 9 * k,
                over_budget: 10 * k,
                nested_too_deep: 11 * k,
                effects_skipped: 12 * k,
                effects_degraded: 13 * k,
                paths_dropped: 14 * k,
                paths_deferred: 15 * k,
                images_skipped: 22 * k,
                quad_groups_skipped: 26 * k,
                mesh_draws_skipped: 27 * k,
                scenes_skipped: 28 * k,
            },
            gpu_bytes_held: 16 * k,
            scene_target_bytes: 17 * k,
            scene_targets_created: 18 * k,
            scene_seeds: 19 * k,
            scene_copies: 20 * k,
            direct_no_budget_frames: 21 * k,
            textures: 23 * k,
            texture_bytes: 24 * k,
            pending_release_bytes: 25 * k,
        };
        let now = stats(1);
        assert_eq!(
            now.continuing(&stats(100)),
            ResourceStats {
                glyph_cache_entries: now.glyph_cache_entries,
                viewport_textures: now.viewport_textures,
                gpu_bytes_held: now.gpu_bytes_held,
                textures: now.textures,
                texture_bytes: now.texture_bytes,
                pending_release_bytes: now.pending_release_bytes,
                scene_target_bytes: now.scene_target_bytes,
                ..stats(101)
            }
        );
    }

    #[test]
    fn surface_estimate_is_width_height_bpp_times_images() {
        assert_eq!(
            surface_bytes_estimate(1280, 720, 4, 3),
            Some(1280 * 720 * 4 * 3)
        );
        assert_eq!(surface_bytes_estimate(0, 720, 4, 3), Some(0));
        assert_eq!(surface_bytes_estimate(1, 1, 4, 1), Some(4));
        assert_eq!(
            surface_bytes_estimate(8192, 8192, 4, 3),
            Some(8192 * 8192 * 4 * 3)
        );
    }

    #[test]
    fn surface_estimate_overflow_is_none() {
        assert_eq!(
            surface_bytes_estimate(u32::MAX, u32::MAX, u32::MAX, u32::MAX),
            None
        );
    }

    #[test]
    fn surface_bytes_shrink_the_headroom() {
        let mut a = accounting(1000, 1000);
        a.surface_bytes = 400;
        // Cùng truy vấn với `gpu_held` đã gồm surface do Gpu cộng vào; ở đây kiểm Accounting giữ giá trị.
        assert_eq!(a.surface_bytes, 400);
        assert_eq!(a.headroom_split(400, 0), (600, 1000));
    }

    /// W-10: lời báo mất device chạy đúng một lần, kể cả khi device mất trước lúc đăng ký.
    #[test]
    fn losing_the_device_notifies_once_whatever_the_order() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU32, Ordering};
        for lost_first in [false, true] {
            let h = GpuHealth::default();
            let calls = Arc::new(AtomicU32::new(0));
            let counter = Arc::clone(&calls);
            if lost_first {
                h.record_lost("driver reset");
            }
            h.on_lost(move || {
                counter.fetch_add(1, Ordering::Relaxed);
            });
            assert_eq!(calls.load(Ordering::Relaxed), u32::from(lost_first));
            h.record_lost("driver reset");
            h.record_lost("second");
            assert_eq!(calls.load(Ordering::Relaxed), 1, "lost_first={lost_first}");
        }
    }

    #[test]
    fn health_records_loss_once_and_counts_uncaptured() {
        let h = GpuHealth::default();
        assert_eq!(h.lost_message(), None);
        assert!(!h.is_lost());
        h.record_lost("driver reset");
        assert!(h.is_lost());
        h.record_lost("second");
        assert_eq!(h.lost_message().as_deref(), Some("driver reset"));
        h.record_uncaptured("oom");
        h.record_uncaptured("oom");
        assert_eq!(h.uncaptured_count(), 2);
    }

    /// P1-c: giữ cố định (atlas + viewport + ƯỚC TÍNH surface) đã vượt hạn GPU thì báo vượt, kể cả khi khung rỗng.
    #[test]
    fn held_bytes_over_the_gpu_budget_are_detected() {
        let mut a = accounting(1000, 1000);
        assert!(!a.gpu_over_budget(1000));
        assert!(a.gpu_over_budget(1001));
        a.reserved_gpu = 10;
        assert!(a.gpu_over_budget(991));
        assert!(!a.gpu_over_budget(990));
        assert!(a.gpu_over_budget(u64::MAX), "không tràn số");
    }
}
