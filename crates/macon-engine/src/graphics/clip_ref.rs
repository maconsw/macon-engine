//! Tham chiếu CPU của clip bo góc (WP-CLIP c0, `changes/WP-CLIP.md` 3.2, 3.3; chỉ test, không thuộc API, không gọi mã
//! vẽ của engine).
//!
//! - **V1** [`ShapePx::mask`]: `M = clamp(0,5 − d, 0, 1)`, `d` là khoảng cách có dấu tại tâm pixel, cùng thứ tự phép
//!   tính với `rounded_box_distance` của `gpu/rect.wgsl`, nhưng bằng `f64`.
//! - **V4** [`cover`]: clip bo góc lồng nhau lấy `M` nhỏ nhất.
//! - **V5** [`ShapePx::outer_box`]: scissor của clip bo góc; ngoài hộp độ phủ là 0. Clip chữ nhật là scissor cứng.
//! - Ghép **từng lệnh** ([`pixel`]): độ phủ của clip nhân vào mọi kênh premultiplied của mỗi lệnh rồi mới src-over (V3),
//!   nên mép lộ màu bên dưới đúng như mục 2.2 của kế hoạch. Tính bằng `f64`, làm tròn về 8 bit một lần ở cuối.
//!
//! Năm số `x, y, w, h, r` của một hình là tích `dp · scale` làm tròn về `f32` một lần (bảng "Số học", 3.3). Không có luật
//! bỏ hình thừa hay miền V8: đó là tối ưu và giới hạn của bộ vẽ, kiểm ở c1.
//!
//! [`golden_scene`] là cảnh của golden `clip_*.png`; test GPU T09 (c2) dựng lại đúng cảnh này bằng `ClipGroup`.

#[cfg(test)]
mod tests;

use super::layer_ref::{Lin, opaque, over, scale as scaled, store_exact};

/// Hình ở pixel vật lý: năm số `f32` của kế hoạch, giữ trong `f64`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShapePx {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) w: f64,
    pub(crate) h: f64,
    pub(crate) r: f64,
}

impl ShapePx {
    /// Hình `[x, y, w, h]` (dp) ở `scale`; bán kính kẹp như `ClipShape::rounded_rect` (3.1), tích tràn thì kẹp về số
    /// hữu hạn lớn nhất.
    pub(crate) fn from_dp(rect: [f32; 4], radius: f32, scale: f32) -> Self {
        let px = |v: f32| f64::from((v * scale).clamp(-f32::MAX, f32::MAX));
        let half_short = (rect[2].min(rect[3]) / 2.0).max(0.0);
        Self {
            x: px(rect[0]),
            y: px(rect[1]),
            w: px(rect[2]),
            h: px(rect[3]),
            r: px(radius.max(0.0).min(half_short)),
        }
    }

    /// Khoảng cách có dấu từ `p` tới mép, dương bên ngoài.
    pub(crate) fn distance(&self, p: [f64; 2]) -> f64 {
        let (hx, hy) = (self.w * 0.5, self.h * 0.5);
        let qx = (p[0] - (self.x + hx)).abs() - hx + self.r;
        let qy = (p[1] - (self.y + hy)).abs() - hy + self.r;
        qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - self.r
    }

    /// Mặt nạ `M` (V1) tại `p`.
    pub(crate) fn mask(&self, p: [f64; 2]) -> f64 {
        (0.5 - self.distance(p)).clamp(0.0, 1.0)
    }

    /// Hộp ngoài `[x0, y0, x1, y1)` (V5): `floor` gốc, `ceil` cạnh phải/dưới cộng bằng `f64`.
    pub(crate) fn outer_box(&self) -> [i64; 4] {
        [
            self.x.floor() as i64,
            self.y.floor() as i64,
            (self.x + self.w).ceil() as i64,
            (self.y + self.h).ceil() as i64,
        ]
    }
}

