//! Retained groups of rotated quads and the 2D camera that draws them (**Experimental**, issue #459).
//!
//! A group lives on the GPU: create it once with `create_quads` (on [`Context`](crate::platform::Context) or
//! [`OffscreenRenderer`](crate::offscreen::OffscreenRenderer)), then draw it every frame with a [`QuadGroupPrimitive`].
//! Moving the [`Camera2d`] uploads a small fixed record, however many quads the group has. Changing a few quads or
//! colors uploads only those.
//!
//! Map units are whatever the application chooses (metres, for example). The y axis points down, as everywhere else in the
//! engine, and positive angles turn clockwise on screen. For a map whose y axis points up, negate y and the angles.

use crate::geometry::{Color, Point, Rect};
use crate::resource::table::RawHandle;

/// One rotated rectangle of a group, in map units.
///
/// `#[non_exhaustive]`: outside the crate, build it with [`Quad::new`] and [`Quad::with_rotation`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Quad {
    /// Center, in map units.
    pub center: [f64; 2],
    /// Width and height before rotation, in map units. Zero is allowed and draws nothing.
    pub size: [f32; 2],
    /// Rotation around the center, in radians, clockwise on screen.
    pub rotation: f32,
    /// Fill color. Stored with 8 bits per channel; channels are clamped to `[0, 1]`, NaN becomes 0.
    pub color: Color,
}

impl Quad {
    /// A quad that is not rotated.
    pub const fn new(center: [f64; 2], size: [f32; 2], color: Color) -> Self {
        Self {
            center,
            size,
            rotation: 0.0,
            color,
        }
    }

    /// Sets the rotation, in radians.
    #[must_use]
    pub const fn with_rotation(mut self, radians: f32) -> Self {
        self.rotation = radians;
        self
    }
}

/// The edges of a [`Quad`] that get the outline of [`QuadGroupPrimitive::with_outline`] (**Experimental**, issue #486). Set
/// them with `set_quad_edges`, next to `create_quads`; every quad starts with [`QuadEdges::ALL`].
///
/// The names follow the axes of the quad **before** its rotation: `TOP` is the side towards negative y and `LEFT` the side
/// towards negative x. They turn with the quad.
///
/// ```
/// use macon_engine::graphics::quads::QuadEdges;
///
/// // The left one of two lots that form one building: no line where they meet.
/// let left_lot = QuadEdges::ALL.without(QuadEdges::RIGHT);
/// assert_eq!(left_lot, QuadEdges::TOP | QuadEdges::BOTTOM | QuadEdges::LEFT);
/// assert!(!left_lot.contains(QuadEdges::RIGHT));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QuadEdges(u8);

impl QuadEdges {
    /// No edge.
    pub const NONE: Self = Self(0);
    /// The side towards negative y.
    pub const TOP: Self = Self(1);
    /// The side towards positive x.
    pub const RIGHT: Self = Self(2);
    /// The side towards positive y.
    pub const BOTTOM: Self = Self(4);
    /// The side towards negative x.
    pub const LEFT: Self = Self(8);
    /// All four edges, the default.
    pub const ALL: Self = Self(15);

    /// These edges and those of `other`. Same as `self | other`.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// These edges except those of `other`.
    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Whether every edge of `other` is among these.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Bit của các cạnh KHÔNG có viền, dạng lưu trên GPU: 0 là đủ bốn cạnh.
    pub(crate) const fn hidden_bits(self) -> u32 {
        (Self::ALL.0 & !self.0) as u32
    }
}

impl Default for QuadEdges {
    fn default() -> Self {
        Self::ALL
    }
}

impl std::ops::BitOr for QuadEdges {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        self.with(other)
    }
}

/// Handle to a group of quads owned by a renderer. `Copy` and holds no data: dropping it frees nothing, call
/// `destroy_quads`. A handle that was destroyed or belongs to another renderer gives `Error::InvalidHandle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QuadGroupHandle(RawHandle);

