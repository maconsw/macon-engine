//! Kho nhóm tứ giác của ứng dụng (ADR 0023): hai buffer mỗi nhóm (hình học, màu) sống qua khung, byte qua sổ
//! `ResourceLedger` của chính kho, cùng vòng đời với kho lưới 3D (`meshes`). Khác kho lưới: nhóm sửa được từng đoạn, và lỗi
//! GPU lúc tạo hay ghi là lỗi của chính lời gọi (trên web nó tới sau, ở khung kế tiếp; xem `scope`).
//!
//! Tệp cũng giữ pipeline của nhóm ([`QuadState`]), tạo lười. Dựng và ghi lệnh vẽ: `draw/quads.rs`.

use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::error::Error;
use crate::geometry::Color;
use crate::graphics::quads::{Quad, QuadEdges, QuadGroupHandle};
use crate::graphics::texture::TextureHandle;
use crate::resource::ledger::{
    NoPins, ReserveRequest, ResourceId, ResourceKind, ResourceLedger, Retention,
};
use crate::resource::table::{ResourceTable, next_renderer_id};
use crate::resource::{Demand, GpuHealth, ResourceBudget};

use super::admit::Item;
use super::context::Gpu;
use super::instance::write_floats;
use super::pipeline::{BLEND, PerSamples, fragment_source, multisample, pipeline_layout};
use super::reclaim::Store;
use super::scope::{ScopeErrors, with_frame_scopes};
use super::textures::{SubmitMarks, lost, make_room_for_upload, poll_checked, wait_idle};
use super::web;

/// Byte hình học mỗi tứ giác: tâm, nửa cỡ, cos và sin (sáu `f32`).
pub(super) const GEOMETRY_BYTES: u64 = 24;
/// Byte màu mỗi tứ giác: RGBA8 sRGB, alpha thẳng.
pub(super) const COLOR_BYTES: u64 = 4;
/// Byte cạnh mỗi tứ giác, chỉ ở nhóm đã dùng `set_quad_edges`: một `u32` ([`QuadEdges::hidden_bits`]). WebGPU đòi bước của buffer
/// đỉnh chia hết cho 4.
const EDGE_BYTES: u64 = 4;
/// Số tứ giác của một lần ghi, để bộ đệm CPU không tăng theo cỡ nhóm.
const CHUNK: usize = 1 << 14;

/// Buffer GPU của một nhóm.
#[derive(Debug)]
pub(super) struct QuadGroup {
    geometry: wgpu::Buffer,
    colors: wgpu::Buffer,
    /// Cạnh bị tắt viền; `None`: chưa ai đặt, mọi hình đủ bốn cạnh.
    edges: Option<wgpu::Buffer>,
    count: u32,
    /// Gốc (đơn vị bản đồ) mà tâm các tứ giác lưu so với nó; không đổi suốt đời nhóm.
    origin: [f64; 2],
}

impl QuadGroup {
    fn new(device: &wgpu::Device, count: u32, origin: [f64; 2]) -> Self {
        let buffer = |label, bytes| instance_buffer(device, label, count, bytes);
        Self {
            geometry: buffer("quad group geometry", GEOMETRY_BYTES),
            colors: buffer("quad group colors", COLOR_BYTES),
            edges: None,
            count,
            origin,
        }
    }

    /// Gốc của nhóm.
    pub(super) fn origin(&self) -> [f64; 2] {
        self.origin
    }

    /// Có hình nào từng được đặt cạnh không.
    pub(super) fn has_edges(&self) -> bool {
        self.edges.is_some()
    }

    /// Buffer hình học, buffer màu và buffer cạnh nếu có (chỉ test).
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(super) fn buffers(&self) -> (&wgpu::Buffer, &wgpu::Buffer, Option<&wgpu::Buffer>) {
        (&self.geometry, &self.colors, self.edges.as_ref())
    }

