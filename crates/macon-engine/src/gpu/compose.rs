//! Bộ lọc nội dung `ColorMatrix`, `Noise` của lớp (WP-GLASS A.3.3, `gl3`) và lệnh ghép lớp không `Backdrop`.
//!
//! - Đuôi danh sách gộp vào pass ghép: [`trailing_filters`], [`encode_tail`]; shader `fs_compose` ([`ComposePipeline`]) và
//!   lệnh ghép của `backdrop_pass` áp cùng một `apply_tail` (`filter.wgsl`).
//! - Phần tử đứng trước `Blur`/`DropShadow`: pass riêng ([`FilterPipelines`], `effect.wgsl`).
//! - Phần dùng chung với `backdrop_pass`: nguồn `compose.wgsl`, bố trí bind group, pipeline tam giác phủ cả đích.
//!
//! Chưa có bộ vẽ gọi: chọn pass, target `X` và bộ đếm chờ bộ vẽ lớp (`bk7`). Test chạy shader với ảnh dựng sẵn.

#![cfg_attr(not(test), allow(dead_code))]

use crate::graphics::effect::{EffectEntry, MAX_EFFECTS_PER_LAYER};

use super::effect_draw::WGSL as EFFECT_WGSL;
use super::pipeline::{BLEND, multisample};

#[cfg(test)]
pub(super) mod kit_tests;
#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod tests;

/// Nguồn của các lệnh ghép: hàm bộ lọc dùng chung (`filter.wgsl`) rồi `compose.wgsl`.
pub(super) const WGSL: &str = concat!(include_str!("filter.wgsl"), include_str!("compose.wgsl"));

/// Cỡ `ComposeParams` (byte) theo luật bố trí uniform của WGSL (WP-GLASS C.1).
const COMPOSE_PARAMS_SIZE: u64 = 416;
/// Cỡ `SingleFilterParams` (byte, WP-GLASS C.1).
const FILTER_PARAMS_SIZE: u64 = 176;

/// Thẻ ô `ColorMatrix` trong [`FilterTail::kinds`]; 0 là ô trống.
const KIND_COLOR_MATRIX: u32 = 1;
/// Thẻ ô `Noise`.
const KIND_NOISE: u32 = 2;
/// Cờ "nhân mặt nạ của hình vào nội dung" (`FLAG_MASK_CONTENT` trong WGSL).
const FLAG_MASK_CONTENT: u32 = 2;

/// Đuôi bộ lọc nội dung gộp vào pass ghép: ô `i` là phần tử thứ `i`, đúng thứ tự danh sách (struct WGSL `FilterTail`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct FilterTail {
    /// Thẻ loại của từng ô, xếp liền từ ô 0.
    kinds: [u32; MAX_EFFECTS_PER_LAYER],
    /// Seed của ô `Noise`; 0 ở ô khác.
    seeds: [u32; MAX_EFFECTS_PER_LAYER],
    /// `ColorMatrix`: 20 hệ số theo hàng. `Noise`: biên độ ở phần tử 0.
    params: [[f32; 20]; MAX_EFFECTS_PER_LAYER],
}

impl FilterTail {
    /// Số ô dùng.
    pub(super) fn count(&self) -> u32 {
        self.kinds.iter().filter(|kind| **kind != 0).count() as u32
    }

    /// Các từ theo bố trí WGSL (352 byte).
    pub(super) fn words(&self) -> impl Iterator<Item = [u8; 4]> {
        let head = self.kinds.into_iter().chain(self.seeds);
        head.map(u32::to_le_bytes)
            .chain(self.params.into_iter().flatten().map(f32::to_le_bytes))
    }
}

/// Phần cuối của `entries` gộp được vào pass ghép: các `ColorMatrix`, `Noise` sau mọi phần tử loại khác.
pub(super) fn trailing_filters(entries: &[EffectEntry]) -> &[EffectEntry] {
    let spatial = |e: &EffectEntry| matches!(e, EffectEntry::Effect(_) | EffectEntry::Backdrop(_));
    let start = entries.iter().rposition(spatial).map_or(0, |i| i + 1);
    &entries[start..]
}

/// Mã hoá đuôi đã tách ([`trailing_filters`]; `check_chain` bảo đảm không quá [`MAX_EFFECTS_PER_LAYER`] phần tử). Không
/// gộp, không sắp lại.
pub(super) fn encode_tail(tail: &[EffectEntry]) -> FilterTail {
    debug_assert!(tail.len() <= MAX_EFFECTS_PER_LAYER, "đuôi quá dài");
    let mut out = FilterTail::default();
    for (i, entry) in tail.iter().take(MAX_EFFECTS_PER_LAYER).enumerate() {
        match entry {
            EffectEntry::ColorMatrix(matrix) => {
                out.kinds[i] = KIND_COLOR_MATRIX;
                out.params[i] = matrix.m;
            }
            EffectEntry::Noise(noise) => {
                out.kinds[i] = KIND_NOISE;
                out.seeds[i] = noise.seed;
                out.params[i][0] = noise.amount;
            }
            EffectEntry::Effect(_) | EffectEntry::Backdrop(_) => {
                unreachable!("đuôi chỉ có ColorMatrix, Noise")
            }
        }
    }
    out
}

