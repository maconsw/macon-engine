//! Kho texture thật của một bộ vẽ (ADR 0013, ADR 0015 QĐ-3..QĐ-5): phần GPU (`wgpu::Texture`) của
//! kho thuần CPU `graphics::texture::Textures`, byte qua sổ `ResourceLedger` của chính kho.
//!
//! - **Sức khoẻ device trước mọi thao tác.** Tạo, cập nhật, đọc thông tin kiểm `GpuHealth` trước khi
//!   chạm device: mất device ⇒ `Error::DeviceLost`, không gọi wgpu. Huỷ vẫn chạy (`Ok`, ADR 0013 K7).
//!   Lần đầu thấy mất device, sổ được báo (`ResourceLedger::device_lost`) đúng một lần.
//! - **Một error scope cho mỗi thao tác.** `create_texture`, `write_texture` và bind group của lần tạo, và
//!   `write_texture` của mỗi cập nhật, chạy trong `with_frame_scopes` của **chính** thao tác đó; lỗi
//!   hết bộ nhớ hay validation vì thế gắn đúng định danh `TextureOp` của nó. Kết quả được phân giải ở
//!   đầu lần thử vẽ kế tiếp hoặc ở `flush` (`settle`), hay ngay trong bản blocking (`settle_one`, chỉ
//!   texture đó); lúc đó mất device biến mọi kết quả còn `Ok` thành `DeviceLost`. Phân
//!   giải ghi báo cáo vào hàng của `Textures` và **không** lấy damage (WP-T3 D1); đầu lần thử vẽ lấy damage
//!   ngay sau đó (`Gpu::open_texture_attempt`, D3).
//! - **Hợp đồng của `make`.** `make` trả `Err` (mất device thấy ngay trước khi tạo) trước khi có
//!   đối tượng nào; nếu panic sau khi đã tạo đối tượng, đối tượng là biến cục bộ nên bị thả khi
//!   unwind, trước mọi lần submit (lần ghi chưa xảy ra; scope bị thả cũng tự pop).
//! - **Không bản sao tay cầm GPU ngoài kho.** `wgpu::Texture` chỉ nằm trong `GpuTexture`, kín trong
//!   module con `sealed` cùng bind group vẽ nó (trường riêng, không trả tay cầm ngoài `cfg(test)`); `GpuTexture` không
//!   `Clone`, kiểm lúc biên dịch. `prepare` của cập nhật chỉ bắt `GpuHealth`. Giới hạn: xem
//!   `GpuTexture` (Codex wpt2-r2 #6).
//! - **Byte.** `bytes` = `used` của sổ: texture sống, texture chờ kết quả tạo, texture đã huỷ mà GPU có
//!   thể chưa xong. Huỷ nộp phiếu với mốc của submit **kế tiếp** (`SubmitMarks`): việc ghi còn treo của
//!   texture có thể chỉ được submit lúc đó. Byte về ở lần kho **xử lý** tiến độ sau khi GPU xong mốc ấy:
//!   `drain_progress` (chỉ đọc ô tiến độ: đầu lần thử vẽ, lượt phát), `poll_progress` (thêm một `poll` không chặn: trong
//!   `create`/`update` khi thiếu chỗ) hoặc `gpu_idle`
//!   (bộ vẽ vừa chờ GPU xong). Tạo vẫn thiếu ngân sách mà byte chờ trả đủ bù thì kho chờ GPU một lần rồi thử lại.
//! - **Upload chờ submit bị chặn (Codex wpt2-r2 #2).** Byte đã đưa cho `write_texture` (staging của
//!   wgpu, giữ tới khi GPU chép xong) được đếm theo mốc submit (`upload_pending`); khi còn byte chờ mà
//!   lần ghi sẽ đưa tổng vượt `MAX_PENDING_UPLOAD_BYTES` thì kho rút tiến độ, và nếu vẫn vượt thì submit rồi
//!   chờ GPU, có hạn `GPU_WAIT_LIMIT`. Không còn gì chờ thì lần ghi được nhận dù lớn hơn trần: trần thực tế là
//!   `max(MAX_PENDING_UPLOAD_BYTES, cỡ một lần ghi)`.
//! - **Lần nạp lớn dùng lại bộ đệm (issue #452).** Từ 1 MiB, dữ liệu đi qua [`UploadRing`] và được submit ngay trong thao tác; mọi
//!   điều trên về mốc và trần byte chờ vẫn đúng, vì submit đó cũng được cấp mốc.
//! - **Metadata CPU bị chặn (Codex wpt2-r1 #1).** Kết quả chờ phân giải (`results`) và bản ghi damage
//!   chỉ được lấy ở lần thử vẽ, nên lặp tạo/huỷ không vẽ không được làm chúng lớn theo số vòng. Huỷ bỏ
//!   ngay mọi kết quả của texture (`resolve` vốn bỏ chúng, nên không mất kết quả nào quan sát được),
//!   và `Textures` bỏ damage của texture sinh và huỷ giữa hai lần lấy damage. Vì thế `results` có tối
//!   đa `MAX_OUTSTANDING_OPS` mục cho mỗi texture sống, và damage bị chặn theo số texture sống cộng
//!   số texture sống ở lần lấy trước (xem `graphics::texture`). Không cần trần riêng: số texture
//!   sống đã bị ngân sách và bảng giới hạn.
//! - **Huỷ O(1) khấu hao (Codex wpt2-r2 #4).** Kết quả chờ và damage nằm trong `ByTexture` (bỏ theo
//!   texture bằng bia mộ, nén khấu hao; độ dài vật lý < 2 × phần tử sống); huỷ chỉ bảo trì sổ khi
//!   device đã mất. Bất biến và bảng "thứ được giữ → sổ → trần → ai giải phóng": `changes/WP-T2.md`
//!   mục 8, trừ mốc GPU, hàng báo cáo và trần damage: `changes/WP-T3.md` mục 4.3 và 4.4.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::error::Error;
use crate::graphics::image::DecodedImage;
use crate::graphics::texture::{
    BYTES_PER_TEXEL, ByTexture, PixelRegion, ResourceDamage, StatusChange, TextureFailure,
    TextureHandle, TextureInfo, TextureOp, TextureStatus, Textures, scratch_bytes, texture_bytes,
};
use crate::resource::ledger::{NoPins, ResourceLedger};
use crate::resource::table::next_renderer_id;
use crate::resource::{GpuHealth, ResourceBudget};

use super::pipeline::image_texture_layout;
use super::scope::{ScopeErrors, with_frame_scopes};
use super::uploads::UploadRing;
use crate::time::Instant;

/// Định dạng lưu (ADR 0013 QĐ-3 (b)): sRGB 8 bit, byte đã nhân alpha tuyến tính.
pub(crate) const TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Cách dùng: lấy mẫu khi vẽ và nhận bản chép từ CPU.
#[cfg(not(test))]
const USAGE: wgpu::TextureUsages =
    wgpu::TextureUsages::TEXTURE_BINDING.union(wgpu::TextureUsages::COPY_DST);
/// Test đọc ngược nội dung (V4) nên thêm `COPY_SRC`.
#[cfg(test)]
const USAGE: wgpu::TextureUsages = wgpu::TextureUsages::TEXTURE_BINDING
    .union(wgpu::TextureUsages::COPY_DST)
    .union(wgpu::TextureUsages::COPY_SRC);

/// Kho texture thật của một bộ vẽ.
pub(crate) struct TextureStore {
    textures: Textures<GpuTexture>,
    /// Layout của bind group mà mỗi texture mang (nhóm 0 của `image.wgsl`).
    layout: wgpu::BindGroupLayout,
    ledger: ResourceLedger,
    health: Arc<GpuHealth>,
    /// Đã báo mất device cho sổ.
    lost_noted: bool,
    /// Kết quả GPU của từng thao tác đã nhận, chờ công bố (theo texture: huỷ bỏ được O(1) khấu hao).
    results: ByTexture<(TextureOp, Result<(), TextureFailure>)>,
    /// Lỗi giả lập cho các thao tác được nhận kế tiếp, cũ trước. Chỉ headless đặt, trong lúc gọi; ngoài lúc đó luôn rỗng.
    injected: VecDeque<TextureFailure>,
    /// Mốc submit, tiến độ GPU và byte upload chờ.
    marks: SubmitMarks,
    /// Bộ đệm dùng lại của các lần nạp lớn.
    pub(super) uploads: UploadRing,
    /// Số lần kho được biết GPU rảnh nhờ **chờ** nó (`gpu_idle`, `reclaim`, trần upload).
    #[cfg(test)]
    idles: u64,
    /// Đang giữ kết quả GPU lại ([`Self::withhold_results`]).
    #[cfg(test)]
    withheld: bool,
}

