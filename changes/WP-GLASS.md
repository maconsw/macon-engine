# WP-GLASS: vật liệu kính (Glass) và Liquid Glass (`Refraction`) trên WP-BACKDROP (kế hoạch, BƯỚC 0)

Nguồn: ADR 0019 (QĐ-3 bước 1 và 4, QĐ-5, QĐ-6, QĐ-7, QĐ-8, QĐ-12, 4.4, mục 5.3, mục 6, mục 9, X1, X2, X8, X9, X12 (c), X14,
X16, X17, X18, X21, 8.1 MC-GLASS, Q6, Q11, Q16, Q23, M-22), ADR 0015 (QĐ-10), ADR 0018 (mục 3, QĐ-7);
`ENGINE-FX-PLAN.md` (tài liệu PM `plans/ENGINE-FX-PLAN.md`, ngoài repo) mục 4.6 (WP-GLASS, `:157`), 4.7
(Refraction, `:159-177`), mục 5 (M-V3, M-V4, `:212-215`); `changes/WP-BACKDROP.md` (toàn bộ; ký hiệu `Ŝ`, `A`, `G_P`,
`read_P`, H-K, P-K, `gpu/backdrop.wgsl`, `BackdropParams`), `changes/WP-BLUR.md` (3.5, 3.7, C-B12, Q-B14, mục 9).
Nhánh `docs/wp-glass-plan` từ `origin/main` `2518887`; `tệp:dòng` dưới `crates/macon-engine/src/` đọc ở `2518887`.

**Phạm vi (chủ dự án 2026-12-20, "xem lên plan cho glass").** V1 = backdrop blur (WP-BACKDROP) + **glass material** (phần A
của tệp này, WP-GLASS). **Liquid Glass** (`Refraction`) là **phần B, WP riêng WP-REFRACT**, sau WP-GLASS (lý do ở B.0).

**Trạng thái: kế hoạch, chưa duyệt; mới có tham chiếu CPU một pixel (`graphics/glass_ref.rs`, chỉ test).** Q-G1..Q-G11 do Opus quyết theo ủy quyền của chủ dự án (2026-12-23, "cái nào cần hỏi đưa opus review"; A.8, B.4). Các câu ghi "tạm" chưa được chủ dự án duyệt bằng mắt: phải xem ảnh trước khi công khai API (`gl6` cho phần A, `rf6` cho phần B). Q-G12 chủ dự án đã
duyệt (2026-12-21, A.8). Bước: `gl0`..`gl7`
(phần A), `rf0`..`rf6` (phần B); bước của WP-BACKDROP `bk0`..`bk14`, WP-BLUR `bl*`, WP-LAYER `L-b*`.

**Nhãn nguồn** như `changes/WP-BACKDROP.md`: "suy ra từ mã" (đọc, chưa chạy), "tính" (số do script
`changes/WP-BACKDROP-model/model.py` sinh, chạy trên home1, khoá ở phụ lục C, kết quả ở WP-BACKDROP A.0), "chưa đo:
cần home1/RTX". Không số nào ở đây là số đo GPU; không chạy cargo nào cho kế hoạch này.

---

# Phần A. WP-GLASS (Glass material)

## A.0 Quyết định đã có, không đổi

- Mọi mục 0 của WP-BACKDROP. Glass **không** có đường ghép riêng: `tint`, hạt, viền sáng là số hạng của tầng nền `N` trong
  pass ghép duy nhất của WP-BACKDROP (ADR 4.4 `0019:568`; QĐ-3 bước 1: "phép theo từng pixel … tính khi lấy mẫu `N`").
- Thứ tự số hạng của `N` (ADR QĐ-5, `0019:183`): mờ → ma trận màu (bão hoà, độ sáng) → `tint` → hạt → viền sáng.
- Preset `BackdropFilter::glass(tint)`: σ 20 dp, `saturation` 1,8, `brightness` 1,0, `noise` 0,03, `highlight` 0,35,
  `fallback` `None` (ADR 4.4, **đề xuất**, chủ dự án chốt ở M-V3). Bóng ngoài **không** thuộc preset (M-22): dùng
  `RectPrimitive::with_shadow` (ví dụ 5.3).
- `Noise` (QĐ-6): hạt đơn sắc trung bình 0, biên độ `amount`, cộng vào RGB premultiplied theo alpha, không đổi alpha; giá trị
  là hàm băm của toạ độ pixel vật lý tương đối với **gốc neo** (góc trên-trái hình lớp, hoặc biên nội dung chưa cắt), seed;
  không đồng hồ, không RNG hệ thống. Q16 (chủ dự án chấp nhận 2026-12-14): hạt neo theo góc lớp.
- `ColorMatrix` (QĐ-6 năm bước, Q22): không gộp nhiều ma trận; `then` là phép nhân do ứng dụng chọn; pixel alpha 0 giữ
  trong suốt. `ColorMatrix`/`Noise` ở **cuối** danh sách gộp vào pass ghép, đứng trước `Blur`/`DropShadow` thì pass riêng
  (`0019:203`). Q-B14 (PM 2026-12-20): `ColorMatrix`, `Noise`, X16 thuộc WP-GLASS.
- Phương án lùi `Backdrop` (gồm `glass`) là hình đặc `F` (QĐ-8): **không** hạt, **không** viền sáng. `ColorMatrix`/`Noise`
  lùi ⇒ không đổi màu/không hạt, `effects_skipped`.
- Ngân sách ADR mục 6: Glass thêm ≤ 0,1 / ≤ 0,15 ms (1080p / 1440p) so backdrop trần; "Glass Dashboard" 1440p ≤ 1,7 ms
  (M-V3). Mốc M-V3 do chủ dự án duyệt bằng mắt (`ENGINE-FX-PLAN.md:212`), PM không tự duyệt.
- Q11 (chủ dự án chấp nhận): demo M-V3 dùng bố cục demo glass của macon-studio, chỉ chép bố cục/tham số, không chép mã.
- Không compute shader, không feature, không phụ thuộc mới; không đổi `Cargo.*`, `.github`, ADR trong PR mã.

## A.1 Mâu thuẫn và chỗ nguồn không nói

| # | Nguồn | Vấn đề | Xử lý |
|---|---|---|---|
| C-G1 | ADR 4.4: `highlight` "độ sáng viền trong [0, 1]; 0 = không viền"; `ENGINE-FX-PLAN.md:157`: "viền sáng trong (gradient stroke trên SDF)" | Không có công thức (bề rộng, hướng sáng, cách phủ) | Q-G1: đề xuất (a) viền trong vô hướng (A.3.2); chủ dự án chọn, chốt hằng ở M-V3 |
| C-G2 | ADR 4.4: `BackdropFilter.noise` không có seed; `Noise` có `with_seed` | Hạt của backdrop cần seed cố định | Q-G2: seed hằng `GLASS_NOISE_SEED = 0` (nội bộ); hai bảng cạnh nhau có cùng mẫu hạt theo góc của mỗi bảng |
| C-G3 | ADR QĐ-6: "hàm băm" không nêu hàm; phân bố không nêu (chỉ "trung bình 0") | Test tất định cần hàm cụ thể, CPU và GPU cùng bit | A.3.1: băm số nguyên 32 bit (dưới), phân bố đều `[−0,5, 0,5)`; `gl0` dò CPU = GPU từng bit |
| C-G4 | ADR QĐ-6 `saturate`/`grayscale`/`contrast`/`brightness` không nêu hệ số | Hằng độ chói dùng chung với backdrop | `ℓ = (0,2126, 0,7152, 0,0722)` (WP-BACKDROP C-K21); `contrast(c)`: `x ↦ c·x + 0,5·(1 − c)` trên RGB tuyến tính; `grayscale(g) = saturate(1 − g)`; `brightness(b) = b·I` |
| C-G5 | WP-BLUR mục 9: "pass ghép của WP-BLUR là blit; cần pipeline ghép riêng" cho `ColorMatrix`/`Noise` cuối danh sách | Lớp **không** backdrop có `ColorMatrix`/`Noise` cuối danh sách cần pass ghép áp ma trận | Entry `fs_compose` mới (A.3.3), cùng tệp `gpu/backdrop.wgsl` của WP-BACKDROP (đổi tên thành `gpu/compose.wgsl` ở `gl3`, một module) |
| C-G6 | `ENGINE-FX-PLAN.md:157` "hạt cố định theo toạ độ pixel vật lý"; Q16 (chủ dự án): tương đối với góc lớp | Hai câu khác nhau | Theo Q16 (đã quyết): toạ độ pixel vật lý **tương đối** gốc neo của lớp |
| C-G7 | ADR mục 9: không công khai kiểu chưa vẽ được | `BackdropFilter` công khai cần `noise`, `highlight` vẽ được và cửa sổ có `R` | Công khai một đợt ở `gl6` (Q-K1 của WP-BACKDROP, Q-G3); tới đó `Backdrop`, `ColorMatrix`, `Noise` là biến thể riêng của `EffectEntry` nội bộ, không trong `Effect` (WP-BACKDROP 3.1, C-K26) |
| C-G8 | `MANUAL-CHECKS.md` (ADR 8.1 MC-GLASS) | Không có trong repo này (`git ls-files`); có thể ở repo PM | `gl7` thêm mục MC-GLASS vào tệp ma trận kiểm tay ở nơi PM chỉ định (chưa kiểm vị trí) |
| C-G9 | ADR X12 (c) (`0019:720`) | Cần `ColorMatrix` (WP-BACKDROP C-K16) | `gl3` |
| C-G10 | ADR QĐ-6 (`0019:197-198`): phần tử không hữu hạn ⇒ `IDENTITY`; "tính bằng `f32` trong shader" | Hệ số **hữu hạn** rất lớn vẫn tràn `f32` ở bước (3): hàng `[f32::MAX, f32::MAX, −f32::MAX, −f32::MAX, 0]` trên trắng đục, đúng toán học là 0, cho `+∞` khi cộng trái sang phải và NaN khi cộng theo cặp (khoá `cm_overflow_raw`); ADR không nói kết quả | Trần hệ số `COLOR_MATRIX_COEFF_MAX` = 2^64 trong hàm chuẩn hoá (A.3.4); Q-G12 (chủ dự án duyệt 2026-12-21), `then` tính trung gian `f64` (A.3.4, QC của chủ dự án); ghi vào PR ADR của WP-GLASS (bổ sung QĐ-6) trước `gl2` |

## A.2 Hiện trạng (suy ra từ mã ở `2518887`)

- Không có `ColorMatrix`, `Noise`, hàm băm hay `highlight` trong mã. `graphics/effect.rs` chỉ có `BoxShadow` và hằng.
- Nối nguồn WGSL để dùng chung hàm: tiền lệ `concat!(include_str!(..))` (`gpu/pipeline.rs:169`, `:226-230`). Hàm SDF mặt nạ
  (`L-b5`), hàm băm và hằng `ℓ` dùng chung theo cách này (một định nghĩa).
- Mọi phần còn lại dựa trên WP-BACKDROP/WP-BLUR/WP-LAYER chưa có mã (C-K23 của WP-BACKDROP).

## A.3 Thiết kế

### A.3.1 Hạt (`BackdropFilter::noise`, `Effect::Noise`)

- **Hàm băm** (`u32`, giống hệt trên CPU và WGSL): `h(x, y, s)` = `lowbias32(x ^ lowbias32(y ^ lowbias32(s)))`, với
  `lowbias32(v)`: `v ^= v >> 16; v *= 0x7feb352d; v ^= v >> 15; v *= 0x846ca68b; v ^= v >> 16` (nhân mod `2^32`). `x`, `y`
  là toạ độ pixel vật lý **tương đối gốc neo**, ép `u32` (bù hai). Chỉ phép số nguyên: cùng bit trên mọi adapter (dò ở
  `gl0`, 4.096 điểm).
- **Giá trị:** `v = f32(h >> 8) · 2^−24 − 0,5` ∈ `[−0,5, 0,5)`, chính xác trong `f32` (24 bit). Trung bình của phân bố đều
  rời rạc là `−2^−25` (không đúng 0; lệch nhỏ hơn 1/255 của 1/2^17, ghi tài liệu).
- **Áp (QĐ-6):** pixel premultiplied `(r, g, b, a)` ⇒ `(r, g, b) += amount · v · a`, rồi kẹp mỗi kênh vào `[0, a]`; alpha
  không đổi; `a = 0` ⇒ không đổi.
- **Trong backdrop:** áp lên `N` sau `tint` (bước 5′ của WP-BACKDROP 3.6), `amount = noise`, seed `GLASS_NOISE_SEED` (Q-G2),
  gốc neo = góc trên-trái của `box(S)` (hộp pixel hình, làm tròn xuống) **chưa cắt** theo clip. Hạt đi cùng bảng khi bảng
  dịch nguyên pixel; đứng yên khi nền cuộn (X8, M-V3 "hạt không bơi khi cuộn").
- **`Effect::Noise`** (bộ lọc nội dung): cùng hàm, `amount`, `seed` của phần tử, gốc neo theo QĐ-6 (hình nếu có, không thì
  biên nội dung chưa cắt).

### A.3.2 Viền sáng (`highlight`, Q-G1)

- **Khuyến nghị (a), vô hướng:** `d_px` khoảng cách vào trong mép (như mặt nạ `M`), `W = RIM_WIDTH_DP × scale`
  (`RIM_WIDTH_DP = 1`, nội bộ, chốt M-V3). Trọng số `w = clamp(1 − max(d_px, 0) / W, 0, 1)`. Số hạng
  `h = highlight · w · (1, 1, 1, 1)` (trắng premultiplied), `N′ = h + (1 − h.a) · N` (phủ trên `N` đã có hạt).
  Bất biến: `highlight = 0` ⇒ `N′ = N` từng bit; pixel có `d_px ≥ W` không đổi từng bit; hình đối xứng ⇒ viền đối xứng.
- (b) có hướng: `w · (0,3 + 0,7 · max(0, −n̂ · L))`, `L` hướng sáng cố định trên-trái; giống "specular" hơn nhưng thêm hai
  hằng thẩm mỹ. Phản xạ gương thật (Fresnel) là `Refraction::specular` của phần B.

### A.3.3 `ColorMatrix`, `Noise` là bộ lọc nội dung; pass ghép `fs_compose`

- **Cuối danh sách** (sau mọi `Blur`/`DropShadow`): gộp vào pass ghép, 0 pass thêm (X16 (d)). Lớp có `Backdrop`: áp lên
  `C'` trong hàm WGSL dùng chung `content_term` (bước 6 của WP-BACKDROP 3.6), hàm mà **cả** `fs_backdrop` (backdrop chạy)
  **lẫn** `fs_backdrop_solid` (backdrop lùi F1, F2, F3, F5) gọi; không chạm `N` (X12 (c)). Vì vậy backdrop lùi vẫn đổi
  màu/thêm hạt cho nội dung đúng như khi chạy (QĐ-8: lùi `Backdrop` không kéo bộ lọc nội dung theo). Một định nghĩa đuôi
  (`apply_tail`, dùng chung với `fs_compose`), không chép lại trong từng entry. Lớp không backdrop: entry mới
  `fs_compose` (blend src-over premultiplied): `out = (o · filters(M? · C)) over B`, `filters` là đuôi (`apply_tail`),
  `M?` là `M` khi pass ghép là lần đọc đầu của `C` (không pass bộ lọc riêng nào chạy trước; lớp không hình ⇒ `M = 1`),
  ngược lại 1 vì pass đầu đã nhân (WP-BLUR C-B15). Thứ tự theo ADR `0019:125` (bước 2: `M` nhân khi `C` được đọc lần
  đầu, **trước** bộ lọc đầu tiên): nhân `M` rồi mới áp đuôi, ở cả `fs_compose` lẫn `content_term`. Hai thứ tự khác nhau
  khi ma trận dùng kênh alpha (cột alpha hay hằng số ở hàng alpha) tại pixel `0 < M < 1` (ca C.8, khoá
  `mask_order_case`); `Noise` thì giao hoán với `M` (cộng tỷ lệ với `a`, kẹp `[0, a]`).
- **Mọi nơi ghép `C'` gọi `apply_tail`** (review Codex r4, ADR `0019:126`: đuôi "vẫn chỉ áp lên `C'`", tức trên **mọi**
  pixel của `C'`, kể cả phần tràn ngoài hình). Ba nơi và chỉ ba: `fs_compose` (lớp không backdrop); `content_term` của
  `fs_backdrop` (lệnh ghép, trong `Ŝ`); `content_term` của `fs_backdrop_solid` (lùi F1, F2, F3, F5 **và dải tràn** ngoài
  `Ŝ` của lớp backdrop chạy, WP-BACKDROP 3.4 pass 5: dải tràn vẽ bằng `fs_backdrop_solid`, không bằng blit có sẵn).
  Không đường ghép `C'` nào bỏ qua `apply_tail`; chuỗi `Backdrop → Blur → ColorMatrix` (hay `DropShadow` trước
  `ColorMatrix`) đổi màu cả mép mờ, bóng ngoài hình. Test `backdrop_overflow_strip_applies_tail` (`gl3`), đột biến
  PG-20.
- **Đứng trước** `Blur`/`DropShadow`: pass riêng `fs_color_matrix` hoặc `fs_noise` (trong `gpu/effect.wgsl`), ping-pong qua
  target `X` của WP-BLUR P-B, `effect_passes += 1`; nhân `M` nếu là bước đầu (quy tắc `src` của WP-BLUR 3.5).
