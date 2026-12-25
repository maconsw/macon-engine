//! Test CPU của WP-LAYER b3 (6.4 CPU, 3.5, 3.6, 2.3): cây target hậu tố của kế hoạch khung so với một mô hình độc lập,
//! lượt biên so với mực của từng lá, và số đo lượt biên trên S20.
//!
//! - `plan_tree_matches_model`: 10.000 cây lớp ngẫu nhiên (độ sâu lớp ≤ 8, ≤ 24 lớp, xen `Clip` chữ nhật và bo góc, `Segment`,
//!   `Viewport`, opacity gồm 0 và 1, hình gồm rect lưới, lệch lưới và bo góc). **Bộ dựng** đi list bằng các hàm của
//!   engine (`content_bounds` với `Nesting::Full`, `layer_shape_box`, `decide`, `FramePlan::tree`,
//!   `FramePlan::validate`) như bộ vẽ V1 sẽ làm khi lồng vẽ được (b6; b4 vẽ một tầng); **mô hình** viết riêng, không gọi `FramePlan`, `Lifetimes`, `content_bounds` hay `decide`, tính trực tiếp
//!   từ list: dãy target hậu tố (loại, cỡ), số pass, đỉnh byte (đời sống từ pass ghi tới pass đọc của cha) và phân
//!   hoạch đếm 3.13. Bộ dựng và mô hình chỉ chung **dữ kiện** của list: mực tràn biên được mô phỏng bằng số pixel
//!   `ext` mã hoá trong kênh lục của màu rect (như chữ có mực ngoài ước lượng, để đi D-L L9/L10), và từ chối ngân sách
//!   ở lần kiểm (i) hoặc (iii)/(iv) mã hoá trong `CacheHint` (WP-LAYER chỉ lưu gợi ý, chưa dùng). Test không có pool
//!   thật nên không nói gì về `targets_created` (I-L6b).
//! - `content_bounds_contains_ink`: mực của từng lá (độ phủ của hình, quad bóng ngoài, đỉnh lưới path, quad glyph
//!   đã rasterize bằng phông của repo, quad viewport), cắt theo clip của lá, nằm trong `E_p` (lá đã chứng minh) hoặc
//!   `E_t` (chữ); cờ chữ đúng; list chỉ có hình và viewport cho biên bằng đúng hộp bao của mực. Mỗi ca chạy hai quy
//!   tắc lồng: V1 đầy đủ (`Nesting::Full`) và quy tắc của bộ vẽ b4 (`DRAW_NESTING`, một tầng: oracle không vẽ viewport
//!   hay lớp lồng, nên biên chặt bắt mọi phần biên của nội dung lồng bị bỏ).
//! - `content_bounds_cost_report` (2.3, N-5): đo lượt biên trên S20 (7.2), in µs mỗi lớp và mỗi lá; khẳng định `E` của
//!   mỗi lớp là ô 600 × 450 px và đỉnh của 20 target anh em là 21.600.000 B (N-4, A.2).

use crate::damage::PixelBox;
use crate::display_list::layer::{CacheHint, LayerPrimitive, LayerShape};
use crate::display_list::{
    ClipGroup, ClipShape, DisplayList, MAX_ROUNDED_CLIP_DEPTH, PathPrimitive, Primitive,
    RectPrimitive, SegmentKey, SegmentPrimitive, TextPrimitive, ViewportPrimitive,
};
use crate::geometry::{Color, Point, Rect, Size};
use crate::graphics::effect::BoxShadow;
use crate::graphics::path::{FillRule, PathBuilder, PathStyle, StrokeStyle, offset_pixels};
use crate::text::{Span, TextAlign, TextStyle, TextSystem};

use super::clip::PixelRect;
use super::clip::rounded::clip_px;
use super::layer_bounds::{DRAW_NESTING, Nesting, content_bounds, layer_shape_box};
use super::layer_decide::{Ink, LayerFacts, OpacityClass, Step, decide};
use super::plan::{FramePlan, LayerIndex, NodeKind, PassGroup, PlanEnv, PlanPath, TreeNode};
use super::target::viewport_placement;
use super::targets::book::{
    FramePins, IdlePolicy, PoolBook, Quota, TargetDesc, TargetFormat, TargetKind, TargetUsage,
};
use crate::resource::ledger::EngineCache;

/// Hạn mức không dùng: test không gắn cache cho sổ pool.
struct NoQuota;

impl Quota for NoQuota {
    fn quota(&self) -> u64 {
        0
    }
    fn cache(&self) -> &EngineCache {
        unreachable!("test không gắn cache cho sổ pool")
    }
    fn report(&mut self, _: u64, _: u64) {}
}

/// Định dạng đích: 4 byte mỗi pixel.
const FMT: TargetFormat = TargetFormat::Output { bytes_per_pixel: 4 };
const TRANSPARENT: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.0,
};
/// Cờ từ chối của lớp trong `CacheHint::Retain` (chỉ test): lần kiểm (i), lần kiểm target cuối (iii)/(iv).
const DENY_PRE: u64 = 1;
const DENY_FIN: u64 = 2;

/// PRNG splitmix64, seed cố định.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    /// Bội của 1/4 trong `[lo, hi]` (dp): mọi tích với scale 1; 1,25; 1,5; 2 là chính xác trong `f32`.
    fn quarter(&mut self, lo: i32, hi: i32) -> f32 {
        let steps = (hi - lo) as u64 * 4 + 1;
        lo as f32 + self.below(steps) as f32 / 4.0
    }
}

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
/// Cỡ khung (dp).
const CANVAS: (f32, f32) = (96.0, 64.0);

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}

/// Mực tràn mô phỏng (pixel về bên phải) mã hoá trong kênh lục của màu hình.
fn ext_color(ext: u8) -> Color {
    Color::rgb(0.5, f32::from(ext) / 255.0, 0.5)
}

// ---------------------------------------------------------------------------------------------------------------
// Bộ sinh list ngẫu nhiên.
// ---------------------------------------------------------------------------------------------------------------

/// Trạng thái của bộ sinh cho một cây.
struct Gen<'r> {
    rng: &'r mut Rng,
    layers_left: u32,
    /// Sinh thêm chữ, path và bóng (cho `content_bounds_contains_ink`); cây kế hoạch chỉ có hình, clip, segment,
    /// viewport và lớp.
    rich: bool,
    /// Có sinh mực tràn và cờ từ chối (cây kế hoạch).
    faults: bool,
    /// Số clip bo góc đang bao chỗ sinh (trần `MAX_ROUNDED_CLIP_DEPTH`).
    rounded_above: usize,
    /// Số clip bo góc đã sinh.
    rounded: u32,
}

