//! Path 2D, phần thuần CPU: dựng path có kiểm tra và tessellation bằng `lyon_tessellation`. Bộ vẽ (`gpu/path.rs`)
//! giữ lưới qua khung và vẽ path của `Primitive::Path` (WP-PATH b3).
//!
//! Kiểu của `lyon` được giấu hoàn toàn sau [`Path`]; API công khai chỉ có kiểu của Macon. Path dùng
//! đơn vị dp. Tessellation là bước của renderer: nhận `scale` (dp → pixel vật lý, đổi một lần ở đây)
//! và `tolerance` tính theo **pixel vật lý**; kết quả là lưới tam giác ở pixel vật lý. Tolerance chỉ
//! điều khiển độ mịn của đường cong, **không phải** khử răng cưa (đó là việc của MSAA, `Msaa::X4`).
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
//!
//! Từ WP-PATH b2 có thêm mô hình công (mục 3.5 của WP-PATH, đơn vị ≈ 1 ns bản release trên home1): công
//! của một path không vượt `U_PATH` (16.000.000), số cặp xa khi tô không vượt `MAX_CROSSING_PAIRS` (4.096), vượt thì
//! `Error::Budget`. Path tô có từ hai đa giác lồi trở lên được tách thành các phần có vùng trong rời nhau, tô riêng
//! (`Prepared::check_parts`, issue #474, #476); path tô khác chỉ tách khi vượt một trong hai trần đó (issue #462), và khi
//! đó đỉnh chữ T được chèn vào cạnh bên kia (`tees`, issue #482). Path
//! không vừa trần theo cách nào mới là lỗi. Trước khi tô, đỉnh của các đường con chỉ lệch nhau vì làm tròn `f32` được hàn
//! làm một (`Path::weld`). Mỗi `Path` có số nhận dạng riêng (cache của renderer dùng làm khoá) và hộp bao điểm điều khiển
//! tính sẵn khi dựng.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use lyon_tessellation as lyon;
use lyon_tessellation::geometry_builder::{
    FillGeometryBuilder, GeometryBuilder, StrokeGeometryBuilder,
};
use lyon_tessellation::math::point;
use lyon_tessellation::path::PathEvent;
use lyon_tessellation::path::iterator::PathIterator;

use crate::error::Error;
use crate::geometry::Point;

mod dash;
mod tees;

pub use dash::Dash;

/// Số đoạn tối đa của một path (đề xuất ban đầu, chưa đo).
pub const MAX_PATH_SEGMENTS: usize = 100_000;
/// Độ lớn tối đa của một toạ độ (dp); lớn hơn bị từ chối để tessellation không bùng nổ.
pub const MAX_PATH_COORD: f32 = 1.0e6;
/// Độ lớn tối đa của một toạ độ SAU khi nhân `scale` (pixel vật lý), và của độ rộng nét sau `scale`.
/// Chặn tràn `f32`/vô cực do `scale` lớn mà kiểm tra ở dp không bắt được (`1e6 dp * 1e30`).
pub(crate) const MAX_PIXEL_COORD: f32 = 1.0e7;
/// Số bước mỗi pixel của lưới mà dịch pixel bị làm tròn về: `1/256` px, đúng lưới snap đỉnh của rasterizer đã đo
/// (WP-PATH b0, llvmpipe: `b = 8`).
pub(crate) const OFFSET_STEPS_PER_PX: f64 = 256.0;

/// Dịch pixel mà bộ vẽ cộng vào đỉnh của lưới trong cache cho `offset` (dp) của `PathPrimitive` ở `scale`: `offset ×
/// scale` tính bằng `f64`, làm tròn về lưới [`OFFSET_STEPS_PER_PX`]. Lưới tô trong cache đã lọc tam giác lật và tô lại
/// biên theo snap ở dịch 0 (I-P8, [`refill_outline`]); dịch theo nút snap dời nguyên khối lưới đã snap (trừ đỉnh đúng điểm
/// giữa hai nút), nên lưới không có nút bị phủ hai lần thì không chồng ở mọi độ dịch. Dịch lẻ thì không giữ được điều đó.
/// Hình lệch tối đa `1/512` px so với dịch chính xác. Không hữu hạn thì kết quả không hữu hạn (bên gọi coi là path lỗi).
pub(crate) fn offset_pixels(offset: Point, scale: f32) -> [f64; 2] {
    let scale = f64::from(scale);
    [offset.x, offset.y]
        .map(|v| (f64::from(v) * scale * OFFSET_STEPS_PER_PX).round() / OFFSET_STEPS_PER_PX)
}

/// Số đỉnh tối đa của một lưới tessellation (đề xuất ban đầu, chưa đo); vượt thì `Error::Budget`.
pub(crate) const MAX_MESH_VERTICES: usize = 1 << 20;
/// Số chỉ số tối đa của một lưới (6 chỉ số mỗi đỉnh: dư cho tô và nét thông thường). Bộ nhớ tối đa của
/// một lưới = đỉnh 8 B + chỉ số 4 B = 32 MiB, kiểm cả hai, không chỉ đỉnh.
pub(crate) const MAX_MESH_INDICES: usize = 6 * MAX_MESH_VERTICES;

/// Tolerance nhỏ nhất (pixel vật lý) mà tessellation chấp nhận: nhỏ hơn thế không thấy được và chỉ
/// làm bùng nổ số đỉnh.
pub(crate) const MIN_TOLERANCE: f32 = 0.01;
/// Tolerance lớn nhất (pixel vật lý): lớn hơn thế đường cong thành đa giác thô, không còn là "độ mịn".
pub(crate) const MAX_TOLERANCE: f32 = 10.0;
/// Tolerance tối thiểu theo kích thước path: `tolerance >= MIN_RELATIVE_TOLERANCE * kích thước`
/// (2^-20, gần bằng độ phân giải tương đối của `f32` là 2^-23 nhân dư an toàn).
pub(crate) const MIN_RELATIVE_TOLERANCE: f64 = 1.0 / 1_048_576.0;
/// Số bước làm phẳng ước lượng tối đa của một lần tessellation; vượt thì `Error::Budget` trước khi gọi lyon.
/// 2^18 từ WP-PATH b2 (D-3; b0 đo 47–929 ms trước khi lyon trả lỗi ở trần cũ 2^21).
pub(crate) const MAX_FLATTEN_STEPS: u64 = 1 << 18;

/// Số cặp XA tối đa khi TÔ. Cặp xa là cặp đoạn (cả cạnh đóng) có hộp bao chồng nhau, trừ hai loại: (1) hai đoạn thẳng
/// chỉ gặp nhau ở đầu mút chung (không cắt nhau ở đâu khác); (2) hai đoạn liền nhau của cùng một đường con (kể cả đoạn
/// cuối với đoạn đầu) mà cả hai là đoạn thẳng, hoặc chỉ chung đúng một đầu mút. Quét cạnh của lyon tốn thời gian theo số
/// giao điểm, không theo số đoạn; trần này chặn số cặp **có thể** cắt nhau ngoài các chỗ nối, nhưng **không** là cận
/// trên số giao điểm lyon phải xử lý: một cặp Bézier cắt nhau tới 9 lần, và cặp loại (2) vẫn có thể cắt nhau ở lòng
/// (Bézier kề nhau, đoạn gập ngược). Mỗi chỗ nối miễn nhiều nhất một cặp, nên số cặp loại (2) không quá số đoạn (không
/// tăng theo bình phương); công của chúng chỉ nằm trong các hạng theo đoạn và theo bước của mô hình công (chưa đo riêng
/// nhóm đoạn kề cắt nhau). Mọi cặp chung đầu mút khác là cặp xa: đường cong với dây cung của nó (chung cả hai đầu mút),
/// quạt đường cong cùng xuất phát từ một đỉnh, cạnh thẳng chồng khít ở hai đường con (b2 fix2; trước đó mọi cặp chung
/// đầu mút đều được miễn). 4.096 từ WP-PATH b2 (D-3; b0: sao 4.004 cặp xa 5,5 ms, 65.340 cặp 236–265 ms). Chuỗi đường
/// cong dài (mọi cặp là loại (2)) bị trần công [`U_PATH`] chặn.
///
/// Path có từ hai đa giác lồi trở lên, không có đỉnh chữ T, thử [`Prepared::check_parts`] trước, không qua phép đếm này
/// (issue #476). Path khác vượt trần này được đếm lại ở [`Prepared::check_parts`] (issue #462): cặp ở hai phần rời nhau, và hai đoạn thẳng
/// chồng hộp bao mà không chạm nhau, không còn tính.
pub(crate) const MAX_CROSSING_PAIRS: u64 = 1 << 12;
/// Số lần so sánh hộp bao tối đa khi đếm cặp chồng nhau (chặn chính phép đếm; b0 đo 7,3 ms ở trần).
pub(crate) const MAX_OVERLAP_TESTS: u64 = 4 << 20;

/// Trần công tessellation của MỘT path, theo đơn vị của mô hình công (WP-PATH mục 7, D-2): 1 đơn vị ≈ 1 ns
/// bản release trên home1. Vượt thì `Error::Budget`.
pub(crate) const U_PATH: u64 = 16_000_000;

/// Trọng số của mô hình công (WP-PATH mục 7, "Chốt ở b0" và D-1). Mọi phép nhân, cộng bão hoà.
pub(crate) mod weights {
    /// Phí nền của mọi lần tessellate (tô hay nét).
    pub(crate) const BASE: u64 = 8_000;
    /// Mỗi đoạn khi tô (đổi toạ độ, sắp xếp).
    pub(crate) const SEGMENT_FILL: u64 = 150;
    /// Mỗi đoạn khi nét.
    pub(crate) const SEGMENT_STROKE: u64 = 100;
    /// Mỗi phép so hộp bao lúc đếm cặp (tô).
    pub(crate) const TEST: u64 = 3;
    /// Mỗi bước làm phẳng ước lượng khi tô (phần lyon).
    pub(crate) const STEP_FILL: u64 = 220;
    /// Mỗi bước làm phẳng ước lượng khi nét (phần lyon, `steps_gốc`).
    pub(crate) const STEP_STROKE: u64 = 100;
    /// Mỗi đơn vị hoạt động quét `A` (tô, phần lyon).
    pub(crate) const ACTIVITY: u64 = 7;
    /// Mỗi bước làm phẳng khi ĐẾM `A` trong kiểm trước (tô). Đo ở b2 (`Prepared::sweep_activity`, release, home1):
    /// 35–152 ns mỗi bước ước lượng, lớn nhất ở vòng 99.998 đoạn (sắp xếp `n log n`), nên chốt 170.
    pub(crate) const ACTIVITY_COUNT: u64 = 170;
    /// Mỗi cặp xa (tô, phần lyon); cộng thêm `⌊far²/16⌋`.
    pub(crate) const FAR_PAIR: u64 = 1_300;
    /// Mỗi bước thêm của nối/đầu tròn (nét, `steps_thêm`).
    pub(crate) const EXTRA_STEP: u64 = 30;
    /// Mỗi đường con khi tách path tô ([`super::Prepared::split`]), gồm cả lưới của phần lồi.
    pub(crate) const CONTOUR: u64 = 1_200;
    /// Phí nền của mỗi phần phải qua lyon sau khi tách (dựng path, một lượt lyon, ghép lưới).
    pub(crate) const PART: u64 = 1_500;
    /// Mỗi đoạn khi hàn đỉnh ([`super::Path::weld`]): tra và ghi bảng băm. Ước lượng, CHƯA đo. Mỗi đỉnh gốc phải xét tính thêm
    /// [`TEST`].
    pub(crate) const WELD: u64 = 100;
    /// Mỗi đỉnh chữ T chèn vào một cạnh ([`super::tees`]): ghi, sắp xếp, thêm một tam giác. Ước lượng: đo thô
    /// (`measure_tees`, release, home2) ra khoảng 113 ns, tức 50 là thấp; nhưng [`CONTOUR`] của cùng tường đo được khoảng 250 ns,
    /// nên tổng công của tường vẫn tính dư. Chốt lại cả hai khi đo trên home1.
    pub(crate) const TEE: u64 = 50;
    /// Mỗi bước làm phẳng khi đo độ dài cung để cắt nét đứt (ước lượng, chưa đo).
    pub(crate) const DASH_STEP: u64 = 60;
    /// Mỗi nét của nét đứt: tìm hai đầu, cắt đường cong, một đường con nữa cho lyon (ước lượng, chưa đo).
    pub(crate) const DASH: u64 = 300;
}

/// Số cạnh tối đa của một đường con toàn đoạn thẳng mà phép tìm đường phân cách còn thử ([`separated`]).
const MAX_SEPARATION_EDGES: usize = 16;
/// Phần toàn đoạn thẳng có không quá chừng này cạnh thì lấy `n²` làm cận của hoạt động quét, khỏi đếm.
const SMALL_PART_EDGES: u64 = 16;
/// Khoảng cách (nút snap) từ một đỉnh tới một cạnh mà [`meets_in_a_tee`] còn coi là chạm: snap dời đỉnh và cạnh, mỗi bên
/// không quá `√2 / 2` nút.
const TEE_NODES: i64 = 2;
/// Khoảng hàn hai đỉnh khi tô, tính theo toạ độ lớn nhất của path ([`Path::weld`]): `2^-21`, bằng 4 tới 8 lần khoảng cách
/// hai số `f32` liền nhau ở đó. Đo trên lưới ô tính góc từ tâm: lệch tối đa 2 lần khoảng cách ấy.
const WELD_RELATIVE: f64 = 1.0 / 2_097_152.0;
/// Khoảng hàn lớn nhất (pixel vật lý): nửa nút snap.
const MAX_WELD: f64 = 1.0 / 512.0;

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
        let mut bounds = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for segment in &self.segments {
            let (points, count) = match *segment {
                Segment::MoveTo(a) | Segment::LineTo(a) => ([a; 3], 1),
                Segment::QuadTo(a, b) => ([a, b, b], 2),
                Segment::CubicTo(a, b, c) => ([a, b, c], 3),
                Segment::Close => ([Point::new(0.0, 0.0); 3], 0),
            };
            for p in &points[..count] {
                bounds = [
                    bounds[0].min(p.x),
                    bounds[1].min(p.y),
                    bounds[2].max(p.x),
                    bounds[3].max(p.y),
                ];
            }
        }
        Ok(Path {
            data: Arc::new(PathData {
                id: NEXT_PATH_ID.fetch_add(1, Ordering::Relaxed),
                bounds,
                segments: self.segments.as_slice().into(),
            }),
        })
    }
}

/// Số nhận dạng của path kế tiếp. Không bao giờ cấp lại (`u64` không cạn trong đời một tiến trình).
static NEXT_PATH_ID: AtomicU64 = AtomicU64::new(1);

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
///
/// Bất biến sau khi dựng; `clone` không cấp phát và giữ cùng dữ liệu. Hai path bằng nhau khi có cùng các đoạn.
#[derive(Debug, Clone)]
pub struct Path {
    data: Arc<PathData>,
}

/// Dữ liệu dùng chung của [`Path`]: số nhận dạng (khoá cache của bộ vẽ, WP-PATH 3.1), hộp bao điểm (dp, kể cả điểm
/// điều khiển) và các đoạn.
#[derive(Debug)]
struct PathData {
    id: u64,
    bounds: [f32; 4],
    segments: Box<[Segment]>,
}

impl PartialEq for Path {
    /// Cùng số nhận dạng thì bằng nhau (cùng `finish`, path bất biến); khác thì so các đoạn. Mọi toạ độ hữu hạn
    /// (kiểm ở [`PathBuilder::finish`]) nên không có NaN làm "cùng path mà khác nhau".
    fn eq(&self, other: &Self) -> bool {
        if self.data.id == other.data.id {
            return true;
        }
        #[cfg(test)]
        content_compares::count();
        self.data.segments == other.data.segments
    }
}

