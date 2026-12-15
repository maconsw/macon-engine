//! Gradient (E5.6): kiểu, kiểm tra dữ liệu và bộ nội suy chuẩn trên CPU. Vẽ qua display list bằng
//! `RectPrimitive::with_paint` (bộ vẽ GPU, xem tài liệu của `RectPrimitive`).
//!
//! # Quy ước màu
//! [`Color`] của engine là sRGB, alpha thẳng. Mỗi stop được đổi sang **Linear RGB**, nhân alpha
//! (premultiplied) rồi mới nội suy; kết quả cũng là Linear RGB premultiplied. Nhờ vậy gradient từ đỏ
//! trong suốt sang xanh đặc đi qua xanh nửa trong suốt, không qua màu xám.
//!
//! # Stop
//! 2 đến [`MAX_GRADIENT_STOPS`] (32, giới hạn triển khai ban đầu, không vĩnh viễn). `offset` hữu hạn,
//! trong `[0, 1]`, không giảm; hai stop trùng `offset` cho một chuyển cứng (tại đúng `offset` thì lấy
//! màu của stop sau). Phần trước stop đầu và sau stop cuối giữ màu của stop đó.
//!
//! # Toạ độ cực lớn
//! [`LinearGradient::sample`] và [`RadialGradient::sample`] tính vị trí `t` trên gradient bằng `f64`
//! (hiệu và bình phương của hai `f32` hữu hạn không tràn `f64`), nên mọi điểm **hữu hạn**, kể cả
//! `±f32::MAX`, cho `t` hữu hạn đúng dấu và độ lớn. Hệ quả theo spread:
//! - `Clamp`: luôn đúng (điểm rất xa theo hướng gradient cho màu cuối, ngược hướng cho màu đầu).
//! - `Repeat`/`Reflect`: đúng khi pha còn biểu diễn được; khi `|t| >= 2^53` (pha nhỏ hơn độ chính
//!   xác của `f64`) pha được **định nghĩa là 0**, tức màu tại `offset` 0, tất định và đối xứng qua dấu.
//! - Điểm **không hữu hạn** (NaN, `±inf`): màu tại `offset` 0, không bao giờ NaN.
//!
//! [`LinearGradient::sample`] và [`RadialGradient::sample`] là bộ nội suy chuẩn trên CPU để so với
//! golden của bộ vẽ GPU. Bộ vẽ GPU tính bằng `f32` nên chỉ khớp các hàm này trong miền đã kiểm; ngoài
//! miền nó vẫn hữu hạn và `Clamp` vẫn đúng đầu mút, nhưng `Repeat`/`Reflect` không giữ đúng pha như
//! `sample` khi `|t|` rất lớn (tài liệu của `RectPrimitive`, mục "Gradient").

use std::sync::Arc;

use crate::error::Error;
use crate::geometry::{Color, Point};

/// Số stop tối đa (giới hạn ban đầu).
pub const MAX_GRADIENT_STOPS: usize = 32;

/// Một stop màu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    /// Vị trí trên đoạn gradient, trong `[0, 1]`.
    pub offset: f32,
    /// Màu (sRGB, alpha thẳng).
    pub color: Color,
}

impl GradientStop {
    /// Stop tại `offset` với `color`. Việc kiểm tra làm khi dựng gradient.
    pub const fn new(offset: f32, color: Color) -> Self {
        Self { offset, color }
    }
}

/// Cách xử lý vị trí ngoài `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spread {
    /// Giữ màu ở hai đầu.
    Clamp,
    /// Lặp lại từ đầu.
    Repeat,
    /// Đảo chiều luân phiên.
    Reflect,
}

/// Không gian nội suy. `#[non_exhaustive]`: chừa chỗ cho sRGB, OKLab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Interpolation {
    /// Linear RGB, premultiplied alpha.
    #[default]
    LinearRgbPremultiplied,
}

/// Bảng stop đã kiểm tra, kèm màu premultiplied Linear RGB tính sẵn.
#[derive(Debug, Clone, PartialEq)]
struct StopTable {
    stops: Arc<[GradientStop]>,
    premultiplied: Arc<[[f32; 4]]>,
}

