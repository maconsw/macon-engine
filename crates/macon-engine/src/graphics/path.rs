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
//!
//! # Chặn chi phí tính toán của tessellation
//! Giới hạn lưới đầu ra (đỉnh, chỉ số) không chặn chi phí NỘI BỘ của lyon (làm phẳng đường cong,
//! quét cạnh). Nên trước khi gọi lyon, [`Path`] phải qua ba kiểm tra đầu vào (mỗi cái là `Err`, không
//! bao giờ treo): (1) `tolerance` trong `[MIN_TOLERANCE, MAX_TOLERANCE]` pixel; (2) `tolerance` không
//! nhỏ hơn `MIN_RELATIVE_TOLERANCE` lần kích thước path (độ chính xác `f32` không phân giải được
//! sai số nhỏ hơn thế); (3) ước lượng số bước làm phẳng, `sum(ceil(sqrt(chiều dài đa giác điều khiển /
//! tolerance)))` (+ phần nối/đầu nét tròn cho nét), không vượt `MAX_FLATTEN_STEPS`, nếu không là
//! `Error::Budget`. Số đo thời gian ở các test `stress_*` trong module này.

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
/// Độ lớn tối đa của một toạ độ SAU khi nhân `scale` (pixel vật lý), và của độ rộng nét sau `scale`.
/// Chặn tràn `f32`/vô cực do `scale` lớn mà kiểm tra ở dp không bắt được (`1e6 dp * 1e30`).
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
pub(crate) const MAX_PIXEL_COORD: f32 = 1.0e7;
/// Số đỉnh tối đa của một lưới tessellation (đề xuất ban đầu, chưa đo); vượt thì `Error::Budget`.
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
pub(crate) const MAX_MESH_VERTICES: usize = 1 << 20;
/// Số chỉ số tối đa của một lưới (6 chỉ số mỗi đỉnh: dư cho tô và nét thông thường). Bộ nhớ tối đa của
/// một lưới = đỉnh 8 B + chỉ số 4 B = 32 MiB, kiểm cả hai, không chỉ đỉnh.
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
pub(crate) const MAX_MESH_INDICES: usize = 6 * MAX_MESH_VERTICES;

/// Tolerance nhỏ nhất (pixel vật lý) mà tessellation chấp nhận: nhỏ hơn thế không thấy được và chỉ
/// làm bùng nổ số đỉnh.
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
pub(crate) const MIN_TOLERANCE: f32 = 0.01;
/// Tolerance lớn nhất (pixel vật lý): lớn hơn thế đường cong thành đa giác thô, không còn là "độ mịn".
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
pub(crate) const MAX_TOLERANCE: f32 = 10.0;
/// Tolerance tối thiểu theo kích thước path: `tolerance >= MIN_RELATIVE_TOLERANCE * kích thước`
/// (2^-20, gần bằng độ phân giải tương đối của `f32` là 2^-23 nhân dư an toàn).
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
pub(crate) const MIN_RELATIVE_TOLERANCE: f64 = 1.0 / 1_048_576.0;
/// Số bước làm phẳng ước lượng tối đa của một lần tessellation (đề xuất, hiệu chỉnh bằng các test
/// `stress_*`); vượt thì `Error::Budget` trước khi gọi lyon.
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
pub(crate) const MAX_FLATTEN_STEPS: u64 = 1 << 21;

