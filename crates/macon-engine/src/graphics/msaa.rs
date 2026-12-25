//! Khử răng cưa nhiều mẫu (MSAA) của bộ vẽ: lựa chọn công khai [`Msaa`]. Chỉ là dữ liệu; cấp attachment và vẽ ở `gpu/`.

/// Samples per pixel when geometry is drawn. The default is [`Msaa::Off`]; the engine never turns it on by itself.
///
/// The shaders already antialias rectangles, rounded corners, borders, text and shadows, so these look **the same** at `Off`
/// and at `X4` (at most one 8-bit code apart on an opaque background): there `X4` costs memory and bandwidth and an ordinary
/// interface gains nothing. It is meant for geometry whose edges are triangle edges.
///
/// Paths ([`crate::display_list::PathPrimitive`]) have such edges: at `Off` they are jagged. [`Msaa::Auto`] draws 4 samples
/// only in passes that contain a path (the main layer or a viewport). A frame with neither a path nor a 3D cell looks the same
/// at `Auto` as at `Off`, byte for byte, allocates no attachment and creates no 4-sample pipeline; the extra work compared
/// with `Off` is one walk over the layers of the frame to find out which of them have a path (its time has not been measured).
///
/// **Experimental.** Every 3D cell ([`crate::display_list::Primitive::Scene3d`]) asks for 4 samples at `X4` and `Auto`. When
/// there is no room for them, that cell alone falls back to 1 sample; the 2D part and the other cells keep theirs. At `Off` a
/// 3D cell is drawn with 1 sample.
///
/// `X4` and `Auto` need an adapter that supports 4 samples and resolving in the target format; without that, creating the
/// renderer returns [`crate::Error::Unsupported`] and never falls back to `Off` silently. Each distinct size among the 2D passes
/// that **ask** for 4 samples in a frame (`X4`: every pass, that is the target and each viewport size; `Auto`: only passes with
/// a path, so a size used only by passes without one does not count) needs an attachment of
/// `width × height × bytes per pixel × 4` bytes, counted in [`crate::ResourceBudget`]. When a frame has no room for them, its 2D
/// part is drawn with 1 sample, the same as `Off` byte for byte, and counted in [`crate::Diagnostics::effects_degraded`]; no
/// primitive is left out because of MSAA.
///
/// `#[non_exhaustive]`: levels may be added, so a `match` outside the crate needs a `_` arm.
///
/// ```
/// use macon_engine::graphics::msaa::Msaa;
/// use macon_engine::offscreen::OffscreenConfig;
///
/// assert_eq!(Msaa::default(), Msaa::Off);
/// assert_eq!(OffscreenConfig::new().msaa, Msaa::Off);
/// assert_eq!(OffscreenConfig::new().with_msaa(Msaa::X4).msaa, Msaa::X4);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Msaa {
    /// One sample per pixel (no MSAA).
    #[default]
    Off,
    /// Four samples per pixel, resolved to the single-sample target in the same render pass.
    X4,
    /// Four samples only for passes that draw a path ([`crate::display_list::PathPrimitive`]) and for 3D cells: the pass of
    /// the main layer or of a viewport with at least one drawn path is drawn as at `X4`, every other 2D pass with 1 sample as
    /// at `Off`. Attachments are allocated only for the sizes of passes with a path. Without room for them those passes are
    /// drawn with 1 sample (jagged paths, the same 2D image as `Off` byte for byte) and the frame counts once in
    /// [`crate::Diagnostics::effects_degraded`]. Needs an adapter with 4 samples, like `X4`. Not the default yet.
    Auto,
}

impl Msaa {
    /// Số mẫu mỗi pixel lớn nhất mà một pass vẽ ở mức này: 1 hoặc 4 (`Auto`: 4, chỉ ở pass có path).
    pub(crate) const fn samples(self) -> u32 {
        match self {
            Self::Off => 1,
            Self::X4 | Self::Auto => 4,
        }
    }
}
