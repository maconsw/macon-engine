//! Test của tham chiếu CPU bóng đổ (`super`): `erf`, bảng sai số của phép số so với lời giải đóng, mô hình
//! ngẫu nhiên viết độc lập từ định nghĩa, tính chất của rect bo góc, σ = 0, hợp đồng lỗi và biên, công cụ so
//! ảnh, đột biến. Chạy `cargo test -p macon-engine --lib shadow_ref -- --nocapture` để thấy bảng sai số.

use std::cell::Cell;
use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::*;
use crate::geometry::Color;

/// Một mức 8 bit.
const LEVEL: f64 = 1.0 / 255.0;
/// Bảng σ (px) của yêu cầu.
const SIGMAS: [f64; 7] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
/// Lệch của cạnh trái so với lưới pixel; cạnh trên lệch `0,5 − giá trị này` (cả hai trục gặp 0; 0,25; 0,5).
const GRID_OFFSETS: [f64; 3] = [0.0, 0.25, 0.5];
const SEED: u64 = 0x5EED_0019_0002;

/// splitmix64: tất định, không phụ thuộc crate ngoài.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }
}

/// Công việc (`WORK`) mà `f` làm trong luồng này, kèm kết quả.
fn work_of<T>(f: impl FnOnce() -> T) -> (T, u64) {
    let before = WORK.with(Cell::get);
    let out = f();
    (out, WORK.with(Cell::get) - before)
}

/// Bật một đột biến trong luồng này, tắt khi rơi khỏi phạm vi (cả khi panic).
struct MutationGuard;

impl MutationGuard {
    fn set(m: Mutation) -> Self {
        MUTATION.with(|c| c.set(m));
        Self
    }
}

impl Drop for MutationGuard {
    fn drop(&mut self) {
        MUTATION.with(|c| c.set(Mutation::None));
    }
}

fn center(i: u32) -> f64 {
    f64::from(i) + 0.5
}

fn err_text(e: RefError) -> String {
    format!("{e:?}")
}

// ---------------------------------------------------------------------------------------------------------
// Mô hình độc lập (viết từ định nghĩa, không gọi `RRect::inside_distance`, `axis_closed_form`, hình bóng)
// ---------------------------------------------------------------------------------------------------------

/// `[x0, y0, x1, y1]`.
type Box4 = [f64; 4];

fn is_empty_box(b: Box4) -> bool {
    b[2] - b[0] <= 0.0 || b[3] - b[1] <= 0.0
}

fn model_effective_radius(b: Box4, radius: f64) -> f64 {
    if is_empty_box(b) {
        0.0
    } else {
        radius.max(0.0).min(0.5 * (b[2] - b[0]).min(b[3] - b[1]))
    }
}

/// Khoảng cách có dấu (dương bên trong) tới mép rect bo góc, tính theo tâm góc gần nhất.
fn model_distance(b: Box4, radius: f64, px: f64, py: f64) -> f64 {
    let r = model_effective_radius(b, radius);
    let cx = px.max(b[0] + r).min(b[2] - r);
    let cy = py.max(b[1] + r).min(b[3] - r);
    if px != cx && py != cy {
        r - (px - cx).hypot(py - cy)
    } else {
        (px - b[0]).min(b[2] - px).min(py - b[1]).min(b[3] - py)
    }
}

fn model_mask(b: Box4, radius: f64, px: f64, py: f64) -> f64 {
    if is_empty_box(b) {
        return 0.0;
    }
    (model_distance(b, radius, px, py) + 0.5).clamp(0.0, 1.0)
}

/// Lời giải đóng của rect sắc, viết lại; σ = 0 ⇒ mặt nạ pixel.
fn model_sharp_blur(b: Box4, sigma: f64, px: f64, py: f64) -> f64 {
    if is_empty_box(b) {
        return 0.0;
    }
    if sigma == 0.0 {
        return model_mask(b, 0.0, px, py);
    }
    let t = sigma * SQRT_2;
    let axis = |p: f64, lo: f64, hi: f64| (erf((p - lo) / t) - erf((p - hi) / t)) / 2.0;
    axis(px, b[0], b[2]) * axis(py, b[1], b[3])
}

/// Cận `[dưới, trên]` của mặt nạ mờ của rect bo góc: rect sắc co `r(1 − 1/√2)` mỗi cạnh nằm trong hình
/// (góc của nó nằm trên cung ở 45°), hộp bao chứa hình; tích chập với nhân dương giữ thứ tự. Bán kính 0
/// ⇒ hai cận trùng nhau: đó là phép so với lời giải đóng.
fn model_blur_bounds(b: Box4, radius: f64, sigma: f64, px: f64, py: f64) -> (f64, f64) {
    if is_empty_box(b) {
        return (0.0, 0.0);
    }
    let inset = model_effective_radius(b, radius) * (1.0 - FRAC_1_SQRT_2);
    let inner = [b[0] + inset, b[1] + inset, b[2] - inset, b[3] - inset];
    (
        model_sharp_blur(inner, sigma, px, py),
        model_sharp_blur(b, sigma, px, py),
    )
}

/// Một ca bóng, hình học tính lại trong test theo ADR (QĐ-2).
#[derive(Debug, Clone, Copy)]
struct Spec {
    shape: Box4,
    radius: f64,
    dx: f64,
    dy: f64,
    sigma: f64,
    spread: f64,
    color: Color,
    css: bool,
}

impl Spec {
    fn rrect(&self) -> RRect {
        let [x0, y0, x1, y1] = self.shape;
        RRect::new(x0, y0, x1, y1, self.radius)
    }

    fn shadow(&self) -> Shadow {
        if self.css {
            Shadow::css(self.dx, self.dy, 2.0 * self.sigma, self.spread, self.color)
        } else {
            Shadow::new(self.dx, self.dy, self.sigma, self.color).with_spread(self.spread)
        }
    }

    fn radius_eff(&self) -> f64 {
        model_effective_radius(self.shape, self.radius)
    }

    /// Hình bóng ngoài: dịch offset, nới spread, bán kính `max(0, r + spread)`.
    fn outer_box(&self) -> (Box4, f64) {
        let [x0, y0, x1, y1] = self.shape;
        let s = self.spread;
        (
            [
                x0 - s + self.dx,
                y0 - s + self.dy,
                x1 + s + self.dx,
                y1 + s + self.dy,
            ],
            (self.radius_eff() + s).max(0.0),
        )
    }

    /// Lỗ của bóng trong: co spread, bán kính `max(0, r − spread)`, dịch offset.
    fn hole_box(&self) -> (Box4, f64) {
        let [x0, y0, x1, y1] = self.shape;
        let s = self.spread;
        (
            [
                x0 + s + self.dx,
                y0 + s + self.dy,
                x1 - s + self.dx,
                y1 - s + self.dy,
            ],
            (self.radius_eff() - s).max(0.0),
        )
    }
}

/// Pixel premultiplied phải là `màu × độ phủ` với độ phủ trong `[lo, hi] ± 1/255`.
fn check_pixel(
    kind: &str,
    px: [f64; 4],
    color: [f64; 4],
    bounds: (f64, f64),
    at: (u32, u32),
) -> Result<f64, String> {
    let cov = px[3] / color[3];
    let (lo, hi) = bounds;
    if !(lo - LEVEL..=hi + LEVEL).contains(&cov) {
        return Err(format!(
            "bóng {kind} tại {at:?}: độ phủ {cov} ngoài [{lo}, {hi}] ± 1/255"
        ));
    }
    if px
        .iter()
        .zip(&color)
        .take(3)
        .any(|(v, c)| (v - c * cov).abs() > 1e-12)
    {
        return Err(format!(
            "bóng {kind} tại {at:?}: màu không tỉ lệ với alpha: {px:?}"
        ));
    }
    Ok(if hi - lo == 0.0 {
        (cov - lo).abs()
    } else {
        0.0
    })
}

/// So bóng ngoài và bóng trong của `spec` với mô hình. Trả lệch lớn nhất ở pixel mà hai cận trùng nhau.
fn check_spec(spec: &Spec, width: u32, height: u32) -> Result<f64, String> {
    let outer = outer_shadow(&spec.rrect(), &spec.shadow(), width, height).map_err(err_text)?;
    let inner = inner_shadow(&spec.rrect(), &spec.shadow(), width, height).map_err(err_text)?;
    let color = premultiplied_linear(spec.color).map_err(err_text)?;
    let (ob, or) = spec.outer_box();
    let (hb, hr) = spec.hole_box();
    let mut worst = 0.0f64;
    for y in 0..height {
        for x in 0..width {
            let (px, py) = (center(x), center(y));
            let m = model_mask(spec.shape, spec.radius, px, py);
            let (lo, hi) = model_blur_bounds(ob, or, spec.sigma, px, py);
            let e = check_pixel(
                "ngoài",
                outer.at(x, y),
                color,
                ((1.0 - m) * lo, (1.0 - m) * hi),
                (x, y),
            )?;
            worst = worst.max(e);
            let (lo, hi) = model_blur_bounds(hb, hr, spec.sigma, px, py);
            let e = check_pixel(
                "trong",
                inner.at(x, y),
                color,
                (m * (1.0 - hi), m * (1.0 - lo)),
                (x, y),
            )?;
            worst = worst.max(e);
        }
    }
    Ok(worst)
}