/// Số hiệu mốc submit của một bộ vẽ và tiến độ GPU theo mốc (`changes/WP-T3.md` 4.4), thuần CPU. Mỗi submit của khung và
/// mỗi lần chờ GPU thành công cấp một số tăng dần; việc xảy ra bây giờ chỉ chắc chắn nằm trong submit [`next`](Self::next).
#[derive(Debug, Default)]
pub(super) struct SubmitMarks {
    /// Mốc đã cấp gần nhất.
    issued: u64,
    /// Ô tiến độ của thế hệ device này: mốc lớn nhất mà GPU đã báo xong. Callback chỉ ghi vào đây, không chạm sổ.
    progress: Arc<AtomicU64>,
    /// Byte đã đưa cho `write_texture` mà kho chưa biết là GPU đã chép xong (bản sao staging của wgpu): (mốc, byte),
    /// mốc tăng ngặt, nên số cặp ≤ số submit chưa rút cộng một.
    uploads: VecDeque<(u64, u64)>,
    /// Tổng byte của `uploads`. Sau mọi lời gọi ≤ `max(MAX_PENDING_UPLOAD_BYTES, cỡ lần ghi cuối)`: một lần ghi lớn
    /// hơn trần được nhận khi không còn gì chờ (khi đó bằng đúng lần ghi đó).
    upload_total: u64,
}

impl SubmitMarks {
    /// Mốc của submit kế tiếp: submit đầu tiên chắc chắn chứa mọi việc đã ghi tới lúc này.
    pub(super) fn next(&self) -> u64 {
        self.issued + 1
    }

    /// Mốc của submit gần nhất (0: chưa có).
    pub(super) fn issued(&self) -> u64 {
        self.issued
    }

    /// Vừa submit: cấp mốc cho nó.
    pub(super) fn issue(&mut self) -> u64 {
        self.issued += 1;
        self.issued
    }

    /// Ô mà callback của submit ghi mốc vào bằng `fetch_max`.
    pub(super) fn cell(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.progress)
    }

    /// Ghi nhận một lần ghi `bytes` byte, chờ submit kế tiếp.
    pub(super) fn add_upload(&mut self, bytes: u64) {
        let mark = self.next();
        match self.uploads.back_mut() {
            Some((last, total)) if *last == mark => *total += bytes,
            _ => self.uploads.push_back((mark, bytes)),
        }
        self.upload_total += bytes;
    }

    /// Lần ghi `incoming` byte có đưa byte chờ vượt trần không. Không còn gì chờ ⇒ không, dù `incoming` lớn hơn trần.
    pub(super) fn over_cap(&self, incoming: u64) -> bool {
        self.upload_total > 0
            && self.upload_total.saturating_add(incoming) > MAX_PENDING_UPLOAD_BYTES
    }

    /// GPU đã xong mọi submit tới `mark`: bỏ các khoản upload của chúng.
    fn finish_uploads(&mut self, mark: u64) {
        while let Some(&(at, bytes)) = self.uploads.front() {
            if at > mark {
                break;
            }
            self.uploads.pop_front();
            self.upload_total -= bytes;
        }
    }

    /// Còn byte chờ GPU không: của texture đã huỷ (`ledger`) hoặc của upload.
    pub(super) fn waiting(&self, ledger: &ResourceLedger) -> bool {
        self.upload_total > 0 || ledger.pending_release() > 0
    }

    /// Phần CPU của lần rút tiến độ: đọc ô, trả về sổ mọi byte có mốc đã xong, bỏ upload đã xong. Trả số byte GPU
    /// vừa rời sổ.
    pub(super) fn drain(&mut self, ledger: &mut ResourceLedger) -> u64 {
        let done = self.progress.load(Ordering::Acquire);
        self.finish(done, ledger)
    }

    /// GPU đã xong mọi submit tới `mark`. Trả số byte GPU vừa rời sổ.
    pub(super) fn finish(&mut self, mark: u64, ledger: &mut ResourceLedger) -> u64 {
        self.finish_uploads(mark);
        let epoch = ledger.epoch();
        ledger.complete_up_to(epoch, mark)
    }

    /// Mất device: không còn upload nào chờ. Ô mới, nên callback muộn của thế hệ cũ ghi vào ô không ai đọc.
    pub(super) fn device_lost(&mut self) {
        self.uploads.clear();
        self.upload_total = 0;
        self.progress = Arc::default();
    }

    /// Tổng byte upload chờ (test).
    #[cfg(test)]
    pub(super) fn upload_total(&self) -> u64 {
        self.upload_total
    }
}

/// Trần byte upload chờ submit (Codex wpt2-r2 #2). `write_texture` chép dữ liệu vào bộ đệm staging
/// của wgpu; staging chỉ được trả sau lần submit kế tiếp **và** khi GPU chép xong. Không có trần
/// thì 1.024 lần ghi toàn vùng một texture 1024² trước một lần `render` giữ 4 GiB staging. Chọn
/// 64 MiB = một texture 4096² (cỡ lớn thường gặp): tải vài ảnh lớn mỗi khung không bao giờ phải chờ,
/// còn ghi dồn dập thì cứ khoảng 64 MiB kho submit và chờ GPU một lần ([`make_room_for_upload`]).
/// Trần chặn tổng byte chờ tích lại, không chặn cỡ một lần ghi: không còn gì chờ thì một lần ghi
/// lớn hơn trần (vd. ảnh 8192² = 256 MiB) vẫn được nhận nguyên, nên giới hạn thực tế là
/// `max(64 MiB, cỡ một lần ghi)`. Staging **không** nằm trong `ResourceBudget` (ngân sách chỉ tính
/// byte của texture).
pub(crate) const MAX_PENDING_UPLOAD_BYTES: u64 = 64 << 20;

impl TextureStore {
    /// Kho rỗng của `device`, texture có cạnh tối đa `max_dimension`, theo dõi `health` của device.
    pub(crate) fn new(device: &wgpu::Device, max_dimension: u32, health: Arc<GpuHealth>) -> Self {
        let ledger = ResourceLedger::new(ResourceBudget::default());
        Self {
            textures: Textures::new(next_renderer_id(), max_dimension, &ledger),
            layout: image_texture_layout(device),
            ledger,
            health,
            lost_noted: false,
            results: ByTexture::default(),
            injected: VecDeque::new(),
            marks: SubmitMarks::default(),
            uploads: UploadRing::new(),
            #[cfg(test)]
            idles: 0,
            #[cfg(test)]
            withheld: false,
        }
    }

    /// Byte GPU của texture trong sổ (`used`).
    pub(crate) fn bytes(&self) -> u64 {
        self.ledger.used()
    }

    /// Phần của [`bytes`](Self::bytes) thuộc texture đã huỷ, còn chờ GPU.
    pub(super) fn pending_release(&self) -> u64 {
        self.ledger.pending_release()
    }

    /// Phần của [`bytes`](Self::bytes) thuộc texture chưa huỷ (kể cả `Pending` và `Failed`).
    pub(super) fn live_bytes(&self) -> u64 {
        self.bytes().saturating_sub(self.pending_release())
    }

    /// Cạnh tối đa của texture.
    pub(crate) fn max_dimension(&self) -> u32 {
        self.textures.max_dimension()
    }

    /// Device đã mất chưa (callback mất device đã chạy). Chỉ đọc, không báo sổ; một lần đọc nguyên tử.
    pub(crate) fn device_lost(&self) -> bool {
        self.health.is_lost()
    }

    /// Lý do mất device nếu đã mất (device còn: một lần đọc nguyên tử, không cấp phát). Chỉ đọc, không báo sổ.
    pub(crate) fn lost_message(&self) -> Option<String> {
        self.health.lost_message()
    }

    /// Ghi nhận mất device như callback của wgpu, dù device thật vẫn chạy: test, và kịch bản headless.
    pub(crate) fn simulate_device_lost(&self) {
        self.health.record_lost("simulated");
    }

    /// Tình trạng device mà callback của wgpu ghi vào (chỉ test: `frame_fault` kiểm callback đã chạy).
    #[cfg(test)]
    pub(crate) fn health(&self) -> Arc<GpuHealth> {
        Arc::clone(&self.health)
    }

