//! Bộ sinh của Oracle 1–4 (WP-PATH b7, 6.4): PRNG tất định, đoạn path, loại hình, lớp, ca và chọn một ca bằng
//! `MACON_PATH_RANDOM_CASE`. Mỗi ca có hạt riêng theo (scale, chỉ số) nên tái hiện được một mình.

use super::*;

/// PRNG tất định (xorshift64*), như các test ngẫu nhiên khác của crate.
#[derive(Debug, Clone)]
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        let mut rng = Self(seed | 1);
        for _ in 0..4 {
            rng.next();
        }
        rng
    }

    pub(super) fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub(super) fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }

    pub(super) fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    pub(super) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    pub(super) fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
}

/// Hạt riêng của ca `index` ở scale thứ `scale_index`.
pub(super) fn case_seed(scale_index: usize, index: usize) -> u64 {
    SEED ^ ((scale_index as u64 + 1) << 48) ^ (index as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// Đoạn của bộ sinh (dp, `f32` như `Point`), giữ riêng để Oracle 2 không đọc lại lyon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Seg {
    Move([f32; 2]),
    Line([f32; 2]),
    Quad([f32; 2], [f32; 2]),
    Cubic([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

impl Seg {
    pub(super) fn map(self, f: impl Fn([f32; 2]) -> [f32; 2]) -> Self {
        match self {
            Seg::Move(p) => Seg::Move(f(p)),
            Seg::Line(p) => Seg::Line(f(p)),
            Seg::Quad(c, p) => Seg::Quad(f(c), f(p)),
            Seg::Cubic(c1, c2, p) => Seg::Cubic(f(c1), f(c2), f(p)),
            Seg::Close => Seg::Close,
        }
    }
}

pub(super) fn build(segs: &[Seg]) -> Option<Path> {
    let p = |v: [f32; 2]| pt(v[0], v[1]);
    let mut b = PathBuilder::new();
    for s in segs {
        match *s {
            Seg::Move(a) => b.move_to(p(a)),
            Seg::Line(a) => b.line_to(p(a)),
            Seg::Quad(c, a) => b.quad_to(p(c), p(a)),
            Seg::Cubic(c1, c2, a) => b.cubic_to(p(c1), p(c2), p(a)),
            Seg::Close => b.close(),
        };
    }
    b.finish().ok()
}

/// Loại hình của bộ sinh (6.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Star,
    Holes,
    Bezier,
    Degenerate,
    Tiny,
    Polygon,
    Polyline,
    /// Cụm 100–250 lớp alpha nhỏ của cùng một hình.
    Cluster,
}

pub(super) const SHAPES: [Kind; 7] = [
    Kind::Star,
    Kind::Holes,
    Kind::Bezier,
    Kind::Degenerate,
    Kind::Tiny,
    Kind::Polygon,
    Kind::Polyline,
];

/// Một lớp path của ca.
#[derive(Debug, Clone)]
pub(super) struct Layer {
    /// Loại hình đã sinh lớp này (nhãn hình học "star", "holes" tính từ đoạn cuối của lớp theo loại này,
    /// `layer_features`).
    pub(super) kind: Kind,
    pub(super) segs: Vec<Seg>,
    pub(super) path: Path,
    pub(super) style: PathStyle,
    pub(super) color: Color,
    pub(super) paint: Option<Paint>,
    pub(super) offset: Point,
    /// Số lần vẽ liên tiếp (cụm lớp mờ: 100–250; còn lại 1).
    pub(super) copies: usize,
    /// `false`: trường `StrokeStyle` hay `offset` bị gán giá trị sai: bộ vẽ phải bỏ và đếm `paths_dropped` (3.15),
    /// tham chiếu không vẽ.
    pub(super) valid: bool,
}

impl Layer {
    pub(super) fn primitive(&self) -> PathPrimitive {
        let base = super::primitive(&self.path, self.style, self.color).with_offset(self.offset);
        match &self.paint {
            Some(paint) => base.with_paint(paint.clone()),
            None => base,
        }
    }

    pub(super) fn round(&self) -> bool {
        matches!(self.style, PathStyle::Stroke(s) if s.join == LineJoin::Round && s.cap == LineCap::Round)
    }

    pub(super) fn curved(&self) -> bool {
        self.segs
            .iter()
            .any(|s| matches!(s, Seg::Quad(..) | Seg::Cubic(..)))
    }
}

/// Một ca: các lớp (vẽ theo thứ tự), chuỗi clip lồng (ngoài → trong, dp; rỗng = không clip) và nhãn tính năng (cho
/// test phủ của bộ sinh).
#[derive(Debug, Clone)]
pub(super) struct Case {
    pub(super) scale_index: usize,
    pub(super) index: usize,
    pub(super) kind: Kind,
    pub(super) layers: Vec<Layer>,
    pub(super) clips: Vec<Rect>,
    pub(super) tags: Vec<&'static str>,
}

impl Case {
    pub(super) fn slot(&self) -> usize {
        self.index % PER_RENDER
    }

    /// Số lớp bộ vẽ phải bỏ và đếm.
    pub(super) fn invalid_layers(&self) -> u64 {
        self.layers.iter().filter(|l| !l.valid).count() as u64
    }

    /// Mô tả đầy đủ (không có số nhận dạng của `Path`): đủ để dựng lại ca.
    pub(super) fn describe(&self) -> String {
        format!(
            "ca {} scale {} {}",
            self.index,
            golden_cpu::SCALES[self.scale_index].1,
            self.content()
        )
    }

    /// Dữ liệu của ca (loại, clip, lớp), không có chỉ số ca hay scale (review pathb7-r3 mục 10: so hai ca bằng
    /// [`Case::describe`] luôn khác nhờ chỉ số).
    pub(super) fn content(&self) -> String {
        let layers: Vec<String> = self
            .layers
            .iter()
            .map(|l| {
                format!(
                    "{{segs {:?}, style {:?}, color {:?}, paint {:?}, offset {:?}, copies {}, valid {}}}",
                    l.segs, l.style, l.color, l.paint, l.offset, l.copies, l.valid
                )
            })
            .collect();
        format!(
            "({:?}), clip {:?}, lớp [{}]",
            self.kind,
            self.clips,
            layers.join(", ")
        )
    }
}

/// Gốc (dp) của ô của ca `index`.
pub(super) fn slot_origin(index: usize) -> [f64; 2] {
    let slot = index % PER_RENDER;
    [
        (slot % COLS) as f64 * f64::from(TILE),
        (slot / COLS) as f64 * f64::from(TILE),
    ]
}

/// Bút dựng đoạn trong một ô: toạ độ trong ô (dp, `f64`) đổi sang toạ độ đích `f32`.
pub(super) struct Pen {
    pub(super) origin: [f64; 2],
    pub(super) segs: Vec<Seg>,
}

impl Pen {
    pub(super) fn at(&self, p: [f64; 2]) -> [f32; 2] {
        [
            (self.origin[0] + p[0]) as f32,
            (self.origin[1] + p[1]) as f32,
        ]
    }
    pub(super) fn move_to(&mut self, p: [f64; 2]) {
        let p = self.at(p);
        self.segs.push(Seg::Move(p));
    }
    pub(super) fn line_to(&mut self, p: [f64; 2]) {
        let p = self.at(p);
        self.segs.push(Seg::Line(p));
    }
    pub(super) fn quad_to(&mut self, c: [f64; 2], p: [f64; 2]) {
        let (c, p) = (self.at(c), self.at(p));
        self.segs.push(Seg::Quad(c, p));
    }
    pub(super) fn cubic_to(&mut self, c1: [f64; 2], c2: [f64; 2], p: [f64; 2]) {
        let (c1, c2, p) = (self.at(c1), self.at(c2), self.at(p));
        self.segs.push(Seg::Cubic(c1, c2, p));
    }
    pub(super) fn close(&mut self) {
        self.segs.push(Seg::Close);
    }
}

/// Điểm ngẫu nhiên trong ô; `lattice`: làm tròn về bội 0,5 dp (mẫu dễ nằm đúng trên cạnh).
pub(super) fn local_point(rng: &mut Rng, lattice: bool) -> [f64; 2] {
    let hi = f64::from(TILE) - MARGIN;
    let p = [rng.range(MARGIN, hi), rng.range(MARGIN, hi)];
    if lattice {
        p.map(|v| (v * 2.0).round() / 2.0)
    } else {
        p
    }
}

pub(super) fn lerp(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Thứ tự đỉnh của đa giác sao `{n/k}`: `(i·k) mod n`. Khi `gcd(n, k) > 1` (vd. `{6/2}`: `0, 2, 4, 0, 2, 4`) đường đi
/// lặp một đa giác nhỏ hơn, không tự cắt (review pathb7-r3 mục 3): giữ làm ca suy biến (cạnh trùng, số vòng quấn 2) và
/// đếm dưới nhãn riêng (`layer_features`).
pub(super) fn star_order(n: usize, k: usize) -> Vec<usize> {
    (0..n).map(|i| (i * k) % n).collect()
}

/// Hình ngẫu nhiên loại `kind` vào `pen`; ghi nhãn tính năng vào `tags`. Nhãn lượng tử ("lattice", "half-snap") và nhãn
/// hình ("star", "holes", "holes-both-directions") không ghi ở đây mà tính từ điểm cuối cùng của lớp
/// (`layer_features`): hình sao, cụm, lỗ và hình nhỏ không dùng `lattice`, bước đặt giữa hai nút snap dời điểm sau khi
/// sinh, sao `{n/k}` với `gcd(n, k) > 1` không tự cắt, và các vòng của hình lỗ có thể cắt nhau (bán kính, số cạnh và
/// góc quay chọn độc lập từng vòng).
pub(super) fn random_shape(
    rng: &mut Rng,
    kind: Kind,
    scale: f32,
    pen: &mut Pen,
    tags: &mut Vec<&'static str>,
) {
    let lattice = rng.chance(0.3);
    let c = f64::from(TILE) / 2.0;
    match kind {
        Kind::Star | Kind::Cluster => {
            let n = 5 + rng.below(9);
            let k = 2 + rng.below(((n - 1) / 2 - 1).max(1));
            let r = rng.range(6.0, c - MARGIN);
            let (cx, cy) = (c + rng.range(-1.5, 1.5), c + rng.range(-1.5, 1.5));
            let a0 = rng.range(0.0, TAU);
            for (i, v) in star_order(n, k).into_iter().enumerate() {
                let a = a0 + TAU * v as f64 / n as f64;
                let p = [cx + r * a.cos(), cy + r * a.sin()];
                if i == 0 {
                    pen.move_to(p)
                } else {
                    pen.line_to(p)
                }
            }
            pen.close();
        }
        Kind::Holes => {
            let rings = 2 + rng.below(2);
            for j in 0..rings {
                let r = (c - MARGIN) * (1.0 - 0.3 * j as f64);
                let forward = rng.chance(0.5);
                let dir = if forward { 1.0 } else { -1.0 };
                let a0 = rng.range(0.0, TAU);
                let at = |a: f64| [c + r * a.cos(), c + r * a.sin()];
                if rng.chance(0.3) {
                    // Vòng bốn cung Bézier bậc 3 xấp xỉ tròn.
                    let kappa = 0.552_284_75 * r * dir;
                    let tangent = |a: f64| [-a.sin(), a.cos()];
                    pen.move_to(at(a0));
                    for i in 0..4 {
                        let (a, b) = (
                            a0 + dir * TAU * i as f64 / 4.0,
                            a0 + dir * TAU * (i + 1) as f64 / 4.0,
                        );
                        let (ta, tb) = (tangent(a), tangent(b));
                        let (pa, pb) = (at(a), at(b));
                        pen.cubic_to(
                            [pa[0] + kappa * ta[0], pa[1] + kappa * ta[1]],
                            [pb[0] - kappa * tb[0], pb[1] - kappa * tb[1]],
                            pb,
                        );
                    }
                    tags.push("cubic");
                } else {
                    let sides = 3 + rng.below(4);
                    for i in 0..sides {
                        let p = at(a0 + dir * TAU * i as f64 / sides as f64);
                        if i == 0 {
                            pen.move_to(p)
                        } else {
                            pen.line_to(p)
                        }
                    }
                }
                pen.close();
            }
        }
        Kind::Bezier => {
            pen.move_to(local_point(rng, lattice));
            for _ in 0..2 + rng.below(4) {
                let p = local_point(rng, lattice);
                if rng.chance(0.5) {
                    pen.quad_to(local_point(rng, lattice), p);
                    tags.push("quad");
                } else {
                    let c1 = local_point(rng, lattice);
                    pen.cubic_to(c1, local_point(rng, lattice), p);
                    tags.push("cubic");
                }
            }
            if rng.chance(0.5) {
                pen.close();
            }
        }
        Kind::Degenerate => {
            let mut last = local_point(rng, lattice);
            pen.move_to(last);
            for _ in 0..4 + rng.below(6) {
                let q = local_point(rng, lattice);
                match rng.below(6) {
                    0 => {
                        pen.line_to(last);
                        tags.push("zero-length");
                    }
                    1 => {
                        pen.line_to(q);
                        pen.line_to(q);
                        last = q;
                        tags.push("repeated-point");
                    }
                    2 => {
                        pen.line_to(q);
                        pen.line_to(last);
                        tags.push("fold-back");
                    }
                    3 => {
                        let mid = lerp(last, q, rng.range(0.3, 0.7));
                        pen.line_to(q);
                        pen.line_to(mid);
                        last = mid;
                        tags.push("collinear-fold-back");
                    }
                    4 => {
                        pen.move_to(q);
                        if rng.chance(0.5) {
                            pen.line_to(q);
                        }
                        last = local_point(rng, lattice);
                        pen.move_to(last);
                        tags.push("single-point-subpath");
                    }
                    _ => {
                        pen.quad_to(local_point(rng, lattice), q);
                        last = q;
                        tags.push("quad");
                    }
                }
            }
            if rng.chance(0.3) {
                pen.close();
            }
        }
        Kind::Tiny => {
            // Cạnh dưới 1 px ở scale của ca.
            let size = rng.range(0.2, 0.95) / f64::from(scale);
            let o = local_point(rng, false);
            let tiny = |rng: &mut Rng| [o[0] + rng.range(0.0, size), o[1] + rng.range(0.0, size)];
            pen.move_to(tiny(rng));
            for _ in 0..2 + rng.below(3) {
                if rng.chance(0.3) {
                    let c1 = tiny(rng);
                    pen.quad_to(c1, tiny(rng));
                } else {
                    pen.line_to(tiny(rng));
                }
            }
            pen.close();
            tags.push("tiny");
        }
        Kind::Polygon => {
            pen.move_to(local_point(rng, lattice));
            for _ in 0..2 + rng.below(10) {
                pen.line_to(local_point(rng, lattice));
            }
            pen.close();
            tags.push("polygon");
        }
        Kind::Polyline => {
            pen.move_to(local_point(rng, lattice));
            for _ in 0..1 + rng.below(7) {
                pen.line_to(local_point(rng, lattice));
            }
            tags.push("polyline");
        }
    }
}

/// Toạ độ dp mà `toạ độ × scale` (`f32`, như `Path::prepare`) rơi sát điểm giữa hai nút snap 1/256 px.
pub(super) fn half_node(v: f32, scale: f32) -> f32 {
    let nodes = (f64::from(v * scale) * 256.0).floor();
    ((nodes + 0.5) / 256.0 / f64::from(scale)) as f32
}

/// Kiểu nét ngẫu nhiên (nhãn tính năng tính lại từ lớp cuối cùng, [`layer_features`]).
pub(super) fn random_stroke(rng: &mut Rng) -> Option<StrokeStyle> {
    let width = if rng.chance(0.1) {
        rng.range(12.0, 40.0)
    } else if rng.chance(0.25) {
        rng.range(0.1, 1.0)
    } else {
        rng.range(1.0, 12.0)
    };
    let (join, cap) = if rng.chance(0.3) {
        (LineJoin::Round, LineCap::Round)
    } else {
        (
            [LineJoin::Miter, LineJoin::Round, LineJoin::Bevel][rng.below(3)],
            [LineCap::Butt, LineCap::Round, LineCap::Square][rng.below(3)],
        )
    };
    let miter = rng.range(1.0, 50.0);
    StrokeStyle::new(width as f32)
        .ok()?
        .with_join(join)
        .with_cap(cap)
        .with_miter_limit(miter as f32)
        .ok()
}

pub(super) fn random_color(rng: &mut Rng, alpha: f64) -> Color {
    Color::new(
        rng.unit() as f32,
        rng.unit() as f32,
        rng.unit() as f32,
        alpha as f32,
    )
}

/// Gradient ngẫu nhiên quanh ô (hệ của path, dp): 2–4 stop trên lưới 0,25 (stop trùng offset là chuyển cứng), alpha
/// ngẫu nhiên ở 40 % stop, mọi `Spread`. `None` khi constructor từ chối: bộ sinh sinh lại cả ca, không để lớp đã chọn
/// gradient rơi về màu đặc.
pub(super) fn random_gradient(rng: &mut Rng, origin: [f64; 2]) -> Option<Paint> {
    let mut offsets: Vec<f32> = (0..2 + rng.below(3))
        .map(|_| rng.below(5) as f32 / 4.0)
        .collect();
    offsets.sort_by(f32::total_cmp);
    let stops: Vec<GradientStop> = offsets
        .into_iter()
        .map(|o| {
            let alpha = if rng.chance(0.4) {
                rng.range(0.2, 1.0)
            } else {
                1.0
            };
            GradientStop::new(o, random_color(rng, alpha))
        })
        .collect();
    let spread = [Spread::Clamp, Spread::Repeat, Spread::Reflect][rng.below(3)];
    let centre = [
        origin[0] + rng.range(4.0, 28.0),
        origin[1] + rng.range(4.0, 28.0),
    ];
    let p = |v: [f64; 2]| pt(v[0] as f32, v[1] as f32);
    if rng.chance(0.5) {
        let (a, length) = (rng.range(0.0, TAU), rng.range(4.0, 40.0));
        let end = [centre[0] + length * a.cos(), centre[1] + length * a.sin()];
        LinearGradient::new(p(centre), p(end), stops, spread)
            .ok()
            .map(Paint::Linear)
    } else {
        RadialGradient::new(p(centre), rng.range(2.0, 30.0) as f32, stops, spread)
            .ok()
            .map(Paint::Radial)
    }
}

/// `offset` lẻ (dp): ngẫu nhiên, từ tập các giá trị lẻ quen, hay bội lẻ của 1/512 dp.
pub(super) fn odd_offset(rng: &mut Rng) -> Point {
    match rng.below(3) {
        0 => pt(rng.range(-2.0, 2.0) as f32, rng.range(-2.0, 2.0) as f32),
        1 => {
            const ODD: [[f32; 2]; 4] =
                [[0.375, -0.625], [1.0 / 3.0, 0.1], [0.5, 0.75], [-1.3, 0.2]];
            let o = ODD[rng.below(ODD.len())];
            pt(o[0], o[1])
        }
        _ => {
            let mut v = || (2 * rng.below(1024) + 1) as f32 / 512.0 - 2.0;
            pt(v(), v())
        }
    }
}

/// Một lớp hợp lệ loại `kind` trong ô `origin`; `None` khi `PathBuilder`/kiểu nét từ chối (bộ sinh thử lại).
pub(super) fn random_layer(
    rng: &mut Rng,
    kind: Kind,
    scale: f32,
    origin: [f64; 2],
    half_snap: bool,
    tags: &mut Vec<&'static str>,
) -> Option<Layer> {
    let mut pen = Pen {
        origin,
        segs: Vec::new(),
    };
    random_shape(rng, kind, scale, &mut pen, tags);
    let segs: Vec<Seg> = if half_snap {
        pen.segs
            .iter()
            .map(|s| s.map(|p| [half_node(p[0], scale), half_node(p[1], scale)]))
            .collect()
    } else {
        pen.segs
    };
    let stroke = match kind {
        Kind::Polyline => rng.chance(0.85),
        _ => rng.chance(0.4),
    };
    let style = if stroke {
        PathStyle::Stroke(random_stroke(rng)?)
    } else if rng.chance(0.5) {
        PathStyle::Fill(FillRule::NonZero)
    } else {
        PathStyle::Fill(FillRule::EvenOdd)
    };
    let (color, paint) = match rng.below(10) {
        0..=3 => (random_color(rng, 1.0), None),
        4..=7 => {
            let alpha = rng.range(0.05, 0.95);
            (random_color(rng, alpha), None)
        }
        _ => {
            let fallback = random_color(rng, 1.0);
            (fallback, Some(random_gradient(rng, origin)?))
        }
    };
    let offset = if rng.chance(0.5) {
        pt(0.0, 0.0)
    } else {
        odd_offset(rng)
    };
    Some(Layer {
        kind,
        path: build(&segs)?,
        segs,
        style,
        color,
        paint,
        offset,
        copies: 1,
        valid: true,
    })
}

/// Lớp mà bộ vẽ phải bỏ và đếm `paths_dropped`, không `over_budget` (3.15): trường `StrokeStyle` công khai gán
/// NaN/∞/âm/0, độ rộng × scale vượt `MAX_PIXEL_COORD`, hay `offset` không hữu hạn hoặc tràn.
pub(super) fn invalid_layer(
    rng: &mut Rng,
    origin: [f64; 2],
    tags: &mut Vec<&'static str>,
) -> Option<Layer> {
    let mut pen = Pen {
        origin,
        segs: Vec::new(),
    };
    pen.move_to(local_point(rng, false));
    for _ in 0..3 {
        pen.line_to(local_point(rng, false));
    }
    let mut style = StrokeStyle::new(2.0).ok()?;
    let mut offset = pt(0.0, 0.0);
    match rng.below(11) {
        0 => style.width = f32::NAN,
        1 => style.width = f32::INFINITY,
        2 => style.width = f32::NEG_INFINITY,
        3 => style.width = -(rng.range(0.1, 10.0) as f32),
        4 => style.width = 0.0,
        5 => style.miter_limit = f32::NAN,
        6 => style.miter_limit = f32::INFINITY,
        7 => style.miter_limit = rng.range(-5.0, 0.99) as f32,
        // × mọi scale của bộ sinh (≥ 1) vượt `MAX_PIXEL_COORD` = 1e7 px.
        8 => style.width = 2.0e7,
        9 => offset = pt(f32::INFINITY, 0.0),
        _ => offset = pt(0.0, -2.0e7),
    }
    tags.push(if offset == pt(0.0, 0.0) {
        "invalid-stroke"
    } else {
        "invalid-offset"
    });
    Some(Layer {
        kind: Kind::Polyline,
        path: build(&pen.segs)?,
        segs: pen.segs,
        style: PathStyle::Stroke(style),
        color: Color::WHITE,
        paint: None,
        offset,
        copies: 1,
        valid: false,
    })
}

/// Chuỗi 1–3 clip lồng quanh ô, toạ độ lẻ (dp).
pub(super) fn random_clips(
    rng: &mut Rng,
    origin: [f64; 2],
    tags: &mut Vec<&'static str>,
) -> Vec<Rect> {
    let depth = 1 + rng.below(3);
    tags.push(["clip-1", "clip-2", "clip-3"][depth - 1]);
    (0..depth)
        .map(|_| {
            let (x0, y0) = (rng.range(-2.0, 18.0), rng.range(-2.0, 18.0));
            let (w, h) = (rng.range(8.0, 34.0 - x0), rng.range(8.0, 34.0 - y0));
            Rect::new(
                pt((origin[0] + x0) as f32, (origin[1] + y0) as f32),
                Size::new(w as f32, h as f32),
            )
        })
        .collect()
}

pub(super) fn try_case(rng: &mut Rng, scale_index: usize, index: usize) -> Option<Case> {
    let scale = golden_cpu::SCALES[scale_index].0;
    let origin = slot_origin(index);
    let mut tags = Vec::new();
    let kind = if index % CLUSTER_EVERY == 25 {
        Kind::Cluster
    } else {
        SHAPES[rng.below(SHAPES.len())]
    };
    let half_snap = kind != Kind::Cluster && rng.chance(0.1);
    let count = if kind != Kind::Cluster && rng.chance(0.2) {
        2 + rng.below(2)
    } else {
        1
    };
    let mut layers = Vec::new();
    for i in 0..count {
        let k = if i == 0 {
            kind
        } else {
            SHAPES[rng.below(SHAPES.len())]
        };
        layers.push(random_layer(rng, k, scale, origin, half_snap, &mut tags)?);
    }
    if kind == Kind::Cluster {
        let layer = &mut layers[0];
        layer.copies =
            CLUSTER_COPIES.start() + rng.below(CLUSTER_COPIES.end() - CLUSTER_COPIES.start() + 1);
        layer.color = Color::new(
            rng.range(0.6, 1.0) as f32,
            rng.range(0.6, 1.0) as f32,
            rng.range(0.6, 1.0) as f32,
            rng.range(0.005, 0.03) as f32,
        );
        layer.paint = None;
        tags.push("cluster");
    }
    let clips = if kind != Kind::Cluster && rng.chance(0.15) {
        random_clips(rng, origin, &mut tags)
    } else {
        Vec::new()
    };
    // Lớp sai chỉ ở ca không clip: lớp sai không bị cull nên luôn đếm, nhưng ca không clip giữ phép đếm đơn giản.
    if clips.is_empty() && kind != Kind::Cluster && rng.chance(0.06) {
        layers.push(invalid_layer(rng, origin, &mut tags)?);
    }
    Some(Case {
        scale_index,
        index,
        kind,
        layers,
        clips,
        tags,
    })
}

/// Ca `index` của scale thứ `scale_index`, tất định theo [`case_seed`]. Bộ sinh thử lại (cùng luồng ngẫu nhiên) khi
/// `PathBuilder` từ chối (vd. mọi điểm trùng nhau sau khi đặt giữa hai nút snap).
pub(super) fn generate(scale_index: usize, index: usize) -> Case {
    let mut rng = Rng::new(case_seed(scale_index, index));
    for _ in 0..64 {
        if let Some(case) = try_case(&mut rng, scale_index, index) {
            return case;
        }
    }
    panic!("seed 0x{SEED:x}: ca {scale_index}:{index} không dựng được sau 64 lần thử");
}

/// Ca được chọn bằng [`ONLY_ENV`], nếu có. Giá trị không phải Unicode, sai dạng hay ngoài miền là lỗi ([`only_from`]):
/// không để test chọn ca chạy mà không so ảnh nào.
pub(super) fn only_case() -> Option<(usize, usize)> {
    only_from(std::env::var(ONLY_ENV)).unwrap_or_else(|e| panic!("{e}"))
}

/// Ca được chọn từ giá trị đọc được của [`ONLY_ENV`]: không đặt là `Ok(None)`; không phải Unicode là lỗi (không coi như
/// không đặt, review pathb7-r2 mục 7); còn lại theo [`parse_only`].
pub(super) fn only_from(
    value: Result<String, std::env::VarError>,
) -> Result<Option<(usize, usize)>, String> {
    match value {
        Ok(v) => parse_only(&v).map(Some),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(raw)) => Err(format!(
            "{ONLY_ENV}={raw:?}: không phải Unicode, cần <chỉ số scale>:<chỉ số ca>, vd. 2:317"
        )),
    }
}

/// `<chỉ số scale>:<chỉ số ca>` với scale `< golden_cpu::SCALES.len()` và ca `< CASES_PER_SCALE`.
pub(super) fn parse_only(v: &str) -> Result<(usize, usize), String> {
    let parsed = v.split_once(':').and_then(|(s, i)| {
        Some((
            s.trim().parse::<usize>().ok()?,
            i.trim().parse::<usize>().ok()?,
        ))
    });
    match parsed {
        Some((s, i)) if s < golden_cpu::SCALES.len() && i < CASES_PER_SCALE => Ok((s, i)),
        Some(_) => Err(format!(
            "{ONLY_ENV}={v}: chỉ số scale phải < {}, chỉ số ca phải < {CASES_PER_SCALE}",
            golden_cpu::SCALES.len()
        )),
        None => Err(format!(
            "{ONLY_ENV}={v:?}: cần <chỉ số scale>:<chỉ số ca>, vd. 2:317"
        )),
    }
}
