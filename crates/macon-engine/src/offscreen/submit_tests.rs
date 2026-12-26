//! Số lần gửi lệnh lên queue của một lần thử offscreen (WP-RT1 b1–b3, bảng 3.6, bất biến S-1): bộ đếm nội
//! bộ `FrameWork::submits`, đếm ở `Gpu::submit_frame`. Từ b3 mọi việc của một lần thử (mọi pass, chép `R`,
//! resolve timestamp của profiler và của timer cũ, chép ảnh về) nằm trong một encoder, một submit; lần vẽ bị bỏ
//! vì atlas đầy không submit. Mỗi trường hợp in một dòng `MEASURED rt1 submits` để số đo vào được
//! `changes/WP-RT1.md` mục 11.
//!
//! Test đơn vị của crate (đọc `FrameWork` của `render_attempt`, không công khai; Q-1), chạy trên adapter phần
//! mềm như `retained_tests`. Mỗi test bật `test_watchdog` ở dòng đầu.

use super::*;
use crate::display_list::{RectPrimitive, TextPrimitive, ViewportPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::ROOT_RECT_ALLOCS;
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

/// Số submit của một lần thử offscreen không qua thang thu hồi texture (cổng b3): một, ở mọi mức đo, mọi `M`,
/// có hay không `R`, có hay không timer cũ, kể cả khi vẽ lại vì atlas đầy.
const SUBMITS: u32 = 1;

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
    assert!(
        r.gpu.plan_retired(),
        "lần thử kết thúc khi lần vẽ chưa Retired (E-1)"
    );
    work
}

/// Bảng 3.6, đường offscreen: mọi mức đo, `M` ∈ {0, 1, 15, 16, 20}; resolve của vòng profiler (`GpuTimings`,
/// adapter có `TIMESTAMP_QUERY`) nằm trong cùng submit. `passes = 1 + M`.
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
            println!(
                "MEASURED rt1 submits path=offscreen m={m} level={level:?} timestamp_query={timestamps} \
                 retained=false submits={} passes={}",
                work.submits, work.passes
            );
            assert_eq!(work.submits, SUBMITS, "m={m} level={level:?}");
            if level != ProfileLevel::Off {
                assert_eq!(work.passes, 1 + m, "passes = 1 + M không đổi (m={m})");
            }
        }
    }
}

/// T-timer (7.2) lần 2: timer đồng bộ cũ (`set_gpu_timing(true)`) đo mọi pass bằng `2·n` query trong encoder
/// của khung (C-10), nên lần thử vẫn một submit; vòng của profiler không chạy khi timer cũ bật (quy tắc loại trừ
/// giữ nguyên). `take_gpu_time_ns()` là `Some(ns > 0)`. Adapter không có `TIMESTAMP_QUERY`: `None`, khung vẫn
/// ra ảnh một submit, in `SKIPPED-CAPABILITY`.
#[test]
fn offscreen_submits_with_the_legacy_timer() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    let supported = r.set_gpu_timing(true);
    let mut id = 0;
    for m in COUNTS {
        for level in [ProfileLevel::Counters, ProfileLevel::GpuTimings] {
            id += 1;
            let work = attempt(&mut r, id, level, &scene(m), None);
            println!(
                "MEASURED rt1 submits path=offscreen m={m} level={level:?} legacy_timer={supported} submits={} \
                 passes={} gpu={:?}",
                work.submits, work.passes, work.gpu
            );
            assert_eq!(work.submits, SUBMITS, "m={m} level={level:?}");
            assert_eq!(work.passes, 1 + m, "m={m} level={level:?}");
            assert_eq!(work.gpu_passes_untimed, 0, "vòng profiler không chạy");
        }
    }
    let total = r.take_gpu_time_ns();
    if supported {
        assert!(total.is_some_and(|ns| ns > 0.0), "{total:?}");
    } else {
        assert_eq!(total, None);
        eprintln!("SKIPPED-CAPABILITY: adapter has no TIMESTAMP_QUERY (legacy timer)");
    }
}

