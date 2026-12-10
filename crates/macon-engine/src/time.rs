//! Đồng hồ cho vòng lặp và scheduler. Thuần `std`, không biết winit.

use std::cell::Cell;
use std::time::{Duration, Instant};

/// Nguồn thời gian. Tách khỏi `Instant::now()` để test không phải ngủ.
pub trait Clock {
    /// Thời điểm hiện tại theo đồng hồ này; không bao giờ lùi.
    fn now(&self) -> Instant;
}

/// Đồng hồ hệ thống (`Instant::now`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// Đồng hồ ảo: chỉ tiến khi test gọi [`ManualClock::advance`]; không bao giờ ngủ.
#[derive(Debug)]
pub struct ManualClock {
    base: Instant,
    elapsed: Cell<Duration>,
}

impl ManualClock {
    /// Đồng hồ ảo bắt đầu tại thời điểm thật lúc tạo.
    pub fn new() -> Self {
        Self {
            base: Instant::now(),
            elapsed: Cell::new(Duration::ZERO),
        }
    }

    /// Tiến thời gian ảo thêm `by` (cộng dồn, bão hoà thay vì tràn).
    pub fn advance(&self, by: Duration) {
        self.elapsed.set(self.elapsed.get().saturating_add(by));
    }
}

impl Default for ManualClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Instant {
        self.base
            .checked_add(self.elapsed.get())
            .unwrap_or(self.base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_clock_only_moves_when_advanced() {
        let clock = ManualClock::new();
        let t0 = clock.now();
        assert_eq!(clock.now(), t0);
        clock.advance(Duration::from_millis(250));
        assert_eq!(clock.now() - t0, Duration::from_millis(250));
        clock.advance(Duration::from_millis(50));
        assert_eq!(clock.now() - t0, Duration::from_millis(300));
    }

    #[test]
    fn manual_clock_overflow_does_not_panic_or_go_backwards() {
        let clock = ManualClock::new();
        let t0 = clock.now();
        clock.advance(Duration::MAX);
        assert!(clock.now() >= t0);
    }

    #[test]
    fn system_clock_is_monotonic() {
        let a = SystemClock.now();
        let b = SystemClock.now();
        assert!(b >= a);
    }
}