/// Bộ đếm chỉ test (WP-PATH 3.12, b6): số lần [`Path::eq`] phải so các đoạn (hai path khác số nhận dạng), theo luồng.
/// Cấu trúc nội bộ, không đo thời gian: test damage dùng nó để chứng minh path giữ nguyên (`clone` của cùng `Path`) không
/// bao giờ bị so nội dung.
#[cfg(test)]
pub(crate) mod content_compares {
    use std::cell::Cell;

    thread_local! {
        static COUNT: Cell<u64> = const { Cell::new(0) };
    }

    /// Một lần so nội dung.
    pub(super) fn count() {
        COUNT.with(|n| n.set(n.get() + 1));
    }

    /// Số lần so nội dung trên luồng này từ lần gọi trước, rồi đặt lại.
    pub(crate) fn take() -> u64 {
        COUNT.with(|n| n.replace(0))
    }
}

impl Path {
    /// Số đoạn (kể cả `move_to` và `close`).
    pub fn segment_count(&self) -> usize {
        self.data.segments.len()
    }

    /// Dựng path của lyon ở pixel vật lý (đổi dp → pixel đúng một lần ở đây). Mọi toạ độ SAU khi nhân
    /// `scale` phải hữu hạn và không vượt `MAX_PIXEL_COORD`, nếu không là `Err` (kiểm ở dp không đủ:
    /// `scale` lớn có thể làm tràn): [`Path::check_pixel_range`] trước, rồi từng điểm lúc đổi. Đồng thời đo
    /// kích thước và ước lượng số bước làm phẳng ở
    /// `tolerance` để [`Prepared::check_work`] chặn chi phí tính toán.
    fn prepare(&self, scale: f32, tolerance: f32) -> Result<Prepared, Error> {
        self.prepare_with_ends(scale, tolerance, None)
    }

    /// Như [`Path::prepare`], cho phép tô: đỉnh gần trùng của các đường con đã hàn ([`Path::weld`]). Kiểm miền toạ độ
    /// TRƯỚC khi hàn: ngoài miền đó khoá ô của phép hàn bão hoà, mọi đỉnh dồn vào một ô và số bước thành `n²`.
    ///
    /// Công hàn chỉ tính vào khung ([`WorkMeter::charge_frame`]), không vào trần [`U_PATH`]: thêm phép hàn không được làm
    /// mất path sát trần mà trước đây tô được.
    fn prepare_fill(
        &self,
        scale: f32,
        tolerance: f32,
        meter: &mut WorkMeter,
    ) -> Result<Prepared, Stop> {
        self.check_pixel_range(scale)?;
        let mut ends = None;
        if self.has_many_contours() {
            meter.charge_frame(weights::WELD.saturating_mul(self.segment_count() as u64))?;
            let mut visited = 0;
            ends = self.weld(scale, &mut visited);
            meter.charge_frame(weights::TEST.saturating_mul(visited))?;
        }
        Ok(self.prepare_with_ends(scale, tolerance, ends)?)
    }

    /// Có từ hai đường con trở lên.
    fn has_many_contours(&self) -> bool {
        let starts = |s: &&Segment| matches!(s, Segment::MoveTo(_));
        self.data.segments.iter().filter(starts).nth(1).is_some()
    }

    /// Đầu mút của mọi đoạn (kể cả `MoveTo`, theo thứ tự trong path) ở pixel vật lý, trong đó đầu mút cách một đầu mút
    /// đứng trước không quá sai số làm tròn `f32` thì lấy đúng toạ độ của đầu mút đó. `None` khi không có gì để hàn.
    ///
    /// Issue #474: đỉnh chung mà mỗi hình tính riêng lệch nhau ở bit cuối, tạo ra cạnh gần trùng khít và khe mảnh cỡ
    /// `1e-5` px. Lượt quét của lyon coi đỉnh cách cạnh dưới nửa tolerance là nằm trên cạnh, xếp sai thứ tự các cạnh đó
    /// và bỏ sót tam giác, có khi cả một hình. Đỉnh trùng đúng từng bit thì không có lỗi này.
    ///
    /// Khoảng hàn là [`WELD_RELATIVE`] lần toạ độ lớn nhất, không quá [`MAX_WELD`]: chỉ nhiễu làm tròn, dưới một nút snap.
    /// Path một đường con không hàn. Cộng số đỉnh gốc đã xét vào `visited`: các đỉnh gốc cách nhau quá `reach` nên mỗi ô có
    /// nhiều nhất 64 đỉnh, miễn là toạ độ đã qua [`Path::check_pixel_range`].
    fn weld(&self, scale: f32, visited: &mut u64) -> Option<Vec<lyon::math::Point>> {
        if !self.has_many_contours() {
            return None;
        }
        let largest = self
            .data
            .bounds
            .iter()
            .fold(0.0, |m: f32, v| m.max(v.abs()));
        let reach = (f64::from(largest) * f64::from(scale) * WELD_RELATIVE).min(MAX_WELD);
        if !(reach.is_finite() && reach > 0.0) {
            return None;
        }
        // Ô rộng 8 lần khoảng hàn: đa số đỉnh chỉ phải tra một ô, và mỗi ô có ít đỉnh gốc (chúng cách nhau quá `reach`).
        let cell = |v: f64| (v / (8.0 * reach)).floor() as i64;
        let mut ends: Vec<lyon::math::Point> = Vec::with_capacity(self.data.segments.len());
        // Mỗi ô là một danh sách móc nối các đỉnh gốc: `newest[ô]` là đỉnh mới nhất, `older[k]` là đỉnh đứng trước `k`.
        let mut newest: HashMap<[i64; 2], usize> = HashMap::with_capacity(self.data.segments.len());
        let mut older: Vec<Option<usize>> = Vec::with_capacity(self.data.segments.len());
        let mut moved = false;
        for segment in self.data.segments.iter() {
            let (Segment::MoveTo(a)
            | Segment::LineTo(a)
            | Segment::QuadTo(_, a)
            | Segment::CubicTo(_, _, a)) = *segment
            else {
                continue;
            };
            let at = point(a.x * scale, a.y * scale);
            let (x, y) = (f64::from(at.x), f64::from(at.y));
            let mut root = None;
            for cx in cell(x - reach)..=cell(x + reach) {
                for cy in cell(y - reach)..=cell(y + reach) {
                    let mut next = newest.get(&[cx, cy]).copied();
                    while let Some(k) = next {
                        *visited += 1;
                        let q = ends[k];
                        if (f64::from(q.x) - x).abs() <= reach
                            && (f64::from(q.y) - y).abs() <= reach
                        {
                            // Đỉnh gốc đứng trước nhất, không phụ thuộc thứ tự tra ô.
                            root = Some(root.map_or(k, |r: usize| r.min(k)));
                        }
                        next = older[k];
                    }
                }
            }
            let k = ends.len();
            if let Some(root) = root {
                moved |= ends[root] != at;
                ends.push(ends[root]);
                older.push(None);
            } else {
                ends.push(at);
                older.push(newest.insert([cell(x), cell(y)], k));
            }
        }
        moved.then_some(ends)
    }

    /// [`Path::prepare`] với đầu mút của các đoạn thay bằng `ends` (pixel vật lý, một điểm mỗi đoạn trừ `Close`).
    fn prepare_with_ends(
        &self,
        scale: f32,
        tolerance: f32,
        ends: Option<Vec<lyon::math::Point>>,
    ) -> Result<Prepared, Error> {
        self.check_pixel_range(scale)?;
        let mut ends = ends.into_iter().flatten();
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
        let mut pieces = Vec::new();
        let mut last = point(0.0, 0.0);
        let mut subpath_start = last;
        let mut drawn = 0u64;
        let mut turns = 0u64;
        // Chỉ số đoạn đầu của mỗi đường con.
        let mut rings = Vec::new();
        for segment in self.data.segments.iter() {
            match *segment {
                Segment::MoveTo(a) => {
                    if open {
                        // Tô đóng ngầm đường con đang mở: cạnh đóng cũng có thể cắt đoạn khác.
                        add_closing_piece(&mut pieces, &mut steps, last, subpath_start);
                        builder.end(false);
                    }
                    rings.push(pieces.len());
                    let at = p(a)?;
                    last = ends.next().unwrap_or(at);
                    subpath_start = last;
                    builder.begin(last);
                    subpaths += 1;
                    open = true;
                }
                Segment::LineTo(a) => {
                    let at = p(a)?;
                    let to = ends.next().unwrap_or(at);
                    builder.line_to(to);
                    steps += 1;
                    drawn += 1;
                    pieces.push(Piece::line(last, to));
                    last = to;
                }
                Segment::QuadTo(c, a) => {
                    let (control, at) = (p(c)?, p(a)?);
                    let to = ends.next().unwrap_or(at);
                    builder.quadratic_bezier_to(control, to);
                    steps += flatten_steps(polygon_length(&[last, control, to]), tolerance);
                    drawn += 1;
                    turns += 1;
                    pieces.push(Piece::curve(&[last, control, to]));
                    last = to;
                }
                Segment::CubicTo(c1, c2, a) => {
                    let (control1, control2, at) = (p(c1)?, p(c2)?, p(a)?);
                    let to = ends.next().unwrap_or(at);
                    builder.cubic_bezier_to(control1, control2, to);
                    steps +=
                        flatten_steps(polygon_length(&[last, control1, control2, to]), tolerance);
                    drawn += 1;
                    turns += 3;
                    pieces.push(Piece::curve(&[last, control1, control2, to]));
                    last = to;
                }
                Segment::Close => {
                    drawn += u64::from(last != subpath_start);
                    add_closing_piece(&mut pieces, &mut steps, last, subpath_start);
                    last = subpath_start;
                    builder.end(true);
                    open = false;
                }
            }
        }
        if open {
            add_closing_piece(&mut pieces, &mut steps, last, subpath_start);
            builder.end(false);
        }
        // Mọi đoạn vẽ đứng sau một `MoveTo` (`PathBuilder` chèn `move_to` ngầm), nên các đoạn của một đường con là đoạn
        // `[rings[k], rings[k + 1])` của `pieces`.
        rings.push(pieces.len());
        for window in rings.windows(2) {
            if window[1] > window[0] {
                let ring = [window[0], window[1] - 1];
                for piece in &mut pieces[window[0]..window[1]] {
                    piece.ring = ring;
                }
            }
        }
        Ok(Prepared {
            path: builder.build(),
            extent: bounds.extent(),
            steps,
            subpaths,
            drawn,
            turns,
            pieces,
        })
    }
}

/// Một đoạn của path sau khi đổi sang pixel vật lý, dùng để đếm giao điểm tiềm năng khi tô. Gồm cả
/// cạnh ĐÓNG của mỗi đường con (tường minh hay ngầm định): tô luôn đóng đường con.
#[derive(Debug, Clone, Copy)]
struct Piece {
    /// Hộp bao `[min_x, min_y, max_x, max_y]` (điểm điều khiển bao cả đường cong Bézier).
    bbox: [f32; 4],
    start: lyon::math::Point,
    end: lyon::math::Point,
    /// Đoạn thẳng (không phải Bézier).
    line: bool,
    /// Chỉ số (trong `Prepared::pieces`) của đoạn đầu và đoạn cuối của đường con chứa đoạn này; các đoạn của một đường
    /// con nằm liền nhau theo thứ tự vẽ, cạnh đóng (nếu có) ở cuối.
    ring: [usize; 2],
}

impl Piece {
    fn line(start: lyon::math::Point, end: lyon::math::Point) -> Self {
        Self {
            bbox: bounding_box(&[start, end]),
            start,
            end,
            line: true,
            ring: [0; 2],
        }
    }

    /// Bézier với `points` là điểm đầu, các điểm điều khiển, điểm cuối.
    fn curve(points: &[lyon::math::Point]) -> Self {
        Self {
            bbox: bounding_box(points),
            start: points[0],
            end: points[points.len() - 1],
            line: false,
            ring: [0; 2],
        }
    }

    /// Hai đoạn chung cả hai đầu mút (so đúng toạ độ pixel `f32`).
    fn shares_both_endpoints(&self, other: &Self) -> bool {
        (self.start == other.start && self.end == other.end)
            || (self.start == other.end && self.end == other.start)
    }

    /// `self` (chỉ số `i`) và `other` (chỉ số `j`) là hai đoạn liền nhau của cùng một đường con, kể cả đoạn cuối với
    /// đoạn đầu (khi tô, đường con luôn khép kín): chúng gặp nhau ở chỗ nối giữa hai đoạn.
    fn adjacent(&self, i: usize, other: &Self, j: usize) -> bool {
        let (lo, hi) = (i.min(j), i.max(j));
        self.ring == other.ring && (hi - lo == 1 || [lo, hi] == self.ring)
    }

    /// Cặp đã đếm (hộp bao chồng nhau, không [`Piece::only_touches`]) được miễn khỏi cặp xa: hai đoạn liền nhau của
    /// một đường con, mà hoặc cả hai là đoạn thẳng, hoặc chỉ chung đúng một đầu mút (chỗ nối của chúng). Mỗi chỗ nối miễn
    /// nhiều nhất một cặp, nên số cặp được miễn không quá số đoạn. Đường cong với dây cung của nó (đường con hai đoạn,
    /// chung cả hai đầu mút, có thể cắt nhau ở lòng) và mọi cặp chung đầu mút mà không liền nhau (quạt đường cong từ
    /// một đỉnh, cạnh thẳng chồng khít ở hai đường con) đều là cặp xa.
    fn at_junction(&self, i: usize, other: &Self, j: usize) -> bool {
        self.adjacent(i, other, j)
            && ((self.line && other.line) || !self.shares_both_endpoints(other))
    }

    /// Hai đoạn THẲNG chung một đầu mút và chỉ gặp nhau tại đó (không thẳng hàng chồng lên nhau):
    /// không thể sinh giao điểm mới nên không tính. Mọi trường hợp khác (Bézier kề nhau, đoạn của
    /// hai đường con khác nhau, đoạn thẳng gập ngược chồng lên nhau) đều tính, kể cả khi kề nhau
    /// trong path: hai Bézier chung đầu mút vẫn có thể cắt nhau chỗ khác.
    fn only_touches(&self, other: &Self) -> bool {
        if !(self.line && other.line) {
            return false;
        }
        // Mỗi đoạn có hai đầu mút; với mỗi đầu mút, `far` là đầu còn lại.
        let ends = |piece: &Self| [(piece.start, piece.end), (piece.end, piece.start)];
        for (shared, far_a) in ends(self) {
            for (other_end, far_b) in ends(other) {
                if shared != other_end {
                    continue;
                }
                let (dx1, dy1) = (
                    f64::from(far_a.x) - f64::from(shared.x),
                    f64::from(far_a.y) - f64::from(shared.y),
                );
                let (dx2, dy2) = (
                    f64::from(far_b.x) - f64::from(shared.x),
                    f64::from(far_b.y) - f64::from(shared.y),
                );
                // Không thẳng hàng, hoặc thẳng hàng nhưng đi ngược chiều từ đầu mút chung.
                return dx1 * dy2 - dy1 * dx2 != 0.0 || dx1 * dx2 + dy1 * dy2 <= 0.0;
            }
        }
        false
    }

