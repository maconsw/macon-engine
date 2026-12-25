//! Ảnh glyph COLR v1 giữ ở CPU trong lúc atlas glyph không chứa hết một khung (ADR 0022, issue #396).
//!
//! Atlas đầy thì đầu khung sau bị xoá, và mọi glyph phải nạp lại. Glyph bitmap rẻ nên cứ rasterize lại; glyph COLR v1 vẽ
//! bằng CPU nên đắt. Vì vậy, chỉ khi atlas đầy, ảnh của glyph COLR v1 vừa vẽ được chuyển vào đây (không chép), và khung sau
//! lấy ra để nạp atlas. Khung nào atlas chứa đủ thì cuối khung thả hết: ảnh đã nằm trong atlas.

use std::collections::HashMap;

use cosmic_text::CacheKey;

use crate::memory::{CacheDesc, CacheKind, CacheLink, MemoryLedger, MemoryPressure};
use crate::text::GlyphBitmap;

/// Tên trong sổ bộ nhớ: `CacheKind::Other`, chỉ ghi nhận; hạn mức là [`GLYPH_IMAGE_BYTES`].
const GLYPH_IMAGE_NAME: &str = "macon.glyph_image";

/// Trần byte: bốn lần atlas màu, khoảng 70 emoji cỡ 200 px. Ảnh không vừa thì vẽ lại mỗi khung như khi không có cache.
const GLYPH_IMAGE_BYTES: u64 = 16 << 20;

struct Kept {
    bitmap: GlyphBitmap,
    last_used: u64,
}

/// Cache ảnh glyph của một bộ vẽ.
pub(super) struct GlyphImages {
    entries: HashMap<CacheKey, Kept>,
    bytes: u64,
    cap: u64,
    frame: u64,
    /// Khung gần nhất đã bỏ mục cũ để lấy chỗ: mỗi khung quét bảng tối đa một lần.
    swept: u64,
    /// `TextSystem::identity` của các khoá (cùng khoá ở bộ font khác có thể là glyph khác).
    fonts: (u64, u64),
    pressure: MemoryPressure,
    ledger: Option<MemoryLedger>,
    /// Đăng ký trong `ledger`, lười: chỉ khi cache có mục.
    memory: Option<CacheLink>,
}

impl GlyphImages {
    pub(super) fn new() -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            cap: GLYPH_IMAGE_BYTES,
            frame: 0,
            swept: 0,
            fonts: (0, 0),
            pressure: MemoryPressure::Normal,
            ledger: None,
            memory: None,
        }
    }

    /// Gắn sổ `ledger` (thay sổ cũ); đăng ký lại lười.
    pub(super) fn attach(&mut self, ledger: &MemoryLedger) {
        self.memory = None;
        self.ledger = Some(ledger.share());
    }

    /// Rời mọi sổ.
    pub(super) fn detach(&mut self) {
        self.memory = None;
        self.ledger = None;
    }

    pub(super) fn begin_frame(&mut self) {
        self.apply_pressure();
        self.frame += 1;
    }

    /// Cuối một lần vẽ khung. `full`: atlas không chứa hết khung này, nên khung sau còn cần các ảnh.
    pub(super) fn end_frame(&mut self, full: bool) {
        if !full {
            self.clear();
        }
        self.report();
    }

    /// Áp mức áp lực của sổ rồi báo sổ (ngoài khung).
    pub(super) fn fit_memory(&mut self) {
        self.apply_pressure();
        self.report();
    }

    /// Lấy ảnh của `key` ra khỏi cache; người gọi trả lại bằng [`Self::keep`] sau khi nạp atlas.
    pub(super) fn take(&mut self, key: CacheKey, fonts: (u64, u64)) -> Option<GlyphBitmap> {
        if self.entries.is_empty() || self.fonts != fonts {
            return None;
        }
        let kept = self.entries.remove(&key)?;
        self.bytes -= size(&kept.bitmap);
        Some(kept.bitmap)
    }

    /// Giữ ảnh của `key` nếu vừa trần. Hết chỗ thì bỏ mục không dùng ở khung này lẫn khung trước, không bỏ mục đang dùng:
    /// cảnh tĩnh lớn hơn trần vẫn giữ được phần vừa, thay vì các ảnh đuổi lẫn nhau.
    pub(super) fn keep(&mut self, key: CacheKey, fonts: (u64, u64), bitmap: GlyphBitmap) {
        if self.fonts != fonts {
            self.clear();
            self.fonts = fonts;
        }
        let bytes = size(&bitmap);
        if self.bytes + bytes > self.cap && self.swept != self.frame {
            self.swept = self.frame;
            self.retain_since(self.frame.saturating_sub(1));
        }
        if self.bytes + bytes > self.cap {
            return;
        }
        let last_used = self.frame;
        self.bytes += bytes;
        if let Some(old) = self.entries.insert(key, Kept { bitmap, last_used }) {
            self.bytes -= size(&old.bitmap);
        }
    }

    /// Chỉ hành động khi chuyển mức, như cache lưới path: `Low` bỏ ảnh không dùng ở khung gần nhất, `Hidden` bỏ hết.
    fn apply_pressure(&mut self) {
        let Some(pressure) = self.ledger.as_ref().map(MemoryLedger::memory_pressure) else {
            return;
        };
        if pressure == self.pressure {
            return;
        }
        self.pressure = pressure;
        match pressure {
            MemoryPressure::Low => self.retain_since(self.frame),
            MemoryPressure::Hidden => self.clear(),
            _ => {}
        }
    }

    fn retain_since(&mut self, frame: u64) {
        self.entries.retain(|_, kept| kept.last_used >= frame);
        self.bytes = self.entries.values().map(|kept| size(&kept.bitmap)).sum();
    }

    /// Bỏ mọi ảnh, trả cả vùng cấp phát của bảng.
    fn clear(&mut self) {
        if self.entries.capacity() > 0 {
            self.entries = HashMap::new();
            self.bytes = 0;
        }
    }

    fn report(&mut self) {
        let entries = self.entries.len() as u64;
        if self.memory.is_none()
            && entries > 0
            && let Some(ledger) = &self.ledger
        {
            // Lỗi duy nhất có thể là tên trùng; khi đó cache vẫn chạy trong trần của nó (như `macon.path_mesh`).
            let desc = CacheDesc::new(GLYPH_IMAGE_NAME, CacheKind::Other);
            self.memory = CacheLink::register(ledger, desc).ok();
        }
        if let Some(link) = &self.memory {
            link.report(self.bytes, entries);
        }
    }
}

