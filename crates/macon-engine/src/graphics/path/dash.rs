//! Nét đứt (WP-PATH 3.16): mẫu nét/khoảng của [`StrokeStyle`](super::StrokeStyle) và phép cắt path thành từng nét ở
//! pixel vật lý, trước khi lyon dựng lưới.

use lyon_tessellation as lyon;
use lyon_tessellation::geom::{CubicBezierSegment, LineSegment, QuadraticBezierSegment};
use lyon_tessellation::path::PathEvent;

use super::{Prepared, Stop, WorkMeter, flatten_steps, polygon_length, weights};
use crate::error::Error;

/// Số nét tối đa của một path (mọi đường con); vượt thì `Error::Budget` trước khi cắt.
pub(super) const MAX_DASHES: u64 = 1 << 14;
/// Nét hay khoảng ngắn nhất (pixel vật lý). Tolerance lớn hơn số này thì lấy tolerance: lyon gộp hai điểm cách nhau dưới
/// `tolerance / √2`.
const MIN_DASH_PX: f64 = 0.125;
/// Sai số độ dài cung (pixel) khi tìm đầu nét trên đường cong.
const LENGTH_ERROR_PX: f64 = 1.0e-4;

/// Dash pattern of a stroke (**Experimental**): a drawn `length`, then a `gap`, repeated along the path.
///
/// Set it with [`StrokeStyle::with_dash`](super::StrokeStyle::with_dash). Lengths are in dp, measured along the path
/// (arc length on curves). Every contour starts the pattern again. On a closed contour, a dash that runs into the start
/// point is joined to the dash that begins there. The pattern is not stretched to fit the contour.
///
/// Both ends of every dash get the [`LineCap`](super::LineCap) of the stroke. `Round` and `Square` caps extend each dash
/// by half the stroke width at both ends, so they shorten the visible gap by the stroke width.
///
/// # Limits
/// A path that breaks one of these limits is not drawn and counts in `Diagnostics::paths_dropped`:
/// - `length` and `gap` must each cover at least 1/8 physical pixel (more on paths over about 130,000 pixels wide);
/// - one path can have at most 16,384 dashes, including those outside the view, and the work of cutting and drawing
///   them counts toward the work limit of one path. `OffscreenRenderer::render` returns `Error::Budget` for these.
///
/// ```
/// use macon_engine::graphics::path::{Dash, StrokeStyle};
///
/// let dash = Dash::new(8.0, 4.0)?;
/// let stroke = StrokeStyle::new(2.0)?.with_dash(dash);
/// assert_eq!(stroke.dash, Some(dash));
/// // The offset wraps around after one length and gap.
/// assert_eq!(dash.with_offset(15.0)?, dash.with_offset(3.0)?);
/// assert!(Dash::new(8.0, 0.0).is_err());
/// # Ok::<(), macon_engine::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dash {
    length: f32,
    gap: f32,
    /// Trong `[0, length + gap)`, không bao giờ là `-0.0` (bit của nó nằm trong khoá cache).
    offset: f32,
}

impl Dash {
    /// Dashes of `length` dp separated by `gap` dp, starting with a full dash.
    ///
    /// Returns [`Error::InvalidPath`] unless both are finite and greater than zero. For a solid stroke, leave
    /// [`StrokeStyle::dash`](super::StrokeStyle::dash) at `None`.
    pub fn new(length: f32, gap: f32) -> Result<Self, Error> {
        for (name, value) in [("length", length), ("gap", gap)] {
            if !value.is_finite() || value <= 0.0 {
                return Err(Error::InvalidPath(format!(
                    "dash {name} {value} must be finite and positive"
                )));
            }
        }
        Ok(Self {
            length,
            gap,
            offset: 0.0,
        })
    }

    /// Starts the pattern `offset` dp into itself, like `stroke-dashoffset` in SVG: a growing offset moves the dashes
    /// toward the start of the path. Negative values are allowed.
    ///
    /// The offset wraps around after `length + gap`. Each different offset builds a new mesh for the path, so an
    /// animation that repeats a few fixed offsets is cheaper than one that never repeats.
    ///
    /// Returns [`Error::InvalidPath`] if `offset` is not finite.
    pub fn with_offset(mut self, offset: f32) -> Result<Self, Error> {
        if !offset.is_finite() {
            return Err(Error::InvalidPath(format!(
                "dash offset {offset} must be finite"
            )));
        }
        let period = f64::from(self.length) + f64::from(self.gap);
        let wrapped = f64::from(offset).rem_euclid(period) as f32;
        // Làm tròn về `f32` có thể chạm chu kỳ; `rem_euclid(-0.0)` là `-0.0`.
        self.offset = if wrapped > 0.0 && f64::from(wrapped) < period {
            wrapped
        } else {
            0.0
        };
        Ok(self)
    }

