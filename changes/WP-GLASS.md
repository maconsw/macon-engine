# WP-GLASS: vật liệu kính (Glass) và Liquid Glass (`Refraction`) trên WP-BACKDROP (kế hoạch, BƯỚC 0)

Nguồn: ADR 0019 (QĐ-3 bước 1 và 4, QĐ-5, QĐ-6, QĐ-7, QĐ-8, QĐ-12, 4.4, mục 5.3, mục 6, mục 9, X1, X2, X8, X9, X12 (c), X14,
X16, X17, X18, X21, 8.1 MC-GLASS, Q6, Q11, Q16, Q23, M-22), ADR 0015 (QĐ-10), ADR 0018 (mục 3, QĐ-7);
`ENGINE-FX-PLAN.md` (tài liệu PM `plans/ENGINE-FX-PLAN.md`, ngoài repo) mục 4.6 (WP-GLASS, `:157`), 4.7
(Refraction, `:159-177`), mục 5 (M-V3, M-V4, `:212-215`); `changes/WP-BACKDROP.md` (toàn bộ; ký hiệu `Ŝ`, `A`, `G_P`,
`read_P`, H-K, P-K, `gpu/backdrop.wgsl`, `BackdropParams`), `changes/WP-BLUR.md` (3.5, 3.7, C-B12, Q-B14, mục 9).
Nhánh `docs/wp-glass-plan` từ `origin/main` `2518887`; `tệp:dòng` dưới `crates/macon-engine/src/` đọc ở `2518887`.

**Phạm vi (chủ dự án 2026-12-20, "xem lên plan cho glass").** V1 = backdrop blur (WP-BACKDROP) + **glass material** (phần A
của tệp này, WP-GLASS). **Liquid Glass** (`Refraction`) là **phần B, WP riêng WP-REFRACT**, sau WP-GLASS (lý do ở B.0).

**Trạng thái: kế hoạch, chưa có mã, chưa duyệt.** Câu hỏi Q-G1..Q-G11 (A.8, B.4) chờ chủ dự án/PM. Bước: `gl0`..`gl7`
(phần A), `rf0`..`rf6` (phần B); bước của WP-BACKDROP `bk0`..`bk14`, WP-BLUR `bl*`, WP-LAYER `L-b*`.

**Nhãn nguồn** như `changes/WP-BACKDROP.md`: "suy ra từ mã" (đọc, chưa chạy), "tính" (Python cục bộ, phụ lục C), "chưa đo:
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
| C-G7 | ADR mục 9: không công khai kiểu chưa vẽ được | `BackdropFilter` công khai cần `noise`, `highlight` vẽ được và cửa sổ có `R` | Công khai một đợt ở `gl6` (Q-K1 của WP-BACKDROP, Q-G3) |
| C-G8 | `MANUAL-CHECKS.md` (ADR 8.1 MC-GLASS) | Không có trong repo này (`git ls-files`); có thể ở repo PM | `gl7` thêm mục MC-GLASS vào tệp ma trận kiểm tay ở nơi PM chỉ định (chưa kiểm vị trí) |
| C-G9 | ADR X12 (c) (`0019:720`) | Cần `ColorMatrix` (WP-BACKDROP C-K16) | `gl3` |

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
  `fs_compose` (blend src-over premultiplied): `out = o · M? · filters(C)` với `M` nhân ở lần đọc đầu (WP-BLUR C-B15).
- **Đứng trước** `Blur`/`DropShadow`: pass riêng `fs_color_matrix` hoặc `fs_noise` (trong `gpu/effect.wgsl`), ping-pong qua
  target `X` của WP-BLUR P-B, `effect_passes += 1`; nhân `M` nếu là bước đầu (quy tắc `src` của WP-BLUR 3.5).
- **Uniform: đuôi bộ lọc có thẻ loại, giữ thứ tự** (ADR `0019:126`, `:199`, `:203`). Đuôi gộp là dãy **tối đa
  `MAX_EFFECTS_PER_LAYER` = 4 ô**, ô `i` là phần tử thứ `i` của đuôi theo **đúng thứ tự danh sách**, loại trộn tuỳ ý (vd.
  `[Noise(seed = 1), ColorMatrix, Noise(seed = 2)]` là ba ô: Noise, ColorMatrix, Noise). Khối `FilterTail` (WGSL):
  `kinds: vec4<u32>` (thẻ ô `i`: 0 trống, 1 `ColorMatrix`, 2 `Noise`), `seeds: vec4<u32>` (seed của ô Noise, 0 ở ô khác),
  `params: array<vec4<f32>, 20>` (ô `i` dùng `params[5i .. 5i + 5]`: `ColorMatrix` đủ 20 `f32`; `Noise` dùng
  `params[5i].x = amount`, phần còn lại 0), `count: u32`; gốc neo hạt `anchor: vec2<i32>` một lần cho cả lớp (mọi `Noise`
  của một lớp có cùng gốc neo theo QĐ-6). Shader lặp `i = 0 .. count` và rẽ theo `kinds[i]`: áp đúng một phép mỗi ô,
  không gộp, không sắp lại. Seed để ở `vec4<u32>` riêng, không `bitcast` vào `f32` (tránh mẫu bit NaN qua bộ nhớ uniform).
  Cỡ (mô hình `changes/WP-BACKDROP-model/model.py`, khoá `compose_params`, `backdrop_params_glass`,
  `single_filter_params`; luật bố trí WGSL, offset từng trường do hàm `layout` sinh, C.1): `ComposeParams` (lớp không
  backdrop) = `FilterTail` (offset 0, 352 B) + `mask_rect`, `mask_radii` (352, 368) + `anchor`, `c_origin` (384, 392) +
  `opacity`, `flags`, `count` (400, 404, 408) ⇒ raw 412 ⇒ **416 B** ≤ `SIZE` 656; `BackdropParams` của WP-BACKDROP
  (raw 148, offset cuối `flags` 144) + số hạng glass `glass: vec4<f32>` (`noise`, `highlight`, `W`, 0; offset 160) +
  `FilterTail` (`kinds` 176, `seeds` 192, `params` 208..528) + `anchor` (528), `count` (536) ⇒ raw 540 ⇒ **544 B** ≤ 656;
  ô của pass riêng (`fs_color_matrix`/`fs_noise`, một ô có thẻ) raw 164 ⇒ **176 B**. Cả ba nằm trong ô U-B có sẵn: stride
  vẫn `roundUp(256, 656) = 768` B (alignment 256 của `Limits::default()`), nên mô hình byte uniform của WP-BACKDROP 3.5
  (`(số pass hiệu ứng + 1) × 768`) **không đổi**; nếu đứng riêng, stride là 512 B cho 416 B và 768 B cho 544 B.
  `min_binding_size` của layout ghép backdrop (cả `fs_backdrop` lẫn `fs_backdrop_solid`, A.3.3 dưới) là 544 từ `gl3`;
  test `backdrop_uniform_size_matches_wgsl` của WP-BACKDROP (`bk6`) chạy lại với 544 và 544 − 16 (như
  `effect_uniform_size_matches_wgsl` của WP-BLUR), `compose_uniform_size_matches_wgsl` mới cho 416.
