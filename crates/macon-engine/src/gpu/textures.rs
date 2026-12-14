//! Kho texture thật của một bộ vẽ (ADR 0013, ADR 0015 QĐ-3..QĐ-5): phần GPU (`wgpu::Texture`) của
//! kho thuần CPU `graphics::texture::Textures`, byte qua sổ `ResourceLedger` của chính kho.
//!
//! - **Sức khoẻ device trước mọi thao tác.** Tạo, cập nhật, đọc thông tin kiểm `GpuHealth` trước khi
//!   chạm device: mất device ⇒ `Error::Device`, không gọi wgpu. Huỷ vẫn chạy (`Ok`, ADR 0013 K7).
//!   Lần đầu thấy mất device, sổ được báo (`ResourceLedger::device_lost`) đúng một lần.
//! - **Một error scope cho mỗi thao tác.** `create_texture` + `write_texture` của lần tạo, và
//!   `write_texture` của mỗi cập nhật, chạy trong `with_frame_scopes` của **chính** thao tác đó; lỗi
//!   hết bộ nhớ hay validation vì thế gắn đúng định danh `TextureOp` của nó. Kết quả được công bố ở
//!   lần vẽ kế tiếp (`publish`), lúc đó mất device biến mọi kết quả còn `Ok` thành `DeviceLost`.
//! - **Hợp đồng của `make`.** `make` trả `Err` (mất device thấy ngay trước khi tạo) trước khi có
//!   đối tượng nào; nếu panic sau khi đã tạo đối tượng, đối tượng là biến cục bộ nên bị thả khi
//!   unwind, trước mọi lần submit (lần ghi chưa xảy ra; scope bị thả cũng tự pop).
//! - **Không bản sao tay cầm GPU ngoài kho.** `GpuTexture` không `Clone`, trường riêng của module này;
//!   `prepare` của cập nhật chỉ bắt `GpuHealth`. Test `the_store_never_copies_a_gpu_handle` kiểm mã
//!   nguồn của tệp này không gọi `clone` nào ngoài `Arc::clone`.
//! - **Byte.** `bytes` = `used` của sổ: texture sống, texture chờ kết quả tạo, texture đã huỷ mà GPU có
//!   thể chưa xong. Huỷ nộp phiếu với mốc "lần GPU rảnh kế tiếp"; `gpu_idle` (sau khi bộ vẽ đã chờ GPU
//!   xong mọi việc) báo mốc đó cho sổ. Tạo bị từ chối vì ngân sách khi còn byte chờ trả thì kho chờ
//!   GPU rảnh một lần rồi thử lại.
//! - **Metadata CPU bị chặn (Codex wpt2-r1 #1).** Kết quả chờ công bố (`results`) và bản ghi damage
//!   chỉ được lấy ở `publish`, nên lặp tạo/huỷ không vẽ không được làm chúng lớn theo số vòng. Huỷ bỏ
//!   ngay mọi kết quả của texture (`resolve` vốn bỏ chúng, nên không mất kết quả nào quan sát được),
//!   và `Textures` bỏ damage của texture sinh và huỷ giữa hai lần công bố. Vì thế `results` có tối
//!   đa `MAX_OUTSTANDING_OPS` mục cho mỗi texture sống, và damage bị chặn theo số texture sống cộng
//!   số texture sống ở lần công bố trước (xem `graphics::texture`). Không cần trần riêng: số texture
//!   sống đã bị ngân sách và bảng giới hạn.

use std::sync::Arc;

use crate::error::Error;
use crate::graphics::image::DecodedImage;
use crate::graphics::texture::{
    PixelRegion, ResourceDamage, StatusChange, TextureFailure, TextureHandle, TextureInfo,
    TextureOp, Textures,
};
use crate::resource::ledger::{NoPins, ResourceLedger};
use crate::resource::table::next_renderer_id;
use crate::resource::{GpuHealth, ResourceBudget};

use super::scope::{ScopeErrors, with_frame_scopes};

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

/// Phần GPU của một texture. Chỉ kho giữ: không `Clone`, trường riêng.
pub(crate) struct GpuTexture(wgpu::Texture);

/// Kết quả công bố ở một lần vẽ: các lần chuyển trạng thái (sự kiện của WP-T3) và bản ghi damage do
/// tài nguyên (bên vẽ ảnh của WP-IMG cộng biên các quad dùng texture trong đó).
#[derive(Debug, Default)]
#[cfg_attr(not(test), allow(dead_code))] // Người nhận: sự kiện (WP-T3), quad ảnh (WP-IMG).
pub(crate) struct Published {
    pub(crate) changes: Vec<StatusChange>,
    pub(crate) damage: Vec<ResourceDamage>,
}

