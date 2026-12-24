//! Test của kho lưới. Phần chạm GPU dùng adapter phần mềm; nội dung buffer được kiểm qua ảnh của pass 3D.

use std::sync::Arc;

use super::*;
use crate::graphics::scene3d::tests::cube;

/// Byte của `cube`: 24 đỉnh × 24 byte và 36 chỉ số × 4 byte.
const CUBE_BYTES: u64 = 24 * 24 + 36 * 4;

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    health: Arc<GpuHealth>,
    store: MeshStore,
}

impl Rig {
    fn new() -> Option<Self> {
        Self::with_limits(wgpu::Limits::default())
    }

    fn with_limits(limits: wgpu::Limits) -> Option<Self> {
        let (device, queue) = crate::gpu::format_tests::software_device_with(limits)?;
        let health = Arc::new(GpuHealth::default());
        let store = MeshStore::new(&device, Arc::clone(&health));
        Some(Self {
            device,
            queue,
            health,
            store,
        })
    }

    fn create(&mut self, budget: u64, mesh: &MeshData) -> Result<MeshHandle, Error> {
        let budget = ResourceBudget::default().with_max_gpu_bytes(budget);
        self.store.create(&self.device, &self.queue, budget, mesh)
    }
}

#[test]
fn chunks_cover_every_byte_in_order() {
    // Hai khối đầy và một phần khối; số từ chia hết cho cỡ khối thì không có khối rỗng ở cuối.
    let per_chunk = UPLOAD_CHUNK / 4;
    for count in [0, 1, per_chunk, 2 * per_chunk, 2 * per_chunk + 3] {
        let mut all = Vec::new();
        let mut sizes = Vec::new();
        for_each_chunk((0..count as u32).map(u32::to_le_bytes), |at, bytes| {
            assert_eq!(at, all.len() as u64);
            all.extend_from_slice(bytes);
            sizes.push(bytes.len());
        });
        let expected: Vec<u8> = (0..count as u32).flat_map(u32::to_le_bytes).collect();
        assert!(all == expected, "{count} từ");
        assert_eq!(sizes.len(), count.div_ceil(per_chunk), "{count} từ");
    }
}

#[test]
fn vertices_interleave_position_and_normal() {
    let mesh = MeshData::new(
        vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 10.0]],
        vec![[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
        vec![2, 0, 1],
    )
    .unwrap();
    let floats: Vec<f32> = vertex_words(&mesh).map(f32::from_le_bytes).collect();
    #[rustfmt::skip]
    assert_eq!(floats, [
        1.0, 2.0, 3.0, 0.0, 0.0, 1.0,
        4.0, 5.0, 6.0, 0.0, 1.0, 0.0,
        7.0, 8.0, 10.0, 1.0, 0.0, 0.0,
    ]);
    let indices: Vec<u32> = index_words(&mesh).map(u32::from_le_bytes).collect();
    assert_eq!(indices, [2, 0, 1]);
}

#[test]
fn a_mesh_is_counted_from_creation_until_the_gpu_is_done_with_it() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    let mesh = rig.create(1 << 20, &cube(1.0)).unwrap();
    assert_eq!(rig.store.bytes(), CUBE_BYTES);
    assert_eq!(rig.store.status(mesh).unwrap(), MeshStatus::Ready);
    let gpu = rig.store.drawable(mesh).expect("vẽ được");
    assert_eq!(gpu.index_count(), 36);
    assert_eq!((gpu.vertices().size(), gpu.indices().size()), (576, 144));

    rig.store.destroy(mesh).unwrap();
    // Tay cầm chết ngay, byte còn trong sổ tới khi GPU xong submit kế tiếp.
    assert!(rig.store.drawable(mesh).is_none());
    assert!(matches!(
        rig.store.destroy(mesh),
        Err(Error::InvalidHandle(_))
    ));
    assert_eq!(rig.store.bytes(), CUBE_BYTES);
    rig.store.drain_progress();
    assert_eq!(rig.store.bytes(), CUBE_BYTES);

    rig.queue.submit([]);
    rig.store.note_submit(&rig.queue);
    rig.device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    rig.store.drain_progress();
    assert_eq!(rig.store.bytes(), 0);
}

#[test]
fn a_handle_of_another_store_is_refused() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    let mesh = rig.create(1 << 20, &cube(1.0)).unwrap();
    let mut other = MeshStore::new(&rig.device, Arc::clone(&rig.health));
    other
        .create(
            &rig.device,
            &rig.queue,
            ResourceBudget::default(),
            &cube(1.0),
        )
        .unwrap();
    assert!(matches!(other.status(mesh), Err(Error::InvalidHandle(_))));
    assert!(other.drawable(mesh).is_none());
    assert!(matches!(other.destroy(mesh), Err(Error::InvalidHandle(_))));
    assert_eq!(other.bytes(), CUBE_BYTES);
}

