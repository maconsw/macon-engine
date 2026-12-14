//! T-ledger (ADR 0015 mục 7): mô hình tham chiếu ngẫu nhiên (seed cố định, xorshift tự viết) chạy
//! song song với `ResourceLedger`, cộng các ca cố định.
//!
//! Mô hình giữ **danh sách** mục sống, khoản Releasing, khoản AwaitingGpu và grant mở, rồi tính mọi
//! tổng bằng phép cộng lại từ đầu sau mỗi thao tác (không bộ đếm tăng dần, không bảng tay cầm).
//! Tầng 3 dùng một `MemoryLedger` riêng của mô hình với các cache trùng tên: hai sổ nhận cùng chuỗi
//! lời gọi thì cho cùng `held` và cùng `reserve_denied`, nên mọi khác biệt ở cách gọi tầng 3 lộ ra.
//!
//! Bộ chạy còn đóng vai **chủ tài nguyên**: giữ danh sách đối tượng GPU (chủ còn giữ, hoặc đã thả mà
//! GPU chưa xong) và các phiếu giải phóng chưa nộp (từ huỷ, đuổi và `ResourceGrant::release`). Sau
//! **mọi** thao tác nó kiểm `used ≥ Σ byte đối tượng còn sống`, ở cả đường huỷ, đuổi và mất device
//! (Codex wp-t1-r1 #1, wp-t1-r2 #1). Đối tượng chỉ được thả khi bộ chạy chọn bước "chủ thả và nộp
//! phiếu".

use std::collections::HashSet;

