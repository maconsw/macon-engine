//! Vòng bộ đệm staging cho lần nạp texture LỚN (issue #452): bộ đệm map để ghi, dùng lại qua các khung.
//!
//! `Queue::write_texture` của wgpu 31 tạo một bộ đệm staging đúng cỡ dữ liệu ở MỖI lần gọi và huỷ nó khi GPU chép xong
//! (`StagingBuffer::new` trong `wgpu-core/src/resource.rs`). Ảnh lớn được nạp mỗi khung vì thế xin rồi trả một khối bộ nhớ của
//! driver mỗi khung, trừ khi khối chung của bộ cấp phát còn chỗ.
//!
//! - **Chỉ lần nạp từ [`LARGE_UPLOAD`] byte.** Lần nhỏ hơn vẫn qua `write_texture`: nó nằm gọn trong một khối chung.
//! - **Thứ tự.** Lệnh chép được submit NGAY. Submit đó mang theo mọi `write_*` đã gọi trước, và mọi lệnh gọi sau nằm ở submit
//!   sau, nên thứ tự giống hệt `write_texture`. Khung bị từ chối hay bị bỏ không giữ lại gì của vòng.
//! - **Dùng lại.** Sau submit, bộ đệm được `map_async`; callback chỉ ghi một ô nguyên tử. Chưa map lại thì không dùng. Không
//!   chỗ nào chờ, nên trên web cũng đúng: ở đó callback tới sau một lượt của vòng lặp sự kiện.
//! - **Trần.** Tổng byte của vòng ≤ `min(MAX_UPLOAD_RING_BYTES, room)`; `room` là phần ngân sách GPU chưa ai dùng, đặt lại ở mỗi
//!   lần nạp và cuối mỗi khung. Vòng không bao giờ làm một tài nguyên khác bị từ chối: thiếu chỗ thì vòng thả bộ đệm của mình,
//!   và lần nạp không có chỗ thì đi qua `write_texture`.
//! - **Rảnh.** Quá [`T_IDLE`] không có lần nạp lớn nào thì thả cả vòng ([`UploadRing::tick`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use super::targets::book::T_IDLE;
use crate::time::Instant;

/// Lần nạp từ cỡ này (byte dữ liệu) đi qua vòng.
pub(super) const LARGE_UPLOAD: u64 = 1 << 20;

/// Trần byte của vòng: ba lần nạp 2048² còn chờ GPU (48 MiB) vẫn vừa.
pub(super) const MAX_UPLOAD_RING_BYTES: u64 = 64 << 20;

/// Cỡ bộ đệm là bội của số này, để ảnh đổi cỡ chút ít vẫn dùng lại được.
const SIZE_STEP: u64 = 1 << 20;

/// GPU có thể còn đọc bộ đệm.
const BUSY: u8 = 0;
/// Đã map, ghi được.
const MAPPED: u8 = 1;
/// `map_async` lỗi (mất device): không dùng lại.
const DEAD: u8 = 2;

struct Slot {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
}

impl Slot {
    fn is(&self, state: u8) -> bool {
        self.state.load(Ordering::Acquire) == state
    }
}

/// Trả bộ nhớ ngay: trên web, `drop` của `wgpu::Buffer` không làm gì và bộ nhớ chờ JS dọn rác. Bộ đệm GPU còn đọc vẫn sống tới
/// khi GPU xong.
impl Drop for Slot {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

/// Vòng của một kho texture.
pub(super) struct UploadRing {
    slots: Vec<Slot>,
    /// Trần do ngân sách ([`UploadRing::set_room`]).
    room: u64,
    /// Có lần nạp kể từ lần [`UploadRing::tick`] trước.
    used: bool,
    /// Lần `tick` đầu tiên sau lần nạp cuối.
    since: Option<Instant>,
    /// Vòng đã submit mà kho chưa cấp mốc.
    sent: bool,
    /// Số bộ đệm vòng đã tạo.
    #[cfg(test)]
    pub(super) created: u64,
    /// Số lần nạp lớn không qua vòng: mỗi lần wgpu tạo một bộ đệm tạm.
    #[cfg(test)]
    pub(super) bypassed: u64,
    /// Tắt vòng: mọi lần nạp đi qua `write_texture`, như trước issue #452.
    #[cfg(test)]
    pub(super) off: bool,
}

impl UploadRing {
    pub(super) fn new() -> Self {
        Self {
            slots: Vec::new(),
            room: 0,
            used: false,
            since: None,
            sent: false,
            #[cfg(test)]
            created: 0,
            #[cfg(test)]
            bypassed: 0,
            #[cfg(test)]
            off: false,
        }
    }

