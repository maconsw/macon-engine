//! T-ledger (ADR 0015 mục 7): mô hình tham chiếu ngẫu nhiên (seed cố định, xorshift tự viết) chạy
//! song song với `ResourceLedger`, cộng các ca cố định.
//!
//! Mô hình viết từ ADR 0015 (QĐ-4, QĐ-5) và các bất biến của `changes/WP-T1.md`, **không** chép cấu
//! trúc của cài đặt: nó giữ **danh sách** mục sống, khoản Releasing, khoản AwaitingGpu và grant mở,
//! rồi tính mọi tổng bằng phép cộng lại từ đầu sau mỗi thao tác (không bộ đếm tăng dần, không bảng
//! tay cầm). Tiến độ GPU của mô hình là **một mốc đã báo cho mỗi thế hệ device** (`reported[e]`):
//! mục của device đã mất không chờ GPU; mục của device hiện tại chờ mốc của chính device đó. Cài
//! đặt thì bỏ callback muộn và đặt lại tiến độ khi mất device; hai cách phải cho cùng kết quả.
//! Tầng 3 dùng một `MemoryLedger` riêng của mô hình với các cache trùng tên: hai sổ nhận cùng chuỗi
//! lời gọi thì cho cùng `held` và cùng `reserve_denied`, nên mọi khác biệt ở cách gọi tầng 3 lộ ra.
//!
//! Bộ chạy còn đóng vai **chủ tài nguyên** và **GPU thật**: giữ danh sách đối tượng GPU (chủ còn
//! giữ, hoặc đã thả mà GPU chưa thật sự xong), các phiếu chưa nộp, và tiến độ **thật** của mỗi
//! device (`truth[e]`, luôn `≥` mốc đã báo). Sau **mọi** thao tác nó kiểm `used ≥ Σ byte đối tượng
//! còn sống` (Codex wp-t1-r1 #1, wp-t1-r2 #1, wp-t1-r3 #1 #2).
//!
//! Tiêm lỗi tại mọi điểm có thể thất bại (Codex wp-t1-r3, bảng ở `changes/WP-T1.md` mục 3.4): bảng
//! của sổ đầy (giới hạn ô ngẫu nhiên), lỗi cấp phát sau khi cấp (thả grant), từ chối ngân sách và
//! hạn mức mềm, mất device (chỉ số submit của device mới bắt đầu lại hoặc chạy tiếp), phiếu nộp nhầm
//! sổ, callback hoàn tất lộn xộn (muộn từ device cũ, không đơn điệu).

use std::collections::HashSet;

use super::*;
use crate::memory::{CacheDesc, CacheKind, MemoryLedger, MemoryPressure, MemoryProfile};

const MIB: u64 = 1 << 20;
const CACHE_NAME: &str = "macon.test_layer";

/// xorshift64* (seed cố định; không thêm dependency, ADR 0017 9.1 Q7).
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next() % n }
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

fn register(ledger: &MemoryLedger, instance: u64) -> CacheLink {
    CacheLink::register(
        ledger,
        CacheDesc::new(CACHE_NAME, CacheKind::GpuLayer).with_instance(instance),
    )
    .expect("register engine cache")
}

fn cache_held(ledger: &MemoryLedger, instance: u64) -> (u64, u64) {
    let stats = ledger.memory_stats();
    let cache = stats.cache(CACHE_NAME, instance).expect("cache");
    (cache.held, cache.reserve_denied)
}

#[derive(Clone)]
struct MEntry {
    id: ResourceId,
    kind: ResourceKind,
    cache: Option<usize>,
    /// Nhóm Tường minh (chỉ có nghĩa khi `cache` là `None`; không thì là nhóm Khung).
    explicit: bool,
    gpu: u64,
    last_used: u64,
    last_submit: u64,
    epoch: u64,
}

/// Khoản Releasing: chủ còn giữ đối tượng.
struct MReleasing {
    id: ResourceId,
    gpu: u64,
    last_submit: u64,
    epoch: u64,
}

/// Khoản AwaitingGpu: chủ đã thả, chờ GPU.
struct MAwaiting {
    gpu: u64,
    last_submit: u64,
    epoch: u64,
}

#[derive(Clone)]
struct MGrant {
    kind: ResourceKind,
    cache: Option<usize>,
    explicit: bool,
    gpu: u64,
    cpu: u64,
    tier3: u64,
    epoch: u64,
}

/// Cài đặt tham chiếu: ngắn, tuyến tính, tính lại mọi tổng từ danh sách.
struct Model {
    budget: ResourceBudget,
    next_budget: Option<ResourceBudget>,
    entries: Vec<MEntry>,
    releasing: Vec<MReleasing>,
    awaiting: Vec<MAwaiting>,
    grants: Vec<MGrant>,
    clock: u64,
    /// Mốc hoàn tất đã báo của từng thế hệ device; thế hệ hiện tại là phần tử cuối.
    reported: Vec<u64>,
    /// Số mục (sống + grant mở) tối đa của bảng sổ; vượt ⇒ `TableFull`.
    max_entries: usize,
    links: Vec<CacheLink>,
    evictions: u64,
    evicted: Vec<(ResourceId, ResourceKind, u64, EvictionStep)>,
}

impl Model {
    fn held(&self) -> u64 {
        self.entries.iter().map(|e| e.gpu).sum()
    }
    fn reserved(&self) -> u64 {
        self.grants.iter().map(|g| g.gpu).sum()
    }
    fn releasing_bytes(&self) -> u64 {
        self.releasing.iter().map(|r| r.gpu).sum()
    }
    fn pending_bytes(&self) -> u64 {
        self.releasing_bytes() + self.awaiting.iter().map(|a| a.gpu).sum::<u64>()
    }
    fn used(&self) -> u64 {
        self.held() + self.reserved() + self.pending_bytes()
    }
    fn epoch(&self) -> u64 {
        self.reported.len() as u64 - 1
    }

    /// ADR 0015 QĐ-5: GPU không còn chạm mục khi device của mục đã mất, hoặc device của mục đã báo
    /// xong submit cuối của mục.
    fn done(&self, epoch: u64, last_submit: u64) -> bool {
        epoch < self.epoch() || last_submit <= self.reported[epoch as usize]
    }

    /// Callback hoàn tất của device `epoch`, theo bất kỳ thứ tự nào.
    fn completed(&mut self, epoch: u64, submit: u64) {
        let mark = &mut self.reported[epoch as usize];
        *mark = (*mark).max(submit);
    }

    /// Live → Releasing.
    fn leave_live(&mut self, id: ResourceId, submit: u64) -> MEntry {
        let at = self.entries.iter().position(|e| e.id == id).expect("live");
        let e = self.entries.remove(at);
        self.releasing.push(MReleasing {
            id,
            gpu: e.gpu,
            last_submit: e.last_submit.max(submit),
            epoch: e.epoch,
        });
        if let Some(c) = e.cache {
            self.links[c].release(e.gpu);
        }
        e
    }

    fn evict(&mut self, id: ResourceId, step: EvictionStep) -> u64 {
        let e = self.leave_live(id, 0);
        self.evictions += 1;
        self.evicted.push((id, e.kind, e.gpu, step));
        e.gpu
    }

    /// Trả khoản AwaitingGpu mà GPU đã xong; khoản Releasing không bao giờ được trả ở đây.
    fn maintain(&mut self) {
        let done: Vec<bool> = self
            .awaiting
            .iter()
            .map(|a| self.done(a.epoch, a.last_submit))
            .collect();
        let mut done = done.into_iter();
        self.awaiting.retain(|_| !done.next().unwrap_or(false));
    }

    /// Chủ nộp phiếu của `id`: Releasing → AwaitingGpu. `false` nếu `id` không ở Releasing.
    fn confirm(&mut self, id: ResourceId) -> bool {
        match self.releasing.iter().position(|r| r.id == id) {
            Some(at) => {
                let r = self.releasing.remove(at);
                self.awaiting.push(MAwaiting {
                    gpu: r.gpu,
                    last_submit: r.last_submit,
                    epoch: r.epoch,
                });
                true
            }
            None => false,
        }
    }

    fn reserve(
        &mut self,
        kind: ResourceKind,
        cache: Option<usize>,
        explicit: bool,
        gpu: u64,
        cpu: u64,
        pins: &HashSet<ResourceId>,
    ) -> Result<(), Refusal> {
        let cpu_used: u64 = self.grants.iter().map(|g| g.cpu).sum();
        if cpu_used + cpu > self.budget.max_cpu_bytes {
            return Err(Refusal::RendererBudget);
        }
        // Bảng đầy: trước mọi việc đuổi.
        if self.entries.len() + self.grants.len() >= self.max_entries {
            return Err(Refusal::TableFull);
        }
        if self.used() + gpu > self.budget.max_gpu_bytes {
            // Byte sẽ về mà không cần đuổi thêm: khoản GPU đã xong, kể cả khoản còn chờ chủ.
            let free: u64 = self
                .releasing
                .iter()
                .filter(|r| self.done(r.epoch, r.last_submit))
                .map(|r| r.gpu)
                .chain(
                    self.awaiting
                        .iter()
                        .filter(|a| self.done(a.epoch, a.last_submit))
                        .map(|a| a.gpu),
                )
                .sum();
            let mut need = (self.used() - free + gpu).saturating_sub(self.budget.max_gpu_bytes);
            if need > 0 {
                let mut candidates: Vec<(EvictionStep, u64, ResourceId, u64)> = self
                    .entries
                    .iter()
                    .filter(|e| {
                        e.cache.is_some()
                            && e.kind.ladder_step().is_some()
                            && self.done(e.epoch, e.last_submit)
                            && !pins.contains(&e.id)
                    })
                    .map(|e| (e.kind.ladder_step().unwrap(), e.last_used, e.id, e.gpu))
                    .collect();
                candidates.sort_by_key(|c| (c.0, c.1));
                if candidates.iter().map(|c| c.3).sum::<u64>() >= need {
                    for (step, _, id, _) in candidates {
                        if need == 0 {
                            break;
                        }
                        need = need.saturating_sub(self.evict(id, step));
                    }
                }
            }
            self.maintain();
        }
        if self.used() + gpu > self.budget.max_gpu_bytes {
            return Err(Refusal::RendererBudget);
        }
        let tier3 = match cache {
            Some(c) if gpu > 0 => {
                if let Reservation::Denied { shortfall } = self.links[c].try_reserve(gpu) {
                    let mut candidates: Vec<(u64, ResourceId, u64)> = self
                        .entries
                        .iter()
                        .filter(|e| e.cache == Some(c) && !pins.contains(&e.id))
                        .map(|e| (e.last_used, e.id, e.gpu))
                        .collect();
                    candidates.sort_by_key(|c| c.0);
                    if candidates.iter().map(|c| c.2).sum::<u64>() < shortfall {
                        return Err(Refusal::SoftQuota);
                    }
                    let mut freed = 0;
                    for (_, id, _) in candidates {
                        if freed >= shortfall {
                            break;
                        }
                        freed += self.evict(id, EvictionStep::SoftQuota);
                    }
                    if !self.links[c].try_reserve(gpu).is_granted() {
                        return Err(Refusal::SoftQuota);
                    }
                }
                gpu
            }
            _ => 0,
        };
        self.grants.push(MGrant {
            kind,
            cache,
            explicit,
            gpu,
            cpu,
            tier3,
            epoch: self.epoch(),
        });
        Ok(())
    }

