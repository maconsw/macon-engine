# CPU-REF-SHADOW: tham chiếu CPU cho bóng đổ (chỉ test)

ADR 0019 QĐ-1, QĐ-2, mục 4.2, mục 8 (X3, X11, X14); `ENGINE-FX-PLAN` mục 4.1 hàng CPU-REF-SHADOW (làn
L-CPU): "Tham chiếu CPU tích chập Gaussian 2D số của mặt nạ rect bo góc; tất định; so khớp lời giải đóng
erf cho rect sắc ≤ 1/255". Đích so sánh cho WP-SHADOW.

## 1. Phạm vi

- Một module test-only: `crates/macon-engine/src/graphics/shadow_ref.rs` (`#[cfg(test)] pub(crate) mod
  shadow_ref;` trong `graphics/mod.rs`) và test của nó `graphics/shadow_ref/tests.rs`. Không mục `pub` nào,
  không đổi hành vi sản phẩm, không đổi `Cargo.toml`/`Cargo.lock`/`deny.toml`/`.github`, không thêm crate.
- `docs/CODEMAP.md` sinh lại (thêm hai tệp, số test đơn vị của `graphics` 84 → 105).
- Đường vào (đều `pub(crate)` trong module `cfg(test)`):
  - `erf` tự viết.
  - `RRect` (rect bo góc, px), `Shadow` (`new`, `css`, `with_spread`), `scaled(scale)` cho cả hai (dp → px).
  - `pixel_mask` (σ = 0), `shadow_mask_numeric` (tích chập số), `sharp_rect_closed_form` (erf),
    `fine_mask_area` (diện tích mặt nạ mịn, cho bất biến khối lượng).
  - `outer_shadow_shape`, `inner_hole_shape`, `outer_shadow`, `inner_shadow` (ảnh tuyến tính premultiplied
    `RefImage`), `premultiplied_linear`.
  - Công cụ cho WP-SHADOW: `encode_srgb8` (về định dạng `offscreen::Image`: sRGB 8 bit, alpha thẳng, tuỳ
    chọn hợp lên nền), `compare_rgba8` (lệch lớn nhất, vị trí, kênh, số pixel quá dung sai),
    `assert_matches_reference` (panic kèm vị trí lỗi lớn nhất), `DEFAULT_GPU_TOLERANCE = 3`.
- Module không import `offscreen` (nhận `&[u8]`), để không tạo cạnh `graphics → offscreen`.

## 2. Quyết định

- **Lưới pixel:** giá trị là giá trị tại tâm pixel `(i + 0,5, j + 0,5)`; độ dài là px (dp × scale, không
  làm tròn, QĐ-1).
- **Mặt nạ σ = 0:** `M = clamp(d + 0,5, 0, 1)`, `d` là SDF dương bên trong, đúng định nghĩa mặt nạ của QĐ-3
  (dải `[−0,5, +0,5]` px). Bán kính kẹp `[0, min(w, h)/2]` như `effective_corner_radius`.
- **Phép số chập mặt nạ LIÊN TỤC, không chập mặt nạ pixel 1 px.** Dải khử răng cưa 1 px là một bộ lọc hộp,
  cộng phương sai 1/12 px²; đo ở σ = 0,5 px: lệch lời giải đóng **5,404e-2 = 13,78/255** (test in số này và
  khẳng định > 1/255; đột biến `OnePixelAaBand` bị bắt). Cài đặt: lưới mịn bước `h = 1/s`, `s = ⌈8/σ⌉`
  (kẹp `[1, 64]`, nên `h <= σ/8` và `h <= 1`), lưới mịn chứa tâm mọi pixel; mẫu mịn của rect **sắc** là độ
  phủ chính xác của ô mẫu (diện tích giao ô `h × h` với rect chia `h²`, tích hai trục; đúng cả khi rect hẹp
  hơn `h`), của rect **bo góc** là SDF có dải khử răng cưa 1 mẫu (`clamp(d/h + 0,5)`; trùng độ phủ ô trên
  cạnh thẳng khi rect rộng và cao `>= h`, hẹp hơn ⇒ `OutOfDomain`); nhân `exp(−x²/2σ²)` cắt ở **4σ**, chuẩn hoá tổng = 1, áp hai trục (nhân
  Gaussian tách được; mặt nạ không cần tách được). Không dùng lời giải đóng ở bất kỳ bước nào. Phép tách
  hai trục được kiểm bằng chập 2D trực tiếp (lệch ≤ 1e-12).
- **σ dương nhỏ nhất của phép số: 0,125 px** (`MIN_NUMERIC_SIGMA_PX = 8/64`); `0 < σ < 0,125` ⇒ lỗi. Ngưỡng
  `SIGMA_IDENTITY_PX` của sản phẩm (đề xuất 0,25, chưa chốt) **không** áp trong tham chiếu: bên gọi tự đổi σ
  dưới ngưỡng thành 0.
