//! Bộ vẽ của một lần chạy headless, tạo lười: ở khung đầu, hoặc ở lời gọi tạo texture hay lưới 3D đầu tiên của ứng dụng
//! (`changes/WP-T3.md` mục 4.1, H1 và H2). GPU mất thì bộ vẽ được thay theo quy tắc của cửa sổ (`platform/gpu_slot.rs`; ADR 0014
//! mục 9.13): thả cái cũ TRƯỚC, tạo cái mới SAU, lúc nào thử là việc của [`GpuRecovery`].

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::error::Error;
use crate::geometry::Color;
use crate::graphics::image::DecodedImage;
use crate::graphics::quads::{Quad, QuadEdges, QuadGroupHandle};
use crate::graphics::scene3d::{MeshData, MeshHandle, MeshStatus};
use crate::graphics::texture::{TextureFailure, TextureHandle, TextureInfo, TextureStatus};
use crate::memory::MemoryLedger;
use crate::offscreen::{Card, CreateError, OffscreenConfig, OffscreenRenderer};
use crate::profile::ProfileLevel;
use crate::resource::{Handover, ResourceBudget, ResourceStats};
use crate::runtime::event::PlatformEvent;
use crate::runtime::gpu_recovery::GpuRecovery;
use crate::runtime::resources::{ResourceService, TextureTurns};
use crate::time::Instant;

#[cfg(test)]
thread_local! {
    /// Móc test: số lần đã thử tạo bộ vẽ trên luồng này.
    pub(super) static CREATIONS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Móc test: chừng này lần tạo kế tiếp trên luồng này coi như máy không có adapter.
    pub(super) static NO_ADAPTER: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// Móc test: thả bộ vẽ đã mất GPU trên luồng này thì panic, như wgpu khi driver trả một lỗi lạ.
    pub(super) static CLOSE_PANICS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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
    /// Lý do mất GPU, từ `lose` tới `restore` (kịch bản, `InputScript::with_gpu_loss`), hoặc từ `discard` tới lúc
    /// `try_restore` có bộ vẽ mới.
    lost: Option<String>,
    /// Lịch thử tạo lại bộ vẽ khi GPU mất thật; lần mất theo kịch bản không đụng tới nó.
    recovery: GpuRecovery,
    /// Phần chép sang bộ vẽ kế tiếp; chỉ có nghĩa từ `discard` tới lúc có bộ vẽ mới.
    handover: Handover,
    /// Card của bộ vẽ đã bị `discard` gần nhất.
    pub(super) card: Option<Card>,
    /// Lỗi mà kịch bản đặt cho các thao tác texture được nhận kế tiếp (`InputScript::with_texture_failure`), cũ trước. Ở đây chứ
    /// không ở kho texture, vì bộ vẽ được tạo lười và bị thay khi mất GPU.
    failures: VecDeque<TextureFailure>,
}

/// Kết quả của [`HeadlessResources::try_restore`].
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Restore {
    /// Không lần thử nào đến hạn, hoặc nó hỏng và còn lần sau.
    Waiting,
    /// Đã có bộ vẽ mới.
    Restored,
    /// Thôi thử, vì lỗi này.
    GaveUp(Error),
}

/// Lý do của lần mất GPU theo kịch bản, dạng chữ.
const SCRIPTED: &str = "simulated";

/// Lý do của lần mất GPU theo kịch bản.
pub(super) fn scripted_loss() -> Error {
    Error::DeviceLost(SCRIPTED.into())
}

impl HeadlessResources {
    pub(super) fn new(config: OffscreenConfig) -> Self {
        Self {
            renderer: None,
            config,
            budget: None,
            attached: false,
            lost: None,
            recovery: GpuRecovery::default(),
            handover: Handover::default(),
            card: None,
            failures: VecDeque::new(),
        }
    }

    /// Lỗi `DeviceLost` của lần mất GPU mà bộ vẽ chưa được thay; `None` khi có GPU, hoặc chưa cần tới nó.
    pub(super) fn lost(&self) -> Option<Error> {
        self.lost.clone().map(Error::DeviceLost)
    }

