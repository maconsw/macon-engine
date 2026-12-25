//! Hẹn bảo trì nội bộ của vòng lặp cửa sổ (`changes/WP-LAYER-POOL.md` 3.3.3, Q-P16): cửa sổ đứng yên vẫn trả byte của target
//! đã thả khi GPU xong, dù không có khung nào. Lần thức vì hẹn này không phát sự kiện nào cho ứng dụng và không xin khung.

use crate::gpu::Renderer;
use crate::time::Instant;

/// Bộ vẽ nhìn từ hẹn bảo trì.
pub(super) trait Maintained {
    /// Mốc phải thức; `None` khi không còn byte chờ hoặc device đã mất.
    fn maintenance_deadline(&mut self, now: Instant) -> Option<Instant>;
    /// Bảo trì nếu đã tới mốc; trả số byte vừa về.
    fn maintain_idle(&mut self, now: Instant) -> u64;
}

impl Maintained for Renderer {
    fn maintenance_deadline(&mut self, now: Instant) -> Option<Instant> {
        Renderer::maintenance_deadline(self, now)
    }

    fn maintain_idle(&mut self, now: Instant) -> u64 {
        Renderer::maintain_idle(self, now)
    }
}

/// Mốc phải thức để bảo trì, đọc mỗi lần vòng lặp sắp ngủ. Đang thoát, hoặc không có bộ vẽ, thì không có hẹn.
pub(super) fn deadline(
    renderer: Option<&mut impl Maintained>,
    exiting: bool,
    now: Instant,
) -> Option<Instant> {
    renderer.filter(|_| !exiting)?.maintenance_deadline(now)
}

/// Vòng lặp vừa thức: chạy bảo trì nếu tới mốc. Trả số byte vừa về.
pub(super) fn serve(renderer: Option<&mut impl Maintained>, exiting: bool, now: Instant) -> u64 {
    renderer
        .filter(|_| !exiting)
        .map_or(0, |renderer| renderer.maintain_idle(now))
}

#[cfg(test)]
mod tests;
