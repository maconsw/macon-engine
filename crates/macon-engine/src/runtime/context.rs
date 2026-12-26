//! `Context`: công cụ ứng dụng dùng trong `App::event`. Không biết `winit`.

use std::time::Duration;

use crate::display_list::DisplayList;
use crate::error::Error;
use crate::geometry::{Color, EdgeInsets, Rect, Size};
use crate::graphics::image::DecodedImage;
use crate::graphics::quads::{Quad, QuadEdges, QuadGroupHandle};
use crate::graphics::scene3d::{MeshData, MeshHandle, MeshStatus};
use crate::graphics::texture::{TextureHandle, TextureInfo, TextureStatus};
use crate::memory::{
    CacheDesc, CacheError, CacheHandle, MemoryLedger, MemoryPressure, MemoryProfile, MemoryStats,
    Reservation,
};
use crate::profile::{FrameStats, ProfileLevel};
use crate::resource::{ResourceBudget, ResourceStats};
use crate::runtime::clipboard::{ClipboardError, PendingWrite, check_text_len};
use crate::runtime::event::RedrawMode;
use crate::runtime::input::CursorIcon;
use crate::runtime::loop_state::Commands;
use crate::runtime::resources::ResourceService;
use crate::runtime::scheduler::{Proxy, TimerId, TimerKind, Timers};
use crate::runtime::title::sanitize_title;
use crate::runtime::window::{SystemTheme, WindowCommand};
use crate::text::{FontConfig, FontFamily, FontId, TextStyle, TextSystem};
use crate::time::Instant;

/// Công cụ ứng dụng dùng trong `App::event`. Các lệnh có hiệu lực sau khi `event` trả về, trừ phần chữ, hẹn giờ, texture và lưới 3D.
///
/// Các hàm texture (`create_texture`, `update_texture`, `destroy_texture`, ...) có hiệu lực ngay trong `event`; kết quả GPU
/// tới sau bằng [`PlatformEvent::TextureStatus`](crate::platform::PlatformEvent::TextureStatus). Ở headless, lần tạo texture
/// đầu tiên tạo bộ vẽ, nên cần adapter GPU kể cả khi ứng dụng không vẽ gì; ứng dụng không vẽ và không tạo texture thì không
/// cần.
pub struct Context<'a> {
    pub(crate) text: &'a mut TextSystem,
    pub(crate) memory: &'a mut MemoryLedger,
    pub(crate) timers: &'a mut Timers,
    pub(crate) proxy: &'a Proxy,
    pub(crate) now: Instant,
    pub(crate) stats: ResourceStats,
    /// `FrameStats` của lần thử khung gần nhất đã kết thúc, chụp lúc sự kiện bắt đầu.
    pub(crate) frame_stats: FrameStats,
    /// Id của lần thử khung đang chạy: `Some` chỉ trong dispatch `RedrawRequested`.
    pub(crate) frame_attempt: Option<u64>,
    /// Vùng an toàn lúc sự kiện bắt đầu.
    pub(crate) safe_area: EdgeInsets,
    /// Theme của hệ thống lúc sự kiện bắt đầu; `None` là không biết.
    pub(crate) system_theme: Option<SystemTheme>,
    pub(crate) commands: Commands,
    /// Bộ vẽ giữ texture của ứng dụng; `None` khi `Context` không có bộ vẽ. `+ 'static` là bắt buộc: thiếu nó, giới hạn mặc
    /// định của `dyn` là `'a` và `Context<'a>` mất tính hiệp biến theo `'a`.
    pub(crate) resources: Option<&'a mut (dyn ResourceService + 'static)>,
}

impl<'a> Context<'a> {
    /// Dựng `Context` cho một lần `App::event` (dùng chung với đường headless).
    pub(crate) fn new(
        text: &'a mut TextSystem,
        memory: &'a mut MemoryLedger,
        timers: &'a mut Timers,
        proxy: &'a Proxy,
        now: Instant,
    ) -> Self {
        Self {
            text,
            memory,
            timers,
            proxy,
            now,
            stats: ResourceStats::default(),
            frame_stats: FrameStats::default(),
            frame_attempt: None,
            safe_area: EdgeInsets::ZERO,
            system_theme: None,
            commands: Commands::default(),
            resources: None,
        }
    }

    /// Bộ vẽ nhận các lời gọi texture. Không có bộ vẽ không phải là mất device, nên lỗi là `Error::Device`.
    pub(crate) fn service(&mut self) -> Result<&mut (dyn ResourceService + 'static), Error> {
        self.resources.as_deref_mut().ok_or_else(no_renderer)
    }

    /// Như [`service`](Self::service), cho hàm chỉ đọc.
    fn reader(&self) -> Result<&(dyn ResourceService + 'static), Error> {
        self.resources.as_deref().ok_or_else(no_renderer)
    }

    /// Lấy các lệnh ứng dụng đã ghi.
    pub(crate) fn into_commands(self) -> Commands {
        self.commands
    }
}

fn no_renderer() -> Error {
    Error::Device("no GPU renderer in this context".into())
}

