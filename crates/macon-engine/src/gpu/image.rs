//! Quad ảnh, thuần CPU (WP-IMG i1, `changes/WP-IMG.md` 4.1): đặt đích trên lưới pixel, cắt theo clip, kẹp vùng
//! nguồn và dựng instance cho shader.
//!
//! Đích trùng đích của viewport cùng `rect`, cùng scale (G1). Quad được cắt ở đây chứ không nhờ scissor, nên góc
//! của nó luôn nằm trên lưới pixel, trong đích.
//!
//! Instance là bốn `vec4<f32>`:
//!
//! | | x | y | z | w |
//! |---|---|---|---|---|
//! | 0 | x0 của quad đã cắt (px) | y0 | x1 | y1 |
//! | 1 | texel ở góc quad, trục x | trục y | bước mỗi pixel, trục x | trục y |
//! | 2 | mép kẹp dưới, trục x | trục y | mép kẹp trên, trục x | trục y |
//! | 3 | opacity | rộng của đích vẽ (px) | cao | 1 nếu `Nearest`, 0 nếu `Linear` |
//!
//! Shader (i2) tính `t = góc + (position.xy - quad.xy) * bước`; `Linear` kẹp `t` vào khoảng kẹp, `Nearest` kẹp
//! `floor(t + 1/256) + 0,5` vào cùng khoảng đó. Góc và bước tính bằng `f64` rồi mới làm tròn về `f32`.
#![cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "WP-IMG i1: bộ vẽ dùng mô-đun này từ i2, bước gỡ dòng này"
    )
)]

use crate::damage::PixelBox;
use crate::geometry::Rect;
use crate::graphics::texture::{ImageSampling, PixelRegion};

use super::clip::PixelRect;

/// Số `f32` của một instance ảnh.
pub(super) const FLOATS_PER_IMAGE: usize = 16;

/// Quad của một ảnh nhìn thấy được, theo pixel vật lý.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ImageQuad {
    /// Toàn bộ đích của ảnh; có thể ra ngoài đích vẽ.
    dest: PixelBox,
    /// Phần của `dest` nằm trong clip.
    cut: PixelBox,
}

impl ImageQuad {
    /// Đặt ảnh `rect` (dp) ở `scale` trong `clip` (đã giao với đích vẽ). `None` khi không nhìn thấy: đích rỗng, toạ
    /// độ không hữu hạn, hoặc nằm ngoài `clip`. Không áp trần cạnh texture cho đích.
    pub(super) fn place(rect: &Rect, scale: f32, clip: PixelRect) -> Option<Self> {
        let (origin, size) = (rect.origin, rect.size);
        let edges = [origin.x, origin.y, size.width, size.height];
        if edges.iter().any(|edge| !(edge * scale).is_finite()) {
            return None;
        }
        let dest = PixelRect::from_clip(rect, scale);
        Some(Self {
            dest: dest.pixel_box(),
            cut: dest.intersect(clip)?.pixel_box(),
        })
    }

    /// Instance của quad khi vẽ vùng `source` (đã qua [`clamp_source`]) lên đích vẽ cỡ `target`. `opacity` ghi
    /// nguyên: người gọi kẹp nó (S5, i2).
    pub(super) fn instance(
        &self,
        source: PixelRegion,
        sampling: ImageSampling,
        opacity: f32,
        target: (u32, u32),
    ) -> [f32; FLOATS_PER_IMAGE] {
        let Self { dest, cut } = self;
        // (texel ở góc quad, bước mỗi pixel, mép kẹp dưới, mép kẹp trên) của một trục.
        let axis = |start: u32, len: u32, dest: (i64, i64), cut: i64| {
            let (first, texels) = (f64::from(start), f64::from(len));
            let pixels = (dest.1 - dest.0) as f64;
            let corner = first + (cut - dest.0) as f64 * texels / pixels;
            [corner, texels / pixels, first + 0.5, first + texels - 0.5].map(|value| value as f32)
        };
        let x = axis(source.x, source.width, (dest.x0, dest.x1), cut.x0);
        let y = axis(source.y, source.height, (dest.y0, dest.y1), cut.y0);
        let nearest = match sampling {
            ImageSampling::Linear => 0.0,
            ImageSampling::Nearest => 1.0,
        };
        [
            cut.x0 as f32,
            cut.y0 as f32,
            cut.x1 as f32,
            cut.y1 as f32,
            x[0],
            y[0],
            x[1],
            y[1],
            x[2],
            y[2],
            x[3],
            y[3],
            opacity,
            target.0 as f32,
            target.1 as f32,
            nearest,
        ]
    }
}

/// Vùng nguồn `source` (`None`: cả texture) giao với texture cỡ `texture`; `None` nếu không còn texel nào.
pub(super) fn clamp_source(
    source: Option<PixelRegion>,
    texture: (u32, u32),
) -> Option<PixelRegion> {
    let region = source.unwrap_or(PixelRegion {
        x: 0,
        y: 0,
        width: texture.0,
        height: texture.1,
    });
    let right = region.x.saturating_add(region.width).min(texture.0);
    let bottom = region.y.saturating_add(region.height).min(texture.1);
    let clamped = PixelRegion {
        width: right.saturating_sub(region.x),
        height: bottom.saturating_sub(region.y),
        ..region
    };
    (clamped.width > 0 && clamped.height > 0).then_some(clamped)
}

#[cfg(test)]
mod tests;
