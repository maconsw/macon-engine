//! Đường P: chỉ vẽ lại vùng hỏng của `R` (E-D3b, ADR 0017 QĐ-9 "Đường P", QĐ-10).
//!
//! [`prepare`] (thuần CPU) đổi các lượt vẽ của lớp chính thành lượt vẽ theo vùng: với mỗi vùng hỏng, một lượt xoá
//! ([`BatchKind::Clear`]) rồi mọi lượt cắt vùng đó, đúng thứ tự list, với scissor = vùng ∩ clip. Lượt nào cũng bỏ các instance
//! ở đầu và cuối không chạm scissor mới. Bộ encode (`Gpu::encode_pass`) chạy danh sách này như danh sách thường, lên `R` với
//! `LoadOp::Load`.
//!
//! [`ClearState`] vẽ lượt xoá: quad phủ cả đích, KHÔNG trộn (ghi đè cả alpha), màu đúng từng bit với `LoadOp::Clear`.
//!
//! Instance của cả list vẫn được dựng và tải lên: bỏ dựng nhánh không đổi là bước sau (`changes/E-D3.md` mục 10).

use crate::damage::PixelBox;
use crate::resource::BYTES_PER_QUAD;

use super::batch::{Batch, BatchKind, BatchPlan};
use super::clip::{ClipSetId, PixelRect};
use super::image::BYTES_PER_IMAGE;
use super::pipeline::{image_texture_layout, multisample, pipeline_layout};
use super::shadow::BYTES_PER_SHADOW;

/// Offset (byte) của quad trong instance bóng (`shadow::shadow_instance`, `loc4`).
const SHADOW_QUAD_AT: usize = 64;

/// Byte instance của lớp chính, theo loại, để đọc lại quad của từng instance.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Quads<'a> {
    pub(super) rects: &'a [u8],
    pub(super) paint_rects: &'a [u8],
    pub(super) shadows: &'a [u8],
    pub(super) glyphs: &'a [u8],
    pub(super) color_glyphs: &'a [u8],
    pub(super) viewports: &'a [u8],
    pub(super) images: &'a [u8],
}

impl Quads<'_> {
    /// Hộp `[x0, y0, x1, y1]` (pixel) mà instance `index` của loại `kind` có thể vẽ. `None`: không biết (path, hay byte
    /// thiếu), coi như chạm mọi vùng.
    fn edges(&self, kind: BatchKind, index: u32) -> Option<[f32; 4]> {
        // Quad ghi dạng `[x, y, rộng, cao]`, nới `pad` mỗi phía (viền khử răng cưa của hình).
        let sized = |bytes, pad: f32| {
            let [x, y, w, h] = floats(bytes, index, BYTES_PER_QUAD, 0)?;
            Some([x - pad, y - pad, x + w + pad, y + h + pad])
        };
        let aa = crate::damage::RECT_AA_PX;
        match kind {
            BatchKind::Rect | BatchKind::ThinRect => sized(self.rects, aa),
            BatchKind::PaintRect => sized(self.paint_rects, aa),
            BatchKind::Glyph => sized(self.glyphs, 0.0),
            BatchKind::ColorGlyph => sized(self.color_glyphs, 0.0),
            BatchKind::Viewport => sized(self.viewports, 0.0),
            BatchKind::Shadow => floats(self.shadows, index, BYTES_PER_SHADOW, SHADOW_QUAD_AT),
            BatchKind::Image { .. } => floats(self.images, index, BYTES_PER_IMAGE, 0),
            BatchKind::Path | BatchKind::QuadGroup | BatchKind::QuadEdges | BatchKind::Clear => {
                None
            }
        }
    }

    /// Instance `index` có thể ghi pixel nào trong `area` không (nới 1 px; trục có toạ độ không hữu hạn không loại gì).
    fn touches(&self, kind: BatchKind, index: u32, area: PixelBox) -> bool {
        let Some([x0, y0, x1, y1]) = self.edges(kind, index) else {
            return true;
        };
        let apart = x1 + 1.0 < area.x0 as f32
            || y1 + 1.0 < area.y0 as f32
            || x0 - 1.0 > area.x1 as f32
            || y0 - 1.0 > area.y1 as f32;
        !apart
    }

    /// Đoạn instance ngắn nhất của `batch` chứa mọi instance chạm `area`: `(đầu, số lượng)`; `None` nếu không có.
    fn trim(&self, batch: &Batch, area: PixelBox) -> Option<(u32, u32)> {
        if batch.kind == BatchKind::Path {
            return Some((batch.first, batch.count));
        }
        let mut range = batch.first..batch.first + batch.count;
        let hits = |index: &u32| self.touches(batch.kind, *index, area);
        let first = range.clone().find(hits)?;
        let last = range.rfind(hits)?;
        #[cfg(test)]
        if mutated(Mutation::TrimTooMuch) && last > first {
            return Some((first, last - first));
        }
        Some((first, last - first + 1))
    }
}

