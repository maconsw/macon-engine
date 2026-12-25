//! Sổ byte duy nhất của một bộ vẽ (ADR 0015 QĐ-4): tầng 1 và tầng 3, một đường cấp, chỗ tạm RAII,
//! một vòng đời giải phóng.
//!
//! Dữ liệu thuần (không gọi wgpu), test được không cần GPU. Sổ giữ byte GPU theo **loại** tài
//! nguyên ([`ResourceKind`], ADR 0015 QĐ-3) và theo ba trạng thái: `held` (mục sống), `reserved`
//! (đã cấp chỗ, chưa xác nhận) và `pending_release` (đã rời trạng thái sống, chưa trả). Định nghĩa
//! duy nhất: `used = held + reserved + pending_release`.
//!
//! Một đường cấp: [`ResourceLedger::try_reserve`] → [`ResourceGrant`]. Thứ tự kiểm:
//! 1. trần cứng của bộ vẽ (`ResourceBudget::max_gpu_bytes`; bộ đệm CPU tạm so `max_cpu_bytes`);
//! 2. hạn mức mềm `GpuLayer` của `MemoryLedger`, chỉ cho nhóm Giữ lại ([`Retention::Retained`])
//!    (tầng 3 của ADR).
//!
//! Tầng 2 của ADR (trần device, `DeviceLedger`) **không** có ở đây: nó thuộc G2.5 sau khi M-4 của
//! ADR 0014 được duyệt.
//!
//! Cấp là tất cả hoặc không có gì cho phần đặt trước của chính yêu cầu: tầng 3 từ chối thì tầng 1
//! được hoàn trả trong cùng lời gọi. Việc **đuổi** đã làm hợp lệ trong lúc đi thang từ chối không
//! được hoàn tác (L2d). [`ResourceGrant`] (chưa có đối tượng GPU) bị thả thì hoàn trả mọi tầng (L2b),
//! kể cả khi unwind vì panic; [`HeldGrant`] (đối tượng đã tồn tại) không bao giờ hoàn trả.
//!
//! # Thang từ chối (trần cứng thiếu chỗ)
//! 1. đuổi mục rảnh của pool (`ViewportTarget`, `EffectTransient`, `MsaaAttachment` ở nhóm Giữ lại);
//! 2. đuổi `LayerCache` theo LRU;
//! 3. thả `SceneTarget` (`R`);
//! 4. một lần bảo trì giải phóng chờ ([`ResourceLedger::maintain`]);
//! 5. hạ chất lượng: việc của người gọi (chỉ nó dựng được yêu cầu nhỏ hơn), sổ trả [`Refusal`];
//! 6. từ chối.
//!
//! Sổ chỉ đuổi **vừa đủ** phần thiếu (sau khi trừ byte chờ sẽ về mà không cần đuổi thêm), chỉ đuổi
//! mục mà GPU đã xong, và không đuổi gì nếu mọi ứng viên cộng lại vẫn không đủ. Mọi đường đuổi nhận
//! một bộ lọc [`Evictable`] (chỗ gắn `FramePins` của ADR 0015 QĐ-14, WP-RT1): mục bị lọc không bao
//! giờ là ứng viên.
//!
//! # Không gọi mã của người gọi khi giữ khoá (Codex wp-t1-r4 #2)
//! Bộ lọc là mã của người gọi: nó có thể thả, commit hay giải phóng một grant của chính sổ này, mà
//! các thao tác đó khoá sổ. Mọi đường đuổi ([`ResourceLedger::try_reserve`],
//! [`ResourceLedger::trim_cache`]) chạy ba bước: (1) dưới khoá, chụp id các mục **có thể** bị đuổi
//! (không gọi bộ lọc); (2) thả khoá, hỏi bộ lọc từng id; (3) khoá lại và tính **lại từ đầu** trên
//! trạng thái hiện tại, chỉ mang qua tập id được phép. Id có thế hệ: mục đổi trong bước (2) mang id
//! khác nên không bao giờ bị đuổi bằng câu trả lời cũ; mục mới commit trong bước (2) không có trong
//! tập nên không bị đuổi ở lời gọi này (sai về phía an toàn). Theo kiểu: các hàm của `State` (chạy
//! dưới khoá) chỉ nhận tập `Allowed` (dữ liệu thuần), không bao giờ nhận `&dyn Evictable`.
//!
//! # `held` của một cache: một định nghĩa (Codex wp-t1-r5 #1)
//! `held` của cache = Σ tầng 3 của mục sống của cache + Σ tầng 3 của grant mở của cache (L2c của ADR
//! 0015 QĐ-4: `MemoryLedger` tính byte ngay khi `Granted`, trước `commit`). Giá trị đó tính ở đúng một
//! hàm, `State::held_cache_bytes`; [`ResourceLedger::trim_cache`] và [`ResourceLedger::held_cache`]
//! chỉ đọc qua nó. Cắt đuổi mục sống không bị lọc tới khi `held ≤` hạn mức; phần còn vượt (mục bị
//! lọc, grant mở: không đuổi được) là nợ [`TrimOutcome::pinned_over_quota`] (QĐ-14).
//!
//! Mục sống đổi nhóm được mà không rời Live: [`ResourceLedger::retain`] (Khung → Giữ lại, cộng tầng 3,
//! không đuổi) và [`ResourceLedger::unretain`] (Giữ lại → Khung, trả tầng 3). "Mục sống của cache" ở
//! đẳng thức trên là mục **đang** Giữ lại trong cache đó; tầng 1 không đổi ở cả hai.
//!
//! # Dành trước mọi thứ không đảo ngược (Codex wp-t1-r3 #1)
//! [`ResourceLedger::try_reserve`] dành **cùng lúc** byte (tầng 1, tầng 3, CPU tạm) và ô của mục
//! trong bảng của sổ. Đó là bước cuối có thể thất bại trước khi đối tượng GPU được tạo. Sau khi đối
//! tượng tồn tại, [`HeldGrant::commit`] và [`HeldGrant::begin_release`] **không thể lỗi** (kiểu trả
//! về không có `Err`).
//!
//! # Quy tắc kiểu: byte rời sổ ở đâu (Codex wp-t1-r4 #1)
//! Byte của một grant chỉ rời sổ qua **đúng hai** đường:
//! 1. **Hoàn trả trước đối tượng**: [`ResourceGrant::abort_before_object`] (hoặc `Drop` của
//!    [`ResourceGrant`], cho unwind). [`ResourceGrant`] là token "chưa từng có đối tượng GPU": người
//!    gọi gọi [`ResourceGrant::object_created`] **ngay** khi đối tượng tồn tại (vd. ngay khi closure
//!    tạo trả về đối tượng), hàm tiêu thụ token và trả [`HeldGrant`]. Không có đường từ
//!    [`HeldGrant`] quay lại [`ResourceGrant`].
//! 2. **Vòng đời giải phóng có xác nhận của chủ**: [`HeldGrant`] không có `Drop`, không có hoàn trả;
//!    nó chỉ [`commit`](HeldGrant::commit) (byte sang `held`) hoặc
//!    [`begin_release`](HeldGrant::begin_release) (byte sang Releasing). Từ đó byte chỉ rời `used` ở
//!    `State::maintain`, sau khi chủ nộp phiếu (đã thả đối tượng) và GPU đã xong.
//!
//! Kết quả GPU của lần tạo (thành công, OOM, validation, mất device) **không** đổi điều đó: đối tượng
//! tồn tại từ lúc closure tạo trả về nó, mất device không chứng minh GPU chưa cấp bộ nhớ, và chủ vẫn
//! giữ đối tượng tới khi huỷ. Chủ commit (hoặc giải phóng) [`HeldGrant`] với mọi kết quả; bỏ một
//! [`HeldGrant`] mà không gọi gì thì byte nằm lại trong `reserved` (đếm thừa, không bao giờ thiếu).
//!
//! # Vòng đời giải phóng
//! Mọi đường giải phóng (huỷ, đuổi, huỷ texture còn chờ kết quả tạo, mất device) đi qua cùng một
//! bảng trạng thái:
//!
//! | Trạng thái | Byte ở | Rời trạng thái bằng |
//! |---|---|---|
//! | Live | `held` | huỷ ([`ResourceLedger::begin_release`]) hoặc đuổi ⇒ Releasing, trả [`ReleaseTicket`] |
//! | [`HeldGrant`] (đối tượng đã tạo, chưa commit) | `reserved` | [`HeldGrant::commit`] ⇒ Live; [`HeldGrant::begin_release`] ⇒ Releasing, trả [`ReleaseTicket`] |
//! | Releasing | `pending_release` | [`ResourceLedger::confirm_released`] với phiếu, khi chủ thả đối tượng GPU ⇒ AwaitingGpu |
//! | AwaitingGpu | `pending_release` | `State::maintain` khi GPU đã xong submit cuối của mục, hoặc device của mục đã mất ⇒ Freed |
//! | Freed | không còn | — |
//!
//! Quy tắc theo kiểu: Releasing chỉ được dựng trong `State::enter_releasing`; Releasing và
//! AwaitingGpu là hai kiểu riêng trong hai danh sách riêng. Một khoản chờ luôn chờ chủ cho tới khi
//! chủ nộp phiếu; không có trạng thái "không cần chủ". Giá trị AwaitingGpu chỉ được dựng trong
//! `confirm_released`, hàm tiêu thụ [`ReleaseTicket`] (không `Clone`, không `Copy`), nên mỗi khoản
//! được xác nhận đúng một lần. Phiếu mang id của sổ (ngữ cảnh của bảng, duy nhất mỗi sổ trong tiến
//! trình); phiếu nộp nhầm sổ bị kiểm **trước** khi tiêu thụ và được trả lại trong [`Rejected`].
//! `State::maintain` là hàm duy nhất đưa byte của đối tượng đã tạo ra khỏi `used`, và nó chỉ duyệt
//! danh sách AwaitingGpu.
//!
//! Bất biến: `used` không bao giờ nhỏ hơn tổng byte của các đối tượng GPU mà chủ còn giữ, sau mọi
//! thao tác. Hệ quả: lời gọi đã phải đuổi để có chỗ luôn bị từ chối; chủ lấy danh sách bằng
//! [`ResourceLedger::take_evictions`], thả đối tượng, nộp phiếu, rồi thử lại. Lời thử lại trước khi
//! nộp phiếu bị từ chối mà không đuổi thêm.
//!
//! # Tiến độ GPU theo `(thế hệ device, submit)` (Codex wp-t1-r3 #2)
//! Mỗi mục ghi thế hệ device lúc cấp ([`ResourceLedger::epoch`]) và submit cuối của thế hệ đó. Báo
//! hoàn tất ([`ResourceLedger::note_completed`], [`ResourceLedger::complete_up_to`]) mang thế hệ của
//! submit; báo của thế hệ khác thế hệ hiện tại (callback muộn của device cũ) bị **bỏ**. Chỉ số submit
//! của device mới có thể bắt đầu lại từ đầu.
//!
//! **Mất device** ([`ResourceLedger::device_lost`]) không giải phóng gì mà chủ còn giữ. Nó tăng thế
//! hệ, đặt tiến độ của thế hệ mới về "chưa xong submit nào", bỏ điều kiện chờ GPU của mọi mục thuộc
//! device cũ (GPU không còn chạm chúng), rồi bảo trì trả các khoản AwaitingGpu. Mục sống vẫn sống;
//! khoản Releasing vẫn chờ chủ nộp phiếu.
//!
//! **Thả [`ResourceGrant`]** là hoàn trả L2b, không phải giải phóng, và chỉ có nghĩa khi đối tượng
//! chưa từng tồn tại (lỗi trước hoặc trong closure tạo, panic khi unwind). Đối tượng đã tồn tại thì
//! người gọi đã đổi token sang [`HeldGrant`].

