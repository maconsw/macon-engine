//! Display list: dữ liệu thuần mô tả những gì cần vẽ, theo đơn vị logic (dp).
//!
//! Không phụ thuộc `wgpu`/`winit`; renderer đổi sang pixel vật lý khi vẽ.
//!
//! # Primitive được hỗ trợ và giới hạn
//! [`Primitive::Rect`] (bo góc, viền), [`Primitive::Text`], [`Primitive::Viewport`],
//! [`Primitive::Clip`] (nhóm clip hình chữ nhật, lồng nhau) và [`Primitive::Segment`] (nhóm lệnh có
//! khoá, dùng lại được giữa các khung; vẽ y như nội dung đặt tại chỗ). Glyph màu bitmap/COLR v0 (emoji CBDT, sbix)
//! được vẽ bằng atlas RGBA; COLR v1 và SVG KHÔNG vẽ được (không vẽ, được đếm trong
//! `Diagnostics::glyphs_unsupported`). CHƯA hỗ trợ: ảnh/texture của ứng dụng, đường (path), gradient,
//! đổ bóng, clip bo góc/path, blur, độ trong suốt cho cả nhóm, vẽ wgpu thô. Viewport lồng trong viewport bị bỏ qua
//! (chỉ một tầng) và được đếm ở `Diagnostics::viewports_skipped`. Thứ tự vẽ là thứ tự thêm vào list.
//!
//! # Cái bị bỏ thì đi đâu
//! Không có primitive nào bị bỏ im lặng: glyph/viewport/hình bị bỏ vì giới hạn được đếm trong
//! [`crate::Diagnostics`] (đọc qua `OffscreenRenderer::resource_stats`), và bộ vẽ offscreen trả
//! [`crate::Error`] khi vượt ngân sách hoặc mất glyph. Đường cửa sổ không có kênh lỗi theo khung nên
//! chỉ đếm; nó chưa lộ `Diagnostics` ra `Context` (giới hạn đã biết).

use std::sync::Arc;

use crate::error::Error;
use crate::geometry::{Color, Point, Rect};
use crate::text::{Span, TextLayoutError, TextStyle};

/// Độ sâu lồng tối đa của [`ClipGroup`] (đề xuất ban đầu, chưa đo). Nhóm sâu hơn bị từ chối khi dựng.
pub const MAX_CLIP_DEPTH: usize = 16;

/// Độ sâu lồng [`SegmentPrimitive`] tối đa mà bộ vẽ vẽ. Segment nằm thẳng trong list gốc (hoặc trong nhóm
/// clip của gốc) có độ sâu 1; segment trong nội dung một segment độ sâu `d` có độ sâu `d + 1`; nhóm clip
/// không tăng độ sâu; nội dung viewport tính lại từ 0 (lớp riêng, như độ sâu clip).
///
/// Segment sâu hơn trần KHÔNG được vẽ (cả nội dung của nó), không panic: mỗi segment như vậy (segment
/// ngoài cùng vượt trần, không tính các tầng bên trong nó) cộng một vào `Diagnostics::segments_too_deep`
/// ở mỗi lần vẽ. List vẫn dựng được với độ sâu bất kỳ: huỷ, so sánh (`==`) và duyệt (`iter_flat`) list
/// không đệ quy theo độ sâu segment nên không tràn stack.
///
/// Lý do chọn 64: bộ vẽ duyệt segment bằng đệ quy (mỗi tầng một khung `add_list`, cộng một khung so damage
/// khi nhánh đổi), nên stack cần tăng tuyến tính theo độ sâu: đo được khoảng 2,8 KiB mỗi tầng ở bản debug
/// và 0,7 KiB ở bản release (Linux x86-64). Vẽ không trần thì tràn stack 1 MiB (cỡ luồng chính Windows)
/// từ khoảng 357 tầng ở debug và 1 365 tầng ở release. 64 tầng ở cả gốc lẫn một viewport (độ sâu tính
/// riêng) dùng khoảng 360 KiB ở debug, còn dư gần ba lần trên stack 1 MiB. Cách đo:
/// `changes/E-D1.md`. Cây widget thật hiếm khi sâu quá vài chục tầng.
pub const MAX_SEGMENT_DEPTH: usize = 64;

/// Viền hình chữ nhật, nằm bên trong cạnh của `rect`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Border {
    /// Độ dày (dp).
    pub width: f32,
    /// Màu viền.
    pub color: Color,
}

/// Hình chữ nhật tô màu, tuỳ chọn bo góc và viền.
///
/// Struct này (và `Border`, `TextPrimitive`, `ViewportPrimitive`) là `#[non_exhaustive]`: bên ngoài
/// crate không dựng bằng cú pháp literal `RectPrimitive { .. }` mà dùng hàm dựng (`new`, `rounded`,
/// `bordered`), để thêm trường sau này (vd. `Paint` ở E5.6) không phá mã người dùng.
///
/// ```compile_fail
/// use macon_engine::display_list::RectPrimitive;
/// use macon_engine::geometry::{Color, Point, Rect, Size};
///
/// let _ = RectPrimitive {
///     rect: Rect::new(Point::new(0.0, 0.0), Size::new(1.0, 1.0)),
///     fill: Color::BLACK,
///     corner_radius: 0.0,
///     border: None,
/// };
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct RectPrimitive {
    /// Vùng vẽ (dp).
    pub rect: Rect,
    /// Màu nền.
    pub fill: Color,
    /// Bán kính bo góc (dp).
    pub corner_radius: f32,
    /// Viền, nếu có.
    pub border: Option<Border>,
}

impl RectPrimitive {
    /// Hình chữ nhật tô đặc, không bo góc, không viền.
    pub const fn new(rect: Rect, fill: Color) -> Self {
        Self {
            rect,
            fill,
            corner_radius: 0.0,
            border: None,
        }
    }

