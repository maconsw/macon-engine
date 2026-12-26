//! Pipeline vẽ theo số mẫu (WP-MSAA b2, mục 3.8): bảng `PerSamples` tạo mỗi biến thể (1 hoặc 4 mẫu) đúng một lần
//! và chỉ khi được hỏi; bộ vẽ ở cấu hình `Msaa::Off` chỉ tạo biến thể 1 mẫu, mỗi loại một
//! lần. Số pipeline đếm bằng bộ đếm chỉ có ở bản test của `gpu::pipeline` (`created_pipelines`): mỗi lời gọi
//! `create_render_pipeline` của các hàm `create_*_pipeline` cộng một, theo số mẫu. Mỗi hàm `create_*_pipeline`
//! dựng được pipeline dùng trong pass có đúng số mẫu được hỏi (đường vẽ 4 mẫu: `offscreen::msaa_tests`, b3).
//!
//! Test GPU dựng bộ vẽ bằng `Gpu::new` trên adapter phần mềm (như `format_tests`), đích `Rgba8UnormSrgb` như
//! đích offscreen công khai.

use std::cell::Cell;

use super::clip::pipelines::record_layout;
use super::context::Gpu;
use super::pipeline::{
    LAYER_WGSL, PerSamples, create_image_pipeline, create_paint_rect_pipeline,
    create_path_pipeline, create_rect_pipeline, create_shadow_pipeline,
    create_textured_quad_pipeline, created_pipelines, image_sampler_layout, image_texture_layout,
    paint_buffer_layout, texture_sampler_layout,
};
use super::quads::{camera_layout, create_quad_group_pipeline};
use super::scope::with_frame_scopes;
use super::targets::book::MSAA_SAMPLES;
use crate::display_list::{DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, Spread};
use crate::text::{TextStyle, TextSystem};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const SURFACE: (u32, u32) = (96, 48);
/// Số loại pipeline vẽ của bộ vẽ (2.1): hình, gradient, bóng, chữ, chữ màu, ghép viewport.
const KINDS: u64 = 6;

/// Mỗi số mẫu được hỏi nhiều lần: hàm tạo chạy đúng một lần cho mỗi số mẫu, nhận đúng số mẫu được hỏi, và hỏi
/// một số mẫu không tạo số mẫu kia.
#[test]
fn per_samples_creates_each_variant_once() {
    let calls = Cell::new(0u32);
    let create = |samples: u32| {
        calls.set(calls.get() + 1);
        samples * 10
    };
    let mut table = PerSamples::default();
    assert_eq!(table.get(1), None, "bảng mới rỗng");
    assert_eq!(table.get(4), None, "bảng mới rỗng");
    for _ in 0..3 {
        assert_eq!(table.ensure(1, create), Some(&10));
    }
    assert_eq!(calls.get(), 1, "1 mẫu: tạo đúng một lần");
    assert_eq!(table.get(4), None, "hỏi 1 mẫu không tạo 4 mẫu");
    for _ in 0..3 {
        assert_eq!(table.ensure(4, create), Some(&40));
    }
    assert_eq!(calls.get(), 2, "4 mẫu: tạo đúng một lần");
    assert_eq!((table.get(1), table.get(4)), (Some(&10), Some(&40)));
    assert_eq!(table.ensure(1, create), Some(&10));
    assert_eq!(calls.get(), 2, "có rồi thì không tạo lại");
}

pub(super) fn software_device() -> Option<(wgpu::Device, wgpu::Queue)> {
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
        return None;
    };
    Some(pollster::block_on(adapter.request_device(&Default::default())).expect("device"))
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Cảnh dùng mọi loại pipeline: hình màu đặc, hình gradient, hình có bóng, chữ và một viewport (ghép). Chữ màu
/// không cần glyph màu: pipeline của nó tạo cùng bộ vẽ.
fn every_pipeline_scene() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(rect(2.0, 2.0, 20.0, 10.0), Color::WHITE));
    let gradient = LinearGradient::new(
        Point::new(24.0, 0.0),
        Point::new(44.0, 0.0),
        vec![
            GradientStop::new(0.0, Color::rgb(1.0, 0.0, 0.0)),
            GradientStop::new(1.0, Color::rgb(0.0, 0.0, 1.0)),
        ],
        Spread::Clamp,
    )
    .expect("gradient");
    list.push_rect(
        RectPrimitive::new(rect(24.0, 2.0, 20.0, 10.0), Color::WHITE)
            .with_paint(Paint::Linear(gradient)),
    );
    list.push_rect(
        RectPrimitive::new(rect(50.0, 4.0, 16.0, 8.0), Color::rgb(0.9, 0.9, 0.2)).with_shadow(
            BoxShadow::new(Point::new(2.0, 2.0), 2.0, Color::new(0.0, 0.0, 0.0, 0.6)),
        ),
    );
    list.push_text(TextPrimitive::new(
        Point::new(2.0, 20.0),
        "Đặng",
        Color::WHITE,
        TextStyle::new(14.0),
    ));
    let mut content = DisplayList::new();
    content.push_rect(RectPrimitive::new(
        rect(2.0, 2.0, 8.0, 8.0),
        Color::rgb(0.0, 1.0, 0.0),
    ));
    list.push_viewport(ViewportPrimitive::new(
        rect(60.0, 20.0, 24.0, 20.0),
        Color::rgb(0.2, 0.2, 0.3),
        content,
    ));
    list
}