impl Gen<'_> {
    fn list(&mut self, depth: u32, layer_depth: u32) -> DisplayList {
        let mut list = DisplayList::new();
        let count = 1 + self.rng.below(4);
        for _ in 0..count {
            let pick = self.rng.below(12);
            let nest = depth < 9;
            match pick {
                4 if nest => {
                    let r = self.random_rect(-8, 88, 4, 64);
                    let round = self.rounded_above < MAX_ROUNDED_CLIP_DEPTH && self.rng.chance(50);
                    let shape = if round {
                        // Bán kính 0 và gốc, cỡ bội 0,25 dp: gồm cả hình lệch lưới.
                        ClipShape::rounded_rect(r, self.rng.quarter(0, 16))
                    } else {
                        ClipShape::Rect(r)
                    };
                    self.rounded_above += usize::from(round);
                    self.rounded += u32::from(round);
                    let content = self.list(depth + 1, layer_depth);
                    self.rounded_above -= usize::from(round);
                    list.push_clip(ClipGroup::new(shape, content).expect("clip"));
                }
                5 if nest => {
                    let content = self.list(depth + 1, layer_depth);
                    list.push_segment(SegmentPrimitive::new(SegmentKey(self.rng.next()), content));
                }
                6 if nest => {
                    let r = self.random_rect(-8, 80, 2, 48);
                    let content = self.list(depth + 1, layer_depth);
                    list.push_viewport(ViewportPrimitive::new(r, TRANSPARENT, content));
                }
                7..=9 if nest && self.layers_left > 0 && layer_depth < 8 => {
                    self.layers_left -= 1;
                    let content = self.list(depth + 1, layer_depth + 1);
                    list.push(Primitive::Layer(self.layer(content)));
                }
                10 if self.rich => list.push_text(self.text()),
                11 if self.rich => list.push_path(self.path()),
                _ => list.push_rect(self.rect_leaf()),
            }
        }
        list
    }

    fn random_rect(&mut self, lo: i32, hi: i32, min: i32, max: i32) -> Rect {
        let (x, y) = (self.rng.quarter(lo, hi), self.rng.quarter(lo, hi - 24));
        let (w, h) = (self.rng.quarter(min, max), self.rng.quarter(min, max));
        rect(x, y, w, h)
    }

    fn rect_leaf(&mut self) -> RectPrimitive {
        let ext = if self.faults && self.rng.chance(15) {
            1 + self.rng.below(8) as u8
        } else {
            0
        };
        let mut r = RectPrimitive::new(self.random_rect(-8, 96, 0, 40), ext_color(ext));
        if self.rng.chance(20) {
            r.corner_radius = self.rng.quarter(0, 8);
        }
        if self.rich && self.rng.chance(25) {
            let (dx, dy) = (self.rng.quarter(-4, 4), self.rng.quarter(-4, 4));
            let blur = self.rng.quarter(2, 12);
            let spread = self.rng.quarter(0, 4);
            r = r.with_shadow(BoxShadow::css(dx, dy, blur, spread, Color::BLACK));
        }
        if self.rich && self.rng.chance(10) {
            r = r.with_inner_shadow(BoxShadow::css(1.0, 1.0, 4.0, 0.0, Color::BLACK));
        }
        r
    }

    fn layer(&mut self, content: DisplayList) -> LayerPrimitive {
        let opacity = match self.rng.below(20) {
            0..=2 => 0.0,
            3..=13 => 0.5,
            _ => 1.0,
        };
        let mut layer = LayerPrimitive::new(content)
            .expect("độ sâu lớp trong trần")
            .with_opacity(opacity);
        match self.rng.below(5) {
            0 | 1 => {}
            2 => {
                // Rect lưới: cạnh bội của 4 dp là số nguyên ở mọi scale của test.
                let (x, y) = (
                    4.0 * self.rng.below(22) as f32 - 8.0,
                    4.0 * self.rng.below(14) as f32 - 8.0,
                );
                let (w, h) = (
                    4.0 * (1 + self.rng.below(16)) as f32,
                    4.0 * (1 + self.rng.below(12)) as f32,
                );
                let shape = LayerShape::rounded_rect(rect(x, y, w, h), 0.0).expect("hình");
                layer = layer.with_shape(shape);
            }
            3 => {
                // Lệch lưới: gốc lệch 0,25 dp (0,3125 px ở 1,25x; 0,5 px ở 2x).
                let r = self.random_rect(-8, 88, 4, 64);
                let r = rect(r.origin.x + 0.25, r.origin.y, r.size.width, r.size.height);
                layer = layer.with_shape(LayerShape::rounded_rect(r, 0.0).expect("hình"));
            }
            _ => {
                let r = self.random_rect(-8, 88, 4, 64);
                layer = layer.with_shape(LayerShape::rounded_rect(r, 3.0).expect("hình"));
            }
        }
        if self.faults {
            let mut flags = 0;
            if self.rng.chance(15) {
                flags |= DENY_PRE;
            }
            if self.rng.chance(15) {
                flags |= DENY_FIN;
            }
            if flags != 0 {
                layer = layer.with_cache_hint(CacheHint::Retain(SegmentKey(flags)));
            }
        }
        layer
    }

    fn text(&mut self) -> TextPrimitive {
        const SAMPLES: [&str; 5] = ["Ag", "Lớp 07", "Ặ ễ ỹ Ẫ", "gjpqy ÁỚ", "Đặng Quý"];
        let s = SAMPLES[self.rng.below(SAMPLES.len() as u64) as usize];
        let size = [12.0, 16.0, 24.0][self.rng.below(3) as usize];
        let origin = Point::new(self.rng.quarter(-8, 80), self.rng.quarter(-8, 56));
        let text = TextPrimitive::new(origin, s, Color::BLACK, TextStyle::new(size));
        if self.rng.chance(25) {
            // Span cỡ lớn hơn ở ký tự đầu: em của biên là cỡ lớn nhất.
            let end = s.chars().next().map_or(1, char::len_utf8);
            let span = Span::new(0..end).with_size(size * 2.0);
            return text.with_spans(vec![span]).expect("span");
        }
        text
    }

    fn path(&mut self) -> PathPrimitive {
        let (x, y) = (self.rng.quarter(-8, 80), self.rng.quarter(-8, 56));
        let mut b = PathBuilder::new();
        b.move_to(Point::new(x, y))
            .line_to(Point::new(
                x + self.rng.quarter(1, 30),
                y + self.rng.quarter(0, 10),
            ))
            .quad_to(
                Point::new(x + self.rng.quarter(-10, 30), y + self.rng.quarter(-10, 30)),
                Point::new(x + self.rng.quarter(0, 20), y + self.rng.quarter(1, 25)),
            )
            .close();
        let path = b.finish().expect("path");
        let offset = Point::new(self.rng.quarter(-4, 4), self.rng.quarter(-4, 4));
        let primitive = if self.rng.chance(50) {
            PathPrimitive::fill(path, FillRule::NonZero, Color::BLACK)
        } else {
            let width = self.rng.quarter(1, 6);
            PathPrimitive::stroke(path, StrokeStyle::new(width).expect("nét"), Color::BLACK)
        };
        primitive.with_offset(offset)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Bộ dựng: hàm của engine, như bộ vẽ b4 sẽ gọi.
// ---------------------------------------------------------------------------------------------------------------

/// Bộ đếm phân hoạch 3.13 (cộng số lần dựng lại).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Counts {
    seen: u32,
    layers: u32,
    flattened: u32,
    culled: u32,
    fallback: u32,
    rebuilds: u32,
    viewports: u32,
}

/// Một lần dựng: mực (toạ độ khung của target đang vẽ) và số con trực tiếp có target.
#[derive(Default)]
struct Build {
    ink: Option<PixelBox>,
    children: u32,
}

struct Driver {
    scale: f32,
    nodes: Vec<TreeNode>,
    book: PoolBook<NoQuota>,
    pins: FramePins,
    counts: Counts,
}

fn union(a: Option<PixelBox>, b: Option<PixelBox>) -> Option<PixelBox> {
    crate::damage::union_opt(a, b)
}

impl Driver {
    fn new(scale: f32) -> Self {
        let mut book = PoolBook::new(IdlePolicy::ADR);
        book.begin_frame();
        Self {
            scale,
            nodes: Vec::new(),
            book,
            pins: FramePins::default(),
            counts: Counts::default(),
        }
    }

    /// Cấp ô và thêm nút (hậu tố: sau mọi con của nó).
    fn push_node(&mut self, kind: NodeKind, size: (u32, u32), children: u32) {
        let desc = TargetDesc::viewport(size, FMT);
        let slot = self
            .book
            .acquire(desc, kind.target(), &mut self.pins)
            .expect("cấp ô")
            .slot;
        self.nodes.push(TreeNode {
            kind,
            desc,
            slot,
            clear: [0.0; 4],
            children,
        });
    }

    /// Mực của một hình: hộp phủ của hình (như lượt biên) cộng `ext` pixel về bên phải (mô phỏng mực tràn).
    fn rect_ink(&self, r: &RectPrimitive) -> Option<PixelBox> {
        let ext = (r.fill.g * 255.0).round() as i64;
        let [x, y, w, h] = super::shadow::shape_px(r, self.scale).map(f64::from);
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        PixelBox::new(
            x.floor() as i64,
            y.floor() as i64,
            (x + w).ceil() as i64 + ext,
            (y + h).ceil() as i64,
        )
    }