/// RA-12, M-16: timer cũ bật từ KHUNG ĐẦU của bộ vẽ với `M = 20` (21 pass, set ban đầu chỉ một cặp): query set
/// lớn dần trước pass đầu, không panic, mọi pass có cặp riêng (`last_resolved = passes`), rồi khung nhỏ hơn dùng
/// lại set (1 cặp resolve cho 1 pass). Không có `TIMESTAMP_QUERY`: `None` và `SKIPPED-CAPABILITY`.
#[test]
fn legacy_timer_times_every_pass_from_the_first_frame() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    if !r.set_gpu_timing(true) {
        let work = attempt(&mut r, 1, ProfileLevel::Counters, &scene(20), None);
        assert_eq!(work.submits, SUBMITS);
        assert_eq!(r.take_gpu_time_ns(), None);
        eprintln!("SKIPPED-CAPABILITY: adapter has no TIMESTAMP_QUERY (legacy timer, first frame)");
        return;
    }
    for (id, m) in [(1, 20), (2, 0), (3, 16)] {
        let work = attempt(&mut r, id, ProfileLevel::Counters, &scene(m), None);
        let resolved = r.gpu.timer.as_ref().map(|t| t.last_resolved);
        println!(
            "MEASURED rt1 legacy_timer m={m} passes={} resolved_pairs={resolved:?} submits={}",
            work.passes, work.submits
        );
        assert_eq!(resolved, Some(1 + m), "m={m}: mỗi pass một cặp");
        assert_eq!(work.submits, SUBMITS);
        let ns = r.take_gpu_time_ns();
        assert!(ns.is_some_and(|ns| ns > 0.0), "m={m}: {ns:?}");
    }
}

/// T-timer (7.2) lần 1 và T-1: timer cũ tắt, vòng của profiler (`GpuTimings`) với `M` = 0, 4, 16: mẫu GPU là của
/// chính lần thử (`attempt_id`), `gpu_passes_untimed = max(0, 1 + M − 16)`, một submit. Không có
/// `TIMESTAMP_QUERY`: không mẫu, `SKIPPED-CAPABILITY`.
#[test]
fn profiler_timer_samples_the_attempt_in_one_submit() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    let supported = r.set_gpu_timing(false);
    for (id, m) in [(1, 0u32), (2, 4), (3, 16)] {
        let work = attempt(&mut r, id, ProfileLevel::GpuTimings, &scene(m), None);
        println!(
            "MEASURED rt1 gpu_timings m={m} submits={} passes={} untimed={} sample={:?}",
            work.submits, work.passes, work.gpu_passes_untimed, work.gpu
        );
        assert_eq!(work.submits, SUBMITS);
        if supported {
            let sample = work.gpu.expect("mẫu của chính lần thử");
            assert_eq!(sample.attempt_id, id);
            assert_eq!(work.gpu_passes_untimed, (1 + m).saturating_sub(16));
        } else {
            assert_eq!(work.gpu, None);
        }
    }
    if !supported {
        eprintln!("SKIPPED-CAPABILITY: adapter has no TIMESTAMP_QUERY (profiler timer)");
    }
}

/// 3.7, b7: vòng của profiler (`GpuTimings`, timer cũ tắt) ghi nhóm của từng pass. Với `M` = 0, 4, 16 viewport: mẫu
/// của chính lần thử có `passes` theo nhóm `[Scene, Viewport]` = `[1, M]` (M = 16: 16 pass viewport chiếm hết 16 chỗ,
/// pass lớp chính không đo) và `Scene + Viewport = GpuSample::ns`. Không có `TIMESTAMP_QUERY`: không mẫu, không
/// nhóm, `SKIPPED-CAPABILITY`.
#[test]
fn profiler_timer_splits_the_sample_by_pass_group() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    let supported = r.set_gpu_timing(false);
    for (id, m, passes) in [
        (1, 0u32, [1, 0, 0, 0, 0]),
        (2, 4, [1, 4, 0, 0, 0]),
        (3, 16, [0, 16, 0, 0, 0]),
    ] {
        let work = attempt(&mut r, id, ProfileLevel::GpuTimings, &scene(m), None);
        let groups = r.gpu.gpu_groups;
        println!(
            "MEASURED rt1 b7 groups m={m} sample={:?} groups={groups:?} untimed={}",
            work.gpu, work.gpu_passes_untimed
        );
        if !supported {
            assert_eq!((work.gpu, groups), (None, None));
            continue;
        }
        let sample = work.gpu.expect("mẫu của chính lần thử");
        let (attempt_id, groups) = groups.expect("nhóm của mẫu");
        assert_eq!(attempt_id, sample.attempt_id, "nhóm và mẫu cùng lần thử");
        assert_eq!(attempt_id, id);
        assert_eq!(groups.passes, passes, "m={m}: số pass theo nhóm");
        let [scene, viewport, layer, effect, scene3d] = groups.ns;
        assert_eq!(layer, 0, "m={m}: khung không lớp, nhóm Layer rỗng");
        assert_eq!(effect, 0, "m={m}: khung không lớp, nhóm Effect rỗng");
        assert_eq!(scene3d, 0, "m={m}: khung không có ô 3D, nhóm Scene3d rỗng");
        assert_eq!(scene + viewport, sample.ns, "m={m}: Scene + Viewport = ns");
        if m == 0 {
            assert_eq!(viewport, 0, "không viewport");
        }
    }
    if !supported {
        eprintln!("SKIPPED-CAPABILITY: adapter has no TIMESTAMP_QUERY (pass groups)");
    }
}

