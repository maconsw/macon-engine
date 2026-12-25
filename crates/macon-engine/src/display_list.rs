//! Display list: dữ liệu thuần mô tả những gì cần vẽ, theo đơn vị logic (dp).
//!
//! Không phụ thuộc `wgpu`/`winit`; renderer đổi sang pixel vật lý khi vẽ.
//!
//! # Primitive được hỗ trợ và giới hạn
//! [`Primitive::Rect`] (bo góc, viền), [`Primitive::Text`], [`Primitive::Viewport`],
//! [`Primitive::Clip`] (nhóm clip hình chữ nhật hoặc chữ nhật bo góc, lồng nhau), [`Primitive::Segment`] (nhóm lệnh có
//! khoá, dùng lại được giữa các khung; vẽ y như nội dung đặt tại chỗ) và [`Primitive::Path`] (path tô hay nét, màu
//! đặc hay gradient; xem [`PathPrimitive`]). Glyph màu bitmap (emoji CBDT, sbix) và COLR
//! (v0, v1) được vẽ bằng atlas RGBA; glyph SVG KHÔNG vẽ được (không vẽ, được đếm trong
//! `Diagnostics::glyphs_unsupported`). Hình chữ nhật tô được gradient tuyến tính/xuyên tâm
//! ([`RectPrimitive::with_paint`]) và mang một bóng ngoài, một bóng trong giải tích
//! ([`RectPrimitive::with_shadow`], [`RectPrimitive::with_inner_shadow`]). CHƯA hỗ trợ: ảnh/texture của ứng
//! dụng, gradient cho chữ hay viền, bóng cho chữ hay path, clip theo
//! path, blur, độ trong suốt cho cả nhóm, vẽ wgpu thô. Viewport lồng trong viewport bị bỏ qua
//! (chỉ một tầng) và được đếm ở `Diagnostics::viewports_skipped`. Thứ tự vẽ là thứ tự thêm vào list.
//! Độ sâu lồng (segment, nhóm clip, viewport tính chung) bị kẹp lúc dựng ở [`MAX_SEGMENT_DEPTH`].
//!
//! # Cái bị bỏ thì đi đâu
//! Không có primitive nào bị bỏ im lặng: glyph/viewport/hình bị bỏ vì giới hạn được đếm trong
//! [`crate::Diagnostics`] (đọc qua `ResourceStats::diagnostics`, lấy từ `OffscreenRenderer::resource_stats` hay
//! `Context::resource_stats`), và bộ vẽ offscreen trả [`crate::Error`] khi vượt ngân sách hoặc mất glyph. Đường cửa
//! sổ và headless không có kênh lỗi theo khung nên chỉ đếm: ứng dụng đọc bộ đếm qua `Context::resource_stats` (ảnh
//! chụp lúc bắt đầu sự kiện).

use std::sync::Arc;

use crate::error::Error;
use crate::geometry::{Color, Point, Rect};
use crate::graphics::effect::BoxShadow;
use crate::graphics::gradient::Paint;
use crate::graphics::path::{FillRule, Path, PathStyle, StrokeStyle};
use crate::graphics::quads::QuadGroupPrimitive;
use crate::graphics::texture::{PixelRegion, TextureHandle};
use crate::text::{Span, TextLayoutError, TextStyle};

pub(crate) mod layer;
#[cfg(test)]
mod layer_tests;

use layer::LayerPrimitive;

/// Độ sâu lồng tối đa của [`ClipGroup`] (đề xuất ban đầu, chưa đo). Nhóm sâu hơn bị từ chối khi dựng.
pub const MAX_CLIP_DEPTH: usize = 16;

/// Số nhóm clip bo góc ([`ClipShape::RoundedRect`]) lồng nhau tối đa; nhóm sâu hơn bị [`ClipGroup::new`] từ chối.
///
/// Đếm xuyên [`SegmentPrimitive`] và nhóm clip chữ nhật, đếm lại từ đầu trong nội dung của mỗi viewport. Nhóm bán kính 0
/// cũng tính. Nhóm này vẫn tính vào [`MAX_CLIP_DEPTH`]. Trần có thể TĂNG ở bản sau, nên đừng viết mã dựa vào việc bị từ
/// chối; gặp [`Error::InvalidClip`] vì quá trần thì lùi về [`ClipShape::Rect`].
pub const MAX_ROUNDED_CLIP_DEPTH: usize = 4;

/// Độ sâu lồng tối đa của MỌI [`DisplayList`]. "Lệnh lồng" là lệnh có nội dung là một list khác:
/// [`SegmentPrimitive`], [`ClipGroup`] và [`ViewportPrimitive`], ba loại TÍNH CHUNG một độ sâu. Lệnh lồng
/// nằm thẳng trong list có độ sâu 1; lệnh lồng trong nội dung một lệnh lồng độ sâu `d` có độ sâu `d + 1`
/// (nội dung viewport KHÔNG tính lại từ 0). Độ sâu của list là độ sâu lớn nhất của các lệnh lồng trong
/// nó ([`DisplayList::depth`]; 0 nếu không có lệnh lồng).
///
/// # Bất biến lúc dựng
/// Không list nào sâu hơn trần: [`DisplayList::push`] (mọi `push_*` đi qua nó; đây là đường DUY NHẤT thêm
/// lệnh vào list) KẸP lệnh vừa thêm. Nếu lệnh đó làm list sâu hơn trần thì mọi lệnh lồng trong nó nằm ở
/// độ sâu vượt trần (tính từ list đang dựng) bị bỏ cùng nội dung của chúng; không panic, không lỗi. Mỗi
/// lệnh bị bỏ (lệnh ngoài cùng vượt trần, không tính các tầng bên trong nó) được ghi vào list trực tiếp
/// chứa nó, và mỗi lần vẽ, bộ vẽ cộng số này của phần được vẽ vào `Diagnostics::nested_too_deep`. List
/// dựng từ dưới lên, và lệnh sâu hơn trần tính từ một list con thì cũng sâu hơn trần tính từ mọi list chứa
/// nó, nên kết quả đúng bằng "bỏ mọi lệnh lồng sâu hơn trần tính từ list được vẽ". Segment có nội dung bị
/// kẹp nhận `Arc` nội dung mới khi `Arc` cũ đang được chia sẻ (chỗ khác dùng cùng `Arc` không bị đổi), nên
/// nhánh đó mất phần dùng lại của damage; chỉ xảy ra ở list chạm trần.
///
/// Vì bất biến này, mọi phép duyệt đệ quy trên list (`Clone`, `Debug`, bộ vẽ, damage) có độ sâu đệ quy
/// không quá trần cộng một; huỷ và so sánh (`==`) vẫn không đệ quy.
///
/// Lý do chọn 64: bộ vẽ duyệt lệnh lồng bằng đệ quy (mỗi tầng một khung `add_list`, cộng một khung so
/// damage khi nhánh đổi), nên stack cần tăng tuyến tính theo độ sâu: đo được khoảng 2,8 KiB mỗi tầng ở bản
/// debug và 0,7 KiB ở bản release (Linux x86-64). Vẽ không trần thì tràn stack 1 MiB (cỡ luồng chính
/// Windows) từ khoảng 357 tầng ở debug và 1 365 tầng ở release; 64 tầng dùng khoảng 180 KiB ở debug. Cách
/// đo: `changes/E-D1.md`. Cây widget thật hiếm khi sâu quá vài chục tầng.
///
/// ```
/// use macon_engine::display_list::{DisplayList, MAX_SEGMENT_DEPTH, SegmentKey, SegmentPrimitive};
///
/// let mut list = DisplayList::new();
/// for key in 0..1_000 {
///     let mut outer = DisplayList::new();
///     outer.push_segment(SegmentPrimitive::new(SegmentKey(key), list));
///     list = outer;
/// }
/// assert_eq!(list.depth(), MAX_SEGMENT_DEPTH);
/// ```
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

/// Hình chữ nhật tô màu hoặc gradient, tuỳ chọn bo góc và viền.
///
/// Struct này (và `Border`, `TextPrimitive`, `ViewportPrimitive`) là `#[non_exhaustive]`: bên ngoài
/// crate không dựng bằng cú pháp literal `RectPrimitive { .. }` mà dùng hàm dựng (`new`, `rounded`,
/// `bordered`, `with_paint`), để thêm trường không phá mã dựng hình của người dùng.
///
/// # Không còn `Copy`
/// Từ khi có trường `paint`, `RectPrimitive` chỉ `Clone` (không `Copy`): chỗ chép ngầm (`*r` từ
/// `&RectPrimitive`, dùng lại một biến sau khi truyền theo giá trị) phải gọi `.clone()`. `clone` không
/// cấp phát: paint nằm sau `Arc`, chép hình chỉ tăng bộ đếm tham chiếu.
///
/// # Gradient
/// Bộ vẽ GPU tính màu gradient ở từng pixel (tâm pixel vật lý) theo cùng thuật toán với
/// [`LinearGradient::sample`](crate::graphics::gradient::LinearGradient::sample) và
/// [`RadialGradient::sample`](crate::graphics::gradient::RadialGradient::sample): nội suy Linear RGB
/// premultiplied, nhưng bằng `f32`. Sai số đã kiểm không quá 3/255 mỗi kênh (hợp lên nền như golden CPU)
/// ở scale 1; 1,25; 1,5; 2, với pixel trong `[0, 4096)²` px vật lý của đích, `|t| <= 9` tại pixel đó và
/// hai offset khác nhau liền kề cách nhau ít nhất 0,05 (trùng nhau thì được), trong ba nhóm hình học. Gọi
/// `O` là điểm đầu (tuyến tính) hay tâm (xuyên tâm), `L` là `|end − start|` hay bán kính, đều tính bằng dp:
/// - `O` trong `[900, 1100]²`, `L` từ 10 tới 100 (tuyến tính, pixel cách `O` tới 900 dọc trục và 200
///   ngang trục) hay từ 5 tới 300 (xuyên tâm, pixel cách `O` tới 800) (mô hình CPU của shader, 2.000 ca
///   ngẫu nhiên);
/// - `|O|` từ 1e3 tới 1e20 (tuyến tính tới 1e19, vì `|end − start|²` phải hữu hạn trong `f32`), hướng bất
///   kỳ, `|O| / L` từ 0,2 tới 9 (mô hình CPU, 2.000 ca ngẫu nhiên), cùng các ca cố định tâm và bán kính cùng
///   lớn tới `1e20` / `1e19` (mô hình CPU, và trên GPU ở vùng 160 × 48 dp);
/// - 8 ô golden và các ca thêm (32 stop, chuyển cứng, gradient dài `1e-3` dp…) trên GPU.
///
/// Điều kiện loại trừ: pixel mà `t` (tính bằng `f64`) cách một điểm gián đoạn (chuyển cứng, chỗ nối của
/// `Repeat`) dưới `1e-4 · (1 + |t|)` có thể lấy màu bên này hoặc bên kia, không được so. Ngoài các nhóm
/// trên chưa kiểm sai số: sai số của `t` tăng theo `(|p| + |O|) / L` (gradient ngắn đặt xa gốc toạ độ) và
/// sai số màu tăng khi stop sát nhau hơn. Với toạ độ hữu hạn bất kỳ, màu luôn hữu hạn, không NaN: `Clamp`
/// cho đúng màu đầu mút ở pixel có `t` ra ngoài `[0, 1]` quá sai số đó (hình học cực lớn hay cực nhỏ cũng
/// vậy, trừ pixel cách đường/điểm `t = 0` dưới `2^−64` px), `Repeat`/`Reflect` cho một màu của gradient
/// (không hứa đúng pha khi `|t|` rất lớn).
///
/// Có viền thì dải chuyển giữa viền và nền (khử răng cưa) được trộn ở màu **premultiplied** (màu viền
/// nhân alpha, trộn với màu gradient theo độ phủ của nền). Hình tô đặc trộn dải này ở alpha thẳng rồi mới
/// nhân, nên hai cách cho kết quả khác nhau **chỉ** ở dải viền/nền và chỉ khi alpha của viền và của nền
/// khác nhau; trong nền, trên viền và ở cạnh ngoài, công thức trùng hình tô đặc.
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
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RectPrimitive {
    /// Vùng vẽ (dp).
    pub rect: Rect,
    /// Màu nền khi `paint` là `None`. Khi có `paint`, đây là **màu lùi**: bộ vẽ tô `fill` (cùng hình,
    /// cùng viền) nếu không vẽ được gradient (trần stop của khung, ngân sách, device không hỗ trợ), và
    /// đếm vào `Diagnostics::effects_skipped`. Nên đặt màu đại diện của gradient (vd. màu stop đầu).
    pub fill: Color,
    /// Bán kính bo góc (dp).
    pub corner_radius: f32,
    /// Viền, nếu có.
    pub border: Option<Border>,
    /// Gradient tô nền (thay `fill`), đặt bằng [`RectPrimitive::with_paint`]. `Arc`: `clone` của hình
    /// không cấp phát. Toạ độ của gradient (`start`/`end`, `center`/`radius`) tính trong cùng hệ toạ độ
    /// với `rect` (dp, tuyệt đối), không tương đối với góc hình. `Some(Paint::Solid(c))` gán thẳng vào
    /// trường được vẽ như `fill = c` (không lỗi, không đếm).
    pub paint: Option<Arc<Paint>>,
    /// Bóng ngoài (ngữ nghĩa CSS `box-shadow`), đặt bằng [`RectPrimitive::with_shadow`]. Vẽ ngay trước hình,
    /// bị cắt trong vùng của chính hình. `Arc`: `clone` của hình không cấp phát; so sánh (`==`, damage) theo
    /// **giá trị** của bóng. Tham số gán thẳng được kẹp lại lúc vẽ như ở [`BoxShadow`].
    pub shadow: Option<Arc<BoxShadow>>,
    /// Bóng trong (ngữ nghĩa CSS `inset`), đặt bằng [`RectPrimitive::with_inner_shadow`]. Vẽ ngay sau hình,
    /// trong vùng bên trong viền (không viền: cả hình). Như `shadow` về `Arc`, so sánh và kẹp.
    pub inner_shadow: Option<Arc<BoxShadow>>,
}

