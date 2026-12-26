//! Sổ của pool target (WP-RT1 3.2, bảng trạng thái 4.2): phần thuần CPU của `TargetPool`.
//!
//! Sổ giữ mô tả, trạng thái và cờ đặt trước của từng ô; đối tượng GPU (texture, view, bind group) do `TargetPool`
//! (RT1-b) giữ trong một mảng song song cùng chỉ số. Không `wgpu`, không đọc đồng hồ: thời điểm vào qua tham số
//! `now` do host truyền (C-5), kiểu `crate::time::Instant` (ADR 0018 QĐ-2), và sổ gọi nó tối đa một lần mỗi
//! `end_frame`/`fit_to_quota`, chỉ khi có ô tạm (P-11). Hạn mức đọc qua trait [`Quota`] (cài cho `EngineCache`; test
//! cài sổ giả); đặt trước và trả hạn mức chỉ đi qua sổ bóng của pool (`shadow`), chủ duy nhất của chúng.

use std::cmp::Reverse;
use std::time::Duration;

use crate::graphics::msaa::Msaa;
use crate::resource::ledger::{EngineCache, ResourceLedger};
use crate::time::Instant;

use super::shadow::PoolLedger;

/// Số `end_frame` liên tiếp tối đa một ô rảnh được giữ mà không dùng (C-4: giữ khi `idle ≤ N_IDLE`).
/// Đề xuất ADR 0015 QĐ-5, chốt bằng số đo WP-RT1.
pub(crate) const N_IDLE: u32 = 2;
/// Tuổi tối đa của một ô rảnh (tính từ lúc chuyển rảnh, `since`). Đề xuất ADR 0015 QĐ-5, chốt bằng số đo
/// WP-RT1.
pub(crate) const T_IDLE: Duration = Duration::from_secs(1);

/// Chính sách giữ ô rảnh: thả ô khi `idle > n_idle` hoặc tuổi `≥ t_idle`. Không có trường tuỳ chọn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IdlePolicy {
    pub(crate) n_idle: u32,
    pub(crate) t_idle: Duration,
}

impl IdlePolicy {
    /// Chính sách của ADR 0015 QĐ-5 (`N_IDLE = 2`, `T_IDLE = 1 s`), chính sách của `TargetPool` từ RT1-b bước b5.
    pub(crate) const ADR: Self = Self {
        n_idle: N_IDLE,
        t_idle: T_IDLE,
    };
    /// Hành vi của `ViewportPool` cũ (ô không dùng một khung bị thả; tuổi không bao giờ đạt `Duration::MAX`),
    /// dùng ở RT1-b bước b2–b4 để tách đổi cấu trúc khỏi đổi hành vi; từ b5 chỉ test dùng (đối chứng với `main`).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) const LEGACY: Self = Self {
        n_idle: 0,
        t_idle: Duration::MAX,
    };
}

/// Định dạng target. Màu theo định dạng đích của bộ vẽ (pipeline dựng theo nó), trừ target mờ của backdrop. Đích mang
/// số byte mỗi pixel THẬT của định dạng đó (WP-MSAA 7.1): đọc một lần lúc tạo bộ vẽ (`targets::output_format`), không có
/// hằng 4 B/px nào cho đích.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetFormat {
    /// Định dạng đích của bộ vẽ, `bytes_per_pixel` byte mỗi pixel của một mẫu.
    Output { bytes_per_pixel: u32 },
    /// Target mờ của backdrop (ADR 0019 mục 12): bốn kênh nửa số thực tuyến tính, 8 byte mỗi pixel, ở mọi định dạng đích.
    /// Khoá riêng, kể cả khi đích cũng 8 byte. Bộ vẽ chưa cấp (bk6).
    Rgba16Float,
    /// Depth của pass 3D (ADR 0020 QĐ-3): `f32`, 4 byte mỗi mẫu. Bộ vẽ chưa cấp (WP-3D bước 7).
    #[cfg_attr(not(test), allow(dead_code))]
    Depth32Float,
}

impl TargetFormat {
    /// Byte mỗi pixel của một mẫu.
    pub(crate) const fn bytes_per_pixel(self) -> u64 {
        match self {
            Self::Output { bytes_per_pixel } => bytes_per_pixel as u64,
            Self::Rgba16Float => 8,
            Self::Depth32Float => 4,
        }
    }
}

/// Số mẫu của attachment nhiều mẫu (WP-MSAA 3.1: chỉ 1 và 4, WebGPU Core bảo đảm 4 và resolve).
pub(crate) const MSAA_SAMPLES: u32 = Msaa::X4.samples();

/// Tập cờ usage của target (độc lập `wgpu`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TargetUsage(u8);

impl TargetUsage {
    /// Không cờ nào.
    // Người nhận: chỉ test.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) const NONE: Self = Self(0);
    /// Đích render pass (`RENDER_ATTACHMENT`).
    pub(crate) const ATTACHMENT: Self = Self(1);
    /// Lấy mẫu qua bind group (`TEXTURE_BINDING`).
    pub(crate) const SAMPLED: Self = Self(2);
    /// Nguồn chép (`COPY_SRC`).
    pub(crate) const COPY_SRC: Self = Self(4);
    /// Đích chép (`COPY_DST`).
    pub(crate) const COPY_DST: Self = Self(8);
    /// Attachment tạm không lưu nội dung (`TRANSIENT_ATTACHMENT`, WP-MSAA 3.3): chỉ ở attachment nhiều mẫu, chỉ
    /// đặt khi adapter báo nó tiết kiệm bộ nhớ thật. Byte vẫn tính đủ (ADR 0015 QĐ-10).
    pub(crate) const TRANSIENT: Self = Self(16);

    /// Hợp hai tập cờ.
    pub(crate) const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// `true` nếu có mọi cờ của `other`.
    pub(crate) const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

/// Khoá tái dùng đầy đủ của một target (ADR 0015 QĐ-7): cỡ, định dạng, số mẫu, usage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TargetDesc {
    pub(crate) size: (u32, u32),
    pub(crate) format: TargetFormat,
    pub(crate) samples: u32,
    pub(crate) usage: TargetUsage,
}

impl TargetDesc {
    /// Target của một viewport: đích render pass, lấy mẫu khi ghép vào lớp cha.
    pub(crate) const fn viewport(size: (u32, u32), format: TargetFormat) -> Self {
        Self {
            size,
            format,
            samples: 1,
            usage: TargetUsage::ATTACHMENT.union(TargetUsage::SAMPLED),
        }
    }

