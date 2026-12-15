//! Ngẫu nhiên GPU của gradient (WP-GRAD 4.3, GRAD-b): 2.000 ca (500 ca × 4 scale), mỗi ca một ô 24 × 24 dp
//! trên một canvas 600 × 480 dp (một `render` mỗi scale), ảnh GPU so với tham chiếu CPU ≤ 3/255 mỗi kênh
//! ở mọi pixel của ô. Tham chiếu: `shape_color` của module cha (SDF bo góc, viền trộn premultiplied như
//! `paint_rect.wgsl`, màu từ `LinearGradient::sample`/`RadialGradient::sample`), hợp lên nền theo thứ tự
//! vẽ trong Linear RGB rồi mã hoá sRGB 8 bit.
//!
//! Miền là miền đã ghi ở tài liệu `RectPrimitive` (mục "Gradient"): 2..32 stop, hai offset khác nhau liền
//! kề cách ít nhất 0,05 (trùng nhau thì được), `|t| <= 9`, hai nhóm hình học ngẫu nhiên: gần (gốc `O` cách
//! ô tới 200 dp, `L` 10..100 dp tuyến tính, 5..300 dp xuyên tâm) và xa (`|O|` log-đều `[1e3, 1e20]` dp,
//! tuyến tính tới `1e19`, `|O| / L` trong `[0,2; 9]`, hướng bất kỳ). Pixel có `t` (tính `f64` từ tâm
//! pixel) cách điểm gián đoạn dưới `1e-4 · (1 + |t|)` bị loại (đếm, < 1 %); pixel có `|t| > 9` không so
//! (đếm). Phủ: tuyến tính và xuyên tâm, `Clamp`/`Repeat`/`Reflect`, bo góc, viền (alpha khác nhau), stop có
//! alpha, ô có hai hình chồng (gradient trong suốt trên gradient: trộn premultiplied; hoặc cùng gradient
//! dùng chung, dedupe theo `Arc` hay theo bảng stop), và hai lớp: 125 ô cuối nằm trong một viewport (buffer
//! paint riêng). Byte paint của khung khớp đúng số tính từ dedupe (bộ đếm `instance_bytes`).
//!
//! Mỗi ca phải có ít nhất một mẫu gradient (pixel chạm hình gradient VÀ được so): ca nào mọi pixel chạm
//! gradient đều bị loại hay ngoài `|t| <= 9` thì bị bỏ và sinh lại từ cùng luồng seed (tất định), trước khi
//! vẽ; 2.000 là số ca CÓ mẫu, kiểm theo từng ca. Stop thực tế của mỗi gradient được kiểm lại theo miền.
//!
//! Chẩn đoán: mỗi pixel được so thuộc một vùng (nội thất, nối viền-nền, mép ngoài, gần điểm gián đoạn; xem
//! `zone_of`). Mỗi scale in một dòng `MEASURED` phân bố độ lệch theo vùng. Khi lệch, test vẫn so MỌI pixel
//! của cả 4 scale rồi mới đỏ, in tổng số pixel và ca lệch mỗi scale cùng số pixel lệch theo vùng, và chi
//! tiết từng pixel lệch (vùng, độ lệch từng kênh, độ phủ thô chưa kẹp và khoảng cách tới điểm gián đoạn của
//! từng hình chạm pixel) cùng các hình của ca lệch: tối đa `DETAIL_PER_CASE` pixel mỗi ca và
//! `DETAIL_TOTAL` dòng chi tiết cả test, để lệch diện rộng không làm log CI dài hàng triệu dòng. Đặt
//! `MACON_RANDOM_FULL_DIAG=1` để in mọi pixel lệch và mọi ca lệch. Điều kiện đỏ/xanh không đổi.

use std::sync::Arc;
use std::time::Instant;

use macon_engine::display_list::{DisplayList, RectPrimitive, ViewportPrimitive};
use macon_engine::geometry::{Color, Point, Rect, Size};
use macon_engine::graphics::gradient::{
    GradientStop, LinearGradient, Paint, RadialGradient, Spread,
};
use macon_engine::offscreen::Image;

use super::{
    BACKGROUND, SCALES, TOLERANCE, counting_renderer, linear_to_srgb8, premultiplied,
    rounded_box_distance, shape_color,
};
use crate::common;