impl StopTable {
    fn new(stops: Vec<GradientStop>) -> Result<Self, Error> {
        if !(2..=MAX_GRADIENT_STOPS).contains(&stops.len()) {
            return Err(Error::InvalidGradient(format!(
                "gradient needs 2 to {MAX_GRADIENT_STOPS} stops, got {}",
                stops.len()
            )));
        }
        let mut previous = 0.0_f32;
        for (i, stop) in stops.iter().enumerate() {
            if !(stop.offset.is_finite() && (0.0..=1.0).contains(&stop.offset)) {
                return Err(Error::InvalidGradient(format!(
                    "stop {i} offset {} must be finite and within 0..=1",
                    stop.offset
                )));
            }
            if stop.offset < previous {
                return Err(Error::InvalidGradient(format!(
                    "stop {i} offset {} is before the previous stop ({previous})",
                    stop.offset
                )));
            }
            previous = stop.offset;
            let c = stop.color;
            if ![c.r, c.g, c.b, c.a].iter().all(|v| v.is_finite()) {
                return Err(Error::InvalidGradient(format!(
                    "stop {i} color has a non-finite component"
                )));
            }
        }
        let premultiplied = stops
            .iter()
            .map(|s| premultiplied_linear(s.color))
            .collect();
        Ok(Self {
            stops: stops.into(),
            premultiplied,
        })
    }

    /// Định danh bảng stop: địa chỉ của `Arc` các stop. Hai gradient cùng định danh dùng chung một bảng
    /// (bản sao qua `clone`); bảng cùng nội dung nhưng dựng riêng có định danh khác. Chỉ có nghĩa khi bảng
    /// còn sống (bộ vẽ dùng làm khoá dedupe trong một lần vẽ, lúc list được mượn).
    fn id(&self) -> usize {
        self.stops.as_ptr() as usize
    }

    /// Màu premultiplied Linear RGB tại vị trí `t` (chưa áp spread).
    fn color_at(&self, t: f32) -> [f32; 4] {
        let last = self.stops.len() - 1;
        if t < self.stops[0].offset {
            return self.premultiplied[0];
        }
        // Stop đầu tiên có offset > t; mọi stop trước đó có offset <= t, nên tại đúng offset của một
        // cặp trùng thì lấy stop sau (chuyển cứng).
        let next = self.stops.partition_point(|s| s.offset <= t);
        if next > last {
            return self.premultiplied[last];
        }
        let (a, b) = (next - 1, next);
        let span = self.stops[b].offset - self.stops[a].offset; // > 0 vì offset[b] > t >= offset[a]
        let f = (t - self.stops[a].offset) / span;
        let (ca, cb) = (self.premultiplied[a], self.premultiplied[b]);
        std::array::from_fn(|i| ca[i] + (cb[i] - ca[i]) * f)
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// sRGB alpha thẳng → Linear RGB premultiplied (thành phần kẹp vào `[0, 1]`).
fn premultiplied_linear(color: Color) -> [f32; 4] {
    let a = color.a.clamp(0.0, 1.0);
    let channel = |c: f32| srgb_to_linear(c.clamp(0.0, 1.0)) * a;
    [channel(color.r), channel(color.g), channel(color.b), a]
}

/// Giới hạn mà từ đó `f64` không còn phần thập phân (`2^53`): pha của `Repeat`/`Reflect` không còn
/// biểu diễn được, nên được định nghĩa là 0.
const PHASE_LIMIT: f64 = 9_007_199_254_740_992.0;

/// Áp spread lên vị trí `t` (tính bằng `f64`), trả về vị trí trong `[0, 1]`. `t` không hữu hạn hoặc
/// `|t| >= 2^53` với `Repeat`/`Reflect` cho 0 (xem "Toạ độ cực lớn" ở tài liệu mô-đun).
fn apply_spread(t: f64, spread: Spread) -> f32 {
    if !t.is_finite() {
        return 0.0;
    }
    let position = match spread {
        Spread::Clamp => t.clamp(0.0, 1.0),
        Spread::Repeat | Spread::Reflect if t.abs() >= PHASE_LIMIT => 0.0,
        Spread::Repeat => t - t.floor(),
        Spread::Reflect => {
            let m = t.rem_euclid(2.0);
            if m > 1.0 { 2.0 - m } else { m }
        }
    };
    position as f32
}

/// Gradient tuyến tính từ `start` đến `end` (dp).
#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradient {
    start: Point,
    end: Point,
    table: StopTable,
    spread: Spread,
    interpolation: Interpolation,
}

impl LinearGradient {
    /// Dựng gradient. Lỗi ([`Error::InvalidGradient`]): số stop ngoài `2..=32`, offset không hữu hạn,
    /// ngoài `[0, 1]` hoặc giảm, màu không hữu hạn, điểm không hữu hạn, hoặc `start == end`.
    pub fn new(
        start: Point,
        end: Point,
        stops: Vec<GradientStop>,
        spread: Spread,
    ) -> Result<Self, Error> {
        let finite = [start.x, start.y, end.x, end.y]
            .iter()
            .all(|v| v.is_finite());
        let (dx, dy) = (end.x - start.x, end.y - start.y);
        let length_squared = dx * dx + dy * dy;
        if !finite || !length_squared.is_finite() || length_squared <= 0.0 {
            return Err(Error::InvalidGradient(format!(
                "linear gradient from {start:?} to {end:?} needs two distinct finite points"
            )));
        }
        Ok(Self {
            start,
            end,
            table: StopTable::new(stops)?,
            spread,
            interpolation: Interpolation::default(),
        })
    }

