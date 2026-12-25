//! Đường cửa sổ khi một khung gặp lỗi GPU (`changes/WINDOW-STATE.md`): khung đó báo đúng loại kết quả, byte GPU đang giữ về
//! giá trị trước khung, và MỌI khung sau vẽ đúng ảnh của bộ vẽ chưa gặp lỗi. Lỗi tiêm bằng `frame_fault`.
//!
//! Không cần cửa sổ: khung chạy các hàm mà `Renderer::render` gọi (`draw`, `submit_frame` trong `with_frame_scopes`, rồi
//! `settle_frame`, `frame_after_draw`), giữa `begin_attempt` và `end_attempt` như vòng lặp của `platform`, lên texture đại
//! diện cho bề mặt. Không có `configure`, `get_current_texture`, `present`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::context::Gpu;
use super::frame::{DrawReport, frame_after_draw};
use super::frame_fault::{FrameFault, Stage, arm, disarm, lose, take_out_of_memory};
use super::scope::with_frame_scopes;
use super::surface::{begin_attempt, path_frame_due, settle_frame};
use super::unpremultiply::{FORMAT, read_rgba, surface_stand_in};
use crate::display_list::{
    DisplayList, PathPrimitive, RectPrimitive, TextPrimitive, ViewportPrimitive,
};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::path::{FillRule, PathBuilder};
use crate::profile::{FrameWork, ProfileLevel};
use crate::runtime::frame::FrameOutcome;
use crate::text::{TextStyle, TextSystem};
use crate::time::Instant;

/// Font chỉ có emoji màu (CBDT): glyph cần atlas màu.
const EMOJI: &[u8] = include_bytes!("../../tests/fonts/MaconTestEmoji.ttf");
/// Font chữ thường: glyph vào atlas một kênh.
const LATIN: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
const SIZE: (u32, u32) = (64, 48);
/// Số khung vẽ sau khung lỗi: nhiều hơn số lỗi cứng liên tiếp làm vòng lặp liên tục ngừng tự vẽ.
const AFTER: usize = super::MAX_FRAME_RETRIES as usize + 2;
/// Số khung tốt vẽ trước khung lỗi ở ca bộ vẽ đã chạy.
const WARM: usize = 2;
const PRESENTED: FrameOutcome = FrameOutcome::Success { presented: true };

/// Một lần thử khung.
struct Attempt {
    outcome: FrameOutcome,
    image: Vec<u8>,
    work: FrameWork,
    /// Khung có lỗi hết bộ nhớ (scope, hoặc cờ của lỗi tiêm).
    out_of_memory: bool,
    /// Scope validation của khung bắt được lỗi.
    validation: bool,
    /// Engine tự xin khung tiếp vì path bị hoãn.
    path_frame: bool,
}

/// Bộ vẽ của cửa sổ không có bề mặt.
struct Window {
    device: wgpu::Device,
    queue: wgpu::Queue,
    gpu: Gpu,
    /// Lỗi không scope nào bắt, như `GpuHealth::uncaptured_count`.
    uncaptured: Arc<AtomicU64>,
    attempt: u64,
}

impl Window {
    /// Device phần mềm, có `TIMESTAMP_QUERY` nếu adapter có. `None` (in `SKIPPED`): máy không có adapter.
    fn new() -> Option<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                force_fallback_adapter: true,
                ..Default::default()
            }))
        else {
            assert!(
                std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                "MACON_REQUIRE_GPU set but no software adapter"
            );
            println!("SKIPPED: no software adapter");
            return None;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
            ..Default::default()
        }))
        .expect("device");
        let uncaptured = Arc::new(AtomicU64::new(0));
        let count = Arc::clone(&uncaptured);
        device.on_uncaptured_error(Arc::new(move |_| {
            count.fetch_add(1, Ordering::Relaxed);
        }));
        let gpu = Gpu::new(device.clone(), queue.clone(), FORMAT).expect("bộ vẽ");
        Some(Self {
            device,
            queue,
            gpu,
            uncaptured,
            attempt: 0,
        })
    }

    /// Một lần thử khung. Lỗi không scope nào bắt ở `begin_attempt`, `end_attempt` hay lúc đọc ảnh làm test đỏ.
    fn frame(&mut self, list: &DisplayList, text: &mut TextSystem, level: ProfileLevel) -> Attempt {
        self.attempt += 1;
        let at_start = self.uncaptured.load(Ordering::Relaxed);
        let health = self.gpu.textures.health();
        let begun = begin_attempt(&mut self.gpu, &health, self.attempt, level);
        let before = self.uncaptured.load(Ordering::Relaxed);
        let target = surface_stand_in(&self.device, SIZE);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let gpu = &mut self.gpu;
        let (overflowed, errors) = with_frame_scopes(&self.device, || {
            let overflowed = gpu.draw(&view, Color::BLACK, list, Some(text), 1.0, SIZE);
            gpu.submit_frame(&Instant::now);
            overflowed
        });
        let errors = begun.then(errors);
        // Lỗi tiêm "hết bộ nhớ" là lỗi validation thật kèm cờ này, thay cho scope `OutOfMemory`.
        let out_of_memory = errors.out_of_memory | take_out_of_memory().is_some();
        let stray = self.uncaptured.load(Ordering::Relaxed) - before;
        let scoped_validation = errors.validation.is_some();
        let validation = errors
            .validation
            .or((stray > 0).then(|| format!("{stray} uncaptured GPU error(s)")));
        settle_frame(gpu, None, out_of_memory || validation.is_some());
        let lost = gpu.textures.lost_message();
        let outcome = frame_after_draw(DrawReport {
            lost: lost.as_deref(),
            out_of_memory,
            validation: validation.as_deref(),
            overflowed,
            ..DrawReport::default()
        });
        let path_frame = path_frame_due(gpu, lost.is_some());
        let work = gpu.end_attempt();
        let image = read_rgba(&self.device, &self.queue, &target);
        assert_eq!(
            self.uncaptured.load(Ordering::Relaxed) - at_start,
            stray,
            "lần thử {}: lỗi GPU ngoài phần vẽ của khung",
            self.attempt
        );
        Attempt {
            outcome,
            image,
            work,
            out_of_memory,
            validation: scoped_validation,
            path_frame,
        }
    }
}

