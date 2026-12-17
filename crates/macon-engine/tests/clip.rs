//! E5.1: nhóm clip hình chữ nhật (scissor), pixel thật bằng `OffscreenRenderer`, ở DPI 100/125/150/200%.
//! Cần adapter GPU; thiếu thì bỏ qua (`MACON_REQUIRE_GPU=1` biến thành lỗi).
//!
//! Mỗi test chạy ở `Msaa::Off` rồi `Msaa::X4`, cùng khẳng định (WP-MSAA 3.9). Adapter có scissor 4 mẫu lọt kiểu đã biết
//! (llvmpipe cũ; dò trong chính lượt này bằng `common::probe_scissor_of`) thì phần `X4` được bỏ qua bằng đúng một dòng
//! `SKIPPED-CAPABILITY: msaa-scissor-leak` mỗi test, và `x4_scissor_leak_is_only_the_top_row_and_left_column` kiểm chính các
//! cảnh đó. Không nới dung sai nào.
//!
//! Các test chạy lần lượt ([`alone`]): phép dò dùng wgpu thuần, không qua khoá GPU của engine.

mod common;

use std::sync::{Mutex, MutexGuard, PoisonError};

use common::scissor_probe::{Verdict, line};
use common::{AdapterId, MsaaRenderer, ProbeCache, probe_scissor_of};
use macon_engine::display_list::{
    ClipGroup, ClipShape, DisplayList, RectPrimitive, TextPrimitive, ViewportPrimitive,
};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::msaa::Msaa;
use macon_engine::offscreen::Image;
use macon_engine::text::{TextStyle, TextSystem};

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
const SIZE: Size = Size::new(100.0, 60.0);
const BACKGROUND: Color = Color::rgb(0.1, 0.1, 0.1);
const RED: Color = Color::rgb(1.0, 0.0, 0.0);
const GREEN: Color = Color::rgb(0.0, 1.0, 0.0);
const BLUE: Color = Color::rgb(0.0, 0.0, 1.0);
const TEST_FONT: &[u8] = include_bytes!("fonts/BeVietnamPro-Regular.ttf");

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn fill(list: &mut DisplayList, r: Rect, color: Color) {
    list.push_rect(RectPrimitive::new(r, color));
}

fn clip(r: Rect, content: DisplayList) -> ClipGroup {
    ClipGroup::new(ClipShape::Rect(r), content).expect("valid clip")
}

/// Vùng pixel `[x0, x1) x [y0, y1)`.
type Area = (i64, i64, i64, i64);

/// Vùng pixel của clip: gốc làm tròn, kích thước `ceil` (cùng quy tắc viewport).
fn pixels(r: Rect, scale: f32) -> Area {
    let x0 = (r.origin.x * scale).round() as i64;
    let y0 = (r.origin.y * scale).round() as i64;
    (
        x0,
        y0,
        x0 + (r.size.width * scale).ceil() as i64,
        y0 + (r.size.height * scale).ceil() as i64,
    )
}

fn intersect(a: Area, b: Area) -> Area {
    (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3))
}

fn inside(area: Area, x: u32, y: u32) -> bool {
    let (x, y) = (i64::from(x), i64::from(y));
    x >= area.0 && x < area.2 && y >= area.1 && y < area.3
}

fn is_red(p: [u8; 4]) -> bool {
    p[0] > 250 && p[1] < 5 && p[2] < 5
}

fn is_background(p: [u8; 4]) -> bool {
    p[..3].iter().all(|c| c.abs_diff(26) <= 1)
}

