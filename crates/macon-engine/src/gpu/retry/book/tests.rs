//! Test của lịch theo phần tử (bảng R-E, WP-LAYER-POOL 3.4.2): các ca cố định của mô hình `retry_model.py` (A.2), và chuỗi
//! ngẫu nhiên so với một cài đặt thứ hai viết thẳng từ bảng, kiểm I-R1..I-R4, I-R7, I-R8 và phủ mọi dòng.

use std::collections::BTreeSet;
use std::time::Duration;

use super::*;
use crate::time::{Clock, ManualClock};

/// Sáu lần thử của một phần tử thiếu kéo dài (ms).
const HITS: [u64; 6] = [500, 1500, 3500, 7500, 15500, 23500];
/// Chỗ trống mặc định: chi phí 50 vừa, 150 không vừa.
const HEADROOM: u64 = 100;

fn ms(v: u64) -> Duration {
    Duration::from_millis(v)
}

fn short(id: u32, cost_full: u64) -> Shortage {
    Shortage {
        id: LayerOrdinal(id),
        cost_full,
        too_large: false,
    }
}

fn too_large(id: u32, cost_full: u64) -> Shortage {
    Shortage {
        too_large: true,
        ..short(id, cost_full)
    }
}

fn raw(ids: &[LayerOrdinal]) -> Vec<u32> {
    ids.iter().map(|id| id.0).collect()
}

/// Số lần thử theo hạn của từng phần tử trong đợt thiếu hiện tại của nó (I-R3).
#[derive(Default)]
struct PerElement {
    now: BTreeMap<u32, u32>,
    most: BTreeMap<u32, u32>,
}

impl PerElement {
    fn frame(&mut self, timed: &[u32], missing: &[Shortage]) {
        for id in timed {
            let n = self.now.entry(*id).or_default();
            *n += 1;
            assert!(*n <= N_RETRY_MAX, "phần tử {id} thử theo hạn {n} lần");
            let most = self.most.entry(*id).or_default();
            *most = (*most).max(*n);
        }
        self.now
            .retain(|id, _| missing.iter().any(|s| s.id.0 == *id));
    }
}

/// Lịch chạy trên đồng hồ ảo.
struct Sim {
    clock: ManualClock,
    start: Instant,
    book: RetryBook,
    generation: u64,
    headroom: u64,
    /// (thời điểm ms, phần tử trong damage) của mọi khung thử.
    log: Vec<(u64, Vec<u32>)>,
    per: PerElement,
}

impl Sim {
    fn new() -> Self {
        let clock = ManualClock::new();
        Self {
            start: clock.now(),
            clock,
            book: RetryBook::default(),
            generation: 0,
            headroom: HEADROOM,
            log: Vec::new(),
            per: PerElement::default(),
        }
    }

    fn go_to(&self, at: u64) {
        self.clock.advance(self.start + ms(at) - self.clock.now());
    }

    fn to_ms(&self, at: Instant) -> u64 {
        (at - self.start).as_millis() as u64
    }

    fn moment(&self, visible: bool) -> Moment {
        Moment {
            now: self.clock.now(),
            generation: self.generation,
            headroom: self.headroom,
            visible,
        }
    }

    fn wake(&self, visible: bool) -> Option<u64> {
        let at = self.book.wake(self.generation, self.headroom, visible);
        at.map(|at| self.to_ms(at))
    }

    /// Một khung ở thời điểm hiện tại; trả phần tử trong damage.
    fn frame_now(&mut self, visible: bool, missing: Option<&[Shortage]>) -> Vec<u32> {
        let ticket = self.book.plan(self.moment(visible));
        let (damage, timed) = (raw(&ticket.damage()), raw(&ticket.timed));
        let now = self.to_ms(self.clock.now());
        if !damage.is_empty() {
            self.log.push((now, damage.clone()));
        }
        self.book.settle(ticket, missing);
        self.per.frame(&timed, &self.book.missing);
        // I-R4: hạn đánh thức luôn ở sau khung.
        assert!(self.wake(visible).is_none_or(|at| at > now), "ở {now} ms");
        damage
    }

    fn frame(&mut self, at: u64, missing: &[Shortage]) -> Vec<u32> {
        self.go_to(at);
        self.frame_now(true, Some(missing))
    }

    fn times(&self) -> Vec<u64> {
        self.log.iter().map(|l| l.0).collect()
    }

