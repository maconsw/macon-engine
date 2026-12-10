//! Path 2D (E5.4), phần thuần CPU: dựng path có kiểm tra và tessellation bằng `lyon_tessellation`.
//!
//! Kiểu của `lyon` được giấu hoàn toàn sau [`Path`]; API công khai chỉ có kiểu của Macon. Path dùng
//! đơn vị dp. Tessellation là bước của renderer: nhận `scale` (dp → pixel vật lý, đổi một lần ở đây)
//! và `tolerance` tính theo **pixel vật lý**; kết quả là lưới tam giác ở pixel vật lý. Tolerance chỉ
//! điều khiển độ mịn của đường cong, **không phải** khử răng cưa (đó là việc của MSAA ở E5.5).
//!
//! Dữ liệu sai bị từ chối ngay khi dựng ([`PathBuilder::finish`], [`StrokeStyle::new`]) bằng
//! [`Error::InvalidPath`], để không có `Path` không hợp lệ; tessellation không panic: lỗi của lyon và
//! lưới quá lớn đều thành `Err`.

use std::sync::Arc;

use lyon_tessellation as lyon;
use lyon_tessellation::geometry_builder::{
    FillGeometryBuilder, GeometryBuilder, StrokeGeometryBuilder,
};
use lyon_tessellation::math::point;

use crate::error::Error;
use crate::geometry::Point;

/// Số đoạn tối đa của một path (đề xuất ban đầu, chưa đo).
pub const MAX_PATH_SEGMENTS: usize = 100_000;
/// Độ lớn tối đa của một toạ độ (dp); lớn hơn bị từ chối để tessellation không bùng nổ.
pub const MAX_PATH_COORD: f32 = 1.0e6;
/// Số đỉnh tối đa của một lưới tessellation (đề xuất ban đầu, chưa đo); vượt thì `Error::Budget`.
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
pub(crate) const MAX_MESH_VERTICES: usize = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Segment {
    MoveTo(Point),
    LineTo(Point),
    QuadTo(Point, Point),
    CubicTo(Point, Point, Point),
    Close,
}

/// Dựng [`Path`] từng đoạn. Lỗi (toạ độ sai, vẽ trước `move_to`, quá nhiều đoạn) được ghi nhận và
/// trả ở [`PathBuilder::finish`], nên chuỗi lệnh không cần kiểm từng bước.
///
/// Sau `close`, một đoạn vẽ mà không `move_to` bắt đầu lại từ điểm đầu của đường con vừa đóng.
#[derive(Debug, Clone, Default)]
pub struct PathBuilder {
    segments: Vec<Segment>,
    /// Điểm đầu của đường con hiện tại (đích của `close`); `None` nếu chưa có `move_to`.
    start: Option<Point>,
    /// Có đường con đang mở (chưa `close`).
    open: bool,
    error: Option<String>,
}