    fn refund(&mut self, grant: &MGrant) {
        if let Some(c) = grant.cache
            && grant.tier3 > 0
        {
            self.links[c].release(grant.tier3);
        }
    }

    /// Commit luôn thành công, kể cả sau mất device và khi bảng đầy (mục giữ thế hệ device lúc cấp
    /// và ô đã dành lúc cấp).
    fn commit(&mut self, index: usize, id: ResourceId) {
        let grant = self.grants.remove(index);
        self.clock += 1;
        self.entries.push(MEntry {
            id,
            kind: grant.kind,
            cache: grant.cache,
            explicit: grant.explicit,
            gpu: grant.gpu,
            last_used: self.clock,
            last_submit: 0,
            epoch: grant.epoch,
        });
    }

    fn touch(&mut self, id: ResourceId, submit: u64) {
        self.clock += 1;
        let clock = self.clock;
        let e = self.entries.iter_mut().find(|e| e.id == id).expect("live");
        e.last_used = clock;
        e.last_submit = e.last_submit.max(submit);
    }

    /// Khung → Giữ lại ở cache `c`: đúng một lần hỏi tầng 3, không đuổi mục nào; mục không sống,
    /// không ở nhóm Khung hoặc bị tầng 3 từ chối thì không đổi gì.
    fn retain(&mut self, id: ResourceId, c: usize) -> bool {
        let Some(e) = self.entries.iter_mut().find(|e| e.id == id) else {
            return false;
        };
        if e.cache.is_some() || e.explicit {
            return false;
        }
        if e.gpu > 0 && !self.links[c].try_reserve(e.gpu).is_granted() {
            return false;
        }
        e.cache = Some(c);
        true
    }

    /// Giữ lại → Khung: trả tầng 3 của mục.
    fn unretain(&mut self, id: ResourceId) -> bool {
        let Some(e) = self.entries.iter_mut().find(|e| e.id == id) else {
            return false;
        };
        let Some(c) = e.cache.take() else {
            return false;
        };
        e.explicit = false;
        self.links[c].release(e.gpu);
        true
    }

    /// ADR 0015 L2c: `held` của cache `c` = Σ byte mục sống Giữ lại của `c` + Σ tầng 3 của grant mở
    /// của `c`.
    fn held_cache(&self, c: usize) -> u64 {
        let live: u64 = self
            .entries
            .iter()
            .filter(|e| e.cache == Some(c))
            .map(|e| e.gpu)
            .sum();
        let open: u64 = self
            .grants
            .iter()
            .filter(|g| g.cache == Some(c))
            .map(|g| g.tier3)
            .sum();
        live + open
    }

    /// Cắt cache `c` về hạn mức theo `held` L2c; trả nợ còn vượt (mục bị pin, grant mở; QĐ-14).
    fn trim(&mut self, c: usize, pins: &HashSet<ResourceId>) -> u64 {
        let quota = self.links[c].quota();
        let mut candidates: Vec<(u64, ResourceId)> = self
            .entries
            .iter()
            .filter(|e| e.cache == Some(c) && !pins.contains(&e.id))
            .map(|e| (e.last_used, e.id))
            .collect();
        candidates.sort_by_key(|c| c.0);
        for (_, id) in candidates {
            if self.held_cache(c) <= quota {
                break;
            }
            self.evict(id, EvictionStep::Trim);
        }
        self.held_cache(c).saturating_sub(quota)
    }

    /// Mất device: một device mới (chưa báo submit nào); mục của device cũ không còn chờ GPU.
    fn device_lost(&mut self) {
        self.reported.push(0);
        self.maintain();
    }
}

/// Một đối tượng GPU mà chủ tài nguyên còn giữ, hoặc đã thả nhưng GPU chưa thật sự xong.
struct Object {
    id: ResourceId,
    gpu: u64,
    /// Device đã tạo đối tượng.
    epoch: u64,
    /// Submit cuối (của device đó) có thể chạm đối tượng, theo ghi chép của chủ.
    last_submit: u64,
    /// Chủ đã thả đối tượng.
    dropped: bool,
}

/// Grant mở của bộ chạy: chưa có đối tượng (hoàn trả được) hoặc đối tượng đã tồn tại (Codex
/// wp-t1-r4 #1: không còn đường hoàn trả, chỉ commit hoặc giải phóng).
enum Open {
    Pending(ResourceGrant),
    Held(HeldGrant),
}

impl Open {
    fn gpu_bytes(&self) -> u64 {
        match self {
            Self::Pending(g) => g.gpu_bytes(),
            Self::Held(g) => g.gpu_bytes(),
        }
    }
    fn cpu_scratch_bytes(&self) -> u64 {
        match self {
            Self::Pending(g) => g.cpu_scratch_bytes(),
            Self::Held(g) => g.cpu_scratch_bytes(),
        }
    }
    fn soft_quota_bytes(&self) -> u64 {
        match self {
            Self::Pending(g) => g.soft_quota_bytes(),
            Self::Held(g) => g.soft_quota_bytes(),
        }
    }
    fn release_scratch(&mut self) {
        match self {
            Self::Pending(g) => g.release_scratch(),
            Self::Held(g) => g.release_scratch(),
        }
    }
    /// Đối tượng tồn tại (nếu chưa): token đổi sang `HeldGrant`.
    fn into_held(self) -> HeldGrant {
        match self {
            Self::Pending(g) => g.object_created(),
            Self::Held(g) => g,
        }
    }
}

/// Bộ chạy: cài đặt, mô hình, các grant mở song song (cùng chỉ số), các sổ phụ, phía chủ tài nguyên
/// (đối tượng GPU, phiếu chưa nộp) và phía GPU thật (tiến độ thật của mỗi device).
struct Harness {
    ledger: ResourceLedger,
    /// Sổ khác, có khoản Releasing riêng: đích của phiếu nộp nhầm.
    other: ResourceLedger,
    grants: Vec<Open>,
    /// Device lúc cấp của mỗi grant mở (ghi chép của chủ, cùng chỉ số với `grants`).
    grant_epochs: Vec<u64>,
    model: Model,
    mem: MemoryLedger,
    model_mem: MemoryLedger,
    caches: Vec<EngineCache>,
    /// Submit cuối đã gửi trên device hiện tại.
    submit: u64,
    /// Tiến độ thật của mỗi device (`truth[e] ≥ reported[e]`); device hiện tại là phần tử cuối.
    truth: Vec<u64>,
    objects: Vec<Object>,
    /// Phiếu chủ đang giữ (huỷ, đuổi, thả grant đã tạo đối tượng), đối tượng chưa thả.
    tickets: Vec<ReleaseTicket>,
}

const CACHES: usize = 3;

impl Harness {
    fn new(budget: ResourceBudget) -> Self {
        let mem = MemoryLedger::new();
        let model_mem = MemoryLedger::new();
        let caches = (0..CACHES as u64)
            .map(|i| EngineCache::new(register(&mem, i)))
            .collect();
        let links = (0..CACHES as u64)
            .map(|i| register(&model_mem, i))
            .collect();
        // Sổ khác giữ hai khoản Releasing ở ô 0 và 1 (cùng chỉ số ô với mục đầu của sổ chính).
        let mut other = ResourceLedger::new(ResourceBudget::new(1 << 40, 1 << 40));
        for _ in 0..2 {
            let id = other
                .try_reserve(frame(MIB), &NoPins)
                .expect("fits")
                .object_created()
                .commit();
            // Phiếu bị bỏ: khoản nằm lại ở Releasing của sổ khác suốt lần chạy.
            let _ = other.begin_release(id, 0).expect("live");
        }
        Self {
            ledger: ResourceLedger::new(budget),
            other,
            grants: Vec::new(),
            grant_epochs: Vec::new(),
            model: Model {
                budget,
                next_budget: None,
                entries: Vec::new(),
                releasing: Vec::new(),
                awaiting: Vec::new(),
                grants: Vec::new(),
                clock: 0,
                reported: vec![0],
                max_entries: usize::MAX,
                links,
                evictions: 0,
                evicted: Vec::new(),
            },
            mem,
            model_mem,
            caches,
            submit: 0,
            truth: vec![0],
            objects: Vec::new(),
            tickets: Vec::new(),
        }
    }

    fn epoch(&self) -> u64 {
        self.truth.len() as u64 - 1
    }

    /// Bộ nhớ của đối tượng đã thả về khi GPU **thật** xong submit cuối của nó trên device của nó,
    /// hoặc device đó đã mất.
    fn gpu_completed(&mut self) {
        let (current, truth) = (self.epoch(), self.truth.clone());
        self.objects.retain(|o| {
            !o.dropped || (o.epoch == current && o.last_submit > truth[o.epoch as usize])
        });
    }

    fn object(&mut self, id: ResourceId) -> &mut Object {
        self.objects
            .iter_mut()
            .find(|o| o.id == id && !o.dropped)
            .expect("owner still holds the object")
    }

    /// Chủ thả đối tượng của phiếu thứ `index` rồi nộp phiếu. `wrong_first`: nộp nhầm sang sổ khác
    /// trước: phải bị từ chối, phiếu trả lại, hai sổ không đổi.
    fn owner_releases(&mut self, index: usize, wrong_first: bool) {
        let mut ticket = self.tickets.remove(index);
        let id = ticket.id();
        if wrong_first {
            let before = (self.ledger.snapshot(), self.other.snapshot());
            assert!(!self.other.accepts(&ticket));
            match self.other.confirm_released(ticket) {
                Err(Rejected {
                    error: Error::InvalidHandle(_),
                    value,
                }) => ticket = value,
                other => panic!("a ticket of another ledger was accepted: {other:?}"),
            }
            assert_eq!(ticket.id(), id, "the same ticket comes back");
            assert_eq!(
                (self.ledger.snapshot(), self.other.snapshot()),
                before,
                "a rejected ticket changes neither ledger"
            );
        }
        self.object(id).dropped = true;
        assert!(self.ledger.accepts(&ticket));
        assert!(self.model.confirm(id));
        self.ledger.confirm_released(ticket).expect("releasing");
        self.gpu_completed();
    }

    fn begin_release(&mut self, id: ResourceId) {
        let submit = self.submit;
        let ticket = self.ledger.begin_release(id, submit).expect("live");
        assert_eq!(ticket.id(), id);
        self.model.leave_live(id, submit);
        // Chủ chưa thả đối tượng: nó vẫn sống; submit cuối của nó ít nhất là `submit`.
        let object = self.object(id);
        object.last_submit = object.last_submit.max(submit);
        self.tickets.push(ticket);
    }

    fn retention(&self, cache: Option<usize>, explicit: bool) -> Retention {
        match cache {
            Some(c) => Retention::Retained(self.caches[c].clone()),
            None if explicit => Retention::Explicit,
            None => Retention::Frame,
        }
    }

