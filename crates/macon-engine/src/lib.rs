//! Macon Engine: nền tảng runtime và đồ họa dùng chung.
//!
//! Engine không biết gì về widget hay UI; `macon-ui` phụ thuộc vào crate này, không ngược lại.
//! Mọi toạ độ ở đây là đơn vị logic (dp); đổi sang pixel vật lý chỉ ở ranh giới platform/renderer.
//!
//! # Trạng thái
//!
//! Đang chuẩn bị Desktop Beta (0.1.0-beta.1): mốc này chưa phát hành và còn điều kiện chưa đạt. API còn đổi, chưa
//! phát hành lên crates.io (`publish = false`).
//!
//! # Bản đồ module
//!
//! - [`platform`]: cửa sổ và vòng lặp sự kiện (`App`, `Context`, `PlatformEvent`, `platform::run`); icon khay ở
//!   `platform::tray` (cờ `tray`).
//! - [`headless`]: chạy cùng một `App` không cửa sổ, có thể bằng thời gian ảo.
//! - [`offscreen`]: vẽ display list ra ảnh RGBA (`OffscreenRenderer`, `Image`).
//! - [`display_list`]: dữ liệu mô tả những gì cần vẽ (rect, chữ, viewport, clip).
//! - [`geometry`]: `Point`, `Size`, `Rect`, `Color` theo dp.
//! - [`text`]: đo và dàn chữ (`TextSystem`, `TextStyle`).
//! - [`text_index`]: đổi chỉ số giữa byte, ký tự, grapheme và UTF-16.
//! - [`memory`]: sổ cái bộ nhớ cache dùng chung (`MemoryLedger`, hồ sơ, áp lực, hạn mức theo loại).
//! - [`profile`]: số đo mỗi lần thử khung (`FrameStats`), mức đo (`ProfileLevel`) và bảng p50/p95/p99
//!   (`FrameReport`).
//! - [`graphics`]: phần CPU của đồ họa 2D (giải mã ảnh, path, gradient). Path vẽ qua display list bằng
//!   `Primitive::Path`, gradient bằng `with_paint` của `RectPrimitive` hay `PathPrimitive`; texture của ứng dụng vẽ
//!   bằng `Primitive::Image`. Lựa chọn khử răng cưa nhiều mẫu của bộ vẽ: [`graphics::msaa::Msaa`].
//! - [`scheduler`]: hẹn giờ và `Proxy` để luồng nền đánh thức vòng lặp.
//! - [`time`]: đồng hồ của vòng lặp và kiểu [`time::Instant`] dùng chung cho mọi host (native là
//!   `std::time::Instant`, wasm32 là `web_time::Instant`; ADR 0018 QĐ-2).
//! - [`input`]: kiểu input thô (phím, chuột, cuộn).
//! - [`clipboard`]: lỗi và giới hạn của clipboard văn bản (`Context::set_clipboard_text`,
//!   `Context::request_clipboard_text`).
//! - [`Error`]: lỗi chung của engine.
//!
//! # Bắt đầu nhanh
//!
//! Ứng dụng cửa sổ: nhận sự kiện trong `App::event`, chỉ vẽ khi có `RedrawRequested`. `PlatformEvent`
//! là `#[non_exhaustive]` nên `match` phải có nhánh `_`.
//!
//! ```no_run
//! use macon_engine::display_list::{DisplayList, RectPrimitive};
//! use macon_engine::geometry::{Color, Point, Rect, Size};
//! use macon_engine::platform::{self, App, Context, PlatformEvent, WindowConfig};
//!
//! struct Hello;
//!
//! impl App for Hello {
//!     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
//!         match event {
//!             PlatformEvent::CloseRequested => ctx.exit(),
//!             PlatformEvent::Resized { .. } => ctx.request_redraw(),
//!             PlatformEvent::RedrawRequested => {
//!                 let mut list = DisplayList::new();
//!                 list.push_rect(
//!                     RectPrimitive::new(
//!                         Rect::new(Point::new(20.0, 20.0), Size::new(200.0, 120.0)),
//!                         Color::rgb(0.2, 0.5, 0.9),
//!                     )
//!                     .rounded(12.0),
//!                 );
//!                 ctx.draw(list);
//!             }
//!             _ => {}
//!         }
//!     }
//! }
//!
//! fn main() -> Result<(), macon_engine::Error> {
//!     platform::run(
//!         WindowConfig::new("Hello", Size::new(640.0, 360.0)),
//!         Hello,
//!     )
//! }
//! ```
//!
//! Không cửa sổ: [`headless::run`] chạy cùng loại `App` bằng thời gian ảo và đưa mỗi khung cho một
//! hàm gọi lại. Cần adapter GPU chỉ khi app có vẽ hoặc tạo texture (renderer tạo lười ở khung đầu có vẽ hoặc lần
//! tạo texture đầu; máy không có adapter thì trả [`Error::NoAdapter`] lúc đó). Font hệ thống thì cần ngay lúc khởi tạo: máy không có
//! font thì trả [`Error::Font`], kể cả app không vẽ.
//!
//! ```no_run
//! use std::time::Duration;
//!
//! use macon_engine::Error;
//! use macon_engine::display_list::{DisplayList, RectPrimitive};
//! use macon_engine::geometry::{Color, Point, Rect, Size};
//! use macon_engine::headless::{self, HeadlessConfig, TimeMode};
//! use macon_engine::platform::{App, Context, PlatformEvent};
//!
//! struct Still;
//!
//! impl App for Still {
//!     fn event(&mut self, event: PlatformEvent, ctx: &mut Context) {
//!         match event {
//!             PlatformEvent::Resized { .. } => ctx.request_redraw(),
//!             PlatformEvent::RedrawRequested => {
//!                 let mut list = DisplayList::new();
//!                 list.push_rect(RectPrimitive::new(
//!                     Rect::new(Point::new(8.0, 8.0), Size::new(40.0, 20.0)),
//!                     Color::rgb(1.0, 0.0, 0.0),
//!                 ));
//!                 ctx.draw(list);
//!             }
//!             _ => {}
//!         }
//!     }
//! }
//!
//! fn main() -> Result<(), Error> {
//!     let config = HeadlessConfig::new(Size::new(96.0, 48.0))
//!         .with_time(TimeMode::Virtual)
//!         .with_duration(Some(Duration::from_millis(100)));
//!     let mut frames = 0;
//!     match headless::run(config, Still, |_image| frames += 1) {
//!         Err(Error::NoAdapter(reason)) => println!("SKIPPED: no GPU adapter ({reason})"),
//!         other => other?,
//!     }
//!     println!("{frames} frames");
//!     Ok(())
//! }
//! ```
//!
//! Dựng display list là dữ liệu thuần, không cần GPU:
//!
//! ```
//! use macon_engine::display_list::{DisplayList, RectPrimitive};
//! use macon_engine::geometry::{Color, Point, Rect, Size};
//!
//! let mut list = DisplayList::new();
//! list.push_rect(
//!     RectPrimitive::new(
//!         Rect::new(Point::new(8.0, 8.0), Size::new(80.0, 32.0)),
//!         Color::rgb(0.2, 0.5, 0.9),
//!     )
//!     .rounded(6.0),
//! );
//! assert_eq!(list.len(), 1);
//! ```
//!
//! # Ví dụ
//!
//! Trong `crates/macon-engine/examples/`:
//!
//! - `runtime_headless.rs`: ô vuông dịch bằng thời gian ảo, ghi PNG, so với ảnh dựng trực tiếp
//!   (`cargo run -p macon-engine --example runtime_headless -- --software --check`).
//! - `runtime_window.rs`: cửa sổ được luồng nền đánh thức và hẹn khung
//!   (`cargo run -p macon-engine --example runtime_window`; cần màn hình).
//! - `runtime_animation.rs`: ô vuông chạy ngang trong 3 giây ở chế độ `OnDemand`, hết thời lượng thì
//!   dừng hẹn khung (`cargo run -p macon-engine --example runtime_animation`; cần màn hình).

mod damage;
pub mod display_list;
pub mod error;
pub mod geometry;
mod gpu;
pub use runtime::frame::{FrameOutcome, RetryReason};
pub mod graphics;
pub mod headless;
pub mod memory;
pub mod offscreen;
pub mod platform;
pub mod profile;
mod runtime;
pub use runtime::{clipboard, input, scheduler};
pub mod time;

mod resource;
pub use resource::{Diagnostics, ResourceBudget, ResourceStats};
pub mod text;
pub mod text_index;

pub use error::Error;