    /// Điểm đầu.
    pub fn start(&self) -> Point {
        self.start
    }

    /// Điểm cuối.
    pub fn end(&self) -> Point {
        self.end
    }

    /// Các stop.
    pub fn stops(&self) -> &[GradientStop] {
        &self.table.stops
    }

    /// Cách xử lý ngoài đoạn.
    pub fn spread(&self) -> Spread {
        self.spread
    }

    /// Không gian nội suy.
    pub fn interpolation(&self) -> Interpolation {
        self.interpolation
    }

    /// Định danh bảng stop (khoá dedupe của bộ vẽ GPU, xem `StopTable::id`).
    pub(crate) fn table_id(&self) -> usize {
        self.table.id()
    }

    /// Màu các stop, Linear RGB premultiplied: đúng các số [`Self::sample`] nội suy (bộ vẽ GPU tải
    /// nguyên các số này lên buffer paint).
    pub(crate) fn premultiplied(&self) -> &[[f32; 4]] {
        &self.table.premultiplied
    }

    /// Màu Linear RGB premultiplied tại điểm `p` (dp): bộ nội suy chuẩn trên CPU.
    ///
    /// Tính bằng `f64` nên điểm hữu hạn rất xa (kể cả `±f32::MAX`) không tràn; điểm không hữu hạn
    /// cho màu tại `offset` 0. Chi tiết theo spread ở tài liệu mô-đun, mục "Toạ độ cực lớn".
    pub fn sample(&self, p: Point) -> [f32; 4] {
        let (start_x, start_y) = (f64::from(self.start.x), f64::from(self.start.y));
        let dx = f64::from(self.end.x) - start_x;
        let dy = f64::from(self.end.y) - start_y;
        let t = ((f64::from(p.x) - start_x) * dx + (f64::from(p.y) - start_y) * dy)
            / (dx * dx + dy * dy);
        self.table.color_at(apply_spread(t, self.spread))
    }
}

/// Gradient xuyên tâm quanh `center` với `radius` (dp).
#[derive(Debug, Clone, PartialEq)]
pub struct RadialGradient {
    center: Point,
    radius: f32,
    table: StopTable,
    spread: Spread,
    interpolation: Interpolation,
}

impl RadialGradient {
    /// Dựng gradient. Lỗi ([`Error::InvalidGradient`]): như [`LinearGradient::new`], hoặc tâm không
    /// hữu hạn, bán kính không hữu hạn hoặc `<= 0`.
    pub fn new(
        center: Point,
        radius: f32,
        stops: Vec<GradientStop>,
        spread: Spread,
    ) -> Result<Self, Error> {
        if !(center.x.is_finite() && center.y.is_finite()) {
            return Err(Error::InvalidGradient(format!(
                "radial gradient center {center:?} is not finite"
            )));
        }
        if !radius.is_finite() || radius <= 0.0 {
            return Err(Error::InvalidGradient(format!(
                "radial gradient radius {radius} must be finite and positive"
            )));
        }
        Ok(Self {
            center,
            radius,
            table: StopTable::new(stops)?,
            spread,
            interpolation: Interpolation::default(),
        })
    }

    /// Tâm.
    pub fn center(&self) -> Point {
        self.center
    }

    /// Bán kính (dp).
    pub fn radius(&self) -> f32 {
        self.radius
    }

    /// Các stop.
    pub fn stops(&self) -> &[GradientStop] {
        &self.table.stops
    }

    /// Cách xử lý ngoài bán kính.
    pub fn spread(&self) -> Spread {
        self.spread
    }