    /// Bản chép nền của một backdrop (`B̂`, WP-BACKDROP 3.5): nhận bản chép, rồi lệnh ghép lấy mẫu.
    // Người nhận: bb5.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) const fn backdrop_copy(size: (u32, u32), format: TargetFormat) -> Self {
        Self {
            size,
            format,
            samples: 1,
            usage: TargetUsage::SAMPLED.union(TargetUsage::COPY_DST),
        }
    }

    /// Render target bền vững `R` (mô tả của ngoại lệ E-D3a): thêm `COPY_SRC` để chép lên đích.
    pub(crate) const fn scene(size: (u32, u32), format: TargetFormat) -> Self {
        Self {
            size,
            format,
            samples: 1,
            usage: TargetUsage::ATTACHMENT
                .union(TargetUsage::SAMPLED)
                .union(TargetUsage::COPY_SRC),
        }
    }

    /// Attachment nhiều mẫu (`MsaaAttachment`, WP-MSAA 3.3) cỡ `size` của đích định dạng `format`: `MSAA_SAMPLES`
    /// mẫu, chỉ `ATTACHMENT` (không ai đọc, chép hay lấy mẫu nó: K13); mỗi pass `Clear`, `Discard`, resolve vào
    /// đích 1 mẫu cùng cỡ. Byte `w·h·bpp·4` (7.1). Cỡ phải khác 0 (I-11): `checked_bytes` trả `Some(0)` cho cỡ 0
    /// nên phép tính byte không chặn được, bản debug panic ở đây.
    pub(crate) const fn msaa(size: (u32, u32), format: TargetFormat) -> Self {
        debug_assert!(size.0 != 0 && size.1 != 0, "attachment nhiều mẫu cỡ khác 0");
        Self {
            size,
            format,
            samples: MSAA_SAMPLES,
            usage: TargetUsage::ATTACHMENT,
        }
    }

    /// Depth của một pass vẽ vào đích cỡ `size`, `samples` mẫu (ADR 0020 QĐ-3, QĐ-6): chỉ `ATTACHMENT`, vì mỗi pass xoá
    /// rồi bỏ depth, không ai lấy mẫu hay chép nó (K14). Cỡ phải khác 0, như [`TargetDesc::msaa`].
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) const fn depth(size: (u32, u32), samples: u32) -> Self {
        debug_assert!(size.0 != 0 && size.1 != 0, "depth cỡ khác 0");
        Self {
            size,
            format: TargetFormat::Depth32Float,
            samples,
            usage: TargetUsage::ATTACHMENT,
        }
    }

    /// `w·h·bpp·samples`, hoặc `None` nếu tích tràn `u64`: mô tả không biểu diễn được, `acquire` và
    /// `ensure_persistent` từ chối nó (`TooLarge`), nên không ô nào của sổ có mô tả như vậy. Cỡ 0 cho `Some(0)`.
    /// Là byte danh nghĩa của texture, không gồm phụ trội của driver (căn hàng, metadata MSAA, tiling; WP-MSAA 7.1).
    pub(crate) fn checked_bytes(&self) -> Option<u64> {
        u64::from(self.size.0)
            .checked_mul(u64::from(self.size.1))
            .and_then(|px| px.checked_mul(self.format.bytes_per_pixel()))
            .and_then(|b| b.checked_mul(u64::from(self.samples)))
    }

    /// `checked_bytes`, tràn thì `u64::MAX` (không bao giờ vừa hạn mức nào).
    pub(crate) fn bytes(&self) -> u64 {
        self.checked_bytes().unwrap_or(u64::MAX)
    }
}

/// Chủ của một target bền. WP sau thêm `Layer`, `Viewport`, `App` (C-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetOwner {
    Scene,
}

impl TargetOwner {
    /// Loại (QĐ-3) của target bền thuộc chủ này.
    pub(crate) const fn kind(self) -> TargetKind {
        match self {
            Self::Scene => TargetKind::Scene,
        }
    }
}

/// Vòng đời của một ô: tạm (qua chính sách mục rảnh) hoặc bền (chủ quyết sống chết).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetLifetime {
    Transient,
    Persistent(TargetOwner),
}

/// Loại target theo ADR 0015 QĐ-3, cho thống kê.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetKind {
    Viewport,
    Scene,
    /// Attachment nhiều mẫu (WP-MSAA 3.3, nhóm Khung của QĐ-3), mô tả `TargetPool::msaa_desc`.
    MsaaAttachment,
    /// Target tạm của một lớp (WP-LAYER 3.5, nhóm Khung của QĐ-3): cùng mô tả với target viewport
    /// (`TargetDesc::viewport`), nên ô rảnh dùng lại được giữa hai loại (sổ lọc theo mô tả, không theo loại).
    /// Bộ vẽ chưa cấp (b4).
    #[cfg_attr(not(test), allow(dead_code))]
    Layer,
    /// Target trung gian của hiệu ứng của một lớp (WP-BLUR 3.5, 3.8, nhóm Khung của QĐ-3): cùng mô tả với target lớp.
    /// Bộ vẽ chưa cấp (bl5).
    #[cfg_attr(not(test), allow(dead_code))]
    EffectTransient,
    /// Depth của một pass 3D (ADR 0020 QĐ-6, nhóm Khung của QĐ-3), mô tả `TargetDesc::depth`. Bộ vẽ chưa cấp (WP-3D
    /// bước 7).
    #[cfg_attr(not(test), allow(dead_code))]
    Depth,
}

/// Chỉ số ô; ổn định từ lúc cấp tới `end_frame` (không dồn ô giữa khung, P-8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PoolSlot(pub(crate) u32);

impl PoolSlot {
    fn index(self) -> usize {
        self.0 as usize
    }

    fn at(index: usize) -> Self {
        Self(u32::try_from(index).unwrap_or(u32::MAX))
    }
}

/// Ô bị pin trong khung (ADR 0015 QĐ-14): mọi ô cấp trong khung, và `R` khi đường của khung ghi hay đọc nó.
/// Không hàm đuổi nào thả ô có ở đây (P-9).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct FramePins {
    slots: Vec<bool>,
    scene: bool,
}

impl FramePins {
    /// Không ô nào bị pin (ngoài khung).
    pub(crate) const EMPTY: Self = Self {
        slots: Vec::new(),
        scene: false,
    };

    /// Pin ô `slot`.
    pub(crate) fn insert(&mut self, slot: PoolSlot) {
        let i = slot.index();
        if self.slots.len() <= i {
            self.slots.resize(i + 1, false);
        }
        self.slots[i] = true;
    }

    /// `true` nếu `slot` bị pin.
    pub(crate) fn contains(&self, slot: PoolSlot) -> bool {
        self.slots.get(slot.index()).copied().unwrap_or(false)
    }

    /// Pin `R` tới hết khung (C-18: đường F, P, C).
    pub(crate) fn pin_scene(&mut self) {
        self.scene = true;
    }

    /// `true` nếu `R` bị pin.
    pub(crate) fn scene(&self) -> bool {
        self.scene
    }
}

/// Hạn mức của cache giữ ô rảnh (`macon.viewport_pool`), chỉ đọc và đối chiếu: đặt trước là việc của sổ bóng, trên chính
/// [`Quota::cache`]. Cài cho `EngineCache`; test cài sổ giả.
pub(crate) trait Quota {
    /// Hạn mức hiện hành (byte).
    fn quota(&self) -> u64;
    /// Cache mà sổ bóng đặt trước vào.
    fn cache(&self) -> &EngineCache;
    /// Đối chiếu số thật (byte và số mục đang giữ) với sổ.
    fn report(&mut self, held: u64, entries: u64);
}

