//! Cửa sổ không khung: ứng dụng tự vẽ thanh tiêu đề và ba nút bằng API công khai (`WindowFrame::Custom`,
//! `Context::window_command`, `PlatformEvent::MaximizedChanged`).
//!
//! `cargo run -p macon-engine --example custom_frame` (`-- --system` để so với khung của hệ điều hành). Cần màn hình;
//! CI chỉ biên dịch.
//!
//! - Nhấn trái vào thanh rồi rê quá 4 dp: kéo cửa sổ. Nhấp đúp: phóng to/khôi phục. Nhả nút phải: menu hệ thống.
//! - Ba nút bên phải: thu nhỏ, phóng to/khôi phục, đóng. macOS giữ ba nút gốc, ví dụ chỉ chừa chỗ bên trái.
//! - Mép cửa sổ: engine tự đổi con trỏ và đổi cỡ trong dải 4 dp. Thanh cuộn giả ở mép phải chừa đúng 4 dp nên vẫn
//!   kéo được.
//! - Phím E, M: sau 5 giây hẹn giờ gọi `exit` (E) hoặc xin menu hệ thống (M), console đếm từng giây. Trong lúc đếm hãy mở
//!   menu hoặc giữ chuột kéo cửa sổ, để kiểm hai việc đó khi Windows chạy vòng lặp riêng (issue #330).
//! - Tuỳ chọn cửa sổ: cỡ nhỏ nhất 480 x 240 dp, biểu tượng là hình tròn cam trên nền trong suốt. `-- --fixed` mở cửa sổ không đổi
//!   cỡ được (dùng chung được với `--system`). Theme của hệ thống được in lúc mở và mỗi khi đổi; ví dụ không đổi màu theo.
//! - Mọi sự kiện chuột (trừ di chuyển), phóng to và focus được in ra console để kiểm nhấn/nhả luôn đủ cặp.

use std::time::Duration;