- **Mã hoá trên CPU** (`gpu/compose.rs`, `pub(crate)`, thuần): `encode_tail(&[Effect]) -> FilterTail` nhận đuôi đã tách
  (WP-BLUR `check_chain` đã bảo đảm ≤ 4 phần tử), ghi ô theo chỉ số danh sách; test đặt giá trị trên bytes (C.1).
- **Biên (QĐ-12):** lề 0 (pixel alpha 0 giữ trong suốt), `effect_chain_bounds` thêm hai bước lề 0.
- **Phương án lùi:** gộp ⇒ chỉ khi cả lớp lùi; pass riêng ⇒ không cấp được `X` ⇒ bỏ bước (H-B của WP-BLUR: bước pass riêng
  không có bậc hạ, `d` không áp); `effects_skipped`.

### A.3.4 Preset và API (công khai ở `gl6`, Q-K1/Q-G3)

```rust
// graphics/effect.rs (phác thảo, chỉ mục ADR 4.4)
pub enum Effect { Blur(..), DropShadow(..), Backdrop(BackdropFilter), ColorMatrix(ColorMatrix), Noise(Noise) }
pub struct ColorMatrix { pub m: [f32; 20] }  // IDENTITY, new, saturate, brightness, contrast, grayscale, then
pub struct Noise { pub amount: f32, pub seed: u32 }  // new, with_seed
impl BackdropFilter {
    pub fn glass(tint: Color) -> Self;
    #[must_use] pub fn with_noise(self, amount: f32) -> Self;      // chữ ký như ADR 0019 4.4
    #[must_use] pub fn with_highlight(self, amount: f32) -> Self;
}
```

- Kẹp: `amount`, `noise`, `highlight` NaN ⇒ 0, kẹp `[0, 1]`; `ColorMatrix::new` phần tử không hữu hạn ⇒ `IDENTITY` (ADR).
- **Trường công khai gán thẳng (I-B14 của WP-BLUR, review r2b).** `ColorMatrix::m`, `Noise::amount` (và mọi trường
  `f32` của `BackdropFilter`, `Refraction`) là trường `pub`, nên giá trị qua được hàm dựng chưa chắc là giá trị nằm trong
  danh sách. `with_effects` (cửa duy nhất vào danh sách) chạy **lại cùng hàm chuẩn hoá** của hàm dựng cho từng phần tử
  và lưu bản đã chuẩn hoá: `ColorMatrix` có phần tử không hữu hạn ⇒ lưu `IDENTITY` (cả ma trận, như `new`); `Noise::amount`
  NaN ⇒ 0, kẹp `[0, 1]`; `seed` giữ. `effects()` trả bản đã chuẩn hoá, nên mọi `f32` trong đó hữu hạn và
  `layer == layer.clone()` (I-B14). Một hàm chuẩn hoá mỗi kiểu, hàm dựng và `with_effects` gọi chung (không chép quy tắc).
- `glass(t₁).with_tint(t₂).effective_fallback()` = `t₂` alpha 1 (X1 (i)).

### A.3.5 Phương án lùi có thông số (QĐ-8)

| Ca | Ảnh | Đếm |
|---|---|---|
| `Backdrop`/`glass` lùi (F1, F2, F3, F5 của WP-BACKDROP) | hình đặc `F = effective_fallback()` (alpha 1), mặt nạ `M`, `opacity`; **không** hạt, **không** viền của glass; nội dung lớp và đuôi `ColorMatrix`/`Noise` của nó vẫn áp qua `content_term` (A.3.3) | `effects_skipped += 1` || `ColorMatrix`/`Noise` gộp, cả lớp lùi (gồm F4 của WP-BACKDROP) | nội dung không đổi màu/không hạt | `+1` mỗi phần tử (trong `1 + số hiệu ứng`) |
| `ColorMatrix`/`Noise` pass riêng, thiếu `X` | bỏ bước và mọi bước sau (H-B bỏ đuôi) | `+ (n − m)` |

### A.3.6 Ngân sách (đăng ký trước)

