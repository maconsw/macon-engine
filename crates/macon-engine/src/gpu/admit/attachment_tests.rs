//! Test CPU của ô rảnh trong phép nhận chỗ (WP-MSAA b4, `changes/WP-MSAA.md` 3.5): attachment nhiều mẫu rảnh của khung
//! trước, rồi ô rảnh khác, bị thả trước `R`, chỉ khi thiếu chỗ GPU, và chỗ được tính lại trước khi bỏ bước hay cắt chữ.

use std::cell::Cell;

use super::log::{self, Step};
use super::probe::Work;
use super::{Admit, Item, SceneHolder};
use crate::resource::{Accounting, Demand, ResourceBudget};

/// Thứ giữ giả: byte `R`, byte attachment rảnh và ô rảnh khác (hai bậc, cũng nằm trong phần giữ của phiên), và số lần bị
/// hỏi thả.
#[derive(Default)]
struct Fake {
    scene: Cell<u64>,
    attachments: Cell<u64>,
    others: Cell<u64>,
    asked: Cell<u32>,
}

impl Fake {
    fn new(scene: u64, attachments: u64) -> Self {
        Self {
            scene: Cell::new(scene),
            attachments: Cell::new(attachments),
            others: Cell::new(0),
            asked: Cell::new(0),
        }
    }
}

/// Phiên giữ `&mut` thứ giữ; test đọc qua tham chiếu dùng chung.
struct Handle<'a>(&'a Fake);

impl SceneHolder for Handle<'_> {
    fn scene_bytes(&self) -> u64 {
        self.0.scene.get()
    }

    fn shed_scene(&mut self) {
        self.0.scene.set(0);
    }

    fn shed_idle(&mut self) -> u64 {
        self.0.asked.set(self.0.asked.get() + 1);
        match self.0.attachments.take() {
            0 => self.0.others.take(),
            freed => freed,
        }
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

/// Attachment rảnh đủ bù phần thiếu ⇒ thả nó, `R` ở lại; chưa đủ ⇒ thả cả `R`, SAU attachment.
#[test]
fn idle_attachments_are_released_before_the_scene_target() {
    let a = acct(1_000, 1_000);
    let fake = Fake::new(300, 300);
    log::start();
    let mut handle = Handle(&fake);
    assert!(Admit::new(&a, &mut handle, 600, 0).admit(Item::Viewport, VIEWPORT));
    let log = log::take();
    assert_eq!((fake.scene.get(), fake.attachments.get()), (300, 0));
    assert_eq!(
        steps(&log),
        [Step::ReleaseIdle, Step::Grant(Item::Viewport)]
    );
    assert_eq!((log.steps[1].1, log.over), (300 + 300 + 364, 0));
    let fake = Fake::new(400, 100);
    log::start();
    let mut handle = Handle(&fake);
    assert!(Admit::new(&a, &mut handle, 600, 0).admit(Item::Viewport, VIEWPORT));
    assert_eq!((fake.scene.get(), fake.attachments.get()), (0, 0));
    assert_eq!(
        steps(&log::take()),
        [Step::ReleaseIdle, Step::Shed, Step::Grant(Item::Viewport)]
    );
}

/// Đủ chỗ, hoặc chỉ thiếu CPU (thả không giúp gì): không hỏi thả attachment.
#[test]
fn idle_attachments_stay_when_releasing_them_cannot_help() {
    for scene in [0, 50] {
        let a = acct(1_000, 100);
        let fake = Fake::new(scene, 300);
        let mut handle = Handle(&fake);
        let mut admit = Admit::new(&a, &mut handle, 300, 0);
        assert!(admit.admit(Item::Glyph, Demand::instance(64)));
        assert!(!admit.admit(Item::Glyph, Demand::instance(128)));
        assert!(!admit.reclaim(Demand::instance(128)));
        assert_eq!((fake.attachments.get(), fake.asked.get()), (300, 0));
        assert_eq!(fake.scene.get(), scene);
    }
}

/// Cắt chữ: `reclaim` thả attachment rảnh và tính lại chỗ TRƯỚC khi người gọi cắt.
#[test]
fn reclaiming_attachments_widens_the_room_before_text_is_cut() {
    let a = acct(1_000, 10_000);
    let fake = Fake::new(0, 600);
    let mut handle = Handle(&fake);
    let mut admit = Admit::absent(&a, &mut handle, 700, 100);
    assert_eq!(admit.room(), (200, 9_900));
    assert!(admit.reclaim(Demand::instance(201)));
    assert_eq!(admit.room(), (800, 9_900));
    assert_eq!(fake.asked.get(), 1, "đủ chỗ thì không hỏi tiếp");
    assert!(!admit.reclaim(Demand::instance(801)));
    assert!(!admit.reclaim(Demand::instance(801)));
    assert_eq!(fake.asked.get(), 2, "hết ô rảnh thì không hỏi lại");
}

/// xorshift64* với seed cố định.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16) % n
    }
}