    /// Vẽ cả nhóm; pipeline và nhóm bind đã đặt.
    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.geometry.slice(..));
        pass.set_vertex_buffer(1, self.colors.slice(..));
        if let Some(edges) = &self.edges {
            pass.set_vertex_buffer(2, edges.slice(..));
        }
        pass.draw(0..6, 0..self.count);
    }

    fn write_geometry(&self, queue: &wgpu::Queue, first: usize, quads: &[Quad]) {
        let mut bytes = Vec::with_capacity(quads.len().min(CHUNK) * GEOMETRY_BYTES as usize);
        for (k, chunk) in quads.chunks(CHUNK).enumerate() {
            bytes.clear();
            for quad in chunk {
                write_floats(&geometry(quad, self.origin), &mut bytes);
            }
            let at = (first + k * CHUNK) as u64 * GEOMETRY_BYTES;
            queue.write_buffer(&self.geometry, at, &bytes);
        }
    }

    fn write_colors(
        &self,
        queue: &wgpu::Queue,
        first: usize,
        colors: impl ExactSizeIterator<Item = Color>,
    ) {
        write_words(first, colors.map(color_bytes), |at, bytes| {
            queue.write_buffer(&self.colors, at, bytes);
        });
    }

    /// Không làm gì khi nhóm chưa có buffer cạnh.
    fn write_edges(&self, queue: &wgpu::Queue, first: usize, edges: &[QuadEdges]) {
        if let Some(buffer) = &self.edges {
            let bits = edges.iter().map(|edges| edges.hidden_bits().to_le_bytes());
            write_words(first, bits, |at, bytes| {
                queue.write_buffer(buffer, at, bytes);
            });
        }
    }
}

/// Byte mỗi tứ giác của buffer màu và của buffer cạnh.
const WORD_BYTES: u64 = 4;
const _: () = assert!(COLOR_BYTES == WORD_BYTES && EDGE_BYTES == WORD_BYTES);

/// Đưa bốn byte mỗi tứ giác (màu hay cạnh) cho `write` theo từng khối tối đa [`CHUNK`] tứ giác, kèm chỗ của khối trong
/// buffer; phần tử đầu tiên là của tứ giác `first`.
fn write_words(
    first: usize,
    mut words: impl ExactSizeIterator<Item = [u8; 4]>,
    mut write: impl FnMut(u64, &[u8]),
) {
    let count = words.len();
    let mut bytes = Vec::with_capacity(count.min(CHUNK) * WORD_BYTES as usize);
    for start in (0..count).step_by(CHUNK) {
        bytes.clear();
        bytes.extend(words.by_ref().take(CHUNK).flatten());
        write((first + start) as u64 * WORD_BYTES, &bytes);
    }
}

/// Buffer `bytes` byte cho mỗi trong `count` tứ giác, ban đầu toàn số 0.
fn instance_buffer(device: &wgpu::Device, label: &str, count: u32, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: u64::from(count) * bytes,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Drop for QuadGroup {
    fn drop(&mut self) {
        web::free_buffer(&self.geometry);
        web::free_buffer(&self.colors);
        if let Some(edges) = &self.edges {
            web::free_buffer(edges);
        }
    }
}

/// Instance hình học của `quad` so với `origin`.
fn geometry(quad: &Quad, origin: [f64; 2]) -> [f32; 6] {
    let (sin, cos) = quad.rotation.sin_cos();
    [
        (quad.center[0] - origin[0]) as f32,
        (quad.center[1] - origin[1]) as f32,
        quad.size[0] / 2.0,
        quad.size[1] / 2.0,
        cos,
        sin,
    ]
}

/// Bốn kênh 8 bit; ngoài `[0, 1]` thì kẹp, NaN thành 0.
pub(super) fn color_bytes(color: Color) -> [u8; 4] {
    [color.r, color.g, color.b, color.a].map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Mọi tứ giác lưu được so với `origin`: số hữu hạn (kể cả sau khi đổi sang `f32`), cỡ không âm.
fn check(quads: &[Quad], origin: [f64; 2]) -> Result<(), Error> {
    let bad = quads.iter().position(|quad| {
        !quad.rotation.is_finite()
            || !geometry(quad, origin).iter().all(|v| v.is_finite())
            || quad.size.iter().any(|&s| s < 0.0)
    });
    match bad {
        None => Ok(()),
        Some(i) => Err(Error::InvalidSize(format!(
            "quad {i} needs finite numbers and a size that is not negative: {:?}",
            quads[i]
        ))),
    }
}

/// Tâm hộp bao của các tâm.
fn middle_of(quads: &[Quad]) -> [f64; 2] {
    [0, 1].map(|axis| {
        let (low, high) = quads
            .iter()
            .map(|quad| quad.center[axis])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), c| {
                (low.min(c), high.max(c))
            });
        low / 2.0 + high / 2.0
    })
}

/// Lỗi GPU của một lời gọi thành `Error`.
fn gpu_result(errors: ScopeErrors) -> Result<(), Error> {
    if errors.out_of_memory {
        return Err(Error::Budget("GPU out of memory for a quad group".into()));
    }
    match errors.validation {
        Some(message) => Err(Error::Device(format!("GPU validation error: {message}"))),
        None => Ok(()),
    }
}