    /// Mất device ⇒ `Error::DeviceLost` (sổ được báo một lần). Gọi **trước** mọi việc chạm device.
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
            self.uploads.clear();
            self.ledger.device_lost();
        }
    }

    /// Kết quả của một lời gọi tạo, cập nhật hay chờ GPU. Lỗi mà device đã mất (kể cả mất **giữa** lời gọi) thì ghi
    /// nhận ngay ở đây (L3): byte chờ không ở lại tới lời gọi sau.
    fn noting_loss<T>(&mut self, result: Result<T, Error>) -> Result<T, Error> {
        if result.is_err() && self.device_lost() {
            self.note_lost();
        }
        result
    }

    /// Ngân sách của sổ cho lời gọi này: phần ngân sách bộ vẽ chưa dùng bởi tài nguyên khác.
    fn fit_budget(&mut self, budget: ResourceBudget) {
        self.ledger.set_budget(budget);
        self.ledger.apply_budget();
    }

    /// Trước một lần nạp `size` texel sẽ cấp thêm `gpu` byte texture: vòng chỉ được giữ phần ngân sách còn dư sau đó, và nếu nó
    /// chưa có bộ đệm sẵn sàng thì hỏi GPU một lần (không chờ) trước khi tạo thêm.
    fn prepare_upload(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
        gpu: u64,
    ) -> Result<(), Error> {
        let s = self.ledger.snapshot();
        let used = s.used.saturating_add(gpu);
        self.uploads
            .set_room(s.budget.max_gpu_bytes.saturating_sub(used));
        if self.uploads.wants_progress(size) {
            self.poll_progress(device);
            self.check_health()?;
        }
        Ok(())
    }

    /// Vòng vừa submit một lần nạp: cấp mốc cho submit đó như cho khung.
    fn note_upload(&mut self, queue: &wgpu::Queue) {
        if self.uploads.take_sent() {
            self.note_submit(queue);
        }
    }

    /// Byte bộ đệm nạp đang giữ. Không nằm trong [`bytes`](Self::bytes).
    pub(super) fn upload_bytes_held(&self) -> u64 {
        self.uploads.bytes()
    }

    /// Cuối khung hay điểm kiểm ngoài khung: vòng chỉ giữ tối đa `room` byte, và thả hết khi rảnh lâu. Chỉ đọc `now` khi vòng
    /// còn giữ gì.
    pub(super) fn fit_uploads(&mut self, room: u64, now: impl FnOnce() -> Instant) {
        self.uploads.set_room(room);
        if self.uploads.bytes() > 0 {
            self.uploads.tick(now());
        }
    }

    /// Đổi `failures` với hàng đợi lỗi giả lập.
    pub(crate) fn swap_failures(&mut self, failures: &mut VecDeque<TextureFailure>) {
        std::mem::swap(&mut self.injected, failures);
    }

    /// Kết quả của một thao tác vừa được nhận: lỗi GPU thật nếu có, không thì lỗi giả lập kế tiếp. Lỗi thật không tiêu lỗi giả lập.
    fn outcome(&mut self, scope: Option<ScopeErrors>) -> Result<(), TextureFailure> {
        scope.map_or(Ok(()), |errors| self.classify(&errors))?;
        self.injected.pop_front().map_or(Ok(()), Err)
    }

    /// Kết quả GPU của một thao tác từ error scope của chính nó; mất device thắng mọi loại khác.
    fn classify(&self, errors: &ScopeErrors) -> Result<(), TextureFailure> {
        if self.health.lost_message().is_some() {
            Err(TextureFailure::DeviceLost)
        } else if errors.out_of_memory {
            Err(TextureFailure::OutOfMemory)
        } else if errors.validation.is_some() {
            Err(TextureFailure::Validation)
        } else {
            Ok(())
        }
    }

    /// Tạo texture từ `image` (premultiplied tuyến tính). Lỗi CPU (kích thước, ngân sách `budget`,
    /// mất device) trả `Err`; lỗi GPU thành `Failed` ở lần công bố kế tiếp.
    ///
    /// Thiếu ngân sách GPU, hoặc lần ghi sẽ đưa byte upload chờ vượt trần, thì trước hết kho rút tiến độ GPU
    /// (`poll_progress`, không chờ): byte mà GPU đã xong về sổ, kể cả khi lời gọi sau đó vẫn bị từ chối.
    ///
    /// Ngoài việc đó, lỗi trả về không đổi gì, trừ một ngoại lệ (Codex wpt2-r2 #1): bị từ chối vì ngân sách mà
    /// [`reclaim_would_fit`](Self::reclaim_would_fit) (chỉ thiếu GPU, byte của texture đã huỷ đang
    /// chờ đủ bù, CPU tạm vừa) thì kho chờ GPU (có hạn, `GPU_WAIT_LIMIT`), trả các byte đó về sổ rồi
    /// thử lại một lần. Nếu lần thử lại vẫn lỗi (không cấp được bộ đệm nhân alpha, bảng đầy, mất
    /// device giữa chừng), byte đã trả không quay lại: `bytes()` đã giảm. Hết hạn chờ ⇒ `Budget`,
    /// không gì đổi. Không vừa điều kiện ⇒ không chờ.
    pub(crate) fn create(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        budget: ResourceBudget,
        image: &DecodedImage,
    ) -> Result<TextureHandle, Error> {
        self.check_health()?;
        self.fit_budget(budget);
        let incoming = upload_bytes((image.width(), image.height()));
        if self.marks.over_cap(incoming) || self.gpu_shortage(image).is_some() {
            self.poll_progress(device);
            // Chính lần rút có thể là chỗ thấy mất device: báo nó, không báo `Budget`.
            self.check_health()?;
        }
        self.prepare_upload(device, (image.width(), image.height()), incoming)?;
        let made = match self.try_create(device, queue, image) {
            // Byte của texture đã huỷ chỉ về khi GPU xong: chờ một lần rồi thử lại, chỉ khi việc đó
            // làm yêu cầu vừa ngân sách.
            Err(Error::Budget(_)) if self.reclaim_would_fit(image) => self
                .reclaim(device, queue)
                .and_then(|_| self.try_create(device, queue, image)),
            other => other,
        };
        self.noting_loss(made).map(TextureOp::texture)
    }

    /// [`create`](Self::create) rồi phân giải riêng texture đó: `Ok` ⇒ đã `Ready`. GPU báo lỗi ⇒ `Err`
    /// ([`failure_error`](Self::failure_error)) và kho tự huỷ texture: người gọi không có tay cầm để huỷ; byte của nó
    /// chờ GPU như mọi lần huỷ.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn create_blocking(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        budget: ResourceBudget,
        image: &DecodedImage,
    ) -> Result<TextureHandle, Error> {
        let texture = self.create(device, queue, budget, image)?;
        match self.settle_one(texture)? {
            TextureStatus::Failed(failure) => {
                self.destroy(texture)?;
                Err(self.failure_error(failure))
            }
            _ => Ok(texture),
        }
    }

    /// Lấy lại byte của texture đã huỷ có làm `image` vừa ngân sách không: đang thiếu ngân sách GPU,
    /// phần thiếu ≤ byte chờ trả (`pending_release`), và CPU tạm của ảnh vừa ngân sách CPU (chờ GPU
    /// không trả được CPU). Chỉ đọc sổ; quét alpha của ảnh chỉ khi hai điều kiện GPU đã đúng.
    fn reclaim_would_fit(&self, image: &DecodedImage) -> bool {
        let Some(bytes) = self.gpu_shortage(image) else {
            return false;
        };
        let s = self.ledger.snapshot();
        let fits_after = s
            .used
            .saturating_sub(s.pending_release)
            .checked_add(bytes)
            .is_some_and(|total| total <= s.budget.max_gpu_bytes);
        s.pending_release > 0
            && fits_after
            && s.cpu_reserved
                .checked_add(scratch_bytes(image))
                .is_some_and(|total| total <= s.budget.max_cpu_bytes)
    }

    /// Cỡ GPU của `image` nếu ngân sách hiện còn không đủ cho nó; `None` khi vừa, hoặc khi cỡ ảnh không hợp lệ.
    fn gpu_shortage(&self, image: &DecodedImage) -> Option<u64> {
        let bytes = texture_bytes(image.width(), image.height(), self.max_dimension()).ok()?;
        let s = self.ledger.snapshot();
        let short = s
            .used
            .checked_add(bytes)
            .is_none_or(|total| total > s.budget.max_gpu_bytes);
        short.then_some(bytes)
    }

    /// Khung vừa được submit: cấp mốc cho nó. Còn byte chờ thì đăng ký để GPU báo mốc khi xong; callback chỉ ghi ô tiến
    /// độ, byte về ở [`drain_progress`](Self::drain_progress). Không còn byte chờ, hoặc đã mất device ⇒ không đăng ký.
    pub(crate) fn note_submit(&mut self, queue: &wgpu::Queue) {
        let mark = self.marks.issue();
        if self.device_lost() || !self.marks.waiting(&self.ledger) {
            return;
        }
        let cell = self.marks.cell();
        queue.on_submitted_work_done(move || {
            cell.fetch_max(mark, Ordering::Release);
        });
    }

    /// Lần thử vẽ bị bỏ trước submit vì ngân sách: còn byte của texture đã huỷ thì gửi một submit rỗng, để các byte đó vẫn
    /// có mốc và callback của lần trước được chạy. Không chờ, không `poll`. Thiếu nó, byte chờ làm khung bị từ chối, và khung
    /// bị từ chối làm byte chờ mãi (issue #276). Chính lần submit này có thể vừa chạy callback của lần trước, nên đọc tiến độ
    /// ngay: để tới lần thử sau thì vòng lặp có thể đã dừng vì lỗi liên tiếp (issue #281). Người gọi kiểm lại ngân sách.
    pub(super) fn submit_release(&mut self, queue: &wgpu::Queue) {
        if self.device_lost() || self.ledger.pending_release() == 0 {
            return;
        }
        queue.submit([]);
        self.note_submit(queue);
        self.marks.drain(&mut self.ledger);
    }

    /// Hỏi GPU mà không chờ, rồi [`drain_progress`](Self::drain_progress). Chỉ cho lời gọi tạo hay cập nhật đang thiếu chỗ:
    /// đầu khung và lượt phát không được `poll` (W-7, issue #266). Không còn byte chờ ⇒ không `poll`.
    pub(super) fn poll_progress(&mut self, device: &wgpu::Device) {
        if !self.device_lost() && self.marks.waiting(&self.ledger) {
            // Lỗi duy nhất đáng kể là mất device; `drain_progress` đọc nó ngay sau đây.
            let _ = poll_checked(device, &self.health, wgpu::PollType::Poll);
        }
        self.drain_progress();
    }

    /// Xử lý tiến độ GPU đã được báo: byte (của texture đã huỷ, của upload) có submit đã xong rời sổ. Không gọi wgpu:
    /// callback ghi ô tiến độ chạy trong lần submit sau đó của khung, hoặc trong một lần `poll` của kho. Mất device đã được
    /// báo ⇒ ghi nhận, mọi byte chờ về 0. Người gọi giữ khoá GPU (offscreen).
    pub(crate) fn drain_progress(&mut self) {
        if self.device_lost() {
            self.note_lost();
        } else {
            self.marks.drain(&mut self.ledger);
        }
    }

    /// Còn byte của texture đã huỷ chờ GPU: chờ GPU rảnh (có hạn `GPU_WAIT_LIMIT`) rồi trả chúng về
    /// (`true`). Không có gì để trả ⇒ `false`, không chờ. Mất device ⇒ `Error::DeviceLost`; hết hạn ⇒
    /// `Error::Budget`; cả hai không đổi gì.
    pub(crate) fn reclaim(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<bool, Error> {
        if self.ledger.pending_release() == 0 {
            return Ok(false);
        }
        self.check_health()?;
        let waited = wait_idle(device, queue, &self.health);
        self.noting_loss(waited)?;
        self.marks.issue();
        self.gpu_idle();
        Ok(true)
    }

    fn try_create(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &DecodedImage,
    ) -> Result<TextureOp, Error> {
        let size = (image.width(), image.height());
        let incoming = upload_bytes(size);
        let mut scope = None;
        let mut waited = false;
        let health = &self.health;
        let bind = &self.layout;
        let marks = &mut self.marks;
        let uploads = &mut self.uploads;
        let op = self
            .textures
            .create(&mut self.ledger, &NoPins, image, |bytes| {
                fault::hit(fault::Point::Prepare, device);
                if let Some(message) = health.lost_message() {
                    return Err(lost(&message));
                }
                // Bước cuối có thể lỗi (hết hạn chờ GPU): chưa có đối tượng GPU nào.
                waited = make_room_for_upload(device, queue, health, marks, incoming)?;
                if waited {
                    marks.issue();
                }
                let (texture, mut errors) = with_frame_scopes(device, || {
                    GpuTexture::make(device, queue, uploads, bind, size, bytes)
                });
                fault::scope(fault::Point::Make, &mut errors);
                marks.add_upload(incoming);
                scope = Some(errors);
                Ok(texture)
            })?;
        if waited {
            self.gpu_idle();
        }
        self.note_upload(queue);
        let result = self.outcome(scope);
        self.results.push(op.texture(), (op, result));
        Ok(op)
    }

    /// Thay vùng kích thước `image` tại `origin`. Lỗi CPU (tay cầm, `Failed`, vùng, trần thao tác
    /// chờ, ngân sách CPU tạm, mất device) trả `Err` và không đổi gì; được nhận ⇒ `Pending`, revision
    /// +1. Còn byte upload chờ mà lần ghi sẽ đưa tổng vượt [`MAX_PENDING_UPLOAD_BYTES`] thì trước đó kho rút tiến độ GPU,
    /// và nếu vẫn vượt thì submit rồi chờ GPU (có hạn); hết hạn ⇒ `Budget`, không đổi gì khác.
    pub(crate) fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        budget: ResourceBudget,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        self.check_health()?;
        self.fit_budget(budget);
        let incoming = upload_bytes((image.width(), image.height()));
        if self.marks.over_cap(incoming) {
            self.poll_progress(device);
            self.check_health()?;
        }
        self.prepare_upload(device, (image.width(), image.height()), 0)?;
        let mut scope = None;
        let mut waited = false;
        let health = &self.health;
        let over_cap = self.marks.over_cap(incoming);
        let marks = &mut self.marks;
        let uploads = &mut self.uploads;
        let updated = self.textures.update(
            &mut self.ledger,
            &NoPins,
            texture,
            origin,
            image,
            // Giai đoạn có thể lỗi: không nhận phần GPU; đọc sức khoẻ device, rồi đẩy upload chờ
            // submit nếu lần ghi này làm chúng vượt trần (hết hạn chờ ⇒ `Budget`, không gì đổi).
            |_, _| {
                fault::hit(fault::Point::Prepare, device);
                match health.lost_message() {
                    Some(message) => Err(lost(&message)),
                    None if over_cap => wait_idle(device, queue, health).map(|()| true),
                    None => Ok(false),
                }
            },
            |gpu, region, bytes, flushed| {
                waited = flushed;
                if flushed {
                    marks.issue();
                }
                marks.add_upload(incoming);
                let ((), mut errors) =
                    with_frame_scopes(device, || gpu.write(device, queue, uploads, region, bytes));
                fault::scope(fault::Point::ApplyAfterWrite, &mut errors);
                scope = Some(errors);
            },
        );
        let op = self.noting_loss(updated)?;
        if waited {
            self.gpu_idle();
        }
        self.note_upload(queue);
        let result = self.outcome(scope);
        self.results.push(op.texture(), (op, result));
        Ok(())
    }

    /// [`update`](Self::update) rồi phân giải riêng texture đó, gồm mọi cập nhật còn chờ của nó: `Err` là lỗi của thao tác
    /// hỏng **đầu tiên** theo thứ tự nhận (L2), có thể không phải của lần ghi này. Lỗi sau khi đã nhận không hoàn tác:
    /// texture ở `Failed` (R2).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn update_blocking(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        budget: ResourceBudget,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        self.update(device, queue, budget, texture, origin, image)?;
        match self.settle_one(texture)? {
            TextureStatus::Failed(failure) => Err(self.failure_error(failure)),
            _ => Ok(()),
        }
    }

    /// Lỗi mà bản blocking trả cho một texture `Failed`: hết bộ nhớ ⇒ `Budget`, validation ⇒ `Device`, mất device ⇒
    /// `DeviceLost`.
    #[cfg(not(target_arch = "wasm32"))]
    fn failure_error(&self, failure: TextureFailure) -> Error {
        match failure {
            TextureFailure::OutOfMemory => {
                Error::Budget("the GPU ran out of memory for a texture operation".into())
            }
            TextureFailure::Validation => {
                Error::Device("GPU validation error in a texture operation".into())
            }
            TextureFailure::DeviceLost => lost(&self.lost_message().unwrap_or_default()),
        }
    }

    /// Huỷ `texture` ở mọi trạng thái, kể cả sau mất device (`Ok`). Byte về sổ khi GPU xong submit kế tiếp và kho xử lý
    /// tiến độ đó (`drain_progress`, `gpu_idle`), hoặc ngay nếu device đã mất. O(1) khấu hao theo số texture (Codex wpt2-r2
    /// #4): không quét kết quả chờ, bản ghi damage hay hàng chờ GPU của sổ.
    pub(crate) fn destroy(&mut self, texture: TextureHandle) -> Result<(), Error> {
        let destroyed = self
            .textures
            .destroy(&mut self.ledger, texture, self.marks.next())?;
        // Mỗi thao tác được nhận vào danh sách chờ của texture đúng lúc kết quả của nó vào `results`
        // (cập nhật có `apply` panic rời cả hai), và `settle` lấy hết cả hai: số kết quả của texture
        // trong `results` bằng số thao tác nó còn chờ (lần nén của `ByTexture` kiểm lại).
        let pending = destroyed.pending_ops();
        destroyed
            .release(&mut self.ledger)
            .map_err(|rejected| rejected.error)?;
        // `resolve` bỏ mọi kết quả của texture đã huỷ: bỏ ngay, không giữ tới lần phân giải.
        self.results.remove(texture, pending);
        // Device còn sống: khoản vừa nộp chờ submit kế tiếp, chưa có, nên bảo trì (quét mọi khoản
        // chờ GPU của sổ) không trả được gì cho nó. Device đã mất: mọi khoản chờ đều
        // xong, bảo trì trả hết (hàng chờ rỗng sau đó, nên vẫn O(1) khấu hao).
        if self.health.lost_message().is_some() {
            self.note_lost();
            self.ledger.maintain();
        }
        Ok(())
    }

    /// Thông tin của `texture`; mất device ⇒ `Error::DeviceLost`.
    pub(crate) fn info(&self, texture: TextureHandle) -> Result<TextureInfo, Error> {
        if let Some(message) = self.health.lost_message() {
            return Err(lost(&message));
        }
        self.textures.info(texture)
    }

    /// Trạng thái của `texture`; mất device ⇒ `Error::DeviceLost`, kể cả với tay cầm chết (L1). Chỉ đọc, không báo sổ.
    pub(crate) fn status(&self, texture: TextureHandle) -> Result<TextureStatus, Error> {
        if let Some(message) = self.health.lost_message() {
            return Err(lost(&message));
        }
        self.textures.status(texture)
    }

    /// Chờ GPU xong mọi việc đã gửi, không hạn (lượt đọc ảnh của offscreen). Không submit, không báo sổ. Mất device trong
    /// lúc chờ ⇒ `Error::DeviceLost`.
    pub(crate) fn wait_submitted(&self, device: &wgpu::Device) -> Result<(), Error> {
        poll_checked(device, &self.health, wgpu::PollType::wait_indefinitely())
    }

    /// Phân giải kết quả GPU của mọi thao tác đã nhận (mất device ⇒ `DeviceLost` cho các kết quả còn `Ok`).
    /// Chuyển trạng thái vào hàng báo cáo ([`next_report`](Self::next_report)); bản ghi damage ở nguyên.
    /// Không còn kết quả nào chờ thì không làm gì.
    pub(crate) fn settle(&mut self) {
        #[cfg(test)]
        if self.withheld {
            return;
        }
        let results = self.results.take();
        self.resolve_all(results);
    }

    /// Như [`settle`](Self::settle) nhưng chỉ cho `texture`; kết quả của texture khác vẫn chờ. Trả trạng thái sau đó.
    #[cfg(not(target_arch = "wasm32"))]
    fn settle_one(&mut self, texture: TextureHandle) -> Result<TextureStatus, Error> {
        // Số kết quả của texture bằng số thao tác nó còn chờ (xem `destroy`).
        let pending = self.textures.pending_ops(texture)?;
        let results = self.results.take_of(texture, pending);
        self.resolve_all(results);
        self.textures.status(texture)
    }

    /// Phân giải `results`, theo thứ tự nhận.
    fn resolve_all(&mut self, results: Vec<(TextureOp, Result<(), TextureFailure>)>) {
        let lost = self.device_lost();
        if lost {
            self.note_lost();
        }
        for (op, result) in results {
            let result = if lost {
                result.and(Err(TextureFailure::DeviceLost))
            } else {
                result
            };
            self.textures.resolve(op, result);
        }
    }

    /// Cỡ (texel) của `texture` nếu vẽ được: tay cầm sống, của chính kho này, chưa `Failed` (S2). `Pending` vẽ được: lệnh
    /// vẽ đứng sau mọi lần ghi đã nhận trong hàng đợi GPU.
    pub(super) fn drawable(&self, texture: TextureHandle) -> Option<(u32, u32)> {
        let info = self.textures.info(texture).ok()?;
        match info.status {
            TextureStatus::Pending | TextureStatus::Ready => Some((info.width, info.height)),
            TextureStatus::Failed(_) => None,
        }
    }

    /// Layout nhóm 0 của pipeline ảnh.
    pub(super) fn bind_layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    /// Gắn `texture` vào nhóm 0 của `pass`; `false` (không gắn gì) nếu tay cầm không còn sống.
    pub(super) fn bind(&self, pass: &mut wgpu::RenderPass<'_>, texture: TextureHandle) -> bool {
        self.textures.gpu(texture).map(|gpu| gpu.bind(pass)).is_ok()
    }

    /// `true`: giữ mọi kết quả GPU ở trạng thái chờ, như khi chúng chưa tới lúc vẽ (web); `false`: thôi giữ.
    #[cfg(test)]
    pub(crate) fn withhold_results(&mut self, withheld: bool) {
        self.withheld = withheld;
    }

    /// Phân giải mọi thao tác rồi lấy mọi chuyển trạng thái chưa báo, kể cả của lần phân giải trước. Không submit, không
    /// chờ GPU. Mất device mà không còn gì để báo ⇒ `Error::DeviceLost`.
    pub(crate) fn flush(&mut self) -> Result<Vec<(TextureHandle, TextureStatus)>, Error> {
        self.settle();
        let until = self.report_mark();
        let changes: Vec<_> = std::iter::from_fn(|| self.next_report(until))
            .map(|change| (change.texture, change.status))
            .collect();
        if changes.is_empty() {
            self.check_health()?;
        }
        Ok(changes)
    }

    /// Lấy bản ghi damage do tài nguyên. Gọi **sau** [`settle`](Self::settle): texture vừa `Failed` ghi thêm
    /// một mục, và khung bỏ ảnh của nó phải thấy mục đó.
    pub(crate) fn take_damage(&mut self) -> Vec<ResourceDamage> {
        self.textures.take_damage()
    }

    /// Mốc của hàng báo cáo lúc này (xem `Textures::report_mark`).
    pub(crate) fn report_mark(&self) -> u64 {
        self.textures.report_mark()
    }

    /// Còn việc cho một lượt phát sau mốc `after`: kết quả chưa phân giải, hoặc báo cáo ghi sau mốc đó.
    pub(crate) fn has_turn_work(&self, after: u64) -> bool {
        !self.results.is_empty() || self.textures.has_report_after(after)
    }

    /// Báo cáo trạng thái kế tiếp tới mốc `until` (xem `Textures::next_report`).
    pub(crate) fn next_report(&mut self, until: u64) -> Option<StatusChange> {
        self.textures.next_report(until)
    }

    /// GPU đã xong mọi việc đã submit (người gọi vừa chờ nó): byte của texture huỷ **trước** submit cuối, và của upload
    /// trước nó, về. Không cấp mốc: texture huỷ sau submit cuối vẫn chờ (B1).
    pub(crate) fn gpu_idle(&mut self) {
        #[cfg(test)]
        {
            self.idles += 1;
        }
        let mark = self.marks.issued;
        self.marks.finish(mark, &mut self.ledger);
    }

    /// Byte upload chờ submit (chỉ test).
    #[cfg(test)]
    pub(crate) fn upload_pending(&self) -> u64 {
        self.marks.upload_total()
    }

    /// Số lần GPU đã được biết là rảnh (chỉ test: kiểm có chờ GPU hay không).
    #[cfg(test)]
    pub(crate) fn idle_count(&self) -> u64 {
        self.idles
    }

    /// Phần GPU của `texture` (chỉ test: đọc ngược nội dung).
    #[cfg(test)]
    pub(crate) fn gpu_texture(&self, texture: TextureHandle) -> Result<&wgpu::Texture, Error> {
        self.textures.gpu(texture).map(GpuTexture::texture)
    }

    /// `content_revision` của `texture` (chỉ test).
    #[cfg(test)]
    pub(crate) fn revision(&self, texture: TextureHandle) -> Result<u64, Error> {
        self.textures.revision(texture)
    }

    /// Số texture sống.
    pub(crate) fn len(&self) -> usize {
        self.textures.len()
    }

    /// Ảnh chụp sổ (chỉ test).
    #[cfg(test)]
    pub(crate) fn ledger(&self) -> &ResourceLedger {
        &self.ledger
    }

    /// Các cột số của bảng 3.3 `changes/WP-T3.md` lúc này, với `texture` là texture đang xét (chỉ test).
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn observe(&self, texture: TextureHandle) -> Observed {
        let pending = self.ledger.pending_release();
        Observed {
            revision: self.textures.revision(texture).ok(),
            latest: self.textures.last_revision(),
            damage: self.textures.damage_len(),
            live: self.ledger.used() - pending,
            pending,
            noted: self.lost_noted,
            waits: self.idles,
        }
    }

    /// Độ dài vật lý của kết quả GPU và bản ghi damage chờ công bố (chỉ test: kiểm metadata bị
    /// chặn; gồm cả phần tử của texture đã huỷ chưa nén).
    #[cfg(test)]
    pub(crate) fn metadata_len(&self) -> (usize, usize) {
        (self.results.footprint(), self.textures.damage_footprint())
    }
}

