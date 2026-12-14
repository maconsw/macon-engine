//! Mô hình sở hữu ngẫu nhiên (Codex wp-t1-r4, kiểm chứng độc lập): viết từ các bất biến của ADR 0015
//! (QĐ-4, QĐ-5) và ADR 0013 (QĐ-5), **không** từ cấu trúc của `ResourceLedger` hay `Textures`.
//!
//! Mô hình không đoán sổ chọn đuổi mục nào hay bảo trì lúc nào. Nó giữ **sự thật vật lý**: danh sách
//! đối tượng GPU (mỗi đối tượng giả ghi lại lúc bị thả bằng `Drop`), device đã tạo nó, submit cuối
//! chạm nó, chủ còn giữ không, chủ đã nộp phiếu chưa; và tiến độ GPU **thật** của mỗi device (luôn
//! `≥` mốc đã báo cho sổ). Sau **mọi** bước nó kiểm hai cận:
//! - cận dưới (an toàn): `used ≥ Σ byte đối tượng mà chủ còn giữ hoặc GPU thật còn có thể dùng`;
//! - cận trên (không giữ thừa mãi): `used ≤ Σ byte đối tượng chủ còn giữ hoặc chưa được trả theo
//!   tiến độ đã báo + Σ byte grant chưa có đối tượng`;
//!
//! cộng L1 (`used ≤ trần` ngay sau mỗi lần cấp), bộ lọc đuổi được tôn trọng (mục bị lọc, mục mới
//! commit trong lúc bộ lọc chạy không bị đuổi ở lời gọi đó), và lúc đóng: sổ về 0, kho rỗng.
//!
//! Tiêm lỗi tại mọi điểm: `make` trả lỗi hoặc panic (bắt unwind), kết quả tạo `Ok`/`OutOfMemory`/
//! `Validation`/`DeviceLost` (mất device báo trước, sau hoặc không báo cho sổ), cập nhật cùng đợt và
//! lỗi cập nhật, huỷ ở mọi trạng thái, thả nhầm sổ, grant bỏ trước khi có đối tượng, đối tượng tạo
//! sau khi mất device, bộ lọc **tái nhập** (thả grant mở, commit grant đã có đối tượng, trả CPU tạm
//! từ bên trong bộ lọc), mất device xen kẽ, callback hoàn tất lộn xộn (muộn từ device cũ, không đơn
//! điệu). Cả lần chạy nằm trên một luồng có hạn giờ: bộ lọc tái nhập mà sổ còn giữ khoá thì deadlock
//! và test thất bại.

use std::cell::RefCell;
use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::Rc;

use super::*;
use crate::memory::{CacheDesc, CacheKind, CacheLink, MemoryLedger, MemoryProfile};
use crate::resource::ResourceBudget;
use crate::resource::ledger::{EngineCache, ResourceGrant};
use crate::resource::table::next_renderer_id;

const MIB: u64 = 1 << 20;

/// splitmix64 (seed cố định; khác bộ sinh của các mô hình khác để không chung chuỗi thao tác).
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        if n == 0 { 0 } else { z % n }
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

/// Một đối tượng GPU có thật (sự thật vật lý của mô hình).
#[derive(Debug)]
struct Obj {
    bytes: u64,
    /// Device đã tạo đối tượng.
    epoch: u64,
    /// Submit cuối (của device đó) có thể chạm đối tượng.
    submit: u64,
    /// Chủ (kho texture hoặc chủ tài nguyên) còn giữ đối tượng.
    held: bool,
    /// Chủ đã nộp phiếu sau khi thả.
    confirmed: bool,
    /// Đã trả theo tiến độ **đã báo** ở một lần bảo trì tường minh (dùng cho cận trên).
    freed: bool,
}

/// Thế giới chung giữa bộ chạy, đối tượng giả và bộ lọc.
#[derive(Debug)]
struct World {
    objects: RefCell<Vec<Obj>>,
}

/// Đối tượng GPU giả: bị thả thì đánh dấu chủ không còn giữ.
#[derive(Debug)]
struct Gpu {
    key: usize,
    world: Rc<World>,
}

impl Drop for Gpu {
    fn drop(&mut self) {
        self.world.objects.borrow_mut()[self.key].held = false;
    }
}

fn new_object(world: &Rc<World>, bytes: u64, epoch: u64) -> Gpu {
    let mut objects = world.objects.borrow_mut();
    objects.push(Obj {
        bytes,
        epoch,
        submit: 0,
        held: true,
        confirmed: false,
        freed: false,
    });
    Gpu {
        key: objects.len() - 1,
        world: Rc::clone(world),
    }
}

