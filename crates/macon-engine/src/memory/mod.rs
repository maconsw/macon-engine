//! Sổ cái bộ nhớ cache dùng chung (ADR 0017 QĐ-12, QĐ-12.1–12.4): đăng ký cache, đặt trước byte
//! trước khi cấp phát, chia hạn mức theo loại, hồ sơ bộ nhớ và mức áp lực. Dữ liệu thuần, không
//! gọi `wgpu`/`winit`.
//!
//! Sổ chỉ KẾ TOÁN: nó không cấp phát và không bao giờ giải phóng bộ nhớ của ai. Chủ cache hợp tác:
//! đăng ký ([`MemoryLedger::register_cache`]), gọi [`MemoryLedger::try_reserve`] TRƯỚC mỗi lần làm
//! tăng bộ nhớ giữ lại, bị từ chối thì tự đuổi mục LRU của mình rồi hỏi lại đúng một lần, vẫn bị từ
//! chối thì rơi về đường không cache (không lưu mục). Khi đuổi hay thu nhỏ thì gọi
//! [`MemoryLedger::release`]; mỗi khung đối chiếu số thật bằng [`MemoryLedger::report_cache`].
//!
//! `ResourceBudget` vẫn là trần cứng của bộ vẽ; sổ cái là lớp thứ hai, độc lập.
//!
//! ```
//! use macon_engine::memory::{CacheDesc, CacheKind, MemoryLedger, Reservation};
//!
//! let mut ledger = MemoryLedger::new();
//! let cache = ledger
//!     .register_cache(CacheDesc::new("app.rows", CacheKind::DisplayList))
//!     .unwrap();
//! // Balanced: DisplayList có 16 MiB, một cache duy nhất nhận cả hạn mức.
//! assert_eq!(ledger.cache_quota(&cache), 16 << 20);
//! assert_eq!(ledger.try_reserve(&cache, 4096), Reservation::Granted);
//! ledger.release(&cache, 4096);
//! ledger.unregister_cache(cache).unwrap();
//! ```

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// Một MiB.
const MIB: u64 = 1024 * 1024;

/// Số loại cache ([`CacheKind::ALL`]).
const KIND_COUNT: usize = 6;

/// Hạn mức tạm của loại [`CacheKind::TextLayout`] ở MỌI hồ sơ: trần 32 MiB của #87, giữ tới khi
/// QĐ-13 xong cả ba bước (kế toán thật, đo độc lập, đường cong tỉ lệ trúng của R0-BENCH).
pub const TEXT_LAYOUT_INTERIM_LIMIT: u64 = 32 * MIB;

/// Mã sổ kế tiếp (duy nhất trong tiến trình): handle của sổ khác bị nhận ra nhờ mã này.
static NEXT_LEDGER_ID: AtomicU64 = AtomicU64::new(1);

/// Hồ sơ bộ nhớ: chọn hàng hạn mức theo loại (bảng ở [`limit_for`]). Là giới hạn CACHE, không
/// phải tổng RAM của app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum MemoryProfile {
    /// Ít bộ nhớ nhất; cũng là mức hạ tạm khi có áp lực.
    LowMemory,
    /// Mặc định (chủ dự án duyệt, ADR 0017 Q11).
    #[default]
    Balanced,
    /// Nhiều bộ nhớ cache nhất.
    Performance,
}

/// Loại cache. Hạn mức đặt theo loại rồi chia cho mọi cache sống cùng loại.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CacheKind {
    /// Cache bố cục của UI (CPU).
    UiLayout,
    /// Cache `DisplayList` (CPU).
    DisplayList,
    /// Cache bố cục chữ (CPU), gồm cache của `TextSystem`.
    TextLayout,
    /// Texture giữ qua khung (GPU): pool viewport, về sau là đích bền `R` và texture lớp.
    GpuLayer,
    /// Atlas glyph: chỉ ghi nhận, hạn mức vô hạn, `try_reserve` luôn `Granted`.
    Atlas,
    /// Loại khác: chỉ ghi nhận như [`CacheKind::Atlas`]. Cache cần hạn mức phải có hàng riêng.
    Other,
}

impl CacheKind {
    /// Mọi loại, theo thứ tự cố định (thứ tự của [`MemoryStats::kinds`]).
    pub const ALL: [Self; KIND_COUNT] = [
        Self::UiLayout,
        Self::DisplayList,
        Self::TextLayout,
        Self::GpuLayer,
        Self::Atlas,
        Self::Other,
    ];

    const fn index(self) -> usize {
        match self {
            Self::UiLayout => 0,
            Self::DisplayList => 1,
            Self::TextLayout => 2,
            Self::GpuLayer => 3,
            Self::Atlas => 4,
            Self::Other => 5,
        }
    }
}

/// Mức áp lực bộ nhớ. Engine đổi mức và phát `PlatformEvent::MemoryPressure` để UI cắt cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum MemoryPressure {
    /// Bình thường: hạn mức theo hồ sơ.
    #[default]
    Normal,
    /// Cửa sổ bị che (`Occluded`) hoặc thu nhỏ liên tục đủ lâu ("ẩn lâu", 30 giây): hạn mức tạm hạ
    /// về hàng `LowMemory` và hạn mức [`CacheKind::GpuLayer`] về 0 (ADR 0017 Q8).
    Hidden,
    /// Hệ thống thiếu bộ nhớ: hạn mức tạm hạ về hàng `LowMemory` (GPU Layer giữ mức `LowMemory`).
    Low,
}