impl RectPrimitive {
    /// Hình chữ nhật tô đặc, không bo góc, không viền.
    pub const fn new(rect: Rect, fill: Color) -> Self {
        Self {
            rect,
            fill,
            corner_radius: 0.0,
            border: None,
            paint: None,
            shadow: None,
            inner_shadow: None,
        }
    }

    /// Đặt cách tô nền. `Paint::Solid(c)` chuẩn hoá thành `fill = c`, `paint = None`; gradient đặt
    /// `paint` và giữ `fill` làm màu lùi.
    ///
    /// ```
    /// use macon_engine::display_list::RectPrimitive;
    /// use macon_engine::geometry::{Color, Point, Rect, Size};
    /// use macon_engine::graphics::gradient::{GradientStop, LinearGradient, Spread};
    ///
    /// let rect = Rect::new(Point::new(10.0, 10.0), Size::new(100.0, 40.0));
    /// let red = Color::rgb(1.0, 0.0, 0.0);
    /// let blue = Color::rgb(0.0, 0.0, 1.0);
    /// // Toạ độ gradient cùng hệ với `rect`: từ cạnh trái tới cạnh phải của hình.
    /// let gradient = LinearGradient::new(
    ///     Point::new(10.0, 0.0),
    ///     Point::new(110.0, 0.0),
    ///     vec![GradientStop::new(0.0, red), GradientStop::new(1.0, blue)],
    ///     Spread::Clamp,
    /// )
    /// .expect("gradient hợp lệ");
    /// let shape = RectPrimitive::new(rect, red).rounded(8.0).with_paint(gradient);
    /// assert!(shape.paint.is_some());
    /// assert_eq!(shape.fill, red); // màu lùi
    /// let solid = RectPrimitive::new(rect, red).with_paint(blue);
    /// assert_eq!((solid.fill, solid.paint), (blue, None));
    /// ```
    #[must_use]
    pub fn with_paint(mut self, paint: impl Into<Paint>) -> Self {
        match paint.into() {
            Paint::Solid(color) => {
                self.fill = color;
                self.paint = None;
            }
            gradient => self.paint = Some(gradient.into()),
        }
        self
    }

    /// Đặt bóng ngoài (ngữ nghĩa CSS `box-shadow`, xem [`BoxShadow`]); gọi lại thì bóng sau thay bóng trước
    /// (một bóng ngoài mỗi hình). Nhiều bóng: thêm hình trong suốt chỉ mang bóng. Không `const` (bóng nằm sau
    /// `Arc`, cấp phát một lần ở đây; `clone` của hình sau đó không cấp phát).
    ///
    /// ```
    /// use macon_engine::display_list::RectPrimitive;
    /// use macon_engine::geometry::{Color, Point, Rect, Size};
    /// use macon_engine::graphics::effect::BoxShadow;
    ///
    /// let card = Rect::new(Point::new(24.0, 24.0), Size::new(300.0, 200.0));
    /// let shape = RectPrimitive::new(card, Color::WHITE)
    ///     .rounded(12.0)
    ///     .with_shadow(BoxShadow::css(0.0, 8.0, 24.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.3)))
    ///     .with_inner_shadow(BoxShadow::new(Point::new(0.0, 1.0), 0.5, Color::new(1.0, 1.0, 1.0, 0.25)));
    /// assert_eq!(shape.shadow.as_deref().map(|s| s.sigma), Some(12.0));
    /// assert!(shape.inner_shadow.is_some());
    /// ```
    #[must_use]
    pub fn with_shadow(mut self, shadow: BoxShadow) -> Self {
        self.shadow = Some(Arc::new(shadow.effective()));
        self
    }

    /// Đặt bóng trong (ngữ nghĩa CSS `inset`, xem [`BoxShadow`]); gọi lại thì bóng sau thay bóng trước (một bóng
    /// trong mỗi hình). Không `const`, như [`RectPrimitive::with_shadow`].
    #[must_use]
    pub fn with_inner_shadow(mut self, shadow: BoxShadow) -> Self {
        self.inner_shadow = Some(Arc::new(shadow.effective()));
        self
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

/// Path 2D (dp) tô hoặc vẽ nét, có màu và có thể dịch.
///
/// Bộ vẽ tessellate path ở pixel vật lý và giữ lưới trong cache theo khoá ([`Path`], kiểu, scale), nên vẽ
/// lại cùng một `Path` (cùng `Arc`, kể cả `clone`) ở khung sau không dựng lại lưới. `offset` dịch lưới sau
/// tessellation: cuộn một hình chỉ đổi `offset`, không dựng lại `Path`. Ở `Msaa::Off` cạnh path có răng
/// cưa (1 mẫu mỗi pixel). Ở `Msaa::X4` path vẽ ở 4 mẫu như mọi hình; ở `Msaa::Auto` chỉ pass (lớp chính hay
/// viewport) có path vẽ 4 mẫu, mọi pass khác 1 mẫu. Ở 4 mẫu, vị trí của bốn mẫu trong pixel do adapter quyết định (engine
/// không đặt hay kiểm lúc chạy).
///
/// # Gradient
/// `paint` (đặt bằng [`PathPrimitive::with_paint`]) tô cả phần tô lẫn nét. Toạ độ của gradient cùng hệ với `path`
/// (trước `offset`) và dịch cùng `offset`, nên cuộn bằng `offset` không làm gradient trôi. Màu được tính một lần mỗi
/// pixel ở tâm pixel cho mỗi tam giác của lưới; gradient có alpha trên nét tự cắt hay chỗ nối trộn hai lần ở chỗ chồng
/// (sẫm hơn), như màu đặc có alpha. Gradient không vẽ được mà path vẫn vẽ được thì path được tô bằng `color` (màu lùi)
/// và `Diagnostics::effects_skipped` tăng một: device có storage buffer nhưng giới hạn binding nhỏ hơn gradient lớn nhất,
/// tổng stop của khung vượt trần, buffer paint của lớp còn chỗ cho bản ghi màu 32 B của path nhưng không đủ cho cả
/// gradient, hay ngân sách chỉ đủ cho lưới và bản ghi. Ba trường hợp sau (trần stop, chỗ của buffer paint, ngân sách) làm
/// khung coi như có primitive bị bỏ (khung sau vẽ lại toàn bộ); lùi vì device thì không. Device không có storage buffer ở
/// fragment shader, hay buffer paint của lớp không còn 32 B cho bản ghi, thì không có màu lùi: path bị bỏ và đếm ở
/// `Diagnostics::paths_dropped`. Miền chính xác như gradient của [`RectPrimitive`].
///
/// Path không vẽ được thì không bị bỏ im lặng: tràn toạ độ sau scale, trường [`StrokeStyle`] gán thẳng
/// không hợp lệ (vd. NaN) hay thiếu chỗ đều đếm ở `Diagnostics::paths_dropped`. Hết công tessellation
/// của khung (chỉ cửa sổ và headless) thì path được hoãn, đếm ở `Diagnostics::paths_deferred`, và bộ vẽ tự
/// xin khung tiếp. Số khung tự xin liền nhau luôn bị chặn (không lặp vô tận): mỗi chuỗi tự xin tối đa số path hoãn ở
/// khung đầu chuỗi; list đổi ở khung tự xin (cùng scale, cùng cỡ đích) mở chuỗi mới, tối đa 4 lần liền. Ngoại lệ: từ
/// lần đổi thứ 5 trong cùng đợt tự xin, list mới không mở chuỗi nên bộ vẽ có thể thôi tự xin ngay ở khung đầu của nó dù
/// còn path hoãn; phần path hoãn còn lại chờ khung do ứng dụng tự yêu cầu (khung đó bắt đầu lại việc tự xin). Path chắc chắn
/// có kết quả sau tối đa `N` khung (`N` = số path chưa có lưới trong cache ở khung đầu) chỉ khi list, scale và cỡ đích
/// không đổi, cửa sổ không bị ẩn và không path nào thiếu ngân sách; ngoài các điều kiện đó bộ vẽ có thể thôi tự xin
/// khi còn path hoãn, và path đó chờ khung do ứng dụng hay sự kiện xin.
///
/// Cache lưới có trần nội bộ 8 MiB (CPU) cho phần không ghim; tập lưới của chính khung đang vẽ được vượt trần.
///
/// Struct `#[non_exhaustive]`: ngoài crate dựng bằng [`PathPrimitive::fill`]/[`PathPrimitive::stroke`].
///
/// ```
/// use macon_engine::display_list::{DisplayList, PathPrimitive};
/// use macon_engine::geometry::{Color, Point};
/// use macon_engine::graphics::path::{FillRule, PathBuilder, StrokeStyle};
///
/// let mut builder = PathBuilder::new();
/// builder
///     .move_to(Point::new(0.0, 0.0))
///     .line_to(Point::new(40.0, 0.0))
///     .line_to(Point::new(20.0, 30.0))
///     .close();
/// let triangle = builder.finish().expect("path hợp lệ");
/// let red = Color::rgb(1.0, 0.0, 0.0);
///
/// let mut list = DisplayList::new();
/// // Tô, dịch tới (10, 10): lưới trong cache vẫn là lưới ở gốc.
/// list.push_path(
///     PathPrimitive::fill(triangle.clone(), FillRule::NonZero, red)
///         .with_offset(Point::new(10.0, 10.0)),
/// );
/// // Nét dày 2 dp của cùng path.
/// let stroke = StrokeStyle::new(2.0).expect("độ rộng hợp lệ");
/// list.push_path(PathPrimitive::stroke(triangle.clone(), stroke, Color::BLACK));
/// assert_eq!(list.len(), 2);
///
/// // `Paint::Solid` thành màu, không phải paint.
/// let blue = Color::rgb(0.0, 0.0, 1.0);
/// let solid = PathPrimitive::fill(triangle, FillRule::EvenOdd, red).with_paint(blue);
/// assert_eq!((solid.color, solid.paint), (blue, None));
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PathPrimitive {
    /// Hình (dp). `Arc` bên trong: `clone` không cấp phát và giữ nguyên số nhận dạng (khoá cache).
    pub path: Path,
    /// Tô theo luật hay vẽ nét theo kiểu.
    pub style: PathStyle,
    /// Màu tô hay màu nét. Khi có `paint`, đây là **màu lùi**, như `RectPrimitive::fill`.
    pub color: Color,
    /// Gradient (thay `color`), đặt bằng [`PathPrimitive::with_paint`]; toạ độ cùng hệ với `path` (trước
    /// `offset`), dịch cùng `offset`. Không vẽ được thì bộ vẽ tô `color` và đếm vào `Diagnostics::effects_skipped`
    /// (mục "Gradient" ở trên).
    pub paint: Option<Arc<Paint>>,
    /// Dịch (dp), áp sau tessellation.
    pub offset: Point,
}

impl PathPrimitive {
    /// Tô `path` theo luật `rule` bằng màu `color`, không dịch.
    pub fn fill(path: Path, rule: FillRule, color: Color) -> Self {
        Self::new(path, PathStyle::Fill(rule), color)
    }

    /// Vẽ nét của `path` theo `style` bằng màu `color`, không dịch.
    pub fn stroke(path: Path, style: StrokeStyle, color: Color) -> Self {
        Self::new(path, PathStyle::Stroke(style), color)
    }

    fn new(path: Path, style: PathStyle, color: Color) -> Self {
        Self {
            path,
            style,
            color,
            paint: None,
            offset: Point::new(0.0, 0.0),
        }
    }

    /// Đặt cách tô. `Paint::Solid(c)` chuẩn hoá thành `color = c`, `paint = None`; gradient đặt `paint` và
    /// giữ `color` làm màu lùi (mục "Gradient" của [`PathPrimitive`]).
    #[must_use]
    pub fn with_paint(mut self, paint: impl Into<Paint>) -> Self {
        match paint.into() {
            Paint::Solid(color) => {
                self.color = color;
                self.paint = None;
            }
            gradient => self.paint = Some(gradient.into()),
        }
        self
    }

    /// Đặt độ dịch (dp), áp sau tessellation; đổi nó không dựng lại lưới.
    #[must_use]
    pub const fn with_offset(mut self, offset: Point) -> Self {
        self.offset = offset;
        self
    }
}

/// Đoạn chữ.
///
/// # Giới hạn glyph (đọc kỹ nếu vẽ nhiều chữ khác nhau)
/// Bộ vẽ giữ một cache glyph tối đa **4096 mục** (khoá = glyph x cỡ chữ x vị trí con pixel) và một
/// atlas 2048x2048. Khi cache hoặc atlas đầy GIỮA khung, các glyph/đoạn chữ còn lại của khung đó
/// KHÔNG được vẽ (đoạn chữ sau khi cache đầy bị bỏ nguyên khối); khung kế tiếp xoá cache và được vẽ
/// lại. Việc bị bỏ không gây panic mà được đếm trong [`crate::Diagnostics`]
/// (`glyphs_dropped`, `texts_skipped`, `glyphs_unsupported` cho glyph màu không vẽ được, vd. SVG): ứng dụng PHẢI chủ động
/// đọc qua `ResourceStats::diagnostics`, lấy từ `OffscreenRenderer::resource_stats` (offscreen trả thêm `Error`) hay
/// `Context::resource_stats` (cửa sổ và headless, ảnh chụp lúc bắt đầu sự kiện). Cỡ chữ không hợp lệ (NaN, vô cực,
/// <= 0) không vẽ gì; lớn hơn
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
/// khung; chuyển sự kiện chuột/phím vào nội dung do lớp UI làm. Viewport là một tầng lồng: độ sâu trong
/// nội dung của nó cộng tiếp độ sâu bên ngoài (xem [`MAX_SEGMENT_DEPTH`]); `content` sửa trực tiếp được
/// trước khi thêm vào list, phần sâu quá trần bị kẹp lúc [`DisplayList::push`].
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

/// Hình của một vùng clip. `#[non_exhaustive]`: sẽ thêm hình path.
///
/// Không `Copy`, chỉ `Clone`: hình path sẽ giữ dữ liệu dùng chung (`Arc`). Muốn dùng tiếp thì
/// `clone` trước khi chuyển quyền:
///
/// ```
/// use macon_engine::display_list::ClipShape;
/// use macon_engine::geometry::{Point, Rect, Size};
///
/// let shape = ClipShape::Rect(Rect::new(Point::new(0.0, 0.0), Size::new(8.0, 8.0)));
/// let moved = shape.clone();
/// assert_eq!(shape, moved);
/// ```
///
/// Dùng lại sau khi đã chuyển quyền là lỗi biên dịch:
///
/// ```compile_fail,E0382
/// use macon_engine::display_list::ClipShape;
/// use macon_engine::geometry::{Point, Rect, Size};
///
/// let shape = ClipShape::Rect(Rect::new(Point::new(0.0, 0.0), Size::new(8.0, 8.0)));
/// let moved = shape;
/// assert_eq!(shape, moved);
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ClipShape {
    /// Hình chữ nhật (dp). Cạnh cứng theo pixel vật lý (scissor), không khử răng cưa.
    Rect(Rect),
    /// Hình chữ nhật bo góc (dp), cạnh và góc khử răng cưa. Dựng bằng [`ClipShape::rounded_rect`]; `#[non_exhaustive]`: có
    /// thể thêm bán kính riêng từng góc, nên pattern phải có `..`.
    #[non_exhaustive]
    RoundedRect {
        /// Hình chữ nhật.
        rect: Rect,
        /// Bán kính của cả bốn góc, đã kẹp vào `[0, min(rộng, cao) / 2]`.
        radius: f32,
    },
}

impl ClipShape {
    /// Hình chữ nhật `rect` bo cả bốn góc bán kính `radius` (dp), cạnh và góc khử răng cưa.
    ///
    /// Bán kính âm hoặc `NaN` thành 0, lớn hơn nửa cạnh ngắn thì thành nửa cạnh ngắn. Hàm không báo lỗi và không panic với
    /// mọi đầu vào: `rect` không hữu hạn, hoặc rộng hay cao `<= 0`, được giữ nguyên và bị từ chối ở [`ClipGroup::new`] (vùng
    /// thu gọn về 0 thì bỏ hẳn nhóm).
    ///
    /// # Khác với [`ClipShape::Rect`]
    /// Cạnh KHÔNG làm tròn về lưới pixel: độ phủ của mỗi pixel ở mép tính như mép của
    /// [`RectPrimitive::rounded`], nên thẻ và clip cùng `rect`, cùng bán kính thì có cùng mép. Bán kính 0 với gốc và cỡ
    /// nguyên ở pixel vật lý cho đúng ảnh của `ClipShape::Rect`; lệch lưới thì cạnh mượt.
    ///
    /// # Viền lộ màu khoảng một pixel
    /// Độ phủ nhân vào TỪNG lệnh vẽ. Ở pixel mép chỉ phủ một phần, hai hình đục chồng nhau trong cùng nhóm để lộ một phần
    /// màu của hình dưới, dễ thấy khi hai màu tương phản mạnh (hàng trắng trên thẻ đỏ có viền hồng nhạt dày một pixel ở
    /// góc). Bên trong và bên ngoài mép đều đúng. Để giảm: đặt cạnh trùng lưới pixel vật lý (chỉ còn ở góc), và dùng
    /// [`ClipShape::Rect`] khi không cần bo góc.
    ///
    /// # Giới hạn
    /// Lồng nhau tối đa [`MAX_ROUNDED_CLIP_DEPTH`] nhóm. Hình có toạ độ, cỡ hay cạnh phải/dưới vượt 32768 pixel vật lý chỉ
    /// cắt theo hộp bao, góc vuông.
    ///
    /// ```
    /// use macon_engine::display_list::{ClipGroup, ClipShape, DisplayList};
    /// use macon_engine::geometry::{Point, Rect, Size};
    ///
    /// # fn main() -> Result<(), macon_engine::Error> {
    /// let card = Rect::new(Point::new(8.0, 8.0), Size::new(120.0, 80.0));
    /// let mut list = DisplayList::new();
    /// list.push_clip(ClipGroup::new(ClipShape::rounded_rect(card, 12.0), DisplayList::new())?);
    ///
    /// // Bán kính quá lớn thì thành nửa cạnh ngắn.
    /// match ClipShape::rounded_rect(card, 1_000.0) {
    ///     ClipShape::RoundedRect { radius, .. } => assert_eq!(radius, 40.0),
    ///     _ => unreachable!(),
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn rounded_rect(rect: Rect, radius: f32) -> Self {
        let half = rect.size.width.min(rect.size.height) / 2.0;
        // Không dùng `clamp`: nó panic khi cận trên âm hoặc NaN. `max` và `min` bỏ qua NaN.
        let radius = radius.max(0.0).min(half.max(0.0));
        Self::RoundedRect { rect, radius }
    }
}

/// Độ sâu lồng clip lớn nhất của một list: mọi nhóm, và riêng nhóm bo góc.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ClipDepths {
    all: usize,
    rounded: usize,
}

/// Nhóm clip: mọi lệnh trong `content` chỉ hiện trong `shape`; lệnh ngoài nhóm không bị ảnh hưởng.
///
/// Clip lồng nhau **giao** với clip cha. Áp dụng cho hình, bóng, chữ, path, ảnh và viewport (cắt phần ghép).
/// `content` của một viewport có toạ độ riêng: clip bên ngoài cắt ảnh ghép, clip bên trong chỉ có
/// tác dụng trong viewport đó (độ sâu tính riêng từng viewport).
///
/// # Cạnh
/// [`ClipShape::Rect`]: hình chữ nhật được đổi sang pixel vật lý cùng quy tắc với viewport (làm tròn gốc, `ceil` kích
/// thước) rồi vẽ bằng scissor, nên cạnh clip luôn khớp pixel và không mượt.
/// [`ClipShape::RoundedRect`]: cạnh và góc khử răng cưa, không làm tròn; ở mép có thể lộ màu của hình bị che khoảng một
/// pixel (xem [`ClipShape::rounded_rect`]). Clip bo góc lồng nhau lấy độ phủ NHỎ NHẤT, nên hai clip chung cạnh không làm mép
/// mỏng đi.
///
/// Dựng bằng [`ClipGroup::new`]: dữ liệu sai bị từ chối ngay, nên `DisplayList` không chứa nhóm sai.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipGroup {
    shape: ClipShape,
    content: Box<DisplayList>,
    /// Độ sâu lồng của chính nhóm này (nhóm không lồng = 1), đã kiểm `<= MAX_CLIP_DEPTH`.
    depth: usize,
    /// Số nhóm bo góc lồng nhau, tính cả nhóm này nếu nó bo góc; đã kiểm `<= MAX_ROUNDED_CLIP_DEPTH`.
    rounded_depth: usize,
}

