//! Bóng giải tích của hình chữ nhật (WP-SHADOW; ADR 0019 QĐ-2, QĐ-12, mục 4.2): quy bóng về pixel vật lý
//! của lớp, điều kiện bỏ, biên (`effect_chain_bounds`) và mã hoá instance cho `shadow.wgsl`.
//!
//! # Ngữ nghĩa (pixel vật lý)
//! Hình `S` = `rect × scale`, bán kính `r` = bán kính đã kẹp × scale. Bóng đã kẹp (`BoxShadow::effective`):
//! `d` = offset × scale, `σ` = sigma × scale, `s` = spread × scale, màu đổi sang tuyến tính premultiplied.
//! - Bóng ngoài: hình bóng `T` = `S` dịch `d`, nới `s` mỗi cạnh, bán kính `max(0, r + s)`; giá trị
//!   `màu · B_T(p) · (1 − M_S(p))`.
//! - Bóng trong: lỗ `H` = `S` co `s` mỗi cạnh, bán kính `max(0, r − s)`, dịch `d`; giá trị
//!   `màu · K(p) · (1 − B_H(p))`, `K` là độ phủ bên trong viền (`inner_cover` của `rect.wgsl`; không viền thì
//!   là độ phủ `M_S` của hình). Lỗ rỗng ⇒ `B_H = 0`.
//! - Miền số (bảng bất biến và chứng minh ở [`plan_shadow`]): hình có `|x|, |y|, |x + w|, |y + h|` hay `w, h`
//!   vượt `2^15` px ([`SHAPE_DOMAIN_PX`]), hoặc không hữu hạn ⇒ bỏ bóng, đếm `effects_skipped`; `d`, `s`, `σ` kẹp vào
//!   `±2^14` px ([`PARAM_CLAMP_PX`]); hình học tính CHÍNH XÁC bằng số nguyên trên lưới `2^-32` px rồi mới mã hoá
//!   `f32`, sai số mã hoá mỗi số `<= 2^-9` px. Không có nhánh xấp xỉ.
//! - `M_S(p) = clamp(0,5 − sdf_S(p), 0, 1)` (cùng công thức `outer_cover` của `rect.wgsl`); `B` là Gaussian σ
//!   của mặt nạ liên tục khi `σ >= SIGMA_IDENTITY_PX`, ngược lại là mặt nạ khử răng cưa `clamp(0,5 − sdf)`
//!   (bóng sắc, mã hoá `σ = 0`).
//!
//! # Thuật toán của `B` (shader, cùng phép với mô hình CPU `shadow::model`)
//! Toạ độ cục bộ `(x, y)` so với tâm hình, nửa cạnh `a`, `b`, bán kính `ρ`. Gaussian tách được nên
//! `B = ∫ φ_σ(y − t) · [Φ((x + w(t))/σ) − Φ((x − w(t))/σ)] dt` với `w(t)` là nửa bề rộng hàng của hình.
//! Dải thẳng `|t| <= b − ρ` có lời giải đóng (rect sắc: toàn bộ `B`). Hai dải góc (`t ∈ [b − ρ, b]` và đối
//! xứng) tham số hoá cung bằng nửa góc `t(u) = b − ρ + ρ·2u/(1 + u²)`, `w(u) = a − ρ + ρ·(1 − u²)/(1 + u²)`,
//! `u ∈ [0, 1]` (không lượng giác). Mỗi số hạng biên (`Φ((x ± w)/σ)`) xét riêng trong cửa sổ `±4σ` theo `t`
//! và theo `w`: ngoài cửa sổ `w` số hạng bão hoà (0 hoặc 1) nên khối lượng Gaussian của đoạn đó cộng chính
//! xác; trong cửa sổ, chia `SEGMENTS` đoạn đều theo `u`, mỗi đoạn có trọng số chính xác
//! `Φ((t(u₁) − y)/σ) − Φ((t(u₀) − y)/σ)` và giá trị hàng tại điểm giữa. Phần dải góc ngoài cửa sổ `t` bị bỏ
//! (khối lượng `<= Φ(−4)` mỗi phía). `Φ` dùng `erf` hữu tỉ Abramowitz–Stegun 7.1.28 (sai số `<= 3·10⁻⁷`),
//! chỉ `+ − × ÷ sqrt`: không `exp`, `sin`, `cos` (WGSL chỉ hứa `sin`/`cos` sai số `2⁻¹¹`).
//!
//! # Sai số đã đo (mô hình CPU)
//! `SEGMENTS` chọn bằng đo (test `segment_count_is_the_smallest_that_meets_the_budget`): mô hình `f64` lệch
//! tham chiếu CPU (`graphics::shadow_ref`) dưới 4/255 trên lưới `ρ/σ ∈ [0, 512]`, `σ ∈ [0,25; 256]` px
//! quanh góc; golden GPU trong `offscreen/shadow_tests.rs`.