/// Kho texture thật của một bộ vẽ.
pub(crate) struct TextureStore {
    textures: Textures<GpuTexture>,
    ledger: ResourceLedger,
    health: Arc<GpuHealth>,
    /// Đã báo mất device cho sổ.
    lost_noted: bool,
    /// Kết quả GPU của từng thao tác đã nhận, chờ công bố.
    results: Vec<(TextureOp, Result<(), TextureFailure>)>,
    /// Số lần GPU đã được biết là rảnh (mốc submit của sổ).
    idles: u64,
}

impl TextureStore {
    /// Kho rỗng, cạnh tối đa `max_dimension` (giới hạn device), theo dõi `health` của device.
    pub(crate) fn new(max_dimension: u32, health: Arc<GpuHealth>) -> Self {
        let ledger = ResourceLedger::new(ResourceBudget::default());
        Self {
            textures: Textures::new(next_renderer_id(), max_dimension, &ledger),
            ledger,
            health,
            lost_noted: false,
            results: Vec::new(),
            idles: 0,
        }
    }

    /// Byte GPU của texture trong sổ (`used`).
    pub(crate) fn bytes(&self) -> u64 {
        self.ledger.used()
    }

    /// Cạnh tối đa của texture.
    pub(crate) fn max_dimension(&self) -> u32 {
        self.textures.max_dimension()
    }