- **Lời giải đóng** (rect sắc, mọi σ trong `(0, 512]`): `½[erf((x − x0)/(σ√2)) − erf((x − x1)/(σ√2))]`
  mỗi trục, tích hai trục. Rect có bán kính ⇒ `InvalidGeometry`.
- **`erf`:** chuỗi Taylor khi `|x| < 2,5`; `1 − erfc` với liên phân số 60 tầng (tính ngược) khi
  `2,5 <= |x| < 6`; `±1` khi `|x| >= 6`. Std ổn định chưa có `erf`.
- **Bóng ngoài** (QĐ-2): hình bóng = rect dịch `offset`, nới `spread`, bán kính `max(0, r + spread)` (`r` đã
  kẹp); giá trị `màu × B_bóng × (1 − M_hình)`. Hình bóng rỗng ⇒ 0.
- **Bóng trong** (QĐ-2): lỗ = rect co `spread`, bán kính `max(0, r − spread)`, dịch `offset`; giá trị
  `màu × M_hình × (1 − B_lỗ)`. Lỗ rỗng ⇒ `màu × M`.
- **Cắt bóng ngoài bằng `(1 − M)`** là lựa chọn của tham chiếu: ADR chỉ ghi "bị cắt bỏ trong vùng của chính
  hình", không ghi cách cắt ở dải khử răng cưa.
- **Màu:** sRGB alpha thẳng → tuyến tính premultiplied `[r·a, g·a, b·a, a]` (ADR 0015 QĐ-8), nhân độ phủ.
- **Hợp đồng lỗi:** tham chiếu **từ chối**, không kẹp như sản phẩm (`RefError`: `InvalidSigma`,
  `InvalidGeometry`, `InvalidColor`, `InvalidScale`, `TooLarge`, `OutOfDomain`, `SizeMismatch`,
  `InvalidImage`), để test không lặng lẽ so với giá trị khác. Mọi đường vào kiểm cùng bất biến (danh sách
  trong `//!` của module); `RRect::new`, `Shadow::new`/`css`/`with_spread` chỉ lưu giá trị, kiểm lúc dùng.
  Trần: ảnh ≤ 2²² pixel; mẫu mặt nạ mịn được tính và ô bộ đệm trung gian ≤ 2²⁴ mỗi lần chập; công việc chập
  ước lượng ≤ 2²⁶ (`MAX_CONVOLUTION_WORK`); σ ≤ 512 px.
- **Miền cam kết** (mục `# Miền cam kết` trong `//!` của module): trong miền tham chiếu đúng như mô hình,
  ngoài miền trả lỗi riêng; không panic, không `Ok` sai, không chạy lâu, không cấp bộ nhớ lớn.
- **Tốc độ:** phép số chỉ tính mặt nạ trong hộp bao của hình (± 1 mẫu) và bỏ qua đoạn mặt nạ bằng 0 khi
  chập (cộng số 0 không đổi kết quả, thứ tự cộng tất định). Vòng cộng viết bằng vòng lặp trên lát cắt
  (lượt 2 cộng từng hàng mịn liền nhau, mỗi pixel vẫn cộng các tap theo thứ tự tăng): ~3–4 lần nhanh hơn
  chuỗi iterator cũ ở bản debug (số đo mục 5).
- **Bộ đếm công việc** `WORK` (`thread_local`, chỉ test): số giá trị trung gian đã tính. Test dùng nó để
  chứng minh đường tắt (ảnh rỗng, lỗi trần trả về trước khi tính) và để kiểm ước lượng công việc là cận
  trên.

## 2a. Sửa sau review Codex r1 (6 mục "nên sửa", đều trong `shadow_ref.rs`)

Mỗi mục có test đỏ trước khi sửa (chạy trên home1, mã cũ):

