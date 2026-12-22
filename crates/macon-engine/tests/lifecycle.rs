//! H8: vòng đời tài nguyên GPU/cache qua nhiều khung, đo bằng `ResourceStats`.

mod common;

use macon_engine::display_list::{
    ClipGroup, ClipShape, DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive,
};
use macon_engine::geometry::{Color, Point, Rect, Size};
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
