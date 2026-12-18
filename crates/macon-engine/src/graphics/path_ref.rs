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
//! 7. **Mẫu không chắc** (3.14): đỉnh không chắc khi một toạ độ cách điểm giữa hai nút snap ít hơn
//!    `δ = 2^−22 × max(|x|, |y|, W, H)` px; mẫu không chắc khi cách một **cạnh biên** có đầu mút không chắc ít hơn
//!    `r = √2 × 2^−b × ⌊1 + δ / 2^−b⌋` px. Cạnh trong = cặp chỉ số thuộc đúng hai tam giác không suy biến mà hai đỉnh còn lại
//!    nằm ở hai phía khác nhau, khác 0; mọi cạnh khác là cạnh biên ([`EdgeKind`]).
//!
//! # Tiền đề
//! Tham chiếu chỉ đúng trên adapter có bốn mẫu ở vị trí chuẩn, snap `1/2^b` gần nhất và một luật hoà cố định (3.14). Mới
//! đo trên llvmpipe home1 (b0, `changes/WP-PATH.md` mục 10); WARP, lavapipe CI và RTX chưa đo snap, luật hoà hay `ε_q`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::geometry::Color;
use crate::graphics::golden_cpu::{SAMPLE_UNIT, STANDARD_POSITIONS};
use crate::graphics::path::Mesh;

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
    let _ = (p, target);
    todo!("b1: to_ndc")
}

/// Pixel `f64` của NDC `f32` (phép ngược của [`to_ndc`], tính bằng `f64`).
pub(crate) fn ndc_to_pixel(ndc: [f32; 2], target: Target) -> [f64; 2] {
    let _ = (ndc, target);
    todo!("b1: ndc_to_pixel")
}

/// Toạ độ pixel `v` snap về nút gần nhất (đơn vị 1/[`NODES`] px), hoà về số chẵn.
pub(crate) fn snap(v: f64) -> i64 {
    let _ = v;
    todo!("b1: snap")
}

/// Hàm cạnh của `a → b` tại `p` (đơn vị nút), chính xác bằng `i128`: dương ở phía phải khi nhìn theo `a → b` (y xuống).
pub(crate) fn edge_function(a: [i64; 2], b: [i64; 2], p: [i64; 2]) -> i128 {
    let _ = (a, b, p);
    todo!("b1: edge_function")
}