/// Khoá damage của `group` trong bản ghi ảnh của `DamageTracker`: mỗi kho có id riêng nên tay cầm thô không trùng texture.
pub(super) fn damage_key(group: QuadGroupHandle) -> TextureHandle {
    TextureHandle::from_raw(group.raw())
}

#[derive(Debug)]
struct Entry {
    group: QuadGroup,
    id: ResourceId,
    /// Mục của buffer cạnh trong sổ.
    edges_id: Option<ResourceId>,
}

/// Các nhóm của một bộ vẽ và pipeline vẽ chúng.
pub(crate) struct QuadState {
    table: ResourceTable<Entry>,
    ledger: ResourceLedger,
    health: Arc<GpuHealth>,
    /// Đã báo mất device cho sổ và mốc submit.
    lost_noted: bool,
    marks: SubmitMarks,
    /// `max_buffer_size` của device.
    max_buffer: u64,
    format: wgpu::TextureFormat,
    layout: Option<wgpu::BindGroupLayout>,
    pipelines: PerSamples<wgpu::RenderPipeline>,
    /// Pipeline của nhóm có cạnh riêng.
    edge_pipelines: PerSamples<wgpu::RenderPipeline>,
    /// Tổng byte đã ghi vào buffer của các nhóm.
    #[cfg(test)]
    pub(super) uploaded: u64,
}

