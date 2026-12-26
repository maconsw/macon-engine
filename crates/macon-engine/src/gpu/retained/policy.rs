//! Máy trạng thái của render target bền vững `R` và bộ chọn đường vẽ (ADR 0017 QĐ-9.1, QĐ-9.2; E-D3).
//!
//! Dữ liệu thuần: không `wgpu`, không cấp phát. Bộ vẽ (`gpu/retained.rs`) đưa sự kiện và damage vào
//! [`SceneMachine`], rồi tạo texture khi máy vừa cấp `R` (có texture ⇔ trạng thái khác Vắng). Trần cứng,
//! sổ cái và việc thả texture đi qua trait [`SceneBudget`] để test thay bằng ngân sách giả và kiểm thứ tự
//! lời gọi.
//!
//! # Thả `R`
//! Mọi đường về Vắng (sự kiện, đổi cỡ, tắt cờ, lỗi cấp `R`) đi qua MỘT hàm, `SceneMachine::drop_scene`:
//! [`SceneBudget::drop_texture`] (thả đối tượng texture) RỒI [`SceneBudget::release`] (trả byte về sổ). Sổ
//! vì vậy không bao giờ nhỏ hơn byte của texture còn sống (Codex ed3a-r2).
//!
//! # Trạng thái (QĐ-9.1)
//! - **Vắng**: không texture, không giữ byte nào trong sổ cái.
//! - **Cũ**: có texture, nội dung không khớp bản ghi khung trước; khung kế không được đi P hay C.
//! - **Hợp lệ**: nội dung `R` bằng ảnh vẽ toàn bộ của list mà bản ghi damage đang lưu.
//!
//! Mất device chốt Vắng: từ [`SceneEvent::DeviceLost`], `R` không còn được muốn, bộ chọn trả D `Disabled`
//! và không cấp lại `R` ở khung đó lẫn mọi khung sau (device của bộ vẽ không hợp lệ lại; Codex ed3a-r4).
//!
//! Bảng sự kiện → trạng thái đầy đủ: `changes/E-D3.md` mục 4.1. Bộ chọn: QĐ-9.2 nguyên văn, cộng tham số
//! năng lực [`PathCaps`] của bộ thực thi (không có năng lực thì `a > 0` vẽ toàn khung, như cổng MSAA của
//! QĐ-10).
//!
//! # Hằng tạm
//! [`T_PARTIAL_PCT`], [`N_LARGE_STREAK`], [`K_SCENE`], [`RETRY_AFTER_FRAMES`] là số TẠM, chưa đo: E-D4
//! chốt `T_partial`, `N` bằng bench (QĐ-9.2) và thời gian chờ sau lỗi cấp `R`, đo `K_SCENE` khi có
//! backdrop (ADR 0015 QĐ-9). Chỉ có hiệu lực khi cờ bật. Theo quyết định của chủ dự án (2026-12-15, ADR
//! 0017 QĐ-9.2 ghi chú E-D3a), chúng là tham số NỘI BỘ: giữ `pub(crate)`, không đưa vào `OffscreenConfig`
//! hay API công khai nào; E-D4 chốt số chính thức trước khi mở damage rendering cho cửa sổ.
//!
//! # Lỗi cấp `R` (khác lỗi ghi vào `R` đã có)
//! Lỗi scope ở khung VỪA cấp `R` coi là lỗi cấp `R` (có thể chính texture `R` không cấp được, vd. OOM):
//! thả `R` và trả sổ (Vắng), rồi [`RETRY_AFTER_FRAMES`] khung muốn cấp `R` đi D `NoBudget` (hoặc tới khi
//! `ResourceBudget` đổi). Lỗi scope ở khung ghi vào `R` đã có giữ hành vi ADR: Cũ.

use std::time::Duration;

use crate::gpu::targets::book::{TargetDesc, TargetFormat};
use crate::profile::{DirectReason, RenderPath, SceneTargetState};

/// `T_partial` tạm (phần trăm diện tích khung): `a ≥ T_partial` là damage lớn. Số của brief E-D3, chưa đo.
pub(crate) const T_PARTIAL_PCT: u64 = 25;

/// `N` tạm: số khung damage lớn liên tiếp để đi đường D (khung không có backdrop). Giữa lưới {1, 2, 4, 8}
/// của QĐ-9.2; chưa đo.
pub(crate) const N_LARGE_STREAK: u32 = 4;

/// `K_SCENE` (ADR 0015 QĐ-9): `R` còn được muốn trong ngần này khung sau pass đọc cảnh gần nhất. Đề xuất,
/// chưa đo. Khi cờ tắt còn hạn [`T_SCENE`], mốc nào đến trước thì áp dụng.
pub(crate) const K_SCENE: u32 = 60;