/// Số cặp đoạn (không kề nhau) có hộp bao chồng nhau tối đa khi TÔ: chặn trên số giao điểm mà lyon
/// phải xử lý. Quét cạnh của lyon tốn thời gian theo số giao điểm, không theo số đoạn: đa giác sao
/// 1001 cạnh (khoảng 500.000 cặp) mất 1,9 giây ở bản release, 10001 cạnh hơn 60 giây trước khi chạm
/// giới hạn đỉnh. Với 65.536 cặp, trường hợp xấu nhất khoảng 0,25 giây (release, máy này).
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
pub(crate) const MAX_CROSSING_PAIRS: u64 = 1 << 16;
/// Số lần so sánh hộp bao tối đa khi đếm cặp chồng nhau (chặn chính phép đếm, ~ vài chục ms).
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
pub(crate) const MAX_OVERLAP_TESTS: u64 = 4 << 20;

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

    /// Còn chỗ cho `extra` đoạn nữa không (ghi lỗi nếu không). Đoạn vẽ sau `close` còn kèm một
    /// `move_to` ngầm, nên phải tính cả đoạn đó.
    fn has_room(&mut self, extra: usize) -> bool {
        if self.error.is_some() {
            return false;
        }
        if self.segments.len().saturating_add(extra) > MAX_PATH_SEGMENTS {
            self.fail(format!("path has more than {MAX_PATH_SEGMENTS} segments"));
            return false;
        }
        true
    }

    /// Số đoạn một đoạn vẽ mới sẽ thêm: chính nó, cộng `move_to` ngầm nếu đường con trước đã đóng.
    fn drawing_cost(&self) -> usize {
        1 + usize::from(!self.open && self.start.is_some())
    }

    fn check_points(&mut self, points: &[Point]) -> bool {
        if self.error.is_some() {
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
        if self.has_room(1) && self.check_points(&[to]) {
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
        if self.has_room(self.drawing_cost()) && self.check_points(&[to]) && self.begin_drawing() {
            self.segments.push(Segment::LineTo(to));
        }
        self
    }

    /// Bézier bậc 2 với điểm điều khiển `control`, tới `to`.
    pub fn quad_to(&mut self, control: Point, to: Point) -> &mut Self {
        if self.has_room(self.drawing_cost())
            && self.check_points(&[control, to])
            && self.begin_drawing()
        {
            self.segments.push(Segment::QuadTo(control, to));
        }
        self
    }

    /// Bézier bậc 3 với hai điểm điều khiển, tới `to`.
    pub fn cubic_to(&mut self, control1: Point, control2: Point, to: Point) -> &mut Self {
        if self.has_room(self.drawing_cost())
            && self.check_points(&[control1, control2, to])
            && self.begin_drawing()
        {
            self.segments.push(Segment::CubicTo(control1, control2, to));
        }
        self
    }

    /// Đóng đường con hiện tại bằng đoạn thẳng về điểm đầu. Không có đường con mở thì bỏ qua.
    pub fn close(&mut self) -> &mut Self {
        if self.open && self.has_room(1) {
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
        if self.segments.is_empty() {
            return Err(Error::InvalidPath("path is empty".into()));
        }
        // Một lượt duyệt, không cấp phát: có đoạn vẽ không, và có điểm nào khác điểm đầu không.
        let mut drawn = false;
        let mut first: Option<Point> = None;
        let mut extent = false;
        for segment in &self.segments {
            if drawn && extent {
                break;
            }
            match *segment {
                Segment::MoveTo(a) => extent |= differs_from_first(&mut first, a),
                Segment::LineTo(a) => {
                    drawn = true;
                    extent |= differs_from_first(&mut first, a);
                }
                Segment::QuadTo(a, b) => {
                    drawn = true;
                    extent |= differs_from_first(&mut first, a);
                    extent |= differs_from_first(&mut first, b);
                }
                Segment::CubicTo(a, b, c) => {
                    drawn = true;
                    extent |= differs_from_first(&mut first, a);
                    extent |= differs_from_first(&mut first, b);
                    extent |= differs_from_first(&mut first, c);
                }
                Segment::Close => {}
            }
        }
        if !drawn {
            return Err(Error::InvalidPath("path has no drawing segment".into()));
        }
        if !extent {
            return Err(Error::InvalidPath(
                "all path points are the same (a point has no extent)".into(),
            ));
        }
        Ok(Path {
            segments: self.segments.as_slice().into(),
        })
    }
}

/// Ghi điểm đầu tiên vào `first` (trả `false`); các điểm sau trả `true` nếu khác điểm đầu.
fn differs_from_first(first: &mut Option<Point>, p: Point) -> bool {
    match *first {
        None => {
            *first = Some(p);
            false
        }
        Some(f) => p != f,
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

    /// Dựng path của lyon ở pixel vật lý (đổi dp → pixel đúng một lần ở đây). Mọi toạ độ SAU khi nhân
    /// `scale` phải hữu hạn và không vượt `MAX_PIXEL_COORD`, nếu không là `Err` (kiểm ở dp không đủ:
    /// `scale` lớn có thể làm tràn). Đồng thời đo kích thước và ước lượng số bước làm phẳng ở
    /// `tolerance` để [`Prepared::check_work`] chặn chi phí tính toán.
    #[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
    fn prepare(&self, scale: f32, tolerance: f32) -> Result<Prepared, Error> {
        let tolerance = f64::from(tolerance);
        let mut bounds = Bounds::default();
        let mut p = |q: Point| -> Result<lyon::math::Point, Error> {
            let (x, y) = (q.x * scale, q.y * scale);
            if !(x.is_finite() && y.is_finite())
                || x.abs() > MAX_PIXEL_COORD
                || y.abs() > MAX_PIXEL_COORD
            {
                return Err(Error::InvalidPath(format!(
                    "point {q:?} at scale {scale} is not a finite pixel coordinate within \
                     +/-{MAX_PIXEL_COORD}"
                )));
            }
            bounds.add(x, y);
            Ok(point(x, y))
        };
        let mut builder = lyon::path::Path::builder();
        let mut open = false;
        let mut steps = 0u64;
        let mut subpaths = 0u64;
        let mut boxes = Vec::new();
        let mut last = point(0.0, 0.0);
        for segment in self.segments.iter() {
            match *segment {
                Segment::MoveTo(a) => {
                    if open {
                        builder.end(false);
                    }
                    last = p(a)?;
                    builder.begin(last);
                    subpaths += 1;
                    open = true;
                }
                Segment::LineTo(a) => {
                    let to = p(a)?;
                    builder.line_to(to);
                    steps += 1;
                    boxes.push(bounding_box(&[last, to]));
                    last = to;
                }
                Segment::QuadTo(c, a) => {
                    let (control, to) = (p(c)?, p(a)?);
                    builder.quadratic_bezier_to(control, to);
                    steps += flatten_steps(polygon_length(&[last, control, to]), tolerance);
                    boxes.push(bounding_box(&[last, control, to]));
                    last = to;
                }
                Segment::CubicTo(c1, c2, a) => {
                    let (control1, control2, to) = (p(c1)?, p(c2)?, p(a)?);
                    builder.cubic_bezier_to(control1, control2, to);
                    steps +=
                        flatten_steps(polygon_length(&[last, control1, control2, to]), tolerance);
                    boxes.push(bounding_box(&[last, control1, control2, to]));
                    last = to;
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
        Ok(Prepared {
            path: builder.build(),
            extent: bounds.extent(),
            steps,
            subpaths,
            boxes,
        })
    }
}

/// Hộp bao `[min_x, min_y, max_x, max_y]` của các điểm (điểm điều khiển bao cả đường cong Bézier).
fn bounding_box(points: &[lyon::math::Point]) -> [f32; 4] {
    let mut b = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for p in points {
        b = [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)];
    }
    b
}

/// Hộp bao (pixel vật lý) của mọi điểm, kể cả điểm điều khiển.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    min: (f32, f32),
    max: (f32, f32),
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            min: (f32::INFINITY, f32::INFINITY),
            max: (f32::NEG_INFINITY, f32::NEG_INFINITY),
        }
    }
}

impl Bounds {
    fn add(&mut self, x: f32, y: f32) {
        self.min = (self.min.0.min(x), self.min.1.min(y));
        self.max = (self.max.0.max(x), self.max.1.max(y));
    }

    /// Cạnh lớn hơn của hộp bao (0 nếu chưa có điểm).
    fn extent(&self) -> f64 {
        let width = f64::from(self.max.0) - f64::from(self.min.0);
        let height = f64::from(self.max.1) - f64::from(self.min.1);
        width.max(height).max(0.0)
    }
}

/// Chiều dài đa giác điều khiển (pixel).
fn polygon_length(points: &[lyon::math::Point]) -> f64 {
    points
        .windows(2)
        .map(|pair| {
            let dx = f64::from(pair[1].x) - f64::from(pair[0].x);
            let dy = f64::from(pair[1].y) - f64::from(pair[0].y);
            dx.hypot(dy)
        })
        .sum()
}

/// Ước lượng số đoạn thẳng khi làm phẳng một đường cong có đa giác điều khiển dài `length` pixel ở
/// `tolerance`: `ceil(sqrt(length / tolerance))`, tối thiểu 1. Số đoạn của lyon tỉ lệ với căn bậc hai
/// của (độ cong / tolerance); chiều dài đa giác điều khiển chặn trên độ cong.
fn flatten_steps(length: f64, tolerance: f64) -> u64 {
    // `as u64` từ f64 bão hoà (không tràn), NaN thành 0: cả hai đều an toàn cho phép cộng bão hoà.
    ((length / tolerance).sqrt().ceil() as u64).max(1)
}

/// Path của lyon cùng số đo cần để chặn chi phí tính toán.
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
struct Prepared {
    path: lyon::path::Path,
    /// Cạnh lớn hơn của hộp bao (pixel vật lý).
    extent: f64,
    /// Ước lượng số bước làm phẳng (xem [`flatten_steps`]).
    steps: u64,
    /// Số đường con (mỗi `begin`).
    subpaths: u64,
    /// Hộp bao của từng đoạn vẽ, theo thứ tự trong path.
    boxes: Vec<[f32; 4]>,
}

#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
impl Prepared {
    /// Chặn chi phí tính toán TRƯỚC khi gọi lyon. `extra_steps` là chi phí thêm của nét (nối/đầu
    /// tròn). Lỗi: tolerance nhỏ hơn độ phân giải theo kích thước path (`InvalidPath`), hoặc tổng
    /// bước vượt `MAX_FLATTEN_STEPS` (`Budget`).
    fn check_work(&self, tolerance: f32, extra_steps: u64) -> Result<(), Error> {
        let floor = self.extent * MIN_RELATIVE_TOLERANCE;
        if f64::from(tolerance) < floor {
            return Err(Error::InvalidPath(format!(
                "tolerance {tolerance} px is below {floor} px, the resolution of a path {} px across",
                self.extent
            )));
        }
        let total = self.steps.saturating_add(extra_steps);
        if total > MAX_FLATTEN_STEPS {
            return Err(Error::Budget(format!(
                "path needs an estimated {total} flattening steps at tolerance {tolerance} px, above \
                 the limit of {MAX_FLATTEN_STEPS}"
            )));
        }
        Ok(())
    }

    /// Chặn số giao điểm tiềm năng khi TÔ: đếm cặp đoạn không kề nhau có hộp bao chồng nhau (cận trên
    /// số giao điểm thật; mỗi cặp Bézier cắt nhau tối đa 9 lần) bằng quét theo trục dài hơn, và từ
    /// chối (`Error::Budget`) khi vượt `MAX_CROSSING_PAIRS`. Phép đếm tự bị chặn bởi
    /// `MAX_OVERLAP_TESTS` so sánh. Đường cong trơn không tự cắt có rất ít cặp; chỉ đường tự cắt dày
    /// đặc mới bị từ chối.
    fn check_crossings(&self) -> Result<(), Error> {
        let boxes = &self.boxes;
        let mut spans = [
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        for b in boxes {
            spans = [
                spans[0].min(b[0]),
                spans[1].max(b[2]),
                spans[2].min(b[1]),
                spans[3].max(b[3]),
            ];
        }
        // Quét theo trục có độ dài lớn hơn: bớt số so sánh cho đường dài và mảnh.
        let (lo, hi, other_lo, other_hi) = if spans[1] - spans[0] >= spans[3] - spans[2] {
            (0, 2, 1, 3)
        } else {
            (1, 3, 0, 2)
        };
        let mut order: Vec<usize> = (0..boxes.len()).collect();
        order.sort_unstable_by(|&a, &b| boxes[a][lo].total_cmp(&boxes[b][lo]));
        let (mut tests, mut pairs) = (0u64, 0u64);
        for (position, &i) in order.iter().enumerate() {
            for &j in &order[position + 1..] {
                if boxes[j][lo] > boxes[i][hi] {
                    break;
                }
                tests += 1;
                if tests > MAX_OVERLAP_TESTS {
                    return Err(Error::Budget(format!(
                        "path is too dense to tessellate: more than {MAX_OVERLAP_TESTS} bounding \
                         box comparisons"
                    )));
                }
                let overlaps = boxes[j][other_lo] <= boxes[i][other_hi]
                    && boxes[i][other_lo] <= boxes[j][other_hi];
                if overlaps && i.abs_diff(j) != 1 {
                    pairs += 1;
                    if pairs > MAX_CROSSING_PAIRS {
                        return Err(Error::Budget(format!(
                            "path has more than {MAX_CROSSING_PAIRS} overlapping segment pairs \
                             (too many possible self-intersections to fill)"
                        )));
                    }
                }
            }
        }
        Ok(())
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
    limits: MeshLimits,
    /// Đã có tam giác bị từ chối vì quá `max_indices`.
    indices_overflowed: bool,
}

/// Giới hạn kích thước một lưới: đỉnh VÀ chỉ số.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
struct MeshLimits {
    max_vertices: usize,
    max_indices: usize,
}

#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
impl MeshLimits {
    const DEFAULT: Self = Self {
        max_vertices: MAX_MESH_VERTICES,
        max_indices: MAX_MESH_INDICES,
    };

    fn collector(self) -> Collector {
        Collector {
            mesh: Mesh::default(),
            limits: self,
            indices_overflowed: false,
        }
    }
}

impl Collector {
    fn push(&mut self, position: [f32; 2]) -> Result<lyon::VertexId, lyon::GeometryBuilderError> {
        if self.mesh.positions.len() >= self.limits.max_vertices {
            return Err(lyon::GeometryBuilderError::TooManyVertices);
        }
        let id = lyon::VertexId::from_usize(self.mesh.positions.len());
        self.mesh.positions.push(position);
        Ok(id)
    }
}

impl GeometryBuilder for Collector {
    fn add_triangle(&mut self, a: lyon::VertexId, b: lyon::VertexId, c: lyon::VertexId) {
        // `add_triangle` không trả lỗi: ghi cờ và bỏ tam giác, `finish` đổi cờ thành `Err(Budget)`.
        if self.mesh.indices.len().saturating_add(3) > self.limits.max_indices {
            self.indices_overflowed = true;
            return;
        }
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
    if !tolerance.is_finite() || !(MIN_TOLERANCE..=MAX_TOLERANCE).contains(&tolerance) {
        return Err(Error::InvalidPath(format!(
            "tolerance {tolerance} px must be finite and within [{MIN_TOLERANCE}, {MAX_TOLERANCE}]"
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
    /// Lưới tô của path ở `scale` (dp → pixel) với `tolerance` pixel; tối đa `MAX_MESH_VERTICES` đỉnh
    /// và `MAX_MESH_INDICES` chỉ số.
    pub(crate) fn fill_mesh(
        &self,
        rule: FillRule,
        scale: f32,
        tolerance: f32,
    ) -> Result<Mesh, Error> {
        self.fill_mesh_limited(rule, scale, tolerance, MeshLimits::DEFAULT)
    }

    fn fill_mesh_limited(
        &self,
        rule: FillRule,
        scale: f32,
        tolerance: f32,
        limits: MeshLimits,
    ) -> Result<Mesh, Error> {
        check_scale_and_tolerance(scale, tolerance)?;
        let rule = match rule {
            FillRule::NonZero => lyon::path::FillRule::NonZero,
            FillRule::EvenOdd => lyon::path::FillRule::EvenOdd,
        };
        let options = lyon::FillOptions::tolerance(tolerance).with_fill_rule(rule);
        let prepared = self.prepare(scale, tolerance)?;
        prepared.check_work(tolerance, 0)?;
        prepared.check_crossings()?;
        let mut out = limits.collector();
        lyon::FillTessellator::new()
            .tessellate_path(&prepared.path, &options, &mut out)
            .map_err(map_tessellation_error)?;
        out.finish()
    }

    /// Lưới nét của path ở `scale` với `tolerance` pixel; độ rộng nét cũng nhân `scale` và, sau khi
    /// nhân, phải hữu hạn và không vượt `MAX_PIXEL_COORD`.
    pub(crate) fn stroke_mesh(
        &self,
        style: &StrokeStyle,
        scale: f32,
        tolerance: f32,
    ) -> Result<Mesh, Error> {
        self.stroke_mesh_limited(style, scale, tolerance, MeshLimits::DEFAULT)
    }

    fn stroke_mesh_limited(
        &self,
        style: &StrokeStyle,
        scale: f32,
        tolerance: f32,
        limits: MeshLimits,
    ) -> Result<Mesh, Error> {
        check_scale_and_tolerance(scale, tolerance)?;
        // Các trường công khai có thể bị sửa sau `new`: kiểm lại như `new`.
        let checked = StrokeStyle::new(style.width)?.with_miter_limit(style.miter_limit)?;
        let width = checked.width * scale;
        if !width.is_finite() || width <= 0.0 || width > MAX_PIXEL_COORD {
            return Err(Error::InvalidPath(format!(
                "stroke width {} at scale {scale} is {width} pixels, outside (0, {MAX_PIXEL_COORD}]",
                checked.width
            )));
        }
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
            .with_line_width(width)
            .with_line_join(join)
            .with_line_cap(cap)
            .with_miter_limit(checked.miter_limit);
        let prepared = self.prepare(scale, tolerance)?;
        prepared.check_work(
            tolerance,
            stroke_extra_steps(&prepared, style, width, tolerance),
        )?;
        let mut out = limits.collector();
        lyon::StrokeTessellator::new()
            .tessellate_path(&prepared.path, &options, &mut out)
            .map_err(map_tessellation_error)?;
        out.finish()
    }
}

/// Chi phí thêm của nét ngoài việc làm phẳng: mỗi nối tròn (tại mỗi bước làm phẳng) và mỗi đầu tròn
/// sinh một cung xấp xỉ `ceil(sqrt(bán kính / tolerance))` đoạn.
#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
fn stroke_extra_steps(prepared: &Prepared, style: &StrokeStyle, width: f32, tolerance: f32) -> u64 {
    let arc = flatten_steps(f64::from(width) / 2.0, f64::from(tolerance));
    let joins = if style.join == LineJoin::Round {
        prepared.steps.saturating_mul(arc)
    } else {
        0
    };
    let caps = if style.cap == LineCap::Round {
        prepared.subpaths.saturating_mul(2).saturating_mul(arc)
    } else {
        0
    };
    joins.saturating_add(caps)
}

#[cfg_attr(not(test), allow(dead_code))] // renderer dùng ở bước GPU của E5.4
impl Collector {
    /// Lưới kết quả, hoặc `Err(Budget)` nếu có tam giác bị bỏ vì quá giới hạn chỉ số.
    fn finish(self) -> Result<Mesh, Error> {
        if self.indices_overflowed {
            return Err(Error::Budget(
                "path tessellation exceeds the index limit".into(),
            ));
        }
        Ok(self.mesh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    fn vertex_cap(max_vertices: usize) -> MeshLimits {
        MeshLimits {
            max_vertices,
            max_indices: usize::MAX,
        }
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
            .chunks(3)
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
            path.fill_mesh_limited(FillRule::NonZero, 1.0, 0.01, vertex_cap(10)),
            Err(Error::Budget(_))
        ));
        let style = StrokeStyle::new(2.0).expect("style");
        assert!(matches!(
            path.stroke_mesh_limited(&style, 1.0, 0.01, vertex_cap(10)),
            Err(Error::Budget(_))
        ));
        assert!(
            path.fill_mesh_limited(FillRule::NonZero, 1.0, 0.5, vertex_cap(10_000))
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

    fn big_curve() -> Path {
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .cubic_to(pt(0.0, -500.0), pt(1000.0, -500.0), pt(1000.0, 0.0))
            .close();
        b.finish().expect("path")
    }

    #[test]
    fn index_cap_is_enforced_separately_from_the_vertex_cap() {
        let path = big_curve();
        let only_indices = MeshLimits {
            max_vertices: usize::MAX,
            max_indices: 6,
        };
        assert!(matches!(
            path.fill_mesh_limited(FillRule::NonZero, 1.0, 0.05, only_indices),
            Err(Error::Budget(_))
        ));
        let style = StrokeStyle::new(2.0).expect("style");
        assert!(matches!(
            path.stroke_mesh_limited(&style, 1.0, 0.05, only_indices),
            Err(Error::Budget(_))
        ));
        // Đủ chỗ cho chỉ số thì qua; số chỉ số luôn là bội số của 3 và không vượt giới hạn.
        let roomy = MeshLimits {
            max_vertices: usize::MAX,
            max_indices: 1 << 20,
        };
        let mesh = path
            .fill_mesh_limited(FillRule::NonZero, 1.0, 0.05, roomy)
            .expect("mesh");
        assert_eq!(mesh.indices.len() % 3, 0);
        assert!(mesh.indices.len() <= roomy.max_indices);
        assert!(
            mesh.indices
                .iter()
                .all(|i| (*i as usize) < mesh.positions.len())
        );
    }

    #[test]
    fn default_limits_bound_memory_to_32_mib() {
        let bytes = MAX_MESH_VERTICES * 8 + MAX_MESH_INDICES * 4;
        assert_eq!(bytes, 32 << 20);
    }

    #[test]
    fn scale_overflowing_a_valid_dp_coordinate_is_an_error() {
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0)).line_to(pt(MAX_PATH_COORD, 1.0));
        let path = b.finish().expect("valid in dp");
        // 1e6 dp * 1e30 tràn thành vô cực; 1e6 * 20 vượt MAX_PIXEL_COORD; 1e6 * 10 đúng bằng giới hạn.
        for scale in [1.0e30, 3.0e38, 20.0] {
            assert!(
                matches!(
                    path.fill_mesh(FillRule::NonZero, scale, 0.1),
                    Err(Error::InvalidPath(_))
                ),
                "fill at scale {scale}"
            );
            let style = StrokeStyle::new(1.0 / scale.max(1.0)).expect("style");
            assert!(
                matches!(
                    path.stroke_mesh(&style, scale, 0.1),
                    Err(Error::InvalidPath(_))
                ),
                "stroke at scale {scale}"
            );
        }
        let style = StrokeStyle::new(1.0).expect("style");
        assert!(path.stroke_mesh(&style, 10.0, MAX_TOLERANCE).is_ok());
    }

    #[test]
    fn stroke_width_is_checked_after_scaling() {
        let path = line(pt(0.0, 0.0), pt(10.0, 0.0));
        let width = StrokeStyle::new(1.0e6).expect("a huge width is fine in dp");
        // Sau scale vượt giới hạn: lỗi, không phải lưới khổng lồ hay NaN.
        assert!(matches!(
            path.stroke_mesh(&width, 100.0, 1.0),
            Err(Error::InvalidPath(_))
        ));
        assert!(matches!(
            path.stroke_mesh(&StrokeStyle::new(1.0e30).expect("style"), 1.0, 1.0),
            Err(Error::InvalidPath(_))
        ));
        // Nhân với scale nhỏ khiến rộng nét về 0 (underflow): từ chối thay vì vẽ nét rộng 0.
        let tiny = StrokeStyle::new(1.0e-30).expect("style");
        assert!(path.stroke_mesh(&tiny, 1.0e-30, 0.1).is_err());
    }

    #[test]
    fn segment_cap_counts_the_implicit_move_after_close() {
        // Mỗi cặp (line_to, close) sau close đầu tiên thêm 3 đoạn (move ngầm, line, close). Thử vài
        // số `move_to` đầu để một lần cặp này rơi đúng vào chỗ còn MAX - 1 (trước đây vượt cap 1 đoạn).
        for prefix in 1..=3 {
            let mut b = PathBuilder::new();
            for _ in 0..prefix {
                b.move_to(pt(0.0, 0.0));
            }
            let mut i = 0.0;
            while b.error.is_none() {
                i += 1.0;
                b.line_to(pt(i, 1.0)).close();
                assert!(
                    b.segments.len() <= MAX_PATH_SEGMENTS,
                    "prefix {prefix}: {} segments",
                    b.segments.len()
                );
            }
            assert!(b.finish().is_err());
            assert!(b.segments.len() <= MAX_PATH_SEGMENTS);
        }
    }

    #[test]
    fn segment_cap_is_exact_with_implicit_moves() {
        // move(1) + [line, close](2) lặp, rồi [move ngầm, line](2) ... luôn đúng MAX khi vừa khít.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0));
        b.line_to(pt(1.0, 0.0)).close(); // 3 đoạn
        while b.segments.len() + 3 <= MAX_PATH_SEGMENTS {
            b.line_to(pt(2.0, 1.0)).close(); // +3 (move ngầm, line, close)
        }
        assert!(b.error.is_none());
        let remaining = MAX_PATH_SEGMENTS - b.segments.len();
        // Một đoạn vẽ sau close cần 2 chỗ (move ngầm + line): thiếu chỗ thì lỗi, không vượt cap.
        if remaining < 2 {
            b.line_to(pt(3.0, 3.0));
            assert!(b.error.is_some());
        } else {
            b.line_to(pt(3.0, 3.0));
            assert!(b.error.is_none());
        }
        assert!(b.segments.len() <= MAX_PATH_SEGMENTS);
    }

    #[test]
    fn move_to_and_close_respect_the_segment_cap_too() {
        let mut b = PathBuilder::new();
        for i in 0..MAX_PATH_SEGMENTS {
            b.move_to(pt(i as f32, 0.0));
        }
        assert!(b.error.is_none());
        b.move_to(pt(0.0, 0.0));
        assert!(b.error.is_some());
        assert_eq!(b.segments.len(), MAX_PATH_SEGMENTS);
        let mut c = PathBuilder::new();
        c.move_to(pt(0.0, 0.0));
        for i in 0..MAX_PATH_SEGMENTS - 2 {
            c.line_to(pt(i as f32 + 1.0, 1.0));
        }
        assert_eq!(c.segments.len(), MAX_PATH_SEGMENTS - 1);
        c.close();
        assert!(c.error.is_none());
        assert_eq!(c.segments.len(), MAX_PATH_SEGMENTS);
        c.close(); // đã đóng: bỏ qua, không lỗi, không thêm
        assert_eq!(c.segments.len(), MAX_PATH_SEGMENTS);
    }

    // ---- Chặn chi phí tính toán (review E5.4): tolerance và đầu vào của lyon ----

    #[test]
    fn tolerance_has_a_lower_and_an_upper_bound() {
        let path = simple_square();
        let style = StrokeStyle::new(1.0).expect("style");
        let below = MIN_TOLERANCE / 2.0;
        let above = MAX_TOLERANCE * 2.0;
        for bad in [below, above, 1.0e-30, 1.0e30, f32::MIN_POSITIVE] {
            assert!(
                matches!(
                    path.fill_mesh(FillRule::NonZero, 1.0, bad),
                    Err(Error::InvalidPath(_))
                ),
                "fill tolerance {bad}"
            );
            assert!(
                matches!(
                    path.stroke_mesh(&style, 1.0, bad),
                    Err(Error::InvalidPath(_))
                ),
                "stroke tolerance {bad}"
            );
        }
        // Đúng biên thì hợp lệ.
        for ok in [MIN_TOLERANCE, MAX_TOLERANCE] {
            assert!(path.fill_mesh(FillRule::NonZero, 1.0, ok).is_ok(), "{ok}");
            assert!(path.stroke_mesh(&style, 1.0, ok).is_ok(), "{ok}");
        }
    }

    #[test]
    fn tolerance_below_the_path_resolution_is_rejected() {
        // Path rộng 2e6 pixel (kể cả điểm điều khiển): tolerance 0.01 nhỏ hơn mức f32 phân giải
        // (2e6 * 2^-20 ~ 1.9).
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .cubic_to(pt(3.0e5, 1.0e6), pt(7.0e5, -1.0e6), pt(1.0e6, 0.0));
        let path = b.finish().expect("path");
        assert!(matches!(
            path.fill_mesh(FillRule::NonZero, 1.0, MIN_TOLERANCE),
            Err(Error::InvalidPath(_))
        ));
        // Cùng path ở tolerance đúng bằng mức phân giải thì qua kiểm này.
        let floor = resolution_floor(&path, 1.0);
        assert!(floor > 1.0, "{floor}");
        assert!(path.fill_mesh(FillRule::NonZero, 1.0, floor).is_ok());
        // Dưới mức đó một chút thì bị từ chối.
        assert!(path.fill_mesh(FillRule::NonZero, 1.0, floor * 0.9).is_err());
    }

    /// Tolerance nhỏ nhất (cộng 1%) mà kích thước của `path` ở `scale` cho phép.
    fn resolution_floor(path: &Path, scale: f32) -> f32 {
        let extent = path.prepare(scale, 1.0).expect("prepared").extent;
        (extent * MIN_RELATIVE_TOLERANCE * 1.01).max(f64::from(MIN_TOLERANCE)) as f32
    }

    /// Path gồm `count` đường cong bậc 3, mỗi đường rộng `size` pixel (scale 1).
    fn many_curves(count: usize, size: f32) -> Path {
        let mut b = PathBuilder::new();
        for i in 0..count {
            let x = (i % 100) as f32 * size * 0.5;
            let y = (i / 100) as f32 * size * 0.5;
            b.move_to(pt(x, y)).cubic_to(
                pt(x + size, y + size),
                pt(x - size * 0.5, y + size),
                pt(x + size, y),
            );
        }
        b.finish().expect("path")
    }

    #[test]
    fn work_estimate_over_the_budget_is_rejected_before_calling_lyon() {
        // 50.000 đường cong 200 px ở tolerance 0.1: ~4 triệu bước làm phẳng, vượt ngân sách.
        let path = many_curves(MAX_PATH_SEGMENTS / 2, 200.0);
        let tolerance = resolution_floor(&path, 1.0).max(0.1);
        let started = std::time::Instant::now();
        let result = path.fill_mesh(FillRule::NonZero, 1.0, tolerance);
        assert!(matches!(result, Err(Error::Budget(_))), "{result:?}");
        // Bị từ chối bằng ước lượng, không phải bằng việc chạy lyon đến khi hết đỉnh.
        assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
        let style = StrokeStyle::new(2.0).expect("style");
        assert!(matches!(
            path.stroke_mesh(&style, 1.0, tolerance),
            Err(Error::Budget(_))
        ));
    }

    #[test]
    fn round_joins_and_caps_add_to_the_work_estimate() {
        // Đường gấp khúc ngắn nhưng nét rất rộng và nối/đầu tròn ở tolerance nhỏ nhất: mỗi nối là
        // một cung hàng nghìn đoạn. Nối vát thì rẻ.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0));
        for i in 1..=2000 {
            b.line_to(pt(i as f32 * 2.0, if i % 2 == 0 { 0.0 } else { 3.0 }));
        }
        let path = b.finish().expect("path");
        let wide = StrokeStyle::new(2.0e5).expect("style");
        let round = wide.with_join(LineJoin::Round).with_cap(LineCap::Round);
        assert!(matches!(
            path.stroke_mesh(&round, 1.0, MIN_TOLERANCE),
            Err(Error::Budget(_))
        ));
        let bevel = wide.with_join(LineJoin::Bevel).with_cap(LineCap::Butt);
        assert!(path.stroke_mesh(&bevel, 1.0, MIN_TOLERANCE).is_ok());
    }

    /// Đo một lần tessellation: in thời gian, đỉnh, chỉ số, và trả kết quả. Chỉ khẳng định rằng kết
    /// quả là `Ok` hoặc lỗi có kiểu (không panic) và kết thúc trong 30 giây (chặn treo; số đo thật
    /// nằm ở đầu ra và được ghi vào mô tả PR).
    fn measured(label: &str, run: impl FnOnce() -> Result<Mesh, Error>) -> Result<Mesh, Error> {
        let started = std::time::Instant::now();
        let result = run();
        let elapsed = started.elapsed();
        match &result {
            Ok(mesh) => eprintln!(
                "stress {label}: {elapsed:?}, {} vertices, {} indices",
                mesh.positions.len(),
                mesh.indices.len()
            ),
            Err(error) => eprintln!("stress {label}: {elapsed:?}, error {error}"),
        }
        assert!(elapsed.as_secs() < 30, "{label} took {elapsed:?}");
        assert!(
            matches!(
                result,
                Ok(_) | Err(Error::Budget(_)) | Err(Error::InvalidPath(_))
            ),
            "{label}: {result:?}"
        );
        result
    }

    #[test]
    fn stress_one_very_long_curve() {
        // Một đường cong 1e6 px (giới hạn dp) ở tolerance nhỏ nhất mà kích thước cho phép.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .cubic_to(pt(3.0e5, 1.0e6), pt(7.0e5, -1.0e6), pt(1.0e6, 0.0))
            .close();
        let path = b.finish().expect("path");
        let floor = resolution_floor(&path, 1.0);
        let fill = measured("long curve fill", || {
            path.fill_mesh(FillRule::NonZero, 1.0, floor)
        })
        .expect("within budget");
        let style = StrokeStyle::new(8.0)
            .expect("style")
            .with_join(LineJoin::Round)
            .with_cap(LineCap::Round);
        let stroke = measured("long curve stroke", || path.stroke_mesh(&style, 1.0, floor))
            .expect("within budget");
        // Ước lượng là cận trên của số đỉnh thật (mỗi bước cho tối đa vài đỉnh): kiểm hệ số.
        let prepared = path.prepare(1.0, floor).expect("prepared");
        eprintln!(
            "stress long curve: estimate {} steps, fill {} vertices, stroke {} vertices",
            prepared.steps,
            fill.positions.len(),
            stroke.positions.len()
        );
        assert!(
            (fill.positions.len() as u64) <= prepared.steps * 4,
            "estimate too low"
        );
    }

    #[test]
    fn stress_many_curves_at_the_smallest_tolerance() {
        // Càng nhiều đường cong, mỗi cái 100 px, ở tolerance nhỏ nhất, càng gần ngân sách.
        let path = many_curves(5_000, 100.0);
        let prepared = path.prepare(1.0, MIN_TOLERANCE).expect("prepared");
        eprintln!("stress many curves: estimate {} steps", prepared.steps);
        let fill = measured("5000 curves fill", || {
            path.fill_mesh(FillRule::NonZero, 1.0, MIN_TOLERANCE)
        });
        if let Ok(mesh) = &fill {
            assert!((mesh.positions.len() as u64) <= prepared.steps * 4);
        }
        let style = StrokeStyle::new(3.0).expect("style");
        let _ = measured("5000 curves stroke", || {
            path.stroke_mesh(&style, 1.0, MIN_TOLERANCE)
        });
    }

    /// Đa giác sao `{n/k}`: mọi cạnh cắt nhiều cạnh khác (tự cắt dày đặc), trường hợp xấu của quét cạnh.
    fn star(points: usize, skip: usize, radius: f32) -> Path {
        let mut b = PathBuilder::new();
        for i in 0..points {
            let angle = (i * skip % points) as f32 / points as f32 * std::f32::consts::TAU;
            let p = pt(radius + radius * angle.cos(), radius + radius * angle.sin());
            if i == 0 {
                b.move_to(p);
            } else {
                b.line_to(p);
            }
        }
        b.close();
        b.finish().expect("path")
    }

    #[test]
    fn stress_dense_self_intersections() {
        for (points, skip) in [
            (101, 50),
            (301, 150),
            (601, 300),
            (1_001, 500),
            (10_001, 5_000),
            (MAX_PATH_SEGMENTS - 2, 49_999),
        ] {
            let path = star(points, skip, 2_000.0);
            for rule in [FillRule::NonZero, FillRule::EvenOdd] {
                let _ = measured(&format!("star {points}/{skip} fill {rule:?}"), || {
                    path.fill_mesh(rule, 1.0, 0.1)
                });
            }
            let style = StrokeStyle::new(2.0).expect("style");
            let _ = measured(&format!("star {points}/{skip} stroke"), || {
                path.stroke_mesh(&style, 1.0, 0.1)
            });
        }
    }

    #[test]
    fn stress_finish_on_a_maximum_size_path() {
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0));
        for i in 1..MAX_PATH_SEGMENTS {
            b.line_to(pt((i % 1000) as f32, (i / 1000) as f32));
        }
        let rounds = 20;
        let started = std::time::Instant::now();
        for _ in 0..rounds {
            b.finish().expect("path");
        }
        eprintln!(
            "stress finish: {} segments, {:?} per finish() (average of {rounds})",
            MAX_PATH_SEGMENTS,
            started.elapsed() / rounds
        );

        // Trường hợp xấu nhất của kiểm tra điểm trùng: mọi điểm trùng nhau trừ điểm cuối, nên phải
        // duyệt hết 100.000 đoạn (đường này vẫn hợp lệ).
        let mut b = PathBuilder::new();
        b.move_to(pt(5.0, 5.0));
        for _ in 1..MAX_PATH_SEGMENTS - 1 {
            b.line_to(pt(5.0, 5.0));
        }
        b.line_to(pt(6.0, 5.0));
        let started = std::time::Instant::now();
        for _ in 0..rounds {
            b.finish().expect("path");
        }
        eprintln!(
            "stress finish (full scan): {:?} per finish() (average of {rounds})",
            started.elapsed() / rounds
        );
    }

    #[test]
    fn stress_large_legitimate_paths_are_not_rejected() {
        // Vòng tròn 99.998 đoạn thẳng (gần giới hạn số đoạn): không tự cắt, phải tô và nét được.
        let n = MAX_PATH_SEGMENTS - 2;
        let mut b = PathBuilder::new();
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let p = pt(1000.0 + 1000.0 * a.cos(), 1000.0 + 1000.0 * a.sin());
            if i == 0 {
                b.move_to(p);
            } else {
                b.line_to(p);
            }
        }
        b.close();
        let circle = b.finish().expect("path");
        let fill = measured("circle 99998 fill", || {
            circle.fill_mesh(FillRule::NonZero, 1.0, 0.1)
        })
        .expect("a smooth outline is not self-intersecting");
        assert!(fill.positions.len() >= n);
        let style = StrokeStyle::new(2.0).expect("style");
        measured("circle 99998 stroke", || {
            circle.stroke_mesh(&style, 1.0, 0.1)
        })
        .expect("stroke");

        // 3.000 hình chữ nhật rời nhau (12.000 đoạn) và 3.000 đường cong rời nhau.
        let mut b = PathBuilder::new();
        for i in 0..3000 {
            let x = (i % 60) as f32 * 30.0;
            let y = (i / 60) as f32 * 30.0;
            b.move_to(pt(x, y))
                .line_to(pt(x + 20.0, y))
                .line_to(pt(x + 20.0, y + 20.0))
                .line_to(pt(x, y + 20.0))
                .close();
        }
        let squares = b.finish().expect("path");
        measured("3000 squares fill", || {
            squares.fill_mesh(FillRule::NonZero, 1.0, 0.1)
        })
        .expect("disjoint shapes are cheap");
        let mut b = PathBuilder::new();
        for i in 0..3000 {
            let x = (i % 60) as f32 * 40.0;
            let y = (i / 60) as f32 * 40.0;
            b.move_to(pt(x, y + 20.0))
                .cubic_to(
                    pt(x + 10.0, y),
                    pt(x + 20.0, y + 40.0),
                    pt(x + 30.0, y + 20.0),
                )
                .close();
        }
        let curves = b.finish().expect("path");
        measured("3000 disjoint curves fill (smallest tolerance)", || {
            curves.fill_mesh(FillRule::NonZero, 1.0, MIN_TOLERANCE)
        })
        .expect("disjoint curves are accepted");
    }
}