    /// Không gian nội suy.
    pub fn interpolation(&self) -> Interpolation {
        self.interpolation
    }

    /// Định danh bảng stop (khoá dedupe của bộ vẽ GPU, xem `StopTable::id`).
    pub(crate) fn table_id(&self) -> usize {
        self.table.id()
    }

    /// Màu các stop, Linear RGB premultiplied: đúng các số [`Self::sample`] nội suy (bộ vẽ GPU tải
    /// nguyên các số này lên buffer paint).
    pub(crate) fn premultiplied(&self) -> &[[f32; 4]] {
        &self.table.premultiplied
    }

    /// Màu Linear RGB premultiplied tại điểm `p` (dp): bộ nội suy chuẩn trên CPU.
    ///
    /// Tính bằng `f64` nên điểm hữu hạn rất xa không tràn; điểm không hữu hạn cho màu tại `offset` 0.
    /// Chi tiết theo spread ở tài liệu mô-đun, mục "Toạ độ cực lớn".
    pub fn sample(&self, p: Point) -> [f32; 4] {
        let distance = (f64::from(p.x) - f64::from(self.center.x))
            .hypot(f64::from(p.y) - f64::from(self.center.y));
        self.table
            .color_at(apply_spread(distance / f64::from(self.radius), self.spread))
    }
}

/// Cách tô: màu đặc hoặc gradient. `#[non_exhaustive]`: sau thêm Conic.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Paint {
    /// Màu đặc (sRGB, alpha thẳng).
    Solid(Color),
    /// Gradient tuyến tính.
    Linear(LinearGradient),
    /// Gradient xuyên tâm.
    Radial(RadialGradient),
}

impl From<Color> for Paint {
    fn from(color: Color) -> Self {
        Self::Solid(color)
    }
}

impl From<LinearGradient> for Paint {
    fn from(gradient: LinearGradient) -> Self {
        Self::Linear(gradient)
    }
}