impl QuadState {
    /// Kho rỗng của `device`, theo dõi `health` của nó; `format` là định dạng đích của bộ vẽ.
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        health: Arc<GpuHealth>,
    ) -> Self {
        Self {
            table: ResourceTable::new(next_renderer_id()),
            ledger: ResourceLedger::new(ResourceBudget::default()),
            health,
            lost_noted: false,
            marks: SubmitMarks::default(),
            max_buffer: device.limits().max_buffer_size,
            format,
            layout: None,
            pipelines: PerSamples::default(),
            edge_pipelines: PerSamples::default(),
            #[cfg(test)]
            uploaded: 0,
        }
    }

    /// Byte GPU kho đang giữ, kể cả nhóm đã huỷ mà GPU có thể chưa xong.
    pub(super) fn bytes(&self) -> u64 {
        self.ledger.used()
    }

    /// Byte của nhóm đã huỷ mà GPU có thể chưa xong.
    pub(super) fn pending_release(&self) -> u64 {
        self.ledger.pending_release()
    }

    /// Chỗ GPU có giúp được `quads` không: số liệu hợp lệ, buffer vừa giới hạn của device và CPU tạm vừa `max_cpu`.
    fn helped_by_gpu_room(&self, quads: &[Quad], max_cpu: u64) -> bool {
        !quads.is_empty()
            && quads.len() as u64 * GEOMETRY_BYTES <= self.max_buffer
            && upload_scratch(quads.len()) <= max_cpu
            && check(quads, middle_of(quads)).is_ok()
    }

    /// Tạo nhóm. `budget`: phần ngân sách của bộ vẽ chưa dùng bởi tài nguyên khác. Lỗi thì không nhóm nào được tạo.
    fn create(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        budget: ResourceBudget,
        quads: &[Quad],
    ) -> Result<QuadGroupHandle, Error> {
        self.check_health()?;
        if quads.is_empty() {
            return Err(Error::InvalidSize("a quad group needs a quad".into()));
        }
        let origin = middle_of(quads);
        check(quads, origin)?;
        let largest = quads.len() as u64 * GEOMETRY_BYTES;
        let count = u32::try_from(quads.len()).ok();
        let Some(count) = count.filter(|_| largest <= self.max_buffer) else {
            return Err(Error::Budget(format!(
                "a quad group buffer of {largest} bytes exceeds the device limit of {} bytes",
                self.max_buffer
            )));
        };
        self.ledger.set_budget(budget);
        self.ledger.apply_budget();
        let bytes = group_bytes(quads.len());
        self.reclaim_for(device, queue, bytes)?;
        self.make_room(device, queue, bytes)?;
        // Mọi bước có thể lỗi đứng trước khi có buffer: ô trong bảng, byte trong sổ.
        let slot = self
            .table
            .reserve_guarded()
            .map_err(|_| Error::Budget("too many quad groups".into()))?;
        let kind = ResourceKind::AppMesh;
        let request = ReserveRequest::new(kind, Retention::Explicit, bytes)
            .with_cpu_scratch(upload_scratch(quads.len()));
        let grant = self
            .ledger
            .try_reserve(request, &NoPins)
            .map_err(|refusal| refusal.to_error(kind, bytes))?;
        let (group, errors) = with_frame_scopes(device, || {
            let group = QuadGroup::new(device, count, origin);
            group.write_geometry(queue, 0, quads);
            group.write_colors(queue, 0, quads.iter().map(|quad| quad.color));
            group
        });
        // GPU từ chối: buffer lỗi được thả ở đây, chỗ đã dành và ô tự trả.
        gpu_result(errors)?;
        let id = grant.object_created().commit();
        let handle = slot.insert(Entry {
            group,
            id,
            edges_id: None,
        });
        self.count_upload(bytes);
        Ok(QuadGroupHandle::from_raw(handle))
    }

    /// Thiếu ngân sách cho `bytes` byte: hỏi tiến độ GPU; vẫn thiếu mà byte của nhóm đã huỷ bù đủ thì chờ GPU, có hạn.
    fn reclaim_for(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bytes: u64,
    ) -> Result<(), Error> {
        let limit = self.ledger.budget().max_gpu_bytes;
        let fits = |used: u64| used.saturating_add(bytes) <= limit;
        if fits(self.ledger.used()) || self.ledger.pending_release() == 0 {
            return Ok(());
        }
        poll_checked(device, &self.health, wgpu::PollType::Poll)?;
        self.drain_progress();
        self.check_health()?;
        let pending = self.ledger.pending_release();
        if pending > 0 && !fits(self.ledger.used()) && fits(self.ledger.used() - pending) {
            wait_idle(device, queue, &self.health)?;
            self.gpu_idle();
        }
        Ok(())
    }

    /// Chỗ cho `bytes` byte chờ GPU chép: vượt trần thì rút tiến độ, vẫn vượt thì chờ GPU, có hạn.
    fn make_room(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bytes: u64,
    ) -> Result<(), Error> {
        if self.marks.over_cap(bytes) {
            poll_checked(device, &self.health, wgpu::PollType::Poll)?;
            self.drain_progress();
            self.check_health()?;
        }
        if make_room_for_upload(device, queue, &self.health, &self.marks, bytes)? {
            self.gpu_idle();
        }
        Ok(())
    }

    fn count_upload(&mut self, bytes: u64) {
        self.marks.add_upload(bytes);
        #[cfg(test)]
        {
            self.uploaded += bytes;
        }
    }

    /// Nhóm của tay cầm, sau khi kiểm đoạn `len` phần tử từ `first` nằm trong nó.
    fn locate(
        &self,
        group: QuadGroupHandle,
        first: usize,
        len: usize,
    ) -> Result<&QuadGroup, Error> {
        let found = &self.table.get(group.raw())?.group;
        if first
            .checked_add(len)
            .is_none_or(|end| end > found.count as usize)
        {
            return Err(Error::InvalidSize(format!(
                "{len} quads from {first} do not fit in a group of {}",
                found.count
            )));
        }
        Ok(found)
    }

    /// Ghi `bytes` byte vào nhóm bằng `write`.
    fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        group: QuadGroupHandle,
        bytes: u64,
        write: impl FnOnce(&QuadGroup),
    ) -> Result<(), Error> {
        if bytes == 0 {
            return Ok(());
        }
        self.make_room(device, queue, bytes)?;
        let target = &self.table.get(group.raw())?.group;
        let ((), errors) = with_frame_scopes(device, || write(target));
        self.count_upload(bytes);
        gpu_result(errors)
    }

    fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        group: QuadGroupHandle,
        first: usize,
        quads: &[Quad],
    ) -> Result<(), Error> {
        self.check_health()?;
        check(quads, self.locate(group, first, quads.len())?.origin)?;
        self.upload(device, queue, group, group_bytes(quads.len()), |target| {
            target.write_geometry(queue, first, quads);
            target.write_colors(queue, first, quads.iter().map(|quad| quad.color));
        })
    }

    fn set_colors(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        group: QuadGroupHandle,
        first: usize,
        colors: &[Color],
    ) -> Result<(), Error> {
        self.check_health()?;
        self.locate(group, first, colors.len())?;
        let bytes = colors.len() as u64 * COLOR_BYTES;
        self.upload(device, queue, group, bytes, |target| {
            target.write_colors(queue, first, colors.iter().copied());
        })
    }

    /// Byte của buffer cạnh mà lời gọi [`set_edges`](Self::set_edges) này phải tạo; 0 khi không cần tạo hoặc lời gọi sai.
    fn new_edge_bytes(&self, group: QuadGroupHandle, first: usize, edges: &[QuadEdges]) -> u64 {
        match self.locate(group, first, edges.len()) {
            Ok(target) if !target.has_edges() && edges.iter().any(|&e| e != QuadEdges::ALL) => {
                u64::from(target.count) * EDGE_BYTES
            }
            _ => 0,
        }
    }

    /// Đặt cạnh có viền; tạo buffer cạnh ở lần đầu có cạnh bị tắt. `budget` như [`create`](Self::create).
    fn set_edges(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        budget: ResourceBudget,
        group: QuadGroupHandle,
        first: usize,
        edges: &[QuadEdges],
    ) -> Result<(), Error> {
        self.check_health()?;
        self.locate(group, first, edges.len())?;
        let bytes = edges.len() as u64 * EDGE_BYTES;
        let room = self.new_edge_bytes(group, first, edges);
        if room > 0 {
            // Trước khi tạo buffer: hết hạn chờ ở đây thì chưa có gì đổi.
            self.make_room(device, queue, bytes)?;
            self.ledger.set_budget(budget);
            self.ledger.apply_budget();
            self.reclaim_for(device, queue, room)?;
            self.add_edges(device, group, room)?;
        } else if !self.table.get(group.raw())?.group.has_edges() {
            // Mọi hình vẫn đủ bốn cạnh.
            return Ok(());
        }
        self.upload(device, queue, group, bytes, |target| {
            target.write_edges(queue, first, edges);
        })
    }

    /// Tạo buffer cạnh `bytes` byte cho nhóm chưa có. Toàn số 0, tức đủ bốn cạnh.
    fn add_edges(
        &mut self,
        device: &wgpu::Device,
        group: QuadGroupHandle,
        bytes: u64,
    ) -> Result<(), Error> {
        let entry = self.table.get_mut(group.raw())?;
        let kind = ResourceKind::AppMesh;
        let grant = self
            .ledger
            .try_reserve(
                ReserveRequest::new(kind, Retention::Explicit, bytes),
                &NoPins,
            )
            .map_err(|refusal| refusal.to_error(kind, bytes))?;
        let count = entry.group.count;
        let (buffer, errors) = with_frame_scopes(device, || {
            instance_buffer(device, "quad group edges", count, EDGE_BYTES)
        });
        gpu_result(errors)?;
        entry.edges_id = Some(grant.object_created().commit());
        entry.group.edges = Some(buffer);
        Ok(())
    }

    /// Huỷ nhóm, kể cả sau mất device. Tay cầm chết ngay; byte về sổ khi GPU xong submit kế tiếp.
    fn destroy(&mut self, group: QuadGroupHandle) -> Result<(), Error> {
        let entry = self.table.get(group.raw())?;
        let ids = [Some(entry.id), entry.edges_id];
        let mark = self.marks.next();
        let mut tickets = Vec::with_capacity(ids.len());
        for id in ids.into_iter().flatten() {
            tickets.push(self.ledger.begin_release(id, mark)?);
        }
        drop(self.table.remove(group.raw())?);
        for ticket in tickets {
            self.ledger
                .confirm_released(ticket)
                .map_err(|rejected| rejected.error)?;
        }
        if self.health.is_lost() {
            self.note_lost();
            self.ledger.maintain();
        }
        Ok(())
    }

    /// Nhóm vẽ được của tay cầm: sống, của kho này, device còn.
    pub(super) fn drawable(&self, group: QuadGroupHandle) -> Option<&QuadGroup> {
        if self.health.is_lost() {
            return None;
        }
        self.table.get(group.raw()).ok().map(|entry| &entry.group)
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

    /// Khung bị bỏ trước submit vì ngân sách: như `TextureStore::submit_release` (issue #276, #281).
    pub(super) fn submit_release(&mut self, queue: &wgpu::Queue) {
        if self.health.is_lost() || self.ledger.pending_release() == 0 {
            return;
        }
        queue.submit([]);
        self.note_submit(queue);
        self.drain_progress();
    }

    /// Hỏi GPU mà không chờ, rồi [`drain_progress`](Self::drain_progress). Không còn byte chờ thì không `poll`.
    pub(super) fn poll_progress(&mut self, device: &wgpu::Device) {
        if !self.health.is_lost() && self.marks.waiting(&self.ledger) {
            // Lỗi duy nhất đáng kể là mất device; `drain_progress` đọc nó ngay sau đây.
            let _ = poll_checked(device, &self.health, wgpu::PollType::Poll);
        }
        self.drain_progress();
    }

    /// Trả về sổ mọi byte mà GPU đã báo xong. Không gọi wgpu.
    pub(crate) fn drain_progress(&mut self) {
        if self.health.is_lost() {
            self.note_lost();
        } else {
            self.marks.drain(&mut self.ledger);
        }
    }

    /// Bộ vẽ vừa submit rồi chờ GPU xong: mọi việc trước lần submit đó đã xong.
    pub(super) fn gpu_idle(&mut self) {
        let mark = self.marks.issue();
        self.marks.finish(mark, &mut self.ledger);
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
        }
    }

    /// Tạo các pipeline `samples` mẫu còn thiếu cho những loại nhóm trong `needs`, và trả layout bản ghi camera.
    pub(super) fn ensure_pipelines(
        &mut self,
        device: &wgpu::Device,
        samples: u32,
        needs: Needs,
    ) -> &wgpu::BindGroupLayout {
        let layout = &*self.layout.get_or_insert_with(|| camera_layout(device));
        let format = self.format;
        let create = |edged| {
            move |samples| create_quad_group_pipeline(device, format, layout, samples, None, edged)
        };
        if needs.plain {
            self.pipelines.ensure(samples, create(false));
        }
        if needs.edged {
            self.edge_pipelines.ensure(samples, create(true));
        }
        layout
    }

    /// Lượt vẽ vừa gặp lỗi GPU: pipeline tạo trong lượt có thể hỏng, lần vẽ sau tạo lại. Các nhóm giữ nguyên.
    pub(super) fn distrust(&mut self) {
        self.layout = None;
        self.pipelines = PerSamples::default();
        self.edge_pipelines = PerSamples::default();
    }

    /// Pipeline `samples` mẫu, nếu đã tạo.
    pub(super) fn pipeline(&self, samples: u32) -> Option<&wgpu::RenderPipeline> {
        self.pipelines.get(samples)
    }

    /// Pipeline `samples` mẫu của nhóm có cạnh riêng, nếu đã tạo.
    pub(super) fn edge_pipeline(&self, samples: u32) -> Option<&wgpu::RenderPipeline> {
        self.edge_pipelines.get(samples)
    }

    /// Layout bản ghi camera, nếu đã tạo.
    pub(super) fn layout(&self) -> Option<&wgpu::BindGroupLayout> {
        self.layout.as_ref()
    }
}