    /// Đặt bán kính bo góc (dp).
    #[must_use]
    pub const fn rounded(mut self, corner_radius: f32) -> Self {
        self.corner_radius = corner_radius;
        self
    }

    /// Đặt viền.
    #[must_use]
    pub const fn bordered(mut self, width: f32, color: Color) -> Self {
        self.border = Some(Border { width, color });
        self
    }

    /// Nửa cạnh ngắn của hình; giới hạn trên cho bán kính và độ dày viền.
    fn half_short_side(&self) -> f32 {
        (self.rect.size.width.min(self.rect.size.height) / 2.0).max(0.0)
    }

    /// Bán kính bo góc sau khi giới hạn vào `[0, min(w, h) / 2]` (NaN thành 0).
    pub fn effective_corner_radius(&self) -> f32 {
        self.corner_radius.max(0.0).min(self.half_short_side())
    }

    /// Độ dày viền sau khi giới hạn vào `[0, min(w, h) / 2]`; 0 nếu không có viền.
    pub fn effective_border_width(&self) -> f32 {
        self.border
            .map_or(0.0, |b| b.width.max(0.0).min(self.half_short_side()))
    }
}

/// Đoạn chữ.
///
/// # Giới hạn glyph (đọc kỹ nếu vẽ nhiều chữ khác nhau)
/// Bộ vẽ giữ một cache glyph tối đa **4096 mục** (khoá = glyph x cỡ chữ x vị trí con pixel) và một
/// atlas 2048x2048. Khi cache hoặc atlas đầy GIỮA khung, các glyph/đoạn chữ còn lại của khung đó
/// KHÔNG được vẽ (đoạn chữ sau khi cache đầy bị bỏ nguyên khối); khung kế tiếp xoá cache và được vẽ
/// lại. Việc bị bỏ không gây panic mà được đếm trong [`crate::Diagnostics`]
/// (`glyphs_dropped`, `texts_skipped`, `glyphs_unsupported` cho glyph màu COLR v1/SVG): ứng dụng PHẢI chủ động
/// đọc qua `OffscreenRenderer::resource_stats` (offscreen trả thêm `Error`); đường cửa sổ chưa lộ
/// Diagnostics ra `Context`. Cỡ chữ không hợp lệ (NaN, vô cực, <= 0) không vẽ gì; lớn hơn
/// [`crate::text::MAX_FONT_DP`] bị kẹp.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct TextPrimitive {
    /// Góc trên-trái hộp chữ (dp).
    pub origin: Point,
    /// Nội dung (Unicode; NFC hay NFD đều được).
    pub text: String,
    /// Màu chữ.
    pub color: Color,
    /// Kiểu chữ.
    pub style: TextStyle,
    /// Cỡ/màu riêng theo khoảng (xem [`Span`]); rỗng là một kiểu cho cả đoạn. Nên đặt bằng
    /// [`TextPrimitive::with_spans`] để dữ liệu sai bị từ chối ngay; span sai gán trực tiếp bị bỏ
    /// khi vẽ.
    pub spans: Vec<Span>,
}

impl TextPrimitive {
    /// Đoạn chữ tại `origin`.
    pub fn new(origin: Point, text: impl Into<String>, color: Color, style: TextStyle) -> Self {
        Self {
            origin,
            text: text.into(),
            color,
            style,
            spans: Vec::new(),
        }
    }

    /// Đặt span (cỡ/màu theo khoảng byte). Lỗi nếu span vượt chuỗi, không ở ranh giới ký tự, rỗng,
    /// chồng nhau hoặc có cỡ không hợp lệ.
    pub fn with_spans(mut self, spans: Vec<Span>) -> Result<Self, TextLayoutError> {
        crate::text::validate_spans(&self.text, &spans)?;
        self.spans = spans;
        Ok(self)
    }
}

/// Viewport nhúng: một display list vẽ vào texture riêng rồi ghép vào UI tại `rect`.
///
/// Giới hạn: viewport lồng trong viewport bị bỏ qua (mỗi lần bỏ cộng một vào
/// `Diagnostics::viewports_skipped`); chỉ cắt theo `rect` (không bo góc); nội dung được vẽ lại mỗi
/// khung; chuyển sự kiện chuột/phím vào nội dung do lớp UI làm.
///
/// Viewport rỗng (không hữu hạn, kích thước 0) hoặc có cạnh vật lý lớn hơn giới hạn texture của GPU
/// bị BỎ QUA có chủ ý, phần còn lại của khung vẫn vẽ bình thường. Lý do: đường cửa sổ không có kênh
/// trả lỗi theo từng khung, và một viewport hỏng không nên làm mất cả UI; để bắt lỗi này hãy kiểm
/// kích thước ở phía gọi.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ViewportPrimitive {
    /// Vùng trong UI (dp).
    pub rect: Rect,
    /// Màu nền của viewport (xoá trước khi vẽ nội dung).
    pub background: Color,
    /// Nội dung, toạ độ cục bộ dp: gốc ở góc trên-trái viewport, kích thước bằng `rect.size`.
    pub content: Box<DisplayList>,
}

impl ViewportPrimitive {
    /// Viewport tại `rect` với nội dung `content`.
    pub fn new(rect: Rect, background: Color, content: DisplayList) -> Self {
        Self {
            rect,
            background,
            content: Box::new(content),
        }
    }
}

/// Hình của một vùng clip. `#[non_exhaustive]`: sẽ thêm hình bo góc và path.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ClipShape {
    /// Hình chữ nhật (dp). Cạnh cứng theo pixel vật lý (scissor), không khử răng cưa.
    Rect(Rect),
}