| # | Hạng mục | Tiêu chí | Đo |
|---|---|---|---|
| N-G1 | GPU: S-GL4 (S-BD4 với `glass(trắng 0,12)`) trừ S-BD4 cùng σ | ≤ 0,1 ms 1080p, ≤ 0,15 ms 1440p | RTX (#116) |
| N-G2 | GPU: Glass Dashboard 1440p (M-V3) | ≤ 1,7 ms p95; khung p99 ≤ 6,94 ms nếu màn hình 144 Hz | RTX + cửa sổ (cần WP-SCENE) |
| N-G3 | Byte: Glass so backdrop trần | **0 B** target thêm (bộ đếm `backdrop_bytes` bằng nhau; CI) | CI |
| N-G4 | Pass: Glass so backdrop trần; hai `ColorMatrix` cuối so một | `effect_passes`, `passes` bằng nhau (X16 (d); CI) | CI |
| N-G5 | `ColorMatrix` pass riêng | `effect_passes += 1`, byte `X` = `|T| × 4` nếu chưa có (CI) | CI |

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
| **gl0** | Dò trên home1, không commit mã thăm dò: băm `lowbias32` CPU = WGSL từng bit (4.096 điểm, llvmpipe); `size_of::<Effect>()` với `ColorMatrix` (80 B, `Effect` lớn hơn: báo, C.2); baseline S-GL4 | (báo cáo) | `bk6` | S |
| **gl1** | Tham chiếu CPU: mở rộng `backdrop_ref` với hạt, viền (Q-G1), `color_matrix_ref` (năm bước `f64`), băm; mô hình khoảng | `color_matrix_ref_x16_cases` (X16 (a), (b), (c), (f)), `noise_hash_reference_values` (bảng cố định), `glass_ref_highlight_cases`, `glass_ref_zero_terms_identity` | `bk1` | M |
| **gl2** | API `pub(crate)`: `ColorMatrix`, `Noise`, `glass`, `with_noise`, `with_highlight`; `check_chain` thẻ thật; kẹp | `color_matrix_ctor_nonfinite_identity`, `with_effects_normalizes_direct_fields` (gán thẳng `m[0]`, `m[4]`, `m[19]` = NaN, `+∞`, `−∞` lần lượt ⇒ `effects()` chứa `IDENTITY`; ma trận hữu hạn ngoài `[0, 1]` giữ nguyên bit; `Noise::amount` gán NaN, 2, −1 ⇒ 0, 1, 0; mỗi ca `layer == layer.clone()` và không phần tử `f32` nào của `effects()` không hữu hạn), `color_matrix_then_is_product`, `noise_ctor_clamps`, `glass_preset_values`, X1 `glass_fallback_follows_tint` | `bk2` | S |
| **gl3** | GPU bộ lọc nội dung: `fs_color_matrix`, `fs_noise` (pass riêng), gộp cuối danh sách trong `fs_compose` (lớp không backdrop) và trong `fs_backdrop` (áp lên `C'`) | X16 (d) `color_matrix_tail_no_extra_pass`, X16 (e) đột biến trong kit, `color_matrix_gpu_in_interval`, X12 (c) `backdrop_grayscale_content_keeps_backdrop`, `backdrop_solid_fallback_keeps_content_tail` (lớp có `Backdrop`, nội dung đục một nửa hình, đuôi `ColorMatrix::grayscale(1)`; ép backdrop lùi hai cách: `FORCE_BACKDROP_SOLID` và `DENY_SCENE_R` (F1) của WP-BACKDROP 3.8: pixel nội dung trong khoảng 8 bit của tham chiếu CPU áp đuôi, kênh R = G = B, khác ảnh cùng cảnh không đuôi; pixel hình ngoài nội dung bằng `F`; `effects_skipped == 1` (chỉ `Backdrop`); X12 (c) phía lùi), X8 cho `Noise` (`noise_deterministic`, `noise_follows_layer`), `noise_hash_cpu_equals_gpu` (I-G3), `color_matrix_before_blur_separate_pass`, `compose_tail_encode_order` (CPU: `[Noise(seed = 1), ColorMatrix(brightness(0,5)), Noise(seed = 2)]` ⇒ `kinds = [2, 1, 2, 0]`, `seeds = [1, 0, 2, 0]`, `params[0].x = amount`, `params[5..10]` = ma trận, `count = 3`; byte kỳ vọng viết sẵn), `compose_mixed_tail_order_gpu` (đầu vào và kỳ vọng cố định ở A.6 "Ca cố định của đuôi trộn loại") | `gl2`, `bk7` | M |
| **gl4** | Số hạng glass trong `fs_backdrop`: hạt `noise`, viền `highlight` | `glass_zero_terms_equal_backdrop` (I-G1), `noise_static_when_background_scrolls`, `highlight_confined_to_rim`, `highlight_symmetric_shape`, `glass_gpu_in_interval` (G-K2 mở rộng), `glass_fallback_equals_backdrop_fallback` (I-G7), N-G3/N-G4 bộ đếm | `gl3`, `bk9` | M |
| **gl5** | Ngân sách, damage, ngẫu nhiên, đột biến cho phần mới: H-B với bước `ColorMatrix`/`Noise` pass riêng; ngẫu nhiên GPU thêm 500 cảnh glass; kit PG-1..PG-18 | `ladder_color_matrix_step_skipped`, `glass_random_gpu_scenes`, kit (kết quả trong PR) | `gl4`, `bk13` | M |
| **gl6** | **Công khai một đợt** (Q-K1, Q-G3): `Effect::Backdrop`, `BackdropFilter` (đủ trường, `glass`), `ColorMatrix`, `Noise`, `MAX_BACKDROPS`, `FrameStats::backdrops`; `SDK.md`, `RELEASE_NOTES.md`, CODEMAP; doctest không GPU (dựng giá trị) và ` ```no_run ` cho ví dụ vẽ | `check_user_docs.py`, doctest; X2 ca công khai | (a): `gl5`, WP-SCENE (cửa sổ có `R`), quyết định Q-G1 (dạng công thức), Q-G2, Q-G3, Q-G4 ("giữ đề xuất ADR tới M-V3"); (b): `gl7` | M |
| **gl7** | M-V3: ví dụ `examples/glass_dashboard.rs` (cửa sổ; CI chỉ biên dịch), cảnh đo S-GL-DASH, mục MC-GLASS (C-G8), số N-G1/N-G2; chủ dự án xem (vòng chỉnh +0,5–1 ngày mỗi vòng, kế hoạch FX) | bộ đo (theo `bk14`), ảnh/video đính kèm PR | (a): `gl6`; (b): `gl5`, WP-SCENE | M |

Tổng phần A: **8 bước** (2 S: `gl0`, `gl2`; 6 M) ở cả hai phương án của Q-G3; chỉ thứ tự `gl6`/`gl7` đổi.

**Đồ thị phụ thuộc theo Q-G3** (một khuyến nghị duy nhất: (a); R-G1 dùng cùng khuyến nghị):

- **(a), khuyến nghị: công khai trước M-V3.** `gl5` + WP-SCENE ⇒ `gl6` (công khai, preset ghi "có thể đổi giữa 0.x")
  ⇒ `gl7` (M-V3: `examples/glass_dashboard.rs` dùng API công khai) ⇒ `rf0`. Lý do: crate `0.1.0-alpha.1`,
  `publish = false` (`Cargo.toml`), nên đổi preset hay hằng viền sau vòng duyệt không phá người dùng phát hành nào; ví dụ
  M-V3 là ví dụ thật trong `examples/` (CI biên dịch), không phải đường nội bộ.
- **(b): công khai sau M-V3.** `gl5` + WP-SCENE ⇒ `gl7` (M-V3: demo là test `#[ignore]` mở cửa sổ **trong** crate, vì
  `examples/` là crate ngoài không dùng được API `pub(crate)`; ghi rõ trong PR) ⇒ `gl6` (công khai sau khi chủ dự án
  duyệt M-V3; `examples/glass_dashboard.rs` chuyển sang `gl6`) ⇒ `rf0`. Hệ quả: WP-REFRACT (`rf0` cần `gl6`) chờ thêm
  vòng duyệt M-V3; demo không chạy được bằng `cargo run --example` tới `gl6`.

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
  | PG-17 | `with_effects` lưu `ColorMatrix` gán thẳng nguyên trạng (không chuẩn hoá lại) | `with_effects_normalizes_direct_fields` |
  | PG-18 | Chuẩn hoá lại chỉ thay phần tử NaN bằng 0 (không về `IDENTITY` cả ma trận như `new`) | `with_effects_normalizes_direct_fields` |