/// Codex b6 vòng 1: kết quả dò từng được nhớ một lần cho cả tiến trình, nên bộ vẽ trên adapter khác dùng nhầm kết quả đó.
#[test]
fn a_probe_result_is_only_used_for_the_adapter_it_ran_on() {
    let id = |name: &str, backend| AdapterId {
        name: name.to_owned(),
        backend,
        vendor: 1,
        device: 2,
        driver: "d".to_owned(),
    };
    let ids = [
        id("a", wgpu::Backend::Vulkan),
        id("b", wgpu::Backend::Vulkan),
        id("a", wgpu::Backend::Gl),
    ];
    let mut cache = ProbeCache::new();
    let mut probes = Vec::new();
    for round in 0..2 {
        for (i, id) in ids.iter().enumerate() {
            let result = cache.get_or_probe(id, || {
                probes.push(i);
                i
            });
            assert_eq!(result, i, "lượt {round}: kết quả của adapter khác ({id})");
        }
    }
    assert_eq!(probes, [0, 1, 2], "mỗi adapter dò đúng một lần");
}

/// Một test GPU tại một thời điểm trong tiến trình này. Gọi SAU `watchdog!`.
fn alone() -> MutexGuard<'static, ()> {
    static GPU: Mutex<()> = Mutex::new(());
    GPU.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Chạy `check` ở `Msaa::Off`, rồi ở `Msaa::X4` nếu scissor 4 mẫu của adapter sạch. Adapter lọt kiểu đã biết: bỏ qua phần
/// `X4`, in một dòng kèm bốn bằng chứng của 3.9. Lọt kiểu khác: đỏ.
fn at_every_msaa(test: &str, mut check: impl FnMut(&mut MsaaRenderer)) {
    let (Some(mut off), Some(mut x4)) = (
        MsaaRenderer::new(false, Msaa::Off),
        MsaaRenderer::new(false, Msaa::X4),
    ) else {
        return;
    };
    check(&mut off);
    let (adapter, report) = probe_scissor_of(&x4);
    match &report.verdict {
        Verdict::Clean => {
            check(&mut x4);
            line(&format!("PASS msaa-scissor-exact test={test} {adapter}"));
        }
        Verdict::KnownLeak => line(&format!(
            "SKIPPED-CAPABILITY: msaa-scissor-leak test={test} skipped=exact-clip-at-4-samples \
             {adapter} probe=known-leak top_row={} left_column={} corner={} values={} \
             evidence: (1) probe ran in this run on this adapter, the one of the renderer; (2) this line; (3) \
             x4_scissor_leak_is_only_the_top_row_and_left_column must pass in the same run; (4) the \
             same checks passed at Msaa::Off before the probe",
            report.leak.top_row,
            report.leak.left_column,
            report.leak.corner,
            report.leak.values_text()
        )),
        Verdict::Other(detail) => panic!("{adapter}: scissor 4 mẫu lệch kiểu lạ: {detail}"),
    }
}

fn render(
    r: &mut MsaaRenderer,
    list: &DisplayList,
    scale: f32,
    text: Option<&mut TextSystem>,
) -> Image {
    r.render(list, SIZE, scale, BACKGROUND, text)
}

fn test_text() -> TextSystem {
    TextSystem::with_font_data(TEST_FONT.to_vec()).expect("embedded test font")
}

/// Nhóm clip `area` chứa một hình đỏ phủ `cover`.
fn red_in(area: Rect, cover: Rect) -> DisplayList {
    let mut content = DisplayList::new();
    fill(&mut content, cover, RED);
    let mut list = DisplayList::new();
    list.push_clip(clip(area, content));
    list
}

/// Vùng phủ cả đích (dp).
const WHOLE: Rect = Rect::new(Point::new(0.0, 0.0), SIZE);

/// Mọi pixel: trong `area` thì `want_inside`, ngoài thì đúng nền.
fn assert_only_inside(img: &Image, area: Area, want_inside: fn([u8; 4]) -> bool) {
    for y in 0..img.height {
        for x in 0..img.width {
            let p = img.pixel(x, y);
            if inside(area, x, y) {
                assert!(want_inside(p), "({x},{y}) inside clip is {p:?}");
            } else {
                assert!(is_background(p), "({x},{y}) outside clip changed: {p:?}");
            }
        }
    }
}

