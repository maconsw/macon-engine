//! Thay bộ vẽ của cửa sổ sau khi mất GPU: bộ vẽ mới vẽ đúng ảnh cũ, nhận phần chép sang, và không gì còn giữ device cũ.
//!
//! Không cần cửa sổ: bộ vẽ dựng bằng `window_gpu` như `Renderer::new`, khung vẽ lên texture đại diện cho bề mặt. Mất device là
//! `device.destroy()` thật (`frame_fault::lose`): chỉ hỏng ở tầng wgpu, device D3D12/Vulkan bên dưới vẫn khoẻ.

use std::sync::{Arc, Weak};

use super::context::Gpu;
use super::frame_fault::{FrameFault, Stage, arm, disarm, lose};
use super::release::safe_to_drop;
#[cfg(not(target_arch = "wasm32"))]
use super::release::{PRETEND_KEPT, REFUSE_DROP, Retired, Running, drop_kept_queues};
use super::scope::with_frame_scopes;
use super::surface::{settle_frame, window_gpu};
use super::unpremultiply::{FORMAT, read_rgba, surface_stand_in};
use crate::display_list::{
    ClipGroup, ClipShape, DisplayList, ImagePrimitive, PathPrimitive, RectPrimitive, TextPrimitive,
    ViewportPrimitive,
};
use crate::error::Error;
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};
use crate::graphics::image::DecodedImage;
use crate::graphics::msaa::Msaa;
use crate::graphics::path::{FillRule, PathBuilder};
use crate::graphics::texture::TextureHandle;
use crate::memory::MemoryLedger;
use crate::profile::{FrameWork, ProfileLevel};
use crate::resource::{GpuHealth, ResourceBudget};
use crate::text::{TextStyle, TextSystem};
use crate::time::Instant;

const LATIN: &[u8] = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf");
/// Font chỉ có emoji màu (CBDT).
const EMOJI: &[u8] = include_bytes!("../../tests/fonts/MaconTestEmoji.ttf");
const SIZE: (u32, u32) = (64, 48);

/// Bộ vẽ của một cửa sổ, chưa có bề mặt.
struct Window {
    #[cfg(not(target_arch = "wasm32"))]
    adapter: wgpu::Adapter,
    gpu: Gpu,
    health: Arc<GpuHealth>,
}

impl Window {
    /// Bộ vẽ trên adapter phần mềm, gắn vào sổ của vòng lặp. `None` (in `SKIPPED`): máy không có adapter.
    fn open(ledger: &MemoryLedger) -> Option<Self> {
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
        let health = Arc::new(GpuHealth::default());
        let opaque = [wgpu::CompositeAlphaMode::Opaque];
        let mut gpu = window_gpu(&adapter, &[FORMAT], &opaque, Msaa::Off, &health)
            .expect("window renderer")
            .gpu;
        gpu.attach_memory(ledger)
            .expect("bộ vẽ cũ phải đã rời sổ của vòng lặp");
        Some(Self {
            #[cfg(not(target_arch = "wasm32"))]
            adapter,
            gpu,
            health,
        })
    }

    /// Vẽ một khung; `None` nếu device đã mất.
    fn frame(&mut self, list: &DisplayList, text: &mut TextSystem) -> Option<Vec<u8>> {
        self.attempt(list, text).0
    }

    /// Như [`Self::frame`], ở mức đo có bộ đếm; trả thêm số liệu của khung.
    fn counted(
        &mut self,
        list: &DisplayList,
        text: &mut TextSystem,
    ) -> (Option<Vec<u8>>, FrameWork) {
        self.gpu.begin_attempt(1, ProfileLevel::Counters);
        self.attempt(list, text)
    }

    fn attempt(
        &mut self,
        list: &DisplayList,
        text: &mut TextSystem,
    ) -> (Option<Vec<u8>>, FrameWork) {
        self.gpu.open_texture_attempt();
        let device = self.gpu.core.device.clone();
        let target = surface_stand_in(&device, SIZE);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let gpu = &mut self.gpu;
        let ((), errors) = with_frame_scopes(&device, || {
            gpu.draw(&view, Color::BLACK, list, Some(text), 1.0, SIZE);
            gpu.submit_frame(&Instant::now);
        });
        let failed = errors.out_of_memory || errors.validation.is_some();
        settle_frame(gpu, None, failed);
        let work = gpu.end_attempt();
        if self.health.is_lost() {
            return (None, work);
        }
        assert!(!failed, "khung lỗi mà device còn sống");
        let image = read_rgba(&device, &self.gpu.core.queue, &target);
        (Some(image), work)
    }

