//! Hình của chế độ `path` của `frame_report` (WP-PATH b9, quy tắc đo ở `changes/WP-PATH.md` mục 7.1, "Đăng ký b9").
//!
//! Tất định: mọi số "ngẫu nhiên" lấy từ [`Lcg`] với hạt giống cố định. Tệp chỉ dùng tên do mô-đun cha đưa vào
//! (`use super::...`), nên bộ đo nội bộ của kit `changes/WP-PATH-perf` dùng lại đúng tệp này (qua `#[path]`) và dựng
//! đúng các path như ví dụ. Toạ độ theo dp, vừa đích 1280 × 720 dp.

use super::{
    Color, DisplayList, FillRule, LineCap, LineJoin, Path, PathBuilder, PathPrimitive, Point,
    StrokeStyle,
};

/// Cỡ đích (dp) của mọi cảnh path.
pub(crate) const TARGET_W: f32 = 1280.0;
/// Cỡ đích (dp) của mọi cảnh path.
pub(crate) const TARGET_H: f32 = 720.0;
/// Độ rộng nét (dp) của mọi nét đo (như bench b0).
pub(crate) const STROKE_WIDTH: f32 = 2.0;
/// Số đoạn thẳng của ca "100.000 đoạn": `move_to` cũng là một đoạn của `Path::segment_count`, và
/// `MAX_PATH_SEGMENTS` = 100.000, nên nét có 99.999 đoạn vẽ (tổng 100.000).
pub(crate) const LINES_100K: usize = 99_999;

/// Sinh số giả ngẫu nhiên tất định (LCG 64 bit của Knuth, MMIX).
pub(crate) struct Lcg(u64);

impl Lcg {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed ^ 0x9e37_79b9_7f4a_7c15)
    }

    /// Số trong `[-1, 1)`.
    pub(crate) fn next(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }
}

/// Vùng chữ nhật `(x, y, w, h)` (dp) của một hình.
#[derive(Clone, Copy)]
pub(crate) struct Area {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
}

/// Cả đích, chừa lề 40 dp hai bên và 60 dp trên dưới.
pub(crate) const FULL: Area = Area {
    x: 40.0,
    y: 60.0,
    w: 1200.0,
    h: 600.0,
};

/// Ô `k` của lưới 10 × 10 ô 128 × 72 dp phủ đích, chừa lề 4 dp.
pub(crate) fn cell(k: usize) -> Area {
    let (col, row) = ((k % 10) as f32, ((k / 10) % 10) as f32);
    Area {
        x: col * 128.0 + 4.0,
        y: row * 72.0 + 4.0,
        w: 120.0,
        h: 64.0,
    }
}

/// `lines + 1` điểm của biểu đồ vùng nhiễu: `x` tăng đều, `y = 0,5 + 0,3·sin(37·t) + 0,15·nhiễu` (phần của `h`).
fn chart_points(lines: usize, seed: u64, a: Area) -> Vec<Point> {
    let mut rng = Lcg::new(seed);
    (0..=lines)
        .map(|i| {
            let t = i as f32 / lines as f32;
            let y = 0.5 + 0.3 * (t * 37.0).sin() + 0.15 * rng.next();
            Point::new(a.x + a.w * t, a.y + a.h * y)
        })
        .collect()
}

/// Đường gấp khúc hở `lines` đoạn thẳng (nét): biểu đồ vùng nhiễu trong `a`.
pub(crate) fn chart_stroke(lines: usize, seed: u64, a: Area) -> Result<Path, String> {
    let points = chart_points(lines, seed, a);
    let mut b = PathBuilder::new();
    b.move_to(points[0]);
    for &p in &points[1..] {
        b.line_to(p);
    }
    b.finish().map_err(|e| e.to_string())
}

/// Vùng tô dưới biểu đồ: `lines` đoạn của biểu đồ, hai đoạn xuống đáy và về đầu, rồi `close`.
pub(crate) fn chart_fill(lines: usize, seed: u64, a: Area) -> Result<Path, String> {
    let points = chart_points(lines, seed, a);
    let mut b = PathBuilder::new();
    b.move_to(points[0]);
    for &p in &points[1..] {
        b.line_to(p);
    }
    b.line_to(Point::new(a.x + a.w, a.y + a.h));
    b.line_to(Point::new(a.x, a.y + a.h));
    b.close();
    b.finish().map_err(|e| e.to_string())
}

