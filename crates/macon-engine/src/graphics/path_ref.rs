//! Tham chiếu CPU của path, rasterize như phần cứng (WP-PATH b1, `changes/WP-PATH.md` 3.14, 6.1, 6.4; chỉ test).
//!
//! Đây là đích so của bộ vẽ path GPU ở các bước sau (G-1 ở 4 mẫu, G-2 ở 1 mẫu): cùng lưới tam giác, cùng vị trí mẫu, cùng
//! cách làm tròn. Golden 16 điểm `path_*` của `golden_cpu` giữ làm chuẩn nhìn mắt (G-3), không phải cổng.
//!
//! # Mô hình
//! 1. **Đỉnh.** Pixel (`f64`) → NDC `f32` như bộ vẽ ghi vào buffer (3.6: tính bằng `f64` rồi đổi `f32`) → pixel `f64` →
//!    snap về lưới `1/2^SNAP_BITS` px, làm tròn gần nhất (hoà về số chẵn). b0 đo trên llvmpipe home1: `b = 8`, gần nhất.
//! 2. **Hàm cạnh** nguyên `i128` trên toạ độ đã snap: không sai số ở cả miền `±MAX_PIXEL_COORD` (`i64` tràn, A.6).
//! 3. **Luật hoà top-left** (b0: llvmpipe theo top-left ở cả bốn ca cạnh): với tam giác xoay dương trong hệ y xuống,
//!    cạnh `u → v` gồm điểm nằm trên nó khi `dy < 0`, hoặc `dy = 0` và `dx > 0`. Tam giác suy biến (diện tích 0) không phủ.
//! 4. **Mẫu**: bốn vị trí chuẩn `(6,2) (14,6) (2,10) (10,14)`/16 ([`Mode::Msaa4`], cùng bảng
//!    `golden_cpu::STANDARD_POSITIONS` mà phép dò adapter dùng) hoặc tâm pixel ([`Mode::Aliased`]).
//! 5. **Trộn** từng tam giác theo thứ tự chỉ số, tại từng mẫu nó phủ: `dst = src + (1 − src.a) × dst` trong Linear
//!    premultiplied, lưu 8 bit như `Rgba8UnormSrgb` (RGB là mã sRGB, alpha tuyến tính). `src` do bên gọi cho theo pixel
//!    (màu đặc, hay `sample(tâm pixel)` của gradient): mọi mẫu của một pixel mà tam giác phủ nhận cùng `src`. Resolve:
//!    trung bình Linear của các mẫu, mã hoá 8 bit.
//! 6. **Khoảng trộn** (6.1): hai lượt nữa với ngưỡng làm tròn dời `−ε_q` (`lo`) và `+ε_q` (`hi`) ở mỗi lần lưu.
//!    `ε_q` RGB = [`EPS_Q_RGB`] (b0 đo 0,3997 trên llvmpipe); alpha = [`EPS_Q_ALPHA`].
//! 7. **Mẫu không chắc** (3.14): đỉnh gốc không chắc khi một toạ độ cách điểm giữa hai nút snap ít hơn
//!    `δ = 2^−22 × max(|x|, |y|, W, H)` px; đỉnh mới của phép cắt ([`Clipping::Exact`]) dùng cận riêng
//!    `δ_cắt = 2^−19 × M` ([`CLIP_SLACK`], `M` gồm cả toạ độ hai đỉnh cha); mẫu không chắc khi cách một **cạnh biên** có
//!    đầu mút không chắc ít hơn `r = √2 × 2^−b × ⌊1 + δ / 2^−b⌋` px (`δ_cắt` thay `δ` ở đỉnh mới). Cạnh trong = cặp chỉ số
//!    thuộc đúng hai tam giác không suy biến mà hai đỉnh còn lại nằm ở hai phía khác nhau, khác 0; mọi cạnh khác là cạnh
//!    biên ([`EdgeKind`]).
//!
//! # Tiền đề
//! Tham chiếu chỉ đúng trên adapter có đủ bốn điều (3.14): bốn mẫu ở vị trí chuẩn, snap `1/2^b` gần nhất, một luật hoà cố
//! định, và tam giác có đỉnh ngoài khối cắt NDC được xử lý theo đúng một mô hình [`Clipping`]: rasterize nguyên
//! ([`Clipping::None`]) hay cắt theo khối cắt rồi snap đỉnh mới ([`Clipping::Exact`]). Mô hình cắt không chọn theo tên
//! adapter: Oracle 1 của bộ ngẫu nhiên chạy phép dò `clipping_on` trên chính device trước khi so (tam giác có đỉnh ngoài
//! đích; mô hình khớp ảnh GPU được chọn, bốn phán quyết không cùng một mô hình thì đỏ). Các tham chiếu khác (`path_raster`:
//! golden, `path_tests`, `path_paint_tests`) dùng [`Clipping::None`]; với tam giác nằm hẳn trong khối cắt hai mô hình cho
//! cùng raster. Đo trên llvmpipe home1: snap, luật hoà, `ε_q` (b0) và cắt (b7 fix1, `changes/WP-PATH.md` mục 10); WARP,
//! lavapipe CI và RTX chưa đo snap, luật hoà hay `ε_q` (phép dò cắt chạy trên hai adapter CI từ b7 fix1).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::geometry::{Color, Point};
use crate::graphics::golden_cpu::{SAMPLE_UNIT, STANDARD_POSITIONS};
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, RadialGradient, Spread};
use crate::graphics::path::{
    FillRule, LineCap, LineJoin, Mesh, Path, PathBuilder, PathStyle, StrokeStyle, offset_pixels,
};

/// Số bit điểm con của snap đỉnh (b0, llvmpipe home1: `b = 8`, làm tròn gần nhất).
pub(crate) const SNAP_BITS: u32 = 8;
/// Số nút snap mỗi pixel.
pub(crate) const NODES: i64 = 1 << SNAP_BITS;
/// `ε_q` của một lần lưu RGB sRGB 8 bit sau trộn (mã): b0 đo 0,3997 trên llvmpipe home1 (mục 10 (5), A.12). Làm tròn lên
/// 0,40 là số A.12 dùng để tính lại khoảng trộn.
pub(crate) const EPS_Q_RGB: f64 = 0.40;
/// `ε_q` của alpha (lưu tuyến tính): b0 đo sai số lớn nhất 0,5 đúng ở điểm giữa, tức làm tròn gần nhất với hoà đi về một
/// trong hai phía. `lo`/`hi` dùng `ceil(x − 0,5)` và `floor(x + 0,5)` nên đã gồm cả hai cách hoà; không cần dời thêm.
pub(crate) const EPS_Q_ALPHA: f64 = 0.0;
/// Dung sai G-1/G-2 mỗi kênh (mã 8 bit), như mọi golden: không nới (6.1).
pub(crate) const PIXEL_TOLERANCE: u8 = 3;
/// Số lần trộn mỗi mẫu tối đa mà 3/255 có bằng chứng (A.7, A.12: lệch 1, 2, 3, 4 mã sau 1..4 lần); nhiều hơn thì pixel còn
/// được qua nếu nằm trong khoảng trộn ± 1.
pub(crate) const MAX_BLENDS_AT_TOLERANCE: u16 = 2;
/// Trần tỉ lệ mẫu không chắc trên mẫu cách cạnh biên ≤ 1 px, cho tập golden (6 ô × 4 scale × 2 chế độ, 3.14). Không phải
/// tính chất của mọi path (phản ví dụ 24,8 % ở A.6).
pub(crate) const MAX_UNCERTAIN_RATIO: f64 = 0.01;

/// Chế độ lấy mẫu của tham chiếu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Một mẫu ở tâm pixel (`Msaa::Off`, G-2).
    Aliased,
    /// Bốn mẫu ở vị trí chuẩn (`Msaa::X4`/`Auto`, G-1).
    Msaa4,
}

const fn standard_offsets() -> [[i64; 2]; 4] {
    let mut out = [[0; 2]; 4];
    let mut i = 0;
    while i < 4 {
        out[i] = [
            STANDARD_POSITIONS[i].0 as i64 * (NODES / SAMPLE_UNIT),
            STANDARD_POSITIONS[i].1 as i64 * (NODES / SAMPLE_UNIT),
        ];
        i += 1;
    }
    out
}

const MSAA4_OFFSETS: [[i64; 2]; 4] = standard_offsets();
const CENTRE_OFFSET: [[i64; 2]; 1] = [[NODES / 2, NODES / 2]];

impl Mode {
    /// Cả hai chế độ.
    pub(crate) const ALL: [Mode; 2] = [Mode::Msaa4, Mode::Aliased];

    /// Vị trí mẫu trong pixel, đơn vị 1/[`NODES`] px từ góc trên-trái, theo chỉ số mẫu.
    pub(crate) fn offsets(self) -> &'static [[i64; 2]] {
        match self {
            Mode::Aliased => &CENTRE_OFFSET,
            Mode::Msaa4 => &MSAA4_OFFSETS,
        }
    }

    /// Số mẫu mỗi pixel.
    pub(crate) fn count(self) -> usize {
        self.offsets().len()
    }

    /// Tên ngắn cho log.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Mode::Aliased => "Off",
            Mode::Msaa4 => "X4",
        }
    }
}

/// Đích vẽ (pixel vật lý).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl Target {
    pub(crate) const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    pub(crate) fn pixels(self) -> usize {
        self.width as usize * self.height as usize
    }
}

/// NDC `f32` của điểm pixel `p` như bộ vẽ ghi vào buffer đỉnh (3.6): tính bằng `f64`, y lật, rồi đổi `f32`.
pub(crate) fn to_ndc(p: [f64; 2], target: Target) -> [f32; 2] {
    let (w, h) = (f64::from(target.width), f64::from(target.height));
    [(p[0] / w * 2.0 - 1.0) as f32, (1.0 - p[1] / h * 2.0) as f32]
}

/// Pixel `f64` của NDC `f32` (phép ngược của [`to_ndc`], tính bằng `f64`).
pub(crate) fn ndc_to_pixel(ndc: [f32; 2], target: Target) -> [f64; 2] {
    let (w, h) = (f64::from(target.width), f64::from(target.height));
    [
        (f64::from(ndc[0]) + 1.0) * 0.5 * w,
        (1.0 - f64::from(ndc[1])) * 0.5 * h,
    ]
}

/// Toạ độ pixel `v` snap về nút gần nhất (đơn vị 1/[`NODES`] px), hoà về số chẵn.
pub(crate) fn snap(v: f64) -> i64 {
    (v * NODES as f64).round_ties_even() as i64
}

/// `δ` của 3.14 (px): sai số tối đa khi GPU đổi NDC `f32` về pixel bằng `f32` thay vì `f64`.
fn rounding_slack(p: [f64; 2], target: Target) -> f64 {
    let largest = p[0]
        .abs()
        .max(p[1].abs())
        .max(f64::from(target.width))
        .max(f64::from(target.height));
    2.0_f64.powi(-22) * largest
}

/// Toạ độ `c` (px) cách điểm giữa hai nút snap ít hơn `slack` px: GPU có thể snap sang nút bên kia.
fn near_half_node(c: f64, slack: f64) -> bool {
    let fraction = (c * NODES as f64).rem_euclid(1.0);
    (fraction - 0.5).abs() / (NODES as f64) < slack
}

/// Hàm cạnh của `a → b` tại `p` (đơn vị nút), chính xác bằng `i128`: dương ở phía phải khi nhìn theo `a → b` (y xuống).
pub(crate) fn edge_function(a: [i64; 2], b: [i64; 2], p: [i64; 2]) -> i128 {
    let d = |u: i64, v: i64| i128::from(u) - i128::from(v);
    d(b[0], a[0]) * d(p[1], a[1]) - d(b[1], a[1]) * d(p[0], a[0])
}

/// Tam giác xoay dương (hàm cạnh dương ở trong), hay `None` nếu suy biến.
fn oriented(tri: [[i64; 2]; 3]) -> Option<[[i64; 2]; 3]> {
    let [a, b, c] = tri;
    match edge_function(a, b, c).signum() {
        0 => None,
        1 => Some([a, b, c]),
        _ => Some([a, c, b]),
    }
}

/// Cạnh `u → v` của tam giác xoay dương gồm điểm nằm trên nó (top-left: `dy < 0`, hoặc `dy = 0` và `dx > 0`).
fn owns_edge(u: [i64; 2], v: [i64; 2]) -> bool {
    let (dx, dy) = (v[0] - u[0], v[1] - u[1]);
    dy < 0 || (dy == 0 && dx > 0)
}

/// Tam giác xoay dương `t` phủ `p` theo luật top-left.
fn inside_oriented(t: [[i64; 2]; 3], p: [i64; 2]) -> bool {
    (0..3).all(|k| {
        let (u, v) = (t[k], t[(k + 1) % 3]);
        let e = edge_function(u, v, p);
        e > 0 || (e == 0 && owns_edge(u, v))
    })
}

/// Khoảng cách Euclid từ `p` tới đoạn `a–b` (cùng đơn vị).
fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (ax, ay) = (b[0] - a[0], b[1] - a[1]);
    let len2 = ax * ax + ay * ay;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * ax + (p[1] - a[1]) * ay) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * ax).hypot(p[1] - a[1] - t * ay)
}

/// Lệch lớn nhất giữa các kênh của hai pixel.
fn max_diff(a: [u8; 4], b: [u8; 4]) -> u8 {
    a.iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(y))
        .max()
        .unwrap_or(0)
}

/// Loại cạnh (cặp chỉ số không thứ tự) của lưới; mọi loại trừ [`EdgeKind::Interior`] là cạnh biên.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EdgeKind {
    /// Đúng hai tam giác không suy biến, hai đỉnh còn lại ở hai phía khác nhau, khác 0: dời cạnh không đổi bội.
    Interior,
    /// Một tam giác.
    Single,
    /// Hai tam giác không suy biến cùng một phía (A.6: bội 0 một bên, 2 bên kia).
    SameSide,
    /// Ba tam giác trở lên.
    Crowded,
    /// Hai tam giác, ít nhất một suy biến.
    Degenerate,
}

/// Một cạnh của lưới.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Edge {
    pub(crate) a: u32,
    pub(crate) b: u32,
    pub(crate) kind: EdgeKind,
}

/// Lưới đã đổi về nút snap, kèm cạnh đã phân loại và độ chắc của từng đỉnh.
#[derive(Debug, Clone)]
pub(crate) struct Raster {
    target: Target,
    vertices: Vec<[i64; 2]>,
    unsure: Vec<bool>,
    /// Bán kính `r` của mẫu không chắc quanh cạnh có đỉnh này (đơn vị nút).
    reach: Vec<f64>,
    triangles: Vec<[u32; 3]>,
    edges: Vec<Edge>,
}

/// Mẫu không chắc và mẫu gần cạnh biên (≤ 1 px), theo chỉ số mẫu `(y × W + x) × số mẫu + i`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Uncertainty {
    pub(crate) uncertain: Vec<bool>,
    pub(crate) near: Vec<bool>,
}

impl Uncertainty {
    /// `(số mẫu không chắc, số mẫu cách cạnh biên ≤ 1 px)`.
    pub(crate) fn counts(&self) -> (usize, usize) {
        (
            self.uncertain.iter().filter(|&&u| u).count(),
            self.near.iter().filter(|&&n| n).count(),
        )
    }
}

impl Raster {
    /// Lưới từ đỉnh pixel `positions` và `indices` (bộ ba), trên `target`.
    pub(crate) fn from_pixels(positions: &[[f64; 2]], indices: &[u32], target: Target) -> Self {
        assert_eq!(indices.len() % 3, 0, "chỉ số theo bộ ba");
        let mut vertices = Vec::with_capacity(positions.len());
        let mut unsure = Vec::with_capacity(positions.len());
        let mut reach = Vec::with_capacity(positions.len());
        for &p in positions {
            let q = ndc_to_pixel(to_ndc(p, target), target);
            let slack = rounding_slack(q, target);
            vertices.push([snap(q[0]), snap(q[1])]);
            unsure.push(near_half_node(q[0], slack) || near_half_node(q[1], slack));
            reach.push(std::f64::consts::SQRT_2 * (1.0 + slack * NODES as f64).floor());
        }
        let triangles = indices.as_chunks::<3>().0.to_vec();
        let edges = classify(&vertices, &triangles);
        Self {
            target,
            vertices,
            unsure,
            reach,
            triangles,
            edges,
        }
    }

    /// Lưới của lyon ([`Mesh`], pixel `f32`).
    pub(crate) fn from_mesh(mesh: &Mesh, target: Target) -> Self {
        let positions: Vec<[f64; 2]> = mesh
            .positions
            .iter()
            .map(|p| [f64::from(p[0]), f64::from(p[1])])
            .collect();
        Self::from_pixels(&positions, &mesh.indices, target)
    }

    /// Như [`Raster::from_pixels`], rồi đưa mọi tam giác có đỉnh ngoài khối cắt NDC `|x|, |y| ≤ 1` qua `clipping` (b7 fix1,
    /// 3.14): tam giác nằm hẳn ngoài một mặt bị bỏ, tam giác cắt qua mặt thành đa giác (Sutherland–Hodgman, mặt `x ≤ 1`,
    /// `x ≥ −1`, `y ≤ 1`, `y ≥ −1` theo thứ tự đó) rồi quạt từ đỉnh đầu. Đỉnh mới: giao điểm tính từ đỉnh ngoài về đỉnh
    /// trong (`out + t × (in − out)`, `t = dp_out / (dp_out − dp_in)`), đổi về pixel, snap như đỉnh gốc; cùng cạnh cắt
    /// cùng mặt cho cùng một đỉnh mới (chung chỉ số). Đỉnh mới **không chắc** khi một toạ độ cách điểm giữa hai nút ít hơn
    /// [`CLIP_SLACK`] × `max(|toạ độ| của nó và hai đỉnh cha, W, H)`: cận sai số `f32` của phép giao, không phải của phép
    /// đổi viewport.
    pub(crate) fn from_pixels_clipped(
        positions: &[[f64; 2]],
        indices: &[u32],
        target: Target,
        clipping: Clipping,
    ) -> Self {
        let mut raster = Self::from_pixels(positions, indices, target);
        if clipping == Clipping::None {
            return raster;
        }
        let ndc: Vec<[f32; 2]> = positions.iter().map(|&p| to_ndc(p, target)).collect();
        let size = ndc
            .iter()
            .map(|&v| {
                let q = ndc_to_pixel(v, target);
                q[0].abs().max(q[1].abs())
            })
            .collect();
        let mut clipper = Clipper {
            clipping,
            target,
            exact: ndc.iter().map(|v| v.map(f64::from)).collect(),
            ndc,
            size,
            raster: &mut raster,
            shared: BTreeMap::new(),
        };
        let mut triangles = Vec::new();
        for tri in indices.as_chunks::<3>().0 {
            clipper.triangle(*tri, &mut triangles);
        }
        raster.triangles = triangles;
        raster.edges = classify(&raster.vertices, &raster.triangles);
        raster
    }

    pub(crate) fn target(&self) -> Target {
        self.target
    }

    pub(crate) fn vertices(&self) -> &[[i64; 2]] {
        &self.vertices
    }

    pub(crate) fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// Có đỉnh nào không chắc không.
    pub(crate) fn any_unsure(&self) -> bool {
        self.unsure.iter().any(|&u| u)
    }

    /// `r` lớn nhất (px).
    pub(crate) fn max_reach_px(&self) -> f64 {
        self.reach.iter().copied().fold(0.0, f64::max) / NODES as f64
    }

    /// Gọi `f(tam giác, x, y, mẫu)` cho mọi mẫu trong đích mà mỗi tam giác phủ, theo thứ tự chỉ số.
    pub(crate) fn for_each_cover(&self, mode: Mode, mut f: impl FnMut(usize, u32, u32, usize)) {
        let offsets = mode.offsets();
        for (t, tri) in self.triangles.iter().enumerate() {
            let Some(tri) = oriented(tri.map(|i| self.vertices[i as usize])) else {
                continue;
            };
            let Some((x0, x1, y0, y1)) = self.pixel_span(tri.map(|v| v[0]), tri.map(|v| v[1]), 0)
            else {
                continue;
            };
            for y in y0..=y1 {
                for x in x0..=x1 {
                    for (s, o) in offsets.iter().enumerate() {
                        let p = [i64::from(x) * NODES + o[0], i64::from(y) * NODES + o[1]];
                        if inside_oriented(tri, p) {
                            f(t, x, y, s);
                        }
                    }
                }
            }
        }
    }