/// Xem [`TextureStore::observe`].
#[cfg(all(test, not(target_arch = "wasm32")))]
#[derive(Debug, Clone, Copy)]
pub(crate) struct Observed {
    revision: Option<u64>,
    /// Revision lớn nhất kho đã cấp.
    latest: u64,
    damage: usize,
    live: u64,
    pending: u64,
    noted: bool,
    waits: u64,
}

/// Thay đổi giữa hai lần quan sát: (revision hay `None` khi tay cầm chết, số mục damage, byte sống, byte chờ trả, đã ghi
/// nhận mất device, số lần chờ GPU).
#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) type Change = (Option<i64>, i64, i64, i64, bool, u64);

#[cfg(all(test, not(target_arch = "wasm32")))]
impl Observed {
    /// Mốc để so một texture **chưa tạo** với chính nó sau khi tạo: revision đánh số chung cả kho.
    pub(crate) fn before_create(self) -> Self {
        Self {
            revision: Some(self.latest),
            ..self
        }
    }

    pub(crate) fn since(self, before: Self) -> Change {
        let diff = |after: u64, before: u64| after.cast_signed() - before.cast_signed();
        (
            self.revision
                .map(|r| diff(r, before.revision.expect("the handle was live before"))),
            diff(self.damage as u64, before.damage as u64),
            diff(self.live, before.live),
            diff(self.pending, before.pending),
            self.noted,
            self.waits - before.waits,
        )
    }
}