/// Nhóm clip: mọi lệnh trong `content` chỉ hiện trong `shape`; lệnh ngoài nhóm không bị ảnh hưởng.
///
/// Clip lồng nhau **giao** với clip cha. Áp dụng cho rect, chữ và viewport (cắt phần ghép).
/// `content` của một viewport có toạ độ riêng: clip bên ngoài cắt ảnh ghép, clip bên trong chỉ có
/// tác dụng trong viewport đó (độ sâu tính riêng từng viewport).
///
/// # Cạnh cứng
/// Hình chữ nhật được đổi sang pixel vật lý cùng quy tắc với viewport (làm tròn gốc, `ceil` kích
/// thước) rồi vẽ bằng scissor, nên cạnh clip luôn khớp pixel và không mượt.
///
/// Dựng bằng [`ClipGroup::new`]: dữ liệu sai bị từ chối ngay, nên `DisplayList` không chứa nhóm sai.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipGroup {
    shape: ClipShape,
    content: Box<DisplayList>,
    /// Độ sâu lồng của chính nhóm này (nhóm không lồng = 1), đã kiểm `<= MAX_CLIP_DEPTH`.
    depth: usize,
}

impl ClipGroup {
    /// Nhóm clip `shape` bao `content`.
    ///
    /// Lỗi ([`Error::InvalidClip`]): hình không hữu hạn, rộng hoặc cao `<= 0`, hoặc độ sâu lồng
    /// vượt [`MAX_CLIP_DEPTH`].
    pub fn new(shape: ClipShape, content: DisplayList) -> Result<Self, Error> {
        let ClipShape::Rect(rect) = shape;
        let finite = [
            rect.origin.x,
            rect.origin.y,
            rect.size.width,
            rect.size.height,
        ]
        .iter()
        .all(|v| v.is_finite());
        if !finite || rect.size.width <= 0.0 || rect.size.height <= 0.0 {
            return Err(Error::InvalidClip(format!(
                "clip rect {rect:?} must be finite with positive width and height"
            )));
        }
        let depth = 1 + content.max_clip_depth();
        if depth > MAX_CLIP_DEPTH {
            return Err(Error::InvalidClip(format!(
                "clip depth {depth} exceeds the limit of {MAX_CLIP_DEPTH}"
            )));
        }
        Ok(Self {
            shape,
            content: Box::new(content),
            depth,
        })
    }

    /// Hình clip.
    pub fn shape(&self) -> &ClipShape {
        &self.shape
    }

    /// Nội dung bị clip.
    pub fn content(&self) -> &DisplayList {
        &self.content
    }
}

/// Khoá của một [`SegmentPrimitive`]: định danh do lớp UI cấp, ổn định giữa các khung (ADR 0017 QĐ-4:
/// băm 64 bit của `WidgetId` cộng vai trò). Engine chỉ so bằng/khác để ghép segment của khung này với
/// segment cùng khoá của khung trước khi tính damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SegmentKey(pub u64);

/// Segment: một nhóm lệnh có khoá, nội dung nằm sau `Arc` để dùng lại nguyên giữa các khung mà không
/// chép (ADR 0017 QĐ-7).
///
/// # Ngữ nghĩa vẽ
/// Segment vẽ ĐÚNG NHƯ các lệnh của `content` đặt tại chỗ: cùng toạ độ, cùng thứ tự, chịu clip của các
/// nhóm clip bao nó. Segment không tạo clip, không tạo lớp, không đổi toạ độ. Segment lồng được trong
/// segment, nằm được trong [`ClipGroup`] và trong nội dung viewport, và chứa được `ClipGroup`. Duyệt
/// list như thể không có segment: [`DisplayList::iter_flat`].
///
/// # Damage (ADR 0017 QĐ-8)
/// Engine so segment với segment cùng khoá của khung trước: cùng con trỏ `Arc` (hoặc nội dung bằng
/// nhau), cùng vùng clip, cùng vị trí so với các lệnh không thuộc segment của mức, và không đổi thứ tự
/// so với các segment anh em thì cả nhánh không có damage. Khoá chỉ cần duy nhất trong cùng một mức: các
/// segment con của cùng một segment (hoặc của gốc list), kể cả những segment nằm trong nhóm clip của mức
/// đó. Còn khoá trùng trong một mức thì MỌI khung vẽ list đó là toàn khung, kể cả khi dãy khoá không đổi
/// so với khung trước và khi khoá trùng nằm trong nhánh không đổi (số khoá trùng ở
/// `FrameStats::duplicate_segment_keys`). Hiện engine CHỈ BÁO damage qua `FrameStats` (`full_redraw`,
/// `damage_rects`, `damage_px`); mọi khung vẫn được vẽ toàn bộ.
///
/// # So sánh
/// Hai segment bằng nhau khi cùng khoá và cùng con trỏ `Arc` hoặc nội dung bằng nhau (`==`). Cùng con trỏ
/// thì bằng nhau mà không so nội dung, kể cả khi nội dung có `NaN` (khác với so nội dung).
///
/// # Độ sâu lồng
/// Bộ vẽ chỉ vẽ segment tới độ sâu [`MAX_SEGMENT_DEPTH`]; segment sâu hơn không được vẽ và được đếm ở
/// `Diagnostics::segments_too_deep`. Dựng, huỷ, so sánh (`==`), chép (chép `Arc`, không chép nội dung) và
/// duyệt bằng [`DisplayList::iter_flat`] an toàn ở mọi độ sâu. Riêng `Debug` (`{:?}`) vẫn đệ quy: in list
/// lồng hàng nghìn tầng có thể tràn stack.
///
/// ```
/// use std::sync::Arc;
///
/// use macon_engine::display_list::{DisplayList, RectPrimitive, SegmentKey, SegmentPrimitive};
/// use macon_engine::geometry::{Color, Point, Rect, Size};
///
/// let mut row = DisplayList::new();
/// row.push_rect(RectPrimitive::new(
///     Rect::new(Point::new(0.0, 0.0), Size::new(80.0, 16.0)),
///     Color::rgb(0.2, 0.5, 0.9),
/// ));
/// let row = Arc::new(row);
/// let mut list = DisplayList::new();
/// list.push_segment(SegmentPrimitive::new(SegmentKey(7), Arc::clone(&row)));
/// assert_eq!(list.iter_flat().count(), 1);
/// assert!(Arc::ptr_eq(
///     match list.iter().next() {
///         Some(macon_engine::display_list::Primitive::Segment(s)) => s.content(),
///         _ => unreachable!(),
///     },
///     &row
/// ));
/// ```
#[derive(Debug, Clone)]
pub struct SegmentPrimitive {
    key: SegmentKey,
    content: Arc<DisplayList>,
    /// Độ sâu lồng clip lớn nhất của `content` (đi xuyên segment lồng), tính một lần lúc dựng; `content`
    /// không đổi được sau đó (chỉ lộ qua `&Arc`).
    clip_depth: usize,
}