/// Một viewport: texture lấy từ pool.
fn viewport_scene(size: Size) -> DisplayList {
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        Rect::new(Point::new(2.0, 2.0), Size::new(6.0, 6.0)),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(5.0, 5.0), size),
        Color::rgb(0.0, 0.0, 1.0),
        content,
    ));
    list
}

/// Cỡ viewport của các cảnh gặp lỗi.
const VIEWPORT: Size = Size::new(40.0, 30.0);

fn text_scene(text: &str) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_text(TextPrimitive::new(
        Point::new(4.0, 4.0),
        text,
        Color::WHITE,
        TextStyle::new(24.0),
    ));
    list
}

/// Tiêm `fault` ở `stage` vào một khung vẽ `list`, rồi vẽ [`AFTER`] khung không tiêm gì. Khung lỗi là khung đầu của bộ vẽ,
/// hoặc đứng sau [`WARM`] khung tốt vẽ cảnh `warm`: bộ vẽ khi đó đã giữ tài nguyên của các khung trước.
fn check(
    font: &[u8],
    warm: Option<&DisplayList>,
    list: &DisplayList,
    level: ProfileLevel,
    stage: Stage,
    fault: FrameFault,
) {
    let name = format!("{stage:?} {fault:?} {level:?} warm={}", warm.is_some());
    let mut text = TextSystem::with_font_data(font.to_vec()).expect("font");
    let Some(mut healthy) = Window::new() else {
        return;
    };
    let control = healthy.frame(list, &mut text, level);
    let want = control.image;
    assert_eq!(control.outcome, PRESENTED, "{name}: đối chứng");
    assert!(
        want.as_chunks::<4>().0.iter().any(|p| *p != [0, 0, 0, 255]),
        "{name}: đối chứng không vẽ gì"
    );

    let mut w = Window::new().expect("vừa có adapter");
    let held = w.gpu.gpu_bytes_held();
    let mut works = Vec::new();
    if let Some(warm) = warm {
        for _ in 0..WARM {
            let attempt = w.frame(warm, &mut text, level);
            assert_eq!(attempt.outcome, PRESENTED, "{name}: khung trước khung lỗi");
            works.push(attempt.work);
        }
        assert!(
            w.gpu.gpu_bytes_held() > held,
            "{name}: các khung trước không để lại tài nguyên nào"
        );
    }
    arm(stage, fault, w.gpu.textures.health());
    let failed = w.frame(list, &mut text, level);
    assert!(!disarm(), "{name}: khung không tới điểm tiêm");
    let held_after = w.gpu.gpu_bytes_held();
    works.push(failed.work);

    // Lỗi tiêm "hết bộ nhớ" chỉ kiểm được thứ tự ưu tiên nếu khung có CẢ HAI tín hiệu.
    assert_eq!(
        (failed.out_of_memory, failed.validation),
        (fault == FrameFault::OutOfMemory, true),
        "{name}: tín hiệu lỗi (hết bộ nhớ, validation) của khung lỗi"
    );
    // Vòng timer hỏng bị bỏ ngay: khung vẫn vẽ đúng, chỉ không được đo.
    let unmeasured = usize::from(stage == Stage::FrameTimer);
    if unmeasured > 0 {
        assert!(failed.image == want, "{name}: khung không đo vẽ sai ảnh");
    }
    // Vòng timer bị bỏ ở khung lỗi: mọi mẫu đã submit tới đó đều đã công bố hoặc được đếm là bị bỏ.
    let timed = level.gpu_times()
        && w.device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY);
    let submitted = if timed { works.len() - unmeasured } else { 0 };
    let published = works.iter().filter(|work| work.gpu.is_some()).count();
    let dropped: u32 = works.iter().map(|work| work.gpu_samples_dropped).sum();
    assert_eq!(
        published + dropped as usize,
        submitted,
        "{name}: {published} mẫu GPU công bố, {dropped} bị bỏ"
    );

    let after: Vec<_> = (0..AFTER)
        .map(|_| {
            let attempt = w.frame(list, &mut text, level);
            (attempt.outcome, attempt.image == want)
        })
        .collect();
    let outcome = failed.outcome;
    let reported = match fault {
        FrameFault::OutOfMemory => outcome == FrameOutcome::ResourceExhausted,
        FrameFault::Validation => {
            matches!(outcome, FrameOutcome::GpuError(crate::Error::Device(_)))
        }
        FrameFault::Lost => {
            matches!(outcome, FrameOutcome::GpuError(crate::Error::DeviceLost(_)))
        }
    };
    let recovered = after.iter().all(|(o, same)| *o == PRESENTED && *same);
    assert!(
        reported && held_after == held && recovered,
        "{name}: khung lỗi báo {outcome:?}; byte đang giữ {held} lúc mới tạo, {held_after} sau; các khung sau (kết quả, đúng \
         ảnh): {after:?}"
    );
}