use macon_engine::display_list::{DisplayList, PathPrimitive, RectPrimitive, TextPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::image::DecodedImage;
use macon_engine::graphics::path::{PathBuilder, StrokeStyle};
use macon_engine::input::{ButtonState, CursorIcon, Key, PointerButton};
use macon_engine::platform::{
    self, App, Context, PlatformEvent, WindowCommand, WindowConfig, WindowFrame,
};
use macon_engine::text::TextStyle;
use macon_engine::time::Instant;

const BAR: f32 = 36.0;
const BUTTON: f32 = 46.0;
/// Rê quá quãng này (dp) mới bắt đầu kéo, để nhấp đúp không bị hỏng.
const DRAG_START: f32 = 4.0;
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
/// Dải đổi cỡ của engine (dp): không đặt thứ gì cần bấm trong đó.
const EDGE: f32 = 4.0;
const THUMB: Size = Size::new(6.0, 80.0);
/// Số giây từ lúc nhấn E hoặc M tới lúc hẹn giờ làm việc đó.
const COUNTDOWN: u32 = 5;
const SECOND: Duration = Duration::from_secs(1);
/// macOS giữ ba nút gốc ở bên trái.
const NATIVE_BUTTONS: bool = cfg!(target_os = "macos");

#[derive(Debug, Clone, Copy, PartialEq)]
enum Target {
    Minimize,
    Maximize,
    Close,
    /// Vùng trống của thanh tiêu đề.
    Bar,
    /// Thanh cuộn giả.
    Thumb,
}

/// Việc mà hẹn giờ làm khi đếm xong.
#[derive(Debug, Clone, Copy)]
enum Later {
    Exit,
    Menu,
}

#[derive(Default)]
struct CustomFrame {
    size: Size,
    maximized: bool,
    focused: bool,
    hover: Option<Target>,
    /// Nút trái đang giữ: đích và vị trí lúc nhấn.
    press: Option<(Target, Point)>,
    /// Lần nhấn trước vào vùng trống, để nhận nhấp đúp.
    last_click: Option<Instant>,
    right_press: bool,
    scroll: f32,
    /// Việc đang chờ hẹn giờ và số giây còn lại.
    later: Option<(Later, u32)>,
}

impl CustomFrame {
    fn button(&self, target: Target) -> Rect {
        let from_right = match target {
            Target::Minimize => 3.0,
            Target::Maximize => 2.0,
            _ => 1.0,
        };
        Rect::new(
            Point::new(self.size.width - from_right * BUTTON, 0.0),
            Size::new(BUTTON, BAR),
        )
    }

    fn thumb(&self) -> Rect {
        let x = self.size.width - EDGE - THUMB.width;
        Rect::new(Point::new(x, BAR + 8.0 + self.scroll), THUMB)
    }

    fn hit(&self, at: Point) -> Option<Target> {
        if !NATIVE_BUTTONS {
            for target in [Target::Minimize, Target::Maximize, Target::Close] {
                if self.button(target).contains(at) {
                    return Some(target);
                }
            }
        }
        if at.y < BAR {
            Some(Target::Bar)
        } else if self.thumb().contains(at) {
            Some(Target::Thumb)
        } else {
            None
        }
    }

    fn moved(&mut self, at: Point, ctx: &mut Context) {
        match self.press {
            Some((Target::Bar, start)) => {
                if (at.x - start.x).hypot(at.y - start.y) > DRAG_START {
                    // Kéo cắt chuỗi nhấp: kéo ngắn rồi bấm lại không thành nhấp đúp.
                    self.last_click = None;
                    ctx.window_command(WindowCommand::Drag);
                }
            }
            Some((Target::Thumb, start)) => {
                let room = (self.size.height - BAR - 16.0 - THUMB.height).max(0.0);
                self.scroll = (self.scroll + at.y - start.y).clamp(0.0, room);
                self.press = Some((Target::Thumb, at));
                ctx.request_redraw();
            }
            _ => {}
        }
        self.set_hover(self.hit(at), ctx);
    }

    fn set_hover(&mut self, hover: Option<Target>, ctx: &mut Context) {
        if self.hover != hover {
            self.hover = hover;
            ctx.set_cursor(match hover {
                Some(Target::Thumb) => CursorIcon::Pointer,
                _ => CursorIcon::Default,
            });
            ctx.request_redraw();
        }
    }

    fn left(&mut self, state: ButtonState, at: Point, ctx: &mut Context) {
        let hit = self.hit(at);
        if state == ButtonState::Pressed {
            self.press = hit.map(|target| (target, at));
            if hit == Some(Target::Bar) {
                let now = Instant::now();
                let double = self
                    .last_click
                    .take()
                    .is_some_and(|last| now.saturating_duration_since(last) < DOUBLE_CLICK);
                if double {
                    self.press = None;
                    ctx.window_command(WindowCommand::ToggleMaximize);
                } else {
                    self.last_click = Some(now);
                }
            }
        } else if let Some((target, _)) = self.press.take()
            && hit == Some(target)
        {
            match target {
                Target::Minimize => ctx.window_command(WindowCommand::Minimize),
                Target::Maximize => ctx.window_command(WindowCommand::ToggleMaximize),
                Target::Close => self.close(ctx),
                Target::Bar | Target::Thumb => {}
            }
        }
        ctx.request_redraw();
    }

    /// Nút đóng và `CloseRequested` (Alt+F4, menu hệ thống) đi chung một đường: hỏi lưu thì hỏi ở đây.
    fn close(&self, ctx: &mut Context) {
        println!("đóng");
        ctx.exit();
    }

    /// Bắt đầu đếm; đang đếm việc khác thì bỏ qua.
    fn start(&mut self, later: Later, ctx: &mut Context) {
        if self.later.is_none() {
            self.count(later, COUNTDOWN, ctx);
        }
    }

    fn count(&mut self, later: Later, seconds: u32, ctx: &mut Context) {
        println!("{later:?} sau {seconds} giây");
        match ctx.set_timer_after(SECOND) {
            Ok(_) => self.later = Some((later, seconds)),
            Err(error) => eprintln!("không đặt được hẹn giờ: {error}"),
        }
    }

    fn tick(&mut self, ctx: &mut Context) {
        match self.later.take() {
            Some((later, seconds)) if seconds > 1 => self.count(later, seconds - 1, ctx),
            Some((Later::Exit, _)) => {
                println!("hẹn giờ gọi exit");
                ctx.exit();
            }
            Some((Later::Menu, _)) => {
                println!("hẹn giờ gọi show_menu");
                // Giữa cửa sổ, để phân biệt với menu Alt+Space ở góc trên trái.
                let center = Point::new(self.size.width / 2.0, self.size.height / 2.0);
                ctx.window_command(WindowCommand::show_menu(center));
            }
            None => {}
        }
    }

    fn draw(&self) -> Result<DisplayList, macon_engine::Error> {
        let mut list = DisplayList::new();
        let bar = Rect::new(Point::default(), Size::new(self.size.width, BAR));
        list.push_rect(RectPrimitive::new(bar, Color::rgb(0.05, 0.07, 0.11)));
        let ink = if self.focused {
            Color::WHITE
        } else {
            Color::rgb(0.35, 0.35, 0.38)
        };
        let left = if NATIVE_BUTTONS { 78.0 } else { 12.0 };
        let style = TextStyle::new(13.0);
        let title = "Macon custom_frame: thanh tiêu đề tự vẽ";
        list.push_text(TextPrimitive::new(
            Point::new(left, 10.0),
            title,
            ink,
            style,
        ));
        let help = "Kéo thanh, nhấp đúp, nhấp phải; kéo mép để đổi cỡ; kéo thanh cuộn ở mép phải; E, M: xem console.";
        list.push_text(TextPrimitive::new(
            Point::new(16.0, BAR + 20.0),
            help,
            Color::WHITE,
            style,
        ));
        list.push_rect(RectPrimitive::new(self.thumb(), Color::rgb(0.30, 0.34, 0.42)).rounded(3.0));
        if !NATIVE_BUTTONS {
            for target in [Target::Minimize, Target::Maximize, Target::Close] {
                self.draw_button(target, ink, &mut list)?;
            }
        }
        Ok(list)
    }

    fn draw_button(
        &self,
        target: Target,
        ink: Color,
        list: &mut DisplayList,
    ) -> Result<(), macon_engine::Error> {
        let rect = self.button(target);
        if self.hover == Some(target) {
            let fill = if target == Target::Close {
                Color::rgb(0.70, 0.05, 0.05)
            } else {
                Color::rgb(0.14, 0.17, 0.24)
            };
            list.push_rect(RectPrimitive::new(rect, fill));
        }
        // Biểu tượng 10 dp ở giữa nút.
        let x = (rect.origin.x + (BUTTON - 10.0) / 2.0).round();
        let y = (BAR - 10.0) / 2.0;
        let square = |x: f32, y: f32, side: f32| {
            let rect = Rect::new(Point::new(x, y), Size::new(side, side));
            RectPrimitive::new(rect, Color::new(0.0, 0.0, 0.0, 0.0)).bordered(1.0, ink)
        };
        match target {
            Target::Minimize => list.push_rect(RectPrimitive::new(
                Rect::new(Point::new(x, y + 5.0), Size::new(10.0, 1.0)),
                ink,
            )),
            Target::Maximize if self.maximized => {
                list.push_rect(square(x + 2.0, y, 8.0));
                list.push_rect(square(x, y + 2.0, 8.0));
            }
            Target::Maximize => list.push_rect(square(x, y, 10.0)),
            _ => {
                let mut cross = PathBuilder::new();
                cross
                    .move_to(Point::new(x, y))
                    .line_to(Point::new(x + 10.0, y + 10.0))
                    .move_to(Point::new(x + 10.0, y))
                    .line_to(Point::new(x, y + 10.0));
                let stroke = StrokeStyle::new(1.0)?;
                list.push_path(PathPrimitive::stroke(cross.finish()?, stroke, ink));
            }
        }
        Ok(())
    }
}

impl App for CustomFrame {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => self.close(ctx),
            PlatformEvent::Resized { size, .. } => {
                if self.size == Size::default() {
                    println!("Theme lúc mở: {:?}", ctx.system_theme());
                }
                println!("Resized({} x {})", size.width, size.height);
                self.size = size;
                ctx.request_redraw();
            }
            PlatformEvent::SystemThemeChanged { theme } => {
                println!("SystemThemeChanged({theme:?})")
            }
            PlatformEvent::MaximizedChanged(maximized) => {
                println!("MaximizedChanged({maximized})");
                self.maximized = maximized;
                ctx.request_redraw();
            }
            PlatformEvent::FocusChanged(focused) => {
                println!("FocusChanged({focused})");
                self.focused = focused;
                ctx.request_redraw();
            }
            PlatformEvent::PointerMoved { position } => self.moved(position, ctx),
            PlatformEvent::PointerLeft => {
                println!("PointerLeft");
                self.set_hover(None, ctx);
            }
            PlatformEvent::PointerButton {
                button,
                state,
                position,
            } => {
                println!("{button:?} {state:?} ({}, {})", position.x, position.y);
                match button {
                    PointerButton::Primary => self.left(state, position, ctx),
                    PointerButton::Secondary => {
                        let on_bar = self.hit(position) == Some(Target::Bar);
                        // Mở menu ở lần NHẢ: mở lúc nhấn thì menu giữ chuột và lần nhả bị mất.
                        if state == ButtonState::Released && on_bar && self.right_press {
                            ctx.window_command(WindowCommand::show_menu(position));
                        }
                        self.right_press = on_bar && state == ButtonState::Pressed;
                    }
                    _ => {}
                }
            }
            PlatformEvent::Key {
                key: Key::Character(key),
                state: ButtonState::Pressed,
                ..
            } => match key.to_lowercase().as_str() {
                "e" => self.start(Later::Exit, ctx),
                "m" => self.start(Later::Menu, ctx),
                _ => {}
            },
            PlatformEvent::Timer(_) => self.tick(ctx),
            PlatformEvent::RedrawRequested => {
                ctx.clear(Color::rgb(0.02, 0.03, 0.05));
                match self.draw() {
                    Ok(list) => ctx.draw(list),
                    Err(error) => eprintln!("không dựng được khung: {error}"),
                }
            }
            _ => {}
        }
    }
}

/// Hình tròn cam trên nền trong suốt.
fn icon() -> Result<DecodedImage, macon_engine::Error> {
    const EDGE: u32 = 64;
    let mut rgba = Vec::new();
    for y in 0..EDGE {
        for x in 0..EDGE {
            let inside =
                (2 * x + 1).abs_diff(EDGE).pow(2) + (2 * y + 1).abs_diff(EDGE).pow(2) < EDGE.pow(2);
            rgba.extend([0xf2, 0x8c, 0x28, if inside { 0xff } else { 0 }]);
        }
    }
    DecodedImage::from_rgba8(EDGE, EDGE, rgba)
}

fn main() -> Result<(), macon_engine::Error> {
    let has = |flag: &str| std::env::args().any(|arg| arg == flag);
    let frame = if has("--system") {
        WindowFrame::System
    } else {
        WindowFrame::Custom
    };
    platform::run(
        WindowConfig::new("Macon custom_frame", Size::new(760.0, 420.0))
            .with_frame(frame)
            .with_min_size(Size::new(480.0, 240.0))
            .with_resizable(!has("--fixed"))
            .with_icon(icon()?),
        CustomFrame::default(),
    )
}
