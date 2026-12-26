//! T28, T29 của `changes/WP-T3.md`: `Context` không có bộ vẽ, và các tính chất kiểu của `Context`; lượt phát texture
//! trên kho không GPU. `with_context` và `CpuTextures` dùng chung với test của hai cài đặt và của vòng lặp cửa sổ.

use super::{LostGpu, ResourceService, TextureTurns, texture_turn};
use crate::error::Error;
use crate::geometry::Color;
use crate::graphics::image::DecodedImage;
use crate::graphics::quads::{Quad, QuadEdges, QuadGroupHandle};
use crate::graphics::scene3d::tests::{cube, handle};
use crate::graphics::scene3d::{MeshData, MeshHandle, MeshStatus};
use crate::graphics::texture::{TextureHandle, TextureInfo, TextureOp, TextureStatus, Textures};
use crate::memory::MemoryLedger;
use crate::resource::ResourceBudget;
use crate::resource::ledger::{NoPins, ResourceLedger};
use crate::resource::table::next_renderer_id;
use crate::runtime::context::Context;
use crate::runtime::event::PlatformEvent;
use crate::runtime::scheduler::{Proxy, Timers, Waker};
use crate::text::TextSystem;
use crate::time::Instant;

struct NoLoop;

impl Waker for NoLoop {
    fn wake(&self) -> bool {
        false
    }
}

/// Chạy `f` với một `Context` như của `App::event`, texture đi qua `resources`.
pub(crate) fn with_context<R>(
    resources: Option<&mut (dyn ResourceService + 'static)>,
    f: impl FnOnce(&mut Context<'_>) -> R,
) -> R {
    let mut text = TextSystem::deterministic();
    let mut memory = MemoryLedger::new();
    let mut timers = Timers::default();
    let proxy = Proxy::new(NoLoop);
    let mut ctx = Context::new(&mut text, &mut memory, &mut timers, &proxy, Instant::now());
    ctx.resources = resources;
    f(&mut ctx)
}

/// Tay cầm hợp lệ của một kho khác (chỉ CPU).
pub(crate) fn foreign_handle() -> TextureHandle {
    let mut ledger = ResourceLedger::new(ResourceBudget::new(1 << 20, 1 << 20));
    let mut textures: Textures<Vec<u8>> = Textures::new(next_renderer_id(), 64, &ledger);
    textures
        .create(&mut ledger, &NoPins, &pixel(), |bytes| Ok(bytes.to_vec()))
        .expect("created")
        .texture()
}

pub(crate) fn pixel() -> DecodedImage {
    DecodedImage::from_rgba8(1, 1, vec![255; 4]).expect("image")
}

/// T28 (V9, hàng N): không có bộ vẽ thì mọi lời gọi trả `Error::Device`, không phải `DeviceLost`.
#[test]
fn context_without_renderer_refuses_every_resource_call() {
    let (img, texture) = (pixel(), foreign_handle());
    let (data, mesh) = (cube(1.0), handle(0));
    with_context(None, |ctx| {
        let results = [
            ctx.create_texture(&img).map(drop),
            #[cfg(not(target_arch = "wasm32"))]
            ctx.create_texture_blocking(&img).map(drop),
            ctx.update_texture(texture, (0, 0), &img),
            #[cfg(not(target_arch = "wasm32"))]
            ctx.update_texture_blocking(texture, (0, 0), &img),
            ctx.destroy_texture(texture),
            ctx.texture_info(texture).map(drop),
            ctx.texture_status(texture).map(drop),
            ctx.create_mesh(&data).map(drop),
            ctx.destroy_mesh(mesh),
            ctx.mesh_status(mesh).map(drop),
        ];
        for (i, result) in results.into_iter().enumerate() {
            assert!(matches!(result, Err(Error::Device(_))), "{i}: {result:?}");
        }
        assert_eq!(ctx.max_texture_dimension(), None);
    });
}

/// Issue #329: vòng lặp cần biết app đã huỷ được texture; lời huỷ bị từ chối không tính.
#[test]
fn only_a_destroyed_texture_is_reported_to_the_loop() {
    let mut store = CpuTextures::new();
    let commands = with_context(Some(&mut store), |ctx| {
        assert!(ctx.destroy_texture(foreign_handle()).is_err());
        let after_refusal = ctx.commands.freed;
        let texture = ctx.create_texture(&pixel()).expect("created");
        ctx.destroy_texture(texture).expect("destroyed");
        (after_refusal, ctx.commands.freed)
    });
    assert_eq!(commands, (false, true));
}

/// Như trên, cho lưới 3D: byte của lưới đã huỷ cũng chỉ về sau hai khung nữa.
#[test]
fn only_a_destroyed_mesh_is_reported_to_the_loop() {
    let mut store = CpuTextures::new();
    let freed = with_context(Some(&mut store), |ctx| {
        assert!(ctx.destroy_mesh(handle(7)).is_err());
        let after_refusal = ctx.commands.freed;
        let mesh = ctx.create_mesh(&cube(1.0)).expect("created");
        assert_eq!(ctx.mesh_status(mesh), Ok(MeshStatus::Ready));
        ctx.destroy_mesh(mesh).expect("destroyed");
        (after_refusal, ctx.commands.freed)
    });
    assert_eq!(freed, (false, true));
}

/// T29 (A1): trường `dyn` không làm `Context` mất auto trait hay tính hiệp biến nào nó có trước t3e. Là phép kiểm lúc
/// biên dịch; `Context` chưa bao giờ `UnwindSafe`. Trên `wasm32` dịch vụ texture không `Send`, vì kiểu của wgpu không `Send`.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn context_keeps_its_auto_traits() {
    fn auto_traits<T: Send + Sync + Unpin>() {}
    fn covariant<'short, 'long: 'short>(ctx: Context<'long>) -> Context<'short> {
        ctx
    }
    auto_traits::<Context<'static>>();
    let _ = covariant;
    // Dạng mà ứng dụng viết được khi chỉ có `&mut Context`: một tham số thời gian sống cho cả hai.
    struct Borrowed<'a>(&'a Context<'a>);
    with_context(None, |ctx| {
        let held = Borrowed(ctx);
        assert!(held.0.resources.is_none());
    });
}