    /// Đối chiếu từng byte, các đẳng thức L2c, L3, và bất biến đối tượng sống, sau mọi thao tác.
    fn check(&mut self, context: &str) {
        let s = self.ledger.snapshot();
        let m = &self.model;
        for kind in ResourceKind::ALL {
            let expected: u64 = m
                .entries
                .iter()
                .filter(|e| e.kind == kind)
                .map(|e| e.gpu)
                .sum();
            assert_eq!(s.held[kind.index()], expected, "{context}: held {kind:?}");
        }
        assert_eq!(s.budget, m.budget, "{context}: budget");
        assert_eq!(s.held_total, m.held(), "{context}: held total");
        // L2c: reserved = Σ grant mở tier1 (tính từ grant của cài đặt lẫn mô hình).
        let open: u64 = self.grants.iter().map(Open::gpu_bytes).sum();
        assert_eq!(s.reserved, open, "{context}: reserved vs open grants");
        assert_eq!(s.reserved, m.reserved(), "{context}: reserved");
        let open_cpu: u64 = self.grants.iter().map(Open::cpu_scratch_bytes).sum();
        assert_eq!(s.cpu_reserved, open_cpu, "{context}: cpu reserved");
        assert_eq!(
            s.cpu_reserved,
            m.grants.iter().map(|g| g.cpu).sum::<u64>(),
            "{context}: cpu"
        );
        assert_eq!(s.pending_release, m.pending_bytes(), "{context}: pending");
        assert_eq!(s.releasing, m.releasing_bytes(), "{context}: releasing");
        assert_eq!(s.used, m.used(), "{context}: used");
        assert_eq!(
            s.used,
            s.held_total + s.reserved + s.pending_release,
            "{context}: used identity"
        );
        assert_eq!(s.live, m.entries.len(), "{context}: live");
        assert_eq!(s.open_grants, self.grants.len(), "{context}: open grants");
        assert_eq!(s.evictions, m.evictions, "{context}: eviction count");
        assert_eq!(s.epoch, m.epoch(), "{context}: device generation");
        assert_eq!(
            s.epoch,
            self.epoch(),
            "{context}: device generation (owner)"
        );
        assert_eq!(
            s.completed,
            m.reported[m.epoch() as usize],
            "{context}: completed of the current device"
        );
        let evicted = self.ledger.take_evictions();
        let seen: Vec<_> = evicted
            .iter()
            .map(|e| (e.id(), e.kind, e.bytes, e.step))
            .collect();
        assert_eq!(
            seen,
            std::mem::take(&mut self.model.evicted),
            "{context}: evicted set and order"
        );
        self.tickets.extend(evicted.into_iter().map(|e| e.ticket));
        // Mỗi khoản Releasing có đúng một phiếu ở tay chủ.
        assert_eq!(
            self.tickets.len(),
            self.model.releasing.len(),
            "{context}: tickets"
        );
        // Byte trong sổ không bao giờ ít hơn bộ nhớ GPU còn bị giữ (Codex wp-t1-r1 #1, r2 #1, r3).
        // Đối tượng của grant đã đổi sang `HeldGrant` đã tồn tại: chủ giữ nó, byte phải còn.
        let held_grants: u64 = self
            .grants
            .iter()
            .filter(|g| matches!(g, Open::Held(_)))
            .map(Open::gpu_bytes)
            .sum();
        let alive: u64 = self.objects.iter().map(|o| o.gpu).sum::<u64>() + held_grants;
        assert!(
            s.used >= alive,
            "{context}: used {} < live GPU objects {alive}",
            s.used
        );
        let m = &self.model;
        // Tầng 3: hai MemoryLedger nhận cùng chuỗi lời gọi; `held` của cache = mục sống + tier3 mở.
        for c in 0..CACHES {
            let real = cache_held(&self.mem, c as u64);
            assert_eq!(
                real,
                cache_held(&self.model_mem, c as u64),
                "{context}: cache {c}"
            );
            assert_eq!(real.0, m.held_cache(c), "{context}: L2c cache {c}");
            assert_eq!(
                self.ledger.held_cache(&self.caches[c]),
                m.held_cache(c),
                "{context}: L2c held of cache {c} (ledger)"
            );
        }
        // L3.
        if self.grants.is_empty() {
            assert_eq!((s.reserved, s.cpu_reserved), (0, 0), "{context}: L3");
        }
    }

    fn reserve(
        &mut self,
        kind: ResourceKind,
        cache: Option<usize>,
        explicit: bool,
        gpu: u64,
        cpu: u64,
        pins: &HashSet<ResourceId>,
    ) -> Result<(), Refusal> {
        let before = self.ledger.snapshot();
        let grants_before: Vec<(u64, u64, u64)> = self
            .grants
            .iter()
            .map(|g| (g.gpu_bytes(), g.cpu_scratch_bytes(), g.soft_quota_bytes()))
            .collect();
        let request =
            ReserveRequest::new(kind, self.retention(cache, explicit), gpu).with_cpu_scratch(cpu);
        let filter = |id: ResourceId| !pins.contains(&id);
        let real = self.ledger.try_reserve(request, &filter);
        let expected = self.model.reserve(kind, cache, explicit, gpu, cpu, pins);
        assert_eq!(
            real.as_ref().map(|_| ()).map_err(|r| *r),
            expected,
            "reserve result"
        );
        let after = self.ledger.snapshot();
        match real {
            Ok(grant) => {
                // L1: ngay sau một lần cấp thành công.
                assert!(after.used <= after.budget.max_gpu_bytes, "L1");
                assert_eq!(
                    after.reserved,
                    before.reserved + gpu,
                    "grant adds only itself"
                );
                self.grants.push(Open::Pending(grant));
                self.grant_epochs.push(self.epoch());
            }
            Err(refusal) => {
                // L2a: không grant mở mới, tổng reservation không tăng; L2e: `used` không tăng.
                assert_eq!(after.reserved, before.reserved, "L2a reserved");
                assert_eq!(after.cpu_reserved, before.cpu_reserved, "L2a cpu");
                assert_eq!(after.open_grants, before.open_grants, "L2a open grants");
                assert!(after.used <= before.used, "L2e");
                if refusal == Refusal::TableFull {
                    // Bảng đầy được kiểm trước mọi việc đuổi và bảo trì: không đổi gì.
                    assert_eq!(after, before, "table full changes nothing");
                }
            }
        }
        // Grant mở khác nguyên vẹn.
        let grants_after: Vec<(u64, u64, u64)> = self
            .grants
            .iter()
            .take(grants_before.len())
            .map(|g| (g.gpu_bytes(), g.cpu_scratch_bytes(), g.soft_quota_bytes()))
            .collect();
        assert_eq!(grants_after, grants_before, "other grants untouched");
        expected
    }

    /// Đối tượng đã tồn tại, GPU báo tạo thành công: commit không thể lỗi, kể cả khi bảng của sổ
    /// đang đầy (ô đã dành lúc cấp) và sau mất device.
    fn commit(&mut self, index: usize) -> ResourceId {
        self.object_created(index);
        let grant = self.grants.remove(index).into_held();
        let epoch = self.grant_epochs.remove(index);
        let gpu = grant.gpu_bytes();
        let id = grant.commit();
        self.model.commit(index, id);
        self.objects.push(Object {
            id,
            gpu,
            epoch,
            last_submit: 0,
            dropped: false,
        });
        id
    }

    /// Đối tượng của grant thứ `index` vừa tồn tại (trên device **hiện tại**): token đổi sang
    /// `HeldGrant`, byte trong sổ không đổi; thế hệ device của mục là thế hệ lúc tạo đối tượng.
    fn object_created(&mut self, index: usize) {
        if !matches!(self.grants[index], Open::Pending(_)) {
            return;
        }
        let before = self.ledger.snapshot();
        let open = self.grants.remove(index);
        self.grants.insert(index, Open::Held(open.into_held()));
        self.grant_epochs[index] = self.epoch();
        self.model.grants[index].epoch = self.model.epoch();
        assert_eq!(
            self.ledger.snapshot(),
            before,
            "object_created changes no bytes"
        );
    }

    /// Đối tượng đã tạo, chưa có kết quả GPU, bị huỷ: `HeldGrant::begin_release` (cùng vòng đời),
    /// không thể lỗi.
    fn release_grant(&mut self, index: usize) {
        let submit = self.submit;
        self.object_created(index);
        let grant = self.grants.remove(index).into_held();
        let epoch = self.grant_epochs.remove(index);
        let gpu = grant.gpu_bytes();
        let ticket = grant.begin_release(submit);
        let id = ticket.id();
        self.model.commit(index, id);
        self.model.leave_live(id, submit);
        self.objects.push(Object {
            id,
            gpu,
            epoch,
            last_submit: submit,
            dropped: false,
        });
        self.tickets.push(ticket);
    }

    /// Thả grant chưa có đối tượng (tiêm lỗi cấp phát sau khi cấp). L2b: chỉ trừ phần của nó. Grant
    /// đã có đối tượng (`HeldGrant`) không có đường này.
    fn drop_grant(&mut self, index: usize) {
        let before = self.ledger.snapshot();
        let Open::Pending(grant) = self.grants.remove(index) else {
            panic!("only a grant without an object can be refunded");
        };
        self.grant_epochs.remove(index);
        let (gpu, cpu) = (grant.gpu_bytes(), grant.cpu_scratch_bytes());
        drop(grant);
        let model_grant = self.model.grants.remove(index);
        self.model.refund(&model_grant);
        let after = self.ledger.snapshot();
        assert_eq!(after.reserved, before.reserved - gpu, "L2b reserved");
        assert_eq!(after.cpu_reserved, before.cpu_reserved - cpu, "L2b cpu");
        assert_eq!(after.held, before.held, "L2b held");
        assert_eq!(after.pending_release, before.pending_release, "L2b pending");
    }

    /// Callback hoàn tất (thật: không vượt tiến độ thật) của device `epoch`, có thể muộn và không
    /// đơn điệu. `maintain`: kèm bảo trì (`complete_up_to`).
    fn callback(&mut self, epoch: u64, k: u64, maintain: bool, context: &str) {
        if maintain {
            let before = self.ledger.pending_release();
            let freed = self.ledger.complete_up_to(epoch, k);
            self.model.completed(epoch, k);
            self.model.maintain();
            assert_eq!(
                before - freed,
                self.model.pending_bytes(),
                "{context}: freed"
            );
        } else {
            self.ledger.note_completed(epoch, k);
            self.model.completed(epoch, k);
        }
    }

    fn live_ids(&self) -> Vec<ResourceId> {
        self.model.entries.iter().map(|e| e.id).collect()
    }
}

fn random_budget(rng: &mut Rng) -> ResourceBudget {
    ResourceBudget::new((32 + rng.below(129)) * MIB, (4 + rng.below(29)) * MIB)
}