/// Biến thể đang có của sáu bảng pipeline: `(tên, có 1 mẫu, có 4 mẫu)`.
fn variants(gpu: &Gpu) -> [(&'static str, bool, bool); 6] {
    let has = |samples| {
        [
            gpu.core.rect_pipelines.get(samples).is_some(),
            gpu.paint.pipeline(samples).is_some(),
            gpu.shadow.pipeline(samples).is_some(),
            gpu.text.pipelines.get(samples).is_some(),
            gpu.text.color_pipelines.get(samples).is_some(),
            gpu.targets.pipelines.get(samples).is_some(),
        ]
    };
    let (one, four) = (has(1), has(4));
    let names = [
        "rect",
        "paint rect",
        "shadow",
        "text",
        "text color",
        "viewport blit",
    ];
    std::array::from_fn(|i| (names[i], one[i], four[i]))
}

/// Biến thể 1 mẫu của hai pipeline tạo lười (gradient, bóng): `(có gradient, có bóng)`.
fn lazy_single_sample(gpu: &Gpu) -> (bool, bool) {
    (
        gpu.paint.pipeline(1).is_some(),
        gpu.shadow.pipeline(1).is_some(),
    )
}

/// I-1, MS-18, MS-42: ở `Off`, bộ vẽ vẽ ba khung dùng đủ sáu loại pipeline mà chỉ tạo biến thể 1 mẫu, mỗi loại
/// đúng một lần (6 pipeline, như `main`). Theo từng thời điểm: ngay sau `Gpu::new` đúng bốn pipeline 1 mẫu (hình,
/// chữ, chữ màu, ghép) và hai ô gradient, bóng còn rỗng; sau khung đầu (có gradient và bóng) hai biến thể đó đã có
/// và tổng là 6; hai khung sau không tạo thêm. Không biến thể 4 mẫu nào được tạo. In một dòng
/// `MEASURED msaa pipelines` để ghi số đếm vào `changes/WP-MSAA.md` mục 10.
#[test]
fn off_creates_only_single_sample_pipelines() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let before = created_pipelines();
    let created_since = |before: (u64, u64)| {
        let now = created_pipelines();
        (now.0 - before.0, now.1 - before.1)
    };
    let mut gpu = Gpu::new(device.clone(), queue.clone(), FORMAT).expect("bộ vẽ");
    let at_creation = created_since(before);
    assert_eq!(
        at_creation,
        (KINDS - 2, 0),
        "ngay sau Gpu::new: đúng bốn pipeline 1 mẫu (hình, chữ, chữ màu, ghép), không pipeline nhiều mẫu"
    );
    assert_eq!(
        lazy_single_sample(&gpu),
        (false, false),
        "ngay sau Gpu::new: gradient và bóng chưa tạo (tạo ở khung đầu cần chúng)"
    );
    let mut text =
        TextSystem::with_font_data(crate::gpu::damage_tests::FONT.to_vec()).expect("font thử");
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pipeline test output"),
        size: wgpu::Extent3d {
            width: SURFACE.0,
            height: SURFACE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let list = every_pipeline_scene();
    let mut after_first_frame = (0, 0);
    for frame in 0..3 {
        let ((), errors) = with_frame_scopes(&device, || {
            let atlas_full = gpu.draw(&view, Color::BLACK, &list, Some(&mut text), 1.0, SURFACE);
            assert!(!atlas_full, "khung {frame}: atlas glyph không đầy");
            gpu.submit_frame(&crate::time::Instant::now);
        });
        assert_eq!(errors, Default::default(), "khung {frame} không lỗi GPU");
        assert_eq!(
            lazy_single_sample(&gpu),
            (true, true),
            "sau khung {frame} (có gradient và bóng): đã có biến thể 1 mẫu của gradient và bóng"
        );
        let created = created_since(before);
        if frame == 0 {
            after_first_frame = created;
        }
        assert_eq!(
            created,
            (KINDS, 0),
            "sau khung {frame}: mỗi loại pipeline đúng một biến thể 1 mẫu, không tạo thêm ở khung sau"
        );
    }
    let stats = gpu.stats();
    assert_eq!(
        (
            stats.diagnostics.effects_skipped,
            stats.diagnostics.viewports_skipped
        ),
        (0, 0),
        "cảnh vẽ đủ gradient, bóng và viewport"
    );
    let created = created_since(before);
    println!(
        "MEASURED msaa pipelines off at_creation={} after_first_frame={} after_three_frames={} \
         single_sample={} multisample={}",
        at_creation.0 + at_creation.1,
        after_first_frame.0 + after_first_frame.1,
        created.0 + created.1,
        created.0,
        created.1
    );
    for (name, one, four) in variants(&gpu) {
        assert!(one, "{name}: thiếu biến thể 1 mẫu");
        assert!(!four, "{name}: Off có biến thể 4 mẫu");
    }
}

/// Mỗi pipeline của `create_*_pipeline` (`samples` mẫu) trong một pass vẽ lên đích `pass_samples` mẫu: lỗi
/// validation của wgpu, nếu có.
fn pipelines_in_pass(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    samples: u32,
    pass_samples: u32,
    clipped: bool,
) -> Option<String> {
    let layout = texture_sampler_layout(device);
    let paint_layout = paint_buffer_layout(device);
    let images = [image_texture_layout(device), image_sampler_layout(device)];
    let ((), errors) = with_frame_scopes(device, || {
        let clip = clipped.then(|| record_layout(device));
        let clip = clip.as_ref();
        let cameras = camera_layout(device);
        let pipelines = [
            create_rect_pipeline(device, FORMAT, samples, false, clip),
            create_rect_pipeline(device, FORMAT, samples, true, clip),
            create_paint_rect_pipeline(device, FORMAT, samples, &paint_layout, clip),
            create_path_pipeline(device, FORMAT, samples, &paint_layout, clip),
            create_shadow_pipeline(device, FORMAT, samples, clip),
            create_textured_quad_pipeline(
                device,
                FORMAT,
                &layout,
                "text",
                include_str!("text.wgsl"),
                samples,
                clip,
            ),
            create_textured_quad_pipeline(
                device,
                FORMAT,
                &layout,
                "text color",
                include_str!("text_color.wgsl"),
                samples,
                clip,
            ),
            create_textured_quad_pipeline(
                device,
                FORMAT,
                &layout,
                "viewport blit",
                include_str!("blit.wgsl"),
                samples,
                clip,
            ),
            create_textured_quad_pipeline(
                device,
                FORMAT,
                &layout,
                "layer mask",
                LAYER_WGSL,
                samples,
                clip,
            ),
            create_image_pipeline(device, FORMAT, images.each_ref(), samples, clip),
            create_quad_group_pipeline(device, FORMAT, &cameras, samples, clip, false),
            create_quad_group_pipeline(device, FORMAT, &cameras, samples, clip, true),
        ];
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pipeline samples target"),
            size: wgpu::Extent3d {
                width: 8,
                height: 8,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: pass_samples,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pipeline samples"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                ..Default::default()
            });
            for pipeline in &pipelines {
                pass.set_pipeline(pipeline);
            }
        }
        queue.submit([encoder.finish()]);
    });
    assert!(!errors.out_of_memory, "không hết bộ nhớ");
    errors.validation
}

