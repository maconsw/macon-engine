//! Vẽ lớp một tầng trên GPU (WP-LAYER b4, `changes/WP-LAYER.md` 3.4–3.10, 3.13, 6.1–6.4): golden opacity (X5), bộ
//! đếm (X7, I-L9), làm phẳng (I-L2), cull (I-L3), gốc toạ độ của target lớp, dựng lại một lần, ước lượng chữ, lùi
//! (`alpha_scale`), bỏ nội dung lồng của b4 và dùng lại target qua các khung.
//!
//! Test đơn vị của crate (lớp chưa công khai tới b8), chạy trên adapter phần mềm như `idle_tests`; mỗi test bật
//! `test_watchdog` ở dòng đầu. Mọi khung đi qua [`Rig::draw`], khẳng định `layer_overflow_after_rebuild == 0` (3.6 (vi)).
//! Đọc `V`, `W`, `g`, target cuối `T_L`, quad ghép và `Out(L)` qua móc bản ghi lớp (`gpu::layer_hooks`).
//!
//! # Oracle
//! - **Khoảng (G-L2):** mô hình `graphics::layer_ref` cho khoảng mã target `[lo, hi]` của pixel; ảnh đọc về là alpha
//!   **thẳng**, nên pixel đạt khi alpha nằm trong `[lo − 1, hi + 1]` và mỗi kênh màu nằm giữa
//!   `straight_channel(lo − 1, α)` và `straight_channel(hi + 1, α)` (đổi alpha thẳng của bộ đọc về, đơn điệu tăng theo
//!   mã, `α` là alpha của chính pixel).
//! - **Độ phủ của rect** theo shader (`rect.wgsl`: `clamp(0,5 − d)`, `d` là khoảng cách có dấu tới mép, tâm pixel),
//!   tính `f64`.
//! - **Gradient:** `LinearGradient::sample` tại tâm pixel (toạ độ khung), hộp mã `sample ± 3` (6.1).
//! - **Chữ (`T_d ± 1`, 6.4):** `T_d` là toàn bộ nội dung lớp vẽ thẳng trên nền trong suốt trong cùng clip; trạng thái
//!   target tại pixel glyph là mọi mã premultiplied cho ra đúng pixel `T_d` (alpha thẳng) ± 1, thay chuỗi lá của lớp.
//! - **Từng byte:** làm phẳng, cull, lùi (`o = 0,5`, lũy thừa của 2: nhân `alpha_scale` bằng tự nhân alpha màu, 3.10)
//!   và nội dung lồng bị bỏ so với ảnh tham chiếu vẽ trên cùng bộ vẽ.
//!
//! # Lệch kế hoạch (ghi ở "Ghi chú thực thi b4")
//! `layer_texel_edges_exact` không đọc texture target lớp (không có móc đọc texture): thay bằng ảnh cuối với mép
//! nguyên, mọi pixel trong `V` bằng nhau từng byte, nằm trong khoảng (bề rộng 0), mọi pixel ngoài `V` là nền từng byte.

use std::sync::{Arc, LazyLock};

use super::*;
use crate::damage::PixelBox;
use crate::display_list::layer::{LayerPrimitive, LayerShape};
use crate::display_list::{
    ClipGroup, ClipShape, ImagePrimitive, ImageSampling, PathPrimitive, RectPrimitive, SegmentKey,
    SegmentPrimitive, TextPrimitive, ViewportPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::gpu::damage_tests::FONT;
use crate::gpu::layer_hooks::{self, Deny, Edges, LayerLog, Select, Shrink, Squeeze};
use crate::gpu::{LayerCheck, LayerDenial, LayerRow, PaintFallback};
use crate::graphics::effect::BoxShadow;
use crate::graphics::golden_cpu;
use crate::graphics::gradient::{GradientStop, LinearGradient, Spread};
use crate::graphics::layer_ref::{self as lr, Code, Interval, Node};
use crate::graphics::path::{FillRule, PathBuilder};
use crate::resource::{BYTES_PER_QUAD, ResourceBudget};
use crate::text::TextStyle;

mod leaf_kinds;

/// Đồng hồ đứng yên: ô rảnh của pool chỉ già theo số khung (`T_IDLE` không tới).
static START: LazyLock<Instant> = LazyLock::new(Instant::now);

const TRANSPARENT: Color = Color::new(0.0, 0.0, 0.0, 0.0);

fn color(c: [u8; 3]) -> Color {
    Color::rgb(
        f32::from(c[0]) / 255.0,
        f32::from(c[1]) / 255.0,
        f32::from(c[2]) / 255.0,
    )
}

/// `c` với alpha nhân `k` (tham chiếu của phương án lùi, 3.10).
fn faded(c: Color, k: f32) -> Color {
    Color::new(c.r, c.g, c.b, c.a * k)
}

/// Rect `[x0, y0]–[x1, y1]` (dp).
fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect::new(Point::new(x0, y0), Size::new(x1 - x0, y1 - y0))
}

fn pixel_box(x0: i64, y0: i64, x1: i64, y1: i64) -> PixelBox {
    PixelBox::new(x0, y0, x1, y1).expect("hộp khác rỗng")
}

fn solid(r: Rect, c: Color) -> RectPrimitive {
    RectPrimitive::new(r, c)
}

fn list_of(rects: &[RectPrimitive]) -> DisplayList {
    let mut list = DisplayList::new();
    for r in rects {
        list.push_rect(r.clone());
    }
    list
}

fn layer(content: impl Into<Arc<DisplayList>>, opacity: f32) -> LayerPrimitive {
    LayerPrimitive::new(content)
        .expect("độ sâu lớp")
        .with_opacity(opacity)
}

fn clipped(r: Rect, content: DisplayList) -> ClipGroup {
    ClipGroup::new(ClipShape::Rect(r), content).expect("clip hợp lệ")
}

fn rounded(r: Rect, radius: f32, content: DisplayList) -> ClipGroup {
    ClipGroup::new(ClipShape::rounded_rect(r, radius), content).expect("clip bo góc hợp lệ")
}

fn text(origin: (f32, f32), c: Color, size: f32) -> TextPrimitive {
    TextPrimitive::new(
        Point::new(origin.0, origin.1),
        "Ag",
        c,
        TextStyle::new(size),
    )
}

/// Bỏ mọi móc lớp lúc tạo và lúc huỷ (test đỏ giữa chừng không để móc cho test sau trên cùng luồng).
struct Hooks;

impl Hooks {
    fn new() -> Self {
        layer_hooks::reset();
        Self
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        layer_hooks::reset();
    }
}

/// Bộ vẽ offscreen phần mềm, `TextSystem` của nó và số khung.
struct Rig {
    r: OffscreenRenderer,
    text: TextSystem,
    frame: u64,
}

impl Rig {
    fn new() -> Option<Self> {
        Self::with_config(OffscreenConfig::new())
    }

    /// Bộ vẽ phần mềm với phần còn lại của cấu hình là `config`.
    fn with_config(config: OffscreenConfig) -> Option<Self> {
        let r = match OffscreenRenderer::new(config.with_prefer_software(true)) {
            Ok(r) => r,
            Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
                eprintln!("SKIPPED: {e}");
                return None;
            }
            Err(e) => panic!("{e}"),
        };
        Some(Self {
            r,
            text: TextSystem::with_font_data(FONT.to_vec()).expect("font thử"),
            frame: 0,
        })
    }

    /// Một khung `list` cỡ `size` dp ở `scale`, nền `clear`: ảnh phải ra, không lớp nào còn tràn sau dựng lại.
    fn draw(
        &mut self,
        list: &DisplayList,
        size: (f32, f32),
        scale: f32,
        clear: Color,
    ) -> (Image, FrameWork) {
        let (result, work) = self.try_draw(list, size, scale, clear);
        match result {
            Ok(image) => (image, work),
            Err(e) => panic!("khung {}: {e}", self.frame),
        }
    }

    /// Như [`Rig::draw`] nhưng trả cả lỗi của khung (vd. `Error::Budget` khi `over_budget` tăng).
    fn try_draw(
        &mut self,
        list: &DisplayList,
        size: (f32, f32),
        scale: f32,
        clear: Color,
    ) -> (Result<Image, Error>, FrameWork) {
        self.frame += 1;
        let (result, work) = self.r.render_attempt(
            self.frame,
            ProfileLevel::Counters,
            list,
            Size::new(size.0, size.1),
            scale,
            clear,
            Some(&mut self.text),
            &|| *START,
        );
        assert_eq!(
            self.r.gpu.layer_counts.overflow_after_rebuild, 0,
            "khung {}: layer_overflow_after_rebuild",
            self.frame
        );
        (result, work)
    }

    /// Byte giữ ngoài pool (atlas glyph, atlas màu, staging) cộng đích offscreen và buffer đọc về cỡ `size` px: phần
    /// mọi lần kiểm ngân sách thấy trước instance và target (như `msaa_budget_tests`).
    fn base_bytes(&self, size: (u32, u32)) -> u64 {
        let fixed = self.r.resource_stats().gpu_bytes_held - self.r.gpu.pool_bytes().2;
        let row = (u64::from(size.0) * 4).next_multiple_of(256);
        fixed + u64::from(size.0) * u64::from(size.1) * 4 + row * u64::from(size.1)
    }
}

/// Bản ghi duy nhất của lần vẽ gần nhất.
fn only_record(what: &str) -> LayerLog {
    let records = layer_hooks::records();
    assert_eq!(records.len(), 1, "{what}: số bản ghi lớp {records:?}");
    records.into_iter().next().expect("một bản ghi")
}

fn bytes(b: PixelBox) -> u64 {
    ((b.x1 - b.x0) * (b.y1 - b.y0) * 4) as u64
}

fn contains(b: PixelBox, x: u32, y: u32) -> bool {
    let (x, y) = (i64::from(x), i64::from(y));
    (b.x0..b.x1).contains(&x) && (b.y0..b.y1).contains(&y)
}

/// Quad ghép mong đợi của target `t` ở lớp chính (gốc của cha 0).
fn quad_of(t: PixelBox) -> [f32; 4] {
    [
        t.x0 as f32,
        t.y0 as f32,
        (t.x1 - t.x0) as f32,
        (t.y1 - t.y0) as f32,
    ]
}

/// Hai ảnh bằng nhau từng byte.
fn same(got: &Image, want: &Image, what: &str) {
    assert_eq!(
        (got.width, got.height),
        (want.width, want.height),
        "{what}: cỡ"
    );
    if got.rgba != want.rgba {
        let i = got
            .rgba
            .iter()
            .zip(&want.rgba)
            .position(|(a, b)| a != b)
            .expect("có byte khác")
            / 4;
        let (x, y) = (i as u32 % got.width, i as u32 / got.width);
        panic!(
            "{what}: khác từng byte, pixel đầu ({x}, {y}): {:?} thay {:?}",
            got.pixel(x, y),
            want.pixel(x, y)
        );
    }
}

/// Pixel đọc về (alpha thẳng) nằm trong khoảng mã target `[lo − 1, hi + 1]` (G-L2).
fn within(p: [u8; 4], iv: &Interval) -> bool {
    let a = p[3];
    let alpha = (iv.lo[3].saturating_sub(1)..=iv.hi[3].saturating_add(1)).contains(&a);
    alpha
        && (0..3).all(|i| {
            let lo = straight_channel(iv.lo[i].saturating_sub(1), a);
            let hi = straight_channel(iv.hi[i].saturating_add(1), a);
            (lo..=hi).contains(&p[i])
        })
}

/// Mọi pixel của `image` nằm trong khoảng của mô hình `model(x, y) = (nền, cây)` (G-L2). Trả số pixel đã kiểm có ít
/// nhất một nút.
fn check_model(
    image: &Image,
    what: &str,
    mut model: impl FnMut(u32, u32) -> (Code, Vec<Node>),
) -> usize {
    let mut bad = Vec::new();
    let mut modelled = 0;
    for y in 0..image.height {
        for x in 0..image.width {
            let (bg, nodes) = model(x, y);
            modelled += usize::from(!nodes.is_empty());
            let iv = lr::interval(bg, &nodes, lr::EPS_Q);
            let p = image.pixel(x, y);
            if !within(p, &iv) {
                bad.push((x, y, p, iv));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{what}: {} pixel ngoài khoảng (G-L2), đầu: {:?}",
        bad.len(),
        &bad[..bad.len().min(4)]
    );
    modelled
}

/// Độ phủ của rect `r` (px, `[x0, y0, x1, y1]`, không bo góc) tại tâm pixel `(x, y)` theo `rect.wgsl`.
fn coverage(r: [f64; 4], x: u32, y: u32) -> f64 {
    let (cx, cy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
    let qx = (cx - 0.5 * (r[0] + r[2])).abs() - 0.5 * (r[2] - r[0]);
    let qy = (cy - 0.5 * (r[1] + r[3])).abs() - 0.5 * (r[3] - r[1]);
    let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0);
    (0.5 - d).clamp(0.0, 1.0)
}

/// Lá màu đục mã `rgb` của rect `r` (px) tại pixel, nếu phủ.
fn rect_leaf(rgb: [u8; 3], r: [f64; 4], x: u32, y: u32) -> Option<Node> {
    let c = coverage(r, x, y);
    (c > 0.0).then(|| Node::leaf(lr::scale(lr::opaque(rgb), c)))
}

/// Lá gradient đục tại tâm pixel `(x, y)` ở `scale`: hộp mã `sample ± 3` (6.1).
fn gradient_leaf(g: &LinearGradient, scale: f64, x: u32, y: u32) -> Node {
    let p = Point::new(
        ((f64::from(x) + 0.5) / scale) as f32,
        ((f64::from(y) + 0.5) / scale) as f32,
    );
    let s = g.sample(p).map(f64::from);
    let code = lr::store_exact(s);
    let nominal = [code[0], code[1], code[2]];
    Node::Leaf(lr::Input::opaque_box(
        nominal,
        nominal.map(|c| c.saturating_sub(3)),
        nominal.map(|c| c.saturating_add(3)),
    ))
}

/// Mọi mã premultiplied `c` cho ra kênh alpha thẳng `s` ở alpha `a` (bộ đọc về), dạng `[min, max]`.
fn premultiplied_codes(s: u8, a: u8) -> (u8, u8) {
    if a == 0 {
        return (0, 0);
    }
    let mut codes = (0..=255u8).filter(|&c| straight_channel(c, a) == s);
    let first = codes.next().unwrap_or(s);
    let last = codes.next_back().unwrap_or(first);
    (first, last)
}

/// Trạng thái target `T_d ± 1` (6.4) từ pixel `td` (alpha thẳng) của ảnh vẽ thẳng trên nền trong suốt.
fn state_from(td: [u8; 4]) -> Node {
    let a = td[3];
    let [r, g, b] = [td[0], td[1], td[2]].map(|s| premultiplied_codes(s, a));
    Node::state_box(
        [r.0, g.0, b.0, a],
        [r.0, g.0, b.0, a].map(|c| c.saturating_sub(1)),
        [r.1, g.1, b.1, a].map(|c| c.saturating_add(1)),
    )
}

/// Pixel ngoài `out` bằng nền `bg` từng byte (I-L5); trả số pixel khác `reference` trong `out`.
fn unchanged_outside(image: &Image, reference: &Image, out: Option<PixelBox>, what: &str) -> usize {
    let mut changed_inside = 0;
    for y in 0..image.height {
        for x in 0..image.width {
            let inside = out.is_some_and(|b| contains(b, x, y));
            let differs = image.pixel(x, y) != reference.pixel(x, y);
            if inside {
                changed_inside += usize::from(differs);
            } else {
                assert!(
                    !differs,
                    "{what}: pixel ({x}, {y}) ngoài Out(L) = {out:?} đổi: {:?} thay {:?}",
                    image.pixel(x, y),
                    reference.pixel(x, y)
                );
            }
        }
    }
    changed_inside
}

// ---------------------------------------------------------------- X5, X7, I-L9

/// Cảnh golden opacity (6.2): ô trắng, ô tối 0,1, ô trong suốt (nền xoá), mỗi ô một lớp `o = 0,5` chứa rect đỏ rồi
/// xanh chồng nhau.
fn opacity_scene() -> DisplayList {
    let dark = lr::dark();
    let mut list = DisplayList::new();
    list.push_rect(solid(rect(0.0, 0.0, 64.0, 64.0), Color::WHITE));
    list.push_rect(solid(
        rect(64.0, 0.0, 128.0, 64.0),
        color([dark[0], dark[1], dark[2]]),
    ));
    for cell in 0..3 {
        let (red, blue) = lr::opacity_rects(cell);
        let r = |b: [f64; 4]| rect(b[0] as f32, b[1] as f32, b[2] as f32, b[3] as f32);
        let content = list_of(&[
            solid(r(red), color(lr::RED)),
            solid(r(blue), color(lr::BLUE)),
        ]);
        list.push_layer(layer(content, 0.5));
    }
    list
}

/// X5: golden `layer_opacity_1x`, `layer_opacity_1_5x` (G-L1 ≤ 3/255 so ảnh CPU đã duyệt, G-L2 so khoảng của
/// `layer_ref`); ba lớp D-L L7 với target = `V` = hộp bao đỏ ∪ xanh (48 dp vuông), không dựng lại
/// (`layer_rebuilds == 0`), bốn pass, ba target tạo mới trên pool rỗng.
#[test]
fn layer_opacity_golden() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    for (scale, name) in [
        (1.0f32, "layer_opacity_1x.png"),
        (1.5, "layer_opacity_1_5x.png"),
    ] {
        let Some(mut rig) = Rig::new() else {
            return;
        };
        let (image, work) = rig.draw(&opacity_scene(), (192.0, 64.0), scale, TRANSPARENT);
        let what = name.to_string();
        let c = rig.r.gpu.layer_counts;
        assert_eq!(
            (c.layers, c.flattened, c.culled, c.fallbacks, c.rebuilds),
            (3, 0, 0, 0, 0),
            "{what}: bộ đếm"
        );
        assert_eq!(work.layers, 3, "{what}: FrameWork::layers");
        assert_eq!(work.passes, 4, "{what}: passes");
        assert_eq!(work.targets_created, 3, "{what}: targets_created");
        let side = (48.0 * scale) as i64;
        assert_eq!(
            work.transient_peak_bytes,
            3 * (side * side * 4) as u64,
            "{what}: transient_peak_bytes"
        );
        let records = layer_hooks::records();
        assert_eq!(records.len(), 3, "{what}: bản ghi");
        for (cell, record) in records.iter().enumerate() {
            let (red, blue) = lr::opacity_rects(cell);
            let s = f64::from(scale);
            let v = pixel_box(
                (red[0].min(blue[0]) * s) as i64,
                (red[1].min(blue[1]) * s) as i64,
                (red[2].max(blue[2]) * s) as i64,
                (red[3].max(blue[3]) * s) as i64,
            );
            assert_eq!(record.row, LayerRow::L7, "{what} ô {cell}");
            assert_eq!(record.v, Some(v), "{what} ô {cell}: V");
            assert_eq!(record.builds, [v], "{what} ô {cell}: W");
            assert_eq!(record.target, Some(v), "{what} ô {cell}: T_L");
            assert_eq!(record.quad, Some(quad_of(v)), "{what} ô {cell}: quad");
            assert_eq!(record.out, Some(v), "{what} ô {cell}: Out(L)");
        }
        // G-L1: so golden CPU đã duyệt, mọi kênh ≤ 3/255.
        let (w, h, golden) = golden_cpu::stored(name);
        assert_eq!((w, h), (image.width, image.height), "{what}: cỡ golden");
        let worst = image
            .rgba
            .iter()
            .zip(&golden)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        println!("MEASURED layer b4 golden {name} max_diff={worst}");
        assert!(worst <= 3, "{what}: lệch golden {worst} > 3 (G-L1)");
        // G-L2: khoảng của mô hình 8 bit theo lần ghi.
        check_model(&image, &what, |x, y| {
            lr::pixel_nodes(lr::Scene::Opacity, f64::from(scale), x, y)
        });
    }
}

/// X7 và I-L9 (3.13): một khung có đúng một lớp mỗi dòng L7, L4, L1, L3 (nội dung ngoài clip), L3 (nội dung rỗng),
/// L5 (móc từ chối lần kiểm trước): `layers` 1, `layers_flattened` 1, `layers_culled` 3, lùi 1, `effects_skipped`
/// 1, hai pass; tổng bốn bộ đếm = số lớp. `FrameStats` của `render` mang ba bộ đếm; khung không lớp cho 0.
#[test]
fn layer_counters_exact() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let red = color(lr::RED);
    let fallback = Arc::new(list_of(&[solid(rect(120.0, 4.0, 136.0, 20.0), red)]));
    let mut list = DisplayList::new();
    list.push_rect(solid(rect(0.0, 0.0, 160.0, 32.0), Color::WHITE));
    list.push_layer(layer(
        list_of(&[solid(rect(4.0, 4.0, 20.0, 20.0), red)]),
        0.5,
    ));
    list.push_layer(layer(
        list_of(&[solid(rect(24.0, 4.0, 40.0, 20.0), red)]),
        1.0,
    ));
    list.push_layer(layer(
        list_of(&[solid(rect(44.0, 4.0, 60.0, 20.0), red)]),
        0.0,
    ));
    let mut outside = DisplayList::new();
    outside.push_layer(layer(
        list_of(&[solid(rect(100.0, 4.0, 116.0, 20.0), red)]),
        0.5,
    ));
    list.push_clip(clipped(rect(64.0, 0.0, 96.0, 32.0), outside));
    list.push_layer(layer(DisplayList::new(), 0.5));
    list.push_layer(layer(fallback.clone(), 0.5));
    layer_hooks::set_deny(Some(Deny {
        check: LayerCheck::Pre,
        cause: LayerDenial::Demand,
        select: Select::content(&fallback),
    }));
    let (_, work) = rig.draw(&list, (160.0, 32.0), 1.0, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    let rows: Vec<LayerRow> = layer_hooks::records().iter().map(|r| r.row).collect();
    assert_eq!(
        rows,
        [
            LayerRow::L7,
            LayerRow::L4,
            LayerRow::L1,
            LayerRow::L3,
            LayerRow::L3,
            LayerRow::L5
        ]
    );
    assert_eq!(
        (c.layers, c.flattened, c.culled, c.fallbacks),
        (1, 1, 3, 1),
        "bộ đếm"
    );
    assert_eq!(c.layers + c.flattened + c.culled + c.fallbacks, 6, "I-L9");
    assert_eq!(
        (work.layers, work.layers_flattened, work.layers_culled),
        (1, 1, 3),
        "FrameWork"
    );
    assert_eq!(work.effects_skipped, 1, "effects_skipped");
    assert_eq!(work.passes, 2, "passes");
    assert_eq!(
        c.denied(LayerCheck::Pre, LayerDenial::Demand),
        1,
        "layer_denials (i)"
    );
    assert_eq!((c.rebuilds, c.nested_skipped), (0, 0));
    // `FrameStats` của `render` công khai.
    rig.r.set_profile_level(ProfileLevel::Counters);
    rig.r
        .render(
            &list,
            Size::new(160.0, 32.0),
            1.0,
            Color::WHITE,
            Some(&mut rig.text),
        )
        .expect("render");
    let stats = rig.r.last_frame_stats();
    assert_eq!(
        (stats.layers, stats.layers_flattened, stats.layers_culled),
        (1, 1, 3),
        "FrameStats"
    );
    layer_hooks::reset();
    let plain = list_of(&[solid(rect(0.0, 0.0, 160.0, 32.0), Color::WHITE)]);
    rig.r
        .render(
            &plain,
            Size::new(160.0, 32.0),
            1.0,
            Color::WHITE,
            Some(&mut rig.text),
        )
        .expect("render");
    let stats = rig.r.last_frame_stats();
    assert_eq!(
        (stats.layers, stats.layers_flattened, stats.layers_culled),
        (0, 0, 0),
        "khung không lớp"
    );
    let c = rig.r.gpu.layer_counts;
    assert_eq!(
        (c.layers, c.flattened, c.culled, c.fallbacks),
        (0, 0, 0, 0),
        "khung không lớp: bộ đếm về 0"
    );
}

// ---------------------------------------------------------------- I-L2, I-L3

/// Một lá mỗi loại của V1 (rect có viền, rect có bóng, rect gradient, path tuỳ chọn, chữ), alpha mọi màu nhân `k`.
fn leaves(k: f32, with_path: bool) -> DisplayList {
    let a = |c: Color| faded(c, k);
    let mut list = DisplayList::new();
    list.push_rect(
        solid(rect(4.0, 4.0, 28.0, 24.0), a(color(lr::RED)))
            .rounded(4.0)
            .bordered(2.0, a(color(lr::BLUE))),
    );
    list.push_rect(
        solid(rect(36.0, 6.0, 56.0, 22.0), a(color(lr::GREEN))).with_shadow(BoxShadow::css(
            2.0,
            2.0,
            4.0,
            0.0,
            a(Color::new(0.0, 0.0, 0.0, 0.5)),
        )),
    );
    let gradient = LinearGradient::new(
        Point::new(4.0, 0.0),
        Point::new(44.0, 0.0),
        vec![
            GradientStop::new(0.0, a(color(lr::RED))),
            GradientStop::new(1.0, a(color(lr::BLUE))),
        ],
        Spread::Clamp,
    )
    .expect("gradient hợp lệ");
    list.push_rect(solid(rect(4.0, 30.0, 44.0, 58.0), a(color(lr::RED))).with_paint(gradient));
    if with_path {
        let mut b = PathBuilder::new();
        b.move_to(Point::new(50.0, 30.0))
            .line_to(Point::new(90.0, 30.0))
            .line_to(Point::new(70.0, 58.0))
            .close();
        let path = b.finish().expect("path hợp lệ");
        list.push_path(PathPrimitive::fill(
            path,
            FillRule::NonZero,
            a(color(lr::RED)),
        ));
    }
    // y = 18 dp: ước lượng chữ (± 1 em) không chạm mép trên, nên gốc `g` khác 0 ở cả hai trục.
    list.push_text(text((60.0, 18.0), a(Color::BLACK), 14.0));
    list
}

/// I-L2: lớp `o = 1` (D-L L4) vẽ như nội dung đặt thẳng: từng byte, cùng `passes` và `targets_created`, không target;
/// cả khi lớp nằm trong `Clip` (clip của nội dung = clip tổ tiên), scale 1,25.
#[test]
fn layer_flatten_matches_direct() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (96.0, 64.0);
    for in_clip in [false, true] {
        let what = format!("trong clip: {in_clip}");
        let wrap = |content: DisplayList| {
            let mut list = DisplayList::new();
            list.push_rect(solid(rect(0.0, 0.0, 96.0, 64.0), Color::WHITE));
            if in_clip {
                list.push_clip(clipped(rect(10.0, 8.0, 80.0, 50.0), content));
            } else {
                for p in content.iter() {
                    list.push(p.clone());
                }
            }
            list
        };
        let mut layered = DisplayList::new();
        layered.push_layer(layer(leaves(1.0, true), 1.0));
        let (direct, direct_work) = rig.draw(&wrap(leaves(1.0, true)), size, 1.25, TRANSPARENT);
        let (got, work) = rig.draw(&wrap(layered), size, 1.25, TRANSPARENT);
        let c = rig.r.gpu.layer_counts;
        assert_eq!((c.flattened, c.layers, c.culled), (1, 0, 0), "{what}");
        assert_eq!(only_record(&what).row, LayerRow::L4, "{what}");
        assert_eq!(work.passes, direct_work.passes, "{what}: passes");
        assert_eq!(work.targets_created, direct_work.targets_created, "{what}");
        // Lệnh `Layer` tự nó là một primitive; nội dung đếm một lần.
        assert_eq!(
            work.primitives,
            direct_work.primitives + 1,
            "{what}: primitives"
        );
        same(&got, &direct, &what);
    }
}

