//! Mất GPU với cửa sổ thật (issue #311): vòng lặp `Runner` thật, `Renderer::new` thật, bề mặt thật. Chỉ việc mất device là giả
//! lập (`device.destroy()`), nên driver bên dưới vẫn khoẻ.
//!
//! winit chỉ cho một vòng lặp sự kiện mỗi tiến trình, và biến môi trường chọn màn hình chỉ đặt được cho tiến trình khác, nên
//! kịch bản chạy trong tiến trình con. Nơi chạy: Windows mở cửa sổ trên phiên đang đăng nhập (D3D12); Linux tự bật `Xvfb` nếu
//! máy có sẵn, không thì dùng màn hình đang có (Vulkan). Linux không có cả hai: test in `SKIPPED-CAPABILITY:` và chưa kiểm gì.
#![cfg(test)]

use std::any::Any;
use std::process::Command;
use std::sync::Weak;
use std::time::Duration;

use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use super::{App, Context, PlatformEvent, Runner, WindowConfig};
use crate::display_list::{DisplayList, ImagePrimitive};
use crate::error::Error;
use crate::geometry::{Color, Point, Rect, Size};
use crate::gpu::frame_fault::Stage;
use crate::gpu::{lock_gpu, test_gpu};
use crate::graphics::image::DecodedImage;
use crate::graphics::texture::{TextureHandle, TextureStatus};
use crate::profile::FrameAttemptOutcome;
use crate::resource::GpuHealth;
use crate::runtime::frame::FrameOutcome;
use crate::text::TextSystem;
use crate::time::Instant;

/// Backend của tiến trình con: hai backend thả bộ vẽ cũ ở luồng riêng (`Retired::may_leave_thread`).
const BACKEND: &str = if cfg!(windows) { "dx12" } else { "vulkan" };

/// Tiến trình con tự dừng sau chừng này. Ngắn hơn hạn của `test_gpu`, để test cha còn kịp in đầu ra của nó.
const CHILD_LIMIT: Duration = Duration::from_secs(100);

/// Nhịp hỏi lại của kịch bản.
const TICK: Duration = Duration::from_millis(10);

/// Số lượt vòng lặp phải chạy được trong lúc bộ vẽ cũ còn kẹt ở luồng thả.
const TICKS_WHILE_STUCK: u32 = 5;

/// Dòng tiến trình con in khi máy không mở được cửa sổ, và khi không có adapter.
const NO_WINDOW: &str = "NO-WINDOW:";
const NO_ADAPTER: &str = "NO-ADAPTER:";

/// Ứng dụng vẽ đúng một ảnh, và nạp lại ảnh đó khi nhận `GpuRestored`.
#[derive(Default)]
struct Photo {
    texture: Option<TextureHandle>,
    ready: bool,
    /// Lần thử khung gần nhất có vẽ ảnh đã `Ready`.
    drawn: Option<u64>,
    /// Sự kiện GPU và texture đã nhận, theo thứ tự.
    seen: Vec<String>,
}

impl Photo {
    fn load(&mut self, ctx: &mut Context) {
        let image = DecodedImage::from_rgba8(8, 8, [200, 40, 40, 255].repeat(64)).expect("image");
        self.texture = Some(ctx.create_texture(&image).expect("create_texture"));
        self.ready = false;
        self.drawn = None;
    }
}

impl App for Photo {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        match event {
            PlatformEvent::Resized { .. } if self.texture.is_none() => self.load(ctx),
            PlatformEvent::RedrawRequested => {
                ctx.clear(Color::BLACK);
                if let Some(texture) = self.texture {
                    let area = Rect::new(Point::new(8.0, 8.0), Size::new(64.0, 64.0));
                    let mut list = DisplayList::new();
                    list.push_image(ImagePrimitive::new(texture, area));
                    ctx.draw(list);
                    if self.ready {
                        self.drawn = ctx.frame_attempt_id();
                    }
                }
            }
            PlatformEvent::TextureStatus { texture, status } => {
                assert_eq!(Some(texture), self.texture, "{status:?}");
                self.ready = status == TextureStatus::Ready;
                self.seen.push(format!("{status:?}"));
            }
            PlatformEvent::GpuRestored => {
                self.seen.push("GpuRestored".into());
                let old = self.texture.take().expect("a texture before the loss");
                let info = ctx.texture_info(old);
                assert!(matches!(info, Err(Error::InvalidHandle(_))), "{info:?}");
                self.load(ctx);
            }
            PlatformEvent::Frame(FrameOutcome::GpuError(Error::DeviceLost(_))) => {
                self.seen.push("DeviceLost".into());
            }
            // Bề mặt lỗi thời là chuyện thường của cửa sổ vừa mở; engine tự vẽ lại.
            PlatformEvent::Frame(FrameOutcome::NeedsRetry(_)) => {}
            PlatformEvent::Frame(other) => self.seen.push(format!("{other:?}")),
            PlatformEvent::GpuUnavailable(e) => panic!("GPU không trở lại: {e}"),
            _ => {}
        }
    }
}