/// Một ô clip có gốc và cạnh lẻ.
const SINGLE: Rect = Rect::new(Point::new(10.4, 10.5), Size::new(40.0, 30.0));

#[test]
fn nothing_outside_the_clip_changes_at_every_dpi() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    at_every_msaa("nothing_outside_the_clip_changes_at_every_dpi", |r| {
        for scale in SCALES {
            let img = render(r, &red_in(SINGLE, WHOLE), scale, None);
            assert_only_inside(&img, pixels(SINGLE, scale), is_red);
        }
    });
}

/// Hai clip lồng và phần giao của chúng ở `scale`.
fn nested_scene(scale: f32) -> (DisplayList, Area) {
    let outer = rect(10.0, 10.0, 50.0, 40.0);
    let inner = rect(30.3, 20.0, 50.0, 30.0);
    let mut list = DisplayList::new();
    list.push_clip(clip(outer, red_in(inner, WHOLE)));
    (list, intersect(pixels(outer, scale), pixels(inner, scale)))
}

#[test]
fn nested_clips_show_only_the_intersection() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    at_every_msaa("nested_clips_show_only_the_intersection", |r| {
        for scale in SCALES {
            let (list, area) = nested_scene(scale);
            let img = render(r, &list, scale, None);
            assert!(area.0 < area.2 && area.1 < area.3);
            assert_only_inside(&img, area, is_red);
        }
    });
}

/// Ô clip của nhóm nằm giữa hai hình không bị clip.
const GROUP: Rect = Rect::new(Point::new(20.0, 10.0), Size::new(30.0, 30.0));

fn group_scene() -> DisplayList {
    let mut list = DisplayList::new();
    fill(&mut list, rect(0.0, 0.0, 100.0, 24.0), BLUE); // trước nhóm, phủ cả ngoài clip
    let mut content = DisplayList::new();
    fill(&mut content, WHOLE, RED);
    list.push_clip(clip(GROUP, content));
    fill(&mut list, rect(0.0, 32.0, 100.0, 8.0), GREEN); // sau nhóm, cắt qua vùng clip
    list
}

#[test]
fn group_does_not_affect_later_or_earlier_primitives_and_keeps_order() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    let test = "group_does_not_affect_later_or_earlier_primitives_and_keeps_order";
    at_every_msaa(test, |r| {
        for scale in SCALES {
            let img = render(r, &group_scene(), scale, None);
            assert_group_order(&img, scale);
        }
    });
}

fn assert_group_order(img: &Image, scale: f32) {
    let clip_px = pixels(GROUP, scale);
    let blue_rows = (24.0 * scale).ceil() as u32;
    let green = (
        (32.0 * scale).round() as u32,
        (32.0 * scale).round() as u32 + (8.0 * scale).ceil() as u32,
    );
    for y in 0..img.height {
        for x in 0..img.width {
            let p = img.pixel(x, y);
            let expected_green = y >= green.0 && y < green.1;
            if expected_green {
                // Primitive sau nhóm nằm trên cùng và không bị clip của nhóm cắt.
                assert!(p[1] > 250 && p[0] < 5 && p[2] < 5, "({x},{y}) {p:?}");
            } else if y < blue_rows {
                // Primitive trước nhóm không bị clip cắt, nhóm đè lên nó trong vùng clip.
                if inside(clip_px, x, y) {
                    assert!(is_red(p), "({x},{y}) {p:?}");
                } else {
                    assert!(p[2] > 250 && p[0] < 5 && p[1] < 5, "({x},{y}) {p:?}");
                }
            } else if inside(clip_px, x, y) {
                assert!(is_red(p), "({x},{y}) {p:?}");
            } else {
                assert!(is_background(p), "({x},{y}) {p:?}");
            }
        }
    }
}

/// Ô clip của nhóm có chữ, hình và viewport.
const MIXED: Rect = Rect::new(Point::new(20.0, 10.0), Size::new(40.0, 30.0));

