//! Vẽ lâu ở trạng thái ổn định thì không gì của engine lớn dần (issue #283): đường cửa sổ, và phần đếm dùng chung với đường
//! offscreen (`offscreen/growth_tests.rs`).
//!
//! Đếm trên adapter phần mềm, sau khi GPU đã rảnh: cấp phát GPU còn sống mà wgpu báo (`generate_allocator_report`: buffer và
//! texture), số liệu của engine, và số đối tượng wgpu còn sống (bind group, view, encoder, query set, ...) nếu wgpu được
//! biên dịch với bộ đếm; thiếu bộ đếm thì test in `counters=off` và chỉ so hai phần đầu:
//!
//! ```sh
//! cargo test -p macon-engine --lib --features wgpu/counters growth_tests -- --nocapture
//! ```
//!
//! Không thấy được: bộ nhớ của driver, và cấp phát heap của Rust (allocator đếm cần `unsafe`); xem `changes/SOAK-RSS.md`.

use std::sync::Arc;

use super::context::Gpu;
use super::scope::with_frame_scopes;
use super::surface::{WindowGpu, begin_attempt, settle_frame, window_gpu};
use super::unpremultiply::{FORMAT, surface_stand_in};
use super::window_recovery_tests::{EMOJI, LATIN, every_kind};
use crate::display_list::{DisplayList, PathPrimitive, RectPrimitive, TextPrimitive};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::image::DecodedImage;
use crate::graphics::msaa::Msaa;
use crate::graphics::path::{FillRule, PathBuilder};
use crate::graphics::texture::TextureHandle;
use crate::memory::MemoryLedger;
use crate::profile::ProfileLevel;
use crate::resource::GpuHealth;
use crate::text::{TextStyle, TextSystem};
use crate::time::Instant;

/// Cỡ khung (pixel).
pub(crate) const SIZE: (u32, u32) = (64, 48);
/// Số khung của mỗi test. Giữ nhỏ: test GPU khác chờ khoá có hạn (`LOCK_WAIT_SECS`). Lượt dài hơn: `changes/SOAK-RSS.md` 7.3.
pub(crate) const FRAMES: u64 = 1000;
/// Đếm một lần mỗi chừng này khung; lần đầu là khởi động, không so.
pub(crate) const WINDOW: u64 = 200;
/// Cảnh lặp lại sau chừng này khung, nên mọi cache có trạng thái ổn định. Chia hết `WINDOW`.
const PERIOD: u64 = 8;

