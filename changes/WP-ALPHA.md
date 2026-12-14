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
| Vòng đời + byte đích trung gian (vòng Codex r2) | ước tính +1 ảnh theo cỡ MỚI ngay lúc cấu hình; texture cũ giữ tới khung sau; tạo mới TRƯỚC khi thả cũ; không kiểm trần | sổ riêng `Accounting::staging_bytes` = byte THỰC đang giữ; đổi cỡ thả ngay; thả cũ → kiểm trần cứng → tạo (mục 3.1) |
| `offscreen.rs` rustdoc `Image` (vòng Codex r2) | "pixel alpha 0 luôn có RGB 0" | bảo đảm chỉ cho ảnh renderer/headless trả về (trường công khai) |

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
   tốn thêm một pass toàn khung và một texture cỡ bề mặt (byte thực vào sổ khi đang giữ, mục 3.1); mode khác
   không đổi (0 byte).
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
  dạng đó), tạo lười, thả khi đổi cỡ, nằm trong error scope của khung; byte thực của nó vào sổ riêng
  `staging_bytes` (vòng đời ở mục 3.1). Pass cuối: tam giác phủ khung, `textureLoad` 1:1 (định dạng *Srgb giải mã), `α = 0` ⇒
  `(0, 0, 0, 0)`, còn lại `vec4(min(rgb / a, 1), a)`, ghi không trộn; phần cứng mã hoá sRGB khi ghi, tức SAU phép
  chia. Đếm vào `FrameStats::passes` (tài liệu của trường ghi thêm pass này) và đo GPU qua cùng vòng timestamp
  của profiler như mọi pass (`next_timed_pass`/`pass_timestamps`).
- `Inherit`: coi như `Opaque` (vẽ thẳng), như ADR; chưa kiểm trên nền tảng nào.

### 3.1 Vòng đời đích trung gian và byte trong sổ (vòng Codex r2)

**Phát hiện (Codex `wp-alpha-r2`, "nên sửa" 1), kiểm mã: ĐÚNG.** `update_surface_estimate` cộng một ảnh theo cỡ
MỚI ngay khi cấu hình (`surface.rs:139-149` cũ), trong khi texture cũ nằm trong `self.staging` tới khung sau; khi
vẽ, `create_texture` chạy trước khi `self.staging` bị thay (`unpremultiply.rs:86-102` cũ), nên hai texture cùng
sống. Sau thu nhỏ, sổ thấp hơn phần đang giữ; đỉnh `a + b` không được tính; không có phép kiểm trần cứng nào
trước `create_texture` (vượt trần chỉ báo SAU, qua `held_over_budget`). Cùng lớp lỗi "byte chủ sở hữu giữ lệch
sổ" của WP-T1.

**Thiết kế chọn: (a) thả texture cũ TRƯỚC khi tạo mới.** Hai chỗ duy nhất đổi texture cũng là hai chỗ duy nhất
ghi sổ, trong cùng lời gọi:

- `resized(size)` (gọi từ `Renderer::apply_config`, mỗi lần bề mặt được cấu hình): khác cỡ thì thả ngay, sổ về 0.
  Cùng cỡ (cấu hình lại sau lỗi scope) thì giữ.
- `staging(size)` (trong `draw`, gọi từ `prepare_and_draw`): cùng cỡ thì dùng lại; khác cỡ thì thả cũ (sổ 0),
  kiểm `gpu_over_budget(phần giữ cố định + byte mới)` (cùng công thức với `viewport_fits` phía GPU: dành chỗ +
  phần giữ + byte mới ≤ `max_gpu_bytes`), không vừa thì trả `None` KHÔNG cấp phát gì; vừa thì tạo và ghi đúng byte
  của texture vừa tạo.
- `surface_estimate` (thay `update_surface_estimate`) chỉ còn swapchain: `rộng × cao × bpp × (độ trễ + 1)`.