fn mixed_scene() -> DisplayList {
    let mut vp = DisplayList::new();
    fill(&mut vp, WHOLE, BLUE);
    let mut content = DisplayList::new();
    content.push_viewport(ViewportPrimitive::new(WHOLE, GREEN, vp));
    fill(&mut content, WHOLE, RED);
    content.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        "Clip clip clip clip clip clip",
        Color::WHITE,
        TextStyle::new(40.0),
    ));
    let mut list = DisplayList::new();
    list.push_clip(clip(MIXED, content));
    list
}

#[test]
fn clip_with_text_rect_and_viewport_cuts_all_of_them() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    at_every_msaa("clip_with_text_rect_and_viewport_cuts_all_of_them", |r| {
        let mut text = test_text();
        for scale in SCALES {
            let img = render(r, &mixed_scene(), scale, Some(&mut text));
            let clip_px = pixels(MIXED, scale);
            let mut text_pixels = 0;
            for y in 0..img.height {
                for x in 0..img.width {
                    let p = img.pixel(x, y);
                    if inside(clip_px, x, y) {
                        // Viewport bị rect đỏ che; chữ trắng nằm trên cùng.
                        text_pixels += usize::from(p[0] > 200 && p[1] > 200 && p[2] > 200);
                    } else {
                        assert!(is_background(p), "({x},{y}) outside clip changed: {p:?}");
                    }
                }
            }
            assert!(text_pixels > 20, "text should be visible inside the clip");
        }
    });
}

/// Viewport đỏ, và một clip nhỏ hơn nó.
const VIEWPORT: Rect = Rect::new(Point::new(10.4, 20.5), Size::new(40.0, 25.0));
const CUT: Rect = Rect::new(Point::new(20.0, 25.0), Size::new(15.0, 10.0));

fn viewport_only() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(VIEWPORT, RED, DisplayList::new()));
    list
}

/// Viewport bị clip `CUT` cắt, và phần giao ở `scale`.
fn cut_viewport_scene(scale: f32) -> (DisplayList, Area) {
    let mut list = DisplayList::new();
    list.push_clip(clip(CUT, viewport_only()));
    (list, intersect(pixels(CUT, scale), pixels(VIEWPORT, scale)))
}

#[test]
fn viewport_is_cut_by_outer_clip_and_matches_viewport_rounding() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    let test = "viewport_is_cut_by_outer_clip_and_matches_viewport_rounding";
    at_every_msaa(test, |r| {
        for scale in SCALES {
            // Clip trùng đúng viewport: ảnh ghép phải khớp từng pixel với một hình tô cùng clip.
            let a = render(r, &viewport_only(), scale, None);
            let b = render(r, &red_in(VIEWPORT, WHOLE), scale, None);
            assert_eq!(a.max_channel_diff(&b), Some(0), "scale {scale}");

            // Clip nhỏ hơn viewport: chỉ phần giao của ảnh ghép hiện ra.
            let (list, want) = cut_viewport_scene(scale);
            let img = render(r, &list, scale, None);
            assert_only_inside(&img, want, is_red);
        }
    });
}

/// Viewport xanh chứa một nhóm clip đỏ; trả vùng pixel trên đích của viewport và của clip.
fn clip_in_viewport_scene(scale: f32) -> (DisplayList, Area, Area) {
    let vp_rect = rect(10.0, 10.0, 60.0, 40.0);
    // Toạ độ cục bộ của viewport: clip (5,5)-(25,25) dp từ góc viewport.
    let local = rect(5.0, 5.0, 20.0, 20.0);
    let vp = red_in(local, rect(0.0, 0.0, 60.0, 40.0));
    let mut list = DisplayList::new();
    list.push_viewport(ViewportPrimitive::new(vp_rect, BLUE, vp));
    let vp_px = pixels(vp_rect, scale);
    let l = pixels(local, scale);
    let red_px = (vp_px.0 + l.0, vp_px.1 + l.1, vp_px.0 + l.2, vp_px.1 + l.3);
    (list, vp_px, red_px)
}