fn random_spec(rng: &mut Rng) -> (Spec, u32, u32) {
    let w = rng.range(2.0, 18.0);
    let h = rng.range(2.0, 18.0);
    let radius = match rng.below(3) {
        0 => 0.0,
        1 => rng.range(0.0, 0.5 * w.min(h)),
        _ => rng.range(0.0, 0.8 * w.min(h)), // có thể vượt nửa cạnh ngắn: kẹp
    };
    let sigma = match rng.below(4) {
        0 => 0.0,
        1 => [0.5, 1.0, 2.0, 4.0][rng.below(4) as usize],
        _ => rng.range(0.25, 5.0),
    };
    let dx = rng.range(-6.0, 6.0);
    let dy = rng.range(-6.0, 6.0);
    let spread = if rng.below(5) == 0 {
        0.0
    } else {
        rng.range(-4.0, 4.0)
    };
    let color = Color::new(
        rng.unit() as f32,
        rng.unit() as f32,
        rng.unit() as f32,
        rng.range(0.05, 1.0) as f32,
    );
    let css = rng.below(3) == 0;
    let margin = KERNEL_CUT_SIGMAS * sigma + dx.abs().max(dy.abs()) + spread.max(0.0) + 3.0;
    let x0 = margin + rng.unit();
    let y0 = margin + rng.unit();
    let spec = Spec {
        shape: [x0, y0, x0 + w, y0 + h],
        radius,
        dx,
        dy,
        sigma,
        spread,
        color,
        css,
    };
    let width = (x0 + w + margin).ceil() as u32;
    let height = (y0 + h + margin).ceil() as u32;
    (spec, width, height)
}

/// Ca rect sắc mỏng: một hoặc hai trục rộng `10^[−3, −0,3)` px (thường hẹp hơn bước lưới mịn), spread 0
/// để hình bóng và lỗ vẫn là rect sắc; σ, offset, màu, `css` ngẫu nhiên như [`random_spec`].
fn random_thin_spec(rng: &mut Rng) -> (Spec, u32, u32) {
    let thin = |rng: &mut Rng| 10f64.powf(rng.range(-3.0, -0.3));
    let long = rng.range(2.0, 18.0);
    let (w, h) = match rng.below(3) {
        0 => (thin(rng), long),
        1 => (long, thin(rng)),
        _ => (thin(rng), thin(rng)),
    };
    let sigma = match rng.below(3) {
        0 => 0.0,
        1 => [0.5, 1.0, 2.0, 4.0][rng.below(4) as usize],
        _ => rng.range(0.25, 5.0),
    };
    let dx = rng.range(-6.0, 6.0);
    let dy = rng.range(-6.0, 6.0);
    let color = Color::new(
        rng.unit() as f32,
        rng.unit() as f32,
        rng.unit() as f32,
        rng.range(0.05, 1.0) as f32,
    );
    let css = rng.below(3) == 0;
    let margin = KERNEL_CUT_SIGMAS * sigma + dx.abs().max(dy.abs()) + 3.0;
    let x0 = margin + rng.unit();
    let y0 = margin + rng.unit();
    let spec = Spec {
        shape: [x0, y0, x0 + w, y0 + h],
        radius: 0.0,
        dx,
        dy,
        sigma,
        spread: 0.0,
        color,
        css,
    };
    let width = (x0 + w + margin).ceil() as u32;
    let height = (y0 + h + margin).ceil() as u32;
    (spec, width, height)
}

/// `cases` ca ngẫu nhiên rồi `thin_cases` ca rect sắc mỏng (cùng dãy số, sau các ca thường). Trả (số ca
/// hình sắc, lệch lớn nhất ở pixel có cận trùng nhau).
fn random_model(cases: usize, thin_cases: usize, seed: u64) -> Result<(usize, f64), String> {
    let mut rng = Rng(seed);
    let mut sharp = 0;
    let mut worst = 0.0f64;
    for case in 0..cases + thin_cases {
        let (spec, width, height) = if case < cases {
            random_spec(&mut rng)
        } else {
            random_thin_spec(&mut rng)
        };
        if spec.radius == 0.0 {
            sharp += 1;
        }
        let e = check_spec(&spec, width, height).map_err(|m| format!("ca {case} {spec:?}: {m}"))?;
        worst = worst.max(e);
    }
    Ok((sharp, worst))
}

// ---------------------------------------------------------------------------------------------------------
// erf
// ---------------------------------------------------------------------------------------------------------

/// Giá trị chuẩn: `math.erf` của Python (CPython, double), in bằng `repr`.
const ERF_REFERENCE: [(f64, f64); 18] = [
    (0.001, 0.0011283787909692365),
    (0.25, 0.27632639016823696),
    (0.5, 0.5204998778130465),
    (1.0, 0.8427007929497149),
    (1.5, 0.9661051464753108),
    (2.0, 0.9953222650189527),
    (2.4999999, 0.9995930477647266),
    (2.5, 0.999593047982555),
    (2.5000001, 0.9995930482003834),
    (3.0, 0.9999779095030014),
    (3.5, 0.9999992569016276),
    (4.0, 0.9999999845827421),
    (4.5, 0.9999999998033839),
    (5.0, 0.9999999999984626),
    (5.5, 0.9999999999999927),
    (5.9999, 1.0),
    (6.0, 1.0),
    (7.0, 1.0),
];

#[test]
fn erf_matches_reference_values() {
    let mut worst = 0.0f64;
    for (x, expected) in ERF_REFERENCE {
        let e = (erf(x) - expected).abs();
        worst = worst.max(e);
        assert!(e <= 1e-12, "erf({x}) = {}, chuẩn {expected}", erf(x));
        assert_eq!(erf(-x), -erf(x), "erf lẻ tại {x}");
    }
    eprintln!("erf: lệch lớn nhất so với giá trị chuẩn = {worst:e} (yêu cầu <= 1e-7)");
    assert_eq!(erf(0.0), 0.0);
    assert!(erf(f64::NAN).is_nan());
    assert_eq!(erf(f64::INFINITY), 1.0);
    assert_eq!(erf(f64::NEG_INFINITY), -1.0);
    // Đơn điệu không giảm, trong [0, 1], liên tục qua hai điểm đổi công thức (2,5 và 6).
    let mut previous = 0.0;
    for i in 0..=7000 {
        let v = erf(f64::from(i) * 1e-3);
        assert!(
            (previous..=1.0).contains(&v),
            "erf không đơn điệu tại {}",
            f64::from(i) * 1e-3
        );
        previous = v;
    }
    for x in [2.5, 6.0] {
        assert!(
            (erf(x - 1e-12) - erf(x)).abs() < 1e-13,
            "erf gián đoạn tại {x}"
        );
    }
}

// ---------------------------------------------------------------------------------------------------------
// Lời giải đóng và bảng sai số
// ---------------------------------------------------------------------------------------------------------

/// Tính tay: σ = 0,5/√2 nên σ√2 = 0,5. Pixel (0, 0) có tâm (0,5; 0,5). Trục x: (0,5 − 0)/0,5 = 1, cạnh
/// phải ở xa ⇒ ½(1 + erf 1). Trục y: (0,5 − 1)/0,5 = −1 ⇒ ½(1 − erf 1). Tích = (1 − erf²1)/4.
fn check_closed_form_hand() -> Result<(), String> {
    let rect = RRect::sharp(0.0, 1.0, 1000.0, 1000.0);
    let field = sharp_rect_closed_form(&rect, 0.5 * FRAC_1_SQRT_2, 1, 1).map_err(err_text)?;
    let expected = 0.07246384339048044;
    let got = field.at(0, 0);
    if (got - expected).abs() > 1e-12 {
        return Err(format!(
            "lời giải đóng tại (0, 0) = {got}, tính tay {expected}"
        ));
    }
    Ok(())
}

#[test]
fn closed_form_matches_hand_values() {
    check_closed_form_hand().unwrap();
    // Một trục: cạnh ngay tại tâm pixel ⇒ ½; rect rất rộng, giữa ⇒ 1.
    let rect = RRect::sharp(0.5, -1e6, 1e6, 1e6);
    let field = sharp_rect_closed_form(&rect, 2.0, 2, 1).unwrap();
    assert!((field.at(0, 0) - 0.5).abs() < 1e-15);
    let wide = RRect::sharp(-1e6, -1e6, 1e6, 1e6);
    assert_eq!(
        sharp_rect_closed_form(&wide, 3.0, 1, 1).unwrap().at(0, 0),
        1.0
    );
}

fn sharp_case(sigma: f64, offset: f64, size: (f64, f64)) -> (RRect, u32, u32) {
    let margin = (KERNEL_CUT_SIGMAS * sigma).ceil() + 2.0;
    let x0 = margin + offset;
    let y0 = margin + 0.5 - offset;
    let rect = RRect::sharp(x0, y0, x0 + size.0, y0 + size.1);
    let width = (rect.x1 + margin).ceil() as u32;
    let height = (rect.y1 + margin).ceil() as u32;
    (rect, width, height)
}

/// Lệch lớn nhất và vị trí.
fn max_abs_diff(a: &Field, b: &Field) -> (f64, u32, u32) {
    let mut worst = (0.0, 0, 0);
    for y in 0..a.height {
        for x in 0..a.width {
            let d = (a.at(x, y) - b.at(x, y)).abs();
            if d > worst.0 {
                worst = (d, x, y);
            }
        }
    }
    worst
}

/// Phép số so với lời giải đóng trên rect sắc; vùng đo là rect ⊕ (⌈4σ⌉ + 2): ngoài đó cả hai cách đều
/// < Φ(−4) ≈ 3,2e-5 nên lệch không thể vượt 1/255.
fn check_table(
    sigmas: &[f64],
    offsets: &[f64],
    sizes: &[(f64, f64)],
    report: bool,
) -> Result<f64, String> {
    let mut overall = 0.0f64;
    for &sigma in sigmas {
        for &size in sizes {
            for &offset in offsets {
                let (rect, w, h) = sharp_case(sigma, offset, size);
                let numeric = shadow_mask_numeric(&rect, sigma, w, h).map_err(err_text)?;
                let closed = sharp_rect_closed_form(&rect, sigma, w, h).map_err(err_text)?;
                let (e, x, y) = max_abs_diff(&numeric, &closed);
                if report {
                    eprintln!(
                        "| {sigma:>4} | {offset:>4} / {:>4} | {:>4} x {:<4} | {e:.3e} | {:.3} | ({x}, {y}) |",
                        0.5 - offset,
                        size.0,
                        size.1,
                        e * 255.0
                    );
                }
                if e > LEVEL {
                    return Err(format!(
                        "σ {sigma}, lệch lưới {offset}, rect {size:?}: lệch {e} > 1/255 tại ({x}, {y})"
                    ));
                }
                overall = overall.max(e);
            }
        }
    }
    Ok(overall)
}

