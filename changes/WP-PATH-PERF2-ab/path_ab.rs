//! Bộ điều khiển A/B của WP-PATH-PERF2 (6.2, S-Q10 ở 8.2 của `changes/WP-PATH-PERF2.md`): vẽ cùng cảnh, cùng kịch bản năm
//! khung ở hai cây, ghi PNG và một dòng JSON mỗi khung. `prepare_ab.sh` chép tệp này, giống từng byte, vào hai cây đo NGOÀI
//! repo thành `src/offscreen/path_ab.rs`; phần khác nhau giữa các cây nằm ở `hooks`. Không khẳng định gì về ảnh: phép so
//! là của `compare.py`.
//!
//! Bốn test, đều `#[ignore]` (`run_ab.sh` gọi đích danh):
//! - `path_ab_run`: mọi cảnh, ghi vào `MACON_PATH_AB_OUT`;
//! - `path_ab_list`: in chỉ số 50 ca gradient của S-Q10 (CPU, không GPU);
//! - `path_ab_register`: in `H`, `D` của 53 cảnh S-Q10 và hai ca sát ngân sách (chạy ở cây B);
//! - `path_ab_sweep`: quét S-Q10 với `H`, `D` đọc từ `MACON_PATH_AB_LEVELS`, ghi vào `MACON_PATH_AB_OUT`.

mod hooks;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use super::path_tests::{BACKGROUND, GOLDEN_SIZE, ab_scenes, golden_list, rect_path};
use super::*;
use crate::display_list::{
    ClipGroup, ClipShape, PathPrimitive, Primitive, RectPrimitive, TextPrimitive,
};
use crate::geometry::{Point, Rect};
use crate::graphics::effect::BoxShadow;
use crate::graphics::golden_cpu::{self, PATH_CELL, PATH_COLS, PATH_INK};
use crate::graphics::gradient::{GradientStop, LinearGradient, Spread};
use crate::graphics::path::{
    FillRule, LineCap, LineJoin, Path, PathBuilder, PathStyle, StrokeStyle,
};
use crate::graphics::path_ref;
use crate::memory::MemoryPressure;
use crate::text::TextStyle;

#[allow(dead_code)]
#[path = "../../examples/frame_report/path_fixtures.rs"]
mod fixtures;

const BIG: Size = Size::new(fixtures::TARGET_W, fixtures::TARGET_H);
const SMALL: Size = Size::new(64.0, 64.0);
const OFF: &[Msaa] = &[Msaa::Off];
const BOTH: &[Msaa] = &[Msaa::Off, Msaa::X4];
const ALL: &[Msaa] = &[Msaa::Off, Msaa::X4, Msaa::Auto];

fn list_of(items: impl IntoIterator<Item = Primitive>) -> DisplayList {
    let mut list = DisplayList::new();
    for p in items {
        list.push(p);
    }
    list
}

fn clip(rect: Rect, content: DisplayList) -> Primitive {
    Primitive::Clip(ClipGroup::new(ClipShape::Rect(rect), content).expect("clip"))
}

fn area(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

fn fill(path: Path, color: Color) -> PathPrimitive {
    PathPrimitive::fill(path, FillRule::NonZero, color)
}

/// Ngân sách khung riêng của một ca "sát ngân sách": byte ngoài `8·V + 4·I + 36` của path đầu.
type Tight = Option<u64>;

struct Scene {
    name: String,
    size: Size,
    scales: Vec<f32>,
    modes: &'static [Msaa],
    /// List của khung `k` (từ 0).
    list: Box<dyn Fn(usize) -> DisplayList>,
    /// `(path_batches_expected, non_path_batches)`; `None`: không đăng ký.
    batches: Option<(u64, u64)>,
    /// Số path sai mà mọi cây phải bỏ ở mỗi khung (bộ sinh b7 có chủ ý sinh chúng).
    invalid: u64,
    tight: Tight,
}

impl Scene {
    fn still(
        name: impl Into<String>,
        size: Size,
        modes: &'static [Msaa],
        list: DisplayList,
    ) -> Self {
        Self {
            name: name.into(),
            size,
            scales: vec![1.0],
            modes,
            list: Box::new(move |_| list.clone()),
            batches: None,
            invalid: 0,
            tight: None,
        }
    }

    fn batches(mut self, path: u64, other: u64) -> Self {
        self.batches = Some((path, other));
        self
    }
}

/// Sáu ô của `path_ref::paint_cells` (golden #9–#11), như `gradient_path_matches_the_reference` dựng.
fn paint_paths() -> Vec<PathPrimitive> {
    let build = |cell: path_ref::PaintCell| {
        let p = match cell.style {
            PathStyle::Fill(rule) => PathPrimitive::fill(cell.path, rule, cell.color),
            PathStyle::Stroke(stroke) => PathPrimitive::stroke(cell.path, stroke, cell.color),
        }
        .with_offset(cell.offset);
        match cell.paint {
            Some(paint) => p.with_paint(paint),
            None => p,
        }
    };
    path_ref::paint_cells().into_iter().map(build).collect()
}

/// Một đường con: các điểm (dp trong ô), khép kín hay không.
type Sub<'a> = (&'a [[f32; 2]], bool);