    /// Pixel của đích mà hộp bao của các toạ độ nút `xs`, `ys`, nới `pad` nút, chạm tới: `(x0, x1, y0, y1)` gồm hai đầu.
    fn pixel_span<const N: usize>(
        &self,
        xs: [i64; N],
        ys: [i64; N],
        pad: i64,
    ) -> Option<(u32, u32, u32, u32)> {
        let span = |v: [i64; N], size: u32| {
            let lo = (v.iter().copied().min()? - pad).div_euclid(NODES).max(0);
            let hi = (v.iter().copied().max()? + pad)
                .div_euclid(NODES)
                .min(i64::from(size) - 1);
            (lo <= hi).then_some((lo as u32, hi as u32))
        };
        let (x0, x1) = span(xs, self.target.width)?;
        let (y0, y1) = span(ys, self.target.height)?;
        Some((x0, x1, y0, y1))
    }

    /// Bội tại từng mẫu (số tam giác phủ mẫu đó).
    pub(crate) fn multiplicity(&self, mode: Mode) -> Vec<u16> {
        let n = mode.count();
        let width = self.target.width as usize;
        let mut out = vec![0_u16; self.target.pixels() * n];
        self.for_each_cover(mode, |_, x, y, s| {
            let i = (y as usize * width + x as usize) * n + s;
            out[i] = out[i].saturating_add(1);
        });
        out
    }

    /// Mẫu không chắc và mẫu gần cạnh biên của lưới này.
    pub(crate) fn uncertainty(&self, mode: Mode) -> Uncertainty {
        let n = mode.count();
        let samples = self.target.pixels() * n;
        let mut out = Uncertainty {
            uncertain: vec![false; samples],
            near: vec![false; samples],
        };
        let width = self.target.width as usize;
        let one_pixel = NODES as f64;
        for edge in self.edges.iter().filter(|e| e.kind != EdgeKind::Interior) {
            let (ia, ib) = (edge.a as usize, edge.b as usize);
            let (a, b) = (self.vertices[ia], self.vertices[ib]);
            let risky = self.unsure[ia] || self.unsure[ib];
            let r = self.reach[ia].max(self.reach[ib]);
            let Some((x0, x1, y0, y1)) = self.pixel_span([a[0], b[0]], [a[1], b[1]], NODES) else {
                continue;
            };
            let (af, bf) = (a.map(|v| v as f64), b.map(|v| v as f64));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    for (s, o) in mode.offsets().iter().enumerate() {
                        let p = [
                            (i64::from(x) * NODES + o[0]) as f64,
                            (i64::from(y) * NODES + o[1]) as f64,
                        ];
                        let d = segment_distance(p, af, bf);
                        if d <= one_pixel {
                            let i = (y as usize * width + x as usize) * n + s;
                            out.near[i] = true;
                            out.uncertain[i] |= risky && d < r;
                        }
                    }
                }
            }
        }
        out
    }
}

/// Phân loại mọi cặp chỉ số (không thứ tự, hai đầu khác nhau) theo các tam giác dùng nó (3.14).
fn classify(vertices: &[[i64; 2]], triangles: &[[u32; 3]]) -> Vec<Edge> {
    let mut uses: BTreeMap<(u32, u32), Vec<(usize, u32)>> = BTreeMap::new();
    for (t, tri) in triangles.iter().enumerate() {
        for k in 0..3 {
            let (u, v, w) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
            if u != v {
                uses.entry((u.min(v), u.max(v))).or_default().push((t, w));
            }
        }
    }
    let at = |i: u32| vertices[i as usize];
    let degenerate = |t: usize| {
        let [a, b, c] = triangles[t].map(at);
        edge_function(a, b, c) == 0
    };
    uses.into_iter()
        .map(|((a, b), list)| {
            let kind = match list.as_slice() {
                [_] => EdgeKind::Single,
                [(t0, w0), (t1, w1)] => {
                    if degenerate(*t0) || degenerate(*t1) {
                        EdgeKind::Degenerate
                    } else {
                        // Không suy biến nên hai dấu đều khác 0.
                        let side = |w: u32| edge_function(at(a), at(b), at(w)).signum();
                        if side(*w0) != side(*w1) {
                            EdgeKind::Interior
                        } else {
                            EdgeKind::SameSide
                        }
                    }
                }
                _ => EdgeKind::Crowded,
            };
            Edge { a, b, kind }
        })
        .collect()
}

/// Cách đưa tam giác có đỉnh ngoài khối cắt NDC `|x|, |y| ≤ 1` (đích, vì viewport là cả đích) vào raster (b7 fix1,
/// `changes/WP-PATH.md` mục 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Clipping {
    /// Rasterize cả tam giác, đỉnh ngoài đích snap như đỉnh trong (mô hình b1; adapter không cắt trong miền của bộ ngẫu
    /// nhiên, vd. có guard band).
    None,
    /// Cắt theo bốn mặt của khối cắt; giao điểm tính bằng `f64` từ NDC `f32` của đỉnh, đổi về pixel bằng `f64`. Mô hình
    /// của Oracle 1 trên adapter mà phép dò thấy cắt (llvmpipe, mục 10 b7 fix1).
    Exact,
    /// Như [`Clipping::Exact`] nhưng mọi phép tính bằng `f32` theo thứ tự: `dp = (a·x + b·y) + 1` với mặt `(a, b)`,
    /// `t`, `out + t × (in − out)`, pixel `x × (W/2) + W/2` và `y × (−H/2) + H/2` (viewport lật y). Chỉ để đối chiếu
    /// (thí nghiệm H2): cho cùng kết quả với `Exact` trên 2.000 ca.
    Float,
}

/// Cận tương đối của sai số khi GPU tính đỉnh mới của phép cắt bằng `f32` (3.14, b7 fix1): `2^−19`. Chuỗi `dp` (1 làm
/// tròn mỗi đầu), `dp_out − dp_in` (1, không triệt tiêu vì hai dấu ngược nhau), `t` (1), `in − out` (1), `t × (…)` (1),
/// `out + …` (1), rồi `× W/2` và `+ W/2` (2): lệch so với giao điểm chính xác ≤ `6u·|in − out| + 3u·M ≤ 15u·M` px với
/// `u = 2^−24` và `M = max(|toạ độ| của hai đỉnh cha và đỉnh mới, W, H)` (vì `|in − out| ≤ 2M`); `15u < 2^−20`, nhân 2
/// dự phòng như `δ` của đỉnh gốc.
///
/// Cận này lớn hơn `δ = 2^−22 × M` của đỉnh gốc 8 lần, và `M` gồm cả toạ độ đỉnh cha (ngoài đích). Vì vậy miền chính xác
/// của đỉnh gốc (mọi toạ độ và cỡ đích `≤ 2^13` px ⇒ `δ ≤ 2^−9` px, đỉnh trên lưới 1/4 px luôn chắc, `r = √2` nút) **không**
/// áp cho đỉnh mới: ở `M = 2^13` px, `δ_cắt = 2^−6` px = 4 nút và `r = 5√2` nút; đỉnh mới không nằm trên lưới nên không có
/// bảo đảm "luôn chắc" nào (review pathb7-r2).
pub(crate) const CLIP_SLACK: f64 = 1.0 / (1u64 << 19) as f64;

/// Mặt cắt `(a, b)`: điểm NDC `(x, y)` (w = 1) ở trong khi `a·x + b·y + 1 ≥ 0`.
const CLIP_PLANES: [(f32, f32); 4] = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)];

/// Trạng thái cắt của [`Raster::from_pixels_clipped`]: NDC của mọi đỉnh (gốc và mới), đỉnh mới ghi thẳng vào raster.
struct Clipper<'a> {
    clipping: Clipping,
    target: Target,
    ndc: Vec<[f32; 2]>,
    exact: Vec<[f64; 2]>,
    /// `max(|x|, |y|)` (px) của từng đỉnh và mọi đỉnh cha của nó: thang của sai số phép giao.
    size: Vec<f64>,
    raster: &'a mut Raster,
    /// Đỉnh mới theo `(mặt, đỉnh ngoài, đỉnh trong)`.
    shared: BTreeMap<(usize, u32, u32), u32>,
}

impl Clipper<'_> {
    /// `dp` của đỉnh `v` với mặt `k`: âm là ngoài.
    fn dp(&self, k: usize, v: u32) -> f64 {
        let (a, b) = CLIP_PLANES[k];
        match self.clipping {
            Clipping::Float => {
                let [x, y] = self.ndc[v as usize];
                f64::from((a * x + b * y) + 1.0)
            }
            _ => {
                let [x, y] = self.exact[v as usize];
                f64::from(a) * x + f64::from(b) * y + 1.0
            }
        }
    }

    fn outcode(&self, v: u32) -> u8 {
        (0..4).fold(0, |m, k| m | (u8::from(self.dp(k, v) < 0.0) << k))
    }

    /// Đỉnh mới trên mặt `k` giữa đỉnh ngoài `out` và đỉnh trong `inn` (`dp` của chúng `d_out < 0 ≤ d_in` hay ngược lại
    /// theo luật dấu của bộ cắt).
    fn intersect(&mut self, k: usize, out: u32, inn: u32, d_out: f64, d_in: f64) -> u32 {
        if let Some(&v) = self.shared.get(&(k, out, inn)) {
            return v;
        }
        let (w, h) = (f64::from(self.target.width), f64::from(self.target.height));
        let (ndc, exact, pixel) = match self.clipping {
            Clipping::Float => {
                let t = (d_out as f32) / ((d_out as f32) - (d_in as f32));
                let (o, i) = (self.ndc[out as usize], self.ndc[inn as usize]);
                let p = [o[0] + t * (i[0] - o[0]), o[1] + t * (i[1] - o[1])];
                let (sx, sy) = (
                    self.target.width as f32 * 0.5,
                    self.target.height as f32 * 0.5,
                );
                let q = [p[0] * sx + sx, p[1] * -sy + sy];
                (p, p.map(f64::from), q.map(f64::from))
            }
            _ => {
                let t = d_out / (d_out - d_in);
                let (o, i) = (self.exact[out as usize], self.exact[inn as usize]);
                let p = [o[0] + t * (i[0] - o[0]), o[1] + t * (i[1] - o[1])];
                (
                    p.map(|c| c as f32),
                    p,
                    [(p[0] + 1.0) * 0.5 * w, (1.0 - p[1]) * 0.5 * h],
                )
            }
        };
        let size = self.size[out as usize]
            .max(self.size[inn as usize])
            .max(pixel[0].abs())
            .max(pixel[1].abs());
        let slack = CLIP_SLACK * size.max(w).max(h);
        let raster = &mut *self.raster;
        let v = raster.vertices.len() as u32;
        raster.vertices.push([snap(pixel[0]), snap(pixel[1])]);
        raster
            .unsure
            .push(near_half_node(pixel[0], slack) || near_half_node(pixel[1], slack));
        raster
            .reach
            .push(std::f64::consts::SQRT_2 * (1.0 + slack * NODES as f64).floor());
        self.ndc.push(ndc);
        self.exact.push(exact);
        self.size.push(size);
        self.shared.insert((k, out, inn), v);
        v
    }

    /// Cắt tam giác `tri` và nối các tam giác kết quả vào `out` (Sutherland–Hodgman, quạt từ đỉnh đầu). Luật dấu chép theo
    /// bộ cắt của Mesa (`DIFFERENT_SIGNS` của `draw_pipe_clip.c`; chưa đối chiếu lại với mã nguồn, b7 fix1 và fix3): giữ
    /// đỉnh có `dp ≥ 0`, tạo đỉnh mới khi `d · d_prev ≤ 0` và `d ≠ d_prev`. Một đầu nằm đúng trên mặt (`dp = 0`) vì vậy
    /// sinh thêm đỉnh trùng vị trí (khác chỉ số; `t = 0` khi vào, `t = 1` khi ra) và tam giác suy biến trong quạt: giữ có
    /// chủ đích (review pathb7-r2 mục 2). Tam giác suy biến không phủ mẫu nào nên độ phủ không đổi. Đỉnh trùng mang cận
    /// [`CLIP_SLACK`] theo cả đỉnh cha: với `t = 1` GPU tính `out + 1 × (in − out)` bằng `f32`, có thể lệch khỏi đỉnh gốc
    /// tới cỡ `ulp` của đỉnh cha ở xa, mà `δ` của đỉnh gốc không tính đỉnh cha; bỏ đỉnh trùng là bỏ cận đó. Cái giá là
    /// cạnh biên thừa (loại thêm, không bớt). Trên 2.000 ca của bộ ngẫu nhiên: 0 lần (b7 fix3).
    fn triangle(&mut self, tri: [u32; 3], out: &mut Vec<[u32; 3]>) {
        let codes = tri.map(|v| self.outcode(v));
        let any = codes[0] | codes[1] | codes[2];
        if any == 0 {
            out.push(tri);
            return;
        }
        if codes[0] & codes[1] & codes[2] != 0 {
            return;
        }
        let mut poly = tri.to_vec();
        for k in (0..4).filter(|k| any & (1 << k) != 0) {
            let n = poly.len();
            if n < 3 {
                return;
            }
            let mut next = Vec::with_capacity(n + 1);
            let (mut prev, mut d_prev) = (poly[0], self.dp(k, poly[0]));
            for i in 1..=n {
                let v = poly[i % n];
                let d = self.dp(k, v);
                if d_prev >= 0.0 {
                    next.push(prev);
                }
                if d * d_prev <= 0.0 && d - d_prev != 0.0 {
                    let new = if d < 0.0 {
                        self.intersect(k, v, prev, d, d_prev)
                    } else {
                        self.intersect(k, prev, v, d_prev, d)
                    };
                    next.push(new);
                }
                (prev, d_prev) = (v, d);
            }
            poly = next;
        }
        for i in 2..poly.len() {
            out.push([poly[0], poly[i - 1], poly[i]]);
        }
    }
}

/// Cách làm tròn khi lưu một kênh 8 bit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Round {
    /// Gần nhất (`floor(x + 0,5)`): tham chiếu.
    Mid,
    /// Ngưỡng dời `−ε_q`: `ceil(x − 0,5 − ε_q)`.
    Lo,
    /// Ngưỡng dời `+ε_q`: `floor(x + 0,5 + ε_q)`.
    Hi,
    /// RGB `floor(x + 0,5 + o)`, alpha gần nhất: mô hình GPU có sai số làm tròn `o` (chỉ test).
    Offset(f64),
}

/// sRGB (0..1) → Linear.
fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear (kẹp 0..1) → mã sRGB chưa làm tròn (0..255).
fn encode(l: f64) -> f64 {
    let l = l.clamp(0.0, 1.0);
    let s = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    s * 255.0
}

/// Linear của mã sRGB 8 bit (bảng 256 mục).
fn decode(code: u8) -> f64 {
    static TABLE: OnceLock<[f64; 256]> = OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|i| srgb_to_linear(i as f64 / 255.0)))
        [usize::from(code)]
}

/// Lưu giá trị `x` (mã chưa làm tròn) thành 8 bit theo `round`; `eps` là `ε_q` của kênh.
fn quantize(x: f64, eps: f64, round: Round, alpha: bool) -> u8 {
    let v = match round {
        Round::Mid => (x + 0.5).floor(),
        Round::Lo => (x - 0.5 - eps).ceil(),
        Round::Hi => (x + 0.5 + eps).floor(),
        Round::Offset(o) => (x + 0.5 + if alpha { 0.0 } else { o }).floor(),
    };
    v.clamp(0.0, 255.0) as u8
}

/// Màu đặc `color` thành Linear premultiplied `f64`.
pub(crate) fn solid(color: Color) -> [f64; 4] {
    let a = f64::from(color.a);
    let l = |c: f32| srgb_to_linear(f64::from(c)) * a;
    [l(color.r), l(color.g), l(color.b), a]
}

/// Một lần trộn source-over tại một mẫu rồi lưu 8 bit (RGB mã sRGB, alpha tuyến tính) theo `round`.
pub(crate) fn blend(src: [f64; 4], dst: [u8; 4], round: Round) -> [u8; 4] {
    let keep = 1.0 - src[3];
    let rgb = |i: usize| {
        quantize(
            encode(src[i] + keep * decode(dst[i])),
            EPS_Q_RGB,
            round,
            false,
        )
    };
    let alpha = 255.0 * (src[3] + keep * f64::from(dst[3]) / 255.0);
    [
        rgb(0),
        rgb(1),
        rgb(2),
        quantize(alpha, EPS_Q_ALPHA, round, true),
    ]
}

/// Resolve: trung bình Linear các mẫu, mã hoá 8 bit gần nhất.
pub(crate) fn resolve(samples: &[[u8; 4]]) -> [u8; 4] {
    let n = samples.len() as f64;
    let rgb = |c: usize| {
        let mean = samples.iter().map(|s| decode(s[c])).sum::<f64>() / n;
        quantize(encode(mean), 0.0, Round::Mid, false)
    };
    let alpha = samples.iter().map(|s| f64::from(s[3])).sum::<f64>() / n;
    [
        rgb(0),
        rgb(1),
        rgb(2),
        quantize(alpha, 0.0, Round::Mid, true),
    ]
}

/// Kết quả so ảnh GPU với tham chiếu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Comparison {
    /// Pixel đã so.
    pub(crate) compared: usize,
    /// Pixel có mẫu không chắc (không so, đếm).
    pub(crate) excluded: usize,
    /// Pixel có mẫu cách cạnh biên ≤ 1 px (ở `Off`: tâm pixel), gồm cả pixel bị loại: mẫu số của cổng loại G-2 (6.1).
    /// Mẫu không chắc luôn cách cạnh biên ≤ 1 px, nên `excluded ≤ near`.
    pub(crate) near: usize,
    /// Pixel lệch > 3/255 nhưng nằm trong khoảng trộn ± 1 (chỉ khi có mẫu nhận > 2 lần trộn).
    pub(crate) interval_only: usize,
    /// Pixel ngoài dung sai: `(x, y, GPU, tham chiếu)`.
    pub(crate) failures: Vec<(u32, u32, [u8; 4], [u8; 4])>,
}

impl Comparison {
    /// Cổng loại của G-2 trên một mục golden (6.1, 3.14): pixel bị loại ≤ 1 % số tâm pixel cách cạnh biên ≤ 1 px.
    pub(crate) fn exclusion_within_gate(&self) -> bool {
        self.excluded * 100 <= self.near
    }
}

/// Ảnh tham chiếu đang dựng: ba lượt lưu (`mid`, `lo`, `hi`), số lần trộn, bội và mặt nạ không chắc của từng mẫu.
#[derive(Debug, Clone)]
pub(crate) struct Frame {
    target: Target,
    mode: Mode,
    mid: Vec<[u8; 4]>,
    lo: Vec<[u8; 4]>,
    hi: Vec<[u8; 4]>,
    blends: Vec<u16>,
    coverage: Vec<u16>,
    uncertain: Vec<bool>,
    near: Vec<bool>,
}

impl Frame {
    /// Đích `target` ở `mode`, mọi mẫu bắt đầu bằng `background` (mã như đích: RGB sRGB, alpha tuyến tính).
    pub(crate) fn new(target: Target, mode: Mode, background: [u8; 4]) -> Self {
        let samples = target.pixels() * mode.count();
        Self {
            target,
            mode,
            mid: vec![background; samples],
            lo: vec![background; samples],
            hi: vec![background; samples],
            blends: vec![0; samples],
            coverage: vec![0; samples],
            uncertain: vec![false; samples],
            near: vec![false; samples],
        }
    }

    /// Vẽ `raster` với màu nguồn `source(x, y)` (Linear premultiplied, theo pixel).
    pub(crate) fn draw(&mut self, raster: &Raster, source: &dyn Fn(u32, u32) -> [f64; 4]) {
        self.draw_in(raster, source, None);
    }

    /// Như [`Frame::draw`] dưới scissor `scissor` (pixel `[x0, x1) × [y0, y1)`, như scissor của GPU): nguồn ngoài scissor là
    /// `[0; 4]` (premultiplied trong suốt: `mid`/`lo`/`hi` không đổi nhưng mẫu vẫn đếm một lần trộn và một lần phủ), và mẫu
    /// không chắc, mẫu gần cạnh biên của `raster` chỉ hợp vào ảnh trong scissor: cạnh của lớp ở chỗ lớp bị cắt không loại
    /// pixel của lớp khác (review pathb7-r2).
    pub(crate) fn draw_scissored(
        &mut self,
        raster: &Raster,
        source: &dyn Fn(u32, u32) -> [f64; 4],
        scissor: [i64; 4],
    ) {
        self.draw_in(raster, source, Some(scissor));
    }

