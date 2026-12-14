//! Sổ byte duy nhất của một bộ vẽ (ADR 0015 QĐ-4): ba tầng kiểm, một đường cấp, chỗ tạm RAII.
//!
//! Dữ liệu thuần (không gọi wgpu), test được không cần GPU. Sổ giữ byte GPU theo **loại** tài
//! nguyên ([`ResourceKind`], ADR 0015 QĐ-3) và theo ba trạng thái: `held` (đã xác nhận), `reserved`
//! (đã cấp chỗ, chưa xác nhận) và `pending_release` (đã vô hiệu, chờ GPU xong). Định nghĩa duy nhất:
//! `used = held + reserved + pending_release`.
//!
//! Một đường cấp: [`ResourceLedger::try_reserve`] → [`ResourceGrant`]. Thứ tự kiểm:
//! 1. trần cứng của bộ vẽ (`ResourceBudget::max_gpu_bytes`; bộ đệm CPU tạm so `max_cpu_bytes`);
//! 2. trần device ([`DeviceLedger`], chỉ khi có; ADR 0014 9.5, chờ M-4);
//! 3. hạn mức mềm `GpuLayer` của `MemoryLedger`, chỉ cho nhóm Giữ lại ([`Retention::Retained`]).
//!
//! Cấp là tất cả hoặc không có gì cho phần đặt trước của chính yêu cầu: tầng sau từ chối thì tầng
//! trước được hoàn trả trong cùng lời gọi. Việc **đuổi** đã làm hợp lệ trong lúc đi thang từ chối
//! không được hoàn tác (L2d). [`ResourceGrant`] bị thả mà chưa [`commit`](ResourceGrant::commit)
//! thì hoàn trả cả ba tầng (L2b), kể cả khi unwind vì panic.
//!
//! # Thang từ chối (tầng 1 hoặc 2 thiếu chỗ)
//! 1. đuổi mục rảnh của pool (`ViewportTarget`, `EffectTransient`, `MsaaAttachment` ở nhóm Giữ lại);
//! 2. đuổi `LayerCache` theo LRU;
//! 3. thả `SceneTarget` (`R`);
//! 4. một lần bảo trì giải phóng chờ ([`ResourceLedger::maintain`]);
//! 5. hạ chất lượng: việc của người gọi (chỉ nó dựng được yêu cầu nhỏ hơn), sổ trả [`Refusal`];
//! 6. từ chối.
//!
//! Sổ chỉ đuổi **vừa đủ** phần thiếu (sau khi trừ byte chờ mà bảo trì trả được ngay và byte đã đuổi
//! đang chờ chủ xác nhận), chỉ đuổi mục mà GPU đã xong (`last_submit ≤` mốc đã hoàn tất), và không
//! đuổi gì nếu mọi ứng viên cộng lại vẫn không đủ. Mọi đường đuổi nhận một bộ lọc [`Evictable`] (chỗ
//! gắn `FramePins` của ADR 0015 QĐ-14, WP-RT1): mục bị lọc không bao giờ là ứng viên.
//!
//! # Đuổi cần chủ xác nhận
//! Đối tượng GPU của mục bị đuổi vẫn do chủ tài nguyên (pool, cache lớp) giữ tới khi chủ lấy danh
//! sách bằng [`ResourceLedger::take_evictions`] và thả nó. Vì vậy byte của mục bị đuổi vào
//! `pending_release` ở trạng thái **chờ xác nhận**: bảo trì không trả chúng cho tới khi chủ gọi
//! [`ResourceLedger::confirm_released`] (và GPU đã xong submit cuối của mục). Bất biến: `used` không
//! bao giờ nhỏ hơn tổng byte của các đối tượng GPU còn sống. Hệ quả: lời gọi đã phải đuổi để có chỗ
//! luôn bị từ chối; người gọi thả các mục trong `take_evictions`, xác nhận, rồi thử lại. Lời thử lại
//! trước khi xác nhận bị từ chối mà không đuổi thêm.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::error::Error;
use crate::memory::{CacheLink, Reservation};