Lý do chọn (a), không (b) "tính đỉnh `a + b` vào phép kiểm": (b) giữ một texture vô dụng (cỡ cũ) suốt từ lúc
resize tới khung sau, và từ chối những lần đổi cỡ mà sau khi thả cái cũ là vừa (trần đủ `b` nhưng không đủ `a + b`).
(a) cho đỉnh do handle giữ là `max(a, b)` và sổ bằng byte thực ở mọi điểm giữa hai lời gọi.

Bằng chứng thả sớm an toàn với khung đang bay:

- wgpu-core giữ sống mọi tài nguyên mà một submission dùng tới khi submission đó xong (wgpu-core 31.0.1,
  `src/device/life.rs:17-25`, "Keeping resources alive while the GPU is using them"); thả handle chỉ bỏ tham chiếu
  của engine, không huỷ texture mà khung đã submit còn đọc.
- Lúc thả, không encoder nào chưa submit còn tham chiếu texture cũ: `resized` chạy ngoài khung hoặc ở đầu
  `prepare_and_draw` trước khi encode; `staging()` thả trước `gpu.draw`. (ADR 0014 H5: không gọi `destroy()` khi
  còn encoder chưa submit; ở đây không gọi `destroy()`, chỉ thả handle.)
- Tiền lệ: pool viewport thả texture khung trước vừa dùng (`gpu/viewport.rs` `release_idle`/`end_frame`), cùng
  cách tính byte.