#[test]
fn a_window_frame_with_a_broken_viewport_does_not_poison_later_frames() {
    let _gpu = crate::gpu::test_gpu();
    // `GpuTimings`: vòng timer bị bỏ giữa lần thử, trước `end_attempt`.
    for level in [ProfileLevel::Counters, ProfileLevel::GpuTimings] {
        check(
            LATIN,
            None,
            &viewport_scene(VIEWPORT),
            level,
            Stage::Viewport,
            FrameFault::Validation,
        );
    }
}

/// Bộ vẽ đã có texture viewport rảnh (cỡ khác, nên khung lỗi phải tạo texture mới), atlas màu đã nạp glyph, và vòng timer.
#[test]
fn a_failure_after_good_window_frames_does_not_poison_later_frames() {
    let _gpu = crate::gpu::test_gpu();
    let smaller = viewport_scene(Size::new(20.0, 16.0));
    let emoji = text_scene("😀");
    for (font, warm, list, stage) in [
        (LATIN, &smaller, &viewport_scene(VIEWPORT), Stage::Viewport),
        (EMOJI, &emoji, &emoji, Stage::Submit),
    ] {
        check(
            font,
            Some(warm),
            list,
            ProfileLevel::GpuTimings,
            stage,
            FrameFault::Validation,
        );
    }
}

/// `Renderer::render` cần cửa sổ thật nên các test trên gọi thẳng `settle_frame`. Điểm nối ở `render` kiểm bằng quét nguồn:
/// sau scope của khung và trước khi quy kết quả, `settle_frame` được gọi đúng một lần với lỗi của cả hai scope.
#[test]
fn render_settles_the_frame_after_its_scopes() {
    let code = super::non_test_lines(include_str!("surface.rs"))
        .iter()
        .map(|line| line.split("//").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    let after = |from: usize, what: &str| {
        let at = code[from..].find(what);
        from + at.unwrap_or_else(|| panic!("surface.rs: thiếu `{what}` sau vị trí {from}"))
    };
    let render = after(0, "fn render(");
    let draw = after(render, "self.prepare_and_draw(");
    let failed = after(
        draw,
        "let scope_failed = errors.out_of_memory || validation.is_some();",
    );
    let call = "settle_frame(&mut self.gpu, self.post.as_mut(), scope_failed);";
    let settle = after(failed, call);
    let outcome = after(settle, "let outcome = match step {");
    after(outcome, "fn prepare_and_draw(");
    assert_eq!(code.matches(call).count(), 1);
}

/// Mã ngoài test của `source`, bỏ chú thích và mọi khoảng trắng.
fn compact(source: &str) -> String {
    super::non_test_lines(source)
        .iter()
        .flat_map(|line| {
            line.split("//")
                .next()
                .unwrap_or_default()
                .split_whitespace()
        })
        .collect()
}

/// Đoạn của `code` từ `from` tới trước `to`.
fn body<'a>(code: &'a str, from: &str, to: &str) -> &'a str {
    let start = code.find(from).unwrap_or_else(|| panic!("thiếu `{from}`"));
    let len = code[start..]
        .find(to)
        .unwrap_or_else(|| panic!("thiếu `{to}`"));
    &code[start..start + len]
}

/// Điểm nối của W-3, W-10 và issue #226, kiểm bằng quét nguồn vì không có cửa sổ thật: `Renderer::render` tính lỗi của
/// `begin_attempt` vào khung và ghi nhận khung đã báo mất device ở cả hai lối ra; `platform` đăng ký lời đánh thức, phát kết
/// quả, và xin khung khi cửa sổ hiện lại mà còn path bị hoãn.
#[test]
fn the_window_wires_begin_errors_and_device_loss() {
    let surface = compact(include_str!("surface.rs"));
    let render = body(&surface, "fnrender(", "fnprepare_and_draw(");
    let merged = render.find("take(&mutself.begin_errors).then(errors);");
    let failed = render.find("letscope_failed=");
    assert!(merged.is_some() && merged < failed, "lỗi của begin_attempt");
    assert_eq!(render.matches("self.loss.note(").count(), 2);

    let platform = compact(include_str!("../platform/mod.rs"));
    let create = body(&platform, "fncreate(", "fnfit_engine_caches(");
    assert!(create.contains("renderer.on_device_lost(move||proxy.device_lost());"));
    assert!(platform.contains("resume||(!occluded&&renderer.has_deferred_paths())"));
    let drain = body(&platform, "fndrain_proxy(", "fnfire_due_timers(");
    assert!(drain.contains("requests.device_lost&&!event_loop.exiting()"));
    assert_eq!(drain.matches("take_loss_report()").count(), 1);
}