use std::collections::HashSet;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::error::Error;
use crate::memory::{CacheLink, Reservation};

use super::ResourceBudget;
use super::table::{RawHandle, ResourceTable, SlotReservation};

/// Id duy nhất của một sổ trong tiến trình: ngữ cảnh của bảng mục, nên mọi [`ResourceId`] và
/// [`ReleaseTicket`] mang sổ đã cấp nó.
fn next_ledger_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Danh tính của một sổ trong tiến trình (cũng là ngữ cảnh của bảng mục, nên mọi [`ResourceId`] và
/// [`ReleaseTicket`] mang nó). Chủ gắn với một sổ (vd. kho texture, Codex wp-t1-r6 #2, #3) giữ giá
/// trị này và so với sổ được truyền vào **trước** mọi thay đổi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct LedgerId(u64);

/// Số loại tài nguyên.
pub(crate) const KIND_COUNT: usize = 9;

/// Loại tài nguyên GPU của bộ vẽ (ADR 0015 QĐ-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ResourceKind {
    /// Texture của ứng dụng (ADR 0013): vòng đời tường minh, chỉ chịu trần cứng.
    AppTexture,
    /// Đích cảnh bền `R` (ADR 0017 QĐ-9).
    SceneTarget,
    /// Lớp giữ lại của bộ ghép lớp, kết quả hiệu ứng cache.
    LayerCache,
    /// Nội dung viewport.
    ViewportTarget,
    /// Texture tạm của hiệu ứng (ping-pong blur, bản chép backdrop...).
    EffectTransient,
    /// Attachment nhiều mẫu.
    MsaaAttachment,
    /// Buffer đọc về của offscreen.
    Readback,
    /// Atlas glyph, atlas màu.
    Atlas,
    /// Lưới 3D của ứng dụng (ADR 0020 QĐ-6): như `AppTexture`.
    AppMesh,
}

/// Bước của thang từ chối, hoặc đường đuổi khác, đã đuổi một mục.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum EvictionStep {
    /// Bước 1: mục rảnh của pool.
    PoolIdle,
    /// Bước 2: `LayerCache` theo LRU.
    LayerCache,
    /// Bước 3: `R`.
    Scene,
    /// Tầng 3 bị `Denied`: LRU của chính cache đó (ADR 0017 QĐ-12.3 bước 2).
    SoftQuota,
    /// Cắt theo hạn mức hiện hành ([`ResourceLedger::trim_cache`]).
    Trim,
}

impl ResourceKind {
    /// Mọi loại, theo thứ tự cố định (chỉ số của [`ResourceKind::index`]).
    pub(crate) const ALL: [Self; KIND_COUNT] = [
        Self::AppTexture,
        Self::SceneTarget,
        Self::LayerCache,
        Self::ViewportTarget,
        Self::EffectTransient,
        Self::MsaaAttachment,
        Self::Readback,
        Self::Atlas,
        Self::AppMesh,
    ];

    /// Chỉ số cố định của loại trong mảng theo loại.
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::AppTexture => 0,
            Self::SceneTarget => 1,
            Self::LayerCache => 2,
            Self::ViewportTarget => 3,
            Self::EffectTransient => 4,
            Self::MsaaAttachment => 5,
            Self::Readback => 6,
            Self::Atlas => 7,
            Self::AppMesh => 8,
        }
    }

    /// Bước 1–3 của thang từ chối mà một mục Giữ lại loại này thuộc về; `None` nếu thang không
    /// bao giờ đuổi loại này.
    pub(crate) const fn ladder_step(self) -> Option<EvictionStep> {
        match self {
            Self::ViewportTarget | Self::EffectTransient | Self::MsaaAttachment => {
                Some(EvictionStep::PoolIdle)
            }
            Self::LayerCache => Some(EvictionStep::LayerCache),
            Self::SceneTarget => Some(EvictionStep::Scene),
            Self::AppTexture | Self::Readback | Self::Atlas | Self::AppMesh => None,
        }
    }
}

/// Một cache của engine trong `MemoryLedger` (tiền tố `macon.`), dùng chung giữa chủ cache, sổ và
/// các grant đang mở (để hoàn trả tầng 3).
#[derive(Clone)]
pub(crate) struct EngineCache(Arc<CacheLink>);

impl EngineCache {
    /// Bọc liên kết cache đã đăng ký.
    pub(crate) fn new(link: CacheLink) -> Self {
        Self(Arc::new(link))
    }

    /// Hai giá trị có trỏ cùng một cache không.
    pub(crate) fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Hạn mức hiện tại của cache trong `MemoryLedger`.
    pub(crate) fn quota(&self) -> u64 {
        self.0.quota()
    }

    /// Đối chiếu số thật của chủ cache (byte và số mục đang giữ) với `MemoryLedger`.
    pub(crate) fn report(&self, held: u64, entries: u64) {
        self.0.report(held, entries);
    }

    /// Liên kết với `MemoryLedger` (chỉ test).
    #[cfg(test)]
    pub(crate) fn link(&self) -> &CacheLink {
        &self.0
    }

    /// Byte đang giữ theo `MemoryLedger` (chỉ test).
    #[cfg(test)]
    pub(crate) fn held(&self) -> u64 {
        self.0.held()
    }
}

impl fmt::Debug for EngineCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("EngineCache")
            .field(&Arc::as_ptr(&self.0))
            .finish()
    }
}

