//! Thử MSAA 4 mẫu trên cửa sổ thật (WP-MSAA b7).
//!
//! `cargo run -p macon-engine --example msaa_window -- x4` (mặc định) hoặc `-- off`. Đóng cửa sổ để thoát.
//!
//! Chạy hai lần (`x4` rồi `off`) ở cùng cỡ cửa sổ và so: hình giống nhau (mép bo góc có thể khác rất ít), không
//! mất hình, không sọc, không đen; `x4` giữ thêm bộ nhớ GPU (dòng `gpu_bytes_held`) và `effects_degraded` đứng ở 0.
//! Kéo đổi cỡ vài lần và thu nhỏ rồi mở lại: không treo, stderr không có lỗi của wgpu. Nếu adapter không vẽ được
//! 4 mẫu thì chương trình thoát với lỗi `not supported by the GPU adapter` (kết quả hợp lệ, cần ghi lại).

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::msaa::Msaa;
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};
use macon_engine::text::TextStyle;

struct MsaaApp {
    label: &'static str,
    /// Số khung đã vẽ từ lần đổi cỡ gần nhất.
    frames: u32,
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn scene() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(20.0, 20.0, 160.0, 100.0),
        Color::rgb(0.9, 0.3, 0.3),
    ));
    list.push_rect(
        RectPrimitive::new(rect(200.0, 20.0, 160.0, 100.0), Color::rgb(0.2, 0.7, 0.4))
            .rounded(16.0),
    );
    list.push_rect(
        RectPrimitive::new(rect(380.0, 20.0, 160.0, 100.0), Color::WHITE)
            .rounded(16.0)
            .bordered(4.0, Color::rgb(0.1, 0.3, 0.8)),
    );
    list.push_rect(
        RectPrimitive::new(
            rect(20.0, 140.0, 120.0, 120.0),
            Color::new(1.0, 1.0, 0.0, 0.5),
        )
        .rounded(60.0),
    );
    list.push_text(TextPrimitive::new(
        Point::new(160.0, 150.0),
        "Tiếng Việt: Ặ ữ Đ đ — Nguyễn Thị Ánh Tuyết",
        Color::WHITE,
        TextStyle::new(20.0).with_max_width(120.0),
    ));
    list
}

impl App for MsaaApp {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { .. } => {
                self.frames = 0;
                ctx.request_redraw();
            }
            PlatformEvent::RedrawRequested => {
                ctx.clear(Color::rgb(0.12, 0.12, 0.14));
                ctx.draw(scene());
                self.frames += 1;
                // Số đọc ở đầu khung là của khung trước: in từ khung thứ hai sau mỗi lần đổi cỡ.
                if self.frames == 2 {
                    let stats = ctx.resource_stats();
                    println!(
                        "msaa={} gpu_bytes_held={} effects_degraded={}",
                        self.label, stats.gpu_bytes_held, stats.diagnostics.effects_degraded
                    );
                }
                if self.frames < 2 {
                    ctx.request_redraw();
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    let (label, msaa) = match std::env::args().nth(1).as_deref() {
        None | Some("x4") => ("x4", Msaa::X4),
        Some("off") => ("off", Msaa::Off),
        Some(other) => {
            eprintln!("cách dùng: msaa_window [x4|off] (nhận được `{other}`)");
            std::process::exit(2);
        }
    };
    platform::run(
        WindowConfig::new(format!("Macon MSAA {label}"), Size::new(600.0, 300.0)).with_msaa(msaa),
        MsaaApp { label, frames: 0 },
    )
}
