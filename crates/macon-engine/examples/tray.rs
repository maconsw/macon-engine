//! Kiểm tay icon khay (ADR 0024). Cần cờ `tray` và một máy có khay thật; CI chỉ biên dịch.
//!
//! - `cargo run -p macon-engine --features tray --example tray`: tiến trình không cửa sổ. In mọi sự kiện.
//! - thêm `-- --window`: khay và một cửa sổ trong cùng tiến trình; cửa sổ đổi màu liên tục và in số khung mỗi giây.
//!
//! Tooltip đổi mỗi giây. Menu: `Mở` chạy ví dụ `runtime_window` như một tiến trình riêng (biên dịch nó trước bằng
//! `cargo build -p macon-engine --example runtime_window`), `Tạm dừng` đổi dấu và đổi màu icon, `Tooltip dài` thử chỗ cắt,
//! `Thoát` gỡ icon rồi kết thúc.

use std::error::Error;
use std::process::Command;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use macon_engine::geometry::{Color, Size};
use macon_engine::graphics::image::DecodedImage;
use macon_engine::platform::tray::{Tray, TrayConfig, TrayEvent, TrayMenu};
use macon_engine::platform::{self, App, Context, PlatformEvent, RedrawMode, WindowConfig};
use macon_engine::scheduler::Proxy;

const EDGE: u32 = 64;

/// Hình tròn có viền trắng, nền trong suốt: thấy được chỗ sai alpha hay sai thứ tự màu.
fn icon(paused: bool) -> Result<DecodedImage, macon_engine::Error> {
    let fill = if paused {
        [0xe0, 0x8a, 0x1e, 0xff]
    } else {
        [0x2f, 0x6f, 0xed, 0xff]
    };
    let centre = (EDGE as f32 - 1.0) / 2.0;
    let mut rgba = Vec::with_capacity((EDGE * EDGE * 4) as usize);
    for y in 0..EDGE {
        for x in 0..EDGE {
            let distance = (x as f32 - centre).hypot(y as f32 - centre);
            rgba.extend_from_slice(match distance {
                d if d < centre - 6.0 => &fill,
                d if d < centre => &[0xff; 4],
                _ => &[0; 4],
            });
        }
    }
    DecodedImage::from_rgba8(EDGE, EDGE, rgba)
}

fn menu(paused: bool) -> TrayMenu {
    TrayMenu::new()
        .disabled_item("Đang chạy & lắng nghe")
        .separator()
        .item("open", "Mở")
        .check_item("pause", "Tạm_dừng", paused)
        .item("long", "Tooltip dài")
        .separator()
        .item("quit", "Thoát")
}

struct Demo {
    tray: Tray,
    paused: bool,
    long: bool,
    seconds: u32,
}

impl Demo {
    fn new(on_event: impl FnMut(TrayEvent) + Send + 'static) -> Result<Self, Box<dyn Error>> {
        let config = TrayConfig::new("dev.macon.TrayDemo", icon(false)?)
            .with_tooltip("Khay Macon: vừa mở")
            .with_menu(menu(false));
        Ok(Self {
            tray: Tray::new(config, on_event)?,
            paused: false,
            long: false,
            seconds: 0,
        })
    }

    fn tick(&mut self) -> Result<(), Box<dyn Error>> {
        self.seconds += 1;
        let tail = if self.long {
            " ế👨‍👩‍👧".repeat(30)
        } else {
            String::new()
        };
        let text = format!("Khay Macon: chạy được {} giây{tail}", self.seconds);
        Ok(self.tray.set_tooltip(text)?)
    }

    /// `false` khi người dùng chọn thoát.
    fn handle(&mut self, event: TrayEvent) -> Result<bool, Box<dyn Error>> {
        println!("{:>4} s  {event:?}", self.seconds);
        match event {
            TrayEvent::Activated {
                activation_token, ..
            } => open_window(activation_token),
            TrayEvent::MenuItem {
                id,
                activation_token,
                ..
            } => match id.as_str() {
                "open" => open_window(activation_token),
                "pause" => {
                    self.paused = !self.paused;
                    self.tray.set_icon(icon(self.paused)?)?;
                    self.tray.set_menu(menu(self.paused))?;
                }
                "long" => self.long = !self.long,
                "quit" => return Ok(false),
                _ => {}
            },
            _ => {}
        }
        Ok(true)
    }
}

/// Mở ví dụ `runtime_window` nằm cạnh ví dụ này.
fn open_window(activation_token: Option<String>) {
    let program = std::env::current_exe()
        .map(|path| path.with_file_name(format!("runtime_window{}", std::env::consts::EXE_SUFFIX)));
    let result = program.and_then(|program| {
        let mut command = Command::new(program);
        if let Some(token) = activation_token {
            command.env("XDG_ACTIVATION_TOKEN", token);
        }
        command.spawn()
    });
    if let Err(error) = result {
        eprintln!("không mở được runtime_window (đã biên dịch nó chưa?): {error}");
    }
}

fn background() -> Result<(), Box<dyn Error>> {
    let (send, events) = channel();
    let mut demo = Demo::new(move |event| {
        let _ = send.send(event);
    })?;
    println!("icon đang ở khay; chọn Thoát trong menu để dừng");
    let mut next_tick = Instant::now() + Duration::from_secs(1);
    loop {
        match events.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
            Ok(event) => {
                if !demo.handle(event)? {
                    return Ok(());
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                next_tick += Duration::from_secs(1);
                demo.tick()?;
            }
            Err(RecvTimeoutError::Disconnected) => return Err("khay đã dừng".into()),
        }
    }
}

/// Khay trong tiến trình có cửa sổ: hàm gọi lại gửi vào kênh rồi đánh thức vòng lặp.
#[derive(Default)]
struct WithWindow {
    demo: Option<(Demo, Receiver<TrayEvent>)>,
    started: Option<Instant>,
    frames: u32,
}

impl WithWindow {
    fn start(&mut self, proxy: Proxy) -> Result<(), Box<dyn Error>> {
        let (send, events) = channel();
        let demo = Demo::new(move |event| {
            let _ = send.send(event);
            let _ = proxy.wake();
        })?;
        self.demo = Some((demo, events));
        Ok(())
    }

    fn update(&mut self, ctx: &mut Context) -> Result<(), Box<dyn Error>> {
        let started = *self.started.get_or_insert_with(Instant::now);
        let Some((demo, events)) = &mut self.demo else {
            return self.start(ctx.proxy());
        };
        for event in events.try_iter() {
            if !demo.handle(event)? {
                ctx.exit();
            }
        }
        if started.elapsed().as_secs() > u64::from(demo.seconds) {
            demo.tick()?;
            println!("{:>4} s  {} khung", demo.seconds, self.frames);
            self.frames = 0;
        }
        Ok(())
    }
}

impl App for WithWindow {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::CloseRequested => return ctx.exit(),
            PlatformEvent::Resized { .. } => ctx.set_redraw_mode(RedrawMode::Continuous),
            PlatformEvent::RedrawRequested => {
                self.frames += 1;
                let seconds = self.started.map_or(0.0, |t| t.elapsed().as_secs_f32());
                ctx.clear(Color::rgb(0.1, 0.3 + 0.3 * (seconds * 3.0).sin(), 0.6));
            }
            PlatformEvent::Woken => {}
            _ => return,
        }
        if let Err(error) = self.update(ctx) {
            eprintln!("khay: {error}");
            ctx.exit();
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args().any(|arg| arg == "--window") {
        let config = WindowConfig::new("Macon tray", Size::new(640.0, 360.0));
        return Ok(platform::run(config, WithWindow::default())?);
    }
    background()
}
