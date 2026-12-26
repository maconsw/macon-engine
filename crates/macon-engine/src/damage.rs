//! Damage phía CPU (ADR 0017 QĐ-8, QĐ-10; WP E-D1, E-D2): biên pixel của quad đã phát, bản ghi khung
//! trước, diff theo segment, các điều kiện rơi về toàn khung và gộp vùng ([`merge`]).
//!
//! Mọi bộ vẽ báo damage qua `FrameStats::{full_redraw, damage_rects, damage_px, damage_px_merged}`. Bộ vẽ có `R` (offscreen,
//! E-D3b) còn dùng nó để vẽ: damage rỗng thì chỉ chép `R`, damage nhỏ thì chỉ vẽ lại các vùng đã gộp, nên một vùng THIẾU ở đây
//! là ảnh sai, không chỉ là số đo sai. Bộ vẽ khác vẽ toàn bộ mọi khung. Dữ liệu thuần: không
//! `wgpu`/`winit`, không import `gpu`. Bộ vẽ (`gpu/draw.rs`) gọi [`DamageTracker`] trong lúc dựng
//! instance: mỗi quad nó phát ra đi qua [`quad_box`] (ĐIỂM DUY NHẤT định nghĩa biên pixel của một
//! primitive), nên biên damage là biên của chính các quad đã vẽ.
//!
//! # Mô hình
//! Damage của khung N là một tập hình chữ nhật pixel vật lý PHỦ mọi pixel mà ảnh vẽ toàn bộ của khung N
//! có thể khác ảnh vẽ toàn bộ của khung N-1 (cùng bộ vẽ). Tính theo mức: gốc list và nội dung mỗi segment
//! là một mức; nhóm clip không tạo mức (lệnh trong clip thuộc mức chứa nhóm clip đó); nội dung viewport
//! là một khối nguyên (QĐ-10), không có mức riêng.
//! - Phần "rời" của một mức (mọi lệnh không nằm trong segment con, kể cả cấu trúc clip) so bằng `==`
//!   với khung trước; khác thì damage = biên cũ ∪ biên mới của phần rời.
//! - Segment con ghép theo khoá. Cùng con trỏ `Arc` hoặc nội dung bằng nhau, cùng clip, cùng vị trí so
//!   với phần rời và không đổi thứ tự so với segment anh em: không damage. Khác clip, dời vị trí so với
//!   phần rời, hoặc đổi thứ tự: damage = biên cũ ∪ biên mới của cả segment. Nội dung khác: so tiếp bên
//!   trong (đệ quy). Chỉ có ở khung trước: biên cũ; chỉ có ở khung này: biên mới.
//! - Đổi thứ tự: chọn dãy con tăng dài nhất của các segment chung; segment ngoài dãy đó bị tính damage.
//!   Mọi cặp đổi chỗ cho nhau có ít nhất một phần tử ngoài dãy, và pixel đổi vì cặp đó nằm trong giao biên
//!   của hai phần tử, nên nằm trong damage.
//!
//! # Dùng lại nhánh không đổi
//! Segment cùng khoá, cùng con trỏ `Arc` nội dung và cùng clip với segment cũ ở cùng vị trí (mức cũ
//! tương ứng, xét [`REUSE_LOOKAHEAD`] segment kế tiếp) thì cả nhánh node cũ được chuyển nguyên sang bản
//! ghi mới: không ghi lại lệnh nào bên trong, không tính biên, không chép node, không đụng đếm `Arc`.
//! Chỉ đúng khi biên của nhánh chỉ phụ thuộc nội dung và clip, nên chỉ bật khi môi trường khung
//! ([`FrameEnv`]) giữ nguyên và khung trước không bỏ primitive nào (bản ghi của khung bỏ primitive có
//! thể thiếu biên của phần bị bỏ). Nhánh dùng lại là CÙNG node ở hai bản ghi, nên phép so coi nó không
//! đổi (trừ khi dời vị trí hoặc đổi thứ tự: vẫn tính biên cũ ∪ mới).
//!
//! # Texture đổi nội dung
//! Phép so ở trên chỉ nhìn danh sách, nên không thấy texture đổi dưới cùng một `Arc` ([`images`], WP-IMG 4.4). Bộ vẽ báo
//! mọi ảnh đã vẽ ([`DamageTracker::image`]) và mọi texture đã đổi ([`DamageTracker::texture_changed`]); `finish` cộng các
//! hộp cũ của texture đổi vào damage. Hộp của khung trước là đủ: texture không đổi cỡ, và texture đã huỷ hay `Failed` không
//! vẽ lại được. Vì lý do đó biên của một nhánh dùng lại cũng chỉ có thể thừa, không thiếu.
//!
//! Ô 3D theo cùng cách (`cells`): lưới đổi trạng thái, và số mẫu mà ô thực nhận.
//!
//! # Khoá trùng
//! Khoá trùng trong một mức ([`duplicate_keys`], ĐIỂM DUY NHẤT định nghĩa) được đếm lúc ghi, mỗi mức một
//! lần khi đóng mức; mức giữ nguyên dãy khoá dùng lại số của khung trước, nhánh dùng lại mang số của cả
//! nhánh. `finish` cộng lại cho cả khung và quyết toàn khung [`FullReason::DuplicateKeys`] ở một chỗ,
//! trước khi dùng kết quả so: đường ghép theo vị trí hay nhánh dùng lại không che được khoá trùng.
//!
//! Các điều kiện toàn khung: [`FullReason`].
//!
//! # Gộp vùng
//! Các hình của phép so (cắt theo đích) được gộp thành nhiều nhất K hình bằng [`merge::merge_regions`]
//! (ĐIỂM DUY NHẤT gộp, chỉ gọi ở `Diff::into_damage`; damage toàn khung đã là một hình bằng cả đích). `px`
//! vẫn là diện tích hợp THẬT trước gộp; `px_merged` là diện tích hợp các hình đã gộp.

use std::collections::HashMap;
use std::sync::Arc;

pub(crate) use cells::CellId;
use cells::CellRecord;
use clips::ClipInterner;
pub(crate) use clips::{ClipKey, ClipShapeId};
use images::ImageRecord;
use merge::MergeConfig;

use crate::display_list::{DisplayList, Primitive, SegmentKey, SegmentPrimitive};
use crate::geometry::Color;
use crate::graphics::scene3d::{MeshHandle, Scene3dPrimitive};
use crate::graphics::texture::TextureHandle;

/// Hình chữ nhật pixel vật lý nửa mở `[x0, x1) x [y0, y1)`, không rỗng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PixelBox {
    pub(crate) x0: i64,
    pub(crate) y0: i64,
    pub(crate) x1: i64,
    pub(crate) y1: i64,
}

impl PixelBox {
    /// Mọi toạ độ (dùng làm "không clip").
    pub(crate) const EVERYTHING: Self = Self {
        x0: i64::MIN,
        y0: i64::MIN,
        x1: i64::MAX,
        y1: i64::MAX,
    };

    /// `None` nếu rỗng.
    pub(crate) const fn new(x0: i64, y0: i64, x1: i64, y1: i64) -> Option<Self> {
        if x0 < x1 && y0 < y1 {
            Some(Self { x0, y0, x1, y1 })
        } else {
            None
        }
    }

    /// Cả đích `size`; `None` nếu cỡ 0.
    pub(crate) fn full(size: (u32, u32)) -> Option<Self> {
        Self::new(0, 0, i64::from(size.0), i64::from(size.1))
    }

    /// Phần giao; `None` nếu rỗng.
    pub(crate) fn intersect(self, other: Self) -> Option<Self> {
        Self::new(
            self.x0.max(other.x0),
            self.y0.max(other.y0),
            self.x1.min(other.x1),
            self.y1.min(other.y1),
        )
    }

    /// Hình bao của hai hình.
    pub(crate) fn union(self, other: Self) -> Self {
        Self {
            x0: self.x0.min(other.x0),
            y0: self.y0.min(other.y0),
            x1: self.x1.max(other.x1),
            y1: self.y1.max(other.y1),
        }
    }

    /// Số pixel (bão hoà).
    pub(crate) fn area(self) -> u64 {
        let w = u64::try_from(self.x1.saturating_sub(self.x0)).unwrap_or(u64::MAX);
        let h = u64::try_from(self.y1.saturating_sub(self.y0)).unwrap_or(u64::MAX);
        w.saturating_mul(h)
    }

    /// Có chứa pixel `(x, y)` không.
    #[cfg(test)]
    pub(crate) fn contains(self, x: i64, y: i64) -> bool {
        (self.x0..self.x1).contains(&x) && (self.y0..self.y1).contains(&y)
    }
}