/// Phía chủ tài nguyên Giữ lại, dùng chung với bộ lọc (bộ lọc tái nhập đổi các danh sách này).
#[derive(Default)]
struct Owner {
    /// Grant chưa có đối tượng: (grant, CPU tạm còn giữ).
    pending: Vec<ResourceGrant>,
    /// Grant đã có đối tượng (chưa commit).
    held: Vec<(HeldGrant, Gpu)>,
    /// Mục sống.
    live: Vec<(ResourceId, Gpu)>,
    /// Id commit trong lúc bộ lọc của lời gọi hiện tại chạy.
    committed_in_filter: Vec<ResourceId>,
    /// Id bộ lọc của lời gọi hiện tại đã từ chối.
    denied: HashSet<ResourceId>,
}

/// Phần bộ lọc đuổi được chạm (tách khỏi sổ và kho để bộ lọc mượn được cùng lúc với `&mut` sổ).
struct Shared {
    rng: RefCell<Rng>,
    world: Rc<World>,
    owner: RefCell<Owner>,
}

impl Shared {
    fn below(&self, n: u64) -> u64 {
        self.rng.borrow_mut().below(n)
    }

    fn chance(&self, percent: u64) -> bool {
        self.rng.borrow_mut().chance(percent)
    }

    /// Bộ lọc đuổi **tái nhập**: mỗi lần được hỏi, có thể thả một grant chưa có đối tượng, commit một
    /// grant đã có đối tượng, hoặc trả CPU tạm của một grant, rồi cho/không cho đuổi.
    fn filter(&self, id: ResourceId) -> bool {
        let roll = self.below(100);
        let mut owner = self.owner.borrow_mut();
        match roll {
            0..=9 if !owner.pending.is_empty() => {
                let i = self.below(owner.pending.len() as u64) as usize;
                let grant = owner.pending.swap_remove(i);
                drop(owner);
                // Khoá sổ: chỉ an toàn nếu sổ không giữ khoá khi gọi bộ lọc.
                grant.abort_before_object();
                owner = self.owner.borrow_mut();
            }
            10..=17 if !owner.held.is_empty() => {
                let i = self.below(owner.held.len() as u64) as usize;
                let (grant, gpu) = owner.held.swap_remove(i);
                let new = grant.commit();
                owner.committed_in_filter.push(new);
                owner.live.push((new, gpu));
            }
            18..=22 if !owner.pending.is_empty() => {
                let i = self.below(owner.pending.len() as u64) as usize;
                owner.pending[i].release_scratch();
            }
            _ => {}
        }
        let allow = !self.chance(25);
        if !allow {
            owner.denied.insert(id);
        }
        allow
    }
}

struct Run {
    seed: u64,
    shared: Shared,
    ledger: ResourceLedger,
    other: ResourceLedger,
    budget: ResourceBudget,
    mem: MemoryLedger,
    caches: Vec<EngineCache>,
    store: Textures<Gpu>,
    textures: Vec<TextureHandle>,
    destroyed: Vec<Destroyed<Gpu>>,
    tickets: Vec<(ReleaseTicket, Gpu)>,
    /// Tiến độ thật và mốc đã báo của mỗi device; device hiện tại là phần tử cuối.
    truth: Vec<u64>,
    reported: Vec<u64>,
    submit: u64,
}

fn image(width: u32, height: u32, alpha: u8) -> DecodedImage {
    let rgba = [7, 8, 9, alpha].repeat((width * height) as usize);
    DecodedImage::from_rgba8(width, height, rgba).expect("image")
}

impl Run {
    fn new(seed: u64) -> Self {
        let mut rng = Rng(seed);
        let budget = ResourceBudget::new((24 + rng.below(100)) * MIB, (1 + rng.below(8)) * MIB);
        let mem = MemoryLedger::new();
        let caches = (0..2)
            .map(|i| {
                let link = CacheLink::register(
                    &mem,
                    CacheDesc::new("macon.ownership_model", CacheKind::GpuLayer).with_instance(i),
                )
                .expect("register");
                EngineCache::new(link)
            })
            .collect();
        Self {
            seed,
            shared: Shared {
                rng: RefCell::new(rng),
                world: Rc::new(World {
                    objects: RefCell::new(Vec::new()),
                }),
                owner: RefCell::new(Owner::default()),
            },
            ledger: ResourceLedger::new(budget),
            other: ResourceLedger::new(ResourceBudget::new(1 << 40, 1 << 40)),
            budget,
            mem,
            caches,
            store: Textures::new(next_renderer_id(), 64),
            textures: Vec::new(),
            destroyed: Vec::new(),
            tickets: Vec::new(),
            truth: vec![0],
            reported: vec![0],
            submit: 0,
        }
    }