/// `T_SCENE` (ADR 0015 QĐ-9, sửa 22): khi cờ tắt, `R` hết được muốn sau ngần này kể từ khung đọc cảnh gần nhất, kể cả khi
/// không có khung nào nữa. Đề xuất, chưa đo.
pub(crate) const T_SCENE: Duration = Duration::from_secs(1);

/// Sau lỗi cấp `R` (lỗi scope ở chính khung vừa cấp `R`): số khung muốn cấp `R` phải đi D `NoBudget`
/// trước khi thử cấp lại, trừ khi `ResourceBudget` đổi. TẠM tới E-D4 (PM, Codex ed3a-r1 #3); chưa đo.
pub(crate) const RETRY_AFTER_FRAMES: u32 = 8;

/// Byte của `R` cỡ `size`, định dạng `format` (số byte mỗi pixel thật của đích, WP-MSAA 7.1): byte của mô tả
/// `TargetDesc::scene` mà pool cấp, tràn thì `u64::MAX` (không bao giờ vừa).
#[inline]
pub(crate) fn scene_bytes(size: (u32, u32), format: TargetFormat) -> u64 {
    TargetDesc::scene(size, format).bytes()
}

/// Hai lớp kiểm khi cấp `R`, theo thứ tự của ADR 0015 QĐ-4 (trần cứng trước, hạn mức mềm sau).
pub(crate) trait SceneBudget {
    /// Trần cứng `ResourceBudget`: thêm `bytes` byte có vừa không. Chỉ kiểm, không đặt trước gì.
    fn hard_fits(&mut self, bytes: u64) -> bool;
    /// Sổ cái (`GpuLayer`, cache `macon.scene_target`): đặt sàn hạn mức `bytes` rồi `try_reserve(bytes)`.
    /// Bị từ chối thì trả sàn về 0 và không giữ byte nào; trả `false`.
    fn reserve(&mut self, bytes: u64) -> bool;
    /// Trả `bytes` byte về sổ và đặt sàn về 0. Khi thả `R`: chỉ gọi SAU [`SceneBudget::drop_texture`]
    /// (`SceneMachine::drop_scene`). Ngoài ra chỉ để hoàn lần đặt trước vừa bị trần cứng từ chối (móc
    /// [`RESERVE_FIRST`]), lúc chưa có texture.
    fn release(&mut self, bytes: u64);
    /// Thả đối tượng texture `R` của bộ thực thi (không có thì thôi). Chỉ `SceneMachine::drop_scene` gọi,
    /// TRƯỚC [`SceneBudget::release`].
    fn drop_texture(&mut self);
    /// Đuổi mục rảnh `GpuLayer` của engine (pool viewport chưa dùng khung này), trước lần hỏi lại.
    fn evict_idle(&mut self);
}

/// Năng lực của bộ thực thi ở khung này. `false`: bộ chọn trả F thay cho đường đó. Mặc định không có đường nào; bộ vẽ bật cả
/// hai, trừ khi khung không vẽ một phần được (`Gpu::choose_path`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct PathCaps {
    /// Vẽ một phần lên `R` (đường P).
    pub(crate) partial: bool,
    /// Chỉ chép `R` (đường C).
    pub(crate) copy_only: bool,
}

#[cfg(test)]
impl PathCaps {
    /// Bộ thực thi có cả P và C (E-D3b).
    pub(crate) const ALL: Self = Self {
        partial: true,
        copy_only: true,
    };
}

/// Damage của nội dung một khung, đủ để tính `a` (QĐ-9: sau khi gộp vùng).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameDamage {
    /// Kích hoạt toàn khung của QĐ-8, hoặc không biết damage (mức đo `Off`): `a = 1`.
    pub(crate) full: bool,
    /// `damage_px_merged`.
    pub(crate) px: u64,
    /// Rộng × cao vật lý của đích.
    pub(crate) total: u64,
}

impl FrameDamage {
    /// Damage toàn khung (`a = 1`).
    pub(crate) const fn full(total: u64) -> Self {
        Self {
            full: true,
            px: total,
            total,
        }
    }

    /// `a ≥ T_partial`, so số nguyên chính xác (`px · 100 ≥ T · total`).
    fn large(self) -> bool {
        #[cfg(test)]
        if NEVER_LARGE.with(std::cell::Cell::get) && self.total > 0 {
            return false;
        }
        self.full
            || self.total == 0
            || u128::from(self.px) * 100 >= u128::from(T_PARTIAL_PCT) * u128::from(self.total)
    }

    /// `a = 0`.
    fn empty(self) -> bool {
        !self.full && self.total > 0 && self.px == 0
    }

    /// `a` dạng số thực (chỉ chẩn đoán; bộ chọn dùng [`FrameDamage::large`]).
    pub(crate) fn fraction(self) -> f32 {
        if self.full || self.total == 0 {
            1.0
        } else {
            (self.px as f64 / self.total as f64).min(1.0) as f32
        }
    }
}