/// Bốn số thực của instance `index` ở offset `at`.
fn floats(bytes: &[u8], index: u32, stride: usize, at: usize) -> Option<[f32; 4]> {
    let start = index as usize * stride + at;
    let raw = bytes.get(start..start + 16)?.as_chunks::<4>().0;
    Some([0, 1, 2, 3].map(|i| f32::from_le_bytes(raw[i])))
}

/// Các lượt vẽ của một khung P.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PartialDraw {
    /// Thay cho `BatchPlan::batches` của lớp chính.
    pub(super) batches: Vec<Batch>,
    /// Hộp bao mọi vùng (vùng ghi của pass trong kế hoạch khung).
    pub(super) bounds: PixelRect,
    /// Lượt ghép viewport thứ `i` của `batches` vẽ viewport thứ mấy của lớp chính. Một viewport có thể bị vẽ ở nhiều vùng.
    pub(super) viewports: Vec<usize>,
    /// Số lượt ghép của cả lớp chính. Phải bằng số nút con trực tiếp của nó, không thì số ở `viewports` chỉ nhầm nút.
    pub(super) blits: usize,
}

/// Lượt vẽ của khung P trên các vùng hỏng `regions` (đã cắt theo đích; chồng nhau thì phần chung vẽ lại nhiều lần, ảnh không
/// đổi vì mỗi vùng được xoá rồi vẽ đủ). `size`: cỡ đích.
pub(super) fn prepare(
    plan: &BatchPlan,
    quads: &Quads<'_>,
    regions: &[PixelBox],
    size: (u32, u32),
) -> PartialDraw {
    let mut batches = Vec::new();
    let mut viewports = Vec::new();
    let blits = plan
        .batches
        .iter()
        .filter(|batch| batch.kind == BatchKind::Viewport)
        .count();
    let mut bounds: Option<PixelBox> = None;
    #[cfg(test)]
    let regions = &mutated_regions(regions)[..];
    for &region in regions {
        bounds = crate::damage::union_opt(bounds, Some(region));
        let region = PixelRect::new(region.x0, region.y0, region.x1, region.y1);
        #[cfg(test)]
        let clears = !mutated(Mutation::NoClear);
        #[cfg(not(test))]
        let clears = true;
        if clears {
            batches.push(Batch {
                kind: BatchKind::Clear,
                first: 0,
                count: 1,
                scissor: region,
                clip: ClipSetId::NONE,
            });
        }
        let mut next_viewport = 0;
        for batch in &plan.batches {
            let viewport = next_viewport;
            next_viewport += usize::from(batch.kind == BatchKind::Viewport);
            let scissor = batch.scissor.intersect(region);
            #[cfg(test)]
            let scissor = if mutated(Mutation::IgnoreClip) {
                Some(region)
            } else {
                scissor
            };
            let Some(scissor) = scissor else {
                continue;
            };
            let Some((first, count)) = quads.trim(batch, scissor.pixel_box()) else {
                continue;
            };
            if batch.kind == BatchKind::Viewport {
                #[cfg(test)]
                let viewport = if mutated(Mutation::ViewportsInSequence) {
                    viewports.len()
                } else {
                    viewport
                };
                viewports.push(viewport);
            }
            batches.push(Batch {
                first,
                count,
                scissor,
                ..*batch
            });
        }
    }
    let bounds = bounds.map_or(PixelRect::full(size), |b| {
        PixelRect::new(b.x0, b.y0, b.x1, b.y1)
    });
    PartialDraw {
        batches,
        bounds,
        viewports,
        blits,
    }
}