- **Uniform: đuôi bộ lọc có thẻ loại, giữ thứ tự** (ADR `0019:126`, `:199`, `:203`). Đuôi gộp là dãy **tối đa
  `MAX_EFFECTS_PER_LAYER` = 4 ô**, ô `i` là phần tử thứ `i` của đuôi theo **đúng thứ tự danh sách**, loại trộn tuỳ ý (vd.
  `[Noise(seed = 1), ColorMatrix, Noise(seed = 2)]` là ba ô: Noise, ColorMatrix, Noise). Struct WGSL `FilterTail` có
  **đúng ba trường** (bảng `FilterTail` ở C.1): `kinds: vec4<u32>` (thẻ ô `i`: 0 trống, 1 `ColorMatrix`, 2 `Noise`),
  `seeds: vec4<u32>` (seed của ô Noise, 0 ở ô khác), `params: array<vec4<f32>, 20>` (ô `i` dùng `params[5i .. 5i + 5]`:
  `ColorMatrix` đủ 20 `f32`; `Noise` dùng `params[5i].x = amount`, phần còn lại 0). Hai trường **không** thuộc
  `FilterTail` mà thuộc struct chứa nó (`ComposeParams`, `BackdropParams` sau `gl3`), mỗi lớp một lần, sau trường `tail`:
  `anchor: vec2<i32>` (gốc neo hạt; mọi `Noise` của một lớp có cùng gốc neo theo QĐ-6) và `count: u32` (số ô dùng,
  0..4). Shader lặp `i = 0 .. count` và rẽ theo `kinds[i]`: áp đúng một phép mỗi ô, không gộp, không sắp lại. Seed để ở
  `vec4<u32>` riêng, không `bitcast` vào `f32` (tránh mẫu bit NaN qua bộ nhớ uniform). Cỡ (mô hình
  `changes/WP-BACKDROP-model/model.py`, khoá `compose_params`, `backdrop_params_glass`, `single_filter_params`; offset,
  cỡ, align từng trường ở bảng bố cục C.1, sinh từ bảng `STRUCTS` duy nhất của mô hình, luật WGSL không gian uniform):
  `ComposeParams` (lớp không backdrop) = `tail: FilterTail` + `mask_rect`, `mask_radii`, `anchor`, `c_origin`,
  `opacity`, `flags`, `count` ⇒ raw 412 ⇒ **416 B** ≤ `SIZE` 656; `BackdropParams` của WP-BACKDROP (raw 148) + số hạng
  glass `glass: vec4<f32>` (`noise`, `highlight`, `W`, 0) + `tail: FilterTail` + `anchor`, `count` ⇒ raw 540 ⇒
  **544 B** ≤ 656; ô của pass riêng (`fs_color_matrix`/`fs_noise`, một ô có thẻ) raw 164 ⇒ **176 B**. Cả ba nằm trong
  ô U-B có sẵn: stride vẫn `roundUp(256, 656) = 768` B (alignment 256 của `Limits::default()`), nên mô hình byte
  uniform của WP-BACKDROP 3.5 (`(số pass hiệu ứng + 1) × 768`) **không đổi**; nếu đứng riêng, stride là 512 B cho
  416 B và 768 B cho 544 B.
  `min_binding_size` của layout ghép backdrop (cả `fs_backdrop` lẫn `fs_backdrop_solid`, A.3.3 dưới) là 544 từ `gl3`;
  test `backdrop_uniform_size_matches_wgsl` của WP-BACKDROP (`bk6`) chạy lại với 544 và 544 − 16 (như
  `effect_uniform_size_matches_wgsl` của WP-BLUR), `compose_uniform_size_matches_wgsl` mới cho 416.
- **Mã hoá trên CPU** (`gpu/compose.rs`, `pub(crate)`, thuần): `encode_tail(&[EffectEntry]) -> FilterTail` nhận đuôi đã tách (danh sách nội bộ của WP-BACKDROP 3.1: `ColorMatrix`,
  `Noise` là biến thể riêng của `EffectEntry` tới `gl6`)
  (WP-BLUR `check_chain` đã bảo đảm ≤ 4 phần tử), ghi ô theo chỉ số danh sách; test đặt giá trị trên bytes (C.1).
- **Biên (QĐ-12):** lề 0 (pixel alpha 0 giữ trong suốt), `effect_chain_bounds` thêm hai bước lề 0.
- **Phương án lùi:** gộp ⇒ chỉ khi cả lớp lùi; pass riêng ⇒ không cấp được `X` ⇒ bỏ bước (H-B của WP-BLUR: bước pass riêng
  không có bậc hạ, `d` không áp); `effects_skipped`.

### A.3.4 Preset và API (công khai ở `gl6`, Q-K1/Q-G3)

Visibility theo mốc `gl2`..`gl7` (review Codex r6, CHẶN; WP-BACKDROP 3.1, C-K26, bảng sinh `table:api`): `Effect` công
khai (WP-BLUR `bl9`) **không** có biến thể mới trước `gl6`; `ColorMatrix`, `Noise` là biến thể riêng của `EffectEntry`
(`pub(crate)`), kiểu `pub(crate)`. `gl6` chuyển chúng (cùng `Backdrop`) vào `Effect` và đổi kiểu sang `pub`; vì `Effect`
đã `#[non_exhaustive]`, đó là thay đổi cộng thêm. Tới bước công khai của từng hiệu ứng (`gl6`, `rf6`), test và mô tả
gọi đúng tên nội bộ: dựng bằng `with_effect_entries` (cửa duy nhất vào danh sách; `with_effects` đi qua nó), đọc bằng
`effect_entries()`. `with_effects` chỉ nhận và `effects()` chỉ trả phần tử `Effect`, nên không dựng hay thấy được
`ColorMatrix`, `Noise` (tới `gl6`), `Refraction` (tới `rf6`). Bản glassplan-fix8 dùng quy ước "`effects()` nói về kiểu
chưa công khai nghĩa là `effect_entries()`" và đặc tả test của `gl2`, `rf2` đòi `effects()` chứa phần tử mà `effects()`
không thể trả (review Codex r9, CHẶN); quy ước đó bỏ. Luật `check_test_api` của mô hình (WP-BACKDROP 5.1, bảng sinh
`table:test_api`) tự trích tên API trong cột test của mọi hàng bước (đường dẫn `a::b`, lời gọi `ident()` và
`ident(..)` có đối số, hai hàm dựng danh sách) và kiểm bước giao cùng loại phần tử; tên chưa đăng ký là lỗi (review Codex
r10: bản fix9 không thấy lời gọi có đối số). Tên trần không ngoặc (trường, biến, tên kiểu) không tự trích.

```rust
// graphics/effect.rs (phác thảo, chỉ mục ADR 4.4). gl2..gl7:
pub(crate) enum EffectEntry { Effect(Effect), Backdrop(BackdropFilter), ColorMatrix(ColorMatrix), Noise(Noise) }
impl From<ColorMatrix> for EffectEntry; impl From<Noise> for EffectEntry;   // gl6: qua Effect::ColorMatrix/Noise
pub(crate) struct ColorMatrix { pub m: [f32; 20] }  // gl6: pub. IDENTITY, new, saturate, brightness, contrast, grayscale, then
pub(crate) struct Noise { pub amount: f32, pub seed: u32 }  // gl6: pub. new, with_seed
// gl6: pub enum Effect { Blur(..), DropShadow(..), Backdrop(BackdropFilter), ColorMatrix(ColorMatrix), Noise(Noise) }
impl BackdropFilter {
    pub fn glass(tint: Color) -> Self;
    #[must_use] pub fn with_noise(self, amount: f32) -> Self;      // chữ ký như ADR 0019 4.4
    #[must_use] pub fn with_highlight(self, amount: f32) -> Self;
}
```

- Kẹp: `amount`, `noise`, `highlight` NaN ⇒ 0, kẹp `[0, 1]`; `ColorMatrix::new` phần tử không hữu hạn ⇒ `IDENTITY` (ADR);
  mọi phần tử hữu hạn kẹp vào `[−2^64, 2^64]` (`COLOR_MATRIX_COEFF_MAX`, `pub(crate)`, ghi trong rustdoc; C-G10, Q-G12).
