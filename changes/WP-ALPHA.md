# WP-ALPHA: hợp đồng premultiplied tuyến tính

ADR 0015 QĐ-8 (mục "Bên trong engine", "Tại biên", "Thứ tự", "Golden"), mục 1.3 (lỗi nhân alpha hai lần), mục 7
hàng T-α; kế hoạch `ENGINE-FX-PLAN.md` mục 4.0 hàng WP-ALPHA. Đi sau T-α (#103), trước mọi shader mới (gradient,
shadow, ảnh). Mốc: `origin/main` `4254b50`. Không đổi API công khai, không đổi `Cargo.toml`/`Cargo.lock`/`deny.toml`/
`.github`, không thêm dòng `GPU_TESTS` (test GPU mới nằm trong `alpha_pixels.rs`, đã có trong `GPU_TESTS`).

## 1. Phạm vi

| Chỗ | Trước | Sau |
|---|---|---|
| `gpu/rect.wgsl` | `vec4(color.rgb, color.a·cover)` thẳng | `a = color.a·cover`, `vec4(color.rgb·a, a)` |
| `gpu/text.wgsl` (glyph mặt nạ) | `vec4(C, opacity·cov)` thẳng | `vec4(C·cov·opacity, cov·opacity)` |
| `gpu/text_color.wgsl` (glyph màu) | bỏ nhân `rgb / max(a, 1/255)` → giải mã → `vec4(lin, a·opacity)` thẳng | `a = 0` ⇒ `vec4(0)`; bỏ nhân `min(rgb / a, 1)` (sRGB mã hoá) → giải mã sRGB → nhân `a·opacity` tuyến tính |
| `gpu/blit.wgsl` (ghép viewport) | `texel · tint`, trộn thẳng (nhân alpha lần hai) | `texel · vec4(tint.rgb·tint.a, tint.a)`, trộn premultiplied: hết `a²` |
| `gpu/pipeline.rs` | `ALPHA_BLENDING` cho mọi pipeline | một hằng `BLEND = PREMULTIPLIED_ALPHA_BLENDING` cho mọi pipeline |
| `gpu/instance.rs` `clear_value` | RGB tuyến tính thẳng | RGB tuyến tính · alpha |
| `offscreen.rs` đọc về | chép nguyên byte (thực ra đã nhân alpha, trái lời hứa "alpha thẳng") | đổi trên CPU: giải mã sRGB → chia alpha → mã hoá sRGB; `α = 0` ⇒ RGB = 0 |
| `gpu/draw.rs` | tint `(1,1,1,1)` viết thẳng trong mảng | hằng `BLIT_TINT`; móc chỉ-test `set_test_blit_tint` (`#[cfg(test)]`, theo luồng) |
| `gpu/surface.rs` alpha mode (vòng Codex r1) | mode ĐẦU TIÊN của capabilities, rỗng thì `Auto` | hàm thuần `choose_alpha_mode`: `Opaque` > `PreMultiplied` > `PostMultiplied` > `Inherit`, rỗng thì `Auto` |
| `gpu/unpremultiply.rs` + `.wgsl` (mới, vòng Codex r1) | không có | chỉ bề mặt `PostMultiplied`: vẽ vào đích trung gian cỡ bề mặt (cùng định dạng), pass cuối chia RGB cho alpha trong tuyến tính, `α = 0` ⇒ 0 |

Đường headless dùng chính `OffscreenRenderer` (`render_attempt` → `read_back`), nên đi qua cùng biên. Đường cửa
sổ dùng cùng `Gpu::draw` và cùng pipeline: ghi premultiplied tuyến tính lên surface, trừ bề mặt `PostMultiplied`
(qua pass chia alpha, mục 3).

## 2. Quyết định

1. **Hình: trộn viền/nền thẳng rồi mới nhân.** `color = mix(border, fill, inner_cover)` giữ như cũ (alpha thẳng),
   rồi `vec4(color.rgb·a, a)` đúng công thức QĐ-8. Nhờ vậy vẽ trực tiếp lên nền BẤT KỲ cho đúng `Cs·a + Cd·(1 − a)`
   như trước (cùng phép tính, chỉ đổi chỗ nhân), nên golden nền đục không đổi. Trộn viền/nền ở dạng premultiplied
   sẽ khác ở dải khử răng cưa giữa viền và nền khi hai alpha khác nhau; không đổi trong WP này (ngoài phạm vi QĐ-8).