/// Cỡ `px` pixel làm tròn lên, phần dư tới 1/256 px trên một số nguyên bị bỏ; cỡ dương ít nhất 1 (như
/// `gpu/target.rs` `ceil_size`, viết lại ở đây để tham chiếu độc lập với engine).
fn length_px(px: f32) -> i64 {
    let px = px.max(0.0);
    let whole = px.floor();
    whole as i64 + i64::from(px - whole > if whole > 0.0 { 1.0 / 256.0 } else { 0.0 })
}

/// Một nhóm clip, toạ độ dp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Clip {
    /// `ClipShape::Rect`: scissor cứng.
    Rect([f32; 4]),
    /// Clip bo góc: hình và bán kính.
    Rounded([f32; 4], f32),
}

impl Clip {
    /// Scissor của nhóm (`[x0, y0, x1, y1)`) và hình cho mặt nạ, nếu có.
    fn at_scale(self, scale: f32) -> ([i64; 4], Option<ShapePx>) {
        match self {
            // Quy tắc của clip chữ nhật hôm nay: gốc làm tròn, cỡ [`length_px`].
            Self::Rect([x, y, w, h]) => {
                let (x0, y0) = ((x * scale).round() as i64, (y * scale).round() as i64);
                let (w, h) = (length_px(w * scale), length_px(h * scale));
                ([x0, y0, x0 + w, y0 + h], None)
            }
            Self::Rounded(rect, radius) => {
                let shape = ShapePx::from_dp(rect, radius, scale);
                (shape.outer_box(), Some(shape))
            }
        }
    }
}

/// Tâm của pixel `(x, y)`.
pub(crate) fn center(x: i64, y: i64) -> [f64; 2] {
    [x as f64 + 0.5, y as f64 + 0.5]
}

/// Độ phủ của dãy clip lồng nhau ở pixel `(x, y)`: 0 ngoài bất kỳ scissor nào, còn lại là `M` nhỏ nhất (V4).
pub(crate) fn cover(clips: &[Clip], scale: f32, x: i64, y: i64) -> f64 {
    let mut least = 1.0_f64;
    for clip in clips {
        let ([x0, y0, x1, y1], shape) = clip.at_scale(scale);
        if !((x0..x1).contains(&x) && (y0..y1).contains(&y)) {
            return 0.0;
        }
        if let Some(shape) = shape {
            least = least.min(shape.mask(center(x, y)));
        }
    }
    least
}

/// Một lệnh vẽ: hình chữ nhật bo góc màu đục (`RectPrimitive`, toạ độ dp) dưới dãy clip từ ngoài vào trong.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Draw {
    pub(crate) rect: [f32; 4],
    pub(crate) radius: f32,
    pub(crate) color: [u8; 3],
    pub(crate) clips: Vec<Clip>,
}

/// Ghép từng lệnh theo thứ tự lên nền đục `background` ở pixel `(x, y)`.
pub(crate) fn pixel(background: [u8; 3], draws: &[Draw], scale: f32, x: i64, y: i64) -> Lin {
    draws.iter().fold(opaque(background), |below, draw| {
        let own = ShapePx::from_dp(draw.rect, draw.radius, scale).mask(center(x, y));
        let covered = own * cover(&draw.clips, scale, x, y);
        over(scaled(opaque(draw.color), covered), below)
    })
}

/// Cỡ cảnh golden (dp): 3 × 2 ô, mỗi ô 72 × 56.
pub(crate) const GOLDEN_SIZE: (f32, f32) = (216.0, 112.0);
/// Nền trang của cảnh golden.
pub(crate) const PAGE: [u8; 3] = [235, 236, 240];
/// Trắng của hàng nội dung.
pub(crate) const WHITE: [u8; 3] = [255, 255, 255];
/// Đỏ của thẻ ở hai ô xấu nhất.
pub(crate) const RED: [u8; 3] = [214, 40, 40];
/// Nền tối của ô 5.
pub(crate) const DARK: [u8; 3] = [24, 26, 32];

