//! Test X18 (ADR 0019 mục 8) chạy được trên mô hình, không cần bộ vẽ: (1)–(4), phần thứ tự tới của (6) gồm T1–T9, và mô
//! hình ngẫu nhiên (8). Phần cần khung thật để lại cho bước nối: (5) không thu hồi target đang pin, (7) offscreen, và vế
//! "từ chối của sổ, `held_over_budget`" của (4) (người gọi không báo chúng cho máy). Kit đột biến (9):
//! `changes/WP-LAYER-b10/mut.py`.

use super::*;

/// Byte `Full` của một lớp trong cảnh của X18; lớp hạ một bậc tốn `F / 4`.
const F: u64 = 4 << 20;

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// `⌊α · bytes⌋` theo hằng của mã (X18: kỳ vọng tính theo hằng, không viết cứng byte).
fn scaled(bytes: u64) -> u64 {
    bytes * LOWERING_PERMILLE / 1000
}

/// Máy cùng đồng hồ giả.
struct Rig {
    machine: EffectBudget,
    now: Instant,
}

impl Rig {
    fn new() -> Self {
        Self {
            machine: EffectBudget::default(),
            now: Instant::now(),
        }
    }
    fn advance(&mut self, by: Duration) {
        self.now += by;
    }
    fn plan(&mut self, deficient: bool) -> BudgetLabel {
        self.machine.plan(self.now, deficient)
    }
    fn settle(&mut self, label: BudgetLabel, result: FrameResult) {
        self.machine.settle(label, result, self.now);
    }
    fn clean(&mut self, label: BudgetLabel, used: u64) {
        self.settle(label, FrameResult::Clean { used });
    }
    fn oom(&mut self, label: BudgetLabel, used: u64) {
        self.settle(label, FrameResult::Oom { used });
    }
    /// Lập khung không thiếu gì rồi báo ngay kết quả.
    fn frame(&mut self, result: FrameResult) -> BudgetLabel {
        let label = self.plan(false);
        self.settle(label, result);
        label
    }
    fn counts(&self) -> [u64; 4] {
        let c = self.machine.counters();
        [c.lowerings, c.restores, c.probe_failures, c.floor_hits]
    }
}

/// Bộ lập kế hoạch giả của cảnh X18: `layers` lớp, lần lượt lấy `Full`, bậc hạ hay lùi theo chỗ còn trong ngân sách của
/// nhãn. Trả `(U_k, có phần tử thiếu)`.
fn fit(label: &BudgetLabel, layers: u32) -> (u64, bool) {
    let limit = label.budget().unwrap_or(u64::MAX);
    let mut used = 0;
    let mut deficient = false;
    for _ in 0..layers {
        match [F, F / 4].into_iter().find(|cost| used + cost <= limit) {
            Some(cost) => {
                used += cost;
                deficient |= cost < F;
            }
            None => deficient = true,
        }
    }
    (used, deficient)
}

/// X18 (1): OOM một lần ⇒ hạ một bậc về `max(P_sạch, ⌊α · U⌋)`; khung sau bị giới hạn; thử nâng không sớm hơn 0,5 s;
/// sạch ⇒ Bình thường.
#[test]
fn one_oom_lowers_then_one_clean_probe_restores() {
    let mut rig = Rig::new();
    let first = rig.plan(false);
    assert_eq!((first.budget(), first.is_probe()), (None, false));
    rig.clean(first, fit(&first, 1).0);
    let second = rig.plan(false);
    let (used, _) = fit(&second, 2);
    assert_eq!(used, 2 * F);
    let generation = rig.machine.generation();
    rig.oom(second, used);
    assert_eq!(rig.counts(), [1, 0, 0, 0]);
    let lowered = F.max(scaled(2 * F));
    assert_ne!(rig.machine.generation(), generation, "g_B đổi khi hạ");

    rig.advance(ms(499));
    let third = rig.plan(true);
    assert_eq!((third.budget(), third.is_probe()), (Some(lowered), false));
    let (used, deficient) = fit(&third, 2);
    assert!(used <= lowered && deficient, "lớp 2 bị hạ");
    rig.clean(third, used);

    rig.advance(ms(1));
    assert!(!rig.plan(false).is_probe(), "không thiếu gì thì không thử");
    let probe = rig.plan(true);
    assert_eq!((probe.budget(), probe.is_probe()), (None, true));
    assert_eq!(fit(&probe, 2), (2 * F, false), "khung thử đủ `Full`");
    rig.clean(probe, 2 * F);
    assert_eq!(rig.counts(), [1, 1, 0, 0]);
    let after = rig.plan(false);
    assert_eq!((after.budget(), after.is_probe()), (None, false));
    assert_eq!(rig.machine.next_retry_at(), None);
}