| # | Vấn đề | Bằng chứng đỏ (mã cũ) | Cách sửa |
|---|---|---|---|
| 1 | Rect sắc hẹp hơn `h`: dải SDF của hai mép chồng nhau (lấy mẫu điểm) | `RRect::sharp(0.499, −100, 0.501, 100)`, σ 4, ảnh 1 x 1: số 2,503e-2, đóng 1,995e-4, lệch **6,33/255** | Rect sắc dùng độ phủ ô chính xác (chọn cách này thay vì từ chối: rect mảnh là đầu vào hợp lệ của bóng sắc, và độ phủ ô tách được nên rẻ hơn SDF). Rect **bo góc** hẹp hơn `h` ⇒ `OutOfDomain` (ngưỡng: rộng hoặc cao `< h`), vì không có cách tính độ phủ ô chính xác rẻ cho cung tròn |
| 2 | `fine_mask_area` ép `f64 → i64` rồi trừ trước khi kiểm trần | `RRect::sharp(−1e20, 0, 1e20, 1)`, σ 1: panic `attempt to subtract with overflow` (`shadow_ref.rs:630`) | Chỉ số tính và kiểm bằng `f64` trước: số mẫu > 2²⁴ ⇒ `TooLarge`; `|chỉ số| > 2⁵³` (`MAX_SAMPLE_INDEX`) ⇒ `OutOfDomain`; chỉ ép kiểu sau đó |
| 3 | Một chiều ảnh bằng 0 vẫn lặp/cấp phát theo chiều kia | `pixel_mask(.., 0, u32::MAX)` chạy **107,9 s** trả trường rỗng; `sharp_rect_closed_form` σ > 0 sẽ thu `u32::MAX` số `f64` (~32 GiB, không chạy để tránh làm sập home1) | Mọi đường vào có kích thước trả trường rỗng ngay sau khi kiểm đầu vào; test với chiều còn lại `u32::MAX`, `WORK = 0` |
| 4 | Không có trần cho số tích của phép chập | rect/ảnh 512², σ 32 (~1,36e8 tích): `Ok` sau **6,8 s**; ví dụ của review (2048², σ 512) ~1,72e10 tích | Ước lượng công việc (cận trên) trước khi cấp bộ đệm; `> MAX_CONVOLUTION_WORK = 2²⁶` ⇒ `TooLarge` |
| 5 | `scaled` chỉ kiểm đầu vào | `RRect::sharp(1, 0, 2, 1).scaled(f64::MAX)` ⇒ `Ok` với `x1 = inf`; σ 512 × 2 ⇒ `Ok` với σ 1024 | Kiểm kết quả sau khi nhân: hữu hạn (`InvalidGeometry`), σ ≤ 512 px sau quy đổi (`InvalidSigma`) |
| 6 | `encode_srgb8` không kiểm pixel của ảnh tham chiếu | `RefImage` 1 x 1 `[NaN, 0, 0, 1]` ⇒ `Ok([0, 0, 0, 255])` | Kiểm trước khi mã hoá: số pixel = rộng × cao (`SizeMismatch`), kênh hữu hạn trong `[0, 1]`, `r, g, b <= a` (`InvalidImage`), dung sai làm tròn `PIXEL_ROUNDING_TOLERANCE = 1e-12` (độ phủ là tổng tích `f64`, có thể lệch 1 vài ulp) |

Không bác mục nào: cả sáu tái hiện được bằng mã thật. Mỗi mục thêm một đột biến (6 đột biến mới, bảng mục 5).
- **Đột biến:** `thread_local` `MUTATION` trong chính module (chỉ đổi trong luồng test đặt nó), như
  `damage::MUTATION`.

## 3. Phát hiện cho WP-SHADOW và chủ ADR

1. **Rect sắc, `spread > 0`:** công thức ADR `max(0, r + spread)` cho hình bóng ngoài bán kính = `spread`;
   CSS (`r + spread·(1 + (r/spread − 1)³)` khi `r < spread`) giữ góc **sắc** khi `r = 0`. ADR đã ghi khác biệt
   này là "chưa so"; tham chiếu theo ADR. Hệ quả: so bóng rect sắc có `spread > 0` với lời giải đóng erf là
   sai đích; test của module dùng cận kẹp (dưới) thay vì so bằng.
2. **σ = 0, `offset` 0, `spread` 0** (trường hợp bỏ số 3 của 4.2): tham chiếu cho viền `M(1 − M) <= 0,25 × α`
   ở pixel mép (test khẳng định đúng công thức này và đỉnh ≤ 0,25). Sản phẩm bỏ bóng đó, nên test GPU của các
   ca bỏ (X11) phải so với ảnh **không bóng**, không so với tham chiếu.
3. **Tầm 3σ:** giá trị ngoài `hộp bao ⊕ 3σ` đo được ≤ 1,179e-3 (σ = 3), dưới 1/255 (cận lý thuyết
   Φ(−3) ≈ 1,35e-3), nên `⌈3σ_px⌉` của QĐ-12 cho bóng giải tích không cắt mất mức 8 bit nào (trên hình của
   test; xem mục 6).
4. So ảnh có alpha thẳng nhạy ở pixel alpha gần 0: nên dùng nền đục khi so (ghi trong rustdoc của module).

## 4. Bảng test → yêu cầu

