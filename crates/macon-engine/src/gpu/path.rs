//! Bộ vẽ path, phần CPU (WP-PATH b2): khoá cache, cache lưới qua khung có ghim tập đang dùng, tolerance
//! hiệu lực, cull, ngân sách công tessellation của khung (hoãn path), và ghi đỉnh NDC/chỉ số đã cộng gốc.
//! Chưa nối vào `draw.rs` (b3).

#![cfg_attr(not(test), allow(dead_code))]

use std::collections::HashMap;

use crate::error::Error;
use crate::geometry::Point;
use crate::graphics::path::{Mesh, MeshStyle, Path};
use crate::memory::MemoryPressure;

/// Tolerance làm phẳng (pixel vật lý), cùng hằng với golden CPU.
pub(crate) const TOLERANCE_PX: f32 = 0.05;
/// Trần byte của cache lưới khi không có tập đang dùng lớn hơn (3.4).
pub(crate) const PATH_CACHE_BYTES: u64 = 8 << 20;
/// Byte tính cho mỗi mục cache ngoài payload (khoá, giá trị, nút bảng băm, thứ tự LRU).
pub(crate) const PATH_ENTRY_BYTES: u64 = 128;
/// Ngân sách công tessellation của một khung (mục 7, chốt ở b0).
pub(crate) const FRAME_TESSELLATION_UNITS: u64 = 4_000_000;
/// Path đã bị hoãn chừng ấy khung liền thì được chạy bất kể ngân sách (chống bỏ đói, 3.5).
pub(crate) const DEFER_MAX: u32 = 4;
/// Byte một đỉnh trong buffer đỉnh: `pos: f32x2` NDC + `record: u32`.
pub(crate) const VERTEX_BYTES: u64 = 12;
/// Byte một chỉ số (`u32`).
pub(crate) const INDEX_BYTES: u64 = 4;
/// Byte một bản ghi path trong buffer paint của lớp.
pub(crate) const RECORD_BYTES: u64 = 32;

/// Tolerance hiệu lực cho path có cạnh hộp bao `extent_px` pixel: `max(TOLERANCE_PX, extent × 2^−20 × 1,01)`,
/// kẹp `MAX_TOLERANCE` (3.3).
pub(crate) fn effective_tolerance(extent_px: f64) -> f32 {
    let _ = extent_px;
    todo!()
}

/// Byte khung của một path có `vertices` đỉnh và `indices` chỉ số: `12·V + 4·I + 32` (3.5), bão hoà.
pub(crate) fn frame_bytes(vertices: u64, indices: u64) -> u64 {
    let _ = (vertices, indices);
    todo!()
}

/// Khoá cache (3.4): `PathId`, bit của kiểu, bit của `scale`, bit của tolerance xin (tolerance hiệu lực là hàm
/// của path và scale nên không cần riêng).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PathKey {
    id: u64,
    style: [u32; 5],
    scale: u32,
    tolerance: u32,
}

impl PathKey {
    pub(crate) fn new(path: &Path, style: &MeshStyle, scale: f32) -> Self {
        let _ = (path, style, scale);
        todo!()
    }
}

/// Một path cần vẽ: path (dp), kiểu, scale, `offset` (dp, áp sau tessellation), scissor `[x0, y0, x1, y1]`
/// (pixel vật lý của đích).
#[derive(Debug, Clone, Copy)]
pub(crate) struct PathRequest<'a> {
    pub(crate) path: &'a Path,
    pub(crate) style: MeshStyle,
    pub(crate) scale: f32,
    pub(crate) offset: Point,
    pub(crate) scissor: [f32; 4],
}

impl<'a> PathRequest<'a> {
    /// Không dịch, scissor rất lớn.
    pub(crate) fn new(path: &'a Path, style: MeshStyle, scale: f32) -> Self {
        Self {
            path,
            style,
            scale,
            offset: Point::new(0.0, 0.0),
            scissor: [-1.0e9, -1.0e9, 1.0e9, 1.0e9],
        }
    }
}

/// Lưới trong cache: pixel vật lý, `offset = 0`, kèm hộp bao.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CachedMesh {
    mesh: Mesh,
    bounds: [f32; 4],
}

impl CachedMesh {
    pub(crate) fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    /// Hộp bao `[min_x, min_y, max_x, max_y]` của lưới (pixel vật lý, `offset = 0`).
    pub(crate) fn bounds(&self) -> [f32; 4] {
        self.bounds
    }
}

/// Kết quả vẽ một path ở khung này.
#[derive(Debug)]
pub(crate) enum Drawn<'a> {
    /// Ngoài scissor: không tessellate, không đếm.
    Culled,
    /// Có lưới, đã nhận chỗ.
    Mesh(&'a CachedMesh),
    /// Kết quả `Err` (mới hay từ cache).
    Failed(Error),
    /// Hết ngân sách công của khung.
    Deferred,
    /// Không nhận được chỗ trong khung.
    Refused,
}

/// Bộ đếm nội bộ của khung đang vẽ (3.15).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PathCounters {
    pub(crate) hits: u64,
    pub(crate) misses: u64,
    pub(crate) culled: u64,
    pub(crate) deferred: u64,
    /// Công tessellation đã tiêu (`tessellate_units`).
    pub(crate) units: u64,
    pub(crate) vertices: u64,
    pub(crate) indices: u64,
}

/// Cache lưới path qua khung (3.4, 3.5).
#[derive(Debug)]
pub(crate) struct PathCache {
    entries: HashMap<PathKey, ()>,
    cap: u64,
}

impl PathCache {
    pub(crate) fn new() -> Self {
        Self::with_cap(PATH_CACHE_BYTES)
    }

