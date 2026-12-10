//! Vẽ display list ra ảnh RGBA không cần cửa sổ (screenshot, ảnh golden).

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::sync::{Mutex, PoisonError, mpsc};

use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::{Color, Size};
use crate::render::{Gpu, checked_target_size};
use crate::resource::ResourceBudget;
use crate::text::TextSystem;
use crate::texture::{TextureFormat, TextureHandle, TextureInfo};

/// Định dạng đích: sRGB 8 bit, cùng đường chuyển tuyến tính→sRGB như bề mặt cửa sổ.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Tuần tự hoá MỌI thao tác GPU của `OffscreenRenderer`: tạo, `render` và huỷ. Ban đầu chỉ khoá lúc
/// tạo; trên lavapipe (CI Linux) chạy song song vẫn SIGSEGV 4/10 lần nên khoá được mở rộng. Tuần tự
/// hoá việc tạo instance/adapter/device. Tạo nhiều device đồng thời từ nhiều luồng (17
/// luồng trên máy đo: RTX 5060 + WARP, Windows) làm một luồng quay 100% CPU hoặc treo, hiếm khi
/// crash (xem `docs/research/gpu-concurrency.md`); nguyên nhân gốc chưa xác định (wgpu hay
/// driver). Đây là cách tránh, không phải sửa nguyên nhân.
static DEVICE_CREATION: Mutex<()> = Mutex::new(());

fn lock_gpu() -> std::sync::MutexGuard<'static, ()> {
    DEVICE_CREATION
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Giữ `Gpu` và đảm bảo nó bị huỷ khi đang giữ khoá toàn cục.
struct Serialized(Option<Gpu>);

impl std::ops::Deref for Serialized {
    type Target = Gpu;
    fn deref(&self) -> &Gpu {
        self.0.as_ref().expect("gpu only taken in drop")
    }
}

impl std::ops::DerefMut for Serialized {
    fn deref_mut(&mut self) -> &mut Gpu {
        self.0.as_mut().expect("gpu only taken in drop")
    }
}

impl Drop for Serialized {
    fn drop(&mut self) {
        let _guard = lock_gpu();
        drop(self.0.take());
    }
}

/// Cấu hình vẽ offscreen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OffscreenConfig {
    /// Ép dùng adapter phần mềm (WARP/lavapipe) để kết quả ổn định giữa các máy.
    pub prefer_software: bool,
}

/// Ảnh 8 bit sRGB, alpha thẳng (không nhân trước), hàng liên tục không đệm, gốc ở góc trên-trái.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Chiều rộng (pixel).
    pub width: u32,
    /// Chiều cao (pixel).
    pub height: u32,
    /// `width * height * 4` byte RGBA.
    pub rgba: Vec<u8>,
}

impl Image {
    /// Pixel RGBA tại `(x, y)`; panic nếu ngoài ảnh.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        assert!(
            x < self.width && y < self.height,
            "pixel ({x}, {y}) ngoài ảnh"
        );
        let i = ((y * self.width + x) * 4) as usize;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    /// Chênh lệch lớn nhất trên một kênh giữa hai ảnh; `None` nếu khác kích thước.
    pub fn max_channel_diff(&self, other: &Self) -> Option<u8> {
        if self.width != other.width || self.height != other.height {
            return None;
        }
        self.rgba
            .iter()
            .zip(&other.rgba)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
    }

    /// Ghi ảnh ra tệp PNG.
    pub fn write_png(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        let io = |e: &dyn std::fmt::Display| Error::Image(e.to_string());
        let file = File::create(path.as_ref()).map_err(|e| io(&e))?;
        let mut encoder = png::Encoder::new(BufWriter::new(file), self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| io(&e))?;
        writer.write_image_data(&self.rgba).map_err(|e| io(&e))
    }
}

/// Vẽ ra texture riêng rồi đọc về CPU.
pub struct OffscreenRenderer {
    gpu: Serialized,
    adapter_name: String,
}

