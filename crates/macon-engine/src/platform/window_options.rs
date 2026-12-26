//! Thuộc tính cửa sổ lúc mở, lấy từ `WindowConfig`: cỡ, cỡ nhỏ nhất, đổi cỡ được hay không, biểu tượng, mã ứng dụng, kiểu khung. Chỉ dựng
//! giá trị, không chạm cửa sổ thật.

use winit::dpi::LogicalSize;
use winit::window::{Icon, WindowAttributes, WindowButtons};

use super::MOBILE;
use super::window_frame::frame_attributes;
use crate::error::Error;
use crate::geometry::Size;
use crate::graphics::image::DecodedImage;
use crate::runtime::event::WindowConfig;

/// Người dùng kéo và đổi cỡ được cửa sổ. Di động phủ màn hình; trên web cỡ canvas là việc của trang (winit sẽ ghi `min-width`
/// lên canvas).
const DESKTOP: bool = !MOBILE && !cfg!(target_arch = "wasm32");

/// Áp `config` (trừ tiêu đề) lên `attributes`.
pub(super) fn apply(
    attributes: WindowAttributes,
    config: &WindowConfig,
) -> Result<WindowAttributes, Error> {
    let mut attributes = attributes;
    let min = config.min_size.filter(|_| DESKTOP);
    if let Some(size) = initial_size(config.size, min, MOBILE) {
        attributes = attributes.with_inner_size(size);
    }
    if let Some(min) = min {
        attributes = attributes.with_min_inner_size(logical(min));
    }
    if DESKTOP && !config.resizable {
        // Trên Windows `with_resizable(false)` chỉ bỏ viền kéo: nút phóng to và nhấp đúp thanh tiêu đề vẫn đổi cỡ.
        attributes = attributes
            .with_resizable(false)
            .with_enabled_buttons(WindowButtons::all() - WindowButtons::MAXIMIZE);
    }
    if DESKTOP && let Some(image) = &config.icon {
        attributes = with_icon(attributes, icon(image)?);
    }
    #[cfg(target_os = "linux")]
    if let Some(id) = &config.app_id {
        // winit dùng chung một chỗ chứa cho Wayland (`app_id`) và X11 (`WM_CLASS`).
        use winit::platform::wayland::WindowAttributesExtWayland;
        attributes = attributes.with_name(id, id);
    }
    Ok(frame_attributes(attributes, config.frame))
}

/// Ảnh đã qua `WindowConfig::check`, nên chỉ còn lỗi của hệ thống.
fn icon(image: &DecodedImage) -> Result<Icon, Error> {
    Icon::from_rgba(image.rgba().to_vec(), image.width(), image.height())
        .map_err(|e| Error::Window(format!("window icon: {e}")))
}

/// winit chỉ đặt biểu tượng ở thanh tiêu đề; thanh tác vụ và Alt+Tab của Windows dùng một biểu tượng riêng.
#[cfg(windows)]
fn with_icon(attributes: WindowAttributes, icon: Icon) -> WindowAttributes {
    use winit::platform::windows::WindowAttributesExtWindows;
    attributes
        .with_window_icon(Some(icon.clone()))
        .with_taskbar_icon(Some(icon))
}

#[cfg(not(windows))]
fn with_icon(attributes: WindowAttributes, icon: Icon) -> WindowAttributes {
    attributes.with_window_icon(Some(icon))
}

fn logical(size: Size) -> LogicalSize<f64> {
    LogicalSize::new(f64::from(size.width), f64::from(size.height))
}

/// Cỡ xin hệ điều hành khi mở cửa sổ. `fills_screen` (di động): không xin, cửa sổ phủ màn hình; iOS sẽ mở cửa sổ đúng cỡ
/// được xin, nhỏ hơn màn hình. Không nhỏ hơn `min`: winit trên Wayland không tự nâng lên.
fn initial_size(size: Size, min: Option<Size>, fills_screen: bool) -> Option<LogicalSize<f64>> {
    let min = min.unwrap_or_default();
    let size = Size::new(size.width.max(min.width), size.height.max(min.height));
    (!fills_screen).then(|| logical(size))
}

#[cfg(test)]
mod tests {
    use winit::window::Window;

    use super::*;
    use crate::platform::{App, Context, PlatformEvent, WindowFrame, run};

    const SIZE: Size = Size::new(800.0, 600.0);

    fn config() -> WindowConfig {
        WindowConfig::new("t", SIZE)
    }

    #[test]
    fn a_mobile_window_does_not_ask_for_a_size() {
        assert_eq!(initial_size(SIZE, None, true), None);
        assert_eq!(initial_size(SIZE, Some(SIZE), true), None);
        assert_eq!(initial_size(SIZE, None, false), Some(logical(SIZE)));
    }