impl PathBuilder {
    /// Path rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    fn fail(&mut self, message: String) {
        if self.error.is_none() {
            self.error = Some(message);
        }
    }

    fn check_points(&mut self, points: &[Point]) -> bool {
        if self.error.is_some() {
            return false;
        }
        if self.segments.len() >= MAX_PATH_SEGMENTS {
            self.fail(format!("path has more than {MAX_PATH_SEGMENTS} segments"));
            return false;
        }
        for p in points {
            if !(p.x.is_finite() && p.y.is_finite()) {
                self.fail(format!("path point {p:?} is not finite"));
                return false;
            }
            if p.x.abs() > MAX_PATH_COORD || p.y.abs() > MAX_PATH_COORD {
                self.fail(format!("path point {p:?} is beyond +/-{MAX_PATH_COORD} dp"));
                return false;
            }
        }
        true
    }

    /// Bắt đầu đường con mới tại `to`.
    pub fn move_to(&mut self, to: Point) -> &mut Self {
        if self.check_points(&[to]) {
            self.segments.push(Segment::MoveTo(to));
            self.start = Some(to);
            self.open = true;
        }
        self
    }

    /// Bảo đảm có đường con mở trước một đoạn vẽ; false (và ghi lỗi) nếu chưa từng `move_to`.
    fn begin_drawing(&mut self) -> bool {
        match (self.open, self.start) {
            (true, _) => true,
            (false, Some(start)) => {
                self.segments.push(Segment::MoveTo(start));
                self.open = true;
                true
            }
            (false, None) => {
                self.fail("path draws before any move_to".into());
                false
            }
        }
    }

    /// Đoạn thẳng tới `to`.
    pub fn line_to(&mut self, to: Point) -> &mut Self {
        if self.check_points(&[to]) && self.begin_drawing() {
            self.segments.push(Segment::LineTo(to));
        }
        self
    }

    /// Bézier bậc 2 với điểm điều khiển `control`, tới `to`.
    pub fn quad_to(&mut self, control: Point, to: Point) -> &mut Self {
        if self.check_points(&[control, to]) && self.begin_drawing() {
            self.segments.push(Segment::QuadTo(control, to));
        }
        self
    }

    /// Bézier bậc 3 với hai điểm điều khiển, tới `to`.
    pub fn cubic_to(&mut self, control1: Point, control2: Point, to: Point) -> &mut Self {
        if self.check_points(&[control1, control2, to]) && self.begin_drawing() {
            self.segments.push(Segment::CubicTo(control1, control2, to));
        }
        self
    }

    /// Đóng đường con hiện tại bằng đoạn thẳng về điểm đầu. Không có đường con mở thì bỏ qua.
    pub fn close(&mut self) -> &mut Self {
        if self.open && self.check_points(&[]) {
            self.segments.push(Segment::Close);
            self.open = false;
        }
        self
    }

    /// Hoàn tất. Lỗi ([`Error::InvalidPath`]): có lỗi ghi nhận ở trên, path không có đoạn vẽ nào, hoặc
    /// mọi điểm trùng nhau (suy biến thành một điểm).
    pub fn finish(&self) -> Result<Path, Error> {
        if let Some(message) = &self.error {
            return Err(Error::InvalidPath(message.clone()));
        }
        let drawn = self
            .segments
            .iter()
            .any(|s| !matches!(s, Segment::MoveTo(_) | Segment::Close));
        if self.segments.is_empty() {
            return Err(Error::InvalidPath("path is empty".into()));
        }
        if !drawn {
            return Err(Error::InvalidPath("path has no drawing segment".into()));
        }
        let mut points = self.segments.iter().flat_map(|s| match *s {
            Segment::MoveTo(a) | Segment::LineTo(a) => vec![a],
            Segment::QuadTo(a, b) => vec![a, b],
            Segment::CubicTo(a, b, c) => vec![a, b, c],
            Segment::Close => Vec::new(),
        });
        let first = points.next();
        if points.all(|p| Some(p) == first) {
            return Err(Error::InvalidPath(
                "all path points are the same (a point has no extent)".into(),
            ));
        }
        Ok(Path {
            segments: self.segments.as_slice().into(),
        })
    }
}

/// Path đã kiểm tra: gồm các đường con của đoạn thẳng, Bézier bậc 2 và 3, mở hoặc đóng (dp).
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    segments: Arc<[Segment]>,
}

impl Path {
    /// Số đoạn (kể cả `move_to` và `close`).
    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    /// Dựng path của lyon ở pixel vật lý (đổi dp → pixel đúng một lần ở đây).
    #[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
    fn to_lyon(&self, scale: f32) -> lyon::path::Path {
        let p = |q: Point| point(q.x * scale, q.y * scale);
        let mut builder = lyon::path::Path::builder();
        let mut open = false;
        for segment in self.segments.iter() {
            match *segment {
                Segment::MoveTo(a) => {
                    if open {
                        builder.end(false);
                    }
                    builder.begin(p(a));
                    open = true;
                }
                Segment::LineTo(a) => {
                    builder.line_to(p(a));
                }
                Segment::QuadTo(c, a) => {
                    builder.quadratic_bezier_to(p(c), p(a));
                }
                Segment::CubicTo(c1, c2, a) => {
                    builder.cubic_bezier_to(p(c1), p(c2), p(a));
                }
                Segment::Close => {
                    builder.end(true);
                    open = false;
                }
            }
        }
        if open {
            builder.end(false);
        }
        builder.build()
    }
}

