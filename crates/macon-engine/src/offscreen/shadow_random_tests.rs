//! Ngẫu nhiên GPU của bóng (WP-SHADOW kế hoạch 4.4, SHADOW-b): 2.000 ca (500 ca × 4 scale), mỗi ca một ô
//! 24 × 24 dp trên canvas 600 × 480 dp, bọc trong một `ClipGroup` đúng bằng ô (phần bóng ra ngoài ô bị cắt nên
//! các ô không ảnh hưởng nhau). Mỗi scale vẽ HAI lần: nền đục `BG` và nền trong suốt (alpha 0).
//!
//! Tham chiếu tính tại chỗ, độc lập với `gpu::shadow::plan_shadow` và bộ mã hoá instance: hình học bóng dựng
//! bằng `f64` từ tham số dp theo ngữ nghĩa công bố (hình bóng/lỗ của `graphics::shadow_ref`, kẹp offset/spread
//! `±2^14` px, σ `<= MAX_EFFECT_SIGMA_DP`, ngưỡng `SIGMA_IDENTITY_PX`, ba điều kiện bỏ của ADR 4.2); mặt nạ
//! mờ là mô hình `f64` của thuật toán (`gpu::shadow::model::blur`) với `REF_SEGMENTS` = 16 đoạn (shader dùng 8;
//! mô hình 16 đoạn lệch CPU-REF tối đa 0,65/255 trên lưới của SHADOW-a, mục 10.2), mặt nạ sắc là
//! `clamp(0,5 + d)`; hình (nền, viền) theo công thức của `rect.wgsl`; ghép theo thứ tự vẽ (bóng ngoài → hình →
//! bóng trong, từng hình) trong tuyến tính premultiplied rồi mã hoá sRGB 8 bit. Thêm: với mọi ca mà mọi bóng có
//! σ px = 0 hoặc trong `CREF_SIGMA_PX` (ít nhất `CREF_PER_SCALE` ca mỗi scale), so MỌI pixel của ô với ảnh
//! ghép từ phép chập số của CPU-REF (`shadow_mask_numeric`/`pixel_mask`), độc lập với thuật toán của shader.
//!
//! Miền đã chốt (rustdoc `BoxShadow`, `plan_shadow`): hình `|x|, |y|, |x + w|, |y + h| <= 2^15` px, `w, h <=
//! 2^15` px, tham số kẹp `±2^14` px, `N = 8`. Hai nhóm (tỉ lệ theo số lần sinh, trước khi loại ca không thấy
//! bóng): thường (70 %: hình 2..28 dp quanh ô, σ dp: 1/8 là 0, 1/8 dưới ngưỡng `0,25` px, còn lại log-đều
//! `[0,25; 48]`, 3 % gán thẳng trường σ trong `[48, 80]` để kẹp 64 dp lúc vẽ; offset ±16 dp, spread ±8 dp; 1..3
//! hình chồng nhau) và miền lớn (30 %: hình rất lớn tới `2^15` px có góc/cạnh trong ô; hình ở xa với
//! offset/spread lớn kéo mép hình bóng về ô; hình phủ ô với bóng trong offset/spread lớn; tham số tới
//! `1,25 · 2^14` px, tức vượt cận kẹp). Phủ: bóng ngoài, bóng trong, cả hai trên một hình, bo góc (gồm nửa cạnh
//! ngắn), viền, nền hình trong suốt/bán trong suốt/đục, màu bóng có alpha.
//!
//! Hình gradient (kế hoạch 4.4: 1/4 số hình): `GRADIENT_PERCENT` % số hình tô gradient tuyến tính hoặc xuyên
//! tâm, 2..6 stop tăng ngặt (hai stop liền kề cách ít nhất nửa bước đều), stop đục hoặc có alpha, `Clamp` hay
//! `Reflect` (gradient liên tục: không có điểm gián đoạn nên không cần loại pixel như `paint_random`), hình học
//! quanh ô (`L` 10..100 dp, bán kính 5..120 dp). Tham chiếu của hình gradient như `fs_paint` (màu
//! `LinearGradient::sample`/`RadialGradient::sample` tại tâm pixel, viền trộn premultiplied), bóng như hình màu
//! đặc. Sàn: số hình gradient `>= 1/4` số hình đã nhận (assert), cùng sàn cho tuyến tính, xuyên tâm, gradient có
//! bóng ngoài, có bóng trong, có viền, stop có alpha.
//!
//! So: nền đục so cả 4 kênh; nền trong suốt so alpha mọi pixel và RGB ở pixel có alpha kỳ vọng `>= 64/255`
//! (như `shadows_on_a_transparent_target_match_rgb_and_alpha`). Dung sai theo kế hoạch: 3/255 cho ca mà mọi
//! hình, hình bóng và lỗ đều sắc (bán kính 0), 6/255 (trần Q3) cho ca có bo góc. Mô hình: pixel trên lưới bước
//! `STRIDE` = 2 của ô (1/4 số pixel, pha đổi theo ca; mô hình `f64` 16 đoạn chạy ở debug nên không so hết);
//! CPU-REF: mọi pixel của ô.
//!
//! Mỗi ca phải PHÁT HIỆN ĐƯỢC việc mất bóng (Codex shadowb-r1 ý 5): ở ít nhất một pixel được so với mô hình, ảnh
//! tham chiếu có bóng lệch ảnh tham chiếu không bóng (nền đục, kênh lệch nhiều nhất) hơn `SIGNAL_FACTOR` × dung
//! sai của ca. Vì thế nếu GPU bỏ mọi bóng của ca mà vẽ đúng hình (lệch hình `<=` dung sai) thì pixel đó lệch
//! tham chiếu quá dung sai và test đỏ. Thêm: ít nhất một bóng của ca góp độ phủ `alpha · mặt nạ >=
//! CONTRIBUTION_FLOOR` ở pixel được so (bóng đó chắc chắn có instance: ngoài quad, bóng dưới một mức). Mọi hình
//! phải trong miền. Ca không đạt bị bỏ và SINH LẠI từ cùng luồng seed trước khi vẽ (tất định, có đếm), tối đa
//! `MAX_ATTEMPTS` lần liền. Mỗi khung: `FrameStats::shadows` nằm giữa số bóng chắc chắn có instance (tổng của
//! các ca, `>=` số ca) và số bóng không bị bỏ theo ADR. Không bóng hay gradient nào lùi (`effects_skipped` 0).
//! Sàn số ca của từng loại phủ (bộ sinh hỏng thì đỏ).
//!
//! Chẩn đoán: mỗi scale và mỗi nền in một dòng `MEASURED` (phân bố lệch, lệch tối đa theo loại tham chiếu, sắc
//! và bo góc). Khi lệch: so HẾT mọi ca của 4 scale rồi mới đỏ, in seed, tổng pixel/ca lệch, chi tiết tối đa
//! `DETAIL_PER_CASE` pixel mỗi ca và `DETAIL_TOTAL` dòng cả test (pixel, giá trị mặt nạ từng bóng, rồi tham số
//! của ca); `MACON_RANDOM_FULL_DIAG=1` in hết. Điều kiện đỏ/xanh không đổi.

use std::sync::Arc;
use std::time::Instant;

use super::*;
use crate::display_list::{ClipGroup, ClipShape, RectPrimitive};
use crate::geometry::{Point, Rect};
use crate::gpu::shadow_model as model;
use crate::graphics::effect::{BoxShadow, MAX_EFFECT_SIGMA_DP, SIGMA_IDENTITY_PX};
use crate::graphics::gradient::{GradientStop, LinearGradient, Paint, RadialGradient, Spread};
use crate::graphics::shadow_ref::{
    self as cref, RRect, inner_hole_shape, linear_to_srgb, outer_shadow_shape,
    premultiplied_linear, srgb_to_linear,
};

