//! Kiểm tra constructor và `with_*` của các struct cấu hình công khai, từ NGOÀI crate.
//! Chỉ dùng CPU: không tạo GPU, bộ vẽ hay cửa sổ.

use std::time::Duration;

use macon_engine::ResourceBudget;
use macon_engine::geometry::{Point, Size};
use macon_engine::graphics::msaa::Msaa;
use macon_engine::headless::{DEFAULT_MAX_EVENTS, HeadlessConfig, TimeMode};
use macon_engine::input::PhysicalKey;
use macon_engine::offscreen::OffscreenConfig;
use macon_engine::platform::{WindowCommand, WindowConfig, WindowFrame};
use macon_engine::profile::ProfileLevel;

const SIZE: Size = Size::new(320.0, 200.0);

#[test]
fn offscreen_config_new_is_default_hardware() {
    let config = OffscreenConfig::new();
    assert!(!config.prefer_software);
    assert_eq!(
        config.prefer_software,
        OffscreenConfig::default().prefer_software
    );
    assert_eq!(config, OffscreenConfig::default());
}

#[test]
fn offscreen_config_with_prefer_software() {
    let config = OffscreenConfig::new().with_prefer_software(true);
    assert!(config.prefer_software);
    assert!(!config.with_prefer_software(false).prefer_software);
}

#[test]
fn offscreen_config_with_profile_level() {
    assert_eq!(OffscreenConfig::new().profile_level, ProfileLevel::Counters);
    assert_eq!(ProfileLevel::default(), ProfileLevel::Counters);
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_profile_level(ProfileLevel::GpuTimings);
    assert_eq!(config.profile_level, ProfileLevel::GpuTimings);
    assert!(config.prefer_software, "setter khác giữ nguyên");
    assert_eq!(
        config.with_profile_level(ProfileLevel::Off).profile_level,
        ProfileLevel::Off
    );
}

/// WP-MSAA 3.1: không chọn gì thì không có MSAA, ở mọi cấu hình bộ vẽ.
#[test]
fn msaa_defaults_to_off() {
    assert_eq!(Msaa::default(), Msaa::Off);
    assert_eq!(OffscreenConfig::new().msaa, Msaa::Off);
    assert_eq!(OffscreenConfig::default().msaa, Msaa::Off);
    assert_eq!(HeadlessConfig::new(SIZE).msaa, Msaa::Off);
    assert_eq!(WindowConfig::new("t", SIZE).msaa, Msaa::Off);
}

#[test]
fn offscreen_config_with_msaa() {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_msaa(Msaa::X4);
    assert_eq!(config.msaa, Msaa::X4);
    assert!(config.prefer_software, "setter khác giữ nguyên");
    assert_eq!(
        config.with_msaa(Msaa::Off),
        OffscreenConfig::new().with_prefer_software(true)
    );
}

/// `Msaa` là `#[non_exhaustive]`: từ NGOÀI crate, `_` luôn tới được dù đã liệt kê đủ biến thể. Bỏ thuộc tính đó thì tệp
/// này không biên dịch được (như `classify` của `PhysicalKey`).
#[deny(unreachable_patterns)]
fn msaa_name(msaa: Msaa) -> &'static str {
    match msaa {
        Msaa::Off => "off",
        Msaa::X4 => "x4",
        _ => "future",
    }
}

#[test]
fn msaa_has_two_named_levels() {
    assert_eq!([msaa_name(Msaa::Off), msaa_name(Msaa::X4)], ["off", "x4"]);
}

#[test]
fn headless_config_new_keeps_defaults() {
    let config = HeadlessConfig::new(SIZE);
    assert_eq!(config.size, SIZE);
    assert_eq!(config.scale_factor, 1.0);
    assert_eq!(config.time, TimeMode::Real);
    assert_eq!(config.duration, None);
    assert!(!config.prefer_software);
    assert_eq!(config.max_events, DEFAULT_MAX_EVENTS);
}

#[test]
fn headless_config_with_setters_assign_each_field() {
    let config = HeadlessConfig::new(SIZE)
        .with_scale_factor(2.5)
        .with_time(TimeMode::Virtual)
        .with_duration(Some(Duration::from_millis(1500)))
        .with_prefer_software(true)
        .with_max_events(42)
        .with_msaa(Msaa::X4);
    assert_eq!(config.size, SIZE);
    assert_eq!(config.scale_factor, 2.5);
    assert_eq!(config.time, TimeMode::Virtual);
    assert_eq!(config.duration, Some(Duration::from_millis(1500)));
    assert!(config.prefer_software);
    assert_eq!(config.max_events, 42);
    assert_eq!(config.msaa, Msaa::X4);
}