fn in_cell(cell: usize, [x, y]: [f32; 2]) -> Point {
    Point::new(
        (cell % PATH_COLS) as f32 * PATH_CELL + x,
        (cell / PATH_COLS) as f32 * PATH_CELL + y,
    )
}

fn polylines(cell: usize, subs: &[Sub]) -> Path {
    let mut b = PathBuilder::new();
    for (points, closed) in subs {
        b.move_to(in_cell(cell, points[0]));
        for p in &points[1..] {
            b.line_to(in_cell(cell, *p));
        }
        if *closed {
            b.close();
        }
    }
    b.finish().expect("path")
}

fn stroke(width: f32, join: LineJoin, cap: LineCap) -> StrokeStyle {
    let style = StrokeStyle::new(width).expect("style");
    style.with_join(join).with_cap(cap)
}

/// Hình của golden #12 (`path_ref::alpha_cells`, vốn chỉ trả ảnh tham chiếu): mực alpha 0,5, tô có lỗ, nét tự cắt.
fn alpha_list() -> DisplayList {
    let ink = Color::new(PATH_INK.r, PATH_INK.g, PATH_INK.b, 0.5);
    let star: Vec<[f32; 2]> = (0..5)
        .map(|step| {
            let turn = (step * 2 % 5) as f32 * std::f32::consts::TAU / 5.0;
            let angle = turn - std::f32::consts::FRAC_PI_2;
            [20.0 + 16.0 * angle.cos(), 20.0 + 16.0 * angle.sin()]
        })
        .collect();
    let outer: &[[f32; 2]] = &[[6.0, 6.0], [34.0, 6.0], [34.0, 34.0], [6.0, 34.0]];
    let inner: &[[f32; 2]] = &[[14.0, 14.0], [26.0, 14.0], [26.0, 26.0], [14.0, 26.0]];
    let hole: &[[f32; 2]] = &[[14.0, 14.0], [14.0, 26.0], [26.0, 26.0], [26.0, 14.0]];
    let crossing: &[[f32; 2]] = &[[6.0, 32.0], [34.0, 8.0], [34.0, 32.0], [6.0, 8.0]];
    let mut b = PathBuilder::new();
    let p = |x, y| in_cell(5, [x, y]);
    b.move_to(p(6.0, 32.0))
        .cubic_to(p(50.0, -4.0), p(-10.0, -4.0), p(34.0, 32.0));
    let looped = b.finish().expect("path");
    let miter = stroke(4.0, LineJoin::Miter, LineCap::Butt);
    let round = |width| stroke(width, LineJoin::Round, LineCap::Round);
    let paths = [
        PathPrimitive::fill(polylines(0, &[(&star, true)]), FillRule::EvenOdd, ink),
        fill(polylines(1, &[(outer, true), (hole, true)]), ink),
        fill(polylines(2, &[(outer, true), (inner, true)]), ink),
        PathPrimitive::stroke(polylines(3, &[(crossing, false)]), miter, ink),
        PathPrimitive::stroke(polylines(4, &[(crossing, false)]), round(4.0), ink),
        PathPrimitive::stroke(looped, round(3.0), ink),
    ];
    list_of(paths.map(Primitive::Path))
}