    fn below(&self, n: u64) -> u64 {
        self.shared.below(n)
    }

    fn chance(&self, percent: u64) -> bool {
        self.shared.chance(percent)
    }

    fn epoch(&self) -> u64 {
        self.truth.len() as u64 - 1
    }

    /// Ghi submit cuối có thể chạm đối tượng `key`.
    fn touch_object(&self, key: usize, submit: u64) {
        let mut objects = self.shared.world.objects.borrow_mut();
        objects[key].submit = objects[key].submit.max(submit);
    }

    /// Lấy danh sách mục bị đuổi: không mục nào bị lọc hay mới commit trong lúc bộ lọc chạy; chủ
    /// nhận phiếu, đối tượng vẫn ở tay chủ.
    fn collect_evictions(&mut self, context: &str) {
        let evicted = self.ledger.take_evictions();
        let mut owner = self.shared.owner.borrow_mut();
        for eviction in evicted {
            let id = eviction.id();
            assert!(
                !owner.denied.contains(&id),
                "{context}: a filtered entry was evicted"
            );
            assert!(
                !owner.committed_in_filter.contains(&id),
                "{context}: an entry committed during the filter was evicted"
            );
            let at = owner
                .live
                .iter()
                .position(|(live, _)| *live == id)
                .expect("evicted entries are live entries of this owner");
            let (_, gpu) = owner.live.swap_remove(at);
            self.tickets.push((eviction.ticket, gpu));
        }
        owner.denied.clear();
        owner.committed_in_filter.clear();
    }

    /// Bảo trì tường minh: cận trên trả các đối tượng chủ đã nộp phiếu mà tiến độ đã báo nói xong.
    fn model_maintain(&self) {
        let current = self.epoch();
        for o in self.shared.world.objects.borrow_mut().iter_mut() {
            let done = o.epoch < current || o.submit <= self.reported[o.epoch as usize];
            if !o.held && o.confirmed && done {
                o.freed = true;
            }
        }
    }

    fn check(&self, context: &str) {
        let s = self.ledger.snapshot();
        assert_eq!(
            s.used,
            s.held_total + s.reserved + s.pending_release,
            "{context}"
        );
        let current = self.epoch();
        let objects = self.shared.world.objects.borrow();
        let lower: u64 = objects
            .iter()
            .filter(|o| {
                let gpu_done = o.epoch < current || o.submit <= self.truth[o.epoch as usize];
                o.held || !gpu_done
            })
            .map(|o| o.bytes)
            .sum();
        assert!(
            s.used >= lower,
            "{context}: used {} < GPU memory still allocated {lower}",
            s.used
        );
        let owner = self.shared.owner.borrow();
        let pending: u64 = owner.pending.iter().map(ResourceGrant::gpu_bytes).sum();
        let upper: u64 = objects
            .iter()
            .filter(|o| o.held || !o.freed)
            .map(|o| o.bytes)
            .sum::<u64>()
            + pending;
        assert!(
            s.used <= upper,
            "{context}: used {} > everything that may still count {upper}",
            s.used
        );
        let cpu: u64 = owner
            .pending
            .iter()
            .map(ResourceGrant::cpu_scratch_bytes)
            .sum::<u64>()
            + owner
                .held
                .iter()
                .map(|(g, _)| g.cpu_scratch_bytes())
                .sum::<u64>();
        assert_eq!(s.cpu_reserved, cpu, "{context}: CPU scratch of open grants");
        assert_eq!(
            s.open_grants,
            owner.pending.len() + owner.held.len() + self.pending_textures(),
            "{context}: open grants"
        );
        assert_eq!(self.store.len(), self.textures.len(), "{context}: textures");
    }

    /// Số texture còn chờ kết quả tạo (grant của chúng còn mở).
    fn pending_textures(&self) -> usize {
        self.textures
            .iter()
            .filter(|h| {
                matches!(
                    self.store.table.get(h.0).map(|e| &e.creation),
                    Ok(Creation::Pending(_))
                )
            })
            .count()
    }

