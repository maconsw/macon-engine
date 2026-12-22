# WP-SHADOW: bóng ngoài và bóng trong giải tích cho hình chữ nhật bo góc (kế hoạch, BƯỚC 0)

ADR 0019 (QĐ-1, QĐ-2, QĐ-8 hàng bóng, QĐ-9, QĐ-10, QĐ-12, 4.1, 4.2, mục 6, 7, 8 X1/X3/X4/X11/X14, 8.1 ĐO-RAM,
mục 9 "Làn mã", mục 10 Q3/Q14/Q20), ADR 0018 QĐ-7, ADR 0015 QĐ-6/QĐ-8; `ENGINE-FX-PLAN.md` mục 4.1 (WP-SHADOW,
CPU-REF-SHADOW), mục 5 (M-V1), mục 6; `changes/WP-GRAD.md` (làm mẫu), `changes/CPU-REF-SHADOW.md` (tham chiếu CPU đã
merge), `docs/research/odo-ram-before.md`. Mốc: `origin/main` `64be8e5` (đã có WP-GRAD a và b). Nhánh `feat/wp-shadow`.

**Trạng thái hiện tại (2026-12-22): SHADOW-a đã merge (PR #132), SHADOW-b đã merge (PR #133).** Ghi chép ngày
2026-12-15 và 16: **SHADOW-a ĐÃ CÀI** trên nhánh `feat/wp-shadow` (PR #132): kiểu, bộ vẽ, shader, golden
GPU và bộ đếm; kết quả đo ở mục 10, sửa sau Codex shadow-r1 ở mục 10.9, r2 ở 10.10, miền số thiết kế lại sau r3 ở
10.11 (thay 10.10 mục 1), thu hẹp miền theo ngân sách mã hoá `f32` sau r4 ở 10.12 (thay các cận của 10.11).
**SHADOW-b ĐÃ LÀM (2026-12-16)** trên nhánh `feat/wp-shadow-b`: ngẫu nhiên GPU 2.000 ca (có 1/4 hình gradient), 23
đột biến, ABBA, chế độ `shadow` của `frame_report`, ảnh M-V1 (chờ chủ dự án xem); kết quả và "chưa kiểm" ở mục 11,
sửa sau Codex shadowb-r1 ở 11.8.

*Trạng thái lịch sử của bản kế hoạch (mục 0 đến 9, giữ nguyên để đối chiếu):* "KẾ HOẠCH, chờ PM duyệt. Chưa có mã."
Người viết kế hoạch không chạy cargo, GPU hay test nào để soạn mục 0 đến 9; mọi `size_of`, byte, sai số và ms ở đó là số
**tính** hoặc **ước lượng**, ghi rõ chỗ nào. Số đo thật ở mục 10.

## 0. Quyết định đã có, không đổi trong WP này

- QĐ-2: `RectPrimitive` mang **tối đa một** bóng ngoài (`shadow`) và **một** bóng trong (`inner_shadow`) (Q14), cùng
  kiểu `BoxShadow` cho cả hai (ADR không có kiểu `InnerShadow` riêng; yêu cầu giao việc nhắc "BoxShadow/InnerShadow",
  kế hoạch này theo ADR). Tính giải tích trong shader, không texture, không `Layer`, không target trung gian.
- QĐ-1: dp, σ (dp), `σ_px = σ_dp × scale`, không làm tròn; σ kẹp `[0, MAX_EFFECT_SIGMA_DP]` (64 dp, đề xuất), NaN ⇒ 0;
  `BoxShadow` không chịu `MAX_BLUR_SIGMA_PX`. CSS: `css(.., blur, ..)` có `σ = blur / 2`.
- 4.2: ba điều kiện **bỏ** bóng (không vẽ, không đếm `shadows`, không đếm `effects_skipped`); ngoài ba điều kiện đó bóng
  được vẽ và đếm, kể cả σ = 0.
- QĐ-8: phương án lùi "không bóng; hình vẫn vẽ" khi ngân sách instance không đủ cho quad bóng; đếm `effects_skipped`
  (bộ đếm đã có từ WP-GRAD). QĐ-9: không lỗi dựng, không lỗi khung mới; kẹp. Lùi không cộng `over_budget`, offscreen
  `Ok` (M-7).
- QĐ-12: lề bóng ngoài `e = s + reach(σ)`, `reach = ⌈3 σ_px⌉` cho bóng giải tích; bóng trong lề 0; một hàm
  `effect_chain_bounds` là nguồn duy nhất của biên (quad bóng, damage, culling).
- Chủ dự án: WebGPU **Core**, chưa Compatibility. Bóng **không cần** storage buffer (mọi dữ liệu nằm trong instance,
  mục 2.5), nên không có nhánh lùi "device không hỗ trợ". Không thêm trường công khai hay lỗi mới ngoài ADR.
- Bài học WP-GRAD áp dụng: (a) không varying nội suy toạ độ, tính vị trí cục bộ từ `in.position.xy`; (b) `Primitive`
  ≤ 112 B, đo trước khi chọn; (c) mô hình f64 + mô hình f32 đúng thuật toán shader, ngẫu nhiên GPU ≥ 2.000 ca, đột biến
  ≥ 12 có kit trong repo; (d) bộ đếm tất định; (e) test độc lập adapter, WARP chỉ CI Windows xác nhận; (f) đường không
  bóng: ABBA ≥ 24 vòng + ảnh y hệt từng byte; (g) số ms lavapipe chỉ là đúng/sai + bộ đếm; (h) **không sửa `rect.wgsl`**
  hay pipeline màu đặc.

## 1. Mâu thuẫn và chỗ ADR không nói (nêu, không chặn)

| # | Chỗ | Vấn đề | Đề xuất trong kế hoạch này |
|---|---|---|---|
| S-1 | ADR 4.2 (`pub shadow: Option<BoxShadow>`, `pub inner_shadow: Option<BoxShadow>`), G-17 của WP-GRAD | Inline hai trường (tính: `BoxShadow` 32 B, `Option<BoxShadow>` 36 B vì `f32` không có ngách) đưa `RectPrimitive` từ 72 B (đo) lên khoảng 144 B > 112 ⇒ `Primitive` phình (tính, chưa đo). | Bọc bằng `Arc`, chọn biến thể theo số đo và quy tắc ở 2.2 (mặc định: hai trường `Option<Arc<BoxShadow>>`, giữ tên trường của ADR). |
| S-2 | ADR 4.2: `pub const fn with_shadow`, `pub const fn with_inner_shadow` | Bọc `Arc` thì không `const` được (`Arc::new` không `const`). Inline thì được nhưng S-1 loại inline. | `with_shadow`/`with_inner_shadow` là `fn` thường (`#[must_use]`). Chữ ký ADR là đề xuất, chưa freeze; ghi ở rustdoc và RELEASE_NOTES. PM xác nhận. |
| S-3 | ADR mục 6 dòng "Dung sai golden (kế hoạch, chờ Q3, Q4) … rect bo góc ≤ 6/255"; `ENGINE-FX-PLAN` 4.1 "(đề xuất … chủ dự án duyệt mức này, D-3)" | **D-3 ĐÃ được duyệt:** D-3 thành Q3 của ADR 0019 (mục 10), cột Trạng thái "Chủ dự án chấp nhận 2026-12-14". Chữ "chờ Q3, Q4" ở mục 6 và chữ "đề xuất" ở kế hoạch là văn bản cũ chưa cập nhật. Nhưng đoạn "Chấp nhận" của mục 10 ghi "các tham số số trong khuyến nghị (`MAX_*`, dung sai, ngân sách) vẫn là đề xuất chưa đo, chốt bằng số đo ở WP tương ứng". | Cách đọc: **mức 6/255 cho rect bo góc đã được chấp nhận làm trần** (Q3); WP-SHADOW đo và báo lệch thật, không nới quá 6/255, và PM/chủ dự án chốt số cuối (có thể hạ) trên số đo. PM xác nhận cách đọc này. Không sửa ADR. |
| S-4 | QĐ-2 "Bóng trong … vẽ trên nền, **dưới viền**" | Pipeline màu đặc vẽ nền và viền trong một lượt (`mix(border, fill, inner_cover)` ở alpha thẳng); "dưới viền" đúng chữ cần tách hình thành nền / bóng trong / vòng viền, tức đổi cách vẽ hình có viền (ảnh của dải viền-nền đổi so với hình không bóng) hoặc sửa `rect.wgsl` (bị cấm, bài học h). | **Đề xuất (a):** vẽ hình như hôm nay rồi vẽ bóng trong **cắt theo vùng trong viền** (`inner_cover` của `rect.wgsl`; không viền thì là độ phủ của hình). Viền đục ⇒ trùng "dưới viền" (trừ dải khử răng cưa 1 px); viền trong suốt một phần ⇒ bóng không lộ qua viền (giống CSS: bóng `inset` chỉ vẽ trong padding box). Hình lỗ vẫn tính theo hình ngoài (border box) như ADR và CPU-REF. **(b)** tách ba lượt đúng chữ ADR (đắt hơn, đổi ảnh dải viền). PM chọn. |
| S-5 | QĐ-1: `SIGMA_IDENTITY_PX` "đề xuất 0,25 px, chốt ở WP-BLUR bằng golden" | WP-SHADOW đi trước WP-BLUR nhưng cần ngưỡng này ngay (điều kiện bỏ 3 của 4.2, đường bóng sắc). Thêm: ở ngưỡng, ảnh **nhảy**: dưới ngưỡng là mặt nạ khử răng cưa hộp 1 px (`clamp(0,5 − d)`), trên ngưỡng là Gaussian của mặt nạ liên tục (định nghĩa của CPU-REF). Tính tay ở mép: `d = 0,25` px cho 0,75 so với `Φ(1) = 0,841`, lệch khoảng 0,09 (≈ 23/255) ở pixel mép khi σ đi qua 0,25 px. | Thêm hằng **nội bộ** `SIGMA_IDENTITY_PX = 0,25` ở một chỗ (WP-BLUR dùng lại, đổi số thì đổi một chỗ). Giữ bước nhảy (đúng ADR và CPU-REF), đo và báo lệch thật ở test, ghi rustdoc. PM xác nhận. |
| S-6 | QĐ-2 bán kính bóng `max(0, r + spread)` | CSS dùng công thức khác khi `r < |spread|` (CPU-REF mục 3 ý 1: rect sắc có `spread > 0` thì ADR cho góc bo bán kính `spread`, CSS giữ góc sắc). | Theo ADR (CPU-REF cũng theo ADR). Ghi rustdoc. M-V1 có thể đặt cạnh ảnh trình duyệt (tuỳ chọn của kế hoạch). |
| S-7 | QĐ-9 bảng 1 "kẹp, NaN ⇒ trung tính" | ADR không nói giá trị kẹp của `offset`, `spread` không hữu hạn (±∞), và không nói kẹp màu. | `offset`, `spread`: không hữu hạn ⇒ 0; hữu hạn giữ nguyên (quad cắt theo clip trên CPU nên số lớn vô hại). σ: theo QĐ-1. Màu: như `fill` hôm nay (không thêm kẹp); alpha NaN coi như 0 ⇒ bỏ bóng (điều kiện 1). Kẹp ở hàm dựng **và** lúc vẽ (trường công khai). |
| S-8 | QĐ-10 `FrameStats::shadows`; mục 9 "mỗi WP thêm đúng phần nó dùng" | WP-GRAD chỉ thêm `effects_skipped` (G-4). `shadows` có trong ADR (Q20 đã chấp nhận). | Thêm **đúng** `FrameStats::shadows: u32` (bóng đã vẽ trong lần thử, ngoài + trong). Không thêm trường `Diagnostics` nào; không `effects_degraded` (bóng không có bậc hạ). PM xác nhận. |
| S-9 | QĐ-8 | ADR không nói thứ tự lùi khi một hình có **cả** gradient và bóng mà ngân sách không đủ. | Thang (2.7): đủ cả ⇒ vẽ cả; không đủ ⇒ bỏ **mọi** bóng của hình trước (mỗi bóng +1 `effects_skipped`), rồi xét paint như WP-GRAD; quad không vừa ⇒ bỏ hình như hôm nay (không đếm `effects_skipped`). PM xác nhận. |
| S-10 | QĐ-12 (4) culling | ADR nói "bóng không quad" khi ngoài clip, không nói bộ đếm. | Bóng có quad ∩ clip ∩ đích rỗng: không instance, không đếm `shadows`, không đếm `effects_skipped` (không phải lùi). |
| S-11 | Kế hoạch 4.1: tham chiếu "lưới 4×4 mẫu con" | CPU-REF-SHADOW đã merge dùng lưới mịn thích ứng bước `h = 1/⌈8/σ⌉` (≤ σ/8), đã review và đo (lệch erf ≤ 0,21/255 với rect sắc). | Dùng CPU-REF như đã merge; không viết lại theo 4×4. |
| S-12 | Kế hoạch 4.1: golden σ ∈ {0,5; 4; 16; 48} dp, 4 scale | CPU-REF có trần công việc `2^26` mỗi lần chập: σ = 48 dp ở scale 1 với ảnh đủ biên 3σ (khoảng 424 × 414 px, nhân ±4σ) cần khoảng 2,7·10⁸ đơn vị (tính) ⇒ `TooLarge`. | Rect **sắc**: tham chiếu là lời giải đóng erf của CPU-REF (không chịu trần). Rect **bo góc** σ lớn: tham chiếu là mô hình bán giải tích f64 với N dày (2.4, N = 4.096), **sau khi** mô hình đó khớp CPU-REF ≤ 1/255 trên mọi ca CPU-REF chạy được (4.1). PM chọn: cách này, hay nâng trần của module test CPU-REF (test chậm thêm). |
| S-13 | QĐ-12 "một hàm `effect_chain_bounds`" | Chưa có trên `main`; WP-SHADOW là người dùng đầu tiên. | WP-SHADOW tạo hàm `pub(crate)` với các bước bóng ngoài/bóng trong (X14 phần bóng); các bước lớp/blur để WP sau. Damage, culling và quad bóng đều gọi nó. |
| S-14 | ADR 7 bước 3 "WP-SHADOW thêm `shadow`/`inner_shadow` (cộng thêm, `BoxShadow` là `Copy`)" | Đúng với mọi biến thể của 2.2: thêm trường vào struct `#[non_exhaustive]` không phá mã dựng/khớp mẫu ngoài crate. Khác duy nhất thấy được: `Debug` của `RectPrimitive` in thêm trường (bản dump golden dựa trên `Debug`, nếu có ở macon-ui, sẽ đổi chữ). | Không phá API. macon-ui (ngoài repo) không cần sửa để biên dịch; theo dõi ở macon-ui #47 (mục 3). |
| S-15 | ADR mục 6 "+1 instance/bóng" | ADR không nói cỡ instance. Bóng cần hình, hình bóng, bán kính, σ, màu, quad, cỡ đích: 96 B (2.5), không phải 64 B của hình. | 96 B mỗi bóng (6 × `vec4<f32>`); đo bằng `FrameStats::instance_bytes` (tất định). Một buffer instance bóng mỗi lớp có bóng (`buffers_created` +1). |

## 2. Thiết kế

### 2.1 API công khai (theo ADR 4.1, 4.2; khác ở kiểu trường: S-1, S-2)

```rust
// graphics/effect.rs (mới; `pub mod effect;` trong graphics/mod.rs)
/// σ tối đa (dp) của mọi hiệu ứng; đề xuất, chốt bằng số đo (Q17).
pub const MAX_EFFECT_SIGMA_DP: f32 = 64.0;

#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct BoxShadow {
    pub offset: Point,   // vectơ dịch (dx, dy), dp
    pub sigma: f32,      // dp, kẹp [0, MAX_EFFECT_SIGMA_DP], NaN ⇒ 0
    pub spread: f32,     // dp, âm được
    pub color: Color,    // sRGB, alpha thẳng
}
impl BoxShadow {
    pub fn new(offset: Point, sigma: f32, color: Color) -> Self;                       // spread 0
    pub fn css(offset_x: f32, offset_y: f32, blur: f32, spread: f32, color: Color) -> Self; // σ = blur / 2
    #[must_use] pub fn with_spread(self, spread: f32) -> Self;
}

// display_list.rs (mặc định của 2.2: biến thể V-C)
pub struct RectPrimitive {
    pub rect: Rect, pub fill: Color, pub corner_radius: f32, pub border: Option<Border>,
    pub paint: Option<Arc<Paint>>,
    pub shadow: Option<Arc<BoxShadow>>,        // bóng ngoài (CSS box-shadow)
    pub inner_shadow: Option<Arc<BoxShadow>>,  // bóng trong (CSS inset)
}
impl RectPrimitive {
    #[must_use] pub fn with_shadow(self, shadow: BoxShadow) -> Self;        // không `const` (S-2)
    #[must_use] pub fn with_inner_shadow(self, shadow: BoxShadow) -> Self;
}
```

- Không thêm hằng công khai nào khác (`MAX_EFFECTS_PER_LAYER`, `MAX_BACKDROPS`… để WP của chúng; mục 9 ADR). Không thêm
  `Effect`, `Layer`, `Error::InvalidEffect` (WP-SHADOW không có lỗi dựng). Kẹp lúc vẽ dùng hàm `pub(crate)`, không thêm
  `effective_*` công khai cho `BoxShadow` (ngoài ADR).
- `new`, `rounded`, `bordered` giữ `const fn` (WP-GRAD đã kiểm `const fn` vẫn biên dịch khi có trường `Arc` không bị huỷ
  trong hàm; cần kiểm lại với hai trường mới).
- `Arc<BoxShadow>` so bằng **giá trị** (`BoxShadow` không `Eq` nên `Arc` không có lối tắt con trỏ), nên damage
  (`loose_eq`, `DisplayList ==`) thấy mọi đổi tham số bóng, như `paint` (WP-GRAD mục 11).

### 2.2 Cách `RectPrimitive` mang bóng: ĐO-RAM và quy tắc tự chọn

Số **tính** (chưa đo; căn 8, `Option<BoxShadow>` 36 B; `RectPrimitive` đo được 72 B = 68 B dữ liệu + đệm):

| Biến thể | Trường | `RectPrimitive` (tính) | `Primitive` (dự kiến) | Cấp phát khi dựng hình có cả hai bóng | Ghi chú |
|---|---|---|---|---|---|
| V-A | `shadow`, `inner_shadow: Option<BoxShadow>` inline (đúng chữ ADR) | ≈ 144 | ≥ 144 | 0 | `const fn` được |
| V-B | `shadows: Option<Arc<RectShadows>>` (`RectShadows { outer, inner }`, `Arc::make_mut` nên tối đa 1 cấp phát) | ≈ 80 | 112 | 1 (88 B) | **kiểu công khai mới `RectShadows` và tên trường ngoài ADR** |
| V-C | `shadow`, `inner_shadow: Option<Arc<BoxShadow>>` | ≈ 88 | 112 | 2 (2 × 48 B); 1 khi chỉ một bóng | tên trường như ADR, kiểu bọc như `paint` |
| V-D (chỉ để tham khảo) | `effects: Option<Arc<RectEffects>>` gộp paint + hai bóng (gợi ý trong giao việc) | ≈ 72 | 112 | 1 | **phá lần hai trường `paint` vừa công khai ở WP-GRAD**; không đề xuất |

**Đo** (bước đầu tiên của SHADOW-a, trước khi đổi `RectPrimitive`): snippet ĐO-RAM nguyên văn của
`docs/research/odo-ram-before.md` trong tệp tạm `tests/<tên>.rs` (xoá trước commit), thêm vào `sz!` các kiểu bọc
(`BoxShadow`, `Option<BoxShadow>`, `Option<Arc<BoxShadow>>`, kiểu `RectShadows` tạm), chạy trên home1 qua
`remote-check.sh` cho từng biến thể V-A, V-B, V-C, V-D bằng cách đổi đúng dòng khai báo trường (như WP-GRAD). Ghi
`size_of::<RectPrimitive>()`, `size_of::<Primitive>()`, `size_of::<Option<Primitive>>()`, RAM 10.000/100.000 hình, và cảnh
"một nửa hình có bóng" (bóng dùng chung `Arc` qua `clone`, heap đếm theo `Arc` duy nhất) vào cột "Sau WP-SHADOW" của
`odo-ram-before.md`.

**Quy tắc tự chọn** (để khỏi thêm một lượt dừng; thứ tự ưu tiên: đúng API của ADR, rồi ít cấp phát):
1. V-A có `size_of::<Primitive>() <= 112` ⇒ làm V-A (đúng chữ ADR, cả `const fn`). Dự kiến KHÔNG thoả.
2. Ngược lại, V-C có `size_of::<Primitive>() <= 112` ⇒ làm V-C (tên trường như ADR, không kiểu công khai mới).
3. Ngược lại ⇒ **DỪNG**, báo số của cả bốn biến thể cho PM/chủ dự án (V-B cần duyệt vì thêm kiểu công khai ngoài ADR).

V-B rẻ hơn V-C một cấp phát khi hình có cả hai bóng (hiếm: bóng trong ít dùng hơn), nhưng thêm kiểu và tên trường ngoài
ADR; giao việc cấm thêm trường công khai ngoài ADR, nên V-B chỉ làm nếu PM chọn (điểm quyết P-1).

### 2.3 Ngữ nghĩa (CSS; mọi độ dài đổi sang pixel vật lý trên CPU, một chỗ)

Ký hiệu: hình `S` = `rect × scale`, bán kính `r` = `effective_corner_radius() × scale` (đã kẹp `[0, min(w, h)/2]`);
bóng đã kẹp (S-7): `d = offset × scale`, `σ = sigma × scale`, `s = spread × scale`, màu `c` đổi sang tuyến tính
premultiplied `(lin(r)·a, lin(g)·a, lin(b)·a, a)` (ADR 0015 QĐ-8, như `linear_rgba`).

- **Bóng ngoài:** hình bóng `T` = `S` dịch `d`, nới `s` mỗi cạnh, bán kính `max(0, r + s)`. Giá trị
  `out(p) = c · B_T(p) · (1 − M_S(p))`, với `B_T` là Gaussian σ của mặt nạ liên tục của `T` (σ ≥ ngưỡng) hoặc mặt nạ khử
  răng cưa `clamp(0,5 − sdf_T(p))` (σ dưới ngưỡng, S-5), `M_S(p) = clamp(0,5 − sdf_S(p))` là độ phủ của hình (cùng công
  thức `outer_cover` của `rect.wgsl`). Cắt bằng `(1 − M_S)` là lựa chọn của CPU-REF ở dải khử răng cưa (ADR chỉ nói "cắt
  trong vùng hình"); kế hoạch theo CPU-REF.
- **Bóng trong:** lỗ `H` = `S` co `s` mỗi cạnh, bán kính `max(0, r − s)`, dịch `d`. Giá trị
  `in(p) = c · K(p) · (1 − B_H(p))`, `K` là vùng cắt theo S-4: (a) `K = inner_cover` của `rect.wgsl` khi có viền, `M_S`
  khi không viền. Lỗ rỗng (`w` hoặc `h` ≤ 0) ⇒ `B_H = 0`, tức `c · K` (CPU-REF).
- `r + s ≤ min(w + 2s, h + 2s)/2` và `r − s ≤ min(w − 2s, h − 2s)/2` luôn đúng khi `r ≤ min(w, h)/2`, nên bán kính của
  `T`, `H` không cần kẹp thêm; vẫn kẹp `[0, nửa cạnh ngắn]` khi mã hoá để chặn sai số làm tròn `f32`.
- **Bỏ bóng** (4.2, trên tham số đã kẹp, CPU lúc lập kế hoạch): (1) alpha của màu = 0 (NaN ⇒ 0); (2) bóng ngoài: `T`
  rộng hoặc cao `<= 0`; (3) `σ_px < SIGMA_IDENTITY_PX` và `offset == 0` (dp, `-0 == 0`) và `spread <= 0`. Còn lại: vẽ,
  đếm `shadows`.

### 2.4 Thuật toán giải tích

Toạ độ cục bộ `(x, y)` = tâm pixel trừ tâm của `T` (hoặc `H`); nửa cạnh `a`, `b`; bán kính `ρ ∈ [0, min(a, b)]`;
`Φ(t) = ½(1 + erf(t/√2))`. Bề rộng nửa hàng của hình tại tung độ `t`: `w(t) = a` khi `|t| ≤ b − ρ`;
`w(t) = a − ρ + √(ρ² − (|t| − (b − ρ))²)` khi `b − ρ < |t| ≤ b`; 0 khi `|t| > b`. Gaussian tách được nên, chính xác:

`B(x, y) = ∫ (1/σ) φ((y − t)/σ) · [Φ((x + w(t))/σ) − Φ((x − w(t))/σ)] dt`

**Tách ba phần:**
1. **Dải thẳng** `|t| ≤ b − ρ`: `w = a` hằng ⇒ lời giải đóng
   `[Φ((y + b − ρ)/σ) − Φ((y − b + ρ)/σ)] · [Φ((x + a)/σ) − Φ((x − a)/σ)]`. Với `ρ = 0` đây là **toàn bộ** `B` (rect sắc
   chính xác trừ sai số của `erf` và `f32`).
2. **Dải góc trên** `t ∈ [b − ρ, b]` và **dưới** (đối xứng `y → −y`): tích phân số. Mỗi số hạng biên (`+w` trái, `−w`
   phải) xét **riêng** với cửa sổ 2D: chỉ phần cung tròn có `|t − y| ≤ 4σ` **và** `|w(t) ∓ x| ≤ 4σ` cần tính số; ngoài
   cửa sổ x, `Φ((x ± w)/σ)` bão hoà 0 hoặc 1 nên khối lượng Gaussian của đoạn đó cộng **chính xác** bằng hiệu hai `Φ`;
   ngoài cửa sổ y bỏ (khối lượng ≤ `2Φ(−4)` ≈ 6,3·10⁻⁵, cùng cắt 4σ của CPU-REF).
3. **Cầu phương trong cửa sổ:** tham số hoá cung bằng nửa góc (hữu tỉ, không lượng giác):
   `u ∈ [0, 1]`, `t(u) = b − ρ + ρ·2u/(1 + u²)`, `w(u) = a − ρ + ρ·(1 − u²)/(1 + u²)` (đúng là cung tròn; `dθ/du ∈ [1, 2]`
   nên gần đều theo góc, không có kỳ dị căn của tham số theo `t` ở đỉnh cung). Cung tròn đơn điệu nên giao với hộp cửa
   sổ là **một** đoạn `[u₀, u₁]` (tính bằng `sqrt` và phép chia: `u = (1 − √(1 − v²))/v` với `v = (t − (b − ρ))/ρ`;
   `u = √((1 − q)/(1 + q))` với `q = (w − (a − ρ))/ρ`). Chia `[u₀, u₁]` thành `N` đoạn đều; mỗi đoạn `k` có trọng số
   **chính xác** `m_k = Φ((t(u_{k+1}) − y)/σ) − Φ((t(u_k) − y)/σ)` và giá trị hàng tại điểm giữa
   `Φ((x ± w(u_{k+½}))/σ)` ("cầu phương tích": đúng tuyệt đối khi hàng hằng trong đoạn).
4. **`erf`:** xấp xỉ hữu tỉ Abramowitz–Stegun 7.1.28, `erf(x) ≈ 1 − (1 + a₁x + … + a₆x⁶)^(−16)` với `x ≥ 0` (lẻ cho
   `x < 0`), sai số tuyệt đối ≤ 3·10⁻⁷, chỉ cộng/nhân/chia (lũy thừa 16 bằng bình phương liên tiếp). Không dùng `exp`,
   `sin`, `cos`, `asin` trong shader: WGSL chỉ hứa `sin`/`cos` sai số tuyệt đối 2⁻¹¹ trên `[−π, π]` (đủ làm lệch biên
   `ρ·2⁻¹¹` px), còn `+ − × ÷ sqrt` có cận ULP chặt.

**Miền hợp lệ:** `σ_px ≥ SIGMA_IDENTITY_PX` (0,25), `a, b > 0`, `ρ ∈ [0, min(a, b)]`, `|x|, |y|` trong đích (≤ 2¹⁶ px
sau khi quad bị cắt theo clip trên CPU). `σ_px < 0,25` ⇒ đường bóng sắc (mặt nạ SDF khử răng cưa, công thức của
`rect.wgsl`, toạ độ từ `in.position.xy`). σ rất lớn so với hình: mọi `Φ` có đối số nhỏ, không mất chính xác; quad lớn
(lề `⌈3σ⌉`) được cắt theo clip ∩ đích trên CPU. σ rất nhỏ so với `ρ`: cửa sổ 2D giữ đoạn cung cần tính trong hộp cạnh
8σ, nên độ dài cung tính số ≤ 16σ (đường cong đơn điệu trong hộp cạnh `L` dài ≤ `2L`), bất kể `ρ/σ`. Spread âm: `T` co,
rỗng thì bỏ (điều kiện 2); lỗ của bóng trong nới, không sao. Bán kính lớn hơn nửa cạnh: đã kẹp ở `effective_corner_radius`.

**Sai số lý thuyết (cận, chưa đo):**
- `erf`: mỗi `Φ` lệch ≤ 1,5·10⁻⁷; `B` dùng tối đa `4 + 4·(2N + 1)` hàm `Φ` (dải thẳng, bốn góc) ⇒ ≤ 1,1·10⁻⁵ với
  `N = 8` (≪ 1/255 = 3,9·10⁻³).
- Cắt cửa sổ 4σ: ≤ 6,3·10⁻⁵ mỗi dải.
- Cầu phương (cận bậc 1, thô): `∂Φ((x ± w)/σ)/∂w ≤ φ(0)/σ ≈ 0,4/σ`; trong đoạn `k` hàng lệch giá trị ở điểm giữa không
  quá `0,4·|Δw_k|/(2σ)`; tổng trọng số ≤ 1 ⇒ `|E| ≤ 0,2·max_k |Δw_k| / σ`. Cung trong cửa sổ dài ≤ 16σ, nên góc của nó
  ≤ 16σ/ρ, khoảng `u` ≤ 16σ/ρ (`dθ/du ≥ 1`), mỗi đoạn có góc ≤ 32σ/(ρN) (`dθ/du ≤ 2`) và `|Δw_k| ≤ 32σ/N` ⇒
  `|E| ≤ 6,4/N` mỗi số hạng biên. Cận này **quá thô để chứng minh 6/255** (`N = 8` cho 0,8); quy tắc điểm giữa triệt tiêu
  số hạng bậc 1 khi hàng trơn, nên sai số thật dự kiến cỡ `(Δ/σ)²`, nhỏ hơn nhiều, nhưng **chưa chứng minh**. Vì vậy `N` được **chọn bằng đo** (4.1): `N` nhỏ nhất (lũy thừa của 2, ≤ 16) để
  mô hình f64 của chính thuật toán này lệch CPU-REF ≤ 4/255 trên mọi ca của lưới tham số (chừa 2/255 cho `f32`, snap đỉnh,
  lượng tử 8 bit), với lưới phủ `ρ/σ ∈ [0, 512]`, σ ∈ [0,25; 256] px, vị trí quanh góc. Không `N ≤ 16` nào đạt ⇒ DỪNG,
  báo số; phương án dự phòng: `N` theo `ρ/σ` (nhánh có cận), hoặc xấp xỉ đóng kiểu Levien (rẻ hơn, sai số chưa biết).
- Rect sắc: chỉ sai số `erf` + `f32` + lượng tử ⇒ mục tiêu golden ≤ 3/255 (ADR); dự kiến ≤ 1/255.

**Chi phí mỗi fragment (ước lượng):** dải thẳng 4 `Φ`; mỗi góc mà cửa sổ chạm: `N + 1` `Φ` trọng số + `N` `Φ` hàng;
thường chỉ một góc (pixel gần góc đó), tối đa bốn khi hình nhỏ so với σ. Thoát sớm: bóng ngoài trả 0 khi `M_S = 1` (trong hình); dải góc
bỏ khi cửa sổ không giao dải.

### 2.5 Instance, quad, shader, pipeline

- **Instance** (96 B, 6 × `Float32x4`, buffer riêng mỗi lớp `shadow_bytes`, tạo lười): `loc0` hình `S` (x, y, w, h);
  `loc1` hình bóng `T` hoặc lỗ `H` (x, y, w, h); `loc2` màu tuyến tính premultiplied; `loc3` (bán kính `S`, bán kính
  `T`/`H`, `σ_px` (0 ⇒ đường sắc), độ dày viền px cho `K`); `loc4` quad (x₀, y₀, x₁, y₁: pixel box từ
  `effect_chain_bounds`, đã giao clip ∩ đích); `loc5` (rộng đích, cao đích, loại: 0 ngoài / 1 trong, 0). Quad lấy từ
  CPU để shader **không** tự tính lại lề (QĐ-12). Đổi dp → px đúng một chỗ (như `rect_instance`).
- **Shader** `gpu/shadow.wgsl`, module = `concat!(include_str!("rect.wgsl"), include_str!("shadow.wgsl"))` để dùng lại
  `rounded_box_distance`; entry `vs_shadow`/`fs_shadow`. `rect.wgsl` và pipeline màu đặc **không đổi một byte**.
- **Bài học WARP (a):** `ShadowOut` chỉ có `@builtin(position)` và các trường `@interpolate(flat)`; mọi toạ độ cục bộ
  tính trong fragment từ `in.position.xy` trừ tâm (cùng phép, cùng thứ tự với mô hình CPU). Giả định như `paint_rect.wgsl`:
  không `set_viewport`, 1 mẫu mỗi pixel; MSAA (WP sau) phải xem lại. Test văn bản không cần adapter (như
  `paint_fragment_reads_no_interpolated_varying`).
- **Pipeline** `shadow` (`BatchKind::Shadow`), không bind group, blend premultiplied `BLEND` của WP-ALPHA, tạo **lười** ở
  khung đầu có bóng (khung không bóng không tạo gì). Một pipeline cho cả bóng ngoài và trong (cờ `loc5.z`).
- **WebGPU Core (ADR 0018 QĐ-7):** 6 thuộc tính đỉnh (≤ 16), stride 96 (≤ 2.048), 5 biến liên giai đoạn (≤ 16), vòng lặp
  có cận hằng `N`, chỉ `+ − × ÷ sqrt abs min max clamp select`. Không storage buffer, không texture. Kiểm bằng naga lúc tạo
  pipeline (native) và job `wasm` (chỉ biên dịch Rust); **chưa chạy trên trình duyệt** (chờ E-W1).

### 2.6 Thứ tự vẽ, viền, alpha, clip, scale, batch

- Thứ tự cho một hình: **bóng ngoài → hình (màu đặc hoặc gradient) → bóng trong**, cùng scissor (clip của hình). Bóng
  ngoài vẽ ngay trước nền (QĐ-2); bóng trong vẽ trên nền, cắt theo `K` (S-4 a).
- **Batch:** bóng ngoài của hình `k+1` đứng ngay sau bóng trong của hình `k` (cùng loại `Shadow`) nên gộp được: dãy thẻ có
  bóng cho khoảng `2N + 1` lượt vẽ (bóng, hình, bóng, hình, …) thay `N` của hình trần. Đo ở cảnh 100 thẻ (mục 5). Phương
  án đã cân nhắc, không chọn ở bản đầu: pipeline "hình có bóng" vẽ bóng + hình + bóng trong một quad (1 lượt cho dãy thẻ,
  nhưng nhân đôi đường vẽ hình và không phủ hình gradient).
- **WP-ALPHA:** đầu ra premultiplied tuyến tính; blend, giá trị xoá, đổi ở biên offscreen không đổi. Test so trên nền đục
  (CPU-REF mục 3 ý 4); ca đích trong suốt so alpha và RGB với `a ≥ 0,25` (như WP-GRAD 2.5). *Đã cài sau Codex shadow-r2
  (mục 10.10 ý 3): `shadows_on_a_transparent_target_match_rgb_and_alpha`.*
- **Clip:** bóng bị cắt theo scissor của clip tổ tiên như mọi primitive (như CSS `overflow: hidden`); quad giao clip ∩
  đích trên CPU. Không có clip bo góc.
- **Scale/DPI:** mọi độ dài × scale trên CPU, không làm tròn; σ ở pixel = σ dp × scale (bóng to dần theo DPI như CSS).
  Viewport: toạ độ cục bộ của nội dung viewport, bóng vẽ vào texture viewport, bị cắt theo viewport.
- **Hình trong suốt chỉ mang bóng** (ADR 5.3): vẫn vẽ quad hình (alpha 0, không đổi pixel) như hôm nay; không tối ưu bỏ.

### 2.7 Tích hợp `draw.rs`: ngân sách, lùi, bộ đếm, damage

Cho `Primitive::Rect` có bóng (sau khi kẹp, sau điều kiện bỏ và culling S-10):
1. `demand = quad + byte paint mới (WP-GRAD) + 96 × số bóng`; vừa (cùng `instance_fits` của hình) ⇒ vẽ đủ.
2. Không vừa ⇒ bỏ mọi bóng của hình (`effects_skipped += số bóng`, bộ đếm lý do `pub(crate)`), rồi đi đúng đường của
   WP-GRAD cho phần còn lại (paint có thể lùi tiếp về `fill`; quad không vừa ⇒ bỏ hình, `rects_dropped`, `over_budget`,
   không đếm `effects_skipped`). Không cộng `over_budget` vì bóng lùi; offscreen `Ok` (M-7).
3. Lùi vì ngân sách góp vào `drop_mark` (damage toàn khung, `R` Cũ), như WP-GRAD G-9 / mục 9 ý 7: lùi phụ thuộc trạng
   thái ngoài list.
4. `FrameStats::shadows += 1` mỗi bóng được ghi instance (tính trong lần thử, mốc đầu lần thử như `effects_skipped`; có ở
   mức `Counters` trở lên).
5. **Damage và `R`:** lá của hình ghi biên `effect_chain_bounds(...).paint` (biên hình ∪ quad bóng ngoài, giao clip), không
   chỉ quad hình. Đổi tham số bóng đổi `PartialEq` của hình ⇒ damage = cũ ∪ mới qua đường so nội dung có sẵn (ADR 0017
   QĐ-8 sửa bởi M-9).
6. Hình không có bóng: **đúng** đường hôm nay (không gọi hàm bóng nào, không cấp phát, không buffer bóng).

## 3. Phá API và di chuyển

- **Không phá** (S-14): `RectPrimitive` đã mất `Copy` ở WP-GRAD; thêm trường vào struct `#[non_exhaustive]` là cộng thêm.
  Người dùng trong repo: không ai cần sửa (struct literal đã bị cấm ngoài crate; trong crate, `RectPrimitive { .. }`
  literal nếu có sẽ được trình biên dịch chỉ ra, sửa cùng commit). Danh sách đủ chỉ có sau `cargo clippy --all-targets`
  trên home1.
- `docs/RELEASE_NOTES.md` (mục "Added", không nhắc số ADR vì `check_user_docs.py`): `graphics::effect::BoxShadow`,
  `MAX_EFFECT_SIGMA_DP`, trường `shadow`/`inner_shadow` (kiểu theo 2.2), `with_shadow`/`with_inner_shadow` (không `const`),
  `FrameStats::shadows`; ngữ nghĩa và giới hạn (một bóng mỗi loại, bán kính `r ± spread` khác CSS khi `r < |spread|`, bóng
  trong cắt theo vùng trong viền, bước nhảy ở σ = 0,25 px, phương án lùi).
- `docs/SDK.md`: mục "Bóng" (ví dụ ADR 5.1 phần bóng, nhiều bóng bằng hình trong suốt như 5.3). Tài liệu mô-đun
  `display_list.rs` bỏ "đổ bóng" khỏi danh sách "CHƯA hỗ trợ".
- **macon-ui (ngoài repo, issue macon-ui #47):** không cần sửa để biên dịch. Cần theo dõi: (1) dump/snapshot dựa trên
  `Debug` của `RectPrimitive` (nếu có) đổi chữ vì thêm trường; (2) `tests/engine_contract.rs` có thể thêm ca hợp đồng cho
  `with_shadow`; (3) widget muốn dùng bóng (thẻ, menu) là việc của macon-ui. PM ghi vào #47.

## 4. Kế hoạch kiểm

### 4.1 CPU (mọi máy, không GPU; chạy ở mọi job CI)
- **API (X1 phần bóng, X3):** kẹp σ (NaN, âm, ±∞, > 64), `offset`/`spread` không hữu hạn ⇒ 0; `css` có σ = blur/2 và
  đúng `new` + `with_spread`; `with_shadow` hai lần giữ bóng sau; `clone` cùng `Arc` (`Arc::ptr_eq`); `PartialEq` khác khi
  chỉ đổi một tham số bóng; kẹp lúc vẽ khi gán thẳng trường.
- **Biên (X14 phần bóng, S-13):** `effect_chain_bounds` với bóng ngoài: ca tay (`offset` dương, âm, lẻ pixel; scale 1;
  1,5; 2; `spread` âm/dương; σ dưới ngưỡng ⇒ `reach = 0`; hình bóng rỗng ⇒ `R`), bóng trong lề 0; ngẫu nhiên (PRNG tự
  viết, seed cố định): mọi pixel mà mô hình f64 cho giá trị ≥ 1/255 nằm trong `paint`.
- **Mô hình f64 của thuật toán 2.4** (tham số `N`) và **mô hình f32 đọc đúng byte instance** do bộ mã hoá sinh (cùng phép,
  cùng thứ tự với `fs_shadow`; khoá bố cục instance mà không cần GPU):
  - Chọn `N` (2.4): mô hình f64 vs CPU-REF (`outer_shadow`/`inner_shadow`, không lượng tử) trên lưới tham số đã nêu; in
    bảng lệch tối đa theo `ρ/σ` và `N`; ghi số vào tài liệu này.
  - **Kiểm chéo tham chiếu** (S-12): mô hình f64 với `N = 4.096` vs CPU-REF ≤ 1/255 trên mọi ca CPU-REF chạy được (gồm rect
    bo góc, nơi CPU-REF chỉ có kiểm tính chất, CPU-REF mục 7); sau đó mới dùng nó làm tham chiếu cho σ lớn.
  - ≥ 2.000 ca ngẫu nhiên (seed cố định, in seed và chỉ số ca khi đỏ): f32 vs f64 (cùng `N`) ≤ 1/255; f64 vs CPU-REF ≤ 4/255
    (bo góc), ≤ 1/255 (sắc, so lời giải đóng).
  - Rect sắc (`ρ = 0`): mô hình bằng lời giải đóng erf của CPU-REF ≤ 1/255.
- **Mã hoá instance:** byte chính xác cho một bóng ngoài và một bóng trong biết trước (96 B, little-endian); quad bằng
  `effect_chain_bounds`; điều kiện bỏ (X11 phần CPU).

### 4.2 Golden GPU (lavapipe; module con của `tests/offscreen.rs`, ví dụ `tests/offscreen/shadow.rs`, nên không thêm dòng `GPU_TESTS`, như WP-GRAD G-15)
Tham chiếu tính tại chỗ (không thêm PNG), nền đục, ghép theo thứ tự 2.6 trên CPU, mã hoá bằng `encode_srgb8` của CPU-REF;
4 scale (1; 1,25; 1,5; 2); in lệch tối đa thật (dòng `MEASURED`).
- **Rect sắc**, bóng ngoài, σ ∈ {0,5; 4; 16; 48} dp, `offset` (3, 5) dp, alpha 0,5: so lời giải đóng × `(1 − M_S)` ≤ 3/255.
- **Rect bo góc** (`r` ∈ {4; 12 dp; nửa cạnh}), cùng σ: so CPU-REF (khi trong trần) hoặc mô hình f64 `N = 4.096` (S-12) ≤ 6/255
  (S-3); báo số thật.
- **Spread** ±, **offset** âm/lẻ pixel, **màu** có màu và alpha, hai bóng trên một hình, bóng trên hình gradient, hình trong
  suốt chỉ mang bóng, **bóng trong** (σ đủ bốn giá trị, `spread` ±, lỗ rỗng, có/không viền theo S-4), bóng trong viewport,
  bóng bị `ClipGroup` cắt.
- **X11:** ba ca σ = 0 nhìn thấy (`shadows` = 1 mỗi cảnh) khớp mặt nạ của CPU-REF; ba ca bỏ ⇒ ảnh bằng hình không bóng
  (`max_channel_diff == Some(0)`), `shadows` 0, `effects_skipped` 0; σ > 0, `offset` 0, `spread` 0 ⇒ vẽ, `shadows` 1.
- **X4 hàng bóng:** đặt `ResourceBudget` vừa quad không vừa bóng ⇒ ảnh bằng cùng list không bóng (`Some(0)`),
  `effects_skipped` đúng số bóng, `over_budget` không tăng, offscreen `Ok`; nới ngân sách ⇒ khung sau có bóng, với `R` bật
  thì ảnh bằng vẽ mới từ đầu (drop_mark).
- **Bộ đếm bộ nhớ:** `instance_bytes` thêm đúng 96 × số bóng; một lớp có bóng ⇒ `buffers_created` +1; 0 texture
  (`ResourceStats` texture không đổi); khung không bóng ⇒ không buffer bóng, pipeline bóng chưa tạo (như WP-GRAD 12.5).
- **Ngưỡng σ (S-5):** σ = 0,24 và 0,26 px: mỗi bên khớp mô hình của nó; in độ nhảy đo được ở pixel mép.

### 4.3 Damage và `R`
Như WP-GRAD 12.2: bộ vẽ có `R` và bộ vẽ cờ tắt, lệnh rời và segment; khung kế nhau đổi σ, `offset`, `spread`, màu, thêm/bỏ
bóng ngoài/trong ⇒ ảnh bộ có `R` bằng từng byte ảnh dựng lại; mọi pixel đổi nằm trong damage; damage của segment bằng
`paint` của `effect_chain_bounds` (cũ ∪ mới), gồm phần bóng ngoài hình. P/C: chưa có (E-D3b).

### 4.4 Ngẫu nhiên GPU ≥ 2.000 ca (SHADOW-b)
`tests/offscreen/shadow_random.rs`, seed cố định, 500 ca × 4 scale, xếp ô theo kệ trên canvas (ô = hình ⊕ lề bóng). Ngẫu
nhiên: cạnh 4..40 dp, `r` (1/3 là 0, có nửa cạnh), σ log-đều [0,1; 12] dp (gồm dưới ngưỡng), `offset` ±16 dp lẻ, `spread`
±8 dp, ngoài/trong/cả hai, 1/4 có viền, 1/4 hình gradient, màu và alpha ngẫu nhiên. Tham chiếu: CPU-REF cho mọi ca nằm
trong trần, phân bố chọn để tổng công việc CPU-REF ≤ khoảng 10⁹ đơn vị (≈ 15 s ở debug theo thông lượng đo của CPU-REF;
đo thật, nếu vượt ngân sách CI ~60 s thì so mọi ca với mô hình f64 và ≥ 500 ca với CPU-REF, báo rõ). Mỗi ca phải có pixel
được so có bóng ≥ 1/255 (ca 0 mẫu sinh lại từ cùng luồng seed, tối đa 64 lần); đỏ ⇒ in seed, scale, chỉ số ca, tham số;
log giới hạn (16 pixel mỗi ca, 200 dòng cả test; `MACON_RANDOM_FULL_DIAG=1` in hết), như WP-GRAD mục 15.

### 4.5 Đột biến ≥ 12 (SHADOW-b)
Kit `changes/WP-SHADOW-mutations/run.py` chép từ `changes/WP-GRAD-mutations/run.py` (bản đã sửa: vá trong bộ nhớ, đúng một
lần khớp, khôi phục ở `finally`, từ chối chạy trong cây có `.git`, phân loại `KILLED`/`SURVIVED`/`BUILD_ERROR`/
`INFRA_ERROR`/`TIMEOUT`, nền phải `PASS`), bảng sinh từ log ở `changes/WP-SHADOW-mutations.md`. Oracle dự kiến ghi trong kit
**trước** khi chạy.

| # | Đột biến | Oracle dự kiến |
|---|---|---|
| H1 | `erf` bỏ `√2` (σ thành σ/√2) | mô hình f32, golden sắc, ngẫu nhiên |
| H2 | σ không nhân `scale` | golden 1,25/1,5/2× |
| H3 | đảo dấu `offset` | golden, X11, ngẫu nhiên |
| H4 | đảo dấu `spread` (ngoài) | golden spread, X11 |
| H5 | bóng ngoài không cắt `(1 − M_S)` | X11, golden hình trong suốt |
| H6 | bóng trong không đảo (`B_H` thay `1 − B_H`) | golden bóng trong |
| H7 | bỏ dải góc (coi bo góc như sắc) | golden bo góc, ngẫu nhiên |
| H8 | `N = 1` | golden bo góc σ nhỏ so `r`, ngẫu nhiên |
| H9 | `css` dùng σ = blur | X3 |
| H10 | quad lề 1σ thay 3σ | golden σ lớn, X14 ngẫu nhiên |
| H11 | bán kính bóng `r` thay `max(0, r + s)` | golden spread trên bo góc |
| H12 | lỗ bóng trong `r + s` thay `r − s` | golden bóng trong + spread |
| H13 | màu không premultiplied | golden alpha |
| H14 | không bỏ bóng σ = 0, `offset` 0, `spread` 0 (điều kiện 3) | X11 (`shadows`) |
| H15 | bỏ cả bóng σ > 0, `offset` 0 | X11 |
| H16 | lùi không đếm `effects_skipped` / không `drop_mark` | X4 hàng bóng |
| H17 | damage chỉ quad hình (bỏ phần bóng) | 4.3 |
| H18 | `fs_shadow` đọc varying nội suy (thêm `local` nội suy) | test văn bản shader |
| H19 | bóng trong không cắt theo `K` (bỏ viền) | golden bóng trong + viền |

### 4.6 Độc lập adapter, WARP
Test CPU (4.1, test văn bản shader) chạy mọi nơi. Test GPU theo quy ước repo (`MACON_REQUIRE_GPU=1` trên home1; cục bộ
thiếu adapter in `SKIPPED`, không phải qua). lavapipe không snap đỉnh, nên chỉ CI Windows (WARP) là bằng chứng cho bài học
(a); PM đọc kết quả job `check (windows-latest)` sau khi đẩy nhánh, ghi run id vào tài liệu này (như WP-GRAD mục 14).

## 5. Ngân sách và số đo

| Mục | Ngân sách (ADR 6, kế hoạch) | Cách đo trong WP | Ghi chú |
|---|---|---|---|
| 100 thẻ 300 × 200 dp, σ = 16 dp | ≤ 0,3 ms (1080p) / ≤ 0,5 ms (1440p) | chế độ `shadow` mới của `examples/frame_report.rs`, mức `GpuTimings`, 5 khung khởi động, 200 khung đo, ghép mẫu theo `attempt_id` (WP-GRAD mục 13 ý 2), scale 1; kèm cảnh cùng thẻ không bóng, cảnh bóng trong | **lavapipe/llvmpipe không phải số ms của GPU thật**: chỉ báo số, không tuyên bố đạt/không; RTX là nợ #116 |
| 1 bóng toàn màn hình | ≤ 0,1 / ≤ 0,15 ms | như trên | như trên |
| Bộ nhớ | 0 texture, +1 instance mỗi bóng | bộ đếm tất định (4.2): 96 B/bóng, +1 buffer/lớp có bóng, 0 texture | cổng CI |
| Lượt vẽ | không ngân sách | số lượt vẽ và CPU `encode + upload` của cảnh 100 thẻ (2.6) | cái giá của pipeline riêng |
| Đường không bóng | ≤ +2 % p50 so với `main`, ảnh y hệt | ABBA dưới đây | |
| ĐO-RAM | chỉ báo số | 2.2 | cột "Sau WP-SHADOW" |

**ABBA (quy tắc đăng ký TRƯỚC khi đo):** script `changes/WP-SHADOW-perf/run.sh` (chép từ `WP-GRAD-perf/run.sh` bản đã
sửa: `mktemp -d` + `trap`, `set -euo pipefail`, mã thoát riêng cho bench lỗi / ảnh khác / ABBA bị bỏ qua). A = nhánh,
B = `git archive` của `main` lúc đo, A' = `git archive` của cùng cây A (sàn nhiễu A/A). ≥ 24 vòng, vòng chẵn thứ tự
A B B A, vòng lẻ B A A B (A' chạy cùng vòng, xoay vị trí); mỗi lần `frame_report overhead --software --rounds 2`,
`taskset` 4 lõi cố định, `LP_NUM_THREADS=4`, chỉ bắt đầu khi loadavg 1 phút < 0,30. Mỗi số đo, mỗi vòng: chênh =
`mean(A₁, A₂) / mean(B₁, B₂) − 1`. **Vòng nhiễm** (theo từng số đo): `|A₁ − A₂| / min(A₁, A₂) > 3 %` hoặc cùng điều kiện cho
hai lần B. Báo **cả** bảng chưa lọc và bảng đã loại vòng nhiễm (số vòng bị loại), trung vị, IQR, dải, số vòng chậm hơn,
và cùng bảng cho A/A'. Kết luận theo trung vị đã lọc; nếu sàn A/A' rộng hơn 2 % thì nói thẳng "home1 không phân giải được
2 %", **không nới ngân sách**. Bằng chứng tất định đi kèm (đường PM đã chấp nhận): `rect.wgsl`, `paint_rect.wgsl`,
pipeline và instance màu đặc không đổi byte (`git diff --stat` rỗng trên các tệp đó); khung không bóng: không buffer bóng,
không pipeline bóng, `buffers_created`/`instance_bytes` bằng `main` ở cảnh mẫu; ảnh `examples/screenshot --software` của A
và B ở scale 1; 1,5; 2 bằng nhau từng byte (`cmp`, sha256); golden sẵn có qua cổng.

## 6. Chia WP (đề xuất) và điểm dừng

- **SHADOW-a (vẽ được, đủ để merge; khoảng 2 ngày):** ĐO-RAM bốn biến thể → chọn theo quy tắc 2.2 (**điểm dừng** nếu
  không thoả) → API (`graphics::effect`, trường, hàm dựng, kẹp) → `effect_chain_bounds` (bóng) → mô hình f64 + chọn `N` +
  kiểm chéo CPU-REF (**điểm dừng** nếu không `N ≤ 16` nào đạt 4/255) → bộ mã hoá instance + mô hình f32 → shader + pipeline
  + test văn bản shader → tích hợp `draw.rs` (thứ tự, bỏ, culling, lùi, `effects_skipped`, `FrameStats::shadows`, damage)
  → golden 4.2 + X11 + X4 + bộ đếm + damage/`R` cơ bản (4.3) → `SDK.md`, `RELEASE_NOTES.md`, rustdoc, `odo-ram-before.md`,
  CODEMAP.
- **SHADOW-b (gia cố, không đổi API; khoảng 1,5 ngày):** ngẫu nhiên GPU ≥ 2.000 ca (4.4), đột biến ≥ 12 (4.5), damage đủ
  (4.3), ABBA + bằng chứng tất định, chế độ `shadow` của `frame_report` (số lavapipe), ví dụ `fx_gallery` headless cho
  M-V1 (PNG 1×/1,25×/1,5×/2×: lưới thẻ gradient + bóng ngoài/trong nhiều σ, spread, offset, màu, nền sáng và tối; chạy
  cửa sổ chỉ biên dịch trên CI). M-V1 cần chủ dự án xem ảnh; PM không tự duyệt.
- Nếu PM muốn một WP: cùng thứ tự, một nhánh.

## 7. Commit dự kiến (SHADOW-a; nhỏ, tiếng Anh, mệnh lệnh)

1. `Add the WP-SHADOW plan` (tài liệu này)
2. `Record the RAM sizes after adding shadows`
3. `Add BoxShadow and shadow fields to RectPrimitive` (chưa vẽ: bộ vẽ bỏ qua bóng, chưa đếm)
4. `Add effect_chain_bounds for rect shadows`
5. `Model the analytic shadow on the CPU`
6. `Encode shadow instances`
7. `Draw rect shadows with a shadow pipeline` (gồm đếm `shadows`, `effects_skipped`, damage)
8. `Test rect shadows against the CPU reference`
9. `Test the shadow fallback and counters`
10. `Document rect shadows`
11. `Regenerate the code map`

## 8. Điểm cần PM / chủ dự án quyết

| # | Câu hỏi | Đề xuất |
|---|---|---|
| P-1 | Cách bọc bóng (S-1, 2.2) | Quy tắc 2.2: V-A nếu ≤ 112, không thì V-C; V-B (một `Arc`, kiểu `RectShadows` mới) chỉ khi PM chọn |
| P-2 | `with_shadow`/`with_inner_shadow` không `const` (S-2) | Chấp nhận |
| P-3 | Cách đọc D-3/Q3 (S-3): 6/255 là trần đã chấp nhận, số cuối chốt trên số đo | Xác nhận |
| P-4 | Bóng trong "dưới viền" (S-4) | (a) cắt theo vùng trong viền, không đổi pipeline hình |
| P-5 | `SIGMA_IDENTITY_PX = 0,25` nội bộ từ WP-SHADOW; bước nhảy ≈ 23/255 ở pixel mép (S-5) | Giữ, báo số đo |
| P-6 | Chỉ thêm `FrameStats::shadows` (S-8) | Đồng ý |
| P-7 | Thứ tự lùi bóng/paint (S-9) | Bỏ bóng trước, rồi paint như WP-GRAD |
| P-8 | Tham chiếu cho rect bo góc σ lớn (S-12) | Mô hình f64 `N = 4.096` sau kiểm chéo |
| P-9 | Kẹp `offset`/`spread` không hữu hạn (S-7) | ⇒ 0 |
| P-10 | Instance 96 B (S-15) | Chấp nhận; gọn lại sau nếu số đo cần |
| P-11 | Chia SHADOW-a/b, M-V1 ở SHADOW-b | Đồng ý |
| P-12 | Thời gian test ngẫu nhiên trên CI (4.4) | ≤ 60 s debug; vượt thì giảm phần CPU-REF, báo rõ |

## 9. Chưa kiểm (đến thời điểm viết kế hoạch)

- Mọi `size_of` của 2.2 (chỉ tính); `const fn new/rounded/bordered` với hai trường `Arc` mới (dự kiến vẫn biên dịch như
  WP-GRAD).
- Sai số thật của cầu phương 2.4 theo `N` và `ρ/σ` (cận lý thuyết bậc 1 quá thô); `N` chưa chọn. Có đạt ≤ 6/255 (bo góc) và
  ≤ 3/255 (sắc) trên GPU hay không.
- Độ chính xác tuyệt đối của CPU-REF cho rect bo góc (CPU-REF mục 7 chỉ có kiểm tính chất); kiểm chéo ở 4.1.
- Chi phí fragment thật (số `Φ` mỗi pixel), số lượt vẽ của cảnh 100 thẻ trên GPU thật; ngân sách ms (RTX: nợ #116).
- WARP (chỉ CI Windows), trình duyệt/WebGPU, cửa sổ thật; độ chính xác `sqrt`/phép chia WGSL trên phần cứng thật.
- Độ nhảy thật ở `SIGMA_IDENTITY_PX` (S-5: số tính tay).
- Danh sách đủ chỗ dùng literal `RectPrimitive` trong crate (chỉ có sau `cargo clippy --all-targets`).
- Dump dựa trên `Debug` của macon-ui (chưa đọc macon-ui ở mốc hiện tại).
- Thời gian CPU-REF cho 2.000 ca ngẫu nhiên ở debug (ước lượng từ thông lượng CPU-REF đo trên home1).

## 10. Kết quả SHADOW-a (2026-12-15)

PM duyệt kế hoạch ngày 2026-12-15 (mục 8: P-1 đến P-12). Mọi số dưới đây là số đo trên home1 (rustc 1.100.1, lavapipe),
dòng `MEASURED` của test, lượt `shadow-core2` và cổng `shadow-gate2`.

### 10.1 Kiểu trường (P-1)
ĐO-RAM (`docs/research/odo-ram-before.md`, mục "Số sau"): V-A (inline) làm `size_of::<Primitive>()` = 144 > 112, nên theo
quy tắc 2.2 chọn **V-C**: hai trường `Option<Arc<BoxShadow>>`, giữ tên theo ADR; `RectPrimitive` 88 B, `Primitive` 112 B
(không đổi so với trước WP).

### 10.2 Số đoạn `N` (P-3) và sai số
`N` = `SEGMENTS` = `SHADOW_SEGMENTS` = **8**, chọn bằng đo (test `segment_count_is_the_smallest_that_meets_the_budget`: số nhỏ
nhất đạt 4/255; test cũng giữ hằng của shader bằng hằng của mô hình). Lệch tối đa mô hình f64 so với CPU-REF trên lưới
σ ∈ {0,25; 0,5; 1; 2; 4; 16; 64; 256} px × ρ/σ ∈ [0, 512], hai góc nhìn quanh góc bo:

| N | 1 | 2 | 4 | 8 | 16 |
|---|---|---|---|---|---|
| lệch tối đa (/255) | 141,9 | 37,6 | 6,9 | 1,48 | 0,65 |

`N = 4` vượt cả trần 6/255, nên không có lựa chọn nhỏ hơn 8.

Kiểm chéo (P-8, test `model_cross_checks_the_cpu_reference`): rect sắc so lời giải đóng 0,0003/255; hội tụ `N` = 2.048 vs
4.096: 0,00001/255; `N` = 4.096 vs CPU-REF số: 0,201/255 (300 pixel mẫu). Ngẫu nhiên CPU (chạy ở mọi job CI, không GPU):
2.000 ca f64 (`N` = 8) vs CPU-REF: bo góc 0,837/255, sắc 0,089/255; 2.200 ca f32 (đọc đúng byte instance) vs f64:
0,019/255 trên 17.448 pixel. Biên: 195.804 pixel ngoài `effect_chain_bounds`, bóng lớn nhất ở đó 0,202/255. `Φ`
(A&S 7.1.28): lệch `erf` tham chiếu 1,30·10⁻⁷ trong `|z| <= 5`, 3,00·10⁻⁷ toàn miền (bão hoà ở `|z|` = 5, `Φ(−5)` ≈
2,87·10⁻⁷), bản f32 6,22·10⁻⁷.

Golden GPU (lavapipe, bốn scale, `src/offscreen/shadow_tests.rs`), lệch tối đa thật:

| Nhóm | Lệch tối đa | Ngưỡng |
|---|---|---|
| Rect sắc, bóng ngoài, σ {0,5; 4; 16; 48} dp, so lời giải đóng | 1/255 | 3/255 |
| Rect bo góc r {4; 12; 14 = nửa cạnh} dp, cùng σ, so CPU-REF | 1/255 | 6/255 |
| Spread ±, offset âm/lẻ, màu và alpha | 1/255 | 6/255 |
| Bóng trong (σ đủ bốn, spread ±, lỗ rỗng, có/không viền) | 1/255 | 6/255 |
| Hình đục mang cả hai bóng, ghép theo thứ tự trên CPU | 2/255 | 6/255 |
| Bóng dưới hình gradient (ngoài hình) | 1/255 | 6/255 |
| Viewport so với cùng cảnh trong `ClipGroup`; `ClipGroup` so CPU-REF | 0/255; 1/255 | 1/255; 6/255 |
| X11 ba ca σ = 0 nhìn thấy | 1/255 | 6/255, 3/255 |
| Ngưỡng σ 0,24 / 0,26 px (mỗi bên so mô hình của nó) | 0/255; 1/255 | 3/255 |

### 10.3 Ngưỡng `SIGMA_IDENTITY_PX` (P-5)
Hằng `pub(crate)` = 0,25 px. Bước nhảy theo MÔ HÌNH CPU (không phải số đo GPU; pixel có tâm cách mép 0,25 px về phía trong, đen đặc): 0,750
→ 0,832, lệch 0,082 (20,9/255; ước lượng tay của kế hoạch là ≈ 23/255). Trên GPU, pixel (30, 20) của golden ngưỡng (nền
xám, alpha 1): `[73, 80, 87]` → `[59, 66, 72]`.

### 10.4 Lệch so với chữ ADR (PM xử lý; KHÔNG sửa ADR trong WP này)
- **P-4 (a):** bóng trong được cắt theo vùng **bên trong viền** (`K`, độ phủ trong viền như `inner_cover` của `rect.wgsl`)
  và vẽ SAU hình (trên nền và viền đã vẽ, nhưng chỉ phủ vùng trong viền), không đổi pipeline hình. Chữ ADR 4.2 "vẽ dưới
  viền" lệch cách này: theo cách (a), viền không bị bóng trong phủ, nhưng bóng trong không nằm "dưới" viền theo thứ tự
  vẽ. **Đề xuất cập nhật ADR** cho khớp cách (a) (CSS `inset` cũng cắt ở padding box, tức bên trong viền).
- **P-2:** `with_shadow`/`with_inner_shadow` là `fn` thường `#[must_use]`, không `const` (bọc `Arc`); ghi ở rustdoc,
  `docs/SDK.md`, `docs/RELEASE_NOTES.md`.

### 10.5 Quyết định khi cài (ngoài kế hoạch)
- Golden GPU đặt trong crate (`src/offscreen/shadow_tests.rs`, như `paint_tests.rs` của WP-GRAD) thay vì
  `tests/offscreen/shadow.rs`: CPU-REF là `pub(crate)` chỉ có ở `cfg(test)`. Chạy trong `cargo test --workspace` và bước
  `cargo test -p macon-engine --lib` của job `gpu-linux`; không thêm dòng `GPU_TESTS`.
- Golden so thẳng CPU-REF ở mọi σ và scale (σ = 48 dp ở scale 2 vẫn trong `MAX_CONVOLUTION_WORK` với hình nhỏ); mô hình
  f64 `N` = 4.096 chỉ dùng cho kiểm chéo P-8.
- Thêm một điều kiện bỏ dạng kẹp (P-9): hình bóng/lỗ có toạ độ không hữu hạn sau khi nhân scale thì bỏ như hình rỗng,
  không đếm. Từ mục 10.9: spread được kẹp TRƯỚC (không đổi ảnh), nên điều kiện này chỉ còn bắt hình hay offset gần
  `f32::MAX`.
- `FrameStats::shadows: u32`, đặt lại ở đầu mỗi `draw_frame` (lần thử vẽ lại sau khi atlas glyph đầy chỉ đếm lần sau,
  như `effects_skipped`).
- Commit 4-6 và 8-9 của mục 7 gộp thành `Draw rect shadows with a shadow pipeline` và `Test rect shadows against the CPU
  reference` (mỗi commit phải qua clippy `-D warnings`, tách nhỏ hơn để lại mã chết ở commit giữa).

### 10.6 Ngân sách (đường không bóng)
Tất định, kiểm trong cổng: `rect.wgsl`, `paint_rect.wgsl`, `instance.rs`, `paint.rs` không đổi byte
(`git diff --stat 64be8e5 HEAD` trên bốn tệp đó rỗng; `64be8e5` là điểm tách nhánh từ `origin/main`); pipeline màu đặc
(`create_rect_pipeline`) không đổi; khung không bóng không tạo pipeline bóng và không buffer bóng (`counters_add_one_buffer_and_ninety_six_bytes_per_shadow`:
một hình không bóng 64 B, 1 buffer; thêm hai bóng: +192 B, +1 buffer, `gpu_bytes_held` không đổi). ABBA, số ms, `frame_report`
chế độ `shadow` và ảnh M-V1 thuộc SHADOW-b; lavapipe không phải số ms của GPU thật, RTX là nợ #116.

### 10.7 Chưa kiểm
WARP (chỉ CI Windows, PM đọc job `check (windows-latest)`); cửa sổ thật, trình duyệt/WebGPU; ngẫu nhiên GPU 2.000 ca, 19
đột biến, ABBA, M-V1 (SHADOW-b); thời gian GPU thật; dump `Debug` của macon-ui (issue #47). *Cập nhật 2026-12-16:* ngẫu
nhiên, đột biến, ABBA và M-V1 đã làm ở SHADOW-b (mục 11); phần còn chưa kiểm ở 11.7.

### 10.8 Review toàn nhánh (reviewer độc lập, chỉ đọc mã): điểm để PM biết
Không có lỗi Critical/Important trong mã. Đã sửa hai lỗi tài liệu (ví dụ `SDK.md` ghi "thêm trước thẻ" nhưng push sau;
rustdoc `SIGMA_IDENTITY_PX` gắn nhãn "số đo" cho số ước lượng). Để lại, chưa sửa (nhỏ, cần PM chốt nghĩa hoặc thuộc SHADOW-b):
- Tầm `⌈3σ⌉` (QĐ-12 của ADR) đo theo alpha tuyến tính: bóng trắng đặc σ lớn trên nền đen để lại cạnh cắt khoảng 4/255
  sau mã hoá sRGB (tính tay `Φ(−3)` ≈ 0,00135 tuyến tính, chưa đo). Đổi tầm là đổi quyết định của ADR: PM quyết.
- Ngân sách không đủ cả quad của hình: bóng vẫn được đếm `effects_skipped` rồi hình bị bỏ (`rects_dropped`); hình gradient
  trong cùng tình huống không đếm `effects_skipped`. Khớp chữ thang lùi P-7; nghĩa của bộ đếm cần PM chốt.
- ~~Nhu cầu ngân sách của hình gradient có bóng cộng byte paint cả khi gradient sẽ lùi vì device hay trần stop (bóng có
  thể bị bỏ oan ở ngân sách sát mép).~~ Đã sửa (mục 10.9, Codex shadow-r1 #1).
- ~~Kẹp P-9 mở rộng: bóng trong có toạ độ lỗ không hữu hạn (spread cỡ 1e38 dp) bị bỏ, trong khi lỗ rỗng hữu hạn thì tô kín
  vùng trong viền.~~ Phần spread đã sửa (mục 10.9, Codex shadow-r1 #2). ~~Còn lại: offset cỡ `f32::MAX` (tràn khi
  nhân scale) vẫn bỏ bóng, kể cả bóng trong mà lỗ đã dời ra xa.~~ Đã sửa theo gốc (mục 10.10). Còn lại: alpha màu `+∞`
  gán thẳng vào trường cho NaN trên quad bóng (cùng lớp với `fill`, màu không kẹp).
- ~~Test chưa có: thứ tự lùi bóng/paint, damage qua segment, `R` bị thả trong phép nhận chỗ của bóng, golden hai hình có
  bóng chồng nhau.~~ Đã thêm (mục 10.9, Codex shadow-r1 #3).

### 10.9 Sửa sau Codex shadow-r1

Kết quả review: không chặn; ba mục nên sửa, một mục nhỏ. Cả bốn đã kiểm trên mã thật và đúng; đã sửa. Số đo dưới đây
từ home1 (lavapipe, `MACON_REQUIRE_GPU=1`).

1. **Byte paint trong nhu cầu của bóng** (`gpu/draw.rs`). `new_paint_bytes` chỉ còn cộng byte gradient khi gradient
   có thể vẽ: hàm mới `paint_cap_fallback` gom bước 1 và 2 của `add_gradient_rect` (device không hỗ trợ; trần stop của
   khung; trần buffer paint của lớp) và được dùng ở cả hai chỗ, nên điều kiện "chắc chắn lùi" là một. Vẽ bóng không đổi
   trạng thái paint, nên quyết định trước và sau khi nhận chỗ cho bóng trùng nhau. Thứ tự lùi P-7 giữ nguyên. Test:
   `unsupported_gradient_does_not_reserve_paint_bytes_for_shadows` (có và không có `R`) và
   `stop_capped_gradient_does_not_reserve_paint_bytes_for_shadows` (2.048 gradient 32 stop dùng đúng trần): ngân sách CPU
   vừa đúng quad + 2 · 96 B ⇒ `shadows` 2, `effects_skipped` +1, ảnh bằng cùng list không gradient (`Some(0)`); thiếu 1
   byte ⇒ `shadows` 0, `effects_skipped` +3, ảnh bằng hình không gradient không bóng. Đột biến (bỏ phép kiểm chắc chắn
   lùi, chạy trên bản chép ở home1) ⇒ hai test đỏ ở phép so ảnh.
2. **Spread hữu hạn rất lớn** (`gpu/shadow.rs`). `plan_shadow` kẹp spread (px) vào `[−trần, trần]` TRƯỚC khi dựng hình
   bóng/lỗ, `trần = 2^20 + |x| + |y| + rộng + cao + |dx| + |dy|` (`spread_limit`). Hình bóng ngoài là mọi điểm cách hình
   dịch offset không quá `s`, lỗ là mọi điểm cách không quá `−s`, nên từ trần trở lên: bóng ngoài phủ cả đích (cạnh
   `<= 2^16`) với lề `>= 2^20 − 2^17` px, lỗ bóng trong rỗng; từ `−trần` trở xuống: bóng ngoài rỗng (bỏ), lỗ phủ hình với
   lề `>= 2^20` px. Kẹp không đổi ảnh và giữ toạ độ hữu hạn, đủ nhỏ cho `f32` của shader. Không đổi `rect.wgsl`,
   `shadow.wgsl`. Test CPU `huge_spread_is_clamped_to_the_saturated_geometry` (spread 1e30, `f32::MAX / 2`, `f32::MAX`, âm,
   hình rộng 1 dp, scale 1/1,5/2: cùng hình học; mô hình `f32` của shader lệch spread lớn thường `<= 0,01/255`); test GPU
   `huge_spread_draws_like_a_large_spread` (hình 26 × 18 dp và hình rộng 1 dp, scale 1 và 2: mọi spread vượt trần cùng ảnh
   `Some(0)`; lệch spread lớn thường đo được 0/255; so CPU-REF (`màu · (1 − M_S)` ngoài, `màu · M_S` trong) tối đa 1/255;
   spread âm rất lớn: bóng ngoài bỏ, bóng trong không để lại gì). Đột biến (bỏ kẹp, chạy trên bản chép ở home1) ⇒ cả hai
   test đỏ. Còn lại lúc đó: offset cỡ `f32::MAX` tràn khi nhân scale vẫn
   bỏ bóng (mục 10.8); kẹp spread ở đây là vá từng ca, đã thay bằng thiết kế ở mục 10.10.
3. **Test còn thiếu** (`offscreen/shadow_tests.rs`), đều có ảnh và bộ đếm cụ thể:
   - (a) `shadow_then_paint_fallback_order_at_the_budget_edge`: bốn bậc ngân sách sát mép (đủ; thiếu 1 B cho cả ba; thiếu
     1 B cho quad + paint; thiếu 1 B cho quad) ⇒ lần lượt hai bóng + gradient; bỏ bóng TRƯỚC, gradient vẫn vẽ; bỏ bóng,
     gradient lùi `Budget`; bỏ bóng, bỏ hình (`Error::Budget`, `rects_dropped` +1, `over_budget` +1, gradient không đếm
     `effects_skipped`).
   - (b) `shadow_damage_through_segments_and_r_matches_direct`: hai segment, A đổi (chỉ bóng, cùng số hình; thêm/bớt hình
     có bóng; bóng ↔ không bóng), B giữ `Arc` với bóng lớn nằm trên vùng A; lặp lại (damage 0 px); chỉ B đổi bóng. Mỗi
     khung: đường F, `R` Hợp lệ, ảnh bằng từng byte bộ vẽ cờ tắt (vẽ lại từ đầu), cùng damage, damage một phần khung phủ
     mọi pixel đổi.
   - (c) `shadow_admission_sheds_r_first`: trần GPU chỉ vừa quad + hai bóng khi thả `R` ⇒ nhật ký có `Shed`, không
     `Deny(Rect)`, không bước nào vượt trần; `shadows` 2, không lùi, không bỏ; `R` rời sổ; ảnh bằng bộ vẽ cờ tắt.
   - (d) `overlapping_shadowed_shapes_match_the_reference`: hai hình đục, bóng ngoài của B rơi lên A, B có bóng trong, 4
     scale, so ghép CPU-REF theo thứ tự vẽ: lệch tối đa đo được 2/255 (ngưỡng 6/255).
4. **Trạng thái ở đầu tài liệu**: thêm trạng thái hiện tại; câu "KẾ HOẠCH, chờ PM duyệt" giữ làm trạng thái lịch sử của
   mục 0 đến 9.

Chuyển sang SHADOW-b (không làm trong lượt này, lý do): ngẫu nhiên GPU 2.000 ca và bộ đột biến ≥ 12 có kit trong repo
(phạm vi SHADOW-b theo kế hoạch; hai đột biến ở trên chạy tay bằng `sed` trên bản chép ở home1, không có kit); đường P
của `R` (vẽ lại một phần) chưa có ở bộ vẽ, nên chỉ kiểm được F so với vẽ lại từ đầu và độ phủ của damage.

### 10.10 Sửa sau Codex shadow-r2

Kết quả review: không chặn; ba mục nên sửa, một mục nhỏ. Cả bốn đã kiểm trên mã thật và đúng; đã sửa. Vòng 1 và vòng 2
cùng một loại lỗi (spread lớn, rồi spread/offset cỡ `2^127` và `f32::MAX` tràn `f32`), nên mục 1 sửa theo gốc thay vì vá
thêm ca. Số đo dưới đây từ home1 (lavapipe, `MACON_REQUIRE_GPU=1`).

1. **Thiết kế lại `plan_shadow`** (`gpu/shadow.rs`). Gốc của lỗi: hình bóng/lỗ dựng bằng `f32` rồi bỏ khi tràn. Nay:
   (a) toàn bộ hình học trung gian tính bằng `f64` (mọi số vào là `f32` hữu hạn nhân `scale`, cộng vài lần: không tràn
   `f64`); bỏ kẹp spread (`spread_limit`) của vòng 1; (b) so hình bóng `T`/lỗ `H` với VÙNG CẦN ĐÚNG `N = R ⊕ m`,
   `m = 8σ + 2` px, `R = D = [−2^16, 2^16]²` (mọi tâm pixel của mọi đích) cho bóng ngoài, `R = (hộp của S ⊕ 1) ∩ D` cho
   bóng trong; ba trường hợp: Ngoài (hộp không giao `N`), Phủ kín (bốn góc của `N` trong hình bo góc lồi), Cắt; (c) mới
   mã hoá `f32`: Phủ kín ⇒ hộp `N ⊕ 64` px, bán kính 0; lỗ Ngoài hay rỗng ⇒ lỗ rỗng `[0, 0, 0, 0]`; Cắt ⇒ `T` nếu nằm
   trong `C = N ⊕ G`, `G = clamp(2ρ, 64, 2^20)`, ngược lại `T ∩ C` với bán kính `min(ρ, 2^19)`.
   Chứng minh (rustdoc của `plan_shadow`): khi `ρ <= 2^19` hình cắt trùng `T` trên `N` (góc mới nằm trong dải rộng
   `ρ <= G` sát mép `C`, góc cũ bị bỏ ở ngoài `C`, cạnh bị cắt dài `>= G >= 2ρ`); mặt nạ tại một điểm của `R` chỉ phụ
   thuộc hình trong `N` (`Φ(−8)` ≈ 6·10⁻¹⁶). Miền an toàn: toạ độ đã mã hoá `<= 2^16 + 1 + m + 2^20`, hữu hạn khi σ px
   dưới khoảng `2^124`. Giới hạn công bố: `ρ > 2^19` px VÀ `T` vượt `C` (spread cỡ `> 2^19` px và mép hình bóng đi qua
   vùng vẽ) thì ảnh xấp xỉ (instance `f32` không biểu diễn đúng cung bán kính đó gần gốc); hình mã hoá khi đó CHỨA `T` trên
   `N`.

   Bảng ngữ nghĩa (sau kẹp `BoxShadow::effective`; σ, `d`, `s`, `ρ` ở px):

   | Điều kiện | Kết quả |
   |---|---|
   | alpha `<= 0` hoặc NaN | bỏ (ADR 4.2 (1)) |
   | σ px `< 0,25`, offset `= 0`, spread `<= 0` | bỏ (ADR 4.2 (3)) |
   | instance `f32` của hình (`rect × scale`, bán kính; viền với bóng trong) hay σ px không hữu hạn; σ px từ khoảng `2^124` | bỏ: suy biến |
   | ngoài: `T` rỗng (`w + 2s <= 0` hoặc `h + 2s <= 0`) | bỏ (ADR 4.2 (2)) |
   | ngoài: `T` Ngoài `N` (vd. offset cỡ `f32::MAX`) | bỏ: không thấy trên mọi đích (cùng kết quả với culling) |
   | ngoài: `T` Phủ kín (vd. spread rất lớn, cả khi offset cỡ `2^127`) | vẽ: màu `· (1 − M_S)` |
   | ngoài: `T` Cắt | vẽ: đúng trên `N`, trừ khi `ρ > 2^19` và `T` vượt `C` (xấp xỉ) |
   | trong: `S ⊕ 1` không giao `D` | bỏ: không thấy (cùng kết quả với culling) |
   | trong: `H` rỗng (spread `>` nửa cạnh ngắn) hoặc Ngoài `N` (vd. offset cỡ `f32::MAX`) | vẽ: lỗ rỗng, màu `· K` |
   | trong: `H` Phủ kín (vd. spread âm rất lớn) | vẽ (đếm `shadows`), ảnh trong suốt |
   | trong: `H` Cắt | vẽ như bóng ngoài Cắt |

   σ (blur), `w`/`h`, `scale` chỉ vào bảng qua `m`, `T`/`H` và điều kiện suy biến. Đổi hành vi so với vòng 1: bóng trong
   có offset tràn `f32` nay VẼ (trước bỏ); bóng ngoài ngoài mọi đích nay bỏ ở `plan_shadow` (trước: bỏ vì tràn, hoặc qua
   rồi bị culling; kết quả thấy được như nhau: không vẽ, không đếm); lỗ rỗng mã hoá `[0, 0, 0, 0]` thay cạnh âm.
   `shadow.wgsl`, `rect.wgsl`, `paint_rect.wgsl` không đổi; instance vẫn 96 B; `draw.rs` chỉ đổi rustdoc.

   Test (CPU, mọi job CI): `codex_r2_extreme_offsets_draw_the_saturated_shadow` (đúng hai ca Codex: bóng ngoài offset
   `2^127` + spread `f32::MAX` ở scale 1 phủ kín; bóng trong offset `f32::MAX` ở scale 1,5 tô kín vùng trong; mô hình
   `f32` của shader đọc byte instance, lệch `<= 1/255` ở pixel trong, ngoài hình và rìa `D`);
   `skip_conditions_follow_the_adr` sửa theo ngữ nghĩa (bóng trong offset `f32::MAX`: vẽ, lỗ rỗng; bóng ngoài: bỏ vì
   không thấy); `extreme_parameters_are_drawn_unless_the_f64_model_says_invisible`: 12.000 ca (một nửa offset, spread,
   σ, rộng, cao log-đều `[10⁻⁶, f32::MAX]` cả dấu; nửa kia ca thẳng mép, tham số vừa, dải rộng bị cắt), 4 scale, ngoài và
   trong, so với mô hình `f64` độc lập `judge` (không gọi mã của `plan_shadow`; kẹp lại tham số, dựng hình học thật, kết
   luận phải bỏ / phải vẽ / ranh giới): phải vẽ mà bỏ, hay phải bỏ mà vẽ ⇒ lỗi ngay kèm seed và ca; bóng được vẽ thì
   instance hữu hạn, trong miền an toàn, và ở 6 pixel mỗi ca mô hình `f32` của shader khớp giá trị kỳ vọng (bão hoà 0/1
   ở mọi độ lớn; mô hình `f64` của thuật toán trên hình học thật khi toạ độ `<= 10^7`), dung sai `2/255 + 16 ulp_f32`
   của toạ độ trên các trục quyết định khoảng cách. Đo được: phải vẽ 7.274, bỏ 4.726 (hình bóng rỗng 2.340, hình ngoài
   mọi đích 1.691, hình bóng ngoài mọi đích 665, suy biến 30), ranh giới 0; pixel bão hoà 1: 8.894, bão hoà 0: 20.398,
   chính xác 9.116 (trên hình bị cắt 5.330); lệch lớn nhất 0,054/255 ở pixel dung sai `<= 3/255`. Sàn số ca mỗi loại
   trong test (bộ sinh hỏng thì đỏ).

   Đột biến (bản chép ngoài repo ở home1, `plan_shadow` cũ tính bằng `f32`): `codex_r2_...` đỏ (`expect("(a) phủ kín:
   phải vẽ")`), `extreme_...` đỏ ở ca 2 (mô hình nói bỏ, bản cũ vẽ: hình ngoài mọi đích).
2. **Vòng lặp không trần** (`f64_model_matches_the_cpu_reference_on_random_cases`). Nay `for` tối đa 20.000 lượt, dừng ở
   2.000 ca; đếm riêng ca bỏ và ca tham chiếu từ chối (`OutOfDomain`); ca bị bỏ phải đúng là ca mà `judge` nói bỏ, khác
   đi là lỗi ngay; thiếu 2.000 ca hay loại `> 10 %` số lượt ⇒ lỗi kèm seed, số lượt và từng lý do. Đo được: 2.000 ca sau
   2.019 lượt (bỏ 19, từ chối 0); bo góc 0,837/255, sắc 0,089/255.
3. **Đích trong suốt** (`offscreen/shadow_tests.rs`, `shadows_on_a_transparent_target_match_rgb_and_alpha`): nền xoá
   alpha 0, hình trong suốt, màu bóng RGB khác 0 với alpha 0,5 và 0,25; bóng ngoài (bo góc), bóng trong (bo góc), hai
   bóng ngoài chồng nhau (rect sắc, vùng chồng alpha 0,625); 4 scale. So theo quy ước đọc ảnh của engine (`Image` sRGB 8
   bit alpha thẳng; bên trong premultiplied tuyến tính, đổi ở biên bằng `premultiplied_to_straight`) với CPU-REF mã hoá
   `encode_srgb8(.., None)`: alpha mọi pixel; RGB ở pixel alpha kỳ vọng `>= 64/255` (`a >= 0,25` như kế hoạch: dưới đó
   RGB thẳng là mã premultiplied 8 bit chia `a`, lượng tử hoá bị phóng). Dung sai 6/255 bo góc, 3/255 rect sắc. Đo được:
   tối đa 2/255 cả ba loại, 5.870 pixel so RGB. Đột biến (bản chép ở home1): bỏ nhân premultiply ⇒ đỏ (kênh R lệch
   26/255); alpha ghi 1 thay `a` ⇒ đỏ (kênh A lệch 7/255).
4. **Rustdoc `BoxShadow`, `draw.rs`, `SDK.md`, `RELEASE_NOTES.md`**: thiếu ngân sách cho hình cùng bóng ⇒ bỏ mọi bóng
   (`effects_skipped` cộng số bóng) rồi hình đi đường của hình không bóng; hình chỉ được vẽ khi ngân sách còn đủ cho quad
   của nó; không đủ thì hình cũng bị bỏ (`rects_dropped`, `over_budget`, `Error::Budget`) và các bóng đã cộng
   `effects_skipped` vẫn được tính (đúng như mã và test `shadow_then_paint_fallback_order_at_the_budget_edge` bậc
   `64 − 1`). Thêm hai lý do bỏ mới (không thấy, suy biến) vào cùng các tài liệu đó.

Để PM biết: ADR 4.2 liệt kê ba điều kiện bỏ; hai lý do thêm ở đây ("không thấy trên mọi đích", trùng kết quả culling
S-10; "suy biến", toạ độ hình không hữu hạn) nằm ngoài chữ ADR, không sửa ADR. Độ chính xác `f32` của hình RẤT lớn (toạ độ
cỡ `10^15`) là của chính instance hình (`rect.wgsl` vẽ hình cùng sai số), không thuộc bóng; test cực trị nới dung sai
theo đó. Chưa kiểm: WARP (CI Windows), cửa sổ thật, trình duyệt.

### 10.11 Thiết kế lại miền số sau Codex shadow-r3

Kết quả review: không chặn; ba mục nên sửa, một mục nhỏ, cả bốn đã kiểm trên mã thật và đúng (`x + 40` làm tròn về
`x = 2^60` trong `f64` ở `plan_shadow`; nhánh cắt hạ bán kính `2^20 → 2^19`; `.fold(0.0, f64::max)` bỏ lọt NaN; câu
"hình vẫn vẽ" ở đầu `gpu/draw.rs`). Ba vòng cùng một loại (tràn/độ chính xác ở giá trị cực lớn), nên theo quy tắc của
PM: thiết kế lại miền số, không vá từng ca. Mục 10.10 (phân loại Ngoài/Phủ kín/Cắt, vùng cắt `C`, giới hạn xấp xỉ
`ρ > 2^19`) được THAY bằng mục này.

**Thiết kế** (`gpu/shadow.rs`, rustdoc của `plan_shadow`):

1. Kẹp: σ px vào `[0, 2^16]`; `d = offset × scale`, `s = spread × scale` (tích hai `f32`, chính xác trong `f64`) vào
   `[−2^16, 2^16]`, TRƯỚC mọi phép hình học. Ảnh là ảnh đúng của tham số đã kẹp.
2. Miền của hình: instance `f32` của hình (`rect × scale`), bán kính, viền hữu hạn và `|x|, |y|, |x + w|, |y + h| <=
   2^24` px; ngoài miền ⇒ `Skip::OutOfDomain`: bỏ bóng, `effects_skipped += 1` (không góp vào `drop_mark`: chỉ phụ thuộc
   list và scale). Gộp luôn lý do cũ "suy biến" (không hữu hạn) vào nhóm này, nên hình suy biến nay CŨNG được đếm.
3. Lượng tử: `x, y, w, h, r, d, s` làm tròn về bội gần nhất của `2^-32` px (nửa ra xa 0) thành `i64`. Mọi `f32` từ
   `2^-9` trở lên đã là bội của `2^-32`, nên chỉ toạ độ hình dưới `2^-9` px và tích tham số có bit dưới `2^-32` bị đổi,
   tối đa `2^-33` px. Đây là phép làm tròn DUY NHẤT trước bước mã hoá.
4. Hình học bằng số nguyên (chính xác, thứ tự cộng không ảnh hưởng): gốc `x + d − g` và cỡ `w + 2g` (`g = s` ngoài,
   `−s` trong; tính gốc và cỡ trước, không dựng hai biên rồi trừ); bán kính kép `2ρ = min(2·max(r + g, 0), cạnh ngắn)`.
5. Cỡ `<= 0`: ngoài ⇒ `Skip::Empty` (ADR 4.2 (2)); trong ⇒ lỗ rỗng `[0, 0, 0, 0]`.
6. Mã hoá: `f32` làm tròn đúng của `u · 2^-32` (`i64 as f32`, chia luỹ thừa 2); `ρ = f32(2ρ) / 2 <= min(rộng, cao)/2`.

XOÁ (đơn giản hoá, `gpu/shadow.rs` +138/−203 dòng): vùng cần đúng `N`, phân loại Ngoài/Phủ kín/Cắt, vùng cắt `C`, hạ
bán kính, `FAR_MIN_PX`/`FAR_MAX_PX`/`MARGIN_*`/`PIXEL_BOUND_PX`, `fit`, `rounded_contains`, `intersect`, `outset`,
`as_rect`. Lý do: trong miền, hình bóng có toạ độ `< 2^26` px nên mã hoá thẳng được; bóng ngoài xa mọi đích có quad
ngoài clip (culling, không instance, không đếm: kết quả thấy được như cũ); lỗ ở xa hay phủ kín cho mặt nạ bão hoà trong
shader. `plan_shadow` trả `Result<ShadowGeometry, Skip>`; `Skip::counted()` chỉ đúng với `OutOfDomain`.

**Bất biến và chứng minh** (đơn vị lưới `2^-32` px):

| Đại lượng | Cận (px) | Cận (đơn vị) |
|---|---|---|
| `\|x\|, \|y\|, \|x + w\|, \|y + h\|` | `<= 2^24` | `<= 2^56` |
| `w, h` | `<= 2^25` | `<= 2^57` |
| `r` (kẹp nửa cạnh ngắn) | `<= 2^24` | `<= 2^56` |
| `\|d\|, \|s\|`, σ (đã kẹp) | `<= 2^16` | `<= 2^48` |
| gốc `\|x + d − g\|` | `<= 2^24 + 2^17` | `< 2^57` |
| cỡ `\|w + 2g\|`, `2·\|r + g\|` | `<= 2^25 + 2^17` | `< 2^58` |

(a) Lượng tử chính xác: số vào có `|v| <= 2^25` (kiểm trước), `v · 2^32` là nhân luỹ thừa 2 (không làm tròn,
`<= 2^57`), `f64::round` chính xác, số nguyên `<= 2^57` đổi sang `i64` chính xác. (b) Mọi trung gian `< 2^58 < 2^63`:
không tràn, mọi phép chính xác. (c) Mã hoá: `< 2^26` px nên hữu hạn trong `f32`, bước `f32` ở đó `<= 4` px, cùng cỡ
sai số của chính `rect.wgsl` khi vẽ hình tới `2^24` px; `u ≠ 0` cho `|u · 2^-32| >= 2^-32`, không dưới chuẩn. Vậy mỗi số
hình học của instance là `f32` làm tròn đúng của giá trị chính xác trên tham số đã kẹp và lượng tử.

**Bảng ngữ nghĩa** (kiểm từ trên xuống; thay bảng ở 10.10):

| Điều kiện | Kết quả |
|---|---|
| alpha `<= 0` hoặc NaN | bỏ, không đếm (ADR 4.2 (1)) |
| σ px `< 0,25`, offset `= 0`, spread `<= 0` | bỏ, không đếm (ADR 4.2 (3)) |
| hình ngoài miền (không hữu hạn, hoặc vượt `±2^24` px) | bỏ, ĐẾM `effects_skipped` |
| `\|offset\|`, `\|spread\|`, σ px `> 2^16` | kẹp về `±2^16` px rồi đi tiếp bảng |
| ngoài: `T` rỗng (`w + 2s <= 0` hoặc `h + 2s <= 0`) | bỏ, không đếm (ADR 4.2 (2)) |
| trong: `H` rỗng (`w − 2s <= 0` hoặc `h − 2s <= 0`) | vẽ: lỗ rỗng, màu `· K` |
| còn lại | vẽ `T`/`H` chính xác (không cắt, không xấp xỉ); quad ngoài clip ⇒ culling |

Đổi hành vi so với 10.10: (1) tham số vượt `2^16` px nay bị kẹp (trước: tính đúng bằng `f64` hoặc xấp xỉ); ca Codex r2
(a) (offset `2^127`, spread `f32::MAX`) nay cho `T` có mép trái ở `x = 10` thay vì phủ kín; (2) hình vượt `2^24` px hay
không hữu hạn: bỏ và đếm (trước: vẽ, hoặc bỏ không đếm khi không hữu hạn); (3) bóng ngoài xa mọi đích: `plan_shadow`
trả `Ok`, culling bỏ quad (kết quả thấy được như cũ: không vẽ, không đếm); (4) lỗ ở xa: mã hoá `H` thật thay vì
`[0, 0, 0, 0]` (cùng ảnh: mặt nạ bão hoà 0). `shadow.wgsl`, `rect.wgsl`, `paint_rect.wgsl` không đổi; instance 96 B; `Primitive` 112 B (V-C);
`N = 8`; golden GPU không đổi.

**Test** (CPU, mọi job CI; số đo trên home1):

- Oracle chính xác `oracle` (`gpu/shadow/tests.rs`), độc lập với mã của `plan_shadow`: đọc bit `f32` (dấu, mũ, định
  trị) thành số nhị phân `m · 2^e` trong `i128`, nhân `offset × scale` trên số nguyên, kẹp và kiểm miền bằng so sánh
  nguyên, lượng tử bằng dịch bit (nửa ra xa 0), dựng HAI BIÊN theo định nghĩa (khác cách `plan_shadow` tính gốc rồi cỡ),
  làm tròn đúng về `f32` bằng `i128 as f32`. `agrees`: cùng lý do bỏ, hoặc cùng từng số hình học (`==`, không dung
  sai), màu lệch `<= 1e-5`.
- `plan_matches_the_exact_oracle_in_the_domain` (E-i): 12.000 ca trong miền (hình hai biên log-đều `[2^-12, 2^24)` px,
  hình dài tới `2^25` px vắt qua gốc, hình xa gốc với offset kéo về gần gốc, tham số log-đều `[2^-30, 2^16]` px và đúng
  cận, ca HOÀ spread `±w/2`, `±h/2`, `−r` trên hình nguyên). Khớp oracle ở mọi ca; không ca nào ngoài miền hay chạm kẹp.
  Đo: vẽ 10.594 (cắt qua 3.666, xa vùng vẽ 3.516, hình ngoài mọi đích 1.676, lỗ rỗng 1.120, phủ kín 616), bỏ `Empty`
  1.180, `Identity` 226; pixel bão hoà 1: 8.527, bão hoà 0: 49.755, chính xác 4.652, không biết 630; lệch lớn nhất
  0,033/255 ở 10.406 pixel dung sai `<= 3/255`.
- `out_of_domain_inputs_follow_the_table` (E-ii): 12.000 ca (tham số và hình tới `f32::MAX` cả dấu, sát cận `2^24`,
  vượt cận kẹp, NaN/±∞ ở từng trường, alpha NaN). Không panic, khớp oracle ở mọi ca, instance hữu hạn. Đo: bỏ
  `OutOfDomain` 4.885, `Empty` 938, `Transparent` 135; vẽ 6.042 (chạm kẹp 1.721); lệch lớn nhất 0,018/255 ở 15.134 pixel
  dung sai `<= 3/255`.
- Cả hai: mỗi kênh của mô hình `f32` của shader phải hữu hạn TRƯỚC khi tính lệch (`channel_error`); thất bại in seed,
  ca, pixel. Sàn số ca từng loại.
- Ca cố định, kỳ vọng tính tay: `codex_r3_far_shape_with_a_cancelling_offset` ((a) `x = 2^60`, offset `−2^60` ⇒
  `OutOfDomain` cả hai loại; (b) `x = 2^23`, offset `−2^23` ⇒ kẹp ⇒ `T` ở `2^23 − 2^16`; (c) `x = 2^16`, offset `−2^16`
  ⇒ `T = [0, 0, 40, 40]`, shader 1 ở giữa, 0 cách mép 6,5 px; (d) hình `x = 2^24` rộng 0, spread `2^-30` ⇒ `T` rộng
  `2^-29`: bẫy "dựng hai biên bằng `f64` rồi trừ"); `codex_r3_huge_spread_keeps_its_radius` (spread `2^20`, offset
  786.432 ⇒ kẹp ⇒ `T = [0, 0, 131.092, 131.092]`, bán kính 65.536, độ phủ 0 ở (32,5; 32,5), 1 ở (65.535,5; 10,5); biến
  thể spread `2^14`, offset 12.288 ⇒ `T = [−4.096, −4.096, 32.788, 32.788]`, bán kính 16.384; hình tròn đường kính
  `2^21` giữ bán kính `2^20`); `codex_r2_extreme_offsets_draw_the_clamped_shadow` (sửa theo kẹp, kỳ vọng tính tay);
  `skip_conditions_follow_the_adr` (thêm lý do từng ca, kẹp, 8 ca biên miền).
- `shader_model_matches_the_f64_model_on_random_cases`: kiểm từng kênh hữu hạn (Codex r3 #3).
- GPU (`offscreen/shadow_tests.rs`): `shapes_outside_the_domain_skip_their_shadows_and_count` (hình `2^23` dp ở scale 2:
  hai bóng bỏ, `effects_skipped` +2 ở `FrameStats` và `Diagnostics`, `shadows` 0, `shadow_budget_fallbacks` không đổi,
  ảnh bằng list không bóng; scale 1 trong miền: không đếm). `huge_spread_draws_like_a_large_spread` giữ nguyên kỳ vọng
  (sửa rustdoc).

**Đột biến** (sed trên bản chép ở home1, `cargo test -p macon-engine --lib gpu::shadow::`; gốc 17/17 xanh):

| Đột biến | Test đỏ |
|---|---|
| M1 bỏ kẹp tham số | 6: `codex_r3_far_…`, `codex_r2_…`, `codex_r3_huge_…`, `huge_spread_…`, `skip_conditions_…`, `out_of_domain_…` |
| M2 bỏ kiểm miền hình (`SHAPE_BOUND_PX = 1e300`) | 3: `codex_r3_far_…`, `out_of_domain_…`, `skip_conditions_…` |
| M3 hạ bán kính về `<= 2^19` (nhánh cắt cũ) | 2: `codex_r3_huge_…`, `plan_matches_…_in_the_domain` |
| M4 dựng hai biên bằng `f64` rồi trừ | 2: `codex_r3_far_…` (ca d), `out_of_domain_…` |

"Đảo thứ tự cộng" không còn là đột biến có nghĩa: cộng số nguyên chính xác nên mọi thứ tự cho cùng kết quả; M4 là dạng
có nghĩa của nó.

**Bác bỏ / làm rõ so với yêu cầu của PM** (để PM quyết):

1. "Với `|hình| <= 2^24` và tham số `<= 2^16` thì `f64` tính chính xác tuyệt đối" không đúng: cận trên không đủ, cần
   cả bước nhỏ nhất. Phản ví dụ (ca d ở trên): `x = 2^24` px, `s = 2^-30` px; `x ± s` cần 55 bit có nghĩa nên `f64` làm
   tròn cả hai biên về `2^24`, hình bóng rộng `2^-29` thành rộng 0 và bị bỏ. Vì vậy dùng lưới `2^-32` px (bước 3).
2. Kỳ vọng "`x = 2^23`, `w = 40`, offset `−2^23` ⇒ biên `[0, 40]`" mâu thuẫn quy tắc B: offset `2^23` px bị kẹp về
   `2^16`. Cài theo quy tắc B (`T` ở `2^23 − 2^16`); biến thể `[0, 40]` dùng `x = 2^16`.
3. "Kẹp BẢO TOÀN ngữ nghĩa" chỉ đúng một phần. Với hình tới `2^24` px, kẹp `2^16` đổi ảnh khi: spread bóng trong ở
   giữa `2^16` và nửa cạnh ngắn của hình rộng hơn `2^17` px (lỗ không còn rỗng); offset `>= 2^16` không còn chắc đẩy bóng
   ra ngoài mọi đích (hình ở `x = −100` px, offset `f32::MAX` ⇒ `T` ở `65.436` px); spread và offset cùng rất lớn (ca
   r2 (a)). Ngữ nghĩa công bố là "bóng đúng của tham số đã kẹp" (như kẹp σ 64 dp). Nếu muốn kẹp không đổi ảnh khi chỉ
   một tham số lớn: spread `±2^25`, offset `±2^26` (vẫn trong `i64` với lưới `2^-32`); cặp spread/offset cùng lớn thì
   không kẹp độc lập nào giữ được.
4. Ngoài cắt xấp xỉ, xoá luôn phân loại Phủ kín/Ngoài (thừa trong miền mới, xem trên).

**Để PM cập nhật ADR 0019 4.2** (ngoài chữ ADR, không sửa ADR ở đây): lý do bỏ mới "hình ngoài miền" (`±2^24` px hoặc
không hữu hạn) ĐƯỢC ĐẾM `effects_skipped` (đúng câu "bỏ khi và chỉ khi vùng bóng chắc chắn rỗng": hình ngoài miền
không chắc rỗng nên là phương án lùi); kẹp `offset`/`spread`/σ `±2^16` px lúc vẽ; lý do "không thấy trên mọi đích" của
10.10 không còn ở `plan_shadow` (culling lo). Không thêm lỗi hay trường công khai.

Chưa kiểm: WARP (CI Windows), cửa sổ thật, trình duyệt; GPU thật với hình gần `2^24` px (chỉ mô hình `f32` của shader,
dung sai nới theo bước `f32`); M4 chỉ bị bắt bởi ca cố định và test ngoài miền, test ngẫu nhiên trong miền không bắt (sai
`f64` dưới bước `f32` của instance).

### 10.12 Thu hẹp miền theo ngân sách mã hoá `f32` sau Codex shadow-r4

Kết quả review: một chặn, một nhỏ; cả hai đã kiểm trên mã thật và đúng. (1) Miền cũ nhận hình `x = −2^24`, rộng `2^24`
với `offset.x = 0,5`: hình học số nguyên cho gốc bóng `−16.777.215,5`, nhưng `px()` mã hoá thành `−16.777.216` (bước `f32`
ở `[2^23, 2^24)` là 1 px, ở `2^24` là 2 px; làm tròn về số chẵn), rộng vẫn `2^24`: mép phải mã hoá ở 0 thay vì 0,5.
Nguyên nhân gốc: miền `±2^24` px quá rộng cho instance `f32`; phần đúng của lưới số nguyên bị phá ở bước mã hoá. (2) SDK
gọi bước nhảy ≈ 21/255 ở ngưỡng σ là "đo được" trong khi test viện dẫn gọi `model::fragment` (mô hình CPU).

**Quyết định PM, đã cài** (phần cuối của thiết kế miền, không vá từng ca): thu hẹp miền theo ngân sách sai số của mã
hoá. Hằng ở MỘT chỗ (`gpu/shadow.rs`): `SHAPE_DOMAIN_PX = 2^15`, `PARAM_CLAMP_PX = 2^14`. Mục 10.11 giữ nguyên các bước
(kẹp, miền, lượng tử, hình học số nguyên, rỗng, mã hoá) và oracle; chỉ đổi các cận dưới đây.

| | 10.11 (cũ) | 10.12 (mới) |
|---|---|---|
| Biên hình `\|x\|, \|y\|, \|x + w\|, \|y + h\|` | `<= 2^24` px | `<= 2^15` px (32.768) |
| Cỡ hình `w, h` | `<= 2^25` px (hệ quả) | `<= 2^15` px (kiểm riêng, xem bác bỏ 1) |
| Kẹp `offset`, `spread`, σ | `±2^16` px | `±2^14` px (16.384) |
| Số hình học của hộp bóng (gốc, cỡ, `2ρ`) | `< 2^26` px | `<= 2^16` px |
| Sai số mã hoá mỗi số | tới 4 px | `<= 2^-9` px (0,0020) |
| Trung gian `i64` (đơn vị `2^-32` px) | `< 2^58` | `<= 2^49` |

**Bất biến và chứng minh** (đơn vị lưới `2^-32` px; thay bảng của 10.11):

| Đại lượng | Cận (px) | Cận (đơn vị) |
|---|---|---|
| `\|x\|, \|y\|, \|x + w\|, \|y + h\|` | `<= 2^15` | `<= 2^47` |
| `w, h` | `<= 2^15` | `<= 2^47` |
| `r` (kẹp nửa cạnh ngắn) | `<= 2^14` | `<= 2^46` |
| `\|d\|, \|s\|`, σ (đã kẹp) | `<= 2^14` | `<= 2^46` |
| gốc `\|x + d − g\|` | `<= 2^15 + 2^14 + 2^14 = 2^16` | `<= 2^48` |
| cỡ `\|w + 2g\|`, `2·\|r + g\|`, `2ρ` | `<= 2^15 + 2^15 = 2^16` | `<= 2^48` |

(a) Lượng tử chính xác: số vào `|v| <= 2^15` (kiểm trước), `v · 2^32 <= 2^47` là nhân luỹ thừa 2, `f64::round` và đổi
sang `i64` chính xác. (b) Mọi trung gian `<= 2^49 < 2^63`: không tràn, mọi phép chính xác. (c) Mã hoá: mỗi số hình học
của hộp bóng có độ lớn `<= 2^16` px; bước `f32` trên `[2^15, 2^16)` là `2^-8` px (nhỏ hơn ở độ lớn nhỏ hơn), `2^16`
biểu diễn đúng, nên làm tròn mã hoá `<= 2^-9` px mỗi số; `ρ = f32(2ρ)/2` lệch `<= 2^-10` px. Một biên của hộp đã mã hoá
(`x + w`) là tổng hai số đã làm tròn nên lệch `<= 2^-8` px. (d) Sai số độ phủ do mã hoá: dời một cạnh `e` px đổi mặt nạ
mờ `<= e · max φ_σ = e / (σ√(2π))`; σ `>= 0,25` px (`SIGMA_IDENTITY_PX`) nên `<= 1,6 e`; bóng sắc (`clamp(0,5 − sdf)`) độ
dốc 1/px. Vậy: một số lệch `2^-9` px ⇒ độ phủ `<= 2^-9 · 1,6 = 0,0031` (0,8/255, đúng số của PM); một biên (`2^-8` px)
⇒ `<= 0,0063` (1,6/255); cận thô cộng hai trục (pixel ở góc, σ = 0,25 px) ⇒ `<= 0,0125` (3,2/255); σ = 1 px ⇒ một
biên `<= 0,4/255`. Chưa gồm làm tròn `f32` của phép tính trong shader (cùng độ lớn): test GPU đo tổng.

Ngữ nghĩa công bố (rustdoc `BoxShadow`, SDK mục 4 "Bóng", RELEASE_NOTES): "bóng đúng của tham số đã kẹp (`±2^14` px);
hình có biên ngoài `±2^15` px hay rộng/cao quá `2^15` px bị bỏ bóng và đếm `effects_skipped`; mỗi số lệch tối đa
`2^-9` px". Giữ nguyên: lưới `i64`, không nhánh cắt, `N = 8`, `shadow.wgsl`, `rect.wgsl`, `paint_rect.wgsl` (không đổi
byte), instance 96 B, `Primitive` 112 B (V-C), golden alpha 0 (không ảnh golden nào đổi).

**Test** (CPU mọi job CI; GPU lavapipe ở home1/CI; số đo home1):

- `codex_r4_offset_survives_the_f32_encoding` (mới): đúng ca Codex ở miền cũ (`x = −2^24`, rộng `2^24`) nay
  `OutOfDomain` (đếm); cùng ca ở cận mới (`x = −2^15`, rộng `2^15`, `offset.x = 0,5`), σ 0; 0,25; 1 px, ngoài và trong:
  gốc `−32.767,5`, mép phải đã mã hoá 0,5 (trần `2^-9`); mô hình shader, bóng sắc: pixel 0 độ phủ 0,5, pixel 1 độ phủ 0.
- `domain_boundaries_encode_on_the_grid` (mới): 6.048 ca biên (hình biên `±2^15`, cỡ `2^15`, phần lẻ `2^-9`; offset,
  spread `±2^14` và ngay trong cận với phần lẻ lẻ `2^-10`; σ 0,25 và 1 px; scale 1 và 2; ngoài và trong), vẽ 5.264. Khớp
  oracle chính xác; sai số mã hoá so lưới tối đa **đúng `2^-9` px** mỗi số và **`2^-8` px** mỗi biên (cận chặt), số mã
  hoá lớn nhất đúng `2^16` px.
- `plan_matches_the_exact_oracle_in_the_domain` và `out_of_domain_inputs_follow_the_table`: bộ sinh theo miền mới (hai
  biên log-đều `[2^-12, 2^15)` px, cùng dấu khi cỡ vượt `2^15`; hình dài `[4·10^3, 2^15)` px; ca sát cận `±2^15` px cộng/
  trừ bội `2^-7` dp; tham số vượt cận từ `2^14` px). THÊM: mọi ca được vẽ, hình học đã mã hoá lệch lưới `<= 2^-9` px mỗi
  số và `<= 2^-8` px mỗi biên. Phân loại vị trí (chỉ để đếm độ phủ của bộ sinh) nay so đích `[0, 2^14]²` vì với miền mới
  hình bóng luôn trong `±2^16`, loại "xa vùng vẽ `[−2^16, 2^16]²`" không còn xảy ra. Đo: trong miền vẽ 10.423 (cắt qua
  3.313, xa vùng vẽ 3.387, hình ngoài mọi đích 1.905, lỗ rỗng 1.307, phủ kín 511), chạm kẹp 0, mã hoá lệch tối đa
  `1,953·10⁻³` px (`2^-9`) mỗi số, `3,906·10⁻³` (`2^-8`) mỗi biên, lệch shader tối đa 0,031/255 ở 14.374 pixel dung sai
  `<= 3/255`; ngoài miền: bỏ `OutOfDomain` 5.753, `Empty` 852, `Transparent` 129, vẽ 5.266 (chạm kẹp 1.704), mã hoá lệch
  tối đa `2^-9` / `3,875·10⁻³` px, lệch shader tối đa 0,026/255 ở 14.646 pixel dung sai `<= 3/255`.
- Ca cố định cũ cập nhật theo cận mới, kỳ vọng tính tay: `skip_conditions_follow_the_adr` (kẹp `2^14`, tham số đúng cận
  và vừa vượt cận, σ kẹp ở scale 512, 12 ca biên miền gồm cỡ `2^15 + 2^-8` với hai biên trong miền và ca Codex r4 cũ);
  `codex_r2_extreme_offsets_draw_the_clamped_shadow` (`T = [10, −16.374, 32.808, 32.798]`, bán kính 16.390);
  `codex_r3_far_shape_with_a_cancelling_offset` ((b) `x = 2^15 − 40` ⇒ `T` ở `2^14 − 40`; (c) `x = 2^14`; (d) bẫy hai
  biên ở `x = 2^15`, nay là bẫy `f32`); `codex_r3_huge_spread_keeps_its_radius` (`T` cỡ `20 + 2^15`, bán kính `2^14`;
  biến thể spread `2^13`; hình tròn đường kính `2^15`); `huge_spread_is_clamped_to_the_saturated_geometry`.
- GPU (`offscreen/shadow_tests.rs`): `large_shapes_at_the_domain_edge_match_the_reference` (mới; ảnh lavapipe so CPU-REF
  trên hình học `f64` chính xác của tham số): ca Codex ở cận mới σ 0; 0,25; 1 px; offset đúng cận `2^14`; spread đúng cận
  `2^14`; trục y; rect bo góc rộng `2^15` ngoài và trong σ 0,25 và 1 px. Đo: lệch tối đa 1/255 (ngưỡng 3/255 sắc, 6/255
  bo góc). `shapes_outside_the_domain_skip_their_shadows_and_count`: hình `2^14 − 10` dp (ngoài miền ở scale 2, trong
  miền ở scale 1).

**Đột biến** (script ngoài repo trên bản chép ở home1, `cargo test -p macon-engine --lib shadow`, gồm cả test GPU bóng):

Gốc: 73/73 xanh.

| Đột biến | Test đỏ |
|---|---|
| M1 bỏ kẹp tham số (`PARAM_CLAMP_PX = 1e30`) | 8: `codex_r2_…`, `codex_r3_far_…`, `codex_r3_huge_…`, `huge_spread_is_clamped_…`, `out_of_domain_…`, `plan_matches_…_in_the_domain`, `skip_conditions_…`, GPU `huge_spread_draws_…` |
| M2 bỏ kiểm miền (`SHAPE_DOMAIN_PX = 1e300`) | 6: `codex_r3_far_…`, `codex_r4_…`, `out_of_domain_…`, `plan_matches_…_in_the_domain`, `skip_conditions_…`, GPU `shapes_outside_the_domain_…` |
| M3 hạ `2ρ` về `<= 2^14` | 6: `codex_r2_…`, `codex_r3_huge_…`, `domain_boundaries_…`, `out_of_domain_…`, `plan_matches_…_in_the_domain`, `skip_conditions_…` |
| M4 hai biên bằng `f64` rồi trừ | 0: đột biến tương đương (chính xác trong miền mới, bác bỏ 3) |
| M4f hai biên bằng `f32` rồi trừ | 5: `codex_r3_far_…` (ca d), `domain_boundaries_…`, `f64_model_matches_…`, `out_of_domain_…`, `plan_matches_…_in_the_domain` |
| M5 miền hình `2^24` (miền cũ) | 5: `codex_r4_…`, `out_of_domain_…`, `plan_matches_…_in_the_domain`, `skip_conditions_…`, GPU `shapes_outside_the_domain_…` |
| M6 miền hình `2^20` | 4: `out_of_domain_…`, `plan_matches_…_in_the_domain`, `skip_conditions_…`, GPU `shapes_outside_the_domain_…` |
| M7 kẹp `2^16` (cận cũ) | 7: `codex_r2_…`, `codex_r3_far_…`, `codex_r3_huge_…`, `huge_spread_is_clamped_…`, `out_of_domain_…`, `plan_matches_…_in_the_domain`, `skip_conditions_…` |
| M8 bỏ cận cỡ (`w, h <= 2^16` như trước) | 2: `out_of_domain_…`, `skip_conditions_…` |

**Bác bỏ / làm rõ so với yêu cầu của PM** (để PM quyết):

1. Hệ quả (c) "mọi cạnh/góc/bán kính của hộp bóng có `|giá trị| < 2^16`" KHÔNG đúng với riêng (a) + (b). Instance mã
   hoá CỠ, không mã hoá biên phải: với `|x|, |x + w| <= 2^15` thì `w` tới `2^16`, cộng `2g` tới `2^15` cho cỡ hộp bóng tới
   `1,5 · 2^16`, nơi bước `f32` là `2^-7` px (sai số mã hoá `2^-8`, gấp đôi ngân sách). Ví dụ: `x = −2^15`, `w = 2^16`,
   spread `2^14`. Không có cận kẹp nào cứu được (cỡ `2^16` đã chạm trần trước khi cộng spread). Đã cài thêm điều kiện
   NHỎ NHẤT giữ (c): cỡ hình `w, h <= 2^15` (hình rộng hơn bị bỏ bóng, đếm, như hình ngoài miền). Mất: hình có biên trong
   `±2^15` nhưng rộng trong `(2^15, 2^16]` px (vắt qua gốc, rộng hơn 8 màn hình 4K). Phương án khác (để PM chọn nếu muốn):
   miền biên `2^14` và kẹp `2^14` (`S + C <= 2^15`) không cần điều kiện cỡ riêng nhưng thu miền còn một nửa. Đột biến M8
   (bỏ điều kiện cỡ) đỏ.
2. Số 0,8/255 của (d) là sai số của MỘT số mã hoá. Biên xa của hộp (`x + w`) cộng hai số đã làm tròn nên tới `2^-8` px
   (1,6/255); cận thô cộng hai trục ở góc tới 3,2/255 khi σ = 0,25 px. Test đo được cận chặt `2^-9` / `2^-8` đúng như
   chứng minh; ảnh GPU ở cận miền lệch tối đa 1/255.
3. M3 (hạ bán kính về `<= 2^19`) và M4 (dựng hai biên bằng `f64` rồi trừ) không còn là đột biến có nghĩa trong miền
   mới: bán kính `<= 2^15` không bao giờ chạm `2^19`; với số `<= 2^16` px trên lưới `2^-32` (49 bit) `f64` tính hai biên
   chính xác. Đã chạy lại dạng có nghĩa: M3 hạ `2ρ` về `<= 2^14`, M4f dựng hai biên bằng `f32` rồi trừ.

Chưa kiểm: WARP (CI Windows) với test mới, cửa sổ thật, trình duyệt; GPU thật (không RTX theo lệnh). Sai số làm tròn
`f32` của phép tính trong shader chỉ có cận đo (test GPU và mô hình `f32` của shader), không có chứng minh.

## 11. Kết quả SHADOW-b (2026-12-16)

Nhánh `feat/wp-shadow-b` tách từ `origin/main` `4237797` (đã có SHADOW-a, PR #132). Không đổi API công khai, không đổi
hành vi vẽ: `git diff --stat 4237797 HEAD -- crates/macon-engine/src` chỉ có `gpu/mod.rs` (một `pub(crate) use` dưới
`#[cfg(test)]` cho mô hình CPU), `offscreen.rs` (khai báo module test) và tệp test mới. Mọi build/test/bench chạy trên
home1 qua `remote-check.sh` (adapter `llvmpipe (LLVM 15.0.7, 256 bits)`); máy dev chỉ chạy `cargo fmt`, `python tools/…`,
`git`.

### 11.1 Ngẫu nhiên GPU 2.000 ca (4.4)

`src/offscreen/shadow_random_tests.rs`, test `offscreen::shadow_random_tests::random_shadows_match_the_reference`
(binary `lib`: chạy trong `cargo test --workspace` và job gpu-linux `cargo test -p macon-engine --lib`, không thêm
`GPU_TESTS`). Seed `0x5eed00195ad0b002`, 500 ca × 4 scale (1; 1,25; 1,5; 2), mỗi ca một ô 24 dp bọc `ClipGroup`, mỗi scale
vẽ hai lần: nền đục và nền trong suốt (alpha 0). Miền theo 10.12: hình `±2^15` px, `w, h <= 2^15`, tham số kẹp `±2^14`,
`N = 8`. Tham chiếu độc lập với `plan_shadow`/shader: hình học bóng dựng lại theo ngữ nghĩa công bố bằng CPU-REF
(`outer_shadow_shape`/`inner_hole_shape`, `f64`, hằng miền chép riêng trong test), mặt nạ mờ bằng mô hình `f64` 16 đoạn
(mọi ca, lưới bước 2 của ô) và bằng phép chập số `shadow_mask_numeric` của CPU-REF (MỌI pixel của ô, mọi ca có σ px = 0
hoặc trong `[0,5; 32]`, ít nhất 125 ca mỗi scale). Dung sai theo kế hoạch: 3/255 cho ca mà mọi hình/hình bóng/lỗ sắc, 6/255
cho ca có bo góc; nền trong suốt so alpha mọi pixel và RGB ở pixel có alpha kỳ vọng `>= 64/255`. Lỗi in seed, scale,
chỉ số ca, tham số; log giới hạn 16 pixel mỗi ca, 200 dòng cả test (`MACON_RANDOM_FULL_DIAG=1` in hết).

Gradient (kế hoạch 4.4: 1/4 hình gradient; thêm sau Codex shadowb-r1 ý 4, mục 11.8): 35 % số hình tô gradient tuyến
tính hoặc xuyên tâm, 2..6 stop tăng ngặt (hai stop liền kề cách ít nhất nửa bước đều), stop đục hoặc có alpha, `Clamp`
hoặc `Reflect` (gradient liên tục, không cần loại pixel gần điểm gián đoạn như `paint_random`; `Repeat` có bước nhảy nên
không dùng ở đây, đã có ở `paint_random`), `L` 10..100 dp, bán kính 5..120 dp quanh ô. Tham chiếu: màu
`LinearGradient::sample`/`RadialGradient::sample` tại tâm pixel, viền trộn premultiplied như `fs_paint`, bóng như hình
màu đặc. Sàn trong test: số hình gradient `>= 1/4` số hình (assert), và sàn riêng cho tuyến tính, xuyên tâm, gradient có
bóng ngoài, có bóng trong, có viền, có stop alpha `< 1`.

Phát hiện mất bóng (Codex shadowb-r1 ý 5, mục 11.8): mỗi ca phải có ít nhất một pixel được so mà tín hiệu bóng (kênh lệch
nhiều nhất giữa tham chiếu có bóng và không bóng, nền đục) `> 2 ×` dung sai của ca: GPU bỏ mọi bóng của ca mà vẽ đúng hình
(lệch `<=` dung sai) thì pixel đó lệch quá dung sai. Thêm: ít nhất một bóng của ca có độ phủ `alpha · mặt nạ >= 1/255` ở
pixel được so (ngoài quad bóng dưới một mức, nên bóng đó chắc chắn có instance). Ca không đạt (hay có hình ngoài miền) sinh
lại từ cùng luồng seed, có đếm, tối đa 64 lần. Mỗi khung: `FrameStats::shadows` nằm trong `[tổng bóng chắc chắn có
instance, tổng bóng không bị bỏ theo ADR]` (cận trên chưa trừ culling); `effects_skipped == 0` (không bóng hay gradient
nào lùi).

Lượt `shbfix1-rand1-1216` (cây `7e9fe2b`; lệnh `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D
warnings && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --exact
offscreen::shadow_random_tests::random_shadows_match_the_reference --nocapture`, `REMOTE_EXIT=0`): `ok`, 21,0 s cả test
(debug). 2.000 ca (778 lần sinh lại: 8 ngoài miền, 770 tín hiệu yếu, 0 không bóng chắc chắn có instance), 634.500 pixel
so với mô hình (248.712 có tín hiệu `> 2 ×` dung sai; ít nhất 1 mỗi ca, dư tối thiểu 1/255), 1.385 ca / 1.757.952 pixel so
với CPU-REF (615 ca ngoài khoảng σ, 0 ca CPU-REF từ chối), `FrameStats::shadows` 3.677 mỗi nền, trong `[3.284, 3.866]`.
Lệch tối đa thật (đơn vị 1/255):

| scale | nền đục: mô hình / CPU-REF | nền trong suốt: mô hình / CPU-REF | ca sắc (tối đa, đục / trong suốt) |
|---|---|---|---|
| 1 | 2 / 2 | 4 / 4 | 1 / 2 |
| 1,25 | 2 / 2 | 3 / 4 | 2 / 3 |
| 1,5 | 2 / 2 | 3 / 3 | 1 / 3 |
| 2 | 2 / 2 | 3 / 3 | 1 / 2 |

Ca sắc trên nền trong suốt ở 1,25× và 1,5× chạm đúng dung sai 3/255 (không vượt); các ca khác còn dư ít nhất 1/255.

Phủ (ca đã nhận, sàn kiểm trong test): 2.949 hình; **1.042 hình gradient (35,3 %; 525 tuyến tính, 517 xuyên tâm; 722
có bóng ngoài, 650 có bóng trong, 253 có viền, 664 có stop alpha `< 1`) trong 911 ca**; 782 ca nhiều hình; 547 ca miền lớn
(90 "rất lớn", 277 "xa kéo về", 180 "phủ ô"); 2.016 bóng ngoài, 1.850 bóng trong, 1.012 hình có cả hai; σ = 0: 385, dưới
ngưỡng: 435, mờ: 3.046, σ gán > 48 dp (kẹp 64): 96; spread dương 1.885, âm 1.063; 267 bóng có tham số vượt cận kẹp `2^14`
px; 389 lỗ rỗng; 1.909 hình bo góc; 691 có viền; nền hình trong suốt 951, đục 1.026; 216 ca sắc. Bộ sinh đổi (gradient,
luật tín hiệu) nên luồng seed khác lượt trước; lượt trước (`shb-rand4-1216`, chưa gradient, luật "khác ít nhất 1/255"):
2.000 ca, 442 lần sinh lại, lệch tối đa như bảng trên.

Không lộ lỗi bóng + gradient (bóng ngoài dưới hình gradient, bóng trong trên gradient): mọi pixel trong dung sai.

Sàn phủ đã bắt một lỗi của chính bộ sinh: nhóm "xa kéo về" đặt ô ở góc hộp bao của hình bóng `T`, nhưng bán kính của `T`
là `r + spread` (gần nửa cạnh khi spread lớn), nên góc đó trống và gần như mọi ca bị loại (lượt `shb-rand3`: 2 ca nhận).
Sửa bộ sinh (mép của `T` ở giữa cạnh kia rơi vào ô); không phải lỗi của bộ vẽ.

Khác kế hoạch 4.4: tệp ở `src/offscreen/` (cần mô hình và CPU-REF `pub(crate)` dưới `cfg(test)`), không ở
`tests/offscreen/`; σ log-đều `[0,25; 48]` dp (cộng 1/8 là 0, 1/8 dưới ngưỡng, 3 % gán `[48, 80]`) thay `[0,1; 12]`.
Gradient đủ 1/4 như kế hoạch (bản đầu SHADOW-b không có hình gradient; đã sửa).

### 11.2 Đột biến (4.5)

Kit `changes/WP-SHADOW-mutations/run.py`, bảng `changes/WP-SHADOW-mutations.md` (sinh từ log). 23 đột biến (H1–H19 của
kế hoạch, H16 tách a/b, thêm H20 cận kẹp `2^15`, H21 cận miền `2^14`, H22 bỏ bóng tín hiệu thấp), 48 lần chạy oracle dự
kiến: **48 `KILLED`**, 0 `SURVIVED`/`BUILD_ERROR`/`TIMEOUT`/`INFRA_ERROR`; nền 18 oracle `PASS`; `KIT_STATUS=0`,
`KIT_EXIT=0`, `REMOTE_EXIT=0` (lượt `shbfix1-mut1-1216`, sau Codex shadowb-r1: bộ phân loại hẹp, test ngẫu nhiên có
gradient và luật tín hiệu, lệnh giữ mã thoát của kit; mục 11.8). Test ngẫu nhiên là oracle dự kiến của 17 đột biến và
đỏ ở cả 17. Lượt đầu `shb-mut1-1216` cho 37 `KILLED` + 10 `INFRA_ERROR` (10 lần test đỏ thật qua `panic!` của hàm so
sánh mà bộ phân loại chép từ WP-GRAD không nhận); lượt `shb-mut2-1216` (47 `KILLED`) dùng bộ phân loại quá rộng (mọi
`panic!(` của tệp test) và lệnh trả mã của `cat`; cả hai thay bằng lượt trên (chi tiết ở đầu bảng).

Khác bảng kế hoạch 4.5 (oracle dự kiến ghi trong kit trước khi chạy): H5 chỉ dự kiến test ngẫu nhiên (không X11/golden
hình trong suốt); H16b là bộ đếm `budget_fallbacks` thay `drop_mark` (lùi bóng không đặt `drop_mark`: hình vẫn vẽ).

### 11.3 Damage và `R` (4.3)

Đã có từ SHADOW-a / Codex shadow-r1 (10.9), không thêm test: `shadow_changes_are_damaged_and_r_matches_direct` (lệnh rời:
đổi σ, offset, spread, màu, thêm/bỏ bóng ngoài/trong; `R` bằng bộ vẽ cờ tắt từng byte; damage phủ mọi pixel đổi),
`shadow_damage_through_segments_and_r_matches_direct` (segment: chỉ bóng đổi, thêm/bớt hình có bóng, bóng ↔ không bóng,
lặp lại, chỉ B đổi; `RenderPath::RetainedFull`, `R` hợp lệ, từng byte), `shadow_admission_sheds_r_first` (`R` bị thả khi
nhận chỗ cho bóng), `overlapping_shadowed_shapes_match_the_reference` (golden hai hình có bóng chồng nhau). Đột biến H17
(damage chỉ phủ hình) đỏ. **Chưa kiểm P/C** (chưa có, E-D3b).

### 11.4 Số đo

**(a) Đường không bóng: ABBA.** Script `changes/WP-SHADOW-perf/run.sh` + `parse.py` (quy tắc mục 5; sau Codex
shadowb-r1 ý 1 parser kiểm đủ vòng/lần chạy/số đo/dòng "khung cuối" và trả mã khác 0, `run.sh` chỉ ghi
`ABBA_STATUS=DONE` khi parser trả 0, mục 11.8; chạy lại parser mới trên log gốc của lượt cho đầu ra giống từng dòng,
số dưới đây không đổi). Lượt home1
`shb-perf1-1216` (2026-12-16), cây dựng NGOÀI repo: A = `git archive 9c47ee0` (mã engine trùng HEAD của nhánh: các
commit sau chỉ đổi `docs/`, `changes/`), B = `git archive 64be8e5` (main trước SHADOW-a), A' = `git archive 9c47ee0`.
24 vòng × 6 lần (2 A, 2 B, 2 A'), vòng chẵn A B B A, lẻ B A A B, A' chèn đối xứng xoay ba vị trí; mỗi lần
`frame_report overhead --software --rounds 2`, `taskset` 4 lõi cuối, `LP_NUM_THREADS=4`. `RUN_DONE status=0`,
`BENCH_RC=0`. loadavg 1 phút lúc bắt đầu 0,29 (5 phút: 3,07), sau bench 2,22, cuối lượt 3,84: home1 có tải khác trong
lúc đo (máy dùng chung), nên số dưới đây nhiễu hơn một máy rảnh.

| số đo | A/B chưa lọc: trung vị (IQR) | A/B đã lọc: trung vị, vòng còn | A/A' chưa lọc: trung vị (IQR; dải) | A/A' đã lọc: trung vị, vòng còn |
|---|---|---|---|---|
| render:Off p50 | +0,66 % (−0,46..+1,53) | +0,19 %, 11/24 | +0,13 % (−0,86..+1,21; −3,16..+6,49) | +0,13 %, 10/24 |
| render:Counters p50 | +0,81 % (−0,50..+1,83) | +0,90 %, 11/24 | +0,33 % (−1,25..+2,25; −3,15..+7,37) | −0,96 %, 12/24 |
| render:Timings p50 | +0,22 % (−0,60..+2,18) | +0,04 %, 9/24 | +0,01 % (−1,17..+2,26; −3,43..+6,74) | −0,45 %, 11/24 |
| render:GpuTimings p50 | −0,29 % (−1,47..+1,09) | −0,67 %, 8/24 | −0,19 % (−1,87..+1,32; −3,19..+5,30) | −0,24 %, 9/24 |
| encode:Timings p50 | +3,20 % (−1,47..+4,81) | +1,53 %, 4/24 | +0,10 % (−2,69..+2,42; −9,48..+8,13) | +0,11 %, 8/24 |
| encode:GpuTimings p50 | +1,34 % (−2,64..+5,48) | +1,30 %, 5/24 | −0,57 % (−3,59..+3,21; −8,70..+11,79) | +2,89 %, 8/24 |

Số ms (trung vị, A / B): render:Off 32,079 / 31,971 ms, encode:Timings 3,216 / 3,132 ms. Bảng đủ (dải, số vòng chậm hơn)
và số thô từng lần chạy: đầu ra của `parse.py --rows` trong log lượt (không commit; tái tạo bằng script).

Kết luận theo quy tắc đã đăng ký: trung vị đã lọc của mọi số đo `<= +2 %` (lớn nhất +1,53 %, `encode:Timings`, chỉ còn 4
vòng). Nhưng **home1 không phân giải được 2 %**: sàn A/A' rộng hơn 2 % (IQR chưa lọc của `render` rộng 2,1–3,5 điểm %,
dải tới +7,4 %; `encode` dải ±9–12 %), quy tắc 3 % loại 13–20 trong 24 vòng, và trung vị đã lọc A/A' của
`encode:GpuTimings` là +2,89 % dù A và A' cùng mã. Trung vị chưa lọc `encode:Timings` A/B +3,20 % nằm trong dải nhiễu
A/A' (−9,5..+8,1 %). Không nới ngân sách; cần máy rảnh hoặc GPU thật để nói chắc về 2 %.

Bằng chứng tất định (cùng lượt): ảnh `examples/screenshot --software` của A và B giống từng byte ở scale 1; 1,5; 2
(`SCREENSHOT_SAME`, sha256 `46b86bb0…`, `5c5ba35c…`, `d8cd69bd…`); dòng "khung cuối" của `FrameReport` giống nhau ở mọi lần
chạy A, A', B (`FRAME_COUNTERS_SAME=1`: 60 primitive, 1 lượt vẽ, 1 pass, 630.720 byte instance và tải lên);
`git diff --stat 64be8e5 HEAD` rỗng trên `rect.wgsl`, `paint_rect.wgsl`, `instance.rs`, `paint.rs`; khung không bóng không
tạo pipeline/buffer bóng (`counters_add_one_buffer_and_ninety_six_bytes_per_shadow`, cổng). Mã đường không bóng KHÔNG
đứng yên từng byte: `draw.rs`, `batch.rs`, `pipeline.rs` có đổi ở SHADOW-a (nhánh rẽ cho bóng), nên ABBA là bằng chứng duy
nhất về thời gian.

**(b) `frame_report shadow`** (cùng lượt, A, cùng 4 lõi; **lavapipe/llvmpipe, KHÔNG phải ms GPU thật**). 200 khung đo sau
5 khung khởi động, mức `GpuTimings`, scale 1, ghép mẫu theo `attempt_id`; không cảnh nào có khung lùi hay thiếu mẫu:

| cảnh | đích | lượt vẽ | bóng/khung | byte instance | GPU p50 / p95 ms | CPU encode+upload p50 / p95 ms |
|---|---|---:|---:|---:|---|---|
| 100 thẻ 300 × 200 dp không bóng | 1920 × 1080 | 1 | 0 | 6.400 | 19,764 / 27,765 | 0,070 / 0,104 |
| 100 thẻ bóng ngoài σ 16 dp | 1920 × 1080 | 200 | 100 | 16.000 | 523,379 / 540,340 | 0,268 / 0,326 |
| 100 thẻ bóng trong σ 16 dp | 1920 × 1080 | 200 | 100 | 16.000 | 346,467 / 366,419 | 0,257 / 0,317 |
| 100 thẻ ngoài + trong | 1920 × 1080 | 201 | 200 | 25.600 | 850,151 / 868,276 | 0,288 / 0,339 |
| 1 bóng ngoài toàn màn hình | 1920 × 1080 | 2 | 1 | 160 | 74,566 / 80,460 | 0,057 / 0,081 |
| 1 bóng trong toàn màn hình | 1920 × 1080 | 2 | 1 | 160 | 80,523 / 85,024 | 0,058 / 0,076 |
| 100 thẻ không bóng | 2560 × 1440 | 1 | 0 | 6.400 | 20,199 / 21,206 | 0,092 / 0,116 |
| 100 thẻ bóng ngoài σ 16 dp | 2560 × 1440 | 200 | 100 | 16.000 | 522,981 / 540,805 | 0,293 / 0,338 |
| 100 thẻ bóng trong σ 16 dp | 2560 × 1440 | 200 | 100 | 16.000 | 347,300 / 366,148 | 0,286 / 0,332 |
| 100 thẻ ngoài + trong | 2560 × 1440 | 201 | 200 | 25.600 | 849,672 / 869,135 | 0,313 / 0,346 |
| 1 bóng ngoài toàn màn hình | 2560 × 1440 | 2 | 1 | 160 | 129,165 / 137,253 | 0,079 / 0,093 |
| 1 bóng trong toàn màn hình | 2560 × 1440 | 2 | 1 | 160 | 139,956 / 148,494 | 0,080 / 0,101 |

Lưới 100 thẻ có cỡ cố định (dp, chồng nhau) nên phủ cùng số pixel ở hai đích: số 1080p và 1440p gần bằng nhau. Bộ đếm
khớp 4.2: 64 B mỗi hình + 96 B mỗi bóng; 100 thẻ có bóng ngoài là 200 lượt vẽ (đổi pipeline bóng ↔ hình mỗi thẻ, cái giá đã
nêu ở mục 5). **Ngân sách 0,3/0,5 ms (100 thẻ) và 0,1/0,15 ms (1 bóng toàn màn hình) chỉ nghiệm thu trên GPU thật (RTX,
nợ #116); KHÔNG tuyên bố đạt hay không đạt.** (c) Cảnh trộn: không làm (bảng trên đã có thẻ không bóng/ngoài/trong/cả hai).

### 11.5 Ảnh M-V1

`examples/fx_gallery.rs` (headless, `--software`, `--out`, tự tạo thư mục), ảnh và cách tái tạo ở
`docs/research/shadow-m-v1.md`: 8 PNG (sáng/tối × 1; 1,25; 1,5; 2×), lưới 5 × 4 thẻ gradient như kế hoạch (thẻ thường
gradient dịu của nền, một thẻ gradient đậm), lớn nhất 105.866 byte (< 200 KB), mỗi ảnh 21 bóng, 0 lùi, dựng trên home1
(llvmpipe, lượt `shbfix1-mv1-1216`). **M-V1 cần chủ dự án xem; PM không tự duyệt.** Bản đầu (thẻ màu đặc, một thẻ
gradient) lệch kế hoạch; đã làm lại theo kế hoạch (mục 11.8).

### 11.6 dhat

**Không kiểm**: home1 không có valgrind/dhat; theo lệnh không chạy cục bộ.

### 11.7 Chưa kiểm (sau SHADOW-b)

WARP (CI Windows: PM đọc job `check (windows-latest)` sau khi đẩy); GPU thật và ngân sách ms (RTX, nợ #116); P/C
(E-D3b); cửa sổ thật; trình duyệt/WebGPU (chỉ `cargo check` wasm); dhat; dump `Debug` của macon-ui (issue #47); gradient
`Repeat` dưới bóng trong test ngẫu nhiên (bước nhảy của `Repeat` đã có ở `paint_random`, không có bóng); ABBA chưa đo lại
(parser mới chỉ chạy lại trên log cũ).

### 11.8 Sửa sau Codex shadowb-r1

Review `results/codex-review-shadowb-r1.md`: không chặn; 5 "nên sửa" và 1 "nhỏ", đều ở test, công cụ, tài liệu. Kiểm từng
điểm trên mã thật trước khi sửa; cả sáu đúng. Không đổi mã vẽ, API, shader, `Cargo.toml`/`Cargo.lock`.

1. **Parser ABBA báo đủ khi thiếu dữ liệu** (`changes/WP-SHADOW-perf/parse.py`, `run.sh`). Xác nhận: parser cũ chạy trên
   log giả mà mọi lần chạy thiếu dòng "khung cuối" mức `Counters` in ``- mức Counters: `—` ở A, A2, B``,
   `FRAME_COUNTERS_SAME=1`, mã 0. Sửa: `--rounds N` bắt buộc; kiểm đủ vòng `0..N-1`, sáu lần chạy mỗi vòng cùng thứ tự,
   không trùng nhãn, đủ sáu số đo và bốn dòng "khung cuối" mỗi lần (mỗi thứ đúng một lần), không `RUN_FAILED`; thiếu hay
   thừa ⇒ `PARSE_ERROR <tệp>:<dòng>: <lý do>`, mã 2, không in bảng; bộ đếm khác nhau ⇒ `FRAME_COUNTERS_DIFF` kèm vị trí
   từng lần chạy, mã 1. `run.sh` truyền `--rounds "$ROUNDS"`, in `PARSE_RC`, mã khác 0 ⇒ thoát 8, `abba=DONE` chỉ sau
   khi parser trả 0. `test_parse.py` (13 ca, dữ liệu giả: đủ, thiếu số đo, thiếu encode, thiếu "khung cuối" ở mọi lần,
   bộ đếm khác nhau, trùng nhãn, thiếu lần chạy, thiếu/thừa vòng, `RUN_FAILED`, số đo lặp, thiếu `--rounds`):
   `python -m unittest discover -s changes/WP-SHADOW-perf -p "test_*.py"`. Parser mới trên log gốc `shb-perf1-1216`
   (`--rounds 24 --rows`): mã 0, đầu ra giống từng dòng đầu ra parser cũ trong log (so bằng `diff`, chỉ khác CRLF); bảng
   11.4 giữ nguyên số.
2. **Bộ phân loại đột biến nhận mọi `panic!(` của tệp test** (`changes/WP-SHADOW-mutations/run.py`). Xác nhận: với bộ phân
   loại cũ, panic `no suitable GPU adapter` tại nhánh `Err(e) => panic!("{e}")` của `renderer()` trong
   `shadow_random_tests.rs` cho `KILLED`. Sửa: `KILLED` chỉ khi (a) macro assert thật (regex trên mã đã bỏ comment) trong
   mã test (tệp test hoặc dưới `#[cfg(test)] mod tests {`), hoặc (b) điểm `panic!` so sánh trong danh sách
   `COMPARISON_PANICS` (tệp, hàm, chữ thông báo: ảnh của `assert_matches_reference`, plan của `check_case`); lỗi dựng
   GPU (`NoAdapter`, `Device`) là `INFRA_ERROR` ở mọi chỗ. `test_classify.py` (14 ca, không cargo/GPU): cây giả cho
   NoAdapter, lỗi device, panic khác của tệp test, assert so ảnh, `assert_eq!`, hai điểm so sánh trong danh sách, panic
   không trong danh sách của hàm so sánh, `expect`, chữ `assert` trong comment, assert ngoài mã test, panic kiểm định
   wgpu, các kết quả khác; và kiểm trên mã thật rằng mỗi điểm của danh sách có đúng một chỗ, `renderer()` cho
   `INFRA_ERROR`, assert cuối của test ngẫu nhiên cho `KILLED`. Chạy lại toàn kit: mục 11.2.
3. **Lệnh tái tạo kit trả mã của `cat`** (`changes/WP-SHADOW-mutations.md`). Sửa: `...; rc=$?; cat mut.log; echo
   KIT_EXIT=$rc; exit $rc`; bảng ghi cả `KIT_STATUS`, `KIT_EXIT` và `REMOTE_EXIT`.
4. **Test ngẫu nhiên không có hình gradient** (kế hoạch 4.4: 1/4). Sửa theo kế hoạch: 35 % số hình gradient tuyến
   tính/xuyên tâm có tham chiếu CPU, sàn `>= 1/4` kiểm bằng assert (mục 11.1: 1.042 / 2.949 hình, 35,3 %). Không lộ lỗi
   bóng + gradient. M-V1: làm lại thành lưới thẻ gradient như kế hoạch (mục 11.5).
5. **Ca có tín hiệu bóng dưới dung sai vẫn qua khi GPU bỏ bóng.** Xác nhận: điều kiện cũ chỉ đòi tham chiếu có/không bóng
   khác nhau ít nhất 1/255. Sửa: mỗi ca có pixel được so với tín hiệu `> 2 ×` dung sai, và một bóng chắc chắn có instance;
   ca không đạt sinh lại (có đếm: 770 lần vì tín hiệu yếu); `FrameStats::shadows` của mỗi khung trong `[bóng chắc chắn
   có instance, bóng không bị bỏ]` (mục 11.1). Đột biến mới H22 (bỏ bóng alpha `< 0,1`): `KILLED` bởi test ngẫu nhiên.
6. **Lệnh M-V1 có `<thư mục>`** (`docs/research/shadow-m-v1.md`). Sửa: lệnh sao chép được (`--out "target/fx_gallery"`)
   và ví dụ tự tạo thư mục (`create_dir_all`); ảnh mới dựng bằng đúng lệnh đó khi thư mục chưa có.

Gate (home1, lượt `shbfix1-gate1-1216`, cây `02f48c8` cộng mục này): `cargo fmt --check && cargo clippy --workspace
--all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked &&
MACON_REQUIRE_GPU=1 cargo test --workspace --locked && python3 tools/check_boundaries.py && python3 -m unittest discover
-s tools -p "test_*.py" && python3 tools/generate_codemap.py --check && python3 tools/check_user_docs.py &&
RUSTFLAGS="-D warnings" cargo check -p macon-engine --target wasm32-unknown-unknown --locked && python3 -m unittest
discover -s changes/WP-SHADOW-perf -p "test_*.py" && python3 -m unittest discover -s changes/WP-SHADOW-mutations -p
"test_*.py"`: `REMOTE_EXIT=0`; 37 binary test `ok`, 0 `FAILED`, 0 `SKIPPED` (binary `lib`: 853 qua, 12 ignored, 74,2 s);
`tools` 282 test, `test_parse` 13, `test_classify` 14 đều OK.