/// Các loại nhóm một lớp vẽ.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Needs {
    /// Viền như nhau ở mọi hình, hoặc không viền.
    pub(super) plain: bool,
    /// Viền theo cạnh của từng hình.
    pub(super) edged: bool,
}

/// Byte CPU tạm của một lần tạo: một khối [`CHUNK`] hình học, hoặc cả nhóm nếu nhỏ hơn. Khối màu nhỏ hơn và chỉ có sau khi
/// khối hình học đã thả, nên không cộng thêm.
fn upload_scratch(count: usize) -> u64 {
    group_bytes(count).min(CHUNK as u64 * GEOMETRY_BYTES)
}

/// Byte GPU của nhóm `count` tứ giác.
fn group_bytes(count: usize) -> u64 {
    (count as u64).saturating_mul(GEOMETRY_BYTES + COLOR_BYTES)
}

/// Byte một bản ghi camera (`QuadCamera` trong `quads.wgsl`).
pub(super) const CAMERA_BYTES: u64 = 80;
/// Bước giữa hai bản ghi: trần của `min_uniform_buffer_offset_alignment` trong WebGPU.
pub(super) const CAMERA_STRIDE: u64 = 256;

/// Layout của một bản ghi camera: uniform buffer có dynamic offset.
pub(super) fn camera_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("quad camera"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(CAMERA_BYTES),
            },
            count: None,
        }],
    })
}