impl OffscreenRenderer {
    /// Tạo bộ vẽ. `Error::NoAdapter` nếu máy không có adapter phù hợp.
    pub fn new(config: OffscreenConfig) -> Result<Self, Error> {
        let _creating = lock_gpu();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            force_fallback_adapter: config.prefer_software,
            ..Default::default()
        }))
        .map_err(|e| Error::NoAdapter(e.to_string()))?;
        let adapter_name = adapter.get_info().name;
        // Timestamp query chỉ để benchmark; xin nếu adapter có, không có thì vẫn chạy.
        let timestamps = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: timestamps,
            ..Default::default()
        }))
        .map_err(|e| Error::Device(e.to_string()))?;
        let gpu = Gpu::new(device, queue, FORMAT);
        // Chỉ callback mất device: không đổi cách xử lý lỗi không bị scope bắt của đường offscreen.
        let health = gpu.health.clone();
        gpu.core
            .device
            .set_device_lost_callback(move |reason, message| {
                health.record_lost(&format!("{reason:?}: {message}"));
            });
        Ok(Self {
            gpu: Serialized(Some(gpu)),
            adapter_name,
        })
    }

    /// PROTOTYPE (ADR 0013): tạo texture RGBA8 từ `rgba` (hàng liên tục, `width * height * 4` byte).
    pub fn create_texture(
        &mut self,
        width: u32,
        height: u32,
        format: TextureFormat,
        rgba: &[u8],
    ) -> Result<TextureHandle, Error> {
        let _gpu = lock_gpu();
        self.gpu.create_texture(width, height, format, rgba)
    }

    /// PROTOTYPE: thay toàn bộ nội dung texture.
    pub fn update_texture(&mut self, handle: TextureHandle, rgba: &[u8]) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu.update_texture(handle, rgba)
    }

    /// PROTOTYPE: thay một vùng chữ nhật của texture.
    pub fn update_texture_region(
        &mut self,
        handle: TextureHandle,
        origin: (u32, u32),
        size: (u32, u32),
        rgba: &[u8],
    ) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu.update_texture_region(handle, origin, size, rgba)
    }

    /// PROTOTYPE: giải phóng texture; huỷ lần hai hoặc tay cầm lạ là `Err`.
    pub fn destroy_texture(&mut self, handle: TextureHandle) -> Result<(), Error> {
        let _gpu = lock_gpu();
        self.gpu.destroy_texture(handle)
    }

    /// PROTOTYPE: thông tin texture đang sống.
    pub fn texture_info(&self, handle: TextureHandle) -> Result<TextureInfo, Error> {
        self.gpu.texture_info(handle)
    }

    /// Số liệu tài nguyên hiện tại (đo vòng đời cache/pool).
    pub fn resource_stats(&self) -> crate::resource::ResourceStats {
        self.gpu.stats()
    }

    /// Bật/tắt đo thời gian GPU (chỉ cho benchmark; làm chậm khung vì chờ GPU từng lớp). Trả về
    /// `false` nếu adapter không hỗ trợ timestamp query.
    pub fn set_gpu_timing(&mut self, enabled: bool) -> bool {
        match &mut self.gpu.timer {
            Some(timer) => {
                timer.enabled = enabled;
                true
            }
            None => false,
        }
    }

    /// Tổng thời gian GPU (ns) của các lớp vẽ từ lần gọi trước; `None` nếu không hỗ trợ.
    pub fn take_gpu_time_ns(&mut self) -> Option<f64> {
        self.gpu.timer.as_mut().map(|t| t.take_total_ns())
    }

    /// Tên adapter đang dùng (để ghi vào log đo).
    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    /// Vẽ `list` lên nền `clear`; ảnh có kích thước `ceil(size * scale_factor)` pixel. `text` có thể
    /// là `None` nếu `list` không có chữ; ngược lại trả `Error::Font`.
    pub fn render(
        &mut self,
        list: &DisplayList,
        size: Size,
        scale_factor: f32,
        clear: Color,
        text: Option<&mut TextSystem>,
    ) -> Result<Image, Error> {
        let _gpu = lock_gpu();
        // `ResourceBudget` không biết VRAM thật: bắt lỗi hết bộ nhớ (và lỗi validation đi kèm do tài
        // nguyên không tạo được) của GPU thành `Error` thay vì để wgpu panic.
        let device = self.gpu.core.device.clone();
        let validation_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let memory_scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let result = self.render_locked(list, size, scale_factor, clear, text);
        let out_of_memory = pollster::block_on(memory_scope.pop());
        let validation = pollster::block_on(validation_scope.pop());
        let result = match (out_of_memory, validation) {
            (Some(e), _) => Err(Error::Budget(format!("GPU out of memory: {e}"))),
            (None, Some(e)) => Err(Error::Device(format!("GPU validation error: {e}"))),
            (None, None) => result,
        };
        self.gpu.acct.clear_reservations();
        result
    }

    /// Đặt ngân sách tài nguyên TỔNG (xem [`ResourceBudget`]) cho các lần `render` sau.
    pub fn set_budget(&mut self, budget: ResourceBudget) {
        self.gpu.acct.budget = budget;
    }

    fn render_locked(
        &mut self,
        list: &DisplayList,
        size: Size,
        scale_factor: f32,
        clear: Color,
        mut text: Option<&mut TextSystem>,
    ) -> Result<Image, Error> {
        if text.is_none() && list.has_text() {
            return Err(Error::Font(
                "display list has text but no TextSystem was given".into(),
            ));
        }
        let limits = self.gpu.core.device.limits();
        let (width, height) =
            checked_target_size(size, scale_factor, limits.max_texture_dimension_2d)
                .map_err(Error::InvalidSize)?;
        let readback_bytes = u64::from(padded_bytes_per_row(width)) * u64::from(height);
        if readback_bytes > limits.max_buffer_size {
            return Err(Error::InvalidSize(format!(
                "{width}x{height} pixels needs a {readback_bytes}-byte readback buffer, over the GPU limit"
            )));
        }
        // Ngân sách tổng: đích + buffer đọc về (GPU) và ảnh trả về (CPU); mọi phép nhân đều kiểm tràn.
        let pixel_bytes = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|pixels| pixels.checked_mul(4));
        let gpu_bytes = pixel_bytes.and_then(|target| target.checked_add(readback_bytes));
        let (Some(pixel_bytes), Some(gpu_bytes)) = (pixel_bytes, gpu_bytes) else {
            return Err(Error::Budget(format!(
                "{width}x{height} pixels overflows byte count"
            )));
        };
        let budget = self.gpu.acct.budget;
        let mut held = self.gpu.stats().gpu_bytes_held;
        if gpu_bytes.saturating_add(held) > budget.max_gpu_bytes {
            self.gpu.release_idle_viewports(); // texture viewport rảnh của khung trước
            held = self.gpu.stats().gpu_bytes_held;
        }
        if gpu_bytes.saturating_add(held) > budget.max_gpu_bytes
            || pixel_bytes > budget.max_cpu_bytes
        {
            return Err(Error::Budget(format!(
                "{width}x{height} needs {gpu_bytes} GPU + {pixel_bytes} CPU bytes (+{held} held), budget is {} GPU / {} CPU",
                budget.max_gpu_bytes, budget.max_cpu_bytes
            )));
        }
        self.gpu.acct.reserved_gpu = gpu_bytes;
        self.gpu.acct.reserved_cpu = pixel_bytes;
        let diagnostics_before = self.gpu.stats().diagnostics;
        let over_before = diagnostics_before.over_budget;
        let device = &self.gpu.core.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut needs_redraw = self.gpu.draw(
            &view,
            clear,
            list,
            text.as_deref_mut(),
            scale_factor,
            (width, height),
        );
        if needs_redraw {
            // Atlas glyph vừa đầy và bị xoá: vẽ lại một lần để glyph còn thiếu được nạp lại.
            // Lần vẽ đầu bị bỏ nên không tính những gì nó đã đếm.
            self.gpu.restore_diagnostics(diagnostics_before);
            needs_redraw = self
                .gpu
                .draw(&view, clear, list, text, scale_factor, (width, height));
        }
        let dropped = self.gpu.stats().diagnostics.over_budget - over_before;
        let outcome = crate::frame::drawn_outcome(false, needs_redraw, dropped);
        crate::frame::offscreen_result(outcome, dropped)?;
        self.read_back(&texture, width, height)
    }

    fn read_back(&self, texture: &wgpu::Texture, width: u32, height: u32) -> Result<Image, Error> {
        let padded = padded_bytes_per_row(width);
        let buffer = self.gpu.core.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("offscreen readback"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .gpu
            .core
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.gpu.core.queue.submit([encoder.finish()]);

        let (sender, receiver) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                // Bên nhận luôn còn sống tới khi recv trả về; lỗi gửi chỉ xảy ra khi đã bỏ cuộc.
                let _ = sender.send(result);
            });
        self.gpu
            .core
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| Error::Device(e.to_string()))?;
        receiver
            .recv()
            .map_err(|e| Error::Device(e.to_string()))?
            .map_err(|e| Error::Device(e.to_string()))?;
        let rgba = {
            let view = buffer
                .slice(..)
                .get_mapped_range()
                .map_err(|e| Error::Device(e.to_string()))?;
            unpad_rows(&view, width, height, padded)
        };
        buffer.unmap();
        Ok(Image {
            width,
            height,
            rgba,
        })
    }
}