use crate::damage::{PixelBox, RECT_AA_PX, union_opt};
use crate::display_list::RectPrimitive;
use crate::graphics::effect::{BoxShadow, SIGMA_IDENTITY_PX};

use super::clip::PixelRect;
use super::instance::linear_rgba;

#[cfg(test)]
pub(crate) mod model;
#[cfg(test)]
mod tests;

/// Số đoạn cầu phương mỗi số hạng biên của dải góc: bằng `SHADOW_SEGMENTS` của `shadow.wgsl` (test giữ hai
/// số bằng nhau), chọn bằng đo. Chỉ mô hình CPU dùng.
#[cfg(test)]
pub(super) const SEGMENTS: u32 = 8;
/// Cửa sổ (số σ mỗi phía) của dải góc, theo `t` và theo `w` (`SHADOW_WINDOW` của `shadow.wgsl`).
#[cfg(test)]
pub(super) const WINDOW_SIGMAS: f32 = 4.0;
/// Số `f32` của một instance bóng (6 × `vec4<f32>`).
pub(super) const SHADOW_FLOATS: usize = 24;
/// Byte của một instance bóng.
pub(super) const BYTES_PER_SHADOW: usize = SHADOW_FLOATS * 4;
/// Tầm của bóng ngoài quanh hình bóng: `⌈3σ⌉` (ADR 0019 QĐ-12; `Φ(−3)` ≈ 0,34/255).
const REACH_SIGMAS: f32 = 3.0;
/// Cận miền của hình (px), `2^15`: `|x|, |y|, |x + w|, |y + h| <= 2^15` và `w, h <= 2^15`. Hình ngoài miền ⇒ bóng
/// bị bỏ ([`Skip::OutOfDomain`]). Chọn theo ngân sách sai số của mã hoá `f32` (chứng minh ở [`plan_shadow`]): cùng
/// [`PARAM_CLAMP_PX`], mọi số hình học của instance bóng có độ lớn `<= 2^16` px.
pub(super) const SHAPE_DOMAIN_PX: f64 = 32_768.0;
/// Cận kẹp (px) của tham số bóng, `2^14`: `offset`, `spread` vào `[−2^14, 2^14]`, σ vào `[0, 2^14]`.
pub(super) const PARAM_CLAMP_PX: f64 = 16_384.0;
/// Số đơn vị lưới trong 1 px: hình học bóng tính bằng số nguyên `i64`, đơn vị `2^-32` px.
const UNITS_PER_PX: f64 = 4_294_967_296.0;

/// Loại bóng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShadowKind {
    /// Bóng ngoài (CSS `box-shadow`).
    Outer,
    /// Bóng trong (CSS `inset`).
    Inner,
}

