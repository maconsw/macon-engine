//! Mỗi khung gửi lên queue bao nhiêu lần, tính cả những lần wgpu tự gửi (issue #283): đường cửa sổ, và phép đếm dùng chung
//! với đường offscreen (`offscreen/submit_tests.rs`).
//!
//! `FrameWork::submits` chỉ đếm `Gpu::submit_frame`. Ở đây đọc chỉ số submit của chính wgpu, nên thấy cả submit nội bộ
//! của nó. wgpu 31 cấp một chỉ số cho mỗi `Queue::submit`, mỗi `on_submitted_work_done` và mỗi `map_async`; hai lời gọi sau
//! chỉ gửi thật khi còn lệnh `write_*` chưa gửi. Vì vậy hiệu chỉ số là **chặn trên** của số lần gửi. Test khoá đúng
//! giá trị: thêm một lần gửi ở bất cứ đâu, kể cả trong wgpu, là đỏ. `present` không có ở đây (không có swapchain thật);
//! xem `changes/SOAK-RSS.md` mục 8.

use std::sync::Arc;

use super::context::Gpu;
use super::growth_tests::{SIZE, pixels, text_system};
use super::surface::{WindowGpu, begin_attempt, settle_frame, window_gpu};
use super::textures::MAX_PENDING_UPLOAD_BYTES;
use super::unpremultiply::{FORMAT, surface_stand_in};
use crate::display_list::{DisplayList, ImagePrimitive, RectPrimitive, TextPrimitive};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::image::DecodedImage;
use crate::graphics::msaa::Msaa;
use crate::graphics::texture::TextureHandle;
use crate::profile::ProfileLevel;
use crate::resource::GpuHealth;
use crate::text::{TextStyle, TextSystem};
use crate::time::Instant;

/// Chỉ số của một submit rỗng gửi ngay bây giờ. Hai lần gọi cách nhau `n + 1` thì ở giữa wgpu đã cấp `n` chỉ số. Người gọi
/// giữ khoá GPU.
pub(crate) fn index_now(queue: &wgpu::Queue) -> u64 {
    let index = queue.submit([]).expect("chỉ số submit của wgpu native");
    // Trường không công khai; `Debug` là chỗ duy nhất đọc được nó.
    let text = format!("{index:?}");
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    digits
        .parse()
        .unwrap_or_else(|e| panic!("không đọc được chỉ số từ {text:?}: {e}"))
}

/// Một hình và chữ `text`, cộng ảnh `texture` nếu có.
pub(crate) fn scene(text: &str, texture: Option<TextureHandle>) -> DisplayList {
    let area = Rect::new(Point::new(4.0, 30.0), Size::new(12.0, 8.0));
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(area, Color::rgb(0.2, 0.6, 0.9)));
    list.push_text(TextPrimitive::new(
        Point::new(2.0, 2.0),
        text,
        Color::WHITE,
        TextStyle::new(12.0),
    ));
    if let Some(texture) = texture {
        list.push_image(ImagePrimitive::new(texture, area));
    }
    list
}

/// Bộ vẽ cửa sổ với một texture thay cho ảnh của swapchain.
struct Window {
    gpu: Gpu,
    health: Arc<GpuHealth>,
    text: TextSystem,
    attempt: u64,
}

impl Window {
    fn open() -> Option<Self> {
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
        let alpha = [wgpu::CompositeAlphaMode::Opaque];
        let WindowGpu { gpu, .. } =
            window_gpu(&adapter, &[FORMAT], &alpha, Msaa::Off, &health).expect("window renderer");
        Some(Self {
            gpu,
            health,
            text: text_system(),
            attempt: 0,
        })
    }

    /// Một khung như `Renderer::render`, không có present; trả `FrameWork::submits`.
    fn frame(&mut self, list: &DisplayList) -> u32 {
        self.attempt += 1;
        begin_attempt(&mut self.gpu, &self.health, self.attempt, ProfileLevel::Off);
        self.gpu.open_texture_attempt();
        let target = surface_stand_in(&self.gpu.core.device, SIZE);
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        self.gpu
            .draw(&view, Color::BLACK, list, Some(&mut self.text), 1.0, SIZE);
        self.gpu.submit_frame(&Instant::now);
        settle_frame(&mut self.gpu, None, false);
        self.gpu.end_attempt().submits
    }

    /// Chạy `work` và so (chỉ số wgpu, submit khung của engine) với `expected`.
    fn count(&mut self, what: &str, expected: (u64, u32), work: impl FnOnce(&mut Self) -> u32) {
        let queue = self.gpu.core.queue.clone();
        let before = index_now(&queue);
        let submits = work(self);
        let indices = index_now(&queue) - before - 1;
        println!("MEASURED submits path=window case={what} indices={indices} frame={submits}");
        assert_eq!((indices, submits), expected, "{what}");
    }
}

/// Khung cửa sổ gửi đúng một lần, dù có glyph mới, ảnh mới hay không có gì đổi. Lần gửi thứ hai chỉ có khi upload chờ vượt
/// [`MAX_PENDING_UPLOAD_BYTES`].
#[test]
fn a_window_frame_reaches_the_queue_once() {
    let _gpu = super::test_gpu();
    let Some(mut window) = Window::open() else {
        return;
    };
    let still = scene("Abc", None);
    window.count("first", (1, 1), |w| w.frame(&still));
    window.count("unchanged", (1, 1), |w| w.frame(&still));
    window.count("new_glyphs", (1, 1), |w| w.frame(&scene("xyz", None)));

    // Còn upload chờ: khung đăng ký một callback, chỉ số thứ hai, không gửi gì.
    let mut texture = None;
    window.count("image_upload", (2, 1), |w| {
        let made = w.gpu.create_texture(&pixels(1)).expect("create");
        w.gpu
            .update_texture(made, (0, 0), &pixels(2))
            .expect("update");
        texture = Some(made);
        w.frame(&scene("Abc", texture))
    });
    let device = window.gpu.core.device.clone();
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    window.count("image_unchanged", (1, 1), |w| {
        w.frame(&scene("Abc", texture))
    });

    // Upload chờ đầy trần: lần ghi kế gửi và chờ GPU một lần (`wait_idle`), rồi khung gửi một lần và đăng ký callback.
    let side = 4096;
    let large =
        DecodedImage::from_rgba8(side, side, vec![255; (side * side * 4) as usize]).expect("image");
    assert_eq!(large.rgba().len() as u64, MAX_PENDING_UPLOAD_BYTES);
    window.count("upload_over_cap", (3, 1), |w| {
        w.gpu.create_texture(&large).expect("large");
        w.gpu.create_texture(&pixels(3)).expect("one more");
        w.frame(&still)
    });
}