impl QuadGroupHandle {
    /// Bọc tay cầm của bảng tài nguyên.
    pub(crate) const fn from_raw(raw: RawHandle) -> Self {
        Self(raw)
    }

    /// Tay cầm của bảng tài nguyên.
    pub(crate) const fn raw(self) -> RawHandle {
        self.0
    }
}

/// A 2D camera: which map point is in the middle of the view, how large the map is, and how it is turned.
///
/// ```
/// use macon_engine::geometry::{Point, Rect, Size};
/// use macon_engine::graphics::quads::Camera2d;
///
/// let view = Rect::new(Point::new(0.0, 0.0), Size::new(400.0, 200.0));
/// let mut camera = Camera2d::new([1000.0, 500.0], 2.0);
/// assert_eq!(camera.to_screen(view, [1010.0, 500.0]), Point::new(220.0, 100.0));
///
/// // Zoom in around the pointer: the map point under it stays where it is.
/// let pointer = Point::new(300.0, 50.0);
/// let anchor = camera.to_map(view, pointer);
/// camera.zoom *= 4.0;
/// let moved = camera.to_map(view, pointer);
/// camera.center[0] += anchor[0] - moved[0];
/// camera.center[1] += anchor[1] - moved[1];
/// assert_eq!(camera.to_screen(view, anchor), pointer);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Camera2d {
    /// Map point shown in the middle of the view.
    pub center: [f64; 2],
    /// Logical pixels (dp) per map unit. Must be finite and positive.
    pub zoom: f64,
    /// Rotation of the map around the middle of the view, in radians, clockwise on screen.
    pub rotation: f32,
}

impl Camera2d {
    /// A camera that is not rotated.
    pub const fn new(center: [f64; 2], zoom: f64) -> Self {
        Self {
            center,
            zoom,
            rotation: 0.0,
        }
    }

    /// Sets the rotation, in radians.
    #[must_use]
    pub const fn with_rotation(mut self, radians: f32) -> Self {
        self.rotation = radians;
        self
    }

    /// Screen position (dp) of a map point when this camera draws into `rect`. Use it to place labels over the map.
    pub fn to_screen(&self, rect: Rect, point: [f64; 2]) -> Point {
        let (sin, cos) = f64::from(self.rotation).sin_cos();
        let (x, y) = (point[0] - self.center[0], point[1] - self.center[1]);
        let [cx, cy] = middle(rect);
        Point::new(
            (cx + self.zoom * (x * cos - y * sin)) as f32,
            (cy + self.zoom * (x * sin + y * cos)) as f32,
        )
    }

    /// Map point under a screen position (dp): the inverse of [`to_screen`](Self::to_screen).
    pub fn to_map(&self, rect: Rect, point: Point) -> [f64; 2] {
        let (sin, cos) = f64::from(self.rotation).sin_cos();
        let [cx, cy] = middle(rect);
        let x = (f64::from(point.x) - cx) / self.zoom;
        let y = (f64::from(point.y) - cy) / self.zoom;
        [
            self.center[0] + x * cos + y * sin,
            self.center[1] - x * sin + y * cos,
        ]
    }

    /// Camera vẽ được: mọi số hữu hạn và `zoom` dương.
    pub(crate) fn is_valid(&self) -> bool {
        self.center.iter().all(|c| c.is_finite())
            && self.zoom.is_finite()
            && self.zoom > 0.0
            && self.rotation.is_finite()
    }
}

/// Điểm giữa của `rect` (dp).
pub(crate) fn middle(rect: Rect) -> [f64; 2] {
    [
        f64::from(rect.origin.x) + f64::from(rect.size.width) / 2.0,
        f64::from(rect.origin.y) + f64::from(rect.size.height) / 2.0,
    ]
}

