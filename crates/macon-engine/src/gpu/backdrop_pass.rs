//! Lệnh ghép của lớp có `Backdrop` (WP-BACKDROP 3.6): dữ liệu uniform ([`BackdropParams`]) và pipeline của
//! `compose.wgsl` ([`BackdropPipelines`]). Chưa có bộ vẽ gọi (bk5, bk6); test chạy shader với texture dựng sẵn và so với
//! `graphics/backdrop_ref.rs`.

#![cfg_attr(not(test), allow(dead_code))]

use crate::graphics::effect::{BackdropFilter, LUMA};

use super::compose::{FilterTail, Fullscreen, WGSL, images_layout, pack, params_layout};
use super::instance::linear_rgba;
use super::pipeline::BLEND;

#[cfg(test)]
mod tests;

/// Cỡ `BackdropParams` (byte) theo luật bố trí uniform của WGSL (WP-GLASS C.1, `BackdropParamsGlass`).
pub(super) const BACKDROP_PARAMS_SIZE: u64 = 544;

/// Bề rộng viền sáng, dp (WP-GLASS Q-G1; tạm, chốt ở M-V3).
const RIM_WIDTH_DP: f32 = 1.0;

/// Ảnh nội dung của lớp trong lệnh ghép.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ContentImage {
    /// Gốc của ảnh.
    pub(super) origin: [i32; 2],
    /// Lệnh ghép nhân mặt nạ: không bộ lọc nào đã nhân (`E* = ∅`).
    pub(super) masked_here: bool,
}

/// Đầu vào của một lệnh ghép; mọi toạ độ là pixel trong target của gốc backdrop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BackdropParams {
    /// Bộ lọc nền đã kẹp.
    pub(super) filter: BackdropFilter,
    /// Hình của lớp: x, y, rộng, cao (chưa cắt theo clip).
    pub(super) shape: [f32; 4],
    /// Bán kính góc.
    pub(super) radius: f32,
    /// Gốc bản chép nền `B̂`.
    pub(super) copy_origin: [i32; 2],
    /// Bậc và gốc vùng thu của ảnh mờ; `None`: σ đồng nhất, đọc thẳng `B̂`.
    pub(super) blurred: Option<(u32, [i32; 2])>,
    /// Nội dung; `None`: tấm trơn.
    pub(super) content: Option<ContentImage>,
    /// Opacity của lớp.
    pub(super) opacity: f32,
    /// Đuôi bộ lọc của nội dung.
    pub(super) tail: FilterTail,
    /// Gốc neo hạt: góc trên-trái của hình chưa cắt, làm tròn xuống.
    pub(super) anchor: [i32; 2],
    /// Pixel vật lý mỗi dp, dương: bề rộng viền sáng theo dp.
    pub(super) scale: f32,
}

impl BackdropParams {
    /// Byte của uniform, đúng bố trí `BackdropParams` trong WGSL.
    pub(super) fn encode(&self) -> [u8; BACKDROP_PARAMS_SIZE as usize] {
        let f = &self.filter;
        let row = |i: usize| {
            let [r, g, b] = [0, 1, 2].map(|j| {
                let own = if i == j { f.saturation } else { 0.0 };
                f.brightness * ((1.0 - f.saturation) * LUMA[j] + own)
            });
            [r, g, b, 0.0]
        };
        let premultiplied = |color| {
            let [r, g, b, a] = linear_rgba(color).map(|v| v.clamp(0.0, 1.0));
            [r * a, g * a, b * a, a]
        };
        let (d, n_origin) = self.blurred.unwrap_or((0, [0; 2]));
        let c_origin = self.content.map_or([0; 2], |c| c.origin);
        let flags = self
            .content
            .map_or(0, |c| 1 | (u32::from(c.masked_here) << 1));
        let words = [
            row(0),
            row(1),
            row(2),
            premultiplied(f.tint),
            premultiplied(f.effective_fallback()),
            self.shape,
            [self.radius, 0.0, 0.0, 0.0],
        ]
        .into_iter()
        .flatten()
        .map(f32::to_le_bytes)
        .chain(
            [self.copy_origin, n_origin, c_origin]
                .into_iter()
                .flatten()
                .map(i32::to_le_bytes),
        )
        .chain([
            self.opacity.to_le_bytes(),
            d.to_le_bytes(),
            flags.to_le_bytes(),
        ])
        // Đệm tới 160.
        .chain([[0; 4]; 3])
        .chain([f.noise, f.highlight, RIM_WIDTH_DP * self.scale, 0.0].map(f32::to_le_bytes))
        .chain(self.tail.words())
        .chain(self.anchor.map(i32::to_le_bytes))
        .chain([self.tail.count().to_le_bytes()]);
        pack(words)
    }
}

/// Hai pipeline của lệnh ghép, cùng bố trí bind group.
pub(super) struct BackdropPipelines {
    /// Nhóm 0: uniform với offset động. Nhóm 1: `B̂`, ảnh mờ, nội dung.
    pub(super) layouts: [wgpu::BindGroupLayout; 2],
    /// `fs_backdrop`: ghi thay (không blend).
    pub(super) run: wgpu::RenderPipeline,
    /// `fs_backdrop_solid`: src-over.
    pub(super) solid: wgpu::RenderPipeline,
}

impl BackdropPipelines {
    /// Pipeline cho đích `format`, `samples` mẫu.
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Self {
        Self::with_binding_size(device, format, samples, BACKDROP_PARAMS_SIZE)
    }

    fn with_binding_size(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        samples: u32,
        binding_size: u64,
    ) -> Self {
        Self::from_source(device, WGSL, format, samples, binding_size)
    }

    /// [`Self::with_binding_size`] với nguồn WGSL cho trước (test thay một dòng của [`WGSL`]).
    fn from_source(
        device: &wgpu::Device,
        source: &str,
        format: wgpu::TextureFormat,
        samples: u32,
        binding_size: u64,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("backdrop"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let layouts = [
            params_layout(device, "backdrop params", binding_size),
            images_layout(device, "backdrop images", &[0, 1, 2]),
        ];
        let kind = Fullscreen {
            shader: &shader,
            vertex: "vs_backdrop",
            layouts: &layouts,
            format,
            samples,
        };
        let (run, solid) = (
            kind.pipeline(device, "fs_backdrop", None),
            kind.pipeline(device, "fs_backdrop_solid", Some(BLEND)),
        );
        Self {
            layouts,
            run,
            solid,
        }
    }
}
