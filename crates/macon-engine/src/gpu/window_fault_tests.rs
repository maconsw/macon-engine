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
use crate::profile::ProfileLevel;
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
const PRESENTED: FrameOutcome = FrameOutcome::Success { presented: true };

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

    /// Một lần thử khung: kết quả và ảnh.
    fn frame(
        &mut self,
        list: &DisplayList,
        text: &mut TextSystem,
        level: ProfileLevel,
    ) -> (FrameOutcome, Vec<u8>) {
        self.attempt += 1;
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
        gpu.end_attempt();
        (outcome, read_rgba(&self.device, &self.queue, &target))
    }
}

/// Một viewport: texture lấy từ pool.
fn viewport_scene() -> DisplayList {
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        Rect::new(Point::new(2.0, 2.0), Size::new(6.0, 6.0)),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(5.0, 5.0), Size::new(40.0, 30.0)),
        Color::rgb(0.0, 0.0, 1.0),
        content,
    ));
    list
}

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

/// Tiêm `fault` ở `stage` vào khung đầu của một bộ vẽ mới, rồi vẽ [`AFTER`] khung không tiêm gì.
fn check(font: &[u8], list: &DisplayList, level: ProfileLevel, stage: Stage, fault: FrameFault) {
    let name = format!("{stage:?} {fault:?} {level:?}");
    let mut text = TextSystem::with_font_data(font.to_vec()).expect("font");
    let Some(mut healthy) = Window::new() else {
        return;
    };
    let (outcome, want) = healthy.frame(list, &mut text, level);
    assert_eq!(outcome, PRESENTED, "{name}: đối chứng");
    assert!(
        want.as_chunks::<4>().0.iter().any(|p| *p != [0, 0, 0, 255]),
        "{name}: đối chứng không vẽ gì"
    );

    let mut w = Window::new().expect("vừa có adapter");
    let held = w.gpu.gpu_bytes_held();
    arm(stage, fault, w.gpu.textures.health());
    let (outcome, _) = w.frame(list, &mut text, level);
    assert!(!disarm(), "{name}: khung không tới điểm tiêm");
    let held_after = w.gpu.gpu_bytes_held();
    let after: Vec<_> = (0..AFTER)
        .map(|_| {
            let (outcome, image) = w.frame(list, &mut text, level);
            (outcome, image == want)
        })
        .collect();

    let reported = match fault {
        FrameFault::OutOfMemory => outcome == FrameOutcome::ResourceExhausted,
        _ => matches!(outcome, FrameOutcome::GpuError(_)),
    };
    let recovered = after.iter().all(|(o, same)| *o == PRESENTED && *same);
    assert!(
        reported && held_after == held && recovered,
        "{name}: khung lỗi báo {outcome:?}; byte đang giữ {held} trước, {held_after} sau; các khung sau (kết quả, đúng ảnh): \
         {after:?}"
    );
}

#[test]
fn a_window_frame_with_a_broken_viewport_does_not_poison_later_frames() {
    let _gpu = crate::gpu::test_gpu();
    // `GpuTimings`: vòng timer bị bỏ giữa lần thử, trước `end_attempt`.
    for level in [ProfileLevel::Counters, ProfileLevel::GpuTimings] {
        check(
            LATIN,
            &viewport_scene(),
            level,
            Stage::Viewport,
            FrameFault::Validation,
        );
    }
}

#[test]
fn a_window_frame_with_a_broken_color_atlas_does_not_poison_later_frames() {
    let _gpu = crate::gpu::test_gpu();
    check(
        EMOJI,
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
        (LATIN, viewport_scene(), Stage::Viewport),
        (EMOJI, text_scene("😀"), Stage::ColorAtlas),
    ] {
        check(
            font,
            &list,
            ProfileLevel::Counters,
            stage,
            FrameFault::OutOfMemory,
        );
    }
}