/// Hạn mức của loại `kind` dưới hồ sơ `profile`, chưa tính áp lực. `None` là vô hạn (chỉ ghi nhận).
const fn profile_limit(kind: CacheKind, profile: MemoryProfile) -> Option<u64> {
    let (low, balanced, performance) = match kind {
        CacheKind::UiLayout => (4, 8, 16),
        CacheKind::DisplayList => (4, 16, 32),
        // QĐ-13: hàng 8/16/32 MiB chỉ có hiệu lực sau khi có số đo; trước đó 32 MiB ở mọi hồ sơ.
        CacheKind::TextLayout => return Some(TEXT_LAYOUT_INTERIM_LIMIT),
        CacheKind::GpuLayer => (16, 64, 128),
        CacheKind::Atlas | CacheKind::Other => return None,
    };
    Some(
        MIB * match profile {
            MemoryProfile::LowMemory => low,
            MemoryProfile::Balanced => balanced,
            MemoryProfile::Performance => performance,
        },
    )
}

/// Hạn mức loại `L_k` của `kind` dưới hồ sơ `profile` và mức áp lực `pressure` (byte); `None` là vô
/// hạn ([`CacheKind::Atlas`], [`CacheKind::Other`]).
///
/// | Loại | LowMemory | Balanced (mặc định) | Performance |
/// |---|---|---|---|
/// | `UiLayout` | 4 MiB | 8 MiB | 16 MiB |
/// | `DisplayList` | 4 MiB | 16 MiB | 32 MiB |
/// | `TextLayout` | 32 MiB | 32 MiB | 32 MiB |
/// | `GpuLayer` | 16 MiB | 64 MiB | 128 MiB |
/// | `Atlas`, `Other` | vô hạn | vô hạn | vô hạn |
///
/// `TextLayout` giữ [`TEXT_LAYOUT_INTERIM_LIMIT`] tới khi QĐ-13 xong. Áp lực [`MemoryPressure::Low`]
/// lấy mức nhỏ hơn giữa hồ sơ và `LowMemory`; [`MemoryPressure::Hidden`] cũng vậy, cộng `GpuLayer`
/// về 0.
///
/// ```
/// use macon_engine::memory::{CacheKind, MemoryPressure, MemoryProfile, limit_for};
///
/// let gpu = limit_for(CacheKind::GpuLayer, MemoryProfile::Performance, MemoryPressure::Normal);
/// assert_eq!(gpu, Some(128 << 20));
/// let hidden = limit_for(CacheKind::GpuLayer, MemoryProfile::Performance, MemoryPressure::Hidden);
/// assert_eq!(hidden, Some(0));
/// let low = limit_for(CacheKind::DisplayList, MemoryProfile::Performance, MemoryPressure::Low);
/// assert_eq!(low, Some(4 << 20));
/// assert_eq!(limit_for(CacheKind::Atlas, MemoryProfile::LowMemory, MemoryPressure::Hidden), None);
/// ```
pub const fn limit_for(
    kind: CacheKind,
    profile: MemoryProfile,
    pressure: MemoryPressure,
) -> Option<u64> {
    let Some(normal) = profile_limit(kind, profile) else {
        return None;
    };
    let Some(low) = profile_limit(kind, MemoryProfile::LowMemory) else {
        return Some(normal);
    };
    let lowered = if normal < low { normal } else { low };
    match pressure {
        MemoryPressure::Normal => Some(normal),
        MemoryPressure::Low => Some(lowered),
        MemoryPressure::Hidden => {
            if matches!(kind, CacheKind::GpuLayer) {
                Some(0)
            } else {
                Some(lowered)
            }
        }
    }
}

/// Mô tả một cache khi đăng ký. Khoá định danh là cặp `(name, instance)`.
///
/// `#[non_exhaustive]`: ngoài crate dựng bằng [`CacheDesc::new`] và các hàm `with_*`.
///
/// ```
/// use macon_engine::memory::{CacheDesc, CacheKind};
///
/// let desc = CacheDesc::new("ui.tab", CacheKind::UiLayout)
///     .with_instance(7)
///     .with_weight(0)
///     .with_min_bytes(1 << 20);
/// assert_eq!((desc.instance, desc.weight, desc.min_bytes), (7, 1, 1 << 20));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CacheDesc {
    /// Tên ổn định của cache (vd. `"ui.layout"`).
    pub name: &'static str,
    /// Bản thể do chủ cache chọn TƯỜNG MINH (id cửa sổ, id tab...), mặc định 0.
    pub instance: u64,
    /// Loại cache.
    pub kind: CacheKind,
    /// Trọng số khi chia hạn mức trong loại, ≥ 1 (mặc định 1).
    pub weight: u32,
    /// Sàn hạn mức (byte), mặc định 0.
    pub min_bytes: u64,
}

impl CacheDesc {
    /// Mô tả với `instance = 0`, `weight = 1`, `min_bytes = 0`.
    pub const fn new(name: &'static str, kind: CacheKind) -> Self {
        Self {
            name,
            instance: 0,
            kind,
            weight: 1,
            min_bytes: 0,
        }
    }

    /// Đổi bản thể.
    #[must_use]
    pub const fn with_instance(mut self, instance: u64) -> Self {
        self.instance = instance;
        self
    }