enum Step {
    /// Chờ khung đầu tiên có ảnh.
    Open,
    /// Device mất lúc rảnh; luồng thả bị giữ lại bằng khoá GPU, `ticks` lượt vòng lặp đã chạy trong lúc đó.
    Stuck { _gate: Box<dyn Any>, ticks: u32 },
    /// Chờ khung có ảnh của bộ vẽ mới, sau lần mất thứ `loss`.
    Restoring { loss: u32 },
}

/// Chạy `Runner` như `platform::run`, và lái kịch bản sau mỗi lượt của nó.
struct Drill {
    runner: Runner<Photo>,
    step: Step,
    /// Cửa sổ và tình trạng device của bộ vẽ đã mất.
    lost: Option<(WindowId, Weak<GpuHealth>)>,
}

impl Drill {
    fn window(&self) -> WindowId {
        self.runner.state.as_ref().expect("window").window.id()
    }

    /// Khung mới nhất đã hiện và có ảnh.
    fn photo_is_shown(&self) -> bool {
        let last = self.runner.profiler.last();
        self.runner.app.drawn == Some(last.frame_attempt_id)
            && last.outcome == FrameAttemptOutcome::Presented
            && last.batches > 0
    }

    /// Làm mất device: ngay bây giờ, hoặc khi khung kế tiếp tới `stage`.
    fn lose(&mut self, stage: Option<Stage>) {
        self.runner.app.seen.clear();
        let window = self.window();
        let renderer = self.runner.renderer_mut().expect("renderer");
        self.lost = Some((window, renderer.lose(stage)));
    }

    fn check_restored(&self) {
        let (window, device) = self.lost.as_ref().expect("a loss");
        assert_eq!(self.window(), *window, "bộ vẽ mới ở cửa sổ khác");
        assert_eq!(device.strong_count(), 0, "device cũ còn sống");
        assert_eq!(self.runner.app.seen, ["DeviceLost", "GpuRestored", "Ready"]);
    }

    fn advance(&mut self, event_loop: &ActiveEventLoop) {
        match &mut self.step {
            Step::Open => {
                if !self.photo_is_shown() {
                    return self.runner.request_frame();
                }
                // Luồng thả cần khoá này: thả trên luồng giao diện thì tiến trình đứng ngay ở đây, và hết hạn.
                let _gate = Box::new(lock_gpu());
                self.lose(None);
                self.step = Step::Stuck { _gate, ticks: 0 };
            }
            Step::Stuck { ticks, .. } => {
                let gfx = self.runner.state.as_ref().expect("window");
                if gfx.gpu.renderer().is_some() {
                    return;
                }
                *ticks += 1;
                let (_, device) = self.lost.as_ref().expect("a loss");
                assert!(device.strong_count() > 0, "device cũ bị thả ngoài khoá GPU");
                assert_eq!(self.runner.app.seen, ["DeviceLost"]);
                if *ticks == TICKS_WHILE_STUCK {
                    // Bước cũ bị thả ở đây, cùng khoá GPU.
                    self.step = Step::Restoring { loss: 1 };
                }
            }
            Step::Restoring { loss } => {
                let loss = *loss;
                let restored = self.runner.app.seen.iter().any(|e| e == "GpuRestored");
                if !restored || !self.photo_is_shown() {
                    return self.runner.request_frame();
                }
                self.check_restored();
                if loss == 1 {
                    // Lần hai mất giữa khung: ảnh bề mặt đã lấy, lệnh chưa gửi.
                    self.lose(Some(Stage::Submit));
                    self.step = Step::Restoring { loss: 2 };
                } else {
                    let renderer = self.runner.renderer_mut().expect("renderer");
                    println!("RESTORED TWICE on {}", renderer.card());
                    event_loop.exit();
                }
            }
        }
    }
}

impl ApplicationHandler<()> for Drill {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.runner.new_events(event_loop, cause);
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.runner.resumed(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: ()) {
        self.runner.user_event(event_loop, event);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.runner.window_event(event_loop, id, event);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.runner.about_to_wait(event_loop);
        if self.runner.state.is_some() && !event_loop.exiting() {
            self.advance(event_loop);
            event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + TICK));
        }
    }
}

/// Vòng lặp sự kiện trên luồng test. `Err`: máy này không mở được cửa sổ.
fn event_loop() -> Result<EventLoop<()>, String> {
    #[cfg(windows)]
    use winit::platform::windows::EventLoopBuilderExtWindows;
    #[cfg(target_os = "linux")]
    use winit::platform::x11::EventLoopBuilderExtX11;

    // winit panic, không trả lỗi, khi thiếu `libxkbcommon-x11`.
    std::panic::catch_unwind(|| EventLoop::builder().with_any_thread(true).build())
        .map_err(|panic| crate::gpu::panic_text(&*panic))?
        .map_err(|e| e.to_string())
}