| Test | Yêu cầu |
|---|---|
| `erf_matches_reference_values` | (4) `erf` tự viết ≤ 1e-7 so với giá trị chuẩn (18 điểm `math.erf` của Python, gồm hai phía 2,5 và 6); lẻ; NaN, ±∞; đơn điệu 0..7 bước 1e-3; liên tục ở 2,5 và 6 |
| `closed_form_matches_hand_values` | (2) giá trị tính tay `(1 − erf²1)/4`; cạnh tại tâm pixel ⇒ ½; rect rất rộng ⇒ 1 |
| `numeric_matches_closed_form_table` | (1)(2)(5) số vs lời giải đóng ≤ 1/255, σ ∈ {0,5; 1; 2; 4; 8; 16; 32}, lệch lưới x/y ∈ {0/0,5; 0,25/0,25; 0,5/0}, rect 13 x 9 và 1,5 x 1,5; đối chứng dải 1 px |
| `separable_convolution_equals_direct_2d` | (1) phép tách hai trục = chập 2D trực tiếp (rect bo góc, rect sắc, rect sắc rộng 0,01) |
| `thin_sharp_rects_match_the_closed_form` | r1-1: rect sắc mỏng theo x, y và cả hai (rộng 1e-3; 0,3h; 0,999h; 0,75), bốn vị trí so với lưới, σ ∈ {0,125; 0,5; 1; 4; 16}, cùng ca của review: số vs đóng ≤ 1/255; diện tích mặt nạ mịn của rect sắc mỏng = diện tích ≤ 1e-12 |
| `thin_rounded_rects_are_out_of_domain` | r1-1: rect bo góc hẹp hơn `h` ⇒ `OutOfDomain` (phép số, diện tích mịn, bóng ngoài, kể cả ảnh rỗng); đúng bằng `h`, σ = 0, σ nhỏ hơn, rect sắc cùng cỡ ⇒ trong miền; rect sắc mỏng + spread > 0 ⇒ `OutOfDomain` |
| `fine_mask_area_checks_indices_before_casting` | r1-2: rect ±1e20 (x, y, bo góc) × σ {0, 1, 512} ⇒ `TooLarge`, không panic; toạ độ ±1e20 với lưới nhỏ ⇒ `OutOfDomain`; toạ độ 2⁴⁴ ⇒ đúng diện tích |
| `zero_sized_images_return_empty_results_without_work` | r1-3: `(0, u32::MAX)`, `(u32::MAX, 0)` cho `pixel_mask`, phép số (σ 0, 2), lời giải đóng (σ 0, 2), bóng ngoài/trong (σ 0, 2), `encode_srgb8`, `compare_rgba8`: kết quả rỗng, `WORK = 0`; kiểm đầu vào vẫn đi trước |
| `convolution_work_is_bounded_before_convolving` | r1-4: ví dụ của review và rect/ảnh 512² σ 32 ⇒ `TooLarge`, `WORK = 0`; ca dưới ngân sách (ước lượng > nửa ngân sách) chạy, công việc thật ≤ ước lượng, khớp lời giải đóng; ước lượng là cận trên trên 4 hình khác |
| `encode_rejects_invalid_reference_pixels` | r1-6: NaN, ±∞, âm, > 1, màu > alpha (có/không nền) ⇒ `InvalidImage`; sai khác làm tròn được nhận; số pixel sai ⇒ `SizeMismatch`; `assert_matches_reference` panic; ảnh do tham chiếu dựng qua phép kiểm |
| `random_shadows_match_the_model` | KIỂM mô hình ngẫu nhiên (64 ca + 32 ca rect sắc mỏng, splitmix64 hạt cố định): rect, bán kính (1/3 số ca 0, có ca vượt nửa cạnh), σ (gồm 0), offset, spread, `css`/`new`, màu ngẫu nhiên. Mô hình viết lại từ ADR (SDF theo tâm góc gần nhất, erf viết lại, hình bóng/lỗ tính lại): bán kính 0 ⇒ so lời giải đóng/mặt nạ sắc ≤ 1/255; bán kính > 0 ⇒ kẹp giữa rect sắc co `r(1 − 1/√2)` (nằm trong hình) và hộp bao ± 1/255; màu tỉ lệ alpha ≤ 1e-12. Ca mỏng: một hoặc hai trục rộng `10^[−3; −0,3)`, spread 0 |
| `center_value_decreases_with_sigma` | (5) đơn điệu theo σ ở tâm (hai hình, 7 σ) |
| `blur_is_mirror_symmetric` | (5) đối xứng gương x, y (tâm trên biên và trên tâm pixel) và chéo (hình vuông), σ ∈ {0; 0,5; 2; 6} |
| `blur_preserves_mass` | (5) Σ ảnh mờ = Σ mặt nạ mịn (≤ 1e-5·A + 1e-4) và = diện tích giải tích `wh − (4 − π)r²` (rect sắc ≤ 1e-9, bo góc ≤ h²), 4 hình × σ ∈ {1, 2, 4, 8} |
| `values_beyond_three_sigma_stay_below_one_level_and_vanish_past_the_cut` | ngoài hộp ⊕ 3σ < 1/255; ngoài tầm cắt đúng 0 |
| `sigma_zero_shadows_are_sharp_masks` | (5) X11: ba ca bóng sắc nhìn thấy (ngoài offset (8, 8); ngoài spread 4; trong offset (4, 0)), bán kính 0 và 6, = mặt nạ pixel của mô hình ≤ 1e-9 và có pixel phủ trọn; σ = 0 của phép số và lời giải đóng = `pixel_mask` |
| `smallest_sigma_converges_to_the_sharp_shape` | σ = 0,125: xa mép bằng mặt nạ pixel ≤ 1e-12; tâm pixel trên cạnh thẳng ⇒ 0,5 |
| `shadow_equal_to_the_shape_at_sigma_zero_leaves_only_an_edge_fringe` | phát hiện 2 ở mục 3 |
| `shadow_shapes_follow_the_adr_formulas` | (3) công thức hình bóng/lỗ (offset, spread ±, bán kính kẹp, `r + spread`, `r − spread`) |
| `inner_shadow_with_an_empty_hole_fills_the_shape` | (3) lỗ rỗng ⇒ `màu × M`; màu premultiplied tuyến tính; alpha 0 ⇒ 0 |
| `css_blur_is_twice_sigma` | X3: `css(.., blur 4, ..)` = `new(σ 2)`, ảnh khớp mô hình σ = 2 |
| `scaled_multiplies_every_length` | dp → px; scale 0, âm, NaN, ∞ ⇒ lỗi; r1-5: kết quả tràn (toạ độ, bán kính, offset, spread) ⇒ `InvalidGeometry`, σ vượt 512 sau quy đổi ⇒ `InvalidSigma`, σ đúng bằng trần sau quy đổi ⇒ hợp lệ |
| `every_entry_point_rejects_invalid_input` | (b) mọi đường vào: hình NaN/±∞ ở từng trường, bán kính âm; offset/spread NaN/±∞; σ NaN, âm, ∞, > trần, trong (0; 0,125); màu NaN, âm, > 1, ∞ ở từng kênh (cả nền của `encode_srgb8`, `assert_matches_reference`); ảnh và lưới mịn quá lớn |
| `degenerate_inputs_are_well_defined` | (b) ảnh 0 x 0, 0 x h, w x 0; hình rỗng và đảo chiều; hình rỗng + spread > 0; spread làm hình bóng rỗng; toạ độ ±1e12; σ = 512 trên ảnh 2 x 2 (khớp lời giải đóng); σ = −0 |
| `srgb_encoding_matches_hand_values` | (6) mã hoá sRGB 8 bit, hợp lên nền, alpha thẳng, alpha 0 |
| `compare_reports_the_worst_pixel` | (6) vị trí/kênh/giá trị lỗi lớn nhất, số pixel quá dung sai, dung sai bao gồm biên, thông báo panic có vị trí, sai kích thước, tràn `w·h·4`, ảnh rỗng |
| `mutations_are_caught` | đột biến (bảng mục 5) |