/// Hình của golden #13 (`path_ref::extreme_cells`): nhỏ hơn 1 px, nét 0,25 px, đoạn dài 0, điểm lặp, đường con một điểm,
/// toạ độ lẻ 1/3 px.
fn extreme_list() -> DisplayList {
    let offsets = [0.0, 0.3, 0.55, 0.8];
    let mut tiny: Vec<Vec<[f32; 2]>> = Vec::new();
    for (j, s) in [0.25, 0.5, 0.75, 0.95].into_iter().enumerate() {
        for (i, lift) in offsets.into_iter().enumerate() {
            let (x, y) = (
                5.0 + 8.0 * i as f32 + offsets[j],
                5.0 + 8.0 * j as f32 + lift,
            );
            let mut points = vec![[x, y], [x + s, y]];
            if i % 2 == 0 {
                points.push([x + s, y + s]);
            }
            points.push([x, y + s]);
            tiny.push(points);
        }
    }
    let tiny: Vec<Sub> = tiny.iter().map(|p| (p.as_slice(), true)).collect();
    let mut b = PathBuilder::new();
    let p = |x, y| in_cell(1, [x, y]);
    b.move_to(p(4.0, 6.5)).line_to(p(36.0, 6.5));
    b.move_to(p(6.5, 10.0)).line_to(p(6.5, 36.0));
    b.move_to(p(10.0, 12.0)).line_to(p(36.0, 30.0));
    b.move_to(p(10.0, 34.0)).line_to(p(36.0, 30.5));
    b.move_to(p(10.0, 16.0))
        .quad_to(p(24.0, 40.0), p(36.0, 14.0));
    let hairlines = b.finish().expect("path");
    let dots = |cap, x0: f32| {
        let y = 20.0 + x0 / 2.0;
        let path = polylines(
            2,
            &[
                (&[[x0, 8.0], [x0, 8.0]], false),
                (&[[x0 + 8.0, 8.0], [x0 + 8.0, 8.0], [x0 + 8.0, 8.0]], false),
                (
                    &[[x0, y], [x0 + 8.0, y], [x0 + 8.0, y], [x0 + 14.0, 34.0]],
                    false,
                ),
            ],
        );
        PathPrimitive::stroke(path, stroke(3.0, LineJoin::Round, cap), PATH_INK)
    };
    let repeated: &[[f32; 2]] = &[
        [4.0, 4.0],
        [4.0, 4.0],
        [36.0, 4.0],
        [36.0, 4.0],
        [30.0, 20.0],
        [18.0, 14.0],
        [18.0, 14.0],
        [4.0, 20.0],
    ];
    let zigzag: &[[f32; 2]] = &[
        [4.0, 36.0],
        [14.0, 26.0],
        [14.0, 26.0],
        [14.0, 26.0],
        [24.0, 36.0],
        [36.0, 26.0],
        [36.0, 26.0],
    ];
    let lone_fill: &[Sub] = &[
        (&[[4.0, 4.0]], false),
        (&[[6.0, 6.0], [18.0, 6.0], [12.0, 18.0]], true),
        (&[[22.0, 4.0]], false),
        (&[[24.0, 6.0], [36.0, 6.0], [30.0, 18.0]], true),
        (&[[20.0, 20.0]], false),
        (&[[6.0, 24.0], [18.0, 24.0], [12.0, 36.0]], true),
        (&[[30.0, 30.0]], false),
    ];
    let lone_stroke: &[Sub] = &[
        (&[[22.0, 24.0]], false),
        (&[[24.0, 26.0], [36.0, 26.0]], false),
        (&[[26.0, 36.0]], false),
        (&[[24.0, 30.0], [36.0, 34.0]], false),
    ];
    let t = |v: f32, k: f32| v + k / 3.0;
    let thirds: &[[f32; 2]] = &[
        [t(4.0, 1.0), t(4.0, 2.0)],
        [t(22.0, 2.0), t(6.0, 1.0)],
        [t(20.0, 1.0), t(22.0, 1.0)],
        [t(6.0, 2.0), t(20.0, 2.0)],
    ];
    let thirds_open: &[[f32; 2]] = &[
        [t(24.0, 1.0), t(26.0, 2.0)],
        [t(36.0, 2.0), t(30.0, 1.0)],
        [t(26.0, 2.0), t(36.0, 1.0)],
    ];
    let line =
        |path, width, join, cap| PathPrimitive::stroke(path, stroke(width, join, cap), PATH_INK);
    let (miter, butt) = (LineJoin::Miter, LineCap::Butt);
    let paths = [
        fill(polylines(0, &tiny), PATH_INK),
        line(hairlines, 0.25, miter, butt),
        dots(LineCap::Round, 0.0),
        dots(LineCap::Square, 20.0),
        fill(polylines(3, &[(repeated, true)]), PATH_INK),
        line(polylines(3, &[(zigzag, false)]), 2.0, LineJoin::Bevel, butt),
        fill(polylines(4, lone_fill), PATH_INK),
        line(
            polylines(4, lone_stroke),
            1.5,
            LineJoin::Round,
            LineCap::Round,
        ),
        fill(polylines(5, &[(thirds, true)]), PATH_INK),
        line(polylines(5, &[(thirds_open, false)]), 1.0, miter, butt),
    ];
    list_of(paths.map(Primitive::Path))
}