## A.7 Rủi ro

| # | Rủi ro | Giảm |
|---|---|---|
| R-G1 | Thẩm mỹ cần nhiều vòng (M-V3): công thức viền, preset đổi sau công khai | Preset ghi "có thể đổi giữa 0.x" (ADR R-4); tham số tường minh là hợp đồng; crate alpha, `publish = false`, nên công khai trước M-V3 (Q-G3 (a)) và chỉnh preset/hằng viền sau vòng duyệt không phá người dùng phát hành |
| R-G2 | Hạt 0,03 trên 8 bit: biên độ ±3,8 mã, dải màu do bão hoà 1,8 khuếch đại | ĐO-K4 của WP-BACKDROP; Q10 (`Rgba16Float`) chỉ khi có hai bằng chứng |
| R-G3 | Hai bảng cạnh nhau cùng mẫu hạt (seed hằng) thấy lặp | M-V3 xem; Q-G2 |
| R-G4 | `Effect` lớn hơn (80 B với `ColorMatrix`): `LayerPrimitive` và display list tốn RAM | `gl0` đo; mảng cố định `MAX_EFFECTS_PER_LAYER + 2` hay `Vec` chọn theo số (WP-BLUR 3.1) |
| R-G5 | Cửa sổ chưa có `R` (WP-SCENE) chặn `gl6`, `gl7` | Q-K9; WP-SCENE lập lịch song song phần A |

## A.8 Câu hỏi (phần A)

| # | Người quyết | Câu hỏi | Khuyến nghị | Hệ quả nếu không | Quyết định |
|---|---|---|---|---|---|
| Q-G1 | Chủ dự án | Công thức viền sáng (C-G1) | (a) vô hướng, `RIM_WIDTH_DP = 1`, trắng phủ trên `N`; hằng chốt M-V3 | (b) có hướng: thêm hai hằng thẩm mỹ, test đối xứng không áp | |
| Q-G2 | Chủ dự án | Seed và hàm băm của hạt backdrop (C-G2, C-G3) | seed hằng 0, `lowbias32`, đều `[−0,5, 0,5)` | seed theo vị trí: hạt "bơi" khi bảng di chuyển (trái Q16) | |
| Q-G3 | Chủ dự án | Thời điểm công khai Backdrop/Glass | (a) `gl6` sau `gl5` và WP-SCENE, trước M-V3 (`gl6` ⇒ `gl7` ⇒ `rf0`); preset ghi "có thể đổi" | (b) sau M-V3 (`gl7` ⇒ `gl6` ⇒ `rf0`): API và WP-REFRACT chậm hơn một vòng duyệt, demo M-V3 là test `#[ignore]` trong crate (A.5) | |
| Q-G4 | Chủ dự án | Giá trị preset `glass` | Giữ đề xuất ADR tới M-V3, chốt ở M-V3 (MC-GLASS) | — | |
| Q-G5 | Chủ dự án | Lùi của glass không hạt, không viền (ADR) | Giữ ADR | Thêm viền trên lùi: đổi QĐ-8, thêm đường | |
| Q-G6 | PM | `gpu/backdrop.wgsl` đổi tên `gpu/compose.wgsl` chứa cả `fs_compose` (C-G5) | Đồng ý ở `gl3` | Hai module trùng hàm | |

