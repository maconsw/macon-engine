//! H8: vòng đời tài nguyên GPU/cache qua nhiều khung, đo bằng `ResourceStats`.

mod common;

use macon_engine::display_list::{
    ClipGroup, ClipShape, DisplayList, ImagePrimitive, RectPrimitive, TextPrimitive,
    ViewportPrimitive,
};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::image::DecodedImage;
use macon_engine::graphics::texture::{PixelRegion, TextureHandle};
use macon_engine::offscreen::OffscreenRenderer;
use macon_engine::profile::ProfileLevel;
use macon_engine::text::{TextStyle, TextSystem};

fn renderer() -> Option<OffscreenRenderer> {
    common::renderer(true)
}

fn rect(w: f32, h: f32) -> Rect {
    Rect::new(Point::new(4.0, 4.0), Size::new(w, h))
}

fn scene(viewport_w: f32) -> DisplayList {
    let mut inner = DisplayList::new();
    inner.push_rect(RectPrimitive::new(rect(10.0, 10.0), Color::WHITE));
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(rect(20.0, 20.0), Color::WHITE));
    list.push_viewport(ViewportPrimitive::new(
        rect(viewport_w, 30.0),
        Color::BLACK,
        inner,
    ));
    list
}

const SIZE: Size = Size::new(200.0, 80.0);

#[test]
fn static_viewport_scene_reuses_its_texture_across_frames() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    for _ in 0..100 {
        r.render(&scene(60.0), SIZE, 1.0, Color::BLACK, None)
            .unwrap();
    }
    let stats: macon_engine::ResourceStats = r.resource_stats(); // kiểu phải gọi được tên từ ngoài crate
    eprintln!("static 100 frames: {stats:?}");
    assert_eq!(stats.viewport_textures, 1);
    assert_eq!(stats.viewport_textures_created, 1, "{stats:?}");
}

#[test]
fn resizing_viewport_every_frame_does_not_accumulate_textures() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    for i in 0..100 {
        r.render(&scene(20.0 + i as f32), SIZE, 1.0, Color::BLACK, None)
            .unwrap();
    }
    let stats = r.resource_stats();
    eprintln!("resizing 100 frames: {stats:?}");
    // Từ WP-RT1 RT1-b bước b5 pool giữ texture rảnh tối đa `N_IDLE = 2` khung (ADR 0015 QĐ-5): một texture
    // đang dùng cộng tối đa hai texture rảnh, không tăng theo số khung.
    assert!((1..=3).contains(&stats.viewport_textures), "{stats:?}");
    // Viewport biến mất quá `N_IDLE` khung: pool không còn texture nào.
    for _ in 0..3 {
        r.render(&DisplayList::new(), SIZE, 1.0, Color::BLACK, None)
            .unwrap();
    }
    let stats = r.resource_stats();
    eprintln!("after 3 empty frames: {stats:?}");
    assert_eq!(stats.viewport_textures, 0, "{stats:?}");
}

#[test]
fn glyph_cache_stays_bounded_with_ever_changing_font_sizes() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    let Ok(mut text) = TextSystem::new() else {
        common::skip_required("no fonts");
        return;
    };
    // Mỗi cỡ chữ khác nhau tạo khoá cache khác nhau, kể cả cho khoảng trắng (glyph rỗng).
    let mut list = DisplayList::new();
    for i in 0..5_000 {
        list.push_text(TextPrimitive::new(
            Point::new(0.0, 0.0),
            " ",
            Color::WHITE,
            TextStyle::new(1.0 + i as f32 * 0.01),
        ));
    }
    // Cache đầy giữa khung thì phần chữ sau đó bị bỏ và khung báo lỗi (P1.4): kết quả không quan trọng
    // ở đây, chỉ cần cache bị chặn và được xoá ở khung kế tiếp.
    let _ = r.render(&list, SIZE, 1.0, Color::BLACK, Some(&mut text));
    r.render(
        &DisplayList::new(),
        SIZE,
        1.0,
        Color::BLACK,
        Some(&mut text),
    )
    .unwrap();
    let stats = r.resource_stats();
    eprintln!("5k distinct sizes: {stats:?}");
    assert!(stats.glyph_cache_entries <= 4096, "{stats:?}");
}