/// Điểm nối của việc tự phục hồi GPU, kiểm bằng quét nguồn: vòng lặp thay bộ vẽ ở cả hai chỗ nó có thể đang chạy (lượt thường
/// và vòng lặp riêng của Windows), thức theo hẹn thử lại ở cả hai cách ngủ, không phát `RedrawRequested` khi chưa có GPU, và
/// thử thêm khi cửa sổ được focus hay hiện lại.
#[test]
fn the_window_loop_drives_gpu_recovery() {
    let platform = compact(include_str!("../platform/mod.rs"));
    let user = body(&platform, "MessageHostforWindowHost", "fnearliest(");
    let sleep = body(&platform, "fnabout_to_wait(", "fnwindow_event(");
    for (name, code, call) in [
        (
            "user_event",
            user,
            "self.runner.serve_gpu(self.event_loop);",
        ),
        // `serve_turn` là `serve_gpu` kèm lời xin dừng của trang (issue #459).
        (
            "about_to_wait",
            sleep,
            "serve_turn(&mutself.host(event_loop));",
        ),
    ] {
        assert_eq!(code.matches(call).count(), 1, "{name}");
    }
    let teardown = compact(include_str!("../platform/teardown.rs"));
    let turn = body(&teardown, "fnserve_turn<", "enumOpened<");
    assert_eq!(turn.matches("serve_gpu(host);").count(), 1, "serve_turn");
    assert!(sleep.contains("self.next_gpu_attempt()"), "ngủ của winit");
    let alarm = body(&platform, "fnarm_alarm(", "fnnext_gpu_attempt(");
    assert!(alarm.contains("self.next_gpu_attempt()"), "chuông");
    let window = body(&platform, "fnwindow_event(", "fnime_event(");
    assert!(window.contains("gfx.gpu.renderer().map(|_|PlatformEvent::RedrawRequested)"));
    assert_eq!(window.matches("self.nudge_gpu();").count(), 3);
}

/// Điểm nối của issue #315, kiểm bằng quét nguồn: vòng lặp biết khung bị từ chối TRƯỚC khi áp lời xin mới, thức tới hạn ở cả
/// hai cách ngủ (chuông: `LoopState::alarm_deadline`), và tới hạn thì xin khung.
#[test]
fn the_window_loop_schedules_a_refused_frame() {
    let platform = compact(include_str!("../platform/mod.rs"));
    let dispatch = body(&platform, "fndispatch_event(", "fndrain_proxy(");
    let told =
        dispatch.find("lettold=self.loop_state.frame_refused(renderer.refused(),attempt_outcome,");
    let applied = dispatch.find("self.loop_state.apply(");
    assert!(told.is_some() && told < applied, "{told:?}, {applied:?}");
    assert!(dispatch.contains("iftold&&frame.should_report()"));
    let timers = body(&platform, "fnfire_due_timers(", "fnarm_alarm(");
    assert!(timers.contains("self.loop_state.take_held_redraw(now)"));
    let sleep = body(&platform, "fnabout_to_wait(", "fnwindow_event(");
    assert!(sleep.contains("self.loop_state.held_until()"));
}

/// Issue #329, kiểm bằng quét nguồn: vòng lặp nghe app huỷ texture hay đổi ngân sách TRƯỚC khung của cùng sự kiện (nghe sau
/// thì xoá mất khoảng nghỉ của chính khung đó), và nghe cỡ mới của cửa sổ.
#[test]
fn the_window_loop_hears_what_ends_a_pause() {
    let platform = compact(include_str!("../platform/mod.rs"));
    let dispatch = body(&platform, "fndispatch_event(", "fndrain_proxy(");
    let heard = dispatch.find("self.loop_state.app_released(&commands);");
    let drawn = dispatch.find("renderer.render(");
    assert!(heard.is_some() && heard < drawn, "{heard:?}, {drawn:?}");
    let resized = body(&platform, "fnwindow_resized(", "(physical,maximized)}");
    assert!(resized.contains("loop_state.set_window_size("));
    // Issue #395: bộ vẽ mới có bề mặt mới.
    let host = body(
        &platform,
        "GpuHostforWindowHost",
        "SuspendHostforWindowHost",
    );
    let create = body(host, "fncreate(", "fndispatch(");
    assert!(create.contains("self.runner.loop_state.surface_renewed();"));
}

/// Hai điểm nối còn lại của issue #226, kiểm bằng quét nguồn. `path_frame_due` đọc số lần submit của lần thử nên phải được
/// hỏi TRƯỚC `end_attempt` (hàm này đưa bộ đếm về 0: hỏi sau thì path hoãn không bao giờ được vẽ nốt), và phải biết vòng lặp
/// có đang dừng tự vẽ không.
#[test]
fn the_window_asks_for_a_path_frame_before_the_attempt_ends() {
    let surface = compact(include_str!("surface.rs"));
    assert!(surface.contains("path_frame_due(&self.gpu,self.surface_stalled())"));
    let platform = compact(include_str!("../platform/mod.rs"));
    let dispatch = body(&platform, "fndispatch_event(", "fndrain_proxy(");
    let asked = dispatch.find("||renderer.wants_path_frame()");
    let ended = dispatch.find("renderer.end_attempt()");
    assert!(
        asked.is_some() && asked < ended,
        "hỏi {asked:?}, kết thúc {ended:?}"
    );
}