2. **Glyph màu chặn `α = 0` và kẹp `rgb / a ≤ 1`.** `0/0` là NaN và `NaN·0` vẫn NaN, nên texel trong suốt trả
   `vec4(0)` trước khi chia. Atlas premultiplied hợp lệ có `rgb ≤ a` (bộ rasterize làm tròn
   `(c·a + 127)/255 ≤ a`), nên phép kẹp không đổi giá trị hợp lệ và giữ đầu ra là màu premultiplied hợp lệ.
3. **Nghĩa của tint blit.** Tint là màu alpha thẳng; đổi sang premultiplied `(tint.rgb·tint.a, tint.a)` rồi nhân
   cả RGBA của texel. Với `(1, 1, 1, t)` đây đúng là "nhân CẢ RGBA với opacity" của QĐ-8. Chưa có API đặt tint/
   opacity (hằng `(1,1,1,1)`), nên nghĩa với tint có màu chưa ai dùng; ghi lại để WP opacity sau này không đoán.
4. **Biên đọc về.** Định nghĩa một kênh (`straight_channel`): `α = 0` ⇒ 0, `α = 255` ⇒ giữ byte (đồng nhất),
   còn lại `enc(min(lin(c)/a, 1))`. Thực thi bằng bảng 64 KiB cho mọi `(alpha, mã)`, dựng một lần trong tiến
   trình khi lần đầu cần (mục 6), nên mỗi pixel là ba lần tra, không có phép tính số thực.
5. **Nền xoá đục thì bỏ hẳn lượt đổi.** Mọi pipeline trộn `A = As + Ad·(1 − As)`; với `Ad = 1` kết quả là 1, nên
   ảnh có nền xoá `α = 1` chỉ có pixel `α = 255` và phép đổi là đồng nhất. `read_back` bỏ lượt duyệt CPU khi
   `clear.a >= 1` (bản debug `debug_assert!` mọi pixel đục, nên mọi test GPU nền đục kiểm bất biến này). Không có
   bước này, lượt duyệt 4 Mpx làm khung chậm thấy rõ (mục 6, lần đo 1).
6. **Không thêm pass GPU, không thêm băng thông GPU, trừ đúng pass QĐ-8 mô tả cho bề mặt `PostMultiplied`.** Shader
   chỉ thêm vài phép nhân; blend state cùng chi phí; phần biên offscreen chạy trên CPU sau khi đọc về (offscreen
   vốn đã chép cả ảnh về). Bề mặt `PostMultiplied` (chỉ khi capabilities không có `Opaque` lẫn `PreMultiplied`)
   tốn thêm một pass toàn khung và một texture cỡ bề mặt (tính vào ước tính byte surface); mode khác không đổi.
7. **Móc tint chỉ-test** thay vì API: QĐ-8 đòi đo tint `< 1` (T-α ca 4) nhưng chưa có cấu hình hợp lệ nào đặt
   được; móc là `thread_local` `#[cfg(test)]`, bản phát hành dùng hằng `BLIT_TINT`.

## 3. Surface: alpha mode làm trong WP này (vòng Codex r1), định dạng để T-surface

**Lịch sử.** Bản đầu để cả phần surface cho T-surface (ADR 0015 mục 7). Codex `wp-alpha-r1` chặn: WP-ALPHA đổi
hợp đồng màu (màu xoá nay luôn ghi `r·a, g·a, b·a`) mà surface vẫn lấy alpha mode đầu tiên, nên nếu capabilities
trả `PostMultiplied` đầu tiên thì bề mặt nhận premultiplied (nền đỏ alpha 0,5 ghi RGB tuyến tính 0,5 thay vì RGB
thẳng 1). Kiểm mã: đúng (`gpu/surface.rs` cũ `alpha_modes.first()`).

**Quyết định: phương án A** (làm trọn phần alpha mode), không phải B (bỏ qua `PostMultiplied`). Lý do:

- Vừa ngân sách: ≈ 220 dòng mã sản phẩm kể cả chú thích (177 không tính chú thích/dòng trống): hàm chọn ~10,
  shader 25, module pass + đích trung gian ~145 (một nửa là mô tả pipeline wgpu), `Renderer` ~40.
- Không thêm pass ngoài mô tả ADR: pass duy nhất là "pass cuối chia RGB cho alpha" của QĐ-8, chỉ chạy với bề mặt
  `PostMultiplied`. `Opaque`/`PreMultiplied`/`Inherit` vẽ thẳng lên bề mặt như trước (không đổi chi phí, không
  đổi đường đọc về).