/// Một bóng đã quy về pixel vật lý, đã kẹp, đã qua ba điều kiện bỏ (ADR 0019 4.2) và kiểm miền của hình: sẽ
/// được vẽ nếu quad của nó còn giao clip và ngân sách đủ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ShadowGeometry {
    pub(super) kind: ShadowKind,
    /// Hình `S`: `x, y, rộng, cao`.
    pub(super) shape: [f32; 4],
    /// Bán kính của `S` (đã kẹp).
    pub(super) shape_radius: f32,
    /// Độ dày viền của `S` (đã kẹp); chỉ bóng trong dùng (vùng `K`).
    pub(super) border: f32,
    /// Hình bóng `T` (ngoài) hoặc lỗ `H` (trong): `x, y, rộng, cao` (lỗ rỗng: `[0, 0, 0, 0]`).
    pub(super) target: [f32; 4],
    /// Bán kính của `T`/`H`, kẹp vào `[0, nửa cạnh ngắn]`.
    pub(super) target_radius: f32,
    /// σ (px); 0 ⇒ bóng sắc.
    pub(super) sigma: f32,
    /// Màu tuyến tính premultiplied.
    pub(super) color: [f32; 4],
}

/// Hình `S` của `rect` ở pixel vật lý, như `instance::rect_instance` (chỗ đổi đơn vị của hình).
pub(super) fn shape_px(rect: &RectPrimitive, scale: f32) -> [f32; 4] {
    [
        rect.rect.origin.x * scale,
        rect.rect.origin.y * scale,
        rect.rect.size.width.max(0.0) * scale,
        rect.rect.size.height.max(0.0) * scale,
    ]
}

/// Lý do bóng không được vẽ (`Err` của [`plan_shadow`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Skip {
    /// Alpha `<= 0` hoặc NaN (ADR 0019 4.2 (1)). Không đếm.
    Transparent,
    /// Bóng sắc (σ px `< SIGMA_IDENTITY_PX`) có offset `= 0` và spread `<= 0` (ADR 4.2 (3)). Không đếm.
    Identity,
    /// Hình ngoài miền: instance của hình (`rect × scale`, bán kính; viền với bóng trong) không hữu hạn, hoặc
    /// `|x|, |y|, |x + w|, |y + h|` hay `w, h` vượt [`SHAPE_DOMAIN_PX`] (`2^15` px). Bóng có thể thấy mà không vẽ
    /// nên ĐẾM `effects_skipped`.
    OutOfDomain,
    /// Bóng ngoài có hình bóng rỗng (ADR 4.2 (2)). Không đếm.
    Empty,
}

impl Skip {
    /// Lý do được đếm vào `effects_skipped` (phương án lùi, như bóng thiếu ngân sách): chỉ
    /// [`Skip::OutOfDomain`]. Các lý do khác là điều kiện bỏ của ADR 4.2 (vùng bóng chắc chắn rỗng).
    pub(super) fn counted(self) -> bool {
        self == Skip::OutOfDomain
    }
}