/// H5: hai path cùng clip, xen giữa một primitive không sinh lượt vẽ; `main` gộp hai path thành một lượt.
fn between_two_paths(middle: Primitive) -> DisplayList {
    let square = |x| Primitive::Path(fill(rect_path(x, 4.5, x + 20.0, 40.25), PATH_INK));
    list_of([square(4.25), middle, square(30.5)])
}

fn quad(color: Color) -> PathPrimitive {
    fill(rect_path(4.0, 4.0, 28.0, 28.0), color)
}

fn solid_rect(x: f32) -> RectPrimitive {
    RectPrimitive::new(area(x, 36.0, 20.0, 20.0), Color::rgb(0.2, 0.7, 0.3))
}

/// Ca `gradient_then_rect` của A.7: path hình chữ nhật tô gradient bốn stop, rồi một hình màu đặc.
fn gradient_then_rect() -> Vec<Primitive> {
    let stops = (0..4)
        .map(|k| GradientStop::new(k as f32 / 3.0, Color::rgb(0.3 * k as f32, 0.4, 0.8)))
        .collect();
    let (from, to) = (Point::new(4.0, 4.0), Point::new(28.0, 28.0));
    let paint = LinearGradient::new(from, to, stops, Spread::Clamp).expect("gradient");
    vec![
        Primitive::Path(quad(PATH_INK).with_paint(paint)),
        Primitive::Rect(solid_rect(4.0)),
    ]
}

/// Ca `shadow_then_rect` của A.7: path màu đặc, hình có một bóng, hình màu đặc.
fn shadow_then_rect() -> Vec<Primitive> {
    let shadow = BoxShadow::new(Point::new(1.0, 2.0), 2.0, Color::new(0.0, 0.0, 0.0, 0.5));
    vec![
        Primitive::Path(quad(PATH_INK)),
        Primitive::Rect(solid_rect(4.0).with_shadow(shadow)),
        Primitive::Rect(solid_rect(36.0)),
    ]
}

fn big_scenes() -> Vec<Scene> {
    let mut out = Vec::new();
    for (name, list, _, _) in fixtures::hit_scenes().expect("fixtures") {
        if name == "H1" {
            let mut mixed = DisplayList::new();
            for (k, p) in list.iter().enumerate() {
                if k > 0 {
                    let c = fixtures::cell(k - 1);
                    let dot = area(c.x, c.y, 1.0, 1.0);
                    mixed.push_rect(RectPrimitive::new(dot, fixtures::colour(k - 1)));
                }
                mixed.push(p.clone());
            }
            out.push(Scene::still("H4", BIG, ALL, mixed).batches(100, 99));
        }
        if name == "H2" {
            let mut tight = Scene::still("lone_between", BIG, OFF, list.clone());
            tight.tight = Some(0);
            out.push(tight);
        }
        if name == "H3" {
            let chart = list.clone();
            let mut s1 = Scene::still("S1", BIG, ALL, DisplayList::new()).batches(1, 0);
            s1.list = Box::new(move |k| {
                let shifted = chart.iter().map(|p| match p {
                    Primitive::Path(p) => {
                        Primitive::Path(p.clone().with_offset(Point::new(k as f32, 0.0)))
                    }
                    other => other.clone(),
                });
                list_of(shifted)
            });
            out.push(s1);
        }
        out.push(Scene::still(name, BIG, ALL, list).batches(1, 0));
    }
    out
}