const SEED: u64 = 0x5eed_0019_5ad0_b002;
const CASES_PER_SCALE: usize = 500;
/// Cạnh ô (dp): bội của 4 nên biên ô rơi đúng biên pixel ở cả 4 scale.
const TILE: f32 = 24.0;
const TILE_COLS: usize = 25;
const CANVAS: Size = Size::new(600.0, 480.0);
const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
/// Nền đục (CPU-REF mục 3 ý 4) và nền trong suốt.
const BG: Color = Color::rgb(0.55, 0.6, 0.65);
const CLEAR: Color = Color::new(0.0, 0.0, 0.0, 0.0);
/// Dung sai của kế hoạch (ADR 0019 mục 6; Q3: 6/255 là trần cho rect bo góc).
const SHARP_TOLERANCE: u8 = 3;
const ROUND_TOLERANCE: u8 = 6;
/// Bước lưới pixel được so với mô hình.
const STRIDE: usize = 2;
/// Số đoạn cầu phương của mô hình tham chiếu (shader: 8).
const REF_SEGMENTS: u32 = 16;
/// Cận miền của hình và cận kẹp tham số (px), viết lại ở đây (không lấy hằng của bộ vẽ).
const SHAPE_DOMAIN_PX: f64 = 32_768.0;
const PARAM_CLAMP_PX: f64 = 16_384.0;
/// Phần trăm lần sinh thuộc nhóm miền lớn (trước khi loại ca không thấy bóng).
const LARGE_PERCENT: u64 = 30;
/// Số ca tối thiểu mỗi scale so thêm với phép chập số của CPU-REF (mọi ca đủ điều kiện đều được so), và
/// khoảng σ px (khác 0) của các ca đó.
const CREF_PER_SCALE: usize = 125;
const CREF_SIGMA_PX: (f64, f64) = (0.5, 32.0);
/// Số lần sinh liền tối đa cho một ô trước khi coi bộ sinh là hỏng.
const MAX_ATTEMPTS: usize = 64;
/// Nền trong suốt: RGB chỉ so ở pixel có alpha kỳ vọng từ ngưỡng này (`a >= 0,25`).
const MIN_RGB_ALPHA: u8 = 64;
/// Số pixel lệch in chi tiết tối đa mỗi ca (mọi pixel vẫn được so và đếm).
const DETAIL_PER_CASE: usize = 16;
/// Số dòng chi tiết tối đa của cả test (pixel lệch và tham số của ca lệch), gộp 4 scale và 2 nền.
const DETAIL_TOTAL: usize = 200;
/// Đặt biến này thì in mọi pixel lệch và mọi ca lệch.
const FULL_DIAG_ENV: &str = "MACON_RANDOM_FULL_DIAG";
/// Độ lệch tối đa ghi riêng trong phân bố (từ đây gộp một ô).
const HIST: usize = 10;
/// Phần trăm hình tô gradient (sàn kiểm: `>= 1/4` số hình đã nhận).
const GRADIENT_PERCENT: u64 = 35;
/// Tín hiệu bóng tối thiểu của một ca: lớn hơn `SIGNAL_FACTOR` × dung sai ở ít nhất một pixel được so.
const SIGNAL_FACTOR: u8 = 2;
/// Độ phủ `alpha · mặt nạ` từ đây thì bóng chắc chắn có instance (ngoài quad bóng dưới một mức 8 bit).
const CONTRIBUTION_FLOOR: f64 = 1.0 / 255.0;