/// Quy `shadow` của `rect` về pixel vật lý (`scale` hữu hạn, dương), áp điều kiện bỏ, rồi mã hoá hình bóng/lỗ
/// cho `f32` của shader. `Err`: không vẽ; [`Skip::counted`] cho biết có đếm `effects_skipped` không.
///
/// # Miền số (thứ tự tính)
/// 1. **Kẹp** (sau kẹp P-9 của `BoxShadow::effective`): σ px = `sigma × scale` (`f32`) vào `[0, 2^14]`;
///    `d = offset × scale`, `s = spread × scale` (tích hai `f32` có 48 bit có nghĩa: chính xác trong `f64`) vào
///    `[−2^14, 2^14]` ([`PARAM_CLAMP_PX`]). Kẹp xong mới làm hình học: ảnh là ảnh ĐÚNG của tham số đã kẹp.
/// 2. **Miền của hình**: `S = (x, y, w, h)` là instance `f32` của hình (`rect × scale`, đúng số `rect.wgsl`
///    nhận), `r` là bán kính đã kẹp × scale. Không hữu hạn (cả viền của bóng trong), `w > 2^15` hay `h > 2^15`, hoặc
///    (trên giá trị đã lượng tử ở bước 3) `|x|, |y|, |x + w|, |y + h| > 2^15` px ([`SHAPE_DOMAIN_PX`]) ⇒
///    [`Skip::OutOfDomain`]. Trong miền: `0 <= w, h <= 2^15`, `0 <= r <= min(w, h) / 2 <= 2^14` (bán kính và viền kẹp
///    vào nửa cạnh ngắn). Cận cỡ `2^15` là cần: chỉ với cận biên, `w` tới `2^16` cộng `2g` tới `2^15` cho cỡ hộp bóng
///    `1,5 · 2^16`, nơi bước `f32` là `2^-7` px.
/// 3. **Lượng tử**: `x, y, w, h, r, d, s` làm tròn về bội gần nhất của `2^-32` px (nửa ra xa 0), thành số nguyên
///    `i64` đơn vị `2^-32` px. Mọi `f32` từ `2^-9` trở lên đã là bội của `2^-32` (bước `f32` ở đó `>= 2^-32`), nên
///    chỉ toạ độ hình dưới `2^-9` px và tích `offset × scale`/`spread × scale` có bit dưới `2^-32` bị đổi, tối đa
///    `2^-33` px. Đây là phép làm tròn DUY NHẤT trước bước mã hoá.
/// 4. **Hình học** (số nguyên, CHÍNH XÁC, thứ tự cộng không ảnh hưởng): hình bóng `T` (ngoài: dịch `d`, nới
///    `g = s`) hoặc lỗ `H` (trong: co `s`, dịch `d`, tức `g = −s`) có gốc `x + d − g` và cỡ `w + 2g` (tính gốc và cỡ
///    trước, không dựng hai biên rồi trừ); bán kính kép `2ρ = min(2·max(r + g, 0), cạnh ngắn)`, tức `ρ` kẹp vào
///    `[0, nửa cạnh ngắn]` mà không cần nửa đơn vị.
/// 5. **Rỗng**: cỡ `<= 0` trên một trục: bóng ngoài ⇒ [`Skip::Empty`]; bóng trong ⇒ lỗ rỗng `[0, 0, 0, 0]`,
///    bán kính 0.
/// 6. **Mã hoá**: số nguyên `u` thành `f32` gần nhất của `u · 2^-32` (`i64 as f32` làm tròn đúng, chia luỹ thừa
///    2 không làm tròn); `ρ = f32(2ρ) / 2`. Làm tròn đơn điệu nên `ρ_f32 <= min(rộng_f32, cao_f32) / 2`.
///
/// Không cắt hình bóng, không hạ bán kính, không phân loại "phủ kín/không thấy": bóng ngoài ở xa mọi đích có quad
/// giao clip rỗng (culling: không instance, không đếm); lỗ ở xa hay phủ kín cho mặt nạ bão hoà trong shader.
///
/// # Bất biến và chứng minh (đơn vị lưới = `2^-32` px)
/// | Đại lượng | Cận (px) | Cận (đơn vị) |
/// |---|---|---|
/// | `\|x\|, \|y\|, \|x + w\|, \|y + h\|` | `<= 2^15` | `<= 2^47` |
/// | `w, h` | `<= 2^15` | `<= 2^47` |
/// | `r` | `<= 2^14` | `<= 2^46` |
/// | `\|d\|, \|s\|` (đã kẹp), σ | `<= 2^14` | `<= 2^46` |
/// | gốc `\|x + d − g\|` | `<= 2^15 + 2^14 + 2^14 = 2^16` | `<= 2^48` |
/// | cỡ `\|w + 2g\|`, `2·\|r + g\|`, `2ρ` | `<= 2^15 + 2^15 = 2^16` | `<= 2^48` |
///
/// (a) Lượng tử chính xác: số vào có `|v| <= 2^15` (kiểm trước), nên `v · 2^32` là nhân luỹ thừa 2 trong `f64`
/// (không làm tròn, `<= 2^47`), `f64::round` chính xác, và số nguyên `<= 2^47` đổi sang `i64` chính xác. (b) Mọi
/// trung gian `<= 2^49 < 2^63`: không tràn `i64`, mọi phép (cộng, trừ, nhân 2, so sánh) chính xác. (c) Mã hoá: mỗi
/// số hình học của hộp bóng (gốc, cỡ, `2ρ`) có độ lớn `<= 2^16` px; bước `f32` trên `[2^15, 2^16)` là `2^-8` px (nhỏ
/// hơn ở độ lớn nhỏ hơn) và `2^16` biểu diễn đúng, nên `f32` gần nhất lệch giá trị chính xác `<= 2^-9` px (0,0020);
/// `ρ = f32(2ρ) / 2` lệch `<= 2^-10` px; `u ≠ 0` có `|u · 2^-32| >= 2^-32`, không dưới chuẩn. Một biên của hộp đã mã
/// hoá (`x` hay `x + w`) là tổng của tối đa hai số đó nên lệch `<= 2^-8` px. (d) Sai số độ phủ do mã hoá: dời một
/// cạnh của hình bóng `e` px đổi mặt nạ mờ `<= e · max φ_σ = e / (σ√(2π))`, `<= 1,6 e` vì σ `>= 0,25` px
/// (`SIGMA_IDENTITY_PX`); bóng sắc (mặt nạ `clamp(0,5 − sdf)`) có độ dốc 1/px. Vậy một số lệch `2^-9` px đổi độ phủ
/// `<= 2^-9 · 1,6 = 0,0031` (0,8/255); một biên (`2^-8` px) `<= 0,0063` (1,6/255); cận thô cộng cả hai trục
/// (pixel ở góc) `<= 0,0125` (3,2/255), chỉ ở σ = 0,25 px (σ = 1 px: `<= 0,8/255`). Chưa gồm làm tròn `f32` của
/// chính phép tính trong shader (cùng độ lớn; test GPU đo cả hai). Test giữ (c) ở mọi ca vẽ: sai số mã hoá so lưới.
///
/// # Bảng ngữ nghĩa (kiểm từ trên xuống)
/// | Điều kiện | Kết quả |
/// |---|---|
/// | alpha `<= 0` hoặc NaN | bỏ, không đếm (ADR 4.2 (1)) |
/// | σ px `< SIGMA_IDENTITY_PX`, offset `= 0`, spread `<= 0` | bỏ, không đếm (ADR 4.2 (3)) |
/// | hình ngoài miền (không hữu hạn, biên vượt `±2^15` px, hoặc rộng/cao `> 2^15` px) | bỏ, ĐẾM `effects_skipped` |
/// | `\|offset\|`, `\|spread\|`, σ px `> 2^14` | kẹp về `±2^14` px rồi đi tiếp bảng |
/// | ngoài: `T` rỗng (`w + 2s <= 0` hoặc `h + 2s <= 0`) | bỏ, không đếm (ADR 4.2 (2)) |
/// | trong: `H` rỗng (`w − 2s <= 0` hoặc `h − 2s <= 0`) | vẽ: lỗ rỗng, màu `· K` |
/// | còn lại | vẽ `T`/`H` chính xác (không cắt, không xấp xỉ); quad ngoài clip ⇒ culling |
pub(super) fn plan_shadow(
    rect: &RectPrimitive,
    shadow: &BoxShadow,
    kind: ShadowKind,
    scale: f32,
) -> Result<ShadowGeometry, Skip> {
    let shadow = shadow.effective();
    let alpha = shadow.color.a;
    if alpha.is_nan() || alpha <= 0.0 {
        return Err(Skip::Transparent);
    }
    // `f32::min` với +∞ (σ dp × scale tràn) cho cận.
    let sigma = (shadow.sigma * scale).min(PARAM_CLAMP_PX as f32);
    let sharp = sigma < SIGMA_IDENTITY_PX;
    if sharp && shadow.offset.x == 0.0 && shadow.offset.y == 0.0 && shadow.spread <= 0.0 {
        return Err(Skip::Identity);
    }
    let shape = shape_px(rect, scale);
    let shape_radius = rect.effective_corner_radius() * scale;
    let border = match kind {
        ShadowKind::Outer => 0.0,
        ShadowKind::Inner => rect.effective_border_width() * scale,
    };
    if !border.is_finite() {
        return Err(Skip::OutOfDomain);
    }
    let [x, y, w, h, r] = shape_units(shape, shape_radius).ok_or(Skip::OutOfDomain)?;
    let k = f64::from(scale);
    let param = |v: f32| units((f64::from(v) * k).clamp(-PARAM_CLAMP_PX, PARAM_CLAMP_PX));
    let (dx, dy) = (param(shadow.offset.x), param(shadow.offset.y));
    let grow = match kind {
        ShadowKind::Outer => param(shadow.spread),
        ShadowKind::Inner => -param(shadow.spread),
    };
    let (tx, tw) = grown(x, w, dx, grow);
    let (ty, th) = grown(y, h, dy, grow);
    let (target, target_radius) = if tw > 0 && th > 0 {
        let rho2 = (2 * (r + grow)).max(0).min(tw.min(th));
        ([px(tx), px(ty), px(tw), px(th)], 0.5 * px(rho2))
    } else if kind == ShadowKind::Outer {
        return Err(Skip::Empty);
    } else {
        ([0.0; 4], 0.0)
    };
    let [cr, cg, cb, ca] = linear_rgba(shadow.color);
    Ok(ShadowGeometry {
        kind,
        shape,
        shape_radius,
        border,
        target,
        target_radius,
        sigma: if sharp { 0.0 } else { sigma },
        color: [cr * ca, cg * ca, cb * ca, ca],
    })
}