#[test]
fn numeric_matches_closed_form_table() {
    eprintln!("| σ px | lệch x / y | rect px | max |Δ| | ×255 | vị trí |");
    eprintln!("|---|---|---|---|---|---|");
    let worst = check_table(&SIGMAS, &GRID_OFFSETS, &[(13.0, 9.0), (1.5, 1.5)], true).unwrap();
    eprintln!(
        "lệch lớn nhất toàn bảng: {worst:.3e} = {:.3}/255",
        worst * 255.0
    );
    // Đối chứng cho quyết định lưới mịn: chập thẳng mặt nạ pixel (dải 1 px) ở σ = 0,5 lệch quá 1/255.
    let (rect, w, h) = sharp_case(0.5, 0.0, (13.0, 9.0));
    let one_px = convolve(&rect, 0.5, w, h, 1).unwrap();
    let closed = sharp_rect_closed_form(&rect, 0.5, w, h).unwrap();
    let (e, x, y) = max_abs_diff(&one_px, &closed);
    eprintln!(
        "đối chứng dải 1 px, σ = 0,5: lệch {e:.3e} = {:.2}/255 tại ({x}, {y})",
        e * 255.0
    );
    assert!(e > LEVEL);
}

/// Chập 2D trực tiếp (không tách trục), cùng lưới và nhân, để kiểm phép tách hai trục.
fn direct_2d(shape: &RRect, sigma: f64, width: u32, height: u32) -> Field {
    let s = subsamples(sigma);
    let h = 1.0 / f64::from(s);
    let k = (KERNEL_CUT_SIGMAS * sigma / h).ceil() as usize;
    let w1 = kernel(sigma, h, k);
    let sample = fine_sampler(shape, h);
    let mut values = Vec::new();
    for j in 0..height {
        for i in 0..width {
            let mut acc = 0.0;
            for (b, wb) in w1.iter().enumerate() {
                let y = center(j) + (b as f64 - k as f64) * h;
                for (a, wa) in w1.iter().enumerate() {
                    let x = center(i) + (a as f64 - k as f64) * h;
                    acc += sample(x, y) * wa * wb;
                }
            }
            values.push(acc);
        }
    }
    Field {
        width,
        height,
        values,
    }
}

#[test]
fn separable_convolution_equals_direct_2d() {
    for shape in [
        RRect::new(3.3, 2.6, 13.1, 10.9, 3.0),
        RRect::sharp(3.3, 2.6, 13.1, 10.9),
        RRect::sharp(6.2, 2.6, 6.21, 10.9),
    ] {
        let separable = shadow_mask_numeric(&shape, 1.0, 17, 14).unwrap();
        let direct = direct_2d(&shape, 1.0, 17, 14);
        let (e, x, y) = max_abs_diff(&separable, &direct);
        assert!(e <= 1e-12, "{shape:?}: lệch {e} tại ({x}, {y})");
    }
}

// ---------------------------------------------------------------------------------------------------------
// Rect mỏng (hẹp hơn bước lưới mịn)
// ---------------------------------------------------------------------------------------------------------

/// Rect sắc mỏng theo trục x, trục y và cả hai, ở nhiều vị trí so với lưới (cạnh gần tâm pixel, tâm rect
/// trên tâm pixel, tâm rect trên biên ô mẫu): phép số so lời giải đóng `<= 1/255`. Gồm ca của review
/// (rộng 0,002, σ 4, ảnh 1 x 1). Trả lệch lớn nhất.
fn check_thin_sharp_rects(sigmas: &[f64]) -> Result<f64, String> {
    let mut cases = vec![
        (RRect::sharp(0.499, -100.0, 0.501, 100.0), 4.0, 1, 1),
        (RRect::sharp(-100.0, 0.499, 100.0, 0.501), 4.0, 1, 1),
    ];
    for &sigma in sigmas {
        let step = 1.0 / f64::from(subsamples(sigma));
        let margin = (KERNEL_CUT_SIGMAS * sigma).ceil() + 2.0;
        for thin in [1e-3, 0.3 * step, 0.999 * step, 0.75] {
            for frac in [0.0, 0.499, 0.5 - thin / 2.0, 0.5 + step / 2.0 - thin / 2.0] {
                let a = margin + frac;
                let size = (2.0 * margin + 6.0).ceil() as u32;
                cases.push((
                    RRect::sharp(a, margin, a + thin, margin + 5.0),
                    sigma,
                    size,
                    size,
                ));
                cases.push((
                    RRect::sharp(margin, a, margin + 5.0, a + thin),
                    sigma,
                    size,
                    size,
                ));
                cases.push((RRect::sharp(a, a, a + thin, a + thin), sigma, size, size));
            }
        }
    }
    let mut worst = 0.0f64;
    for (rect, sigma, w, h) in cases {
        let numeric = shadow_mask_numeric(&rect, sigma, w, h).map_err(err_text)?;
        let closed = sharp_rect_closed_form(&rect, sigma, w, h).map_err(err_text)?;
        let (e, x, y) = max_abs_diff(&numeric, &closed);
        if e > LEVEL {
            return Err(format!(
                "{rect:?} σ {sigma}: lệch {e} = {:.2}/255 tại ({x}, {y})",
                e * 255.0
            ));
        }
        worst = worst.max(e);
    }
    Ok(worst)
}

#[test]
fn thin_sharp_rects_match_the_closed_form() {
    let sigmas = [MIN_NUMERIC_SIGMA_PX, 0.5, 1.0, 4.0, 16.0];
    let worst = check_thin_sharp_rects(&sigmas).unwrap();
    eprintln!(
        "rect sắc mỏng (rộng 1e-3 .. 0,75 px, σ {sigmas:?}): lệch lớn nhất {worst:.3e} = {:.3}/255",
        worst * 255.0
    );
    // Diện tích mặt nạ mịn của rect sắc là đúng diện tích, kể cả khi hẹp hơn h (h = 0,5 ở σ 4).
    for (shape, area) in [
        (RRect::sharp(2.0, 2.0, 2.002, 5.0), 0.006),
        (RRect::sharp(2.1, 2.3, 7.1, 2.31), 0.05),
        (RRect::sharp(2.7, 2.7, 2.71, 2.71), 1e-4),
    ] {
        let fine = fine_mask_area(&shape, 4.0).unwrap();
        assert!((fine - area).abs() <= 1e-12, "{shape:?}: {fine} ≠ {area}");
    }
}

#[test]
fn thin_rounded_rects_are_out_of_domain() {
    // σ 4 ⇒ h = 0,5. Rect bo góc rộng 0,3 < h: dải SDF của hai mép chồng nhau ⇒ ngoài miền.
    let color = Color::new(0.0, 0.0, 0.0, 1.0);
    let out = RefError::OutOfDomain;
    let shadow = Shadow::new(1.0, 1.0, 4.0, color);
    for thin in [
        RRect::new(4.0, 4.0, 4.3, 14.0, 0.1),
        RRect::new(4.0, 4.0, 14.0, 4.3, 0.1),
    ] {
        assert_eq!(
            shadow_mask_numeric(&thin, 4.0, 20, 20),
            Err(out),
            "{thin:?}"
        );
        assert_eq!(fine_mask_area(&thin, 4.0), Err(out));
        assert_eq!(outer_shadow(&thin, &shadow, 20, 20), Err(out));
        // Ảnh rỗng không che lỗi miền: kiểm đầu vào đi trước đường tắt.
        assert_eq!(shadow_mask_numeric(&thin, 4.0, 0, 20), Err(out));
        // σ = 0 là định nghĩa của mặt nạ pixel, không có giới hạn này; σ nhỏ có h nhỏ hơn 0,3.
        assert!(shadow_mask_numeric(&thin, 0.0, 20, 20).is_ok());
        assert!(shadow_mask_numeric(&thin, 1.0, 20, 20).is_ok());
        // Cùng rect, bán kính 0: độ phủ ô chính xác, trong miền.
        let sharp = RRect::sharp(thin.x0, thin.y0, thin.x1, thin.y1);
        assert!(shadow_mask_numeric(&sharp, 4.0, 20, 20).is_ok());
    }
    // Đúng bằng h: trong miền.
    let edge = RRect::new(4.0, 4.0, 4.5, 14.0, 0.1);
    assert!(shadow_mask_numeric(&edge, 4.0, 20, 20).is_ok());
    assert!(fine_mask_area(&edge, 4.0).is_ok());
    // Rect sắc mỏng + spread > 0: hình bóng có bán kính = spread (ADR) và rộng 0,21 < h ⇒ ngoài miền.
    let line = RRect::sharp(4.0, 4.0, 4.01, 14.0);
    let spread = Shadow::new(0.0, 0.0, 4.0, color).with_spread(0.1);
    assert_eq!(
        outer_shadow(&line, &spread, 20, 20),
        Err(RefError::OutOfDomain)
    );
}

// ---------------------------------------------------------------------------------------------------------
// Mô hình ngẫu nhiên
// ---------------------------------------------------------------------------------------------------------

#[test]
fn random_shadows_match_the_model() {
    let (sharp, worst) = random_model(64, 32, SEED).unwrap();
    eprintln!(
        "mô hình ngẫu nhiên: 64 ca + 32 ca rect sắc mỏng, {sharp} ca bán kính 0; lệch lớn nhất ở pixel có \
         cận trùng nhau (so lời giải đóng/mặt nạ sắc) = {worst:.3e} = {:.3}/255",
        worst * 255.0
    );
    assert!(sharp >= 10 + 32, "ít ca bán kính 0: {sharp}");
}

// ---------------------------------------------------------------------------------------------------------
// Tính chất của rect bo góc
// ---------------------------------------------------------------------------------------------------------

#[test]
fn center_value_decreases_with_sigma() {
    // Hình đối xứng quanh tâm pixel (1, 1) của ảnh 3 x 3; mặt nạ được tính cả ngoài ảnh.
    for (hw, hh, r) in [(4.0, 3.0, 2.0), (15.0, 10.0, 8.0)] {
        let shape = RRect::new(1.5 - hw, 1.5 - hh, 1.5 + hw, 1.5 + hh, r);
        let values: Vec<f64> = SIGMAS
            .iter()
            .map(|&s| shadow_mask_numeric(&shape, s, 3, 3).unwrap().at(1, 1))
            .collect();
        for pair in values.windows(2) {
            assert!(pair[1] <= pair[0] + 1e-12, "tăng theo σ: {values:?}");
        }
        assert!(
            values[0] > 0.99 && values[6] < values[0] - 0.5,
            "{values:?}"
        );
    }
}

