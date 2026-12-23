//! Đo thời gian GPU của các render pass bằng timestamp query. Chỉ để benchmark: mặc định tắt, và chỉ có
//! khi adapter hỗ trợ `TIMESTAMP_QUERY`. Bật thì mỗi lần `render` chờ GPU xong để đọc số (offscreen vốn chờ lúc
//! đọc ảnh về); đừng bật trong ứng dụng thật.
//!
//! Từ WP-RT1 b3 (kế hoạch C-10, RA-12) mỗi pass của khung có một cặp query riêng (`2·n` query) trong encoder
//! duy nhất của khung: kích thước query set tính từ số pass của kế hoạch TRƯỚC khi encode (lớn dần khi cần, trần
//! `MAX_LEGACY_PASSES`); resolve một lần mỗi khung trong cùng encoder; đọc sau lần chờ đọc ảnh về của `render`.
//! Pass vượt trần không được đo (trước b3 timer có 2 query và chờ GPU sau mỗi pass, nên đo được mọi pass).

use std::sync::mpsc;

use crate::error::Error;

/// Số pass tối đa được đo mỗi khung: trần query của một query set trong wgpu (`QUERY_SET_MAX_QUERIES`, 4.096)
/// chia hai.
pub(crate) const MAX_LEGACY_PASSES: u32 = wgpu::QUERY_SET_MAX_QUERIES / 2;

/// Byte một cặp timestamp (đầu, cuối).
const PAIR_BYTES: u64 = 16;

pub(crate) struct GpuTimer {
    query_set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    /// Số cặp query của `query_set` (pass đo được mỗi khung).
    capacity: u32,
    /// Cặp đã cấp cho pass của khung đang encode.
    used: u32,
    /// Cặp đã resolve vào `readback` (khung đã submit), chờ `collect`.
    pending: u32,
    /// Nano giây mỗi tick của queue.
    period: f32,
    pub(crate) enabled: bool,
    total_ns: f64,
    /// Số cặp của lần resolve gần nhất (chỉ test: số pass được đo của khung).
    #[cfg(test)]
    pub(crate) last_resolved: u32,
}

/// Query set `2·pairs` query và hai buffer cỡ `pairs` cặp.
fn sets(device: &wgpu::Device, pairs: u32) -> (wgpu::QuerySet, wgpu::Buffer, wgpu::Buffer) {
    let bytes = u64::from(pairs) * PAIR_BYTES;
    let count = pairs * 2;
    #[cfg(test)]
    let count =
        super::frame_fault::query_count(super::frame_fault::Stage::LegacyTimer, device, count);
    let buffer = |label, usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: bytes,
            usage,
            mapped_at_creation: false,
        })
    };
    (
        device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("gpu timer"),
            ty: wgpu::QueryType::Timestamp,
            count,
        }),
        buffer(
            "gpu timer resolve",
            wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
        ),
        buffer(
            "gpu timer readback",
            wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        ),
    )
}