/// Quy tắc tô.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FillRule {
    /// Vùng có số vòng quấn khác 0.
    NonZero,
    /// Vùng bị cắt qua số lần lẻ.
    EvenOdd,
}

/// Kiểu nối hai đoạn của nét.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineJoin {
    /// Nhọn (vượt `miter_limit` thì thành `Bevel`).
    Miter,
    /// Tròn.
    Round,
    /// Cắt vát.
    Bevel,
}

/// Kiểu đầu nét của đường con mở.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineCap {
    /// Cắt phẳng đúng tại đầu mút.
    Butt,
    /// Nửa tròn.
    Round,
    /// Nửa hình vuông kéo dài nửa độ rộng.
    Square,
}

/// Kiểu nét: độ rộng (dp), nối, đầu nét, giới hạn miter.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct StrokeStyle {
    /// Độ rộng (dp), hữu hạn và `> 0`.
    pub width: f32,
    /// Kiểu nối.
    pub join: LineJoin,
    /// Kiểu đầu nét.
    pub cap: LineCap,
    /// Tỉ lệ miter/nửa-độ-rộng tối đa trước khi chuyển sang `Bevel`; hữu hạn và `>= 1`.
    pub miter_limit: f32,
}

impl StrokeStyle {
    /// Nét độ rộng `width` dp, nối `Miter`, đầu `Butt`, miter limit 4.
    ///
    /// Lỗi ([`Error::InvalidPath`]) nếu `width` không hữu hạn hoặc `<= 0`.
    pub fn new(width: f32) -> Result<Self, Error> {
        if !width.is_finite() || width <= 0.0 {
            return Err(Error::InvalidPath(format!(
                "stroke width {width} must be finite and positive"
            )));
        }
        Ok(Self {
            width,
            join: LineJoin::Miter,
            cap: LineCap::Butt,
            miter_limit: 4.0,
        })
    }

    /// Đặt kiểu nối.
    #[must_use]
    pub const fn with_join(mut self, join: LineJoin) -> Self {
        self.join = join;
        self
    }

    /// Đặt kiểu đầu nét.
    #[must_use]
    pub const fn with_cap(mut self, cap: LineCap) -> Self {
        self.cap = cap;
        self
    }

    /// Đặt giới hạn miter. Lỗi nếu không hữu hạn hoặc `< 1`.
    pub fn with_miter_limit(mut self, miter_limit: f32) -> Result<Self, Error> {
        if !miter_limit.is_finite() || miter_limit < 1.0 {
            return Err(Error::InvalidPath(format!(
                "miter limit {miter_limit} must be finite and at least 1"
            )));
        }
        self.miter_limit = miter_limit;
        Ok(self)
    }
}

/// Lưới tam giác ở pixel vật lý.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
pub(crate) struct Mesh {
    pub(crate) positions: Vec<[f32; 2]>,
    pub(crate) indices: Vec<u32>,
}

/// Gom đỉnh/chỉ số, từ chối khi quá `max_vertices` (lyon trả `TooManyVertices`).
struct Collector {
    mesh: Mesh,
    max_vertices: usize,
}

impl Collector {
    fn push(&mut self, position: [f32; 2]) -> Result<lyon::VertexId, lyon::GeometryBuilderError> {
        if self.mesh.positions.len() >= self.max_vertices {
            return Err(lyon::GeometryBuilderError::TooManyVertices);
        }
        let id = lyon::VertexId::from_usize(self.mesh.positions.len());
        self.mesh.positions.push(position);
        Ok(id)
    }
}

impl GeometryBuilder for Collector {
    fn add_triangle(&mut self, a: lyon::VertexId, b: lyon::VertexId, c: lyon::VertexId) {
        self.mesh
            .indices
            .extend([a.offset(), b.offset(), c.offset()]);
    }
}

