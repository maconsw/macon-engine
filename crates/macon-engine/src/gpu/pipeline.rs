//! Pipeline render dùng chung: hình chữ nhật (màu đặc, và gradient với pipeline riêng), bóng giải tích
//! (pipeline riêng), path (lưới tam giác, WP-PATH) và quad có texture (atlas glyph, viewport). Mỗi hàm `create_*_pipeline` nhận số mẫu của đích
//! (WP-MSAA 3.8); chủ của pipeline giữ các biến thể trong một bảng [`PerSamples`]. Tham số `clip` là layout của bản ghi clip
//! bo góc: có thì hàm tạo biến thể nhân mặt nạ clip (WP-CLIP, `gpu/clip/pipelines.rs`), không thì pipeline thường.

use std::borrow::Cow;
#[cfg(test)]
use std::cell::Cell;

use crate::resource::{BYTES_PER_QUAD, FLOATS_PER_QUAD};

use super::clip::pipelines::{CLIP_GROUP, CLIPPED_ENTRY, clipped_source};
use super::targets::book::MSAA_SAMPLES;

/// Blend của MỌI pipeline: nguồn premultiplied tuyến tính, `out = Cs + Cd·(1 − As)` trên cả RGB lẫn A.
/// Mọi shader trả premultiplied tuyến tính, giá trị xoá cũng nhân alpha (`instance::clear_value`), nên
/// texture trung gian (viewport) chứa premultiplied và được ghép mà không nhân alpha lần nữa.
pub(super) const BLEND: wgpu::BlendState = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;

/// Các biến thể theo số mẫu của MỘT loại pipeline (WP-MSAA 3.8): khoá là số mẫu, định dạng cố định theo bộ vẽ
/// nên không vào khoá. Chỉ 1 và [`MSAA_SAMPLES`] (luật K7 của kế hoạch từ chối đích có số mẫu khác). Mỗi biến thể
/// được tạo ở lần đầu được hỏi và giữ tới hết đời bộ vẽ, trừ khi một lượt vẽ lỗi làm nó đáng ngờ
/// (`Gpu::distrust_frame_resources`): khi đó nó bị bỏ và lần hỏi sau tạo lại.
pub(super) struct PerSamples<T> {
    one: Option<T>,
    four: Option<T>,
}

impl<T> Default for PerSamples<T> {
    fn default() -> Self {
        Self {
            one: None,
            four: None,
        }
    }
}

impl<T> PerSamples<T> {
    /// Ô của `samples`; `None` nếu số mẫu không được hỗ trợ.
    fn slot_mut(&mut self, samples: u32) -> Option<&mut Option<T>> {
        match samples {
            1 => Some(&mut self.one),
            MSAA_SAMPLES => Some(&mut self.four),
            _ => None,
        }
    }

    /// Biến thể `samples`, tạo bằng `create(samples)` nếu chưa có (lỗi validation của lần tạo rơi vào error scope
    /// của khung như mọi tài nguyên). Số mẫu khác 1 và [`MSAA_SAMPLES`] là lỗi lập trình: `debug_assert`, bản phát
    /// hành trả `None` và không tạo gì.
    pub(super) fn ensure(&mut self, samples: u32, create: impl FnOnce(u32) -> T) -> Option<&T> {
        let Some(slot) = self.slot_mut(samples) else {
            debug_assert!(
                false,
                "pipeline {samples} mẫu: chỉ có 1 hoặc {MSAA_SAMPLES}"
            );
            return None;
        };
        Some(slot.get_or_insert_with(|| create(samples)))
    }

    /// Bỏ biến thể nhiều mẫu; lần hỏi sau tạo lại.
    pub(super) fn drop_multisampled(&mut self) {
        self.four = None;
    }

