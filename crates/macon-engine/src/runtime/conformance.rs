//! App và chuỗi sự kiện chuẩn dùng chung cho test "đường cửa sổ mô phỏng" và "headless" nhận cùng một chuỗi
//! sự kiện.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::geometry::Size;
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