    fn walk(
        &mut self,
        list: &DisplayList,
        clip: PixelBox,
        target: PixelBox,
        in_viewport: bool,
        build: &mut Build,
    ) {
        for primitive in list.iter() {
            match primitive {
                Primitive::Rect(r) => {
                    build.ink = union(build.ink, self.rect_ink(r).and_then(|b| b.intersect(clip)));
                }
                Primitive::Viewport(v) => {
                    if in_viewport {
                        continue;
                    }
                    let Some(((x, y), size)) = viewport_placement(&v.rect, self.scale, 8192) else {
                        continue;
                    };
                    // Như `Gpu::add_list`: viewport không nhìn thấy không được dựng (issue #239).
                    let placed = PixelRect::from_clip(&v.rect, self.scale);
                    if clip.intersect(placed.pixel_box()).is_none() {
                        continue;
                    }
                    self.counts.viewports += 1;
                    let full = PixelBox::full(size).expect("cỡ khác 0");
                    let mut inner = Build::default();
                    self.walk(&v.content, full, full, true, &mut inner);
                    self.push_node(NodeKind::Viewport, size, inner.children);
                    build.children += 1;
                    let quad = PixelBox::new(
                        i64::from(x),
                        i64::from(y),
                        i64::from(x) + i64::from(size.0),
                        i64::from(y) + i64::from(size.1),
                    );
                    build.ink = union(build.ink, quad.and_then(|q| q.intersect(clip)));
                }
                Primitive::Clip(group) => {
                    // Như `content_bounds`: clip bo góc cắt theo hộp ngoài.
                    let scissor = match group.shape() {
                        ClipShape::Rect(r) => PixelRect::from_clip(r, self.scale),
                        ClipShape::RoundedRect { rect, radius } => {
                            clip_px(rect, *radius, self.scale).outer_box()
                        }
                    };
                    if let Some(inner) = clip.intersect(scissor.pixel_box()) {
                        self.walk(group.content(), inner, target, in_viewport, build);
                    }
                }
                Primitive::Segment(s) => self.walk(s.content(), clip, target, in_viewport, build),
                Primitive::Layer(layer) => self.layer(layer, clip, target, in_viewport, build),
                Primitive::Text(_)
                | Primitive::Path(_)
                | Primitive::Image(_)
                | Primitive::Scene3d(_)
                | Primitive::Quads(_) => {
                    unreachable!("cây kế hoạch không sinh chữ, path, ảnh, ô 3D hay nhóm hình")
                }
            }
        }
    }

    fn layer(
        &mut self,
        layer: &LayerPrimitive,
        clip: PixelBox,
        target: PixelBox,
        in_viewport: bool,
        build: &mut Build,
    ) {
        self.counts.seen += 1;
        let flags = match layer.cache_hint() {
            CacheHint::Retain(SegmentKey(k)) => k,
            CacheHint::None => 0,
        };
        let opacity = OpacityClass::of(layer.opacity());
        let shape = layer_shape_box(layer.shape(), self.scale);
        let bounds = if opacity == OpacityClass::Zero {
            Default::default()
        } else {
            content_bounds(
                layer.content(),
                self.scale,
                clip,
                None,
                UNLIMITED,
                Nesting::Full,
            )
        };
        let mut facts = LayerFacts {
            bounds,
            ink: Ink::NotBuilt,
            opacity,
            shape,
            clip: Some(clip),
            target: Some(target),
            pre_ok: true,
            fin_ok: true,
            rebuilt: None,
            effects: None,
        };
        // Clip của nội dung lớp: clip tổ tiên ∩ hộp hình (scissor của làm phẳng, lùi, và `K` của lớp con).
        let inner = shape.pixel_box().and_then(|s| clip.intersect(s));
        let into_parent = |driver: &mut Self, build: &mut Build| {
            if let Some(inner) = inner {
                driver.walk(layer.content(), inner, target, in_viewport, build);
            }
        };
        match decide(&facts) {
            Step::Cull => self.counts.culled += 1,
            Step::Flatten => {
                self.counts.flattened += 1;
                into_parent(self, build);
            }
            Step::Fallback => {
                self.counts.fallback += 1;
                into_parent(self, build);
            }
            Step::Build { v } => {
                if v.is_some() && flags & DENY_PRE != 0 {
                    facts.pre_ok = false;
                    assert_eq!(decide(&facts), Step::Fallback, "L5");
                    self.counts.fallback += 1;
                    into_parent(self, build);
                    return;
                }
                let mark = self.nodes.len();
                let mut own = Build::default();
                let inner = inner.expect("SKD khác rỗng nên K ∩ S khác rỗng");
                self.walk(layer.content(), inner, target, in_viewport, &mut own);
                facts.ink = Ink::Built(own.ink);
                let rect = match decide(&facts) {
                    Step::Cull => {
                        // L6: bỏ byte đã dựng, kể cả nút con (không ai đọc target của chúng).
                        self.counts.culled += 1;
                        self.nodes.truncate(mark);
                        return;
                    }
                    Step::Acquire { rect } => rect,
                    Step::Rebuild { v2 } => {
                        self.counts.rebuilds += 1;
                        facts.rebuilt = Some(v2);
                        match decide(&facts) {
                            Step::Acquire { rect } => rect,
                            other => panic!("giai đoạn C trả {other:?}"),
                        }
                    }
                    other => panic!("giai đoạn B trả {other:?}"),
                };
                if flags & DENY_FIN != 0 {
                    facts.fin_ok = false;
                    assert_eq!(decide(&facts), Step::Fallback, "L8/L10");
                    // Lùi sau dựng: lá phát lại vào cha, nút con giữ target và thành con của cha.
                    self.counts.fallback += 1;
                    build.ink = union(build.ink, own.ink);
                    build.children += own.children;
                    return;
                }
                self.counts.layers += 1;
                let size = (
                    u32::try_from(rect.x1 - rect.x0).expect("cỡ"),
                    u32::try_from(rect.y1 - rect.y0).expect("cỡ"),
                );
                self.push_node(NodeKind::Layer, size, own.children);
                build.children += 1;
                build.ink = union(build.ink, rect.intersect(clip));
            }
            other => panic!("giai đoạn A trả {other:?}"),
        }
    }
}

/// Kết quả so sánh được của một cây.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Outcome {
    /// Target theo thứ tự hậu tố: (là lớp, cỡ).
    targets: Vec<(bool, (u32, u32))>,
    passes: usize,
    peak: u64,
    counts: Counts,
}

fn drive(list: &DisplayList, scale: f32) -> Outcome {
    let physical = (
        (CANVAS.0 * scale).ceil() as u32,
        (CANVAS.1 * scale).ceil() as u32,
    );
    let full = PixelBox::full(physical).expect("khung");
    let mut driver = Driver::new(scale);
    let mut root = Build::default();
    driver.walk(list, full, full, false, &mut root);
    let mut plan = FramePlan::new();
    let mut skipped = vec![false; driver.nodes.len()];
    let tree = plan
        .tree(&driver.nodes, &mut skipped, true, |_, _, _| Ok(None))
        .expect("khai mọi target");
    assert!(tree.failed.is_empty() && !skipped.contains(&true));
    assert_eq!(
        tree.root_reads.len(),
        root.children as usize,
        "con của lớp chính"
    );
    plan.root(
        PlanPath::Direct,
        LayerIndex(driver.nodes.len() as u32),
        [1.0; 4],
        tree.root_reads,
        physical,
        None,
    );
    let surface = TargetDesc {
        size: physical,
        format: FMT,
        samples: 1,
        usage: TargetUsage::ATTACHMENT,
    };
    let lifetimes = plan
        .validate(&PlanEnv {
            surface,
            scene_valid: false,
            pool: &driver.book,
            pins: &driver.pins,
        })
        .expect("validate xanh với mọi cây");
    // Nhóm timestamp theo loại nút; pass cuối là lớp chính.
    for (pass, node) in plan.passes().iter().zip(&driver.nodes) {
        assert_eq!(pass.group, node.kind.group());
    }
    assert_eq!(
        plan.passes().last().map(|p| p.group),
        Some(PassGroup::Scene)
    );
    let targets = plan
        .transients()
        .iter()
        .map(|decl| (decl.kind == TargetKind::Layer, decl.desc.size))
        .collect();
    Outcome {
        targets,
        passes: plan.passes().len(),
        peak: lifetimes.peak_bytes(),
        counts: driver.counts,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Mô hình độc lập (hộp `(x0, y0, x1, y1)` của riêng nó, không gọi hàm hình học nào của engine).
// ---------------------------------------------------------------------------------------------------------------

type B = (i64, i64, i64, i64);

fn m_inter(a: Option<B>, b: Option<B>) -> Option<B> {
    let (a, b) = (a?, b?);
    let r = (a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3));
    (r.0 < r.2 && r.1 < r.3).then_some(r)
}

fn m_hull(a: Option<B>, b: Option<B>) -> Option<B> {
    match (a, b) {
        (None, x) | (x, None) => x,
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))),
    }
}

fn m_inside(inner: Option<B>, outer: Option<B>) -> bool {
    match (inner, outer) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(i), Some(o)) => o.0 <= i.0 && o.1 <= i.1 && i.2 <= o.2 && i.3 <= o.3,
    }
}

