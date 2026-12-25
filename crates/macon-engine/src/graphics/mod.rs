//! Graphics 2D (E5): logic vẽ riêng từng tính năng, tách khỏi `gpu/`.

pub mod effect;
pub mod gradient;
pub mod image;
pub mod msaa;
pub mod path;
pub mod quads;
// Texture của ứng dụng: kiểu công khai và kho thuần CPU (ADR 0013). Kho thật trong `Gpu` dùng một
// phần các mục `pub(crate)`; phần còn lại có người gọi ở đường cửa sổ (WP-T3) và vẽ ảnh (WP-IMG).
#[cfg_attr(not(test), allow(dead_code))]
pub mod texture;

// Ô 3D (ADR 0020). Module để riêng tư: phần thuần CPU của bộ vẽ cũng nằm trong đó.
pub(crate) mod scene3d;
pub use scene3d::{
    Camera3d, Light3d, MeshData, MeshFailure, MeshHandle, MeshStatus, Object3d, Scene3dPrimitive,
};

#[cfg(test)]
pub(crate) mod backdrop_ref;
#[cfg(test)]
pub(crate) mod blur_ref;
#[cfg(test)]
pub(crate) mod clip_ref;
#[cfg(test)]
pub(crate) mod glass_ref;
#[cfg(test)]
pub(crate) mod golden_cpu;
#[cfg(test)]
pub(crate) mod layer_ref;
#[cfg(test)]
pub(crate) mod path_ref;
#[cfg(test)]
pub(crate) mod scene3d_ref;
#[cfg(test)]
pub(crate) mod shadow_ref;
