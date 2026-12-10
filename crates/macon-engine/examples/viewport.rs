//! Viewport nhúng: UI (thanh công cụ, chữ tiếng Việt) bao quanh một viewport có animation riêng.
//!
//! `cargo run --example viewport`                 cửa sổ, vẽ liên tục, in số khung/giây mỗi giây
//! `cargo run --example viewport -- --png ra.png [--software] [--scale 1.5]`  một khung ra PNG
//! Đóng cửa sổ hoặc nhấn Esc để thoát.

use std::time::Instant;

use macon_engine::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::input::{Key, NamedKey};
use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
use macon_engine::platform::{self, App, Context, PlatformEvent, RedrawMode, WindowConfig};
use macon_engine::text::{TextStyle, TextSystem};

const WINDOW: Size = Size::new(640.0, 400.0);
const VIEWPORT: Rect = Rect::new(Point::new(20.0, 64.0), Size::new(600.0, 316.0));

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Nội dung viewport tại thời điểm `t` giây: ba hình bo góc chuyển động + nhãn.
fn viewport_content(t: f32, frame: u32) -> DisplayList {
    let mut list = DisplayList::new();
    let colors = [
        Color::rgb(0.95, 0.45, 0.35),
        Color::rgb(0.35, 0.80, 0.55),
        Color::rgb(0.45, 0.60, 0.95),
    ];
    for (i, color) in colors.into_iter().enumerate() {
        let phase = t * 1.5 + i as f32 * 2.1;
        let x = 40.0 + (phase.sin() * 0.5 + 0.5) * 420.0;
        let y = 60.0 + i as f32 * 70.0;
        list.push_rect(
            RectPrimitive::new(rect(x, y, 100.0, 50.0), color)
                .rounded(14.0)
                .bordered(3.0, Color::WHITE),
        );
    }
    list.push_text(TextPrimitive::new(
        Point::new(12.0, 10.0),
        format!("Viewport · khung {frame}"),
        Color::WHITE,
        TextStyle::new(18.0),
    ));
    list
}

/// Toàn bộ UI: nền, thanh công cụ, chữ, viewport.
fn scene(t: f32, frame: u32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(0.0, 0.0, 640.0, 48.0),
        Color::rgb(0.18, 0.20, 0.26),
    ));
    list.push_text(TextPrimitive::new(
        Point::new(20.0, 12.0),
        "Macon · Viewport nhúng — Tiếng Việt: Ặ ữ Đ đ",
        Color::WHITE,
        TextStyle::new(20.0),
    ));
    list.push_viewport(ViewportPrimitive::new(
        VIEWPORT,
        Color::rgb(0.07, 0.08, 0.11),
        viewport_content(t, frame),
    ));
    // Viền UI vẽ sau viewport, nằm trên cạnh của nó.
    list.push_rect(
        RectPrimitive::new(
            rect(
                VIEWPORT.origin.x - 2.0,
                VIEWPORT.origin.y - 2.0,
                VIEWPORT.size.width + 4.0,
                VIEWPORT.size.height + 4.0,
            ),
            Color::new(0.0, 0.0, 0.0, 0.0),
        )
        .bordered(2.0, Color::rgb(0.55, 0.60, 0.70)),
    );
    list
}

const BACKGROUND: Color = Color::rgb(0.12, 0.13, 0.17);

struct ViewportApp {
    started: Instant,
    frame: u32,
    frames_this_second: u32,
    last_report: Instant,
}

impl App for ViewportApp {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => ctx.exit(),
            PlatformEvent::Key {
                key: Key::Named(NamedKey::Escape),
                ..
            } => ctx.exit(),
            PlatformEvent::Resized { .. } => {
                ctx.set_redraw_mode(RedrawMode::Continuous);
                ctx.request_redraw();
            }
            PlatformEvent::RedrawRequested => {
                self.frame += 1;
                self.frames_this_second += 1;
                if self.last_report.elapsed().as_secs() >= 1 {
                    println!("{} khung/giây", self.frames_this_second);
                    self.frames_this_second = 0;
                    self.last_report = Instant::now();
                }
                ctx.clear(BACKGROUND);
                ctx.draw(scene(self.started.elapsed().as_secs_f32(), self.frame));
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), macon_engine::Error> {
    let mut args = std::env::args().skip(1);
    let (mut png, mut software, mut scale) = (None, false, 1.0_f32);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--png" => png = args.next(),
            "--software" => software = true,
            "--scale" => scale = args.next().and_then(|v| v.parse().ok()).unwrap_or(1.0),
            other => eprintln!("bỏ qua đối số: {other}"),
        }
    }
    if let Some(path) = png {
        let mut renderer = OffscreenRenderer::new(OffscreenConfig {
            prefer_software: software,
        })?;
        let mut text = TextSystem::new()?;
        let image = renderer.render(&scene(0.35, 1), WINDOW, scale, BACKGROUND, Some(&mut text))?;
        image.write_png(&path)?;
        println!(
            "{path} ({}x{}, adapter: {})",
            image.width,
            image.height,
            renderer.adapter_name()
        );
        return Ok(());
    }
    let now = Instant::now();
    platform::run(
        WindowConfig {
            title: "Macon viewport".into(),
            size: WINDOW,
        },
        ViewportApp {
            started: now,
            frame: 0,
            frames_this_second: 0,
            last_report: now,
        },
    )
}
