//! Cảnh động đơn giản chạy được cả trong trình duyệt (WebGPU, `wasm32`) lẫn trong cửa sổ native.
//!
//! Native: `cargo run -p macon-engine --example web_canvas`. Web: các lệnh dựng trang ở `changes/WP-WEB.md` mục 4; trang là
//! `index.html` cạnh tệp này. Nhấn chuột (hay chạm) vào canvas để đổi màu nền.

use std::time::Duration;

use macon_engine::display_list::{DisplayList, RectPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::effect::BoxShadow;
use macon_engine::graphics::gradient::{GradientStop, LinearGradient, Spread};
use macon_engine::input::ButtonState;
use macon_engine::platform::{App, Context, PlatformEvent, RedrawMode, WindowConfig};
use macon_engine::time::Instant;

const SIZE: Size = Size::new(640.0, 360.0);
const BACKGROUNDS: [Color; 2] = [Color::rgb(0.02, 0.02, 0.04), Color::rgb(0.75, 0.8, 0.9)];
/// Thời gian quả bóng đi hết một lượt qua lại.
const PERIOD: Duration = Duration::from_secs(4);

struct WebCanvas {
    start: Option<Instant>,
    size: Size,
    background: usize,
}

impl WebCanvas {
    /// Vị trí của bóng trên đường đi, từ 0 tới 1 rồi quay lại.
    fn travel(&self) -> f32 {
        let elapsed = self.start.map_or(Duration::ZERO, |start| start.elapsed());
        let phase = elapsed.as_secs_f32() / PERIOD.as_secs_f32();
        (1.0 - (phase * std::f32::consts::TAU).cos()) / 2.0
    }

    fn scene(&self) -> Result<DisplayList, macon_engine::Error> {
        let mut list = DisplayList::new();
        let (width, height) = (self.size.width, self.size.height);
        let card = Rect::new(
            Point::new(width * 0.1, height * 0.15),
            Size::new(width * 0.8, height * 0.45),
        );
        let (from, to) = (Color::rgb(0.1, 0.25, 0.9), Color::rgb(0.8, 0.1, 0.45));
        let stop = |offset, color| GradientStop { offset, color };
        let gradient = LinearGradient::new(
            card.origin,
            Point::new(card.origin.x + card.size.width, card.origin.y),
            vec![stop(0.0, from), stop(1.0, to)],
            Spread::Clamp,
        )?;
        let shadow = BoxShadow::css(0.0, 8.0, 24.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.5));
        list.push_rect(
            RectPrimitive::new(card, from)
                .rounded(20.0)
                .with_paint(gradient)
                .with_shadow(shadow),
        );
        let ball = 48.0;
        let x = card.origin.x + (card.size.width - ball) * self.travel();
        let rect = Rect::new(Point::new(x, height * 0.72), Size::new(ball, ball));
        let color = Color::rgb(1.0, 0.55, 0.05);
        list.push_rect(RectPrimitive::new(rect, color).rounded(ball / 2.0));
        Ok(list)
    }
}

impl App for WebCanvas {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Resized { size, .. } => {
                self.size = size;
                if self.start.is_none() {
                    self.start = Some(Instant::now());
                    ctx.set_redraw_mode(RedrawMode::Continuous);
                }
                ctx.request_redraw();
            }
            PlatformEvent::PointerButton {
                state: ButtonState::Pressed,
                ..
            } => self.background = (self.background + 1) % BACKGROUNDS.len(),
            PlatformEvent::RedrawRequested => {
                ctx.clear(BACKGROUNDS[self.background]);
                // Canvas còn cỡ 0 (trang chưa dàn xong) thì gradient suy biến: chỉ xoá nền.
                if let Ok(list) = self.scene() {
                    ctx.draw(list);
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    let app = WebCanvas {
        start: None,
        size: SIZE,
        background: 0,
    };
    let config = WindowConfig::new("Macon web_canvas", SIZE);
    #[cfg(target_arch = "wasm32")]
    return macon_engine::platform::run_on_canvas("macon", config, app);
    #[cfg(not(target_arch = "wasm32"))]
    macon_engine::platform::run(config, app)
}