/// Mã nguồn của pipeline có cạnh riêng: `quads.wgsl` rồi phần thêm.
pub(super) const EDGES_WGSL: &str =
    concat!(include_str!("quads.wgsl"), include_str!("quads_edges.wgsl"));

/// Pipeline vẽ một nhóm: buffer theo instance (hình học, màu, và cạnh khi `edged`), nhóm bind 0 là camera, blend premultiplied.
pub(super) fn create_quad_group_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    camera: &wgpu::BindGroupLayout,
    samples: u32,
    clip: Option<&wgpu::BindGroupLayout>,
    edged: bool,
) -> wgpu::RenderPipeline {
    let (wgsl, entry) = if edged {
        (EDGES_WGSL, "fs_quads_edges")
    } else {
        (include_str!("quads.wgsl"), "fs_quads")
    };
    let (source, fragment) = fragment_source(wgsl, entry, clip.is_some());
    let program = Program {
        source,
        fragment,
        edged,
    };
    // Xem `margin_reaches` ở `quads.wgsl`.
    let reaches = if samples == 1 { 1.0 } else { 2.0 };
    build_pipeline(device, format, camera, samples, clip, reaches, program)
}

/// Shader của một pipeline nhóm.
struct Program<'a> {
    source: Cow<'a, str>,
    /// Entry fragment.
    fragment: &'a str,
    /// Đọc buffer cạnh, bằng `vs_quads_edges`.
    edged: bool,
}