/// Tam giác `tri` (đơn vị nút) có phủ điểm `p` không, theo luật top-left; tam giác suy biến không phủ gì.
pub(crate) fn covers(tri: [[i64; 2]; 3], p: [i64; 2]) -> bool {
    let _ = (tri, p);
    todo!("b1: covers")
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
        let _ = (positions, indices, target);
        todo!("b1: Raster::from_pixels")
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
    pub(crate) fn for_each_cover(&self, mode: Mode, f: impl FnMut(usize, u32, u32, usize)) {
        let _ = (mode, f);
        todo!("b1: Raster::for_each_cover")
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
        let _ = mode;
        todo!("b1: Raster::uncertainty")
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
    let _ = c;
    todo!("b1: srgb_to_linear")
}

/// Linear (kẹp 0..1) → mã sRGB chưa làm tròn (0..255).
fn encode(l: f64) -> f64 {
    let _ = l;
    todo!("b1: encode")
}

/// Màu đặc `color` thành Linear premultiplied `f64`.
pub(crate) fn solid(color: Color) -> [f64; 4] {
    let _ = color;
    todo!("b1: solid")
}

/// Một lần trộn source-over tại một mẫu rồi lưu 8 bit (RGB mã sRGB, alpha tuyến tính) theo `round`.
pub(crate) fn blend(src: [f64; 4], dst: [u8; 4], round: Round) -> [u8; 4] {
    let _ = (src, dst, round);
    todo!("b1: blend")
}

/// Resolve: trung bình Linear các mẫu, mã hoá 8 bit gần nhất.
pub(crate) fn resolve(samples: &[[u8; 4]]) -> [u8; 4] {
    let _ = samples;
    todo!("b1: resolve")
}

/// Kết quả so ảnh GPU với tham chiếu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Comparison {
    /// Pixel đã so.
    pub(crate) compared: usize,
    /// Pixel có mẫu không chắc (không so, đếm).
    pub(crate) excluded: usize,
    /// Pixel lệch > 3/255 nhưng nằm trong khoảng trộn ± 1 (chỉ khi có mẫu nhận > 2 lần trộn).
    pub(crate) interval_only: usize,
    /// Pixel ngoài dung sai: `(x, y, GPU, tham chiếu)`.
    pub(crate) failures: Vec<(u32, u32, [u8; 4], [u8; 4])>,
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
        let _ = (raster, source);
        todo!("b1: Frame::draw")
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
        let _ = gpu;
        todo!("b1: Frame::compare")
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

    fn max_diff(a: [u8; 4], b: [u8; 4]) -> u8 {
        a.iter()
            .zip(b)
            .map(|(x, y)| x.abs_diff(y))
            .max()
            .unwrap_or(0)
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
        assert_eq!(verdict.compared, 1);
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
                let mut tiny = |rng: &mut Rng| {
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

    /// Đích vừa lưới (mọi đỉnh có toạ độ không âm nhờ phần dời của bộ sinh).
    fn mesh_target(mesh: &Mesh) -> Target {
        let (mut w, mut h) = (1.0_f32, 1.0_f32);
        for p in &mesh.positions {
            assert!(p[0] >= 0.0 && p[1] >= 0.0, "{p:?}");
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

    /// Lưới tô của lyon không chồng (I-P8): bội mẫu ≤ 1 ở 4 mẫu chuẩn và ở tâm, trên 2.000 lưới ngẫu nhiên (6 loại hình,
    /// toạ độ thực hoặc lưới 0,5 dp, NonZero/EvenOdd, 4 scale). In số cạnh theo loại (3.14: lyon có sinh cạnh cùng phía
    /// không).
    #[test]
    fn fill_meshes_never_overlap() {
        let mut rng = Rng(0x5eed_b100_f111);
        let (mut meshes, mut skipped, mut covered) = (0, 0, 0_usize);
        let mut kinds = BTreeMap::<&str, usize>::new();
        let mut bad = Vec::new();
        for case in 0..2000 {
            let lattice = rng.chance(0.5);
            let segs = shifted(&random_shape(&mut rng, case % 6, lattice, true), 2.0);
            let rule = if rng.chance(0.5) {
                FillRule::NonZero
            } else {
                FillRule::EvenOdd
            };
            let scale = SCALE_CHOICES[rng.below(4)];
            let Some(mesh) =
                build(&segs).and_then(|p| p.fill_mesh(rule, scale, MESH_TOLERANCE).ok())
            else {
                skipped += 1;
                continue;
            };
            meshes += 1;
            let raster = Raster::from_mesh(&mesh, mesh_target(&mesh));
            for e in raster.edges() {
                *kinds.entry(edge_kind_name(e.kind)).or_default() += 1;
            }
            for mode in Mode::ALL {
                let m = raster.multiplicity(mode);
                covered += m.iter().filter(|&&c| c > 0).count();
                if let Some(i) = m.iter().position(|&c| c > 1) {
                    bad.push(format!(
                        "ca {case} {rule:?} scale {scale} {mode:?} mẫu {i} bội {}: {segs:?}",
                        m[i]
                    ));
                }
            }
        }
        eprintln!(
            "fill overlap: {meshes} lưới, {skipped} bỏ (finish/fill_mesh lỗi), {covered} mẫu phủ, cạnh {kinds:?}, {} ca chồng",
            bad.len()
        );
        assert!(bad.is_empty(), "{}", bad[..bad.len().min(5)].join("\n"));
        assert!(meshes >= 1900, "{meshes} lưới");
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

    fn distance_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
        let (ax, ay) = (b[0] - a[0], b[1] - a[1]);
        let len2 = ax * ax + ay * ay;
        let t = if len2 > 0.0 {
            (((p[0] - a[0]) * ax + (p[1] - a[1]) * ay) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (p[0] - a[0] - t * ax).hypot(p[1] - a[1] - t * ay)
    }

    fn distance_to(subs: &[Sub], p: [f64; 2], close_all: bool) -> f64 {
        subs.iter()
            .flat_map(|sub| sub.segments(close_all))
            .map(|(a, b)| distance_to_segment(p, a, b))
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

    /// Oracle 2 của 6.4: tô = số vòng quấn của path làm phẳng ở `τ_o` theo luật tô; nét `Round/Round` = khoảng cách tới
    /// đường tâm ≤ w/2; kiểu khác (chỉ polyline) so mẫu cách mọi đầu mút gốc > `w × miter_limit`. Mẫu cách biên của oracle
    /// hơn khoảng an toàn (tô `tol + τ_o + r + ρ`, nét `2·tol + τ_o + r + ρ`) phải khớp lưới 100 %; mẫu trong khoảng chỉ
    /// đếm. 400 mẫu ngẫu nhiên mỗi ca (80 % X4, 20 % tâm). In thêm phần trăm mẫu bội > 1 của lưới nét (Oracle 4) và số
    /// cạnh theo loại của lưới nét.
    #[test]
    fn winding_oracle_agrees_with_lyon_away_from_edges() {
        let mut rng = Rng(0x5eed_b100_0a1e);
        let (mut compared, mut near, mut meshes, mut rejected) = (0_usize, 0_usize, 0, 0);
        let (mut stroke_covered, mut stroke_overlap) = (0_usize, 0_usize);
        let mut kinds = BTreeMap::<&str, usize>::new();
        let mut bad = Vec::new();
        for case in 0..1000 {
            let OracleCase {
                segs,
                style,
                rule,
                scale,
            } = random_oracle_case(&mut rng, case);
            let mesh = build(&segs).and_then(|p| match &style {
                Some(s) => p.stroke_mesh(s, scale, MESH_TOLERANCE).ok(),
                None => p.fill_mesh(rule, scale, MESH_TOLERANCE).ok(),
            });
            let Some(mesh) = mesh else {
                rejected += 1;
                continue;
            };
            meshes += 1;
            let target = mesh_target(&mesh);
            let raster = Raster::from_mesh(&mesh, target);
            let max_coord = mesh
                .positions
                .iter()
                .flatten()
                .fold(0.0_f32, |m, v| m.max(v.abs()));
            let rho = f64::from(max_coord) * 2.0_f64.powi(-23);
            let tol = f64::from(MESH_TOLERANCE);
            let margin = if style.is_some() { 2.0 * tol } else { tol }
                + ORACLE_TOLERANCE
                + raster.max_reach_px()
                + rho;
            let subs = flatten(&segs, scale, ORACLE_TOLERANCE);
            let mult = [
                raster.multiplicity(Mode::Msaa4),
                raster.multiplicity(Mode::Aliased),
            ];
            if style.is_some() {
                for e in raster.edges() {
                    *kinds.entry(edge_kind_name(e.kind)).or_default() += 1;
                }
                stroke_covered += mult[0].iter().filter(|&&c| c > 0).count();
                stroke_overlap += mult[0].iter().filter(|&&c| c > 1).count();
            }
            let round = style.is_some_and(|s| s.join == LineJoin::Round && s.cap == LineCap::Round);
            let width = style.map_or(0.0, |s| f64::from(s.width * scale));
            let reach = width * style.map_or(0.0, |s| f64::from(s.miter_limit));
            let corners = original_points(&segs, scale);
            let dots: Vec<[f64; 2]> = subs
                .iter()
                .filter(|s| s.points.len() > 1 && s.points.iter().all(|p| *p == s.points[0]))
                .map(|s| s.points[0])
                .collect();
            let within = |p: [f64; 2], points: &[[f64; 2]], r: f64| {
                points.iter().any(|c| norm([p[0] - c[0], p[1] - c[1]]) <= r)
            };
            for _ in 0..400 {
                let (mi, mode) = if rng.chance(0.8) {
                    (0, Mode::Msaa4)
                } else {
                    (1, Mode::Aliased)
                };
                let x = rng.below(target.width as usize) as u32;
                let y = rng.below(target.height as usize) as u32;
                let s = rng.below(mode.count());
                let sp = sample_point(mode, x, y, s);
                let p = [sp[0] as f64 / NODES as f64, sp[1] as f64 / NODES as f64];
                let (expected, distance) = if style.is_some() {
                    if (!round && within(p, &corners, reach)) || within(p, &dots, width) {
                        near += 1;
                        continue;
                    }
                    let d = distance_to(&subs, p, false);
                    (d <= width / 2.0, (d - width / 2.0).abs())
                } else {
                    let w = winding(&subs, p);
                    let inside = match rule {
                        FillRule::NonZero => w != 0,
                        FillRule::EvenOdd => w % 2 != 0,
                    };
                    (inside, distance_to(&subs, p, true))
                };
                if distance <= margin {
                    near += 1;
                    continue;
                }
                compared += 1;
                let c =
                    mult[mi][(y as usize * target.width as usize + x as usize) * mode.count() + s];
                if (c > 0) != expected {
                    bad.push(format!(
                        "ca {case} scale {scale} {mode:?} ({x}, {y}) mẫu {s}: oracle {expected}, bội {c}, \
                         cách biên {distance:.4} (khoảng {margin:.4}); {style:?} {rule:?} {segs:?}"
                    ));
                }
            }
        }
        eprintln!(
            "winding oracle: {meshes} lưới ({rejected} bỏ), {compared} mẫu so, {near} mẫu trong khoảng an toàn hoặc gần \
             chỗ nối, {} lệch",
            bad.len()
        );
        eprintln!(
            "stroke overlap (X4): {stroke_overlap}/{stroke_covered} mẫu phủ có bội > 1 = {:.3} %; cạnh lưới nét {kinds:?}",
            100.0 * stroke_overlap as f64 / stroke_covered.max(1) as f64
        );
        assert!(bad.is_empty(), "{}", bad[..bad.len().min(5)].join("\n"));
        assert!(compared > 200_000, "{compared} mẫu so");
    }
}