    /// Bộ vẽ đang giữ đã mất device: lý do, để `discard`.
    pub(super) fn broken(&self) -> Option<Error> {
        self.renderer.as_ref()?.check_device().err()
    }

    /// Thả bộ vẽ đã mất GPU vì `reason`. `Err`: không thử tạo lại, vì lỗi này. Như `GpuSlot::finish_release` của cửa sổ, kể cả
    /// việc bắt panic của wgpu; khác: thả ngay trên luồng gọi, vì headless không có vòng lặp cửa sổ nào để giữ sống.
    pub(super) fn discard(&mut self, reason: Error, now: Instant) -> Result<(), Error> {
        self.lost = Some(match &reason {
            Error::DeviceLost(reason) => reason.clone(),
            other => other.to_string(),
        });
        if let Some(old) = self.renderer.take() {
            self.handover = old.handover();
            self.card = Some(old.card().clone());
            self.attached = false;
            let closed = catch_unwind(AssertUnwindSafe(|| close(old)));
            let failed = match closed {
                Ok(released) => released.err(),
                Err(_) => Some("the graphics library panicked".into()),
            };
            if let Some(why) = failed {
                self.recovery.abandon();
                return Err(Error::Device(format!(
                    "the lost GPU could not be released, restart the application ({reason}; {why})"
                )));
            }
        }
        if self.recovery.lost(now) {
            Ok(())
        } else {
            Err(reason)
        }
    }

    /// Mốc của lần thử tạo lại kế tiếp; `None` khi không có gì để chờ.
    pub(super) fn next_attempt(&self) -> Option<Instant> {
        self.recovery.next_attempt()
    }

    /// Chạy lần thử tạo lại đã đến hạn, nếu có. Mỗi lần thử ghi một dòng ra stderr.
    pub(super) fn try_restore(&mut self, clock: impl Fn() -> Instant) -> Restore {
        let Some(attempt) = self.recovery.due(clock()) else {
            return Restore::Waiting;
        };
        let number = attempt.number;
        // Vốn chạy bằng card phần mềm thì không có card thật nào để chờ.
        let accept_software = attempt.last || self.card.as_ref().is_none_or(|card| card.software);
        let created = self.create(accept_software);
        let name = |card: Option<&Card>| card.map_or("no card".into(), Card::to_string);
        let before = name(self.card.as_ref());
        let reason = self.lost.as_deref().unwrap_or_default();
        match created {
            Ok(mut renderer) => {
                eprintln!(
                    "macon-engine: GPU restored on {} at attempt {number}, was {before}, after: {reason}",
                    renderer.card()
                );
                renderer.take_over(&self.handover);
                self.renderer = Some(renderer);
                self.lost = None;
                self.recovery.restored(clock());
                Restore::Restored
            }
            Err(CreateError { error, card }) => {
                eprintln!(
                    "macon-engine: GPU recovery attempt {number} failed on {} ({error}), was {before}, after: {reason}",
                    name(card.as_ref())
                );
                // Đúng card cũ mà không còn chạy được cấu hình này thì thử lại cũng vậy; card khác thì card cũ có thể chỉ tạm vắng mặt.
                let permanent =
                    matches!(error, Error::Unsupported(_)) && card.is_some() && card == self.card;
                if self.recovery.failed(permanent, clock()) {
                    Restore::GaveUp(error)
                } else {
                    Restore::Waiting
                }
            }
        }
    }

    /// Số liệu của bộ vẽ; 0 khi chưa có. Lúc chờ có lại GPU: bộ đếm giữ nguyên, số đang giữ là 0.
    pub(super) fn stats(&self) -> ResourceStats {
        match &self.renderer {
            Some(renderer) => renderer.resource_stats(),
            None if self.lost.is_some() => {
                ResourceStats::default().continuing(&self.handover.counters)
            }
            None => ResourceStats::default(),
        }
    }