## 5. Số đo thật (home1, `cargo test -p macon-engine --lib --locked shadow_ref -- --nocapture`)

Bảng sai số tối đa `max |số − đóng|` (độ phủ, không lượng tử), vùng đo rect ⊕ (⌈4σ⌉ + 2) (ngoài đó cả hai
< Φ(−4) ≈ 3,2e-5):

| σ px | lệch x / y | rect px | max \|Δ\| | ×255 | vị trí |
|---|---|---|---|---|---|
| 0.5 | 0 /  0.5 | 13 x 9 | 3.910e-4 | 0.100 | (4, 12) |
| 0.5 | 0.25 / 0.25 | 13 x 9 | 4.334e-4 | 0.111 | (16, 12) |
| 0.5 | 0.5 /    0 | 13 x 9 | 3.910e-4 | 0.100 | (5, 12) |
| 0.5 | 0 /  0.5 | 1.5 x 1.5 | 6.817e-4 | 0.174 | (4, 5) |
| 0.5 | 0.25 / 0.25 | 1.5 x 1.5 | 3.474e-4 | 0.089 | (5, 4) |
| 0.5 | 0.5 /    0 | 1.5 x 1.5 | 6.817e-4 | 0.174 | (5, 4) |
| 1 | 0 /  0.5 | 13 x 9 | 4.742e-4 | 0.121 | (7, 7) |
| 1 | 0.25 / 0.25 | 13 x 9 | 4.980e-4 | 0.127 | (7, 7) |
| 1 | 0.5 /    0 | 13 x 9 | 4.742e-4 | 0.121 | (7, 7) |
| 1 | 0 /  0.5 | 1.5 x 1.5 | 5.528e-4 | 0.141 | (6, 7) |
| 1 | 0.25 / 0.25 | 1.5 x 1.5 | 3.940e-4 | 0.100 | (6, 6) |
| 1 | 0.5 /    0 | 1.5 x 1.5 | 5.528e-4 | 0.141 | (7, 6) |
| 2 | 0 /  0.5 | 13 x 9 | 4.835e-4 | 0.123 | (12, 12) |
| 2 | 0.25 / 0.25 | 13 x 9 | 4.933e-4 | 0.126 | (12, 12) |
| 2 | 0.5 /    0 | 13 x 9 | 4.883e-4 | 0.125 | (12, 12) |
| 2 | 0 /  0.5 | 1.5 x 1.5 | 1.980e-4 | 0.050 | (10, 11) |
| 2 | 0.25 / 0.25 | 1.5 x 1.5 | 1.804e-4 | 0.046 | (10, 10) |
| 2 | 0.5 /    0 | 1.5 x 1.5 | 1.980e-4 | 0.050 | (11, 10) |
| 4 | 0 /  0.5 | 13 x 9 | 8.171e-4 | 0.208 | (24, 22) |
| 4 | 0.25 / 0.25 | 13 x 9 | 5.071e-4 | 0.129 | (24, 22) |
| 4 | 0.5 /    0 | 13 x 9 | 8.235e-4 | 0.210 | (24, 22) |
| 4 | 0 /  0.5 | 1.5 x 1.5 | 5.439e-5 | 0.014 | (18, 19) |
| 4 | 0.25 / 0.25 | 1.5 x 1.5 | 2.974e-5 | 0.008 | (18, 18) |
| 4 | 0.5 /    0 | 1.5 x 1.5 | 5.439e-5 | 0.014 | (19, 18) |
| 8 | 0 /  0.5 | 13 x 9 | 1.695e-4 | 0.043 | (40, 25) |
| 8 | 0.25 / 0.25 | 13 x 9 | 3.179e-4 | 0.081 | (40, 38) |
| 8 | 0.5 /    0 | 13 x 9 | 1.616e-4 | 0.041 | (27, 38) |
| 8 | 0 /  0.5 | 1.5 x 1.5 | 5.000e-5 | 0.013 | (29, 40) |
| 8 | 0.25 / 0.25 | 1.5 x 1.5 | 4.880e-6 | 0.001 | (34, 34) |
| 8 | 0.5 /    0 | 1.5 x 1.5 | 5.000e-5 | 0.013 | (40, 29) |
| 16 | 0 /  0.5 | 13 x 9 | 1.500e-5 | 0.004 | (72, 47) |
| 16 | 0.25 / 0.25 | 13 x 9 | 1.953e-5 | 0.005 | (73, 71) |
| 16 | 0.5 /    0 | 13 x 9 | 1.486e-5 | 0.004 | (49, 70) |
| 16 | 0 /  0.5 | 1.5 x 1.5 | 6.265e-6 | 0.002 | (78, 55) |
| 16 | 0.25 / 0.25 | 1.5 x 1.5 | 3.227e-7 | 0.000 | (66, 1) |
| 16 | 0.5 /    0 | 1.5 x 1.5 | 6.265e-6 | 0.002 | (55, 78) |
| 32 | 0 /  0.5 | 13 x 9 | 3.266e-6 | 0.001 | (136, 2) |
| 32 | 0.25 / 0.25 | 13 x 9 | 3.320e-6 | 0.001 | (136, 267) |
| 32 | 0.5 /    0 | 13 x 9 | 3.377e-6 | 0.001 | (136, 1) |
| 32 | 0 /  0.5 | 1.5 x 1.5 | 8.022e-7 | 0.000 | (153, 108) |
| 32 | 0.25 / 0.25 | 1.5 x 1.5 | 9.727e-8 | 0.000 | (130, 1) |
| 32 | 0.5 /    0 | 1.5 x 1.5 | 8.022e-7 | 0.000 | (108, 153) |