    /// Đổi trọng số; 0 được nâng thành 1.
    #[must_use]
    pub const fn with_weight(mut self, weight: u32) -> Self {
        self.weight = if weight == 0 { 1 } else { weight };
        self
    }

    /// Đổi sàn hạn mức (byte).
    #[must_use]
    pub const fn with_min_bytes(mut self, bytes: u64) -> Self {
        self.min_bytes = bytes;
        self
    }
}

/// Tay cầm của MỘT cache đã đăng ký. Chủ cache giữ duy nhất một handle và không đưa ra ngoài; hủy
/// bằng [`MemoryLedger::unregister_cache`] (tiêu thụ handle; nhầm sổ thì handle được trả lại trong
/// `Err`). Drop mà không hủy thì sổ quét ra ở
/// lần [`MemoryLedger::sweep_orphans`] kế tiếp (đường cửa sổ và headless quét đầu mỗi sự kiện), trả
/// byte về loại và tăng [`MemoryStats::caches_orphaned`].
///
/// Bên trong: mã sổ, slot, thế hệ của slot và một `Arc<()>` "còn sống" (sổ giữ `Weak`). Handle của
/// sổ khác hoặc thế hệ cũ không đổi gì trong sổ và tăng [`MemoryStats::invalid_handle_uses`].
///
/// KHÔNG `Clone`, KHÔNG `Copy`:
///
/// ```compile_fail,E0599
/// use macon_engine::memory::{CacheDesc, CacheKind, MemoryLedger};
///
/// let mut ledger = MemoryLedger::new();
/// let handle = ledger.register_cache(CacheDesc::new("a", CacheKind::Other)).unwrap();
/// let _second = handle.clone();
/// ```
#[derive(Debug)]
pub struct CacheHandle {
    ledger: u64,
    slot: u32,
    generation: u32,
    _alive: Arc<()>,
}

/// Tiền tố tên dành cho cache của engine (`"macon.text_layout"`, `"macon.viewport_pool"`...): app
/// không đăng ký được tên bắt đầu bằng tiền tố này, kể cả khi cache của engine chưa đăng ký (bộ vẽ
/// tạo lười), nên engine luôn đăng ký được cache của nó.
const ENGINE_PREFIX: &str = "macon.";

/// Lỗi đăng ký cache.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CacheError {
    /// Cặp `(name, instance)` đang có cache sống trong sổ này.
    DuplicateName {
        /// Tên bị trùng.
        name: &'static str,
        /// Bản thể bị trùng.
        instance: u64,
    },
    /// Tên bắt đầu bằng `"macon."`: dành cho cache của engine.
    ReservedName {
        /// Tên bị từ chối.
        name: &'static str,
    },
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateName { name, instance } => {
                write!(
                    f,
                    "cache `{name}` instance {instance} is already registered"
                )
            }
            Self::ReservedName { name } => {
                write!(
                    f,
                    "cache name `{name}` uses the `{ENGINE_PREFIX}` prefix reserved for the engine"
                )
            }
        }
    }
}

impl std::error::Error for CacheError {}

/// Kết quả của [`MemoryLedger::try_reserve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reservation {
    /// Được cấp: byte đã cộng vào phần giữ của cache.
    Granted,
    /// Bị từ chối, không đổi gì. Chủ cache trả ít nhất `shortfall` byte (đuổi mục của mình) rồi hỏi
    /// lại một lần.
    Denied {
        /// Số byte còn thiếu.
        shortfall: u64,
    },
}

impl Reservation {
    /// `true` nếu được cấp.
    pub const fn is_granted(self) -> bool {
        matches!(self, Self::Granted)
    }
}

/// Số liệu một cache sống.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CacheStats {
    /// Tên lúc đăng ký.
    pub name: &'static str,
    /// Bản thể lúc đăng ký.
    pub instance: u64,
    /// Loại.
    pub kind: CacheKind,
    /// Trọng số hiện tại.
    pub weight: u32,
    /// Sàn hạn mức.
    pub min_bytes: u64,
    /// Byte đang giữ theo sổ (đã đặt trước, kể cả phần chưa dùng, hoặc số đối chiếu gần nhất).
    pub held: u64,
    /// Hạn mức `q_i` hiện tại; `u64::MAX` nếu loại vô hạn.
    pub quota: u64,
    /// Số mục theo lần đối chiếu gần nhất.
    pub entries: u64,
    /// Số lần `try_reserve` bị từ chối (cộng dồn).
    pub reserve_denied: u64,
    /// Số lần `report_cache` báo vượt hạn mức (cộng dồn).
    pub over_quota_reports: u64,
}

/// Số liệu một loại cache.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct KindStats {
    /// Loại.
    pub kind: CacheKind,
    /// Hạn mức loại `L_k` sau áp lực; `None` là vô hạn.
    pub limit: Option<u64>,
    /// Tổng byte đang giữ `H_k` của mọi cache sống cùng loại.
    pub held: u64,
    /// Số cache sống của loại.
    pub caches: usize,
    /// Tổng sàn vượt `L_k`: hạn mức đã co theo tỉ lệ sàn (QĐ-12.2).
    pub floors_unmet: bool,
}

