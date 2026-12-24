//! E5.1: nhóm clip hình chữ nhật (scissor), pixel thật bằng `OffscreenRenderer`, ở DPI 100/125/150/200%.
//! Cần adapter GPU; thiếu thì bỏ qua (`MACON_REQUIRE_GPU=1` biến thành lỗi).
//!
//! Mỗi test chạy ở `Msaa::Off` rồi `Msaa::X4`, cùng khẳng định (WP-MSAA 3.9). Adapter có scissor 4 mẫu lọt kiểu đã biết
//! (llvmpipe cũ; dò trong chính lượt này bằng `common::probe_scissor_of`) thì phần `X4` được bỏ qua bằng đúng một dòng
//! `SKIPPED-CAPABILITY: msaa-scissor-leak` mỗi test, và `x4_scissor_leak_is_only_the_top_row_and_left_column` kiểm chính các
//! cảnh đó.
//!
//! Chuẩn của pixel `X4` là pixel `Off` của cùng cảnh, cùng adapter, vẽ trong cùng lượt ([`judge`]): pixel `Off` phải đúng theo
//! ngưỡng tuyệt đối, và pixel `X4` lệch nó tối đa một mã (WP-MSAA 6.3, đích đục). Không áp thẳng ngưỡng tuyệt đối lên
//! `X4`: nền 0,1 nằm đúng giữa mã 25 và 26, nên trên WARP một pixel nền kề cạnh hình đã là 27 ở `Off` và 28 ở `X4`.
//!
//! Clip bo góc (WP-CLIP T09) so với golden CPU `golden/cpu/clip_*.png` (`rounded_clip_goldens`), cũng ở hai mức.
//!
//! Các test chạy lần lượt ([`alone`]): phép dò dùng wgpu thuần, không qua khoá GPU của engine.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

use common::scissor_probe::{Verdict, line};
use common::{AdapterId, MsaaRenderer, ProbeCache, golden, probe_scissor_of};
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

/// Cỡ pixel của cạnh `dp`: làm tròn lên, phần dư tới 1/256 px trên một số nguyên bị bỏ; cạnh dương ít nhất 1
/// (như `gpu/target.rs` `ceil_size`).
fn length_px(dp: f32, scale: f32) -> i64 {
    let px = (dp * scale).max(0.0);
    let whole = px.floor();
    whole as i64 + i64::from(px - whole > if whole > 0.0 { 1.0 / 256.0 } else { 0.0 })
}