    /// GPU mất: tới `restore`, mọi lời gọi texture trả lỗi như ở cửa sổ, và không bộ vẽ nào được tạo.
    pub(super) fn lose(&mut self) {
        self.lost = Some(SCRIPTED.into());
        if let Some(renderer) = &self.renderer {
            renderer.simulate_device_lost();
        }
    }

    /// Có GPU lại: thay bộ vẽ, thả cái cũ TRƯỚC rồi mới tạo cái mới như cửa sổ. Tạo ngay chứ không đợi khung đầu, để lỗi tạo lộ ra
    /// ở đây. Chưa từng có bộ vẽ thì không tạo: ứng dụng không vẽ vẫn không cần adapter.
    pub(super) fn restore(&mut self) -> Result<(), Error> {
        self.lost = None;
        let Some(old) = self.renderer.take() else {
            return Ok(());
        };
        let handover = old.handover();
        drop(old);
        self.attached = false;
        self.renderer_or_create()?.take_over(&handover);
        Ok(())
    }

    /// Thao tác texture được nhận kế tiếp, sau các lỗi đã đặt trước, sẽ hỏng với `failure`.
    pub(super) fn fail_texture(&mut self, failure: TextureFailure) {
        self.failures.push_back(failure);
    }

    /// Gọi một thao tác tạo hay cập nhật texture trên bộ vẽ đang có, với hàng đợi lỗi của kịch bản nằm trong kho của nó.
    fn with_failures<T>(
        &mut self,
        call: impl FnOnce(&mut OffscreenRenderer) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let Some(renderer) = &mut self.renderer else {
            return Err(self.absent());
        };
        renderer.swap_texture_failures(&mut self.failures);
        let result = call(renderer);
        renderer.swap_texture_failures(&mut self.failures);
        result
    }

    /// Mức đo của bộ vẽ sẽ tạo.
    pub(super) fn set_profile_level(&mut self, level: ProfileLevel) {
        self.config.profile_level = level;
    }

    pub(super) fn set_budget(&mut self, budget: ResourceBudget) {
        self.budget = Some(budget);
        self.handover.budget = budget;
        if let Some(renderer) = &mut self.renderer {
            renderer.set_budget(budget);
        }
    }

    /// Bộ vẽ, tạo nếu chưa có. Lỗi tạo không để lại gì: lần gọi sau thử lại.
    pub(super) fn renderer_or_create(&mut self) -> Result<&mut OffscreenRenderer, Error> {
        if self.renderer.is_none() {
            if let Some(lost) = self.lost() {
                return Err(lost);
            }
            self.renderer = Some(self.create(true).map_err(|e| e.error)?);
        }
        self.renderer.as_mut().ok_or_else(nothing_yet)
    }

    /// Bộ vẽ mới theo cấu hình và ngân sách của lần chạy. `accept_software`: xem [`OffscreenRenderer::open`].
    fn create(&self, accept_software: bool) -> Result<OffscreenRenderer, CreateError> {
        let mut created = create(self.config, accept_software)?;
        if let Some(budget) = self.budget {
            created.set_budget(budget);
        }
        // Như cửa sổ về ngân sách công: path quá công của khung được hoãn và tự xin khung sau (WP-PATH 3.5). Chỉ vậy:
        // primitive bị bỏ vì ngân sách làm `headless::run` trả `Err(Budget)`, cửa sổ thì bỏ, đếm và vẫn present.
        created.use_window_path_budget();
        Ok(created)
    }

    /// Lỗi của một lời gọi texture khi không có bộ vẽ.
    fn absent(&self) -> Error {
        self.lost().unwrap_or_else(nothing_yet)
    }