#[test]
fn gpu_timing_is_off_by_default_and_measures_when_enabled() {
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    r.render(&scene(60.0), SIZE, 1.0, Color::BLACK, None)
        .unwrap();
    let off = r.take_gpu_time_ns();
    if !r.set_gpu_timing(true) {
        common::skip_capability(&format!("adapter has no TIMESTAMP_QUERY (off={off:?})"));
        return;
    }
    assert_eq!(off, Some(0.0), "mặc định tắt thì không đo");
    r.render(&scene(60.0), SIZE, 1.0, Color::BLACK, None)
        .unwrap();
    let ns = r.take_gpu_time_ns().expect("hỗ trợ");
    eprintln!("gpu time of a small viewport scene: {ns} ns");
    assert!(ns > 0.0 && ns < 5.0e9, "{ns}");
    r.set_gpu_timing(false);
    r.render(&scene(60.0), SIZE, 1.0, Color::BLACK, None)
        .unwrap();
    assert_eq!(r.take_gpu_time_ns(), Some(0.0));
}

/// 1.000 hình 64 × 64 trên 1920 × 1080 (lưới 40 × 25, chồng nhau). `clipped`: mỗi hình nằm trong một clip riêng,
/// nên khung có 1.000 lượt vẽ thay vì một.
fn thousand_rects(clipped: bool) -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..1000 {
        let origin = Point::new((i % 40) as f32 * 47.0, (i / 40) as f32 * 42.0);
        let area = Rect::new(origin, Size::new(64.0, 64.0));
        let rect = RectPrimitive::new(area, Color::rgb(0.2, 0.3, 0.4));
        if clipped {
            let mut content = DisplayList::new();
            content.push_rect(rect);
            list.push_clip(ClipGroup::new(ClipShape::Rect(area), content).unwrap());
        } else {
            list.push_rect(rect);
        }
    }
    list
}

/// Số nền P2, P3 của `changes/WP-IMG.md` mục 7 (không phải cổng CI): `encode_ns + upload_ns` của khung không có
/// ảnh, một lượt vẽ và 1.000 lượt vẽ, xen kẽ ABBA. Nằm ở test tích hợp để đo thư viện dựng **không** `cfg(test)`.
/// Chạy (release, adapter phần mềm):
/// `cargo test --release --locked -p macon-engine --test lifecycle rect_frame_baseline_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay"]
fn rect_frame_baseline_timing() {
    const TARGET: Size = Size::new(1920.0, 1080.0);
    const ROUNDS: usize = 100;
    let _watchdog = common::watchdog!();
    let Some(mut r) = renderer() else { return };
    println!("adapter: {}", r.adapter_name());
    r.set_profile_level(ProfileLevel::Timings);
    let scenes = [
        ("rects", 1, thousand_rects(false)),
        ("clipped", 1000, thousand_rects(true)),
    ];
    let mut times = [Vec::new(), Vec::new()];
    // Mười vòng đầu là khởi động.
    for round in 0..ROUNDS + 10 {
        let order = if round % 2 == 0 {
            [0, 1, 1, 0]
        } else {
            [1, 0, 0, 1]
        };
        for scene in order {
            let (name, batches, list) = &scenes[scene];
            r.render(list, TARGET, 1.0, Color::BLACK, None).unwrap();
            let stats = r.last_frame_stats();
            assert_eq!(stats.batches, *batches, "{name}");
            let encode = stats.encode_ns.expect("mức Timings đo encode");
            let upload = stats.upload_ns.expect("mức Timings đo upload");
            if round >= 10 {
                times[scene].push(encode + upload);
            }
        }
    }
    for ((name, batches, _), times) in scenes.iter().zip(&mut times) {
        times.sort_unstable();
        let at = |p: usize| times[(times.len() - 1) * p / 100] as f64 / 1e3;
        println!(
            "rect_frame_baseline_timing {name}: batches {batches} p50 {:.1} us p95 {:.1} us ({} samples)",
            at(50),
            at(95),
            times.len()
        );
    }
}

