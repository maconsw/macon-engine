//! Kho lưới 3D của ứng dụng (ADR 0020 QĐ-4): buffer đỉnh và buffer chỉ số sống qua khung, byte qua sổ `ResourceLedger` của
//! chính kho (`ResourceKind::AppMesh`). Cùng hợp đồng với kho texture (`textures`), trừ các điểm sau:
//!
//! - Lưới bất biến: không có cập nhật, không có hàng báo cáo; chỉ huỷ mới sinh damage. Trạng thái chỉ để đọc.
//! - Kết quả GPU của lần tạo biết ngay trong lời gọi (error scope đồng bộ), nên kho chưa bao giờ đặt
//!   `MeshStatus::Pending` trên native. Web không đọc được scope đồng bộ nên lưới ở đó là `Pending` mãi (mới biên dịch, chưa chạy).
//! - Dữ liệu ghi theo khối [`UPLOAD_CHUNK`], nên byte CPU tạm không tăng theo cỡ lưới.
//!
//! Một kho nằm trong `Gpu` (`Gpu::create_mesh`), dùng chung ngân sách với texture và khung.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::error::Error;
use crate::graphics::scene3d::{
    INDEX_BYTES, MeshData, MeshFailure, MeshHandle, MeshStatus, VERTEX_BYTES,
};
use crate::resource::ledger::{
    NoPins, ReserveRequest, ResourceId, ResourceKind, ResourceLedger, Retention,
};
use crate::resource::table::{ResourceTable, next_renderer_id};
use crate::resource::{Demand, GpuHealth, ResourceBudget};

use super::admit::Item;
use super::context::Gpu;
use super::scope::with_frame_scopes;
use super::textures::{SubmitMarks, lost, make_room_for_upload, poll_checked, wait_idle};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod window_tests;

/// Cỡ một lần ghi vào hàng đợi, cũng là byte CPU tạm tối đa của một lần tạo. Chia hết cho 4 (`COPY_BUFFER_ALIGNMENT`).
const UPLOAD_CHUNK: usize = 1 << 20;

/// Phần GPU của một lưới.
pub(super) struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

impl GpuMesh {
    fn make(device: &wgpu::Device, queue: &wgpu::Queue, mesh: &MeshData) -> Self {
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let (vertex_bytes, index_bytes) = buffer_bytes(mesh);
        let vertices = buffer("mesh vertices", vertex_bytes, wgpu::BufferUsages::VERTEX);
        let indices = buffer("mesh indices", index_bytes, wgpu::BufferUsages::INDEX);
        for_each_chunk(vertex_words(mesh), |at, bytes| {
            queue.write_buffer(&vertices, at, bytes);
        });
        for_each_chunk(index_words(mesh), |at, bytes| {
            queue.write_buffer(&indices, at, bytes);
        });
        Self {
            vertices,
            indices,
            // `MeshData` chặn 2²² tam giác, nên số chỉ số vừa `u32`.
            count: 3 * mesh.triangles().len() as u32,
        }
    }

    /// Buffer đỉnh: vị trí `f32×3`, pháp tuyến `f32×3`.
    pub(super) fn vertices(&self) -> &wgpu::Buffer {
        &self.vertices
    }

    /// Buffer chỉ số `u32`.
    pub(super) fn indices(&self) -> &wgpu::Buffer {
        &self.indices
    }

    pub(super) fn index_count(&self) -> u32 {
        self.count
    }
}

struct MeshEntry {
    gpu: GpuMesh,
    id: ResourceId,
    status: MeshStatus,
}

/// Kho lưới của một bộ vẽ.
pub(super) struct MeshStore {
    table: ResourceTable<MeshEntry>,
    ledger: ResourceLedger,
    health: Arc<GpuHealth>,
    /// Đã báo mất device cho sổ.
    lost_noted: bool,
    marks: SubmitMarks,
    /// `max_buffer_size` của device.
    max_buffer: u64,
    /// Bản chép của `ledger.used()`. Mọi hàm đổi sổ kết thúc bằng [`settle`](Self::settle).
    held: u64,
}