/// Đầu vào của một khung lúc chọn đường (sau khi dựng instance và tính damage).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameInput {
    pub(crate) damage: FrameDamage,
    /// Số mẫu HIỆU LỰC của pass lớp chính trong khung này (`SampleChoice::samples`), không phải số mẫu cấu hình: khung bị
    /// hạ mẫu là 1 (WP-MSAA I-9).
    pub(crate) samples: u32,
    pub(crate) caps: PathCaps,
}

/// Quyết định của một khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Decision {
    pub(crate) path: RenderPath,
    /// `Some` khi và chỉ khi `path == Direct`.
    pub(crate) reason: Option<DirectReason>,
    /// Khung chép `R` sang đích (F, P, C).
    pub(crate) copy: bool,
}

impl Decision {
    /// Đường D với lý do `reason` (bộ vẽ không có `R`, vd. cửa sổ: `DirectReason::Disabled`).
    pub(crate) const fn direct(reason: DirectReason) -> Self {
        Self {
            path: RenderPath::Direct,
            reason: Some(reason),
            copy: false,
        }
    }

    const fn retained(path: RenderPath) -> Self {
        Self {
            path,
            reason: None,
            copy: true,
        }
    }

    /// Khung ghi nội dung vào `R` (F, P).
    pub(crate) fn writes_scene(self) -> bool {
        matches!(
            self.path,
            RenderPath::RetainedFull | RenderPath::RetainedPartial
        )
    }
}

/// Sự kiện ngoài lượt chọn đường của khung (QĐ-9.1, bảng "bỏ `R`" và "không vô hiệu").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SceneEvent {
    /// Mất device: mọi tài nguyên mất. Chốt lại: từ đó `R` không được cấp lại (device không hợp lệ lại).
    DeviceLost,
    /// Định dạng đích đổi: `R` phải cùng định dạng (QĐ-10). Đích offscreen có định dạng cố định nên chưa
    /// bộ vẽ nào phát; giữ trong bảng sự kiện cho đường cửa sổ (E-D4) và mô hình tham chiếu.
    #[cfg_attr(not(test), allow(dead_code))]
    FormatChanged,
    /// Hạn mức `GpuLayer` của `R` tụt dưới `bytes(R)` (áp lực, đổi hồ sơ, cache khác đăng ký).
    QuotaBelow,
    /// Trần cứng `ResourceBudget` thiếu chỗ (phép nhận chỗ `gpu/admit.rs`): chỉ vừa khi thả `R`
    /// (`FitsAfterShed`: thả `R` trước khi tạo/thêm), hoặc không vừa mà `R` góp vào phần thiếu GPU (thả `R`
    /// trước khi bỏ). Vừa khi vẫn giữ `R`, hoặc chỉ thiếu CPU: giữ `R`, không phát sự kiện.
    HardBudget,
    /// Sổ cái của bộ vẽ đổi (gắn sổ khác): byte ở sổ cũ phải trả.
    LedgerChanged,
    /// Bề mặt mất hoặc lỗi thời mà không đổi cỡ/định dạng: `R` không phụ thuộc swapchain, giữ nguyên.
    /// Chỉ đường cửa sổ có (E-D4/E-D5); giữ trong bảng sự kiện và mô hình tham chiếu.
    #[cfg_attr(not(test), allow(dead_code))]
    SurfaceLost,
}

/// Kết cục của khung đối với `R`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct FrameOutcome {
    /// Error scope (validation, hết bộ nhớ) báo lỗi trong khung.
    pub(crate) scope_error: bool,
    /// Khung có primitive bị bỏ (ngân sách, atlas) hoặc atlas đầy (`NeedsRetry(AtlasReset)`).
    pub(crate) dropped: bool,
}

/// Bộ đếm cộng dồn của máy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct SceneCounters {
    /// Số lần cấp `R` (texture mới).
    pub(crate) created: u64,
    /// Số khung đi F (gieo lại `R`).
    pub(crate) seeds: u64,
    /// Số lần chép `R` sang đích.
    pub(crate) copies: u64,
    /// Số khung đi D vì không cấp được `R` (QĐ-12.3 bước 3).
    pub(crate) direct_no_budget: u64,
}