impl SegmentPrimitive {
    /// Segment khoá `key` với nội dung `content` (một `DisplayList` hoặc một `Arc<DisplayList>` dùng
    /// lại từ khung trước).
    pub fn new(key: SegmentKey, content: impl Into<Arc<DisplayList>>) -> Self {
        let content = content.into();
        let clip_depth = content.max_clip_depth();
        Self {
            key,
            content,
            clip_depth,
        }
    }

    /// Khoá.
    pub fn key(&self) -> SegmentKey {
        self.key
    }

    /// Nội dung.
    pub fn content(&self) -> &Arc<DisplayList> {
        &self.content
    }
}

impl PartialEq for SegmentPrimitive {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && (Arc::ptr_eq(&self.content, &other.content) || self.content == other.content)
    }
}

/// Một lệnh vẽ.
///
/// `#[non_exhaustive]`: sẽ thêm biến thể (clip, ảnh, path...), nên bên ngoài crate `match` phải có
/// nhánh `_`.
///
/// ```compile_fail
/// // Không có nhánh `_` thì không biên dịch được.
/// use macon_engine::display_list::Primitive;
///
/// fn kind(p: &Primitive) -> &'static str {
///     match p {
///         Primitive::Rect(_) => "rect",
///         Primitive::Text(_) => "text",
///         Primitive::Viewport(_) => "viewport",
///     }
/// }
/// ```
///
/// ```
/// use macon_engine::display_list::Primitive;
///
/// fn kind(p: &Primitive) -> &'static str {
///     match p {
///         Primitive::Rect(_) => "rect",
///         Primitive::Text(_) => "text",
///         Primitive::Viewport(_) => "viewport",
///         _ => "other",
///     }
/// }
/// # let _ = kind;
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Primitive {
    /// Hình chữ nhật.
    Rect(RectPrimitive),
    /// Đoạn chữ.
    Text(TextPrimitive),
    /// Viewport nhúng.
    Viewport(ViewportPrimitive),
    /// Nhóm clip chứa các lệnh khác.
    Clip(ClipGroup),
    /// Nhóm lệnh có khoá (xem [`SegmentPrimitive`]). Mã duyệt list mà muốn thấy mọi lệnh như trước khi
    /// có segment thì dùng [`DisplayList::iter_flat`].
    Segment(SegmentPrimitive),
}

impl Primitive {
    /// Lệnh có nội dung lồng (segment, nhóm clip, viewport).
    fn nests(&self) -> bool {
        matches!(
            self,
            Primitive::Segment(_) | Primitive::Clip(_) | Primitive::Viewport(_)
        )
    }
}

/// Danh sách lệnh vẽ theo thứ tự từ dưới lên trên.
///
/// Vượt giới hạn (ngân sách tài nguyên, cache glyph 4096 mục, atlas) thì phần vượt bị bỏ và được đếm
/// trong [`crate::Diagnostics`], không im lặng; xem [`TextPrimitive`] và [`crate::ResourceBudget`].
/// Ứng dụng phải tự đọc Diagnostics để biết cảnh có bị cắt hay không.
///
/// Huỷ và so sánh (`==`) list không đệ quy theo độ sâu lồng (segment, nhóm clip, viewport), nên an toàn
/// với list lồng sâu bất kỳ (xem [`MAX_SEGMENT_DEPTH`]).
#[derive(Debug, Clone, Default)]
pub struct DisplayList {
    primitives: Vec<Primitive>,
}

impl Drop for DisplayList {
    /// Huỷ bằng ngăn xếp tự quản thay vì đệ quy: nội dung lồng mà list này giữ ref cuối (segment có `Arc`
    /// không còn ai giữ, nhóm clip, viewport) được dời lên ngăn xếp rồi huỷ từng lệnh, nên huỷ list lồng
    /// sâu bất kỳ không tràn stack. List không có nội dung lồng (thường gặp) huỷ như `Vec` thường.
    fn drop(&mut self) {
        if !self.primitives.iter().any(Primitive::nests) {
            return;
        }
        let mut pending = std::mem::take(&mut self.primitives);
        while let Some(primitive) = pending.pop() {
            let inner = match primitive {
                Primitive::Segment(SegmentPrimitive { content, .. }) => Arc::into_inner(content),
                Primitive::Clip(ClipGroup { content, .. }) => Some(*content),
                Primitive::Viewport(ViewportPrimitive { content, .. }) => Some(*content),
                Primitive::Rect(_) | Primitive::Text(_) => None,
            };
            // `inner` rỗng sau khi dời: huỷ nó không đi vào nhánh này nữa.
            if let Some(mut inner) = inner {
                pending.append(&mut inner.primitives);
            }
        }
    }
}