    /// Phần tử được vẽ lại ở khung thử lúc `at`.
    fn damage_at(&self, at: u64) -> Option<&[u32]> {
        self.log.iter().find(|l| l.0 == at).map(|l| &l.1[..])
    }
}

/// Nội dung tĩnh tới 120 s: khung chỉ ở hạn đánh thức, ở các mốc `events` và ở `change` (ngân sách đổi). `at` cho tập thiếu
/// và chỗ trống theo thời gian (ms).
fn still(change: Option<u64>, events: &[u64], at: impl Fn(u64) -> (Vec<Shortage>, u64)) -> Sim {
    let mut sim = Sim::new();
    let (missing, headroom) = at(0);
    sim.headroom = headroom;
    sim.frame(0, &missing);
    let mut now = 0;
    for _ in 0..10_000 {
        // Vòng lặp đọc hạn với chỗ trống lúc đi ngủ; chỗ trống mới có hiệu lực ở khung kế.
        let mark = events.iter().copied().chain(change).filter(|e| *e > now);
        let next = mark.chain(sim.wake(true)).min();
        let Some(next) = next.filter(|n| *n <= 120_000) else {
            return sim;
        };
        assert!(next > now, "hạn đánh thức không tiến ở {now} ms");
        now = next;
        sim.generation += u64::from(change == Some(now));
        let (missing, headroom) = at(now);
        sim.headroom = headroom;
        sim.frame(now, &missing);
    }
    panic!("quá nhiều khung: hạn đánh thức lặp");
}

fn all(count: u32) -> Vec<Shortage> {
    (0..count).map(|id| short(id, 50)).collect()
}

/// I-R5: một phần tử đi đúng lịch của R-L.
#[test]
fn retry_book_one_element_keeps_the_shared_schedule() {
    let sim = still(None, &[], |_| (all(1), HEADROOM));
    assert_eq!(sim.times(), HITS);
}

/// I-R6: B thiếu sau A 1,2 s có lịch riêng và không đặt lại lượt của A.
#[test]
fn retry_book_two_elements_staggered() {
    let mut sim = Sim::new();
    for t in (0..=30_000).step_by(100) {
        sim.frame(t, &all(if t >= 1200 { 2 } else { 1 }));
    }
    let want = [
        (500, 0),
        (1500, 0),
        (2000, 1),
        (3000, 1),
        (3500, 0),
        (5000, 1),
        (7500, 0),
        (9000, 1),
        (15_500, 0),
        (17_000, 1),
        (23_500, 0),
        (25_000, 1),
    ];
    assert_eq!(sim.log, want.map(|(t, id)| (t, vec![id])));
}

/// I-R4: hạn 1.500 của phần tử không được thử ở 1.200 nằm trước `last + T_MIN`, nên hạn đánh thức là 1.700.
#[test]
fn retry_wake_clamped_to_spacing() {
    let sim = still(Some(1200), &[], |_| {
        (vec![short(0, 50), short(1, 150)], HEADROOM)
    });
    assert_eq!(sim.times()[..3], [500, 1200, 1700]);
    assert_eq!(sim.damage_at(1200), Some(&[0][..]));
    assert_eq!(sim.per.most, BTreeMap::from([(0, 6), (1, 6)]));
}

#[test]
fn retry_too_large_not_timed() {
    let sim = still(None, &[], |_| (vec![too_large(0, 50)], HEADROOM));
    assert_eq!(sim.times(), [0; 0]);
    assert_eq!(sim.book.own[&LayerOrdinal(0)].due, None);
}

/// Hết quá lớn sau khi ngân sách đổi: phần tử vào lại lịch theo hạn với đủ lượt.
#[test]
fn retry_too_large_reenters_schedule() {
    let sim = still(Some(10_000), &[], |t| {
        let s = if t < 10_000 {
            too_large(0, 50)
        } else {
            short(0, 50)
        };
        (vec![s], HEADROOM)
    });
    assert_eq!(
        sim.times(),
        [10_000, 10_500, 11_500, 13_500, 17_500, 25_500, 33_500]
    );
    assert_eq!(sim.per.most, BTreeMap::from([(0, 6)]));
}

/// I-R3: nhóm chung đi đúng một lịch, mỗi thành viên đúng sáu lượt.
#[test]
fn retry_overflow_group_counts_attempts() {
    for count in [65, 80] {
        let sim = still(None, &[], |_| (all(count), HEADROOM));
        assert_eq!(sim.times(), HITS, "{count}");
        assert_eq!(sim.book.own.len(), SEEN_MAX);
        assert_eq!(sim.per.most, (0..count).map(|id| (id, 6)).collect());
        let group = sim.book.group.expect("có nhóm");
        assert_eq!((group.failures, group.due), (N_RETRY_MAX, None));
    }
}

