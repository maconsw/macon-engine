//! Damage phía CPU (ADR 0017 QĐ-8, QĐ-10; WP E-D1): biên pixel của quad đã phát, bản ghi khung trước,
//! diff theo segment và các điều kiện rơi về toàn khung.
//!
//! E-D1 CHỈ BÁO damage (qua `FrameStats::{full_redraw, damage_rects, damage_px}`); cách vẽ không đổi,
//! mọi khung vẫn vẽ toàn bộ. Dữ liệu thuần: không `wgpu`/`winit`, không import `gpu`. Bộ vẽ (`gpu/draw.rs`)
//! gọi [`DamageTracker`] trong lúc dựng instance: mỗi quad nó phát ra đi qua [`quad_box`] (ĐIỂM DUY NHẤT
//! định nghĩa biên pixel của một primitive), nên biên damage là biên của chính các quad đã vẽ.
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
//! Các điều kiện toàn khung: [`FullReason`].

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::display_list::{DisplayList, Primitive, SegmentKey, SegmentPrimitive};
use crate::geometry::Color;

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
    /// Chưa có bản ghi khung trước (khung đầu, hoặc lần thử trước ở mức đo `Off` nên không ghi).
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
    /// Khoá segment trùng trong một mức, khi cần ghép theo khoá (dãy khoá của mức đó đổi).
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
    /// Các hình chữ nhật damage, đã cắt theo đích, chưa gộp (có thể chồng nhau).
    pub(crate) rects: Vec<PixelBox>,
    /// Số pixel của hợp các hình (mỗi pixel đếm một lần).
    pub(crate) px: u64,
    /// Số khoá segment trùng đã phát hiện (chỉ khi phải ghép theo khoá).
    pub(crate) duplicate_keys: u32,
}

impl Damage {
    /// Damage toàn khung của đích `physical`.
    fn full(reason: FullReason, physical: (u32, u32), duplicate_keys: u32) -> Self {
        let rects: Vec<PixelBox> = PixelBox::full(physical).into_iter().collect();
        let px = rects.first().map_or(0, |r| r.area());
        Self {
            full: Some(reason),
            rects,
            px,
            duplicate_keys,
        }
    }
}

/// Một segment trong bản ghi: một ô của kho node ([`DamageTracker`]), dùng lại giữa các khung. Nhánh
/// không đổi (cùng con trỏ nội dung, cùng clip, cùng vị trí) được chuyển NGUYÊN sang bản ghi khung sau:
/// không chép node, không tăng/giảm đếm `Arc`, không ghi lại gì bên trong nhánh. Những gì phép thử
/// dùng lại cần (địa chỉ nội dung, clip) nằm ở mục [`Child`] của mức cha, nên nhánh dùng lại ở gốc
/// không đọc node.
#[derive(Debug)]
struct Node {
    /// Giữ nội dung sống để so con trỏ an toàn (địa chỉ không bị dùng lại) và so phần rời với khung sau.
    /// `None`: ô rảnh.
    content: Option<Arc<DisplayList>>,
    /// Biên các lệnh rời của chính segment này.
    loose: Option<PixelBox>,
    /// Biên cả nhánh (lệnh rời của nó và mọi segment con cháu).
    bounds: Option<PixelBox>,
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
    /// Vùng clip (scissor) có hiệu lực tại chỗ đặt segment.
    clip: PixelBox,
    /// Chỉ số node trong kho.
    node: usize,
    /// Số lệnh rời của mức cha đứng trước segment này (vị trí so với phần rời).
    slot: u32,
    /// Chỉ ở bản ghi khung trước: nhánh này đã được khung đang ghi dùng lại (không trả về kho). Đặt ngay
    /// trên mục của mức cha để lượt trả node về kho không phải đọc kho node.
    kept: bool,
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
    loose: Option<PixelBox>,
    /// Biên cả mức (không dùng ở gốc: gốc không có node, nên nhánh dùng lại ở gốc khỏi đọc biên).
    bounds: Option<PixelBox>,
    /// Mức tương ứng ở bản ghi khung trước, nơi tìm nhánh dùng lại; `None`: không dùng lại.
    old: Option<OldLevel>,
    /// Segment con kế tiếp của `old` chưa được ghép.
    cursor: usize,
}