/// Ảnh chụp sổ cái. `#[non_exhaustive]`: ngoài crate lấy từ [`MemoryLedger::memory_stats`] hoặc
/// `Context::memory_stats`, không dựng bằng literal.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct MemoryStats {
    /// Hồ sơ hiện tại.
    pub profile: MemoryProfile,
    /// Mức áp lực hiện tại.
    pub pressure: MemoryPressure,
    /// Mọi cache sống, theo thứ tự slot.
    pub caches: Vec<CacheStats>,
    /// Mọi loại, theo thứ tự [`CacheKind::ALL`].
    pub kinds: Vec<KindStats>,
    /// Số cache bị drop mà không hủy, đã được quét (cộng dồn; dấu hiệu bug của chủ cache).
    pub caches_orphaned: u64,
    /// Số lần dùng handle không hợp lệ (sổ khác hoặc thế hệ cũ; cộng dồn).
    pub invalid_handle_uses: u64,
    /// Số khung bộ vẽ của engine đi đường vẽ thẳng vì không cấp được render target bền vững `R` (trần cứng
    /// hoặc hạn mức `GpuLayer` từ chối, kể cả sau khi đuổi và hỏi lại; ADR 0017 QĐ-12.3 bước 3). Cộng dồn
    /// mọi bộ vẽ gắn sổ này.
    pub direct_no_budget_frames: u64,
}

impl MemoryStats {
    /// Số liệu của cache `(name, instance)` nếu đang sống.
    pub fn cache(&self, name: &str, instance: u64) -> Option<&CacheStats> {
        self.caches
            .iter()
            .find(|c| c.name == name && c.instance == instance)
    }

    /// Số liệu của loại `kind`.
    pub fn kind(&self, kind: CacheKind) -> Option<&KindStats> {
        self.kinds.iter().find(|k| k.kind == kind)
    }
}

/// Một cache sống trong sổ.
#[derive(Debug)]
struct Entry {
    name: &'static str,
    instance: u64,
    kind: CacheKind,
    weight: u32,
    min_bytes: u64,
    alive: Weak<()>,
    held: u64,
    quota: u64,
    entries: u64,
    reserve_denied: u64,
    over_quota_reports: u64,
}

/// Một slot: thế hệ tăng mỗi lần slot được giải phóng.
#[derive(Debug, Default)]
struct Slot {
    generation: u32,
    entry: Option<Entry>,
}

/// Trạng thái theo loại.
#[derive(Debug, Clone, Copy, Default)]
struct KindState {
    limit: Option<u64>,
    held: u64,
    caches: usize,
    floors_unmet: bool,
}

/// Toàn bộ trạng thái của một sổ.
#[derive(Debug)]
struct State {
    id: u64,
    profile: MemoryProfile,
    pressure: MemoryPressure,
    slots: Vec<Slot>,
    free: Vec<u32>,
    kinds: [KindState; KIND_COUNT],
    caches_orphaned: u64,
    invalid_handle_uses: u64,
    direct_no_budget_frames: u64,
}

impl State {
    fn new(profile: MemoryProfile) -> Self {
        let mut state = Self {
            id: NEXT_LEDGER_ID.fetch_add(1, Ordering::Relaxed),
            profile,
            pressure: MemoryPressure::Normal,
            slots: Vec::new(),
            free: Vec::new(),
            kinds: [KindState::default(); KIND_COUNT],
            caches_orphaned: 0,
            invalid_handle_uses: 0,
            direct_no_budget_frames: 0,
        };
        state.apply_limits();
        state
    }

    /// Chỉ số slot của `cache` nếu handle thuộc sổ này, đúng thế hệ và còn sống. O(1).
    fn index(&self, cache: &CacheHandle) -> Option<usize> {
        let index = cache.slot as usize;
        let slot = self.slots.get(index)?;
        (cache.ledger == self.id && slot.generation == cache.generation && slot.entry.is_some())
            .then_some(index)
    }

    /// Như `index` nhưng đếm một lần dùng sai khi không hợp lệ.
    fn checked(&mut self, cache: &CacheHandle) -> Option<usize> {
        let index = self.index(cache);
        if index.is_none() {
            self.invalid_handle_uses += 1;
        }
        index
    }

    fn register(&mut self, desc: CacheDesc) -> Result<CacheHandle, CacheError> {
        // Cache bị drop mà chưa hủy không được chặn đăng ký lại cùng tên.
        self.sweep();
        let taken = self
            .slots
            .iter()
            .filter_map(|s| s.entry.as_ref())
            .any(|e| e.name == desc.name && e.instance == desc.instance);
        if taken {
            return Err(CacheError::DuplicateName {
                name: desc.name,
                instance: desc.instance,
            });
        }
        let alive = Arc::new(());
        let entry = Entry {
            name: desc.name,
            instance: desc.instance,
            kind: desc.kind,
            weight: desc.weight.max(1),
            min_bytes: desc.min_bytes,
            alive: Arc::downgrade(&alive),
            held: 0,
            quota: 0,
            entries: 0,
            reserve_denied: 0,
            over_quota_reports: 0,
        };
        let slot = match self.free.pop() {
            Some(slot) => slot,
            None => {
                self.slots.push(Slot::default());
                u32::try_from(self.slots.len() - 1).expect("số slot vừa u32")
            }
        };
        let target = &mut self.slots[slot as usize];
        target.entry = Some(entry);
        let generation = target.generation;
        self.kinds[desc.kind.index()].caches += 1;
        self.recompute(desc.kind);
        Ok(CacheHandle {
            ledger: self.id,
            slot,
            generation,
            _alive: alive,
        })
    }