/// Phần tử 64 (chi phí 50) và 65 (150) cùng nhóm: ngân sách đổi thì chỉ phần tử vừa chỗ trống được thử.
#[test]
fn retry_overflow_fit_per_member() {
    let missing: Vec<_> = (0..66)
        .map(|id| short(id, if id == 64 { 50 } else { 150 }))
        .collect();
    for headroom in [HEADROOM, 50] {
        let sim = still(Some(1200), &[], |t| {
            (missing.clone(), if t < 1200 { HEADROOM } else { headroom })
        });
        assert_eq!(sim.damage_at(1200), Some(&[64][..]), "{headroom}");
        assert_eq!(sim.times()[..3], [500, 1200, 1700], "{headroom}");
    }
}

/// Phần tử rời nhóm sang lịch riêng giữ số lượt nhóm đã tiêu: sau khi hết lượt, và trong chính khung thử giữa đợt.
#[test]
fn retry_overflow_migration_inherits_attempts() {
    for (count, gone, at, moved) in [
        (65, 1, 24_000, 64..65),
        (80, 8, 24_000, 64..72),
        (80, 16, 3500, 64..80),
    ] {
        let what = format!("{count} phần tử, {gone} hết thiếu ở {at} ms");
        let sim = still(None, &[at], |t| {
            let first = if t >= at { gone } else { 0 };
            ((first..count).map(|id| short(id, 50)).collect(), HEADROOM)
        });
        assert_eq!(sim.times(), HITS, "{what}");
        for id in gone..count {
            assert_eq!(sim.per.most[&id], 6, "{what}: phần tử {id}");
        }
        for id in moved.clone() {
            let slot = sim.book.own[&LayerOrdinal(id)];
            assert_eq!((slot.failures, slot.due), (N_RETRY_MAX, None), "{what}");
        }
        assert_eq!(sim.book.group.is_some(), moved.end < count, "{what}");
    }
}

/// Chỗ trống tăng tới đúng chi phí thì thử; giảm xuống dưới chi phí thì không.
#[test]
fn retry_headroom_boundary() {
    let sim = still(Some(1200), &[], |t| {
        (vec![short(1, 150)], if t >= 1200 { 150 } else { 100 })
    });
    assert_eq!(sim.damage_at(1200), Some(&[1][..]));
    assert_eq!(sim.times()[..3], [500, 1200, 1700]);
    let sim = still(Some(1200), &[], |t| {
        (all(1), if t >= 1200 { 49 } else { 100 })
    });
    assert_eq!(sim.times(), HITS);
}

/// Ngân sách đổi ở 700 (chưa đủ khoảng cách từ lần thử 500): lần thử ở 1.000 xét chỗ trống của lúc đó.
#[test]
fn retry_headroom_changes_while_pending() {
    let run = |headroom: u64, missing: &[Shortage]| {
        still(Some(700), &[900], |t| {
            (missing.to_vec(), if t >= 900 { headroom } else { 100 })
        })
    };
    assert_eq!(run(49, &all(1)).times(), HITS);
    let sim = run(150, &[short(0, 50), short(1, 150)]);
    assert_eq!(sim.damage_at(1000), Some(&[0, 1][..]));
}

/// E1: ngay, trùng, hẹn, không; kỳ vọng là ca tất định của A.2.
#[test]
fn retry_budget_change_requests_at_most_one_frame() {
    let mut sim = Sim::new();
    sim.frame(0, &[too_large(0, 50)]);
    let change = |sim: &mut Sim, at, headroom| {
        sim.go_to(at);
        sim.generation += 1;
        sim.headroom = headroom;
        let moment = sim.moment(true);
        (sim.book.budget_changed(moment), sim.wake(true))
    };
    assert_eq!(change(&mut sim, 100, 100), (FrameRequest::Now, None));
    assert_eq!(change(&mut sim, 110, 100).0, FrameRequest::AlreadyAsked);
    assert_eq!(sim.frame(110, &all(1)), [0]);
    let later = (FrameRequest::AtWake, Some(610));
    assert_eq!(change(&mut sim, 300, 100), later);
    let nothing = (FrameRequest::Nothing, Some(610));
    assert_eq!(change(&mut sim, 400, 49), nothing);
    assert_eq!(sim.frame(610, &all(1)), [0]);
    assert_eq!(change(&mut sim, 1200, 100).0, FrameRequest::Now);
    assert_eq!(sim.frame(1200, &all(1)), [0]);
}