    /// Biến thể `samples`, nếu đã tạo.
    pub(super) fn get(&self, samples: u32) -> Option<&T> {
        match samples {
            1 => self.one.as_ref(),
            MSAA_SAMPLES => self.four.as_ref(),
            _ => None,
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Số pipeline vẽ đã tạo trên luồng này: (1 mẫu, nhiều mẫu). Chỉ bản test (`pipeline_tests`).
    static CREATED: Cell<(u64, u64)> = const { Cell::new((0, 0)) };
}

/// Số pipeline vẽ mà các hàm `create_*_pipeline` đã tạo trên luồng gọi, (1 mẫu, nhiều mẫu); chỉ bản test. Bộ vẽ
/// tạo pipeline trên luồng của người gọi, nên test đọc hiệu hai lần gọi mà không bị test khác chen vào.
#[cfg(test)]
pub(super) fn created_pipelines() -> (u64, u64) {
    CREATED.with(Cell::get)
}

/// Trạng thái multisample của pipeline vẽ cho đích `samples` mẫu: `MultisampleState::default()` với `count =
/// samples` (1 mẫu: đúng giá trị mặc định cũ). Mọi hàm `create_*_pipeline` gọi hàm này đúng một lần mỗi
/// pipeline; bản test đếm ở đây.
pub(super) fn multisample(samples: u32) -> wgpu::MultisampleState {
    #[cfg(test)]
    CREATED.with(|created| {
        let (one, many) = created.get();
        created.set(if samples == 1 {
            (one + 1, many)
        } else {
            (one, many + 1)
        });
    });
    wgpu::MultisampleState {
        count: samples,
        ..Default::default()
    }
}

/// Mã nguồn và entry fragment của một pipeline: nguyên văn, hoặc bản có mặt nạ clip khi `clipped`.
pub(super) fn fragment_source<'a>(
    wgsl: &'a str,
    entry: &'static str,
    clipped: bool,
) -> (Cow<'a, str>, &'static str) {
    if !clipped {
        return (wgsl.into(), entry);
    }
    let source = clipped_source(wgsl, entry);
    debug_assert!(
        source.is_some(),
        "không sinh được biến thể clip của {entry}"
    );
    // Nguồn rỗng (không xảy ra, có test cho mọi shader) thành lỗi validation trong error scope của khung.
    (source.unwrap_or_default().into(), CLIPPED_ENTRY)
}

/// Layout pipeline gồm `groups`, và layout bản ghi clip ở nhóm [`CLIP_GROUP`] nếu có.
pub(super) fn pipeline_layout(
    device: &wgpu::Device,
    label: &str,
    groups: &[&wgpu::BindGroupLayout],
    clip: Option<&wgpu::BindGroupLayout>,
) -> wgpu::PipelineLayout {
    let mut slots: Vec<_> = groups.iter().copied().map(Some).collect();
    if clip.is_some() {
        slots.resize(CLIP_GROUP as usize, None);
        slots.push(clip);
    }
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &slots,
        ..Default::default()
    })
}

/// Pipeline hình màu đặc. `thin`: có nhánh cho hình có cạnh dưới 1 px (`thin_rects` của `rect.wgsl`, `BatchKind::ThinRect`).
pub(super) fn create_rect_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    samples: u32,
    thin: bool,
    clip: Option<&wgpu::BindGroupLayout>,
) -> wgpu::RenderPipeline {
    let (source, entry) = fragment_source(include_str!("rect.wgsl"), "fs_main", clip.is_some());
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("rect"),
        source: wgpu::ShaderSource::Wgsl(source),
    });
    let layout = pipeline_layout(device, "rect", &[], clip);
    let constants = [("thin_rects", f64::from(u8::from(thin)))];
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x4,
        1 => Float32x4,
        2 => Float32x4,
        3 => Float32x4,
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("rect"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: BYTES_PER_QUAD as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &constants,
                ..Default::default()
            },
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(BLEND),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: multisample(samples),
        multiview_mask: None,
        cache: None,
    })
}

/// Layout bind group của buffer paint (storage chỉ đọc ở fragment, binding 0). Pipeline gradient và pipeline path dùng
/// chung MỘT layout, nên một bind group của lớp dùng được cho cả hai trong cùng pass.
pub(super) fn paint_buffer_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("paint buffer"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

/// Mã nguồn module gradient: `rect.wgsl` nguyên văn rồi `paint_rect.wgsl` (dùng lại hàm SDF và góc quad).
pub(super) const PAINT_RECT_WGSL: &str =
    concat!(include_str!("rect.wgsl"), include_str!("paint_rect.wgsl"));

/// Pipeline `paint_rect`: instance 64 B như hình màu đặc (`rect`, `paint` u32×4, viền, `params`), một
/// storage buffer chỉ đọc ở fragment (buffer paint của lớp, layout [`paint_buffer_layout`]), cùng blend
/// premultiplied. Riêng với pipeline màu đặc để đường không dùng gradient giữ nguyên shader, layout và instance.
pub(super) fn create_paint_rect_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    samples: u32,
    paint_layout: &wgpu::BindGroupLayout,
    clip: Option<&wgpu::BindGroupLayout>,
) -> wgpu::RenderPipeline {
    let (source, entry) = fragment_source(PAINT_RECT_WGSL, "fs_paint", clip.is_some());
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("paint rect"),
        source: wgpu::ShaderSource::Wgsl(source),
    });
    let layout = pipeline_layout(device, "paint rect", &[paint_layout], clip);
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x4,
        1 => Uint32x4,
        2 => Float32x4,
        3 => Float32x4,
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("paint rect"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_paint"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: BYTES_PER_QUAD as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(BLEND),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: multisample(samples),
        multiview_mask: None,
        cache: None,
    })
}