    /// Thả bộ vẽ; trả dấu vết của device cũ.
    fn close(self) -> Weak<GpuHealth> {
        Arc::downgrade(&self.health)
    }

    /// Bỏ bộ vẽ như `Renderer::retire`; trả thêm dấu vết của device.
    #[cfg(not(target_arch = "wasm32"))]
    fn retire(self) -> (Retired, Weak<GpuHealth>) {
        let retired = Retired {
            surface: None,
            post: None,
            adapter: self.adapter,
            gpu: self.gpu,
            running: Running::start(),
        };
        (retired, Arc::downgrade(&self.health))
    }
}

/// Chữ, viewport, hình bo góc, clip bo góc và path: atlas, pool, buffer và lưới đều được dùng.
fn scene() -> DisplayList {
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        Rect::new(Point::new(2.0, 2.0), Size::new(6.0, 6.0)),
        Color::rgb(1.0, 0.0, 0.0),
    ));
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(
        Rect::new(Point::new(30.0, 20.0), Size::new(30.0, 24.0)),
        Color::rgb(0.0, 0.0, 1.0),
        content,
    ));
    list.push_rect(
        RectPrimitive::new(
            Rect::new(Point::new(3.3, 24.6), Size::new(20.0, 18.0)),
            Color::new(0.0, 1.0, 0.0, 0.5),
        )
        .rounded(5.0),
    );
    list.push_text(TextPrimitive::new(
        Point::new(4.0, 2.0),
        "Phở",
        Color::WHITE,
        TextStyle::new(16.0),
    ));
    let mut path = PathBuilder::new();
    path.move_to(Point::new(44.0, 2.0));
    path.line_to(Point::new(60.0, 4.0));
    path.line_to(Point::new(48.0, 16.0));
    path.close();
    list.push_path(PathPrimitive::fill(
        path.finish().expect("path"),
        FillRule::NonZero,
        Color::rgb(1.0, 1.0, 0.0),
    ));
    let area = Rect::new(Point::new(26.4, 4.3), Size::new(14.0, 12.0));
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(area, Color::rgb(1.0, 0.0, 1.0)));
    list.push_clip(ClipGroup::new(ClipShape::rounded_rect(area, 5.0), content).expect("clip"));
    list
}

/// Mỗi loại lượt vẽ một lệnh (đúng tám loại của `ClipPipelines`), mỗi lệnh trong clip bo góc riêng ở một ô 16 x 24 nếu
/// `clipped`. Mực phủ các góc của ô, nên thiếu mặt nạ thì ảnh khác.
fn every_kind(texture: TextureHandle, clipped: bool) -> DisplayList {
    let ink = Color::rgb(0.9, 0.7, 0.1);
    let stops = vec![
        GradientStop::new(0.0, Color::rgb(0.9, 0.3, 0.2)),
        GradientStop::new(1.0, Color::rgb(0.3, 0.8, 0.9)),
    ];
    let ramp = LinearGradient::new(
        Point::new(0.0, 0.0),
        Point::new(64.0, 0.0),
        stops,
        Spread::Clamp,
    )
    .expect("gradient");
    let shadow = BoxShadow::new(Point::new(0.0, 0.0), 2.0, ink).with_spread(8.0);
    let mut list = DisplayList::new();
    for cell in 0..8_u8 {
        let origin = Point::new(f32::from(cell % 4) * 16.0, f32::from(cell / 4) * 24.0);
        let area = Rect::new(origin, Size::new(16.0, 24.0));
        let text = |s: &str| {
            let at = Point::new(origin.x - 2.0, origin.y - 8.0);
            TextPrimitive::new(at, s, ink, TextStyle::new(32.0))
        };
        let mut content = DisplayList::new();
        match cell {
            0 => content.push_rect(RectPrimitive::new(area, ink)),
            1 => content
                .push_rect(RectPrimitive::new(area, ink).with_paint(Paint::Linear(ramp.clone()))),
            2 => {
                let center = Point::new(origin.x + 4.0, origin.y + 6.0);
                let caster = Rect::new(center, Size::new(8.0, 12.0));
                let clear = Color::new(0.0, 0.0, 0.0, 0.0);
                content.push_rect(RectPrimitive::new(caster, clear).with_shadow(shadow));
            }
            3 => content.push_text(text("HM")),
            4 => content.push_text(text("😀")),
            5 => content.push_viewport(ViewportPrimitive::new(area, ink, DisplayList::new())),
            6 => {
                let mut path = PathBuilder::new();
                path.move_to(origin);
                path.line_to(Point::new(origin.x + 16.0, origin.y));
                path.line_to(Point::new(origin.x + 16.0, origin.y + 24.0));
                path.line_to(Point::new(origin.x, origin.y + 23.0));
                path.close();
                let path = path.finish().expect("path");
                content.push_path(PathPrimitive::fill(path, FillRule::NonZero, ink));
            }
            _ => content.push_image(ImagePrimitive::new(texture, area)),
        }
        let shape = if clipped {
            ClipShape::rounded_rect(area, 7.0)
        } else {
            ClipShape::Rect(area)
        };
        list.push_clip(ClipGroup::new(shape, content).expect("clip"));
    }
    list
}