impl ClipGroup {
    /// Nhóm clip `shape` bao `content`.
    ///
    /// Lỗi ([`Error::InvalidClip`]): hình không hữu hạn, rộng hoặc cao `<= 0`, hoặc độ sâu lồng
    /// vượt [`MAX_CLIP_DEPTH`], hoặc số nhóm bo góc lồng nhau vượt [`MAX_ROUNDED_CLIP_DEPTH`].
    pub fn new(shape: ClipShape, content: DisplayList) -> Result<Self, Error> {
        let (ClipShape::Rect(rect) | ClipShape::RoundedRect { rect, .. }) = shape;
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
        let group = Self::with_depths(shape, content);
        let (depth, rounded_depth) = (group.depth, group.rounded_depth);
        if depth > MAX_CLIP_DEPTH {
            return Err(Error::InvalidClip(format!(
                "clip depth {depth} exceeds the limit of {MAX_CLIP_DEPTH}"
            )));
        }
        if rounded_depth > MAX_ROUNDED_CLIP_DEPTH {
            return Err(Error::InvalidClip(format!(
                "rounded clip depth {rounded_depth} exceeds the limit of {MAX_ROUNDED_CLIP_DEPTH}"
            )));
        }
        Ok(group)
    }

    /// Nhóm chưa kiểm gì, hai độ sâu tính từ `content`.
    fn with_depths(shape: ClipShape, content: DisplayList) -> Self {
        let mut group = Self {
            shape,
            content: Box::new(content),
            depth: 0,
            rounded_depth: 0,
        };
        group.count_depths();
        group
    }