/// Máy trạng thái của `R` cho một bộ vẽ.
#[derive(Debug, Clone)]
pub(crate) struct SceneMachine {
    state: SceneState,
    /// Định dạng đích của bộ vẽ (định dạng của `R`, số byte mỗi pixel thật).
    format: TargetFormat,
    /// Cỡ của `R` (khi khác Vắng).
    size: (u32, u32),
    /// Số mẫu mà nội dung `R` đã được vẽ (WP-MSAA I-10): phần của phiên bản nội dung. `finish` ghi ở mọi khung ghi `R`;
    /// chỉ có nghĩa khi `R` Hợp lệ.
    content_samples: u32,
    /// Cỡ đích của khung trước (mọi khung, kể cả cờ tắt); `None` trước khung đầu.
    last_size: Option<(u32, u32)>,
    /// Khung đang chạy có đổi cỡ so với khung trước.
    resizing: bool,
    /// Cờ damage rendering của khung đang chạy.
    enabled: bool,
    /// Khung đang chạy có pass đọc cảnh (`b`).
    scene_reads: bool,
    /// Khung đang chạy có tấm muốn đọc cảnh mà `R` không cấp được: tấm lùi, khung đi D `NoBudget`.
    scene_denied: bool,
    /// Số khung từ pass đọc cảnh gần nhất (0: khung này); `None`: chưa từng có.
    since_scene_read: Option<u32>,
    /// `chuỗi_lớn` của QĐ-9.2.
    streak: u32,
    counters: SceneCounters,
    /// `R` được cấp trong lần thử đang chạy (lỗi scope của lần thử là lỗi cấp `R`).
    fresh: bool,
    /// Số khung muốn cấp `R` còn phải đi D sau lỗi cấp `R`.
    retry_in: u32,
    /// `ResourceBudget` `(max_gpu, max_cpu)` hiện tại, và lúc lỗi cấp `R` gần nhất.
    budget_key: (u64, u64),
    failed_key: (u64, u64),
    /// Đã nhận [`SceneEvent::DeviceLost`]: device của bộ vẽ đã mất và không bao giờ hợp lệ lại (bộ vẽ không
    /// tạo lại device; ứng dụng tạo bộ vẽ mới). Từ đó `R` không được muốn: Vắng mãi, bộ chọn trả D
    /// `Disabled` và không bao giờ gọi `allocate` (Codex ed3a-r4).
    device_lost: bool,
}

/// Trạng thái nội bộ (kiểu riêng để `Default` là Vắng mà không phụ thuộc kiểu công khai).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum SceneState {
    #[default]
    Absent,
    Stale,
    Valid,
}

impl SceneMachine {
    /// Máy ở trạng thái Vắng cho bộ vẽ có định dạng đích `format`.
    pub(crate) fn new(format: TargetFormat) -> Self {
        Self {
            state: SceneState::Absent,
            format,
            size: (0, 0),
            content_samples: 1,
            last_size: None,
            resizing: false,
            enabled: false,
            scene_reads: false,
            scene_denied: false,
            since_scene_read: None,
            streak: 0,
            counters: SceneCounters::default(),
            fresh: false,
            retry_in: 0,
            budget_key: (0, 0),
            failed_key: (0, 0),
            device_lost: false,
        }
    }

    /// Khung hiện hành có pass đọc `R` không (backdrop); `false` khi `R` không cấp được cho nó ([`Self::ensure_for_scene_reads`]).
    pub(crate) fn scene_reads(&self) -> bool {
        self.scene_reads
    }

    /// Trạng thái công khai của `R`.
    pub(crate) fn state(&self) -> SceneTargetState {
        match self.state {
            SceneState::Absent => SceneTargetState::Absent,
            SceneState::Stale => SceneTargetState::Stale,
            SceneState::Valid => SceneTargetState::Valid,
        }
    }

    /// Cỡ của `R`; `None` khi Vắng.
    #[inline]
    pub(crate) fn size(&self) -> Option<(u32, u32)> {
        (self.state != SceneState::Absent).then_some(self.size)
    }

    /// Byte `R` đang giữ (0 khi Vắng).
    #[inline]
    pub(crate) fn bytes(&self) -> u64 {
        self.size().map_or(0, |size| scene_bytes(size, self.format))
    }

    /// Bộ đếm cộng dồn.
    pub(crate) fn counters(&self) -> SceneCounters {
        self.counters
    }

    /// `chuỗi_lớn` hiện tại (chỉ test).
    #[cfg(test)]
    pub(crate) fn streak(&self) -> u32 {
        self.streak
    }

    /// Device đã mất (đã nhận [`SceneEvent::DeviceLost`]).
    #[inline]
    pub(crate) fn device_lost(&self) -> bool {
        self.device_lost
    }

    /// Device mất chặn mọi lần cấp `R` (dưới đột biến `ReallocateAfterDeviceLost` thì không chặn).
    fn blocked_by_lost_device(&self) -> bool {
        #[cfg(test)]
        if mutated(Mutation::ReallocateAfterDeviceLost) {
            return false;
        }
        self.device_lost
    }

    /// `R` có được muốn ở khung đang chạy không (QĐ-9.1 "Khi nào `R` được muốn"). Device mất ⇒ không.
    fn wanted(&self) -> bool {
        !self.blocked_by_lost_device()
            && (self.enabled || self.since_scene_read.is_some_and(|n| n <= K_SCENE))
    }

    /// Sự kiện đầu lần thử không cần cỡ khung (`Retained::frame_events`): đặt cờ và bỏ `R` nếu nó không còn
    /// được muốn (cờ tắt, device mất). Không đếm khung đọc cảnh và không xét đổi cỡ: lần thử có thể trả lỗi
    /// trước khi vẽ (vd. kích thước sai), khi đó nó không phải một khung của máy.
    pub(crate) fn drop_if_unwanted(&mut self, enabled: bool, budget: &mut impl SceneBudget) {
        self.enabled = enabled;
        self.drop_unwanted(budget);
    }