/// `x, y, w, h, r` (đơn vị lưới) của hình `shape` (pixel vật lý) bán kính `radius`, hoặc `None` nếu hình ngoài
/// miền (bước 2 của [`plan_shadow`]).
fn shape_units(shape: [f32; 4], radius: f32) -> Option<[i64; 5]> {
    let [x, y, w, h] = shape.map(f64::from);
    let r = f64::from(radius);
    // Trước khi lượng tử: hữu hạn, cỡ trong miền, và đủ nhỏ để phép đổi chính xác (NaN và ±∞ không qua phép so
    // sánh). `r <= min(w, h) / 2` sẵn có (bán kính đã kẹp), kiểm lại chỉ để lượng tử chắc chắn chính xác.
    let within = |v: f64, bound: f64| v.abs() <= bound;
    let edge = SHAPE_DOMAIN_PX;
    if !(within(x, edge)
        && within(y, edge)
        && within(w, edge)
        && within(h, edge)
        && within(r, edge))
    {
        return None;
    }
    let [x, y, w, h, r] = [x, y, w, h, r].map(units);
    let bound = units(edge);
    ((x + w).abs() <= bound && (y + h).abs() <= bound).then_some([x, y, w, h, r])
}

/// Gốc và cỡ (đơn vị lưới) của đoạn `[x, x + w]` dịch `d`, nới `grow` mỗi phía (co khi âm).
fn grown(x: i64, w: i64, d: i64, grow: i64) -> (i64, i64) {
    (x + d - grow, w + 2 * grow)
}