impl FillGeometryBuilder for Collector {
    fn add_fill_vertex(
        &mut self,
        vertex: lyon::FillVertex,
    ) -> Result<lyon::VertexId, lyon::GeometryBuilderError> {
        self.push(vertex.position().to_array())
    }
}

impl StrokeGeometryBuilder for Collector {
    fn add_stroke_vertex(
        &mut self,
        vertex: lyon::StrokeVertex,
    ) -> Result<lyon::VertexId, lyon::GeometryBuilderError> {
        self.push(vertex.position().to_array())
    }
}

#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
fn check_scale_and_tolerance(scale: f32, tolerance: f32) -> Result<(), Error> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(Error::InvalidPath(format!(
            "scale {scale} must be finite and positive"
        )));
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(Error::InvalidPath(format!(
            "tolerance {tolerance} must be finite and positive"
        )));
    }
    Ok(())
}

#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
fn map_tessellation_error(error: lyon::TessellationError) -> Error {
    match error {
        lyon::TessellationError::GeometryBuilder(lyon::GeometryBuilderError::TooManyVertices) => {
            Error::Budget("path tessellation exceeds the vertex limit".into())
        }
        other => Error::InvalidPath(format!("cannot tessellate path: {other}")),
    }
}

#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
impl Path {
    /// Lưới tô của path ở `scale` (dp → pixel) với `tolerance` pixel, tối đa `MAX_MESH_VERTICES` đỉnh.
    pub(crate) fn fill_mesh(
        &self,
        rule: FillRule,
        scale: f32,
        tolerance: f32,
    ) -> Result<Mesh, Error> {
        self.fill_mesh_capped(rule, scale, tolerance, MAX_MESH_VERTICES)
    }

    fn fill_mesh_capped(
        &self,
        rule: FillRule,
        scale: f32,
        tolerance: f32,
        max_vertices: usize,
    ) -> Result<Mesh, Error> {
        check_scale_and_tolerance(scale, tolerance)?;
        let rule = match rule {
            FillRule::NonZero => lyon::path::FillRule::NonZero,
            FillRule::EvenOdd => lyon::path::FillRule::EvenOdd,
        };
        let options = lyon::FillOptions::tolerance(tolerance).with_fill_rule(rule);
        let mut out = Collector {
            mesh: Mesh::default(),
            max_vertices,
        };
        lyon::FillTessellator::new()
            .tessellate_path(&self.to_lyon(scale), &options, &mut out)
            .map_err(map_tessellation_error)?;
        Ok(out.mesh)
    }

    /// Lưới nét của path ở `scale` với `tolerance` pixel; độ rộng nét cũng nhân `scale`.
    pub(crate) fn stroke_mesh(
        &self,
        style: &StrokeStyle,
        scale: f32,
        tolerance: f32,
    ) -> Result<Mesh, Error> {
        self.stroke_mesh_capped(style, scale, tolerance, MAX_MESH_VERTICES)
    }