use super::ResourceBudget;
use super::table::{RawHandle, ResourceTable};

/// Số loại tài nguyên.
pub(crate) const KIND_COUNT: usize = 8;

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
            Self::AppTexture | Self::Readback | Self::Atlas => None,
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

/// Định danh một tài nguyên đã xác nhận trong sổ (sinh ở [`ResourceGrant::commit`]): tay cầm trong
/// sổ và thế hệ device lúc xác nhận.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ResourceId {
    handle: RawHandle,
    epoch: u64,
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

/// Lý do từ chối một yêu cầu (không đổi gì trong sổ ngoài các biến động hợp lệ L2d).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// Trần cứng của bộ vẽ (GPU, hoặc CPU tạm), kể cả khi tổng tràn số.
    RendererBudget,
    /// Trần device (tầng 2).
    DeviceBudget,
    /// Hạn mức mềm `GpuLayer` vẫn `Denied` sau khi đuổi LRU của cache (tầng 3).
    SoftQuota,
}

impl Refusal {
    /// Lỗi công khai tương ứng (`Error::Budget`), cho đường trả lỗi tới ứng dụng.
    pub(crate) fn to_error(self, kind: ResourceKind, gpu: u64) -> Error {
        let what = match self {
            Self::RendererBudget => "the renderer budget",
            Self::DeviceBudget => "the device budget",
            Self::SoftQuota => "the GPU layer cache quota",
        };
        Error::Budget(format!("{kind:?} of {gpu} bytes does not fit {what}"))
    }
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

/// Một mục đã bị đuổi; chủ tài nguyên (pool, cache lớp) lấy bằng
/// [`ResourceLedger::take_evictions`], thả đối tượng GPU tương ứng rồi gọi
/// [`ResourceLedger::confirm_released`] với `id`. Byte của mục vẫn trong `used` tới lúc đó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Eviction {
    pub(crate) id: ResourceId,
    pub(crate) kind: ResourceKind,
    pub(crate) bytes: u64,
    pub(crate) step: EvictionStep,
}

/// Ảnh chụp số liệu của sổ (để đối chiếu trong test và báo cáo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LedgerSnapshot {
    pub(crate) budget: ResourceBudget,
    pub(crate) held: [u64; KIND_COUNT],
    pub(crate) held_total: u64,
    pub(crate) reserved: u64,
    pub(crate) cpu_reserved: u64,
    pub(crate) pending_release: u64,
    pub(crate) used: u64,
    pub(crate) live: usize,
    pub(crate) open_grants: usize,
    pub(crate) evictions: u64,
    pub(crate) completed: u64,
}

/// Số liệu của sổ device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct DeviceSnapshot {
    pub(crate) cap: u64,
    /// Σ phần tầng 2 của các grant đang mở, mọi bộ vẽ.
    pub(crate) open: u64,
    pub(crate) held: u64,
    pub(crate) pending: u64,
}

impl DeviceSnapshot {
    /// `open + held + pending` (bão hoà).
    pub(crate) fn used(&self) -> u64 {
        self.open
            .saturating_add(self.held)
            .saturating_add(self.pending)
    }
}

/// Tầng 2: trần cấp device dùng chung giữa các bộ vẽ cùng device (ADR 0014 9.5, chờ M-4). Một khoá
/// lá: trần và số đã cấp đổi trong cùng vùng khoá (B-1: ngay sau mỗi lần cấp, `used ≤ cap`).
#[derive(Clone)]
pub(crate) struct DeviceLedger(Arc<Mutex<DeviceSnapshot>>);

impl fmt::Debug for DeviceLedger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("DeviceLedger")
            .field(&self.snapshot())
            .finish()
    }
}

impl DeviceLedger {
    /// Sổ device với trần `cap` byte.
    pub(crate) fn new(cap: u64) -> Self {
        Self(Arc::new(Mutex::new(DeviceSnapshot {
            cap,
            ..DeviceSnapshot::default()
        })))
    }