    /// Gỡ slot `index` (đang sống): trả byte về loại, tăng thế hệ, chia lại hạn mức.
    fn remove(&mut self, index: usize) {
        let slot = &mut self.slots[index];
        let Some(entry) = slot.entry.take() else {
            return;
        };
        slot.generation = slot.generation.wrapping_add(1);
        let kind = &mut self.kinds[entry.kind.index()];
        kind.held = kind.held.saturating_sub(entry.held);
        kind.caches -= 1;
        self.free
            .push(u32::try_from(index).expect("số slot vừa u32"));
        self.recompute(entry.kind);
    }

    fn unregister(&mut self, cache: &CacheHandle) {
        if let Some(index) = self.checked(cache) {
            self.remove(index);
        }
    }

    /// Gỡ mọi cache có handle đã bị drop. Trả số cache đã gỡ. O(số slot).
    fn sweep(&mut self) -> usize {
        let mut removed = 0;
        for index in 0..self.slots.len() {
            let orphan = self.slots[index]
                .entry
                .as_ref()
                .is_some_and(|e| e.alive.strong_count() == 0);
            if orphan {
                self.remove(index);
                removed += 1;
            }
        }
        self.caches_orphaned += removed as u64;
        removed
    }

    /// Đổi sàn hạn mức và chia lại hạn mức trong loại (API nội bộ cho cache của engine, QĐ-12.2: `R` khai
    /// `min_bytes = bytes(R)`).
    fn set_min_bytes(&mut self, cache: &CacheHandle, bytes: u64) {
        if let Some(index) = self.checked(cache)
            && let Some(entry) = self.slots[index].entry.as_mut()
            && entry.min_bytes != bytes
        {
            entry.min_bytes = bytes;
            let kind = entry.kind;
            self.recompute(kind);
        }
    }

    fn set_weight(&mut self, cache: &CacheHandle, weight: u32) {
        if let Some(index) = self.checked(cache)
            && let Some(entry) = self.slots[index].entry.as_mut()
        {
            entry.weight = weight.max(1);
            let kind = entry.kind;
            self.recompute(kind);
        }
    }

    /// Phần thiếu (I1) nếu cache ở ô `index` cộng thêm `bytes`: 0 thì được cấp. `None` nếu ô không có
    /// cache. Không đổi gì: một phép tính duy nhất cho [`State::try_reserve`] và
    /// [`State::would_grant`].
    fn shortfall_at(&self, index: usize, bytes: u64) -> Option<u128> {
        let entry = self.slots[index].entry.as_ref()?;
        let kind = &self.kinds[entry.kind.index()];
        let Some(limit) = kind.limit else {
            return Some(0);
        };
        let over = |held: u64, cap: u64| {
            (u128::from(held) + u128::from(bytes)).saturating_sub(u128::from(cap))
        };
        Some(over(entry.held, entry.quota).max(over(kind.held, limit)))
    }

    /// Kiểm (I1) và cộng byte nếu được. O(1), không cấp phát.
    fn try_reserve(&mut self, cache: &CacheHandle, bytes: u64) -> Reservation {
        let Some(index) = self.checked(cache) else {
            return Reservation::Denied { shortfall: bytes };
        };
        let Some(shortfall) = self.shortfall_at(index, bytes) else {
            return Reservation::Denied { shortfall: bytes };
        };
        let Some(entry) = self.slots[index].entry.as_mut() else {
            return Reservation::Denied { shortfall: bytes };
        };
        if shortfall > 0 {
            entry.reserve_denied += 1;
            return Reservation::Denied {
                shortfall: u64::try_from(shortfall).unwrap_or(u64::MAX),
            };
        }
        entry.held = entry.held.saturating_add(bytes);
        let kind = &mut self.kinds[entry.kind.index()];
        kind.held = kind.held.saturating_add(bytes);
        Reservation::Granted
    }

    /// `try_reserve(cache, bytes)` lúc này có cấp không. Không đổi gì, không đếm (kể cả
    /// `reserve_denied` và `invalid_handle_uses`). Handle không hợp lệ ⇒ `false`.
    // Người gọi duy nhất là sổ tài nguyên, chưa nối ngoài test tới WP-T2 (`changes/WP-T1.md` mục 1).
    #[cfg_attr(not(test), allow(dead_code))]
    fn would_grant(&self, cache: &CacheHandle, bytes: u64) -> bool {
        self.index(cache)
            .and_then(|index| self.shortfall_at(index, bytes))
            == Some(0)
    }

    fn release(&mut self, cache: &CacheHandle, bytes: u64) {
        if let Some(index) = self.checked(cache)
            && let Some(entry) = self.slots[index].entry.as_mut()
        {
            let returned = bytes.min(entry.held);
            entry.held -= returned;
            let kind = &mut self.kinds[entry.kind.index()];
            kind.held = kind.held.saturating_sub(returned);
        }
    }

    fn report(&mut self, cache: &CacheHandle, bytes: u64, entries: u64) {
        if let Some(index) = self.checked(cache)
            && let Some(entry) = self.slots[index].entry.as_mut()
        {
            let kind = &mut self.kinds[entry.kind.index()];
            kind.held = kind.held.saturating_sub(entry.held).saturating_add(bytes);
            entry.held = bytes;
            entry.entries = entries;
            if bytes > entry.quota {
                entry.over_quota_reports += 1;
            }
        }
    }

    fn quota(&self, cache: &CacheHandle) -> u64 {
        self.index(cache)
            .and_then(|i| self.slots[i].entry.as_ref())
            .map_or(0, |e| e.quota)
    }