/// Byte hạch toán của một mục: vùng cấp phát của ảnh và mục trong bảng.
fn size(bitmap: &GlyphBitmap) -> u64 {
    (bitmap.data.capacity() + size_of::<(CacheKey, Kept)>()) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{TextStyle, TextSystem};

    const FONTS: (u64, u64) = (1, 0);
    const SIDE: u32 = 16;

    /// `count` khoá glyph khác nhau.
    fn keys(count: u16) -> Vec<CacheKey> {
        let font = include_bytes!("../../tests/fonts/MaconTestColrV1Paint.ttf");
        let mut system = TextSystem::with_font_data(font.to_vec()).unwrap();
        (0..count)
            .map(|i| {
                let style = TextStyle::new(20.0 + f32::from(i));
                system.layout("\u{E000}", &style, 1.0)[0].key
            })
            .collect()
    }

    fn image() -> GlyphBitmap {
        GlyphBitmap {
            width: SIDE,
            height: SIDE,
            left: 0,
            top: 0,
            painted: true,
            data: vec![0; (SIDE * SIDE * 4) as usize],
        }
    }

    /// Cache chứa đúng `count` ảnh.
    fn cache(count: u64) -> GlyphImages {
        GlyphImages {
            cap: count * size(&image()),
            ..GlyphImages::new()
        }
    }

    /// Một khung có atlas đầy, dùng `keys` theo thứ tự; trả số ảnh phải vẽ lại.
    fn frame(images: &mut GlyphImages, keys: &[CacheKey]) -> usize {
        images.begin_frame();
        let mut rendered = 0;
        for &key in keys {
            let bitmap = images.take(key, FONTS).unwrap_or_else(|| {
                rendered += 1;
                image()
            });
            images.keep(key, FONTS, bitmap);
            assert!(images.bytes <= images.cap);
        }
        images.end_frame(true);
        rendered
    }

    #[test]
    fn a_static_scene_over_the_cap_keeps_what_fits() {
        let keys = keys(6);
        let mut images = cache(4);
        assert_eq!(frame(&mut images, &keys), 6);
        for _ in 0..3 {
            assert_eq!(frame(&mut images, &keys), 2);
        }
    }

    #[test]
    fn images_of_an_old_scene_make_room_for_the_new_one() {
        let keys = keys(8);
        let mut images = cache(4);
        frame(&mut images, &keys[..4]);
        assert_eq!(frame(&mut images, &keys[4..]), 4);
        assert_eq!(frame(&mut images, &keys[4..]), 4, "khung này mới có chỗ");
        assert_eq!(frame(&mut images, &keys[4..]), 0);
    }

    #[test]
    fn other_fonts_never_get_the_images() {
        let key = keys(1)[0];
        let mut images = cache(4);
        images.begin_frame();
        images.keep(key, FONTS, image());
        assert!(images.take(key, (2, 0)).is_none());
        images.keep(key, (2, 0), image());
        assert!(images.take(key, FONTS).is_none());
        assert!(images.take(key, (2, 0)).is_some());
        assert_eq!(images.bytes, 0);
    }

    #[test]
    fn low_pressure_drops_images_the_last_frame_did_not_use() {
        let keys = keys(3);
        let mut images = cache(4);
        let mut ledger = MemoryLedger::new();
        images.attach(&ledger);
        frame(&mut images, &keys);
        frame(&mut images, &keys[..1]);
        assert_eq!(images.entries.len(), 3);
        ledger.set_memory_pressure(MemoryPressure::Low);
        images.fit_memory();
        assert_eq!(images.entries.len(), 1);
        let stats = ledger.memory_stats();
        assert_eq!(
            stats.cache(GLYPH_IMAGE_NAME, 0).unwrap().held,
            size(&image())
        );
    }
}
