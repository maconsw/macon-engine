//! `ResourceService`: seam giữa `Context` và bộ vẽ giữ texture của ứng dụng (`changes/WP-T3.md` mục 4.1). Chỉ kiểu dữ liệu
//! thuần, không biết GPU: `gpu` (đường cửa sổ) và `headless` cài trait này.

use crate::error::Error;
use crate::graphics::image::DecodedImage;
use crate::graphics::texture::{TextureHandle, TextureInfo, TextureStatus};

/// `Send + Sync` trên native, để `Context` giữ hai auto trait nó vẫn có. Trên web tài nguyên wgpu gắn với một luồng nên
/// không đòi gì.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) trait Shareable: Send + Sync {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + Sync + ?Sized> Shareable for T {}
/// Xem bản native: trên web không đòi `Send`, `Sync`.
#[cfg(target_arch = "wasm32")]
pub(crate) trait Shareable {}
#[cfg(target_arch = "wasm32")]
impl<T: ?Sized> Shareable for T {}

/// Tám lời gọi texture của `Context`. Hợp đồng từng lời gọi: `changes/WP-T3.md` mục 3.3.
#[cfg_attr(
    any(not(test), target_arch = "wasm32"),
    expect(dead_code, reason = "`Context` công khai các lời gọi này ở bước t3g")
)]
pub(crate) trait ResourceService: Shareable {
    fn create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error>;

    fn update_texture(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error>;

    fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), Error>;

    fn texture_info(&self, texture: TextureHandle) -> Result<TextureInfo, Error>;

    fn texture_status(&self, texture: TextureHandle) -> Result<TextureStatus, Error>;

    /// `None` khi chưa có bộ vẽ: hỏi không làm headless tạo bộ vẽ (ADR 0013 Q8).
    fn max_texture_dimension(&self) -> Option<u32>;

    #[cfg(not(target_arch = "wasm32"))]
    fn create_texture_blocking(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error>;

    #[cfg(not(target_arch = "wasm32"))]
    fn update_texture_blocking(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error>;
}

#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) mod tests;