/// Hình bao của hai biên tuỳ chọn.
pub(crate) fn union_opt(a: Option<PixelBox>, b: Option<PixelBox>) -> Option<PixelBox> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.union(b)),
        (a, None) => a,
        (None, b) => b,
    }
}

/// Nới thêm mỗi phía quanh MỌI quad (pixel vật lý): QĐ-8 "nới 1 px", phòng sai số làm tròn khi GPU đổi
/// toạ độ quad sang NDC rồi rasterize.
const PAD_PX: i64 = 1;

/// Vùng khử răng cưa mỗi phía của quad hình chữ nhật (pixel vật lý). PHẢI khớp `gpu/rect.wgsl`
/// (`vs_main`: `inst.rect.xy - vec2(1.0) + corner * (inst.rect.zw + vec2(2.0))`).
pub(crate) const RECT_AA_PX: f32 = 1.0;

/// ĐIỂM DUY NHẤT tính biên pixel của một quad đã phát (hình, glyph, blit viewport): quad `[x, y, rộng,
/// cao]` pixel vật lý làm tròn ra pixel nguyên (`floor`/`ceil`), nới [`PAD_PX`] mỗi phía rồi cắt theo
/// `clip` (vùng scissor của lệnh). Pixel GPU có thể ghi khi vẽ quad (tâm pixel nằm trong quad, trong
/// scissor) đều nằm trong kết quả.
///
/// Quad có toạ độ không hữu hạn (NaN, vô cực) thì không biết GPU vẽ gì: trả cả `clip` (thận trọng).
/// Quad rộng hoặc cao `<= 0` không phủ pixel nào: `None`.
///
/// `#[inline]`: chạy cho mọi hình của mọi khung; không có nó, trình biên dịch lúc nhúng lúc gọi tuỳ số nơi dùng.
#[inline]
pub(crate) fn quad_box(quad: [f32; 4], clip: PixelBox) -> Option<PixelBox> {
    #[cfg(test)]
    GEOMETRY_CALLS.with(|n| n.set(n.get() + 1));
    let [x, y, w, h] = quad;
    if !(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite()) {
        return Some(clip);
    }
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    // `as i64` từ f32 bão hoà; cộng `x + w` có thể ra vô cực, `ceil` giữ vô cực, ép kiểu bão hoà.
    let x0 = (x.floor() as i64).saturating_sub(PAD_PX);
    let y0 = (y.floor() as i64).saturating_sub(PAD_PX);
    let x1 = ((x + w).ceil() as i64).saturating_add(PAD_PX);
    let y1 = ((y + h).ceil() as i64).saturating_add(PAD_PX);
    PixelBox::new(x0, y0, x1, y1)?.intersect(clip)
}

/// Quad `[x, y, rộng, cao]` nằm hẳn ngoài `clip`, kể cả phần nới [`PAD_PX`]: không pixel nào của nó hiện ra, và [`quad_box`]
/// cũng trả `None`. Bộ vẽ hỏi trước khi ghi instance. Quad có toạ độ không hữu hạn: `false`, như `quad_box`.
///
/// Mọi hình của mọi khung đi qua đây, nên hình nhìn thấy chỉ tốn bốn phép so.
#[inline]
pub(crate) fn quad_misses(quad: [f32; 4], clip: PixelBox) -> bool {
    let [x, y, w, h] = quad;
    let pad = PAD_PX as f32;
    let apart = x + w + pad <= clip.x0 as f32
        || x - pad >= clip.x1 as f32
        || y + h + pad <= clip.y0 as f32
        || y - pad >= clip.y1 as f32;
    apart && quad.iter().all(|v| v.is_finite())
}

/// Cộng quad `[x, y, rộng, cao]` của một glyph vào biên `ink` của lệnh chữ chứa nó (chưa cắt clip): ĐIỂM
/// DUY NHẤT gộp quad glyph thành biên của một lệnh chữ, dùng ở bộ vẽ (`text_render::queue_text`) và ở mô
/// hình test. Biên chữ vì vậy là biên các quad glyph đã phát, không phải hộp bố cục: phần glyph tràn hộp
/// (dấu chồng tầng, nét đuôi) cũng được tính.
pub(crate) fn add_glyph_ink(ink: &mut Option<PixelBox>, quad: [f32; 4]) {
    #[cfg(test)]
    if mutated(Mutation::NoGlyphInk) {
        return;
    }
    *ink = union_opt(*ink, quad_box(quad, PixelBox::EVERYTHING));
}

/// Quad mà GPU thật sự rasterize cho một hình chữ nhật có instance `[x, y, rộng, cao]` (pixel vật lý):
/// nới [`RECT_AA_PX`] mỗi phía cho viền khử răng cưa, đúng như `rect.wgsl`.
pub(crate) fn rect_raster_quad(instance: [f32; 4]) -> [f32; 4] {
    let [x, y, w, h] = instance;
    [
        x - RECT_AA_PX,
        y - RECT_AA_PX,
        w + 2.0 * RECT_AA_PX,
        h + 2.0 * RECT_AA_PX,
    ]
}

/// Vì sao một khung bị tính damage toàn khung (bảng QĐ-8). Thứ tự khai báo là thứ tự ưu tiên khi nhiều
/// điều kiện cùng đúng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FullReason {
    /// Chưa có bản ghi khung trước (khung đầu, lần thử trước ở mức đo `Off` nên không ghi, hoặc bảng số clip bo góc vừa bị
    /// xoá vì tới ngưỡng).
    First,
    /// Cỡ đích (pixel vật lý) đổi.
    Resized,
    /// `scale_factor` đổi.
    Scale,
    /// Màu xoá đổi.
    Clear,
    /// Hệ thống chữ khác hoặc thế hệ chữ đổi (`TextSystem` khác, hoặc có/không có `TextSystem`).
    TextGeneration,
    /// Atlas glyph vừa bị xoá ở đầu khung này, hoặc đầy giữa khung này (khung thiếu glyph).
    Atlas,
    /// Khung TRƯỚC có primitive bị bỏ (ngân sách, atlas): ảnh của nó thiếu nội dung.
    PreviousDropped,
    /// Khung NÀY có primitive bị bỏ (ngân sách): việc bỏ phụ thuộc trạng thái ngoài list (ngân sách,
    /// byte đang giữ), nên phần không đổi của list vẫn có thể vẽ khác.
    Dropped,
    /// Khoá segment trùng trong một mức của khung này ([`duplicate_keys`]), dù dãy khoá có đổi so với
    /// khung trước hay không.
    DuplicateKeys,
}

/// Những gì ngoài list quyết định ảnh vẽ toàn bộ. Khác khung trước thì damage toàn khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameEnv {
    physical: (u32, u32),
    scale_bits: u32,
    clear_bits: [u32; 4],
    /// `(mã hệ thống chữ, thế hệ chữ)`; `None` khi vẽ không có `TextSystem`.
    text: Option<(u64, u64)>,
}

impl FrameEnv {
    pub(crate) fn new(
        physical: (u32, u32),
        scale: f32,
        clear: Color,
        text: Option<(u64, u64)>,
    ) -> Self {
        Self {
            physical,
            scale_bits: scale.to_bits(),
            clear_bits: [
                clear.r.to_bits(),
                clear.g.to_bits(),
                clear.b.to_bits(),
                clear.a.to_bits(),
            ],
            text,
        }
    }
}

/// Sự kiện của chính khung đang vẽ mà bộ vẽ báo cho damage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct FrameEvents {
    /// Atlas glyph bị xoá ở đầu khung hoặc đầy giữa khung.
    pub(crate) atlas: bool,
    /// Có primitive/glyph bị bỏ vì ngân sách (hoặc atlas/cache glyph đầy).
    pub(crate) dropped: bool,
}

/// Damage của một khung.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Damage {
    /// `Some` nếu toàn khung (khi đó `rects` là đúng một hình bằng cả đích, hoặc rỗng nếu đích cỡ 0).
    pub(crate) full: Option<FullReason>,
    /// Các hình chữ nhật damage ĐÃ GỘP ([`merge::merge_regions`]): đã cắt theo đích, không rỗng, đã
    /// sắp, nhiều nhất K hình, phủ mọi pixel của các hình trước gộp (có thể chồng nhau).
    pub(crate) rects: Vec<PixelBox>,
    /// Số pixel của hợp các hình TRƯỚC gộp (mỗi pixel đếm một lần): diện tích hỏng thật.
    pub(crate) px: u64,
    /// Số pixel của hợp các hình đã gộp (`rects`, mỗi pixel đếm một lần); `>= px`.
    pub(crate) px_merged: u64,
    /// Chỉ test: các hình TRƯỚC gộp (đã cắt theo đích, sắp, khử trùng), để oracle kiểm `px` và bao phủ.
    #[cfg(test)]
    pub(crate) raw: Vec<PixelBox>,
    /// Số khoá segment trùng của cả khung ([`duplicate_keys`] cộng mọi mức), ở mọi khung (kể cả khung
    /// toàn khung vì lý do khác).
    pub(crate) duplicate_keys: u32,
    /// Số hộp khác nhau cộng vào damage vì texture đổi, trước khi gộp; 0 khi toàn khung.
    pub(crate) resource_rects: u32,
}