/// Issue #271, kiểm bằng quét nguồn: vòng lặp biết lần thử khung đã xong TRƯỚC khi áp lời xin mới của cùng sự kiện; ngược
/// lại thì lời xin mới bị coi là đã phục vụ.
#[test]
fn the_loop_hears_about_the_attempt_before_new_requests() {
    let platform = compact(include_str!("../platform/mod.rs"));
    let dispatch = body(&platform, "fndispatch_event(", "fndrain_proxy(");
    let attempted = dispatch.find("self.loop_state.frame_attempted(attempt_outcome);");
    let applied = dispatch.find("self.loop_state.apply(");
    assert!(
        attempted.is_some() && attempted < applied,
        "báo {attempted:?}, áp {applied:?}"
    );
}

/// Issue #229, kiểm bằng quét nguồn: khung do hẹn giờ và do `Proxy` xin cũng qua cổng "cửa sổ đang ẩn" của `LoopState`
/// (`Runner::request_frame`), không xin thẳng winit.
#[test]
fn timer_and_proxy_frames_wait_for_a_visible_window() {
    let platform = compact(include_str!("../platform/mod.rs"));
    let drain = body(&platform, "fndrain_proxy(", "fnfire_due_timers(");
    let timers = body(&platform, "fnfire_due_timers(", "fnrequest_frame(");
    for (name, code) in [("drain_proxy", drain), ("fire_due_timers", timers)] {
        assert!(code.contains("self.request_frame();"), "{name}");
        assert!(!code.contains("window.request_redraw()"), "{name}");
    }
}

/// Issue #230, kiểm bằng quét nguồn: trong vòng lặp riêng của Windows chỉ `user_event` và `window_event` được gọi. Lời đánh
/// thức phải xử lý hẹn đến hạn, và sau mỗi callback chuông được đặt lại theo hẹn mới nhất; lúc winit tự ngủ tới hẹn thì tắt.
#[test]
fn timers_are_served_while_windows_runs_its_own_loop() {
    let platform = compact(include_str!("../platform/mod.rs"));
    // Thứ tự trong `serve_message` có test hành vi ở `platform`; ở đây chỉ kiểm cửa sổ thật có nối vào nó.
    let user = body(&platform, "fnuser_event(", "fnnew_events(");
    assert!(
        user.contains("serve_message(&mutself.host(event_loop));"),
        "user_event"
    );
    let host = body(&platform, "MessageHostforWindowHost", "fnearliest(");
    for call in [
        "&self.runner.menu",
        "self.runner.drain_proxy(self.event_loop);",
        "self.runner.fire_due_timers(self.event_loop);",
        "self.runner.maintain(self.event_loop.exiting());",
        "self.runner.arm_alarm(self.event_loop.exiting());",
    ] {
        assert!(host.contains(call), "{call}");
    }
    let new_events = body(&platform, "fnnew_events(", "fnabout_to_wait(");
    assert!(
        new_events.ends_with("self.arm_alarm(event_loop.exiting());}"),
        "new_events"
    );
    let sleep = body(&platform, "fnabout_to_wait(", "fnwindow_event(");
    assert!(sleep.contains("self.alarm.set(None);"), "about_to_wait");
    let window = body(&platform, "fnwindow_event(", "fnime_event(");
    assert!(
        window.ends_with("self.arm_alarm(event_loop.exiting());}}"),
        "window_event"
    );
}

/// Q-P16, kiểm bằng quét nguồn: hẹn bảo trì của pool target vào mốc ngủ và chuông của Windows, chạy trước mốc "ẩn lâu", và
/// chỉ web nối callback GPU xong vào `Proxy`. Hành vi của các hàm này có test ở `platform/maintenance`.
#[test]
fn the_window_loop_schedules_idle_maintenance() {
    let platform = compact(include_str!("../platform/mod.rs"));
    let new_events = body(&platform, "fnnew_events(", "fnabout_to_wait(");
    let at = |code: &str, call: &str| code.find(call).unwrap_or_else(|| panic!("thiếu {call}"));
    assert!(
        at(new_events, "self.maintain(event_loop.exiting());")
            < at(new_events, "self.update_pressure(")
    );
    let sleep = body(&platform, "fnabout_to_wait(", "fnwindow_event(");
    assert!(
        at(sleep, "self.maintenance_deadline(event_loop.exiting())")
            < at(sleep, "event_loop.set_control_flow(")
    );
    let alarm = body(
        &platform,
        "fnarm_alarm(&mutself,exiting:bool)",
        "fnnext_gpu_attempt(",
    );
    assert!(at(alarm, "self.maintenance_deadline(exiting)") < at(alarm, "self.alarm.set(next);"));
    let attach = body(&platform, "fnattach(&self", "fnrenderer_mut(");
    let web = at(attach, "ifcfg!(target_arch=\"wasm32\"){");
    assert!(web < at(attach, "renderer.on_gpu_done("));
    assert_eq!(platform.matches("on_gpu_done(").count(), 1);
    let drain = body(&platform, "fndrain_proxy(", "fnfire_due_timers(");
    assert!(drain.contains("requests.gpu_done&&!event_loop.exiting()"));
}