fn renderer() -> Option<OffscreenRenderer> {
    match OffscreenRenderer::new(OffscreenConfig::new().with_prefer_software(true)) {
        Ok(renderer) => Some(renderer),
        Err(e @ Error::NoAdapter(_)) if std::env::var_os("MACON_REQUIRE_GPU").is_none() => {
            eprintln!("SKIPPED: {e}");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// PRNG tất định (xorshift64*), như các test ngẫu nhiên khác của crate.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    fn log_range(&mut self, lo: f64, hi: f64) -> f64 {
        (lo.ln() + (hi.ln() - lo.ln()) * self.unit()).exp()
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    fn sign(&mut self) -> f64 {
        if self.below(2) == 0 { -1.0 } else { 1.0 }
    }

    fn color(&mut self, alpha: f64) -> Color {
        Color::new(
            self.unit() as f32,
            self.unit() as f32,
            self.unit() as f32,
            alpha as f32,
        )
    }
}

// ------------------------------------------------------------------------------------------ bộ sinh

#[derive(Debug, Clone)]
struct Case {
    index: usize,
    /// "thường", "rất lớn", "xa kéo về", "phủ ô".
    group: &'static str,
    shapes: Vec<RectPrimitive>,
}

/// Offset nhỏ (dp): 1/5 là 0.
fn small_offset(rng: &mut Rng) -> f64 {
    if rng.chance(20) {
        0.0
    } else {
        rng.range(-16.0, 16.0)
    }
}

/// Độ dài lớn (px) có dấu: 30 % đều trong `[2^14, 1,25 · 2^14]` (vượt cận kẹp), còn lại log-đều `[1, 2^14]`.
fn big_length(rng: &mut Rng) -> f64 {
    let magnitude = if rng.chance(30) {
        rng.range(PARAM_CLAMP_PX, 1.25 * PARAM_CLAMP_PX)
    } else {
        rng.log_range(1.0, PARAM_CLAMP_PX)
    };
    rng.sign() * magnitude
}

/// Bóng ngẫu nhiên (dp ở scale `k`). `big`: một nửa số lần offset và spread lớn (px, tới quá cận kẹp).
fn random_shadow(rng: &mut Rng, k: f64, big: bool) -> BoxShadow {
    let sigma = match rng.below(8) {
        0 => 0.0,
        // σ px dưới ngưỡng `SIGMA_IDENTITY_PX` (đường bóng sắc), không sát ngưỡng.
        1 => rng.range(0.01, 0.24) / k,
        _ => rng.log_range(0.25, 48.0),
    };
    let (mut dx, mut dy) = (small_offset(rng), small_offset(rng));
    let mut spread = if rng.chance(25) {
        0.0
    } else {
        rng.range(-8.0, 8.0)
    };
    if big && rng.chance(50) {
        dx = big_length(rng) / k;
        dy = big_length(rng) / k;
        spread = rng.range(-4_096.0, 1.25 * PARAM_CLAMP_PX) / k;
    }
    let alpha = if rng.chance(20) {
        1.0
    } else {
        rng.range(0.05, 1.0)
    };
    let mut shadow = BoxShadow::new(
        Point::new(dx as f32, dy as f32),
        sigma as f32,
        rng.color(alpha),
    )
    .with_spread(spread as f32);
    if rng.chance(3) {
        // Gán thẳng trường công khai: bộ vẽ kẹp σ về `MAX_EFFECT_SIGMA_DP` lúc vẽ.
        shadow.sigma = rng.range(48.0, 80.0) as f32;
    }
    shadow
}

/// Gradient ngẫu nhiên (dp) quanh ô `tile`: tuyến tính hoặc xuyên tâm, 2..6 stop tăng ngặt (stop `i` lệch tối đa
/// 1/4 bước khỏi `i / (n − 1)`, nên hai stop liền kề cách ít nhất nửa bước, `>= 0,1`), `Clamp` hoặc `Reflect`.
fn random_gradient(rng: &mut Rng, tile: Rect) -> Paint {
    let n = 2 + rng.below(5) as usize;
    let step = 1.0 / (n - 1) as f64;
    let opaque = rng.chance(35);
    let stops = (0..n)
        .map(|i| {
            let offset = if i == 0 {
                if rng.chance(50) {
                    0.0
                } else {
                    rng.range(0.0, 0.25) * step
                }
            } else if i == n - 1 {
                if rng.chance(50) {
                    1.0
                } else {
                    1.0 - rng.range(0.0, 0.25) * step
                }
            } else {
                (i as f64 + rng.range(-0.25, 0.25)) * step
            };
            let alpha = if opaque { 1.0 } else { rng.range(0.2, 1.0) };
            GradientStop::new(offset as f32, rng.color(alpha))
        })
        .collect();
    let spread = if rng.chance(50) {
        Spread::Clamp
    } else {
        Spread::Reflect
    };
    let center = (
        f64::from(tile.origin.x + 0.5 * TILE) + rng.range(-20.0, 20.0),
        f64::from(tile.origin.y + 0.5 * TILE) + rng.range(-20.0, 20.0),
    );
    if rng.chance(50) {
        let angle = rng.range(0.0, std::f64::consts::TAU);
        let length = rng.log_range(10.0, 100.0);
        let (dx, dy) = (angle.cos() * length, angle.sin() * length);
        let before = rng.unit();
        let start = (center.0 - before * dx, center.1 - before * dy);
        LinearGradient::new(
            Point::new(start.0 as f32, start.1 as f32),
            Point::new((start.0 + dx) as f32, (start.1 + dy) as f32),
            stops,
            spread,
        )
        .expect("gradient tuyến tính hợp lệ")
        .into()
    } else {
        RadialGradient::new(
            Point::new(center.0 as f32, center.1 as f32),
            rng.log_range(5.0, 120.0) as f32,
            stops,
            spread,
        )
        .expect("gradient xuyên tâm hợp lệ")
        .into()
    }
}

/// Bo góc, nền, viền, bóng ngẫu nhiên và (`GRADIENT_PERCENT` %) gradient quanh ô `tile` cho hình `rect` (hình
/// học đã đặt).
fn decorate(rng: &mut Rng, rect: RectPrimitive, k: f64, big: bool, tile: Rect) -> RectPrimitive {
    let half = 0.5 * f64::from(rect.rect.size.width.min(rect.rect.size.height));
    let radius = match rng.below(6) {
        0 | 1 => 0.0,
        // Lớn hơn nửa cạnh ngắn: kẹp về nửa cạnh ngắn (hình viên thuốc).
        2 => 4.0 * half,
        _ => rng.range(0.0, half),
    };
    let fill_alpha = match rng.below(3) {
        0 => 0.0,
        1 => rng.range(0.1, 0.9),
        _ => 1.0,
    };
    let mut rect = rect.rounded(radius as f32);
    rect.fill = rng.color(fill_alpha);
    if rng.chance(25) {
        let width = rng.range(0.25, 4.0);
        let alpha = rng.unit();
        let color = rng.color(alpha);
        rect = rect.bordered(width as f32, color);
    }
    let rect = match rng.below(20) {
        0..=7 => rect.with_shadow(random_shadow(rng, k, big)),
        8..=12 => rect.with_inner_shadow(random_shadow(rng, k, big)),
        _ => {
            let outer = random_shadow(rng, k, big);
            rect.with_shadow(outer)
                .with_inner_shadow(random_shadow(rng, k, big))
        }
    };
    if rng.chance(GRADIENT_PERCENT) {
        rect.with_paint(random_gradient(rng, tile))
    } else {
        rect
    }
}

/// Hình (px ở scale `k`) đổi sang dp.
fn rect_px(x: f64, y: f64, w: f64, h: f64, k: f64) -> RectPrimitive {
    let dp = |v: f64| (v / k) as f32;
    RectPrimitive::new(
        Rect::new(Point::new(dp(x), dp(y)), Size::new(dp(w), dp(h))),
        Color::BLACK,
    )
}

/// Ô của ca `index` (dp).
fn tile_rect(index: usize) -> Rect {
    let (col, row) = (index % TILE_COLS, index / TILE_COLS);
    Rect::new(
        Point::new(col as f32 * TILE, row as f32 * TILE),
        Size::new(TILE, TILE),
    )
}

/// Ô của ca `index` ở pixel vật lý: `(x0, y0, cạnh)`.
fn tile_pixels(index: usize, scale: f32) -> (u32, u32, u32) {
    let tile = tile_rect(index);
    (
        (tile.origin.x * scale).round() as u32,
        (tile.origin.y * scale).round() as u32,
        (TILE * scale).round() as u32,
    )
}

/// Nhóm miền lớn (px): hình rất lớn có góc/cạnh trong ô; hình ở xa với offset/spread lớn kéo hình bóng về
/// ô; hình phủ ô với bóng trong offset/spread lớn.
fn large_shapes(rng: &mut Rng, index: usize, k: f64) -> (&'static str, Vec<RectPrimitive>) {
    let (x0, y0, side) = tile_pixels(index, k as f32);
    let (ox, oy, side) = (f64::from(x0), f64::from(y0), f64::from(side));
    let clamp = |v: f64| v.clamp(-PARAM_CLAMP_PX, PARAM_CLAMP_PX);
    match rng.below(20) {
        0..=7 => {
            let (w, h) = (
                rng.log_range(256.0, SHAPE_DOMAIN_PX),
                rng.log_range(256.0, SHAPE_DOMAIN_PX),
            );
            let cx = ox + rng.range(-0.25, 1.25) * side;
            let cy = oy + rng.range(-0.25, 1.25) * side;
            let x = if rng.below(2) == 0 { cx - w } else { cx };
            let y = if rng.below(2) == 0 { cy - h } else { cy };
            let big = rng.chance(30);
            (
                "rất lớn",
                vec![decorate(
                    rng,
                    rect_px(x, y, w, h, k),
                    k,
                    big,
                    tile_rect(index),
                )],
            )
        }
        8..=14 => {
            let (w, h) = (rng.log_range(4.0, 16_384.0), rng.log_range(4.0, 16_384.0));
            let (dx, dy) = (big_length(rng), big_length(rng));
            let spread = rng.range(-0.45 * w.min(h), 1.25 * PARAM_CLAMP_PX);
            // Hình bóng `T` (cạnh `w + 2s`, `h + 2s`) có bán kính `r + s`: spread lớn làm `T` gần tròn, góc hộp
            // bao của `T` trống. Nên một mép (trái hay trên) của `T` rơi quanh ô, tại giữa mép kia.
            let grow = clamp(spread);
            let (tw, th) = (w + 2.0 * grow, h + 2.0 * grow);
            let edge = ox + rng.range(-0.5, 1.0) * side;
            let (ex, ey) = if rng.chance(50) {
                (edge, oy + rng.unit() * side - 0.5 * th)
            } else {
                let edge = oy + (edge - ox);
                (ox + rng.unit() * side - 0.5 * tw, edge)
            };
            let x = ex - clamp(dx) + grow;
            let y = ey - clamp(dy) + grow;
            let mut shape = decorate(rng, rect_px(x, y, w, h, k), k, false, tile_rect(index));
            shape.inner_shadow = None;
            let alpha = rng.range(0.2, 1.0);
            let color = rng.color(alpha);
            let sigma = rng.log_range(0.25, 48.0) as f32;
            let shadow = BoxShadow::new(Point::new((dx / k) as f32, (dy / k) as f32), sigma, color)
                .with_spread((spread / k) as f32);
            ("xa kéo về", vec![shape.with_shadow(shadow)])
        }
        _ => {
            let (w, h) = (
                rng.log_range(2.0 * side, SHAPE_DOMAIN_PX),
                rng.log_range(2.0 * side, SHAPE_DOMAIN_PX),
            );
            let x = ox + 0.5 * side - rng.range(0.05, 0.95) * w;
            let y = oy + 0.5 * side - rng.range(0.05, 0.95) * h;
            let spread = rng.range(-8_192.0, 1.25 * PARAM_CLAMP_PX);
            let (dx, dy) = if rng.chance(50) {
                (big_length(rng), big_length(rng))
            } else {
                // Mép trái/trên của lỗ `H` rơi quanh ô.
                let ex = ox + rng.range(-0.5, 1.0) * side;
                let ey = oy + rng.range(-0.5, 1.0) * side;
                (ex - x - clamp(spread), ey - y - clamp(spread))
            };
            let mut shape = decorate(rng, rect_px(x, y, w, h, k), k, false, tile_rect(index));
            let alpha = rng.range(0.2, 1.0);
            let color = rng.color(alpha);
            let sigma = rng.log_range(0.25, 48.0) as f32;
            shape.inner_shadow = Some(std::sync::Arc::new(
                BoxShadow::new(Point::new((dx / k) as f32, (dy / k) as f32), sigma, color)
                    .with_spread((spread / k) as f32),
            ));
            ("phủ ô", vec![shape])
        }
    }
}

fn random_case(rng: &mut Rng, index: usize, scale: f32) -> Case {
    let k = f64::from(scale);
    if rng.chance(LARGE_PERCENT) {
        let (group, shapes) = large_shapes(rng, index, k);
        return Case {
            index,
            group,
            shapes,
        };
    }
    let tile = tile_rect(index);
    let count = match rng.below(20) {
        0..=10 => 1,
        11..=17 => 2,
        _ => 3,
    };
    let shapes = (0..count)
        .map(|_| {
            let (w, h) = (rng.range(2.0, 28.0), rng.range(2.0, 28.0));
            let x = f64::from(tile.origin.x) + rng.range(-10.0, 22.0);
            let y = f64::from(tile.origin.y) + rng.range(-10.0, 22.0);
            let rect = RectPrimitive::new(
                Rect::new(
                    Point::new(x as f32, y as f32),
                    Size::new(w as f32, h as f32),
                ),
                Color::BLACK,
            );
            decorate(rng, rect, k, false, tile)
        })
        .collect();
    Case {
        index,
        group: "thường",
        shapes,
    }
}

/// Hình trong miền đã chốt (trên instance `f32` của hình, như bộ vẽ).
fn in_domain(rect: &RectPrimitive, scale: f32) -> bool {
    let r = &rect.rect;
    let [x, y, w, h] = [
        r.origin.x * scale,
        r.origin.y * scale,
        r.size.width * scale,
        r.size.height * scale,
    ]
    .map(f64::from);
    let ok = |v: f64| v.abs() <= SHAPE_DOMAIN_PX;
    ok(x) && ok(y) && ok(w) && ok(h) && ok(x + w) && ok(y + h)
}

// ------------------------------------------------------------------------------------------ tham chiếu

/// Bóng đã quy về pixel vật lý: hình bóng `T` (ngoài) hoặc lỗ `H` (trong), σ px (0 ⇒ sắc), màu premultiplied
/// tuyến tính.
#[derive(Debug, Clone, Copy)]
struct Shade {
    target: RRect,
    sigma: f64,
    color: [f64; 4],
}

/// Một hình ở pixel vật lý: hình `S`, độ dày viền, nền và viền (tuyến tính, alpha thẳng), gradient (nếu có,
/// toạ độ dp của list, lấy mẫu tại tâm pixel chia `scale`), hai bóng.
#[derive(Debug, Clone)]
struct Layer {
    shape: RRect,
    border: f64,
    fill: [f64; 4],
    border_color: [f64; 4],
    has_border: bool,
    paint: Option<Arc<Paint>>,
    scale: f64,
    outer: Option<Shade>,
    inner: Option<Shade>,
}

fn straight_linear(c: Color) -> [f64; 4] {
    [
        srgb_to_linear(f64::from(c.r)),
        srgb_to_linear(f64::from(c.g)),
        srgb_to_linear(f64::from(c.b)),
        f64::from(c.a),
    ]
}

/// Bóng `s` của hình `shape` (px) theo ngữ nghĩa công bố; `None` khi bị bỏ (ADR 4.2: alpha 0; σ px dưới
/// ngưỡng, offset 0 và spread `<= 0`; bóng ngoài có hình bóng rỗng).
fn shade(shape: &RRect, s: &BoxShadow, scale: f32, inner: bool) -> Option<Shade> {
    if s.color.a.is_nan() || s.color.a <= 0.0 {
        return None;
    }
    let sigma = f64::from(s.sigma.clamp(0.0, MAX_EFFECT_SIGMA_DP) * scale).min(PARAM_CLAMP_PX);
    let sharp = sigma < f64::from(SIGMA_IDENTITY_PX);
    if sharp && s.offset.x == 0.0 && s.offset.y == 0.0 && s.spread <= 0.0 {
        return None;
    }
    let k = f64::from(scale);
    let px = |v: f32| (f64::from(v) * k).clamp(-PARAM_CLAMP_PX, PARAM_CLAMP_PX);
    let params = cref::Shadow::new(
        px(s.offset.x),
        px(s.offset.y),
        if sharp { 0.0 } else { sigma },
        s.color,
    )
    .with_spread(px(s.spread));
    let target = if inner {
        inner_hole_shape(shape, &params)
    } else {
        outer_shadow_shape(shape, &params)
    };
    if !inner && target.is_empty() {
        return None;
    }
    Some(Shade {
        target,
        sigma: params.sigma,
        color: premultiplied_linear(s.color).expect("màu bóng hợp lệ"),
    })
}

fn layer(rect: &RectPrimitive, scale: f32) -> Layer {
    let r = &rect.rect;
    let (x, y) = (f64::from(r.origin.x), f64::from(r.origin.y));
    let shape = RRect::new(
        x,
        y,
        x + f64::from(r.size.width),
        y + f64::from(r.size.height),
        f64::from(rect.corner_radius),
    )
    .scaled(f64::from(scale))
    .expect("hình hợp lệ");
    let fill = straight_linear(rect.fill);
    Layer {
        shape,
        border: f64::from(rect.effective_border_width()) * f64::from(scale),
        fill,
        border_color: rect.border.map_or(fill, |b| straight_linear(b.color)),
        has_border: rect.border.is_some(),
        paint: rect
            .paint
            .clone()
            .filter(|p| matches!(**p, Paint::Linear(_) | Paint::Radial(_))),
        scale: f64::from(scale),
        outer: rect
            .shadow
            .as_deref()
            .and_then(|s| shade(&shape, s, scale, false)),
        inner: rect
            .inner_shadow
            .as_deref()
            .and_then(|s| shade(&shape, s, scale, true)),
    }
}

/// Mặt nạ của hình bóng/lỗ tại tâm pixel `p`: sắc ⇒ `clamp(0,5 + d)`; mờ ⇒ mô hình `f64`, `REF_SEGMENTS` đoạn.
fn model_mask(s: &Shade, p: [f64; 2]) -> f64 {
    let t = &s.target;
    if t.is_empty() {
        return 0.0;
    }
    if s.sigma == 0.0 {
        return (t.inside_distance(p[0], p[1]) + 0.5).clamp(0.0, 1.0);
    }
    let (a, b) = (0.5 * (t.x1 - t.x0), 0.5 * (t.y1 - t.y0));
    let (x, y) = (p[0] - 0.5 * (t.x0 + t.x1), p[1] - 0.5 * (t.y0 + t.y1));
    model::blur(x, y, a, b, t.effective_radius(), s.sigma, REF_SEGMENTS).clamp(0.0, 1.0)
}

fn over(dst: [f64; 4], src: [f64; 4]) -> [f64; 4] {
    std::array::from_fn(|i| src[i] + dst[i] * (1.0 - src[3]))
}

/// Mặt nạ của bóng thứ `(hình, trong?)` tại pixel đang tính.
type MaskFn<'a> = &'a dyn Fn(usize, bool, &Shade) -> f64;
/// Nhận độ phủ `alpha · mặt nạ` (đã cắt theo hình như khi ghép) của bóng thứ `(hình, trong?)` tại pixel.
type SeenFn<'a> = &'a mut dyn FnMut(usize, bool, f64);

/// Màu premultiplied tuyến tính của hình `l` tại tâm pixel `p`, chưa nhân độ phủ hình `m`; `k` là độ phủ của
/// vùng trong viền. Màu đặc như `rect.wgsl` (trộn viền ở alpha thẳng), gradient như `fs_paint` (màu
/// `sample` tại `p / scale` dp, trộn viền ở premultiplied).
fn shape_color(l: &Layer, p: [f64; 2], k: f64) -> [f64; 4] {
    let Some(paint) = &l.paint else {
        let c: [f64; 4] =
            std::array::from_fn(|j| l.border_color[j] + (l.fill[j] - l.border_color[j]) * k);
        return [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]];
    };
    let at = Point::new((p[0] / l.scale) as f32, (p[1] / l.scale) as f32);
    let g = match &**paint {
        Paint::Linear(g) => g.sample(at),
        Paint::Radial(g) => g.sample(at),
        _ => unreachable!("chỉ giữ gradient trong `Layer::paint`"),
    }
    .map(f64::from);
    if !l.has_border {
        return g;
    }
    let b = l.border_color;
    let b = [b[0] * b[3], b[1] * b[3], b[2] * b[3], b[3]];
    std::array::from_fn(|j| b[j] * (1.0 - k) + g[j] * k)
}

/// Ghép (tuyến tính premultiplied, trên nền trong suốt) các hình tại tâm pixel `p` theo thứ tự vẽ: mỗi hình
/// bóng ngoài → hình (màu đặc hay gradient, viền) → bóng trong. `shadows = false`: bỏ mọi bóng. `seen` nhận độ
/// phủ của từng bóng.
fn composite(layers: &[Layer], p: [f64; 2], shadows: bool, mask: MaskFn, seen: SeenFn) -> [f64; 4] {
    let mut dst = [0.0; 4];
    for (i, l) in layers.iter().enumerate() {
        let inside = l.shape.inside_distance(p[0], p[1]);
        let m = (inside + 0.5).clamp(0.0, 1.0);
        let k = (inside - l.border + 0.5).clamp(0.0, 1.0);
        if shadows && let Some(o) = &l.outer {
            let cover = mask(i, false, o) * (1.0 - m);
            seen(i, false, o.color[3] * cover);
            dst = over(dst, o.color.map(|c| c * cover));
        }
        dst = over(dst, shape_color(l, p, k).map(|c| c * m));
        if shadows && let Some(s) = &l.inner {
            let cover = k * (1.0 - mask(i, true, s));
            seen(i, true, s.color[3] * cover);
            dst = over(dst, s.color.map(|c| c * cover));
        }
    }
    dst
}

/// Lệch lớn nhất giữa các kênh của hai pixel 8 bit.
fn channel_gap(a: [u8; 4], b: [u8; 4]) -> u8 {
    (0..4).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0)
}

