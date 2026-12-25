//! Theme (sáng/tối) của hệ thống: đọc lúc có cửa sổ, rồi theo sự kiện của winit.

use winit::window::{Theme, Window};

use super::MOBILE;
use crate::runtime::event::PlatformEvent;
use crate::runtime::window::SystemTheme;

/// Theme lúc cửa sổ vừa có. Di động không hỏi: winit không biết, trên iOS còn ghi cảnh báo. Linux: winit trả `None`.
pub(super) fn read(window: &Window) -> Option<SystemTheme> {
    if MOBILE {
        return None;
    }
    window.theme().map(map)
}

/// winit báo theme `new`. Trả sự kiện cho ứng dụng nếu nó khác `current`, và ghi nhận nó.
pub(super) fn changed(current: &mut Option<SystemTheme>, new: Theme) -> Option<PlatformEvent> {
    let theme = map(new);
    (current.replace(theme) != Some(theme)).then_some(PlatformEvent::SystemThemeChanged { theme })
}

fn map(theme: Theme) -> SystemTheme {
    match theme {
        Theme::Light => SystemTheme::Light,
        Theme::Dark => SystemTheme::Dark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_different_theme_is_announced() {
        let event = |theme| Some(PlatformEvent::SystemThemeChanged { theme });
        // Đọc được `Dark` lúc mở; winit phát lại `Dark` (vd. lần đổi đã nằm trong giá trị đọc) thì không báo.
        let mut current = Some(SystemTheme::Dark);
        assert_eq!(changed(&mut current, Theme::Dark), None);
        assert_eq!(
            changed(&mut current, Theme::Light),
            event(SystemTheme::Light)
        );
        assert_eq!(current, Some(SystemTheme::Light));
        assert_eq!(changed(&mut current, Theme::Light), None);
        assert_eq!(changed(&mut current, Theme::Dark), event(SystemTheme::Dark));

        let mut unknown = None;
        assert_eq!(
            changed(&mut unknown, Theme::Light),
            event(SystemTheme::Light),
            "từ không biết sang sáng cũng là đổi"
        );
    }
}