impl MeshStore {
    /// Kho rỗng của `device`, theo dõi `health` của nó.
    pub(super) fn new(device: &wgpu::Device, health: Arc<GpuHealth>) -> Self {
        Self {
            table: ResourceTable::new(next_renderer_id()),
            ledger: ResourceLedger::new(ResourceBudget::default()),
            health,
            lost_noted: false,
            marks: SubmitMarks::default(),
            max_buffer: device.limits().max_buffer_size,
            held: 0,
        }
    }

    /// Byte GPU: lưới còn sống và lưới đã huỷ mà GPU có thể chưa xong.
    ///
    /// Mỗi hình của khung 2D xin chỗ một lần và đọc số này, nên ở đây chỉ đọc một trường, không khoá sổ.
    #[inline]
    pub(super) fn bytes(&self) -> u64 {
        debug_assert_eq!(
            self.held,
            self.ledger.used(),
            "quên `settle` sau khi đổi sổ"
        );
        self.held
    }

    /// Sổ vừa đổi: chép lại tổng byte cho [`bytes`](Self::bytes).
    fn settle(&mut self) {
        self.held = self.ledger.used();
    }

    /// Tạo lưới. `budget`: phần ngân sách của bộ vẽ chưa dùng bởi tài nguyên khác. Lỗi CPU (ngân sách, giới hạn buffer,
    /// mất device) trả `Err` và không đổi gì, trừ byte chờ mà GPU đã xong được trả về sổ; lỗi GPU thành
    /// [`MeshStatus::Failed`].
    ///
    /// Thiếu chỗ thì hỏi tiến độ GPU không chờ; vẫn thiếu mà byte của lưới đã huỷ bù đủ thì chờ GPU một lần, có hạn.
    pub(super) fn create(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        budget: ResourceBudget,
        mesh: &MeshData,
    ) -> Result<MeshHandle, Error> {
        self.check_health()?;
        self.ledger.set_budget(budget);
        self.ledger.apply_budget();
        let largest = largest_buffer(mesh);
        if largest > self.max_buffer {
            return Err(Error::Budget(format!(
                "a mesh buffer of {largest} bytes exceeds the device limit of {} bytes",
                self.max_buffer
            )));
        }
        let bytes = mesh.gpu_bytes();
        if self.marks.over_cap(bytes) || !self.fits(self.ledger.used(), bytes) {
            self.poll_progress(device);
            self.check_health()?;
        }
        let pending = self.ledger.pending_release();
        if pending > 0
            && !self.fits(self.ledger.used(), bytes)
            && self.fits(self.ledger.used() - pending, bytes)
        {
            wait_idle(device, queue, &self.health)?;
            self.gpu_idle();
        }
        let made = self.try_create(device, queue, mesh);
        self.settle();
        made
    }

    /// Hỏi GPU mà không chờ, rồi [`drain_progress`](Self::drain_progress). Không còn byte chờ thì không `poll`.
    pub(super) fn poll_progress(&mut self, device: &wgpu::Device) {
        if !self.health.is_lost() && self.marks.waiting(&self.ledger) {
            // Lỗi duy nhất đáng kể là mất device; `drain_progress` đọc nó ngay sau đây.
            let _ = poll_checked(device, &self.health, wgpu::PollType::Poll);
        }
        self.drain_progress();
    }

    /// Chỗ GPU có giúp được `mesh` không: mọi buffer vừa giới hạn của device và CPU tạm vừa `max_cpu`.
    pub(super) fn helped_by_gpu_room(&self, mesh: &MeshData, max_cpu: u64) -> bool {
        largest_buffer(mesh) <= self.max_buffer && upload_scratch(mesh) <= max_cpu
    }

    /// `bytes` byte nữa có vừa ngân sách của sổ khi đang dùng `used` không.
    fn fits(&self, used: u64, bytes: u64) -> bool {
        used.checked_add(bytes)
            .is_some_and(|total| total <= self.ledger.budget().max_gpu_bytes)
    }