/// Trạng thái đường P của một bộ vẽ.
pub(super) struct ClearState {
    format: wgpu::TextureFormat,
    /// Tạo lười ở khung P đầu tiên.
    kit: Option<ClearKit>,
    /// Phần 2D của khung ghi `R` gần nhất bị hạ về 1 mẫu vì thiếu chỗ cho attachment (ô 3D không tính). Khung sau có đáp án khác thì phần không hỏng của
    /// `R` (viewport có path ở `Msaa::Auto`) khác ảnh vẽ thẳng: không đi P hay C.
    pub(super) degraded: bool,
}

/// Tài nguyên của lượt xoá. Texture 4 byte không tính vào ngân sách, như pipeline và buffer uniform.
struct ClearKit {
    pipeline: wgpu::RenderPipeline,
    /// Texture 1 × 1 giữ màu xoá.
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl ClearState {
    pub(super) fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            kit: None,
            degraded: false,
        }
    }

    /// Lượt vẽ vừa gặp lỗi GPU: texture màu có thể hỏng, khung P sau tạo lại. Giữ nó thì mọi khung P về sau đều lỗi.
    pub(super) fn distrust(&mut self) {
        #[cfg(test)]
        if mutated(Mutation::KeepBrokenClear) {
            return;
        }
        self.kit = None;
    }

    /// Ghi màu xoá `color` vào texture 1 × 1 bằng `LoadOp::Clear`, trước pass của khung P. GPU được phép đổi màu sang sRGB
    /// 8 bit khác nhau giữa phép xoá và shader (lệch 1 mức, đo được trên lavapipe), nên shader chép lại giá trị ĐÃ lượng tử
    /// thay vì nhận màu số thực. Ghi lại ở mỗi khung P: khung trước có thể đã bị bỏ, không gửi.
    pub(super) fn begin(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        color: wgpu::Color,
    ) {
        let format = self.format;
        let kit = self
            .kit
            .get_or_insert_with(|| ClearKit::new(device, format));
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clear color"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &kit.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
    }

    /// Vẽ một lượt xoá trong scissor hiện tại của `pass`.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        debug_assert!(self.kit.is_some(), "lượt xoá ngoài khung P");
        if let Some(kit) = &self.kit {
            pass.set_pipeline(&kit.pipeline);
            pass.set_bind_group(0, &kit.group, &[]);
            pass.draw(0..6, 0..1);
        }
    }
}

impl ClearKit {
    /// Pipeline ghi đè, không trộn, 1 mẫu (`R` luôn 1 mẫu trên đường P, I-9), và texture màu.
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = image_texture_layout(device);
        let mips = 1;
        #[cfg(test)]
        let mips =
            mips * super::frame_fault::texture_mips(super::frame_fault::Stage::ClearColor, device);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("clear color"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("clear color"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("clear"),
            source: wgpu::ShaderSource::Wgsl(include_str!("clear.wgsl").into()),
        });
        let layout = pipeline_layout(device, "clear", &[&layout], None);
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("clear"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_clear"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_clear"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: multisample(1),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            view,
            group,
        }
    }
}

