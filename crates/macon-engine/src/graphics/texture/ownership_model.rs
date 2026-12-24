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
//! Đồng nhất thức L2 của ADR 0015 QĐ-4 (Codex wp-t1-r5), mỗi cái một hàm kiểm, viết từ chữ của ADR:
//! - L2c sau **mọi** bước: `held` của mỗi cache (trong `MemoryLedger` và sổ báo) = Σ byte mục sống
//!   Giữ lại của cache + Σ tầng 3 của grant mở của cache; `reserved` = Σ tầng 1 của grant mở;
//!   ngân sách hiệu lực là ngân sách mô hình đã áp (`set_budget` hoãn);
//! - L2a, L2e sau mọi lời gọi thất bại: không grant mới, tổng reservation không tăng, `used` không
//!   tăng, mỗi mục bị đuổi đếm đúng một lần;
//! - L2b khi thả grant mở: chỉ trừ phần của chính nó, ở từng tầng và đúng cache của nó;
//! - L2d sau mọi lời gọi có thể đuổi: mọi biến động byte giải thích được bằng đúng ba chuyển động
//!   (đuổi `E`, bảo trì chỉ khoản chủ đã nộp phiếu và GPU đã xong, `set_budget` hoãn) cộng việc của
//!   bộ lọc tái nhập (commit, thả grant) và grant của chính lời gọi;
//! - cắt (QĐ-14): sau `trim_cache`, nợ báo về = `held` L2c − hạn mức, và còn nợ thì không còn mục
//!   nào của cache mà bộ lọc cho đuổi;
//! - đổi nhóm (`retain`, `unretain`): chỉ `held` L2c của đúng một cache đổi, đúng byte của đối tượng;
//!   không đuổi gì; `retain` bị từ chối khi và chỉ khi hạn mức mềm thiếu, khi đó không gì đổi.
//!
//! Thao tác `set_budget` (giảm, kể cả dưới `used`, hoặc tăng), `apply_budget` và hạ hạn mức rồi cắt
//! chạy xen giữa lúc có grant mở và khoản chờ giải phóng; độ phủ của các tình huống đó được đếm và
//! khẳng định khác 0.
//!
//! Đường cập nhật (WP-T2, tiêu chí (a)–(c) của `changes/WP-T1.md` mục 8): cập nhật ở mọi trạng thái
//! với vùng đúng/sai, sổ sai, `prepare` lỗi hoặc panic, `apply` panic **sau khi** đã ghi; kết quả
//! GPU gắn với **từng** thao tác (tạo, cập nhật, cả thao tác bị bỏ vì `apply` panic), giao theo thứ
//! tự ngẫu nhiên, có khi trùng, có khi định danh giả. Mô hình giữ trạng thái của từng texture từ bảng
//! ADR 0013 QĐ-5 (thao tác chờ, lỗi đầu tiên) và số lần ghi **thật** vào từng đối tượng GPU giả; sau
//! mỗi bước nó kiểm: trạng thái và sự kiện đúng mô hình; nội dung quan sát được (lần ghi, `Failed`,
//! tạo, huỷ) đổi ⇔ revision tăng ⇔ bản ghi damage của kho (`take_damage`) có đúng mục đó.
//! Không phải bước nào cũng lấy damage (Codex wpt2-r1 #1): trong cửa sổ không lấy, texture sinh và
//! huỷ giữa hai lần lấy không để lại mục nào, và sau mọi bước số mục chưa lấy bằng đúng số mục mô
//! hình chờ (bản ghi không lớn theo số vòng tạo/huỷ).
//! Phân giải tách khỏi lấy damage (WP-T3 t3b): lượt phát chạy ở bước bất kỳ, lấy đúng một báo cáo cho mỗi
//! texture sống đã hết thao tác chờ từ lượt trước, theo thứ tự phân giải, và không đụng bản ghi damage.
//!
//! Tiêm lỗi tại mọi điểm: `make` trả lỗi hoặc panic (bắt unwind), kết quả tạo `Ok`/`OutOfMemory`/
//! `Validation`/`DeviceLost` (mất device báo trước, sau hoặc không báo cho sổ), tạo và huỷ với sổ
//! sai, huỷ ở mọi trạng thái, thả nhầm sổ, grant bỏ trước khi có đối tượng, đối tượng tạo
//! sau khi mất device, bộ lọc **tái nhập** (thả grant mở, commit grant đã có đối tượng, trả CPU tạm
//! từ bên trong bộ lọc), mất device xen kẽ, callback hoàn tất lộn xộn (muộn từ device cũ, không đơn
//! điệu). Cả lần chạy nằm trên một luồng có hạn giờ: bộ lọc tái nhập mà sổ còn giữ khoá thì deadlock
//! và test thất bại.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::Rc;

use super::*;
use crate::memory::MemoryPressure;
use crate::memory::{CacheDesc, CacheKind, CacheLink, MemoryLedger, MemoryProfile};
use crate::resource::ResourceBudget;
use crate::resource::ledger::{EngineCache, LedgerSnapshot, ResourceGrant, TrimOutcome};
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
    /// Số lần `apply` đã ghi vào đối tượng (nội dung quan sát được, sự thật vật lý).
    writes: u64,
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
        writes: 0,
    });
    Gpu {
        key: objects.len() - 1,
        world: Rc::clone(world),
    }
}

/// Phía chủ tài nguyên Giữ lại, dùng chung với bộ lọc (bộ lọc tái nhập đổi các danh sách này). Mỗi
/// mục ghi cache của nó (chỉ số trong `Run::caches`, `None` nếu không Giữ lại): ghi chép của chủ,
/// không hỏi sổ.
#[derive(Default)]
struct Owner {
    /// Grant chưa có đối tượng.
    pending: Vec<(ResourceGrant, Option<usize>)>,
    /// Grant đã có đối tượng (chưa commit).
    held: Vec<(HeldGrant, Gpu, Option<usize>)>,
    /// Mục sống.
    live: Vec<(ResourceId, Gpu, Option<usize>)>,
    /// Việc bộ lọc đã làm trong lời gọi hiện tại.
    log: FilterLog,
}

/// Việc của bộ lọc tái nhập trong một lời gọi, và các mục lời gọi đã đuổi.
#[derive(Default)]
struct FilterLog {
    /// Id bộ lọc đã từ chối.
    denied: HashSet<ResourceId>,
    /// Id commit trong lúc bộ lọc chạy.
    committed: Vec<ResourceId>,
    /// Byte tầng 1 của các grant bộ lọc đã commit (`reserved → held`).
    committed_bytes: u64,
    /// Byte tầng 1 của các grant bộ lọc đã thả (hoàn trả).
    aborted_bytes: u64,
    /// Số grant bộ lọc đã thả.
    aborted: usize,
    /// Byte của các mục bị đuổi (`E`), lấy từ `take_evictions`.
    evicted_bytes: u64,
    /// Số mục bị đuổi.
    evicted: u64,
}

/// Phần quan sát được của sổ cho các đồng nhất thức theo lời gọi: ảnh chụp và, cho mỗi cache,
/// `(held trong MemoryLedger, held sổ báo)`.
#[derive(Debug, Clone, PartialEq)]
struct Observed {
    s: LedgerSnapshot,
    caches: Vec<(u64, u64)>,
}