    fn try_create(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mesh: &MeshData,
    ) -> Result<MeshHandle, Error> {
        let bytes = mesh.gpu_bytes();
        // Mọi bước có thể lỗi đứng trước khi có buffer: ô trong bảng, byte trong sổ, chỗ cho upload.
        let slot = self
            .table
            .reserve_guarded()
            .map_err(|_| Error::Budget("too many meshes".into()))?;
        let kind = ResourceKind::AppMesh;
        let request = ReserveRequest::new(kind, Retention::Explicit, bytes)
            .with_cpu_scratch(upload_scratch(mesh));
        let grant = self
            .ledger
            .try_reserve(request, &NoPins)
            .map_err(|refusal| refusal.to_error(kind, bytes))?;
        if make_room_for_upload(device, queue, &self.health, &self.marks, bytes)? {
            let mark = self.marks.issue();
            self.marks.finish(mark, &mut self.ledger);
        }
        let (gpu, errors) = with_frame_scopes(device, || GpuMesh::make(device, queue, mesh));
        let held = grant.object_created();
        self.marks.add_upload(bytes);
        let status = if errors.out_of_memory {
            MeshStatus::Failed(MeshFailure::OutOfMemory)
        } else if errors.validation.is_some() {
            MeshStatus::Failed(MeshFailure::Validation)
        } else if cfg!(target_arch = "wasm32") {
            MeshStatus::Pending
        } else {
            MeshStatus::Ready
        };
        Ok(MeshHandle::from_raw(slot.insert(MeshEntry {
            gpu,
            id: held.commit(),
            status,
        })))
    }

    /// Trạng thái của `mesh`; mất device ⇒ `Error::DeviceLost`, kể cả với tay cầm chết (như texture).
    pub(super) fn status(&self, mesh: MeshHandle) -> Result<MeshStatus, Error> {
        if let Some(message) = self.health.lost_message() {
            return Err(lost(&message));
        }
        Ok(self.table.get(mesh.raw())?.status)
    }

    /// Buffer của `mesh` nếu vẽ được: tay cầm sống, của kho này, GPU không từ chối, device còn.
    /// Lưới `Pending` vẫn vẽ được (WP-3D mục 9, S3).
    pub(super) fn drawable(&self, mesh: MeshHandle) -> Option<&GpuMesh> {
        if self.health.is_lost() {
            return None;
        }
        let entry = self.table.get(mesh.raw()).ok()?;
        match entry.status {
            MeshStatus::Pending | MeshStatus::Ready => Some(&entry.gpu),
            MeshStatus::Failed(_) => None,
        }
    }

    /// Huỷ `mesh` ở mọi trạng thái, kể cả sau mất device. Tay cầm chết ngay; byte về sổ khi GPU xong submit kế tiếp, hoặc
    /// ngay nếu device đã mất.
    pub(super) fn destroy(&mut self, mesh: MeshHandle) -> Result<(), Error> {
        let id = self.table.get(mesh.raw())?.id;
        let ticket = self.ledger.begin_release(id, self.marks.next())?;
        drop(self.table.remove(mesh.raw())?);
        self.ledger
            .confirm_released(ticket)
            .map_err(|rejected| rejected.error)?;
        if self.health.is_lost() {
            self.note_lost();
            self.ledger.maintain();
        }
        self.settle();
        Ok(())
    }

    /// Khung vừa được submit: cấp mốc, và nếu còn byte chờ thì để GPU báo mốc khi xong.
    pub(super) fn note_submit(&mut self, queue: &wgpu::Queue) {
        let mark = self.marks.issue();
        if self.health.is_lost() || !self.marks.waiting(&self.ledger) {
            return;
        }
        let cell = self.marks.cell();
        queue.on_submitted_work_done(move || {
            cell.fetch_max(mark, Ordering::Release);
        });
    }

    /// Byte của lưới đã huỷ mà GPU có thể chưa xong.
    pub(super) fn pending_release(&self) -> u64 {
        self.ledger.pending_release()
    }

    /// Khung bị bỏ trước submit vì ngân sách: còn byte chờ thì gửi một submit rỗng để chúng có mốc, rồi rút tiến độ. Không
    /// chờ, không `poll` (như `TextureStore::submit_release`, issue #276, #281).
    pub(super) fn submit_release(&mut self, queue: &wgpu::Queue) {
        if self.health.is_lost() || self.pending_release() == 0 {
            return;
        }
        queue.submit([]);
        self.note_submit(queue);
        self.drain_progress();
    }