- **Tràn số học của `ColorMatrix` (C-G10).** Bước (3) của QĐ-6 tính `c'ᵢ = Σⱼ m[5i + j] · cⱼ + m[5i + 4]` bằng `f32`.
  Không trần, hệ số hữu hạn lớn tràn: hàng `[f32::MAX, f32::MAX, −f32::MAX, −f32::MAX, 0]` trên trắng đục (đúng là 0)
  cho `+∞` (cộng trái sang phải) hoặc NaN (cộng theo cặp), tuỳ thứ tự mà WGSL không cố định (khoá `cm_overflow_raw`).
  Quy tắc: hàm chuẩn hoá (dùng chung cho hàm dựng và `with_effect_entries`) kẹp mọi phần tử hữu hạn vào `[−2^64, 2^64]`, giữ dấu;
  phần tử trong miền giữ nguyên bit, trừ `−0` lưu `+0` (cho `then`, dưới). 2^64 đúng trong `f32` (khoá `cm_coeff_max_is_f32`), là luỹ thừa của 2 nên mọi tích
  `±2^64 · 1` và tổng riêng phần của ca trên đúng tuyệt đối theo mọi thứ tự (khoá `cm_overflow_normalized`: 0 cả hai
  thứ tự). Chặn trên: `|cⱼ| ≤ 255` (`c = R/A`, `A ≥ 1/255` trên target 8 bit) ⇒ `|c'ᵢ| ≤ 4 · 2^64 · 255 + 2^64`,
  log₂ ≈ 74 < 128 = log₂ `f32::MAX` (khoá `cm_bound_worst_log2`, `f32_max_log2`). Trong pass ghép `A` là tích `M · a`
  nên có thể nhỏ hơn 1/255, nhưng `R/A` vẫn là `r/a` cộng sai số làm tròn; biên an toàn rộng hơn nhiều: mọi `|cⱼ| ≤ 2^61`
  giữ `4 · 2^64 · |cⱼ| + 2^64 ≤ f32::MAX` (khoá `cm_safe_c_log2` = 61). Vì vậy bước (3) không ra `±∞` hay NaN, và phép
  kẹp ở bước (4) luôn xác định. Lý do chọn: (i) cùng kiểu Q-K3 (giá trị hữu hạn ngoài miền an toàn kẹp về trần, không
  lỗi, shader không thấy `∞`) và cùng nguyên tắc ADR `0019:185` ("lỗi dữ liệu chỉ ở bước dựng cấu trúc, còn giá trị số
  ngoài miền thì kẹp"); (ii) không kẹp kết quả trung gian không hữu hạn: `∞ − ∞` ra NaN, kết quả phụ
  thuộc thứ tự cộng/FMA của adapter (CPU ≠ GPU, trái tất định), và WGSL cho phép cài đặt giả định không có tràn, vô cực,
  NaN khi chạy shader (theo hiểu biết, chưa trích dòng đặc tả); (iii) không trả lỗi kiểu Q-K2 (`InvalidEffect`): Q-K2
  dành cho màu không hữu hạn, còn ADR đã chọn chuẩn hoá (không lỗi) cho `ColorMatrix`. Không đổi quy tắc không hữu hạn
  ⇒ `IDENTITY` của ADR. Mọi hệ số có ý nghĩa thẩm mỹ (bão hoà, độ tương phản, đảo màu: `|m|` cỡ vài đơn vị) không bị chạm.
- **`then` tính trung gian bằng `f64`** (Q-G12 đã duyệt; QC của chủ dự án 2026-12-21: "phép nhân hai hệ số 2^64 vẫn có
  thể tràn f32"). `a.then(b)` (áp `a` rồi `b`) theo đúng thứ tự: (1) **kẹp đầu vào**: chuẩn hoá `a` và `b` bằng hàm
  chuẩn hoá chung (trường `m` công khai gán thẳng được); (2) **nhân và cộng trong `f64`**:
  `r[i][k] = Σⱼ b[i][j] · a[j][k]`, cột hằng `k = 4` cộng thêm `b[i][4]`, cộng trái sang phải `j = 0..3` rồi cộng hằng
  (một thứ tự, CPU, tất định); (3) **kẹp kết quả** vào miền bằng cùng hàm chuẩn hoá, còn trong `f64`
  (`[−2^64, 2^64]`); (4) **ép `f32`** (làm tròn gần nhất; giá trị đã trong miền nên không tràn); (5) **`−0` ⇒ `+0` trên
  giá trị `f32` đã ép** (review Codex r6). Thứ tự (4) rồi (5) là bắt buộc: phép ép làm tròn số `f64` âm rất nhỏ về `−0`
  (`−2^-149 · 0,5 = −2^-150`, nửa đường giữa `−2^-149` và `−0`, làm tròn về chẵn ra `−0`), nên chuẩn hoá dấu ở (3)
  (bản glassplan-fix5) không thấy số này (khác 0 trong `f64`) và kết quả mang bit `80000000` (hàng "underflow về `−0`"
  của bảng dưới, cột "bản fix5"). Vì sao: hai đầu vào đã kẹp vẫn cho tích
  `2^64 · 2^64 = 2^128` > `f32::MAX`, tức `+∞` nếu tính bằng `f32`, và tổng các tích trái dấu thành NaN (`∞ − ∞`); hàm
  chuẩn hoá khi đó đưa cả ma trận về `IDENTITY` (cột cuối bảng dưới: "⇒ 1"), mất phép nhân mà không báo. Trong `f64`
  mọi `|r| ≤ 4 · 2^128 + 2^64`, xa `f64::MAX`, nên bước (2) luôn hữu hạn và bước (3) kẹp về trần đúng dấu. `−0` ⇒ `+0`
  ở hàm chuẩn hoá để `IDENTITY.then(m)` và `m.then(IDENTITY)` bằng `m` đã chuẩn hoá **từng bit**: với `m[i][k] = −0`,
  tổng `−0 + (+0)` (tích `0 · m[j][k]` của các hàng khác) ra `+0` theo IEEE. Bất biến của kết quả `then`: không phần tử
  nào là `−0` (bước 5), như mọi ma trận ra từ hàm chuẩn hoá. Ca kiểm (mô hình, khoá `cm_then_cases`,
  `cm_then_identity_bitwise`; test `color_matrix_then_huge_no_overflow`, `color_matrix_then_identity_bitwise`,
  `color_matrix_then_underflow_positive_zero` ở `gl2`; đột biến PG-22, PG-23, PG-24):

  <!-- model:table cm_then -->
  | Ca | `a` | `b` | phần tử của `a.then(b)` | trung gian `f64` | kết quả (bước 1–5) | bit `f32` của kết quả | bit nếu `−0` ⇒ `+0` trước khi ép (bản fix5) | trung gian `f32` (PG-22): thô ⇒ sau chuẩn hoá |
  |---|---|---|---|---|---|---|---|---|
  | `2^64 × 2^64` | `IDENTITY`, `m[0] = 2^64` | như `a` | `r[0][0]` | `2^128` | `2^64` | `5F800000` | `5F800000` | `+∞` ⇒ 1 |
  | bốn tích cùng dấu | cột 0 = `2^64` | hàng 0 = `2^64` | `r[0][0]` | `2^130` | `2^64` | `5F800000` | `5F800000` | `+∞` ⇒ 1 |
  | hai dương, hai âm | cột 0 = `2^64` | hàng 0 = `[2^64, 2^64, −2^64, −2^64, 0]` | `r[0][0]` | 0 | 0 | `00000000` | `00000000` | NaN ⇒ 1 |
  | tổng gần trần | cột 0 = 1 | hàng 0 = `[2^64, 2^64, 2^64, 2^64, 0]` | `r[0][0]` | `2^66` | `2^64` | `5F800000` | `5F800000` | `2^66` ⇒ `2^64` |
  | underflow về `−0` | `IDENTITY`, `m[0] = −2^-149` | `IDENTITY`, `m[0] = 0,5` | `r[0][0]` | `−2^-150` | 0 | `00000000` | `80000000` | 0 ⇒ 0 |
  | `IDENTITY` hai phía | 6 ma trận `f32` (gồm `±2^64`, `−0`) | `IDENTITY` | mọi | — | bằng `m` đã chuẩn hoá từng bit | — | — | — |
  <!-- /model:table -->

- **Trường công khai gán thẳng (I-B14 của WP-BLUR, review r2b).** `ColorMatrix::m`, `Noise::amount` (và mọi trường
  `f32` của `BackdropFilter`, `Refraction`) là trường `pub`, nên giá trị qua được hàm dựng chưa chắc là giá trị nằm trong
  danh sách. `with_effect_entries` (cửa duy nhất vào danh sách; `with_effects` đi qua nó) chạy **lại cùng hàm chuẩn hoá** của hàm dựng cho từng phần tử
  và lưu bản đã chuẩn hoá: `ColorMatrix` có phần tử không hữu hạn ⇒ lưu `IDENTITY` (cả ma trận, như `new`), phần tử
  hữu hạn kẹp `[−2^64, 2^64]`; `Noise::amount` NaN ⇒ 0, kẹp `[0, 1]`; `seed` giữ. `effect_entries()` trả bản đã chuẩn hoá,
  nên mọi `f32` trong đó hữu hạn và `layer == layer.clone()` (I-B14); `Refraction` theo bảng chuẩn hoá B.2 (gồm `bevel`
  `+∞`, review Codex r5). Một hàm chuẩn hoá mỗi kiểu, hàm dựng và `with_effect_entries` gọi chung (không chép quy tắc).
- `glass(t₁).with_tint(t₂).effective_fallback()` = `t₂` alpha 1 (X1 (i)).

### A.3.5 Phương án lùi có thông số (QĐ-8)

| Ca | Ảnh | Đếm |
|---|---|---|
| `Backdrop`/`glass` lùi (F1, F2, F3, F5 của WP-BACKDROP) | hình đặc `F = effective_fallback()` (alpha 1), mặt nạ `M`, `opacity`; **không** hạt, **không** viền của glass; nội dung lớp và đuôi `ColorMatrix`/`Noise` của nó vẫn áp qua `content_term` (A.3.3) | `effects_skipped += 1` |
| `ColorMatrix`/`Noise` gộp, cả lớp lùi (gồm F4 của WP-BACKDROP) | nội dung không đổi màu/không hạt | `+1` mỗi phần tử (trong `1 + số hiệu ứng`) |
| `ColorMatrix`/`Noise` pass riêng, thiếu `X` | bỏ bước và mọi bước sau (H-B bỏ đuôi) | `+ (n − m)` |

### A.3.6 Ngân sách (đăng ký trước)

| # | Hạng mục | Tiêu chí | Đo |
|---|---|---|---|
| N-G1 | GPU: S-GL4 (S-BD4 với `glass(trắng 0,12)`) trừ S-BD4 cùng σ | ≤ 0,1 ms 1080p, ≤ 0,15 ms 1440p | RTX (#116) |
| N-G2 | GPU: Glass Dashboard 1440p (M-V3) | ≤ 1,7 ms p95; khung p99 ≤ 6,94 ms nếu màn hình 144 Hz | RTX + cửa sổ (cần WP-SCENE) |
| N-G3 | Byte: Glass so backdrop trần | **0 B** target thêm (bộ đếm `backdrop_bytes` bằng nhau; CI) | CI |
| N-G4 | Pass: Glass so backdrop trần; hai `ColorMatrix` cuối so một | `effect_passes`, `passes` bằng nhau (X16 (d); CI) | CI |
| N-G5 | `ColorMatrix` pass riêng | `effect_passes += 1`, byte `X` = `\|T\| × 4` nếu chưa có (CI) | CI |

## A.4 Bất biến

| # | Bất biến | Kiểm bằng |
|---|---|---|
| I-G1 | `noise = 0`, `highlight = 0` ⇒ ảnh bằng backdrop trần từng byte | `glass_zero_terms_equal_backdrop` |
| I-G2 | Hạt tất định: hai lần chạy bằng tuyệt đối; dịch bảng nguyên pixel ⇒ mẫu hạt dịch theo; nền cuộn ⇒ mẫu hạt (phần hạt tách được trên nền phẳng) không đổi | X8 `noise_deterministic`, `noise_follows_layer`, `noise_static_when_background_scrolls` |
| I-G3 | Băm CPU = GPU từng bit | `noise_hash_cpu_equals_gpu` (`gl0` dò, `gl1` test) |
| I-G4 | Viền chỉ đổi pixel `d_px < W` | `highlight_confined_to_rim` |
| I-G5 | `ColorMatrix` theo QĐ-6 năm bước; pixel alpha 0 giữ trong suốt; không gộp danh sách | X16 (a)–(f) |
| I-G6 | Glass không thêm target, không thêm pass so backdrop trần | N-G3, N-G4 |
| I-G7 | Lùi của glass không có hạt/viền, bằng ảnh lùi của backdrop trần từng byte | `glass_fallback_equals_backdrop_fallback` |

## A.5 Các bước (mọi bước ≤ M)

| Bước | Nội dung | Test (tên) | Cần | Cỡ |
|---|---|---|---|---|
| **gl0** | Dò trên home1, không commit mã thăm dò: D-G1: băm `lowbias32` CPU = WGSL từng bit (4.096 điểm, llvmpipe); D-G2: `size_of` của `EffectEntry` có biến thể tạm `ColorMatrix` (80 B), `Effect`, `EffectList`, `LayerPrimitive` và byte cấp phát mỗi lớp, so cận trên hàng `gl2` của bảng `table:effect_ram` (WP-BACKDROP 3.1, review Codex r7; C.2); D-G3: baseline S-GL4 | (báo cáo) | `bk6` | S |
| **gl1** | Tham chiếu CPU: mở rộng `backdrop_ref` với hạt, viền (Q-G1), `color_matrix_ref` (năm bước `f64`), băm (hàm theo D-G1 của `gl0`); mô hình khoảng | `color_matrix_ref_x16_cases` (X16 (a), (b), (c), (f)), `color_matrix_ref_huge_coeffs` (ca C-G10 sau chuẩn hoá: kênh R ra đúng 0), `compose_ref_mask_order_and_strip_cases` (hai ca tay C.8: `mask_order_case`, `strip_tail_case`, đúng và bản sai), `noise_hash_reference_values` (bảng cố định), `glass_ref_highlight_cases`, `glass_ref_zero_terms_identity` | `gl0`, `bk1` | M |
| **gl2** | API `pub(crate)`: `ColorMatrix`, `Noise` là biến thể riêng của `EffectEntry` (**không** thêm vào `Effect`, WP-BACKDROP 3.1, bảng `table:api`), `glass`, `with_noise`, `with_highlight`; `check_chain` thẻ thật; đo `size_of` (WP-BACKDROP 3.1) đối chiếu D-G2 của `gl0`; kẹp; ca visibility của `ColorMatrix`, `Noise` ở `gl5` (cần API công khai của `bl9`, mà `gl2` không cần; WP-BACKDROP 3.1, review Codex r7) | `color_matrix_ctor_nonfinite_identity`, `color_matrix_ctor_clamps_huge_coeffs` (`new` với cùng bốn hệ số ±`f32::MAX` ⇒ ±2^64; giá trị f32 kề dưới 2^64 giữ bit), `with_effect_entries_normalizes_direct_fields` (lớp dựng bằng `with_effect_entries` qua `From`, đọc lại bằng `effect_entries()`; gán thẳng `m[0]`, `m[4]`, `m[19]` = NaN, `+∞`, `−∞` lần lượt ⇒ `effect_entries()` chứa `ColorMatrix::IDENTITY`; ma trận hữu hạn trong `[−2^64, 2^64]` (cả ngoài `[0, 1]`, cả đúng ±2^64) giữ nguyên bit, trừ `−0` lưu `+0`; gán thẳng `m[0] = m[1] = f32::MAX`, `m[2] = m[3] = −f32::MAX` ⇒ lưu `2^64, 2^64, −2^64, −2^64` (bit), phần còn lại giữ; `Noise::amount` gán NaN, 2, −1 ⇒ 0, 1, 0; mỗi ca `layer == layer.clone()` và không phần tử `f32` nào của `effect_entries()` không hữu hạn), `color_matrix_then_is_product`, `color_matrix_then_huge_no_overflow` (bốn ca tràn của bảng `table:cm_then` A.3.4: phần tử `r[0][0]` có bit bằng cột "bit `f32` của kết quả", mọi phần tử của kết quả `is_finite()`; kỳ vọng viết sẵn), `color_matrix_then_underflow_positive_zero` (hàng "underflow về `−0`" của bảng đó: `r[0][0].to_bits()` bằng cột "bit `f32` của kết quả", khác cột "bản fix5"; và không phần tử nào của kết quả có bit `−0`; PG-24), `color_matrix_then_identity_bitwise` (`IDENTITY.then(m)` và `m.then(IDENTITY)` bằng `m` đã chuẩn hoá từng bit (`to_bits`) với các ma trận của hàng cuối bảng, gồm `±2^64` và `−0`), `noise_ctor_clamps`, `glass_preset_values`, X1 `glass_fallback_follows_tint` | `bk2` | S |
| **gl3** | GPU bộ lọc nội dung: `fs_color_matrix`, `fs_noise` (pass riêng), gộp cuối danh sách trong `fs_compose` (lớp không backdrop) và trong `fs_backdrop` (áp lên `C'`) | X16 (d) `color_matrix_tail_no_extra_pass`, X16 (e) đột biến trong kit, `color_matrix_gpu_in_interval`, `color_matrix_gpu_huge_coeffs` (nội dung trắng đục mã 255, `IDENTITY` với hàng R `[f32::MAX, f32::MAX, −f32::MAX, −f32::MAX, 0]` qua hàm dựng **và** qua gán thẳng: pixel ra đúng mã `(0, 255, 255)`; ca này đúng tuyệt đối sau chuẩn hoá nên không cần khoảng), X12 (c) `backdrop_grayscale_content_keeps_backdrop`, `backdrop_solid_fallback_keeps_content_tail` (lớp có `Backdrop`, nội dung đục một nửa hình, đuôi `ColorMatrix::grayscale(1)`; ép backdrop lùi hai cách: `FORCE_BACKDROP_SOLID` và `DENY_SCENE_R` (F1) của WP-BACKDROP 3.8: pixel nội dung trong khoảng 8 bit của tham chiếu CPU áp đuôi, kênh R = G = B, khác ảnh cùng cảnh không đuôi; pixel hình ngoài nội dung bằng `F`; `effects_skipped == 1` (chỉ `Backdrop`); X12 (c) phía lùi), X8 cho `Noise` (`noise_deterministic`, `noise_follows_layer`), `noise_hash_cpu_equals_gpu` (I-G3, xác nhận D-G1 của `gl0` trong test), `color_matrix_before_blur_separate_pass`, `compose_tail_encode_order` (CPU: `[Noise(seed = 1), ColorMatrix(brightness(0,5)), Noise(seed = 2)]` ⇒ `kinds = [2, 1, 2, 0]`, `seeds = [1, 0, 2, 0]`, `params[0].x = amount`, `params[5..10]` = ma trận, `count = 3`; byte kỳ vọng viết sẵn), `compose_mixed_tail_order_gpu` (đầu vào và kỳ vọng cố định ở A.6 "Ca cố định của đuôi trộn loại"), `backdrop_overflow_strip_applies_tail` (A.3.3 "Mọi nơi ghép `C'`": lớp có `Backdrop` và hình, nội dung đục nhỏ giữa hình, hai chuỗi `[Backdrop, Blur(σ 4 dp), ColorMatrix::brightness(0,5)]` và `[Backdrop, DropShadow(offset (0, 12) dp, σ 4 dp), ColorMatrix::brightness(0,5)]`; đo các pixel **ngoài** hộp hình có `a_C' > 0` (mép mờ, bóng): mỗi pixel trong khoảng 8 bit của tham chiếu CPU `(o · tail(C')) over B` và khác ảnh cùng cảnh không đuôi; chạy cả backdrop chạy thật và ép lùi `FORCE_BACKDROP_SOLID`; ca tay ở C.8, khoá `strip_tail_case`), `compose_mask_before_tail_gpu` (lớp không backdrop, hình bo góc, nội dung đục, đuôi một `ColorMatrix` có hàng alpha `a' = 0,5·a + 0,25`: mọi pixel mép có `0 < M < 1` trong khoảng 8 bit của tham chiếu `(o · filters(M · C)) over B`; ca tay ở C.8, khoá `mask_order_case`) | `gl2`, `bk7` | M |
| **gl4** | Số hạng glass trong `fs_backdrop`: hạt `noise`, viền `highlight` | `glass_zero_terms_equal_backdrop` (I-G1), `noise_static_when_background_scrolls`, `highlight_confined_to_rim`, `highlight_symmetric_shape`, `glass_gpu_in_interval` (G-K2 mở rộng), `glass_fallback_equals_backdrop_fallback` (I-G7), N-G3/N-G4 bộ đếm | `gl3`, `bk9` | M |
| **gl5** | Ngân sách, damage, ngẫu nhiên, đột biến cho phần mới: H-B với bước `ColorMatrix`/`Noise` pass riêng; ngẫu nhiên GPU thêm 500 cảnh glass; kit PG-1..PG-25; ca visibility của `gl2` (doctest của WP-BACKDROP `bk10`; tổ tiên của `gl5` có `bk10`, `bl9`) | `ladder_color_matrix_step_skipped`, `glass_random_gpu_scenes`, `effect_variants_not_public_before_gl6` mở rộng (cặp `compile_fail`/đối chứng cho `Effect::ColorMatrix`, `Effect::Noise`, kiểu `ColorMatrix`, `Noise`), kit (kết quả trong PR) | `gl4`, `bk13` | M |
| **gl7** | **M-V3, cổng trước công khai** (Q-K15 của WP-BACKDROP, chủ dự án 2026-12-21: "xem ảnh tại bk8/M-V3 trước khi công khai"): demo Glass Dashboard là test `#[ignore]` mở cửa sổ **trong** crate (API còn `pub(crate)`, `examples/` là crate ngoài nên chưa dùng được; ghi rõ trong PR), cảnh đo S-GL-DASH, mục MC-GLASS (C-G8), số N-G1/N-G2 (so baseline D-G3 của `gl0`); ảnh biên MSAA của ca Q-K15 (gốc 4 mẫu, WP-BACKDROP 3.4 và A.6) cùng kết quả oracle I-K17 ("resolve rồi vẽ 1 mẫu"; ngoài `Ŝ` bằng ảnh không lớp từng byte khi lớp không có nội dung tràn, dải tràn của bóng/mép mờ theo oracle `(o · tail(C')) over B₀` của I-K17 (b)); chủ dự án xem (vòng chỉnh +0,5–1 ngày mỗi vòng, kế hoạch FX). **Đạt** = chủ dự án duyệt ảnh glass và ảnh biên MSAA; **không đạt** biên MSAA ⇒ dừng, không sang `gl6`, thử phương án (c) của Q-K15 ở việc riêng (WP-BACKDROP 3.4 (4)) | bộ đo của `bk14` (WP-BACKDROP 7.2, 7.3; `bk14` là tổ tiên qua cột "Cần", review Codex r8), ảnh/video và ảnh biên MSAA đính kèm PR, oracle I-K17 | `gl5`, `bk14`, WP-SCENE (cửa sổ có `R`) | M |
| **gl6** | **Công khai một đợt** (Q-K1, Q-G3), **chỉ sau khi `gl7` đạt**: chuyển `EffectEntry::{Backdrop, ColorMatrix, Noise}` thành `Effect::Backdrop`, `Effect::ColorMatrix`, `Effect::Noise` (cộng thêm: `Effect` đã `#[non_exhaustive]` từ `bl9`; xoá biến thể riêng, đổi thân `From`; hàng `gl6` của bảng `table:api` WP-BACKDROP 3.1), `BackdropFilter` (đủ trường, `glass`), `ColorMatrix`, `Noise`, `MAX_BACKDROPS`, `FrameStats::backdrops` sang `pub`; `SDK.md`, `RELEASE_NOTES.md`, CODEMAP; doctest không GPU (dựng giá trị) và ` ```no_run ` cho ví dụ vẽ; demo của `gl7` chuyển thành `examples/glass_dashboard.rs` dùng API công khai (CI chỉ biên dịch) | `check_user_docs.py`, doctest; X2 ca công khai; ca `compile_fail` của `effect_variants_not_public_before_gl6` cho ba biến thể đổi thành doctest biên dịch được (ca `Refraction` giữ `compile_fail` tới `rf6`) | `gl7` đạt (chủ dự án duyệt M-V3, gồm biên MSAA của Q-K15), quyết định Q-G1 (dạng công thức), Q-G2, Q-G3, Q-G4 | M |

Thứ tự thực hiện là **`gl0` ⇒ … ⇒ `gl5` ⇒ `gl7` ⇒ `gl6`** (hàng `gl7` đứng trước `gl6` trong bảng vì vậy). Số hiệu giữ
nguyên vì quyết định Q-K1 của chủ dự án nêu "Công khai một đợt ở gl6"; `gl7` là mốc M-V3, không công khai gì.

Tổng phần A: **8 bước** (2 S: `gl0`, `gl2`; 6 M).

**Đồ thị phụ thuộc (một thứ tự duy nhất):** `gl5` + `bk14` (bộ đo) + WP-SCENE ⇒ `gl7` (M-V3, cổng) ⇒ `gl6` (công
khai) ⇒ `rf0`. Cạnh `bk14` ⇒ `gl7` (review Codex r8): `gl7` đo bằng bộ đo của `bk14`, mà `gl5` chỉ cần `bk13`.
Cạnh `gl0` ⇒ `gl1` (review Codex r9): `gl1` dùng kết quả dò D-G1 của `gl0` (băm), `gl2` dùng D-G2, `gl7` dùng
baseline D-G3, nên `gl0` là tổ tiên của mọi bước `gl1`..`gl6` (WP-BACKDROP 5.1, mục "kết quả đo" của `table:flow`);
`gl1` vì vậy chờ `bk6` (cột "Cần" của `gl0`).

- **Mốc API** (review Codex r6; bảng sinh `table:api` và luật `check_api_rules` ở WP-BACKDROP 3.1): `Effect` công
  khai đổi đúng ở `bl9` (WP-BLUR), `gl6` (Q-K1) và `rf6`; `bk2`, `gl2`, `rf2` chỉ thêm biến thể riêng của `EffectEntry`
  (`pub(crate)`). Vì vậy `bk2` đúng dù merge trước hay sau `bl9`, và `rf2` (sau `gl6`) không công khai `Refraction`.
  Doctest kiểm visibility cần API công khai của `bl9`: ở `bk10`, ca của `gl2` dời sang `gl5` (WP-BACKDROP 3.1, 5.1 bảng
  `table:flow`; review Codex r7).

- Lý do: Q-K15 (chủ dự án 2026-12-21) bắt buộc xem ảnh biên MSAA ở M-V3 **trước** khi công khai, và nếu viền không đạt thì
  dừng. Bản trước khuyến nghị công khai trước M-V3 (`gl6` ⇒ `gl7`), trái điều kiện đó (vòng phụ thuộc: `gl6` cần M-V3 đạt,
  M-V3 lại cần `gl6`); bỏ phương án đó.
- Hệ quả: WP-REFRACT (`rf0` cần `gl6`) chờ thêm vòng duyệt M-V3; demo M-V3 không chạy bằng `cargo run --example` tới
  `gl6` (là test `#[ignore]` trong crate). Chỉnh preset/hằng viền **sau** `gl6` vẫn không phá người dùng phát hành nào
  (crate `0.1.0-alpha.1`, `publish = false`; preset ghi "có thể đổi giữa 0.x").

## A.6 Kiểm chứng

- **Cổng:** G-K1..G-K4 của WP-BACKDROP mở rộng (hạt, viền tính chính xác `f64` trên CPU với băm cùng bit; khoảng 8 bit cho
  ảnh cuối). X16 ≤ 1/255 sau lượng tử (ADR). Golden thẩm mỹ: **khoá hồi quy** GPU-vs-GPU llvmpipe ≤ 3/255 giữa lần chạy
  (ADR mục 6, kế hoạch FX), ghim sha256 ảnh tham chiếu CPU (Q-B5), không commit PNG.
- **Ngẫu nhiên:** thêm vào bộ của `bk12`: `noise` ∈ [0, 1], `highlight` ∈ [0, 1], 0–4 `ColorMatrix`/`Noise` ở vị trí ngẫu
  nhiên; oracle khoảng + bộ đếm mô hình.
- **Ca cố định của đuôi trộn loại** (`compose_mixed_tail_order_gpu`, `gl3`; mô hình, khoá `tail_hashes`, `tail_codes`,
  `tail_min_pair_gap_codes`). Lớp hình chữ nhật 32 × 16 px tại `(0, 0)`, scale 1, gốc neo hạt `(0, 0)`, `o = 1`; nội dung
  một rect đục phủ hình, màu sRGB `(231, 231, 231)` (lưu đúng trong target `C` 8 bit), đích nền đen đục. Ba đuôi, mọi
  `Noise` có `amount` 0,5, `ColorMatrix` là `brightness(0,5)`: T1 `[Noise(seed 1), ColorMatrix, Noise(seed 2)]`, T2
  `[ColorMatrix, Noise(1), Noise(2)]`, T3 `[Noise(1), ColorMatrix, Noise(1)]`. Đo bốn pixel `(8, 8)`, `(9, 8)`, `(10, 8)`,
  `(11, 8)` (cách mép ≥ 4 px, `M = 1`). Kỳ vọng (mã sRGB 8 bit, R = G = B vì hạt đơn sắc; tham chiếu `f64` áp đuôi lần
  lượt theo A.3.1, A.3.3 rồi mã hoá sRGB làm tròn): T1 `155, 204, 168, 181`; T2 `157, 223, 146, 161`; T3
  `176, 223, 87, 84`. Tiêu chí: mỗi pixel GPU trong ±1 mã của kỳ vọng **của chính đuôi đó** (kỳ vọng viết sẵn trong test,
  không gọi hàm của `gpu/`). Hai đuôi bất kỳ khác nhau ít nhất 22 mã ở một pixel đo (> 2 lần dung sai), nên đột biến
  PG-13..PG-15 không lọt qua ±1. Cùng ba đuôi chạy trong `fs_backdrop` (lớp thêm `Backdrop` σ 0, nội dung đục phủ trọn
  `Ŝ` ⇒ `a_C' = 1`, `out = C'`) phải cho cùng mã.
- **Đột biến** (dự đoán):

  | # | Đột biến | Bắt bởi |
  |---|---|---|
  | PG-1 | Gộp ma trận của danh sách | X16 (a) |
  | PG-2 | Bỏ kẹp giữa ma trận | X16 (a) |
  | PG-3 | `ColorMatrix` áp lên premultiplied | X16 (f) |
  | PG-4 | Hằng số hàng alpha tô vùng trong suốt | X16 (b) |
  | PG-5 | Hai `ColorMatrix` cuối thành hai pass | X16 (d) |
  | PG-6 | Hạt neo theo vùng target (bị clip cắt) thay gốc neo | `noise_follows_layer` (lớp cuộn qua mép clip) |
  | PG-7 | Hạt neo theo toạ độ khung | `noise_follows_layer` |
  | PG-8 | Hạt đổi alpha | `noise_deterministic` so tham chiếu (kênh alpha) |
  | PG-9 | Hạt áp trước `tint` | `glass_gpu_in_interval` |
  | PG-10 | Viền áp khi `highlight = 0` (bỏ nhân) | I-G1 |
  | PG-11 | Viền ngoài bề rộng `W` | `highlight_confined_to_rim` |
  | PG-12 | Lùi glass vẫn vẽ hạt | I-G7 |
  | PG-13 | Đuôi áp theo loại (mọi ma trận trước, rồi mọi hạt) thay thứ tự danh sách | `compose_mixed_tail_order_gpu` (chuỗi Noise, ColorMatrix, Noise) |
  | PG-14 | Một ô hạt duy nhất (chỉ giữ seed/amount của `Noise` cuối) | `compose_tail_encode_order`, `compose_mixed_tail_order_gpu` (seed 1 ≠ seed 2) |
  | PG-15 | Shader bỏ qua `kinds`, đọc mọi ô như ma trận | `compose_mixed_tail_order_gpu` |
  | PG-16 | `fs_backdrop_solid` không gọi đuôi (nội dung lớp lùi backdrop mất `ColorMatrix`/`Noise`) | `backdrop_solid_fallback_keeps_content_tail` |
  | PG-17 | `with_effect_entries` lưu `ColorMatrix` gán thẳng nguyên trạng (không chuẩn hoá lại) | `with_effect_entries_normalizes_direct_fields` |
  | PG-18 | Chuẩn hoá lại chỉ thay phần tử NaN bằng 0 (không về `IDENTITY` cả ma trận như `new`) | `with_effect_entries_normalizes_direct_fields` |
  | PG-19 | Chuẩn hoá không kẹp phần tử hữu hạn lớn (tràn `f32` ở bước (3)) | `color_matrix_ctor_clamps_huge_coeffs`, `with_effect_entries_normalizes_direct_fields`, `color_matrix_gpu_huge_coeffs` (R ra 255 hoặc không xác định thay 0) |
  | PG-20 | Dải tràn ngoài hình của lớp backdrop vẽ bằng blit thẳng (không qua `content_term`, bỏ đuôi) | `backdrop_overflow_strip_applies_tail` (pixel mép mờ, bóng ngoài hình ra `(o · C') over B`, không phải `(o · tail(C')) over B`; ca tay C.8) |
  | PG-21 | `fs_compose`/`content_term` nhân `M` **sau** đuôi (`M · filters(C)`) | `compose_mask_before_tail_gpu`, `compose_ref_mask_order_and_strip_cases` (ca tay C.8) |
  | PG-22 | `then` nhân/cộng trung gian bằng `f32` (QC của chủ dự án khi duyệt Q-G12) | `color_matrix_then_huge_no_overflow` (ca `2^64 × 2^64`: `+∞` ⇒ cả ma trận `IDENTITY`, `r[0][0] = 1` thay `2^64`); mô hình: đột biến loại *then* |
  | PG-23 | Hàm chuẩn hoá giữ `−0` (không `+0`) | `color_matrix_then_identity_bitwise` (bit của `−0` thành `+0` sau `then`) |
  | PG-24 | `then` chuẩn hoá dấu số 0 **trước** khi ép `f32` (bản glassplan-fix5, review Codex r6) | `color_matrix_then_underflow_positive_zero` (hàng "underflow về `−0`" của bảng `table:cm_then`: bit `f32` của `r[0][0]` phải là cột "bit của kết quả", không phải cột "bản fix5"); mô hình: đột biến loại *then* |
  | PG-25 | `ColorMatrix`/`Noise` thêm thẳng vào `Effect` ở `gl2` (công khai sớm, review Codex r6) | `effect_variants_not_public_before_gl6` (ca `compile_fail` của `Effect::ColorMatrix`/`Effect::Noise` biên dịch được); mô hình: đột biến loại *API* |

## A.7 Rủi ro

| # | Rủi ro | Giảm |
|---|---|---|
| R-G1 | Thẩm mỹ cần nhiều vòng (M-V3): công thức viền, preset đổi sau công khai | Preset ghi "có thể đổi giữa 0.x" (ADR R-4); tham số tường minh là hợp đồng; crate alpha, `publish = false`, M-V3 (`gl7`) đứng **trước** công khai (`gl6`, Q-K15), nên vòng chỉnh đầu xong khi API còn `pub(crate)`; chỉnh preset/hằng viền sau `gl6` không phá người dùng phát hành (crate alpha, `publish = false`) |
| R-G2 | Hạt 0,03 trên 8 bit: biên độ ±0,015 **tuyến tính** (khoá `noise_003_linear`; ±3,8 bước nếu lượng tử 8 bit **tuyến tính**, khoá `noise_003_linear_code_amplitude`, chỉ để so). Ảnh kiểm chứng lưu **mã sRGB** 8 bit, nơi biên độ phụ thuộc nền (khoá `noise_003_srgb_steps`, nền xám đục mã `c` ⇒ số mã lên/xuống): `c` = 0: +33/−0; 32: +16/−32; 64: +9/−10; 128: +4/−4; 192: +2/−2; 255: +0/−2 (−0 và +0 do kẹp ở 0 và 1); lớn nhất 33 mã ở nền đen (khoá `noise_003_srgb_max`), nhỏ nhất 2 mã từ nền mã 190 (khoá `noise_003_srgb_min`). Ca cụ thể (khoá `noise_003_case_9_8`): pixel `(9, 8)`, seed 1, nền đen đục ⇒ mã sRGB 32. Dải màu do bão hoà 1,8 khuếch đại | ĐO-K4 của WP-BACKDROP; khoảng/dung sai của test hạt trên ảnh tính qua hàm mã hoá sRGB (tham chiếu `f64` rồi mã hoá, như A.6), không dùng một biên độ mã cố định; Q10 (`Rgba16Float`) chỉ khi có hai bằng chứng |
| R-G3 | Hai bảng cạnh nhau cùng mẫu hạt (seed hằng) thấy lặp | M-V3 xem; Q-G2 |
| R-G4 | `EffectEntry` (từ `gl2`) rồi `Effect` (từ `gl6`) lớn hơn (80 B với `ColorMatrix`), cộng bản sao `public` của `EffectList` tới `rf6`: display list tốn RAM | Tiêu chí đăng ký trước và cận trên mỗi mốc ở bảng `table:effect_ram` (WP-BACKDROP 3.1); đo `gl0` (thăm dò), `gl2`, `gl6`, `rf2`, `rf6`; vượt ⇒ báo PM, không nới ngầm |
| R-G5 | Cửa sổ chưa có `R` (WP-SCENE) chặn `gl6`, `gl7` | Q-K9; WP-SCENE lập lịch song song phần A |
| R-G6 | `gl6` chuyển biến thể từ `EffectEntry` vào `Effect` sót một biến thể hay một chỗ đọc `effects()` thay `effect_entries()` (bộ vẽ bỏ qua hiệu ứng) | Bảng sinh `table:api` và luật `check_api_rules` của mô hình (WP-BACKDROP 3.1); `From` là đường dựng duy nhất của test nên `gl6` không sửa test; đường nội bộ chỉ đọc `effect_entries()` (I-K18); ca `compile_fail` đổi thành doctest biên dịch được ở `gl6` |

## A.8 Câu hỏi (phần A)

| # | Người quyết | Câu hỏi | Khuyến nghị | Hệ quả nếu không | Quyết định |
|---|---|---|---|---|---|
| Q-G1 | Chủ dự án | Công thức viền sáng (C-G1) | (a) vô hướng, `RIM_WIDTH_DP = 1`, trắng phủ trên `N`; hằng chốt M-V3 | (b) có hướng: thêm hai hằng thẩm mỹ, test đối xứng không áp | Opus quyết theo ủy quyền 2026-12-23: chọn (a), viền đều, trắng, rộng 1 dp. **Tạm, chủ dự án xem ảnh trước khi công khai API (M-V3)**, gồm ảnh ở scale 1 và scale 2. Hằng để nội bộ; đổi sang (b) thì sửa tham chiếu và shader, không đổi API. |
| Q-G2 | Chủ dự án | Seed và hàm băm của hạt backdrop (C-G2, C-G3) | seed hằng 0, `lowbias32`, đều `[−0,5, 0,5)` | seed theo vị trí: hạt "bơi" khi bảng di chuyển (trái Q16) | Opus quyết theo ủy quyền 2026-12-23: `lowbias32`, phân bố đều `[−0,5, 0,5)`, seed hằng 0, không lộ ra API. Hàm băm đổi được nếu `gl0` thấy GPU lệch CPU. Việc mọi bảng chung một mẫu hạt là **tạm, chủ dự án xem ảnh trước khi công khai API (M-V3)**, gồm ảnh hai bảng cạnh nhau. Chấp nhận pixel đúng gốc neo luôn có hạt −0,5. |
| Q-G3 | Chủ dự án | Thời điểm công khai Backdrop/Glass | Sau M-V3: `gl5` + WP-SCENE ⇒ `gl7` (M-V3, cổng) ⇒ `gl6` (công khai) ⇒ `rf0` (A.5); đây là thứ tự duy nhất khớp Q-K15 (xem ảnh biên MSAA ở M-V3 trước khi công khai); demo M-V3 là test `#[ignore]` trong crate; API và WP-REFRACT chậm hơn một vòng duyệt | Công khai trước M-V3 (`gl6` ⇒ `gl7`): trái Q-K15, tạo vòng phụ thuộc; chỉ mở lại nếu chủ dự án đổi Q-K15 | Opus quyết theo ủy quyền 2026-12-23: công khai sau M-V3, giữ thứ tự `gl5` ⇒ `gl7` ⇒ `gl6`. Khớp Q-K1 và Q-K15 mà chủ dự án đã quyết 2026-12-21. |
| Q-G4 | Chủ dự án | Giá trị preset `glass` | Giữ đề xuất ADR tới M-V3, chốt ở M-V3 (MC-GLASS) | — | Opus quyết theo ủy quyền 2026-12-23: giữ số đề xuất của ADR 4.4 (σ 20 dp, bão hoà 1,8, độ sáng 1,0, hạt 0,03, viền 0,35). **Tạm, chủ dự án xem ảnh trước khi công khai API (M-V3).** Rustdoc của preset ghi "có thể đổi giữa 0.x". |
| Q-G5 | Chủ dự án | Lùi của glass không hạt, không viền (ADR) | Giữ ADR | Thêm viền trên lùi: đổi QĐ-8, thêm đường | Opus quyết theo ủy quyền 2026-12-23: giữ ADR QĐ-8, lùi về màu đặc, không hạt, không viền. |
| Q-G6 | PM | `gpu/backdrop.wgsl` đổi tên `gpu/compose.wgsl` chứa cả `fs_compose` (C-G5) | Đồng ý ở `gl3` | Hai module trùng hàm | Opus quyết theo ủy quyền 2026-12-23: đồng ý đổi tên thành `gpu/compose.wgsl` ở `gl3`, một commit đổi tên riêng, không đổi hành vi. |
| Q-G12 | Chủ dự án | Tràn `f32` của `ColorMatrix` với hệ số hữu hạn lớn (C-G10) | Kẹp mọi phần tử hữu hạn vào `[−2^64, 2^64]` trong hàm chuẩn hoá (A.3.4), như trần của Q-K3; ghi rustdoc và PR ADR (QĐ-6) trước `gl2` | Kẹp kết quả trung gian: NaN/`∞` phụ thuộc thứ tự cộng, CPU ≠ GPU; từ chối bằng lỗi: trái cách ADR chuẩn hoá `ColorMatrix` không lỗi; không quy định: ảnh không xác định | Chủ dự án duyệt 2026-12-21 (head `9328489`, bình luận trên #194): "Duyệt: kẹp hệ số hữu hạn của ColorMatrix vào [-2^64, 2^64]." Yêu cầu QC: "kiểm `ColorMatrix::then` (phép nhân hai hệ số 2^64 vẫn có thể tràn f32); đề xuất dùng f64 cho tính toán trung gian." Áp: A.3.4 (`then` năm bước (bước 5 `−0` ⇒ `+0` sau khi ép `f32`, glassplan-fix6), trung gian `f64`, bảng `table:cm_then`), `gl2` (`color_matrix_then_huge_no_overflow`, `color_matrix_then_identity_bitwise`, `color_matrix_then_underflow_positive_zero`), PG-22, PG-23, PG-24, C.7; vẫn cần PR ADR (QĐ-6) trước `gl2` |

---

## A.9 Bước nào làm được trước `L-b4`, bước nào bị chặn (kiểm 2026-12-24, nhánh `feat/backdrop-glass-pure`)

| Bước | Trạng thái | Chặn bởi |
|---|---|---|
| `gl0` | Chưa làm | `bk6` (WP-BACKDROP 11.1) |
| `gl1` | **Xong phần CPU:** `graphics/glass_ref.rs` và khoảng của hạt, viền (`glass_interval` trong `graphics/backdrop_ref.rs`) | Xác nhận băm trên GPU (D-G1) cần `gl0`. Khoảng đã nối vào `composite` ở `gl4` |
| `gl2` | **Xong.** `Noise`, `glass`, `with_noise`, `with_highlight` (`0cf7238a`); `ColorMatrix` ở `graphics/effect/color_matrix.rs`, theo ADR 0019 sửa 16 | Ca visibility ở `gl5` như kế hoạch |
| `gl3` | **Xong phần thuần:** `gpu/compose.rs`, `gpu/filter.wgsl`, `fs_compose`, đuôi trong `content_term`, pass riêng `fs_color_matrix`, `fs_noise` (mục "Đã làm ở `gl3`" dưới). Chưa nối vào bộ vẽ | `bk7`, `L-b4` (#379): mục "Còn lại của `gl3`" dưới |
| `gl4` | **Xong phần shader:** hạt và viền trong `fs_backdrop` (mục "Đã làm ở `gl4`" dưới). Chưa nối vào bộ vẽ | `bk9`: mục "Còn lại của `gl4`" dưới |
| `gl5`, `gl7`, `gl6` | Chưa làm | Bước trước; `gl7` cần chủ dự án xem ảnh |
| `rf0`..`rf6` | Chưa làm | `gl6` |

**Làm được trước `L-b4` (#379), theo thứ tự nên làm:**

1. WP-BACKDROP, trước `bk6`: `δ` và cảnh (f) trong `backdrop_ref` (CPU), rồi đo `δ`, `ε_q` trên llvmpipe (WP-BACKDROP 11.3).

**Đã làm ở `gl3`** (ảnh vào dựng sẵn, không qua bộ vẽ):

- `encode_tail`, `trailing_filters` (tách đuôi gộp được), uniform `ComposeParams` 416 B, `SingleFilterParams` 176 B,
  `BackdropParams` 544 B theo bảng C.1. Test: `compose_tail_encode_order`, `compose_uniform_size_matches_wgsl`,
  `backdrop_uniform_size_matches_wgsl`.
- `gpu/backdrop.wgsl` đổi tên thành `gpu/compose.wgsl` (Q-G6). Hàm hạt, ma trận, đuôi và mặt nạ nằm ở `gpu/filter.wgsl`,
  nối trước cả `compose.wgsl` lẫn `effect.wgsl`: một định nghĩa.
- Băm CPU = GPU từng bit (I-G3, D-G1 của `gl0`): `noise_hash_cpu_equals_gpu`, bốn gốc × seed, 4.096 điểm mỗi ca, trên
  llvmpipe. Adapter khác chưa chạy.
- Pixel so với `glass_ref`, dung sai 1 mã: `compose_shader_matches_reference`, `compose_mask_before_tail_gpu`,
  `separate_filter_passes_match_reference`, và `backdrop_shader_matches_reference` thêm đuôi ở cả hai entry, gồm phần
  tràn ngoài hình. Mã viết sẵn của A.6: `compose_mixed_tail_order_gpu`. Hệ số lớn: `color_matrix_gpu_huge_coeffs`.

**Còn lại của `gl3`** (cần lớp vẽ thật, sau `bk7`):

- Chọn pass, target `X`, bộ đếm: `color_matrix_tail_no_extra_pass`, `color_matrix_before_blur_separate_pass`.
- Lùi và backdrop qua bộ vẽ: `backdrop_grayscale_content_keeps_backdrop`, `backdrop_solid_fallback_keeps_content_tail`,
  `backdrop_overflow_strip_applies_tail`. Công thức của chúng trong shader đã được kiểm.
- Gốc neo theo lớp: `noise_deterministic`, `noise_follows_layer`.
- `color_matrix_gpu_in_interval` với ảnh vào sRGB 8 bit. Các test trên dùng ảnh vào `Rgba32Float` (trừ ca mã viết sẵn và
  ca hệ số lớn): sai số giải mã sRGB của llvmpipe (WP-BACKDROP 11.3) bị đuôi khuếch đại, chưa có trong mô hình khoảng.
- Chi phí GPU của đuôi: `apply_tail` chép `FilterTail` (352 B) vào biến cục bộ mỗi pixel. Chưa đo.

**Đã làm ở `gl4`** (ảnh vào dựng sẵn, không qua bộ vẽ; test ở `gpu/backdrop_pass/tests/glass.rs`, chạy trên llvmpipe):

- `glass_terms` trong `gpu/compose.wgsl`: hạt rồi viền, sau `tint`, trước mặt nạ. Uniform `glass` mang biên độ hạt, độ sáng
  viền và `W = RIM_WIDTH_DP × scale`; `BackdropParams` (Rust) thêm trường `scale`.
- I-G1: `glass_zero_terms_equal_backdrop` so từng byte với chính shader đó khi bỏ lời gọi `glass_terms`.
- I-G2: `noise_static_when_background_scrolls`, `glass_moves_with_the_panel` (gốc neo ngoài đích cũng đúng). I-G4:
  `highlight_confined_to_rim`, `highlight_symmetric_shape`. I-G7, phần shader: `glass_fallback_equals_backdrop_fallback`.
- So với `glass_ref`, dung sai 1 mã: `glass_shader_matches_reference`. Ảnh vào sRGB 8 bit nằm trong khoảng của
  `composite` với `δ`, `ε_q` của adapter đang chạy (WP-BACKDROP 11.3): `glass_gpu_in_interval`, trên llvmpipe khoảng rộng
  nhất 7 mã. Đây là khoảng của riêng lệnh ghép
  với ảnh mờ dựng sẵn, không cộng dồn qua các pass mờ. Cảnh (c) của WP-BACKDROP 6.1 vẫn vượt ngưỡng 24, không nới.
- `glass_shader_mutants_are_caught`: 14 đột biến shader (có PG-9, PG-10 và hai cách neo hạt sai) đều bị phép so bắt.

**Còn lại của `gl4`** (cần lớp vẽ thật, sau `bk9`):

- Truyền `scale` và gốc neo từ lớp thật, gồm lớp bị clip cắt (PG-6).
- I-G7 qua bộ vẽ: ép lùi, ảnh bằng ảnh lùi của backdrop trần, `effects_skipped`.
- Bộ đếm N-G3, N-G4 (I-G6), và khoảng qua đủ chuỗi mờ (cách kiểm từng pass ở WP-BACKDROP 11.3).
- Chi phí GPU của hai số hạng (N-G1). Chưa đo.

**Khác đặc tả ở `gl2`:** `grayscale(g)` kẹp `g` vào `[0, 1]`, NaN ⇒ 0, vì ADR 0019 4.4 ghi miền `[0, 1]`; A.3.4 không nêu.
`saturate`, `brightness`, `contrast` không kẹp tham số, chỉ chuẩn hoá hệ số.

# Phần B. WP-REFRACT (Liquid Glass, WP riêng)

## B.0 Vì sao tách thành WP riêng, cuối chuỗi

1. **Độ không chắc thẩm mỹ cao nhất:** M-V4 bắt buộc **2 vòng** người xem (`ENGINE-FX-PLAN.md:213`), ước lượng 4 (3–7) ngày
   cấp **C** (`:177`, `:202`), cao nhất chuỗi FX. Gộp vào WP-GLASS làm V1 (backdrop + glass) chờ vòng chỉnh của khúc xạ.
2. **Mô hình số riêng chưa chốt:** `K_DISP` (QĐ-7, "chưa xem bằng mắt"), đường nối ở góc khi `bevel` lớn hơn bán kính
   (`0019:224`), Fresnel/đèn của `specular` chưa có hằng; ba bộ test riêng (X9, X17, X21 (b)–(d)).
3. **Đổi hình học vùng thu:** `A` nới `⌈Δmax × scale⌉` (`0019:346`; σ 0 thêm pass `Cap` và target `X` cỡ `A`, B.2),
   thêm bước 2 của thang H-K, ba lần lấy mẫu khi
   `dispersion > 0` (chi phí chưa đặt ngân sách, ADR mục 6).
4. **Phụ thuộc một chiều:** khúc xạ chỉ đổi chỗ lấy mẫu `N` (QĐ-7 "Ghép"), nên WP-BACKDROP/WP-GLASS không cần gì của nó; ngược
   lại nó cần cả hai. Công khai `Refraction` là một đợt riêng (chủ dự án).

## B.1 Mâu thuẫn và chỗ chưa biết

| # | Nguồn | Vấn đề | Xử lý |
|---|---|---|---|
| C-R1 | ADR QĐ-7: `Δmax` là supremum "chính xác"; X17 (a) ca (2) lề `⌈12 × 2⌉ = 24` px, ca (3) 20 px; X17 (a) là "ca số tính tay", "test viết kỳ vọng theo hằng thật" (`0019:725`) | `f64` theo thứ tự công thức ADR: ca (2) `12,000000000000002` dp ⇒ `⌈24,000000000000004⌉ = 25`; ca (3) `10,000000000000002` ⇒ 21; `f32` cho 24 và 20 (tính, C.4). Bản đầu khuyến nghị kỳ vọng X17 (a) tính bằng **cùng hàm** đang kiểm: hàm sai thì kỳ vọng sai theo, test không bắt được (review r1) | Q-G8: quy tắc `m = ⌈c⌉`, `c = Δmax × scale` tính `f64` đúng thứ tự công thức ADR, không dung sai. `c` lệch giá trị thật vài ulp: dư 1 px khi giá trị thật nguyên (ca (2), (3)); thiếu chỉ khi giá trị thật vượt một số nguyên dưới vài ulp (< 1e-13 px), phần đó nằm trong lề vết lọc mà X17 (b) kiểm. Kỳ vọng X17 (a) là **bảng số viết sẵn** (B.2) cho `K_DISP = 0,5`, không gọi hàm nào của `gpu/`; đổi `K_DISP` ⇒ PR đó đổi `K_DISP` trong mô hình `changes/WP-BACKDROP-model/model.py`, tính lại bảng (khoá `x17`) và sửa kế hoạch. Quy tắc làm tròn kiểm riêng (`refraction_margin_rounding_rule`, B.3) |
| C-R2 | `ENGINE-FX-PLAN.md:164`: lấy mẫu "backdrop đã blur nhẹ (σ nhỏ)"; ADR không đặt σ cho `Refraction` | σ nhỏ (≤ 8 px) ⇒ `d = 1` ⇒ hai target cỡ `A` (WP-BACKDROP R-K2): phần tử 25 % màn hình 1080p σ 8 px: 13.188.096 B (tính, C.3) | Ngân sách RF-2 đăng ký theo mô hình; M-V4 dùng σ do chủ dự án chọn |
| C-R3 | ADR 4.4 `specular`: "Fresnel Schlick + đèn hướng cố định", không hằng | Cần `F0`, hướng đèn, mũ | Q-G9: đề xuất `F0 = ((ior − 1)/(ior + 1))²`, đèn hướng `normalize(−1, −1, 1)`, Blinn-Phong mũ 32; chốt ở M-V4 |
| C-R4 | ADR `K_DISP` (0,5 trong ví dụ) | Chốt ở WP-REFRACT bằng mắt | Q-G10; `rf0` dựng ảnh mẫu 0,25/0,5/1 cho chủ dự án |
| C-R5 | `0019:224` góc bo có `bevel` > bán kính: đường nối | Chấp nhận ở bản đầu, chốt bằng mắt M-V4 | Q-G11: giữ, hoặc kẹp `bevel ≤ radius` (đổi hành vi) |

## B.2 Thiết kế (tóm tắt; đủ cho `rf*` khi phần A xong)

- **API** (ADR 4.4): `Refraction { thickness, ior, bevel, dispersion, specular }`, `new`, `with_dispersion`,
  `with_specular`; kẹp: `thickness` NaN/âm ⇒ 0, rồi **mọi** giá trị (hữu hạn hay `+∞`) kẹp vào
  `[0, MAX_REFRACTION_THICKNESS_DP]`, `MAX_REFRACTION_THICKNESS_DP = 1024` dp (`pub(crate)`, đề xuất của kế hoạch, ADR chỉ
  ghi "`>= 0`"; chốt ở `rf0` cùng C-R3..C-R5); `ior` NaN ⇒ 1, kẹp `[1, 3]`; `bevel` NaN/âm ⇒ 0, rồi **mọi** giá trị
  (hữu hạn hay `+∞`) kẹp vào `[0, MAX_REFRACTION_BEVEL_DP]` **ngay khi dựng**, `MAX_REFRACTION_BEVEL_DP = 1024` dp
  (`pub(crate)`, cùng chốt ở `rf0`), lúc vẽ kẹp tiếp vào `[0, min(w, h)/2]`; `dispersion`, `specular` NaN ⇒ 0, kẹp
  `[0, 1]`. Hàm dựng kẹp; `with_effect_entries` kẹp **lại** trường gán thẳng và lưu bản đã kẹp (cùng quy tắc A.3.4),
  nên mọi `f32` của `Refraction` trong `effect_entries()` hữu hạn (tới `rf6`, `Refraction` chỉ là `EffectEntry::Refraction`;
  `effects()` không chứa nó). Luật danh sách: `Refraction` cần `Backdrop`, tối đa một
  (`check_chain` có sẵn). Không texture (Q23 hoãn). Giá trị lưu theo từng trường và đầu vào (mô hình, khoá
  `refraction_normalize`, `refraction_normalized_finite`; kỳ vọng độc lập của `refraction_ctor_clamps` và
  `refraction_with_effect_entries_renormalizes`):

  <!-- model:table refraction_normalize -->
  | trường / đầu vào | NaN | `−∞` | −1 | 0,5 | 18 | 1.025 | `1e6` | `f32::MAX` | `+∞` |
  |---|---|---|---|---|---|---|---|---|---|
  | `thickness` | 0 | 0 | 0 | 0,5 | 18 | 1.024 | 1.024 | 1.024 | 1.024 |
  | `ior` | 1 | 1 | 1 | 1 | 3 | 3 | 3 | 3 | 3 |
  | `bevel` | 0 | 0 | 0 | 0,5 | 18 | 1.024 | 1.024 | 1.024 | 1.024 |
  | `dispersion` | 0 | 0 | 0 | 0,5 | 1 | 1 | 1 | 1 | 1 |
  | `specular` | 0 | 0 | 0 | 0,5 | 1 | 1 | 1 | 1 | 1 |
  <!-- /model:table -->

  **Vì sao `bevel` kẹp trần ngay khi dựng** (review Codex r5): bản trước chỉ chuẩn hoá NaN và số âm, giới hạn trên áp lúc
  vẽ, nên `bevel = +∞` gán thẳng vẫn lưu trong `effect_entries()`, trái bất biến "mọi `f32` hữu hạn" của A.3.4. Chọn trần
  (không về mặc định 0) theo cùng quy tắc `thickness` dưới: về 0 làm khúc xạ biến mất khi `bevel` tăng tới `+∞` (bước
  nhảy kiểu r2b), còn trần giữ đơn điệu. Trần 1024 dp không đổi ảnh khi cạnh ngắn của hình ≤ 2048 dp, vì lúc vẽ đã kẹp
  `min(w, h)/2`; hình lớn hơn chỉ khác khi `bevel` > 1024 dp. `Δmax` của QĐ-7 chỉ phụ thuộc `bevel > 0` (nhánh
  `b = 0`), nên X17 không đổi.
  **Vì sao một trần cho mọi `thickness`** (review r2b): bản trước đưa riêng `+∞` về 64 dp trong khi giá trị hữu hạn lớn
  hơn vẫn hợp lệ, nên `Δmax` nhảy xuống khi `thickness` tăng tới `+∞`: `ior` 1,1, `dispersion` 0 cho 18,18 dp ở
  `thickness` 100 nhưng 11,64 dp ở `+∞` (mô hình, khoá `thickness_jump_old`). Kẹp chung làm `Δmax` không giảm theo
  `thickness` trên cả miền (gồm `+∞` = `1e6` = 1024 dp), hữu hạn, và không đổi ca X17 (5) (`thickness` 100 < 1024,
  `Δmax` 64); mô hình kiểm trên lưới `ior` ∈ {1; 1,0001; 1,01; 1,1; 1,5; 3} × `dispersion` ∈ {0; 0,5; 1} (khoá
  `thickness_new_monotone`). Trần 1024 dp giữ `thickness · 2 · (1 + K_DISP)` dưới 3.072, không tràn `f32` trong shader.
- **Biên:** `gpu/backdrop_plan.rs` đặt `m_c = ⌈Δmax × scale⌉` và `m_Δ` của WP-BACKDROP 3.3: `m_Δ = m_c + [σ_px < 0,25]`
  khi `Δmax > 0` (tức `m_c > 0`), ngược lại 0; `Δmax` theo QĐ-7 (nhánh `b = 0` ⇒ 0; trần sau tán sắc), làm tròn theo C-R1. Một chỗ (`0019:346`).
  **Miền của lề, kiểm trước khi đổi kiểu** (review Codex r7, r8): `checked_target_size` (`gpu/target.rs:13`) chỉ đòi
  `scale` hữu hạn, dương và đích hợp lệ, nên `Δmax × scale` không bị chặn (scale `1e8` với đích vài pixel vẫn hợp lệ),
  trong khi hộp của shader là `vec4<i32>` (WP-BACKDROP 3.6). Luật: `c = Δmax × scale` tính trong `f64` (`scale` là `f32`
  hữu hạn, `Δmax ≤ MAX_OFFSET_DP`, nên `c` hữu hạn; trong `f32` thì tràn `+∞` ở `scale` gần `f32::MAX`); `⌈c⌉ ≤
  PARAM_CLAMP_PX` (`2^14` px, hằng của `gpu/shadow.rs` mà WP-BLUR 3.1 dùng cho `offset`) ⇒ `m_c = ⌈c⌉`; `⌈c⌉ >
  PARAM_CLAMP_PX` ⇒ **khúc xạ lùi** (bước 2 của thang WP-BACKDROP 3.8: `m_Δ = 0`, `effects_skipped += 1`), so trong `f64`
  **trước** khi đổi sang `i32` và **trước** khi cộng vào `Ŝ` (`m_Δ`, `A`). **Không kẹp lề rồi chạy** (review Codex r8):
  shader dịch mẫu tới `c` px (`|Δ_c(p)|` kẹp trần `MAX_REFRACTION_OFFSET_DP` mỗi pixel, QĐ-7, cùng trần với `Δmax` của
  kế hoạch), nên `m_c < c` làm mẫu ra ngoài vùng thu, trái hợp đồng vùng đọc `0019:346`; bản fix7 kẹp `m_c` ở `2^14`
  và dựa vào kiểm cạnh texture để lùi, nhưng ở `d = 8` cạnh `L1`/`L2` chỉ ~`A/8` (`Δmax` 64, scale 512, σ 256 px: 4.388 <
  8.192) nên đường 3b vẫn chạy. Bất biến: khúc xạ chạy ⇒ dịch chuyển lấy mẫu lớn nhất `c ≤ m_c ≤ 2^14`, mọi toạ độ của
  `A` trong vài chục nghìn px (xa `i32::MAX`). Lùi chỉ khi scale > 256 (`Δmax ≤ 64` dp), là hàng `Refraction` của bảng lùi
  ADR ("thiếu tài nguyên cho vùng thu mở rộng", tất định theo scale như giới hạn cạnh), thứ tự `0019:246`; không thêm lỗi
  công khai, không thêm hành vi ngoài ADR. Trong miền, `X` (đường 3d) hay `L1`/`L2` vượt giới hạn texture hoặc ngân sách
  ⇒ thang bỏ bậc rồi bước 2 như cũ. Bảng (mô hình, khoá `refraction_margin_cases`, luật `check_margin_rules`; `Ŝ` 256 ×
  256 sát góc đích 8.192 × 8.192, hai trục như nhau; σ 0 nên `m_Δ = m_c + 1`, σ > 0 nên `m_Δ = m_c`; cột cạnh là của
  bước 1 ở bậc chạy, hoặc `k = 3` khi bỏ; hai cột cuối là bản không kiểm, đổi `as i32` bão hoà rồi cộng; đột biến loại
  *lề* "bỏ kiểm", "bỏ lùi" đỏ). **Vét cạn** (mô hình `check_refraction_reads`, review Codex r8 (b)): hằng nhỏ cấu hình
  được thay `PARAM_CLAMP_PX` ∈ {24, 40} và giới hạn texture ∈ {48, 96, 160}, `Δ` thô (cả trên trần 64 dp), σ (0, dưới
  0,25 và dương tới `d = 8`), scale (lưới chung cộng biên `c` = miền − 1, miền, miền + 0,5), hộp `Ŝ` (góc, mép, giữa,
  tràn, cả đích, ngoài đích); **sau mỗi quyết định** oracle độc lập từ hình học thô (không gọi `panel`, `align8`,
  `m_delta`, `refraction_decision`) kiểm, theo thứ tự: (1) **thang**: trạng thái hợp lệ của MỌI (bước, bậc) theo thứ tự
  ưu tiên bước 1 `k` 0..3 ⇒ bước 2 `k` 0..3 ⇒ bước 3 (bước 1: `⌈c⌉ ≤` miền, `A` trong `i32`, cạnh target ≤ giới hạn;
  bước 2: lề 0, cùng giới hạn; bước 3 luôn hợp lệ), tính cho mọi đầu vào kể cả dịch 0 và `Ŝ` rỗng; quyết định của mô
  hình phải là phần tử hợp lệ đầu tiên (bước và `k`), nên không lùi thừa, không nhận bước 2 có target vượt giới hạn, không
  bỏ backdrop khi bước 2 hợp lệ; (2) `m_c = ⌈c⌉` trong miền, ngược lại lùi; (3) panel đã chọn: `d`, đường, cạnh x và cạnh y
  của target thật, cỡ và hộp `A` bằng giá trị tính lại (so từng trường),
  toạ độ trong `i32`, target vừa giới hạn (cả bước 2, cả dịch 0); (4) khúc xạ chạy có dịch: mọi texel shader có thể đọc
  (σ 0: song tuyến `⌊u⌋`, `⌊u⌋ + 1` của `p + Δ`; σ > 0: điểm mẫu nới `reach`) nằm trong `A`. **Review Codex r9:** oracle
  của bản fix8 trả rỗng ngay khi quyết định không phải bước 1 (chỉ hỏi "bước 1 có khả thi không") và khi dịch 0, nên nhận
  bước 2 có cạnh target 75 > giới hạn 48, bước 3 khi bước 2 hợp lệ, và bước 1 dịch 0 (σ 70, `Δmax` 0) có cạnh 75. Luật
  nguồn của mô hình (AST, `oracle_source_fails`): mỗi hàm oracle (`ladder_target`, `ladder_valid`,
  `refraction_read_oracle`) có đúng một `return`, là câu cuối thân hàm; oracle gọi `ladder_valid` trên thứ tự của thang.
  Đột biến loại *khúc xạ* (bỏ lùi, bỏ kẹp lề, bỏ kẹp dịch chuyển trong shader, bỏ kiểm giới hạn ở đường 3b, bỏ `+1`
  song tuyến, luôn lùi; r9: bỏ kiểm cạnh ở bước 2, bỏ backdrop quá sớm, dịch 0 ⇒ bước 1 không kiểm cạnh; hai
  đột biến bỏ kiểm cạnh xanh với oracle fix8, "bỏ backdrop quá sớm" oracle fix8 đã đỏ; ba đột biến nguồn: oracle thoát sớm khi dịch 0, `ladder_valid` trả sớm cho bước 2, oracle không
  đánh giá thang) đều đỏ; "bỏ lùi" đỏ riêng ở ca r8 của bảng; ba phản ví dụ của r9 là ca hồi quy (oracle đỏ, oracle fix8
  xanh, quyết định thật của mô hình qua). Lưới không đổi (mọi lớp quyết định của thang, gồm bước 2 vì cạnh, bước 3 khi
  dịch 0 và bước 3 sau lùi vì miền, đã xảy ra trên lưới cũ; mô hình đòi mỗi lớp có mặt).
  **Review Codex r10:** oracle của bản fix9 tính `d` và cạnh target rồi bỏ qua, nên nhận target `(49, 49)` thay `(26, 26)`
  với giới hạn 48; nay so từng trường, và mỗi trường có đột biến riêng ở mỗi đường có target (3a, 3b, 3d), oracle bỏ phép so
  trường bỏ lọt mọi đột biến đó. `check_margin_rules` gọi oracle ở **mọi** ca của bảng dưới, kể cả ca lề vượt miền, và cột
  "đường" lấy từ bước mà mô hình chọn thật (bản fix9 gán cứng "bước 2" khi vượt miền): đột biến trả bước 3 ở ca σ 256,
  scale 512 đỏ ở cả oracle lẫn phép so đường.

  <!-- model:table refraction_margin -->
  | Ca | σ px | `Δmax` dp | scale | `c = Δmax × scale` (`f64`) | `m_c` (kiểm miền trước khi đổi kiểu) | `A` trục x (bước 1) | rộng `A` | cạnh target bước 1 (`A` hoặc `A/d`) | đường (giới hạn 8.192) | không kiểm: `m_c` (`as i32` bão hoà) | không kiểm: `Ŝ.max + m_Δ` |
  |---|---|---|---|---|---|---|---|---|---|---|---|
  | X17 (1) | 0 | 8 | 2 | 16 | 16 | [7.912, 8.216) | 304 | 304 | 3d, `k` = 0 | 16 | 8.209 |
  | trần − 1 | 0 | 63,99609375 | 256 | 16.383 | 16.383 | [-8.448, 24.576) | 33.024 | 33.024 | bước 2 (bỏ khúc xạ: cạnh) | 16.383 | 24.576 |
  | đúng trần | 0 | 64 | 256 | 16.384 | 16.384 | [-8.456, 24.584) | 33.040 | 33.040 | bước 2 (bỏ khúc xạ: cạnh) | 16.384 | 24.577 |
  | trần + 0,5 | 0 | 64 | 256,0078125 | 16.384,5 | — (ngoài miền) | — | — | — | bước 2 (bỏ khúc xạ: `⌈c⌉ > 2^14`) | 16.385 | 24.578 |
  | `Ŝ.max + m_Δ` = `i32::MAX` | 0 | 63,999755799770355 | 33.554.432 | 2.147.475.454 | — (ngoài miền) | — | — | — | bước 2 (bỏ khúc xạ: `⌈c⌉ > 2^14`) | 2.147.475.454 | 2.147.483.647 |
  | `Ŝ.max + m_Δ` = `i32::MAX` + 1 | 0 | 63,99975582957268 | 33.554.432 | 2.147.475.455 | — (ngoài miền) | — | — | — | bước 2 (bỏ khúc xạ: `⌈c⌉ > 2^14`) | 2.147.475.455 | tràn `i32` |
  | `c` = `i32::MAX` | 0 | 63,99999997019768 | 33.554.432 | 2.147.483.647 | — (ngoài miền) | — | — | — | bước 2 (bỏ khúc xạ: `⌈c⌉ > 2^14`) | 2.147.483.647 | tràn `i32` |
  | `c` = `i32::MAX` + 1 | 0 | 64 | 33.554.432 | 2.147.483.648 | — (ngoài miền) | — | — | — | bước 2 (bỏ khúc xạ: `⌈c⌉ > 2^14`) | 2.147.483.647 | tràn `i32` |
  | scale `1e8` | 0 | 64 | 100.000.000 | 6.400.000.000 | — (ngoài miền) | — | — | — | bước 2 (bỏ khúc xạ: `⌈c⌉ > 2^14`) | 2.147.483.647 | tràn `i32` |
  | scale `f32::MAX` | 0 | 64 | 3,403·10^38 | 2,178·10^40 | — (ngoài miền) | — | — | — | bước 2 (bỏ khúc xạ: `⌈c⌉ > 2^14`) | 2.147.483.647 | tràn `i32` |
  | σ 256, đúng trần | 256 | 64 | 256 | 16.384 | 16.384 | [-9.488, 25.616) | 35.104 | 4.388 | 3b, `k` = 0 | 16.384 | 24.576 |
  | σ 256, trần + 0,5 | 256 | 64 | 256,0078125 | 16.384,5 | — (ngoài miền) | — | — | — | bước 2 (bỏ khúc xạ: `⌈c⌉ > 2^14`) | 16.385 | 24.577 |
  | σ 256, scale 512 (r8) | 256 | 64 | 512 | 32.768 | — (ngoài miền) | — | — | — | bước 2 (bỏ khúc xạ: `⌈c⌉ > 2^14`) | 32.768 | 40.960 |
  | σ 8, đúng trần | 8 | 64 | 256 | 16.384 | 16.384 | [-8.496, 24.624) | 33.120 | 4.140 | 3b, `k` = 3 | 16.384 | 24.576 |
  <!-- /model:table -->

- **Đường thu mở rộng khi σ 0** (review r1 CHẶN 1; WP-BACKDROP C-K25, 3.4 dòng 3d). `Backdrop` có `σ_px < 0,25` và
  `Refraction` có `Δmax > 0`: `N_Δ` lấy mẫu tại `p + Δ_c` có thể ra ngoài `Ŝ`, nên `B̂` (cỡ `Ŝ`) không đủ. Thêm pass `Cap`
  (`fs_blur` với `K = 0`, cờ đọc gốc): `read_P` → `X` cỡ `A`, `A = align8(Ŝ ⊕ m_Δ)`. Lệnh ghép đọc `N₀` bằng song tuyến
  bốn `textureLoad` của `X` tại toạ độ texel `p − A.min + Δ_c` (số nguyên = tâm texel); `B` vẫn từ `B̂` tại `p`. Vì sao
  `+1`: song tuyến chạm texel `⌊x⌋` và `⌊x⌋ + 1`, nên chỉ số lệch tối đa `⌊Δmax × scale⌋ + 1 ≤ m_Δ`; đây là "phần thiếu"
  của vết lấy mẫu mà `0019:346` cho cộng trong hàm biên. Khi `σ_px ≥ 0,25` không cộng: phần dư của `reach` (≥ `K + 11`
  ở `d = 1`) phủ vết này, X17 (b) kiểm. Bộ đếm: `effect_passes += 1`, `passes += 2` (đoạn mới + `Cap`), byte
  `4·|Ŝ| + 4·|A|` (WP-BACKDROP 3.5), không có bậc (không mờ thì không hạ mẫu). Thang (WP-BACKDROP 3.8, bảng
  `table:hk_ladder`): bước 1 giữ đường 3d ở độ phân giải đầy đủ và xét `k = 0..3` cho `E*` (review Codex r6: bản trước
  chỉ `k = 0`, bỏ khúc xạ trước khi hạ bộ lọc nội dung); bước 2 bỏ `X`, `m_Δ = 0`, `N` từ `B̂` (đường 3c, `Δ = 0`),
  `k = 0..3`; `A` của bước 2 tính lại với `m_Δ = 0` (bằng `A` của cùng lớp không `Refraction`) và cố định qua `k`: I-K6
  của WP-BACKDROP nói về hạ độ phân giải trong một bước, không về bước bỏ khúc xạ (review Codex r7). X21 (c) (σ 0) chạy đúng đường này.
- **Bảng kỳ vọng X17 (a) viết sẵn** (`K_DISP = 0,5`; bảng sinh `table:x17` của mô hình, khoá `x17`, C.4, so toàn văn mọi
  cột; cột "ADR" là số minh hoạ của `0019:725`, hằng `X17_ADR`; cột `m_Δ` là `m_Δ` của WP-BACKDROP 3.3: `m_c = ⌈c⌉`, cộng `+1` ở ca (8) vì σ_b = 0):

  <!-- model:table x17 -->
  | Ca | Tham số (`thickness` dp, `ior`, `bevel` dp, `dispersion`, scale, σ_b) | `Δmax` dp (`f64`) | `c = Δmax × scale` | `m_Δ` kỳ vọng (px) | ADR | lề của `backdrop_read` |
  |---|---|---|---|---|---|---|
  | (1) | 12; 1,5; 18; 0; 2; σ_b > 0 | 8,0 | 16,0 | 16 | 16 | `reach(σ_b) + 16` |
  | (2) | 12; 1,5; 18; 1; 2; σ_b > 0 | 12,000000000000002 | 24,000000000000004 | **25** | 24 | `reach(σ_b) + 25` |
  | (3) | 12; 1,5; 18; 0,5; 2; σ_b > 0 | 10,000000000000002 | 20,000000000000004 | **21** | 20 | `reach(σ_b) + 21` |
  | (4) | 60; 2; 18; 1; 1; σ_b > 0 | 64,0 (trần sau tán sắc) | 64,0 | 64 | 64 | `reach(σ_b) + 64` |
  | (5) | 100; 3; 18; 0; 1; σ_b > 0 | 64,0 (trần) | 64,0 | 64 | 64 | `reach(σ_b) + 64` |
  | (6) | 12; 1,5; 0; 1; 2; σ_b > 0 | 0 | 0 | 0 | 0 | `reach(σ_b)` |
  | (7) | 10; 1,33; 18; 0; 1,5; σ_b > 0 | 4,962406015037595 | 7,443609022556393 | 8 | — | `reach(σ_b) + 8` |
  | (8) | 12; 1,5; 18; 0; 2; **σ_b = 0** | 8,0 | 16,0 | 17 | — | `16 + 1 = 17` (đường 3d) |
  <!-- /model:table -->

  Ca (2), (3) lệch số minh hoạ của ADR 1 px theo quy tắc C-R1 (bảo thủ, đọc dư); ca (7) có `ior` không nhị phân; ca (8)
  là đường σ 0.
- **Lấy mẫu** trong `fs_backdrop` (thay bước 3 của WP-BACKDROP 3.6): `M(p) > 0` ⇒ `N_Δ(p)` theo QĐ-7 (một mẫu khi
  `dispersion = 0`, ba mẫu và kẹp `[0, N_Δ.a]` khi `> 0`), `Δ` dùng `d⁺`; `B` vẫn tại `p` (không lệch). Lọc màu, `tint`,
  hạt, viền áp sau, như phần A. `specular` cộng vào `N` (QĐ-7 "một phần của tầng nền đã lọc").
- **Thang H-K bước 2:** `Refraction` lùi (backdrop chạy, `Δ = 0`, vùng thu không nới) `k = 0..3`, `effects_skipped += 1`;
  backdrop lùi ⇒ cả hai lùi (`+2`).
- **Ngân sách:** RF-1 GPU thêm ≤ 0,3 ms mỗi phần tử 25 % màn hình 1080p (`dispersion = 0`) so glass; RF-2 byte = mô hình P-K
  với `r` nới (CI); RF-3 3 điều khiển 1440p ≤ 2 ms tổng (M-V4); RF-4 `dispersion = 1`: chưa có ngân sách (ADR), đo và báo.
  Ví dụ (tính, C.3): S-GL1 scale 2, `thickness` 12 dp, `ior` 1,5, `bevel` 18 dp: `dispersion` 0 ⇒ lề 16 px, byte
  2.211.264 B (so 2.194.176 B không khúc xạ); `dispersion` 1 (`K_DISP` 0,5) ⇒ lề 25 px (C-R1), 2.220.000 B. Cùng bảng với
  σ 0 (đường 3d; WP-BACKDROP A.5): `dispersion` 0 ⇒ `m_Δ = 17`, 4.118.016 B; `dispersion` 1 ⇒ `m_Δ = 26`, 4.214.784 B (so
  1.920.000 B khi σ 0 không khúc xạ): `X` cỡ `A` độ phân giải đầy đủ làm σ 0 có khúc xạ đắt hơn σ 40 px có khúc xạ.

## B.3 Các bước (mọi bước ≤ M)

| Bước | Nội dung | Test | Cần | Cỡ |
|---|---|---|---|---|
| **rf0** | Dò/ảnh mẫu trên home1 (không commit mã): D-R1: ảnh `K_DISP` ∈ {0,25; 0,5; 1}, `bevel` > bán kính, `specular` cho chủ dự án (C-R3–C-R5); D-R2: chi phí ba mẫu (llvmpipe, chỉ tương đối) | (báo cáo, ảnh) | `gl6` | S |
| **rf1** | Tham chiếu CPU: trường `Δ_c` (QĐ-7, `K_DISP` theo D-R1 của `rf0`), `Δmax`, lấy mẫu theo kênh, mặt nạ ở dải; X17 (a), (b), X21 (b) | `refraction_delta_max_cases` (X17 (a): tám ca của bảng B.2, kỳ vọng là hằng viết sẵn, không gọi hàm của `gpu/`), `refraction_margin_rounding_rule` (hàm làm tròn đứng riêng, đầu vào `c` viết sẵn: 16,0 ⇒ 16; 24,000000000000004 ⇒ 25; 20,000000000000004 ⇒ 21; 7,443609022556393 ⇒ 8; 0 ⇒ 0; 23,999999999999996 ⇒ 24), `refraction_reads_inside_capture` (X17 (b), gồm σ_b = 0 với vết song tuyến trên `X`), `refraction_band_delta_equals_edge` (X21 (b)), `refraction_field_symmetric` | `rf0` | M |
| **rf2** | API `pub(crate)`: `Refraction` là biến thể riêng `EffectEntry::Refraction` (**không** thêm vào `Effect` đã công khai ở `gl6`; WP-BACKDROP 3.1, bảng `table:api`), kẹp, `check_chain` ca thật (X2: hai `Refraction`, không `Backdrop`) | `effect_variants_not_public_before_gl6` mở rộng (cặp `compile_fail`/đối chứng cho `Effect::Refraction`, kiểu `Refraction`), `refraction_thickness_clamp_monotone` (`thickness` ∈ {0; 12; 100; 1.000; 1.024; 1.025; `1e6`; `f32::MAX`; `+∞`} × lưới `ior`/`dispersion` của B.2: `Δmax` không giảm, 1.025 trở lên cho cùng `Δmax` như 1.024, ca `ior` 1,1 ở `+∞` cho 64 dp), `refraction_ctor_clamps` (X1 phần `Refraction`: mỗi ô của bảng `table:refraction_normalize` B.2, hàm dựng với đầu vào cột ⇒ giá trị ô, so bit), `refraction_with_effect_entries_renormalizes` (gán thẳng từng đầu vào của bảng `table:refraction_normalize`, gồm NaN, `−∞`, `+∞`, `f32::MAX`, vào từng trường rồi `with_effect_entries` (qua `From`) ⇒ (i) **mọi** trường `f32` của phần tử `Refraction` trong `effect_entries()` có `is_finite()`; (ii) bằng **hằng kỳ vọng độc lập** viết sẵn trong test, chép từ bảng (không gọi hàm dựng hay hàm chuẩn hoá của mã); (iii) bằng kết quả hàm dựng cùng đầu vào và `layer == layer.clone()`. (i), (ii) cần vì `+∞ == +∞`: chỉ so với hàm dựng và `layer.clone()` vẫn xanh khi bất biến hữu hạn bị vi phạm, review Codex r5), `with_effect_entries_refraction_errors` (X2 qua `with_effect_entries`: hai `Refraction`; `Refraction` không `Backdrop` ⇒ `Err`) | `rf1` | S |
| **rf3** | Kế hoạch: `m_Δ` (B.2), H-K bước 2, byte, X14 (a) ca `Backdrop + Refraction` | `refraction_capture_region` (gồm σ 0: `m_Δ` có `+1`, byte `4·\|Ŝ\| + 4·\|A\|`), `refraction_ladder_step2` (các hàng `m_c = 16` của bảng `table:hk_ladder` WP-BACKDROP 3.8: σ 0 bước 1 giữ đường 3d và hạ `E*` `k = 0..3` trước khi bước 2 bỏ `X`; `A` của bước 2 bằng `A` của cùng lớp không `Refraction`, cố định qua `k` (I-K6 WP-BACKDROP); PK-35), `refraction_margin_clamped_before_cast` (CPU: mười bốn ca của bảng `table:refraction_margin` B.2, kỳ vọng viết sẵn: `m_c` hoặc lùi vì miền, `A`, cạnh target, đường; không panic, không tràn ở bản debug; ca r8 σ 256 scale 512 lùi), `refraction_capture_domain_exhaustive` (CPU: lưới hằng nhỏ của B.2 "Vét cạn", `PARAM_CLAMP_PX` và giới hạn texture là tham số của hàm thuần; oracle độc lập viết trong test từ hình học thô, không thoát sớm: trạng thái hợp lệ của mọi (bước, bậc) của thang tính cho mọi đầu vào kể cả dịch 0, quyết định bằng phần tử hợp lệ đầu tiên; target của panel đã chọn vừa giới hạn ở cả bước 2; khi khúc xạ chạy mọi texel đọc nằm trong `A`; gồm ba ca hồi quy r9 của B.2), `effect_bounds_backdrop_refraction` (X17 (a): tám ca của bảng B.2 trên `effect_chain_bounds` và `gpu/backdrop_plan.rs`, kỳ vọng viết sẵn) | `rf2` | M |
| **rf4** | GPU: `N_Δ`, `specular`, đường thu mở rộng σ 0 (pass `Cap`, B.2); X9, X17 (c), X21 (c) | `refraction_zero_thickness_matches_backdrop` (≤ 1/255, `specular = 0`), `refraction_flat_center_matches_backdrop`, `refraction_bevel_zero_matches_backdrop`, `refraction_symmetric_image`, X17 (c) `refraction_dispersion_inside_capture_gpu`, X21 (c) `refraction_band_gpu` (σ 0 ⇒ đường 3d), `refraction_sigma_zero_capture_gpu` (σ 0, `dispersion` 0 và 1, dải màu đánh dấu ngay trong mép `A`: ảnh khớp tham chiếu CPU, không kẹp cạnh; `effect_passes == 1`, `backdrop_bytes` bằng mô hình) | `rf3` | M |
| **rf5** | Lùi, damage, `B_eff` (X18 ca refraction), X15, ngẫu nhiên, kit đột biến (X17 (d), X21 (d) và PR-1..PR-16 của B.3) | `refraction_fallback_counts_two`, `x18_refraction_*`, `refraction_random_gpu_scenes`, kit | `rf4` | M |
| **rf6** | Công khai `Refraction` (chủ dự án): `EffectEntry::Refraction` thành `Effect::Refraction` (cộng thêm), kiểu sang `pub`; `EffectEntry` chỉ còn `Effect(..)` nên gộp danh sách lưu về `Effect` (dọn dẹp, không đổi API); `SDK.md`, ví dụ M-V4 (điều khiển nút/thanh trượt/tab, cửa sổ; CI chỉ biên dịch), đo RF-1, RF-3; 2 vòng chủ dự án | `check_user_docs.py`, doctest (ca `compile_fail` của `Refraction` đổi thành doctest biên dịch được), bộ đo | `rf5`, WP-SCENE | M |

Tổng phần B: **7 bước** (2 S: `rf0`, `rf2`; 5 M).

Kit PR (ngoài đột biến của X17 (d), X21 (d); "bắt bởi" là dự đoán):

| # | Đột biến | Bắt bởi |
|---|---|---|
| PR-1 | Lề `⌊c⌋` thay `⌈c⌉` | `refraction_margin_rounding_rule`; X17 (a) ca (2), (3), (7) |
| PR-2 | Lề làm tròn gần nhất | `refraction_margin_rounding_rule`; X17 (a) ca (2), (7) |
| PR-3 | Lề `⌈c − 1e-6⌉` (có dung sai) | `refraction_margin_rounding_rule`; X17 (a) ca (2), (3) |
| PR-4 | `Δmax` tính bằng `f32` (cho 24 và 20 ở ca (2), (3), C.4) | X17 (a) ca (2), (3) |
| PR-5 | σ 0 có khúc xạ đọc `B̂` kẹp vào `Ŝ` (không pass `Cap`) | X21 (c) `refraction_band_gpu`, `refraction_sigma_zero_capture_gpu` |
| PR-6 | `m_Δ` không cộng `+1` khi σ 0 | X17 (a) ca (8); X17 (b) σ_b = 0 |
| PR-7 | `B` lấy tại `p + Δ` thay `p` | X21 (c) (dải `0 < M < 1`) |
| PR-8 | `Backdrop` lùi mà `Refraction` không đếm (`+1` thay `+2`) | `refraction_fallback_counts_two` |
| PR-9 | `thickness = +∞` đưa riêng về 64 dp (quy tắc trước r2b) | `refraction_thickness_clamp_monotone` |
| PR-10 | `with_effect_entries` không kẹp lại `thickness`/`ior` gán thẳng | `refraction_with_effect_entries_renormalizes` |
| PR-11 | Bỏ chuẩn hoá `bevel` khi dựng (chỉ NaN/âm như bản trước review Codex r5; `+∞` lưu trong `effect_entries()`) | `refraction_with_effect_entries_renormalizes` ((i) `is_finite` đỏ, (ii) hằng 1.024 đỏ), `refraction_ctor_clamps`; mô hình: đột biến loại *chuẩn hoá* |
| PR-12 | `Refraction` thêm thẳng vào `Effect` ở `rf2` (công khai trước `rf6`, review Codex r6) | `effect_variants_not_public_before_gl6` (ca `compile_fail` của `Effect::Refraction` biên dịch được); mô hình: đột biến loại *API* |
| PR-13 | Kẹp `m_c` ở `PARAM_CLAMP_PX` rồi vẫn chạy khúc xạ (bản fix7, review Codex r8) | `refraction_capture_domain_exhaustive`; `refraction_margin_clamped_before_cast` ca r8; mô hình: đột biến loại *khúc xạ*, *lề* |
| PR-14 | `m_c = ⌈c⌉` không kiểm miền | `refraction_capture_domain_exhaustive` (`m_c` > miền); `refraction_margin_clamped_before_cast` (tràn `i32` ở bản debug) |
| PR-15 | Bỏ kiểm giới hạn texture ở đường 3b | `refraction_capture_domain_exhaustive`; `backdrop_ladder_texture_limit_per_level` (WP-BACKDROP `bk3`) |
| PR-16 | Shader không kẹp `Δ_c` vào `MAX_REFRACTION_OFFSET_DP` (kế hoạch vẫn kẹp `Δmax`) | X17 (c) `refraction_dispersion_inside_capture_gpu` ở ca X17 (4), (5) (`Δ` thô vượt trần); mô hình: đột biến loại *khúc xạ* |

## B.4 Câu hỏi (phần B)

| # | Người quyết | Câu hỏi | Khuyến nghị | Quyết định |
|---|---|---|---|---|
| Q-G7 | Chủ dự án | Tách Liquid Glass thành WP-REFRACT riêng, sau WP-GLASS, công khai riêng (B.0) | Đồng ý | Opus quyết theo ủy quyền 2026-12-23: đồng ý tách WP-REFRACT, làm sau WP-GLASS, công khai riêng ở `rf6`. |
| Q-G8 | PM | Làm tròn `Δmax` (C-R1) | `m = ⌈c⌉` trên `f64` theo thứ tự công thức ADR (bảo thủ, có thể dư 1 px); kỳ vọng X17 (a) là bảng viết sẵn B.2, quy tắc làm tròn kiểm riêng | Opus quyết theo ủy quyền 2026-12-23: `m = ⌈c⌉` tính bằng `f64`, không dung sai, chấp nhận dư 1 px; kỳ vọng X17 (a) là số viết sẵn. Nếu X17 (b) hoặc (c) thấy GPU đọc ra ngoài vùng thu thì cộng thêm 1 px, không nới test. |
| Q-G9 | Chủ dự án | Hằng `specular` (C-R3) | Đề xuất ở B.1, chốt M-V4 | Opus quyết theo ủy quyền 2026-12-23: dùng số đề xuất ở B.1, để nội bộ; hướng đèn theo trục y xuống dưới, tức từ trên-trái. **Tạm, chủ dự án xem ảnh trước khi công khai API (`rf0`, M-V4).** `rf0` phải viết đủ công thức trước `rf4`: pháp tuyến bề mặt và cách cộng Fresnel với đèn, nay chưa có. |
| Q-G10 | Chủ dự án | `K_DISP` (C-R4) | Chọn trên ảnh `rf0`; mặc định 0,5 tới đó | Opus quyết theo ủy quyền 2026-12-23: `K_DISP` = 0,5. **Tạm, chủ dự án xem ảnh trước khi công khai API**; chọn trên ảnh 0,25 / 0,5 / 1 của `rf0`. Đổi thì tính lại bảng X17 trong cùng PR. |
| Q-G11 | Chủ dự án | `bevel` > bán kính góc (C-R5) | Giữ (ADR), xem ở M-V4 | Opus quyết theo ủy quyền 2026-12-23: giữ ADR, không kẹp `bevel` theo bán kính góc. **Tạm, chủ dự án xem ảnh trước khi công khai API (`rf0`, M-V4).** Nếu đường nối ở góc khó chịu thì mới kẹp, kèm PR ADR vì đổi hành vi. |

---

## Phụ thuộc và thứ tự chung

WP-LAYER (`L-b4`..`L-b13`) → WP-BLUR (`bl*`) → WP-BACKDROP (`bk0`..`bk14`) → WP-GLASS (`gl0`..`gl7`) → WP-REFRACT
(`rf0`..`rf6`); WP-SCENE (cửa sổ có `R`) song song, chặn `gl6`, `gl7`, `rf6`. Bước đo/dò trên home1 của mỗi WP
(`bk0`, `gl0`, `rf0`) là tổ tiên của mọi bước dùng kết quả của nó (cạnh `bk0` ⇒ `bk2`, `gl0` ⇒ `gl1`, `rf0` ⇒
`rf1`; mô hình kiểm, WP-BACKDROP 5.1). Tổng: 15 + 8 + 7 = **30 bước**, không bước L.

## Chưa kiểm

- Băm `lowbias32` cùng bit trên llvmpipe/WARP/RTX/WebGPU: suy ra (phép số nguyên `u32` của WGSL có quy tắc tràn xác định),
  chưa chạy (`gl0`).
- Ảnh hưởng của viền (a)/(b) và preset tới cảm nhận: cần người xem (M-V3).
- Vị trí tệp `MANUAL-CHECKS.md` (C-G8).
- Chi phí ba mẫu khúc xạ; `Δmax` ở `f32` (C-R1); đường nối góc (C-R5).
- Đường thu mở rộng σ 0 (B.2): `+1` vết song tuyến suy ra từ văn bản, chưa chạy; X17 (b) kiểm.
- Miền của lề khúc xạ (B.2, review Codex r8): vét cạn `check_refraction_reads` là mô hình CPU trên lưới hằng nhỏ, chưa có
  mã; oracle σ > 0 coi `reach(σ)` phủ cả vết song tuyến của mẫu dịch (hợp đồng WP-BLUR, X17 (b) kiểm trên GPU); `|Δ_c(p)|`
  của shader `f32` không vượt `Δmax` `f64` của kế hoạch quá phần dư của `⌈⌉`, `+1` (σ 0) hay `reach` (σ > 0): suy ra, X17
  (b), (c) kiểm.
- Mọi tên của WP-BACKDROP/WP-BLUR/WP-LAYER chưa có mã (C-K23).
- `then` trung gian `f64` (A.3.4): Rust không tự gộp phép nhân-cộng thành FMA (theo hiểu biết, chưa trích tài liệu);
  làm tròn hai lần (`f64` rồi `f32`) có thể khác làm tròn đúng một lần ở bit cuối, nhưng tất định vì thứ tự cố định.

## Lịch sử

| Ngày | Bản | Nội dung |
|---|---|---|
| 2026-12-20 | glassplan | Bản đầu, cùng nhánh với `changes/WP-BACKDROP.md`. Chưa chạy cargo |
| 2026-12-21 | glassplan-fix1 | Sửa theo review Codex r1: đuôi bộ lọc có thẻ loại và thứ tự (A.3.3, C.1); đường thu mở rộng σ 0 có khúc xạ (B.2); kỳ vọng X17 (a) viết sẵn và test làm tròn riêng (C-R1, B.2, C.4); kit PR-1..PR-8; một khuyến nghị Q-G3 với đồ thị cho hai phương án (A.5); bỏ đường dẫn tuyệt đối. Chưa chạy cargo |
| 2026-12-21 | glassplan-fix2 | Sửa theo review Codex r2b: `BackdropParams` raw 540, 544 B, stride riêng 768 (A.3.3, C.1); đuôi bộ lọc áp ở cả `fs_backdrop_solid` qua `content_term` (A.3.3, A.3.5, test `backdrop_solid_fallback_keeps_content_tail`, PG-16); `with_effects` chuẩn hoá lại trường gán thẳng (A.3.4, PG-17, PG-18); một trần `MAX_REFRACTION_THICKNESS_DP` cho mọi `thickness` (B.2, PR-9, PR-10); đầu vào và mã kỳ vọng cố định của `compose_mixed_tail_order_gpu` (A.6); `with_noise`/`with_highlight` có `pub` như ADR. Số do mô hình `changes/WP-BACKDROP-model/model.py` sinh (phụ lục C). Q-G chưa đổi (tập quyết định riêng). Chưa chạy cargo để sinh số |
| 2026-12-21 | glassplan-fix3 | Sửa theo review Codex r3: thứ tự duy nhất `gl5` + WP-SCENE ⇒ `gl7` (M-V3, cổng, gồm ảnh biên MSAA và oracle I-K17 của Q-K15) ⇒ `gl6` (công khai) ⇒ `rf0` (A.5, R-G1, Q-G3), vì Q-K15 của chủ dự án bắt xem M-V3 trước công khai; biên độ hạt ghi đơn vị tuyến tính và thêm bảng mã sRGB do mô hình sinh (R-G2, C.6); tràn `f32` của `ColorMatrix`: trần hệ số ±2^64 trong hàm chuẩn hoá, test `color_matrix_ref_huge_coeffs`, `color_matrix_ctor_clamps_huge_coeffs`, `color_matrix_gpu_huge_coeffs`, PG-19, C-G10, Q-G12, C.7; tách hai hàng bảng lùi (A.3.5) và escape `\|` trong code span ở bảng. Q-G chưa có quyết định. Chưa chạy cargo để sinh số |
| 2026-12-21 | glassplan-fix4 | Sửa theo review Codex r4: mọi nơi ghép `C'` gọi `apply_tail`, dải tràn của lớp backdrop qua `content_term` của `fs_backdrop_solid` (A.3.3, test `backdrop_overflow_strip_applies_tail`, PG-20); `M` nhân trước đuôi theo ADR bước 2 (A.3.3, `compose_mask_before_tail_gpu`, PG-21, C.8); `FilterTail` đúng ba trường, `anchor`/`count` thuộc struct chứa, offset chỉ ở bảng bố cục C.1 sinh từ bảng duy nhất của mô hình; nguyên nhân sai số `f64` của X17 (2) (C.3). Q-G chưa có quyết định (Q-G12 vẫn chờ). Chưa chạy cargo để sinh số |
| 2026-12-21 | glassplan-fix5 | Sửa theo review Codex r5 và quyết định Q-G12 của chủ dự án: Q-G12 đã duyệt (A.8, C-G10); `then` bốn bước với trung gian `f64` theo QC của chủ dự án, bảng sinh `table:cm_then`, `−0` ⇒ `+0` trong hàm chuẩn hoá (A.3.4, `gl2`, PG-22, PG-23, C.7); `bevel` kẹp trần `MAX_REFRACTION_BEVEL_DP` ngay khi dựng, bảng sinh `table:refraction_normalize` (B.2, A.3.4); `refraction_with_effect_entries_renormalizes` kiểm `is_finite()` và hằng kỳ vọng độc lập (`rf2`, PR-11); bảng X17 là bảng sinh `table:x17`, so toàn văn mọi cột gồm `backdrop_read` (B.2; cột `m` ca (8) sửa 16 ⇒ 17 cho khớp `m_Δ` và khoá `x17`); oracle I-K17 của `gl7`. Chưa chạy cargo để sinh số |
| 2026-12-21 | glassplan-fix6 | Sửa theo review Codex r6: `ColorMatrix`, `Noise` (`gl2`) và `Refraction` (`rf2`) là biến thể riêng của `EffectEntry` nội bộ, chuyển vào `Effect` ở `gl6`/`rf6` (A.3.3, A.3.4, `gl2`, `gl6`, `rf2`, `rf6`, A.5, C-G7, PG-25, PR-12, R-G6; WP-BACKDROP 3.1); `then` năm bước, `−0` ⇒ `+0` **sau** khi ép `f32`, ca underflow và cột bit trong bảng `table:cm_then` (A.3.4, `gl2`, PG-24, C.7, Q-G12 phần "Áp"); thang σ 0 có khúc xạ hạ `E*` trước khi bỏ khúc xạ (B.2, `rf3`); cột `m_Δ` của bảng X17 và `m_c` (B.2). Không đổi quyết định nào của chủ dự án. Chưa chạy cargo để sinh số |
| 2026-12-21 | glassplan-fix7 | Sửa theo review Codex r7: ca visibility của `ColorMatrix`, `Noise` dời từ `gl2` sang `gl5` (doctest cần API công khai của `bl9`; WP-BACKDROP 3.1, 5.1 `table:flow`); `m_c` kẹp `PARAM_CLAMP_PX` trong `f64` trước khi đổi kiểu, lùi qua bước 2 của thang, bảng `table:refraction_margin` và test `refraction_margin_clamped_before_cast` (B.2, `rf3`); `gl0`, R-G4, C.2, Chưa kiểm đo `EffectEntry`, `EffectList`, `LayerPrimitive` và byte cấp phát theo bảng `table:effect_ram`; `A` của bước 2 và phạm vi I-K6 (B.2, `rf3`) |
| 2026-12-21 | glassplan-fix8 | Sửa theo review Codex r8: `gl7` cần `bk14` (bộ đo; A.5, đồ thị phụ thuộc), tham chiếu tới bước khác tự trích từ hàng bước (WP-BACKDROP 5.1); `⌈Δmax × scale⌉ > PARAM_CLAMP_PX` ⇒ khúc xạ lùi thay kẹp lề rồi chạy, bảng `table:refraction_margin` thêm σ > 0 (ca r8), vét cạn hằng nhỏ có oracle độc lập (B.2, `rf3` thêm `refraction_capture_domain_exhaustive`, PR-13..PR-16, Chưa kiểm). Không đổi quyết định nào của chủ dự án. Chưa chạy cargo |
| 2026-12-22 | glassplan-fix9 | Sửa theo review Codex r9: test nội bộ của `gl2`, `rf2` dựng bằng `with_effect_entries` và đọc bằng `effect_entries()` (A.3.4 bỏ quy ước "`effects()` nghĩa là `effect_entries()`"; đổi tên `with_effect_entries_normalizes_direct_fields`, `refraction_with_effect_entries_renormalizes`, `with_effect_entries_refraction_errors`; PG-17, PR-10, PR-11; luật `check_test_api` của WP-BACKDROP 5.1); oracle của vét cạn khúc xạ theo thang, không thoát sớm (B.2, `rf3`); `gl0` là tổ tiên của `gl1` (A.5, nhãn D-G1..D-G3, D-R1, D-R2); `refraction_ctor_clamps` một lần ở `rf2`. Không đổi quyết định nào của chủ dự án. Chưa chạy cargo |
| 2026-12-22 | glassplan-fix10 | Sửa theo review Codex r10 (không còn chặn; chỉ bộ kiểm của mô hình): oracle khúc xạ so từng trường của panel đã chọn và chạy cả ở ca lề vượt miền, "đường" của bảng `table:refraction_margin` lấy từ quyết định thật (B.2; số của bảng không đổi); luật tên API trong cột test thấy cả lời gọi có đối số, tên lạ là lỗi, giới hạn ghi rõ (A.3.4, WP-BACKDROP 5.1). Không đổi quyết định nào của chủ dự án, không đổi hành vi thiết kế. Chưa chạy cargo |
| 2026-12-23 | glass-ref | Phần của `gl1` không chờ quyết định: `graphics/glass_ref.rs` (chỉ test) tính một pixel kính từ nền **đã mờ**: băm và hạt, `ColorMatrix` năm bước, chuẩn hoá hệ số, đuôi bộ lọc, viền, ghép, lùi. Viền theo khuyến nghị Q-G1 (a), seed theo Q-G2, lùi theo Q-G5: đổi quyết định thì sửa tham chiếu. **Còn lại của `gl1`:** nối vào `backdrop_ref` và mô hình khoảng 8 bit (chờ `bk1`), xác nhận băm trên GPU (D-G1 của `gl0`). Ghi nhận cho Q-G2: `lowbias32(0) = 0` nên với seed 0 pixel đúng gốc neo luôn có hạt −0,5 (thấp nhất); mọi pixel khác bình thường. Ghi nhận cho Q-G1: `w` lấy tại tâm pixel nên ở scale 1, mép trùng lưới, viền chỉ đạt 0,5 × `highlight` trên một hàng pixel; ở scale 2 là 0,75 rồi 0,25 |
| 2026-12-23 | glass-decisions | Opus quyết Q-G1..Q-G11 theo ủy quyền của chủ dự án (A.8, B.4). Tạm, chờ chủ dự án xem ảnh: Q-G1, Q-G2 (mẫu hạt chung), Q-G4, Q-G9, Q-G10, Q-G11. Quyết định tạm **không** thay cho duyệt M-V3 và M-V4: `gl6` và `rf6` vẫn cần chủ dự án duyệt ảnh. Không đổi thiết kế, không đổi mã |
| 2026-12-24 | glass-pure | Phần của `gl1`, `gl2` không chờ bộ vẽ hay ADR; thêm A.9 (bảng bước làm được và bị chặn). Không đổi thiết kế |
| 2026-12-24 | gl2-color-matrix | `ColorMatrix` nội bộ, xong `gl2`; A.9 liệt kê việc còn làm được trước `L-b4`. Không đổi thiết kế |
| 2026-12-24 | gl3-pure | Phần thuần của `gl3`: đuôi bộ lọc trên CPU và trong shader; A.9 ghi phần đã làm và phần chờ bộ vẽ. Không đổi thiết kế |
| 2026-12-25 | gl4-shader | Phần shader của `gl4`: hạt và viền trong `fs_backdrop`; A.9 ghi phần đã làm và phần chờ `bk9`. Không đổi thiết kế |

## Phụ lục C. Tính toán (mô hình `changes/WP-BACKDROP-model/model.py`)

Mọi số "tính" của tệp này do cùng script với WP-BACKDROP sinh (WP-BACKDROP phụ lục A: lệnh, tám việc của `--check`
(gồm phủ ghim, bảng sinh so toàn văn, quét bảng viết tay, số gắn neo, khoảng trắng và đột biến theo ô, theo loại), kết
quả chạy trên home1 nguyên văn ở A.0). Bản trước chép đoạn Python và kết quả bằng tay; C.1 chép kết quả sai (380/384 B,
review r2b) và C.3 đọc mã từ một tệp tạm ngoài repo nên không tái tạo được. Mục dưới chỉ nêu khoá; mọi bảng số là
bảng sinh.

### C.1 Cỡ `ComposeParams`, `BackdropParams`, ô pass riêng (A.3.3)

Khoá `compose_params` (412, 416, 512), `backdrop_params` (148, 160, 256), `backdrop_params_glass` (540, 544, 768),
`single_filter_params` (164, 176, 256), `ub_slot_stride` 768, `filter_tail` (352, 352); bộ ba là (raw, cỡ, stride nếu
đứng riêng). Cả ba cỡ ≤ `SIZE` 656 của ô U-B (khoá `effect_params_backdrop`), nên stride ô vẫn 768 B và byte uniform
của P-K không đổi. Offset, cỡ, align từng trường: bốn bảng sinh dưới, do `model.py --tables` in từ bảng `STRUCTS` duy
nhất; `--check` so toàn văn (WP-BACKDROP phụ lục A việc 3). `BackdropParamsGlass` là `BackdropParams` sau `gl3`
(cùng struct WGSL, tên riêng chỉ trong mô hình); hàng `tail.*` là offset tuyệt đối của trường trong `FilterTail` lồng.
`anchor` và `count` là trường của struct chứa, không của `FilterTail` (A.3.3).

<!-- model:layout FilterTail -->
| `FilterTail` | offset | cỡ | align |
|---|---|---|---|
| `kinds` | 0 | 16 | 16 |
| `seeds` | 16 | 16 | 16 |
| `params` | 32 | 320 | 16 |
| **raw / cỡ** | — | 352 / 352 | 16 |
<!-- /model:layout -->

<!-- model:layout BackdropParamsGlass -->
| `BackdropParamsGlass` | offset | cỡ | align |
|---|---|---|---|
| `w_rows` | 0 | 48 | 16 |
| `tint` | 48 | 16 | 16 |
| `fallback` | 64 | 16 | 16 |
| `mask_rect` | 80 | 16 | 16 |
| `mask_radii` | 96 | 16 | 16 |
| `bhat_origin` | 112 | 8 | 8 |
| `n_origin` | 120 | 8 | 8 |
| `c_origin` | 128 | 8 | 8 |
| `opacity` | 136 | 4 | 4 |
| `d` | 140 | 4 | 4 |
| `flags` | 144 | 4 | 4 |
| `glass` | 160 | 16 | 16 |
| `tail` (`FilterTail`) | 176 | 352 | 16 |
| `tail.kinds` | 176 | 16 | 16 |
| `tail.seeds` | 192 | 16 | 16 |
| `tail.params` | 208 | 320 | 16 |
| `anchor` | 528 | 8 | 8 |
| `count` | 536 | 4 | 4 |
| **raw / cỡ** | — | 540 / 544 | 16 |
<!-- /model:layout -->

<!-- model:layout ComposeParams -->
| `ComposeParams` | offset | cỡ | align |
|---|---|---|---|
| `tail` (`FilterTail`) | 0 | 352 | 16 |
| `tail.kinds` | 0 | 16 | 16 |
| `tail.seeds` | 16 | 16 | 16 |
| `tail.params` | 32 | 320 | 16 |
| `mask_rect` | 352 | 16 | 16 |
| `mask_radii` | 368 | 16 | 16 |
| `anchor` | 384 | 8 | 8 |
| `c_origin` | 392 | 8 | 8 |
| `opacity` | 400 | 4 | 4 |
| `flags` | 404 | 4 | 4 |
| `count` | 408 | 4 | 4 |
| **raw / cỡ** | — | 412 / 416 | 16 |
<!-- /model:layout -->

<!-- model:layout SingleFilterParams -->
| `SingleFilterParams` | offset | cỡ | align |
|---|---|---|---|
| `kinds` | 0 | 16 | 16 |
| `seeds` | 16 | 16 | 16 |
| `params` | 32 | 80 | 16 |
| `anchor` | 112 | 8 | 8 |
| `src_origin` | 120 | 8 | 8 |
| `mask_rect` | 128 | 16 | 16 |
| `mask_radii` | 144 | 16 | 16 |
| `flags` | 160 | 4 | 4 |
| **raw / cỡ** | — | 164 / 176 | 16 |
<!-- /model:layout -->

### C.2 `ColorMatrix`

Khoá `color_matrix_bytes`: `[f32; 20]` = 80 B; `EffectEntry` (từ `gl2`) và `Effect` (từ `gl6`) là enum nên cỡ ≥ 80 B +
thẻ; cận trên theo mốc và byte cấp phát mỗi lớp ở bảng `table:effect_ram` (WP-BACKDROP 3.1). Test
`effect_list_stays_within_the_registered_memory` chặn mốc `gl2`; `gl6` chưa đo.

### C.3 Vùng thu khi có khúc xạ (B.2, C-R2)

Khoá `sgl1_s2_refr_d0`, `sgl1_s2_refr_d1` (lề px, `A`, byte; S-GL1 scale 2, σ 40 px), so `sgl1_s2_total` không khúc xạ;
`r25_refr_d0`, `r25_refr_d1`, `r25_norefr` (phần tử 960 × 540 giữa màn hình 1080p, σ 8 px, `d = 1`; byte, reads);
`sgl1_s2_sigma0_*` (đường σ 0, WP-BACKDROP A.5). `dispersion` 1 cho lề 25 px thay 24 vì `Δmax` của ca X17 (2), tính
trong `f64` theo đúng thứ tự công thức (`dmax64`: `(1 + 0,5 · 1) · 2 · 12 · (1 − 1/1,5)`), là `12,000000000000002`
(C-R1). Sai số đến từ thừa số `1 − 1/1,5` = `0,33333333333333337` (lớn hơn 1/3), nhân `36,0`; tích `1,5 × 8` thì
đúng `12,0` (khoá `x17_case2_factors`; bản fix3 quy sai cho `1,5 × 8`, review Codex r4).

### C.4 Bảng X17 (a) và các biến thể làm tròn (B.2, C-R1, PR-1..PR-4)

Khoá `x17`: mỗi dòng `(ca, Δmax f64, c = Δmax × scale, m kỳ vọng, ⌊c⌋, làm tròn gần nhất, ⌈c − 1e-6⌉, ⌈c f32⌉)`; ca (8) là
ca (1) với σ_b = 0 (`m_Δ = 16 + 1 = 17`). Cột `f32` cho thấy PR-4 bị ca (2), (3) bắt (24, 20 thay 25, 21). Khoá
`rounding_rule_inputs`: đầu vào và kỳ vọng của `refraction_margin_rounding_rule`.

### C.5 Kẹp `thickness` (B.2, review r2b)

Khoá `thickness_jump_old` (`Δmax` dp ở `thickness` 100 và ở 64, `ior` 1,1, `dispersion` 0: bước nhảy của quy tắc cũ
`+∞ ⇒ 64`), `thickness_new_monotone` (quy tắc mới không giảm, hữu hạn, `+∞` = `f32::MAX` = `1e6` trên lưới của B.2),
`thickness_new_inf_ior11`, `thickness_new_x17_5`.

### C.6 Ca cố định của đuôi trộn loại (A.6)

Khoá `tail_hashes` (`(x, y, h(x, y, 1), h(x, y, 2))`), `tail_codes` (mã sRGB của T1, T2, T3 ở bốn pixel),
`tail_min_pair_gap_codes` (khoảng cách nhỏ nhất, theo cặp đuôi, của chênh lớn nhất trên bốn pixel). Khoá `noise_mean`,
`noise_mean_below_bound` (A.3.1); `noise_003_linear`, `noise_003_linear_code_amplitude` (đơn vị tuyến tính),
`noise_003_srgb_steps`, `noise_003_srgb_max`, `noise_003_srgb_min`, `noise_003_case_9_8` (mã sRGB 8 bit của ảnh kiểm
chứng; R-G2).

### C.7 Tràn `f32` của `ColorMatrix` (A.3.4, C-G10, Q-G12)

Khoá `cm_overflow_exact` (đúng toán học của hàng `[f32::MAX, f32::MAX, −f32::MAX, −f32::MAX, 0]` trên `c = (1, 1, 1, 1)`:
0), `cm_overflow_raw` (`f32` không trần: cộng trái sang phải, cộng theo cặp), `cm_overflow_normalized_row` (hàng sau hàm
chuẩn hoá), `cm_overflow_normalized` (hai thứ tự sau chuẩn hoá), `cm_coeff_max_is_f32`, `cm_bound_worst_log2`,
`f32_max_log2`, `cm_safe_c_log2`. Hàm `f32r` mô phỏng làm tròn `f32` (tràn ⇒ `±∞`), `normalize_color_matrix` là quy tắc của A.3.4.
Khoá `cm_then_cases` (mỗi ca: trung gian `f64`, kết quả, trung gian `f32` thô, trung gian `f32` sau chuẩn hoá, kết quả
hữu hạn, bit `f32` của kết quả, bit khi chuẩn hoá dấu trước ép) và `cm_then_identity_bitwise` (số ma trận, bằng từng
bit): hàm `cm_then` theo năm bước của A.3.4, `_cm_arith` là làm tròn của bước (2) (đột biến PG-22 thay bằng `f32r`),
`_then_zero_sign` là bước (5) (đột biến PG-24 "chuẩn hoá dấu trước ép" thay bằng hàm đồng nhất).

### C.8 Thứ tự mặt nạ và dải tràn (A.3.3, PG-20, PG-21; review Codex r4)

Khoá `mask_order_case` (`M`, đúng, sai): pixel mép `M = 0,5`, nội dung đục premultiplied tuyến tính `(0,6, 0,3, 0,1, 1)`,
đuôi một `ColorMatrix` = `IDENTITY` với hàng alpha `a' = 0,5·a + 0,25` (`m[18] = 0,5`, `m[19] = 0,25`), `o = 1`, nền
trong suốt. Đúng (`filters(M · C)`, ADR bước 2): `(0,3, 0,15, 0,05, 0,5)`; sai (`M · filters(C)`, PG-21):
`(0,225, 0,1125, 0,0375, 0,375)`.

Khoá `strip_tail_case` (đúng, blit): pixel dải tràn ngoài hình, `C'` sau `Blur` = `(0,4, 0,4, 0,4, 0,5)`, đuôi
`[brightness(0,5)]`, nền xanh đục `B = (0, 0, 1, 1)`, `o = 1`. Đúng (`(o · tail(C')) over B`): `(0,2, 0,2, 0,7, 1)`;
blit thẳng không đuôi (PG-20): `(0,4, 0,4, 0,9, 1)`.
