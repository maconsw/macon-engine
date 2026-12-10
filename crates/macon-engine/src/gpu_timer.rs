//! Đo thời gian GPU của các lớp vẽ bằng timestamp query. Chỉ để benchmark: mặc định tắt, và chỉ có
//! khi adapter hỗ trợ `TIMESTAMP_QUERY`. Bật thì mỗi lớp vẽ phải chờ GPU xong (đồng bộ) nên làm
//! chậm khung; đừng bật trong ứng dụng thật.

use std::sync::mpsc;

pub(crate) struct GpuTimer {
    query_set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    /// Nano giây mỗi tick của queue.
    period: f32,
    pub(crate) enabled: bool,
    total_ns: f64,
}

impl GpuTimer {
    /// `None` nếu device không có `TIMESTAMP_QUERY`.
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            query_set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("gpu timer"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolve: buffer(
                "gpu timer resolve",
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            readback: buffer(
                "gpu timer readback",
                wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            ),
            period: queue.get_timestamp_period(),
            enabled: false,
            total_ns: 0.0,
        })
    }

    pub(crate) fn pass_writes(&self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.enabled.then_some(wgpu::RenderPassTimestampWrites {
            query_set: &self.query_set,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: Some(1),
        })
    }

    /// Ghi lệnh lấy kết quả vào `encoder` (gọi sau khi pass đã kết thúc).
    pub(crate) fn resolve(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.enabled {
            encoder.resolve_query_set(&self.query_set, 0..2, &self.resolve, 0);
            encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.readback, 0, 16);
        }
    }

    /// Sau khi submit: chờ GPU, đọc hai timestamp, cộng vào tổng. Lỗi đọc thì bỏ qua mẫu này.
    pub(crate) fn collect(&mut self, device: &wgpu::Device) {
        if !self.enabled {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        if device.poll(wgpu::PollType::wait_indefinitely()).is_err() {
            return;
        }
        if !matches!(receiver.recv(), Ok(Ok(()))) {
            return;
        }
        if let Ok(view) = self.readback.slice(..).get_mapped_range() {
            let tick = |i: usize| {
                let mut bytes = [0u8; 8];
                bytes.copy_from_slice(&view[i * 8..i * 8 + 8]);
                u64::from_le_bytes(bytes)
            };
            let ticks = tick(1).saturating_sub(tick(0));
            self.total_ns += ticks as f64 * f64::from(self.period);
        }
        self.readback.unmap();
    }

    pub(crate) fn take_total_ns(&mut self) -> f64 {
        std::mem::take(&mut self.total_ns)
    }
}