impl GpuTimer {
    /// `None` nếu device không có `TIMESTAMP_QUERY`. Bắt đầu với một cặp (như trước b3); khung đầu có nhiều pass
    /// hơn thì `reserve` tạo lại set trước khi pass đầu ghi (RA-12).
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let (query_set, resolve, readback) = sets(device, 1);
        Some(Self {
            query_set,
            resolve,
            readback,
            capacity: 1,
            used: 0,
            pending: 0,
            period: queue.get_timestamp_period(),
            enabled: false,
            total_ns: 0.0,
            #[cfg(test)]
            last_resolved: 0,
        })
    }

    /// Trước khi encode khung có `passes` pass (từ kế hoạch): set nhỏ hơn thì tạo lại set và hai buffer, cỡ
    /// `min(passes, MAX_LEGACY_PASSES)` cặp. Chỉ khi chưa pass nào của khung nhận chỗ (set cũ không còn lệnh
    /// nào cần); khung trước đã được `collect` hoặc bỏ mẫu ở `resolve`.
    pub(crate) fn reserve(&mut self, device: &wgpu::Device, passes: u32) {
        let want = passes.min(MAX_LEGACY_PASSES);
        if want <= self.capacity || self.used > 0 {
            return;
        }
        let (query_set, resolve, readback) = sets(device, want);
        self.query_set = query_set;
        self.resolve = resolve;
        self.readback = readback;
        self.capacity = want;
        self.pending = 0;
    }

    /// Lượt vẽ gặp lỗi GPU (issue #202): set có thể hỏng nên không được dùng nữa. Chỉ VÔ HIỆU HOÁ: query set và hai buffer
    /// cũ còn được giữ tới khi `reserve` của khung sau thay chúng (hay timer bị huỷ). Không thả ngay vì chúng nhỏ (tối đa
    /// `MAX_LEGACY_PASSES` cặp, 32 KiB mỗi buffer), không tính vào `gpu_bytes_held`, và chỉ có ở benchmark.
    pub(crate) fn distrust(&mut self) {
        self.capacity = 0;
        self.used = 0;
        self.pending = 0;
    }

    /// Cặp query cho render pass kế tiếp của khung; `None` nếu đã hết chỗ (pass không được đo).
    pub(crate) fn next_pass(&mut self) -> Option<u32> {
        (self.used < self.capacity).then(|| {
            self.used += 1;
            self.used - 1
        })
    }

    /// Mô tả ghi timestamp của cặp `pass` (từ `next_pass`).
    pub(crate) fn writes(&self, pass: u32) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        (pass < self.used).then_some(wgpu::RenderPassTimestampWrites {
            query_set: &self.query_set,
            beginning_of_pass_write_index: Some(pass * 2),
            end_of_pass_write_index: Some(pass * 2 + 1),
        })
    }

    /// Khung bị bỏ trước submit (vẽ lại vì atlas đầy): cặp đã cấp chưa được ghi, trả về.
    pub(crate) fn rewind(&mut self) {
        self.used = 0;
    }

    /// Ghi vào `encoder` (encoder của khung, sau mọi pass) lệnh resolve các cặp đã dùng và chép sang buffer đọc
    /// về. Mẫu của khung trước chưa `collect` (lần thử lỗi sau submit) bị bỏ.
    pub(crate) fn resolve(&mut self, encoder: &mut wgpu::CommandEncoder) {
        self.pending = 0;
        if self.used == 0 {
            return;
        }
        encoder.resolve_query_set(&self.query_set, 0..self.used * 2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(
            &self.resolve,
            0,
            &self.readback,
            0,
            u64::from(self.used) * PAIR_BYTES,
        );
        #[cfg(test)]
        {
            self.last_resolved = self.used;
        }
        self.pending = std::mem::take(&mut self.used);
    }

    /// Sau khi khung đã submit (offscreen gọi sau lần chờ đọc ảnh về, nên lần chờ ở đây không thêm thời gian
    /// chờ): đọc các cặp đã resolve, cộng tổng (cuối − đầu) vào tổng. Lỗi chờ hay lỗi đọc thì bỏ mẫu này.
    ///
    /// `wait` là lần chờ GPU không hạn của người gọi: ở đường vẽ lỗi nó là lần chờ đầu tiên của khung, nên phải biến
    /// mất device thành lỗi thay vì panic (issue #250). Mất device đó được lần kiểm cuối của `render` báo.
    pub(crate) fn collect(
        &mut self,
        device: &wgpu::Device,
        wait: impl FnOnce(&wgpu::Device) -> Result<(), Error>,
    ) {
        let pairs = std::mem::take(&mut self.pending);
        if pairs == 0 {
            return;
        }
        let bytes = u64::from(pairs) * PAIR_BYTES;
        let (sender, receiver) = mpsc::channel();
        self.readback
            .slice(..bytes)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        if wait(device).is_err() {
            return;
        }
        if !matches!(receiver.recv(), Ok(Ok(()))) {
            return;
        }
        if let Ok(view) = self.readback.slice(..bytes).get_mapped_range() {
            let ticks = view
                .as_chunks::<16>()
                .0
                .iter()
                .map(|pair| {
                    let read = |at: usize| {
                        let mut word = [0u8; 8];
                        word.copy_from_slice(&pair[at..at + 8]);
                        u64::from_le_bytes(word)
                    };
                    read(8).saturating_sub(read(0))
                })
                .fold(0u64, u64::saturating_add);
            self.total_ns += ticks as f64 * f64::from(self.period);
        }
        self.readback.unmap();
    }

    pub(crate) fn take_total_ns(&mut self) -> f64 {
        std::mem::take(&mut self.total_ns)
    }
}
