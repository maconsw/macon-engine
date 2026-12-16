//! Số lần gửi lệnh lên queue của một lần thử offscreen (WP-RT1 b1, b2, bảng 3.6, bất biến S-1): bộ đếm nội
//! bộ `FrameWork::submits`, đếm ở `Gpu::submit_frame`. Từ b2 mọi pass của một lần `draw_frame` nằm trong một
//! encoder (một submit); chép ảnh về và resolve timestamp còn submit riêng tới b3. Mỗi trường hợp in một dòng
//! `MEASURED rt1 submits` để số đo vào được `changes/WP-RT1.md` mục 11.
//!
//! Test đơn vị của crate (đọc `FrameWork` của `render_attempt`, không công khai; Q-1), chạy trên adapter phần
//! mềm như `retained_tests`. Mỗi test bật `test_watchdog` ở dòng đầu.

use super::*;
use crate::display_list::{RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::damage_tests::FONT;
use crate::profile::RenderPath;
use crate::text::TextStyle;

/// Số viewport của bảng 3.6 (`M`).
const COUNTS: [u32; 5] = [0, 1, 15, 16, 20];

const AREA: Size = Size::new(320.0, 80.0);

fn renderer(retained: bool) -> Option<OffscreenRenderer> {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_retained_target(retained);
    match OffscreenRenderer::new(config) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// `m` viewport 12×12 dp xếp hàng, mỗi cái chứa một hình, cộng một hình UI ngoài viewport (cảnh của
/// `tests/offscreen/rt1_baseline.rs`, bảng 2.3 (a)).
fn scene(m: u32) -> DisplayList {
    let mut list = DisplayList::new();
    list.push_rect(RectPrimitive::new(
        rect(0.0, 60.0, 30.0, 10.0),
        Color::WHITE,
    ));
    for i in 0..m {
        let mut content = DisplayList::new();
        content.push_rect(RectPrimitive::new(
            rect(2.0, 2.0, 6.0, 6.0),
            Color::rgb(1.0, 0.0, 0.0),
        ));
        let (x, y) = ((i % 20) as f32 * 15.0, (i / 20) as f32 * 15.0);
        list.push_viewport(ViewportPrimitive::new(
            rect(x, y, 12.0, 12.0),
            Color::rgb(0.0, 0.0, 1.0),
            content,
        ));
    }
    list
}

/// Số submit mong đợi của một lần thử offscreen không qua thang thu hồi texture: `draws` lần vẽ
/// (`draw_frame`; 2 khi vẽ lại vì atlas đầy), mỗi lần MỘT submit cho mọi pass (b2: `1 + m` pass trong một
/// encoder), một submit chép ảnh về, và một submit resolve timestamp khi vòng của profiler đo lần thử.
fn expected_submits(draws: u32, frame_timer: bool) -> u32 {
    draws + 1 + u32::from(frame_timer)
}

/// Một lần thử `id` ở mức `level`; ảnh phải ra.
fn attempt(
    r: &mut OffscreenRenderer,
    id: u64,
    level: ProfileLevel,
    list: &DisplayList,
    text: Option<&mut TextSystem>,
) -> FrameWork {
    let (result, work) = r.render_attempt(
        id,
        level,
        list,
        AREA,
        1.0,
        Color::BLACK,
        text,
        &Instant::now,
    );
    result.expect("render");
    work
}

/// Bảng 3.6, đường offscreen: mọi mức đo, `M` ∈ {0, 1, 15, 16, 20}; vòng của profiler (`GpuTimings`, adapter
/// có `TIMESTAMP_QUERY`) thêm một submit resolve.
#[test]
fn offscreen_submits_by_viewport_count_and_level() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    // `set_gpu_timing` báo adapter có `TIMESTAMP_QUERY` không; tắt để vòng của profiler được dùng.
    let timestamps = r.set_gpu_timing(false);
    let mut id = 0;
    for m in COUNTS {
        let list = scene(m);
        for level in [
            ProfileLevel::Off,
            ProfileLevel::Counters,
            ProfileLevel::GpuTimings,
        ] {
            id += 1;
            let work = attempt(&mut r, id, level, &list, None);
            let frame_timer = level == ProfileLevel::GpuTimings && timestamps;
            println!(
                "MEASURED rt1 submits path=offscreen m={m} level={level:?} timestamp_query={timestamps} \
                 retained=false submits={} passes={}",
                work.submits, work.passes
            );
            assert_eq!(
                work.submits,
                expected_submits(1, frame_timer),
                "m={m} level={level:?}"
            );
            if level != ProfileLevel::Off {
                assert_eq!(work.passes, 1 + m, "passes = 1 + M không đổi (m={m})");
            }
        }
    }
}

/// Timer đồng bộ cũ (`set_gpu_timing(true)`): timestamp của nó resolve trong lệnh vẽ; vòng của profiler không
/// chạy khi timer cũ bật. Timer cũ chỉ có hai query nên tới b3 nó vẫn đẩy encoder lên queue trước mỗi pass vẽ
/// sau pass đầu (đo từng pass như hôm nay): `1 + m` submit vẽ cộng một submit chép ảnh về.
#[test]
fn offscreen_submits_with_the_legacy_timer() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    if !r.set_gpu_timing(true) {
        println!("MEASURED rt1 submits path=offscreen legacy_timer=unsupported");
        return;
    }
    let mut id = 0;
    for m in [0, 15] {
        for level in [ProfileLevel::Counters, ProfileLevel::GpuTimings] {
            id += 1;
            let work = attempt(&mut r, id, level, &scene(m), None);
            println!(
                "MEASURED rt1 submits path=offscreen m={m} level={level:?} legacy_timer=true submits={}",
                work.submits
            );
            assert_eq!(work.submits, 1 + m + 1, "m={m} level={level:?}");
        }
    }
    assert!(r.take_gpu_time_ns().is_some_and(|ns| ns > 0.0));
}

/// Có `R` (đường F, E-D3a): chép `R` → đích là pass `Copy` trong cùng encoder, không thêm submit.
#[test]
fn offscreen_submits_with_the_scene_target() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(true) else {
        return;
    };
    let mut id = 0;
    for m in [0, 2] {
        for frame in ["first", "again"] {
            id += 1;
            let work = attempt(&mut r, id, ProfileLevel::Counters, &scene(m), None);
            println!(
                "MEASURED rt1 submits path=offscreen m={m} frame={frame} retained=true path={:?} submits={}",
                work.render_path, work.submits
            );
            assert_eq!(work.render_path, Some(RenderPath::RetainedFull));
            assert_eq!(
                work.submits,
                expected_submits(1, false),
                "m={m} frame={frame}"
            );
        }
    }
}

/// Atlas glyph đầy giữa khung: offscreen vẽ lại cả khung một lần, nên phần vẽ có hai lần.
#[test]
fn offscreen_submits_when_the_atlas_fills() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    let mut system = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let mut list = scene(1);
    list.push_text(TextPrimitive::new(
        Point::new(40.0, 40.0),
        "Đ",
        Color::WHITE,
        TextStyle::new(14.0),
    ));
    r.gpu.fill_glyph_atlas();
    let work = attempt(&mut r, 1, ProfileLevel::Counters, &list, Some(&mut system));
    println!(
        "MEASURED rt1 submits path=offscreen m=1 atlas_redraw=true full_redraw={} submits={}",
        work.full_redraw, work.submits
    );
    assert!(work.full_redraw, "lần thử phải vẽ lại vì atlas đầy");
    assert_eq!(work.submits, expected_submits(2, false));
}
