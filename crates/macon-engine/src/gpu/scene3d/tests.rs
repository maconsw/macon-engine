//! Pass 3D trên adapter phần mềm so với bộ vẽ chuẩn ở CPU. Dung sai: `graphics::scene3d_ref`, phần "So với GPU".

use std::sync::Arc;

use glam::{Mat4, Vec3};

use super::*;
use crate::gpu::meshes::MeshStatus;
use crate::gpu::plan::{PlanEnv, PlanPath};
use crate::gpu::scope::with_frame_scopes;
use crate::gpu::targets::book::TargetUsage;
use crate::gpu::targets::output_format;
use crate::graphics::path_ref::Mode;
use crate::graphics::scene3d::tests::cube;
use crate::graphics::scene3d::{MeshData, MeshHandle};
use crate::graphics::scene3d_ref::tests::{Case, TARGET, cases};
use crate::resource::{GpuHealth, ResourceBudget};
use crate::time::Instant;

mod fit;
mod timing_tests;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const SIZE: (u32, u32) = (TARGET.width, TARGET.height);

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pool: TargetPool,
    meshes: MeshStore,
    pass: ScenePass,
}

/// Kết quả một lần vẽ.
struct Drawn {
    pixels: Vec<[u8; 4]>,
    skipped: u64,
    /// Byte target của pool trong khung.
    target_bytes: u64,
}

impl Rig {
    fn new() -> Option<Self> {
        Self::with_limits(wgpu::Limits::default())
    }

    fn with_limits(limits: wgpu::Limits) -> Option<Self> {
        let (device, queue) = crate::gpu::format_tests::software_device_with(limits)?;
        Some(Self::on(device, queue))
    }

    fn on(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let output = output_format(FORMAT).unwrap();
        Self {
            pool: TargetPool::new(&device, FORMAT, output),
            meshes: MeshStore::new(&device, Arc::new(GpuHealth::default())),
            pass: ScenePass::new(FORMAT),
            device,
            queue,
        }
    }

    fn mesh(&mut self, mesh: &MeshData) -> MeshHandle {
        let budget = ResourceBudget::default();
        self.meshes
            .create(&self.device, &self.queue, budget, mesh)
            .unwrap()
    }

    /// Lập kế hoạch một khung có một ô 3D mà lớp chính đọc, kiểm kế hoạch, vẽ ô đó và đọc ảnh về.
    fn draw(&mut self, samples: u32, clear: [f64; 4], scene: &Scene<'_>) -> Drawn {
        let (drawn, errors) = with_frame_scopes(&self.device.clone(), || {
            self.draw_unscoped(samples, clear, scene)
        });
        assert_eq!(errors, Default::default());
        drawn
    }

    fn draw_unscoped(&mut self, samples: u32, clear: [f64; 4], scene: &Scene<'_>) -> Drawn {
        let mut pins = FramePins::default();
        let mut plan = FramePlan::new();
        self.pool.begin_frame();
        let mut result = TargetDesc::viewport(SIZE, self.pool.output());
        result.usage = result.usage.union(TargetUsage::COPY_SRC);
        let cell = SceneCell {
            result,
            samples,
            clear,
            objects: scene.objects.len(),
        };
        let image = cell
            .plan(&mut plan, &self.device, &mut self.pool, &mut pins)
            .unwrap();
        plan.root(
            PlanPath::Direct,
            LayerIndex(1),
            [0.0; 4],
            vec![image],
            SIZE,
            None,
        );
        plan.validate(&PlanEnv {
            surface: TargetDesc::viewport(SIZE, self.pool.output()),
            scene_valid: false,
            pool: self.pool.book(),
            pins: &pins,
        })
        .expect("kế hoạch hợp lệ");

        let mut encoder = self.device.create_command_encoder(&Default::default());
        let frame = SceneFrame {
            device: &self.device,
            queue: &self.queue,
            pool: &self.pool,
            plan: &plan,
            meshes: &self.meshes,
            timestamps: None,
        };
        self.pass.ensure(&self.device, samples);
        let encoded = self
            .pass
            .encode(&mut encoder, &frame, &plan.passes()[0], scene);
        let skipped = encoded.skipped;
        let TargetRef::Transient(id) = image else {
            panic!("ảnh của ô 3D là target tạm");
        };
        let view = self
            .pool
            .view(plan.transients()[usize::from(id.0)].slot)
            .clone();
        let stride = (SIZE.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene3d readback"),
            size: u64::from(stride * SIZE.1),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            view.texture().as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            view.texture().size(),
        );
        self.queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = sender.send(r);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        receiver.recv().unwrap().unwrap();
        let bytes = buffer.slice(..).get_mapped_range().unwrap();
        let rows = bytes.chunks(stride as usize);
        let pixels = rows
            .flat_map(|row| row[..SIZE.0 as usize * 4].as_chunks::<4>().0.to_vec())
            .collect();
        let target_bytes = self.pool.bytes();
        self.pool.end_frame(Instant::now, pins);
        Drawn {
            pixels,
            skipped,
            target_bytes,
        }
    }
}