    fn step(&mut self, step: usize) {
        let op = self.below(100);
        let context = format!("seed {} step {step} op {op}", self.seed);
        match op {
            // Tạo texture: `make` thành công, lỗi, hoặc panic (bắt unwind).
            0..=11 => {
                let (w, h) = (1 + self.below(4) as u32, 1 + self.below(4) as u32);
                let alpha = if self.chance(50) { 255 } else { 90 };
                let outcome = self.below(10);
                let before = (self.store.len(), self.store.slot_count());
                let world = Rc::clone(&self.shared.world);
                let epoch = self.epoch();
                let bytes = u64::from(w * h) * BYTES_PER_TEXEL;
                let img = image(w, h, alpha);
                let filter = |id: ResourceId| self.shared.filter(id);
                let ledger = &mut self.ledger;
                let store = &mut self.store;
                let result = catch_unwind(AssertUnwindSafe(|| {
                    store.create(ledger, &filter, &img, |_| match outcome {
                        0..=6 => Ok(new_object(&world, bytes, epoch)),
                        7..=8 => Err(Error::Device("injected".into())),
                        _ => resume_unwind(Box::new("make panicked")),
                    })
                }));
                match result {
                    Ok(Ok(handle)) => {
                        let s = self.ledger.snapshot();
                        assert!(s.used <= self.budget.max_gpu_bytes, "{context}: L1");
                        self.textures.push(handle);
                    }
                    Ok(Err(_)) | Err(_) => {
                        assert_eq!(
                            (self.store.len(), self.store.slot_count()),
                            before,
                            "{context}: a failed creation returns its slot"
                        );
                    }
                }
                self.collect_evictions(&context);
            }
            // Kết quả tạo (mọi loại lỗi; mất device báo trước, sau, hoặc không báo).
            12..=21 if !self.textures.is_empty() => {
                let handle = self.textures[self.below(self.textures.len() as u64) as usize];
                let result = match self.below(4) {
                    0 => Ok(()),
                    1 => Err(TextureFailure::OutOfMemory),
                    2 => Err(TextureFailure::Validation),
                    _ => Err(TextureFailure::DeviceLost),
                };
                let lose = result == Err(TextureFailure::DeviceLost) && self.chance(60);
                let before = self.chance(50);
                if lose && before {
                    self.device_lost();
                }
                self.store.resolve(handle, TextureOp::Create, result);
                if lose && !before {
                    self.device_lost();
                }
            }
            // Cập nhật (cùng đợt), `make` có thể lỗi; kết quả cập nhật.
            22..=27 if !self.textures.is_empty() => {
                let handle = self.textures[self.below(self.textures.len() as u64) as usize];
                let fails = self.chance(20);
                let alpha = if self.chance(50) { 255 } else { 3 };
                let filter = |id: ResourceId| self.shared.filter(id);
                let _ = self.store.update(
                    &mut self.ledger,
                    &filter,
                    handle,
                    (0, 0),
                    &image(1, 1, alpha),
                    |_, _, _| {
                        if fails {
                            Err(Error::Device("injected".into()))
                        } else {
                            Ok(())
                        }
                    },
                );
                self.collect_evictions(&context);
            }
            28..=31 if !self.textures.is_empty() => {
                let handle = self.textures[self.below(self.textures.len() as u64) as usize];
                let result = if self.chance(80) {
                    Ok(())
                } else {
                    Err(TextureFailure::Validation)
                };
                self.store.resolve(handle, TextureOp::Update, result);
            }
            // Huỷ texture ở mọi trạng thái: đối tượng vẫn ở tay chủ (trong `Destroyed`).
            32..=37 if !self.textures.is_empty() => {
                let i = self.below(self.textures.len() as u64) as usize;
                let handle = self.textures.swap_remove(i);
                let destroyed = self
                    .store
                    .destroy(&mut self.ledger, handle, self.submit)
                    .expect("destroy");
                self.touch_object(destroyed.gpu().key, self.submit);
                self.destroyed.push(destroyed);
            }
            // Chủ thả phần GPU của texture đã huỷ (20%: nhầm sổ trước, phải nhận lại nguyên vẹn).
            38..=42 if !self.destroyed.is_empty() => {
                let i = self.below(self.destroyed.len() as u64) as usize;
                let mut destroyed = self.destroyed.swap_remove(i);
                if self.chance(20) {
                    destroyed = match destroyed.release(&mut self.other) {
                        Err(Rejected { value, .. }) => value,
                        Ok(()) => panic!("{context}: another ledger accepted the texture"),
                    };
                }
                let key = destroyed.gpu().key;
                destroyed.release(&mut self.ledger).expect("release");
                let mut objects = self.shared.world.objects.borrow_mut();
                assert!(
                    !objects[key].held,
                    "{context}: release drops the object first"
                );
                objects[key].confirmed = true;
            }
            // Tài nguyên Giữ lại: cấp với bộ lọc tái nhập.
            43..=52 => {
                let kind = [
                    ResourceKind::LayerCache,
                    ResourceKind::ViewportTarget,
                    ResourceKind::SceneTarget,
                    ResourceKind::EffectTransient,
                ][self.below(4) as usize];
                let retention = if self.chance(80) {
                    Retention::Retained(self.caches[self.below(2) as usize].clone())
                } else {
                    Retention::Frame
                };
                let gpu = self.below(17) * MIB;
                let cpu = if self.chance(30) { self.below(MIB) } else { 0 };
                let request = ReserveRequest::new(kind, retention, gpu).with_cpu_scratch(cpu);
                let filter = |id: ResourceId| self.shared.filter(id);
                let result = self.ledger.try_reserve(request, &filter);
                if let Ok(grant) = result {
                    assert!(
                        self.ledger.used() <= self.budget.max_gpu_bytes,
                        "{context}: L1"
                    );
                    self.shared.owner.borrow_mut().pending.push(grant);
                }
                self.collect_evictions(&context);
            }
            // Đối tượng của một grant vừa tồn tại (trên device **hiện tại**, có thể sau mất device).
            53..=57 => {
                let mut owner = self.shared.owner.borrow_mut();
                if !owner.pending.is_empty() {
                    let i = self.below(owner.pending.len() as u64) as usize;
                    let grant = owner.pending.swap_remove(i);
                    let gpu = new_object(&self.shared.world, grant.gpu_bytes(), self.epoch());
                    owner.held.push((grant.object_created(), gpu));
                }
            }
            // Bỏ việc trước khi có đối tượng: hoàn trả.
            58..=59 => {
                let mut owner = self.shared.owner.borrow_mut();
                if !owner.pending.is_empty() {
                    let i = self.below(owner.pending.len() as u64) as usize;
                    let grant = owner.pending.swap_remove(i);
                    drop(owner);
                    if self.chance(50) {
                        grant.abort_before_object();
                    } else {
                        drop(grant);
                    }
                }
            }
            // Grant đã có đối tượng: commit, hoặc chủ bỏ đối tượng (vòng đời giải phóng).
            60..=65 => {
                let mut owner = self.shared.owner.borrow_mut();
                if !owner.held.is_empty() {
                    let i = self.below(owner.held.len() as u64) as usize;
                    let (grant, gpu) = owner.held.swap_remove(i);
                    if self.chance(75) {
                        let id = grant.commit();
                        owner.live.push((id, gpu));
                    } else {
                        let ticket = grant.begin_release(self.submit);
                        self.touch_object(gpu.key, self.submit);
                        drop(owner);
                        self.tickets.push((ticket, gpu));
                    }
                }
            }
            // Dùng một mục sống trong submit hiện tại (chỉ đối tượng của device hiện tại).
            66..=69 => {
                self.submit += 1;
                let owner = self.shared.owner.borrow();
                let current = self.epoch();
                let usable: Vec<(ResourceId, usize)> = owner
                    .live
                    .iter()
                    .filter(|(_, g)| self.shared.world.objects.borrow()[g.key].epoch == current)
                    .map(|(id, g)| (*id, g.key))
                    .collect();
                drop(owner);
                if !usable.is_empty() {
                    let (id, key) = usable[self.below(usable.len() as u64) as usize];
                    self.ledger.touch(id, self.submit).expect("live");
                    self.touch_object(key, self.submit);
                }
            }
            // Huỷ một mục sống: chủ nhận phiếu, vẫn giữ đối tượng.
            70..=72 => {
                let mut owner = self.shared.owner.borrow_mut();
                if !owner.live.is_empty() {
                    let i = self.below(owner.live.len() as u64) as usize;
                    let (id, gpu) = owner.live.swap_remove(i);
                    drop(owner);
                    let ticket = self.ledger.begin_release(id, self.submit).expect("live");
                    self.touch_object(gpu.key, self.submit);
                    self.tickets.push((ticket, gpu));
                }
            }
            // Chủ thả đối tượng rồi nộp phiếu.
            73..=78 if !self.tickets.is_empty() => {
                let i = self.below(self.tickets.len() as u64) as usize;
                let (ticket, gpu) = self.tickets.swap_remove(i);
                let key = gpu.key;
                drop(gpu);
                self.ledger.confirm_released(ticket).expect("releasing");
                self.shared.world.objects.borrow_mut()[key].confirmed = true;
            }
            // Cắt cache với bộ lọc tái nhập (đổi hồ sơ để hạn mức có thể giảm).
            79..=81 => {
                let profile =
                    [MemoryProfile::LowMemory, MemoryProfile::Balanced][self.below(2) as usize];
                self.mem.set_memory_profile(profile);
                let cache = self.caches[self.below(2) as usize].clone();
                let filter = |id: ResourceId| self.shared.filter(id);
                self.ledger.trim_cache(&cache, &filter);
                self.collect_evictions(&context);
            }
            82..=84 => self.submit += 1,
            // GPU thật chạy tiếp, rồi một báo hoàn tất (30%: muộn từ device bất kỳ; không đơn điệu).
            85..=91 => {
                let current = self.epoch() as usize;
                self.truth[current] +=
                    self.below(self.submit.saturating_sub(self.truth[current]) + 1);
                let e = if self.chance(70) {
                    current as u64
                } else {
                    self.below(current as u64 + 1)
                };
                let k = self.below(self.truth[e as usize] + 1);
                let mark = &mut self.reported[e as usize];
                *mark = (*mark).max(k);
                if self.chance(50) {
                    self.ledger.complete_up_to(e, k);
                    self.model_maintain();
                } else {
                    self.ledger.note_completed(e, k);
                }
            }
            92..=93 => self.device_lost(),
            94..=96 => {
                self.ledger.maintain();
                self.model_maintain();
            }
            _ => {}
        }
        self.check(&context);
    }