#[test]
fn clip_inside_a_viewport_only_applies_inside_it() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    at_every_msaa("clip_inside_a_viewport_only_applies_inside_it", |r| {
        for scale in SCALES {
            let (list, vp_px, red_px) = clip_in_viewport_scene(scale);
            let img = render(r, &list, scale, None);
            for y in 0..img.height {
                for x in 0..img.width {
                    let p = img.pixel(x, y);
                    if inside(red_px, x, y) {
                        assert!(is_red(p), "({x},{y}) {p:?}");
                    } else if inside(vp_px, x, y) {
                        assert!(p[2] > 250 && p[0] < 5 && p[1] < 5, "({x},{y}) {p:?}");
                    } else {
                        assert!(is_background(p), "({x},{y}) {p:?}");
                    }
                }
            }
        }
    });
}

/// Không lệnh vẽ nào có scissor, nên phần `X4` chạy thật trên mọi adapter, kể cả adapter lọt.
#[test]
fn disjoint_nested_clips_draw_nothing_and_skip_the_text() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    let mut deep = DisplayList::new();
    fill(&mut deep, WHOLE, RED);
    deep.push_text(TextPrimitive::new(
        Point::new(0.0, 0.0),
        "hidden",
        Color::WHITE,
        TextStyle::new(20.0),
    ));
    let mut mid = DisplayList::new();
    mid.push_clip(clip(rect(60.0, 30.0, 10.0, 10.0), deep));
    let mut list = DisplayList::new();
    list.push_clip(clip(rect(0.0, 0.0, 10.0, 10.0), mid));
    for msaa in [Msaa::Off, Msaa::X4] {
        let Some(mut r) = MsaaRenderer::new(false, msaa) else {
            return;
        };
        let img = render(&mut r, &list, 1.25, Some(&mut test_text()));
        assert!(img.rgba.chunks(4).all(is_background_slice), "{}", r.label());
        assert_eq!(r.r.resource_stats().glyph_cache_entries, 0);
        assert_eq!(r.r.last_frame_stats().batches, 0, "không lệnh vẽ nào");
    }
}

fn is_background_slice(p: &[u8]) -> bool {
    is_background([p[0], p[1], p[2], p[3]])
}

/// Hình phủ xa ra ngoài đích, và các ô clip chồm ra ngoài hay nằm hẳn ngoài đích.
const HUGE: Rect = Rect::new(Point::new(-1.0e6, -1.0e6), Size::new(1.0e7, 1.0e7));
const OUTSIDE: [Rect; 4] = [
    Rect::new(Point::new(-30.0, -20.0), Size::new(60.0, 40.0)),
    Rect::new(Point::new(80.0, 40.0), Size::new(100.0, 100.0)),
    Rect::new(Point::new(500.0, 500.0), Size::new(10.0, 10.0)),
    HUGE,
];

/// Phần của `area` nằm trong đích ở `scale`.
fn on_target(area: Area, scale: f32) -> Area {
    let side = |dp: f32| (dp * scale).ceil() as i64;
    intersect(area, (0, 0, side(SIZE.width), side(SIZE.height)))
}

#[test]
fn clip_partly_or_fully_outside_the_target_does_not_fail() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    let test = "clip_partly_or_fully_outside_the_target_does_not_fail";
    at_every_msaa(test, |r| {
        for scale in SCALES {
            for area in OUTSIDE {
                let img = render(r, &red_in(area, HUGE), scale, None);
                assert_only_inside(&img, on_target(pixels(area, scale), scale), is_red);
            }
        }
    });
}

