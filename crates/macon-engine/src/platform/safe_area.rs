//! Vùng an toàn của cửa sổ di động: đổi số hệ điều hành báo thành lề, và quyết định khi nào báo ứng dụng (issue #411).

use winit::window::Window;

use crate::geometry::EdgeInsets;
use crate::runtime::event::PlatformEvent;

/// Hình chữ nhật theo pixel vật lý, gốc ở góc trên-trái cửa sổ.
#[derive(Debug, Clone, Copy)]
pub(super) struct PixelRect {
    pub(super) left: i64,
    pub(super) top: i64,
    pub(super) right: i64,
    pub(super) bottom: i64,
}

/// Hệ thống làm tròn vị trí và cỡ riêng (iOS), nên hình có thể vượt cửa sổ tới 1 px.
const ROUNDING: i64 = 1;

/// Lề (dp) giữa cửa sổ cỡ `window` (px) và vùng nội dung `content`; `scale` là số pixel trên một dp.
///
/// `None` là "chưa biết", phải giữ giá trị cũ: hệ thống chưa báo (hình hay cửa sổ rỗng), hoặc cỡ cửa sổ và vùng nội dung thuộc
/// hai chiều xoay khác nhau (hình vượt cửa sổ).
pub(super) fn insets(window: (u32, u32), content: PixelRect, scale: f64) -> Option<EdgeInsets> {
    let PixelRect {
        left,
        top,
        right,
        bottom,
    } = content;
    let (width, height) = (i64::from(window.0), i64::from(window.1));
    if width == 0 || height == 0 || left >= right || top >= bottom {
        return None;
    }
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let edges = [left, top, width - right, height - bottom];
    if edges.iter().any(|px| *px < -ROUNDING) {
        return None;
    }
    let [left, top, right, bottom] = edges.map(|px| (px.max(0) as f64 / scale) as f32);
    Some(EdgeInsets::new(left, top, right, bottom))
}

/// Đọc lề của cửa sổ thật, cỡ `size` (px). Chỉ gọi trên di động, khi không bị treo (xem [`SafeArea::refresh`]).
pub(super) fn read(window: &Window, size: (u32, u32), scale: f64) -> Option<EdgeInsets> {
    insets(size, content(window)?, scale)
}

/// Vùng nội dung mà Android báo cho `NativeActivity`; rỗng khi chưa báo.
#[cfg(target_os = "android")]
fn content(window: &Window) -> Option<PixelRect> {
    use winit::platform::android::WindowExtAndroid;

    let rect = window.content_rect();
    Some(PixelRect {
        left: rect.left.into(),
        top: rect.top.into(),
        right: rect.right.into(),
        bottom: rect.bottom.into(),
    })
}

/// iOS: winit cho `inner_*` là vùng an toàn, `outer_*` là cả cửa sổ. Biên dịch ở mọi nơi trừ Android, chỉ iOS gọi.
#[cfg(not(target_os = "android"))]
fn content(window: &Window) -> Option<PixelRect> {
    let safe = window.inner_position().ok()?;
    let whole = window.outer_position().ok()?;
    let size = window.inner_size();
    let left = i64::from(safe.x) - i64::from(whole.x);
    let top = i64::from(safe.y) - i64::from(whole.y);
    Some(PixelRect {
        left,
        top,
        right: left + i64::from(size.width),
        bottom: top + i64::from(size.height),
    })
}

/// Vùng an toàn hiện tại và giá trị đã báo ứng dụng lần cuối.
#[derive(Debug, Default)]
pub(super) struct SafeArea {
    current: EdgeInsets,
    announced: EdgeInsets,
}

impl SafeArea {
    /// Giá trị cho `Context::safe_area_insets`.
    pub(super) fn current(&self) -> EdgeInsets {
        self.current
    }

    /// Đọc lại bằng `read`; `None` ("chưa biết") giữ giá trị cũ. `active` là `false` (desktop, web, đang treo) thì không đọc.
    pub(super) fn refresh(&mut self, active: bool, read: impl FnOnce() -> Option<EdgeInsets>) {
        if active && let Some(insets) = read() {
            self.current = insets;
        }
    }