/// Số nguyên gần nhất của `v · 2^32` (đơn vị lưới `2^-32` px; nửa làm tròn ra xa 0). Chính xác khi
/// `|v| <= 2^20` (`v · 2^32 <= 2^52`; [`plan_shadow`] chỉ gọi với `|v| <= 2^15`).
fn units(v: f64) -> i64 {
    (v * UNITS_PER_PX).round() as i64
}

/// `f32` gần nhất của `u · 2^-32` px.
fn px(u: i64) -> f32 {
    u as f32 / UNITS_PER_PX as f32
}

/// Tầm (px) của Gaussian quanh hình bóng: 0 cho bóng sắc, `⌈3σ⌉` cho bóng mờ.
pub(super) fn reach_px(sigma: f32) -> f32 {
    if sigma == 0.0 {
        0.0
    } else {
        (REACH_SIGMAS * sigma).ceil()
    }
}

/// Biên của một hình cùng chuỗi hiệu ứng của nó (ADR 0019 QĐ-12, phần bóng): nguồn DUY NHẤT của quad bóng,
/// culling và biên damage. Quad `[x, y, rộng, cao]` pixel vật lý, chưa cắt clip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct EffectBounds {
    /// Quad mà GPU rasterize cho hình (nới `RECT_AA_PX`, như `damage::rect_raster_quad`); cũng là quad của
    /// bóng trong (bóng trong có lề 0).
    pub(super) shape: [f32; 4],
    /// Quad của bóng ngoài: hình bóng nới `reach(σ) + RECT_AA_PX` mỗi phía.
    pub(super) outer: Option<[f32; 4]>,
}