/// Draws a group of quads into `rect` (dp) through a camera, clipped to `rect`.
///
/// It takes part in the drawing order like any other primitive: what is pushed before it is below, what is pushed after it
/// is above. Inside the group, later quads cover earlier ones. Edges are anti-aliased, and quads smaller than a pixel fade
/// with their area.
///
/// A visible group that cannot be drawn is skipped and counted in `Diagnostics::quad_groups_skipped`; the frame is still
/// drawn. This happens when the handle is dead or belongs to another renderer, or when the camera has a value that is not
/// finite or a `zoom` that is not positive, or when `min_size` or `outline_width` is negative or not finite.
///
/// ```no_run
/// use macon_engine::display_list::DisplayList;
/// use macon_engine::geometry::{Color, Point, Rect, Size};
/// use macon_engine::graphics::quads::{Camera2d, Quad, QuadGroupPrimitive};
/// use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
///
/// let mut renderer = OffscreenRenderer::new(OffscreenConfig::new())?;
/// let lots = [
///     Quad::new([0.0, 0.0], [10.0, 20.0], Color::rgb(0.2, 0.6, 0.3)).with_rotation(0.3),
///     Quad::new([14.0, 0.0], [10.0, 20.0], Color::rgb(0.8, 0.3, 0.2)).with_rotation(0.3),
/// ];
/// let group = renderer.create_quads(&lots)?;
/// renderer.set_quad_colors(group, 1, &[Color::rgb(0.9, 0.8, 0.1)])?;
///
/// let view = Rect::new(Point::new(0.0, 0.0), Size::new(320.0, 200.0));
/// let mut list = DisplayList::new();
/// list.push_quads(QuadGroupPrimitive::new(group, view, Camera2d::new([7.0, 0.0], 4.0)));
/// renderer.render(&list, view.size, 1.0, Color::WHITE, None)?;
/// # Ok::<(), macon_engine::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct QuadGroupPrimitive {
    /// The group to draw.
    pub group: QuadGroupHandle,
    /// The view, in dp. The camera center is in its middle.
    pub rect: Rect,
    /// The camera.
    pub camera: Camera2d,
    /// Whether opaque quads that share an edge hide the background there. `false` by default. See
    /// [`QuadGroupPrimitive::with_seamless`].
    pub seamless: bool,
    /// The smallest width and height a quad has on screen, in dp. 0 by default: quads shrink freely. See
    /// [`QuadGroupPrimitive::with_min_size`].
    pub min_size: f32,
    /// Width of the outline inside the edges of every quad, in dp. 0 by default: no outline. See
    /// [`QuadGroupPrimitive::with_outline`].
    pub outline_width: f32,
    /// Color of the outline. Stored like [`Quad::color`].
    pub outline_color: Color,
}

impl QuadGroupPrimitive {
    /// Draws `group` into `rect` through `camera`.
    pub const fn new(group: QuadGroupHandle, rect: Rect, camera: Camera2d) -> Self {
        Self {
            group,
            rect,
            camera,
            seamless: false,
            min_size: 0.0,
            outline_width: 0.0,
            outline_color: Color::BLACK,
        }
    }

    /// Sets [`QuadGroupPrimitive::seamless`].
    ///
    /// By default a quad covers the exact part of each pixel that it fills. Two quads that share an edge then both cover a
    /// part of the pixels on that edge, and up to a quarter of the background shows through (more where corners meet, or where
    /// quads are smaller than a pixel).
    ///
    /// With `seamless`, an opaque quad fully covers every pixel whose center it contains and fades out just outside its
    /// edges, so quads that tile an area leave no background visible, at any rotation and zoom within the `f32` precision of
    /// the group. Two shared edges may be up to 1/8 px apart on screen; rounding can exceed that far from the middle of the
    /// group at a very large zoom. In exchange:
    ///
    /// - quads look about 0.3 px larger on each side;
    /// - a side shorter than 2 px grows more, up to 0.6 px on each side for a side of 1 px or less. Small quads with gaps
    ///   between them therefore close those gaps: leave the option off for them;
    /// - on the outer edge of a row of quads, a faint dot can show where each shared edge ends, because both quads fade out
    ///   over the same pixel.
    ///
    /// The exact width of this growth may change between versions; do not rely on it.
    ///
    /// Quads that are not opaque, or that have a zero size, are drawn as without the option. It costs no extra pass, memory
    /// or upload, and it can change from frame to frame.
    pub const fn with_seamless(mut self, seamless: bool) -> Self {
        self.seamless = seamless;
        self
    }