impl Quota for EngineCache {
    fn quota(&self) -> u64 {
        EngineCache::quota(self)
    }

    fn cache(&self) -> &EngineCache {
        self
    }

    fn report(&mut self, held: u64, entries: u64) {
        EngineCache::report(self, held, entries);
    }
}

/// Phần sổ pool mà phép kiểm kế hoạch (K11) đọc; không phụ thuộc kiểu hạn mức.
pub(crate) trait PoolState {
    /// Mô tả của ô `slot` nếu ô sống và đang `InUse`.
    fn lent(&self, slot: PoolSlot) -> Option<TargetDesc>;
    /// Mô tả của ô bền của `owner`, nếu có.
    fn persistent_desc(&self, owner: TargetOwner) -> Option<TargetDesc>;
}

/// Trạng thái một ô (bảng 4.2): S1/S2 `InUse`, S3 `Idle`, S4 `Persistent`. `since` chỉ có ở `Idle` (P-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotState {
    InUse {
        reserved: bool,
    },
    Idle {
        idle: u32,
        since: Instant,
        reserved: bool,
    },
    Persistent(TargetOwner),
}

/// Một ô sống của sổ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Slot {
    pub(crate) desc: TargetDesc,
    /// Loại của lần cấp gần nhất (thống kê).
    pub(crate) kind: TargetKind,
    /// Số thứ tự lần tạo (duy nhất trong sổ, gán ở `create`): `TargetPool` ghép đối tượng GPU với ô theo số
    /// này sau mỗi lần sổ thả hay dồn ô.
    serial: u64,
    pub(crate) state: SlotState,
}

impl Slot {
    fn new(desc: TargetDesc, kind: TargetKind, state: SlotState) -> Self {
        Self {
            desc,
            kind,
            serial: 0,
            state,
        }
    }

    /// Số thứ tự lần tạo của ô (xem trường `serial`).
    pub(crate) fn serial(&self) -> u64 {
        self.serial
    }

    /// Vòng đời của ô.
    pub(crate) fn lifetime(&self) -> TargetLifetime {
        match self.state {
            SlotState::Persistent(owner) => TargetLifetime::Persistent(owner),
            SlotState::InUse { .. } | SlotState::Idle { .. } => TargetLifetime::Transient,
        }
    }

    /// Byte của ô đang được đặt trước ở cache của pool.
    pub(super) fn reserved_bytes(&self) -> u64 {
        match self.state {
            SlotState::InUse { reserved: true } | SlotState::Idle { reserved: true, .. } => {
                self.desc.bytes()
            }
            _ => 0,
        }
    }
}

/// Byte ô tạm của sổ ở MỘT thời điểm ([`PoolBook::transient_bytes`]), cộng có kiểm tràn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TransientBytes {
    /// Mọi ô tạm (như `bytes_transient`).
    pub(crate) total: u64,
    /// Phần không bị pin (phần mà `release_idle` thả): luôn `≤ total`.
    pub(crate) idle: u64,
}

/// Kết quả cấp ô.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Acquired {
    pub(crate) slot: PoolSlot,
    /// `true` nếu phải tạo texture mới.
    pub(crate) created: bool,
}

/// Từ chối cấp ô: mô tả không biểu diễn được (`TargetDesc::checked_bytes` là `None`, tức `w·h·bpp·samples`
/// tràn `u64`). Sổ không đổi. Người gọi (RT1-b) xử như vượt ngân sách và đếm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TooLarge;

/// Kết quả `ensure_persistent` khi mô tả biểu diễn được.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ensured {
    /// Ô của chủ có đúng mô tả đã xin (dùng lại hoặc vừa tạo).
    Ready(Acquired),
    /// Mô tả đổi trong khi ô của chủ đang bị pin: ô cũ (mô tả cũ) giữ nguyên tới khi pin nhả; gọi lại sau
    /// `end_frame` để thay. Khung này dùng ô cũ hoặc đi đường không cần nó.
    Deferred {
        /// Ô cũ, vẫn là ô của chủ.
        kept: PoolSlot,
    },
}

/// Kết quả `drop_persistent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DropOutcome {
    /// Ô đã thả.
    Dropped,
    /// `R` đang bị pin: hoãn tới đầu khung kế (`scene_release_pending`, 3.8).
    Deferred,
    /// Không có ô của chủ này.
    Absent,
}

/// Kết quả `end_frame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameEnd {
    /// Nợ hạn mức của pool (bước 0, C-19): phần vượt hạn mức không trả được bằng ô rảnh, tức nằm ở ô bị pin,
    /// `max(0, byte ô InUse{reserved: true} − quota)`, đo trước khi nhả pin; đã trả ở bước 3 cùng lần gọi.
    pub(crate) debt: u64,
}

/// Nợ hạn mức của khung (3.8, QĐ-14): nợ pool (bước 0 của `end_frame`) cộng phần vượt hạn mức của
/// `macon.scene_target` khi `R` bị pin. Người gọi đọc `scene_pinned` TRƯỚC khi trao pin cho `end_frame`.
pub(crate) fn pinned_over_quota(
    pool_debt: u64,
    scene_pinned: bool,
    scene_held: u64,
    scene_quota: u64,
) -> u64 {
    let scene = if scene_pinned {
        scene_held.saturating_sub(scene_quota)
    } else {
        0
    };
    pool_debt.saturating_add(scene)
}

/// `true` nếu ô bền của `owner` đang bị pin trong khung (C-18): không thả, không thay.
fn owner_pinned(owner: TargetOwner, pins: &FramePins) -> bool {
    match owner {
        TargetOwner::Scene => pins.scene(),
    }
}

/// Tổng cộng bão hoà (byte của sổ; cùng cách với phép tính hạn mức, không tràn).
fn saturating_sum(bytes: impl Iterator<Item = u64>) -> u64 {
    bytes.fold(0, u64::saturating_add)
}

/// Tổng byte danh nghĩa của các ô trong sổ, theo vòng đời, giữ sẵn để phép nhận chỗ của mỗi hình đọc O(1). `u128`: tổng
/// chính xác, trừ được sau khi vượt `u64` (tổng đã bão hoà thì không); chỉ bão hoà lúc đọc ([`LiveBytes::read`]).
#[derive(Debug, Default)]
struct LiveBytes {
    transient: u128,
    scene: u128,
}

impl LiveBytes {
    /// Tổng mà ô có vòng đời `lifetime` góp vào.
    fn of_mut(&mut self, lifetime: TargetLifetime) -> &mut u128 {
        match lifetime {
            TargetLifetime::Transient => &mut self.transient,
            TargetLifetime::Persistent(TargetOwner::Scene) => &mut self.scene,
        }
    }

    /// Bằng `saturating_sum` của cùng các ô.
    fn read(total: u128) -> u64 {
        u64::try_from(total).unwrap_or(u64::MAX)
    }
}