/// Nhóm vòng đời quyết định ngân sách (ADR 0015 QĐ-3).
#[derive(Debug, Clone)]
pub(crate) enum Retention {
    /// Phục vụ khung hiện tại: chỉ trần cứng, không bao giờ bị đuổi.
    Frame,
    /// Vòng đời tường minh do chủ quản lý (`AppTexture`, `Atlas`): chỉ trần cứng, không vào
    /// `MemoryLedger`, không bao giờ bị đuổi.
    Explicit,
    /// Giữ lại qua khung trong một cache của engine: trần cứng **và** hạn mức mềm `GpuLayer`; bị
    /// đuổi trước mọi thứ khác.
    Retained(EngineCache),
}

impl Retention {
    fn cache(&self) -> Option<&EngineCache> {
        match self {
            Self::Retained(cache) => Some(cache),
            Self::Frame | Self::Explicit => None,
        }
    }
}

/// Định danh một tài nguyên đã xác nhận trong sổ (sinh ở [`HeldGrant::commit`]): tay cầm có
/// thế hệ trong bảng của sổ. Ô được tái dùng với thế hệ mới, nên id không bao giờ trùng một id cũ
/// của cùng sổ, kể cả sau khi mục đã giải phóng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ResourceId(RawHandle);

impl ResourceId {
    /// Id không thuộc sổ nào (id sổ bắt đầu từ 1): mọi thao tác với nó là `InvalidHandle`. Chỉ làm
    /// chỗ giữ tạm trong lúc chủ đổi trạng thái của chính mục mình (vd. lấy [`HeldGrant`] ra để
    /// commit), bị ghi đè ngay sau đó.
    pub(crate) const fn placeholder() -> Self {
        Self(RawHandle {
            context: 0,
            index: 0,
            generation: 0,
        })
    }
}

/// Bộ lọc của mọi đường đuổi: chỉ mục `can_evict == true` được chọn. Chỗ gắn `FramePins` (ADR 0015
/// QĐ-14) mà không đổi chữ ký các hàm đuổi.
pub(crate) trait Evictable {
    /// `true` nếu `id` được phép bị đuổi lúc này (không bị pin).
    fn can_evict(&self, id: ResourceId) -> bool;
}

/// Không có pin: mọi mục đều đuổi được (đường cắt ngoài khung, khi `FramePins` rỗng).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct NoPins;

impl Evictable for NoPins {
    fn can_evict(&self, _id: ResourceId) -> bool {
        true
    }
}

impl<F: Fn(ResourceId) -> bool> Evictable for F {
    fn can_evict(&self, id: ResourceId) -> bool {
        self(id)
    }
}

/// Câu trả lời của bộ lọc [`Evictable`] cho một tập id, chụp **ngoài** khoá của sổ (xem mục "Không
/// gọi mã của người gọi khi giữ khoá" của module). Dữ liệu thuần: các hàm của `State` chỉ nhận kiểu
/// này, nên không thể gọi mã của người gọi khi giữ khoá.
struct Allowed(HashSet<ResourceId>);

impl Allowed {
    /// Hỏi `pins` từng id trong `ids`. **Gọi khi không giữ khoá của sổ.**
    fn ask(ids: Vec<ResourceId>, pins: &dyn Evictable) -> Self {
        Self(ids.into_iter().filter(|&id| pins.can_evict(id)).collect())
    }

    fn contains(&self, id: ResourceId) -> bool {
        self.0.contains(&id)
    }
}

/// Lý do từ chối một yêu cầu (không đổi gì trong sổ ngoài các biến động hợp lệ L2d).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Trần cứng của bộ vẽ (GPU, hoặc CPU tạm), kể cả khi tổng tràn số.
    RendererBudget,
    /// Hạn mức mềm `GpuLayer` vẫn `Denied` sau khi đuổi LRU của cache (tầng 3).
    SoftQuota,
    /// Bảng của sổ hết ô: không dành được ô cho mục (kiểm trước mọi việc đuổi).
    TableFull,
}

impl Refusal {
    /// Lỗi công khai tương ứng (`Error::Budget`), cho đường trả lỗi tới ứng dụng.
    pub(crate) fn to_error(self, kind: ResourceKind, gpu: u64) -> Error {
        let what = match self {
            Self::RendererBudget => "the renderer budget",
            Self::SoftQuota => "the GPU layer cache quota",
            Self::TableFull => "the resource table",
        };
        Error::Budget(format!("{kind:?} of {gpu} bytes does not fit {what}"))
    }
}

/// Giá trị bị từ chối, trả lại nguyên vẹn cùng lỗi để người gọi thử lại đúng chỗ (vd. phiếu nộp
/// nhầm sổ: phiếu không bị tiêu thụ, byte vẫn xác nhận được ở sổ đúng).
#[derive(Debug)]
pub(crate) struct Rejected<T> {
    pub(crate) error: Error,
    pub(crate) value: T,
}

/// Yêu cầu cấp chỗ.
#[derive(Debug, Clone)]
pub(crate) struct ReserveRequest {
    pub(crate) kind: ResourceKind,
    pub(crate) retention: Retention,
    /// Byte GPU của tài nguyên.
    pub(crate) gpu: u64,
    /// Byte CPU tạm sống trong lúc tạo (vd. bộ đệm nhân alpha, ADR 0013 QĐ-3).
    pub(crate) cpu_scratch: u64,
}

impl ReserveRequest {
    /// Yêu cầu `gpu` byte GPU, không có CPU tạm.
    pub(crate) fn new(kind: ResourceKind, retention: Retention, gpu: u64) -> Self {
        Self {
            kind,
            retention,
            gpu,
            cpu_scratch: 0,
        }
    }

    /// Thêm `bytes` byte CPU tạm.
    #[must_use]
    pub(crate) fn with_cpu_scratch(mut self, bytes: u64) -> Self {
        self.cpu_scratch = bytes;
        self
    }
}

/// Phiếu của một mục ở trạng thái Releasing: chủ giữ phiếu tới khi đã thả đối tượng GPU, rồi nộp nó
/// cho [`ResourceLedger::confirm_released`]. Không `Clone`, không `Copy`: mỗi khoản có đúng một
/// phiếu, và nộp thành công tiêu thụ nó. Phiếu mang sổ đã cấp nó (trong id); nộp nhầm sổ thì phiếu
/// được trả lại. Phiếu bị bỏ mà không nộp thì byte nằm lại trong `used` (sai về phía an toàn: đếm
/// thừa, không bao giờ đếm thiếu).
#[must_use = "the bytes stay in `used` until the owner drops the GPU object and confirms the ticket"]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ReleaseTicket {
    id: ResourceId,
}

impl ReleaseTicket {
    /// Id của mục đang giải phóng.
    pub(crate) fn id(&self) -> ResourceId {
        self.id
    }

    /// Id của sổ đã cấp phiếu.
    fn ledger(&self) -> u64 {
        self.id.0.context
    }
}

/// Một mục đã bị đuổi. Chủ tài nguyên (pool, cache lớp) lấy bằng
/// [`ResourceLedger::take_evictions`], thả đối tượng GPU tương ứng rồi nộp `ticket` cho
/// [`ResourceLedger::confirm_released`]. Byte của mục vẫn trong `used` tới lúc đó.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Eviction {
    pub(crate) ticket: ReleaseTicket,
    pub(crate) kind: ResourceKind,
    pub(crate) bytes: u64,
    pub(crate) step: EvictionStep,
}

impl Eviction {
    /// Id của mục bị đuổi.
    pub(crate) fn id(&self) -> ResourceId {
        self.ticket.id
    }
}

/// Kết quả của [`ResourceLedger::trim_cache`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TrimOutcome {
    /// Byte GPU đã đuổi (sang `pending_release`).
    pub(crate) evicted: u64,
    /// Nợ vượt hạn mức sau khi cắt (`pinned_over_quota_bytes` của ADR 0015 QĐ-14): phần `held` của
    /// cache (L2c) còn trên hạn mức vì nằm ở mục bị bộ lọc giữ (pin) hoặc ở grant đang mở. 0 khi
    /// cache đã về hạn mức. Đếm vào `FrameStats` là việc của WP-RT1.
    pub(crate) pinned_over_quota: u64,
}

/// Ảnh chụp số liệu của sổ (để đối chiếu trong test và báo cáo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LedgerSnapshot {
    pub(crate) budget: ResourceBudget,
    pub(crate) held: [u64; KIND_COUNT],
    pub(crate) held_total: u64,
    pub(crate) reserved: u64,
    pub(crate) cpu_reserved: u64,
    /// Byte Releasing + AwaitingGpu.
    pub(crate) pending_release: u64,
    /// Phần của `pending_release` còn chờ chủ nộp phiếu (Releasing).
    pub(crate) releasing: u64,
    pub(crate) used: u64,
    pub(crate) live: usize,
    pub(crate) open_grants: usize,
    pub(crate) evictions: u64,
    /// Thế hệ device hiện tại.
    pub(crate) epoch: u64,
    /// Submit cuối đã hoàn tất **của thế hệ hiện tại** (0 sau mỗi lần mất device).
    pub(crate) completed: u64,
}