/// Vùng pixel của clip: gốc làm tròn, kích thước [`length_px`] (cùng quy tắc viewport).
fn pixels(r: Rect, scale: f32) -> Area {
    let x0 = (r.origin.x * scale).round() as i64;
    let y0 = (r.origin.y * scale).round() as i64;
    (
        x0,
        y0,
        x0 + length_px(r.size.width, scale),
        y0 + length_px(r.size.height, scale),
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

fn is_green(p: [u8; 4]) -> bool {
    p[1] > 250 && p[0] < 5 && p[2] < 5
}

fn is_blue(p: [u8; 4]) -> bool {
    p[2] > 250 && p[0] < 5 && p[1] < 5
}

fn is_background(p: [u8; 4]) -> bool {
    p[..3].iter().all(|c| c.abs_diff(26) <= 1)
}

/// Màu mà một pixel phải có: tên để in, và phép thử tuyệt đối.
type Want = (&'static str, fn([u8; 4]) -> bool);
const WANT_RED: Want = ("đỏ [255, 0, 0]", is_red);
const WANT_GREEN: Want = ("xanh lá [0, 255, 0]", is_green);
const WANT_BLUE: Want = ("xanh dương [0, 0, 255]", is_blue);
const WANT_BACKGROUND: Want = ("nền [26, 26, 26] +-1", is_background);

/// Trần của `X4` so với `Off` trên đích đục: một mã ở texel, tức một mã trong ảnh (WP-MSAA 6.3).
fn one_code_apart(a: [u8; 4], b: [u8; 4]) -> bool {
    (0..4).all(|c| a[c].abs_diff(b[c]) <= 1)
}

/// Phán một pixel: `off` phải đúng `want`; `x4` (khi đang xét `X4`) phải lệch `off` tối đa một mã. `Err` nêu giá trị kỳ vọng
/// và giá trị thật.
fn judge(off: [u8; 4], x4: Option<[u8; 4]>, (name, ok): Want) -> Result<(), String> {
    if !ok(off) {
        return Err(format!("Off {off:?}, X4 {x4:?}: Off phải là {name}"));
    }
    match x4 {
        Some(p) if !one_code_apart(off, p) => Err(format!(
            "Off {off:?}, X4 {p:?}: X4 phải lệch Off tối đa 1 mã mỗi kênh (màu đúng: {name})"
        )),
        _ => Ok(()),
    }
}

/// Pixel `(0,48)` của cảnh nhóm ở scale 2 trên WARP (CI Windows của b6): `X4` là 28, `Off` là 27 (suy ra: `Off` qua ngưỡng 27,
/// và `x4_scissor_leak_is_only_the_top_row_and_left_column` đòi hai mức lệch tối đa 1). Một mã thì qua; hai mã, `Off` sai,
/// hay một mẫu đỏ lọt (nền + 1/4 đỏ = mã 139) thì không.
#[test]
fn an_x4_pixel_is_judged_by_the_off_pixel_of_the_same_adapter() {
    let judged = |off, x4| judge(off, x4, WANT_BACKGROUND).is_ok();
    let (off, x4) = ([25, 25, 27, 255], [25, 25, 28, 255]);
    assert!(!is_background(x4), "ngưỡng tuyệt đối từ chối pixel này");
    assert!(judged(off, Some(x4)), "một mã so với Off");
    assert!(judged(off, None) && !judged(x4, None), "Off: ngưỡng cũ");
    assert!(!judged([25, 25, 26, 255], Some(x4)), "hai mã so với Off");
    assert!(!judged(x4, Some(x4)), "Off sai thì X4 giống Off vẫn đỏ");
    assert!(!judged([25, 25, 25, 255], Some([139, 20, 20, 255])));
    assert!(!judged([26, 26, 26, 255], Some([26, 26, 26, 253])), "alpha");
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

/// Các pixel `X4` khác `Off` (đều trong một mã) của một test.
#[derive(Default)]
struct OneCode {
    /// Số pixel khác `Off`.
    differing: usize,
    /// Trong đó, số pixel mà ngưỡng tuyệt đối sẽ từ chối ở `X4`.
    past_absolute: usize,
    /// Pixel đầu tiên của nhóm thứ hai.
    first: Option<String>,
}

/// Bộ vẽ của một test clip ở mức đang xét. Ở `X4`, mỗi cảnh cũng được vẽ lại bằng bộ vẽ `Off`.
struct Bench {
    off: (MsaaRenderer, TextSystem),
    x4: Option<(MsaaRenderer, TextSystem)>,
    one_code: Rc<RefCell<OneCode>>,
}

impl Bench {
    /// Vẽ `list` ở mức đang xét.
    fn shot(&mut self, list: &DisplayList, scale: f32) -> Shot {
        let mut draw =
            |(r, text): &mut (MsaaRenderer, TextSystem)| render(r, list, scale, Some(text));
        let off = draw(&mut self.off);
        let x4 = self.x4.as_mut().map(&mut draw);
        let case = self.x4.as_ref().unwrap_or(&self.off).0.case(scale);
        if let Some(x4) = &x4 {
            assert_eq!((off.width, off.height), (x4.width, x4.height), "{case}");
        }
        Shot {
            case,
            off,
            x4,
            one_code: Rc::clone(&self.one_code),
        }
    }
}

/// Một cảnh đã vẽ: ảnh `Off`, và ảnh `X4` khi đang xét `X4`.
struct Shot {
    case: String,
    off: Image,
    x4: Option<Image>,
    one_code: Rc<RefCell<OneCode>>,
}

impl Shot {
    /// Ảnh ở mức đang xét.
    fn image(&self) -> &Image {
        self.x4.as_ref().unwrap_or(&self.off)
    }

    /// Mọi pixel `(x, y)` của ảnh phải đúng `want(x, y)` theo [`judge`].
    fn expect(&self, want: impl Fn(u32, u32) -> Want) {
        for y in 0..self.off.height {
            for x in 0..self.off.width {
                let off = self.off.pixel(x, y);
                let x4 = self.x4.as_ref().map(|image| image.pixel(x, y));
                let want = want(x, y);
                let judged = judge(off, x4, want);
                assert!(judged.is_ok(), "{}: ({x},{y}) {judged:?}", self.case);
                let Some(p) = x4.filter(|p| *p != off) else {
                    continue;
                };
                let mut seen = self.one_code.borrow_mut();
                seen.differing += 1;
                if !(want.1)(p) {
                    seen.past_absolute += 1;
                    seen.first.get_or_insert_with(|| {
                        format!("{}: ({x},{y}) Off {off:?} X4 {p:?}", self.case)
                    });
                }
            }
        }
    }
}

/// Chạy `check` ở `Msaa::Off`, rồi ở `Msaa::X4` nếu scissor 4 mẫu của adapter sạch. Adapter lọt kiểu đã biết: bỏ qua phần
/// `X4`, in một dòng kèm bốn bằng chứng của 3.9. Lọt kiểu khác: đỏ. Phần `X4` chạy thật thì in thêm số pixel lệch `Off`.
fn at_every_msaa(test: &str, mut check: impl FnMut(&mut Bench)) {
    let (Some(mut off), Some(mut x4)) = (
        MsaaRenderer::new(false, Msaa::Off),
        MsaaRenderer::new(false, Msaa::X4),
    ) else {
        return;
    };
    test.clone_into(&mut off.test);
    test.clone_into(&mut x4.test);
    let mut bench = Bench {
        off: (off, test_text()),
        x4: None,
        one_code: Rc::default(),
    };
    check(&mut bench);
    let (adapter, report) = probe_scissor_of(&x4);
    match &report.verdict {
        Verdict::Clean => {
            bench.x4 = Some((x4, test_text()));
            check(&mut bench);
            let seen = bench.one_code.borrow();
            line(&format!(
                "MEASURED msaa-clip-one-code test={test} {adapter} pixels_off_by_one_code={} \
                 past_the_absolute_threshold={} first=[{}]",
                seen.differing,
                seen.past_absolute,
                seen.first.as_deref().unwrap_or("-")
            ));
            line(&format!("PASS msaa-scissor-exact test={test} {adapter}"));
        }
        Verdict::KnownLeak => line(&format!(
            "SKIPPED-CAPABILITY: msaa-scissor-leak test={test} skipped=exact-clip-at-4-samples \
             {adapter} probe=known-leak top_row={} left_column={} corner={} values={} \
             evidence: (1) the probe ran in this run on this adapter, the one of the renderer; (2) this \
             line; (3) x4_scissor_leak_is_only_the_top_row_and_left_column must pass in the same run; (4) \
             the same checks passed at Msaa::Off before the probe",
            report.leak.top_row,
            report.leak.left_column,
            report.leak.corner,
            report.leak.values_text()
        )),
        Verdict::Other(detail) => {
            panic!("test={test} {adapter}: scissor 4 mẫu lệch kiểu lạ: {detail}")
        }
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

/// Mọi pixel: trong `area` là đỏ, ngoài thì đúng nền.
fn assert_red_only_inside(shot: &Shot, area: Area) {
    shot.expect(|x, y| {
        if inside(area, x, y) {
            WANT_RED
        } else {
            WANT_BACKGROUND
        }
    });
}

/// Một ô clip có gốc và cạnh lẻ.
const SINGLE: Rect = Rect::new(Point::new(10.4, 10.5), Size::new(40.0, 30.0));

#[test]
fn nothing_outside_the_clip_changes_at_every_dpi() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    at_every_msaa("nothing_outside_the_clip_changes_at_every_dpi", |b| {
        for scale in SCALES {
            let shot = b.shot(&red_in(SINGLE, WHOLE), scale);
            assert_red_only_inside(&shot, pixels(SINGLE, scale));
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
    at_every_msaa("nested_clips_show_only_the_intersection", |b| {
        for scale in SCALES {
            let (list, area) = nested_scene(scale);
            let shot = b.shot(&list, scale);
            assert!(area.0 < area.2 && area.1 < area.3, "{}", shot.case);
            assert_red_only_inside(&shot, area);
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
    at_every_msaa(test, |b| {
        for scale in SCALES {
            assert_group_order(&b.shot(&group_scene(), scale), scale);
        }
    });
}

fn assert_group_order(shot: &Shot, scale: f32) {
    let clip_px = pixels(GROUP, scale);
    let blue_rows = (24.0 * scale).ceil() as u32;
    let top = (32.0 * scale).round() as u32;
    let green_rows = top..top + (8.0 * scale).ceil() as u32;
    shot.expect(|x, y| {
        if green_rows.contains(&y) {
            // Primitive sau nhóm nằm trên cùng và không bị clip của nhóm cắt.
            WANT_GREEN
        } else if inside(clip_px, x, y) {
            // Nhóm đè lên primitive trước nó, trong vùng clip.
            WANT_RED
        } else if y < blue_rows {
            // Primitive trước nhóm không bị clip cắt.
            WANT_BLUE
        } else {
            WANT_BACKGROUND
        }
    });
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
    at_every_msaa("clip_with_text_rect_and_viewport_cuts_all_of_them", |b| {
        for scale in SCALES {
            let shot = b.shot(&mixed_scene(), scale);
            let clip_px = pixels(MIXED, scale);
            // Trong clip: viewport bị rect đỏ che, chữ trắng nằm trên cùng (màu nào cũng được, `X4` vẫn phải giống `Off`).
            shot.expect(|x, y| {
                if inside(clip_px, x, y) {
                    ("đỏ hoặc chữ trắng", |_| true)
                } else {
                    WANT_BACKGROUND
                }
            });
            let image = shot.image();
            let white = |x, y| image.pixel(x, y)[..3].iter().all(|c| *c > 200);
            let text_pixels = (0..image.height)
                .flat_map(|y| (0..image.width).map(move |x| (x, y)))
                .filter(|&(x, y)| inside(clip_px, x, y) && white(x, y))
                .count();
            assert!(
                text_pixels > 20,
                "{}: chữ phải hiện trong clip, chỉ thấy {text_pixels} pixel trắng",
                shot.case
            );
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
    at_every_msaa(test, |bench| {
        for scale in SCALES {
            // Clip trùng đúng viewport: ảnh ghép phải khớp từng pixel với một hình tô cùng clip.
            let a = bench.shot(&viewport_only(), scale);
            let b = bench.shot(&red_in(VIEWPORT, WHOLE), scale);
            let diff = a.image().max_channel_diff(b.image());
            assert_eq!(diff, Some(0), "{}: viewport và hình cùng clip", a.case);

            // Clip nhỏ hơn viewport: chỉ phần giao của ảnh ghép hiện ra.
            let (list, want) = cut_viewport_scene(scale);
            assert_red_only_inside(&bench.shot(&list, scale), want);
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
    at_every_msaa("clip_inside_a_viewport_only_applies_inside_it", |b| {
        for scale in SCALES {
            let (list, vp_px, red_px) = clip_in_viewport_scene(scale);
            b.shot(&list, scale).expect(|x, y| {
                if inside(red_px, x, y) {
                    WANT_RED
                } else if inside(vp_px, x, y) {
                    WANT_BLUE
                } else {
                    WANT_BACKGROUND
                }
            });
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
        let case = r.case(1.25);
        let wrong = img.rgba.chunks(4).find(|p| !is_background_slice(p));
        assert_eq!(wrong, None, "{case}: mọi pixel phải là nền");
        assert_eq!(r.r.resource_stats().glyph_cache_entries, 0, "{case}");
        assert_eq!(r.r.last_frame_stats().batches, 0, "{case}: không lệnh vẽ");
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
    let side = |dp: f32| length_px(dp, scale);
    intersect(area, (0, 0, side(SIZE.width), side(SIZE.height)))
}

#[test]
fn clip_partly_or_fully_outside_the_target_does_not_fail() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    let test = "clip_partly_or_fully_outside_the_target_does_not_fail";
    at_every_msaa(test, |b| {
        for scale in SCALES {
            for area in OUTSIDE {
                let shot = b.shot(&red_in(area, HUGE), scale);
                assert_red_only_inside(&shot, on_target(pixels(area, scale), scale));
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
            let case = x4.case(scale);
            assert_eq!((a.width, a.height), (b.width, b.height), "{case} {name}");
            for y in 0..a.height {
                for x in 0..a.width {
                    let (p, q) = (a.pixel(x, y), b.pixel(x, y));
                    if one_code_apart(p, q) {
                        continue;
                    }
                    let (px, py) = (i64::from(x), i64::from(y));
                    let top =
                        area.is_some_and(|(x0, y0, x1, _)| py == y0 - 1 && px >= x0 - 1 && px < x1);
                    let left =
                        area.is_some_and(|(x0, y0, _, y1)| px == x0 - 1 && py >= y0 - 1 && py < y1);
                    assert!(
                        top || left,
                        "{case} {name}: ({x},{y}) lệch ngoài hàng trên/cột trái của {area:?}: \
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
        Verdict::Clean => assert_eq!((top_row, left_column), (0, 0), "{adapter}"),
        Verdict::KnownLeak => assert!(top_row > 0 && left_column > 0, "{adapter}"),
        Verdict::Other(detail) => panic!("{adapter}: scissor 4 mẫu lệch kiểu lạ: {detail}"),
    }
}

/// Cỡ cảnh golden của clip bo góc (dp) và màu trang.
const GOLDEN_SIZE: Size = Size::new(216.0, 112.0);
const PAGE: [u8; 3] = [235, 236, 240];
/// Dung sai với golden CPU (mỗi kênh, trên 255).
const GOLDEN_TOLERANCE: u8 = 3;
/// Clip chữ nhật duy nhất của cảnh golden (dp): một hàng trong danh sách cuộn.
const GOLDEN_ROW: [f32; 4] = [86.0, 17.0, 30.0, 8.0];

fn srgb([r, g, b]: [u8; 3]) -> Color {
    Color::rgb(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    )
}

fn area([x, y, w, h]: [f32; 4]) -> Rect {
    rect(x, y, w, h)
}

/// Hình màu đặc của cảnh golden.
fn block(at: [f32; 4], color: [u8; 3]) -> RectPrimitive {
    RectPrimitive::new(area(at), srgb(color))
}

/// Nhóm clip bo góc chứa `blocks` rồi `last`.
fn rounded(
    at: [f32; 4],
    radius: f32,
    blocks: &[RectPrimitive],
    last: Option<ClipGroup>,
) -> ClipGroup {
    let mut content = DisplayList::new();
    for block in blocks {
        content.push_rect(block.clone());
    }
    if let Some(last) = last {
        content.push_clip(last);
    }
    ClipGroup::new(ClipShape::rounded_rect(area(at), radius), content).expect("clip")
}

/// Cảnh của golden `cpu/clip_*.png`, dựng bằng API công khai. Nguồn chuẩn: `golden_scene` trong `src/graphics/clip_ref.rs`;
/// chép sai một số là lệch golden.
fn golden_list() -> DisplayList {
    let white = [255; 3];
    let red = [214, 40, 40];
    let mut list = DisplayList::new();
    let card = [8.0, 8.0, 56.0, 40.0];
    list.push_clip(rounded(
        card,
        10.0,
        &[
            block(card, white),
            block([8.0, 8.0, 56.0, 14.0], [37, 99, 235]),
            block([38.0, 32.0, 20.0, 10.0], [22, 163, 74]).rounded(5.0),
        ],
        None,
    ));
    let mut row = DisplayList::new();
    row.push_rect(block([76.0, 15.0, 64.0, 12.0], [234, 88, 12]));
    list.push_clip(rounded(
        [80.0, 8.0, 56.0, 40.0],
        8.0,
        &[
            block([76.0, 3.0, 64.0, 12.0], [191, 219, 254]),
            block([76.0, 15.0, 64.0, 12.0], white),
            block([76.0, 27.0, 64.0, 12.0], [191, 219, 254]),
            block([76.0, 39.0, 64.0, 12.0], white),
        ],
        Some(clip(area(GOLDEN_ROW), row)),
    ));
    let (outer, inner) = ([152.0, 8.0, 56.0, 40.0], [152.0, 8.0, 56.0, 26.0]);
    list.push_clip(rounded(
        outer,
        12.0,
        &[block(outer, [91, 33, 182])],
        Some(rounded(inner, 12.0, &[block(inner, [250, 204, 21])], None)),
    ));
    list.push_clip(rounded(
        [8.0, 64.0, 24.0, 24.0],
        12.0,
        &[
            block([8.0, 64.0, 12.0, 24.0], [13, 148, 136]),
            block([20.0, 64.0, 12.0, 24.0], [219, 39, 119]),
        ],
        None,
    ));
    list.push_clip(rounded(
        [52.0, 64.0, 12.0, 24.0],
        6.0,
        &[
            block([52.0, 64.0, 12.0, 12.0], [51, 65, 85]),
            block([52.0, 76.0, 12.0, 12.0], [234, 88, 12]),
        ],
        None,
    ));
    let worst = [80.0, 64.0, 56.0, 40.0];
    list.push_clip(rounded(
        worst,
        12.0,
        &[
            block(worst, red),
            block([80.0, 64.0, 56.0, 14.0], white),
            block([80.0, 90.0, 56.0, 14.0], white),
        ],
        None,
    ));
    list.push_rect(block([144.0, 56.0, 72.0, 56.0], [24, 26, 32]));
    list.push_clip(rounded(
        [152.3, 64.4, 55.3, 39.2],
        0.0,
        &[
            block([150.0, 62.0, 60.0, 44.0], red),
            block([150.0, 62.0, 60.0, 16.0], white),
        ],
        None,
    ));
    list
}

/// T09: thẻ, danh sách cuộn, hai clip lồng chung cạnh, góc nửa cạnh, hàng trắng trên thẻ đỏ và clip lệch lưới bằng golden
/// CPU ở bốn scale, 1 và 4 mẫu, lệch tối đa 3/255. Golden do tham chiếu CPU sinh; test này không bao giờ ghi lại nó.
///
/// Adapter lọt scissor ở 4 mẫu (dò trong lượt này): chỉ hàng kề trên và cột kề trái của clip CHỮ NHẬT được bỏ qua, kèm một
/// dòng `SKIPPED-CAPABILITY`; mọi mép bo góc vẫn phải đúng.
#[test]
fn rounded_clip_goldens() {
    let _wd = common::watchdog!(300);
    let _gpu = alone();
    let Some(mut renderers) = golden::renderers() else {
        return;
    };
    let list = golden_list();
    for r in &mut renderers {
        let leaks = r.msaa == Msaa::X4
            && match probe_scissor_of(r) {
                (_, report) if report.verdict == Verdict::Clean => false,
                (adapter, report) if report.verdict == Verdict::KnownLeak => {
                    line(&format!(
                        "SKIPPED-CAPABILITY: msaa-scissor-leak test=rounded_clip_goldens \
                         skipped=top-row-and-left-column-of-the-rect-clip {adapter} probe=known-leak"
                    ));
                    true
                }
                (adapter, report) => panic!("{adapter}: scissor 4 mẫu: {:?}", report.verdict),
            };
        for (scale, name) in SCALES.into_iter().zip(["1x", "1_25x", "1_5x", "2x"]) {
            let golden = golden::read_png(&golden::golden_path(&format!("cpu/clip_{name}.png")));
            let image = r.render(&list, GOLDEN_SIZE, scale, srgb(PAGE), None);
            let label = r.label();
            assert_eq!(
                (image.width, image.height),
                (golden.width, golden.height),
                "{label} {name}"
            );
            let (x0, y0, x1, y1) = pixels(area(GOLDEN_ROW), scale);
            let leaked = |x: u32, y: u32| {
                let (x, y) = (i64::from(x), i64::from(y));
                (y == y0 - 1 && x >= x0 - 1 && x < x1) || (x == x0 - 1 && y >= y0 - 1 && y < y1)
            };
            let mut worst = (0, 0, 0);
            for (y, x) in (0..image.height).flat_map(|y| (0..image.width).map(move |x| (y, x))) {
                if leaks && leaked(x, y) {
                    continue;
                }
                let (got, want) = (image.pixel(x, y), golden.pixel(x, y));
                let diff = (0..4).map(|c| got[c].abs_diff(want[c])).max();
                worst = worst.max((diff.unwrap_or(0), x, y));
            }
            line(&format!(
                "MEASURED cpu/clip_{name}.png {label}: max channel diff {}/255",
                worst.0
            ));
            assert!(
                worst.0 <= GOLDEN_TOLERANCE,
                "{label} clip_{name}: lệch {}/255 ở ({}, {})",
                worst.0,
                worst.1,
                worst.2
            );
        }
    }
}

/// Vùng pixel tham chiếu bỏ sai số `f32` như engine (issue #240).
#[test]
fn reference_pixels_ignore_f32_error_above_an_integer() {
    let r = Rect::new(Point::new(0.0, 0.0), Size::new(25.0, 10.0));
    assert_eq!(pixels(r, 1.2), (0, 0, 30, 12));
}
