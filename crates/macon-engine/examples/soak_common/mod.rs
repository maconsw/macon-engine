//! Phần dùng chung của hai example soak (`soak`, `soak_window`): cảnh vẽ, đọc RSS và tham số dòng lệnh.
//! Hai đường (offscreen và cửa sổ) vẽ CÙNG một cảnh để số đo so được với nhau.

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::text::TextStyle;

/// Kích thước khung vẽ (dp).
pub const SIZE: Size = Size::new(1280.0, 800.0);

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Cảnh của khung thứ `frame`: 200 hình, 50 dòng chữ đổi theo khung, 1 viewport.
pub fn scene(frame: u64) -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..200 {
        let (col, row) = ((i % 20) as f32, (i / 20) as f32);
        list.push_rect(
            RectPrimitive::new(
                rect(10.0 + col * 62.0, 10.0 + row * 36.0, 56.0, 30.0),
                Color::rgb(0.3 + 0.02 * (i % 10) as f32, 0.5, 0.8),
            )
            .rounded(6.0)
            .bordered(1.5, Color::WHITE),
        );
    }
    for i in 0..50 {
        list.push_text(TextPrimitive::new(
            Point::new(10.0 + (i % 2) as f32 * 600.0, 400.0 + (i / 2) as f32 * 14.0),
            format!("Tiếng Việt {frame}: Nguyễn Thị Ánh Tuyết ở Hà Nội, dòng {i}"),
            Color::WHITE,
            TextStyle::new(12.0),
        ));
    }
    let mut inner = DisplayList::new();
    for i in 0..100 {
        inner.push_rect(RectPrimitive::new(
            rect((i % 10) as f32 * 20.0, (i / 10) as f32 * 20.0, 16.0, 16.0),
            Color::rgb(0.9, 0.4, 0.2),
        ));
    }
    list.push_viewport(ViewportPrimitive::new(
        rect(900.0, 20.0, 360.0, 300.0),
        Color::BLACK,
        inner,
    ));
    list
}

/// RSS hiện tại của tiến trình (MiB).
#[cfg(windows)]
pub fn rss_mib() -> Option<f64> {
    let pid = std::process::id().to_string();
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let kib: String = text
        .trim()
        .rsplit("\",\"")
        .next()?
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    kib.parse::<f64>().ok().map(|k| k / 1024.0)
}

#[cfg(target_os = "linux")]
pub fn rss_mib() -> Option<f64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kib: f64 = status
        .lines()
        .find(|l| l.starts_with("VmRSS:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()?;
    Some(kib / 1024.0)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn rss_mib() -> Option<f64> {
    None
}

pub fn arg_value<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}