const SEED: u64 = 0x5eed_0019_67ad_0b01;
const CASES_PER_SCALE: usize = 500;
/// Cạnh ô (dp): bội của 4 nên biên ô rơi đúng biên pixel ở cả 4 scale.
const TILE: f32 = 24.0;
const TILE_COLS: usize = 25;
const TILE_ROWS: usize = CASES_PER_SCALE / TILE_COLS;
/// Hàng ô đầu tiên nằm trong viewport (lớp thứ hai).
const VIEWPORT_ROW: usize = 15;
const CANVAS: Size = Size::new(TILE * TILE_COLS as f32, TILE * TILE_ROWS as f32);
/// Ngoài `|t| <= 9` không thuộc miền đã kiểm: không so.
const T_LIMIT: f64 = 9.0;
/// Số pixel lệch in chi tiết tối đa mỗi ca (mọi pixel vẫn được so và đếm).
const DETAIL_PER_CASE: usize = 16;
/// Số dòng chi tiết (pixel lệch và hình của ca lệch) tối đa của cả test, gộp 4 scale.
const DETAIL_TOTAL: usize = 200;
/// Đặt biến này thì in mọi pixel lệch và mọi ca lệch (chẩn đoán đầy đủ, bỏ hai giới hạn trên).
const FULL_DIAG_ENV: &str = "MACON_RANDOM_FULL_DIAG";

/// PRNG tất định (xorshift64*), như test mô hình CPU trong `gpu/paint.rs`.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn color(&mut self, alpha: f32) -> Color {
        Color::new(self.unit(), self.unit(), self.unit(), alpha)
    }
}

/// Khoảng cách tối thiểu giữa hai offset liền kề khác nhau (miền đã ghi ở rustdoc `RectPrimitive`).
const MIN_GAP: f32 = 0.05;
/// Số offset phân biệt tối đa vừa `[0, 1]` với khoảng cách `MIN_GAP`: `1 + 1 / 0,05`.
const MAX_DISTINCT: usize = 21;
/// Sai số `f32` cho phép khi kiểm khoảng cách `MIN_GAP` trên stop đã sinh.
const GAP_SLACK: f32 = 1e-6;

/// 2..32 stop. Stop `i > 0` lặp offset của stop trước (chuyển cứng) với xác suất 1/5, thêm lặp (từ cuối) nếu
/// số offset phân biệt vượt `MAX_DISTINCT`. `k` offset phân biệt: `k` điểm gốc ngẫu nhiên trên
/// `[0, 1 - (k - 1) · 0,05]` (dồn ở đầu, ở cuối khoảng đó, hoặc rải đều), sắp xếp, cộng `j · 0,05` cho
/// điểm thứ `j`: hai offset phân biệt liền kề cách `>= 0,05` và mọi offset trong `[0, 1]` theo cấu tạo.
/// `translucent`: mọi stop alpha trong `[0,1; 0,9]`; nếu không, một phần ba số stop có alpha ngẫu nhiên.
fn random_stops(rng: &mut Rng, translucent: bool) -> Vec<GradientStop> {
    let n = 2 + rng.below(31) as usize;
    let mut repeat: Vec<bool> = (0..n).map(|i| i > 0 && rng.below(5) == 0).collect();
    let mut distinct = n - repeat.iter().filter(|&&r| r).count();
    for flag in repeat.iter_mut().skip(1).rev() {
        if distinct <= MAX_DISTINCT {
            break;
        }
        if !*flag {
            *flag = true;
            distinct -= 1;
        }
    }
    let span = (1.0 - (distinct - 1) as f32 * MIN_GAP).max(0.0);
    let (lo, hi) = match rng.below(4) {
        0 => (0.0, span.min(0.1)),
        1 => ((span - 0.1).max(0.0), span),
        _ => (0.0, span),
    };
    let mut bases: Vec<f32> = (0..distinct).map(|_| rng.range(lo, hi)).collect();
    bases.sort_by(f32::total_cmp);
    let distinct_offsets: Vec<f32> = bases
        .iter()
        .enumerate()
        .map(|(j, base)| (base + j as f32 * MIN_GAP).min(1.0))
        .collect();
    let mut j = 0;
    let offsets: Vec<f32> = repeat
        .iter()
        .enumerate()
        .map(|(i, &r)| {
            if i > 0 && !r {
                j += 1;
            }
            distinct_offsets[j]
        })
        .collect();
    offsets
        .into_iter()
        .map(|offset| {
            let alpha = if translucent {
                rng.range(0.1, 0.9)
            } else if rng.below(3) == 0 {
                rng.unit()
            } else {
                1.0
            };
            GradientStop::new(offset, rng.color(alpha))
        })
        .collect()
}

/// Bất biến của miền trên stop THỰC TẾ của `paint` (sau `LinearGradient::new`/`RadialGradient::new`):
/// 2..32 stop, offset trong `[0, 1]`, không giảm, hai offset liền kề trùng nhau hoặc cách `>= 0,05`.
fn assert_stop_domain(paint: &Paint) {
    let stops = match paint {
        Paint::Linear(g) => g.stops(),
        Paint::Radial(g) => g.stops(),
        _ => unreachable!("chỉ gradient"),
    };
    assert!((2..=32).contains(&stops.len()), "{} stop", stops.len());
    for pair in stops.windows(2) {
        let (a, b) = (pair[0].offset, pair[1].offset);
        assert!(
            (0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b),
            "offset ngoài [0, 1]: {a} {b}"
        );
        let gap = b - a;
        assert!(
            gap == 0.0 || gap >= MIN_GAP - GAP_SLACK,
            "hai offset liền kề {a} → {b} không trùng và cách < {MIN_GAP}"
        );
    }
}