/// Mọi loại lá trong target lớp (gốc `g` trừ ở rect, viền, bóng, gradient, path, chữ; 3.6): lớp `o = 0,5` chứa một lá
/// mỗi loại, scale 1,25, nền trắng. Oracle `T_d ± 1` (6.4) cho **mọi** pixel của `T_L`: `T_d` là cùng nội dung vẽ thẳng
/// trên nền trong suốt. Test thêm ngoài danh sách b4: không test nào khác so ảnh của bóng, viền hay path trong target.
#[test]
fn layer_leaves_in_target_match_direct() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (96.0, 64.0);
    let (td, _) = rig.draw(&leaves(1.0, true), size, 1.25, TRANSPARENT);
    let mut list = DisplayList::new();
    list.push_layer(layer(leaves(1.0, true), 0.5));
    let (image, _) = rig.draw(&list, size, 1.25, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!((c.layers, c.rebuilds), (1, 0), "bộ đếm");
    let record = only_record("lá trong target");
    assert_eq!(record.row, LayerRow::L7);
    let t = record.target.expect("T_L");
    assert!(t.x0 > 0 && t.y0 > 0, "gốc khác 0: {t:?}");
    check_text(
        &image,
        &td,
        t,
        "lá trong target",
        |_, _| true,
        |_, _| Vec::new(),
    );
}

/// #263 trong lớp: hình rộng hay cao 0,5 px phủ đúng nửa pixel, cả khi lớp có target (`o = 0,5`) lẫn khi làm phẳng (`o = 1`),
/// có bóng hay không. Mỗi cảnh chỉ một hình mỏng cạnh một hình thường: hình mỏng khác trong cùng lượt sẽ che lỗi chọn sai
/// loại lượt. Pipeline hình thường cho độ phủ 0,75 thay 0,5.
#[test]
fn layer_thin_rects_cover_half_a_pixel() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let red = color(lr::RED);
    let clear_shadow = BoxShadow::css(0.0, 0.0, 1.0, 0.0, TRANSPARENT);
    let column = solid(rect(10.25, 5.0, 10.75, 30.0), red);
    let row = solid(rect(8.0, 12.25, 18.0, 12.75), red);
    for (name, thin, (x, y)) in [
        ("cột", column.clone(), (10, 15)),
        ("hàng", row, (13, 12)),
        ("cột có bóng", column.with_shadow(clear_shadow), (10, 15)),
    ] {
        for (opacity, target) in [(0.5_f32, true), (1.0, false)] {
            let what = format!("{name}, o = {opacity}");
            let normal = solid(rect(20.0, 20.0, 30.0, 30.0), red);
            let mut list = DisplayList::new();
            list.push_layer(layer(list_of(&[thin.clone(), normal]), opacity));
            let (image, _) = rig.draw(&list, (40.0, 40.0), 1.0, TRANSPARENT);
            assert_eq!(only_record(&what).target.is_some(), target, "{what}");
            let want = (127.5 * opacity).round() as u8;
            let got = image.pixel(x, y);
            assert!(got[3].abs_diff(want) <= 1, "{what}: {got:?}, alpha {want}");
        }
    }
}

/// Lớp chỉ có một rect đỏ `r` (dp) với opacity `o`.
fn red_layer(r: Rect, o: f32) -> LayerPrimitive {
    layer(list_of(&[solid(r, color(lr::RED))]), o)
}

/// Ảnh có lớp bị cull bằng ảnh không lớp từng byte, không target, cùng số pass, `layers_culled == 1`, dòng D-L `row`,
/// `Out(L) = ∅`.
fn assert_culled(
    rig: &mut Rig,
    with_layer: &DisplayList,
    without: &DisplayList,
    size: (f32, f32),
    row: LayerRow,
    what: &str,
) {
    let (want, want_work) = rig.draw(without, size, 1.0, Color::WHITE);
    let (got, work) = rig.draw(with_layer, size, 1.0, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!(
        (c.culled, c.layers, c.flattened, c.fallbacks),
        (1, 0, 0, 0),
        "{what}"
    );
    assert_eq!(work.layers_culled, 1, "{what}: FrameWork");
    let record = only_record(what);
    assert_eq!(
        (record.row, record.out, record.target),
        (row, None, None),
        "{what}"
    );
    assert_eq!(work.targets_created, 0, "{what}: targets_created");
    assert_eq!(work.passes, want_work.passes, "{what}: passes");
    same(&got, &want, what);
}

/// I-L3, D-L L1: `o == 0` (kể cả NaN và âm, kẹp về 0) bỏ lớp không vẽ gì.
#[test]
fn layer_cull_opacity_zero() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let base = list_of(&[solid(rect(2.0, 2.0, 12.0, 12.0), color(lr::BLUE))]);
    for o in [0.0, f32::NAN, -1.0] {
        let mut list = base.clone();
        list.push_layer(red_layer(rect(10.0, 6.0, 30.0, 26.0), o));
        assert_culled(
            &mut rig,
            &list,
            &base,
            (64.0, 32.0),
            LayerRow::L1,
            &format!("o = {o}"),
        );
    }
}

/// I-L3: nội dung nằm ngoài clip tổ tiên (D-L L3: `V_p = ∅` sau khi cắt), và lớp có hình nằm ngoài clip (L2:
/// `S ∩ K = ∅`). Không hình thì `K` luôn nằm trong `D`: L2 cần hình.
#[test]
fn layer_cull_outside_clip() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let clip = rect(0.0, 0.0, 32.0, 32.0);
    let base = || list_of(&[solid(rect(2.0, 2.0, 12.0, 12.0), color(lr::BLUE))]);
    let with_clip = |inner: Option<LayerPrimitive>| {
        let mut list = base();
        let mut content = DisplayList::new();
        if let Some(l) = inner {
            content.push_layer(l);
        }
        list.push_clip(clipped(clip, content));
        list
    };
    assert_culled(
        &mut rig,
        &with_clip(Some(red_layer(rect(40.0, 6.0, 60.0, 26.0), 0.5))),
        &with_clip(None),
        (64.0, 32.0),
        LayerRow::L3,
        "nội dung ngoài clip",
    );
    let shape = LayerShape::rounded_rect(rect(40.0, 4.0, 60.0, 28.0), 4.0).expect("hình");
    let shaped = layer(
        list_of(&[solid(rect(0.0, 0.0, 64.0, 32.0), color(lr::RED))]),
        0.5,
    )
    .with_shape(shape);
    assert_culled(
        &mut rig,
        &with_clip(Some(shaped)),
        &with_clip(None),
        (64.0, 32.0),
        LayerRow::L2,
        "hình ngoài clip",
    );
}

/// I-L3, D-L L3: nội dung rỗng, hoặc chỉ có rect cỡ 0, không vẽ gì.
#[test]
fn layer_cull_empty_content() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let base = list_of(&[solid(rect(2.0, 2.0, 12.0, 12.0), color(lr::BLUE))]);
    for (what, content) in [
        ("rỗng", DisplayList::new()),
        (
            "rect cỡ 0",
            list_of(&[solid(rect(10.0, 6.0, 10.0, 26.0), color(lr::RED))]),
        ),
    ] {
        let mut list = base.clone();
        list.push_layer(layer(content, 0.5));
        assert_culled(&mut rig, &list, &base, (64.0, 32.0), LayerRow::L3, what);
    }
}

// ---------------------------------------------------------------- gốc toạ độ, mép

/// Mép nguyên pixel (3.6): rect đỏ [10, 6]–[30, 26] trong lớp `o = 0,5` trên nền trắng: `V` = target = [10, 6]–[30, 26],
/// `g` = (10, 6), quad = `V`. Mọi pixel trong `V` (gồm hàng và cột biên) bằng nhau từng byte và nằm trong khoảng (bề
/// rộng 0), mọi pixel ngoài `V` (gồm hàng và cột ngay ngoài) là nền trắng từng byte: blit lấy đúng một texel. Gốc lệch
/// 1 pixel (PL-6) làm cột x = 29 trong suốt trong target ⇒ khác pixel giữa.
#[test]
fn layer_texel_edges_exact() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let mut list = DisplayList::new();
    list.push_layer(red_layer(rect(10.0, 6.0, 30.0, 26.0), 0.5));
    let (image, work) = rig.draw(&list, (64.0, 32.0), 1.0, Color::WHITE);
    let v = pixel_box(10, 6, 30, 26);
    let record = only_record("mép");
    assert_eq!(record.row, LayerRow::L7);
    assert_eq!(record.v, Some(v), "V");
    assert_eq!(record.builds, [v], "W (gốc g = (10, 6))");
    assert_eq!(record.target, Some(v), "T_L");
    assert_eq!(record.quad, Some([10.0, 6.0, 20.0, 20.0]), "quad");
    assert_eq!(work.transient_peak_bytes, bytes(v));
    let center = image.pixel(20, 16);
    let model = lr::interval(
        lr::WHITE,
        &[Node::target(
            0.5,
            1.0,
            vec![Node::leaf(lr::opaque(lr::RED))],
        )],
        lr::EPS_Q,
    );
    assert_eq!(model.width(), 0, "mép nguyên: bề rộng khoảng 0");
    assert!(
        within(center, &model),
        "pixel giữa {center:?} ngoài {model:?}"
    );
    for y in 0..image.height {
        for x in 0..image.width {
            let want = if contains(v, x, y) { center } else { [255; 4] };
            assert_eq!(image.pixel(x, y), want, "pixel ({x}, {y})");
        }
    }
}

/// Một ca của `layer_fractional_coords`: lớp `o = 0,5` chứa rect đỏ `r` (dp) trong `Clip` `clip` (dp), canvas `size`
/// dp ở `scale`, nền trắng. Khẳng định trước ảnh: không dựng lại, dòng L7, `T_L = V`, góc `g` = `origin`, cỡ target
/// `dims` (nếu có). Ảnh: pixel trong `T_L` theo khoảng (độ phủ `f64` của rect ∩ `K`), pixel ngoài `T_L` trắng từng byte.
#[allow(clippy::too_many_arguments)]
fn fractional_case(
    rig: &mut Rig,
    what: &str,
    size: (f32, f32),
    scale: f32,
    clip: Rect,
    r: [f32; 4],
    origin: (i64, i64),
    dims: Option<(i64, i64)>,
) {
    let mut content = DisplayList::new();
    content.push_layer(red_layer(rect(r[0], r[1], r[2], r[3]), 0.5));
    let mut list = DisplayList::new();
    list.push_clip(clipped(clip, content));
    let (image, _) = rig.draw(&list, size, scale, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!(
        (c.layers, c.rebuilds),
        (1, 0),
        "{what}: layers, layer_rebuilds"
    );
    let record = only_record(what);
    assert_eq!(record.row, LayerRow::L7, "{what}");
    let v = record.v.expect("V");
    assert_eq!((v.x0, v.y0), origin, "{what}: g");
    if let Some(dims) = dims {
        assert_eq!((v.x1 - v.x0, v.y1 - v.y0), dims, "{what}: cỡ target");
    }
    assert_eq!(record.target, Some(v), "{what}: T_L = V");
    assert_eq!(record.quad, Some(quad_of(v)), "{what}: quad");
    let s = f64::from(scale);
    let px = [r[0], r[1], r[2], r[3]].map(|c| f64::from(c) * s);
    let modelled = check_model(&image, what, |x, y| {
        if !contains(v, x, y) {
            return (lr::WHITE, Vec::new());
        }
        let leaves: Vec<Node> = rect_leaf(lr::RED, px, x, y).into_iter().collect();
        if leaves.is_empty() {
            return (lr::WHITE, Vec::new());
        }
        (lr::WHITE, vec![Node::target(0.5, 1.0, leaves)])
    });
    assert!(modelled > 0, "{what}: lớp không phủ pixel nào");
    for y in 0..image.height {
        for x in 0..image.width {
            if !contains(v, x, y) {
                assert_eq!(
                    image.pixel(x, y),
                    [255; 4],
                    "{what}: ({x}, {y}) ngoài Out(L)"
                );
            }
        }
    }
}

/// Toạ độ phân số và gốc lớn (3.6, I-L5, G-L2): (a) mép rect phân số ngay ngoài clip nguyên ở 1,25x, `g.x` = 40; (b)
/// gốc 8.003 trên offscreen 8.192 px (`E_p` làm tròn ra ngoài: `g.x` = 8.003, không 8.004); (c) toạ độ âm (`g.x` = 16)
/// và rect từ 0,1 dp tới 8.100 dp trong clip [8.000, 8.192] (`g.x` = 8.000, phép trừ gốc làm tròn); (d) clip cạnh phân
/// số ở 1,25x: `K` theo `PixelRect::from_clip` = [40, 11]–[80, 52], `g` = (40, 11), target 40 × 41, hàng 51 vẽ, hàng
/// 52 không đổi.
#[test]
fn layer_fractional_coords() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    fractional_case(
        &mut rig,
        "(a) mép phân số ngoài clip nguyên",
        (96.0, 64.0),
        1.25,
        rect(32.0, 8.0, 64.0, 40.0),
        [31.9, 12.3, 50.1, 30.7],
        (40, 15),
        None,
    );
    fractional_case(
        &mut rig,
        "(c) toạ độ âm",
        (64.0, 32.0),
        1.0,
        rect(16.0, 0.0, 48.0, 32.0),
        [-10.75, 4.25, 20.5, 30.75],
        (16, 4),
        None,
    );
    fractional_case(
        &mut rig,
        "(d) clip cạnh phân số",
        (96.0, 64.0),
        1.25,
        Rect::new(Point::new(32.3, 8.5), Size::new(31.7, 32.3)),
        [30.0, 6.0, 70.0, 46.0],
        (40, 11),
        Some((40, 41)),
    );
    if rig.r.max_texture_dimension() < 8192 {
        println!(
            "SKIPPED-CAPABILITY layer_fractional_coords (b): max_texture_dimension {} < 8192",
            rig.r.max_texture_dimension()
        );
        return;
    }
    fractional_case(
        &mut rig,
        "(b) gốc lớn",
        (8192.0, 64.0),
        1.0,
        rect(8000.0, 0.0, 8192.0, 64.0),
        [8003.25, 16.5, 8100.75, 40.25],
        (8003, 16),
        Some((98, 25)),
    );
    fractional_case(
        &mut rig,
        "(c) gốc lớn, rect từ 0,1 dp",
        (8192.0, 64.0),
        1.0,
        rect(8000.0, 0.0, 8192.0, 64.0),
        [0.1, 4.25, 8100.0, 30.75],
        (8000, 4),
        Some((100, 27)),
    );
}

/// Bản ghi gradient trừ gốc `g` (PL-5): lớp `o = 0,5` chứa rect [32, 16]–[96, 64] dp tô gradient ngang đen → trắng từ
/// x = 32 tới 96 dp, nền trắng, 1x và 1,5x; `g` = (32, 16) dp. Oracle: `sample ± 3` tại tâm pixel (toạ độ khung).
#[test]
fn layer_gradient_origin() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let gradient = LinearGradient::new(
        Point::new(32.0, 0.0),
        Point::new(96.0, 0.0),
        vec![
            GradientStop::new(0.0, Color::BLACK),
            GradientStop::new(1.0, Color::WHITE),
        ],
        Spread::Clamp,
    )
    .expect("gradient hợp lệ");
    let mut list = DisplayList::new();
    list.push_layer(layer(
        list_of(&[solid(rect(32.0, 16.0, 96.0, 64.0), Color::BLACK).with_paint(gradient.clone())]),
        0.5,
    ));
    for scale in [1.0f32, 1.5] {
        let what = format!("gradient {scale}x");
        let (image, _) = rig.draw(&list, (96.0, 64.0), scale, Color::WHITE);
        let s = f64::from(scale);
        let t = pixel_box(
            (32.0 * s) as i64,
            (16.0 * s) as i64,
            (96.0 * s) as i64,
            (64.0 * s) as i64,
        );
        let record = only_record(&what);
        assert_eq!(
            (record.row, record.target),
            (LayerRow::L7, Some(t)),
            "{what}: g"
        );
        assert_eq!(rig.r.gpu.layer_counts.rebuilds, 0, "{what}");
        let modelled = check_model(&image, &what, |x, y| {
            if contains(t, x, y) {
                let leaf = gradient_leaf(&gradient, s, x, y);
                (lr::WHITE, vec![Node::target(0.5, 1.0, vec![leaf])])
            } else {
                (lr::WHITE, Vec::new())
            }
        });
        assert_eq!(modelled as u64, bytes(t) / 4, "{what}");
    }
}