- B làm cửa sổ chỉ có `PostMultiplied` (cộng hay không cộng `Inherit`) rơi về `Inherit` hay `Auto`, tức một hành vi
  ADR không mô tả, chỉ để tránh một pass ADR đã duyệt; A không có hệ quả đó.

Cách làm:

- `choose_alpha_mode` (hàm thuần trên `&[CompositeAlphaMode]`): `Opaque` > `PreMultiplied` > `PostMultiplied` >
  `Inherit`, rỗng thì `Auto`, không phụ thuộc thứ tự capabilities liệt kê. `needs_unpremultiply`: chỉ
  `PostMultiplied`.
- `PostMultipliedOutput`: đích trung gian cỡ texture bề mặt, CÙNG định dạng bề mặt (mọi pipeline đã dựng cho định
  dạng đó), tạo lười, tạo lại khi đổi cỡ, nằm trong error scope của khung; tính thêm một ảnh vào
  `surface_bytes_estimate`. Pass cuối: tam giác phủ khung, `textureLoad` 1:1 (định dạng *Srgb giải mã), `α = 0` ⇒
  `(0, 0, 0, 0)`, còn lại `vec4(min(rgb / a, 1), a)`, ghi không trộn; phần cứng mã hoá sRGB khi ghi, tức SAU phép
  chia. Đếm vào `FrameStats::passes` (tài liệu của trường ghi thêm pass này) và đo GPU qua cùng vòng timestamp
  của profiler như mọi pass (`next_timed_pass`/`pass_timestamps`).
- `Inherit`: coi như `Opaque` (vẽ thẳng), như ADR; chưa kiểm trên nền tảng nào.

**Còn lại cho T-surface (ADR 0015 QĐ-8 "Surface — định dạng", mục 7 hàng T-surface), KHÔNG làm ở đây:**

- chọn định dạng surface và `view_formats` (biến thể sRGB); surface không phải sRGB vẫn ghi giá trị tuyến tính
  không mã hoá như trước (lỗi có sẵn, không do WP này). Với bề mặt `PostMultiplied` không phải sRGB, phép chia vẫn
  đúng trên giá trị tuyến tính nhưng không được mã hoá, như đường vẽ thẳng;
- pass mã hoá cuối cho định dạng không có biến thể sRGB;
- quy tắc 3 của "Surface — định dạng" (target trung gian luôn sRGB 8 bit): đích trung gian ở đây dùng định dạng bề
  mặt vì pipeline dựng cho định dạng đó; với bề mặt sRGB 8 bit (trường hợp thường) hai cách trùng nhau.

Hệ quả trên cửa sổ (suy từ mã, CHƯA kiểm trên cửa sổ thật): nội dung đục không đổi; màu xoá `α < 1` nay được nhân
alpha, nên với `Opaque`/`Inherit` trông như đã ghép lên nền đen (đúng mô tả `Opaque` của QĐ-8); với `PreMultiplied`
là giá trị premultiplied hợp lệ; với `PostMultiplied` là alpha thẳng sau pass chia. Trên nền tảng có `Opaque`
(phần lớn) mode chọn là `Opaque` dù capabilities liệt kê theo thứ tự nào.

## 4. Test → yêu cầu

GPU (lavapipe/llvmpipe trên home1) trong `tests/alpha_pixels.rs` trừ khi ghi khác; "trong crate" là
`src/offscreen.rs` / `src/gpu/instance.rs` `mod tests` (chạy trong `cargo test --workspace`).