    /// Bit của mẫu cho khoá cache lưới. `length > 0` nên không mẫu nào trùng `[0; 3]` (nét liền).
    pub(crate) fn key_bits(&self) -> [u32; 3] {
        [self.length, self.gap, self.offset].map(f32::to_bits)
    }

    /// Mẫu ở pixel vật lý. `InvalidPath` khi nét hay khoảng nhỏ hơn `max(MIN_DASH_PX, tolerance)`. Tessellation và cull
    /// (`gpu::path`) cùng gọi hàm này, như [`stroke_pixel_width`](super::stroke_pixel_width).
    pub(crate) fn pixels(&self, scale: f32, tolerance: f32) -> Result<DashPixels, Error> {
        let min = MIN_DASH_PX.max(f64::from(tolerance));
        let [length, gap, phase] =
            [self.length, self.gap, self.offset].map(|v| f64::from(v) * f64::from(scale));
        for (name, value, pixels) in [("length", self.length, length), ("gap", self.gap, gap)] {
            if pixels < min {
                return Err(Error::InvalidPath(format!(
                    "dash {name} {value} at scale {scale} is {pixels} pixels, below the minimum of {min}"
                )));
            }
        }
        Ok(DashPixels {
            length,
            period: length + gap,
            phase,
        })
    }
}

/// [`Dash`] ở pixel vật lý. Nét thứ `k` của một đường con phủ `[k · period − phase, k · period − phase + length)`.
pub(crate) struct DashPixels {
    length: f64,
    period: f64,
    /// Trong `[0, period)`.
    phase: f64,
}

impl DashPixels {
    /// Số nét bắt đầu trước cuối một đường con dài `total`, kể cả nét đầu dù pha đặt nó nằm hẳn trước điểm đầu.
    fn count(&self, total: f64) -> u64 {
        ((total + self.phase) / self.period).ceil() as u64
    }

    /// Phần của nét thứ `k` nằm trên đường con dài `total`; `end <= start` khi không có phần nào.
    fn span(&self, k: u64, total: f64) -> (f64, f64) {
        let start = k as f64 * self.period - self.phase;
        (start.max(0.0), (start + self.length).min(total))
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Line(LineSegment<f64>),
    Quadratic(QuadraticBezierSegment<f64>),
    Cubic(CubicBezierSegment<f64>),
}

/// Một đoạn của đường con, có độ dài cung (pixel) lớn hơn 0.
struct Curve {
    shape: Shape,
    /// Độ dài đường con trước đoạn này.
    start: f64,
    length: f64,
    /// Độ dài từ đầu đoạn tới cuối mỗi bước tham số đều nhau; rỗng với đoạn thẳng.
    steps: Vec<f64>,
}

impl Curve {
    fn new(shape: Shape, start: f64, steps: u64) -> Self {
        let mut curve = Self {
            shape,
            start,
            length: 0.0,
            steps: Vec::new(),
        };
        if let Shape::Line(line) = shape {
            curve.length = line.length();
        } else {
            for i in 0..steps {
                let [from, to] = [i, i + 1].map(|i| i as f64 / steps as f64);
                curve.length += curve.length_between(from, to);
                curve.steps.push(curve.length);
            }
        }
        curve
    }

    /// Độ lớn đạo hàm theo tham số.
    fn speed(&self, t: f64) -> f64 {
        match &self.shape {
            Shape::Line(_) => self.length,
            Shape::Quadratic(curve) => curve.derivative(t).length(),
            Shape::Cubic(curve) => curve.derivative(t).length(),
        }
    }