/// Ô thứ `i` của [`thousand_rects`], thay bằng ảnh của `texture`.
fn thousand_images(texture: impl Fn(usize) -> TextureHandle) -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..1000 {
        let origin = Point::new((i % 40) as f32 * 47.0, (i / 40) as f32 * 42.0);
        let area = Rect::new(origin, Size::new(64.0, 64.0));
        list.push_image(ImagePrimitive::new(texture(i), area));
    }
    list
}

/// Một atlas 128 × 128 (64 ô 16 × 16) đặt ở `places` chỗ khác nhau, lưới 100 cột trên 1920 × 1080.
fn atlas_places(atlas: TextureHandle, places: usize) -> DisplayList {
    let mut list = DisplayList::new();
    for i in 0..places {
        let origin = Point::new((i % 100) as f32 * 19.0, (i / 100) as f32 * 10.0);
        let mut image = ImagePrimitive::new(atlas, Rect::new(origin, Size::new(16.0, 16.0)));
        image.source = Some(PixelRegion {
            x: (i % 8) as u32 * 16,
            y: (i / 8 % 8) as u32 * 16,
            width: 16,
            height: 16,
        });
        list.push_image(image);
    }
    list
}

fn solid_image(side: u32, shade: u8) -> DecodedImage {
    let texel = [shade, 90, 160, 255];
    DecodedImage::from_rgba8(side, side, texel.repeat((side * side) as usize)).expect("image")
}

/// `p50 / p95` (µs) của các mẫu ns.
fn percentiles(samples: &mut [u64]) -> (f64, f64) {
    samples.sort_unstable();
    let at = |p: usize| samples[(samples.len() - 1) * p / 100] as f64 / 1e3;
    (at(50), at(95))
}

