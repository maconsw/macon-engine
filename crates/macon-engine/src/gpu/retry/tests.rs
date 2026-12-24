//! Test của lịch R-L (WP-LAYER 3.12, I-L10): các ca cố định của kế hoạch (thời điểm lấy từ A.8), và chuỗi ngẫu nhiên so với
//! một cài đặt thứ hai viết theo văn xuôi, kiểm bất biến 1–6 sau mọi sự kiện.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::time::{Clock, ManualClock};

const A: LayerOrdinal = LayerOrdinal(0);
const B: LayerOrdinal = LayerOrdinal(1);
/// Sáu lần thử của một lỗi kéo dài khi khung rơi đúng hạn (ms).
const HITS: [u64; 6] = [500, 1500, 3500, 7500, 15500, 23500];
const NS: Duration = Duration::from_nanos(1);

fn ms(v: u64) -> Duration {
    Duration::from_millis(v)
}

/// Lịch chạy trên đồng hồ ảo.
struct Sim {
    clock: ManualClock,
    start: Instant,
    schedule: RetrySchedule,
    generation: u64,
    /// (thời điểm ms, loại) của mọi khung.
    frames: Vec<(u64, FrameKind)>,
}

impl Sim {
    fn new() -> Self {
        let clock = ManualClock::new();
        Self {
            start: clock.now(),
            clock,
            schedule: RetrySchedule::default(),
            generation: 0,
            frames: Vec::new(),
        }
    }

    fn elapsed(&self) -> Duration {
        self.clock.now() - self.start
    }

    fn go_to(&self, at: Duration) {
        self.clock.advance(at - self.elapsed());
    }

    /// Một khung ở thời điểm hiện tại.
    fn frame_now(&mut self, deficient: Option<&[LayerOrdinal]>) -> FrameKind {
        let ticket = self.schedule.plan(self.clock.now(), self.generation);
        let kind = ticket.kind;
        self.frames.push((self.elapsed().as_millis() as u64, kind));
        self.schedule.settle(ticket, deficient);
        kind
    }

    fn frame(&mut self, at: u64, deficient: &[LayerOrdinal]) -> FrameKind {
        self.go_to(ms(at));
        self.frame_now(Some(deficient))
    }

    /// Khung mỗi `step` ms trong `from..=to`, A luôn thiếu.
    fn steady(&mut self, from: u64, to: u64, step: usize) {
        for at in (from..=to).step_by(step) {
            self.frame(at, &[A]);
        }
    }

    fn due(&self) -> Option<Duration> {
        self.schedule.due.map(|d| d - self.start)
    }

    fn wake(&self) -> Option<Duration> {
        self.schedule.wake(self.generation).map(|d| d - self.start)
    }

    fn attempts(&self) -> Vec<(u64, FrameKind)> {
        let retry = |k| matches!(k, FrameKind::Deadline | FrameKind::Generation);
        self.frames.iter().copied().filter(|f| retry(f.1)).collect()
    }

    fn attempt_times(&self) -> Vec<u64> {
        self.attempts().iter().map(|f| f.0).collect()
    }
}

/// I-L10: đồng hồ nhảy qua từng hạn; 1 ns trước hạn chưa thử, đúng hạn thì thử một lần, dừng sau lần 6.
#[test]
fn retry_schedule_steps_through_deadlines() {
    let mut sim = Sim::new();
    sim.frame(0, &[A]);
    let mut last = Duration::ZERO;
    for (k, gap) in [500, 1000, 2000, 4000, 8000, 8000].into_iter().enumerate() {
        let due = sim.due().expect("còn hạn");
        assert_eq!(due - last, ms(gap), "lần {k}");
        sim.go_to(due - NS);
        assert_eq!(sim.wake(), Some(due), "lần {k}");
        assert!(sim.clock.now() < sim.schedule.due.expect("còn hạn"));
        sim.go_to(due);
        assert_eq!(sim.frame_now(Some(&[A])), FrameKind::Deadline, "lần {k}");
        assert_eq!(sim.schedule.failures, k as u32 + 1);
        last = due;
    }
    assert_eq!((sim.due(), sim.wake()), (None, None));
    sim.steady(23_510, 59_990, 10);
    assert_eq!(sim.attempt_times(), HITS);
    sim.generation += 1;
    assert_eq!(sim.frame(60_000, &[A]), FrameKind::Generation);
    assert_eq!((sim.schedule.failures, sim.due()), (N_RETRY_MAX, None));
    sim.steady(60_010, 120_000, 10);
    assert_eq!(sim.attempts().len(), 7);
}

