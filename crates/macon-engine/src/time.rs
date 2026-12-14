//! Đồng hồ cho vòng lặp và scheduler. Thuần `std` (cộng `web-time` trên `wasm32`), không biết winit.
//!
//! Cũng là seam thời gian duy nhất của engine (ADR 0018 QĐ-2): mọi mã ngoài test lấy [`Instant`] từ đây, không
//! dùng `std::time::Instant` trực tiếp (`tools/check_boundaries.py` kiểm). Module lá (không import module nào
//! của crate) để mọi module, kể cả `profile` mà `runtime` dùng, lấy thời gian từ đây không tạo vòng phụ thuộc;
//! trước E-W0 tệp này là `runtime/time.rs`, đường dẫn công khai `macon_engine::time` không đổi.

use std::cell::Cell;
use std::time::Duration;

/// Thời điểm đơn điệu dùng trong toàn engine (ADR 0018 QĐ-2). Trên native là chính `std::time::Instant`
/// (cùng kiểu, không có lớp bọc, nên không tốn thêm gì); trên `wasm32` là `web_time::Instant`, vì
/// `std::time::Instant::now()` panic trên `wasm32-unknown-unknown` và `winit` nền web nhận kiểu này. Mọi host
/// (cửa sổ, headless, `macon-ui`) nhận cùng một kiểu qua `macon_engine::time::Instant`.
#[cfg(not(target_arch = "wasm32"))]
pub use std::time::Instant;
/// Thời điểm đơn điệu dùng trong toàn engine (ADR 0018 QĐ-2); bản `wasm32` (`web_time::Instant`, đọc
/// `performance.now()` của trình duyệt). Xem bản native.
#[cfg(target_arch = "wasm32")]
pub use web_time::Instant;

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

    /// Chỉ native. Seam trên native là CHÍNH `std::time::Instant` (re-export, không bọc): giá trị dùng lẫn được và
    /// `Instant::now()` không tốn thêm gì so với std. Dòng gán dưới là bằng chứng lúc biên dịch.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn native_seam_is_std_instant() {
        let seam: std::time::Instant = Instant::now();
        assert_eq!(
            std::any::TypeId::of::<Instant>(),
            std::any::TypeId::of::<std::time::Instant>()
        );
        assert!(seam <= std::time::Instant::now());
    }
}