/// Cảnh golden, theo thứ tự vẽ. Ô đánh số trái sang phải, trên xuống dưới:
/// 0 thẻ; 1 danh sách cuộn, có một hàng mang clip chữ nhật; 2 hai clip lồng chung ba cạnh; 3 góc nửa cạnh (tròn, viên
/// thuốc); 4 hàng trắng trên thẻ đỏ, nền sáng (ca xấu của 2.2); 5 như ô 4 trên nền tối, clip bán kính 0 lệch lưới.
pub(crate) fn golden_scene() -> Vec<Draw> {
    let mut draws = Vec::new();
    let mut add = |clips: &[Clip], rect: [f32; 4], radius: f32, color: [u8; 3]| {
        draws.push(Draw {
            rect,
            radius,
            color,
            clips: clips.to_vec(),
        });
    };

    let card = [Clip::Rounded([8.0, 8.0, 56.0, 40.0], 10.0)];
    add(&card, [8.0, 8.0, 56.0, 40.0], 0.0, WHITE);
    add(&card, [8.0, 8.0, 56.0, 14.0], 0.0, [37, 99, 235]);
    add(&card, [38.0, 32.0, 20.0, 10.0], 5.0, [22, 163, 74]);

    let list = Clip::Rounded([80.0, 8.0, 56.0, 40.0], 8.0);
    for (y, color) in [
        (3.0, [191, 219, 254]),
        (15.0, WHITE),
        (27.0, [191, 219, 254]),
        (39.0, WHITE),
    ] {
        add(&[list], [76.0, y, 64.0, 12.0], 0.0, color);
    }
    let cell = Clip::Rect([86.0, 17.0, 30.0, 8.0]);
    add(&[list, cell], [76.0, 15.0, 64.0, 12.0], 0.0, [234, 88, 12]);

    let outer = Clip::Rounded([152.0, 8.0, 56.0, 40.0], 12.0);
    let inner = Clip::Rounded([152.0, 8.0, 56.0, 26.0], 12.0);
    add(&[outer], [152.0, 8.0, 56.0, 40.0], 0.0, [91, 33, 182]);
    add(
        &[outer, inner],
        [152.0, 8.0, 56.0, 26.0],
        0.0,
        [250, 204, 21],
    );

    let circle = [Clip::Rounded([8.0, 64.0, 24.0, 24.0], 12.0)];
    add(&circle, [8.0, 64.0, 12.0, 24.0], 0.0, [13, 148, 136]);
    add(&circle, [20.0, 64.0, 12.0, 24.0], 0.0, [219, 39, 119]);
    let pill = [Clip::Rounded([52.0, 64.0, 12.0, 24.0], 6.0)];
    add(&pill, [52.0, 64.0, 12.0, 12.0], 0.0, [51, 65, 85]);
    add(&pill, [52.0, 76.0, 12.0, 12.0], 0.0, [234, 88, 12]);

    let worst = [Clip::Rounded([80.0, 64.0, 56.0, 40.0], 12.0)];
    add(&worst, [80.0, 64.0, 56.0, 40.0], 0.0, RED);
    add(&worst, [80.0, 64.0, 56.0, 14.0], 0.0, WHITE);
    add(&worst, [80.0, 90.0, 56.0, 14.0], 0.0, WHITE);

    add(&[], [144.0, 56.0, 72.0, 56.0], 0.0, DARK);
    let sharp = [Clip::Rounded([152.3, 64.4, 55.3, 39.2], 0.0)];
    add(&sharp, [150.0, 62.0, 60.0, 44.0], 0.0, RED);
    add(&sharp, [150.0, 62.0, 60.0, 16.0], 0.0, WHITE);
    draws
}

/// Vẽ cảnh golden ở `scale`: `(rộng, cao, RGBA8)`, mọi pixel đục.
pub(crate) fn render_golden(scale: f32) -> (u32, u32, Vec<u8>) {
    let width = (GOLDEN_SIZE.0 * scale).ceil() as u32;
    let height = (GOLDEN_SIZE.1 * scale).ceil() as u32;
    let draws = golden_scene();
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..i64::from(height) {
        for x in 0..i64::from(width) {
            rgba.extend_from_slice(&store_exact(pixel(PAGE, &draws, scale, x, y)));
        }
    }
    (width, height, rgba)
}