// ---------------------------------------------------------------- chữ

/// Nội dung chữ "Ag" đen 16 dp tại `origin` (dp) và lá phía trước tuỳ chọn.
fn text_content(origin: (f32, f32), before: Option<RectPrimitive>) -> DisplayList {
    let mut list = DisplayList::new();
    if let Some(r) = before {
        list.push_rect(r);
    }
    list.push_text(text(origin, Color::BLACK, 16.0));
    list
}

/// `content` trong `Clip` `clip`, hoặc lớp `o` chứa `content` trong `Clip` `clip`.
fn in_clip(clip: Rect, content: DisplayList, opacity: Option<f32>) -> DisplayList {
    let inner = match opacity {
        Some(o) => {
            let mut list = DisplayList::new();
            list.push_layer(layer(content, o));
            list
        }
        None => content,
    };
    let mut list = DisplayList::new();
    list.push_clip(clipped(clip, inner));
    list
}

/// Oracle chữ (6.4): pixel trong `t` theo `T_d ± 1` ghép `o = 0,5` lên trắng (thay chuỗi lá của lớp) khi `glyph(x, y)`,
/// ngược lại theo `other`; pixel ngoài `t` là nền. Mọi pixel glyph có mực của `td` phải nằm trong `t`: kỳ vọng ngoài `t` lấy
/// từ chính `t`, nên target bị thu nhỏ làm mất glyph chỉ lộ ra ở đây.
fn check_text(
    image: &Image,
    td: &Image,
    t: PixelBox,
    what: &str,
    glyph: impl Fn(u32, u32) -> bool,
    other: impl Fn(u32, u32) -> Vec<Node>,
) {
    for (x, y) in (0..td.height).flat_map(|y| (0..td.width).map(move |x| (x, y))) {
        assert!(
            contains(t, x, y) || !glyph(x, y) || td.pixel(x, y)[3] == 0,
            "{what}: mực ở ({x}, {y}) nằm ngoài target {t:?}"
        );
    }
    check_model(image, what, |x, y| {
        if !contains(t, x, y) {
            return (lr::WHITE, Vec::new());
        }
        let content = if glyph(x, y) {
            vec![state_from(td.pixel(x, y))]
        } else {
            other(x, y)
        };
        (lr::WHITE, vec![Node::target(0.5, 1.0, content)])
    });
}

/// D-L L9 và L6 (3.4, R-1): ước lượng chữ không bao giờ tự nó gây cull. Ca chính: chữ tại (40, 8) dp trong `Clip`
/// [32, 0]–[64, 32] dp, móc dời `E_t` −64 px nên `V = ∅`; lần dựng đầu có `W = SKD` = [32, 0]–[64, 32] px, mực thật
/// tràn ⇒ dựng lại một lần với `V'` khác rỗng, quad ghép = `T_L = V'`, pixel đổi nằm trong `Out(L) = V'` và có, ảnh
/// theo oracle chữ. Ca phụ (L6): chữ tại (0, 8) dp, mực ngoài clip ⇒ cull, ảnh bằng ảnh không lớp từng byte.
#[test]
fn layer_text_estimate_outside_clip_not_culled() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let clip = rect(32.0, 0.0, 64.0, 32.0);
    let size = (96.0, 32.0);
    let (blank, _) = rig.draw(&DisplayList::new(), size, 1.0, Color::WHITE);
    let (td, _) = rig.draw(
        &in_clip(clip, text_content((40.0, 8.0), None), None),
        size,
        1.0,
        TRANSPARENT,
    );
    layer_hooks::set_text_shift(Some((-64, 0)));
    let (image, work) = rig.draw(
        &in_clip(clip, text_content((40.0, 8.0), None), Some(0.5)),
        size,
        1.0,
        Color::WHITE,
    );
    let c = rig.r.gpu.layer_counts;
    assert_eq!((c.culled, c.rebuilds, c.layers), (0, 1, 1), "ca chính");
    let record = only_record("ca chính");
    assert_eq!((record.row, record.v), (LayerRow::L9, None), "ca chính");
    assert_eq!(record.builds.len(), 2, "hai lần dựng");
    assert_eq!(record.builds[0], pixel_box(32, 0, 64, 32), "W = SKD");
    let t = record.target.expect("T_L = V'");
    assert_eq!(record.builds[1], t, "lần dựng hai có W = V'");
    assert!(t.x0 >= 32 && t.x1 <= 64, "V' ⊆ K: {t:?}");
    assert_eq!(record.quad, Some(quad_of(t)), "quad = T_L");
    assert_eq!(record.out, Some(t), "Out(L) = V'");
    assert_eq!(work.transient_peak_bytes, bytes(t));
    let changed = unchanged_outside(&image, &blank, Some(t), "ca chính");
    assert!(
        changed > 0,
        "ca chính: không pixel nào trong clip đổi (glyph mất)"
    );
    check_text(&image, &td, t, "ca chính", |_, _| true, |_, _| Vec::new());
    // Ca phụ (L6, `V = ∅`).
    let (image, work) = rig.draw(
        &in_clip(clip, text_content((0.0, 8.0), None), Some(0.5)),
        size,
        1.0,
        Color::WHITE,
    );
    let c = rig.r.gpu.layer_counts;
    assert_eq!((c.culled, c.rebuilds, c.layers), (1, 0, 0), "ca phụ");
    let record = only_record("ca phụ");
    assert_eq!((record.row, record.v), (LayerRow::L6, None), "ca phụ");
    assert_eq!(work.targets_created, 0, "ca phụ: không target");
    same(&image, &blank, "ca phụ");
}

/// D-L L4 xét trước mực (PL-49): cùng cảnh và móc với ca chính ở trên nhưng `o = 1` ⇒ làm phẳng, không target,
/// không dựng lại, cùng số pass, ảnh bằng chữ đặt thẳng trong cùng `Clip` từng byte.
#[test]
fn layer_text_estimate_outside_clip_flattened() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let clip = rect(32.0, 0.0, 64.0, 32.0);
    let size = (96.0, 32.0);
    let (direct, direct_work) = rig.draw(
        &in_clip(clip, text_content((40.0, 8.0), None), None),
        size,
        1.0,
        Color::WHITE,
    );
    layer_hooks::set_text_shift(Some((-64, 0)));
    let (image, work) = rig.draw(
        &in_clip(clip, text_content((40.0, 8.0), None), Some(1.0)),
        size,
        1.0,
        Color::WHITE,
    );
    let c = rig.r.gpu.layer_counts;
    assert_eq!(
        (c.flattened, c.layers, c.culled, c.rebuilds),
        (1, 0, 0, 0),
        "bộ đếm"
    );
    assert_eq!(only_record("làm phẳng").row, LayerRow::L4);
    assert_eq!(work.targets_created, 0, "targets_created");
    assert_eq!(work.passes, direct_work.passes, "passes");
    same(&image, &direct, "làm phẳng");
}

/// D-L L6 với `V ≠ ∅` (PL-48): chữ tại (0, 8) dp (mực ngoài `Clip` [32, 0]–[64, 32]), móc dời `E_t` +40 px nên
/// `V ≠ ∅`; mực thật rỗng ⇒ cull sau dựng: không target, cùng số pass, ảnh bằng ảnh không lớp từng byte.
#[test]
fn layer_text_estimate_inside_clip_ink_outside_culled() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let clip = rect(32.0, 0.0, 64.0, 32.0);
    let size = (96.0, 32.0);
    let (blank, blank_work) = rig.draw(&DisplayList::new(), size, 1.0, Color::WHITE);
    layer_hooks::set_text_shift(Some((40, 0)));
    let (image, work) = rig.draw(
        &in_clip(clip, text_content((0.0, 8.0), None), Some(0.5)),
        size,
        1.0,
        Color::WHITE,
    );
    let c = rig.r.gpu.layer_counts;
    assert_eq!((c.culled, c.layers, c.rebuilds), (1, 0, 0), "bộ đếm");
    let record = only_record("L6");
    assert_eq!(record.row, LayerRow::L6);
    assert!(record.v.is_some(), "V ≠ ∅");
    assert_eq!(work.targets_created, 0, "targets_created");
    assert_eq!(work.passes, blank_work.passes, "passes");
    same(&image, &blank, "L6");
}

/// Định nghĩa `V` (3.4, PL-50): `V` là hộp bao của các phần đã cắt, không cắt hộp bao. `Clip` [32, 0]–[64, 32] dp chứa
/// lớp `o = 0,5` với rect đục [36, 4]–[44, 12] dp và chữ tại (90, 8) dp (`E_t` ngoài clip): `V` = [36, 4]–[44, 12] px,
/// `transient_peak_bytes` = 256.
#[test]
fn layer_bounds_union_of_clipped_parts() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let content = text_content(
        (90.0, 8.0),
        Some(solid(rect(36.0, 4.0, 44.0, 12.0), color(lr::RED))),
    );
    let (_, work) = rig.draw(
        &in_clip(rect(32.0, 0.0, 64.0, 32.0), content, Some(0.5)),
        (128.0, 32.0),
        1.0,
        Color::WHITE,
    );
    let v = pixel_box(36, 4, 44, 12);
    let record = only_record("hợp phần đã cắt");
    assert_eq!(
        (record.row, record.v, record.target),
        (LayerRow::L7, Some(v), Some(v))
    );
    assert_eq!(rig.r.gpu.layer_counts.rebuilds, 0, "layer_rebuilds");
    assert_eq!(work.transient_peak_bytes, 256, "transient_peak_bytes");
}

/// Chữ trong target lớp (PL-28): canvas 96 × 32 dp nền trắng, `Clip` [32, 0]–[96, 32] dp chứa lớp `o = 0,5` với chữ
/// "Ag" đen 16 dp tại (40, 8) dp, 1x và 1,5x. Gốc dự kiến tính độc lập: `E_t` bắt đầu (24, −8) dp, cắt clip ⇒ `g` =
/// (32, 0) dp. Khẳng định `g`, `I ⊆ V` (dòng L7) và `layer_rebuilds == 0` trước ảnh; ảnh theo `T_d ± 1`.
#[test]
fn layer_text_matches_direct() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let clip = rect(32.0, 0.0, 96.0, 32.0);
    for scale in [1.0f32, 1.5] {
        let what = format!("chữ {scale}x");
        let (td, _) = rig.draw(
            &in_clip(clip, text_content((40.0, 8.0), None), None),
            (96.0, 32.0),
            scale,
            TRANSPARENT,
        );
        let (image, _) = rig.draw(
            &in_clip(clip, text_content((40.0, 8.0), None), Some(0.5)),
            (96.0, 32.0),
            scale,
            Color::WHITE,
        );
        let record = only_record(&what);
        assert_eq!(record.row, LayerRow::L7, "{what}: I ⊆ V");
        assert_eq!(rig.r.gpu.layer_counts.rebuilds, 0, "{what}: layer_rebuilds");
        let t = record.target.expect("T_L");
        assert_eq!((t.x0, t.y0), ((32.0 * scale) as i64, 0), "{what}: g");
        check_text(&image, &td, t, &what, |_, _| true, |_, _| Vec::new());
    }
}

/// Chữ chồng gradient trong cùng lớp (PL-3 ở lõi glyph): nội dung là rect [32, 0]–[96, 32] dp tô gradient đỏ → xanh
/// rồi chữ "Ag" đen tại (40, 8) dp, cùng `Clip` và lớp như test trên; `V` = `K ∩ D`, `g` = (32, 0) dp. Pixel glyph
/// (ảnh chữ riêng có alpha khác 0 trong lân cận 1 px) theo `T_d ± 1`, pixel khác theo `sample ± 3`.
#[test]
fn layer_text_over_gradient() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let clip = rect(32.0, 0.0, 96.0, 32.0);
    let gradient = LinearGradient::new(
        Point::new(32.0, 0.0),
        Point::new(96.0, 0.0),
        vec![
            GradientStop::new(0.0, color(lr::RED)),
            GradientStop::new(1.0, color(lr::BLUE)),
        ],
        Spread::Clamp,
    )
    .expect("gradient hợp lệ");
    let base = solid(rect(32.0, 0.0, 96.0, 32.0), color(lr::RED)).with_paint(gradient.clone());
    for scale in [1.0f32, 1.5] {
        let what = format!("chữ trên gradient {scale}x");
        let size = (96.0, 32.0);
        let (glyphs, _) = rig.draw(
            &in_clip(clip, text_content((40.0, 8.0), None), None),
            size,
            scale,
            TRANSPARENT,
        );
        let (td, _) = rig.draw(
            &in_clip(clip, text_content((40.0, 8.0), Some(base.clone())), None),
            size,
            scale,
            TRANSPARENT,
        );
        let (image, _) = rig.draw(
            &in_clip(
                clip,
                text_content((40.0, 8.0), Some(base.clone())),
                Some(0.5),
            ),
            size,
            scale,
            Color::WHITE,
        );
        let record = only_record(&what);
        let s = f64::from(scale);
        let k = pixel_box(
            (32.0 * s) as i64,
            0,
            image.width.into(),
            image.height.into(),
        );
        assert_eq!(
            (record.row, record.target),
            (LayerRow::L7, Some(k)),
            "{what}: V = K ∩ D"
        );
        assert_eq!(rig.r.gpu.layer_counts.rebuilds, 0, "{what}: layer_rebuilds");
        let glyph = |x: u32, y: u32| {
            (x.saturating_sub(1)..=(x + 1).min(glyphs.width - 1)).any(|gx| {
                (y.saturating_sub(1)..=(y + 1).min(glyphs.height - 1))
                    .any(|gy| glyphs.pixel(gx, gy)[3] > 0)
            })
        };
        let glyph_pixels = (0..image.height)
            .flat_map(|y| (0..image.width).map(move |x| (x, y)))
            .filter(|&(x, y)| glyph(x, y))
            .count();
        assert!(glyph_pixels > 0, "{what}: có glyph");
        check_text(&image, &td, k, &what, glyph, |x, y| {
            vec![gradient_leaf(&gradient, s, x, y)]
        });
    }
}

// ---------------------------------------------------------------- dựng lại (3.6 (iv))

/// Cảnh dựng lại: lớp `o = 0,5` chứa rect đỏ [8, 4]–[40, 28] dp, canvas 48 × 32 dp nền trắng (lớp là lệnh duy nhất).
/// Móc thu `E` 8 px ở cạnh phải: `V` = [8, 4]–[32, 28] (2.304 B), mực tràn ⇒ `V'` = [8, 4]–[40, 28] (3.072 B).
const REBUILD_SIZE: (u32, u32) = (48, 32);

fn rebuild_scene() -> DisplayList {
    let mut list = DisplayList::new();
    list.push_layer(red_layer(rect(8.0, 4.0, 40.0, 28.0), 0.5));
    list
}

/// `V` sau móc thu 8 px ở `edges`.
fn rebuild_v(edges: Edges) -> PixelBox {
    match edges {
        Edges::Right => pixel_box(8, 4, 32, 28),
        Edges::LeftTop => pixel_box(16, 12, 40, 28),
    }
}

fn rebuild_v2() -> PixelBox {
    pixel_box(8, 4, 40, 28)
}

/// Bộ vẽ mới, khung khởi động không lớp, pool không có ô nào (ngân sách tính tay có nghĩa), móc thu `edges` đặt sẵn.
fn rebuild_rig(edges: Edges) -> Option<Rig> {
    let mut rig = Rig::new()?;
    let size = (REBUILD_SIZE.0 as f32, REBUILD_SIZE.1 as f32);
    rig.draw(&DisplayList::new(), size, 1.0, Color::WHITE);
    assert_eq!(
        rig.r.gpu.pool_bytes(),
        (0, 0, 0),
        "pool rỗng trước khung đo"
    );
    layer_hooks::set_shrink(Some(Shrink {
        px: 8,
        edges,
        select: Select::All,
    }));
    Some(rig)
}

/// Khung dựng lại thành công (L9): lần dựng đầu có `W = V` (gốc `g` = góc của `V`), lần hai `W = V'` (gốc `g'`), một
/// target cỡ `V'`, quad = `V'`, ảnh theo khoảng.
fn assert_rebuilt(rig: &mut Rig, edges: Edges, what: &str) {
    let size = (REBUILD_SIZE.0 as f32, REBUILD_SIZE.1 as f32);
    let (image, work) = rig.draw(&rebuild_scene(), size, 1.0, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!((c.rebuilds, c.layers, c.fallbacks), (1, 1, 0), "{what}");
    assert_eq!(work.targets_created, 1, "{what}: targets_created");
    assert_eq!(work.passes, 2, "{what}: passes");
    assert_eq!(
        work.transient_peak_bytes,
        bytes(rebuild_v2()),
        "{what}: bytes(V')"
    );
    let record = only_record(what);
    assert_eq!(record.row, LayerRow::L9, "{what}");
    assert_eq!(record.v, Some(rebuild_v(edges)), "{what}: V");
    assert_eq!(record.builds, [rebuild_v(edges), rebuild_v2()], "{what}: W");
    assert_eq!(record.target, Some(rebuild_v2()), "{what}: T_L");
    assert_eq!(record.quad, Some(quad_of(rebuild_v2())), "{what}: quad");
    let red = [8.0, 4.0, 40.0, 28.0];
    check_model(&image, what, |x, y| match rect_leaf(lr::RED, red, x, y) {
        Some(leaf) if contains(rebuild_v2(), x, y) => {
            (lr::WHITE, vec![Node::target(0.5, 1.0, vec![leaf])])
        }
        _ => (lr::WHITE, Vec::new()),
    });
}

/// `layer_rebuild_once_on_overflow` (3.6 (iv), PL-52, PL-58): ngân sách mặc định. Thu cạnh phải (`g' = g`), và thu
/// cạnh trái và trên (`g = (16, 12)`, `g' = (8, 4) ≠ g`: lần hai ghi instance với gốc mới).
#[test]
fn layer_rebuild_once_on_overflow() {
    let _watchdog = crate::gpu::test_watchdog();
    for (edges, what) in [
        (Edges::Right, "thu cạnh phải"),
        (Edges::LeftTop, "thu cạnh trái và trên"),
    ] {
        let _hooks = Hooks::new();
        let Some(mut rig) = rebuild_rig(edges) else {
            return;
        };
        assert_rebuilt(&mut rig, edges, what);
    }
}

/// `layer_rebuild_budget_fits_one_target` (PL-23): ngân sách đủ đúng một target cỡ `V'` (cộng chỗ instance), không
/// đủ `bytes(V) + bytes(V')`: lớp có target, `over_budget` không đổi.
#[test]
fn layer_rebuild_budget_fits_one_target() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = rebuild_rig(Edges::Right) else {
        return;
    };
    let budget = rig.base_bytes(REBUILD_SIZE) + bytes(rebuild_v2()) + 1024;
    assert!(1024 < bytes(rebuild_v(Edges::Right)), "không đủ V + V'");
    rig.r.set_budget(ResourceBudget::new(budget, u64::MAX));
    let over = rig.r.resource_stats().diagnostics.over_budget;
    assert_rebuilt(&mut rig, Edges::Right, "ngân sách một target");
    assert_eq!(
        rig.r.resource_stats().diagnostics.over_budget,
        over,
        "over_budget"
    );
}

/// `layer_rebuild_budget_fits_v_only` (D-L L10): ngân sách đủ `bytes(V)`, không đủ `bytes(V')`: lùi sau dựng lại
/// (`layer_denials` ở (iv), `Demand`), không target, ảnh bằng rect vẽ thẳng với alpha 0,5 từng byte.
#[test]
fn layer_rebuild_budget_fits_v_only() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = rebuild_rig(Edges::Right) else {
        return;
    };
    let v = rebuild_v(Edges::Right);
    let budget = rig.base_bytes(REBUILD_SIZE) + bytes(v) + 512;
    assert!(bytes(v) + 512 < bytes(rebuild_v2()), "không đủ V'");
    rig.r.set_budget(ResourceBudget::new(budget, u64::MAX));
    let size = (REBUILD_SIZE.0 as f32, REBUILD_SIZE.1 as f32);
    let (image, work) = rig.draw(&rebuild_scene(), size, 1.0, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!((c.rebuilds, c.layers, c.fallbacks), (1, 0, 1), "bộ đếm");
    assert_eq!(
        c.denied(LayerCheck::Rebuilt, LayerDenial::Demand),
        1,
        "layer_denials (iv)"
    );
    assert_eq!(work.effects_skipped, 1, "effects_skipped");
    assert_eq!(work.targets_created, 0, "targets_created");
    assert_eq!(only_record("L10").row, LayerRow::L10);
    layer_hooks::reset();
    rig.r.set_budget(ResourceBudget::default());
    let direct = list_of(&[solid(
        rect(8.0, 4.0, 40.0, 28.0),
        faded(color(lr::RED), 0.5),
    )]);
    let (want, _) = rig.draw(&direct, size, 1.0, Color::WHITE);
    same(&image, &want, "lùi sau dựng lại");
}

// ---------------------------------------------------------------- lùi (3.10)

