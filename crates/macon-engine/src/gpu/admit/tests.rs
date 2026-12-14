//! Test CPU của phép nhận chỗ (`gpu/admit.rs`, Codex ed3a-r1 #1, #2): ca viết tay; mô hình ngẫu nhiên (khung
//! ngẫu nhiên, ngân sách ngẫu nhiên, 3.000 seed cố định) với oracle độc lập viết thẳng từ bất biến, kiểm sau
//! MỖI bước: bước bị bỏ chỉ khi không vừa kể cả khi thả `R`; tổng GPU không vượt trần khi `R` còn; `R` bị thả
//! TRƯỚC bước tạo/bỏ mà thả giúp được hay `R` góp vào phần thiếu; mỗi đột biến phải làm mô hình đỏ.

use super::log::{self, Step};
use super::{Admit, Item, SceneHolder};
use crate::gpu::retained::policy::{MUTATION, Mutation};
use crate::resource::{Accounting, Demand, ResourceBudget};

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
        Item::Target | Item::AppTexture => Demand {
            gpu: gpu(rng),
            instance: 0,
        },
        Item::Frame => Demand::default(),
    }
}

/// Số lần mỗi nhánh của oracle xuất hiện.
#[derive(Debug, Default)]
struct Coverage {
    fits: u64,
    after_shed: u64,
    shed_then_deny: u64,
    deny_keep: u64,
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

fn run_all() -> Result<Coverage, String> {
    let mut cov = Coverage::default();
    for seed in 0..SEEDS {
        run_seed(seed, &mut cov)?;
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