struct LiveEntry {
    kind: ResourceKind,
    retention: Retention,
    gpu: u64,
    tier3: u64,
    /// Nhịp LRU của lần dùng cuối (đồng hồ logic của sổ, không phải thời gian).
    last_used: u64,
    /// Chỉ số submit cuối có thể tham chiếu mục (0: chưa submit nào).
    last_submit: u64,
    /// Thế hệ device lúc cấp chỗ cho mục.
    epoch: u64,
}

/// Trạng thái Releasing: mục đã rời Live, chủ còn giữ đối tượng GPU. Chỉ
/// `State::confirm_released` đưa nó ra khỏi trạng thái này.
struct Releasing {
    id: ResourceId,
    gpu: u64,
    last_submit: u64,
    epoch: u64,
}

/// Trạng thái AwaitingGpu: chủ đã thả đối tượng; byte về khi GPU xong. Chỉ được dựng trong
/// `State::confirm_released`.
struct AwaitingGpu {
    gpu: u64,
    last_submit: u64,
    epoch: u64,
}

/// Tiến độ GPU đã biết: thế hệ device hiện tại và submit cuối đã hoàn tất **của thế hệ đó**.
#[derive(Clone, Copy)]
struct GpuProgress {
    epoch: u64,
    completed: u64,
}

impl GpuProgress {
    /// GPU không còn chạm mục có submit cuối `last_submit` của thế hệ device `epoch`: device đó đã
    /// mất, hoặc submit đã xong.
    fn done(self, epoch: u64, last_submit: u64) -> bool {
        epoch != self.epoch || last_submit <= self.completed
    }
}

struct State {
    budget: ResourceBudget,
    next_budget: Option<ResourceBudget>,
    held: [u64; KIND_COUNT],
    held_total: u64,
    reserved: u64,
    cpu_reserved: u64,
    releasing: Vec<Releasing>,
    awaiting_gpu: Vec<AwaitingGpu>,
    /// Σ byte của `releasing` và `awaiting_gpu`.
    pending_bytes: u64,
    /// Mục sống; ngữ cảnh của bảng là id duy nhất của sổ.
    entries: ResourceTable<LiveEntry>,
    clock: u64,
    /// Tiến độ GPU: thế hệ device (tăng khi mất device; mục của thế hệ cũ không còn chờ GPU) và
    /// submit cuối đã xong của thế hệ đó.
    progress: GpuProgress,
    open_grants: usize,
    /// Σ tầng 3 của grant mở, theo cache (mỗi cache tối đa một phần tử, không có phần tử 0 byte để
    /// không giữ liên kết cache sống thay chủ). Chỉ `held_cache_bytes` đọc.
    open_soft: Vec<(EngineCache, u64)>,
    evictions: u64,
    evicted: Vec<Eviction>,
}

/// Phần đã dành của một yêu cầu thành công: tầng 3, thế hệ device lúc cấp, ô của mục.
struct Parts {
    tier3: u64,
    epoch: u64,
    slot: SlotReservation<LiveEntry>,
}

impl State {
    fn used(&self) -> u64 {
        self.held_total
            .saturating_add(self.reserved)
            .saturating_add(self.pending_bytes)
    }

    fn progress(&self) -> GpuProgress {
        self.progress
    }