| Yêu cầu (QĐ-8) | Test | Đo được (home1, `MEASURED`) |
|---|---|---|
| Hình premultiplied | `case1` (đối chứng trực tiếp), `stacked_*` (nền đục) | `case1 direct` lệch 0,32 mã |
| Glyph mặt nạ `C·cov·opacity` | `case3_mask_glyph_direct_and_in_viewport` | viewport lệch 0,98 (trước WP: 45,9) |
| Glyph màu: bỏ nhân → giải mã → nhân tuyến tính | `case3_color_glyph_direct_and_in_viewport`, `translucent_colour_glyph_is_premultiplied_in_linear_space` (atlas `α = 128`, sbix) | trực tiếp/viewport/đọc về khớp ≤ 0,4 mã; đọc về `(255, 0, 0, 128)` và `(255, 0, 0, 64)` |
| Giá trị xoá nhân alpha | trong crate `clear_value_is_premultiplied_linear`; `case2` probe A; `case5`; `stacked_*` cấu hình "half alpha clear" | khớp mô hình ≤ 1,6 mã |
| Blit premultiplied, hết `a²` | `case1` viewport, `case2` probe B, `case3` viewport, `stacked_*` viewport | `case1` 0,70 (trước WP: 45,4); `case2 B` 0,13 (trước WP: 22,1) |
| Tint blit nhân cả RGBA | trong crate `blit_tint_below_one_scales_premultiplied_rgba` (`t` ∈ {1; 0,5; 0}, qua móc chỉ-test); `case4_blit_tint_is_identity` (tint đơn vị qua API công khai) | xanh |
| Biên `Image` alpha thẳng | `case6_half_alpha_readback`; trong crate `readback_matches_the_reference_model_for_every_code_and_alpha` (65 024 cặp), `readback_round_trips_straight_colours_within_the_quantisation_bound`, `readback_hand_computed_values`, `readback_opaque_is_unchanged` | `case6` lệch 1,0 (trước WP: 61,2) |
| `α = 0` ⇒ RGB = 0, MỌI đường đọc về | `zero_alpha_is_zero_rgb_on_every_readback_path` (offscreen: xoá, hình, nền viewport, glyph mặt nạ, glyph màu; headless `HeadlessRunner`), `case5`, trong crate `readback_alpha_zero_gives_zero_rgb`; `assert_zero_alpha_has_zero_rgb` chạy trên mọi ảnh nền không đục của các test mới | mọi pixel `(0,0,0,0)` |
| Chia 0 không NaN | CPU: `readback_hand_computed_values` (`(255, α 1)` ⇒ 255, `(1, α 1)` ⇒ 79), nhánh `α = 0`, quét mọi `α` 1..254. GPU: `colour_glyph_transparent_texels_leave_the_background_untouched` (emoji CBDT, texel trong suốt quanh mặt tròn) | xanh; xem đột biến M12 |
| Nhiều lớp chồng = `over` tuyến tính tính tay | `stacked_translucent_layers_match_linear_premultiplied_over`: mô hình CPU độc lập (`Px`, `over`, `straight`, lượng tử hoá 8 bit sau mỗi lần ghi), 6 điểm × 4 cấu hình (nền trong suốt, nền xoá `α = 0,5`, nền đục, viewport trên nền đục) | lệch tối đa 1,65 mã (ngưỡng `1 + 1/a`), alpha lệch 0 |
| Alpha mode surface theo thứ tự QĐ-8 | trong crate `alpha_mode_follows_the_contract_priority_for_every_capability_set`: 16 tập con của 4 mode (kể cả rỗng ⇒ `Auto`), mỗi tập xuôi và ngược, cột kỳ vọng viết tay | đỏ trên mã cũ (`[PreMultiplied, Opaque]` chọn `PreMultiplied`), xanh sau sửa |
| `PostMultiplied`: chia alpha trong tuyến tính trước mã hoá, `α = 0` ⇒ 0 | trong crate (GPU llvmpipe) `post_multiplied_pass_divides_alpha_in_linear_space`: đích trung gian `Rgba8UnormSrgb` chứa MỌI `(mã, α)` (kể cả `α = 0` với RGB ≠ 0), pass chép lên đích `Rgba8UnormSrgb` đại diện bề mặt `PostMultiplied`, so mô hình f64 độc lập từng pixel | `α = 0`: mọi pixel `(0,0,0,0)`; alpha khớp đúng; RGB trong dải mô hình (đầu vào ±0,5 mã, ±1 mã đầu ra): 33 180/195 840 kênh khác mô hình làm tròn, lệch tối đa 2,70 mã (ở α nhỏ). Đỏ khi shader chưa chia (`[1,1,1,0]` ở `α = 0`) |
| Golden nền đục giữ ≤ 3/255 | `tests/offscreen.rs`, `tests/text_color.rs`, `tests/text_rtl_golden.rs` | mục 5 |

Ngưỡng: mỗi test ghi phép cộng lượng tử hoá của nó trong chú thích; probe phân biệt hai hợp đồng tự kiểm khoảng cách
≥ 15 mã. Giá trị tính tay (mã thực) ghi trong chú thích từng ca; test tự tính lại từ công thức.

T-α: 7 test cũ chuyển sang kỳ vọng mới (bỏ `Contract`/`ACTIVE`; `Expect { want, before }`, `want` là QĐ-8,
`before` là hành vi trước WP-ALPHA, chỉ để in và kiểm khoảng cách). `case4_blit_tint_is_identity_today` đổi tên
thành `case4_blit_tint_is_identity`. Ca 4 với tint `< 1` **không cấu hình được qua API công khai** (tint là hằng,
chưa có API opacity); đo trong crate qua móc chỉ-test như trên.