/// Texture đổi nội dung dưới ảnh nằm trong lớp (WP-IMG 4.4): damage đúng bằng hộp của chính ảnh, như khi ảnh nằm thẳng ở lớp
/// chính. Mọi đường: làm phẳng, target gốc khác 0, dựng lại, lùi trước và sau dựng; cả khi lớp ở trong nhánh dùng lại.
#[test]
fn layer_image_texture_damage_is_the_image_box() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let texels = |c: [u8; 4]| DecodedImage::from_rgba8(1, 1, c.to_vec()).expect("ảnh thử");
    let size = (96.0, 64.0);
    for (row, opacity, shrink, deny) in [
        (LayerRow::L4, 1.0, false, None),
        (LayerRow::L7, 0.5, false, None),
        (LayerRow::L9, 0.5, true, None),
        (LayerRow::L5, 0.5, false, Some(LayerCheck::Pre)),
        (LayerRow::L8, 0.5, false, Some(LayerCheck::Final)),
    ] {
        for in_segment in [false, true] {
            let what = format!("{row:?} segment={in_segment}");
            let texture = rig.r.create_texture(&texels([200, 30, 10, 255]));
            let texture = texture.expect("texture");
            let mut content = list_of(&[solid(rect(50.0, 20.0, 80.0, 50.0), Color::BLACK)]);
            content.push_image(ImagePrimitive::new(texture, rect(16.0, 8.0, 40.0, 30.0)));
            let mut list = DisplayList::new();
            list.push_layer(layer(content, opacity));
            if in_segment {
                let mut outer = DisplayList::new();
                outer.push_segment(SegmentPrimitive::new(SegmentKey(3), list));
                list = outer;
            }
            layer_hooks::set_shrink(shrink.then_some(Shrink {
                px: 4,
                edges: Edges::LeftTop,
                select: Select::All,
            }));
            // `TooLarge`, không phải ngân sách: lùi vì ngân sách làm khung sau thành toàn khung (WP-LAYER 3.14).
            layer_hooks::set_deny(deny.map(|check| Deny {
                check,
                cause: LayerDenial::TooLarge,
                select: Select::All,
            }));
            rig.draw(&list, size, 1.0, Color::WHITE);
            let (before, _) = rig.draw(&list, size, 1.0, Color::WHITE);
            assert_eq!(only_record(&what).row, row, "{what}");
            assert_eq!(rig.r.last_damage().px, 0, "{what}: khung không đổi");

            let update = rig
                .r
                .update_texture(texture, (0, 0), &texels([10, 30, 200, 255]));
            update.expect("cập nhật texture");
            let (after, work) = rig.draw(&list, size, 1.0, Color::WHITE);
            assert!(after != before, "{what}: ảnh phải đổi");
            let damage = rig.r.last_damage();
            assert_eq!(
                (damage.full, &damage.raw[..], work.resource_damage_rects),
                (None, &[pixel_box(16, 8, 40, 30)][..], 1),
                "{what}"
            );
            rig.r.destroy_texture(texture).expect("huỷ texture");
        }
    }
}

/// Clip bo góc (WP-CLIP) TRONG nội dung lớp, scale 1,25, ở cả ba đường: làm phẳng và lùi bằng vẽ thẳng từng byte; trong
/// target gốc khác 0 theo oracle `T_d ± 1`, tức bản ghi clip phải dời theo gốc của target như mọi lá.
#[test]
fn layer_rounded_clip_in_content_matches_direct() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let content = |k: f32| {
        let mut inner = DisplayList::new();
        inner.push_rect(solid(
            rect(10.0, 8.0, 90.0, 60.0),
            faded(color([200, 40, 90]), k),
        ));
        let mut list = DisplayList::new();
        list.push_rect(solid(
            rect(16.0, 12.0, 24.0, 20.0),
            faded(color([20, 90, 200]), k),
        ));
        list.push_clip(rounded(rect(28.3, 21.6, 66.0, 50.4), 9.0, inner));
        list
    };
    let layered = |content: DisplayList, o: f32| {
        let mut list = DisplayList::new();
        list.push_layer(layer(content, o));
        list
    };
    let size = (96.0, 64.0);

    let (direct, _) = rig.draw(&content(1.0), size, 1.25, Color::WHITE);
    let (flat, _) = rig.draw(&layered(content(1.0), 1.0), size, 1.25, Color::WHITE);
    assert_eq!(only_record("phẳng").row, LayerRow::L4);
    same(&flat, &direct, "làm phẳng");

    let (td, _) = rig.draw(&content(1.0), size, 1.25, TRANSPARENT);
    let (image, _) = rig.draw(&layered(content(1.0), 0.5), size, 1.25, Color::WHITE);
    let record = only_record("clip trong target");
    assert_eq!(record.row, LayerRow::L7);
    let t = record.target.expect("T_L");
    assert!(t.x0 > 0 && t.y0 > 0, "gốc khác 0: {t:?}");
    check_text(
        &image,
        &td,
        t,
        "clip trong target",
        |_, _| true,
        |_, _| Vec::new(),
    );

    let (want, _) = rig.draw(&content(0.5), size, 1.25, Color::WHITE);
    layer_hooks::set_deny(Some(Deny {
        check: LayerCheck::Final,
        cause: LayerDenial::Demand,
        select: Select::All,
    }));
    let (got, _) = rig.draw(&layered(content(1.0), 0.5), size, 1.25, Color::WHITE);
    assert_eq!(rig.r.gpu.layer_counts.fallbacks, 1);
    same(&got, &want, "lùi sau dựng");
}

/// Lớp đặt DƯỚI một clip bo góc: làm phẳng và lùi bằng vẽ thẳng từng byte; lớp có target được cắt đúng một lần, ở lượt
/// ghép, nên bằng hình có alpha 0,5 vẽ thẳng trong clip đó, sai tối đa 1 mã.
#[test]
fn layer_under_a_rounded_clip_is_masked_once() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let content = |k: f32| {
        let mut list = DisplayList::new();
        list.push_rect(solid(
            rect(8.0, 8.0, 88.0, 56.0),
            faded(color([200, 40, 90]), k),
        ));
        list
    };
    let scene = |content: DisplayList, o: Option<f32>| {
        let mut inner = DisplayList::new();
        match o {
            Some(o) => inner.push_layer(layer(content, o)),
            None => inner = content,
        }
        let mut list = DisplayList::new();
        list.push_clip(rounded(rect(20.3, 13.6, 76.0, 50.4), 11.0, inner));
        list
    };
    let size = (96.0, 64.0);

    let (direct, _) = rig.draw(&scene(content(1.0), None), size, 1.25, Color::WHITE);
    let (flat, _) = rig.draw(&scene(content(1.0), Some(1.0)), size, 1.25, Color::WHITE);
    assert_eq!(only_record("phẳng").row, LayerRow::L4);
    same(&flat, &direct, "làm phẳng");

    let (want, _) = rig.draw(&scene(content(0.5), None), size, 1.25, Color::WHITE);
    let (image, _) = rig.draw(&scene(content(1.0), Some(0.5)), size, 1.25, Color::WHITE);
    assert_eq!(only_record("target").row, LayerRow::L7);
    let pairs = image.rgba.iter().zip(&want.rgba);
    let far = pairs.filter(|(a, b)| a.abs_diff(**b) > 1).count();
    assert_eq!(far, 0, "byte lệch quá 1 mã so với một lần cắt");

    layer_hooks::set_deny(Some(Deny {
        check: LayerCheck::Pre,
        cause: LayerDenial::Demand,
        select: Select::All,
    }));
    let (got, _) = rig.draw(&scene(content(1.0), Some(0.5)), size, 1.25, Color::WHITE);
    assert_eq!(rig.r.gpu.layer_counts.fallbacks, 1);
    same(&got, &want, "lùi trước dựng");
}

/// Ảnh (WP-IMG) trong nội dung lớp, hai cách lấy mẫu, có clip, scale 1,25, ở cả ba đường: làm phẳng (L4) bằng vẽ thẳng
/// từng byte; trong target gốc khác 0 (L7) theo oracle `T_d ± 1`; lùi (L5) bằng ảnh có opacity tự nhân 0,5 từng byte.
/// Ảnh không vẽ được trong nội dung bị dựng hai lần (lùi sau dựng) chỉ đếm `images_skipped` một lần.
#[test]
fn layer_images_match_direct() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let texels: Vec<u8> = (0..9 * 7u32)
        .flat_map(|i| {
            let alpha = [255, 40, 128, 200][(i % 4) as usize];
            [(i * 37) as u8, (i * 91) as u8, (i * 13) as u8, alpha]
        })
        .collect();
    let decoded = DecodedImage::from_rgba8(9, 7, texels).expect("ảnh thử");
    let texture = rig.r.create_texture(&decoded).expect("texture");
    let images = |k: f32| {
        let image = |r| ImagePrimitive::new(texture, r).with_opacity(k);
        let mut list = DisplayList::new();
        list.push_image(image(rect(12.3, 9.6, 34.0, 30.0)));
        let mut inner = DisplayList::new();
        inner.push_image(image(rect(40.0, 12.0, 80.0, 50.0)).with_sampling(ImageSampling::Nearest));
        list.push_clip(clipped(rect(44.5, 15.0, 70.0, 45.0), inner));
        list
    };
    let layered = |content: DisplayList, o: f32| {
        let mut list = DisplayList::new();
        list.push_layer(layer(content, o));
        list
    };
    let size = (96.0, 64.0);

    let (direct, _) = rig.draw(&images(1.0), size, 1.25, Color::WHITE);
    let (flat, _) = rig.draw(&layered(images(1.0), 1.0), size, 1.25, Color::WHITE);
    assert_eq!(only_record("phẳng").row, LayerRow::L4);
    same(&flat, &direct, "làm phẳng");

    let (td, _) = rig.draw(&images(1.0), size, 1.25, TRANSPARENT);
    let (image, _) = rig.draw(&layered(images(1.0), 0.5), size, 1.25, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!((c.layers, c.rebuilds), (1, 0), "bộ đếm");
    let record = only_record("ảnh trong target");
    assert_eq!(record.row, LayerRow::L7);
    let t = record.target.expect("T_L");
    assert!(t.x0 > 0 && t.y0 > 0, "gốc khác 0: {t:?}");
    check_text(
        &image,
        &td,
        t,
        "ảnh trong target",
        |_, _| true,
        |_, _| Vec::new(),
    );

    let (want, _) = rig.draw(&images(0.5), size, 1.25, Color::WHITE);
    for check in [LayerCheck::Pre, LayerCheck::Final] {
        layer_hooks::set_deny(Some(Deny {
            check,
            cause: LayerDenial::Demand,
            select: Select::All,
        }));
        let (got, _) = rig.draw(&layered(images(1.0), 0.5), size, 1.25, Color::WHITE);
        assert_eq!(rig.r.gpu.layer_counts.fallbacks, 1, "{check:?}");
        same(&got, &want, &format!("lùi {check:?}"));
    }

    rig.r.destroy_texture(texture).expect("huỷ texture");
    let skipped = |rig: &Rig| rig.r.resource_stats().diagnostics.images_skipped;
    let before = skipped(&rig);
    let mut content = images(1.0);
    content.push_rect(solid(rect(14.0, 10.0, 30.0, 28.0), Color::BLACK));
    rig.draw(&layered(content, 0.5), size, 1.25, Color::WHITE);
    assert_eq!(rig.r.gpu.layer_counts.fallbacks, 1, "lùi sau dựng");
    assert_eq!(skipped(&rig) - before, 2, "mỗi ảnh chết đếm một lần");
}

/// `fallback_b4_budget_denied_matches_scaled_direct` (D-L L5, PL-18): lớp `o = 0,5` chứa một lá mỗi loại (rect có
/// viền, rect có bóng, rect gradient, path, chữ), móc từ chối lần kiểm trước (`Demand`). Ảnh bằng cùng nội dung vẽ
/// thẳng với alpha mọi màu tự nhân 0,5 từng byte; `layer_denials` (i) = 1, không target, `effects_skipped` = 1,
/// `over_budget` không đổi.
#[test]
fn fallback_b4_budget_denied_matches_scaled_direct() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (96.0, 64.0);
    let reference = leaves(0.5, true);
    rig.draw(&reference, size, 1.0, Color::WHITE);
    let mut list = DisplayList::new();
    list.push_layer(layer(leaves(1.0, true), 0.5));
    layer_hooks::set_deny(Some(Deny {
        check: LayerCheck::Pre,
        cause: LayerDenial::Demand,
        select: Select::All,
    }));
    let over = rig.r.resource_stats().diagnostics.over_budget;
    let (image, work) = rig.draw(&list, size, 1.0, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!((c.layers, c.fallbacks), (0, 1), "bộ đếm");
    assert_eq!(
        c.denied(LayerCheck::Pre, LayerDenial::Demand),
        1,
        "layer_denials (i)"
    );
    assert_eq!(only_record("L5").row, LayerRow::L5);
    assert_eq!(work.effects_skipped, 1, "effects_skipped");
    assert_eq!(
        rig.r.resource_stats().diagnostics.over_budget,
        over,
        "over_budget"
    );
    layer_hooks::reset();
    let (want, want_work) = rig.draw(&reference, size, 1.0, Color::WHITE);
    assert_eq!(want_work.effects_skipped, 0, "tham chiếu không lùi gì");
    assert_eq!(
        work.targets_created, want_work.targets_created,
        "targets_created"
    );
    same(&image, &want, "lùi trước dựng");
}

/// `fallback_after_build_denied` (D-L L8): cùng cảnh, móc từ chối lần kiểm cuối (iii). Ảnh bằng tham chiếu từng byte,
/// `layer_denials` (iii) = 1, không dựng lại, `primitives` bằng khung không ép (lá phát lại không đếm lại).
#[test]
fn fallback_after_build_denied() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (96.0, 64.0);
    let reference = leaves(0.5, true);
    let (want, _) = rig.draw(&reference, size, 1.0, Color::WHITE);
    let mut list = DisplayList::new();
    list.push_layer(layer(leaves(1.0, true), 0.5));
    let (_, free) = rig.draw(&list, size, 1.0, Color::WHITE);
    assert_eq!(rig.r.gpu.layer_counts.layers, 1, "khung không ép có target");
    layer_hooks::set_deny(Some(Deny {
        check: LayerCheck::Final,
        cause: LayerDenial::Demand,
        select: Select::All,
    }));
    let (image, work) = rig.draw(&list, size, 1.0, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!((c.layers, c.fallbacks, c.rebuilds), (0, 1, 0), "bộ đếm");
    assert_eq!(
        c.denied(LayerCheck::Final, LayerDenial::Demand),
        1,
        "layer_denials (iii)"
    );
    assert_eq!(only_record("L8").row, LayerRow::L8);
    assert_eq!(work.effects_skipped, 1, "effects_skipped");
    assert_eq!(work.primitives, free.primitives, "primitives không đếm lại");
    same(&image, &want, "lùi sau dựng");
}

/// `fallback_b4_real_budget_denied` (PL-37): nhánh `Demand` thật. Bộ vẽ mới, nội dung không viewport, không path; khung
/// khởi động vẽ nội dung thẳng (atlas có glyph, pool không ô nào). Ngân sách GPU = phần đang giữ + đích + `bytes(V)` −
/// 1: lần kiểm trước kết luận thiếu (`layer_denials` (i)), thang thả không có gì, ảnh bằng tham chiếu tự nhân 0,5.
#[test]
fn fallback_b4_real_budget_denied() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (96.0, 64.0);
    let px = (96, 64);
    rig.draw(&leaves(1.0, false), size, 1.0, Color::WHITE);
    let mut list = DisplayList::new();
    list.push_layer(layer(leaves(1.0, false), 0.5));
    // `V` của lớp: một khung thăm dò với móc từ chối (không cấp target, pool vẫn rỗng).
    layer_hooks::set_deny(Some(Deny {
        check: LayerCheck::Pre,
        cause: LayerDenial::Demand,
        select: Select::All,
    }));
    rig.draw(&list, size, 1.0, Color::WHITE);
    let v = only_record("thăm dò").v.expect("V");
    layer_hooks::reset();
    assert_eq!(
        rig.r.gpu.pool_bytes(),
        (0, 0, 0),
        "pool rỗng trước khung đo"
    );
    let budget = rig.base_bytes(px) + bytes(v) - 1;
    rig.r.set_budget(ResourceBudget::new(budget, u64::MAX));
    let (image, work) = rig.draw(&list, size, 1.0, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!((c.layers, c.fallbacks), (0, 1), "bộ đếm");
    assert_eq!(
        c.denied(LayerCheck::Pre, LayerDenial::Demand),
        1,
        "layer_denials (i)"
    );
    assert_eq!(
        c.denied(LayerCheck::Final, LayerDenial::Demand),
        0,
        "không ở (iii)"
    );
    assert_eq!(work.targets_created, 0, "targets_created");
    assert_eq!(rig.r.gpu.pool_bytes(), (0, 0, 0), "thang thả không có gì");
    rig.r.set_budget(ResourceBudget::default());
    let (want, _) = rig.draw(&leaves(0.5, false), size, 1.0, Color::WHITE);
    same(&image, &want, "lùi vì ngân sách thật");
}

// ---------------------------------------------------------------- hạch toán khi phát lại (3.6 (iv), (v); 3.10)

/// Trần stop mới tải của khung (`MAX_FRAME_PAINT_STOPS`, `gpu/paint.rs`).
const STOP_CAP: u64 = 65_536;

/// Gradient `stops` stop từ `x0` tới `x1` dp, bảng stop MỚI (không dedupe với gradient nào khác).
fn fresh_gradient(x0: f32, x1: f32, stops: usize) -> LinearGradient {
    let stops = (0..stops)
        .map(|s| {
            let f = s as f32 / (stops - 1) as f32;
            GradientStop::new(f, Color::rgb(1.0 - f, 0.25, f))
        })
        .collect();
    LinearGradient::new(
        Point::new(x0, 0.0),
        Point::new(x1, 0.0),
        stops,
        Spread::Clamp,
    )
    .expect("gradient hợp lệ")
}

/// Hình 1 × 1 dp tại (44, 0) dp tô gradient, tổng đúng `total` stop (mỗi gradient 2–32 stop, bảng riêng): vẽ thẳng
/// để đẩy số stop của khung tới sát trần.
fn stop_filler(total: u64) -> Vec<RectPrimitive> {
    let mut sizes = vec![32_usize; (total / 32) as usize];
    match total % 32 {
        0 => {}
        1 => {
            sizes.pop();
            sizes.extend([31, 2]);
        }
        r => sizes.push(r as usize),
    }
    assert_eq!(sizes.iter().sum::<usize>() as u64, total, "tổng stop");
    sizes
        .into_iter()
        .map(|n| {
            solid(rect(44.0, 0.0, 45.0, 1.0), color(lr::GREEN))
                .with_paint(fresh_gradient(44.0, 45.0, n))
        })
        .collect()
}

/// `filler` stop vẽ thẳng, rồi `content` trong lớp `o` (hoặc đặt thẳng khi `None`).
fn cap_scene(filler: u64, content: &Arc<DisplayList>, opacity: Option<f32>) -> DisplayList {
    let mut list = list_of(&stop_filler(filler));
    match opacity {
        Some(o) => list.push_layer(layer(content.clone(), o)),
        None => {
            for p in content.iter() {
                list.push(p.clone());
            }
        }
    }
    list
}

/// Các dòng D-L có phát lại (L9 dựng lại, L8/L10 lùi sau dựng) và dòng một lần dựng tương ứng (L7, L5), với móc ép.
const REPLAY_MODES: [(LayerRow, bool, Option<LayerCheck>); 5] = [
    (LayerRow::L7, false, None),
    (LayerRow::L9, true, None),
    (LayerRow::L5, false, Some(LayerCheck::Pre)),
    (LayerRow::L8, false, Some(LayerCheck::Final)),
    (LayerRow::L10, true, Some(LayerCheck::Rebuilt)),
];

/// Đặt móc của một dòng trong [`REPLAY_MODES`] cho lớp có nội dung `content`: thu 8 px cạnh phải (ép dựng lại), từ
/// chối lần kiểm `deny` (`Demand`).
fn set_replay_hooks(content: &Arc<DisplayList>, shrink: bool, deny: Option<LayerCheck>) {
    let select = Select::content(content);
    layer_hooks::reset();
    layer_hooks::set_shrink(shrink.then_some(Shrink {
        px: 8,
        edges: Edges::Right,
        select,
    }));
    layer_hooks::set_deny(deny.map(|check| Deny {
        check,
        cause: LayerDenial::Demand,
        select,
    }));
}

/// Phát lại sát trần stop (Codex layerb4-r1 mục 1): trước lớp là `65.536 − 32` stop (vừa đúng trần với gradient 32 stop
/// của lớp) hoặc `65.536 − 31` (vượt đúng một stop). Lần phát lại chỉ tính stop của nội dung được giữ: mỗi dòng có phát
/// lại (L9, L8, L10) cho đúng số lần lùi `FrameStopCap` và `effects_skipped` của đường không lớp (I-L1, phần bộ đếm) và
/// của dòng một lần dựng tương ứng (L7, L5), ảnh bằng ảnh của dòng đó từng byte. Ngay dưới trần gradient của lớp vẽ
/// thật (0 lần lùi); vượt một stop thì lùi đúng một lần như luật của khung không lớp.
#[test]
fn layer_replay_stop_cap_matches_single_build() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (48.0, 32.0);
    let mut content = DisplayList::new();
    content.push_rect(
        solid(rect(8.0, 4.0, 40.0, 28.0), color(lr::RED)).with_paint(fresh_gradient(8.0, 40.0, 32)),
    );
    let content = Arc::new(content);
    let stop_caps = |rig: &Rig| rig.r.gpu.paint_fallbacks(PaintFallback::FrameStopCap);
    for (filler, capped) in [(STOP_CAP - 32, 0_u64), (STOP_CAP - 31, 1)] {
        layer_hooks::reset();
        let before = stop_caps(&rig);
        let (_, direct) = rig.draw(&cap_scene(filler, &content, None), size, 1.0, Color::WHITE);
        assert_eq!(
            stop_caps(&rig) - before,
            capped,
            "{filler} stop: không lớp, FrameStopCap"
        );
        assert_eq!(direct.effects_skipped, capped, "{filler} stop: không lớp");
        let mut images = Vec::new();
        for (row, shrink, deny) in REPLAY_MODES {
            let what = format!("{row:?}, {filler} stop trước lớp");
            set_replay_hooks(&content, shrink, deny);
            let before = stop_caps(&rig);
            let (image, work) = rig.draw(
                &cap_scene(filler, &content, Some(0.5)),
                size,
                1.0,
                Color::WHITE,
            );
            assert_eq!(only_record(&what).row, row, "{what}");
            assert_eq!(stop_caps(&rig) - before, capped, "{what}: FrameStopCap");
            assert_eq!(
                work.effects_skipped,
                capped + u64::from(deny.is_some()),
                "{what}: effects_skipped"
            );
            assert_eq!(work.primitives, direct.primitives + 1, "{what}: primitives");
            images.push(image);
        }
        same(&images[1], &images[0], &format!("L9 = L7, {filler} stop"));
        same(&images[3], &images[2], &format!("L8 = L5, {filler} stop"));
        same(&images[4], &images[2], &format!("L10 = L5, {filler} stop"));
    }
}