fn text_system() -> TextSystem {
    TextSystem::with_font_data(LATIN.to_vec()).expect("font")
}

/// Mất rồi thay bộ vẽ nhiều lần: ảnh giống từng byte, ngân sách giữ nguyên, bộ đếm không giảm, và byte đang giữ (của bộ vẽ
/// lẫn của sổ) không tăng dần.
#[test]
fn a_replacement_renderer_continues_where_the_lost_one_stopped() {
    const ROUNDS: usize = 50;
    let _gpu = super::test_gpu();
    let ledger = MemoryLedger::new();
    let Some(mut window) = Window::open(&ledger) else {
        return;
    };
    let budget = ResourceBudget::default().with_max_gpu_bytes(123 << 20);
    window.gpu.acct.budget = budget;
    let (list, mut text) = (scene(), text_system());
    let want = window.frame(&list, &mut text).expect("khung đầu");
    let first = window.gpu.stats();
    let ledger_first = ledger.memory_stats();
    assert!(first.buffers_created > 0 && first.viewport_textures_created > 0);

    for round in 1..=ROUNDS {
        lose(&window.gpu.core.device, &window.health);
        assert_eq!(window.frame(&list, &mut text), None, "lần {round}");
        let handover = window.gpu.handover();
        let old = window.close();
        assert!(old.upgrade().is_none(), "lần {round}: còn ai giữ device cũ");

        window = Window::open(&ledger).expect("vừa có adapter");
        window.gpu.take_over(&handover);
        assert_eq!(window.gpu.acct.budget, budget, "lần {round}");
        let image = window.frame(&list, &mut text).expect("khung sau phục hồi");
        assert!(image == want, "lần {round}: ảnh khác");
        let now = window.gpu.stats();
        let before = handover.counters;
        assert!(
            now.buffers_created > before.buffers_created
                && now.viewport_textures_created > before.viewport_textures_created,
            "lần {round}: {now:?} sau {before:?}"
        );
        assert_eq!(now.gpu_bytes_held, first.gpu_bytes_held, "lần {round}");
        assert_eq!(
            ledger.memory_stats().kinds,
            ledger_first.kinds,
            "lần {round}"
        );
    }
}