    /// Trả về sổ mọi byte mà GPU đã báo xong. Không gọi wgpu.
    pub(super) fn drain_progress(&mut self) {
        if self.health.is_lost() {
            self.note_lost();
        } else {
            self.marks.drain(&mut self.ledger);
            // Rút tiến độ chỉ trả byte: sổ rỗng thì vẫn rỗng, và khung không có lưới khỏi khoá sổ thêm lần nữa.
            if self.held > 0 {
                self.settle();
            }
        }
    }

    /// Bộ vẽ vừa submit rồi chờ GPU xong: mọi việc trước lần submit đó đã xong.
    pub(super) fn gpu_idle(&mut self) {
        let mark = self.marks.issue();
        self.marks.finish(mark, &mut self.ledger);
        self.settle();
    }

    fn check_health(&mut self) -> Result<(), Error> {
        match self.health.lost_message() {
            None => Ok(()),
            Some(message) => {
                self.note_lost();
                Err(lost(&message))
            }
        }
    }

    fn note_lost(&mut self) {
        if !self.lost_noted {
            self.lost_noted = true;
            self.marks.device_lost();
            self.ledger.device_lost();
            self.settle();
        }
    }
}

impl Gpu {
    /// Tạo lưới (xem [`MeshStore::create`]). Thiếu chỗ thì `R` bị thả trước, như texture; kho nhận phần ngân sách mà
    /// tài nguyên khác của bộ vẽ chưa dùng.
    pub(crate) fn create_mesh(&mut self, mesh: &MeshData) -> Result<MeshHandle, Error> {
        // `false` không chặn ở đây: kho có thể lấy lại byte của lưới đã huỷ rồi vừa.
        let demand = Demand {
            gpu: mesh.gpu_bytes(),
            instance: 0,
        };
        #[cfg(test)]
        assert!(super::lock::holds_gpu_lock(), "tạo lưới ngoài khoá GPU");
        self.admit(Item::AppMesh, 0, demand);
        let max_cpu = self.acct.budget.max_cpu_bytes;
        if self.meshes.helped_by_gpu_room(mesh, max_cpu) {
            self.reclaim_from(Store::Textures, demand.gpu)?;
        }
        let others = self.gpu_bytes_held().saturating_sub(self.meshes.bytes());
        let total = self.acct.budget;
        let room = total.max_gpu_bytes.saturating_sub(others);
        let budget = ResourceBudget::new(room, total.max_cpu_bytes);
        let (device, queue) = (&self.core.device, &self.core.queue);
        self.meshes.create(device, queue, budget, mesh)
    }

    /// Bước trước khi một kho nhận `bytes` byte mới, khi thiếu chỗ mà kho **kia** (`other`) còn byte của tài nguyên đã huỷ:
    /// hỏi tiến độ GPU không chờ; vẫn thiếu mà byte chờ của cả hai kho bù đủ thì chờ GPU, có hạn. Byte chờ của riêng kho
    /// đang nhận đủ bù thì để kho đó tự chờ, nên vì ngân sách mỗi lời gọi chờ nhiều nhất một lần. Không bù đủ thì không
    /// chờ, và kho từ chối như thường. Lỗi: hết hạn chờ, hoặc mất device trong lúc chờ.
    pub(super) fn reclaim_from(&mut self, other: Store, bytes: u64) -> Result<(), Error> {
        let pending = |gpu: &Self| match other {
            Store::Meshes => gpu.meshes.pending_release(),
            Store::Textures => gpu.textures.pending_release(),
        };
        let fits = |gpu: &Self, freed: u64| {
            let held = gpu.gpu_bytes_held().saturating_sub(freed);
            held.saturating_add(bytes) <= gpu.acct.budget.max_gpu_bytes
        };
        if pending(self) == 0 || fits(self, 0) {
            return Ok(());
        }
        self.textures.poll_progress(&self.core.device);
        self.meshes.poll_progress(&self.core.device);
        let total = self.textures.pending_release() + self.meshes.pending_release();
        let own = total - pending(self);
        if own == total || fits(self, own) || !fits(self, total) {
            return Ok(());
        }
        self.textures
            .wait_gpu(&self.core.device, &self.core.queue)?;
        self.meshes.gpu_idle();
        Ok(())
    }