/// L6 hoàn trả stop (Codex layerb4-r1 mục 3): lớp `o = 0,5` trong `Clip` [32, 0]–[64, 32] dp chứa rect gradient 32 stop
/// [0, 0]–[8, 8] dp (ngoài clip: dựng nhưng không mực) và chữ tại (0, 8) dp, móc dời `E_t` +40 px nên `V ≠ ∅`, mực
/// thật rỗng ⇒ L6. Sau lớp là đúng `65.536` stop vẽ thẳng: nội dung bị bỏ không tải stop nào nên không gradient nào lùi,
/// ảnh bằng ảnh không lớp từng byte (như cull ở giai đoạn A).
#[test]
fn layer_cull_after_build_refunds_stops() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (96.0, 32.0);
    let clip = rect(32.0, 0.0, 64.0, 32.0);
    let scene = |with_layer: bool| {
        let mut list = if with_layer {
            let outside = solid(rect(0.0, 0.0, 8.0, 8.0), color(lr::RED))
                .with_paint(fresh_gradient(0.0, 8.0, 32));
            in_clip(clip, text_content((0.0, 8.0), Some(outside)), Some(0.5))
        } else {
            DisplayList::new()
        };
        for s in stop_filler(STOP_CAP) {
            list.push_rect(s);
        }
        list
    };
    let stop_caps = |rig: &Rig| rig.r.gpu.paint_fallbacks(PaintFallback::FrameStopCap);
    let before = stop_caps(&rig);
    let (want, _) = rig.draw(&scene(false), size, 1.0, Color::WHITE);
    assert_eq!(stop_caps(&rig) - before, 0, "không lớp: đúng trần");
    layer_hooks::set_text_shift(Some((40, 0)));
    let before = stop_caps(&rig);
    let (image, work) = rig.draw(&scene(true), size, 1.0, Color::WHITE);
    let record = only_record("L6");
    assert_eq!(record.row, LayerRow::L6);
    assert!(record.v.is_some(), "V ≠ ∅");
    assert_eq!(stop_caps(&rig) - before, 0, "L6: FrameStopCap");
    assert_eq!(work.effects_skipped, 0, "L6: effects_skipped");
    same(&image, &want, "L6 hoàn trả stop");
}

/// Chẩn đoán theo nội dung CUỐI CÙNG, phần lần dựng bị bỏ (Codex layerb4-r1 mục 2): lớp `o = 0,5` chứa 4 rect, ngân sách
/// CPU = ảnh trả về + đúng 4 quad. Lần dựng vào target lớp còn giữ chỗ quad ghép (64 B) nên bỏ rect cuối (L7 thật: lỗi
/// `Budget`); phát lại vào cha (L8, L10) thì vừa cả 4. Phần bỏ của lần dựng bị loại không được rò vào: khung `Ok`,
/// `rects_dropped`/`over_budget` không đổi, ảnh bằng L5 (lùi trước dựng, không dựng) từng byte.
#[test]
fn layer_replay_drops_of_discarded_build_not_counted() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (48.0, 32.0);
    let content = Arc::new(list_of(&[
        solid(rect(4.0, 4.0, 12.0, 12.0), color(lr::RED)),
        solid(rect(16.0, 4.0, 24.0, 12.0), color(lr::GREEN)),
        solid(rect(28.0, 4.0, 36.0, 12.0), color(lr::BLUE)),
        solid(rect(4.0, 16.0, 12.0, 24.0), color(lr::RED)),
    ]));
    let mut list = DisplayList::new();
    list.push_layer(layer(content.clone(), 0.5));
    rig.r
        .set_budget(ResourceBudget::new(u64::MAX, 48 * 32 * 4 + 4 * 64));
    let diag = |rig: &Rig| {
        let d = rig.r.resource_stats().diagnostics;
        (d.rects_dropped, d.over_budget)
    };
    let mut images = Vec::new();
    for (row, shrink, deny) in REPLAY_MODES {
        let what = format!("{row:?}");
        set_replay_hooks(&content, shrink, deny);
        let before = diag(&rig);
        let (result, _) = rig.try_draw(&list, size, 1.0, Color::WHITE);
        assert_eq!(only_record(&what).row, row, "{what}");
        let after = diag(&rig);
        let dropped = (after.0 - before.0, after.1 - before.1);
        match row {
            // Dòng giữ nội dung đã dựng: rect cuối bị bỏ thật, khung báo lỗi ngân sách.
            LayerRow::L7 | LayerRow::L9 => {
                assert_eq!(dropped, (1, 1), "{what}: bỏ rect cuối");
                assert!(
                    matches!(result, Err(Error::Budget(_))),
                    "{what}: {:?}",
                    result.as_ref().err()
                );
            }
            _ => {
                assert_eq!(dropped, (0, 0), "{what}: rects_dropped, over_budget");
                images.push(result.unwrap_or_else(|e| panic!("{what}: {e}")));
            }
        }
    }
    same(&images[1], &images[0], "L8 = L5");
    same(&images[2], &images[0], "L10 = L5");
}

/// Chẩn đoán theo nội dung CUỐI CÙNG, phần lần phát lại (Codex layerb4-r1 mục 2): trước lớp là rect gradient 2 stop
/// (56 B buffer paint), trần buffer paint của mỗi build 60 B; lớp `o = 0,5` chứa một path (bản ghi 32 B). Dựng vào target
/// lớp (buffer paint riêng) thì vừa (L7 vẽ path); phát lại vào cha (L8) thì không còn 32 B ⇒ bỏ path. Bộ đếm của lần
/// phát lại được giữ: `paths_dropped` và `effects_skipped` bằng L5, ảnh bằng L5 từng byte.
#[test]
fn layer_replay_keeps_its_own_drops() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (48.0, 32.0);
    let mut b = PathBuilder::new();
    b.move_to(Point::new(8.0, 4.0))
        .line_to(Point::new(40.0, 4.0))
        .line_to(Point::new(24.0, 28.0))
        .close();
    let mut content = DisplayList::new();
    content.push_path(PathPrimitive::fill(
        b.finish().expect("path hợp lệ"),
        FillRule::NonZero,
        color(lr::RED),
    ));
    let content = Arc::new(content);
    let mut list =
        list_of(&[solid(rect(0.0, 0.0, 4.0, 4.0), color(lr::GREEN))
            .with_paint(fresh_gradient(0.0, 4.0, 2))]);
    list.push_layer(layer(content.clone(), 0.5));
    rig.r.gpu.set_paint_byte_cap(Some(60));
    let paths_dropped = |rig: &Rig| rig.r.resource_stats().diagnostics.paths_dropped;
    let mut images = Vec::new();
    for (row, deny, dropped) in [
        (LayerRow::L7, None, 0),
        (LayerRow::L5, Some(LayerCheck::Pre), 1),
        (LayerRow::L8, Some(LayerCheck::Final), 1),
    ] {
        let what = format!("{row:?}");
        set_replay_hooks(&content, false, deny);
        let before = paths_dropped(&rig);
        let (image, work) = rig.draw(&list, size, 1.0, Color::WHITE);
        assert_eq!(only_record(&what).row, row, "{what}");
        assert_eq!(
            paths_dropped(&rig) - before,
            dropped,
            "{what}: paths_dropped"
        );
        assert_eq!(
            work.effects_skipped,
            u64::from(deny.is_some()),
            "{what}: effects_skipped"
        );
        images.push(image);
    }
    rig.r.gpu.set_paint_byte_cap(None);
    same(&images[2], &images[1], "L8 = L5");
}

/// Ba path tam giác, khoá cache riêng, trong [4, 4]–[44, 28] dp. Path đầu (rộng cả vùng) là path trượt đầu tiên của
/// khung nên luôn được tessellate (miễn ngân sách) và chạm mép phải: thu 8 px cạnh phải của biên thì mực tràn (L9).
/// `Arc` dùng chung: đường không lớp và đường có lớp có cùng khoá, nên dấu tập khoá so được giữa hai bộ vẽ.
fn three_paths() -> Arc<DisplayList> {
    let mut list = DisplayList::new();
    for (x0, x1, y1) in [(4.0, 44.0, 28.0), (8.0, 20.0, 20.0), (24.0, 36.0, 22.0)] {
        let mut b = PathBuilder::new();
        b.move_to(Point::new(x0, 4.0))
            .line_to(Point::new(x1, 4.0))
            .line_to(Point::new((x0 + x1) / 2.0, y1))
            .close();
        list.push_path(PathPrimitive::fill(
            b.finish().expect("path hợp lệ"),
            FillRule::NonZero,
            color(lr::RED),
        ));
    }
    Arc::new(list)
}

/// Bộ đếm path, dấu tập khoá path và van redraw sau một khung.
type PathFrame = (crate::gpu::PathCounters, u64, crate::gpu::RedrawValve);

/// Ba khung liền của `scene` cỡ 48 × 32 dp trên một bộ vẽ MỚI, công tessellation 1 đơn vị mỗi khung (path trượt đầu
/// tiên của khung được miễn, path trượt sau bị hoãn); `hooks(khung)` đặt móc lớp trước mỗi khung. Trả số của từng khung
/// và dòng D-L của các lớp trong khung đó.
fn path_frames(
    scene: &DisplayList,
    hooks: impl Fn(u64),
) -> Option<Vec<(PathFrame, Vec<LayerRow>)>> {
    let mut rig = Rig::new()?;
    rig.r.gpu.set_path_frame_budget(Some(1));
    let mut frames = Vec::new();
    for frame in 1..=3 {
        hooks(frame);
        rig.draw(scene, (48.0, 32.0), 1.0, Color::WHITE);
        let gpu = &rig.r.gpu;
        let rows = layer_hooks::records().iter().map(|r| r.row).collect();
        frames.push((
            (gpu.path_counters(), gpu.path_frame_keys(), gpu.path_valve()),
            rows,
        ));
    }
    Some(frames)
}

/// Hạch toán path khi phát lại (Codex layerb4-r2 mục 1): cùng ba path vẽ thẳng (không lớp) và trong lớp `o = 0,5` ở năm
/// dòng của [`REPLAY_MODES`], mỗi cách một bộ vẽ mới, ba khung với công tessellation giới hạn (khung 1 hoãn hai path,
/// khung 2 một, khung 3 không); móc ép dòng chỉ ở khung 1 (khung 2, 3 là L7). Mỗi khung, mọi bộ đếm path (`hits` …
/// `indices`, `screens`), dấu tập khoá path và trạng thái van redraw bằng đường không lớp: lần phát lại (L9, L8, L10) không
/// cộng lại khoá, đỉnh, chỉ số, lần hoãn hay lượt tra cache, nên khung 2, 3 không mở lại chuỗi redraw.
#[test]
fn layer_replay_path_accounting_matches_direct() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let content = three_paths();
    let mut direct = DisplayList::new();
    for p in content.iter() {
        direct.push(p.clone());
    }
    let Some(want) = path_frames(&direct, |_| layer_hooks::reset()) else {
        return;
    };
    let deferred: Vec<u64> = want.iter().map(|((c, _, _), _)| c.deferred).collect();
    assert_eq!(
        deferred,
        [2, 1, 0],
        "tiền đề: path hoãn mỗi khung, không lớp"
    );
    let mut list = DisplayList::new();
    list.push_layer(layer(content.clone(), 0.5));
    for (row, shrink, deny) in REPLAY_MODES {
        let hooks = |frame: u64| {
            if frame == 1 {
                set_replay_hooks(&content, shrink, deny);
            } else {
                layer_hooks::reset();
            }
        };
        let Some(got) = path_frames(&list, hooks) else {
            return;
        };
        for (i, ((got, rows), (want, _))) in got.iter().zip(&want).enumerate() {
            let what = format!("{row:?} ở khung 1, khung {}", i + 1);
            let expected = if i == 0 { row } else { LayerRow::L7 };
            assert_eq!(rows, &[expected], "{what}: dòng D-L");
            assert_eq!(got.0, want.0, "{what}: bộ đếm path");
            assert_eq!(got.1, want.1, "{what}: dấu tập khoá path");
            assert_eq!(got.2, want.2, "{what}: van redraw");
        }
    }
}

/// Lượt tra cache chữ khi phát lại (Codex layerb4-r2 mục 2; 3.6 (iv): đếm cache layout của lần dựng đầu không cộng lần
/// nữa): lớp `o = 0,5` chứa rect và chữ "Ag一" (glyph cuối không có trong font thử, nên `glyphs_missing` tăng). Ở mỗi
/// dòng của [`REPLAY_MODES`], phần tăng của `layout_cache_hits`, `shapes` và `glyphs_missing` của `TextSystem` trong khung
/// bằng của dòng một lần dựng L7. Hai ca: `TextSystem` mới (lần dựng đầu dàn chữ thật, lần phát lại trúng cache) và cache
/// đã ấm (một khung L7 trước).
#[test]
fn layer_replay_text_lookups_not_counted_again() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (48.0, 32.0);
    let mut content = list_of(&[solid(rect(8.0, 4.0, 40.0, 28.0), color(lr::GREEN))]);
    content.push_text(TextPrimitive::new(
        Point::new(10.0, 8.0),
        "Ag\u{4E00}",
        color(lr::RED),
        TextStyle::new(12.0),
    ));
    let content = Arc::new(content);
    let mut list = DisplayList::new();
    list.push_layer(layer(content.clone(), 0.5));
    for warm in [false, true] {
        let cache = if warm { "cache ấm" } else { "cache lạnh" };
        let mut seen = Vec::new();
        for (row, shrink, deny) in REPLAY_MODES {
            let what = format!("{row:?}, {cache}");
            rig.text = TextSystem::with_font_data(FONT.to_vec()).expect("font thử");
            if warm {
                layer_hooks::reset();
                rig.draw(&list, size, 1.0, Color::WHITE);
            }
            set_replay_hooks(&content, shrink, deny);
            let before = (
                rig.text.layout_cache_hits(),
                rig.text.stats().shapes,
                rig.text.stats().glyphs_missing,
            );
            rig.draw(&list, size, 1.0, Color::WHITE);
            assert_eq!(only_record(&what).row, row, "{what}");
            let stats = rig.text.stats();
            seen.push((
                rig.text.layout_cache_hits() - before.0,
                stats.shapes - before.1,
                stats.glyphs_missing - before.2,
            ));
        }
        assert!(seen[0].2 > 0, "tiền đề, {cache}: font thử thiếu glyph");
        for ((row, ..), got) in REPLAY_MODES.iter().zip(&seen) {
            assert_eq!(
                got, &seen[0],
                "{row:?}, {cache}: (layout_cache_hits, shapes, glyphs_missing) như L7"
            );
        }
    }
}

/// 52 chữ cái khác nhau, mỗi chữ một glyph khác rỗng trong font thử.
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// Nội dung lớp có đúng `glyphs` khoá cache glyph khác nhau: rect đỏ [8, 4]–[48, 28] dp (chạm mép phải của khung, nên
/// móc thu cạnh phải ép dựng lại) rồi các đoạn chữ đen tại (8, 6) dp, mỗi cỡ tối đa 52 chữ cái khác nhau (một khoá mỗi
/// chữ), mỗi đoạn ba chữ để mọi glyph nằm trong khung 48 × 32 (glyph ngoài khung không xin chỗ, ngân sách không còn vừa
/// khít). `tail`: thêm sau cùng đoạn "AB" cỡ 6 dp tại (8, 6) dp (hai glyph đã nạp ở đoạn đầu).
fn glyph_cache_content(glyphs: usize, tail: bool) -> Arc<DisplayList> {
    let mut list = list_of(&[solid(rect(8.0, 4.0, 48.0, 28.0), color(lr::RED))]);
    let mut left = glyphs;
    let mut size = 6.0;
    while left > 0 {
        let n = left.min(LETTERS.len());
        for start in (0..n).step_by(3) {
            list.push_text(TextPrimitive::new(
                Point::new(8.0, 6.0),
                &LETTERS[start..n.min(start + 3)],
                Color::BLACK,
                TextStyle::new(size),
            ));
        }
        left -= n;
        size += 0.0625;
    }
    if tail {
        list.push_text(TextPrimitive::new(
            Point::new(8.0, 6.0),
            "AB",
            Color::BLACK,
            TextStyle::new(6.0),
        ));
    }
    Arc::new(list)
}

/// Cache glyph chạm trần khi phát lại (Codex layerb4-r6 mục 1, r7 mục 1): lớp `o = 0,5` chứa rect và chữ có đúng 4.096
/// khoá glyph khác nhau (vừa đúng trần cache, không glyph nào bị bỏ), 4.097 (vượt đúng một), hoặc 4.096 rồi đoạn "AB"
/// đã nạp. Lần dựng đầu đi đường của `main`: cache tới trần, và đoạn chữ bắt đầu khi cache đã đủ 4.096 mục bị bỏ nguyên
/// khối dù glyph đã nạp. Lần phát lại (L9, L8, L10) tra lại glyph đã nạp mà không bị số mục thật chặn, và bỏ đúng các
/// đoạn lần dựng đầu đã bỏ: số glyph bỏ, số primitive chữ bỏ và số mục cache bằng của dòng một lần dựng tương ứng (L7,
/// L5). Ở đúng trần, không đoạn sau, khung `Ok` và ảnh bằng ảnh của dòng đó từng byte; ở hai ca kia khung là
/// `Error::Device`.
#[test]
fn layer_replay_glyph_cache_at_cap() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (48.0, 32.0);
    // (khoá, đoạn "AB" sau cùng, glyphs_dropped, texts_skipped)
    for (glyphs, tail, dropped, skipped) in [
        (4_096, false, 0_u64, 0_u64),
        (4_097, false, 1, 0),
        (4_096, true, 0, 1),
    ] {
        let content = glyph_cache_content(glyphs, tail);
        let mut list = DisplayList::new();
        list.push_layer(layer(content.clone(), 0.5));
        let mut images = Vec::new();
        let exact = dropped == 0 && skipped == 0;
        for (row, shrink, deny) in REPLAY_MODES {
            let what = format!("{row:?}, {glyphs} glyph, đoạn sau: {tail}");
            set_replay_hooks(&content, shrink, deny);
            let before = rig.r.resource_stats().diagnostics;
            let (result, _) = rig.try_draw(&list, size, 1.0, Color::WHITE);
            assert_eq!(only_record(&what).row, row, "{what}");
            let stats = rig.r.resource_stats();
            let d = stats.diagnostics;
            assert_eq!(
                (
                    d.glyphs_dropped - before.glyphs_dropped,
                    d.texts_skipped - before.texts_skipped
                ),
                (dropped, skipped),
                "{what}: glyphs_dropped, texts_skipped"
            );
            assert_eq!(stats.glyph_cache_entries, 4_096, "{what}: số mục cache");
            if exact {
                images.push(result.unwrap_or_else(|e| panic!("{what}: {e}")));
            } else {
                // Thiếu chỗ trong cache, không phải thiếu ngân sách (`offscreen_result`).
                assert!(
                    matches!(&result, Err(Error::Device(why)) if why.contains("glyph atlas")),
                    "{what}: {:?}",
                    result.map(|_| ())
                );
            }
        }
        if exact {
            same(&images[1], &images[0], "L9 = L7 ở đúng trần cache");
            same(&images[3], &images[2], "L8 = L5 ở đúng trần cache");
            same(&images[4], &images[2], "L10 = L5 ở đúng trần cache");
        }
    }
}

/// Lần phát lại không tải lại glyph (3.6 (iv); Codex layerb4-r7 mục 5): lớp `o = 0,5` chứa rect và chữ "Ag", mỗi dòng
/// của [`REPLAY_MODES`] một cỡ chữ riêng từ 12 dp trở xuống (glyph chưa nạp; chữ to hơn làm ước lượng chữ sau khi thu
/// 8 px vẫn phủ mép phải của rect, nên không dựng lại). Byte glyph tải lên atlas ở từng lần nội dung được phát
/// (`LayerLog::uploads`): lần đầu (dựng, hay lùi trước dựng ở L5) khác 0; dựng lại (L9, L10) và lùi sau dựng (L8, L10)
/// bằng 0: atlas và cache glyph giữ qua phát lại. Khung thứ hai cùng móc (cache ấm: mọi glyph đã có trước lúc chụp):
/// mọi lần phát đều 0 byte (lần phát lại giữ nguyên mục có trước lúc chụp).
#[test]
fn layer_replay_uploads_no_glyphs() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (48.0, 32.0);
    for (i, (row, shrink, deny)) in REPLAY_MODES.into_iter().enumerate() {
        let what = format!("{row:?}");
        let mut content = list_of(&[solid(rect(8.0, 4.0, 40.0, 28.0), color(lr::GREEN))]);
        content.push_text(TextPrimitive::new(
            Point::new(10.0, 8.0),
            "Ag",
            color(lr::RED),
            TextStyle::new(12.0 - 0.5 * i as f32),
        ));
        let content = Arc::new(content);
        let mut list = DisplayList::new();
        list.push_layer(layer(content.clone(), 0.5));
        set_replay_hooks(&content, shrink, deny);
        rig.draw(&list, size, 1.0, Color::WHITE);
        let record = only_record(&what);
        assert_eq!(record.row, row, "{what}");
        let passes = match row {
            LayerRow::L7 | LayerRow::L5 => 1,
            LayerRow::L9 | LayerRow::L8 => 2,
            _ => 3,
        };
        assert_eq!(record.uploads.len(), passes, "{what}: số lần phát nội dung");
        assert!(record.uploads[0] > 0, "{what}: lần đầu nạp glyph");
        assert_eq!(
            record.uploads[1..].to_vec(),
            vec![0; passes - 1],
            "{what}: byte glyph tải ở lần phát lại"
        );
        rig.draw(&list, size, 1.0, Color::WHITE);
        let record = only_record(&what);
        assert_eq!(record.row, row, "{what}, cache ấm");
        assert_eq!(
            record.uploads,
            vec![0; passes],
            "{what}, cache ấm: byte glyph tải"
        );
    }
}