---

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
| C-R1 | ADR QĐ-7: `Δmax` là supremum "chính xác"; X17 (a) ca (2) lề `⌈12 × 2⌉ = 24` px, ca (3) 20 px; X17 (a) là "ca số tính tay", "test viết kỳ vọng theo hằng thật" (`0019:725`) | `f64` theo thứ tự công thức ADR: ca (2) `12,000000000000002` dp ⇒ `⌈24,000000000000004⌉ = 25`; ca (3) `10,000000000000002` ⇒ 21; `f32` cho 24 và 20 (tính, C.4). Bản đầu khuyến nghị kỳ vọng X17 (a) tính bằng **cùng hàm** đang kiểm: hàm sai thì kỳ vọng sai theo, test không bắt được (review r1) | Q-G8: quy tắc `m = ⌈c⌉`, `c = Δmax × scale` tính `f64` đúng thứ tự công thức ADR, không dung sai. `c` lệch giá trị thật vài ulp: dư 1 px khi giá trị thật nguyên (ca (2), (3)); thiếu chỉ khi giá trị thật vượt một số nguyên dưới vài ulp (< 1e-13 px), phần đó nằm trong lề vết lọc mà X17 (b) kiểm. Kỳ vọng X17 (a) là **bảng số viết sẵn** (B.2) cho `K_DISP = 0,5`, không gọi hàm nào của `gpu/`; đổi `K_DISP` ⇒ PR đó tính lại bảng ngoài repo và sửa kế hoạch. Quy tắc làm tròn kiểm riêng (`refraction_margin_rounding_rule`, B.3) |
| C-R2 | `ENGINE-FX-PLAN.md:164`: lấy mẫu "backdrop đã blur nhẹ (σ nhỏ)"; ADR không đặt σ cho `Refraction` | σ nhỏ (≤ 8 px) ⇒ `d = 1` ⇒ hai target cỡ `A` (WP-BACKDROP R-K2): phần tử 25 % màn hình 1080p σ 8 px: 7.630.848 B (tính, C.3) | Ngân sách RF-2 đăng ký theo mô hình; M-V4 dùng σ do chủ dự án chọn |
| C-R3 | ADR 4.4 `specular`: "Fresnel Schlick + đèn hướng cố định", không hằng | Cần `F0`, hướng đèn, mũ | Q-G9: đề xuất `F0 = ((ior − 1)/(ior + 1))²`, đèn hướng `normalize(−1, −1, 1)`, Blinn-Phong mũ 32; chốt ở M-V4 |
| C-R4 | ADR `K_DISP` (0,5 trong ví dụ) | Chốt ở WP-REFRACT bằng mắt | Q-G10; `rf0` dựng ảnh mẫu 0,25/0,5/1 cho chủ dự án |
| C-R5 | `0019:224` góc bo có `bevel` > bán kính: đường nối | Chấp nhận ở bản đầu, chốt bằng mắt M-V4 | Q-G11: giữ, hoặc kẹp `bevel ≤ radius` (đổi hành vi) |

## B.2 Thiết kế (tóm tắt; đủ cho `rf*` khi phần A xong)

- **API** (ADR 4.4): `Refraction { thickness, ior, bevel, dispersion, specular }`, `new`, `with_dispersion`,
  `with_specular`; kẹp: `thickness` NaN/âm ⇒ 0, rồi **mọi** giá trị (hữu hạn hay `+∞`) kẹp vào
  `[0, MAX_REFRACTION_THICKNESS_DP]`, `MAX_REFRACTION_THICKNESS_DP = 1024` dp (`pub(crate)`, đề xuất của kế hoạch, ADR chỉ
  ghi "`>= 0`"; chốt ở `rf0` cùng C-R3..C-R5); `ior` NaN ⇒ 1, kẹp `[1, 3]`; `bevel` NaN/âm ⇒ 0 (kẹp lúc vẽ vào
  `[0, min(w, h)/2]`); `dispersion`, `specular` NaN ⇒ 0, kẹp `[0, 1]`. Hàm dựng kẹp; `with_effects` kẹp **lại** trường
  gán thẳng và lưu bản đã kẹp (cùng quy tắc A.3.4). Luật danh sách: `Refraction` cần `Backdrop`, tối đa một
  (`check_chain` có sẵn). Không texture (Q23 hoãn).
  **Vì sao một trần cho mọi `thickness`** (review r2b): bản trước đưa riêng `+∞` về 64 dp trong khi giá trị hữu hạn lớn
  hơn vẫn hợp lệ, nên `Δmax` nhảy xuống khi `thickness` tăng tới `+∞`: `ior` 1,1, `dispersion` 0 cho 18,18 dp ở
  `thickness` 100 nhưng 11,64 dp ở `+∞` (mô hình, khoá `thickness_jump_old`). Kẹp chung làm `Δmax` không giảm theo
  `thickness` trên cả miền (gồm `+∞` = `1e6` = 1024 dp), hữu hạn, và không đổi ca X17 (5) (`thickness` 100 < 1024,
  `Δmax` 64); mô hình kiểm trên lưới `ior` ∈ {1; 1,0001; 1,01; 1,1; 1,5; 3} × `dispersion` ∈ {0; 0,5; 1} (khoá
  `thickness_new_monotone`). Trần 1024 dp giữ `thickness · 2 · (1 + K_DISP)` dưới 3.072, không tràn `f32` trong shader.
- **Biên:** `gpu/backdrop_plan.rs` đặt `m_Δ` của WP-BACKDROP 3.3: `m_Δ = ⌈Δmax × scale⌉ + [σ_px < 0,25]` khi
  `Δmax > 0`, ngược lại 0; `Δmax` theo QĐ-7 (nhánh `b = 0` ⇒ 0; trần sau tán sắc), làm tròn theo C-R1. Một chỗ (`0019:346`).
- **Đường thu mở rộng khi σ 0** (review r1 CHẶN 1; WP-BACKDROP C-K25, 3.4 dòng 3d). `Backdrop` có `σ_px < 0,25` và
  `Refraction` có `Δmax > 0`: `N_Δ` lấy mẫu tại `p + Δ_c` có thể ra ngoài `Ŝ`, nên `B̂` (cỡ `Ŝ`) không đủ. Thêm pass `Cap`
  (`fs_blur` với `K = 0`, cờ đọc gốc): `read_P` → `X` cỡ `A`, `A = align8(Ŝ ⊕ m_Δ)`. Lệnh ghép đọc `N₀` bằng song tuyến
  bốn `textureLoad` của `X` tại toạ độ texel `p − A.min + Δ_c` (số nguyên = tâm texel); `B` vẫn từ `B̂` tại `p`. Vì sao
  `+1`: song tuyến chạm texel `⌊x⌋` và `⌊x⌋ + 1`, nên chỉ số lệch tối đa `⌊Δmax × scale⌋ + 1 ≤ m_Δ`; đây là "phần thiếu"
  của vết lấy mẫu mà `0019:346` cho cộng trong hàm biên. Khi `σ_px ≥ 0,25` không cộng: phần dư của `reach` (≥ `K + 11`
  ở `d = 1`) phủ vết này, X17 (b) kiểm. Bộ đếm: `effect_passes += 1`, `passes += 2` (đoạn mới + `Cap`), byte
  `4·|Ŝ| + 4·|A|` (WP-BACKDROP 3.5), chỉ `k = 0` (không mờ thì không hạ mẫu). Thang: bước 1 chỉ `k = 0`; bước 2 bỏ `X`,
  `m_Δ = 0`, `N` từ `B̂` (đường 3c, `Δ = 0`). X21 (c) (σ 0) chạy đúng đường này.