    /// winit trên Wayland không tự nâng cỡ mở lên cỡ nhỏ nhất.
    #[test]
    fn the_window_opens_at_least_at_its_minimum() {
        for (min, open) in [
            ((400.0, 300.0), (800.0, 600.0)),
            ((900.0, 300.0), (900.0, 600.0)),
            ((400.0, 700.0), (800.0, 700.0)),
            ((0.0, 0.0), (800.0, 600.0)),
        ] {
            let min = Size::new(min.0, min.1);
            assert_eq!(
                initial_size(SIZE, Some(min), false),
                Some(LogicalSize::new(open.0, open.1)),
                "{min:?}"
            );
        }
    }

    #[test]
    fn the_options_reach_the_window_with_both_frames() {
        for frame in [WindowFrame::System, WindowFrame::Custom] {
            let open = |config: WindowConfig| {
                apply(Window::default_attributes(), &config.with_frame(frame)).unwrap()
            };
            let plain = open(config());
            assert_eq!(plain.min_inner_size, None, "{frame:?}");
            assert!(plain.resizable, "{frame:?}");
            assert_eq!(plain.enabled_buttons, WindowButtons::all(), "{frame:?}");

            let min = Size::new(320.0, 240.0);
            let limited = open(config().with_min_size(min).with_resizable(false));
            assert_eq!(limited.min_inner_size, Some(logical(min).into()));
            assert_eq!(limited.inner_size, Some(logical(SIZE).into()));
            assert!(!limited.resizable, "{frame:?}");
            assert_eq!(
                limited.enabled_buttons,
                WindowButtons::all() - WindowButtons::MAXIMIZE,
                "{frame:?}"
            );
        }
    }

    fn icon(width: u32, height: u32) -> DecodedImage {
        let bytes = width as usize * height as usize * 4;
        DecodedImage::from_rgba8(width, height, vec![0x80; bytes]).unwrap()
    }

    #[test]
    fn the_icon_reaches_the_window_with_both_frames() {
        for frame in [WindowFrame::System, WindowFrame::Custom] {
            let open = |config: WindowConfig| {
                apply(Window::default_attributes(), &config.with_frame(frame)).unwrap()
            };
            assert!(open(config()).window_icon.is_none(), "{frame:?}");
            for edge in [16, 33, 256] {
                let opened = open(config().with_icon(icon(edge, edge)));
                assert!(opened.window_icon.is_some(), "{frame:?} {edge}");
            }
        }
    }

    #[test]
    fn a_bad_icon_is_refused_before_the_event_loop() {
        for (width, height) in [(1, 1), (15, 15), (257, 257), (32, 16), (16, 256)] {
            assert!(
                refused(config().with_icon(icon(width, height))),
                "{width}x{height}"
            );
        }
    }

    #[test]
    fn only_desktop_file_names_are_accepted_as_app_id() {
        let longest = "a".repeat(255);
        for good in ["viewer", "org.example.Viewer", "_a-1.B_2", &longest] {
            assert_eq!(config().with_app_id(good).check(), Ok(()), "{good}");
        }
        let too_long = "a".repeat(256);
        for bad in [
            "",
            ".",
            "org.",
            ".org",
            "org..app",
            "7zip",
            "org.7zip",
            "Trình xem",
            "a b",
            "a/b",
            "a\0b",
            &too_long,
        ] {
            // Sai thì trả lỗi trước khi tạo vòng lặp, như `refused`.
            let result = run(config().with_app_id(bad), Never);
            assert!(matches!(result, Err(Error::Window(_))), "{bad:?}");
        }
    }

    /// winit không cho đọc lại tên, chỉ có `Debug`.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_app_id_reaches_the_window_with_both_frames() {
        for frame in [WindowFrame::System, WindowFrame::Custom] {
            let open = |config: WindowConfig| {
                let opened = apply(Window::default_attributes(), &config.with_frame(frame));
                format!("{:?}", opened.unwrap())
            };
            assert!(!open(config()).contains("ApplicationName"), "{frame:?}");
            let named = open(config().with_app_id("org.example.App"));
            let name =
                r#"ApplicationName { general: "org.example.App", instance: "org.example.App" }"#;
            assert!(named.contains(name), "{frame:?}: {named}");
        }
    }

    struct Never;

    impl App for Never {
        fn event(&mut self, event: PlatformEvent, _ctx: &mut Context) {
            panic!("cấu hình xấu mà vẫn mở cửa sổ: {event:?}");
        }
    }

    /// `run` với cấu hình xấu. winit chỉ cho tạo vòng lặp ở luồng chính, nên kiểm muộn (sau khi tạo) thì test này panic.
    fn refused(config: WindowConfig) -> bool {
        matches!(run(config, Never), Err(Error::InvalidSize(_)))
    }

    #[test]
    fn a_bad_minimum_is_refused_before_the_event_loop() {
        for bad in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for min in [Size::new(bad, 10.0), Size::new(10.0, bad)] {
                assert!(refused(config().with_min_size(min)), "{min:?}");
            }
        }
        for good in [Size::new(0.0, 0.0), Size::new(1e6, 1.0)] {
            assert_eq!(config().with_min_size(good).check(), Ok(()), "{good:?}");
        }
    }
}
