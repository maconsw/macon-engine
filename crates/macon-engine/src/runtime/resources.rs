//! `ResourceService`: seam giữa `Context` và bộ vẽ giữ texture của ứng dụng (`changes/WP-T3.md` mục 4.1). Chỉ kiểu dữ liệu
//! thuần, không biết GPU: `gpu` (đường cửa sổ) và `headless` cài trait này. Lưới 3D (ADR 0020 QĐ-4) đi cùng đường.

use crate::error::Error;
use crate::geometry::Color;
use crate::graphics::image::DecodedImage;
use crate::graphics::quads::{Quad, QuadEdges, QuadGroupHandle};
use crate::graphics::scene3d::{MeshData, MeshHandle, MeshStatus};
use crate::graphics::texture::{TextureHandle, TextureInfo, TextureStatus};
use crate::runtime::event::PlatformEvent;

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

/// Phía bộ vẽ của **lượt phát** `PlatformEvent::TextureStatus` (`changes/WP-T3.md` mục 4.2). Vòng lặp mở một lượt sau khi
/// `App::event` đã trả về và mọi lệnh hoãn đã áp, rồi phát từng sự kiện tới mốc của lượt.
pub(crate) trait TextureTurns {
    /// Rút tiến độ GPU đã được báo (không `poll`), phân giải mọi thao tác chờ, trả mốc của lượt.
    fn open_turn(&mut self) -> u64;

    /// Sự kiện kế tiếp của lượt có mốc `until`, mang trạng thái lúc này. Báo cáo sinh sau mốc để lượt sau (E4).
    fn next_event(&mut self, until: u64) -> Option<PlatformEvent>;

    /// Cần một lượt nữa không: còn thao tác chưa phân giải, hoặc báo cáo sinh sau mốc `after`.
    fn has_work(&self, after: u64) -> bool;
}

/// Một lượt phát trọn vẹn của vòng lặp cửa sổ: mở lượt ở `turns(target)`, rồi `dispatch` từng sự kiện; `dispatch` trả `true`
/// khi ứng dụng đã thoát, và không phát gì sau đó. `turns` trả `None` khi chưa có bộ vẽ. Trả `true` nếu cần một lượt nữa:
/// người gọi quay lại vòng lặp rồi mới mở nó, không gọi lặp ở đây (E4). Headless phát từng sự kiện ở một bước nên không dùng hàm này.
pub(crate) fn texture_turn<T>(
    target: &mut T,
    turns: impl Fn(&mut T) -> Option<&mut dyn TextureTurns>,
    mut dispatch: impl FnMut(&mut T, PlatformEvent) -> bool,
) -> bool {
    let Some(until) = turns(target).map(|t| t.open_turn()) else {
        return false;
    };
    while let Some(event) = turns(target).and_then(|t| t.next_event(until)) {
        if dispatch(target, event) {
            return false;
        }
    }
    turns(target).is_some_and(|t| t.has_work(until))
}

/// Tám lời gọi texture (hợp đồng: `changes/WP-T3.md` mục 3.3), năm lời gọi nhóm tứ giác (ADR 0023) và ba lời gọi lưới 3D của
/// `Context`.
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

    fn create_quads(&mut self, quads: &[Quad]) -> Result<QuadGroupHandle, Error>;

    fn update_quads(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        quads: &[Quad],
    ) -> Result<(), Error>;

    fn set_quad_colors(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        colors: &[Color],
    ) -> Result<(), Error>;

    fn set_quad_edges(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        edges: &[QuadEdges],
    ) -> Result<(), Error>;

    fn destroy_quads(&mut self, group: QuadGroupHandle) -> Result<(), Error>;

    #[cfg(not(target_arch = "wasm32"))]
    fn create_texture_blocking(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error>;

    #[cfg(not(target_arch = "wasm32"))]
    fn update_texture_blocking(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error>;

    fn create_mesh(&mut self, mesh: &MeshData) -> Result<MeshHandle, Error>;

    fn destroy_mesh(&mut self, mesh: MeshHandle) -> Result<(), Error>;

    fn mesh_status(&self, mesh: MeshHandle) -> Result<MeshStatus, Error>;
}

/// Phía bộ vẽ của `Context` từ lúc GPU của cửa sổ mất tới lúc có GPU mới: như một bộ vẽ đã mất device. Texture và lưới cũ đã đi cùng
/// bộ vẽ cũ nên huỷ là xong việc.
#[derive(Debug, Default)]
pub(crate) struct LostGpu {
    /// Lý do mất, cho `Error::DeviceLost`.
    pub(crate) reason: String,
}

impl LostGpu {
    fn error<T>(&self) -> Result<T, Error> {
        Err(Error::DeviceLost(self.reason.clone()))
    }
}

impl ResourceService for LostGpu {
    fn create_texture(&mut self, _: &DecodedImage) -> Result<TextureHandle, Error> {
        self.error()
    }

    fn update_texture(
        &mut self,
        _: TextureHandle,
        _: (u32, u32),
        _: &DecodedImage,
    ) -> Result<(), Error> {
        self.error()
    }

    fn destroy_texture(&mut self, _: TextureHandle) -> Result<(), Error> {
        Ok(())
    }

    fn texture_info(&self, _: TextureHandle) -> Result<TextureInfo, Error> {
        self.error()
    }

    fn texture_status(&self, _: TextureHandle) -> Result<TextureStatus, Error> {
        self.error()
    }

    fn max_texture_dimension(&self) -> Option<u32> {
        None
    }

    fn create_quads(&mut self, _: &[Quad]) -> Result<QuadGroupHandle, Error> {
        self.error()
    }

    fn update_quads(&mut self, _: QuadGroupHandle, _: usize, _: &[Quad]) -> Result<(), Error> {
        self.error()
    }

    fn set_quad_colors(&mut self, _: QuadGroupHandle, _: usize, _: &[Color]) -> Result<(), Error> {
        self.error()
    }

    fn set_quad_edges(
        &mut self,
        _: QuadGroupHandle,
        _: usize,
        _: &[QuadEdges],
    ) -> Result<(), Error> {
        self.error()
    }

    fn destroy_quads(&mut self, _: QuadGroupHandle) -> Result<(), Error> {
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn create_texture_blocking(&mut self, _: &DecodedImage) -> Result<TextureHandle, Error> {
        self.error()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn update_texture_blocking(
        &mut self,
        _: TextureHandle,
        _: (u32, u32),
        _: &DecodedImage,
    ) -> Result<(), Error> {
        self.error()
    }

    fn create_mesh(&mut self, _: &MeshData) -> Result<MeshHandle, Error> {
        self.error()
    }

    fn destroy_mesh(&mut self, _: MeshHandle) -> Result<(), Error> {
        Ok(())
    }

    fn mesh_status(&self, _: MeshHandle) -> Result<MeshStatus, Error> {
        self.error()
    }
}

#[cfg(test)]
pub(crate) mod tests;