pub(super) fn lost(message: &str) -> Error {
    Error::DeviceLost(message.to_owned())
}

/// Phần GPU của một texture, **kín** trong module con này (Codex wpt2-r2 #6).
///
/// `wgpu::Texture` là `Clone` (đếm tham chiếu), nên không kiểu nào chặn được bản sao của chính nó.
/// Thay vào đó: trường của `GpuTexture` riêng của module con, và ngoài `cfg(test)` không phương thức
/// nào trả `&wgpu::Texture` hay bind group (cũng giữ texture); phần còn lại của crate (kể cả phần còn lại của tệp này) chỉ
/// tạo, ghi, gắn vào render pass và thả nó, không cầm được tay cầm GPU để chép. `GpuTexture` không `Clone` (nên không `Copy`): kiểm
/// lúc biên dịch ngay dưới. Giới hạn: bên trong module con (`make`, `write`), `self.texture.clone()` vẫn
/// biên dịch được; phần đó giữ bằng review.
mod sealed {
    use super::super::uploads::{UploadRing, extent};
    use super::{PixelRegion, TEXTURE_FORMAT, USAGE, fault};

    /// Phần GPU của một texture. Chỉ kho giữ.
    pub(super) struct GpuTexture {
        texture: wgpu::Texture,
        /// Nhóm 0 của `image.wgsl`, tạo cùng texture nên lỗi thuộc đúng texture này.
        group: wgpu::BindGroup,
    }