    /// Ghi GPU đã xong tới submit `submit` của thế hệ `epoch`. Báo của thế hệ khác (callback muộn
    /// của device cũ) bị bỏ: chỉ số submit của device mới có thể trùng chỉ số của device cũ.
    fn note_completed(&mut self, epoch: u64, submit: u64) {
        if epoch == self.progress.epoch {
            self.progress.completed = self.progress.completed.max(submit);
        }
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// `held` của `cache` theo **định nghĩa duy nhất** L2c (ADR 0015 QĐ-4): Σ tầng 3 của mục sống
    /// của cache + Σ tầng 3 của grant mở của cache (`MemoryLedger` tính byte ngay khi `Granted`,
    /// trước `commit`). Mọi phép so `held` của một cache với hạn mức trong sổ đi qua hàm này; tầng 3
    /// của [`ResourceLedger::try_reserve`] so ở `MemoryLedger::try_reserve`, nơi `held` bằng đúng
    /// giá trị này (đẳng thức kiểm sau mọi bước của hai mô hình tham chiếu).
    fn held_cache_bytes(&self, cache: &EngineCache) -> u64 {
        let live = self
            .entries
            .iter()
            .filter(|(_, e)| e.retention.cache().is_some_and(|c| c.same(cache)))
            .fold(0u64, |sum, (_, e)| sum.saturating_add(e.tier3));
        let open = self
            .open_soft
            .iter()
            .find(|(c, _)| c.same(cache))
            .map_or(0, |&(_, bytes)| bytes);
        live.saturating_add(open)
    }

    /// Một grant vừa mở với `bytes` byte tầng 3 ở `retention`.
    fn open_soft_add(&mut self, retention: &Retention, bytes: u64) {
        let Some(cache) = retention.cache().filter(|_| bytes > 0) else {
            return;
        };
        match self.open_soft.iter_mut().find(|(c, _)| c.same(cache)) {
            Some((_, held)) => *held += bytes,
            None => self.open_soft.push((cache.clone(), bytes)),
        }
    }

    /// Một grant rời trạng thái mở (hoàn trả, commit, giải phóng) với `bytes` byte tầng 3.
    fn open_soft_sub(&mut self, retention: &Retention, bytes: u64) {
        let Some(cache) = retention.cache().filter(|_| bytes > 0) else {
            return;
        };
        if let Some(at) = self.open_soft.iter().position(|(c, _)| c.same(cache)) {
            self.open_soft[at].1 -= bytes;
            if self.open_soft[at].1 == 0 {
                self.open_soft.swap_remove(at);
            }
        }
    }

    fn fits_renderer(&self, gpu: u64) -> bool {
        self.used()
            .checked_add(gpu)
            .is_some_and(|total| total <= self.budget.max_gpu_bytes)
    }

    /// Byte chờ sẽ về mà không cần đuổi thêm: khoản mà GPU đã xong, kể cả khoản còn chờ chủ nộp
    /// phiếu. Tính cả phần sau để lời thử lại trước khi chủ nộp phiếu không đuổi thêm mục nào.
    fn freeable(&self) -> u64 {
        let progress = self.progress();
        let releasing = self
            .releasing
            .iter()
            .filter(|r| progress.done(r.epoch, r.last_submit))
            .map(|r| r.gpu);
        let awaiting = self
            .awaiting_gpu
            .iter()
            .filter(|a| progress.done(a.epoch, a.last_submit))
            .map(|a| a.gpu);
        releasing.chain(awaiting).fold(0, u64::saturating_add)
    }

    /// Phần còn thiếu ở trần cứng cho `gpu` byte sau khi mọi khoản chờ sẽ về đã về.
    fn shortfall_after_maintenance(&self, gpu: u64) -> u128 {
        (u128::from(self.used().saturating_sub(self.freeable())) + u128::from(gpu))
            .saturating_sub(u128::from(self.budget.max_gpu_bytes))
    }

    /// Ứng viên của bước 1–3, theo thứ tự bước rồi LRU: mục Giữ lại, không bị lọc, GPU đã xong.
    fn ladder_candidates(&self, allowed: &Allowed) -> Vec<(ResourceId, EvictionStep, u64)> {
        let progress = self.progress();
        let mut candidates: Vec<_> = self
            .entries
            .iter()
            .filter_map(|(handle, entry)| {
                let step = entry.kind.ladder_step()?;
                let id = ResourceId(handle);
                (entry.retention.cache().is_some()
                    && progress.done(entry.epoch, entry.last_submit)
                    && allowed.contains(id))
                .then_some((step, entry.last_used, id, entry.gpu))
            })
            .collect();
        candidates.sort_unstable_by_key(|&(step, last_used, _, _)| (step, last_used));
        candidates
            .into_iter()
            .map(|(step, _, id, gpu)| (id, step, gpu))
            .collect()
    }

    /// Mục sống của `cache` không bị lọc, theo LRU.
    fn cache_candidates(&self, cache: &EngineCache, allowed: &Allowed) -> Vec<(ResourceId, u64)> {
        let mut candidates: Vec<_> = self
            .entries
            .iter()
            .filter_map(|(handle, entry)| {
                let id = ResourceId(handle);
                (entry.retention.cache().is_some_and(|c| c.same(cache)) && allowed.contains(id))
                    .then_some((entry.last_used, id, entry.gpu))
            })
            .collect();
        candidates.sort_unstable_by_key(|&(last_used, _, _)| last_used);
        candidates
            .into_iter()
            .map(|(_, id, gpu)| (id, gpu))
            .collect()
    }

    /// Id các mục mà `request` **có thể** đuổi (bước 1 của mục "Không gọi mã của người gọi khi giữ
    /// khoá"): mục Giữ lại của thang nếu trần cứng đang thiếu (`fits_renderer`, cùng phép so của
    /// `reserve_bytes`), và mục của cache của `request` nếu tầng 3 đang thiếu (`EngineCache` hỏi
    /// `MemoryLedger` bằng **cùng** phép tính của `try_reserve`: hạn mức của cache trên `held` L2c,
    /// tức `held_cache_bytes`, và trần của loại). Rỗng khi yêu cầu chắc chắn bị từ chối trước mọi
    /// việc đuổi (CPU tạm, bảng đầy) hoặc không cần đuổi; khi đó bộ lọc không được gọi (Codex
    /// wp-t1-r6 #4). Không gọi bộ lọc.
    ///
    /// Đo ở bước (1); trạng thái có thể đổi ở bước (2) (bộ lọc tái nhập, cache khác). Nếu ở bước
    /// (3) cần đuổi mà bước (1) không thấy, tập được phép rỗng nên không đuổi gì và yêu cầu bị từ
    /// chối: sai về phía an toàn, như mục mới commit trong bước (2).
    fn evictable_ids(&self, request: &ReserveRequest) -> Vec<ResourceId> {
        let cpu_refused = self
            .cpu_reserved
            .checked_add(request.cpu_scratch)
            .is_none_or(|total| total > self.budget.max_cpu_bytes);
        if cpu_refused || self.entries.is_full() {
            return Vec::new();
        }
        let ladder = !self.fits_renderer(request.gpu);
        let soft = request
            .retention
            .cache()
            .filter(|cache| request.gpu > 0 && !cache.0.would_grant(request.gpu));
        if !ladder && soft.is_none() {
            return Vec::new();
        }
        self.entries
            .iter()
            .filter(|(_, entry)| {
                entry.retention.cache().is_some_and(|c| {
                    (ladder && entry.kind.ladder_step().is_some())
                        || soft.is_some_and(|own| own.same(c))
                })
            })
            .map(|(handle, _)| ResourceId(handle))
            .collect()
    }

    /// Id các mục sống của `cache` (bước 1 của [`ResourceLedger::trim_cache`]). Không gọi bộ lọc.
    fn cache_ids(&self, cache: &EngineCache) -> Vec<ResourceId> {
        self.entries
            .iter()
            .filter(|(_, entry)| entry.retention.cache().is_some_and(|c| c.same(cache)))
            .map(|(handle, _)| ResourceId(handle))
            .collect()
    }

    /// Hàm **duy nhất** dựng trạng thái Releasing (huỷ, đuổi, [`HeldGrant::begin_release`]): byte của
    /// `entry` vào `pending_release`, hạn mức mềm trả ngay (QĐ-5), trả phiếu cho chủ cùng loại và
    /// byte của mục. Không thể lỗi: người gọi đã gỡ byte của mục khỏi `held` hoặc `reserved`.
    fn enter_releasing(
        &mut self,
        id: ResourceId,
        entry: LiveEntry,
        last_submit: u64,
    ) -> (ReleaseTicket, ResourceKind, u64) {
        self.releasing.push(Releasing {
            id,
            gpu: entry.gpu,
            last_submit: entry.last_submit.max(last_submit),
            epoch: entry.epoch,
        });
        self.pending_bytes += entry.gpu;
        if let Some(cache) = entry.retention.cache()
            && entry.tier3 > 0
        {
            cache.0.release(entry.tier3);
        }
        (ReleaseTicket { id }, entry.kind, entry.gpu)
    }

    /// Live → Releasing (huỷ, đuổi): gỡ mục khỏi bảng và `held`, rồi `enter_releasing`. Lỗi duy
    /// nhất là `id` không sống ở sổ này (`InvalidHandle`), khi đó không đổi gì.
    fn release_entry(
        &mut self,
        id: ResourceId,
        last_submit: u64,
    ) -> Result<(ReleaseTicket, ResourceKind, u64), Error> {
        let entry = self.entries.remove(id.0)?.value;
        self.held[entry.kind.index()] -= entry.gpu;
        self.held_total -= entry.gpu;
        Ok(self.enter_releasing(id, entry, last_submit))
    }

    fn evict(&mut self, id: ResourceId, step: EvictionStep) -> u64 {
        match self.release_entry(id, 0) {
            Ok((ticket, kind, bytes)) => {
                self.evictions += 1;
                self.evicted.push(Eviction {
                    ticket,
                    kind,
                    bytes,
                    step,
                });
                bytes
            }
            Err(_) => 0,
        }
    }

    /// Bước 1–4 của thang từ chối cho `gpu` byte. Byte của mục vừa đuổi chờ chủ nộp phiếu nên bước 4
    /// chỉ trả các khoản đã được xác nhận từ trước.
    fn make_room(&mut self, gpu: u64, allowed: &Allowed) {
        let mut need = self.shortfall_after_maintenance(gpu);
        if need > 0 {
            let candidates = self.ladder_candidates(allowed);
            let potential: u128 = candidates.iter().map(|&(_, _, b)| u128::from(b)).sum();
            if potential >= need {
                for (id, step, _) in candidates {
                    if need == 0 {
                        break;
                    }
                    need = need.saturating_sub(u128::from(self.evict(id, step)));
                }
            }
        }
        self.maintain();
    }

    /// Tầng 3: hạn mức mềm của `cache`; `Denied` thì đuổi LRU của chính cache rồi hỏi lại một lần.
    fn reserve_soft(&mut self, cache: &EngineCache, gpu: u64, allowed: &Allowed) -> bool {
        let Reservation::Denied { shortfall } = cache.0.try_reserve(gpu) else {
            return true;
        };
        let candidates = self.cache_candidates(cache, allowed);
        let potential: u128 = candidates.iter().map(|&(_, b)| u128::from(b)).sum();
        if potential < u128::from(shortfall) {
            return false;
        }
        let mut freed = 0u64;
        for (id, _) in candidates {
            if freed >= shortfall {
                break;
            }
            freed = freed.saturating_add(self.evict(id, EvictionStep::SoftQuota));
        }
        cache.0.try_reserve(gpu).is_granted()
    }

    /// Dành chỗ cho `request`: ô của mục trong bảng, rồi byte. Mọi bước có thể thất bại của việc tạo
    /// một mục nằm ở đây, trước khi đối tượng GPU tồn tại; thất bại thì ô được trả trong cùng lời gọi.
    fn reserve(&mut self, request: &ReserveRequest, allowed: &Allowed) -> Result<Parts, Refusal> {
        // CPU tạm: đuổi tài nguyên GPU không trả được CPU, nên từ chối ngay, không đuổi.
        let cpu_total = self
            .cpu_reserved
            .checked_add(request.cpu_scratch)
            .filter(|total| *total <= self.budget.max_cpu_bytes)
            .ok_or(Refusal::RendererBudget)?;
        // Ô của mục: trước mọi việc đuổi, để bảng đầy không làm mất cache vô ích.
        let slot = self
            .entries
            .reserve_slot()
            .map_err(|_| Refusal::TableFull)?;
        match self.reserve_bytes(request, cpu_total, allowed) {
            Ok(tier3) => {
                self.open_grants += 1;
                self.open_soft_add(&request.retention, tier3);
                Ok(Parts {
                    tier3,
                    epoch: self.progress.epoch,
                    slot,
                })
            }
            Err(refusal) => {
                self.entries.cancel_reservation(slot);
                Err(refusal)
            }
        }
    }

    /// Byte của `request` ở tầng 1 (GPU, CPU tạm `cpu_total`) và tầng 3. Trả phần tầng 3.
    fn reserve_bytes(
        &mut self,
        request: &ReserveRequest,
        cpu_total: u64,
        allowed: &Allowed,
    ) -> Result<u64, Refusal> {
        let gpu = request.gpu;
        if !self.fits_renderer(gpu) {
            self.make_room(gpu, allowed);
        }
        if !self.fits_renderer(gpu) {
            return Err(Refusal::RendererBudget);
        }
        // Tầng 1.
        self.reserved += gpu;
        self.cpu_reserved = cpu_total;
        // Tầng 3.
        let tier3 = match request.retention.cache() {
            Some(cache) if gpu > 0 => {
                if !self.reserve_soft(cache, gpu, allowed) {
                    self.reserved -= gpu;
                    self.cpu_reserved -= request.cpu_scratch;
                    return Err(Refusal::SoftQuota);
                }
                gpu
            }
            _ => 0,
        };
        Ok(tier3)
    }

    /// Hoàn trả grant mà đối tượng GPU **chưa từng tồn tại** (L2b): mọi tầng và ô đã dành. Đường
    /// duy nhất byte rời sổ không qua xác nhận của chủ; chỉ [`ResourceGrant`] (token "chưa có đối
    /// tượng") gọi, từ `abort_before_object` hoặc `Drop`.
    fn refund(&mut self, grant: Grant) {
        self.entries.cancel_reservation(grant.slot);
        self.reserved -= grant.gpu;
        self.cpu_reserved -= grant.cpu;
        if let Some(cache) = grant.retention.cache()
            && grant.tier3 > 0
        {
            cache.0.release(grant.tier3);
        }
        self.open_soft_sub(&grant.retention, grant.tier3);
        self.open_grants -= 1;
    }

    /// Gỡ grant khỏi phần đặt trước (tầng 1, CPU tạm, số grant mở); tầng 3 trong `MemoryLedger` giữ
    /// nguyên vì nó đi theo mục (chỉ chuyển từ "grant mở" sang mục trả về, L2c). Dùng khi đối tượng
    /// đã tồn tại (commit, release).
    fn settle(&mut self, grant: &Grant) -> LiveEntry {
        self.reserved -= grant.gpu;
        self.cpu_reserved -= grant.cpu;
        self.open_grants -= 1;
        self.open_soft_sub(&grant.retention, grant.tier3);
        LiveEntry {
            kind: grant.kind,
            retention: grant.retention.clone(),
            gpu: grant.gpu,
            tier3: grant.tier3,
            last_used: self.tick(),
            last_submit: 0,
            epoch: grant.epoch,
        }
    }

    /// Đối tượng đã tồn tại: `reserved → held` trong ô đã dành. **Không thể lỗi.**
    fn commit(&mut self, grant: Grant) -> ResourceId {
        let entry = self.settle(&grant);
        self.held[entry.kind.index()] += entry.gpu;
        self.held_total += entry.gpu;
        ResourceId(self.entries.insert_reserved(grant.slot, entry))
    }

    /// Đối tượng đã tồn tại mà chưa có kết quả GPU, chủ bỏ nó: `reserved → pending_release` ở
    /// Releasing, qua cùng `enter_releasing`. Ô đã dành làm id của khoản chờ rồi được thu hồi ngay
    /// (mục không bao giờ sống). **Không thể lỗi.**
    fn release_grant(&mut self, grant: Grant, last_submit: u64) -> ReleaseTicket {
        let entry = self.settle(&grant);
        let id = ResourceId(self.entries.retire_reserved(grant.slot));
        self.enter_releasing(id, entry, last_submit).0
    }

    /// Phiếu `ticket` có thuộc sổ này và đang chờ xác nhận không (không tiêu thụ).
    fn find_releasing(&self, ticket: &ReleaseTicket) -> Result<usize, Error> {
        if ticket.ledger() != self.entries.context() {
            return Err(Error::InvalidHandle(
                "release ticket belongs to another ledger".into(),
            ));
        }
        self.releasing
            .iter()
            .position(|r| r.id == ticket.id)
            .ok_or_else(|| Error::InvalidHandle("release ticket is not pending here".into()))
    }

    /// Releasing → AwaitingGpu: chủ đã thả đối tượng GPU của phiếu `ticket`. Nơi duy nhất dựng
    /// `AwaitingGpu`. Phiếu được kiểm **trước** khi tiêu thụ; sai thì trả lại cùng lỗi, không đổi gì.
    fn confirm_released(&mut self, ticket: ReleaseTicket) -> Result<(), Rejected<ReleaseTicket>> {
        let at = match self.find_releasing(&ticket) {
            Ok(at) => at,
            Err(error) => {
                return Err(Rejected {
                    error,
                    value: ticket,
                });
            }
        };
        drop(ticket);
        let Releasing {
            gpu,
            last_submit,
            epoch,
            ..
        } = self.releasing.swap_remove(at);
        self.awaiting_gpu.push(AwaitingGpu {
            gpu,
            last_submit,
            epoch,
        });
        Ok(())
    }

    /// Hàm **duy nhất** trả byte của đối tượng đã tạo ra khỏi `used`: AwaitingGpu → Freed khi GPU đã
    /// xong. Không duyệt Releasing.
    fn maintain(&mut self) -> u64 {
        let progress = self.progress();
        let mut freed = 0u64;
        self.awaiting_gpu.retain(|a| {
            let done = progress.done(a.epoch, a.last_submit);
            if done {
                freed += a.gpu;
            }
            !done
        });
        self.pending_bytes -= freed;
        freed
    }
}

/// Sổ byte của một bộ vẽ. Lời gọi tuần tự (`&mut self`); [`ResourceGrant`] giữ tham chiếu chung để
/// tự hoàn trả khi bị thả.
pub(crate) struct ResourceLedger {
    shared: Arc<Mutex<State>>,
    /// Bằng ngữ cảnh của bảng mục; không đổi suốt đời sổ.
    id: LedgerId,
}

impl fmt::Debug for ResourceLedger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ResourceLedger")
            .field(&self.snapshot())
            .finish()
    }
}