fn run_model(seed: u64, steps: usize) {
    let mut rng = Rng::new(seed);
    let budget = random_budget(&mut rng);
    let mut h = Harness::new(budget);
    for step in 0..steps {
        let live = h.live_ids();
        let pins: HashSet<ResourceId> = live.iter().copied().filter(|_| rng.chance(30)).collect();
        let op = rng.below(135);
        let context = format!("seed {seed} step {step} op {op}");
        match op {
            0..=29 => {
                let kind = ResourceKind::ALL[rng.below(KIND_COUNT as u64) as usize];
                let cache = (kind.ladder_step().is_some() && rng.chance(60))
                    .then(|| rng.below(CACHES as u64) as usize);
                let explicit = rng.chance(50);
                let gpu = if rng.chance(5) {
                    0
                } else {
                    rng.below(20 * 16 + 1) * (MIB / 16)
                };
                let cpu = if rng.chance(25) {
                    rng.below(8 * MIB)
                } else {
                    0
                };
                let _ = h.reserve(kind, cache, explicit, gpu, cpu, &pins);
            }
            30..=44 if !h.grants.is_empty() => {
                let i = rng.below(h.grants.len() as u64) as usize;
                h.commit(i);
            }
            45..=50 if !h.grants.is_empty() => {
                let i = rng.below(h.grants.len() as u64) as usize;
                if matches!(h.grants[i], Open::Pending(_)) {
                    h.drop_grant(i);
                } else {
                    // Đối tượng đã tồn tại: không hoàn trả được, chủ bỏ nó qua vòng đời giải phóng.
                    h.release_grant(i);
                }
            }
            51..=52 if !h.grants.is_empty() => {
                let i = rng.below(h.grants.len() as u64) as usize;
                h.release_grant(i);
            }
            115..=119 if !h.grants.is_empty() => {
                let i = rng.below(h.grants.len() as u64) as usize;
                h.object_created(i);
            }
            53..=55 if !h.grants.is_empty() => {
                let i = rng.below(h.grants.len() as u64) as usize;
                h.grants[i].release_scratch();
                h.model.grants[i].cpu = 0;
            }
            56..=66 if !live.is_empty() => {
                let id = live[rng.below(live.len() as u64) as usize];
                let submit = h.submit;
                h.begin_release(id);
                // Lần hai: InvalidHandle, không đổi gì.
                assert!(matches!(
                    h.ledger.begin_release(id, submit),
                    Err(Error::InvalidHandle(_))
                ));
            }
            67..=76 if !live.is_empty() => {
                h.submit += 1;
                let id = live[rng.below(live.len() as u64) as usize];
                let submit = h.submit;
                h.ledger.touch(id, submit).expect("live");
                h.model.touch(id, submit);
                let object = h.object(id);
                object.last_submit = object.last_submit.max(submit);
            }
            77..=87 => {
                // GPU thật chạy tiếp trên device hiện tại, rồi một callback: 70% của device hiện
                // tại, 30% callback muộn của một device bất kỳ (kể cả đã mất); mốc báo bất kỳ trong
                // `0..=tiến độ thật` của device đó (không đơn điệu).
                let current = h.epoch() as usize;
                let progressed = h.truth[current] + rng.below(h.submit - h.truth[current] + 1);
                h.truth[current] = progressed;
                h.gpu_completed();
                let epoch = if rng.chance(70) {
                    h.epoch()
                } else {
                    rng.below(h.epoch() + 1)
                };
                let k = rng.below(h.truth[epoch as usize] + 1);
                h.callback(epoch, k, op >= 83, &context);
            }
            88..=91 => {
                let budget = random_budget(&mut rng);
                h.ledger.set_budget(budget);
                h.model.next_budget = Some(budget);
                if rng.chance(50) {
                    h.ledger.apply_budget();
                    if let Some(b) = h.model.next_budget.take() {
                        h.model.budget = b;
                    }
                }
            }
            92..=93 => {
                h.ledger.apply_budget();
                if let Some(b) = h.model.next_budget.take() {
                    h.model.budget = b;
                }
            }
            94..=96 => {
                // Đổi hạn mức GpuLayer ở cả hai sổ, rồi cắt một cache về hạn mức mới.
                let profile = [
                    MemoryProfile::LowMemory,
                    MemoryProfile::Balanced,
                    MemoryProfile::Performance,
                ][rng.below(3) as usize];
                let pressure = [
                    MemoryPressure::Normal,
                    MemoryPressure::Low,
                    MemoryPressure::Hidden,
                ][rng.below(3) as usize];
                for mem in [&mut h.mem, &mut h.model_mem] {
                    mem.set_memory_profile(profile);
                    mem.set_memory_pressure(pressure);
                }
                let c = rng.below(CACHES as u64) as usize;
                let filter = |id: ResourceId| !pins.contains(&id);
                let outcome = h.ledger.trim_cache(&h.caches[c], &filter);
                let debt = h.model.trim(c, &pins);
                assert_eq!(outcome.pinned_over_quota, debt, "{context}: trim debt");
            }
            97..=98 => {
                // Mất device: đối tượng chủ còn giữ vẫn sống (vẫn phải tính); đối tượng đã thả về.
                // Device mới: chỉ số submit bắt đầu lại (50%) hoặc chạy tiếp.
                let before = h.ledger.pending_release();
                let freed = h.ledger.device_lost();
                h.model.device_lost();
                h.truth.push(0);
                if rng.chance(50) {
                    h.submit = 0;
                }
                h.gpu_completed();
                assert_eq!(before - freed, h.model.pending_bytes(), "{context}: lost");
            }
            99..=101 => {
                // Bảng của sổ đầy (hoặc hết đầy): giới hạn quanh số mục đang có.
                let occupied = (h.model.entries.len() + h.model.grants.len()) as u64;
                let max = if rng.chance(30) {
                    usize::MAX
                } else {
                    (occupied + rng.below(3)).saturating_sub(1) as usize
                };
                h.ledger.set_max_entries(max);
                h.model.max_entries = max;
            }
            // Chủ thả một đối tượng rồi nộp phiếu (hoặc mọi phiếu, 30%); 15% nộp nhầm sổ trước.
            102..=112 if !h.tickets.is_empty() => {
                if rng.chance(30) {
                    while !h.tickets.is_empty() {
                        let wrong = rng.chance(15);
                        h.owner_releases(0, wrong);
                    }
                } else {
                    let i = rng.below(h.tickets.len() as u64) as usize;
                    let wrong = rng.chance(15);
                    h.owner_releases(i, wrong);
                }
            }
            113..=114 => {
                let before = h.ledger.pending_release();
                let freed = h.ledger.maintain();
                h.model.maintain();
                assert_eq!(
                    before - freed,
                    h.model.pending_bytes(),
                    "{context}: maintain"
                );
            }
            // Đổi nhóm của một mục sống bất kỳ (kể cả sai nhóm: phải bị từ chối, không đổi gì).
            120..=129 if !live.is_empty() => {
                let id = live[rng.below(live.len() as u64) as usize];
                let c = rng.below(CACHES as u64) as usize;
                let before = h.ledger.snapshot();
                let retained = h.ledger.retain(id, &h.caches[c]);
                assert_eq!(retained, h.model.retain(id, c), "{context}: retain");
                assert_eq!(h.ledger.snapshot(), before, "{context}: tier 1 untouched");
            }
            130..=134 if !live.is_empty() => {
                let id = live[rng.below(live.len() as u64) as usize];
                let before = h.ledger.snapshot();
                let returned = h.ledger.unretain(id);
                assert_eq!(returned, h.model.unretain(id), "{context}: unretain");
                assert_eq!(h.ledger.snapshot(), before, "{context}: tier 1 untouched");
            }
            _ => {}
        }
        h.check(&context);
    }
    // Đóng sổ: thả mọi grant, chủ thả mọi đối tượng có phiếu, huỷ mọi mục rồi thả, GPU hiện tại
    // xong mọi submit ⇒ sổ về 0 (L3).
    while !h.grants.is_empty() {
        if matches!(h.grants[0], Open::Pending(_)) {
            h.drop_grant(0);
        } else {
            h.release_grant(0);
        }
    }
    while !h.tickets.is_empty() {
        h.owner_releases(0, false);
    }
    for id in h.live_ids() {
        h.begin_release(id);
    }
    while !h.tickets.is_empty() {
        h.owner_releases(0, false);
    }
    let (epoch, submit) = (h.epoch(), h.submit);
    h.truth[epoch as usize] = submit;
    h.gpu_completed();
    h.callback(epoch, submit, true, "close");
    h.check("close");
    assert!(h.objects.is_empty(), "every GPU object was released");
    assert_eq!(h.ledger.used(), 0);
    for c in 0..CACHES {
        assert_eq!(cache_held(&h.mem, c as u64).0, 0);
    }
}

#[test]
fn reference_model() {
    for seed in [1, 2, 3, 7, 11, 0xDEAD_BEEF, 0x5EED_0015, 0xC0FF_EE00] {
        run_model(seed, 4_000);
    }
}

// ---- Ca cố định ----

fn ledger(max_gpu: u64, max_cpu: u64) -> ResourceLedger {
    ResourceLedger::new(ResourceBudget::new(max_gpu, max_cpu))
}

fn request(kind: ResourceKind, retention: Retention, gpu: u64) -> ReserveRequest {
    ReserveRequest::new(kind, retention, gpu)
}

fn frame(gpu: u64) -> ReserveRequest {
    request(ResourceKind::EffectTransient, Retention::Frame, gpu)
}

fn commit(ledger: &mut ResourceLedger, request: ReserveRequest) -> ResourceId {
    ledger
        .try_reserve(request, &NoPins)
        .expect("fits")
        .object_created()
        .commit()
}

/// Phía chủ: huỷ `id`, thả đối tượng ngay, nộp phiếu.
fn destroy(ledger: &mut ResourceLedger, id: ResourceId, last_submit: u64) {
    let ticket = ledger.begin_release(id, last_submit).expect("live");
    ledger.confirm_released(ticket).expect("releasing");
}

/// Phía chủ tài nguyên: lấy danh sách mục bị đuổi, thả đối tượng GPU, nộp phiếu của từng mục.
fn release_evicted(ledger: &mut ResourceLedger) -> Vec<(ResourceId, EvictionStep)> {
    let evicted = ledger.take_evictions();
    let ids = evicted.iter().map(|e| (e.id(), e.step)).collect();
    for eviction in evicted {
        ledger.confirm_released(eviction.ticket).expect("releasing");
    }
    ids
}

#[test]
fn reserve_is_exact_at_the_gpu_and_cpu_boundary() {
    let mut l = ledger(100, 10);
    let a = l
        .try_reserve(frame(100), &NoPins)
        .expect("exactly the budget");
    assert_eq!(
        l.try_reserve(frame(1), &NoPins).err(),
        Some(Refusal::RendererBudget)
    );
    drop(a);
    assert_eq!(l.used(), 0);
    let b = l
        .try_reserve(frame(0).with_cpu_scratch(10), &NoPins)
        .expect("exactly the CPU budget");
    assert_eq!(
        l.try_reserve(frame(0).with_cpu_scratch(1), &NoPins).err(),
        Some(Refusal::RendererBudget)
    );
    drop(b);
    assert_eq!(l.snapshot().cpu_reserved, 0);
    // Tràn số là từ chối, không quấn.
    let _c = commit(&mut l, frame(60));
    assert_eq!(
        l.try_reserve(frame(u64::MAX), &NoPins).err(),
        Some(Refusal::RendererBudget)
    );
    assert_eq!(
        l.try_reserve(frame(0).with_cpu_scratch(u64::MAX), &NoPins)
            .err(),
        Some(Refusal::RendererBudget)
    );
    assert_eq!(l.used(), 60);
}

#[test]
fn two_open_grants_cannot_jointly_exceed_the_budget() {
    let mut l = ledger(100, 100);
    let a = l.try_reserve(frame(60), &NoPins).expect("first");
    assert_eq!(
        l.try_reserve(frame(41), &NoPins).err(),
        Some(Refusal::RendererBudget)
    );
    let b = l
        .try_reserve(frame(40), &NoPins)
        .expect("second fits exactly");
    assert_eq!(l.reserved(), 100);
    drop(a);
    assert_eq!(
        l.reserved(),
        40,
        "dropping one grant refunds only its share"
    );
    b.object_created().commit();
    assert_eq!(
        (l.reserved(), l.held(ResourceKind::EffectTransient)),
        (0, 40)
    );
}

#[test]
fn set_budget_is_deferred_until_applied() {
    let mut l = ledger(100, 100);
    let _held = commit(&mut l, frame(80));
    l.set_budget(ResourceBudget::new(50, 100));
    // Ngân sách cũ còn hiệu lực trong lời gọi hiện tại.
    let g = l.try_reserve(frame(20), &NoPins).expect("old budget");
    drop(g);
    l.apply_budget();
    assert_eq!(l.budget().max_gpu_bytes, 50);
    // Trần giảm làm used > max: được phép, chỉ từ chối cấp mới.
    assert_eq!(l.used(), 80);
    assert_eq!(
        l.try_reserve(frame(0), &NoPins).err(),
        Some(Refusal::RendererBudget)
    );
}

