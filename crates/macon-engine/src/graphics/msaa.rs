//! Khử răng cưa nhiều mẫu (MSAA) của bộ vẽ: lựa chọn công khai [`Msaa`]. Chỉ là dữ liệu; cấp attachment và vẽ ở `gpu/`.

/// Số mẫu mỗi pixel khi vẽ hình học. Mặc định [`Msaa::Off`]; engine không tự bật ở đâu cả.
///
/// Hình chữ nhật, bo góc, viền, chữ và bóng của engine tự khử răng cưa bằng shader, nên chúng trông NHƯ NHAU ở `Off` và
/// `X4` (lệch tối đa một mã màu 8 bit trên nền đục): `X4` tốn thêm bộ nhớ và băng thông mà giao diện thường không được gì. Nó dành cho
/// hình học có cạnh là cạnh tam giác.
///
/// Path ([`crate::display_list::PathPrimitive`]) có cạnh là cạnh tam giác: ở `Off` cạnh path có răng cưa. [`Msaa::Auto`]
/// chỉ vẽ 4 mẫu ở pass có path (lớp chính hay viewport). Khung không path ở `Auto` cho ảnh giống `Off` từng byte, không cấp
/// attachment và không tạo pipeline 4 mẫu nào; việc thêm so với `Off` là một lượt duyệt các lớp của khung để biết lớp nào có
/// path (thời gian của nó chưa đo).
///
/// **Experimental.** Every 3D cell ([`crate::display_list::Primitive::Scene3d`]) asks for 4 samples at `X4` and `Auto`. When
/// there is no room for them, that cell alone falls back to 1 sample; the 2D part and the other cells keep theirs. At `Off` a
/// 3D cell is drawn with 1 sample.
///
/// `X4` và `Auto` cần adapter hỗ trợ 4 mẫu và resolve ở định dạng đích; không có thì tạo bộ vẽ trả
/// [`crate::Error::Unsupported`], không lùi âm thầm về `Off`. Mỗi cỡ khác nhau của các pass XIN 4 mẫu trong khung (`X4`: mọi
/// pass, tức đích và mỗi cỡ viewport; `Auto`: chỉ pass có path, cỡ chỉ có ở pass không path không tính) cần một attachment
/// `rộng × cao × byte mỗi pixel × 4` byte, tính vào [`crate::ResourceBudget`]. Khung không đủ chỗ cho chúng được vẽ ở 1
/// mẫu, giống `Off` từng byte, và đếm ở [`crate::Diagnostics::effects_degraded`]; không primitive nào bị bỏ vì MSAA.
///
/// `#[non_exhaustive]`: có thể thêm mức, nên bên ngoài crate `match` phải có nhánh `_`.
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
    /// Một mẫu mỗi pixel (không MSAA).
    #[default]
    Off,
    /// Bốn mẫu mỗi pixel, resolve về đích một mẫu trong cùng render pass.
    X4,
    /// Bốn mẫu chỉ cho pass vẽ có path ([`crate::display_list::PathPrimitive`]): pass của lớp chính hay của một viewport
    /// có ít nhất một path được vẽ thì vẽ như `X4`, mọi pass khác vẽ 1 mẫu như `Off`. Khung không có path giống `Off` từng
    /// byte và không cấp attachment nào; attachment chỉ cấp cho các cỡ pass có path. Thiếu chỗ cho chúng thì các pass đó vẽ
    /// 1 mẫu (path răng cưa, ảnh giống `Off` từng byte) và khung đếm một lần ở
    /// [`crate::Diagnostics::effects_degraded`]. Cần adapter hỗ trợ 4 mẫu như `X4`. Chưa phải mặc định.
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
