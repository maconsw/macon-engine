//! Máy trạng thái tự phục hồi GPU: lúc nào thử tạo lại bộ vẽ, lúc nào thôi. Thuần tính toán, không biết `wgpu` hay cửa
//! sổ; thời gian do người gọi đưa vào.

use std::time::Duration;

use crate::time::Instant;

/// Các lần thử, tính từ lúc mất GPU. CHƯA ĐO trên GPU mất thật: thời gian để card sẵn sàng lại chưa biết.
const ATTEMPT_DELAYS: [Duration; 5] = [
    Duration::ZERO,
    Duration::from_millis(250),
    Duration::from_secs(1),
    Duration::from_secs(3),
    Duration::from_secs(8),
];

/// Đã phục hồi `MAX_RESTORES` lần trong `STORM_WINDOW` mà lại mất thì thôi: nhiều khả năng chính cảnh của ứng dụng làm GPU chết.
const MAX_RESTORES: usize = 3;
const STORM_WINDOW: Duration = Duration::from_secs(5 * 60);

/// Trong chừng này sau khi ứng dụng chạy lại, việc xảy ra được coi là do lần treo: GPU mất không tính vào `MAX_RESTORES`, và
/// focus là của cùng lần quay lại đó. CHƯA ĐO trên máy di động.
const RETURN_GRACE: Duration = Duration::from_secs(5);

/// Một lần thử tạo lại bộ vẽ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Attempt {
    /// Thứ tự trong lần mất này, từ 1.
    pub(crate) number: usize,
    /// Không còn lần tự thử nào sau lần này: nhận cả card phần mềm.
    pub(crate) last: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    /// Có GPU.
    #[default]
    Ready,
    /// Đang phục hồi; `failed` lần thử đã hỏng.
    Recovering { lost_at: Instant, failed: usize },
    /// Đã thôi tự thử.
    Stopped,
    /// Đã thôi, nhưng người dùng vừa quay lại cửa sổ: thử đúng một lần, từ lúc `at`.
    Nudged { at: Instant },
    /// Thôi hẳn, kể cả khi người dùng quay lại (`abandon`).
    Abandoned,
}

/// Trạng thái phục hồi của một cửa sổ.
#[derive(Debug, Default)]
pub(crate) struct GpuRecovery {
    phase: Phase,
    /// Các lần phục hồi được trong `STORM_WINDOW` gần đây.
    restored: Vec<Instant>,
    /// Hệ điều hành treo ứng dụng từ lúc này: không lần thử nào đến hạn.
    suspended: Option<Instant>,
    /// Lúc ứng dụng chạy lại gần nhất; xoá khi lần mất kế tiếp đã dùng nó.
    returned: Option<Instant>,
    /// Lần mất hiện tại do lần treo: phục hồi được cũng không vào `restored`.
    excused: bool,
}

impl GpuRecovery {
    /// Bộ vẽ vừa bị thả vì GPU mất. `false`: mất quá dày, không thử nữa.
    pub(crate) fn lost(&mut self, now: Instant) -> bool {
        self.restored
            .retain(|at| now.saturating_duration_since(*at) < STORM_WINDOW);
        self.excused = self.just_returned(now);
        self.returned = None;
        let retry = self.excused || self.restored.len() < MAX_RESTORES;
        self.phase = if retry {
            Phase::Recovering {
                lost_at: now,
                failed: 0,
            }
        } else {
            Phase::Stopped
        };
        retry
    }

    /// Lúc phải thử lần kế tiếp; `None` khi không có gì để chờ.
    pub(crate) fn next_attempt(&self) -> Option<Instant> {
        if self.suspended.is_some() {
            return None;
        }
        match self.phase {
            Phase::Ready | Phase::Stopped | Phase::Abandoned => None,
            Phase::Recovering { lost_at, failed } => Some(lost_at + ATTEMPT_DELAYS[failed]),
            Phase::Nudged { at } => Some(at),
        }
    }

    /// Lần thử đã đến lúc chạy.
    pub(crate) fn due(&self, now: Instant) -> Option<Attempt> {
        self.next_attempt().filter(|at| *at <= now)?;
        Some(match self.phase {
            Phase::Recovering { failed, .. } => Attempt {
                number: failed + 1,
                last: failed + 1 == ATTEMPT_DELAYS.len(),
            },
            _ => Attempt {
                number: 1,
                last: true,
            },
        })
    }