    /// Bỏ `R` nếu nó không còn được muốn.
    fn drop_unwanted(&mut self, budget: &mut impl SceneBudget) {
        #[cfg(test)]
        let keep = mutated(Mutation::KeepOnDisable);
        #[cfg(not(test))]
        let keep = false;
        if !self.wanted() && !keep {
            self.drop_scene(budget);
        }
    }

    /// Bỏ `R`: về Vắng, thả texture, RỒI trả byte về sổ. Đường thả duy nhất: mọi sự kiện, đổi cỡ, tắt cờ
    /// và lỗi cấp `R` đều gọi hàm này, nên sổ không trả byte trong khi texture còn sống.
    fn drop_scene(&mut self, budget: &mut impl SceneBudget) {
        if self.state == SceneState::Absent {
            return;
        }
        let bytes = self.bytes();
        self.state = SceneState::Absent;
        #[cfg(test)]
        if mutated(Mutation::ReleaseBeforeFree) {
            budget.release(bytes);
            budget.drop_texture();
            return;
        }
        budget.drop_texture();
        #[cfg(test)]
        if mutated(Mutation::NoReleaseOnDrop) {
            return;
        }
        budget.release(bytes);
    }

    /// Một sự kiện ngoài lượt chọn đường.
    pub(crate) fn event(&mut self, event: SceneEvent, budget: &mut impl SceneBudget) {
        #[cfg(test)]
        {
            if event == SceneEvent::DeviceLost && mutated(Mutation::KeepOnDeviceLost) {
                return;
            }
            if event == SceneEvent::QuotaBelow && mutated(Mutation::KeepOnQuotaDrop) {
                return;
            }
        }
        match event {
            SceneEvent::DeviceLost => {
                // Chốt: device không hợp lệ lại, nên `R` không được cấp lại (cùng khung lẫn khung sau).
                self.device_lost = true;
                self.drop_scene(budget);
            }
            SceneEvent::FormatChanged
            | SceneEvent::QuotaBelow
            | SceneEvent::HardBudget
            | SceneEvent::LedgerChanged => self.drop_scene(budget),
            SceneEvent::SurfaceLost => {}
        }
    }

    /// Đầu khung (trước khi dựng instance): cờ, pass đọc cảnh và cỡ đích của khung. Bỏ `R` khi nó không
    /// còn được muốn hoặc khung đổi cỡ.
    pub(crate) fn begin_frame(
        &mut self,
        enabled: bool,
        scene_reads: bool,
        size: (u32, u32),
        budget: &mut impl SceneBudget,
    ) {
        self.enabled = enabled;
        self.scene_reads = scene_reads;
        self.scene_denied = false;
        self.since_scene_read = if scene_reads {
            Some(0)
        } else {
            self.since_scene_read.map(|n| n.saturating_add(1))
        };
        self.resizing = self.last_size.is_some_and(|last| last != size);
        self.last_size = Some(size);
        self.drop_unwanted(budget);
        // Đổi cỡ: texture cỡ cũ vô dụng. `R` cỡ khác cỡ khung (không thể khi mọi đổi cỡ đi qua đây) cũng bỏ.
        if self.resizing || (self.state != SceneState::Absent && self.size != size) {
            self.drop_scene(budget);
        }
    }

    /// Khung có pass đọc cảnh: có `R` TRƯỚC khi dựng khung (Q-K14), cấp ở cỡ của khung nếu Vắng, kể cả khi khung đổi cỡ
    /// (Q-K13). `wait`: chưa được thử cấp (chờ sau lần lùi trước, hoặc không đăng ký được vào sổ). `false`: khung không có
    /// `R`; mọi tấm lùi, khung không còn pass đọc cảnh và đi D `NoBudget`.
    pub(crate) fn ensure_for_scene_reads(
        &mut self,
        wait: bool,
        budget: &mut impl SceneBudget,
    ) -> bool {
        if !self.scene_reads || self.blocked_by_lost_device() {
            return false;
        }
        if self.state != SceneState::Absent {
            return true;
        }
        let granted = if wait {
            false
        } else if self.retry_in > 0 {
            self.retry_in -= 1;
            false
        } else {
            self.allocate(self.last_size.unwrap_or_default(), budget)
        };
        if !granted {
            self.scene_reads = false;
            self.scene_denied = true;
            self.counters.direct_no_budget += 1;
        }
        granted
    }

    /// Quên khung đọc cảnh gần nhất (hết [`T_SCENE`]): cờ tắt thì `R` không còn được muốn và bị bỏ.
    pub(crate) fn forget_scene_reads(&mut self, budget: &mut impl SceneBudget) {
        self.since_scene_read = None;
        self.drop_unwanted(budget);
    }