const EVERYWHERE: B = (i64::MIN, i64::MIN, i64::MAX, i64::MAX);

/// Cỡ pixel của một cạnh dp (quy tắc `physical_size`: `ceil(max(dp · s, 0))`, phần dư tới 1/256 px bị bỏ).
fn m_len(dp: f32, s: f32) -> i64 {
    let px = (dp * s).max(0.0);
    let whole = px.floor();
    whole as i64 + i64::from(px - whole > if whole > 0.0 { 1.0 / 256.0 } else { 0.0 })
}

/// Scissor của clip và hộp ghép của viewport: gốc `round(x · s)`, cỡ `ceil`.
fn m_placed(r: &Rect, s: f32) -> B {
    let (x, y) = (
        (r.origin.x * s).round() as i64,
        (r.origin.y * s).round() as i64,
    );
    (
        x,
        y,
        x + m_len(r.size.width, s),
        y + m_len(r.size.height, s),
    )
}

/// Scissor của một clip: chữ nhật như [`m_placed`]; bo góc là hộp ngoài `floor` gốc, `ceil` cạnh xa (mép = tích `f32`,
/// cộng ở `f64`), không phụ thuộc bán kính.
fn m_clip(shape: &ClipShape, s: f32) -> B {
    match shape {
        ClipShape::Rect(r) => m_placed(r, s),
        ClipShape::RoundedRect { rect, .. } => {
            let (x, y) = (f64::from(rect.origin.x * s), f64::from(rect.origin.y * s));
            let (w, h) = (
                f64::from(rect.size.width * s),
                f64::from(rect.size.height * s),
            );
            (
                x.floor() as i64,
                y.floor() as i64,
                (x + w).ceil() as i64,
                (y + h).ceil() as i64,
            )
        }
    }
}

/// Hộp phủ của hình: mép `x · s`, `x · s + w · s` (tích `f32`), `floor`/`ceil`.
fn m_rect(r: &RectPrimitive, s: f32) -> Option<B> {
    let (x, y) = (r.rect.origin.x * s, r.rect.origin.y * s);
    let (w, h) = (
        r.rect.size.width.max(0.0) * s,
        r.rect.size.height.max(0.0) * s,
    );
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (x, y, w, h) = (f64::from(x), f64::from(y), f64::from(w), f64::from(h));
    Some((
        x.floor() as i64,
        y.floor() as i64,
        (x + w).ceil() as i64,
        (y + h).ceil() as i64,
    ))
}

/// Hình của lớp: (làm phẳng được về hình, hộp `S`; `None` hộp = cả mặt phẳng).
fn m_shape(layer: &LayerPrimitive, s: f32) -> (bool, Option<B>) {
    match layer.shape() {
        None => (true, None),
        Some(&LayerShape::RoundedRect { rect, radius }) => {
            let s = f64::from(s);
            let x0 = f64::from(rect.origin.x) * s;
            let y0 = f64::from(rect.origin.y) * s;
            let x1 = (f64::from(rect.origin.x) + f64::from(rect.size.width)) * s;
            let y1 = (f64::from(rect.origin.y) + f64::from(rect.size.height)) * s;
            let grid = radius == 0.0 && [x0, y0, x1, y1].iter().all(|v| v.fract() == 0.0);
            let b = (
                x0.floor() as i64,
                y0.floor() as i64,
                x1.ceil() as i64,
                y1.ceil() as i64,
            );
            (grid, Some(b))
        }
    }
}

/// `E_p ∩ clip` của nội dung (chỉ hình, clip, segment, viewport, lớp).
fn m_bounds(list: &DisplayList, s: f32, clip: B) -> Option<B> {
    let mut out = None;
    for primitive in list.iter() {
        let b = match primitive {
            Primitive::Rect(r) => m_inter(m_rect(r, s), Some(clip)),
            Primitive::Viewport(v) => {
                let b = m_placed(&v.rect, s);
                if b.0 < b.2 && b.1 < b.3 {
                    m_inter(Some(b), Some(clip))
                } else {
                    None
                }
            }
            Primitive::Clip(g) => m_inter(Some(clip), Some(m_clip(g.shape(), s)))
                .and_then(|inner| m_bounds(g.content(), s, inner)),
            Primitive::Segment(seg) => m_bounds(seg.content(), s, clip),
            Primitive::Layer(l) if l.opacity() > 0.0 => {
                let (_, shape) = m_shape(l, s);
                m_inter(Some(clip), Some(shape.unwrap_or(EVERYWHERE)))
                    .and_then(|inner| m_bounds(l.content(), s, inner))
            }
            _ => None,
        };
        out = m_hull(out, b);
    }
    out
}

/// Nút có target của mô hình (cây lồng nhau).
struct MNode {
    layer: bool,
    size: (i64, i64),
    kids: Vec<MNode>,
}

#[derive(Default)]
struct MBuild {
    ink: Option<B>,
    kids: Vec<MNode>,
}

struct Model {
    s: f32,
    counts: Counts,
}

impl Model {
    fn walk(&mut self, list: &DisplayList, clip: B, d: B, in_vp: bool, b: &mut MBuild) {
        for primitive in list.iter() {
            match primitive {
                Primitive::Rect(r) => {
                    let ext = (r.fill.g * 255.0).round() as i64;
                    let ink = m_rect(r, self.s).map(|i| (i.0, i.1, i.2 + ext, i.3));
                    b.ink = m_hull(b.ink, m_inter(ink, Some(clip)));
                }
                Primitive::Viewport(v) if !in_vp => {
                    let q = m_placed(&v.rect, self.s);
                    let (w, h) = (q.2 - q.0, q.3 - q.1);
                    if w <= 0 || h <= 0 || m_inter(Some(q), Some(clip)).is_none() {
                        continue;
                    }
                    self.counts.viewports += 1;
                    let mut inner = MBuild::default();
                    self.walk(&v.content, (0, 0, w, h), (0, 0, w, h), true, &mut inner);
                    b.kids.push(MNode {
                        layer: false,
                        size: (w, h),
                        kids: inner.kids,
                    });
                    b.ink = m_hull(b.ink, m_inter(Some(q), Some(clip)));
                }
                Primitive::Clip(g) => {
                    if let Some(inner) = m_inter(Some(clip), Some(m_clip(g.shape(), self.s))) {
                        self.walk(g.content(), inner, d, in_vp, b);
                    }
                }
                Primitive::Segment(seg) => self.walk(seg.content(), clip, d, in_vp, b),
                Primitive::Layer(l) => self.layer(l, clip, d, in_vp, b),
                _ => {}
            }
        }
    }

    fn layer(&mut self, l: &LayerPrimitive, clip: B, d: B, in_vp: bool, b: &mut MBuild) {
        self.counts.seen += 1;
        let flags = match l.cache_hint() {
            CacheHint::Retain(SegmentKey(k)) => k,
            CacheHint::None => 0,
        };
        let o = l.opacity();
        if o == 0.0 {
            self.counts.culled += 1;
            return;
        }
        let (flat_shape, shape) = m_shape(l, self.s);
        let k_s = m_inter(Some(clip), Some(shape.unwrap_or(EVERYWHERE)));
        let Some(skd) = m_inter(k_s, Some(d)) else {
            self.counts.culled += 1;
            return;
        };
        let v = m_inter(m_bounds(l.content(), self.s, clip), Some(skd));
        if v.is_none() {
            self.counts.culled += 1;
            return;
        }
        let inner = k_s.expect("SKD khác rỗng");
        if o == 1.0 && flat_shape {
            self.counts.flattened += 1;
            self.walk(l.content(), inner, d, in_vp, b);
            return;
        }
        if flags & DENY_PRE != 0 {
            self.counts.fallback += 1;
            self.walk(l.content(), inner, d, in_vp, b);
            return;
        }
        let mut own = MBuild::default();
        self.walk(l.content(), inner, d, in_vp, &mut own);
        let i = m_inter(own.ink, Some(skd));
        if i.is_none() {
            self.counts.culled += 1;
            return;
        }
        let t = if m_inside(i, v) {
            v
        } else {
            self.counts.rebuilds += 1;
            m_inter(m_hull(v, i), Some(skd))
        };
        if flags & DENY_FIN != 0 {
            self.counts.fallback += 1;
            b.ink = m_hull(b.ink, own.ink);
            b.kids.append(&mut own.kids);
            return;
        }
        let t = t.expect("target khác rỗng");
        self.counts.layers += 1;
        b.kids.push(MNode {
            layer: true,
            size: (t.2 - t.0, t.3 - t.1),
            kids: own.kids,
        });
        b.ink = m_hull(b.ink, Some(t));
    }
}