fn lock(shared: &Mutex<State>) -> MutexGuard<'_, State> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ResourceLedger {
    /// Sổ rỗng với ngân sách `budget`. Sổ có id riêng (duy nhất trong tiến trình), ghi trong mọi
    /// [`ResourceId`] và [`ReleaseTicket`] nó cấp.
    pub(crate) fn new(budget: ResourceBudget) -> Self {
        let id = next_ledger_id();
        Self {
            id: LedgerId(id),
            shared: Arc::new(Mutex::new(State {
                budget,
                next_budget: None,
                held: [0; KIND_COUNT],
                held_total: 0,
                reserved: 0,
                cpu_reserved: 0,
                releasing: Vec::new(),
                awaiting_gpu: Vec::new(),
                pending_bytes: 0,
                entries: ResourceTable::new(id),
                clock: 0,
                progress: GpuProgress {
                    epoch: 0,
                    completed: 0,
                },
                open_grants: 0,
                open_soft: Vec::new(),
                evictions: 0,
                evicted: Vec::new(),
            })),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.shared)
    }

    /// Danh tính của sổ (duy nhất trong tiến trình).
    pub(crate) fn id(&self) -> LedgerId {
        self.id
    }

    /// Ngân sách đang hiệu lực.
    pub(crate) fn budget(&self) -> ResourceBudget {
        self.state().budget
    }

    /// Đặt ngân sách cho lần [`apply_budget`](Self::apply_budget) kế tiếp (lệnh hoãn, ADR 0014
    /// M-8): mọi kiểm trước đó vẫn dùng ngân sách cũ.
    pub(crate) fn set_budget(&mut self, budget: ResourceBudget) {
        self.state().next_budget = Some(budget);
    }

    /// Áp ngân sách đã hoãn (đầu sự kiện hoặc đầu khung). Trần giảm có thể làm `used > max`; không
    /// thu hồi gì, chỉ từ chối cấp mới (L1).
    pub(crate) fn apply_budget(&mut self) {
        let mut s = self.state();
        if let Some(budget) = s.next_budget.take() {
            s.budget = budget;
        }
    }

    /// Cấp chỗ cho `request` (tất cả hoặc không). `pins` lọc mọi đường đuổi trong lời gọi; nó được
    /// gọi khi sổ **không** giữ khoá, nên được phép thả hay commit grant của chính sổ này (sổ tính lại
    /// sau đó). Từ chối sau khi đã đuổi (`take_evictions` không rỗng): chủ thả đối tượng, nộp phiếu
    /// cho [`confirm_released`](Self::confirm_released), rồi thử lại.
    pub(crate) fn try_reserve(
        &mut self,
        request: ReserveRequest,
        pins: &dyn Evictable,
    ) -> Result<ResourceGrant, Refusal> {
        // (1) Dưới khoá: id có thể bị đuổi. (2) Ngoài khoá: hỏi bộ lọc. (3) Dưới khoá: tính lại.
        let ids = self.state().evictable_ids(&request);
        let allowed = Allowed::ask(ids, pins);
        let parts = self.state().reserve(&request, &allowed)?;
        Ok(ResourceGrant {
            grant: Some(Grant {
                shared: Arc::clone(&self.shared),
                kind: request.kind,
                retention: request.retention,
                gpu: request.gpu,
                cpu: request.cpu_scratch,
                tier3: parts.tier3,
                epoch: parts.epoch,
                slot: parts.slot,
            }),
        })
    }

    /// Thế hệ device hiện tại: tăng ở mỗi [`device_lost`](Self::device_lost). Báo hoàn tất mang thế
    /// hệ của submit đã xong.
    pub(crate) fn epoch(&self) -> u64 {
        self.state().progress.epoch
    }

    /// Ghi `id` vừa được dùng (LRU) bởi submit `submit`.
    pub(crate) fn touch(&mut self, id: ResourceId, submit: u64) -> Result<(), Error> {
        let mut guard = self.state();
        let s = &mut *guard;
        let entry = s.entries.get_mut(id.0)?;
        s.clock += 1;
        entry.last_used = s.clock;
        entry.last_submit = entry.last_submit.max(submit);
        Ok(())
    }

    /// Khung → Giữ lại: mục sống `id` của nhóm [`Retention::Frame`] vào `cache`, tầng 3 cộng byte của
    /// mục. Hỏi `MemoryLedger` đúng một lần và **không** đuổi mục nào để lấy chỗ (khác
    /// [`try_reserve`](Self::try_reserve)). `false` thì không gì đổi và mục ở nguyên nhóm cũ: hạn mức
    /// mềm từ chối, mục không ở nhóm Khung, hoặc `id` không sống. Tầng 1, nhịp LRU và submit cuối
    /// không đổi ở mọi kết quả.
    pub(crate) fn retain(&mut self, id: ResourceId, cache: &EngineCache) -> bool {
        let mut s = self.state();
        let Ok(entry) = s.entries.get_mut(id.0) else {
            return false;
        };
        if !matches!(entry.retention, Retention::Frame) {
            return false;
        }
        if entry.gpu > 0 && !cache.0.try_reserve(entry.gpu).is_granted() {
            return false;
        }
        entry.tier3 = entry.gpu;
        entry.retention = Retention::Retained(cache.clone());
        true
    }

    /// Giữ lại → Khung: trả tầng 3 của mục sống `id` cho cache của nó; từ đó mục không bị đuổi. Tầng
    /// 1, nhịp LRU và submit cuối không đổi. `false` (không gì đổi) nếu mục không ở nhóm Giữ lại
    /// hoặc `id` không sống.
    pub(crate) fn unretain(&mut self, id: ResourceId) -> bool {
        let mut s = self.state();
        let Ok(entry) = s.entries.get_mut(id.0) else {
            return false;
        };
        let Retention::Retained(cache) = &entry.retention else {
            return false;
        };
        if entry.tier3 > 0 {
            cache.0.release(entry.tier3);
        }
        entry.tier3 = 0;
        entry.retention = Retention::Frame;
        true
    }

    /// Huỷ `id` (Live → Releasing): byte sang `pending_release`, hạn mức mềm trả ngay. Trả phiếu:
    /// chủ thả đối tượng GPU rồi nộp phiếu; byte rời `used` ở lần bảo trì sau đó, khi GPU đã xong
    /// submit `last_submit` (hoặc device của mục đã mất). Gọi lần hai là `Err(InvalidHandle)`. Mất
    /// device không làm mục rời Live, nên huỷ sau mất device vẫn `Ok` (ADR 0015 QĐ-5, K7 của ADR 0013).
    pub(crate) fn begin_release(
        &mut self,
        id: ResourceId,
        last_submit: u64,
    ) -> Result<ReleaseTicket, Error> {
        self.state()
            .release_entry(id, last_submit)
            .map(|(ticket, ..)| ticket)
    }

    /// Chủ nộp phiếu khi thả đối tượng GPU (Releasing → AwaitingGpu). Byte rời `used` ở lần bảo trì
    /// kế tiếp sau khi GPU xong submit cuối của mục (hoặc device của mục đã mất), **không** sớm hơn.
    /// Phiếu được kiểm trước khi tiêu thụ: phiếu của sổ khác (hoặc không còn chờ ở sổ này) là
    /// `Err` với `InvalidHandle` **và chính phiếu đó**, sổ không đổi; nộp lại ở sổ đúng vẫn được.
    pub(crate) fn confirm_released(
        &mut self,
        ticket: ReleaseTicket,
    ) -> Result<(), Rejected<ReleaseTicket>> {
        self.state().confirm_released(ticket)
    }

    /// `ticket` có nộp được ở sổ này không (thuộc sổ này và đang chờ xác nhận). Không tiêu thụ phiếu.
    pub(crate) fn accepts(&self, ticket: &ReleaseTicket) -> bool {
        self.state().find_releasing(ticket).is_ok()
    }

    /// Ghi nhận GPU đã xong tới submit `submit` của thế hệ device `epoch` (callback hoàn tất); chưa
    /// trả byte nào. Báo của thế hệ khác thế hệ hiện tại (callback muộn của device cũ) bị bỏ.
    pub(crate) fn note_completed(&mut self, epoch: u64, submit: u64) {
        self.state().note_completed(epoch, submit);
    }

    /// [`note_completed`](Self::note_completed) rồi bảo trì. Trả số byte GPU đã trả.
    pub(crate) fn complete_up_to(&mut self, epoch: u64, submit: u64) -> u64 {
        let mut s = self.state();
        s.note_completed(epoch, submit);
        s.maintain()
    }

    /// Bảo trì: trả mọi khoản AwaitingGpu mà GPU đã xong. Trả số byte GPU đã trả.
    pub(crate) fn maintain(&mut self) -> u64 {
        self.state().maintain()
    }

    /// Cắt `cache` về hạn mức hiện hành (hạn mức giảm, áp lực, cuối khung): đuổi LRU các mục sống của
    /// nó không bị lọc tới khi `held` của cache **theo L2c** (mục sống + tầng 3 của grant mở,
    /// `State::held_cache_bytes`) `≤` hạn mức. Grant mở không đuổi được (đối tượng chưa commit) và
    /// mục bị lọc không bao giờ bị đuổi (QĐ-14): phần còn vượt là nợ
    /// [`TrimOutcome::pinned_over_quota`], trả ở lần cắt sau khi pin nhả hoặc grant đã commit.
    /// `pins` được gọi khi sổ không giữ khoá (như [`try_reserve`](Self::try_reserve)).
    pub(crate) fn trim_cache(&mut self, cache: &EngineCache, pins: &dyn Evictable) -> TrimOutcome {
        // (1) Dưới khoá: id của cache. (2) Ngoài khoá: hỏi bộ lọc. (3) Dưới khoá: cắt.
        let ids = self.state().cache_ids(cache);
        let allowed = Allowed::ask(ids, pins);
        let mut s = self.state();
        let quota = cache.quota();
        let mut evicted = 0u64;
        for (id, _) in s.cache_candidates(cache, &allowed) {
            if s.held_cache_bytes(cache) <= quota {
                break;
            }
            evicted += s.evict(id, EvictionStep::Trim);
        }
        TrimOutcome {
            evicted,
            pinned_over_quota: s.held_cache_bytes(cache).saturating_sub(quota),
        }
    }

    /// `held` của `cache` theo L2c (mục sống + tầng 3 của grant mở), cùng hàm mà
    /// [`trim_cache`](Self::trim_cache) so với hạn mức (số liệu, test).
    pub(crate) fn held_cache(&self, cache: &EngineCache) -> u64 {
        self.state().held_cache_bytes(cache)
    }

    /// Mất device: mọi mục và submit của device cũ không còn chờ GPU (không chờ callback, ADR 0014
    /// 9.5 (e)), rồi bảo trì. Thế hệ mới bắt đầu với tiến độ "chưa xong submit nào"; callback muộn
    /// của device cũ bị bỏ. Chỉ khoản AwaitingGpu (chủ đã thả) được trả; mục sống và khoản Releasing
    /// ở nguyên trong `used` tới khi chủ thả và nộp phiếu, vì chủ vẫn giữ đối tượng. Grant đang mở
    /// commit bình thường; mục đó không chờ GPU khi giải phóng. Trả số byte GPU đã trả.
    pub(crate) fn device_lost(&mut self) -> u64 {
        let mut s = self.state();
        s.progress = GpuProgress {
            epoch: s.progress.epoch + 1,
            completed: 0,
        };
        s.maintain()
    }

    /// Giới hạn số ô có người của bảng mục (sống + đã dành), để test ép "bảng đầy".
    #[cfg(test)]
    pub(crate) fn set_max_entries(&mut self, max: usize) {
        self.state().entries.set_max_occupied(max);
    }

    /// Lấy (và xoá) danh sách mục đã bị đuổi kể từ lần lấy trước. Chủ thả đối tượng GPU của từng mục
    /// rồi nộp phiếu cho [`confirm_released`](Self::confirm_released).
    pub(crate) fn take_evictions(&mut self) -> Vec<Eviction> {
        std::mem::take(&mut self.state().evicted)
    }

    /// Byte đã xác nhận của loại `kind`.
    pub(crate) fn held(&self, kind: ResourceKind) -> u64 {
        self.state().held[kind.index()]
    }

    /// Byte đã cấp, chưa xác nhận.
    pub(crate) fn reserved(&self) -> u64 {
        self.state().reserved
    }

    /// Byte đã rời trạng thái sống, chưa trả (chờ chủ nộp phiếu hoặc chờ GPU).
    pub(crate) fn pending_release(&self) -> u64 {
        self.state().pending_bytes
    }

    /// `held + reserved + pending_release`.
    pub(crate) fn used(&self) -> u64 {
        self.state().used()
    }

    /// Ảnh chụp số liệu.
    pub(crate) fn snapshot(&self) -> LedgerSnapshot {
        let s = self.state();
        LedgerSnapshot {
            budget: s.budget,
            held: s.held,
            held_total: s.held_total,
            reserved: s.reserved,
            cpu_reserved: s.cpu_reserved,
            pending_release: s.pending_bytes,
            releasing: s.releasing.iter().map(|r| r.gpu).sum(),
            used: s.used(),
            live: s.entries.len(),
            open_grants: s.open_grants,
            evictions: s.evictions,
            epoch: s.progress.epoch,
            completed: s.progress.completed,
        }
    }
}