    fn lock(&self) -> MutexGuard<'_, DeviceSnapshot> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ảnh chụp số liệu.
    pub(crate) fn snapshot(&self) -> DeviceSnapshot {
        *self.lock()
    }

    /// Đổi trần, có hiệu lực ngay. Không thu hồi chỗ đã cấp: `used > cap` sau khi hạ trần là được
    /// phép, và mọi lần cấp mới bị từ chối tới khi `used + b ≤ cap`.
    pub(crate) fn set_cap(&self, cap: u64) {
        self.lock().cap = cap;
    }

    fn try_open(&self, bytes: u64) -> bool {
        let mut s = self.lock();
        match s.used().checked_add(bytes) {
            Some(total) if total <= s.cap => {
                s.open += bytes;
                true
            }
            _ => false,
        }
    }

    fn refund(&self, bytes: u64) {
        let mut s = self.lock();
        s.open = s.open.saturating_sub(bytes);
    }

    fn commit(&self, bytes: u64) {
        let mut s = self.lock();
        s.open = s.open.saturating_sub(bytes);
        s.held = s.held.saturating_add(bytes);
    }

    fn begin_release(&self, bytes: u64) {
        let mut s = self.lock();
        s.held = s.held.saturating_sub(bytes);
        s.pending = s.pending.saturating_add(bytes);
    }

    fn complete(&self, bytes: u64) {
        let mut s = self.lock();
        s.pending = s.pending.saturating_sub(bytes);
    }

    fn wipe(&self, held: u64, pending: u64) {
        let mut s = self.lock();
        s.held = s.held.saturating_sub(held);
        s.pending = s.pending.saturating_sub(pending);
    }
}

struct LiveEntry {
    kind: ResourceKind,
    retention: Retention,
    gpu: u64,
    tier2: u64,
    tier3: u64,
    /// Nhịp LRU của lần dùng cuối (đồng hồ logic của sổ, không phải thời gian).
    last_used: u64,
    /// Chỉ số submit cuối có thể tham chiếu mục (0: chưa submit nào).
    last_submit: u64,
}

struct PendingEntry {
    gpu: u64,
    tier2: u64,
    last_submit: u64,
    /// `Some(id)`: mục bị đuổi, chủ chưa xác nhận đã thả đối tượng GPU; bảo trì không trả.
    awaiting_owner: Option<ResourceId>,
}

impl PendingEntry {
    /// Bảo trì trả được khoản này ngay: chủ đã thả đối tượng và GPU đã xong submit cuối.
    fn freeable(&self, completed: u64) -> bool {
        self.awaiting_owner.is_none() && self.last_submit <= completed
    }
}

struct State {
    budget: ResourceBudget,
    next_budget: Option<ResourceBudget>,
    held: [u64; KIND_COUNT],
    held_total: u64,
    reserved: u64,
    cpu_reserved: u64,
    pending: Vec<PendingEntry>,
    pending_bytes: u64,
    entries: ResourceTable<LiveEntry>,
    device: Option<DeviceLedger>,
    clock: u64,
    completed: u64,
    /// Thế hệ device: tăng khi xoá sổ vì mất device; grant của thế hệ cũ không commit được.
    epoch: u64,
    open_grants: usize,
    evictions: u64,
    evicted: Vec<Eviction>,
}

/// Phần đã đặt ở tầng 2 và tầng 3 của một yêu cầu thành công.
struct Parts {
    tier2: u64,
    tier3: u64,
    epoch: u64,
}