    /// Sự kiện phải phát nếu giá trị khác lần báo trước; mỗi thay đổi chỉ trả một lần.
    pub(super) fn take_change(&mut self) -> Option<PlatformEvent> {
        if self.current == self.announced {
            return None;
        }
        self.announced = self.current;
        Some(PlatformEvent::SafeAreaChanged {
            insets: self.current,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Máy của issue #411: 1080 x 2460 px, tỷ lệ 2,75.
    const PORTRAIT: (u32, u32) = (1080, 2460);
    const LANDSCAPE: (u32, u32) = (2460, 1080);
    const SCALE: f64 = 2.75;

    fn rect(left: i64, top: i64, right: i64, bottom: i64) -> PixelRect {
        PixelRect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn changed(insets: EdgeInsets) -> Option<PlatformEvent> {
        Some(PlatformEvent::SafeAreaChanged { insets })
    }

    #[test]
    fn insets_are_the_covered_edges_in_dp() {
        // Dọc: thanh trạng thái 66 px, thanh điều hướng 132 px.
        assert_eq!(
            insets(PORTRAIT, rect(0, 66, 1080, 2328), SCALE),
            Some(EdgeInsets::new(0.0, 24.0, 0.0, 48.0))
        );
        // Ngang: tai thỏ bên trái, thanh điều hướng bên phải.
        assert_eq!(
            insets(LANDSCAPE, rect(99, 66, 2328, 1080), SCALE),
            Some(EdgeInsets::new(36.0, 24.0, 48.0, 0.0))
        );
        assert_eq!(
            insets(PORTRAIT, rect(0, 0, 1080, 2460), SCALE),
            Some(EdgeInsets::ZERO)
        );
    }

    #[test]
    fn an_empty_rect_or_window_means_unknown() {
        for content in [
            rect(0, 0, 0, 0),
            rect(10, 10, 10, 500),
            rect(10, 10, 500, 10),
            rect(500, 500, 10, 10),
        ] {
            assert_eq!(insets(PORTRAIT, content, SCALE), None, "{content:?}");
        }
        for window in [(0, 0), (0, 2460), (1080, 0)] {
            assert_eq!(insets(window, rect(0, 0, 1, 1), SCALE), None, "{window:?}");
        }
        for scale in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(insets(PORTRAIT, rect(0, 66, 1080, 2328), scale), None);
        }
    }

    #[test]
    fn a_rect_from_the_other_orientation_means_unknown() {
        assert_eq!(insets(PORTRAIT, rect(99, 66, 2328, 1080), SCALE), None);
        assert_eq!(insets(LANDSCAPE, rect(0, 66, 1080, 2328), SCALE), None);
    }

    #[test]
    fn one_pixel_outside_is_rounding_and_two_are_not() {
        assert_eq!(
            insets(PORTRAIT, rect(-1, -1, 1081, 2461), SCALE),
            Some(EdgeInsets::ZERO)
        );
        for content in [
            rect(-2, 0, 1080, 2460),
            rect(0, -2, 1080, 2460),
            rect(0, 0, 1082, 2460),
            rect(0, 0, 1080, 2462),
        ] {
            assert_eq!(insets(PORTRAIT, content, SCALE), None, "{content:?}");
        }
    }

    #[test]
    fn a_value_is_announced_once_and_unknown_keeps_it() {
        let bars = EdgeInsets::new(0.0, 24.0, 0.0, 48.0);
        let mut area = SafeArea::default();
        // Mốc đầu là `ZERO`: lề 0 không phải thay đổi.
        area.refresh(true, || Some(EdgeInsets::ZERO));
        assert_eq!(area.take_change(), None);
        area.refresh(true, || Some(bars));
        assert_eq!(area.current(), bars);
        assert_eq!(area.take_change(), changed(bars));
        for reading in [Some(bars), None] {
            area.refresh(true, || reading);
            assert_eq!(area.current(), bars);
            assert_eq!(area.take_change(), None);
        }
    }

    #[test]
    fn turning_the_device_upside_down_announces_once() {
        let mut area = SafeArea::default();
        area.refresh(true, || Some(EdgeInsets::new(36.0, 0.0, 48.0, 0.0)));
        area.take_change();
        let turned = EdgeInsets::new(48.0, 0.0, 36.0, 0.0);
        area.refresh(true, || Some(turned));
        assert_eq!(area.take_change(), changed(turned));
        assert_eq!(area.take_change(), None);
    }

    #[test]
    fn an_inactive_window_is_not_read() {
        let bars = EdgeInsets::new(0.0, 24.0, 0.0, 48.0);
        let mut area = SafeArea::default();
        area.refresh(true, || Some(bars));
        area.refresh(false, || {
            panic!("desktop và cửa sổ đang treo không được đọc")
        });
        assert_eq!(area.current(), bars);
    }
}