/// GPU của cửa sổ đang mất: mọi lời gọi là `DeviceLost` kèm lý do, trừ huỷ; như bộ vẽ đã mất device.
#[test]
fn a_lost_gpu_answers_like_a_lost_device() {
    let (img, texture) = (pixel(), foreign_handle());
    let (data, mesh) = (cube(1.0), handle(0));
    let mut lost = LostGpu {
        reason: "gone".into(),
    };
    with_context(Some(&mut lost), |ctx| {
        let results = [
            ctx.create_texture(&img).map(drop),
            #[cfg(not(target_arch = "wasm32"))]
            ctx.create_texture_blocking(&img).map(drop),
            ctx.update_texture(texture, (0, 0), &img),
            #[cfg(not(target_arch = "wasm32"))]
            ctx.update_texture_blocking(texture, (0, 0), &img),
            ctx.texture_info(texture).map(drop),
            ctx.texture_status(texture).map(drop),
            ctx.create_mesh(&data).map(drop),
            ctx.mesh_status(mesh).map(drop),
        ];
        for (i, result) in results.into_iter().enumerate() {
            assert_eq!(result, Err(Error::DeviceLost("gone".into())), "{i}");
        }
        assert_eq!(ctx.destroy_texture(texture), Ok(()));
        assert_eq!(ctx.destroy_mesh(mesh), Ok(()));
        assert_eq!(ctx.max_texture_dimension(), None);
    });
}

/// Kho texture không GPU: mọi thao tác có kết quả tốt ngay, chờ lượt phát phân giải. Bản blocking không dùng. Giữ nhiều nhất một
/// lưới 3D, chỉ là tay cầm.
pub(crate) struct CpuTextures {
    ledger: ResourceLedger,
    textures: Textures<Vec<u8>>,
    waiting: Vec<TextureOp>,
    mesh: Option<MeshHandle>,
}

impl CpuTextures {
    pub(crate) fn new() -> Self {
        let ledger = ResourceLedger::new(ResourceBudget::new(1 << 20, 1 << 20));
        Self {
            textures: Textures::new(next_renderer_id(), 64, &ledger),
            ledger,
            waiting: Vec::new(),
            mesh: None,
        }
    }
}

impl ResourceService for CpuTextures {
    fn create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error> {
        let make = |bytes: &[u8]| Ok(bytes.to_vec());
        let op = self
            .textures
            .create(&mut self.ledger, &NoPins, image, make)?;
        self.waiting.push(op);
        Ok(op.texture())
    }

    fn update_texture(
        &mut self,
        texture: TextureHandle,
        origin: (u32, u32),
        image: &DecodedImage,
    ) -> Result<(), Error> {
        let op = self.textures.update(
            &mut self.ledger,
            &NoPins,
            texture,
            origin,
            image,
            |_, _| Ok(()),
            |_, _, _, ()| {},
        )?;
        self.waiting.push(op);
        Ok(())
    }

    fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), Error> {
        let destroyed = self.textures.destroy(&mut self.ledger, texture, 0)?;
        assert!(destroyed.release(&mut self.ledger).is_ok());
        self.waiting.retain(|op| op.texture() != texture);
        Ok(())
    }

    fn texture_info(&self, texture: TextureHandle) -> Result<TextureInfo, Error> {
        self.textures.info(texture)
    }

    fn texture_status(&self, texture: TextureHandle) -> Result<TextureStatus, Error> {
        self.textures.status(texture)
    }

    fn max_texture_dimension(&self) -> Option<u32> {
        Some(self.textures.max_dimension())
    }

    fn create_quads(&mut self, _: &[Quad]) -> Result<QuadGroupHandle, Error> {
        unimplemented!()
    }

    fn update_quads(&mut self, _: QuadGroupHandle, _: usize, _: &[Quad]) -> Result<(), Error> {
        unimplemented!()
    }

    fn set_quad_colors(&mut self, _: QuadGroupHandle, _: usize, _: &[Color]) -> Result<(), Error> {
        unimplemented!()
    }

    fn set_quad_edges(
        &mut self,
        _: QuadGroupHandle,
        _: usize,
        _: &[QuadEdges],
    ) -> Result<(), Error> {
        unimplemented!()
    }

    fn destroy_quads(&mut self, _: QuadGroupHandle) -> Result<(), Error> {
        unimplemented!()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn create_texture_blocking(&mut self, _: &DecodedImage) -> Result<TextureHandle, Error> {
        unimplemented!()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn update_texture_blocking(
        &mut self,
        _: TextureHandle,
        _: (u32, u32),
        _: &DecodedImage,
    ) -> Result<(), Error> {
        unimplemented!()
    }

    fn create_mesh(&mut self, _: &MeshData) -> Result<MeshHandle, Error> {
        Ok(*self.mesh.insert(handle(0)))
    }

    fn destroy_mesh(&mut self, mesh: MeshHandle) -> Result<(), Error> {
        self.mesh_status(mesh)?;
        self.mesh = None;
        Ok(())
    }

    fn mesh_status(&self, mesh: MeshHandle) -> Result<MeshStatus, Error> {
        if self.mesh == Some(mesh) {
            Ok(MeshStatus::Ready)
        } else {
            Err(Error::InvalidHandle("no such mesh".into()))
        }
    }
}

impl TextureTurns for CpuTextures {
    fn open_turn(&mut self) -> u64 {
        for op in std::mem::take(&mut self.waiting) {
            self.textures.resolve(op, Ok(()));
        }
        self.textures.report_mark()
    }

    fn next_event(&mut self, until: u64) -> Option<PlatformEvent> {
        let change = self.textures.next_report(until)?;
        Some(PlatformEvent::TextureStatus {
            texture: change.texture,
            status: change.status,
        })
    }

    fn has_work(&self, after: u64) -> bool {
        !self.waiting.is_empty() || self.textures.has_report_after(after)
    }
}

/// E4, G-5: ứng dụng cập nhật texture ở mỗi sự kiện: mỗi lượt đúng một sự kiện rồi trả quyền cho vòng lặp, không đệ quy.
/// Hết việc thì không đòi lượt nữa.
#[test]
fn turn_leaves_new_reports_for_the_next_one() {
    let mut store = CpuTextures::new();
    let texture = store.create_texture(&pixel()).expect("created");
    for round in 0..4 {
        let mut sent = 0;
        let again = texture_turn(
            &mut store,
            |s| Some(s),
            |s, event| {
                let status = TextureStatus::Ready;
                assert_eq!(event, PlatformEvent::TextureStatus { texture, status });
                sent += 1;
                if round < 3 {
                    s.update_texture(texture, (0, 0), &pixel())
                        .expect("accepted");
                }
                false
            },
        );
        assert_eq!((sent, again), (1, round < 3), "round {round}");
    }
    let idle = texture_turn(&mut store, |s| Some(s), |_, event| panic!("{event:?}"));
    assert!(!idle);
}

/// Mục 4.2 điểm 5: thoát ở một sự kiện texture thì các báo cáo còn lại không được phát, và không đòi lượt nữa.
#[test]
fn turn_stops_when_the_app_exits() {
    let mut store = CpuTextures::new();
    for _ in 0..3 {
        store.create_texture(&pixel()).expect("created");
    }
    let mut sent = 0;
    let again = texture_turn(
        &mut store,
        |s| Some(s),
        |_, _| {
            sent += 1;
            sent == 2
        },
    );
    assert_eq!((sent, again), (2, false));
}