    /// Trần byte `cap` (test đặt nhỏ).
    pub(crate) fn with_cap(cap: u64) -> Self {
        Self {
            entries: HashMap::new(),
            cap,
        }
    }

    /// Đầu khung; `budget` = ngân sách công (`None`: không có, như offscreen).
    pub(crate) fn begin_frame(&mut self, budget: Option<u64>) {
        let _ = budget;
        todo!()
    }

    /// Vẽ một path: cull, tra cache, tessellate trong ngân sách, xin chỗ bằng `admit(byte khung)`.
    pub(crate) fn draw(
        &mut self,
        request: &PathRequest<'_>,
        admit: &mut dyn FnMut(u64) -> bool,
    ) -> Drawn<'_> {
        let _ = (request, admit);
        todo!()
    }

    /// Cuối khung: đổi lưới bị từ chối cả khung thành mục cỡ, thu hồi LRU ngoài tập đang dùng.
    pub(crate) fn end_frame(&mut self) {
        todo!()
    }

    /// Mức áp lực bộ nhớ; hành động chỉ khi chuyển mức.
    pub(crate) fn set_pressure(&mut self, pressure: MemoryPressure) {
        let _ = pressure;
        todo!()
    }

    /// Byte đang hạch toán (`path_cache_bytes`).
    pub(crate) fn bytes(&self) -> u64 {
        todo!()
    }

    /// Số mục.
    pub(crate) fn entries(&self) -> usize {
        todo!()
    }

    /// Bộ đếm của khung gần nhất.
    pub(crate) fn counters(&self) -> PathCounters {
        todo!()
    }
}

// Bảng địa chỉ giả theo `PathId` (chỉ test, móc PA-33 của 3.4).
#[cfg(test)]
thread_local! {
    static FAKE_ADDRESSES: std::cell::RefCell<HashMap<u64, usize>> = std::cell::RefCell::new(HashMap::new());
}

/// Đăng ký địa chỉ giả `address` cho `PathId` của `path` (chỉ test).
#[cfg(test)]
pub(crate) fn register_cache_address(path: &Path, address: usize) {
    let _ = (path, address);
    todo!()
}

/// Địa chỉ giả đã đăng ký cho `PathId` của `path`, không có thì địa chỉ khối dữ liệu (chỉ test). Mã sản phẩm
/// không gọi; chỉ bản vá đột biến PA-33 gọi.
#[cfg(test)]
pub(crate) fn cache_address(path: &Path) -> usize {
    let _ = path;
    todo!()
}

/// Cận dưới của `PATH_ENTRY_BYTES`: khoá + mục + hai từ của bảng băm (chỉ test).
#[cfg(test)]
fn entry_overhead_floor() -> usize {
    todo!()
}

#[cfg(test)]
impl PathCache {
    /// Tổng byte tính lại từ từng mục.
    fn recount(&self) -> u64 {
        todo!()
    }

    /// `B_dùng`: byte hạch toán của các mục dùng ở khung gần nhất.
    fn used_bytes(&self) -> u64 {
        todo!()
    }
}

