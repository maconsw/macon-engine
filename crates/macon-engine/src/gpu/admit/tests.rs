//! Test CPU của phép nhận chỗ (`gpu/admit.rs`, Codex ed3a-r1 #1, #2): ca viết tay; mô hình ngẫu nhiên (khung
//! ngẫu nhiên, ngân sách ngẫu nhiên, 3.000 seed cố định) với oracle độc lập viết thẳng từ bất biến, kiểm sau
//! MỖI bước: bước bị bỏ chỉ khi không vừa kể cả khi thả `R`; tổng GPU không vượt trần khi `R` còn; `R` bị thả
//! TRƯỚC bước tạo/bỏ mà thả giúp được hay `R` góp vào phần thiếu; mỗi đột biến phải làm mô hình đỏ.

//!
//! Nhánh "`R` vắng" (E-D3a fix2): bộ đếm tất định `probe` (không đồng hồ) cho thấy một phiên `R` vắng không
//! đọc `R` và không gọi `Accounting::admission` lần nào, dù 12.000 glyph; quyết định của nhánh này trùng phép
//! nhận chỗ đầy đủ (oracle viết thẳng và chính `admission`); phiên dài thả `R` giữa chừng rồi đi nhánh này.

use std::cell::Cell;
use std::rc::Rc;

use super::log::{self, Step};
use super::probe::Work;
use super::{Admit, Item, SceneHolder};
use crate::gpu::retained::policy::{MUTATION, Mutation};
use crate::resource::{Accounting, Admission, Demand, ResourceBudget};

/// `R` giả: chỉ có byte; thả ⇒ 0.
struct FakeScene {
    bytes: u64,
}

impl SceneHolder for FakeScene {
    fn scene_bytes(&self) -> u64 {
        self.bytes
    }

    fn shed_scene(&mut self) {
        self.bytes = 0;
    }

    fn shed_idle(&mut self) -> u64 {
        0
    }
}

fn acct(max_gpu: u64, max_cpu: u64) -> Accounting {
    Accounting {
        budget: ResourceBudget::new(max_gpu, max_cpu),
        ..Accounting::default()
    }
}

fn steps(log: &log::Log) -> Vec<Step> {
    log.steps.iter().map(|&(s, _, _)| s).collect()
}

const VIEWPORT: Demand = Demand {
    gpu: 300,
    instance: 64,
};

#[test]
fn fits_with_the_scene_target_keeps_it() {
    let a = acct(1000, 1000);
    let mut scene = FakeScene { bytes: 200 };
    log::start();
    assert!(Admit::new(&a, &mut scene, 100, 0).admit(Item::Viewport, VIEWPORT));
    let log = log::take();
    assert_eq!(scene.bytes, 200);
    assert_eq!(steps(&log), [Step::Grant(Item::Viewport)]);
    assert_eq!(log.peak_with_scene, Some((100 + 200 + 300 + 64, 1000)));
    assert_eq!(log.over, 0);
}

/// Chỉ vừa khi không có `R` ⇒ `R` bị thả TRƯỚC khi nhận (nhật ký: `Shed` rồi `Grant`), tổng không vượt.
#[test]
fn fits_only_without_the_scene_target_sheds_it_first() {
    let a = acct(1000, 1000);
    let mut scene = FakeScene { bytes: 300 };
    log::start();
    assert!(Admit::new(&a, &mut scene, 600, 0).admit(Item::ColorAtlas, VIEWPORT));
    let log = log::take();
    assert_eq!(scene.bytes, 0);
    assert_eq!(steps(&log), [Step::Shed, Step::Grant(Item::ColorAtlas)]);
    assert_eq!(log.steps[1].1, 600 + 300 + 64);
    assert_eq!(log.over, 0);
}

/// Không vừa kể cả khi thả `R` mà `R` góp vào phần thiếu GPU ⇒ thả `R` TRƯỚC khi bỏ.
#[test]
fn a_gpu_shortfall_sheds_the_scene_target_before_denying() {
    let a = acct(1000, 1000);
    let mut scene = FakeScene { bytes: 50 };
    log::start();
    assert!(!Admit::new(&a, &mut scene, 990, 0).admit(Item::Rect, Demand::instance(64)));
    assert_eq!(scene.bytes, 0);
    assert_eq!(steps(&log::take()), [Step::Shed, Step::Deny(Item::Rect)]);
}