/// Glyph lặp khi phát lại không tải lại (layerb4-fix8, M43): lớp `o = 0,5` chứa rect, chữ "A" tại (10, 8) dp rồi "Ag"
/// tại (10, 16) dp, cỡ 8 dp trở xuống (mỗi dòng của [`REPLAY_MODES`] một cỡ; cùng gốc x nên hai "A" cùng một khoá cache,
/// còn "AA" trong một chuỗi thì hai "A" khác ngăn subpixel, khác khoá). Lần phát lại gặp "A" lần hai khi glyph "g" của
/// lần dựng bị bỏ còn chờ dùng lại (`stale` khác rỗng): tra cache phải trúng như đường của `main`, nên mọi lần phát lại
/// tải 0 byte, lần đầu khác 0.
#[test]
fn layer_replay_repeated_glyph_not_uploaded_again() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    for (i, (row, shrink, deny)) in REPLAY_MODES.into_iter().enumerate() {
        let what = format!("{row:?}");
        let mut content = list_of(&[solid(rect(8.0, 4.0, 40.0, 28.0), color(lr::GREEN))]);
        for (y, s) in [(8.0, "A"), (16.0, "Ag")] {
            content.push_text(TextPrimitive::new(
                Point::new(10.0, y),
                s,
                color(lr::RED),
                TextStyle::new(8.0 - 0.25 * i as f32),
            ));
        }
        let content = Arc::new(content);
        let mut list = DisplayList::new();
        list.push_layer(layer(content.clone(), 0.5));
        set_replay_hooks(&content, shrink, deny);
        rig.draw(&list, (48.0, 32.0), 1.0, Color::WHITE);
        let record = only_record(&what);
        assert_eq!(record.row, row, "{what}");
        assert!(record.uploads[0] > 0, "{what}: lần đầu nạp glyph");
        assert_eq!(
            record.uploads[1..].to_vec(),
            vec![0; record.uploads.len() - 1],
            "{what}: byte glyph tải ở lần phát lại"
        );
    }
}

/// Nội dung của [`glyph_cache_content`] (`letters` khoá chữ cái, không đoạn "AB") rồi đoạn cuối "e" + U+0301 cỡ 5 dp tại
/// (8, 6) dp. Font thử ghép hai ký tự thành MỘT glyph "é"; chỗ chỉ đủ một ký tự thì chuỗi bị cắt sau "e" và glyph là "e".
/// Hai lần phát với chỗ khác nhau một quad ở đoạn cuối gặp hai khoá KHÁC nhau: dãy khoá của lần này không phải phần đầu
/// của dãy khoá lần kia.
fn combining_tail_content(letters: usize) -> Arc<DisplayList> {
    let mut list = Arc::try_unwrap(glyph_cache_content(letters, false)).expect("Arc vừa tạo");
    list.push_text(TextPrimitive::new(
        Point::new(8.0, 6.0),
        "e\u{301}",
        Color::BLACK,
        TextStyle::new(5.0),
    ));
    Arc::new(list)
}

/// Kết quả một khung trên bộ vẽ MỚI (cache glyph rỗng lúc đầu): dòng D-L, ảnh hoặc lỗi, `(glyphs_dropped,
/// texts_skipped, over_budget)` và số mục cache glyph cuối khung.
struct CacheRun {
    row: LayerRow,
    result: Result<Image, String>,
    counts: (u64, u64, u64),
    entries: usize,
}

/// Vẽ `list` (lớp có nội dung `content`) một khung 48 × 32 dp trên bộ vẽ mới, ngân sách CPU `cpu` byte, móc của dòng
/// (`shrink`, `deny`) và móc bớt chỗ `squeeze`. `None` khi không có adapter.
fn cache_run(
    list: &DisplayList,
    content: &Arc<DisplayList>,
    cpu: u64,
    (shrink, deny): (bool, Option<LayerCheck>),
    squeeze: Option<Squeeze>,
    what: &str,
) -> Option<CacheRun> {
    let mut rig = Rig::new()?;
    rig.r.set_budget(ResourceBudget::new(u64::MAX, cpu));
    set_replay_hooks(content, shrink, deny);
    layer_hooks::set_squeeze(squeeze);
    let (result, _) = rig.try_draw(list, (48.0, 32.0), 1.0, Color::WHITE);
    assert_eq!(rig.r.gpu.stale_glyphs(), 0, "{what}: glyph cũ sau khung");
    let stats = rig.r.resource_stats();
    let d = stats.diagnostics;
    Some(CacheRun {
        row: only_record(what).row,
        result: result.map_err(|e| e.to_string()),
        counts: (d.glyphs_dropped, d.texts_skipped, d.over_budget),
        entries: stats.glyph_cache_entries,
    })
}

/// Phát lại với ngân sách KHÁC lần dựng đầu ở trần cache glyph (Codex layerb4-r8 mục 1): nội dung
/// [`combining_tail_content`] với 4.094, 4.095, 4.096 chữ cái (đường dựng một lần cần 4.095, 4.096, 4.097 mục: chữ cái
/// cộng glyph của đoạn cuối), và 0 chữ cái (glyph đầu tiên lần dựng đầu chèn là glyph mà lần phát lại không gặp).
/// Ngân sách CPU = ảnh đọc về + `2 + chữ cái + c` quad, nên lần phát vào target lớp (dựng đầu, dựng lại; giữ một quad
/// cho quad ghép) còn `c` quad cho đoạn cuối, lần phát vào cha (lùi) còn `c + 1`; móc
/// [`Squeeze`] bớt thêm theo lượt. Mỗi dòng phát lại có hai ca: lần dựng đầu còn 1 quad cho đoạn cuối ("e") và lần
/// giữ còn 2 ("é"; ngân sách lúc phát lại LỚN hơn), hoặc ngược lại (NHỎ hơn). Oracle độc lập: dòng một lần dựng (L7 cho
/// L9, L5 cho L8 và L10) trên bộ vẽ mới với đúng chỗ của lần giữ. Ảnh hoặc lỗi, `glyphs_dropped`, `texts_skipped`,
/// `over_budget` và số mục cache phải bằng nhau; sau khung không còn glyph cũ nào chờ dùng lại (`stale` chỉ sống trong
/// lần phát lại). Tiền đề: font thử ghép "e" + U+0301 thành "é".
#[test]
fn layer_replay_glyph_cache_budget_differs() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let quad = BYTES_PER_QUAD as u64;
    {
        let Some(mut rig) = Rig::new() else {
            return;
        };
        let one = |s: &str| {
            let mut list = DisplayList::new();
            list.push_text(TextPrimitive::new(
                Point::new(8.0, 6.0),
                s,
                Color::BLACK,
                TextStyle::new(12.0),
            ));
            list
        };
        let (composed, _) = rig.draw(&one("e\u{301}"), (48.0, 32.0), 1.0, Color::WHITE);
        let (single, _) = rig.draw(&one("\u{e9}"), (48.0, 32.0), 1.0, Color::WHITE);
        same(&composed, &single, "tiền đề: e + U+0301 là một glyph é");
    }
    let squeeze = |replay: bool, quads: u64| {
        Some(Squeeze {
            replay,
            bytes: quads * quad,
        })
    };
    let target = (true, None);
    let pre = (false, Some(LayerCheck::Pre));
    // (dòng, móc của dòng, oracle, móc của oracle, c, bớt chỗ của dòng, bớt chỗ của oracle, chỗ của lần giữ)
    let cases = [
        (
            LayerRow::L9,
            target,
            LayerRow::L7,
            (false, None),
            2,
            squeeze(false, 1),
            None,
            2,
        ),
        (
            LayerRow::L9,
            target,
            LayerRow::L7,
            (false, None),
            2,
            squeeze(true, 1),
            squeeze(false, 1),
            1,
        ),
        (
            LayerRow::L8,
            (false, Some(LayerCheck::Final)),
            LayerRow::L5,
            pre,
            1,
            None,
            None,
            2,
        ),
        (
            LayerRow::L8,
            (false, Some(LayerCheck::Final)),
            LayerRow::L5,
            pre,
            2,
            squeeze(true, 2),
            squeeze(false, 2),
            1,
        ),
        (
            LayerRow::L10,
            (true, Some(LayerCheck::Rebuilt)),
            LayerRow::L5,
            pre,
            1,
            None,
            None,
            2,
        ),
        (
            LayerRow::L10,
            (true, Some(LayerCheck::Rebuilt)),
            LayerRow::L5,
            pre,
            2,
            squeeze(true, 2),
            squeeze(false, 2),
            1,
        ),
    ];
    for letters in [0_usize, 4_094, 4_095, 4_096] {
        let content = combining_tail_content(letters);
        let mut list = DisplayList::new();
        list.push_layer(layer(content.clone(), 0.5));
        for (row, hooks, oracle_row, oracle_hooks, room, squeezed, oracle_squeezed, kept) in cases {
            let relation = if kept == 2 {
                "lớn hơn"
            } else {
                "nhỏ hơn"
            };
            let what = format!("{row:?}, {letters} chữ cái, ngân sách lúc phát lại {relation}");
            let cpu = 48 * 32 * 4 + (2 + letters as u64 + room) * quad;
            let Some(want) = cache_run(&list, &content, cpu, oracle_hooks, oracle_squeezed, &what)
            else {
                return;
            };
            let Some(got) = cache_run(&list, &content, cpu, hooks, squeezed, &what) else {
                return;
            };
            assert_eq!(want.row, oracle_row, "{what}: dòng của oracle");
            assert_eq!(got.row, row, "{what}: dòng");
            // Tiền đề của oracle: trần cache tới đúng ở đoạn cuối, chỗ của đoạn cuối như đã tính.
            if letters < 4_096 {
                let cut = u64::from(kept == 1);
                assert_eq!(want.counts, (cut, 0, cut), "{what}: tiền đề, oracle");
                assert_eq!(want.entries, letters + 1, "{what}: tiền đề, mục của oracle");
            } else {
                assert!(want.counts.1 > 0, "{what}: tiền đề, oracle bỏ đoạn cuối");
                assert_eq!(want.entries, 4_096, "{what}: tiền đề, mục của oracle");
            }
            assert_eq!(
                got.counts, want.counts,
                "{what}: (glyphs_dropped, texts_skipped, over_budget)"
            );
            assert_eq!(got.entries, want.entries, "{what}: số mục cache");
            match (&got.result, &want.result) {
                (Ok(image), Ok(oracle)) => same(image, oracle, &what),
                (got, want) => assert_eq!(
                    got.as_ref().err(),
                    want.as_ref().err(),
                    "{what}: kết quả khung"
                ),
            }
        }
    }
}

/// Font emoji CBDT của test glyph màu (`tests/fonts/MaconTestEmoji.ttf`, nạp như `tests/text_color.rs`): glyph màu đi
/// vào atlas RGBA riêng, tạo lười ở glyph màu đầu tiên.
const EMOJI: &[u8] = include_bytes!("../../tests/fonts/MaconTestEmoji.ttf");

/// Byte của atlas màu (`gpu/text_render.rs`: cạnh 1.024 px, RGBA8).
const COLOR_ATLAS: u64 = 1024 * 1024 * 4;

/// Cỡ khung (dp, scale 1) của test glyph màu.
const COLOR_SIZE: (f32, f32) = (48.0, 32.0);

/// Rect xanh (8, 4)–(40, 28) dp: mép phải cho móc thu 8 px ép dựng lại (như [`layer_replay_uploads_no_glyphs`]).
fn color_rect() -> DisplayList {
    list_of(&[solid(rect(8.0, 4.0, 40.0, 28.0), color(lr::GREEN))])
}

/// Chữ `s` đen cỡ 16 dp tại (10, 6) dp (emoji giữ màu của nó).
fn emoji(s: &str) -> TextPrimitive {
    TextPrimitive::new(Point::new(10.0, 6.0), s, Color::BLACK, TextStyle::new(16.0))
}

/// Pixel vàng của emoji (đỏ và lục cao hơn lam rõ rệt); nền trắng và rect xanh, kể cả nhân `o = 0,5`, không đạt.
fn yellowish(p: [u8; 4]) -> bool {
    p[0] > p[2].saturating_add(60) && p[1] > p[2].saturating_add(30)
}

/// Một khung của [`color_run`]: dòng D-L, ảnh hoặc lỗi, chẩn đoán (cộng dồn từ đầu bộ vẽ), số mục cache glyph, byte
/// glyph tải ở từng lần phát nội dung (`LayerLog::uploads`) và `V` của lớp.
struct ColorFrame {
    row: LayerRow,
    result: Result<Image, String>,
    diagnostics: crate::resource::Diagnostics,
    entries: usize,
    uploads: Vec<u64>,
    v: Option<PixelBox>,
}

/// Các khung của một ca glyph màu trên bộ vẽ MỚI với font emoji: khung khởi động `warm` vẽ thẳng (không lớp) nếu có;
/// rồi ngân sách GPU = [`Rig::base_bytes`] + `extra` byte nếu có (CPU vô hạn); rồi `frames` khung `list` (lớp có nội
/// dung `content`) với móc của dòng (`shrink`, `deny`). `None` khi không có adapter.
fn color_run(
    warm: Option<&DisplayList>,
    (list, content): (&DisplayList, &Arc<DisplayList>),
    extra: Option<u64>,
    (shrink, deny): (bool, Option<LayerCheck>),
    frames: usize,
    what: &str,
) -> Option<Vec<ColorFrame>> {
    let mut rig = Rig::new()?;
    rig.text = TextSystem::with_font_data(EMOJI.to_vec()).expect("font emoji");
    layer_hooks::reset();
    if let Some(warm) = warm {
        rig.draw(warm, COLOR_SIZE, 1.0, Color::WHITE);
    }
    if let Some(extra) = extra {
        let budget = rig.base_bytes((48, 32)) + extra;
        rig.r.set_budget(ResourceBudget::new(budget, u64::MAX));
    }
    set_replay_hooks(content, shrink, deny);
    let mut out = Vec::new();
    for _ in 0..frames {
        let (result, _) = rig.try_draw(list, COLOR_SIZE, 1.0, Color::WHITE);
        assert_eq!(rig.r.gpu.stale_glyphs(), 0, "{what}: glyph cũ sau khung");
        let record = only_record(what);
        let stats = rig.r.resource_stats();
        out.push(ColorFrame {
            row: record.row,
            result: result.map_err(|e| e.to_string()),
            diagnostics: stats.diagnostics,
            entries: stats.glyph_cache_entries,
            uploads: record.uploads,
            v: record.v,
        });
    }
    Some(out)
}

/// So một khung của dòng có phát lại (`got`, dòng `row`) với khung tương ứng của oracle một lần dựng (`want`, dòng
/// `oracle_row`): ảnh hoặc lỗi từng byte, mọi `Diagnostics`, số mục cache glyph, byte tải ở lần phát đầu; mọi lần phát
/// lại tải 0 byte. Tiền đề của oracle: `drawn` = emoji vẽ được (pixel vàng, 0 glyph bỏ) hay bị bỏ (glyph bỏ và
/// `over_budget` khác 0).
fn check_color_frame(
    got: &ColorFrame,
    want: &ColorFrame,
    (row, oracle_row): (LayerRow, LayerRow),
    drawn: bool,
    what: &str,
) {
    assert_eq!(want.row, oracle_row, "{what}: dòng của oracle");
    assert_eq!(got.row, row, "{what}: dòng");
    let d = want.diagnostics;
    if drawn {
        let image = want
            .result
            .as_ref()
            .unwrap_or_else(|e| panic!("{what}: oracle {e}"));
        let yellow = (0..image.height)
            .flat_map(|y| (0..image.width).map(move |x| (x, y)))
            .filter(|&(x, y)| yellowish(image.pixel(x, y)))
            .count();
        assert!(
            yellow > 20,
            "{what}: tiền đề, emoji vẽ ({yellow} pixel vàng)"
        );
        assert_eq!(
            (d.glyphs_dropped, d.over_budget, d.glyphs_unsupported),
            (0, 0, 0),
            "{what}: tiền đề, oracle không bỏ glyph"
        );
    } else {
        assert!(
            d.glyphs_dropped > 0 && d.over_budget > 0,
            "{what}: tiền đề, oracle bỏ emoji vì atlas màu: {d:?}"
        );
    }
    assert_eq!(
        want.uploads.len(),
        1,
        "{what}: oracle phát nội dung một lần"
    );
    let passes = match row {
        LayerRow::L9 | LayerRow::L8 => 2,
        _ => 3,
    };
    assert_eq!(got.uploads.len(), passes, "{what}: số lần phát nội dung");
    assert_eq!(
        got.uploads[0], want.uploads[0],
        "{what}: byte tải ở lần phát đầu"
    );
    assert_eq!(
        got.uploads[1..].to_vec(),
        vec![0; passes - 1],
        "{what}: byte glyph tải ở lần phát lại"
    );
    assert_eq!(got.diagnostics, want.diagnostics, "{what}: Diagnostics");
    assert_eq!(got.entries, want.entries, "{what}: số mục cache glyph");
    match (&got.result, &want.result) {
        (Ok(image), Ok(oracle)) => same(image, oracle, what),
        (got, want) => assert_eq!(
            got.as_ref().err(),
            want.as_ref().err(),
            "{what}: kết quả khung"
        ),
    }
}

/// Phát lại glyph MÀU (Codex layerb4-r9 mục 3): phát lại lùi bộ xếp của CẢ hai atlas (`TextRenderer::begin_replay`),
/// các test trước chỉ có glyph đơn sắc. Font emoji CBDT, lớp `o = 0,5` chứa [`color_rect`] và 😀 ([`emoji`]). Mỗi dòng
/// phát lại (L9, L8, L10) so với oracle độc lập là dòng một lần dựng (L7 cho L9, L5 cho L8 và L10) trên bộ vẽ mới cùng
/// lịch sử (như [`layer_replay_glyph_cache_budget_differs`]), theo [`check_color_frame`]. Ca:
/// - atlas màu do chính lần dựng bị bỏ tạo (không có lúc chụp: bộ xếp màu của lần phát lại về rỗng), hai khung (khung
///   sau cache ấm: mọi lần phát 0 byte);
/// - atlas màu có sẵn lúc chụp (khung khởi động vẽ thẳng 👍; 😀 mới: bộ xếp màu về bản chụp), hai khung;
/// - atlas màu không vừa ngân sách GPU ở mọi lần phát (phần giữ + 1 MiB, khung khởi động chỉ có rect): emoji bị bỏ,
///   chẩn đoán như dòng một lần dựng (phần của lần dựng bị bỏ không cộng), không byte nào tải;
/// - L8 thật, dòng không móc: ngân sách GPU = phần giữ + atlas màu + `bytes(V)` − 1. Lần dựng đầu xin chỗ và tạo atlas
///   màu (vừa: target lớp chưa giữ khi dựng nội dung), rồi lần kiểm sau dựng thiếu chỗ cho target (atlas đã giữ), lớp
///   lùi và phát lại vào cha với atlas có sẵn. Oracle: L5 (móc từ chối lần kiểm trước) từ cùng trạng thái lúc chụp
///   (chưa có atlas màu: xin chỗ khi vẽ vào cha, vừa).
///
/// Ca "atlas màu vừa ở lần dựng đầu mà không vừa ở lần phát lại" không dựng được trong một khung (suy ra từ mã): target
/// lớp chưa giữ khi dựng nội dung (`Gpu::layer_content` chỉ cộng `pending_instance`), nên phần GPU của phép xin chỗ
/// atlas màu thấy cùng phần giữ ở mọi lần phát; phần instance là nhu cầu của chính glyph, đã được nhận ngay trước đó
/// (`TextRenderer::queue_text`).
#[test]
fn layer_replay_color_glyphs_match_single_build() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let mut content = color_rect();
    content.push_text(emoji("😀"));
    let content = Arc::new(content);
    let mut list = DisplayList::new();
    list.push_layer(layer(content.clone(), 0.5));
    let scene = (&list, &content);
    let mut thumbs = DisplayList::new();
    thumbs.push_text(emoji("👍"));
    let rect_only = color_rect();
    let pre = (false, Some(LayerCheck::Pre));
    // (dòng, móc của dòng, oracle, móc của oracle)
    let rows = [
        (LayerRow::L9, (true, None), LayerRow::L7, (false, None)),
        (
            LayerRow::L8,
            (false, Some(LayerCheck::Final)),
            LayerRow::L5,
            pre,
        ),
        (
            LayerRow::L10,
            (true, Some(LayerCheck::Rebuilt)),
            LayerRow::L5,
            pre,
        ),
    ];
    // (ca, khung khởi động, ngân sách GPU ngoài phần giữ, emoji vẽ được)
    let cases: [(&str, Option<&DisplayList>, Option<u64>, bool); 3] = [
        ("atlas màu tạo ở lần dựng bị bỏ", None, None, true),
        ("atlas màu có trước lúc chụp", Some(&thumbs), None, true),
        (
            "atlas màu không vừa ngân sách",
            Some(&rect_only),
            Some(1 << 20),
            false,
        ),
    ];
    for (name, warm, extra, drawn) in cases {
        for (row, hooks, oracle_row, oracle_hooks) in rows {
            let what = format!("{row:?}, {name}");
            let Some(want) = color_run(warm, scene, extra, oracle_hooks, 2, &what) else {
                return;
            };
            let Some(got) = color_run(warm, scene, extra, hooks, 2, &what) else {
                return;
            };
            if drawn {
                assert!(want[0].uploads[0] > 0, "{what}: tiền đề, 😀 mới được tải");
            }
            for (i, (got, want)) in got.iter().zip(&want).enumerate() {
                let what = format!("{what}, khung {i}");
                check_color_frame(got, want, (row, oracle_row), drawn, &what);
                if i == 1 || !drawn {
                    assert_eq!(got.uploads[0], 0, "{what}: không glyph mới để tải");
                }
            }
        }
    }
    let what = "L8 thật, atlas màu do lần dựng đầu tạo";
    let Some(probe) = color_run(Some(&rect_only), scene, None, pre, 1, what) else {
        return;
    };
    let v = probe[0].v.expect("V của lớp");
    let extra = Some(COLOR_ATLAS + bytes(v) - 1);
    let Some(want) = color_run(Some(&rect_only), scene, extra, pre, 1, what) else {
        return;
    };
    let Some(got) = color_run(Some(&rect_only), scene, extra, (false, None), 1, what) else {
        return;
    };
    check_color_frame(&got[0], &want[0], (LayerRow::L8, LayerRow::L5), true, what);
}