/// I-L10: khung đều mỗi 10 ms.
#[test]
fn retry_schedule_fixed_steps() {
    let mut sim = Sim::new();
    sim.steady(0, 60_000, 10);
    assert_eq!(sim.attempt_times(), HITS);
}

/// I-L10: bước 17 ms không bao giờ rơi đúng hạn; hạn kế tính từ lần thử thật.
#[test]
fn retry_schedule_odd_steps() {
    let mut sim = Sim::new();
    sim.steady(0, 60_000, 17);
    assert_eq!(sim.attempt_times(), [510, 1513, 3519, 7531, 15_538, 23_545]);
}

/// I-L10: khung tới sau hạn (1 ns, hoặc 5 s) thử đúng một lần, và hạn kế tính từ lúc thử.
#[test]
fn retry_schedule_overdue_jump() {
    let mut sim = Sim::new();
    sim.frame(0, &[A]);
    for (k, gap) in [1000, 2000, 4000, 8000, 8000, 0].into_iter().enumerate() {
        let late = if k == 2 { ms(5000) } else { NS };
        let at = sim.due().expect("còn hạn") + late;
        sim.go_to(at);
        assert_eq!(sim.frame_now(Some(&[A])), FrameKind::Deadline, "lần {k}");
        let next = (gap > 0).then(|| at + ms(gap));
        assert_eq!(sim.due(), next, "lần {k}");
        // Khung nữa ở cùng thời điểm: không thử thêm.
        assert_eq!(sim.frame_now(Some(&[A])), FrameKind::Plain, "lần {k}");
        assert_eq!(sim.due(), next, "lần {k}");
    }
    assert_eq!(sim.attempts().len(), 6);
}

#[test]
fn retry_schedule_two_elements_staggered() {
    let mut sim = Sim::new();
    sim.frame(0, &[A]);
    sim.frame(500, &[A]);
    assert_eq!((sim.schedule.failures, sim.due()), (1, Some(ms(1500))));
    sim.frame(1200, &[A, B]);
    assert_eq!((sim.schedule.failures, sim.due()), (0, Some(ms(1500))));
    sim.frame(1500, &[B]);
    assert_eq!((sim.schedule.failures, sim.due()), (1, Some(ms(2500))));
    sim.frame(2500, &[]);
    assert_eq!((sim.schedule.failures, sim.due()), (0, None));
    assert!(sim.schedule.seen.is_empty() && sim.schedule.deficient().is_empty());
    assert_eq!(sim.attempt_times(), [500, 1500, 2500]);
}

#[test]
fn retry_schedule_new_element_after_stop() {
    let mut sim = Sim::new();
    sim.frame(0, &[A]);
    for at in HITS {
        sim.frame(at, &[A]);
    }
    assert_eq!(sim.due(), None);
    sim.frame(30_000, &[A, B]);
    assert_eq!(sim.due(), Some(ms(30_500)));
    sim.frame(30_500, &[A, B]);
    sim.frame(31_000, &[A, B]);
    assert_eq!((sim.schedule.failures, sim.due()), (1, Some(ms(31_500))));
    assert_eq!(sim.attempt_times()[6..], [30_500]);
}

/// B vào rồi ra khỏi tập thiếu sau mỗi lần thử: chỉ lần đầu đặt lại lịch.
#[test]
fn retry_schedule_oscillating_set_bounded() {
    let mut sim = Sim::new();
    sim.frame(0, &[A]);
    let mut both = true;
    while let Some(due) = sim.due().filter(|d| *d <= ms(120_000)) {
        sim.go_to(due);
        sim.frame_now(Some(if both { &[A, B] } else { &[A] }));
        both = !both;
    }
    assert_eq!(
        sim.attempt_times(),
        [500, 1000, 2000, 4000, 8000, 16_000, 24_000]
    );
}