impl From<RadialGradient> for Paint {
    fn from(gradient: RadialGradient) -> Self {
        Self::Radial(gradient)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color = Color::rgb(1.0, 0.0, 0.0);
    const BLUE: Color = Color::rgb(0.0, 0.0, 1.0);
    const GREEN: Color = Color::rgb(0.0, 1.0, 0.0);

    fn pt(x: f32, y: f32) -> Point {
        Point::new(x, y)
    }

    fn two(a: Color, b: Color) -> Vec<GradientStop> {
        vec![GradientStop::new(0.0, a), GradientStop::new(1.0, b)]
    }

    fn horizontal(stops: Vec<GradientStop>, spread: Spread) -> LinearGradient {
        LinearGradient::new(pt(0.0, 0.0), pt(100.0, 0.0), stops, spread).expect("gradient")
    }

    fn close(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn stop_count_is_two_to_thirty_two() {
        let stops = |n: usize| -> Vec<GradientStop> {
            (0..n)
                .map(|i| GradientStop::new(i as f32 / n.max(1) as f32, RED))
                .collect()
        };
        let make = |n| LinearGradient::new(pt(0.0, 0.0), pt(1.0, 0.0), stops(n), Spread::Clamp);
        assert!(matches!(make(0), Err(Error::InvalidGradient(_))));
        assert!(make(1).is_err());
        assert!(make(2).is_ok());
        assert!(make(32).is_ok());
        assert!(make(33).is_err());
        assert!(make(10_000).is_err());
    }

    #[test]
    fn invalid_offsets_are_rejected() {
        let make = |a: f32, b: f32| {
            LinearGradient::new(
                pt(0.0, 0.0),
                pt(1.0, 0.0),
                vec![GradientStop::new(a, RED), GradientStop::new(b, BLUE)],
                Spread::Clamp,
            )
        };
        assert!(make(0.0, 1.0).is_ok());
        assert!(make(0.5, 0.5).is_ok(), "equal offsets are a hard stop");
        for (a, b) in [
            (0.6, 0.4),
            (-0.1, 1.0),
            (0.0, 1.1),
            (f32::NAN, 1.0),
            (0.0, f32::NAN),
            (0.0, f32::INFINITY),
            (f32::NEG_INFINITY, 1.0),
        ] {
            assert!(make(a, b).is_err(), "{a} {b}");
        }
    }

    #[test]
    fn non_finite_colors_are_rejected() {
        let bad = Color::new(f32::NAN, 0.0, 0.0, 1.0);
        assert!(
            LinearGradient::new(pt(0.0, 0.0), pt(1.0, 0.0), two(bad, RED), Spread::Clamp).is_err()
        );
        let bad_alpha = Color::new(0.0, 0.0, 0.0, f32::INFINITY);
        assert!(
            RadialGradient::new(pt(0.0, 0.0), 1.0, two(RED, bad_alpha), Spread::Clamp).is_err()
        );
    }

    #[test]
    fn degenerate_geometry_is_rejected() {
        let same = LinearGradient::new(pt(3.0, 4.0), pt(3.0, 4.0), two(RED, BLUE), Spread::Clamp);
        assert!(matches!(same, Err(Error::InvalidGradient(_))));
        for bad in [f32::NAN, f32::INFINITY] {
            assert!(
                LinearGradient::new(pt(bad, 0.0), pt(1.0, 0.0), two(RED, BLUE), Spread::Clamp)
                    .is_err()
            );
            assert!(
                LinearGradient::new(pt(0.0, 0.0), pt(1.0, bad), two(RED, BLUE), Spread::Clamp)
                    .is_err()
            );
            assert!(RadialGradient::new(pt(bad, 0.0), 5.0, two(RED, BLUE), Spread::Clamp).is_err());
        }
        // Bình phương độ dài tràn f32 hoặc thành 0: từ chối thay vì chia cho 0/inf.
        assert!(
            LinearGradient::new(pt(-1e30, 0.0), pt(1e30, 0.0), two(RED, BLUE), Spread::Clamp)
                .is_err()
        );
        assert!(
            LinearGradient::new(pt(0.0, 0.0), pt(1e-30, 0.0), two(RED, BLUE), Spread::Clamp)
                .is_err()
        );
        for radius in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(
                RadialGradient::new(pt(0.0, 0.0), radius, two(RED, BLUE), Spread::Clamp).is_err(),
                "{radius}"
            );
        }
    }

    #[test]
    fn interpolation_is_in_linear_rgb_not_srgb() {
        let g = horizontal(two(Color::BLACK, Color::WHITE), Spread::Clamp);
        // Giữa đen và trắng: Linear 0,5 (tương ứng sRGB ~0,735), không phải 0,5 của sRGB.
        assert!(close(g.sample(pt(50.0, 0.0)), [0.5, 0.5, 0.5, 1.0]));
        assert!(close(g.sample(pt(0.0, 0.0)), [0.0, 0.0, 0.0, 1.0]));
        assert!(close(g.sample(pt(100.0, 0.0)), [1.0, 1.0, 1.0, 1.0]));
    }

    #[test]
    fn transparent_red_to_opaque_blue_has_no_gray_fringe() {
        let transparent_red = Color::new(1.0, 0.0, 0.0, 0.0);
        let g = horizontal(two(transparent_red, BLUE), Spread::Clamp);
        let mid = g.sample(pt(50.0, 0.0));
        // Premultiplied: stop đỏ trong suốt đóng góp 0 mọi kênh, nên giữa chặng là xanh nửa alpha.
        assert!(close(mid, [0.0, 0.0, 0.5, 0.5]), "{mid:?}");
        // Bỏ premultiply thì ra xanh thuần: không còn thành phần đỏ/lục (không xám, không tím).
        let straight = [mid[0] / mid[3], mid[1] / mid[3], mid[2] / mid[3]];
        assert!(close(
            [straight[0], straight[1], straight[2], 1.0],
            [0.0, 0.0, 1.0, 1.0]
        ));
    }

    #[test]
    fn straight_alpha_interpolation_would_differ() {
        // Nhắc lý do chọn premultiplied: nội suy thẳng sẽ cho đỏ lẫn vào (r = 0,5 khi alpha = 0,5).
        let transparent_red = Color::new(1.0, 0.0, 0.0, 0.0);
        let g = horizontal(two(transparent_red, BLUE), Spread::Clamp);
        assert!(g.sample(pt(50.0, 0.0))[0] < 1e-6);
    }

    #[test]
    fn hard_stop_switches_exactly_at_the_offset() {
        let stops = vec![
            GradientStop::new(0.0, RED),
            GradientStop::new(0.5, RED),
            GradientStop::new(0.5, BLUE),
            GradientStop::new(1.0, BLUE),
        ];
        let g = horizontal(stops, Spread::Clamp);
        assert!(close(g.sample(pt(49.9, 0.0)), [1.0, 0.0, 0.0, 1.0]));
        assert!(close(g.sample(pt(50.0, 0.0)), [0.0, 0.0, 1.0, 1.0]));
        assert!(close(g.sample(pt(50.1, 0.0)), [0.0, 0.0, 1.0, 1.0]));
    }

    #[test]
    fn duplicate_stops_at_the_ends_do_not_divide_by_zero() {
        let stops = vec![
            GradientStop::new(0.0, RED),
            GradientStop::new(0.0, GREEN),
            GradientStop::new(1.0, BLUE),
            GradientStop::new(1.0, RED),
        ];
        let g = horizontal(stops, Spread::Clamp);
        for x in [-10.0, 0.0, 25.0, 100.0, 110.0] {
            assert!(g.sample(pt(x, 0.0)).iter().all(|v| v.is_finite()), "x {x}");
        }
        assert!(close(g.sample(pt(0.0, 0.0)), [0.0, 1.0, 0.0, 1.0]));
        assert!(close(g.sample(pt(100.0, 0.0)), [1.0, 0.0, 0.0, 1.0]));
    }

    #[test]
    fn stops_not_covering_the_range_hold_their_end_colors() {
        let stops = vec![GradientStop::new(0.25, RED), GradientStop::new(0.75, BLUE)];
        let g = horizontal(stops, Spread::Clamp);
        assert!(close(g.sample(pt(0.0, 0.0)), [1.0, 0.0, 0.0, 1.0]));
        assert!(close(g.sample(pt(100.0, 0.0)), [0.0, 0.0, 1.0, 1.0]));
        assert!(close(g.sample(pt(50.0, 0.0)), [0.5, 0.0, 0.5, 1.0]));
    }

    #[test]
    fn spread_modes_outside_the_segment() {
        let sample =
            |spread, x| horizontal(two(Color::BLACK, Color::WHITE), spread).sample(pt(x, 0.0))[0];
        // Clamp: giữ màu đầu mút.
        assert!((sample(Spread::Clamp, -50.0) - 0.0).abs() < 1e-6);
        assert!((sample(Spread::Clamp, 150.0) - 1.0).abs() < 1e-6);
        // Repeat: t = 1,5 hoạt động như 0,5; t = -0,5 như 0,5.
        assert!((sample(Spread::Repeat, 150.0) - 0.5).abs() < 1e-5);
        assert!((sample(Spread::Repeat, -50.0) - 0.5).abs() < 1e-5);
        // Reflect: t = 1,25 như 0,75; t = 1,75 như 0,25; t = -0,25 như 0,25.
        let at = |t: f32| srgb_to_linear(0.0) + t; // đen->trắng tuyến tính: giá trị = t
        assert!((sample(Spread::Reflect, 125.0) - at(0.75)).abs() < 1e-5);
        assert!((sample(Spread::Reflect, 175.0) - at(0.25)).abs() < 1e-5);
        assert!((sample(Spread::Reflect, -25.0) - at(0.25)).abs() < 1e-5);
        assert!((sample(Spread::Reflect, 200.0) - at(0.0)).abs() < 1e-5);
    }

    #[test]
    fn linear_projects_onto_the_gradient_axis() {
        let g = LinearGradient::new(
            pt(0.0, 0.0),
            pt(100.0, 100.0),
            two(Color::BLACK, Color::WHITE),
            Spread::Clamp,
        )
        .expect("gradient");
        // Điểm cùng hình chiếu lên trục thì cùng màu, bất kể khoảng cách tới trục.
        assert!(close(g.sample(pt(100.0, 0.0)), g.sample(pt(50.0, 50.0))));
        assert!(close(g.sample(pt(0.0, 100.0)), g.sample(pt(50.0, 50.0))));
        assert!(close(g.sample(pt(50.0, 50.0)), [0.5, 0.5, 0.5, 1.0]));
    }

    #[test]
    fn radial_depends_only_on_distance_from_the_center() {
        let g = RadialGradient::new(
            pt(10.0, 10.0),
            40.0,
            two(Color::BLACK, Color::WHITE),
            Spread::Clamp,
        )
        .expect("gradient");
        assert!(close(g.sample(pt(10.0, 10.0)), [0.0, 0.0, 0.0, 1.0]));
        assert!(close(g.sample(pt(30.0, 10.0)), [0.5, 0.5, 0.5, 1.0]));
        assert!(close(g.sample(pt(10.0, -10.0)), g.sample(pt(-10.0, 10.0))));
        assert!(close(g.sample(pt(500.0, 500.0)), [1.0, 1.0, 1.0, 1.0]));
        let repeat = RadialGradient::new(
            pt(0.0, 0.0),
            10.0,
            two(Color::BLACK, Color::WHITE),
            Spread::Repeat,
        )
        .expect("gradient");
        assert!(close(repeat.sample(pt(15.0, 0.0)), [0.5, 0.5, 0.5, 1.0]));
    }

    #[test]
    fn non_finite_sample_points_do_not_panic_or_produce_nan() {
        let g = horizontal(two(RED, BLUE), Spread::Reflect);
        for p in [
            pt(f32::NAN, 0.0),
            pt(f32::INFINITY, 1.0),
            pt(0.0, f32::NEG_INFINITY),
        ] {
            assert!(g.sample(p).iter().all(|v| v.is_finite()), "{p:?}");
        }
        let r = RadialGradient::new(pt(0.0, 0.0), 1.0, two(RED, BLUE), Spread::Repeat)
            .expect("gradient");
        assert!(
            r.sample(pt(f32::NAN, f32::NAN))
                .iter()
                .all(|v| v.is_finite())
        );
    }

    /// Màu tại `offset` 0 (đỏ) và `offset` 1 (xanh) của gradient đỏ → xanh, theo Linear RGB.
    const AT_START: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
    const AT_END: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
    /// Giữa đỏ và xanh: nội suy trong Linear RGB premultiplied, nên là 0.5 mỗi kênh (không qua gamma).
    const AT_MIDDLE: [f32; 4] = [0.5, 0.0, 0.5, 1.0];

    const EXTREME: [f32; 5] = [f32::MAX, 1.0e30, 1.0e20, 1.0e10, 1.0e7];
    const SPREADS: [Spread; 3] = [Spread::Clamp, Spread::Repeat, Spread::Reflect];

    #[test]
    fn extreme_coordinates_clamp_to_the_correct_end_not_the_start() {
        // Trục +x từ 0 đến 10: điểm rất xa về +x phải cho màu CUỐI, về -x cho màu ĐẦU.
        let g = horizontal(two(RED, BLUE), Spread::Clamp);
        for v in EXTREME {
            assert!(close(g.sample(pt(v, 0.0)), AT_END), "+{v}");
            assert!(close(g.sample(pt(-v, 0.0)), AT_START), "-{v}");
            assert!(close(g.sample(pt(v, v)), AT_END), "+{v},+{v}");
            assert!(close(g.sample(pt(-v, -v)), AT_START), "-{v},-{v}");
        }
        // Gradient có cả hai đầu ở rất xa nhau: hiệu và bình phương không được tràn `f32`.
        let wide = LinearGradient::new(
            pt(-5.0e18, 0.0),
            pt(5.0e18, 0.0),
            two(RED, BLUE),
            Spread::Clamp,
        )
        .expect("wide gradient");
        assert!(close(wide.sample(pt(f32::MAX, 0.0)), AT_END));
        assert!(close(wide.sample(pt(-f32::MAX, 0.0)), AT_START));
        assert!(close(wide.sample(pt(0.0, 0.0)), AT_MIDDLE));
    }

    #[test]
    fn extreme_radial_coordinates_clamp_to_the_end() {
        let r = RadialGradient::new(pt(0.0, 0.0), 1.0, two(RED, BLUE), Spread::Clamp)
            .expect("gradient");
        for v in EXTREME {
            assert!(close(r.sample(pt(v, 0.0)), AT_END), "+{v}");
            assert!(close(r.sample(pt(-v, 0.0)), AT_END), "-{v}");
            assert!(close(r.sample(pt(v, -v)), AT_END), "{v},-{v}");
        }
        // `hypot` của hai thành phần cực lớn tràn `f32`: phải vẫn là màu cuối.
        assert!(close(r.sample(pt(f32::MAX, f32::MAX)), AT_END));
        assert!(close(r.sample(pt(-f32::MAX, f32::MAX)), AT_END));
        // Tâm cũng ở rất xa.
        let far = RadialGradient::new(pt(f32::MAX, 0.0), 1.0, two(RED, BLUE), Spread::Clamp)
            .expect("far gradient");
        assert!(close(far.sample(pt(f32::MAX, 0.0)), AT_START));
        assert!(close(far.sample(pt(-f32::MAX, 0.0)), AT_END));
    }

    #[test]
    fn extreme_coordinates_stay_finite_in_range_and_symmetric_for_every_spread() {
        let linear = |spread| horizontal(two(RED, BLUE), spread);
        let radial = |spread| {
            RadialGradient::new(pt(0.0, 0.0), 10.0, two(RED, BLUE), spread).expect("gradient")
        };
        for spread in SPREADS {
            for v in EXTREME {
                for (name, plus, minus) in [
                    (
                        "linear",
                        linear(spread).sample(pt(v, v)),
                        linear(spread).sample(pt(-v, -v)),
                    ),
                    (
                        "radial",
                        radial(spread).sample(pt(v, v)),
                        radial(spread).sample(pt(-v, -v)),
                    ),
                ] {
                    for c in plus.iter().chain(&minus) {
                        assert!(
                            c.is_finite() && (0.0..=1.0).contains(c),
                            "{name} {spread:?} {v}: {plus:?} {minus:?}"
                        );
                    }
                }
                // Radial đối xứng qua tâm: điểm đối nhau cùng màu.
                assert_eq!(
                    radial(spread).sample(pt(v, v)),
                    radial(spread).sample(pt(-v, -v)),
                    "{spread:?} {v}"
                );
            }
        }
    }

    #[test]
    fn repeat_and_reflect_beyond_f64_phase_precision_are_defined_as_the_start_color() {
        // |t| >= 2^53: pha không biểu diễn được; hợp đồng là màu tại offset 0, cả hai dấu.
        for spread in [Spread::Repeat, Spread::Reflect] {
            let g = horizontal(two(RED, BLUE), spread);
            for v in [f32::MAX, 1.0e30, 1.0e20] {
                assert!(close(g.sample(pt(v, 0.0)), AT_START), "{spread:?} +{v}");
                assert!(close(g.sample(pt(-v, 0.0)), AT_START), "{spread:?} -{v}");
            }
        }
    }

    #[test]
    fn repeat_and_reflect_stay_exact_where_the_phase_is_representable() {
        // Gradient dài 1 theo +x. 4194304.5 là số f32 biểu diễn được (bước 0.5 ở 2^22), nên pha
        // 0.5 phải đúng, không bị làm tròn về 0.
        let line = |spread| {
            LinearGradient::new(pt(0.0, 0.0), pt(1.0, 0.0), two(RED, BLUE), spread)
                .expect("gradient")
        };
        let mid = |g: &LinearGradient, x: f32| g.sample(pt(x, 0.0));
        let repeat = line(Spread::Repeat);
        assert!(close(mid(&repeat, 4_194_304.5), mid(&repeat, 0.5)));
        assert!(close(mid(&repeat, -4_194_304.5), mid(&repeat, 0.5)));
        let reflect = line(Spread::Reflect);
        assert!(close(mid(&reflect, 4_194_304.5), mid(&reflect, 0.5)));
        assert!(close(mid(&repeat, 0.5), AT_MIDDLE));
    }

    #[test]
    fn non_finite_points_are_the_start_color_for_every_spread() {
        for spread in SPREADS {
            let g = horizontal(two(RED, BLUE), spread);
            let r =
                RadialGradient::new(pt(0.0, 0.0), 1.0, two(RED, BLUE), spread).expect("gradient");
            for p in [
                pt(f32::NAN, 0.0),
                pt(f32::INFINITY, 0.0),
                pt(0.0, f32::NEG_INFINITY),
            ] {
                assert!(close(g.sample(p), AT_START), "{spread:?} {p:?}");
                assert!(close(r.sample(p), AT_START), "{spread:?} {p:?}");
            }
        }
    }

    #[test]
    fn out_of_range_color_components_are_clamped() {
        let hot = Color::new(2.0, -1.0, 0.5, 3.0);
        let g = horizontal(two(hot, hot), Spread::Clamp);
        let c = g.sample(pt(10.0, 0.0));
        assert!(c.iter().all(|v| (0.0..=1.0).contains(v)), "{c:?}");
        assert_eq!(c[3], 1.0);
    }

    #[test]
    fn paint_converts_from_color_and_gradients() {
        let linear = horizontal(two(RED, BLUE), Spread::Clamp);
        let radial = RadialGradient::new(pt(0.0, 0.0), 1.0, two(RED, BLUE), Spread::Clamp)
            .expect("gradient");
        assert_eq!(Paint::from(RED), Paint::Solid(RED));
        assert!(matches!(Paint::from(linear), Paint::Linear(_)));
        assert!(matches!(Paint::from(radial), Paint::Radial(_)));
    }
}