    // Kiểm lúc biên dịch rằng `GpuTexture` không `Clone` (cách của `assert_not_impl_any!` trong
    // crate `static_assertions`): nếu nó `Clone`, cả hai impl cùng khớp, tham số `_` mơ hồ và crate
    // không biên dịch.
    const _: fn() = || {
        trait AmbiguousIfClone<A> {
            fn some_item() {}
        }
        impl<T: ?Sized> AmbiguousIfClone<()> for T {}
        #[allow(dead_code)]
        struct IsClone;
        impl<T: Clone> AmbiguousIfClone<IsClone> for T {}
        let _ = <GpuTexture as AmbiguousIfClone<_>>::some_item;
    };

    impl GpuTexture {
        /// Tạo texture `size` rồi ghi `bytes` (premultiplied) vào. Người gọi chạy nó trong error
        /// scope của lần tạo. `layout`: layout của bind group (`image_texture_layout`).
        pub(super) fn make(
            device: &wgpu::Device,
            queue: &wgpu::Queue,
            uploads: &mut UploadRing,
            bind: &wgpu::BindGroupLayout,
            size: (u32, u32),
            bytes: &[u8],
        ) -> Self {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("app texture"),
                size: extent(size),
                mip_level_count: fault::mips(fault::Point::Make),
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TEXTURE_FORMAT,
                usage: USAGE,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            fault::hit(fault::Point::Make, device);
            uploads.write(device, queue, texture.as_image_copy(), size, bytes);
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("app texture"),
                layout: bind,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                }],
            });
            Self { texture, group }
        }

        /// Ghi `bytes` vào vùng `region`. Người gọi chạy nó trong error scope của cập nhật.
        pub(super) fn write(
            &self,
            device: &wgpu::Device,
            queue: &wgpu::Queue,
            uploads: &mut UploadRing,
            region: PixelRegion,
            bytes: &[u8],
        ) {
            let target = wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: region.x,
                    y: region.y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            };
            let size = (region.width, region.height);
            uploads.write(device, queue, target, size, bytes);
            fault::hit(fault::Point::ApplyAfterWrite, device);
        }

        /// Gắn texture vào nhóm 0 của `pass`.
        pub(super) fn bind(&self, pass: &mut wgpu::RenderPass<'_>) {
            pass.set_bind_group(0, &self.group, &[]);
        }

        /// `wgpu::Texture` bên trong (chỉ test: đọc ngược nội dung).
        #[cfg(test)]
        pub(super) fn texture(&self) -> &wgpu::Texture {
            &self.texture
        }
    }
}

use sealed::GpuTexture;

/// Byte mà một lần `write_texture` vùng `size` chép vào staging của wgpu (RGBA8, hàng liền).
fn upload_bytes((width, height): (u32, u32)) -> u64 {
    u64::from(width) * u64::from(height) * BYTES_PER_TEXEL
}

/// Trước một lần ghi `incoming` byte: nếu nó đưa byte upload chờ vượt trần ([`SubmitMarks::over_cap`]), submit rồi chờ GPU
/// xong (có hạn, [`wait_idle`]) để wgpu trả staging, và trả `true`: người gọi cấp mốc cho submit đó. Ngược lại không làm
/// gì, `false`. Chờ không xong ⇒ lỗi của [`wait_idle`], không đổi gì.
pub(super) fn make_room_for_upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    health: &GpuHealth,
    marks: &SubmitMarks,
    incoming: u64,
) -> Result<bool, Error> {
    if !marks.over_cap(incoming) {
        return Ok(false);
    }
    wait_idle(device, queue, health)?;
    Ok(true)
}