    /// Chọn đường cho khung đang chạy (QĐ-9.2). Có thể cấp `R` (qua `budget`, trạng thái thành Cũ: có
    /// texture, chưa có nội dung) rồi trả F.
    pub(crate) fn select(&mut self, input: FrameInput, budget: &mut impl SceneBudget) -> Decision {
        let b = self.scene_reads;
        // Device mất: damage rendering coi như tắt cho bộ vẽ này (không chuỗi, không cấp `R`).
        if self.blocked_by_lost_device() {
            return self.direct(DirectReason::Disabled);
        }
        if self.scene_denied {
            return self.direct(DirectReason::NoBudget);
        }
        if !self.enabled && !b {
            return self.direct(DirectReason::Disabled);
        }
        // Khung có tấm và khung ngay sau nó: đổi gì cũng là toàn khung, vì damage chưa tính vùng nền mà tấm đọc.
        let after = self.since_scene_read == Some(1);
        let damage = if (b || after) && !input.damage.empty() {
            FrameDamage::full(input.damage.total)
        } else {
            input.damage
        };
        let large = damage.large();
        #[cfg(test)]
        let never_resets = mutated(Mutation::StreakNeverResets);
        #[cfg(not(test))]
        let never_resets = false;
        self.streak = if large {
            self.streak.saturating_add(1)
        } else if never_resets {
            self.streak
        } else {
            0
        };
        #[cfg(test)]
        let backdrop_direct = mutated(Mutation::BackdropTakesDirect);
        #[cfg(not(test))]
        let backdrop_direct = false;
        if self.streak >= N_LARGE_STREAK && (!b || backdrop_direct) {
            return self.direct(DirectReason::LargeDamageStreak);
        }
        if self.state == SceneState::Absent {
            #[cfg(test)]
            let allocate_on_resize = mutated(Mutation::AllocateOnResize);
            #[cfg(not(test))]
            let allocate_on_resize = false;
            // Khung có tấm đã cấp ở cỡ mới (`ensure_for_scene_reads`, Q-K13).
            if self.resizing && !allocate_on_resize {
                return self.direct(DirectReason::Resizing);
            }
            // Vừa lỗi cấp `R`: chưa cấp lại (không thử lại mỗi khung một cấp phát có thể lại lỗi).
            if self.retry_in > 0 {
                self.retry_in -= 1;
                self.counters.direct_no_budget += 1;
                return self.direct(DirectReason::NoBudget);
            }
            let size = self.last_size.unwrap_or_default();
            if !self.allocate(size, budget) {
                self.counters.direct_no_budget += 1;
                return self.direct(DirectReason::NoBudget);
            }
            return Decision::retained(RenderPath::RetainedFull);
        }
        #[cfg(test)]
        let partial_when_stale = mutated(Mutation::PartialWhenStale);
        #[cfg(not(test))]
        let partial_when_stale = false;
        if self.state == SceneState::Stale && !partial_when_stale {
            return Decision::retained(RenderPath::RetainedFull);
        }
        #[cfg(test)]
        let reuse_across_samples = mutated(Mutation::ReuseAcrossSamples);
        #[cfg(not(test))]
        let reuse_across_samples = false;
        // Hai số mẫu cho ảnh lệch nhau tới một mã: P, C trên nội dung của số mẫu khác sẽ trộn hai ảnh (I-10).
        if self.content_samples != input.samples && !reuse_across_samples {
            return Decision::retained(RenderPath::RetainedFull);
        }
        if !self.enabled || large {
            return Decision::retained(RenderPath::RetainedFull);
        }
        if damage.empty() {
            return if input.caps.copy_only {
                Decision::retained(RenderPath::RetainedCopyOnly)
            } else {
                Decision::retained(RenderPath::RetainedFull)
            };
        }
        if input.samples > 1 || !input.caps.partial {
            return Decision::retained(RenderPath::RetainedFull);
        }
        Decision::retained(RenderPath::RetainedPartial)
    }

    /// Đường D với lý do `reason`.
    fn direct(&self, reason: DirectReason) -> Decision {
        #[cfg(test)]
        if self.state != SceneState::Absent && mutated(Mutation::CopyBeforeValid) {
            return Decision {
                copy: true,
                ..Decision::direct(reason)
            };
        }
        Decision::direct(reason)
    }

    /// Cấp `R` cỡ `size` theo thứ tự QĐ-9.1: trần cứng rồi sổ cái; từ chối ⇒ đuổi mục rảnh rồi hỏi lại
    /// một lần. `true`: đã cấp (trạng thái Cũ, byte đã đặt trước ở sổ).
    fn allocate(&mut self, size: (u32, u32), budget: &mut impl SceneBudget) -> bool {
        let bytes = scene_bytes(size, self.format);
        let mut granted = Self::try_place(bytes, budget);
        #[cfg(test)]
        let retry = !mutated(Mutation::NoRetryAfterEvict);
        #[cfg(not(test))]
        let retry = true;
        if !granted && retry {
            budget.evict_idle();
            granted = Self::try_place(bytes, budget);
        }
        if granted {
            self.state = SceneState::Stale;
            self.size = size;
            self.counters.created += 1;
            self.fresh = true;
        }
        granted
    }