impl EffectBounds {
    /// Biên damage của lệnh: hợp quad hình và quad bóng ngoài, mỗi quad làm tròn ra pixel và cắt `clip`
    /// (cùng phép `damage::quad_box` của hình không bóng).
    pub(super) fn paint(&self, clip: PixelBox) -> Option<PixelBox> {
        let shape = crate::damage::quad_box(self.shape, clip);
        union_opt(
            shape,
            self.outer.and_then(|q| crate::damage::quad_box(q, clip)),
        )
    }
}

/// Biên của `rect` (pixel vật lý ở `scale`) với bóng ngoài `outer` (đã quy bằng [`plan_shadow`]; `None` nếu
/// không có hoặc bị bỏ).
pub(super) fn effect_chain_bounds(
    rect: &RectPrimitive,
    scale: f32,
    outer: Option<&ShadowGeometry>,
) -> EffectBounds {
    let shape = crate::damage::rect_raster_quad(shape_px(rect, scale));
    let outer = outer.map(|g| {
        let pad = reach_px(g.sigma) + RECT_AA_PX;
        let [x, y, w, h] = g.target;
        [x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad]
    });
    EffectBounds { shape, outer }
}

/// Quad `[x, y, rộng, cao]` cắt theo `clip` (đã nằm trong đích), dạng `[x0, y0, x1, y1]` cho instance;
/// `None` nếu rỗng hoặc không hữu hạn (bóng không phát quad: không instance, không đếm).
pub(super) fn clip_quad(quad: [f32; 4], clip: PixelRect) -> Option<[f32; 4]> {
    let [x, y, w, h] = quad;
    if !(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite()) || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let b = clip.pixel_box();
    // Ép kiểu bão hoà; cạnh của clip nằm trong đích (`<= 2^32`), biểu diễn chính xác trong `f64`.
    let x0 = (x.floor() as i64).max(b.x0);
    let y0 = (y.floor() as i64).max(b.y0);
    let x1 = ((x + w).ceil() as i64).min(b.x1);
    let y1 = ((y + h).ceil() as i64).min(b.y1);
    (x0 < x1 && y0 < y1).then_some([x0 as f32, y0 as f32, x1 as f32, y1 as f32])
}

