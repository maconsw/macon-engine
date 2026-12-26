//! Lệnh vẽ nhóm tứ giác (`Primitive::Quads`, ADR 0023): mỗi lệnh góp một bản ghi camera vào lớp, tứ giác nằm sẵn trong kho
//! (`gpu/quads.rs`). Lượt vẽ `BatchKind::QuadGroup` hay `QuadEdges` thứ `k` của lớp vẽ nhóm thứ `k` bằng bản ghi thứ `k`.

use crate::damage::PixelBox;
use crate::geometry::Rect;
use crate::graphics::quads::{QuadGroupHandle, QuadGroupPrimitive, middle};

use super::super::batch::{BatchKind, filled_buffer};
use super::super::clip::{ClipState, PixelRect};
use super::super::context::Gpu;
use super::super::instance::write_floats;
use super::super::quads::{CAMERA_BYTES, CAMERA_STRIDE, Needs, color_bytes, damage_key};
use super::LayerBuild;

/// Các lệnh vẽ nhóm của một lớp.
#[derive(Debug, Default)]
pub(super) struct QuadDraws {
    /// Bản ghi camera, mỗi lệnh [`CAMERA_STRIDE`] byte.
    records: Vec<u8>,
    groups: Vec<QuadGroupHandle>,
    /// Pipeline lớp cần.
    needs: Needs,
}

impl QuadDraws {
    /// Byte bản ghi của lớp.
    pub(super) fn bytes(&self) -> usize {
        self.records.len()
    }
}

/// Vị trí của bề rộng viền (px) trong bản ghi camera.
const OUTLINE_WIDTH: usize = 16;

/// Bản ghi `QuadCamera` của `quads.wgsl` cho nhóm có gốc `origin` vẽ vào target của `build`; `None` nếu cỡ nhỏ nhất hay bề
/// rộng viền âm, hoặc có số tràn `f32`.
fn camera_record(
    quads: &QuadGroupPrimitive,
    origin: [f64; 2],
    build: &LayerBuild<'_>,
) -> Option<[f32; 19]> {
    let (scale, target) = (build.scale, build.physical);
    let corner = [build.origin.0 as f64, build.origin.1 as f64];
    let (camera, rect) = (&quads.camera, quads.rect);
    let center = [0, 1].map(|axis| camera.center[axis] - origin[axis]);
    let high = center.map(|c| c as f32);
    let low = [0, 1].map(|axis| (center[axis] - f64::from(high[axis])) as f32);
    let (sin, cos) = camera.rotation.sin_cos();
    let middle = middle(rect);
    let screen = [0, 1].map(|axis| (middle[axis] * f64::from(scale) - corner[axis]) as f32);
    let outline = color_bytes(quads.outline_color).map(|c| f32::from(c) / 255.0);
    // Viền trong suốt là không viền: shader không tính dải viền.
    let outline_width = if outline[3] > 0.0 || !quads.outline_width.is_finite() {
        quads.outline_width
    } else {
        quads.outline_width.min(0.0)
    };
    if quads.min_size < 0.0 || outline_width < 0.0 {
        return None;
    }
    let record = [
        high[0],
        high[1],
        low[0],
        low[1],
        cos,
        sin,
        screen[0],
        screen[1],
        target.0 as f32,
        target.1 as f32,
        (camera.zoom * f64::from(scale)) as f32,
        f32::from(quads.seamless),
        outline[0],
        outline[1],
        outline[2],
        outline[3],
        outline_width * scale,
        quads.min_size * scale / 2.0,
        build.alpha,
    ];
    record.iter().all(|v| v.is_finite()).then_some(record)
}

impl Gpu {
    /// Thêm lệnh vẽ nhóm vào lớp và báo damage của nó.
    pub(super) fn add_quads(
        &mut self,
        build: &mut LayerBuild<'_>,
        quads: &QuadGroupPrimitive,
        clip: ClipState,
    ) {
        let ink = self.place_quads(build, quads, clip);
        self.record_image(build, damage_key(quads.group), ink);
        self.record_leaf(build, || ink);
    }