/// `Device::poll` mà mất device là lỗi, không phải panic (issue #250). Khi driver báo mất device ngay trong lời gọi này
/// (Vulkan đọc hay chờ fence), wgpu 31 gọi callback mất device rồi **panic** thay vì trả `Err` (`handle_error_fatal` trong
/// `Device::poll`). Panic khi device còn sống thì ném tiếp. Ứng dụng build `panic = "abort"` vẫn sập ở đó, và panic hook vẫn chạy.
pub(super) fn poll_checked(
    device: &wgpu::Device,
    health: &GpuHealth,
    how: wgpu::PollType,
) -> Result<(), Error> {
    let polled = catch_unwind(AssertUnwindSafe(|| {
        let polled = device.poll(how);
        fault::hit(fault::Point::Poll, device);
        polled
    }));
    match polled {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(e)) => Err(wait_error(&e, health.lost_message())),
        Err(panic) => match health.lost_message() {
            Some(reason) => Err(lost(&reason)),
            None => resume_unwind(panic),
        },
    }
}

/// Hạn của một lần kho chờ GPU (thu hồi byte của texture đã huỷ, đẩy upload chờ submit). Lời gọi
/// đang giữ khoá GPU nên không được chờ vô hạn.
const GPU_WAIT_LIMIT: Duration = Duration::from_secs(10);

/// Submit rồi đợi GPU xong mọi việc đã gửi (kể cả bản chép đang chờ của `write_texture`), tối đa
/// [`GPU_WAIT_LIMIT`]. Không xong ⇒ [`wait_error`].
pub(super) fn wait_idle(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    health: &GpuHealth,
) -> Result<(), Error> {
    queue.submit([]);
    let how = wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(GPU_WAIT_LIMIT),
    };
    poll_checked(device, health, how)
}

/// Lỗi của một lần chờ GPU không xong. Device đã mất (`lost`, kể cả ghi nhận trong lúc chờ) ⇒ `Error::DeviceLost`; hết
/// hạn ⇒ `Error::Budget` (thử lại sau, hoặc `render`); lỗi khác của poll ⇒ `Error::Device`.
fn wait_error(error: &wgpu::PollError, lost: Option<String>) -> Error {
    if let Some(reason) = lost {
        return Error::DeviceLost(reason);
    }
    match error {
        wgpu::PollError::Timeout => Error::Budget(format!(
            "the GPU did not finish its submitted work within {GPU_WAIT_LIMIT:?}; render or retry later"
        )),
        e => Error::Device(e.to_string()),
    }
}

/// Tiêm lỗi GPU thật cho test (lỗi validation thật trong scope của thao tác, panic), theo luồng.
/// Ngoài test là hàm rỗng.
mod fault {
    /// Chỗ tiêm.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Point {
        /// Đầu bước cuối còn có thể lỗi của lần tạo hay cập nhật, ngay trước khi đọc sức khoẻ device.
        Prepare,
        /// Trong `make`, sau khi tạo đối tượng, trước khi ghi.
        Make,
        /// Trong `apply`, sau khi ghi.
        ApplyAfterWrite,
        /// Ngay sau `poll` của `poll_checked` (rút tiến độ hay chờ GPU), chỗ wgpu panic khi mất device.
        Poll,
    }

    /// Việc tiêm ở một chỗ.
    #[cfg(test)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Fault {
        /// Gây một lỗi validation thật (tạo texture rộng 0) trong scope của thao tác.
        Validation,
        /// Texture của lần tạo hỏng thật (0 mức mip): dùng nó trong lệnh vẽ là lỗi validation của cả khung.
        BrokenTexture,
        /// Panic (unwind không in thông điệp).
        Panic,
        /// Huỷ device rồi chờ callback mất device của nó: device mất **giữa** lời gọi.
        DeviceLost,
        /// Kết quả error scope của thao tác báo hết bộ nhớ (Codex wpt2-r2 #3): đi qua đúng đường
        /// phân loại và công bố của lỗi OOM thật, tất định trên mọi adapter.
        OutOfMemory,
    }

    #[cfg(test)]
    std::thread_local! {
        static ARMED: std::cell::Cell<Option<(Point, Fault)>> = const { std::cell::Cell::new(None) };
    }

    /// Tiêm `fault` ở lần kế tiếp luồng này đi qua `point` (một lần).
    #[cfg(test)]
    pub(crate) fn arm(point: Point, fault: Fault) {
        ARMED.set(Some((point, fault)));
    }

    #[cfg(test)]
    pub(super) fn hit(point: Point, device: &wgpu::Device) {
        let Some((armed, fault)) = ARMED.get() else {
            return;
        };
        if armed != point || matches!(fault, Fault::OutOfMemory | Fault::BrokenTexture) {
            return;
        }
        ARMED.set(None);
        match fault {
            Fault::Validation => {
                let _ = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("injected validation error"),
                    size: wgpu::Extent3d {
                        width: 0,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: super::TEXTURE_FORMAT,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
            }
            Fault::Panic => std::panic::resume_unwind(Box::new("injected GPU-side panic")),
            Fault::DeviceLost => {
                device.destroy();
                let _ = device.poll(wgpu::PollType::Wait {
                    submission_index: None,
                    timeout: Some(super::GPU_WAIT_LIMIT),
                });
            }
            Fault::OutOfMemory => unreachable!("left armed for `scope`"),
            Fault::BrokenTexture => unreachable!("taken by `mips`"),
        }
    }

    /// Số mức mip của texture tạo ở `point`: 0 (không hợp lệ) nếu đã tiêm `BrokenTexture` ở đó (một lần), ngược lại 1.
    #[cfg(test)]
    pub(super) fn mips(point: Point) -> u32 {
        if ARMED.get() == Some((point, Fault::BrokenTexture)) {
            ARMED.set(None);
            return 0;
        }
        1
    }

    /// Kết quả error scope của thao tác ở `point`: nếu đã tiêm `OutOfMemory` ở đó thì báo hết bộ nhớ
    /// (một lần).
    #[cfg(test)]
    pub(super) fn scope(point: Point, errors: &mut super::ScopeErrors) {
        if ARMED.get() == Some((point, Fault::OutOfMemory)) {
            ARMED.set(None);
            errors.out_of_memory = true;
        }
    }

    #[cfg(not(test))]
    #[inline]
    pub(super) fn mips(_: Point) -> u32 {
        1
    }

    #[cfg(not(test))]
    #[inline]
    pub(super) fn hit(_: Point, _: &wgpu::Device) {}

    #[cfg(not(test))]
    #[inline]
    pub(super) fn scope(_: Point, _: &mut super::ScopeErrors) {}
}

#[cfg(test)]
pub(crate) use fault::{Fault, Point as FaultPoint, arm as arm_fault};

#[cfg(test)]
mod tests {
    use super::*;

    /// Lỗi hết bộ nhớ thật: instance với ngưỡng tạo tài nguyên nhỏ (`MemoryBudgetThresholds`, phần
    /// trăm ngân sách bộ nhớ mà driver báo; cần `VK_EXT_memory_budget` hay tương đương). Ngưỡng 0%
    /// chặn cả bộ nhớ nội bộ của device, nên thử từ 1% (bước 1%) tới khi device tạo được. Rồi tạo
    /// lần lượt một texture 4×4 và tới 16 texture 4096² (64 MiB), chờ GPU sau mỗi lần, tới khi một
    /// lần tạo hết bộ nhớ. Lần tạo đó được nhận (`Ok`), rồi `Failed(OutOfMemory)` ở lần công bố kế
    /// tiếp, đúng một sự kiện; mọi texture tạo trước vẫn `Ready` (lỗi gắn đúng thao tác); byte của
    /// texture lỗi vẫn trong sổ tới khi huỷ; huỷ trả hết. Phần trống dưới ngưỡng phụ thuộc bộ nhớ
    /// máy lúc chạy, nên texture hỏng có thể là texture nào trong dãy (kể cả texture 4×4).
    ///
    /// Codex wpt2-r2 #3 và wpt2-r3 #1: không đạt OOM thật (không có software adapter, không device
    /// nào dưới ngưỡng, hay 17 texture mà adapter chưa báo OOM) thì test **không phải bằng chứng**.
    /// Mọi đường đó đi qua [`conclude_real_oom`]: thất bại khi đặt `MACON_REQUIRE_GPU` hoặc
    /// `MACON_REQUIRE_REAL_OOM`; không đặt biến nào thì in `NOT EVIDENCE` kèm tên test tất định thay
    /// thế (`offscreen_texture_injected_out_of_memory_fails_only_its_texture`, chạy trên mọi adapter).
    #[test]
    fn texture_out_of_memory_fails_the_texture() {
        let _gpu = crate::gpu::test_gpu();
        let concluded = conclude_real_oom(
            real_out_of_memory(),
            std::env::var_os("MACON_REQUIRE_GPU").is_some(),
            std::env::var_os("MACON_REQUIRE_REAL_OOM").is_some(),
        );
        match concluded {
            Ok(line) => eprintln!("{line}"),
            Err(failure) => panic!("{failure}"),
        }
    }