/// Chỗ giữ cho depth 1 mẫu của các ô 3D đã nhận chỗ mà chưa cấp depth (`changes/WP-3D.md` mục 15). Rỗng ngoài khung.
///
/// Một ô rảnh có thể đứng thay cho phần giữ: nó đã nằm trong tổng đang giữ, và khi nó bị thả thì chỗ của nó thừa cho depth. Nhờ
/// vậy depth của khung trước không bị tính hai lần, nên trần vừa đủ không ép khung nào thả rồi tạo lại texture.
#[derive(Debug, Default)]
struct DepthHolds {
    /// Chỉ số các ô `Idle` đứng thay, mỗi ô cho một phần giữ cùng cỡ.
    backed: Vec<usize>,
    /// Byte của các phần giữ không có ô nào đứng thay: tính vào phần đang giữ của pool.
    owed: u64,
}

/// Sổ của pool target. Xem tài liệu module và bảng 4.2 của `changes/WP-RT1.md`.
pub(crate) struct PoolBook<Q> {
    /// `None` = chỗ trống. Chỉ `end_frame` dồn ô.
    slots: Vec<Option<Slot>>,
    /// Cache giữ ô rảnh; `None` khi chưa gắn (ô dùng trong khung luôn được giữ, `reserved = false`).
    memory: Option<Q>,
    /// Sổ bóng: một mục cho mỗi ô, cùng chỉ số (WP-LAYER-POOL 3.3.3).
    shadow: PoolLedger,
    policy: IdlePolicy,
    /// Texture tạo (tạm và bền): `targets_created`.
    created: u64,
    /// Texture tạo cho ô loại `Viewport`: `viewport_textures_created`.
    viewport_created: u64,
    /// Số thứ tự cho ô tạo kế tiếp (`Slot::serial`).
    next_serial: u64,
    /// Số ô nhiều mẫu đang giữ (bị pin hay rảnh). Chỉ `create` cộng và chỉ `free` trừ: mọi đường khác đặt hay bỏ ô đều đi
    /// qua hai hàm đó. 0 (luôn vậy ở `Off`) thì `release_idle_msaa` không duyệt ô nào.
    msaa_slots: usize,
    /// Số ô `Idle`, tức mọi ô mà `release_idle` thả được: `retire_where` cộng, `acquire` (dùng lại) và `free` trừ. 0 thì các
    /// lần thả không duyệt ô nào, nên khung vẫn thiếu chỗ sau khi thả hết không duyệt pool cho mỗi hình bị bỏ.
    idle_slots: usize,
    /// Tổng byte giữ sẵn. Như `msaa_slots`: chỉ `create` cộng và chỉ `free` trừ; đổi trạng thái tại chỗ (`InUse`, `Idle`)
    /// không đổi vòng đời hay mô tả của ô.
    live_bytes: LiveBytes,
    holds: DepthHolds,
    /// Số ô mà `release_idle_where` đã duyệt, cộng dồn (chỉ test).
    #[cfg(test)]
    slots_scanned: u64,
    /// Mốc sớm nhất một ô `Idle` hết tuổi (`since + t_idle`), `None` nếu không ô rảnh nào hết tuổi được (không có ô
    /// rảnh, hoặc mốc tràn `Instant`). Tính lại ở cuối `end_frame`, `fit_to_quota`, `attach`, `detach`: chỉ
    /// `end_frame` đưa ô vào `Idle`, thao tác khác chỉ bớt ô `Idle`, nên mốc lưu không bao giờ muộn hơn mốc thật (có
    /// thể sớm hơn: một điểm kiểm thừa, rồi được tính lại). Điểm kiểm sau sự kiện đọc nó, O(1) (WP-RT1 fix1 A).
    idle_deadline: Option<Instant>,
    /// Giữa `begin_frame` và `end_frame`.
    in_frame: bool,
}

impl<Q: Quota> PoolBook<Q> {
    /// Sổ rỗng, chưa gắn hạn mức.
    pub(crate) fn new(policy: IdlePolicy) -> Self {
        Self {
            slots: Vec::new(),
            memory: None,
            shadow: PoolLedger::new(),
            policy,
            created: 0,
            viewport_created: 0,
            next_serial: 0,
            msaa_slots: 0,
            idle_slots: 0,
            live_bytes: LiveBytes::default(),
            holds: DepthHolds::default(),
            #[cfg(test)]
            slots_scanned: 0,
            idle_deadline: None,
            in_frame: false,
        }
    }

    /// Bỏ cache đang gắn (ngoài khung): thả mọi ô (đặt trước thuộc cache cũ) rồi bỏ liên kết, để cache mới cùng
    /// tên đăng ký được ở cùng sổ cái trước khi [`PoolBook::attach`] (`TargetPool::attach`, như `ViewportPool`
    /// cũ: hủy đăng ký cũ TRƯỚC).
    pub(crate) fn detach(&mut self) {
        debug_assert!(
            !self.in_frame,
            "detach chỉ gọi ngoài khung (bảng 4.2, S1/S2)"
        );
        for i in 0..self.slots.len() {
            if self.slots[i].is_some() {
                self.free(i);
            }
        }
        self.memory = None;
        self.refresh_idle_deadline();
    }

    /// Gắn cache mới (ngoài khung). Ô rảnh bị thả (đặt trước thuộc sổ cũ), ô bền bị thả (chủ đã bỏ đăng ký
    /// trước, như `Gpu::attach_memory`).
    pub(crate) fn attach(&mut self, memory: Q) {
        debug_assert!(
            !self.in_frame,
            "attach chỉ gọi ngoài khung (bảng 4.2, S1/S2)"
        );
        for i in 0..self.slots.len() {
            if self.slots[i].is_some() {
                self.free(i);
            }
        }
        self.memory = Some(memory);
        self.refresh_idle_deadline();
        self.report();
    }

    /// Mở khung. `end_frame` đóng nó đúng một lần (E-1).
    pub(crate) fn begin_frame(&mut self) {
        debug_assert!(!self.in_frame, "begin_frame hai lần không có end_frame");
        self.in_frame = true;
    }

