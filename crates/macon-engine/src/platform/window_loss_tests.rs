//! Mất GPU và đóng ứng dụng với cửa sổ thật (issue #311): vòng lặp `Runner` thật, `Renderer::new` thật, bề mặt thật. Chỉ việc
//! mất device (`device.destroy()`) và driver treo lúc thả (`STUCK_DRIVER`) là giả lập, nên driver bên dưới vẫn khoẻ.
//!
//! winit chỉ cho một vòng lặp sự kiện mỗi tiến trình, và biến môi trường chọn màn hình chỉ đặt được cho tiến trình khác, nên
//! kịch bản chạy trong tiến trình con. Nơi chạy: Windows mở cửa sổ trên phiên đang đăng nhập (D3D12); Linux tự bật `Xvfb` nếu
//! máy có sẵn, không thì dùng màn hình đang có (Vulkan). Linux không có cả hai: test in `SKIPPED-CAPABILITY:` và chưa kiểm gì.
#![cfg(test)]

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::Command;
use std::rc::Rc;
use std::sync::{Arc, Weak};
use std::time::Duration;

use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

use super::{App, Context, PlatformEvent, Runner, TEST_CLOSE_LIMIT, WindowConfig};
use crate::display_list::{DisplayList, ImagePrimitive};
use crate::error::Error;
use crate::geometry::{Color, Point, Rect, Size};
use crate::gpu::frame_fault::Stage;
use crate::gpu::{STUCK_DRIVER, lock_gpu, panic_text, test_gpu};
use crate::graphics::image::DecodedImage;
use crate::graphics::texture::{TextureHandle, TextureStatus};
use crate::offscreen::{OffscreenConfig, OffscreenRenderer};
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
const CLOSED: &str = "CLOSED";

/// Panic của ứng dụng ở [`Ending::Panic`].
const APP_PANIC: &str = "injected by a test";

/// Ứng dụng vẽ đúng một ảnh, và nạp lại ảnh đó khi nhận `GpuRestored`.
#[derive(Default)]
struct Photo {
    texture: Option<TextureHandle>,
    ready: bool,
    /// Lần thử khung gần nhất có vẽ ảnh đã `Ready`.
    drawn: Option<u64>,
    /// Sự kiện GPU và texture đã nhận, theo thứ tự.
    seen: Vec<String>,
    /// Panic ở `RedrawRequested` kế tiếp.
    panics: bool,
    /// Device của cửa sổ, và nó còn sống không lúc ứng dụng bị huỷ.
    device: Option<Weak<GpuHealth>>,
    alive_at_drop: Rc<Cell<Option<bool>>>,
}

impl Drop for Photo {
    fn drop(&mut self) {
        let alive = self.device.as_ref().map(|d| d.strong_count() > 0);
        self.alive_at_drop.set(alive);
    }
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
                assert!(!self.panics, "{APP_PANIC}");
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

/// Việc xảy ra sau khung đầu tiên có ảnh.
#[derive(Clone, Copy, PartialEq)]
enum Ending {
    /// Mất GPU hai lần rồi thoát.
    TwoLosses,
    /// Ứng dụng thoát.
    Exit,
    /// Ứng dụng panic.
    Panic,
}

/// Cửa sổ và device lúc bắt đầu đóng, để xem chúng sau khi `Runner` đã bị huỷ.
type AtClose = Rc<RefCell<Option<(Arc<Window>, Weak<GpuHealth>)>>>;

/// Chạy `Runner` như `platform::run`, và lái kịch bản sau mỗi lượt của nó.
struct Drill {
    runner: Runner<Photo>,
    step: Step,
    /// Cửa sổ và tình trạng device của bộ vẽ đã mất.
    lost: Option<(WindowId, Weak<GpuHealth>)>,
    ending: Ending,
    at_close: AtClose,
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
            // Khung chỉ chép `R` có ảnh mà không vẽ lượt nào.
            && (last.batches > 0 || self.runner.config.damage_rendering)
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

    fn start_closing(&mut self, event_loop: &ActiveEventLoop) {
        let device = self.runner.renderer_mut().expect("renderer").watch();
        let window = Arc::clone(&self.runner.state.as_ref().expect("window").window);
        self.runner.app.device = Some(Weak::clone(&device));
        *self.at_close.borrow_mut() = Some((window, device));
        if self.ending == Ending::Panic {
            self.runner.app.panics = true;
            self.runner.request_frame();
        } else {
            event_loop.exit();
        }
    }

