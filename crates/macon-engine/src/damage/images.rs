//! Bản ghi ảnh của một khung (WP-IMG 4.4, ADR 0015 QĐ-13): mỗi texture đã vẽ và các hộp pixel phụ thuộc nó.
//!
//! Danh sách không đổi mà texture đổi thì phép so theo segment không thấy gì. Bộ vẽ vì vậy ghi mỗi ảnh đã vẽ vào đây, kể
//! cả ảnh trong nhánh dùng lại và trong viewport, và đánh dấu texture đổi ngay khi lấy damage của kho. Dấu nằm trên bản ghi
//! nên sống qua mọi lần thử lỗi trước khi vẽ; số dấu bị chặn bởi số texture của khung đó.

use std::collections::HashMap;

use super::PixelBox;
use crate::graphics::texture::TextureHandle;

/// Một hộp của chuỗi, và mục kế tiếp cùng texture.
#[derive(Debug, Clone, Copy)]
struct Entry {
    area: PixelBox,
    next: Option<usize>,
}

/// Mọi hộp của một texture, từ mục ghi sau cùng.
#[derive(Debug, Clone, Copy)]
struct Chain {
    first: usize,
    /// Texture đã đổi từ khung của bản ghi; đã nằm trong `ImageRecord::changed`.
    changed: bool,
}

/// Ảnh đã vẽ trong một khung, tra được theo tay cầm.
#[derive(Debug, Default)]
pub(super) struct ImageRecord {
    entries: Vec<Entry>,
    chains: Vec<Chain>,
    by_texture: HashMap<TextureHandle, usize>,
    /// Chuỗi của texture ghi gần nhất: ảnh thường đi thành loạt cùng texture, khỏi băm lại.
    last: Option<(TextureHandle, usize)>,
    /// Các chuỗi có `changed`, mỗi chuỗi một lần.
    changed: Vec<usize>,
}

impl ImageRecord {
    /// Ghi `area` là vùng phụ thuộc `texture`. Ảnh liền nhau cùng texture và cùng hộp (trong một viewport) chỉ ghi một lần.
    pub(super) fn insert(&mut self, texture: TextureHandle, area: PixelBox) {
        let entry = self.entries.len();
        let known = match self.last {
            Some((last, chain)) if last == texture => Some(chain),
            _ => self.by_texture.get(&texture).copied(),
        };
        let chain = match known {
            Some(chain) => {
                let first = self.chains[chain].first;
                if self.entries[first].area != area {
                    self.entries.push(Entry {
                        area,
                        next: Some(first),
                    });
                    self.chains[chain].first = entry;
                }
                chain
            }
            None => {
                let chain = self.chains.len();
                self.entries.push(Entry { area, next: None });
                self.chains.push(Chain {
                    first: entry,
                    changed: false,
                });
                self.by_texture.insert(texture, chain);
                chain
            }
        };
        self.last = Some((texture, chain));
    }

    /// `texture` đã đổi nội dung, hỏng hoặc bị huỷ sau khung này. Texture không có trong khung: không làm gì.
    pub(super) fn mark(&mut self, texture: TextureHandle) {
        let Some(&index) = self.by_texture.get(&texture) else {
            return;
        };
        let chain = &mut self.chains[index];
        if !chain.changed {
            chain.changed = true;
            self.changed.push(index);
        }
    }

    /// Các hộp khác nhau của mọi texture đã đánh dấu. Chỉ đọc chuỗi của chính các texture đó (D4).
    pub(super) fn changed_areas(&self) -> Vec<PixelBox> {
        let mut areas = Vec::new();
        for &chain in &self.changed {
            let mut at = Some(self.chains[chain].first);
            while let Some(index) = at {
                #[cfg(test)]
                ENTRIES_READ.with(|n| n.set(n.get() + 1));
                let Entry { area, next } = self.entries[index];
                areas.push(area);
                at = next;
            }
        }
        areas.sort_unstable();
        areas.dedup();
        areas
    }

    /// Bỏ mọi mục và mọi dấu, giữ dung lượng.
    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.chains.clear();
        self.by_texture.clear();
        self.last = None;
        self.changed.clear();
    }
}

#[cfg(test)]
thread_local! {
    /// Số mục mà [`ImageRecord::changed_areas`] đã đọc trên luồng này (I24).
    pub(super) static ENTRIES_READ: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