#[test]
fn blur_is_mirror_symmetric() {
    // Tâm hình trên biên pixel (ảnh chẵn) và trên tâm pixel (ảnh lẻ); thêm hình vuông đối xứng chéo.
    let cases = [
        (RRect::new(10.0, 8.0, 30.0, 20.0, 5.0), 40, 28),
        (RRect::new(9.5, 7.5, 29.5, 19.5, 5.0), 39, 27),
    ];
    for sigma in [0.0, 0.5, 2.0, 6.0] {
        for (shape, w, h) in cases {
            let f = shadow_mask_numeric(&shape, sigma, w, h).unwrap();
            for y in 0..h {
                for x in 0..w {
                    let v = f.at(x, y);
                    assert!(
                        (v - f.at(w - 1 - x, y)).abs() <= 1e-12,
                        "σ {sigma} ({x}, {y})"
                    );
                    assert!(
                        (v - f.at(x, h - 1 - y)).abs() <= 1e-12,
                        "σ {sigma} ({x}, {y})"
                    );
                }
            }
        }
        let square = RRect::new(10.0, 10.0, 26.0, 26.0, 4.0);
        let f = shadow_mask_numeric(&square, sigma, 36, 36).unwrap();
        for y in 0..36 {
            for x in 0..36 {
                assert!(
                    (f.at(x, y) - f.at(y, x)).abs() <= 1e-12,
                    "σ {sigma} ({x}, {y})"
                );
            }
        }
    }
}

#[test]
fn blur_preserves_mass() {
    // (rect, bán kính); diện tích giải tích w·h − (4 − π)·r².
    let shapes = [
        ([4.25, 5.5, 24.25, 17.5], 0.0),
        ([4.25, 5.5, 24.25, 17.5], 4.0),
        ([3.1, 2.7, 12.6, 9.95], 3.6),
        ([3.0, 3.0, 4.5, 4.5], 0.75),
    ];
    for sigma in [1.0, 2.0, 4.0, 8.0] {
        let margin = (KERNEL_CUT_SIGMAS * sigma).ceil() + 3.0;
        for (b, r) in shapes {
            let shape = RRect::new(
                b[0] + margin,
                b[1] + margin,
                b[2] + margin,
                b[3] + margin,
                r,
            );
            let (w, h) = (b[2] - b[0], b[3] - b[1]);
            let area = w * h - (4.0 - std::f64::consts::PI) * r * r;
            let width = (shape.x1 + margin).ceil() as u32;
            let height = (shape.y1 + margin).ceil() as u32;
            let total = shadow_mask_numeric(&shape, sigma, width, height)
                .unwrap()
                .sum();
            let fine = fine_mask_area(&shape, sigma).unwrap();
            let step = 1.0 / f64::from(subsamples(sigma));
            eprintln!(
                "khối lượng σ {sigma}, rect {w} x {h} r {r}: Σ ảnh mờ {total:.9}, Σ mặt nạ mịn {fine:.9}, \
                 diện tích {area:.9}"
            );
            // Tổng theo bước s của nhân đã cắt lệch 1/s tới 4,5e-5 tương đối (σ = 1; tính trước bằng
            // `f64`), nên mỗi cạnh để lại một phần dư nhỏ: dung sai 1e-5 · diện tích + 1e-4.
            assert!(
                (total - fine).abs() <= 1e-5 * area + 1e-4,
                "Σ ảnh mờ {total} ≠ Σ mặt nạ mịn {fine}"
            );
            // Rect sắc: độ phủ ô chính xác cộng đúng diện tích. Bo góc: cạnh thẳng đúng (dải 1 mẫu, rect
            // rộng >= h); cung tròn đo <= 0,7 h² trên các hình này.
            let tolerance = if r == 0.0 { 1e-9 } else { step * step + 1e-9 };
            assert!(
                (fine - area).abs() <= tolerance,
                "Σ mặt nạ mịn {fine} ≠ diện tích {area} (h = {step})"
            );
        }
    }
}

#[test]
fn values_beyond_three_sigma_stay_below_one_level_and_vanish_past_the_cut() {
    let base = [10.3, 12.6, 30.3, 24.1];
    for sigma in [1.0, 3.0, 8.0] {
        let margin = (KERNEL_CUT_SIGMAS * sigma).ceil() + 3.0;
        let b = base.map(|v| v + margin);
        let shape = RRect::new(b[0], b[1], b[2], b[3], 4.0);
        let (width, height) = ((b[2] + margin).ceil() as u32, (b[3] + margin).ceil() as u32);
        let f = shadow_mask_numeric(&shape, sigma, width, height).unwrap();
        let step = 1.0 / f64::from(subsamples(sigma));
        let mut beyond_three = 0.0f64;
        for y in 0..height {
            for x in 0..width {
                let (px, py) = (center(x), center(y));
                let ex = (b[0] - px).max(px - b[2]).max(0.0);
                let ey = (b[1] - py).max(py - b[3]).max(0.0);
                let dist = ex.max(ey);
                if dist >= 3.0 * sigma {
                    beyond_three = beyond_three.max(f.at(x, y));
                }
                if dist > KERNEL_CUT_SIGMAS * sigma + 1.5 * step + 1e-9 {
                    assert_eq!(f.at(x, y), 0.0, "σ {sigma} ({x}, {y}) ngoài tầm cắt");
                }
            }
        }
        eprintln!("σ {sigma}: lớn nhất ngoài hộp ⊕ 3σ = {beyond_three:.3e}");
        assert!(beyond_three < LEVEL, "σ {sigma}: {beyond_three}");
    }
}

// ---------------------------------------------------------------------------------------------------------
// σ = 0 (X11)
// ---------------------------------------------------------------------------------------------------------