    /// Hai đoạn THẲNG chắc chắn không chạm nhau: một đoạn nằm hẳn về một phía của đường thẳng chứa đoạn kia.
    fn apart(&self, other: &Self) -> bool {
        let one_side = |of: &Self, piece: &Self| {
            let [a, b, p, q] = [of.start, of.end, piece.start, piece.end]
                .map(|v| [f64::from(v.x), f64::from(v.y)]);
            let side = |p: [f64; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            side(p) * side(q) > 0.0
        };
        self.line && other.line && (one_side(self, other) || one_side(other, self))
    }
}

/// Thêm cạnh đóng `last -> start` (nếu có độ dài) vào danh sách đoạn và số bước làm phẳng.
fn add_closing_piece(
    pieces: &mut Vec<Piece>,
    steps: &mut u64,
    last: lyon::math::Point,
    start: lyon::math::Point,
) {
    if last != start {
        pieces.push(Piece::line(last, start));
        *steps += 1;
    }
}

/// Hộp bao `[min_x, min_y, max_x, max_y]` của các điểm.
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

/// Một đường con của path tô, dùng khi tách path ([`Prepared::split`]).
struct Contour {
    /// Hộp bao (nút snap), kể cả điểm điều khiển.
    bbox: [i64; 4],
    /// Chỉ có đoạn thẳng, không quá [`MAX_SEPARATION_EDGES`]: thử được đường phân cách.
    polygon: bool,
    /// Các đoạn trong `Prepared::pieces`, kể cả cạnh đóng.
    pieces: std::ops::Range<usize>,
    /// Ước lượng số bước làm phẳng, như `Prepared::steps`.
    steps: u64,
    /// Sự kiện lyon của đường con (trong danh sách sự kiện của path), từ `Begin` tới `End`.
    events: std::ops::Range<usize>,
    /// [`convex_turn`] của đường con khi `polygon`, không thì 0.
    turn: i128,
}

/// Cách [`Prepared::split`] xử lý hai đa giác rời nhau mà gặp nhau ở đỉnh chữ T.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tees {
    /// Dừng: tô chung thì kín hơn ([`meets_in_a_tee`]).
    Refuse,
    /// Chèn đỉnh vào cạnh bên kia ([`tees`]); dừng khi có hai hình sát nhau mà không hàn được.
    Weld,
    /// Vẫn tách: cạnh chung có thể hở hay phủ hai lần vài mẫu.
    Keep,
}

/// Những gì [`Prepared::split`] cần mà không phụ thuộc [`Tees`]: dựng một lần, dùng lại cho các lần tách sau của cùng path.
struct Rings {
    /// Điểm đầu đã snap của mỗi đoạn trong `Prepared::pieces`.
    nodes: Vec<Node>,
    /// Sự kiện lyon của path.
    events: Vec<PathEvent>,
    contours: Vec<Contour>,
}

/// Các phần của một path tô, vùng trong đôi một rời nhau ([`Prepared::split`]).
#[derive(Default)]
struct Parts {
    /// Lưới của mọi phần chỉ gồm một đa giác lồi: số vòng quấn ±1 nên luật tô nào cũng tô kín, không cần lyon.
    convex: Mesh,
    /// Các phần còn lại, tô bằng lyon.
    rest: Vec<Prepared>,
}

/// Hướng quay (1 hay −1, dấu của [`cross`]) của đa giác lồi chặt đi đúng một vòng; 0 cho mọi đa giác khác.
fn convex_turn(ring: &[Node]) -> i128 {
    let n = ring.len();
    if n < 3 {
        return 0;
    }
    let turn = cross(ring[0], ring[1], ring[2]).signum();
    let same =
        (1..n).all(|k| cross(ring[k], ring[(k + 1) % n], ring[(k + 2) % n]).signum() == turn);
    // Góc quay ở mỗi đỉnh khác 0, cùng dấu và dưới 180°, nên số lần hướng cạnh đổi từ nửa trên sang nửa dưới là số vòng.
    let up = |k: usize| {
        let (p, q) = (ring[k % n], ring[(k + 1) % n]);
        (q[1], q[0]) > (p[1], p[0])
    };
    let turns = (0..n).filter(|&k| up(k) && !up(k + 1)).count();
    if same && turns == 1 { turn } else { 0 }
}

/// Tích có hướng `(q − p) × (v − p)`: dấu cho biết `v` ở phía nào của đường thẳng `pq`. Số nguyên nên chính xác.
fn cross(p: Node, q: Node, v: Node) -> i128 {
    let side = |a: i64, b: i64| i128::from(a) * i128::from(b);
    side(q[0] - p[0], v[1] - p[1]) - side(q[1] - p[1], v[0] - p[0])
}

/// Điểm đầu của mỗi đoạn, đã snap.
fn nodes_of(pieces: &[Piece]) -> Vec<Node> {
    pieces
        .iter()
        .map(|piece| [snap_node(piece.start.x), snap_node(piece.start.y)])
        .collect()
}

/// Gốc của phần chứa đường con `c`, rút ngắn đường đi trên đường tới gốc.
fn root(parent: &mut [usize], mut c: usize) -> usize {
    while parent[c] != c {
        parent[c] = parent[parent[c]];
        c = parent[c];
    }
    c
}

/// Có đường thẳng chứa một cạnh của `a` hay `b` mà `a` và `b` nằm về hai phía của nó (được chạm vào nó): vùng trong của
/// hai đa giác, lồi hay không, chắc chắn rời nhau. Mỗi đa giác đi kèm [`convex_turn`] của nó. Cộng số đỉnh đã xét vào
/// `tests`.
fn separated(a: (&[Node], i128), b: (&[Node], i128), tests: &mut u64) -> bool {
    let mut by_edge_of = |(own, turn): (&[Node], i128), other: &[Node]| {
        (0..own.len()).any(|k| {
            let (p, q) = (own[k], own[(k + 1) % own.len()]);
            // Mọi đỉnh của `ring` ở cùng phía `side`; `side` bằng 0 thì đỉnh đầu tiên nằm ngoài đường thẳng quyết định.
            let mut one_side = |ring: &[Node], side: &mut i128| {
                ring.iter().all(|&v| {
                    *tests += 1;
                    let at = cross(p, q, v).signum();
                    if *side == 0 {
                        *side = at;
                    }
                    at == 0 || at == *side
                })
            };
            // Đa giác lồi luôn nằm về phía `turn` của mọi cạnh của nó.
            let mut side = turn;
            p != q && (turn != 0 || one_side(own, &mut side)) && {
                side = -side;
                one_side(other, &mut side)
            }
        })
    };
    by_edge_of(a, b.0) || by_edge_of(b, a.0)
}

/// Một đỉnh của đa giác này nằm giữa một cạnh của đa giác kia (đỉnh chữ T, vd. gạch so le), cách cạnh không quá
/// [`TEE_NODES`]. Sau snap, cạnh dài và hai cạnh ngắn ở phía bên kia không còn trùng khít: tô riêng hai đa giác để hở hay phủ
/// hai lần vài mẫu, còn tô chung thì lyon chèn đỉnh đó vào cạnh. Đỉnh trùng một đỉnh của đa giác kia không phải chữ T. Mỗi đa
/// giác đi kèm hộp bao. Cộng số phép so vào `tests`.
fn meets_in_a_tee(a: (&[Node], [i64; 4]), b: (&[Node], [i64; 4]), tests: &mut u64) -> bool {
    let mut on_edge_of = |(ring, bbox): (&[Node], [i64; 4]), others: &[Node]| {
        others.iter().any(|&v| {
            *tests += 1;
            let near = |axis: usize| {
                bbox[axis] - TEE_NODES <= v[axis] && v[axis] <= bbox[axis + 2] + TEE_NODES
            };
            if !(near(0) && near(1)) {
                return false;
            }
            let mut tee = false;
            for (k, &p) in ring.iter().enumerate() {
                *tests += 1;
                if v == p {
                    return false;
                }
                let q = ring[(k + 1) % ring.len()];
                let along = |from: Node, to: Node| {
                    let side = |axis: usize| {
                        i128::from(to[axis] - from[axis]) * i128::from(v[axis] - from[axis])
                    };
                    side(0) + side(1)
                };
                let length = ((q[0] - p[0]) as f64).hypot((q[1] - p[1]) as f64);
                tee |= along(p, q) > 0
                    && along(q, p) > 0
                    && cross(p, q, v).unsigned_abs() as f64 <= TEE_NODES as f64 * length;
            }
            tee
        })
    };
    on_edge_of(a, b.0) || on_edge_of(b, a.0)
}

/// Path của lyon cùng số đo cần để chặn chi phí tính toán.
struct Prepared {
    path: lyon::path::Path,
    /// Cạnh lớn hơn của hộp bao (pixel vật lý).
    extent: f64,
    /// Ước lượng số bước làm phẳng (xem [`flatten_steps`]).
    steps: u64,
    /// Số đường con (mỗi `begin`).
    subpaths: u64,
    /// Số đoạn được vẽ khi nét (thẳng, Bézier, `close` có độ dài): mỗi đoạn một chỗ nối.
    drawn: u64,
    /// Chỗ quay gắt có thể có trong các đường cong (bậc 2: 1, bậc 3: 3): ở đó lyon dùng kiểu nối thật thay vì
    /// miter của bước làm phẳng (góc giữa hai dây cung liên tiếp từ 90°).
    turns: u64,
    /// Các đoạn vẽ (kể cả cạnh đóng của mọi đường con) theo thứ tự trong path.
    pieces: Vec<Piece>,
}

impl Prepared {
    /// Chặn chi phí tính toán TRƯỚC khi gọi lyon. `extra_steps` là chi phí thêm của nét (nối/đầu
    /// tròn). Lỗi: tolerance nhỏ hơn độ phân giải theo kích thước path (`InvalidPath`), hoặc tổng
    /// bước vượt `MAX_FLATTEN_STEPS` (`Budget`).
    fn check_work(&self, tolerance: f32, extra_steps: u64) -> Result<(), Error> {
        check_resolution(self.extent, tolerance)?;
        let total = self.steps.saturating_add(extra_steps);
        if total > MAX_FLATTEN_STEPS {
            return Err(Error::Budget(format!(
                "path needs an estimated {total} flattening steps at tolerance {tolerance} px, above \
                 the limit of {MAX_FLATTEN_STEPS}"
            )));
        }
        Ok(())
    }

    /// Mọi kiểm trước khi tô: trần bước, đếm cặp và hoạt động quét (công tiêu vào `meter` khi nó xảy ra). Trả công phần
    /// lyon, chưa tiêu.
    fn check_fill(
        &self,
        tolerance: f32,
        limits: MeshLimits,
        meter: &mut WorkMeter,
    ) -> Result<u64, Stop> {
        self.check_work(tolerance, 0)?;
        let pairs = self.pair_count::<false>(limits.max_crossing_pairs, meter)?;
        meter.charge(self.steps.saturating_mul(weights::ACTIVITY_COUNT))?;
        let activity = self.sweep_activity(tolerance);
        Ok(fill_lyon_units(self.steps, activity, pairs.far))
    }