/// Việc GPU của một danh sách lượt vẽ, đếm trên CPU (chỉ test; số đo tất định, không phải thời gian).
#[cfg(test)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Cost {
    /// Số lệnh vẽ (lượt).
    pub(crate) draws: u64,
    /// Số instance (path: số chỉ số, không tính ở đây).
    pub(crate) instances: u64,
    /// Tổng pixel mà các quad phủ trong scissor của chúng (pixel phủ nhiều lần đếm nhiều lần); path tính cả scissor.
    pub(crate) pixels: u64,
}

#[cfg(test)]
impl Cost {
    pub(super) fn of(batches: &[Batch], quads: &Quads<'_>) -> Self {
        let mut cost = Self::default();
        for batch in batches {
            let area = batch.scissor.pixel_box();
            cost.draws += 1;
            if matches!(batch.kind, BatchKind::Path | BatchKind::Clear) {
                cost.instances += u64::from(batch.kind == BatchKind::Clear);
                cost.pixels += area.area();
                continue;
            }
            for index in batch.first..batch.first + batch.count {
                cost.instances += 1;
                let quad = quads.edges(batch.kind, index);
                let covered = quad.and_then(|[x0, y0, x1, y1]| {
                    let whole = |v: f32| v.round() as i64;
                    PixelBox::new(whole(x0), whole(y0), whole(x1), whole(y1))?.intersect(area)
                });
                cost.pixels += covered.map_or(0, PixelBox::area);
            }
        }
        cost
    }
}

/// Đột biến của đường P (chỉ test, theo luồng): oracle ảnh phải bắt được từng cái.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mutation {
    None,
    /// Bỏ vùng hỏng cuối cùng.
    SkipLastRegion,
    /// Mỗi vùng hỏng thiếu ba cột pixel cuối (một cột thôi thì phần nới của damage còn che được).
    RegionLosesColumns,
    /// Không xoá vùng trước khi vẽ.
    NoClear,
    /// Bỏ instance cuối cùng chạm vùng.
    TrimTooMuch,
    /// Scissor là cả vùng, không giao với clip của lượt.
    IgnoreClip,
    /// Lượt ghép viewport lấy texture theo thứ tự lượt vẽ thay vì theo viewport của nó.
    ViewportsInSequence,
    /// Bỏ pass của viewport nằm trong vùng hỏng (texture pool còn nội dung cũ).
    KeepOldViewports,
    /// Đi P, C dù `R` vẽ ở khung có đáp án số mẫu khác.
    IgnoreDegraded,
    /// Giữ texture màu xoá tạo trong một khung lỗi.
    KeepBrokenClear,
}

#[cfg(test)]
thread_local! {
    pub(crate) static MUTATION: std::cell::Cell<Mutation> =
        const { std::cell::Cell::new(Mutation::None) };
}

#[cfg(test)]
pub(crate) fn mutated(m: Mutation) -> bool {
    MUTATION.with(|c| c.get() == m)
}