fn samples_of(mode: Mode) -> u32 {
    mode.count() as u32
}

fn draw_case(rig: &mut Rig, case: &Case, mode: Mode) -> Drawn {
    let handles: Vec<_> = case.meshes.iter().map(|m| rig.mesh(m)).collect();
    let objects: Vec<_> = case
        .objects
        .iter()
        .map(|&(mesh, model, color)| SceneObject {
            mesh: handles[mesh],
            model,
            color,
        })
        .collect();
    let scene = Scene {
        camera: &case.camera,
        light: &case.light,
        objects: &objects,
    };
    rig.draw(samples_of(mode), case.clear, &scene)
}

#[test]
fn the_gpu_draws_what_the_cpu_reference_draws() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    let mut wrong = Vec::new();
    for case in cases() {
        for mode in Mode::ALL {
            let drawn = draw_case(&mut rig, &case, mode);
            assert_eq!(drawn.skipped, 0);
            let result = case.compare(mode, &drawn.pixels);
            println!(
                "MEASURED scene3d {} {mode:?}: có vật {}, không chắc {}, sai {}",
                case.name,
                result.covered,
                result.uncertain,
                result.failures.len()
            );
            assert!(result.within_gate());
            if let Some(first) = result.failures.first() {
                wrong.push((case.name, mode, result.failures.len(), *first));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Cảnh một màu cho mỗi vật: chỉ có ánh sáng nền.
fn draw_flat(rig: &mut Rig, samples: u32, objects: &[SceneObject]) -> Drawn {
    let camera = Camera::look_at(Vec3::Z * 4.0, Vec3::ZERO, Vec3::Y, 0.8, 0.1, 100.0).unwrap();
    let light = Light {
        to_light: Vec3::Z,
        diffuse: 0.0,
        ambient: 1.0,
    };
    let scene = Scene {
        camera: &camera,
        light: &light,
        objects,
    };
    rig.draw(samples, [0.0; 4], &scene)
}

const RED: [f64; 3] = [1.0, 0.0, 0.0];
const GREEN: [f64; 3] = [0.0, 1.0, 0.0];

#[test]
fn of_two_coincident_objects_the_first_wins_everywhere() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    let mesh = rig.mesh(&cube(1.0));
    let model = Mat4::from_rotation_y(0.5) * Mat4::from_rotation_x(0.3);
    let object = |color| SceneObject { mesh, model, color };
    for samples in [1, 4] {
        for (first, second, channel) in [(RED, GREEN, 0), (GREEN, RED, 1)] {
            let drawn = draw_flat(&mut rig, samples, &[object(first), object(second)]);
            let covered = drawn.pixels.iter().filter(|p| p[3] > 0);
            assert!(covered.clone().count() > 300);
            assert!(
                covered.clone().all(|p| p[1 - channel] == 0),
                "{samples} mẫu"
            );
        }
    }
}

#[test]
fn unusable_objects_are_skipped_and_counted_and_the_rest_is_drawn() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    let mesh = rig.mesh(&cube(1.0));
    let dead = rig.mesh(&cube(1.0));
    rig.meshes.destroy(dead).unwrap();
    let good = SceneObject {
        mesh,
        model: Mat4::IDENTITY,
        color: GREEN,
    };
    let mut projective = Mat4::IDENTITY;
    projective.x_axis.w = 0.1;
    let with = |model| SceneObject {
        model,
        color: RED,
        ..good
    };
    let objects = [
        with(Mat4::from_scale(Vec3::splat(f32::NAN))),
        with(projective),
        // Hữu hạn, nhưng tích với ma trận camera tràn `f32`.
        with(Mat4::from_scale(Vec3::splat(f32::MAX))),
        SceneObject {
            mesh: dead,
            color: RED,
            ..good
        },
        good,
    ];
    let mixed = draw_flat(&mut rig, 4, &objects);
    let alone = draw_flat(&mut rig, 4, &[good]);
    assert_eq!((mixed.skipped, alone.skipped), (4, 0));
    assert!(mixed.pixels == alone.pixels);
    assert!(alone.pixels.contains(&[0, 255, 0, 255]));
}

#[test]
fn an_empty_scene_is_only_the_background() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    for samples in [1, 4] {
        let drawn = draw_flat(&mut rig, samples, &[]);
        assert!(drawn.pixels.iter().all(|p| *p == [0; 4]));
    }
}