/// Chỉ thiếu CPU: thả `R` không giúp gì ⇒ giữ `R`, bỏ bước.
#[test]
fn a_cpu_shortfall_keeps_the_scene_target() {
    let a = acct(1000, 100);
    let mut scene = FakeScene { bytes: 50 };
    log::start();
    assert!(!Admit::new(&a, &mut scene, 0, 0).admit(Item::Glyph, Demand::instance(128)));
    assert_eq!(scene.bytes, 50);
    assert_eq!(steps(&log::take()), [Step::Deny(Item::Glyph)]);
}

/// Trong một phiên (một primitive chữ), atlas vừa nhận cộng vào phần giữ: glyph sau thấy nó.
#[test]
fn a_session_counts_what_it_granted() {
    let a = acct(1000, 1000);
    let mut scene = FakeScene { bytes: 0 };
    let mut admit = Admit::new(&a, &mut scene, 0, 0);
    let atlas = Demand {
        gpu: 900,
        instance: 64,
    };
    assert!(admit.admit(Item::ColorAtlas, atlas));
    assert_eq!(admit.room(), (100, 1000));
    assert!(admit.admit(Item::Glyph, Demand::instance(100)));
    assert!(!admit.admit(Item::Glyph, Demand::instance(101)));
}

// --- Mô hình ngẫu nhiên -------------------------------------------------------------------------------

/// xorshift64* với seed cố định.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }

    fn pct(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
}

const ITEMS: [Item; 6] = [
    Item::Rect,
    Item::Glyph,
    Item::ColorAtlas,
    Item::Viewport,
    Item::Target,
    Item::Frame,
];

fn random_demand(rng: &mut Rng, item: Item, max_gpu: u64) -> Demand {
    let gpu = |rng: &mut Rng| 1 + rng.below(max_gpu / 3);
    match item {
        Item::Rect => Demand::instance(64),
        Item::Glyph => Demand::instance(64 * (1 + rng.below(8))),
        Item::ColorAtlas => Demand {
            gpu: gpu(rng),
            instance: 64 * (1 + rng.below(4)),
        },
        Item::Viewport => Demand {
            gpu: gpu(rng),
            instance: 64,
        },
        Item::Target | Item::AppTexture | Item::AppMesh => Demand {
            gpu: gpu(rng),
            instance: 0,
        },
        Item::Frame | Item::Attachment => Demand::default(),
    }
}

/// Số lần mỗi nhánh của oracle xuất hiện.
#[derive(Debug, Default)]
struct Coverage {
    fits: u64,
    after_shed: u64,
    shed_then_deny: u64,
    deny_keep: u64,
    /// Bước của phiên dài đi nhánh "`R` vắng" (`R` vắng từ đầu hoặc đã bị thả trong phiên).
    absent: u64,
}

/// Một khung: ngân sách, phần giữ, `R` ngẫu nhiên, rồi một chuỗi bước. Oracle viết thẳng từ bất biến (không
/// gọi `Accounting::admission`): tổng GPU/CPU sau bước, vừa khi có/không có `R`.
fn run_seed(seed: u64, cov: &mut Coverage) -> Result<(), String> {
    let mut rng = Rng::new(seed);
    for frame in 0..10 {
        let max_gpu = 1_000 + rng.below(9_000);
        let max_cpu = 500 + rng.below(9_000);
        let mut a = acct(max_gpu, max_cpu);
        a.reserved_gpu = rng.below(max_gpu / 2);
        a.reserved_cpu = rng.below(max_cpu / 2);
        a.pending_instance = rng.below(300);
        let mut held = rng.below(max_gpu / 2);
        let mut used = rng.below(200);
        let start_scene = if rng.pct(75) {
            1 + rng.below(max_gpu / 2)
        } else {
            0
        };
        let mut scene = FakeScene { bytes: start_scene };
        for step in 0..12 {
            let ctx = |what: &str| format!("seed {seed} khung {frame} bước {step}: {what}");
            let item = ITEMS[rng.below(ITEMS.len() as u64) as usize];
            let demand = random_demand(&mut rng, item, max_gpu);
            // Oracle.
            let live = a.pending_instance + used + demand.instance;
            let gpu_total = a.reserved_gpu + held + live + demand.gpu;
            let cpu_total = a.reserved_cpu + live;
            let r = scene.bytes;
            let fits_without = gpu_total <= max_gpu && cpu_total <= max_cpu;
            let expect_ok = fits_without;
            let expect_shed = r > 0 && gpu_total + r > max_gpu;
            let mut expect_steps = Vec::new();
            if expect_shed {
                expect_steps.push(Step::Shed);
            }
            if !expect_ok {
                expect_steps.push(Step::Deny(item));
            } else if demand.gpu > 0 || item == Item::Frame {
                expect_steps.push(Step::Grant(item));
            }
            match (expect_ok, expect_shed) {
                (true, false) => cov.fits += 1,
                (true, true) => cov.after_shed += 1,
                (false, true) => cov.shed_then_deny += 1,
                (false, false) => cov.deny_keep += 1,
            }
            log::start();
            let ok = Admit::new(&a, &mut scene, held, used).admit(item, demand);
            let got = log::take();
            if ok != expect_ok {
                return Err(ctx(&format!(
                    "{item:?} {demand:?}: nhận {ok}, oracle {expect_ok} (R {r}, GPU {gpu_total}/{max_gpu}, CPU {cpu_total}/{max_cpu})"
                )));
            }
            let want_scene = if expect_shed { 0 } else { r };
            if scene.bytes != want_scene {
                return Err(ctx(&format!(
                    "{item:?}: R còn {} byte, oracle {want_scene}",
                    scene.bytes
                )));
            }
            if steps(&got) != expect_steps {
                return Err(ctx(&format!(
                    "{item:?}: nhật ký {:?} ≠ {expect_steps:?}",
                    steps(&got)
                )));
            }
            // Bất biến: bước được nhận không làm tổng (kể cả `R` còn lại) vượt trần.
            if ok && gpu_total + scene.bytes > max_gpu {
                return Err(ctx(&format!(
                    "{item:?}: tổng {} > trần {max_gpu} khi R còn",
                    gpu_total + scene.bytes
                )));
            }
            if got.over > 0 {
                return Err(ctx("nhật ký đếm bước vượt trần"));
            }
            if ok {
                held += demand.gpu;
                used += demand.instance;
            }
        }
    }
    Ok(())
}