/// Phần đã dành của một grant: byte ở mọi tầng và ô của mục trong bảng của sổ. Không `Drop`: hai
/// token bọc nó ([`ResourceGrant`], [`HeldGrant`]) quyết định phần này rời sổ bằng đường nào.
struct Grant {
    shared: Arc<Mutex<State>>,
    kind: ResourceKind,
    retention: Retention,
    gpu: u64,
    cpu: u64,
    tier3: u64,
    epoch: u64,
    slot: SlotReservation<LiveEntry>,
}

impl Grant {
    fn release_scratch(&mut self) {
        if self.cpu > 0 {
            lock(&self.shared).cpu_reserved -= self.cpu;
            self.cpu = 0;
        }
    }

    fn debug(&self, name: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct(name)
            .field("kind", &self.kind)
            .field("gpu", &self.gpu)
            .field("cpu", &self.cpu)
            .field("tier3", &self.tier3)
            .finish_non_exhaustive()
    }
}

/// Chỗ đã dành ở mọi tầng **và** ô của mục, cho một yêu cầu mà **đối tượng GPU chưa từng tồn tại**
/// (token "chưa có đối tượng", xem mục "Quy tắc kiểu" của module). Hai lối ra:
/// - đối tượng vừa tồn tại ⇒ [`object_created`](Self::object_created) **ngay**, đổi sang [`HeldGrant`];
/// - bỏ việc trước khi có đối tượng ⇒ [`abort_before_object`](Self::abort_before_object), hoặc thả
///   giá trị (kể cả khi unwind): hoàn trả mọi tầng và ô (L2b).
#[must_use = "dropping a grant refunds it; call `object_created` as soon as the GPU object exists"]
pub(crate) struct ResourceGrant {
    /// `None` chỉ trong lúc giá trị đang bị tiêu thụ (`object_created`, `abort_before_object`, `Drop`).
    grant: Option<Grant>,
}