/// Bộ sinh xorshift64 cho mô hình ngẫu nhiên (hạt giống cố định: chạy lại cho đúng dãy ca).
struct XorShift(u64);

impl XorShift {
    fn below(&mut self, n: u64) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x % n
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u64) as usize]
    }
}

/// Khung khởi động của mô hình ngẫu nhiên (không lớp): `shared` khoá đầu của dãy khoá [`glyph_cache_content`] (cùng
/// khoá với nội dung lớp: glyph đã nạp trước lúc chụp) và `other` khoá chỉ khung này có (cỡ 20 dp trở lên).
fn warm_content(shared: usize, other: usize) -> DisplayList {
    let mut list = Arc::try_unwrap(glyph_cache_content(shared, false)).expect("Arc vừa tạo");
    let mut left = other;
    let mut size = 20.0;
    while left > 0 {
        let n = left.min(LETTERS.len());
        list.push_text(TextPrimitive::new(
            Point::new(8.0, 6.0),
            &LETTERS[..n],
            Color::BLACK,
            TextStyle::new(size),
        ));
        left -= n;
        size += 0.0625;
    }
    list
}

/// Một ca của mô hình ngẫu nhiên trên bộ vẽ mới: khung khởi động `warm` (ngân sách không giới hạn), rồi mỗi phần tử
/// của `frames` (ngân sách CPU, móc bớt chỗ) là một khung vẽ `list` với móc của dòng. Kết quả từng khung như
/// [`cache_run`]; số đếm là số cộng dồn từ khi tạo bộ vẽ.
fn model_run(
    list: &DisplayList,
    content: &Arc<DisplayList>,
    warm: &DisplayList,
    frames: &[(u64, Option<Squeeze>)],
    (shrink, deny): (bool, Option<LayerCheck>),
    what: &str,
) -> Option<Vec<CacheRun>> {
    let mut rig = Rig::new()?;
    rig.r.set_budget(ResourceBudget::new(u64::MAX, u64::MAX));
    layer_hooks::reset();
    let (warmed, _) = rig.try_draw(warm, (48.0, 32.0), 1.0, Color::WHITE);
    warmed.unwrap_or_else(|e| panic!("{what}: khung khởi động: {e}"));
    let mut runs = Vec::new();
    for &(cpu, squeeze) in frames {
        rig.r.set_budget(ResourceBudget::new(u64::MAX, cpu));
        set_replay_hooks(content, shrink, deny);
        layer_hooks::set_squeeze(squeeze);
        let (result, _) = rig.try_draw(list, (48.0, 32.0), 1.0, Color::WHITE);
        assert_eq!(rig.r.gpu.stale_glyphs(), 0, "{what}: glyph cũ sau khung");
        let stats = rig.r.resource_stats();
        let d = stats.diagnostics;
        runs.push(CacheRun {
            row: only_record(what).row,
            result: result.map_err(|e| e.to_string()),
            counts: (d.glyphs_dropped, d.texts_skipped, d.over_budget),
            entries: stats.glyph_cache_entries,
        });
    }
    Some(runs)
}

/// Mô hình tham chiếu ngẫu nhiên của cache glyph khi phát lại (Codex layerb4-r8 mục 1; hạt giống cố định). Mỗi ca: một
/// dòng phát lại (L9, L8, L10), nội dung [`combining_tail_content`] mà đường dựng một lần cần tổng 4.095, 4.096 hay
/// 4.097 mục cache (kể cả khoá của khung khởi động không có trong lớp; ba ca thêm với 0 hoặc 1 chữ cái), khung khởi
/// động [`warm_content`] nạp trước không, một nửa hay mọi khoá của lớp cộng 0–3 khoá khác, rồi HAI khung có lớp: ngân
/// sách khác nhau giữa hai khung (chạm trần ở khung đầu thì khung sau bắt đầu với cache rỗng) và móc [`Squeeze`] ngẫu
/// nhiên (bớt 0–2 quad ở lần dựng đầu hay ở các lần phát lại). Oracle ĐỘC LẬP: dòng một lần dựng (L7 cho L9, L5 cho L8
/// và L10, không phát lại) trên bộ vẽ mới cùng lịch sử, với chỗ của lần phát giữ lại (lần phát lại cuối). Mọi khung:
/// dòng, ảnh hoặc lỗi, `(glyphs_dropped, texts_skipped, over_budget)` và số mục cache bằng nhau.
#[test]
fn layer_replay_glyph_cache_random_model() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let quad = BYTES_PER_QUAD as u64;
    let pre = (false, Some(LayerCheck::Pre));
    // (dòng, móc của dòng, oracle, móc của oracle)
    let rows = [
        (LayerRow::L9, (true, None), LayerRow::L7, (false, None)),
        (
            LayerRow::L8,
            (false, Some(LayerCheck::Final)),
            LayerRow::L5,
            pre,
        ),
        (
            LayerRow::L10,
            (true, Some(LayerCheck::Rebuilt)),
            LayerRow::L5,
            pre,
        ),
    ];
    let mut rng = XorShift(0x9e37_79b9_7f4a_7c15);
    let mut cases = Vec::new();
    for row in rows {
        for total in [4_095_usize, 4_096, 4_097] {
            cases.push((row, Some(total)));
        }
    }
    for _ in 0..3 {
        cases.push((rng.pick(&rows), None));
    }
    for (case, ((row, hooks, oracle_row, oracle_hooks), total)) in cases.into_iter().enumerate() {
        let other = rng.below(4) as usize;
        let letters = match total {
            Some(total) => total - 1 - other,
            None => rng.below(2) as usize,
        };
        let shared = match rng.below(3) {
            0 => 0,
            1 => letters / 2,
            _ => letters,
        };
        let mut frames = Vec::new();
        let mut oracle_frames = Vec::new();
        for _ in 0..2 {
            let room = rng.below(4);
            let quads = rng.below(3);
            let squeeze = (quads > 0).then_some(Squeeze {
                replay: rng.below(2) == 1,
                bytes: quads * quad,
            });
            let cpu = 48 * 32 * 4 + (2 + letters as u64 + room) * quad;
            frames.push((cpu, squeeze));
            // Lần phát giữ lại là lần phát lại cuối: oracle (một lần phát, không phát lại) bớt đúng chỗ đó.
            let kept = squeeze
                .filter(|s| s.replay)
                .map(|s| Squeeze { replay: false, ..s });
            oracle_frames.push((cpu, kept));
        }
        let what = format!(
            "ca {case}: {row:?}, {letters} chữ cái, khởi động {shared} + {other} khoá, khung {frames:?}"
        );
        let content = combining_tail_content(letters);
        let mut list = DisplayList::new();
        list.push_layer(layer(content.clone(), 0.5));
        let warm = warm_content(shared, other);
        let Some(want) = model_run(&list, &content, &warm, &oracle_frames, oracle_hooks, &what)
        else {
            return;
        };
        let Some(got) = model_run(&list, &content, &warm, &frames, hooks, &what) else {
            return;
        };
        for (frame, (got, want)) in got.iter().zip(&want).enumerate() {
            let what = format!("{what}, khung {frame}");
            assert_eq!(want.row, oracle_row, "{what}: dòng của oracle");
            assert_eq!(got.row, row, "{what}: dòng");
            assert_eq!(
                got.counts, want.counts,
                "{what}: (glyphs_dropped, texts_skipped, over_budget)"
            );
            assert_eq!(got.entries, want.entries, "{what}: số mục cache");
            match (&got.result, &want.result) {
                (Ok(image), Ok(oracle)) => same(image, oracle, &what),
                (got, want) => assert_eq!(
                    got.as_ref().err(),
                    want.as_ref().err(),
                    "{what}: kết quả khung"
                ),
            }
        }
    }
}

/// Glyph nạp ở lần dựng bị bỏ được cấp lại ở chỗ KHÁC khi phát lại (nhánh tải lại của cache glyph lúc phát lại): móc
/// lệch cấp trước một ô 1 × 1 trong atlas đơn sắc ở đầu mỗi lần phát lại, nên "Ag" cỡ 12 dp của lớp `o = 0,5` không còn
/// ở chỗ lần dựng đầu đã ghi texel. Lần phát lại đầu tiên (L9, L8, L10) tải lại glyph (byte tải > 0); lần phát lại thứ hai
/// của L10 cấp đúng chỗ của lần thứ nhất nên dùng lại texel (0 byte). Ảnh bằng ảnh của dòng một lần dựng tương ứng (L7,
/// L5) từng byte. Mỗi dòng một bộ vẽ mới.
#[test]
fn layer_replay_moved_glyphs_uploaded_again() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let mut images = Vec::new();
    for (row, shrink, deny) in REPLAY_MODES {
        let what = format!("{row:?}");
        let Some(mut rig) = Rig::new() else {
            return;
        };
        let mut content = list_of(&[solid(rect(8.0, 4.0, 40.0, 28.0), color(lr::GREEN))]);
        content.push_text(TextPrimitive::new(
            Point::new(10.0, 8.0),
            "Ag",
            color(lr::RED),
            TextStyle::new(12.0),
        ));
        let content = Arc::new(content);
        let mut list = DisplayList::new();
        list.push_layer(layer(content.clone(), 0.5));
        set_replay_hooks(&content, shrink, deny);
        layer_hooks::set_replay_skew(true);
        let (image, _) = rig.draw(&list, (48.0, 32.0), 1.0, Color::WHITE);
        let record = only_record(&what);
        assert_eq!(record.row, row, "{what}");
        assert!(record.uploads[0] > 0, "{what}: lần đầu nạp glyph");
        if record.uploads.len() > 1 {
            assert!(
                record.uploads[1] > 0,
                "{what}: lần phát lại đầu tải lại glyph đã dời"
            );
        }
        if row == LayerRow::L10 {
            assert_eq!(
                record.uploads[2], 0,
                "{what}: lần phát lại thứ hai dùng lại texel"
            );
        }
        images.push(image);
    }
    same(&images[1], &images[0], "L9 = L7, glyph dời chỗ");
    same(&images[3], &images[2], "L8 = L5, glyph dời chỗ");
    same(&images[4], &images[2], "L10 = L5, glyph dời chỗ");
}

/// L2 không duyệt nội dung (3.14; Codex layerb4-r7 mục 2): lớp `o = 0,5` có hình nằm ngoài clip tổ tiên (`S ∩ K = ∅`)
/// chứa chữ: lượt biên không dàn chữ của nó (`TextStats::shapes` và `layout_cache_hits` của khung không đổi với
/// `TextSystem` mới), ảnh bằng ảnh không có lớp. Cùng lớp không hình, trong vùng vẽ (L7), dàn chữ (tiền đề).
#[test]
fn layer_outside_draw_area_does_not_shape_text() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (64.0, 32.0);
    let mut content = list_of(&[solid(rect(40.0, 4.0, 60.0, 28.0), color(lr::GREEN))]);
    content.push_text(TextPrimitive::new(
        Point::new(42.0, 8.0),
        "Ag",
        color(lr::RED),
        TextStyle::new(12.0),
    ));
    let content = Arc::new(content);
    let base = || list_of(&[solid(rect(2.0, 2.0, 12.0, 12.0), color(lr::BLUE))]);
    let shape = LayerShape::rounded_rect(rect(40.0, 4.0, 60.0, 28.0), 4.0).expect("hình");
    let mut outside = base();
    outside.push_clip(clipped(rect(0.0, 0.0, 32.0, 32.0), {
        let mut l = DisplayList::new();
        l.push_layer(layer(content.clone(), 0.5).with_shape(shape));
        l
    }));
    let mut inside = base();
    inside.push_layer(layer(content.clone(), 0.5));
    let (want, _) = rig.draw(&base(), size, 1.0, Color::WHITE);
    let mut shaped = Vec::new();
    for (row, list) in [(LayerRow::L2, &outside), (LayerRow::L7, &inside)] {
        rig.text = TextSystem::with_font_data(FONT.to_vec()).expect("font thử");
        let (image, _) = rig.draw(list, size, 1.0, Color::WHITE);
        assert_eq!(only_record(&format!("{row:?}")).row, row);
        let stats = rig.text.stats();
        shaped.push((stats.shapes, rig.text.layout_cache_hits()));
        if row == LayerRow::L2 {
            same(&image, &want, "L2: ảnh như không có lớp");
        }
    }
    assert_eq!(shaped[0], (0, 0), "L2: (shapes, layout_cache_hits)");
    assert!(shaped[1].0 > 0, "tiền đề: lớp trong vùng vẽ dàn chữ");
}

/// I-L1 vế bộ đếm lớp (Codex layerb4-r2 mục 5): khung KHÔNG có lớp (mọi loại lá: rect viền, bóng, gradient, path, chữ;
/// cả trong `Clip` và viewport) có `layers`, `layers_flattened`, `layers_culled` bằng 0 ở `FrameStats` của `render` và
/// ở `FrameWork`, mọi bộ đếm lớp của lần vẽ bằng 0 và `budget_fallbacks` không đổi, kể cả ngay sau một khung có lớp.
#[test]
fn layer_counters_zero_without_layers() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (96.0, 64.0);
    let mut with_layers = DisplayList::new();
    with_layers.push_layer(layer(leaves(1.0, true), 0.5));
    with_layers.push_layer(red_layer(rect(60.0, 4.0, 90.0, 20.0), 1.0));
    let mut clipped_leaves = DisplayList::new();
    clipped_leaves.push_clip(clipped(rect(0.0, 0.0, 48.0, 40.0), leaves(1.0, true)));
    let mut in_viewport = DisplayList::new();
    in_viewport.push_viewport(ViewportPrimitive::new(
        rect(4.0, 4.0, 92.0, 60.0),
        Color::WHITE,
        leaves(1.0, true),
    ));
    let scenes = [
        ("lá trực tiếp", leaves(1.0, true)),
        ("trong Clip", clipped_leaves),
        ("trong viewport", in_viewport),
    ];
    rig.r.set_profile_level(ProfileLevel::Counters);
    for (what, scene) in scenes {
        // Khung có lớp ngay trước: bộ đếm của lần vẽ trước khác 0.
        rig.draw(&with_layers, size, 1.0, Color::WHITE);
        assert!(rig.r.gpu.layer_counts.layers > 0, "{what}: tiền đề");
        let budget_fallbacks = rig.r.gpu.layer_counts.budget_fallbacks;
        let (_, work) = rig.draw(&scene, size, 1.0, Color::WHITE);
        assert_eq!(
            (work.layers, work.layers_flattened, work.layers_culled),
            (0, 0, 0),
            "{what}: FrameWork"
        );
        let c = rig.r.gpu.layer_counts;
        assert_eq!(
            (c.layers, c.flattened, c.culled, c.fallbacks, c.rebuilds),
            (0, 0, 0, 0, 0),
            "{what}: bộ đếm lớp"
        );
        assert_eq!(
            (
                c.overflow_after_rebuild,
                c.nested_skipped,
                c.reused,
                c.denials
            ),
            (0, 0, 0, [[0; 3]; 3]),
            "{what}: bộ đếm lớp"
        );
        assert_eq!(c.budget_fallbacks, budget_fallbacks, "{what}: cộng dồn");
        rig.r
            .render(
                &scene,
                Size::new(size.0, size.1),
                1.0,
                Color::WHITE,
                Some(&mut rig.text),
            )
            .expect("render");
        let stats = rig.r.last_frame_stats();
        assert_eq!(
            (stats.layers, stats.layers_flattened, stats.layers_culled),
            (0, 0, 0),
            "{what}: FrameStats"
        );
    }
}

// ---------------------------------------------------------------- hạn chế b4, dùng lại target

/// Hạn chế b4 (3.1): viewport và lớp con trong nội dung lớp bị bỏ và đếm (`nested_skipped == 2`), ảnh bằng lớp chỉ
/// chứa rect; lớp trong nội dung viewport cũng bị bỏ và đếm.
#[test]
fn layer_b4_skips_nested_content() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (96.0, 32.0);
    let red = solid(rect(8.0, 4.0, 24.0, 20.0), color(lr::RED));
    let mut nested = list_of(std::slice::from_ref(&red));
    nested.push_viewport(ViewportPrimitive::new(
        rect(28.0, 4.0, 44.0, 20.0),
        color(lr::GREEN),
        list_of(&[solid(rect(2.0, 2.0, 8.0, 8.0), color(lr::BLUE))]),
    ));
    nested.push_layer(red_layer(rect(48.0, 4.0, 64.0, 20.0), 0.5));
    let mut list = DisplayList::new();
    list.push_layer(layer(nested, 0.5));
    let (image, _) = rig.draw(&list, size, 1.0, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!(
        (c.nested_skipped, c.layers),
        (2, 1),
        "lớp chứa viewport và lớp con"
    );
    let mut plain = DisplayList::new();
    plain.push_layer(layer(list_of(&[red]), 0.5));
    let (want, _) = rig.draw(&plain, size, 1.0, Color::WHITE);
    assert_eq!(rig.r.gpu.layer_counts.nested_skipped, 0);
    same(&image, &want, "nội dung lồng bị bỏ");
    // Lớp trong nội dung viewport.
    let viewport = |content: DisplayList| {
        let mut list = DisplayList::new();
        list.push_viewport(ViewportPrimitive::new(
            rect(4.0, 4.0, 60.0, 28.0),
            Color::WHITE,
            content,
        ));
        list
    };
    let mut inner = list_of(&[solid(rect(2.0, 2.0, 10.0, 10.0), color(lr::BLUE))]);
    let (want, _) = rig.draw(&viewport(inner.clone()), size, 1.0, Color::WHITE);
    inner.push_layer(red_layer(rect(12.0, 2.0, 30.0, 18.0), 0.5));
    let (image, _) = rig.draw(&viewport(inner), size, 1.0, Color::WHITE);
    let c = rig.r.gpu.layer_counts;
    assert_eq!((c.nested_skipped, c.layers), (1, 0), "lớp trong viewport");
    same(&image, &want, "lớp trong viewport bị bỏ");
}

/// Lớp chỉ chứa nội dung lồng (Codex layerb4-r6 mục 2; quyết định PM: nhất quán với I-L1): nội dung lớp `o = 0,5` chỉ
/// có viewport, lớp con, cả hai trong một `Clip`, hay một viewport cùng một `Clip` nằm ngoài đích. Biên rỗng nên D-L
/// cull ở L3 trước khi dựng, nhưng phần tử lồng vẫn bị bỏ vì hạn chế b4 (đường vẽ thẳng các phần tử đó thì có vẽ), nên
/// L3 đếm đúng số mà đường vẽ nội dung lớp đếm: so với cùng nội dung thêm một rect (lớp được dựng, L7). `Clip` ngoài đích
/// không được duyệt ở cả hai đường. Ảnh L3 là nền.
#[test]
fn layer_b4_nested_only_culled_counts_same() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (96.0, 32.0);
    let viewport = || {
        ViewportPrimitive::new(
            rect(28.0, 4.0, 44.0, 20.0),
            color(lr::GREEN),
            list_of(&[solid(rect(2.0, 2.0, 8.0, 8.0), color(lr::BLUE))]),
        )
    };
    let child = || red_layer(rect(48.0, 4.0, 64.0, 20.0), 0.5);
    let mut only_viewport = DisplayList::new();
    only_viewport.push_viewport(viewport());
    let mut only_child = DisplayList::new();
    only_child.push_layer(child());
    let mut both = DisplayList::new();
    both.push_viewport(viewport());
    both.push_layer(child());
    let mut clip_both = DisplayList::new();
    clip_both.push_clip(clipped(rect(0.0, 0.0, 96.0, 32.0), both));
    let mut off_clip = DisplayList::new();
    off_clip.push_viewport(viewport());
    off_clip.push_clip(clipped(
        rect(200.0, 0.0, 240.0, 32.0),
        list_of(&[solid(rect(0.0, 0.0, 1.0, 1.0), color(lr::RED))]),
    ));
    off_clip.push_viewport(viewport());
    let mut off_inner = DisplayList::new();
    off_inner.push_viewport(viewport());
    let mut off_clip_nested = DisplayList::new();
    off_clip_nested.push_viewport(viewport());
    off_clip_nested.push_clip(clipped(rect(200.0, 0.0, 240.0, 32.0), off_inner));
    let (blank, _) = rig.draw(&DisplayList::new(), size, 1.0, Color::WHITE);
    for (what, content, n) in [
        ("viewport", only_viewport, 1),
        ("lớp con", only_child, 1),
        ("viewport và lớp con trong Clip", clip_both, 2),
        ("hai viewport, Clip rỗng ngoài đích", off_clip, 2),
        ("viewport trong Clip ngoài đích", off_clip_nested, 1),
    ] {
        layer_hooks::reset();
        let mut list = DisplayList::new();
        list.push_layer(layer(content.clone(), 0.5));
        let (image, _) = rig.draw(&list, size, 1.0, Color::WHITE);
        assert_eq!(only_record(what).row, LayerRow::L3, "{what}: tiền đề");
        assert_eq!(
            rig.r.gpu.layer_counts.nested_skipped, n,
            "{what}: L3, nested_skipped"
        );
        same(&image, &blank, what);
        layer_hooks::reset();
        let mut built = list_of(&[solid(rect(8.0, 4.0, 24.0, 20.0), color(lr::RED))]);
        for p in content.iter() {
            built.push(p.clone());
        }
        let mut list = DisplayList::new();
        list.push_layer(layer(built, 0.5));
        rig.draw(&list, size, 1.0, Color::WHITE);
        assert_eq!(only_record(what).row, LayerRow::L7, "{what}: tiền đề");
        assert_eq!(
            rig.r.gpu.layer_counts.nested_skipped, n,
            "{what}: L7, nested_skipped"
        );
    }
}

