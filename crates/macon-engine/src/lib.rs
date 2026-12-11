//! Macon Engine: nền tảng runtime và đồ họa dùng chung.
//!
//! Engine không biết gì về widget hay UI; `macon-ui` phụ thuộc vào crate này, không ngược lại.
//! Mọi toạ độ ở đây là đơn vị logic (dp); đổi sang pixel vật lý chỉ ở ranh giới platform/renderer.

pub mod display_list;
pub mod error;
pub mod geometry;
mod gpu;
pub use runtime::frame::{FrameOutcome, RetryReason};
pub mod graphics;
pub mod headless;
pub mod offscreen;
pub mod platform;
mod runtime;
pub use runtime::{input, scheduler, time};

mod resource;
pub use resource::{Diagnostics, ResourceBudget, ResourceStats};
pub mod text;
pub mod text_index;

pub use error::Error;