/// So từng trường (không dựng literal) để test vẫn biên dịch khi struct thành `#[non_exhaustive]`.
fn assert_same_except(c: &HeadlessConfig, base: &HeadlessConfig, changed: &str) {
    assert_eq!(c.size, base.size);
    if changed != "scale_factor" {
        assert_eq!(c.scale_factor, base.scale_factor);
    }
    if changed != "time" {
        assert_eq!(c.time, base.time);
    }
    if changed != "duration" {
        assert_eq!(c.duration, base.duration);
    }
    if changed != "prefer_software" {
        assert_eq!(c.prefer_software, base.prefer_software);
    }
    if changed != "max_events" {
        assert_eq!(c.max_events, base.max_events);
    }
    if changed != "msaa" {
        assert_eq!(c.msaa, base.msaa);
    }
}

#[test]
fn headless_config_each_setter_changes_only_its_field() {
    let base = HeadlessConfig::new(SIZE);

    let c = base.with_scale_factor(3.0);
    assert_eq!(c.scale_factor, 3.0);
    assert_same_except(&c, &base, "scale_factor");

    let c = base.with_time(TimeMode::Virtual);
    assert_eq!(c.time, TimeMode::Virtual);
    assert_same_except(&c, &base, "time");

    let c = base.with_duration(Some(Duration::from_secs(1)));
    assert_eq!(c.duration, Some(Duration::from_secs(1)));
    assert_same_except(&c, &base, "duration");

    let c = base.with_prefer_software(true);
    assert!(c.prefer_software);
    assert_same_except(&c, &base, "prefer_software");

    let c = base.with_max_events(7);
    assert_eq!(c.max_events, 7);
    assert_same_except(&c, &base, "max_events");

    let c = base.with_msaa(Msaa::X4);
    assert_eq!(c.msaa, Msaa::X4);
    assert_same_except(&c, &base, "msaa");
}

#[test]
fn window_config_new_and_setters() {
    let config = WindowConfig::new("t", SIZE);
    assert_eq!(config.title, "t");
    assert_eq!(config.size, SIZE);

    let owned = WindowConfig::new(String::from("chủ sở hữu"), SIZE);
    assert_eq!(owned.title, "chủ sở hữu");

    let other = Size::new(640.0, 480.0);
    let changed = config.with_title("u").with_size(other);
    assert_eq!(changed.title, "u");
    assert_eq!(changed.size, other);
    assert_eq!(changed.msaa, Msaa::Off, "setter khác không bật MSAA");
    assert_eq!(
        changed.frame,
        WindowFrame::System,
        "mặc định: khung hệ thống"
    );
}

#[test]
fn window_config_with_frame_changes_only_the_frame() {
    let config = WindowConfig::new("t", SIZE).with_frame(WindowFrame::Custom);
    assert_eq!(config.frame, WindowFrame::Custom);
    assert_eq!(config.title, "t");
    assert_eq!(config.size, SIZE);
    assert_eq!(config.msaa, Msaa::Off);
    assert_eq!(WindowFrame::default(), WindowFrame::System);
}

#[test]
fn window_command_show_menu_keeps_the_position() {
    const MENU: WindowCommand = WindowCommand::show_menu(Point::new(12.0, 8.0));
    let WindowCommand::ShowMenu { position, .. } = MENU else {
        panic!("{MENU:?}");
    };
    assert_eq!(position, Point::new(12.0, 8.0));
}

/// WP-MSAA b7 (Q-M11): `with_msaa` chỉ đổi trường `msaa`; đặt lại `Off` thì cấu hình như chưa đặt.
#[test]
fn window_config_with_msaa() {
    let base = WindowConfig::new("t", SIZE).with_size(Size::new(640.0, 480.0));
    let config = base.clone().with_msaa(Msaa::X4);
    assert_eq!(config.msaa, Msaa::X4);
    assert_eq!(
        (config.title.as_str(), config.size),
        ("t", base.size),
        "setter khác giữ nguyên"
    );
    assert_eq!(config.with_msaa(Msaa::Off), base);
}

#[test]
fn resource_budget_new_and_setters() {
    let budget = ResourceBudget::new(10, 20);
    assert_eq!(budget.max_gpu_bytes, 10);
    assert_eq!(budget.max_cpu_bytes, 20);

    let budget = budget.with_max_gpu_bytes(30);
    assert_eq!(budget.max_gpu_bytes, 30);
    assert_eq!(budget.max_cpu_bytes, 20);

    let budget = budget.with_max_cpu_bytes(40);
    assert_eq!(budget.max_gpu_bytes, 30);
    assert_eq!(budget.max_cpu_bytes, 40);
}

#[test]
fn resource_budget_default_is_one_gib_each() {
    let budget = ResourceBudget::default();
    assert_eq!(budget.max_gpu_bytes, 1 << 30);
    assert_eq!(budget.max_cpu_bytes, 1 << 30);
}

