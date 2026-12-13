//! Kiểm tra constructor và `with_*` của các struct cấu hình công khai, từ NGOÀI crate.
//! Chỉ dùng CPU: không tạo GPU, bộ vẽ hay cửa sổ.

use std::time::Duration;

use macon_engine::ResourceBudget;
use macon_engine::geometry::Size;
use macon_engine::headless::{DEFAULT_MAX_EVENTS, HeadlessConfig, TimeMode};
use macon_engine::offscreen::OffscreenConfig;
use macon_engine::platform::WindowConfig;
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
        .with_max_events(42);
    assert_eq!(config.size, SIZE);
    assert_eq!(config.scale_factor, 2.5);
    assert_eq!(config.time, TimeMode::Virtual);
    assert_eq!(config.duration, Some(Duration::from_millis(1500)));
    assert!(config.prefer_software);
    assert_eq!(config.max_events, 42);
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
const CONST_OFFSCREEN: OffscreenConfig = OffscreenConfig::new().with_prefer_software(true);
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
}