const SEEDS: u64 = 3_000;

/// `R` giả dùng chung với oracle (phiên giữ `&mut` thứ giữ `R` suốt nhiều bước).
struct SharedScene(Rc<Cell<u64>>);

impl SceneHolder for SharedScene {
    fn scene_bytes(&self) -> u64 {
        self.0.get()
    }

    fn shed_scene(&mut self) {
        self.0.set(0);
    }

    fn shed_idle(&mut self) -> u64 {
        0
    }
}

/// Như [`run_seed`] nhưng MỘT phiên cho cả khung (như một primitive chữ): nhu cầu instance tính từ
/// `used_here` lúc mở phiên, thứ cấp GPU được nhận cộng vào phần giữ của phiên, `R` bị thả giữa chừng thì các
/// bước sau đi nhánh "`R` vắng" của chính phiên đó.
fn run_session_seed(seed: u64, cov: &mut Coverage) -> Result<(), String> {
    let mut rng = Rng::new(seed ^ 0x5E55_1011);
    for frame in 0..10 {
        let max_gpu = 1_000 + rng.below(9_000);
        let max_cpu = 500 + rng.below(9_000);
        let mut a = acct(max_gpu, max_cpu);
        a.reserved_gpu = rng.below(max_gpu / 2);
        a.reserved_cpu = rng.below(max_cpu / 2);
        a.pending_instance = rng.below(300);
        let mut held = rng.below(max_gpu / 2);
        let used = rng.below(200);
        let start = if rng.pct(75) {
            1 + rng.below(max_gpu / 2)
        } else {
            0
        };
        let shared = Rc::new(Cell::new(start));
        let mut scene = SharedScene(Rc::clone(&shared));
        let mut admit = Admit::new(&a, &mut scene, held, used);
        for step in 0..12 {
            let ctx = |what: &str| format!("phiên seed {seed} khung {frame} bước {step}: {what}");
            let item = ITEMS[rng.below(ITEMS.len() as u64) as usize];
            let demand = random_demand(&mut rng, item, max_gpu);
            let live = a.pending_instance + used + demand.instance;
            let gpu_total = a.reserved_gpu + held + live + demand.gpu;
            let cpu_total = a.reserved_cpu + live;
            let r = shared.get();
            let expect_ok = gpu_total <= max_gpu && cpu_total <= max_cpu;
            let expect_shed = r > 0 && gpu_total + r > max_gpu;
            if r == 0 {
                cov.absent += 1;
            }
            log::start();
            let ok = admit.admit(item, demand);
            let got = log::take();
            if ok != expect_ok {
                return Err(ctx(&format!(
                    "{item:?} {demand:?}: nhận {ok}, oracle {expect_ok} (R {r}, GPU {gpu_total}/{max_gpu}, CPU {cpu_total}/{max_cpu})"
                )));
            }
            let want_scene = if expect_shed { 0 } else { r };
            if shared.get() != want_scene {
                return Err(ctx(&format!(
                    "{item:?}: R còn {} byte, oracle {want_scene}",
                    shared.get()
                )));
            }
            if (got.first(|s| s == Step::Shed).is_some()) != expect_shed {
                return Err(ctx(&format!("{item:?}: nhật ký {:?}", steps(&got))));
            }
            if got.over > 0 {
                return Err(ctx("nhật ký đếm bước vượt trần"));
            }
            if ok {
                held += demand.gpu;
            }
        }
    }
    Ok(())
}