    /// `ResourceBudget` hiện tại (`(max_gpu, max_cpu)`), trước mỗi khung. Khác lúc lỗi cấp `R` gần nhất ⇒
    /// hết chờ: khung kế được thử cấp lại.
    pub(crate) fn budget_key(&mut self, key: (u64, u64)) {
        self.budget_key = key;
        if self.retry_in > 0 && key != self.failed_key {
            self.retry_in = 0;
        }
    }

    /// `ResourceBudget` của khung đang chạy.
    pub(crate) fn current_budget(&self) -> (u64, u64) {
        self.budget_key
    }

    /// Cỡ của khung đang chạy; `None` trước khung đầu.
    pub(crate) fn frame_size(&self) -> Option<(u32, u32)> {
        self.last_size
    }

    /// Cuối lần thử (sau [`SceneMachine::finish`] của mọi lần vẽ trong nó), khi đã biết error scope.
    /// `R` vừa cấp trong lần thử mà scope báo lỗi ⇒ lỗi cấp `R`: thả `R`, trả sổ (Vắng), chờ
    /// [`RETRY_AFTER_FRAMES`] khung muốn cấp `R` trước khi cấp lại. `R` đã có từ trước: không đổi gì ở đây
    /// (`finish` đã làm nó Cũ).
    pub(crate) fn end_attempt(&mut self, scope_error: bool, budget: &mut impl SceneBudget) {
        let fresh = std::mem::take(&mut self.fresh);
        #[cfg(test)]
        let keep = mutated(Mutation::KeepFailedAllocation);
        #[cfg(not(test))]
        let keep = false;
        if !(fresh && scope_error && self.state != SceneState::Absent) || keep {
            return;
        }
        self.drop_scene(budget);
        #[cfg(test)]
        let wait = if mutated(Mutation::RetryAllocationAtOnce) {
            0
        } else {
            RETRY_AFTER_FRAMES
        };
        #[cfg(not(test))]
        let wait = RETRY_AFTER_FRAMES;
        self.retry_in = wait;
        self.failed_key = self.budget_key;
    }

    /// Một lần thử (1) trần cứng (2) sổ cái. Trần cứng từ chối thì không gọi sổ. Thứ tự ngược (móc test
    /// [`RESERVE_FIRST`]): sổ cấp mà trần từ chối thì trả byte NGAY.
    fn try_place(bytes: u64, budget: &mut impl SceneBudget) -> bool {
        #[cfg(test)]
        if RESERVE_FIRST.with(std::cell::Cell::get) {
            if !budget.reserve(bytes) {
                return false;
            }
            if budget.hard_fits(bytes) {
                return true;
            }
            if !mutated(Mutation::LedgerBeforeHardNoRelease) {
                budget.release(bytes);
            }
            return false;
        }
        budget.hard_fits(bytes) && budget.reserve(bytes)
    }

    /// Cuối khung: cập nhật trạng thái theo đường đã đi và kết cục. `samples`: số mẫu của pass lớp chính đã encode.
    pub(crate) fn finish(&mut self, decision: Decision, outcome: FrameOutcome, samples: u32) {
        if decision.path == RenderPath::RetainedFull {
            self.counters.seeds += 1;
        }
        if decision.copy {
            self.counters.copies += 1;
        }
        if self.state == SceneState::Absent {
            return;
        }
        if decision.path == RenderPath::Direct {
            // `R` không nhận nội dung mới.
            #[cfg(test)]
            if mutated(Mutation::NoStaleOnDirect) {
                return;
            }
            self.state = SceneState::Stale;
            return;
        }
        if decision.writes_scene() {
            self.content_samples = samples;
        }
        #[cfg(test)]
        let scope_error = outcome.scope_error && !mutated(Mutation::NoStaleOnScopeError);
        #[cfg(not(test))]
        let scope_error = outcome.scope_error;
        #[cfg(test)]
        let dropped = outcome.dropped && !mutated(Mutation::NoStaleOnDropped);
        #[cfg(not(test))]
        let dropped = outcome.dropped;
        self.state = if scope_error || dropped {
            SceneState::Stale
        } else {
            SceneState::Valid
        };
    }
}