/// Gradient ngẫu nhiên cho ô có tâm `center` (toạ độ của lớp, dp) và tên nhóm hình học.
fn random_paint(rng: &mut Rng, center: Point, translucent: bool) -> (Paint, &'static str) {
    let spread = [Spread::Clamp, Spread::Repeat, Spread::Reflect][rng.below(3) as usize];
    let stops = random_stops(rng, translucent);
    let radial = rng.below(2) == 1;
    let (origin, length, group) = if rng.below(10) < 7 {
        // Gần: gốc cách tâm ô tới 200 dp (và tới 6 L, để phần lớn pixel có `|t| <= 9`).
        let length = if radial {
            rng.range(5.0, 300.0)
        } else {
            rng.range(10.0, 100.0)
        };
        let reach = (6.0 * length).min(200.0) * rng.unit().sqrt();
        let angle = rng.range(0.0, std::f32::consts::TAU);
        let origin = Point::new(
            center.x + reach * angle.cos(),
            center.y + reach * angle.sin(),
        );
        (origin, length, "gần")
    } else {
        // Xa: như `buffer_model_matches_cpu_sample_far_from_the_origin` (`gpu/paint.rs`).
        let top = if radial { 20.0 } else { 19.0 };
        let distance = 10f32.powf(rng.range(3.0, top));
        let angle = rng.range(0.0, std::f32::consts::TAU);
        let origin = Point::new(distance * angle.cos(), distance * angle.sin());
        let min_ratio = if radial {
            0.2
        } else {
            (distance / 1e19).max(0.2)
        };
        (origin, distance / rng.range(min_ratio, 9.0), "xa")
    };
    let paint = if radial {
        RadialGradient::new(origin, length, stops, spread).map(Paint::Radial)
    } else {
        let axis = rng.range(0.0, std::f32::consts::TAU);
        let end = Point::new(
            origin.x + length * axis.cos(),
            origin.y + length * axis.sin(),
        );
        LinearGradient::new(origin, end, stops, spread).map(Paint::Linear)
    }
    .expect("gradient hợp lệ");
    assert_stop_domain(&paint);
    (paint, group)
}

/// Hình ngẫu nhiên nằm trọn trong ô `tile` (cách biên ô 2 dp, hơn 1 px khử răng cưa ở mọi scale đã chọn):
/// bo góc và/hoặc viền (alpha của viền ngẫu nhiên).
fn random_shape(rng: &mut Rng, tile: Rect) -> RectPrimitive {
    let margin = 2.0;
    let room = TILE - 2.0 * margin;
    let (w, h) = (rng.range(6.0, room), rng.range(6.0, room));
    let origin = Point::new(
        tile.origin.x + margin + rng.range(0.0, room - w),
        tile.origin.y + margin + rng.range(0.0, room - h),
    );
    let mut shape = RectPrimitive::new(Rect::new(origin, Size::new(w, h)), rng.color(1.0));
    let style = rng.below(4);
    if style & 1 == 1 {
        shape = shape.rounded(rng.range(0.0, w.min(h) * 0.5));
    }
    if style & 2 == 2 {
        let alpha = if rng.below(2) == 0 {
            1.0
        } else {
            rng.range(0.2, 1.0)
        };
        shape = shape.bordered(rng.range(0.5, 4.0), rng.color(alpha));
    }
    shape
}

/// Một ca: các hình của ô (toạ độ của lớp chứa ô), theo thứ tự vẽ.
#[derive(Debug)]
struct Case {
    index: usize,
    group: &'static str,
    /// Cách dựng hình thứ hai (nếu có).
    overlay: &'static str,
    shapes: Vec<RectPrimitive>,
    /// Byte paint MỚI ca này thêm vào buffer paint của lớp (gradient dùng chung không cộng).
    paint_bytes: u64,
}

fn paint_stops(paint: &Paint) -> u64 {
    match paint {
        Paint::Linear(g) => g.stops().len() as u64,
        Paint::Radial(g) => g.stops().len() as u64,
        _ => 0,
    }
}

fn gradient_bytes(paint: &Paint) -> u64 {
    16 + 20 * paint_stops(paint)
}