/// Pipeline, layout và bind group của clip bo góc thuộc về device, nên bộ vẽ thay phải tự tạo lại đủ cho MỌI loại lượt: khởi đầu
/// không có biến thể nào, khung đầu có đủ tám và cho đúng ảnh trước lúc mất. Bộ vẽ cũ thả hết, không giữ device.
#[test]
fn a_replacement_renderer_rebuilds_every_rounded_clip_pipeline() {
    const KINDS: usize = 8;
    let _gpu = super::test_gpu();
    let pixel = DecodedImage::from_rgba8(1, 1, vec![40, 220, 90, 255]).expect("image");
    let ledger = MemoryLedger::new();
    let mut text = text_system();
    text.load_font(EMOJI.to_vec()).expect("emoji");
    let Some(mut window) = Window::open(&ledger) else {
        return;
    };
    let texture = window.gpu.create_texture(&pixel).expect("texture");
    let square = window.frame(&every_kind(texture, false), &mut text);
    let square = square.expect("khung không bo góc");
    assert_eq!(window.gpu.clip.created(), 0, "chưa có clip bo góc");
    let want = window.frame(&every_kind(texture, true), &mut text);
    let want = want.expect("khung bo góc");
    assert_eq!(window.gpu.clip.created(), KINDS);
    // Ảnh đối chiếu phải thấy được mặt nạ của từng loại: mỗi ô khác bản không bo góc.
    let width = SIZE.0 as usize;
    for cell in 0..KINDS {
        let (left, top) = (cell % 4 * 16, cell / 4 * 24);
        let differs = (top..top + 24).any(|y| {
            let row = (y * width + left) * 4..(y * width + left + 16) * 4;
            want[row.clone()] != square[row]
        });
        assert!(differs, "ô {cell}: mặt nạ không cắt gì");
    }

    for round in 1..=2 {
        lose(&window.gpu.core.device, &window.health);
        let handover = window.gpu.handover();
        let old = window.close();
        assert!(old.upgrade().is_none(), "lần {round}: còn ai giữ device cũ");

        window = Window::open(&ledger).expect("vừa có adapter");
        window.gpu.take_over(&handover);
        assert_eq!(window.gpu.clip.created(), 0, "lần {round}");
        let texture = window.gpu.create_texture(&pixel).expect("texture mới");
        let image = window.frame(&every_kind(texture, true), &mut text);
        assert!(image.as_ref() == Some(&want), "lần {round}: ảnh khác");
        assert_eq!(window.gpu.clip.created(), KINDS, "lần {round}");
    }
}

/// Tay cầm của bộ vẽ cũ không trỏ nhầm sang texture của bộ vẽ mới, kể cả khi số thứ tự trùng; tạo lại thì dùng được ngay.
#[test]
fn old_texture_handles_are_invalid_on_the_replacement() {
    let _gpu = super::test_gpu();
    let image = DecodedImage::from_rgba8(1, 1, vec![255; 4]).expect("image");
    let ledger = MemoryLedger::new();
    let Some(mut window) = Window::open(&ledger) else {
        return;
    };
    let old = window.gpu.create_texture(&image).expect("texture cũ");
    lose(&window.gpu.core.device, &window.health);
    window.close();

    let gpu = &mut Window::open(&ledger).expect("vừa có adapter").gpu;
    let new = gpu.create_texture(&image).expect("texture mới");
    let refused = [
        gpu.texture_info(old).map(drop),
        gpu.update_texture(old, (0, 0), &image),
        gpu.destroy_texture(old),
    ];
    for result in refused {
        assert!(matches!(result, Err(Error::InvalidHandle(_))), "{result:?}");
    }
    assert!(gpu.texture_info(new).is_ok());
}

/// Ứng dụng quên đổi tay cầm thì ảnh bị bỏ và được đếm, không vẽ nhầm ảnh khác; đổi rồi thì khung kế đúng như trước lúc mất.
#[test]
fn an_image_comes_back_once_its_texture_is_recreated() {
    let _gpu = super::test_gpu();
    let image = DecodedImage::from_rgba8(1, 1, vec![0, 255, 0, 255]).expect("image");
    let drawing = |texture| {
        let mut list = DisplayList::new();
        let rect = Rect::new(Point::new(8.0, 8.0), Size::new(16.0, 16.0));
        list.push_image(ImagePrimitive::new(texture, rect));
        list
    };
    let ledger = MemoryLedger::new();
    let mut text = text_system();
    let Some(mut window) = Window::open(&ledger) else {
        return;
    };
    let empty = window.frame(&DisplayList::new(), &mut text);
    let old = window.gpu.create_texture(&image).expect("texture cũ");
    let before = window.frame(&drawing(old), &mut text);
    assert_ne!(before, empty, "ảnh phải hiện ra");
    lose(&window.gpu.core.device, &window.health);
    window.close();

    let mut window = Window::open(&ledger).expect("vừa có adapter");
    let new = window.gpu.create_texture(&image).expect("texture mới");
    assert_eq!(window.frame(&drawing(old), &mut text), empty);
    assert_eq!(window.gpu.stats().diagnostics.images_skipped, 1);
    assert_eq!(window.frame(&drawing(new), &mut text), before);
    assert_eq!(window.gpu.stats().diagnostics.images_skipped, 1);
}