    /// Sets [`QuadGroupPrimitive::min_size`]: a side that would be shorter than `size` dp on screen is drawn `size` dp long.
    ///
    /// Each side is handled on its own, and the center and the rotation stay: a long thin road only gets thicker. Use it for
    /// roads and markers that must stay visible when the map is zoomed out. Quads that grow cover their neighbours, so a
    /// group of densely packed lots turns into one patch; draw whole blocks instead.
    ///
    /// Quads with a zero side or a zero alpha stay hidden. The value must be finite and not negative, otherwise the group is
    /// skipped and counted in `Diagnostics::quad_groups_skipped`. It costs no extra pass, memory or upload.
    ///
    /// The engine does not do hit testing. To hit what is visible, compare against the drawn size, which in map units is
    /// `max(side, min_size / zoom)`:
    ///
    /// ```
    /// use macon_engine::geometry::{Color, Point, Rect, Size};
    /// use macon_engine::graphics::quads::{Camera2d, Quad};
    ///
    /// fn hit(quad: &Quad, at: [f64; 2], camera: &Camera2d, min_size: f32) -> bool {
    ///     if quad.size[0] <= 0.0 || quad.size[1] <= 0.0 || quad.color.a <= 0.0 {
    ///         return false; // hidden
    ///     }
    ///     let smallest = f64::from(min_size) / camera.zoom;
    ///     let half = quad.size.map(|side| f64::from(side).max(smallest) / 2.0);
    ///     let (sin, cos) = f64::from(quad.rotation).sin_cos();
    ///     let (x, y) = (at[0] - quad.center[0], at[1] - quad.center[1]);
    ///     (x * cos + y * sin).abs() <= half[0] && (y * cos - x * sin).abs() <= half[1]
    /// }
    ///
    /// let view = Rect::new(Point::new(0.0, 0.0), Size::new(200.0, 100.0));
    /// let camera = Camera2d::new([0.0, 0.0], 0.1);
    /// let road = Quad::new([0.0, 0.0], [900.0, 8.0], Color::BLACK); // 0.8 dp thick on screen
    /// let at = camera.to_map(view, Point::new(100.0, 51.0)); // 1 dp below its middle
    /// assert!(!hit(&road, at, &camera, 0.0));
    /// assert!(hit(&road, at, &camera, 3.0));
    ///
    /// let hidden = Quad::new([0.0, 0.0], [900.0, 8.0], Color::new(0.0, 0.0, 0.0, 0.0));
    /// assert!(!hit(&hidden, at, &camera, 3.0));
    /// ```
    #[must_use]
    pub const fn with_min_size(mut self, size: f32) -> Self {
        self.min_size = size;
        self
    }