impl Damage {
    /// Damage toàn khung của đích `physical`.
    fn full(reason: FullReason, physical: (u32, u32), duplicate_keys: u32) -> Self {
        let rects: Vec<PixelBox> = PixelBox::full(physical).into_iter().collect();
        let px = rects.first().map_or(0, |r| r.area());
        Self {
            full: Some(reason),
            #[cfg(test)]
            raw: rects.clone(),
            rects,
            px,
            px_merged: px,
            duplicate_keys,
            resource_rects: 0,
        }
    }
}

/// Một segment trong bản ghi: một ô của kho node ([`DamageTracker`]), dùng lại giữa các khung. Nhánh
/// không đổi (cùng con trỏ nội dung, cùng clip, cùng vị trí) được chuyển NGUYÊN sang bản ghi khung sau:
/// không chép node, không tăng/giảm đếm `Arc`, không ghi lại gì bên trong nhánh. Những gì phép thử
/// dùng lại cần (địa chỉ nội dung, clip) nằm ở mục [`Child`] của mức cha, và dấu "đã dùng lại" nằm ở
/// mảng tem riêng ([`DamageTracker`]), nên nhánh dùng lại ở gốc không đọc node và không ghi vào bản ghi
/// cũ.
#[derive(Debug)]
struct Node {
    /// Giữ nội dung sống để so con trỏ an toàn (địa chỉ không bị dùng lại) và so phần rời với khung sau.
    /// `None`: ô rảnh.
    content: Option<Arc<DisplayList>>,
    /// Biên các lệnh rời của chính segment này.
    loose: Option<PixelBox>,
    /// Biên cả nhánh (lệnh rời của nó và mọi segment con cháu).
    bounds: Option<PixelBox>,
    /// Số khoá trùng của riêng mức này (không gồm mức con cháu): khung sau có cùng dãy khoá ở mức tương
    /// ứng thì dùng lại số này.
    duplicates: u32,
    /// Segment con trực tiếp, theo thứ tự vẽ.
    children: Vec<Child>,
}

/// Chỗ đặt một segment trong mức cha.
#[derive(Debug, Clone, Copy)]
struct Child {
    key: SegmentKey,
    /// Địa chỉ nội dung (`Arc::as_ptr`). Chỉ so giữa hai mục mà node của chúng còn giữ `Arc` đó (bản
    /// ghi khung trước và khung đang ghi), nên địa chỉ không thể bị dùng lại cho nội dung khác.
    content: usize,
    /// Clip có hiệu lực tại chỗ đặt segment (scissor và tập hình bo góc), nén ([`pack_clip`]).
    clip: Clip,
    /// Chỉ số node trong kho.
    node: usize,
    /// Số lệnh rời của mức cha đứng trước segment này (vị trí so với phần rời).
    slot: u32,
    /// Số khoá trùng ([`duplicate_keys`]) của cả nhánh: mức của chính segment này và mọi mức con cháu.
    /// Nhánh dùng lại mang nguyên số này sang khung sau, nên khoá trùng trong nhánh không bị bỏ sót.
    duplicates: u32,
}

/// Clip nén trong mục [`Child`]: scissor `[x0, y0, x1, y1]` pixel nguyên không âm (16 B thay vì 32 B) và số của tập clip
/// bo góc (WP-CLIP 3.5: đổi bán kính mà giữ nguyên hộp vẫn là đổi clip). Bộ vẽ
/// luôn đưa clip nằm trong đích nên luôn nén được; clip không nén được (toạ độ âm hoặc vượt `u32`) thành
/// [`UNMATCHED_CLIP`], không bao giờ được coi là bằng clip nào ([`same_clip`]): không dùng lại, so như
/// khác clip. Vẫn đúng, chỉ thận trọng hơn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Clip {
    bounds: [u32; 4],
    shape: ClipShapeId,
}

/// Clip không nén được (`x0 > x1`, không phải hình hợp lệ).
const UNMATCHED_CLIP: Clip = Clip {
    bounds: [1, 0, 0, 0],
    shape: ClipShapeId::NONE,
};

fn pack_clip(clip: PixelBox, shape: ClipShapeId) -> Clip {
    match (
        u32::try_from(clip.x0),
        u32::try_from(clip.y0),
        u32::try_from(clip.x1),
        u32::try_from(clip.y1),
    ) {
        (Ok(x0), Ok(y0), Ok(x1), Ok(y1)) => Clip {
            bounds: [x0, y0, x1, y1],
            shape,
        },
        _ => UNMATCHED_CLIP,
    }
}

/// Hai clip nén bằng nhau và nén được (clip hợp lệ có `x0 < x1`).
fn same_clip(a: Clip, b: Clip) -> bool {
    a == b && a.bounds[0] < a.bounds[2]
}

/// Node của các mục `children` (bản ghi cũ) không được khung đang ghi dùng lại (tem của node khác
/// `frame`).
fn unkept<'a>(
    children: &'a [Child],
    stamps: &'a [u64],
    frame: u64,
) -> impl Iterator<Item = usize> + 'a {
    children
        .iter()
        .filter(move |c| stamps.get(c.node) != Some(&frame))
        .map(|c| c.node)
}

/// Số segment cũ xét trước mỗi segment mới khi tìm nhánh dùng lại (theo vị trí; 2: chịu được một segment
/// bị xoá). Chỉ ảnh hưởng việc dùng lại, không ảnh hưởng damage: phép so cuối khung ghép độc lập.
const REUSE_LOOKAHEAD: usize = 2;

/// Mức của bản ghi khung trước ứng với một mức đang ghi.
#[derive(Debug, Clone, Copy)]
enum OldLevel {
    Root,
    Node(usize),
}

/// Mức đang mở trong lúc ghi (gốc, hoặc một segment chưa đóng).
#[derive(Debug, Default)]
struct Open {
    /// Chỉ số node của segment; `None` cho gốc.
    node: Option<usize>,
    loose_count: u32,
    /// Có nhóm clip ở mức này (phần rời gồm cả cấu trúc clip).
    clips: bool,
    loose: Option<PixelBox>,
    /// Biên cả mức (không dùng ở gốc: gốc không có node, nên nhánh dùng lại ở gốc khỏi đọc biên).
    bounds: Option<PixelBox>,
    /// Mức tương ứng ở bản ghi khung trước, nơi tìm nhánh dùng lại; `None`: không dùng lại.
    old: Option<OldLevel>,
    /// Segment con kế tiếp của `old` chưa được ghép.
    cursor: usize,
    /// Tổng số khoá trùng của các nhánh con đã đóng (`Child::duplicates`).
    duplicates: u32,
}

/// Bản ghi khung trước đủ để tính damage của khung sau.
#[derive(Debug)]
struct Record {
    env: FrameEnv,
    dropped: bool,
    /// Segment con trực tiếp của gốc list.
    root: Vec<Child>,
    /// Số khoá trùng của riêng mức gốc.
    root_duplicates: u32,
    /// Biên phần rời của gốc.
    root_loose: Option<PixelBox>,
    /// Phần rời của gốc list khung trước (bỏ segment, giữ cấu trúc clip): để so `==` với gốc khung sau.
    root_skeleton: DisplayList,
}