/// Mọi hàm `create_*_pipeline` dùng số mẫu được hỏi: pipeline 1 mẫu và 4 mẫu (hình, gradient, path, bóng, chữ, chữ màu,
/// ghép, ghép lớp có hình, ảnh), và biến thể có clip bo góc của chúng (WP-CLIP), đặt được trong pass có cùng số mẫu mà wgpu không báo lỗi. Đối chứng: pipeline 1 mẫu trong pass 4 mẫu là
/// lỗi validation, nên phép kiểm thấy được số mẫu sai.
#[test]
fn each_pipeline_builds_for_one_and_four_samples() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    for (samples, clipped) in [
        (1, false),
        (MSAA_SAMPLES, false),
        (1, true),
        (MSAA_SAMPLES, true),
    ] {
        let error = pipelines_in_pass(&device, &queue, samples, samples, clipped);
        assert_eq!(
            error, None,
            "pipeline {samples} mẫu trong pass {samples} mẫu, clip bo góc: {clipped}"
        );
    }
    let mismatch = pipelines_in_pass(&device, &queue, 1, MSAA_SAMPLES, false);
    assert!(
        mismatch.is_some(),
        "đối chứng: pipeline 1 mẫu trong pass 4 mẫu phải là lỗi validation"
    );
}

/// M2: bộ vẽ mới và danh sách không ảnh (kể cả ảnh không vẽ được) không tạo pipeline, sampler hay buffer nào của ảnh; khung
/// đầu có ảnh vẽ được tạo đúng một pipeline, khung sau không tạo thêm.
#[test]
fn lists_without_images_create_no_image_pipeline() {
    use crate::display_list::{ImagePrimitive, ImageSampling};
    use crate::graphics::image::DecodedImage;

    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let mut gpu = Gpu::new(device.clone(), queue, FORMAT).expect("bộ vẽ");
    let pixels = DecodedImage::from_rgba8(1, 1, vec![255; 4]).expect("image");
    let texture = gpu.create_texture(&pixels).expect("create");
    let target = crate::gpu::unpremultiply::surface_stand_in(&device, SURFACE);
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut plain = DisplayList::new();
    plain.push_rect(RectPrimitive::new(rect(2.0, 2.0, 9.0, 9.0), Color::WHITE));
    let mut hidden = plain.clone();
    let image = ImagePrimitive::new(texture, rect(4.0, 4.0, 8.0, 8.0));
    hidden.push_image(image.with_opacity(0.0));
    let mut shown = plain.clone();
    shown.push_image(image);
    // (danh sách, đã có pipeline và sampler, pipeline tạo ở khung này, buffer tạo ở khung này)
    for (name, list, ready, pipelines, buffers) in [
        ("không ảnh", &plain, false, 0, 1),
        ("ảnh ẩn", &hidden, false, 0, 1),
        ("có ảnh", &shown, true, 1, 2),
        ("có ảnh, khung hai", &shown, true, 0, 2),
        ("lại không ảnh", &plain, true, 0, 1),
    ] {
        let created = created_pipelines();
        let count = |gpu: &Gpu| {
            let counter = &gpu.acct.buffers_created;
            counter.load(std::sync::atomic::Ordering::Relaxed)
        };
        let before = count(&gpu);
        let ((), errors) = with_frame_scopes(&device, || {
            gpu.draw(&view, Color::BLACK, list, None, 1.0, SURFACE);
            gpu.submit_frame(&crate::time::Instant::now);
        });
        assert_eq!(errors, Default::default(), "{name}");
        let now = created_pipelines();
        assert_eq!(
            (now.0 - created.0, now.1 - created.1),
            (pipelines, 0),
            "{name}"
        );
        assert_eq!(count(&gpu) - before, buffers, "{name}: buffer");
        assert_eq!(gpu.image.pipeline(1).is_some(), ready, "{name}: pipeline");
        assert!(gpu.image.pipeline(4).is_none(), "{name}: pipeline 4 mẫu");
        for sampling in [ImageSampling::Linear, ImageSampling::Nearest] {
            assert_eq!(
                gpu.image.sampler(sampling).is_some(),
                ready,
                "{name}: sampler"
            );
        }
    }
}