- Sau r1 (độ phủ ô chính xác cho rect sắc), lệch lớn nhất toàn bảng **8,235e-4 = 0,210/255** (σ = 4, rect
  13 x 9, lệch lưới 0,5 / 0); trước r1 là 2,338e-3 = 0,596/255 (σ = 4, rect 1,5 x 1,5, `h = 0,5`), phần lớn do
  góc: dải SDF lấy `min` của hai trục thay vì tích. Lưới không đổi (`s = ⌈8/σ⌉`, cắt 4σ). Đối chứng dải 1 px ở
  σ = 0,5: 5,404e-2 = 13,78/255 (không đổi).
- Rect sắc mỏng (r1-1, 242 ca: rộng 1e-3 .. 0,75 px, σ 0,125 .. 16): lệch lớn nhất **6,363e-4 = 0,162/255**.
- `erf`: lệch lớn nhất so với 18 giá trị chuẩn **6,66e-16** (yêu cầu ≤ 1e-7; test khẳng định ≤ 1e-12).
- Mô hình ngẫu nhiên: 64 ca + 32 ca rect sắc mỏng, 47 ca bán kính 0; lệch lớn nhất ở pixel có hai cận trùng
  nhau (so lời giải đóng/mặt nạ sắc) **6,089e-4 = 0,155/255** (trước r1, 64 ca: 5,451e-4).