    fn draw_in(
        &mut self,
        raster: &Raster,
        source: &dyn Fn(u32, u32) -> [f64; 4],
        scissor: Option<[i64; 4]>,
    ) {
        assert_eq!(raster.target, self.target, "lưới và ảnh phải cùng đích");
        let inside = |x: u32, y: u32| {
            scissor.is_none_or(|s| {
                let (x, y) = (i64::from(x), i64::from(y));
                s[0] <= x && x < s[2] && s[1] <= y && y < s[3]
            })
        };
        let source = |x: u32, y: u32| {
            if inside(x, y) { source(x, y) } else { [0.0; 4] }
        };
        let (mode, width) = (self.mode, self.target.width as usize);
        let n = mode.count();
        let Self {
            mid,
            lo,
            hi,
            blends,
            coverage,
            ..
        } = self;
        raster.for_each_cover(mode, |_, x, y, s| {
            let i = (y as usize * width + x as usize) * n + s;
            let src = source(x, y);
            mid[i] = blend(src, mid[i], Round::Mid);
            lo[i] = blend(src, lo[i], Round::Lo);
            hi[i] = blend(src, hi[i], Round::Hi);
            // Một lớp alpha 1 ghi đè mẫu: đếm lại từ lớp đó (6.1).
            blends[i] = if src[3] >= 1.0 {
                1
            } else {
                blends[i].saturating_add(1)
            };
            coverage[i] = coverage[i].saturating_add(1);
        });
        let u = raster.uncertainty(mode);
        // Chỉ số mẫu `(y × W + x) × n + i` thuộc scissor.
        let kept = |i: usize| {
            let p = i / n;
            inside((p % width) as u32, (p / width) as u32)
        };
        for (i, (dst, v)) in self.uncertain.iter_mut().zip(u.uncertain).enumerate() {
            *dst |= v && kept(i);
        }
        for (i, (dst, v)) in self.near.iter_mut().zip(u.near).enumerate() {
            *dst |= v && kept(i);
        }
    }

    fn index(&self, x: u32, y: u32, sample: usize) -> usize {
        (y as usize * self.target.width as usize + x as usize) * self.mode.count() + sample
    }

    /// Giá trị đã lưu (`mid`) của một mẫu.
    pub(crate) fn sample(&self, x: u32, y: u32, sample: usize) -> [u8; 4] {
        self.mid[self.index(x, y, sample)]
    }

    /// Số lần trộn hiệu lực của một mẫu (đếm lại từ lớp alpha 1 gần nhất).
    pub(crate) fn blends(&self, x: u32, y: u32, sample: usize) -> u16 {
        self.blends[self.index(x, y, sample)]
    }

    /// Tổng bội (mọi lần vẽ) của một mẫu.
    pub(crate) fn coverage(&self, x: u32, y: u32, sample: usize) -> u16 {
        self.coverage[self.index(x, y, sample)]
    }

    /// Pixel có mẫu không chắc.
    pub(crate) fn pixel_uncertain(&self, x: u32, y: u32) -> bool {
        (0..self.mode.count()).any(|s| self.uncertain[self.index(x, y, s)])
    }

    /// Pixel có mẫu cách cạnh biên ≤ 1 px.
    pub(crate) fn pixel_near(&self, x: u32, y: u32) -> bool {
        (0..self.mode.count()).any(|s| self.near[self.index(x, y, s)])
    }

    /// `(mẫu không chắc, mẫu cách cạnh biên ≤ 1 px)` gộp mọi lần vẽ.
    pub(crate) fn uncertain_counts(&self) -> (usize, usize) {
        (
            self.uncertain.iter().filter(|&&u| u).count(),
            self.near.iter().filter(|&&n| n).count(),
        )
    }

    fn resolve_with(&self, samples: &[[u8; 4]]) -> Vec<[u8; 4]> {
        samples.chunks(self.mode.count()).map(resolve).collect()
    }

    /// Ảnh tham chiếu (resolve của `mid`).
    pub(crate) fn image(&self) -> Vec<[u8; 4]> {
        self.resolve_with(&self.mid)
    }

    /// Resolve của `lo` và `hi`.
    pub(crate) fn bounds(&self) -> (Vec<[u8; 4]>, Vec<[u8; 4]>) {
        (self.resolve_with(&self.lo), self.resolve_with(&self.hi))
    }

    /// So ảnh GPU (`width × height`, RGBA) theo G-1/G-2 (6.1).
    pub(crate) fn compare(&self, gpu: &[[u8; 4]]) -> Comparison {
        self.compare_masked(gpu, &[])
    }

    /// Như [`Frame::compare`], thêm mặt nạ loại `skip` (theo pixel, hàng trước; ngắn hơn ảnh thì phần thiếu là `false`):
    /// pixel có `skip` hay có mẫu không chắc không được so và đếm một lần vào `excluded` (G-4 của 6.1: **hợp** của mặt nạ
    /// G-1/G-2 và pixel gần điểm gián đoạn của gradient, một con số chung).
    pub(crate) fn compare_masked(&self, gpu: &[[u8; 4]], skip: &[bool]) -> Comparison {
        assert_eq!(gpu.len(), self.target.pixels(), "cỡ ảnh GPU");
        let image = self.image();
        let (lo, hi) = self.bounds();
        let (n, width) = (self.mode.count(), self.target.width as usize);
        let mut out = Comparison::default();
        for (i, &got) in gpu.iter().enumerate() {
            let (x, y) = ((i % width) as u32, (i / width) as u32);
            if self.pixel_near(x, y) {
                out.near += 1;
            }
            if self.pixel_uncertain(x, y) || skip.get(i).copied().unwrap_or(false) {
                out.excluded += 1;
                continue;
            }
            out.compared += 1;
            let want = image[i];
            if max_diff(got, want) <= PIXEL_TOLERANCE {
                continue;
            }
            let many = self.blends[i * n..(i + 1) * n]
                .iter()
                .any(|&b| b > MAX_BLENDS_AT_TOLERANCE);
            let inside = (0..4).all(|c| {
                lo[i][c].saturating_sub(1) <= got[c] && got[c] <= hi[i][c].saturating_add(1)
            });
            if many && inside {
                out.interval_only += 1;
            } else {
                out.failures.push((x, y, got, want));
            }
        }
        out
    }
}

/// Ảnh tham chiếu của sáu ô path golden (`golden_cpu::path_meshes`, mực `PATH_INK` trên nền `BACKGROUND`) ở `scale`, mỗi
/// ô một lần vẽ theo thứ tự ô: đích so của G-1 (`Msaa4`) và G-2 (`Aliased`), nguồn của golden `path_msaa4_*`, `path_aliased_*`.
pub(crate) fn golden_cells(scale: f32, mode: Mode) -> Frame {
    use crate::graphics::golden_cpu;
    let (width, height) = golden_cpu::path_image_size(scale);
    let target = Target::new(width, height);
    let background = golden_cpu::composite([0.0; 4], golden_cpu::BACKGROUND);
    let ink = solid(golden_cpu::PATH_INK);
    let mut frame = Frame::new(target, mode, background);
    for mesh in golden_cpu::path_meshes(scale) {
        frame.draw(&Raster::from_mesh(&mesh, target), &|_, _| ink);
    }
    frame
}

/// Path của một ô golden #12/#13, dựng bởi `build` (dp).
fn cell_path(build: impl FnOnce(&mut PathBuilder)) -> Path {
    let mut b = PathBuilder::new();
    build(&mut b);
    b.finish().expect("path golden")
}

/// Ảnh tham chiếu 1x của các lưới `layers` (lưới, màu), cùng cỡ đích với sáu ô `path_*` (3 × 2 ô `PATH_CELL` dp), mỗi
/// lưới một lần vẽ theo thứ tự.
fn one_x_frame(layers: Vec<(Mesh, Color)>, mode: Mode) -> Frame {
    use crate::graphics::golden_cpu;
    let (width, height) = golden_cpu::path_image_size(1.0);
    let target = Target::new(width, height);
    let background = golden_cpu::composite([0.0; 4], golden_cpu::BACKGROUND);
    let mut frame = Frame::new(target, mode, background);
    for (mesh, color) in layers {
        let src = solid(color);
        frame.draw(&Raster::from_mesh(&mesh, target), &|_, _| src);
    }
    frame
}

/// Điểm `(x, y)` dp của ô `cell` (thứ tự hàng, 3 cột như `path_*`).
fn in_cell(cell: usize, x: f32, y: f32) -> Point {
    use crate::graphics::golden_cpu::{PATH_CELL, PATH_COLS};
    Point::new(
        (cell % PATH_COLS) as f32 * PATH_CELL + x,
        (cell / PATH_COLS) as f32 * PATH_CELL + y,
    )
}

/// Tolerance làm phẳng của các ô golden (như `golden_cpu::path_meshes`).
const CELL_TOLERANCE: f32 = 0.05;

/// Golden #12 `path_alpha_msaa4_1x` (6.2, C-P7): mực `PATH_INK` alpha 0,5 ở 1x. Hàng trên là tô (mỗi mẫu trộn một lần):
/// sao EvenOdd (lỗ giữa); hai vuông lồng NonZero, vuông trong ngược chiều (lỗ); hai vuông lồng NonZero cùng chiều (vùng
/// trong quấn 2 lần, vẫn một lớp). Hàng dưới là nét, chỗ tự cắt và phía trong chỗ nối trộn hai lần (sẫm hơn): polyline tự
/// cắt nét 4 dp Miter/Butt; cùng polyline Round/Round; vòng Bézier bậc 3 tự cắt nét 3 dp Round/Round.
pub(crate) fn alpha_cells(mode: Mode) -> Frame {
    use crate::graphics::golden_cpu::PATH_INK;
    let ink = Color::new(PATH_INK.r, PATH_INK.g, PATH_INK.b, 0.5);
    let star = cell_path(|b| {
        let vertex = |i: usize| {
            let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 5.0;
            in_cell(0, 20.0 + 16.0 * angle.cos(), 20.0 + 16.0 * angle.sin())
        };
        b.move_to(vertex(0));
        for step in 1..5 {
            b.line_to(vertex(step * 2 % 5));
        }
        b.close();
    });
    let squares = |cell: usize, reversed: bool| {
        cell_path(|b| {
            let p = |x: f32, y: f32| in_cell(cell, x, y);
            b.move_to(p(6.0, 6.0))
                .line_to(p(34.0, 6.0))
                .line_to(p(34.0, 34.0))
                .line_to(p(6.0, 34.0))
                .close();
            b.move_to(p(14.0, 14.0));
            if reversed {
                b.line_to(p(14.0, 26.0))
                    .line_to(p(26.0, 26.0))
                    .line_to(p(26.0, 14.0));
            } else {
                b.line_to(p(26.0, 14.0))
                    .line_to(p(26.0, 26.0))
                    .line_to(p(14.0, 26.0));
            }
            b.close();
        })
    };
    let crossing = |cell: usize| {
        cell_path(|b| {
            let p = |x: f32, y: f32| in_cell(cell, x, y);
            b.move_to(p(6.0, 32.0))
                .line_to(p(34.0, 8.0))
                .line_to(p(34.0, 32.0))
                .line_to(p(6.0, 8.0));
        })
    };
    let lp = cell_path(|b| {
        let p = |x: f32, y: f32| in_cell(5, x, y);
        b.move_to(p(6.0, 32.0))
            .cubic_to(p(50.0, -4.0), p(-10.0, -4.0), p(34.0, 32.0));
    });
    let miter = StrokeStyle::new(4.0).expect("style");
    let round = |width: f32| {
        StrokeStyle::new(width)
            .expect("style")
            .with_join(LineJoin::Round)
            .with_cap(LineCap::Round)
    };
    let fill = |path: &Path, rule| path.fill_mesh(rule, 1.0, CELL_TOLERANCE).expect("mesh");
    let stroke = |path: &Path, style: &StrokeStyle| {
        path.stroke_mesh(style, 1.0, CELL_TOLERANCE).expect("mesh")
    };
    let layers = vec![
        fill(&star, FillRule::EvenOdd),
        fill(&squares(1, true), FillRule::NonZero),
        fill(&squares(2, false), FillRule::NonZero),
        stroke(&crossing(3), &miter),
        stroke(&crossing(4), &round(4.0)),
        stroke(&lp, &round(3.0)),
    ];
    one_x_frame(layers.into_iter().map(|m| (m, ink)).collect(), mode)
}

/// Golden #13 `path_extreme_msaa4_1x` (6.2): mực `PATH_INK` đặc ở 1x. Ô: 16 hình nhỏ hơn 1 px (vuông và tam giác cạnh
/// 0,25–0,95 dp, lệch điểm con khác nhau); nét 0,25 px (ngang, dọc, chéo, gần ngang, cong); đoạn độ dài 0 (chấm tròn,
/// chấm vuông, polyline có đoạn 0 ở giữa); điểm lặp (tô và nét Bevel); đường con một điểm xen kẽ (tô và nét); toạ độ lẻ
/// 1/3 px (tô và nét).
pub(crate) fn extreme_cells(mode: Mode) -> Frame {
    use crate::graphics::golden_cpu::PATH_INK;
    let tiny = cell_path(|b| {
        let offsets = [0.0, 0.3, 0.55, 0.8];
        let sizes = [0.25, 0.5, 0.75, 0.95];
        for (j, (&shift, &s)) in offsets.iter().zip(&sizes).enumerate() {
            for (i, &lift) in offsets.iter().enumerate() {
                let (x, y) = (5.0 + 8.0 * i as f32 + shift, 5.0 + 8.0 * j as f32 + lift);
                b.move_to(in_cell(0, x, y)).line_to(in_cell(0, x + s, y));
                if i % 2 == 0 {
                    b.line_to(in_cell(0, x + s, y + s));
                }
                b.line_to(in_cell(0, x, y + s)).close();
            }
        }
    });
    let hairlines = cell_path(|b| {
        let p = |x: f32, y: f32| in_cell(1, x, y);
        b.move_to(p(4.0, 6.5)).line_to(p(36.0, 6.5));
        b.move_to(p(6.5, 10.0)).line_to(p(6.5, 36.0));
        b.move_to(p(10.0, 12.0)).line_to(p(36.0, 30.0));
        b.move_to(p(10.0, 34.0)).line_to(p(36.0, 30.5));
        b.move_to(p(10.0, 16.0))
            .quad_to(p(24.0, 40.0), p(36.0, 14.0));
    });
    let dots = |cap: LineCap, x0: f32| {
        cell_path(|b| {
            let p = |x: f32, y: f32| in_cell(2, x0 + x, y);
            b.move_to(p(0.0, 8.0)).line_to(p(0.0, 8.0));
            b.move_to(p(8.0, 8.0))
                .line_to(p(8.0, 8.0))
                .line_to(p(8.0, 8.0));
            b.move_to(p(0.0, 20.0 + x0 / 2.0))
                .line_to(p(8.0, 20.0 + x0 / 2.0))
                .line_to(p(8.0, 20.0 + x0 / 2.0))
                .line_to(p(14.0, 34.0));
        })
        .stroke_mesh(
            &StrokeStyle::new(3.0)
                .expect("style")
                .with_join(LineJoin::Round)
                .with_cap(cap),
            1.0,
            CELL_TOLERANCE,
        )
        .expect("mesh")
    };
    let repeated_fill = cell_path(|b| {
        let p = |x: f32, y: f32| in_cell(3, x, y);
        b.move_to(p(4.0, 4.0))
            .line_to(p(4.0, 4.0))
            .line_to(p(36.0, 4.0))
            .line_to(p(36.0, 4.0))
            .line_to(p(30.0, 20.0))
            .line_to(p(18.0, 14.0))
            .line_to(p(18.0, 14.0))
            .line_to(p(4.0, 20.0))
            .close();
    });
    let repeated_stroke = cell_path(|b| {
        let p = |x: f32, y: f32| in_cell(3, x, y);
        b.move_to(p(4.0, 36.0))
            .line_to(p(14.0, 26.0))
            .line_to(p(14.0, 26.0))
            .line_to(p(14.0, 26.0))
            .line_to(p(24.0, 36.0))
            .line_to(p(36.0, 26.0))
            .line_to(p(36.0, 26.0));
    });
    let lone_fill = cell_path(|b| {
        let p = |x: f32, y: f32| in_cell(4, x, y);
        b.move_to(p(4.0, 4.0));
        b.move_to(p(6.0, 6.0))
            .line_to(p(18.0, 6.0))
            .line_to(p(12.0, 18.0))
            .close();
        b.move_to(p(22.0, 4.0));
        b.move_to(p(24.0, 6.0))
            .line_to(p(36.0, 6.0))
            .line_to(p(30.0, 18.0))
            .close();
        b.move_to(p(20.0, 20.0));
        b.move_to(p(6.0, 24.0))
            .line_to(p(18.0, 24.0))
            .line_to(p(12.0, 36.0))
            .close();
        b.move_to(p(30.0, 30.0));
    });
    let lone_stroke = cell_path(|b| {
        let p = |x: f32, y: f32| in_cell(4, x, y);
        b.move_to(p(22.0, 24.0));
        b.move_to(p(24.0, 26.0)).line_to(p(36.0, 26.0));
        b.move_to(p(26.0, 36.0));
        b.move_to(p(24.0, 30.0)).line_to(p(36.0, 34.0));
    });
    let third = |v: f32, k: f32| v + k / 3.0;
    let thirds_fill = cell_path(|b| {
        let p = |x: f32, y: f32| in_cell(5, x, y);
        b.move_to(p(third(4.0, 1.0), third(4.0, 2.0)))
            .line_to(p(third(22.0, 2.0), third(6.0, 1.0)))
            .line_to(p(third(20.0, 1.0), third(22.0, 1.0)))
            .line_to(p(third(6.0, 2.0), third(20.0, 2.0)))
            .close();
    });
    let thirds_stroke = cell_path(|b| {
        let p = |x: f32, y: f32| in_cell(5, x, y);
        b.move_to(p(third(24.0, 1.0), third(26.0, 2.0)))
            .line_to(p(third(36.0, 2.0), third(30.0, 1.0)))
            .line_to(p(third(26.0, 2.0), third(36.0, 1.0)));
    });
    let hair = StrokeStyle::new(0.25).expect("style");
    let one = StrokeStyle::new(1.0).expect("style");
    let fill = |path: &Path| {
        path.fill_mesh(FillRule::NonZero, 1.0, CELL_TOLERANCE)
            .expect("mesh")
    };
    let stroke = |path: &Path, style: &StrokeStyle| {
        path.stroke_mesh(style, 1.0, CELL_TOLERANCE).expect("mesh")
    };
    let layers = vec![
        fill(&tiny),
        stroke(&hairlines, &hair),
        dots(LineCap::Round, 0.0),
        dots(LineCap::Square, 20.0),
        fill(&repeated_fill),
        stroke(
            &repeated_stroke,
            &StrokeStyle::new(2.0)
                .expect("style")
                .with_join(LineJoin::Bevel),
        ),
        fill(&lone_fill),
        stroke(
            &lone_stroke,
            &StrokeStyle::new(1.5)
                .expect("style")
                .with_join(LineJoin::Round)
                .with_cap(LineCap::Round),
        ),
        fill(&thirds_fill),
        stroke(&thirds_stroke, &one),
    ];
    one_x_frame(layers.into_iter().map(|m| (m, PATH_INK)).collect(), mode)
}

// ------------------------------------------------------------------ gradient trên path (b4, 3.8, 6.1 G-4)

/// Tâm pixel `(x, y)` (pixel vật lý) đổi về hệ của path (dp): `tâm / scale − offset`, tính `f64` (3.1, Q-P8: paint theo hệ
/// của path, dịch cùng `offset`).
pub(crate) fn centre_in_path(x: u32, y: u32, scale: f32, offset: Point) -> [f64; 2] {
    let s = f64::from(scale);
    [
        (f64::from(x) + 0.5) / s - f64::from(offset.x),
        (f64::from(y) + 0.5) / s - f64::from(offset.y),
    ]
}

/// Màu nguồn theo pixel của một path (Linear premultiplied): `color` khi không có `paint` (hay `paint` là màu đặc thì màu
/// đó), còn gradient thì `sample(tâm pixel)` trong hệ của path ([`centre_in_path`]); mọi mẫu của pixel nhận cùng màu (6.1).
pub(crate) fn path_source(
    color: Color,
    paint: Option<&Paint>,
    scale: f32,
    offset: Point,
) -> Box<dyn Fn(u32, u32) -> [f64; 4] + '_> {
    let at = move |x: u32, y: u32| {
        let [px, py] = centre_in_path(x, y, scale, offset);
        Point::new(px as f32, py as f32)
    };
    match paint {
        None => {
            let src = solid(color);
            Box::new(move |_, _| src)
        }
        Some(Paint::Solid(c)) => {
            let src = solid(*c);
            Box::new(move |_, _| src)
        }
        Some(Paint::Linear(g)) => Box::new(move |x, y| g.sample(at(x, y)).map(f64::from)),
        Some(Paint::Radial(g)) => Box::new(move |x, y| g.sample(at(x, y)).map(f64::from)),
    }
}

/// `t` chính xác (`f64`, trước spread) của gradient `paint` tại `p` (dp); `None` với màu đặc.
fn exact_t(paint: &Paint, p: [f64; 2]) -> Option<f64> {
    match paint {
        Paint::Solid(_) => None,
        Paint::Linear(g) => {
            let (sx, sy) = (f64::from(g.start().x), f64::from(g.start().y));
            let (dx, dy) = (f64::from(g.end().x) - sx, f64::from(g.end().y) - sy);
            Some(((p[0] - sx) * dx + (p[1] - sy) * dy) / (dx * dx + dy * dy))
        }
        Paint::Radial(g) => Some(
            (p[0] - f64::from(g.center().x)).hypot(p[1] - f64::from(g.center().y))
                / f64::from(g.radius()),
        ),
    }
}