/// Nửa con của `a_lost_gpu_is_replaced_on_the_same_window`.
#[test]
#[ignore = "chỉ chạy trong tiến trình con có màn hình"]
fn child_loses_the_gpu_twice() {
    std::thread::spawn(|| {
        std::thread::sleep(CHILD_LIMIT);
        eprintln!("HANG: kịch bản cửa sổ quá {CHILD_LIMIT:?}, abort");
        std::process::abort();
    });
    let event_loop = match event_loop() {
        Ok(event_loop) => event_loop,
        Err(why) => return println!("{NO_WINDOW} {why}"),
    };
    let config = WindowConfig::new("macon-engine window_loss_tests", Size::new(160.0, 120.0));
    // Không giành focus của người đang dùng máy.
    let attributes = Window::default_attributes().with_active(false);
    let text = TextSystem::new().expect("text system");
    let runner = Runner::new(&event_loop, attributes, config, Photo::default(), text);
    let mut drill = Drill {
        runner: runner.expect("runner"),
        step: Step::Open,
        lost: None,
    };
    event_loop.run_app(&mut drill).expect("event loop");
    match drill.runner.error.take() {
        None => {}
        Some(Error::NoAdapter(why)) => println!("{NO_ADAPTER} {why}"),
        Some(e) => panic!("{e}"),
    }
}

/// Màn hình ảo, tắt khi bị thả.
#[cfg(target_os = "linux")]
struct Xvfb {
    server: std::process::Child,
    display: String,
}

#[cfg(target_os = "linux")]
impl Xvfb {
    /// `None`: máy không có `Xvfb`, hoặc nó không chạy được.
    fn start() -> Option<Self> {
        use std::io::{BufRead, BufReader};

        let mut server = Command::new("Xvfb")
            .args(["-displayfd", "1", "-screen", "0", "800x600x24"])
            .args(["-nolisten", "tcp"])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok()?;
        // Xvfb ghi số màn hình khi đã nhận kết nối được; thoát sớm thì dòng này rỗng.
        let mut number = String::new();
        let stdout = server.stdout.take().expect("stdout");
        let _ = BufReader::new(stdout).read_line(&mut number);
        let started = Self {
            server,
            display: format!(":{}", number.trim()),
        };
        (started.display != ":").then_some(started)
    }
}

#[cfg(target_os = "linux")]
impl Drop for Xvfb {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

/// Mất GPU hai lần, lúc rảnh rồi giữa khung. Mỗi lần: bộ vẽ cũ được thả ngoài luồng giao diện, bộ vẽ mới tạo trên cùng cửa sổ,
/// ứng dụng nạp lại ảnh khi nhận `GpuRestored`, và một khung có ảnh đó được present.
#[test]
fn a_lost_gpu_is_replaced_on_the_same_window() {
    // Tiến trình con dùng GPU: giữ khoá để không test GPU nào của tiến trình này chạy cùng lúc.
    let _gpu = test_gpu();
    let mut child = Command::new(std::env::current_exe().expect("current_exe"));
    child
        .args([
            "--exact",
            "platform::window_loss_tests::child_loses_the_gpu_twice",
            "--ignored",
            "--nocapture",
        ])
        .env("WGPU_BACKEND", BACKEND);
    #[cfg(target_os = "linux")]
    let _screen = {
        let screen = Xvfb::start();
        if let Some(screen) = &screen {
            child
                .env("DISPLAY", &screen.display)
                .env_remove("WAYLAND_DISPLAY")
                .env_remove("WAYLAND_SOCKET");
        }
        screen
    };
    let out = child.output().expect("chạy tiến trình con");
    let text = String::from_utf8_lossy(&out.stdout);
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{}\n{text}\n{errors}", out.status);
    // `--nocapture` in tên test trước đó trên cùng dòng.
    let after = |mark: &str| Some(text.split_once(mark)?.1.lines().next()?.trim().to_owned());
    if let Some(why) = after(NO_WINDOW) {
        // Windows luôn có phiên để mở cửa sổ, kể cả trên CI.
        if cfg!(windows) {
            panic!("{why}");
        }
        println!("SKIPPED-CAPABILITY: không mở được cửa sổ, phục hồi GPU chưa được kiểm ({why})");
    } else if let Some(why) = after(NO_ADAPTER) {
        assert!(
            std::env::var_os("MACON_REQUIRE_GPU").is_none(),
            "MACON_REQUIRE_GPU set but no adapter for the window: {why}"
        );
        println!("SKIPPED: no adapter for the window ({why})");
    } else {
        let card = after("RESTORED TWICE on").unwrap_or_else(|| panic!("{text}\n{errors}"));
        println!("MEASURED: cửa sổ thật, phục hồi GPU hai lần trên {card}");
    }
}