/// Ca `index` trong ô `tile`. Một phần tư số ca có hình thứ hai chồng lên hình đầu: gradient khác, mọi
/// stop trong suốt (trộn premultiplied); hoặc CÙNG gradient (cùng `Arc<Paint>`, hay `Paint` chép sang
/// `Arc` mới: cùng bảng stop, cùng hình học), bộ vẽ dedupe nên không thêm byte paint.
fn random_case(rng: &mut Rng, index: usize, tile: Rect) -> Case {
    let center = Point::new(tile.origin.x + TILE * 0.5, tile.origin.y + TILE * 0.5);
    let (paint, group) = random_paint(rng, center, false);
    let mut paint_bytes = gradient_bytes(&paint);
    let paint = Arc::new(paint);
    let mut base = random_shape(rng, tile);
    base.paint = Some(Arc::clone(&paint));
    let mut shapes = vec![base];
    let mut overlay = "không";
    if rng.below(4) == 0 {
        let mut second = random_shape(rng, tile);
        match rng.below(3) {
            0 => {
                let (other, _) = random_paint(rng, center, true);
                paint_bytes += gradient_bytes(&other);
                second.paint = Some(Arc::new(other));
                overlay = "gradient trong suốt";
            }
            1 => {
                second.paint = Some(Arc::clone(&paint));
                overlay = "cùng Arc";
            }
            _ => {
                second.paint = Some(Arc::new(Paint::clone(&paint)));
                overlay = "cùng bảng stop";
            }
        }
        shapes.push(second);
    }
    Case {
        index,
        group,
        overlay,
        shapes,
        paint_bytes,
    }
}

/// Ô thứ `index` trong lớp của nó: lớp chính cho hàng `< VIEWPORT_ROW`, viewport cho các hàng sau (toạ độ
/// cục bộ của viewport).
fn tile_of(index: usize) -> (Rect, bool) {
    let (col, row) = (index % TILE_COLS, index / TILE_COLS);
    let in_viewport = row >= VIEWPORT_ROW;
    let row = if in_viewport { row - VIEWPORT_ROW } else { row };
    let origin = Point::new(col as f32 * TILE, row as f32 * TILE);
    (Rect::new(origin, Size::new(TILE, TILE)), in_viewport)
}

/// Gốc của viewport trên canvas (dp).
fn viewport_rect() -> Rect {
    Rect::new(
        Point::new(0.0, VIEWPORT_ROW as f32 * TILE),
        Size::new(CANVAS.width, (TILE_ROWS - VIEWPORT_ROW) as f32 * TILE),
    )
}

/// `t` chính xác (`f64`) của `paint` tại điểm `p` (dp).
fn exact_t(paint: &Paint, p: [f64; 2]) -> f64 {
    match paint {
        Paint::Linear(g) => {
            let (sx, sy) = (f64::from(g.start().x), f64::from(g.start().y));
            let (dx, dy) = (f64::from(g.end().x) - sx, f64::from(g.end().y) - sy);
            ((p[0] - sx) * dx + (p[1] - sy) * dy) / (dx * dx + dy * dy)
        }
        Paint::Radial(g) => {
            (p[0] - f64::from(g.center().x)).hypot(p[1] - f64::from(g.center().y))
                / f64::from(g.radius())
        }
        _ => unreachable!("chỉ gradient"),
    }
}