### Đột biến (12, chạy trên home1, mỗi đột biến: `alpha_pixels` + test trong crate)

| # | Đột biến | Kết quả | Test bắt |
|---|---|---|---|
| M1 | blit nhân alpha lần nữa (`a²`) | BẮT | case1, case2, case3 ×2, stacked, translucent glyph, tint |
| M2 | mọi pipeline trộn `ALPHA_BLENDING` (nhân hai lần) | BẮT | case1, 2, 3 ×2, 6, stacked, translucent glyph, tint |
| M3 | glyph mặt nạ không nhân premultiplied | BẮT | case3 mask |
| M4 | glyph màu không nhân premultiplied | BẮT | case3 color, translucent glyph |
| M5 | glyph màu chia alpha sai không gian (giải mã trước rồi chia) | BẮT | translucent glyph |
| M6 | biên đọc về chia alpha trong không gian mã sRGB | BẮT | case6, stacked, 3 test readback trong crate |
| M7 | biên quên `α = 0` ⇒ RGB = 0 | BẮT | `readback_alpha_zero_gives_zero_rgb` (GPU đã cho RGB 0 nhờ giá trị xoá nhân alpha, nên test GPU không thấy: hai lớp phòng thủ) |
| M8 | giá trị xoá không nhân alpha | BẮT | case5, stacked, `clear_value_is_premultiplied_linear` |
| M9 | shader hình mã hoá sRGB thêm một lần | BẮT | case1, case4, case6, stacked, tint |
| M10 | biên đọc về mã hoá sRGB hai lần | BẮT | case6, stacked, 3 test readback trong crate |
| M11 | blit bỏ qua tint | BẮT | `blit_tint_below_one_scales_premultiplied_rgba` |
| M12 | glyph màu bỏ phép chặn `α = 0` | **SỐNG** | không test nào đỏ |
| M12b (thăm dò, r1) | glyph màu bỏ CẢ phép chặn lẫn `min` (chia thẳng) | **SỐNG** | `colour_glyph_transparent_texels_leave_the_background_untouched` vẫn xanh |
| M13 (r1) | pass `PostMultiplied` bỏ phép chặn `α = 0` | BẮT | `post_multiplied_pass_divides_alpha_in_linear_space`: texel `(0,0,0,0)` ra `[255,255,255,0]` |

M12 (giải thích lại ở vòng r1, có bằng chứng):

- M13 cho thấy trực tiếp: trên llvmpipe, texel `(0,0,0,0)` qua `min(0/0, 1)` ra 1 (pass không trộn ghi
  `[255,255,255,0]`). Trong shader glyph màu, giá trị đó còn bị nhân `a·opacity = 0` nên ra 0: vì vậy M12 sống.
  Ở pass `PostMultiplied` không có phép nhân alpha sau đó, nên cùng phép chặn là cần, và test bắt (M13).
- Texel `α = 0` mà RGB ≠ 0 KHÔNG dựng được qua đường công khai: bitmap màu (CBDT, sbix) được nhân alpha trên CPU
  (`text/raster.rs`: `(c·0 + 127)/255 = 0`), COLR v0 do swash trả đã nhân alpha, phần atlas chưa ghi là 0. Kể cả
  dựng được (vd. atlas giả trong crate) cũng không giết M12: `rgb/0 = +∞`, `min(+∞, 1) = 1`, nhân 0 ra 0. Ca duy
  nhất phép chặn có tác dụng là `0/0`, mà ca này đã có trong test (góc trong suốt của emoji). Không thêm test.
- M12b (bỏ cả `min`) cũng sống: NaN không tới đích dưới dạng chấm đen trên llvmpipe. Nguyên nhân (llvmpipe đổi
  NaN trước khi trộn, hay trình biên dịch gập `x·0`) chưa xác định; không đo thêm.
- Vì sao phép chặn vẫn cần: WGSL cho phép bản cài đặt coi như không có NaN/vô cực lúc chạy, nên kết quả của `0/0`
  rồi `min` không được bảo đảm trên adapter khác; phép chặn làm đầu ra xác định. Không chứng minh được là dư thừa
  trên mọi adapter, chỉ dư thừa trên llvmpipe. Giữ; bỏ hay không là việc PM quyết.

