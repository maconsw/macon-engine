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
use super::frame_fault::{FrameFault, Stage, arm, disarm, take_out_of_memory};
use super::scope::with_frame_scopes;
use super::surface::settle_frame;
use super::unpremultiply::{FORMAT, read_rgba, surface_stand_in};
use crate::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Color, Point, Rect, Size};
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
        self.gpu.begin_attempt(self.attempt, level);
        let before = self.uncaptured.load(Ordering::Relaxed);
        let target = surface_stand_in(&self.device, SIZE);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let gpu = &mut self.gpu;
        let (overflowed, errors) = with_frame_scopes(&self.device, || {
            let overflowed = gpu.draw(&view, Color::BLACK, list, Some(text), 1.0, SIZE);
            gpu.submit_frame(&Instant::now);
            overflowed
        });
        // Lỗi tiêm "hết bộ nhớ" là lỗi validation thật kèm cờ này, thay cho scope `OutOfMemory`.
        let out_of_memory = errors.out_of_memory | take_out_of_memory().is_some();
        let stray = self.uncaptured.load(Ordering::Relaxed) - before;
        let scoped_validation = errors.validation.is_some();
        let validation = errors
            .validation
            .or((stray > 0).then(|| format!("{stray} uncaptured GPU error(s)")));
        settle_frame(gpu, None, out_of_memory || validation.is_some());
        let lost = gpu.check_device().err().map(|e| e.to_string());
        let outcome = frame_after_draw(DrawReport {
            lost: lost.as_deref(),
            out_of_memory,
            validation: validation.as_deref(),
            overflowed,
            ..DrawReport::default()
        });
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
    // Vòng timer bị bỏ ở khung lỗi: mọi mẫu đã submit tới đó đều đã công bố hoặc được đếm là bị bỏ.
    let timed = level.gpu_times()
        && w.device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY);
    let submitted = if timed { works.len() } else { 0 };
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
        _ => matches!(outcome, FrameOutcome::GpuError(_)),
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

/// WP-IMG S1: bộ vẽ cửa sổ không gọi `publish_textures`, nên chính `draw_frame` phải phân giải kết quả GPU trước khi dựng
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

/// WP-IMG D1 ở bộ vẽ cửa sổ, nơi không ai gọi `publish_textures` ngoài `draw_frame`: texture đổi dưới danh sách không đổi vẫn
/// thành damage của khung kế tiếp, và chỉ của khung đó.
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