/// Damage của một bộ vẽ: kho node, bản ghi khung trước và bản ghi đang dựng. Bộ vẽ gọi `begin`, rồi
/// trong lúc dựng instance gọi `enter`/`leaf`/`clip_group`/`leave` đúng thứ tự vẽ (chỉ ở lớp chính, không
/// ở nội dung viewport), rồi `finish`. `enter` trả `false` khi nhánh được dùng lại: bộ vẽ vẫn vẽ nhánh đó nhưng
/// không gọi gì của tracker bên trong nó (kể cả `leave`) và không tính biên.
#[derive(Debug, Default)]
pub(crate) struct DamageTracker {
    /// Kho node của bản ghi khung trước và bản ghi đang dựng; ô rảnh nằm trong `free`.
    nodes: Vec<Node>,
    free: Vec<usize>,
    prev: Option<Record>,
    /// Môi trường của khung đang ghi (`Some` giữa `begin` và `finish`).
    env: Option<FrameEnv>,
    /// Tem "đã dùng lại", song song với `nodes`: node được khung `frame` dùng lại nguyên thì tem bằng
    /// `frame`. Tách khỏi mục [`Child`] để phép thử dùng lại chỉ ĐỌC bản ghi cũ (không làm bẩn nó).
    reused_in: Vec<u64>,
    /// Số thứ tự khung đang ghi (tăng ở mỗi `begin`, bắt đầu từ 1; tem 0 là "chưa bao giờ").
    frame: u64,
    /// Segment con trực tiếp của gốc khung đang ghi, khi `root_lazy` là `false`.
    root: Vec<Child>,
    /// Số mục gốc của khung đang ghi.
    root_len: usize,
    /// Mọi mục gốc đã ghi đều là nhánh dùng lại nguyên ở đúng chỉ số và đúng vị trí của gốc cũ, nên
    /// giống hệt mục cũ: chưa chép gì, gốc mới là `root_len` mục đầu của gốc cũ. Mục đầu tiên khác thì
    /// mới chép phần đầu đó vào `root` rồi ghi tiếp bình thường.
    root_lazy: bool,
    stack: Vec<Open>,
    /// Chỗ tạm khi trả node về kho (không đệ quy).
    pending: Vec<usize>,
    /// Chỉ số các mục gốc của khung đang ghi KHÔNG phải nhánh dùng lại nguyên ở đúng chỉ
    /// số và đúng vị trí so với phần rời như ở gốc cũ. Mục khác chắc chắn không damage và không phải trả
    /// node, nên `finish` chỉ so các mục này khi gốc giữ độ dài (khỏi đọc lại cả hai danh sách gốc).
    displaced: Vec<usize>,
    /// Bảng số của các tập clip bo góc.
    clips: ClipInterner,
    /// Ảnh đã vẽ ở khung trước, cùng dấu của các texture đổi từ đó; rỗng khi `prev` là `None`.
    shown: ImageRecord,
    /// Ảnh của khung đang ghi.
    drawn: ImageRecord,
    /// Như `shown` và `drawn`, cho ô 3D.
    cells_shown: CellRecord,
    cells_drawn: CellRecord,
    /// Tham số gộp vùng của damage từng phần.
    pub(crate) merge: MergeConfig,
    /// Số nhánh được dùng lại từ khi tạo (chỉ test).
    #[cfg(test)]
    pub(crate) reused: u64,
}

impl DamageTracker {
    /// Bắt đầu ghi một khung có môi trường `env`. Nhánh của khung trước chỉ được dùng lại khi môi trường
    /// giữ nguyên và khung trước không bỏ primitive nào (ngân sách, atlas): khi đó biên của một nhánh
    /// chỉ phụ thuộc nội dung và clip của nó.
    pub(crate) fn begin(&mut self, env: FrameEnv) {
        if self.env.is_some() || self.clips.is_over() {
            // Khung trước chưa `finish` (vd. panic giữa chừng): node của nó lẫn vào kho, bỏ hết. Bảng clip tới ngưỡng: xoá
            // bảng thì số cũ trong bản ghi hết nghĩa, nên bỏ cả bản ghi và khung này là toàn khung.
            self.forget();
        }
        self.clips.begin();
        let reuse = self
            .prev
            .as_ref()
            .is_some_and(|p| !p.dropped && p.env == env);
        #[cfg(test)]
        let reuse = reuse || (self.prev.is_some() && mutated(Mutation::ReuseUnconditionally));
        self.env = Some(env);
        self.frame += 1;
        self.root.clear();
        self.root_len = 0;
        self.root_lazy = reuse;
        self.displaced.clear();
        self.drawn.clear();
        self.cells_drawn.clear();
        self.stack.clear();
        self.stack.push(Open {
            old: reuse.then_some(OldLevel::Root),
            ..Open::default()
        });
    }

    /// Số của tập clip bo góc có giá trị `key`, giữ nguyên qua các khung tới khi bảng bị xoá; `None` khi hết số (người gọi
    /// lùi về scissor và báo thiếu chỗ). Chỉ gọi giữa `begin` và `finish`.
    pub(crate) fn clip_shape(&mut self, key: ClipKey) -> Option<ClipShapeId> {
        self.clips.intern(key)
    }

    /// Mở segment `segment` đặt dưới vùng clip `clip` và tập clip bo góc `shape`. Trả `false` nếu nhánh của nó được dùng lại
    /// nguyên từ khung trước (đã ghi xong, người gọi KHÔNG gọi `enter`/`leaf`/`leave` bên trong nó và
    /// không gọi `leave` cho nó); `true` thì người gọi ghi nội dung rồi gọi `leave`.
    pub(crate) fn enter(
        &mut self,
        segment: &SegmentPrimitive,
        clip: PixelBox,
        shape: ClipShapeId,
    ) -> bool {
        let clip = pack_clip(clip, shape);
        if self.reuse_in_place(segment, clip) {
            return false;
        }
        let Some(depth) = self.stack.len().checked_sub(1) else {
            debug_assert!(false, "enter trước begin");
            return true;
        };
        let mut child = Child {
            key: segment.key(),
            content: Arc::as_ptr(segment.content()).addr(),
            clip,
            node: usize::MAX,
            slot: self.stack[depth].loose_count,
            duplicates: 0,
        };
        let old = self.candidate(depth, child.key);
        if let Some((level, at, old)) = old {
            #[cfg(test)]
            let clip_matches =
                same_clip(old.clip, child.clip) || mutated(Mutation::ReuseIgnoresClip);
            #[cfg(not(test))]
            let clip_matches = same_clip(old.clip, child.clip);
            // Mục cũ còn trong bản ghi khung trước nên node của nó còn giữ `Arc`: địa chỉ bằng nhau là
            // cùng nội dung.
            if clip_matches && old.content == child.content {
                self.reused_in[old.node] = self.frame;
                child.node = old.node;
                child.duplicates = old.duplicates;
                match level {
                    OldLevel::Root => {
                        // Cùng chỉ số, cùng vị trí so với phần rời (và cùng clip): mục mới giống hệt
                        // mục cũ.
                        let index = self.root_len;
                        let in_place =
                            at == index && old.slot == child.slot && old.clip == child.clip;
                        if !in_place {
                            self.displaced.push(index);
                        }
                        self.push_root(child, in_place);
                    }
                    OldLevel::Node(_) => self.push_child(depth, child),
                }
                let open = &mut self.stack[depth];
                open.duplicates = open.duplicates.saturating_add(old.duplicates);
                // Gốc không cần biên cả mức: khỏi đọc node.
                if open.node.is_some() {
                    open.bounds = union_opt(open.bounds, self.nodes[old.node].bounds);
                }
                #[cfg(test)]
                {
                    self.reused += 1;
                }
                return false;
            }
        }
        child.node = self.alloc(segment.content());
        if self.stack[depth].node.is_none() {
            self.displaced.push(self.root_len);
        }
        self.push_child(depth, child);
        self.stack.push(Open {
            node: Some(child.node),
            old: old.map(|(_, _, old)| OldLevel::Node(old.node)),
            ..Open::default()
        });
        true
    }

    /// Đường nhanh của `enter` cho trường hợp thường gặp nhất: ở gốc, mọi mục trước đều dùng lại tại chỗ
    /// (`root_lazy`, nên mục kế tiếp của gốc cũ có đúng chỉ số này), và mục cũ đó cùng khoá, cùng địa chỉ
    /// nội dung, cùng clip, cùng vị trí so với phần rời. Khi đó làm đúng những gì `enter` làm cho một nhánh
    /// dùng lại tại chỗ (tem, đếm mục, con trỏ dò, khoá trùng của nhánh) mà không dựng mục mới. Trả `false`
    /// (không làm gì) ở mọi trường hợp khác: `enter` xử lý như thường.
    fn reuse_in_place(&mut self, segment: &SegmentPrimitive, clip: Clip) -> bool {
        if !self.root_lazy || self.stack.len() != 1 {
            return false;
        }
        let (Some(prev), Some(open)) = (self.prev.as_ref(), self.stack.first_mut()) else {
            return false;
        };
        let Some(old) = prev.root.get(self.root_len) else {
            return false;
        };
        if old.key != segment.key()
            || old.content != Arc::as_ptr(segment.content()).addr()
            || old.clip != clip
            || !same_clip(old.clip, clip)
            || old.slot != open.loose_count
        {
            return false;
        }
        debug_assert_eq!(open.cursor, self.root_len, "gốc lười: con trỏ dò lệch");
        self.reused_in[old.node] = self.frame;
        self.root_len += 1;
        open.cursor = self.root_len;
        open.duplicates = open.duplicates.saturating_add(old.duplicates);
        #[cfg(test)]
        {
            self.reused += 1;
        }
        true
    }