#[test]
fn the_budget_is_a_hard_limit_and_a_refusal_changes_nothing() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    assert!(matches!(
        rig.create(CUBE_BYTES - 1, &cube(1.0)),
        Err(Error::Budget(_))
    ));
    assert_eq!(rig.store.bytes(), 0);
    let first = rig.create(CUBE_BYTES, &cube(1.0)).unwrap();
    assert!(matches!(
        rig.create(2 * CUBE_BYTES - 1, &cube(1.0)),
        Err(Error::Budget(_))
    ));
    assert_eq!(rig.store.bytes(), CUBE_BYTES);
    assert_eq!(rig.store.status(first).unwrap(), MeshStatus::Ready);
}

#[test]
fn replacing_a_mesh_in_a_full_budget_waits_for_the_old_bytes() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    let old = rig.create(CUBE_BYTES, &cube(1.0)).unwrap();
    rig.store.destroy(old).unwrap();
    let new = rig.create(CUBE_BYTES, &cube(2.0)).unwrap();
    assert_eq!(rig.store.bytes(), CUBE_BYTES);
    assert_eq!(rig.store.status(new).unwrap(), MeshStatus::Ready);
}

#[test]
fn a_mesh_waiting_for_the_gpu_result_is_still_drawable() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    let mesh = rig.create(1 << 20, &cube(1.0)).unwrap();
    // Native không tự tới trạng thái này; web sẽ tới (WP-3D mục 9, S3).
    rig.store.table.get_mut(mesh.raw()).unwrap().status = MeshStatus::Pending;
    assert_eq!(rig.store.status(mesh).unwrap(), MeshStatus::Pending);
    assert!(rig.store.drawable(mesh).is_some());
}

/// Lưới có buffer đỉnh lớn hơn `limit` byte.
fn larger_than(limit: u64) -> MeshData {
    let count = usize::try_from(limit / VERTEX_BYTES).unwrap() + 1;
    let positions = (0..count).map(|i| [i as f32, 0.0, 0.0]).collect();
    MeshData::new(positions, vec![[0.0, 0.0, 1.0]; count], vec![0, 1, 2]).unwrap()
}

#[test]
fn a_buffer_over_the_device_limit_is_refused_before_the_gpu_sees_it() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    rig.store.max_buffer = 24 * 24;
    rig.create(1 << 20, &cube(1.0)).unwrap();
    assert!(matches!(
        rig.create(1 << 20, &larger_than(24 * 24)),
        Err(Error::Budget(_))
    ));
    assert_eq!(rig.store.bytes(), CUBE_BYTES);
}

#[test]
fn a_gpu_failure_is_a_status_and_the_mesh_is_not_drawn() {
    let _gpu = crate::gpu::test_gpu();
    let limit = 1 << 16;
    let limits = wgpu::Limits {
        max_buffer_size: limit,
        ..Default::default()
    };
    let Some(mut rig) = Rig::with_limits(limits) else {
        return;
    };
    // Kho tin nhầm giới hạn, nên chính device từ chối buffer: lỗi validation thật.
    rig.store.max_buffer = u64::MAX;
    let mesh = larger_than(limit);
    let bytes = mesh.gpu_bytes();
    let handle = rig.create(1 << 30, &mesh).unwrap();
    assert_eq!(
        rig.store.status(handle).unwrap(),
        MeshStatus::Failed(MeshFailure::Validation)
    );
    assert!(rig.store.drawable(handle).is_none());
    // Lưới hỏng vẫn thuộc ứng dụng tới khi huỷ.
    assert_eq!(rig.store.bytes(), bytes);
    rig.store.destroy(handle).unwrap();
}

#[test]
fn a_lost_device_ends_every_mesh_but_destroy_still_works() {
    let _gpu = crate::gpu::test_gpu();
    let Some(mut rig) = Rig::new() else { return };
    let mesh = rig.create(1 << 20, &cube(1.0)).unwrap();
    rig.health.record_lost("test");
    assert!(matches!(rig.store.status(mesh), Err(Error::DeviceLost(_))));
    assert!(rig.store.drawable(mesh).is_none());
    assert!(matches!(
        rig.create(1 << 20, &cube(1.0)),
        Err(Error::DeviceLost(_))
    ));
    rig.store.destroy(mesh).unwrap();
    assert_eq!(rig.store.bytes(), 0);
}
