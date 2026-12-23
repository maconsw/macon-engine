//! `ResourceService` của đường cửa sổ: các lời gọi texture của `Context` đi thẳng xuống `Gpu`. Không lấy khoá GPU, như khung
//! của cửa sổ (`changes/WP-T3.md` mục 4.1).

use super::context::Gpu;
use crate::error::Error;
use crate::graphics::image::DecodedImage;
use crate::graphics::texture::{TextureHandle, TextureInfo, TextureStatus};
use crate::runtime::resources::ResourceService;

impl ResourceService for Gpu {
    fn create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error> {
        Gpu::create_texture(self, image)
    }

    fn update_texture(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        Gpu::update_texture(self, texture, origin, image)
    }

    fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), Error> {
        Gpu::destroy_texture(self, texture)
    }

    fn texture_info(&self, texture: TextureHandle) -> Result<TextureInfo, Error> {
        Gpu::texture_info(self, texture)
    }

    fn texture_status(&self, texture: TextureHandle) -> Result<TextureStatus, Error> {
        self.textures.status(texture)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn create_texture_blocking(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error> {
        Gpu::create_texture_blocking(self, image)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn update_texture_blocking(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        Gpu::update_texture_blocking(self, texture, origin, image)
    }

    fn max_texture_dimension(&self) -> Option<u32> {
        Some(self.textures.max_dimension())
    }
}
