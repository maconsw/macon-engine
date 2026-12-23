//! Runtime dùng chung cho mọi backend (cửa sổ winit, headless): hẹn giờ, vòng lặp, input. Không biết
//! `winit`/`wgpu`. Đồng hồ và `Instant` nằm ở module lá `crate::time` (ADR 0018 QĐ-2) để `profile`, mà runtime
//! dùng, cũng lấy được mà không tạo vòng phụ thuộc.

pub mod clipboard;
#[cfg(test)]
pub(crate) mod conformance;
pub mod context;
pub mod event;
pub mod frame;
// Vòng lặp cửa sổ dùng nó từ bước nối kế tiếp.
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) mod gpu_recovery;
pub mod input;
pub mod loop_state;
pub(crate) mod resources;
pub mod scheduler;
pub(crate) mod title;
pub mod window;