/// Bản ghi khung trước đủ để tính damage của khung sau.
#[derive(Debug)]
struct Record {
    env: FrameEnv,
    dropped: bool,
    /// Segment con trực tiếp của gốc list.
    root: Vec<Child>,
    /// Biên phần rời của gốc.
    root_loose: Option<PixelBox>,
    /// Phần rời của gốc list khung trước (bỏ segment, giữ cấu trúc clip): để so `==` với gốc khung sau.
    root_skeleton: DisplayList,
}

/// Damage của một bộ vẽ: kho node, bản ghi khung trước và bản ghi đang dựng. Bộ vẽ gọi `begin`, rồi
/// trong lúc dựng instance gọi `enter`/`leaf`/`leave` đúng thứ tự vẽ (chỉ ở lớp chính, không ở nội dung
/// viewport), rồi `finish`. `enter` trả `false` khi nhánh được dùng lại: bộ vẽ vẫn vẽ nhánh đó nhưng
/// không gọi gì của tracker bên trong nó (kể cả `leave`) và không tính biên.
#[derive(Debug, Default)]
pub(crate) struct DamageTracker {
    /// Kho node của bản ghi khung trước và bản ghi đang dựng; ô rảnh nằm trong `free`.
    nodes: Vec<Node>,
    free: Vec<usize>,
    prev: Option<Record>,
    /// Môi trường của khung đang ghi (`Some` giữa `begin` và `finish`).
    env: Option<FrameEnv>,
    /// Segment con trực tiếp của gốc khung đang ghi.
    root: Vec<Child>,
    stack: Vec<Open>,
    /// Chỗ tạm khi trả node về kho (không đệ quy).
    pending: Vec<usize>,
    /// Số nhánh được dùng lại từ khi tạo (chỉ test).
    #[cfg(test)]
    pub(crate) reused: u64,
}

impl DamageTracker {
    /// Bắt đầu ghi một khung có môi trường `env`. Nhánh của khung trước chỉ được dùng lại khi môi trường
    /// giữ nguyên và khung trước không bỏ primitive nào (ngân sách, atlas): khi đó biên của một nhánh
    /// chỉ phụ thuộc nội dung và clip của nó.
    pub(crate) fn begin(&mut self, env: FrameEnv) {
        if self.env.is_some() {
            // Khung trước chưa `finish` (vd. panic giữa chừng): node của nó lẫn vào kho, bỏ hết.
            self.forget();
        }
        let reuse = self
            .prev
            .as_ref()
            .is_some_and(|p| !p.dropped && p.env == env);
        #[cfg(test)]
        let reuse = reuse || (self.prev.is_some() && mutated(Mutation::ReuseUnconditionally));
        self.env = Some(env);
        self.root.clear();
        self.stack.clear();
        self.stack.push(Open {
            old: reuse.then_some(OldLevel::Root),
            ..Open::default()
        });
    }