/// Ba ca bóng sắc nhìn thấy của X11 (scale 1): ngoài offset (8, 8); ngoài offset 0 spread 4; trong offset
/// (4, 0). Kỳ vọng: đúng mặt nạ pixel theo mô hình, và có pixel bóng phủ trọn.
fn check_sigma_zero_cases() -> Result<(), String> {
    let color = Color::new(0.1, 0.2, 0.3, 0.8);
    let premul = premultiplied_linear(color).map_err(err_text)?;
    for radius in [0.0, 6.0] {
        for (dx, dy, spread, inner) in [
            (8.0, 8.0, 0.0, false),
            (0.0, 0.0, 4.0, false),
            (4.0, 0.0, 0.0, true),
        ] {
            let spec = Spec {
                shape: [20.25, 20.5, 60.25, 50.5],
                radius,
                dx,
                dy,
                sigma: 0.0,
                spread,
                color,
                css: false,
            };
            let (w, h) = (80, 70);
            let image = if inner {
                inner_shadow(&spec.rrect(), &spec.shadow(), w, h)
            } else {
                outer_shadow(&spec.rrect(), &spec.shadow(), w, h)
            }
            .map_err(err_text)?;
            let mut peak = 0.0f64;
            for y in 0..h {
                for x in 0..w {
                    let (px, py) = (center(x), center(y));
                    let m = model_mask(spec.shape, radius, px, py);
                    let expected = if inner {
                        let (hb, hr) = spec.hole_box();
                        m * (1.0 - model_mask(hb, hr, px, py))
                    } else {
                        let (ob, or) = spec.outer_box();
                        model_mask(ob, or, px, py) * (1.0 - m)
                    };
                    let cov = image.at(x, y)[3] / premul[3];
                    if (cov - expected).abs() > 1e-9 {
                        return Err(format!(
                            "σ 0 r {radius} offset ({dx}, {dy}) spread {spread} trong {inner}: ({x}, {y}) \
                             {cov} ≠ {expected}"
                        ));
                    }
                    peak = peak.max(cov);
                }
            }
            if peak < 0.999 {
                return Err(format!(
                    "σ 0 offset ({dx}, {dy}) spread {spread}: không nhìn thấy ({peak})"
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn sigma_zero_shadows_are_sharp_masks() {
    check_sigma_zero_cases().unwrap();
    let shape = RRect::new(3.3, 2.6, 13.1, 10.9, 3.0);
    assert_eq!(
        shadow_mask_numeric(&shape, 0.0, 17, 14).unwrap(),
        pixel_mask(&shape, 17, 14).unwrap()
    );
    let sharp = RRect::sharp(3.3, 2.6, 13.1, 10.9);
    assert_eq!(
        sharp_rect_closed_form(&sharp, 0.0, 17, 14).unwrap(),
        pixel_mask(&sharp, 17, 14).unwrap()
    );
}

#[test]
fn smallest_sigma_converges_to_the_sharp_shape() {
    // σ = MIN_NUMERIC_SIGMA_PX: xa mép (|d| >= 0,5 + tầm cắt) bằng mặt nạ pixel; tâm pixel nằm đúng trên
    // cạnh thẳng ⇒ 0,5 (mặt nạ mịn đối xứng qua cạnh).
    let sigma = MIN_NUMERIC_SIGMA_PX;
    let step = 1.0 / f64::from(subsamples(sigma));
    let shape = RRect::new(4.5, 3.3, 20.5, 15.8, 3.0);
    let numeric = shadow_mask_numeric(&shape, sigma, 25, 20).unwrap();
    let mask = pixel_mask(&shape, 25, 20).unwrap();
    // Nhân 2D phủ hình vuông nửa cạnh 4σ: tap xa nhất cách tâm 4σ√2.
    let reach = 0.5_f64.max(KERNEL_CUT_SIGMAS * sigma * SQRT_2 + 2.0 * step);
    for y in 0..20 {
        for x in 0..25 {
            let d = shape.inside_distance(center(x), center(y));
            if d.abs() >= reach {
                assert!(
                    (numeric.at(x, y) - mask.at(x, y)).abs() <= 1e-12,
                    "({x}, {y})"
                );
            }
        }
    }
    assert!(
        (numeric.at(4, 9) - 0.5).abs() <= 1e-12,
        "{}",
        numeric.at(4, 9)
    );
}

#[test]
fn shadow_equal_to_the_shape_at_sigma_zero_leaves_only_an_edge_fringe() {
    // σ 0, offset 0, spread 0: sản phẩm bỏ bóng này (trường hợp bỏ số 3); tham chiếu cho M(1 − M).
    let color = Color::new(0.0, 0.0, 0.0, 1.0);
    let shape = RRect::new(4.3, 3.6, 20.7, 15.2, 5.0);
    let shadow = Shadow::new(0.0, 0.0, 0.0, color);
    let mask = pixel_mask(&shape, 25, 19).unwrap();
    for image in [
        outer_shadow(&shape, &shadow, 25, 19).unwrap(),
        inner_shadow(&shape, &shadow, 25, 19).unwrap(),
    ] {
        let mut peak = 0.0f64;
        for (px, m) in image.rgba.iter().zip(&mask.values) {
            assert!((px[3] - m * (1.0 - m)).abs() <= 1e-15);
            peak = peak.max(px[3]);
        }
        assert!(peak > 0.0 && peak <= 0.25, "{peak}");
    }
}

// ---------------------------------------------------------------------------------------------------------
// Ngữ nghĩa tính tay, CSS, scale
// ---------------------------------------------------------------------------------------------------------

#[test]
fn shadow_shapes_follow_the_adr_formulas() {
    let color = Color::new(0.0, 0.0, 0.0, 1.0);
    let shape = RRect::new(10.0, 10.0, 30.0, 20.0, 3.0);
    let s = Shadow::new(2.0, -1.0, 1.0, color).with_spread(1.5);
    assert_eq!(
        outer_shadow_shape(&shape, &s),
        RRect::new(10.5, 7.5, 33.5, 20.5, 4.5)
    );
    assert_eq!(
        inner_hole_shape(&shape, &s),
        RRect::new(13.5, 10.5, 30.5, 17.5, 1.5)
    );
    let shrink = s.with_spread(-5.0);
    assert_eq!(outer_shadow_shape(&shape, &shrink).radius, 0.0);
    assert_eq!(inner_hole_shape(&shape, &shrink).radius, 8.0);
    // Bán kính vượt nửa cạnh ngắn: dùng bán kính đã kẹp (5) như `effective_corner_radius`.
    let round = RRect::new(10.0, 10.0, 30.0, 20.0, 20.0);
    assert_eq!(outer_shadow_shape(&round, &s).radius, 6.5);
    assert_eq!(
        pixel_mask(&round, 40, 30).unwrap(),
        pixel_mask(&RRect::new(10.0, 10.0, 30.0, 20.0, 5.0), 40, 30).unwrap()
    );
    // Rect sắc, spread > 0: hình bóng có bán kính = spread (ADR: max(0, r + spread); CSS giữ góc sắc).
    let sharp = RRect::sharp(10.0, 10.0, 30.0, 20.0);
    assert_eq!(outer_shadow_shape(&sharp, &s.with_spread(4.0)).radius, 4.0);
}

#[test]
fn inner_shadow_with_an_empty_hole_fills_the_shape() {
    let color = Color::new(0.5, 0.0, 1.0, 0.5);
    let premul = premultiplied_linear(color).unwrap();
    // sRGB 0,5 ⇒ tuyến tính 0,21404114048223255 (`math.pow` của Python).
    assert!((premul[0] - 0.21404114048223255 * 0.5).abs() <= 1e-15);
    assert_eq!(premul[1..], [0.0, 0.5, 0.5]);
    let shape = RRect::new(4.3, 3.6, 20.7, 15.2, 5.0);
    let image = inner_shadow(
        &shape,
        &Shadow::new(1.0, 2.0, 3.0, color).with_spread(100.0),
        25,
        19,
    )
    .unwrap();
    let mask = pixel_mask(&shape, 25, 19).unwrap();
    for (px, m) in image.rgba.iter().zip(&mask.values) {
        assert_eq!(*px, premul.map(|c| c * m));
    }
    // Alpha 0 ⇒ ảnh 0.
    let clear = Color::new(1.0, 1.0, 1.0, 0.0);
    let none = outer_shadow(&shape, &Shadow::new(3.0, 3.0, 2.0, clear), 25, 19).unwrap();
    assert!(none.rgba.iter().all(|px| *px == [0.0; 4]));
}

fn check_css() -> Result<(), String> {
    // `css(.., blur 4, ..)` phải cho đúng ảnh của mô hình với σ = 2 (X3).
    let color = Color::new(0.2, 0.4, 0.6, 0.9);
    let shape = RRect::sharp(8.25, 6.5, 20.25, 15.5);
    let image = outer_shadow(&shape, &Shadow::css(1.5, -1.0, 4.0, -1.0, color), 30, 24)
        .map_err(err_text)?;
    let premul = premultiplied_linear(color).map_err(err_text)?;
    let shadow_box = [
        8.25 + 1.0 + 1.5,
        6.5 + 1.0 - 1.0,
        20.25 - 1.0 + 1.5,
        15.5 - 1.0 - 1.0,
    ];
    for y in 0..24 {
        for x in 0..30 {
            let (px, py) = (center(x), center(y));
            let expected = model_sharp_blur(shadow_box, 2.0, px, py)
                * (1.0 - model_mask([8.25, 6.5, 20.25, 15.5], 0.0, px, py));
            let cov = image.at(x, y)[3] / premul[3];
            if (cov - expected).abs() > LEVEL {
                return Err(format!("css tại ({x}, {y}): {cov} ≠ {expected}"));
            }
        }
    }
    Ok(())
}

#[test]
fn css_blur_is_twice_sigma() {
    let color = Color::new(0.2, 0.4, 0.6, 0.9);
    let css = Shadow::css(1.5, -1.0, 4.0, -1.0, color);
    assert_eq!(css, Shadow::new(1.5, -1.0, 2.0, color).with_spread(-1.0));
    check_css().unwrap();
}

#[test]
fn scaled_multiplies_every_length() {
    let color = Color::new(0.2, 0.4, 0.6, 0.9);
    let shape = RRect::new(1.0, 2.0, 5.0, 7.0, 1.5);
    assert_eq!(shape.scaled(2.0), Ok(RRect::new(2.0, 4.0, 10.0, 14.0, 3.0)));
    let shadow = Shadow::new(1.0, -2.0, 3.0, color).with_spread(-0.5);
    assert_eq!(
        shadow.scaled(1.5),
        Ok(Shadow::new(1.5, -3.0, 4.5, color).with_spread(-0.75))
    );
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(shape.scaled(bad), Err(RefError::InvalidScale), "{bad}");
        assert_eq!(shadow.scaled(bad), Err(RefError::InvalidScale), "{bad}");
    }
    check_scaled_results().unwrap();
    // σ đúng bằng trần sau quy đổi vẫn hợp lệ.
    let at_cap = Shadow::new(0.0, 0.0, MAX_SIGMA_PX / 2.0, color).scaled(2.0);
    assert_eq!(at_cap.map(|s| s.sigma), Ok(MAX_SIGMA_PX));
}

/// Kết quả của `scaled` được kiểm sau khi nhân: toạ độ, bán kính, offset, spread tràn thành `±∞` và σ
/// vượt trần sau quy đổi đều là lỗi, không phải `Ok` mà chính tham chiếu sẽ từ chối lúc dùng.
fn check_scaled_results() -> Result<(), String> {
    let color = Color::new(0.0, 0.0, 0.0, 1.0);
    let geometry = RefError::InvalidGeometry;
    let cases = [
        RRect::sharp(1.0, 0.0, 2.0, 1.0),
        RRect::sharp(0.0, 1.0, 1.0, 2.0),
        RRect::sharp(-2.0, 0.0, -1.0, 1.0),
        RRect::new(0.0, 0.0, 0.0, 0.0, 2.0),
    ];
    for shape in cases {
        let got = shape.scaled(f64::MAX);
        if got != Err(geometry) {
            return Err(format!("{shape:?}.scaled(f64::MAX) = {got:?}"));
        }
    }
    let shadows = [
        Shadow::new(1e308, 0.0, 1.0, color),
        Shadow::new(0.0, -1e308, 1.0, color),
        Shadow::new(0.0, 0.0, 1.0, color).with_spread(1e308),
    ];
    for shadow in shadows {
        let got = shadow.scaled(10.0);
        if got != Err(geometry) {
            return Err(format!("{shadow:?}.scaled(10) = {got:?}"));
        }
    }
    let got = Shadow::new(0.0, 0.0, MAX_SIGMA_PX, color).scaled(2.0);
    if got != Err(RefError::InvalidSigma) {
        return Err(format!("σ {MAX_SIGMA_PX} × 2 = {got:?}"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------
// Hợp đồng lỗi và biên
// ---------------------------------------------------------------------------------------------------------

#[test]
fn every_entry_point_rejects_invalid_input() {
    let color = Color::new(0.2, 0.4, 0.6, 0.9);
    let good = RRect::new(2.0, 2.0, 8.0, 7.0, 1.0);
    let shadow = Shadow::new(1.0, 1.0, 1.0, color);
    let geometry = RefError::InvalidGeometry;

    // Hình sai: mọi đường vào nhận hình.
    let mut bad_shapes = Vec::new();
    for field in 0..5 {
        for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut c = [good.x0, good.y0, good.x1, good.y1, good.radius];
            c[field] = v;
            bad_shapes.push(RRect::new(c[0], c[1], c[2], c[3], c[4]));
        }
    }
    bad_shapes.push(RRect::new(2.0, 2.0, 8.0, 7.0, -1.0));
    for shape in bad_shapes {
        assert_eq!(pixel_mask(&shape, 4, 4), Err(geometry), "{shape:?}");
        assert_eq!(shadow_mask_numeric(&shape, 1.0, 4, 4), Err(geometry));
        assert_eq!(sharp_rect_closed_form(&shape, 1.0, 4, 4), Err(geometry));
        assert_eq!(fine_mask_area(&shape, 1.0), Err(geometry));
        assert_eq!(outer_shadow(&shape, &shadow, 4, 4), Err(geometry));
        assert_eq!(inner_shadow(&shape, &shadow, 4, 4), Err(geometry));
        assert_eq!(shape.scaled(2.0), Err(geometry));
    }
    // Lời giải đóng chỉ cho rect sắc.
    assert_eq!(sharp_rect_closed_form(&good, 1.0, 4, 4), Err(geometry));

    // Offset/spread sai.
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for s in [
            Shadow::new(v, 0.0, 1.0, color),
            Shadow::new(0.0, v, 1.0, color),
            Shadow::new(0.0, 0.0, 1.0, color).with_spread(v),
        ] {
            assert_eq!(outer_shadow(&good, &s, 4, 4), Err(geometry), "{s:?}");
            assert_eq!(inner_shadow(&good, &s, 4, 4), Err(geometry), "{s:?}");
            assert_eq!(s.scaled(2.0), Err(geometry), "{s:?}");
        }
    }

    // σ sai. 0,1 nằm trong (0, MIN_NUMERIC_SIGMA_PX): phép số từ chối, lời giải đóng nhận.
    let sharp = RRect::sharp(2.0, 2.0, 8.0, 7.0);
    for sigma in [f64::NAN, -1.0, f64::INFINITY, MAX_SIGMA_PX * 1.01, 0.1] {
        let s = Shadow::new(1.0, 1.0, sigma, color);
        assert_eq!(
            shadow_mask_numeric(&good, sigma, 4, 4),
            Err(RefError::InvalidSigma),
            "{sigma}"
        );
        assert_eq!(
            fine_mask_area(&good, sigma),
            Err(RefError::InvalidSigma),
            "{sigma}"
        );
        assert_eq!(
            outer_shadow(&good, &s, 4, 4),
            Err(RefError::InvalidSigma),
            "{sigma}"
        );
        assert_eq!(
            inner_shadow(&good, &s, 4, 4),
            Err(RefError::InvalidSigma),
            "{sigma}"
        );
        let closed = sharp_rect_closed_form(&sharp, sigma, 4, 4);
        if sigma == 0.1 {
            assert!(closed.is_ok());
            assert!(s.scaled(2.0).is_ok());
        } else {
            assert_eq!(closed, Err(RefError::InvalidSigma), "{sigma}");
            assert_eq!(s.scaled(2.0), Err(RefError::InvalidSigma), "{sigma}");
        }
    }

    // Màu sai.
    for v in [f32::NAN, -0.1, 1.1, f32::INFINITY] {
        for c in [
            Color::new(v, 0.0, 0.0, 1.0),
            Color::new(0.0, v, 0.0, 1.0),
            Color::new(0.0, 0.0, v, 1.0),
            Color::new(0.0, 0.0, 0.0, v),
        ] {
            let s = Shadow::new(1.0, 1.0, 1.0, c);
            assert_eq!(
                premultiplied_linear(c),
                Err(RefError::InvalidColor),
                "{c:?}"
            );
            assert_eq!(outer_shadow(&good, &s, 4, 4), Err(RefError::InvalidColor));
            assert_eq!(inner_shadow(&good, &s, 4, 4), Err(RefError::InvalidColor));
            let image = outer_shadow(&good, &shadow, 4, 4).unwrap();
            assert_eq!(encode_srgb8(&image, Some(c)), Err(RefError::InvalidColor));
            let actual = encode_srgb8(&image, None).unwrap();
            let r = catch_unwind(AssertUnwindSafe(|| {
                assert_matches_reference(&actual, 4, 4, &image, Some(c), DEFAULT_GPU_TOLERANCE)
            }));
            assert!(r.is_err(), "{c:?}");
        }
    }

    // Quá lớn: ảnh, và lưới mịn (σ nhỏ trên hình lớn).
    let too_large = RefError::TooLarge;
    assert_eq!(pixel_mask(&good, 4096, 1025), Err(too_large));
    assert_eq!(shadow_mask_numeric(&good, 1.0, 4096, 1025), Err(too_large));
    assert_eq!(
        sharp_rect_closed_form(&sharp, 1.0, 4096, 1025),
        Err(too_large)
    );
    assert_eq!(outer_shadow(&good, &shadow, 4096, 1025), Err(too_large));
    assert_eq!(inner_shadow(&good, &shadow, 4096, 1025), Err(too_large));
    let big = RRect::sharp(0.0, 0.0, 600.0, 600.0);
    assert_eq!(
        shadow_mask_numeric(&big, MIN_NUMERIC_SIGMA_PX, 70, 70),
        Err(too_large)
    );
    assert_eq!(fine_mask_area(&big, MIN_NUMERIC_SIGMA_PX), Err(too_large));
}

/// Toạ độ rất xa gốc (chỉ số mẫu vượt `i64` nếu ép kiểu) phải cho `OutOfDomain`, không phải `Ok(0)` của
/// chỉ số bão hoà. Rect cao/rộng ~1e5 px ở `−1e20`: lưới không quá trần.
fn check_fine_area_far_coordinates() -> Result<(), String> {
    for (shape, sigma) in [
        (RRect::sharp(-1e20, 0.0, -1e20 + 1e5, 1.0), 0.0),
        (RRect::sharp(0.0, -1e20, 1.0, -1e20 + 1e5), 0.0),
        (RRect::sharp(1e20, 0.0, 1e20 + 1e5, 1.0), 8.0),
        (RRect::new(0.0, 1e20, 4.0, 1e20 + 1e5, 1.0), 8.0),
    ] {
        let got = fine_mask_area(&shape, sigma);
        if got != Err(RefError::OutOfDomain) {
            return Err(format!("{shape:?} σ {sigma}: {got:?}"));
        }
    }
    Ok(())
}

#[test]
fn fine_mask_area_checks_indices_before_casting() {
    // Rect phủ cả hai phía của 0 tới ±1e20: chỉ số bão hoà thành i64::MIN/MAX nếu ép trước, rồi hiệu
    // tràn (panic khi kiểm tràn, cuộn về 0 khi không). Phải là `TooLarge` trước vòng lặp, cả hai trục.
    for shape in [
        RRect::sharp(-1e20, 0.0, 1e20, 1.0),
        RRect::sharp(0.0, -1e20, 1.0, 1e20),
        RRect::new(-1e20, -1e20, 1e20, 1e20, 3.0),
    ] {
        for sigma in [0.0, 1.0, MAX_SIGMA_PX] {
            let got = catch_unwind(|| fine_mask_area(&shape, sigma));
            assert_eq!(
                got.ok(),
                Some(Err(RefError::TooLarge)),
                "{shape:?} σ {sigma}"
            );
        }
    }
    check_fine_area_far_coordinates().unwrap();
    // Toạ độ lớn nhưng chỉ số trong miền (2⁴⁴, tâm mẫu `m + 0,5` còn chính xác): tính được, đúng 8 pixel.
    let near = 2f64.powi(44);
    let shape = RRect::sharp(near, 0.0, near + 4.0, 2.0);
    assert_eq!(fine_mask_area(&shape, 0.0), Ok(8.0));
}

/// Mọi đường vào có kích thước ảnh: một chiều bằng 0 ⇒ trường/ảnh rỗng, không công việc nào (chiều còn
/// lại `n`). Trả lỗi đầu tiên.
fn check_empty_images(n: u32) -> Result<(), String> {
    let color = Color::new(0.2, 0.4, 0.6, 0.9);
    let shape = RRect::new(1.0, 1.0, 9.0, 7.0, 2.0);
    let sharp = RRect::sharp(1.0, 1.0, 9.0, 7.0);
    let shadow = Shadow::new(1.0, 1.0, 2.0, color);
    let sharp_shadow = Shadow::new(1.0, 1.0, 0.0, color);
    for (w, h) in [(0, n), (n, 0)] {
        let (fields, work) = work_of(|| {
            [
                pixel_mask(&shape, w, h),
                shadow_mask_numeric(&shape, 0.0, w, h),
                shadow_mask_numeric(&shape, 2.0, w, h),
                sharp_rect_closed_form(&sharp, 0.0, w, h),
                sharp_rect_closed_form(&sharp, 2.0, w, h),
            ]
        });
        for (i, f) in fields.iter().enumerate() {
            match f {
                Ok(f) if f.values.is_empty() && (f.width, f.height) == (w, h) => {}
                other => return Err(format!("{w}x{h}, đường vào {i}: {other:?}")),
            }
        }
        let (images, image_work) = work_of(|| {
            [
                outer_shadow(&shape, &shadow, w, h),
                inner_shadow(&shape, &shadow, w, h),
                outer_shadow(&shape, &sharp_shadow, w, h),
                inner_shadow(&shape, &sharp_shadow, w, h),
            ]
        });
        for (i, image) in images.iter().enumerate() {
            match image {
                Ok(img) if img.rgba.is_empty() && encode_srgb8(img, None) == Ok(Vec::new()) => {}
                other => return Err(format!("{w}x{h}, bóng {i}: {other:?}")),
            }
        }
        if work + image_work != 0 {
            return Err(format!(
                "{w}x{h}: ảnh rỗng vẫn làm {} đơn vị việc",
                work + image_work
            ));
        }
    }
    Ok(())
}

#[test]
fn zero_sized_images_return_empty_results_without_work() {
    check_empty_images(u32::MAX).unwrap();
    // Kiểm đầu vào vẫn đi trước đường tắt.
    let bad = RRect::sharp(f64::NAN, 0.0, 1.0, 1.0);
    assert_eq!(
        pixel_mask(&bad, 0, u32::MAX),
        Err(RefError::InvalidGeometry)
    );
    assert_eq!(
        shadow_mask_numeric(&RRect::sharp(0.0, 0.0, 1.0, 1.0), 0.1, u32::MAX, 0),
        Err(RefError::InvalidSigma)
    );
    // Bộ so: ảnh rỗng với chiều còn lại u32::MAX.
    let empty = compare_rgba8(&[], &[], 0, u32::MAX, 3).unwrap();
    assert_eq!((empty.worst, empty.pixels_over), (None, 0));
    let image = RefImage {
        width: u32::MAX,
        height: 0,
        rgba: Vec::new(),
    };
    assert_eq!(encode_srgb8(&image, None), Ok(Vec::new()));
}

/// Ngân sách chập: vượt ⇒ `TooLarge` trước mọi công việc; đúng bằng ngân sách ⇒ chạy, công việc thật
/// không vượt ước lượng.
fn check_work_budget() -> Result<(), String> {
    let shape = RRect::new(3.0, 3.0, 21.0, 17.0, 2.0);
    let s = subsamples(2.0);
    let plan = plan_convolution(&shape, 2.0, 24, 20, s)
        .map_err(err_text)?
        .ok_or("kế hoạch rỗng")?;
    let (got, work) = work_of(|| convolve_with_budget(&shape, 2.0, 24, 20, s, plan.work - 1));
    if got != Err(RefError::TooLarge) || work != 0 {
        return Err(format!(
            "ngân sách {} < ước lượng {}: {:?}, {work} đơn vị việc",
            plan.work - 1,
            plan.work,
            got.map(|f| f.sum())
        ));
    }
    let (got, work) = work_of(|| convolve_with_budget(&shape, 2.0, 24, 20, s, plan.work));
    if got.is_err() || work > plan.work {
        return Err(format!(
            "ngân sách = ước lượng {}: {work} đơn vị việc",
            plan.work
        ));
    }
    Ok(())
}

#[test]
fn convolution_work_is_bounded_before_convolving() {
    check_work_budget().unwrap();
    // Ví dụ của review: rect 2048², ảnh 2048², σ 512 ⇒ ~1,7e10 tích; và rect 512², ảnh 512², σ 32
    // (~1,35e8, trước đây chạy ~7 s ở debug). Cả hai: `TooLarge` tức thì, không đơn vị việc nào.
    for (n, sigma) in [(2048, MAX_SIGMA_PX), (512, 32.0)] {
        let shape = RRect::sharp(0.0, 0.0, f64::from(n), f64::from(n));
        let plan = plan_convolution(&shape, sigma, n, n, subsamples(sigma))
            .unwrap()
            .unwrap();
        let start = std::time::Instant::now();
        let (got, work) = work_of(|| shadow_mask_numeric(&shape, sigma, n, n));
        eprintln!(
            "ngân sách chập: rect/ảnh {n}², σ {sigma}: ước lượng {} đơn vị > {MAX_CONVOLUTION_WORK} ⇒ \
             {got:?} sau {:?}",
            plan.work,
            start.elapsed()
        );
        assert!(plan.work > MAX_CONVOLUTION_WORK);
        assert_eq!((got.map(|f| f.width), work), (Err(RefError::TooLarge), 0));
    }
    // Dưới ngân sách: rect vuông n, ảnh n², σ = n / 3; n nhỏ nhất có ước lượng vượt nửa ngân sách.
    let (n, sigma, shape, plan) = (16u32..)
        .step_by(4)
        .find_map(|n| {
            let sigma = f64::from(n) / 3.0;
            let shape = RRect::sharp(0.0, 0.0, f64::from(n), f64::from(n));
            let plan = plan_convolution(&shape, sigma, n, n, subsamples(sigma))
                .unwrap()
                .unwrap();
            (plan.work > MAX_CONVOLUTION_WORK / 2).then_some((n, sigma, shape, plan))
        })
        .unwrap();
    assert!(plan.work <= MAX_CONVOLUTION_WORK, "{}", plan.work);
    let start = std::time::Instant::now();
    let (field, work) = work_of(|| shadow_mask_numeric(&shape, sigma, n, n).unwrap());
    let elapsed = start.elapsed();
    eprintln!(
        "ngân sách chập: rect/ảnh {n}², σ {sigma:.2}: ước lượng {} đơn vị, thật {work}, {elapsed:?}",
        plan.work
    );
    assert!(work <= plan.work);
    let closed = sharp_rect_closed_form(&shape, sigma, n, n).unwrap();
    assert!(max_abs_diff(&field, &closed).0 <= LEVEL);
    // Ước lượng là cận trên trên các hình khác: bo góc, nằm một phần ngoài ảnh, σ nhỏ (s lớn), σ lớn.
    for (shape, sigma, w, h) in [
        (RRect::new(3.3, 2.6, 13.1, 10.9, 3.0), 1.0, 17, 14),
        (RRect::new(-5.0, 4.0, 30.0, 9.0, 2.0), 0.5, 20, 16),
        (
            RRect::sharp(10.25, -3.0, 12.0, 40.0),
            MIN_NUMERIC_SIGMA_PX,
            24,
            24,
        ),
        (RRect::sharp(0.0, 0.0, 3.0, 2.0), MAX_SIGMA_PX, 9, 7),
    ] {
        let plan = plan_convolution(&shape, sigma, w, h, subsamples(sigma))
            .unwrap()
            .unwrap();
        let (_, work) = work_of(|| shadow_mask_numeric(&shape, sigma, w, h).unwrap());
        assert!(
            work <= plan.work,
            "{shape:?} σ {sigma}: {work} > {}",
            plan.work
        );
    }
}

#[test]
fn degenerate_inputs_are_well_defined() {
    let color = Color::new(0.2, 0.4, 0.6, 0.9);
    let shadow = Shadow::new(1.0, 1.0, 1.0, color);
    let good = RRect::new(2.0, 2.0, 8.0, 7.0, 1.0);
    // Ảnh rỗng.
    for (w, h) in [(0, 0), (0, 5), (5, 0)] {
        assert!(pixel_mask(&good, w, h).unwrap().values.is_empty());
        assert!(
            shadow_mask_numeric(&good, 2.0, w, h)
                .unwrap()
                .values
                .is_empty()
        );
        assert!(
            sharp_rect_closed_form(&RRect::sharp(1.0, 1.0, 3.0, 3.0), 2.0, w, h)
                .unwrap()
                .values
                .is_empty()
        );
        assert!(outer_shadow(&good, &shadow, w, h).unwrap().rgba.is_empty());
        assert!(inner_shadow(&good, &shadow, w, h).unwrap().rgba.is_empty());
    }
    // Hình rỗng (rộng 0, đảo chiều): mặt nạ 0, diện tích 0, bóng trong 0.
    for empty in [
        RRect::sharp(5.0, 2.0, 5.0, 8.0),
        RRect::new(8.0, 7.0, 2.0, 2.0, 1.0),
    ] {
        assert!(empty.is_empty());
        assert!(
            pixel_mask(&empty, 10, 10)
                .unwrap()
                .values
                .iter()
                .all(|v| *v == 0.0)
        );
        assert!(
            shadow_mask_numeric(&empty, 2.0, 10, 10)
                .unwrap()
                .values
                .iter()
                .all(|v| *v == 0.0)
        );
        assert_eq!(fine_mask_area(&empty, 2.0), Ok(0.0));
        assert!(
            inner_shadow(&empty, &shadow, 10, 10)
                .unwrap()
                .rgba
                .iter()
                .all(|p| *p == [0.0; 4])
        );
    }
    // Hình rỗng nhưng spread > 0: hình bóng không rỗng, M = 0 nên bóng ngoài là màu × B.
    let line = RRect::sharp(5.0, 2.0, 5.0, 8.0);
    let s = shadow.with_spread(2.0);
    let image = outer_shadow(&line, &s, 12, 12).unwrap();
    let b = shadow_mask_numeric(&outer_shadow_shape(&line, &s), 1.0, 12, 12).unwrap();
    let premul = premultiplied_linear(color).unwrap();
    for (px, v) in image.rgba.iter().zip(&b.values) {
        assert_eq!(*px, premul.map(|c| c * v));
    }
    // Spread làm hình bóng rỗng (đúng bằng −nửa cạnh ngắn) ⇒ bóng ngoài 0.
    let gone = outer_shadow(&good, &shadow.with_spread(-2.5), 12, 12).unwrap();
    assert!(gone.rgba.iter().all(|p| *p == [0.0; 4]));
    // Toạ độ rất lớn, hai phía: 0, không panic.
    for far in [1e12, -1e12] {
        let shape = RRect::new(far, far, far + 10.0, far + 10.0, 2.0);
        assert!(
            shadow_mask_numeric(&shape, 4.0, 8, 8)
                .unwrap()
                .values
                .iter()
                .all(|v| *v == 0.0)
        );
        assert!(
            sharp_rect_closed_form(&RRect::sharp(far, far, far + 10.0, far + 10.0), 4.0, 8, 8)
                .unwrap()
                .values
                .iter()
                .all(|v| *v == 0.0)
        );
    }
    // σ lớn nhất trên ảnh nhỏ: khớp lời giải đóng.
    let small = RRect::sharp(0.0, 0.0, 2.0, 2.0);
    let numeric = shadow_mask_numeric(&small, MAX_SIGMA_PX, 2, 2).unwrap();
    let closed = sharp_rect_closed_form(&small, MAX_SIGMA_PX, 2, 2).unwrap();
    assert!(max_abs_diff(&numeric, &closed).0 <= 1e-9);
    assert!(numeric.at(0, 0) > 0.0);
    // −0,0 là σ = 0.
    assert_eq!(
        shadow_mask_numeric(&good, -0.0, 10, 10).unwrap(),
        pixel_mask(&good, 10, 10).unwrap()
    );
}

// ---------------------------------------------------------------------------------------------------------
// Công cụ so ảnh GPU
// ---------------------------------------------------------------------------------------------------------

#[test]
fn srgb_encoding_matches_hand_values() {
    // Đen alpha 0,5 trên nền trắng: tuyến tính 0,5 ⇒ sRGB 0,7354 ⇒ 187,5 ⇒ 188. Đỏ premultiplied 0,25
    // alpha 0,5 trên nền trắng: đỏ 0,25 + 0,5 = 0,75 ⇒ sRGB 0,8808 ⇒ 224,6 ⇒ 225; lục, lam 0,5 ⇒ 188.
    let image = RefImage {
        width: 2,
        height: 1,
        rgba: vec![[0.0, 0.0, 0.0, 0.5], [0.25, 0.0, 0.0, 0.5]],
    };
    let white = Color::new(1.0, 1.0, 1.0, 1.0);
    assert_eq!(
        encode_srgb8(&image, Some(white)).unwrap(),
        vec![188, 188, 188, 255, 225, 188, 188, 255]
    );
    // Không nền: alpha thẳng; (0,25 / 0,5) = 0,5 ⇒ 188; alpha 127,5 ⇒ 128. Pixel alpha 0 ⇒ 0.
    assert_eq!(
        encode_srgb8(&image, None).unwrap(),
        vec![0, 0, 0, 128, 188, 0, 0, 128]
    );
    let clear = RefImage {
        width: 1,
        height: 1,
        rgba: vec![[0.0; 4]],
    };
    assert_eq!(encode_srgb8(&clear, None).unwrap(), vec![0, 0, 0, 0]);
}

#[test]
fn compare_reports_the_worst_pixel() {
    let color = Color::new(0.0, 0.0, 0.0, 0.6);
    let white = Color::new(1.0, 1.0, 1.0, 1.0);
    let shape = RRect::new(2.0, 2.0, 8.0, 6.0, 1.0);
    let reference = outer_shadow(&shape, &Shadow::new(1.0, 1.0, 1.5, color), 10, 8).unwrap();
    let expected = encode_srgb8(&reference, Some(white)).unwrap();
    let ok = assert_matches_reference(&expected, 10, 8, &reference, Some(white), 0);
    assert_eq!((ok.max_diff, ok.pixels_over, ok.tolerance), (0, 0, 0));
    assert!(ok.passed());

    let mut actual = expected.clone();
    let at = |x: usize, y: usize, c: usize| (y * 10 + x) * 4 + c;
    actual[at(3, 2, 1)] = actual[at(3, 2, 1)].wrapping_sub(4); // nền trắng: kênh lục > 4
    actual[at(7, 5, 0)] = actual[at(7, 5, 0)].wrapping_sub(2);
    let report = compare_rgba8(&actual, &expected, 10, 8, DEFAULT_GPU_TOLERANCE).unwrap();
    assert_eq!(report.max_diff, 4);
    assert_eq!(report.pixels_over, 1);
    let worst = report.worst.unwrap();
    assert_eq!((worst.x, worst.y, worst.channel), (3, 2, 1));
    assert_eq!(worst.expected - worst.actual, 4);
    assert!(!report.passed());
    // Dung sai bao gồm biên: lệch 4 đạt với dung sai 4.
    assert!(
        compare_rgba8(&actual, &expected, 10, 8, 4)
            .unwrap()
            .passed()
    );
    let message = catch_unwind(AssertUnwindSafe(|| {
        assert_matches_reference(
            &actual,
            10,
            8,
            &reference,
            Some(white),
            DEFAULT_GPU_TOLERANCE,
        )
    }))
    .expect_err("phải panic");
    let text = message
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_default();
    assert!(text.contains("(3, 2) kênh 1"), "{text}");

    // Sai kích thước.
    assert_eq!(
        compare_rgba8(&actual[4..], &expected, 10, 8, 3),
        Err(RefError::SizeMismatch)
    );
    assert_eq!(
        compare_rgba8(&actual, &expected, 9, 8, 3),
        Err(RefError::SizeMismatch)
    );
    assert_eq!(
        compare_rgba8(&[], &[], u32::MAX, u32::MAX, 3),
        Err(RefError::SizeMismatch)
    );
    let empty = compare_rgba8(&[], &[], 0, 0, 3).unwrap();
    assert_eq!((empty.worst, empty.pixels_over), (None, 0));
    let r = catch_unwind(AssertUnwindSafe(|| {
        assert_matches_reference(&expected, 8, 10, &reference, Some(white), 3)
    }));
    assert!(r.is_err());
}

/// Ảnh tham chiếu 1 x 1.
fn one_pixel(px: [f64; 4]) -> RefImage {
    RefImage {
        width: 1,
        height: 1,
        rgba: vec![px],
    }
}

/// Pixel sai trong chính ảnh tham chiếu (NaN, ±∞, âm, > 1, màu > alpha) là lỗi, có nền hay không.
fn check_invalid_reference_pixels() -> Result<(), String> {
    let white = Color::new(1.0, 1.0, 1.0, 1.0);
    let bad = [
        [f64::NAN, 0.0, 0.0, 1.0],
        [0.0, 0.0, 0.0, f64::NAN],
        [f64::INFINITY, 0.0, 0.0, 1.0],
        [0.0, f64::NEG_INFINITY, 0.0, 1.0],
        [0.0, 0.0, -0.01, 0.5],
        [0.0, 0.0, 0.0, -0.01],
        [0.0, 0.0, 0.0, 1.01],
        [0.6, 0.0, 0.0, 0.5],
        [0.0, 0.0, 0.5 + 1e-9, 0.5],
    ];
    for px in bad {
        for background in [None, Some(white)] {
            let got = encode_srgb8(&one_pixel(px), background);
            if got != Err(RefError::InvalidImage) {
                return Err(format!("pixel {px:?}, nền {background:?}: {got:?}"));
            }
        }
    }
    Ok(())
}

#[test]
fn encode_rejects_invalid_reference_pixels() {
    check_invalid_reference_pixels().unwrap();
    // Sai khác làm tròn (≤ `PIXEL_ROUNDING_TOLERANCE`) được nhận và kẹp khi mã hoá.
    let t = PIXEL_ROUNDING_TOLERANCE / 2.0;
    assert_eq!(
        encode_srgb8(&one_pixel([1.0 + t, 0.0, 0.0, 1.0 + t]), None),
        Ok(vec![255, 0, 0, 255])
    );
    assert_eq!(
        encode_srgb8(&one_pixel([-t, -t, 0.0, -t]), None),
        Ok(vec![0, 0, 0, 0])
    );
    // Số pixel phải bằng rộng × cao.
    let short = RefImage {
        width: 2,
        height: 1,
        rgba: vec![[0.0; 4]],
    };
    assert_eq!(encode_srgb8(&short, None), Err(RefError::SizeMismatch));
    let long = RefImage {
        width: 1,
        height: 1,
        rgba: vec![[0.0; 4]; 2],
    };
    assert_eq!(encode_srgb8(&long, None), Err(RefError::SizeMismatch));
    // Bộ so cũng không nuốt lỗi đó: panic thay vì so với pixel đen.
    let nan = one_pixel([f64::NAN, 0.0, 0.0, 1.0]);
    let r = catch_unwind(AssertUnwindSafe(|| {
        assert_matches_reference(&[0, 0, 0, 255], 1, 1, &nan, None, DEFAULT_GPU_TOLERANCE)
    }));
    assert!(r.is_err());
    // Ảnh do tham chiếu dựng luôn qua phép kiểm (bóng trắng đục, phủ trọn ở giữa).
    let white = Color::new(1.0, 1.0, 1.0, 1.0);
    let shape = RRect::new(4.0, 4.0, 20.0, 16.0, 3.0);
    for image in [
        outer_shadow(&shape, &Shadow::new(2.0, 2.0, 2.0, white), 26, 22).unwrap(),
        inner_shadow(&shape, &Shadow::new(2.0, 2.0, 2.0, white), 26, 22).unwrap(),
    ] {
        assert!(encode_srgb8(&image, None).is_ok());
    }
}

// ---------------------------------------------------------------------------------------------------------
// Đột biến
// ---------------------------------------------------------------------------------------------------------

/// Một phép kiểm của bộ đột biến.
type Check = fn() -> Result<(), String>;

/// Các phép kiểm nhanh; trả tên phép kiểm đỏ.
fn mutation_suite() -> Vec<&'static str> {
    let checks: [(&'static str, Check); 11] = [
        ("lời giải đóng tính tay", check_closed_form_hand),
        ("bảng sai số rút gọn", || {
            check_table(&[0.5, 2.0], &[0.0, 0.5], &[(13.0, 9.0)], false).map(|_| ())
        }),
        ("mô hình ngẫu nhiên (16 + 8 ca)", || {
            random_model(16, 8, SEED).map(|_| ())
        }),
        ("css σ = blur / 2", check_css),
        ("σ = 0 (X11)", check_sigma_zero_cases),
        ("scale kiểm kết quả", check_scaled_results),
        ("pixel ảnh tham chiếu", check_invalid_reference_pixels),
        ("diện tích mịn, toạ độ xa", check_fine_area_far_coordinates),
        ("ảnh rỗng không tính", || check_empty_images(1 << 16)),
        ("ngân sách chập", check_work_budget),
        ("rect sắc mỏng", || {
            check_thin_sharp_rects(&[4.0]).map(|_| ())
        }),
    ];
    checks
        .iter()
        .filter(|(_, check)| check().is_err())
        .map(|(name, _)| *name)
        .collect()
}

#[test]
fn mutations_are_caught() {
    assert!(mutation_suite().is_empty(), "bộ kiểm đỏ khi không đột biến");
    for mutation in [
        Mutation::KernelNotNormalized,
        Mutation::KernelCutOneSigma,
        Mutation::ClosedFormNoSqrt2,
        Mutation::SpreadSignFlipped,
        Mutation::CssSigmaIsBlur,
        Mutation::InsetNotInverted,
        Mutation::OnePixelAaBand,
        Mutation::OffsetSignFlipped,
        Mutation::OuterNotClipped,
        Mutation::ScaledResultUnchecked,
        Mutation::ImagePixelsUnchecked,
        Mutation::FineAreaCastBeforeCheck,
        Mutation::EmptyImageNotShortCircuited,
        Mutation::WorkBudgetIgnored,
        Mutation::SharpRectSdfBand,
    ] {
        let caught = {
            let _guard = MutationGuard::set(mutation);
            mutation_suite()
        };
        eprintln!("đột biến {mutation:?}: bị bắt bởi {caught:?}");
        assert!(!caught.is_empty(), "đột biến {mutation:?} không bị bắt");
    }
    assert!(mutation_suite().is_empty(), "đột biến không được tắt");
}