    /// Huỷ lưới (xem [`MeshStore::destroy`]). Ảnh của mọi ô vẽ lưới đó đổi mà danh sách thì không, nên lưới được báo cho damage.
    /// Lưới đang không vẽ được thì không ô nào đổi. Khi lưới có thể đổi trạng thái sau lúc tạo (web), chỗ đổi đó cũng phải báo.
    pub(crate) fn destroy_mesh(&mut self, mesh: MeshHandle) -> Result<(), Error> {
        #[cfg(test)]
        assert!(super::lock::holds_gpu_lock(), "huỷ lưới ngoài khoá GPU");
        let drawn = self.meshes.drawable(mesh).is_some();
        self.meshes.destroy(mesh)?;
        if drawn {
            self.damage.mesh_changed(mesh);
        }
        Ok(())
    }

    /// Đặt trạng thái của một lưới đã tạo, và báo damage như chỗ đổi trạng thái thật phải làm (chỉ test: hiện không mã nào đổi
    /// trạng thái sau lúc tạo).
    #[cfg(test)]
    pub(crate) fn set_mesh_status(&mut self, mesh: MeshHandle, status: MeshStatus) {
        self.meshes.table.get_mut(mesh.raw()).unwrap().status = status;
        self.damage.mesh_changed(mesh);
    }

    /// Trả byte lưới mà GPU đã báo xong (xem [`MeshStore::drain_progress`]).
    pub(crate) fn drain_meshes(&mut self) {
        self.meshes.drain_progress();
    }

    /// Byte GPU mà kho lưới còn giữ, gồm cả lưới đã huỷ mà GPU chưa xong.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn mesh_bytes(&self) -> u64 {
        self.meshes.bytes()
    }

    /// Trạng thái lưới (xem [`MeshStore::status`]).
    pub(crate) fn mesh_status(&self, mesh: MeshHandle) -> Result<MeshStatus, Error> {
        self.meshes.status(mesh)
    }
}

/// Kho tài nguyên của ứng dụng mà [`Gpu::reclaim_from`] lấy lại byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Store {
    Meshes,
    Textures,
}

/// Byte CPU tạm của một lần tạo: một khối [`UPLOAD_CHUNK`], hoặc cả lưới nếu nhỏ hơn.
fn upload_scratch(mesh: &MeshData) -> u64 {
    mesh.gpu_bytes().min(UPLOAD_CHUNK as u64)
}

/// Cỡ của buffer lớn nhất mà lưới cần.
fn largest_buffer(mesh: &MeshData) -> u64 {
    let (vertices, indices) = buffer_bytes(mesh);
    vertices.max(indices)
}

/// Byte của buffer đỉnh và buffer chỉ số.
fn buffer_bytes(mesh: &MeshData) -> (u64, u64) {
    let vertices = mesh.positions().len() as u64 * VERTEX_BYTES;
    (vertices, mesh.triangles().len() as u64 * 3 * INDEX_BYTES)
}

/// Từ 4 byte của buffer đỉnh: vị trí rồi pháp tuyến của từng đỉnh.
fn vertex_words(mesh: &MeshData) -> impl Iterator<Item = [u8; 4]> + '_ {
    let vertices = mesh.positions().iter().zip(mesh.normals());
    vertices.flat_map(|(p, n)| [p[0], p[1], p[2], n[0], n[1], n[2]].map(f32::to_le_bytes))
}

/// Từ 4 byte của buffer chỉ số.
fn index_words(mesh: &MeshData) -> impl Iterator<Item = [u8; 4]> + '_ {
    let indices = mesh.triangles().iter().flatten();
    indices.map(|i| i.to_le_bytes())
}

/// Gom `words` thành khối tối đa [`UPLOAD_CHUNK`] byte và gọi `write(vị trí, khối)` lần lượt.
fn for_each_chunk(words: impl Iterator<Item = [u8; 4]>, mut write: impl FnMut(u64, &[u8])) {
    let mut chunk = Vec::with_capacity(UPLOAD_CHUNK);
    let mut at = 0;
    for word in words {
        chunk.extend_from_slice(&word);
        if chunk.len() == UPLOAD_CHUNK {
            write(at, &chunk);
            at += chunk.len() as u64;
            chunk.clear();
        }
    }
    if !chunk.is_empty() {
        write(at, &chunk);
    }
}