    /// Mất device ⇒ `Error::Device` (sổ được báo một lần). Gọi **trước** mọi việc chạm device.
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
            self.ledger.device_lost();
        }
    }

    /// Ngân sách của sổ cho lời gọi này: phần ngân sách bộ vẽ chưa dùng bởi tài nguyên khác.
    fn fit_budget(&mut self, budget: ResourceBudget) {
        self.ledger.set_budget(budget);
        self.ledger.apply_budget();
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
    /// mất device) trả `Err` và không đổi gì; lỗi GPU thành `Failed` ở lần công bố kế tiếp.
    pub(crate) fn create(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        budget: ResourceBudget,
        image: &DecodedImage,
    ) -> Result<TextureHandle, Error> {
        self.check_health()?;
        self.fit_budget(budget);
        let op = match self.try_create(device, queue, image) {
            // Byte của texture đã huỷ chỉ về khi GPU xong: chờ một lần rồi thử lại.
            Err(Error::Budget(_)) if self.reclaim(device, queue)? => {
                self.try_create(device, queue, image)
            }
            other => other,
        }?;
        Ok(op.texture())
    }

    /// Còn byte của texture đã huỷ chờ GPU: chờ GPU rảnh rồi trả chúng về (`true`). Không có gì để
    /// trả ⇒ `false`, không chờ. Mất device ⇒ `Error::Device`.
    pub(crate) fn reclaim(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<bool, Error> {
        if self.ledger.pending_release() == 0 {
            return Ok(false);
        }
        self.check_health()?;
        wait_idle(device, queue)?;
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
        let mut scope = None;
        let health = &self.health;
        let op = self
            .textures
            .create(&mut self.ledger, &NoPins, image, |bytes| {
                if let Some(message) = health.lost_message() {
                    return Err(lost(&message));
                }
                let (texture, errors) =
                    with_frame_scopes(device, || make(device, queue, size, bytes));
                scope = Some(errors);
                Ok(GpuTexture(texture))
            })?;
        let result = scope.map_or(Ok(()), |errors| self.classify(&errors));
        self.results.push((op, result));
        Ok(op)
    }

    /// Thay vùng kích thước `image` tại `origin`. Lỗi CPU (tay cầm, `Failed`, vùng, ngân sách CPU
    /// tạm, mất device) trả `Err` và không đổi gì; được nhận ⇒ `Pending`, revision +1.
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
        let mut scope = None;
        let health = &self.health;
        let op = self.textures.update(
            &mut self.ledger,
            &NoPins,
            texture,
            origin,
            image,
            // Giai đoạn có thể lỗi: không nhận phần GPU, chỉ đọc sức khoẻ device.
            |_, _| match health.lost_message() {
                Some(message) => Err(lost(&message)),
                None => Ok(()),
            },
            |gpu, region, bytes, ()| {
                let ((), errors) =
                    with_frame_scopes(device, || write(device, queue, &gpu.0, region, bytes));
                scope = Some(errors);
            },
        )?;
        let result = scope.map_or(Ok(()), |errors| self.classify(&errors));
        self.results.push((op, result));
        Ok(())
    }

    /// Huỷ `texture` ở mọi trạng thái, kể cả sau mất device (`Ok`). Byte về sổ khi GPU rảnh lần kế
    /// tiếp (`gpu_idle`), hoặc ngay nếu device đã mất.
    pub(crate) fn destroy(&mut self, texture: TextureHandle) -> Result<(), Error> {
        let destroyed = self
            .textures
            .destroy(&mut self.ledger, texture, self.idles + 1)?;
        destroyed
            .release(&mut self.ledger)
            .map_err(|rejected| rejected.error)?;
        // `resolve` bỏ mọi kết quả của texture đã huỷ: bỏ ngay, không giữ tới lần công bố.
        self.results.retain(|(op, _)| op.texture() != texture);
        if self.health.lost_message().is_some() {
            self.note_lost();
        }
        self.ledger.maintain();
        Ok(())
    }

    /// Thông tin của `texture`; mất device ⇒ `Error::Device`.
    pub(crate) fn info(&self, texture: TextureHandle) -> Result<TextureInfo, Error> {
        if let Some(message) = self.health.lost_message() {
            return Err(lost(&message));
        }
        self.textures.info(texture)
    }

    /// Đầu mỗi lần vẽ: công bố kết quả GPU của mọi thao tác đã nhận (mất device ⇒ `DeviceLost` cho
    /// các kết quả còn `Ok`) và lấy bản ghi damage.
    pub(crate) fn publish(&mut self) -> Published {
        let lost = self.health.lost_message().is_some();
        if lost {
            self.note_lost();
        }
        let mut changes = Vec::new();
        for (op, result) in std::mem::take(&mut self.results) {
            let result = if lost {
                result.and(Err(TextureFailure::DeviceLost))
            } else {
                result
            };
            changes.extend(self.textures.resolve(op, result));
        }
        Published {
            changes,
            damage: self.textures.take_damage(),
        }
    }

    /// GPU đã xong mọi việc đã submit (bộ vẽ vừa chờ nó): báo mốc cho sổ, byte của texture đã huỷ về.
    pub(crate) fn gpu_idle(&mut self) {
        self.idles += 1;
        let epoch = self.ledger.epoch();
        self.ledger.complete_up_to(epoch, self.idles);
    }

    /// Phần GPU của `texture` (chỉ test: đọc ngược nội dung).
    #[cfg(test)]
    pub(crate) fn gpu_texture(&self, texture: TextureHandle) -> Result<&wgpu::Texture, Error> {
        self.textures.gpu(texture).map(|gpu| &gpu.0)
    }

    /// Trạng thái của `texture` (chỉ test; công khai ở WP-T3).
    #[cfg(test)]
    pub(crate) fn status(
        &self,
        texture: TextureHandle,
    ) -> Result<crate::graphics::texture::TextureStatus, Error> {
        self.textures.status(texture)
    }

    /// `content_revision` của `texture` (chỉ test).
    #[cfg(test)]
    pub(crate) fn revision(&self, texture: TextureHandle) -> Result<u64, Error> {
        self.textures.revision(texture)
    }

    /// Số texture sống (chỉ test).
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.textures.len()
    }

    /// Ảnh chụp sổ (chỉ test).
    #[cfg(test)]
    pub(crate) fn ledger(&self) -> &ResourceLedger {
        &self.ledger
    }

    /// Số kết quả GPU và số mục damage chờ công bố (chỉ test: kiểm metadata bị chặn).
    #[cfg(test)]
    pub(crate) fn metadata_len(&self) -> (usize, usize) {
        (self.results.len(), self.textures.damage_len())
    }
}

fn lost(message: &str) -> Error {
    Error::Device(format!("GPU device lost: {message}"))
}

fn extent((width, height): (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

fn layout(width: u32, height: u32) -> wgpu::TexelCopyBufferLayout {
    wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(width * 4),
        rows_per_image: Some(height),
    }
}

/// Tạo texture `size` rồi ghi `bytes` (premultiplied) vào. Chạy trong error scope của lần tạo.
fn make(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    size: (u32, u32),
    bytes: &[u8],
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("app texture"),
        size: extent(size),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TEXTURE_FORMAT,
        usage: USAGE,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    fault::hit(fault::Point::Make, device);
    queue.write_texture(
        texture.as_image_copy(),
        bytes,
        layout(size.0, size.1),
        extent(size),
    );
    texture
}

/// Ghi `bytes` vào vùng `region` của `texture`. Chạy trong error scope của cập nhật.
fn write(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    region: PixelRegion,
    bytes: &[u8],
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: region.x,
                y: region.y,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        layout(region.width, region.height),
        extent((region.width, region.height)),
    );
    fault::hit(fault::Point::ApplyAfterWrite, device);
}