Lần đột biến đầu chạy trên mã trước khi biên đổi sang bảng (mục 6); M6, M7, M10 (phần CPU) chạy lại trên mã cuối,
xem mục 7. M12b và M13 chạy ở vòng r1 (mục 7).

## 5. Golden

**Không golden nào đổi, không golden nào cần xin chủ dự án.** Không có golden viewport bán trong suốt trong repo
(`viewport_1x.png` có nền viewport đục), nên thư mục `pm/macon-engine/results/wp-alpha-golden/` chỉ có ghi chú,
không có cặp ảnh cũ/mới. Sai lệch tối đa so với golden, `main` `4254b50` và nhánh này đo cùng phiên trên home1
(`--nocapture`, adapter "software" và "default" đều là llvmpipe trên home1):

| Golden | `main` | WP-ALPHA |
|---|---|---|
| `shapes_1x`, `shapes_1_25x`, `shapes_1_5x` | 1/255 | 1/255 |
| `text_1x`, `text_1_5x`, `text_2x` (và NFD) | 1/255 | 1/255 |
| `viewport_1x` | 0/255 | 0/255 |
| `emoji_1x`, `emoji_2x` | 1/255 | 1/255 |
| `rtl_arabic_100/125/150` | 1/255 | 1/255 |
| `rtl_arabic_200` | 2/255 | 2/255 |
| `rtl_hebrew_100/125/150/200` | 1/255 | 1/255 |

Golden CPU (`tests/golden/cpu`, gradient/path) không đi qua GPU, không liên quan.

## 6. Số đo hiệu năng

Cảnh chuẩn có sẵn: `examples/benchmark.rs` (200 hình bo góc có viền, 50 dòng chữ, viewport 100 hình; nền đục),
"vẽ offscreen + đọc về CPU", p50 của 200 mẫu, bản `--release`. Máy: home1 (dùng chung), adapter llvmpipe (LLVM
15.0.7) cho cả "GPU mặc định" lẫn "phần mềm". Cùng một phiên `remote-check.sh`, `main` `4254b50` và nhánh xen kẽ.

**Lần 1** (mã có biên đổi từng pixel, thứ tự base, alpha ×3): nhánh chậm hơn +6% đến +27%, tăng theo số pixel
(+3,9 ms ở 4,1 Mpx). Không chấp nhận: lượt duyệt CPU qua mọi pixel (dù đục) là nguyên nhân chính; thứ tự cố định
cũng có thể thiên lệch. Sửa: quyết định 5 (bỏ lượt đổi khi nền xoá đục) và 4 (bảng).

**Lần 2** (mã cuối trừ bảng, thứ tự ABBA: base, alpha, alpha, base, base, alpha), median p50 của 3 lần (ms):

| Adapter | Scale | `main` (3 lần) | WP-ALPHA (3 lần) | median `main` | median WP-ALPHA | Δ |
|---|---|---|---|---|---|---|
| mặc định | 100% | 7.556, 7.228, 5.922 | 6.169, 6.232, 7.055 | 7.228 | 6.232 | −13,8% |
| mặc định | 125% | 9.563, 8.561, 7.093 | 7.059, 7.947, 8.624 | 8.561 | 7.947 | −7,2% |
| mặc định | 150% | 11.622, 11.313, 8.939 | 9.379, 10.024, 10.723 | 11.313 | 10.024 | −11,4% |
| mặc định | 200% | 16.190, 15.760, 14.169 | 13.953, 14.574, 14.551 | 15.760 | 14.551 | −7,7% |
| phần mềm | 100% | 7.698, 8.550, 6.160 | 7.037, 6.644, 6.007 | 7.698 | 6.644 | −13,7% |
| phần mềm | 125% | 9.215, 10.388, 7.758 | 7.769, 8.901, 11.299 | 9.215 | 8.901 | −3,4% |
| phần mềm | 150% | 11.827, 12.712, 10.222 | 10.085, 10.702, 20.023 | 11.827 | 10.702 | −9,5% |
| phần mềm | 200% | 16.090, 15.646, 14.681 | 14.954, 14.925, 19.128 | 15.646 | 14.954 | −4,4% |

Đọc: không thấy chậm hơn `main`. Nhánh "nhanh hơn" 3-14% là nhiễu, không phải cải thiện: cùng một bản `main` dao
động 5,9-7,6 ms ở 100% giữa ba lần trong cùng phiên; home1 dùng chung và llvmpipe chạy trên CPU. Bảng 64 KiB không
có trong lần 2 nhưng không chạy với nền đục (quyết định 5), nên không đổi kết luận này.

