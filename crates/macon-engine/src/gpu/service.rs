//! `ResourceService` của đường cửa sổ: các lời gọi texture và lưới 3D của `Context` đi thẳng xuống `Gpu`. Không lấy khoá GPU, như khung
//! của cửa sổ (`changes/WP-T3.md` mục 4.1).

use super::context::Gpu;
use crate::error::Error;
use crate::geometry::Color;
use crate::graphics::image::DecodedImage;
use crate::graphics::quads::{Quad, QuadEdges, QuadGroupHandle};
use crate::graphics::scene3d::{MeshData, MeshHandle, MeshStatus};
use crate::graphics::texture::{TextureHandle, TextureInfo, TextureStatus};
use crate::runtime::event::PlatformEvent;
use crate::runtime::resources::{ResourceService, TextureTurns};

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

    fn create_mesh(&mut self, mesh: &MeshData) -> Result<MeshHandle, Error> {
        Gpu::create_mesh(self, mesh)
    }

    fn destroy_mesh(&mut self, mesh: MeshHandle) -> Result<(), Error> {
        Gpu::destroy_mesh(self, mesh)
    }

    fn mesh_status(&self, mesh: MeshHandle) -> Result<MeshStatus, Error> {
        Gpu::mesh_status(self, mesh)
    }

    fn create_quads(&mut self, quads: &[Quad]) -> Result<QuadGroupHandle, Error> {
        Gpu::create_quads(self, quads)
    }

    fn update_quads(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        quads: &[Quad],
    ) -> Result<(), Error> {
        Gpu::update_quads(self, group, first, quads)
    }

    fn set_quad_colors(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        colors: &[Color],
    ) -> Result<(), Error> {
        Gpu::set_quad_colors(self, group, first, colors)
    }

    fn set_quad_edges(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        edges: &[QuadEdges],
    ) -> Result<(), Error> {
        Gpu::set_quad_edges(self, group, first, edges)
    }

    fn destroy_quads(&mut self, group: QuadGroupHandle) -> Result<(), Error> {
        Gpu::destroy_quads(self, group)
    }
}

impl TextureTurns for Gpu {
    fn open_turn(&mut self) -> u64 {
        self.textures.drain_progress();
        self.quads.drain_progress();
        self.meshes.drain_progress();
        self.settle_textures();
        self.textures.report_mark()
    }

    fn next_event(&mut self, until: u64) -> Option<PlatformEvent> {
        self.next_texture_report(until)
            .map(|change| PlatformEvent::TextureStatus {
                texture: change.texture,
                status: change.status,
            })
    }

    fn has_work(&self, after: u64) -> bool {
        self.textures.has_turn_work(after)
    }
}
