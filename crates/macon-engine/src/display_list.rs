//! Display list: dữ liệu thuần mô tả những gì cần vẽ, theo đơn vị logic (dp).
//!
//! Không phụ thuộc `wgpu`/`winit`; renderer đổi sang pixel vật lý khi vẽ.
//!
//! # Primitive được hỗ trợ và giới hạn
//! [`Primitive::Rect`] (bo góc, viền), [`Primitive::Text`], [`Primitive::Viewport`] và
//! [`Primitive::Clip`] (nhóm clip hình chữ nhật, lồng nhau). Glyph màu bitmap/COLR v0 (emoji CBDT, sbix)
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

use crate::error::Error;
use crate::geometry::{Color, Point, Rect};
use crate::text::{Span, TextLayoutError, TextStyle};

/// Độ sâu lồng tối đa của [`ClipGroup`] (đề xuất ban đầu, chưa đo). Nhóm sâu hơn bị từ chối khi dựng.
pub const MAX_CLIP_DEPTH: usize = 16;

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
}

/// Danh sách lệnh vẽ theo thứ tự từ dưới lên trên.
///
/// Vượt giới hạn (ngân sách tài nguyên, cache glyph 4096 mục, atlas) thì phần vượt bị bỏ và được đếm
/// trong [`crate::Diagnostics`], không im lặng; xem [`TextPrimitive`] và [`crate::ResourceBudget`].
/// Ứng dụng phải tự đọc Diagnostics để biết cảnh có bị cắt hay không.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DisplayList {
    primitives: Vec<Primitive>,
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

    /// Độ sâu lồng clip lớn nhất của danh sách này (0 nếu không có clip). Không đi vào viewport:
    /// nội dung viewport có clip stack riêng.
    fn max_clip_depth(&self) -> usize {
        self.primitives
            .iter()
            .map(|p| match p {
                Primitive::Clip(group) => group.depth,
                _ => 0,
            })
            .max()
            .unwrap_or(0)
    }

    /// Có chữ ở bất kỳ tầng nào, kể cả trong viewport và nhóm clip (lồng nhau).
    pub(crate) fn has_text(&self) -> bool {
        self.primitives.iter().any(|p| match p {
            Primitive::Text(_) => true,
            Primitive::Viewport(viewport) => viewport.content.has_text(),
            Primitive::Clip(group) => group.content.has_text(),
            Primitive::Rect(_) => false,
        })
    }

    /// Duyệt các lệnh theo thứ tự vẽ.
    pub fn iter(&self) -> impl Iterator<Item = &Primitive> {
        self.primitives.iter()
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