/// Hình của lớp để tính mặt nạ, trong toạ độ pixel của đích.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ShapeMask {
    /// x, y, rộng, cao (chưa cắt theo clip).
    pub(super) rect: [f32; 4],
    /// Bán kính góc.
    pub(super) radius: f32,
}

impl ShapeMask {
    /// Mặt nạ của `shape` (dp) ở `scale` trong đích có gốc `origin` (pixel khung). Điểm duy nhất đổi hình của lớp sang tham
    /// số của `shape_mask`; phép đổi sang pixel là của clip bo góc (`clip_px`). `None`: hình ngoài miền số của mặt nạ, chỉ
    /// còn cắt theo hộp bao, như clip bo góc. Người gọi phải **tự** cắt theo hộp bao khi nhận `None`: lượt ghép của lớp
    /// không hiệu ứng được cắt sẵn (target nằm trong hộp hình), pass hiệu ứng thì không (`bl6` của WP-BLUR). Chỉ test gọi
    /// tới khi có bộ vẽ lớp.
    #[cfg(test)]
    pub(super) fn of(
        shape: &crate::display_list::layer::LayerShape,
        scale: f32,
        origin: (i64, i64),
    ) -> Option<Self> {
        let crate::display_list::layer::LayerShape::RoundedRect { rect, radius } = shape;
        let px = super::clip::rounded::clip_px(rect, *radius, scale);
        px.in_domain().then_some(Self {
            rect: [px.x - origin.0 as f32, px.y - origin.1 as f32, px.w, px.h],
            radius: px.r,
        })
    }

    /// Các từ của `mask_rect`, `mask_radii` và cờ; không hình thì đều 0 (không nhân mặt nạ).
    fn words(mask: Option<Self>) -> (impl Iterator<Item = [u8; 4]>, u32) {
        let (rect, radius, flags) = mask.map_or(([0.0; 4], 0.0, 0), |m| {
            (m.rect, m.radius, FLAG_MASK_CONTENT)
        });
        let radii = [radius, 0.0, 0.0, 0.0];
        (rect.into_iter().chain(radii).map(f32::to_le_bytes), flags)
    }
}

/// Lệnh ghép một lớp không `Backdrop`: `(o · đuôi(M · C)) over B`. Toạ độ là pixel của đích.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ComposeParams {
    /// Đuôi bộ lọc.
    pub(super) tail: FilterTail,
    /// Gốc neo hạt, chung cho mọi `Noise` của lớp.
    pub(super) anchor: [i32; 2],
    /// Mặt nạ khi lệnh này là lần đọc đầu của nội dung; `None`: lớp không hình, hoặc một pass trước đã nhân.
    pub(super) mask: Option<ShapeMask>,
    /// Gốc ảnh nội dung.
    pub(super) c_origin: [i32; 2],
    /// Opacity của lớp.
    pub(super) opacity: f32,
}

impl ComposeParams {
    /// Byte của uniform, đúng bố trí `ComposeParams` trong WGSL.
    pub(super) fn encode(&self) -> [u8; COMPOSE_PARAMS_SIZE as usize] {
        let (shape, flags) = ShapeMask::words(self.mask);
        let origins = self.anchor.into_iter().chain(self.c_origin);
        pack(
            self.tail
                .words()
                .chain(shape)
                .chain(origins.map(i32::to_le_bytes))
                .chain([
                    self.opacity.to_le_bytes(),
                    flags.to_le_bytes(),
                    self.tail.count().to_le_bytes(),
                ]),
        )
    }
}

/// Một `ColorMatrix` hoặc `Noise` đứng trước `Blur`/`DropShadow`, chạy bằng pass riêng. Toạ độ là pixel của đích.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct FilterParams {
    /// Bộ lọc.
    pub(super) filter: EffectEntry,
    /// Gốc neo hạt.
    pub(super) anchor: [i32; 2],
    /// Gốc ảnh nguồn.
    pub(super) src_origin: [i32; 2],
    /// Mặt nạ khi đây là pass đầu tiên đọc nội dung.
    pub(super) mask: Option<ShapeMask>,
}

impl FilterParams {
    /// Byte của uniform, đúng bố trí `SingleFilterParams` trong WGSL: ô 0 của đuôi một phần tử.
    pub(super) fn encode(&self) -> [u8; FILTER_PARAMS_SIZE as usize] {
        let FilterTail {
            kinds,
            seeds,
            params: [params, ..],
        } = encode_tail(&[self.filter]);
        let (shape, flags) = ShapeMask::words(self.mask);
        let origins = self.anchor.into_iter().chain(self.src_origin);
        pack(
            kinds
                .into_iter()
                .chain(seeds)
                .map(u32::to_le_bytes)
                .chain(params.map(f32::to_le_bytes))
                .chain(origins.map(i32::to_le_bytes))
                .chain(shape)
                .chain([flags.to_le_bytes()]),
        )
    }
}