/// Ghi lưới `mesh` (pixel, `offset = 0`) vào buffer đỉnh/chỉ số của lớp: cộng `offset_px`, đổi sang NDC của đích
/// `target` (tính `f64`, ghi `f32`), gắn `record`, cộng `base` vào chỉ số.
pub(crate) fn write_mesh(
    mesh: &Mesh,
    offset_px: [f64; 2],
    target: (u32, u32),
    record: u32,
    base: u32,
    vertices: &mut Vec<u8>,
    indices: &mut Vec<u8>,
) {
    let _ = (mesh, offset_px, target, record, base, vertices, indices);
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::path::{
        FillRule, LineCap, LineJoin, MAX_TOLERANCE, PathBuilder, StrokeStyle, U_PATH, WorkSplit,
    };

    fn pt(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    fn square(x: f32, y: f32, side: f32) -> Path {
        let mut b = PathBuilder::new();
        b.move_to(pt(x, y))
            .line_to(pt(x + side, y))
            .line_to(pt(x + side, y + side))
            .line_to(pt(x, y + side))
            .close();
        b.finish().expect("path")
    }

    /// Đa giác đều `n` cạnh tâm `(cx, cy)`.
    fn polygon(n: usize, cx: f32, cy: f32, r: f32) -> Path {
        let mut b = PathBuilder::new();
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let p = pt(cx + r * a.cos(), cy + r * a.sin());
            if i == 0 {
                b.move_to(p);
            } else {
                b.line_to(p);
            }
        }
        b.close();
        b.finish().expect("path")
    }

    /// Path hợp lệ ở dp nhưng tràn `MAX_PIXEL_COORD` ở scale 20: `InvalidPath` khi tessellate.
    fn overflowing(i: usize) -> Path {
        let x = 9.0e5 - i as f32;
        let mut b = PathBuilder::new();
        b.move_to(pt(x, x))
            .line_to(pt(x - 1.0, x))
            .line_to(pt(x, x - 1.0))
            .close();
        b.finish().expect("path")
    }

    const FILL: MeshStyle = MeshStyle::Fill(FillRule::NonZero);

    fn fill(path: &Path) -> PathRequest<'_> {
        PathRequest::new(path, FILL, 1.0)
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Culled,
        Mesh,
        Failed,
        Deferred,
        Refused,
    }

    fn kind(drawn: &Drawn<'_>) -> Kind {
        match drawn {
            Drawn::Culled => Kind::Culled,
            Drawn::Mesh(_) => Kind::Mesh,
            Drawn::Failed(_) => Kind::Failed,
            Drawn::Deferred => Kind::Deferred,
            Drawn::Refused => Kind::Refused,
        }
    }

    fn draw(cache: &mut PathCache, request: &PathRequest<'_>) -> Kind {
        kind(&cache.draw(request, &mut |_| true))
    }

    /// Một khung: vẽ mọi request (nhận chỗ hết), trả kết quả từng path.
    fn frame(
        cache: &mut PathCache,
        budget: Option<u64>,
        requests: &[PathRequest<'_>],
    ) -> Vec<Kind> {
        cache.begin_frame(budget);
        let out = requests.iter().map(|r| draw(cache, r)).collect();
        cache.end_frame();
        out
    }

    /// Công của path chạy riêng (không ngân sách).
    fn units_of(request: &PathRequest<'_>) -> WorkSplit {
        let tolerance = effective_tolerance(request.path.pixel_extent(request.scale));
        request
            .path
            .work_split(&request.style, request.scale, tolerance)
            .expect("split")
    }

    fn total(split: WorkSplit) -> u64 {
        split.check + split.lyon
    }

    // ------------------------------------------------------------ khoá và cache (3.4)

    #[test]
    fn cache_hits_on_the_same_arc_and_misses_on_a_new_one() {
        let mut cache = PathCache::new();
        let p = square(0.0, 0.0, 10.0);
        let clone = p.clone();
        let rebuilt = square(0.0, 0.0, 10.0);
        cache.begin_frame(None);
        assert_eq!(draw(&mut cache, &fill(&p)), Kind::Mesh);
        assert_eq!((cache.counters().misses, cache.counters().hits), (1, 0));
        assert_eq!(draw(&mut cache, &fill(&clone)), Kind::Mesh);
        assert_eq!((cache.counters().misses, cache.counters().hits), (1, 1));
        // Cùng nội dung, `Path` khác: khoá khác (không gộp theo nội dung).
        assert_eq!(draw(&mut cache, &fill(&rebuilt)), Kind::Mesh);
        assert_eq!((cache.counters().misses, cache.counters().hits), (2, 1));
        cache.end_frame();
        assert_eq!(cache.entries(), 2);
        // I-P5: khung 2 không tessellate lại.
        assert_eq!(
            frame(&mut cache, None, &[fill(&p), fill(&rebuilt)]),
            [Kind::Mesh; 2]
        );
        assert_eq!(cache.counters().misses, 0);
        assert_eq!(cache.counters().hits, 2);
        assert_eq!(cache.counters().units, 0);
    }

    #[test]
    fn cache_key_separates_scale_and_style() {
        let mut cache = PathCache::new();
        let p = square(1.0, 2.0, 10.0);
        let stroke = StrokeStyle::new(2.0).expect("style");
        let requests = [
            fill(&p),
            PathRequest::new(&p, FILL, 2.0),
            PathRequest::new(&p, MeshStyle::Fill(FillRule::EvenOdd), 1.0),
            PathRequest::new(&p, MeshStyle::Stroke(stroke), 1.0),
            PathRequest::new(
                &p,
                MeshStyle::Stroke(StrokeStyle::new(3.0).expect("style")),
                1.0,
            ),
            PathRequest::new(
                &p,
                MeshStyle::Stroke(stroke.with_join(LineJoin::Round)),
                1.0,
            ),
            PathRequest::new(&p, MeshStyle::Stroke(stroke.with_cap(LineCap::Square)), 1.0),
            PathRequest::new(
                &p,
                MeshStyle::Stroke(stroke.with_miter_limit(9.0).expect("style")),
                1.0,
            ),
        ];
        assert_eq!(frame(&mut cache, None, &requests), [Kind::Mesh; 8]);
        assert_eq!(cache.counters().misses, 8);
        assert_eq!(cache.entries(), 8);
        cache.begin_frame(None);
        let bounds = |cache: &mut PathCache, r: &PathRequest<'_>| match cache.draw(r, &mut |_| true)
        {
            Drawn::Mesh(m) => m.bounds(),
            other => panic!("{other:?}"),
        };
        assert_eq!(bounds(&mut cache, &requests[0]), [1.0, 2.0, 11.0, 12.0]);
        assert_eq!(bounds(&mut cache, &requests[1]), [2.0, 4.0, 22.0, 24.0]);
        for r in &requests[2..] {
            assert_eq!(draw(&mut cache, r), Kind::Mesh);
        }
        cache.end_frame();
        assert_eq!((cache.counters().misses, cache.counters().hits), (0, 8));
    }

    #[test]
    fn a_new_path_never_hits_a_dead_paths_entry() {
        let mut cache = PathCache::new();
        let fake = 0x00de_ad00_0000_usize;
        // 1. P1 với địa chỉ giả `X`: trượt, có mục; rồi thả P1.
        let p1 = square(0.0, 0.0, 10.0);
        register_cache_address(&p1, fake);
        assert_eq!(frame(&mut cache, None, &[fill(&p1)]), [Kind::Mesh]);
        assert_eq!(cache.entries(), 1);
        let (id1, address1) = (p1.id(), cache_address(&p1));
        drop(p1);
        // 2. P2 hình khác, cùng địa chỉ giả: tiền đề phải đúng, nếu không test đỏ.
        let p2 = square(100.0, 100.0, 30.0);
        register_cache_address(&p2, fake);
        assert_ne!(id1, p2.id(), "tiền đề: hai PathId khác nhau");
        assert_eq!(address1, cache_address(&p2), "tiền đề: cùng địa chỉ");
        // 3. Tra P2: trượt đúng một lần, không trúng, lưới là của P2.
        cache.begin_frame(None);
        match cache.draw(&fill(&p2), &mut |_| true) {
            Drawn::Mesh(m) => assert_eq!(m.bounds(), [100.0, 100.0, 130.0, 130.0]),
            other => panic!("{other:?}"),
        }
        cache.end_frame();
        assert_eq!(cache.counters().misses, 1);
        assert_eq!(cache.counters().hits, 0);
    }

    #[test]
    fn cache_never_keeps_path_data_alive() {
        let mut cache = PathCache::new();
        let mesh = square(0.0, 0.0, 10.0);
        let failed = overflowing(0);
        let deferred = polygon(64, 50.0, 50.0, 40.0);
        let requests = [
            fill(&mesh),
            PathRequest::new(&failed, FILL, 20.0),
            fill(&deferred),
        ];
        assert_eq!(
            frame(&mut cache, Some(0), &requests),
            [Kind::Mesh, Kind::Failed, Kind::Deferred]
        );
        assert_eq!(cache.entries(), 2);
        // Chỉ bản của test còn giữ dữ liệu: thả nó là giải phóng (I-P10).
        for path in [&mesh, &failed, &deferred] {
            assert_eq!(path.strong_count(), 1);
        }
        let clone = mesh.clone();
        assert_eq!(mesh.strong_count(), 2);
        drop(clone);
        assert_eq!(mesh.strong_count(), 1);
    }

    #[test]
    fn cache_charges_capacity_and_entry_overhead() {
        assert!(
            PATH_ENTRY_BYTES as usize >= entry_overhead_floor(),
            "{} < {}",
            PATH_ENTRY_BYTES,
            entry_overhead_floor()
        );
        let mut cache = PathCache::new();
        let p = polygon(50, 30.0, 30.0, 20.0);
        cache.begin_frame(None);
        let expected = match cache.draw(&fill(&p), &mut |_| true) {
            Drawn::Mesh(m) => {
                8 * m.mesh().positions.capacity() as u64
                    + 4 * m.mesh().indices.capacity() as u64
                    + PATH_ENTRY_BYTES
            }
            other => panic!("{other:?}"),
        };
        cache.end_frame();
        assert_eq!(cache.bytes(), expected);
        assert_eq!(cache.bytes(), cache.recount());
        // Mục lỗi: đúng `PATH_ENTRY_BYTES`.
        let bad = overflowing(0);
        frame(
            &mut cache,
            None,
            &[fill(&p), PathRequest::new(&bad, FILL, 20.0)],
        );
        assert_eq!(cache.bytes(), expected + PATH_ENTRY_BYTES);
    }

    #[test]
    fn huge_path_gets_a_coarser_tolerance_not_an_error() {
        assert_eq!(effective_tolerance(0.0), TOLERANCE_PX);
        assert_eq!(effective_tolerance(1000.0), TOLERANCE_PX);
        let big = 9.0e5_f64;
        let t = f64::from(effective_tolerance(big));
        assert!((t - big / 1_048_576.0 * 1.01).abs() < 1e-6, "{t}");
        assert_eq!(effective_tolerance(2.0e7), MAX_TOLERANCE);
        // Path 9e5 dp ở scale 1: tolerance 0,05 bị từ chối, tolerance hiệu lực thì không.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .cubic_to(pt(3.0e5, 9.0e5), pt(6.0e5, -9.0e5), pt(9.0e5, 0.0))
            .close();
        let path = b.finish().expect("path");
        assert!(matches!(
            path.fill_mesh(FillRule::NonZero, 1.0, TOLERANCE_PX),
            Err(Error::InvalidPath(_))
        ));
        let mut cache = PathCache::new();
        assert_eq!(frame(&mut cache, None, &[fill(&path)]), [Kind::Mesh]);
        // Ngoài miền (cạnh 2e7 px ở scale 10): vẫn `InvalidPath`, có đếm như lỗi.
        let mut b = PathBuilder::new();
        b.move_to(pt(-1.0e6, -1.0e6))
            .line_to(pt(1.0e6, -1.0e6))
            .line_to(pt(0.0, 1.0e6))
            .close();
        let huge = b.finish().expect("path");
        cache.begin_frame(None);
        let result = cache.draw(&PathRequest::new(&huge, FILL, 10.0), &mut |_| true);
        assert!(
            matches!(result, Drawn::Failed(Error::InvalidPath(_))),
            "{result:?}"
        );
        cache.end_frame();
    }

    #[test]
    fn culled_path_is_never_tessellated() {
        let mut cache = PathCache::new();
        fn placed<'a>(r: PathRequest<'a>, offset: Point) -> PathRequest<'a> {
            PathRequest {
                scissor: [0.0, 0.0, 100.0, 100.0],
                offset,
                ..r
            }
        }
        let with = placed;
        let far = square(200.0, 200.0, 10.0);
        let zero = pt(0.0, 0.0);
        assert_eq!(
            frame(&mut cache, None, &[with(fill(&far), zero)]),
            [Kind::Culled]
        );
        let c = cache.counters();
        assert_eq!((c.culled, c.misses, c.hits, c.units), (1, 0, 0, 0));
        assert_eq!(cache.entries(), 0);
        // `offset` đưa path vào scissor: không cull.
        assert_eq!(
            frame(&mut cache, None, &[with(fill(&far), pt(-150.0, -150.0))]),
            [Kind::Mesh]
        );
        // Đường đứng ở x = 110: tô bị cull; nét rộng 30 (nửa rộng × √2 > 10) chạm scissor nên không bị cull.
        let mut b = PathBuilder::new();
        b.move_to(pt(110.0, 50.0)).line_to(pt(110.0, 60.0));
        let line = b.finish().expect("path");
        let stroke = MeshStyle::Stroke(StrokeStyle::new(30.0).expect("style"));
        assert_eq!(
            frame(
                &mut cache,
                None,
                &[
                    with(fill(&line), zero),
                    with(PathRequest::new(&line, stroke, 1.0), zero),
                ]
            ),
            [Kind::Culled, Kind::Mesh]
        );
        // Nét mảnh ở x = 130: bị cull.
        let thin = MeshStyle::Stroke(StrokeStyle::new(2.0).expect("style"));
        let mut b = PathBuilder::new();
        b.move_to(pt(130.0, 50.0)).line_to(pt(130.0, 60.0));
        let line = b.finish().expect("path");
        assert_eq!(
            frame(
                &mut cache,
                None,
                &[with(PathRequest::new(&line, thin, 1.0), zero)]
            ),
            [Kind::Culled]
        );
    }

    #[test]
    fn vertices_carry_the_offset_and_rebased_indices() {
        let mut cache = PathCache::new();
        let p = square(0.0, 0.0, 10.0);
        cache.begin_frame(None);
        let mesh = match cache.draw(&PathRequest::new(&p, FILL, 2.0), &mut |_| true) {
            Drawn::Mesh(m) => m.mesh().clone(),
            other => panic!("{other:?}"),
        };
        cache.end_frame();
        let (mut vertices, mut indices) = (vec![0xAA; 12], vec![0xBB; 8]);
        let offset = [5.5, -3.25];
        write_mesh(&mesh, offset, (100, 50), 7, 4, &mut vertices, &mut indices);
        assert_eq!(&vertices[..12], &[0xAA; 12]);
        assert_eq!(vertices.len(), 12 + 12 * mesh.positions.len());
        assert_eq!(indices.len(), 8 + 4 * mesh.indices.len());
        for (k, p) in mesh.positions.iter().enumerate() {
            let at = 12 + 12 * k;
            let word = |i: usize| {
                u32::from_le_bytes(vertices[at + 4 * i..at + 4 * i + 4].try_into().expect("4"))
            };
            let (x, y) = (f64::from(p[0]) + offset[0], f64::from(p[1]) + offset[1]);
            let ndc = [
                (x / 100.0 * 2.0 - 1.0) as f32,
                (1.0 - y / 50.0 * 2.0) as f32,
            ];
            assert_eq!(f32::from_bits(word(0)), ndc[0], "đỉnh {k}");
            assert_eq!(f32::from_bits(word(1)), ndc[1], "đỉnh {k}");
            assert_eq!(word(2), 7);
        }
        for (k, i) in mesh.indices.iter().enumerate() {
            let at = 8 + 4 * k;
            let got = u32::from_le_bytes(indices[at..at + 4].try_into().expect("4"));
            assert_eq!(got, i + 4);
        }
        // Path thứ hai nối tiếp: gốc mới.
        let before = (vertices.len(), indices.len());
        write_mesh(
            &mesh,
            [0.0, 0.0],
            (100, 50),
            8,
            4 + mesh.positions.len() as u32,
            &mut vertices,
            &mut indices,
        );
        let first = u32::from_le_bytes(indices[before.1..before.1 + 4].try_into().expect("4"));
        assert_eq!(first, mesh.indices[0] + 4 + mesh.positions.len() as u32);
        assert_eq!(vertices.len(), before.0 + 12 * mesh.positions.len());
        assert_eq!(frame_bytes(3, 6), 12 * 3 + 4 * 6 + 32);
        assert_eq!(frame_bytes(u64::MAX, 1), u64::MAX);
    }

    // ------------------------------------------------------------ mục lỗi, mục cỡ (3.4)

    #[test]
    fn failed_tessellation_is_cached_and_not_rerun() {
        let mut cache = PathCache::new();
        let bad = overflowing(0);
        // Lỗi `Budget` của trần công (vòng 99.998 đoạn) cũng vào cache.
        let costly = polygon(99_998, 1000.0, 1000.0, 1000.0);
        let requests = [PathRequest::new(&bad, FILL, 20.0), fill(&costly)];
        cache.begin_frame(None);
        for r in &requests {
            assert!(matches!(cache.draw(r, &mut |_| true), Drawn::Failed(_)));
        }
        cache.end_frame();
        assert_eq!(cache.counters().misses, 2);
        assert!(cache.counters().units > 0);
        cache.begin_frame(None);
        assert!(matches!(
            cache.draw(&requests[0], &mut |_| true),
            Drawn::Failed(Error::InvalidPath(_))
        ));
        assert!(matches!(
            cache.draw(&requests[1], &mut |_| true),
            Drawn::Failed(Error::Budget(_))
        ));
        cache.end_frame();
        let c = cache.counters();
        assert_eq!((c.misses, c.hits, c.units), (0, 2, 0));
    }

    #[test]
    fn pinned_error_and_size_entries_are_charged() {
        let cap = 10 * PATH_ENTRY_BYTES;
        let mut cache = PathCache::with_cap(cap);
        let bad: Vec<Path> = (0..100).map(overflowing).collect();
        let bad_requests: Vec<_> = bad
            .iter()
            .map(|p| PathRequest::new(p, FILL, 20.0))
            .collect();
        for _ in 0..2 {
            assert!(
                frame(&mut cache, None, &bad_requests)
                    .iter()
                    .all(|k| *k == Kind::Failed)
            );
            assert_eq!(cache.bytes(), 100 * PATH_ENTRY_BYTES);
            assert_eq!(cache.entries(), 100);
        }
        // Ngân sách instance 0: mọi lưới bị từ chối chỗ, thành mục cỡ (byte nhận chỗ = 0).
        let good: Vec<Path> = (0..100).map(|i| square(i as f32, 0.0, 5.0)).collect();
        for round in 0..2 {
            cache.begin_frame(None);
            for p in &good {
                assert_eq!(kind(&cache.draw(&fill(p), &mut |_| false)), Kind::Refused);
            }
            cache.end_frame();
            assert_eq!(cache.bytes(), 100 * PATH_ENTRY_BYTES, "vòng {round}");
            assert_eq!(cache.entries(), 100, "vòng {round}");
            if round == 1 {
                // Mục cỡ không vừa chỗ: bỏ luôn, không tessellate lại.
                assert_eq!(cache.counters().misses, 0);
                assert_eq!(cache.counters().units, 0);
            }
        }
        frame(&mut cache, None, &[]);
        assert!(cache.bytes() <= cap, "{}", cache.bytes());
    }

    #[test]
    fn a_cached_mesh_refused_for_a_frame_keeps_only_its_size() {
        let mut cache = PathCache::new();
        let p = polygon(40, 30.0, 30.0, 20.0);
        assert_eq!(frame(&mut cache, None, &[fill(&p)]), [Kind::Mesh]);
        assert!(cache.bytes() > PATH_ENTRY_BYTES);
        let mut asked = Vec::new();
        // Một lần dùng được nhận, một lần bị từ chối: vẫn giữ lưới.
        cache.begin_frame(None);
        assert_eq!(
            kind(&cache.draw(&fill(&p), &mut |b| {
                asked.push(b);
                true
            })),
            Kind::Mesh
        );
        assert_eq!(kind(&cache.draw(&fill(&p), &mut |_| false)), Kind::Refused);
        cache.end_frame();
        assert!(cache.bytes() > PATH_ENTRY_BYTES);
        // Mọi lần dùng bị từ chối: cuối khung chỉ còn cỡ.
        cache.begin_frame(None);
        assert_eq!(kind(&cache.draw(&fill(&p), &mut |_| false)), Kind::Refused);
        cache.end_frame();
        assert_eq!(cache.bytes(), PATH_ENTRY_BYTES);
        // Khung sau xin chỗ bằng đúng cỡ đó trước khi tessellate.
        let mut asked_again = Vec::new();
        cache.begin_frame(None);
        assert_eq!(
            kind(&cache.draw(&fill(&p), &mut |b| {
                asked_again.push(b);
                true
            })),
            Kind::Mesh
        );
        cache.end_frame();
        assert_eq!(asked_again, asked);
        assert_eq!(cache.counters().misses, 1);
    }

    #[test]
    fn a_rejected_mesh_is_not_tessellated_again() {
        let mut cache = PathCache::new();
        let p = polygon(40, 30.0, 30.0, 20.0);
        cache.begin_frame(None);
        assert_eq!(kind(&cache.draw(&fill(&p), &mut |_| false)), Kind::Refused);
        cache.end_frame();
        assert_eq!(cache.counters().misses, 1);
        for _ in 0..3 {
            cache.begin_frame(Some(0));
            assert_eq!(kind(&cache.draw(&fill(&p), &mut |_| false)), Kind::Refused);
            cache.end_frame();
            let c = cache.counters();
            assert_eq!((c.misses, c.units), (0, 0));
        }
        assert_eq!(frame(&mut cache, None, &[fill(&p)]), [Kind::Mesh]);
        assert_eq!(cache.counters().misses, 1);
    }

    #[test]
    fn cache_stays_within_cap_or_working_set() {
        let cap = 40_000;
        let mut cache = PathCache::with_cap(cap);
        let paths: Vec<Path> = (0..40)
            .map(|i| match i % 4 {
                0 => square(i as f32, 0.0, 3.0 + i as f32),
                1 => polygon(8 + 4 * i, 50.0, 50.0, 10.0 + i as f32),
                2 => polygon(200 + 10 * i, 300.0, 300.0, 250.0),
                _ => overflowing(i),
            })
            .collect();
        let mut state = 0x5eed_cafe_u64;
        let mut next = move |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % n
        };
        for f in 0..300 {
            match next(40) {
                0 => cache.set_pressure(MemoryPressure::Low),
                1 => cache.set_pressure(MemoryPressure::Hidden),
                2 | 3 => cache.set_pressure(MemoryPressure::Normal),
                _ => {}
            }
            let budget = [None, Some(0), Some(200_000)][next(3) as usize];
            cache.begin_frame(budget);
            for _ in 0..next(12) {
                let i = next(paths.len() as u64) as usize;
                let scale = if i % 4 == 3 {
                    20.0
                } else {
                    [1.0, 2.0][next(2) as usize]
                };
                let refuse = next(5) == 0;
                let _ = cache.draw(&PathRequest::new(&paths[i], FILL, scale), &mut |_| !refuse);
            }
            cache.end_frame();
            let used = cache.used_bytes();
            assert!(
                cache.bytes() <= cap.max(used),
                "khung {f}: {} > max({cap}, {used})",
                cache.bytes()
            );
            assert_eq!(cache.bytes(), cache.recount(), "khung {f}");
        }
    }

    #[test]
    fn memory_pressure_evicts_once_per_transition() {
        let mut cache = PathCache::new();
        let (a, b) = (square(0.0, 0.0, 5.0), square(10.0, 0.0, 5.0));
        frame(&mut cache, None, &[fill(&a), fill(&b)]);
        frame(&mut cache, None, &[fill(&a)]);
        assert_eq!(cache.entries(), 2);
        // `Low`: thu hồi mọi mục ngoài tập dùng ở khung gần nhất.
        cache.set_pressure(MemoryPressure::Low);
        assert_eq!(cache.entries(), 1);
        frame(&mut cache, None, &[fill(&b)]);
        frame(&mut cache, None, &[fill(&a)]);
        cache.set_pressure(MemoryPressure::Low);
        assert_eq!(cache.entries(), 2, "không chuyển mức: không làm gì");
        // `Hidden`: xoá hết.
        cache.set_pressure(MemoryPressure::Hidden);
        assert_eq!((cache.entries(), cache.bytes()), (0, 0));
    }

    // ------------------------------------------------------------ ngân sách công của khung (3.5)

    #[test]
    fn frame_budget_defers_misses_and_counts_them() {
        let mut cache = PathCache::new();
        let paths: Vec<Path> = (0..3)
            .map(|i| polygon(32, 50.0 * i as f32, 0.0, 20.0))
            .collect();
        let requests: Vec<_> = paths.iter().map(fill).collect();
        let first = total(units_of(&requests[0]));
        assert_eq!(
            frame(&mut cache, Some(first), &requests),
            [Kind::Mesh, Kind::Deferred, Kind::Deferred]
        );
        let c = cache.counters();
        assert_eq!((c.deferred, c.misses), (2, 3));
        assert!(c.units <= first + first, "{c:?}");
        // Hoãn không vào cache.
        assert_eq!(cache.entries(), 1);
        assert_eq!(
            frame(&mut cache, Some(first), &requests),
            [Kind::Mesh, Kind::Mesh, Kind::Deferred]
        );
        assert_eq!(frame(&mut cache, Some(first), &requests), [Kind::Mesh; 3]);
        assert_eq!(cache.counters().deferred, 0);
    }

    #[test]
    fn first_miss_of_a_frame_always_runs() {
        let mut cache = PathCache::new();
        let (a, b) = (
            polygon(64, 50.0, 50.0, 40.0),
            polygon(64, 150.0, 50.0, 40.0),
        );
        assert_eq!(
            frame(&mut cache, Some(0), &[fill(&a), fill(&b)]),
            [Kind::Mesh, Kind::Deferred]
        );
        assert_eq!(cache.counters().units, total(units_of(&fill(&a))));
        // Path đầu đã trúng cache: path trượt đầu tiên là `b`.
        assert_eq!(
            frame(&mut cache, Some(0), &[fill(&a), fill(&b)]),
            [Kind::Mesh, Kind::Mesh]
        );
    }

    #[test]
    fn deferral_is_never_cached_as_an_error() {
        let mut cache = PathCache::new();
        let (a, b) = (square(0.0, 0.0, 5.0), polygon(64, 150.0, 50.0, 40.0));
        assert_eq!(
            frame(&mut cache, Some(0), &[fill(&a), fill(&b)]),
            [Kind::Mesh, Kind::Deferred]
        );
        assert_eq!(cache.entries(), 1);
        assert_eq!(cache.bytes(), cache.recount());
        // Khung không ngân sách: `b` được tessellate (trượt), không phải lỗi từ cache.
        assert_eq!(frame(&mut cache, None, &[fill(&b)]), [Kind::Mesh]);
        assert_eq!(cache.counters().misses, 1);
    }

    #[test]
    fn a_miss_is_deferred_only_for_the_work_left() {
        let (a, b) = (
            polygon(48, 50.0, 50.0, 40.0),
            polygon(64, 150.0, 50.0, 40.0),
        );
        let (ua, ub) = (units_of(&fill(&a)), units_of(&fill(&b)));
        assert!(b.pair_count_for_test(1.0).tests > 0, "B phải có phép so");
        let budget = total(ua) + total(ub);
        let mut cache = PathCache::new();
        assert_eq!(
            frame(&mut cache, Some(budget), &[fill(&a), fill(&b)]),
            [Kind::Mesh, Kind::Mesh]
        );
        assert_eq!(cache.counters().units, budget);
        let mut cache = PathCache::new();
        assert_eq!(
            frame(&mut cache, Some(budget - 1), &[fill(&a), fill(&b)]),
            [Kind::Mesh, Kind::Deferred]
        );
        assert_eq!(cache.counters().units, total(ua) + ub.check);
    }

    #[test]
    fn work_per_path_is_capped_at_u_path_in_every_mode() {
        let costly = polygon(99_998, 1000.0, 1000.0, 1000.0);
        assert!(total(units_of(&fill(&costly))) > U_PATH);
        for budget in [None, Some(0), Some(u64::MAX)] {
            let mut cache = PathCache::new();
            cache.begin_frame(budget);
            assert!(matches!(
                cache.draw(&fill(&costly), &mut |_| true),
                Drawn::Failed(Error::Budget(_))
            ));
            cache.end_frame();
            assert!(cache.counters().units <= U_PATH);
        }
    }

    // ------------------------------------------------------------ hội tụ (3.5, I-P11)

    /// Chạy khung tới khi mọi path có kết quả (không hoãn), tối đa `limit` khung; trả số khung.
    fn frames_until_complete(
        cache: &mut PathCache,
        budget: Option<u64>,
        requests: &[PathRequest<'_>],
        limit: usize,
    ) -> Option<usize> {
        (1..=limit).find(|_| {
            frame(cache, budget, requests)
                .iter()
                .all(|k| *k != Kind::Deferred)
        })
    }

    #[test]
    fn an_oversized_mesh_does_not_starve_the_next_path() {
        let a = polygon(400, 300.0, 300.0, 250.0);
        let b = square(0.0, 0.0, 5.0);
        let requests = [fill(&a), fill(&b)];
        // Trần nhỏ hơn lưới A.
        let mut cache = PathCache::with_cap(PATH_ENTRY_BYTES);
        assert_eq!(
            frames_until_complete(&mut cache, Some(0), &requests, 10),
            Some(2)
        );
        assert!(
            cache.bytes() > PATH_ENTRY_BYTES,
            "A được ghim dù lớn hơn trần"
        );
        assert_eq!(frame(&mut cache, Some(0), &requests), [Kind::Mesh; 2]);
        assert_eq!(cache.counters().misses, 0);
    }

    #[test]
    fn a_working_set_above_the_cap_converges() {
        let paths: Vec<Path> = (0..3)
            .map(|i| polygon(300, 300.0 * i as f32, 0.0, 100.0))
            .collect();
        let requests: Vec<_> = paths.iter().map(fill).collect();
        let mut probe = PathCache::new();
        frame(&mut probe, None, &requests[..1]);
        // Mỗi lưới ≈ 5/8 trần.
        let cap = probe.bytes() * 8 / 5;
        let mut cache = PathCache::with_cap(cap);
        assert_eq!(
            frames_until_complete(&mut cache, Some(0), &requests, 10),
            Some(3)
        );
        assert!(cache.bytes() > cap);
        assert_eq!(frame(&mut cache, Some(0), &requests), [Kind::Mesh; 3]);
        assert_eq!(cache.counters().misses, 0);
    }

    #[test]
    fn a_zero_cap_cache_still_converges() {
        let paths: Vec<Path> = (0..3)
            .map(|i| polygon(16, 50.0 * i as f32, 0.0, 20.0))
            .collect();
        let requests: Vec<_> = paths.iter().map(fill).collect();
        let mut cache = PathCache::with_cap(0);
        assert_eq!(
            frames_until_complete(&mut cache, Some(0), &requests, 10),
            Some(3)
        );
        // Khung rỗng: thu hồi hết.
        frame(&mut cache, Some(0), &[]);
        assert_eq!(cache.bytes(), 0);
    }

    #[test]
    fn a_changing_list_does_not_starve_an_old_miss() {
        let mut cache = PathCache::new();
        let b = polygon(64, 500.0, 500.0, 40.0);
        let mut drawn_at = None;
        for f in 1..=10 {
            // Mỗi khung một path mới đứng trước B: nó luôn là path trượt đầu tiên.
            let fresh = polygon(64, f as f32 * 10.0, 0.0, 40.0);
            let kinds = frame(&mut cache, Some(0), &[fill(&fresh), fill(&b)]);
            assert_eq!(kinds[0], Kind::Mesh, "khung {f}");
            if kinds[1] == Kind::Mesh {
                drawn_at = Some(f);
                break;
            }
        }
        assert_eq!(drawn_at, Some(DEFER_MAX as usize + 1));
    }

    #[test]
    fn at_most_one_starved_path_runs_per_frame() {
        let mut cache = PathCache::new();
        let olds: Vec<Path> = (0..3)
            .map(|i| polygon(64, 500.0 + 100.0 * i as f32, 500.0, 40.0))
            .collect();
        let mut first_drawn = Vec::new();
        for f in 1..=12 {
            let fresh = polygon(64, f as f32 * 10.0, 0.0, 40.0);
            let mut requests = vec![fill(&fresh)];
            requests.extend(olds.iter().map(fill));
            let kinds = frame(&mut cache, Some(0), &requests);
            let drawn = kinds[1..].iter().filter(|k| **k == Kind::Mesh).count();
            assert!(drawn <= first_drawn.len() + 1, "khung {f}: {kinds:?}");
            first_drawn.resize(drawn, f);
        }
        // Path cũ nhất trước, mỗi khung một.
        assert_eq!(first_drawn, [5, 6, 7]);
    }

    #[test]
    fn a_scale_change_or_hidden_restarts_the_bound() {
        let paths: Vec<Path> = (0..4)
            .map(|i| polygon(32, 60.0 * i as f32, 0.0, 25.0))
            .collect();
        let at = |scale: f32| -> Vec<PathRequest<'_>> {
            paths
                .iter()
                .map(|p| PathRequest::new(p, FILL, scale))
                .collect()
        };
        let mut cache = PathCache::new();
        // Hai khung ở scale 1 (còn path hoãn), rồi đổi scale: đủ trong N = 4 khung tính từ lúc đổi.
        frame(&mut cache, Some(0), &at(1.0));
        frame(&mut cache, Some(0), &at(1.0));
        assert_eq!(
            frames_until_complete(&mut cache, Some(0), &at(2.0), 10),
            Some(4)
        );
        // Hai khung ở scale 1 lại (cache của scale 1 còn 2 lưới), rồi `Hidden` xoá cache: đủ trong 4 khung.
        frame(&mut cache, Some(0), &at(1.0));
        cache.set_pressure(MemoryPressure::Hidden);
        cache.set_pressure(MemoryPressure::Normal);
        assert_eq!(cache.entries(), 0);
        assert_eq!(
            frames_until_complete(&mut cache, Some(0), &at(1.0), 10),
            Some(4)
        );
    }

    #[test]
    fn deferred_paths_appear_within_the_bound() {
        let paths: Vec<Path> = (0..6)
            .map(|i| polygon(48, 60.0 * i as f32, 0.0, 25.0))
            .collect();
        let requests: Vec<_> = paths.iter().map(fill).collect();
        let one = total(units_of(&requests[0]));
        for budget in [0, one, 2 * one, 3 * one] {
            let mut cache = PathCache::new();
            let frames = frames_until_complete(&mut cache, Some(budget), &requests, 20);
            assert!(
                frames.is_some_and(|n| n <= 6),
                "ngân sách {budget}: {frames:?}"
            );
        }
    }

    #[test]
    fn offscreen_frames_have_no_frame_budget() {
        let paths: Vec<Path> = (0..20)
            .map(|i| polygon(200, 60.0 * i as f32, 0.0, 25.0))
            .collect();
        let requests: Vec<_> = paths.iter().map(fill).collect();
        let mut cache = PathCache::new();
        assert!(
            frame(&mut cache, None, &requests)
                .iter()
                .all(|k| *k == Kind::Mesh)
        );
        assert_eq!(cache.counters().deferred, 0);
        assert!(cache.counters().units > FRAME_TESSELLATION_UNITS / 100);
    }
}