    fn device_lost(&mut self) {
        self.ledger.device_lost();
        self.truth.push(0);
        self.reported.push(0);
        if self.chance(50) {
            self.submit = 0;
        }
        self.model_maintain();
    }

    /// Đóng: mọi grant, texture, phiếu được giải quyết; GPU hiện tại xong mọi submit ⇒ sổ về 0.
    fn close(&mut self) {
        let mut owner = std::mem::take(&mut *self.shared.owner.borrow_mut());
        drop(std::mem::take(&mut owner.pending));
        for (grant, gpu) in owner.held.drain(..) {
            self.tickets.push((grant.begin_release(self.submit), gpu));
        }
        for (id, gpu) in owner.live.drain(..) {
            self.tickets.push((
                self.ledger.begin_release(id, self.submit).expect("live"),
                gpu,
            ));
        }
        for handle in std::mem::take(&mut self.textures) {
            self.destroyed.push(
                self.store
                    .destroy(&mut self.ledger, handle, self.submit)
                    .expect("destroy"),
            );
        }
        for destroyed in std::mem::take(&mut self.destroyed) {
            destroyed.release(&mut self.ledger).expect("release");
        }
        for (ticket, gpu) in std::mem::take(&mut self.tickets) {
            drop(gpu);
            self.ledger.confirm_released(ticket).expect("releasing");
        }
        let current = self.epoch();
        self.ledger.complete_up_to(current, self.submit);
        let s = self.ledger.snapshot();
        assert_eq!(
            (
                s.used,
                s.live,
                s.open_grants,
                s.cpu_reserved,
                self.store.len()
            ),
            (0, 0, 0, 0, 0),
            "seed {}: closed",
            self.seed
        );
        assert!(
            self.shared.world.objects.borrow().iter().all(|o| !o.held),
            "every object was dropped"
        );
    }
}

fn run(seed: u64, steps: usize) {
    let mut run = Run::new(seed);
    for step in 0..steps {
        run.step(step);
    }
    run.close();
}

/// Mô hình sở hữu với tiêm lỗi tại mọi điểm, trên luồng có hạn giờ (bộ lọc tái nhập không được
/// làm sổ tự deadlock).
#[test]
fn ownership_model_with_fault_injection_and_reentrant_filters() {
    use std::sync::mpsc::{RecvTimeoutError, channel};
    let (done, wait) = channel();
    std::thread::spawn(move || {
        for seed in [3, 17, 99, 0xABCD, 0x0015_0004, 0xFEED_F00D] {
            run(seed, 3_000);
        }
        let _ = done.send(());
    });
    match wait.recv_timeout(std::time::Duration::from_secs(120)) {
        Ok(()) => {}
        Err(RecvTimeoutError::Timeout) => panic!("deadlock: the model did not finish in 120 s"),
        Err(RecvTimeoutError::Disconnected) => panic!("the model panicked"),
    }
}
