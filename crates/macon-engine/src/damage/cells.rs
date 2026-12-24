//! Bản ghi ô 3D của một khung (ADR 0020 QĐ-8, ADR 0015 QĐ-13 và QĐ-15): vùng pixel, số mẫu đã vẽ và cảnh của từng ô. Chỉ biên
//! dịch trong test tới khi mở API (WP-3D bước 8).
//!
//! Phép so theo segment thấy mọi thay đổi của danh sách (camera, đèn, vật, chỗ đặt). Hai thứ nằm ngoài danh sách vẫn đổi ảnh
//! của ô:
//! - lưới đổi trạng thái, hiện chỉ là bị huỷ ([`CellRecord::mark`]);
//! - số mẫu ô thực nhận, gồm 0 khi ô bị bỏ: nó theo ngân sách và luật chờ, không theo danh sách.
//!
//! Bộ vẽ ghi mọi ô nhìn thấy, kể cả ô bị bỏ, ô trong nhánh dùng lại và ô trong viewport (vùng là cả viewport, như ảnh).

use std::collections::HashMap;
use std::sync::Arc;

use super::PixelBox;
use crate::graphics::scene3d::{MeshHandle, Scene3dPrimitive};

#[derive(Debug)]
struct Cell {
    area: PixelBox,
    /// Số mẫu đã vẽ; 0: ô bị bỏ.
    samples: u32,
    scene: Arc<Scene3dPrimitive>,
    /// Có lưới của ô đổi trạng thái từ khung của bản ghi.
    changed: bool,
}

/// Một ô trong bản ghi của khung đang ghi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CellId(usize);

/// Các ô 3D của một khung, theo thứ tự vẽ.
#[derive(Debug, Default)]
pub(super) struct CellRecord {
    cells: Vec<Cell>,
    /// Lưới → các ô đã vẽ nó. Chỉ dựng ở lần đánh dấu đầu tiên: khung không có lưới nào đổi thì không đọc vật nào.
    by_mesh: Option<HashMap<MeshHandle, Vec<usize>>>,
}

impl CellRecord {
    /// Thêm một ô, tính là bị bỏ tới khi [`Self::set_samples`].
    pub(super) fn insert(&mut self, scene: &Arc<Scene3dPrimitive>, area: PixelBox) -> CellId {
        debug_assert!(self.by_mesh.is_none(), "ghi vào bản ghi đã đánh dấu");
        let id = CellId(self.cells.len());
        self.cells.push(Cell {
            area,
            samples: 0,
            scene: Arc::clone(scene),
            changed: false,
        });
        id
    }

    pub(super) fn set_samples(&mut self, cell: CellId, samples: u32) {
        debug_assert!(self.by_mesh.is_none(), "ghi vào bản ghi đã đánh dấu");
        self.cells[cell.0].samples = samples;
    }

    /// `mesh` đổi trạng thái sau khung này. Lưới không ô nào vẽ: không làm gì.
    pub(super) fn mark(&mut self, mesh: MeshHandle) {
        if self.cells.is_empty() {
            return;
        }
        let cells = &self.cells;
        let by_mesh = self.by_mesh.get_or_insert_with(|| {
            let mut index: HashMap<MeshHandle, Vec<usize>> = HashMap::new();
            for (i, cell) in cells.iter().enumerate().filter(|(_, c)| c.samples > 0) {
                for object in &cell.scene.objects {
                    let users = index.entry(object.mesh).or_default();
                    if users.last() != Some(&i) {
                        users.push(i);
                    }
                }
            }
            index
        });
        for &i in by_mesh.get(&mesh).into_iter().flatten() {
            self.cells[i].changed = true;
        }
    }

    /// Vùng của khung này mà ảnh khung `now` có thể khác dù danh sách không đổi: ô có lưới đổi, và ô đổi số mẫu.
    ///
    /// Số mẫu được so theo từng hộp, là dãy theo thứ tự vẽ. Danh sách không đổi trong một hộp thì hai dãy ghép đúng từng ô
    /// với chính nó. Danh sách đổi ở một ô của hộp thì phép so theo segment đã tính cả hộp đó, nên ghép lệch ở đây không
    /// làm sót.
    pub(super) fn changed_areas(&self, now: &Self) -> Vec<PixelBox> {
        let marked = self.cells.iter().filter(|cell| cell.changed);
        let mut areas: Vec<PixelBox> = marked.map(|cell| cell.area).collect();
        let quality = |record: &Self| -> Vec<(PixelBox, u32)> {
            let cells = record.cells.iter();
            cells.map(|cell| (cell.area, cell.samples)).collect()
        };
        let (mut old, mut new) = (quality(self), quality(now));
        if old != new {
            // Sắp ổn định: trong một hộp vẫn là thứ tự vẽ.
            old.sort_by_key(|&(area, _)| area);
            new.sort_by_key(|&(area, _)| area);
            let of = |cells: &[(PixelBox, u32)], area| {
                let from = cells.partition_point(|&(a, _)| a < area);
                let to = cells.partition_point(|&(a, _)| a <= area);
                cells[from..to].to_vec()
            };
            let mut boxes: Vec<PixelBox> = old.iter().chain(&new).map(|&(area, _)| area).collect();
            boxes.sort_unstable();
            boxes.dedup();
            areas.extend(boxes.into_iter().filter(|&a| of(&old, a) != of(&new, a)));
        }
        areas.sort_unstable();
        areas.dedup();
        areas
    }

    /// Bỏ mọi ô và mọi dấu, giữ dung lượng.
    pub(super) fn clear(&mut self) {
        self.cells.clear();
        self.by_mesh = None;
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::geometry::{Color, Point, Rect, Size};
    use crate::graphics::scene3d::{Camera, Light};

    fn record(cells: &[(PixelBox, u32)]) -> CellRecord {
        let scene = Arc::new(Scene3dPrimitive {
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(8.0, 8.0)),
            background: Color::BLACK,
            camera: Camera::look_at(Vec3::Z, Vec3::ZERO, Vec3::Y, 0.8, 0.1, 10.0).unwrap(),
            light: Light {
                to_light: Vec3::Y,
                diffuse: 0.5,
                ambient: 0.5,
            },
            objects: Vec::new(),
        });
        let mut record = CellRecord::default();
        for &(area, samples) in cells {
            let cell = record.insert(&scene, area);
            record.set_samples(cell, samples);
        }
        record
    }

    /// Hai ô cùng hộp đổi số mẫu cho nhau: tập (hộp, số mẫu) giữ nguyên mà ảnh đổi, nên phải so theo thứ tự vẽ trong hộp.
    /// Thứ tự giữa các hộp khác nhau thì không phải là đổi.
    #[test]
    fn samples_are_compared_in_draw_order_within_a_box() {
        let a = PixelBox::new(0, 0, 8, 8).unwrap();
        let b = PixelBox::new(20, 0, 28, 8).unwrap();
        for (old, new, want) in [
            (&[(a, 4), (b, 1)][..], &[(a, 4), (b, 1)][..], &[][..]),
            (&[(a, 4), (a, 1)], &[(a, 1), (a, 4)], &[a]),
            (&[(a, 4), (b, 1)], &[(b, 1), (a, 4)], &[]),
            (&[(a, 4), (b, 4)], &[(a, 4), (b, 0)], &[b]),
            (&[(a, 4)], &[(a, 4), (b, 4)], &[b]),
            (&[(a, 4), (b, 4)], &[(b, 1)], &[a, b]),
        ] {
            assert_eq!(record(old).changed_areas(&record(new)), want);
        }
    }
}