/// Lớp di chuyển giữ danh tính, nên không đặt lại lịch dù biên đổi mỗi khung (biên không vào module này).
#[test]
fn retry_schedule_moving_layer_no_reset() {
    let mut sim = Sim::new();
    sim.steady(0, 60_000, 16);
    assert_eq!(sim.attempt_times(), [512, 1520, 3520, 7520, 15_520, 23_520]);
    assert_eq!(sim.schedule.seen, [A]);
}

/// Mỗi khung thêm một phần tử mới: `seen` đầy ở 64 thì phần tử mới thôi đặt lại lịch.
#[test]
fn retry_schedule_seen_capped() {
    let mut sim = Sim::new();
    let ids: Vec<_> = (0..=3750).map(LayerOrdinal).collect();
    for k in 0..=3750 {
        sim.frame(16 * k as u64, &ids[..=k]);
        assert_eq!(sim.schedule.seen, ids[..(k + 1).min(SEEN_MAX)], "khung {k}");
    }
    assert_eq!(
        sim.attempt_times(),
        [512, 1024, 2032, 4032, 8032, 16_032, 24_032]
    );
}

#[test]
fn retry_schedule_generation_after_stop() {
    let mut sim = Sim::new();
    sim.steady(0, 59_990, 10);
    assert_eq!(sim.due(), None);
    sim.generation += 1;
    assert_eq!(sim.frame(60_000, &[A]), FrameKind::Generation);
    assert_eq!((sim.schedule.failures, sim.due()), (6, None));
    sim.steady(60_010, 60_190, 10);
    sim.generation += 1;
    assert_eq!(sim.frame(60_200, &[A]), FrameKind::Deferred);
    sim.steady(60_210, 120_000, 10);
    let mut want: Vec<_> = HITS.map(|t| (t, FrameKind::Deadline)).to_vec();
    want.extend([60_000, 60_500].map(|t| (t, FrameKind::Generation)));
    assert_eq!(sim.attempts(), want);
    assert_eq!((sim.schedule.failures, sim.due()), (6, None));
}

/// Vòng lặp chỉ sinh khung ở hạn đánh thức hoặc khi `set_budget` xin một khung.
#[test]
fn retry_schedule_wake_only_after_p3() {
    let mut sim = Sim::new();
    sim.frame(0, &[A]);
    for change in [Some(60_000), Some(60_200), None] {
        let until = ms(change.unwrap_or(120_000));
        while let Some(at) = sim.wake().filter(|w| *w <= until) {
            assert!(at > sim.elapsed(), "hạn đánh thức không tiến: {at:?}");
            sim.go_to(at);
            sim.frame_now(Some(&[A]));
        }
        if let Some(at) = change {
            sim.generation += 1;
            sim.frame(at, &[A]);
        }
    }
    let times: Vec<_> = sim.frames.iter().map(|f| f.0).collect();
    assert_eq!(
        times,
        [
            0, 500, 1500, 3500, 7500, 15_500, 23_500, 60_000, 60_200, 60_500
        ]
    );
    assert_eq!(
        sim.frames[7..].iter().map(|f| f.1).collect::<Vec<_>>(),
        [
            FrameKind::Generation,
            FrameKind::Deferred,
            FrameKind::Generation
        ]
    );
}

/// E3: khung thử lỗi validation vẫn tiêu một lượt.
#[test]
fn retry_schedule_validation_counts_as_attempt() {
    let mut sim = Sim::new();
    sim.frame(0, &[A]);
    sim.frame(500, &[A]);
    sim.go_to(ms(1500));
    assert_eq!(sim.frame_now(None), FrameKind::Deadline);
    assert_eq!((sim.schedule.failures, sim.due()), (2, Some(ms(3500))));
    assert_eq!(sim.schedule.deficient(), [A]);
    assert_eq!(sim.frame(1516, &[A]), FrameKind::Plain);
}

/// E4: mất device xoá đợt thiếu, giữ khoảng tối thiểu.
#[test]
fn retry_schedule_device_lost_clears() {
    let mut sim = Sim::new();
    sim.frame(0, &[A]);
    sim.frame(500, &[A]);
    sim.go_to(ms(800));
    sim.schedule.device_lost(sim.generation);
    assert!(sim.schedule.seen.is_empty() && sim.schedule.deficient().is_empty());
    assert_eq!((sim.schedule.failures, sim.due()), (0, None));
    assert_eq!(sim.schedule.last, Some(sim.start + ms(500)));
    sim.frame(1000, &[A]);
    assert_eq!(sim.due(), Some(ms(1500)));
}