    /// Lần thử vừa chạy đã tạo được bộ vẽ.
    pub(crate) fn restored(&mut self, now: Instant) {
        if !self.excused {
            self.restored.push(now);
        }
        self.returned = None;
        self.phase = Phase::Ready;
    }

    /// Lần thử vừa chạy hỏng; `permanent`: thử lại cũng vô ích. `true` nếu vừa thôi tự thử và phải báo ứng dụng.
    /// Lần thử do `nudge` hỏng thì không báo nữa: hộp thoại của ứng dụng, khi đóng, trả focus và sẽ mở lại chính nó.
    ///
    /// `now`: lúc biết là hỏng. Lần thử kế tiếp cách đó ít nhất bằng khoảng của lịch: lần thử kéo dài (web chờ tới 30 giây)
    /// không làm các mốc còn lại quá hạn rồi chạy dồn (issue #349).
    pub(crate) fn failed(&mut self, permanent: bool, now: Instant) -> bool {
        match &mut self.phase {
            Phase::Recovering { lost_at, failed }
                if !permanent && *failed + 1 < ATTEMPT_DELAYS.len() =>
            {
                let late = now
                    .saturating_duration_since(*lost_at)
                    .saturating_sub(ATTEMPT_DELAYS[*failed]);
                *lost_at += late;
                *failed += 1;
                false
            }
            phase => {
                let was = std::mem::replace(phase, Phase::Stopped);
                matches!(was, Phase::Recovering { .. })
            }
        }
    }

    /// Bộ vẽ cũ không thả được trọn vẹn: device của nó có thể còn sống, nên không bao giờ tạo device nữa.
    pub(crate) fn abandon(&mut self) {
        self.phase = Phase::Abandoned;
    }

    /// Ứng dụng vừa chạy lại sau lúc bị treo.
    fn just_returned(&self, now: Instant) -> bool {
        self.returned
            .is_some_and(|at| now.saturating_duration_since(at) < RETURN_GRACE)
    }

    /// Người dùng vừa quay lại cửa sổ (focus, hiện lại): đã thôi thì thử thêm đúng một lần. Ngay sau `resume` thì đó là cùng một
    /// lần quay lại, và lần thử của nó đã chạy.
    pub(crate) fn nudge(&mut self, now: Instant) {
        if self.phase == Phase::Stopped && !self.just_returned(now) {
            self.phase = Phase::Nudged { at: now };
        }
    }

    /// Hệ điều hành treo ứng dụng: lịch thử dừng ở đây tới `resume`.
    pub(crate) fn suspend(&mut self, now: Instant) {
        self.suspended.get_or_insert(now);
    }

    /// Đang treo: không được thay bộ vẽ.
    pub(crate) fn is_suspended(&self) -> bool {
        self.suspended.is_some()
    }