/// T-2 (4.1, RA-11): atlas glyph đầy ở lần thử ĐẦU của bộ vẽ, mức `GpuTimings`: lần vẽ đầu bị bỏ trước submit,
/// vòng timestamp quay về vị trí trước nó, nên mẫu GPU của lần thử chỉ có cặp query của lần vẽ sau (`1 + M`), không
/// có pass nào bị đếm là không đo; một submit.
#[test]
fn a_discarded_draw_leaves_no_timestamp_pairs() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    let supported = r.set_gpu_timing(false);
    let mut system = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let list = atlas_scene();
    r.gpu.fill_glyph_atlas();
    let work = attempt(
        &mut r,
        1,
        ProfileLevel::GpuTimings,
        &list,
        Some(&mut system),
    );
    let pairs = r.gpu.frame_timer_pairs();
    println!(
        "MEASURED rt1 t2 atlas_redraw full_redraw={} submits={} passes={} pairs={pairs:?} untimed={} sample={:?}",
        work.full_redraw, work.submits, work.passes, work.gpu_passes_untimed, work.gpu
    );
    assert!(work.full_redraw, "lần thử phải vẽ lại vì atlas đầy");
    assert_eq!(work.submits, SUBMITS);
    if supported {
        assert_eq!(pairs, Some(2), "chỉ pass của lần vẽ sau (1 + M, M = 1)");
        assert_eq!(work.gpu.map(|s| s.attempt_id), Some(1));
        assert_eq!(work.gpu_passes_untimed, 0);
    } else {
        eprintln!("SKIPPED-CAPABILITY: adapter has no TIMESTAMP_QUERY (T-2)");
    }
}

/// Cảnh có viewport và một chữ chưa có trong atlas (atlas đầy giữa khung khi `fill_glyph_atlas`).
fn atlas_scene() -> DisplayList {
    let mut list = scene(1);
    list.push_text(TextPrimitive::new(
        Point::new(40.0, 40.0),
        "Đ",
        Color::WHITE,
        TextStyle::new(14.0),
    ));
    list
}

/// Có `R` (F, và C khi khung không đổi): chép `R` → đích là pass `Copy` trong cùng encoder, không thêm submit.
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
            if frame == "again" {
                assert_eq!(work.render_path, Some(RenderPath::RetainedCopyOnly));
            } else {
                assert_ne!(work.render_path, Some(RenderPath::Direct));
            }
            assert_eq!(work.submits, SUBMITS, "m={m} frame={frame}");
        }
    }
}

/// Atlas glyph đầy giữa khung: offscreen vẽ lại cả khung một lần; lần vẽ đầu bị bỏ trước submit (3.4), nên vẫn
/// một submit (b2: hai).
#[test]
fn offscreen_submits_when_the_atlas_fills() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    let mut system = TextSystem::with_font_data(FONT.to_vec()).expect("font");
    let list = atlas_scene();
    r.gpu.fill_glyph_atlas();
    let work = attempt(&mut r, 1, ProfileLevel::Counters, &list, Some(&mut system));
    println!(
        "MEASURED rt1 submits path=offscreen m=1 atlas_redraw=true full_redraw={} submits={}",
        work.full_redraw, work.submits
    );
    assert!(work.full_redraw, "lần thử phải vẽ lại vì atlas đầy");
    assert_eq!(work.submits, SUBMITS);
}