    /// Draws an outline `width` dp wide inside the edges of every quad of the group.
    ///
    /// The width stays the same on screen at any zoom; for a width in map units, pass that width times `zoom`. Quads do not
    /// grow. A quad narrower than twice the width is all outline.
    ///
    /// The outline is laid **over** the color of the quad, and the quad keeps its own alpha. One translucent color therefore
    /// gives each quad an outline in its own shade, for example black with an alpha of 0.35. This differs from the border of
    /// a [`RectPrimitive`](crate::display_list::RectPrimitive), which replaces the fill.
    ///
    /// Where two quads share an edge, both outlines show, side by side. To leave them out there, choose the edges of each
    /// quad with `set_quad_edges` ([`QuadEdges`]). The outline of an edge runs straight to both ends of that edge, so it
    /// joins the outline of the next quad.
    ///
    /// The group has one outline for all quads; put quads that need another one in another group. A width of 0 or an alpha
    /// of 0 draws no outline. The width must be finite and not negative, otherwise the group is skipped and counted in
    /// `Diagnostics::quad_groups_skipped`. It costs no extra pass or upload, and no memory unless `set_quad_edges` was used.
    ///
    /// Four lots of one building, outlined only on the outside. `with_seamless` hides the background between them:
    ///
    /// ```no_run
    /// use macon_engine::geometry::{Color, Point, Rect, Size};
    /// use macon_engine::graphics::quads::{Camera2d, Quad, QuadEdges, QuadGroupPrimitive};
    /// use macon_engine::offscreen::{OffscreenConfig, OffscreenRenderer};
    ///
    /// let mut renderer = OffscreenRenderer::new(OffscreenConfig::new())?;
    /// let lot = |x| Quad::new([x, 0.0], [10.0, 20.0], Color::rgb(0.2, 0.5, 0.8));
    /// let group = renderer.create_quads(&[lot(0.0), lot(10.0), lot(20.0), lot(30.0)])?;
    /// let middle = QuadEdges::TOP | QuadEdges::BOTTOM;
    /// let edges = [middle | QuadEdges::LEFT, middle, middle, middle | QuadEdges::RIGHT];
    /// renderer.set_quad_edges(group, 0, &edges)?;
    ///
    /// let view = Rect::new(Point::new(0.0, 0.0), Size::new(320.0, 200.0));
    /// let building = QuadGroupPrimitive::new(group, view, Camera2d::new([15.0, 0.0], 6.0))
    ///     .with_seamless(true)
    ///     .with_outline(1.0, Color::new(0.0, 0.0, 0.0, 0.6));
    /// # let _ = building;
    /// # Ok::<(), macon_engine::Error>(())
    /// ```
    #[must_use]
    pub const fn with_outline(mut self, width: f32, color: Color) -> Self {
        self.outline_width = width;
        self.outline_color = color;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Size;

    #[test]
    fn camera_maps_there_and_back() {
        let view = Rect::new(Point::new(20.0, 10.0), Size::new(300.0, 180.0));
        for rotation in [0.0, 0.4, -2.0] {
            let camera = Camera2d::new([1_200_000.5, 600_000.25], 3.0).with_rotation(rotation);
            let at = camera.to_screen(view, camera.center);
            assert_eq!(at, Point::new(170.0, 100.0));
            let map = camera.to_map(view, Point::new(33.0, 150.0));
            let back = camera.to_screen(view, map);
            assert!((back.x - 33.0).abs() < 1e-3 && (back.y - 150.0).abs() < 1e-3);
        }
    }

    #[test]
    fn positive_rotation_is_clockwise_on_screen() {
        let view = Rect::new(Point::new(0.0, 0.0), Size::new(100.0, 100.0));
        let camera = Camera2d::new([0.0, 0.0], 1.0).with_rotation(std::f32::consts::FRAC_PI_2);
        let right = camera.to_screen(view, [10.0, 0.0]);
        assert!((right.x - 50.0).abs() < 1e-4 && (right.y - 60.0).abs() < 1e-4);
    }

    #[test]
    fn bad_cameras_are_not_valid() {
        assert!(Camera2d::new([0.0, 0.0], 1.0).is_valid());
        for camera in [
            Camera2d::new([f64::NAN, 0.0], 1.0),
            Camera2d::new([0.0, 0.0], 0.0),
            Camera2d::new([0.0, 0.0], -1.0),
            Camera2d::new([0.0, 0.0], f64::INFINITY),
            Camera2d::new([0.0, 0.0], 1.0).with_rotation(f32::NAN),
        ] {
            assert!(!camera.is_valid(), "{camera:?}");
        }
    }
}