impl fmt::Debug for ResourceGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.parts().debug("ResourceGrant", f)
    }
}

impl ResourceGrant {
    fn parts(&self) -> &Grant {
        match &self.grant {
            Some(grant) => grant,
            None => unreachable!("a grant is emptied only while it is consumed"),
        }
    }

    fn take(&mut self) -> Grant {
        match self.grant.take() {
            Some(grant) => grant,
            None => unreachable!("a grant is emptied only while it is consumed"),
        }
    }

    /// Byte GPU đã cấp.
    pub(crate) fn gpu_bytes(&self) -> u64 {
        self.parts().gpu
    }

    /// Byte CPU tạm còn giữ.
    pub(crate) fn cpu_scratch_bytes(&self) -> u64 {
        self.parts().cpu
    }

    /// Phần đã đặt ở tầng 3 (hạn mức mềm).
    pub(crate) fn soft_quota_bytes(&self) -> u64 {
        self.parts().tier3
    }

    /// Trả phần CPU tạm sớm (bộ đệm tạm đã thả), giữ phần GPU.
    pub(crate) fn release_scratch(&mut self) {
        if let Some(grant) = &mut self.grant {
            grant.release_scratch();
        }
    }

    /// Đối tượng GPU vừa tồn tại: tiêu thụ token "chưa có đối tượng" và trả [`HeldGrant`]. Từ đây
    /// byte không bao giờ được hoàn trả, chỉ rời sổ qua vòng đời giải phóng. Gọi **ngay** khi đối
    /// tượng tồn tại, trước mọi việc khác (kể cả việc có thể panic). Byte trong sổ không đổi.
    ///
    /// Thế hệ device của mục là thế hệ **lúc đối tượng được tạo**, không phải lúc cấp: device mất
    /// giữa lúc cấp và lúc tạo thì đối tượng thuộc device mới và phải chờ submit của device mới.
    pub(crate) fn object_created(mut self) -> HeldGrant {
        let mut grant = self.take();
        grant.epoch = lock(&grant.shared).progress.epoch;
        HeldGrant { grant }
    }

    /// Bỏ việc trước khi đối tượng GPU tồn tại: hoàn trả mọi tầng và ô (L2b). Như thả giá trị, viết ra
    /// cho rõ ở nơi gọi.
    pub(crate) fn abort_before_object(mut self) {
        let grant = self.take();
        let shared = Arc::clone(&grant.shared);
        lock(&shared).refund(grant);
    }
}

impl Drop for ResourceGrant {
    fn drop(&mut self) {
        if let Some(grant) = self.grant.take() {
            let shared = Arc::clone(&grant.shared);
            lock(&shared).refund(grant);
        }
    }
}

/// Grant mà **đối tượng GPU đã tồn tại** (từ [`ResourceGrant::object_created`]). Không `Drop`, không
/// hoàn trả: chỉ [`commit`](Self::commit) hoặc [`begin_release`](Self::begin_release), cả hai **không
/// thể lỗi**. Bỏ giá trị mà không gọi gì thì byte nằm lại trong `reserved` và ô nằm lại (đếm thừa,
/// không bao giờ đếm thiếu).
#[must_use = "a held grant keeps its bytes until it is committed or released"]
pub(crate) struct HeldGrant {
    grant: Grant,
}

impl fmt::Debug for HeldGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.grant.debug("HeldGrant", f)
    }
}

impl HeldGrant {
    /// Byte GPU đã cấp.
    pub(crate) fn gpu_bytes(&self) -> u64 {
        self.grant.gpu
    }

    /// Byte CPU tạm còn giữ.
    pub(crate) fn cpu_scratch_bytes(&self) -> u64 {
        self.grant.cpu
    }

    /// Phần đã đặt ở tầng 3 (hạn mức mềm).
    pub(crate) fn soft_quota_bytes(&self) -> u64 {
        self.grant.tier3
    }

    /// Trả phần **CPU** tạm (bộ đệm tạm đã thả). Byte GPU không đổi.
    pub(crate) fn release_scratch(&mut self) {
        self.grant.release_scratch();
    }

    /// Đối tượng sống tiếp dưới chủ: tầng 1 `reserved → held` trong ô đã dành lúc cấp, tầng 3 giữ
    /// nguyên, CPU tạm trả. Dùng cho **mọi** kết quả GPU của lần tạo (kể cả lỗi): chủ còn giữ đối
    /// tượng tới khi huỷ. Trả id của tài nguyên. **Không thể lỗi**.
    pub(crate) fn commit(self) -> ResourceId {
        let shared = Arc::clone(&self.grant.shared);
        lock(&shared).commit(self.grant)
    }

    /// Chủ bỏ đối tượng trước khi commit (huỷ texture còn `Pending`): byte vào Releasing qua cùng
    /// hàm với huỷ và đuổi, trả phiếu. **Không thể lỗi.**
    pub(crate) fn begin_release(self, last_submit: u64) -> ReleaseTicket {
        let shared = Arc::clone(&self.grant.shared);
        lock(&shared).release_grant(self.grant, last_submit)
    }
}

#[cfg(test)]
mod tests;