    /// Bộ vẽ đang có, cho lời gọi texture không tạo nó.
    fn existing(&mut self) -> Result<&mut OffscreenRenderer, Error> {
        let absent = self.renderer.is_none().then(|| self.absent());
        self.renderer
            .as_mut()
            .ok_or_else(|| absent.unwrap_or_else(nothing_yet))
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

fn create(
    config: OffscreenConfig,
    accept_software: bool,
) -> Result<OffscreenRenderer, CreateError> {
    #[cfg(test)]
    {
        CREATIONS.with(|c| c.set(c.get() + 1));
        if NO_ADAPTER.with(|n| n.replace(n.get().saturating_sub(1))) > 0 {
            return Err(Error::NoAdapter("injected by a test".into()).into());
        }
    }
    OffscreenRenderer::open(config, accept_software)
}

/// Thả bộ vẽ (nó tự giữ khoá GPU lúc huỷ device). Có thể panic nếu driver báo lỗi lạ.
fn close(renderer: OffscreenRenderer) -> Result<(), String> {
    let released = renderer.release();
    #[cfg(test)]
    assert!(
        !CLOSE_PANICS.with(std::cell::Cell::take),
        "injected by a test"
    );
    released
}

/// Chưa có bộ vẽ thì mọi tay cầm chắc chắn không thuộc về nó.
fn nothing_yet() -> Error {
    Error::InvalidHandle("this headless run has not created any texture or mesh yet".into())
}

impl ResourceService for HeadlessResources {
    fn create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error> {
        self.renderer_or_create()?;
        self.with_failures(|renderer| renderer.create_texture(image))
    }

    fn update_texture(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        self.with_failures(|renderer| renderer.update_texture(texture, origin, image))
    }

    fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), Error> {
        // Texture cũ đã đi cùng bộ vẽ cũ nên huỷ là xong việc (như `LostGpu` của cửa sổ).
        if self.renderer.is_none() && self.lost.is_some() {
            return Ok(());
        }
        self.existing()?.destroy_texture(texture)
    }

    fn texture_info(&self, texture: TextureHandle) -> Result<TextureInfo, Error> {
        self.renderer
            .as_ref()
            .ok_or_else(|| self.absent())?
            .texture_info(texture)
    }

    fn texture_status(&self, texture: TextureHandle) -> Result<TextureStatus, Error> {
        self.renderer
            .as_ref()
            .ok_or_else(|| self.absent())?
            .texture_status(texture)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn create_texture_blocking(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error> {
        self.renderer_or_create()?;
        self.with_failures(|renderer| renderer.create_texture_blocking(image))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn update_texture_blocking(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        self.with_failures(|renderer| renderer.update_texture_blocking(texture, origin, image))
    }

    fn max_texture_dimension(&self) -> Option<u32> {
        self.renderer
            .as_ref()
            .map(OffscreenRenderer::max_texture_dimension)
    }

    fn create_mesh(&mut self, mesh: &MeshData) -> Result<MeshHandle, Error> {
        self.renderer_or_create()?.create_mesh(mesh)
    }

    fn destroy_mesh(&mut self, mesh: MeshHandle) -> Result<(), Error> {
        // Như `destroy_texture`: lưới cũ đã đi cùng bộ vẽ cũ.
        if self.renderer.is_none() && self.lost.is_some() {
            return Ok(());
        }
        self.existing()?.destroy_mesh(mesh)
    }

    fn mesh_status(&self, mesh: MeshHandle) -> Result<MeshStatus, Error> {
        self.renderer
            .as_ref()
            .ok_or_else(|| self.absent())?
            .mesh_status(mesh)
    }

    fn create_quads(&mut self, quads: &[Quad]) -> Result<QuadGroupHandle, Error> {
        self.renderer_or_create()?.create_quads(quads)
    }

    fn update_quads(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        quads: &[Quad],
    ) -> Result<(), Error> {
        self.existing()?.update_quads(group, first, quads)
    }

    fn set_quad_colors(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        colors: &[Color],
    ) -> Result<(), Error> {
        self.existing()?.set_quad_colors(group, first, colors)
    }

    fn set_quad_edges(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        edges: &[QuadEdges],
    ) -> Result<(), Error> {
        self.existing()?.set_quad_edges(group, first, edges)
    }

    fn destroy_quads(&mut self, group: QuadGroupHandle) -> Result<(), Error> {
        // Như `destroy_texture`: nhóm cũ đã đi cùng bộ vẽ cũ.
        if self.renderer.is_none() && self.lost.is_some() {
            return Ok(());
        }
        self.existing()?.destroy_quads(group)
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