    /// Ứng dụng chạy lại. Lịch thử đi tiếp từ chỗ đã dừng: thời gian treo không tính, nếu không thì mọi lần thử còn lại đến hạn
    /// cùng lúc và hết trong một nhịp. Đã thôi thì đây cũng là lúc người dùng quay lại (`nudge`).
    pub(crate) fn resume(&mut self, now: Instant) {
        let Some(since) = self.suspended.take() else {
            return;
        };
        self.returned = Some(now);
        match &mut self.phase {
            Phase::Ready | Phase::Abandoned => {}
            Phase::Recovering { lost_at, .. } => {
                *lost_at += now.saturating_duration_since(since);
            }
            Phase::Stopped | Phase::Nudged { .. } => self.phase = Phase::Nudged { at: now },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::{Clock, ManualClock};

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// Chạy mọi lần thử của một lần mất ở `start`, lần nào cũng hỏng; trả (mốc ms, lần thử, đã thôi) theo đúng hẹn.
    fn fail_all(recovery: &mut GpuRecovery, start: Instant) -> Vec<(u128, Attempt, bool)> {
        let mut seen = Vec::new();
        while let Some(at) = recovery.next_attempt() {
            let attempt = recovery.due(at).expect("đến hẹn thì phải có lần thử");
            let stopped = recovery.failed(false, at);
            seen.push(((at - start).as_millis(), attempt, stopped));
            assert!(seen.len() < 20, "thử mãi không thôi");
        }
        seen
    }

    #[test]
    fn attempts_follow_the_schedule_then_stop() {
        let start = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        assert!(recovery.lost(start));
        let seen = fail_all(&mut recovery, start);
        let at = |number, last| Attempt { number, last };
        assert_eq!(
            seen,
            [
                (0, at(1, false), false),
                (250, at(2, false), false),
                (1000, at(3, false), false),
                (3000, at(4, false), false),
                (8000, at(5, true), true),
            ]
        );
        assert_eq!(recovery.due(start + STORM_WINDOW), None, "đã thôi");
    }

    /// Issue #349: lần thử kéo dài (web chờ 30 s) thì các lần sau vẫn cách nhau như lịch, tính từ lúc nó hỏng.
    #[test]
    fn a_slow_attempt_pushes_the_rest_of_the_schedule() {
        let start = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        assert!(recovery.lost(start));
        let mut now = start + ms(30_000);
        assert!(!recovery.failed(false, now));
        for gap in [250, 750, 2000, 5000] {
            let at = recovery.next_attempt().expect("còn lần thử");
            assert_eq!(at, now + ms(gap));
            now = at;
            recovery.failed(false, now);
        }
        assert_eq!(recovery.next_attempt(), None);
    }

    #[test]
    fn nothing_is_due_between_attempts() {
        let start = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        assert_eq!(recovery.due(start), None, "chưa mất gì");
        assert!(recovery.lost(start));
        assert!(!recovery.failed(false, start));
        assert_eq!(recovery.due(start + ms(249)), None);
        assert_eq!(recovery.next_attempt(), Some(start + ms(250)));
        assert!(recovery.due(start + ms(250)).is_some());
    }

    #[test]
    fn a_restored_gpu_waits_for_nothing() {
        let start = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        assert!(recovery.lost(start));
        assert!(!recovery.failed(false, start));
        recovery.restored(start + ms(300));
        assert_eq!(recovery.next_attempt(), None);
        assert_eq!(recovery.due(start + ms(9000)), None);
    }

    #[test]
    fn a_permanent_failure_stops_at_once() {
        let start = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        assert!(recovery.lost(start));
        assert!(recovery.failed(true, start));
        assert_eq!(recovery.next_attempt(), None);
    }

    /// Mất rồi phục hồi ngay, `count` lần liên tiếp, mỗi lần cách nhau `gap`; trả lúc của lần mất kế tiếp.
    fn storm(recovery: &mut GpuRecovery, start: Instant, count: u32, gap: Duration) -> Instant {
        for i in 0..count {
            let now = start + gap * i;
            assert!(recovery.lost(now), "lần mất {}", i + 1);
            recovery.restored(now);
        }
        start + gap * count
    }

    #[test]
    fn the_fourth_loss_in_five_minutes_stops() {
        let start = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        let fourth = storm(&mut recovery, start, 3, Duration::from_secs(60));
        assert!(!recovery.lost(fourth));
        assert_eq!(recovery.next_attempt(), None);
    }

    #[test]
    fn rare_losses_never_stop() {
        let start = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        storm(&mut recovery, start, 50, Duration::from_secs(101));
    }

    #[test]
    fn a_nudge_tries_exactly_once_and_stays_quiet_when_it_fails() {
        let start = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        assert!(recovery.lost(start));
        fail_all(&mut recovery, start);
        let back = start + ms(60_000);
        recovery.nudge(back);
        assert_eq!(recovery.next_attempt(), Some(back));
        assert_eq!(
            recovery.due(back),
            Some(Attempt {
                number: 1,
                last: true
            })
        );
        // Ứng dụng đã được báo rồi: báo nữa thì hộp thoại của nó, khi đóng, lại trả focus và mở chính nó.
        assert!(!recovery.failed(false, start));
        assert_eq!(recovery.next_attempt(), None);
    }

    #[test]
    fn a_nudge_changes_nothing_unless_stopped() {
        let start = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        recovery.nudge(start);
        assert_eq!(recovery.next_attempt(), None, "đang có GPU");
        assert!(recovery.lost(start));
        assert!(!recovery.failed(false, start));
        recovery.nudge(start + ms(10));
        assert_eq!(recovery.next_attempt(), Some(start + ms(250)));
    }

    #[test]
    fn a_nudge_after_a_storm_does_not_reset_the_limit() {
        let start = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        let fourth = storm(&mut recovery, start, 3, ms(1000));
        assert!(!recovery.lost(fourth));
        recovery.nudge(fourth + ms(1000));
        recovery.restored(fourth + ms(1000));
        assert!(!recovery.lost(fourth + ms(2000)), "vẫn trong năm phút");
    }

    #[test]
    fn a_suspension_pauses_the_schedule() {
        let start = Instant::now();
        let mut recovery = GpuRecovery::default();
        assert!(recovery.lost(start));
        assert!(!recovery.failed(false, start));
        recovery.suspend(start + ms(100));
        // Báo lặp: mốc đầu được giữ.
        recovery.suspend(start + ms(60_000));
        assert_eq!(recovery.next_attempt(), None);
        assert_eq!(recovery.due(start + ms(3_600_000)), None);
        let back = start + ms(3_600_100);
        recovery.resume(back);
        assert_eq!(recovery.next_attempt(), Some(back + ms(150)));
        recovery.resume(back + ms(100));
        assert_eq!(recovery.next_attempt(), Some(back + ms(150)), "báo lặp");
        let attempt = recovery.due(back + ms(150)).expect("đến hạn");
        assert_eq!((attempt.number, attempt.last), (2, false));
    }

    /// Chuyển ứng dụng qua lại làm mất GPU mỗi lần: không phải lỗi của cảnh, nên không bao giờ hết lượt.
    #[test]
    fn a_gpu_lost_to_each_app_switch_never_stops() {
        let mut now = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        for switch in 0..10 {
            recovery.suspend(now);
            now += ms(1000);
            recovery.resume(now);
            assert!(recovery.lost(now), "lần chuyển {switch}");
            recovery.restored(now);
            now += ms(1000);
        }
    }

    /// Mỗi lần quay lại chỉ miễn cho MỘT lần mất, và chỉ trong chốc lát: cảnh tự giết GPU vẫn bị chặn.
    #[test]
    fn a_return_excuses_one_loss_and_only_for_a_moment() {
        let start = ManualClock::new().now();
        let back = |recovery: &mut GpuRecovery| {
            recovery.suspend(start);
            recovery.resume(start);
        };
        let mut recovery = GpuRecovery::default();
        back(&mut recovery);
        let fifth = storm(&mut recovery, start, 4, ms(100));
        assert!(!recovery.lost(fifth), "một lần được miễn, ba lần được đếm");

        let mut recovery = GpuRecovery::default();
        back(&mut recovery);
        let fourth = storm(&mut recovery, start + ms(60_000), 3, ms(100));
        assert!(!recovery.lost(fourth), "quay lại đã lâu: không miễn");
    }

    /// Một lần quay lại sinh cả `resume` lẫn focus: chỉ thử một lần. Focus về sau là một lần quay lại khác.
    #[test]
    fn one_return_tries_once_even_when_focus_follows() {
        let start = ManualClock::new().now();
        let mut recovery = GpuRecovery::default();
        assert!(recovery.lost(start));
        assert!(recovery.failed(true, start));
        recovery.suspend(start + ms(10));
        let back = start + ms(1000);
        recovery.resume(back);
        assert!(recovery.due(back).is_some());
        assert!(!recovery.failed(false, start));
        recovery.nudge(back + ms(200));
        assert_eq!(
            recovery.next_attempt(),
            None,
            "focus của chính lần quay lại đó"
        );
        let later = back + ms(60_000);
        recovery.nudge(later);
        assert_eq!(recovery.next_attempt(), Some(later));
    }

    #[test]
    fn resuming_is_a_nudge_only_when_stopped() {
        let start = Instant::now();
        let mut recovery = GpuRecovery::default();
        recovery.suspend(start);
        recovery.resume(start + ms(10));
        assert_eq!(recovery.next_attempt(), None, "có GPU");

        assert!(recovery.lost(start));
        assert!(recovery.failed(true, start));
        recovery.suspend(start + ms(20));
        // Focus về trước khi chạy lại.
        recovery.nudge(start + ms(30));
        assert_eq!(recovery.next_attempt(), None);
        recovery.resume(start + ms(40));
        assert_eq!(recovery.next_attempt(), Some(start + ms(40)));
        assert!(!recovery.failed(false, start), "không báo lại");
        assert_eq!(recovery.next_attempt(), None);
        recovery.suspend(start + ms(50));
        recovery.resume(start + ms(60));
        assert_eq!(recovery.next_attempt(), Some(start + ms(60)));
    }
}