/// Trải cây theo hậu tố: (là lớp, cỡ, chỉ số pass của cha; `usize::MAX` = lớp chính).
fn m_postorder(nodes: Vec<MNode>, out: &mut Vec<(bool, (i64, i64), usize)>) -> Vec<usize> {
    let mut mine = Vec::new();
    for node in nodes {
        let kids = m_postorder(node.kids, out);
        let index = out.len();
        out.push((node.layer, node.size, usize::MAX));
        for k in kids {
            out[k].2 = index;
        }
        mine.push(index);
    }
    mine
}

fn model(list: &DisplayList, s: f32) -> Outcome {
    let d = (0, 0, m_len(CANVAS.0, s), m_len(CANVAS.1, s));
    let mut m = Model {
        s,
        counts: Counts::default(),
    };
    let mut root = MBuild::default();
    m.walk(list, d, d, false, &mut root);
    let mut flat = Vec::new();
    m_postorder(root.kids, &mut flat);
    let n = flat.len();
    // Pass `i` vẽ nút `i`; pass `n` là lớp chính. Nút sống từ pass của nó tới pass của cha.
    let peak = (0..=n)
        .map(|t| {
            flat.iter()
                .enumerate()
                .filter(|&(i, &(_, _, parent))| i <= t && t <= parent.min(n))
                .map(|(_, &(_, (w, h), _))| (w * h * 4) as u64)
                .sum::<u64>()
        })
        .max()
        .unwrap_or(0);
    Outcome {
        targets: flat
            .iter()
            .map(|&(layer, (w, h), _)| (layer, (w as u32, h as u32)))
            .collect(),
        passes: n + 1,
        peak,
        counts: m.counts,
    }
}

#[test]
fn plan_tree_matches_model() {
    const TREES: usize = 10_000;
    let mut rng = Rng(20_261_220_003);
    let mut total = Counts::default();
    let (mut max_targets, mut max_layers, mut deepest_peak) = (0, 0, 0);
    let mut rounded = 0;
    for n in 0..TREES {
        let scale = SCALES[rng.below(4) as usize];
        let list = {
            let mut generator = Gen {
                rng: &mut rng,
                layers_left: 24,
                rich: false,
                faults: true,
                rounded_above: 0,
                rounded: 0,
            };
            let list = generator.list(0, 0);
            rounded += generator.rounded;
            list
        };
        assert!(list.layer_depth() <= 8 && list.layer_count() <= 24);
        let got = drive(&list, scale);
        let want = model(&list, scale);
        assert_eq!(got, want, "cây {n}, scale {scale}: {list:#?}");
        let c = got.counts;
        assert_eq!(
            c.layers + c.flattened + c.culled + c.fallback,
            c.seen,
            "phân hoạch 3.13"
        );
        assert_eq!(
            got.passes,
            got.targets.len() + 1,
            "mỗi target thêm đúng 1 pass"
        );
        max_targets = max_targets.max(got.targets.len());
        max_layers = max_layers.max(list.layer_count());
        deepest_peak = deepest_peak.max(got.peak);
        for (field, add) in [
            (&mut total.seen, c.seen),
            (&mut total.layers, c.layers),
            (&mut total.flattened, c.flattened),
            (&mut total.culled, c.culled),
            (&mut total.fallback, c.fallback),
            (&mut total.rebuilds, c.rebuilds),
            (&mut total.viewports, c.viewports),
        ] {
            *field += add;
        }
    }
    println!(
        "MEASURED plan_tree_matches_model trees={TREES} totals={total:?} max_targets={max_targets} \
         max_layers={max_layers} max_peak={deepest_peak}"
    );
    // Mọi nhánh của D-L và cây đều được gặp.
    for (what, count) in [
        ("layers", total.layers),
        ("flattened", total.flattened),
        ("culled", total.culled),
        ("fallback", total.fallback),
        ("rebuilds", total.rebuilds),
        ("viewports", total.viewports),
        ("clip bo góc", rounded),
    ] {
        assert!(count > 100, "{what} gặp quá ít: {count}");
    }
}

/// `FramePlan::tree` ở chế độ không chặt: nút khai không được bị bỏ cùng cả cây con (xoá pass và target đã thêm), kế
/// hoạch còn lại vẫn hợp lệ (không K10). Cờ bỏ của cha lan xuống con cháu.
#[test]
fn plan_tree_drops_whole_subtree() {
    let mut book: PoolBook<NoQuota> = PoolBook::new(IdlePolicy::ADR);
    book.begin_frame();
    let mut pins = FramePins::default();
    let mut node = |kind: NodeKind, size: (u32, u32), children: u32| {
        let desc = TargetDesc::viewport(size, FMT);
        let slot = book
            .acquire(desc, kind.target(), &mut pins)
            .expect("ô")
            .slot;
        TreeNode {
            kind,
            desc,
            slot,
            clear: [0.0; 4],
            children,
        }
    };
    // Lớp A(con: lớp a1, viewport a2), lớp B(con: lớp b1(con: lớp b11)), viewport C. Hậu tố: a1 a2 A b11 b1 B C.
    let nodes = vec![
        node(NodeKind::Layer, (4, 4), 0),
        node(NodeKind::Viewport, (5, 5), 0),
        node(NodeKind::Layer, (8, 8), 2),
        node(NodeKind::Layer, (2, 2), 0),
        node(NodeKind::Layer, (3, 3), 1),
        node(NodeKind::Layer, (6, 6), 1),
        node(NodeKind::Viewport, (7, 7), 0),
    ];
    let surface = TargetDesc {
        size: (64, 32),
        format: FMT,
        samples: 1,
        usage: TargetUsage::ATTACHMENT,
    };
    let check = |plan: &FramePlan, book: &PoolBook<NoQuota>, pins: &FramePins| {
        plan.validate(&PlanEnv {
            surface,
            scene_valid: false,
            pool: book,
            pins,
        })
    };
    // Kế hoạch đầy đủ: 7 pass nút + 1 pass gốc; B đọc b1, b1 đọc b11.
    let mut plan = FramePlan::new();
    let mut skipped = vec![false; nodes.len()];
    let tree = plan
        .tree(&nodes, &mut skipped, true, |_, _, _| Ok(None))
        .expect("khai");
    plan.root(
        PlanPath::Direct,
        LayerIndex(7),
        [0.0; 4],
        tree.root_reads,
        (64, 32),
        None,
    );
    let full = check(&plan, &book, &pins).expect("hợp lệ");
    assert_eq!(plan.passes().len(), 8);
    assert_eq!(plan.passes()[2].reads.len(), 2, "A đọc a1, a2");
    assert_eq!(plan.passes()[5].reads.len(), 1, "B đọc b1");
    // Đỉnh: ở pass của A sống a1, a2, A (16 + 25 + 64 px); ở pass gốc sống A, B, C (64 + 36 + 49 px).
    assert_eq!(full.peak_bytes(), (64 + 36 + 49) * 4);
    // Bỏ b1 (cờ của người gọi): b11 bị bỏ theo, B không đọc gì.
    let mut plan = FramePlan::new();
    let mut skipped = vec![false, false, false, false, true, false, false];
    let tree = plan
        .tree(&nodes, &mut skipped, true, |_, _, _| Ok(None))
        .expect("khai");
    assert_eq!(skipped, [false, false, false, true, true, false, false]);
    plan.root(
        PlanPath::Direct,
        LayerIndex(7),
        [0.0; 4],
        tree.root_reads,
        (64, 32),
        None,
    );
    check(&plan, &book, &pins).expect("hợp lệ sau khi bỏ cây con");
    assert_eq!(plan.passes().len(), 6);
    // Khai lỗi ở B (không chặt): b11, b1 đã thêm bị xoá; kế hoạch còn lại hợp lệ.
    let mut plan = FramePlan::new();
    let mut skipped = vec![false; nodes.len()];
    let tree = plan
        .tree(&nodes, &mut skipped, false, |_, i, _| {
            if i == 5 {
                Err(super::plan::DeclareError::TooMany)
            } else {
                Ok(None)
            }
        })
        .expect("không chặt");
    assert_eq!(tree.failed, [5]);
    assert_eq!(skipped, [false, false, false, true, true, true, false]);
    assert_eq!(plan.transients().len(), 4, "a1, a2, A, C");
    plan.root(
        PlanPath::Direct,
        LayerIndex(7),
        [0.0; 4],
        tree.root_reads,
        (64, 32),
        None,
    );
    check(&plan, &book, &pins).expect("hợp lệ sau khi bỏ B");
    // Chặt: trả nút lỗi đầu tiên.
    let mut plan = FramePlan::new();
    let mut skipped = vec![false; nodes.len()];
    let err = plan.tree(&nodes, &mut skipped, true, |_, i, _| {
        if i == 3 {
            Err(super::plan::DeclareError::TooMany)
        } else {
            Ok(None)
        }
    });
    assert_eq!(err, Err(3));
    // Số con không tạo được rừng: mọi nút bị bỏ (bản phát hành), `debug_assert` ở bản debug.
    assert_eq!(
        super::plan::tree_parents([0, 2]),
        None,
        "nút đòi hai con khi chỉ có một cây con chờ"
    );
    assert_eq!(
        super::plan::tree_parents([0, 0, 2, 0, 1]),
        Some(vec![Some(2), Some(2), None, Some(4), None])
    );
}