/// Xếp các từ 4 byte liền nhau vào uniform `N` byte; phần còn lại là 0.
pub(super) fn pack<const N: usize>(words: impl IntoIterator<Item = [u8; 4]>) -> [u8; N] {
    let mut out = [0; N];
    for (slot, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *slot = word;
    }
    out
}

/// Bố trí nhóm 0: một uniform `size` byte với offset động.
pub(super) fn params_layout(
    device: &wgpu::Device,
    label: &str,
    size: u64,
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(size),
            },
            count: None,
        }],
    })
}

/// Bố trí nhóm 1: các ảnh đọc bằng `textureLoad`, ở những `bindings` đã cho.
pub(super) fn images_layout(
    device: &wgpu::Device,
    label: &str,
    bindings: &[u32],
) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = bindings
        .iter()
        .map(|&binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
    })
}

/// Một pipeline vẽ tam giác phủ cả đích (người gọi giới hạn bằng scissor).
pub(super) struct Fullscreen<'a> {
    /// Module chứa cả hai entry.
    pub(super) shader: &'a wgpu::ShaderModule,
    /// Entry đỉnh.
    pub(super) vertex: &'a str,
    /// Bố trí nhóm 0 và 1.
    pub(super) layouts: &'a [wgpu::BindGroupLayout; 2],
    /// Định dạng đích.
    pub(super) format: wgpu::TextureFormat,
    /// Số mẫu của đích.
    pub(super) samples: u32,
}

impl Fullscreen<'_> {
    /// Pipeline của entry `fragment`; `blend` là `None` khi ghi thay.
    pub(super) fn pipeline(
        &self,
        device: &wgpu::Device,
        fragment: &str,
        blend: Option<wgpu::BlendState>,
    ) -> wgpu::RenderPipeline {
        let [params, images] = self.layouts;
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(fragment),
            bind_group_layouts: &[Some(params), Some(images)],
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(fragment),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: self.shader,
                entry_point: Some(self.vertex),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: self.shader,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: multisample(self.samples),
            multiview_mask: None,
            cache: None,
        })
    }
}

/// Pipeline của `fs_compose` (blend src-over).
pub(super) struct ComposePipeline {
    /// Nhóm 0: uniform với offset động. Nhóm 1: nội dung, ở binding 2 như lệnh ghép backdrop.
    pub(super) layouts: [wgpu::BindGroupLayout; 2],
    /// `fs_compose`.
    pub(super) pipeline: wgpu::RenderPipeline,
}

impl ComposePipeline {
    /// Pipeline cho đích `format`, `samples` mẫu.
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Self {
        Self::with_binding_size(device, format, samples, COMPOSE_PARAMS_SIZE)
    }

    fn with_binding_size(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        samples: u32,
        binding_size: u64,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("compose"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let layouts = [
            params_layout(device, "compose params", binding_size),
            images_layout(device, "compose content", &[2]),
        ];
        let pipeline = Fullscreen {
            shader: &shader,
            vertex: "vs_backdrop",
            layouts: &layouts,
            format,
            samples,
        }
        .pipeline(device, "fs_compose", Some(BLEND));
        Self { layouts, pipeline }
    }
}

/// Pipeline của hai pass riêng trong `effect.wgsl`: 1 mẫu, ghi thay đích.
pub(super) struct FilterPipelines {
    /// Nhóm 0: uniform với offset động. Nhóm 1: ảnh nguồn.
    pub(super) layouts: [wgpu::BindGroupLayout; 2],
    color_matrix: wgpu::RenderPipeline,
    noise: wgpu::RenderPipeline,
}

impl FilterPipelines {
    /// Pipeline cho đích `format`.
    pub(super) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self::with_binding_size(device, format, FILTER_PARAMS_SIZE)
    }

    fn with_binding_size(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        binding_size: u64,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("effect filters"),
            source: wgpu::ShaderSource::Wgsl(EFFECT_WGSL.into()),
        });
        let layouts = [
            params_layout(device, "effect filter params", binding_size),
            images_layout(device, "effect filter source", &[0]),
        ];
        let kind = Fullscreen {
            shader: &shader,
            vertex: "vs_main",
            layouts: &layouts,
            format,
            samples: 1,
        };
        let color_matrix = kind.pipeline(device, "fs_color_matrix", None);
        let noise = kind.pipeline(device, "fs_noise", None);
        Self {
            layouts,
            color_matrix,
            noise,
        }
    }

    /// Pipeline của bộ lọc `filter`.
    pub(super) fn of(&self, filter: &EffectEntry) -> &wgpu::RenderPipeline {
        match filter {
            EffectEntry::ColorMatrix(_) => &self.color_matrix,
            EffectEntry::Noise(_) => &self.noise,
            EffectEntry::Effect(_) | EffectEntry::Backdrop(_) => {
                unreachable!("chỉ ColorMatrix, Noise có pass riêng loại này")
            }
        }
    }
}