/// #241: danh sách chỉ có hình thường không bao giờ tạo hay dùng pipeline hình mỏng; khung đầu có hình mỏng tạo đúng một, khung
/// sau không tạo thêm. Hình mỏng cũng không chặt lượt vẽ.
#[test]
fn only_thin_rects_create_the_thin_rect_pipeline() {
    let _gpu = crate::gpu::test_gpu();
    let Some((device, queue)) = software_device() else {
        return;
    };
    let mut gpu = Gpu::new(device.clone(), queue, FORMAT).expect("bộ vẽ");
    let target = crate::gpu::unpremultiply::surface_stand_in(&device, SURFACE);
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut plain = DisplayList::new();
    plain.push_rect(RectPrimitive::new(rect(2.0, 2.0, 9.0, 1.0), Color::WHITE));
    let mut thin = plain.clone();
    thin.push_rect(RectPrimitive::new(rect(2.0, 5.0, 9.0, 0.5), Color::WHITE));
    thin.push_rect(RectPrimitive::new(rect(2.0, 8.0, 9.0, 9.0), Color::WHITE));
    for (name, list, ready, pipelines) in [
        ("hình thường", &plain, false, 0),
        ("có hình mỏng", &thin, true, 1),
        ("có hình mỏng, khung hai", &thin, true, 0),
        ("lại hình thường", &plain, true, 0),
    ] {
        let before = created_pipelines();
        let ((), errors) = with_frame_scopes(&device, || {
            gpu.draw(&view, Color::BLACK, list, None, 1.0, SURFACE);
            gpu.submit_frame(&crate::time::Instant::now);
        });
        assert_eq!(errors, Default::default(), "{name}");
        let now = created_pipelines();
        assert_eq!(
            (now.0 - before.0, now.1 - before.1),
            (pipelines, 0),
            "{name}"
        );
        let made = gpu.core.thin_rect_pipelines.get(1).is_some();
        assert_eq!(made, ready, "{name}: pipeline hình mỏng");
    }
}