/// Mã hoá như `offscreen::Image` (sRGB 8 bit, alpha thẳng), hợp lên `background` trước nếu có.
fn encode(p: [f64; 4], background: Option<[f64; 4]>) -> [u8; 4] {
    let q = background.map_or(p, |b| over(b, p));
    let a = q[3].clamp(0.0, 1.0);
    if a <= 0.0 {
        return [0; 4];
    }
    let c = |v: f64| (linear_to_srgb((v / a).clamp(0.0, 1.0)) * 255.0).round() as u8;
    [c(q[0]), c(q[1]), c(q[2]), (a * 255.0).round() as u8]
}

/// Giá trị kỳ vọng ở một pixel (toạ độ của ảnh).
struct Expect {
    x: u32,
    y: u32,
    opaque: [u8; 4],
    clear: [u8; 4],
    /// Tín hiệu bóng: lệch lớn nhất giữa các kênh của ảnh có bóng và ảnh không bóng (nền đục).
    signal: u8,
}

fn background() -> [f64; 4] {
    premultiplied_linear(BG).expect("nền")
}

/// Kỳ vọng theo mô hình ở lưới bước `STRIDE` của ô (pha đổi theo ca), và độ phủ lớn nhất của từng bóng (ngoài,
/// trong) của từng hình trên các pixel đó.
fn lattice(layers: &[Layer], index: usize, scale: f32) -> (Vec<Expect>, Vec<[f64; 2]>) {
    let (x0, y0, side) = tile_pixels(index, scale);
    let (px, py) = ((index % STRIDE) as u32, (index / STRIDE % STRIDE) as u32);
    let bg = background();
    let mut out = Vec::new();
    let mut peak = vec![[0.0f64; 2]; layers.len()];
    for y in (y0 + py..y0 + side).step_by(STRIDE) {
        for x in (x0 + px..x0 + side).step_by(STRIDE) {
            let p = [f64::from(x) + 0.5, f64::from(y) + 0.5];
            let with = composite(
                layers,
                p,
                true,
                &|_, _, s| model_mask(s, p),
                &mut |i, inner, cover| {
                    let slot = &mut peak[i][usize::from(inner)];
                    *slot = slot.max(cover);
                },
            );
            let without = composite(layers, p, false, &|_, _, _| 0.0, &mut |_, _, _| {});
            let opaque = encode(with, Some(bg));
            out.push(Expect {
                x,
                y,
                opaque,
                clear: encode(with, None),
                signal: channel_gap(opaque, encode(without, Some(bg))),
            });
        }
    }
    (out, peak)
}

