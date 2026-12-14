//! Graphics 2D (E5): logic vẽ riêng từng tính năng, tách khỏi `gpu/`.

pub mod gradient;
pub mod image;
pub mod path;

#[cfg(test)]
mod golden_cpu;
#[cfg(test)]
pub(crate) mod shadow_ref;