    fn advance(&mut self, event_loop: &ActiveEventLoop) {
        match &mut self.step {
            Step::Open => {
                if !self.photo_is_shown() {
                    return self.runner.request_frame();
                }
                if self.ending != Ending::TwoLosses {
                    return self.start_closing(event_loop);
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
                    let damage_rendering = self.runner.config.damage_rendering;
                    let renderer = self.runner.renderer_mut().expect("renderer");
                    // Bộ vẽ thay thế cũng có `R`, và đã đưa nó lên bề mặt thật.
                    let (enabled, bytes, copied, blitted) = renderer.scene_probe();
                    assert_eq!(enabled, damage_rendering);
                    if damage_rendering && bytes == 0 {
                        // Khung vừa rồi đổi cỡ nên vẽ thẳng, không có `R`: xem khung sau. `R` không bao giờ tới thì hết hạn.
                        return self.runner.request_frame();
                    }
                    assert_eq!(bytes > 0, damage_rendering);
                    assert_eq!(copied + blitted > 0, damage_rendering);
                    if damage_rendering {
                        println!("SCENE: {copied} lần chép, {blitted} lần blit");
                    }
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
        if self.runner.state.is_some() && !event_loop.exiting() && !self.runner.app.panics {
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
    catch_unwind(|| EventLoop::builder().with_any_thread(true).build())
        .map_err(|panic| panic_text(&*panic))?
        .map_err(|e| e.to_string())
}

fn config() -> WindowConfig {
    WindowConfig::new("macon-engine window_loss_tests", Size::new(160.0, 120.0))
}

/// Mở kịch bản trong tiến trình con, kèm hạn chạy của nó. `None`: máy không mở được cửa sổ.
fn open(ending: Ending, config: WindowConfig) -> Option<(EventLoop<()>, Drill)> {
    std::thread::spawn(|| {
        std::thread::sleep(CHILD_LIMIT);
        eprintln!("HANG: kịch bản cửa sổ quá {CHILD_LIMIT:?}, abort");
        std::process::abort();
    });
    let event_loop = match event_loop() {
        Ok(event_loop) => event_loop,
        Err(why) => {
            println!("{NO_WINDOW} {why}");
            return None;
        }
    };
    // Không giành focus của người đang dùng máy.
    let attributes = Window::default_attributes().with_active(false);
    let text = TextSystem::new().expect("text system");
    let runner = Runner::new(&event_loop, attributes, config, Photo::default(), text);
    let drill = Drill {
        runner: runner.expect("runner"),
        step: Step::Open,
        lost: None,
        ending,
        at_close: AtClose::default(),
    };
    Some((event_loop, drill))
}

/// Nửa con của `a_lost_gpu_is_replaced_on_the_same_window`.
#[test]
#[ignore = "chỉ chạy trong tiến trình con có màn hình"]
fn child_loses_the_gpu_twice() {
    lose_twice(config());
}

/// Nửa con của `a_lost_gpu_is_replaced_with_damage_rendering_on`.
#[test]
#[ignore = "chỉ chạy trong tiến trình con có màn hình"]
fn child_loses_the_gpu_twice_with_damage_rendering() {
    let mut config = config();
    config.damage_rendering = true;
    lose_twice(config);
}

fn lose_twice(config: WindowConfig) {
    let Some((event_loop, mut drill)) = open(Ending::TwoLosses, config) else {
        return;
    };
    event_loop.run_app(&mut drill).expect("event loop");
    match drill.runner.error.take() {
        None => {}
        Some(Error::NoAdapter(why)) => println!("{NO_ADAPTER} {why}"),
        Some(e) => panic!("{e}"),
    }
}

/// Đóng ứng dụng như `run_on`: `Runner` bị huỷ sau khi vòng lặp dừng, hoặc lúc panic của ứng dụng đi qua. `stuck`: driver
/// treo trong lúc thả.
fn close(ending: Ending, stuck: bool) {
    let Some((event_loop, mut drill)) = open(ending, config()) else {
        return;
    };
    let at_close = Rc::clone(&drill.at_close);
    let alive_at_drop = Rc::clone(&drill.runner.app.alive_at_drop);
    let driver = stuck.then(|| STUCK_DRIVER.lock().expect("driver"));
    // Kẹt: ngắn, vì chắc chắn chờ hết. Bình thường: dài hơn hạn của tiến trình con, nên chờ hết là đỏ.
    TEST_CLOSE_LIMIT.set(Some(if stuck { 20 * TICK } else { 2 * CHILD_LIMIT }));
    let ended = catch_unwind(AssertUnwindSafe(move || {
        event_loop.run_app(&mut drill).expect("event loop");
        drill.runner.error.take()
    }));
    match ended {
        Ok(Some(Error::NoAdapter(why))) => return println!("{NO_ADAPTER} {why}"),
        Ok(Some(e)) => panic!("{e}"),
        Ok(None) => assert!(ending == Ending::Exit, "panic của ứng dụng bị nuốt"),
        Err(panic) => {
            assert!(ending == Ending::Panic);
            assert_eq!(panic_text(&*panic), APP_PANIC);
        }
    }
    let (window, device) = at_close.take().expect("khung đầu tiên");
    let alive = Some(true);
    assert_eq!(alive_at_drop.get(), alive, "bộ vẽ bị thả trước ứng dụng");
    if let Some(driver) = driver {
        assert!(device.strong_count() > 0, "thả trên luồng giao diện");
        assert_ne!(window.is_visible(), Some(true), "cửa sổ còn hiện");
        // Khoá GPU còn bị luồng thả giữ: không được chờ nó.
        let next = OffscreenRenderer::new(OffscreenConfig::new()).err();
        assert!(matches!(next, Some(Error::Device(_))), "{next:?}");
        let again = super::run(config(), Photo::default());
        assert!(matches!(again, Err(Error::EventLoop(_))), "{again:?}");
        // Driver sống lại: luồng thả xong việc, và khoá GPU dùng lại được.
        drop(driver);
        while OffscreenRenderer::new(OffscreenConfig::new()).is_err() {
            std::thread::sleep(TICK);
        }
    }
    assert_eq!(device.strong_count(), 0, "device còn sống");
    println!("{CLOSED}");
}

/// Nửa con của `closing_releases_the_gpu_before_run_returns`.
#[test]
#[ignore = "chỉ chạy trong tiến trình con có màn hình"]
fn child_closes() {
    close(Ending::Exit, false);
}

/// Nửa con của `closing_does_not_wait_for_a_stuck_driver`.
#[test]
#[ignore = "chỉ chạy trong tiến trình con có màn hình"]
fn child_closes_with_a_stuck_driver() {
    close(Ending::Exit, true);
}

/// Nửa con của `a_panicking_app_does_not_wait_for_a_stuck_driver`.
#[test]
#[ignore = "chỉ chạy trong tiến trình con có màn hình"]
fn child_panics_with_a_stuck_driver() {
    close(Ending::Panic, true);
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

/// Chạy test `name` trong tiến trình con có màn hình. Trả phần sau `mark` trong đầu ra của nó; `None`: máy không chạy được kịch
/// bản (đã in lý do).
fn run_child(name: &str, mark: &str) -> Option<String> {
    // Tiến trình con dùng GPU: giữ khoá để không test GPU nào của tiến trình này chạy cùng lúc.
    let _gpu = test_gpu();
    let mut child = Command::new(std::env::current_exe().expect("current_exe"));
    child
        .args([
            "--exact",
            &format!("platform::window_loss_tests::{name}"),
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
        println!("SKIPPED-CAPABILITY: không mở được cửa sổ, `{name}` chưa được kiểm ({why})");
        None
    } else if let Some(why) = after(NO_ADAPTER) {
        assert!(
            std::env::var_os("MACON_REQUIRE_GPU").is_none(),
            "MACON_REQUIRE_GPU set but no adapter for the window: {why}"
        );
        println!("SKIPPED: no adapter for the window ({why})");
        None
    } else {
        Some(after(mark).unwrap_or_else(|| panic!("{text}\n{errors}")))
    }
}

/// Mất GPU hai lần, lúc rảnh rồi giữa khung. Mỗi lần: bộ vẽ cũ được thả ngoài luồng giao diện, bộ vẽ mới tạo trên cùng cửa sổ,
/// ứng dụng nạp lại ảnh khi nhận `GpuRestored`, và một khung có ảnh đó được present.
#[test]
fn a_lost_gpu_is_replaced_on_the_same_window() {
    if let Some(card) = run_child("child_loses_the_gpu_twice", "RESTORED TWICE on") {
        println!("MEASURED: cửa sổ thật, phục hồi GPU hai lần trên {card}");
    }
}

/// Như trên khi cờ nội bộ vẽ một phần bật (E-D4): `R` lên bề mặt thật, và bộ vẽ thay thế cũng có nó.
#[test]
fn a_lost_gpu_is_replaced_with_damage_rendering_on() {
    let child = "child_loses_the_gpu_twice_with_damage_rendering";
    if let Some(card) = run_child(child, "RESTORED TWICE on") {
        println!("MEASURED: cửa sổ thật có `R`, phục hồi GPU hai lần trên {card}");
    }
}

/// Đóng bình thường: ứng dụng bị huỷ trước, rồi GPU được thả hết trước khi `run` trả về.
#[test]
fn closing_releases_the_gpu_before_run_returns() {
    run_child("child_closes", CLOSED);
}

/// Driver treo lúc thả: `run` vẫn trả về, cửa sổ đã ẩn, và lần dùng GPU kế tiếp trong tiến trình báo lỗi thay vì treo.
#[test]
fn closing_does_not_wait_for_a_stuck_driver() {
    run_child("child_closes_with_a_stuck_driver", CLOSED);
}

/// Như trên khi ứng dụng panic: panic đó tới người gọi `run` nguyên vẹn.
#[test]
fn a_panicking_app_does_not_wait_for_a_stuck_driver() {
    run_child("child_panics_with_a_stuck_driver", CLOSED);
}