/// Mã nguồn module path: `rect.wgsl`, `paint_rect.wgsl` rồi `path.wgsl` (dùng lại `paint_words`, `paint_f32`).
pub(super) const PATH_WGSL: &str = concat!(
    include_str!("rect.wgsl"),
    include_str!("paint_rect.wgsl"),
    include_str!("path.wgsl")
);

/// Pipeline `path` (WP-PATH 3.7): đỉnh 12 B ([`super::path::VERTEX_BYTES`]: NDC `f32×2`, từ đầu bản ghi `u32`), chỉ số
/// `u32`, danh sách tam giác không cull mặt (lưới của lyon có cả hai chiều), buffer paint của lớp (layout
/// [`paint_buffer_layout`]) chứa bản ghi màu, cùng blend premultiplied.
pub(super) fn create_path_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    samples: u32,
    paint_layout: &wgpu::BindGroupLayout,
    clip: Option<&wgpu::BindGroupLayout>,
) -> wgpu::RenderPipeline {
    let (source, entry) = fragment_source(PATH_WGSL, "fs_path", clip.is_some());
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("path"),
        source: wgpu::ShaderSource::Wgsl(source),
    });
    let layout = pipeline_layout(device, "path", &[paint_layout], clip);
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x2,
        1 => Uint32,
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("path"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_path"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: super::path::VERTEX_BYTES as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(BLEND),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: multisample(samples),
        multiview_mask: None,
        cache: None,
    })
}

/// Mã nguồn module bóng: `rect.wgsl` nguyên văn rồi `shadow.wgsl` (dùng lại hàm SDF và góc quad).
pub(super) const SHADOW_WGSL: &str =
    concat!(include_str!("rect.wgsl"), include_str!("shadow.wgsl"));

/// Pipeline `shadow` (WP-SHADOW): instance 96 B (6 × `vec4<f32>`, `shadow::shadow_instance`), không bind
/// group, cùng blend premultiplied. Riêng với pipeline màu đặc để đường không dùng bóng giữ nguyên shader,
/// layout và instance. Một pipeline cho cả bóng ngoài và bóng trong (cờ trong instance).
pub(super) fn create_shadow_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    samples: u32,
    clip: Option<&wgpu::BindGroupLayout>,
) -> wgpu::RenderPipeline {
    let (source, entry) = fragment_source(SHADOW_WGSL, "fs_shadow", clip.is_some());
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shadow"),
        source: wgpu::ShaderSource::Wgsl(source),
    });
    let layout = pipeline_layout(device, "shadow", &[], clip);
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x4,
        1 => Float32x4,
        2 => Float32x4,
        3 => Float32x4,
        4 => Float32x4,
        5 => Float32x4,
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shadow"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_shadow"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: super::shadow::BYTES_PER_SHADOW as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(BLEND),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: multisample(samples),
        multiview_mask: None,
        cache: None,
    })
}

/// Layout bind group gồm một texture lọc được và một sampler, dùng cho atlas glyph và viewport.
pub(super) fn texture_sampler_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("texture + sampler"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// Nguồn của lượt ghép lớp có hình: `layer.wgsl` dùng hàm mặt nạ `shape_mask` của `filter.wgsl`, cùng định nghĩa với pass
/// ghép và pass hiệu ứng (`gpu/compose.rs`, `gpu/effect_draw.rs`). Chỉ test dùng tới khi có bộ vẽ lớp (WP-LAYER b5).
#[cfg(test)]
pub(super) const LAYER_WGSL: &str =
    concat!(include_str!("filter.wgsl"), include_str!("layer.wgsl"));

/// Pipeline quad instanced (4 vec4 mỗi instance) lấy mẫu một texture, trộn premultiplied (`BLEND`).
pub(super) fn create_textured_quad_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    bind_group_layout: &wgpu::BindGroupLayout,
    label: &str,
    wgsl: &str,
    samples: u32,
    clip: Option<&wgpu::BindGroupLayout>,
) -> wgpu::RenderPipeline {
    let (source, entry) = fragment_source(wgsl, "fs_main", clip.is_some());
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source),
    });
    let layout = pipeline_layout(device, label, &[bind_group_layout], clip);
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x4,
        1 => Float32x4,
        2 => Float32x4,
        3 => Float32x4,
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: (FLOATS_PER_QUAD * 4) as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(BLEND),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: multisample(samples),
        multiview_mask: None,
        cache: None,
    })
}