    /// Segment cũ cùng khoá ở vị trí kế tiếp của mức cũ ứng với mức `depth` (xem [`REUSE_LOOKAHEAD`]):
    /// `(mức cũ, chỉ số trong danh sách con của nó, mục cũ)`.
    fn candidate(&mut self, depth: usize, key: SegmentKey) -> Option<(OldLevel, usize, Child)> {
        let open = &self.stack[depth];
        let level = open.old?;
        let list: &[Child] = match level {
            OldLevel::Root => &self.prev.as_ref()?.root,
            OldLevel::Node(index) => &self.nodes[index].children,
        };
        let from = open.cursor;
        let found = list
            .get(from..)?
            .iter()
            .take(REUSE_LOOKAHEAD)
            .position(|c| c.key == key)?;
        let at = from + found;
        let old = list[at];
        self.stack[depth].cursor = at + 1;
        Some((level, at, old))
    }

    /// Ô mới (hoặc ô rảnh) cho một segment vừa mở.
    fn alloc(&mut self, content: &Arc<DisplayList>) -> usize {
        let node = Node {
            content: Some(Arc::clone(content)),
            loose: None,
            bounds: None,
            duplicates: 0,
            children: Vec::new(),
        };
        match self.free.pop() {
            Some(index) => {
                let cell = &mut self.nodes[index];
                // Giữ dung lượng Vec con của ô rảnh (đã rỗng).
                let children = std::mem::take(&mut cell.children);
                *cell = Node { children, ..node };
                self.reused_in[index] = 0;
                index
            }
            None => {
                self.nodes.push(node);
                self.reused_in.push(0);
                self.nodes.len() - 1
            }
        }
    }

    fn push_child(&mut self, depth: usize, child: Child) {
        match self.stack[depth].node {
            Some(parent) => self.nodes[parent].children.push(child),
            None => self.push_root(child, false),
        }
    }

    /// Thêm một mục gốc. `in_place`: mục giống hệt mục cùng chỉ số của gốc cũ.
    fn push_root(&mut self, child: Child, in_place: bool) {
        if self.root_lazy {
            if in_place {
                self.root_len += 1;
                return;
            }
            // Mục đầu tiên khác gốc cũ: chép phần đầu giống hệt rồi ghi bình thường.
            self.root_lazy = false;
            self.root.clear();
            if let Some(prev) = &self.prev {
                self.root.extend_from_slice(&prev.root[..self.root_len]);
            }
        }
        self.root.push(child);
        self.root_len += 1;
    }

    /// Một lệnh rời (hình, chữ, viewport) của mức đang mở, với biên đã cắt theo clip của nó (`None`:
    /// không phủ pixel nào, vd. bị bỏ hoặc chữ toàn khoảng trắng). Lệnh không phủ pixel vẫn đếm vào vị
    /// trí của segment đứng sau nó.
    pub(crate) fn leaf(&mut self, ink: Option<PixelBox>) {
        if let Some(open) = self.stack.last_mut() {
            open.loose_count += 1;
            open.loose = union_opt(open.loose, ink);
            open.bounds = union_opt(open.bounds, ink);
        }
    }

    /// Một nhóm clip của mức đang mở (gọi cả khi vùng giao rỗng và bộ vẽ bỏ qua nội dung nhóm): để biết
    /// mức có phần rời hay không mà không phải duyệt lại list.
    pub(crate) fn clip_group(&mut self) {
        if let Some(open) = self.stack.last_mut() {
            open.clips = true;
        }
    }

    /// Đóng segment đang mở (chỉ segment mà `enter` trả `true`).
    pub(crate) fn leave(&mut self) {
        debug_assert!(self.stack.len() > 1, "leave không khớp enter");
        let Some(open) = self.stack.pop() else {
            return;
        };
        let Some(index) = open.node else {
            // Gốc bị đóng nhầm: đặt lại để `finish` vẫn có gốc.
            self.stack.push(open);
            return;
        };
        let children = &self.nodes[index].children;
        let own = match open.old {
            // Cùng dãy khoá với mức cũ tương ứng: cùng số khoá trùng.
            Some(OldLevel::Node(old)) if same_keys(&self.nodes[old].children, children) => {
                self.nodes[old].duplicates
            }
            _ => duplicate_keys(children),
        };
        let branch = own.saturating_add(open.duplicates);
        let node = &mut self.nodes[index];
        node.loose = open.loose;
        node.bounds = open.bounds;
        node.duplicates = own;
        if let Some(parent) = self.stack.last_mut() {
            parent.bounds = union_opt(parent.bounds, open.bounds);
            parent.duplicates = parent.duplicates.saturating_add(branch);
            // Mục của segment này là mục cuối của mức cha (mọi mục ghi sau `enter` nằm ở mức con).
            let siblings = match parent.node {
                Some(parent) => &mut self.nodes[parent].children,
                None => &mut self.root,
            };
            if let Some(entry) = siblings.last_mut() {
                debug_assert_eq!(
                    entry.node, index,
                    "mục cuối của mức cha không phải segment này"
                );
                entry.duplicates = branch;
            }
        }
    }

    /// Một ảnh đã vẽ, và vùng pixel của đích phụ thuộc texture của nó: hộp của chính ảnh, hoặc hộp của viewport chứa nó.
    /// Gọi cho MỌI ảnh đã vẽ, kể cả trong nhánh dùng lại và trong viewport; độc lập với [`Self::leaf`].
    pub(crate) fn image(&mut self, texture: TextureHandle, area: PixelBox) {
        debug_assert!(self.env.is_some(), "image ngoài begin/finish");
        self.drawn.insert(texture, area);
    }

    /// `texture` đổi nội dung, hỏng hoặc bị huỷ từ khung trước. Dấu giữ tới lần `finish` kế tiếp, dù lần thử này có lỗi
    /// trước khi vẽ (WP-IMG D3).
    pub(crate) fn texture_changed(&mut self, texture: TextureHandle) {
        #[cfg(test)]
        if mutated(Mutation::NoTextureDamage) {
            return;
        }
        self.shown.mark(texture);
    }

    /// Một ô 3D nhìn thấy được và vùng pixel của đích phụ thuộc nó. Gọi ở mọi nơi như [`Self::image`]; độc lập với
    /// [`Self::leaf`]. Ô được coi là bị bỏ (0 mẫu) tới khi [`Self::cell_samples`] báo số mẫu.
    pub(crate) fn cell(&mut self, scene: &Scene3dPrimitive, area: PixelBox) -> CellId {
        debug_assert!(self.env.is_some(), "cell ngoài begin/finish");
        self.cells_drawn.insert(scene, area)
    }

    /// Số mẫu mà ô `cell` của khung đang ghi thực nhận, báo trước [`Self::finish`].
    pub(crate) fn cell_samples(&mut self, cell: CellId, samples: u32) {
        debug_assert!(self.env.is_some(), "cell_samples ngoài begin/finish");
        self.cells_drawn.set_samples(cell, samples);
    }

    /// `mesh` đổi trạng thái từ khung trước, tức ảnh của mọi ô vẽ nó đổi. Dấu giữ như [`Self::texture_changed`].
    pub(crate) fn mesh_changed(&mut self, mesh: MeshHandle) {
        #[cfg(test)]
        if mutated(Mutation::NoMeshDamage) {
            return;
        }
        self.cells_shown.mark(mesh);
    }

    /// Bỏ bản ghi (lần thử ở mức đo `Off` không ghi) và bảng số clip: khung ghi kế tiếp là toàn khung.
    pub(crate) fn forget(&mut self) {
        self.prev = None;
        self.env = None;
        self.nodes.clear();
        self.reused_in.clear();
        self.free.clear();
        self.root.clear();
        self.root_len = 0;
        self.root_lazy = false;
        self.displaced.clear();
        self.shown.clear();
        self.drawn.clear();
        self.cells_shown.clear();
        self.cells_drawn.clear();
        self.stack.clear();
        self.clips.clear();
    }