    /// Đặt lại `L_k` của mọi loại theo hồ sơ và áp lực hiện tại, rồi chia lại hạn mức.
    fn apply_limits(&mut self) {
        for kind in CacheKind::ALL {
            self.kinds[kind.index()].limit = limit_for(kind, self.profile, self.pressure);
            self.recompute(kind);
        }
    }

    /// Chia `L_k` cho các cache sống của `kind` theo QĐ-12.2 (số nguyên, trung gian `u128`).
    /// O(số slot).
    fn recompute(&mut self, kind: CacheKind) {
        let k = kind.index();
        let Some(limit) = self.kinds[k].limit else {
            self.kinds[k].floors_unmet = false;
            for entry in self.slots.iter_mut().filter_map(|s| s.entry.as_mut()) {
                if entry.kind == kind {
                    entry.quota = u64::MAX;
                }
            }
            return;
        };
        let (mut floors, mut weights) = (0_u128, 0_u128);
        for entry in self.slots.iter().filter_map(|s| s.entry.as_ref()) {
            if entry.kind == kind {
                floors += u128::from(entry.min_bytes);
                weights += u128::from(entry.weight);
            }
        }
        let limit = u128::from(limit);
        let unmet = floors > limit;
        self.kinds[k].floors_unmet = unmet;
        for entry in self.slots.iter_mut().filter_map(|s| s.entry.as_mut()) {
            if entry.kind != kind {
                continue;
            }
            let quota = if unmet {
                limit * u128::from(entry.min_bytes) / floors
            } else {
                u128::from(entry.min_bytes)
                    + (limit - floors) * u128::from(entry.weight) / weights.max(1)
            };
            // q_i ≤ L_k ≤ u64::MAX.
            entry.quota = u64::try_from(quota).unwrap_or(u64::MAX);
        }
    }

    fn stats(&self) -> MemoryStats {
        MemoryStats {
            profile: self.profile,
            pressure: self.pressure,
            caches: self
                .slots
                .iter()
                .filter_map(|s| s.entry.as_ref())
                .map(|e| CacheStats {
                    name: e.name,
                    instance: e.instance,
                    kind: e.kind,
                    weight: e.weight,
                    min_bytes: e.min_bytes,
                    held: e.held,
                    quota: e.quota,
                    entries: e.entries,
                    reserve_denied: e.reserve_denied,
                    over_quota_reports: e.over_quota_reports,
                })
                .collect(),
            kinds: CacheKind::ALL
                .iter()
                .map(|&kind| {
                    let state = self.kinds[kind.index()];
                    KindStats {
                        kind,
                        limit: state.limit,
                        held: state.held,
                        caches: state.caches,
                        floors_unmet: state.floors_unmet,
                    }
                })
                .collect(),
            caches_orphaned: self.caches_orphaned,
            invalid_handle_uses: self.invalid_handle_uses,
            direct_no_budget_frames: self.direct_no_budget_frames,
        }
    }
}

/// Sổ cái bộ nhớ cache (QĐ-12). Đường cửa sổ và headless mỗi runner giữ một sổ và đưa vào
/// `Context` (cache chữ và pool viewport của engine đăng ký vào chính sổ đó); `OffscreenRenderer`
/// dùng độc lập giữ sổ riêng với hồ sơ mặc định. Dựng tay ([`MemoryLedger::new`]) để test hay cho
/// host giả của UI.
///
/// Chi phí: [`try_reserve`](Self::try_reserve), [`release`](Self::release),
/// [`report_cache`](Self::report_cache) và [`cache_quota`](Self::cache_quota) là O(1) và không cấp
/// phát. Đăng ký, hủy, đổi trọng số, đổi hồ sơ và đổi áp lực chia lại hạn mức, O(số cache).
///
/// Tất định: không phụ thuộc thời gian hay địa chỉ bộ nhớ.
pub struct MemoryLedger {
    shared: Arc<Mutex<State>>,
}

impl fmt::Debug for MemoryLedger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state();
        f.debug_struct("MemoryLedger")
            .field("profile", &state.profile)
            .field("pressure", &state.pressure)
            .field(
                "caches",
                &state.slots.iter().filter(|s| s.entry.is_some()).count(),
            )
            .finish_non_exhaustive()
    }
}

impl Default for MemoryLedger {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryLedger {
    /// Sổ rỗng, hồ sơ [`MemoryProfile::Balanced`], áp lực [`MemoryPressure::Normal`].
    pub fn new() -> Self {
        Self::with_profile(MemoryProfile::default())
    }

    /// Sổ rỗng với hồ sơ `profile`.
    pub fn with_profile(profile: MemoryProfile) -> Self {
        Self {
            shared: Arc::new(Mutex::new(State::new(profile))),
        }
    }

