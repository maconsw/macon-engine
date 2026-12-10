//! P1.3 (vòng 5): ngân sách phải chặn TRƯỚC khi cấp phát. File riêng (một tiến trình test chỉ có
//! một test) vì đo working set ĐỈNH của tiến trình, mà đỉnh chỉ tăng nên test khác sẽ làm nhiễu.

mod common;

use macon_engine::display_list::{DisplayList, TextPrimitive};
use macon_engine::geometry::{Color, Point, Size};
use macon_engine::text::{TextStyle, TextSystem};
use macon_engine::{Error, ResourceBudget};

const MIB: u64 = 1 << 20;

/// RAM ĐỈNH của tiến trình này (MiB): Windows qua PowerShell (`PeakWorkingSet64`), Linux qua `VmHWM` trong
/// `/proc/self/status`. `None` nếu không đo được hoặc nền tảng không hỗ trợ.
#[cfg(windows)]
fn peak_ram_mib() -> Option<f64> {
    let script = format!(
        "(Get-Process -Id {}).PeakWorkingSet64 / 1MB",
        std::process::id()
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

#[cfg(target_os = "linux")]
fn peak_ram_mib() -> Option<f64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kib: f64 = status
        .lines()
        .find(|l| l.starts_with("VmHWM:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    Some(kib / 1024.0)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn peak_ram_mib() -> Option<f64> {
    None
}

#[test]
fn a_million_glyphs_over_a_small_budget_never_allocate_past_it() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = common::renderer(true) else {
        return;
    };
    let Ok(mut text) = TextSystem::new() else {
        common::skip_required("no fonts");
        return;
    };
    let (gpu_mib, cpu_mib) = (16, 8);
    r.set_budget(ResourceBudget {
        max_gpu_bytes: gpu_mib * MIB,
        max_cpu_bytes: cpu_mib * MIB,
    });
    // 1.000.000 glyph "W" (cùng khoá cache nên không đụng giới hạn cache; chỉ ngân sách instance).
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        "W".repeat(1_000_000),
        Color::WHITE,
        TextStyle::new(8.0),
    ));
    // Khởi động: nạp font/pipeline để đỉnh nền đã tính.
    let _ = r.render(
        &DisplayList::new(),
        Size::new(64.0, 64.0),
        1.0,
        Color::BLACK,
        Some(&mut text),
    );
    let Some(before) = peak_ram_mib() else {
        common::skip_capability("không đo được RAM đỉnh trên nền tảng này");
        return;
    };
    let result = r.render(
        &list,
        Size::new(64.0, 64.0),
        1.0,
        Color::BLACK,
        Some(&mut text),
    );
    let after = peak_ram_mib().expect("đo được lần đầu thì đo được lần sau");
    eprintln!(
        "RAM đỉnh: {before:.0} → {after:.0} MiB (+{:.0}); ngân sách CPU {cpu_mib} MiB; kết quả {:?}",
        after - before,
        result.as_ref().map(|_| ())
    );
    assert!(
        matches!(result, Err(Error::Budget(_))),
        "{:?}",
        result.map(|_| ())
    );
    // Ngân sách CPU + hằng số cho dàn chữ phần được phép và dữ liệu tạm của hệ điều hành/driver.
    assert!(
        after - before < 64.0,
        "RAM đỉnh tăng {:.0} MiB, vượt ngân sách {cpu_mib} MiB + hằng số",
        after - before
    );
}