    /// Kết thúc khung của `list` (đúng list vừa ghi), tính damage so với khung trước rồi lưu bản ghi của
    /// khung này.
    pub(crate) fn finish(&mut self, list: &DisplayList, events: FrameEvents) -> Damage {
        debug_assert_eq!(self.stack.len(), 1, "enter/leave không cân");
        let Some(env) = self.env.take() else {
            debug_assert!(false, "finish không có begin");
            self.forget();
            return Damage::default();
        };
        self.clips.finish();
        let root = self.stack.drain(..).next().unwrap_or_default();
        let root_loose = root.loose;
        let physical = env.physical;
        let prev = self.prev.take();
        // Gốc không có lệnh rời ở cả hai khung (bộ khung cũ rỗng; khung này bộ vẽ không báo lá hay nhóm
        // clip nào ở gốc): phần rời bằng nhau, khỏi quét cả list.
        let root_has_loose = root.loose_count > 0 || root.clips;
        debug_assert_eq!(
            root_has_loose,
            list.iter().any(|p| !matches!(p, Primitive::Segment(_))),
            "bộ vẽ không báo đủ lá/nhóm clip của gốc"
        );
        let root_same = prev.as_ref().is_some_and(|p| {
            (p.root_skeleton.is_empty() && !root_has_loose) || loose_eq(&p.root_skeleton, list)
        });
        let reason = match &prev {
            None => Some(FullReason::First),
            Some(p) if p.env.physical != env.physical => Some(FullReason::Resized),
            Some(p) if p.env.scale_bits != env.scale_bits => Some(FullReason::Scale),
            Some(p) if p.env.clear_bits != env.clear_bits => Some(FullReason::Clear),
            Some(p) if p.env.text != env.text => Some(FullReason::TextGeneration),
            Some(_) if events.atlas => Some(FullReason::Atlas),
            Some(p) if p.dropped => Some(FullReason::PreviousDropped),
            Some(_) if events.dropped => Some(FullReason::Dropped),
            Some(_) => None,
        };
        #[cfg(test)]
        let reason =
            reason.filter(|&r| r == FullReason::First || !mutated(Mutation::IgnoreFull(r)));
        // Node con trực tiếp của gốc cũ không được dùng lại: gom ngay trong lượt so gốc (khỏi một lượt
        // đọc riêng danh sách cũ), rồi trả về kho sau phép so.
        let mut pending = std::mem::take(&mut self.pending);
        // Gốc khung này: chưa chép gì thì là phần đầu của gốc cũ (giống hệt từng mục).
        let new_root: &[Child] = match &prev {
            Some(p) if self.root_lazy => &p.root[..self.root_len],
            _ => &self.root,
        };
        let mut diff = Diff {
            nodes: &self.nodes,
            stamps: &self.reused_in,
            frame: self.frame,
            rects: Vec::new(),
            merge: self.merge,
        };
        let root_keys_same = match (&prev, reason) {
            (Some(p), None) => diff.root(
                (&p.root, p.root_loose),
                (new_root, root_loose),
                &self.displaced,
                root_same,
                &mut pending,
            ),
            (Some(p), Some(_)) => {
                pending.extend(unkept(&p.root, &self.reused_in, self.frame));
                same_keys(&p.root, new_root)
            }
            (None, _) => false,
        };
        // Khoá trùng của cả khung: mức gốc (cùng dãy khoá với gốc cũ thì cùng số) cộng mọi nhánh con,
        // gồm cả nhánh dùng lại (mang số của mình). Một chỗ quyết định, không phụ thuộc đường ghép.
        let root_duplicates = match &prev {
            Some(p) if root_keys_same => p.root_duplicates,
            _ => duplicate_keys(new_root),
        };
        let duplicates = root_duplicates.saturating_add(root.duplicates);
        let duplicate_reason = (duplicates > 0).then_some(FullReason::DuplicateKeys);
        #[cfg(test)]
        let duplicate_reason = duplicate_reason.filter(|&r| !mutated(Mutation::IgnoreFull(r)));
        let damage = match reason.or(duplicate_reason) {
            Some(reason) => {
                drop(diff);
                Damage::full(reason, physical, duplicates)
            }
            None => {
                let changed = self.shown.changed_areas();
                diff.rects.extend_from_slice(&changed);
                let cells = self.cells_shown.changed_areas(&self.cells_drawn);
                #[cfg(test)]
                let cells = if mutated(Mutation::NoCellDamage) {
                    Vec::new()
                } else {
                    cells
                };
                diff.rects.extend(cells);
                Damage {
                    resource_rects: u32::try_from(changed.len()).unwrap_or(u32::MAX),
                    ..diff.into_damage(physical, duplicates)
                }
            }
        };
        // Bản ghi cũ được dọn ở `begin` kế tiếp.
        std::mem::swap(&mut self.shown, &mut self.drawn);
        std::mem::swap(&mut self.cells_shown, &mut self.cells_drawn);
        self.pending = pending;
        let (root_skeleton, root, mut spare) = match prev {
            Some(p) => {
                // Node của khung trước không được dùng lại thì trả về kho (giảm đếm `Arc` của chúng).
                self.release_pending();
                let skeleton = if root_same {
                    p.root_skeleton
                } else {
                    list.loose_skeleton()
                };
                if self.root_lazy {
                    // Gốc mới là phần đầu của gốc cũ: giữ luôn danh sách cũ, không chép.
                    let mut root = p.root;
                    root.truncate(self.root_len);
                    (skeleton, root, std::mem::take(&mut self.root))
                } else {
                    (skeleton, std::mem::take(&mut self.root), p.root)
                }
            }
            None => (
                list.loose_skeleton(),
                std::mem::take(&mut self.root),
                Vec::new(),
            ),
        };
        spare.clear();
        self.root = spare;
        self.root_lazy = false;
        self.prev = Some(Record {
            env,
            dropped: events.dropped || events.atlas,
            root,
            root_duplicates,
            root_loose,
            root_skeleton,
        });
        damage
    }

    /// Trả về kho các node trong `pending` (bản ghi cũ, không được khung này dùng lại) cùng mọi node con
    /// cháu của chúng, trừ nhánh được khung này dùng lại (tem bằng `frame`).
    fn release_pending(&mut self) {
        let mut pending = std::mem::take(&mut self.pending);
        while let Some(index) = pending.pop() {
            let node = &mut self.nodes[index];
            node.content = None;
            pending.extend(unkept(&node.children, &self.reused_in, self.frame));
            node.children.clear();
            self.free.push(index);
        }
        self.pending = pending;
    }

    /// Bản ghi khung trước: `(số segment, byte của kho node và các danh sách con)`. Không tính nội dung
    /// list (bản ghi chỉ giữ `Arc` tới nó) và bộ khung phần rời của gốc (cỡ theo số lệnh rời của gốc,
    /// không theo số segment).
    #[cfg(test)]
    pub(crate) fn recorded(&self) -> (usize, usize) {
        let Some(p) = &self.prev else {
            return (0, 0);
        };
        let child = std::mem::size_of::<Child>();
        let lists: usize = self.nodes.iter().map(|n| n.children.capacity()).sum();
        let bytes = self.nodes.capacity() * std::mem::size_of::<Node>()
            + self.reused_in.capacity() * std::mem::size_of::<u64>()
            + (lists + p.root.capacity() + self.root.capacity()) * child;
        (self.nodes.len() - self.free.len(), bytes)
    }
}