fn scenes() -> Vec<Scene> {
    let mut out = big_scenes();
    let mut golden = Scene::still("golden", GOLDEN_SIZE, ALL, golden_list());
    golden.scales = golden_cpu::SCALES.iter().map(|(s, _)| *s).collect();
    out.push(golden);
    let paints = list_of(paint_paths().into_iter().map(Primitive::Path));
    let mut paint = Scene::still("paint", GOLDEN_SIZE, ALL, paints);
    paint.scales = vec![1.0, 2.0];
    out.push(paint);
    out.push(Scene::still("alpha", GOLDEN_SIZE, ALL, alpha_list()));
    out.push(Scene::still("extreme", GOLDEN_SIZE, ALL, extreme_list()));
    for (scale_index, scale) in [(0, 1.0), (3, 2.0)] {
        assert_eq!(golden_cpu::SCALES[scale_index].0, scale);
        for first in ab_scenes::random_batches() {
            let (list, invalid) = ab_scenes::random_batch(scale_index, first);
            let mut s = Scene::still(
                format!("rand-{first:03}"),
                ab_scenes::RANDOM_SIZE,
                BOTH,
                list,
            );
            s.scales = vec![scale];
            s.invalid = invalid;
            out.push(s);
        }
    }
    let (left, right) = (area(0.0, 0.0, 16.0, 64.0), area(40.0, 0.0, 16.0, 64.0));
    let outside = Primitive::Path(fill(rect_path(42.0, 8.0, 54.0, 20.0), PATH_INK));
    let empty = TextPrimitive::new(Point::new(8.0, 8.0), "", PATH_INK, TextStyle::new(12.0));
    let inside = list_of([Primitive::Rect(solid_rect(4.0))]);
    for (name, middle) in [
        ("H5-culled", clip(left, list_of([outside]))),
        ("H5-text", Primitive::Text(empty)),
        ("H5-clip", clip(left, list_of([clip(right, inside)]))),
    ] {
        out.push(Scene::still(name, SMALL, ALL, between_two_paths(middle)).batches(1, 0));
    }
    for (name, list, extra) in [
        ("gradient_then_rect", gradient_then_rect(), 96 + 2),
        ("shadow_then_rect", shadow_then_rect(), 64 + 96 + 2),
    ] {
        let mut s = Scene::still(name, SMALL, OFF, list_of(list));
        s.tight = Some(extra);
        out.push(s);
    }
    out
}

/// Mọi trường của `Diagnostics` theo tên, đọc từ `Debug`: trường mà một bước sau thêm cũng tự vào JSON.
fn counters(d: &crate::Diagnostics) -> BTreeMap<String, u64> {
    let text = format!("{d:?}");
    let body = text.split_once('{').expect("Debug").1;
    body.trim_end_matches('}')
        .split(',')
        .map(|item| {
            let (name, value) = item.split_once(':').expect("trường");
            (name.trim().into(), value.trim().parse().expect("số"))
        })
        .collect()
}

fn open(msaa: Msaa) -> OffscreenRenderer {
    let config = OffscreenConfig::new()
        .with_prefer_software(true)
        .with_msaa(msaa);
    OffscreenRenderer::new(config).expect("cần adapter phần mềm")
}

fn outcome<T>(result: &Result<T, Error>) -> String {
    match result {
        Ok(_) => "ok".into(),
        Err(e) => {
            let text = format!("{e:?}");
            text.split('(').next().unwrap_or_default().into()
        }
    }
}

fn dash<T: ToString>(v: Option<T>) -> String {
    v.map_or("null".into(), |v| v.to_string())
}

fn out_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("MACON_PATH_AB_OUT").expect("cần MACON_PATH_AB_OUT"))
}