    /// Độ dài cung giữa hai tham số: cầu phương Gauss-Legendre 5 điểm.
    fn length_between(&self, from: f64, to: f64) -> f64 {
        const NODES: [(f64, f64); 5] = [
            (0.0, 0.568_888_888_888_888_9),
            (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
            (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
            (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
            (0.906_179_845_938_664, 0.236_926_885_056_189_1),
        ];
        let (middle, half) = ((from + to) / 2.0, (to - from) / 2.0);
        half * NODES
            .iter()
            .map(|&(x, weight)| weight * self.speed(middle + half * x))
            .sum::<f64>()
    }

    /// Tham số ở cách đầu đoạn `s` pixel dọc theo đoạn.
    fn parameter_at(&self, s: f64) -> f64 {
        if s <= 0.0 {
            return 0.0;
        }
        if s >= self.length {
            return 1.0;
        }
        if self.steps.is_empty() {
            return s / self.length;
        }
        // `s < length = steps[cuối]`, nên `i` luôn trong bảng.
        let i = self.steps.partition_point(|&end| end < s);
        let before = if i == 0 { 0.0 } else { self.steps[i - 1] };
        let count = self.steps.len() as f64;
        let from = i as f64 / count;
        let (mut low, mut high) = (from, (i + 1) as f64 / count);
        let mut t = low + (high - low) * (s - before) / (self.steps[i] - before);
        // Newton; bước ra ngoài khoảng đang kẹp (tốc độ gần 0) thì chia đôi.
        for _ in 0..32 {
            let error = before + self.length_between(from, t) - s;
            if error.abs() < LENGTH_ERROR_PX {
                break;
            }
            if error > 0.0 {
                high = t;
            } else {
                low = t;
            }
            let next = t - error / self.speed(t);
            t = if next > low && next < high {
                next
            } else {
                (low + high) / 2.0
            };
        }
        t
    }
}

/// Một đường con đã đo.
#[derive(Default)]
struct Contour {
    curves: Vec<Curve>,
    length: f64,
    closed: bool,
    /// Đoạn cuối của `curves` là cạnh đóng mà lyon tự thêm.
    implied_closing: bool,
}

impl Contour {
    /// Thêm một đoạn, trừ khi nó dài 0.
    fn push(&mut self, shape: Shape, steps: u64) -> bool {
        let curve = Curve::new(shape, self.length, steps);
        let long = curve.length > 0.0;
        if long {
            self.length += curve.length;
            self.curves.push(curve);
        }
        long
    }
}

fn measure(path: &lyon::path::Path, tolerance: f64) -> Vec<Contour> {
    let steps = |points: &[lyon::math::Point]| flatten_steps(polygon_length(points), tolerance);
    let line = |from: lyon::math::Point, to: lyon::math::Point| {
        Shape::Line(LineSegment {
            from: from.to_f64(),
            to: to.to_f64(),
        })
    };
    let mut contours = Vec::new();
    let mut contour = Contour::default();
    for event in path.iter() {
        match event {
            PathEvent::Begin { .. } => {}
            PathEvent::Line { from, to } => {
                contour.push(line(from, to), 1);
            }
            PathEvent::Quadratic { from, ctrl, to } => {
                let curve = QuadraticBezierSegment { from, ctrl, to };
                contour.push(Shape::Quadratic(curve.to_f64()), steps(&[from, ctrl, to]));
            }
            PathEvent::Cubic {
                from,
                ctrl1,
                ctrl2,
                to,
            } => {
                let curve = CubicBezierSegment {
                    from,
                    ctrl1,
                    ctrl2,
                    to,
                };
                contour.push(
                    Shape::Cubic(curve.to_f64()),
                    steps(&[from, ctrl1, ctrl2, to]),
                );
            }
            PathEvent::End { last, first, close } => {
                contour.closed = close;
                contour.implied_closing = close && contour.push(line(last, first), 1);
                contours.push(std::mem::take(&mut contour));
            }
        }
    }
    contours
}

/// Path đã cắt đang dựng, cùng các số đếm mà [`Prepared`] cần.
struct Cutter {
    builder: lyon::path::path::Builder,
    tolerance: f64,
    open: bool,
    steps: u64,
    subpaths: u64,
    drawn: u64,
    turns: u64,
}

impl Cutter {
    /// Thêm phần `[from, to]` (pixel dọc đường con) của `curves`, nối tiếp nét đang mở nếu có.
    fn add(&mut self, curves: &[Curve], from: f64, to: f64) {
        let first = curves.partition_point(|c| c.start + c.length <= from);
        for curve in curves[first..].iter().take_while(|c| c.start < to) {
            let [t0, t1] = [from, to].map(|s| curve.parameter_at(s - curve.start));
            match &curve.shape {
                Shape::Line(line) => {
                    let part = line.split_range(t0..t1).to_f32();
                    self.begin(part.from);
                    self.builder.line_to(part.to);
                    self.steps += 1;
                }
                Shape::Quadratic(curve) => {
                    let part = curve.split_range(t0..t1).to_f32();
                    self.begin(part.from);
                    self.builder.quadratic_bezier_to(part.ctrl, part.to);
                    self.count_curve(&[part.from, part.ctrl, part.to]);
                    self.turns += 1;
                }
                Shape::Cubic(curve) => {
                    let part = curve.split_range(t0..t1).to_f32();
                    self.begin(part.from);
                    self.builder
                        .cubic_bezier_to(part.ctrl1, part.ctrl2, part.to);
                    self.count_curve(&[part.from, part.ctrl1, part.ctrl2, part.to]);
                    self.turns += 3;
                }
            }
            self.drawn += 1;
        }
    }

    fn begin(&mut self, at: lyon::math::Point) {
        if !self.open {
            self.builder.begin(at);
            self.open = true;
            self.subpaths += 1;
        }
    }

    fn count_curve(&mut self, points: &[lyon::math::Point]) {
        self.steps += flatten_steps(polygon_length(points), self.tolerance);
    }

    fn end(&mut self, close: bool) {
        if self.open {
            self.builder.end(close);
            self.open = false;
        }
    }
}

impl Prepared {
    /// Path này cắt theo `dash`, mỗi nét một đường con mở. Kết quả chỉ để vẽ nét (`pieces` rỗng). Công đo độ dài và công
    /// cắt tiêu vào `meter` trước khi làm; quá [`MAX_DASHES`] nét là `Error::Budget`.
    pub(super) fn dashed(
        &self,
        dash: &DashPixels,
        tolerance: f32,
        meter: &mut WorkMeter,
    ) -> Result<Self, Stop> {
        let tolerance = f64::from(tolerance);
        meter.charge(weights::DASH_STEP.saturating_mul(self.steps))?;
        let contours = measure(&self.path, tolerance);
        let count = contours
            .iter()
            .fold(0_u64, |n, c| n.saturating_add(dash.count(c.length)));
        if count > MAX_DASHES {
            return Err(Stop::Failed(Error::Budget(format!(
                "path needs {count} dashes at {} pixels per length and gap, above the limit of {MAX_DASHES}",
                dash.period
            ))));
        }
        meter.charge(weights::DASH * count)?;

        let mut out = Cutter {
            builder: lyon::path::Path::builder(),
            tolerance,
            open: false,
            steps: 0,
            subpaths: 0,
            drawn: 0,
            turns: 0,
        };
        for contour in &contours {
            let (curves, total) = (&contour.curves[..], contour.length);
            if curves.is_empty() {
                continue;
            }
            let count = dash.count(total);
            let first = dash.span(0, total);
            if first == (0.0, total) {
                // Một nét phủ cả đường con: như nét liền, kể cả chỗ nối ở điểm đóng.
                let own = curves.len() - usize::from(contour.implied_closing);
                out.add(&curves[..own], 0.0, total);
                out.end(contour.closed);
                continue;
            }
            // Mẩu mà lyon sẽ gộp thành một điểm thì bỏ: đầu `Square` của một điểm không theo hướng đường.
            let long = |(from, to): (f64, f64)| to - from >= tolerance;
            let last = dash.span(count - 1, total);
            let joined = contour.closed && last.1 == total && long(last) && long(first);
            for k in u64::from(joined)..count {
                let span = dash.span(k, total);
                if !long(span) {
                    continue;
                }
                out.add(curves, span.0, span.1);
                if joined && k == count - 1 {
                    out.add(curves, first.0, first.1);
                }
                out.end(false);
            }
        }
        Ok(Self {
            path: out.builder.build(),
            extent: self.extent,
            steps: out.steps,
            subpaths: out.subpaths,
            drawn: out.drawn,
            turns: out.turns,
            pieces: Vec::new(),
        })
    }
}