    /// Cấp ô tạm cho `desc`: ô `Idle` cùng khoá đầy đủ (`idle` nhỏ nhất, rồi chỉ số nhỏ nhất), không có thì
    /// tạo. Ô được pin trong `pins`. Không bao giờ trả ô bền (P-2). Mô tả không biểu diễn được: `TooLarge`, sổ
    /// và `pins` không đổi.
    pub(crate) fn acquire(
        &mut self,
        desc: TargetDesc,
        kind: TargetKind,
        pins: &mut FramePins,
    ) -> Result<Acquired, TooLarge> {
        debug_assert!(self.in_frame, "acquire chỉ gọi trong khung");
        if desc.checked_bytes().is_none() {
            return Err(TooLarge);
        }
        let best = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| {
                let slot = slot.as_ref()?;
                if slot.desc != desc {
                    return None;
                }
                match slot.state {
                    SlotState::Idle { idle, .. } => Some((idle, i)),
                    SlotState::InUse { .. } | SlotState::Persistent(_) => None,
                }
            })
            .min();
        if let Some((_, i)) = best
            && let Some(slot) = self.slots[i].as_mut()
        {
            let reserved = match slot.state {
                SlotState::Idle { reserved, .. } => reserved,
                _ => false,
            };
            slot.state = SlotState::InUse { reserved };
            slot.kind = kind;
            self.idle_slots -= 1;
            self.move_hold(i, desc.size);
            let slot = PoolSlot::at(i);
            pins.insert(slot);
            return Ok(Acquired {
                slot,
                created: false,
            });
        }
        if kind == TargetKind::Viewport {
            self.viewport_created += 1;
        }
        let slot = self.create(Slot::new(desc, kind, SlotState::InUse { reserved: false }));
        pins.insert(slot);
        Ok(Acquired {
            slot,
            created: true,
        })
    }

    /// Giữ chỗ cho một depth 1 mẫu cỡ `size` tới [`Self::unhold_depth`]: một ô depth rảnh cùng cỡ đứng thay nếu có, không thì
    /// cộng byte vào phần đang giữ.
    pub(crate) fn hold_depth(&mut self, size: (u32, u32)) {
        debug_assert!(self.in_frame, "hold_depth chỉ gọi trong khung");
        let free = |&(i, slot): &(usize, &Option<Slot>)| {
            slot.is_some_and(|slot| {
                slot.desc.format == TargetFormat::Depth32Float
                    && slot.desc.size == size
                    && matches!(slot.state, SlotState::Idle { .. })
            }) && !self.holds.backed.contains(&i)
        };
        let slots = self.slots.iter().enumerate().filter(free);
        let best = slots.min_by_key(|(_, slot)| slot.map(|slot| slot.desc.samples));
        match best.map(|(i, _)| i) {
            Some(i) => self.holds.backed.push(i),
            None => {
                let bytes = TargetDesc::depth(size, 1).bytes();
                self.holds.owed = self.holds.owed.saturating_add(bytes);
            }
        }
    }

    /// Trả một phần giữ của [`Self::hold_depth`] cùng cỡ. Phần có ô đứng thay đi trước, ô nhiều mẫu trước nữa: người gọi sắp
    /// lấy chính ô đó.
    pub(crate) fn unhold_depth(&mut self, size: (u32, u32)) {
        let slots = &self.slots;
        let desc = |i: usize| slots[i].map(|slot| slot.desc);
        let backed = self.holds.backed.iter().enumerate();
        let same = backed.filter(|&(_, &i)| desc(i).is_some_and(|desc| desc.size == size));
        let best = same.max_by_key(|&(_, &i)| desc(i).map(|desc| desc.samples));
        if let Some((at, _)) = best {
            self.holds.backed.swap_remove(at);
            return;
        }
        let bytes = TargetDesc::depth(size, 1).bytes();
        debug_assert!(self.holds.owed >= bytes, "trả phần giữ chưa từng giữ");
        self.holds.owed = self.holds.owed.saturating_sub(bytes);
    }

    /// Còn phần giữ nào không.
    pub(crate) fn holds_depth(&self) -> bool {
        self.holds.owed > 0 || !self.holds.backed.is_empty()
    }

    /// Ô `i` cỡ `size` vừa thôi là ô rảnh (được cấp hay bị thả): phần giữ mà nó đứng thay chuyển sang ô khác, hoặc thành byte.
    fn move_hold(&mut self, i: usize, size: (u32, u32)) {
        let Some(at) = self.holds.backed.iter().position(|&held| held == i) else {
            return;
        };
        self.holds.backed.swap_remove(at);
        self.hold_depth(size);
    }

    /// Phần byte của ô rảnh `i` đang đứng thay cho một phần giữ: thả ô thì phần này vẫn phải giữ.
    fn held_in(&self, i: usize) -> u64 {
        if self.holds.backed.contains(&i) {
            return self.slots[i].map_or(0, |slot| TargetDesc::depth(slot.desc.size, 1).bytes());
        }
        0
    }

    /// Byte giữ chỗ không nằm trong ô nào.
    fn owed(&self) -> u64 {
        self.holds.owed
    }

    /// Ô bền của `owner` cho `desc`: cùng `desc` thì dùng lại; khác (đổi cỡ) thì thả ô cũ và tạo mới, trừ khi
    /// ô cũ đang bị pin: khi đó `Deferred`, ô cũ giữ nguyên tới khi pin nhả (bảng 4.2, S4: pin giữ ô vật lý
    /// của chủ không đổi trong cả khung). Mô tả không biểu diễn được: `TooLarge`, sổ không đổi.
    pub(crate) fn ensure_persistent(
        &mut self,
        owner: TargetOwner,
        desc: TargetDesc,
        pins: &FramePins,
    ) -> Result<Ensured, TooLarge> {
        if desc.checked_bytes().is_none() {
            return Err(TooLarge);
        }
        if let Some(i) = self.find_persistent(owner) {
            if self.slots[i].is_some_and(|slot| slot.desc == desc) {
                return Ok(Ensured::Ready(Acquired {
                    slot: PoolSlot::at(i),
                    created: false,
                }));
            }
            if owner_pinned(owner, pins) {
                return Ok(Ensured::Deferred {
                    kept: PoolSlot::at(i),
                });
            }
            self.free(i);
        }
        let slot = self.create(Slot::new(desc, owner.kind(), SlotState::Persistent(owner)));
        Ok(Ensured::Ready(Acquired {
            slot,
            created: true,
        }))
    }

    /// Thả ô bền của `owner`; ô đang bị pin thì hoãn (bảng 4.2, S4).
    pub(crate) fn drop_persistent(&mut self, owner: TargetOwner, pins: &FramePins) -> DropOutcome {
        let Some(i) = self.find_persistent(owner) else {
            return DropOutcome::Absent;
        };
        if owner_pinned(owner, pins) {
            return DropOutcome::Deferred;
        }
        self.free(i);
        DropOutcome::Dropped
    }

    /// Ô bền hiện tại của `owner`.
    pub(crate) fn persistent(&self, owner: TargetOwner) -> Option<PoolSlot> {
        self.find_persistent(owner).map(PoolSlot::at)
    }

    /// Bậc 1 của thang từ chối: thả mọi ô tạm không bị pin (tức mọi ô `Idle`). Không bao giờ ô bền.
    /// Trả số byte đã thả. Không có ô rảnh nào: O(1), không duyệt ô nào.
    pub(crate) fn release_idle(&mut self, pins: &FramePins) -> u64 {
        if self.idle_slots == 0 {
            return 0;
        }
        self.release_idle_where(pins, |_| true)
    }

    /// Bậc 0 của thang từ chối (WP-MSAA 3.5): thả mọi attachment nhiều mẫu rảnh (không bị pin), trả số byte đã thả.
    /// `Off` không bao giờ có ô như vậy: O(1), không duyệt ô nào.
    pub(crate) fn release_idle_msaa(&mut self, pins: &FramePins) -> u64 {
        if self.msaa_slots == 0 {
            return 0;
        }
        self.release_idle_where(pins, |desc| desc.samples > 1)
    }

    /// Trả đặt trước của mọi attachment nhiều mẫu đang dùng trong khung; ô vẫn sống và vẫn bị pin (như ô chưa đặt trước),
    /// `end_frame` xin lại. Không có ô nhiều mẫu nào (`Off`): O(1), không duyệt ô nào.
    pub(crate) fn unreserve_msaa(&mut self) {
        if self.msaa_slots == 0 {
            return;
        }
        for (i, slot) in self.slots.iter_mut().enumerate() {
            let Some(slot) = slot else { continue };
            if slot.desc.samples > 1 && slot.state == (SlotState::InUse { reserved: true }) {
                slot.state = SlotState::InUse { reserved: false };
                self.shadow.unretain(i);
            }
        }
        self.check_ledger();
    }

    /// Submit `mark` vừa gửi: mọi ô trong `pins` (và `R` nếu bị pin) được submit đó dùng. Gọi một lần mỗi submit của
    /// khung, trước `end_frame`.
    pub(crate) fn note_submit(&mut self, mark: u64, pins: &FramePins) {
        let scene = self
            .find_persistent(TargetOwner::Scene)
            .filter(|_| pins.scene());
        self.shadow
            .note_submit(mark, |i| pins.contains(PoolSlot::at(i)) || scene == Some(i));
    }

    /// Sổ bóng của pool (byte theo loại, byte chờ GPU).
    pub(crate) fn ledger(&self) -> &ResourceLedger {
        self.shadow.ledger()
    }

    /// Sổ bóng, cho việc báo tiến độ GPU và mất device.
    pub(crate) fn ledger_mut(&mut self) -> &mut ResourceLedger {
        self.shadow.ledger_mut()
    }

    /// I-L1, I-L2 (chỉ bản debug).
    fn check_ledger(&self) {
        self.shadow
            .assert_matches(&self.slots, self.memory.as_ref().map(Quota::cache));
    }

    /// Tổng byte mà các lần `TargetPool::release_next_idle(pins)` liên tiếp sẽ thả, KHÔNG thả gì (phép kiểm chỉ đọc,
    /// WP-PATH 3.4): mọi ô tạm không bị pin. Bão hoà.
    pub(crate) fn idle_reclaimable(&self, pins: &FramePins) -> u64 {
        if self.idle_slots == 0 {
            return 0;
        }
        saturating_sum(self.slots.iter().enumerate().filter_map(|(i, slot)| {
            let slot = slot.as_ref()?;
            (slot.lifetime() == TargetLifetime::Transient && !pins.contains(PoolSlot::at(i)))
                .then(|| slot.desc.bytes().saturating_sub(self.held_in(i)))
        }))
    }

    /// Thả mọi ô tạm không bị pin mà `pick` nhận; trả đúng phần mà `bytes_transient` giảm: byte các ô đã thả, trừ phần giữ cho
    /// depth của ô 3D không còn ô nào đứng thay (`owed`).
    fn release_idle_where(&mut self, pins: &FramePins, pick: impl Fn(&TargetDesc) -> bool) -> u64 {
        let mut freed = 0_u64;
        #[cfg(test)]
        {
            self.slots_scanned += self.slots.len() as u64;
        }
        for i in 0..self.slots.len() {
            let transient = self.slots[i]
                .filter(|slot| slot.lifetime() == TargetLifetime::Transient && pick(&slot.desc));
            let bytes = transient.map_or(0, |slot| slot.desc.bytes());
            let transient = transient.is_some();
            if transient && !pins.contains(PoolSlot::at(i)) {
                let held = self.held_in(i);
                if held > 0 && held == bytes {
                    // Chính là depth đang được giữ chỗ: thả nó không thêm được byte nào.
                    continue;
                }
                // Phần giữ của ô `i` có thể chuyển sang ô rảnh khác, chưa thành byte: chỉ trừ phần `owed` tăng thật.
                let owed = self.owed();
                self.free(i);
                let kept = self.owed().saturating_sub(owed);
                freed = freed.saturating_add(bytes.saturating_sub(kept));
            }
        }
        freed
    }

    /// Cuối khung (3.2), sau submit duy nhất hoặc sau khi bỏ encoder. Nhận pin của khung; sau lần gọi không
    /// còn ô `InUse` (P-3). Đọc `now` đúng một lần khi có ô tạm, không đọc khi không có (P-11).
    pub(crate) fn end_frame(&mut self, now: impl FnOnce() -> Instant, pins: FramePins) -> FrameEnd {
        debug_assert!(self.in_frame, "end_frame không có begin_frame (E-1)");
        debug_assert!(!self.holds_depth(), "còn chỗ giữ cho depth ở cuối khung");
        self.in_frame = false;
        // Bước 0: nợ đo khi pin còn hiệu lực (ô `InUse` là ô bị pin).
        let debt = self.pinned_debt();
        drop(pins);
        // Trước mọi việc giữ hay thả ô: ô vừa tạo thành mục sống của sổ, kể cả khi khung bị bỏ.
        self.shadow.commit_created();
        if self.has_transient() {
            let t = now();
            self.age_idle(t);
            self.retire_in_use(t);
            self.trim(&FramePins::EMPTY);
        }
        debug_assert_eq!(
            self.idle_slots,
            self.slots
                .iter()
                .flatten()
                .filter(|slot| matches!(slot.state, SlotState::Idle { .. }))
                .count(),
            "bộ đếm ô rảnh lệch"
        );
        // Bước 4: chỉ ở đây (không còn ô nào được trao trong khung) mới dồn ô.
        self.slots.retain(Option::is_some);
        self.shadow.compact();
        debug_assert!(
            !self
                .slots
                .iter()
                .flatten()
                .any(|slot| matches!(slot.state, SlotState::InUse { .. })),
            "còn ô InUse sau end_frame (P-3)"
        );
        self.refresh_idle_deadline();
        self.report();
        FrameEnd { debt }
    }

    /// Điểm kiểm ngoài khung (sau sự kiện app, áp lực): có ô `Idle` thì đọc `now` một lần và thả ô có tuổi
    /// `≥ t_idle` (không đổi `idle`); rồi cắt theo hạn mức. Không bao giờ thả ô trong `pins`.
    pub(crate) fn fit_to_quota(&mut self, pins: &FramePins, now: impl FnOnce() -> Instant) {
        let has_idle = self
            .slots
            .iter()
            .flatten()
            .any(|slot| matches!(slot.state, SlotState::Idle { .. }));
        if has_idle {
            let t = now();
            for i in 0..self.slots.len() {
                let expired = match self.slots[i] {
                    Some(Slot {
                        state: SlotState::Idle { since, .. },
                        ..
                    }) => t.saturating_duration_since(since) >= self.policy.t_idle,
                    _ => false,
                };
                if expired && !pins.contains(PoolSlot::at(i)) {
                    self.free(i);
                }
            }
        }
        self.trim(pins);
        self.refresh_idle_deadline();
        self.report();
    }

    /// Mốc sớm nhất một ô rảnh có thể hết tuổi (`None`: không ô nào), O(1), không đọc đồng hồ. Không bao giờ
    /// muộn hơn mốc thật, nên `now < mốc` (hoặc `None`) bảo đảm `fit_to_quota` lúc `now` không thả ô vì tuổi.
    pub(crate) fn idle_deadline(&self) -> Option<Instant> {
        self.idle_deadline
    }

    /// `true` nếu phần giữ vượt hạn mức hiện tại (chỉ đọc).
    pub(crate) fn over_quota(&self) -> bool {
        self.memory
            .as_ref()
            .is_some_and(|memory| self.held() > memory.quota())
    }

    /// Hạn mức hiện hành của cache của pool; `None` khi chưa gắn (chỉ test).
    #[cfg(test)]
    pub(crate) fn quota(&self) -> Option<u64> {
        self.memory.as_ref().map(Quota::quota)
    }

    /// Byte đang đặt trước ở cache của pool (ô `reserved`); byte danh nghĩa, không phải bộ nhớ GPU thật (`bytes`).
    pub(crate) fn held(&self) -> u64 {
        saturating_sum(self.slots.iter().flatten().map(Slot::reserved_bytes))
    }

    /// Byte mọi ô (tạm, rảnh, bền), cộng bão hoà.
    ///
    /// Byte của sổ (hàm này, `bytes_of`, `bytes_transient`, `held`) là byte danh nghĩa (`TargetDesc::bytes`) của
    /// target mà pool đang **sở hữu**, KHÔNG phải bộ nhớ GPU thật (WP-MSAA I-5, 7.1). Sổ trừ byte ngay lúc thả ô,
    /// còn wgpu giữ texture tới khi submit cuối dùng nó xong: tài nguyên đã thả mà GPU chưa dùng xong nằm ngoài sổ,
    /// ở cửa sổ tới 3 bản (`FRAME_LATENCY` + 1 khung đang bay) khi attachment phải tạo lại mỗi khung.
    pub(crate) fn bytes(&self) -> u64 {
        saturating_sum(self.slots.iter().flatten().map(|slot| slot.desc.bytes()))
    }

    /// Byte ô bền của `owner`, cộng bão hoà; byte danh nghĩa (`bytes`). O(1): `Admit::new` đọc nó cho mỗi hình.
    pub(crate) fn bytes_of(&self, owner: TargetOwner) -> u64 {
        LiveBytes::read(match owner {
            TargetOwner::Scene => self.live_bytes.scene,
        })
    }

    /// Byte mọi ô tạm (`InUse` và `Idle`), cộng bão hoà; byte danh nghĩa (`bytes`). O(1): `Gpu::held_without_scene` đọc
    /// nó cho mỗi hình.
    pub(crate) fn bytes_transient(&self) -> u64 {
        LiveBytes::read(self.live_bytes.transient).saturating_add(self.owed())
    }

    /// Byte ô tạm và phần không bị pin của nó, từ một lần duyệt sổ, để `rảnh ≤ giữ` đúng theo cấu trúc (WP-MSAA I-11);
    /// `None`: tổng tràn `u64`.
    pub(crate) fn transient_bytes(&self, pins: &FramePins) -> Option<TransientBytes> {
        let mut out = TransientBytes {
            total: self.owed(),
            idle: 0,
        };
        for (i, slot) in self.slots.iter().enumerate() {
            let Some(slot) = slot else { continue };
            if slot.lifetime() != TargetLifetime::Transient {
                continue;
            }
            let bytes = slot.desc.checked_bytes()?;
            out.total = out.total.checked_add(bytes)?;
            if !pins.contains(PoolSlot::at(i)) {
                out.idle = out.idle.checked_add(bytes.checked_sub(self.held_in(i))?)?;
            }
        }
        Some(out)
    }

    /// Có ô rảnh đúng khoá `desc` không: `acquire(desc)` sẽ dùng lại nó thay vì tạo texture.
    pub(crate) fn has_idle(&self, desc: &TargetDesc) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|slot| slot.desc == *desc && matches!(slot.state, SlotState::Idle { .. }))
    }

    /// Số ô tạm có loại `kind` (`ResourceStats::viewport_textures` với `Viewport`).
    pub(crate) fn transient_count(&self, kind: TargetKind) -> usize {
        self.slots
            .iter()
            .flatten()
            .filter(|slot| slot.kind == kind && slot.lifetime() == TargetLifetime::Transient)
            .count()
    }

    /// Texture đã tạo (tạm và bền).
    pub(crate) fn created(&self) -> u64 {
        self.created
    }

    /// Texture đã tạo cho ô loại `Viewport`.
    pub(crate) fn viewport_created(&self) -> u64 {
        self.viewport_created
    }

    /// Ô ở chỉ số `slot` (`None` nếu trống hoặc ngoài mảng).
    pub(crate) fn slot(&self, slot: PoolSlot) -> Option<&Slot> {
        self.slots.get(slot.index()).and_then(Option::as_ref)
    }

    /// Độ dài mảng ô (kể cả chỗ trống); `TargetPool` giữ mảng đối tượng GPU cùng độ dài.
    pub(crate) fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// Số ô nhiều mẫu theo bộ đếm của sổ (chỉ test: mô hình so với số ô thật).
    #[cfg(test)]
    pub(crate) fn msaa_slots(&self) -> usize {
        self.msaa_slots
    }

    /// Số ô mà các lần thả ô rảnh đã duyệt, cộng dồn (chỉ test).
    #[cfg(test)]
    pub(crate) fn slots_scanned(&self) -> u64 {
        self.slots_scanned
    }

    fn find_persistent(&self, owner: TargetOwner) -> Option<usize> {
        self.slots
            .iter()
            .position(|slot| slot.is_some_and(|slot| slot.state == SlotState::Persistent(owner)))
    }

    /// Tính lại `idle_deadline` từ các ô `Idle` (O(số ô), chỉ ở các điểm vốn đã duyệt mọi ô).
    fn refresh_idle_deadline(&mut self) {
        self.idle_deadline = self.earliest_idle_expiry();
    }

    /// `since + t_idle` nhỏ nhất của các ô `Idle` (bỏ ô có mốc tràn `Instant`).
    fn earliest_idle_expiry(&self) -> Option<Instant> {
        let t_idle = self.policy.t_idle;
        self.slots
            .iter()
            .flatten()
            .filter_map(|slot| match slot.state {
                SlotState::Idle { since, .. } => since.checked_add(t_idle),
                _ => None,
            })
            .min()
    }

    fn has_transient(&self) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|slot| slot.lifetime() == TargetLifetime::Transient)
    }

    /// Đặt ô mới vào chỗ trống đầu tiên (chỉ số các ô khác không đổi), không có thì thêm vào cuối.
    fn create(&mut self, mut slot: Slot) -> PoolSlot {
        self.created += 1;
        slot.serial = self.next_serial;
        self.next_serial += 1;
        self.msaa_slots += usize::from(slot.desc.samples > 1);
        *self.live_bytes.of_mut(slot.lifetime()) += u128::from(slot.desc.bytes());
        let i = match self.slots.iter().position(Option::is_none) {
            Some(free) => {
                self.slots[free] = Some(slot);
                free
            }
            None => {
                self.slots.push(Some(slot));
                self.slots.len() - 1
            }
        };
        self.shadow.create(i, slot.kind, slot.desc.bytes());
        self.check_ledger();
        PoolSlot::at(i)
    }

    /// Thả ô `i`; sổ bóng trả hạn mức nếu đã đặt trước và giữ byte tới khi GPU xong. Nơi duy nhất bỏ một ô khỏi sổ.
    fn free(&mut self, i: usize) {
        if let Some(slot) = self.slots[i].take() {
            // I-L4: ô `InUse` trong khung là ô bị pin.
            debug_assert!(
                !(self.in_frame && matches!(slot.state, SlotState::InUse { .. })),
                "thả ô đang bị pin (I-L4)"
            );
            self.move_hold(i, slot.desc.size);
            self.msaa_slots -= usize::from(slot.desc.samples > 1);
            self.idle_slots -= usize::from(matches!(slot.state, SlotState::Idle { .. }));
            *self.live_bytes.of_mut(slot.lifetime()) -= u128::from(slot.desc.bytes());
            self.shadow.release(i);
            self.check_ledger();
        }
    }

    /// Bước 0 (C-19): phần vượt hạn mức còn lại khi đã cắt mọi ô rảnh, tức nằm ở ô bị pin:
    /// `max(0, byte ô InUse{reserved: true} − quota)`.
    fn pinned_debt(&self) -> u64 {
        let Some(quota) = self.memory.as_ref().map(Quota::quota) else {
            return 0;
        };
        let pinned = saturating_sum(
            self.slots
                .iter()
                .flatten()
                .filter(|slot| slot.state == SlotState::InUse { reserved: true })
                .map(|slot| slot.desc.bytes()),
        );
        pinned.saturating_sub(quota)
    }

    /// Bước 1: ô đã `Idle` từ trước lần gọi này: `idle += 1`; thả khi `idle > n_idle` hoặc tuổi `≥ t_idle`.
    /// `since` không đổi.
    fn age_idle(&mut self, t: Instant) {
        for i in 0..self.slots.len() {
            let Some(slot) = self.slots[i].as_mut() else {
                continue;
            };
            let SlotState::Idle {
                idle,
                since,
                reserved,
            } = slot.state
            else {
                continue;
            };
            let idle = idle.saturating_add(1);
            let age = t.saturating_duration_since(since);
            if idle > self.policy.n_idle || age >= self.policy.t_idle {
                self.free(i);
            } else {
                slot.state = SlotState::Idle {
                    idle,
                    since,
                    reserved,
                };
            }
        }
    }

    /// Bước 2: ô `InUse` chuyển `Idle { idle: 0, since: t }`. Chưa đặt trước thì `try_reserve` (bị từ chối
    /// thì thả); không gắn cache thì giữ, `reserved = false`. Attachment nhiều mẫu trả đặt trước cũ và xin lại SAU mọi ô 1
    /// mẫu: to nhất và không giữ nội dung, nên thiếu hạn mức thì nó nhường (WP-MSAA 3.7).
    fn retire_in_use(&mut self, t: Instant) {
        self.unreserve_msaa();
        self.retire_where(t, |desc| desc.samples == 1);
        if self.msaa_slots > 0 {
            self.retire_where(t, |desc| desc.samples > 1);
        }
    }

    /// Bước 2 cho các ô mà `pick` nhận.
    fn retire_where(&mut self, t: Instant, pick: impl Fn(&TargetDesc) -> bool) {
        for i in 0..self.slots.len() {
            let Some(slot) = self.slots[i].filter(|slot| pick(&slot.desc)) else {
                continue;
            };
            let SlotState::InUse { reserved } = slot.state else {
                continue;
            };
            let kept = match (&self.memory, reserved) {
                (_, true) => Some(true),
                (Some(memory), false) => self.shadow.retain(i, memory.cache()).then_some(true),
                (None, false) => Some(false),
            };
            match kept {
                Some(reserved) => {
                    self.idle_slots += 1;
                    self.slots[i] = Some(Slot {
                        state: SlotState::Idle {
                            idle: 0,
                            since: t,
                            reserved,
                        },
                        ..slot
                    });
                }
                // Chưa đặt trước: không có gì để trả.
                None => self.free(i),
            }
        }
    }

    /// Bước 3: thả ô `Idle` đã đặt trước, không bị pin, tới khi `held ≤ quota`: ô nhiều mẫu (attachment
    /// `MsaaAttachment`, to nhất và không giữ nội dung; WP-MSAA 3.7) trước mọi ô khác, rồi theo thứ tự `idle`
    /// lớn, `since` cũ, chỉ số lớn. Không gắn cache thì không làm gì.
    fn trim(&mut self, pins: &FramePins) {
        let Some(quota) = self.memory.as_ref().map(Quota::quota) else {
            return;
        };
        // Tính lại sau mỗi lần thả: `held` cộng bão hoà, trừ dần từ một tổng đã bão hoà thì sai.
        while self.held() > quota {
            let victim = self
                .slots
                .iter()
                .enumerate()
                .filter_map(|(i, slot)| match slot {
                    Some(Slot {
                        desc,
                        state:
                            SlotState::Idle {
                                idle,
                                since,
                                reserved: true,
                            },
                        ..
                    }) if !pins.contains(PoolSlot::at(i)) => {
                        Some((desc.samples > 1, *idle, Reverse(*since), i))
                    }
                    _ => None,
                })
                .max();
            let Some((_, _, _, i)) = victim else {
                break;
            };
            self.free(i);
        }
    }

    /// Đối chiếu số thật với cache.
    fn report(&mut self) {
        // Trước khi báo: `report` ghi đè phần giữ của `MemoryLedger`, che lệch nếu có.
        self.check_ledger();
        let held = self.held();
        let entries = self
            .slots
            .iter()
            .flatten()
            .filter(|slot| slot.reserved_bytes() > 0)
            .count() as u64;
        if let Some(memory) = self.memory.as_mut() {
            memory.report(held, entries);
        }
    }
}

impl<Q: Quota> PoolState for PoolBook<Q> {
    fn lent(&self, slot: PoolSlot) -> Option<TargetDesc> {
        self.slot(slot)
            .filter(|slot| matches!(slot.state, SlotState::InUse { .. }))
            .map(|slot| slot.desc)
    }

    fn persistent_desc(&self, owner: TargetOwner) -> Option<TargetDesc> {
        self.find_persistent(owner)
            .and_then(|i| self.slots[i].map(|slot| slot.desc))
    }
}