    /// Một tay cầm khác tới CÙNG sổ (cache của engine giữ để tự đặt trước/trả byte).
    pub(crate) fn share(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Đăng ký một cache. Trùng `(name, instance)` với cache đang sống thì
    /// `Err(CacheError::DuplicateName)`; tên bắt đầu bằng `"macon."` (dành cho cache của engine, kể
    /// cả khi cache đó chưa đăng ký) thì `Err(CacheError::ReservedName)`. Thêm cache làm hạn mức của
    /// các cache cùng loại giảm ngay (QĐ-12.2); cache nào giữ quá hạn mức mới bị từ chối đặt trước
    /// cho tới khi tự trả về dưới mức.
    ///
    /// ```
    /// use macon_engine::memory::{CacheDesc, CacheError, CacheKind, MemoryLedger};
    ///
    /// let mut ledger = MemoryLedger::new();
    /// let a = ledger.register_cache(CacheDesc::new("tab", CacheKind::UiLayout)).unwrap();
    /// assert!(matches!(
    ///     ledger.register_cache(CacheDesc::new("tab", CacheKind::UiLayout)),
    ///     Err(CacheError::DuplicateName { name: "tab", instance: 0 })
    /// ));
    /// assert!(matches!(
    ///     ledger.register_cache(CacheDesc::new("macon.viewport_pool", CacheKind::GpuLayer)),
    ///     Err(CacheError::ReservedName { name: "macon.viewport_pool" })
    /// ));
    /// let b = ledger
    ///     .register_cache(CacheDesc::new("tab", CacheKind::UiLayout).with_instance(1))
    ///     .unwrap();
    /// assert_eq!(ledger.cache_quota(&a), 4 << 20); // 8 MiB chia đôi
    /// ledger.unregister_cache(b).unwrap();
    /// assert_eq!(ledger.cache_quota(&a), 8 << 20);
    /// # ledger.unregister_cache(a).unwrap();
    /// ```
    pub fn register_cache(&mut self, desc: CacheDesc) -> Result<CacheHandle, CacheError> {
        // Cache của engine đăng ký qua `CacheLink::register`, không qua đây.
        if desc.name.starts_with(ENGINE_PREFIX) {
            return Err(CacheError::ReservedName { name: desc.name });
        }
        self.state().register(desc)
    }

    /// Hủy cache (tiêu thụ handle): byte của nó trả về loại ngay và hạn mức trong loại được chia lại.
    ///
    /// Handle không hợp lệ ở sổ này (của sổ khác, hoặc thế hệ cũ) thì không đổi gì, tăng
    /// [`MemoryStats::invalid_handle_uses`] và trả lại NGUYÊN handle trong `Err`: cache ở sổ gốc
    /// vẫn đăng ký (chủ cache hủy đúng sổ sau). Bỏ handle trả lại thì như drop handle: sổ gốc quét
    /// nó ra ở lần [`MemoryLedger::sweep_orphans`] kế tiếp.
    ///
    /// ```
    /// use macon_engine::memory::{CacheDesc, CacheKind, MemoryLedger};
    ///
    /// let mut mine = MemoryLedger::new();
    /// let mut other = MemoryLedger::new();
    /// let cache = other.register_cache(CacheDesc::new("rows", CacheKind::Other)).unwrap();
    /// let cache = mine.unregister_cache(cache).unwrap_err(); // nhầm sổ: trả lại handle
    /// assert_eq!(other.sweep_orphans(), 0);
    /// other.unregister_cache(cache).unwrap();
    /// ```
    pub fn unregister_cache(&mut self, cache: CacheHandle) -> Result<(), CacheHandle> {
        let mut state = self.state();
        match state.checked(&cache) {
            Some(index) => {
                state.remove(index);
                Ok(())
            }
            None => Err(cache),
        }
    }

    /// Đổi trọng số (0 thành 1) và chia lại hạn mức trong loại.
    pub fn set_cache_weight(&mut self, cache: &CacheHandle, weight: u32) {
        self.state().set_weight(cache, weight);
    }

    /// Đặt trước `bytes` byte cho `cache`, gọi TRƯỚC khi làm tăng bộ nhớ giữ lại. `Granted` khi
    /// `held + bytes ≤ quota` VÀ tổng loại `H_k + bytes ≤ L_k` (loại vô hạn luôn `Granted`); ngược lại
    /// `Denied { shortfall }`, không đổi gì và tăng [`CacheStats::reserve_denied`]. Handle không hợp
    /// lệ: `Denied { shortfall: bytes }` và tăng [`MemoryStats::invalid_handle_uses`]. Không panic.
    ///
    /// Byte đã đặt mà chưa dùng vẫn tính vào phần giữ: chủ cache được đặt trước theo khối.
    pub fn try_reserve(&mut self, cache: &CacheHandle, bytes: u64) -> Reservation {
        self.state().try_reserve(cache, bytes)
    }

    /// Trả `bytes` byte (khi đuổi hoặc thu nhỏ); tối đa bằng phần đang giữ.
    pub fn release(&mut self, cache: &CacheHandle, bytes: u64) {
        self.state().release(cache, bytes);
    }

    /// Đối chiếu số thật: phần giữ của `cache` đặt bằng `bytes`, số mục bằng `entries`. Vượt hạn mức
    /// thì tăng [`CacheStats::over_quota_reports`] (sai số của bộ đếm lúc đặt trước, QĐ-12.4 (I3)).
    pub fn report_cache(&mut self, cache: &CacheHandle, bytes: u64, entries: u64) {
        self.state().report(cache, bytes, entries);
    }

    /// Hạn mức `q_i` hiện tại của `cache`; `u64::MAX` nếu loại vô hạn, 0 nếu handle không hợp lệ.
    pub fn cache_quota(&self, cache: &CacheHandle) -> u64 {
        self.state().quota(cache)
    }

    /// Hồ sơ hiện tại.
    pub fn memory_profile(&self) -> MemoryProfile {
        self.state().profile
    }

    /// Đổi hồ sơ, có hiệu lực ngay trong sổ: hạn mức loại và hạn mức từng cache tính lại. Hạn mức
    /// giảm thì phần vượt `H_k − L_k` không lớn hơn mức giảm và không tăng thêm (QĐ-12.4 (I2)) cho tới
    /// khi các chủ cache tự đuổi.
    pub fn set_memory_profile(&mut self, profile: MemoryProfile) {
        let mut state = self.state();
        if state.profile != profile {
            state.profile = profile;
            state.apply_limits();
        }
    }

    /// Mức áp lực hiện tại.
    pub fn memory_pressure(&self) -> MemoryPressure {
        self.state().pressure
    }

    /// Đổi mức áp lực, có hiệu lực ngay như [`set_memory_profile`](Self::set_memory_profile). Runner
    /// của engine tự gọi khi cửa sổ bị che/thu nhỏ; host giả của UI gọi tay.
    pub fn set_memory_pressure(&mut self, pressure: MemoryPressure) {
        let mut state = self.state();
        if state.pressure != pressure {
            state.pressure = pressure;
            state.apply_limits();
        }
    }

    /// Hạn mức loại `L_k` hiện tại của `kind`; `None` là vô hạn.
    pub fn kind_limit(&self, kind: CacheKind) -> Option<u64> {
        self.state().kinds[kind.index()].limit
    }

    /// Gỡ mọi cache có handle đã bị drop mà chưa hủy (xử lý như hủy) và trả số cache đã gỡ. Runner
    /// của engine gọi đầu mỗi lần phát sự kiện.
    pub fn sweep_orphans(&mut self) -> usize {
        self.state().sweep()
    }

    /// Ảnh chụp số liệu (cấp phát; không dùng trên đường nóng).
    pub fn memory_stats(&self) -> MemoryStats {
        self.state().stats()
    }
}

/// Liên kết của một cache CỦA ENGINE với sổ: giữ một tay cầm tới sổ và handle; drop thì hủy đăng
/// ký (không bị tính là mồ côi).
pub(crate) struct CacheLink {
    ledger: MemoryLedger,
    handle: Option<CacheHandle>,
}

impl CacheLink {
    /// Đăng ký `desc` vào `ledger`.
    pub(crate) fn register(ledger: &MemoryLedger, desc: CacheDesc) -> Result<Self, CacheError> {
        let ledger = ledger.share();
        let handle = ledger.state().register(desc)?;
        Ok(Self {
            ledger,
            handle: Some(handle),
        })
    }