/// `Vec` instance của lớp chính dùng lại giữa các khung (N-1): khung nhỏ sau khung lớn, và khung có viewport, cho ảnh từng
/// byte như bộ vẽ mới tạo; khung lặp lại không cấp phát thêm; khung quá trần không để lại bộ nhớ.
#[test]
fn reused_instance_buffers_do_not_change_the_image() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(false) else {
        return;
    };
    let grid = |n: u32| {
        let mut list = DisplayList::new();
        for i in 0..n {
            let (x, y) = ((i % 60) as f32 * 5.0, (i / 60 % 16) as f32 * 5.0);
            let shade = (i % 7) as f32 / 7.0;
            list.push_rect(RectPrimitive::new(
                rect(x, y, 4.0, 4.0),
                Color::rgb(shade, 0.5, 1.0 - shade),
            ));
        }
        list
    };
    let draw = |r: &mut OffscreenRenderer, list: &DisplayList| {
        r.render(list, AREA, 1.0, Color::BLACK, None)
            .expect("khung")
            .rgba
    };
    let mut kept = 0;
    for (step, list) in [grid(600), grid(600), grid(3), scene(4), grid(600)]
        .iter()
        .enumerate()
    {
        let before = ROOT_RECT_ALLOCS.get();
        let image = draw(&mut r, list);
        let allocs = ROOT_RECT_ALLOCS.get() - before;
        // Cùng dung lượng chưa đủ: `Vec` giữ lại mà không ai dùng cũng có dung lượng không đổi.
        assert_eq!(allocs > 0, step == 0, "bước {step}: {allocs} lần cấp phát");
        let mut fresh = renderer(false).expect("adapter đã có");
        assert!(
            image == draw(&mut fresh, list),
            "bước {step}: ảnh đổi khi dùng lại Vec"
        );
        let now = r.gpu.spare_rect_capacity();
        assert!(now >= 600 * 64, "bước {step}: không giữ Vec ({now} byte)");
        if step > 0 {
            assert_eq!(now, kept, "bước {step}: cấp phát lại");
        }
        kept = now;
    }
    draw(&mut r, &grid(5000));
    assert!(
        r.gpu.spare_rect_capacity() <= 256 * 1024,
        "khung lớn để lại bộ nhớ quá trần"
    );
}

/// Như bảng của đường cửa sổ (`gpu/submit_index_tests.rs`), đếm bằng chỉ số submit của wgpu: khung offscreen gửi đúng một
/// lần, kể cả lượt chép ảnh về. Chỉ số thứ hai là `map_async` của buffer đọc về, không gửi gì vì buffer không có lệnh ghi
/// chờ; chỉ số thứ ba, nếu có, là callback khi còn upload chờ.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_offscreen_frame_reaches_the_queue_once() {
    use crate::gpu::growth_tests::{pixels, text_system};
    use crate::gpu::submit_index_tests::{index_now, scene};

    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer(true) else {
        return;
    };
    let mut text = text_system();
    let queue = r.gpu.core.queue.clone();
    let mut id = 0;
    let mut count = |r: &mut OffscreenRenderer, what: &str, list: &DisplayList, indices, path| {
        id += 1;
        let index = || {
            let _gpu = crate::gpu::lock_gpu();
            index_now(&queue)
        };
        let before = index();
        let work = attempt(r, id, ProfileLevel::Counters, list, Some(&mut text));
        let measured = index() - before - 1;
        println!(
            "MEASURED submits path=offscreen case={what} indices={measured} frame={} render_path={:?}",
            work.submits, work.render_path
        );
        assert_eq!(
            (measured, work.submits, work.render_path),
            (indices, SUBMITS, Some(path)),
            "{what}"
        );
    };
    let still = scene("Abc", None);
    count(&mut r, "full", &still, 2, RenderPath::RetainedFull);
    count(&mut r, "unchanged", &still, 2, RenderPath::RetainedCopyOnly);
    count(
        &mut r,
        "partial_new_glyphs",
        &scene("Abd", None),
        2,
        RenderPath::RetainedPartial,
    );
    let texture = r.create_texture(&pixels(1)).expect("texture");
    count(
        &mut r,
        "image",
        &scene("Abd", Some(texture)),
        3,
        RenderPath::RetainedPartial,
    );
}