/// Số byte mỗi hàng khi copy texture→buffer: bội của `COPY_BYTES_PER_ROW_ALIGNMENT` (256).
fn padded_bytes_per_row(width: u32) -> u32 {
    let unpadded = width * 4;
    unpadded.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT
}

/// Bỏ phần đệm cuối mỗi hàng.
fn unpad_rows(padded: &[u8], width: u32, height: u32, padded_bytes_per_row: u32) -> Vec<u8> {
    let row = (width * 4) as usize;
    let stride = padded_bytes_per_row as usize;
    let mut out = Vec::with_capacity(row * height as usize);
    for y in 0..height as usize {
        out.extend_from_slice(&padded[y * stride..y * stride + row]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padded_row_is_multiple_of_256() {
        assert_eq!(padded_bytes_per_row(1), 256);
        assert_eq!(padded_bytes_per_row(64), 256);
        assert_eq!(padded_bytes_per_row(65), 512);
    }

    #[test]
    fn unpad_rows_drops_padding_only() {
        // Rộng 1 pixel (4 byte/hàng), đệm tới 8 byte, 2 hàng.
        let padded = [1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0];
        assert_eq!(unpad_rows(&padded, 1, 2, 8), [1, 2, 3, 4, 5, 6, 7, 8]);
    }

    fn image(rgba: Vec<u8>, width: u32, height: u32) -> Image {
        Image {
            width,
            height,
            rgba,
        }
    }

    #[test]
    fn max_channel_diff_and_size_mismatch() {
        let a = image(vec![10, 20, 30, 255], 1, 1);
        let b = image(vec![12, 20, 25, 255], 1, 1);
        assert_eq!(a.max_channel_diff(&b), Some(5));
        assert_eq!(a.max_channel_diff(&a), Some(0));
        let wide = image(vec![0; 8], 2, 1);
        assert_eq!(a.max_channel_diff(&wide), None);
    }

    #[test]
    fn pixel_reads_row_major() {
        let img = image(vec![1, 1, 1, 1, 2, 2, 2, 2], 2, 1);
        assert_eq!(img.pixel(1, 0), [2, 2, 2, 2]);
    }

    // --- Prototype texture (ADR 0013): cần adapter phần mềm; bỏ qua nếu không có (trừ khi MACON_REQUIRE_GPU).
    fn texture_renderer() -> Option<OffscreenRenderer> {
        match OffscreenRenderer::new(OffscreenConfig {
            prefer_software: true,
        }) {
            Ok(r) => Some(r),
            Err(e) => {
                assert!(
                    std::env::var_os("MACON_REQUIRE_GPU").is_none(),
                    "MACON_REQUIRE_GPU set but no adapter: {e}"
                );
                None
            }
        }
    }

    fn pixels(width: u32, height: u32, seed: u8) -> Vec<u8> {
        (0..width * height * 4)
            .map(|i| (i as u8).wrapping_mul(7).wrapping_add(seed))
            .collect()
    }

    fn download(r: &OffscreenRenderer, h: TextureHandle) -> Vec<u8> {
        let info = r.texture_info(h).unwrap();
        let texture = r.gpu.raw_texture(h).unwrap();
        r.read_back(texture, info.width, info.height).unwrap().rgba
    }

    #[test]
    fn texture_upload_update_and_region_roundtrip() {
        let Some(mut r) = texture_renderer() else {
            return;
        };
        let data = pixels(5, 3, 1);
        let h = r
            .create_texture(5, 3, TextureFormat::Rgba8Srgb, &data)
            .unwrap();
        assert_eq!(download(&r, h), data);
        let info = r.texture_info(h).unwrap();
        assert_eq!((info.width, info.height, info.bytes), (5, 3, 60));
        let next = pixels(5, 3, 90);
        r.update_texture(h, &next).unwrap();
        assert_eq!(download(&r, h), next);
        let patch = vec![255u8; 2 * 2 * 4];
        r.update_texture_region(h, (1, 1), (2, 2), &patch).unwrap();
        let mut expect = next.clone();
        for y in 1..3usize {
            for x in 1..3usize {
                let o = (y * 5 + x) * 4;
                expect[o..o + 4].copy_from_slice(&[255; 4]);
            }
        }
        assert_eq!(download(&r, h), expect);
    }

    #[test]
    fn texture_handles_misuse_is_err_not_panic() {
        let (Some(mut a), Some(mut b)) = (texture_renderer(), texture_renderer()) else {
            return;
        };
        let data = pixels(2, 2, 3);
        let ha = a
            .create_texture(2, 2, TextureFormat::Rgba8Linear, &data)
            .unwrap();
        assert!(
            b.update_texture(ha, &data).is_err(),
            "tay cầm của bộ vẽ khác"
        );
        assert!(b.destroy_texture(ha).is_err());
        a.destroy_texture(ha).unwrap();
        assert!(a.update_texture(ha, &data).is_err(), "đã huỷ");
        assert!(a.destroy_texture(ha).is_err(), "huỷ hai lần");
        assert!(a.texture_info(ha).is_err());
        let hb = a
            .create_texture(2, 2, TextureFormat::Rgba8Linear, &data)
            .unwrap();
        assert!(
            a.update_texture(ha, &data).is_err(),
            "ô tái dùng không làm tay cầm cũ sống lại"
        );
        assert!(a.update_texture(hb, &data).is_ok());
    }

    #[test]
    fn texture_bad_sizes_are_invalid_size() {
        let Some(mut r) = texture_renderer() else {
            return;
        };
        assert!(matches!(
            r.create_texture(0, 4, TextureFormat::Rgba8Srgb, &[]),
            Err(Error::InvalidSize(_))
        ));
        assert!(matches!(
            r.create_texture(2, 2, TextureFormat::Rgba8Srgb, &[0; 15]),
            Err(Error::InvalidSize(_))
        ));
        assert!(matches!(
            r.create_texture(u32::MAX, u32::MAX, TextureFormat::Rgba8Srgb, &[]),
            Err(Error::InvalidSize(_))
        ));
        let h = r
            .create_texture(2, 2, TextureFormat::Rgba8Srgb, &[0; 16])
            .unwrap();
        assert!(matches!(
            r.update_texture_region(h, (1, 1), (2, 2), &[0; 16]),
            Err(Error::InvalidSize(_))
        ));
    }

    #[test]
    fn textures_count_against_the_budget_and_destroy_returns_bytes() {
        let Some(mut r) = texture_renderer() else {
            return;
        };
        let base = r.resource_stats().gpu_bytes_held;
        r.set_budget(ResourceBudget {
            max_gpu_bytes: base + 64 * 64 * 4 + 10,
            max_cpu_bytes: u64::MAX,
        });
        let data = vec![0u8; 64 * 64 * 4];
        let h = r
            .create_texture(64, 64, TextureFormat::Rgba8Srgb, &data)
            .unwrap();
        assert_eq!(r.resource_stats().gpu_bytes_held, base + 64 * 64 * 4);
        assert!(matches!(
            r.create_texture(64, 64, TextureFormat::Rgba8Srgb, &data),
            Err(Error::Budget(_))
        ));
        r.destroy_texture(h).unwrap();
        assert_eq!(r.resource_stats().gpu_bytes_held, base);
        assert!(
            r.create_texture(64, 64, TextureFormat::Rgba8Srgb, &data)
                .is_ok()
        );
    }

    #[test]
    fn texture_ops_after_device_lost_are_errors() {
        let Some(mut r) = texture_renderer() else {
            return;
        };
        let data = pixels(2, 2, 5);
        let h = r
            .create_texture(2, 2, TextureFormat::Rgba8Srgb, &data)
            .unwrap();
        r.gpu.core.device.destroy();
        let _ = r.gpu.core.device.poll(wgpu::PollType::wait_indefinitely());
        assert!(matches!(
            r.create_texture(2, 2, TextureFormat::Rgba8Srgb, &data),
            Err(Error::Device(m)) if m.contains("lost")
        ));
        assert!(matches!(r.update_texture(h, &data), Err(Error::Device(_))));
        // Huỷ vẫn được (giải phóng ngân sách phía engine), không tạo lại device.
        assert!(r.destroy_texture(h).is_ok());
    }
}