impl PartialEq for DisplayList {
    /// So từng lệnh theo thứ tự, như `derive(PartialEq)` (segment: cùng khoá và cùng con trỏ `Arc` hoặc
    /// nội dung bằng nhau; nhóm clip, viewport: so cả nội dung), nhưng đi vào nội dung lồng bằng ngăn xếp
    /// tự quản thay vì đệ quy, nên so list lồng sâu bất kỳ không tràn stack.
    fn eq(&self, other: &Self) -> bool {
        let mut pending: Vec<(&[Primitive], &[Primitive])> =
            vec![(&self.primitives, &other.primitives)];
        while let Some((left, right)) = pending.pop() {
            if left.len() != right.len() {
                return false;
            }
            for (a, b) in left.iter().zip(right) {
                let same = match a {
                    Primitive::Rect(a) => matches!(b, Primitive::Rect(b) if a == b),
                    Primitive::Text(a) => matches!(b, Primitive::Text(b) if a == b),
                    Primitive::Viewport(a) => match b {
                        Primitive::Viewport(b)
                            if a.rect == b.rect && a.background == b.background =>
                        {
                            pending.push((&a.content.primitives, &b.content.primitives));
                            true
                        }
                        _ => false,
                    },
                    Primitive::Clip(a) => match b {
                        Primitive::Clip(b) if a.shape == b.shape && a.depth == b.depth => {
                            pending.push((&a.content.primitives, &b.content.primitives));
                            true
                        }
                        _ => false,
                    },
                    Primitive::Segment(a) => match b {
                        Primitive::Segment(b) if a.key == b.key => {
                            if !Arc::ptr_eq(&a.content, &b.content) {
                                pending.push((&a.content.primitives, &b.content.primitives));
                            }
                            true
                        }
                        _ => false,
                    },
                };
                if !same {
                    return false;
                }
            }
        }
        true
    }
}

impl DisplayList {
    /// Danh sách rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Thêm một lệnh vẽ lên trên cùng.
    pub fn push(&mut self, primitive: Primitive) {
        self.primitives.push(primitive);
    }

    /// Thêm một hình chữ nhật lên trên cùng.
    pub fn push_rect(&mut self, rect: RectPrimitive) {
        self.push(Primitive::Rect(rect));
    }

    /// Thêm một đoạn chữ lên trên cùng.
    pub fn push_text(&mut self, text: TextPrimitive) {
        self.push(Primitive::Text(text));
    }

    /// Thêm một viewport lên trên cùng.
    pub fn push_viewport(&mut self, viewport: ViewportPrimitive) {
        self.push(Primitive::Viewport(viewport));
    }

    /// Thêm một nhóm clip lên trên cùng.
    pub fn push_clip(&mut self, clip: ClipGroup) {
        self.push(Primitive::Clip(clip));
    }

    /// Thêm một segment lên trên cùng.
    pub fn push_segment(&mut self, segment: SegmentPrimitive) {
        self.push(Primitive::Segment(segment));
    }

    /// Độ sâu lồng clip lớn nhất của danh sách này (0 nếu không có clip), đi xuyên segment (segment
    /// không tạo clip nên clip bên trong nó tính như clip đặt tại chỗ). Không đi vào viewport: nội
    /// dung viewport có clip stack riêng.
    fn max_clip_depth(&self) -> usize {
        self.primitives
            .iter()
            .map(|p| match p {
                Primitive::Clip(group) => group.depth,
                Primitive::Segment(segment) => segment.clip_depth,
                _ => 0,
            })
            .max()
            .unwrap_or(0)
    }

    /// Có chữ ở bất kỳ tầng nào, kể cả trong viewport, nhóm clip và segment (lồng nhau, mọi độ sâu, kể cả
    /// phần sâu hơn [`MAX_SEGMENT_DEPTH`] mà bộ vẽ không vẽ). Không đệ quy.
    pub(crate) fn has_text(&self) -> bool {
        let mut pending: Vec<&DisplayList> = Vec::new();
        let mut list = self;
        loop {
            for primitive in &list.primitives {
                match primitive {
                    Primitive::Text(_) => return true,
                    Primitive::Viewport(viewport) => pending.push(&viewport.content),
                    Primitive::Clip(group) => pending.push(&group.content),
                    Primitive::Segment(segment) => pending.push(&segment.content),
                    Primitive::Rect(_) => {}
                }
            }
            match pending.pop() {
                Some(next) => list = next,
                None => return false,
            }
        }
    }

    /// Duyệt các lệnh theo thứ tự vẽ, đúng như đã thêm (segment trả về nguyên khối, không đi vào).
    pub fn iter(&self) -> impl Iterator<Item = &Primitive> {
        self.primitives.iter()
    }

    /// Duyệt các lệnh theo thứ tự vẽ, đi XUYÊN mọi [`Primitive::Segment`] (kể cả lồng nhau) như thể nội
    /// dung segment nằm tại chỗ: không bao giờ trả `Segment`.
    ///
    /// Giữ ngữ nghĩa clip: [`Primitive::Clip`] và [`Primitive::Viewport`] được trả NGUYÊN KHỐI, không đi
    /// vào nội dung của chúng, nên lệnh bên trong một nhóm clip vẫn chỉ thấy được qua nhóm đó. Mã duyệt
    /// sâu (vd. bộ dump golden) gọi `iter_flat` trên `content()` của nhóm clip/viewport. Nội dung của
    /// chúng có thể chứa segment.
    ///
    /// ```
    /// use macon_engine::display_list::{
    ///     ClipGroup, ClipShape, DisplayList, Primitive, RectPrimitive, SegmentKey, SegmentPrimitive,
    /// };
    /// use macon_engine::geometry::{Color, Point, Rect, Size};
    ///
    /// let rect = |x: f32| {
    ///     RectPrimitive::new(Rect::new(Point::new(x, 0.0), Size::new(4.0, 4.0)), Color::BLACK)
    /// };
    /// let mut inner = DisplayList::new();
    /// inner.push_rect(rect(1.0));
    /// let mut outer = DisplayList::new();
    /// outer.push_segment(SegmentPrimitive::new(SegmentKey(2), inner));
    /// outer.push_rect(rect(2.0));
    /// let mut list = DisplayList::new();
    /// list.push_rect(rect(0.0));
    /// list.push_segment(SegmentPrimitive::new(SegmentKey(1), outer));
    /// let clip = ClipGroup::new(
    ///     ClipShape::Rect(Rect::new(Point::new(0.0, 0.0), Size::new(8.0, 8.0))),
    ///     DisplayList::new(),
    /// )
    /// .unwrap();
    /// list.push_clip(clip);
    ///
    /// let xs: Vec<String> = list
    ///     .iter_flat()
    ///     .map(|p| match p {
    ///         Primitive::Rect(r) => r.rect.origin.x.to_string(),
    ///         Primitive::Clip(_) => "clip".to_string(),
    ///         _ => "other".to_string(),
    ///     })
    ///     .collect();
    /// assert_eq!(xs, ["0", "1", "2", "clip"]);
    /// ```
    pub fn iter_flat(&self) -> impl Iterator<Item = &Primitive> {
        FlatIter {
            stack: vec![self.primitives.iter()],
        }
    }