    /// Đếm cặp đoạn có hộp bao chồng nhau khi TÔ bằng quét theo trục dài hơn. Đoạn gồm cả cạnh đóng của mọi đường
    /// con. Chỉ hai đoạn THẲNG chung đầu mút và chỉ gặp nhau ở đó là không tính ([`Piece::only_touches`]); mọi cặp
    /// khác, kể cả kề nhau, là một cặp (`pairs`). Cặp xa (`far`) là cặp không được miễn ở chỗ nối
    /// ([`Piece::at_junction`]); `Error::Budget` khi số cặp xa vượt `max_far`.
    ///
    /// Mỗi phép so hộp bao tiêu `weights::TEST` đơn vị của `meter` khi nó xảy ra: phép so kế tiếp làm vượt ngân
    /// sách thì dừng (`Deferred`, hay `Budget` ở trần [`U_PATH`]), phần đã chạy vẫn tính. Phép đếm còn tự bị chặn
    /// bởi `MAX_OVERLAP_TESTS` phép so.
    ///
    /// `EXACT`: hai đoạn thẳng chồng hộp bao mà không chạm nhau ([`Piece::apart`]) không phải là cặp.
    fn pair_count<const EXACT: bool>(
        &self,
        max_far: u64,
        meter: &mut WorkMeter,
    ) -> Result<PairCount, Stop> {
        let pieces = &self.pieces;
        let mut spans = [
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        for piece in pieces {
            let b = piece.bbox;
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
        let mut order: Vec<usize> = (0..pieces.len()).collect();
        order.sort_unstable_by(|&a, &b| pieces[a].bbox[lo].total_cmp(&pieces[b].bbox[lo]));
        // Số phép so còn tiêu được trước khi chạm ngân sách khung hay trần của path.
        let affordable = meter.allowance() / weights::TEST;
        let mut count = PairCount {
            pairs: 0,
            far: 0,
            tests: 0,
        };
        for (position, &i) in order.iter().enumerate() {
            let a = &pieces[i];
            for &j in &order[position + 1..] {
                let b = &pieces[j];
                if b.bbox[lo] > a.bbox[hi] {
                    break;
                }
                if count.tests == affordable {
                    // Phép so kế tiếp không vừa: tính phần đã chạy, rồi để đồng hồ báo lý do dừng.
                    meter.charge(count.tests * weights::TEST)?;
                    meter.charge(weights::TEST)?;
                    return Err(Stop::Deferred);
                }
                count.tests += 1;
                if count.tests > MAX_OVERLAP_TESTS {
                    meter.charge((count.tests - 1) * weights::TEST)?;
                    return Err(Stop::Failed(Error::Budget(format!(
                        "path is too dense to tessellate: more than {MAX_OVERLAP_TESTS} bounding \
                         box comparisons"
                    ))));
                }
                let overlaps =
                    b.bbox[other_lo] <= a.bbox[other_hi] && a.bbox[other_lo] <= b.bbox[other_hi];
                if overlaps && !a.only_touches(b) && !(EXACT && a.apart(b)) {
                    count.pairs += 1;
                    if !a.at_junction(i, b, j) {
                        count.far += 1;
                        if count.far > max_far {
                            meter.charge(count.tests * weights::TEST)?;
                            return Err(Stop::Failed(Error::Budget(format!(
                                "path has more than {max_far} overlapping pairs of segments that do not \
                                 meet at a joint (too many possible self-intersections to fill)"
                            ))));
                        }
                    }
                }
            }
        }
        meter.charge(count.tests * weights::TEST)?;
        Ok(count)
    }

    /// Có ít nhất hai đường con là đa giác lồi (sau snap): tô theo phần thì chúng không cần đếm cặp, không cần lyon.
    fn has_convex_contours(&self) -> bool {
        let convex = |ring: &&[Piece]| {
            (3..=MAX_SEPARATION_EDGES).contains(&ring.len())
                && ring.iter().all(|piece| piece.line)
                && convex_turn(&nodes_of(ring)) != 0
        };
        let mut rings = self.pieces.chunk_by(|a, b| a.ring == b.ring);
        rings.by_ref().find(convex).is_some() && rings.any(|ring| convex(&ring))
    }

    /// Kiểm một path tô theo phần: tách nó thành các phần có vùng trong rời nhau ([`Self::split`]), rồi đếm cặp cắt nhau
    /// thật trong từng phần. Tổng số cặp xa không vượt `max_crossing_pairs`, tổng công không vượt [`U_PATH`]. Trả các phần
    /// và công phần lyon của chúng, chưa tiêu. Chạy trước [`Self::check_fill`] khi [`Self::has_convex_contours`], và sau
    /// khi [`Self::check_fill`] từ chối một path khác vì trần (issue #462; công của lần kiểm đó vẫn tính).
    ///
    /// `None` khi [`Self::split`] dừng vì đỉnh chữ T. `rings` là của path này, trống ở lần tách đầu.
    fn check_parts(
        &self,
        tolerance: f32,
        limits: MeshLimits,
        tees: Tees,
        rings: &mut Option<Rings>,
        meter: &mut WorkMeter,
    ) -> Result<Option<(Parts, u64)>, Stop> {
        // Công làm phẳng đường cong không giảm khi tách: không vừa thì khỏi tách.
        let curve_steps = self.steps.saturating_sub(self.pieces.len() as u64);
        meter.check_path(weights::STEP_FILL.saturating_mul(curve_steps))?;
        let Some(parts) = self.split(tolerance, tees, rings, meter)? else {
            return Ok(None);
        };
        let mut far = 0;
        let mut units = 0_u64;
        for part in &parts.rest {
            let pairs = part.pair_count::<true>(limits.max_crossing_pairs - far, meter)?;
            far += pairs.far;
            let edges = part.pieces.len() as u64;
            let activity = if edges <= SMALL_PART_EDGES && part.steps == edges {
                edges * edges
            } else {
                meter.charge(part.steps.saturating_mul(weights::ACTIVITY_COUNT))?;
                part.sweep_activity(tolerance)
            };
            units = units.saturating_add(fill_lyon_units(part.steps, activity, pairs.far));
            meter.check_path(units)?;
        }
        Ok(Some((parts, units)))
    }

    /// Tách path thành các phần tô riêng được. Hai đường con ở hai phần khác nhau có vùng trong rời nhau (sau khi snap về
    /// lưới 1/256 px của rasterizer), nên ở mọi mẫu nhiều nhất một phần có số vòng quấn khác 0: tô từng phần rồi ghép
    /// lưới cho đúng hình tô chung, với cả `EvenOdd` lẫn `NonZero`. Rời nhau khi hộp bao rời nhau, hoặc khi cả hai chỉ có
    /// đoạn thẳng và [`separated`]. Mọi cặp khác (chồng nhau, lồng nhau, đường cong có hộp bao chạm nhau) ở chung phần.
    ///
    /// `None` khi `tees` bảo dừng. Với [`Tees::Weld`], hai hình sát nhau phải cùng là đa giác lồi và không chồng nhau.
    ///
    /// `rings` đã có thì công dựng nó ([`weights::CONTOUR`]) chỉ tính vào path, không tính vào khung lần nữa.
    fn split(
        &self,
        tolerance: f32,
        tees: Tees,
        rings: &mut Option<Rings>,
        meter: &mut WorkMeter,
    ) -> Result<Option<Parts>, Stop> {
        let known = rings.is_some();
        let Rings {
            nodes,
            events,
            contours,
        } = &*rings.get_or_insert_with(|| self.rings(f64::from(tolerance)));
        let units = weights::CONTOUR.saturating_mul(contours.len() as u64);
        if known {
            meter.charge_path(units)?;
        } else {
            meter.charge(units)?;
        }
        let span = |axis: usize| {
            let lo = contours.iter().map(|c| c.bbox[axis]).min();
            let hi = contours.iter().map(|c| c.bbox[axis + 2]).max();
            hi.unwrap_or(0) - lo.unwrap_or(0)
        };
        let (axis, other) = if span(0) >= span(1) { (0, 1) } else { (1, 0) };
        let mut order: Vec<usize> = (0..contours.len()).collect();
        order.sort_unstable_by_key(|&c| contours[c].bbox[axis]);
        // Hai hộp bao hở nhau một nút sau snap vẫn có thể là một chỗ chạm.
        let slack = match tees {
            Tees::Refuse => TEE_NODES,
            Tees::Weld => tees::SLACK_NODES,
            Tees::Keep => 0,
        };
        let mut welds = Vec::new();
        // Hợp-tìm: `parent[c]` là một đường con cùng phần, gốc trỏ vào chính nó.
        let mut parent: Vec<usize> = (0..contours.len()).collect();
        for (position, &i) in order.iter().enumerate() {
            let a = &contours[i];
            for &j in &order[position + 1..] {
                let b = &contours[j];
                if b.bbox[axis] > a.bbox[axis + 2] + slack {
                    break;
                }
                meter.charge(weights::TEST)?;
                if b.bbox[other] > a.bbox[other + 2] + slack
                    || a.bbox[other] > b.bbox[other + 2] + slack
                {
                    continue;
                }
                if tees == Tees::Weld {
                    let convex = |c: usize| tees::Convex {
                        contour: c,
                        edges: &self.pieces[contours[c].pieces.clone()],
                        turn: contours[c].turn,
                    };
                    let (mut tests, known) = (0, welds.len());
                    let joined = a.turn != 0
                        && b.turn != 0
                        && tees::join(convex(i), convex(j), &mut welds, &mut tests);
                    let added = (welds.len() - known) as u64;
                    meter.charge(tests * weights::TEST + added * weights::TEE)?;
                    if !joined {
                        return Ok(None);
                    }
                    continue;
                }
                let boxes_apart = b.bbox[axis] > a.bbox[axis + 2]
                    || b.bbox[other] > a.bbox[other + 2]
                    || a.bbox[other] > b.bbox[other + 2];
                let (root_a, root_b) = (root(&mut parent, i), root(&mut parent, j));
                if root_a == root_b {
                    continue;
                }
                let mut tests = 0;
                let polygons = a.polygon && b.polygon;
                let (ring_a, ring_b) = (&nodes[a.pieces.clone()], &nodes[b.pieces.clone()]);
                let apart = boxes_apart
                    || polygons && separated((ring_a, a.turn), (ring_b, b.turn), &mut tests);
                let tee = tees == Tees::Refuse
                    && apart
                    && polygons
                    && meets_in_a_tee((ring_a, a.bbox), (ring_b, b.bbox), &mut tests);
                meter.charge(tests * weights::TEST)?;
                if tee {
                    return Ok(None);
                }
                if !apart {
                    parent[root_b] = root_a;
                }
            }
        }
        tees::sort(&mut welds);
        // Mỗi phần giữ thứ tự đường con của path.
        let mut members: Vec<(usize, usize)> = (0..contours.len())
            .map(|c| (root(&mut parent, c), c))
            .collect();
        members.sort_unstable();
        let mut parts = Parts::default();
        for part in members.chunk_by(|a, b| a.0 == b.0) {
            let c = part[0].1;
            let first = &contours[c];
            if part.len() == 1 && first.turn != 0 {
                let edges = &self.pieces[first.pieces.clone()];
                let own = welds.partition_point(|tee| tee.contour < c)
                    ..welds.partition_point(|tee| tee.contour <= c);
                if own.is_empty() {
                    parts.convex.fan(edges, first.turn);
                    continue;
                }
                let shape = tees::Convex {
                    contour: c,
                    edges,
                    turn: first.turn,
                };
                if !parts.convex.fan_with_tees(shape, &welds[own]) {
                    return Ok(None);
                }
            } else {
                meter.charge(weights::PART)?;
                let part = part.iter().map(|&(_, c)| &contours[c]);
                parts.rest.push(self.part(events, part));
            }
        }
        Ok(Some(parts))
    }

    fn rings(&self, tolerance: f64) -> Rings {
        let nodes = nodes_of(&self.pieces);
        let events: Vec<PathEvent> = self.path.iter().collect();
        let contours = self.contours(&events, &nodes, tolerance);
        Rings {
            nodes,
            events,
            contours,
        }
    }

    /// Các đường con có đoạn vẽ, theo thứ tự trong path. `events` là sự kiện của path, `nodes` là điểm đầu đã snap của
    /// mỗi đoạn trong `pieces`.
    fn contours(&self, events: &[PathEvent], nodes: &[Node], tolerance: f64) -> Vec<Contour> {
        let mut contours = Vec::new();
        let (mut begin, mut first, mut curves) = (0, 0, 0);
        for (k, event) in events.iter().enumerate() {
            match *event {
                PathEvent::Begin { .. } => begin = k,
                PathEvent::Line { .. } => {}
                PathEvent::Quadratic { from, ctrl, to } => {
                    curves += flatten_steps(polygon_length(&[from, ctrl, to]), tolerance);
                }
                PathEvent::Cubic {
                    from,
                    ctrl1,
                    ctrl2,
                    to,
                } => curves += flatten_steps(polygon_length(&[from, ctrl1, ctrl2, to]), tolerance),
                // Đường con chỉ có `Begin`, `End` không có đoạn nào.
                PathEvent::End { .. } if k == begin + 1 => {}
                PathEvent::End { .. } => {
                    let pieces = first..self.pieces[first].ring[1] + 1;
                    first = pieces.end;
                    let edges = &self.pieces[pieces.clone()];
                    let bbox = edges.iter().skip(1).fold(edges[0].bbox, |b, piece| {
                        let c = piece.bbox;
                        [
                            b[0].min(c[0]),
                            b[1].min(c[1]),
                            b[2].max(c[2]),
                            b[3].max(c[3]),
                        ]
                    });
                    let lines = edges.iter().filter(|piece| piece.line).count();
                    let polygon = lines == edges.len() && lines <= MAX_SEPARATION_EDGES;
                    contours.push(Contour {
                        bbox: bbox.map(snap_node),
                        polygon,
                        turn: if polygon {
                            convex_turn(&nodes[pieces.clone()])
                        } else {
                            0
                        },
                        pieces,
                        steps: std::mem::take(&mut curves) + lines as u64,
                        events: begin..k + 1,
                    });
                }
            }
        }
        contours
    }

    /// Path chỉ gồm các đường con `contours`.
    fn part<'a>(&self, events: &[PathEvent], contours: impl Iterator<Item = &'a Contour>) -> Self {
        let mut builder = lyon::path::Path::builder();
        let mut part_pieces: Vec<Piece> = Vec::new();
        let mut steps = 0;
        let mut subpaths = 0;
        for contour in contours {
            let first = part_pieces.len();
            let ring = [first, first + contour.pieces.len() - 1];
            part_pieces.extend(
                self.pieces[contour.pieces.clone()]
                    .iter()
                    .map(|&piece| Piece { ring, ..piece }),
            );
            subpaths += 1;
            for &event in &events[contour.events.clone()] {
                builder.path_event(event);
            }
            steps += contour.steps;
        }
        Self {
            path: builder.build(),
            extent: self.extent,
            steps,
            subpaths,
            drawn: part_pieces.len() as u64,
            turns: 0,
            pieces: part_pieces,
        }
    }

    /// Hoạt động quét `A` (WP-PATH mục 10, b0 (6)) của path đã làm phẳng ở `tolerance`: Σ qua mọi đỉnh, số cạnh
    /// (cả cạnh đóng ngầm của mọi đường con) có `y_min < y_đỉnh < y_max`. Tính bằng Σ qua cạnh, số đỉnh nằm hẳn
    /// trong khoảng `y` của cạnh: một lần sắp xếp, hai tìm kiếm nhị phân mỗi cạnh. Bão hoà.
    fn sweep_activity(&self, tolerance: f32) -> u64 {
        let mut ys: Vec<f32> = Vec::new();
        let mut edges: Vec<(f32, f32)> = Vec::new();
        for event in self.path.iter().flattened(tolerance) {
            match event {
                PathEvent::Begin { at } => ys.push(at.y),
                PathEvent::Line { from, to } => {
                    ys.push(to.y);
                    edges.push((from.y, to.y));
                }
                PathEvent::End { last, first, .. } => {
                    if last != first {
                        edges.push((last.y, first.y));
                    }
                }
                // `flattened` chỉ sinh đoạn thẳng.
                PathEvent::Quadratic { .. } | PathEvent::Cubic { .. } => {}
            }
        }
        ys.sort_unstable_by(f32::total_cmp);
        let mut activity = 0u64;
        for (y0, y1) in edges {
            let (lo, hi) = (y0.min(y1), y0.max(y1));
            let below = ys.partition_point(|&y| y < hi);
            let at_or_above = ys.partition_point(|&y| y <= lo);
            activity = activity.saturating_add(below.saturating_sub(at_or_above) as u64);
        }
        activity
    }
}

/// Quy tắc tô.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FillRule {
    /// Vùng có số vòng quấn khác 0.
    NonZero,
    /// Vùng bị cắt qua số lần lẻ.
    EvenOdd,
}

/// Kiểu nối hai đoạn của nét.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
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
#[non_exhaustive]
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
    /// Dash pattern, `None` for a solid stroke (**Experimental**).
    pub dash: Option<Dash>,
}