// ---------------------------------------------------------------------------------------------------------------
// Lượt biên so với mực.
// ---------------------------------------------------------------------------------------------------------------

fn test_text_system() -> TextSystem {
    let font = include_bytes!("../../tests/fonts/BeVietnamPro-Regular.ttf").to_vec();
    TextSystem::with_font_data(font).expect("phông của repo")
}

/// Chỗ không giới hạn cho chữ của lượt biên (ngân sách mặc định): không cắt chữ.
const UNLIMITED: (u64, u64) = (u64::MAX, u64::MAX);

/// Lượt biên cắt chữ theo `room` bằng cùng hàm với đường vẽ (`text_render::budget_cut`, Codex r3): 100 "W" với chỗ
/// CPU đủ đúng 5 instance cho đúng biên của 5 "W" (biên theo phần đầu được vẽ), hẹp hơn biên của cả chuỗi; chỗ GPU
/// thiếu cũng cắt (instance phải vừa cả hai); chỗ đủ cả chuỗi không đổi biên.
#[test]
fn content_bounds_cut_text_to_room() {
    let mut system = test_text_system();
    let d = PixelBox::full((4096, 64)).expect("đích");
    let list = |n: usize| {
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(8.0, 8.0),
            "W".repeat(n),
            Color::BLACK,
            TextStyle::new(16.0),
        ));
        list
    };
    let quad = crate::resource::BYTES_PER_QUAD as u64;
    let mut bounds = |n: usize, room: (u64, u64)| {
        content_bounds(&list(n), 1.0, d, Some(&mut system), room, DRAW_NESTING)
    };
    let five = bounds(5, UNLIMITED);
    let all = bounds(100, UNLIMITED);
    assert!(five.has_text, "có glyph");
    assert_ne!(five.text_estimate, all.text_estimate, "100 W rộng hơn 5 W");
    assert_eq!(
        bounds(100, (u64::MAX, 5 * quad)),
        five,
        "chỗ CPU đủ 5 instance"
    );
    assert_eq!(
        bounds(100, (6 * quad - 1, u64::MAX)),
        five,
        "chỗ GPU đủ 5 instance"
    );
    assert_eq!(
        bounds(100, (100 * quad, 100 * quad)),
        all,
        "chỗ đủ cả chuỗi"
    );
}

/// Cờ chữ (Codex layerb4-r4 mục 3, layerb4-r5 mục 1): mọi chuỗi KHÔNG rỗng là chữ, có glyph hay không, bị cắt hay
/// không, kể cả khi cỡ chữ không hợp lệ (đường vẽ cắt theo chỗ còn lại và ghi `over_budget` trước khi dàn, nên cull L3
/// lớp chỉ chứa chuỗi đó làm lệch với vẽ thẳng). 6 ký tự xuống dòng (không glyph) rồi 3 "W": bị cắt ở 5 instance hay
/// không; chỉ dòng trống; cỡ 0. Chuỗi rỗng: không cờ.
#[test]
fn content_bounds_cut_glyphless_prefix_has_text() {
    let mut system = test_text_system();
    let d = PixelBox::full((256, 256)).expect("đích");
    let list = |s: &str, size: f32| {
        let mut list = DisplayList::new();
        list.push_text(TextPrimitive::new(
            Point::new(8.0, 8.0),
            s,
            Color::BLACK,
            TextStyle::new(size),
        ));
        list
    };
    let quad = crate::resource::BYTES_PER_QUAD as u64;
    let mut flag_at = |s: &str, size: f32, room: (u64, u64)| {
        content_bounds(
            &list(s, size),
            1.0,
            d,
            Some(&mut system),
            room,
            DRAW_NESTING,
        )
        .has_text
    };
    assert!(flag_at("\n\n\n", 0.0, UNLIMITED), "cỡ 0");
    assert!(!flag_at("", 16.0, UNLIMITED), "chuỗi rỗng");
    let mut flag = |s: &str, room: (u64, u64)| flag_at(s, 16.0, room);
    assert!(
        flag("\n\n\n\n\n\nWWW", (u64::MAX, 5 * quad)),
        "phần đầu không glyph, bị cắt"
    );
    assert!(flag("\n\n\n\n\n\nWWW", UNLIMITED), "không cắt, có glyph");
    assert!(flag("\n\n\n\n\n\n", UNLIMITED), "chỉ dòng trống, không cắt");
}

/// Mực thật của các lá (cắt theo clip của lá): lá đã chứng minh, chữ, và có lá chữ với chuỗi không rỗng không.
#[derive(Default)]
struct InkOracle {
    proven: Vec<B>,
    text: Vec<B>,
    has_text: bool,
    /// List chỉ có hình không bóng và viewport (biên phải bằng đúng hộp bao của mực).
    exact: bool,
    /// Bộ vẽ một tầng (b4, 3.1): viewport và lớp lồng không được vẽ, không có mực (viết riêng, không gọi `Nesting`).
    one_level: bool,
}

fn pixel_box(b: B) -> Option<PixelBox> {
    PixelBox::new(b.0, b.1, b.2, b.3)
}