    /// Bản sao chỉ gồm phần KHÔNG thuộc segment nào: bỏ mọi `Segment` (cả trong nhóm clip), giữ nguyên
    /// thứ tự và cấu trúc clip; viewport giữ nguyên khối. Damage dùng để so phần lệnh rời của gốc list
    /// giữa hai khung mà không giữ bản sao các segment.
    pub(crate) fn loose_skeleton(&self) -> DisplayList {
        let primitives = self
            .primitives
            .iter()
            .filter_map(|p| match p {
                Primitive::Segment(_) => None,
                Primitive::Clip(group) => {
                    let content = group.content.loose_skeleton();
                    let depth = 1 + content.max_clip_depth();
                    Some(Primitive::Clip(ClipGroup {
                        shape: group.shape,
                        content: Box::new(content),
                        depth,
                    }))
                }
                other => Some(other.clone()),
            })
            .collect();
        DisplayList { primitives }
    }

    /// Số lệnh.
    pub fn len(&self) -> usize {
        self.primitives.len()
    }

    /// Không có lệnh nào.
    pub fn is_empty(&self) -> bool {
        self.primitives.is_empty()
    }

    /// Xoá hết lệnh.
    pub fn clear(&mut self) {
        self.primitives.clear();
    }
}

/// Bộ duyệt của [`DisplayList::iter_flat`]: stack các bộ duyệt con (một tầng mỗi segment đang mở), nên
/// bản thân việc duyệt không đệ quy.
struct FlatIter<'a> {
    stack: Vec<std::slice::Iter<'a, Primitive>>,
}

impl<'a> Iterator for FlatIter<'a> {
    type Item = &'a Primitive;