/// Issue #297 và #330, kiểm bằng quét nguồn: hàng chờ menu gắn móc và lời đánh thức TRƯỚC khi vòng lặp chạy, và cuối mỗi lượt
/// phát đi qua `finish_turn` (thoát thì rời vòng lặp riêng của Windows; menu sắp mở thì chuông được đặt).
#[test]
fn the_window_loop_drives_the_system_menu() {
    let platform = compact(include_str!("../platform/mod.rs"));
    let run = body(&platform, "fnrun_on(", "structWinitWaker");
    let steps = [
        "menu.hook(&mutbuilder);",
        ".build()",
        "menu.connect(Box::new(WinitWaker(",
        "runner.menu=menu;",
        ".run_app(&mutrunner)",
    ]
    .map(|step| run.find(step).unwrap_or_else(|| panic!("thiếu `{step}`")));
    assert!(steps.is_sorted(), "{steps:?}");
    let dispatch = body(&platform, "fndispatch_event(", "fndrain_proxy(");
    let finished = dispatch.find("finish_turn(&mutself.frame,&self.menu,&gfx.window,");
    let exited = dispatch.find("event_loop.exit();");
    assert!(finished.is_some() && finished < exited);
    assert!(dispatch.contains("ifself.menu.is_pending(){self.arm_alarm(event_loop.exiting());}"));
}

#[test]
fn a_window_frame_with_a_broken_color_atlas_does_not_poison_later_frames() {
    let _gpu = crate::gpu::test_gpu();
    check(
        EMOJI,
        None,
        &text_scene("😀"),
        ProfileLevel::Counters,
        Stage::ColorAtlas,
        FrameFault::Validation,
    );
}

/// Glyph được nạp trong khung mà `submit` bị từ chối.
#[test]
fn glyphs_of_a_rejected_window_frame_are_drawn_later() {
    let _gpu = crate::gpu::test_gpu();
    check(
        LATIN,
        None,
        &text_scene("Ag"),
        ProfileLevel::Counters,
        Stage::Submit,
        FrameFault::Validation,
    );
}

/// Texture không tạo được vì hết bộ nhớ luôn kéo theo lỗi validation ở lệnh dùng nó: kết quả vẫn là `ResourceExhausted`.
#[test]
fn a_window_frame_out_of_memory_is_resource_exhausted() {
    let _gpu = crate::gpu::test_gpu();
    for (font, list, stage) in [
        (LATIN, viewport_scene(VIEWPORT), Stage::Viewport),
        (EMOJI, text_scene("😀"), Stage::ColorAtlas),
    ] {
        check(
            font,
            None,
            &list,
            ProfileLevel::Counters,
            stage,
            FrameFault::OutOfMemory,
        );
    }
}

/// WP-IMG S1: kết quả GPU có thể tới sau `open_texture_attempt`, nên chính `draw_frame` phải phân giải trước khi dựng
/// instance. Texture tạo hỏng thật (vẽ nó là lỗi validation của cả khung) mà chưa ai công bố: khung vẫn hiện, ảnh hỏng bị bỏ
/// và đếm, phần còn lại của khung đủ, và `Failed` đã được ghi nhận.
#[test]
fn window_gpu_settles_textures_before_it_builds() {
    use crate::display_list::ImagePrimitive;
    use crate::gpu::{Fault, FaultPoint, arm_fault};
    use crate::graphics::image::DecodedImage;
    use crate::graphics::texture::{TextureFailure, TextureStatus};

    let _gpu = super::test_gpu();
    let Some(mut w) = Window::new() else { return };
    let mut text = TextSystem::with_font_data(LATIN.to_vec()).expect("font");
    let pixels = DecodedImage::from_rgba8(1, 1, vec![0, 255, 0, 255]).expect("image");
    let area = |x| Rect::new(Point::new(x, 4.0), Size::new(8.0, 8.0));
    let healthy = w.gpu.create_texture(&pixels).expect("create");
    arm_fault(FaultPoint::Make, Fault::BrokenTexture);
    let broken = w.gpu.create_texture(&pixels).expect("accepted");
    let mut without = DisplayList::new();
    without.push_image(ImagePrimitive::new(healthy, area(4.0)));
    let mut with = without.clone();
    with.push_image(ImagePrimitive::new(broken, area(20.0)));

    let status = |w: &Window, texture| w.gpu.texture_info(texture).expect("live").status;
    assert_eq!(status(&w, broken), TextureStatus::Pending);
    let attempt = w.frame(&with, &mut text, ProfileLevel::Counters);
    assert!(!attempt.validation, "texture hỏng đã tới lệnh vẽ");
    assert_eq!(attempt.outcome, PRESENTED);
    assert_eq!(w.gpu.stats().diagnostics.images_skipped, 1);
    assert_eq!(
        status(&w, broken),
        TextureStatus::Failed(TextureFailure::Validation)
    );
    let green = |image: &[u8]| {
        let pixels = image.as_chunks::<4>().0;
        pixels.iter().filter(|p| **p == [0, 255, 0, 255]).count()
    };
    assert_eq!(green(&attempt.image), 64);
    let control = w.frame(&without, &mut text, ProfileLevel::Counters);
    assert_eq!(attempt.image, control.image);
}