impl InkOracle {
    fn walk(&mut self, list: &DisplayList, s: f32, clip: B, system: &mut TextSystem) {
        for primitive in list.iter() {
            match primitive {
                Primitive::Viewport(_) | Primitive::Layer(_) if self.one_level => {}
                Primitive::Rect(r) => {
                    if let Some(b) = m_inter(m_rect(r, s), Some(clip)) {
                        self.proven.push(b);
                    }
                    if let Some(shadow) = r.shadow.as_deref() {
                        self.exact = false;
                        // Quad bóng ngoài: hình dịch `offset`, nới `spread`, rồi nới `⌈3σ⌉ + 1` px (mọi số là bội của
                        // 1/32 px nên chính xác). σ ≥ 1 dp nên bóng không sắc.
                        let k = f64::from(s);
                        let sigma = f64::from(shadow.sigma) * k;
                        let pad = (3.0 * sigma).ceil() + 1.0;
                        let grow = f64::from(shadow.spread) * k;
                        let x0 = f64::from(r.rect.origin.x) * k + f64::from(shadow.offset.x) * k;
                        let y0 = f64::from(r.rect.origin.y) * k + f64::from(shadow.offset.y) * k;
                        let (w, h) = (
                            f64::from(r.rect.size.width) * k,
                            f64::from(r.rect.size.height) * k,
                        );
                        if w + 2.0 * grow > 0.0 && h + 2.0 * grow > 0.0 {
                            let b = (
                                (x0 - grow - pad).floor() as i64,
                                (y0 - grow - pad).floor() as i64,
                                (x0 + w + grow + pad).ceil() as i64,
                                (y0 + h + grow + pad).ceil() as i64,
                            );
                            if let Some(b) = m_inter(Some(b), Some(clip)) {
                                self.proven.push(b);
                            }
                        }
                    }
                    if r.inner_shadow.is_some() {
                        self.exact = false;
                    }
                }
                Primitive::Path(p) => {
                    self.exact = false;
                    let mesh = match &p.style {
                        PathStyle::Fill(rule) => p.path.fill_mesh(*rule, s, 0.05),
                        PathStyle::Stroke(stroke) => p.path.stroke_mesh(stroke, s, 0.05),
                    }
                    .expect("lưới");
                    let [ox, oy] = offset_pixels(p.offset, s);
                    let mut b: Option<B> = None;
                    for [x, y] in &mesh.positions {
                        let (x, y) = (f64::from(*x) + ox, f64::from(*y) + oy);
                        let v = (
                            x.floor() as i64,
                            y.floor() as i64,
                            x.ceil() as i64,
                            y.ceil() as i64,
                        );
                        b = m_hull(b, Some(v));
                    }
                    if let Some(b) = m_inter(b, Some(clip)) {
                        self.proven.push(b);
                    }
                }
                Primitive::Image(_) => unreachable!("mô hình biên nội dung chưa sinh ảnh"),
                Primitive::Scene3d(_) => unreachable!("mô hình biên nội dung chưa sinh ô 3D"),
                Primitive::Quads(_) => {
                    unreachable!("mô hình biên nội dung chưa sinh nhóm hình")
                }
                Primitive::Text(t) => {
                    self.exact = false;
                    // Quad glyph như đường vẽ: gốc làm tròn, vị trí bút, lệch của ảnh glyph đã rasterize.
                    let origin = super::text_render::text_origin(t, s).expect("gốc hữu hạn");
                    let spans = crate::text::spans_for_draw(&t.text, &t.spans);
                    let placed = system.layout_spans(&t.text, &t.style, &spans, s);
                    // Cờ chữ: chuỗi không rỗng, có glyph hay không (`text_bounds`, layerb4-fix5).
                    self.has_text |= !t.text.is_empty();
                    for glyph in placed.iter() {
                        let bitmap = match system.rasterize(glyph.key) {
                            crate::text::Raster::Mask(b) | crate::text::Raster::Color(b) => b,
                            _ => continue,
                        };
                        if bitmap.width == 0 || bitmap.height == 0 {
                            continue;
                        }
                        let q = super::text_render::glyph_quad(
                            origin,
                            glyph,
                            (bitmap.left, bitmap.top),
                            (bitmap.width, bitmap.height),
                        );
                        let b = (
                            f64::from(q[0]).floor() as i64,
                            f64::from(q[1]).floor() as i64,
                            f64::from(q[0] + q[2]).ceil() as i64,
                            f64::from(q[1] + q[3]).ceil() as i64,
                        );
                        if let Some(b) = m_inter(Some(b), Some(clip)) {
                            self.text.push(b);
                        }
                    }
                }
                Primitive::Viewport(v) => {
                    let b = m_placed(&v.rect, s);
                    if b.0 < b.2
                        && b.1 < b.3
                        && let Some(b) = m_inter(Some(b), Some(clip))
                    {
                        self.proven.push(b);
                    }
                }
                Primitive::Clip(g) => {
                    if let Some(inner) = m_inter(Some(clip), Some(m_clip(g.shape(), s))) {
                        self.walk(g.content(), s, inner, system);
                    }
                }
                Primitive::Segment(seg) => self.walk(seg.content(), s, clip, system),
                Primitive::Layer(l) => {
                    if l.opacity() > 0.0 {
                        let (_, shape) = m_shape(l, s);
                        if let Some(inner) = m_inter(Some(clip), Some(shape.unwrap_or(EVERYWHERE)))
                        {
                            self.walk(l.content(), s, inner, system);
                        }
                    }
                }
            }
        }
    }
}

fn contains(outer: Option<PixelBox>, inner: B) -> bool {
    outer.is_some_and(|o| o.x0 <= inner.0 && o.y0 <= inner.1 && inner.2 <= o.x1 && inner.3 <= o.y1)
}

/// Chữ RTL có `max_width` nằm sát mép phải của `max_width`, ngoài bề rộng dòng dài nhất: ước lượng biên
/// vẫn phải phủ nó.
#[test]
fn content_bounds_contains_right_aligned_rtl_ink() {
    let font = include_bytes!("../../tests/fonts/MaconTestHebrew.ttf").to_vec();
    let mut system = TextSystem::with_font_data(font).expect("phông của repo");
    let clip = (0, 0, 4_000, 4_000);
    for s in SCALES {
        let mut list = DisplayList::new();
        let style = TextStyle::new(16.0).with_max_width(400.0);
        let origin = Point::new(10.0, 10.0);
        list.push_text(TextPrimitive::new(
            origin,
            "\u{5E9}\u{5DC}",
            Color::BLACK,
            style,
        ));
        let bounds = content_bounds(
            &list,
            s,
            pixel_box(clip).expect("clip"),
            Some(&mut system),
            UNLIMITED,
            Nesting::Full,
        );
        let mut oracle = InkOracle::default();
        oracle.walk(&list, s, clip, &mut system);
        assert_eq!(oracle.text.len(), 2);
        for b in &oracle.text {
            assert!(
                contains(bounds.text_estimate, *b),
                "scale {s}: mực {b:?} ngoài {:?}",
                bounds.text_estimate
            );
        }
    }
}

/// Chữ canh giữa và canh phải trong `max_width`: biên phủ hết mực, và mực thật sự nằm ngoài hộp đo.
#[test]
fn content_bounds_contains_centered_and_right_aligned_ink() {
    let mut system = test_text_system();
    let clip = (0, 0, 4_000, 4_000);
    for align in [TextAlign::Center, TextAlign::Right, TextAlign::End] {
        for s in SCALES {
            let mut list = DisplayList::new();
            let style = TextStyle::new(16.0).with_max_width(400.0).with_align(align);
            let measured = system.measure("Mg\nM", &style).width;
            let origin = Point::new(10.0, 10.0);
            list.push_text(TextPrimitive::new(origin, "Mg\nM", Color::BLACK, style));
            let bounds = content_bounds(
                &list,
                s,
                pixel_box(clip).expect("clip"),
                Some(&mut system),
                UNLIMITED,
                Nesting::Full,
            );
            let mut oracle = InkOracle::default();
            oracle.walk(&list, s, clip, &mut system);
            assert_eq!(oracle.text.len(), 3);
            for b in &oracle.text {
                assert!(
                    b.0 as f32 > (10.0 + measured + 16.0) * s,
                    "{align:?} scale {s}: {b:?} còn trong hộp đo"
                );
                assert!(
                    contains(bounds.text_estimate, *b),
                    "{align:?} scale {s}: mực {b:?} ngoài {:?}",
                    bounds.text_estimate
                );
            }
        }
    }
}

#[test]
fn content_bounds_contains_ink() {
    const CASES: usize = 3_000;
    let mut system = test_text_system();
    let mut rng = Rng(20_261_220_005);
    let (mut leaves, mut texts, mut exact_cases) = (0usize, 0usize, [0usize; 2]);
    let mut nested_differs = 0usize;
    let mut rounded = 0;
    for n in 0..CASES {
        let s = SCALES[rng.below(4) as usize];
        let mut generator = Gen {
            rng: &mut rng,
            layers_left: 8,
            rich: true,
            faults: false,
            rounded_above: 0,
            rounded: 0,
        };
        let list = generator.list(0, 0);
        rounded += generator.rounded;
        // Clip tổ tiên: cả đích, hoặc một hộp ngẫu nhiên (có thể lệch khỏi đích).
        let d = (0, 0, m_len(CANVAS.0, s), m_len(CANVAS.1, s));
        let k = if rng.chance(50) {
            d
        } else {
            let x0 = rng.below(80) as i64 - 16;
            let y0 = rng.below(60) as i64 - 16;
            (
                x0,
                y0,
                x0 + 1 + rng.below(120) as i64,
                y0 + 1 + rng.below(80) as i64,
            )
        };
        let mut per_mode = Vec::new();
        for (nesting, one_level) in [(Nesting::Full, false), (DRAW_NESTING, true)] {
            let bounds = content_bounds(
                &list,
                s,
                pixel_box(k).expect("clip"),
                Some(&mut system),
                UNLIMITED,
                nesting,
            );
            let mut oracle = InkOracle {
                exact: true,
                one_level,
                ..InkOracle::default()
            };
            oracle.walk(&list, s, k, &mut system);
            for b in &oracle.proven {
                assert!(
                    contains(bounds.proven, *b),
                    "ca {n}, {nesting:?}, scale {s}: mực {b:?} ngoài E_p {:?}\n{list:#?}",
                    bounds.proven
                );
            }
            for b in &oracle.text {
                assert!(
                    contains(bounds.text_estimate, *b),
                    "ca {n}, {nesting:?}, scale {s}: mực chữ {b:?} ngoài E_t {:?}\n{list:#?}",
                    bounds.text_estimate
                );
            }
            assert_eq!(
                bounds.has_text, oracle.has_text,
                "ca {n}, {nesting:?}: cờ chữ\n{list:#?}"
            );
            if oracle.exact {
                // Chỉ hình không bóng và viewport: biên là đúng hộp bao của mực (không nới thừa). Một tầng: nội dung
                // lồng không vẽ nên không góp (quy tắc chung với đường vẽ, `gpu/layer_bounds.rs`).
                let hull = oracle
                    .proven
                    .iter()
                    .fold(None, |acc, b| m_hull(acc, Some(*b)));
                assert_eq!(
                    bounds.proven,
                    hull.and_then(pixel_box),
                    "ca {n}, {nesting:?}: biên chặt"
                );
                assert_eq!(bounds.text_estimate, None);
                exact_cases[usize::from(one_level)] += 1;
            }
            if !one_level {
                leaves += oracle.proven.len() + oracle.text.len();
                texts += oracle.text.len();
            }
            per_mode.push(bounds);
        }
        if per_mode[0] != per_mode[1] {
            nested_differs += 1;
        }
    }
    println!(
        "MEASURED content_bounds_contains_ink cases={CASES} ink_boxes={leaves} glyph_boxes={texts} \
         exact_cases(full, one_level)={exact_cases:?} nested_differs={nested_differs}"
    );
    assert!(texts > 1_000 && exact_cases[0] > 100 && exact_cases[1] > 100 && rounded > 100);
    assert!(nested_differs > 100, "ca có nội dung lồng làm biên khác");
}