/// Số đo ảnh của `changes/WP-IMG.md` mục 7 (I28, không phải cổng CI). Phần CPU (`encode_ns + upload_ns`, xen kẽ ABBA):
/// khung P1 (1.000 ảnh 64², 8 texture, xếp nhóm, 8 lượt) so với 1.000 hình 64² (P2: p50 ≤ 1,5 lần), kèm 1.000 lượt xen kẽ.
/// Thời gian GPU của khung P1 (P1: ≤ 0,3 ms) chỉ có nghĩa trên RTX 5060: đặt `MACON_IMAGE_TIMING_HARDWARE` để không ép
/// adapter phần mềm. Cảnh atlas: một atlas ở 1.000 và 10.000 chỗ, cập nhật mỗi khung; không có ngưỡng đăng ký. P3 do
/// [`rect_frame_baseline_timing`] đo. Một lượt chạy tay không phải số đăng ký. Chạy:
/// `cargo test --release --locked -p macon-engine --test lifecycle image_frame_timing -- --ignored --nocapture`.
#[test]
#[ignore = "đo, chạy tay"]
fn image_frame_timing() {
    const TARGET: Size = Size::new(1920.0, 1080.0);
    const ROUNDS: usize = 100;
    let _watchdog = common::watchdog!();
    let hardware = std::env::var_os("MACON_IMAGE_TIMING_HARDWARE").is_some();
    let Some(mut r) = common::renderer(!hardware) else {
        return;
    };
    println!("adapter: {}", r.adapter_name());
    r.set_profile_level(ProfileLevel::Timings);
    let textures: Vec<_> = (0..8_u8)
        .map(|i| r.create_texture(&solid_image(64, i * 30)).expect("create"))
        .collect();
    let scenes = [
        ("rects", 1, thousand_rects(false)),
        ("images", 8, thousand_images(|i| textures[i / 125])),
        ("interleaved", 1000, thousand_images(|i| textures[i % 8])),
    ];
    let mut times = [Vec::new(), Vec::new(), Vec::new()];
    // Mười vòng đầu là khởi động.
    for round in 0..ROUNDS + 10 {
        let mut order = [0, 1, 2, 2, 1, 0];
        if round % 2 == 1 {
            order = [1, 0, 2, 2, 0, 1];
        }
        for scene in order {
            let (name, batches, list) = &scenes[scene];
            r.render(list, TARGET, 1.0, Color::BLACK, None).unwrap();
            let stats = r.last_frame_stats();
            assert_eq!(stats.batches, *batches, "{name}");
            let encode = stats.encode_ns.expect("mức Timings đo encode");
            let upload = stats.upload_ns.expect("mức Timings đo upload");
            if round >= 10 {
                times[scene].push(encode + upload);
            }
        }
    }
    let mut medians = [0.0; 3];
    for (i, ((name, batches, _), times)) in scenes.iter().zip(&mut times).enumerate() {
        let (p50, p95) = percentiles(times);
        medians[i] = p50;
        println!(
            "image_frame_timing {name}: batches {batches} p50 {p50:.1} us p95 {p95:.1} us ({} samples)",
            times.len()
        );
    }
    println!(
        "image_frame_timing P2 images/rects p50: {:.3} (ngưỡng 1,5)",
        medians[1] / medians[0]
    );

    // P1, phần GPU. Mẫu có thể về trễ: nhận theo id của lần thử đã đo.
    r.set_profile_level(ProfileLevel::GpuTimings);
    let mut gpu = std::collections::BTreeMap::new();
    for _ in 0..ROUNDS {
        r.render(&scenes[1].2, TARGET, 1.0, Color::BLACK, None)
            .unwrap();
        if let Some(sample) = r.last_frame_stats().gpu {
            gpu.insert(sample.attempt_id, sample.ns);
        }
    }
    let mut gpu: Vec<u64> = gpu.into_values().collect();
    if gpu.is_empty() {
        println!("image_frame_timing P1 gpu: adapter không đo được thời gian GPU");
    } else {
        let (p50, p95) = percentiles(&mut gpu);
        println!(
            "image_frame_timing P1 gpu: p50 {p50:.1} us p95 {p95:.1} us ({} samples, ngưỡng 300 us)",
            gpu.len()
        );
    }

    // Atlas cập nhật mỗi khung, cùng một danh sách.
    r.set_profile_level(ProfileLevel::Timings);
    let contents = [solid_image(128, 40), solid_image(128, 200)];
    let atlas = r.create_texture(&contents[0]).expect("atlas");
    for places in [1_000, 10_000] {
        let list = atlas_places(atlas, places);
        let (mut update, mut frame, mut damaged) = (Vec::new(), Vec::new(), 0);
        for round in 0..ROUNDS + 10 {
            let started = std::time::Instant::now();
            r.update_texture(atlas, (0, 0), &contents[round % 2])
                .expect("update");
            let updated = started.elapsed().as_nanos() as u64;
            r.render(&list, TARGET, 1.0, Color::BLACK, None).unwrap();
            let stats = r.last_frame_stats();
            assert_eq!(stats.batches, 1, "atlas {places}");
            assert_eq!(stats.instance_bytes, 64 * places as u64, "atlas {places}");
            if round >= 10 {
                update.push(updated);
                frame.push(stats.encode_ns.expect("encode") + stats.upload_ns.expect("upload"));
                damaged = stats.resource_damage_rects;
            }
        }
        let ((u50, u95), (p50, p95)) = (percentiles(&mut update), percentiles(&mut frame));
        println!(
            "image_frame_timing atlas {places}: update p50 {u50:.1} us p95 {u95:.1} us, khung p50 {p50:.1} us \
             p95 {p95:.1} us, resource_damage_rects {damaged} ({} samples)",
            frame.len()
        );
    }
}