fn run_all() -> Result<Coverage, String> {
    let mut cov = Coverage::default();
    for seed in 0..SEEDS {
        run_seed(seed, &mut cov)?;
        run_session_seed(seed, &mut cov)?;
    }
    Ok(cov)
}

#[test]
fn admission_model_holds_on_random_frames_and_budgets() {
    let cov = run_all().unwrap_or_else(|e| panic!("{e}"));
    eprintln!("độ phủ mô hình nhận chỗ ({SEEDS} seed): {cov:?}");
    for (name, n) in [
        ("vừa, giữ R", cov.fits),
        ("thả R rồi nhận", cov.after_shed),
        ("thả R rồi bỏ", cov.shed_then_deny),
        ("bỏ, giữ R", cov.deny_keep),
        ("phiên dài, R vắng", cov.absent),
    ] {
        assert!(n > 0, "nhánh {name} chưa được phủ");
    }
}

/// Đặt đột biến cho luồng này trong phạm vi; về `Mutation::None` khi huỷ.
struct Mutant;

impl Mutant {
    fn set(m: Mutation) -> Self {
        MUTATION.with(|c| c.set(m));
        Self
    }
}

impl Drop for Mutant {
    fn drop(&mut self) {
        MUTATION.with(|c| c.set(Mutation::None));
    }
}

#[test]
fn every_admission_mutation_is_caught_by_the_model() {
    let mutations = [
        Mutation::AdmitAfterCreate,
        Mutation::AdmitCountsScene,
        Mutation::ShedAfterDeny,
    ];
    for m in mutations {
        let _mutant = Mutant::set(m);
        let err = run_all().expect_err(&format!("đột biến {m:?} không bị mô hình bắt"));
        eprintln!("bắt được {m:?}: {err}");
    }
}

// --- Nhánh "`R` vắng": tương đương và khối lượng việc ---------------------------------------------------

/// Quyết định của nhánh "`R` vắng" (phiên [`Admit::absent`], nhiều bước, thứ cấp GPU cộng vào phần giữ) trùng
/// cả oracle viết thẳng lẫn `Accounting::admission(held, 0, ..) == Fits` và `Accounting::fits`, ở 3.000 seed:
/// ngân sách nhỏ, lớn và `u64::MAX`, phần đã có vượt trần (kể cả nhu cầu 0), mọi loại bước. Miền: các tổng
/// không tràn `u64` (byte thật của tài nguyên).
#[test]
fn absent_branch_matches_the_admission() {
    let mut checked = [0_u64; 2];
    for seed in 0..SEEDS {
        let mut rng = Rng::new(seed ^ 0xAB5E_4700);
        let max_gpu = match rng.below(3) {
            0 => 1_000 + rng.below(9_000),
            1 => 1 << 40,
            _ => u64::MAX,
        };
        let max_cpu = if rng.pct(20) {
            u64::MAX
        } else {
            500 + rng.below(9_000)
        };
        let scale = max_gpu.min(1 << 40) / 2;
        let mut a = acct(max_gpu, max_cpu);
        a.reserved_gpu = rng.below(scale);
        a.reserved_cpu = rng.below(max_cpu.min(1 << 40) / 2);
        a.pending_instance = rng.below(300);
        let mut held = rng.below(scale + 2_000);
        let used = rng.below(400);
        let mut scene = FakeScene { bytes: 0 };
        let mut admit = Admit::absent(&a, &mut scene, held, used);
        for step in 0..12 {
            let item = ITEMS[rng.below(ITEMS.len() as u64) as usize];
            let demand = random_demand(&mut rng, item, scale.max(3));
            let live = a.pending_instance + used + demand.instance;
            let oracle = a.reserved_gpu + held + live + demand.gpu <= max_gpu
                && a.reserved_cpu + live <= max_cpu;
            let full = a.admission(held, 0, used, demand) == Admission::Fits;
            let got = admit.admit(item, demand);
            assert_eq!(
                (got, full, a.fits(held, used, demand)),
                (oracle, oracle, oracle),
                "seed {seed} bước {step}: {item:?} {demand:?} (nhánh vắng, admission, fits ≠ oracle)"
            );
            checked[usize::from(oracle)] += 1;
            if got {
                held += demand.gpu;
            }
        }
    }
    eprintln!(
        "nhánh R vắng: {} bước vừa, {} bước bỏ",
        checked[1], checked[0]
    );
    assert!(checked.iter().all(|&n| n > 0), "phải phủ cả vừa lẫn bỏ");
}