/// Bố cục S20 (7.2, A.2): 20 lớp 400 × 300 dp ở 1,5x, gốc `(220·i, 140·j)` dp; mỗi lớp `o = 0,9`, 30 hình (nền phủ
/// đúng ô, 29 hình nhỏ trong ô) và một dòng chữ "Lớp NN" 16 dp tại (+24, +24) dp.
fn s20() -> Vec<LayerPrimitive> {
    let mut layers = Vec::new();
    for j in 0..4 {
        for i in 0..5 {
            let (x, y) = (220.0 * i as f32, 140.0 * j as f32);
            let mut content = DisplayList::new();
            content.push_rect(RectPrimitive::new(rect(x, y, 400.0, 300.0), Color::WHITE));
            for k in 0..29 {
                let (cx, cy) = (x + 8.0 + 13.0 * (k % 29) as f32, y + 64.0 + 7.0 * k as f32);
                content.push_rect(RectPrimitive::new(rect(cx, cy, 12.0, 6.0), Color::BLACK));
            }
            content.push_text(TextPrimitive::new(
                Point::new(x + 24.0, y + 24.0),
                format!("Lớp {:02}", j * 5 + i),
                Color::BLACK,
                TextStyle::new(16.0),
            ));
            layers.push(LayerPrimitive::new(content).expect("lớp").with_opacity(0.9));
        }
    }
    layers
}

#[test]
fn content_bounds_cost_report() {
    const SCALE: f32 = 1.5;
    const ROUNDS: u32 = 50;
    let layers = s20();
    let mut system = test_text_system();
    let d = PixelBox::full((1920, 1080)).expect("đích");
    // `E` của mỗi lớp là ô của nó (lề chữ nằm trong ô), nên `V` = ô = 600 × 450 px (7.2).
    let mut cells = Vec::new();
    for layer in &layers {
        let bounds = content_bounds(
            layer.content(),
            SCALE,
            d,
            Some(&mut system),
            UNLIMITED,
            DRAW_NESTING,
        );
        let facts = LayerFacts {
            bounds,
            ink: Ink::NotBuilt,
            opacity: OpacityClass::of(layer.opacity()),
            shape: layer_shape_box(layer.shape(), SCALE),
            clip: Some(d),
            target: Some(d),
            pre_ok: true,
            fin_ok: true,
            rebuilt: None,
            effects: None,
        };
        let Step::Build { v: Some(v) } = decide(&facts) else {
            panic!("lớp S20 phải dựng");
        };
        assert_eq!((v.x1 - v.x0, v.y1 - v.y0), (600, 450), "ô của lớp: {v:?}");
        assert!(bounds.has_text);
        let text = bounds.text_estimate.expect("ước lượng chữ");
        assert!(
            bounds
                .proven
                .is_some_and(|p| p == v && p.intersect(text) == Some(text))
        );
        cells.push(v);
    }
    // N-4 phía kế hoạch: 20 target anh em sống tới pass gốc, đỉnh 20 × 600 × 450 × 4 = 21.600.000 B (A.2).
    let mut book: PoolBook<NoQuota> = PoolBook::new(IdlePolicy::ADR);
    book.begin_frame();
    let mut pins = FramePins::default();
    let nodes: Vec<TreeNode> = cells
        .iter()
        .map(|_| {
            let desc = TargetDesc::viewport((600, 450), FMT);
            TreeNode {
                kind: NodeKind::Layer,
                desc,
                slot: book
                    .acquire(desc, TargetKind::Layer, &mut pins)
                    .expect("ô")
                    .slot,
                clear: [0.0; 4],
                children: 0,
            }
        })
        .collect();
    let mut plan = FramePlan::new();
    let mut skipped = vec![false; nodes.len()];
    let tree = plan
        .tree(&nodes, &mut skipped, true, |_, _, _| Ok(None))
        .expect("khai");
    plan.root(
        PlanPath::Direct,
        LayerIndex(20),
        [1.0; 4],
        tree.root_reads,
        (1920, 1080),
        None,
    );
    let lifetimes = plan
        .validate(&PlanEnv {
            surface: TargetDesc {
                size: (1920, 1080),
                format: FMT,
                samples: 1,
                usage: TargetUsage::ATTACHMENT,
            },
            scene_valid: false,
            pool: &book,
            pins: &pins,
        })
        .expect("hợp lệ");
    assert_eq!(lifetimes.peak_bytes(), 21_600_000);
    assert_eq!(plan.passes().len(), 21);
    // Đo (2.3, N-5): lượt biên của 20 lớp, `ROUNDS` vòng sau một vòng làm nóng (bố cục chữ trong bộ nhớ đệm, như
    // khung thứ hai trở đi).
    let leaves_per_layer = 31u32;
    let mut samples = Vec::new();
    for _ in 0..=ROUNDS {
        let started = std::time::Instant::now();
        for layer in &layers {
            let bounds = content_bounds(
                layer.content(),
                SCALE,
                d,
                Some(&mut system),
                UNLIMITED,
                DRAW_NESTING,
            );
            std::hint::black_box(bounds);
        }
        samples.push(started.elapsed().as_nanos() as f64 / 1000.0);
    }
    samples.remove(0);
    samples.sort_by(f64::total_cmp);
    let median = samples[samples.len() / 2];
    let per_layer = median / layers.len() as f64;
    println!(
        "MEASURED content_bounds S20 (debug={}) rounds={ROUNDS} frame_us p50={median:.1} min={:.1} max={:.1} \
         us_per_layer={per_layer:.2} us_per_leaf={:.3}",
        cfg!(debug_assertions),
        samples[0],
        samples[samples.len() - 1],
        per_layer / f64::from(leaves_per_layer),
    );
}

/// Như `Gpu::add_list` (issue #239): viewport ngoài clip hay ngoài đích không có nút, ở cả bộ lái lẫn mô hình.
#[test]
fn plan_tree_skips_viewports_outside_their_clip() {
    let viewport =
        |x: f32| ViewportPrimitive::new(rect(x, 0.0, 10.0, 10.0), Color::BLACK, DisplayList::new());
    let mut hidden = DisplayList::new();
    hidden.push_viewport(viewport(20.0));
    let mut list = DisplayList::new();
    let shape = ClipShape::Rect(rect(0.0, 0.0, 10.0, 10.0));
    list.push_clip(ClipGroup::new(shape, hidden).expect("clip"));
    list.push_viewport(viewport(-500.0));
    for scale in SCALES {
        let got = drive(&list, scale);
        assert_eq!(got.targets, [], "scale {scale}");
        assert_eq!(got.counts.viewports, 0, "scale {scale}");
        assert_eq!(model(&list, scale), got, "scale {scale}");
    }
}