Giới hạn còn lại (ghi rõ, không phải lỗi của vòng này): VRAM THẬT của texture cũ được trả khi GPU xong submission
cuối đọc nó (tối đa `FRAME_LATENCY` khung), nên trong khoảng đó `a` và `b` có thể cùng chiếm VRAM. Sổ không tính
phần chờ trả này: đó đúng phương án lùi của ADR 0015 QĐ-5 khi chưa có `pending_release` ("trả byte ngay khi thả đối
tượng wgpu (như nay)"), như pool viewport. Khi `ResourceLedger` có `pending_release` (WP sau), texture cũ vào đó.

Đích trung gian không vừa trần: khung không vẽ, texture bề mặt bị bỏ không present (wgpu 31 `SurfaceTexture::drop`
gọi `texture_discard`), kết quả `FrameOutcome::ResourceExhausted`, lần thử `Failed`, tính là lỗi cứng (như phần
giữ cố định vượt ngân sách: đủ `MAX_FRAME_RETRIES` lần liên tiếp thì vòng liên tục ngừng tự vẽ). Trước vòng này:
luôn tạo, rồi báo vượt sau khi đã cấp phát. `ResourceBudget` (rustdoc công khai) ghi điều này.

**Bảng trạng thái.** `a`: cỡ (byte) đích trung gian đang giữ; `b`: cỡ mới; `S(x)` = ước tính swapchain cỡ `x`
(3 ảnh); "cố định" = atlas + viewport + `S` + dành chỗ. "Đỉnh" là byte đích trung gian do handle của engine cùng
giữ trong lời gọi (VRAM thật: xem giới hạn trên). Test: `L` = `staging_lifecycle_through_the_frame_path_keeps_the_ledger_equal_to_held_bytes`,
`C` = `staging_over_the_hard_cap_is_refused_before_any_allocation` (cả hai `gpu/unpremultiply.rs`, GPU llvmpipe;
trong ngoặc là nhãn ô in trong thông báo lỗi).

| Trước | Sự kiện | Byte thực giữ sau | Đỉnh | `staging_bytes` | `surface_bytes` | Trần cứng | Test |
|---|---|---|---|---|---|---|---|
| Vắng | tạo lần đầu (khung đầu cỡ `a`) | `a` | `a` | `a` | `S(a)` | kiểm cố định + `a` ≤ trần TRƯỚC tạo; thiếu 1 byte: không tạo, Vắng, sổ 0 | `L` ("Vắng: tạo lần đầu"); `C` ("Vắng, thiếu 1 byte", "Vắng, vừa đúng trần") |
| Vắng | vẽ cùng cỡ | như "tạo lần đầu" (khung nào gặp Vắng cũng tạo) | `a` | `a` | `S(a)` | như trên | như trên |
| Vắng | resize (lớn → nhỏ hay nhỏ → lớn) | 0 (`resized` trên Vắng không làm gì) | 0 | 0 | `S(b)` | không cấp phát | `L` (resized trước khung đầu); `C` ("Có(c) -> a, thiếu 1 byte": sau từ chối là Vắng) |
| Vắng | mất bề mặt (Lost/Outdated) | 0: nhánh này chỉ gọi `surface.configure`, không đụng đích trung gian; khung kế = "tạo lần đầu" | 0 | 0 | `S(a)` | không cấp phát | `L` ("Vắng: tạo lần đầu") |
| Vắng | drop `Renderer` | 0 | 0 | sổ thả cùng `Renderer` | (thả) | — | không cần: không có gì giữ |
| Có(`a`) | tạo lần đầu | không xảy ra (đã có) | — | — | — | — | — |
| Có(`a`) | vẽ cùng cỡ | `a`, không cấp phát | `a` | `a` | `S(a)` | không kiểm (không cấp) | `L` ("Có(a): vẽ cùng cỡ", số cấp phát giữ 1) |
| Có(`a`) | resize lớn → nhỏ | `resized`: 0; khung kế: `b` | `max(a, b)` = `a` | 0 rồi `b` | `S(b)` | kiểm cố định (đã trừ `a`) + `b` | `L` ("Có(a): lớn -> nhỏ") |
| Có(`a`) | resize nhỏ → lớn | `resized`: 0; khung kế: `b` | `max(a, b)` = `b` | 0 rồi `b` | `S(b)` | như trên; trần chỉ đủ `b` (thiếu `a` so với `a + b`) vẫn vừa | `L` ("Có(b): nhỏ -> lớn"); `C` ("Có(a) -> c, trần đủ c") |
| Có(`a`) | mất bề mặt: Lost/Outdated (configure lại cùng config, không qua `apply_config`), hoặc lỗi scope rồi `apply_config` cùng cỡ | `a`, không cấp phát | `a` | `a` | `S(a)` | không kiểm | `L` ("Có(c): mất bề mặt, cấu hình lại cùng config", "Có(c): cấu hình lại cùng cỡ sau lỗi scope") |
| Có(`a`) | drop `Renderer` | 0 (texture thuộc `PostMultipliedOutput` thuộc `Renderer`) | — | sổ thả cùng | (thả) | — | không có test byte: wgpu 31 không lộ số texture sống khi không bật feature `counters` (không được đổi `Cargo.toml`); bằng chứng là quyền sở hữu |
| Đang thay (`a` → `b`) | mọi sự kiện | trạng thái chỉ có TRONG một lời gọi `staging()` (`&mut self`: thả `a` → kiểm → tạo `b`), không sự kiện nào chen vào được; giữa thả và tạo: 0 | `b` | 0 rồi `b` | không đổi | bị từ chối: về Vắng, sổ 0 | `L` ("Có(c): khung cỡ b không qua apply_config": khung khác cỡ mà không cấu hình, đỉnh `c` không phải `c + b`); `C` ("Có(c) -> a, thiếu 1 byte") |

Thêm: mất device thì `render`/`resize` trả sớm, không đụng đích trung gian; nó và sổ giữ nguyên (`a`) tới khi
drop. Mỗi bước của `L` kiểm: sổ == byte đọc từ chính texture (`held_bytes`, `texture.width/height/format`), cả sau
`resized` lẫn sau khung; phần giữ cố định = trước khung + đúng một ảnh; số lần cấp phát; đỉnh (móc chỉ-test
`peak_bytes`/`created`, `#[cfg(test)]`). Bản debug còn `debug_assert_eq!` sổ == texture sau mỗi lần tạo.

**Scope thất bại (Codex `wp-alpha-r3`, "nên sửa" 1), kiểm mã: ĐÚNG.** `staging()` lưu texture và ghi sổ ngay sau
`create_texture`/`create_view` (`unpremultiply.rs:157-174` cũ), trong khi error scope chỉ được pop sau đó trong
`Renderer::render` (`surface.rs:263` cũ), và khi scope báo lỗi `render` chỉ đặt lại `configured`. Khung sau qua
`apply_config`, nhưng `resized` cùng cỡ giữ texture, nên `draw` dùng lại view tạo trong scope lỗi (wgpu trả handle
cả khi `create_texture` lỗi validation/OOM). Sửa: cờ `unconfirmed` (đặt khi `staging()` tạo, xoá khi thả) và
`PostMultipliedOutput::settle(scope_failed)`, gọi trong `render` NGAY sau `with_frame_scopes` (trước `present` và
trước mọi phép đọc `gpu_bytes_held`): scope lỗi và đích trung gian được tạo trong khung đó thì thả ngay, sổ về 0
(Vắng); khung sau, kể cả cùng cỡ, tạo lại sau khi kiểm trần. Đích trung gian có từ khung trước (đã qua một scope
không lỗi) thì giữ: lỗi scope không làm hỏng một texture đã tạo hợp lệ, và thả nó chỉ tốn một lần cấp phát vô ích.
Không phân biệt được lỗi do chính `create_texture` hay lệnh khác trong khung, nên mọi lỗi scope đều thả cái vừa tạo.

Ô mới (`F` = `staging_created_in_a_failed_scope_is_released_and_recreated`, `gpu/unpremultiply.rs`, GPU llvmpipe,
cùng đường với `L`: `resized` khi `Renderer` cấu hình, `draw` trong `with_frame_scopes`, `settle`). Scope lỗi ⇒
`configured = None` ⇒ khung sau LUÔN qua `apply_config`/`resized`. Lỗi scope là lỗi validation THẬT của wgpu, không
có móc trong mã sản phẩm: đích trung gian rộng `max_texture_dimension_2d + 1` = 8 193 trên llvmpipe (chính
`create_texture` của nó lỗi; test kiểm thông điệp mang nhãn `post-multiplied staging`), hoặc một lệnh lỗi khác
trong khung (texture rộng 0 trong cùng scope, như test của `scope.rs`).

| Trước | Sự kiện: scope thất bại khi | Byte thực giữ sau khung | `staging_bytes` | `surface_bytes` (ước tính) | Lần vẽ sau | Test (`F`) |
|---|---|---|---|---|---|---|
| Vắng | lần đầu (khung đầu cỡ `a`) | 0: `settle` thả cái vừa tạo | 0 | `S(a)` | `resized(a)` trên Vắng, `staging()` TẠO LẠI (kiểm trần trước), số cấp phát +1; vẽ đúng pixel nếu scope sạch | "Vắng, scope lỗi (đích trung gian vượt giới hạn): lần đầu" (+ "thử lại cùng cỡ vượt giới hạn": tạo lại, lại lỗi, lại 0); "Vắng, scope lỗi (lệnh khác): lần đầu", "sau lỗi lần đầu: thử lại cùng cỡ a" |
| Có(`a`) | đổi cỡ lớn → nhỏ (`b`) | 0: `resized` thả `a`, `settle` thả `b` vừa tạo | 0 | `S(b)` | tạo lại `b` (+1 cấp phát), vẽ đúng pixel | "Có(a) -> b lớn -> nhỏ, scope lỗi", "sau lỗi lớn -> nhỏ: thử lại cùng cỡ b" |
| Có(`b`) | vẽ cùng cỡ (`b` có từ khung trước) | `b`: không tạo trong khung này nên giữ | `b` | `S(b)` | `apply_config` cùng cỡ, `resized` giữ, dùng lại (số cấp phát không đổi), vẽ đúng pixel | "Có(b) cùng cỡ, scope lỗi", "sau lỗi cùng cỡ: cấu hình lại cùng cỡ b" |

Nhỏ → lớn khi scope lỗi đi cùng đường mã với lớn → nhỏ (`resized` thả, `staging()` tạo, `settle` thả); không có bước
riêng. Mỗi bước của `F` kiểm: scope lỗi đúng như ô; byte thực == sổ == byte của ô; phần giữ cố định = trước khung +
byte của ô; số lần cấp phát; pixel alpha thẳng ở khung sạch. Đột biến (mục 7, vòng r3): "giữ cái tạo trong scope
lỗi" (hành vi trước vòng này) đỏ ở bước đầu (byte thực 32 772 ≠ 0); "thả cả cái có từ trước" đỏ ở "Có(b) cùng cỡ,
scope lỗi" (0 ≠ 12 288).

**Số** (RGBA8/BGRA8, 1920 × 1080): đích trung gian 8 294 400 B (7,91 MiB) khi bề mặt `PostMultiplied` và đang giữ;
0 ở mode khác và ở offscreen (chỉ `PostMultipliedOutput` ghi `staging_bytes`; `Accounting::default()` là 0, test `L`).
Swapchain ước tính 24 883 200 B (3 ảnh). Trước vòng này sổ ghi 4 ảnh = 33 177 600 B ngay từ lúc cấu hình, kể cả khi
đích trung gian chưa tạo hoặc còn ở cỡ cũ. `Rgba16Float` gấp đôi (test `staging_is_one_surface_sized_image`). Không
thêm pass GPU: vẫn đúng một pass cuối như vòng r1.

**Đường tích hợp (Codex r2 "nên sửa" 2), kiểm mã: ĐÚNG** (test r1 gọi thẳng `resolve` trên texture giả). `Renderer`
cần `wgpu::Surface` (cửa sổ) nên không dựng được headless. Cách làm: phần khung `PostMultiplied` của
`prepare_and_draw` chuyển vào `PostMultipliedOutput::draw` (đích trung gian, `Gpu::draw`, timestamp, pass cuối,
đếm pass), và `apply_config` gọi `resized`; `Renderer` chỉ còn lấy texture bề mặt, gọi hai hàm này và present.
Test `L` gọi ĐÚNG hai hàm đó trong `with_frame_scopes` (như `render`), lên texture `Rgba8UnormSrgb` đại diện texture
bề mặt ở từng cỡ (3 cỡ, 7 ô), đọc về và so mô hình alpha thẳng (nền đỏ `α 0,5` ⇒ `(255, 0, 0, 127,5)`; xanh lá
`α 0,5` trên nền ⇒ `(156,2; 213,2; 0; 191,25)`; dung sai 3 mã RGB, 1 mã alpha; quên chia lệch ≥ 19 mã) và kiểm
scope không lỗi ở mọi bước. KHÔNG kiểm được headless: `Renderer::new` chọn mode trên capabilities thật,
`Surface::configure`, `get_current_texture`, `present`, và trình ghép thật nhân alpha. Kiểm tay còn nợ (cho
MANUAL-CHECKS): **"cửa sổ PostMultiplied thật"**: trên một nền tảng có bề mặt chỉ báo `PostMultiplied`, mở cửa sổ
với nền xoá `α < 1` và hình bán trong suốt, đổi cỡ lớn → nhỏ → lớn, xem màu sau ghép và `gpu_bytes_held`. Chưa
biết nền tảng nào trong phạm vi hỗ trợ chỉ báo `PostMultiplied` (mục 8).

Codex `wp-alpha-r3` "nên sửa" 3 (chạy cửa sổ thật cho `PostMultiplied`): **giới hạn đã chấp nhận** (PM quyết, không
thêm mã ở vòng này). Kiểm tay đã ghi ở `pm/macon-engine/MANUAL-CHECKS.md` (mục "(WP-ALPHA, sau khi #118 merge) Cửa sổ
thật có surface alpha mode PostMultiplied", ghi từ wp-alpha-fix2) và issue engine #116 ("Việc kiểm tay còn nợ"):
chạy sau khi PR #118 merge, trên máy có người ngồi.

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
| Đích trung gian: sổ == byte thực ở mọi ô, đổi cỡ thả ngay, đỉnh `max(a, b)`, pixel alpha thẳng qua đường khung (vòng r2) | trong crate (GPU) `staging_lifecycle_through_the_frame_path_keeps_the_ledger_equal_to_held_bytes` (bảng mục 3.1) | xanh; đỏ trên hành vi cũ (đột biến `old`: "Vắng: tạo lần đầu: sổ sau resized" 49 152 ≠ 0) |
| Đích trung gian tạo trong scope thất bại bị thả, khung sau cùng cỡ tạo lại; cái có từ trước giữ (vòng r3) | trong crate (GPU) `staging_created_in_a_failed_scope_is_released_and_recreated` (ô "scope thất bại", mục 3.1; lỗi validation thật) | xanh; đỏ trên hành vi cũ (byte thực 32 772 ≠ 0) và khi thả cả cái có từ trước (0 ≠ 12 288) |
| Trần cứng kiểm TRƯỚC khi tạo đích trung gian (vòng r2) | trong crate (GPU) `staging_over_the_hard_cap_is_refused_before_any_allocation` | xanh; đỏ trên hành vi cũ ("Vắng, thiếu 1 byte": `Some(false)` ≠ `None`) |
| Byte: một ảnh cỡ bề mặt; swapchain không gồm nó (vòng r2) | trong crate `staging_is_one_surface_sized_image`, `surface_estimate_counts_swapchain_images_only` | 8 294 400 B và 24 883 200 B ở 1920 × 1080 |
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

**Vòng Codex r3 ("nên sửa" 2: M12/M12b sống): giới hạn đã chấp nhận** (PM quyết, chỉ ghi tài liệu, không thêm mã).
Phép chặn `if texel.a <= 0.0` (`text_color.wgsl:49`, trước `min(texel.rgb / texel.a, vec3(1.0))` ở dòng 53) giữ
lại như phòng thủ: WGSL không bảo đảm kết quả của `0/0` (và `min` trên NaN) trên mọi backend, nên không có phép chặn
thì đầu ra ở texel `α = 0` phụ thuộc bản cài đặt. Trên llvmpipe (môi trường duy nhất chạy được) nhánh này KHÔNG quan
sát được. Đã thử:

1. M12 (bỏ phép chặn): không test nào đỏ, cả `alpha_pixels` lẫn test trong crate.
2. M12b (bỏ cả phép chặn lẫn `min`, chia thẳng): `colour_glyph_transparent_texels_leave_the_background_untouched`
   (texel trong suốt quanh emoji CBDT) vẫn xanh.
3. Dựng texel `α = 0`, RGB ≠ 0 qua đường công khai: không được (CBDT/sbix nhân alpha trên CPU, COLR v0 của swash đã
   nhân, phần atlas chưa ghi là 0).
4. Atlas giả trong crate với texel đó (phân tích, không chạy): `rgb/0 = +∞`, `min(+∞, 1) = 1`, nhân `a·opacity = 0`
   ra 0, nên cũng không giết M12.
5. Đối chứng ở pass `PostMultiplied` (M13): llvmpipe cho `min(0/0, 1) = 1`; ở đó không có phép nhân alpha sau nên
   test bắt, còn ở shader glyph màu phép nhân alpha 0 sau đó che mất.

Nợ: kiểm M12/M12b trên một backend mà `0/0` lọt NaN (hay giá trị khác 0) tới đích (mục 8).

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

**Vòng Codex r2** (sau `git merge origin/main`: đã mới nhất), home1 qua `remote-check.sh`:

1. **Đỏ trước khi sửa, rồi đột biến từng cơ chế** (một phiên; script ngoài repo
   `pm/macon-engine/results/wp-alpha-mut/staging_mut_r2.py`, chép tạm vào worktree rồi xoá): mỗi đột biến chạy
   `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib -- staging_ surface_estimate post_multiplied_pass`,
   hoàn nguyên, cuối cùng chạy bản sửa.
   - `old` (hành vi trước vòng này đặt trong khung mới: sổ theo cỡ MỚI lúc cấu hình, giữ texture cũ, tạo trước
     khi thả, không kiểm trần): BẮT, 2 FAILED: `L` "Vắng: tạo lần đầu: sổ sau resized" (49 152 ≠ 0), `C` "Vắng,
     thiếu 1 byte" (`Some(false)` ≠ `None`).
   - `keep` (`resized` không thả): BẮT, `L` "Có(a): lớn -> nhỏ: sau resized" (49 152 ≠ 0).
   - `nodrop` (`staging()` tạo trước khi thả): BẮT, `L` "Có(c): khung cỡ b không qua apply_config: đỉnh"
     (122 880 = `c + b` ≠ 110 592 = `c`).
   - `nocap` (bỏ kiểm trần): BẮT, `C` "Vắng, thiếu 1 byte".
   - `newsize` (`resized` ghi cỡ mới vào sổ): BẮT, `L` "Vắng: tạo lần đầu: sổ sau resized".
   - Bản sửa: 7 test chọn đều xanh, `REMOTE_EXIT=0`.
2. **Gate** `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings &&
   RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test
   --workspace --locked --no-fail-fast && python3 tools/check_boundaries.py` (không skip, không lọc; log ngoài repo
   `pm/macon-engine/results/wp-alpha-r2-gate.log`) trên `81d5fec`: `REMOTE_EXIT=0`; 37 dòng `test result: ok`,
   904 qua, 0 lỗi, 18 bỏ qua (`#[ignore]`); lib 576 qua; không có `SKIPPED`; "Ranh giới kiến trúc: OK".
   (`fixed_scene_stats_are_pinned` nay xanh: bản sửa #113 đã vào `main`.)

Cục bộ: `python tools/generate_codemap.py` (số test module `gpu` 83 → 87) rồi `--check` khớp;
`python tools/check_user_docs.py` OK. Golden: không đổi (không đụng shader, pipeline hay đường offscreen).

**Vòng Codex r3** (sau `git merge origin/main`, gồm #120), home1 qua `remote-check.sh`:

1. **Bản sửa và đột biến** (một phiên `alpha-r3-mut-a1`; đột biến bằng `sed` trên bản sao ở home1, hoàn nguyên sau
   mỗi lần, không có tệp tạm trong worktree): mỗi lần chạy `MACON_REQUIRE_GPU=1 cargo test -p macon-engine
   --locked --lib -- staging_ post_multiplied_pass gpu::surface:: gpu::scope::` (19 test).
   - Bản sửa: 19 qua, mã thoát 0.
   - `keep` (`settle` không thả gì, tức hành vi trước vòng này: lưu đích trung gian trước khi biết scope): BẮT,
     mã 101, `F` "Vắng, scope lỗi (đích trung gian vượt giới hạn): lần đầu: byte thực" (32 772 ≠ 0).
   - `all` (`settle` thả cả đích trung gian có từ trước): BẮT, mã 101, `F` "Có(b) cùng cỡ, scope lỗi: byte thực"
     (0 ≠ 12 288).
2. **Gate** `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings &&
   RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked && MACON_REQUIRE_GPU=1 cargo test
   --workspace --locked && python3 tools/check_boundaries.py` (không skip, không lọc; log ngoài repo
   `pm/macon-engine/results/wp-alpha-r3-gate.log`) trên `7ac56ab`: `REMOTE_EXIT=0`; 37 dòng `test result: ok`,
   1005 qua, 0 lỗi, 20 bỏ qua (`#[ignore]`); lib 677 qua; không có `SKIPPED`; "Ranh giới kiến trúc: OK".

Cục bộ: `python tools/generate_codemap.py` (số test module `gpu` 87 → 88) rồi `--check` khớp;
`python tools/check_user_docs.py` OK. Golden: không đổi (không đụng shader, pipeline hay đường offscreen; không
thêm pass GPU).

## 8. Điều chưa kiểm

- Chỉ chạy trên llvmpipe (home1). Chưa chạy trên GPU thật (RTX 5060), WARP, Metal. Golden "default" trên home1
  cũng là llvmpipe.
- Đường cửa sổ/surface: chưa mở cửa sổ thật (không được mở trên máy chủ dự án). Hàm chọn mode, pass chia alpha
  và (vòng r2) phần khung `PostMultiplied` mà `Renderer` gọi (`resized`, `draw`: đích trung gian, đổi cỡ, sổ, trần
  cứng, error scope) có test GPU với texture đại diện bề mặt; CHƯA kiểm: `Renderer::new` trên capabilities thật,
  `Surface::configure`, `get_current_texture`, `present`, trình ghép thật, và nhánh từ chối trong `render` (lỗi
  cứng, không present) trên cửa sổ. Kiểm tay còn nợ: "cửa sổ PostMultiplied thật" (mục 3.1). Không biết nền tảng
  nào trong phạm vi hỗ trợ chỉ báo `PostMultiplied` (không có `Opaque`/`PreMultiplied`); hành vi màu xoá `α < 1`
  trên cửa sổ là suy từ mã. Codex r3 "nên sửa" 3: giới hạn đã chấp nhận; kiểm tay ở MANUAL-CHECKS và issue #116
  (mục 3.1).
- (vòng r3) Lời gọi `settle` trong `Renderer::render` (ngay sau `with_frame_scopes`) không có test: `Renderer` cần
  cửa sổ. Test `F` kiểm `settle` qua cùng chuỗi lời gọi; nếu `render` không gọi nó thì không test nào đỏ. Chưa gặp
  lỗi OOM thật của `create_texture` (chỉ lỗi validation); `settle` xử lý hai loại như nhau.
- VRAM thật của đích trung gian cũ trả khi GPU xong submission cuối đọc nó (mục 3.1): sổ không tính phần chờ trả
  này (chưa có `pending_release`, ADR 0015 QĐ-5); chưa đo.
- Chi phí pass `PostMultiplied` chưa đo (chỉ chạy trên bề mặt đó; offscreen không có đường này).
- Tint `< 1` qua API công khai: không có API. Chỉ đo qua móc chỉ-test.
- Phép chặn `α = 0` của shader glyph màu: M12 sống; giải thích ở mục 4 (llvmpipe cho `min(0/0, 1) = 1`, rồi nhân
  alpha 0). Chưa chạy trên adapter nào mà `0/0` lọt NaN tới đích. Codex r3 "nên sửa" 2: giới hạn đã chấp nhận,
  phép chặn giữ như phòng thủ (mục 4, các cách đã thử). Nợ: chạy M12/M12b trên backend phân biệt được (GPU thật,
  WARP, Metal) khi có môi trường.
- Bất biến "nền xoá đục ⇒ mọi pixel đục" (quyết định 5) kiểm bằng `debug_assert!` trên llvmpipe; adapter trộn ở độ
  chính xác thấp (vd. 8 bit cố định) chưa kiểm. Nếu một pixel ra 254, ảnh trả byte đã nhân với sai khác < 0,5%.
- Atlas glyph màu lấy mẫu gần nhất; lọc tuyến tính (nội suy premultiplied) chưa có test.
- Các commit trung gian không được build riêng; chỉ đầu nhánh qua gate.
- Hiệu năng chỉ đo trên llvmpipe/CPU dùng chung; chưa đo trên RTX 5060. Cảnh chuẩn có nền đục, nên đường đổi trên
  CPU chỉ được đo bằng test riêng (mục 7).