/// Mục trùng danh tính gộp thành một: chi phí nhỏ nhất, quá lớn chỉ khi mọi mục đều quá lớn.
#[test]
fn retry_book_merges_duplicate_identities() {
    let mut sim = Sim::new();
    let over = LayerOrdinal::OVERFLOW.0;
    sim.frame(0, &[too_large(over, 150), short(3, 70), short(over, 50)]);
    assert_eq!(sim.book.missing, [short(3, 70), short(over, 50)]);
}

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u64) as usize]
    }
}

type Rows = BTreeMap<&'static str, u64>;

/// Khoá chung của bảng; lớn hơn mọi danh tính.
const GROUP: u64 = 1 << 32;

/// Cài đặt thứ hai: bảng R-E chép thành mã, một bản đồ khoá chung cho phần tử và nhóm, thời gian ms.
#[derive(Default)]
struct Table {
    /// Khoá ⇒ (n, d, quá lớn).
    keys: BTreeMap<u64, (u32, Option<u64>, bool)>,
    /// Tập thiếu của khung trước ⇒ (chi phí, quá lớn).
    r: BTreeMap<u32, (u64, bool)>,
    last: Option<u64>,
    gs: u64,
    asked: bool,
    rows: Rows,
}

/// Tập thử của một khung: khoá và phần tử theo hạn, phần tử vừa chỗ trống.
#[derive(Default)]
struct Tried {
    due: BTreeSet<u64>,
    timed: BTreeSet<u32>,
    fit: BTreeSet<u32>,
}

impl Table {
    fn hit(&mut self, row: &'static str) {
        *self.rows.entry(row).or_default() += 1;
    }

    fn key(&self, id: u32) -> u64 {
        let own = u64::from(id);
        if self.keys.contains_key(&own) {
            own
        } else {
            GROUP
        }
    }

    fn fit(&self, g: u64, headroom: u64) -> BTreeSet<u32> {
        let fits = |(id, (cost, _)): (&u32, &(u64, bool))| (*cost <= headroom).then_some(*id);
        self.r
            .iter()
            .filter(|_| g != self.gs)
            .filter_map(fits)
            .collect()
    }

    fn floor(&self) -> u64 {
        self.last.map_or(0, |last| last + 500)
    }

    fn plan(&mut self, t: u64, g: u64, headroom: u64, visible: bool) -> Tried {
        self.asked = false;
        if !visible {
            self.hit("E4");
        }
        let due: BTreeSet<u64> = self
            .keys
            .iter()
            .filter(|(_, (_, d, _))| visible && d.is_some_and(|d| d <= t))
            .map(|(k, _)| *k)
            .collect();
        let fit = self.fit(g, headroom);
        if (!due.is_empty() || !fit.is_empty()) && t >= self.floor() {
            self.hit("P1");
            (self.last, self.gs) = (Some(t), g);
            let timed = self.r.keys().copied();
            let timed = timed.filter(|id| due.contains(&self.key(*id))).collect();
            return Tried { due, timed, fit };
        }
        if fit.is_empty() {
            self.hit("P3");
            self.gs = g;
        } else {
            self.hit("P2");
        }
        Tried::default()
    }