/// Đợi GPU xong mọi việc đã gửi (kể cả bản chép đang chờ của `write_texture`).
fn wait_idle(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<(), Error> {
    queue.submit([]);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map(|_| ())
        .map_err(|e| Error::Device(e.to_string()))
}

/// Tiêm lỗi GPU thật cho test (lỗi validation thật trong scope của thao tác, panic), theo luồng.
/// Ngoài test là hàm rỗng.
mod fault {
    /// Chỗ tiêm.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Point {
        /// Trong `make`, sau khi tạo đối tượng, trước khi ghi.
        Make,
        /// Trong `apply`, sau khi ghi.
        ApplyAfterWrite,
    }

    /// Việc tiêm ở một chỗ.
    #[cfg(test)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Fault {
        /// Gây một lỗi validation thật (tạo texture rộng 0) trong scope của thao tác.
        Validation,
        /// Panic (unwind không in thông điệp).
        Panic,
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
        if armed != point {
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
        }
    }

    #[cfg(not(test))]
    #[inline]
    pub(super) fn hit(_: Point, _: &wgpu::Device) {}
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
    /// máy lúc chạy, nên texture hỏng có thể là texture nào trong dãy (kể cả texture 4×4). Adapter
    /// không báo OOM theo ngưỡng thì in `SKIPPED` (không phải qua).
    #[test]
    fn texture_out_of_memory_fails_the_texture() {
        use crate::graphics::texture::TextureStatus;
        const SIDE: u32 = 4096;
        const BYTES: u64 = SIDE as u64 * SIDE as u64 * 4;

        let _gpu = crate::gpu::test_gpu();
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
                assert!(
                    std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                    "MACON_REQUIRE_GPU set but no software adapter"
                );
                eprintln!("SKIPPED: no software adapter");
                return;
            };
            if let Ok((device, queue)) =
                pollster::block_on(adapter.request_device(&Default::default()))
            {
                found = Some((percent, adapter.get_info().name, device, queue));
                break;
            }
        }
        let Some((percent, name, device, queue)) = found else {
            eprintln!("SKIPPED: no device under any memory threshold");
            return;
        };
        device.on_uncaptured_error(Arc::new(|error: wgpu::Error| {
            eprintln!("uncaptured: {error}");
        }));
        let health = Arc::new(GpuHealth::default());
        let mut store = TextureStore::new(device.limits().max_texture_dimension_2d, health);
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
            wait_idle(&device, &queue).expect("idle");
            let published = store.publish();
            match store.status(texture).expect("live") {
                TextureStatus::Ready => {}
                TextureStatus::Failed(TextureFailure::OutOfMemory) => {
                    assert_eq!(published.changes.len(), 1, "{:?}", published.changes);
                    failed = true;
                    break;
                }
                other => panic!("texture {}: {other:?}", created.len()),
            }
        }
        let count = created.len();
        if failed {
            for &texture in &created[..count - 1] {
                assert_eq!(store.status(texture), Ok(TextureStatus::Ready));
            }
            assert_eq!(store.bytes(), held, "kept until destroyed");
            eprintln!(
                "out of memory at texture {count} (the first is 4x4, then 64 MiB each) under a {percent}% threshold on {name}"
            );
        } else {
            eprintln!(
                "SKIPPED: {name} reported no out-of-memory for {count} textures under a {percent}% threshold"
            );
        }
        for texture in created {
            store.destroy(texture).expect("destroy");
        }
        store.gpu_idle();
        assert_eq!(store.bytes(), 0);
    }

    /// Tiêu chí (b) của `changes/WP-T1.md` mục 8: kiểu không chặn được bản sao `wgpu::Texture`
    /// (`Clone`), nên kiểm mã nguồn phần không-test của tệp này: không lời gọi `clone` nào ngoài
    /// `Arc::clone` (bản sao `GpuHealth`), và `GpuTexture` không derive gì.
    #[test]
    fn the_store_never_copies_a_gpu_handle() {
        let source = include_str!("textures.rs");
        // `concat!` để chính dòng này không khớp.
        let end = source
            .find(concat!("mod ", "tests {"))
            .expect("the test module");
        let code = &source[..end];
        for (n, line) in code.lines().enumerate() {
            let code_part = line.split("//").next().unwrap_or("");
            let clones = code_part.matches("clone(").count();
            let allowed = code_part.matches("Arc::clone(").count();
            assert_eq!(clones, allowed, "line {}: {line}", n + 1);
        }
        let lines: Vec<&str> = code.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.starts_with("pub(crate) struct GpuTexture("))
            .expect("GpuTexture is declared");
        assert!(
            lines[at.saturating_sub(3)..at]
                .iter()
                .all(|l| !l.contains("derive")),
            "GpuTexture must not derive anything (no Clone)"
        );
    }
}
