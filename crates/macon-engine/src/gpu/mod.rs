//! Toàn bộ phần GPU của engine (wgpu): ngữ cảnh thiết bị, bề mặt cửa sổ, pipeline, gộp lượt vẽ,
//! phục hồi khi mất khung. Module riêng tư: bên ngoài chỉ dùng các tên `pub(crate)` re-export ở đây.

mod batch;
mod frame;
mod instance;
mod pipeline;
mod recovery;
mod surface;
mod target;
mod text_render;
mod timer;
mod viewport;

pub(crate) use frame::{drawn_outcome, offscreen_result};
// Chỉ test của `platform` dùng hai tên này (logic phục hồi nằm trong `Renderer`).
#[cfg(test)]
pub(crate) use recovery::{MAX_FRAME_RETRIES, recovery_after};
pub(crate) use surface::{Gpu, Renderer};
pub(crate) use target::checked_target_size;