/// Độ phủ của các tình huống mà r5 phải chạm (khẳng định khác 0 sau mọi seed).
#[derive(Debug, Default, Clone, Copy)]
struct Coverage {
    budget_lowered: u64,
    budget_raised: u64,
    budget_below_used: u64,
    budget_with_open_grants: u64,
    budget_with_pending_release: u64,
    trim_with_open_tier3: u64,
    trim_debt: u64,
    trim_evicted: u64,
    failed_after_eviction: u64,
    updates_accepted: u64,
    prepare_failed: u64,
    prepare_panicked: u64,
    apply_panicked: u64,
    failed_refused_update: u64,
    abandoned_result_ignored: u64,
    late_result_ignored: u64,
    failed_after_update: u64,
    /// Texture sinh và huỷ giữa hai lần lấy damage (Codex wpt2-r1 #1).
    destroyed_unseen: u64,
    /// Texture đã có ở lần lấy damage trước bị huỷ khi bản ghi còn mục chưa lấy.
    destroyed_seen_with_pending_damage: u64,
    /// Lượt phát lấy được báo cáo khi bản ghi còn mục damage chưa lấy (WP-T3 D1).
    reported_with_pending_damage: u64,
    /// Texture bị huỷ khi còn báo cáo trong hàng.
    destroyed_with_report: u64,
    /// Báo cáo bị bỏ vì texture lại `Pending`.
    report_superseded: u64,
    /// Mục nhóm Khung đổi sang Giữ lại (`retain`), bị từ chối (tầng 3), và đổi ngược lại.
    retained: u64,
    retain_refused: u64,
    unretained: u64,
}

impl Coverage {
    fn add(&mut self, c: &Self) {
        let mine = self.all_mut();
        for (total, n) in mine.into_iter().zip(c.all()) {
            *total += n;
        }
    }

    fn all(&self) -> [u64; 25] {
        [
            self.budget_lowered,
            self.budget_raised,
            self.budget_below_used,
            self.budget_with_open_grants,
            self.budget_with_pending_release,
            self.trim_with_open_tier3,
            self.trim_debt,
            self.trim_evicted,
            self.failed_after_eviction,
            self.updates_accepted,
            self.prepare_failed,
            self.prepare_panicked,
            self.apply_panicked,
            self.failed_refused_update,
            self.abandoned_result_ignored,
            self.late_result_ignored,
            self.failed_after_update,
            self.destroyed_unseen,
            self.destroyed_seen_with_pending_damage,
            self.reported_with_pending_damage,
            self.destroyed_with_report,
            self.report_superseded,
            self.retained,
            self.retain_refused,
            self.unretained,
        ]
    }

    fn all_mut(&mut self) -> [&mut u64; 25] {
        [
            &mut self.budget_lowered,
            &mut self.budget_raised,
            &mut self.budget_below_used,
            &mut self.budget_with_open_grants,
            &mut self.budget_with_pending_release,
            &mut self.trim_with_open_tier3,
            &mut self.trim_debt,
            &mut self.trim_evicted,
            &mut self.failed_after_eviction,
            &mut self.updates_accepted,
            &mut self.prepare_failed,
            &mut self.prepare_panicked,
            &mut self.apply_panicked,
            &mut self.failed_refused_update,
            &mut self.abandoned_result_ignored,
            &mut self.late_result_ignored,
            &mut self.failed_after_update,
            &mut self.destroyed_unseen,
            &mut self.destroyed_seen_with_pending_damage,
            &mut self.reported_with_pending_damage,
            &mut self.destroyed_with_report,
            &mut self.report_superseded,
            &mut self.retained,
            &mut self.retain_refused,
            &mut self.unretained,
        ]
    }
}

/// Một texture sống theo mô hình (từ bảng ADR 0013 QĐ-5 và `changes/WP-T2.md` mục 1, không từ
/// `TextureEntry`).
struct MTex {
    handle: TextureHandle,
    bytes: u64,
    size: (u32, u32),
    /// Đối tượng GPU giả của texture (chỉ số trong `World::objects`).
    key: usize,
    /// Định danh lần tạo.
    created: TextureOp,
    /// Kết quả của lần tạo đã tới (grant đã commit).
    creation_settled: bool,
    /// Thao tác đã nhận còn chờ kết quả GPU.
    outstanding: Vec<TextureOp>,
    /// Lỗi GPU đầu tiên đã nhận.
    failure: Option<TextureFailure>,
    /// Số lần ghi mô hình chờ đợi (so với `Obj::writes`).
    writes: u64,
    /// Tạo sau lần lấy damage trước: chưa khung nào thấy nó.
    fresh: bool,
}

impl MTex {
    fn status(&self) -> TextureStatus {
        match (self.outstanding.is_empty(), self.failure) {
            (false, _) => TextureStatus::Pending,
            (true, Some(failure)) => TextureStatus::Failed(failure),
            (true, None) => TextureStatus::Ready,
        }
    }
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
                let (grant, _) = owner.pending.swap_remove(i);
                owner.log.aborted_bytes += grant.gpu_bytes();
                owner.log.aborted += 1;
                drop(owner);
                // Khoá sổ: chỉ an toàn nếu sổ không giữ khoá khi gọi bộ lọc.
                grant.abort_before_object();
                owner = self.owner.borrow_mut();
            }
            10..=17 if !owner.held.is_empty() => {
                let i = self.below(owner.held.len() as u64) as usize;
                let (grant, gpu, cache) = owner.held.swap_remove(i);
                owner.log.committed_bytes += grant.gpu_bytes();
                let new = grant.commit();
                owner.log.committed.push(new);
                owner.live.push((new, gpu, cache));
            }
            18..=22 if !owner.pending.is_empty() => {
                let i = self.below(owner.pending.len() as u64) as usize;
                owner.pending[i].0.release_scratch();
            }
            _ => {}
        }
        let allow = !self.chance(25);
        if !allow {
            owner.log.denied.insert(id);
        }
        allow
    }
}