/// Phần chung của [`create_quad_group_pipeline`]: `reaches` là `margin_reaches` của shader.
fn build_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    camera: &wgpu::BindGroupLayout,
    samples: u32,
    clip: Option<&wgpu::BindGroupLayout>,
    reaches: f64,
    program: Program<'_>,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("quad group"),
        source: wgpu::ShaderSource::Wgsl(program.source),
    });
    let layout = pipeline_layout(device, "quad group", &[camera], clip);
    let geometry = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x2];
    let color = wgpu::vertex_attr_array![3 => Unorm8x4];
    let edges = wgpu::vertex_attr_array![4 => Uint32];
    let per_instance = |array_stride, attributes| {
        Some(wgpu::VertexBufferLayout {
            array_stride,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes,
        })
    };
    let buffers = [
        per_instance(GEOMETRY_BYTES, &geometry[..]),
        per_instance(COLOR_BYTES, &color[..]),
        per_instance(EDGE_BYTES, &edges[..]),
    ];
    let (vertex, buffers) = if program.edged {
        ("vs_quads_edges", &buffers[..])
    } else {
        ("vs_quads", &buffers[..2])
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("quad group"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some(vertex),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[("margin_reaches", reaches)],
                ..Default::default()
            },
            buffers,
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(program.fragment),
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

impl Gpu {
    /// Tạo nhóm (xem [`QuadState::create`]). Thiếu chỗ thì `R` bị thả trước, như texture.
    pub(crate) fn create_quads(&mut self, quads: &[Quad]) -> Result<QuadGroupHandle, Error> {
        let demand = Demand {
            gpu: group_bytes(quads.len()),
            instance: 0,
        };
        // `false` không chặn ở đây: kho có thể lấy lại byte của nhóm đã huỷ rồi vừa.
        self.admit(Item::AppTexture, 0, demand);
        let max_cpu = self.acct.budget.max_cpu_bytes;
        if self.pending_elsewhere(Store::Quads) && self.quads.helped_by_gpu_room(quads, max_cpu) {
            self.reclaim_for(Store::Quads, demand.gpu)?;
        }
        let budget = self.quad_budget();
        self.quads
            .create(&self.core.device, &self.core.queue, budget, quads)
    }

    /// Phần ngân sách còn cho kho nhóm, gồm byte kho đang giữ.
    fn quad_budget(&self) -> ResourceBudget {
        let others = self.gpu_bytes_held().saturating_sub(self.quads.bytes());
        let total = self.acct.budget;
        let room = total.max_gpu_bytes.saturating_sub(others);
        ResourceBudget::new(room, total.max_cpu_bytes)
    }

    /// Thay các tứ giác từ `first`, và báo damage của mọi ô vẽ nhóm.
    pub(crate) fn update_quads(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        quads: &[Quad],
    ) -> Result<(), Error> {
        self.damage.texture_changed(damage_key(group));
        self.quads
            .update(&self.core.device, &self.core.queue, group, first, quads)
    }

    /// Thay các màu từ `first`, và báo damage của mọi ô vẽ nhóm.
    pub(crate) fn set_quad_colors(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        colors: &[Color],
    ) -> Result<(), Error> {
        self.damage.texture_changed(damage_key(group));
        self.quads
            .set_colors(&self.core.device, &self.core.queue, group, first, colors)
    }

    /// Đặt các cạnh có viền từ tứ giác `first`, và báo damage của mọi ô vẽ nhóm. Lần đầu cần buffer cạnh: thiếu chỗ thì `R` bị thả
    /// trước, như [`create_quads`](Self::create_quads).
    pub(crate) fn set_quad_edges(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        edges: &[QuadEdges],
    ) -> Result<(), Error> {
        self.damage.texture_changed(damage_key(group));
        let gpu = self.quads.new_edge_bytes(group, first, edges);
        if gpu > 0 {
            self.admit(Item::AppTexture, 0, Demand { gpu, instance: 0 });
            if self.pending_elsewhere(Store::Quads) {
                self.reclaim_for(Store::Quads, gpu)?;
            }
        }
        let budget = self.quad_budget();
        self.quads.set_edges(
            &self.core.device,
            &self.core.queue,
            budget,
            group,
            first,
            edges,
        )
    }

    /// Huỷ nhóm, và báo damage của mọi ô vẽ nó.
    pub(crate) fn destroy_quads(&mut self, group: QuadGroupHandle) -> Result<(), Error> {
        self.damage.texture_changed(damage_key(group));
        self.quads.destroy(group)
    }

    /// Tổng byte đã ghi vào buffer của các nhóm.
    #[cfg(test)]
    pub(crate) fn quad_bytes_uploaded(&self) -> u64 {
        self.quads.uploaded
    }

    /// Đã tạo pipeline 1 mẫu của nhóm chưa.
    #[cfg(test)]
    pub(crate) fn quad_pipeline_created(&self) -> bool {
        self.quads.pipeline(1).is_some()
    }

    /// Đã tạo pipeline 1 mẫu của nhóm có cạnh riêng chưa.
    #[cfg(test)]
    pub(crate) fn quad_edge_pipeline_created(&self) -> bool {
        self.quads.edge_pipeline(1).is_some()
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod margin_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_clamped_to_eight_bits() {
        assert_eq!(
            color_bytes(Color::new(-1.0, 0.5, 2.0, f32::NAN)),
            [0, 128, 255, 0]
        );
    }

    /// #494: màu đi từng khối như hình học, nên bộ đệm CPU không tăng theo cỡ nhóm; các khối nối tiếp nhau và đủ byte.
    #[test]
    fn colors_are_written_in_chunks() {
        let first = 5;
        let shade = |i: usize| (i % 256) as f32 / 255.0;
        let colors: Vec<_> = (0..2 * CHUNK + 3)
            .map(|i| Color::new(shade(i), shade(i / 256), 0.0, 1.0))
            .collect();
        let (mut sizes, mut written) = (Vec::new(), Vec::new());
        write_words(
            first,
            colors.iter().copied().map(color_bytes),
            |at, bytes| {
                assert_eq!(at, first as u64 * COLOR_BYTES + written.len() as u64);
                sizes.push(bytes.len() as u64);
                written.extend_from_slice(bytes);
            },
        );
        let full = CHUNK as u64 * COLOR_BYTES;
        assert_eq!(sizes, [full, full, 3 * COLOR_BYTES]);
        let expected: Vec<u8> = colors.iter().copied().flat_map(color_bytes).collect();
        assert!(written == expected, "byte màu sai");
    }

    /// Toạ độ bản đồ lớn giữ được cỡ milimét nhờ gốc của nhóm.
    #[test]
    fn centers_are_stored_relative_to_the_group() {
        let at = |x, y| Quad::new([x, y], [2.0, 4.0], Color::BLACK);
        let quads = [at(1_200_000.0, 600_000.0), at(1_208_000.001, 600_010.0)];
        let origin = middle_of(&quads);
        assert_eq!(origin[1], 600_005.0);
        let [x, y, w, h, cos, sin] = geometry(&quads[1], origin);
        assert!((f64::from(x) + origin[0] - 1_208_000.001).abs() < 5e-4);
        assert_eq!([y, w, h, cos, sin], [5.0, 1.0, 2.0, 1.0, 0.0]);
    }

    #[test]
    fn bad_quads_are_refused() {
        let good = Quad::new([0.0, 0.0], [0.0, 1.0], Color::BLACK);
        assert_eq!(check(&[good], [0.0, 0.0]), Ok(()));
        for bad in [
            Quad::new([f64::NAN, 0.0], [1.0, 1.0], Color::BLACK),
            Quad::new([1e300, 0.0], [1.0, 1.0], Color::BLACK),
            Quad::new([0.0, 0.0], [-1.0, 1.0], Color::BLACK),
            Quad::new([0.0, 0.0], [1.0, f32::INFINITY], Color::BLACK),
            good.with_rotation(f32::NAN),
        ] {
            let result = check(&[good, bad], [0.0, 0.0]);
            assert!(
                matches!(&result, Err(Error::InvalidSize(m)) if m.starts_with("quad 1 ")),
                "{bad:?}: {result:?}"
            );
        }
    }
}