    fn next(&mut self) -> Option<&'a Primitive> {
        loop {
            let top = self.stack.last_mut()?;
            match top.next() {
                None => {
                    self.stack.pop();
                }
                Some(Primitive::Segment(segment)) => {
                    self.stack.push(segment.content.primitives.iter())
                }
                Some(other) => return Some(other),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Point, Size};

    fn rect(w: f32, h: f32) -> Rect {
        Rect::new(Point::new(0.0, 0.0), Size::new(w, h))
    }

    #[test]
    fn keeps_draw_order() {
        let mut list = DisplayList::new();
        assert!(list.is_empty());
        list.push_rect(RectPrimitive::new(rect(10.0, 10.0), Color::BLACK));
        list.push_rect(RectPrimitive::new(rect(20.0, 20.0), Color::WHITE));
        let fills: Vec<Color> = list
            .iter()
            .map(|p| match p {
                Primitive::Rect(r) => r.fill,
                Primitive::Text(t) => t.color,
                Primitive::Viewport(v) => v.background,
                _ => unreachable!("test list has only rects"),
            })
            .collect();
        assert_eq!(fills, [Color::BLACK, Color::WHITE]);
        assert_eq!(list.len(), 2);
        list.clear();
        assert!(list.is_empty());
    }

    #[test]
    fn corner_radius_is_clamped_to_half_short_side() {
        let r = RectPrimitive::new(rect(100.0, 20.0), Color::BLACK).rounded(50.0);
        assert_eq!(r.effective_corner_radius(), 10.0);
        let r = RectPrimitive::new(rect(100.0, 20.0), Color::BLACK).rounded(4.0);
        assert_eq!(r.effective_corner_radius(), 4.0);
    }

    #[test]
    fn negative_or_nan_values_become_zero() {
        let r = RectPrimitive::new(rect(100.0, 20.0), Color::BLACK)
            .rounded(-3.0)
            .bordered(f32::NAN, Color::WHITE);
        assert_eq!(r.effective_corner_radius(), 0.0);
        assert_eq!(r.effective_border_width(), 0.0);
    }

    #[test]
    fn border_width_is_clamped_and_absent_is_zero() {
        let plain = RectPrimitive::new(rect(40.0, 40.0), Color::BLACK);
        assert_eq!(plain.effective_border_width(), 0.0);
        let thick = plain.bordered(99.0, Color::WHITE);
        assert_eq!(thick.effective_border_width(), 20.0);
    }

    #[test]
    fn empty_rect_has_zero_limits() {
        let r = RectPrimitive::new(rect(0.0, 30.0), Color::BLACK)
            .rounded(5.0)
            .bordered(2.0, Color::WHITE);
        assert_eq!(r.effective_corner_radius(), 0.0);
        assert_eq!(r.effective_border_width(), 0.0);
    }

    fn clip_of(content: DisplayList) -> Result<ClipGroup, Error> {
        ClipGroup::new(ClipShape::Rect(rect(10.0, 10.0)), content)
    }

    #[test]
    fn clip_rejects_empty_negative_and_non_finite_rects() {
        let bad = [
            (0.0, 10.0),
            (10.0, 0.0),
            (-5.0, 10.0),
            (10.0, -5.0),
            (f32::NAN, 10.0),
            (10.0, f32::INFINITY),
        ];
        for (w, h) in bad {
            let group = ClipGroup::new(ClipShape::Rect(rect(w, h)), DisplayList::new());
            assert!(matches!(group, Err(Error::InvalidClip(_))), "{w}x{h}");
        }
        let origin = Rect::new(
            Point::new(f32::NAN, 0.0),
            crate::geometry::Size::new(5.0, 5.0),
        );
        assert!(ClipGroup::new(ClipShape::Rect(origin), DisplayList::new()).is_err());
    }

    #[test]
    fn clip_depth_limit_is_exact() {
        let mut group = clip_of(DisplayList::new()).expect("depth 1");
        for depth in 2..=MAX_CLIP_DEPTH {
            let mut list = DisplayList::new();
            list.push_clip(group);
            group = clip_of(list).unwrap_or_else(|e| panic!("depth {depth}: {e}"));
        }
        assert_eq!(group.depth, MAX_CLIP_DEPTH);
        let mut list = DisplayList::new();
        list.push_clip(group);
        assert!(matches!(clip_of(list), Err(Error::InvalidClip(_))));
    }

    #[test]
    fn clip_depth_counts_the_deepest_sibling_only() {
        let mut list = DisplayList::new();
        for _ in 0..40 {
            list.push_clip(clip_of(DisplayList::new()).expect("clip"));
        }
        assert_eq!(clip_of(list).expect("flat siblings").depth, 2);
    }

    #[test]
    fn viewport_content_has_its_own_clip_depth() {
        let mut inner = DisplayList::new();
        let mut group = clip_of(DisplayList::new()).expect("clip");
        for _ in 1..MAX_CLIP_DEPTH {
            let mut list = DisplayList::new();
            list.push_clip(group);
            group = clip_of(list).expect("clip");
        }
        inner.push_clip(group);
        let mut outer = DisplayList::new();
        outer.push_viewport(ViewportPrimitive::new(
            rect(10.0, 10.0),
            Color::BLACK,
            inner,
        ));
        assert!(clip_of(outer).is_ok());
    }

    fn seg(key: u64, content: DisplayList) -> SegmentPrimitive {
        SegmentPrimitive::new(SegmentKey(key), content)
    }

    fn rect_at(x: f32) -> RectPrimitive {
        RectPrimitive::new(
            Rect::new(Point::new(x, 0.0), Size::new(4.0, 4.0)),
            Color::BLACK,
        )
    }

    /// `iter_flat` không bao giờ trả `Segment`, giữ thứ tự vẽ qua segment lồng, và trả clip/viewport nguyên
    /// khối (không đi vào nội dung của chúng, kể cả khi nội dung có segment).
    #[test]
    fn iter_flat_walks_through_nested_segments_but_not_into_clips() {
        let mut deep = DisplayList::new();
        deep.push_rect(rect_at(2.0));
        let mut mid = DisplayList::new();
        mid.push_rect(rect_at(1.0));
        mid.push_segment(seg(2, deep));
        mid.push_segment(seg(3, DisplayList::new()));
        mid.push_rect(rect_at(3.0));
        let mut in_clip = DisplayList::new();
        in_clip.push_segment(seg(9, {
            let mut l = DisplayList::new();
            l.push_rect(rect_at(99.0));
            l
        }));
        let mut list = DisplayList::new();
        list.push_rect(rect_at(0.0));
        list.push_segment(seg(1, mid));
        list.push_clip(clip_of(in_clip).expect("clip"));
        list.push_rect(rect_at(4.0));
        let got: Vec<String> = list
            .iter_flat()
            .map(|p| match p {
                Primitive::Rect(r) => format!("{}", r.rect.origin.x),
                Primitive::Clip(_) => "clip".into(),
                Primitive::Segment(_) => "segment".into(),
                _ => "other".into(),
            })
            .collect();
        assert_eq!(got, ["0", "1", "2", "3", "clip", "4"]);
        let Some(Primitive::Clip(group)) = list.iter_flat().nth(4) else {
            panic!("clip giữ nguyên khối");
        };
        let inner: Vec<_> = group.content().iter_flat().collect();
        assert_eq!(
            inner.len(),
            1,
            "nội dung clip duyệt bằng iter_flat của chính nó"
        );
        // Lồng sâu: bộ duyệt không đệ quy.
        let mut chain = DisplayList::new();
        chain.push_rect(rect_at(7.0));
        for key in 0..2_000 {
            let mut next = DisplayList::new();
            next.push_segment(seg(key, chain));
            chain = next;
        }
        assert_eq!(chain.iter_flat().count(), 1);
        // Huỷ không đệ quy: huỷ ngay trên luồng test (stack mặc định).
        drop(chain);
    }

    /// Chuỗi `depth` segment lồng nhau dựng qua `push_segment`, segment trong cùng chứa `leaf`.
    fn segment_chain(depth: usize, leaf: DisplayList) -> DisplayList {
        let mut chain = leaf;
        for key in 0..depth {
            let mut next = DisplayList::new();
            next.push_segment(seg(key as u64, chain));
            chain = next;
        }
        chain
    }

    /// Codex e-d1-r3: list hợp lệ lồng 10 000 tầng (qua `push_segment`, nhóm clip và viewport) huỷ, so `==`
    /// và tìm chữ (`has_text`) được trên luồng test với stack mặc định. Trước khi sửa, huỷ chuỗi 2 000
    /// tầng đã tràn stack 2 MiB của luồng test.
    #[test]
    fn deep_lists_drop_compare_and_scan_without_recursion() {
        const DEPTH: usize = 10_000;
        let text = || {
            let mut leaf = DisplayList::new();
            leaf.push_text(TextPrimitive::new(
                Point::new(0.0, 0.0),
                "a",
                Color::BLACK,
                TextStyle::new(12.0),
            ));
            leaf
        };
        let rect_leaf = |x: f32| {
            let mut leaf = DisplayList::new();
            leaf.push_rect(rect_at(x));
            leaf
        };
        let a = segment_chain(DEPTH, text());
        let b = segment_chain(DEPTH, text());
        let c = segment_chain(DEPTH, rect_leaf(1.0));
        assert!(a.has_text());
        assert!(!c.has_text());
        // Nội dung khác con trỏ `Arc` ở mọi tầng: so sâu tới tận lá.
        assert!(a == b);
        assert!(a != c);
        assert!(segment_chain(DEPTH, rect_leaf(1.0)) != segment_chain(DEPTH, rect_leaf(2.0)));
        assert!(segment_chain(DEPTH, rect_leaf(1.0)) != segment_chain(DEPTH - 1, rect_leaf(1.0)));
        // Bản sao chia sẻ `Arc`: so bằng con trỏ, huỷ bản sao không huỷ nội dung còn được giữ.
        let shared = a.clone();
        assert!(shared == a);
        drop(a);
        assert!(shared.has_text());
        drop((shared, b, c));
        // Viewport lồng viewport (bộ vẽ chỉ vẽ một tầng, nhưng dựng được), mỗi tầng trong nhóm clip và
        // segment.
        let nested = |leaf: DisplayList| {
            let mut nested = leaf;
            for _ in 0..DEPTH {
                let mut next = DisplayList::new();
                next.push_viewport(ViewportPrimitive::new(
                    rect(10.0, 10.0),
                    Color::BLACK,
                    nested,
                ));
                let mut clipped = DisplayList::new();
                clipped.push_clip(clip_of(next).expect("clip"));
                nested = segment_chain(1, clipped);
            }
            nested
        };
        let (x, y, z) = (nested(text()), nested(text()), nested(rect_leaf(1.0)));
        assert!(x.has_text() && !z.has_text());
        assert!(x == y && x != z);
        drop((x, y, z));
    }

    /// Segment không tạo clip: clip bên trong segment tính độ sâu như clip đặt tại chỗ, nên giới hạn
    /// `MAX_CLIP_DEPTH` vẫn giữ khi segment nằm giữa các nhóm clip.
    #[test]
    fn clip_depth_counts_through_segments() {
        let mut group = clip_of(DisplayList::new()).expect("depth 1");
        for _ in 2..MAX_CLIP_DEPTH {
            let mut list = DisplayList::new();
            list.push_clip(group);
            group = clip_of(list).expect("clip");
        }
        // Độ sâu MAX - 1 bọc trong hai tầng segment.
        let mut inner = DisplayList::new();
        inner.push_clip(group);
        let mut outer = DisplayList::new();
        outer.push_segment(seg(1, inner));
        let mut list = DisplayList::new();
        list.push_segment(seg(2, outer));
        let at_limit = clip_of(list).expect("đúng MAX_CLIP_DEPTH");
        assert_eq!(at_limit.depth, MAX_CLIP_DEPTH);
        let mut list = DisplayList::new();
        list.push_segment(seg(3, {
            let mut l = DisplayList::new();
            l.push_clip(at_limit);
            l
        }));
        assert!(matches!(clip_of(list), Err(Error::InvalidClip(_))));
    }

    #[test]
    fn segment_equality_is_key_and_pointer_or_content() {
        let mut nan = DisplayList::new();
        nan.push_rect(RectPrimitive::new(
            Rect::new(Point::new(f32::NAN, 0.0), Size::new(1.0, 1.0)),
            Color::BLACK,
        ));
        let shared = Arc::new(nan.clone());
        let a = SegmentPrimitive::new(SegmentKey(1), Arc::clone(&shared));
        let b = SegmentPrimitive::new(SegmentKey(1), Arc::clone(&shared));
        assert_eq!(a, b, "cùng con trỏ thì bằng, kể cả nội dung có NaN");
        assert_ne!(
            a,
            SegmentPrimitive::new(SegmentKey(1), nan),
            "NaN khác con trỏ thì khác"
        );
        assert_ne!(a, SegmentPrimitive::new(SegmentKey(2), Arc::clone(&shared)));
        let mut one = DisplayList::new();
        one.push_rect(rect_at(1.0));
        assert_eq!(
            seg(5, one.clone()),
            seg(5, one),
            "khác con trỏ, nội dung bằng nhau"
        );
    }

    #[test]
    fn has_text_sees_through_segments() {
        let mut content = DisplayList::new();
        content.push_text(TextPrimitive::new(
            Point::new(0.0, 0.0),
            "a",
            Color::BLACK,
            TextStyle::new(12.0),
        ));
        let mut list = DisplayList::new();
        list.push_segment(seg(1, content));
        assert!(list.has_text());
    }

    /// Phần rời của gốc: bỏ segment ở mọi tầng clip, giữ cấu trúc clip và thứ tự.
    #[test]
    fn loose_skeleton_drops_segments_and_keeps_clips() {
        let mut in_clip = DisplayList::new();
        in_clip.push_segment(seg(1, DisplayList::new()));
        in_clip.push_rect(rect_at(1.0));
        let mut list = DisplayList::new();
        list.push_segment(seg(2, DisplayList::new()));
        list.push_rect(rect_at(0.0));
        list.push_clip(clip_of(in_clip).expect("clip"));
        let skeleton = list.loose_skeleton();
        let mut want_clip = DisplayList::new();
        want_clip.push_rect(rect_at(1.0));
        let mut want = DisplayList::new();
        want.push_rect(rect_at(0.0));
        want.push_clip(clip_of(want_clip).expect("clip"));
        assert_eq!(skeleton, want);
    }

    #[test]
    fn has_text_sees_through_clip_groups() {
        let mut content = DisplayList::new();
        content.push_text(TextPrimitive::new(
            Point::new(0.0, 0.0),
            "a",
            Color::BLACK,
            TextStyle::new(12.0),
        ));
        let mut list = DisplayList::new();
        list.push_clip(clip_of(content).expect("clip"));
        assert!(list.has_text());
    }
}
