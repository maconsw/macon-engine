//! Macon Engine: nền tảng runtime và đồ họa dùng chung.
//!
//! Engine không biết gì về widget hay UI; `macon-ui` phụ thuộc vào crate này, không ngược lại.
//! Mọi toạ độ ở đây là đơn vị logic (dp); đổi sang pixel vật lý chỉ ở ranh giới platform/renderer.

pub mod display_list;
pub mod error;
mod frame;
pub use frame::{FrameOutcome, RetryReason};
pub mod geometry;
mod gpu_timer;
pub mod headless;
pub mod input;
pub mod offscreen;
pub mod platform;
mod render;
pub mod scheduler;
pub mod time;

mod resource;
pub use resource::{Diagnostics, ResourceBudget, ResourceStats};
pub mod text;
pub mod text_index;
mod text_render;
pub mod texture;
mod viewport;

pub use error::Error;
