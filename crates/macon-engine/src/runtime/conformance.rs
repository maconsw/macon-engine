//! App và chuỗi sự kiện chuẩn dùng chung cho test "đường cửa sổ mô phỏng" và "headless" nhận cùng một chuỗi
//! sự kiện.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::geometry::Size;
use crate::graphics::image::DecodedImage;
use crate::graphics::texture::{TextureHandle, TextureStatus};
use crate::runtime::context::Context;
use crate::runtime::event::{App, PlatformEvent};

pub(crate) const TICKS: u32 = 62;
pub(crate) const PERIOD: Duration = Duration::from_millis(16);

pub(crate) fn size() -> Size {
    Size::new(100.0, 100.0)
}

/// Hẹn lại mỗi 16 ms (một lần mỗi lần, không có hẹn lặp) và xin một khung cho mỗi nhịp.
#[derive(Default)]
pub(crate) struct Ticker {
    pub(crate) log: Arc<Mutex<Vec<String>>>,
    pub(crate) ticks: u32,
}

impl App for Ticker {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        self.log.lock().unwrap().push(format!("{event:?}"));
        match event {
            PlatformEvent::Resized { .. } => {
                ctx.set_timer_after(PERIOD).unwrap();
            }
            PlatformEvent::Timer(_) => {
                self.ticks += 1;
                ctx.request_redraw();
                if self.ticks < TICKS {
                    ctx.set_timer_after(PERIOD).unwrap();
                }
            }
            _ => {}
        }
    }
}

/// Chuỗi sự kiện kỳ vọng: `Resized`, rồi mỗi nhịp một `Timer(id)` theo sau là `RedrawRequested`.
pub(crate) fn expected() -> Vec<String> {
    let resized = PlatformEvent::Resized {
        size: size(),
        scale_factor: 1.0,
    };
    let mut out = vec![format!("{resized:?}")];
    for id in 0..TICKS {
        out.push(format!("Timer(TimerId({id}))"));
        out.push("RedrawRequested".to_string());
    }
    out
}

/// Tạo hai texture (một cái cập nhật ngay, một cái nữa tạo rồi huỷ) lúc mở, cập nhật lại texture đầu ở sự kiện đầu tiên của
/// nó. Không vẽ gì.
#[derive(Default)]
pub(crate) struct TextureApp {
    pub(crate) log: Vec<&'static str>,
    first: Option<TextureHandle>,
    updated: bool,
}

impl App for TextureApp {
    fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
        let pixel = DecodedImage::from_rgba8(1, 1, vec![255; 4]).unwrap();
        match event {
            PlatformEvent::Resized { .. } => {
                self.log.push("Resized");
                let service = ctx.service().unwrap();
                let first = service.create_texture(&pixel).unwrap();
                service.create_texture(&pixel).unwrap();
                let gone = service.create_texture(&pixel).unwrap();
                service.update_texture(first, (0, 0), &pixel).unwrap();
                service.destroy_texture(gone).unwrap();
                self.first = Some(first);
                ctx.set_timer_after(PERIOD).unwrap();
            }
            PlatformEvent::TextureStatus { texture, status } => {
                assert_eq!(status, TextureStatus::Ready);
                let first = Some(texture) == self.first;
                self.log.push(if first { "first" } else { "second" });
                if first && !std::mem::replace(&mut self.updated, true) {
                    let service = ctx.service().unwrap();
                    service.update_texture(texture, (0, 0), &pixel).unwrap();
                }
            }
            PlatformEvent::Timer(_) => self.log.push("Timer"),
            other => panic!("{other:?}"),
        }
    }
}

/// Chuỗi mà [`TextureApp`] phải nhận. Thứ tự hai texture trong một lượt không phải hợp đồng công khai, nhưng hai vòng lặp
/// dùng cùng một hàng báo cáo nên phải giống nhau: "second" phân giải trước vì "first" còn một cập nhật tới sau nó.
pub(crate) fn expected_textures() -> Vec<&'static str> {
    vec!["Resized", "second", "first", "first", "Timer"]
}