/// Bảo vệ hợp đồng `const fn`: các hàm dưới đây phải dùng được trong ngữ cảnh hằng số (nếu ai bỏ
/// `const` thì tệp này không còn biên dịch được).
const CONST_OFFSCREEN: OffscreenConfig = OffscreenConfig::new()
    .with_prefer_software(true)
    .with_msaa(Msaa::X4);
const CONST_BUDGET: ResourceBudget = ResourceBudget::new(1, 2)
    .with_max_gpu_bytes(3)
    .with_max_cpu_bytes(4);

#[test]
fn const_builders_work_in_const_context() {
    // Kiểm ngay lúc biên dịch: giá trị hằng phải đúng.
    const {
        assert!(CONST_OFFSCREEN.prefer_software);
        assert!(CONST_BUDGET.max_gpu_bytes == 3);
        assert!(CONST_BUDGET.max_cpu_bytes == 4);
    }
    assert_eq!(CONST_OFFSCREEN.msaa, Msaa::X4);
}

/// Danh sách MỌI biến thể không mang dữ liệu của `PhysicalKey` (hai biến thể mang mã là `Unnamed` và
/// `Unidentified`). Một nguồn duy nhất cho hằng, tên và `classify` bên dưới.
macro_rules! physical_key_variants {
    ($($variant:ident),* $(,)?) => {
        const UNIT_PHYSICAL_KEYS: &[PhysicalKey] = &[$(PhysicalKey::$variant),*];
        const UNIT_PHYSICAL_NAMES: &[&str] = &[$(stringify!($variant)),*];

        /// Liệt kê đủ biến thể rồi vẫn có `_`: với enum `#[non_exhaustive]` từ NGOÀI crate thì `_`
        /// luôn tới được. Bỏ `#[non_exhaustive]` thì `_` thành mẫu không tới được và
        /// `deny(unreachable_patterns)` làm tệp test này không biên dịch được.
        #[deny(unreachable_patterns)]
        fn classify(key: PhysicalKey) -> &'static str {
            match key {
                $(PhysicalKey::$variant => stringify!($variant),)*
                PhysicalKey::Unnamed(_) => "Unnamed",
                PhysicalKey::Unidentified(_) => "Unidentified",
                _ => "future",
            }
        }
    };
}

physical_key_variants!(
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Backquote,
    Minus,
    Equal,
    BracketLeft,
    BracketRight,
    Backslash,
    Semicolon,
    Quote,
    Comma,
    Period,
    Slash,
    IntlBackslash,
    IntlRo,
    IntlYen,
    Space,
    Enter,
    Tab,
    Backspace,
    Escape,
    CapsLock,
    ContextMenu,
    ShiftLeft,
    ShiftRight,
    ControlLeft,
    ControlRight,
    AltLeft,
    AltRight,
    SuperLeft,
    SuperRight,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    PrintScreen,
    ScrollLock,
    Pause,
    NumLock,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadAdd,
    NumpadSubtract,
    NumpadMultiply,
    NumpadDivide,
    NumpadDecimal,
    NumpadComma,
    NumpadEnter,
    NumpadEqual,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    F21,
    F22,
    F23,
    F24,
);

/// Tên biến thể của `enum PhysicalKey` đọc từ mã nguồn, theo thứ tự khai báo.
fn declared_physical_key_variants() -> Vec<String> {
    let source = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/runtime/input.rs"));
    let start = source
        .find("pub enum PhysicalKey {")
        .expect("không thấy enum PhysicalKey");
    let body = &source[start..];
    let body = &body[..body.find("\n}").expect("enum không đóng")];
    body.lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//") && !line.starts_with('#'))
        .map(|line| {
            let name = line.trim_end_matches(',');
            name.split('(').next().unwrap().to_owned()
        })
        .collect()
}

#[test]
fn physical_key_variant_list_matches_the_declaration() {
    // Danh sách tay phải đủ, nếu không `classify` không còn chứng minh được `#[non_exhaustive]`.
    let mut listed: Vec<String> = UNIT_PHYSICAL_NAMES
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    listed.extend(["Unnamed".to_owned(), "Unidentified".to_owned()]);
    assert_eq!(
        listed,
        declared_physical_key_variants(),
        "thêm/bớt biến thể PhysicalKey: cập nhật `physical_key_variants!`"
    );
}

#[test]
fn physical_key_is_non_exhaustive_for_other_crates() {
    // Việc biên dịch được tệp này đã là bằng chứng (xem `classify`); ở đây kiểm thêm lúc chạy.
    for (key, name) in UNIT_PHYSICAL_KEYS.iter().zip(UNIT_PHYSICAL_NAMES) {
        assert_eq!(classify(*key), *name);
    }
    assert_eq!(classify(PhysicalKey::Unnamed(1)), "Unnamed");
    assert_eq!(classify(PhysicalKey::Unidentified(0)), "Unidentified");
}