impl State {
    fn used(&self) -> u64 {
        self.held_total
            .saturating_add(self.reserved)
            .saturating_add(self.pending_bytes)
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    fn fits_renderer(&self, gpu: u64) -> bool {
        self.used()
            .checked_add(gpu)
            .is_some_and(|total| total <= self.budget.max_gpu_bytes)
    }

    fn fits_device(&self, gpu: u64) -> bool {
        self.device.as_ref().is_none_or(|device| {
            let s = device.snapshot();
            s.used()
                .checked_add(gpu)
                .is_some_and(|total| total <= s.cap)
        })
    }

    /// Byte (GPU, tầng 2) của khoản chờ sẽ được trả mà không cần đuổi thêm: khoản bảo trì trả được
    /// ngay, cộng khoản đã đuổi (GPU đã xong) chỉ còn chờ chủ xác nhận. Tính cả phần sau để lời thử
    /// lại trước khi chủ xác nhận không đuổi thêm mục nào.
    fn freeable(&self) -> (u64, u64) {
        let completed = self.completed;
        self.pending
            .iter()
            .filter(|p| p.last_submit <= completed)
            .fold((0, 0), |(gpu, tier2), p| {
                (gpu.saturating_add(p.gpu), tier2.saturating_add(p.tier2))
            })
    }

    /// Phần còn thiếu ở tầng 1 và 2 cho `gpu` byte sau khi mọi khoản chờ đã xong được trả.
    fn shortfall_after_maintenance(&self, gpu: u64) -> u128 {
        let (free_gpu, free_tier2) = self.freeable();
        let over = |used: u64, free: u64, cap: u64| {
            (u128::from(used.saturating_sub(free)) + u128::from(gpu))
                .saturating_sub(u128::from(cap))
        };
        let renderer = over(self.used(), free_gpu, self.budget.max_gpu_bytes);
        let device = self.device.as_ref().map_or(0, |device| {
            let s = device.snapshot();
            over(s.used(), free_tier2, s.cap)
        });
        renderer.max(device)
    }

    /// Ứng viên của bước 1–3, theo thứ tự bước rồi LRU: mục Giữ lại, không bị lọc, GPU đã xong.
    fn ladder_candidates(&self, pins: &dyn Evictable) -> Vec<(ResourceId, EvictionStep, u64)> {
        let mut candidates: Vec<_> = self
            .entries
            .iter()
            .filter_map(|(handle, entry)| {
                let step = entry.kind.ladder_step()?;
                let id = self.id(handle);
                (entry.retention.cache().is_some()
                    && entry.last_submit <= self.completed
                    && pins.can_evict(id))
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
    fn cache_candidates(
        &self,
        cache: &EngineCache,
        pins: &dyn Evictable,
    ) -> Vec<(ResourceId, u64)> {
        let mut candidates: Vec<_> = self
            .entries
            .iter()
            .filter_map(|(handle, entry)| {
                let id = self.id(handle);
                (entry.retention.cache().is_some_and(|c| c.same(cache)) && pins.can_evict(id))
                    .then_some((entry.last_used, id, entry.gpu))
            })
            .collect();
        candidates.sort_unstable_by_key(|&(last_used, _, _)| last_used);
        candidates
            .into_iter()
            .map(|(_, id, gpu)| (id, gpu))
            .collect()
    }

    /// Id của mục sống `handle` ở thế hệ device hiện tại.
    fn id(&self, handle: RawHandle) -> ResourceId {
        ResourceId {
            handle,
            epoch: self.epoch,
        }
    }

    /// Chuyển mục sống sang khoản chờ: `held → pending_release`, trả hạn mức mềm ngay (QĐ-5).
    /// `evicted`: khoản chờ cần chủ xác nhận đã thả đối tượng GPU trước khi bảo trì trả.
    fn release_entry(
        &mut self,
        id: ResourceId,
        last_submit: u64,
        evicted: bool,
    ) -> Result<LiveEntry, Error> {
        let entry = self.entries.remove(id.handle)?.value;
        self.held[entry.kind.index()] -= entry.gpu;
        self.held_total -= entry.gpu;
        self.pending.push(PendingEntry {
            gpu: entry.gpu,
            tier2: entry.tier2,
            last_submit: entry.last_submit.max(last_submit),
            awaiting_owner: evicted.then_some(id),
        });
        self.pending_bytes += entry.gpu;
        if let Some(device) = &self.device {
            device.begin_release(entry.tier2);
        }
        if let Some(cache) = entry.retention.cache()
            && entry.tier3 > 0
        {
            cache.0.release(entry.tier3);
        }
        Ok(entry)
    }

    fn evict(&mut self, id: ResourceId, step: EvictionStep) -> u64 {
        match self.release_entry(id, 0, true) {
            Ok(entry) => {
                self.evictions += 1;
                self.evicted.push(Eviction {
                    id,
                    kind: entry.kind,
                    bytes: entry.gpu,
                    step,
                });
                entry.gpu
            }
            Err(_) => 0,
        }
    }

    /// Bước 1–4 của thang từ chối cho `gpu` byte. Byte của mục vừa đuổi chờ chủ xác nhận nên bước 4
    /// chỉ trả các khoản chờ đã được thả từ trước.
    fn make_room(&mut self, gpu: u64, pins: &dyn Evictable) {
        let mut need = self.shortfall_after_maintenance(gpu);
        if need > 0 {
            let candidates = self.ladder_candidates(pins);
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
    fn reserve_soft(&mut self, cache: &EngineCache, gpu: u64, pins: &dyn Evictable) -> bool {
        let Reservation::Denied { shortfall } = cache.0.try_reserve(gpu) else {
            return true;
        };
        let candidates = self.cache_candidates(cache, pins);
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

    fn reserve(
        &mut self,
        request: &ReserveRequest,
        pins: &dyn Evictable,
    ) -> Result<Parts, Refusal> {
        let gpu = request.gpu;
        // CPU tạm: đuổi tài nguyên GPU không trả được CPU, nên từ chối ngay, không đuổi.
        let cpu_total = self
            .cpu_reserved
            .checked_add(request.cpu_scratch)
            .filter(|total| *total <= self.budget.max_cpu_bytes)
            .ok_or(Refusal::RendererBudget)?;
        if !(self.fits_renderer(gpu) && self.fits_device(gpu)) {
            self.make_room(gpu, pins);
        }
        if !self.fits_renderer(gpu) {
            return Err(Refusal::RendererBudget);
        }
        // Tầng 1.
        self.reserved += gpu;
        self.cpu_reserved = cpu_total;
        // Tầng 2.
        let tier2 = match &self.device {
            Some(device) if !device.try_open(gpu) => {
                self.reserved -= gpu;
                self.cpu_reserved -= request.cpu_scratch;
                return Err(Refusal::DeviceBudget);
            }
            Some(_) => gpu,
            None => 0,
        };
        // Tầng 3.
        let tier3 = match request.retention.cache() {
            Some(cache) if gpu > 0 => {
                if !self.reserve_soft(cache, gpu, pins) {
                    self.reserved -= gpu;
                    self.cpu_reserved -= request.cpu_scratch;
                    if let Some(device) = &self.device {
                        device.refund(tier2);
                    }
                    return Err(Refusal::SoftQuota);
                }
                gpu
            }
            _ => 0,
        };
        self.open_grants += 1;
        Ok(Parts {
            tier2,
            tier3,
            epoch: self.epoch,
        })
    }

    fn refund(&mut self, grant: &ResourceGrant) {
        self.reserved -= grant.gpu;
        self.cpu_reserved -= grant.cpu;
        if let Some(device) = &self.device {
            device.refund(grant.tier2);
        }
        if let Some(cache) = grant.retention.cache()
            && grant.tier3 > 0
        {
            cache.0.release(grant.tier3);
        }
        self.open_grants -= 1;
    }

    fn commit(&mut self, grant: &ResourceGrant) -> Result<ResourceId, Error> {
        if grant.epoch != self.epoch {
            self.refund(grant);
            return Err(Error::Device(
                "the GPU device was lost before the resource was confirmed".into(),
            ));
        }
        let last_used = self.tick();
        let epoch = self.epoch;
        let handle = match self.entries.insert(LiveEntry {
            kind: grant.kind,
            retention: grant.retention.clone(),
            gpu: grant.gpu,
            tier2: grant.tier2,
            tier3: grant.tier3,
            last_used,
            last_submit: 0,
        }) {
            Ok(handle) => handle,
            Err(error) => {
                self.refund(grant);
                return Err(error);
            }
        };
        self.reserved -= grant.gpu;
        self.cpu_reserved -= grant.cpu;
        self.held[grant.kind.index()] += grant.gpu;
        self.held_total += grant.gpu;
        if let Some(device) = &self.device {
            device.commit(grant.tier2);
        }
        self.open_grants -= 1;
        Ok(ResourceId { handle, epoch })
    }

    /// Chủ đã thả đối tượng GPU của mục bị đuổi `id`.
    fn confirm_released(&mut self, id: ResourceId) -> Result<(), Error> {
        if id.epoch != self.epoch {
            // Mất device đã xoá sổ khoản chờ này: không còn gì để trả.
            return Ok(());
        }
        let pending = self
            .pending
            .iter_mut()
            .find(|p| p.awaiting_owner == Some(id))
            .ok_or_else(|| {
                Error::InvalidHandle("resource is not an eviction awaiting confirmation".into())
            })?;
        pending.awaiting_owner = None;
        Ok(())
    }

    fn maintain(&mut self) -> u64 {
        let completed = self.completed;
        let (mut gpu, mut tier2) = (0u64, 0u64);
        self.pending.retain(|p| {
            let done = p.freeable(completed);
            if done {
                gpu += p.gpu;
                tier2 += p.tier2;
            }
            !done
        });
        self.pending_bytes -= gpu;
        if let Some(device) = &self.device {
            device.complete(tier2);
        }
        gpu
    }
}

/// Sổ byte của một bộ vẽ. Lời gọi tuần tự (`&mut self`); [`ResourceGrant`] giữ tham chiếu chung để
/// tự hoàn trả khi bị thả.
pub(crate) struct ResourceLedger {
    shared: Arc<Mutex<State>>,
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
    /// Sổ rỗng của bộ vẽ `renderer` với ngân sách `budget`, không có tầng 2.
    pub(crate) fn new(renderer: u64, budget: ResourceBudget) -> Self {
        Self {
            shared: Arc::new(Mutex::new(State {
                budget,
                next_budget: None,
                held: [0; KIND_COUNT],
                held_total: 0,
                reserved: 0,
                cpu_reserved: 0,
                pending: Vec::new(),
                pending_bytes: 0,
                entries: ResourceTable::new(renderer),
                device: None,
                clock: 0,
                completed: 0,
                epoch: 0,
                open_grants: 0,
                evictions: 0,
                evicted: Vec::new(),
            })),
        }
    }

    /// Bật tầng 2 với sổ device `device` (chỉ khi M-4 được duyệt).
    #[must_use]
    pub(crate) fn with_device(self, device: DeviceLedger) -> Self {
        lock(&self.shared).device = Some(device);
        self
    }

    fn state(&self) -> MutexGuard<'_, State> {
        lock(&self.shared)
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

    /// Cấp chỗ cho `request` (tất cả hoặc không). `pins` lọc mọi đường đuổi trong lời gọi. Từ chối
    /// sau khi đã đuổi (`take_evictions` không rỗng): chủ thả, [`confirm_released`](Self::confirm_released),
    /// rồi thử lại.
    pub(crate) fn try_reserve(
        &mut self,
        request: ReserveRequest,
        pins: &dyn Evictable,
    ) -> Result<ResourceGrant, Refusal> {
        let parts = self.state().reserve(&request, pins)?;
        Ok(ResourceGrant {
            shared: Arc::clone(&self.shared),
            kind: request.kind,
            retention: request.retention,
            gpu: request.gpu,
            cpu: request.cpu_scratch,
            tier2: parts.tier2,
            tier3: parts.tier3,
            epoch: parts.epoch,
            settled: false,
        })
    }

    /// Ghi `id` vừa được dùng (LRU) bởi submit `submit`.
    pub(crate) fn touch(&mut self, id: ResourceId, submit: u64) -> Result<(), Error> {
        let mut guard = self.state();
        let s = &mut *guard;
        let entry = s.entries.get_mut(id.handle)?;
        s.clock += 1;
        entry.last_used = s.clock;
        entry.last_submit = entry.last_submit.max(submit);
        Ok(())
    }

    /// Vô hiệu `id` (huỷ, thả target): byte chuyển sang khoản chờ tới khi submit `last_submit` xong;
    /// hạn mức mềm trả ngay. Gọi lần hai là `Err(InvalidHandle)`. `id` của thế hệ device trước (sổ đã
    /// xoá khi mất device) là `Ok` và không đổi gì: huỷ sau mất device luôn thành công (ADR 0015
    /// QĐ-5, K7 của ADR 0013).
    pub(crate) fn begin_release(&mut self, id: ResourceId, last_submit: u64) -> Result<(), Error> {
        let mut s = self.state();
        if id.epoch != s.epoch {
            return Ok(());
        }
        s.release_entry(id, last_submit, false).map(|_| ())
    }

    /// Chủ tài nguyên xác nhận đã thả đối tượng GPU của mục bị đuổi `id` (lấy từ
    /// [`take_evictions`](Self::take_evictions)). Byte của mục rời `used` ở lần bảo trì kế tiếp sau khi
    /// GPU xong submit cuối của nó, **không** sớm hơn. `id` không phải mục bị đuổi đang chờ, hoặc xác
    /// nhận lần hai, là `Err(InvalidHandle)`; `id` của thế hệ device trước là `Ok`.
    pub(crate) fn confirm_released(&mut self, id: ResourceId) -> Result<(), Error> {
        self.state().confirm_released(id)
    }

    /// Ghi nhận GPU đã xong tới submit `submit` (callback hoàn tất); chưa trả byte nào.
    pub(crate) fn note_completed(&mut self, submit: u64) {
        let mut s = self.state();
        s.completed = s.completed.max(submit);
    }

    /// [`note_completed`](Self::note_completed) rồi bảo trì. Trả số byte GPU đã trả.
    pub(crate) fn complete_up_to(&mut self, submit: u64) -> u64 {
        let mut s = self.state();
        s.completed = s.completed.max(submit);
        s.maintain()
    }

    /// Bảo trì: trả mọi khoản chờ có submit cuối đã xong. Trả số byte GPU đã trả.
    pub(crate) fn maintain(&mut self) -> u64 {
        self.state().maintain()
    }

    /// Cắt `cache` về hạn mức hiện hành (hạn mức giảm, áp lực, cuối khung): đuổi LRU các mục sống của
    /// nó không bị lọc tới khi phần sổ này giữ cho cache `≤` hạn mức. Trả số byte đã đuổi.
    pub(crate) fn trim_cache(&mut self, cache: &EngineCache, pins: &dyn Evictable) -> u64 {
        let mut s = self.state();
        let quota = cache.quota();
        let mut held: u64 = s
            .entries
            .iter()
            .filter(|(_, e)| e.retention.cache().is_some_and(|c| c.same(cache)))
            .map(|(_, e)| e.tier3)
            .sum();
        let mut evicted = 0u64;
        for (id, _) in s.cache_candidates(cache, pins) {
            if held <= quota {
                break;
            }
            let bytes = s.evict(id, EvictionStep::Trim);
            held = held.saturating_sub(bytes);
            evicted += bytes;
        }
        evicted
    }

    /// Mất device: mọi mục sống và khoản chờ (kể cả khoản chờ chủ xác nhận) bị xoá sổ (không chờ
    /// callback, ADR 0014 9.5 (e)), hạn mức mềm trả ngay. Grant đang mở vẫn tính vào `reserved` tới
    /// khi bị thả; `commit` của chúng trả `Error::Device`. `begin_release` và `confirm_released` với
    /// id cũ là `Ok`.
    pub(crate) fn wipe_device_lost(&mut self) {
        let mut s = self.state();
        let handles: Vec<RawHandle> = s.entries.iter().map(|(handle, _)| handle).collect();
        let mut tier2_held = 0u64;
        for handle in handles {
            if let Ok(removed) = s.entries.remove(handle) {
                let entry = removed.value;
                tier2_held += entry.tier2;
                if let Some(cache) = entry.retention.cache()
                    && entry.tier3 > 0
                {
                    cache.0.release(entry.tier3);
                }
            }
        }
        let tier2_pending: u64 = s.pending.iter().map(|p| p.tier2).sum();
        if let Some(device) = &s.device {
            device.wipe(tier2_held, tier2_pending);
        }
        s.held = [0; KIND_COUNT];
        s.held_total = 0;
        s.pending.clear();
        s.pending_bytes = 0;
        s.epoch += 1;
    }

    /// Lấy (và xoá) danh sách mục đã bị đuổi kể từ lần lấy trước. Chủ thả đối tượng GPU của từng mục
    /// rồi gọi [`confirm_released`](Self::confirm_released).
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

    /// Byte đã vô hiệu, chờ GPU xong (và, với mục bị đuổi, chờ chủ xác nhận).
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
            used: s.used(),
            live: s.entries.len(),
            open_grants: s.open_grants,
            evictions: s.evictions,
            completed: s.completed,
        }
    }
}

/// Chỗ đã cấp ở cả ba tầng cho một yêu cầu. [`commit`](Self::commit) sau khi tạo tài nguyên thành
/// công; bị thả mà chưa commit (tạo thất bại, panic khi unwind) thì hoàn trả cả ba tầng.
#[must_use = "dropping a grant refunds it; commit it once the resource exists"]
pub(crate) struct ResourceGrant {
    shared: Arc<Mutex<State>>,
    kind: ResourceKind,
    retention: Retention,
    gpu: u64,
    cpu: u64,
    tier2: u64,
    tier3: u64,
    epoch: u64,
    settled: bool,
}

impl fmt::Debug for ResourceGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResourceGrant")
            .field("kind", &self.kind)
            .field("gpu", &self.gpu)
            .field("cpu", &self.cpu)
            .field("tier2", &self.tier2)
            .field("tier3", &self.tier3)
            .finish_non_exhaustive()
    }
}

impl ResourceGrant {
    /// Byte GPU đã cấp.
    pub(crate) fn gpu_bytes(&self) -> u64 {
        self.gpu
    }

    /// Byte CPU tạm còn giữ.
    pub(crate) fn cpu_scratch_bytes(&self) -> u64 {
        self.cpu
    }

    /// Phần đã đặt ở tầng 2 và tầng 3.
    pub(crate) fn tiers(&self) -> (u64, u64) {
        (self.tier2, self.tier3)
    }

    /// Trả phần CPU tạm sớm (bộ đệm tạm đã thả), giữ phần GPU tới khi commit.
    pub(crate) fn release_scratch(&mut self) {
        if self.cpu > 0 {
            lock(&self.shared).cpu_reserved -= self.cpu;
            self.cpu = 0;
        }
    }

    /// Xác nhận: tầng 1 `reserved → held`, tầng 2 xác nhận, tầng 3 giữ nguyên; CPU tạm trả. Trả id
    /// của tài nguyên trong sổ. Device đã mất kể từ lúc cấp ⇒ hoàn trả và `Err(Device)`.
    pub(crate) fn commit(mut self) -> Result<ResourceId, Error> {
        self.settled = true;
        lock(&self.shared).commit(&self)
    }
}

impl Drop for ResourceGrant {
    fn drop(&mut self) {
        if !self.settled {
            self.settled = true;
            lock(&self.shared).refund(self);
        }
    }
}

#[cfg(test)]
mod tests;