/// Danh sách thiếu đưa vào theo thứ tự bất kỳ và có trùng (nhiều lớp cùng `OVERFLOW`): lịch tính mỗi danh tính một lần.
#[test]
fn retry_schedule_dedups_and_sorts_the_deficient_set() {
    let mut sim = Sim::new();
    let over = LayerOrdinal::OVERFLOW;
    sim.frame(0, &[over, B, over, A]);
    assert_eq!(sim.schedule.deficient(), [A, B, over]);
    assert_eq!(sim.schedule.seen, [A, B, over]);
    // Một lớp thiếu mới sau ngưỡng tràn không đặt lại lịch.
    sim.frame(500, &[over, over, over]);
    assert_eq!((sim.schedule.failures, sim.due()), (1, Some(ms(1500))));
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

/// Cài đặt thứ hai, viết theo văn xuôi 3.12 (lớp `Prose` của A.8); thời gian ms.
#[derive(Default)]
struct Prose {
    n: u32,
    d: Option<u64>,
    seen: BTreeSet<u32>,
    gs: u64,
    last: Option<u64>,
    r: BTreeSet<u32>,
}

impl Prose {
    /// Trả tên dòng của pha P và pha K.
    fn frame(
        &mut self,
        t: u64,
        g: u64,
        result: Option<BTreeSet<u32>>,
    ) -> (&'static str, &'static str) {
        let due = self.d.is_some_and(|d| t >= d);
        let changed = !due && !self.seen.is_empty() && g != self.gs;
        let by_generation = changed && self.last.is_none_or(|last| t - last >= 500);
        let plan = match (due, by_generation, changed) {
            (true, ..) => "P1",
            (_, true, _) => "P2",
            (_, _, true) => "P3",
            _ => "P4",
        };
        if due || by_generation {
            self.last = Some(t);
        }
        if plan != "P3" {
            self.gs = g;
        }
        if let Some(set) = result {
            self.r = set;
        }
        if self.r.is_empty() {
            (self.n, self.d, self.gs) = (0, None, g);
            self.seen.clear();
            return (plan, "K1");
        }
        let fresh: Vec<u32> = self.r.difference(&self.seen).copied().collect();
        if !fresh.is_empty() && self.seen.len() < 64 {
            self.seen
                .extend(fresh.into_iter().take(64 - self.seen.len()));
            let old = self.d.filter(|d| *d > t);
            let next = old.map_or(t + 500, |d| d.min(t + 500));
            self.d = Some(self.last.map_or(next, |last| next.max(last + 500)));
            self.n = 0;
            return (plan, "K2");
        }
        if due {
            self.n += 1;
            let waits = [500, 1000, 2000, 4000, 8000, 8000];
            self.d = waits.get(self.n as usize).map(|w| t + w);
            return (plan, "K3");
        }
        if by_generation {
            self.d = self.d.map(|d| d.max(t + 500));
            return (plan, "K4");
        }
        (plan, "K5")
    }

    fn wake(&self, g: u64) -> Option<u64> {
        let waiting = !self.seen.is_empty() && g != self.gs;
        let spaced = self.last.filter(|_| waiting).map(|last| last + 500);
        self.d.into_iter().chain(spaced).min()
    }
}

/// Bộ đếm của một đợt thiếu (bất biến 5).
#[derive(Default)]
struct Episode {
    resets: u32,
    timed: u32,
    by_generation: u32,
    changes: u32,
}

impl Episode {
    fn check(&self) {
        assert!(self.resets <= SEEN_MAX as u32);
        assert!(self.timed <= (N_RETRY_MAX + 1) * self.resets + N_RETRY_MAX);
        assert!(self.by_generation <= self.changes);
    }
}

/// Chuỗi ngẫu nhiên của A.8: khung với tập bất kỳ, khung không kết quả, ngân sách đổi, mất device, đồng hồ nhảy quanh hạn.
#[test]
fn retry_schedule_random_matches_second_implementation() {
    let mut rows: BTreeMap<&str, u64> = BTreeMap::new();
    let mut rng = Rng(20_261_220);
    for chain in 0..20_000 {
        let mut sim = Sim::new();
        let mut model = Prose::default();
        let mut episode = Episode::default();
        let ids = rng.pick(&[4, 8, 80]);
        let (mut t, mut last_attempt, mut last_frame) = (0, None, None);
        for step in 0..20 + rng.below(61) {
            let r = rng.below(100);
            if r < 5 {
                sim.generation += 1;
                episode.changes += u32::from(!model.seen.is_empty());
                *rows.entry("E1").or_default() += 1;
            } else if r < 6 {
                sim.schedule.device_lost(sim.generation);
                model = Prose {
                    gs: sim.generation,
                    last: model.last,
                    ..Prose::default()
                };
                episode.check();
                episode = Episode::default();
                *rows.entry("E4").or_default() += 1;
            } else {
                t = match (model.wake(sim.generation), rng.below(10)) {
                    (Some(w), 0..3) => t.max(w + rng.pick(&[0, 1, 1, 2, 8]) - 1),
                    (_, 0..8) => t + rng.pick(&[16, 17, 33]),
                    _ => t + rng.pick(&[1, 250, 499, 500, 5000, 30_000]),
                };
                sim.go_to(ms(t));
                if rng.below(10) == 0 {
                    *rows.entry("E2").or_default() += 1;
                } else {
                    let result = match rng.below(100) {
                        0..8 => None,
                        8..30 => Some(BTreeSet::new()),
                        30..60 if !model.r.is_empty() => Some(model.r.clone()),
                        _ => {
                            let count = 1 + rng.below(ids.min(12));
                            Some((0..count).map(|_| rng.below(ids) as u32).collect())
                        }
                    };
                    let list: Option<Vec<_>> = result
                        .as_ref()
                        .map(|set| set.iter().rev().map(|id| LayerOrdinal(*id)).collect());
                    *rows.entry("E3").or_default() += u64::from(list.is_none());
                    let kind = sim.frame_now(list.as_deref());
                    let (plan, result) = model.frame(t, sim.generation, result);
                    *rows.entry(plan).or_default() += 1;
                    *rows.entry(result).or_default() += 1;
                    let want = match plan {
                        "P1" => FrameKind::Deadline,
                        "P2" => FrameKind::Generation,
                        "P3" => FrameKind::Deferred,
                        _ => FrameKind::Plain,
                    };
                    assert_eq!(kind, want, "chuỗi {chain}, bước {step}");
                    episode.timed += u32::from(plan == "P1");
                    episode.by_generation += u32::from(plan == "P2");
                    episode.resets += u32::from(result == "K2");
                    if matches!(plan, "P1" | "P2") {
                        assert!(last_attempt.is_none_or(|last| t - last >= 500));
                        last_attempt = Some(t);
                    }
                    if result == "K1" {
                        episode.check();
                        episode = Episode::default();
                    }
                    last_frame = Some(ms(t));
                }
            }
            episode.check();
            let s = &sim.schedule;
            let raw = |list: &[LayerOrdinal]| list.iter().map(|id| id.0).collect::<Vec<_>>();
            assert_eq!(
                (s.failures, sim.due(), s.generation),
                (model.n, model.d.map(ms), model.gs),
                "chuỗi {chain}, bước {step}"
            );
            assert_eq!(s.last.map(|at| at - sim.start), model.last.map(ms));
            assert!(raw(&s.seen).iter().eq(&model.seen) && raw(&s.deficient).iter().eq(&model.r));
            assert_eq!(sim.wake(), model.wake(sim.generation).map(ms));
            // Bất biến 1–3.
            assert!(s.failures <= N_RETRY_MAX && s.seen.len() <= SEEN_MAX);
            assert!(s.due.is_none() || s.failures < N_RETRY_MAX);
            assert!(!s.seen.is_empty() || (s.failures == 0 && s.due.is_none()));
            assert!(sim.due() > last_frame || sim.due().is_none());
            assert!(s.due.is_none() || s.last.is_none_or(|last| s.due >= Some(last + T_MIN)));
        }
    }
    println!("MEASURED dòng R-L {rows:?}");
    let every = [
        "E1", "E2", "E3", "E4", "K1", "K2", "K3", "K4", "K5", "P1", "P2", "P3", "P4",
    ];
    assert!(rows.keys().eq(&every), "{rows:?}");
}