/// `curves` cubic nối nhau chạy ngang `a`: đầu mút theo sóng sin cộng nhiễu, điểm điều khiển ở 1/3 và 2/3 bề ngang
/// mỗi đoạn, lệch dọc ngẫu nhiên tới ±`amp`, `amp = min(0,3·h, 60·w / curves)` (đường cong gắt cỡ 20 lần bề ngang
/// của điểm điều khiển, không gắt hơn khi chuỗi dày). `fill` thì thêm hai đoạn thẳng xuống đáy, về đầu và `close`.
pub(crate) fn bezier_chain(curves: usize, seed: u64, a: Area, fill: bool) -> Result<Path, String> {
    let mut rng = Lcg::new(seed);
    let amp = (0.3 * a.h).min(60.0 * a.w / curves as f32);
    let y_at = |t: f32, noise: f32| a.y + a.h * (0.5 + 0.25 * (t * 23.0).sin() + 0.1 * noise);
    let mut b = PathBuilder::new();
    let mut last = Point::new(a.x, y_at(0.0, rng.next()));
    b.move_to(last);
    for i in 0..curves {
        let t = (i + 1) as f32 / curves as f32;
        let end = Point::new(a.x + a.w * t, y_at(t, rng.next()));
        let dx = (end.x - last.x) / 3.0;
        let c1 = Point::new(last.x + dx, last.y + amp * rng.next());
        let c2 = Point::new(last.x + 2.0 * dx, end.y + amp * rng.next());
        b.cubic_to(c1, c2, end);
        last = end;
    }
    if fill {
        b.line_to(Point::new(a.x + a.w, a.y + a.h));
        b.line_to(Point::new(a.x, a.y + a.h));
        b.close();
    }
    b.finish().map_err(|e| e.to_string())
}

/// Đa giác đều lồi `n` đỉnh, tâm `(cx, cy)`, bán kính `r` (tô). Lưới tô của đa giác lồi không có đỉnh thêm: `V = n`,
/// `I = 3·(n − 2)`; chế độ `path` kiểm lại bằng byte instance (`12·V + 4·I + 32` mỗi path).
pub(crate) fn convex_polygon(n: usize, cx: f32, cy: f32, r: f32) -> Result<Path, String> {
    let mut b = PathBuilder::new();
    for k in 0..n {
        let a = std::f32::consts::TAU * k as f32 / n as f32;
        let p = Point::new(cx + r * a.cos(), cy + r * a.sin());
        if k == 0 {
            b.move_to(p);
        } else {
            b.line_to(p);
        }
    }
    b.close();
    b.finish().map_err(|e| e.to_string())
}

/// Sao `{n/k}`: đi qua đỉnh `i·k mod n` của đa giác đều; với `n = 363`, `k = 181` mọi cặp cạnh không kề nhau cắt nhau
/// (W1 của b0: 65.340 cặp, nay vượt `MAX_CROSSING_PAIRS` = 4.096 cặp xa nên bị từ chối trong kiểm trước).
pub(crate) fn star(n: usize, k: usize, cx: f32, cy: f32, r: f32) -> Result<Path, String> {
    let mut b = PathBuilder::new();
    for i in 0..n {
        let a = std::f32::consts::TAU * ((i * k) % n) as f32 / n as f32;
        let p = Point::new(cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            b.move_to(p);
        } else {
            b.line_to(p);
        }
    }
    b.close();
    b.finish().map_err(|e| e.to_string())
}

/// Nét đo: rộng [`STROKE_WIDTH`] dp, nối `join`, đầu `cap`, miter limit 4.
pub(crate) fn stroke_style(join: LineJoin, cap: LineCap) -> Result<StrokeStyle, String> {
    Ok(StrokeStyle::new(STROKE_WIDTH)
        .map_err(|e| e.to_string())?
        .with_join(join)
        .with_cap(cap))
}

/// Màu thứ `k` (đặc, không trong suốt).
pub(crate) fn colour(k: usize) -> Color {
    let t = (k % 16) as f32 / 16.0;
    Color::rgb(0.2 + 0.6 * t, 0.4, 0.8 - 0.5 * t)
}