/// Các cảnh mà phần `X4` ở trên bỏ qua trên adapter lọt: tên, list và ô scissor hiệu lực trên đích (`None`: cảnh không có
/// clip, không pixel nào được lệch).
fn clipped_scenes(scale: f32) -> Vec<(String, DisplayList, Option<Area>)> {
    let (nested, nested_px) = nested_scene(scale);
    let (cut, cut_px) = cut_viewport_scene(scale);
    let (in_viewport, _, in_viewport_px) = clip_in_viewport_scene(scale);
    let mut scenes = vec![
        (
            "single".to_owned(),
            red_in(SINGLE, WHOLE),
            Some(pixels(SINGLE, scale)),
        ),
        ("nested".to_owned(), nested, Some(nested_px)),
        (
            "group".to_owned(),
            group_scene(),
            Some(pixels(GROUP, scale)),
        ),
        (
            "mixed".to_owned(),
            mixed_scene(),
            Some(pixels(MIXED, scale)),
        ),
        ("viewport".to_owned(), viewport_only(), None),
        (
            "viewport-sized clip".to_owned(),
            red_in(VIEWPORT, WHOLE),
            Some(pixels(VIEWPORT, scale)),
        ),
        ("cut viewport".to_owned(), cut, Some(cut_px)),
        ("in viewport".to_owned(), in_viewport, Some(in_viewport_px)),
    ];
    scenes.extend(OUTSIDE.into_iter().map(|area| {
        let px = on_target(pixels(area, scale), scale);
        (format!("outside {area:?}"), red_in(area, HUGE), Some(px))
    }));
    scenes
}

/// Bằng chứng 3 của 3.9: ở `X4`, mọi pixel của các cảnh trên lệch `Off` hơn 1/255 nằm ở hàng kề trên hoặc cột kề trái của ô
/// clip. Adapter sạch: không pixel nào lệch. Adapter lọt: phải thấy cả hàng trên lẫn cột trái (test không rỗng).
#[test]
fn x4_scissor_leak_is_only_the_top_row_and_left_column() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    let (Some(mut off), Some(mut x4)) = (
        MsaaRenderer::new(false, Msaa::Off),
        MsaaRenderer::new(false, Msaa::X4),
    ) else {
        return;
    };
    let (mut text_off, mut text_x4) = (test_text(), test_text());
    let (mut scenes, mut top_row, mut left_column) = (0, 0, 0);
    for scale in SCALES {
        for (name, list, area) in clipped_scenes(scale) {
            let a = render(&mut off, &list, scale, Some(&mut text_off));
            let b = render(&mut x4, &list, scale, Some(&mut text_x4));
            assert_eq!((a.width, a.height), (b.width, b.height), "{name}");
            for y in 0..a.height {
                for x in 0..a.width {
                    let (p, q) = (a.pixel(x, y), b.pixel(x, y));
                    if (0..4).all(|c| p[c].abs_diff(q[c]) <= 1) {
                        continue;
                    }
                    let (px, py) = (i64::from(x), i64::from(y));
                    let top =
                        area.is_some_and(|(x0, y0, x1, _)| py == y0 - 1 && px >= x0 - 1 && px < x1);
                    let left =
                        area.is_some_and(|(x0, y0, _, y1)| px == x0 - 1 && py >= y0 - 1 && py < y1);
                    assert!(
                        top || left,
                        "{name} scale {scale}: ({x},{y}) lệch ngoài hàng trên/cột trái của {area:?}: \
                         Off {p:?}, X4 {q:?}"
                    );
                    top_row += usize::from(top);
                    left_column += usize::from(left && !top);
                }
            }
            scenes += 1;
        }
    }
    let (adapter, report) = probe_scissor_of(&x4);
    let verdict = &report.verdict;
    line(&format!(
        "MEASURED msaa-engine-clip-public {adapter} probe={verdict:?} scenes={scenes} \
         top_row={top_row} left_column={left_column}"
    ));
    match verdict {
        Verdict::Clean => assert_eq!((top_row, left_column), (0, 0)),
        Verdict::KnownLeak => assert!(top_row > 0 && left_column > 0),
        Verdict::Other(detail) => panic!("{adapter}: scissor 4 mẫu lệch kiểu lạ: {detail}"),
    }
}