**Biên với nền xoá không đục** (cảnh chuẩn không có): test đo `readback_conversion_cost` (`#[ignore]`, bản
release, home1), ảnh 2560x1600 = 4,1 Mpx mà MỌI pixel bán trong suốt (trường hợp xấu nhất; ảnh thật phần lớn là
`α = 0` hoặc 255 nhưng bảng tốn như nhau): dựng bảng 4,185 ms (một lần trong tiến trình); đổi ảnh p50 10,298 ms,
min 9,630 ms (2,51 ns/pixel). Ước lượng cách tính từng pixel bằng `powf` (bản đầu, commit `80a07ed`): dựng bảng là
65 536 lần gọi đúng hàm đó trong 4,185 ms, tức ≈ 64 ns mỗi kênh, ≈ 190 ns mỗi pixel, ≈ 0,8 s cho 4,1 Mpx; bảng
nhanh hơn khoảng 75 lần. **Chi phí còn lại ghi rõ, không nới im lặng:** ảnh offscreen/headless có nền xoá `α < 1`
tốn thêm ≈ 2,5 ns/pixel trên CPU (≈ 10 ms ở 4,1 Mpx trên home1) so với `main`, vì `main` trả nguyên byte (sai hợp
đồng). Đây là phép đổi ở biên mà QĐ-8 đặt trên CPU; làm trên GPU sẽ thêm một pass, trái ngân sách của WP. Ảnh nền
xoá đục (cảnh chuẩn, golden, phần lớn ảnh chụp) không tốn gì (quyết định 5).

## 7. Lệnh đã chạy (home1 qua `pm/tools/remote-check.sh`) và kết quả

Đầu nhánh `a87c114` (mã) — mọi lệnh cargo chạy trên home1, không chạy cargo cục bộ ngoài `cargo fmt --all`.

1. **Gate của WP** (không lọc bằng grep):
   `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings"
   cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --skip
   fixed_scene_stats_are_pinned && python3 tools/check_boundaries.py`
   → `REMOTE_EXIT=0`; 37 dòng `test result: ok`, tổng 890 qua, 0 lỗi, 17 bỏ qua (`#[ignore]`, gồm
   `readback_conversion_cost`); lib 563 qua; không có `SKIPPED`; "Ranh giới kiến trúc: OK".
2. **Lệnh kiểm sau sửa** (quy tắc 4 của PM):
   `cargo fmt --check && cargo clippy ... -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc ... && cargo test
   --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" && python3
   tools/check_boundaries.py` → fmt, clippy, doc xanh; mọi `test result` ok TRỪ `resource_snapshot`
   `fixed_scene_stats_are_pinned` (`glyph_cache_entries` khác 10, dòng 88): lỗi có sẵn trên Linux ghi ở
   `changes/E-D1.md` (cả trên `main`, phụ thuộc font hệ thống); gate của WP bỏ qua đúng test này; WP không đổi
   `text/` hay cache glyph. Lưu ý: lệnh có `| grep` nên mã thoát của cả chuỗi là của grep (0), không phản ánh test
   lỗi; đọc theo dòng `FAILED`. Ranh giới OK.
3. **Lần chạy phát triển** (`alpha_pixels` `--nocapture`, test trong crate, `tests/offscreen.rs`, `text_color`,
   `text_rtl_golden`, `viewport_text`): xanh; dòng `MEASURED` trích ở mục 4.
4. **Đột biến**: bộ công cụ ngoài repo (`pm/macon-engine/results/wp-alpha-mut/`: `mutate.py` thay chuỗi,
   `run.sh`), chép tạm vào worktree cho một lần `remote-check.sh` rồi xoá. Lần 1 trên `1295d7d` (12 đột biến);
   lần 2 trên mã cuối cho M6, M7, M10 (phần biên CPU đã đổi sang bảng): cả ba BẮT. Đột biến shader (M1-M5, M8,
   M9, M11, M12) không bị hai commit sau đụng tới.
5. **Hiệu năng**: `examples/benchmark.rs` của `main` (bản `git archive 4254b50`, chép tạm vào worktree cho phiên
   đo) và của nhánh, cùng một phiên, xen kẽ (mục 6); `readback_conversion_cost` bản release.
6. **Golden trước/sau**: `tests/offscreen.rs`, `text_color.rs`, `text_rtl_golden.rs` `--nocapture` trên `main` và
   nhánh cùng phiên (mục 5).

Cục bộ: `python tools/generate_codemap.py --check` khớp; `python tools/check_user_docs.py` OK.