use super::*;
use crate::memory::{CacheDesc, CacheKind, MemoryLedger, MemoryPressure, MemoryProfile};
use crate::resource::table::next_renderer_id;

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
    completed: u64,
    epoch: u64,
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

    /// GPU không còn chạm mục: device của nó đã mất, hoặc submit cuối đã xong.
    fn done(&self, epoch: u64, last_submit: u64) -> bool {
        epoch != self.epoch || last_submit <= self.completed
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
        let (epoch, completed) = (self.epoch, self.completed);
        self.awaiting
            .retain(|a| a.epoch == epoch && a.last_submit > completed);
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
        gpu: u64,
        cpu: u64,
        pins: &HashSet<ResourceId>,
    ) -> Result<(), Refusal> {
        let cpu_used: u64 = self.grants.iter().map(|g| g.cpu).sum();
        if cpu_used + cpu > self.budget.max_cpu_bytes {
            return Err(Refusal::RendererBudget);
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
            gpu,
            cpu,
            tier3,
            epoch: self.epoch,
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

    /// Commit luôn thành công, kể cả sau mất device (mục giữ thế hệ device lúc cấp).
    fn commit(&mut self, index: usize, id: ResourceId) {
        let grant = self.grants.remove(index);
        self.clock += 1;
        self.entries.push(MEntry {
            id,
            kind: grant.kind,
            cache: grant.cache,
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

    fn trim(&mut self, c: usize, pins: &HashSet<ResourceId>) {
        let quota = self.links[c].quota();
        let mut held: u64 = self
            .entries
            .iter()
            .filter(|e| e.cache == Some(c))
            .map(|e| e.gpu)
            .sum();
        let mut candidates: Vec<(u64, ResourceId)> = self
            .entries
            .iter()
            .filter(|e| e.cache == Some(c) && !pins.contains(&e.id))
            .map(|e| (e.last_used, e.id))
            .collect();
        candidates.sort_by_key(|c| c.0);
        for (_, id) in candidates {
            if held <= quota {
                break;
            }
            held -= self.evict(id, EvictionStep::Trim);
        }
    }

    /// Mất device: chỉ bỏ điều kiện chờ GPU của thế hệ cũ rồi bảo trì.
    fn device_lost(&mut self) {
        self.epoch += 1;
        self.maintain();
    }
}

/// Một đối tượng GPU mà chủ tài nguyên còn giữ, hoặc đã thả nhưng GPU chưa xong.
struct Object {
    id: ResourceId,
    gpu: u64,
    /// `Some((epoch, k))`: chủ đã thả; bộ nhớ về khi GPU xong submit `k` của thế hệ `epoch` (hoặc
    /// device đó mất).
    freed: Option<(u64, u64)>,
}

/// Bộ chạy: cài đặt, mô hình, các grant mở song song (cùng chỉ số), các sổ phụ và phía chủ tài
/// nguyên (đối tượng GPU, phiếu chưa nộp).
struct Harness {
    ledger: ResourceLedger,
    grants: Vec<ResourceGrant>,
    model: Model,
    mem: MemoryLedger,
    model_mem: MemoryLedger,
    caches: Vec<EngineCache>,
    submit: u64,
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
        Self {
            ledger: ResourceLedger::new(next_renderer_id(), budget),
            grants: Vec::new(),
            model: Model {
                budget,
                next_budget: None,
                entries: Vec::new(),
                releasing: Vec::new(),
                awaiting: Vec::new(),
                grants: Vec::new(),
                clock: 0,
                completed: 0,
                epoch: 0,
                links,
                evictions: 0,
                evicted: Vec::new(),
            },
            mem,
            model_mem,
            caches,
            submit: 0,
            objects: Vec::new(),
            tickets: Vec::new(),
        }
    }

    /// GPU đã xong tới `completed` (hoặc device cũ đã mất): bộ nhớ của mọi đối tượng đã thả trước
    /// mốc đó về.
    fn gpu_completed(&mut self) {
        let model = &self.model;
        self.objects
            .retain(|o| o.freed.is_none_or(|(epoch, k)| !model.done(epoch, k)));
    }

    /// Chủ thả đối tượng của phiếu thứ `index` rồi nộp phiếu.
    fn owner_releases(&mut self, index: usize) {
        let ticket = self.tickets.remove(index);
        let id = ticket.id();
        let r = self
            .model
            .releasing
            .iter()
            .find(|r| r.id == id)
            .expect("releasing");
        let freed = Some((r.epoch, r.last_submit));
        let object = self
            .objects
            .iter_mut()
            .find(|o| o.id == id && o.freed.is_none())
            .expect("owner still holds the object");
        object.freed = freed;
        assert!(self.model.confirm(id));
        self.ledger.confirm_released(ticket).expect("releasing");
        self.gpu_completed();
    }

    fn begin_release(&mut self, id: ResourceId) {
        let submit = self.submit;
        let ticket = self.ledger.begin_release(id, submit).expect("live");
        assert_eq!(ticket.id(), id);
        self.model.leave_live(id, submit);
        // Chủ chưa thả đối tượng: nó vẫn sống.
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
        let open: u64 = self.grants.iter().map(ResourceGrant::gpu_bytes).sum();
        assert_eq!(s.reserved, open, "{context}: reserved vs open grants");
        assert_eq!(s.reserved, m.reserved(), "{context}: reserved");
        let open_cpu: u64 = self
            .grants
            .iter()
            .map(ResourceGrant::cpu_scratch_bytes)
            .sum();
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
        assert_eq!(s.completed, m.completed, "{context}: completed");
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
        // Byte trong sổ không bao giờ ít hơn bộ nhớ GPU còn bị giữ (Codex wp-t1-r1 #1, r2 #1).
        let alive: u64 = self.objects.iter().map(|o| o.gpu).sum();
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
            let live: u64 = m
                .entries
                .iter()
                .filter(|e| e.cache == Some(c))
                .map(|e| e.gpu)
                .sum();
            let open: u64 = m
                .grants
                .iter()
                .filter(|g| g.cache == Some(c))
                .map(|g| g.tier3)
                .sum();
            assert_eq!(real.0, live + open, "{context}: L2c cache {c}");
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
        let expected = self.model.reserve(kind, cache, gpu, cpu, pins);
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
                self.grants.push(grant);
            }
            Err(_) => {
                // L2a: không grant mở mới, tổng reservation không tăng; L2e: `used` không tăng.
                assert_eq!(after.reserved, before.reserved, "L2a reserved");
                assert_eq!(after.cpu_reserved, before.cpu_reserved, "L2a cpu");
                assert_eq!(after.open_grants, before.open_grants, "L2a open grants");
                assert!(after.used <= before.used, "L2e");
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

    fn commit(&mut self, index: usize) -> ResourceId {
        let grant = self.grants.remove(index);
        let gpu = grant.gpu_bytes();
        let id = grant.commit().expect("commit");
        self.model.commit(index, id);
        self.objects.push(Object {
            id,
            gpu,
            freed: None,
        });
        id
    }

    /// Đối tượng đã tạo, chưa có kết quả GPU, bị huỷ: `ResourceGrant::release` (cùng vòng đời).
    fn release_grant(&mut self, index: usize) {
        let submit = self.submit;
        let grant = self.grants.remove(index);
        let gpu = grant.gpu_bytes();
        let ticket = grant.release(submit).expect("release");
        let id = ticket.id();
        self.model.commit(index, id);
        self.model.leave_live(id, submit);
        self.objects.push(Object {
            id,
            gpu,
            freed: None,
        });
        self.tickets.push(ticket);
    }

    /// Thả grant chưa commit (tiêm lỗi cấp phát sau khi cấp: đối tượng chưa có). L2b: chỉ trừ phần
    /// của nó.
    fn drop_grant(&mut self, index: usize) {
        let before = self.ledger.snapshot();
        let grant = self.grants.remove(index);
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
        let op = rng.below(110);
        let context = format!("seed {seed} step {step} op {op}");
        match op {
            0..=29 => {
                let kind = ResourceKind::ALL[rng.below(8) as usize];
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
                h.drop_grant(i);
            }
            51..=52 if !h.grants.is_empty() => {
                let i = rng.below(h.grants.len() as u64) as usize;
                h.release_grant(i);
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
            }
            77..=83 => {
                let k = h.model.completed + rng.below(h.submit - h.model.completed + 1);
                h.ledger.note_completed(k);
                h.model.completed = h.model.completed.max(k);
                h.gpu_completed();
            }
            84..=87 => {
                let k = h.model.completed + rng.below(h.submit - h.model.completed + 1);
                let before = h.ledger.pending_release();
                let freed = h.ledger.complete_up_to(k);
                h.model.completed = h.model.completed.max(k);
                h.model.maintain();
                h.gpu_completed();
                assert_eq!(before - freed, h.model.pending_bytes(), "{context}: freed");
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
                h.ledger.trim_cache(&h.caches[c], &filter);
                h.model.trim(c, &pins);
            }
            97..=98 => {
                // Mất device: đối tượng chủ còn giữ vẫn sống (vẫn phải tính); đối tượng đã thả về.
                let before = h.ledger.pending_release();
                let freed = h.ledger.device_lost();
                h.model.device_lost();
                h.gpu_completed();
                assert_eq!(before - freed, h.model.pending_bytes(), "{context}: lost");
            }
            // Chủ thả một đối tượng rồi nộp phiếu (hoặc mọi phiếu, 30%).
            99..=109 if !h.tickets.is_empty() => {
                if rng.chance(30) {
                    while !h.tickets.is_empty() {
                        h.owner_releases(0);
                    }
                } else {
                    let i = rng.below(h.tickets.len() as u64) as usize;
                    h.owner_releases(i);
                }
            }
            _ => {}
        }
        h.check(&context);
    }
    // Đóng sổ: thả mọi grant, chủ thả mọi đối tượng có phiếu, huỷ mọi mục rồi thả, hoàn tất mọi
    // submit ⇒ sổ về 0 (L3).
    while !h.grants.is_empty() {
        h.drop_grant(0);
    }
    while !h.tickets.is_empty() {
        h.owner_releases(0);
    }
    for id in h.live_ids() {
        h.begin_release(id);
    }
    while !h.tickets.is_empty() {
        h.owner_releases(0);
    }
    h.ledger.complete_up_to(h.submit);
    h.model.completed = h.submit;
    h.model.maintain();
    h.gpu_completed();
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
    ResourceLedger::new(next_renderer_id(), ResourceBudget::new(max_gpu, max_cpu))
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
        .commit()
        .expect("commit")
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
    b.commit().expect("commit");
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
    l.note_completed(3);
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
    l.note_completed(1);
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
    assert_eq!(l.complete_up_to(u64::MAX), 0);
    assert_eq!(l.maintain(), 0);
    assert_eq!(l.used(), 100);
    // Phiếu không thuộc khoản Releasing nào (id của mục sống) là lỗi và không đổi gì.
    assert!(matches!(
        l.confirm_released(ReleaseTicket { id: app }),
        Err(Error::InvalidHandle(_))
    ));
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
    let committed = open.commit().expect("commit after device loss");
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

/// `ResourceGrant::release` (đối tượng đã tạo, chưa có kết quả GPU, bị huỷ) đi qua cùng vòng đời:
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
    let ticket = grant.release(4).expect("release");
    let s = l.snapshot();
    assert_eq!(
        (s.reserved, s.cpu_reserved, s.open_grants, s.live),
        (0, 0, 0, 0)
    );
    assert_eq!((s.used, s.releasing), (64, 64));
    assert_eq!(cache_held(&mem, 0).0, 0, "soft quota returned at release");
    assert_eq!(l.complete_up_to(4), 0, "the owner still holds the object");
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
    let evicted = l.trim_cache(&cache, &pins);
    assert_eq!(evicted, 16 * MIB);
    assert_eq!(
        release_evicted(&mut l),
        vec![(ids[1], EvictionStep::Trim), (ids[2], EvictionStep::Trim)]
    );
    assert_eq!(cache_held(&mem, 0).0, 16 * MIB);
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
            l.complete_up_to(cycle);
        }
    }
    l.complete_up_to(1_000);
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

#[test]
fn rng_is_deterministic() {
    let mut a = Rng::new(42);
    let mut b = Rng::new(42);
    let xs: Vec<_> = (0..4).map(|_| a.next()).collect();
    assert_eq!(xs, (0..4).map(|_| b.next()).collect::<Vec<_>>());
    assert_ne!(xs[0], xs[1]);
}