- **Bảng kỳ vọng X17 (a) viết sẵn** (`K_DISP = 0,5`; tính ngoài repo, C.4; cột "ADR" là số minh hoạ của `0019:725`):

  | Ca | Tham số (`thickness` dp, `ior`, `bevel` dp, `dispersion`, scale, σ_b) | `Δmax` dp (`f64`) | `c = Δmax × scale` | lề `m` kỳ vọng (px) | ADR | lề của `backdrop_read` |
  |---|---|---|---|---|---|---|
  | (1) | 12; 1,5; 18; 0; 2; σ_b > 0 | 8,0 | 16,0 | 16 | 16 | `reach(σ_b) + 16` |
  | (2) | 12; 1,5; 18; 1; 2; σ_b > 0 | 12,000000000000002 | 24,000000000000004 | **25** | 24 | `reach(σ_b) + 25` |
  | (3) | 12; 1,5; 18; 0,5; 2; σ_b > 0 | 10,000000000000002 | 20,000000000000004 | **21** | 20 | `reach(σ_b) + 21` |
  | (4) | 60; 2; 18; 1; 1; σ_b > 0 | 64,0 (trần sau tán sắc) | 64,0 | 64 | 64 | `reach(σ_b) + 64` |
  | (5) | 100; 3; 18; 0; 1; σ_b > 0 | 64,0 | 64,0 | 64 | 64 | `reach(σ_b) + 64` |
  | (6) | 12; 1,5; **0**; 1; 2; σ_b > 0 | 0 | 0 | 0 | 0 | `reach(σ_b)` |
  | (7) | 10; 1,33; 18; 0; 1,5; σ_b > 0 | 4,962406015037595 | 7,443609022556393 | 8 | — | `reach(σ_b) + 8` |
  | (8) | như (1), **σ_b = 0** | 8,0 | 16,0 | 16 | — | `16 + 1 = 17` (đường 3d) |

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
  2.065.632 B (so 2.057.088 B không khúc xạ); `dispersion` 1 (`K_DISP` 0,5) ⇒ lề 25 px (C-R1), 2.070.000 B. Cùng bảng với
  σ 0 (đường 3d; WP-BACKDROP A.5): `dispersion` 0 ⇒ `m_Δ = 17`, 4.118.016 B; `dispersion` 1 ⇒ `m_Δ = 26`, 4.214.784 B (so
  1.920.000 B khi σ 0 không khúc xạ): `X` cỡ `A` độ phân giải đầy đủ làm σ 0 có khúc xạ đắt hơn σ 40 px có khúc xạ.

## B.3 Các bước (mọi bước ≤ M)

| Bước | Nội dung | Test | Cần | Cỡ |
|---|---|---|---|---|
| **rf0** | Dò/ảnh mẫu trên home1 (không commit mã): ảnh `K_DISP` ∈ {0,25; 0,5; 1}, `bevel` > bán kính, `specular` cho chủ dự án (C-R3–C-R5); chi phí ba mẫu (llvmpipe, chỉ tương đối) | (báo cáo, ảnh) | `gl6` | S |
| **rf1** | Tham chiếu CPU: trường `Δ_c` (QĐ-7), `Δmax`, lấy mẫu theo kênh, mặt nạ ở dải; X17 (a), (b), X21 (b) | `refraction_delta_max_cases` (X17 (a): tám ca của bảng B.2, kỳ vọng là hằng viết sẵn, không gọi hàm của `gpu/`), `refraction_margin_rounding_rule` (hàm làm tròn đứng riêng, đầu vào `c` viết sẵn: 16,0 ⇒ 16; 24,000000000000004 ⇒ 25; 20,000000000000004 ⇒ 21; 7,443609022556393 ⇒ 8; 0 ⇒ 0; 23,999999999999996 ⇒ 24), `refraction_reads_inside_capture` (X17 (b), gồm σ_b = 0 với vết song tuyến trên `X`), `refraction_band_delta_equals_edge` (X21 (b)), `refraction_field_symmetric` | `rf0` | M |
| **rf2** | API `pub(crate)` `Refraction`, kẹp, `check_chain` ca thật (X2: hai `Refraction`, không `Backdrop`) | `refraction_ctor_clamps`, `refraction_thickness_clamp_monotone` (`thickness` ∈ {0; 12; 100; 1.000; 1.024; 1.025; `1e6`; `f32::MAX`; `+∞`} × lưới `ior`/`dispersion` của B.2: `Δmax` không giảm, 1.025 trở lên cho cùng `Δmax` như 1.024, ca `ior` 1,1 ở `+∞` cho 64 dp), `refraction_with_effects_renormalizes` (gán thẳng NaN/`±∞` vào từng trường ⇒ `effects()` bằng kết quả hàm dựng cùng đầu vào; `layer == layer.clone()`), `with_effects_refraction_errors` | `rf1` | S |
| **rf3** | Kế hoạch: `m_Δ` (B.2), H-K bước 2, byte, X14 (a) ca `Backdrop + Refraction` | `refraction_capture_region` (gồm σ 0: `m_Δ` có `+1`, byte `4·|Ŝ| + 4·|A|`), `refraction_ladder_step2` (gồm σ 0: bước 1 chỉ `k = 0`, bước 2 bỏ `X`), `effect_bounds_backdrop_refraction` (X17 (a): tám ca của bảng B.2 trên `effect_chain_bounds` và `gpu/backdrop_plan.rs`, kỳ vọng viết sẵn) | `rf2` | M |
| **rf4** | GPU: `N_Δ`, `specular`, đường thu mở rộng σ 0 (pass `Cap`, B.2); X9, X17 (c), X21 (c) | `refraction_zero_thickness_matches_backdrop` (≤ 1/255, `specular = 0`), `refraction_flat_center_matches_backdrop`, `refraction_bevel_zero_matches_backdrop`, `refraction_symmetric_image`, X17 (c) `refraction_dispersion_inside_capture_gpu`, X21 (c) `refraction_band_gpu` (σ 0 ⇒ đường 3d), `refraction_sigma_zero_capture_gpu` (σ 0, `dispersion` 0 và 1, dải màu đánh dấu ngay trong mép `A`: ảnh khớp tham chiếu CPU, không kẹp cạnh; `effect_passes == 1`, `backdrop_bytes` bằng mô hình) | `rf3` | M |
| **rf5** | Lùi, damage, `B_eff` (X18 ca refraction), X15, ngẫu nhiên, kit đột biến (X17 (d), X21 (d) và PR-1..PR-10 của B.3) | `refraction_fallback_counts_two`, `x18_refraction_*`, `refraction_random_gpu_scenes`, kit | `rf4` | M |
| **rf6** | Công khai `Refraction` (chủ dự án), `SDK.md`, ví dụ M-V4 (điều khiển nút/thanh trượt/tab, cửa sổ; CI chỉ biên dịch), đo RF-1, RF-3; 2 vòng chủ dự án | `check_user_docs.py`, doctest, bộ đo | `rf5`, WP-SCENE | M |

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
| PR-10 | `with_effects` không kẹp lại `thickness`/`ior` gán thẳng | `refraction_with_effects_renormalizes` |