struct Run {
    seed: u64,
    shared: Shared,
    ledger: ResourceLedger,
    other: ResourceLedger,
    /// Ngân sách hiệu lực theo mô hình (đã áp) và ngân sách đã đặt chờ áp (`set_budget` hoãn).
    budget: ResourceBudget,
    next_budget: Option<ResourceBudget>,
    mem: MemoryLedger,
    caches: Vec<EngineCache>,
    store: Textures<Gpu>,
    textures: Vec<MTex>,
    /// Kết quả GPU đang trên đường về: của thao tác còn chờ, của thao tác đã bỏ (`apply` panic), của
    /// texture đã huỷ; có thể giao trùng.
    results: Vec<(TextureOp, Result<(), TextureFailure>)>,
    /// Thao tác bị bỏ vì `apply` panic: kết quả của chúng không bao giờ được nhận.
    abandoned: HashSet<TextureOp>,
    /// Texture mà mô hình chờ nội dung quan sát được đổi trong bước này, theo thứ tự.
    changes: Vec<TextureHandle>,
    /// Texture có báo cáo chờ, theo thứ tự phân giải (mỗi texture một lần).
    reports: Vec<TextureHandle>,
    /// Revision cuối mà bản ghi damage báo cho mỗi texture.
    revisions: HashMap<TextureHandle, u64>,
    destroyed: Vec<Destroyed<Gpu>>,
    tickets: Vec<(ReleaseTicket, Gpu)>,
    /// Tiến độ thật và mốc đã báo của mỗi device; device hiện tại là phần tử cuối.
    truth: Vec<u64>,
    reported: Vec<u64>,
    submit: u64,
    coverage: Coverage,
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
        let ledger = ResourceLedger::new(budget);
        let store = Textures::new(next_renderer_id(), 64, &ledger);
        Self {
            seed,
            shared: Shared {
                rng: RefCell::new(rng),
                world: Rc::new(World {
                    objects: RefCell::new(Vec::new()),
                }),
                owner: RefCell::new(Owner::default()),
            },
            ledger,
            other: ResourceLedger::new(ResourceBudget::new(1 << 40, 1 << 40)),
            budget,
            next_budget: None,
            mem,
            caches,
            store,
            textures: Vec::new(),
            results: Vec::new(),
            abandoned: HashSet::new(),
            changes: Vec::new(),
            reports: Vec::new(),
            revisions: HashMap::new(),
            destroyed: Vec::new(),
            tickets: Vec::new(),
            truth: vec![0],
            reported: vec![0],
            submit: 0,
            coverage: Coverage::default(),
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
    /// nhận phiếu, đối tượng vẫn ở tay chủ. Trả nhật ký của lời gọi (việc của bộ lọc, `E`) và bắt
    /// đầu nhật ký mới.
    fn collect_evictions(&mut self, context: &str) -> FilterLog {
        let evicted = self.ledger.take_evictions();
        let mut owner = self.shared.owner.borrow_mut();
        let mut log = std::mem::take(&mut owner.log);
        for eviction in evicted {
            let id = eviction.id();
            assert!(
                !log.denied.contains(&id),
                "{context}: a filtered entry was evicted"
            );
            assert!(
                !log.committed.contains(&id),
                "{context}: an entry committed during the filter was evicted"
            );
            let at = owner
                .live
                .iter()
                .position(|(live, ..)| *live == id)
                .expect("evicted entries are live entries of this owner");
            let (_, gpu, _) = owner.live.swap_remove(at);
            log.evicted_bytes += eviction.bytes;
            log.evicted += 1;
            self.tickets.push((eviction.ticket, gpu));
        }
        log
    }

    fn observe(&self) -> Observed {
        Observed {
            s: self.ledger.snapshot(),
            caches: (0..self.caches.len())
                .map(|c| (self.memory_held(c), self.ledger.held_cache(&self.caches[c])))
                .collect(),
        }
    }

    /// `held` của cache `c` trong `MemoryLedger` (số liệu công khai của sổ hạn mức).
    fn memory_held(&self, c: usize) -> u64 {
        self.mem
            .memory_stats()
            .cache("macon.ownership_model", c as u64)
            .expect("registered cache")
            .held
    }

    /// Byte mà một lần bảo trì **được phép** trả (L2d (2)): đối tượng chủ đã thả và nộp phiếu, GPU đã
    /// xong theo tiến độ đã báo (hoặc device của nó đã mất). Cận trên: đối tượng đã được trả ở lần
    /// bảo trì ngầm trước đó vẫn có thể còn trong tổng.
    fn maintainable(&self) -> u64 {
        let current = self.epoch();
        self.shared
            .world
            .objects
            .borrow()
            .iter()
            .filter(|o| {
                let done = o.epoch < current || o.submit <= self.reported[o.epoch as usize];
                !o.held && o.confirmed && !o.freed && done
            })
            .map(|o| o.bytes)
            .sum()
    }

    /// L2c (ADR 0015 QĐ-4, "kiểm sau mọi thao tác"): `held` của mỗi cache trong `MemoryLedger` =
    /// Σ byte tài nguyên Giữ lại còn sống của cache + Σ grant mở tier3 của cache. Sổ báo cùng giá
    /// trị (hàm duy nhất mà việc cắt so với hạn mức).
    fn check_l2c_cache_held(&self, context: &str) {
        let objects = self.shared.world.objects.borrow();
        let owner = self.shared.owner.borrow();
        for c in 0..self.caches.len() {
            let live: u64 = owner
                .live
                .iter()
                .filter(|(.., cache)| *cache == Some(c))
                .map(|(_, gpu, _)| objects[gpu.key].bytes)
                .sum();
            let open: u64 = owner
                .pending
                .iter()
                .filter(|(_, cache)| *cache == Some(c))
                .map(|(g, _)| g.soft_quota_bytes())
                .chain(
                    owner
                        .held
                        .iter()
                        .filter(|(.., cache)| *cache == Some(c))
                        .map(|(g, ..)| g.soft_quota_bytes()),
                )
                .sum();
            assert_eq!(
                self.memory_held(c),
                live + open,
                "{context}: L2c held of cache {c} in the MemoryLedger"
            );
            assert_eq!(
                self.ledger.held_cache(&self.caches[c]),
                live + open,
                "{context}: L2c held of cache {c} reported by the ledger"
            );
        }
    }

    /// L2c: `reserved = Σ grant mở tier1` (grant chưa có đối tượng, grant đã có đối tượng, texture
    /// còn chờ kết quả tạo); ngân sách hiệu lực là ngân sách mô hình đã áp (M-8: `set_budget` chỉ
    /// có hiệu lực ở `apply_budget`).
    fn check_l2c_reserved_and_budget(&self, s: &LedgerSnapshot, context: &str) {
        let owner = self.shared.owner.borrow();
        let open: u64 = owner
            .pending
            .iter()
            .map(|(g, _)| g.gpu_bytes())
            .chain(owner.held.iter().map(|(g, ..)| g.gpu_bytes()))
            .sum::<u64>()
            + self
                .textures
                .iter()
                .filter(|m| !m.creation_settled)
                .map(|m| m.bytes)
                .sum::<u64>();
        assert_eq!(s.reserved, open, "{context}: L2c reserved = Σ open grants");
        assert_eq!(s.budget, self.budget, "{context}: M-8 effective budget");
    }

    /// L2a + L2e (lời gọi thất bại): không tạo grant mở, tổng reservation không tăng, `used` không
    /// tăng; mỗi mục bị đuổi đếm đúng một lần. Bộ lọc tái nhập được phép commit/thả grant khác
    /// trong lời gọi: phần đó được trừ ra.
    fn check_failed_call(before: &Observed, after: &Observed, log: &FilterLog, context: &str) {
        let (b, a) = (&before.s, &after.s);
        assert_eq!(
            a.open_grants,
            b.open_grants - log.committed.len() - log.aborted,
            "{context}: L2a no open grant is created"
        );
        assert!(
            a.reserved <= b.reserved,
            "{context}: L2a the total reservation does not grow"
        );
        assert!(
            a.used <= b.used,
            "{context}: L2e used {} > {}",
            a.used,
            b.used
        );
        assert_eq!(
            a.evictions - b.evictions,
            log.evicted,
            "{context}: L2e each eviction counts once"
        );
    }

    /// L2b (thả một grant mở chưa có đối tượng): chỉ phần của grant ấy bị trừ, ở từng tầng
    /// (`reserved`, CPU tạm, `held` của **đúng** cache của nó trong `MemoryLedger` và trong sổ); mục
    /// sống, khoản chờ, cache khác không đổi.
    fn check_dropped_grant(
        before: &Observed,
        after: &Observed,
        part: (u64, u64, u64, Option<usize>),
        context: &str,
    ) {
        let (gpu, cpu, tier3, cache) = part;
        let (b, a) = (&before.s, &after.s);
        assert_eq!(a.reserved, b.reserved - gpu, "{context}: L2b reserved");
        assert_eq!(a.cpu_reserved, b.cpu_reserved - cpu, "{context}: L2b cpu");
        assert_eq!(
            a.open_grants,
            b.open_grants - 1,
            "{context}: L2b open grants"
        );
        assert_eq!(
            (a.held, a.pending_release, a.evictions),
            (b.held, b.pending_release, b.evictions),
            "{context}: L2b live entries and pending releases untouched"
        );
        for (c, (&(mb, lb), &(ma, la))) in before.caches.iter().zip(&after.caches).enumerate() {
            let minus = if cache == Some(c) { tier3 } else { 0 };
            assert_eq!(
                (ma, la),
                (mb - minus, lb - minus),
                "{context}: L2b cache {c} loses only the grant's own tier 3"
            );
        }
    }

    /// L2d (biến động hợp lệ trong một lời gọi): ngoài grant của chính lời gọi (`granted` byte,
    /// `opened` grant) và việc của bộ lọc tái nhập, chỉ có (1) đuổi `E`: `held −= E`,
    /// `pending_release += E`; (2) bảo trì: `pending_release −= M` với `0 ≤ M ≤` byte chủ đã nộp
    /// phiếu mà GPU đã xong (`maintainable`, đo trước lời gọi); (3) `set_budget` hoãn: ngân sách
    /// không đổi trong lời gọi.
    fn check_movements(
        before: &Observed,
        after: &Observed,
        log: &FilterLog,
        own: (u64, usize),
        maintainable: u64,
        context: &str,
    ) {
        let (granted, opened) = own;
        let (b, a) = (&before.s, &after.s);
        assert_eq!(
            a.budget, b.budget,
            "{context}: L2d (3) the budget is deferred"
        );
        assert_eq!(
            a.held_total,
            b.held_total + log.committed_bytes - log.evicted_bytes,
            "{context}: L2d (1) held moves only by evictions (and filter commits)"
        );
        assert_eq!(
            a.reserved,
            b.reserved - log.committed_bytes - log.aborted_bytes + granted,
            "{context}: L2d reserved moves only by this call's grant (and the filter)"
        );
        assert_eq!(
            a.open_grants,
            b.open_grants - log.committed.len() - log.aborted + opened,
            "{context}: L2d open grants"
        );
        let grown = b.pending_release + log.evicted_bytes;
        assert!(
            a.pending_release <= grown,
            "{context}: L2d pending_release grows only by evictions"
        );
        let maintained = grown - a.pending_release;
        assert!(
            maintained <= maintainable,
            "{context}: L2d (2) maintenance returned {maintained} > {maintainable} confirmed and done"
        );
        assert_eq!(
            a.evictions - b.evictions,
            log.evicted,
            "{context}: each eviction counts once"
        );
    }

    /// Cắt (QĐ-14 trên `held` L2c): nợ báo về = `held` của cache − hạn mức; còn nợ thì không còn mục
    /// sống nào của cache mà bộ lọc cho đuổi (chỉ mục bị lọc, mục mới commit trong bộ lọc, và grant
    /// mở giữ phần vượt), và nợ không lớn hơn phần không đuổi được đó.
    fn check_trim(&self, c: usize, outcome: TrimOutcome, log: &FilterLog, context: &str) {
        let cache = &self.caches[c];
        let (held, quota) = (self.ledger.held_cache(cache), cache.quota());
        assert_eq!(
            outcome.evicted, log.evicted_bytes,
            "{context}: trim evicted"
        );
        assert_eq!(
            outcome.pinned_over_quota,
            held.saturating_sub(quota),
            "{context}: QĐ-14 debt = L2c held − quota"
        );
        if outcome.pinned_over_quota == 0 {
            return;
        }
        let objects = self.shared.world.objects.borrow();
        let owner = self.shared.owner.borrow();
        let mut kept = 0u64;
        for (id, gpu, cache_of) in &owner.live {
            if *cache_of == Some(c) {
                assert!(
                    log.denied.contains(id) || log.committed.contains(id),
                    "{context}: an evictable entry stayed while the cache is over its quota"
                );
                kept += objects[gpu.key].bytes;
            }
        }
        let open: u64 = owner
            .pending
            .iter()
            .filter(|(_, cache_of)| *cache_of == Some(c))
            .map(|(g, _)| g.soft_quota_bytes())
            .chain(
                owner
                    .held
                    .iter()
                    .filter(|(.., cache_of)| *cache_of == Some(c))
                    .map(|(g, ..)| g.soft_quota_bytes()),
            )
            .sum();
        assert!(
            outcome.pinned_over_quota <= kept + open,
            "{context}: the debt is held by pinned entries and open grants only"
        );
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
        let pending: u64 = owner.pending.iter().map(|(g, _)| g.gpu_bytes()).sum();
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
            .map(|(g, _)| g.cpu_scratch_bytes())
            .sum::<u64>()
            + owner
                .held
                .iter()
                .map(|(g, ..)| g.cpu_scratch_bytes())
                .sum::<u64>();
        assert_eq!(s.cpu_reserved, cpu, "{context}: CPU scratch of open grants");
        assert_eq!(
            s.open_grants,
            owner.pending.len() + owner.held.len() + self.pending_textures(),
            "{context}: open grants"
        );
        assert_eq!(self.store.len(), self.textures.len(), "{context}: textures");
        for m in &self.textures {
            assert_eq!(
                self.store.status(m.handle),
                Ok(m.status()),
                "{context}: status"
            );
            assert_eq!(
                objects[m.key].writes, m.writes,
                "{context}: writes into the GPU object"
            );
            assert!(
                objects[m.key].held,
                "{context}: a live texture keeps its object"
            );
        }
        drop(owner);
        drop(objects);
        self.check_l2c_cache_held(context);
        self.check_l2c_reserved_and_budget(&s, context);
    }

    /// Số texture còn chờ kết quả tạo (grant của chúng còn mở), theo mô hình.
    fn pending_textures(&self) -> usize {
        self.textures.iter().filter(|m| !m.creation_settled).count()
    }

    fn step(&mut self, step: usize) {
        let op = self.below(135);
        let context = format!("seed {} step {step} op {op}", self.seed);
        match op {
            // Tạo texture: `make` thành công, lỗi, hoặc panic (bắt unwind).
            0..=11 | 22..=27 => {
                let (w, h) = (1 + self.below(4) as u32, 1 + self.below(4) as u32);
                let alpha = if self.chance(50) { 255 } else { 90 };
                let outcome = self.below(10);
                let before = (self.store.len(), self.store.slot_count());
                let observed = self.observe();
                let maintainable = self.maintainable();
                let world = Rc::clone(&self.shared.world);
                let epoch = self.epoch();
                let bytes = u64::from(w * h) * BYTES_PER_TEXEL;
                let img = image(w, h, alpha);
                if self.chance(10) {
                    self.wrong_ledger_create(&img, &context);
                }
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
                let own = match result {
                    Ok(Ok(op)) => {
                        let s = self.ledger.snapshot();
                        assert!(s.used <= self.budget.max_gpu_bytes, "{context}: L1");
                        let handle = op.texture();
                        let key = self.store.gpu(handle).expect("live").key;
                        self.textures.push(MTex {
                            handle,
                            bytes,
                            size: (w, h),
                            key,
                            created: op,
                            creation_settled: false,
                            outstanding: vec![op],
                            failure: None,
                            writes: 0,
                            fresh: true,
                        });
                        self.changes.push(handle);
                        let result = self.gpu_result();
                        self.results.push((op, result));
                        (bytes, 1)
                    }
                    Ok(Err(_)) | Err(_) => {
                        assert_eq!(
                            (self.store.len(), self.store.slot_count()),
                            before,
                            "{context}: a failed creation returns its slot"
                        );
                        (0, 0)
                    }
                };
                let log = self.collect_evictions(&context);
                self.check_call(&observed, &log, own, maintainable, &context);
                if own.1 == 0 && log.evicted > 0 {
                    self.coverage.failed_after_eviction += 1;
                }
            }
            // Một kết quả GPU về (mọi loại lỗi; mất device báo trước, sau, hoặc không báo).
            12..=21 | 28..=31 if !self.results.is_empty() => self.deliver(&context),
            // Huỷ texture ở mọi trạng thái: đối tượng vẫn ở tay chủ (trong `Destroyed`).
            32..=37 if !self.textures.is_empty() => {
                let i = self.below(self.textures.len() as u64) as usize;
                let m = self.textures.swap_remove(i);
                let handle = m.handle;
                if self.chance(20) {
                    self.wrong_ledger_destroy(handle, &context);
                }
                if self.reports.contains(&handle) {
                    self.reports.retain(|&h| h != handle);
                    self.coverage.destroyed_with_report += 1;
                }
                if m.fresh {
                    // Sinh và huỷ giữa hai lần lấy damage: chưa khung nào vẽ nó và không khung nào
                    // vẽ được nữa, nên không mục nào của nó còn lại (Codex wpt2-r1 #1).
                    self.changes.retain(|&h| h != handle);
                    self.coverage.destroyed_unseen += 1;
                } else {
                    if !self.changes.is_empty() {
                        self.coverage.destroyed_seen_with_pending_damage += 1;
                    }
                    self.changes.push(handle);
                }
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
                let cache = self.chance(80).then(|| self.below(2) as usize);
                let retention = match cache {
                    Some(c) => Retention::Retained(self.caches[c].clone()),
                    None => Retention::Frame,
                };
                let gpu = self.below(17) * MIB;
                let cpu = if self.chance(30) { self.below(MIB) } else { 0 };
                let request = ReserveRequest::new(kind, retention, gpu).with_cpu_scratch(cpu);
                let observed = self.observe();
                let maintainable = self.maintainable();
                let filter = |id: ResourceId| self.shared.filter(id);
                let result = self.ledger.try_reserve(request, &filter);
                let own = match result {
                    Ok(grant) => {
                        assert!(
                            self.ledger.used() <= self.budget.max_gpu_bytes,
                            "{context}: L1"
                        );
                        self.shared.owner.borrow_mut().pending.push((grant, cache));
                        (gpu, 1)
                    }
                    Err(_) => (0, 0),
                };
                let log = self.collect_evictions(&context);
                self.check_call(&observed, &log, own, maintainable, &context);
                if own.1 == 0 && log.evicted > 0 {
                    self.coverage.failed_after_eviction += 1;
                }
            }
            // Đối tượng của một grant vừa tồn tại (trên device **hiện tại**, có thể sau mất device).
            53..=57 => {
                let mut owner = self.shared.owner.borrow_mut();
                if !owner.pending.is_empty() {
                    let i = self.below(owner.pending.len() as u64) as usize;
                    let (grant, cache) = owner.pending.swap_remove(i);
                    let gpu = new_object(&self.shared.world, grant.gpu_bytes(), self.epoch());
                    owner.held.push((grant.object_created(), gpu, cache));
                }
            }
            // Bỏ việc trước khi có đối tượng: hoàn trả.
            58..=59 => {
                let mut owner = self.shared.owner.borrow_mut();
                if !owner.pending.is_empty() {
                    let i = self.below(owner.pending.len() as u64) as usize;
                    let (grant, cache) = owner.pending.swap_remove(i);
                    drop(owner);
                    let part = (
                        grant.gpu_bytes(),
                        grant.cpu_scratch_bytes(),
                        grant.soft_quota_bytes(),
                        cache,
                    );
                    let before = self.observe();
                    if self.chance(50) {
                        grant.abort_before_object();
                    } else {
                        drop(grant);
                    }
                    Self::check_dropped_grant(&before, &self.observe(), part, &context);
                }
            }
            // Grant đã có đối tượng: commit, hoặc chủ bỏ đối tượng (vòng đời giải phóng).
            60..=65 => {
                let mut owner = self.shared.owner.borrow_mut();
                if !owner.held.is_empty() {
                    let i = self.below(owner.held.len() as u64) as usize;
                    let (grant, gpu, cache) = owner.held.swap_remove(i);
                    if self.chance(75) {
                        let id = grant.commit();
                        owner.live.push((id, gpu, cache));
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
                    .filter(|(_, g, _)| self.shared.world.objects.borrow()[g.key].epoch == current)
                    .map(|(id, g, _)| (*id, g.key))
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
                    let (id, gpu, _) = owner.live.swap_remove(i);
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
                let c = self.below(2) as usize;
                self.trim(c, &context);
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
            // `set_budget` hoãn (M-8): giảm (có thể dưới `used`) hoặc tăng, giữa lúc có grant mở và
            // khoản chờ. Không gì đổi trước `apply_budget` (L2d (3)).
            97..=101 => {
                let before = self.observe();
                let current = self.next_budget.unwrap_or(self.budget).max_gpu_bytes;
                let max_gpu = if self.chance(50) {
                    self.coverage.budget_lowered += 1;
                    current / 2 + self.below(current / 2 + 1)
                } else {
                    self.coverage.budget_raised += 1;
                    current + self.below(64) * MIB
                };
                if max_gpu < before.s.used {
                    self.coverage.budget_below_used += 1;
                }
                if before.s.open_grants > 0 {
                    self.coverage.budget_with_open_grants += 1;
                }
                if before.s.pending_release > 0 {
                    self.coverage.budget_with_pending_release += 1;
                }
                let budget = ResourceBudget::new(max_gpu, (1 + self.below(8)) * MIB);
                self.ledger.set_budget(budget);
                self.next_budget = Some(budget);
                assert_eq!(
                    self.observe(),
                    before,
                    "{context}: L2d (3) set_budget is deferred: nothing changes before it is applied"
                );
            }
            // Áp ngân sách đã hoãn: chỉ ngân sách đổi, không byte nào chuyển (L1: trần giảm không
            // thu hồi gì).
            102..=104 => {
                let before = self.observe();
                self.ledger.apply_budget();
                if let Some(budget) = self.next_budget.take() {
                    self.budget = budget;
                }
                let mut expected = before;
                expected.s.budget = self.budget;
                assert_eq!(
                    self.observe(),
                    expected,
                    "{context}: L2d (3) applying the budget moves no byte"
                );
            }
            // Hạn mức giảm hoặc tăng (hồ sơ, áp lực, ẩn cửa sổ), rồi cắt một cache.
            105..=109 => {
                let profile = [
                    MemoryProfile::LowMemory,
                    MemoryProfile::Balanced,
                    MemoryProfile::Performance,
                ][self.below(3) as usize];
                let pressure = [
                    MemoryPressure::Normal,
                    MemoryPressure::Low,
                    MemoryPressure::Hidden,
                ][self.below(3) as usize];
                self.mem.set_memory_profile(profile);
                self.mem.set_memory_pressure(pressure);
                let c = self.below(2) as usize;
                self.trim(c, &context);
            }
            110..=124 if !self.textures.is_empty() => self.update(&context),
            125..=130 => self.retain(&context),
            131..=134 => self.unretain(&context),
            _ => {}
        }
        if step.is_multiple_of(29) {
            self.take_reports(&context);
        }
        let (live, physical) = self.store.reports_len();
        assert_eq!(live, self.reports.len(), "{context}: waiting reports");
        assert!(
            physical < 2 * live || physical == 0,
            "{context}: {physical} report slots for {live} reports"
        );
        // Không phải bước nào cũng là một khung: cửa sổ 200 bước lấy damage mỗi bước xen với cửa sổ
        // chỉ lấy mỗi 37 bước, để có chuỗi tạo/cập nhật/huỷ dài không vẽ (Codex wpt2-r1 #1). Bản ghi
        // chưa lấy luôn có đúng các mục mô hình chờ: không mục thừa của texture đã huỷ.
        if (step / 200).is_multiple_of(2) || step.is_multiple_of(37) {
            self.check_damage(&context);
        }
        assert_eq!(
            self.store.damage_len(),
            self.changes.len(),
            "{context}: the damage record holds exactly the expected entries"
        );
        let (live, footprint) = (self.store.damage_len(), self.store.damage_footprint());
        assert!(
            footprint < 2 * live || footprint == 0,
            "{context}: {footprint} damage slots for {live} live entries"
        );
        self.check(&context);
    }

    /// Một lượt phát: báo cáo lấy được là đúng các texture mà mô hình chờ, trừ texture lại `Pending`, với trạng thái lúc này.
    fn take_reports(&mut self, context: &str) {
        let waiting = std::mem::take(&mut self.reports);
        let mut expected = Vec::new();
        for handle in waiting {
            let m = self.textures.iter().find(|m| m.handle == handle);
            match m.expect("a destroyed texture has no report").status() {
                TextureStatus::Pending => self.coverage.report_superseded += 1,
                status => expected.push((handle, status)),
            }
        }
        let damage = self.store.damage_len();
        let until = self.store.report_mark();
        let taken: Vec<_> = std::iter::from_fn(|| self.store.next_report(until))
            .map(|c| (c.texture, c.status))
            .collect();
        assert_eq!(taken, expected, "{context}: reports");
        assert_eq!(self.store.damage_len(), damage, "{context}: D1");
        if !taken.is_empty() && damage > 0 {
            self.coverage.reported_with_pending_damage += 1;
        }
    }

    /// Kết quả GPU ngẫu nhiên của một thao tác.
    fn gpu_result(&self) -> Result<(), TextureFailure> {
        match self.below(8) {
            0 => Err(TextureFailure::OutOfMemory),
            1 => Err(TextureFailure::Validation),
            2 => Err(TextureFailure::DeviceLost),
            _ => Ok(()),
        }
    }

    /// Giao một kết quả GPU (20%: giữ lại để giao trùng; 5%: định danh giả của cùng texture). Mô
    /// hình nhận kết quả khi và chỉ khi định danh còn trong danh sách chờ **của mô hình**.
    fn deliver(&mut self, context: &str) {
        let i = self.below(self.results.len() as u64) as usize;
        let (mut op, result) = if self.chance(20) {
            self.results[i]
        } else {
            self.results.swap_remove(i)
        };
        if self.chance(5) {
            op.op = op.op.wrapping_add(1 + self.below(3));
        }
        let lose = result == Err(TextureFailure::DeviceLost) && self.chance(60);
        let lose_before = self.chance(50);
        if lose && lose_before {
            self.device_lost();
        }
        let change = self.store.resolve(op, result);
        if lose && !lose_before {
            self.device_lost();
        }
        let Some(m) = self
            .textures
            .iter_mut()
            .find(|m| m.handle == op.texture())
            .filter(|m| m.outstanding.contains(&op))
        else {
            assert_eq!(change, None, "{context}: a result of no waiting operation");
            if self.abandoned.contains(&op) {
                self.coverage.abandoned_result_ignored += 1;
            } else {
                self.coverage.late_result_ignored += 1;
            }
            return;
        };
        m.outstanding.retain(|&o| o != op);
        if op == m.created {
            m.creation_settled = true;
        }
        if let Err(failure) = result {
            m.failure.get_or_insert(failure);
        }
        if !m.outstanding.is_empty() {
            assert_eq!(change, None, "{context}: one event once every result is in");
            return;
        }
        let status = m.status();
        let change = change.expect("an event once every result is in");
        assert_eq!(
            (change.texture, change.status),
            (m.handle, status),
            "{context}: event"
        );
        if !self.reports.contains(&m.handle) {
            self.reports.push(m.handle);
        }
        if let TextureStatus::Failed(_) = status {
            self.changes.push(m.handle);
            if m.writes > 0 {
                self.coverage.failed_after_update += 1;
            }
        }
    }

    /// Cập nhật một texture sống: sổ sai (10%), vùng đúng/sai, ảnh đục hoặc có alpha, `prepare`
    /// trả lỗi/panic, `apply` panic sau khi ghi. Kết cục mong đợi suy từ mô hình.
    fn update(&mut self, context: &str) {
        let i = self.below(self.textures.len() as u64) as usize;
        let (handle, (w, h)) = (self.textures[i].handle, self.textures[i].size);
        if self.chance(10) {
            self.wrong_ledger_update(handle, context);
        }
        let size = (1 + self.below(4) as u32, 1 + self.below(4) as u32);
        let origin = if self.chance(5) {
            (u32::MAX, 0)
        } else {
            (
                self.below(u64::from(w) + 1) as u32,
                self.below(u64::from(h) + 1) as u32,
            )
        };
        let fits = u64::from(origin.0) + u64::from(size.0) <= u64::from(w)
            && u64::from(origin.1) + u64::from(size.1) <= u64::from(h);
        let alpha = if self.chance(50) { 255 } else { 90 };
        let img = image(size.0, size.1, alpha);
        let prepare_outcome = self.below(10);
        let apply_panics = self.chance(10);
        let failed = matches!(self.textures[i].status(), TextureStatus::Failed(_));
        let observed = self.observe();
        let maintainable = self.maintainable();
        let world = Rc::clone(&self.shared.world);
        let seen: RefCell<Option<(PixelRegion, Vec<u8>)>> = RefCell::new(None);
        let applied = Cell::new(false);
        let filter = |id: ResourceId| self.shared.filter(id);
        let ledger = &mut self.ledger;
        let store = &mut self.store;
        let result = catch_unwind(AssertUnwindSafe(|| {
            store.update(
                ledger,
                &filter,
                handle,
                origin,
                &img,
                |region, bytes| {
                    *seen.borrow_mut() = Some((region, bytes.to_vec()));
                    match prepare_outcome {
                        0 => Err(Error::Device("injected".into())),
                        1 => resume_unwind(Box::new("prepare panicked")),
                        _ => Ok(()),
                    }
                },
                |gpu, _, _, ()| {
                    world.objects.borrow_mut()[gpu.key].writes += 1;
                    applied.set(true);
                    if apply_panics {
                        resume_unwind(Box::new("apply panicked after writing"));
                    }
                },
            )
        }));
        let log = self.collect_evictions(context);
        self.check_call(&observed, &log, (0, 0), maintainable, context);
        if log.evicted > 0 && !matches!(result, Ok(Ok(_))) {
            self.coverage.failed_after_eviction += 1;
        }
        let seen = seen.into_inner();
        if failed {
            assert!(
                matches!(result, Ok(Err(Error::InvalidHandle(_)))),
                "{context}: D8 a failed texture refuses updates"
            );
            assert!(seen.is_none(), "{context}: prepare ran on a failed texture");
            self.coverage.failed_refused_update += 1;
            return;
        }
        if !fits {
            assert!(
                matches!(result, Ok(Err(Error::InvalidSize(_)))),
                "{context}: the region does not fit"
            );
            assert!(seen.is_none(), "{context}: prepare ran for a bad region");
            return;
        }
        if let Ok(Err(Error::Budget(_))) = result {
            assert_ne!(alpha, 255, "{context}: an opaque update needs no scratch");
            assert!(seen.is_none(), "{context}: prepare ran after a refusal");
            return;
        }
        let (region, bytes) = seen.expect("prepare runs once the CPU checks pass");
        assert_eq!(
            region,
            PixelRegion {
                x: origin.0,
                y: origin.1,
                width: size.0,
                height: size.1
            },
            "{context}: region"
        );
        assert_eq!(
            bytes,
            premultiply_texel([7, 8, 9, alpha]).repeat((size.0 * size.1) as usize),
            "{context}: prepare and apply get premultiplied bytes"
        );
        match prepare_outcome {
            0 => {
                assert!(
                    matches!(result, Ok(Err(Error::Device(_)))),
                    "{context}: prepare error"
                );
                assert!(!applied.get(), "{context}: apply after a prepare error");
                self.coverage.prepare_failed += 1;
                return;
            }
            1 => {
                assert!(
                    result.is_err(),
                    "{context}: a prepare panic keeps unwinding"
                );
                assert!(!applied.get(), "{context}: apply after a prepare panic");
                self.coverage.prepare_panicked += 1;
                return;
            }
            _ => {}
        }
        assert!(
            applied.get(),
            "{context}: apply runs once prepare succeeded"
        );
        let m = &mut self.textures[i];
        m.writes += 1;
        self.changes.push(handle);
        if apply_panics {
            assert!(result.is_err(), "{context}: an apply panic keeps unwinding");
            // Định danh mà kho đã cấp cho cập nhật bị bỏ (revision của nó): GPU vẫn có thể báo kết
            // quả cho nó; kết quả đó phải bị bỏ.
            let abandoned = TextureOp {
                texture: handle,
                op: self.store.revision(handle).expect("live"),
            };
            let result = self.gpu_result();
            self.results.push((abandoned, result));
            self.abandoned.insert(abandoned);
            self.coverage.apply_panicked += 1;
            return;
        }
        let op = match result {
            Ok(Ok(op)) => op,
            other => panic!("{context}: the update was not accepted: {other:?}"),
        };
        assert_eq!(op.texture(), handle, "{context}: the operation's texture");
        m.outstanding.push(op);
        let result = self.gpu_result();
        self.results.push((op, result));
        self.coverage.updates_accepted += 1;
    }

    /// Tiêu chí (c) ở chỗ damage được ghi thật: bản ghi damage của bước (`take_damage`) liệt kê đúng
    /// các texture mà mô hình chờ đổi nội dung quan sát được, theo thứ tự; revision của mỗi mục tăng
    /// ngặt; revision của texture sống bằng revision cuối mà damage báo (revision không đổi ngoài
    /// damage).
    fn check_damage(&mut self, context: &str) {
        let damage = self.store.take_damage();
        let changes = std::mem::take(&mut self.changes);
        assert_eq!(
            damage.iter().map(|d| d.texture).collect::<Vec<_>>(),
            changes,
            "{context}: observable change <=> damage"
        );
        for d in &damage {
            let last = self.revisions.entry(d.texture).or_insert(0);
            assert!(
                d.revision > *last,
                "{context}: damage without a new revision ({} <= {last})",
                d.revision
            );
            *last = d.revision;
        }
        for m in &self.textures {
            assert_eq!(
                self.store.revision(m.handle).ok(),
                self.revisions.get(&m.handle).copied(),
                "{context}: the revision moved without damage"
            );
        }
        for m in &mut self.textures {
            m.fresh = false;
        }
    }

    /// Mọi thứ quan sát được của kho và **hai** sổ (sổ của kho và sổ sai), để khẳng định một lời gọi
    /// với sổ sai không đổi gì (r6 #2, #3).
    fn everything(&self) -> impl PartialEq + std::fmt::Debug + use<> {
        let textures: Vec<_> = self
            .textures
            .iter()
            .map(|m| (self.store.info(m.handle), self.store.revision(m.handle)))
            .collect();
        let objects: Vec<(bool, bool, u64)> = self
            .shared
            .world
            .objects
            .borrow()
            .iter()
            .map(|o| (o.held, o.confirmed, o.writes))
            .collect();
        (
            (
                self.store.len(),
                self.store.slot_count(),
                self.store.last_revision(),
            ),
            textures,
            objects,
            self.observe(),
            self.other.snapshot(),
        )
    }

    /// Bộ lọc của lời gọi với sổ sai: không bao giờ được hỏi (kiểm danh tính trước mọi việc).
    fn never_asked(_: ResourceId) -> bool {
        panic!("the eviction filter was asked before the ledger was checked")
    }

    /// r6 #3: tạo với sổ sai ⇒ `InvalidHandle`, `make` không chạy, kho và hai sổ không đổi.
    fn wrong_ledger_create(&mut self, img: &DecodedImage, context: &str) {
        let before = self.everything();
        let mut called = false;
        let result = self
            .store
            .create(&mut self.other, &Self::never_asked, img, |_| {
                called = true;
                Err(Error::Device("unreachable".into()))
            });
        assert!(matches!(result, Err(Error::InvalidHandle(_))), "{context}");
        assert!(!called, "{context}: make ran with the wrong ledger");
        assert_eq!(self.everything(), before, "{context}: wrong-ledger create");
    }

    /// D33: cập nhật với sổ sai, ở mọi trạng thái và cả ảnh đục ⇒ `InvalidHandle`, không closure nào
    /// chạy, bộ lọc không được hỏi, kho và hai sổ không đổi.
    fn wrong_ledger_update(&mut self, handle: TextureHandle, context: &str) {
        let before = self.everything();
        let called = Cell::new(false);
        let alpha = if self.chance(50) { 255 } else { 90 };
        let result = self.store.update(
            &mut self.other,
            &Self::never_asked,
            handle,
            (0, 0),
            &image(1, 1, alpha),
            |_, _| {
                called.set(true);
                Ok(())
            },
            |_, _, _, ()| called.set(true),
        );
        assert!(matches!(result, Err(Error::InvalidHandle(_))), "{context}");
        assert!(
            !called.get(),
            "{context}: a closure ran with the wrong ledger"
        );
        assert_eq!(self.everything(), before, "{context}: wrong-ledger update");
    }

    /// r6 #2: huỷ với sổ sai, ở mọi trạng thái (kể cả `Pending`) ⇒ `InvalidHandle`, kho và hai sổ
    /// không đổi.
    fn wrong_ledger_destroy(&mut self, handle: TextureHandle, context: &str) {
        let before = self.everything();
        let refused = matches!(
            self.store.destroy(&mut self.other, handle, self.submit),
            Err(Error::InvalidHandle(_))
        );
        assert!(refused, "{context}: the wrong ledger is refused");
        assert_eq!(self.everything(), before, "{context}: wrong-ledger destroy");
    }

    /// Chỉ số trong `Owner::live` của một mục bất kỳ có (`retained`) hoặc không có cache.
    fn pick_live(&self, retained: bool) -> Option<usize> {
        let of_group: Vec<usize> = self
            .shared
            .owner
            .borrow()
            .live
            .iter()
            .enumerate()
            .filter(|(_, (.., cache))| cache.is_some() == retained)
            .map(|(i, _)| i)
            .collect();
        (!of_group.is_empty()).then(|| of_group[self.below(of_group.len() as u64) as usize])
    }

    /// Khung → Giữ lại: chỉ `held` L2c của đúng cache đó tăng, đúng byte của đối tượng; bị từ chối
    /// (chỉ khi vượt hạn mức) thì không gì đổi. Không bao giờ đuổi.
    fn retain(&mut self, context: &str) {
        let Some(i) = self.pick_live(false) else {
            return;
        };
        let c = self.below(2) as usize;
        let (id, bytes) = {
            let owner = self.shared.owner.borrow();
            let (id, gpu, _) = &owner.live[i];
            (*id, self.shared.world.objects.borrow()[gpu.key].bytes)
        };
        let mut expected = self.observe();
        // (I1) của `MemoryLedger`: hạn mức của cache và trần chung của loại (tổng các hạn mức).
        let held: u64 = expected.caches.iter().map(|&(held, _)| held).sum();
        let limit: u64 = self.caches.iter().map(EngineCache::quota).sum();
        let fits = expected.caches[c].0 + bytes <= self.caches[c].quota() && held + bytes <= limit;
        let kept = self.ledger.retain(id, &self.caches[c]);
        assert_eq!(kept, fits || bytes == 0, "{context}: retain asks the quota");
        if kept {
            self.shared.owner.borrow_mut().live[i].2 = Some(c);
            expected.caches[c].0 += bytes;
            expected.caches[c].1 += bytes;
            self.coverage.retained += 1;
        } else {
            self.coverage.retain_refused += 1;
        }
        assert_eq!(
            self.observe(),
            expected,
            "{context}: retain moves tier 3 only"
        );
        assert!(
            self.ledger.take_evictions().is_empty(),
            "{context}: retain never evicts"
        );
    }

    /// Giữ lại → Khung: chỉ `held` L2c của cache của mục giảm, đúng byte của đối tượng.
    fn unretain(&mut self, context: &str) {
        let Some(i) = self.pick_live(true) else {
            return;
        };
        let (id, bytes, c) = {
            let mut owner = self.shared.owner.borrow_mut();
            let (id, gpu, cache) = &mut owner.live[i];
            let bytes = self.shared.world.objects.borrow()[gpu.key].bytes;
            (*id, bytes, cache.take().expect("a retained entry"))
        };
        let mut expected = self.observe();
        assert!(self.ledger.unretain(id), "{context}: unretain");
        expected.caches[c].0 -= bytes;
        expected.caches[c].1 -= bytes;
        assert_eq!(
            self.observe(),
            expected,
            "{context}: unretain moves tier 3 only"
        );
        self.coverage.unretained += 1;
    }

    /// Cắt cache `c` với bộ lọc tái nhập, rồi kiểm L2d, L2e và QĐ-14.
    fn trim(&mut self, c: usize, context: &str) {
        let observed = self.observe();
        let maintainable = self.maintainable();
        if observed.s.open_grants > 0 {
            let owner = self.shared.owner.borrow();
            let open_tier3 = owner
                .pending
                .iter()
                .any(|(g, cache)| *cache == Some(c) && g.soft_quota_bytes() > 0)
                || owner
                    .held
                    .iter()
                    .any(|(g, _, cache)| *cache == Some(c) && g.soft_quota_bytes() > 0);
            if open_tier3 && observed.caches[c].1 > self.caches[c].quota() {
                self.coverage.trim_with_open_tier3 += 1;
            }
        }
        let cache = self.caches[c].clone();
        let filter = |id: ResourceId| self.shared.filter(id);
        let outcome = self.ledger.trim_cache(&cache, &filter);
        let log = self.collect_evictions(context);
        self.check_call(&observed, &log, (0, 0), maintainable, context);
        self.check_trim(c, outcome, &log, context);
        if outcome.pinned_over_quota > 0 {
            self.coverage.trim_debt += 1;
        }
        if outcome.evicted > 0 {
            self.coverage.trim_evicted += 1;
        }
    }

    /// L2d cho một lời gọi có thể đuổi; thêm L2a/L2e nếu lời gọi không tạo grant nào.
    fn check_call(
        &self,
        before: &Observed,
        log: &FilterLog,
        own: (u64, usize),
        maintainable: u64,
        context: &str,
    ) {
        let after = self.observe();
        Self::check_movements(before, &after, log, own, maintainable, context);
        if own.1 == 0 {
            Self::check_failed_call(before, &after, log, context);
        }
    }

    fn device_lost(&mut self) {
        for i in 0..self.results.len() {
            if self.chance(50) {
                self.results[i].1 = Err(TextureFailure::DeviceLost);
            }
        }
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
        for (grant, gpu, _) in owner.held.drain(..) {
            self.tickets.push((grant.begin_release(self.submit), gpu));
        }
        for (id, gpu, _) in owner.live.drain(..) {
            self.tickets.push((
                self.ledger.begin_release(id, self.submit).expect("live"),
                gpu,
            ));
        }
        for m in std::mem::take(&mut self.textures) {
            self.destroyed.push(
                self.store
                    .destroy(&mut self.ledger, m.handle, self.submit)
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

fn run(seed: u64, steps: usize) -> Coverage {
    let mut run = Run::new(seed);
    for step in 0..steps {
        run.step(step);
    }
    let coverage = run.coverage;
    run.close();
    coverage
}

/// Mô hình sở hữu với tiêm lỗi tại mọi điểm, trên luồng có hạn giờ (bộ lọc tái nhập không được
/// làm sổ tự deadlock).
#[test]
fn ownership_model_with_fault_injection_and_reentrant_filters() {
    use std::sync::mpsc::{RecvTimeoutError, channel};
    let (done, wait) = channel();
    std::thread::spawn(move || {
        let mut total = Coverage::default();
        for seed in [3, 17, 99, 0xABCD, 0x0015_0004, 0xFEED_F00D, 0x0015_0005] {
            total.add(&run(seed, 3_000));
        }
        let _ = done.send(total);
    });
    match wait.recv_timeout(std::time::Duration::from_secs(120)) {
        Ok(c) => assert!(c.all().iter().all(|&n| n > 0), "coverage: {c:?}"),
        Err(RecvTimeoutError::Timeout) => panic!("deadlock: the model did not finish in 120 s"),
        Err(RecvTimeoutError::Disconnected) => panic!("the model panicked"),
    }
}