/// WP-IMG D1 ở bộ vẽ cửa sổ khi chỉ có `draw_frame` lấy damage của kho: texture đổi dưới danh sách không đổi vẫn thành damage
/// của khung kế tiếp, và chỉ của khung đó.
#[test]
fn window_gpu_reports_texture_damage() {
    use crate::display_list::ImagePrimitive;
    use crate::graphics::image::DecodedImage;

    let _gpu = super::test_gpu();
    let Some(mut w) = Window::new() else { return };
    let mut text = TextSystem::with_font_data(LATIN.to_vec()).expect("font");
    let pixels = |g| DecodedImage::from_rgba8(1, 1, vec![0, g, 0, 255]).expect("image");
    let texture = w.gpu.create_texture(&pixels(255)).expect("create");
    let mut list = DisplayList::new();
    let area = Rect::new(Point::new(4.0, 4.0), Size::new(8.0, 8.0));
    list.push_image(ImagePrimitive::new(texture, area));
    let mut damage = |w: &mut Window| {
        let work = w.frame(&list, &mut text, ProfileLevel::Counters).work;
        (work.full_redraw, work.resource_damage_rects, work.damage_px)
    };
    assert!(damage(&mut w).0);
    assert_eq!(damage(&mut w), (false, 0, 0));
    w.gpu
        .update_texture(texture, (0, 0), &pixels(90))
        .expect("update");
    assert_eq!(damage(&mut w), (false, 1, 64));
    assert_eq!(damage(&mut w), (false, 0, 0));
    w.gpu.destroy_texture(texture).expect("destroy");
    assert_eq!(damage(&mut w), (false, 1, 64));
    assert_eq!(damage(&mut w), (false, 0, 0));
}

/// WP-IMG D1 theo thứ tự thật của `Renderer::render`: `open_texture_attempt` lấy damage của kho TRƯỚC khi vẽ, và khung vẫn phải
/// thấy nó. Kết quả hỏng chỉ lộ ra sau khi lần thử đã mở là damage của chính khung bỏ ảnh, không phải của khung sau.
#[test]
fn window_attempt_keeps_the_texture_damage_it_takes() {
    use crate::display_list::ImagePrimitive;
    use crate::gpu::{Fault, FaultPoint, arm_fault};
    use crate::graphics::image::DecodedImage;

    let _gpu = super::test_gpu();
    let Some(mut w) = Window::new() else { return };
    let mut text = TextSystem::with_font_data(LATIN.to_vec()).expect("font");
    let pixels = |g| DecodedImage::from_rgba8(1, 1, vec![0, g, 0, 255]).expect("image");
    let texture = w.gpu.create_texture(&pixels(255)).expect("create");
    let mut list = DisplayList::new();
    let area = Rect::new(Point::new(4.0, 4.0), Size::new(8.0, 8.0));
    list.push_image(ImagePrimitive::new(texture, area));
    // Kết quả GPU còn bị giữ lúc mở lần thử, và lúc vẽ.
    let mut attempt = |w: &mut Window, at_open: bool, at_draw: bool| {
        w.gpu.textures.withhold_results(at_open);
        let _ = w.gpu.open_texture_attempt();
        w.gpu.textures.withhold_results(at_draw);
        let work = w.frame(&list, &mut text, ProfileLevel::Counters).work;
        (work.full_redraw, work.resource_damage_rects, work.damage_px)
    };
    assert!(attempt(&mut w, false, false).0);
    assert_eq!(attempt(&mut w, false, false), (false, 0, 0));
    w.gpu
        .update_texture(texture, (0, 0), &pixels(90))
        .expect("update");
    let updated = attempt(&mut w, false, false);
    assert_eq!(updated, (false, 1, 64), "cập nhật");
    assert_eq!(attempt(&mut w, false, false), (false, 0, 0));

    // Khung đầu chỉ thấy cập nhật; kết quả hỏng của nó còn bị giữ. Khung sau chỉ còn mục damage của `Failed`.
    arm_fault(FaultPoint::ApplyAfterWrite, Fault::Validation);
    w.gpu
        .update_texture(texture, (0, 0), &pixels(30))
        .expect("accepted");
    assert_eq!(attempt(&mut w, true, true), (false, 1, 64));
    assert_eq!(w.gpu.stats().diagnostics.images_skipped, 0, "chưa ai biết");
    let failed = attempt(&mut w, true, false);
    assert_eq!(failed, (false, 1, 64), "hỏng lộ ra muộn");
    assert_eq!(w.gpu.stats().diagnostics.images_skipped, 1);
    assert_eq!(attempt(&mut w, false, false), (false, 0, 0));
}

/// W-3: vòng timer của profiler không tạo được. Lỗi thuộc về khung đó, và các khung sau tạo lại vòng.
#[test]
fn a_window_frame_with_a_broken_timer_reports_it_and_does_not_poison_later_frames() {
    let _gpu = crate::gpu::test_gpu();
    let Some(w) = Window::new() else { return };
    if !w
        .device
        .features()
        .contains(wgpu::Features::TIMESTAMP_QUERY)
    {
        println!("SKIPPED-CAPABILITY: no TIMESTAMP_QUERY");
        return;
    }
    drop(w);
    for fault in [FrameFault::Validation, FrameFault::OutOfMemory] {
        check(
            LATIN,
            None,
            &viewport_scene(VIEWPORT),
            ProfileLevel::GpuTimings,
            Stage::FrameTimer,
            fault,
        );
    }
}