    fn settle(
        &mut self,
        t: u64,
        g: u64,
        tried: &Tried,
        result: Option<BTreeMap<u32, (u64, bool)>>,
    ) {
        if result.is_none() {
            self.hit("E2");
        }
        let result = result.unwrap_or_else(|| self.r.clone());
        self.hit("K0");
        // Khoá ⇒ (lịch trước, thử theo hạn, thử vì ngân sách, quá lớn).
        let mut turn = BTreeMap::new();
        let mut count = result.keys().filter(|id| self.key(**id) != GROUP).count();
        for (id, (_, large)) in &result {
            let own = u64::from(*id);
            let (timed, fit) = (tried.timed.contains(id), tried.fit.contains(id));
            if self.keys.contains_key(&own) {
                turn.insert(own, (self.keys.get(&own).copied(), timed, fit, *large));
            } else if count < 64 {
                count += 1;
                let member = self.r.contains_key(id);
                if member {
                    self.hit("K0M");
                }
                let before = member.then(|| self.keys[&GROUP]);
                turn.insert(own, (before, timed, fit, *large));
            } else {
                let fit = tried.fit.iter().any(|id| self.key(*id) == GROUP);
                let before = self.keys.get(&GROUP).copied();
                let timed = tried.due.contains(&GROUP);
                let group = turn.entry(GROUP).or_insert((before, timed, fit, true));
                group.3 &= *large;
            }
        }
        let gone = self.keys.keys().filter(|k| !turn.contains_key(k)).count();
        *self.rows.entry("K1").or_default() += gone as u64;
        let wait = |n: u32| [500, 1000, 2000, 4000, 8000, 8000][n as usize];
        let floor = self.floor();
        let mut keys = BTreeMap::new();
        for (key, (before, timed, fit, large)) in turn {
            let state = match before {
                None if large => {
                    self.hit("K2T");
                    (0, None, true)
                }
                None => {
                    self.hit("K2");
                    (0, Some(floor.max(t + 500)), false)
                }
                Some((mut n, mut d, was_large)) => {
                    if timed {
                        self.hit("K3");
                        n += 1;
                        d = (n < 6).then(|| t + wait(n));
                    } else if let (true, Some(at)) = (fit, d) {
                        self.hit("K4");
                        d = Some(at.max(t + 500));
                    } else {
                        self.hit("K5");
                    }
                    if large && d.is_some() {
                        self.hit("K6");
                        d = None;
                    } else if was_large && !large && n < 6 {
                        self.hit("K6");
                        d = Some(floor.max(t + wait(n)));
                    }
                    (n, d, large)
                }
            };
            keys.insert(key, state);
        }
        (self.keys, self.r) = (keys, result);
        if self.r.is_empty() {
            self.gs = g;
        }
    }

    fn budget_changed(&mut self, t: u64, g: u64, headroom: u64) -> FrameRequest {
        self.hit("E1");
        if self.fit(g, headroom).is_empty() {
            return FrameRequest::Nothing;
        }
        if t < self.floor() {
            return FrameRequest::AtWake;
        }
        if self.asked {
            return FrameRequest::AlreadyAsked;
        }
        self.asked = true;
        FrameRequest::Now
    }

    fn wake(&self, g: u64, headroom: u64, visible: bool) -> Option<u64> {
        let due = self.keys.values().filter(|_| visible).filter_map(|k| k.1);
        let due = due.map(|d| d.max(self.floor()));
        let pending = self.last.filter(|_| !self.fit(g, headroom).is_empty());
        due.chain(pending.map(|last| last + 500)).min()
    }
}