#[test]
fn a_cell_costs_the_bytes_of_the_budget_table() {
    // ADR 0020 QĐ-6: 36 byte mỗi pixel ở 4 mẫu, 8 byte ở 1 mẫu.
    let _gpu = crate::gpu::test_gpu();
    for (samples, per_pixel) in [(1, 8), (4, 36)] {
        let Some(mut rig) = Rig::new() else { return };
        let drawn = draw_flat(&mut rig, samples, &[]);
        assert_eq!(
            drawn.target_bytes,
            per_pixel * u64::from(SIZE.0) * u64::from(SIZE.1)
        );
    }
}

#[test]
fn a_cell_that_does_not_fit_the_plan_is_an_error() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    // Ô 4 mẫu cần ba target; kế hoạch chỉ nhận hai.
    let mut plan = FramePlan::limited(Some(2));
    let mut pins = FramePins::default();
    rig.pool.begin_frame();
    let cell = SceneCell {
        result: TargetDesc::viewport(SIZE, rig.pool.output()),
        samples: 4,
        clear: [0.0; 4],
        objects: 0,
    };
    let planned = cell.plan(&mut plan, &rig.device, &mut rig.pool, &mut pins);
    assert_eq!(
        planned,
        Err(SceneTargetError::Declare(DeclareError::TooMany))
    );
    assert!(plan.passes().is_empty());
    rig.pool.end_frame(Instant::now, pins);
}

#[test]
fn a_scene_whose_records_exceed_the_device_buffer_limit_is_refused_before_the_gpu_sees_it() {
    let _gpu = crate::gpu::test_gpu();
    let limits = wgpu::Limits {
        max_buffer_size: 1 << 16,
        ..wgpu::Limits::default()
    };
    let Some(mut rig) = Rig::with_limits(limits) else {
        return;
    };
    // 144 byte mỗi vật: 455 vật là 65.520 byte, 456 vật là 65.664 byte.
    let object = SceneObject {
        mesh: rig.mesh(&cube(1.0)),
        model: Mat4::IDENTITY,
        color: GREEN,
    };
    let full = draw_flat(&mut rig, 1, &[object; 455]);
    assert_eq!(full.skipped, 0);
    assert!(full.pixels.contains(&[0, 255, 0, 255]));

    for objects in [456, usize::MAX] {
        let mut plan = FramePlan::new();
        let mut pins = FramePins::default();
        rig.pool.begin_frame();
        let cell = SceneCell {
            result: TargetDesc::viewport(SIZE, rig.pool.output()),
            samples: 1,
            clear: [0.0; 4],
            objects,
        };
        let planned = cell.plan(&mut plan, &rig.device, &mut rig.pool, &mut pins);
        assert_eq!(planned, Err(SceneTargetError::TooManyObjects));
        // Từ chối trước khi khai gì, nên kế hoạch vẫn dùng được cho phần 2D.
        assert!(plan.transients().is_empty() && plan.passes().is_empty());
        rig.pool.end_frame(Instant::now, pins);
    }
}

/// Lưới phẳng ở đúng trần, 2²² đỉnh và 2²² tam giác, phủ hình vuông [-1, 1]² ở z = 0.
fn largest_mesh() -> MeshData {
    use crate::graphics::scene3d::{MAX_MESH_TRIANGLES, MAX_MESH_VERTICES};
    const SIDE: u32 = 2048;
    let at = |i: u32| i as f32 / (SIDE - 1) as f32 * 2.0 - 1.0;
    let positions: Vec<_> = (0..SIDE * SIDE)
        .map(|i| [at(i % SIDE), at(i / SIDE), 0.0])
        .collect();
    assert_eq!(positions.len(), MAX_MESH_VERTICES);
    let cells = (0..SIDE - 1).flat_map(|y| (0..SIDE - 1).map(move |x| y * SIDE + x));
    let indices: Vec<u32> = cells
        .flat_map(|a| [a, a + 1, a + SIDE + 1, a, a + SIDE + 1, a + SIDE])
        .take(3 * MAX_MESH_TRIANGLES)
        .collect();
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    let mesh = MeshData::new(positions, normals, indices).unwrap();
    assert_eq!(mesh.triangles().len(), MAX_MESH_TRIANGLES);
    mesh
}

/// Lưới ở đúng trần (ADR 0020 QĐ-4): tạo được trên device giới hạn mặc định và vẽ được. Chạy tay: tốn khoảng 0,5 GB RAM.
#[test]
#[ignore = "lưới 144 MiB"]
fn the_largest_mesh_can_be_created_and_drawn() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    let mesh = largest_mesh();
    let handle = rig.mesh(&mesh);
    assert_eq!(rig.meshes.status(handle).unwrap(), MeshStatus::Ready);
    assert_eq!(rig.meshes.bytes(), 144 << 20);
    let object = SceneObject {
        mesh: handle,
        model: Mat4::IDENTITY,
        color: RED,
    };
    let drawn = draw_flat(&mut rig, 4, &[object]);
    let covered = drawn.pixels.iter().filter(|p| p[0] == 255).count();
    println!("MEASURED scene3d lưới ở trần: {covered} pixel");
    assert!(covered > 300);
}