/// X18 (2): OOM kéo dài. Hạ tới sàn `P_sạch` rồi đứng yên; sáu lần thử ở đúng lịch 0,5; 1; 2; 4; 8; 8 s rồi thôi; đổi
/// ngân sách ứng dụng cho thử lại, cách lần trước ít nhất 0,5 s.
#[test]
fn persistent_oom_stops_at_the_floor_and_after_six_probes() {
    let mut rig = Rig::new();
    let label = rig.frame(FrameResult::Clean { used: F });
    assert_eq!(label.budget(), None);
    let mut budget = u64::MAX;
    for (step, counts) in [[1, 0, 0, 0], [2, 0, 0, 0], [2, 0, 0, 1]]
        .into_iter()
        .enumerate()
    {
        let label = rig.plan(true);
        assert!(!label.is_probe());
        let (used, _) = fit(&label, 2);
        budget = budget.min(F.max(scaled(budget.min(used))));
        rig.oom(label, used);
        assert_eq!(rig.counts(), counts, "khung {}", step + 1);
        assert_eq!(rig.plan(false).budget(), Some(budget));
    }
    assert_eq!(budget, F, "sàn là nhu cầu của khung sạch");

    // Cửa sổ đứng yên: chỉ sinh khung ở hạn.
    let start = rig.now;
    let mut at = Vec::new();
    while let Some(next) = rig.machine.next_retry_at() {
        assert!(next > rig.now, "không thử lại trong cùng thời điểm");
        rig.now = next;
        let label = rig.plan(true);
        assert!(label.is_probe());
        rig.oom(label, fit(&label, 2).0);
        at.push((rig.now - start).as_millis());
        assert!(at.len() <= 20, "vòng OOM");
    }
    assert_eq!(at, [500, 1_500, 3_500, 7_500, 15_500, 23_500]);
    assert_eq!(rig.counts(), [2, 0, 6, 1]);
    assert_eq!(rig.plan(false).budget(), Some(F));
    rig.advance(Duration::from_secs(60));
    assert!(!rig.plan(true).is_probe(), "hết lượt theo hạn");

    // `set_budget`: thử ngay vì lần trước đã xa; đổi lần nữa thì chờ đủ 0,5 s.
    rig.machine.outside_budget_changed();
    let label = rig.plan(true);
    assert!(label.is_probe());
    rig.oom(label, F);
    assert_eq!(rig.machine.next_retry_at(), None);
    rig.advance(ms(200));
    rig.machine.outside_budget_changed();
    assert_eq!(rig.machine.next_retry_at(), Some(rig.now + ms(300)));
    assert!(!rig.plan(true).is_probe());
    rig.advance(ms(300));
    assert!(rig.plan(true).is_probe());
}

/// X18 (3): hạ ba bậc không sàn, rồi mỗi khung thử sạch lên đúng một bậc theo `S`, cách nhau ít nhất 0,5 s.
#[test]
fn restores_one_step_per_probe() {
    let mut rig = Rig::new();
    rig.frame(FrameResult::Clean { used: 0 });
    let mut budgets = vec![None];
    for _ in 0..3 {
        let label = rig.plan(true);
        let (used, _) = fit(&label, 2);
        let limit = label.budget().unwrap_or(u64::MAX);
        rig.oom(label, used);
        budgets.push(Some(scaled(used.min(limit))));
        assert_eq!(rig.plan(false).budget(), budgets[budgets.len() - 1]);
    }
    assert_eq!(rig.counts(), [3, 0, 0, 0]);
    budgets.pop();
    while let Some(expected) = budgets.pop() {
        assert!(!rig.plan(true).is_probe());
        rig.advance(ms(499));
        assert!(!rig.plan(true).is_probe(), "sớm hơn 0,5 s");
        rig.advance(ms(1));
        let label = rig.plan(true);
        assert_eq!((label.budget(), label.is_probe()), (expected, true));
        rig.clean(label, fit(&label, 2).0);
        assert_eq!(rig.plan(false).budget(), expected);
    }
    assert_eq!(rig.counts(), [3, 3, 0, 0]);
}