    /// Ghi lệnh vẽ, trả vùng pixel của nó. `None`: không vẽ, và nếu ô nhìn thấy được thì đếm `quad_groups_skipped`.
    fn place_quads(
        &mut self,
        build: &mut LayerBuild<'_>,
        quads: &QuadGroupPrimitive,
        clip: ClipState,
    ) -> Option<PixelBox> {
        let Rect { origin, size } = quads.rect;
        let finite = [origin.x, origin.y, size.width, size.height]
            .iter()
            .all(|v| v.is_finite());
        if !finite || size.width <= 0.0 || size.height <= 0.0 {
            return None;
        }
        let area = PixelRect::from_clip(&quads.rect, build.scale);
        let scissor = clip.scissor.intersect(area)?;
        let group = self
            .quads
            .drawable(quads.group)
            .filter(|_| quads.camera.is_valid());
        let placed = group.and_then(|group| {
            let record = camera_record(quads, group.origin(), build)?;
            // Không viền thì cạnh không có tác dụng: pipeline thường.
            Some((record, group.has_edges() && record[OUTLINE_WIDTH] > 0.0))
        });
        let Some((record, edged)) = placed else {
            self.acct.diagnostics.quad_groups_skipped += 1;
            return None;
        };
        let here = build.used();
        if !self.instance_fits(build, here, CAMERA_STRIDE) {
            self.acct.diagnostics.quad_groups_skipped += 1;
            self.acct.diagnostics.over_budget += 1;
            return None;
        }
        let draws = &mut build.quads;
        write_floats(&record, &mut draws.records);
        draws.groups.push(quads.group);
        let end = draws.groups.len() * CAMERA_STRIDE as usize;
        draws.records.resize(end, 0);
        let kind = if edged {
            draws.needs.edged = true;
            BatchKind::QuadEdges
        } else {
            draws.needs.plain = true;
            BatchKind::QuadGroup
        };
        let local = build.local(ClipState { scissor, ..clip });
        build.plan.push(kind, 1, local);
        let ink = Some(scissor.pixel_box());
        build.note_ink(ink);
        ink
    }

    /// Các pipeline `samples` mẫu lớp cần, buffer bản ghi camera và bind group của lớp. `None` khi lớp không vẽ nhóm nào: không tạo gì.
    pub(super) fn prepare_quads(
        &mut self,
        draws: &QuadDraws,
        samples: u32,
    ) -> Option<wgpu::BindGroup> {
        if draws.groups.is_empty() {
            return None;
        }
        self.timed(
            |work| &mut work.upload_ns,
            |gpu| {
                let device = &gpu.core.device;
                let layout = gpu.quads.ensure_pipelines(device, samples, draws.needs);
                gpu.acct
                    .buffers_created
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let usage = wgpu::BufferUsages::UNIFORM;
                let buffer = filled_buffer(device, "quad cameras", &[&draws.records], usage);
                Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("quad cameras"),
                    layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &buffer,
                            offset: 0,
                            size: wgpu::BufferSize::new(CAMERA_BYTES),
                        }),
                    }],
                }))
            },
        )
    }

    /// Vẽ lệnh thứ `index` của lớp; pipeline đã đặt.
    pub(super) fn draw_quads(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        cameras: &wgpu::BindGroup,
        draws: &QuadDraws,
        index: u32,
    ) {
        let group = draws
            .groups
            .get(index as usize)
            .and_then(|&group| self.quads.drawable(group));
        // Tay cầm đã kiểm lúc dựng; chỉ mất device giữa chừng mới không còn nhóm.
        if let Some(group) = group {
            pass.set_bind_group(0, cameras, &[index * CAMERA_STRIDE as u32]);
            group.draw(pass);
        }
    }
}