## B.4 Câu hỏi (phần B)

| # | Người quyết | Câu hỏi | Khuyến nghị | Quyết định |
|---|---|---|---|---|
| Q-G7 | Chủ dự án | Tách Liquid Glass thành WP-REFRACT riêng, sau WP-GLASS, công khai riêng (B.0) | Đồng ý | |
| Q-G8 | PM | Làm tròn `Δmax` (C-R1) | `m = ⌈c⌉` trên `f64` theo thứ tự công thức ADR (bảo thủ, có thể dư 1 px); kỳ vọng X17 (a) là bảng viết sẵn B.2, quy tắc làm tròn kiểm riêng | |
| Q-G9 | Chủ dự án | Hằng `specular` (C-R3) | Đề xuất ở B.1, chốt M-V4 | |
| Q-G10 | Chủ dự án | `K_DISP` (C-R4) | Chọn trên ảnh `rf0`; mặc định 0,5 tới đó | |
| Q-G11 | Chủ dự án | `bevel` > bán kính góc (C-R5) | Giữ (ADR), xem ở M-V4 | |

---

## Phụ thuộc và thứ tự chung

WP-LAYER (`L-b4`..`L-b13`) → WP-BLUR (`bl*`) → WP-BACKDROP (`bk0`..`bk14`) → WP-GLASS (`gl0`..`gl7`) → WP-REFRACT
(`rf0`..`rf6`); WP-SCENE (cửa sổ có `R`) song song, chặn `gl6`, `gl7`, `rf6`. Bước đầu của mỗi WP là đo/dò trên home1
(`bk0`, `gl0`, `rf0`). Tổng: 15 + 8 + 7 = **30 bước**, không bước L.

## Chưa kiểm

- Băm `lowbias32` cùng bit trên llvmpipe/WARP/RTX/WebGPU: suy ra (phép số nguyên `u32` của WGSL có quy tắc tràn xác định),
  chưa chạy (`gl0`).
- Ảnh hưởng của viền (a)/(b) và preset tới cảm nhận: cần người xem (M-V3).
- `size_of::<Effect>()` với `ColorMatrix` 80 B; RAM display list.
- Vị trí tệp `MANUAL-CHECKS.md` (C-G8).
- Chi phí ba mẫu khúc xạ; `Δmax` ở `f32` (C-R1); đường nối góc (C-R5).
- Đường thu mở rộng σ 0 (B.2): `+1` vết song tuyến suy ra từ văn bản, chưa chạy; X17 (b) kiểm.
- Mọi tên của WP-BACKDROP/WP-BLUR/WP-LAYER chưa có mã (C-K23).

## Lịch sử

| Ngày | Bản | Nội dung |
|---|---|---|
| 2026-12-20 | glassplan | Bản đầu, cùng nhánh với `changes/WP-BACKDROP.md`. Chưa chạy cargo |
| 2026-12-21 | glassplan-fix1 | Sửa theo review Codex r1: đuôi bộ lọc có thẻ loại và thứ tự (A.3.3, C.1); đường thu mở rộng σ 0 có khúc xạ (B.2); kỳ vọng X17 (a) viết sẵn và test làm tròn riêng (C-R1, B.2, C.4); kit PR-1..PR-8; một khuyến nghị Q-G3 với đồ thị cho hai phương án (A.5); bỏ đường dẫn tuyệt đối. Chưa chạy cargo |

## Phụ lục C. Tính toán (Python cục bộ, ngoài repo)

### C.1 Cỡ `ComposeParams`, `BackdropParams`, ô pass riêng (A.3.3) — glassplan-fix1, 2026-12-21

Bản đầu (`320 + 16 + 32 + 8 + 12 = 388 ⇒ 400` B) chỉ có một ô hạt, không có thẻ loại hay thứ tự: sai (review r1, CHẶN 2).
Bản sửa, luật bố trí WGSL (offset căn theo `align`, cỡ struct làm tròn lên `align` lớn nhất):

```python
def ru(a, x): return (x + a - 1)//a*a
def layout(fields):
    off = 0; maxal = 1; out = []
    for n, s, a in fields:
        off = ru(a, off); out.append((n, off)); off += s; maxal = max(maxal, a)
    return off, ru(maxal, off), out
V4=(16,16); V2=(8,8); S=(4,4)
tail = [('kinds',*V4),('seeds',*V4),('params',320,16)]
compose = tail + [('mask_rect',*V4),('mask_radii',*V4),('anchor',*V2),('c_origin',*V2),('opacity',*S),('flags',*S),('count',*S)]
raw, size, _ = layout(compose); print('ComposeParams raw', raw, 'size', size, 'stride', ru(256, size), 'U-B stride', ru(256, 656))
bp_old = [('w_rows',48,16),('tint',*V4),('fallback',*V4),('mask_rect',*V4),('mask_radii',*V4),('bhat_origin',*V2),('n_origin',*V2),('c_origin',*V2),('opacity',*S),('d',*S),('flags',*S)]
raw, size, _ = layout(bp_old); print('BackdropParams old raw', raw, 'size', size)
bp_new = bp_old + [('glass',*V4)] + tail + [('anchor',*V2),('count',*S)]
raw, size, lay = layout(bp_new); print('BackdropParams new raw', raw, 'size', size, 'stride', ru(256,size))
one = [('kinds',*V4),('seeds',*V4),('params',80,16),('anchor',*V2),('src_origin',*V2),('mask_rect',*V4),('mask_radii',*V4),('flags',*S)]
raw, size, _ = layout(one); print('single-filter pass params raw', raw, 'size', size)
```