/// Kỳ vọng theo CPU-REF ở mọi pixel của ô: mặt nạ mờ từ phép chập số (`shadow_mask_numeric`), mặt nạ sắc
/// `pixel_mask`, trên hình bóng/lỗ dời về gốc của ô. `Err`: ca không thuộc tập CPU-REF (lý do).
fn cref_expects(layers: &[Layer], index: usize, scale: f32) -> Result<Vec<Expect>, &'static str> {
    let (x0, y0, side) = tile_pixels(index, scale);
    let (ox, oy) = (f64::from(x0), f64::from(y0));
    let mut fields: Vec<[Option<cref::Field>; 2]> = Vec::new();
    for l in layers {
        let mut pair = [None, None];
        for (slot, s) in [l.outer, l.inner].iter().enumerate() {
            let Some(s) = s else { continue };
            if s.sigma != 0.0 && !(CREF_SIGMA_PX.0..=CREF_SIGMA_PX.1).contains(&s.sigma) {
                return Err("σ ngoài khoảng của tập CPU-REF");
            }
            let t = &s.target;
            let local = RRect::new(t.x0 - ox, t.y0 - oy, t.x1 - ox, t.y1 - oy, t.radius);
            let field = if s.sigma == 0.0 {
                cref::pixel_mask(&local, side, side)
            } else {
                cref::shadow_mask_numeric(&local, s.sigma, side, side)
            };
            pair[slot] = Some(field.map_err(|_| "CPU-REF từ chối (ngoài miền hay quá trần)")?);
        }
        fields.push(pair);
    }
    let bg = background();
    let mut out = Vec::new();
    for j in 0..side {
        for i in 0..side {
            let p = [ox + f64::from(i) + 0.5, oy + f64::from(j) + 0.5];
            let with = composite(
                layers,
                p,
                true,
                &|n, inner, _| {
                    fields[n][usize::from(inner)]
                        .as_ref()
                        .map_or(0.0, |f| f.at(i, j))
                },
                &mut |_, _, _| {},
            );
            let without = composite(layers, p, false, &|_, _, _| 0.0, &mut |_, _, _| {});
            let opaque = encode(with, Some(bg));
            out.push(Expect {
                x: x0 + i,
                y: y0 + j,
                opaque,
                clear: encode(with, None),
                signal: channel_gap(opaque, encode(without, Some(bg))),
            });
        }
    }
    Ok(out)
}

