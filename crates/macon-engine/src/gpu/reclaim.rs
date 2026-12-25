//! Lấy lại byte chờ GPU giữa các kho tài nguyên của ứng dụng (WP-3D mục 13, ADR 0023 QĐ-5). Byte của tài nguyên đã huỷ chỉ về sổ khi
//! GPU xong; một kho chỉ tự lấy lại byte của chính nó. Ở đây một kho đang thiếu chỗ dùng được cả byte chờ của các kho kia.
//!
//! Thêm một kho: thêm biến thể vào [`Store`] và [`Store::ALL`], rồi một dòng ở mỗi hàm `pending_in`, `poll_stores`, `wait_for_stores`.

use super::admit::Item;
use super::context::{Gpu, image_bytes};
use crate::error::Error;
use crate::graphics::image::DecodedImage;
use crate::resource::Demand;

/// Kho tài nguyên của ứng dụng có byte chờ GPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Store {
    Textures,
    Quads,
    Meshes,
}

impl Store {
    const ALL: [Self; 3] = [Self::Textures, Self::Quads, Self::Meshes];
}

impl Gpu {
    /// Byte của tài nguyên đã huỷ trong `store` mà GPU có thể chưa xong.
    fn pending_in(&self, store: Store) -> u64 {
        match store {
            Store::Textures => self.textures.pending_release(),
            Store::Quads => self.quads.pending_release(),
            Store::Meshes => self.meshes.pending_release(),
        }
    }

    /// Byte của tài nguyên đã huỷ trong mọi kho mà GPU có thể chưa xong.
    pub(super) fn pending_in_stores(&self) -> u64 {
        Store::ALL.map(|store| self.pending_in(store)).iter().sum()
    }

    /// Hỏi tiến độ GPU cho mọi kho, không chờ.
    fn poll_stores(&mut self) {
        let device = &self.core.device;
        self.textures.poll_progress(device);
        self.quads.poll_progress(device);
        self.meshes.poll_progress(device);
    }

    /// Chờ GPU xong mọi việc đã gửi (một lần, có hạn); byte chờ của mọi kho về sổ.
    pub(super) fn wait_for_stores(&mut self) -> Result<(), Error> {
        self.textures
            .wait_gpu(&self.core.device, &self.core.queue)?;
        self.quads.gpu_idle();
        self.meshes.gpu_idle();
        Ok(())
    }

    /// Kho khác `own` có byte chờ GPU không.
    pub(super) fn pending_elsewhere(&self, own: Store) -> bool {
        Store::ALL
            .into_iter()
            .any(|store| store != own && self.pending_in(store) > 0)
    }

    /// Bước trước khi kho `own` nhận `bytes` byte mới, khi thiếu chỗ mà kho **khác** còn byte chờ: hỏi tiến độ GPU không chờ; vẫn
    /// thiếu mà byte chờ của mọi kho bù đủ thì chờ GPU, có hạn. Byte chờ của riêng `own` đủ bù thì để kho đó tự chờ, nên vì ngân
    /// sách mỗi lời gọi chờ nhiều nhất một lần. Không bù đủ thì không chờ, và kho từ chối như thường. Lỗi: hết hạn chờ, hoặc mất
    /// device trong lúc chờ.
    pub(super) fn reclaim_for(&mut self, own: Store, bytes: u64) -> Result<(), Error> {
        let fits = |gpu: &Self, freed: u64| {
            let held = gpu.gpu_bytes_held().saturating_sub(freed);
            held.saturating_add(bytes) <= gpu.acct.budget.max_gpu_bytes
        };
        if !self.pending_elsewhere(own) || fits(self, 0) {
            return Ok(());
        }
        self.poll_stores();
        let total = self.pending_in_stores();
        let mine = self.pending_in(own);
        if mine == total || fits(self, mine) || !fits(self, total) {
            return Ok(());
        }
        self.wait_for_stores()
    }

    /// [`reclaim_for`](Self::reclaim_for) trước khi tạo texture từ `image`; thiếu chỗ thì `R` đi trước. Chỗ GPU không giúp được
    /// ảnh (cỡ sai, thiếu CPU tạm) thì không làm gì.
    pub(super) fn reclaim_for_texture(&mut self, image: &DecodedImage) -> Result<(), Error> {
        let max_cpu = self.acct.budget.max_cpu_bytes;
        if !self.pending_elsewhere(Store::Textures)
            || !self.textures.helped_by_gpu_room(image, max_cpu)
        {
            return Ok(());
        }
        let gpu = image_bytes(image);
        self.admit(Item::AppTexture, 0, Demand { gpu, instance: 0 });
        self.reclaim_for(Store::Textures, gpu)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