/// Những gì còn sống tại một thời điểm: (tên, số lượng).
pub(crate) type Census = Vec<(&'static str, i64)>;

/// Đếm sau khi GPU xong mọi việc đã gửi. Người gọi giữ khoá GPU.
pub(crate) fn census(gpu: &mut Gpu) -> Census {
    let device = gpu.core.device.clone();
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    gpu.textures.drain_progress();
    let report = device
        .generate_allocator_report()
        .expect("backend phải báo được cấp phát, nếu không test không đo gì");
    let stats = gpu.stats();
    let (results, damage) = gpu.textures.metadata_len();
    let hal = device.get_internal_counters().hal;
    vec![
        ("cấp phát GPU", report.allocations.len() as i64),
        ("byte GPU", report.total_allocated_bytes as i64),
        ("byte engine giữ", stats.gpu_bytes_held as i64),
        ("byte chờ thả", stats.pending_release_bytes as i64),
        ("glyph", stats.glyph_cache_entries as i64),
        ("kết quả texture chờ", results as i64),
        ("damage texture chờ", damage as i64),
        ("buffers", hal.buffers.read() as i64),
        ("textures", hal.textures.read() as i64),
        ("texture_views", hal.texture_views.read() as i64),
        ("bind_groups", hal.bind_groups.read() as i64),
        ("bind_group_layouts", hal.bind_group_layouts.read() as i64),
        ("pipeline_layouts", hal.pipeline_layouts.read() as i64),
        ("render_pipelines", hal.render_pipelines.read() as i64),
        ("shader_modules", hal.shader_modules.read() as i64),
        ("samplers", hal.samplers.read() as i64),
        ("command_encoders", hal.command_encoders.read() as i64),
        ("query_sets", hal.query_sets.read() as i64),
        ("fences", hal.fences.read() as i64),
    ]
}

/// Mọi lần đếm sau khởi động phải bằng nhau, và phép đếm phải thấy được một buffer bị giữ thêm.
pub(crate) fn assert_flat(path: &str, gpu: &mut Gpu, samples: &[Census]) {
    let [_, steady, later @ ..] = samples else {
        panic!("{path}: cần ít nhất hai lần đếm");
    };
    assert!(!later.is_empty(), "{path}: không có gì để so");
    let counted = steady.iter().any(|&(n, v)| n == "buffers" && v > 0);
    println!(
        "growth path={path} frames={FRAMES} counters={} {steady:?}",
        if counted { "on" } else { "off" }
    );
    for (i, sample) in later.iter().enumerate() {
        assert_eq!(sample, steady, "{path}: lần đếm {} khác lần 2", i + 3);
    }
    let _kept = gpu.core.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("kept"),
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    assert_ne!(&census(gpu), steady, "{path}: phép đếm mù");
}

/// Font chữ và emoji màu của test.
pub(crate) fn text_system() -> TextSystem {
    let mut text = TextSystem::with_font_data(LATIN.to_vec()).expect("font");
    text.load_font(EMOJI.to_vec()).expect("emoji");
    text
}

/// Ảnh 4 x 4 một màu.
pub(crate) fn pixels(level: u8) -> DecodedImage {
    DecodedImage::from_rgba8(4, 4, [level, 90, 40, 255].repeat(16)).expect("image")
}

/// Các cảnh vẽ xoay vòng, dựng một lần. Dựng lại path mỗi khung thì mỗi path là một khoá mới của cache lưới, và cache lớn dần
/// tới trần của nó (`PATH_CACHE_BYTES`): đúng thiết kế, nhưng không phải trạng thái ổn định.
pub(crate) fn scenes(texture: TextureHandle) -> Vec<DisplayList> {
    (0..PERIOD).map(|index| scene(index, texture)).collect()
}

/// Cảnh thứ `index` của vòng: mọi loại lượt vẽ (bật tắt clip bo góc), cộng hình, path và chữ khác nhau ở mỗi cảnh.
fn scene(index: u64, texture: TextureHandle) -> DisplayList {
    let step = index as f32;
    let mut list = every_kind(texture, index.is_multiple_of(2));
    list.push_rect(RectPrimitive::new(
        Rect::new(Point::new(step * 4.0, 10.0), Size::new(9.0, 7.0)),
        Color::new(0.1, 0.4, 0.9, 0.5),
    ));
    let mut path = PathBuilder::new();
    path.move_to(Point::new(5.0, 30.0));
    path.line_to(Point::new(40.0 + step, 28.0));
    path.line_to(Point::new(20.0, 46.0));
    path.close();
    list.push_path(PathPrimitive::fill(
        path.finish().expect("path"),
        FillRule::NonZero,
        Color::rgb(0.2, 0.9, 0.4),
    ));
    list.push_text(TextPrimitive::new(
        Point::new(2.0, 2.0),
        format!("Phở {index}"),
        Color::WHITE,
        TextStyle::new(12.0),
    ));
    list
}

/// Đường cửa sổ: mỗi khung một texture bề mặt mới (thay cho swapchain), `PostMultiplied` và `X4`, timer GPU bật, ghi một
/// texture và tạo rồi huỷ một texture khác. Chờ GPU mỗi hai khung như một swapchain hai ảnh; không ai lấy báo cáo texture.
#[test]
fn a_long_steady_window_run_keeps_nothing() {
    let _gpu = super::test_gpu();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        force_fallback_adapter: true,
        ..Default::default()
    })) else {
        assert!(
            std::env::var_os("MACON_REQUIRE_GPU").is_none(),
            "MACON_REQUIRE_GPU set but no software adapter"
        );
        println!("SKIPPED: no software adapter");
        return;
    };
    let health = Arc::new(GpuHealth::default());
    let alpha = [wgpu::CompositeAlphaMode::PostMultiplied];
    let WindowGpu {
        mut gpu, mut post, ..
    } = window_gpu(&adapter, &[FORMAT], &alpha, Msaa::X4, &health).expect("window renderer");
    assert!(post.is_some(), "phải qua pass chia alpha");
    gpu.attach_memory(&MemoryLedger::new()).expect("ledger");
    let device = gpu.core.device.clone();
    let mut text = text_system();
    let texture = gpu.create_texture(&pixels(0)).expect("texture");
    let lists = scenes(texture);

    let mut samples = Vec::new();
    for frame in 1..=FRAMES {
        let level = (frame % PERIOD) as u8;
        gpu.update_texture(texture, (0, 0), &pixels(level))
            .expect("update");
        let brief = gpu.create_texture(&pixels(level)).expect("texture ngắn");
        gpu.destroy_texture(brief).expect("destroy");

        let errors = begin_attempt(&mut gpu, &health, frame, ProfileLevel::GpuTimings);
        assert_eq!(errors, Default::default());
        gpu.open_texture_attempt();
        let list = &lists[(frame % PERIOD) as usize];
        let (drawn, errors) = with_frame_scopes(&device, || {
            let target = surface_stand_in(&device, SIZE);
            let view = target.create_view(&wgpu::TextureViewDescriptor::default());
            let drawn = post.as_mut().expect("post").draw(
                &mut gpu,
                &view,
                SIZE,
                Color::BLACK,
                list,
                Some(&mut text),
                1.0,
                SIZE,
            );
            gpu.submit_frame(&Instant::now);
            drawn
        });
        assert_eq!((drawn, errors), (Some(false), Default::default()));
        settle_frame(&mut gpu, post.as_mut(), false);
        gpu.end_attempt();
        if frame.is_multiple_of(2) {
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
        }
        if frame.is_multiple_of(WINDOW) {
            samples.push(census(&mut gpu));
        }
    }
    assert_flat("window", &mut gpu, &samples);
}
