//! Graphics 2D (E5): logic vẽ riêng từng tính năng, tách khỏi `gpu/`.

pub mod gradient;
pub mod image;
pub mod path;
// Texture API phần thuần CPU (ADR 0013, WP-T1): mọi mục `pub(crate)`, chưa có người gọi ngoài test
// cho tới kho texture trong `Gpu` (WP-T2) và API công khai (WP-T3).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) mod texture;

#[cfg(test)]
mod golden_cpu;
#[cfg(test)]
pub(crate) mod shadow_ref;