/// Layout nhóm 0 của `image.wgsl`: một texture của ứng dụng. Kho texture giữ nó (mỗi texture một bind group, tạo cùng
/// texture); sampler ở nhóm riêng ([`image_sampler_layout`]) nên không dùng [`texture_sampler_layout`].
pub(super) fn image_texture_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("image texture"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        }],
    })
}

/// Layout nhóm 1 của `image.wgsl`: một sampler.
pub(super) fn image_sampler_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("image sampler"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        }],
    })
}

/// Pipeline `image` (WP-IMG): instance 64 B (4 × `vec4<f32>`, `ImageQuad::instance`), nhóm 0 là texture, nhóm 1 là
/// sampler (`layouts`), cùng blend premultiplied.
pub(super) fn create_image_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    layouts: [&wgpu::BindGroupLayout; 2],
    samples: u32,
    clip: Option<&wgpu::BindGroupLayout>,
) -> wgpu::RenderPipeline {
    let (source, entry) = fragment_source(include_str!("image.wgsl"), "fs_image", clip.is_some());
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("image"),
        source: wgpu::ShaderSource::Wgsl(source),
    });
    let layout = pipeline_layout(device, "image", &layouts, clip);
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x4,
        1 => Float32x4,
        2 => Float32x4,
        3 => Float32x4,
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("image"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_image"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: super::image::BYTES_PER_IMAGE as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(BLEND),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: multisample(samples),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    /// Mã nguồn bỏ comment `//` cuối mỗi dòng.
    fn code(source: &str) -> String {
        source
            .lines()
            .map(|line| line.split("//").next().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Khối bắt đầu ở `head` tới `}` đầu tiên ở cột 0 (cuối struct hay hàm cấp cao nhất).
    fn block<'a>(source: &'a str, head: &str) -> &'a str {
        let start = source
            .find(head)
            .unwrap_or_else(|| panic!("thiếu `{head}`"));
        let rest = &source[start..];
        let end = rest
            .find("\n}")
            .unwrap_or_else(|| panic!("`{head}` không đóng"));
        &rest[..end]
    }

    /// Độ phủ SDF của `fs_paint` không phụ thuộc vị trí đỉnh sau rasterizer: D3D (WARP, CI Windows) snap
    /// đỉnh về lưới 1/256 px nên mọi varying nội suy lệch tới 1/512 px so với lavapipe và tham chiếu CPU
    /// (CI #130). Vì vậy `PaintOut` không có varying nội suy (mọi `@location` là `flat`) và `fs_paint`
    /// tính toạ độ so với tâm hình từ `in.position.xy`, cùng phép với tham chiếu CPU. Test chỉ đọc văn bản
    /// shader (không cần adapter): nó giữ hình dạng của bản sửa, còn việc bản sửa đúng trên WARP thì chỉ CI
    /// Windows xác nhận.
    #[test]
    fn paint_fragment_reads_no_interpolated_varying() {
        let source = code(include_str!("paint_rect.wgsl"));
        let out = block(&source, "struct PaintOut {");
        let locations: Vec<&str> = out.lines().filter(|l| l.contains("@location(")).collect();
        assert!(!locations.is_empty(), "PaintOut không có trường @location");
        for line in locations {
            assert!(
                line.contains("@interpolate(flat)"),
                "PaintOut có varying nội suy (phụ thuộc snap đỉnh): {}",
                line.trim()
            );
        }
        let fragment = block(&source, "fn fs_paint(");
        assert!(
            !fragment.contains("in.local"),
            "fs_paint đọc varying `in.local`"
        );
        assert!(
            fragment.contains("let local = in.position.xy - (in.rect.xy + half_size);")
                && fragment.contains("rounded_box_distance(local, half_size,"),
            "fs_paint phải tính SDF từ `in.position.xy - (in.rect.xy + half_size)`"
        );
    }

    /// Như `paint_fragment_reads_no_interpolated_varying` cho đường màu đặc `fs_main` của `rect.wgsl` (issue #131):
    /// `VsOut` chỉ có trường `flat`, toạ độ so với tâm hình tính từ `in.position.xy`. Chỉ đọc văn bản shader (không
    /// cần adapter); ba test GPU `paint::fractional_solid_rects_*` của `tests/offscreen.rs` kiểm ảnh.
    #[test]
    fn rect_fragment_reads_no_interpolated_varying() {
        let source = code(include_str!("rect.wgsl"));
        let out = block(&source, "struct VsOut {");
        let locations: Vec<&str> = out.lines().filter(|l| l.contains("@location(")).collect();
        assert_eq!(locations.len(), 4, "VsOut: 4 biến liên giai đoạn");
        for line in locations {
            assert!(
                line.contains("@interpolate(flat)"),
                "VsOut có varying nội suy (phụ thuộc snap đỉnh): {}",
                line.trim()
            );
        }
        let fragment = block(&source, "fn fs_main(");
        assert!(
            !fragment.contains("in.local"),
            "fs_main đọc varying `in.local`"
        );
        assert!(
            fragment.contains("let local = in.position.xy - (in.rect.xy + half_size);")
                && fragment.contains("rounded_box_distance(local, half_size, radius)"),
            "fs_main phải tính SDF từ `in.position.xy - (in.rect.xy + half_size)`"
        );
    }

    /// Như `paint_fragment_reads_no_interpolated_varying` cho `fs_image` (WP-IMG H-6): `ImageOut` chỉ có trường `flat`, toạ
    /// độ texel tính từ `in.position.xy`. Chỉ đọc văn bản shader.
    #[test]
    fn image_fragment_reads_no_interpolated_varying() {
        let source = code(include_str!("image.wgsl"));
        let out = block(&source, "struct ImageOut {");
        let locations: Vec<&str> = out.lines().filter(|l| l.contains("@location(")).collect();
        assert_eq!(locations.len(), 4, "ImageOut: 4 biến liên giai đoạn");
        for line in locations {
            assert!(
                line.contains("@interpolate(flat)"),
                "ImageOut có varying nội suy (phụ thuộc snap đỉnh): {}",
                line.trim()
            );
        }
        assert!(
            block(&source, "fn fs_image(")
                .contains("in.texel.xy + (in.position.xy - in.origin) * in.texel.zw"),
            "fs_image phải tính toạ độ texel từ `in.position.xy`"
        );
    }

    /// Như `paint_fragment_reads_no_interpolated_varying` cho `fs_shadow` (bài học WARP): `ShadowOut` chỉ có
    /// trường `flat`, toạ độ cục bộ tính từ `in.position.xy`; shader không dùng hàm lượng giác/mũ (WGSL chỉ
    /// hứa sai số tuyệt đối `2^-11` cho `sin`/`cos`). Chỉ đọc văn bản shader (không cần adapter).
    #[test]
    fn shadow_fragment_reads_no_interpolated_varying() {
        let source = code(include_str!("shadow.wgsl"));
        let out = block(&source, "struct ShadowOut {");
        let locations: Vec<&str> = out.lines().filter(|l| l.contains("@location(")).collect();
        assert_eq!(locations.len(), 5, "ShadowOut: 5 biến liên giai đoạn");
        for line in locations {
            assert!(
                line.contains("@interpolate(flat)"),
                "ShadowOut có varying nội suy (phụ thuộc snap đỉnh): {}",
                line.trim()
            );
        }
        let fragment = block(&source, "fn fs_shadow(");
        assert!(
            fragment.contains("let p = in.position.xy;")
                && fragment.contains("let local_shape = p - (in.shape.xy + shape_half);")
                && fragment.contains("let local = p - (in.shadow_rect.xy + shadow_half);"),
            "fs_shadow phải tính toạ độ cục bộ từ `in.position.xy`"
        );
        for banned in [
            "exp(", "exp2(", "sin(", "cos(", "tan(", "pow(", "log(", "erf(",
        ] {
            let hit = source
                .match_indices(banned)
                .any(|(i, _)| !source[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_'));
            assert!(!hit, "shadow.wgsl dùng `{banned}`");
        }
    }
}