impl StrokeStyle {
    /// Nét liền độ rộng `width` dp, nối `Miter`, đầu `Butt`, miter limit 4.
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
            dash: None,
        })
    }

    /// Draws the stroke as dashes (**Experimental**).
    #[must_use]
    pub const fn with_dash(mut self, dash: Dash) -> Self {
        self.dash = Some(dash);
        self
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
pub(crate) struct Mesh {
    pub(crate) positions: Vec<[f32; 2]>,
    pub(crate) indices: Vec<u32>,
}

impl Mesh {
    /// Thêm đa giác lồi có cạnh `edges`, chia thành quạt tam giác cùng hướng với lưới của lyon.
    fn fan(&mut self, edges: &[Piece], turn: i128) {
        let base = self.positions.len() as u32;
        self.positions
            .extend(edges.iter().map(|edge| edge.start.to_array()));
        for k in 1..edges.len() as u32 - 1 {
            let (b, c) = if turn > 0 { (k + 1, k) } else { (k, k + 1) };
            self.indices.extend([base, base + b, base + c]);
        }
    }

    /// Nối `other` vào sau lưới này; quá `limits` thì `Err(Budget)`.
    fn append(&mut self, other: &Self, limits: MeshLimits) -> Result<(), Error> {
        let base = self.positions.len();
        if base + other.positions.len() > limits.max_vertices {
            return Err(Error::Budget(
                "path tessellation exceeds the vertex limit".into(),
            ));
        }
        if self.indices.len() + other.indices.len() > limits.max_indices {
            return Err(Error::Budget(
                "path tessellation exceeds the index limit".into(),
            ));
        }
        self.positions.extend_from_slice(&other.positions);
        self.indices
            .extend(other.indices.iter().map(|&i| base as u32 + i));
        Ok(())
    }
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
struct MeshLimits {
    max_vertices: usize,
    max_indices: usize,
    /// Số cặp đoạn chồng hộp bao tối đa khi tô (xem `MAX_CROSSING_PAIRS`).
    max_crossing_pairs: u64,
}

impl MeshLimits {
    const DEFAULT: Self = Self {
        max_vertices: MAX_MESH_VERTICES,
        max_indices: MAX_MESH_INDICES,
        max_crossing_pairs: MAX_CROSSING_PAIRS,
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

/// `tolerance` có phân giải được path có cạnh hộp bao `extent` pixel không (điều kiện 2 của module): `tolerance ≥
/// MIN_RELATIVE_TOLERANCE × extent`, nếu không là `InvalidPath`. Phép kiểm DUY NHẤT, dùng chung cho tessellation và cull
/// của bộ vẽ (`gpu/path.rs`): path quá rộng so với tolerance là lỗi của path dù nằm ngoài clip (WP-PATH 3.3).
pub(crate) fn check_resolution(extent: f64, tolerance: f32) -> Result<(), Error> {
    let floor = extent * MIN_RELATIVE_TOLERANCE;
    if f64::from(tolerance) < floor {
        return Err(Error::InvalidPath(format!(
            "tolerance {tolerance} px is below {floor} px, the resolution of a path {extent} px across"
        )));
    }
    Ok(())
}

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

fn map_tessellation_error(error: lyon::TessellationError) -> Error {
    match error {
        lyon::TessellationError::GeometryBuilder(lyon::GeometryBuilderError::TooManyVertices) => {
            Error::Budget("path tessellation exceeds the vertex limit".into())
        }
        other => Error::InvalidPath(format!("cannot tessellate path: {other}")),
    }
}

// Lưới không qua đồng hồ công của khung: chỉ test và tham chiếu CPU gọi; renderer đi qua cache (`gpu/path.rs`,
// [`Path::tessellate`]).
#[cfg(test)]
impl Path {
    /// Lưới tô của path ở `scale` (dp → pixel) với `tolerance` pixel; tối đa `MAX_MESH_VERTICES` đỉnh
    /// và `MAX_MESH_INDICES` chỉ số.
    ///
    /// Từ WP-PATH b2 cũng trả `Err(Budget)` khi công ước lượng vượt [`U_PATH`] đơn vị, khi số cặp xa vượt
    /// [`MAX_CROSSING_PAIRS`] (4.096, trước là 65.536 cặp tính cả cặp kề nhau) và khi số bước làm phẳng ước lượng
    /// vượt [`MAX_FLATTEN_STEPS`] (2^18, trước là 2^21). Lưới bỏ tam giác ngược chiều sau snap 1/256 px ở toạ độ của
    /// lưới (I-P8). Lưới nào phải bỏ tam giác lật thì biên được tô lại (issue #162), nên không còn chỗ chồng trong
    /// 2.000 lưới tô ngẫu nhiên và 2.000 mũi tên xoay của tham chiếu CPU. Ngoại lệ: `docs/SDK.md`, mục path, "Cạnh".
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
        let mut meter = WorkMeter::unlimited();
        meter.begin_path(false);
        self.tessellate_limited(&MeshStyle::Fill(rule), scale, tolerance, limits, &mut meter)
            .map_err(Stop::into_error)
    }

    /// Lưới nét của path ở `scale` với `tolerance` pixel; độ rộng nét cũng nhân `scale` và, sau khi
    /// nhân, phải hữu hạn và không vượt `MAX_PIXEL_COORD`.
    ///
    /// Từ WP-PATH b2 cũng trả `Err(Budget)` khi công ước lượng vượt [`U_PATH`] đơn vị và khi số bước làm phẳng ước
    /// lượng (gồm cung của nối/đầu tròn, nay tính mỗi chỗ nối một cung) vượt [`MAX_FLATTEN_STEPS`] (2^18, trước là
    /// 2^21).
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
        let mut meter = WorkMeter::unlimited();
        meter.begin_path(false);
        self.tessellate_limited(
            &MeshStyle::Stroke(*style),
            scale,
            tolerance,
            limits,
            &mut meter,
        )
        .map_err(Stop::into_error)
    }
}

impl Path {
    /// Lưới của path theo `style`, có đồng hồ công `meter` (ngân sách khung, trần [`U_PATH`]); `meter.begin_path`
    /// đã gọi.
    pub(crate) fn tessellate(
        &self,
        style: &MeshStyle,
        scale: f32,
        tolerance: f32,
        meter: &mut WorkMeter,
    ) -> Result<Mesh, Stop> {
        self.tessellate_limited(style, scale, tolerance, MeshLimits::DEFAULT, meter)
    }

    fn tessellate_limited(
        &self,
        style: &MeshStyle,
        scale: f32,
        tolerance: f32,
        limits: MeshLimits,
        meter: &mut WorkMeter,
    ) -> Result<Mesh, Stop> {
        let (plan, lyon_units) = self.plan(style, scale, tolerance, limits, meter)?;
        meter.charge(lyon_units)?;
        match plan {
            Plan::Fill { prepared, options } => {
                let mut tessellator = lyon::FillTessellator::new();
                prepared.fill(&mut tessellator, &options, tolerance, limits, meter)
            }
            Plan::FillParts { parts, options } => {
                let mut tessellator = lyon::FillTessellator::new();
                let mut mesh = Mesh::default();
                mesh.append(&parts.convex, limits)?;
                for part in &parts.rest {
                    let part = part.fill(&mut tessellator, &options, tolerance, limits, meter)?;
                    mesh.append(&part, limits)?;
                }
                Ok(mesh)
            }
            Plan::Stroke { prepared, options } => {
                let mut out = limits.collector();
                lyon::StrokeTessellator::new()
                    .tessellate_path(&prepared.path, &options, &mut out)
                    .map_err(map_tessellation_error)?;
                Ok(out.finish()?)
            }
        }
    }

    /// Kiểm trước (WP-PATH 3.5): mọi kiểm tra đầu vào, đếm cặp và hoạt động quét khi tô; công của từng phần tiêu
    /// vào `meter` khi nó xảy ra. Trả kế hoạch cho lyon và công phần lyon (chưa tiêu).
    fn plan(
        &self,
        style: &MeshStyle,
        scale: f32,
        tolerance: f32,
        limits: MeshLimits,
        meter: &mut WorkMeter,
    ) -> Result<(Plan, u64), Stop> {
        check_scale_and_tolerance(scale, tolerance)?;
        let segments = self.segment_count() as u64;
        match style {
            MeshStyle::Fill(rule) => {
                let rule = match rule {
                    FillRule::NonZero => lyon::path::FillRule::NonZero,
                    FillRule::EvenOdd => lyon::path::FillRule::EvenOdd,
                };
                let options = lyon::FillOptions::tolerance(tolerance).with_fill_rule(rule);
                meter.charge(fill_front_units(segments))?;
                let prepared = self.prepare_fill(scale, tolerance, meter)?;
                prepared.check_work(tolerance, 0)?;
                // Lần tách đầu vượt trần thì không thử lần hai. Lần hai không tốn công dò đỉnh chữ T nên path sát trần có thể
                // vừa, nhưng path đó bị từ chối chứ không thử lại. Lần đầu dừng vì đỉnh chữ T mà tô chung vượt trần thì hàn các
                // đỉnh đó rồi tách (issue #482), không hàn được mới tách mà giữ nguyên đỉnh.
                let (mut splits, mut has_tees) = (true, false);
                let mut rings = None;
                if prepared.has_convex_contours() {
                    let spent = meter.path;
                    match prepared.check_parts(tolerance, limits, Tees::Refuse, &mut rings, meter) {
                        Ok(Some((parts, units))) => {
                            return Ok((Plan::FillParts { parts, options }, units));
                        }
                        Ok(None) => {
                            meter.path = spent;
                            has_tees = true;
                        }
                        Err(Stop::Deferred) => return Err(Stop::Deferred),
                        // Path sát trần công có thể chỉ vừa khi tô chung: trả lại phần đã tiêu của path (công của khung
                        // vẫn tính), để path nào tô chung được thì vẫn tô được.
                        Err(Stop::Failed(_)) => {
                            meter.path = spent;
                            splits = false;
                        }
                    }
                }
                let checked = prepared
                    .check_fill(tolerance, limits, meter)
                    .and_then(|units| meter.check_path(units).map(|()| units));
                let refused = match checked {
                    Ok(units) => return Ok((Plan::Fill { prepared, options }, units)),
                    Err(Stop::Failed(Error::Budget(message))) if splits => message,
                    Err(stop) => return Err(stop),
                };
                if has_tees {
                    let spent = meter.path;
                    match prepared.check_parts(tolerance, limits, Tees::Weld, &mut rings, meter) {
                        Ok(Some((parts, units))) => {
                            return Ok((Plan::FillParts { parts, options }, units));
                        }
                        Err(Stop::Deferred) => return Err(Stop::Deferred),
                        // Không hàn được: như không có lần này (công của khung vẫn tính).
                        Ok(None) | Err(Stop::Failed(_)) => meter.path = spent,
                    }
                }
                match prepared.check_parts(tolerance, limits, Tees::Keep, &mut rings, meter) {
                    Ok(Some((parts, units))) => Ok((Plan::FillParts { parts, options }, units)),
                    Err(Stop::Deferred) => Err(Stop::Deferred),
                    // Vẫn vượt trần: báo lý do của cả path.
                    Ok(None) | Err(Stop::Failed(_)) => Err(Stop::Failed(Error::Budget(refused))),
                }
            }
            MeshStyle::Stroke(style) => {
                let width = stroke_pixel_width(style, scale)?;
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
                    .with_miter_limit(style.miter_limit);
                meter.charge(stroke_front_units(segments))?;
                let mut prepared = self.prepare(scale, tolerance)?;
                if let Some(dash) = &style.dash {
                    let dash = dash.pixels(scale, tolerance)?;
                    prepared.check_work(tolerance, 0)?;
                    prepared = prepared.dashed(&dash, tolerance, meter)?;
                }
                let extra = stroke_extra_steps(&prepared, style, width, tolerance);
                prepared.check_work(tolerance, extra)?;
                let units = stroke_lyon_units(prepared.steps, extra);
                Ok((Plan::Stroke { prepared, options }, units))
            }
        }
    }
}

/// Độ rộng nét theo pixel vật lý, `width × scale` tính bằng `f32` (đúng số lyon nhận), sau khi kiểm kiểu nét như
/// [`StrokeStyle::new`] và [`StrokeStyle::with_miter_limit`] (các trường là công khai, có thể bị sửa sau khi dựng).
/// `Err(InvalidPath)` khi kiểu bị từ chối, hay khi tích bằng 0 (hụt), không hữu hạn hoặc vượt `MAX_PIXEL_COORD`.
/// Tessellation và cull (`gpu::path`) cùng gọi hàm này nên không thể bất đồng: kiểu nào tessellation từ chối thì cull
/// không bỏ. `scale` do bên gọi kiểm.
pub(crate) fn stroke_pixel_width(style: &StrokeStyle, scale: f32) -> Result<f32, Error> {
    let checked = StrokeStyle::new(style.width)?.with_miter_limit(style.miter_limit)?;
    let width = checked.width * scale;
    if !width.is_finite() || width <= 0.0 || width > MAX_PIXEL_COORD {
        return Err(Error::InvalidPath(format!(
            "stroke width {} at scale {scale} is {width} pixels, outside (0, {MAX_PIXEL_COORD}]",
            checked.width
        )));
    }
    Ok(width)
}

/// Đầu vào của lyon sau kiểm trước.
enum Plan {
    Fill {
        prepared: Prepared,
        options: lyon::FillOptions,
    },
    /// Các phần có vùng trong rời nhau của một path ([`Prepared::split`]).
    FillParts {
        parts: Parts,
        options: lyon::FillOptions,
    },
    Stroke {
        prepared: Prepared,
        options: lyon::StrokeOptions,
    },
}

/// Số nút snap trên một pixel: rasterizer đo ở b0 (llvmpipe) snap đỉnh về lưới 1/256 px (`b = 8`).
const SNAP_NODES: f64 = 256.0;

/// Toạ độ pixel `v` snap về lưới `1/256` px, đơn vị nút.
fn snap_node(v: f32) -> i64 {
    // |v| ≤ khoảng `MAX_PIXEL_COORD`, nên tích nằm xa giới hạn của `i64`.
    (f64::from(v) * SNAP_NODES).round_ties_even() as i64
}

/// I-P8: bỏ khỏi lưới tô mọi tam giác mà, sau khi snap toạ độ pixel về lưới `1/256` px, có hướng ngược với hướng
/// chung của lưới (dấu của tổng diện tích có hướng, trước snap), và trả các tam giác đã bỏ. Lyon dựng mọi tam giác tô
/// cùng một hướng; tam giác mảnh có thể đổi hướng vì sai số `f32` hay vì snap, và khi đó gập lên tam giác kề (mẫu bị phủ
/// nhiều lần, mục 10 của WP-PATH, ca 705 và 1767). Bỏ tam giác ngược chiều không làm thủng lưới: ở mọi điểm nó phủ, số tam
/// giác cùng hướng lớn hơn số tam giác ngược hướng (số vòng quấn của biên là 0 hoặc 1), nên vẫn còn tam giác phủ. Nhưng
/// hai tam giác kề nó vẫn chồng nhau trên vùng của nó: [`refill_outline`] sửa phần đó. Tam giác diện tích 0 sau snap không
/// phủ mẫu nào nên giữ nguyên.
fn drop_folded_triangles(mesh: &mut Mesh) -> Vec<[u32; 3]> {
    let mut dropped = Vec::new();
    let positions = &mesh.positions;
    let exact = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| positions[i as usize].map(f64::from));
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let total: f64 = mesh.indices.as_chunks::<3>().0.iter().map(exact).sum();
    if total == 0.0 {
        return dropped;
    }
    let snapped = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| positions[i as usize].map(|v| i128::from(snap_node(v))));
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let positive = total > 0.0;
    let mut kept = 0;
    for t in 0..mesh.indices.len() / 3 {
        let tri = [
            mesh.indices[3 * t],
            mesh.indices[3 * t + 1],
            mesh.indices[3 * t + 2],
        ];
        let o = snapped(&tri);
        if o == 0 || (o > 0) == positive {
            mesh.indices[3 * kept..3 * kept + 3].copy_from_slice(&tri);
            kept += 1;
        } else {
            dropped.push(tri);
        }
    }
    mesh.indices.truncate(3 * kept);
    dropped
}

/// Một nút của lưới snap.
type Node = [i64; 2];

/// Biên có hướng của các tam giác `triangles` sau snap: cạnh đi ngược chiều nhau triệt tiêu, phần còn lại nối thành các
/// vòng khép kín. Số vòng quấn của biên ở mọi điểm bằng tổng hướng của các tam giác phủ điểm đó.
fn snapped_outline<'a>(
    positions: &[[f32; 2]],
    triangles: impl Iterator<Item = &'a [u32; 3]>,
) -> Vec<Vec<Node>> {
    let mut sides: Vec<(Node, Node, i32)> = Vec::new();
    for t in triangles {
        let nodes = t.map(|i| positions[i as usize].map(snap_node));
        for (a, b) in [
            (nodes[0], nodes[1]),
            (nodes[1], nodes[2]),
            (nodes[2], nodes[0]),
        ] {
            if a < b {
                sides.push((a, b, 1));
            } else if b < a {
                sides.push((b, a, -1));
            }
        }
    }
    sides.sort_unstable();
    let mut edges: Vec<(Node, Node)> = Vec::new();
    for same in sides.chunk_by(|p, q| (p.0, p.1) == (q.0, q.1)) {
        let (a, b, _) = same[0];
        let net: i32 = same.iter().map(|side| side.2).sum();
        let edge = if net > 0 { (a, b) } else { (b, a) };
        edges.extend((0..net.unsigned_abs()).map(|_| edge));
    }
    edges.sort_unstable();
    // `taken[k]`: số cạnh đã đi, trong các cạnh rời đỉnh có cạnh đầu tiên ở `k`.
    let mut taken = vec![0_usize; edges.len()];
    let mut rings = Vec::new();
    for i in 0..edges.len() {
        let start = edges[i].0;
        let first = edges.partition_point(|e| e.0 < start);
        if first + taken[first] > i {
            continue;
        }
        // Mỗi tam giác khép kín, nên ở mọi đỉnh số cạnh vào bằng số cạnh ra: đường đi luôn quay về `start`.
        let mut ring = Vec::new();
        let mut at = start;
        loop {
            ring.push(at);
            let first = edges.partition_point(|e| e.0 < at);
            let next = edges[first + taken[first]].1;
            taken[first] += 1;
            at = next;
            if at == start {
                break;
            }
        }
        rings.push(ring);
    }
    rings
}

impl Prepared {
    /// Lưới tô, đã lọc tam giác lật và tô lại biên khi cần ([`refill_outline`]); công lyon của lượt đầu đã tiêu.
    fn fill(
        &self,
        tessellator: &mut lyon::FillTessellator,
        options: &lyon::FillOptions,
        tolerance: f32,
        limits: MeshLimits,
        meter: &mut WorkMeter,
    ) -> Result<Mesh, Stop> {
        let mut out = limits.collector();
        tessellator
            .tessellate_path(&self.path, options, &mut out)
            .map_err(map_tessellation_error)?;
        let mut mesh = out.finish()?;
        let folded = drop_folded_triangles(&mut mesh);
        if folded.is_empty() {
            return Ok(mesh);
        }
        match refill_outline(&mesh, &folded, tolerance, limits, meter) {
            Ok(refilled) => Ok(refilled),
            // Hoãn chứ không trả lưới chưa tô lại: lưới vào cache không được phụ thuộc ngân sách của khung.
            Err(Stop::Deferred) => Err(Stop::Deferred),
            // Tất định theo path (trần của path, đỉnh, chỉ số, lỗi lyon): giữ lưới đã lọc, vẫn vẽ được.
            Err(Stop::Failed(_)) => Ok(mesh),
        }
    }

    /// Các vòng khép kín `rings` làm đầu vào của lyon: mọi đỉnh nằm đúng trên nút snap.
    fn from_rings(rings: &[Vec<Node>]) -> Self {
        let mut builder = lyon::path::Path::builder();
        let mut bounds = Bounds::default();
        let mut pieces = Vec::new();
        for ring in rings {
            let points: Vec<_> = ring
                .iter()
                .map(|n| n.map(|v| (v as f64 / SNAP_NODES) as f32))
                .map(|[x, y]| {
                    bounds.add(x, y);
                    point(x, y)
                })
                .collect();
            let span = [pieces.len(), pieces.len() + points.len() - 1];
            for (k, &from) in points.iter().enumerate() {
                if k == 0 {
                    builder.begin(from);
                } else {
                    builder.line_to(from);
                }
                let mut piece = Piece::line(from, points[(k + 1) % points.len()]);
                piece.ring = span;
                pieces.push(piece);
            }
            builder.end(true);
        }
        Self {
            path: builder.build(),
            extent: bounds.extent(),
            steps: pieces.len() as u64,
            subpaths: rings.len() as u64,
            drawn: pieces.len() as u64,
            turns: 0,
            pieces,
        }
    }
}