/// Kịch bản năm khung của một (cảnh, chế độ, scale, ngân sách) trên một bộ vẽ mới. Trả `8·V + 4·I + 36` của khung 1 (có
/// nghĩa khi cảnh có đúng một path).
fn play(
    scene: &Scene,
    msaa: Msaa,
    scale: f32,
    budget: Option<ResourceBudget>,
    text: &mut TextSystem,
    json: &mut String,
) -> u64 {
    let mut r = open(msaa);
    let mut ledger = MemoryLedger::new();
    r.attach_memory(&ledger).expect("gắn sổ");
    let limits = budget.unwrap_or_default();
    r.set_budget(limits);
    let kind = if budget.is_some() { "tight" } else { "full" };
    let mode = format!("{msaa:?}");
    let mut lone = 0;
    for frame in 1..=5 {
        if frame == 4 {
            hooks::evict_resident(&mut r);
        }
        if frame == 5 {
            ledger.set_memory_pressure(MemoryPressure::Hidden);
            r.fit_memory(Instant::now);
            ledger.set_memory_pressure(MemoryPressure::Normal);
        }
        let before = counters(&r.resource_stats().diagnostics);
        let list = (scene.list)(frame - 1);
        let result = r.render(&list, scene.size, scale, BACKGROUND, Some(&mut *text));
        let stats = r.last_frame_stats();
        let held = r.resource_stats();
        if frame == 1 {
            let c = r.gpu.path_counters();
            lone = 8 * c.vertices + 4 * c.indices + 36;
        }
        let deltas: Vec<String> = counters(&held.diagnostics)
            .iter()
            .map(|(name, v)| format!("\"{name}\":{}", v - before[name]))
            .collect();
        let mut image = "null".to_string();
        if let Ok(pixels) = &result {
            let file = format!("{}_{mode}_{scale}_{kind}_{frame}.png", scene.name);
            pixels.write_png(out_dir().join(&file)).expect("ghi PNG");
            image = format!("\"{file}\"");
        }
        writeln!(
            json,
            "{{\"scene\":\"{}\",\"mode\":\"{mode}\",\"scale\":{scale},\"budget\":\"{kind}\",\"frame\":{frame},\
             \"result\":\"{}\",\"diagnostics\":{{{}}},\"batches\":{},\"instance_bytes\":{},\"buffers_created\":{},\
             \"path_batches_expected\":{},\"non_path_batches\":{},\"invalid_paths\":{},\"path_draw_calls\":{},\
             \"resident_len\":{},\"gpu_bytes_held\":{},\"max_gpu_bytes\":{},\"image\":{image}}}",
            scene.name,
            outcome(&result),
            deltas.join(","),
            stats.batches,
            stats.instance_bytes,
            stats.buffers_created,
            dash(scene.batches.map(|b| b.0)),
            dash(scene.batches.map(|b| b.1)),
            scene.invalid,
            dash(hooks::path_draw_calls(&r)),
            dash(hooks::resident_len(&r)),
            held.gpu_bytes_held,
            limits.max_gpu_bytes,
        )
        .expect("chuỗi");
    }
    lone
}

/// Byte ảnh trả về của một đích ở scale 1: phần giữ của ngân sách CPU, như `short_budget_drops_a_path_and_errs`.
fn image_bytes(size: Size) -> u64 {
    size.width as u64 * size.height as u64 * 4
}

fn cpu_budget(bytes: u64) -> ResourceBudget {
    ResourceBudget::new(ResourceBudget::default().max_gpu_bytes, bytes)
}

fn font() -> TextSystem {
    TextSystem::with_font_data(crate::gpu::damage_tests::FONT.to_vec()).expect("font")
}

#[test]
#[ignore = "kit A/B: chạy bằng run_ab.sh"]
fn path_ab_run() {
    let mut text = font();
    let mut json = format!(
        "{{\"meta\":1,\"store_kind\":\"{}\",\"adapter\":\"{}\"}}\n",
        hooks::store_kind(),
        open(Msaa::Off).adapter_name().replace('"', "_")
    );
    for scene in scenes() {
        for &msaa in scene.modes {
            for &scale in &scene.scales {
                let lone = play(&scene, msaa, scale, None, &mut text, &mut json);
                if let Some(extra) = scene.tight {
                    let budget = cpu_budget(image_bytes(scene.size) + lone + extra);
                    play(&scene, msaa, scale, Some(budget), &mut text, &mut json);
                }
            }
        }
    }
    std::fs::write(out_dir().join("run.jsonl"), json).expect("ghi JSON");
}

// ------------------------------------------------------------------------------------------------ S-Q10 (8.2)

/// Một cảnh S-Q10: tên, đích, primitive theo thứ tự vẽ, chuỗi clip ngoài → trong.
type Sweep = (String, Size, Vec<Primitive>, Vec<Rect>);

fn sweep_scenes() -> Vec<Sweep> {
    let mut out: Vec<Sweep> = Vec::new();
    // Ba golden #9, #10, #11 là một cảnh ở `Msaa::Off`, 1x: đăng ký đủ ba dòng như đặc tả đếm (53 cảnh).
    for n in 9..=11 {
        let paths = paint_paths().into_iter().map(Primitive::Path).collect();
        out.push((format!("paint-{n}"), GOLDEN_SIZE, paths, Vec::new()));
    }
    for (index, paths, clips) in ab_scenes::gradient_cases(50) {
        let paths = paths.into_iter().map(Primitive::Path).collect();
        out.push((
            format!("rand-{index}"),
            ab_scenes::RANDOM_SIZE,
            paths,
            clips,
        ));
    }
    out.push((
        "gradient_then_rect".into(),
        SMALL,
        gradient_then_rect(),
        Vec::new(),
    ));
    out.push((
        "shadow_then_rect".into(),
        SMALL,
        shadow_then_rect(),
        Vec::new(),
    ));
    out
}