/// Điểm `p` (dp) có cách một điểm gián đoạn của gradient `paint` ít hơn `ε_t = 1e−4·(1 + |t|)` theo `t` không (quy tắc
/// WP-GRAD 2.6): chuyển cứng (hai stop cùng offset, đo trên `t` sau spread) và chỗ nối của `Repeat` (`t` nguyên). Ở đó sai
/// số `f32` của shader có thể đổi hẳn màu; pixel như vậy bị loại khỏi phép so G-4 và đếm.
pub(crate) fn near_discontinuity(paint: &Paint, p: [f64; 2]) -> bool {
    let Some(t) = exact_t(paint, p) else {
        return false;
    };
    let (stops, spread) = match paint {
        Paint::Linear(g) => (g.stops(), g.spread()),
        Paint::Radial(g) => (g.stops(), g.spread()),
        Paint::Solid(_) => return false,
    };
    let mut best = f64::INFINITY;
    if spread == Spread::Repeat {
        best = best.min((t - t.round()).abs());
    }
    let local = match spread {
        Spread::Clamp => t,
        Spread::Repeat => t - t.floor(),
        Spread::Reflect => {
            let m = t.rem_euclid(2.0);
            if m > 1.0 { 2.0 - m } else { m }
        }
    };
    for pair in stops.windows(2) {
        if pair[0].offset == pair[1].offset {
            best = best.min((local - f64::from(pair[0].offset)).abs());
        }
    }
    best < 1e-4 * (1.0 + t.abs())
}

/// Một path của cảnh `path_paint_*` (6.2 #9–11): hình (dp, đã đặt ở góc ô), kiểu, màu (lùi), gradient (hệ của path) và
/// `offset` (dp).
pub(crate) struct PaintCell {
    pub(crate) path: Path,
    pub(crate) style: PathStyle,
    pub(crate) color: Color,
    pub(crate) paint: Option<Paint>,
    pub(crate) offset: Point,
}

/// Cảnh gradient trên path (6.2 #9–11), sáu ô của `golden_cpu::path_shapes` theo thứ tự ô: sao NonZero màu đặc (đối chứng
/// bản ghi màu đặc cạnh bản ghi gradient); sao EvenOdd gradient tuyến tính `Repeat` chéo (chu kỳ ≈ 14 dp, có chỗ nối);
/// blob Bézier gradient xuyên tâm `Clamp` có alpha (1 → 0,35), `offset` lẻ `(0,375; −0,625)`; zigzag Miter/Butt nét gradient
/// tuyến tính ngang, `offset` lẻ `(0,5; 0,75)`; zigzag Round/Round nét gradient xuyên tâm `Reflect` (vòng 6 dp); nét 0,5 dp
/// gradient tuyến tính dọc.
pub(crate) fn paint_cells() -> Vec<PaintCell> {
    use crate::graphics::golden_cpu::{PATH_INK, path_shapes};
    let stop = GradientStop::new;
    let linear = |start: Point, end: Point, stops: Vec<GradientStop>, spread| {
        Paint::Linear(LinearGradient::new(start, end, stops, spread).expect("gradient"))
    };
    let radial = |center: Point, radius: f32, stops: Vec<GradientStop>, spread| {
        Paint::Radial(RadialGradient::new(center, radius, stops, spread).expect("gradient"))
    };
    let paints = [
        (None, Point::new(0.0, 0.0)),
        (
            Some(linear(
                Point::new(44.0, 4.0),
                Point::new(54.0, 14.0),
                vec![
                    stop(0.0, Color::rgb(1.0, 0.2, 0.1)),
                    stop(0.5, Color::rgb(1.0, 0.9, 0.2)),
                    stop(1.0, Color::rgb(0.1, 0.3, 1.0)),
                ],
                Spread::Repeat,
            )),
            Point::new(0.0, 0.0),
        ),
        (
            Some(radial(
                Point::new(100.0, 22.0),
                18.0,
                vec![
                    stop(0.0, Color::new(0.2, 0.9, 0.4, 1.0)),
                    stop(1.0, Color::new(0.1, 0.3, 0.9, 0.35)),
                ],
                Spread::Clamp,
            )),
            Point::new(0.375, -0.625),
        ),
        (
            Some(linear(
                Point::new(2.0, 0.0),
                Point::new(38.0, 0.0),
                vec![
                    stop(0.0, Color::WHITE),
                    stop(1.0, Color::rgb(0.9, 0.1, 0.8)),
                ],
                Spread::Clamp,
            )),
            Point::new(0.5, 0.75),
        ),
        (
            Some(radial(
                Point::new(60.0, 60.0),
                6.0,
                vec![
                    stop(0.0, Color::rgb(0.1, 0.9, 0.9)),
                    stop(1.0, Color::rgb(1.0, 0.5, 0.0)),
                ],
                Spread::Reflect,
            )),
            Point::new(0.0, 0.0),
        ),
        (
            Some(linear(
                Point::new(0.0, 44.0),
                Point::new(0.0, 76.0),
                vec![
                    stop(0.0, Color::rgb(0.2, 1.0, 0.2)),
                    stop(1.0, Color::rgb(1.0, 0.1, 0.1)),
                ],
                Spread::Clamp,
            )),
            Point::new(0.0, 0.0),
        ),
    ];
    path_shapes()
        .into_iter()
        .zip(paints)
        .map(|((path, style), (paint, offset))| PaintCell {
            path,
            style,
            color: PATH_INK,
            paint,
            offset,
        })
        .collect()
}

/// Ảnh tham chiếu của [`paint_cells`] ở `scale` và `mode` (đích cỡ `golden_cpu::path_image_size`, nền `BACKGROUND`), mỗi
/// path một lần vẽ theo thứ tự: lưới tolerance 0,05 px như `golden_cpu::path_meshes`, đỉnh cộng `offset_pixels` (như bộ
/// vẽ), màu nguồn [`path_source`]. Kèm mặt nạ (theo pixel) của pixel mà một path gradient phủ và tâm gần điểm gián đoạn
/// ([`near_discontinuity`]). Nguồn của golden `path_paint_*` (#9–11, PM đã duyệt) và đích so G-4 của bộ vẽ GPU.
pub(crate) fn paint_cells_frame(scale: f32, mode: Mode) -> (Frame, Vec<bool>) {
    use crate::graphics::golden_cpu;
    let (width, height) = golden_cpu::path_image_size(scale);
    let target = Target::new(width, height);
    let background = golden_cpu::composite([0.0; 4], golden_cpu::BACKGROUND);
    let mut frame = Frame::new(target, mode, background);
    let mut mask = vec![false; target.pixels()];
    for cell in paint_cells() {
        let mesh = match cell.style {
            PathStyle::Fill(rule) => cell.path.fill_mesh(rule, scale, CELL_TOLERANCE),
            PathStyle::Stroke(stroke) => cell.path.stroke_mesh(&stroke, scale, CELL_TOLERANCE),
        }
        .expect("mesh");
        let raster = path_raster(&mesh, cell.offset, scale, target);
        frame.draw(
            &raster,
            &path_source(cell.color, cell.paint.as_ref(), scale, cell.offset),
        );
        if let Some(paint) = &cell.paint {
            mark_discontinuities(&raster, mode, paint, scale, cell.offset, &mut mask);
        }
    }
    (frame, mask)
}

/// Raster của lưới `mesh` (pixel vật lý, `offset = 0`) dịch theo `offset` (dp) đúng như bộ vẽ: `offset_pixels` (`f64`,
/// bội 1/256 px), rồi NDC `f32`.
pub(crate) fn path_raster(mesh: &Mesh, offset: Point, scale: f32, target: Target) -> Raster {
    path_raster_clipped(mesh, offset, scale, target, Clipping::None)
}

/// Như [`path_raster`], với mô hình cắt `clipping` cho tam giác có đỉnh ngoài khối cắt.
pub(crate) fn path_raster_clipped(
    mesh: &Mesh,
    offset: Point,
    scale: f32,
    target: Target,
    clipping: Clipping,
) -> Raster {
    let [ox, oy] = offset_pixels(offset, scale);
    let positions: Vec<[f64; 2]> = mesh
        .positions
        .iter()
        .map(|q| [f64::from(q[0]) + ox, f64::from(q[1]) + oy])
        .collect();
    Raster::from_pixels_clipped(&positions, &mesh.indices, target, clipping)
}

/// Đánh dấu vào `mask` mọi pixel mà `raster` phủ (ở `mode`) và có tâm gần điểm gián đoạn của `paint` (hệ của path).
pub(crate) fn mark_discontinuities(
    raster: &Raster,
    mode: Mode,
    paint: &Paint,
    scale: f32,
    offset: Point,
    mask: &mut [bool],
) {
    let width = raster.target().width as usize;
    raster.for_each_cover(mode, |_, x, y, _| {
        if near_discontinuity(paint, centre_in_path(x, y, scale, offset)) {
            mask[y as usize * width + x as usize] = true;
        }
    });
}

mod tests {
    use super::*;
    use crate::geometry::Point;
    use crate::graphics::golden_cpu::{self, Encoding};
    use crate::graphics::gradient::{GradientStop, LinearGradient, Spread};
    use crate::graphics::path::{
        FillRule, LineCap, LineJoin, MAX_PIXEL_COORD, Path, PathBuilder, StrokeStyle,
    };
    use std::f64::consts::TAU;

    /// Tolerance làm phẳng của lưới (như golden `path_*`, `golden_cpu.rs`).
    const MESH_TOLERANCE: f32 = 0.05;
    /// `τ_o`: tolerance làm phẳng của oracle số vòng quấn (6.4).
    const ORACLE_TOLERANCE: f64 = 0.01;
    /// Nền của golden path (mã đích): `0,1` sRGB.
    const GREY: [u8; 4] = [26, 26, 26, 255];

