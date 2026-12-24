//! Bộ vẽ của một lần chạy headless, tạo lười: ở khung đầu, hoặc ở lời gọi tạo texture đầu tiên của ứng dụng
//! (`changes/WP-T3.md` mục 4.1, H1 và H2).

use crate::error::Error;
use crate::graphics::image::DecodedImage;
use crate::graphics::texture::{TextureHandle, TextureInfo, TextureStatus};
use crate::memory::MemoryLedger;
use crate::offscreen::{OffscreenConfig, OffscreenRenderer};
use crate::profile::ProfileLevel;
use crate::resource::ResourceBudget;
use crate::runtime::event::PlatformEvent;
use crate::runtime::resources::{ResourceService, TextureTurns};

#[cfg(test)]
thread_local! {
    /// Móc test: số lần đã thử tạo bộ vẽ trên luồng này.
    pub(super) static CREATIONS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Móc test: chừng này lần tạo kế tiếp trên luồng này coi như máy không có adapter.
    pub(super) static NO_ADAPTER: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Sở hữu bộ vẽ (không mượn) để `Context` mượn được nó mà vẫn hiệp biến.
pub(super) struct HeadlessResources {
    pub(super) renderer: Option<OffscreenRenderer>,
    config: OffscreenConfig,
    /// Ngân sách app đặt bằng `Context::set_budget`; áp cho bộ vẽ ngay khi nó có.
    budget: Option<ResourceBudget>,
    /// Bộ vẽ đã dùng sổ cái của runner chưa. Bộ vẽ tạo giữa `App::event` còn dùng sổ riêng, vì `Context` đang mượn sổ của
    /// runner.
    attached: bool,
    /// GPU đang mất theo kịch bản (`InputScript::with_gpu_loss`), từ `lose` tới `restore`.
    lost: bool,
}

/// Lý do của lần mất GPU theo kịch bản.
pub(super) fn scripted_loss() -> Error {
    Error::DeviceLost("simulated".into())
}

impl HeadlessResources {
    pub(super) fn new(config: OffscreenConfig) -> Self {
        Self {
            renderer: None,
            config,
            budget: None,
            attached: false,
            lost: false,
        }
    }

    /// GPU mất: tới `restore`, mọi lời gọi texture trả lỗi như ở cửa sổ, và không bộ vẽ nào được tạo.
    pub(super) fn lose(&mut self) {
        self.lost = true;
        if let Some(renderer) = &self.renderer {
            renderer.simulate_device_lost();
        }
    }

    /// Có GPU lại: thay bộ vẽ, thả cái cũ TRƯỚC rồi mới tạo cái mới như cửa sổ. Tạo ngay chứ không đợi khung đầu, để lỗi tạo lộ ra
    /// ở đây. Chưa từng có bộ vẽ thì không tạo: ứng dụng không vẽ vẫn không cần adapter.
    pub(super) fn restore(&mut self) -> Result<(), Error> {
        self.lost = false;
        let Some(old) = self.renderer.take() else {
            return Ok(());
        };
        let handover = old.handover();
        drop(old);
        self.attached = false;
        self.renderer_or_create()?.take_over(&handover);
        Ok(())
    }

    /// Mức đo của bộ vẽ sẽ tạo.
    pub(super) fn set_profile_level(&mut self, level: ProfileLevel) {
        self.config.profile_level = level;
    }

    pub(super) fn set_budget(&mut self, budget: ResourceBudget) {
        self.budget = Some(budget);
        if let Some(renderer) = &mut self.renderer {
            renderer.set_budget(budget);
        }
    }

    /// Bộ vẽ, tạo nếu chưa có. Lỗi tạo không để lại gì: lần gọi sau thử lại.
    pub(super) fn renderer_or_create(&mut self) -> Result<&mut OffscreenRenderer, Error> {
        if self.lost && self.renderer.is_none() {
            return Err(scripted_loss());
        }
        match &mut self.renderer {
            Some(renderer) => Ok(renderer),
            none => {
                let mut created = create(self.config)?;
                if let Some(budget) = self.budget {
                    created.set_budget(budget);
                }
                // Headless chạy như cửa sổ: path quá công của khung được hoãn và tự xin khung sau (WP-PATH 3.5).
                created.use_window_path_budget();
                Ok(none.insert(created))
            }
        }
    }

    /// Chuyển bộ vẽ vừa tạo sang sổ cái của runner (H2). Không làm gì nếu chưa có bộ vẽ hoặc đã chuyển.
    pub(super) fn attach_memory(&mut self, ledger: &MemoryLedger) -> Result<(), Error> {
        if let Some(renderer) = &mut self.renderer
            && !self.attached
        {
            renderer.attach_memory(ledger)?;
            self.attached = true;
        }
        Ok(())
    }
}

fn create(config: OffscreenConfig) -> Result<OffscreenRenderer, Error> {
    #[cfg(test)]
    {
        CREATIONS.with(|c| c.set(c.get() + 1));
        if NO_ADAPTER.with(|n| n.replace(n.get().saturating_sub(1))) > 0 {
            return Err(Error::NoAdapter("injected by a test".into()));
        }
    }
    OffscreenRenderer::new(config)
}

/// Chưa có bộ vẽ thì mọi tay cầm chắc chắn không thuộc về nó.
fn no_texture_yet() -> Error {
    Error::InvalidHandle("this headless run has not created any texture yet".into())
}

impl ResourceService for HeadlessResources {
    fn create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error> {
        self.renderer_or_create()?.create_texture(image)
    }

    fn update_texture(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        self.renderer
            .as_mut()
            .ok_or_else(no_texture_yet)?
            .update_texture(texture, origin, image)
    }

    fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), Error> {
        self.renderer
            .as_mut()
            .ok_or_else(no_texture_yet)?
            .destroy_texture(texture)
    }

    fn texture_info(&self, texture: TextureHandle) -> Result<TextureInfo, Error> {
        self.renderer
            .as_ref()
            .ok_or_else(no_texture_yet)?
            .texture_info(texture)
    }

    fn texture_status(&self, texture: TextureHandle) -> Result<TextureStatus, Error> {
        self.renderer
            .as_ref()
            .ok_or_else(no_texture_yet)?
            .texture_status(texture)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn create_texture_blocking(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error> {
        self.renderer_or_create()?.create_texture_blocking(image)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn update_texture_blocking(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        self.renderer
            .as_mut()
            .ok_or_else(no_texture_yet)?
            .update_texture_blocking(texture, origin, image)
    }

    fn max_texture_dimension(&self) -> Option<u32> {
        self.renderer
            .as_ref()
            .map(OffscreenRenderer::max_texture_dimension)
    }
}

/// Chưa có bộ vẽ thì không có việc gì, và lượt phát không tạo nó (H1).
impl TextureTurns for HeadlessResources {
    fn open_turn(&mut self) -> u64 {
        self.renderer
            .as_mut()
            .map_or(0, OffscreenRenderer::open_texture_turn)
    }

    fn next_event(&mut self, until: u64) -> Option<PlatformEvent> {
        self.renderer.as_mut()?.next_texture_event(until)
    }

    fn has_work(&self, after: u64) -> bool {
        let renderer = self.renderer.as_ref();
        renderer.is_some_and(|r| r.has_texture_work(after))
    }
}