/// Một ca đã sinh, kèm tham chiếu.
struct Prepared {
    case: Case,
    layers: Vec<Layer>,
    tolerance: u8,
    /// Kỳ vọng theo mô hình (lưới bước `STRIDE`).
    model: Vec<Expect>,
    /// Kỳ vọng theo CPU-REF (mọi pixel của ô); rỗng nếu ca không thuộc tập CPU-REF.
    cref: Vec<Expect>,
    /// Tín hiệu bóng lớn nhất trên các pixel của `model` (`> SIGNAL_FACTOR · tolerance`).
    signal: u8,
    /// Số bóng chắc chắn có instance: độ phủ `>= CONTRIBUTION_FLOOR` ở một pixel của `model` (`>= 1`).
    required_shadows: u64,
    /// Số bóng không bị bỏ theo ngữ nghĩa công bố (cận trên của `FrameStats::shadows`, trước culling).
    planned_shadows: u64,
}

/// Mọi hình, hình bóng và lỗ của ca đều sắc ⇒ dung sai 3/255; ngược lại 6/255.
fn tolerance(layers: &[Layer]) -> u8 {
    let sharp = layers.iter().all(|l| {
        l.shape.effective_radius() == 0.0
            && [l.outer, l.inner]
                .iter()
                .flatten()
                .all(|s| s.target.effective_radius() == 0.0)
    });
    if sharp {
        SHARP_TOLERANCE
    } else {
        ROUND_TOLERANCE
    }
}

/// Đếm số ca theo từng loại phủ (chỉ ca đã nhận).
#[derive(Debug, Default)]
struct Coverage {
    shapes: usize,
    multi: usize,
    large: usize,
    /// Ca nhóm miền lớn theo dạng: rất lớn, xa kéo về, phủ ô.
    large_kinds: [usize; 3],
    outer: usize,
    inner: usize,
    two_on_one: usize,
    sigma_zero: usize,
    sub_threshold: usize,
    blurred: usize,
    over_48: usize,
    spread_pos: usize,
    spread_neg: usize,
    offset_nonzero: usize,
    alpha_one: usize,
    beyond_clamp: usize,
    empty_hole: usize,
    rounded: usize,
    border: usize,
    fill_clear: usize,
    fill_opaque: usize,
    sharp_cases: usize,
    /// Hình tô gradient: tổng, tuyến tính, xuyên tâm, có bóng ngoài được vẽ, có bóng trong được vẽ, có viền, có
    /// stop alpha `< 1`, và ca có ít nhất một hình gradient.
    gradient: usize,
    linear: usize,
    radial: usize,
    gradient_outer: usize,
    gradient_inner: usize,
    gradient_border: usize,
    gradient_translucent: usize,
    gradient_cases: usize,
}

impl Coverage {
    fn add(&mut self, case: &Case, layers: &[Layer], scale: f32) {
        let k = f64::from(scale);
        self.multi += usize::from(case.shapes.len() > 1);
        self.large += usize::from(case.group != "thường");
        if let Some(kind) = ["rất lớn", "xa kéo về", "phủ ô"]
            .iter()
            .position(|g| *g == case.group)
        {
            self.large_kinds[kind] += 1;
        }
        self.sharp_cases += usize::from(tolerance(layers) == SHARP_TOLERANCE);
        self.gradient_cases += usize::from(layers.iter().any(|l| l.paint.is_some()));
        for (shape, l) in case.shapes.iter().zip(layers) {
            self.shapes += 1;
            if let Some(paint) = &l.paint {
                self.gradient += 1;
                let stops: &[GradientStop] = match &**paint {
                    Paint::Linear(g) => {
                        self.linear += 1;
                        g.stops()
                    }
                    Paint::Radial(g) => {
                        self.radial += 1;
                        g.stops()
                    }
                    _ => &[],
                };
                self.gradient_outer += usize::from(l.outer.is_some());
                self.gradient_inner += usize::from(l.inner.is_some());
                self.gradient_border += usize::from(l.has_border);
                self.gradient_translucent += usize::from(stops.iter().any(|s| s.color.a < 1.0));
            }
            self.rounded += usize::from(l.shape.effective_radius() > 0.0);
            self.border += usize::from(shape.border.is_some());
            self.fill_clear += usize::from(shape.fill.a == 0.0);
            self.fill_opaque += usize::from(shape.fill.a == 1.0);
            self.two_on_one += usize::from(l.outer.is_some() && l.inner.is_some());
            for (declared, drawn, inner) in [
                (shape.shadow.as_deref(), l.outer, false),
                (shape.inner_shadow.as_deref(), l.inner, true),
            ] {
                let (Some(s), Some(d)) = (declared, drawn) else {
                    continue;
                };
                if inner {
                    self.inner += 1;
                    self.empty_hole += usize::from(d.target.is_empty());
                } else {
                    self.outer += 1;
                }
                if s.sigma == 0.0 {
                    self.sigma_zero += 1;
                } else if d.sigma == 0.0 {
                    self.sub_threshold += 1;
                } else {
                    self.blurred += 1;
                }
                self.over_48 += usize::from(s.sigma > 48.0);
                self.spread_pos += usize::from(s.spread > 0.0);
                self.spread_neg += usize::from(s.spread < 0.0);
                self.offset_nonzero += usize::from(s.offset.x != 0.0 || s.offset.y != 0.0);
                self.alpha_one += usize::from(s.color.a == 1.0);
                let beyond = |v: f32| (f64::from(v) * k).abs() > PARAM_CLAMP_PX;
                self.beyond_clamp +=
                    usize::from(beyond(s.offset.x) || beyond(s.offset.y) || beyond(s.spread));
            }
        }
    }

    /// Sàn số lượng của từng loại (bộ sinh hỏng thì đỏ).
    fn assert_floors(&self) {
        let floors = [
            ("nhiều hình", self.multi, 300),
            ("miền lớn", self.large, 250),
            ("miền lớn: rất lớn", self.large_kinds[0], 30),
            ("miền lớn: xa kéo về", self.large_kinds[1], 30),
            ("miền lớn: phủ ô", self.large_kinds[2], 30),
            ("bóng ngoài", self.outer, 1_000),
            ("bóng trong", self.inner, 600),
            ("hai bóng một hình", self.two_on_one, 300),
            ("σ = 0", self.sigma_zero, 100),
            ("σ dưới ngưỡng", self.sub_threshold, 100),
            ("σ mờ", self.blurred, 1_000),
            ("σ gán > 48 dp", self.over_48, 20),
            ("spread dương", self.spread_pos, 300),
            ("spread âm", self.spread_neg, 300),
            ("vượt cận kẹp", self.beyond_clamp, 50),
            ("lỗ rỗng", self.empty_hole, 10),
            ("bo góc", self.rounded, 1_000),
            ("viền", self.border, 300),
            ("nền hình trong suốt", self.fill_clear, 300),
            ("nền hình đục", self.fill_opaque, 300),
            ("ca sắc", self.sharp_cases, 50),
            ("gradient tuyến tính", self.linear, 300),
            ("gradient xuyên tâm", self.radial, 300),
            ("gradient có bóng ngoài", self.gradient_outer, 300),
            ("gradient có bóng trong", self.gradient_inner, 200),
            ("gradient có viền", self.gradient_border, 100),
            ("gradient có stop alpha < 1", self.gradient_translucent, 200),
            ("ca có hình gradient", self.gradient_cases, 500),
        ];
        for (name, count, floor) in floors {
            assert!(
                count >= floor,
                "seed {SEED:#x}: loại phủ `{name}` chỉ có {count} (< {floor}); bộ sinh hỏng? {self:?}"
            );
        }
        // Kế hoạch 4.4: 1/4 số hình là gradient.
        assert!(
            4 * self.gradient >= self.shapes,
            "seed {SEED:#x}: chỉ {} / {} hình gradient (< 1/4); {self:?}",
            self.gradient,
            self.shapes
        );
    }
}