    fn pt(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    /// Hình chữ nhật `[x0, x1] × [y0, y1]` px, hai tam giác chung đường chéo `0–2` (như lyon tô hình chữ nhật).
    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> (Vec<[f64; 2]>, Vec<u32>) {
        (
            vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
            vec![0, 1, 2, 0, 2, 3],
        )
    }

    fn rect_raster(x0: f64, y0: f64, x1: f64, y1: f64, target: Target) -> Raster {
        let (positions, indices) = rect(x0, y0, x1, y1);
        Raster::from_pixels(&positions, &indices, target)
    }

    /// Toạ độ (nút) của mẫu `s` của pixel `(x, y)`.
    fn sample_point(mode: Mode, x: u32, y: u32, s: usize) -> [i64; 2] {
        let o = mode.offsets()[s];
        [i64::from(x) * NODES + o[0], i64::from(y) * NODES + o[1]]
    }

    /// Gọi `f(x, y, s, bội)` cho mọi mẫu của đích.
    fn each_sample(raster: &Raster, mode: Mode, mut f: impl FnMut(u32, u32, usize, u16)) {
        let m = raster.multiplicity(mode);
        let t = raster.target();
        let n = mode.count();
        for y in 0..t.height {
            for x in 0..t.width {
                for s in 0..n {
                    f(
                        x,
                        y,
                        s,
                        m[(y as usize * t.width as usize + x as usize) * n + s],
                    );
                }
            }
        }
    }

    // ------------------------------------------------------------------ mẫu và luật hoà

    /// Nửa mặt phẳng biết trước qua pixel (1, 1): biên ở `k/16` px, mẫu `i` phủ đúng khi toạ độ chuẩn của nó ở phía trong;
    /// mẫu nằm đúng trên biên thuộc cạnh trái/trên, không thuộc cạnh phải/dưới. Đối chiếu thêm với `golden_cpu::Convex`
    /// (bộ đếm 4 mẫu có sẵn của WP-MSAA, không có luật hoà) trên nửa mặt phẳng ngẫu nhiên, và mức resolve của 1..4 mẫu.
    #[test]
    fn four_sample_reference_counts_the_standard_positions() {
        let target = Target::new(4, 4);
        for k in 0..=16_i64 {
            let edge = 1.0 + k as f64 / 16.0;
            for case in 0..4 {
                let raster = match case {
                    0 => rect_raster(-1.0, -1.0, edge, 5.0, target),
                    1 => rect_raster(edge, -1.0, 5.0, 5.0, target),
                    2 => rect_raster(-1.0, -1.0, 5.0, edge, target),
                    _ => rect_raster(-1.0, edge, 5.0, 5.0, target),
                };
                let m = raster.multiplicity(Mode::Msaa4);
                let mut mask = 0_u8;
                for s in 0..4 {
                    let c = m[(4 + 1) * 4 + s];
                    assert!(c <= 1, "k {k} case {case} sample {s}: bội {c}");
                    mask |= u8::from(c == 1) << s;
                }
                let want = STANDARD_POSITIONS
                    .iter()
                    .enumerate()
                    .filter(|(_, (sx, sy))| {
                        let (sx, sy) = (i64::from(*sx), i64::from(*sy));
                        match case {
                            0 => sx < k,
                            1 => sx >= k,
                            2 => sy < k,
                            _ => sy >= k,
                        }
                    })
                    .fold(0_u8, |m, (i, _)| m | 1 << i);
                assert_eq!(mask, want, "k {k} case {case}");
            }
        }

        // Nửa mặt phẳng ngẫu nhiên (đầu mút trên biên hình vuông [-16, 112]², đơn vị 1/16), quạt tam giác: mọi pixel mà
        // `Convex::sample_mask` quyết được (không mẫu nào nằm trên cạnh) phải cho cùng mặt nạ.
        let target = Target::new(6, 6);
        let (lo, hi) = (-16_i64, 112_i64);
        let mut rng = Rng(0x5eed_b100_0004);
        let mut compared = 0;
        for case in 0..300 {
            let mut boundary = || {
                let t = lo + rng.below((hi - lo + 1) as usize) as i64;
                match rng.below(4) {
                    0 => [t, lo],
                    1 => [hi, t],
                    2 => [t, hi],
                    _ => [lo, t],
                }
            };
            let (p, q) = (boundary(), boundary());
            if p == q {
                continue;
            }
            let shape = golden_cpu::half_plane(p, q, lo, hi);
            if shape.0.len() < 3 {
                continue;
            }
            let positions: Vec<[f64; 2]> = shape
                .0
                .iter()
                .map(|v| [v[0] as f64 / 16.0, v[1] as f64 / 16.0])
                .collect();
            let indices: Vec<u32> = (1..positions.len() as u32 - 1)
                .flat_map(|i| [0, i, i + 1])
                .collect();
            let raster = Raster::from_pixels(&positions, &indices, target);
            let m = raster.multiplicity(Mode::Msaa4);
            for y in 0..6 {
                for x in 0..6 {
                    let Some(want) = shape.sample_mask(x, y, STANDARD_POSITIONS) else {
                        continue;
                    };
                    let base = (y as usize * 6 + x as usize) * 4;
                    let got = (0..4).fold(0_u8, |acc, s| acc | u8::from(m[base + s] == 1) << s);
                    assert!(m[base..base + 4].iter().all(|&c| c <= 1), "case {case}");
                    assert_eq!(got, want, "case {case} {p:?} → {q:?} pixel ({x}, {y})");
                    compared += 1;
                }
            }
        }
        assert!(compared > 5_000, "{compared} pixel so với Convex");

        // Resolve trắng trên đen của 1..4 mẫu = mức chuẩn (`golden_cpu::resolve_levels`, 137/188/225/255).
        let levels = golden_cpu::resolve_levels(Encoding::Srgb);
        let white = solid(Color::WHITE);
        for (covered, k) in [(1, 3.0), (2, 7.0), (3, 11.0), (4, 15.0)] {
            let mut frame = Frame::new(target, Mode::Msaa4, [0, 0, 0, 255]);
            frame.draw(
                &rect_raster(-1.0, -1.0, 1.0 + k / 16.0, 7.0, target),
                &|_, _| white,
            );
            let level = levels[covered - 1];
            assert_eq!(
                frame.image()[6 + 1],
                [level, level, level, 255],
                "{covered} mẫu"
            );
        }
    }

    /// Một mẫu ở tâm: cạnh trái/trên đi qua tâm thì tâm thuộc hình, cạnh phải/dưới thì không; lệch một nút là đổi bên.
    /// Tam giác góc phủ mẫu chuẩn 0 mà không phủ tâm. Mỗi pixel của ảnh 1 mẫu là mực hoặc nền, không có mức giữa.
    #[test]
    fn aliased_reference_samples_the_pixel_centre() {
        let target = Target::new(4, 4);
        let node = 1.0 / NODES as f64;
        let centre = |raster: &Raster| raster.multiplicity(Mode::Aliased)[4 + 1];
        for (x0, want) in [(1.5, 1), (1.5 + node, 0), (1.5 - node, 1)] {
            assert_eq!(
                centre(&rect_raster(x0, -1.0, 5.0, 5.0, target)),
                want,
                "trái {x0}"
            );
            assert_eq!(
                centre(&rect_raster(-1.0, x0, 5.0, 5.0, target)),
                want,
                "trên {x0}"
            );
        }
        for (x1, want) in [(1.5, 0), (1.5 + node, 1), (1.5 - node, 0)] {
            assert_eq!(
                centre(&rect_raster(-1.0, -1.0, x1, 5.0, target)),
                want,
                "phải {x1}"
            );
            assert_eq!(
                centre(&rect_raster(-1.0, -1.0, 5.0, x1, target)),
                want,
                "dưới {x1}"
            );
        }
        let corner = Raster::from_pixels(
            &[[0.0, 0.0], [0.625, 0.0], [0.0, 0.625]],
            &[0, 1, 2],
            target,
        );
        assert_eq!(corner.multiplicity(Mode::Aliased)[0], 0);
        assert_eq!(corner.multiplicity(Mode::Msaa4)[..4], [1, 0, 0, 0]);

        let frame = golden_cells(1.25, Mode::Aliased);
        let ink = blend(solid(golden_cpu::PATH_INK), GREY, Round::Mid);
        for (i, px) in frame.image().into_iter().enumerate() {
            assert!(px == ink || px == GREY, "pixel {i}: {px:?}");
        }
    }

    /// Hai tam giác chung đường chéo (A.4 (b)): mọi tâm và mọi mẫu chuẩn thuộc đúng một tam giác, cả hai chiều xoay và cả
    /// hai đường chéo; tâm nằm đúng trên đường chéo cũng vậy. Không mẫu nào không chắc (đỉnh trên lưới).
    #[test]
    fn shared_diagonal_counts_each_centre_once() {
        for side in [2.0, 40.0] {
            let target = Target::new(48, 48);
            let corners = [[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]];
            let splits: [[u32; 6]; 4] = [
                [0, 1, 2, 0, 2, 3],
                [0, 2, 1, 0, 3, 2],
                [1, 2, 3, 1, 3, 0],
                [1, 3, 2, 1, 0, 3],
            ];
            for indices in splits {
                let raster = Raster::from_pixels(&corners, &indices, target);
                assert!(raster.edges().iter().any(|e| e.kind == EdgeKind::Interior));
                for mode in Mode::ALL {
                    let limit = (side * NODES as f64) as i64;
                    let mut on_diagonal = 0;
                    each_sample(&raster, mode, |x, y, s, c| {
                        let p = sample_point(mode, x, y, s);
                        let inside = (0..limit).contains(&p[0]) && (0..limit).contains(&p[1]);
                        assert_eq!(
                            c,
                            u16::from(inside),
                            "{side} {indices:?} {mode:?} ({x}, {y}) mẫu {s}"
                        );
                        on_diagonal +=
                            usize::from(inside && (p[0] == p[1] || p[0] + p[1] == limit));
                    });
                    if mode == Mode::Aliased {
                        assert!(on_diagonal > 0, "phải có tâm nằm trên đường chéo");
                    }
                    assert_eq!(raster.uncertainty(mode).counts().0, 0);
                }
            }
        }
    }

    /// Cạnh `(0,0)–(24,8)` px đi qua mẫu chuẩn 0 và 3 mỗi 3 px, và qua tâm: mỗi mẫu nằm trên cạnh thuộc đúng tam giác phía
    /// trên (top-left: với tam giác đó, cạnh chung là cạnh trái). Hình chữ nhật hai tam giác phủ mọi mẫu bên trong đúng một lần.
    #[test]
    fn edge_through_a_standard_sample() {
        let target = Target::new(32, 16);
        let (positions, indices) = rect(0.0, 0.0, 24.0, 8.0);
        let both = Raster::from_pixels(&positions, &indices, target);
        let upper = Raster::from_pixels(&positions, &indices[..3], target);
        let lower = Raster::from_pixels(&positions, &indices[3..], target);
        assert_eq!(
            both.edges()
                .iter()
                .find(|e| (e.a, e.b) == (0, 2))
                .map(|e| e.kind),
            Some(EdgeKind::Interior)
        );
        for (mode, want_on_edge) in [(Mode::Msaa4, 16), (Mode::Aliased, 8)] {
            let (mu, ml) = (upper.multiplicity(mode), lower.multiplicity(mode));
            let mut on_edge = 0;
            let mut i = 0;
            each_sample(&both, mode, |x, y, s, c| {
                let p = sample_point(mode, x, y, s);
                let inside = (0..24 * NODES).contains(&p[0]) && (0..8 * NODES).contains(&p[1]);
                assert_eq!(c, u16::from(inside), "{mode:?} ({x}, {y}) mẫu {s}");
                if p[0] == 3 * p[1] && inside {
                    on_edge += 1;
                    assert_eq!(
                        (mu[i], ml[i]),
                        (1, 0),
                        "{mode:?} ({x}, {y}) mẫu {s} nằm trên cạnh"
                    );
                }
                i += 1;
            });
            assert_eq!(on_edge, want_on_edge, "{mode:?}");
            assert_eq!(both.uncertainty(mode).counts().0, 0);
        }
    }

    /// Tam giác `(0,0) (40,40) (0,40)` ở 1x: cạnh chéo đi qua mọi tâm `(k+½, k+½)`; cạnh đó là cạnh phải của tam giác nên
    /// tâm trên nó không thuộc tam giác (thuộc tam giác phía trên, nếu có).
    #[test]
    fn diagonal_through_pixel_centres() {
        let target = Target::new(48, 48);
        let raster =
            Raster::from_pixels(&[[0.0, 0.0], [40.0, 40.0], [0.0, 40.0]], &[0, 1, 2], target);
        for mode in Mode::ALL {
            each_sample(&raster, mode, |x, y, s, c| {
                let p = sample_point(mode, x, y, s);
                let inside = p[1] > p[0] && p[0] >= 0 && p[1] < 40 * NODES;
                assert_eq!(c, u16::from(inside), "{mode:?} ({x}, {y}) mẫu {s}");
            });
            assert_eq!(raster.uncertainty(mode).counts().0, 0);
        }
        let centres = raster.multiplicity(Mode::Aliased);
        for k in 0..40_usize {
            assert_eq!(centres[k * 48 + k], 0, "tâm ({k}, {k}) nằm trên cạnh phải");
            if k + 1 < 40 {
                assert_eq!(centres[(k + 1) * 48 + k], 1, "tâm ({k}, {})", k + 1);
            }
        }
    }

    /// Hình chữ nhật dp `x ∈ [1, 21]`, `y ∈ [1, 11]` ở 1,5x (lưới của lyon): cạnh `x = 1,5` và `31,5`, `y = 1,5` và `16,5`
    /// px đi qua tâm của cả cột/hàng. Top-left: cột 1 và hàng 1 trong, cột 31 và hàng 16 ngoài.
    #[test]
    fn vertical_edges_through_pixel_centres() {
        let mut b = PathBuilder::new();
        b.move_to(pt(1.0, 1.0))
            .line_to(pt(21.0, 1.0))
            .line_to(pt(21.0, 11.0))
            .line_to(pt(1.0, 11.0))
            .close();
        let mesh = b
            .finish()
            .expect("rect")
            .fill_mesh(FillRule::NonZero, 1.5, MESH_TOLERANCE)
            .expect("mesh");
        let target = Target::new(40, 24);
        let raster = Raster::from_mesh(&mesh, target);
        let (lo, hi_x, hi_y) = (3 * NODES / 2, 63 * NODES / 2, 33 * NODES / 2);
        for mode in Mode::ALL {
            each_sample(&raster, mode, |x, y, s, c| {
                let p = sample_point(mode, x, y, s);
                let inside = (lo..hi_x).contains(&p[0]) && (lo..hi_y).contains(&p[1]);
                assert_eq!(c, u16::from(inside), "{mode:?} ({x}, {y}) mẫu {s}");
            });
            assert_eq!(raster.uncertainty(mode).counts().0, 0);
        }
        let centres = raster.multiplicity(Mode::Aliased);
        let at = |x: usize, y: usize| centres[y * 40 + x];
        assert!((1..16).all(|y| at(1, y) == 1 && at(31, y) == 0));
        assert!((1..31).all(|x| at(x, 1) == 1 && at(x, 16) == 0));
        assert_eq!(
            centres.iter().map(|&c| usize::from(c)).sum::<usize>(),
            30 * 15
        );
    }

    // ------------------------------------------------------------------ cạnh biên, mẫu không chắc

    /// `A B C D` (A.6, phóng 8 px, dời): `ABC` và `ABD` chung `AB` nhưng cùng phía, nên `AB` là cạnh biên (bội 2 ngay dưới
    /// `AB`). Đối chứng: cạnh trong (hai phía), cạnh dùng một lần, ba lần, có tam giác suy biến. Với `B` đúng giữa hai nút
    /// snap, mẫu nằm trên `AB` không chắc khi `AB` là cạnh biên, chắc khi `AB` là cạnh trong.
    #[test]
    fn same_side_shared_edge_is_a_boundary_edge() {
        let target = Target::new(24, 24);
        let y = 4.125; // hàng của mẫu chuẩn 0 ở các pixel hàng 4
        let half = 0.5 / NODES as f64;
        let points = [
            [4.0, y],         // 0 A
            [12.0 + half, y], // 1 B: giữa hai nút snap
            [4.0, y + 8.0],   // 2 C, dưới AB
            [12.0, y + 8.0],  // 3 D, dưới AB
            [8.0, y - 4.0],   // 4 E, trên AB
            [16.0, y],        // 5 F, trên đường AB
        ];
        let kind_of_ab = |indices: &[u32]| {
            let raster = Raster::from_pixels(&points, indices, target);
            let kind = raster
                .edges()
                .iter()
                .find(|e| (e.a, e.b) == (0, 1))
                .map(|e| e.kind)
                .expect("AB");
            (raster, kind)
        };
        let (same, kind) = kind_of_ab(&[0, 1, 2, 0, 1, 3]);
        assert_eq!(kind, EdgeKind::SameSide);
        assert!([12 * NODES, 12 * NODES + 1].contains(&same.vertices()[1][0]));
        // Pixel (8, 4): mẫu 0 ở (8,375; 4,125) nằm đúng trên AB; tâm (8,5; 4,5) ngay dưới AB có bội 2.
        assert_eq!(
            same.multiplicity(Mode::Aliased)[4 * 24 + 8],
            2,
            "bội ngay dưới AB"
        );
        assert!(
            same.uncertainty(Mode::Msaa4).uncertain[(4 * 24 + 8) * 4],
            "mẫu trên cạnh biên có đầu mút không chắc"
        );

        let (interior, kind) = kind_of_ab(&[0, 1, 2, 0, 4, 1]);
        assert_eq!(kind, EdgeKind::Interior);
        assert!(
            !interior.uncertainty(Mode::Msaa4).uncertain[(4 * 24 + 8) * 4],
            "cạnh trong không làm mẫu không chắc"
        );
        assert!(interior.multiplicity(Mode::Msaa4).iter().all(|&c| c <= 1));

        assert_eq!(kind_of_ab(&[0, 1, 2]).1, EdgeKind::Single);
        assert_eq!(
            kind_of_ab(&[0, 1, 2, 0, 4, 1, 0, 1, 3]).1,
            EdgeKind::Crowded
        );
        assert_eq!(kind_of_ab(&[0, 1, 2, 0, 1, 5]).1, EdgeKind::Degenerate);
    }

    /// Hàm cạnh ở `±MAX_PIXEL_COORD` px (`±2,56e9` nút ở `b = 8`): tích tới 1,3e19 vượt `i64`, `f64` làm tròn sai. Giá trị
    /// đúng tính bằng số nguyên Python (không qua mã này). Lưới cả miền vẫn chia đích đúng một lần mỗi mẫu; đỉnh ở biên miền
    /// không chắc và `r` lớn ra (ngoài miền chính xác 2^13 px).
    #[test]
    fn edge_function_is_exact_at_the_coordinate_limit() {
        let n: i64 = 2_560_000_000;
        assert_eq!(f64::from(MAX_PIXEL_COORD) * NODES as f64, n as f64);
        let (a, b) = ([-n + 7, -n + 3], [n - 5, n - 1]);
        for (p, want) in [
            ([1, 1], 0_i128),
            (a, 0),
            (b, 0),
            ([2, 1], -5_119_999_996),
            ([1, 2], 5_119_999_988),
            ([1_234_567_891, 1_234_567_877], -81_556_542_952),
        ] {
            assert_eq!(edge_function(a, b, p), want, "{p:?}");
        }
        // Cùng phép tính bằng `i64` tràn, bằng `f64` sai.
        assert!((b[0] - a[0]).checked_mul(1 - a[1]).is_none());
        let f = (b[0] - a[0]) as f64 * (1 - a[1]) as f64 - (b[1] - a[1]) as f64 * (2 - a[0]) as f64;
        assert_ne!(f, -5_119_999_996.0);

        let l = f64::from(MAX_PIXEL_COORD);
        let target = Target::new(64, 64);
        let raster = rect_raster(-l, -l, l, l, target);
        assert_eq!(raster.vertices()[2], [n, n]);
        assert!(raster.any_unsure());
        assert!(raster.max_reach_px() > 1.0, "r = {}", raster.max_reach_px());
        for mode in Mode::ALL {
            assert!(
                raster.multiplicity(mode).iter().all(|&c| c == 1),
                "{mode:?}"
            );
            assert_eq!(raster.uncertainty(mode).counts(), (0, 0), "{mode:?}");
        }
    }

    // ------------------------------------------------------------------ trộn

    /// Mô hình GPU làm tròn lệch tới `±ε_q` mỗi lần lưu (ngẫu nhiên, và đúng hai đầu) luôn nằm trong `[lo, hi]` của tham
    /// chiếu, trên lưới mực × nền × alpha của A.7/A.12, tới 16 lần trộn; lệch của `mid` so với `lo`/`hi` ≤ số lần trộn. Số
    /// của A.12 (400 lớp `α = 0,01`): trắng trên 0,1 `[184, 212, 246]`, tối trên trắng `[37, 113, 204]`. So ảnh: pixel 400
    /// lớp của mô hình GPU qua, số thực không lượng tử (253) bị bắt; pixel 2 lần trộn chỉ có 3/255.
    #[test]
    fn blend_interval_contains_every_rounding() {
        let alphas = [
            1.0 / 255.0,
            2.0 / 255.0,
            5.0 / 255.0,
            0.05,
            0.1,
            0.2,
            0.3,
            0.5,
            0.7,
            0.9,
            1.0,
        ];
        let mut rng = Rng(0x5eed_b100_b1e0);
        let mut worst = [0_u8; 17];
        for ink in (0..=255_u8).step_by(15) {
            for bg in (0..=255_u8).step_by(15) {
                for a in alphas {
                    let v = f32::from(ink) / 255.0;
                    let src = solid(Color::new(v, v, v, a));
                    let start = [bg, bg, bg, 255];
                    let (mut lo, mut mid, mut hi) = (start, start, start);
                    let mut gpu = [start; 3];
                    for (m, worst) in worst.iter_mut().enumerate().skip(1) {
                        lo = blend(src, lo, Round::Lo);
                        mid = blend(src, mid, Round::Mid);
                        hi = blend(src, hi, Round::Hi);
                        let offsets = [rng.range(-EPS_Q_RGB, EPS_Q_RGB), -EPS_Q_RGB, EPS_Q_RGB];
                        for (g, o) in gpu.iter_mut().zip(offsets) {
                            *g = blend(src, *g, Round::Offset(o));
                            for c in 0..4 {
                                assert!(
                                    lo[c] <= g[c] && g[c] <= hi[c],
                                    "mực {ink} nền {bg} α {a} lần {m} kênh {c}: {lo:?} ≤ {g:?} ≤ {hi:?}"
                                );
                            }
                        }
                        *worst = (*worst).max(max_diff(mid, lo)).max(max_diff(hi, mid));
                    }
                }
            }
        }
        eprintln!(
            "blend interval: lệch lớn nhất của mid so với lo/hi sau 1..16 lần trộn: {:?}",
            &worst[1..]
        );
        for (m, w) in worst.iter().enumerate().skip(1) {
            assert!(usize::from(*w) <= m, "sau {m} lần trộn lệch {w}");
        }

        let run = |color: Color, start: [u8; 4]| {
            let src = solid(color);
            let (mut lo, mut mid, mut hi) = (start, start, start);
            for _ in 0..400 {
                lo = blend(src, lo, Round::Lo);
                mid = blend(src, mid, Round::Mid);
                hi = blend(src, hi, Round::Hi);
            }
            (lo[0], mid[0], hi[0])
        };
        assert_eq!(run(Color::new(1.0, 1.0, 1.0, 0.01), GREY), (184, 212, 246));
        assert_eq!(
            run(Color::new(0.1, 0.1, 0.1, 0.01), [255; 4]),
            (37, 113, 204)
        );

        let target = Target::new(1, 1);
        let cover = rect_raster(-1.0, -1.0, 2.0, 2.0, target);
        let faint = solid(Color::new(1.0, 1.0, 1.0, 0.01));
        let mut frame = Frame::new(target, Mode::Aliased, GREY);
        let mut gpu = GREY;
        let mut exact = srgb_to_linear(f64::from(GREY[0]) / 255.0);
        for _ in 0..400 {
            frame.draw(&cover, &|_, _| faint);
            gpu = blend(faint, gpu, Round::Offset(rng.range(-EPS_Q_RGB, EPS_Q_RGB)));
            exact = faint[0] + (1.0 - faint[3]) * exact;
        }
        assert_eq!(frame.blends(0, 0, 0), 400);
        assert_eq!(frame.image()[0][0], 212);
        let (lo, hi) = frame.bounds();
        assert_eq!((lo[0][0], hi[0][0]), (184, 246));
        let verdict = frame.compare(&[gpu]);
        assert!(verdict.failures.is_empty(), "{verdict:?}");
        assert_eq!((verdict.compared, verdict.excluded), (1, 0));
        let real = (encode(exact) + 0.5).floor() as u8;
        assert_eq!(real, 253);
        let verdict = frame.compare(&[[real, real, real, 255]]);
        assert_eq!(
            verdict.failures.len(),
            1,
            "số thực không lượng tử phải bị bắt"
        );

        let half = solid(Color::new(1.0, 1.0, 1.0, 0.5));
        let mut two = Frame::new(target, Mode::Aliased, GREY);
        two.draw(&cover, &|_, _| half);
        two.draw(&cover, &|_, _| half);
        let want = two.image()[0];
        let shifted = |d: u8| [want[0] - d, want[1], want[2], want[3]];
        assert!(two.compare(&[shifted(3)]).failures.is_empty());
        let verdict = two.compare(&[shifted(4)]);
        assert_eq!(
            (verdict.failures.len(), verdict.interval_only),
            (1, 0),
            "≤ 2 lần trộn: chỉ 3/255"
        );
    }

    /// Alpha lưu tuyến tính, RGB lưu mã sRGB (như `Rgba8UnormSrgb`): trắng `α = 0,25` trên đích trong suốt cho
    /// `[137, 137, 137, 64]` (alpha mã sRGB sẽ là 137), lần hai `[177, 177, 177, 112]`; resolve 2/4 mẫu `[99, 99, 99, 32]`.
    #[test]
    fn alpha_channel_is_stored_linear() {
        let target = Target::new(1, 1);
        let cover = rect_raster(-1.0, -1.0, 2.0, 2.0, target);
        let quarter = solid(Color::new(1.0, 1.0, 1.0, 0.25));
        let mut frame = Frame::new(target, Mode::Aliased, [0; 4]);
        frame.draw(&cover, &|_, _| quarter);
        assert_eq!(frame.sample(0, 0, 0), [137, 137, 137, 64]);
        frame.draw(&cover, &|_, _| quarter);
        assert_eq!(frame.sample(0, 0, 0), [177, 177, 177, 112]);
        assert_eq!(frame.image()[0], [177, 177, 177, 112]);

        let mut frame = Frame::new(target, Mode::Msaa4, [0; 4]);
        frame.draw(&rect_raster(-1.0, -1.0, 0.5, 2.0, target), &|_, _| quarter);
        assert_eq!(
            (0..4).map(|s| frame.coverage(0, 0, s)).collect::<Vec<_>>(),
            [1, 0, 1, 0]
        );
        assert_eq!(frame.image()[0], [99, 99, 99, 32]);
    }

    /// Nét `(10,10) → (50,50) → (50,10) → (10,50)` dp, rộng 8, `Butt`, 1x (6.1, A.5): bội từ lưới thật của lyon ở pixel
    /// `(29,29)` là 2 ở mọi mẫu, `(19,19)` và `(40,19)` là 1, ở cả hai chế độ. Gradient đỏ → xanh alpha 0,5 trộn tại từng
    /// mẫu (lưu 8 bit mỗi lần) cho đúng số A.5: `[167, 9, 164]`, `[167, 16, 99]`, `[99, 16, 167]`.
    #[test]
    fn per_sample_blend_counts_overlap_twice() {
        let mut b = PathBuilder::new();
        b.move_to(pt(10.0, 10.0))
            .line_to(pt(50.0, 50.0))
            .line_to(pt(50.0, 10.0))
            .line_to(pt(10.0, 50.0));
        let mesh = b
            .finish()
            .expect("path")
            .stroke_mesh(&StrokeStyle::new(8.0).expect("style"), 1.0, MESH_TOLERANCE)
            .expect("mesh");
        let target = Target::new(64, 64);
        let raster = Raster::from_mesh(&mesh, target);
        let gradient = LinearGradient::new(
            pt(10.0, 0.0),
            pt(50.0, 0.0),
            vec![
                GradientStop::new(0.0, Color::new(1.0, 0.0, 0.0, 0.5)),
                GradientStop::new(1.0, Color::new(0.0, 0.0, 1.0, 0.5)),
            ],
            Spread::Clamp,
        )
        .expect("gradient");
        let source = |x: u32, y: u32| {
            gradient
                .sample(pt(x as f32 + 0.5, y as f32 + 0.5))
                .map(f64::from)
        };
        let cases = [
            ((29, 29), 2, [167, 9, 164]),
            ((19, 19), 1, [167, 16, 99]),
            ((40, 19), 1, [99, 16, 167]),
        ];
        for mode in Mode::ALL {
            let m = raster.multiplicity(mode);
            let mut frame = Frame::new(target, mode, GREY);
            frame.draw(&raster, &source);
            let image = frame.image();
            for ((x, y), count, rgb) in cases {
                for s in 0..mode.count() {
                    let i = (y as usize * 64 + x as usize) * mode.count() + s;
                    assert_eq!(m[i], count, "{mode:?} ({x}, {y}) mẫu {s}");
                    assert_eq!(frame.blends(x, y, s), count, "{mode:?} ({x}, {y}) mẫu {s}");
                }
                let px = image[y as usize * 64 + x as usize];
                assert_eq!(px, [rgb[0], rgb[1], rgb[2], 255], "{mode:?} ({x}, {y})");
            }
        }
    }

    /// Cổng loại G-2 (6.1) đo trên tâm pixel cách cạnh biên ≤ 1 px, không trên toàn ảnh (Codex pathb3-r1 #3): ảnh lớn
    /// 10.000 pixel có 100 tâm gần cạnh, loại 50 trong số đó (50 %) phải trượt cổng dù chỉ là 0,5 % toàn ảnh; loại 1 thì
    /// qua; loại 2 trên 100 thì trượt.
    #[test]
    fn g2_exclusion_gate_counts_near_edge_centres() {
        let at = |excluded: usize, near: usize| Comparison {
            compared: 10_000 - excluded,
            excluded,
            near,
            ..Comparison::default()
        };
        assert!(!at(50, 100).exclusion_within_gate(), "50/100 tâm gần cạnh");
        assert!(at(1, 100).exclusion_within_gate(), "1/100");
        assert!(!at(2, 100).exclusion_within_gate(), "2/100");
        assert!(at(0, 0).exclusion_within_gate(), "không có cạnh");
    }

    // ------------------------------------------------------------------ sáu ô golden

    /// Tỉ lệ mẫu không chắc trên mẫu cách cạnh biên ≤ 1 px, từng ô × scale × chế độ của tập golden: ≤ 1 % (3.14). In cả
    /// tỉ lệ pixel.
    #[test]
    fn uncertain_samples_stay_under_one_percent_per_mode() {
        let mut worst = 0.0_f64;
        for (scale, name) in golden_cpu::SCALES {
            let (width, height) = golden_cpu::path_image_size(scale);
            let target = Target::new(width, height);
            for (cell, mesh) in golden_cpu::path_meshes(scale).iter().enumerate() {
                let raster = Raster::from_mesh(mesh, target);
                for mode in Mode::ALL {
                    let u = raster.uncertainty(mode);
                    let (bad, near) = u.counts();
                    let n = mode.count();
                    let pixels = |v: &[bool]| v.chunks(n).filter(|p| p.iter().any(|&b| b)).count();
                    let ratio = bad as f64 / near.max(1) as f64;
                    eprintln!(
                        "uncertain {name} ô {cell} {}: mẫu {bad}/{near} = {:.3} %, pixel {}/{} = {:.3} %",
                        mode.name(),
                        100.0 * ratio,
                        pixels(&u.uncertain),
                        pixels(&u.near),
                        100.0 * pixels(&u.uncertain) as f64 / pixels(&u.near).max(1) as f64
                    );
                    assert!(near > 0, "{name} ô {cell} {mode:?}");
                    assert!(
                        ratio <= MAX_UNCERTAIN_RATIO,
                        "{name} ô {cell} {mode:?}: {bad}/{near}"
                    );
                    worst = worst.max(ratio);
                }
            }
        }
        eprintln!("uncertain: tỉ lệ mẫu lớn nhất {:.3} %", 100.0 * worst);
    }

    /// Thống kê G-3 (6.1) của sáu ô: tham chiếu 4 mẫu so ảnh 16 điểm (`golden_cpu::render_paths`) trên tập `P` (pixel G-1
    /// không loại): (a) 16 điểm phủ 0 hoặc 16 và 4 mẫu cùng phủ; (b) 16 điểm phủ một phần: số, trung bình, lớn nhất; và
    /// pixel còn lại (16 điểm phủ hết/không phủ nhưng 4 mẫu phủ một phần). In theo ô × scale và gộp theo ô.
    #[test]
    fn msaa4_vs_16_point_statistics_are_recorded() {
        const CELLS: [&str; 6] = [
            "sao NonZero",
            "sao EvenOdd",
            "blob Bézier",
            "zigzag Miter/Butt",
            "zigzag Round/Round",
            "nét 0,5 dp Square",
        ];
        #[derive(Default, Clone, Copy)]
        struct Stats {
            pixels: usize,
            excluded: usize,
            a: usize,
            a_max: u8,
            b: usize,
            b_sum: u64,
            b_max: u8,
            mixed: usize,
            mixed_max: u8,
        }
        impl Stats {
            fn add(&mut self, o: &Stats) {
                self.pixels += o.pixels;
                self.excluded += o.excluded;
                self.a += o.a;
                self.a_max = self.a_max.max(o.a_max);
                self.b += o.b;
                self.b_sum += o.b_sum;
                self.b_max = self.b_max.max(o.b_max);
                self.mixed += o.mixed;
                self.mixed_max = self.mixed_max.max(o.mixed_max);
            }

            fn line(&self) -> String {
                format!(
                    "pixel {}, loại {}; (a) {} lệch max {}; (b) {} lệch trung bình {:.2} max {}; khác {} max {}",
                    self.pixels,
                    self.excluded,
                    self.a,
                    self.a_max,
                    self.b,
                    self.b_sum as f64 / self.b.max(1) as f64,
                    self.b_max,
                    self.mixed,
                    self.mixed_max
                )
            }
        }
        let mut totals = [Stats::default(); 6];
        for (scale, name) in golden_cpu::SCALES {
            let frame = golden_cells(scale, Mode::Msaa4);
            let (w, h, sixteen) = golden_cpu::render_paths(scale);
            let four = frame.image();
            let (bad, near) = frame.uncertain_counts();
            eprintln!("G3 {name}: mẫu không chắc {bad}/{near} (gộp sáu ô)");
            let mut counts16 = vec![0_u32; (w * h) as usize];
            for mesh in golden_cpu::path_meshes(scale) {
                for (total, c) in counts16.iter_mut().zip(golden_cpu::coverage(&mesh, w, h)) {
                    *total += (c * 16.0).round() as u32;
                }
            }
            let cell_of = |v: u32, cells: usize| {
                (((v as f32 + 0.5) / scale / golden_cpu::PATH_CELL) as usize).min(cells - 1)
            };
            let mut stats = [Stats::default(); 6];
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) as usize;
                    let cell = cell_of(y, golden_cpu::PATH_ROWS) * golden_cpu::PATH_COLS
                        + cell_of(x, golden_cpu::PATH_COLS);
                    let st = &mut stats[cell];
                    st.pixels += 1;
                    if frame.pixel_uncertain(x, y) {
                        st.excluded += 1;
                        continue;
                    }
                    let k4 = (0..4).filter(|&s| frame.coverage(x, y, s) > 0).count();
                    let c16 = counts16[i];
                    let px16 = [
                        sixteen[i * 4],
                        sixteen[i * 4 + 1],
                        sixteen[i * 4 + 2],
                        sixteen[i * 4 + 3],
                    ];
                    let d = max_diff(four[i], px16);
                    if (c16 == 0 && k4 == 0) || (c16 == 16 && k4 == 4) {
                        st.a += 1;
                        st.a_max = st.a_max.max(d);
                    } else if c16 > 0 && c16 < 16 {
                        st.b += 1;
                        st.b_sum += u64::from(d);
                        st.b_max = st.b_max.max(d);
                    } else {
                        st.mixed += 1;
                        st.mixed_max = st.mixed_max.max(d);
                    }
                }
            }
            for (cell, st) in stats.iter().enumerate() {
                eprintln!("G3 {name} ô {cell} ({}): {}", CELLS[cell], st.line());
                assert!(st.b > 0, "{name} ô {cell}: không có pixel mép");
                assert!(st.a_max <= 1, "{name} ô {cell}: (a) lệch {}", st.a_max);
                totals[cell].add(st);
            }
        }
        for (cell, t) in totals.iter().enumerate() {
            eprintln!("G3 gộp 4 scale ô {cell} ({}): {}", CELLS[cell], t.line());
        }
    }

    // ------------------------------------------------------------------ lưới ngẫu nhiên

    /// SplitMix64: tất định, đủ cho bộ sinh ca.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }

        fn unit(&mut self) -> f64 {
            (self.next() >> 11) as f64 / (1_u64 << 53) as f64
        }

        fn range(&mut self, lo: f64, hi: f64) -> f64 {
            lo + (hi - lo) * self.unit()
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }

        fn chance(&mut self, p: f64) -> bool {
            self.unit() < p
        }
    }

    /// Đoạn của bộ sinh (dp, giá trị đã là `f32`), độc lập với `Path` để oracle không đọc lại lyon.
    #[derive(Debug, Clone, Copy)]
    enum Seg {
        Move([f64; 2]),
        Line([f64; 2]),
        Quad([f64; 2], [f64; 2]),
        Cubic([f64; 2], [f64; 2], [f64; 2]),
        Close,
    }

    /// `p` làm tròn về `f32` (như `Point`); `lattice`: thêm làm tròn về bội 0,5 dp (mẫu dễ nằm đúng trên cạnh).
    fn grid(p: [f64; 2], lattice: bool) -> [f64; 2] {
        let p = if lattice {
            p.map(|v| (v * 2.0).round() / 2.0)
        } else {
            p
        };
        p.map(|v| f64::from(v as f32))
    }

    fn random_point(rng: &mut Rng, lattice: bool) -> [f64; 2] {
        grid([rng.range(0.0, 40.0), rng.range(0.0, 40.0)], lattice)
    }

    /// Đường cong ngẫu nhiên tới một điểm mới (đoạn thẳng nếu `!curves`); trả điểm cuối.
    fn random_curve(rng: &mut Rng, segs: &mut Vec<Seg>, lattice: bool, curves: bool) -> [f64; 2] {
        let p = random_point(rng, lattice);
        if !curves {
            segs.push(Seg::Line(p));
        } else if rng.chance(0.5) {
            segs.push(Seg::Quad(random_point(rng, lattice), p));
        } else {
            let c1 = random_point(rng, lattice);
            segs.push(Seg::Cubic(c1, random_point(rng, lattice), p));
        }
        p
    }

    /// Một hình ngẫu nhiên theo `kind` (6.4), trong `[0, 40]²` dp: 0 sao `{n/k}`; 1 lỗ lồng hai chiều; 2 chuỗi Bézier;
    /// 3 đoạn suy biến (độ dài 0, điểm lặp, gập ngược, thẳng hàng, đường con một điểm xen kẽ); 4 hình nhỏ hơn 1 dp;
    /// 5 đa giác tự cắt. `curves = false` thay đường cong bằng đoạn thẳng.
    fn random_shape(rng: &mut Rng, kind: usize, lattice: bool, curves: bool) -> Vec<Seg> {
        let mut segs = Vec::new();
        match kind {
            0 => {
                let n = 5 + rng.below(9);
                let k = 2 + rng.below(((n - 1) / 2).saturating_sub(1).max(1));
                let (cx, cy) = (rng.range(16.0, 24.0), rng.range(16.0, 24.0));
                let (r, a0) = (rng.range(4.0, 18.0), rng.range(0.0, TAU));
                for i in 0..n {
                    let a = a0 + TAU * (i * k % n) as f64 / n as f64;
                    let p = grid([cx + r * a.cos(), cy + r * a.sin()], lattice);
                    segs.push(if i == 0 { Seg::Move(p) } else { Seg::Line(p) });
                }
                segs.push(Seg::Close);
            }
            1 => {
                for j in 0..2 + rng.below(2) {
                    let r = 18.0 - 5.0 * j as f64;
                    let sides = 3 + rng.below(4);
                    let a0 = rng.range(0.0, TAU);
                    let dir = if rng.chance(0.5) { 1.0 } else { -1.0 };
                    for i in 0..sides {
                        let a = a0 + dir * TAU * i as f64 / sides as f64;
                        let p = grid([20.0 + r * a.cos(), 20.0 + r * a.sin()], lattice);
                        segs.push(if i == 0 { Seg::Move(p) } else { Seg::Line(p) });
                    }
                    segs.push(Seg::Close);
                }
            }
            2 => {
                segs.push(Seg::Move(random_point(rng, lattice)));
                for _ in 0..2 + rng.below(5) {
                    random_curve(rng, &mut segs, lattice, curves);
                }
                if rng.chance(0.5) {
                    segs.push(Seg::Close);
                }
            }
            3 => {
                let mut last = random_point(rng, lattice);
                segs.push(Seg::Move(last));
                for _ in 0..4 + rng.below(6) {
                    let q = random_point(rng, lattice);
                    match rng.below(6) {
                        0 => segs.push(Seg::Line(last)),
                        1 => {
                            segs.extend([Seg::Line(q), Seg::Line(q)]);
                            last = q;
                        }
                        2 => segs.extend([Seg::Line(q), Seg::Line(last)]),
                        3 => {
                            let t = rng.range(0.3, 0.7);
                            let mid = grid(
                                [
                                    last[0] + t * (q[0] - last[0]),
                                    last[1] + t * (q[1] - last[1]),
                                ],
                                false,
                            );
                            segs.extend([Seg::Line(mid), Seg::Line(q)]);
                            last = q;
                        }
                        4 => {
                            last = random_point(rng, lattice);
                            segs.extend([Seg::Move(q), Seg::Move(last)]);
                        }
                        _ => last = random_curve(rng, &mut segs, lattice, curves),
                    }
                }
                if rng.chance(0.3) {
                    segs.push(Seg::Close);
                }
            }
            4 => {
                let size = rng.range(0.2, 1.0);
                let o = [rng.range(0.0, 39.0), rng.range(0.0, 39.0)];
                let tiny = |rng: &mut Rng| {
                    grid(
                        [o[0] + rng.range(0.0, size), o[1] + rng.range(0.0, size)],
                        false,
                    )
                };
                segs.push(Seg::Move(tiny(rng)));
                for _ in 0..2 + rng.below(3) {
                    if curves && rng.chance(0.3) {
                        let c = tiny(rng);
                        segs.push(Seg::Quad(c, tiny(rng)));
                    } else {
                        segs.push(Seg::Line(tiny(rng)));
                    }
                }
                segs.push(Seg::Close);
            }
            _ => {
                segs.push(Seg::Move(random_point(rng, lattice)));
                for _ in 0..2 + rng.below(10) {
                    segs.push(Seg::Line(random_point(rng, lattice)));
                }
                segs.push(Seg::Close);
            }
        }
        segs
    }

    /// Dời mọi điểm `d` dp.
    fn shifted(segs: &[Seg], d: f64) -> Vec<Seg> {
        let m = |p: [f64; 2]| grid([p[0] + d, p[1] + d], false);
        segs.iter()
            .map(|s| match *s {
                Seg::Move(p) => Seg::Move(m(p)),
                Seg::Line(p) => Seg::Line(m(p)),
                Seg::Quad(c, p) => Seg::Quad(m(c), m(p)),
                Seg::Cubic(c1, c2, p) => Seg::Cubic(m(c1), m(c2), m(p)),
                Seg::Close => Seg::Close,
            })
            .collect()
    }

    fn build(segs: &[Seg]) -> Option<Path> {
        let p = |v: [f64; 2]| pt(v[0] as f32, v[1] as f32);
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

    const SCALE_CHOICES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

    /// Đích từ gốc tới hộp bao của lưới. Bộ sinh dời hình 2 dp + độ rộng nét nên gần như mọi lưới nằm ở toạ độ dương;
    /// riêng mũi nối Miter (tới `miter_limit × w` kể từ điểm nối: lyon chỉ cắt khi `|normal| > 2 × miter_limit`) có thể ra ngoài phía âm: phần đó không có mẫu nên không được so.
    fn mesh_target(mesh: &Mesh) -> Target {
        let (mut w, mut h) = (1.0_f32, 1.0_f32);
        for p in &mesh.positions {
            w = w.max(p[0]);
            h = h.max(p[1]);
        }
        Target::new(w.ceil() as u32 + 2, h.ceil() as u32 + 2)
    }

    fn edge_kind_name(kind: EdgeKind) -> &'static str {
        match kind {
            EdgeKind::Interior => "trong",
            EdgeKind::Single => "một",
            EdgeKind::SameSide => "cùng phía",
            EdgeKind::Crowded => "ba trở lên",
            EdgeKind::Degenerate => "suy biến",
        }
    }

    /// Một ca của bộ sinh lưới tô của I-P8 (seed cố định): chỉ số ca, path, luật tô, scale, lưới đã rasterize (`Err` kèm
    /// lý do khi `build`/`fill_mesh` từ chối).
    struct FillCase {
        case: usize,
        segs: Vec<Seg>,
        rule: FillRule,
        scale: f32,
        /// Lưới tô (pixel, `offset = 0`), nếu dựng được.
        mesh: Option<Mesh>,
        raster: Result<Raster, String>,
    }

    /// 2.000 lưới tô ngẫu nhiên của I-P8 (6 loại hình, toạ độ thực hoặc lưới 0,5 dp, NonZero/EvenOdd, 4 scale).
    fn fill_cases() -> Vec<FillCase> {
        fill_cases_of(FILL_SEED)
    }

    /// Seed của [`fill_cases`].
    const FILL_SEED: u64 = 0x5eed_b100_f111;

    /// Như [`fill_cases`], với seed khác.
    fn fill_cases_of(seed: u64) -> Vec<FillCase> {
        let mut rng = Rng(seed);
        (0..2000)
            .map(|case| {
                let lattice = rng.chance(0.5);
                let segs = shifted(&random_shape(&mut rng, case % 6, lattice, true), 2.0);
                let rule = if rng.chance(0.5) {
                    FillRule::NonZero
                } else {
                    FillRule::EvenOdd
                };
                let scale = SCALE_CHOICES[rng.below(4)];
                let mesh = build(&segs)
                    .ok_or_else(|| "PathBuilder::finish từ chối".to_string())
                    .and_then(|p| {
                        p.fill_mesh(rule, scale, MESH_TOLERANCE)
                            .map_err(|e| format!("fill_mesh: {e}"))
                    });
                let raster = mesh
                    .as_ref()
                    .map(|mesh| Raster::from_mesh(mesh, mesh_target(mesh)))
                    .map_err(Clone::clone);
                FillCase {
                    case,
                    segs,
                    rule,
                    scale,
                    mesh: mesh.ok(),
                    raster,
                }
            })
            .collect()
    }

    /// Số mẫu có bội > 1, theo thứ tự [`Mode::ALL`] (`[X4, Off]`).
    fn overlapping_samples(raster: &Raster) -> [usize; 2] {
        Mode::ALL.map(|mode| raster.multiplicity(mode).iter().filter(|&&c| c > 1).count())
    }

    /// Khoảng nút x `[lo, hi]` mà tam giác xoay dương `t` phủ ở hàng nút `y` (luật top-left, như [`inside_oriented`]).
    fn covered_row(t: [[i64; 2]; 3], y: i64) -> Option<(i64, i64)> {
        let (mut lo, mut hi) = (i64::MIN, i64::MAX);
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let c = dx * (y - a[1]);
            if dy == 0 {
                if c < 0 || (c == 0 && dx <= 0) {
                    return None;
                }
            } else if dy < 0 {
                lo = lo.max(a[0] - c.div_euclid(-dy));
            } else {
                hi = hi.min(a[0] - (-c).div_euclid(dy) - 1);
            }
        }
        (lo <= hi).then_some((lo, hi))
    }

    /// Một cạnh của tam giác xoay dương `a` hay `b` tách hẳn hai tam giác: phần trong của chúng không giao nhau. Loại sớm
    /// gần hết các cặp kề (chung cạnh hay đỉnh) trước khi quét từng hàng nút.
    fn separated(a: [[i64; 2]; 3], b: [[i64; 2]; 3]) -> bool {
        let by_side_of = |a: [[i64; 2]; 3], b: [[i64; 2]; 3]| {
            (0..3).any(|k| {
                b.iter()
                    .all(|&p| edge_function(a[k], a[(k + 1) % 3], p) <= 0)
            })
        };
        by_side_of(a, b) || by_side_of(b, a)
    }

    /// Một nút của lưới 1/256 px mà từ hai tam giác của `mesh` (đã snap) cùng phủ, nếu có. Bộ vẽ dịch lưới theo bội
    /// 1/256 px ([`crate::graphics::path::offset_pixels`]), nên lưới đã snap dời nguyên khối và mẫu của mọi độ dịch luôn
    /// rơi vào một nút: không có nút như vậy ⇔ không mẫu nào bị phủ hai lần ở **mọi** độ dịch (issue #162).
    fn doubly_covered_node(mesh: &Mesh) -> Option<[i64; 2]> {
        let mut triangles: Vec<([[i64; 2]; 3], [i64; 4])> = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|t| {
                let t = oriented(t.map(|i| {
                    let p = mesh.positions[i as usize];
                    [snap(f64::from(p[0])), snap(f64::from(p[1]))]
                }))?;
                let (x, y) = (t.map(|p| p[0]), t.map(|p| p[1]));
                let low = |v: [i64; 3]| v[0].min(v[1]).min(v[2]);
                let high = |v: [i64; 3]| v[0].max(v[1]).max(v[2]);
                Some((t, [low(x), high(x), low(y), high(y)]))
            })
            .collect();
        triangles.sort_unstable_by_key(|t| t.1[0]);
        for (i, (a, box_a)) in triangles.iter().enumerate() {
            for (b, box_b) in &triangles[i + 1..] {
                if box_b[0] > box_a[1] {
                    break;
                }
                if box_a[2].max(box_b[2]) > box_a[3].min(box_b[3]) || separated(*a, *b) {
                    continue;
                }
                for y in box_a[2].max(box_b[2])..=box_a[3].min(box_b[3]) {
                    let (Some(r), Some(s)) = (covered_row(*a, y), covered_row(*b, y)) else {
                        continue;
                    };
                    let x = r.0.max(s.0);
                    if x <= r.1.min(s.1) {
                        let node = [x, y];
                        assert!(inside_oriented(*a, node) && inside_oriented(*b, node));
                        return Some(node);
                    }
                }
            }
        }
        None
    }

    #[test]
    fn doubly_covered_node_sees_one_node_overlaps_and_not_shared_edges() {
        let mesh = |nodes: &[[i64; 2]], indices: &[u32]| Mesh {
            positions: nodes
                .iter()
                .map(|p| p.map(|v| (v as f64 / NODES as f64) as f32))
                .collect(),
            indices: indices.to_vec(),
        };
        // Hai nửa hình vuông chung đường chéo: không nút nào thuộc cả hai.
        let square = [[0, 0], [40, 0], [40, 40], [0, 40]];
        assert_eq!(
            doubly_covered_node(&mesh(&square, &[0, 1, 2, 0, 2, 3])),
            None
        );
        // Đỉnh thứ năm lấn qua đường chéo: có nút chồng, dù cách mọi vị trí mẫu ở dịch 0.
        let lapped = [[0, 0], [40, 0], [40, 40], [0, 40], [22, 18]];
        assert!(doubly_covered_node(&mesh(&lapped, &[0, 1, 2, 0, 4, 3])).is_some());
    }

    /// Mũi tên thứ `i` xoay góc bất kỳ, loại hình UI hay bị chồng nhất trong khảo sát issue #162.
    fn arrow(rng: &mut Rng) -> Vec<Seg> {
        let (cx, cy) = (rng.range(22.0, 30.0), rng.range(22.0, 30.0));
        let (r, angle) = (rng.range(3.0, 18.0), rng.range(0.0, TAU));
        let (c, s) = (angle.cos(), angle.sin());
        let mut segs: Vec<Seg> = [
            (-1.0, -0.2),
            (0.2, -0.2),
            (0.2, -0.6),
            (1.0, 0.0),
            (0.2, 0.6),
            (0.2, 0.2),
            (-1.0, 0.2),
        ]
        .iter()
        .enumerate()
        .map(|(i, &(x, y)): (usize, &(f64, f64))| {
            let p = [cx + r * (x * c - y * s), cy + r * (x * s + y * c)];
            if i == 0 { Seg::Move(p) } else { Seg::Line(p) }
        })
        .collect();
        segs.push(Seg::Close);
        segs
    }

    /// Issue #162: không độ dịch nào làm một mẫu của lưới tô bị phủ hai lần, trên 2.000 lưới của [`fill_cases`].
    #[test]
    fn fill_meshes_have_no_doubly_covered_node() {
        let cases = fill_cases();
        let bad: Vec<_> = cases
            .iter()
            .filter_map(|c| Some((c.case, doubly_covered_node(c.mesh.as_ref()?)?)))
            .collect();
        assert_eq!(cases.iter().filter(|c| c.mesh.is_some()).count(), 2000);
        assert!(bad.is_empty(), "{} lưới có nút chồng: {bad:?}", bad.len());
    }

    /// Như trên với 2.000 mũi tên xoay.
    #[test]
    fn rotated_arrows_have_no_doubly_covered_node() {
        let mut rng = Rng(0x162);
        let mut bad = Vec::new();
        for i in 0..2000 {
            let path = build(&arrow(&mut rng)).expect("path");
            let scale = SCALE_CHOICES[rng.below(4)];
            let mesh = path
                .fill_mesh(FillRule::NonZero, scale, MESH_TOLERANCE)
                .expect("mesh");
            if let Some(node) = doubly_covered_node(&mesh) {
                bad.push((i, node));
            }
        }
        assert!(bad.is_empty(), "{} lưới có nút chồng: {bad:?}", bad.len());
    }

    /// Khảo sát rộng của issue #162 (chạy tay): 20.000 lưới, 10 seed của `changes/ISSUE-162-survey`. Lưới còn chồng duy
    /// nhất là 5869: lyon tự sinh lưới chồng mà không tam giác nào lật, nên bộ lọc không bỏ gì và không tô lại.
    #[test]
    #[ignore = "khảo sát rộng, chạy tay"]
    fn wide_survey_leaves_only_the_recorded_overlap() {
        let mut bad = Vec::new();
        for s in 0..10 {
            for c in fill_cases_of(FILL_SEED + s as u64 * 0x1_0000_0001) {
                if c.mesh.as_ref().and_then(doubly_covered_node).is_some() {
                    bad.push(s * 2000 + c.case);
                }
            }
        }
        assert_eq!(bad, [5869]);
    }

    /// Ca của [`fill_cases`] được so vùng phủ ở **mọi** mẫu: hai ca chồng của b1 và ba ca từng chồng ở độ dịch lẻ (issue
    /// #162), đều là lưới mà lọc I-P8 bỏ tam giác rồi biên được tô lại.
    const FULL_COVERAGE_CASES: [usize; 5] = [272, 614, 705, 1623, 1767];
    /// Số mẫu ngẫu nhiên so vùng phủ ở mỗi lưới khác của [`fill_cases`].
    const COVERAGE_SAMPLES: usize = 128;

    /// Dịch (dp ở scale 1, không chia hết cho `1/2^SNAP_BITS` px, cả âm) của [`fill_overlaps_at_odd_offsets_are_the_recorded_ones`].
    /// Mỗi lưới còn dời thêm `+4` px nguyên để nằm trọn trong đích (phần lẻ của toạ độ, thứ quyết định snap, không đổi).
    const ODD_OFFSETS: [[f32; 2]; 4] = [
        [1.0 / 512.0, -1.0 / 512.0],
        [1.0 / 3.0, -1.0 / 3.0],
        [0.1, -0.1],
        [-2.6, 0.7],
    ];

    /// Ca chồng đã biết của [`fill_overlaps_at_odd_offsets_are_the_recorded_ones`]: `(ca, chỉ số trong [`ODD_OFFSETS`],
    /// số mẫu bội > 1 theo [`Mode::ALL`])`. Rỗng từ khi biên được tô lại (issue #162); trước đó là `(272, 2, [1, 0])`,
    /// `(614, 3, [1, 0])`, `(1623, 1, [0, 1])`: hai tam giác kề một tam giác lật chồng lên nhau.
    const KNOWN_ODD_OFFSET_OVERLAPS: [(usize, usize, [usize; 2]); 0] = [];

    /// I-P8 với `offset` (bắt buộc của b3, `changes/WP-PATH.md` mục 10): bộ vẽ cộng dịch pixel của `offset`
    /// (`path::offset_pixels`, cùng hàm bộ vẽ dùng, làm tròn về lưới 1/256 px) vào đỉnh pixel (`f64`) **trước** khi đổi
    /// NDC, nên GPU snap đỉnh đã dịch. Trên mọi lưới của [`fill_cases`] dịch theo [`ODD_OFFSETS`], tập lần có mẫu bội > 1
    /// (4 mẫu chuẩn và tâm) đúng bằng [`KNOWN_ODD_OFFSET_OVERLAPS`]. Test này đi qua phép đổi NDC `f32` thật;
    /// [`fill_meshes_have_no_doubly_covered_node`] kiểm mọi độ dịch nhưng coi lưới đã snap dời nguyên khối.
    #[test]
    fn fill_overlaps_at_odd_offsets_are_the_recorded_ones() {
        let cases = fill_cases();
        let (mut meshes, mut bad) = (0, Vec::new());
        for c in &cases {
            let Some(mesh) = &c.mesh else { continue };
            meshes += 1;
            let base = mesh_target(mesh);
            let target = Target::new(base.width + 8, base.height + 8);
            for (k, offset) in ODD_OFFSETS.into_iter().enumerate() {
                let [ox, oy] = crate::graphics::path::offset_pixels(pt(offset[0], offset[1]), 1.0);
                let (ox, oy) = (ox + 4.0, oy + 4.0);
                let positions: Vec<[f64; 2]> = mesh
                    .positions
                    .iter()
                    .map(|p| [f64::from(p[0]) + ox, f64::from(p[1]) + oy])
                    .collect();
                let raster = Raster::from_pixels(&positions, &mesh.indices, target);
                let over = overlapping_samples(&raster);
                if over != [0, 0] {
                    bad.push((c.case, k, over));
                }
            }
        }
        assert!(meshes > 1900, "{meshes} lưới");
        for case in FULL_COVERAGE_CASES {
            assert!(cases[case].mesh.is_some(), "ca {case} có lưới");
        }
        assert_eq!(
            bad,
            KNOWN_ODD_OFFSET_OVERLAPS.to_vec(),
            "(ca, dịch, mẫu bội > 1 [X4, Off]) khác tập đã biết"
        );
    }

    /// I-P8 (đích của b2): lưới tô không chồng (bội mẫu ≤ 1 ở 4 mẫu chuẩn và ở tâm) trên **mọi** lưới của
    /// [`fill_cases`], không loại ca nào. b1 có hai ca chồng đã biết (705, 1767: tam giác mảnh đổi chiều hoặc chung
    /// cạnh cùng phía sau snap); b2 lọc tam giác suy biến hay ngược chiều sau snap trong tessellation CPU
    /// (`changes/WP-PATH.md` mục 10). Lưới đối chứng (hai tam giác chồng, không cạnh chung) chứng tỏ phép kiểm thấy
    /// được chồng.
    ///
    /// Bội ≤ 1 không đủ: lưới mất tam giác (lọc bỏ nhầm) vẫn không chồng. Nên test còn so **vùng phủ** với oracle số vòng
    /// quấn (Oracle 2 của 6.4, [`Judge`], độc lập với lyon): ngoài khoảng an toàn, mẫu được phủ ⇔ oracle nói trong. So mọi
    /// mẫu của [`FULL_COVERAGE_CASES`] và [`COVERAGE_SAMPLES`] mẫu ngẫu nhiên (seed cố định) của mỗi lưới khác.
    #[test]
    fn fill_meshes_never_overlap() {
        let control = Raster::from_pixels(
            &[
                [1.0, 1.0],
                [6.0, 1.0],
                [1.0, 6.0],
                [2.0, 2.0],
                [7.0, 2.0],
                [2.0, 7.0],
            ],
            &[0, 1, 2, 3, 4, 5],
            Target::new(8, 8),
        );
        assert!(
            overlapping_samples(&control).iter().all(|&n| n > 0),
            "phép kiểm không thấy chồng ở đối chứng"
        );

        let cases = fill_cases();
        let (mut meshes, mut covered) = (0, 0_usize);
        let mut kinds = BTreeMap::<&str, usize>::new();
        let (mut bad, mut failed) = (Vec::new(), Vec::new());
        let mut sampler = Rng(0x5eed_c0fe_7a9e);
        // Vùng phủ: mẫu so, mẫu oracle nói trong, mẫu lệch; và (mẫu so, mẫu trong) của từng ca so đủ.
        let (mut compared, mut inside, mut lost) = (0_usize, 0_usize, Vec::<String>::new());
        let mut full = BTreeMap::<usize, (usize, usize)>::new();
        for c in &cases {
            let raster = match &c.raster {
                Ok(raster) => raster,
                Err(error) => {
                    failed.push(format!(
                        "ca {} {:?} scale {}: {error}; {:?}",
                        c.case, c.rule, c.scale, c.segs
                    ));
                    continue;
                }
            };
            meshes += 1;
            for e in raster.edges() {
                *kinds.entry(edge_kind_name(e.kind)).or_default() += 1;
            }
            for mode in Mode::ALL {
                let m = raster.multiplicity(mode);
                covered += m.iter().filter(|&&n| n > 0).count();
                if let Some(i) = m.iter().position(|&n| n > 1) {
                    bad.push(format!(
                        "ca {} {:?} scale {} {mode:?} mẫu {i} bội {}: {:?}",
                        c.case, c.rule, c.scale, m[i], c.segs
                    ));
                }
            }
            let judge = Judge::new(&OracleCase {
                segs: c.segs.clone(),
                style: None,
                rule: c.rule,
                scale: c.scale,
            })
            .expect("ca đã có lưới");
            let every = FULL_COVERAGE_CASES.contains(&c.case);
            let mut samples = Vec::new();
            if every {
                for mode in Mode::ALL {
                    for y in 0..judge.target.height {
                        for x in 0..judge.target.width {
                            samples.extend((0..mode.count()).map(|s| (mode, x, y, s)));
                        }
                    }
                }
            } else {
                for _ in 0..COVERAGE_SAMPLES {
                    let mode = Mode::ALL[sampler.below(2)];
                    let x = sampler.below(judge.target.width as usize) as u32;
                    let y = sampler.below(judge.target.height as usize) as u32;
                    samples.push((mode, x, y, sampler.below(mode.count())));
                }
            }
            for (mode, x, y, s) in samples {
                let Some((expected, m, distance)) = judge.verdict(mode, x, y, s) else {
                    continue;
                };
                compared += 1;
                inside += usize::from(expected);
                if every {
                    let entry = full.entry(c.case).or_default();
                    entry.0 += 1;
                    entry.1 += usize::from(expected);
                }
                if (m > 0) != expected {
                    lost.push(format!(
                        "ca {} {:?} scale {} {mode:?} ({x}, {y}) mẫu {s}: oracle {expected}, bội {m}, cách biên \
                         {distance:.4}: {:?}",
                        c.case, c.rule, c.scale, c.segs
                    ));
                }
            }
        }
        eprintln!(
            "fill overlap: {meshes} lưới, {} lỗi dựng lưới, {covered} mẫu phủ, cạnh {kinds:?}, {} ca chồng",
            failed.len(),
            bad.len()
        );
        eprintln!(
            "fill coverage: {compared} mẫu so ({inside} oracle nói trong), so đủ (mẫu so, trong) {full:?}, {} mẫu lệch",
            lost.len()
        );
        // Không ca nào được phép bỏ qua: mọi ca của bộ sinh phải có lưới (lượt gate của b2: đủ 2.000).
        assert!(failed.is_empty(), "{}", failed.join("\n"));
        assert_eq!((cases.len(), meshes), (2000, 2000));
        assert!(bad.is_empty(), "{}", bad[..bad.len().min(5)].join("\n"));
        assert!(
            lost.is_empty(),
            "{} mẫu lệch vùng phủ:\n{}",
            lost.len(),
            lost[..lost.len().min(5)].join("\n")
        );
        // Không qua rỗng: các ca so đủ có mẫu trong vùng tô, và phần ngẫu nhiên so đủ nhiều mẫu.
        for case in FULL_COVERAGE_CASES {
            let (n, i) = full.get(&case).copied().unwrap_or_default();
            assert!(n > 1000 && i > 100, "ca {case}: {n} mẫu so, {i} mẫu trong");
        }
        assert!(
            compared > 100_000 && inside > 10_000,
            "{compared} mẫu so, {inside} mẫu trong"
        );
    }

    /// Ngoại lệ `Piece::at_junction` (PM duyệt 2026-12-18): hai Bézier **liền nhau** chung đúng một chỗ nối được miễn
    /// khỏi cặp xa, kể cả khi chúng cắt nhau ở lòng. Ca: hai cung "lò xo" cắt nhau ngay trên chỗ nối (18, 4), thành một
    /// vòng nhỏ có số vòng quấn −2 (NonZero tô, EvenOdd thủng); ba cạnh thẳng khép đường con ở xa các cung. Miễn chỉ bỏ
    /// hạng công theo cặp xa, lưới vẫn phải đúng: so mọi mẫu với oracle số vòng quấn (độc lập với lyon), ở cả hai luật.
    #[test]
    fn adjacent_curves_crossing_inside_are_exempt_and_filled_right() {
        let segs = vec![
            Seg::Move([8.0, 4.0]),
            Seg::Cubic([4.0, 24.0], [22.0, 24.0], [18.0, 4.0]),
            Seg::Cubic([14.0, 24.0], [32.0, 24.0], [28.0, 4.0]),
            Seg::Line([28.0, 1.0]),
            Seg::Line([8.0, 1.0]),
            Seg::Close,
        ];
        let scale = 4.0;
        let path = build(&segs).expect("path");
        let count = path.pair_count_for_test(scale);
        assert!(count.pairs >= 1, "{count:?}");
        assert_eq!(count.far, 0, "cặp liền nhau được miễn: {count:?}");
        let judges = [FillRule::NonZero, FillRule::EvenOdd].map(|rule| {
            Judge::new(&OracleCase {
                segs: segs.clone(),
                style: None,
                rule,
                scale,
            })
            .expect("có lưới")
        });
        let target = judges[0].target;
        assert_eq!(judges[1].target, target);
        // Mẫu so, mẫu lệch, và mẫu trong vòng ở chỗ nối (oracle: NonZero trong, EvenOdd ngoài).
        let (mut compared, mut lost, mut ring) = (0_usize, Vec::<String>::new(), 0_usize);
        for mode in Mode::ALL {
            for y in 0..target.height {
                for x in 0..target.width {
                    for s in 0..mode.count() {
                        let verdicts = judges.each_ref().map(|j| j.verdict(mode, x, y, s));
                        for (rule, verdict) in ["NonZero", "EvenOdd"].iter().zip(&verdicts) {
                            let Some((expected, m, distance)) = *verdict else {
                                continue;
                            };
                            compared += 1;
                            if (m > 0) != expected {
                                lost.push(format!(
                                    "{rule} {mode:?} ({x}, {y}) mẫu {s}: oracle {expected}, bội {m}, cách biên \
                                     {distance:.4}"
                                ));
                            }
                        }
                        if let [Some((true, ..)), Some((false, ..))] = verdicts {
                            ring += 1;
                        }
                    }
                }
            }
        }
        eprintln!(
            "adjacent crossing curves: {count:?}, {compared} mẫu so, {ring} mẫu trong vòng, {} mẫu lệch",
            lost.len()
        );
        assert!(
            lost.is_empty(),
            "{} mẫu lệch:\n{}",
            lost.len(),
            lost[..lost.len().min(5)].join("\n")
        );
        // Không qua rỗng: vòng ở chỗ nối có mẫu được so, tức hai cung thật sự cắt nhau.
        assert!(ring > 100, "{ring} mẫu trong vòng");
        assert!(compared > 10_000, "{compared} mẫu so");
    }

    /// Đường con đã làm phẳng của oracle (pixel `f64`).
    struct Sub {
        points: Vec<[f64; 2]>,
        closed: bool,
    }

    impl Sub {
        /// Các đoạn; `close_all`: đóng ngầm cả đường con mở (luật tô).
        fn segments(&self, close_all: bool) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
            let n = self.points.len();
            let closing = (self.closed || close_all) && n > 1;
            (0..n.saturating_sub(1))
                .map(|i| (self.points[i], self.points[i + 1]))
                .chain(closing.then(|| (self.points[n - 1], self.points[0])))
        }
    }

    fn lerp(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }

    fn norm(v: [f64; 2]) -> f64 {
        v[0].hypot(v[1])
    }

    fn second_difference(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
        norm([a[0] - 2.0 * b[0] + c[0], a[1] - 2.0 * b[1] + c[1]])
    }

    /// Toạ độ pixel của điểm dp: nhân `scale` bằng `f32` như `Path::prepare`.
    fn to_pixel(p: [f64; 2], scale: f32) -> [f64; 2] {
        [
            f64::from(p[0] as f32 * scale),
            f64::from(p[1] as f32 * scale),
        ]
    }

    /// Làm phẳng `segs` ở `scale` với sai số ≤ `tolerance` px (cận đạo hàm bậc hai, chia đều), độc lập với lyon: bậc 2 cần
    /// `n ≥ √(|p0 − 2p1 + p2| / 4τ)`, bậc 3 cần `n ≥ √(6M / 8τ)` với `M` = hiệu bậc hai lớn nhất.
    fn flatten(segs: &[Seg], scale: f32, tolerance: f64) -> Vec<Sub> {
        let mut subs: Vec<Sub> = Vec::new();
        let mut last = [0.0; 2];
        for s in segs {
            match *s {
                Seg::Move(p) => {
                    last = to_pixel(p, scale);
                    subs.push(Sub {
                        points: vec![last],
                        closed: false,
                    });
                }
                Seg::Line(p) => {
                    last = to_pixel(p, scale);
                    subs.last_mut().expect("move").points.push(last);
                }
                Seg::Quad(c, p) => {
                    let (p0, p1, p2) = (last, to_pixel(c, scale), to_pixel(p, scale));
                    let d = second_difference(p0, p1, p2);
                    let n = (d / (4.0 * tolerance)).sqrt().ceil().max(1.0) as usize;
                    let sub = subs.last_mut().expect("move");
                    for i in 1..=n {
                        let t = i as f64 / n as f64;
                        sub.points.push(lerp(lerp(p0, p1, t), lerp(p1, p2, t), t));
                    }
                    last = p2;
                }
                Seg::Cubic(c1, c2, p) => {
                    let (p0, p1) = (last, to_pixel(c1, scale));
                    let (p2, p3) = (to_pixel(c2, scale), to_pixel(p, scale));
                    let m = second_difference(p0, p1, p2).max(second_difference(p1, p2, p3));
                    let n = (6.0 * m / (8.0 * tolerance)).sqrt().ceil().max(1.0) as usize;
                    let sub = subs.last_mut().expect("move");
                    for i in 1..=n {
                        let t = i as f64 / n as f64;
                        let (a, b, c) = (lerp(p0, p1, t), lerp(p1, p2, t), lerp(p2, p3, t));
                        sub.points.push(lerp(lerp(a, b, t), lerp(b, c, t), t));
                    }
                    last = p3;
                }
                Seg::Close => subs.last_mut().expect("move").closed = true,
            }
        }
        subs
    }

    /// Đầu mút gốc (không gồm điểm làm phẳng), pixel.
    fn original_points(segs: &[Seg], scale: f32) -> Vec<[f64; 2]> {
        segs.iter()
            .filter_map(|s| match *s {
                Seg::Move(p) | Seg::Line(p) | Seg::Quad(_, p) | Seg::Cubic(_, _, p) => {
                    Some(to_pixel(p, scale))
                }
                Seg::Close => None,
            })
            .collect()
    }

    fn distance_to(subs: &[Sub], p: [f64; 2], close_all: bool) -> f64 {
        subs.iter()
            .flat_map(|sub| sub.segments(close_all))
            .map(|(a, b)| segment_distance(p, a, b))
            .fold(f64::INFINITY, f64::min)
    }

    /// Số vòng quấn của các đường con (đóng ngầm) quanh `p`.
    fn winding(subs: &[Sub], p: [f64; 2]) -> i32 {
        let mut w = 0;
        for (a, b) in subs.iter().flat_map(|sub| sub.segments(true)) {
            let cross = (b[0] - a[0]) * (p[1] - a[1]) - (p[0] - a[0]) * (b[1] - a[1]);
            if a[1] <= p[1] {
                if b[1] > p[1] && cross > 0.0 {
                    w += 1;
                }
            } else if b[1] <= p[1] && cross < 0.0 {
                w -= 1;
            }
        }
        w
    }

    /// Ca của oracle: path, kiểu nét (`None` = tô), luật tô, scale.
    struct OracleCase {
        segs: Vec<Seg>,
        style: Option<StrokeStyle>,
        rule: FillRule,
        scale: f32,
    }

    fn random_oracle_case(rng: &mut Rng, case: usize) -> OracleCase {
        let stroke = case % 5 >= 3;
        let lattice = rng.chance(0.5);
        let scale = SCALE_CHOICES[rng.below(4)];
        let style = stroke.then(|| {
            let width = if rng.chance(0.1) {
                rng.range(12.0, 40.0)
            } else {
                rng.range(0.1, 12.0)
            };
            let (join, cap) = if rng.chance(0.4) {
                (LineJoin::Round, LineCap::Round)
            } else {
                (
                    [LineJoin::Miter, LineJoin::Round, LineJoin::Bevel][rng.below(3)],
                    [LineCap::Butt, LineCap::Round, LineCap::Square][rng.below(3)],
                )
            };
            StrokeStyle::new(width as f32)
                .expect("width")
                .with_join(join)
                .with_cap(cap)
                .with_miter_limit(rng.range(1.0, 50.0) as f32)
                .expect("miter limit")
        });
        let round = style.is_some_and(|s| s.join == LineJoin::Round && s.cap == LineCap::Round);
        let pad = 2.0 + style.map_or(0.0, |s| f64::from(s.width));
        let shape = random_shape(rng, case % 6, lattice, style.is_none() || round);
        let rule = if rng.chance(0.5) {
            FillRule::NonZero
        } else {
            FillRule::EvenOdd
        };
        OracleCase {
            segs: shifted(&shape, pad),
            style,
            rule,
            scale,
        }
    }

    /// Phán quyết của Oracle 2 cho một ca: lưới đã rasterize, path làm phẳng, khoảng an toàn và vùng loại của nét.
    struct Judge {
        target: Target,
        raster: Raster,
        mult: [Vec<u16>; 2],
        subs: Vec<Sub>,
        margin: f64,
        stroke: bool,
        rule: FillRule,
        round: bool,
        width: f64,
        reach: f64,
        corners: Vec<[f64; 2]>,
        dots: Vec<[f64; 2]>,
    }

    impl Judge {
        /// `None` khi `build`/tessellation từ chối ca.
        fn new(c: &OracleCase) -> Option<Self> {
            let path = build(&c.segs)?;
            let mesh = match &c.style {
                Some(s) => path.stroke_mesh(s, c.scale, MESH_TOLERANCE).ok()?,
                None => path.fill_mesh(c.rule, c.scale, MESH_TOLERANCE).ok()?,
            };
            let target = mesh_target(&mesh);
            let raster = Raster::from_mesh(&mesh, target);
            let max_coord = mesh
                .positions
                .iter()
                .flatten()
                .fold(0.0_f32, |m, v| m.max(v.abs()));
            let rho = f64::from(max_coord) * 2.0_f64.powi(-23);
            let tol = f64::from(MESH_TOLERANCE);
            let stroke = c.style.is_some();
            let margin = if stroke { 2.0 * tol } else { tol }
                + ORACLE_TOLERANCE
                + raster.max_reach_px()
                + rho;
            let subs = flatten(&c.segs, c.scale, ORACLE_TOLERANCE);
            let mult = [
                raster.multiplicity(Mode::Msaa4),
                raster.multiplicity(Mode::Aliased),
            ];
            let round = c
                .style
                .is_some_and(|s| s.join == LineJoin::Round && s.cap == LineCap::Round);
            let width = c.style.map_or(0.0, |s| f64::from(s.width * c.scale));
            let reach = width * c.style.map_or(0.0, |s| f64::from(s.miter_limit));
            let dots = subs
                .iter()
                .filter(|s| s.points.len() > 1 && s.points.iter().all(|p| *p == s.points[0]))
                .map(|s| s.points[0])
                .collect();
            Some(Self {
                target,
                raster,
                mult,
                subs,
                margin,
                stroke,
                rule: c.rule,
                round,
                width,
                reach,
                corners: original_points(&c.segs, c.scale),
                dots,
            })
        }

        /// `None`: mẫu trong khoảng an toàn hoặc gần chỗ nối (chỉ đếm). `Some((oracle trong, bội của lưới, khoảng cách
        /// tới biên của oracle))`.
        fn verdict(&self, mode: Mode, x: u32, y: u32, s: usize) -> Option<(bool, u16, f64)> {
            let sp = sample_point(mode, x, y, s);
            let p = [sp[0] as f64 / NODES as f64, sp[1] as f64 / NODES as f64];
            let within = |points: &[[f64; 2]], r: f64| {
                points.iter().any(|c| norm([p[0] - c[0], p[1] - c[1]]) <= r)
            };
            let (expected, distance) = if self.stroke {
                if (!self.round && within(&self.corners, self.reach))
                    || within(&self.dots, self.width)
                {
                    return None;
                }
                let d = distance_to(&self.subs, p, false);
                (d <= self.width / 2.0, d - self.width / 2.0)
            } else {
                let w = winding(&self.subs, p);
                let inside = match self.rule {
                    FillRule::NonZero => w != 0,
                    FillRule::EvenOdd => w % 2 != 0,
                };
                (inside, distance_to(&self.subs, p, true))
            };
            if distance.abs() <= self.margin {
                return None;
            }
            let mi = usize::from(mode == Mode::Aliased);
            let i = (y as usize * self.target.width as usize + x as usize) * mode.count() + s;
            Some((expected, self.mult[mi][i], distance))
        }
    }

    /// Một mẫu lệch của Oracle 2: chỉ số ca, ca là nét `Round/Round`, lưới phủ mẫu mà oracle nói ngoài, mô tả.
    struct Mismatch {
        case: usize,
        round: bool,
        covers_outside: bool,
        text: String,
    }

    /// Chạy Oracle 2 trên 1.000 ca ngẫu nhiên (`round_strokes`: gồm cả nét `Round/Round`), 400 mẫu mỗi ca (80 % X4, 20 %
    /// tâm); in tổng kết, phần trăm mẫu bội > 1 của lưới nét (Oracle 4) và số cạnh theo loại của lưới nét; trả số mẫu đã
    /// so và các mẫu lệch.
    fn run_oracle(round_strokes: bool) -> (usize, Vec<Mismatch>) {
        let mut rng = Rng(0x5eed_b100_0a1e);
        let (mut compared, mut near, mut meshes, mut rejected, mut left_out) =
            (0_usize, 0_usize, 0, 0, 0);
        let (mut stroke_covered, mut stroke_overlap) = (0_usize, 0_usize);
        let mut kinds = BTreeMap::<&str, usize>::new();
        let mut bad = Vec::new();
        for case in 0..1000 {
            let c = random_oracle_case(&mut rng, case);
            if !round_strokes
                && c.style
                    .is_some_and(|s| s.join == LineJoin::Round && s.cap == LineCap::Round)
            {
                left_out += 1;
                continue;
            }
            let Some(judge) = Judge::new(&c) else {
                rejected += 1;
                continue;
            };
            meshes += 1;
            if judge.stroke {
                for e in judge.raster.edges() {
                    *kinds.entry(edge_kind_name(e.kind)).or_default() += 1;
                }
                stroke_covered += judge.mult[0].iter().filter(|&&m| m > 0).count();
                stroke_overlap += judge.mult[0].iter().filter(|&&m| m > 1).count();
            }
            for _ in 0..400 {
                let mode = if rng.chance(0.8) {
                    Mode::Msaa4
                } else {
                    Mode::Aliased
                };
                let x = rng.below(judge.target.width as usize) as u32;
                let y = rng.below(judge.target.height as usize) as u32;
                let s = rng.below(mode.count());
                let Some((expected, m, distance)) = judge.verdict(mode, x, y, s) else {
                    near += 1;
                    continue;
                };
                compared += 1;
                if (m > 0) != expected {
                    bad.push(Mismatch {
                        case,
                        round: judge.stroke && judge.round,
                        covers_outside: m > 0,
                        text: format!(
                            "ca {case} {} scale {} {mode:?} ({x}, {y}) mẫu {s}: oracle {expected}, bội {m}, cách biên \
                             {distance:.4} (khoảng {:.4}); {:?} {:?} {:?}",
                            if judge.stroke { "nét" } else { "tô" },
                            c.scale,
                            judge.margin,
                            c.style,
                            c.rule,
                            c.segs
                        ),
                    });
                }
            }
        }
        eprintln!(
            "winding oracle (nét Round/Round: {round_strokes}): {meshes} lưới ({rejected} bỏ, {left_out} ca nét Round/Round \
             không chạy), {compared} mẫu so, {near} mẫu trong khoảng an toàn hoặc gần chỗ nối, {} lệch",
            bad.len()
        );
        eprintln!(
            "stroke overlap (X4): {stroke_overlap}/{stroke_covered} mẫu phủ có bội > 1 = {:.3} %; cạnh lưới nét {kinds:?}",
            100.0 * stroke_overlap as f64 / stroke_covered.max(1) as f64
        );
        (compared, bad)
    }

    /// Mô tả tối đa năm mẫu lệch đầu tiên.
    fn first_mismatches(bad: &[Mismatch]) -> String {
        bad.iter()
            .take(5)
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Phần của Oracle 2 (6.4) khớp lyon: tô (mọi luật) và nét không `Round/Round` (polyline, chỉ so mẫu cách mọi đầu mút
    /// gốc hơn `w × miter_limit`) khớp lưới 100 % ngoài khoảng an toàn (tô `tol + τ_o + r + ρ`, nét `2·tol + τ_o + r + ρ`).
    #[test]
    fn winding_oracle_holds_for_fills_and_non_round_strokes() {
        let (compared, bad) = run_oracle(false);
        assert!(
            bad.is_empty(),
            "{} lệch:\n{}",
            bad.len(),
            first_mismatches(&bad)
        );
        assert!(compared > 200_000, "{compared} mẫu so");
    }

    /// Mẫu lệch đã biết của Oracle 2 trên nét `Round/Round` (b1 fix1): `(ca, số mẫu lệch)` của [`run_oracle`]`(true)`.
    /// Mọi mẫu lệch là lưới phủ mẫu cách đường tâm hơn `w/2 + khoảng an toàn`.
    const KNOWN_ROUND_STROKE_MISMATCHES: [(usize, usize); 10] = [
        (94, 2),
        (123, 3),
        (279, 1),
        (509, 1),
        (639, 1),
        (668, 1),
        (698, 1),
        (773, 1),
        (778, 3),
        (904, 7),
    ];

    /// Oracle 2 của 6.4 trên mọi ca, gồm nét `Round/Round` (trong ⇔ khoảng cách tới đường tâm làm phẳng ở `τ_o` ≤ w/2):
    /// tô và nét kiểu khác không lệch mẫu nào, nét `Round/Round` lệch **đúng** các mẫu của [`KNOWN_ROUND_STROKE_MISMATCHES`].
    ///
    /// Chẩn đoán b1 fix1 (`changes/WP-PATH.md` mục 10): lệch không do giả định khoảng an toàn của oracle mà do cách lyon
    /// 1.0.23 dựng nét, vượt dung sai tài liệu của nó (`StrokeOptions::tolerance`: khoảng cách lớn nhất tới path):
    /// - mỗi bước làm phẳng đường cong quay dưới 90° nối bằng miter không giới hạn (`stroke.rs`, nhánh nhanh
    ///   `fixed_width_step_impl`): đỉnh ngoài cách đường tâm `w/2 / cos(θ/2)`, `θ` là góc quay giữa hai dây cung; phủ thừa
    ///   `w/2 × (1/cos(θ/2) − 1)`, không giảm theo tolerance gần chỗ cong gắt (tới 4,46 px ở tolerance 0,05);
    /// - đỉnh phía trong (giao hai cạnh lệch) ở chỗ nối thật: đỉnh cách đường tâm đúng w/2, nhưng tam giác nối chúng phủ
    ///   mẫu ngoài nét, không phụ thuộc tolerance.
    ///
    /// Cung tròn của nối và đầu nét có đỉnh đúng trên vòng bán kính w/2 (đa giác nội tiếp), nên không phủ thừa.
    ///
    /// Đây là phát hiện sản phẩm chờ PM: khi lưới nét được sửa (hay đổi bộ dựng nét), test này **đỏ** và phải được thay bằng
    /// `winding_oracle_agrees_with_lyon_away_from_edges` nghiêm ngặt (0 mẫu lệch).
    #[test]
    fn known_round_stroke_mismatches_are_exactly_the_recorded_ones() {
        let (compared, bad) = run_oracle(true);
        let other: Vec<&Mismatch> = bad.iter().filter(|b| !b.round).collect();
        assert!(
            other.is_empty(),
            "{} lệch ngoài nét Round/Round:\n{}",
            other.len(),
            other
                .iter()
                .take(5)
                .map(|b| b.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        );
        assert!(
            bad.iter().all(|b| b.covers_outside),
            "có mẫu trong nét mà lưới không phủ:\n{}",
            first_mismatches(&bad)
        );
        let mut found = BTreeMap::<usize, usize>::new();
        for b in &bad {
            *found.entry(b.case).or_default() += 1;
        }
        let found: Vec<(usize, usize)> = found.into_iter().collect();
        eprintln!("known round stroke mismatches: {found:?}");
        assert_eq!(
            found,
            KNOWN_ROUND_STROKE_MISMATCHES,
            "{}",
            first_mismatches(&bad)
        );
        assert!(compared > 200_000, "{compared} mẫu so");
    }

    // ------------------------------------------------------------------ golden (6.2)

    /// Golden `path_msaa4_*` (G-1) và `path_aliased_*` (G-2) của 6.2: ảnh tham chiếu của sáu ô ở mọi scale, so như `path_*`
    /// (`CPU_TOLERANCE`, ngoại lệ 5‰). Ảnh do PM duyệt; không sinh lại bằng `MACON_UPDATE_GOLDEN` khi chưa được duyệt.
    #[test]
    fn path_reference_matches_msaa4_and_aliased_goldens() {
        for (mode, prefix) in [(Mode::Msaa4, "path_msaa4"), (Mode::Aliased, "path_aliased")] {
            for (scale, name) in golden_cpu::SCALES {
                let frame = golden_cells(scale, mode);
                let rgba = frame.image().concat();
                golden_cpu::check(
                    &format!("{prefix}_{name}.png"),
                    frame.target.width,
                    frame.target.height,
                    &rgba,
                    5,
                );
            }
        }
    }

    /// Golden #12 `path_alpha_msaa4_1x` và #13 `path_extreme_msaa4_1x` (6.2): ảnh tham chiếu X4 ở 1x, so như `path_*`
    /// (`CPU_TOLERANCE`, ngoại lệ 5‰). Ở #12: hàng tô không mẫu nào bị phủ hai lần, hàng nét có mẫu bị phủ hai lần (C-P7).
    /// Ảnh do PM duyệt; không sinh lại bằng `MACON_UPDATE_GOLDEN` khi chưa được duyệt.
    #[test]
    fn path_reference_matches_alpha_and_extreme_goldens() {
        let alpha = alpha_cells(Mode::Msaa4);
        let (mut fill_twice, mut stroke_twice) = (0, 0);
        for y in 0..alpha.target.height {
            for x in 0..alpha.target.width {
                for s in 0..Mode::Msaa4.count() {
                    if alpha.coverage(x, y, s) > 1 {
                        if (y as f32) < golden_cpu::PATH_CELL {
                            fill_twice += 1;
                        } else {
                            stroke_twice += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(fill_twice, 0, "tô trộn hai lần");
        assert!(stroke_twice > 0, "nét tự cắt không trộn hai lần");
        for (name, frame) in [
            ("path_alpha_msaa4_1x.png", alpha),
            ("path_extreme_msaa4_1x.png", extreme_cells(Mode::Msaa4)),
        ] {
            let rgba = frame.image().concat();
            golden_cpu::check(name, frame.target.width, frame.target.height, &rgba, 5);
        }
    }

    /// Golden #9 `path_paint_msaa4_1x`, #10 `path_paint_msaa4_2x` và #11 `path_paint_aliased_1x` (6.2, b4): ảnh tham chiếu
    /// [`paint_cells_frame`] của sáu ô path tô `Paint`, so như `path_*` (`CPU_TOLERANCE`, ngoại lệ 5‰). CPU so với CPU nên
    /// không dùng mặt nạ gián đoạn. Ảnh do PM duyệt; không sinh lại bằng `MACON_UPDATE_GOLDEN` khi chưa được duyệt.
    #[test]
    fn path_reference_matches_paint_goldens() {
        for (scale, mode, name) in [
            (1.0, Mode::Msaa4, "path_paint_msaa4_1x.png"),
            (2.0, Mode::Msaa4, "path_paint_msaa4_2x.png"),
            (1.0, Mode::Aliased, "path_paint_aliased_1x.png"),
        ] {
            let (frame, _) = paint_cells_frame(scale, mode);
            let rgba = frame.image().concat();
            golden_cpu::check(name, frame.target.width, frame.target.height, &rgba, 5);
        }
    }

    /// Đầu mút nằm đúng trên mặt cắt (review pathb7-r2 mục 2; hành vi giữ nguyên, xem `Clipper::triangle`): luật dấu của bộ
    /// cắt sinh hai đỉnh trùng vị trí P (khác chỉ số) và hai tam giác suy biến; độ phủ vẫn bằng đúng đa giác `P, Q, X` không
    /// có đỉnh trùng, và không có cạnh nào thành cạnh trong. Hai tam giác chung cạnh qua mặt cắt dùng chung đỉnh mới trên
    /// cạnh đó: đoạn còn lại của cạnh chung là cạnh trong, không mẫu nào bị phủ hai lần.
    #[test]
    fn clipping_a_vertex_on_a_plane_keeps_the_coverage() {
        let target = Target::new(16, 16);
        // P nằm đúng trên mặt x = W (NDC x = 1), Q trong, R ngoài; X = giao của Q–R với x = 16 (chính xác: (16, 10)).
        let (p, q, r, x) = ([16.0, 4.0], [8.0, 8.0], [24.0, 12.0], [16.0, 10.0]);
        let clipped = Raster::from_pixels_clipped(&[p, q, r], &[0, 1, 2], target, Clipping::Exact);
        let plain = Raster::from_pixels(&[p, q, x], &[0, 1, 2], target);
        for mode in Mode::ALL {
            assert_eq!(
                clipped.multiplicity(mode),
                plain.multiplicity(mode),
                "{}: độ phủ như đa giác không có đỉnh trùng",
                mode.name()
            );
        }
        let node = |v: [f64; 2]| [snap(v[0]), snap(v[1])];
        let at_p = clipped.vertices().iter().filter(|&&v| v == node(p)).count();
        assert_eq!(
            at_p, 3,
            "đỉnh gốc P và hai đỉnh trùng (t = 0 khi vào, t = 1 khi ra)"
        );
        assert!(
            clipped.edges().iter().all(|e| e.kind != EdgeKind::Interior),
            "{:?}",
            clipped.edges()
        );

        // Q–R là cạnh chung của hai tam giác, A và B ở hai phía của nó, cả hai tam giác cắt qua mặt x = 16.
        let (a, b) = ([12.0, 2.0], [12.0, 15.0]);
        let pair = Raster::from_pixels_clipped(
            &[q, r, a, b],
            &[0, 1, 2, 0, 3, 1],
            target,
            Clipping::Exact,
        );
        let shared: Vec<usize> = pair
            .vertices()
            .iter()
            .enumerate()
            .filter(|&(_, &v)| v == node(x))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(shared.len(), 1, "một đỉnh mới chung cho cạnh chung");
        let kind = pair
            .edges()
            .iter()
            .find(|e| (e.a.min(e.b), e.a.max(e.b)) == (0, shared[0] as u32))
            .map(|e| e.kind);
        assert_eq!(kind, Some(EdgeKind::Interior), "Q–X là cạnh trong");
        for mode in Mode::ALL {
            let most = pair.multiplicity(mode).into_iter().max();
            assert_eq!(
                most,
                Some(1),
                "{}: không mẫu nào bị phủ hai lần",
                mode.name()
            );
        }
    }
}