```
ComposeParams raw 412 size 416 stride 512 U-B stride 768
BackdropParams old raw 148 size 160
BackdropParams new raw 380 size 384 stride 512
single-filter pass params raw 164 size 176
```

Cả ba ≤ `SIZE` 656 của ô U-B (WP-BACKDROP A.2), nên stride ô vẫn 768 B và byte uniform của P-K không đổi.

### C.2 `ColorMatrix`

`[f32; 20]` = 80 B; `Effect` là enum nên cỡ ≥ 80 B + thẻ (chưa đo, `gl0`).

### C.3 Vùng thu khi có khúc xạ (dùng hàm `model` của WP-BACKDROP A.1)

```python
import math
exec(open('m.py').read().split('# S-BD4')[0])   # hàm model() của WP-BACKDROP A.1
def dmax(th, ior, bevel, disp, KD=0.5, cap=64):
    if bevel <= 0: return 0
    return min(cap, (1+KD*disp)*2*th*(1-1/ior))
for disp in (0,1):
    dm = dmax(12,1.5,18,disp); px = math.ceil(dm*2)
    m0 = model((200,200,1000,800),(2560,1440),40)
    m1 = model((200,200,1000,800),(2560,1440),40,0,px)
    print('S-GL1 scale2 refraction disp',disp,'dmax dp',dm,'px',px,'bytes',m1['total'],'vs no refr',m0['total'],'A',m1['A'],m0['A'])
for disp in (0,1):
    dm=dmax(12,1.5,18,disp); px=math.ceil(dm*1)
    m=model((480,270,1440,810),(1920,1080),8,0,px); m0=model((480,270,1440,810),(1920,1080),8)
    print('R25 1080p disp',disp,'px',px,'bytes',m['total'],'vs',m0['total'],'reads',m['reads'], m0['reads'])
```

```
S-GL1 scale2 refraction disp 0 dmax dp 8.0 px 16 bytes 2065632 vs no refr 2057088 A (1184, 984) (1152, 952)
S-GL1 scale2 refraction disp 1 dmax dp 12.000000000000002 px 25 bytes 2070000 vs no refr 2057088 A (1200, 1000) (1152, 952)
R25 1080p disp 0 px 8 bytes 7630848 vs 7412736 reads 91342080 87797760
R25 1080p disp 1 px 13 bytes 7768064 vs 7412736 reads 93571840 87797760
```

Đọc: dòng 2 cho lề 25 px thay 24 vì `1,5 × 8` trong `f64` là `12,000000000000002` (C-R1). R25: phần tử 960 × 540 giữa
màn hình 1080p, σ 8 px (`d = 1`).

### C.4 Bảng X17 (a) và các biến thể làm tròn (B.2, C-R1, PR-1..PR-4) — glassplan-fix1, 2026-12-21

```python
import math, struct
def f32(x): return struct.unpack('f', struct.pack('f', x))[0]
K=0.5
def dmax64(th, ior, bevel, disp, cap=64.0):
    if bevel <= 0: return 0.0
    return min(cap, (1+K*disp)*2*th*(1-1/ior))
def dmax32(th, ior, bevel, disp, cap=64.0):
    if bevel <= 0: return 0.0
    t = f32(f32(1)+f32(K*disp)); t = f32(t*2); t = f32(t*th); inv=f32(1/f32(ior)); u=f32(1-inv)
    return min(cap, f32(t*u))
cases = [('1',12,1.5,18,0,2),('2',12,1.5,18,1,2),('3',12,1.5,18,0.5,2),('4',60,2,18,1,1),('5',100,3,18,0,1),('6',12,1.5,0,1,2),('7',10,1.33,18,0,1.5)]
for n,th,ior,bv,disp,sc in cases:
    d=dmax64(th,ior,bv,disp); c=d*sc
    print('X17', n, 'dmax', repr(d), 'c', repr(c), 'ceil', math.ceil(c), 'floor', math.floor(c), 'round', round(c), 'ceil-1e-6', math.ceil(c-1e-6), 'f32', repr(f32(dmax32(th,ior,bv,disp)*sc)), math.ceil(f32(dmax32(th,ior,bv,disp)*sc)))
```

```
X17 1 dmax 8.0 c 16.0 ceil 16 floor 16 round 16 ceil-1e-6 16 f32 15.999999046325684 16
X17 2 dmax 12.000000000000002 c 24.000000000000004 ceil 25 floor 24 round 24 ceil-1e-6 24 f32 23.999998092651367 24
X17 3 dmax 10.000000000000002 c 20.000000000000004 ceil 21 floor 20 round 20 ceil-1e-6 20 f32 19.999998092651367 20
X17 4 dmax 64.0 c 64.0 ceil 64 floor 64 round 64 ceil-1e-6 64 f32 64.0 64
X17 5 dmax 64.0 c 64.0 ceil 64 floor 64 round 64 ceil-1e-6 64 f32 64.0 64
X17 6 dmax 0.0 c 0.0 ceil 0 floor 0 round 0 ceil-1e-6 0 f32 0.0 0
X17 7 dmax 4.962406015037595 c 7.443609022556393 ceil 8 floor 7 round 7 ceil-1e-6 8 f32 7.443609237670898 8
```

Ca (8) là ca (1) với σ_b = 0: `m_Δ = 16 + 1 = 17` (B.2). Cột `f32` cho thấy PR-4 bị ca (2), (3) bắt (24, 20 thay 25, 21).