#[cfg(test)]
thread_local! {
    /// Bỏ ngưỡng `T_partial` và chuỗi `N` (chỉ cho phép đo của E-D4: đo P và F ở mọi mức damage).
    pub(crate) static NEVER_LARGE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Đột biến để chứng minh mô hình tham chiếu bắt lỗi (`gpu/retained/tests.rs`). Một giá trị mỗi luồng.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mutation {
    None,
    /// Khung đi D không làm `R` Cũ.
    NoStaleOnDirect,
    /// Đi P/C khi `R` Cũ.
    PartialWhenStale,
    /// Bỏ `R` mà không trả byte về sổ.
    NoReleaseOnDrop,
    /// Bỏ `R`: trả byte về sổ TRƯỚC khi thả texture (đảo thứ tự; Codex ed3a-r2).
    ReleaseBeforeFree,
    /// Khung D (có `R`) vẫn chép `R` sang đích: chép khi `R` chưa hợp lệ.
    CopyBeforeValid,
    /// Lỗi scope trong khung ghi `R` không làm `R` Cũ.
    NoStaleOnScopeError,
    /// Khung ghi `R` có primitive bị bỏ không làm `R` Cũ.
    NoStaleOnDropped,
    /// Cấp `R` cả trong khung đổi cỡ.
    AllocateOnResize,
    /// Thứ tự sổ trước (móc [`RESERVE_FIRST`]): trần từ chối mà không trả byte đã đặt.
    LedgerBeforeHardNoRelease,
    /// Bị từ chối thì không đuổi và hỏi lại.
    NoRetryAfterEvict,
    /// `chuỗi_lớn` không về 0 khi damage nhỏ.
    StreakNeverResets,
    /// Dùng lại nội dung `R` vẽ ở số mẫu khác số mẫu của khung (WP-MSAA I-10).
    ReuseAcrossSamples,
    /// Mất device không bỏ `R`.
    KeepOnDeviceLost,
    /// Hạn mức tụt không bỏ `R`.
    KeepOnQuotaDrop,
    /// `R` không còn được muốn (tắt cờ) mà vẫn giữ.
    KeepOnDisable,
    /// Khung có backdrop đi D khi chuỗi damage lớn tới `N`.
    BackdropTakesDirect,
    /// Lỗi scope ở khung vừa cấp `R` vẫn giữ `R` (Cũ), như lỗi ghi vào `R` đã có.
    KeepFailedAllocation,
    /// Sau lỗi cấp `R`, khung kế cấp lại ngay (không chờ `RETRY_AFTER_FRAMES`).
    RetryAllocationAtOnce,
    /// Phép nhận chỗ (`gpu/admit.rs`): nhận bước chỉ vừa khi thả `R` mà không thả `R` trước (kiểm sau).
    AdmitAfterCreate,
    /// Phép nhận chỗ tính `R` như phần giữ cố định (bỏ `held_without_scene`): bỏ bước dù thả `R` đủ chỗ.
    AdmitCountsScene,
    /// Phép nhận chỗ bỏ bước mà không thả `R` trước (thả sau, ở kiểm cuối).
    ShedAfterDeny,
    /// Phiên nhận chỗ khi `R` vắng vẫn gọi `Accounting::admission` cho mỗi bước (mỗi glyph) thay vì phép so
    /// với chỗ đã tính: đúng kết quả, thừa việc (bộ đếm `admit::probe` phải bắt).
    AbsentUsesAdmission,
    /// Bộ vẽ bỏ cờ "`R` vắng" đầu khung: mỗi hình và mỗi primitive chữ đọc lại `R` và mở phiên đầy đủ (bộ đếm
    /// phải bắt).
    AdmitEachPrimitive,
    /// Sau mất device, bộ chọn vẫn cấp lại `R` (bỏ qua chốt "device mất"; Codex ed3a-r4 #1).
    ReallocateAfterDeviceLost,
    /// `OffscreenRenderer::render_attempt` không xử lý sự kiện đầu lần thử (`Gpu::scene_events`) trước các
    /// đường trả sớm; chỉ `draw_frame` xử lý (Codex ed3a-r4 #2).
    NoEventsBeforeEarlyReturn,
    /// `OffscreenRenderer::render_attempt` bỏ kiểm mất device (`Gpu::check_device`) đầu lần thử: `render` vẽ tiếp
    /// trên device đã mất (issue #128).
    NoDeviceCheck,
    /// `OffscreenRenderer::render_attempt` kiểm mất device SAU `Gpu::begin_attempt` (thay vì trước): ở
    /// `GpuTimings`, lần thử trên device đã mất tạo timer GPU trước khi trả `Error::DeviceLost` (fix128, Codex r1).
    DeviceCheckAfterBeginAttempt,
}

#[cfg(test)]
thread_local! {
    pub(crate) static MUTATION: std::cell::Cell<Mutation> = const { std::cell::Cell::new(Mutation::None) };
    /// Móc test (không phải đột biến): ép thứ tự "đặt trước ở sổ rồi mới kiểm trần cứng" (ADR 0017 7.5
    /// hàng E-D3 (5)); kết quả phải giống thứ tự chuẩn.
    pub(crate) static RESERVE_FIRST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn mutated(m: Mutation) -> bool {
    MUTATION.with(std::cell::Cell::get) == m
}