/// Đếm tổng của cả test.
#[derive(Default)]
struct Tally {
    cases: usize,
    regenerated: usize,
    rejected_domain: usize,
    rejected_weak: usize,
    rejected_uninstanced: usize,
    model_pixels: u64,
    /// Pixel được so có tín hiệu bóng `> SIGNAL_FACTOR` × dung sai của ca.
    strong_pixels: u64,
    min_strong: Option<u64>,
    min_signal_margin: Option<u8>,
    required_shadows: u64,
    planned_shadows: u64,
    cref_cases: usize,
    cref_pixels: u64,
    cref_refused: usize,
    cref_sigma: usize,
    /// Tổng `FrameStats::shadows` (cả hai nền).
    shadows_drawn: u64,
    reference_s: f64,
    cref_s: f64,
}

/// Sinh ca cho ô `index`; ca có hình ngoài miền, tín hiệu bóng không vượt `SIGNAL_FACTOR` × dung sai ở pixel
/// được so, hay không bóng nào chắc chắn có instance bị bỏ và SINH LẠI từ chính luồng `rng` (tất định theo
/// seed, có đếm).
fn prepare(rng: &mut Rng, index: usize, scale: f32, tally: &mut Tally) -> Prepared {
    for attempt in 0..MAX_ATTEMPTS {
        let case = random_case(rng, index, scale);
        if !case.shapes.iter().all(|s| in_domain(s, scale)) {
            tally.rejected_domain += 1;
            continue;
        }
        let layers: Vec<Layer> = case.shapes.iter().map(|s| layer(s, scale)).collect();
        let (model, peak) = lattice(&layers, index, scale);
        let tolerance = tolerance(&layers);
        let signal = model.iter().map(|e| e.signal).max().unwrap_or(0);
        if signal <= SIGNAL_FACTOR * tolerance {
            tally.rejected_weak += 1;
            continue;
        }
        let required = layers
            .iter()
            .zip(&peak)
            .map(|(l, peak)| {
                u64::from(l.outer.is_some() && peak[0] >= CONTRIBUTION_FLOOR)
                    + u64::from(l.inner.is_some() && peak[1] >= CONTRIBUTION_FLOOR)
            })
            .sum::<u64>();
        if required == 0 {
            tally.rejected_uninstanced += 1;
            continue;
        }
        tally.regenerated += attempt;
        let planned = layers
            .iter()
            .map(|l| u64::from(l.outer.is_some()) + u64::from(l.inner.is_some()))
            .sum();
        return Prepared {
            case,
            layers,
            tolerance,
            model,
            cref: Vec::new(),
            signal,
            required_shadows: required,
            planned_shadows: planned,
        };
    }
    panic!(
        "seed {SEED:#x} scale {scale} ca {index}: {MAX_ATTEMPTS} lần sinh liền không có ca hợp lệ (hình trong \
         miền, tín hiệu bóng > {SIGNAL_FACTOR} × dung sai ở pixel được so, một bóng chắc chắn có instance)"
    );
}

// ------------------------------------------------------------------------------------------ so ảnh

/// Phân bố độ lệch (max các kênh được so) của một loại tham chiếu.
#[derive(Default)]
struct DiffStats {
    hist: [u64; HIST],
    max: u8,
    max_sharp: u8,
    max_round: u8,
}

impl DiffStats {
    fn add(&mut self, diff: u8, tolerance: u8) {
        self.hist[usize::from(diff).min(HIST - 1)] += 1;
        self.max = self.max.max(diff);
        if tolerance == SHARP_TOLERANCE {
            self.max_sharp = self.max_sharp.max(diff);
        } else {
            self.max_round = self.max_round.max(diff);
        }
    }

    fn summary(&self) -> String {
        let count: u64 = self.hist.iter().sum();
        let hist: Vec<String> = self
            .hist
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
        format!(
            "{count} px, lệch tối đa {}/255 (ca sắc {}/255, ca bo góc {}/255), phân bố {{{}}}",
            self.max,
            self.max_sharp,
            self.max_round,
            hist.join(" ")
        )
    }
}