    /// Tính lại hai độ sâu lưu sẵn từ nội dung.
    fn count_depths(&mut self) {
        let inner = self.content.clip_depths();
        self.depth = 1 + inner.all;
        self.rounded_depth =
            inner.rounded + usize::from(matches!(self.shape, ClipShape::RoundedRect { .. }));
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
/// `FrameStats::duplicate_segment_keys`). Engine báo damage qua `FrameStats` (`full_redraw`,
/// `damage_rects` sau gộp vùng, `damage_px`, `damage_px_merged`). Mọi khung vẫn được vẽ toàn bộ, trừ
/// `OffscreenRenderer` bật `OffscreenConfig::with_retained_target`: nó có thể chỉ vẽ lại vùng damage.
///
/// # So sánh
/// Hai segment bằng nhau khi cùng khoá và cùng con trỏ `Arc` hoặc nội dung bằng nhau (`==`). Cùng con trỏ
/// thì bằng nhau mà không so nội dung, kể cả khi nội dung có `NaN` (khác với so nội dung).
///
/// # Độ sâu lồng
/// Segment là một tầng lồng (tính chung với nhóm clip và viewport). List không bao giờ sâu hơn
/// [`MAX_SEGMENT_DEPTH`]: phần sâu hơn bị kẹp lúc thêm vào list ([`DisplayList::push`]) và được đếm ở
/// `Diagnostics::nested_too_deep` mỗi lần vẽ. Chép một segment chỉ chép `Arc`, không chép nội dung.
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
    clip_depths: ClipDepths,
}

impl SegmentPrimitive {
    /// Segment khoá `key` với nội dung `content` (một `DisplayList` hoặc một `Arc<DisplayList>` dùng
    /// lại từ khung trước).
    pub fn new(key: SegmentKey, content: impl Into<Arc<DisplayList>>) -> Self {
        let content = content.into();
        let clip_depths = content.clip_depths();
        Self {
            key,
            content,
            clip_depths,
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

/// Cách lấy mẫu texture khi vẽ ảnh ([`ImagePrimitive::with_sampling`]).
///
/// ```
/// use macon_engine::display_list::ImageSampling;
///
/// assert_eq!(ImageSampling::default(), ImageSampling::Linear);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ImageSampling {
    /// Nội suy hai chiều giữa bốn texel gần nhất.
    #[default]
    Linear,
    /// Lấy đúng một texel, không nội suy. Tâm pixel rơi đúng biên hai texel thì lấy texel bên phải, bên dưới.
    Nearest,
}

/// Ảnh: vẽ một texture của ứng dụng (hay một vùng của nó) vào `rect` (dp), co giãn cho vừa.
///
/// Đích theo lưới pixel như [`ViewportPrimitive`]: gốc làm tròn, cỡ làm tròn lên; cạnh ảnh không khử răng cưa. Texture phải
/// do chính bộ vẽ đang vẽ tạo ra. Mẫu `Linear` không lấy màu ngoài vùng nguồn, nên các sprite sát nhau trong một atlas
/// không lẫn vào nhau.
///
/// Ảnh nhìn thấy được mà không vẽ được thì bị bỏ, không làm hỏng khung, và đếm ở `Diagnostics::images_skipped`: texture đã
/// huỷ, của bộ vẽ khác hay ở trạng thái `Failed`; vùng nguồn không còn texel nào sau khi kẹp vào texture; hoặc thiếu
/// `ResourceBudget` (đếm thêm `over_budget`, bộ vẽ offscreen trả lỗi). Ảnh không nhìn thấy (đích rỗng hay toạ độ không hữu
/// hạn, opacity 0, nằm ngoài clip hay ngoài đích) thì không vẽ và không đếm.
///
/// Struct `#[non_exhaustive]`: ngoài crate dựng bằng [`ImagePrimitive::new`] và các hàm `with_*`.
///
/// ```no_run
/// use macon_engine::display_list::{ImagePrimitive, ImageSampling};
/// use macon_engine::geometry::{Point, Rect, Size};
/// use macon_engine::graphics::texture::{PixelRegion, TextureHandle};
///
/// fn sprite(atlas: TextureHandle) -> ImagePrimitive {
///     ImagePrimitive::new(atlas, Rect::new(Point::new(10.0, 10.0), Size::new(32.0, 32.0)))
///         .with_source(PixelRegion { x: 16, y: 0, width: 16, height: 16 })
///         .with_sampling(ImageSampling::Nearest)
///         .with_opacity(0.5)
/// }
/// # let _ = sprite;
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ImagePrimitive {
    /// Texture cần vẽ.
    pub texture: TextureHandle,
    /// Đích (dp).
    pub rect: Rect,
    /// Vùng nguồn, kẹp vào texture khi vẽ; `None`: cả texture.
    pub source: Option<PixelRegion>,
    /// Cách lấy mẫu.
    pub sampling: ImageSampling,
    /// Độ đục, nhân vào màu và alpha của ảnh. Gán thẳng ngoài `[0, 1]` thì bộ vẽ kẹp; NaN thành 0.
    pub opacity: f32,
}

impl ImagePrimitive {
    /// Cả `texture` vẽ vào `rect` (dp), lấy mẫu `Linear`, opacity 1.
    pub const fn new(texture: TextureHandle, rect: Rect) -> Self {
        Self {
            texture,
            rect,
            source: None,
            sampling: ImageSampling::Linear,
            opacity: 1.0,
        }
    }

    /// Chỉ vẽ vùng `source` của texture.
    pub const fn with_source(mut self, source: PixelRegion) -> Self {
        self.source = Some(source);
        self
    }

    /// Đặt cách lấy mẫu.
    pub const fn with_sampling(mut self, sampling: ImageSampling) -> Self {
        self.sampling = sampling;
        self
    }

    /// Đặt opacity, kẹp vào `[0, 1]`; NaN thành 0.
    pub fn with_opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self.opacity = self.effective_opacity();
        self
    }

    /// Opacity thật khi vẽ: `opacity` kẹp vào `[0, 1]`, NaN thành 0.
    pub(crate) fn effective_opacity(&self) -> f32 {
        if self.opacity.is_nan() {
            0.0
        } else {
            self.opacity.clamp(0.0, 1.0)
        }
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
    /// Path 2D tô hoặc vẽ nét.
    Path(PathPrimitive),
    /// Ảnh: texture của ứng dụng.
    Image(ImagePrimitive),
    /// A retained group of quads seen through a 2D camera (**Experimental**).
    Quads(QuadGroupPrimitive),
    /// Lớp (WP-LAYER, chưa công khai: ngoài crate không dựng được; xem `display_list/layer.rs`).
    #[doc(hidden)]
    Layer(LayerPrimitive),
    /// Ô 3D (ADR 0020), chỉ biên dịch trong test tới khi mở API (WP-3D bước 8).
    #[cfg(test)]
    Scene3d(Arc<crate::graphics::scene3d::Scene3dPrimitive>),
}

impl Primitive {
    /// Nội dung lồng (segment, nhóm clip, viewport, lớp); `None` cho lệnh lá.
    fn nested(&self) -> Option<&DisplayList> {
        match self {
            Primitive::Segment(segment) => Some(&segment.content),
            Primitive::Clip(group) => Some(&group.content),
            Primitive::Viewport(viewport) => Some(&viewport.content),
            Primitive::Layer(layer) => Some(&layer.content),
            Primitive::Rect(_)
            | Primitive::Text(_)
            | Primitive::Path(_)
            | Primitive::Image(_)
            | Primitive::Quads(_) => None,
            #[cfg(test)]
            Primitive::Scene3d(_) => None,
        }
    }

    /// ĐIỂM DUY NHẤT của quy tắc đếm độ sâu ([`MAX_SEGMENT_DEPTH`]): độ sâu mà lệnh này chiếm khi nằm
    /// thẳng trong một list. Lệnh lá: 0; lệnh lồng (mọi loại, kể cả lớp): 1 cộng độ sâu nội dung.
    fn nesting(&self) -> usize {
        #[cfg(test)]
        match self {
            Primitive::Viewport(_) if depth_mutated(DepthMutation::ViewportCountedApart) => {
                return 1;
            }
            Primitive::Clip(group) if depth_mutated(DepthMutation::ClipNotCounted) => {
                return group.content.depth;
            }
            Primitive::Layer(layer) if depth_mutated(DepthMutation::LayerNotCounted) => {
                return layer.content.depth;
            }
            _ => {}
        }
        self.nested().map_or(0, |content| 1 + content.depth)
    }

    /// ĐIỂM DUY NHẤT của quy tắc đếm độ sâu lớp (`layer::MAX_LAYER_DEPTH`): số lớp lồng lớn nhất trên một đường đi từ
    /// lệnh này. Lớp: độ sâu lưu sẵn của nó (1 cộng độ sâu lớp của nội dung); lệnh lồng khác: độ sâu lớp của nội dung
    /// (xuyên `Clip`, `Segment` và `Viewport`: viewport không đặt lại, Q24); lệnh lá: 0.
    fn layer_depth(&self) -> usize {
        #[cfg(test)]
        match self {
            Primitive::Segment(_) if depth_mutated(DepthMutation::LayerDepthSkipsSegment) => {
                return 0;
            }
            Primitive::Viewport(_) if depth_mutated(DepthMutation::LayerDepthResetsAtViewport) => {
                return 0;
            }
            _ => {}
        }
        match self {
            Primitive::Layer(layer) => layer.depth,
            _ => self.nested().map_or(0, |content| content.layer_depth),
        }
    }

    /// Số lớp trong lệnh này, kể cả chính nó, đệ quy qua mọi lệnh lồng; bão hoà ở `u32::MAX` (`saturating_add`:
    /// đúng hoặc bão hoà, 3.3).
    fn layer_count(&self) -> u32 {
        match self {
            Primitive::Layer(layer) => 1_u32.saturating_add(layer.content.layer_count),
            _ => self.nested().map_or(0, |content| content.layer_count),
        }
    }

    /// Số lớp có `Backdrop` trong lệnh này, kể cả chính nó; đệ quy và bão hoà như `layer_count`.
    fn backdrop_count(&self) -> u32 {
        let own = matches!(self, Primitive::Layer(layer) if layer.backdrop().is_some());
        self.nested()
            .map_or(0, |content| content.backdrop_count)
            .saturating_add(u32::from(own))
    }

    /// Kẹp nội dung của lệnh lồng này về độ sâu `budget` ([`DisplayList::limit_depth`]); lệnh lá: không
    /// làm gì. Độ sâu clip lưu sẵn (segment, nhóm clip, lớp) và độ sâu lớp lưu sẵn (lớp) được tính lại vì nội dung
    /// có thể mất nhóm clip hay lớp.
    fn limit_content(&mut self, budget: usize) {
        match self {
            Primitive::Segment(segment) => {
                if segment.content.depth > budget {
                    // Nội dung đang được chia sẻ thì chép (một tầng; nội dung lồng của nó có độ sâu bị
                    // chặn) rồi kẹp bản chép: chỗ khác dùng cùng `Arc` không bị đổi.
                    Arc::make_mut(&mut segment.content).limit_depth(budget);
                    segment.clip_depths = segment.content.clip_depths();
                }
            }
            Primitive::Clip(group) => {
                group.content.limit_depth(budget);
                group.count_depths();
            }
            Primitive::Viewport(viewport) => viewport.content.limit_depth(budget),
            Primitive::Layer(layer) => {
                #[cfg(test)]
                if depth_mutated(DepthMutation::LayerContentNotLimited) {
                    return;
                }
                // Như segment: nội dung chia sẻ thì kẹp bản chép.
                if layer.content.depth > budget {
                    Arc::make_mut(&mut layer.content).limit_depth(budget);
                    layer.clip_depths = layer.content.clip_depths();
                    layer.depth = 1 + layer.content.layer_depth;
                }
            }
            Primitive::Rect(_)
            | Primitive::Text(_)
            | Primitive::Path(_)
            | Primitive::Image(_)
            | Primitive::Quads(_) => {}
            #[cfg(test)]
            Primitive::Scene3d(_) => {}
        }
    }
}

/// Danh sách lệnh vẽ theo thứ tự từ dưới lên trên.
///
/// Vượt giới hạn (ngân sách tài nguyên, cache glyph 4096 mục, atlas) thì phần vượt bị bỏ và được đếm
/// trong [`crate::Diagnostics`], không im lặng; xem [`TextPrimitive`] và [`crate::ResourceBudget`].
/// Ứng dụng phải tự đọc Diagnostics để biết cảnh có bị cắt hay không.
///
/// Độ sâu lồng (segment, nhóm clip, viewport tính chung) không bao giờ vượt [`MAX_SEGMENT_DEPTH`]: phần
/// sâu hơn bị kẹp lúc thêm vào list ([`DisplayList::push`]). Vì vậy chép (`Clone`), in (`Debug`), vẽ và
/// tính damage đệ quy không quá trần đó; huỷ và so sánh (`==`) không đệ quy.
#[derive(Debug, Clone, Default)]
pub struct DisplayList {
    primitives: Vec<Primitive>,
    /// Độ sâu lồng lớn nhất của các lệnh trong list ([`Primitive::nesting`]), luôn `<= MAX_SEGMENT_DEPTH`.
    depth: usize,
    /// Số lệnh lồng bị bỏ khỏi CHÍNH list này (không gồm list con) vì sâu hơn trần ([`Self::limit_depth`]).
    /// Không tham gia `==` (không đổi ảnh vẽ); bộ vẽ cộng vào `Diagnostics::nested_too_deep`.
    too_deep: usize,
    /// Độ sâu lớp lớn nhất của các lệnh trong list (`Primitive::layer_depth`), luôn `<= layer::MAX_LAYER_DEPTH`.
    /// Cập nhật trong `push` cùng chỗ với `depth`, tính lại khi kẹp. Không tham gia `==` (suy ra từ nội dung).
    layer_depth: usize,
    /// Số lớp trong list, đệ quy qua mọi lệnh lồng (`Primitive::layer_count`), bão hoà ở `u32::MAX`. Cập nhật cùng
    /// chỗ với `layer_depth`. Dùng cho danh tính lớp của lịch thử lại (WP-LAYER 3.12, b9). Không tham gia `==`.
    layer_count: u32,
    /// Số lớp có `Backdrop` trong list (`Primitive::backdrop_count`), cập nhật cùng chỗ với `layer_count`. Không tham
    /// gia `==`.
    backdrop_count: u32,
}

impl Drop for DisplayList {
    /// Huỷ bằng ngăn xếp tự quản thay vì đệ quy: nội dung lồng mà list này giữ ref cuối (segment hay lớp có
    /// `Arc` không còn ai giữ, nhóm clip, viewport) được dời lên ngăn xếp rồi huỷ từng lệnh, nên huỷ list lồng
    /// sâu bất kỳ không tràn stack. List không có nội dung lồng (thường gặp) huỷ như `Vec` thường.
    fn drop(&mut self) {
        if self.primitives.iter().all(|p| p.nested().is_none()) {
            return;
        }
        let mut pending = std::mem::take(&mut self.primitives);
        while let Some(primitive) = pending.pop() {
            let inner = match primitive {
                Primitive::Segment(SegmentPrimitive { content, .. }) => Arc::into_inner(content),
                Primitive::Layer(LayerPrimitive { content, .. }) => Arc::into_inner(content),
                Primitive::Clip(ClipGroup { content, .. }) => Some(*content),
                Primitive::Viewport(ViewportPrimitive { content, .. }) => Some(*content),
                Primitive::Rect(_)
                | Primitive::Text(_)
                | Primitive::Path(_)
                | Primitive::Image(_)
                | Primitive::Quads(_) => None,
                #[cfg(test)]
                Primitive::Scene3d(_) => None,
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
    /// nội dung bằng nhau; lớp: cùng tham số và cùng con trỏ `Arc` hoặc nội dung bằng nhau; nhóm clip,
    /// viewport: so cả nội dung), nhưng đi vào nội dung lồng bằng ngăn xếp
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
                    Primitive::Path(a) => matches!(b, Primitive::Path(b) if a == b),
                    Primitive::Image(a) => matches!(b, Primitive::Image(b) if a == b),
                    Primitive::Quads(a) => matches!(b, Primitive::Quads(b) if a == b),
                    #[cfg(test)]
                    Primitive::Scene3d(a) => matches!(b, Primitive::Scene3d(b) if a == b),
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
                    Primitive::Layer(a) => match b {
                        Primitive::Layer(b) if a.same_parameters(b) => {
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
    ///
    /// Đường DUY NHẤT thêm lệnh vào list (mọi `push_*` gọi nó). Nếu lệnh là lệnh lồng làm list sâu hơn
    /// [`MAX_SEGMENT_DEPTH`] thì các lệnh lồng bên trong nó nằm sâu hơn trần bị bỏ (kẹp, xem hằng đó);
    /// phần còn lại thêm như thường.
    pub fn push(&mut self, mut primitive: Primitive) {
        let clamp = primitive.nesting() > MAX_SEGMENT_DEPTH;
        #[cfg(test)]
        let clamp = clamp
            && !(matches!(primitive, Primitive::Viewport(_))
                && depth_mutated(DepthMutation::ViewportNotClamped));
        if clamp {
            #[cfg(test)]
            if depth_mutated(DepthMutation::PushDropsItself) {
                self.too_deep = self.too_deep.saturating_add(1);
                return;
            }
            primitive.limit_content(MAX_SEGMENT_DEPTH - 1);
        }
        self.add_counted(primitive);
    }

    /// Thêm `primitive` (đã kẹp) và cập nhật độ sâu, độ sâu lớp, số lớp lưu sẵn.
    fn add_counted(&mut self, primitive: Primitive) {
        self.depth = self.depth.max(primitive.nesting());
        self.layer_depth = self.layer_depth.max(primitive.layer_depth());
        self.layer_count = self.layer_count.saturating_add(primitive.layer_count());
        self.backdrop_count = self
            .backdrop_count
            .saturating_add(primitive.backdrop_count());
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

    /// Thêm một path lên trên cùng.
    pub fn push_path(&mut self, path: PathPrimitive) {
        self.push(Primitive::Path(path));
    }

    /// Thêm một ảnh lên trên cùng.
    ///
    /// ```no_run
    /// use macon_engine::display_list::{DisplayList, ImagePrimitive};
    /// use macon_engine::geometry::{Color, Point, Rect, Size};
    /// use macon_engine::graphics::image::DecodedImage;
    /// use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
    ///
    /// let mut renderer = OffscreenRenderer::new(OffscreenConfig::new())?;
    /// let pixels = DecodedImage::from_rgba8(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 128])?;
    /// let texture = renderer.create_texture(&pixels)?;
    ///
    /// let mut list = DisplayList::new();
    /// list.push_image(ImagePrimitive::new(
    ///     texture,
    ///     Rect::new(Point::new(8.0, 8.0), Size::new(64.0, 32.0)),
    /// ));
    /// renderer.render(&list, Size::new(80.0, 48.0), 1.0, Color::WHITE, None)?;
    /// assert_eq!(renderer.resource_stats().diagnostics.images_skipped, 0);
    /// # Ok::<(), macon_engine::Error>(())
    /// ```
    pub fn push_image(&mut self, image: ImagePrimitive) {
        self.push(Primitive::Image(image));
    }

    /// Adds a retained group of quads on top (**Experimental**, see [`QuadGroupPrimitive`]).
    pub fn push_quads(&mut self, quads: QuadGroupPrimitive) {
        self.push(Primitive::Quads(quads));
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
        #[cfg(test)]
        if depth_mutated(DepthMutation::SegmentBypassesPush) {
            self.add_counted(Primitive::Segment(segment));
            return;
        }
        self.push(Primitive::Segment(segment));
    }

    /// Độ sâu lồng của list: độ sâu lớn nhất của các lệnh lồng (segment, nhóm clip, viewport tính chung)
    /// trong nó, 0 nếu không có. Luôn `<= MAX_SEGMENT_DEPTH` (xem [`MAX_SEGMENT_DEPTH`]).
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// Số lệnh lồng bị kẹp khỏi chính list này (không gồm list con).
    pub(crate) fn too_deep(&self) -> usize {
        self.too_deep
    }

    /// Số lớp lồng lớn nhất trên một đường trong list, xuyên `Clip`, `Segment`, `Viewport` (0 nếu không có lớp);
    /// luôn `<= layer::MAX_LAYER_DEPTH`. `pub(crate)` theo Q-L4 (WP-LAYER, chủ dự án 2026-12-20).
    pub(crate) fn layer_depth(&self) -> usize {
        self.layer_depth
    }

    /// Số lớp trong list, đệ quy qua mọi lệnh lồng; bão hoà ở `u32::MAX` (WP-LAYER 3.3).
    // Người nhận: danh tính lớp của lịch thử lại (WP-LAYER 3.12, b9); hôm nay chỉ test đọc.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn layer_count(&self) -> u32 {
        self.layer_count
    }

    /// Số lớp có `Backdrop` trong list, đệ quy qua mọi lệnh lồng; bão hoà ở `u32::MAX`. Khác 0: khung có pass đọc cảnh
    /// (WP-BACKDROP 3.9).
    // Người nhận: `scene_reads` của `Retained::begin_frame` (bk5); hôm nay chỉ test đọc.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn backdrop_count(&self) -> u32 {
        self.backdrop_count
    }

    /// Kẹp: bỏ mọi lệnh lồng nằm ở độ sâu lớn hơn `budget` tính từ list này (lệnh lồng nằm thẳng trong
    /// list có độ sâu 1), cùng nội dung của chúng; mỗi lệnh bị bỏ cộng một vào `too_deep` của list trực
    /// tiếp chứa nó. Chỉ đi vào nhánh có `depth` lưu sẵn lớn hơn phần còn lại của `budget`; đệ quy tối
    /// đa `budget + 1` tầng (`budget < MAX_SEGMENT_DEPTH`). Độ sâu lớp và số lớp lưu sẵn tính lại theo phần còn lại.
    fn limit_depth(&mut self, budget: usize) {
        if self.depth <= budget {
            return;
        }
        if budget == 0 {
            let before = self.primitives.len();
            // Lệnh bị bỏ huỷ ngay tại đây; `Drop` của nội dung của nó không đệ quy.
            self.primitives.retain(|p| p.nested().is_none());
            self.too_deep = self.too_deep.saturating_add(before - self.primitives.len());
        } else {
            for primitive in &mut self.primitives {
                primitive.limit_content(budget - 1);
            }
        }
        let kept = &self.primitives;
        self.depth = kept.iter().map(Primitive::nesting).max().unwrap_or(0);
        self.layer_depth = kept.iter().map(Primitive::layer_depth).max().unwrap_or(0);
        self.layer_count = kept
            .iter()
            .fold(0_u32, |sum, p| sum.saturating_add(p.layer_count()));
        self.backdrop_count = kept
            .iter()
            .fold(0_u32, |sum, p| sum.saturating_add(p.backdrop_count()));
    }

    /// Độ sâu lồng clip lớn nhất của danh sách này, tính mọi nhóm và tính riêng nhóm bo góc (0 nếu không có clip), đi xuyên segment và lớp (không
    /// tạo clip stack mới nên clip bên trong tính như clip đặt tại chỗ). Không đi vào viewport: nội
    /// dung viewport có clip stack riêng.
    fn clip_depths(&self) -> ClipDepths {
        let mut deepest = ClipDepths::default();
        for primitive in &self.primitives {
            let inner = match primitive {
                Primitive::Clip(group) => ClipDepths {
                    all: group.depth,
                    rounded: group.rounded_depth,
                },
                Primitive::Segment(segment) => segment.clip_depths,
                #[cfg(test)]
                Primitive::Layer(_) if depth_mutated(DepthMutation::ClipDepthSkipsLayer) => {
                    continue;
                }
                Primitive::Layer(layer) => layer.clip_depths,
                _ => continue,
            };
            deepest.all = deepest.all.max(inner.all);
            deepest.rounded = deepest.rounded.max(inner.rounded);
        }
        deepest
    }

    /// Độ sâu lồng clip lớn nhất, cả hai loại hình.
    #[cfg(test)]
    fn max_clip_depth(&self) -> usize {
        self.clip_depths().all
    }

    /// Có chữ ở bất kỳ tầng nào, kể cả trong viewport (cả viewport lồng viewport, bộ vẽ không vẽ nhưng vẫn
    /// đòi `TextSystem`: hợp đồng của `tests/viewport_text.rs`), nhóm clip, segment và lớp. Phần sâu hơn
    /// [`MAX_SEGMENT_DEPTH`] đã bị kẹp lúc dựng nên không còn trong list: chữ chỉ nằm ở đó không được tính.
    /// Không đệ quy.
    pub(crate) fn has_text(&self) -> bool {
        let mut pending: Vec<&DisplayList> = vec![self];
        while let Some(list) = pending.pop() {
            for primitive in &list.primitives {
                match primitive {
                    Primitive::Text(_) => return true,
                    _ => pending.extend(primitive.nested()),
                }
            }
        }
        false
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
    /// thứ tự và cấu trúc clip; viewport (và lớp) giữ nguyên khối. Damage dùng để so phần lệnh rời của gốc list
    /// giữa hai khung mà không giữ bản sao các segment. Đệ quy qua nhóm clip, chép viewport bằng `Clone`:
    /// cả hai bị chặn bởi độ sâu của list (`<= MAX_SEGMENT_DEPTH`); bản sao không sâu hơn list gốc nên
    /// `push` không kẹp gì.
    pub(crate) fn loose_skeleton(&self) -> DisplayList {
        let mut skeleton = DisplayList::new();
        for primitive in &self.primitives {
            match primitive {
                Primitive::Segment(_) => {}
                Primitive::Clip(group) => {
                    let content = group.content.loose_skeleton();
                    let group = ClipGroup::with_depths(group.shape.clone(), content);
                    skeleton.push(Primitive::Clip(group));
                }
                other => skeleton.push(other.clone()),
            }
        }
        skeleton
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
        self.depth = 0;
        self.too_deep = 0;
        self.layer_depth = 0;
        self.layer_count = 0;
        self.backdrop_count = 0;
    }
}

/// Chỉ test: đột biến có chủ đích của quy tắc độ sâu (theo luồng), để chứng minh test thuộc tính đỏ khi
/// bất biến bị phá (cùng cách với `damage::Mutation`).
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DepthMutation {
    None,
    /// `push` không kẹp viewport.
    ViewportNotClamped,
    /// Viewport đếm riêng: nội dung viewport tính lại từ 0 (quy tắc r3).
    ViewportCountedApart,
    /// `push_segment` thêm thẳng vào list, bỏ qua `push` (một đường xây không qua kẹp).
    SegmentBypassesPush,
    /// Nhóm clip không tăng độ sâu (một tầng lồng đệ quy mà không được đếm).
    ClipNotCounted,
    /// WP-LAYER X2 (PL-16): `Primitive::nesting` không đếm lớp.
    LayerNotCounted,
    /// WP-LAYER X2: `limit_content` không kẹp nội dung lớp.
    LayerContentNotLimited,
    /// WP-LAYER X2: độ sâu lớp bỏ qua segment (lớp trong segment không được đếm).
    LayerDepthSkipsSegment,
    /// WP-LAYER X2 (PL-17): độ sâu lớp đặt lại ở viewport.
    LayerDepthResetsAtViewport,
    /// WP-LAYER X2: `max_clip_depth` bỏ qua lớp (clip trong lớp không được đếm).
    ClipDepthSkipsLayer,
    /// WP-LAYER X2 (sửa 7 của ADR 0019): `push` bỏ chính lệnh vừa thêm thay vì kẹp nội dung của nó.
    PushDropsItself,
}

#[cfg(test)]
thread_local! {
    pub(crate) static DEPTH_MUTATION: std::cell::Cell<DepthMutation> =
        const { std::cell::Cell::new(DepthMutation::None) };
}

#[cfg(test)]
fn depth_mutated(m: DepthMutation) -> bool {
    DEPTH_MUTATION.with(std::cell::Cell::get) == m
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
                // Clip, viewport và lớp (`Primitive::Layer`: nút đục, ADR 0019 mục 7 (1), M-10) trả nguyên khối.
                Some(other) => return Some(other),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::deep::too_deep_total;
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

    // ------------------------------------------------------------ bóng (WP-SHADOW, X1 phần bóng)

    fn shadow(dx: f32) -> crate::graphics::effect::BoxShadow {
        crate::graphics::effect::BoxShadow::new(Point::new(dx, 2.0), 3.0, Color::BLACK)
    }

    /// `new`/`rounded`/`bordered` vẫn `const` khi có hai trường bóng `Arc` (không bị huỷ trong hàm).
    #[test]
    fn const_builders_still_compile_with_shadow_fields() {
        const SHAPE: RectPrimitive = RectPrimitive::new(
            Rect::new(Point::new(0.0, 0.0), crate::geometry::Size::new(4.0, 4.0)),
            Color::BLACK,
        )
        .rounded(1.0)
        .bordered(1.0, Color::WHITE);
        assert_eq!(
            (SHAPE.shadow.clone(), SHAPE.inner_shadow.clone()),
            (None, None)
        );
    }

    #[test]
    fn with_shadow_replaces_and_keeps_the_other_kind() {
        let base = RectPrimitive::new(rect(10.0, 10.0), Color::WHITE);
        let s = base
            .clone()
            .with_shadow(shadow(1.0))
            .with_shadow(shadow(5.0))
            .with_inner_shadow(shadow(7.0));
        assert_eq!(s.shadow.as_deref(), Some(&shadow(5.0)));
        assert_eq!(s.inner_shadow.as_deref(), Some(&shadow(7.0)));
        let s = s.with_inner_shadow(shadow(9.0));
        assert_eq!(s.shadow.as_deref(), Some(&shadow(5.0)));
        assert_eq!(s.inner_shadow.as_deref(), Some(&shadow(9.0)));
        assert_eq!((base.shadow, base.inner_shadow), (None, None));
    }

    /// `clone` không cấp phát bóng (cùng `Arc`); `==` so giá trị: đổi một tham số là khác, cùng giá trị ở
    /// `Arc` khác vẫn bằng.
    #[test]
    fn shadow_clone_shares_the_arc_and_equality_is_by_value() {
        let s = RectPrimitive::new(rect(10.0, 10.0), Color::WHITE)
            .with_shadow(shadow(1.0))
            .with_inner_shadow(shadow(2.0));
        let c = s.clone();
        assert!(Arc::ptr_eq(
            s.shadow.as_ref().expect("bóng"),
            c.shadow.as_ref().expect("bóng")
        ));
        assert!(Arc::ptr_eq(
            s.inner_shadow.as_ref().expect("bóng"),
            c.inner_shadow.as_ref().expect("bóng")
        ));
        let rebuilt = RectPrimitive::new(rect(10.0, 10.0), Color::WHITE)
            .with_shadow(shadow(1.0))
            .with_inner_shadow(shadow(2.0));
        assert_eq!(s, rebuilt);
        let base = shadow(1.0);
        let mut changes = Vec::new();
        let mut v = base;
        v.offset.x += 0.5;
        changes.push(v);
        let mut v = base;
        v.offset.y -= 0.5;
        changes.push(v);
        let mut v = base;
        v.sigma = 3.5;
        changes.push(v);
        changes.push(base.with_spread(1.0));
        let mut v = base;
        v.color.a = 0.5;
        changes.push(v);
        for changed in changes {
            let outer = RectPrimitive::new(rect(10.0, 10.0), Color::WHITE)
                .with_shadow(changed)
                .with_inner_shadow(shadow(2.0));
            assert_ne!(s, outer, "{changed:?}");
            let inner = RectPrimitive::new(rect(10.0, 10.0), Color::WHITE)
                .with_shadow(shadow(1.0))
                .with_inner_shadow(changed);
            assert_ne!(s, inner, "{changed:?}");
        }
    }

    #[test]
    fn with_shadow_clamps_like_box_shadow() {
        let mut raw = shadow(1.0);
        raw.sigma = f32::NAN;
        raw.spread = f32::INFINITY;
        let s = RectPrimitive::new(rect(10.0, 10.0), Color::WHITE).with_shadow(raw);
        let stored = s.shadow.as_deref().expect("bóng");
        assert_eq!((stored.sigma, stored.spread), (0.0, 0.0));
    }

    fn gradient(end: Color) -> crate::graphics::gradient::LinearGradient {
        use crate::graphics::gradient::{GradientStop, LinearGradient, Spread};
        LinearGradient::new(
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            vec![
                GradientStop::new(0.0, Color::BLACK),
                GradientStop::new(1.0, end),
            ],
            Spread::Clamp,
        )
        .expect("gradient")
    }

    #[test]
    fn solid_paint_normalizes_to_fill() {
        let red = Color::rgb(1.0, 0.0, 0.0);
        let shape = RectPrimitive::new(rect(10.0, 10.0), Color::BLACK)
            .with_paint(gradient(Color::WHITE))
            .with_paint(Paint::Solid(red));
        assert_eq!(shape.fill, red);
        assert_eq!(shape.paint, None, "Solid phải xoá gradient cũ");
        assert_eq!(
            shape,
            RectPrimitive::new(rect(10.0, 10.0), red),
            "Solid(c) bằng đúng hình tô đặc c"
        );
    }

    #[test]
    fn gradient_paint_keeps_fill_as_fallback_and_clone_shares_the_arc() {
        let shape = RectPrimitive::new(rect(10.0, 10.0), Color::WHITE)
            .rounded(2.0)
            .with_paint(gradient(Color::WHITE));
        assert_eq!(shape.fill, Color::WHITE);
        assert_eq!(shape.corner_radius, 2.0);
        let copy = shape.clone();
        let (Some(a), Some(b)) = (&shape.paint, &copy.paint) else {
            panic!("thiếu paint");
        };
        assert!(Arc::ptr_eq(a, b), "clone không được cấp phát paint mới");
        assert_eq!(shape, copy);
        // Chỉ đổi stop: hình khác nhau (damage so nội dung thấy được).
        let other = RectPrimitive::new(rect(10.0, 10.0), Color::WHITE)
            .rounded(2.0)
            .with_paint(gradient(Color::BLACK));
        assert_ne!(shape, other);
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

    fn rounded_of(content: DisplayList) -> Result<ClipGroup, Error> {
        ClipGroup::new(ClipShape::rounded_rect(rect(10.0, 10.0), 2.0), content)
    }

    /// T07: `rounded_rect` không panic với mọi tổ hợp; `ClipGroup::new` nhận và từ chối đúng các hình mà `Rect` nhận và từ
    /// chối; bán kính của hình hợp lệ kẹp vào `[0, nửa cạnh ngắn]`.
    #[test]
    fn rounded_clip_rejects_bad_shapes() {
        let odd = [
            -2.0,
            -0.0,
            0.0,
            1.0,
            10.0,
            f32::MAX,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        let mut accepted = 0;
        for x in [3.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for (w, h) in odd.iter().flat_map(|&w| odd.map(|h| (w, h))) {
                for radius in odd {
                    let case = format!("x {x}, {w} x {h}, bán kính {radius}");
                    for origin in [Point::new(x, 0.0), Point::new(0.0, x)] {
                        let area = Rect::new(origin, Size::new(w, h));
                        let shape = ClipShape::rounded_rect(area, radius);
                        let plain = ClipGroup::new(ClipShape::Rect(area), DisplayList::new());
                        let group = ClipGroup::new(shape.clone(), DisplayList::new());
                        assert_eq!(group.is_ok(), plain.is_ok(), "{case}");
                        let ClipShape::RoundedRect { rect, radius: got } = shape else {
                            panic!("{case}: sai biến thể");
                        };
                        if group.is_err() {
                            continue;
                        }
                        assert_eq!(rect, area, "{case}");
                        let half = w.min(h) / 2.0;
                        let want = if radius > 0.0 { radius.min(half) } else { 0.0 };
                        assert_eq!(got, want, "{case}");
                        accepted += 1;
                    }
                }
            }
        }
        // Gốc hữu hạn, mỗi cạnh một trong ba giá trị dương hữu hạn, chín bán kính, hai trục.
        assert_eq!(accepted, 3 * 3 * 9 * 2);
    }

    /// T07: tầng bo góc thứ `MAX_ROUNDED_CLIP_DEPTH` được nhận, tầng kế bị từ chối, xuyên segment, nhóm chữ nhật và lớp;
    /// anh em không cộng dồn; viewport đếm lại; nội dung bị kẹp độ sâu thì đếm lại theo phần còn.
    #[test]
    fn rounded_clip_depth_limit_is_exact() {
        type Wrap = fn(ClipGroup) -> DisplayList;
        let direct: Wrap = |group| {
            let mut list = DisplayList::new();
            list.push_clip(group);
            list
        };
        let segment: Wrap = |group| {
            let mut content = DisplayList::new();
            content.push_clip(group);
            let mut list = DisplayList::new();
            list.push_segment(SegmentPrimitive::new(SegmentKey(1), content));
            list
        };
        let square: Wrap = |group| {
            let mut content = DisplayList::new();
            content.push_clip(group);
            let mut list = DisplayList::new();
            list.push_clip(clip_of(content).expect("nhóm chữ nhật"));
            list
        };
        let layer: Wrap = |group| {
            let mut content = DisplayList::new();
            content.push_clip(group);
            let mut list = DisplayList::new();
            list.push(Primitive::Layer(LayerPrimitive::new(content).expect("lớp")));
            list
        };
        for (name, wrap) in [
            ("thẳng", direct),
            ("segment", segment),
            ("chữ nhật", square),
        ] {
            let mut group = rounded_of(DisplayList::new()).expect("tầng 1");
            for depth in 2..=MAX_ROUNDED_CLIP_DEPTH {
                group = rounded_of(wrap(group)).unwrap_or_else(|e| panic!("{name} {depth}: {e}"));
            }
            let deepest = wrap(group);
            assert!(
                clip_of(deepest.clone()).is_ok(),
                "{name}: nhóm chữ nhật vẫn được"
            );
            let over = rounded_of(deepest.clone());
            assert!(matches!(over, Err(Error::InvalidClip(_))), "{name}");
            assert!(rounded_of(layer(clip_of(deepest.clone()).expect("clip"))).is_err());
            let mut outer = DisplayList::new();
            outer.push_viewport(ViewportPrimitive::new(
                rect(10.0, 10.0),
                Color::BLACK,
                deepest,
            ));
            assert!(rounded_of(outer).is_ok(), "{name}: viewport đếm lại");
        }
        let mut siblings = DisplayList::new();
        for _ in 0..20 {
            siblings.push_clip(rounded_of(DisplayList::new()).expect("anh em"));
        }
        assert!(rounded_of(siblings).is_ok());

        // Bốn tầng bo góc ở đáy, rồi segment tới khi đáy bị kẹp mất: các nhóm mới lại được nhận.
        let mut list = DisplayList::new();
        for _ in 0..MAX_ROUNDED_CLIP_DEPTH {
            list = direct(rounded_of(list).expect("đáy"));
        }
        for key in 0..MAX_SEGMENT_DEPTH as u64 {
            let mut outer = DisplayList::new();
            outer.push_segment(SegmentPrimitive::new(SegmentKey(key), list));
            list = outer;
        }
        assert!(rounded_of(list).is_ok(), "nhóm đã bị kẹp không còn tính");
    }

    /// P6: clip bo góc không làm `Primitive` lớn thêm (`RectPrimitive` vẫn lớn hơn `ClipGroup`).
    #[test]
    fn rounded_clip_does_not_grow_the_primitive() {
        assert!(size_of::<ClipGroup>() < size_of::<RectPrimitive>());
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
        // Lồng sâu: mỗi tầng một hình và segment chứa tầng trong; kẹp ở trần nên còn hình của gốc và của
        // nội dung MAX_SEGMENT_DEPTH segment.
        let mut chain = DisplayList::new();
        chain.push_rect(rect_at(7.0));
        for key in 0..2_000 {
            let mut next = DisplayList::new();
            next.push_rect(rect_at(7.0));
            next.push_segment(seg(key, chain));
            chain = next;
        }
        assert_eq!(chain.depth(), MAX_SEGMENT_DEPTH);
        assert_eq!(chain.iter_flat().count(), MAX_SEGMENT_DEPTH + 1);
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

    fn text_leaf() -> DisplayList {
        let mut leaf = DisplayList::new();
        leaf.push_text(TextPrimitive::new(
            Point::new(0.0, 0.0),
            "a",
            Color::BLACK,
            TextStyle::new(12.0),
        ));
        leaf
    }

    /// Codex e-d1-r4: độ sâu bị kẹp LÚC DỰNG, segment, nhóm clip và viewport tính chung. Chuỗi đúng trần
    /// giữ nguyên; trần + 1 và 10 000 tầng còn đúng trần, chữ ở lá bị bỏ cùng tầng vượt trần, và list chứa
    /// tầng bị bỏ ghi đúng một (lệnh ngoài cùng vượt trần). Mọi thao tác chạy trên luồng test (stack mặc
    /// định). Trước khi sửa, `loose_skeleton` (và `clone`) chuỗi viewport 200 000 tầng tràn stack 2 MiB.
    #[test]
    fn nesting_depth_is_clamped_when_the_list_is_built() {
        for (depth, kept) in [
            (MAX_SEGMENT_DEPTH - 1, true),
            (MAX_SEGMENT_DEPTH, true),
            (MAX_SEGMENT_DEPTH + 1, false),
            (10_000, false),
        ] {
            let a = segment_chain(depth, text_leaf());
            assert_eq!(a.depth(), depth.min(MAX_SEGMENT_DEPTH), "độ sâu {depth}");
            assert_eq!(a.has_text(), kept, "độ sâu {depth}: chữ ở lá");
            assert_eq!(too_deep_total(&a), usize::from(!kept), "độ sâu {depth}");
            let b = a.clone();
            assert!(a == b);
            assert_eq!(a.loose_skeleton().depth(), 0);
            assert!(!format!("{a:?}").is_empty());
        }
        // Viewport và nhóm clip là tầng lồng như segment: chuỗi trộn ba loại cũng dừng ở trần, kể cả
        // chuỗi viewport thuần (bộ vẽ chỉ vẽ một tầng viewport, nhưng list vẫn dựng được).
        let viewports = |n: usize| {
            let mut list = text_leaf();
            for _ in 0..n {
                let mut next = DisplayList::new();
                next.push_viewport(ViewportPrimitive::new(rect(10.0, 10.0), Color::BLACK, list));
                list = next;
            }
            list
        };
        for n in [MAX_SEGMENT_DEPTH, MAX_SEGMENT_DEPTH + 1, 200_000] {
            let list = viewports(n);
            assert_eq!(list.depth(), MAX_SEGMENT_DEPTH);
            assert_eq!(too_deep_total(&list), usize::from(n > MAX_SEGMENT_DEPTH));
            let skeleton = list.loose_skeleton();
            assert!(skeleton == list && skeleton.clone() == list);
        }
        let mut mixed = text_leaf();
        for level in 0..3 * MAX_SEGMENT_DEPTH {
            let mut next = DisplayList::new();
            match level % 3 {
                0 => next.push_viewport(ViewportPrimitive::new(
                    rect(10.0, 10.0),
                    Color::BLACK,
                    mixed,
                )),
                1 => next.push_clip(clip_of(mixed).expect("độ sâu clip 1 trong mỗi viewport")),
                _ => next.push_segment(seg(level as u64, mixed)),
            }
            mixed = next;
        }
        assert_eq!(mixed.depth(), MAX_SEGMENT_DEPTH);
        assert!(!mixed.has_text());
        // Segment 32 tầng chứa viewport chứa chuỗi segment: tính chung, viewport không tính lại từ 0.
        let mut outer = DisplayList::new();
        outer.push_viewport(ViewportPrimitive::new(
            rect(10.0, 10.0),
            Color::BLACK,
            segment_chain(MAX_SEGMENT_DEPTH, text_leaf()),
        ));
        let outer = segment_chain(MAX_SEGMENT_DEPTH / 2, outer);
        assert_eq!(outer.depth(), MAX_SEGMENT_DEPTH);
        assert!(!outer.has_text());
        assert_eq!(too_deep_total(&outer), 1);
    }

    /// Kẹp một `Arc` dùng chung không đổi chỗ khác dùng cùng `Arc`: chỗ nông giữ nguyên nội dung, chỗ sâu
    /// nhận bản chép đã kẹp.
    #[test]
    fn clamping_a_shared_segment_leaves_other_uses_intact() {
        let shared = Arc::new(segment_chain(MAX_SEGMENT_DEPTH - 1, text_leaf()));
        let mut shallow = DisplayList::new();
        shallow.push_segment(SegmentPrimitive::new(SegmentKey(1), Arc::clone(&shared)));
        let deep = segment_chain(5, shallow.clone());
        assert!(shallow.has_text() && !deep.has_text());
        assert_eq!(
            (shallow.depth(), deep.depth()),
            (MAX_SEGMENT_DEPTH, MAX_SEGMENT_DEPTH)
        );
        assert!(shared.has_text());
        let Some(Primitive::Segment(s)) = shallow.iter().next() else {
            panic!("segment");
        };
        assert!(
            Arc::ptr_eq(s.content(), &shared),
            "chỗ nông vẫn dùng đúng `Arc` cũ"
        );
    }

    /// Đặt một đột biến độ sâu cho luồng này; khi bị huỷ (kể cả khi test panic) đặt lại `None`.
    struct MutationGuard;

    impl MutationGuard {
        fn set(m: DepthMutation) -> Self {
            DEPTH_MUTATION.with(|c| c.set(m));
            Self
        }
    }

    impl Drop for MutationGuard {
        fn drop(&mut self) {
            DEPTH_MUTATION.with(|c| c.set(DepthMutation::None));
        }
    }

    /// Số độ sâu tầng bọc của các list ngẫu nhiên: quanh trần và rất sâu.
    const LEVELS: [usize; 8] = [0, 1, 7, 63, 64, 65, 300, 3_000];

    /// Codex e-d1-r4 (C), test thuộc tính: list ngẫu nhiên lồng sâu bất kỳ, dựng qua mọi đường công khai
    /// (`push`, mọi `push_*`, `Primitive` dựng sẵn, `ViewportPrimitive::content` sửa sau `new`, `Arc` nội
    /// dung dùng chung ghép vào nhiều chỗ, bản chép của list con) luôn có độ sâu thật (đo lại không đệ
    /// quy) `<= MAX_SEGMENT_DEPTH` và khớp `depth` lưu sẵn ở mọi list con; nội dung giữ lại và số lệnh bị bỏ
    /// đúng như mô hình tham chiếu không kẹp; và chép, so, in, huỷ, `has_text`, `loose_skeleton`,
    /// `iter_flat`, ghi và so damage (bộ vẽ CPU tham chiếu) đều chạy trên luồng test, stack mặc định.
    #[test]
    fn random_lists_of_any_depth_keep_the_depth_invariant() {
        use crate::damage::FrameEvents;
        use crate::gpu::damage_tests::{Model, Target, fresh_arcs};
        let target = Target {
            physical: (64, 48),
            scale: 1.0,
            clear: Color::BLACK,
        };
        for seed in 0..48_u64 {
            let levels = LEVELS[seed as usize % LEVELS.len()];
            let built = deep::random(9_400 + seed, levels);
            if let Err(e) = built.check() {
                panic!("hạt {seed}, {levels} tầng: {e}");
            }
            let list = &built.list;
            let copy = list.clone();
            assert!(copy == *list, "hạt {seed}");
            drop(copy);
            assert!(!format!("{list:?}").is_empty());
            let skeleton = list.loose_skeleton();
            deep::measured_depth(&skeleton).expect("bộ khung giữ bất biến");
            assert!(skeleton.iter().all(|p| !matches!(p, Primitive::Segment(_))));
            assert!(list.iter_flat().count() >= skeleton.iter_flat().count());
            let mut model = Model::default();
            let none = FrameEvents::default();
            model.frame(list, None, target, none);
            model.frame(&fresh_arcs(list), None, target, none);
            model.frame(list, None, target, none);
        }
    }

    /// Codex e-d1-r4 (D): mỗi đột biến của quy tắc độ sâu (bỏ kẹp ở viewport, đếm viewport riêng, một
    /// đường xây không qua kẹp, một tầng lồng không được đếm) làm phép kiểm của test thuộc tính đỏ ở ít
    /// nhất một hạt, trong khi mọi hạt đó qua khi không đột biến. Chỉ dựng và đo (không đệ quy), số tầng
    /// vừa phải để list đột biến vẫn huỷ an toàn.
    #[test]
    fn depth_mutations_are_caught_by_the_property_check() {
        for seed in 0..64_u64 {
            if let Err(e) = deep::random(7_100 + seed, 150).check() {
                panic!("hạt {seed} đỏ cả khi không đột biến: {e}");
            }
        }
        for mutation in [
            DepthMutation::ViewportNotClamped,
            DepthMutation::ViewportCountedApart,
            DepthMutation::SegmentBypassesPush,
            DepthMutation::ClipNotCounted,
        ] {
            let _mutation = MutationGuard::set(mutation);
            let caught = (0..64_u64).find_map(|seed| {
                deep::random(7_100 + seed, 150)
                    .check()
                    .err()
                    .map(|e| (seed, e))
            });
            let Some((seed, error)) = caught else {
                panic!("{mutation:?}: không hạt nào bắt được");
            };
            eprintln!("MUTATION {mutation:?}: hạt {seed}: {error}");
        }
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

/// Chỉ test: sinh list ngẫu nhiên lồng sâu tuỳ ý qua mọi đường dựng công khai, kèm mô hình tham chiếu
/// KHÔNG kẹp, để kiểm bất biến độ sâu (test thuộc tính, Codex e-d1-r4). Mọi phép duyệt ở đây không đệ quy.
#[cfg(test)]
pub(crate) mod deep {
    use std::sync::Arc;

    use super::*;
    use crate::geometry::{Point, Size};
    use crate::text::TextStyle;

    /// splitmix64 (như `damage::model::Rng`, chép lại để `display_list` không phụ thuộc `damage`).
    struct Rng(u64);

    impl Rng {
        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        /// Số nguyên trong `[0, n)`; `n = 0` cho 0.
        fn below(&mut self, n: usize) -> usize {
            if n == 0 {
                0
            } else {
                (self.next_u64() % n as u64) as usize
            }
        }

        /// `true` với xác suất `num / den`.
        fn chance(&mut self, num: u64, den: u64) -> bool {
            self.next_u64() % den < num
        }
    }

    /// Loại một nút của mô hình tham chiếu; lá mang mã riêng (ghi trong toạ độ hình hoặc nội dung chữ).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Rect(u32),
        Text(u32),
        Segment,
        Clip,
        Viewport,
        /// Lớp (WP-LAYER X2: mô hình mở rộng thêm nút lớp).
        Layer,
    }

    /// Một mục của chữ ký duyệt theo thứ tự vẽ: lá, mở lệnh lồng, đóng lệnh lồng.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Token {
        Leaf(Kind),
        Open(Kind),
        Close,
    }

    /// Mô hình tham chiếu dạng kho (huỷ không đệ quy): `lists[i]` là các nút của list `i` theo thứ tự vẽ;
    /// nút là `(loại, list nội dung)` (`usize::MAX` cho lá). List con ghép vào nhiều chỗ là cùng chỉ số.
    #[derive(Default)]
    struct Reference {
        nodes: Vec<(Kind, usize)>,
        lists: Vec<Vec<usize>>,
    }

    /// List đã dựng, cùng mô hình tham chiếu và chỉ số list gốc trong mô hình.
    pub(crate) struct Built {
        pub(crate) list: DisplayList,
        reference: Reference,
        root: usize,
    }

    /// Kết quả mong đợi của mô hình (bỏ mọi nút sâu hơn trần tính từ gốc).
    pub(crate) struct Expected {
        tokens: Vec<Token>,
        /// Số nút lồng ở đúng độ sâu trần + 1 (lệnh ngoài cùng vượt trần) trong cả cây.
        pub(crate) too_deep: usize,
        /// Như trên nhưng chỉ phần bộ vẽ duyệt (list có không quá một viewport tổ tiên, và không nằm trong lớp:
        /// bộ vẽ của WP-LAYER b2 bỏ qua cả lớp; b4/b6 đổi).
        pub(crate) drawn_too_deep: usize,
        /// Có chữ trong phần giữ lại (kể cả viewport lồng viewport, như `DisplayList::has_text`).
        pub(crate) has_text: bool,
    }

    impl Built {
        /// Kết quả mong đợi theo mô hình tham chiếu.
        pub(crate) fn expected(&self) -> Expected {
            let r = &self.reference;
            let mut out = Expected {
                tokens: Vec::new(),
                too_deep: 0,
                drawn_too_deep: 0,
                has_text: false,
            };
            // (list, vị trí kế tiếp, độ sâu của list, số viewport tổ tiên, có lớp tổ tiên)
            let mut stack = vec![(self.root, 0_usize, 0_usize, 0_usize, false)];
            while let Some(top) = stack.last_mut() {
                let (list, at, depth, viewports, in_layer) = *top;
                let Some(&node) = r.lists[list].get(at) else {
                    stack.pop();
                    out.tokens.push(Token::Close);
                    continue;
                };
                top.1 += 1;
                let (kind, content) = r.nodes[node];
                let drawn = viewports <= 1 && !in_layer;
                match kind {
                    Kind::Rect(_) | Kind::Text(_) => {
                        out.tokens.push(Token::Leaf(kind));
                        out.has_text |= matches!(kind, Kind::Text(_));
                    }
                    _ if depth + 1 > MAX_SEGMENT_DEPTH => {
                        out.too_deep += 1;
                        out.drawn_too_deep += usize::from(drawn);
                    }
                    _ => {
                        out.tokens.push(Token::Open(kind));
                        let inside = viewports + usize::from(kind == Kind::Viewport);
                        let layered = in_layer || kind == Kind::Layer;
                        stack.push((content, 0, depth + 1, inside, layered));
                    }
                }
            }
            out
        }

        /// Kiểm list theo bất biến và theo mô hình: độ sâu thật (đo lại) `<= MAX_SEGMENT_DEPTH` và khớp
        /// `depth` lưu sẵn ở mọi list con; nội dung giữ lại, tổng số lệnh bị kẹp và `has_text` khớp mô hình.
        pub(crate) fn check(&self) -> Result<(), String> {
            measured_depth(&self.list)?;
            let expected = self.expected();
            if tokens(&self.list) != expected.tokens {
                return Err("nội dung giữ lại khác mô hình (bỏ nút sâu hơn trần từ gốc)".into());
            }
            let too_deep = too_deep_total(&self.list);
            if too_deep != expected.too_deep {
                return Err(format!(
                    "số lệnh bị kẹp {too_deep}, mô hình {}",
                    expected.too_deep
                ));
            }
            if self.list.has_text() != expected.has_text {
                return Err(format!("has_text khác mô hình ({})", expected.has_text));
            }
            Ok(())
        }
    }

    /// Nội dung lồng của một lệnh, đọc thẳng trường (không qua `Primitive::nested`).
    fn content_of(primitive: &Primitive) -> Option<(Kind, &DisplayList)> {
        match primitive {
            Primitive::Segment(s) => Some((Kind::Segment, &*s.content)),
            Primitive::Clip(g) => Some((Kind::Clip, &*g.content)),
            Primitive::Viewport(v) => Some((Kind::Viewport, &*v.content)),
            Primitive::Layer(l) => Some((Kind::Layer, &*l.content)),
            Primitive::Rect(_)
            | Primitive::Text(_)
            | Primitive::Path(_)
            | Primitive::Image(_)
            | Primitive::Quads(_) => None,
            #[cfg(test)]
            Primitive::Scene3d(_) => None,
        }
    }

    /// Độ sâu clip của một list theo giá trị lưu sẵn của các lệnh con (đọc thẳng trường, không qua
    /// `DisplayList::max_clip_depth`): nhóm clip, segment và lớp; viewport có clip stack riêng.
    fn stored_clip_depth(list: &DisplayList) -> ClipDepths {
        let stored = |p: &Primitive| match p {
            Primitive::Clip(g) => (g.depth, g.rounded_depth),
            Primitive::Segment(s) => (s.clip_depths.all, s.clip_depths.rounded),
            Primitive::Layer(l) => (l.clip_depths.all, l.clip_depths.rounded),
            _ => (0, 0),
        };
        let stored: Vec<_> = list.primitives.iter().map(stored).collect();
        ClipDepths {
            all: stored.iter().map(|d| d.0).max().unwrap_or(0),
            rounded: stored.iter().map(|d| d.1).max().unwrap_or(0),
        }
    }

    /// Độ sâu lồng thật của `list` (mọi lệnh lồng tính một tầng), đo bằng duyệt không đệ quy và không
    /// đọc `depth` lưu sẵn; lỗi nếu vượt trần hoặc `depth` lưu sẵn của một list con khác quy tắc đếm.
    /// WP-LAYER X2: cùng lượt kiểm theo quy nạp (mỗi list so với giá trị lưu sẵn của list con, đọc thẳng
    /// trường) độ sâu lớp (lớp cộng một; xuyên clip, segment, viewport), số lớp (bão hoà), độ sâu lớp
    /// `<= MAX_LAYER_DEPTH`, và độ sâu clip lưu sẵn của nhóm clip, segment, lớp (xuyên segment và lớp).
    pub(crate) fn measured_depth(list: &DisplayList) -> Result<usize, String> {
        let mut deepest = 0;
        let mut pending = vec![(list, 0_usize)];
        while let Some((list, depth)) = pending.pop() {
            let (mut local, mut layers) = (0, 0);
            let (mut count, mut backdrops) = (0_u32, 0_u32);
            for primitive in &list.primitives {
                let Some((kind, content)) = content_of(primitive) else {
                    continue;
                };
                deepest = deepest.max(depth + 1);
                local = local.max(1 + content.depth);
                let is_layer = usize::from(kind == Kind::Layer);
                layers = layers.max(is_layer + content.layer_depth);
                count = count
                    .saturating_add(is_layer as u32)
                    .saturating_add(content.layer_count);
                let own = matches!(primitive, Primitive::Layer(l) if l.backdrop().is_some());
                backdrops = backdrops
                    .saturating_add(u32::from(own))
                    .saturating_add(content.backdrop_count);
                let clip = stored_clip_depth(content);
                let stored = match primitive {
                    Primitive::Clip(g) => {
                        let rounded = matches!(g.shape, ClipShape::RoundedRect { .. });
                        let stored = ClipDepths {
                            all: g.depth,
                            rounded: g.rounded_depth,
                        };
                        let want = ClipDepths {
                            all: 1 + clip.all,
                            rounded: usize::from(rounded) + clip.rounded,
                        };
                        Some((stored, want))
                    }
                    Primitive::Segment(s) => Some((s.clip_depths, clip)),
                    Primitive::Layer(l) => {
                        if l.depth != 1 + content.layer_depth {
                            return Err(format!(
                                "độ sâu lớp lưu sẵn của lớp {} khác 1 + {} ở độ sâu {depth}",
                                l.depth, content.layer_depth
                            ));
                        }
                        Some((l.clip_depths, clip))
                    }
                    _ => None,
                };
                if let Some((stored, want)) = stored
                    && stored != want
                {
                    return Err(format!(
                        "độ sâu clip lưu sẵn {stored:?} khác quy tắc đếm {want:?} ({kind:?}, độ sâu {depth})"
                    ));
                }
                pending.push((content, depth + 1));
            }
            if local != list.depth {
                return Err(format!(
                    "depth lưu sẵn {} khác quy tắc đếm {local} ở độ sâu {depth}",
                    list.depth
                ));
            }
            if layers != list.layer_depth || layers > layer::MAX_LAYER_DEPTH {
                return Err(format!(
                    "layer_depth lưu sẵn {} khác quy tắc đếm {layers} (trần {}) ở độ sâu {depth}",
                    list.layer_depth,
                    layer::MAX_LAYER_DEPTH
                ));
            }
            if count != list.layer_count {
                return Err(format!(
                    "layer_count lưu sẵn {} khác quy tắc đếm {count} ở độ sâu {depth}",
                    list.layer_count
                ));
            }
            if backdrops != list.backdrop_count {
                return Err(format!(
                    "backdrop_count lưu sẵn {} khác quy tắc đếm {backdrops} ở độ sâu {depth}",
                    list.backdrop_count
                ));
            }
        }
        if deepest > MAX_SEGMENT_DEPTH {
            return Err(format!(
                "độ sâu thật {deepest} vượt trần {MAX_SEGMENT_DEPTH}"
            ));
        }
        Ok(deepest)
    }

    /// Tổng `too_deep` của list và mọi list con (kể cả nội dung viewport lồng).
    pub(crate) fn too_deep_total(list: &DisplayList) -> usize {
        let mut total = 0;
        let mut pending = vec![list];
        while let Some(list) = pending.pop() {
            total += list.too_deep;
            pending.extend(
                list.primitives
                    .iter()
                    .filter_map(|p| content_of(p).map(|c| c.1)),
            );
        }
        total
    }

    /// Chữ ký của list theo thứ tự vẽ (như `Built::expected`).
    fn tokens(list: &DisplayList) -> Vec<Token> {
        let mut out = Vec::new();
        let mut stack = vec![list.primitives.iter()];
        while let Some(top) = stack.last_mut() {
            let Some(primitive) = top.next() else {
                stack.pop();
                out.push(Token::Close);
                continue;
            };
            match (primitive, content_of(primitive)) {
                (_, Some((kind, content))) => {
                    out.push(Token::Open(kind));
                    stack.push(content.primitives.iter());
                }
                (Primitive::Rect(r), None) => {
                    out.push(Token::Leaf(Kind::Rect(r.rect.origin.x as u32)))
                }
                (Primitive::Text(t), None) => {
                    let id = t.text.trim_start_matches('t').parse().unwrap_or(u32::MAX);
                    out.push(Token::Leaf(Kind::Text(id)));
                }
                _ => unreachable!("lệnh lá chỉ có hình và chữ"),
            }
        }
        out
    }

    /// Một list đang dựng và chỉ số list tương ứng trong mô hình.
    type Pair = (DisplayList, usize);

    struct Gen {
        rng: Rng,
        reference: Reference,
        next_id: u32,
        /// Bọc bằng lớp được không (WP-LAYER X2). `false`: không rút thêm số ngẫu nhiên nào, nên luồng số và list
        /// của `random` giữ nguyên như trước khi có lớp.
        layers: bool,
    }

    impl Gen {
        fn list(&mut self) -> Pair {
            self.reference.lists.push(Vec::new());
            (DisplayList::new(), self.reference.lists.len() - 1)
        }

        fn record(&mut self, outer: &Pair, kind: Kind, content: usize) {
            self.reference.nodes.push((kind, content));
            let node = self.reference.nodes.len() - 1;
            self.reference.lists[outer.1].push(node);
        }

        /// Không, một hoặc hai lá (hình, hoặc chữ với xác suất 1/4).
        fn leaves(&mut self, outer: &mut Pair) {
            for _ in 0..self.rng.below(3) {
                self.next_id += 1;
                let id = self.next_id;
                let kind = if self.rng.chance(1, 4) {
                    outer.0.push_text(TextPrimitive::new(
                        Point::new(1.0, 1.0),
                        format!("t{id}"),
                        Color::WHITE,
                        TextStyle::new(10.0),
                    ));
                    Kind::Text(id)
                } else {
                    outer.0.push_rect(RectPrimitive::new(
                        Rect::new(Point::new(id as f32, 1.0), Size::new(1.0, 1.0)),
                        Color::WHITE,
                    ));
                    Kind::Rect(id)
                };
                self.record(outer, kind, usize::MAX);
            }
        }

        /// Bọc `inner` vào `outer` bằng một lệnh lồng, qua một đường dựng chọn ngẫu nhiên.
        fn wrap(&mut self, outer: &mut Pair, inner: Pair) {
            let (list, at) = inner;
            // Lớp (chỉ khi bật), trong trần lớp để `LayerPrimitive::new` luôn `Ok`: qua `Arc` mới hoặc list.
            if self.layers && self.rng.chance(1, 4) && list.layer_depth() < layer::MAX_LAYER_DEPTH {
                let layer = if self.rng.chance(1, 2) {
                    layer::LayerPrimitive::new(list)
                } else {
                    layer::LayerPrimitive::new(Arc::new(list))
                };
                let layer = layer
                    .expect("độ sâu lớp trong giới hạn")
                    .with_opacity(0.5)
                    .with_cache_hint(layer::CacheHint::Retain(SegmentKey(self.rng.next_u64())));
                outer.0.push(Primitive::Layer(layer));
                self.record(outer, Kind::Layer, at);
                return;
            }
            let key = SegmentKey(self.rng.next_u64());
            let area = Rect::new(Point::new(0.0, 0.0), Size::new(16.0, 16.0));
            // Clip phủ cả đích: bộ vẽ luôn đi vào nội dung nhóm.
            let clip =
                ClipShape::Rect(Rect::new(Point::new(0.0, 0.0), Size::new(4_096.0, 4_096.0)));
            let kind = match self.rng.below(7) {
                0 => {
                    outer.0.push_segment(SegmentPrimitive::new(key, list));
                    Kind::Segment
                }
                1 => {
                    let segment = SegmentPrimitive::new(key, Arc::new(list));
                    outer.0.push(Primitive::Segment(segment));
                    Kind::Segment
                }
                2 => {
                    outer
                        .0
                        .push_viewport(ViewportPrimitive::new(area, Color::BLACK, list));
                    Kind::Viewport
                }
                3 => {
                    // Trường công khai `content` sửa sau `new`, rồi thêm qua `push`.
                    let mut viewport =
                        ViewportPrimitive::new(area, Color::BLACK, DisplayList::new());
                    viewport.content = Box::new(list);
                    outer.0.push(Primitive::Viewport(viewport));
                    Kind::Viewport
                }
                _ if list.max_clip_depth() < MAX_CLIP_DEPTH => {
                    let group = ClipGroup::new(clip, list).expect("độ sâu clip trong giới hạn");
                    if self.rng.chance(1, 2) {
                        outer.0.push_clip(group);
                    } else {
                        outer.0.push(Primitive::Clip(group));
                    }
                    Kind::Clip
                }
                _ => {
                    outer.0.push_segment(SegmentPrimitive::new(key, list));
                    Kind::Segment
                }
            };
            self.record(outer, kind, at);
        }

        /// Chuỗi `levels` tầng bọc quanh lá ngẫu nhiên; mỗi tầng có thể thêm lá, ghép một list con dùng
        /// chung (`Arc` chung trong segment, hoặc bản chép trong viewport) từ `shared`.
        fn chain(&mut self, levels: usize, shared: &[(Arc<DisplayList>, usize)]) -> Pair {
            let mut inner = self.list();
            self.leaves(&mut inner);
            for _ in 0..levels {
                let mut outer = self.list();
                self.leaves(&mut outer);
                if !shared.is_empty() && self.rng.chance(1, 5) {
                    let (content, at) = &shared[self.rng.below(shared.len())];
                    let key = SegmentKey(self.rng.next_u64());
                    if self.rng.chance(1, 3) {
                        let area = Rect::new(Point::new(0.0, 0.0), Size::new(8.0, 8.0));
                        let copy = DisplayList::clone(content);
                        outer
                            .0
                            .push_viewport(ViewportPrimitive::new(area, Color::BLACK, copy));
                        self.record(&outer, Kind::Viewport, *at);
                    } else {
                        outer
                            .0
                            .push_segment(SegmentPrimitive::new(key, Arc::clone(content)));
                        self.record(&outer, Kind::Segment, *at);
                    }
                }
                self.wrap(&mut outer, inner);
                self.leaves(&mut outer);
                inner = outer;
            }
            inner
        }
    }

    /// List ngẫu nhiên (hạt `seed`): chuỗi `levels` tầng bọc (segment, nhóm clip, viewport trộn ngẫu
    /// nhiên), ghép thêm tối đa ba list con dùng chung (mỗi list tới 90 tầng, tự nó cũng có thể chạm trần).
    pub(crate) fn random(seed: u64, levels: usize) -> Built {
        generate(seed, levels, false)
    }

    /// Như [`random`], cộng lớp (WP-LAYER X2): mỗi tầng bọc là lớp với xác suất 1/4 khi còn trong
    /// `MAX_LAYER_DEPTH`. Luồng số khác `random` (cùng hạt cho list khác).
    pub(crate) fn random_with_layers(seed: u64, levels: usize) -> Built {
        generate(seed, levels, true)
    }

    fn generate(seed: u64, levels: usize, layers: bool) -> Built {
        let mut generator = Gen {
            rng: Rng(seed),
            reference: Reference::default(),
            next_id: 0,
            layers,
        };
        let mut shared = Vec::new();
        for _ in 0..generator.rng.below(4) {
            let depth = generator.rng.below(91);
            let (list, at) = generator.chain(depth, &[]);
            shared.push((Arc::new(list), at));
        }
        let (list, root) = generator.chain(levels, &shared);
        Built {
            list,
            reference: generator.reference,
            root,
        }
    }
}