/// Damage của ảnh qua một lần mất GPU (WP-IMG D1, D3). Thay đổi mà bộ vẽ cũ chưa kịp đưa vào khung nào đi cùng nó, nên khung đầu
/// của bộ vẽ mới phải là toàn khung. Khung đó vẽ tay cầm cũ thì khung đổi sang tay cầm mới vẫn phủ chỗ của ảnh, và từ đó texture
/// đổi hay bị huỷ dưới danh sách không đổi là damage của đúng một khung.
#[test]
fn image_damage_survives_a_replaced_renderer() {
    const IMAGE_PX: u64 = 16 * 16;
    let _gpu = super::test_gpu();
    let pixels = |g| DecodedImage::from_rgba8(1, 1, vec![0, g, 0, 255]).expect("image");
    let drawing = |texture| {
        let mut list = DisplayList::new();
        let rect = Rect::new(Point::new(8.0, 8.0), Size::new(16.0, 16.0));
        list.push_image(ImagePrimitive::new(texture, rect));
        list
    };
    let damage = |work: &FrameWork| (work.full_redraw, work.resource_damage_rects, work.damage_px);
    let ledger = MemoryLedger::new();
    let mut text = text_system();
    let Some(mut window) = Window::open(&ledger) else {
        return;
    };
    let old = window.gpu.create_texture(&pixels(255)).expect("texture cũ");
    let (bright, work) = window.counted(&drawing(old), &mut text);
    assert!(work.full_redraw);
    let (_, work) = window.counted(&drawing(old), &mut text);
    assert_eq!(damage(&work), (false, 0, 0));
    // Cập nhật được nhận, rồi GPU mất trước khi có khung nào vẽ nó.
    window
        .gpu
        .update_texture(old, (0, 0), &pixels(90))
        .expect("update");
    lose(&window.gpu.core.device, &window.health);
    assert_eq!(window.counted(&drawing(old), &mut text).0, None);
    let handover = window.gpu.handover();
    window.close();

    let mut window = Window::open(&ledger).expect("vừa có adapter");
    window.gpu.take_over(&handover);
    let new = window.gpu.create_texture(&pixels(90)).expect("texture mới");
    let (missing, work) = window.counted(&drawing(old), &mut text);
    assert!(work.full_redraw, "khung đầu của bộ vẽ mới");
    let (dim, work) = window.counted(&drawing(new), &mut text);
    assert_eq!(damage(&work), (false, 0, IMAGE_PX), "đổi tay cầm");
    assert!(dim != missing && dim != bright, "nội dung mới phải hiện ra");
    let (_, work) = window.counted(&drawing(new), &mut text);
    assert_eq!(damage(&work), (false, 0, 0));

    window
        .gpu
        .update_texture(new, (0, 0), &pixels(255))
        .expect("update");
    let (image, work) = window.counted(&drawing(new), &mut text);
    assert_eq!(damage(&work), (false, 1, IMAGE_PX), "cập nhật");
    assert!(image == bright, "ảnh sau cập nhật khác ảnh trước lúc mất");
    window.gpu.destroy_texture(new).expect("destroy");
    let (image, work) = window.counted(&drawing(new), &mut text);
    assert_eq!(damage(&work), (false, 1, IMAGE_PX), "huỷ");
    assert!(image == missing);
}