/// Issue #162: tô lại biên đã snap của một lưới có tam giác lật. Khi tam giác mảnh giữa hai tam giác A và B lật, A và B
/// chồng nhau trên vùng của nó; bỏ nó đi thì mẫu ở đó vẫn bị phủ hai lần, ở độ dịch nào có mẫu rơi vào. Biên của lưới
/// CHƯA lọc (`mesh` cộng `folded`) có số vòng quấn đúng (`1 + 1 − 1`), nên tô nó theo `NonZero` rồi lọc lại cho lưới phủ
/// cùng vùng mà không chồng.
///
/// Chỉ chạy khi bộ lọc có bỏ tam giác, tức chỉ ở một phần nhỏ các lần trượt cache. Công tiêu vào `meter` như một path nữa:
/// phí nền và phí đoạn cho ba cạnh mỗi tam giác (snap, sắp xếp), rồi mô hình tô thường trên các cạnh biên.
fn refill_outline(
    mesh: &Mesh,
    folded: &[[u32; 3]],
    tolerance: f32,
    limits: MeshLimits,
    meter: &mut WorkMeter,
) -> Result<Mesh, Stop> {
    let kept = mesh.indices.as_chunks::<3>().0;
    let sides = 3 * (kept.len() + folded.len()) as u64;
    meter.charge(fill_front_units(sides))?;
    let rings = snapped_outline(&mesh.positions, kept.iter().chain(folded));
    let outline = Prepared::from_rings(&rings);
    let units = outline.check_fill(tolerance, limits, meter)?;
    meter.charge(units)?;
    let options =
        lyon::FillOptions::tolerance(tolerance).with_fill_rule(lyon::path::FillRule::NonZero);
    let mut out = limits.collector();
    lyon::FillTessellator::new()
        .tessellate_path(&outline.path, &options, &mut out)
        .map_err(map_tessellation_error)?;
    let mut refilled = out.finish()?;
    drop_folded_triangles(&mut refilled);
    Ok(refilled)
}

/// Cách vẽ một [`Path`]: tô theo luật, hay vẽ nét theo kiểu.
///
/// Enum `#[non_exhaustive]`: bên ngoài crate `match` phải có nhánh `_`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum PathStyle {
    /// Tô vùng trong theo luật tô.
    Fill(FillRule),
    /// Vẽ nét theo kiểu nét.
    Stroke(StrokeStyle),
}

/// Tên nội bộ cũ của [`PathStyle`] (cache và bộ dựng lưới dùng).
pub(crate) type MeshStyle = PathStyle;

/// Vì sao một lần tessellate không cho lưới.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Stop {
    /// Lỗi tất định theo path, kiểu, scale, tolerance (`Budget`, `InvalidPath`): vào cache.
    Failed(Error),
    /// Hết ngân sách công của khung: không phải lỗi, không vào cache.
    Deferred,
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

#[cfg(test)]
impl Stop {
    /// Lỗi của lần chạy không có ngân sách khung (ở đó không bao giờ hoãn).
    fn into_error(self) -> Error {
        match self {
            Self::Failed(error) => error,
            Self::Deferred => Error::Budget("path tessellation was deferred".into()),
        }
    }
}

/// Đồng hồ công tessellation (WP-PATH 3.5): đơn vị của mô hình công, không đo giờ. Đếm công đã tiêu của khung
/// (`used`, mọi path) và của path đang chạy (`path`, trần `path_cap` = [`U_PATH`]).
#[derive(Debug, Clone)]
pub(crate) struct WorkMeter {
    used: u64,
    budget: Option<u64>,
    exempt: bool,
    path: u64,
    path_cap: u64,
}

impl WorkMeter {
    /// Không có ngân sách khung (offscreen); trần mỗi path [`U_PATH`] vẫn áp.
    pub(crate) fn unlimited() -> Self {
        Self {
            used: 0,
            budget: None,
            exempt: false,
            path: 0,
            path_cap: U_PATH,
        }
    }

    /// Ngân sách khung `budget` đơn vị.
    pub(crate) fn frame(budget: u64) -> Self {
        Self {
            budget: Some(budget),
            ..Self::unlimited()
        }
    }

    /// Không ngân sách, không trần (chỉ test: đo công của path vượt trần).
    #[cfg(test)]
    fn uncapped() -> Self {
        Self {
            path_cap: u64::MAX,
            ..Self::unlimited()
        }
    }

    /// Bắt đầu một path; `exempt` = path được chạy bất kể ngân sách khung (trần [`U_PATH`] vẫn áp).
    pub(crate) fn begin_path(&mut self, exempt: bool) {
        self.exempt = exempt;
        self.path = 0;
    }

    /// Công đã tiêu trong khung.
    pub(crate) fn used(&self) -> u64 {
        self.used
    }

    /// Công đã tiêu của path hiện tại, tính vào trần của path (chỉ test).
    #[cfg(test)]
    pub(crate) fn path_units(&self) -> u64 {
        self.path
    }

    /// `units` đơn vị nữa có vừa ngân sách khung không (path không được miễn); không tính trần của path.
    pub(crate) fn fits_frame(&self, units: u64) -> bool {
        match self.budget {
            Some(budget) if !self.exempt => self.used.saturating_add(units) <= budget,
            _ => true,
        }
    }

    /// Số đơn vị còn tiêu được trước khi chạm trần của path hay ngân sách khung.
    fn allowance(&self) -> u64 {
        let path_left = self.path_cap.saturating_sub(self.path);
        match self.budget {
            Some(budget) if !self.exempt => path_left.min(budget.saturating_sub(self.used)),
            _ => path_left,
        }
    }

    /// `Failed(Budget)` khi `units` đơn vị nữa vượt trần của path; không tiêu gì.
    fn check_path(&self, units: u64) -> Result<(), Stop> {
        if self.path.saturating_add(units) > self.path_cap {
            return Err(Stop::Failed(Error::Budget(format!(
                "path needs more than {} work units to tessellate (the limit of one path)",
                self.path_cap
            ))));
        }
        Ok(())
    }

    /// Tiêu `units` đơn vị: vượt [`U_PATH`] của path ⇒ `Failed(Budget)`; vượt ngân sách khung (path không được
    /// miễn) ⇒ `Deferred`. Không vừa thì không tiêu gì.
    pub(crate) fn charge(&mut self, units: u64) -> Result<(), Stop> {
        self.check_path(units)?;
        if !self.fits_frame(units) {
            return Err(Stop::Deferred);
        }
        self.path += units;
        self.used = self.used.saturating_add(units);
        Ok(())
    }

    /// Như [`Self::charge`] nhưng chỉ tính vào khung, không vào công của path.
    fn charge_frame(&mut self, units: u64) -> Result<(), Stop> {
        if !self.fits_frame(units) {
            return Err(Stop::Deferred);
        }
        self.used = self.used.saturating_add(units);
        Ok(())
    }

    /// Như [`Self::charge`] nhưng chỉ tính vào công của path: kết quả đã có từ lần thử trước, khung không làm lại.
    fn charge_path(&mut self, units: u64) -> Result<(), Stop> {
        self.check_path(units)?;
        self.path += units;
        Ok(())
    }
}

/// Kết quả đếm cặp khi tô.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PairCount {
    /// Cặp đoạn có hộp bao chồng nhau (trừ hai đoạn thẳng chỉ chạm ở đầu mút chung).
    pub(crate) pairs: u64,
    /// Trong `pairs`, cặp xa: mọi cặp trừ hai đoạn liền nhau của một đường con gặp nhau ở một chỗ nối (xem
    /// [`MAX_CROSSING_PAIRS`]).
    pub(crate) far: u64,
    /// Số phép so hộp bao.
    pub(crate) tests: u64,
}

/// Công phần kiểm trước (`check`) và phần lyon (`lyon`) của một path (chỉ test).
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WorkSplit {
    pub(crate) check: u64,
    pub(crate) lyon: u64,
}

/// Công trước khi chạm đoạn nào khi tô `segments` đoạn: `BASE + SEGMENT_FILL · n`.
pub(crate) fn fill_front_units(segments: u64) -> u64 {
    weights::BASE.saturating_add(weights::SEGMENT_FILL.saturating_mul(segments))
}

/// Như [`fill_front_units`] cho nét: `BASE + SEGMENT_STROKE · n`.
pub(crate) fn stroke_front_units(segments: u64) -> u64 {
    weights::BASE.saturating_add(weights::SEGMENT_STROKE.saturating_mul(segments))
}

/// Công phần lyon khi tô: `STEP_FILL · steps + ACTIVITY · A + FAR_PAIR · far + ⌊far²/16⌋`, bão hoà (`far²` tràn
/// `u64` thì cả tổng là `u64::MAX`).
pub(crate) fn fill_lyon_units(steps: u64, activity: u64, far: u64) -> u64 {
    weights::STEP_FILL
        .saturating_mul(steps)
        .saturating_add(weights::ACTIVITY.saturating_mul(activity))
        .saturating_add(weights::FAR_PAIR.saturating_mul(far))
        .saturating_add(far.checked_mul(far).map_or(u64::MAX, |square| square / 16))
}

/// Công phần lyon khi nét: `STEP_STROKE · steps_gốc + EXTRA_STEP · steps_thêm`.
pub(crate) fn stroke_lyon_units(steps: u64, extra: u64) -> u64 {
    weights::STEP_STROKE
        .saturating_mul(steps)
        .saturating_add(weights::EXTRA_STEP.saturating_mul(extra))
}

impl Path {
    /// Số nhận dạng, cấp ở [`PathBuilder::finish`], không bao giờ cấp lại; `clone` giữ nguyên.
    pub(crate) fn id(&self) -> u64 {
        self.data.id
    }

    /// Hộp bao `[min_x, min_y, max_x, max_y]` (dp) của mọi điểm, kể cả điểm điều khiển.
    pub(crate) fn control_bounds(&self) -> [f32; 4] {
        self.data.bounds
    }

    /// Kiểm toạ độ pixel của path ở `scale`: mọi điểm (kể cả điểm điều khiển) nhân `scale` phải hữu hạn và có độ lớn
    /// `≤ MAX_PIXEL_COORD`, nếu không là `InvalidPath`. Phép kiểm DUY NHẤT, dùng chung cho tessellation (`prepare`) và
    /// cull của bộ vẽ: path tràn là lỗi của path dù nằm ngoài clip (WP-PATH b3). Đủ khi kiểm bốn cạnh hộp bao: với
    /// `scale` hữu hạn (cả âm) phép nhân `f32` đơn điệu, nên `x·scale` của mọi điểm nằm giữa `x0·scale` và `x1·scale`.
    pub(crate) fn check_pixel_range(&self, scale: f32) -> Result<(), Error> {
        let [x0, y0, x1, y1] = self.data.bounds;
        let fits = |v: f32| {
            let p = v * scale;
            p.is_finite() && p.abs() <= MAX_PIXEL_COORD
        };
        if [x0, y0, x1, y1].into_iter().all(fits) {
            Ok(())
        } else {
            Err(Error::InvalidPath(format!(
                "path bounds {:?} at scale {scale} are not finite pixel coordinates within \
                 +/-{MAX_PIXEL_COORD}",
                self.data.bounds
            )))
        }
    }

    /// Cạnh lớn hơn (pixel) của hộp bao ở `scale`, đúng số `prepare` tính (nhân `f32` đơn điệu nên min/max đổi chỗ
    /// được với phép nhân), không dựng path lyon.
    pub(crate) fn pixel_extent(&self, scale: f32) -> f64 {
        let [x0, y0, x1, y1] = self.data.bounds;
        let width = f64::from(x1 * scale) - f64::from(x0 * scale);
        let height = f64::from(y1 * scale) - f64::from(y0 * scale);
        width.max(height).max(0.0)
    }

    /// Công của path chia theo lúc tiêu, không trần (chỉ test).
    #[cfg(test)]
    pub(crate) fn work_split(
        &self,
        style: &MeshStyle,
        scale: f32,
        tolerance: f32,
    ) -> Result<WorkSplit, Error> {
        let mut meter = WorkMeter::uncapped();
        meter.begin_path(false);
        let (_, lyon) = self
            .plan(style, scale, tolerance, MeshLimits::DEFAULT, &mut meter)
            .map_err(Stop::into_error)?;
        Ok(WorkSplit {
            check: meter.used(),
            lyon,
        })
    }

    /// Số bản `Path` đang chia dữ liệu này (chỉ test).
    #[cfg(test)]
    pub(crate) fn strong_count(&self) -> usize {
        Arc::strong_count(&self.data)
    }

    /// Số cặp của path ở `scale` (tolerance 0,1), không trần (chỉ test).
    #[cfg(test)]
    pub(crate) fn pair_count_for_test(&self, scale: f32) -> PairCount {
        self.prepare(scale, 0.1)
            .expect("prepared")
            .pair_count::<false>(u64::MAX, &mut WorkMeter::uncapped())
            .expect("count")
    }

    /// Địa chỉ khối dữ liệu dùng chung (chỉ test, móc PA-33).
    #[cfg(test)]
    pub(crate) fn data_address(&self) -> usize {
        Arc::as_ptr(&self.data) as usize
    }
}

