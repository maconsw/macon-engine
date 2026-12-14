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
/// viewport + atlas glyph + buffer đọc về) và CPU (bản sao instance + ảnh trả về). Vượt ngân sách thì
/// bộ vẽ offscreen trả `Error::Budget`; đường cửa sổ không có kênh lỗi nên bỏ phần vượt và đếm trong
/// `Diagnostics`.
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

/// Bộ đếm những thứ đã bị BỎ (không vẽ) vì giới hạn, để không mất âm thầm. Cộng dồn từ khi tạo.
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
    /// Glyph MÀU không vẽ được (COLR v1, SVG, nội dung lạ) nên không vẽ; tính mỗi lần xuất hiện. Emoji
    /// bitmap (CBDT, sbix) và COLR v0 vẽ được và KHÔNG tính ở đây.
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
    /// Tổng số buffer instance đã tạo từ đầu.
    pub buffers_created: u64,
    /// Những gì đã bị bỏ vì giới hạn.
    pub diagnostics: Diagnostics,
    /// Byte GPU cố định/đang giữ do bộ vẽ ước tính (atlas mặt nạ + atlas màu RGBA 4 MiB, tạo lười khi
    /// có glyph màu đầu tiên + texture viewport + render target bền vững `R` nếu đang giữ).
    pub gpu_bytes_held: u64,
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

/// Tình trạng thiết bị GPU của bộ vẽ cửa sổ: mất device (chỉ ghi nhận, engine không tạo lại) và số lỗi
/// không bị scope bắt (lưới an toàn bất đồng bộ; không biết thuộc khung nào). Chia sẻ qua `Arc` với các
/// callback của wgpu (chạy ở luồng khác).
#[derive(Debug, Default)]
pub(crate) struct GpuHealth {
    lost: std::sync::Mutex<Option<String>>,
    uncaptured: std::sync::atomic::AtomicU64,
}

impl GpuHealth {
    /// Ghi nhận mất device; lần đầu thắng (lý do gốc).
    pub(crate) fn record_lost(&self, message: &str) {
        let mut lost = self
            .lost
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        lost.get_or_insert_with(|| message.to_owned());
    }

    /// Lý do mất device nếu đã mất.
    pub(crate) fn lost_message(&self) -> Option<String> {
        self.lost
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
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

impl Accounting {
    /// Byte instance còn có thể thêm vào lớp hiện tại, sau khi trừ mọi thứ đang cùng tồn tại: phần giữ
    /// ngoài bộ vẽ, `gpu_held` (atlas + texture viewport), instance của các lớp ngoài và `used_here` của
    /// lớp này (instance nằm cả ở CPU lẫn GPU).
    pub(crate) fn headroom(&self, gpu_held: u64, used_here: u64) -> u64 {
        let (gpu, cpu) = self.headroom_split(gpu_held, used_here);
        gpu.min(cpu)
    }

    /// Như `headroom` nhưng tách RIÊNG chỗ GPU và chỗ CPU (theo thứ tự `(gpu, cpu)`): để thứ chỉ tốn GPU
    /// (atlas) không bị trừ vào chỗ CPU.
    pub(crate) fn headroom_split(&self, gpu_held: u64, used_here: u64) -> (u64, u64) {
        let live = self.pending_instance.saturating_add(used_here);
        let gpu = self
            .budget
            .max_gpu_bytes
            .saturating_sub(self.reserved_gpu.saturating_add(gpu_held));
        let cpu = self.budget.max_cpu_bytes.saturating_sub(self.reserved_cpu);
        (gpu.saturating_sub(live), cpu.saturating_sub(live))
    }

    /// Một viewport cần texture mới `new_bytes` có vừa ngân sách không, khi `used_here` byte instance của
    /// lớp này đã dựng. Tính cả instance blit (`BYTES_PER_QUAD`) của chính viewport được dành chỗ TRƯỚC
    /// khi vẽ con, ở cả ngân sách GPU lẫn CPU.
    pub(crate) fn viewport_fits(&self, gpu_held: u64, used_here: u64, new_bytes: u64) -> bool {
        let live = self
            .pending_instance
            .saturating_add(used_here)
            .saturating_add(BYTES_PER_QUAD as u64);
        let gpu_total = self
            .reserved_gpu
            .saturating_add(gpu_held)
            .saturating_add(new_bytes)
            .saturating_add(live);
        let cpu_total = self.reserved_cpu.saturating_add(live);
        gpu_total <= self.budget.max_gpu_bytes && cpu_total <= self.budget.max_cpu_bytes
    }

    /// Render target bền vững `bytes` byte (ADR 0017 QĐ-9.1) có vừa trần GPU không, cùng mọi thứ đang cùng
    /// tồn tại: phần giữ ngoài bộ vẽ, `gpu_held` (KHÔNG gồm chính `R`), instance của các lớp ngoài và
    /// `used_here` byte instance của lớp chính. `R` chỉ tốn GPU nên không kiểm CPU.
    pub(crate) fn scene_fits(&self, gpu_held: u64, used_here: u64, bytes: u64) -> bool {
        self.reserved_gpu
            .saturating_add(gpu_held)
            .saturating_add(self.pending_instance)
            .saturating_add(used_here)
            .saturating_add(bytes)
            <= self.budget.max_gpu_bytes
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

    #[test]
    fn headroom_subtracts_reserved_held_and_live() {
        let mut a = accounting(1000, 1000);
        a.reserved_gpu = 100;
        a.pending_instance = 50;
        // GPU: 1000 - (100 + 200 held) = 700; CPU: 1000; min = 700; trừ live (50 + 30).
        assert_eq!(a.headroom(200, 30), 620);
    }

    #[test]
    fn headroom_uses_the_tighter_of_gpu_and_cpu_and_never_underflows() {
        let mut a = accounting(1000, 100);
        a.reserved_cpu = 90;
        assert_eq!(a.headroom(0, 0), 10);
        assert_eq!(a.headroom(0, 11), 0);
        assert_eq!(a.headroom(u64::MAX, 0), 0);
    }

    #[test]
    fn viewport_fit_counts_the_blit_instance_on_both_sides() {
        let blit = BYTES_PER_QUAD as u64;
        let a = accounting(1000 + blit, 1000);
        assert!(a.viewport_fits(0, 0, 1000));
        assert!(!a.viewport_fits(0, 0, 1001));
        // CPU chỉ nhìn instance (blit + đã dựng), không nhìn texture.
        let b = accounting(u64::MAX, blit - 1);
        assert!(!b.viewport_fits(0, 0, 0));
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
        assert_eq!(a.headroom(400, 0), 600);
    }

    #[test]
    fn health_records_loss_once_and_counts_uncaptured() {
        let h = GpuHealth::default();
        assert_eq!(h.lost_message(), None);
        h.record_lost("driver reset");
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