/// W-7: mẫu GPU về nhờ chính `submit` của các khung sau, không cần `Device::poll` (test này không gọi nó).
#[test]
fn window_timer_samples_arrive_without_polling_the_device() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut w) = Window::new() else { return };
    if !w
        .device
        .features()
        .contains(wgpu::Features::TIMESTAMP_QUERY)
    {
        println!("SKIPPED-CAPABILITY: no TIMESTAMP_QUERY");
        return;
    }
    let list = viewport_scene(VIEWPORT);
    let mut text = TextSystem::with_font_data(LATIN.to_vec()).expect("font");
    let health = w.gpu.textures.health();
    let started = Instant::now();
    let sample = loop {
        w.attempt += 1;
        begin_attempt(&mut w.gpu, &health, w.attempt, ProfileLevel::GpuTimings);
        let target = surface_stand_in(&w.device, SIZE);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        w.gpu
            .draw(&view, Color::BLACK, &list, Some(&mut text), 1.0, SIZE);
        w.gpu.submit_frame(&Instant::now);
        settle_frame(&mut w.gpu, None, false);
        if let Some(sample) = w.gpu.end_attempt().gpu {
            break sample;
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "không mẫu nào về sau {} khung",
            w.attempt
        );
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    assert!(sample.attempt_id < w.attempt, "mẫu của một khung trước");
}

/// Ba tam giác rời nhau. Với công tessellation 1 đơn vị mỗi khung, mỗi khung chỉ dựng lưới cho một path.
fn deferred_paths_scene() -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..3 {
        let x = 4.0 + 18.0 * i as f32;
        let mut b = PathBuilder::new();
        b.move_to(Point::new(x, 4.0));
        b.line_to(Point::new(x + 14.0, 4.0));
        b.line_to(Point::new(x, 30.0));
        b.close();
        list.push_path(PathPrimitive::fill(
            b.finish().expect("path"),
            FillRule::NonZero,
            Color::WHITE,
        ));
    }
    list
}

/// Issue #226: khung submit cuối còn path bị hoãn, rồi mọi lần thử sau dừng trước khi vẽ (bề mặt chưa cấu hình được, hoặc
/// mất device, như `Renderer::render` trả sớm). Van path chỉ đổi khi có khung submit, nên engine không được đọc lại lời xin
/// cũ: nếu không, nó tự xin khung mãi. Bề mặt dùng lại được thì chuỗi path chạy tiếp tới khi hết path hoãn.
#[test]
fn attempts_that_draw_nothing_do_not_repeat_the_path_redraw_request() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut w) = Window::new() else { return };
    let mut text = TextSystem::with_font_data(LATIN.to_vec()).expect("font");
    let list = deferred_paths_scene();
    let level = ProfileLevel::GpuTimings;
    w.gpu.set_path_frame_budget(Some(1));
    let undrawn = |w: &mut Window, lost: bool| {
        (0..AFTER)
            .filter(|_| {
                w.attempt += 1;
                let health = w.gpu.textures.health();
                begin_attempt(&mut w.gpu, &health, w.attempt, level);
                let asked = path_frame_due(&w.gpu, lost);
                w.gpu.end_attempt();
                asked
            })
            .count()
    };

    let first = w.frame(&list, &mut text, level);
    assert_eq!((first.outcome, first.path_frame), (PRESENTED, true));
    let unconfigured = undrawn(&mut w, false);
    let second = w.frame(&list, &mut text, level);
    assert_eq!((second.outcome, second.path_frame), (PRESENTED, true));
    let health = w.gpu.textures.health();
    lose(&w.device, &health);
    let lost = undrawn(&mut w, true);
    assert_eq!(
        (unconfigured, lost),
        (0, 0),
        "số lần tự xin khung trong {AFTER} lần thử không vẽ (chưa cấu hình được, mất device)"
    );

    let mut w = Window::new().expect("vừa có adapter");
    w.gpu.set_path_frame_budget(Some(1));
    let asked: Vec<_> = (0..4)
        .map(|_| w.frame(&list, &mut text, level).path_frame)
        .collect();
    assert_eq!(
        asked,
        [true, true, false, false],
        "không lỗi: xin tới khi hết path hoãn"
    );
}

/// Khung đã submit nhưng vòng lặp đang dừng tự vẽ (lỗi cứng liên tiếp, mất device ngay trong khung): không xin khung path.
#[test]
fn a_stalled_window_does_not_ask_for_a_path_frame() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut w) = Window::new() else { return };
    let mut text = TextSystem::with_font_data(LATIN.to_vec()).expect("font");
    w.gpu.set_path_frame_budget(Some(1));
    let health = w.gpu.textures.health();
    begin_attempt(&mut w.gpu, &health, 1, ProfileLevel::Counters);
    let target = surface_stand_in(&w.device, SIZE);
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let list = deferred_paths_scene();
    w.gpu
        .draw(&view, Color::BLACK, &list, Some(&mut text), 1.0, SIZE);
    w.gpu.submit_frame(&Instant::now);
    settle_frame(&mut w.gpu, None, false);
    assert!(path_frame_due(&w.gpu, false), "tiền đề: có path hoãn");
    assert!(!path_frame_due(&w.gpu, true));
    w.gpu.end_attempt();
}