/// Giá trị mặt nạ của từng bóng (mô hình) và khoảng cách tới mép hình tại pixel `(x, y)`, cho thông báo lỗi.
fn pixel_detail(p: &Prepared, x: u32, y: u32) -> String {
    let pt = [f64::from(x) + 0.5, f64::from(y) + 0.5];
    p.layers
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let d = l.shape.inside_distance(pt[0], pt[1]);
            let describe = |s: &Shade| format!("B {:.5} σ {:.3} px", model_mask(s, pt), s.sigma);
            format!(
                "hình {i}: d {d:.4} px, ngoài {:?}, trong {:?}",
                l.outer.as_ref().map(describe),
                l.inner.as_ref().map(describe)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Pixel lệch quá dung sai của một ca: đếm đủ, mô tả tối đa `keep` pixel đầu.
#[derive(Default)]
struct CaseMisses {
    count: usize,
    lines: Vec<String>,
}

/// So các pixel kỳ vọng `expects` (loại `kind`) của ca `p` với ảnh. Nền đục: 4 kênh; nền trong suốt: alpha, và
/// RGB khi alpha kỳ vọng `>= MIN_RGB_ALPHA`.
fn check(
    image: &Image,
    p: &Prepared,
    (expects, kind): (&[Expect], &str),
    (opaque, keep): (bool, usize),
    stats: &mut DiffStats,
    misses: &mut CaseMisses,
) {
    for e in expects {
        let want = if opaque { e.opaque } else { e.clear };
        let got = image.pixel(e.x, e.y);
        let rgb = opaque || want[3] >= MIN_RGB_ALPHA;
        let diffs: [u8; 4] = std::array::from_fn(|c| {
            if c == 3 || rgb {
                got[c].abs_diff(want[c])
            } else {
                0
            }
        });
        let diff = diffs.into_iter().max().unwrap_or(0);
        stats.add(diff, p.tolerance);
        if diff > p.tolerance {
            misses.count += 1;
            if misses.lines.len() < keep {
                misses.lines.push(format!(
                    "ca {} [{}] ({}, {}) theo {kind}: gpu {got:?} ref {want:?} lệch {diffs:?} (dung sai {}/255); {}",
                    p.case.index,
                    p.case.group,
                    e.x,
                    e.y,
                    p.tolerance,
                    pixel_detail(p, e.x, e.y)
                ));
            }
        }
    }
}

/// 4.4: 2.000 ca ngẫu nhiên (seed cố định) trong miền đã chốt, hai nền, `>= 1/4` số hình là gradient; ảnh GPU
/// khớp tham chiếu (mô hình 16 đoạn ở lưới bước 2 của mọi ca; CPU-REF ở mọi pixel của mọi ca đủ điều kiện,
/// `>= 500`) trong 3/255 (ca sắc) / 6/255 (ca bo góc); mỗi ca có tín hiệu bóng `> 2 ×` dung sai ở một pixel được
/// so (mất bóng thì đỏ); `FrameStats::shadows` trong cận của các ca; không bóng hay gradient nào lùi.
#[test]
fn random_shadows_match_the_reference() {
    let _watchdog = crate::gpu::test_watchdog();
    let Some(mut r) = renderer() else {
        return;
    };
    let started = Instant::now();
    let full_diag = std::env::var_os(FULL_DIAG_ENV).is_some();
    let keep = if full_diag {
        usize::MAX
    } else {
        DETAIL_PER_CASE
    };
    let mut detail_left = if full_diag { usize::MAX } else { DETAIL_TOTAL };
    let mut detail_printed = 0usize;
    let mut rng = Rng(SEED);
    let mut tally = Tally::default();
    let mut coverage = Coverage::default();
    let mut failed = Vec::new();
    for scale in SCALES {
        let name = format!("{scale}x");
        let begin = Instant::now();
        let mut cases: Vec<Prepared> = (0..CASES_PER_SCALE)
            .map(|i| prepare(&mut rng, i, scale, &mut tally))
            .collect();
        tally.reference_s += begin.elapsed().as_secs_f64();
        let begin = Instant::now();
        let mut cref_cases = 0;
        for p in &mut cases {
            coverage.add(&p.case, &p.layers, scale);
            match cref_expects(&p.layers, p.case.index, scale) {
                Ok(expects) => {
                    p.cref = expects;
                    cref_cases += 1;
                }
                Err(reason) if reason.starts_with('σ') => tally.cref_sigma += 1,
                Err(_) => tally.cref_refused += 1,
            }
        }
        tally.cref_s += begin.elapsed().as_secs_f64();
        assert!(
            cref_cases >= CREF_PER_SCALE,
            "seed {SEED:#x} scale {name}: chỉ {cref_cases} ca thuộc tập CPU-REF (< {CREF_PER_SCALE})"
        );
        tally.cref_cases += cref_cases;
        let mut list = DisplayList::new();
        for p in &cases {
            let mut content = DisplayList::new();
            for shape in &p.case.shapes {
                content.push_rect(shape.clone());
            }
            list.push_clip(
                ClipGroup::new(ClipShape::Rect(tile_rect(p.case.index)), content).expect("clip"),
            );
        }
        for (opaque, clear, bg_name) in [(true, BG, "đục"), (false, CLEAR, "trong suốt")] {
            let image = r.render(&list, CANVAS, scale, clear, None).expect("render");
            let stats = r.last_frame_stats();
            assert_eq!(
                stats.effects_skipped, 0,
                "scale {name} nền {bg_name}: không bóng nào lùi hay ngoài miền"
            );
            tally.shadows_drawn += u64::from(stats.shadows);
            // Bóng chắc chắn có instance <= `shadows` <= bóng không bị bỏ theo ADR (culling có thể bỏ thêm).
            let required: u64 = cases.iter().map(|p| p.required_shadows).sum();
            let planned: u64 = cases.iter().map(|p| p.planned_shadows).sum();
            if !(required..=planned).contains(&u64::from(stats.shadows)) {
                eprintln!(
                    "LỆCH seed {SEED:#x} scale {name} nền {bg_name}: FrameStats::shadows {} ngoài [{required}, \
                     {planned}] (bóng chắc chắn có instance, bóng không bị bỏ)",
                    stats.shadows
                );
                failed.push(format!(
                    "scale {name} nền {bg_name}: shadows {} ngoài [{required}, {planned}]",
                    stats.shadows
                ));
            }
            let (mut model_stats, mut cref_stats) = (DiffStats::default(), DiffStats::default());
            let mut bad_pixels = 0;
            let mut bad_cases = Vec::new();
            for p in &cases {
                let mut misses = CaseMisses::default();
                check(
                    &image,
                    p,
                    (&p.model, "mô hình 16 đoạn"),
                    (opaque, keep),
                    &mut model_stats,
                    &mut misses,
                );
                check(
                    &image,
                    p,
                    (&p.cref, "CPU-REF"),
                    (opaque, keep),
                    &mut cref_stats,
                    &mut misses,
                );
                if opaque {
                    let floor = SIGNAL_FACTOR * p.tolerance;
                    let strong = p.model.iter().filter(|e| e.signal > floor).count() as u64;
                    assert!(
                        strong > 0 && p.signal > floor && p.required_shadows > 0,
                        "seed {SEED:#x} scale {name} ca {}: không phát hiện được mất bóng (tín hiệu {} <= {floor}, \
                         {} bóng chắc chắn có instance)",
                        p.case.index,
                        p.signal,
                        p.required_shadows
                    );
                    tally.cases += 1;
                    tally.model_pixels += p.model.len() as u64;
                    tally.cref_pixels += p.cref.len() as u64;
                    tally.strong_pixels += strong;
                    tally.min_strong = Some(tally.min_strong.map_or(strong, |m| m.min(strong)));
                    let margin = p.signal - floor;
                    tally.min_signal_margin =
                        Some(tally.min_signal_margin.map_or(margin, |m| m.min(margin)));
                    tally.required_shadows += p.required_shadows;
                    tally.planned_shadows += p.planned_shadows;
                }
                if misses.count > 0 {
                    bad_pixels += misses.count;
                    bad_cases.push((p, misses.lines));
                }
            }
            eprintln!(
                "MEASURED random shadows scale {name} nền {bg_name}: mô hình {}; CPU-REF {}",
                model_stats.summary(),
                cref_stats.summary()
            );
            if bad_pixels > 0 {
                eprintln!(
                    "LỆCH seed {SEED:#x} scale {name} nền {bg_name}: {bad_pixels} pixel lệch quá dung sai trong {} ca",
                    bad_cases.len()
                );
                for (p, lines) in &bad_cases {
                    let budget = detail_left.min(lines.len() + 1);
                    if budget == 0 {
                        break;
                    }
                    detail_left -= budget;
                    for line in lines.iter().take(budget - 1) {
                        eprintln!("LỆCH scale {name} nền {bg_name}: {line}");
                    }
                    eprintln!("LỆCH scale {name} ca {}: {:?}", p.case.index, p.case);
                    detail_printed += budget;
                }
                failed.push(format!(
                    "scale {name} nền {bg_name}: {bad_pixels} pixel trong {} ca",
                    bad_cases.len()
                ));
            }
        }
    }
    if !failed.is_empty() && !full_diag {
        eprintln!(
            "LỆCH: in {detail_printed} dòng chi tiết (tối đa {DETAIL_PER_CASE} pixel mỗi ca, {DETAIL_TOTAL} dòng \
             cả test); đặt {FULL_DIAG_ENV}=1 để in mọi pixel và mọi ca lệch"
        );
    }
    // So hết 4 scale và 2 nền rồi mới đỏ.
    assert!(
        failed.is_empty(),
        "seed {SEED:#x}: pixel lệch quá dung sai: {}; xem các dòng LỆCH và MEASURED ở trên",
        failed.join(", ")
    );
    eprintln!(
        "MEASURED random shadows: seed {SEED:#x}, {} ca (mỗi ca có pixel được so với tín hiệu bóng > \
         {SIGNAL_FACTOR} × dung sai: ít nhất {} pixel mỗi ca, dư tối thiểu {}/255; {} ca sinh lại: {} vì ngoài \
         miền, {} vì tín hiệu yếu, {} vì không bóng nào chắc chắn có instance), {} pixel so với mô hình ({} có \
         tín hiệu mạnh), {} ca / {} pixel so với CPU-REF ({} ca ngoài khoảng σ, {} ca CPU-REF từ chối), \
         FrameStats::shadows {} (cả hai nền; mỗi nền trong [{}, {}]), tham chiếu mô hình {:.1} s, CPU-REF \
         {:.1} s, cả test {:.1} s; phủ {coverage:?}",
        tally.cases,
        tally.min_strong.unwrap_or(0),
        tally.min_signal_margin.unwrap_or(0),
        tally.regenerated,
        tally.rejected_domain,
        tally.rejected_weak,
        tally.rejected_uninstanced,
        tally.model_pixels,
        tally.strong_pixels,
        tally.cref_cases,
        tally.cref_pixels,
        tally.cref_sigma,
        tally.cref_refused,
        tally.shadows_drawn,
        tally.required_shadows,
        tally.planned_shadows,
        tally.reference_s,
        tally.cref_s,
        started.elapsed().as_secs_f64()
    );
    assert!(
        tally.cases >= 2_000,
        "chỉ {} ca hợp lệ, phải >= 2.000",
        tally.cases
    );
    assert!(
        tally.cref_cases >= 500,
        "chỉ {} ca so với CPU-REF, phải >= 500",
        tally.cref_cases
    );
    coverage.assert_floors();
}