/// Nội dung lồng bị bỏ (b4) không góp biên của lớp (Codex layerb4-r4 mục 1–2): lớp `o = 0,5` chứa hai rect chồng nhau
/// và một viewport (ca 1) hoặc một lớp con (ca 2) phủ cả đích 96 × 64 px. Ngân sách GPU = phần giữ + `bytes(V)` của hai
/// rect + 1.024: đủ target của hai rect, thiếu xa target cả đích. Lượt biên mà tính nội dung lồng thì `V` = cả đích,
/// lần kiểm trước thiếu và lớp lùi (L5), vùng chồng đổi màu (mỗi rect nhân 0,5 riêng). Kỳ vọng: L7, `V` = target =
/// hộp bao hai rect, không lùi, một target, ảnh bằng lớp chỉ chứa hai rect (ngân sách mặc định) từng byte và khác ảnh lùi.
#[test]
fn layer_b4_nested_content_not_in_bounds() {
    let _watchdog = crate::gpu::test_watchdog();
    let size = (96.0, 64.0);
    let px = (96, 64);
    let pair = [
        solid(rect(8.0, 8.0, 40.0, 32.0), color(lr::RED)),
        solid(rect(24.0, 16.0, 56.0, 40.0), color(lr::BLUE)),
    ];
    let hull = pixel_box(8, 8, 56, 40);
    let whole = rect(0.0, 0.0, 96.0, 64.0);
    for (what, viewport) in [("viewport lồng", true), ("lớp con", false)] {
        let _hooks = Hooks::new();
        let Some(mut rig) = Rig::new() else {
            return;
        };
        // Khởi động: vẽ thẳng (pipeline), pool không ô nào.
        rig.draw(&list_of(&pair), size, 1.0, Color::WHITE);
        assert_eq!(rig.r.gpu.pool_bytes(), (0, 0, 0), "{what}: pool rỗng");
        let budget = rig.base_bytes(px) + bytes(hull) + 1024;
        assert!(
            bytes(hull) + 1024 < bytes(pixel_box(0, 0, 96, 64)),
            "ngân sách thiếu target cả đích"
        );
        let mut content = list_of(&pair);
        if viewport {
            content.push_viewport(ViewportPrimitive::new(
                whole,
                color(lr::GREEN),
                list_of(&[solid(rect(2.0, 2.0, 8.0, 8.0), color(lr::BLUE))]),
            ));
        } else {
            content.push_layer(red_layer(whole, 0.5));
        }
        let mut list = DisplayList::new();
        list.push_layer(layer(content, 0.5));
        rig.r.set_budget(ResourceBudget::new(budget, u64::MAX));
        let (image, work) = rig.draw(&list, size, 1.0, Color::WHITE);
        let c = rig.r.gpu.layer_counts;
        assert_eq!(
            (c.layers, c.fallbacks, c.nested_skipped),
            (1, 0, 1),
            "{what}: layers, fallbacks, nested_skipped"
        );
        let record = only_record(what);
        assert_eq!(record.row, LayerRow::L7, "{what}");
        assert_eq!(record.v, Some(hull), "{what}: V");
        assert_eq!(record.target, Some(hull), "{what}: T_L");
        assert_eq!(work.targets_created, 1, "{what}: targets_created");
        assert_eq!(work.transient_peak_bytes, bytes(hull), "{what}: bytes(V)");
        layer_hooks::reset();
        rig.r.set_budget(ResourceBudget::default());
        let mut plain = DisplayList::new();
        plain.push_layer(layer(list_of(&pair), 0.5));
        let (want, _) = rig.draw(&plain, size, 1.0, Color::WHITE);
        same(&image, &want, what);
        let fallback = list_of(&[
            solid(rect(8.0, 8.0, 40.0, 32.0), faded(color(lr::RED), 0.5)),
            solid(rect(24.0, 16.0, 56.0, 40.0), faded(color(lr::BLUE), 0.5)),
        ]);
        let (lui, _) = rig.draw(&fallback, size, 1.0, Color::WHITE);
        assert_ne!(image.rgba, lui.rgba, "{what}: ảnh lùi khác ở vùng chồng");
    }
}

/// Instance của mọi lớp nằm trong MỘT buffer của khung (N-2): số buffer không tăng theo số lớp, và mỗi lớp vẫn vẽ đúng phần
/// của nó. Bốn lớp rời nhau, khác số hình, màu và chữ; cột của mỗi lớp bằng từng byte cột đó khi khung chỉ có lớp ấy.
#[test]
fn layer_instances_share_one_buffer() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (128.0, 32.0);
    let one = |i: u8| {
        let x = 32.0 * f32::from(i);
        let mut content = DisplayList::new();
        for k in 0..=i {
            let y = 2.0 + 6.0 * f32::from(k);
            let r = rect(x + 2.0, y, x + 12.0 + 4.0 * f32::from(k), y + 5.0);
            content.push_rect(solid(r, color([60 * i, 200 - 40 * k, 90])));
        }
        if i % 2 == 1 {
            content.push_text(text((x + 4.0, 4.0), color([10, 20, 200]), 16.0));
        }
        layer(content, 0.5)
    };
    let mut all = DisplayList::new();
    (0..4).for_each(|i| all.push_layer(one(i)));
    let (image, work) = rig.draw(&all, size, 1.0, Color::WHITE);
    assert_eq!(work.layers, 4);
    assert_eq!(
        work.buffers_created, 2,
        "một buffer cho bốn lớp, một cho ghép"
    );
    for i in 0..4u8 {
        let mut single = DisplayList::new();
        single.push_layer(one(i));
        let (alone, work) = rig.draw(&single, size, 1.0, Color::WHITE);
        assert_eq!((work.layers, work.buffers_created), (1, 2), "lớp {i}");
        let left = 32 * u32::from(i);
        let mut inked = 0;
        for (x, y) in (left..left + 32).flat_map(|x| (0..32).map(move |y| (x, y))) {
            assert_eq!(image.pixel(x, y), alone.pixel(x, y), "lớp {i} ({x}, {y})");
            inked += usize::from(alone.pixel(x, y) != [255; 4]);
        }
        assert!(inked > 0, "lớp {i} có mực");
    }
}

/// Dùng lại target qua các khung (3.8, I-L6a, I-L6b, PL-39): bộ vẽ mới (pool rỗng), ba lớp `o = 0,5`, hai cùng cỡ.
/// Khung 1 tạo 3; khung 2 cùng cảnh dùng lại 3, tạo 0, `layers`/`passes`/`transient_peak_bytes` như khung 1; khung 3
/// đổi cỡ một lớp: tạo 1; khung 4 thay lớp đầu bằng viewport cùng cỡ: tạo 0 (viewport lấy ô rảnh của lớp); khung 5
/// đổi lại: tạo 0, ô viewport rảnh được lớp dùng lại.
#[test]
fn layer_target_reuse_frames() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    assert_eq!(rig.r.gpu.pool_bytes(), (0, 0, 0), "pool rỗng");
    let size = (128.0, 32.0);
    let scene = |third: Rect, first_viewport: bool| {
        let mut list = DisplayList::new();
        let first = rect(4.0, 4.0, 20.0, 20.0);
        if first_viewport {
            list.push_viewport(ViewportPrimitive::new(
                first,
                color(lr::GREEN),
                DisplayList::new(),
            ));
        } else {
            list.push_layer(red_layer(first, 0.5));
        }
        list.push_layer(red_layer(rect(24.0, 4.0, 40.0, 20.0), 0.5));
        list.push_layer(red_layer(third, 0.5));
        list
    };
    let big = rect(44.0, 4.0, 68.0, 28.0);
    let small = rect(44.0, 4.0, 64.0, 24.0);
    let frames = [
        (big, false, 3, 0, 3),
        (big, false, 0, 3, 3),
        (small, false, 1, 2, 3),
        (small, true, 0, 2, 2),
        (small, false, 0, 3, 3),
    ];
    let mut first: Option<FrameWork> = None;
    // Khung 2 so khung 1 (I-L6a).
    for (i, (third, viewport, created, reused, layers)) in frames.into_iter().enumerate() {
        let what = format!("khung {}", i + 1);
        let (_, work) = rig.draw(&scene(third, viewport), size, 1.0, Color::WHITE);
        let c = rig.r.gpu.layer_counts;
        println!(
            "MEASURED layer b4 reuse {what} targets_created={} reused={} layers={}",
            work.targets_created, c.reused, c.layers
        );
        assert_eq!(work.targets_created, created, "{what}: targets_created");
        assert_eq!(c.reused, reused, "{what}: dùng lại");
        assert_eq!(c.layers, layers, "{what}: layers");
        if i == 0 {
            first = Some(work);
        } else if i == 1 {
            let f = first.as_ref().expect("khung 1");
            assert_eq!(
                (work.layers, work.passes, work.transient_peak_bytes),
                (f.layers, f.passes, f.transient_peak_bytes),
                "{what}: I-L6a không đổi theo pool"
            );
        }
    }
}

/// Chuỗi bị cắt theo ngân sách mà phần đầu được giữ không sinh glyph vẫn là chữ cho quyết định cull (Codex layerb4-r4
/// mục 3): 64 ký tự xuống dòng rồi 16 "W" cỡ 8 dp, đích 16 × 16 dp, ngân sách CPU = ảnh trả về + 4 quad. Lượt biên cắt
/// theo hạn ngân sách (`(1.024 + 256) / 64` = 20 ký tự), đường vẽ theo chỗ còn lại (khoảng 4): cả hai trong phần xuống
/// dòng, nên phần đầu không có glyph. Vẽ thẳng ghi phần bị cắt vào `over_budget` và khung `Error::Budget`; lớp chỉ chứa
/// chuỗi đó không được cull ở L3 (trước khi đường vẽ chạy): lớp `o = 1` làm phẳng (L4) và bỏ đúng chừng ấy ký tự như
/// vẽ thẳng; lớp `o = 0,5` dựng (mực rỗng, L6, chẩn đoán của lần dựng giữ) và cũng `Error::Budget`.
#[test]
fn layer_text_cut_glyphless_prefix_not_culled() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (16.0, 16.0);
    let content = || {
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(0.0, 0.0),
            format!("{}{}", "\n".repeat(64), "W".repeat(16)),
            Color::BLACK,
            TextStyle::new(8.0),
        ));
        list
    };
    // Khởi động: nạp font/pipeline trước khi đặt ngân sách nhỏ.
    rig.draw(&DisplayList::new(), size, 1.0, Color::WHITE);
    rig.r
        .set_budget(ResourceBudget::new(u64::MAX, 16 * 16 * 4 + 4 * 64));
    let over = |rig: &Rig| rig.r.resource_stats().diagnostics.over_budget;
    let before = over(&rig);
    let (result, _) = rig.try_draw(&content(), size, 1.0, Color::WHITE);
    let direct = over(&rig) - before;
    assert!(
        matches!(result, Err(Error::Budget(_))) && direct > 0,
        "vẽ thẳng: over_budget += {direct}, {:?}",
        result.map(|_| ())
    );
    for (o, row) in [(1.0f32, LayerRow::L4), (0.5, LayerRow::L6)] {
        let what = format!("lớp o = {o}");
        let mut list = DisplayList::new();
        list.push_layer(layer(content(), o));
        let before = over(&rig);
        let (result, _) = rig.try_draw(&list, size, 1.0, Color::WHITE);
        let dropped = over(&rig) - before;
        println!(
            "MEASURED layer text glyphless prefix {what}: rows={:?} over_budget+={dropped} (vẽ thẳng {direct})",
            layer_hooks::records()
                .iter()
                .map(|r| r.row)
                .collect::<Vec<_>>()
        );
        assert_eq!(only_record(&what).row, row, "{what}: không cull ở L3");
        assert!(
            matches!(result, Err(Error::Budget(_))),
            "{what}: {:?}",
            result.map(|_| ())
        );
        if row == LayerRow::L4 {
            assert_eq!(dropped, direct, "{what}: over_budget như vẽ thẳng");
        } else {
            assert!(dropped >= direct, "{what}: over_budget += {dropped}");
        }
    }
}

/// Chuỗi không glyph vừa hạn ngân sách nhưng vượt chỗ còn lại lúc vẽ (Codex layerb4-r5 mục 1): lá chữ "WWWW" TRƯỚC lớp
/// tiêu thụ chỗ, rồi lớp chỉ chứa 6 ký tự xuống dòng (không glyph), cỡ 8 dp, đích 16 × 16 dp, ngân sách CPU = ảnh trả
/// về + 8 quad. Lượt biên không cắt chuỗi (hạn `(1.024 + 512) / 64` = 24 ký tự); đường vẽ cắt theo chỗ còn lại sau
/// "WWWW". Vẽ thẳng (cùng list, chuỗi ngoài lớp) ghi `over_budget` và trả `Error::Budget`; "WWWW" hay chuỗi đó một mình
/// thì không (phần thiếu do lá trước tiêu thụ). Văn bản không rỗng là chữ cho cull L3 (quyết định PM, fix5): lớp `o = 1`
/// làm phẳng (L4) với cùng kết quả và cùng `over_budget` như vẽ thẳng; lớp `o = 0,5` dựng (mực rỗng, L6), cũng
/// `Error::Budget`.
#[test]
fn layer_glyphless_text_past_room_matches_direct() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    let size = (16.0, 16.0);
    let lead = || {
        TextPrimitive::new(
            Point::new(0.0, 0.0),
            "WWWW",
            Color::BLACK,
            TextStyle::new(8.0),
        )
    };
    let blank = || {
        TextPrimitive::new(
            Point::new(0.0, 8.0),
            "\n".repeat(6),
            Color::BLACK,
            TextStyle::new(8.0),
        )
    };
    // Khởi động: nạp font/pipeline trước khi đặt ngân sách nhỏ.
    rig.draw(&DisplayList::new(), size, 1.0, Color::WHITE);
    rig.r
        .set_budget(ResourceBudget::new(u64::MAX, 16 * 16 * 4 + 8 * 64));
    // (khung báo `Error::Budget`, `over_budget` tăng thêm)
    let frame = |rig: &mut Rig, list: &DisplayList| {
        let before = rig.r.resource_stats().diagnostics.over_budget;
        let (result, _) = rig.try_draw(list, size, 1.0, Color::WHITE);
        let budget = match result {
            Ok(_) => false,
            Err(Error::Budget(_)) => true,
            Err(e) => panic!("khung {}: {e}", rig.frame),
        };
        (
            budget,
            rig.r.resource_stats().diagnostics.over_budget - before,
        )
    };
    let mut alone = DisplayList::new();
    alone.push_text(lead());
    assert_eq!(frame(&mut rig, &alone), (false, 0), "\"WWWW\" một mình");
    let mut alone = DisplayList::new();
    alone.push_text(blank());
    assert_eq!(frame(&mut rig, &alone), (false, 0), "dòng trống một mình");
    let mut direct = DisplayList::new();
    direct.push_text(lead());
    direct.push_text(blank());
    let direct = frame(&mut rig, &direct);
    assert!(direct.0 && direct.1 > 0, "vẽ thẳng: {direct:?}");
    for (o, row) in [(1.0f32, LayerRow::L4), (0.5, LayerRow::L6)] {
        let what = format!("lớp o = {o}");
        let mut content = DisplayList::new();
        content.push_text(blank());
        let mut list = DisplayList::new();
        list.push_text(lead());
        list.push_layer(layer(content, o));
        let got = frame(&mut rig, &list);
        println!(
            "MEASURED layer glyphless text past room {what}: rows={:?} (Error::Budget, over_budget+=) = {got:?} (vẽ \
             thẳng {direct:?})",
            layer_hooks::records()
                .iter()
                .map(|r| r.row)
                .collect::<Vec<_>>()
        );
        assert_eq!(only_record(&what).row, row, "{what}: không cull ở L3");
        if row == LayerRow::L4 {
            assert_eq!(got, direct, "{what}: kết quả như vẽ thẳng");
        } else {
            assert!(got.0 && got.1 >= direct.1, "{what}: {got:?}");
        }
    }
}

// ------------------------------------------------------- chữ dài trong lớp dưới ngân sách nhỏ (Codex r3, mục chặn)

/// Chữ dài trong lớp dưới ngân sách nhỏ (như `a_million_glyphs_over_a_small_budget_never_allocate_past_it` ở
/// `tests/budget_peak.rs`): 1.000.000 ký tự "W" cỡ 8 dp tại gốc, ngân sách GPU 16 MiB / CPU 8 MiB, đích 64x64 dp; vẽ
/// thẳng (không lớp) rồi trong lớp `o = 1` và `o = 0,5`. Lượt tính biên của lớp phải cắt chuỗi theo ngân sách TRƯỚC khi
/// dàn, như đường vẽ chữ (`gpu/text_render.rs`), không dàn cả chuỗi:
/// - (i) tất định: chuỗi dài nhất được dàn trong khung có lớp không quá `cap` = 8 MiB / `BYTES_PER_QUAD` ký tự (mỗi
///   ký tự tối đa một instance, nên không ký tự nào sau ký tự thứ `cap` vừa ngân sách CPU). Lượt biên dàn cả chuỗi
///   thì là 1.000.000;
/// - (ii) khung báo `Error::Budget` như vẽ thẳng;
/// - (iii) A/B với vẽ thẳng: lớp `o = 1` bỏ đúng chừng ấy ký tự/glyph (`over_budget`), tức vẽ cùng phần đầu của chuỗi.
///   Khung cắt chữ luôn trả `Error::Budget` không kèm ảnh (`offscreen_result`), nên so bộ đếm thay cho ảnh.
///
/// Không đo RAM đỉnh (bỏ ở layerb4-fix5): (i) đo đúng nguyên nhân (độ dài chuỗi được dàn), không phụ thuộc môi trường.
#[test]
fn layer_long_text_small_budget_cut_before_layout() {
    let _watchdog = crate::gpu::test_watchdog();
    let _hooks = Hooks::new();
    let Some(mut rig) = Rig::new() else {
        return;
    };
    const MIB: u64 = 1 << 20;
    let size = (64.0, 64.0);
    let (gpu_mib, cpu_mib) = (16, 8);
    let cap = usize::try_from(cpu_mib * MIB).expect("usize") / crate::resource::BYTES_PER_QUAD;
    let content = || {
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(0.0, 0.0),
            "W".repeat(1_000_000),
            Color::BLACK,
            TextStyle::new(8.0),
        ));
        list
    };
    // Khởi động: nạp font/pipeline trước khi đặt ngân sách nhỏ.
    rig.draw(&DisplayList::new(), size, 1.0, Color::WHITE);
    rig.r
        .set_budget(ResourceBudget::new(gpu_mib * MIB, cpu_mib * MIB));
    let over = |rig: &Rig| rig.r.resource_stats().diagnostics.over_budget;
    // A: cùng chữ vẽ thẳng.
    let before = over(&rig);
    crate::text::take_longest_shaped();
    let (result, _) = rig.try_draw(&content(), size, 1.0, Color::WHITE);
    let direct_longest = crate::text::take_longest_shaped();
    let direct_dropped = over(&rig) - before;
    assert!(
        matches!(result, Err(Error::Budget(_))),
        "vẽ thẳng: {:?}",
        result.map(|_| ())
    );
    // Khác 0: móc đo thật sự thấy lượt dàn, nên hai giới hạn trên có nghĩa.
    assert!(
        (1..=cap).contains(&direct_longest),
        "vẽ thẳng dàn {direct_longest} byte"
    );
    // B: trong lớp.
    for (o, flattened) in [(1.0f32, true), (0.5, false)] {
        let what = format!("lớp o = {o}");
        let mut list = DisplayList::new();
        list.push_layer(layer(content(), o));
        let before = over(&rig);
        crate::text::take_longest_shaped();
        let (result, _) = rig.try_draw(&list, size, 1.0, Color::WHITE);
        let longest = crate::text::take_longest_shaped();
        let dropped = over(&rig) - before;
        let rows: Vec<LayerRow> = layer_hooks::records().iter().map(|r| r.row).collect();
        println!(
            "MEASURED layer long text {what}: rows={rows:?} longest_shaped={longest} (cap {cap}, vẽ thẳng \
             {direct_longest}) over_budget+={dropped} (vẽ thẳng {direct_dropped})"
        );
        assert!(
            (1..=cap).contains(&longest),
            "{what}: khung dàn chuỗi {longest} byte, ngoài 1..={cap} ký tự vừa ngân sách CPU {cpu_mib} MiB"
        );
        assert!(
            matches!(result, Err(Error::Budget(_))),
            "{what}: {:?}",
            result.map(|_| ())
        );
        if flattened {
            assert_eq!(dropped, direct_dropped, "{what}: over_budget khác vẽ thẳng");
        }
    }
}