- Khối lượng (σ, hình): rect sắc 20 x 12: Σ mặt nạ mịn = Σ ảnh mờ = **240,000000000** ở mọi σ (trước r1: 240 + h²
  do góc); bo góc ≤ 0,7 h² (226,437 vs 226,265 ở σ 4, `h = 0,5`), không đổi.
- Ngoài hộp ⊕ 3σ: lớn nhất 9,529e-4 (σ 1), 1,179e-3 (σ 3), 9,428e-4 (σ 8) (không đổi).
- Ngân sách chập (r1-4): ví dụ của review (rect/ảnh 2048², σ 512) ước lượng 17 234 444 304 đơn vị ⇒ `TooLarge`
  sau 17,7 µs; rect/ảnh 512², σ 32: 135 534 608 ⇒ `TooLarge` sau 9,7 µs (trước r1: `Ok` sau 6,8 s). Ca dưới
  ngân sách: rect/ảnh 256², σ 85,33, ước lượng 34 412 560, thật 33 622 032, **0,39–0,60 s** (hai lần chạy).
- Đột biến (15, mỗi cái làm đỏ ít nhất một phép kiểm của `mutation_suite`; 6 cái mới của r1 ở cuối):

| Đột biến | Bị bắt bởi |
|---|---|
| `KernelNotNormalized` (nhân không chuẩn hoá) | bảng sai số rút gọn, mô hình ngẫu nhiên, css, rect sắc mỏng |
| `KernelCutOneSigma` (cắt ở 1σ) | bảng sai số rút gọn, mô hình ngẫu nhiên, css, rect sắc mỏng |
| `ClosedFormNoSqrt2` (bỏ √2) | lời giải đóng tính tay, bảng sai số rút gọn, rect sắc mỏng |
| `SpreadSignFlipped` (đảo dấu spread) | mô hình ngẫu nhiên, css, σ = 0 (X11) |
| `CssSigmaIsBlur` (σ = blur thay blur/2) | mô hình ngẫu nhiên, css |
| `InsetNotInverted` (bóng trong không đảo) | mô hình ngẫu nhiên, σ = 0 (X11) |
| `OnePixelAaBand` (dải 1 px, bỏ lưới mịn) | bảng sai số rút gọn, mô hình ngẫu nhiên, css |
| `OffsetSignFlipped` (đảo dấu offset) | mô hình ngẫu nhiên, css, σ = 0 (X11) |
| `OuterNotClipped` (bóng ngoài không cắt theo hình) | mô hình ngẫu nhiên, css, σ = 0 (X11) |
| `ScaledResultUnchecked` (r1-5: `scaled` không kiểm kết quả) | scale kiểm kết quả |
| `ImagePixelsUnchecked` (r1-6: bỏ kiểm NaN/miền của ảnh) | pixel ảnh tham chiếu |
| `FineAreaCastBeforeCheck` (r1-2: ép kiểu trước khi kiểm trần) | diện tích mịn, toạ độ xa |
| `EmptyImageNotShortCircuited` (r1-3: bỏ kiểm một chiều 0) | ảnh rỗng không tính (`WORK > 0` với chiều còn lại 2¹⁶) |
| `WorkBudgetIgnored` (r1-4: bỏ ngân sách chập) | ngân sách chập |
| `SharpRectSdfBand` (r1-1: rect sắc lấy mẫu điểm) | mô hình ngẫu nhiên, rect sắc mỏng |

- Thời gian (debug, home1, đo bằng `time` ngoài test; không test nào khẳng định thời gian thực, vì máy CI
  dùng chung): `numeric_matches_closed_form_table` **0,11–0,12 s** (libtest), 0,31 s cả tiến trình khi ấm
  (1,09 s lần đầu) (ngân sách ≤ 2 s; trước r1: 0,28 s); `convolution_work_is_bounded_before_convolving`
  0,48–0,53 s; cả 27 test của module: 6,81 s một luồng (7,0 s CPU), 3,55 s thực khi song song (6,2 s CPU).
  Thêm vào CI khoảng 7 s CPU, dưới ngưỡng 10 s. Thông lượng phép chập ở debug: 5,6–8,5e7 đơn vị/s (trước r1
  ≤ 2,0e7: ca 512², σ 32 mất 6,8 s cho 1,36e8 đơn vị ước lượng).