    /// Kết luận của test OOM thật từ kết quả lượt chạy (`Ok(bằng chứng)` hay `Err(lý do không có)`)
    /// và hai biến môi trường: `Ok(dòng để in)` hay `Err(thông điệp thất bại)`. Không có bằng chứng
    /// thì thất bại khi lượt bắt buộc GPU (`require_gpu`) hoặc bắt buộc OOM thật
    /// (`require_real_oom`); có bằng chứng thì không bao giờ thất bại.
    fn conclude_real_oom(
        run: Result<String, String>,
        require_gpu: bool,
        require_real_oom: bool,
    ) -> Result<String, String> {
        match run {
            Ok(evidence) => Ok(evidence),
            Err(why) if require_gpu || require_real_oom => {
                let set: Vec<&str> = [
                    (require_gpu, "MACON_REQUIRE_GPU"),
                    (require_real_oom, "MACON_REQUIRE_REAL_OOM"),
                ]
                .into_iter()
                .filter_map(|(on, name)| on.then_some(name))
                .collect();
                Err(format!(
                    "{} set but no real out-of-memory: {why}",
                    set.join(" and ")
                ))
            }
            Err(why) => Ok(format!(
                "NOT EVIDENCE: no real out-of-memory ({why}); deterministic evidence: \
                 offscreen_texture_injected_out_of_memory_fails_only_its_texture"
            )),
        }
    }

    /// Bảng 2×2×2 của [`conclude_real_oom`] theo (`MACON_REQUIRE_GPU`, `MACON_REQUIRE_REAL_OOM`, có
    /// bằng chứng): thất bại đúng khi không có bằng chứng và một trong hai biến được đặt; thông điệp
    /// thất bại nêu lý do và biến đã đặt; không đặt biến nào thì in `NOT EVIDENCE` kèm lý do.
    #[test]
    fn real_oom_conclusion_fails_without_evidence_when_required() {
        const EVIDENCE: &str = "REAL OUT OF MEMORY at texture 3";
        const WHY: &str = "no software adapter";
        for require_gpu in [false, true] {
            for require_real_oom in [false, true] {
                for evidence in [false, true] {
                    let case = (require_gpu, require_real_oom, evidence);
                    let run = if evidence {
                        Ok(EVIDENCE.to_owned())
                    } else {
                        Err(WHY.to_owned())
                    };
                    let concluded = conclude_real_oom(run, require_gpu, require_real_oom);
                    let fails = !evidence && (require_gpu || require_real_oom);
                    assert_eq!(concluded.is_err(), fails, "{case:?}: {concluded:?}");
                    match concluded {
                        Ok(line) if evidence => assert_eq!(line, EVIDENCE, "{case:?}"),
                        Ok(line) => {
                            assert!(line.starts_with("NOT EVIDENCE"), "{case:?}: {line}");
                            assert!(line.contains(WHY), "{case:?}: {line}");
                        }
                        Err(failure) => {
                            assert!(failure.contains(WHY), "{case:?}: {failure}");
                            assert_eq!(
                                failure.contains("MACON_REQUIRE_GPU"),
                                require_gpu,
                                "{case:?}: {failure}"
                            );
                            assert_eq!(
                                failure.contains("MACON_REQUIRE_REAL_OOM"),
                                require_real_oom,
                                "{case:?}: {failure}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// Chờ GPU lỗi trên device đã mất là mất device, không phải "thử lại sau" (`Budget`).
    #[test]
    fn a_failed_wait_on_a_lost_device_reports_the_loss() {
        use wgpu::PollError as P;
        let lost = || Some("gone".to_owned());
        for e in [P::Timeout, P::CantWait] {
            assert_eq!(wait_error(&e, lost()), Error::DeviceLost("gone".into()));
        }
        assert!(matches!(wait_error(&P::Timeout, None), Error::Budget(_)));
        assert!(matches!(wait_error(&P::CantWait, None), Error::Device(_)));
    }

    /// Lượt OOM thật của [`texture_out_of_memory_fails_the_texture`]: `Ok(dòng bằng chứng)` khi một
    /// lần tạo hết bộ nhớ thật; `Err(lý do)` ở MỌI đường không có bằng chứng (không return nào khác).
    fn real_out_of_memory() -> Result<String, String> {
        use crate::graphics::texture::TextureStatus;
        const SIDE: u32 = 4096;
        const BYTES: u64 = SIDE as u64 * SIDE as u64 * 4;

        let mut found = None;
        // Ngưỡng nhỏ nhất (bước 1%) mà device tạo được: phần còn trống dưới ngưỡng nhỏ hơn 1% ngân
        // sách, nên 16 × 64 MiB vượt nó trên mọi máy có ngân sách dưới 100 GiB.
        for percent in 1..=100u8 {
            let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
            descriptor.memory_budget_thresholds.for_resource_creation = Some(percent);
            let instance = wgpu::Instance::new(descriptor);
            let Ok(adapter) =
                pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    force_fallback_adapter: true,
                    ..Default::default()
                }))
            else {
                return Err("no software adapter".into());
            };
            if let Ok((device, queue)) =
                pollster::block_on(adapter.request_device(&Default::default()))
            {
                found = Some((percent, adapter.get_info().name, device, queue));
                break;
            }
        }
        let Some((percent, name, device, queue)) = found else {
            return Err("no device under any memory threshold".into());
        };
        device.on_uncaptured_error(Arc::new(|error: wgpu::Error| {
            eprintln!("uncaptured: {error}");
        }));
        let health = Arc::new(GpuHealth::default());
        let mut store = TextureStore::new(
            &device,
            device.limits().max_texture_dimension_2d,
            Arc::clone(&health),
        );
        let image =
            DecodedImage::from_rgba8(SIDE, SIDE, [1, 2, 3, 255].repeat((BYTES / 4) as usize))
                .expect("image");
        let budget = ResourceBudget::new(1 << 40, 1 << 40);
        let small = DecodedImage::from_rgba8(4, 4, [9; 64].to_vec()).expect("image");
        let images = std::iter::once(&small).chain(std::iter::repeat_n(&image, 16));
        let mut created = Vec::new();
        let mut held = 0;
        let mut failed = false;
        for image in images {
            let texture = store
                .create(&device, &queue, budget, image)
                .expect("accepted: the GPU result comes later");
            created.push(texture);
            held += u64::from(image.width()) * u64::from(image.height()) * 4;
            // Bản chép đang chờ không dồn lại giữa các lần tạo.
            wait_idle(&device, &queue, &health).expect("idle");
            store.settle();
            let until = store.report_mark();
            let changes: Vec<_> = std::iter::from_fn(|| store.next_report(until)).collect();
            match store.status(texture).expect("live") {
                TextureStatus::Ready => {}
                TextureStatus::Failed(TextureFailure::OutOfMemory) => {
                    assert_eq!(changes.len(), 1, "{changes:?}");
                    failed = true;
                    break;
                }
                other => panic!("texture {}: {other:?}", created.len()),
            }
        }
        let count = created.len();
        let run = if failed {
            for &texture in &created[..count - 1] {
                assert_eq!(store.status(texture), Ok(TextureStatus::Ready));
            }
            assert_eq!(store.bytes(), held, "kept until destroyed");
            Ok(format!(
                "REAL OUT OF MEMORY at texture {count} (the first is 4x4, then 64 MiB each) under a {percent}% threshold on {name}"
            ))
        } else {
            Err(format!(
                "{name} reported none for {count} textures under a {percent}% threshold"
            ))
        };
        for texture in created {
            store.destroy(texture).expect("destroy");
        }
        // Huỷ sau submit cuối: cần một submit nữa rồi mới trả được byte.
        assert_eq!(store.reclaim(&device, &queue), Ok(true));
        assert_eq!(store.bytes(), 0);
        run
    }
}
