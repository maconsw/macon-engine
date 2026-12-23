//! T28, T29 của `changes/WP-T3.md`: `Context` không có bộ vẽ, và các tính chất kiểu của `Context`. `with_context` dùng
//! chung với test của hai cài đặt.

use super::ResourceService;
use crate::error::Error;
use crate::graphics::image::DecodedImage;
use crate::graphics::texture::{TextureHandle, Textures};
use crate::memory::MemoryLedger;
use crate::resource::ResourceBudget;
use crate::resource::ledger::{NoPins, ResourceLedger};
use crate::resource::table::next_renderer_id;
use crate::runtime::context::Context;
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
fn context_without_renderer_refuses_every_texture_call() {
    let (img, texture) = (pixel(), foreign_handle());
    with_context(None, |ctx| {
        let results = [
            ctx.service().and_then(|s| s.create_texture(&img)).map(drop),
            ctx.service()
                .and_then(|s| s.create_texture_blocking(&img))
                .map(drop),
            ctx.service()
                .and_then(|s| s.update_texture(texture, (0, 0), &img)),
            ctx.service()
                .and_then(|s| s.update_texture_blocking(texture, (0, 0), &img)),
            ctx.service().and_then(|s| s.destroy_texture(texture)),
            ctx.service()
                .and_then(|s| s.texture_info(texture))
                .map(drop),
            ctx.service()
                .and_then(|s| s.texture_status(texture))
                .map(drop),
            ctx.service().map(|s| s.max_texture_dimension()).map(drop),
        ];
        for (i, result) in results.into_iter().enumerate() {
            assert!(matches!(result, Err(Error::Device(_))), "{i}: {result:?}");
        }
    });
}

/// T29 (A1): trường `dyn` không làm `Context` mất auto trait hay tính hiệp biến nào nó có trước t3e. Là phép kiểm lúc
/// biên dịch; `Context` chưa bao giờ `UnwindSafe`.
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