**Vòng Codex r1** (sau `git merge origin/main`: đã mới nhất), home1 qua `remote-check.sh`:

1. **Đỏ trước khi sửa** (mã chọn mode cũ giữ "mode đầu tiên", shader pass trả nguyên texel, ngưỡng khứ hồi
   tạm KHÔNG làm tròn lên): `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- alpha_mode_follows
   post_multiplied_pass readback_round_trips` → 3 FAILED, `REMOTE_EXIT=101`: `tập 3 ngược: [PreMultiplied,
   Opaque]` (được `PreMultiplied`); `mã 1, α 0: được [1, 1, 1, 0]`; `C 6, α 22: byte lưu 1, đọc về 12, ngưỡng
   5.79`. Cùng lần đó thăm dò M12b (`--test alpha_pixels -- colour_glyph_transparent_texels`): xanh.
2. **Lần gate đầu sau sửa**: test pass đỏ ở `(3, α 1)` (llvmpipe 134, mô hình 132,4) với dung sai cố định 1 mã;
   dung sai đổi thành dải mô hình (mục 4), không đổi shader.
3. **Gate** `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings &&
   RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test
   --workspace --locked --no-fail-fast ; python3 tools/check_boundaries.py` (không skip): fmt, clippy, doc xanh;
   37 dòng `test result`, 899 qua, 1 lỗi, 18 bỏ qua (`#[ignore]`), không có `SKIPPED` (lần chạy cuối, sau khi nối
   timestamp profiler vào pass); lỗi duy nhất là
   `resource_snapshot` `fixed_scene_stats_are_pinned` (dòng 88, 9 ≠ 10): issue #113, bản sửa ở nhánh khác, chỉ ghi,
   không sửa ở đây. Không `--no-fail-fast` thì cargo dừng ở binary đó và bỏ các test sau (lần chạy đầu bị vậy),
   nên chạy lại với cờ này. "Ranh giới kiến trúc: OK".
4. **M13** (bỏ phép chặn `α = 0` của pass): BẮT, xem mục 4. Tệp đột biến hoàn nguyên ngay sau lần chạy.

Cục bộ: `python tools/generate_codemap.py` rồi `--check` khớp; `python tools/check_user_docs.py` OK. Golden: không
đổi (pass chỉ chạy với bề mặt `PostMultiplied`; offscreen, headless và test golden không qua đường này).

## 8. Điều chưa kiểm

- Chỉ chạy trên llvmpipe (home1). Chưa chạy trên GPU thật (RTX 5060), WARP, Metal. Golden "default" trên home1
  cũng là llvmpipe.
- Đường cửa sổ/surface: chưa mở cửa sổ thật (không được mở trên máy chủ dự án). Hàm chọn mode và pass chia alpha
  có test (CPU; GPU offscreen với đích đại diện); phần nối trong `Renderer` (đích trung gian, đổi cỡ, error scope,
  ước tính byte) chưa chạy trên bề mặt `PostMultiplied` thật nào. Không biết nền tảng nào trong phạm vi hỗ trợ chỉ
  báo `PostMultiplied` (không có `Opaque`/`PreMultiplied`); hành vi màu xoá `α < 1` trên cửa sổ là suy từ mã.
- Chi phí pass `PostMultiplied` chưa đo (chỉ chạy trên bề mặt đó; offscreen không có đường này).
- Tint `< 1` qua API công khai: không có API. Chỉ đo qua móc chỉ-test.
- Phép chặn `α = 0` của shader glyph màu: M12 sống; giải thích ở mục 4 (llvmpipe cho `min(0/0, 1) = 1`, rồi nhân
  alpha 0). Chưa chạy trên adapter nào mà `0/0` lọt NaN tới đích.
- Bất biến "nền xoá đục ⇒ mọi pixel đục" (quyết định 5) kiểm bằng `debug_assert!` trên llvmpipe; adapter trộn ở độ
  chính xác thấp (vd. 8 bit cố định) chưa kiểm. Nếu một pixel ra 254, ảnh trả byte đã nhân với sai khác < 0,5%.
- Atlas glyph màu lấy mẫu gần nhất; lọc tuyến tính (nội suy premultiplied) chưa có test.
- Các commit trung gian không được build riêng; chỉ đầu nhánh qua gate.
- Hiệu năng chỉ đo trên llvmpipe/CPU dùng chung; chưa đo trên RTX 5060. Cảnh chuẩn có nền đục, nên đường đổi trên
  CPU chỉ được đo bằng test riêng (mục 7).