impl Context<'_> {
    /// Yêu cầu một khung `RedrawRequested` nữa.
    pub fn request_redraw(&mut self) {
        self.commands.redraw = true;
    }

    /// Tay cầm để luồng nền gọi `Proxy::wake`/`request_redraw`. Lấy ở sự kiện đầu rồi đưa cho luồng.
    pub fn proxy(&self) -> Proxy {
        self.proxy.clone()
    }

    /// Hẹn một khung `RedrawRequested` sau `delay`. Hẹn redraw cùng đến hạn gộp thành một khung.
    /// Lỗi `Error::Budget` nếu tràn `Instant` hoặc quá nhiều hẹn đang chờ. Huỷ bằng `cancel_timer`.
    pub fn request_redraw_after(&mut self, delay: Duration) -> Result<TimerId, Error> {
        self.timers.after(self.now, delay, TimerKind::Redraw)
    }

    /// Hẹn một khung `RedrawRequested` tại `deadline` (đã qua thì ở vòng lặp kế tiếp).
    pub fn request_redraw_at(&mut self, deadline: Instant) -> Result<TimerId, Error> {
        self.timers.at(deadline, TimerKind::Redraw)
    }

    /// Hẹn một `PlatformEvent::Timer(id)` sau `delay` (một lần; muốn lặp thì hẹn lại).
    pub fn set_timer_after(&mut self, delay: Duration) -> Result<TimerId, Error> {
        self.timers.after(self.now, delay, TimerKind::Notify)
    }

    /// Hẹn một `PlatformEvent::Timer(id)` tại `deadline`.
    pub fn set_timer_at(&mut self, deadline: Instant) -> Result<TimerId, Error> {
        self.timers.at(deadline, TimerKind::Notify)
    }

    /// Huỷ hẹn giờ chưa bắn, có hiệu lực ngay. `false` nếu id lạ, đã bắn hoặc đã huỷ.
    pub fn cancel_timer(&mut self, id: TimerId) -> bool {
        self.timers.cancel(id)
    }

    /// Đổi chế độ vẽ; giữ nguyên cho tới khi đổi lại. Mặc định `OnDemand`.
    pub fn set_redraw_mode(&mut self, mode: RedrawMode) {
        self.commands.mode = Some(mode);
    }

    /// **Experimental.** Phần mỗi cạnh vùng client bị hệ thống che (thanh trạng thái, thanh điều hướng, tai thỏ).
    ///
    /// Đơn vị dp, cùng hệ toạ độ với `Resized::size`; mỗi lề hữu hạn và không âm. Engine không tự thu nhỏ vùng vẽ: vẽ nền tràn
    /// cả cửa sổ, đặt nội dung cách mép theo các lề này. Có giá trị từ `Resized` đầu tiên nếu hệ thống đã báo; đổi sau đó thì có
    /// [`PlatformEvent::SafeAreaChanged`](crate::platform::PlatformEvent::SafeAreaChanged).
    ///
    /// Chỉ Android và iOS (chưa chạy trên iOS) có thể khác 0. Desktop và web luôn là [`EdgeInsets::ZERO`]; headless theo kịch bản.
    /// Đừng dùng để đoán bàn phím ảo: trên Android lề dưới có thể gồm cả bàn phím. Từ Android 15 với `targetSdk` 35, giá trị có
    /// thể là 0 dù thanh hệ thống vẫn che (chưa kiểm).
    pub fn safe_area_insets(&self) -> EdgeInsets {
        self.safe_area
    }

    /// **Experimental.** Chế độ sáng hay tối mà người dùng đặt cho hệ điều hành; `None` là hệ thống không cho biết (không phải
    /// "sáng"), khi đó ứng dụng tự chọn.
    ///
    /// Có giá trị ngay từ sự kiện đầu tiên; đổi sau đó thì có
    /// [`PlatformEvent::SystemThemeChanged`](crate::platform::PlatformEvent::SystemThemeChanged). Engine chỉ báo, không tự đổi màu
    /// gì.
    ///
    /// Có trên Windows, macOS (chưa chạy) và web. Windows đang bật tương phản cao thì là [`SystemTheme::Light`]. Linux, Android và
    /// iOS luôn là `None`. Headless theo kịch bản, trước đó là `None`.
    pub fn system_theme(&self) -> Option<SystemTheme> {
        self.system_theme
    }

    /// Số liệu tài nguyên GPU của bộ vẽ cửa sổ tại thời điểm bắt đầu sự kiện này (ảnh chụp, không cập
    /// nhật trong lúc xử lý). Cửa sổ: số liệu của bộ vẽ cửa sổ. Headless: của `OffscreenRenderer` (0 cho tới khi
    /// khung đầu tiên hoặc lần tạo texture đầu tiên tạo bộ vẽ lười).
    pub fn resource_stats(&self) -> ResourceStats {
        self.stats
    }

    /// Đặt ngân sách tài nguyên cho các khung và lời gọi texture SAU sự kiện này (xem [`ResourceBudget`]); gọi lần cuối thắng. Ngân sách
    /// tính cả texture của surface theo ước tính. Headless áp cho `OffscreenRenderer` (vượt ngân sách thì khung
    /// vẽ trả `Error::Budget`).
    pub fn set_budget(&mut self, budget: ResourceBudget) {
        self.commands.budget = Some(budget);
    }

    /// Tạo texture từ `image` (RGBA8 sRGB, alpha thẳng; lưu đã nhân alpha tuyến tính). Có hiệu lực ngay, không chờ `event`
    /// trả về.
    ///
    /// `Ok` nghĩa là engine đã nhận: texture là `Pending` cho tới khi engine phân giải kết quả GPU, sau khi `event` trả về
    /// và không cần vẽ khung nào. Kết quả tới bằng
    /// [`PlatformEvent::TextureStatus`](crate::platform::PlatformEvent::TextureStatus). Vẽ texture bằng
    /// `Primitive::Image`.
    ///
    /// Lời gọi nhân alpha và ghi dữ liệu trên luồng gọi, nên ảnh lớn làm chậm luồng UI: hãy giải mã ở luồng nền, gửi
    /// [`DecodedImage`] về rồi gọi [`Proxy::wake`]. Khi thiếu ngân sách mà byte của texture đã huỷ đủ bù, hoặc khi dữ liệu
    /// ghi mà GPU chưa chép vượt 64 MiB, lời gọi có thể chờ GPU, tối đa 10 giây.
    ///
    /// On the web the call never waits. When only the bytes of destroyed resources would make room, it returns
    /// `Error::Budget`: draw a frame, then try again in a later event. The 64 MiB limit does not apply. The browser reports a
    /// GPU failure later and without naming the texture, so there [`TextureStatus::Ready`] does not prove that the GPU
    /// accepted it; the failure is an error of a later frame
    /// ([`PlatformEvent::Frame`](crate::platform::PlatformEvent::Frame)).
    ///
    /// Lỗi, khi đó không có texture nào được tạo:
    ///
    /// - `Error::InvalidSize`: cạnh vượt [`max_texture_dimension`](Self::max_texture_dimension);
    /// - `Error::Budget`: vượt [`ResourceBudget`] đang có hiệu lực ([`set_budget`](Self::set_budget) trong cùng sự kiện chưa
    ///   có hiệu lực), hoặc chờ GPU quá hạn;
    /// - `Error::DeviceLost`: đã mất device;
    /// - `Error::NoAdapter`: chỉ headless, khi đây là lời gọi đầu cần GPU mà máy không có adapter;
    /// - `Error::Device`: `Context` không có bộ vẽ, hoặc không tạo được device.
    ///
    /// ```no_run
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::graphics::texture::TextureHandle;
    /// use macon_engine::platform::Context;
    ///
    /// fn show(ctx: &mut Context) -> Result<TextureHandle, macon_engine::Error> {
    ///     let image = DecodedImage::from_rgba8(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 128])?;
    ///     ctx.create_texture(&image)
    /// }
    /// ```
    pub fn create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error> {
        self.service()?.create_texture(image)
    }

    /// Thay vùng cỡ `image` tại `origin` (pixel, góc trên-trái) của `texture`. Có hiệu lực ngay; `Ok` ⇒ texture về `Pending`
    /// tới lượt phân giải kế tiếp, như ở [`create_texture`](Self::create_texture). Nhiều lần cập nhật trong một sự kiện cho
    /// một [`PlatformEvent::TextureStatus`](crate::platform::PlatformEvent::TextureStatus).
    ///
    /// Lỗi, khi đó texture không đổi:
    ///
    /// - `Error::InvalidSize`: vùng không nằm trọn trong texture;
    /// - `Error::InvalidHandle`: tay cầm đã huỷ hay của bộ vẽ khác, hoặc texture đã `Failed` (huỷ rồi tạo lại);
    /// - `Error::Budget`: thiếu bộ đệm CPU để nhân alpha, quá 1.024 thao tác chờ trên texture này, hoặc chờ GPU quá hạn;
    /// - `Error::DeviceLost`: đã mất device;
    /// - `Error::Device`: `Context` không có bộ vẽ.
    ///
    /// ```no_run
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::graphics::texture::TextureHandle;
    /// use macon_engine::platform::Context;
    ///
    /// fn mark(ctx: &mut Context, texture: TextureHandle) -> Result<(), macon_engine::Error> {
    ///     let dot = DecodedImage::from_rgba8(1, 1, vec![0, 255, 0, 255])?;
    ///     ctx.update_texture(texture, (4, 2), &dot)
    /// }
    /// ```
    pub fn update_texture(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        self.service()?.update_texture(texture, origin, image)
    }

    /// Huỷ `texture` ở mọi trạng thái, kể cả `Pending`, `Failed` và sau khi mất device. Tay cầm chết ngay, và texture không
    /// sinh thêm sự kiện nào.
    ///
    /// Byte của nó còn trong [`ResourceStats::gpu_bytes_held`] tới khi GPU xong và engine biết điều đó. Ở cửa sổ cần ít nhất
    /// hai khung sau lần huỷ, và engine không tự xin khung: cửa sổ đứng yên giữ byte tới khi có thêm khung hoặc tới khi một
    /// lần tạo thiếu chỗ.
    ///
    /// Lỗi: `Error::InvalidHandle` khi tay cầm đã huỷ hay của bộ vẽ khác; `Error::Device` khi `Context` không có bộ vẽ.
    ///
    /// ```no_run
    /// use macon_engine::graphics::texture::TextureHandle;
    /// use macon_engine::platform::Context;
    ///
    /// fn hide(ctx: &mut Context, shown: &mut Option<TextureHandle>) -> Result<(), macon_engine::Error> {
    ///     match shown.take() {
    ///         Some(texture) => ctx.destroy_texture(texture),
    ///         None => Ok(()),
    ///     }
    /// }
    /// ```
    pub fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), Error> {
        self.service()?.destroy_texture(texture)?;
        self.commands.freed = true;
        Ok(())
    }

    /// Creates a group of quads that stays on the GPU (**Experimental**). Draw it with
    /// [`DisplayList::push_quads`](crate::display_list::DisplayList::push_quads); see [`graphics::quads`](crate::graphics::quads).
    ///
    /// It takes 28 bytes per quad from the [`ResourceBudget`] until it is destroyed. The number of quads is fixed: to add
    /// or remove some, create another group. When the GPU is lost the group is gone; create it again on
    /// [`PlatformEvent::GpuRestored`](crate::platform::PlatformEvent::GpuRestored).
    ///
    /// Errors, which change nothing: `Error::InvalidSize` for an empty slice, a number that is not finite or a negative
    /// size; `Error::Budget` when it does not fit the budget or the device; `Error::DeviceLost`;
    /// `Error::Device` when there is no renderer yet.
    ///
    /// When only the bytes of destroyed resources would make room, the call waits for the GPU, up to 10 seconds. On the web
    /// it cannot wait and returns `Error::Budget`: draw a frame, then try again in a later event.
    ///
    /// On the web `Ok` does not mean that the GPU accepted the group. If it ran out of memory, the call still returns `Ok`,
    /// and the failure is an error of a later frame ([`PlatformEvent::Frame`](crate::platform::PlatformEvent::Frame)) that
    /// does not say which group caused it. The same holds for [`update_quads`](Self::update_quads) and
    /// [`set_quad_colors`](Self::set_quad_colors).
    pub fn create_quads(&mut self, quads: &[Quad]) -> Result<QuadGroupHandle, Error> {
        self.service()?.create_quads(quads)
    }

    /// Replaces the quads of `group` starting at index `first` (**Experimental**). Uploads only those quads.
    ///
    /// Coordinates keep the precision of the area the group covered when it was created. Errors: `Error::InvalidSize` when
    /// the range does not fit the group or a quad is not valid, `Error::InvalidHandle` for a dead or foreign handle,
    /// `Error::Budget` when the GPU does not take earlier uploads in time (never on the web), `Error::DeviceLost`;
    /// `Error::Device` when there is no renderer yet. Ask for a
    /// frame with [`request_redraw`](Self::request_redraw) to see the change.
    pub fn update_quads(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        quads: &[Quad],
    ) -> Result<(), Error> {
        self.service()?.update_quads(group, first, quads)
    }

    /// Replaces only the colors of the quads of `group` starting at index `first` (**Experimental**): 4 bytes per quad.
    /// Errors as in [`update_quads`](Self::update_quads).
    pub fn set_quad_colors(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        colors: &[Color],
    ) -> Result<(), Error> {
        self.service()?.set_quad_colors(group, first, colors)
    }

    /// Chooses which edges of the quads of `group` get the outline, starting at index `first` (**Experimental**). See
    /// [`QuadEdges`] and [`QuadGroupPrimitive::with_outline`](crate::graphics::quads::QuadGroupPrimitive::with_outline).
    ///
    /// Quads that were never named here have all four edges, and [`update_quads`](Self::update_quads) keeps the edges. It
    /// uploads 4 bytes per quad named. The first call that leaves out an edge also takes 4 bytes for **every** quad of the
    /// group from the [`ResourceBudget`], until the group is destroyed; a group that never needs it takes nothing.
    ///
    /// Errors as in [`update_quads`](Self::update_quads), and `Error::Budget` when those bytes do not fit; an error changes
    /// no edge. On the web the call never waits for the GPU, as in [`create_quads`](Self::create_quads).
    pub fn set_quad_edges(
        &mut self,
        group: QuadGroupHandle,
        first: usize,
        edges: &[QuadEdges],
    ) -> Result<(), Error> {
        self.service()?.set_quad_edges(group, first, edges)
    }

    /// Destroys `group` (**Experimental**), also after the GPU was lost. The handle is dead at once; its bytes return to
    /// the budget when the GPU is done with it. A second call gives `Error::InvalidHandle`.
    pub fn destroy_quads(&mut self, group: QuadGroupHandle) -> Result<(), Error> {
        self.service()?.destroy_quads(group)?;
        self.commands.freed = true;
        Ok(())
    }

    /// Kích thước, byte và trạng thái của `texture`. Chỉ đọc, không phân giải gì. Lỗi như
    /// [`texture_status`](Self::texture_status).
    ///
    /// ```no_run
    /// use macon_engine::graphics::texture::TextureHandle;
    /// use macon_engine::platform::Context;
    ///
    /// fn bytes(ctx: &Context, texture: TextureHandle) -> Result<u64, macon_engine::Error> {
    ///     let info = ctx.texture_info(texture)?;
    ///     println!("{}x{}: {:?}", info.width, info.height, info.status);
    ///     Ok(info.bytes)
    /// }
    /// ```
    pub fn texture_info(&self, texture: TextureHandle) -> Result<TextureInfo, Error> {
        self.reader()?.texture_info(texture)
    }

    /// Trạng thái kết quả GPU của `texture`. Chỉ đọc: texture vừa tạo hay cập nhật trong sự kiện này luôn là `Pending`, trừ
    /// khi dùng bản `*_blocking`.
    ///
    /// Lỗi: `Error::InvalidHandle` khi tay cầm đã huỷ hay của bộ vẽ khác; `Error::DeviceLost` khi đã mất device, với mọi tay
    /// cầm; `Error::Device` khi `Context` không có bộ vẽ.
    ///
    /// ```no_run
    /// use macon_engine::graphics::texture::{TextureHandle, TextureStatus};
    /// use macon_engine::platform::Context;
    ///
    /// fn usable(ctx: &Context, texture: TextureHandle) -> bool {
    ///     ctx.texture_status(texture) == Ok(TextureStatus::Ready)
    /// }
    /// ```
    pub fn texture_status(&self, texture: TextureHandle) -> Result<TextureStatus, Error> {
        self.reader()?.texture_status(texture)
    }

    /// **Experimental.** Copies `mesh` to the GPU and returns its handle, to be used in an
    /// [`Object3d`](crate::graphics::Object3d). It takes effect at once, and the mesh can be drawn in this very event.
    ///
    /// The mesh lives until [`destroy_mesh`](Self::destroy_mesh) or until the GPU is lost. After
    /// [`PlatformEvent::GpuRestored`](crate::platform::PlatformEvent::GpuRestored) every old handle gives
    /// `Error::InvalidHandle`: create the meshes again there. No event reports the result; read
    /// [`mesh_status`](Self::mesh_status).
    ///
    /// The call writes the data on the calling thread, so build large meshes on another thread and send the
    /// [`MeshData`] back. When the budget is short but the bytes of destroyed meshes, textures and quad groups would cover
    /// it, the call waits for the GPU, up to 10 seconds. On the web it cannot wait and returns `Error::Budget`: draw a frame,
    /// then try again in a later event.
    ///
    /// Errors, none of which creates a mesh:
    ///
    /// - `Error::Budget`: the mesh does not fit the [`ResourceBudget`] in force, one of its buffers is larger than the
    ///   device allows, or the wait timed out;
    /// - `Error::DeviceLost`: the GPU is lost;
    /// - `Error::NoAdapter`: headless only, when this is the first call that needs a GPU and the machine has none;
    /// - `Error::Device`: this `Context` has no renderer, or the device could not be created.
    ///
    /// ```no_run
    /// use macon_engine::graphics::{MeshData, MeshHandle};
    /// use macon_engine::platform::{App, Context, PlatformEvent};
    ///
    /// struct Viewer {
    ///     data: MeshData,
    ///     mesh: Option<MeshHandle>,
    /// }
    ///
    /// impl App for Viewer {
    ///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
    ///         match event {
    ///             // The new GPU has none of the old meshes.
    ///             PlatformEvent::GpuRestored => self.mesh = ctx.create_mesh(&self.data).ok(),
    ///             PlatformEvent::RedrawRequested if self.mesh.is_none() => {
    ///                 self.mesh = ctx.create_mesh(&self.data).ok();
    ///             }
    ///             _ => {}
    ///         }
    ///     }
    /// }
    /// ```
    pub fn create_mesh(&mut self, mesh: &MeshData) -> Result<MeshHandle, Error> {
        self.service()?.create_mesh(mesh)
    }

    /// **Experimental.** Destroys `mesh`, whatever its status. The handle dies at once, and cells that still use it are
    /// drawn without the object.
    ///
    /// Its bytes stay in [`ResourceStats::gpu_bytes_held`] until the GPU is done with it, like those of a
    /// [destroyed texture](Self::destroy_texture). While the GPU of a window is lost the call returns `Ok`: the mesh is
    /// already gone.
    ///
    /// Errors: `Error::InvalidHandle` when the handle is dead or belongs to another renderer; `Error::Device` when this
    /// `Context` has no renderer.
    pub fn destroy_mesh(&mut self, mesh: MeshHandle) -> Result<(), Error> {
        self.service()?.destroy_mesh(mesh)?;
        self.commands.freed = true;
        Ok(())
    }

    /// **Experimental.** What the GPU said about `mesh`. Read-only. On the web this stays [`MeshStatus::Pending`]; do not
    /// wait for [`MeshStatus::Ready`] there.
    ///
    /// Errors: `Error::InvalidHandle` when the handle is dead or belongs to another renderer; `Error::DeviceLost` while the
    /// GPU is lost, for any handle; `Error::Device` when this `Context` has no renderer.
    pub fn mesh_status(&self, mesh: MeshHandle) -> Result<MeshStatus, Error> {
        self.reader()?.mesh_status(mesh)
    }

    /// Cạnh lớn nhất (pixel) của texture trên device này; có thể nhỏ hơn giới hạn của bộ giải mã ảnh. `None` khi chưa có bộ
    /// vẽ: headless chỉ tạo bộ vẽ ở lần tạo texture đầu hoặc khung đầu, và hỏi không làm nó được tạo.
    ///
    /// ```no_run
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::platform::Context;
    ///
    /// fn fits(ctx: &Context, image: &DecodedImage) -> bool {
    ///     let side = image.width().max(image.height());
    ///     ctx.max_texture_dimension().is_none_or(|max| side <= max)
    /// }
    /// ```
    pub fn max_texture_dimension(&self) -> Option<u32> {
        self.resources.as_deref()?.max_texture_dimension()
    }

    /// Native-only, blocking: [`create_texture`](Self::create_texture) rồi phân giải ngay riêng texture đó. `Ok` ⇒ texture đã
    /// `Ready`; sự kiện của nó vẫn tới sau `event`. Không chờ GPU chép xong.
    ///
    /// Lỗi như `create_texture`, cộng lỗi mà GPU báo cho chính lần tạo: hết bộ nhớ ⇒ `Error::Budget`, lỗi validation ⇒
    /// `Error::Device`, mất device ⇒ `Error::DeviceLost`. Khi đó engine đã tự huỷ texture; byte của nó về như ở
    /// [`destroy_texture`](Self::destroy_texture), nên một lần tạo ngay sau đó có thể phải chờ GPU.
    ///
    /// ```no_run
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::graphics::texture::TextureStatus;
    /// use macon_engine::platform::Context;
    ///
    /// fn load(ctx: &mut Context, image: &DecodedImage) -> Result<(), macon_engine::Error> {
    ///     let texture = ctx.create_texture_blocking(image)?;
    ///     assert_eq!(ctx.texture_status(texture)?, TextureStatus::Ready);
    ///     Ok(())
    /// }
    /// ```
    #[cfg(not(target_arch = "wasm32"))]
    pub fn create_texture_blocking(
        &mut self,
        image: &DecodedImage,
    ) -> Result<TextureHandle, Error> {
        self.service()?.create_texture_blocking(image)
    }

    /// Native-only, blocking: [`update_texture`](Self::update_texture) rồi phân giải ngay mọi thao tác còn chờ của riêng
    /// `texture`. `Ok` ⇒ texture đã `Ready`. Không chờ GPU chép xong.
    ///
    /// Lỗi có hai loại, và loại lỗi **không** phân biệt được chúng (vd. `Error::Budget` có thể là quá 1.024 thao tác chờ hoặc
    /// GPU hết bộ nhớ):
    ///
    /// - lời gọi bị từ chối, như ở `update_texture`: texture không đổi;
    /// - GPU báo lỗi sau khi lời gọi đã được nhận (hết bộ nhớ ⇒ `Error::Budget`, lỗi validation ⇒ `Error::Device`, mất
    ///   device ⇒ `Error::DeviceLost`): không hoàn tác được, texture thành `Failed`. Lỗi là của thao tác hỏng **đầu tiên**
    ///   còn chờ, nên có thể thuộc một `update_texture` trước đó dù lần ghi này thành công.
    ///
    /// Sau `Err`, gọi [`texture_status`](Self::texture_status): `Failed` thì huỷ texture rồi tạo lại.
    ///
    /// ```no_run
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::graphics::texture::{TextureHandle, TextureStatus};
    /// use macon_engine::platform::Context;
    ///
    /// fn replace(ctx: &mut Context, texture: TextureHandle, image: &DecodedImage) {
    ///     if let Err(e) = ctx.update_texture_blocking(texture, (0, 0), image) {
    ///         eprintln!("cập nhật lỗi: {e}");
    ///         if let Ok(TextureStatus::Failed(_)) = ctx.texture_status(texture) {
    ///             let _ = ctx.destroy_texture(texture);
    ///         }
    ///     }
    /// }
    /// ```
    #[cfg(not(target_arch = "wasm32"))]
    pub fn update_texture_blocking(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        self.service()?
            .update_texture_blocking(texture, origin, image)
    }

    /// Số đo của lần thử khung GẦN NHẤT ĐÃ KẾT THÚC (ảnh chụp lúc sự kiện này bắt đầu; xem
    /// [`FrameStats`]). Trong `RedrawRequested` đó là lần thử trước lần đang chạy. Chưa có lần thử nào thì
    /// là `FrameStats::default()` (`frame_attempt_id == 0`). Engine không giữ lịch sử: muốn p50/p95/p99
    /// thì đọc ở mỗi sự kiện, gom lại rồi dùng [`crate::profile::FrameReport`] (bản ghi trùng id được bỏ).
    ///
    /// Cửa sổ, headless: mỗi `RedrawRequested` là một lần thử.
    pub fn frame_stats(&self) -> FrameStats {
        self.frame_stats
    }

    /// Id của lần thử khung đang chạy: `Some` CHỈ trong `RedrawRequested` (lần thử bắt đầu trước khi app
    /// được gọi), `None` ở mọi sự kiện khác. UI ghi đúng số này để ghép số của mình với `FrameStats` của
    /// engine; không tự suy ra id (không `+ 1` từ `frame_stats()`), vì lần thử có thể bị bỏ, lỗi hay thử
    /// lại mà không present (ADR 0017 QĐ-14.1).
    pub fn frame_attempt_id(&self) -> Option<u64> {
        self.frame_attempt
    }

    /// Đặt mức đo của profiler (xem [`ProfileLevel`]). Lệnh hoãn: áp từ lần thử khung KẾ TIẾP; lần gọi
    /// cuối trong một sự kiện thắng. Mặc định `ProfileLevel::Counters`.
    pub fn set_profile_level(&mut self, level: ProfileLevel) {
        self.commands.profile_level = Some(level);
    }

    /// Thoát vòng lặp.
    pub fn exit(&mut self) {
        self.commands.exit = true;
    }

    /// Đặt display list cho khung hiện tại (vẽ trên màu xoá, mặc định đen). Hợp đồng: chỉ được
    /// present trong `RedrawRequested`, vào cuối xử lý sự kiện đó; gọi lần cuối thắng; nếu không gọi
    /// `draw`/`clear` thì giữ khung trước. Gọi ở sự kiện khác không present mà tự hẹn một
    /// `RedrawRequested`.
    pub fn draw(&mut self, list: DisplayList) {
        self.commands.list = Some(list);
    }

    /// Xoá khung hiện tại bằng `color` rồi present; cùng hợp đồng với [`Context::draw`].
    pub fn clear(&mut self, color: Color) {
        self.commands.clear = Some(color);
    }

    /// Đặt hình con trỏ chuột.
    pub fn set_cursor(&mut self, icon: CursorIcon) {
        self.commands.cursor = Some(icon);
    }

    /// Đổi tiêu đề cửa sổ sau khi `event` trả về; lần gọi cuối trong một sự kiện thắng. Engine chỉ gọi hệ
    /// điều hành khi tiêu đề khác lần đã áp trước đó, nên gọi lặp lại cùng một chuỗi không gọi hệ điều hành
    /// thêm lần nào; chi phí lọc mỗi lần gọi bị chặn (xem dưới), không tăng theo độ dài chuỗi.
    ///
    /// Tiêu đề có thể đến từ nguồn không tin cậy (vd. chuỗi OSC của chương trình chạy trong terminal), nên
    /// engine lọc trước khi áp: BỎ mọi ký tự điều khiển (C0 và C1, gồm `\x1b`, `\n`, `\r`, `\t`, DEL), dấu
    /// phân tách dòng/đoạn U+2028/2029 và các ký tự định dạng hai chiều (U+061C, U+200E, U+200F,
    /// U+202A..202E, U+2066..2069); rồi cắt còn tối đa 1024 ký tự Unicode ở ranh giới grapheme (cụm bị cắt
    /// ngang thì bỏ nguyên cụm). Chuỗi Việt có dấu, emoji và ZWJ được giữ nguyên. Chi phí bị chặn: chỉ duyệt
    /// tối đa 8192 ký tự đầu vào đầu tiên (kể cả ký tự bị lọc), phần sau bị bỏ; chuỗi không bị sao chép.
    ///
    /// Headless: KHÔNG làm gì (không có cửa sổ); hợp lệ để gọi.
    pub fn set_title(&mut self, title: impl AsRef<str>) {
        self.commands.title = Some(sanitize_title(title.as_ref()));
    }

    /// Gửi một lệnh cho cửa sổ của sự kiện đang xử lý (kéo, thu nhỏ, phóng to, menu hệ thống; xem
    /// [`WindowCommand`]). **Experimental**: có thể đổi ở bản sau.
    ///
    /// Lệnh hoãn: áp sau khi `event` trả về; lần gọi cuối trong một sự kiện thắng. Không làm gì nếu ứng dụng đã
    /// gọi `exit` trong cùng sự kiện, chưa có cửa sổ, chạy headless, hoặc nền tảng không hỗ trợ lệnh.
    pub fn window_command(&mut self, command: WindowCommand) {
        self.commands.window = Some(command);
    }

    /// Báo vùng (dp, gốc ở góc trên-trái cửa sổ) của con trỏ/ô đang nhập để hệ điều hành đặt cửa
    /// sổ gợi ý của IME cạnh đó. Đổi sang pixel vật lý đúng một lần ở ranh giới nền tảng. Gọi lại
    /// mỗi khi con trỏ đổi chỗ; lần gọi cuối trong một sự kiện thắng.
    ///
    /// Headless: KHÔNG làm gì (không có IME); hợp lệ để gọi, chỉ kiểm tham số. Lỗi
    /// `Error::InvalidSize` nếu toạ độ không hữu hạn hoặc kích thước âm (không áp dụng gì).
    pub fn set_ime_cursor_area(&mut self, area: Rect) -> Result<(), Error> {
        let finite = [
            area.origin.x,
            area.origin.y,
            area.size.width,
            area.size.height,
        ]
        .iter()
        .all(|v| v.is_finite());
        if !finite || area.size.width < 0.0 || area.size.height < 0.0 {
            return Err(Error::InvalidSize(format!(
                "IME cursor area must be finite with non-negative size: {area:?}"
            )));
        }
        self.commands.ime_area = Some(area);
        Ok(())
    }

    /// Bật hoặc tắt IME (bộ gõ) của cửa sổ. Lệnh hoãn: có hiệu lực sau khi `App::event` trả về, lần
    /// gọi cuối trong một sự kiện thắng, và engine chỉ báo cho hệ điều hành khi giá trị thật sự đổi.
    /// Không gọi thì giữ nguyên.
    ///
    /// Mặc định khi mở cửa sổ là `true` (IME bật). Tắt IME khi không có ô nhập để phím tắt không bị
    /// bộ gõ nuốt; bật lại khi ô nhập nhận focus. Khi IME tắt, phím ký tự về app qua
    /// `PlatformEvent::Key` và `PlatformEvent::TextInput`, không có `ImePreedit`.
    ///
    /// Hành vi khi tắt IME giữa lúc đang soạn (có phát `ImeDisabled` không, có commit dở không) là
    /// chưa kiểm; xem mục "Cần kiểm tay" trong `docs/SDK.md`.
    ///
    /// Headless: KHÔNG làm gì (không có IME); hợp lệ để gọi.
    pub fn set_ime_allowed(&mut self, allowed: bool) {
        self.commands.ime_allowed = Some(allowed);
    }

    /// Ghi `text` vào clipboard của hệ thống sau khi `App::event` trả về (lệnh hoãn); lần gọi cuối trong
    /// một sự kiện thắng. Chỉ áp khi cửa sổ đang focus (theo `FocusChanged` cuối cùng; chưa nhận
    /// `FocusChanged` nào thì coi là có focus); không focus thì lệnh bị bỏ. Lỗi ghi của hệ điều hành
    /// không được báo.
    ///
    /// Lỗi `ClipboardError::TooLarge` ngay (đồng bộ) nếu `text` dài hơn
    /// [`MAX_CLIPBOARD_TEXT_BYTES`](crate::clipboard::MAX_CLIPBOARD_TEXT_BYTES) byte; khi đó lệnh ghi hợp lệ
    /// đặt trước đó trong cùng sự kiện giữ nguyên. Ghi rồi xin đọc trong cùng sự kiện thì đọc thấy văn bản
    /// vừa ghi CHỈ KHI hệ điều hành ghi thành công. Nếu hệ điều hành từ chối ghi (lỗi không được báo) mà yêu
    /// cầu đọc đủ điều kiện (cử chỉ `Key`/`PointerButton` và cửa sổ có focus), đọc trả nội dung clipboard lúc
    /// đó, có thể là nội dung cũ. Lệnh ghi bị bỏ vì không focus thì yêu cầu đọc cùng sự kiện cũng không đủ
    /// điều kiện (cùng cổng focus): kết quả là `Err(NotAllowed)`, không thấy nội dung cũ.
    /// Engine không log nội dung clipboard.
    ///
    /// Headless: ghi vào clipboard trong bộ nhớ của lần chạy (luôn coi là có focus), không chạm clipboard
    /// của hệ thống.
    pub fn set_clipboard_text(&mut self, text: impl Into<String>) -> Result<(), ClipboardError> {
        let text = text.into();
        check_text_len(text.len())?;
        self.commands.clipboard_write = Some(PendingWrite(text));
        Ok(())
    }

    /// Xin đọc văn bản trong clipboard. Kết quả đến bằng `PlatformEvent::ClipboardText` ngay sau khi sự
    /// kiện hiện tại trả về và lệnh được áp, trước mọi sự kiện input hay hẹn giờ kế tiếp, và (khi sự kiện
    /// hiện tại là `RedrawRequested` có `Frame`) TRƯỚC `Frame` của chính khung đó. Gọi nhiều lần trong một
    /// sự kiện vẫn chỉ có một kết quả.
    ///
    /// Thứ tự: phản hồi luôn đến theo đúng thứ tự yêu cầu. Phản hồi không mang mã yêu cầu, nên app chỉ dựa
    /// vào thứ tự này: nếu cả callback `RedrawRequested` và callback `Frame` cùng xin đọc thì nhận lần lượt
    /// `ClipboardText` (của `RedrawRequested`), `Frame`, `ClipboardText` (của `Frame`). App gọi `exit` thì
    /// không nhận thêm sự kiện nào, kể cả phản hồi đang chờ.
    ///
    /// Cổng quyền riêng tư: chỉ đọc khi yêu cầu được gửi trong lúc xử lý `PlatformEvent::Key` hoặc
    /// `PlatformEvent::PointerButton` (nhấn hoặc nhả) VÀ cửa sổ đang focus; ngược lại kết quả là
    /// `Err(ClipboardError::NotAllowed)` và clipboard không được đọc. Vd. dán bằng phím tắt hay chuột giữa
    /// được phép; đọc từ hẹn giờ, `TextInput` hay một yêu cầu không có cử chỉ (OSC 52) bị từ chối.
    /// Gọi trong lúc xử lý chính `ClipboardText` thì bị bỏ qua, không có kết quả (tránh vòng lặp vô hạn;
    /// đó không phải cử chỉ nên kết quả vốn luôn là `NotAllowed`).
    ///
    /// Kết quả: `Ok(text)` (không rỗng, tối đa `MAX_CLIPBOARD_TEXT_BYTES` byte, đúng từng byte như clipboard
    /// trả); `Err(NotText)` nếu clipboard không có văn bản hoặc văn bản rỗng; `Err(TooLarge { len })` nếu dài
    /// quá giới hạn (nội dung bị bỏ); `Err(Unavailable)`/`Err(Os(..))` khi hệ điều hành lỗi. Việc đọc hiện
    /// chạy đồng bộ trên luồng vòng lặp: clipboard rất lớn có thể làm chậm một khung.
    ///
    /// Phạm vi của giới hạn: [`MAX_CLIPBOARD_TEXT_BYTES`](crate::clipboard::MAX_CLIPBOARD_TEXT_BYTES) chỉ
    /// giới hạn dữ liệu TRẢ CHO ỨNG DỤNG. Nó không giới hạn lượng backend hệ điều hành đọc hay cấp phát: engine
    /// nhận trọn chuỗi từ backend rồi mới so độ dài và bỏ nếu quá. Chi phí đọc và cấp phát của backend (trên
    /// Windows qua `arboard`) với clipboard lớn hơn giới hạn chưa đo.
    ///
    /// Headless: đọc clipboard trong bộ nhớ của lần chạy (bắt đầu rỗng: `Err(NotText)`), cùng cổng cử chỉ
    /// (sự kiện từ `InputScript`), luôn coi là có focus.
    ///
    /// ```no_run
    /// use macon_engine::input::{ButtonState, Key};
    /// use macon_engine::platform::{App, Context, PlatformEvent};
    ///
    /// struct Terminal;
    ///
    /// impl App for Terminal {
    ///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
    ///         match event {
    ///             PlatformEvent::Key { key: Key::Character(c), state: ButtonState::Pressed, modifiers, .. }
    ///                 if modifiers.ctrl && modifiers.shift =>
    ///             {
    ///                 match c.as_str() {
    ///                     "C" | "c" => {
    ///                         if let Err(error) = ctx.set_clipboard_text("vùng chọn") {
    ///                             eprintln!("không chép được: {error}");
    ///                         }
    ///                     }
    ///                     "V" | "v" => ctx.request_clipboard_text(),
    ///                     _ => {}
    ///                 }
    ///             }
    ///             PlatformEvent::ClipboardText(Ok(text)) => println!("dán {} byte", text.len()),
    ///             PlatformEvent::ClipboardText(Err(error)) => eprintln!("không dán được: {error}"),
    ///             _ => {}
    ///         }
    ///     }
    /// }
    /// ```
    pub fn request_clipboard_text(&mut self) {
        self.commands.clipboard_read = true;
    }

    /// **Experimental.** Asks for the files copied in a file manager. The answer is
    /// [`PlatformEvent::ClipboardFiles`](crate::platform::PlatformEvent::ClipboardFiles), right after the current event.
    ///
    /// The rules are those of [`request_clipboard_text`](Self::request_clipboard_text): the clipboard is only read while
    /// handling a `Key` or `PointerButton` event of a focused window, otherwise the answer is `Err(NotAllowed)`. A request made
    /// while handling `ClipboardText` or `ClipboardFiles` is ignored, so to accept both kinds, ask for both in the same event:
    /// the text answer comes first.
    ///
    /// `Ok` is never empty; no files gives `Err(NoFiles)`. The clipboard does not tell a copy from a cut, so never delete the
    /// originals. The length of the list is not limited. Works on Windows, macOS and X11; a Wayland window reads through
    /// XWayland. The web, Android and iOS give `Err(Unavailable)`, headless `Err(NoFiles)`. Not yet checked with a real file
    /// manager. Images on the clipboard are not supported.
    ///
    /// The read blocks the event loop. On X11 (and XWayland) it waits up to about 4 seconds when the application that owns the
    /// clipboard does not answer. Asking for the text in the same event adds the wait for the text, which can be longer because
    /// several text formats are tried in turn.
    ///
    /// On Linux some files can be missing from the list without an error: those whose name is not valid UTF-8, and those given
    /// with a host name (`file://host/...`). If no file is left, the answer is `Err(NoFiles)`.
    ///
    /// ```
    /// use macon_engine::input::{ButtonState, Key};
    /// use macon_engine::platform::{App, Context, PlatformEvent};
    ///
    /// struct Viewer;
    /// impl App for Viewer {
    ///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
    ///         match event {
    ///             PlatformEvent::Key { key: Key::Character(c), state: ButtonState::Pressed, modifiers, .. }
    ///                 if modifiers.ctrl && c.eq_ignore_ascii_case("v") =>
    ///             {
    ///                 ctx.request_clipboard_files();
    ///             }
    ///             PlatformEvent::ClipboardFiles(Ok(paths)) => println!("{} files", paths.len()),
    ///             PlatformEvent::ClipboardFiles(Err(error)) => eprintln!("cannot paste: {error}"),
    ///             _ => {}
    ///         }
    ///     }
    /// }
    /// ```
    pub fn request_clipboard_files(&mut self) {
        self.commands.clipboard_files = true;
    }

    /// Kích thước (dp) của `text` khi dàn theo `style`.
    pub fn measure_text(&mut self, text: &str, style: &TextStyle) -> Size {
        self.text.measure(text, style)
    }

    /// Nạp một font từ bộ nhớ (TTF/OTF/TTC) vào chính hệ thống chữ của vòng lặp: `FontId` trả về
    /// dùng được trong mọi `TextStyle`/`DisplayList` của cùng lần chạy. Có hiệu lực ngay, như
    /// [`Context::cancel_timer`]. Nên gọi ở sự kiện đầu: mỗi lần nạp xoá bộ nhớ đệm bố cục nên các
    /// chuỗi phải dàn lại ở khung kế tiếp.
    ///
    /// Font nạp KHÔNG tự thành họ generic nào ở đường cửa sổ/headless (hệ thống có font hệ thống):
    /// gọi [`Context::set_generic`] nếu muốn. Font không có API gỡ; sống tới hết lần chạy. Byte font
    /// tính vào ngân sách font riêng (xem `TextSystem::set_font_byte_budget`), không vào
    /// `ResourceBudget`. Lỗi `Error::Font` nếu dữ liệu không chứa face dùng được, `Error::Budget`
    /// nếu vượt ngân sách hoặc số font tối đa.
    pub fn load_font(&mut self, font_data: Vec<u8>) -> Result<FontId, Error> {
        self.text.load_font(font_data)
    }

    /// `FontId` của font đã nạp (hoặc đã xin bằng [`Context::system_font`]) có tên họ `name`, so khớp
    /// chính xác. Không tìm trong font hệ thống chưa xin id. Trùng tên giữa font app nạp và font hệ
    /// thống thì font app thắng (xem `TextSystem::font_by_name`).
    pub fn font_by_name(&self, name: &str) -> Option<FontId> {
        self.text.font_by_name(name)
    }

    /// Tìm font của hệ điều hành theo tên họ (vd. `"Cascadia Mono"`, `"Consolas"`) và cấp `FontId`.
    /// Không tốn ngân sách byte font; gọi lại cùng tên trả cùng id; không đổi họ generic. `None`
    /// nếu máy không có font đó, hoặc đã đủ `MAX_FONTS` mà face chưa có id. Khi đã đủ `MAX_FONTS`,
    /// vẫn tra lại được face đã có id, kể cả qua một tên họ khác của face đó. Chi tiết:
    /// `TextSystem::system_font`.
    ///
    /// Headless dùng `TextSystem::new()` (font của máy) nên cũng tìm được font hệ thống, nhưng kết
    /// quả phụ thuộc máy.
    ///
    /// `App::event` trả `()` nên không dùng được `?` trực tiếp: đặt phần có thể lỗi vào hàm trợ giúp
    /// trả `Result` rồi xử lý lỗi ở callback.
    ///
    /// ```no_run
    /// use macon_engine::platform::{Context, PlatformEvent};
    /// use macon_engine::text::FontFamily;
    ///
    /// // Chọn font đơn cách có thật trên máy làm `Monospace`.
    /// fn pick_monospace(ctx: &mut Context) -> Result<(), macon_engine::Error> {
    ///     if let Some(id) = ctx.system_font("Cascadia Mono").or_else(|| ctx.system_font("Consolas")) {
    ///         ctx.set_generic(FontFamily::Monospace, id)?;
    ///     }
    ///     Ok(())
    /// }
    ///
    /// // Gọi ở sự kiện đầu của `App::event` (trả `()`): lỗi được xử lý tại đây.
    /// fn on_first_event(_event: PlatformEvent, ctx: &mut Context) {
    ///     if let Err(error) = pick_monospace(ctx) {
    ///         eprintln!("không đặt được font đơn cách: {error}");
    ///     }
    /// }
    /// ```
    pub fn system_font(&mut self, family_name: &str) -> Option<FontId> {
        self.text.system_font(family_name)
    }

    /// `Some(true)` nếu font `id` tự khai báo là đơn cách; `None` nếu `id` lạ. Chi tiết:
    /// `TextSystem::is_monospace`.
    pub fn is_monospace(&self, id: FontId) -> Option<bool> {
        self.text.is_monospace(id)
    }

    /// Gán họ generic (`SansSerif`, `Serif`, `Monospace`) cho một font đã có `FontId`. Có hiệu lực
    /// ngay và xoá bộ nhớ đệm bố cục. Lỗi nếu `family` không phải generic hoặc `font` lạ.
    pub fn set_generic(&mut self, family: FontFamily, font: FontId) -> Result<(), Error> {
        self.text.set_generic(family, font)
    }

    /// Đặt cấu hình font (danh sách dự phòng + chế độ). Lỗi nếu có `FontId` lạ (cấu hình cũ giữ
    /// nguyên). Có hiệu lực ngay.
    pub fn set_font_config(&mut self, config: FontConfig) -> Result<(), Error> {
        self.text.set_font_config(config)
    }

    /// Thế hệ chữ: giá trị KHÔNG TRONG SUỐT chỉ để so bằng/khác, không bao giờ giảm. Đọc O(1), không
    /// cấp phát, rẻ để đọc mỗi khung. Chỉ có nghĩa khi so với giá trị đã đọc trước đó từ CÙNG một hệ
    /// thống chữ (cùng một lần chạy). KHÔNG hứa giá trị đầu tiên bằng 0 hay bằng bất kỳ mốc nào: việc
    /// dựng hệ thống chữ có thể đã tăng nó (vd. trên Windows `TextSystem::new` gán họ generic mặc định
    /// theo font hệ thống; `with_font_data` gán generic cho font đầu tiên), nên giá trị đầu app thấy
    /// có thể khác nhau giữa nền tảng. Đừng lưu xuống đĩa, đừng so giữa hai lần chạy hay hai hệ thống.
    ///
    /// UI dùng nó làm một thành phần của khoá cache bố cục/vẽ chữ (ADR 0017 QĐ-3.4, K6): nếu giá trị
    /// khác lần đã ghi thì kết quả đo, dàn hay vẽ chữ có thể đã đổi và cache phải bỏ. CHỈ so bằng/khác,
    /// không suy ra "đổi bao nhiêu" từ hiệu hai giá trị, không suy ra "đổi mấy lần".
    ///
    /// Tăng khi: [`Context::load_font`] thành công, [`Context::set_generic`] thành công,
    /// [`Context::set_font_config`] thành công (kể cả khi cấu hình mới bằng cấu hình cũ: tăng thừa là
    /// an toàn, bỏ sót thì không). Lời gọi lỗi không đổi trạng thái nên không tăng. KHÔNG tăng khi:
    /// đo hay vẽ chữ, đổi `scale_factor` (đã có khoá riêng trong `Resized`), [`Context::system_font`]
    /// hay [`Context::font_by_name`] (không đổi kết quả dàn chữ), và khi cache bố cục bị đuổi theo
    /// ngân sách bộ nhớ (dàn lại ra cùng kết quả). Giá trị có thể tăng dù kết quả chữ thực tế không
    /// đổi; không bao giờ ngược lại.
    ///
    /// Ngoại lệ duy nhất: bộ đếm `u64` bão hoà ở `u64::MAX` (dùng `saturating_add`, không quay vòng) nên
    /// ở đó một lần đổi không còn làm giá trị khác đi. Cần 2^64 lần đổi font nên không đạt được trong
    /// thực tế; chọn bão hoà thay vì quay vòng để giá trị cũ không bao giờ xuất hiện lại.
    ///
    /// Headless: cùng ngữ nghĩa như cửa sổ, app đọc ở bất kỳ sự kiện nào (kể cả sự kiện từ `InputScript`)
    /// và ghi vào log của mình; không cần GPU.
    pub fn text_generation(&self) -> u64 {
        self.text.generation()
    }

    // --- Sổ cái bộ nhớ (ADR 0017 QĐ-12). Có hiệu lực NGAY, trừ `set_memory_profile` (lệnh hoãn). ---

    /// Đăng ký một cache của app vào sổ cái của vòng lặp (xem [`MemoryLedger::register_cache`]).
    /// Trùng `(name, instance)` với cache đang sống thì `Err(CacheError::DuplicateName)`. Tên bắt đầu
    /// bằng `"macon."` dành cho cache của engine (`"macon.text_layout"`, `"macon.viewport_pool"`, kể
    /// cả khi bộ vẽ chưa tạo) nên luôn `Err(CacheError::ReservedName)`. Thêm cache chia lại hạn mức
    /// của loại: cache của engine cùng loại cắt về hạn mức mới ngay sau khi `App::event` trả về.
    ///
    /// Hạn mức của cache app ([`Context::cache_quota`]) có thể giảm mà KHÔNG có
    /// `PlatformEvent::MemoryPressure`: cache khác cùng loại đăng ký, đổi trọng số, đổi hồ sơ
    /// ([`Context::set_memory_profile`] áp sau khi `App::event` trả về). Vì vậy cắt theo hạn mức hiện
    /// hành ở ĐẦU mỗi sự kiện (một phép so `u64` khi không vượt), không chỉ khi nhận `MemoryPressure`:
    /// thay đổi trong một lần xử lý được cắt chậm nhất ở đầu sự kiện kế tiếp.
    ///
    /// Số byte đặt trước phải là bộ nhớ app THỰC SỰ giữ, không phải độ dài nội dung: `Vec<u8>` có thể
    /// có `capacity()` lớn hơn `len()` (`Vec::with_capacity(4096)` rỗng đặt trước 0 byte vẫn giữ 4096
    /// byte), và `Vec` chứa các hàng cũng tăng dung lượng ngầm. Ví dụ dưới đây giữ mỗi hàng dưới dạng
    /// `Box<[u8]>` (`into_boxed_slice` bỏ phần dư nên `len() == capacity()`) trong một `LinkedList` (mỗi
    /// nút đúng một lần cấp phát, không có dung lượng dư), và tính chi phí = độ dài hàng + kích thước
    /// nút. Đó là số byte app đo được; phần làm tròn của bộ cấp phát thì không đo được.
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// use macon_engine::memory::{CacheDesc, CacheHandle, CacheKind, MemoryProfile, Reservation};
    /// use macon_engine::platform::{App, Context, PlatformEvent};
    ///
    /// /// Byte THỰC một hàng giữ: vùng nội dung (`Box<[u8]>` nên `len == capacity`) cộng nút danh sách
    /// /// (hộp con trỏ + hai liên kết). Không dùng `Vec::len` của hàng chưa thu nhỏ.
    /// fn cost(row: &[u8]) -> u64 {
    ///     (row.len() + size_of::<Box<[u8]>>() + 2 * size_of::<usize>()) as u64
    /// }
    ///
    /// /// Cache dòng đã dựng của app: đặt trước, tự đuổi LRU, rơi về đường không cache.
    /// struct Rows {
    ///     cache: Option<CacheHandle>,
    ///     rows: LinkedList<Box<[u8]>>, // mục cũ nhất ở đầu
    ///     held: u64,                   // tổng `cost` đang giữ (đã đặt trước)
    /// }
    ///
    /// impl Rows {
    ///     /// Đuổi mục cũ nhất cho tới khi bộ nhớ giữ không vượt hạn mức hiện hành.
    ///     fn trim(&mut self, ctx: &mut Context) {
    ///         let Some(cache) = &self.cache else { return };
    ///         let quota = ctx.cache_quota(cache);
    ///         while self.held > quota {
    ///             let Some(row) = self.rows.pop_front() else { break };
    ///             let freed = cost(&row);
    ///             ctx.release(cache, freed);
    ///             self.held -= freed;
    ///         }
    ///     }
    ///
    ///     fn store(&mut self, ctx: &mut Context, row: Vec<u8>) {
    ///         let Some(cache) = &self.cache else { return };
    ///         let row = row.into_boxed_slice(); // bỏ phần dư của Vec trước khi tính
    ///         let bytes = cost(&row);
    ///         if let Reservation::Denied { shortfall } = ctx.try_reserve(cache, bytes) {
    ///             let mut freed = 0;
    ///             while freed < shortfall {
    ///                 let Some(old) = self.rows.pop_front() else { break };
    ///                 freed += cost(&old);
    ///             }
    ///             ctx.release(cache, freed);
    ///             self.held -= freed;
    ///             if !ctx.try_reserve(cache, bytes).is_granted() {
    ///                 return; // không lưu: lần sau tính lại
    ///             }
    ///         }
    ///         self.held += bytes;
    ///         self.rows.push_back(row);
    ///     }
    /// }
    ///
    /// impl App for Rows {
    ///     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
    ///         if self.cache.is_none() {
    ///             self.cache = ctx
    ///                 .register_cache(CacheDesc::new("app.rows", CacheKind::DisplayList))
    ///                 .ok();
    ///         }
    ///         // Mọi sự kiện, kể cả `MemoryPressure`: cắt về hạn mức HIỆN HÀNH (có thể đã giảm
    ///         // vì đăng ký cache cùng loại, đổi trọng số hay hồ sơ mà không có sự kiện nào báo).
    ///         self.trim(ctx);
    ///         match event {
    ///             PlatformEvent::RedrawRequested => self.store(ctx, vec![0; 256]),
    ///             // App tự đổi hồ sơ: hạn mức mới áp sau khi `event` trả về, cắt ở sự kiện kế tiếp.
    ///             PlatformEvent::FocusChanged(false) => {
    ///                 ctx.set_memory_profile(MemoryProfile::LowMemory);
    ///             }
    ///             _ => {}
    ///         }
    ///     }
    /// }
    /// ```
    pub fn register_cache(&mut self, desc: CacheDesc) -> Result<CacheHandle, CacheError> {
        self.memory.register_cache(desc)
    }

    /// Hủy cache (tiêu thụ handle); byte của nó trả về loại ngay. Handle không thuộc sổ này thì
    /// không đổi gì và được trả lại trong `Err`. Xem [`MemoryLedger::unregister_cache`].
    pub fn unregister_cache(&mut self, cache: CacheHandle) -> Result<(), CacheHandle> {
        self.memory.unregister_cache(cache)
    }

    /// Đổi trọng số của cache khi chia hạn mức trong loại; cache của engine cùng loại cắt về hạn
    /// mức mới ngay sau khi `App::event` trả về. Xem [`MemoryLedger::set_cache_weight`].
    pub fn set_cache_weight(&mut self, cache: &CacheHandle, weight: u32) {
        self.memory.set_cache_weight(cache, weight);
    }

    /// Đặt trước `bytes` byte TRƯỚC khi cache tăng bộ nhớ giữ lại. Xem [`MemoryLedger::try_reserve`].
    pub fn try_reserve(&mut self, cache: &CacheHandle, bytes: u64) -> Reservation {
        self.memory.try_reserve(cache, bytes)
    }

    /// Trả byte khi đuổi hoặc thu nhỏ. Xem [`MemoryLedger::release`].
    pub fn release(&mut self, cache: &CacheHandle, bytes: u64) {
        self.memory.release(cache, bytes);
    }

    /// Đối chiếu số thật của cache (mỗi khung). Xem [`MemoryLedger::report_cache`].
    pub fn report_cache(&mut self, cache: &CacheHandle, bytes: u64, entries: u64) {
        self.memory.report_cache(cache, bytes, entries);
    }

    /// Hạn mức hiện tại của cache. Xem [`MemoryLedger::cache_quota`].
    pub fn cache_quota(&self, cache: &CacheHandle) -> u64 {
        self.memory.cache_quota(cache)
    }

    /// Hồ sơ bộ nhớ đang áp (mặc định [`MemoryProfile::Balanced`]).
    pub fn memory_profile(&self) -> MemoryProfile {
        self.memory.memory_profile()
    }

    /// Đổi hồ sơ bộ nhớ. Lệnh hoãn: áp sau khi `App::event` trả về (lần gọi cuối thắng), rồi cache
    /// của engine đuổi về dưới hạn mức mới ngay. Không phát `PlatformEvent::MemoryPressure` (app tự
    /// đổi thì app đã biết): cache của app cắt theo [`Context::cache_quota`] ở đầu sự kiện kế tiếp,
    /// như mọi lần hạn mức đổi (ví dụ ở [`Context::register_cache`]).
    pub fn set_memory_profile(&mut self, profile: MemoryProfile) {
        self.commands.memory_profile = Some(profile);
    }

    /// Mức áp lực bộ nhớ hiện tại (xem `PlatformEvent::MemoryPressure`).
    pub fn memory_pressure(&self) -> MemoryPressure {
        self.memory.memory_pressure()
    }

    /// Ảnh chụp sổ cái: hồ sơ, áp lực, từng cache (kể cả cache của engine) và từng loại.
    pub fn memory_stats(&self) -> MemoryStats {
        self.memory.memory_stats()
    }
}