/// Sau một lần thử thất bại, một lần thành công đặt lại lịch về `T_RETRY(1)`.
#[test]
fn success_resets_the_schedule() {
    let mut rig = Rig::new();
    for used in [800, 600] {
        rig.frame(FrameResult::Oom { used });
    }
    rig.advance(ms(500));
    let label = rig.plan(true);
    rig.oom(label, 600);
    assert_eq!(rig.machine.next_retry_at(), Some(rig.now + ms(1000)));
    rig.advance(ms(1000));
    let label = rig.plan(true);
    rig.clean(label, 600);
    assert_eq!(rig.machine.next_retry_at(), Some(rig.now + ms(500)));
}

/// X18 (4): validation, OOM của khung không có target hiệu ứng, và mất device không hạ; validation ở khung thử đóng lần
/// thử mà không đổi `B_eff` hay lịch; mất device trả về Bình thường và bỏ sàn.
#[test]
fn other_failures_do_not_lower() {
    let mut rig = Rig::new();
    rig.frame(FrameResult::Validation);
    rig.frame(FrameResult::Oom { used: 0 });
    rig.machine.device_lost();
    assert_eq!(rig.counts(), [0; 4]);
    assert_eq!(rig.plan(false).budget(), None);

    rig.frame(FrameResult::Clean { used: 700 });
    rig.frame(FrameResult::Oom { used: 800 });
    assert_eq!(rig.plan(false).budget(), Some(700));
    rig.advance(ms(500));
    let label = rig.plan(true);
    assert!(label.is_probe());
    rig.settle(label, FrameResult::Validation);
    assert_eq!(rig.counts(), [1, 0, 0, 0]);
    assert_eq!(rig.machine.failures, 0);
    let label = rig.plan(true);
    assert_eq!((label.budget(), label.is_probe()), (Some(700), false));
    rig.advance(ms(500));
    assert!(
        rig.plan(true).is_probe(),
        "khoảng tối thiểu từ lần thử trước"
    );

    rig.machine.device_lost();
    let label = rig.plan(true);
    assert_eq!((label.budget(), label.is_probe()), (None, false));
    assert_eq!(rig.machine.next_retry_at(), None);
    rig.oom(label, 800);
    assert_eq!(rig.plan(false).budget(), Some(scaled(800)), "không còn sàn");
    assert_eq!(rig.counts(), [2, 0, 0, 0]);
}

/// X18 (4), sửa 8: kết quả của khung lập trên device cũ tới sau khi mất device bị bỏ hoàn toàn, kể cả của khung thử.
#[test]
fn results_of_the_old_device_are_ignored() {
    for result in [
        FrameResult::Clean { used: 900 },
        FrameResult::Oom { used: 900 },
        FrameResult::Validation,
    ] {
        let mut rig = Rig::new();
        rig.frame(FrameResult::Oom { used: 1000 });
        let plain = rig.plan(false);
        rig.advance(ms(500));
        let probe = rig.plan(true);
        assert!(probe.is_probe());
        rig.machine.device_lost();
        let before = rig.counts();
        rig.settle(plain, result);
        rig.settle(probe, result);
        assert_eq!(rig.counts(), before, "{result:?}");
        assert_eq!(rig.machine.clean, 0, "{result:?}");
        rig.frame(FrameResult::Oom { used: 800 });
        assert_eq!(rig.plan(false).budget(), Some(scaled(800)), "{result:?}");
    }
}

/// X18 (4), đối chứng cùng device: khung lập trước một lần hạ mà sạch sau đó vẫn cập nhật `P_sạch`, theo thứ tự lập kế
/// hoạch chứ không theo thứ tự tới.
#[test]
fn clean_need_follows_planning_order() {
    let mut rig = Rig::new();
    let [a, b, c] = [(); 3].map(|()| rig.plan(false));
    rig.oom(a, 1000);
    rig.clean(c, 300);
    assert_eq!(rig.machine.clean, 300, "lập trước lần hạ, cùng device");
    rig.clean(b, 700);
    assert_eq!(rig.machine.clean, 300, "`b` lập trước `c`");
}