    /// Byte bộ đệm đang giữ, kể cả bộ đệm GPU còn đọc.
    pub(super) fn bytes(&self) -> u64 {
        self.slots.iter().map(|slot| slot.buffer.size()).sum()
    }

    /// Đặt trần theo ngân sách rồi thả bộ đệm thừa, bộ đệm rảnh trước.
    pub(super) fn set_room(&mut self, room: u64) {
        self.room = room.min(MAX_UPLOAD_RING_BYTES);
        self.make_room(0);
    }

    /// Thả bộ đệm, rảnh trước, cho tới khi thêm `incoming` byte vẫn trong trần hoặc không còn gì để thả. wgpu giữ bộ nhớ của
    /// bộ đệm GPU còn đọc tới khi GPU xong, như bộ đệm tạm của chính nó.
    fn make_room(&mut self, incoming: u64) {
        while !self.slots.is_empty() && self.bytes().saturating_add(incoming) > self.room {
            let idle = self.slots.iter().position(|slot| !slot.is(BUSY));
            self.slots.swap_remove(idle.unwrap_or(0));
        }
    }

    /// Lần nạp `size` texel nên hỏi tiến độ GPU trước: không bộ đệm nào sẵn sàng, mà có bộ đệm đang chờ.
    pub(super) fn wants_progress(&self, size: (u32, u32)) -> bool {
        let layout = Layout::of(size);
        layout.data >= LARGE_UPLOAD
            && self.ready(layout.staged).is_none()
            && self.slots.iter().any(|slot| slot.is(BUSY))
    }

    /// Bộ đệm sẵn sàng nhỏ nhất chứa được `bytes`.
    fn ready(&self, bytes: u64) -> Option<usize> {
        let slots = self.slots.iter().enumerate();
        slots
            .filter(|(_, slot)| slot.is(MAPPED) && slot.buffer.size() >= bytes)
            .min_by_key(|(_, slot)| slot.buffer.size())
            .map(|(i, _)| i)
    }

    /// Nạp `bytes` (RGBA8, hàng liền) vào vùng `size` tại `target`. Người gọi chạy nó trong error scope của thao tác.
    pub(super) fn write(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: wgpu::TexelCopyTextureInfo<'_>,
        size: (u32, u32),
        bytes: &[u8],
    ) {
        let layout = Layout::of(size);
        if layout.data >= LARGE_UPLOAD {
            if self.send(device, queue, target, size, &layout, bytes) {
                return;
            }
            #[cfg(test)]
            {
                self.bypassed += 1;
            }
        }
        queue.write_texture(
            target,
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(layout.row),
                rows_per_image: Some(size.1),
            },
            extent(size),
        );
    }