/// Phần rời (mọi lệnh không thuộc segment con, kể cả cấu trúc clip) của hai list có bằng nhau không.
/// Segment bị bỏ qua ở mọi tầng clip; viewport so nguyên khối (`==`, gồm cả segment bên trong nó).
fn loose_eq(a: &DisplayList, b: &DisplayList) -> bool {
    let not_segment = |p: &&Primitive| !matches!(p, Primitive::Segment(_));
    let mut left = a.iter().filter(not_segment);
    let mut right = b.iter().filter(not_segment);
    loop {
        match (left.next(), right.next()) {
            (None, None) => return true,
            (Some(Primitive::Clip(x)), Some(Primitive::Clip(y))) => {
                if x.shape() != y.shape() || !loose_eq(x.content(), y.content()) {
                    return false;
                }
            }
            (Some(Primitive::Clip(_)), Some(_)) | (Some(_), Some(Primitive::Clip(_))) => {
                return false;
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// Một mức đang so: các segment con của mức và biên phần rời của mức.
type LevelRef<'a> = (&'a [Child], Option<PixelBox>);

/// Đo stack (chỉ test): các hàm đệ quy theo độ sâu segment (`Gpu::add_list`, [`Diff::level`]) ghi địa
/// chỉ thấp nhất của stack mà chúng chạm tới, để đo stack cần thêm mỗi tầng (`MAX_SEGMENT_DEPTH`).
#[cfg(test)]
pub(crate) mod stack_probe {
    use std::cell::Cell;

    thread_local! {
        static LOWEST: Cell<usize> = const { Cell::new(usize::MAX) };
    }

    /// Ghi địa chỉ một biến cục bộ của chính hàm này (khung ngay dưới khung người gọi, nên lệch một
    /// khoảng cố định so với stack của người gọi).
    #[inline(never)]
    pub(crate) fn note() {
        let marker = 0_u8;
        let at = std::ptr::from_ref(std::hint::black_box(&marker)).addr();
        LOWEST.with(|lowest| lowest.set(lowest.get().min(at)));
    }

    /// Địa chỉ thấp nhất đã ghi trên luồng này từ lần gọi trước (`usize::MAX` nếu chưa ghi), rồi đặt lại.
    // Chỉ test dùng luồng gọi; wasm32 không có luồng nên không ai gọi (ADR 0018).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn take() -> usize {
        LOWEST.with(|lowest| lowest.replace(usize::MAX))
    }
}

/// Phép so hai bản ghi. Không quyết toàn khung vì khoá trùng (việc của `finish`); khi khoá trùng thì
/// vẫn ghép một-một (mỗi mục cũ nhiều nhất một mục mới), nên damage vẫn phủ pixel đổi.
struct Diff<'a> {
    nodes: &'a [Node],
    /// Tem "đã dùng lại" ([`DamageTracker`]) và khung đang ghi.
    stamps: &'a [u64],
    frame: u64,
    rects: Vec<PixelBox>,
    merge: MergeConfig,
}

impl Diff<'_> {
    /// Node `node` (bản ghi cũ) được khung đang ghi dùng lại.
    fn kept(&self, node: usize) -> bool {
        self.stamps.get(node) == Some(&self.frame)
    }

    fn push(&mut self, a: Option<PixelBox>, b: Option<PixelBox>) {
        #[cfg(test)]
        if mutated(Mutation::NoOldBounds) {
            self.rects.extend(b);
            return;
        }
        self.rects.extend(a);
        if b != a {
            self.rects.extend(b);
        }
    }

    /// So mức gốc; trả `true` nếu hai gốc có cùng dãy khoá theo đúng thứ tự. Gốc giữ độ dài thì chỉ so
    /// các mục `displaced` ([`DamageTracker::displaced`]): mục khác là nhánh dùng lại nguyên ở đúng chỉ số
    /// và đúng vị trí so với phần rời (cùng khoá, cùng node, node đã có tem dùng lại), nên phép so
    /// theo vị trí của mọi mức ([`Self::level`]) cũng không damage và không trả node gì cho chúng. Gặp
    /// khoá khác thì so cả gốc như mọi mức. Node của mục cũ không được dùng lại gom vào `release`.
    fn root(
        &mut self,
        old: LevelRef<'_>,
        new: LevelRef<'_>,
        displaced: &[usize],
        loose_same: bool,
        release: &mut Vec<usize>,
    ) -> bool {
        let ((old_children, old_loose), (new_children, new_loose)) = (old, new);
        if old_children.len() == new_children.len() {
            #[cfg(debug_assertions)]
            for (index, (a, b)) in old_children.iter().zip(new_children).enumerate() {
                if displaced.binary_search(&index).is_err() {
                    debug_assert!(
                        a.node == b.node && a.slot == b.slot && self.kept(a.node),
                        "mục gốc {index} không có trong `displaced` nhưng không phải nhánh dùng lại tại chỗ"
                    );
                }
            }
            let (mark, released) = (self.rects.len(), release.len());
            if !loose_same {
                self.push(old_loose, new_loose);
            }
            let mut same = true;
            for &index in displaced {
                let (a, b) = (old_children[index], new_children[index]);
                if a.key != b.key {
                    same = false;
                    break;
                }
                if !self.kept(a.node) {
                    release.push(a.node);
                }
                self.pair(a, b, loose_same, false);
            }
            if same {
                return true;
            }
            self.rects.truncate(mark);
            release.truncate(released);
        }
        self.level(old, new, loose_same, Some(release))
    }

    /// So một mức; trả `true` nếu hai mức có cùng dãy khoá theo đúng thứ tự. `loose_same`: phần rời của
    /// hai mức bằng nhau. `release`: nơi gom node của các mục cũ không được dùng lại (chỉ mức gốc, trong
    /// cùng lượt đọc danh sách cũ).
    fn level(
        &mut self,
        old: LevelRef<'_>,
        new: LevelRef<'_>,
        loose_same: bool,
        mut release: Option<&mut Vec<usize>>,
    ) -> bool {
        #[cfg(test)]
        stack_probe::note();
        let ((old, old_loose), (new, new_loose)) = (old, new);
        if !loose_same {
            self.push(old_loose, new_loose);
        }
        // Số mục cũ đầu dãy đã gom vào `release`.
        let mut released = 0;
        // Đường nhanh: cùng dãy khoá theo đúng thứ tự thì ghép theo vị trí (ghép một-một, nên damage
        // đúng cả khi khoá trùng; toàn khung vì khoá trùng do `finish` quyết). Ghép ngay trong lượt kiểm
        // khoá; gặp khoá khác thì bỏ phần đã ghép và ghép lại theo khoá.
        if old.len() == new.len() {
            let mark = self.rects.len();
            let mut positional = true;
            for (&a, &b) in old.iter().zip(new) {
                if a.key != b.key {
                    positional = false;
                    break;
                }
                if !self.kept(a.node)
                    && let Some(release) = release.as_deref_mut()
                {
                    release.push(a.node);
                }
                released += 1;
                self.pair(a, b, loose_same, false);
            }
            if positional {
                return true;
            }
            self.rects.truncate(mark);
        }
        if let Some(release) = release {
            release.extend(unkept(&old[released..], self.stamps, self.frame));
        }
        // Ghép theo khoá. Khoá trùng: mục cũ đầu tiên của khoá; mục mới cùng khoá đến sau (mục cũ đã
        // ghép) coi như chỉ có ở khung này, mục cũ cùng khoá đến sau coi như chỉ có ở khung trước.
        let mut by_key: HashMap<SegmentKey, usize> = HashMap::new();
        for (ordinal, child) in old.iter().enumerate() {
            by_key.entry(child.key).or_insert(ordinal);
        }
        let mut matched_old = vec![false; old.len()];
        // (vị trí trong dãy cũ, segment mới) theo thứ tự mới.
        let mut pairs = Vec::new();
        for &child in new {
            match by_key.get(&child.key) {
                Some(&ordinal) if !matched_old[ordinal] => {
                    matched_old[ordinal] = true;
                    pairs.push((ordinal, child));
                }
                _ => self.push(None, self.nodes[child.node].bounds),
            }
        }
        for (child, matched) in old.iter().zip(&matched_old) {
            if !matched {
                self.push(self.nodes[child.node].bounds, None);
            }
        }
        let ordinals: Vec<usize> = pairs.iter().map(|&(ordinal, _)| ordinal).collect();
        let stays = longest_increasing(&ordinals);
        for (&(ordinal, child), stays) in pairs.iter().zip(stays) {
            self.pair(old[ordinal], child, loose_same, !stays);
        }
        false
    }

    /// So segment cũ `a` với segment mới `b` cùng khoá.
    fn pair(&mut self, a: Child, b: Child, loose_same: bool, moved: bool) {
        let shifted = loose_same && a.slot != b.slot;
        // Cùng node: nhánh được dùng lại nguyên (cùng nội dung, cùng clip), khỏi đọc kho.
        if a.node == b.node && !moved && !shifted {
            return;
        }
        let nodes = self.nodes;
        let (x, y) = (&nodes[a.node], &nodes[b.node]);
        if moved || shifted || !same_clip(a.clip, b.clip) {
            self.push(x.bounds, y.bounds);
            return;
        }
        // Cùng địa chỉ nội dung (cả hai node còn giữ `Arc` của mình): cùng nội dung.
        if a.content == b.content {
            return;
        }
        let (Some(p), Some(q)) = (&x.content, &y.content) else {
            // Không xảy ra (node đang dùng luôn có nội dung); thận trọng: cả hai nhánh.
            self.push(x.bounds, y.bounds);
            return;
        };
        if p == q {
            return;
        }
        let same = loose_eq(p, q);
        self.level((&x.children, x.loose), (&y.children, y.loose), same, None);
    }

    /// Damage từng phần; `duplicate_keys`: số khoá trùng của khung (chỉ khác 0 dưới đột biến test bỏ
    /// điều kiện `DuplicateKeys`).
    fn into_damage(self, physical: (u32, u32), duplicate_keys: u32) -> Damage {
        let Some(frame) = PixelBox::full(physical) else {
            return Damage::default();
        };
        let mut rects: Vec<PixelBox> = self
            .rects
            .into_iter()
            .filter_map(|r| r.intersect(frame))
            .collect();
        rects.sort_unstable();
        rects.dedup();
        let px = union_area(&rects);
        let merged = merge::merge_regions(&rects, frame, self.merge);
        let px_merged = union_area(&merged);
        Damage {
            full: None,
            #[cfg(test)]
            raw: rects,
            rects: merged,
            px,
            px_merged,
            duplicate_keys,
            resource_rects: 0,
        }
    }
}