/// Chi phí thêm của nét ngoài việc làm phẳng: cung của nối tròn và đầu tròn, mỗi cung xấp xỉ
/// `ceil(sqrt(bán kính / tolerance))` đoạn. Nối tròn có ở mỗi chỗ nối giữa hai đoạn vẽ, và ở chỗ quay gắt (góc giữa
/// hai dây cung liên tiếp từ 90°) trong đường cong, nơi lyon dùng kiểu nối thật; ở các bước làm phẳng khác lyon nối
/// bằng miter (`stroke.rs` của lyon 1.0.23, `fixed_width_step_impl`). Bậc 2 có tối đa 1 chỗ như vậy, bậc 3 tối đa 3
/// (tổng góc quay của chúng dưới 180° và 360°). Trước WP-PATH b2 hàm tính một cung ở MỌI bước làm phẳng, đếm thừa
/// tới 8 lần với nét tròn trên đường cong (b0).
fn stroke_extra_steps(prepared: &Prepared, style: &StrokeStyle, width: f32, tolerance: f32) -> u64 {
    let arc = flatten_steps(f64::from(width) / 2.0, f64::from(tolerance));
    let joins = if style.join == LineJoin::Round {
        prepared
            .drawn
            .saturating_add(prepared.turns)
            .saturating_mul(arc)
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
mod dash_tests;
#[cfg(test)]
mod split_tests;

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
            ..MeshLimits::DEFAULT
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
        // Mã sản phẩm: mọi thứ trước `#[cfg(test)]` của `mod tests` cuối tệp. Mục `#[cfg(test)]` giữa tệp (vd.
        // `WorkMeter::uncapped`) không làm ngắn phạm vi quét.
        let tests = source.rfind("\nmod tests {").expect("mod tests");
        let end = source[..tests]
            .rfind("#[cfg(test)]")
            .expect("#[cfg(test)] của mod tests");
        assert_eq!(source[end..tests].trim(), "#[cfg(test)]");
        let production = &source[..end];
        // Phạm vi quét phải phủ tới cuối mã sản phẩm: mục cuối trước `mod tests` là `Collector::finish`, đứng sau các mục
        // `#[cfg(test)]` giữa tệp.
        assert!(
            production.contains("fn finish(self) -> Result<Mesh, Error>"),
            "phạm vi quét dừng trước cuối mã sản phẩm ({} dòng)",
            production.lines().count()
        );
        let lines: Vec<&str> = production.lines().map(str::trim_start).collect();
        for (i, line) in lines.iter().enumerate() {
            if !line.starts_with("pub ") {
                continue;
            }
            // Doc và thuộc tính ngay trên mục công khai cũng thuộc API công khai.
            let above = lines[..i]
                .iter()
                .rev()
                .take_while(|l| l.starts_with("///") || l.starts_with("#["));
            for text in std::iter::once(line).chain(above) {
                assert!(
                    !text.contains("lyon"),
                    "lyon leaks into the public API: {text}"
                );
            }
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
            ..MeshLimits::DEFAULT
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
            ..MeshLimits::DEFAULT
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
        // Từ D-2 (WP-PATH mục 7) vòng 99.998 đoạn vượt trần công `U_PATH` (tô 34 ms, nét 8 ms ở b0): bị từ chối.
        let fill = measured("circle 99998 fill", || {
            circle.fill_mesh(FillRule::NonZero, 1.0, 0.1)
        });
        assert!(is_work_cap(&fill), "{fill:?}");
        let style = StrokeStyle::new(2.0).expect("style");
        let stroke = measured("circle 99998 stroke", || {
            circle.stroke_mesh(&style, 1.0, 0.1)
        });
        assert!(is_work_cap(&stroke), "{stroke:?}");
        // Vòng 20.000 đoạn: dưới trần, tô và nét được.
        let smaller = self::circle(20_000, 1000.0);
        let fill = measured("circle 20000 fill", || {
            smaller.fill_mesh(FillRule::NonZero, 1.0, 0.1)
        })
        .expect("a smooth outline is not self-intersecting");
        assert!(fill.positions.len() >= 20_000);
        measured("circle 20000 stroke", || {
            smaller.stroke_mesh(&style, 1.0, 0.1)
        })
        .expect("stroke");

        // 3.000 hình chữ nhật rời nhau (12.000 đoạn) và 3.000 đường cong rời nhau. Mỗi đường cong chữ S cắt dây cung của
        // nó (cạnh đóng) ở lòng: một cặp xa mỗi hình (b2 fix2). Hàng cách nhau 45 (cao 40) để hộp bao các hình không chạm
        // nhau (bước 40 làm hộp bao hai hàng chạm ở cạnh: thêm cặp xa, tổng vượt trần cặp trước trần công).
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
            let y = (i / 60) as f32 * 45.0;
            b.move_to(pt(x, y + 20.0))
                .cubic_to(
                    pt(x + 10.0, y),
                    pt(x + 20.0, y + 40.0),
                    pt(x + 30.0, y + 20.0),
                )
                .close();
        }
        let curves = b.finish().expect("path");
        // Ở tolerance nhỏ nhất: 282.000 bước ước lượng, vượt trần bước 2^18 (D-3).
        let result = measured("3000 disjoint curves fill (smallest tolerance)", || {
            curves.fill_mesh(FillRule::NonZero, 1.0, MIN_TOLERANCE)
        });
        assert!(
            matches!(&result, Err(Error::Budget(m)) if m.contains("flattening steps")),
            "{result:?}"
        );
        // Ở tolerance 0,02: ≈ 199.000 bước, dưới trần bước nhưng vượt `U_PATH` (D-2).
        let result = measured("3000 disjoint curves fill (tolerance 0.02)", || {
            curves.fill_mesh(FillRule::NonZero, 1.0, 0.02)
        });
        assert!(is_work_cap(&result), "{result:?}");
        // 1.000 đường cong rời ở tolerance 0,5 (≈ 14.000 bước): dưới trần.
        let mut b = PathBuilder::new();
        for i in 0..1000 {
            let x = (i % 60) as f32 * 40.0;
            let y = (i / 60) as f32 * 45.0;
            b.move_to(pt(x, y + 20.0))
                .cubic_to(
                    pt(x + 10.0, y),
                    pt(x + 20.0, y + 40.0),
                    pt(x + 30.0, y + 20.0),
                )
                .close();
        }
        let fewer = b.finish().expect("path");
        measured("1000 disjoint curves fill (tolerance 0.5)", || {
            fewer.fill_mesh(FillRule::NonZero, 1.0, 0.5)
        })
        .expect("disjoint curves are accepted");
    }

    // ---- Đếm cặp giao nhau khi tô (review #75): cạnh đóng, subpath, đường cong kề ----

    /// Số cặp đoạn chồng hộp bao (không giới hạn) của `path` ở scale 1.
    fn overlapping_pairs_of(path: &Path) -> u64 {
        pair_count_of(path).pairs
    }

    /// Tô với chỉ cho phép `max_pairs` cặp.
    fn fill_with_pair_cap(path: &Path, max_pairs: u64) -> Result<Mesh, Error> {
        let limits = MeshLimits {
            max_crossing_pairs: max_pairs,
            ..MeshLimits::DEFAULT
        };
        path.fill_mesh_limited(FillRule::NonZero, 1.0, 0.1, limits)
    }

    fn polyline(points: &[(f32, f32)], close: bool) -> Path {
        let mut b = PathBuilder::new();
        b.move_to(pt(points[0].0, points[0].1));
        for &(x, y) in &points[1..] {
            b.line_to(pt(x, y));
        }
        if close {
            b.close();
        }
        b.finish().expect("path")
    }

    #[test]
    fn simple_polygons_have_no_overlapping_pairs() {
        // Cạnh kề nhau chỉ chạm ở đầu mút chung, cạnh đối không chồng hộp bao.
        let square = polyline(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], true);
        assert_eq!(overlapping_pairs_of(&square), 0);
        let triangle = polyline(&[(0.0, 0.0), (10.0, 0.0), (5.0, 8.0)], true);
        assert_eq!(overlapping_pairs_of(&triangle), 0);
        // Không `close` tường minh: tô vẫn đóng ngầm, kết quả như nhau.
        let open_square = polyline(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], false);
        assert_eq!(overlapping_pairs_of(&open_square), 0);
    }

    #[test]
    fn closing_edge_crossing_another_segment_is_counted() {
        // P3 -> P0 (cạnh đóng, tường minh hay ngầm định) cắt cạnh P1 -> P2 tại (10, 2.5).
        for close in [true, false] {
            let path = polyline(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (20.0, 5.0)], close);
            assert!(overlapping_pairs_of(&path) >= 1, "close = {close}");
            assert!(
                matches!(fill_with_pair_cap(&path, 0), Err(Error::Budget(_))),
                "close = {close}"
            );
        }
    }

    #[test]
    fn adjacent_segments_of_different_subpaths_are_counted() {
        // Hai subpath liền nhau trong mảng, cắt nhau thành chữ X và không chung đầu mút.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0)).line_to(pt(10.0, 10.0));
        b.move_to(pt(0.0, 10.0)).line_to(pt(10.0, 0.0));
        let path = b.finish().expect("path");
        assert!(overlapping_pairs_of(&path) >= 1);
        assert!(matches!(
            fill_with_pair_cap(&path, 0),
            Err(Error::Budget(_))
        ));
    }

    #[test]
    fn adjacent_curves_are_counted_as_pairs_but_not_as_far_pairs() {
        // Hai Bézier kề nhau, chung đầu mút (10, 20) nhưng hộp bao chồng nhau xa hơn điểm đó: một cặp, không phải
        // cặp xa. Trần cặp tính trên cặp xa (D-3), nên trần 0 không từ chối.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .cubic_to(pt(30.0, 0.0), pt(30.0, 20.0), pt(10.0, 20.0))
            .cubic_to(pt(15.0, 20.0), pt(25.0, 15.0), pt(30.0, 10.0));
        let path = b.finish().expect("path");
        let count = pair_count_of(&path);
        assert!(count.pairs >= 1, "{count:?}");
        assert_eq!(count.far, 0, "{count:?}");
        assert!(fill_with_pair_cap(&path, 0).is_ok());
    }

    #[test]
    fn lines_folding_back_over_each_other_are_counted_but_touching_lines_are_not() {
        // A -> B -> A' với A' nằm trên đoạn AB: hai đoạn chồng lên nhau (cùng chung đầu mút B).
        let fold = polyline(&[(0.0, 0.0), (10.0, 0.0), (5.0, 0.0)], false);
        assert!(overlapping_pairs_of(&fold) >= 1);
        // Hai đoạn chung đầu mút nhưng không chồng nhau: không tính.
        let corner = polyline(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], false);
        assert_eq!(overlapping_pairs_of(&corner), 0);
    }

    /// Vòng tròn bán kính 1000 từ `count` cung Bézier bậc 3 nối tiếp (mỗi chỗ nối là một cặp kề).
    fn arc_chain(count: usize) -> Path {
        let step = std::f32::consts::TAU / count as f32;
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        let at = |a: f32| pt(1000.0 + 1000.0 * a.cos(), 1000.0 + 1000.0 * a.sin());
        let mut b = PathBuilder::new();
        b.move_to(at(0.0));
        for i in 0..count {
            let (a0, a1) = (i as f32 * step, (i + 1) as f32 * step);
            // Điểm cuối của cung cuối đúng bằng điểm đầu: không có cạnh đóng ngắn tí hon, vốn làm cung đầu và cung
            // cuối thành một cặp xa.
            let (p0, p3) = (at(a0), if i + 1 == count { at(0.0) } else { at(a1) });
            let c1 = pt(p0.x - k * 1000.0 * a0.sin(), p0.y + k * 1000.0 * a0.cos());
            let c2 = pt(p3.x + k * 1000.0 * a1.sin(), p3.y - k * 1000.0 * a1.cos());
            b.cubic_to(c1, c2, p3);
        }
        b.close();
        b.finish().expect("path")
    }

    #[test]
    fn stress_chain_of_adjacent_curves_is_limited_by_work_not_pairs() {
        // Mỗi chỗ nối hai Bézier là một cặp nhưng không phải cặp xa, nên trần cặp (tính trên cặp xa, D-3) không
        // chạm. Chuỗi 70.000 cung bị trần công `U_PATH` từ chối (D-2), không phải trần cặp.
        let ok = arc_chain(20_000);
        let count = pair_count_of(&ok);
        eprintln!("stress arc chain 20000: {count:?}");
        assert_eq!(count.far, 0);
        measured("arc chain 20000 fill", || {
            ok.fill_mesh(FillRule::NonZero, 1.0, 0.5)
        })
        .expect("20,000 adjacent curves are within the work cap");
        let too_many = arc_chain(70_000);
        let count = pair_count_of(&too_many);
        eprintln!("stress arc chain 70000: {count:?}");
        assert_eq!(count.far, 0);
        assert!(count.pairs > MAX_CROSSING_PAIRS);
        let result = measured("arc chain 70000 fill", || {
            too_many.fill_mesh(FillRule::NonZero, 1.0, 0.5)
        });
        assert!(is_work_cap(&result), "{result:?}");
    }

    // ---- WP-PATH b2: PathId, hộp bao, mô hình công, trần mới (D-1..D-3), lọc I-P8 ----

    /// Số cặp (kể cả cặp xa) của `path` ở scale 1, không giới hạn.
    fn pair_count_of(path: &Path) -> PairCount {
        path.prepare(1.0, 0.1)
            .expect("prepared")
            .pair_count::<false>(u64::MAX, &mut WorkMeter::uncapped())
            .expect("count")
    }

    /// `Err(Budget)` của trần công [`U_PATH`] (không phải trần khác).
    fn is_work_cap(result: &Result<Mesh, Error>) -> bool {
        matches!(result, Err(Error::Budget(m)) if m.contains("work units"))
    }

    fn circle(n: usize, radius: f32) -> Path {
        let mut b = PathBuilder::new();
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let p = pt(radius + radius * a.cos(), radius + radius * a.sin());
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
    fn clone_keeps_the_id_and_every_finish_gets_a_new_one() {
        let a = simple_square();
        let b = simple_square();
        assert_eq!(a.clone().id(), a.id());
        assert_ne!(a.id(), b.id());
        let mut builder = PathBuilder::new();
        add_polygon(&mut builder, &square(0.0, 0.0, 5.0, true));
        let (c, d) = (
            builder.finish().expect("path"),
            builder.finish().expect("path"),
        );
        assert_ne!(c.id(), d.id(), "hai lần finish là hai path");
    }

    #[test]
    fn equality_uses_the_id_first_then_the_content() {
        let a = simple_square();
        // Cùng nội dung, khác id: vẫn bằng nhau (so nội dung, không so id).
        assert_eq!(a, simple_square());
        assert_eq!(a, a.clone());
        let mut other = PathBuilder::new();
        add_polygon(&mut other, &square(0.0, 0.0, 99.0, true));
        assert_ne!(a, other.finish().expect("path"));
    }

    #[test]
    fn control_bounds_cover_control_points_and_match_the_prepared_extent() {
        let mut b = PathBuilder::new();
        b.move_to(pt(-3.0, 2.0))
            .cubic_to(pt(40.0, -20.0), pt(-10.0, 70.0), pt(5.0, 5.0))
            .move_to(pt(100.0, 1.0));
        b.line_to(pt(101.0, 2.0));
        let path = b.finish().expect("path");
        assert_eq!(path.control_bounds(), [-10.0, -20.0, 101.0, 70.0]);
        for scale in [1.0, 1.25, 1.5, 2.0, 3.7] {
            let prepared = path.prepare(scale, 1.0).expect("prepared");
            assert_eq!(path.pixel_extent(scale), prepared.extent, "{scale}");
        }
    }

    #[test]
    fn work_units_saturate() {
        assert_eq!(fill_front_units(u64::MAX), u64::MAX);
        assert_eq!(stroke_front_units(u64::MAX), u64::MAX);
        assert_eq!(fill_lyon_units(u64::MAX, 0, 0), u64::MAX);
        assert_eq!(fill_lyon_units(0, u64::MAX, 0), u64::MAX);
        assert_eq!(fill_lyon_units(0, 0, u64::MAX), u64::MAX);
        assert_eq!(fill_lyon_units(0, 0, 1 << 40), u64::MAX, "far² bão hoà");
        assert_eq!(stroke_lyon_units(u64::MAX, u64::MAX), u64::MAX);
        // Số nhỏ: đúng công thức của mục 7.
        assert_eq!(fill_front_units(10), 8_000 + 1_500);
        assert_eq!(stroke_front_units(10), 8_000 + 1_000);
        assert_eq!(fill_lyon_units(10, 100, 8), 2_200 + 700 + 10_400 + 4);
        assert_eq!(stroke_lyon_units(10, 7), 1_000 + 210);
        // Đồng hồ không tràn khi cộng gần trần.
        let mut meter = WorkMeter::frame(u64::MAX);
        meter.begin_path(false);
        assert!(matches!(
            meter.charge(u64::MAX),
            Err(Stop::Failed(Error::Budget(_)))
        ));
        assert_eq!(meter.used(), 0);
    }

    #[test]
    fn overlap_count_stops_at_the_remaining_budget() {
        let path = star(61, 30, 500.0);
        let prepared = path.prepare(1.0, 0.1).expect("prepared");
        let full = prepared
            .pair_count::<false>(u64::MAX, &mut WorkMeter::unlimited())
            .expect("count");
        assert!(full.tests > 100, "{full:?}");
        let tests_units = full.tests * weights::TEST;
        // Ngân sách đủ đúng số phép so: chạy hết, tiêu đúng chừng đó.
        let mut meter = WorkMeter::frame(tests_units);
        meter.begin_path(false);
        assert_eq!(prepared.pair_count::<false>(u64::MAX, &mut meter), Ok(full));
        assert_eq!(meter.used(), tests_units);
        // Thiếu một đơn vị: dừng trước phép so làm vượt, phần đã chạy vẫn tính.
        let mut meter = WorkMeter::frame(tests_units - 1);
        meter.begin_path(false);
        assert_eq!(
            prepared.pair_count::<false>(u64::MAX, &mut meter),
            Err(Stop::Deferred)
        );
        assert_eq!(meter.used(), (full.tests - 1) * weights::TEST);
        // Path được miễn (đầu tiên của khung) bỏ qua ngân sách khung.
        let mut meter = WorkMeter::frame(0);
        meter.begin_path(true);
        assert_eq!(prepared.pair_count::<false>(u64::MAX, &mut meter), Ok(full));
        assert_eq!(meter.used(), tests_units);
    }

    #[test]
    fn pair_cap_counts_only_far_pairs() {
        assert_eq!(MAX_CROSSING_PAIRS, 4_096);
        // Chuỗi cung kề nhau: nhiều cặp, không cặp xa nào; trần 0 không từ chối.
        let chain = arc_chain(100);
        let count = pair_count_of(&chain);
        assert!(count.pairs >= 100, "{count:?}");
        assert_eq!(count.far, 0);
        assert!(fill_with_pair_cap(&chain, 0).is_ok());
        // Chữ X (hai đường con, mỗi đường con khi tô có thêm cạnh đóng ngược lại): 2 × 2 = 4 cặp xa; trần 3 từ
        // chối, trần 4 nhận.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0)).line_to(pt(10.0, 10.0));
        b.move_to(pt(0.0, 10.0)).line_to(pt(10.0, 0.0));
        let cross = b.finish().expect("path");
        assert_eq!(pair_count_of(&cross).far, 4);
        assert!(matches!(
            fill_with_pair_cap(&cross, 3),
            Err(Error::Budget(_))
        ));
        assert!(fill_with_pair_cap(&cross, 4).is_ok());
    }

    #[test]
    fn a_curve_and_its_chord_that_cross_are_a_far_pair() {
        // Bézier bậc 3 từ (0, 0) tới (30, 0), điểm điều khiển (10, 10), (20, −10): cắt dây cung (cạnh đóng, cùng hai đầu
        // mút) ở lòng, tại (15, 0). Chung đầu mút không loại được cặp này.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .cubic_to(pt(10.0, 10.0), pt(20.0, -10.0), pt(30.0, 0.0))
            .close();
        let path = b.finish().expect("path");
        assert_eq!(pair_count_of(&path).far, 1);
        assert!(matches!(
            fill_with_pair_cap(&path, 0),
            Err(Error::Budget(_))
        ));
    }

    /// `k` cánh hoa từ cùng một tâm: mỗi cánh là một đường con gồm Bézier bậc 3 từ tâm ra và cạnh đóng về tâm; điểm
    /// điều khiển lệch ±1,2 rad nên các cánh cắt nhau ở lòng. Mọi đoạn chung đầu mút ở tâm.
    fn fan(k: usize) -> Path {
        let hub = pt(500.0, 500.0);
        let at = |a: f32| pt(500.0 + 400.0 * a.cos(), 500.0 + 400.0 * a.sin());
        let mut b = PathBuilder::new();
        for i in 0..k {
            let a = i as f32 / k as f32 * std::f32::consts::TAU;
            b.move_to(hub)
                .cubic_to(at(a + 1.2), at(a - 1.2), at(a))
                .close();
        }
        b.finish().expect("path")
    }

    #[test]
    fn curves_fanning_out_of_one_vertex_are_far_pairs() {
        // Mọi hộp bao chứa tâm nên mọi cặp đoạn chồng hộp bao. Cặp xa: mỗi cánh một cặp (đường cong với dây cung của nó,
        // chung cả hai đầu mút), mọi cặp hai đường cong của hai cánh, mọi cặp đường cong với cạnh đóng của cánh khác:
        // `k + 3·k(k − 1)/2`. Hai cạnh đóng chỉ chạm nhau ở tâm: không tính.
        let small = fan(40);
        assert_eq!(pair_count_of(&small).far, 40 + 3 * 40 * 39 / 2);
        measured("fan 40 fill", || {
            small.fill_mesh(FillRule::NonZero, 1.0, 0.1)
        })
        .expect("2.380 far pairs are within the pair cap");
        // 100 cánh: 14.950 cặp xa, trên trần 4.096: bị từ chối ở bước đếm, trước khi gọi lyon.
        let big = fan(100);
        assert_eq!(pair_count_of(&big).far, 100 + 3 * 100 * 99 / 2);
        let result = measured("fan 100 fill", || {
            big.fill_mesh(FillRule::NonZero, 1.0, 0.1)
        });
        assert!(
            matches!(&result, Err(Error::Budget(m)) if m.contains("overlapping pairs")),
            "{result:?}"
        );
    }

    #[test]
    fn lines_sharing_an_endpoint_are_far_only_when_they_overlap() {
        // Hai tam giác chung đỉnh (0, 0), quay về hai phía: các cạnh thẳng chung đầu mút chỉ chạm nhau ở đó.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .line_to(pt(10.0, 0.0))
            .line_to(pt(10.0, 10.0))
            .close();
        b.move_to(pt(0.0, 0.0))
            .line_to(pt(-10.0, 0.0))
            .line_to(pt(-10.0, -10.0))
            .close();
        let touching = b.finish().expect("path");
        assert_eq!(pair_count_of(&touching).far, 0);
        // Tam giác thứ hai dùng lại đúng cạnh (0, 0)–(10, 0) của tam giác thứ nhất (chồng khít, chung cả hai đầu mút, không
        // liền nhau trong path): cặp xa. Hai cặp xa khác là cạnh chéo của tam giác này chạm góc hộp bao của cạnh đứng tam
        // giác kia ở (10, 0), không chung đầu mút: 3.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0))
            .line_to(pt(10.0, 0.0))
            .line_to(pt(10.0, 10.0))
            .close();
        b.move_to(pt(0.0, 0.0))
            .line_to(pt(10.0, 0.0))
            .line_to(pt(10.0, -10.0))
            .close();
        let shared_edge = b.finish().expect("path");
        assert_eq!(pair_count_of(&shared_edge).far, 3);
    }

    #[test]
    fn flatten_step_cap_is_two_to_the_eighteenth() {
        assert_eq!(MAX_FLATTEN_STEPS, 1 << 18);
        // ≈ 274.000 bước ước lượng: dưới trần cũ 2^21, trên trần mới; bị từ chối bởi trần bước, trước mọi phép
        // đếm khác.
        let path = many_curves(2_000, 200.0);
        let steps = path.prepare(1.0, 0.05).expect("prepared").steps;
        assert!(steps > 1 << 18 && steps < 1 << 21, "{steps}");
        let result = path.fill_mesh(FillRule::NonZero, 1.0, 0.05);
        assert!(
            matches!(&result, Err(Error::Budget(m)) if m.contains("flattening steps")),
            "{result:?}"
        );
    }

    #[test]
    fn work_cap_rejects_paths_above_u_path() {
        // Vòng tròn 99.998 đoạn: không chạm trần thô nào, nhưng công vượt `U_PATH` (tô và nét).
        let big = circle(MAX_PATH_SEGMENTS - 2, 1000.0);
        let fill = MeshStyle::Fill(FillRule::NonZero);
        let split = big.work_split(&fill, 1.0, 0.1).expect("split");
        assert!(split.check + split.lyon > U_PATH, "{split:?}");
        assert!(is_work_cap(&big.fill_mesh(FillRule::NonZero, 1.0, 0.1)));
        let style = StrokeStyle::new(2.0).expect("style");
        let split = big
            .work_split(&MeshStyle::Stroke(style), 1.0, 0.1)
            .expect("split");
        assert!(split.check + split.lyon > U_PATH, "{split:?}");
        assert!(is_work_cap(&big.stroke_mesh(&style, 1.0, 0.1)));
        // Vòng 20.000 đoạn: dưới trần, tô và nét được.
        let small = circle(20_000, 1000.0);
        let split = small.work_split(&fill, 1.0, 0.1).expect("split");
        assert!(split.check + split.lyon <= U_PATH, "{split:?}");
        assert!(small.fill_mesh(FillRule::NonZero, 1.0, 0.1).is_ok());
        assert!(small.stroke_mesh(&style, 1.0, 0.1).is_ok());
    }

    #[test]
    fn tessellate_charges_exactly_the_work_split() {
        let path = star(31, 15, 100.0);
        for style in [
            MeshStyle::Fill(FillRule::NonZero),
            MeshStyle::Stroke(StrokeStyle::new(3.0).expect("style")),
        ] {
            let split = path.work_split(&style, 1.25, 0.05).expect("split");
            let mut meter = WorkMeter::unlimited();
            meter.begin_path(false);
            path.tessellate(&style, 1.25, 0.05, &mut meter)
                .expect("mesh");
            assert_eq!(meter.path_units(), split.check + split.lyon, "{style:?}");
            assert_eq!(meter.used(), meter.path_units());
            // Ngân sách khung thiếu phần lyon: hoãn, chỉ tiêu phần kiểm trước.
            let mut meter = WorkMeter::frame(split.check + split.lyon - 1);
            meter.begin_path(false);
            assert_eq!(
                path.tessellate(&style, 1.25, 0.05, &mut meter),
                Err(Stop::Deferred)
            );
            assert_eq!(meter.used(), split.check, "{style:?}");
        }
    }

    /// `A` đếm thô (O(V·E)) theo định nghĩa của b0: Σ qua đỉnh, số cạnh có `y_min < y < y_max`.
    fn brute_activity(points: &[(f32, f32)]) -> u64 {
        let mut a = 0;
        for &(_, y) in points {
            for i in 0..points.len() {
                let (y0, y1) = (points[i].1, points[(i + 1) % points.len()].1);
                if y0.min(y1) < y && y < y0.max(y1) {
                    a += 1;
                }
            }
        }
        a
    }

    #[test]
    fn sweep_activity_matches_a_brute_force_count() {
        let triangle = [(0.0, 0.0), (10.0, 5.0), (0.0, 10.0)];
        let path = polyline(&triangle, true);
        let prepared = path.prepare(1.0, 0.1).expect("prepared");
        assert_eq!(prepared.sweep_activity(0.1), 1);
        let mut state = 0x5eed_a11c_u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 40) as f32 / (1u64 << 24) as f32
        };
        for case in 0..50 {
            let n = 3 + case * 7;
            let points: Vec<(f32, f32)> = (0..n)
                .map(|_| ((next() * 200.0).round(), (next() * 200.0).round()))
                .collect();
            let path = polyline(&points, true);
            let prepared = path.prepare(1.0, 0.1).expect("prepared");
            assert_eq!(
                prepared.sweep_activity(0.1),
                brute_activity(&points),
                "ca {case}"
            );
        }
    }

    #[test]
    fn round_join_estimate_counts_joins_not_flattening_steps() {
        // 1.000 cubic nối nhau, nét Round/Round rộng 2 dp ở scale 2, tolerance 0,05 (bench b0 `bez1000 s2 t0,05`):
        // cung 7 đoạn; nối ở 1.000 chỗ nối đoạn + 3 chỗ quay gắt mỗi cubic, cộng hai đầu.
        let mut b = PathBuilder::new();
        b.move_to(pt(0.0, 0.0));
        for i in 0..1_000 {
            let x = i as f32 * 10.0;
            b.cubic_to(pt(x + 3.0, 8.0), pt(x + 7.0, -8.0), pt(x + 10.0, 0.0));
        }
        let path = b.finish().expect("path");
        let style = StrokeStyle::new(2.0)
            .expect("style")
            .with_join(LineJoin::Round)
            .with_cap(LineCap::Round);
        let prepared = path.prepare(2.0, 0.05).expect("prepared");
        let arc = flatten_steps(2.0, 0.05);
        assert_eq!(arc, 7);
        assert!(prepared.steps > 4_000, "{}", prepared.steps);
        assert_eq!(
            stroke_extra_steps(&prepared, &style, 4.0, 0.05),
            (1_000 + 3 * 1_000) * arc + 2 * arc
        );
        // Polyline: một nối mỗi đoạn vẽ, không đổi so với trước.
        let line = polyline(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)], false);
        let prepared = line.prepare(2.0, 0.05).expect("prepared");
        assert_eq!(
            stroke_extra_steps(&prepared, &style, 4.0, 0.05),
            3 * arc + 2 * arc
        );
    }

    /// Hướng của tam giác `[a, b, c]` sau khi snap toạ độ pixel về lưới `1/256` (như GPU, b0 (5)).
    fn snapped_orientation(mesh: &Mesh, t: &[u32]) -> i128 {
        let p = |i: u32| {
            let q = mesh.positions[i as usize];
            q.map(|v| (f64::from(v) * 256.0).round_ties_even() as i128)
        };
        let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    }

    /// Ca 1767 của bộ sinh I-P8: tô `EvenOdd` ở 2x thì bộ lọc bỏ tam giác, nên biên được tô lại (issue #162).
    fn folded_path() -> Path {
        let mut b = PathBuilder::new();
        b.move_to(pt(22.0, 7.5))
            .line_to(pt(17.212_56, 8.325_42))
            .line_to(pt(7.5, 10.0))
            .line_to(pt(5.5, 24.0));
        b.finish().expect("path")
    }

    /// Lưới của [`folded_path`] và công đã tiêu với đồng hồ `meter`.
    fn fill_folded(mut meter: WorkMeter, exempt: bool) -> (Result<Mesh, Stop>, u64) {
        meter.begin_path(exempt);
        let style = MeshStyle::Fill(FillRule::EvenOdd);
        let mesh = folded_path().tessellate(&style, 2.0, 0.05, &mut meter);
        (mesh, meter.path_units())
    }

    /// Công của [`folded_path`] khi chưa kể lượt tô lại biên.
    fn first_pass_units() -> u64 {
        let split = folded_path()
            .work_split(&MeshStyle::Fill(FillRule::EvenOdd), 2.0, 0.05)
            .expect("split");
        split.check + split.lyon
    }

    #[test]
    fn refill_work_counts_against_the_frame_budget() {
        let (mesh, units) = fill_folded(WorkMeter::unlimited(), false);
        assert!(mesh.is_ok() && units > first_pass_units(), "{units}");
        assert_eq!(
            fill_folded(WorkMeter::frame(units), false),
            (mesh.clone(), units)
        );
        // Thiếu một đơn vị: hoãn, không trả lưới chưa tô lại (lưới trong cache không được phụ thuộc ngân sách khung).
        let (deferred, used) = fill_folded(WorkMeter::frame(units - 1), false);
        assert_eq!(deferred, Err(Stop::Deferred));
        assert!((first_pass_units()..units).contains(&used), "{used}");
        assert_eq!(fill_folded(WorkMeter::frame(1), true), (mesh, units));
    }

    #[test]
    fn refill_over_the_path_cap_keeps_the_filtered_mesh() {
        let (refilled, _) = fill_folded(WorkMeter::unlimited(), false);
        let cap = first_pass_units();
        let capped = WorkMeter {
            path_cap: cap,
            ..WorkMeter::unlimited()
        };
        let (kept, used) = fill_folded(capped, false);
        assert_eq!(used, cap);
        let kept = kept.expect("path vẽ được trước đây vẫn vẽ được");
        assert!(!kept.indices.is_empty());
        assert_ne!(Ok(kept), refilled);
    }

    #[test]
    fn fill_meshes_keep_one_orientation_after_snapping() {
        // Hai ca rút gọn của b1 (mục 10): ca 705 (NonZero, 1,25x, hai tam giác mảnh chung cạnh cùng phía) và ca
        // 1767 (EvenOdd, 2x, tam giác mảnh đổi chiều khi snap). Sau lọc I-P8 không còn tam giác ngược chiều
        // sau snap (tam giác diện tích 0 được giữ).
        let mut b = PathBuilder::new();
        b.move_to(pt(22.5, 11.5))
            .move_to(pt(31.5, 10.5))
            .line_to(pt(21.805_128, 15.720_316))
            .line_to(pt(5.5, 24.5))
            .line_to(pt(2.0, 35.5));
        let case_705 = b.finish().expect("path");
        let case_1767 = folded_path();
        for (path, rule, scale) in [
            (&case_705, FillRule::NonZero, 1.25),
            (&case_1767, FillRule::EvenOdd, 2.0),
        ] {
            let mesh = path.fill_mesh(rule, scale, 0.05).expect("mesh");
            let signs: Vec<i128> = mesh
                .indices
                .chunks(3)
                .map(|t| snapped_orientation(&mesh, t).signum())
                .collect();
            // Tam giác diện tích 0 sau snap không phủ mẫu nào nên được giữ; mọi tam giác còn lại cùng một hướng.
            let covering: Vec<i128> = signs.iter().copied().filter(|&s| s != 0).collect();
            assert!(!covering.is_empty());
            assert!(
                covering.iter().all(|&s| s == covering[0]),
                "{rule:?} {scale}: {signs:?}"
            );
        }
    }
}