/// Mất device ở từng chặng của khung: thả bộ vẽ thì device cũ đi theo. `on_uncaptured_error` giữ `GpuHealth` và nằm trong
/// device của wgpu, nên `Weak` chết nghĩa là device đã bị huỷ. D3D12 đòi điều đó mới cho tạo device mới trên cùng card.
#[test]
fn nothing_keeps_a_device_lost_in_the_middle_of_a_frame() {
    let _gpu = super::test_gpu();
    let (list, mut text) = (scene(), text_system());
    for stage in [
        Stage::Viewport,
        Stage::Instances,
        Stage::Clip,
        Stage::Path,
        Stage::Mapping,
        Stage::Submit,
    ] {
        let Some(mut window) = Window::open(&MemoryLedger::new()) else {
            return;
        };
        arm(stage, FrameFault::Lost, Arc::clone(&window.health));
        assert_eq!(window.frame(&list, &mut text), None, "{stage:?}");
        assert!(!disarm(), "{stage:?}: khung không tới điểm tiêm");
        assert!(window.close().upgrade().is_none(), "{stage:?}");
    }
}

/// Câu hỏi trước khi thả (issue #311): GPU phần mềm còn khoẻ, và device đã mất ở tầng wgpu, đều được thả.
#[test]
fn a_device_that_answers_may_be_dropped() {
    let _gpu = super::test_gpu();
    let Some(window) = Window::open(&MemoryLedger::new()) else {
        return;
    };
    assert_eq!(safe_to_drop(&window.gpu.core.device), Ok(()));
    lose(&window.gpu.core.device, &window.health);
    assert_eq!(safe_to_drop(&window.gpu.core.device), Ok(()));
    assert!(window.close().upgrade().is_none());
}

/// Issue #390: thả không an toàn thì `Retired::release` để rò device chứ không huỷ nó, và báo lỗi.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_window_device_that_may_not_be_dropped_is_leaked() {
    // Không dùng `test_gpu`: `release` tự lấy khoá GPU, và khoá đó không tái nhập.
    let _watchdog = crate::offscreen::test_watchdog();
    let opened = {
        let _gpu = super::lock::lock_gpu();
        Window::open(&MemoryLedger::new())
    };
    let Some(window) = opened else {
        return;
    };
    let (retired, old) = window.retire();
    REFUSE_DROP.set(true);
    assert_eq!(retired.release(), Err("refused by a test".into()));
    assert!(old.upgrade().is_some(), "device đã bị huỷ");
}

/// Bộ vẽ cửa sổ mở dưới khoá GPU rồi trả khoá: `Retired::release` tự lấy khoá đó, và nó không tái nhập.
#[cfg(not(target_arch = "wasm32"))]
fn open_unlocked() -> Option<Window> {
    let _gpu = super::lock::lock_gpu();
    Window::open(&MemoryLedger::new())
}

/// ADR 0014 9.14: device đã mất thì chỉ `Queue` của nó còn giữ nó. Mất lúc rảnh, và giữa khung (lệnh chưa gửi).
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn only_the_queue_of_a_lost_window_device_is_leaked() {
    let _watchdog = crate::offscreen::test_watchdog();
    let (list, mut text) = (scene(), text_system());
    for stage in [None, Some(Stage::Submit)] {
        let Some(mut window) = open_unlocked() else {
            return;
        };
        {
            let _gpu = super::lock::lock_gpu();
            window.frame(&list, &mut text).expect("khung đầu");
            match stage {
                None => lose(&window.gpu.core.device, &window.health),
                Some(stage) => {
                    arm(stage, FrameFault::Lost, Arc::clone(&window.health));
                    assert_eq!(window.frame(&list, &mut text), None);
                }
            }
        }
        let (retired, old) = window.retire();
        assert_eq!(retired.release(), Ok(()), "{stage:?}");
        assert!(old.upgrade().is_some(), "{stage:?}: `Queue` đã bị huỷ");
        assert_eq!(drop_kept_queues(true), 1, "{stage:?}");
        assert!(old.upgrade().is_none(), "{stage:?}: còn ai khác giữ device");
    }
}

/// Device còn tốt (đóng ứng dụng, bề mặt hỏng) thì bị huỷ như thường.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_healthy_window_device_is_not_leaked() {
    let _watchdog = crate::offscreen::test_watchdog();
    let Some(window) = open_unlocked() else {
        return;
    };
    let (retired, old) = window.retire();
    assert_eq!(retired.release(), Ok(()));
    assert!(old.upgrade().is_none(), "rò device còn tốt");
    assert_eq!(drop_kept_queues(true), 0);
}