/// X18 (6), phần máy: kết quả trễ một hay hai khung. Hạ áp từ khung lập đầu tiên sau khi kết quả tới; OOM của các khung
/// đã lập trước lần hạ không hạ thêm.
#[test]
fn late_results_lower_once() {
    for delay in 1..=2 {
        let mut rig = Rig::new();
        let labels: Vec<BudgetLabel> = (0..=delay).map(|_| rig.plan(false)).collect();
        assert!(labels.iter().all(|label| label.budget().is_none()));
        rig.oom(labels[0], 800);
        assert_eq!(rig.plan(false).budget(), Some(scaled(800)));
        for label in &labels[1..] {
            rig.oom(*label, 800);
        }
        assert_eq!(rig.counts(), [1, 0, 0, 0], "trễ {delay}");
        assert_eq!(rig.plan(false).budget(), Some(scaled(800)));
    }
}

// ------------------------------------------------------------------------------------ T1–T9 (ADR 0019 8.2)

/// Khung của bảng T1–T9.
#[derive(Clone, Copy)]
enum Who {
    /// Lập trước lần thử, dùng `B_eff`.
    A,
    /// Khung thử.
    K,
    /// Lập khi lần thử chưa chốt.
    K1,
}

/// Trạng thái mong đợi sau cả chuỗi: `B_eff`, `S`, `n`, `h_B`, `P_sạch`, và bộ đếm (hạ, nâng, thử thất bại, chạm sàn).
type Expected = (Option<u64>, &'static [Option<u64>], u32, u64, u64, [u64; 4]);

/// Chuỗi chung: khung sạch `U` = 100, OOM `U` = 800 (⇒ `B_eff` = 600, `S` = [∞], `h_B` = 1), rồi `a` (`U` = 500), khung
/// thử `k` (`U` = 700) và `k + 1` (`U` = 800). `true` là sạch, `false` là OOM. Số viết theo `α` = 0,75.
fn arrival_case(name: &str, order: &[(Who, bool)], expected: Expected) {
    assert_eq!(LOWERING_PERMILLE, 750, "bảng số của T1–T9 viết cho 0,75");
    let mut rig = Rig::new();
    rig.frame(FrameResult::Clean { used: 100 });
    rig.frame(FrameResult::Oom { used: 800 });
    let a = rig.plan(false);
    rig.advance(ms(500));
    let k = rig.plan(true);
    let k1 = rig.plan(true);
    assert_eq!((a.budget(), a.is_probe()), (Some(600), false));
    assert_eq!((k.budget(), k.is_probe()), (None, true));
    assert_eq!(
        (k1.budget(), k1.probe),
        (None, k.probe),
        "mọi khung lập khi lần thử chưa chốt cùng nhãn"
    );
    for (who, clean) in order {
        let (label, used) = match who {
            Who::A => (a, 500),
            Who::K => (k, 700),
            Who::K1 => (k1, 800),
        };
        if *clean {
            rig.clean(label, used);
        } else {
            rig.oom(label, used);
        }
    }
    let m = &rig.machine;
    assert_eq!(m.open, None, "{name}: lần thử đã chốt");
    assert_eq!(
        (
            m.budget,
            m.stack.as_slice(),
            m.failures,
            m.lowering,
            m.clean,
            rig.counts()
        ),
        expected,
        "{name}"
    );
}

const FULL: &[Option<u64>] = &[None];
const TWICE: &[Option<u64>] = &[None, Some(600)];

#[test]
fn t1_probe_clean_then_its_twin_oom() {
    let order = [(Who::K, true), (Who::K1, false)];
    arrival_case("T1", &order, (Some(700), FULL, 0, 2, 700, [2, 1, 0, 0]));
}

#[test]
fn t2_twin_oom_then_probe_clean() {
    let order = [(Who::K1, false), (Who::K, true)];
    arrival_case("T2", &order, (Some(600), FULL, 1, 1, 700, [1, 0, 1, 0]));
}

#[test]
fn t3_probe_oom_then_twin_clean() {
    let order = [(Who::K, false), (Who::K1, true)];
    arrival_case("T3", &order, (Some(600), FULL, 1, 1, 800, [1, 0, 1, 0]));
}

#[test]
fn t4_twin_clean_then_probe_oom() {
    let order = [(Who::K1, true), (Who::K, false)];
    arrival_case("T4", &order, (Some(800), FULL, 0, 2, 800, [2, 1, 0, 0]));
}

#[test]
fn t5_both_probe_frames_oom() {
    let order = [(Who::K, false), (Who::K1, false)];
    arrival_case("T5", &order, (Some(600), FULL, 1, 1, 100, [1, 0, 1, 0]));
}

#[test]
fn t6_older_oom_cancels_the_probe() {
    let order = [(Who::A, false), (Who::K, true), (Who::K1, false)];
    arrival_case("T6", &order, (Some(375), TWICE, 0, 2, 700, [2, 0, 0, 0]));
    let order = [(Who::A, false), (Who::K, false), (Who::K1, true)];
    arrival_case("T6b", &order, (Some(375), TWICE, 0, 2, 800, [2, 0, 0, 0]));
}

#[test]
fn t7_probe_clean_then_older_oom() {
    let order = [(Who::K, true), (Who::A, false)];
    arrival_case("T7", &order, (Some(700), FULL, 0, 2, 700, [2, 1, 0, 0]));
}

#[test]
fn t8_probe_oom_then_older_oom() {
    let order = [(Who::K, false), (Who::A, false)];
    arrival_case("T8", &order, (Some(375), TWICE, 0, 2, 100, [2, 0, 1, 0]));
}

#[test]
fn t9_older_oom_then_probe_oom() {
    let order = [(Who::A, false), (Who::K, false)];
    arrival_case("T9", &order, (Some(375), TWICE, 0, 2, 100, [2, 0, 0, 0]));
}

// ------------------------------------------------------------------------------- mô hình tham chiếu (X18 (8))

/// xorshift64* (seed cố định; không thêm dependency).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

/// `∞` của mô hình (số nguyên rộng hơn mọi byte).
const INF: u128 = u128::MAX;

/// Khung của mô hình: nhãn `(h, p, B, e)` cùng thứ tự lập.
#[derive(Clone, Copy)]
struct MFrame {
    order: usize,
    h: u64,
    p: Option<usize>,
    b: u128,
    e: u64,
}

/// Dòng của bảng trạng thái và quy tắc nhãn, để đếm độ phủ.
#[derive(Clone, Copy)]
enum Row {
    LowerNormal,
    LowerAgain,
    LowerCancels,
    Floor,
    FloorCancels,
    ProbeTimed,
    ProbeOutside,
    RestoreNormal,
    RestoreStep,
    ProbeFailed,
    ProbeInvalid,
    LateProbeClean,
    StaleOom,
    EmptyOom,
    OldDevice,
    DeviceLost,
    Stopped,
}
const ROWS: usize = Row::Stopped as usize + 1;

/// Cài đặt thứ hai của 8.2, viết theo bảng: thời gian là ms nguyên, `∞` là một số, `P_sạch` tính lại từ nhật ký mọi kết quả
/// sạch, "lần thử chưa chốt" đọc từ nhật ký chốt của từng lần thử.
#[derive(Default)]
struct Model {
    /// `B_eff` là đỉnh của `steps`; `S` là phần còn lại. Rỗng: Bình thường.
    steps: Vec<u128>,
    g: u64,
    h: u64,
    e: u64,
    n: u32,
    /// `settled[p]`: lần thử `p` đã chốt hay huỷ.
    settled: Vec<bool>,
    /// `(e, thứ tự lập, U)` của mọi kết quả sạch.
    cleans: Vec<(u64, usize, u64)>,
    planned: usize,
    changed: u64,
    tried: u64,
    outside: bool,
    counts: [u64; 4],
    rows: [u32; ROWS],
}

impl Model {
    fn hit(&mut self, row: Row) {
        self.rows[row as usize] += 1;
    }
    fn budget(&self) -> u128 {
        self.steps.last().copied().unwrap_or(INF)
    }
    /// `S`, từ đáy lên.
    fn stack(&self) -> Vec<u128> {
        match self.steps.split_last() {
            None => Vec::new(),
            Some((_, below)) => std::iter::once(INF).chain(below.iter().copied()).collect(),
        }
    }
    fn open(&self) -> Option<usize> {
        self.settled.iter().position(|done| !done)
    }
    fn floor(&self) -> u64 {
        self.cleans
            .iter()
            .filter(|clean| clean.0 == self.e)
            .max_by_key(|clean| clean.1)
            .map_or(0, |clean| clean.2)
    }
    /// Hạn thử kế, ms.
    fn deadline(&self) -> Option<u64> {
        if self.steps.is_empty() || self.open().is_some() {
            return None;
        }
        let spaced = self.changed.max(self.tried) + 500;
        let wait = [500, 1_000, 2_000, 4_000, 8_000, 8_000];
        let timed = wait
            .get(self.n as usize)
            .map(|wait| spaced.max(self.changed + wait));
        if self.outside { Some(spaced) } else { timed }
    }
    fn plan(&mut self, now: u64, deficient: bool) -> MFrame {
        if deficient && self.deadline().is_some_and(|at| at <= now) {
            self.hit(if self.outside {
                Row::ProbeOutside
            } else {
                Row::ProbeTimed
            });
            self.settled.push(false);
            self.tried = now;
            self.outside = false;
        }
        let p = self.open();
        let b = match p {
            Some(_) => self.stack().last().copied().unwrap_or(INF),
            None => self.budget(),
        };
        self.planned += 1;
        MFrame {
            order: self.planned,
            h: self.h,
            p,
            b,
            e: self.e,
        }
    }
    fn settle(&mut self, f: MFrame, result: FrameResult, now: u64) {
        if f.e < self.e {
            return self.hit(Row::OldDevice);
        }
        let mine = f.p.filter(|&p| !self.settled[p]);
        if let FrameResult::Clean { used } = result {
            self.cleans.push((f.e, f.order, used));
        }
        match (result, mine) {
            (FrameResult::Clean { .. }, Some(p)) => {
                self.settled[p] = true;
                self.steps.pop();
                self.g += 1;
                self.n = 0;
                self.changed = now;
                self.counts[1] += 1;
                self.hit(if self.steps.is_empty() {
                    Row::RestoreNormal
                } else {
                    Row::RestoreStep
                });
            }
            (FrameResult::Clean { .. }, None) => {
                if f.p.is_some() {
                    self.hit(Row::LateProbeClean);
                }
            }
            (FrameResult::Oom { .. }, Some(p)) => {
                self.settled[p] = true;
                self.n += 1;
                self.changed = now;
                self.counts[2] += 1;
                self.hit(if self.n >= N_RETRY_MAX {
                    Row::Stopped
                } else {
                    Row::ProbeFailed
                });
            }
            (FrameResult::Oom { used: 0 }, None) => self.hit(Row::EmptyOom),
            (FrameResult::Oom { used }, None) => {
                let now_b = self.budget();
                if f.h != self.h || f.b > now_b {
                    return self.hit(Row::StaleOom);
                }
                let cancelled = self.open();
                if let Some(p) = cancelled {
                    self.settled[p] = true;
                }
                let base = now_b.min(u128::from(used));
                let share = base * u128::from(LOWERING_PERMILLE) / 1000;
                let next = share.max(u128::from(self.floor()));
                if next >= now_b {
                    self.counts[3] += 1;
                    self.hit(if cancelled.is_some() {
                        Row::FloorCancels
                    } else {
                        Row::Floor
                    });
                    return;
                }
                self.hit(match (cancelled, self.steps.is_empty()) {
                    (Some(_), _) => Row::LowerCancels,
                    (None, true) => Row::LowerNormal,
                    (None, false) => Row::LowerAgain,
                });
                self.steps.push(next);
                self.g += 1;
                self.h += 1;
                self.n = 0;
                self.changed = now;
                self.counts[0] += 1;
            }
            (FrameResult::Validation, Some(p)) => {
                self.settled[p] = true;
                self.hit(Row::ProbeInvalid);
            }
            (FrameResult::Validation, None) => {}
        }
    }
    fn device_lost(&mut self) {
        self.hit(Row::DeviceLost);
        self.g += u64::from(!self.steps.is_empty());
        self.steps.clear();
        self.settled.fill(true);
        self.n = 0;
        self.h += 1;
        self.e += 1;
        self.outside = false;
    }
}

/// So mọi trường của máy với mô hình.
fn assert_same(machine: &EffectBudget, model: &Model, base: Instant, what: &dyn Fn() -> String) {
    let wide = |b: Option<u64>| b.map_or(INF, u128::from);
    assert_eq!(wide(machine.budget), model.budget(), "B_eff: {}", what());
    let stack: Vec<u128> = machine.stack.iter().map(|b| wide(*b)).collect();
    assert_eq!(stack, model.stack(), "S: {}", what());
    assert_eq!(
        (
            machine.generation(),
            machine.lowering,
            machine.device,
            machine.failures,
            machine.clean,
            machine.probes,
            machine.open.is_some(),
        ),
        (
            model.g,
            model.h,
            model.e,
            model.n,
            model.floor(),
            model.settled.len() as u64,
            model.open().is_some(),
        ),
        "g_B, h_B, e_D, n, P_sạch, p, đang thử: {}",
        what()
    );
    let c = machine.counters();
    assert_eq!(
        [c.lowerings, c.restores, c.probe_failures, c.floor_hits],
        model.counts,
        "bộ đếm: {}",
        what()
    );
    assert_eq!(
        machine.next_retry_at(),
        model.deadline().map(|at| base + ms(at)),
        "hạn thử: {}",
        what()
    );
}

/// X18 (8): chuỗi ngẫu nhiên khung/kết quả/mất device/`set_budget`/thời gian; máy bằng mô hình sau mọi sự kiện. Một phần ba
/// chuỗi là native (kết quả tới trước khung kế); còn lại là web: tới ba khung đang bay, kết quả tới theo thứ tự bất kỳ, kể cả
/// sau khi mất device. Mỗi chuỗi có tỉ lệ OOM riêng để đi tới cả sàn lẫn lúc hết lượt.
#[test]
fn random_sequences_match_the_reference_model() {
    let mut rng = Rng(0x0EFF_B0D6);
    let mut rows = [0u32; ROWS];
    let mut deepest = 0;
    for case in 0..6_000 {
        let base = Instant::now();
        let (mut machine, mut model) = (EffectBudget::default(), Model::default());
        let web = !rng.chance(33);
        let oom = [10, 40, 70, 95][rng.below(4) as usize];
        let mut flying: Vec<(BudgetLabel, MFrame, u64)> = Vec::new();
        let mut now = 0u64;
        for step in 0..80 {
            let event = rng.below(100);
            let lose = event < 2;
            let outside = (2..6).contains(&event);
            let settle = !flying.is_empty() && (!web || flying.len() == 3 || rng.chance(45));
            if lose {
                machine.device_lost();
                model.device_lost();
            } else if outside {
                machine.outside_budget_changed();
                model.outside = !model.steps.is_empty();
            } else if settle {
                let i = rng.below(flying.len() as u64) as usize;
                let (label, frame, used) = flying.swap_remove(i);
                let result = if rng.chance(oom) {
                    FrameResult::Oom { used }
                } else if rng.chance(12) {
                    FrameResult::Validation
                } else {
                    FrameResult::Clean { used }
                };
                machine.settle(label, result, base + ms(now));
                model.settle(frame, result, now);
            } else {
                now += match rng.below(8) {
                    0..=3 => rng.below(40),
                    // Quanh hạn thử, hai phía.
                    4..=6 => model
                        .deadline()
                        .map_or(16, |at| (at + rng.below(3)).saturating_sub(now + 1)),
                    _ => rng.below(9_000),
                };
                let deficient = rng.chance(85);
                let label = machine.plan(base + ms(now), deficient);
                let frame = model.plan(now, deficient);
                assert_eq!(
                    (label.budget().map_or(INF, u128::from), label.is_probe()),
                    (frame.b, frame.p.is_some()),
                    "nhãn: ca {case}, bước {step}"
                );
                let limit = label.budget().unwrap_or(10_000).min(10_000);
                let used = if rng.chance(8) {
                    0
                } else {
                    limit - rng.below(limit / 3 + 1)
                };
                flying.push((label, frame, used));
            }
            assert_same(&machine, &model, base, &|| {
                format!("ca {case}, bước {step}, sự kiện {event}")
            });
            deepest = deepest.max(machine.stack.len());
        }
        for (total, hit) in rows.iter_mut().zip(model.rows) {
            *total += hit;
        }
    }
    println!("MODEL effect budget rows={rows:?} deepest={deepest}");
    assert!(
        rows.iter().all(|&hit| hit >= 50),
        "dòng ít được đi qua: {rows:?}"
    );
}