fn engine_cache(mem: &MemoryLedger, instance: u64) -> EngineCache {
    EngineCache::new(register(mem, instance))
}

#[test]
fn ladder_evicts_pool_then_layer_cache_then_scene_before_refusing() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(100, 100);
    let retained = |kind| request(kind, Retention::Retained(cache.clone()), 20);
    // Tạo theo thứ tự ngược với thang: LRU riêng không quyết thứ tự giữa các bước.
    let scene = commit(&mut l, retained(ResourceKind::SceneTarget));
    let layer = commit(&mut l, retained(ResourceKind::LayerCache));
    let pool = commit(&mut l, retained(ResourceKind::ViewportTarget));
    let _app = commit(
        &mut l,
        request(ResourceKind::AppTexture, Retention::Explicit, 40),
    );
    // Cần 60 byte: thiếu 60 ⇒ đuổi cả ba bước 1, 2, 3. Byte bị đuổi chờ chủ thả nên lời gọi này
    // bị từ chối; chủ thả, nộp phiếu, lời thử lại được cấp.
    assert_eq!(
        l.try_reserve(frame(60), &NoPins).err(),
        Some(Refusal::RendererBudget)
    );
    let steps = release_evicted(&mut l);
    let grant = l
        .try_reserve(frame(60), &NoPins)
        .expect("R is released before refusing");
    assert_eq!(
        steps,
        vec![
            (pool, EvictionStep::PoolIdle),
            (layer, EvictionStep::LayerCache),
            (scene, EvictionStep::Scene),
        ]
    );
    drop(grant);
    assert_eq!(cache_held(&mem, 0).0, 0, "soft quota returned on eviction");
}

#[test]
fn ladder_evicts_only_what_is_needed_in_lru_order() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(100, 100);
    let layer = |gpu| {
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            gpu,
        )
    };
    let old = commit(&mut l, layer(30));
    let new = commit(&mut l, layer(30));
    l.touch(old, 0).expect("live"); // `old` vừa dùng: `new` thành LRU.
    let _keep = commit(&mut l, layer(30));
    assert!(l.try_reserve(frame(20), &NoPins).is_err());
    let evicted: Vec<_> = release_evicted(&mut l).iter().map(|e| e.0).collect();
    assert_eq!(evicted, vec![new]);
    let _g = l
        .try_reserve(frame(20), &NoPins)
        .expect("one eviction is enough");
    assert_eq!(l.snapshot().evictions, 1);
}

#[test]
fn pinned_and_gpu_busy_entries_are_never_evicted() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(100, 100);
    let layer = || {
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            50,
        )
    };
    let pinned = commit(&mut l, layer());
    let busy = commit(&mut l, layer());
    l.touch(busy, 3).expect("live"); // submit 3 chưa xong.
    let pins = |id: ResourceId| id != pinned;
    assert_eq!(
        l.try_reserve(frame(10), &pins).err(),
        Some(Refusal::RendererBudget)
    );
    assert!(
        l.take_evictions().is_empty(),
        "no candidate, nothing evicted"
    );
    // GPU xong submit 3: mục không bị pin đuổi được.
    l.note_completed(0, 3);
    assert!(l.try_reserve(frame(10), &pins).is_err());
    let evicted: Vec<_> = release_evicted(&mut l).iter().map(|e| e.0).collect();
    assert_eq!(evicted, vec![busy]);
    let _g = l
        .try_reserve(frame(10), &pins)
        .expect("busy entry is now evictable");
}

#[test]
fn hopeless_request_evicts_nothing_but_still_runs_maintenance() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(100, 100);
    let _layer = commit(
        &mut l,
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            30,
        ),
    );
    let gone = commit(&mut l, frame(50));
    destroy(&mut l, gone, 1);
    l.note_completed(0, 1);
    let before = l.snapshot();
    assert_eq!(before.pending_release, 50);
    // 30 (cache) + 50 (chờ, trả được) không đủ cho 101: không đuổi cache; bảo trì vẫn trả khoản chờ.
    assert_eq!(
        l.try_reserve(frame(101), &NoPins).err(),
        Some(Refusal::RendererBudget)
    );
    let after = l.snapshot();
    assert!(l.take_evictions().is_empty());
    assert_eq!(
        after.pending_release, 0,
        "step 4 ran inside the failed request"
    );
    assert_eq!(
        after.used,
        before.used - 50,
        "L2e: used fell by exactly the maintenance"
    );
    assert_eq!(after.reserved, before.reserved, "L2a");
}

#[test]
fn one_request_fails_after_eviction_while_other_grants_stay_open() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(1 << 40, 1 << 40);
    // Hạn mức GpuLayer Balanced: 64 MiB cho cache duy nhất.
    let quota = cache.quota();
    let layer = |gpu| {
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            gpu,
        )
    };
    let old = commit(&mut l, layer(quota / 2));
    let open_a = l
        .try_reserve(layer(quota / 4), &NoPins)
        .expect("open grant a");
    let open_b = l.try_reserve(frame(MIB), &NoPins).expect("open grant b");
    let before = l.snapshot();
    // Cần quota: Denied; đuổi `old` (quota/2) không đủ vì grant mở a giữ quota/4 không đuổi được.
    let pins = |_| true;
    assert_eq!(
        l.try_reserve(layer(quota), &pins).err(),
        Some(Refusal::SoftQuota)
    );
    // Cần quota/2 + 1: đuổi `old` là đủ, nhưng `old` bị pin nên vẫn thất bại, không đuổi gì.
    let pins_old = |id: ResourceId| id != old;
    assert_eq!(
        l.try_reserve(layer(quota / 2 + 1), &pins_old).err(),
        Some(Refusal::SoftQuota)
    );
    assert!(l.take_evictions().is_empty());
    let g = l
        .try_reserve(layer(quota / 2 + 1), &NoPins)
        .expect("evicts old then fits");
    let evicted: Vec<_> = release_evicted(&mut l).iter().map(|e| e.0).collect();
    assert_eq!(evicted, vec![old]);
    let after = l.snapshot();
    assert_eq!(after.reserved, before.reserved + quota / 2 + 1);
    assert_eq!((open_a.gpu_bytes(), open_b.gpu_bytes()), (quota / 4, MIB));
    assert_eq!(cache_held(&mem, 0).0, quota / 4 + quota / 2 + 1);
    drop((g, open_a, open_b));
    assert_eq!(cache_held(&mem, 0).0, 0);
    assert_eq!(l.reserved(), 0);
}

#[test]
fn tier3_refusal_refunds_tier_one_in_the_same_call() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(1 << 40, 1 << 40);
    let quota = cache.quota();
    let before = (l.snapshot(), cache_held(&mem, 0));
    let refused = l.try_reserve(
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            quota + 1,
        )
        .with_cpu_scratch(5),
        &NoPins,
    );
    assert_eq!(refused.err(), Some(Refusal::SoftQuota));
    let after = (l.snapshot(), cache_held(&mem, 0));
    assert_eq!(after.0, before.0, "tier 1 refunded");
    assert_eq!(after.1.0, before.1.0, "tier 3 holds nothing");
}

#[test]
fn frame_group_never_touches_the_memory_ledger() {
    let mem = MemoryLedger::new();
    let _cache = engine_cache(&mem, 0);
    let mut l = ledger(1 << 40, 1 << 40);
    let id = commit(&mut l, frame(10 * MIB));
    let explicit = commit(
        &mut l,
        request(ResourceKind::AppTexture, Retention::Explicit, 10 * MIB),
    );
    destroy(&mut l, id, 0);
    destroy(&mut l, explicit, 0);
    assert_eq!(cache_held(&mem, 0), (0, 0));
}

/// Khung → Giữ lại tính tầng 3 đúng một lần, tầng 1 không đổi; gọi lần hai không tính thêm.
#[test]
fn retain_charges_soft_quota_once() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(1 << 40, 1 << 40);
    let id = commit(&mut l, frame(8 * MIB));
    let before = l.snapshot();
    assert_eq!(cache_held(&mem, 0), (0, 0));

    assert!(l.retain(id, &cache));
    assert_eq!(cache_held(&mem, 0), (8 * MIB, 0));
    assert_eq!(l.held_cache(&cache), 8 * MIB, "L2c");
    assert_eq!(l.snapshot(), before, "tier 1 untouched");

    assert!(!l.retain(id, &cache), "already retained");
    assert_eq!(cache_held(&mem, 0), (8 * MIB, 0), "charged once");

    // Rời Live trả tầng 3 như mọi mục Giữ lại.
    destroy(&mut l, id, 0);
    assert_eq!(cache_held(&mem, 0), (0, 0));
}

/// Tầng 3 từ chối, sai nhóm, hoặc id không còn sống: `false`, mục và mọi tổng ở nguyên.
#[test]
fn retain_refused_changes_nothing() {
    let mem = MemoryLedger::new();
    let (cache, other) = (engine_cache(&mem, 0), engine_cache(&mem, 1));
    let mut l = ledger(1 << 40, 1 << 40);
    let too_big = commit(&mut l, frame(cache.quota() + 1));
    let explicit = commit(
        &mut l,
        request(ResourceKind::AppTexture, Retention::Explicit, MIB),
    );
    let retained = commit(
        &mut l,
        request(
            ResourceKind::ViewportTarget,
            Retention::Retained(other.clone()),
            MIB,
        ),
    );
    let gone = commit(&mut l, frame(MIB));
    destroy(&mut l, gone, 0);
    let before = l.snapshot();

    assert!(!l.retain(too_big, &cache), "over the soft quota");
    assert_eq!(cache_held(&mem, 0), (0, 1), "asked exactly once");
    for (id, why) in [
        (explicit, "explicit group"),
        (retained, "retained in another cache"),
        (gone, "not live"),
    ] {
        assert!(!l.retain(id, &cache), "{why}");
    }
    assert_eq!(cache_held(&mem, 0), (0, 1), "tier 3 not asked again");
    assert_eq!(cache_held(&mem, 1), (MIB, 0));
    assert_eq!(l.snapshot(), before);

    // Mục bị từ chối vẫn ở nhóm Khung: cắt không đuổi nó, chủ vẫn huỷ được.
    assert_eq!(l.trim_cache(&cache, &NoPins).evicted, 0);
    assert!(!l.unretain(too_big), "still in the frame group");
    destroy(&mut l, too_big, 0);
}

/// Tầng 3 thiếu chỗ: `false`, không đuổi mục nào của cache dù đuổi được.
#[test]
fn retain_does_not_evict() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(1 << 40, 1 << 40);
    let quota = cache.quota();
    let idle = commit(&mut l, frame(quota));
    assert!(l.retain(idle, &cache), "exactly the quota fits");
    let next = commit(&mut l, frame(MIB));
    let before = l.snapshot();

    assert!(!l.retain(next, &cache));
    assert!(l.take_evictions().is_empty(), "nothing evicted");
    assert_eq!(l.snapshot(), before);
    assert_eq!(cache_held(&mem, 0), (quota, 1));

    // Đối chứng: cùng thiếu hụt đó, đường cấp Giữ lại đuổi được `idle`.
    let layer = request(
        ResourceKind::ViewportTarget,
        Retention::Retained(cache.clone()),
        MIB,
    );
    let _ = l.try_reserve(layer, &NoPins);
    assert_eq!(
        release_evicted(&mut l),
        vec![(idle, EvictionStep::SoftQuota)]
    );
}