/// `regions` sau đột biến vùng hỏng thiếu.
#[cfg(test)]
fn mutated_regions(regions: &[PixelBox]) -> Vec<PixelBox> {
    let mut regions = regions.to_vec();
    if mutated(Mutation::SkipLastRegion) {
        regions.pop();
    }
    if mutated(Mutation::RegionLosesColumns) {
        regions = regions
            .iter()
            .filter_map(|r| PixelBox::new(r.x0, r.y0, r.x1 - 3, r.y1))
            .collect();
    }
    regions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::clip::ClipState;
    use crate::gpu::instance::write_floats;

    const SIZE: (u32, u32) = (100, 100);

    fn region(x0: i64, y0: i64, x1: i64, y1: i64) -> PixelBox {
        PixelBox { x0, y0, x1, y1 }
    }

    fn quads(at: &[[f32; 4]]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for quad in at {
            write_floats(quad, &mut bytes);
            write_floats(&[0.0; 12], &mut bytes);
        }
        bytes
    }

    fn all() -> ClipState {
        ClipState::scissor_only(PixelRect::full(SIZE))
    }

    /// Loại, instance đầu, số instance, scissor `(x, y, rộng, cao)`.
    type Drawn = (BatchKind, u32, u32, (u32, u32, u32, u32));

    fn drawn(batches: &[Batch]) -> Vec<Drawn> {
        batches
            .iter()
            .map(|b| (b.kind, b.first, b.count, b.scissor.scissor()))
            .collect()
    }

    /// Mỗi vùng: xoá, rồi các lượt cắt nó theo đúng thứ tự, scissor = vùng ∩ clip, chỉ đoạn instance chạm vùng.
    #[test]
    fn every_region_is_cleared_then_redrawn_in_order() {
        let glyphs = quads(&[0.0, 20.0, 40.0, 60.0, 80.0].map(|x| [x, 0.0, 10.0, 10.0]));
        let rects = quads(&[[0.0, 0.0, 100.0, 100.0], [70.0, 70.0, 9.0, 9.0]]);
        let mut plan = BatchPlan::default();
        plan.push(BatchKind::Rect, 1, all());
        plan.push(BatchKind::Glyph, 5, all());
        let clip = ClipState::scissor_only(PixelRect::new(72, 0, 100, 75));
        plan.push(BatchKind::Rect, 1, clip);
        let source = Quads {
            rects: &rects,
            glyphs: &glyphs,
            ..Quads::default()
        };
        let regions = [region(22, 2, 45, 8), region(60, 60, 90, 90)];
        let got = prepare(&plan, &source, &regions, SIZE);
        assert_eq!(
            drawn(&got.batches),
            [
                (BatchKind::Clear, 0, 1, (22, 2, 23, 6)),
                (BatchKind::Rect, 0, 1, (22, 2, 23, 6)),
                (BatchKind::Glyph, 1, 2, (22, 2, 23, 6)),
                (BatchKind::Clear, 0, 1, (60, 60, 30, 30)),
                (BatchKind::Rect, 0, 1, (60, 60, 30, 30)),
                (BatchKind::Rect, 1, 1, (72, 60, 18, 15)),
            ]
        );
        assert_eq!(got.bounds.scissor(), (22, 2, 68, 88));
    }

    /// Viewport ngoài mọi vùng không có lượt ghép; viewport ở hai vùng có hai lượt, cùng số.
    #[test]
    fn viewport_draws_keep_the_number_of_their_viewport() {
        let views = quads(&[
            [0.0, 0.0, 10.0, 10.0],
            [50.0, 0.0, 10.0, 60.0],
            [0.0, 80.0, 10.0, 10.0],
        ]);
        let mut plan = BatchPlan::default();
        for _ in 0..3 {
            plan.push(BatchKind::Viewport, 1, all());
        }
        let source = Quads {
            viewports: &views,
            ..Quads::default()
        };
        let regions = [region(48, 0, 55, 5), region(48, 40, 55, 50)];
        let got = prepare(&plan, &source, &regions, SIZE);
        assert_eq!(got.viewports, [1, 1]);
        assert_eq!(got.batches.len(), 4);
    }

    /// Hình được nới viền khử răng cưa; trục không hữu hạn, byte thiếu và path không loại gì.
    #[test]
    fn unknown_or_antialiased_edges_are_kept() {
        let rects = quads(&[[10.0, 10.0, 5.0, 5.0], [f32::NAN, 0.0, 1.0, 1.0]]);
        let source = Quads {
            rects: &rects,
            ..Quads::default()
        };
        let beside = region(16, 10, 30, 12);
        assert!(source.touches(BatchKind::Rect, 0, beside));
        assert!(!source.touches(BatchKind::Rect, 0, region(25, 10, 30, 12)));
        assert!(source.touches(BatchKind::Rect, 1, region(80, 0, 90, 2)));
        assert!(source.touches(BatchKind::Rect, 7, beside));
        assert!(source.touches(BatchKind::Path, 0, beside));
    }
}