    fn with<T>(&self, default: T, f: impl FnOnce(&mut State, &CacheHandle) -> T) -> T {
        match &self.handle {
            Some(handle) => f(&mut self.ledger.state(), handle),
            None => default,
        }
    }

    pub(crate) fn try_reserve(&self, bytes: u64) -> Reservation {
        self.with(Reservation::Denied { shortfall: bytes }, |s, h| {
            s.try_reserve(h, bytes)
        })
    }

    /// [`try_reserve`](Self::try_reserve)`(bytes)` lúc này có cấp không, bằng **cùng** phép tính
    /// (hạn mức của cache và trần của loại), không đổi gì và không đếm. Liên kết đã huỷ ⇒ `false`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn would_grant(&self, bytes: u64) -> bool {
        match &self.handle {
            Some(handle) => self.ledger.state().would_grant(handle, bytes),
            None => false,
        }
    }

    pub(crate) fn release(&self, bytes: u64) {
        if bytes > 0 {
            self.with((), |s, h| s.release(h, bytes));
        }
    }

    pub(crate) fn report(&self, bytes: u64, entries: u64) {
        self.with((), |s, h| s.report(h, bytes, entries));
    }

    pub(crate) fn quota(&self) -> u64 {
        self.with(0, |s, h| s.quota(h))
    }

    /// Đổi sàn hạn mức của cache (chia lại hạn mức trong loại).
    pub(crate) fn set_min_bytes(&self, bytes: u64) {
        self.with((), |s, h| s.set_min_bytes(h, bytes));
    }

    /// Đếm một khung đi đường vẽ thẳng vì không cấp được `R` ([`MemoryStats::direct_no_budget_frames`]).
    pub(crate) fn note_direct_no_budget(&self) {
        self.with((), |s, _| {
            s.direct_no_budget_frames = s.direct_no_budget_frames.saturating_add(1);
        });
    }

    /// Byte đang giữ theo sổ (chỉ test).
    #[cfg(test)]
    pub(crate) fn held(&self) -> u64 {
        self.with(0, |s, h| {
            s.index(h)
                .and_then(|i| s.slots[i].entry.as_ref())
                .map_or(0, |e| e.held)
        })
    }

    /// Ép hạn mức của cache và trần của loại nó (chỉ test; giữ tới lần chia hạn mức kế tiếp). Trần 0 từ chối mọi lần đặt
    /// trước mà không đổi hạn mức.
    #[cfg(test)]
    pub(crate) fn force_quota(&self, quota: u64, kind_limit: u64) {
        self.with((), |s, h| {
            if let Some(i) = s.index(h)
                && let Some(entry) = s.slots[i].entry.as_mut()
            {
                entry.quota = quota;
                s.kinds[entry.kind.index()].limit = Some(kind_limit);
            }
        });
    }
}

impl Drop for CacheLink {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            self.ledger.state().unregister(&handle);
        }
    }
}

#[cfg(test)]
mod tests;