/// Giữ lại → Khung trả tầng 3, tầng 1 không đổi; mục không còn bị đuổi và giữ lại được lần nữa.
#[test]
fn unretain_returns_tier3() {
    let mut mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(1 << 40, 1 << 40);
    let id = commit(
        &mut l,
        request(
            ResourceKind::ViewportTarget,
            Retention::Retained(cache.clone()),
            20 * MIB,
        ),
    );
    assert_eq!(cache_held(&mem, 0), (20 * MIB, 0));
    let before = l.snapshot();

    assert!(l.unretain(id));
    assert_eq!(cache_held(&mem, 0), (0, 0));
    assert_eq!(l.held_cache(&cache), 0, "L2c");
    assert_eq!(l.snapshot(), before, "tier 1 untouched");
    assert!(!l.unretain(id), "already in the frame group");
    assert_eq!(cache_held(&mem, 0), (0, 0), "returned once");

    assert!(l.retain(id, &cache));
    assert!(l.unretain(id));
    mem.set_memory_profile(MemoryProfile::LowMemory); // GpuLayer 16 MiB.
    assert_eq!(l.trim_cache(&cache, &NoPins).evicted, 0, "never evicted");
    destroy(&mut l, id, 0);
    assert_eq!(cache_held(&mem, 0), (0, 0));
    assert!(!l.unretain(id), "not live");
}

#[test]
fn grant_dropped_while_unwinding_is_refunded() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(1 << 40, 1 << 40);
    let request = request(
        ResourceKind::LayerCache,
        Retention::Retained(cache.clone()),
        MIB,
    )
    .with_cpu_scratch(7);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _grant = l.try_reserve(request, &NoPins).expect("fits");
        // `resume_unwind` không gọi panic hook: unwind thật mà không in thông điệp panic.
        std::panic::resume_unwind(Box::new("allocation failed after the grant"));
    }));
    assert!(result.is_err());
    let s = l.snapshot();
    assert_eq!((s.reserved, s.cpu_reserved, s.open_grants), (0, 0, 0));
    assert_eq!(cache_held(&mem, 0).0, 0);
}

/// Đối tượng GPU giả: ghi lại lúc bị thả.
struct FakeGpu(std::rc::Rc<std::cell::Cell<bool>>);

impl Drop for FakeGpu {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

fn fake_gpu() -> (std::rc::Rc<std::cell::Cell<bool>>, FakeGpu) {
    let alive = std::rc::Rc::new(std::cell::Cell::new(true));
    (std::rc::Rc::clone(&alive), FakeGpu(alive))
}

/// Codex wp-t1-r1 #1 và wp-t1-r2 #1, đường đuổi: thang đuổi một mục trong khi đối tượng GPU của mục
/// còn ở tay chủ. GPU xong mọi submit và bảo trì chạy cũng không trả byte; lần cấp mới không được
/// duyệt cho tới khi chủ thả đối tượng và nộp phiếu.
#[test]
fn evicted_bytes_stay_in_used_until_the_owner_confirms_the_release() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(100, 100);
    let pool = commit(
        &mut l,
        request(
            ResourceKind::ViewportTarget,
            Retention::Retained(cache.clone()),
            40,
        ),
    );
    let (alive, object) = fake_gpu();
    let mut owner = Some(object);
    // Mục LayerCache đuổi được: lời thử lại sai sẽ đuổi nó.
    let _layer = commit(
        &mut l,
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            40,
        ),
    );
    let app = commit(
        &mut l,
        request(ResourceKind::AppTexture, Retention::Explicit, 20),
    );
    // Thiếu 40: đuổi mục pool, nhưng đối tượng của nó còn sống ⇒ từ chối, byte vẫn trong `used`.
    assert_eq!(
        l.try_reserve(frame(40), &NoPins).err(),
        Some(Refusal::RendererBudget)
    );
    assert!(alive.get());
    assert_eq!(l.used(), 100, "used still covers the evicted object");
    assert_eq!((l.pending_release(), l.snapshot().releasing), (40, 40));
    let mut evicted = l.take_evictions();
    assert_eq!(
        evicted.iter().map(Eviction::id).collect::<Vec<_>>(),
        vec![pool]
    );
    let ticket = evicted.pop().expect("one eviction").ticket;
    // Thử lại trước khi chủ nộp phiếu: vẫn từ chối, không đuổi thêm; GPU xong mọi submit và bảo trì
    // vẫn không trả gì.
    assert_eq!(
        l.try_reserve(frame(40), &NoPins).err(),
        Some(Refusal::RendererBudget)
    );
    assert!(l.take_evictions().is_empty(), "no second eviction");
    assert_eq!(l.complete_up_to(0, u64::MAX), 0);
    assert_eq!(l.maintain(), 0);
    assert_eq!(l.used(), 100);
    // Phiếu không thuộc khoản Releasing nào (id của mục sống) là lỗi và không đổi gì.
    // Phiếu được trả lại cùng lỗi (Codex wp-t1-r3 #4).
    let forged = ReleaseTicket { id: app };
    assert!(!l.accepts(&forged));
    match l.confirm_released(forged) {
        Err(Rejected {
            error: Error::InvalidHandle(_),
            value,
        }) => assert_eq!(value.id(), app),
        other => panic!("forged ticket accepted: {other:?}"),
    }
    assert_eq!(l.used(), 100);
    // Chủ thả đối tượng rồi nộp phiếu.
    drop(owner.take());
    assert!(!alive.get());
    l.confirm_released(ticket).expect("releasing");
    assert_eq!(l.snapshot().releasing, 0);
    let grant = l
        .try_reserve(frame(40), &NoPins)
        .expect("fits once the owner released the object");
    assert_eq!(
        (l.used(), l.pending_release(), grant.gpu_bytes()),
        (100, 0, 40)
    );
}

/// Codex wp-t1-r2 #1, đường mất device: mất device không bỏ qua xác nhận của chủ. Mục sống và khoản
/// Releasing vẫn tính tới khi chủ thả và nộp phiếu; chỉ khoản AwaitingGpu (chủ đã thả) về ngay, và
/// sau mất device không còn chờ submit của device cũ.
#[test]
fn device_loss_does_not_skip_the_owner_confirmation() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(1000, 1000);
    let layer = |gpu| {
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            gpu,
        )
    };
    let live = commit(&mut l, layer(100));
    let releasing = commit(&mut l, layer(200));
    let awaiting = commit(&mut l, frame(300));
    for id in [live, releasing, awaiting] {
        l.touch(id, 7).expect("live"); // submit 7 của device sắp mất, không bao giờ xong.
    }
    let releasing_ticket = l.begin_release(releasing, 7).expect("live");
    destroy(&mut l, awaiting, 7);
    let open = l.try_reserve(frame(50), &NoPins).expect("open grant");
    assert_eq!(l.used(), 650);
    // Mất device: chỉ khoản chủ đã thả về.
    assert_eq!(l.device_lost(), 300);
    assert_eq!(
        (
            l.used(),
            l.held(ResourceKind::LayerCache),
            l.snapshot().releasing
        ),
        (350, 100, 200)
    );
    assert_eq!(l.maintain(), 0, "the owner still holds two objects");
    assert_eq!(cache_held(&mem, 0).0, 100, "the live entry keeps its quota");
    // Grant mở trước mất device commit bình thường: đối tượng có thật, chủ giữ nó.
    let committed = open.object_created().commit();
    assert_eq!(l.held(ResourceKind::EffectTransient), 50);
    // Chủ thả từng đối tượng rồi nộp phiếu: về ngay ở lần bảo trì, không chờ submit 7.
    l.confirm_released(releasing_ticket).expect("releasing");
    assert_eq!(l.maintain(), 200);
    destroy(&mut l, live, 7);
    destroy(&mut l, committed, 0);
    assert_eq!(l.maintain(), 150);
    assert_eq!(l.used(), 0);
    assert_eq!(cache_held(&mem, 0).0, 0);
    // Huỷ lần hai vẫn là lỗi; ô tái dùng không làm id cũ chạm được mục mới.
    assert!(matches!(
        l.begin_release(live, 0),
        Err(Error::InvalidHandle(_))
    ));
    let fresh = commit(&mut l, frame(100));
    assert!(matches!(
        l.begin_release(live, 0),
        Err(Error::InvalidHandle(_))
    ));
    assert_eq!(l.held(ResourceKind::EffectTransient), 100);
    destroy(&mut l, fresh, 0);
}

/// `HeldGrant::begin_release` (đối tượng đã tạo, chưa có kết quả GPU, bị huỷ) đi qua cùng vòng đời:
/// byte không hoàn trả thẳng mà vào Releasing tới khi chủ nộp phiếu, rồi chờ GPU.
#[test]
fn releasing_an_open_grant_waits_for_the_owner_and_the_gpu() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(1000, 1000);
    let grant = l
        .try_reserve(
            request(
                ResourceKind::LayerCache,
                Retention::Retained(cache.clone()),
                64,
            )
            .with_cpu_scratch(8),
            &NoPins,
        )
        .expect("fits");
    let ticket = grant.object_created().begin_release(4);
    let s = l.snapshot();
    assert_eq!(
        (s.reserved, s.cpu_reserved, s.open_grants, s.live),
        (0, 0, 0, 0)
    );
    assert_eq!((s.used, s.releasing), (64, 64));
    assert_eq!(cache_held(&mem, 0).0, 0, "soft quota returned at release");
    assert_eq!(
        l.complete_up_to(0, 4),
        0,
        "the owner still holds the object"
    );
    l.confirm_released(ticket).expect("releasing");
    assert_eq!(l.maintain(), 64);
    assert_eq!(l.used(), 0);
}

#[test]
fn trim_evicts_lru_unpinned_entries_down_to_the_quota() {
    let mut mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(1 << 40, 1 << 40);
    let layer = || {
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            8 * MIB,
        )
    };
    let ids: Vec<_> = (0..4).map(|_| commit(&mut l, layer())).collect();
    mem.set_memory_profile(MemoryProfile::LowMemory); // GpuLayer 16 MiB.
    assert_eq!(cache.quota(), 16 * MIB);
    let pins = |id: ResourceId| id != ids[0];
    let outcome = l.trim_cache(&cache, &pins);
    assert_eq!(
        outcome,
        TrimOutcome {
            evicted: 16 * MIB,
            pinned_over_quota: 0
        }
    );
    assert_eq!(
        release_evicted(&mut l),
        vec![(ids[1], EvictionStep::Trim), (ids[2], EvictionStep::Trim)]
    );
    assert_eq!(cache_held(&mem, 0).0, 16 * MIB);
}