/// Instance (24 `f32`, 96 B) của bóng `g` với quad `[x0, y0, x1, y1]` (đã cắt clip) trên đích `target`:
/// `loc0` hình `S`; `loc1` hình bóng/lỗ; `loc2` màu premultiplied; `loc3` (bán kính `S`, bán kính bóng/lỗ,
/// σ px (0 ⇒ sắc), viền px); `loc4` quad; `loc5` (rộng đích, cao đích, loại: 0 ngoài / 1 trong, 0).
pub(super) fn shadow_instance(
    g: &ShadowGeometry,
    quad: [f32; 4],
    target: (u32, u32),
) -> [f32; SHADOW_FLOATS] {
    let kind = match g.kind {
        ShadowKind::Outer => 0.0,
        ShadowKind::Inner => 1.0,
    };
    let mut out = [0.0; SHADOW_FLOATS];
    out[0..4].copy_from_slice(&g.shape);
    out[4..8].copy_from_slice(&g.target);
    out[8..12].copy_from_slice(&g.color);
    out[12..16].copy_from_slice(&[g.shape_radius, g.target_radius, g.sigma, g.border]);
    out[16..20].copy_from_slice(&quad);
    out[20..24].copy_from_slice(&[target.0 as f32, target.1 as f32, kind, 0.0]);
    out
}

/// Trạng thái bóng của một bộ vẽ: pipeline theo số mẫu (mỗi biến thể tạo lười ở pass đầu tiên có bóng với số
/// mẫu đó, WP-MSAA 3.8) và số bóng bỏ vì ngân sách (cộng dồn, góp vào `Gpu::drop_mark`: lùi phụ thuộc trạng thái
/// ngoài list).
pub(super) struct ShadowState {
    format: wgpu::TextureFormat,
    pipelines: super::pipeline::PerSamples<wgpu::RenderPipeline>,
    budget_fallbacks: u64,
}

impl ShadowState {
    pub(super) fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            pipelines: super::pipeline::PerSamples::default(),
            budget_fallbacks: 0,
        }
    }

    /// Tạo biến thể `samples` mẫu của pipeline nếu chưa có (lỗi validation rơi vào error scope của khung như mọi
    /// tài nguyên).
    pub(super) fn ensure_pipeline(&mut self, device: &wgpu::Device, samples: u32) {
        let format = self.format;
        self.pipelines.ensure(samples, |samples| {
            super::pipeline::create_shadow_pipeline(device, format, samples)
        });
    }

    /// Biến thể `samples` mẫu của pipeline, nếu đã tạo.
    pub(super) fn pipeline(&self, samples: u32) -> Option<&wgpu::RenderPipeline> {
        self.pipelines.get(samples)
    }

    /// Đếm `count` bóng bỏ vì ngân sách.
    pub(super) fn record_budget_fallback(&mut self, count: u64) {
        self.budget_fallbacks += count;
    }

    /// Số bóng bỏ vì ngân sách (cộng dồn).
    pub(super) fn budget_fallbacks(&self) -> u64 {
        self.budget_fallbacks
    }

    /// Chụp trước lần dựng đầu của một lớp cần target (WP-LAYER 3.6 (iv), (v); bảng phân loại ở
    /// `gpu/context/replay.rs`). Destructure đầy đủ: thêm trường mà không xếp loại (khôi phục hay giữ) là lỗi biên dịch.
    pub(super) fn replay_mark(&self) -> ShadowMark {
        let Self {
            // Khôi phục: bóng bỏ vì ngân sách (góp `drop_mark`).
            budget_fallbacks,
            // Giữ: định dạng và pipeline tạo lười.
            format: _,
            pipelines: _,
        } = self;
        ShadowMark {
            budget_fallbacks: *budget_fallbacks,
        }
    }

    /// Trước một lần phát lại: phần khôi phục về `mark`.
    pub(super) fn begin_replay(&mut self, mark: &ShadowMark) {
        let ShadowMark { budget_fallbacks } = *mark;
        self.budget_fallbacks = budget_fallbacks;
    }
}

/// Phần của [`ShadowState`] mà lần phát lại nội dung lớp trả về mốc trước lần dựng đầu (WP-LAYER 3.6 (iv), (v)).
#[derive(Debug, Clone, Copy)]
pub(super) struct ShadowMark {
    budget_fallbacks: u64,
}