    /// Nạp qua một bộ đệm của vòng rồi submit. `false`: vòng không có chỗ, chưa ghi gì.
    fn send(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: wgpu::TexelCopyTextureInfo<'_>,
        size: (u32, u32),
        layout: &Layout,
        bytes: &[u8],
    ) -> bool {
        #[cfg(test)]
        if self.off {
            return false;
        }
        self.slots.retain(|slot| !slot.is(DEAD));
        let Some(i) = self
            .ready(layout.staged)
            .or_else(|| self.grow(device, layout.staged))
        else {
            return false;
        };
        let slot = &self.slots[i];
        let Ok(mut view) = slot.buffer.get_mapped_range_mut(..layout.staged) else {
            // Bộ đệm hỏng: lỗi tạo nó đã ở trong scope của thao tác.
            self.slots.swap_remove(i);
            return false;
        };
        if layout.row == layout.stride {
            view.slice(..bytes.len()).copy_from_slice(bytes);
        } else {
            let (row, stride) = (layout.row as usize, layout.stride as usize);
            for (y, line) in bytes.chunks_exact(row).enumerate() {
                view.slice(y * stride..y * stride + row)
                    .copy_from_slice(line);
            }
        }
        drop(view);
        slot.buffer.unmap();
        slot.state.store(BUSY, Ordering::Release);

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("texture upload"),
        });
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: &slot.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(layout.stride),
                    rows_per_image: Some(size.1),
                },
            },
            target,
            extent(size),
        );
        queue.submit([encoder.finish()]);
        let state = Arc::clone(&slot.state);
        slot.buffer
            .map_async(wgpu::MapMode::Write, .., move |mapped| {
                let now = if mapped.is_ok() { MAPPED } else { DEAD };
                state.store(now, Ordering::Release);
            });
        self.used = true;
        self.sent = true;
        true
    }

    /// Thêm một bộ đệm đã map chứa được `bytes`, thả bộ đệm rảnh nếu cần chỗ. `None`: quá trần, hoặc chỗ còn lại do bộ đệm GPU
    /// đang đọc giữ.
    fn grow(&mut self, device: &wgpu::Device, bytes: u64) -> Option<usize> {
        let size = bytes.next_multiple_of(SIZE_STEP);
        let busy = self.slots.iter().filter(|slot| slot.is(BUSY));
        let busy: u64 = busy.map(|slot| slot.buffer.size()).sum();
        if busy.saturating_add(size) > self.room {
            return None;
        }
        self.make_room(size);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("upload ring"),
            size,
            usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: true,
        });
        #[cfg(test)]
        {
            self.created += 1;
        }
        self.slots.push(Slot {
            buffer,
            state: Arc::new(AtomicU8::new(MAPPED)),
        });
        Some(self.slots.len() - 1)
    }

    /// Vòng có submit kể từ lần hỏi trước không: người gọi cấp mốc cho nó.
    pub(super) fn take_sent(&mut self) -> bool {
        std::mem::take(&mut self.sent)
    }

    /// Ghi nhận thời gian: quá [`T_IDLE`] kể từ lần đầu thấy vòng rảnh thì thả cả vòng.
    pub(super) fn tick(&mut self, now: Instant) {
        if self.slots.is_empty() {
            self.since = None;
        } else if std::mem::take(&mut self.used) {
            self.since = Some(now);
        } else if now >= *self.since.get_or_insert(now) + T_IDLE {
            self.clear();
        }
    }

    /// Có lần nạp mà chưa `tick` nào thấy: tuổi của vòng chưa được tính, nên [`UploadRing::deadline`] chưa có mốc.
    pub(super) fn needs_tick(&self) -> bool {
        self.used && !self.slots.is_empty()
    }

    /// Mốc [`UploadRing::tick`] có thể thả vòng. `None`: vòng rỗng, hoặc chưa có `tick` nào sau lần nạp cuối.
    pub(super) fn deadline(&self) -> Option<Instant> {
        let waiting = !self.slots.is_empty() && !self.used;
        self.since.filter(|_| waiting).map(|since| since + T_IDLE)
    }

    /// Thả mọi bộ đệm.
    pub(super) fn clear(&mut self) {
        self.slots.clear();
        self.since = None;
    }
}

/// Cách xếp một vùng RGBA8 trong bộ đệm.
struct Layout {
    /// Byte một hàng dữ liệu.
    row: u32,
    /// Byte từ đầu hàng này tới đầu hàng sau trong bộ đệm.
    stride: u32,
    data: u64,
    staged: u64,
}

impl Layout {
    fn of((width, height): (u32, u32)) -> Self {
        let row = width * 4;
        let stride = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        Self {
            row,
            stride,
            data: u64::from(row) * u64::from(height),
            staged: u64::from(stride) * u64::from(height),
        }
    }
}

pub(super) fn extent((width, height): (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

#[cfg(test)]
mod tests;