/// Hai mức có cùng dãy khoá theo đúng thứ tự.
fn same_keys(a: &[Child], b: &[Child]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.key == y.key)
}

/// ĐIỂM DUY NHẤT định nghĩa khoá trùng (ADR 0017 QĐ-8, "khoá trùng trong một mức"): số segment của một
/// mức có khoá đã gặp ở một segment đứng trước nó trong cùng mức (bằng số segment trừ số khoá khác
/// nhau). Mức là gốc list hoặc nội dung một segment; segment trong nhóm clip thuộc mức chứa nhóm đó. Chỉ
/// gồm segment bộ vẽ ghi (không có nội dung viewport, không có nhóm clip nằm ngoài đích mà bộ vẽ bỏ qua).
/// Là hàm của riêng dãy khoá: cùng dãy khoá thì cùng số, nên mức giữ nguyên dãy khoá dùng lại số đã đếm.
fn duplicate_keys(children: &[Child]) -> u32 {
    // Dãy khoá tăng ngặt (thường gặp: khoá theo thứ tự dựng) thì không trùng, khỏi cấp phát.
    if children.windows(2).all(|w| w[0].key < w[1].key) {
        return 0;
    }
    let mut keys: Vec<SegmentKey> = children.iter().map(|c| c.key).collect();
    keys.sort_unstable();
    let repeats = keys.windows(2).filter(|w| w[0] == w[1]).count();
    u32::try_from(repeats).unwrap_or(u32::MAX)
}

/// Đánh dấu một dãy con tăng dài nhất của `seq` (các giá trị khác nhau): `true` là phần tử nằm trong dãy
/// con đó. O(n log n).
fn longest_increasing(seq: &[usize]) -> Vec<bool> {
    let mut tails: Vec<usize> = Vec::new();
    let mut prev = vec![usize::MAX; seq.len()];
    for (i, &value) in seq.iter().enumerate() {
        let at = tails.partition_point(|&t| seq[t] < value);
        if at > 0 {
            prev[i] = tails[at - 1];
        }
        if at == tails.len() {
            tails.push(i);
        } else {
            tails[at] = i;
        }
    }
    let mut keep = vec![false; seq.len()];
    let mut at = tails.last().copied();
    while let Some(i) = at {
        keep[i] = true;
        at = (prev[i] != usize::MAX).then_some(prev[i]);
    }
    keep
}

/// Số pixel của hợp các hình (quét theo `x`, cây đoạn trên `y` đã nén). O(n log n).
pub(crate) fn union_area(rects: &[PixelBox]) -> u64 {
    if rects.is_empty() {
        return 0;
    }
    let mut ys: Vec<i64> = rects.iter().flat_map(|r| [r.y0, r.y1]).collect();
    ys.sort_unstable();
    ys.dedup();
    let index = |y: i64| ys.partition_point(|&v| v < y);
    let mut events: Vec<(i64, i32, usize, usize)> = Vec::with_capacity(rects.len() * 2);
    for r in rects {
        let (lo, hi) = (index(r.y0), index(r.y1));
        events.push((r.x0, 1, lo, hi));
        events.push((r.x1, -1, lo, hi));
    }
    events.sort_unstable();
    let segments = ys.len() - 1;
    let mut tree = CoverTree {
        count: vec![0; 4 * segments.max(1)],
        covered: vec![0; 4 * segments.max(1)],
        ys: &ys,
    };
    let mut area: u64 = 0;
    let mut last_x = events[0].0;
    for (x, delta, lo, hi) in events {
        let width = u64::try_from(x.saturating_sub(last_x)).unwrap_or(0);
        area = area.saturating_add(tree.covered[1].saturating_mul(width));
        last_x = x;
        if lo < hi {
            tree.update(1, 0, segments, lo, hi, delta);
        }
    }
    area
}

/// Cây đoạn đếm độ phủ trên các khoảng `y` nén: `covered[node]` là độ dài đang được phủ.
struct CoverTree<'a> {
    count: Vec<i32>,
    covered: Vec<u64>,
    ys: &'a [i64],
}

impl CoverTree<'_> {
    /// Cộng `delta` cho các khoảng `[lo, hi)` trong nút `node` phủ `[left, right)`.
    fn update(&mut self, node: usize, left: usize, right: usize, lo: usize, hi: usize, delta: i32) {
        if hi <= left || right <= lo {
            return;
        }
        if lo <= left && right <= hi {
            self.count[node] += delta;
        } else {
            let mid = (left + right) / 2;
            self.update(node * 2, left, mid, lo, hi, delta);
            self.update(node * 2 + 1, mid, right, lo, hi, delta);
        }
        self.covered[node] = if self.count[node] > 0 {
            u64::try_from(self.ys[right] - self.ys[left]).unwrap_or(u64::MAX)
        } else if right - left == 1 {
            0
        } else {
            self.covered[node * 2].saturating_add(self.covered[node * 2 + 1])
        };
    }
}

/// Chỉ test: đột biến có chủ đích (theo luồng), để chứng minh test damage đỏ khi thiếu một phần của
/// thuật toán (cùng cách với `SUPPRESS_BUMP` của thế hệ chữ).
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mutation {
    None,
    /// Bỏ biên CŨ khỏi "cũ ∪ mới" (chỉ còn biên mới).
    NoOldBounds,
    /// Bỏ biên glyph: lệnh chữ không có biên.
    NoGlyphInk,
    /// Bỏ một điều kiện toàn khung (khung đó đi đường diff thường).
    IgnoreFull(FullReason),
    /// Dùng lại nhánh của khung trước cả khi môi trường đổi hoặc khung trước bỏ primitive.
    ReuseUnconditionally,
    /// Dùng lại nhánh cùng nội dung dù clip tại chỗ đặt đã đổi.
    ReuseIgnoresClip,
    /// Không nhận texture đổi nội dung.
    NoTextureDamage,
    /// Không nhận lưới 3D đổi trạng thái.
    NoMeshDamage,
    /// Không so ô 3D ngoài danh sách (lưới đổi, số mẫu đổi).
    NoCellDamage,
    /// Gộp vùng: bỏ cột pixel cuối của hình đầu ra đầu tiên (mất pixel biên).
    MergeDropsEdge,
    /// Gộp vùng: bỏ pha K (có thể ra hơn K hình).
    MergeIgnoresK,
    /// Gộp vùng: không sắp đầu vào, giữ thứ tự gặp (kết quả phụ thuộc thứ tự).
    MergeKeepsInputOrder,
    /// Gộp vùng: không kẹp đầu vào vào khung.
    MergeNoClamp,
    /// Gộp vùng: không bỏ hình rỗng/âm.
    MergeKeepsInvalid,
    /// Gộp vùng: đảo dấu so ngưỡng (gộp khi thừa `>=` ngưỡng).
    MergeThresholdInverted,
    /// Gộp vùng: so trần đầu vào với số hình hợp lệ TRƯỚC khử trùng (bản lặp làm vượt trần).
    MergeCountsDuplicates,
    /// Gộp vùng: pha K chọn cặp theo TỶ LỆ thừa (như pha ngưỡng) thay vì phần thừa tuyệt đối.
    MergeCountByRatio,
}

#[cfg(test)]
thread_local! {
    pub(crate) static MUTATION: std::cell::Cell<Mutation> = const { std::cell::Cell::new(Mutation::None) };
    /// Số lần luồng này gọi `quad_box` (kể cả qua `add_glyph_ink`): test kiểm mức `Off` không tính biên.
    pub(crate) static GEOMETRY_CALLS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn mutated(m: Mutation) -> bool {
    MUTATION.with(std::cell::Cell::get) == m
}

mod cells;
mod clips;
mod images;
pub(crate) mod merge;
#[cfg(test)]
pub(crate) mod model;
#[cfg(test)]
mod tests;