## 6. Lệnh đã chạy và kết quả

- Cục bộ: `cargo fmt --all`; `python tools/generate_codemap.py`, `python tools/generate_codemap.py --check`
  (khớp), `python tools/check_boundaries.py` (OK), `python tools/check_user_docs.py` (OK),
  `python -m unittest discover -s tools -p "test_*.py"` (134 test OK).
- home1: `cargo clippy -p macon-engine --all-targets --locked -- -D warnings` và
  `cargo test -p macon-engine --lib --locked shadow_ref` (21 passed).
- home1, gate engine: `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings &&
  RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test
  --workspace --locked -- --skip fixed_scene_stats_are_pinned && python3 tools/check_boundaries.py` ⇒ mã
  thoát 0; lib 577 passed, 0 failed, 5 ignored (có sẵn); mọi binary test tích hợp và doctest `ok`; ranh giới
  OK. Sau gate chỉ đổi một chú thích trong test và tệp này; kiểm lại cây cuối bằng `cargo fmt --check`,
  clippy và test của module.
- Sửa review r1, cục bộ: `cargo fmt --all`; `python tools/generate_codemap.py` (số test `graphics` 105 → 111),
  `python tools/generate_codemap.py --check` (khớp), `python tools/check_user_docs.py` (OK),
  `python tools/check_boundaries.py` (OK), `python -m unittest discover -s tools -p "test_*.py"` (134 OK).
- Sửa review r1, home1: test đỏ trên mã cũ (6/6 đỏ, mục 2a); gate engine không skip `cargo fmt --check &&
  cargo clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc
  --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked && python3
  tools/check_boundaries.py` ⇒ mã thoát 0; lib **590 passed, 0 failed, 6 ignored**; mọi binary test tích hợp và
  doctest `ok`; ranh giới OK. Sau gate chỉ đổi chú thích của `MAX_CONVOLUTION_WORK` (số đo), `CODEMAP.md` và
  tệp này.

## 7. Chưa kiểm

- **Chưa so với GPU:** WP-SHADOW chưa có; công cụ so ảnh chỉ được kiểm trên ảnh dựng tay.
- Cận kẹp cho hình bo góc (giữa rect co `r(1 − 1/√2)` và hộp bao) là kiểm **tính chất**, không phải so
  bằng: không có lời giải đóng cho rect bo góc trong WP này. Sai số tuyệt đối của phép số cho rect bo góc
  chỉ được chặn gián tiếp (cùng cài đặt với rect sắc, chập 2D trực tiếp, khối lượng).
- Bảng sai số chỉ đo hai cỡ rect (13 x 9, 1,5 x 1,5) và ba lệch lưới; rect sắc hẹp hơn `h` đo riêng (242 ca)
  và trong mô hình ngẫu nhiên. Rect **bo góc** hẹp hơn `h` không được tính mà trả `OutOfDomain`; ngưỡng
  (`rộng hoặc cao < h`) bảo thủ, chưa đo sai số của dải SDF ngay trên ngưỡng ngoài các tính chất chung.
- Ngân sách chập 2²⁶ đặt theo thông lượng đo ở debug trên home1 (máy dùng chung, nhiễu); lần chập sát ngân
  sách ~1,2 s (suy ra, chưa đo trực tiếp). Ca hợp lệ lớn (vd. rect 128 px ở σ 0,5 trong ảnh 256²: ~4,3e7
  đơn vị) vẫn dưới ngân sách; ca lớn hơn trả `TooLarge` và phải thu nhỏ cảnh.
- Các commit sửa r1 chỉ được gate ở cây cuối (mỗi commit trung gian không build riêng).
- Tầm 3σ (mục 3, ý 3) chỉ đo trên một hình (20 x 11,5, r 4) ở σ ∈ {1, 3, 8}; cận lý thuyết Φ(−3) đúng cho
  mọi hình lồi.
- Công thức CSS cho bán kính khi `r < |spread|` (mục 3, ý 1) chưa cài và chưa so.
- Tham chiếu chỉ xử lý một bóng của một hình; chồng nhiều hình/bóng, viền (`Border`) và nền hình không thuộc
  phạm vi.
- Sai số của `erf` chỉ đo ở 18 điểm chuẩn và một lưới đơn điệu; không đo dày đặc với tham chiếu độ chính xác
  cao (lúc soạn đã so với `math.erf` trên lưới 0..8 bước 1e-3 bằng bản Python cùng thuật toán: 6e-15, không
  phải test).