/// Khoảng cách theo `t` tới điểm gián đoạn gần nhất (chuyển cứng; chỗ nối của `Repeat`), như mô hình CPU.
fn distance_to_discontinuity(t: f64, paint: &Paint) -> f64 {
    let (stops, spread) = match paint {
        Paint::Linear(g) => (g.stops(), g.spread()),
        Paint::Radial(g) => (g.stops(), g.spread()),
        _ => unreachable!("chỉ gradient"),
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
    best
}

/// Tâm pixel `px` (pixel vật lý của lớp) nằm trong quad đã nới 1 px của `shape` (vùng shader chạy).
fn touches(shape: &RectPrimitive, scale: f32, px: [f32; 2]) -> bool {
    let r = shape.rect;
    let (x0, y0) = (r.origin.x * scale - 1.0, r.origin.y * scale - 1.0);
    let (x1, y1) = (
        (r.origin.x + r.size.width) * scale + 1.0,
        (r.origin.y + r.size.height) * scale + 1.0,
    );
    (x0..x1).contains(&px[0]) && (y0..y1).contains(&px[1])
}

/// Phân loại một pixel của ca.
enum Verdict {
    /// So; `true` nếu có ít nhất một hình gradient chạm pixel.
    Compare(bool),
    /// Sát điểm gián đoạn: loại.
    Discontinuity,
    /// `|t| > 9`: ngoài miền.
    Outside,
}

fn verdict(case: &Case, scale: f32, px: [f32; 2]) -> Verdict {
    let dp = [
        f64::from(px[0]) / f64::from(scale),
        f64::from(px[1]) / f64::from(scale),
    ];
    let mut painted = false;
    for shape in &case.shapes {
        let Some(paint) = shape.paint.as_deref() else {
            continue;
        };
        if !touches(shape, scale, px) {
            continue;
        }
        painted = true;
        let t = exact_t(paint, dp);
        if t.abs() > T_LIMIT {
            return Verdict::Outside;
        }
        if distance_to_discontinuity(t, paint) < 1e-4 * (1.0 + t.abs()) {
            return Verdict::Discontinuity;
        }
    }
    Verdict::Compare(painted)
}

// ---------------------------------------------------------------- chẩn đoán theo vùng

/// Tên vùng của pixel, theo thứ tự ưu tiên tăng dần (`zone_of` lấy vùng có chỉ số lớn nhất).
const ZONES: [&str; 4] = ["nội thất", "nối viền-nền", "mép ngoài", "gần gián đoạn"];
/// Độ phủ thô (chưa kẹp) cách khoảng `[0, 1]` dưới mức này vẫn tính là phủ phân số: đỉnh lệch cỡ 1/256 px
/// giữa hai adapter đủ đẩy một pixel qua điểm gãy của `clamp`.
const EDGE_SLACK: f32 = 0.01;
/// Pixel cách điểm gián đoạn dưới mức này (pixel vật lý, đo dọc gradient) là "gần gián đoạn".
const NEAR_STOP_PX: f64 = 1.0;
/// Cột phân bố độ lệch: `0..=8` và `>= 9`.
const HIST: usize = 10;

/// Độ phủ thô (chưa kẹp, như `shape_color` trước `clamp`) của một hình tại một pixel.
struct Edges {
    /// `0,5 - outer`: phủ ngoài.
    outer: f32,
    /// `0,5 - (outer + border_width)`: phủ trong (chỉ hình có viền).
    inner: Option<f32>,
    /// Khoảng cách tới điểm gián đoạn gần nhất (pixel vật lý dọc gradient), nếu có điểm gián đoạn.
    gap: Option<f64>,
}

/// Độ dài (dp) ứng với `t` tăng 1: `|∇t| = 1 / length`.
fn t_length(paint: &Paint) -> f64 {
    match paint {
        Paint::Linear(g) => {
            f64::from(g.end().x - g.start().x).hypot(f64::from(g.end().y - g.start().y))
        }
        Paint::Radial(g) => f64::from(g.radius()),
        _ => unreachable!("chỉ gradient"),
    }
}

fn edges(shape: &RectPrimitive, scale: f32, px: [f32; 2]) -> Edges {
    let r = shape.rect;
    let (w, h) = (r.size.width * scale, r.size.height * scale);
    let local = [
        px[0] - (r.origin.x * scale + w * 0.5),
        px[1] - (r.origin.y * scale + h * 0.5),
    ];
    let outer = rounded_box_distance(
        local,
        [w * 0.5, h * 0.5],
        shape.effective_corner_radius() * scale,
    );
    let inner = shape
        .border
        .map(|_| 0.5 - (outer + shape.effective_border_width() * scale));
    let gap = shape.paint.as_deref().and_then(|paint| {
        let dp = [
            f64::from(px[0]) / f64::from(scale),
            f64::from(px[1]) / f64::from(scale),
        ];
        let t = exact_t(paint, dp);
        let gap = distance_to_discontinuity(t, paint) * t_length(paint) * f64::from(scale);
        gap.is_finite().then_some(gap)
    });
    Edges {
        outer: 0.5 - outer,
        inner,
        gap,
    }
}

fn fractional(raw: f32) -> bool {
    raw > -EDGE_SLACK && raw < 1.0 + EDGE_SLACK
}

/// Vùng (chỉ số trong `ZONES`) của pixel: gần gián đoạn nếu một hình gradient phủ pixel và cách điểm gián
/// đoạn < `NEAR_STOP_PX`; mép ngoài nếu phủ ngoài của một hình là phân số; nối viền-nền nếu một hình có viền
/// phủ pixel và phủ trong là phân số; còn lại nội thất. "Phân số" và "phủ" tính cả `EDGE_SLACK`.
fn zone_of(case: &Case, scale: f32, px: [f32; 2]) -> usize {
    let mut zone = 0;
    for shape in case.shapes.iter().filter(|s| touches(s, scale, px)) {
        let e = edges(shape, scale, px);
        let covered = e.outer > -EDGE_SLACK;
        if covered && e.gap.is_some_and(|gap| gap < NEAR_STOP_PX) {
            zone = zone.max(3);
        }
        if fractional(e.outer) {
            zone = zone.max(2);
        }
        if covered && e.inner.is_some_and(fractional) {
            zone = zone.max(1);
        }
    }
    zone
}

/// Độ phủ thô của từng hình chạm pixel (hình trên cùng trước; `h1` là hình vẽ đầu).
fn zone_detail(case: &Case, scale: f32, px: [f32; 2]) -> String {
    let mut parts = Vec::new();
    for (i, shape) in case.shapes.iter().enumerate().rev() {
        if !touches(shape, scale, px) {
            continue;
        }
        let e = edges(shape, scale, px);
        let mut text = format!("h{} phủ ngoài {:.4}", i + 1, e.outer);
        if let Some(inner) = e.inner {
            text += &format!(" phủ trong {inner:.4}");
        }
        if let Some(gap) = e.gap {
            text += &format!(" cách gián đoạn {gap:.3} px");
        }
        parts.push(text);
    }
    parts.join("; ")
}

/// Phân bố độ lệch (max các kênh) theo vùng của một scale.
#[derive(Default)]
struct ZoneStats {
    hist: [[u64; HIST]; 4],
    max: [u8; 4],
    /// Pixel đầu tiên đạt `max` của vùng.
    worst: [String; 4],
}

impl ZoneStats {
    fn add(&mut self, zone: usize, diff: u8, describe: impl FnOnce() -> String) {
        self.hist[zone][usize::from(diff).min(HIST - 1)] += 1;
        if diff > self.max[zone] || self.worst[zone].is_empty() {
            self.max[zone] = self.max[zone].max(diff);
            self.worst[zone] = describe();
        }
    }

    fn summary(&self) -> String {
        let mut parts = Vec::new();
        for (zone, name) in ZONES.iter().enumerate() {
            let count: u64 = self.hist[zone].iter().sum();
            let hist: Vec<String> = self.hist[zone]
                .iter()
                .enumerate()
                .filter(|&(_, &n)| n > 0)
                .map(|(d, n)| {
                    if d == HIST - 1 {
                        format!(">={d}:{n}")
                    } else {
                        format!("{d}:{n}")
                    }
                })
                .collect();
            parts.push(format!(
                "[{name}] {count} px, lệch tối đa {}/255, phân bố {{{}}}, tệ nhất: {}",
                self.max[zone],
                hist.join(" "),
                self.worst[zone]
            ));
        }
        parts.join(" | ")
    }
}

/// Màu tham chiếu (byte của đích `Rgba8UnormSrgb`, nền đặc nên alpha 255) của ca tại tâm pixel `px`.
fn expected(case: &Case, scale: f32, px: [f32; 2]) -> [u8; 4] {
    let mut dst = premultiplied(BACKGROUND);
    for shape in &case.shapes {
        let c = shape_color(shape, scale, px);
        dst = std::array::from_fn(|i| c[i] + dst[i] * (1.0 - c[3]));
    }
    [
        linear_to_srgb8(dst[0]),
        linear_to_srgb8(dst[1]),
        linear_to_srgb8(dst[2]),
        (dst[3].clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

#[derive(Default)]
struct Tally {
    compared: u64,
    compared_painted: u64,
    excluded: u64,
    outside: u64,
    worst: u8,
    /// Số ca có ít nhất một pixel chạm gradient được so.
    valid_cases: usize,
    /// Mẫu gradient (pixel chạm gradient được so) ít nhất của một ca.
    min_case_samples: Option<u64>,
}

/// Pixel của ô ca `index` trong lớp của nó: `(x0, y0, cạnh)` (pixel vật lý).
fn tile_pixels(index: usize, scale: f32) -> (u32, u32, u32) {
    let (tile, _) = tile_of(index);
    (
        (tile.origin.x * scale).round() as u32,
        (tile.origin.y * scale).round() as u32,
        (TILE * scale).round() as u32,
    )
}

/// Số mẫu gradient của ca: pixel của ô được so (`Compare`) VÀ có ít nhất một hình gradient chạm. Chỉ phụ
/// thuộc ca và scale (không cần ảnh), nên tính được trước khi vẽ.
fn gradient_samples(case: &Case, scale: f32) -> u64 {
    let (x0, y0, side) = tile_pixels(case.index, scale);
    let mut samples = 0;
    for y in y0..y0 + side {
        for x in x0..x0 + side {
            let px = [x as f32 + 0.5, y as f32 + 0.5];
            samples += u64::from(matches!(verdict(case, scale, px), Verdict::Compare(true)));
        }
    }
    samples
}

/// Số lần sinh liền tối đa cho một ô trước khi coi bộ sinh là hỏng.
const MAX_ATTEMPTS: usize = 64;

/// Sinh ca cho ô `index` từ luồng `rng`; ca không có mẫu gradient nào (mọi pixel chạm gradient đều ngoài
/// `|t| <= 9` hoặc sát điểm gián đoạn) bị bỏ và SINH LẠI từ chính luồng đó (tất định theo seed). Trả ca và
/// số lần sinh lại.
fn sampled_case(rng: &mut Rng, index: usize, scale: f32, name: &str) -> (Case, usize) {
    for attempt in 0..MAX_ATTEMPTS {
        let case = random_case(rng, index, tile_of(index).0);
        if gradient_samples(&case, scale) > 0 {
            return (case, attempt);
        }
    }
    panic!(
        "seed {SEED:#x} scale {name} ca {index}: {MAX_ATTEMPTS} lần sinh liền không có pixel gradient nào được \
         so"
    );
}

/// Pixel lệch quá `TOLERANCE` của một ca: đếm đủ, mô tả chỉ `keep` pixel đầu.
#[derive(Default)]
struct CaseMisses {
    /// Số pixel lệch theo vùng (chỉ số trong `ZONES`).
    by_zone: [usize; 4],
    /// Mô tả của tối đa `keep` pixel lệch đầu tiên (thứ tự quét).
    lines: Vec<String>,
}

impl CaseMisses {
    fn count(&self) -> usize {
        self.by_zone.iter().sum()
    }
}

/// So mọi pixel của ca `case` (ô ở `(x0, y0)` px của lớp, lớp đặt ở `layer_y` px trên ảnh), ghi độ lệch
/// vào `zones` theo vùng. Đếm MỌI pixel lệch quá `TOLERANCE` theo vùng, mô tả tối đa `keep` pixel đầu. Ca
/// không có pixel chạm gradient nào được so là lỗi (in seed, scale, chỉ số ca): `sampled_case` đã loại các
/// ca đó trước khi vẽ.
fn check_case(
    image: &Image,
    case: &Case,
    (scale, name): (f32, &str),
    (layer_y, keep): (u32, usize),
    tally: &mut Tally,
    zones: &mut ZoneStats,
) -> CaseMisses {
    let (x0, y0, side) = tile_pixels(case.index, scale);
    let mut bad = CaseMisses::default();
    let mut samples = 0;
    for y in y0..y0 + side {
        for x in x0..x0 + side {
            let px = [x as f32 + 0.5, y as f32 + 0.5];
            let painted = match verdict(case, scale, px) {
                Verdict::Compare(painted) => painted,
                Verdict::Discontinuity => {
                    tally.excluded += 1;
                    continue;
                }
                Verdict::Outside => {
                    tally.outside += 1;
                    continue;
                }
            };
            tally.compared += 1;
            samples += u64::from(painted);
            let want = expected(case, scale, px);
            let got = image.pixel(x, y + layer_y);
            let diffs: [u8; 4] = std::array::from_fn(|i| got[i].abs_diff(want[i]));
            let diff = diffs.into_iter().max().unwrap_or(0);
            tally.worst = tally.worst.max(diff);
            let zone = zone_of(case, scale, px);
            let describe = || {
                format!(
                    "ca {} ({x},{}) gpu {got:?} ref {want:?} lệch {diffs:?} [{}] {}",
                    case.index,
                    y + layer_y,
                    ZONES[zone],
                    zone_detail(case, scale, px)
                )
            };
            zones.add(zone, diff, describe);
            if diff > TOLERANCE {
                bad.by_zone[zone] += 1;
                if bad.lines.len() < keep {
                    bad.lines.push(describe());
                }
            }
        }
    }
    assert!(
        samples > 0,
        "seed {SEED:#x} scale {name} ca {}: 0 pixel chạm gradient được so: {case:#?}",
        case.index
    );
    tally.compared_painted += samples;
    tally.valid_cases += 1;
    tally.min_case_samples = Some(tally.min_case_samples.map_or(samples, |m| m.min(samples)));
    bad
}

/// 4.3: 2.000 ca ngẫu nhiên (seed cố định), mỗi ca có mẫu gradient; ảnh GPU khớp tham chiếu CPU ≤ 3/255 ở
/// mọi pixel được so; pixel loại vì sát điểm gián đoạn < 1 %; không gradient nào lùi; byte paint đúng bằng
/// số tính từ dedupe.
#[test]
fn random_gradient_rects_match_the_cpu_reference() {
    let _watchdog = common::watchdog!(600);
    let Some(mut r) = counting_renderer() else {
        return;
    };
    let started = Instant::now();
    let mut rng = Rng(SEED);
    let mut tally = Tally::default();
    let (mut shapes, mut shared, mut translucent, mut far) = (0usize, 0usize, 0usize, 0usize);
    let mut regenerated = 0usize;
    let mut failed = Vec::new();
    let full_diag = std::env::var_os(FULL_DIAG_ENV).is_some();
    let mut detail_left = if full_diag { usize::MAX } else { DETAIL_TOTAL };
    let mut detail_printed = 0usize;
    for (scale, name) in SCALES {
        let cases: Vec<Case> = (0..CASES_PER_SCALE)
            .map(|i| {
                let (case, rejected) = sampled_case(&mut rng, i, scale, name);
                regenerated += rejected;
                case
            })
            .collect();
        let mut main = DisplayList::new();
        let mut content = DisplayList::new();
        let mut solid_main = DisplayList::new();
        let mut solid_content = DisplayList::new();
        for case in &cases {
            let in_viewport = tile_of(case.index).1;
            let (list, solid) = if in_viewport {
                (&mut content, &mut solid_content)
            } else {
                (&mut main, &mut solid_main)
            };
            for shape in &case.shapes {
                list.push_rect(shape.clone());
                let mut plain = shape.clone();
                plain.paint = None;
                solid.push_rect(plain);
            }
            shapes += case.shapes.len();
            shared += usize::from(case.overlay.starts_with("cùng"));
            translucent += usize::from(case.overlay == "gradient trong suốt");
            far += usize::from(case.group == "xa");
        }
        let viewport = viewport_rect();
        main.push_viewport(ViewportPrimitive::new(viewport, BACKGROUND, content));
        solid_main.push_viewport(ViewportPrimitive::new(viewport, BACKGROUND, solid_content));

        let image = r
            .render(&main, CANVAS, scale, BACKGROUND, None)
            .expect("render");
        let stats = r.last_frame_stats();
        assert_eq!(stats.effects_skipped, 0, "{name}: không gradient nào lùi");
        r.render(&solid_main, CANVAS, scale, BACKGROUND, None)
            .expect("render");
        let solid_bytes = r.last_frame_stats().instance_bytes;
        let paint_bytes: u64 = cases.iter().map(|c| c.paint_bytes).sum();
        assert_eq!(
            stats.instance_bytes - solid_bytes,
            paint_bytes,
            "{name}: byte paint (dedupe theo Arc và theo bảng stop)"
        );

        let layer_y = (viewport.origin.y * scale).round() as u32;
        let keep = if full_diag {
            usize::MAX
        } else {
            DETAIL_PER_CASE
        };
        let mut bad_pixels = 0;
        let mut bad_by_zone = [0usize; 4];
        let mut bad_cases = Vec::new();
        let mut zones = ZoneStats::default();
        for case in &cases {
            let y = if tile_of(case.index).1 { layer_y } else { 0 };
            let found = check_case(
                &image,
                case,
                (scale, name),
                (y, keep),
                &mut tally,
                &mut zones,
            );
            if found.count() > 0 {
                bad_pixels += found.count();
                for (sum, n) in bad_by_zone.iter_mut().zip(found.by_zone) {
                    *sum += n;
                }
                bad_cases.push((case, found.lines));
            }
        }
        eprintln!(
            "MEASURED random gradients scale {name} theo vùng: {}",
            zones.summary()
        );
        if bad_pixels > 0 {
            // Tổng và tóm tắt theo vùng luôn in; chi tiết (pixel rồi hình của ca) trong giới hạn dòng.
            let by_zone: Vec<String> = ZONES
                .iter()
                .zip(bad_by_zone)
                .map(|(zone, n)| format!("{zone} {n}"))
                .collect();
            eprintln!(
                "LỆCH seed {SEED:#x} scale {name}: {bad_pixels} pixel lệch quá {TOLERANCE}/255 trong {} \
                 ca; theo vùng: {}",
                bad_cases.len(),
                by_zone.join(", ")
            );
            for (case, lines) in &bad_cases {
                let budget = detail_left.min(lines.len() + 1);
                if budget == 0 {
                    break;
                }
                detail_left -= budget;
                for line in lines.iter().take(budget - 1) {
                    eprintln!("LỆCH scale {name}: {line}");
                }
                eprintln!("LỆCH scale {name} ca {}: {case:?}", case.index);
                detail_printed += budget;
            }
            failed.push(format!(
                "scale {name}: {bad_pixels} pixel trong {} ca",
                bad_cases.len()
            ));
        }
    }
    if !failed.is_empty() && !full_diag {
        eprintln!(
            "LỆCH: in {detail_printed} dòng chi tiết (tối đa {DETAIL_PER_CASE} pixel mỗi ca, \
             {DETAIL_TOTAL} dòng cả test); đặt {FULL_DIAG_ENV}=1 để in mọi pixel và mọi ca lệch"
        );
    }
    // So hết 4 scale rồi mới đỏ (điều kiện đỏ không đổi: một pixel lệch quá dung sai là đỏ).
    assert!(
        failed.is_empty(),
        "seed {SEED:#x}: pixel lệch quá {TOLERANCE}/255: {}; xem các dòng LỆCH và MEASURED ở trên",
        failed.join(", ")
    );
    let total = tally.compared + tally.excluded;
    eprintln!(
        "MEASURED random gradients: seed {SEED:#x}, {} ca hợp lệ (mỗi ca >= 1 pixel chạm gradient được so, ít \
         nhất {} mỗi ca; {regenerated} ca sinh lại vì 0 mẫu), {shapes} hình ({far} ca xa, {shared} ca dùng \
         chung gradient, {translucent} ca gradient trong suốt chồng), {} pixel so ({} có gradient), {} loại \
         (gần điểm gián đoạn), {} ngoài |t| <= 9, lệch tối đa {}/255, {:.1} s",
        tally.valid_cases,
        tally.min_case_samples.unwrap_or(0),
        tally.compared,
        tally.compared_painted,
        tally.excluded,
        tally.outside,
        tally.worst,
        started.elapsed().as_secs_f64()
    );
    assert!(
        tally.valid_cases >= 2_000,
        "chỉ {} ca có mẫu gradient, phải >= 2.000",
        tally.valid_cases
    );
    assert!(
        tally.excluded * 100 < total,
        "loại {}/{total} pixel, phải < 1 %",
        tally.excluded
    );
    assert!(
        tally.compared_painted >= 400_000,
        "quá ít pixel gradient được so: {}",
        tally.compared_painted
    );
}