/// Trần của tổng số device bị rò: tới lần thứ 8 thì vẫn không huỷ `Queue`, nhưng không cho tạo device nữa.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_eighth_leaked_device_is_the_last() {
    let _watchdog = crate::offscreen::test_watchdog();
    for (before, last) in [(6, false), (7, true)] {
        let Some(window) = open_unlocked() else {
            return;
        };
        lose(&window.gpu.core.device, &window.health);
        let (retired, old) = window.retire();
        PRETEND_KEPT.set(before);
        assert_eq!(retired.release().is_err(), last, "đã rò {before}");
        assert!(old.upgrade().is_some());
        assert_eq!(drop_kept_queues(true), 1);
    }
}

/// Đối chứng của hai test `nothing_keeps_…` và `a_device_that_answers_…`: một bản sao `wgpu::Device` còn sống thì dấu vết còn sống.
#[test]
fn a_device_kept_by_someone_is_noticed() {
    let _gpu = super::test_gpu();
    let Some(window) = Window::open(&MemoryLedger::new()) else {
        return;
    };
    let kept = window.gpu.core.device.clone();
    lose(&kept, &window.health);
    let old = window.close();
    assert!(old.upgrade().is_some(), "`Weak` không phát hiện rò");
    drop(kept);
    assert!(old.upgrade().is_none());
}

/// Nửa con của `a_stuck_release_does_not_block_the_next_renderer`.
#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "chỉ chạy trong tiến trình con: nó làm kẹt khoá GPU của cả tiến trình"]
fn child_abandons_a_stuck_release() {
    use super::release::{STUCK_DRIVER, abandon_release};
    use crate::offscreen::{OffscreenConfig, OffscreenRenderer};

    let _watchdog = super::lock::test_watchdog();
    let config = OffscreenConfig::new().with_prefer_software(true);
    let Some(window) = Window::open(&MemoryLedger::new()) else {
        return;
    };
    let kept = OffscreenRenderer::new(config).expect("bộ vẽ offscreen");
    let (retired, device) = window.retire();
    let driver = STUCK_DRIVER.lock().expect("driver");
    // Hết hạn chờ khi luồng thả còn xếp hàng sau một bộ vẽ khác.
    let queue = super::lock::lock_gpu();
    let releasing = std::thread::spawn(move || retired.release());
    assert!(abandon_release(), "lần thả chưa tới lượt bị bỏ quên");
    drop(queue);
    let next = OffscreenRenderer::new(config).err();
    assert!(matches!(next, Some(Error::Device(_))), "{next:?}");
    drop(kept);
    assert!(device.strong_count() > 0, "driver chưa trả lời mà đã thả");

    drop(driver);
    assert_eq!(releasing.join().expect("luồng thả"), Ok(()));
    assert_eq!(device.strong_count(), 0);
    assert!(!abandon_release(), "không còn lần thả nào");
    OffscreenRenderer::new(config).expect("khoá GPU dùng lại được");
    println!("RECOVERED");
}

/// Đóng cửa sổ khi driver treo (issue #311): luồng thả còn giữ khoá GPU, nên bộ vẽ kế tiếp nhận lỗi và bộ vẽ đang có bị huỷ mà
/// không chờ. Driver sống lại thì khoá dùng lại được.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_stuck_release_does_not_block_the_next_renderer() {
    let _gpu = super::lock::test_gpu();
    let out = std::process::Command::new(std::env::current_exe().expect("current_exe"))
        .args([
            "--exact",
            "gpu::window_recovery_tests::child_abandons_a_stuck_release",
            "--ignored",
            "--nocapture",
        ])
        .output()
        .expect("chạy tiến trình con");
    let text = String::from_utf8_lossy(&out.stdout);
    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{}\n{text}\n{errors}", out.status);
    if text.contains("SKIPPED") {
        println!("SKIPPED: no software adapter");
    } else {
        assert!(text.contains("RECOVERED"), "{text}\n{errors}");
    }
}
