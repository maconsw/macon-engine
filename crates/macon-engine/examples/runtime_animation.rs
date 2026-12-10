//! E3.3: animation theo thời gian ở chế độ `OnDemand`: mỗi khung hẹn khung kế tiếp, hết thời lượng thì dừng
//! hẹn và cửa sổ đứng yên (0 khung).
//!
//! `cargo run --example runtime_animation`. Đóng cửa sổ để thoát. Chỉ build trên CI; chạy tay trên
//! máy có màn hình là BLOCKED, không phải điều kiện xong E3.
//!
//! - Trong 3 giây đầu: ô vuông chạy ngang, mỗi khung hẹn `request_redraw_after(16 ms)`.
//! - Sau đó không hẹn nữa: số khung/giây in ra phải về 0 (không busy-loop, không thức tỉnh định kỳ).
//! - Mỗi giây in số khung đã vẽ trong giây đó (hẹn một lần mỗi giây bằng `set_timer_after`).

use std::time::{Duration, Instant};

use macon_engine::display_list::{DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};

const FRAME: Duration = Duration::from_millis(16);
const ANIMATE_FOR: Duration = Duration::from_secs(3);
const SIZE: Size = Size::new(640.0, 200.0);

struct RuntimeAnimation {
    start: Option<Instant>,
    frames_this_second: u32,
}

impl RuntimeAnimation {
    fn animating(&self) -> bool {
        self.start.is_some_and(|s| s.elapsed() < ANIMATE_FOR)
    }

    fn scene(&self) -> DisplayList {
        let t = self.start.map_or(0.0, |s| s.elapsed().as_secs_f32());
        let x = (t * 120.0) % (SIZE.width - 40.0);
        let mut list = DisplayList::new();
        list.push_rect(RectPrimitive::new(
            Rect::new(Point::new(x, 80.0), Size::new(40.0, 40.0)),
            Color::rgb(0.95, 0.45, 0.15),
        ));
        list
    }
}

impl App for RuntimeAnimation {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { .. } => {
                if self.start.is_none() {
                    self.start = Some(Instant::now());
                    let _ = ctx.set_timer_after(Duration::from_secs(1));
                }
                ctx.request_redraw();
            }
            PlatformEvent::RedrawRequested => {
                self.frames_this_second += 1;
                ctx.clear(Color::rgb(0.08, 0.08, 0.10));
                ctx.draw(self.scene());
                if self.animating() {
                    let _ = ctx.request_redraw_after(FRAME);
                }
            }
            PlatformEvent::Timer(_) => {
                println!("{} khung trong giây vừa qua", self.frames_this_second);
                self.frames_this_second = 0;
                let _ = ctx.set_timer_after(Duration::from_secs(1));
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    platform::run(
        WindowConfig {
            title: "Macon runtime_animation".into(),
            size: SIZE,
        },
        RuntimeAnimation {
            start: None,
            frames_this_second: 0,
        },
    )
}