/// Một cảnh khung trúng cache: `(tên, list, số path, V đóng nếu biết)`.
pub(crate) type HitScene = (&'static str, DisplayList, usize, Option<u64>);

/// Cảnh khung trúng cache (H1..H3): các path dựng một lần, vẽ lại cùng `Path` mỗi khung.
/// - `H1`: 100 đa giác lồi 64 đỉnh (r = 30 dp, mỗi ô một cái), tô: `V = 6.400`;
/// - `H2`: một đa giác lồi 10.000 đỉnh (tâm đích, r = 300 dp), tô: `V = 10.000`;
/// - `H3`: nét biểu đồ 10.000 đoạn (`FULL`, Miter/Butt, rộng 2): ví dụ "nét polyline 10.000 đoạn" của mục 7.
pub(crate) fn hit_scenes() -> Result<Vec<HitScene>, String> {
    let mut h1 = DisplayList::new();
    for k in 0..100 {
        let c = cell(k);
        let p = convex_polygon(64, c.x + c.w / 2.0, c.y + c.h / 2.0, 30.0)?;
        h1.push_path(PathPrimitive::fill(p, FillRule::NonZero, colour(k)));
    }
    let mut h2 = DisplayList::new();
    h2.push_path(PathPrimitive::fill(
        convex_polygon(10_000, TARGET_W / 2.0, TARGET_H / 2.0, 300.0)?,
        FillRule::NonZero,
        colour(3),
    ));
    let mut h3 = DisplayList::new();
    h3.push_path(PathPrimitive::stroke(
        chart_stroke(10_000, 7, FULL)?,
        stroke_style(LineJoin::Miter, LineCap::Butt)?,
        colour(5),
    ));
    Ok(vec![
        ("H1", h1, 100, Some(6_400)),
        ("H2", h2, 1, Some(10_000)),
        ("H3", h3, 1, None),
    ])
}

/// Ca trượt cache một path mỗi khung (chế độ `path`, phần `miss`): nét biểu đồ Miter/Butt rộng 2 trên `FULL`,
/// `(tên, số đoạn vẽ)`. Hạt giống 11.
pub(crate) const MISS_CASES: [(&str, usize); 3] = [
    ("stroke1k", 1_000),
    ("stroke10k", 10_000),
    ("stroke100k", LINES_100K),
];

/// Path của một ca trượt cache (mỗi lần gọi là một `Path` mới, `PathId` mới, cùng hình).
pub(crate) fn miss_path(lines: usize) -> Result<PathPrimitive, String> {
    Ok(PathPrimitive::stroke(
        chart_stroke(lines, 11, FULL)?,
        stroke_style(LineJoin::Miter, LineCap::Butt)?,
        colour(1),
    ))
}

/// Kịch bản nhiều path trượt cache cùng khung (I-P9, I-P11, R-10): `(tên, scale, số path)`.
/// - `B1`: 100 vùng tô biểu đồ × 1.000 đoạn (mỗi ô một vùng), scale 1;
/// - `B2`: 100 nét biểu đồ Miter/Butt × 1.000 đoạn, scale 1;
/// - `B3`: 100 nét chuỗi Bézier Miter/Butt × 1.000 cubic, scale 2;
/// - `B4`: 10 sao `{363/181}` tô (r = 300 dp), scale 1: hình W1 của b0, trần cặp từ chối trong kiểm trước. Path bị từ
///   chối làm khung offscreen trả `Err(Budget)` (I-P4) và headless dừng ở lỗi khung đầu, nên `frame_report path` đo B4
///   ở offscreen (phần `reject`), không ở headless.
pub(crate) const BURSTS: [(&str, f32, usize); 4] = [
    ("B1", 1.0, 100),
    ("B2", 1.0, 100),
    ("B3", 2.0, 100),
    ("B4", 1.0, 10),
];

/// List của đợt `burst` (0 là đợt khởi động) của kịch bản `name`: mọi path mới (hạt giống theo đợt và chỉ số).
pub(crate) fn burst_list(name: &str, burst: usize) -> Result<DisplayList, String> {
    let mut list = DisplayList::new();
    let seed = |j: usize| (burst * 1_000 + j) as u64 + 100_000;
    match name {
        "B1" => {
            for j in 0..100 {
                list.push_path(PathPrimitive::fill(
                    chart_fill(1_000, seed(j), cell(j))?,
                    FillRule::NonZero,
                    colour(j),
                ));
            }
        }
        "B2" => {
            for j in 0..100 {
                list.push_path(PathPrimitive::stroke(
                    chart_stroke(1_000, seed(j), cell(j))?,
                    stroke_style(LineJoin::Miter, LineCap::Butt)?,
                    colour(j),
                ));
            }
        }
        "B3" => {
            for j in 0..100 {
                list.push_path(PathPrimitive::stroke(
                    bezier_chain(1_000, seed(j), cell(j), false)?,
                    stroke_style(LineJoin::Miter, LineCap::Butt)?,
                    colour(j),
                ));
            }
        }
        "B4" => {
            for j in 0..10 {
                // Mỗi path một bán kính khác (1 dp), mỗi đợt lệch thêm 0,25 dp (chu kỳ 40 đợt, r luôn > 250).
                let r = 300.0 - j as f32 - (burst % 40) as f32 * 0.25;
                list.push_path(PathPrimitive::fill(
                    star(363, 181, TARGET_W / 2.0, TARGET_H / 2.0, r)?,
                    FillRule::NonZero,
                    colour(j),
                ));
            }
        }
        other => return Err(format!("kịch bản lạ: {other}")),
    }
    Ok(list)
}