    /// Mở segment `segment` đặt dưới vùng clip `clip`. Trả `false` nếu nhánh của nó được dùng lại
    /// nguyên từ khung trước (đã ghi xong, người gọi KHÔNG gọi `enter`/`leaf`/`leave` bên trong nó và
    /// không gọi `leave` cho nó); `true` thì người gọi ghi nội dung rồi gọi `leave`.
    pub(crate) fn enter(&mut self, segment: &SegmentPrimitive, clip: PixelBox) -> bool {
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
            kept: false,
        };
        let old = self.candidate(depth, child.key);
        if let Some((level, at, old)) = old {
            #[cfg(test)]
            let same_clip = old.clip == clip || mutated(Mutation::ReuseIgnoresClip);
            #[cfg(not(test))]
            let same_clip = old.clip == clip;
            // Mục cũ còn trong bản ghi khung trước nên node của nó còn giữ `Arc`: địa chỉ bằng nhau là
            // cùng nội dung.
            if same_clip && old.content == child.content {
                match level {
                    OldLevel::Root => {
                        if let Some(prev) = self.prev.as_mut() {
                            prev.root[at].kept = true;
                        }
                    }
                    OldLevel::Node(parent) => self.nodes[parent].children[at].kept = true,
                }
                child.node = old.node;
                self.push_child(depth, child);
                // Gốc không cần biên cả mức: khỏi đọc node.
                if self.stack[depth].node.is_some() {
                    let bounds = self.nodes[old.node].bounds;
                    let open = &mut self.stack[depth];
                    open.bounds = union_opt(open.bounds, bounds);
                }
                #[cfg(test)]
                {
                    self.reused += 1;
                }
                return false;
            }
        }
        child.node = self.alloc(segment.content());
        self.push_child(depth, child);
        self.stack.push(Open {
            node: Some(child.node),
            old: old.map(|(_, _, old)| OldLevel::Node(old.node)),
            ..Open::default()
        });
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
            children: Vec::new(),
        };
        match self.free.pop() {
            Some(index) => {
                let cell = &mut self.nodes[index];
                // Giữ dung lượng Vec con của ô rảnh (đã rỗng).
                let children = std::mem::take(&mut cell.children);
                *cell = Node { children, ..node };
                index
            }
            None => {
                self.nodes.push(node);
                self.nodes.len() - 1
            }
        }
    }

    fn push_child(&mut self, depth: usize, child: Child) {
        match self.stack[depth].node {
            Some(parent) => self.nodes[parent].children.push(child),
            None => self.root.push(child),
        }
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
        let node = &mut self.nodes[index];
        node.loose = open.loose;
        node.bounds = open.bounds;
        if let Some(parent) = self.stack.last_mut() {
            parent.bounds = union_opt(parent.bounds, open.bounds);
        }
    }

    /// Bỏ bản ghi (lần thử ở mức đo `Off` không ghi): khung ghi kế tiếp là toàn khung.
    pub(crate) fn forget(&mut self) {
        self.prev = None;
        self.env = None;
        self.nodes.clear();
        self.free.clear();
        self.root.clear();
        self.stack.clear();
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
        let root = self.stack.drain(..).next().unwrap_or_default();
        let root_loose = root.loose;
        let physical = env.physical;
        let prev = self.prev.take();
        // Gốc không có lệnh rời ở cả hai khung (bộ khung cũ rỗng, list mới không có lệnh nào ngoài
        // segment): phần rời bằng nhau, khỏi quét cả list (đếm sẵn trong `DisplayList`, O(1)).
        let root_same = prev.as_ref().is_some_and(|p| {
            (p.root_skeleton.is_empty() && !list.has_loose()) || loose_eq(&p.root_skeleton, list)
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
        let damage = match (&prev, reason) {
            (Some(p), None) => {
                let mut diff = Diff {
                    nodes: &self.nodes,
                    rects: Vec::new(),
                    duplicates: 0,
                };
                diff.level(
                    (&p.root, p.root_loose),
                    (&self.root, root_loose),
                    root_same,
                    Some(&mut pending),
                );
                if diff.duplicates > 0 {
                    Damage::full(FullReason::DuplicateKeys, physical, diff.duplicates)
                } else {
                    diff.into_damage(physical)
                }
            }
            (prev, reason) => {
                if let Some(p) = prev {
                    pending.extend(unkept(&p.root));
                }
                Damage::full(reason.unwrap_or(FullReason::First), physical, 0)
            }
        };
        self.pending = pending;
        let (root_skeleton, mut spare) = match prev {
            Some(p) => {
                // Node của khung trước không được dùng lại thì trả về kho (giảm đếm `Arc` của chúng).
                self.release_pending();
                let skeleton = if root_same {
                    p.root_skeleton
                } else {
                    list.loose_skeleton()
                };
                (skeleton, p.root)
            }
            None => (list.loose_skeleton(), Vec::new()),
        };
        spare.clear();
        let root = std::mem::replace(&mut self.root, spare);
        self.prev = Some(Record {
            env,
            dropped: events.dropped || events.atlas,
            root,
            root_loose,
            root_skeleton,
        });
        damage
    }

    /// Trả về kho các node trong `pending` (bản ghi cũ, không được khung này dùng lại) cùng mọi node con
    /// cháu của chúng, trừ nhánh được khung này dùng lại (`kept`).
    fn release_pending(&mut self) {
        let mut pending = std::mem::take(&mut self.pending);
        while let Some(index) = pending.pop() {
            let node = &mut self.nodes[index];
            node.content = None;
            pending.extend(unkept(&node.children));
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

/// Node của các mục (bản ghi cũ) không được khung đang ghi dùng lại.
fn unkept(children: &[Child]) -> impl Iterator<Item = usize> + '_ {
    children.iter().filter(|c| !c.kept).map(|c| c.node)
}

/// Một mức đang so: các segment con của mức và biên phần rời của mức.
type LevelRef<'a> = (&'a [Child], Option<PixelBox>);

struct Diff<'a> {
    nodes: &'a [Node],
    rects: Vec<PixelBox>,
    duplicates: u32,
}

impl Diff<'_> {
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

    /// So một mức. `loose_same`: phần rời của hai mức bằng nhau. `release`: nơi gom node của các mục cũ
    /// không được dùng lại (chỉ mức gốc, trong cùng lượt đọc danh sách cũ).
    fn level(
        &mut self,
        old: LevelRef<'_>,
        new: LevelRef<'_>,
        loose_same: bool,
        mut release: Option<&mut Vec<usize>>,
    ) {
        let ((old, old_loose), (new, new_loose)) = (old, new);
        if !loose_same {
            self.push(old_loose, new_loose);
        }
        // Số mục cũ đầu dãy đã gom vào `release`.
        let mut released = 0;
        // Đường nhanh: cùng dãy khoá theo đúng thứ tự thì ghép theo vị trí (đúng cả khi khoá trùng).
        // Ghép ngay trong lượt kiểm khoá; gặp khoá khác thì bỏ phần đã ghép và ghép lại theo khoá.
        if old.len() == new.len() {
            let mark = (self.rects.len(), self.duplicates);
            let mut positional = true;
            for (&a, &b) in old.iter().zip(new) {
                if a.key != b.key {
                    positional = false;
                    break;
                }
                if !a.kept
                    && let Some(release) = release.as_deref_mut()
                {
                    release.push(a.node);
                }
                released += 1;
                self.pair(a, b, loose_same, false);
            }
            if positional {
                return;
            }
            self.rects.truncate(mark.0);
            self.duplicates = mark.1;
        }
        if let Some(release) = release {
            release.extend(unkept(&old[released..]));
        }
        // Ghép theo khoá.
        let mut by_key: HashMap<SegmentKey, usize> = HashMap::new();
        for (ordinal, child) in old.iter().enumerate() {
            match by_key.entry(child.key) {
                Entry::Vacant(slot) => {
                    slot.insert(ordinal);
                }
                Entry::Occupied(_) => self.duplicates += 1,
            }
        }
        let mut seen: HashSet<SegmentKey> = HashSet::new();
        let mut matched_old = vec![false; old.len()];
        // (vị trí trong dãy cũ, segment mới) theo thứ tự mới.
        let mut pairs = Vec::new();
        for &child in new {
            if !seen.insert(child.key) {
                self.duplicates += 1;
                continue;
            }
            match by_key.get(&child.key) {
                Some(&ordinal) => {
                    matched_old[ordinal] = true;
                    pairs.push((ordinal, child));
                }
                None => self.push(None, self.nodes[child.node].bounds),
            }
        }
        if self.duplicates > 0 {
            return; // khung sẽ là toàn khung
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
        if moved || shifted || a.clip != b.clip {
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

    fn into_damage(self, physical: (u32, u32)) -> Damage {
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
        Damage {
            full: None,
            rects,
            px,
            duplicate_keys: 0,
        }
    }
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

#[cfg(test)]
pub(crate) mod model;
#[cfg(test)]
mod tests;