/// Một chuỗi 60 sự kiện của A.2; cộng số lần chạy của từng dòng và từng quyết định E1 vào `rows`.
fn random_chain(seed: u64, rows: &mut Rows) {
    let mut rng = Rng(seed);
    let mut sim = Sim::new();
    let mut table = Table::default();
    let (ids, percent) = rng.pick(&[(4, 30), (8, 30), (80, 30), (80, 90)]);
    let pick_large =
        |rng: &mut Rng| -> Vec<bool> { (0..ids).map(|_| rng.below(10) == 0).collect() };
    let mut large = pick_large(&mut rng);
    let rooms = [49, 50, 51, 100, 149, 150, 151, 200];
    let (mut t, mut last_attempt) = (0, None);
    for step in 0..60 {
        let what = format!("chuỗi {seed}, bước {step}");
        let r = rng.below(100);
        // Khung của bước này: (cửa sổ hiện, do E1 xin).
        let mut frame = None;
        if r < 8 {
            sim.generation += 1;
            large = pick_large(&mut rng);
            sim.headroom = rng.pick(&rooms);
            let moment = sim.moment(true);
            let got = sim.book.budget_changed(moment);
            assert_eq!(
                got,
                table.budget_changed(t, sim.generation, sim.headroom),
                "{what}"
            );
            let (row, asked) = match got {
                FrameRequest::Nothing => ("E1 không", false),
                FrameRequest::Now => ("E1 ngay", true),
                FrameRequest::AlreadyAsked => ("E1 trùng", false),
                FrameRequest::AtWake => ("E1 hẹn", false),
            };
            *rows.entry(row).or_default() += 1;
            if asked && rng.below(10) < 7 {
                frame = Some((rng.below(100) < 95, true));
            }
        } else if r < 10 {
            sim.book.device_lost();
            table.hit("E3");
            table.keys.clear();
            table.r.clear();
            sim.per.now.clear();
        } else {
            if rng.below(20) == 0 {
                sim.headroom = rng.pick(&rooms);
            }
            let wake = table.wake(sim.generation, sim.headroom, true);
            t = match wake.filter(|_| rng.below(10) < 3) {
                Some(at) => (at + rng.below(15)).saturating_sub(7).max(t + 1),
                None => t + rng.pick(&[16, 17, 33, 1, 7, 30_000]),
            };
            sim.go_to(t);
            frame = Some((rng.below(100) < 95, false));
        }
        if let Some((visible, asked)) = frame {
            let result = (rng.below(20) > 0).then(|| {
                (0..ids)
                    .filter(|_| rng.below(100) < percent)
                    .collect::<Vec<u32>>()
                    .into_iter()
                    .map(|id| (id, (rng.pick(&[50, 150]), large[id as usize])))
                    .collect::<BTreeMap<_, _>>()
            });
            let list: Option<Vec<_>> = result.as_ref().map(|set| {
                let shortage = |(id, (cost_full, too_large)): (&u32, &(u64, bool))| Shortage {
                    id: LayerOrdinal(*id),
                    cost_full: *cost_full,
                    too_large: *too_large,
                };
                set.iter().rev().map(shortage).collect()
            });
            let tried = table.plan(t, sim.generation, sim.headroom, visible);
            // I-R8: phần tử quá lớn không bao giờ được thử theo hạn.
            assert!(tried.due.iter().all(|key| !table.keys[key].2), "{what}");
            let want: Vec<u32> = tried.timed.union(&tried.fit).copied().collect();
            let damage = sim.frame_now(visible, list.as_deref());
            assert_eq!(damage, want, "{what}");
            assert!(!asked || !visible || !damage.is_empty(), "{what}");
            if !damage.is_empty() {
                // I-R2.
                assert!(last_attempt.is_none_or(|last| t - last >= 500), "{what}");
                last_attempt = Some(t);
            }
            table.settle(t, sim.generation, &tried, result);
        }
        let book = &sim.book;
        let slot = |s: &Slot| (s.failures, s.due.map(|d| sim.to_ms(d)), s.too_large);
        let own = book.own.iter().map(|(id, s)| (u64::from(id.0), slot(s)));
        let keys: BTreeMap<_, _> = own
            .chain(book.group.iter().map(|s| (GROUP, slot(s))))
            .collect();
        assert_eq!(keys, table.keys, "{what}");
        assert_eq!(book.generation, table.gs, "{what}");
        assert_eq!(book.last.map(|at| sim.to_ms(at)), table.last, "{what}");
        for visible in [true, false] {
            let want = table.wake(sim.generation, sim.headroom, visible);
            assert_eq!(sim.wake(visible), want, "{what}");
        }
        // I-R1.
        assert!(book.own.len() <= SEEN_MAX, "{what}");
        for (n, d, large) in keys.values() {
            assert_eq!(d.is_none(), *n == N_RETRY_MAX || *large, "{what}");
        }
    }
    for (row, n) in table.rows {
        *rows.entry(row).or_default() += n;
    }
}

fn random_chains(count: u64) {
    let workers = 8;
    let rows = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..workers)
            .map(|w| {
                scope.spawn(move || {
                    let mut rows = Rows::new();
                    for seed in (w..count).step_by(workers as usize) {
                        random_chain(seed, &mut rows);
                    }
                    rows
                })
            })
            .collect();
        let mut sum = Rows::new();
        for run in runs {
            for (row, n) in run.join().expect("luồng") {
                *sum.entry(row).or_default() += n;
            }
        }
        sum
    });
    println!("MEASURED dòng R-E, {count} chuỗi: {rows:?}");
    let every = [
        "E1",
        "E1 hẹn",
        "E1 không",
        "E1 ngay",
        "E1 trùng",
        "E2",
        "E3",
        "E4",
        "K0",
        "K0M",
        "K1",
        "K2",
        "K2T",
        "K3",
        "K4",
        "K5",
        "K6",
        "P1",
        "P2",
        "P3",
    ];
    assert!(rows.keys().eq(&every), "{rows:?}");
}

#[test]
fn retry_book_random_matches_second_implementation() {
    random_chains(5_000);
}

/// Đủ 100.000 chuỗi như kế hoạch; chạy tay vì lâu ở bản không tối ưu.
#[test]
#[ignore = "lâu: 100.000 chuỗi"]
fn retry_book_random_full() {
    random_chains(100_000);
}