/// Phiên dài ngẫu nhiên với attachment rảnh và `R`, oracle viết thẳng từ 3.5: một bước chỉ bị bỏ khi không vừa kể cả khi
/// đã thả cả hai; thiếu GPU thì attachment đi trước, rồi ô rảnh khác, rồi `R`; không bước nào vượt trần. Không có attachment
/// rảnh thì số lần gọi `admission` như trước b4 (một lần mỗi bước khi `R` còn, không lần nào khi vắng).
#[test]
fn random_sessions_release_attachments_then_the_scene_target() {
    let (mut released, mut shed, mut kept) = (0_u32, 0_u32, 0_u32);
    for seed in 1..=3_000_u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let max_gpu = 1_000 + rng.below(9_000);
        let max_cpu = 500 + rng.below(9_000);
        let mut a = acct(max_gpu, max_cpu);
        a.reserved_gpu = rng.below(max_gpu / 4);
        a.reserved_cpu = rng.below(max_cpu / 2);
        a.pending_instance = rng.below(300);
        let attachments = rng.below(3).min(1) * rng.below(max_gpu / 3);
        let others = rng.below(3).min(1) * rng.below(max_gpu / 6);
        let mut held = attachments + others + rng.below(max_gpu / 4);
        let used = rng.below(200);
        let fake = Fake::new(rng.below(3).min(1) * rng.below(max_gpu / 3), attachments);
        fake.others.set(others);
        let mut handle = Handle(&fake);
        let mut admit = Admit::new(&a, &mut handle, held, used);
        for step in 0..12 {
            let demand = Demand {
                gpu: rng.below(2) * rng.below(max_gpu / 4),
                instance: 64 * rng.below(9),
            };
            let what = format!("seed {seed} bước {step} {demand:?}");
            let live = a.pending_instance + used + demand.instance;
            let gpu = a.reserved_gpu + live + demand.gpu;
            let (scene, idle) = (fake.scene.get(), fake.attachments.get());
            let other = fake.others.get();
            let release = gpu + held + scene > max_gpu;
            let held_first = held - if release { idle } else { 0 };
            let release_other = gpu + held_first + scene > max_gpu;
            let held_after = held_first - if release_other { other } else { 0 };
            let sheds = gpu + held_after + scene > max_gpu;
            let fits = gpu + held_after <= max_gpu && a.reserved_cpu + live <= max_cpu;
            let before = Work::now();
            log::start();
            assert_eq!(admit.admit(Item::Glyph, demand), fits, "{what}");
            let log = log::take();
            let calls = Work::since(before).admissions;
            assert_eq!(log.over, 0, "{what}");
            assert_eq!(
                fake.attachments.get(),
                if release { 0 } else { idle },
                "{what}"
            );
            assert_eq!(
                fake.others.get(),
                if release_other { 0 } else { other },
                "{what}"
            );
            assert_eq!(fake.scene.get(), if sheds { 0 } else { scene }, "{what}");
            let took = u64::from(release && idle > 0 || release_other && other > 0);
            assert_eq!(calls, u64::from(scene > 0) * (1 + took), "{what}");
            released += u32::from(took == 1);
            shed += u32::from(sheds && scene > 0);
            kept += u32::from(took == 1 && scene > 0 && !sheds);
            held = held_after + if fits { demand.gpu } else { 0 };
        }
    }
    println!("MEASURED admit attachments released={released} shed={shed} scene_kept={kept}");
    assert!(released > 500 && shed > 500 && kept > 100, "bộ ca lệch");
}
