//! Runtime dùng chung cho mọi backend (cửa sổ winit, headless): hẹn giờ, đồng hồ. Không biết `winit`/`wgpu`.

pub mod clipboard;
#[cfg(test)]
pub(crate) mod conformance;
pub mod context;
pub mod event;
pub mod frame;
pub mod input;
pub mod loop_state;
pub mod scheduler;
pub mod time;
pub(crate) mod title;