/// Khối lượng việc của phiên "`R` vắng" cho một primitive chữ 12.000 glyph (tải của `frame_report
/// overhead`), có một atlas màu giữa chừng: mọi glyph được nhận, KHÔNG đọc `R`, KHÔNG gọi
/// `Accounting::admission`. Mở bằng `Admit::new` khi `R` vắng: đúng một lần đọc, vẫn 0 lần gọi. `Admit` không
/// có drop glue (không sở hữu bộ nhớ heap): mở phiên không cấp phát.
fn absent_session_work() -> Result<(), String> {
    const GLYPHS: u64 = 12_000;
    const QUAD: u64 = 64;
    let a = acct(1 << 30, 1 << 30);
    // Số bước được nhận: 12.000 glyph + 1 atlas màu.
    let run = |admit: &mut Admit<'_, FakeScene>| {
        let mut granted = 0;
        for i in 0..GLYPHS {
            let need = (i + 1) * QUAD;
            granted += u64::from(admit.admit(Item::Glyph, Demand::instance(need)));
            if i == 100 {
                let atlas = Demand {
                    gpu: 4 << 20,
                    instance: need,
                };
                granted += u64::from(admit.admit(Item::ColorAtlas, atlas));
            }
        }
        granted
    };
    let mut scene = FakeScene { bytes: 0 };
    let before = Work::now();
    let granted = run(&mut Admit::absent(&a, &mut scene, 4_096, 0));
    let work = Work::since(before);
    if granted != GLYPHS + 1 || work.scene_reads != 0 || work.admissions != 0 {
        return Err(format!(
            "phiên R vắng: nhận {granted}/{GLYPHS} glyph + 1 atlas, việc {work:?} (phải 0 lần đọc R, 0 lần admission)"
        ));
    }
    let before = Work::now();
    let granted = run(&mut Admit::new(&a, &mut scene, 4_096, 0));
    let work = Work::since(before);
    if granted != GLYPHS + 1 || work.scene_reads != 1 || work.admissions != 0 {
        return Err(format!(
            "Admit::new khi R vắng: nhận {granted}/{GLYPHS} glyph + 1 atlas, việc {work:?} (phải 1 lần đọc R, 0 lần admission)"
        ));
    }
    if std::mem::needs_drop::<Admit<'static, crate::gpu::retained::SceneHold<'static>>>() {
        return Err("Admit có drop glue (có thể sở hữu bộ nhớ heap)".into());
    }
    Ok(())
}

#[test]
fn absent_session_reads_nothing_and_calls_no_admission() {
    absent_session_work().unwrap_or_else(|e| panic!("{e}"));
}

/// Đối chứng (bộ đếm sống): khi `R` đang giữ, mỗi glyph đi phép nhận chỗ đầy đủ (một lần gọi `admission`
/// mỗi glyph), `R` đọc một lần lúc mở phiên.
#[test]
fn a_held_scene_target_is_admitted_per_step() {
    let a = acct(1 << 30, 1 << 30);
    let mut scene = FakeScene { bytes: 1_000 };
    let before = Work::now();
    let mut admit = Admit::new(&a, &mut scene, 0, 0);
    for i in 0..100 {
        assert!(admit.admit(Item::Glyph, Demand::instance((i + 1) * 64)));
    }
    assert_eq!(
        Work::since(before),
        Work {
            scene_reads: 1,
            admissions: 100
        }
    );
}

/// Đột biến bộ đếm: phiên `R` vắng gọi `admission` cho mỗi glyph (đúng kết quả, thừa việc) phải bị bắt.
#[test]
fn absent_work_mutation_is_caught() {
    let _mutant = Mutant::set(Mutation::AbsentUsesAdmission);
    let err = absent_session_work().expect_err("đột biến AbsentUsesAdmission không bị bộ đếm bắt");
    eprintln!("bắt được AbsentUsesAdmission: {err}");
}