/// Codex wp-t1-r6 #4: bộ lọc (mã của người gọi, có thể có tác dụng phụ) **không** được gọi khi yêu
/// cầu Giữ lại vừa cả trần cứng lẫn hạn mức mềm; được gọi khi phải đuổi.
#[test]
fn the_filter_is_called_only_when_an_eviction_may_be_needed() {
    let mut mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    mem.set_memory_profile(MemoryProfile::LowMemory); // GpuLayer 16 MiB.
    assert_eq!(cache.quota(), 16 * MIB);
    let mut l = ledger(64 * MIB, MIB);
    let layer = |gpu| {
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            gpu,
        )
    };
    let old = commit(&mut l, layer(4 * MIB));
    let calls = std::cell::Cell::new(0u32);
    let counting = |_: ResourceId| {
        calls.set(calls.get() + 1);
        true
    };
    // 4 + 4 ≤ 16 và ≤ 64: không cần đuổi.
    let open = l.try_reserve(layer(4 * MIB), &counting).expect("fits");
    assert_eq!(calls.get(), 0, "room in the GPU budget and in the quota");
    // Đúng biên hạn mức: 4 + 4 + 8 = 16.
    let exact = l.try_reserve(layer(8 * MIB), &counting).expect("fits");
    assert_eq!(calls.get(), 0, "exactly the quota");
    drop(exact);
    // 4 + 4 + 9 > 16: phải đuổi `old`.
    let _grant = l
        .try_reserve(layer(9 * MIB), &counting)
        .expect("evicts old");
    assert!(calls.get() >= 1, "the quota is short: the filter is asked");
    assert_eq!(
        release_evicted(&mut l),
        vec![(old, EvictionStep::SoftQuota)]
    );
    drop(open);
    // Trần cứng thiếu (nhóm Khung, không có tầng 3): hỏi bộ lọc cho thang.
    calls.set(0);
    let _pool = commit(
        &mut l,
        request(
            ResourceKind::ViewportTarget,
            Retention::Retained(cache.clone()),
            0,
        ),
    );
    assert!(l.try_reserve(frame(60 * MIB), &counting).is_err());
    assert!(
        calls.get() >= 1,
        "the GPU budget is short: the filter is asked"
    );
}

/// Codex wp-t1-r6 #4, ca biên của phép đo trước: tầng 3 còn bị từ chối bởi **trần của loại**
/// (`GpuLayer`) dù cache của yêu cầu còn dưới hạn mức của nó (cache khác đang vượt hạn mức). Khi đó
/// đuổi LRU của chính cache vẫn giúp được, nên bộ lọc phải được hỏi: phép đo trước dùng đúng phép
/// tính của `MemoryLedger::try_reserve`, không chỉ `held` của cache so với hạn mức của nó.
#[test]
fn the_filter_is_asked_when_only_the_kind_limit_is_short() {
    let mut mem = MemoryLedger::new();
    mem.set_memory_profile(MemoryProfile::LowMemory); // GpuLayer 16 MiB.
    let a = engine_cache(&mem, 0);
    let mut l = ledger(1 << 40, 1 << 40);
    let layer = |cache: &EngineCache, gpu| {
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            gpu,
        )
    };
    let _big = commit(&mut l, layer(&a, 15 * MIB));
    let b = engine_cache(&mem, 1);
    assert_eq!(
        (a.quota(), b.quota()),
        (8 * MIB, 8 * MIB),
        "A is now over its quota"
    );
    let small = commit(&mut l, layer(&b, MIB));
    // B: 1 + 1 ≤ 8, nhưng loại: 15 + 1 + 1 > 16.
    let calls = std::cell::Cell::new(0u32);
    let counting = |_: ResourceId| {
        calls.set(calls.get() + 1);
        true
    };
    let _grant = l
        .try_reserve(layer(&b, MIB), &counting)
        .expect("evicts B's own LRU entry");
    assert!(calls.get() >= 1);
    assert_eq!(
        release_evicted(&mut l),
        vec![(small, EvictionStep::SoftQuota)]
    );
}

/// Codex wp-t1-r5 #1 (ví dụ của Codex, thu nhỏ theo hạn mức `LowMemory`): `held` của cache gồm cả
/// tầng 3 của grant mở (ADR 0015 L2c). Mục sống 12 MiB + grant mở 12 MiB, hạn mức hạ xuống 16 MiB:
/// cắt phải đuổi mục sống, nếu không tổng giữ 24 MiB vượt hạn mức và vẫn vượt sau khi grant commit.
#[test]
fn trim_counts_open_grants_toward_the_quota() {
    let mut mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(1 << 40, 1 << 40);
    let layer = || {
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            12 * MIB,
        )
    };
    let live = commit(&mut l, layer());
    let open = l.try_reserve(layer(), &NoPins).expect("fits the quota");
    assert_eq!(cache_held(&mem, 0).0, 24 * MIB, "L2c: live + open grant");
    mem.set_memory_profile(MemoryProfile::LowMemory);
    assert_eq!(cache.quota(), 16 * MIB);
    let outcome = l.trim_cache(&cache, &NoPins);
    assert_eq!(
        outcome,
        TrimOutcome {
            evicted: 12 * MIB,
            pinned_over_quota: 0
        },
        "the open grant counts toward the quota"
    );
    assert_eq!(release_evicted(&mut l), vec![(live, EvictionStep::Trim)]);
    assert_eq!(cache_held(&mem, 0).0, 12 * MIB);
    assert_eq!(l.held_cache(&cache), 12 * MIB, "L2c: the open grant alone");
    let _id = open.object_created().commit();
    assert!(
        cache_held(&mem, 0).0 <= cache.quota(),
        "still within the quota after the commit"
    );
}

/// Hạn mức giảm khi phần vượt nằm ở grant mở hoặc mục bị pin (ADR 0015 QĐ-14): không đuổi được,
/// phần vượt báo thành nợ `pinned_over_quota`. Sau khi grant commit và pin nhả, lần cắt kế tiếp trả
/// hết nợ.
#[test]
fn trim_reports_open_grants_and_pins_as_over_quota_debt() {
    let mut mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(1 << 40, 1 << 40);
    let layer = |gpu| {
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            gpu,
        )
    };
    let pinned = commit(&mut l, layer(8 * MIB));
    let open = l
        .try_reserve(layer(16 * MIB), &NoPins)
        .expect("fits the quota");
    mem.set_memory_profile(MemoryProfile::LowMemory);
    assert_eq!(cache.quota(), 16 * MIB);
    let pins = |id: ResourceId| id != pinned;
    assert_eq!(
        l.trim_cache(&cache, &pins),
        TrimOutcome {
            evicted: 0,
            pinned_over_quota: 8 * MIB
        },
        "nothing can be evicted: the debt is the whole excess"
    );
    assert_eq!(l.held_cache(&cache), 24 * MIB);
    assert_eq!(cache_held(&mem, 0).0, 24 * MIB);
    let committed = open.object_created().commit();
    // Pin nhả: mục cũ nhất (LRU) bị đuổi trước, nợ về 0.
    assert_eq!(
        l.trim_cache(&cache, &NoPins),
        TrimOutcome {
            evicted: 8 * MIB,
            pinned_over_quota: 0
        }
    );
    assert_eq!(release_evicted(&mut l), vec![(pinned, EvictionStep::Trim)]);
    assert_eq!(l.held_cache(&cache), 16 * MIB);
    destroy(&mut l, committed, 0);
    assert_eq!((l.held_cache(&cache), cache_held(&mem, 0).0), (0, 0));
}

#[test]
fn a_thousand_create_destroy_cycles_return_the_ledger_to_zero() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(64 * MIB, 64 * MIB);
    for cycle in 1..=1_000u64 {
        let app = commit(
            &mut l,
            request(ResourceKind::AppTexture, Retention::Explicit, 4 * MIB).with_cpu_scratch(MIB),
        );
        let layer = commit(
            &mut l,
            request(
                ResourceKind::LayerCache,
                Retention::Retained(cache.clone()),
                MIB,
            ),
        );
        l.touch(layer, cycle).expect("live");
        destroy(&mut l, app, cycle);
        destroy(&mut l, layer, cycle);
        if cycle % 7 == 0 {
            l.complete_up_to(0, cycle);
        }
    }
    l.complete_up_to(0, 1_000);
    let s = l.snapshot();
    assert_eq!(
        (
            s.used,
            s.held_total,
            s.reserved,
            s.cpu_reserved,
            s.pending_release,
            s.live
        ),
        (0, 0, 0, 0, 0, 0)
    );
    assert_eq!(cache_held(&mem, 0).0, 0);
    let state = lock(&l.shared);
    assert!(state.entries.slot_count() <= 2, "slots are reused");
    assert!(state.releasing.is_empty() && state.awaiting_gpu.is_empty());
}

/// Codex wp-t1-r3 #1: ô của mục được dành cùng lúc với byte. Bảng đầy ⇒ từ chối **trước** khi đối
/// tượng GPU được tạo và trước mọi việc đuổi; grant đã có thì commit và release không thể lỗi, kể cả
/// khi bảng đầy lúc đó.
#[test]
fn table_slots_are_reserved_with_the_grant_so_commit_cannot_fail() {
    let mem = MemoryLedger::new();
    let cache = engine_cache(&mem, 0);
    let mut l = ledger(100, 100);
    // Một mục đuổi được: lần cấp bị từ chối vì bảng đầy không được đuổi nó.
    let _layer = commit(
        &mut l,
        request(
            ResourceKind::LayerCache,
            Retention::Retained(cache.clone()),
            60,
        ),
    );
    let open = l.try_reserve(frame(20), &NoPins).expect("fits");
    let pending = l.try_reserve(frame(20), &NoPins).expect("fits");
    // Bảng đầy: 1 mục sống + 2 grant mở.
    l.set_max_entries(3);
    let before = l.snapshot();
    assert_eq!(
        l.try_reserve(frame(30), &NoPins).err(),
        Some(Refusal::TableFull)
    );
    assert!(
        l.take_evictions().is_empty(),
        "no eviction for a full table"
    );
    assert_eq!(l.snapshot(), before, "a full table changes nothing");
    // Đối tượng của hai grant đã tồn tại: commit và release thành công dù bảng đầy, byte giữ nguyên
    // trong `used`.
    let id = open.object_created().commit();
    let ticket = pending.object_created().begin_release(5);
    let s = l.snapshot();
    assert_eq!(
        (s.used, s.held_total, s.releasing, s.reserved),
        (100, 80, 20, 0)
    );
    l.confirm_released(ticket).expect("releasing");
    l.complete_up_to(0, 5);
    destroy(&mut l, id, 0);
    assert_eq!(l.maintain(), 20);
    assert_eq!(l.used(), 60);
}

/// Codex wp-t1-r3 #2: chỉ số submit của device mới bắt đầu lại; tiến độ của device cũ không được
/// làm submit mới bị coi là xong.
#[test]
fn device_loss_resets_completion_for_the_new_device() {
    let mut l = ledger(1000, 1000);
    let old = commit(&mut l, frame(100));
    l.touch(old, 50).expect("live");
    assert_eq!(l.epoch(), 0);
    l.note_completed(0, 50);
    assert_eq!(l.device_lost(), 0);
    assert_eq!((l.epoch(), l.snapshot().completed), (1, 0));
    // Device mới đánh số lại từ 1: mục mới dùng ở submit 5, chủ thả và nộp phiếu.
    let fresh = commit(&mut l, frame(200));
    l.touch(fresh, 5).expect("live");
    destroy(&mut l, fresh, 5);
    assert_eq!(l.maintain(), 0, "submit 5 of the new device is not done");
    assert_eq!(l.used(), 300);
    // Device mới xong submit 5.
    assert_eq!(l.complete_up_to(1, 5), 200);
    destroy(&mut l, old, 50);
    assert_eq!(l.maintain(), 100, "the lost device has nothing to wait for");
    assert_eq!(l.used(), 0);
}