/// `count` primitive đầu trong chuỗi clip của cảnh.
fn prefix((_, _, items, clips): &Sweep, count: usize) -> DisplayList {
    let list = list_of(items[..count].iter().cloned());
    clips
        .iter()
        .rev()
        .fold(list, |inner, rect| list_of([clip(*rect, inner)]))
}

/// Khung 1 của `list` trên bộ vẽ mới, `Msaa::Off`, 1x: kết quả, số primitive bị bỏ, `effects_skipped`, `instance_bytes`.
fn first_frame(list: &DisplayList, size: Size, budget: ResourceBudget) -> (String, u64, u64, u64) {
    let mut r = open(Msaa::Off);
    r.set_budget(budget);
    let result = r.render(list, size, 1.0, BACKGROUND, None);
    let d = r.resource_stats().diagnostics;
    let dropped = d.paths_dropped
        + d.rects_dropped
        + d.glyphs_dropped
        + d.texts_skipped
        + d.viewports_skipped;
    let bytes = r.last_frame_stats().instance_bytes;
    (outcome(&result), dropped, d.effects_skipped, bytes)
}

#[test]
#[ignore = "kit A/B: chạy bằng run_ab.sh"]
fn path_ab_list() {
    println!();
    for (index, paths, clips) in ab_scenes::gradient_cases(50) {
        println!(
            "SQ10_CASE index={index} paths={} clips={}",
            paths.len(),
            clips.len()
        );
    }
    println!("SQ10_CASES done");
}

#[test]
#[ignore = "kit A/B: chạy bằng run_ab.sh"]
fn path_ab_register() {
    println!();
    for scene in &sweep_scenes() {
        let all = prefix(scene, scene.2.len());
        let (result, _, skipped, bytes) = first_frame(&all, scene.1, ResourceBudget::default());
        assert_eq!((result.as_str(), skipped), ("ok", 0), "{}", scene.0);
        println!(
            "SQ10_LEVEL scene={} h={} d={bytes}",
            scene.0,
            image_bytes(scene.1)
        );
    }
    println!("SQ10_LEVELS done");
}

/// Mỗi (cảnh, mức): kết cục của từng primitive là hiệu số bị bỏ giữa hai tiền tố liền nhau, mỗi tiền tố một bộ vẽ mới.
#[test]
#[ignore = "kit A/B: chạy bằng run_ab.sh"]
fn path_ab_sweep() {
    let levels = std::env::var_os("MACON_PATH_AB_LEVELS").expect("cần MACON_PATH_AB_LEVELS");
    let levels = std::fs::read_to_string(levels).expect("đọc mức");
    let mut json = String::new();
    for scene in &sweep_scenes() {
        let head = format!("SQ10_LEVEL scene={} h=", scene.0);
        let line = levels.lines().find_map(|l| l.strip_prefix(&head));
        let (h, d) = line
            .and_then(|l| l.split_once(" d="))
            .expect("cảnh chưa đăng ký mức");
        let (h, d): (u64, u64) = (h.parse().expect("h"), d.parse().expect("d"));
        let mut budgets: Vec<u64> = (0..128).map(|k| h + k * d / 127).collect();
        budgets.dedup();
        for bytes in budgets {
            let mut drops = vec![0];
            let mut last = (String::new(), 0, 0, 0);
            for count in 1..=scene.2.len() {
                last = first_frame(&prefix(scene, count), scene.1, cpu_budget(bytes));
                drops.push(last.1);
            }
            let each: Vec<String> = drops
                .windows(2)
                .map(|w| (w[1] as i64 - w[0] as i64).to_string())
                .collect();
            writeln!(
                json,
                "{{\"scene\":\"{}\",\"budget\":{bytes},\"result\":\"{}\",\"dropped\":[{}],\"total\":{},\
                 \"effects_skipped\":{}}}",
                scene.0,
                last.0,
                each.join(","),
                last.1,
                last.2
            )
            .expect("chuỗi");
        }
    }
    std::fs::write(out_dir().join("sweep.jsonl"), json).expect("ghi JSON");
}