    fn stroke_mesh_capped(
        &self,
        style: &StrokeStyle,
        scale: f32,
        tolerance: f32,
        max_vertices: usize,
    ) -> Result<Mesh, Error> {
        check_scale_and_tolerance(scale, tolerance)?;
        // Các trường công khai có thể bị sửa sau `new`: kiểm lại như `new`.
        let checked = StrokeStyle::new(style.width)?.with_miter_limit(style.miter_limit)?;
        let join = match style.join {
            LineJoin::Miter => lyon::LineJoin::Miter,
            LineJoin::Round => lyon::LineJoin::Round,
            LineJoin::Bevel => lyon::LineJoin::Bevel,
        };
        let cap = match style.cap {
            LineCap::Butt => lyon::LineCap::Butt,
            LineCap::Round => lyon::LineCap::Round,
            LineCap::Square => lyon::LineCap::Square,
        };
        let options = lyon::StrokeOptions::tolerance(tolerance)
            .with_line_width(checked.width * scale)
            .with_line_join(join)
            .with_line_cap(cap)
            .with_miter_limit(checked.miter_limit);
        let mut out = Collector {
            mesh: Mesh::default(),
            max_vertices,
        };
        lyon::StrokeTessellator::new()
            .tessellate_path(&self.to_lyon(scale), &options, &mut out)
            .map_err(map_tessellation_error)?;
        Ok(out.mesh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    fn square(x: f32, y: f32, side: f32, clockwise: bool) -> [Point; 4] {
        let corners = [
            pt(x, y),
            pt(x + side, y),
            pt(x + side, y + side),
            pt(x, y + side),
        ];
        if clockwise {
            corners
        } else {
            [corners[0], corners[3], corners[2], corners[1]]
        }
    }

    fn add_polygon(builder: &mut PathBuilder, corners: &[Point]) {
        builder.move_to(corners[0]);
        for c in &corners[1..] {
            builder.line_to(*c);
        }
        builder.close();
    }

    fn area(mesh: &Mesh) -> f32 {
        mesh.indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize]);
                ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0
            })
            .sum()
    }

    fn bounds(mesh: &Mesh) -> [f32; 4] {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for p in &mesh.positions {
            b = [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ];
        }
        b
    }

    fn simple_square() -> Path {
        let mut b = PathBuilder::new();
        add_polygon(&mut b, &square(0.0, 0.0, 100.0, true));
        b.finish().expect("path")
    }

    fn line(a: Point, b: Point) -> Path {
        let mut builder = PathBuilder::new();
        builder.move_to(a).line_to(b);
        builder.finish().expect("path")
    }

    #[test]
    fn rejects_empty_single_point_and_coincident_paths() {
        assert!(matches!(
            PathBuilder::new().finish(),
            Err(Error::InvalidPath(_))
        ));
        let mut only_move = PathBuilder::new();
        only_move.move_to(pt(1.0, 1.0));
        assert!(only_move.finish().is_err());
        let mut same = PathBuilder::new();
        same.move_to(pt(5.0, 5.0)).line_to(pt(5.0, 5.0));
        assert!(same.finish().is_err());
        let mut same_curve = PathBuilder::new();
        same_curve
            .move_to(pt(5.0, 5.0))
            .cubic_to(pt(5.0, 5.0), pt(5.0, 5.0), pt(5.0, 5.0))
            .close();
        assert!(same_curve.finish().is_err());
        let mut move_close = PathBuilder::new();
        move_close.move_to(pt(1.0, 1.0)).close();
        assert!(move_close.finish().is_err());
    }

    #[test]
    fn rejects_non_finite_and_huge_coordinates() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 2.0e6, -2.0e6] {
            let mut b = PathBuilder::new();
            b.move_to(pt(0.0, 0.0)).line_to(pt(bad, 1.0));
            assert!(b.finish().is_err(), "{bad}");
            let mut b = PathBuilder::new();
            b.move_to(pt(0.0, 0.0)).quad_to(pt(1.0, bad), pt(2.0, 2.0));
            assert!(b.finish().is_err(), "{bad}");
            let mut b = PathBuilder::new();
            b.move_to(pt(0.0, 0.0))
                .cubic_to(pt(1.0, 1.0), pt(2.0, 2.0), pt(bad, 3.0));
            assert!(b.finish().is_err(), "{bad}");
            let mut b = PathBuilder::new();
            b.move_to(pt(bad, 0.0)).line_to(pt(1.0, 1.0));
            assert!(b.finish().is_err(), "{bad}");
        }
    }

    #[test]
    fn rejects_drawing_before_move_to_and_too_many_segments() {
        let mut b = PathBuilder::new();
        b.line_to(pt(1.0, 1.0));
        assert!(matches!(b.finish(), Err(Error::InvalidPath(_))));
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0));
        for i in 0..MAX_PATH_SEGMENTS {
            b.line_to(pt(i as f32, 1.0));
        }
        assert!(b.finish().is_err());
        let mut ok = PathBuilder::new();
        ok.move_to(pt(0.0, 0.0));
        for i in 0..MAX_PATH_SEGMENTS - 1 {
            ok.line_to(pt(i as f32, 1.0));
        }
        assert_eq!(
            ok.finish().expect("exactly at the limit").segment_count(),
            MAX_PATH_SEGMENTS
        );
    }

    #[test]
    fn error_is_sticky_after_the_first_failure() {
        let mut b = PathBuilder::new();
        b.move_to(pt(f32::NAN, 0.0))
            .move_to(pt(0.0, 0.0))
            .line_to(pt(1.0, 1.0));
        assert!(b.finish().is_err());
    }

    #[test]
    fn drawing_after_close_restarts_at_the_subpath_start() {
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .line_to(pt(10.0, 0.0))
            .line_to(pt(10.0, 10.0))
            .close()
            .line_to(pt(0.0, 10.0))
            .line_to(pt(-10.0, 10.0));
        let path = b.finish().expect("path");
        // move, line, line, close, move ngầm, line, line
        assert_eq!(path.segment_count(), 7);
        assert!(path.fill_mesh(FillRule::NonZero, 1.0, 0.1).is_ok());
    }

    #[test]
    fn fill_square_covers_its_area() {
        let mesh = simple_square()
            .fill_mesh(FillRule::NonZero, 1.0, 0.1)
            .expect("mesh");
        assert!((area(&mesh) - 10_000.0).abs() < 0.5);
        assert_eq!(bounds(&mesh), [0.0, 0.0, 100.0, 100.0]);
    }

    #[test]
    fn scale_converts_dp_to_physical_pixels_once() {
        let mesh = simple_square()
            .fill_mesh(FillRule::NonZero, 1.5, 0.1)
            .expect("mesh");
        assert_eq!(bounds(&mesh), [0.0, 0.0, 150.0, 150.0]);
    }

    #[test]
    fn even_odd_and_non_zero_differ_on_a_nested_same_direction_hole() {
        let mut b = PathBuilder::new();
        add_polygon(&mut b, &square(0.0, 0.0, 100.0, true));
        add_polygon(&mut b, &square(30.0, 30.0, 40.0, true));
        let path = b.finish().expect("path");
        let non_zero = area(&path.fill_mesh(FillRule::NonZero, 1.0, 0.1).expect("mesh"));
        let even_odd = area(&path.fill_mesh(FillRule::EvenOdd, 1.0, 0.1).expect("mesh"));
        assert!((non_zero - 10_000.0).abs() < 1.0, "{non_zero}");
        assert!((even_odd - 8_400.0).abs() < 1.0, "{even_odd}");
    }

    #[test]
    fn opposite_direction_inner_square_is_a_hole_in_both_rules() {
        let mut b = PathBuilder::new();
        add_polygon(&mut b, &square(0.0, 0.0, 100.0, true));
        add_polygon(&mut b, &square(30.0, 30.0, 40.0, false));
        let path = b.finish().expect("path");
        for rule in [FillRule::NonZero, FillRule::EvenOdd] {
            let a = area(&path.fill_mesh(rule, 1.0, 0.1).expect("mesh"));
            assert!((a - 8_400.0).abs() < 1.0, "{rule:?} {a}");
        }
    }

    #[test]
    fn open_path_fill_closes_implicitly() {
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .line_to(pt(100.0, 0.0))
            .line_to(pt(0.0, 100.0));
        let a = area(
            &b.finish()
                .expect("path")
                .fill_mesh(FillRule::NonZero, 1.0, 0.1)
                .expect("mesh"),
        );
        assert!((a - 5_000.0).abs() < 1.0);
    }

    #[test]
    fn quadratic_and_cubic_curves_fill_close_to_their_analytic_area() {
        // Bán nguyệt bằng hai Bézier bậc 3 xấp xỉ vòng tròn bán kính 50: diện tích ~ pi r^2 / 2.
        let k = 0.552_284_8 * 50.0;
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .cubic_to(pt(0.0, -k), pt(50.0 - k, -50.0), pt(50.0, -50.0))
            .cubic_to(pt(50.0 + k, -50.0), pt(100.0, -k), pt(100.0, 0.0))
            .close();
        let a = area(
            &b.finish()
                .expect("path")
                .fill_mesh(FillRule::NonZero, 1.0, 0.05)
                .expect("mesh"),
        );
        let expected = std::f32::consts::PI * 50.0 * 50.0 / 2.0;
        assert!((a - expected).abs() / expected < 0.01, "{a} vs {expected}");
        // Parabol dưới đường nối hai đầu: diện tích = 2/3 * đáy * cao (cao = 25).
        let mut q = PathBuilder::new();
        q.move_to(pt(0.0, 0.0))
            .quad_to(pt(50.0, -50.0), pt(100.0, 0.0))
            .close();
        let a = area(
            &q.finish()
                .expect("path")
                .fill_mesh(FillRule::NonZero, 1.0, 0.05)
                .expect("mesh"),
        );
        assert!((a - 2.0 / 3.0 * 100.0 * 25.0).abs() < 5.0, "{a}");
    }

    #[test]
    fn smaller_tolerance_and_larger_scale_make_more_vertices() {
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .cubic_to(pt(0.0, -60.0), pt(100.0, -60.0), pt(100.0, 0.0))
            .close();
        let path = b.finish().expect("path");
        let count = |scale, tolerance| {
            path.fill_mesh(FillRule::NonZero, scale, tolerance)
                .expect("mesh")
                .positions
                .len()
        };
        assert!(count(1.0, 0.01) > count(1.0, 1.0));
        assert!(count(2.0, 0.1) > count(1.0, 0.1));
    }

    #[test]
    fn stroke_line_area_depends_on_cap() {
        let path = line(pt(0.0, 0.0), pt(100.0, 0.0));
        let base = StrokeStyle::new(10.0).expect("style");
        let butt = area(&path.stroke_mesh(&base, 1.0, 0.05).expect("mesh"));
        let square = area(
            &path
                .stroke_mesh(&base.with_cap(LineCap::Square), 1.0, 0.05)
                .expect("mesh"),
        );
        let round = area(
            &path
                .stroke_mesh(&base.with_cap(LineCap::Round), 1.0, 0.05)
                .expect("mesh"),
        );
        assert!((butt - 1_000.0).abs() < 1.0, "{butt}");
        assert!((square - 1_100.0).abs() < 1.0, "{square}");
        let expected_round = 1_000.0 + std::f32::consts::PI * 25.0;
        assert!((round - expected_round).abs() < 2.0, "{round}");
    }

    #[test]
    fn stroke_width_scales_with_dpi_and_supports_thin_lines() {
        let path = line(pt(0.0, 0.0), pt(100.0, 0.0));
        let thin = StrokeStyle::new(0.5).expect("style");
        let mesh = path.stroke_mesh(&thin, 2.0, 0.05).expect("mesh");
        // 0,5 dp ở 200% = 1 pixel dày, dài 200 pixel.
        assert!((area(&mesh) - 200.0).abs() < 1.0);
    }

    #[test]
    fn miter_over_the_limit_becomes_a_bevel() {
        // Góc nhọn ~11 độ: miter dài ~10,4 lần nửa độ rộng, vượt giới hạn mặc định 4.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .line_to(pt(100.0, 0.0))
            .line_to(pt(0.0, 20.0));
        let path = b.finish().expect("path");
        let style = StrokeStyle::new(10.0).expect("style");
        let beveled = bounds(&path.stroke_mesh(&style, 1.0, 0.05).expect("mesh"));
        let mitered = bounds(
            &path
                .stroke_mesh(&style.with_miter_limit(50.0).expect("limit"), 1.0, 0.05)
                .expect("mesh"),
        );
        let explicit_bevel = bounds(
            &path
                .stroke_mesh(&style.with_join(LineJoin::Bevel), 1.0, 0.05)
                .expect("mesh"),
        );
        assert_eq!(beveled, explicit_bevel);
        assert!(mitered[2] > beveled[2] + 20.0, "{mitered:?} vs {beveled:?}");
    }

    #[test]
    fn round_join_is_rounder_than_bevel() {
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .line_to(pt(50.0, 0.0))
            .line_to(pt(50.0, 50.0));
        let path = b.finish().expect("path");
        let style = StrokeStyle::new(20.0).expect("style");
        let area_of = |join| {
            area(
                &path
                    .stroke_mesh(&style.with_join(join), 1.0, 0.05)
                    .expect("mesh"),
            )
        };
        assert!(area_of(LineJoin::Round) > area_of(LineJoin::Bevel));
        assert!(area_of(LineJoin::Miter) > area_of(LineJoin::Round));
    }

    #[test]
    fn invalid_stroke_style_values_are_rejected() {
        for width in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(
                matches!(StrokeStyle::new(width), Err(Error::InvalidPath(_))),
                "{width}"
            );
        }
        let style = StrokeStyle::new(1.0).expect("style");
        for limit in [0.5, 0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(style.with_miter_limit(limit).is_err(), "{limit}");
        }
        assert!(style.with_miter_limit(1.0).is_ok());
        // Trường công khai bị sửa thành giá trị sai: tessellation vẫn trả Err, không panic.
        let mut broken = style;
        broken.width = f32::NAN;
        assert!(simple_square().stroke_mesh(&broken, 1.0, 0.1).is_err());
    }

    #[test]
    fn invalid_scale_and_tolerance_are_rejected() {
        let path = simple_square();
        let style = StrokeStyle::new(1.0).expect("style");
        for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(
                path.fill_mesh(FillRule::NonZero, bad, 0.1).is_err(),
                "scale {bad}"
            );
            assert!(
                path.fill_mesh(FillRule::NonZero, 1.0, bad).is_err(),
                "tolerance {bad}"
            );
            assert!(path.stroke_mesh(&style, bad, 0.1).is_err());
            assert!(path.stroke_mesh(&style, 1.0, bad).is_err());
        }
    }

    #[test]
    fn mesh_over_the_vertex_cap_is_a_budget_error() {
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .cubic_to(pt(0.0, -500.0), pt(1000.0, -500.0), pt(1000.0, 0.0))
            .close();
        let path = b.finish().expect("path");
        assert!(matches!(
            path.fill_mesh_capped(FillRule::NonZero, 1.0, 0.01, 10),
            Err(Error::Budget(_))
        ));
        let style = StrokeStyle::new(2.0).expect("style");
        assert!(matches!(
            path.stroke_mesh_capped(&style, 1.0, 0.01, 10),
            Err(Error::Budget(_))
        ));
        assert!(
            path.fill_mesh_capped(FillRule::NonZero, 1.0, 0.5, 10_000)
                .is_ok()
        );
    }

    #[test]
    fn self_intersecting_and_degenerate_shapes_do_not_panic() {
        // Hình nơ, điểm lặp, các đường con một điểm xen kẽ đường thật.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .line_to(pt(100.0, 100.0))
            .line_to(pt(100.0, 100.0))
            .line_to(pt(100.0, 0.0))
            .line_to(pt(0.0, 100.0))
            .close()
            .move_to(pt(300.0, 300.0))
            .move_to(pt(10.0, 10.0))
            .quad_to(pt(10.0, 10.0), pt(10.0, 10.0))
            .close();
        let path = b.finish().expect("path");
        for rule in [FillRule::NonZero, FillRule::EvenOdd] {
            let _ = path.fill_mesh(rule, 1.25, 0.1);
        }
        let style = StrokeStyle::new(3.0)
            .expect("style")
            .with_join(LineJoin::Round);
        let _ = path.stroke_mesh(&style, 1.25, 0.1);
        let _ = path.stroke_mesh(&style.with_cap(LineCap::Square), 1.5, 0.1);
    }

    #[test]
    fn public_api_does_not_mention_lyon() {
        let source = include_str!("path.rs");
        let production = source.split("#[cfg(test)]").next().expect("source");
        for line in production.lines() {
            let line = line.trim_start();
            let public = line.starts_with("pub ") && !line.starts_with("pub(");
            assert!(
                !(public && line.contains("lyon")),
                "lyon type leaks into the public API: {line}"
            );
        }
    }
}