/// Codex wp-t1-r3 #2: callback muộn của device đã mất (mốc lớn) bị bỏ; nó không làm submit nhỏ hơn
/// của device mới bị coi là xong.
#[test]
fn late_completion_from_a_lost_device_is_ignored() {
    let mut l = ledger(1000, 1000);
    l.device_lost();
    let fresh = commit(&mut l, frame(64));
    l.touch(fresh, 3).expect("live");
    destroy(&mut l, fresh, 3);
    assert_eq!(l.complete_up_to(0, 1_000), 0, "callback of the lost device");
    l.note_completed(0, u64::MAX);
    assert_eq!(l.maintain(), 0);
    assert_eq!(l.snapshot().completed, 0);
    // Callback lộn xộn của device hiện tại: mốc cũ hơn không lùi tiến độ.
    l.note_completed(1, 2);
    l.note_completed(1, 1);
    assert_eq!(l.maintain(), 0);
    assert_eq!(l.complete_up_to(1, 3), 64);
}

/// Codex wp-t1-r3 #4: phiếu nộp nhầm sổ bị kiểm trước khi tiêu thụ và được trả lại; hai sổ không
/// đổi; nộp lại ở sổ đúng vẫn trả byte.
#[test]
fn a_ticket_sent_to_the_wrong_ledger_comes_back_and_still_confirms() {
    let mut a = ledger(1000, 1000);
    let mut b = ledger(1000, 1000);
    // Cùng chỉ số ô và thế hệ ở hai sổ: chỉ id của sổ phân biệt hai phiếu.
    let in_a = commit(&mut a, frame(100));
    let in_b = commit(&mut b, frame(300));
    let ticket_a = a.begin_release(in_a, 0).expect("live");
    let ticket_b = b.begin_release(in_b, 0).expect("live");
    let before = (a.snapshot(), b.snapshot());
    assert!(!b.accepts(&ticket_a));
    let ticket_a = match b.confirm_released(ticket_a) {
        Err(Rejected {
            error: Error::InvalidHandle(_),
            value,
        }) => value,
        other => panic!("ledger b accepted a ticket of ledger a: {other:?}"),
    };
    assert_eq!(
        (a.snapshot(), b.snapshot()),
        before,
        "neither ledger changed"
    );
    assert_eq!(b.maintain(), 0, "b's own entry still waits for its owner");
    a.confirm_released(ticket_a).expect("the right ledger");
    assert_eq!((a.maintain(), a.used()), (100, 0));
    b.confirm_released(ticket_b).expect("releasing");
    assert_eq!((b.maintain(), b.used()), (300, 0));
}

#[test]
fn rng_is_deterministic() {
    let mut a = Rng::new(42);
    let mut b = Rng::new(42);
    let xs: Vec<_> = (0..4).map(|_| a.next()).collect();
    assert_eq!(xs, (0..4).map(|_| b.next()).collect::<Vec<_>>());
    assert_ne!(xs[0], xs[1]);
}

/// Chạy `body` trên luồng riêng; không trả về trong 20 s là deadlock (luồng kẹt bị bỏ lại).
fn within_deadline(name: &'static str, body: impl FnOnce() + Send + 'static) {
    use std::sync::mpsc::{RecvTimeoutError, channel};
    let (done, wait) = channel();
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            body();
            let _ = done.send(());
        })
        .expect("spawn");
    match wait.recv_timeout(std::time::Duration::from_secs(20)) {
        Ok(()) => {}
        Err(RecvTimeoutError::Timeout) => panic!("{name}: deadlock, no return within 20 s"),
        Err(RecvTimeoutError::Disconnected) => panic!("{name}: the body panicked"),
    }
}

/// Codex wp-t1-r4 #2, đường thang (bước 1–3): bộ lọc `Evictable` là mã của người gọi; nó thả một
/// grant đang mở của cùng sổ (`Drop` khoá sổ). Sổ không được giữ khoá khi gọi bộ lọc. Sau bộ lọc,
/// sổ tính lại dưới khoá: grant đã thả trả chỗ nên yêu cầu vừa mà không cần đuổi.
#[test]
fn eviction_filter_that_drops_an_open_grant_does_not_deadlock_the_ladder() {
    within_deadline("ladder", || {
        let mem = MemoryLedger::new();
        let cache = engine_cache(&mem, 0);
        let mut l = ledger(4 * MIB, MIB);
        let layer = request(
            ResourceKind::LayerCache,
            Retention::Retained(cache),
            2 * MIB,
        );
        let _victim = l
            .try_reserve(layer, &NoPins)
            .expect("fits")
            .object_created()
            .commit();
        let open = std::cell::RefCell::new(Some(l.try_reserve(frame(MIB), &NoPins).expect("fits")));
        let filter = |_: ResourceId| {
            drop(open.borrow_mut().take());
            true
        };
        // 2 + 1 + 2 > 4: cần đuổi; bộ lọc thả grant 1 MiB nên 2 + 2 vừa mà không đuổi gì.
        let grant = l
            .try_reserve(frame(2 * MIB), &filter)
            .expect("fits after the filter");
        assert!(
            l.take_evictions().is_empty(),
            "the state is re-checked after the filter"
        );
        assert_eq!((l.used(), grant.gpu_bytes()), (4 * MIB, 2 * MIB));
    });
}

/// Codex wp-t1-r4 #2, đường tầng 3 (`cache_candidates`): bộ lọc thả grant mở của cùng sổ.
#[test]
fn eviction_filter_that_drops_an_open_grant_does_not_deadlock_the_soft_quota() {
    within_deadline("soft quota", || {
        let mem = MemoryLedger::new();
        let cache = engine_cache(&mem, 0);
        let mut l = ledger(1 << 40, 1 << 40);
        let quota = cache.quota();
        let layer = |gpu| {
            request(
                ResourceKind::LayerCache,
                Retention::Retained(cache.clone()),
                gpu,
            )
        };
        let old = l
            .try_reserve(layer(quota / 2), &NoPins)
            .expect("fits")
            .object_created()
            .commit();
        let open = std::cell::RefCell::new(Some(l.try_reserve(frame(MIB), &NoPins).expect("fits")));
        let filter = |_: ResourceId| {
            drop(open.borrow_mut().take());
            true
        };
        let _grant = l
            .try_reserve(layer(quota / 2 + 1), &filter)
            .expect("evicts old");
        let evicted: Vec<_> = release_evicted(&mut l).iter().map(|e| e.0).collect();
        assert_eq!(evicted, vec![old]);
        assert!(open.borrow().is_none());
    });
}

/// Codex wp-t1-r4 #2, đường cắt (`trim_cache`): bộ lọc thả grant mở của cùng sổ.
#[test]
fn eviction_filter_that_drops_an_open_grant_does_not_deadlock_trim() {
    within_deadline("trim", || {
        let mem = MemoryLedger::new();
        let cache = engine_cache(&mem, 0);
        let mut l = ledger(1 << 40, 1 << 40);
        let quota = cache.quota();
        let layer = |gpu| {
            request(
                ResourceKind::LayerCache,
                Retention::Retained(cache.clone()),
                gpu,
            )
        };
        let a = l
            .try_reserve(layer(quota / 2), &NoPins)
            .expect("fits")
            .object_created()
            .commit();
        let _b = l
            .try_reserve(layer(quota / 2), &NoPins)
            .expect("fits")
            .object_created()
            .commit();
        let open = std::cell::RefCell::new(Some(l.try_reserve(frame(MIB), &NoPins).expect("fits")));
        let filter = |_: ResourceId| {
            drop(open.borrow_mut().take());
            true
        };
        let mut mem = mem;
        mem.set_memory_profile(MemoryProfile::LowMemory);
        assert!(l.trim_cache(&cache, &filter).evicted > 0);
        let evicted: Vec<_> = release_evicted(&mut l).iter().map(|e| e.0).collect();
        assert_eq!(evicted.first(), Some(&a), "LRU first");
        assert!(open.borrow().is_none());
    });
}

/// D26, ca cố định cho N9 (r5: mô hình sở hữu chỉ bắt N9 khi chuỗi ngẫu nhiên tình cờ dựng được ca
/// này; r5 đổi chuỗi và N9 sống): mục commit **trong lúc** bộ lọc chạy không có trong tập id đã hỏi,
/// nên không bị đuổi ở lời gọi đó, kể cả khi cache vẫn vượt hạn mức. Phần của nó là nợ.
#[test]
fn an_entry_committed_inside_the_filter_is_not_evicted_by_that_call() {
    within_deadline("committed inside the filter", || {
        let mut mem = MemoryLedger::new();
        let cache = engine_cache(&mem, 0);
        let mut l = ledger(1 << 40, 1 << 40);
        let layer = || {
            request(
                ResourceKind::LayerCache,
                Retention::Retained(cache.clone()),
                8 * MIB,
            )
        };
        let old = commit(&mut l, layer());
        let held = std::cell::RefCell::new(Some(
            l.try_reserve(layer(), &NoPins)
                .expect("fits")
                .object_created(),
        ));
        let committed = std::cell::Cell::new(None);
        let filter = |_: ResourceId| {
            if let Some(grant) = held.borrow_mut().take() {
                committed.set(Some(grant.commit()));
            }
            true
        };
        mem.set_memory_pressure(MemoryPressure::Hidden); // GpuLayer về 0.
        assert_eq!(cache.quota(), 0);
        assert_eq!(
            l.trim_cache(&cache, &filter),
            TrimOutcome {
                evicted: 8 * MIB,
                pinned_over_quota: 8 * MIB
            },
            "only the entry that was asked is evicted"
        );
        assert_eq!(release_evicted(&mut l), vec![(old, EvictionStep::Trim)]);
        assert!(committed.get().is_some());
        assert_eq!(l.held_cache(&cache), 8 * MIB);
    });
}

/// Kiểm kê r4 (`changes/WP-T1.md` mục 3.4, dòng L15, L16): `HeldGrant` (đối tượng đã tồn tại) hay
/// phiếu giải phóng bị bỏ mà không gọi gì thì byte **không bao giờ** rời sổ, kể cả sau khi GPU xong,
/// mất device và bảo trì: đếm thừa, không bao giờ thiếu.
#[test]
fn abandoned_held_grants_and_tickets_never_return_bytes() {
    let mut l = ledger(1000, 1000);
    let held = l
        .try_reserve(frame(100), &NoPins)
        .expect("fits")
        .object_created();
    drop(held);
    let id = commit(&mut l, frame(50));
    let ticket = l.begin_release(id, 0).expect("live");
    drop(ticket);
    l.complete_up_to(0, u64::MAX);
    l.device_lost();
    l.maintain();
    let s = l.snapshot();
    assert_eq!((s.used, s.reserved, s.releasing), (150, 100, 50));
    // Ô của grant bị bỏ cũng nằm lại (bảng nhỏ đi một ô, không bao giờ cấp trùng).
    assert_eq!(s.open_grants, 1);
    l.set_max_entries(1);
    assert_eq!(
        l.try_reserve(frame(1), &NoPins).err(),
        Some(Refusal::TableFull)
    );
}

/// Kiểm kê r4, dòng L11 (thế hệ device của mục): device mất giữa lúc cấp và lúc tạo đối tượng. Đối
/// tượng thuộc device **mới**, nên byte chờ submit của device mới, không được coi là "device đã mất".
#[test]
fn an_object_created_after_device_loss_waits_for_the_new_device() {
    let mut l = ledger(1000, 1000);
    let grant = l.try_reserve(frame(100), &NoPins).expect("fits");
    l.device_lost();
    let id = grant.object_created().commit();
    l.touch(id, 5).expect("live");
    let ticket = l.begin_release(id, 5).expect("live");
    l.confirm_released(ticket).expect("releasing");
    assert_eq!(l.maintain(), 0, "submit 5 of the new device is not done");
    assert_eq!(l.complete_up_to(l.epoch(), 5), 100);
    assert_eq!(l.used(), 0);
}
