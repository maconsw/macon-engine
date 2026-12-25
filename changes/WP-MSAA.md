# WP-MSAA: khử răng cưa 4 mẫu qua `FramePlan`/`TargetPool` (kế hoạch, BƯỚC 0)

ADR 0015 (QĐ-3, QĐ-4, QĐ-5, QĐ-6, QĐ-7, QĐ-9, QĐ-10, QĐ-12, QĐ-14, 4.2, mục 7, 9.2 điểm 5), ADR 0017 (QĐ-9.1, QĐ-9.2,
QĐ-10), ADR 0019 (Q1, K3, 4.5, mục 9), ADR 0013 R-5, ADR 0014 9.7, ADR 0018 mục 3; `ENGINE-FX-PLAN.md` (PM, ngoài repo)
dòng WP-MSAA, WP-PATH; `changes/WP-RT1.md`, `changes/WP-SHADOW.md`, `changes/WP-GRAD.md` (mẫu cấu trúc). Nhánh
`feat/wp-msaa-plan` từ `origin/main` `3ec7ca5`.

**Trạng thái: b0 đến b9 đã có mã (mục 10); WP-MSAA hoàn tất phần mã.** Còn nợ #116 (GPU thật, +0,1 ms, cửa sổ thật: `PostMultiplied`
và thu nhỏ/mở lại; đo lại ABBA trên máy yên tĩnh vì b9 ra CHƯA ĐỦ DỮ LIỆU). PM đã trả lời (9.4); chủ dự án đã duyệt Q-M1 đến Q-M3 và
Q-M11 (2026-12-17, 9.5).

**RT1-b đã merge** (PR #136, `main` `5401a67`). Mọi `tệp:dòng` dưới `crates/macon-engine/src/` trong kế hoạch này đọc ở
`origin/feat/wp-rt1-b` **`d9707f2`**, trừ khi ghi `main` (khi đó là `3ec7ca5`, trước RT1-b). `crates/` của `5401a67`
trùng `d9707f2` (`git diff` rỗng) nên số dòng vẫn đúng; b1 kiểm lại bảng 2.1 nếu `main` đã đi tiếp.

**Nhãn nguồn.** "đo" = có lượt chạy ở 2.4. "suy ra từ mã" = chưa chạy. "tính" = số học thuần. "chưa kiểm" = mục 9.3.

## 0. Quyết định đã có, không đổi trong WP này

- Chủ dự án (ADR 0019 Q1, sửa 8): MSAA/PATH đi trước WP-LAYER/WP-BLUR.
- ADR 0015 QĐ-10 (`:366`): số mẫu của target vẽ hình theo cấu hình bộ vẽ, **WP-MSAA quyết mặc định**; pass toàn màn
  hình luôn 1 mẫu; attachment dùng `TRANSIENT_ATTACHMENT` khi device cho phép; vẫn tính đủ byte.
- ADR 0015 QĐ-10 (`:367`), ADR 0017 QĐ-9.2/QĐ-10: MSAA bật ⇒ không đi đường P tới khi oracle của E-D3 qua với MSAA.
- ADR 0015 QĐ-3 (`:134`): `MsaaAttachment` thuộc nhóm Khung; thiếu chỗ ⇒ khung đó vẽ 1 mẫu và đếm `effects_degraded`;
  khung không bị bỏ.
- ADR 0015 QĐ-7: attachment đi qua `TargetPool`, resolve đi qua `FramePlan`, một encoder, một submit.
- ADR 0014 9.7 (`:624`): số mẫu chọn theo khả năng đọc từ adapter/device, không đoán.
- WebGPU Core: không xin thêm feature. Không đổi `Cargo.toml`, shader, ADR, `.github` trong WP này.

## 1. Mâu thuẫn và chỗ ADR không nói (nêu, không chặn)

| # | Nguồn | Vấn đề | Cách xử lý trong kế hoạch |
|---|---|---|---|
| C-1 | `gpu/plan.rs` K7 (`:409-416`), K10 (`:476-482`) | Phép kiểm của RT1 **từ chối** mọi attachment nhiều mẫu: K7 đòi `samples == 1`, K10 đòi target tạm phải được ghi **và đọc** (attachment `Discard` không bao giờ được đọc) | Sửa luật ở b1 (3.4). Không phải lỗi của RT1: `plan/tests.rs:345` ghi rõ là "chừa chỗ MSAA" |
| C-2 | ADR 0015 QĐ-3, 4.2; ADR 0019 4.5 | `effects_degraded` chỉ có trong ADR; mã chỉ có `effects_skipped` | b4 thêm bộ đếm nội bộ (`Accounting`, `FrameWork`); b6 thêm **trường công khai** `effects_degraded` vào `Diagnostics` và `FrameStats`, kèm test có tên và đột biến riêng (PM, 2026-12-17; hàng b6 của mục 5; Q-M8; mục 10, b4, lệch 1) |
| C-3 | ADR 0015 QĐ-3 `:134` và QĐ-5 | Vòng đời "Trong khung", nhưng QĐ-5 và `resource/ledger.rs:23` cho mục rảnh của pool **mọi** loại ở lại theo `N_IDLE`/`T_IDLE`, tính vào `GpuLayer` | Đúng ở hai thời điểm: trong khung là nhóm Khung, rảnh qua khung là nhóm Giữ lại. Xem 3.7, Q-M4 |
| C-4 | ADR 0015 `:575` | "MSAA 4x không vừa nếu bị tính vào `GpuLayer`". Đúng khi cộng `R`: 56,25 + 14,06 = 70,31 MiB > 64 MiB (Balanced, 1440p). Một mình 56,25 < 64 thì vừa | 3.7: `R` được ưu tiên; attachment không giữ được thì tạo lại mỗi khung |
| C-5 | ADR 0015 `:567` | Bảng chỉ tính attachment cỡ cửa sổ. Viewport vẽ hình nên cũng cần attachment **cỡ của nó** (resolve đòi cùng cỡ) | Công thức đủ ở 7.1 |
| C-6 | ADR 0015 `:365` và thang QĐ-4 `:183` | "Thang từ chối bước 4" so với bước 5 trong danh sách | Dùng danh sách QĐ-4 (bước 5). Đề xuất PM sửa chữ |
| C-7 | ADR 0015 `:367` "Đây là tiêu chí của WP-MSAA" | Oracle P với MSAA **không chạy được** bây giờ: engine chưa có đường P (`draw.rs:439-440`, `PathCaps::default()`). Hơn nữa P cần `Load` trên attachment đã `Discard` | WP này giữ P tắt (test CPU đã có: `retained/tests.rs:753-758`); oracle thành nợ của E-D3b. Xem 3.6 |
| C-8 | ADR 0015 1.6 (RT1 trước), ADR 0019 mục 9 (MSAA trước RT1) | Hai thứ tự | Đã giải: RT1 xong trước về kỹ thuật |
| C-9 | `macon.viewport_pool` | Tên sổ của pool chỉ nói viewport; RT1 Q-4 hẹn đổi ở WP-LAYER, mà MSAA nay tới trước | Giữ tên, không đổi ở đây (Q-M9) |
| C-10 | CLAUDE.md ("thêm test GPU ⇒ thêm dòng `GPU_TESTS`") và đề bài (không đổi `.github`) | Không thêm được tệp `tests/*.rs` GPU mới | Test GPU vào module con của `tests/offscreen.rs`, tệp `tests/` sẵn có, hoặc `src/**/*_tests.rs`, như WP-GRAD G-15 |
| C-11 | `ENGINE-FX-PLAN.md:133`, KR-4 | Dự đoán "golden thay đổi nhỏ", lo "đổi hàng loạt" | **Đo:** 0/17 golden GPU đổi (2.4). Nhưng clip sai ở llvmpipe khi 4x (C-12), điều cả hai tài liệu không lường |
| C-12 | ADR 0017 `:603` "Scissor không đổi phép rasterize" | **Đo:** trên llvmpipe (LLVM 15.0.7) với 4 mẫu, scissor để lọt một hàng trên và một cột trái (2.4) | 3.9 |
| C-13 | `ENGINE-FX-PLAN.md:134` "Golden CPU ≤3/255 với MSAA bật" | Tham chiếu CPU của path lấy 4×4 = 16 điểm con, 17 mức phủ (`graphics/golden_cpu.rs:299`); MSAA 4x chỉ có 5 mức. **Tính** (200.000 cạnh thẳng ngẫu nhiên, trắng trên nền sRGB 0,1): 76,8 % pixel mép lệch > 3/255, trung vị 14, p95 50, lớn nhất 76 | Không khả thi như đã ghi. WP-PATH phải đổi tham chiếu hoặc dung sai (mục 8, Q-M12) |
| C-14 | ADR 0015 QĐ-10 "theo cấu hình MSAA của bộ vẽ" | Chữ ADR: bật thì mọi target vẽ hình đều 4x, kể cả khung không có path | Làm đúng chữ ADR; "theo nhu cầu từng lớp" là đề xuất cho WP-PATH (Q-M3) |
| C-15 | ADR 0015 `:29`, 0013 R-5, 0017 `:603` | Trích `gpu/viewport.rs:67`, `offscreen.rs:299`, `pipeline.rs:48,127`: số dòng cũ, texture viewport đã vào pool ở RT1-b | Bảng 2.1 thay thế |
| C-16 | Đề bài ("STATUS 2026-12-16 16:44") và ADR 0019 | ADR 0019 ghi quyết định Q1 ngày 2026-12-14 (`:849`) | Theo ADR; nội dung hai nơi giống nhau |

## 2. Hiện trạng thật của mã (`d9707f2`)

### 2.1 Mọi nơi có số mẫu

**Pipeline** (mọi `cache: None`; định dạng cố định theo bộ vẽ; tất cả `MultisampleState::default()` = 1 mẫu):

| Pipeline | Tạo ở `gpu/pipeline.rs` | Chủ | Lúc tạo | WP-MSAA |
|---|---|---|---|---|
| Hình màu đặc | `:11`, multisample `:54` | `context.rs:137` | khi tạo bộ vẽ | biến thể 4x |
| Hình gradient | `:72`, `:129` | `paint.rs:317-319` | lười, gọi ở `draw.rs:1311` | biến thể 4x |
| Bóng | `:145`, `:190` | `shadow.rs:395-397` | lười, gọi ở `draw.rs:1220` | biến thể 4x |
| Chữ mặt nạ | `:222`, `:269` | `text_render.rs:207` | khi tạo bộ vẽ | biến thể 4x |
| Chữ màu | như trên | `text_render.rs:214` | khi tạo bộ vẽ | biến thể 4x |
| Ghép viewport (blit) | như trên | `targets.rs:58` | khi tạo bộ vẽ | biến thể 4x (vẽ **trong** lớp cha) |
| Chia alpha `PostMultiplied` | — (`unpremultiply.rs:98`) | `unpremultiply.rs` | khi tạo bộ vẽ | giữ 1 mẫu |
| Dò giới hạn | — (`limits_probe.rs:138`) | mã dò | | giữ 1 mẫu |

`multisampled: false` ở bind group layout: `pipeline.rs:207`, `unpremultiply.rs:66`. Giữ nguyên: không pass nào lấy mẫu
attachment nhiều mẫu.

**Texture.** `sample_count: 1` viết cứng: đích offscreen `offscreen.rs:651`; atlas `text_render.rs:183`, `:561`; texture
ứng dụng `textures.rs:520`, `:672`; staging và các texture khác của chia alpha `unpremultiply.rs:184`, `:356`, `:482`,
`:585`; `scope.rs:66`. Tất cả giữ 1 mẫu. Chỉ `targets.rs:249` đọc `desc.samples`, nên pool **đã** tạo được texture nhiều
mẫu. (`main`: thêm `gpu/viewport.rs:170`, `gpu/retained.rs:296`, đều đã vào pool ở RT1-b.) Ví dụ `frame_report.rs:409`
không đổi.

**Attachment và resolve.** Một chỗ mở pass cảnh: `draw.rs:740` (`encode_pass`), `resolve_target: None` ở `:817`. Pass
chia alpha: `unpremultiply.rs:259`.

**Kế hoạch và pool.** `Pass::resolve_to` và K6 đã có (`plan.rs:395-408`); `Store::Discard` đã có nhưng chỉ test dùng;
byte theo số mẫu đã có (`book.rs:122-130`). `TargetKind` mới có `Viewport`, `Scene` (`book.rs:159`).
`ResourceKind::MsaaAttachment` đã có ở `resource/ledger.rs:157`, nhưng target chưa đi qua sổ đó (nợ G3 của RT1).

**Đường vẽ.** `choose_path` đặt `msaa: false` (`draw.rs:439`); luật `input.msaa ⇒ F` đã có (`retained/policy.rs:479`).

### 2.2 Số pass và đích

| Khung | Pass cảnh hôm nay | Đích | Khi 4x (suy ra từ mã; số pass đo ở 2.4) |
|---|---:|---|---|
| Đường D, không viewport | 1 | `Surface` | 1, resolve vào `Surface` |
| Đường D, M viewport | M + 1 | texture viewport, `Surface` | M + 1, mỗi pass resolve vào đích của nó |
| Đường F | M + 1, rồi một lệnh chép | `R` → `Surface` | như trên, resolve vào `R`, lệnh chép không đổi |
| Cửa sổ `PostMultiplied` | + 1 pass chia alpha | staging → swapchain | resolve vào staging; pass chia vẫn 1 mẫu |

### 2.3 Cấu hình công khai

`OffscreenConfig` (`offscreen.rs:85`), `HeadlessConfig` (`headless.rs:59`, dựng `OffscreenConfig`), `WindowConfig`
(`runtime/event.rs:45`, chỉ `title`, `size`). Cả ba `#[non_exhaustive]`, thêm trường và `with_*` là cộng thêm. `Error`
cũng `#[non_exhaustive]` (`error.rs:38`). Định dạng surface: định dạng sRGB đầu tiên, không có thì định dạng đầu tiên
(`Renderer::new`, `surface.rs:52`).

### 2.4 Số đo hiện trạng (bản vá thử, KHÔNG commit)

**Cách đo.** Xuất cây RT1-b `4f120e9` (trước fix1) ra thư mục tạm, vá để mọi pass cảnh vẽ vào một attachment 4 mẫu
mới tạo (`Clear` + `Discard` + resolve), mọi pipeline cảnh dùng số mẫu của biến môi trường; chạy cùng bộ test ở 1 và 4
mẫu, ghi mọi ảnh rồi so từng pixel. home1, adapter `llvmpipe (LLVM 15.0.7, 256 bits)`, Mesa 23.2.1. Cây vá đã xoá. fix1
không đổi `pipeline.rs`, `draw.rs`, `plan.rs` hay shader (`git diff --name-only 4f120e9 d9707f2`: rỗng với các tệp đó).

- Lượt 1 `msaa-spike-1216` (`REMOTE_EXIT=0`): A/B, golden, mọi binary test, khả năng định dạng, resolve từng phần. Lượt
  này chạy **chồng** với kit đột biến của một agent khác trên home1. Không thấy dấu hiệu nhiễu ảnh, nhưng golden và A/B
  chỉ có ở lượt này: b6 đo lại.
- Lượt 2 `msaa-spike2-1216` (`REMOTE_EXIT=0`): bắt đầu khi không còn tiến trình cargo/test nào khác. Scissor và dải 256
  mã bằng wgpu thuần, test offscreen của lib, `hardening_repro`, thời gian.

| Phép đo | Kết quả |
|---|---|
| Bộ ảnh A/B `rt1_ab` (82 ảnh: hình, chữ, viewport, gradient, bóng, `R`, nhiều scale), 4x so 1x | **82/82 giống từng byte** |
| 17 golden GPU ở 4x | mọi test golden qua; ảnh **0/255** so với 1x |
| 4 golden CPU gradient (so với ảnh GPU, ≤3) ở 4x | qua, ảnh GPU không đổi |
| Mọi ảnh test có ở cả hai số mẫu (3.458) | 3.390 giống từng byte |
| Lệch ≤ 1/255, không do clip | `random_gradient_rects` (3 ảnh, ≤ 16 px), `blit_tint_below_one` (2 ảnh, 31 px), một số ảnh `retained_frames_equal_direct_frames` (24 px mỗi ảnh) |
| Resolve 4 mẫu bằng nhau, dải 256 mã | RGB lệch 0, alpha lệch 0 ⇒ lệch 1/255 ở trên không do resolve; giả thuyết: làm tròn khi trộn nhiều lớp (chưa kiểm; b3: một phần đúng, gốc là `local` nội suy của `rect.wgsl`, mục 10) |
| Resolve sRGB, phủ 1/4, 2/4, 3/4 | 137/187/225 ⇒ trung bình **tuyến tính** (tính: 136,96/187,52/224,61). Định dạng `Unorm`: 64/128/191 |
| Khả năng định dạng (`Rgba8`/`Bgra8` Unorm và sRGB, `Rgba16Float`, `Rgb10a2Unorm`) | chỉ `MULTISAMPLE_X4` và `MULTISAMPLE_RESOLVE`; không X2, X8, X16; `transient_saves_memory = Some(false)` |
| **Scissor**, wgpu thuần, không mã engine, quad và một tam giác lớn, 5 hình | 1 mẫu: đúng. 4 mẫu: **lọt đúng một hàng trên và một cột trái** (giá trị 187 = nửa độ phủ; góc 137 = một phần tư); không sai bên trong, phải, dưới; scissor ở gốc (0, 0) không lọt |
| Hệ quả trong engine ở 4x | 7/8 test `tests/clip.rs` **đỏ**, `random_shadows_match_the_reference` **đỏ**; lệch tới 255. Trong 8 ảnh bóng ngẫu nhiên (45.343 pixel lệch > 1/255), mọi pixel nằm đúng hàng/cột kề trên-trái của ô clip, trừ **8 pixel lệch 2/255 chưa rõ nguyên nhân** (b3 đã giải thích, mục 10) |
| Số pass (cảnh `viewports`, M = 0/4/15) | 1/5/16 ở cả hai số mẫu |
| Thời gian `render` 4x/1x, `frame_report` bản release, 6 vòng xen kẽ, loadavg 10–16 | `overhead` ×2,1 (2,0–2,7); `viewports` ×3,2–3,8 (2,6–4,5) |

Dòng thời gian là **cận trên thô**: bản vá tạo attachment mới mỗi pass và máy bận. Nó chỉ cho biết bậc lớn trên bộ vẽ
phần mềm, không nói gì về RTX.

**Vì sao golden không nhạy (suy ra từ mã, khớp số đo).** Hình bo góc, gradient, bóng và chữ đều lấy độ phủ từ SDF/atlas
trong fragment shader, chạy một lần mỗi pixel; quad phủ dư nên cả 4 mẫu nhận cùng một màu, resolve trả lại đúng màu đó.
`paint_rect.wgsl:105-111` và `shadow.wgsl:136-138` dùng `position.xy`, vẫn là tâm pixel khi không có sample shading;
`rect.wgsl` nội suy `local` tại tâm pixel. MSAA chỉ khác ở pixel mà **cạnh hình học** cắt qua: UI hôm nay không có, lưới
của WP-PATH thì có.

## 3. Thiết kế

### 3.1 Cấu hình: `Msaa { Off, X4 }`, mặc định `Off`

```rust
// graphics/msaa.rs: không có kiểu wgpu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Msaa { #[default] Off, X4 }
impl Msaa { pub(crate) const fn samples(self) -> u32; }  // 1 | 4
// OffscreenConfig, HeadlessConfig, WindowConfig:
//   pub msaa: Msaa    và    pub const fn with_msaa(self, msaa: Msaa) -> Self
```

| Lựa chọn mặc định | Được | Mất |
|---|---|---|
| **`Off` (khuyến nghị)** | Đúng hệt `main`; 0 byte, 0 ms; 0 golden đổi | Path của WP-PATH răng cưa tới khi ứng dụng bật |
| `X4` | Path mượt ngay | +31,64/+56,25 MiB mỗi cửa sổ, kể cả UI không có path, mà ảnh **không** khác (82/82 giống); clip hỏng trên llvmpipe |
| Tự động theo nhu cầu | Cả hai cái được | Chưa có primitive nào cần nó trong WP này; thuộc WP-PATH (mục 8) |

**Chỉ 1 và 4.** WebGPU Core bảo đảm 4x và resolve cho `Rgba8UnormSrgb`/`Bgra8UnormSrgb`
(`wgpu-types-31.0.1/src/texture/format.rs:930-967`). 2x/8x đòi `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` (ngoài Core)
và llvmpipe không có (đo). Kiểu liệt kê thay cho `u32` để giá trị sai không dựng được; `#[non_exhaustive]` chừa chỗ.

### 3.2 Adapter không hỗ trợ 4x

Hàm thuần `msaa_supported(flags: wgpu::TextureFormatFeatureFlags) -> bool` (nội bộ `gpu`) = có cả `MULTISAMPLE_X4` và
`MULTISAMPLE_RESOLVE`; hỏi `adapter.get_texture_format_features(format)` một lần khi tạo bộ vẽ, với định dạng đích thật
(cửa sổ có thể chọn định dạng không sRGB). Bật `X4` mà không hỗ trợ ⇒ `Err(Error::Unsupported(String))` (biến thể mới,
cộng thêm) nêu tên adapter và định dạng; không panic, không âm thầm vẽ 1 mẫu. Ứng dụng tự thử lại với `Off`. `Off` không
hỏi gì.

Phân biệt: **không hỗ trợ** (biết lúc tạo) là lỗi; **thiếu ngân sách** (đổi theo khung) là hạ xuống 1 mẫu và đếm.

### 3.3 `MsaaAttachment`: một ô tạm của pool

- `TargetKind::MsaaAttachment`; `TargetDesc::msaa(size, format)`: `TargetFormat::Output` mang số byte mỗi pixel thật của
  đích (7.1), `samples: 4`, `usage: ATTACHMENT`.
- Thêm cờ `TargetUsage::TRANSIENT` → `TextureUsages::TRANSIENT_ATTACHMENT`, chỉ đặt khi adapter báo
  `transient_saves_memory == Some(true)`: ở `Some(false)`/`None` cờ không đem lại gì mà thêm ràng buộc. Byte vẫn tính đủ
  (QĐ-10).
- Một `TargetId` cho mỗi **cỡ khác nhau** trong khung; các pass cùng cỡ dùng lần lượt cùng một attachment (mỗi pass
  `Clear` rồi `Discard` nên không cần nội dung cũ). M viewport cùng cỡ ⇒ một attachment, không phải M.
- Vòng đời: `acquire` ngay sau khi chọn số mẫu, trước `choose_path` (3.5), `InUse` tới sau submit, `end_frame` xử như
  mọi ô tạm (3.7).

Giữ 1 mẫu: `R`, texture viewport, đích offscreen, swapchain, staging `PostMultiplied` (đều là **đích resolve**), texture
ứng dụng, atlas (nguồn lấy mẫu).

### 3.4 Luật của `FramePlan`

| Luật | Hôm nay | Sau b1 |
|---|---|---|
| K6 resolve | đích `samples > 1`, resolve 1 mẫu, cùng cỡ, cùng định dạng, `ATTACHMENT` | giữ nguyên |
| K7 đích `Draw` | `samples == 1` | `samples ∈ {1, 4}` |
| K10 target tạm | phải được ghi và được đọc | `samples > 1`: phải có ít nhất một pass resolve từ nó (thay cho ghi và đọc); 1 mẫu: như cũ |
| **K13 (mới)** | — | Pass có đích `samples > 1`: `Load::Clear`, `Store::Discard`, `resolve_to = Some`; target nhiều mẫu không xuất hiện trong `reads`/`Copy`, không có `SAMPLED`/`COPY_*` |
| K4 `Load` không nội dung | — | giữ; tự chặn `Load` trên attachment đã `Discard` |

wgpu-core kiểm phần lớn điều này lúc encode (`command/render.rs:1622-1651`, `:1874-1933`), nhưng QĐ-7 đòi kiểm trên CPU
trước khi encode. Lỗi mới: `PlanErrorKind::MultisampleMisuse`. Đường lùi bản phát hành (`sealed_plan`, `draw.rs:456`):
pass viewport lỗi ⇒ bỏ viewport như nay; pass gốc lỗi ⇒ D **và 1 mẫu**, để kế hoạch lùi là kế hoạch đơn giản nhất.

**Khai báo bị từ chối (b5 fix1).** `declare` từ chối một target của kế hoạch 4 mẫu (hết `TargetId`, hay ô đã khai), dù là
attachment hay texture viewport ⇒ dựng lại kế hoạch **cả khung ở 1 mẫu**, `effects_degraded` = 1, và mọi kế hoạch còn lại của
khung cũng 1 mẫu (`Gpu::single_sample_plan`). Không pass nào được rơi riêng về 1 mẫu (I-8, I-9), và attachment không được chiếm id
làm mất một viewport mà `Off` vẽ. Chỉ kế hoạch 1 mẫu mới bỏ viewport khai không được (`viewports_skipped`), như `Off`.

### 3.5 Chọn số mẫu mỗi khung

Vị trí trong `draw_frame`, ngay trước `choose_path` (`draw.rs:411`):

```text
dựng lớp → damage → choose_samples → acquire + pin attachment → choose_path(samples) → sealed_plan → encode
```

`samples` đưa vào `choose_path` là **số mẫu hiệu lực của pass gốc**, tức sau khi đã chọn nhánh N1–N4, không phải cấu hình (I-9).
Trong WP này mọi pass của khung chung một số mẫu nên hai cách như nhau; với `Auto` của WP-PATH (3.10 ở đó) thì khác. Hàm thuần
`SampleChoice::samples` đổi nhánh thành số mẫu; bộ chọn nhận thẳng số đó (`FrameInput::samples`, b5 thay cho `msaa: bool`), vì
I-10 cần chính con số chứ không chỉ "nhiều mẫu hay không".

`choose_samples(&children, physical, live) -> u32`:

1. Cấu hình `Off` ⇒ 1, không đọc gì thêm.
2. Tính trước, chưa thả gì. Byte attachment là `TargetDesc::msaa(..).checked_bytes()` (`4·bpp·w·h`, 7.1) trên các cỡ
   khác nhau của khung (cửa sổ và viewport đã dựng); tràn số ⇒ nhánh N4.

   ```text
   giữ   = held_without_scene()          live  = instance của lớp chính (của viewport con đã ở pending_instance)
   R     = byte R đang giữ, 0 nếu Vắng   rảnh  = byte mọi ô rảnh của pool không bị pin, gồm attachment rảnh
   mới   = Σ byte attachment chưa có ô rảnh cùng khoá          đủ = Σ byte attachment của mọi cỡ

   N1. giữ + R + live + mới        ≤ trần ⇒ 4 mẫu, không thả gì
   N2. giữ − rảnh + R + live + đủ  ≤ trần ⇒ 4 mẫu, thả ô rảnh
   N3. giữ − rảnh + live + đủ      ≤ trần ⇒ 4 mẫu, thả ô rảnh rồi thả R
   N4. còn lại                            ⇒ cả khung 1 mẫu: GIỮ R và ô rảnh khác, chỉ thả attachment rảnh,
                                             effects_degraded += 1 (một lần mỗi khung)
   ```

3. Mọi phép so đi qua `Accounting::admission`, nên gồm cả `reserved_gpu` và `pending_instance`. Chỉ sau khi biết nhánh
   mới hành động, rồi `acquire` và pin attachment ngay. Thứ tự N1 → N2 → N3 là thang QĐ-4 bước 1 và 3; N4 là bước 5.
4. Mỗi khung vẽ quyết lại từ đầu. Không cần cơ chế thử lại của QĐ-15, vì phép kiểm là số học rẻ: O(v log v + k·p) với `v`
   pass được vẽ (viewport và lớp chính), `k` cỡ khác nhau, `p` ô của pool (tìm ô rảnh cùng khoá là quét thẳng mảng ô, như
   `PoolBook::acquire`). Số hạng `v log v` là khử trùng: người gọi sắp xếp danh sách cỡ rồi bỏ phần tử trùng liền nhau
   (`samples::distinct`), và `choose_samples` chỉ nhận mỗi cỡ một mô tả, tăng dần. **Điều kiện của b5 đã đạt:** b4 so từng đôi,
   tới `v(v − 1)/2` phép so. Đo số phép so khi `v` cỡ khác nhau hết (`distinct_sizes_do_not_cost_a_comparison_per_pair`):

   | `v` | so từng đôi | b5 |
   |---:|---:|---:|
   | 16 (lớp chính và 15 viewport, lớn nhất của bộ cảnh đo) | 120 | 135 |
   | 64 | 2.016 | 486 |
   | 1.000 | 499.500 | 11.317 |
   | 10.000 | 49.995.000 | 149.316 |

**Tiền đề của N1–N4 (I-11).** Bất đẳng thức chỉ đúng khi bốn điều sau giữ; b4 khẳng định từng điều:

| Tiền đề | Hiện trạng (đọc mã ở `2afadaa`) | Việc của b4 |
|---|---|---|
| Mọi tổng chống tràn | `Accounting::totals` và `PoolBook::bytes*` cộng bão hoà (`resource/mod.rs:329-341`, `book.rs:385`). `Σ` mới của `choose_samples` chưa có mã | `mới`, `đủ` cộng bằng `checked_add`; tràn ở bất kỳ phép nào ⇒ N4, như tràn của một attachment |
| `rảnh ≤ giữ` trước phép trừ | Đúng theo cấu trúc: ô rảnh ⊆ ô tạm (`bytes_transient`) ⊆ `held_without_scene` (`context.rs:575-579`) | Tính `rảnh` và `giữ` từ **cùng một** ảnh chụp sổ; `debug_assert!(rảnh <= giữ)`; không trừ bão hoà để che lệch |
| Cỡ khác 0 | Đã chặn trước: viewport `target.rs:44-47`, cửa sổ `surface.rs:201`, đích offscreen `checked_target_size`. `checked_bytes` của `0 × 1` là `Some(0)`, tức sổ **không** tự chặn | `debug_assert!` cỡ khác 0 khi dựng `TargetDesc::msaa` |
| Không ai khác xin chỗ giữa lúc so và lúc tạo | Đúng: mọi đường vẽ nhận `&mut Gpu`, `Accounting` thuộc **một** bộ vẽ và không có khoá hay luồng nào ghi nó (`resource/mod.rs`, tài liệu của `Accounting`). Không cần `reserve` riêng | Nếu về sau dựng lớp song song thì N1–N4 phải thành "lập kế hoạch → giữ chỗ cả nhóm → tạo"; ghi vào rustdoc của `choose_samples` |

Định dạng phải có cả 4 mẫu lẫn resolve: 3.2 đã đòi, kiểm một lần lúc tạo bộ vẽ.

**Số mẫu là một phần phiên bản nội dung của `R` (I-10).** `SceneMachine` hôm nay chỉ nhớ cỡ và `Vắng/Cũ/Hợp lệ`
(`retained/policy.rs:224-253`), không nhớ `R` được vẽ ở mấy mẫu. Phản ví dụ (tính): đích `2 × 1`, tam giác `(0; 0)`,
`(0,6; 0)`, `(0; 0,6)` trắng trên nền đen phủ đúng một trong bốn mẫu chuẩn và không phủ tâm, nên pixel đầu là 137 ở 4 mẫu
và 0 ở 1 mẫu. Khung đầu 4 mẫu; khung sau rơi vào N4 (1 mẫu, giữ `R`) và damage chỉ chạm pixel thứ hai: đường P hoặc C dùng
lại `R` cho 137, trái I-7. Chiều 1 → 4 cũng sai: `R` kẹt ở ảnh răng cưa chừng nào không có damage.

Hôm nay **chưa chạm được**: `PathCaps::default()` tắt P và C (`draw.rs:440`), nên mọi khung có `R` đi F, và F vẽ lại toàn bộ
bằng `Clear`. Lỗi sẽ lộ ngay khi E-D3b bật P hoặc C, vì ở N4 `choose_path` nhận `msaa = false`. Texture viewport **không** bị:
mỗi khung có viewport đều vẽ lại nội dung của nó, pool chỉ dùng lại texture chứ không dùng lại ảnh (`Load::Clear`). Cache
lớp về sau đã có "định dạng/số mẫu đích" trong `LayerKey` (ADR 0015 `:371`); `R` thì chưa. Làm ở b5:

- `SceneMachine` nhớ `content_samples`, ghi ở `finish` khi khung ghi vào `R`; là số mẫu của **pass gốc**.
- `select` nhận số mẫu của khung. Khác `content_samples` ⇒ coi `R` như Cũ: đi F, không P, không C. `R` vẫn giữ texture.
- Khung không đổi số mẫu: không thêm việc gì.

**Khi nào được thả `R`: chỉ ở nhánh N3, khi đã chắc là thả xong thì đủ chỗ.** Không dùng `Admit::admit` cho attachment:
hàm đó thả `R` cả khi từ chối (`admit.rs:170`, `NoFit` mà `R` góp vào phần thiếu). Luật ấy đúng cho primitive (QĐ-9.1:
thả `R` trước khi bỏ primitive), nhưng ở đây không primitive nào bị bỏ. Dùng nó thì mỗi khung thiếu chỗ sẽ thả `R`, hạ
xuống 1 mẫu, rồi `choose_path` thấy đủ chỗ và cấp `R` mới: tạo lại texture và gieo lại `R` mỗi khung. Vì không thả gì
trước khi chắc, không có trạng thái nào phải khôi phục. QĐ-4 cho phép lời gọi thất bại để lại mục đã đuổi (L2d), không
bắt buộc.

**Vì sao nhánh N4 có ảnh giống `Off` (I-7).** Sau N4, bộ vẽ giữ đúng những gì đã giữ trừ attachment rảnh, thứ `Off`
không có, nên `choose_path` so cùng số byte như `Off`. Nếu khung trước đi nhánh N3 thì `R` có thể Vắng trong khi `Off`
còn `R`: đường vẽ khác (D hoặc F), nhưng hai đường cho ảnh giống từng byte ở 1 mẫu
(`retained_frames_equal_direct_frames`, `offscreen/retained_tests.rs:128`). I-7 đòi cùng ảnh, không đòi cùng đường.

**Vì sao `acquire` đứng trước `choose_path`.** `choose_path` có thể cấp `R`, và khi thiếu chỗ nó thả mọi ô không bị pin
(`evict_idle`, `draw.rs:250`). Attachment chưa pin sẽ bị thả ở đó, chỗ của nó được giao cho `R`, rồi lần tạo attachment
sau đó vượt trần (I-5). Đã pin thì byte của nó nằm sẵn trong `bytes_transient`, nên `SceneRoom` đếm đúng mà không cần số
hạng riêng, và `R` vừa thả ở nhánh N3 không được cấp lại khi vẫn thiếu chỗ.

Cả khung chung một số mẫu: đơn giản, và tránh viewport này mượt viewport kia không. Lần vẽ lại vì atlas đầy đếm theo lần
vẽ sau, như `shadows` hôm nay.

**Không bỏ primitive vì MSAA.** Attachment rảnh của khung trước nằm trong `bytes_transient` nên thu hẹp chỗ lúc dựng.
Mở rộng bất biến của `gpu/admit.rs`: thứ tự thả là **attachment rảnh → ô rảnh khác → `R`**, đều trước khi bỏ bất kỳ
primitive, glyph, viewport nào. Điểm dễ sót: `Admit::room()` cắt trước chuỗi chữ dài theo chỗ đã tính lúc mở phiên, nên
phải thả và tính lại **trước** khi cắt. Khi không có attachment rảnh, số lần đọc giữ nguyên (bộ đếm `probe`).

Ghi chú cho E-D3b: khi có đường C (`caps.copy_only`), khung `a = 0` không vẽ gì nên không được **hành động** theo
`choose_samples`, nếu không có thể thả `R` (nhánh N3) vì một attachment không cần. Nhưng cũng không được bỏ qua hẳn (I-10):

- `content_samples` = 4: đi C, không cần attachment.
- `content_samples` = 1 mà cấu hình muốn pass gốc 4 mẫu (`X4`; hoặc `Auto` khi lớp gốc có path, WP-PATH): tính nhánh, không thả gì. N1 hoặc N2 ⇒ khung này đi F ở 4 mẫu; N3 hoặc N4 ⇒ đi C,
  ảnh vẫn 1 mẫu, `effects_degraded += 1`.

### 3.6 Tương tác

| Với | Cách làm |
|---|---|
| `R`, đường F | `R` 1 mẫu; pass gốc resolve vào `Persistent(Scene)`; `R` hợp lệ như thường vì resolve ghi toàn cỡ. Lệnh chép `R → Surface` không đổi |
| `R`, đường P | Tắt khi pass gốc vẽ ở 4 mẫu (`samples > 1` ⇒ F, I-9). Khi E-D3b có P mà muốn dùng ở 4 mẫu: attachment `Discard` không giữ nội dung cũ, nên P phải vẽ `R` vào attachment trước, hoặc giữ attachment (`Store`, +56,25 MiB sống mãi ở 1440p). Cộng với C-12, oracle sẽ đỏ trên llvmpipe. Để E-D3b quyết; mặc định P tắt |
| Viewport | Mỗi lớp viewport vẽ 4x rồi resolve vào texture của nó; blit trong lớp cha dùng biến thể 4x |
| Gradient, bóng, chữ | Không đổi shader. Không dùng `@interpolate(.., sample)` hay `sample_index`: chúng bật sample shading và làm sai `position.xy`. WP-PATH cũng phải giữ ràng buộc này |
| Đọc về offscreen | Đọc từ đích đã resolve, sau pass; đường chép không đổi |
| Headless/`TimeMode` | Chỉ truyền cấu hình. `T_IDLE` của attachment theo đồng hồ host như mọi ô pool |
| Cửa sổ | Swapchain không nhiều mẫu; resolve thẳng vào view của khung |
| `PostMultiplied` | Resolve vào staging (màu nhân trước) rồi mới chia alpha ở 1 mẫu: trung bình phải lấy trên màu nhân trước. `staging()` (`unpremultiply.rs:157`) trả `None` ⇒ `ResourceExhausted`: phải thả attachment rảnh cỡ cũ **trước** phép kiểm này |
| Định dạng không sRGB | Resolve trung bình giá trị đã mã hoá, mép path tối hơn. Trường hợp hiếm, chỉ ghi tài liệu |
| Web/wasm | Core có 4x. `transient_saves_memory` = `None` (`wgpu-31.0.1/src/backend/webgpu.rs:886`) ⇒ không xin cờ. Không thêm `Instant`, luồng hay `block_on` |
| Thời gian GPU | Cặp timestamp bao cả resolve vì resolve thuộc pass; số cặp không đổi |

### 3.7 Attachment rảnh qua khung

Trong khung: nhóm Khung, chỉ trần cứng. Cuối khung: pool xin `GpuLayer` giữ lại như mọi ô tạm (`N_IDLE = 2`, `T_IDLE =
1 s`). Thứ tự cắt: attachment nhiều mẫu **trước**, vì to nhất và không giữ nội dung; `R` luôn thắng.

| Hồ sơ (`GpuLayer`) | 1080p: MSAA 31,64 + `R` 7,91 | 1440p: MSAA 56,25 + `R` 14,06 |
|---|---|---|
| LowMemory 16 MiB | không giữ; tạo lại mỗi khung | không giữ |
| Balanced 64 MiB | không `R`: giữ; có `R`: giữ `R`, **tạo lại attachment** (sửa ở b5) | không `R`: giữ; có `R`: 70,31 > 64 ⇒ giữ `R`, tạo lại attachment |
| Performance 128 MiB | giữ | giữ |

**Sửa ở b5 (đo, `attachments_stay_between_frames_as_the_layer_quota_allows`).** Bản trước ghi Balanced 1080p có `R` "giữ cả hai
(39,55)", vì so tổng với trần của loại. Sổ không chia như vậy: `macon.viewport_pool` và `macon.scene_target` cùng trọng số, nên
khi `R` đã giữ 7,91 MiB, pool chỉ được `(64 − 7,91) / 2 = 28,05` MiB, nhỏ hơn 31,64. Attachment vì thế được tạo lại mỗi khung.
Luật đúng: giữ khi `attachment ≤ (trần − R) / 2` nếu có `R`, và `attachment ≤ trần` nếu không. Năm ô còn lại đúng như bảng.

`R` luôn thắng cả trong khung: attachment đang dùng trả phần đặt trước của nó cho sổ khi `R` xin chỗ, và cuối khung chỉ xin lại sau
mọi ô 1 mẫu (`PoolBook::unreserve_msaa`). Không có bước này thì sau một khung đổi cỡ, attachment đã đặt trước chiếm chỗ của `R` mãi.

Tạo lại mỗi khung hiện ở `targets_created` (+1 mỗi cỡ mỗi khung). Giá của `create_texture` 56,25 MiB trên RTX **chưa
kiểm**. Cửa sổ ẩn: `GpuLayer` về 0 nên attachment bị thả, đúng ý.

Các chỗ phải thả attachment rảnh trước khi từ chối: tạo texture ứng dụng (`texture_budget`, `with_texture_budget`,
`context.rs:591`, `:605`), staging (3.6), đích offscreen (`offscreen.rs:613`, đã thả mọi ô rảnh), `held_over_budget` của
cửa sổ (`surface.rs:266`, `:277`).

### 3.8 Pipeline theo số mẫu

Khoá = (loại pipeline, số mẫu); định dạng cố định theo bộ vẽ nên không vào khoá.

```rust
pub(super) struct PerSamples<T> { one: Option<T>, four: Option<T> }
impl<T> PerSamples<T> {
    pub(super) fn ensure(&mut self, samples: u32, create: impl FnOnce(u32) -> T) -> &T;
    pub(super) fn get(&self, samples: u32) -> Option<&T>;
}
```

- Sáu pipeline cảnh, tối đa 12 đối tượng; `Off` ⇒ tối đa 6 với mô tả giống hệt `main`.
- Bốn cái tạo sớm (hình, chữ, chữ màu, blit): với `X4` tạo cả hai biến thể lúc tạo bộ vẽ, vì đường hạ cần 1 mẫu. Hai
  cái lười (gradient, bóng): tạo biến thể khi lần đầu gặp.
- `encode_pass` nhận số mẫu từ mô tả đích trong **kế hoạch**, không đọc cấu hình.
- Các hàm `create_*_pipeline` thêm tham số `samples: u32` (khớp ADR 0013 R-5: WP-IMG dùng lại).

### 3.9 Scissor lọt ở llvmpipe 4 mẫu

Tái hiện bằng wgpu thuần (2.4) nên không phải lỗi engine; theo hiểu biết chung, scissor phải cắt theo pixel ở mọi số
mẫu (chưa tra điều khoản đặc tả). Chưa biết WARP, RTX và lavapipe của CI (`docs/research/offscreen-golden.md` ghi LLVM
22.1.2) có bị không.

**b0 đã đo (mục 10, CI run 49941845166 ở `2f20445`):** WARP và lavapipe LLVM 22.1.2 của CI **sạch**; chỉ llvmpipe cũ
của home1 (LLVM 15.0.7, Mesa 23.2.1) lọt. Điểm dừng dưới đây **không** kích hoạt. RTX chưa kiểm (#116).

- **b0 trả lời trước khi viết gì khác:** phép dò scissor chạy ở CI Linux và Windows/WARP.
- Phép dò viết bằng wgpu thuần, không gọi mã engine, ở một tệp `tests/common/scissor_probe.rs`; b0 nạp nó vào `src/`
  bằng `#[path]` (repo đã có mẫu), `tests/clip.rs` dùng qua `common`. Kết quả có ba giá trị: `Sạch`, `LọtĐãBiết` (chỉ
  một hàng trên, một cột trái), `Khác`.
- Adapter sạch: mọi test clip chạy ở cả `Off` và `X4`, đòi đúng. "Đúng" ở `X4` (b6 fix1) theo quy tắc nền đục của 6.3:
  pixel `Off` của cùng cảnh, cùng adapter, cùng lượt phải qua ngưỡng tuyệt đối, và pixel `X4` lệch nó tối đa một mã.
- Adapter lọt: test clip 4x được bỏ qua theo quy tắc dưới đây. Không nới dung sai chung.
- **Điểm dừng:** WARP hoặc RTX cũng lọt ⇒ dừng sau b0, báo PM. Hai đường tránh đã cân nhắc, không khuyến nghị khi chưa
  cần: cắt trong shader (đổi shader, thêm dữ liệu mỗi instance) và cắt quad trên CPU (đổi tham số SDF).
- Ứng dụng chạy trên llvmpipe (máy ảo, CI) bật `X4` sẽ thấy viền clip lem 1 pixel: ghi `SDK.md`.

**Trạng thái bỏ qua: đếm theo loại, không theo chuỗi con.** Giữ đúng cách của CI (`ci.yml:143-144`) và
`tests/common/mod.rs`:

| Dòng in ra | Nghĩa | Cổng merge |
|---|---|---|
| `SKIPPED:` (có dấu hai chấm ngay sau) | thiếu adapter hoặc font | **phải là 0** |
| `SKIPPED-CAPABILITY: msaa-scissor-leak ...` | adapter lọt scissor ở 4 mẫu, có tên | được phép, chỉ với các test clip 4x và chỉ khi đủ bằng chứng dưới đây |
| `SKIPPED-CAPABILITY:` khác, đã có trên `main` (vd. không có `TIMESTAMP_QUERY`) | như hôm nay | được phép, số dòng không tăng so với `main` |

Bằng chứng phải đi kèm mỗi lần bỏ qua `msaa-scissor-leak`. Điều 1, 2, 4 do chính test kiểm (thiếu thì test **đỏ**, không
bỏ qua); điều 3 do người chạy cổng kiểm trong log, thiếu thì lượt đó không tính là qua:

1. Phép dò chạy trong chính lượt đó, trên adapter cùng tên với bộ vẽ, và trả `LọtĐãBiết`. Không quyết theo tên adapter.
   Kết quả dò nhớ theo định danh adapter (tên, backend, vendor, device, driver), và mỗi bộ vẽ được đối chiếu trước khi
   dùng kết quả (b6 fix1).
   `Sạch` ⇒ test phải chạy thật; `Khác` ⇒ đỏ.
2. Dòng in ghi tên test, tên adapter và kết quả dò (số pixel lọt ở hàng trên, cột trái). Mỗi test in đúng một dòng, vì
   CI trừ số dòng này khỏi số test qua.
3. Test đi kèm `x4_scissor_leak_is_only_the_top_row_and_left_column` chạy và **qua** trong cùng lượt: vẽ đúng các cảnh
   bị bỏ qua ở `X4`, so với `Off`, đòi mọi pixel lệch > 1/255 nằm ở hàng/cột kề trên-trái của ô clip.
4. Mỗi test chạy phần `Off` và đòi đúng **trước** khi xét bỏ qua phần `X4`.

Báo cáo của b6 ghi số dòng `msaa-scissor-leak` kèm danh sách tên test cho từng adapter. Số dự kiến: ≤ 8 ở adapter lọt
(2.4: 7/8 test đỏ), 0 ở adapter sạch. Clip 4x coi là đã kiểm chỉ khi có ít nhất một adapter `Sạch` chạy thật (Q-M6).

**Ca cố ý đỏ: tách khỏi cổng merge.** b0 có hai test trên cùng phép dò:

- `scissor_probe_is_clean_or_the_known_leak`: chạy mặc định, thuộc cổng. Xanh với `Sạch` và `LọtĐãBiết`, đỏ với `Khác`.
  In một dòng `MEASURED msaa-scissor ...` (tên adapter, kết quả) thẳng vào `std::io::stderr()`: `cargo test` chỉ giữ lại
  đầu ra của `eprintln!`, nên dòng này hiện cả ở job Windows (chạy không có `--nocapture`).
- `scissor_is_exact_at_four_samples`: đòi `Sạch`, mang `#[ignore = "cố ý đỏ khi scissor lọt"]`. `cargo test` mặc định và
  mọi job CI **không** chạy nó. Chạy riêng, đúng một test, trong một lượt `remote-check.sh` riêng:

  ```sh
  MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --ignored --exact \
    gpu::msaa_probe_tests::scissor_is_exact_at_four_samples --nocapture
  ```

  Kết quả mong đợi ở home1: `REMOTE_EXIT` khác 0, log có `1 failed` và panic ở đúng dòng `assert` của scissor. Lỗi biên
  dịch, thiếu adapter hay `0 passed; 0 failed` (gõ sai tên) **không** tính là bằng chứng. Ghi log vào mục 10. Lượt này
  chứng minh phép kiểm biết đỏ; nó không phải cổng, và mã thoát của nó không gộp với lượt cổng.

## 4. Bất biến

- **I-1** `Off` ⇒ ảnh, mô tả pipeline, số pass, số submit, `targets_created`, byte giữ: **giống hệt `main`**. Một
  ngoại lệ có chủ đích: đích 8 B/px, byte viewport trong sổ tăng gấp đôi vì b1 sửa lỗi đếm thiếu (7.1).
- **I-2** Số pass và số submit không phụ thuộc số mẫu.
- **I-3** Mọi pass có đích nhiều mẫu: `Clear` + `Discard` + đúng một resolve; không ai đọc attachment.
- **I-4** Không texture nào ngoài `MsaaAttachment` có `samples > 1`.
- **I-5** Tổng byte giữ ≤ trần cứng ở mọi thời điểm tạo texture, kể cả giữa khung, với **mọi** định dạng đích mà bộ vẽ
  nhận; byte tính theo định dạng thật, không phải hằng 4 B/px (7.1). "Byte giữ" là byte danh nghĩa của tài nguyên bộ vẽ
  đang **sở hữu** theo sổ, không phải bộ nhớ GPU thật (7.1, "Trần này là trần của sổ").
- **I-6** Cùng ngân sách: khung mà `Off` vẽ đủ thì `X4` vẽ đủ; khung mà `Off` bỏ bớt thì `X4` không bỏ primitive, glyph hay
  viewport nào đứng trước primitive đầu tiên mà `Off` bỏ (PM chốt phương án (a), 2026-12-17, mục 10: khi thiếu chỗ cho một
  hình, `X4` thả texture viewport rảnh còn `Off` bỏ hình, nên `X4` có thể bỏ một glyph cuối mà `Off` vẽ được; đã đo 1 ca
  trong 516 ca trần ngân sách; sản phẩm chưa chạm tới vì số mẫu luôn 1 tới b6). **Ngoại lệ này đã hết (2026-12-25):** `Off` nay
  cũng thả texture viewport rảnh trước khi bỏ nội dung, nên `X4` bỏ đúng những gì `Off` bỏ.
- **I-7** Khung hạ xuống 1 mẫu có ảnh giống từng byte ảnh `Off`; `effects_degraded` tăng đúng 1; `R` đang giữ thì
  vẫn giữ (chỉ nhánh N3 của 3.5 thả `R` vì attachment).
- **I-8** Số mẫu của pipeline = số mẫu của đích trong kế hoạch.
- **I-9** Pass gốc vẽ ở 4 mẫu ⇒ không đi P. Xét theo số mẫu **hiệu lực của pass gốc** trong khung đó, không theo cấu hình (Q-M14):
  khung `X4` rơi vào N4 có pass gốc 1 mẫu, nên được đi P khi `R` cũng đã vẽ ở 1 mẫu; `R` còn ở 4 mẫu thì F (I-10).
- **I-10** Số mẫu là một phần phiên bản nội dung của `R`: khung có số mẫu khác số mẫu đã vẽ `R` thì vẽ lại toàn bộ (F hoặc
  D), không dùng lại pixel nào của `R` (3.5).
- **I-11** Tiền đề của N1–N4: mọi tổng chống tràn (tràn ⇒ 1 mẫu), `rảnh ≤ giữ` từ cùng một ảnh chụp sổ, cỡ khác 0, và chỉ một
  bên xin chỗ trong khung (3.5).

Mô hình tham chiếu: mở rộng hai mô hình CPU ngẫu nhiên của RT1-a (`gpu/plan/tests.rs`, `gpu/targets/tests.rs`)
với target 4 mẫu, K13, loại `MsaaAttachment` và thứ tự cắt; thêm mô hình thuần của `choose_samples` (ngân sách, cỡ,
`R`, ô rảnh ⇒ nhánh N1–N4, số mẫu, danh sách thả) so với mã thật.

## 5. Các bước (PR nhỏ, tuần tự trên làn L-DRAW)

Độ lớn là ước lượng dòng mã gồm test: S < 300, M 300–700, L > 700. Cổng chung mỗi bước: lệnh CI ở CLAUDE.md mục 2 chạy
trên home1 qua `remote-check.sh`, `generate_codemap --check`, 0 dòng `SKIPPED:`, và `SKIPPED-CAPABILITY:` chỉ theo 3.9;
cộng cột "Cổng riêng". Bước GPU của cổng chạy với `MACON_REQUIRE_GPU=1` và `--nocapture` để đếm được các dòng này, không
bao giờ dùng `--ignored`.

Ảnh A/B, golden và `tests/clip.rs` là test tích hợp, chỉ thấy API công khai. Vì vậy b3–b5 dùng test trong `src/` với bộ
đặt nội bộ, còn các bộ tích hợp chạy ở `X4` từ b6, khi cấu hình đã công khai.

| Bước | Nội dung và tệp | Test đỏ trước | Cổng riêng | Cỡ |
|---|---|---|---|---|
| **b0** | Dò adapter, không đổi sản phẩm. Mới `gpu/msaa_probe_tests.rs`, `tests/common/scissor_probe.rs`: khả năng định dạng, vị trí 4 mẫu, resolve sRGB (137/187/225 ± 1), scissor 4 mẫu | Không có mã để đỏ (test đặc tả adapter). Chứng minh phép kiểm biết đỏ: lượt chạy riêng `scissor_is_exact_at_four_samples` (`#[ignore]`) phải đỏ trên home1, ngoài cổng (3.9) | Kết quả CI Linux **và** WARP ghi vào mục 10. Điểm dừng 3.9 | S |
| **b1** | Byte theo định dạng thật (7.1: `book.rs`, `targets.rs`, `context.rs`, `draw.rs`, `retained/policy.rs`, `surface.rs`). Luật kế hoạch và sổ, CPU thuần: `gpu/plan.rs`, `gpu/targets/book.rs`, test của chúng; `TargetKind::MsaaAttachment`, `TargetDesc::msaa`, cờ `TRANSIENT`, K7/K10/K13, thứ tự cắt | `validate_accepts_a_resolved_multisampled_pass` (nay `AttachmentMismatch`), `validate_rejects_load_store_or_read_of_multisampled`, `idle_msaa_is_trimmed_before_viewports`; `output_bytes_follow_the_target_format` (CPU), `wide_format_viewport_respects_the_hard_budget` (GPU, `Off`) | A/B `Off` 82/82 và byte giữ không đổi ở 4 B/px; mô hình ngẫu nhiên RT1-a mở rộng qua; `validate_checks_resolve_targets` đổi đúng một khẳng định (`:362`, nay đòi K13 từ chối, `MultisampleMisuse`: sau b1 K7 nhận đích 4 mẫu, ca này bị từ chối vì `Store`; mục 10, b1, lệch 7), có lý do | M |
| **b2** | Tham số `samples` và `PerSamples`: `gpu/pipeline.rs`, `context.rs`, `paint.rs`, `shadow.rs`, `text_render.rs`, `targets.rs`, `draw.rs`. Chưa ai gọi với 4 | `per_samples_creates_each_variant_once`, `off_creates_only_single_sample_pipelines` (bộ đếm test) | **A/B 82/82 giống từng byte với `main`**; số pass, submit không đổi | M |
| **b3** | Vẽ 4x offscreen đường D, bật bằng bộ đặt nội bộ `cfg(test)`: `draw.rs` (`encode_pass` nhận view resolve), `targets.rs`. Khung có viewport hoặc `R` vẫn 1 mẫu cả khung tới b5 | `x4_draws_into_one_attachment_and_matches_off` (đỏ ở số attachment), `x4_keeps_passes_and_submits` | Giải thích 8 pixel lệch 2/255 và các lệch 1/255 ở 2.4 | M |
| **b4** | Ngân sách: `gpu/admit.rs` (thả attachment rảnh trước; `choose_samples` không đi qua `admit`, 3.5), `context.rs`, `choose_samples` trong `draw.rs`, `effects_degraded` ở `resource/mod.rs`, `profile.rs` | `a_short_budget_draws_single_sample_and_counts_once`, `idle_msaa_never_drops_a_primitive` (hình, glyph, chuỗi chữ dài), `hard_budget_is_never_exceeded_mid_frame`, `wide_format_attachment_respects_the_hard_budget` (7.1), `choose_samples_overflow_falls_back_to_one_sample` (CPU, I-11) | Mô hình `choose_samples`, gồm "nhánh N4 không thả `R`", vét cạn trần `−1`/`0`/`+1` quanh mỗi nhánh với cỡ trùng, ô bị pin, `reserved_gpu`, `pending_instance` (I-11); test ngân sách hiện có không đổi số; A/B `Off` 82/82 | L |
| **b5** | Viewport và `R`: attachment theo cỡ, F resolve vào `R`, `acquire` trước `choose_path`, `choose_path` nhận số mẫu hiệu lực (`samples: u32`, 3.5); thả trước khi tạo texture ứng dụng; khử trùng mô tả attachment không còn là `v²` theo số viewport (3.5) | `same_size_viewports_share_one_attachment`, `x4_retained_equals_x4_direct`, `x4_never_takes_the_partial_path`, `scene_target_wins_the_layer_quota_over_idle_msaa`, `a_refused_attachment_keeps_the_scene_target`, `an_attachment_sheds_the_scene_only_when_that_is_enough` (6.5), `a_sample_change_never_reuses_the_scene_content`, `a_degraded_root_pass_may_take_the_partial_path` (CPU) và `four_to_one_samples_redraws_everything` (GPU) (6.5) | Bảng 3.7 kiểm bằng `targets_created`; một submit mỗi khung; A/B `Off` 82/82 | M |
| **b6** | API công khai offscreen và headless: mới `graphics/msaa.rs`, `offscreen.rs`, `headless.rs`, `error.rs`, `SDK.md`, CODEMAP. **Trường công khai `effects_degraded`** ở `Diagnostics` (tích luỹ, `resource/mod.rs`) và `FrameStats` (của lần thử, `profile.rs`), nối từ bộ đếm nội bộ của b4 (C-2, Q-M8; PM, 2026-12-17). Golden, `rt1_ab`, `tests/clip.rs` chạy thêm ở `X4` | `unsupported_format_is_a_named_error` (hàm thuần), `msaa_defaults_to_off`, `effects_degraded_is_public_and_counts_each_frame_once` (API công khai: `X4` thiếu một byte, có viewport: `FrameStats` = 1 mỗi khung, `Diagnostics` cộng dồn; `Off`: 0), doctest | 17/17 golden GPU và 4/4 ca `gradient_*` qua ở `X4` với cùng tệp (6.1; `path_*` ngoài cổng), **0 tệp golden đổi**; clip theo 3.9; `check_boundaries`; đột biến MS-106 (6.4) bị bắt | M |
| **b7** | Cửa sổ và `PostMultiplied`: `gpu/surface.rs`, `unpremultiply.rs`, `platform/mod.rs`, `runtime/event.rs` | `post_multiplied_x4_matches_off`, `staging_releases_idle_msaa_before_refusing` | Cửa sổ chỉ tạo `Gpu` bằng định dạng đã có số byte (7.1), không có đường tính byte riêng; A/B `Off` 82/82; xem tay một cửa sổ thật (cùng nợ #116) | M |
| **b8** | Ngẫu nhiên GPU ≥ 2.000 ca và kit đột biến | — | Mục 6.3, 6.4 | L |
| **b9** | Commit 1: quy tắc 7.3 (cách đo tải, quy tắc kết luận) và parser kèm test. Sau đó mới đo. `RELEASE_NOTES` (dòng "MSAA chưa có"), kết quả vào mục 10 | test của parser cho ba kết luận ở 7.3 | Mục 7; kết luận ABBA theo 7.3 | M |

`runtime/` hiện không nhập `graphics`. b7 chạy `check_boundaries.py` ngay khi `WindowConfig` dùng `Msaa`; nếu sinh vòng
module thì đặt kiểu ở `geometry` hoặc `resource` rồi xuất lại từ `graphics`.

**Phương án lùi.** b1, b2 vô hại khi dừng lại. Từ b3, `Off` là công tắc tắt toàn bộ. Nếu b5 gặp khó, có thể phát hành
`X4` chỉ cho khung không viewport, không `R`; khi đó PM phải sửa chữ ADR.

## 6. Kiểm chứng

### 6.1 Golden: 0 tệp dự kiến đổi

Mặc định `Off` nên 17 golden GPU và 8 golden CPU **không đổi tệp nào**. Cổng b6 chạy thêm ở `X4`, so với **cùng** tệp và
cùng dung sai, đúng 21 ca: **17 golden GPU** và **4 ca `gradient_*`** (ảnh GPU đối chiếu golden CPU). Bốn ca `path_*`
không thuộc cổng này: chưa có đường vẽ GPU nào để chạy ở `X4`, nên chúng thuộc WP-PATH, với tham chiếu theo mục 8.

| Golden | Dung sai | 4x so 1x (đo, llvmpipe) | Lý do (suy ra từ mã) |
|---|---:|---:|---|
| `shapes_1x`, `shapes_1_25x`, `shapes_1_5x` | 3 | 0 | SDF trong shader, quad phủ dư |
| `text_1x`, `text_1_5x`, `text_2x` | 3 | 0 | Lấy mẫu atlas, quad nguyên pixel |
| `viewport_1x` | 3 | 0 | Blit nguyên pixel; lớp con như trên |
| `emoji_1x`, `emoji_2x` | 3 | 0 | Atlas màu |
| `rtl_arabic_{100,125,150,200}` | 3 | 0 | Như chữ |
| `rtl_hebrew_{100,125,150,200}` | 3 | 0 | Như chữ |
| `gradient_*` (4, CPU, so với ảnh GPU) | 3 | 0 ở ảnh GPU | Hàm theo `position.xy` |
| `path_*` (4, CPU) | — | không có ảnh GPU | **Ngoài cổng b6**; thuộc WP-PATH |

**Quy trình nếu có ảnh đổi:** dừng; nộp ảnh cũ, ảnh mới, ảnh hiệu, số pixel và lệch lớn nhất, lý do cho **từng** ảnh;
**PM duyệt từng ảnh**; commit golden tách riêng. Không ai chạy `MACON_UPDATE_GOLDEN` trước khi được duyệt, và không nới
dung sai thay cho duyệt.

### 6.2 A/B khi 1 mẫu

`rt1_ab` (82 ảnh) trên `main` và trên nhánh, cùng máy, so SHA-256: **82/82 phải giống**, chạy ở b2, b4, b5, b7 và cây
cuối. Kèm so số pass, lô vẽ, `instance_bytes`, submit, `targets_created`, byte giữ. `X4` so với `Off` cùng cây: 82/82
trên adapter đã đo; adapter khác báo số, trần **một mã ở texel của đích** (texel chứa màu đã nhân alpha), không phải
1/255 của ảnh đọc về. Nền đục: texel là pixel của ảnh, nên trần trong ảnh là 1/255. Nền trong suốt: `read_back` chia
alpha, nên một mã texel có thể thành 2/255 trở lên trong ảnh (b3 đo tới 3/255); so theo quy tắc nền trong suốt của 6.3.

### 6.3 Ngẫu nhiên GPU và tham chiếu CPU

≥ 2.000 ca, hạt giống cố định: hình, gradient, bóng, chữ, viewport (0–4, cỡ trùng và khác), clip lồng, scale, ngân sách
(đủ, thiếu vừa, thiếu nhiều), cờ `R`. Mỗi ca vẽ `Off` và `X4`:

- đủ ngân sách: lệch tối đa **một mã ở texel** của đích, mỗi kênh; trên adapter lọt, trừ hàng/cột kề trên-trái của clip
  (đếm và in số pixel bị trừ). b3 chốt đơn vị này khi giải thích 8 pixel lệch 2/255 (mục 10). **Quy tắc theo nền** (6.2
  dùng cùng quy tắc): nền đục thì ảnh lệch ≤ 1/255; nền trong suốt thì `read_back` chia alpha, nên không áp trần 1/255
  lên ảnh mà kiểm hai pixel có thể do hai texel lệch tối đa một mã (`one_texel_code_apart` của
  `offscreen/msaa_tests.rs`); ảnh có thể lệch 2/255 hoặc hơn (b3 đo tới 3/255);
- hạ mẫu: giống từng byte `Off` (I-7), đúng bộ đếm;
- không primitive nào bị bỏ thêm (I-6).

Tham chiếu CPU cho **cạnh**: nửa mặt phẳng và tam giác, đếm mẫu trong 4 vị trí chuẩn (đơn vị 1/16 pixel: (6, 2),
(14, 6), (2, 10), (10, 14)), trung bình tuyến tính, mã hoá sRGB; dung sai 1/255. Đặt ở `graphics/golden_cpu.rs`
khi b8 viết bộ ngẫu nhiên này; WP-PATH dùng lại. Vị trí lấy theo hiểu biết về Vulkan/D3D.

**b0 chưa dùng tham chiếu CPU dùng chung** (sửa sau Codex b0 vòng 1). b0 kiểm bằng hằng khai báo tại chỗ: bảng vị trí
`STANDARD_POSITIONS` ở `gpu/msaa_probe_tests.rs`, so với vị trí dò từng mẫu trên adapter; mức resolve 1..4 mẫu
`SRGB_RESOLVE` (137/187/225/255), `UNORM_RESOLVE` (64/128/191/255) và dung sai `LEVEL_TOLERANCE` (1) ở
`tests/common/scissor_probe.rs`, tính tay (giá trị thực ghi trong comment). b8 đưa bảng vị trí và phép tính mức vào
`graphics/golden_cpu.rs`, `msaa_probe_tests` chuyển sang dùng chúng và thêm một test đối chiếu các hằng của
`scissor_probe.rs` với phép tính đó. `scissor_probe.rs` vẫn giữ hằng riêng vì nó không gọi mã engine (3.9).

### 6.4 Đột biến (≥ 15; dự kiến 26)

Kit `changes/WP-MSAA-mutations/run.py` theo kit RT1 (chạy trên home1, cây không có `.git`): vá trong bộ nhớ, khớp đúng
một lần, khôi phục ở `finally`, nền phải `PASS`, nhóm tiến trình riêng có timeout. `KILLED` chỉ khi panic ở dòng
`assert*!` của tệp oracle đã khai báo. Lỗi validation của wgpu có hai trường hợp (sửa sau Codex b2 vòng 1, khớp bộ phân
loại `classify` của kit):

- **lỗi thoát ra trực tiếp** (panic trong wgpu hay ở bộ xử lý lỗi chưa bắt, `debug_assert`/`unwrap` của engine, tức
  panic không nằm ở dòng `assert*!` của tệp oracle) là `INFRA_ERROR`, không tính là bắt được;
- **test bắt lỗi qua error scope** (vd. `with_frame_scopes`), nhận lỗi làm giá trị rồi thất bại ở `assert*!` của chính
  tệp oracle là `KILLED`: oracle đã khai trước rằng có lỗi validation là kết quả sai (MS-39, MS-40 của b2:
  `each_pipeline_builds_for_one_and_four_samples` đòi `assert_eq!(error, None, ..)`).

| # | Đột biến | Oracle phải đỏ |
|---|---|---|
| MS-1 | K7 nhận mọi số mẫu | test kế hoạch: `samples = 2` |
| MS-2 | K10 miễn luôn target 1 mẫu | test kế hoạch: target tạm không ai đọc |
| MS-3 | K13 bỏ kiểm `Discard` | test kế hoạch: `Store` trên attachment |
| MS-4 | K13 bỏ kiểm resolve | test kế hoạch: attachment không resolve |
| MS-5 | K13 bỏ kiểm đọc | test kế hoạch: attachment trong `reads` |
| MS-6 | `TargetDesc::msaa` tính byte như 1 mẫu | 33.177.600 B ở 1080p |
| MS-7 | Thứ tự cắt: viewport trước attachment | `idle_msaa_is_trimmed_before_viewports` |
| MS-8 | Khoá pool bỏ `samples` | mô hình sổ: viewport nhận ô 4 mẫu |
| MS-9 | `choose_samples` quên cỡ viewport | `hard_budget_is_never_exceeded_mid_frame` |
| MS-10 | `choose_samples` đếm cỡ trùng M lần | hạ mẫu oan với M viewport cùng cỡ |
| MS-11 | Attachment rảnh không được thả khi dựng hình | `idle_msaa_never_drops_a_primitive` (hình) |
| MS-12 | `Admit::room()` cắt chữ trước khi thả | như trên (chuỗi chữ dài) |
| MS-13 | Hạ mẫu không đếm | `effects_degraded` = 1 |
| MS-14 | Đếm mỗi pass thay vì mỗi khung | `effects_degraded` = 1 với M viewport |
| MS-15 | Hạ mẫu nhưng vẫn tạo attachment | `targets_created`, byte giữ |
| MS-16 | `msaa: false` gửi bộ chọn đường | `x4_never_takes_the_partial_path` (năng lực P giả) |
| MS-17 | `acquire` attachment sau `choose_path` (chưa pin) | `R` được cấp, tổng giữ vượt trần |
| MS-18 | `Off` vẫn tạo pipeline 4x | `off_creates_only_single_sample_pipelines` |
| MS-19 | Không hỗ trợ mà vẫn trả `true` | `unsupported_format_is_a_named_error` |
| MS-20 | Staging từ chối trước khi thả attachment | `staging_releases_idle_msaa_before_refusing` |
| MS-21 | Byte đích lấy hằng 4 B/px thay vì định dạng thật | `wide_format_attachment_respects_the_hard_budget` |
| MS-22 | Nhánh N4 thả `R` (gọi `Admit::admit`) | `a_refused_attachment_keeps_the_scene_target` |
| MS-23 | Nhánh N3 không thả `R` | `an_attachment_sheds_the_scene_only_when_that_is_enough` |
| MS-24 | `select` bỏ qua `content_samples` | `a_sample_change_never_reuses_the_scene_content` |
| MS-25 | Tổng attachment của `choose_samples` cộng quấn vòng (`wrapping_add`) | `choose_samples_overflow_falls_back_to_one_sample` |
| MS-26 | `msaa` gửi bộ chọn đường lấy từ cấu hình thay vì số mẫu hiệu lực | `a_degraded_root_pass_may_take_the_partial_path`; sửa ở b5: test này chạy bộ chọn một mình, không thấy `draw.rs`, nên oracle là `four_to_one_samples_redraws_everything` (khung thứ ba phải đi P) |

Mã MS-27 đến MS-105 và MS-107 đến MS-133 là đột biến thêm của kit (`changes/WP-MSAA-mutations.md`). MS-44, MS-45 đã bỏ ở b5 và không dùng lại: chúng
bắt khung có viewport hoặc `R` vẽ 4 mẫu, nay là hành vi đúng. **MS-106 của
b6 (đã chạy):** trường công khai `effects_degraded` không được nối (`FrameStats` hoặc `Diagnostics` luôn 0), oracle
`effects_degraded_is_public_and_counts_each_frame_once`. b7, b7 fix1 thêm MS-134 đến MS-144.

**b8 (đã chạy, mục 10):** MS-145 đến MS-154, mỗi id một phép mới (điểm vá hay cách đổi chưa id nào dùng). Oracle là bộ
ngẫu nhiên `offscreen::msaa_random_tests::random_cases_match_off_within_one_texel_code`, ba test CPU của tham chiếu cạnh
(`graphics::golden_cpu`) và hai test dùng nó (`gpu::msaa_probe_tests`):

- bộ ngẫu nhiên: MS-145 nhánh N3 vẽ 1 mẫu (đổi số mẫu ở một nhánh); MS-146 nhánh N2 cũng thả `R`; MS-147 phép nhận chỗ khi
  `R` sống không thả ô rảnh nào (bỏ I-6 của `X4`); MS-148 hạ mẫu chỉ đếm khi khung có attachment của viewport;
- tham chiếu CPU: MS-149 mẫu 0 ở (2, 6) thay vì (6, 2); MS-150 resolve sRGB bằng trung bình trên mã; MS-151 đơn vị vị trí
  1/8 pixel; MS-154 mẫu nằm đúng trên cạnh tính là phủ (không bỏ ca hoà);
- vá chính bộ ngẫu nhiên: MS-152 vùng trừ rỗng, MS-153 vùng trừ dời xuống một hàng. Ở bộ ngẫu nhiên, hai phép này chỉ đỏ
  được trên adapter lọt scissor (home1, llvmpipe LLVM 15); trên adapter sạch (WARP, lavapipe của CI) bộ ngẫu nhiên không trừ
  gì nên chúng không đổi được kết quả. **Từ b8 fix1** kit biểu diễn điều kiện đó (`LEAK_ONLY` của `run.py`): lượt chạy bộ
  ngẫu nhiên trên MS-152, MS-153 đòi `KILLED` khi lượt nền của chính bộ ngẫu nhiên in kết quả dò `KnownLeak`, ghi
  `NOT_APPLICABLE` (không chạy, không làm lượt đỏ) khi in `Clean`, và `INFRA_ERROR` khi không đọc được; cả hai còn có oracle
  CPU không phụ thuộc adapter (`leak_zone_is_the_row_above_and_the_column_left_of_each_scissor`), nên lượt đầy đủ của kit trên
  adapter sạch vẫn bắt chúng.

**b8 fix1 (Codex b8 vòng 1):** MS-155 nửa mặt phẳng của tham chiếu CPU bỏ góc nằm trên đường cắt (oracle
`golden_cpu::half_planes_along_a_side_cover_the_whole_square`, mặt nạ tính tay); MS-156 vùng trừ rộng hơn (thêm hàng trên cùng
của scissor) và MS-157 bộ ngẫu nhiên tha mọi lệch trong vùng trừ: bộ ngẫu nhiên không bao giờ thấy hai phép này (vùng rộng hơn
hay ngoại lệ lỏng hơn chỉ tha thêm), nên oracle là test CPU của vùng trừ và của ngoại lệ
(`only_a_partial_cover_inside_the_zone_is_excused`).

Từ b8, MS-11, MS-22, MS-23 cũng dự đoán bộ ngẫu nhiên (khẳng định I-6, 6.5 `B = đủ − 1`, I-5 của nó). Đột biến thêm tiếp theo
lấy từ MS-158.

Đột biến chỉ bị lỗi thoát ra trực tiếp bắt (trường hợp đầu ở trên: lỗi validation không test nào bắt qua error scope,
vd. pipeline 1 mẫu trong pass 4 mẫu ở đường vẽ thật; hay `debug_assert` của engine) ghi là khoảng trống, như M-13/M-19
của RT1, không tính vào con số. Cùng lỗi đó mà oracle bắt qua error scope rồi đòi bằng `assert*!` (trường hợp sau) thì
tính là `KILLED`.

### 6.5 Có `R` mà thiếu chỗ cho attachment (b5)

Hai bộ vẽ offscreen có `with_retained_target(true)`, một `Off`, một `X4`, cùng danh sách vẽ, không viewport, không ô
rảnh. Khung 1 ở ngân sách rộng để cả hai có `R`; thả attachment rảnh của `X4`; đặt ngân sách `B`; vẽ tiếp ba khung. Với
`đủ = giữ + live + attachment` (chưa có `R`):

| Test | `B` | Đòi ở **mỗi** khung trong ba khung |
|---|---|---|
| `a_refused_attachment_keeps_the_scene_target` | `đủ − 1`: thả `R` vẫn thiếu 1 byte | ảnh `X4` giống từng byte `Off`; `effects_degraded` của khung = 1; `R` vẫn giữ, số lần cấp `R` không tăng, nhật ký `admit` không có `Shed`; cùng đường vẽ với `Off` |
| `an_attachment_sheds_the_scene_only_when_that_is_enough` | `đủ`: thả `R` thì vừa khít | 4 mẫu; `effects_degraded` = 0; `R` được thả trước khi tạo attachment và không được cấp lại; tổng giữ ≤ `B` |

Đỏ trước: tới hết b4, khung có `R` luôn vẽ 1 mẫu mà không thử, nên ca đầu đỏ ở `effects_degraded` (0 thay vì 1), ca sau
đỏ ở số mẫu. `B` lấy từ số thật của khung 1 và phải còn đủ cho `R` ở 1 mẫu (attachment 4x lớn hơn `R` bốn lần nên luôn
đúng). Bộ ngẫu nhiên 6.3 lặp hai điều kiện này trên cảnh có viewport và ô rảnh.

**Đổi số mẫu giữa hai khung (I-10, b5).**

- `a_sample_change_never_reuses_the_scene_content` (CPU, `retained/tests.rs`, năng lực P và C giả): `R` Hợp lệ vẽ ở 4 mẫu,
  khung sau 1 mẫu với damage nhỏ, rồi damage rỗng: đòi F ở cả hai; chiều 1 → 4 cũng vậy; không đổi số mẫu thì vẫn được P/C.
  Đỏ trước: mã hôm nay trả P và C. Mô hình tham chiếu ngẫu nhiên của `R` thêm trường số mẫu.
- `a_degraded_root_pass_may_take_the_partial_path` (CPU, cùng năng lực giả, I-9): cấu hình `X4`, ba khung liên tiếp damage nhỏ, ngân
  sách cho nhánh N1, N4, N4. Đòi F (pass gốc 4 mẫu), F (N4, nhưng `R` còn ở 4 mẫu), P (N4, `R` đã ở 1 mẫu). Đọc I-9 theo cấu hình thì
  khung thứ ba ra F, test đỏ (MS-26).
- `four_to_one_samples_redraws_everything` (GPU): khung 1 ở 4 mẫu, hạ ngân sách tới N4, khung 2 chỉ đổi một hình nhỏ; so từng
  byte với `Off`, và đòi `scene_seeds` tăng 1. Với năng lực thật của sản phẩm nó **xanh ngay từ đầu** ở phần F, vì mọi khung có
  `R` đi F. b5 chạy thêm ca bật năng lực P và C ở bản test: khung 2 vẫn phải F, khung 3 phải P; ca này đỏ với MS-24 và MS-26. Ảnh UI giống nhau ở 4 và 1 mẫu (2.4), nên ca phân biệt được bằng **ảnh** thuộc
  WP-PATH b5 (cần mép path).

### 6.6 Adapter

| Adapter | Chạy ở | Trong WP |
|---|---|---|
| llvmpipe LLVM 15.0.7 | home1 | mọi gate, ngẫu nhiên, đột biến; clip 4x theo nhánh "adapter lọt" (`msaa-scissor-leak`, 3.9) |
| lavapipe của CI | job `gpu-linux` | b0 đo: **sạch** (LLVM 22.1.2, mục 10); clip 4x chạy thật từ b6 |
| WARP | job `check` Windows | b0 đo: **sạch** (mục 10); bằng chứng clip 4x đầu tiên từ b6. Lệch SDF do snap đỉnh D3D có từ trước, không gán cho MSAA |
| RTX 5060 | tay | nợ #116 |
| Web | chỉ biên dịch | nợ như toàn repo |

## 7. Ngân sách và cách đo

### 7.1 Bộ nhớ (tính; kiểm bằng khẳng định số byte ở b1)

`byte = w × h × bpp × 4 mẫu`, `bpp` = số byte mỗi pixel của **định dạng thật** của đích.

**Lỗi có sẵn (đọc mã).** Pool tạo texture bằng định dạng thật (`targets.rs:251`, `format: self.format`) nhưng sổ đếm
hằng 4 B/px ở ba chỗ: `TargetFormat::Output` (`book.rs:52`), phép xin chỗ viewport (`draw.rs:970`), byte `R`
(`retained/policy.rs:56`). Đích offscreen (`Rgba8UnormSrgb`) và surface sRGB đều 4 B/px nên hôm nay không lộ. Surface
không có định dạng sRGB thì lấy định dạng đầu tiên (`surface.rs:81-87`), có thể là `Rgba16Float`, `Rgba16Unorm` hoặc
`Rgba16Snorm` (`wgpu-hal-31.0.1/src/vulkan/conv.rs:168-179`): 8 B/px, sổ đếm thiếu một nửa, trần cứng vỡ. Byte của
surface và staging đã tính đúng (`surface.rs:469`, `unpremultiply.rs:48`).

**Chốt: tính theo định dạng thật, sửa ở b1, trước khi có attachment nào** (ADR 0015 QĐ-7: "Byte theo định dạng và số
mẫu (QĐ-4), không 4 B/px cố định").

- `bpp` đọc một lần lúc tạo bộ vẽ bằng `format.block_copy_size(None)`, cùng hàm mà surface và staging đang dùng; đưa vào
  `TargetFormat::Output`. Ba chỗ trên, và attachment 4x, đều lấy byte từ `TargetDesc`; không còn hằng 4 nào cho đích.
- Định dạng không có số byte (`None`) ⇒ `Renderer::new` trả `Err(Error::Surface(..))` nêu tên định dạng, **trước** khi
  tạo texture nào; không lùi âm thầm về 4. Chín định dạng surface của backend Vulkan đều có số byte, nên đây là lưới an
  toàn.
- Không chọn cách từ chối mọi định dạng 8 B/px: cửa sổ đang chạy được ở `Off` sẽ hỏng, và viewport ở `Off` cũng cần sổ
  đúng.

**Ca sát trần, 8 B/px** (GPU, `src/gpu/`, `Gpu::new` nhận thẳng `Rgba16Float`; llvmpipe có 4x cho định dạng này, 2.4):

| Bước | Test | Ngân sách GPU | Đòi | Đỏ trước vì |
|---|---|---|---|---|
| b1 | `output_bytes_follow_the_target_format` | — | 1920 × 1080, 4 mẫu: 66.355.200 B ở 8 B/px, 33.177.600 B ở 4 B/px | sổ chỉ biết 4 B/px |
| b1 | `wide_format_viewport_respects_the_hard_budget` (`Off`) | phần giữ + instance + `8·w·h`, rồi bớt 1 byte | đủ: vẽ viewport; thiếu 1 byte: bỏ viewport, `viewports_skipped = 1` | `4·w·h` nên vẫn nhận |
| b4 | `wide_format_attachment_respects_the_hard_budget` (`X4`) | phần giữ + instance + `32·w·h`, rồi bớt 1 byte | đủ: 4 mẫu, `effects_degraded = 0`; thiếu 1 byte: 1 mẫu, `effects_degraded = 1`; cả hai: tổng giữ ≤ trần | chưa có `choose_samples`; sau đó MS-21 giữ test này |

Bảng dưới cho 4 B/px; 8 B/px thì nhân đôi (1440p: 112,5 MiB).

| Cỡ | Attachment 4x | Đích 1 mẫu cùng cỡ |
|---|---:|---:|
| 1920 × 1080 | 33.177.600 B = **31,64 MiB** | 7,91 MiB |
| 2560 × 1440 | 58.982.400 B = **56,25 MiB** | 14,06 MiB |
| 3840 × 2160 | 132.710.400 B = 126,56 MiB | 31,64 MiB |
| viewport 200 × 120 | 384.000 B = 0,37 MiB | 0,09 MiB |

**Trần này là trần của sổ, không phải của bộ nhớ GPU.** `ResourceBudget` đã ghi nó là ước tính tài nguyên engine tự quản
lý (`resource/mod.rs:29-48`). Hai phần nằm ngoài sổ:

- *Phụ trội của driver*: căn hàng, metadata MSAA, tiling. Không biết được từ wgpu.
- *Tài nguyên đã thả mà GPU chưa dùng xong*. Pool thả handle chứ không `destroy()` (`targets.rs:7-9`); wgpu giữ texture tới khi
  submit cuối dùng nó xong. Sổ của pool trừ byte **ngay** lúc thả. Texture của ứng dụng thì có trạng thái chờ này
  (`pending_release`, `resource/ledger.rs:83-84`), target của pool thì không (nợ G3 của RT1). Vì vậy "thả xong thì đủ chỗ" ở
  N2/N3 đúng theo sổ; trên GPU, đồ cũ và mới cùng tồn tại trong cửa sổ đó.

Cỡ của cửa sổ này (tính): khi attachment phải tạo lại mỗi khung (3.7: Balanced 1440p có `R`, mọi ca LowMemory), mỗi khung
đang bay giữ một bản. `FRAME_LATENCY = 2` (`surface.rs:26`), tức tới 3 khung nếu đếm như ước tính swapchain:
3 × 56,25 = **168,75 MiB** ở 1440p trong khi sổ ghi 56,25; 1080p là 94,92 so với 31,64. Offscreen chờ GPU mỗi `render` nên
gần như không có phần này. WP này **không** đổi định nghĩa trần; R-4 và Q-M13 xét hệ quả.

Hai số của ADR và `ENGINE-FX-PLAN.md` đúng cho cửa sổ. Tổng thật: `Σ 4·bpp·w·h` trên **mỗi cỡ khác nhau**. Một viewport
lớn gần bằng cửa sổ, cỡ lệch vài pixel ⇒ gấp đôi. Hạn mức `GpuLayer` (QĐ-12): bảng 3.7. `Off`: +0 byte.

### 7.2 Ngân sách

| Đại lượng | `Off` | `X4` | Cách đo |
|---|---|---|---|
| Ảnh | 82/82 giống `main` | 0 tệp golden đổi | 6.1, 6.2 |
| Số pass, submit | không đổi | không đổi | bộ đếm |
| Byte | +0 | đúng công thức 7.1 | `ResourceStats`, `transient_peak_bytes` |
| `targets_created` | không đổi | 0 mỗi khung khi giữ được, +1 mỗi cỡ khi không | `FrameStats` |
| `effects_degraded` | 0 | 1 mỗi khung bị hạ xuống 1 mẫu | `FrameStats`, `Diagnostics` (trường công khai từ b6) |
| CPU `render` p50 | ≤ +2 % so với `main`, kết luận theo ba mức của 7.3; "chưa đủ dữ liệu" không phải là đạt | báo số, không có ngưỡng | ABBA, hai lượt |
| GPU khung UI | không đổi | **≤ +0,1 ms trên RTX**: nợ #116, không tuyên bố đạt | `GpuTimings` trên RTX |

llvmpipe chỉ cho tỉ số (2.4). Nó tô bằng CPU nên không suy ra ms RTX từ đó.

### 7.3 ABBA: giữ ngưỡng, sửa cách đo tải

Quy tắc đăng ký ở `changes/WP-RT1-perf` giữ nguyên: 24 vòng, A B B A xen A', `NOISE = 0.03`, `LOAD = 1.0`
(`parse.py:44-45`). Vấn đề: "tải" là loadavg 1 phút lớn nhất của hai dòng `start`/`done`, đọc ngay sau lần chạy trước,
nên gồm chính bench (4 luồng llvmpipe). Lượt RT1-b: 24/24 vòng bị loại, tải nhỏ nhất 2,69. Suy ra: ngay cả máy rảnh, quy
tắc này cũng loại gần hết.

**Đề xuất (Q-M10), đăng ký trước khi đo, không áp ngược cho số RT1-b:**

```text
tải_ngoài(vòng) = (Δbusy của /proc/stat − ΔCPU của cây tiến trình bench) / Δt      [đơn vị: lõi]
```

- `busy` = tổng trừ `idle` và `iowait`, chia `CLK_TCK`; CPU của bench = `utime + stime` của các tiến trình con đã chờ
  xong (`times` của bash hoặc `RUSAGE_CHILDREN`), gồm cả luồng llvmpipe.
- Ngưỡng **vẫn 1,0**, ngưỡng nhiễu **vẫn 3 %**. Chỉ đổi đại lượng cho đúng ý ban đầu: tải của người khác. loadavg thô
  vẫn ghi vào log và báo cáo để so.
- Kiểm thước đo trước khi dùng: bench một mình trên máy rảnh ⇒ gần 0; thêm một tiến trình bận 1 lõi ⇒ khoảng 1,0; thêm
  hai ⇒ khoảng 2,0 và vòng bị loại. Không đạt thì không dùng.

**Quy tắc kết luận, đăng ký cùng commit với cách đo tải, trước lượt đo đầu tiên.** Hai con số 3 % và 2 % làm hai việc
khác nhau:

| | So cái gì | Dùng để |
|---|---|---|
| **3 %** (`NOISE`) | hai lần chạy **cùng nhãn** trong **một** vòng: khoảng cách giữa hai lần chia cho lần nhỏ hơn (`noisy`, `parse.py`) | loại vòng nhiễm, theo từng số đo. Không nói gì về nhanh hay chậm |
| **+2 %** (ngân sách) | **trung vị qua các vòng sạch** của chênh p50 mỗi vòng: `mean(A₁, A₂) / mean(B₁, B₂) − 1` | quyết A (nhánh, `Off`) có chậm hơn B (`main`) không |

- Vòng sạch = không nhiễm 3 % và `tải_ngoài < 1,0`.
- Số đo bị ràng buộc: p50 `render` của `overhead` ở bốn mức đo và của `viewports` ở M = 0, 4, 15 (bảy khoá `render:*`,
  `vp:render:M*` của `parse.py`). p95 và `encode` chỉ báo số.
- B = `main` ngay trước b1, SHA ghi lúc đăng ký. A = cây cuối, cấu hình `Off`.
- **Hai lượt** độc lập, mỗi lượt 24 vòng, số lượt định trước. Chỉ lượt hỏng dữ liệu (`PARSE_ERROR`) được chạy lại; mọi
  lượt đều được báo cáo.
- Một lượt **đủ phân giải** cho một số đo khi có ≥ 8 vòng sạch ở cả A/B lẫn A/A', và IQR của A/A' trên các vòng sạch nằm
  trọn trong ±2 %.

Kết luận cho từng số đo, xét từ trên xuống:

| Kết luận | Điều kiện | Merge |
|---|---|---|
| **KHÔNG ĐẠT** | cả hai lượt đủ phân giải và cả hai trung vị A/B > +2 %; hoặc cả hai lượt có ≥ 8 vòng sạch và trung vị A/B lớn hơn +2 % lẫn lớn hơn chênh lớn nhất của A/A' trong cùng lượt (hồi quy lớn, thấy được cả khi sàn nhiễu rộng) | dừng b9, tìm nguyên nhân, sửa rồi đo lại; không nới ngưỡng |
| **ĐẠT** | cả hai lượt đủ phân giải và cả hai trung vị A/B ≤ +2 % | được |
| **CHƯA ĐỦ DỮ LIỆU** | mọi trường hợp còn lại: ít hơn 8 vòng sạch, sàn A/A' rộng hơn ±2 %, hoặc hai lượt trái nhau | **không** ghi là "đạt". Merge chỉ bằng bằng chứng tất định dưới đây **và** PM duyệt rõ, như RT1-b; ghi nợ đo lại vào #116 |

- Kết luận chung là mức xấu nhất trong bảy số đo: KHÔNG ĐẠT, rồi CHƯA ĐỦ DỮ LIỆU, rồi ĐẠT.
- Bằng chứng tất định: A/B `Off` 82/82 giống từng byte, số pass, submit, `targets_created`, byte giữ, và mô tả pipeline
  giống `main` (I-1).
- Không lấy bảng chưa lọc thay cho bảng đã lọc.
- b2–b8 merge theo cổng riêng của chúng (bằng chứng tất định); ABBA chỉ chạy ở b9, trên cây cuối.

**home1 không phân giải 2 % khi bận.** Sàn A/A' của RT1-b, chưa lọc: `render` trung vị trong ±1,3 % nhưng IQR −4,2..+5,0
%; `render` cảnh viewport IQR −12,9..+12,5 %. Nên CHƯA ĐỦ DỮ LIỆU là kết quả dễ gặp ở home1,
và ABBA ở đó chủ yếu để phát hiện hồi quy lớn.

**Đăng ký b9 (2026-12-18, cùng commit với công cụ, TRƯỚC lượt đo đầu tiên và trước phép kiểm thước đo).**

- **B** = `d13ad55` (merge #140): commit liền trước merge của PR #141 (b1) trên `main`, tìm bằng
  `git log --first-parent origin/main`. Không có commit nào khác giữa `d13ad55` và `49444fd` (merge #141). So với `2afadaa`
  (merge #139, dùng làm "`main` trước b1" ở b5 fix1), `d13ad55` không đổi gì dưới `crates/`.
- **A** = `9e6ad9c` (`origin/main`, merge #150, sau b8), cấu hình mặc định `Off` (`frame_report` không đặt `Msaa`).
  `examples/frame_report.rs` và `Cargo.lock` của A và B giống hệt (`git diff d13ad55 9e6ad9c` chỉ thêm
  `examples/msaa_window.rs` trong `examples/`), nên khác với RT1, B không cần chép tệp nào từ A.
- Công cụ: `changes/WP-MSAA-perf/` (`prepare.sh` dựng cây ngoài repo; `run.sh` chế độ `abba` và `gauge`; `parse.py`;
  `test_parse.py`). Lịch, bench, `NOISE`, `LOAD` như `changes/WP-RT1-perf`; `changes/WP-RT1-perf` không đổi, số RT1-b
  không tính lại.
- **Cách đọc `tải_ngoài`** (`parse.py`): mỗi vòng hai ảnh chụp ghi bằng builtin của bash (không fork) ngay trước lần chạy
  đầu và ngay sau lần chạy cuối của vòng; `busy` = tám cột đầu của dòng `cpu` trừ `idle`, `iowait`; CPU của cây bench =
  `utime + stime + cutime + cstime` của chính shell `run.sh` (cột 14–17 của `/proc/<pid>/stat`); Δt từ `/proc/uptime`.
  Vòng bị loại vì tải khi `tải_ngoài ≥ 1,0`; loadavg 1 phút thô (lớn nhất của hai ảnh chụp, như RT1) chỉ in ra.
- **Chờ lúc bắt đầu**: như RT1, chờ loadavg 1 phút < 0,30 tối đa 30 phút; khác RT1, hết giờ chờ thì **vẫn đo** và ghi
  `LOAD_WAIT=timeout` (vòng nhiễm đã do `tải_ngoài` loại; bỏ cả lượt thì mất một trong hai lượt định trước).
- **Kiểm thước đo** (`MODE=gauge`, 6 vòng cùng lịch và cùng bench, k = 0 1 2 2 1 0 tiến trình bận một lõi, ghim lõi 0..k−1,
  ngoài 4 lõi của bench). Đạt khi **mọi** vòng nằm trong dải: k = 0 ⇒ `tải_ngoài` < 0,25; k = 1 ⇒ 0,75..1,25; k = 2 ⇒
  1,75..2,25 (nên vòng bị loại). Không đạt ⇒ không dùng đại lượng này, dừng và báo PM.
- **Diễn giải đã chốt trong mã** (chữ ở trên không nói rõ): "vòng sạch" tính riêng cho từng số đo và từng phép so (A/B
  và A/A'); "cả hai lượt có ≥ 8 vòng sạch" ở nhánh hồi quy lớn nghĩa là ≥ 8 ở cả A/B lẫn A/A'; "chênh lớn nhất của A/A'"
  là |chênh| lớn nhất trên các vòng sạch A/A' (bề rộng sàn về cả hai phía); IQR là phân vị 0,25 và 0,75 nội suy tuyến
  tính (hàm `quantile` của RT1); biên được nhận: trung vị A/B đúng +2 % là ĐẠT, IQR chạm đúng ±2 % là đủ phân giải.
- Mỗi kết luận có ca tính tay trong `test_parse.py` (hàm thuần và log đầy đủ 24 vòng × 2 lượt). Lượt thứ nhất và thứ hai
  là hai lần gọi `remote-check.sh` riêng, mỗi lần dựng lại cả ba cây.

## 8. WP-PATH cần gì từ đây (chỉ giao diện)

- `create_*_pipeline(.., samples)` và `PerSamples`: thêm pipeline path là thêm một trường.
- Số mẫu thuộc **pass** trong kế hoạch, không phải biến toàn cục. WP-PATH có thể cho `choose_samples` nhận cờ "lớp có
  path" để khung và viewport không có path vẫn 1 mẫu: UI gần như không đổi ảnh (2.4) mà tiết kiệm toàn bộ 7.1. Khi đó
  mới nên xét mặc định `X4` (Q-M3). Đường vẽ của `R` khi đó theo số mẫu của pass gốc (I-9), không theo việc khung có path.
- Tham chiếu CPU 4 mẫu (6.3). Cổng "≤3/255" của `ENGINE-FX-PLAN.md:134` không đạt được với tham chiếu 16 điểm (C-13).
  Khuyến nghị: bật MSAA so với tham chiếu **cùng 4 vị trí**, ≤ 3/255; tắt MSAA có tham chiếu 1 mẫu riêng; golden 16 điểm
  giữ làm chuẩn nhìn mắt, kèm thống kê lệch.
- Chất lượng thật là 5 mức phủ, thấy được ở cạnh gần ngang/dọc. Nếu chủ dự án cần mịn hơn thì phải tính độ phủ trong
  shader, không phải tăng số mẫu (8x ngoài Core).
- Ràng buộc: không sample shading (3.6); clip của path vẫn là scissor nguyên pixel nên chịu C-12.

## 9. Rủi ro, câu hỏi, chưa kiểm

### 9.1 Rủi ro

| # | Rủi ro | Giảm |
|---|---|---|
| R-1 | Scissor lọt cả trên WARP hoặc phần cứng | b0 trước mọi mã; điểm dừng 3.9 |
| R-2 | home1 không làm bằng chứng clip 4x được | WARP ở CI, RTX; test lọt riêng để phát hiện nếu kiểu lọt đổi |
| R-3 | `main` đổi các tệp ở bảng 2.1 trước khi b1 bắt đầu (#136 đã merge, không đổi `crates/`) | b1 kiểm lại bảng 2.1 |
| R-4 | Tạo lại attachment mỗi khung (1440p Balanced có `R`; LowMemory) tốn CPU/driver, và có thể giữ tới 3 bản trên GPU cùng lúc (7.1: 168,75 MiB ở 1440p) ngoài sổ | đếm bằng `targets_created`; đo RTX; Q-M4, Q-M13 |
| R-5 | Bỏ primitive vì attachment rảnh | I-6, MS-11, MS-12, ngẫu nhiên có ngân sách thiếu |
| R-6 | Khung quanh ngưỡng ngân sách nhấp nháy 4x/1x | UI không thấy (ảnh gần như giống); path sẽ thấy ⇒ WP-PATH xem lại độ trễ khi lên lại 4x |
| R-7 | Người dùng bật `X4` cho UI, tốn bộ nhớ mà không được gì | mặc định `Off`, nói rõ trong `SDK.md` |

### 9.2 Câu hỏi

**Chủ dự án**

- **Q-M1** Mặc định bật hay tắt? **Khuyến nghị: tắt.** UI hiện tại giống từng byte ở 82/82 ảnh, trong khi bật tốn
  31,64–56,25 MiB mỗi cửa sổ (1080p–1440p).
- **Q-M2** Chỉ tắt/4x, hay cho chọn 2/4/8? **Khuyến nghị: chỉ tắt/4x.** 2x và 8x ngoài WebGPU Core.
- **Q-M3** Khi có WP-PATH, tự bật 4x riêng cho lớp có path rồi xét lại mặc định? **Khuyến nghị: có**, quyết ở kế hoạch
  WP-PATH.

**PM**

- **Q-M4** Giữ attachment rảnh qua khung theo chính sách pool, hay thả mỗi khung? **Khuyến nghị: giữ**, `R` ưu tiên.
- **Q-M5** Không hỗ trợ 4x: lỗi có tên hay lùi 1 mẫu? **Khuyến nghị: lỗi**, biến thể mới `Error::Unsupported`.
- **Q-M6** Chấp nhận bằng chứng clip 4x từ WARP/RTX khi llvmpipe lọt? **Khuyến nghị: có**, sau b0; không nới dung sai.
- **Q-M7** Merge trước khi có số RTX, như GRAD/SHADOW/RT1? **Khuyến nghị: có**, vì mặc định `Off`; nợ #116.
- **Q-M8** Thêm `effects_degraded` ở đây thay vì chờ WP-BLUR? **Khuyến nghị: có**, QĐ-3 đòi nó cho MSAA.
- **Q-M9** Tên `macon.viewport_pool`? **Khuyến nghị: giữ** tới WP-LAYER như RT1 Q-4.
- **Q-M10** Đổi đại lượng tải của ABBA theo 7.3? **Khuyến nghị: có**, ngưỡng giữ nguyên.
- **Q-M11** Công khai `WindowConfig::with_msaa` trong WP này? **Khuyến nghị: có** (b7).
- **Q-M12** Sửa cổng ≤3/255 của WP-PATH theo mục 8? **Khuyến nghị: có**, gom cùng các đề xuất sửa chữ ADR (C-6, C-7).
- **Q-M13** (mới, 2026-12-17) Giữ định nghĩa trần là byte theo sổ, và chấp nhận phần đang chờ GPU nằm ngoài nó (7.1)?
  **Khuyến nghị: có** ở WP này, ghi rõ trong rustdoc; đưa target vào sổ có `pending_release` là nợ G3 của RT1. Nếu cần trần
  gần bộ nhớ thật hơn mà chưa làm G3: ở cửa sổ, coi attachment tạo lại mỗi khung như `FRAME_LATENCY + 1` bản khi xét N1–N3.
- **Q-M14** (mới, 2026-12-17) I-9 đọc "MSAA bật" theo cấu hình hay theo số mẫu của khung? Với I-10, khung 1 mẫu trên `R` 1 mẫu
  đi P là đúng. **Khuyến nghị: theo số mẫu của khung**, E-D3b quyết khi có P; tới đó hai cách như nhau.

### 9.3 Chưa kiểm

| Điều | Kiểm ở |
|---|---|
| Scissor 4 mẫu trên RTX (WARP, lavapipe của CI: đã đo ở b0, sạch, mục 10) | #116 |
| Điều khoản đặc tả về scissor khi nhiều mẫu | chưa tra (b0 không tra được); không chặn vì WARP và lavapipe CI sạch |
| Resolve sRGB tuyến tính trên RTX, trình duyệt (WARP, lavapipe CI: đã đo ở b0, mục 10) | RTX: #116; web: nợ |
| Vị trí 4 mẫu chuẩn trên RTX (llvmpipe home1, lavapipe CI, WARP: đúng bảng chuẩn, mục 10) | #116 |
| Golden và A/B ở 4x: llvmpipe home1 **đã kiểm ở b6** (mục 10); WARP, lavapipe CI | CI khi PM đẩy b6 |
| Định dạng của surface có 4 mẫu và resolve không (`require_msaa` với định dạng thật) | **b7 đã nối** (`window_gpu`), kiểm bằng định dạng giả trên adapter phần mềm; surface thật: tay |
| Tám pixel lệch 2/255 và các lệch 1/255 của bộ bóng ngẫu nhiên: **đã giải thích ở b3** (mục 10). Các lệch 1/255 của `random_gradient_rects`, `blit_tint_below_one`, `retained_frames_equal_direct_frames` (có viewport hoặc `R`): **đã giải thích ở b5**, cùng nguyên nhân | xong (b5) |
| ms trên GPU thật; giá tạo lại 56,25 MiB mỗi khung | #116 |
| `TRANSIENT_ATTACHMENT` có giảm bộ nhớ thật trên desktop không | #116; sổ không dựa vào nó |
| Cửa sổ thật ở 4x, `PostMultiplied` thật | b7 có mã và test không cửa sổ; b7 fix1 thêm test quét nguồn cho điểm nối `platform` → `Renderer::new` (MS-144); **xem tay: `X4` thường đã xem 2026-12-17 (9.5); `PostMultiplied` chưa, đổi cỡ chưa kiểm chính thức: nợ #116 còn mở** (thủ tục ở mục 10, b7 fix1) |
| Surface thật chọn định dạng không sRGB hoặc 8 B/px | không có máy để thử; sổ và trần kiểm bằng `Gpu` dựng thẳng ở `Rgba16Float` (b1, b4) |
| Web: chạy thật trong trình duyệt | nợ chung của repo |
| Đường P với MSAA | E-D3b |
| Vòng module khi `runtime/` nhập `Msaa` | **b7: không có vòng** (`check_boundaries.py` qua; `graphics` không phụ thuộc `runtime`) |
| Cách đo tải 7.3 | **b9: đăng ký ở `120a335` trước khi đo; kiểm thước đo ĐẠT** (mục 10) |
| Bộ nhớ GPU thật khi attachment tạo lại mỗi khung, nhiều khung đang bay (7.1) | #116 |
| GPU hết bộ nhớ thật khi tạo attachment dù sổ còn chỗ: error scope làm hỏng khung, và khung sau thử lại y hệt. `R` có thời gian chờ (`RETRY_AFTER_FRAMES`), attachment chưa có gì tương đương | **đã chốt ở b4** như đề xuất (`AttachmentRetry`, mục 10): offscreen. Cửa sổ: **nối ở b7** (`surface::settle_frame`) |

### 9.4 Trả lời của PM (2026-12-16)

Các câu của PM được trả lời theo khuyến nghị; các câu của chủ dự án (Q-M1 đến Q-M3) khi đó còn chờ, kế hoạch tiếp tục
với khuyến nghị làm mặc định (đổi sau là rẻ vì mặc định chỉ là một hằng). Chủ dự án đã trả lời: 9.5.

- **Q-M4** Giữ attachment rảnh qua khung theo chính sách pool; `R` ưu tiên. **Q-M5** Không hỗ trợ 4x: lỗi có tên
  (`Error::Unsupported`), không lùi âm thầm. **Q-M6** Chấp nhận bằng chứng clip 4x từ WARP hoặc RTX khi llvmpipe lọt,
  chỉ sau b0; không nới dung sai; nếu WARP hoặc RTX cũng lọt thì dừng và báo PM.
- **Q-M7** Merge trước khi có số RTX (mặc định `Off`, nợ #116), kèm bằng chứng tất định: A/B 1 mẫu byte-exact với `main`
  và các bộ đếm. **Q-M8** Thêm `effects_degraded` ở WP này (QĐ-3 đòi); trường công khai vào b6 (PM, 2026-12-17). **Q-M9** Giữ tên `macon.viewport_pool` tới
  WP-LAYER.
- **Q-M10** Đổi đại lượng tải của ABBA theo 7.3 (ngưỡng +2 % giữ nguyên, không nới); sửa quy tắc phải được đăng ký và
  commit TRƯỚC khi đo. Phép so với +2 % và cách xử lý khi không đủ phân giải: 7.3. **Q-M11** Công khai
  `WindowConfig::with_msaa` ở b7. **Q-M12** Sửa cổng ≤3/255 của WP-PATH theo mục 8: gom với các đề xuất sửa chữ ADR chờ
  chủ dự án duyệt (C-6, C-7); không tự sửa ADR.

- **Chủ dự án** (2026-12-17, nhật ký PM ngoài repo, 22:21): duyệt khối quyết định MSAA Q-M1, Q-M2, Q-M3, Q-M11 và cho hoàn thành
  b8, b9; nợ GPU và cửa sổ thật giữ ở #116.
- **Q-M13** (PM, 2026-12-17): trần tính theo sổ (byte danh nghĩa đang sở hữu), phần tài nguyên đang chờ GPU nằm ngoài sổ: **có**; ghi rõ trong rustdoc.
  **Q-M14** (PM, 2026-12-17): I-9 đọc "MSAA bật" theo **số mẫu của khung**, không theo cấu hình: **có**. Làm rõ (PM xác nhận
  2026-12-17): với `Auto`, "của khung" là số mẫu **của pass gốc** sau khi chọn nhánh N1–N4.
  (Diễn giải của kế hoạch, không phải lời PM: khi các pass của một khung khác số mẫu, như ở `Auto`, "số mẫu của khung" là số mẫu của
  pass gốc, như `content_samples` của I-10.) Q-P19 của WP-PATH
  (cache lưới vượt 8 MiB khi chính khung đang vẽ cần nhiều hơn) là của chủ dự án; khuyến nghị có.

### 9.5 Quyết định của chủ dự án (2026-12-17)

Chủ dự án duyệt 2026-12-17, theo khuyến nghị ở 9.2:

- **Q-M1** Mặc định `Off`.
- **Q-M2** Chỉ `Off` và `X4`.
- **Q-M3** Engine không tự bật 4x trong WP-MSAA. Phần "4x chỉ ở pass có path" thuộc WP-PATH (Q-P3 ở đó, duyệt cùng ngày).
- **Q-M11** Công khai `WindowConfig::with_msaa` (đã có từ b7).
- Cho hoàn thành b8 và b9.
- **Nợ GPU thật và cửa sổ thật giữ mở ở #116.** Đã có tới nay (xem tay 2026-12-17, Windows 11, PM chuyển lại; GPU, driver,
  backend và scale không được ghi kèm): cửa sổ `X4` mở được, không lỗi, nhìn như `Off`; chênh `gpu_bytes_held` giữa `X4` và
  `Off` đúng bằng 600 × 300 × 4 B × 4 = 2.880.000 B, như kỳ vọng tính ở mục 10 (b7 fix1, bước 3). Còn thiếu: `PostMultiplied`
  chưa xem; đổi cỡ chưa kiểm chính thức; số đo trên GPU thật.

## 10. Lịch sử và kết quả

- 2026-12-16: bản đầu. Đọc RT1-b ở `d9707f2`; số đo ở 2.4 lấy từ bản vá trên `4f120e9`.
- 2026-12-16, fix1 (Codex vòng 1, "cần sửa", không có mục chặn). Năm mục đều đúng khi đối chiếu mã ở `5401a67`:
  1. Byte theo định dạng thật, sửa ở b1 cho mọi đích; định dạng không có số byte bị từ chối bằng lỗi có tên; ca 8 B/px
     sát trần (3.3, 3.5, I-5, 7.1, MS-21).
  2. Tính trước rồi mới thả: `R` chỉ bị thả khi chắc chắn đủ chỗ; hạ mẫu thì giữ `R`; `acquire` đứng trước `choose_path`
     (3.5, I-7, 6.5, MS-17, MS-22, MS-23).
  3. Trạng thái bỏ qua đếm theo loại, kèm bằng chứng; ca cố ý đỏ chạy riêng bằng `#[ignore]` (3.9, mục 5).
  4. Tách ngưỡng nhiễu 3 % khỏi ngân sách +2 %; ba kết luận, hai lượt; "chưa đủ dữ liệu" không phải là đạt (7.2, 7.3).
  5. Cổng golden của b6 là 21 ca; `path_*` thuộc WP-PATH (6.1).
- 2026-12-17, **b0: dò adapter** (nhánh `feat/wp-msaa-b0` từ `61563bf`, mã ở `512a01b`). Không đổi mã sản phẩm. Mới:
  `src/gpu/msaa_probe_tests.rs` (`#[cfg(test)] mod` trong `gpu/mod.rs`) và `tests/common/scissor_probe.rs` (wgpu
  thuần, nạp vào `msaa_probe_tests` bằng `#[path]`). Tệp dò cũng được khai báo trong `tests/common/mod.rs` để chắc nó
  biên dịch được ở test tích hợp ngay từ b0; chưa test tích hợp nào gọi nó (b6). `crates/` của `61563bf` trùng
  `5401a67` (`git diff` rỗng), nên số dòng của kế hoạch còn đúng; đã soát lại các dòng b0 dùng (`offscreen.rs:23`,
  `:651`, `draw.rs:439`, `:740`, `:817`, `surface.rs:81-87`, `ci.yml:143-144`).

  **Phép dò.** Mỗi adapter mà bộ vẽ offscreen có thể chọn (`force_fallback_adapter` bật rồi tắt, bỏ trùng theo tên và
  backend) in một dòng `MEASURED msaa-<phép dò> adapter="..." backend=...` thẳng vào stderr. Đỏ khi: `Rgba8UnormSrgb`
  hoặc `Bgra8UnormSrgb` thiếu 4 mẫu hay resolve; không định vị được mẫu (ngoài pixel, không đơn điệu, giá trị khác 0
  và 137 ± 1); resolve lệch quá ± 1; scissor 1 mẫu sai; scissor 4 mẫu `other`. Vị trí khác bảng chuẩn chỉ in
  `standard=no`. Scissor: 6 ô × 2 hình (tam giác lớn, hai tam giác phủ đích) = 12 cảnh 32 × 32, `Rgba8UnormSrgb`.

  | Phép dò (đo, home1, lượt `msaa-b0-r1-1217` và cổng `msaa-b0-gate-1217`) | llvmpipe (LLVM 15.0.7, 256 bits), Vulkan, Mesa 23.2.1 |
  |---|---|
  | Định dạng | `Rgba8UnormSrgb`, `Bgra8UnormSrgb`, `Rgba8Unorm`, `Bgra8Unorm`, `Rgba16Float`, `Rgb10a2Unorm`: đều `x4\|resolve`, không có x2/x8/x16; `transient_saves_memory=Some(false)` |
  | Vị trí 4 mẫu (1/16 pixel) | (6, 2), (14, 6), (2, 10), (10, 14): **đúng bảng chuẩn** |
  | Resolve, phủ 1/2/3/4 mẫu | `Rgba8UnormSrgb` và `Bgra8UnormSrgb`: 137/187/225/255 (trung bình tuyến tính); `Rgba8Unorm`: 64/128/191/255 |
  | Scissor 4 mẫu | **`known-leak`**: 102 pixel hàng trên, 52 cột trái, 8 góc; giá trị 187 (154 pixel), 137 (8 góc). 1 mẫu đúng cả 12 cảnh; ô ở gốc không lọt |

  Số lọt đúng bằng **mọi** pixel có thể lọt: mỗi hình 51 pixel hàng trên (10 + 1 + 20 + 6 + 14), 26 cột trái
  (6 + 1 + 9 + 10), 4 góc (ô chạm mép trái không có cột trái và góc), nhân 2 hình (tính). Khớp mục 2.4.

  **Cổng ở `512a01b`** (`msaa-b0-gate-1217`, `REMOTE_EXIT=0`): fmt, clippy `-D warnings`, `cargo doc` `-D warnings`,
  `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture` (37 khối `test result: ok`, 1.315 qua, 0 đỏ, 32
  bỏ qua `#[ignore]`), `check_boundaries`, 282 test của `tools/`, `generate_codemap --check`, `check_user_docs`, wasm32.
  `SKIPPED:` **0**. `SKIPPED-CAPABILITY:` 2: dòng VRAM của `tests/budget.rs` (có sẵn trên `main`) và đúng một dòng
  `msaa-scissor-leak` của `scissor_probe_is_clean_or_the_known_leak`, ghi tên test, adapter, số pixel lọt và bốn bằng
  chứng của 3.9. Bằng chứng 3 ở b0 là của phép dò: test đòi mọi pixel lệch của 12 cảnh nằm ở hàng/cột kề trên-trái;
  test cảnh engine `x4_scissor_leak_is_only_the_top_row_and_left_column` thuộc b6. A/B 82/82 không chạy lại: diff
  với `main` chỉ có test, `//!` của `gpu/mod.rs`, CODEMAP và tệp này.

  **Ca cố ý đỏ** (chạy riêng, mỗi lượt đúng một test, ngoài cổng; cổng không dùng `--ignored`):

  | Lượt | Lệnh | Kết quả |
  |---|---|---|
  | `msaa-b0-red-scissor-1217` | `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --ignored --exact gpu::msaa_probe_tests::scissor_is_exact_at_four_samples --nocapture` | `REMOTE_EXIT=101`, `0 passed; 1 failed`, panic ở `msaa_probe_tests.rs:410` (`assert_eq!` đòi `Clean`): `left: KnownLeak`, `right: Clean` |
  | `msaa-b0-red-resolve-1217` | như trên, test `gpu::msaa_probe_tests::srgb_resolve_averages_encoded_codes` (kỳ vọng sai: sRGB trung bình trên mã, 64/128/191) | `REMOTE_EXIT=101`, `0 passed; 1 failed`, panic ở `msaa_probe_tests.rs:298` (`assert!` của `check_resolve`): phủ 1/4 = 137, mong đợi 64 ± 1 |

  Kỳ vọng sai 138 thay cho 137 **không** làm đỏ được vì dung sai ± 1, nên ca resolve dùng mô hình sai (trung bình trên
  mã sRGB). Test CPU `classify_*` (thuộc cổng) cho thấy bộ phân loại từ chối clip lệch hẳn một pixel, lọt ở dưới/phải,
  và pixel thiếu phủ bên trong ô.

  **Đọc kết quả của CI** (sau khi PM đẩy). Lavapipe: job `gpu offscreen tests (ubuntu, lavapipe)`, bước "Test đơn vị
  cần font" (`--lib -- --nocapture`). WARP: job `check (windows-latest)`, bước `cargo test --workspace --locked` (không
  `--nocapture`; dòng vẫn hiện vì ghi thẳng stderr). Dòng cần đọc: `MEASURED msaa-format|msaa-positions|msaa-resolve|
  msaa-scissor`, rồi `PASS msaa-scissor-exact` (sạch) hoặc `SKIPPED-CAPABILITY: msaa-scissor-leak` (lọt đã biết). WARP
  `result=known-leak`: điểm dừng 3.9, báo PM. WARP `result=other`: job Windows đỏ ở
  `scissor_probe_is_clean_or_the_known_leak`, cũng dừng. Các dòng này **không** có trong bảng tóm tắt của bước "Không
  được xanh giả": bước đó chỉ đọc `gpu-test.log`, còn test của lib ghi vào `lib-test.log`. Vì cùng lý do, dòng
  `msaa-scissor-leak` của lib không bị trừ vào số test GPU qua; đúng vì test lib cũng không được cộng vào số đó.

  **Chưa kiểm sau b0** (cập nhật ở mục kết quả CI bên dưới): RTX (nợ #116, chạy tay cùng bộ test: adapter mặc định
  được dò riêng nếu khác adapter phần mềm); điều khoản đặc tả về scissor khi nhiều mẫu (không tra được trong lượt
  này); trình duyệt (nợ chung). WARP và lavapipe LLVM 22 của CI: **đã đo**, xem dưới.
- 2026-12-17, **b0: kết quả CI** ở đầu nhánh `2f20445`, GitHub Actions run 49941845166, mọi job xanh. Nguồn: dòng
  `MEASURED msaa-*` và `PASS msaa-scissor-exact` trong log của job `check (windows-latest)`, bước `Run cargo test
  --workspace --locked` (WARP, 00:35:15–00:35:16Z), và job `gpu offscreen tests (ubuntu, lavapipe)`, bước "Test đơn vị
  cần font (không được bỏ qua)" (00:33:31–00:33:32Z). Ở mỗi job chỉ một adapter được dò (adapter mặc định trùng adapter
  phần mềm, bỏ trùng). Job `check (ubuntu-latest)` không có adapter (`NOTE msaa-probe: no default adapter`), không đo.

  | Phép dò | llvmpipe LLVM 15.0.7, Mesa 23.2.1, Vulkan (home1, đo ở `512a01b`) | llvmpipe LLVM 22.1.2, Mesa 26.2.4, Vulkan (CI Linux) | WARP `Microsoft Basic Render Driver`, Dx12, `Cpu`, driver 10.0.26100.33648 (CI Windows) |
  |---|---|---|---|
  | Định dạng (cả 6 định dạng, cùng cờ) | `x4\|resolve` | `x4\|x8\|resolve` | `x2\|x4\|x8\|x16\|resolve` |
  | `transient_saves_memory` | `Some(false)` | `Some(false)` | `Some(false)` |
  | Vị trí 4 mẫu | đúng bảng chuẩn | đúng bảng chuẩn | đúng bảng chuẩn |
  | Resolve `Rgba8UnormSrgb`, `Bgra8UnormSrgb` (phủ 1..4) | 137/187/225/255 | 137/187/225/255 | 137/**188**/225/255: 188 nằm trong 187 ± 1, **đạt** |
  | Resolve `Rgba8Unorm` | 64/128/191/255 | 64/128/191/255 | 64/128/191/255 |
  | Scissor 4 mẫu, 12 cảnh | **`known-leak`** (102 hàng trên, 52 cột trái, 8 góc) | **`clean`**, 0 pixel lọt, `PASS msaa-scissor-exact` | **`clean`**, 0 pixel lọt, `PASS msaa-scissor-exact` |

  Giá trị thực của 2/4 mẫu là 187,52 (tính), nên 188 của WARP là làm tròn khác, không phải mô hình khác.

  **Kết luận.** Scissor lọt ở 4 mẫu chỉ có ở llvmpipe cũ (Mesa 23.2.1, LLVM 15.0.7) của home1; WARP và lavapipe mới
  của CI sạch. Điểm dừng 3.9 (WARP hoặc RTX cũng lọt) **không** kích hoạt; điều kiện bắt đầu b1 (có kết quả WARP) đã
  đủ. Hệ quả cho kế hoạch, theo
  3.9 đã chốt, không đổi quy tắc:

  - Cổng `SKIPPED-CAPABILITY: msaa-scissor-leak` vẫn giữ, chỉ cho adapter mà phép dò trả `known-leak` trong chính lượt
    đó (hôm nay: llvmpipe LLVM 15 của home1). Không quyết theo tên adapter.
  - b6: `tests/clip.rs` ở `X4` trên home1 sẽ không đúng từng pixel. Mỗi test chạy và đòi đúng phần `Off` trước, rồi bỏ
    qua phần `X4` bằng đúng một dòng `msaa-scissor-leak` kèm bốn bằng chứng; test đi kèm
    `x4_scissor_leak_is_only_the_top_row_and_left_column` phải chạy và qua trong cùng lượt. Dự kiến ≤ 8 dòng trên home1,
    0 trên WARP và lavapipe CI. Phép dò trả `other` là đỏ, không bỏ qua.
  - Trên WARP và lavapipe CI, test clip `X4` chạy thật và phải đúng; đây là bằng chứng clip 4x (Q-M6: cần ít nhất một
    adapter `Sạch` chạy thật). Không nới dung sai chung.
  - RTX chưa kiểm (nợ #116). Nếu RTX lọt thì vẫn là điểm dừng 3.9, báo PM.
- 2026-12-17, **b0 fix1** (Codex b0 vòng 1: 1 mục chặn quy trình, 3 nên sửa, 2 nhỏ; đối chiếu mã ở `2f20445`):
  1. Bộ phân loại scissor chỉ loại pixel 255 rồi đếm mọi mức xám khác ở hàng trên/cột trái là lọt đã biết: đúng
     (`scissor_probe.rs:359`). Nay `classify_scene` nhận mức resolve của định dạng đích (`resolve_levels`) và chỉ nhận
     pixel lọt bằng mức 1..3 mẫu ± 1 (sRGB: 137/187/225); mức khác trả `Err`, phép dò ra `other`. Hằng resolve chuyển từ
     `msaa_probe_tests.rs` về `scissor_probe.rs` để hai nơi dùng chung. Dòng bằng chứng `msaa-scissor-leak` ghi thêm
     mức đã kiểm.
  2. Hạn chót của lần chờ đọc GPU (`wait_indefinitely`): **đã bao phủ, không đổi mã**. `test_gpu()` (`gpu/lock.rs:261`)
     gọi `guarded` (`:228`): watchdog bật ở pha chờ trước `lock_gpu`, chuyển sang pha chạy khi giữ khoá (`:237`), và
     sống tới khi guard bị huỷ ở cuối test. `watch` (`:172-202`) `abort()` khi pha chạy quá `TEST_DEADLINE_SECS` = 120 s
     (`:110`). Mọi lời gọi `render` (và `request_device`) của test dò nằm trong phạm vi guard; test không gọi `lock_gpu`
     lần nữa nên không cần `test_watchdog()`. Ghi điều này vào `//!` của `msaa_probe_tests.rs` và tài liệu `render`.
  3. `classify_scene(&[], ..)` trả `Ok`: đúng. Nay nhận cỡ đích `(width, height)` và trả `Err` khi số pixel khác
     `width × height` (rỗng, thiếu hàng, thiếu/thừa một pixel).
  4. Mục 6.3 sửa: b0 dùng hằng tại chỗ, tham chiếu CPU dùng chung vào `golden_cpu.rs` ở b8.
  5. Kết quả CI ghi ở mục trên; 3.9, 6.6, 9.3 cập nhật.

  **Đỏ trước** (mục 1, 3; lượt `msaab0-fix1-red-1217`, test mới trên mã cũ, gọi theo chữ ký cũ):
  `cargo test -p macon-engine --lib --locked -- gpu::msaa_probe_tests::classify_` ⇒ `REMOTE_EXIT=101`, `5 passed;
  2 failed`: `classify_rejects_a_leak_at_an_invalid_coverage_level` (hàng trên = 1 được nhận) và
  `classify_rejects_an_image_of_the_wrong_size` (0 pixel được nhận). Sau sửa (lượt `msaab0-fix1-green-1217`, clippy
  rồi `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- gpu::msaa_probe_tests --nocapture`):
  `REMOTE_EXIT=0`, 11 qua, 2 bỏ qua `#[ignore]`; home1 vẫn `known-leak` 102/52/8, giá trị 137 × 8, 187 × 154.

  **Ca cố ý đỏ chạy lại** ở `fba580a` (mã test giống đầu nhánh fix1):

  | Lượt | Test | Kết quả |
  |---|---|---|
  | `msaab0-fix1-red-scissor-1217` | `scissor_is_exact_at_four_samples` | `REMOTE_EXIT=101`, `0 passed; 1 failed`, panic ở `msaa_probe_tests.rs:414` (`assert_eq!` đòi `Clean`): `left: KnownLeak`, `right: Clean` |
  | `msaab0-fix1-red-resolve-1217` | `srgb_resolve_averages_encoded_codes` | `REMOTE_EXIT=101`, `0 passed; 1 failed`, panic ở `msaa_probe_tests.rs:300`: phủ 1/4 = 137, mong đợi 64 ± 1 |
- 2026-12-17, **b1: byte theo định dạng thật, luật kế hoạch và sổ** (nhánh `feat/wp-msaa-b1` từ `2afadaa`, chưa đẩy).

  | Commit | Nội dung |
  |---|---|
  | `7fb98b0` Count target bytes by the real output format | `TargetFormat::Output { bytes_per_pixel }`; `targets::output_format` (`block_copy_size(None)`, khối 1 × 1, nếu không thì `Error::Surface` nêu tên định dạng); `Gpu::new`/`with_health` trả `Result` và gọi `output_format` trước texture đầu tiên (atlas); `TargetPool` giữ định dạng; viewport (`draw.rs`, cả `frame_plan`) và `R` (`SceneMachine::new(format)`, `scene_bytes`) lấy byte từ `TargetDesc`; surface (`surface_estimate`, `surface.rs:470`) gọi thẳng `config.format.block_copy_size(None)`, không lấy từ `TargetDesc`, và không còn `unwrap_or(4)` (không có số byte thì `u64::MAX`); K7 so định dạng đích với định dạng của bộ vẽ |
  | `86dd507` Add multisample rules to the frame plan | `MSAA_SAMPLES`, `TargetUsage::TRANSIENT` (→ `TRANSIENT_ATTACHMENT`), `TargetDesc::msaa`, `TargetKind::MsaaAttachment`, `PlanErrorKind::MultisampleMisuse`; K7, K10, K13; mô hình tham chiếu và bộ sinh ngẫu nhiên của `plan/tests.rs` |
  | `a9e1607` Trim idle multisampled slots before other slots | khoá chọn ô bị cắt `(nhiều mẫu, idle, Reverse(since), ô)`; mô hình sổ cắt nhóm nhiều mẫu trước, khoá có attachment và 8 B/px |
  | `a298192` Point the RT1 kit K10 mutant at the split K10 rule | điểm vá M-32 của kit RT1 theo K10 mới (cùng nghĩa); self-test kit RT1 lại xanh |
  | `adc0970`, `a6bbcbe` | kit đột biến WP-MSAA và sửa MS-2/MS-30 sau lượt 1 (`changes/WP-MSAA-mutations.md`) |
  | `a52cfe2` Widen MSAA coverage of the plan tests | bộ sinh ngẫu nhiên thêm số mẫu 2/8, pass nhiều mẫu không resolve, pass vào `R` 4 mẫu; `assert!` trước `expect` trong `validate_accepts_a_resolved_multisampled_pass` |

  **Luật sau b1** (đọc mã `plan.rs`). Thứ tự kiểm: K1, K11, K5, K3, **K13 lấy mẫu** (target nhiều mẫu trong `reads`),
  K2, K4, K6, K7, **K13 thao tác** (pass vẽ vào target nhiều mẫu phải `Load::Clear`, `Store::Discard`,
  `resolve_to = Some`), K8, K9; K10 ở cuối. K7: `ATTACHMENT`, định dạng bằng định dạng đích, và số mẫu 1 (không
  `TRANSIENT`) hoặc 4 (usage chỉ trong `ATTACHMENT | TRANSIENT`); số mẫu khác bị từ chối. K10: target 1 mẫu phải được
  ghi và được đọc; target nhiều mẫu phải có ít nhất một pass resolve từ nó.

  **Lệch so với bảng 3.4** (không đổi ý, chỉ chỗ đặt luật; nêu để PM duyệt):
  1. "Không có `SAMPLED`/`COPY_*`" của K13 nằm ở K7 (`AttachmentMismatch`), để các ca K7 cũ giữ nguyên loại lỗi.
  2. K13 tách hai nửa: lấy mẫu đứng trước K2 (đọc attachment là K13, không phải `ReadBeforeWrite`), thao tác đứng sau
     K7. Target nhiều mẫu làm nguồn hay đích `Copy` vẫn là K8 như trước (`validate_checks_copies` không đổi).
  3. `Load` trên attachment tạm là K4 (nó không bao giờ có nội dung, như 3.4 đoán); `Load` trên `R` 4 mẫu có nội dung là
     K13.
  4. Luật thêm: `TRANSIENT` chỉ hợp lệ trên target nhiều mẫu (K7). Chọn đặt cờ theo `transient_saves_memory` là việc
     của b3.
  5. `output_format` từ chối cả định dạng nén (`block_dimensions() != (1, 1)`: số của `block_copy_size` là byte mỗi
     khối), không chỉ `None`.
  6. `Gpu::new`/`with_health` (nội bộ, `pub(crate)`) trả `Result`; `Renderer::new` tạo `Gpu` trước
     `PostMultipliedOutput` để định dạng bị từ chối trước mọi texture.
  7. Hàng b1 của mục 5 ghi `validate_checks_resolve_targets` `:357` "nay đòi K7 từ chối". Sau b1, K7 nhận đích 4 mẫu,
     nên ca đó (pass `Store` vào đích 4 mẫu, resolve vào viewport) bị **K13** từ chối: khẳng định đổi từ
     `AttachmentMismatch` sang `MultisampleMisuse`, comment ghi lý do. Các dòng khác của test chỉ đổi cơ học (thêm
     tham số định dạng cho `TargetDesc::viewport`).

  **Đỏ trước** (home1; mỗi lượt là mã của commit cha cộng đúng test mới, trong worktree tạm, lệnh qua
  `remote-check.sh`):

  | Lượt | Cây | Lệnh | Kết quả |
  |---|---|---|---|
  | `msaab1-red-wide2-1217` | `2afadaa` + `gpu/format_tests.rs` (gọi `Gpu::new` theo chữ ký cũ) | `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --exact gpu::format_tests::wide_format_viewport_respects_the_hard_budget --nocapture` | `REMOTE_EXIT=101`, `0 passed; 1 failed`: ca thiếu 1 byte, `left: 0`, `right: 1` ("thiếu 1 byte: viewport bị bỏ"): sổ đếm `4·w·h` nên vẫn nhận. Lượt trước đó `msaab1-red-wide-1217` (ca đủ chạy trước): panic "sổ đếm theo định dạng thật" `left: 512`, `right: 1024` |
  | `msaab1-red-bytes-1217` | `2afadaa` + test | `cargo test -p macon-engine --lib --locked -- --exact gpu::targets::tests::output_bytes_follow_the_target_format` | `REMOTE_EXIT=101`, 8 lỗi biên dịch, đều ở test mới: E0432 không có `output_format`, E0559 `TargetFormat::Output` không có trường `bytes_per_pixel`, E0061 `viewport`/`scene`/`scene_bytes` nhận 1 tham số |
  | `msaab1-red-accepts2-1217` | `7fb98b0` + test | `cargo test -p macon-engine --lib --locked -- --exact gpu::plan::tests::validate_accepts_a_resolved_multisampled_pass` | `REMOTE_EXIT=101`, `0 passed; 1 failed`: `PlanError { kind: AttachmentMismatch, pass: Some(0) }` |
  | `msaab1-red-k13-1217` | `7fb98b0` + test | `... -- --exact gpu::plan::tests::validate_rejects_load_store_or_read_of_multisampled` | `REMOTE_EXIT=101`, 7 lỗi biên dịch E0599: không có `TargetDesc::msaa`, `TargetKind::MsaaAttachment`, `PlanErrorKind::MultisampleMisuse` |
  | `msaab1-red-trim-1217` | `86dd507` (trước amend: `c7c2be9`) + test | `cargo test -p macon-engine --lib --locked -- --exact gpu::targets::tests::idle_msaa_is_trimmed_before_viewports gpu::plan::tests::arbitrary_plans_match_the_reference_checker --nocapture` | `REMOTE_EXIT=101`: `idle_msaa_is_trimmed_before_viewports` panic "viewport còn vừa hạn mức thì giữ" (sổ cắt viewport có idle lớn hơn). Lượt này cũng lộ lỗi chỉ số ở bộ đếm của `arbitrary_plans_match_the_reference_checker` (id chưa khai, K1); sửa bằng `get(..)` và gộp vào `86dd507` |

  **Xanh từng bước:** `msaab1-c1-green-1217` (fmt, clippy, `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib`:
  970 qua, 0 đỏ), `msaab1-c2-green2-1217` (107 qua ở `gpu::plan gpu::targets gpu::retained`; lượt trước đỏ clippy
  `needless_range_loop` ở mô hình), `msaab1-c3-green-1217` (108 qua), đều `REMOTE_EXIT=0`.

  **Mô hình ngẫu nhiên RT1-a** (lượt `msaab1-kit3-1217`, nền của kit): kế hoạch, 2.000 seed: `valid=612`, mọi loại lỗi
  có ca, `msaa_valid=291` (hợp lệ có attachment 4 mẫu), `wide_valid=90` (8 B/px), `odd_samples=102`, `unresolved=22`,
  `scene_load=4`, `scene_resolved=13` (ba số giữa đếm theo loại lỗi của cả kế hoạch, chưa theo pass bị từ chối; số
  theo pass ở b1 fix1). Sổ, 400.000 thao tác: khoá có attachment 4 mẫu và 8 B/px,
  `msaa_trimmed_first=1007`.

  **Kit đột biến** (`changes/WP-MSAA-mutations.md`): 18 đột biến (MS-1–MS-8, MS-21, MS-24–MS-32; ba mã MS-24–MS-26 của
  kit trùng mã của 6.4 nên nay là MS-33–MS-35, xem b1 fix1). Lượt cuối
  `msaab1-kit3-1217` ở `a6bbcbe`: nền 11/11 `PASS`, **30/30 lần chạy oracle `KILLED`**, `KIT_STATUS=0`. Lượt 1 có 4
  `SURVIVED` (bộ sinh ngẫu nhiên thiếu ca, đã bổ sung) và 2 `INFRA_ERROR` (panic chỉ số `plan.rs:535` khi K10 bị tắt);
  MS-30 bản đầu (`false`) chỉ lộ bằng panic đó, là khoảng trống, đã thay bằng đột biến quan sát được.

  **A/B `Off`** (`tests/offscreen/rt1_ab.rs`, `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen
  rt1_ab -- --ignored --nocapture --test-threads=1` rồi `sha256sum target/tmp/rt1-ab/*`): `msaab1-ab-main-1217` trên
  `2afadaa`, `msaab1-ab-head-1217` trên `a6bbcbe`, cả hai `2 passed`, `REMOTE_EXIT=0`: **82/82 tệp giống từng SHA-256**
  (81 ảnh và `flood_first.err`).

  **API công khai.** `git diff 2afadaa` của `crates/` không thêm hay bớt dòng `pub` không giới hạn nào; trong
  `CODEMAP.json` chỉ mô-đun riêng `gpu` đổi (mục `pub(crate)`, số dòng). `FrameStats` không đổi. Byte ở 4 B/px không
  đổi: `TargetDesc` 4 B/px cho cùng số (`output_bytes_follow_the_target_format`, `target_bytes_follow_size_format_and_samples`),
  các test ngân sách hiện có không đổi số.

  **Cổng ở `a68b17f`** (`msaab1-gate-1217`, `REMOTE_EXIT=0`, log đọc nguyên, không lọc): fmt, clippy `-D warnings`,
  `cargo doc` `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture` (37 khối `test result:
  ok`, 1.323 qua, 0 đỏ, 32 bỏ qua `#[ignore]`), `check_boundaries`, 282 test của `tools/`, `generate_codemap --check`,
  `check_user_docs`, wasm32. `SKIPPED:` **0**; `SKIPPED-CAPABILITY:` 2, đều có sẵn: `msaa-scissor-leak` của
  `scissor_probe_is_clean_or_the_known_leak` (b0) và dòng VRAM của `tests/budget.rs`. Các dòng `error[E0639]` của log
  là doctest `compile_fail`; các dòng `panicked` là test `should_panic` hay `catch_unwind`. Sau `a68b17f` chỉ tài liệu
  này đổi.

  **Chưa kiểm sau b1:** surface 8 B/px thật (cửa sổ, cần adapter trả định dạng không sRGB; đường này chỉ có kiểm bằng
  hàm `output_format` và ca GPU offscreen `Rgba16Float`); `unpremultiply.rs` `staging_bytes` vẫn lùi `unwrap_or(4)`
  (ngoài danh sách tệp của b1; định dạng đến đó đã qua `output_format` nên không đạt tới nhánh lùi, sửa ở b7); RTX
  (nợ #116); cờ `TRANSIENT` chưa được đặt ở đâu (b3).
- 2026-12-17, **sửa kế hoạch theo phân tích thuật toán** (nguồn: Codex `gpt-6.1-sol`, reasoning xhigh, 2026-12-17, tệp
  `pm/macon-engine/results/codex-sol-algo-answer.md`, mục A; đó là suy luận của một mô hình, từng ý đã đối chiếu mã ở
  `2afadaa` và tính lại bằng Python cục bộ; không chạy cargo):
  1. **A1** (`R` giữ ảnh của số mẫu khác): **đúng với `R`**, chưa chạm được hôm nay vì P và C còn tắt; **không đúng** với
     texture viewport. Thêm I-10, test 6.5, MS-24, sửa ghi chú E-D3b ở 3.5. Tính lại: 137 so với 0, `R` 8 B, attachment 32 B.
  2. **A2** (trần sổ khác bộ nhớ GPU thật): **đúng**, là thiếu chữ chứ không phải lỗi thiết kế. Sửa I-5, 7.1, R-4; Q-M13.
  3. **A3** (tiền đề biên): đúng một phần. Tổng của `choose_samples` phải chống tràn và cần khẳng định `rảnh ≤ giữ`: thêm I-11,
     MS-25. Cỡ 0, định dạng thiếu resolve, nhiều bên cùng xin chỗ: mã hoặc kế hoạch **đã** chặn (3.2, 3.5).
  4. Chi phí chọn số mẫu là O(v + k·p), không phải O(số viewport) (3.5).

  **Phát hiện từ sol, PM chuyển cho agent b1 ở vòng fix** (mục 5 hàng b1 không đổi): `TargetDesc::checked_bytes` trả `Some(0)`
  cho cỡ 0, nên `TargetDesc::msaa` cần `debug_assert!` cỡ khác 0; rustdoc byte của sổ nên nói rõ là byte danh nghĩa đang sở hữu.
  Các điều kiện còn lại thuộc b4 (I-11) và b5 (I-10).
- 2026-12-17, **sửa sau review vòng 1 của bản sửa thuật toán** (Codex: không chặn). I-9 còn ghi theo cấu hình, trái Q-M14: **đúng**.
  Nay I-9, 3.5, 3.6 và mục 8 cùng xét số mẫu hiệu lực của pass gốc; thêm `a_degraded_root_pass_may_take_the_partial_path` (6.5, b5) và
  MS-26. Các mục còn lại của review thuộc WP-PATH.
- 2026-12-17, **b1 fix1** (Codex b1 vòng 1: không chặn, kết luận "cần sửa"; 4 nên sửa, 2 nhỏ; cộng phát hiện của sol mà
  PM giao cho b1). Đối chiếu mã ở `0300b5f`: sáu mục của review đều đúng, trừ một chi tiết của mục 5 (dưới).
  1. **K6 nhận đích resolve có `TRANSIENT`**: đúng. K6 chỉ đòi `ATTACHMENT`, còn K7 chỉ xét `pass.target`, nên đích resolve
     `ATTACHMENT | TRANSIENT | SAMPLED` lọt (K9 thấy `SAMPLED`, K10 thấy ghi rồi đọc). Nay K6 từ chối `TRANSIENT` ở đích
     resolve, lỗi `ResolveMismatch` như mọi usage sai khác của K6; mô hình tham chiếu cùng luật; bộ sinh ngẫu nhiên cho
     10 % đích resolve có `TRANSIENT`. Test hồi quy `validate_rejects_a_transient_resolve_target` (từ kế hoạch hợp lệ
     resolve vào viewport, chỉ thêm `TRANSIENT` vào mô tả viewport và ô pool); kit: MS-36. Đường encode b1 vẫn
     `resolve_target: None`, nên chưa có hệ quả lúc chạy. **Lệch thêm so với 3.4** (hàng K6 ghi "giữ nguyên"), nêu để PM
     duyệt: cùng ý với lệch 4 của b1 (target 1 mẫu không có `TRANSIENT`), nay áp cho cả đích resolve.
  2. **Bộ đếm của `arbitrary_plans_match_the_reference_checker`**: đúng, chúng xét loại lỗi của cả kế hoạch rồi tìm điều
     kiện ở bất kỳ pass hay khai báo nào. Nay chỉ đếm khi pass mà `PlanError.pass` chỉ là pass `Draw` có đúng nguyên nhân,
     và nguyên nhân đó tự nó đủ để luật từ chối: `odd_samples` (K7, số mẫu của đích ngoài {1, 4}); `unresolved` (K13 thao
     tác: đích nhiều mẫu, pass không lấy mẫu target nhiều mẫu nào nên không phải nửa lấy mẫu, `resolve_to = None`);
     `scene_load` (K13 thao tác vào `R` 4 mẫu, không lấy mẫu target nhiều mẫu, `Discard` và resolve đúng, nên chỉ còn
     `Load`); mới `transient_resolve` (K6: mọi điều kiện khác của K6 đúng, chỉ `TRANSIENT` sai). 2.000 seed:
     `valid=569`, mọi loại lỗi có ca, `msaa_valid=248`, `wide_valid=86`, `odd_samples=77` (cũ 102), `unresolved=22`,
     `scene_load=4`, `scene_resolved=11`, `transient_resolve=87`. Số khác lượt trước một phần vì bộ sinh có thêm một lần rút
     ngẫu nhiên (đích resolve có `TRANSIENT`), nên dòng seed lệch.
  3. **Self-test timeout của kit**: đúng (`test_timeout_kills_the_whole_group` vẫn xanh nếu chỉ tiến trình cha bị giết:
     nhánh bỏ chờ pipe trả về sau khoảng `DRAIN_TIMEOUT`). Nay con ghi pid của nó vào tệp, cha chờ tệp đó rồi mới in dòng
     đầu (con chắc chắn đã chạy trước timeout), test đòi con đã dừng (không còn, hoặc zombie) và thời gian dưới `timeout +
     DRAIN_TIMEOUT − 1`. Ca chờ pipe ngoài nhóm giữ phép đo thời gian.
  4. **Mã trùng MS-24/25/26**: đúng. Kit đổi sang MS-33/34/35 (số lớn nhất đã dùng: MS-26 ở 6.4, MS-32 ở kit, nên mã kế
     tiếp là MS-33); MS-36 là đột biến mới của mục 1. **Đối chiếu:** log của `msaab1-kit-1217`, `msaab1-kit2-1217`,
     `msaab1-kit3-1217` và mục b1 ở trên ghi MS-24/25/26 của kit, tức MS-33/34/35 nay (cùng điểm vá, cùng oracle);
     `run.py --report` đọc mã cũ thành mã mới (`RENAMED`). MS-24/25/26 ở 6.4 và ở mục sửa kế hoạch theo sol là đột biến
     của b4/b5. Self-test đòi id thêm của kit không có trong bảng 6.4 và lớn hơn mọi id của bảng.
  5. **MS-6**: mô tả trong kit sai (33.177.600 B là số 4 B/px), nay "8 B/px phải là 66.355.200 B". `targets/tests.rs:985`
     **không** sai: dòng đó đã đòi 66.355.200 (số 4 B/px là dòng 986), nên mã test không đổi. Hàng MS-6 của 6.4 ("33.177.600
     B ở 1080p") đúng vì định dạng mặc định 4 B/px.
  6. Hai mô tả sửa tại chỗ: hàng `7fb98b0` của bảng commit b1 (`surface_estimate` gọi thẳng `block_copy_size(None)`) và
     hàng b1 của mục 5 (`validate_checks_resolve_targets` `:362` đòi K13).
  7. **Sol**: `TargetDesc::msaa` có `debug_assert!` cỡ khác 0 (`checked_bytes` trả `Some(0)` cho cỡ 0); test
     `msaa_attachment_of_zero_size_is_a_programming_error` (chỉ bản debug; `catch_unwind` cho (0, 4), (4, 0), (0, 0)). Rustdoc
     của `TargetDesc::checked_bytes` và các hàm byte của sổ (`bytes`, `bytes_of`, `bytes_transient`, `held`): byte danh nghĩa
     của target pool đang sở hữu, không phải bộ nhớ GPU thật; tài nguyên đã thả mà GPU chưa dùng xong nằm ngoài sổ, ở cửa
     sổ tới 3 bản (I-5, 7.1).

  | Commit | Nội dung |
  |---|---|
  | `46be974` Reject transient resolve targets in the K6 rule | mục 1: K6, mô hình, bộ sinh, test hồi quy |
  | `fd7cdc9` Count plan model cases at the rejected pass | mục 2 |
  | `b984bb7` Assert a nonzero size for multisampled targets | mục 7, `debug_assert!` và test |
  | `f6aeed5` Document ledger bytes as nominal owned bytes | mục 7, rustdoc |
  | `735a79f` Give each MSAA kit mutant a single id | mục 4 |
  | `cda9076` Correct the MS-6 byte count in the MSAA kit | mục 5 |
  | `89e3d8a` Add the K6 transient mutant to the MSAA kit | MS-36 và oracle mới |
  | `a2743a7` Check that the kit timeout stops the child | mục 3 |
  | `9ffab48` Regenerate the codemap for the b1 fixes | CODEMAP (số dòng, 266 test đơn vị) |

  **Đỏ trước** (`msaab1-fix1-red-1217`, `0300b5f` cộng đúng hai test mới, mã cũ): `cargo test -p macon-engine --lib
  --locked -- --exact gpu::plan::tests::validate_rejects_a_transient_resolve_target
  gpu::targets::tests::msaa_attachment_of_zero_size_is_a_programming_error` ⇒ `REMOTE_EXIT=101`, `0 passed; 2 failed`:
  `plan/tests.rs:418` `left: Ok(Lifetimes { spans: [(0, 0), (0, 1)], peak_bytes: 640 })`, `right: Err(PlanError { kind:
  ResolveMismatch, pass: Some(0) })`; `targets/tests.rs:1012` "(0, 4): attachment cỡ 0 phải panic ở bản debug".
  Self-test timeout (`msaab1-fix1-py-1217`, Python 3.10.12): 21/21 qua; rồi vá `run.py` để chỉ giết tiến trình cha
  (`os.killpg` → `os.kill`): `test_timeout_kills_the_whole_group` **đỏ** ("tiến trình con … còn chạy sau timeout", 8 s; bản
  cũ chỉ đòi dưới 15 s nên vẫn xanh ở ca này), ca chờ pipe vẫn xanh.

  **Cổng.** Trên `0300b5f` (HEAD trước fix1), cổng đầy đủ do PM chạy: `pm205-msaab1`, `REMOTE_EXIT=0`, 1.323 qua. Agent
  chạy lại ở HEAD mới `9ffab48` (`msaab1-fix1-final-1217`, log đọc nguyên, không lọc): fmt, clippy `-D warnings`, `cargo
  doc` `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture` (37 khối `test result: ok`, 1.325
  qua = 1.323 + 2 test mới, 0 đỏ, 32 bỏ qua `#[ignore]`), `check_boundaries`, 282 test của `tools/`, `generate_codemap
  --check`, `check_user_docs`, wasm32: `GATE_EXIT=0`. `SKIPPED:` **0**; `SKIPPED-CAPABILITY:` 2, như trước
  (`msaa-scissor-leak` của b0, VRAM của `tests/budget.rs`). Cùng lượt: self-test kit 21/21; kit lượt 4 nền 12/12 `PASS`,
  **32/32 `KILLED`**, `KIT_STATUS=0` (`changes/WP-MSAA-mutations.md`); `REMOTE_EXIT=0`. Sau `9ffab48` chỉ tài liệu đổi.

  **A/B `Off`** (lệnh như b1): `msaab1-fix1-ab-main-1217` trên `d13ad55` (`origin/main`, `crates/` trùng `2afadaa`; cây lấy
  bằng `git archive`), phía nhánh trong `msaab1-fix1-final-1217` trên `9ffab48`; cả hai `2 passed`, 82 tệp: **82/82 giống
  từng SHA-256**.

  **Chưa kiểm sau fix1:** như b1 (surface 8 B/px thật, `staging_bytes`, RTX, cờ `TRANSIENT` chưa được đặt). Từng commit
  trung gian của fix1 chưa chạy cổng riêng; chỉ đầu nhánh `9ffab48` được kiểm.
- 2026-12-17, **b2: pipeline theo số mẫu** (nhánh `feat/wp-msaa-b2` từ `origin/main` `49444fd`, sau #141; chưa đẩy).
  Mọi đường vẽ vẫn 1 mẫu: không API công khai, không attachment, không shader mới.

  | Commit | Nội dung |
  |---|---|
  | `2c11d56` Build draw pipelines per sample count on demand | `PerSamples<T>` (`pipeline.rs`); bốn hàm `create_*_pipeline` nhận `samples` (`MultisampleState { count: samples, .. }`, 1 mẫu đúng giá trị mặc định cũ); `GpuCore::rect_pipelines`, `TextRenderer::{pipelines, color_pipelines}`, `TargetPool::pipelines` tạo biến thể 1 mẫu cùng bộ vẽ; `PaintState`, `ShadowState` giữ bảng lười; `encode_plan` lấy số mẫu từ mô tả đích trong kế hoạch, `encode_pass` chọn biến thể theo số đó; ba test mới ở `gpu/pipeline_tests.rs` |
  | `4f64ff4` Add the b2 pipeline mutants to the MSAA kit | MS-18, MS-37–MS-41, oracle mới, tuỳ chọn `--only` của kit, self-test |
  | `ad1d9e7` Record the b2 mutant run of the MSAA kit | `changes/WP-MSAA-mutations.md` mục "b2" |
  | `3987c99` Regenerate the codemap for the b2 pipeline tables | CODEMAP (chỉ phần riêng của `gpu`; 269 test đơn vị) |

  **Đối chiếu bảng 2.1 ở `49444fd`.** `pipeline.rs:11/54, :72/129, :145/190, :222/269`, `paint.rs:317-319`,
  `shadow.rs:395-397`, `text_render.rs:207, :214`, `draw.rs:1220, :1311` khớp. Lệch số dòng do b1: `context.rs:137` nay
  `:140`, `targets.rs:58` nay `:87`. Không lệch nội dung.

  **Lệch so với 3.8** (không đổi ý; nêu để PM duyệt):
  1. **Biến thể lười tạo ở `encode_pass`, không ở lúc dựng lớp.** `main` tạo pipeline gradient và bóng lúc dựng
     (`draw.rs:1220`, `:1311`), trước khi biết số mẫu của pass: từ b4, `choose_samples` chạy **sau** khi dựng (3.5). Nay
     `encode_pass` gọi `ensure_pipeline(device, samples)` khi lớp có byte gradient/bóng, với `samples` lấy từ mô tả đích
     của pass trong kế hoạch (`TargetDesc::samples` của target tạm hay của `R`; `Surface` là hằng `SURFACE_SAMPLES = 1`,
     cùng hằng mà `sealed_plan` đặt vào mô tả đích). Vậy I-8 đúng theo cấu trúc, không có số 1 viết cứng ở chỗ dựng.
     Điều kiện tương đương: lớp có byte bóng ⇔ có bóng được nhận ở lúc dựng; lớp có byte paint ⇔ có gradient không lùi.
     Khác duy nhất: lớp đã dựng mà pass của nó không được encode (viewport bị đường lùi của kế hoạch bỏ) nay không tạo
     pipeline, nên số pipeline chỉ có thể bằng hoặc ít hơn `main`. Thời gian tạo lần đầu nay tính vào phần encode thay
     vì phần dựng (chỉ khung đầu cần pipeline đó; `FrameStats` không đổi kiểu).
  2. `ensure` trả `Option<&T>` (3.8 phác `&T`): số mẫu ngoài {1, 4} là lỗi lập trình (`debug_assert`), bản phát hành trả
     `None`, không tạo gì; K7 đã chặn số mẫu đó ở kế hoạch. Pipeline thiếu ở `encode_pass` thì lô đó không vẽ, như
     gradient/bóng hôm nay; `encode_pass` có `debug_assert` rằng bốn pipeline tạo sớm có biến thể của số mẫu của pass.
  3. **Móc đếm chỉ `cfg(test)`**: `pipeline::multisample(samples)`, hàm duy nhất dựng `MultisampleState` cho bốn hàm
     `create_*`, cộng một bộ đếm `thread_local` (`created_pipelines()`: 1 mẫu, nhiều mẫu). Bản phát hành không có bộ đếm.
     Không tránh được nếu muốn đếm **lời gọi tạo thật** ở cả `main` lẫn HEAD (wgpu chỉ có bộ đếm nội bộ khi bật feature
     `counters`, mà không được đổi `Cargo.toml`).
  4. Test thứ ba ngoài bảng mục 5: `each_pipeline_builds_for_one_and_four_samples`. Không có nó thì không test nào thấy
     tham số `samples` bị bỏ qua (MS-39, MS-40). Test gọi `create_*` với 4 mẫu; mã sản phẩm vẫn chưa gọi với 4.
  5. `shadow_pipeline_created`, `paint_pipeline_created` (chỉ test) nay đúng khi có **bất kỳ** biến thể nào, để các
     khẳng định "không tạo pipeline" cũ cũng bắt biến thể 4 mẫu. Trường pipeline của `TextRenderer`, `TargetPool` hẹp
     lại từ `pub(crate)` thành `pub(super)` (chỉ `gpu` dùng).
  6. `pipeline.rs` nay nhập `targets::book::MSAA_SAMPLES` (sổ thuần CPU, không nhập `pipeline`); không thành vòng giữa
     module cấp cao (`check_boundaries` xét `crate::x`), và trong `gpu` không có vòng tệp.

  **Đỏ trước** (home1, `remote-check.sh`; test mới trên mã cũ `49444fd`):

  | Lượt | Cây | Lệnh | Kết quả |
  |---|---|---|---|
  | `msaab2-red-1217` | `49444fd` + `gpu/pipeline_tests.rs` (hai test của bảng mục 5) + dòng `mod` | `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --exact gpu::pipeline_tests::per_samples_creates_each_variant_once gpu::pipeline_tests::off_creates_only_single_sample_pipelines --nocapture` | `REMOTE_EXIT=101`, 7 lỗi biên dịch, đều ở test mới: E0432 không có `PerSamples`, `created_pipelines`; E0609 không có `rect_pipelines`, `pipelines`, `color_pipelines`; E0061 `paint.pipeline()`, `shadow.pipeline()` không nhận số mẫu |
  | `msaab2-red2-1217` | `49444fd` + tệp test đủ ba test | như trên, thêm `gpu::pipeline_tests::each_pipeline_builds_for_one_and_four_samples` | `REMOTE_EXIT=101`, 13 lỗi biên dịch: 7 lỗi trên, cộng E0061 ở sáu lời gọi `create_*_pipeline` (2 → 3 và 5 → 6 tham số) |

  Không có đỏ lúc chạy trên mã cũ: API cần kiểm chưa có. Bằng chứng các test biết đỏ khi hành vi sai là kit (dưới).
  **Xanh:** `msaab2-green-1217` (fmt, clippy `-D warnings`, `gpu::pipeline_tests offscreen::paint_tests
  offscreen::shadow_tests gpu::format_tests`): 31 qua, `REMOTE_EXIT=0`.

  **Số pipeline ở `Off`** (đo bằng test, cùng cảnh: hình, gradient, bóng, chữ, viewport; ba khung; adapter phần mềm):

  | Cây | Lượt | Lúc tạo bộ vẽ | Sau ba khung | 1 mẫu | nhiều mẫu |
  |---|---|---:|---:|---:|---:|
  | `main` `49444fd` + bộ đếm `cfg(test)` cùng chỗ (bốn `multisample:` thay bằng hàm đếm; cây tạm, đã xoá) | `msaab2-count-main-1217` | 4 | 6 | 6 | 0 |
  | HEAD (`off_creates_only_single_sample_pipelines`) | `msaab2-green-1217`, cổng | 4 | 6 | 6 | 0 |

  **Kit** (`changes/WP-MSAA-mutations.md` mục "b2"): MS-18 (mã của 6.4) và MS-37–MS-41 (mã kế tiếp sau MS-36, số lớn
  nhất đã dùng ở 6.4 và kit). Lượt `msaab2-kit-1217` ở `4f64ff4`, `run.py --only MS-18,MS-37,MS-38,MS-39,MS-40,MS-41`:
  self-test 24/24, nền 3/3 `PASS`, **6 đột biến, 7/7 lần chạy oracle `KILLED`**, `KIT_STATUS=0`. Chưa chạy lại cả kit
  (MS-1..MS-36): trong các tệp có điểm vá của chúng, b2 chỉ đổi `draw.rs` (MS-33) và `targets.rs` (MS-27, MS-35), không ở
  dòng vá; self-test (cả hai lượt, cục bộ và home1) kiểm mọi điểm vá vẫn khớp đúng một lần.

  **A/B `Off`** (`MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab -- --ignored
  --nocapture --test-threads=1` rồi `sha256sum`): `msaab2-ab-main-1217` trên `49444fd` sạch (`git archive`), phía HEAD
  trong lượt cổng `msaab2-gate-1217` trên `3987c99`; cả hai `2 passed`, 82 tệp (81 ảnh và `flood_first.err`): **82/82
  giống từng SHA-256**.

  **Số pass, submit, API.** `offscreen::submit_tests` (khẳng định `submits = 1`, `passes = 1 + M`, theo nhóm) qua trong
  cổng, không đổi test. `git diff 49444fd -- crates` không thêm hay bớt dòng `pub` không giới hạn nào; CODEMAP chỉ đổi
  mô-đun riêng `gpu`. `FrameStats`, `Cargo.toml`, `Cargo.lock`, shader, `.github`, ADR không đổi.

  **Cổng ở `3987c99`** (`msaab2-gate-1217`, `REMOTE_EXIT=0`, log đọc nguyên): fmt, clippy `-D warnings`, `cargo doc`
  `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture` (37 khối `test result: ok`, 1.328
  qua = 1.325 + 3 test mới, 0 đỏ, 32 bỏ qua `#[ignore]`), `check_boundaries`, 282 test của `tools/`, `generate_codemap
  --check`, `check_user_docs`, wasm32: `GATE_EXIT=0`. Log không có `FAILED`. `SKIPPED:` **0**. `SKIPPED-CAPABILITY:` 2,
  như b1: `msaa-scissor-leak` của `scissor_probe_is_clean_or_the_known_leak` và VRAM của `tests/budget.rs`. Các dòng
  `panicked` là test `should_panic`/`catch_unwind` (như b1, cộng hai ca `retained_tests` có `catch_unwind`); các dòng
  `error[E0639]`/`E0004`/`E0599` là doctest `compile_fail`; dòng "check_user_docs: 1 vi phạm" nằm giữa đầu ra của
  test `tools/` (ca cố ý), lệnh thật in `check_user_docs: OK`. Sau `3987c99` chỉ tài liệu này đổi.

  **Chưa kiểm sau b2:** đường nào vẽ 4 mẫu (b3); số mẫu mà `encode_plan` đọc từ kế hoạch chưa có đột biến hay test
  phân biệt được (mọi đích 1 mẫu tới b3); test GPU mới trên WARP và lavapipe CI (chạy khi PM đẩy); RTX (#116).
- 2026-12-17, **b2 fix1** (Codex b2 vòng 1: không chặn, 3 nên sửa + 1 nhỏ, đều ở test, tài liệu, công cụ). Không đổi mã
  sản phẩm, API, ảnh `Off`.

  | Commit | Nội dung |
  |---|---|
  | `b5d06cd` Reject an empty --only list in the MSAA kit | mục 1: `--only ""`, `--only ",,,"` ⇒ `INFRA_ERROR`, mã thoát 1 (`only_ids`, `select`); self-test mới |
  | `06bf33c` Check pipeline counts right after the renderer starts | mục 2: `off_creates_only_single_sample_pipelines` khẳng định theo thời điểm |
  | `9e969df` Add the early lazy pipeline mutant to the MSAA kit | mục 2: MS-42 |
  | `dbdf721` State both validation error cases of the kit rules | mục 4: 6.4, doc của `run.py`, `changes/WP-MSAA-mutations.md` |
  | `49bda0e` Record the b2 fix1 mutant run of the MSAA kit | `changes/WP-MSAA-mutations.md` mục "b2 fix1" |

  CODEMAP không đổi (`generate_codemap.py` chạy lại, `--check` khớp): không thêm test, mục `pub` hay module.

  1. **Kit nhận `--only` rỗng** (đúng: `[i for i in ... if i]` cho `[]`, `select([])` trả hai danh sách rỗng, kit in
     `KIT_STATUS=0`). `select` nay từ chối danh sách rỗng; `main` in `INFRA_ERROR: --only names no mutant id`,
     `KIT_STATUS=1`, trả 1, không chạy lượt nền. Self-test `test_main_rejects_an_only_list_without_ids` (hai đầu vào).
  2. **Oracle `at_creation` không khẳng định gì** (đúng: chỉ in). Nay: ngay sau `Gpu::new` số đếm là `(4, 0)` và ô
     gradient, bóng rỗng; sau mỗi khung (khung đầu có gradient và bóng) hai biến thể đó có và số đếm `(6, 0)`, nên khung
     sau không tạo thêm. MS-42 (mã kế tiếp sau MS-41) chuyển việc tạo gradient, bóng vào lúc dựng bộ vẽ.
  3. **A/B thiếu số đo** (đúng). Đo hai cây, bảng dưới.
  4. **6.4 lệch bộ phân loại** (đúng: 6.4 gọi lỗi validation là `INFRA_ERROR`, kit tính MS-39/MS-40 là `KILLED`). 6.4 nay
     nêu hai trường hợp: lỗi thoát ra trực tiếp là `INFRA_ERROR`; test bắt lỗi qua error scope rồi thất bại ở `assert*!`
     của tệp oracle là `KILLED`. `classify` không đổi.

  **Đỏ trước.** Mục 1 (`msaab2-fix1-a-1217`, home1): self-test trên bản kit bỏ phép kiểm (bản sao ngoài repo) ⇒ đỏ,
  `FAIL: test_main_rejects_an_only_list_without_ids`, `AssertionError: ValueError not raised : ''`; bản thật 25/25 qua;
  `run.py --only ""` và `--only ",,,"` mỗi lệnh thoát 1 với `INFRA_ERROR`. Mục 2: test mới không đỏ trên mã sản phẩm hiện
  tại (mã đúng); bằng chứng là kit cùng lượt: oracle cũ (`475c392`) để MS-42 **`SURVIVED`** (`KIT_STATUS=1`), oracle mới
  **`KILLED`** ở `pipeline_tests.rs:169` (`(6, 0)` ≠ `(4, 0)`). MS-18, MS-37, MS-41 chạy lại với oracle mới: `KILLED`
  (nền 2/2 `PASS`, 5/5 `KILLED`, `KIT_STATUS=0`). Chi tiết ở `changes/WP-MSAA-mutations.md` mục "b2 fix1".

  **A/B hai cây `Off`** (`msaab2-fix1-a-1217`, cùng lượt, cùng máy home1, llvmpipe 15.0.7; `main` `49444fd` lấy bằng
  `git archive`, HEAD là `9e969df`, trùng từng tệp). Không thêm mã sản phẩm: cả hai bản sao (ngoài repo, đã xoá) thay
  `tests/offscreen/rt1_ab.rs` bằng cùng một tệp tạm, trong đó mỗi lời gọi `render` của `rt1_ab_images` đi qua một hàm in
  `last_frame_stats()` và `resource_stats()` (API công khai, mức đo mặc định `Counters`) sau mỗi ca. Lệnh như 6.2:
  `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab -- --ignored --nocapture
  --test-threads=1`; cả hai `2 passed`, 82 tệp, **82/82 giống từng SHA-256**. So từng dòng số đo (58 ca của
  `rt1_ab_images`: một dòng số chọn lọc, một dòng `Debug` đủ hai struct; 82 dòng ca, 23 dòng `short_pool_quota`, 2 dòng
  adapter): **223/223 dòng giống** (`diff` rỗng). Tổng trên 58 ca, hai cây cùng số:

  | Chỉ số (nguồn) | `main` `49444fd` | HEAD | Ghi chú |
  |---|---:|---:|---|
  | số pass (`FrameStats::passes`) | 332 | 332 | |
  | lô vẽ (`FrameStats::batches`) | 634 | 634 | |
  | `instance_bytes` | 154.848 | 154.848 | |
  | `targets_created` | 126 | 126 | 37/58 ca tạo target |
  | đỉnh target tạm (`transient_peak_bytes`, cộng các ca) | 1.116.300 | 1.116.300 | |
  | byte `R` cuối lần thử (`FrameStats::scene_target_bytes`, cộng) | 1.100.800 | 1.100.800 | lớn nhất 230.400 |
  | byte giữ (`ResourceStats::gpu_bytes_held`) | lớn nhất 4.462.144 | lớn nhất 4.462.144 | từng ca giống nhau |
  | `effects_skipped` | 0 | 0 | |
  | submit | không đo | không đo | bộ đếm nội bộ `FrameWork::submits`, không có ở API công khai |

  Submit không đo bằng tệp tạm vì phải thêm mã vào crate. Thay vào đó: `offscreen::submit_tests` (không đổi từ
  `49444fd`, khẳng định đúng `submits = 1`, `passes = 1 + M` theo nhóm) qua ở cổng HEAD dưới đây và ở cổng b1 fix1
  (`9ffab48`, `crates/` trùng `49444fd`), nên hai cây cùng số submit trên các cảnh của test đó.

  **Cổng ở `49bda0e`** (`msaab2-fix1-gate-1217`, `REMOTE_EXIT=0`, log đọc nguyên, không lọc): fmt, clippy `-D warnings`,
  `cargo doc` `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture` (37 khối `test result:
  ok`, 1.328 qua, 0 đỏ, 32 bỏ qua `#[ignore]`; không thêm test), `check_boundaries`, 282 test của `tools/`,
  `generate_codemap --check`, `check_user_docs`, wasm32. Log không có `FAILED`. `SKIPPED:` **0**.
  `SKIPPED-CAPABILITY:` 2, như b2. Dòng đo: `MEASURED msaa pipelines off at_creation=4 after_first_frame=6
  after_three_frames=6 single_sample=6 multisample=0`. Sau `49bda0e` chỉ tài liệu này đổi.

  **Chưa kiểm sau fix1:** như b2. Kit chỉ chạy MS-18, MS-37, MS-41, MS-42 (oracle đổi hoặc mới); MS-38..MS-40 và
  MS-1..MS-36 không chạy lại (oracle và điểm vá không đổi; self-test kiểm mọi điểm vá vẫn khớp đúng một lần). Submit của
  hai cây chỉ so qua khẳng định của `submit_tests`, không qua số đo trên cảnh của `rt1_ab`.
- 2026-12-17, **b3: vẽ 4x offscreen trên đường D** (nhánh `feat/wp-msaa-b3` từ `origin/main` `b8633d5`, sau #142; chưa
  đẩy). Mã sản phẩm vẫn xin 1 mẫu: số mẫu 4 chỉ bật bằng `Gpu::set_samples`, có ở bản `cfg(test)`. Không API công khai,
  không đổi shader.

  | Commit | Nội dung |
  |---|---|
  | `9dd8ade` Let the plan root draw into an MSAA attachment | `FramePlan::root` nhận `attachment: Option<TargetId>`: pass lớp chính vẽ vào nó với `Clear`, `Discard` và resolve vào đích; `None` như cũ. Mô hình ngẫu nhiên của kế hoạch sinh thêm lớp chính 4 mẫu |
  | `aa397ad` Draw 4x offscreen frames on the direct path | `Gpu::msaa_attachment` (chọn và `acquire` trước `choose_path`), `encode_pass` nhận `DrawTarget` (view, số mẫu, view resolve), `TargetPool::msaa_desc` và cờ `TRANSIENT`, test `offscreen/msaa_tests.rs`, CODEMAP |
  | `3bf8a5c` Add the b3 drawing mutants to the MSAA kit | MS-43 đến MS-52 và oracle của chúng |
  | `e4169a2` Record the b3 mutant run of the MSAA kit | `changes/WP-MSAA-mutations.md` mục "b3" |

  **Cách chạy.** Khung không viewport, không `R`: xin một attachment 4 mẫu cỡ đích từ pool, vẽ lớp chính vào đó và resolve
  trong cùng pass. Attachment là ô tạm bình thường của pool: thả ở `end_frame`, khung sau dùng lại, quá hạn thì bị thả theo
  luật b1. Khung có viewport hoặc `R`: 1 mẫu cả khung. Pass lớp chính bị `validate` từ chối: kế hoạch lùi là D và 1 mẫu
  (3.4).

  **Đỏ trước** (home1). Cột "mã cũ" là cây có bộ đặt của test nhưng đường vẽ như trước b3 (không xin attachment). Lệnh:
  `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- offscreen::msaa_tests --nocapture --test-threads=1`.
  Lượt `msaab3-red-1217` chạy trước khi có mã mới (bảy test đầu tiên: 1 qua, 6 đỏ, `REMOTE_EXIT=101`). Lượt
  `msaab3-ab-1217` chạy lại cả 11 test trên `3bf8a5c` với điều kiện xin attachment bị tắt: 2 qua, 9 đỏ, mã thoát 101.

  | Test | Mã cũ | Mã mới |
  |---|---|---|
  | `x4_draws_into_one_attachment_and_matches_off` | đỏ: số attachment tạo mới 0 ≠ 1 | xanh |
  | `x4_keeps_passes_and_submits` | đỏ: số mẫu đã vẽ `[1]` ≠ `[4]` | xanh |
  | `x4_frames_with_viewports_or_a_scene_stay_single_sampled` | đỏ: `[1]` ≠ `[4]` ở khung không viewport | xanh |
  | `x4_rejected_root_falls_back_to_one_sample` | đỏ: khung kế `[1]` ≠ `[4]` | xanh |
  | `x4_redraw_after_a_full_atlas_reuses_the_attachment` | đỏ: 0 ≠ 1 attachment | xanh |
  | `x4_scissor_leak_is_only_the_top_row_and_left_column` | đỏ: `[1]` ≠ `[4]` | xanh |
  | `x4_resolves_and_stays_valid_on_a_transparent_target` | đỏ: `[1]` ≠ `[4]` (chỉ ở lượt sau) | xanh |
  | `x4_random_layers_match_off_within_one_texel_code` | đỏ: `[1]` ≠ `[4]` (chỉ ở lượt sau) | xanh |
  | `x4_attachment_is_transient_only_when_it_saves_memory` | đỏ: không có attachment (chỉ ở lượt sau) | xanh |
  | `x4_clips_are_exact_on_the_direct_path` | **không đỏ** trên home1: phần 4 mẫu bị bỏ qua vì adapter lọt scissor | xanh, `SKIPPED-CAPABILITY` |
  | `one_texel_code_becomes_two_image_codes_on_a_transparent_target` | không đỏ: kiểm phép chia alpha trên CPU | xanh |

  Sáu test viết **sau** mã mới: ba test ghi "chỉ ở lượt sau", `one_texel_code_…`, và hai test CPU của kế hoạch và pool
  (`root_draws_into_the_attachment_and_resolves`, `transient_attachments_need_a_certain_saving`). Hai test cuối gọi tham số
  và hàm chưa có trên mã cũ, nên không chạy được ở đó; bằng chứng chúng biết đỏ là MS-47, MS-48, MS-49.

  **Giải thích pixel lệch (2.4).** Bộ bóng ngẫu nhiên của 2.4 vẽ lại bằng engine ở 4 mẫu cho **đúng 8 pixel lệch
  2/255**, cộng 6 pixel lệch 1/255, sau khi trừ hàng và cột lọt scissor (8 ảnh, 5,03 triệu pixel được so):

  | Scale, nền | Pixel | Ca | Kênh | Texel 1 mẫu → 4 mẫu | Lệch trong ảnh |
  |---|---|---:|---|---|---:|
  | 1, đục | (589, 316) | 349 | B | 148 → 149 | 1 |
  | 1,25, đục | (150, 433) | 355 | R | 135 → 136 | 1 |
  | 1,25, trong suốt | (235, 81) | 57 | A | 210 → 211 | 1 |
  | 1,25, trong suốt | (330…334, 344), 5 pixel | 286 | G | 163 → 162 | **2** |
  | 2, trong suốt | (630, 24), (631, 24) | 13 | R | 131 → 130 | 1 |
  | 2, trong suốt | (700, 265) | 139 | R | 47 → 46 | **2** |
  | 2, trong suốt | (924, 680) | 369 | G | 89 → 88 | **2** |
  | 2, trong suốt | (597, 889) | 462 | R | 75 → 76 | **2** |
  | 2, trong suốt | (236, 934) | 479 | A | 222 → 223 | 1 |

  (Texel lấy ở lớp đầu tiên làm hai ảnh khác nhau; các lớp vẽ sau có thể đổi giá trị cuối.)

  1. **2/255 chỉ là một mã texel.** Cả 14 pixel lệch đúng một mã ở texel của đích. Cả 8 pixel 2/255 ở nền trong suốt, nơi
     `read_back` chia màu cho alpha: ở ca 286, texel 161 và 160 với alpha 186 thành 186 và 184.
  2. **Lớp gây lệch luôn là hình đặc** (`rect.wgsl`). Shader này tính độ phủ từ `local`, giá trị nội suy từ đỉnh. Đo bằng
     shader in bit: giữa 1 và 4 mẫu, `local` khác bit ở 16–31% số pixel, tối đa 1,4e-4 px; `position.xy` giống từng bit.
     Gradient và bóng chỉ dùng `position.xy`, nên không lệch.
  3. **Sai khác nhỏ đó đổi mã khi màu nằm sát ranh giới làm tròn sRGB.** llvmpipe đặt ranh giới lệch tới ±0,158 mã so với
     lý thuyết, như nhau ở 1 và 4 mẫu; trộn với nền khác 0 dịch thêm (đo tới −0,087 mã). 13/14 pixel khớp ranh giới đo
     được. Pixel (589, 316) còn cách ranh giới đo được 0,027 mã, nhiều hơn sai khác của `local` giải thích được về số.
  4. **Thí nghiệm nhân quả** (`msaab3-exp1-1217`, bản sao ngoài repo, đã xoá): thay `in.local` trong `rect.wgsl` bằng
     `in.position.xy - (in.rect.xy + half_size)` thì mất **14/14** pixel lệch của bộ này, kể cả (589, 316), và **28/28**
     pixel lệch của bộ ngẫu nhiên mới. Trả shader cũ thì 14 pixel trở lại đúng toạ độ.

  Vậy lệch không do resolve, không do scissor và không do lỗi đường vẽ 4 mẫu. Giả thuyết của 2.4 ("làm tròn khi trộn nhiều
  lớp") đúng một phần: làm tròn khuếch đại, nhưng nguồn là `local`. Test mới
  `x4_random_layers_match_off_within_one_texel_code` giữ trần này trên 2.000 ô (500 ô × 4 scale, hai nền): 5/2/7/5/4/2/2/1
  pixel lệch, tối đa 1/255 ở nền đục và 3/255 ở nền trong suốt, luôn trong một mã texel. Cảnh của
  `x4_draws_into_one_attachment_and_matches_off`: 0 pixel lệch ở cả bốn scale.

  **Scissor (3.9).** `x4_clips_are_exact_on_the_direct_path` đòi 20 cảnh clip đúng ở 1 mẫu, dò scissor trên device của
  chính bộ vẽ, rồi đòi 4 mẫu giống `Off`. Trên home1 phép dò báo lọt nên phần 4 mẫu in một dòng
  `SKIPPED-CAPABILITY: msaa-scissor-leak`. Test đi kèm chạy thật ở đó: mọi pixel lệch nằm ở hàng trên hoặc cột trái kề ô
  clip (531 + 375 + 10 góc; giá trị 137 và 187).

  **Số đo giữa `Off` và `X4`** (`x4_keeps_passes_and_submits`, ba mức đo): pass, submit, lô vẽ, byte instance và số buffer
  bằng nhau: đường D 1/1/6/1.392/5; bốn viewport 5/1/9/576/6; `R` 1/1/6/1.392/5. Byte attachment ở bốn scale của vùng
  160 × 96: 245.760, 384.000, 552.960, 983.040 (= rộng × cao × 4 × 4).

  **A/B hai cây `Off`** (`msaab3-ab-1217`, cùng lượt, llvmpipe 15.0.7; `main` `b8633d5` và HEAD `3bf8a5c` lấy bằng
  `git archive`). Lệnh như 6.2. Cách đo như b2 fix1, ở bản sao ngoài repo: tệp `rt1_ab.rs` tạm in `last_frame_stats()` và
  `resource_stats()` sau mỗi ca. Thêm một dòng in ở chỗ submit duy nhất của khung (`context.rs`), giống nhau ở hai bản sao,
  để lần này đo được cả submit. Cả hai `2 passed`; **82/82 tệp giống từng SHA-256**; **307/307 dòng số đo giống**.

  | Chỉ số, tổng 58 ca | `main` `b8633d5` | HEAD `3bf8a5c` | Ghi chú |
  |---|---:|---:|---|
  | số pass | 332 | 332 | |
  | lô vẽ | 634 | 634 | |
  | `instance_bytes` | 154.848 | 154.848 | |
  | submit | 58 | 58 | 1 mỗi ca; thêm 24 khung headless: 24 và 24 |
  | `targets_created` | 126 | 126 | |
  | `transient_peak_bytes` | 1.116.300 | 1.116.300 | |
  | `scene_target_bytes` | 1.100.800 | 1.100.800 | lớn nhất 230.400 |
  | byte giữ (`gpu_bytes_held`), cộng các ca | 246.843.364 | 246.843.364 | lớn nhất 4.462.144 |
  | `effects_skipped` | 0 | 0 | |

  **Kit** (`changes/WP-MSAA-mutations.md` mục "b3"): chỉ chạy phần mới, `--only MS-43,…,MS-52` (`msaab3-kit2-1217`). Nền
  8/8 `PASS`, **10 đột biến, 12/12 lần chạy oracle `KILLED`**, `KIT_STATUS=0`. Lượt đầu (`msaab3-kit1-1217`) có hai
  `INFRA_ERROR` (MS-43, MS-51), sửa bằng một test nền trong suốt. Chưa chạy lại MS-1 đến MS-42; self-test kiểm mọi điểm vá
  của chúng vẫn khớp đúng một lần. Self-test của kit RT1 và SHADOW cũng qua.

  **Mô hình ngẫu nhiên.** Mô hình kế hoạch của b1 sinh thêm lớp chính 4 mẫu: 202 kế hoạch D hợp lệ, 178 kế hoạch F hợp lệ,
  213 kế hoạch P bị từ chối đúng luật. Bộ ngẫu nhiên GPU đủ của 6.3 (viewport, ngân sách, `R`) vẫn thuộc b8.

  **Lệch so với kế hoạch và lời giao việc** (nêu để PM duyệt):
  1. Lời giao việc ghi "attachment TRANSIENT"; 3.3 chỉ đặt cờ khi adapter báo `transient_saves_memory == Some(true)`. Làm
     theo 3.3. Home1 báo `Some(false)`, nên đường có cờ chỉ chạy qua bộ đặt của test (hợp lệ, ảnh không đổi).
  2. Trần "lệch ≤ 1/255" của 6.2 và 6.3 chỉ đúng cho nền đục. Nền trong suốt cần đọc là một mã **texel** (giải thích 1).
     6.3 đã ghi lại; test mới kiểm theo cách đó. (b3 fix1: 6.2 cũng ghi rõ đơn vị này.)
  3. `x4_scissor_leak_is_only_the_top_row_and_left_column` dự kiến ở b6; b3 đã có nó cho cảnh đường D, vì quy tắc bỏ qua
     của 3.9 đòi test đi kèm qua trong cùng lượt.
  4. Attachment chưa xin chỗ trong `ResourceBudget` (N1–N4 là b4). Không ảnh hưởng sản phẩm: sản phẩm chưa bao giờ xin 4
     mẫu.
  5. Comment của `paint_rect.wgsl` nhắc kiểm lại khi có MSAA. Đã kiểm: `position.xy` vẫn là tâm pixel ở 4 mẫu. Không sửa
     comment vì b3 không được đổi shader.

  **Đề xuất ngoài phạm vi:** cho `rect.wgsl` dùng `position.xy` như `paint_rect.wgsl`. Thí nghiệm ở trên cho thấy mọi lệch
  giữa `Off` và `X4` đã đo biến mất. Đổi shader có thể đổi ảnh `Off`, nên cần một bước riêng có A/B và golden.

  **Cổng ở `202c7fb`** (`msaab3-gate-1217`, `REMOTE_EXIT=0`, log không lọc): fmt, clippy `-D warnings`, `cargo doc`
  `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture` (37 khối `test result: ok`, 1.341 qua
  = 1.328 + 13 test mới, 0 đỏ, 32 bỏ qua `#[ignore]`), `check_boundaries`, 282 test của `tools/`, `generate_codemap
  --check`, `check_user_docs`, wasm32: `GATE_EXIT=0`. Log không có `FAILED`. `SKIPPED:` **0**. `SKIPPED-CAPABILITY:` 3: hai
  dòng như b2, thêm `msaa-scissor-leak` của `x4_clips_are_exact_on_the_direct_path`. Các dòng `panicked` là test
  `should_panic` hay `catch_unwind`, các dòng `error[E…]` là doctest `compile_fail`, như b2. Sau `202c7fb` chỉ tài
  liệu này đổi.

  **Chưa kiểm sau b3:** các lệch 1/255 của `random_gradient_rects`, `blit_tint_below_one`,
  `retained_frames_equal_direct_frames` (có viewport hoặc `R`, tới b5 mới vẽ 4 mẫu) có cùng nguyên nhân hay không; test 4
  mẫu trên WARP và lavapipe của CI (chạy khi PM đẩy), gồm phần 4 mẫu của `x4_clips_are_exact_on_the_direct_path`; RTX và
  adapter có `transient_saves_memory = Some(true)` (#116).
- 2026-12-17, **b3 fix1: sửa sau Codex b3 vòng 1** (kết luận "cần sửa", không chặn: hai mục nên sửa, một mục nhỏ). Cả ba
  đúng khi đọc lại mã, không bác bỏ mục nào. Không đổi mã sản phẩm: mọi dòng thêm ở `gpu/draw.rs`, `gpu/context.rs`,
  `gpu/targets.rs` nằm dưới `#[cfg(test)]`.

  | Commit | Nội dung |
  |---|---|
  | `3c9d07e` Check the textures each MSAA draw attaches | móc `Gpu::attempt_draws`, hai oracle (mục 1, 2), CODEMAP |
  | `5bcd4b5` Add the b3 fix1 mutants to the MSAA kit | MS-53 đến MS-57 |
  | `3cfda31` State the X4 tolerance in texel codes | 6.2, 6.3 (mục 3) |
  | `82feb96` Record the b3 fix1 mutant run of the MSAA kit | `changes/WP-MSAA-mutations.md` mục "b3 fix1" |

  **Móc của test.** `Gpu::attempt_draws` giữ một danh sách pass cho **mỗi lần vẽ** của lần thử; `begin_attempt` xoá nó,
  `draw_frame` mở danh sách mới, nên lần vẽ bị bỏ vì atlas đầy vẫn còn. Mỗi pass ghi `sample_count` và `usage` đọc từ
  texture wgpu của view gắn vào pass, cùng ô của pool sở hữu texture đó (số thứ tự lần tạo và mô tả).

  1. **Test `TRANSIENT`** (`x4_attachment_is_transient_only_when_it_saves_memory`). Trước: chỉ cần một ô nào đó trong pool
     có đúng cờ. Nay ở từng lượt (theo adapter, ép `true`, ép `false`): usage của texture thật đúng bằng
     `RENDER_ATTACHMENT`, có hay không có `TRANSIENT_ATTACHMENT`; mô tả của đúng ô đó khớp; và cờ đổi thì ô phải đổi.
  2. **Test vẽ lại** (`x4_redraw_after_a_full_atlas_reuses_the_attachment`). Trước: chỉ thấy số mẫu của lần vẽ cuối. Nay
     số mẫu của hai lần vẽ phải là `[[4], [4]]` (`Off`: `[[1], [1]]`) và hai lần vẽ vào cùng một ô của pool.
  3. **6.2 và 6.3** nay cùng ghi trần là một mã **texel**, kèm quy tắc theo nền (đục: ảnh lệch ≤ 1/255; trong suốt: so bằng
     `one_texel_code_apart`).

  **Đỏ trước.** Mã sản phẩm đúng nên hai oracle mới không đỏ trên nó; bằng chứng là đột biến. Cùng lượt
  `msaab3-fix1-kit1-1217`, cùng mã engine, `--only MS-50,MS-53,…,MS-57`: oracle cũ (`1b99344`) để **MS-53, MS-54, MS-56
  `SURVIVED`**, oracle mới bắt **6/6 `KILLED`** (nền 2/2 `PASS`, `KIT_STATUS=0`). MS-55 và MS-57 oracle cũ cũng bắt được.

  **Ô của lượt trước không phải lúc nào cũng còn.** Trong kit (test chạy riêng, cỡ 0,5 s), ô thường của lượt đầu còn trong
  pool ở lượt ba, nên oracle cũ để sống MS-53. Trong lượt cổng (nhiều test song song), số đo cho thấy mỗi lượt pool chỉ còn
  một ô. Theo luật pool, ô rảnh bị thả khi tuổi tới `T_IDLE` = 1 s; đó là cách giải thích khớp nhất, chưa đo riêng. Vậy lỗi
  của oracle cũ còn tuỳ tốc độ máy. Oracle mới nhìn đúng ô mà pass vẽ vào nên không phụ thuộc điều này.

  **Cổng ở `b16e08f`** (`msaab3-fix1-gate-1217`, một lượt, `REMOTE_EXIT=0`, log không lọc): các lệnh như cổng b3, gồm fmt,
  clippy, `cargo doc`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture` (37 khối `test result: ok`,
  1.341 qua như b3 vì không thêm test, 0 đỏ, 32 bỏ qua `#[ignore]`), `check_boundaries`, 282 test của `tools/`,
  `generate_codemap --check`, `check_user_docs`, wasm32: `GATE_EXIT=0`. Log không có `FAILED`. `SKIPPED:` **0**.
  `SKIPPED-CAPABILITY:` 3, như b3. Sau `b16e08f` chỉ tài liệu này đổi.

  **Chưa kiểm sau fix1:** như b3. Kit chỉ chạy MS-50 và MS-53 đến MS-57 (oracle đổi hoặc mới); self-test kiểm mọi điểm vá
  khác vẫn khớp đúng một lần. Không chạy lại A/B 82 ảnh: bản không test không có dòng mã nào đổi. Usage đọc được là usage
  mà engine xin ở wgpu, không phải cách driver cấp bộ nhớ (#116).
- 2026-12-17, **b4: ngân sách cho 4x** (nhánh `feat/wp-msaa-b4`, từ `main` `d18b945`). Vẫn chỉ đường D offscreen, vẫn bật
  bằng bộ đặt `cfg(test)`. Không đổi API công khai, `Cargo.*`, `.github`, ADR, shader.

  | Commit | Nội dung |
  |---|---|
  | `312fd44` Release idle MSAA attachments before dropping work | thứ tự thả attachment rảnh → ô rảnh khác → `R` trong `Admit`, hình, glyph, chữ dài, viewport |
  | `89adff6` Choose the sample count within the budget | `gpu/samples.rs` (N1–N4, `AttachmentRetry`), `Gpu::grant_attachments`, `effects_degraded` |
  | `7129fba` Regenerate the codemap for the b4 budget | CODEMAP |
  | `1d5799f` Add the b4 budget mutants to the MSAA kit | MS-9 đến MS-13, 15, 22, 23, 25, MS-58 đến MS-80 |
  | `68a6f06` Record the b4 mutant runs of the MSAA kit | `changes/WP-MSAA-mutations.md` mục "b4" |

  **Cách làm.** `choose_samples` (thuần CPU, chỉ đọc sổ) trả `Keep`, `ReleaseIdle`, `ReleaseIdleAndScene` hoặc `Single`
  (N1–N4). `Gpu::grant_attachments` làm phần thả của nhánh, rồi attachment được cấp và pin trước `choose_path`. Mọi tổng của
  `choose_samples` có kiểm tràn (`Accounting::checked_admission`, `PoolBook::transient_bytes`); tràn là `Single`. `rảnh` và
  `giữ` lấy từ cùng một lần duyệt sổ, kèm `debug_assert!`. Rustdoc của hàm ghi đủ bốn tiền đề I-11, gồm việc phải đổi nếu
  dựng lớp song song.

  **Đỏ trước** (home1, `msaab4-red1-1217`, mã cũ cùng test mới, `REMOTE_EXIT=101`):
  `cargo test -p macon-engine --locked --lib -- --nocapture --test-threads=1 msaa_budget_tests wide_format_attachment`:
  0 qua, 6 đỏ. Trường đếm chưa có ở mã cũ, nên **riêng lượt này** hàm đọc bộ đếm của test trả hằng và hai khẳng định bộ đếm
  ở `format_tests.rs` được bỏ.

  | Test | Kết quả với mã cũ |
  |---|---|
  | `a_short_budget_draws_single_sample_and_counts_once` | thiếu 1 byte vẫn vẽ `[4]`, đòi `[1]` |
  | `idle_msaa_never_drops_a_primitive` | ca hình: "1 primitives/glyphs/viewports dropped". Test dừng ở ca đầu; glyph và chuỗi chữ dài không có bằng chứng đỏ riêng ở lượt này. Sửa ở fix1: MS-12, MS-79 ở b4 chỉ chứng minh ca glyph; chuỗi dài có test riêng từ fix1 |
  | `hard_budget_is_never_exceeded_mid_frame` | tổng 4.350.208 > trần 4.251.941 ngay khung 0 |
  | `wide_format_attachment_respects_the_hard_budget` | thiếu 1 byte vẫn vẽ `[4]`, đòi `[1]` |
  | `idle_msaa_is_released_before_the_scene_target` | `R` bị thả (1 ≠ 0) trong khi còn attachment rảnh |
  | `a_failed_attachment_waits_before_it_is_retried` | attachment của lần cấp lỗi không bị thả |
  | `choose_samples_overflow_falls_back_to_one_sample`, mô hình `choose_samples`, `attachment_tests`, hai test `grant_attachments` | `cargo test … --lib --no-run`: 8 lỗi biên dịch, các lỗi đọc được đều là thiếu đúng mục mới (`choose_samples`, `SampleChoice`, `AttachmentRetry`, `grant_attachment_of`, bước và phương thức mới của `Admit`) |

  Ba test viết sau mã (`release_idle_msaa_frees_only_unpinned_attachments`,
  `idle_viewports_yield_to_a_rect_only_when_msaa_is_requested`, `a_viewport_takes_the_room_of_idle_msaa_first`) được chứng
  minh biết đỏ bằng MS-61, 63, 80; MS-73, 74; MS-76, 77.

  **Mô hình `choose_samples`** (`choose_samples_matches_the_model_around_every_threshold`, so với mô hình `u128`): **76.032
  ca**, vét cạn trần `−1`/`0`/`+1` quanh mỗi ngưỡng N1, N2, N3, với cỡ trùng, ô rảnh, ô bị pin, `R`, `reserved_gpu`,
  `pending_instance`; gồm cả ca thiếu ngân sách CPU. Phân bố của các ca theo ngân sách GPU: N1 9.600, N2 7.680, N3 5.184, N4
  5.184. Kèm mô hình ngẫu nhiên của `Admit`: 3.000 phiên × 12 bước (attachment thả 3.106 lần, `R` thả 1.627 lần).

  **GPU ngẫu nhiên có ngân sách** (`hard_budget_is_never_exceeded_mid_frame`): 400 khung, trong đó 332 khung cả hai bộ vẽ đều vẽ
  đủ (89 ở 4 mẫu, 243 ở 1 mẫu); 225 lần hạ mẫu, 1 khung bị từ chối, 67 khung `Off` bỏ bớt hình. Tổng giữ không vượt trần ở lần xin chỗ nào, với cả lúc cấp attachment. Khung `Off` vẽ
  đủ thì `X4` cũng vẽ đủ (I-6). Bộ 2.000 ca của 6.3 vẫn thuộc b8.

  **Chốt mục 9.3 (GPU hết bộ nhớ thật).** Lần thử vừa **tạo** attachment mà gặp lỗi scope: thả attachment rảnh, rồi 8 lần thử
  khung sau (`RETRY_AFTER_FRAMES`, như `R`) đi 1 mẫu và được đếm (mỗi lần thử một lần, kể cả khi vẽ lại: fix1). `ResourceBudget` đổi thì thử lại ngay. Lỗi ở khung dùng lại
  attachment cũ không tính. Test giả lập lỗi qua móc có sẵn; chưa có lần hết bộ nhớ thật nào.

  **Lệch so với kế hoạch và lời giao việc** (nêu để PM duyệt):
  1. **`effects_degraded` chỉ nội bộ.** C-2 và Q-M8 đặt nó vào `Diagnostics` và `FrameStats`, là kiểu công khai; lời giao
     việc cấm thêm trường công khai ở b4. Vậy b4 đếm ở `Accounting` (tích luỹ) và `FrameWork` (mỗi lần thử). Phần công khai
     cần vào b6; **hàng b6 của mục 5 chưa ghi việc này**, chờ PM thêm.
  2. **Phần thuần của `choose_samples` ở tệp mới `gpu/samples.rs`**, không ở `draw.rs` như bảng mục 5, để mô hình CPU chạy
     không cần GPU. Hành động vẫn ở `draw.rs`.
  3. **"Ô rảnh khác → `R` trước khi bỏ primitive" (3.5) chỉ áp cho bộ vẽ xin 4 mẫu**, ở đường dựng hình và glyph. `Off` hôm
     nay bỏ hình trong khi còn texture viewport rảnh (có từ trước; MS-73 giữ hành vi đó). Đổi nó là đổi `Off`, trái I-1. Hệ
     quả: cùng ngân sách, `X4` có lúc bỏ **ít** hơn `Off` (12/400 khung ngẫu nhiên). Đề xuất một việc riêng cho `Off`.
     **Đã làm 2026-12-25:** thang áp cho mọi mức MSAA, `X4` bỏ đúng những gì `Off` bỏ; MS-73 nay là đột biến khác.
  4. **Đường cấp texture của ứng dụng và đích offscreen cũng thả attachment rảnh**, vì chúng đi qua cùng `Admit`. Một phần
     việc "thả trước khi tạo texture ứng dụng" của b5 vậy đã có; b5 vẫn phải có test riêng cho nó.
  5. **Khung có viewport hoặc `R` vẽ 1 mẫu nhưng không tính là hạ mẫu**: chúng chưa xin (b5). Vì thế nhánh N3 và "N4 giữ `R`"
     chưa chạy trong một khung thật; hai test gọi thẳng `grant_attachments` giữa hai khung, trên pool thật đang giữ `R`.
  6. **Tràn số ở bất kỳ tổng nào đều là 1 mẫu**, kể cả tổng có `R` mà thả `R` đi thì hết tràn. Chặt hơn cần thiết, đúng chữ
     I-11.
  7. MS-9 bị mô hình CPU bắt thay vì `hard_budget_is_never_exceeded_mid_frame` (6.4): tới b5 mỗi khung chỉ có một cỡ. MS-22
     và MS-23 dùng hai test của điểm 5 thay cho hai test của 6.5, vốn thuộc b5.

  **A/B hai cây `Off`** (`msaab4-ab-1217`, cùng lượt, llvmpipe; `main` `d18b945` và HEAD `1d5799f` lấy bằng `git archive`).
  Lệnh như 6.2, cách đo như b3: bản sao tạm, `rt1_ab.rs` in `last_frame_stats()` và `resource_stats()` sau mỗi ca, thêm một
  dòng in ở chỗ submit duy nhất của khung. Cả hai `2 passed`; **82/82 tệp giống từng SHA-256**; **307/307 dòng số đo giống**.

  | Chỉ số, tổng 58 ca | `main` `d18b945` | HEAD `1d5799f` | Ghi chú |
  |---|---:|---:|---|
  | số pass | 332 | 332 | |
  | lô vẽ | 634 | 634 | |
  | `instance_bytes` | 154.848 | 154.848 | |
  | submit | 58 | 58 | 1 mỗi ca; thêm 24 khung headless: 24 và 24 |
  | `targets_created` | 126 | 126 | |
  | `transient_peak_bytes` | 1.116.300 | 1.116.300 | |
  | `scene_target_bytes` | 1.100.800 | 1.100.800 | lớn nhất 230.400 |
  | byte giữ (`gpu_bytes_held`), cộng các ca | 246.843.364 | 246.843.364 | lớn nhất 4.462.144 |
  | `effects_skipped` | 0 | 0 | |

  **Kit** (`changes/WP-MSAA-mutations.md` mục "b4"): chỉ phần mới, bốn lượt ngắn. **32 đột biến mới, 48/48 cặp đột biến và
  oracle `KILLED`**; thêm MS-21 (3/3) và bốn đột biến b3 có dòng vá đổi (6/6). MS-58 sống ở một lượt vì ca kiểm chưa ép cả
  hai lần vẽ thiếu chỗ; sửa test rồi chạy lại thì bị bắt. Self-test của kit MSAA, RT1, SHADOW qua.

  **Cổng ở `1d5799f`** (`msaab4-gate-1217`, một lượt, `REMOTE_EXIT=0`, log không lọc): fmt, clippy `-D warnings`,
  `cargo doc` `-D warnings`, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --nocapture` (37 khối đều ok, **1.359
  qua** = 1.341 + 18 test mới, 0 đỏ, 32 bỏ qua `#[ignore]`), `check_boundaries`, 282 test của `tools/`, `generate_codemap
  --check`, `check_user_docs`, wasm32: `GATE_EXIT=0`. Log không có `FAILED`. `SKIPPED:` **0**. `SKIPPED-CAPABILITY:` 3, như
  b3: hai dòng `msaa-scissor-leak`, một dòng không có VRAM riêng. Các dòng `panicked` là test `should_panic` hay
  `catch_unwind`, các dòng `error[E…]` là doctest `compile_fail`. Dòng `test result` của `image_decode` bị stdout của test
  chen vào giữa, nên đếm bằng `grep "test result: ok"` chỉ thấy 36 khối. Sau `1d5799f` chỉ hai tài liệu trong `changes/`
  đổi.

  **Chưa kiểm sau b4:** nhánh N3 và N4 trong một khung thật có `R` (b5); nhiều cỡ attachment trong một khung (b5); GPU hết bộ
  nhớ thật; đường cửa sổ chưa gọi `finish_attachments` (b7, hôm nay luôn 1 mẫu); test 4 mẫu trên WARP và lavapipe của CI
  (chạy khi PM đẩy); RTX (#116). Chưa đo giá CPU của `choose_samples`.
- 2026-12-17, **b4 fix1** (Codex b4 vòng 1: cần sửa, không có mục chặn; ba "nên sửa", hai "nhỏ"). Đối chiếu từng mục với mã ở
  `9adade0`: cả năm đều đúng. Không đổi API công khai.

  | Commit | Nội dung |
  |---|---|
  | `8b6ed39` Spend one waiting frame per MSAA frame attempt | `AttachmentRetry` quyết một lần mỗi lần thử |
  | `18e4b21` Skip the MSAA release scan when no slot is MSAA | bộ đếm `msaa_slots` của sổ |
  | `ba3ce44` Test the long text MSAA budget case on its own | `idle_msaa_never_cuts_a_long_text` |
  | `6e05856` Compare what X4 and Off drop item by item | so từng bộ đếm, `x4_drops_the_primitives_that_off_drops` |
  | `ad3c93a` State the real cost of choosing the sample count | 3.5, điều kiện của b5 |
  | `5a51639` Regenerate the codemap for the b4 fixes | CODEMAP |
  | `ffad41e` Add the b4 fix mutants to the MSAA kit | MS-81 đến MS-89 |

  1. **Khung chờ đếm theo lần thử.** `blocks()` trừ ở mỗi lượt vẽ, nên lần thử vẽ hai lượt (atlas đầy) tiêu hai khung chờ;
     ở khung chờ cuối, lượt vẽ lại được cấp attachment ngay. Nay `Gpu::begin_attempt` mở một quyết định mới, lượt vẽ đầu xin
     nhiều mẫu quyết và trừ một, lượt sau nhận lại đúng câu trả lời đó. Phép chọn N1–N4 vẫn tính riêng cho từng lượt, vì số
     byte instance của hai lượt khác nhau. **Đỏ trước** (`msaab4f1-red1`, mã `9adade0` cùng test mới,
     `cargo test -p macon-engine --locked --lib --no-fail-fast -- --nocapture --test-threads=1 msaa_budget_tests`,
     `REMOTE_EXIT=101`, 11 qua 1 đỏ): `a_redraw_spends_one_waiting_frame`, "vẽ lại ở khung chờ 7": `[[1], [4]]`, đòi
     `[[1], [1]]`. Test kiểm cả khung kế tiếp (mới tạo attachment, đúng một) và ca vẽ lại ở khung chờ đầu (vẫn đủ 8 khung).
  2. **Ca chuỗi chữ dài chạy riêng.** MS-12 ở b4 chỉ làm đỏ ca glyph. Bảng "ca nào có bằng chứng đỏ" ở
     `changes/WP-MSAA-mutations.md` mục "b4 fix1"; ca viewport của `idle_msaa_never_drops_a_primitive` vẫn không có.
  3. **So từng bộ đếm ở mọi khung**: 400 khung của `hard_budget_is_never_exceeded_mid_frame` vẫn qua. Danh tính primitive:
     test mới đọc ảnh của khung bỏ bớt (`render` trả lỗi, nên test vẽ thẳng bằng `Gpu::draw_frame`), 516 ca trần, `Off` bỏ
     bớt ở 331 ca. Không có texture viewport rảnh: hai bộ vẽ bỏ **đúng cùng tập**. Có texture viewport rảnh: **1 ca `X4` bỏ
     một glyph mà `Off` vẽ** (dưới).
  4. **`Off` không duyệt ô.** Sổ đếm số ô nhiều mẫu: `create` cộng, `free` trừ, và mọi đường bỏ ô nay đi qua `free` (trước đó
     `retire_in_use` bỏ thẳng). Bằng 0 thì `release_idle_msaa` trả ngay. Đo (`msaab4f1-ab`, release, một triệu lời gọi, nhỏ
     nhất trong 9 vòng, home1), ns mỗi lời gọi:

     | Texture viewport rảnh | duyệt như `9adade0` | HEAD |
     |---:|---:|---:|
     | 1 | 8,05 | 1,50 |
     | 8 | 13,30 | 0,94 |
     | 32 | 43,56 | 0,94 |
     | 128 | 156,03 | 0,94 |

     Lời gọi chỉ xảy ra khi thiếu chỗ GPU. `main` không có lời gọi này, nên phần `Off` thêm so với `main` là khoảng 1 ns mỗi
     bước thiếu chỗ, và một phép so mỗi lần tạo hay thả texture.
  5. **Độ phức tạp** của khử trùng là `v(v − 1)/2` phép so, không phải `v`: sửa 3.5, ghi thành điều kiện của b5.

  **Cần PM quyết: ngoại lệ của I-6.** Cảnh: hai viewport trước, 20 hình và 10 glyph sau, một texture viewport rảnh `24 × 20`,
  trần dư 4.760 byte. Hình bên trong viewport đầu thiếu chỗ. `Off` bỏ hình đó và giữ texture rảnh. `X4` thả texture rảnh rồi
  vẽ hình, nên 64 byte của hình làm thiếu chỗ glyph cuối cùng. `Off` bỏ hình trong viewport 0, viewport 1 và hình của nó; `X4`
  bỏ glyph 9, viewport 1 và hình của nó. Đây là hệ quả của lệch 3 ở b4 (thang 3.5: ô rảnh khác đi trước khi bỏ primitive, chỉ
  ở bộ vẽ 4 mẫu), không phải của attachment. Sản phẩm chưa chạm tới (số mẫu luôn 1 tới b6). Test ghim đúng dạng ngoại lệ này và
  đỏ nếu nó đổi dạng hoặc biến mất. Không tự sửa, vì mọi cách đều đổi một điều đã duyệt:

  - **(a) PM CHỐT 2026-12-17** (khuyến nghị của agent; I-6 đã sửa theo đây; b8 kiểm bằng bộ ngẫu nhiên, đòi dạng này): giữ mã, sửa chữ I-6: khung `Off` vẽ đủ thì `X4` vẽ đủ; khung `Off` bỏ bớt thì `X4` không bỏ primitive
    nào đứng trước primitive đầu tiên mà `Off` bỏ.
  - (b) `X4` không thả texture viewport rảnh cho hình và glyph, như `Off`: trái thang 3.5. Vẫn còn ngoại lệ khi N2 hoặc N3 của
    khung trước đã thả texture rảnh mà `Off` còn giữ (suy ra từ mã, chưa đo).
  - (c) `Off` cũng theo thang 3.5 (việc riêng đã đề xuất ở lệch 3): đổi `Off`, trái I-1.

  **A/B hai cây `Off`** (`msaab4f1-ab`, cùng lượt, llvmpipe; `main` `d18b945` và HEAD `ffad41e` lấy bằng `git archive`). Cách đo
  như b4, nhưng dòng số đo in ngay trong `OffscreenRenderer::render` của bản sao (58 ca; 24 khung headless chỉ có dòng
  submit). Cả hai `2 passed`;
  **82/82 tệp giống từng SHA-256**; **249/249 dòng số đo giống**.

  | Chỉ số, tổng các ca | `main` `d18b945` | HEAD `ffad41e` |
  |---|---:|---:|
  | submit (58 ca và 24 khung headless) | 82 | 82 |
  | số pass | 332 | 332 |
  | lô vẽ | 634 | 634 |
  | `instance_bytes` | 154.848 | 154.848 |
  | `targets_created` | 126 | 126 |
  | `transient_peak_bytes` | 1.116.300 | 1.116.300 |
  | `scene_target_bytes` | 1.100.800 | 1.100.800 |
  | byte giữ (`gpu_bytes_held`), cộng các ca | 246.843.364 | 246.843.364 |
  | `effects_skipped` | 0 | 0 |

  **Kit** (`changes/WP-MSAA-mutations.md` mục "b4 fix1"), hai lượt ngắn: 9 đột biến mới, **20/20 cặp `KILLED`**; chạy lại 6 đột
  biến của b4, 12/12. MS-84 sống ở lượt đầu với một oracle dự đoán sai; đổi oracle, lượt sau bị bắt.

  **Cổng ở `f6e5a5c`** (`msaab4f1-gate`, một lượt, `REMOTE_EXIT=0`, log không lọc), các lệnh như b4: 37 khối test đều ok,
  **1.364 qua** = 1.359 + 5 test mới, 0 đỏ, 32 bỏ qua `#[ignore]`; 282 test của `tools/`. `FAILED` 0, `SKIPPED:` **0**,
  `SKIPPED-CAPABILITY:` 3 như b4. Sau `f6e5a5c` chỉ đoạn này của tài liệu đổi.

  **Chưa kiểm sau fix1:** như b4. Thêm: atlas màu (4 MiB) không có trong phép so danh tính primitive, và phép so đó không có ca
  `R` đang giữ. Thời gian chờ của `R` (`SceneMachine::select`) cũng trừ ở mỗi lượt vẽ, có từ E-D3 (đọc mã, chưa dựng
  test) và không thuộc việc này; không đổi, nêu để PM quyết.
- 2026-12-17, **b5: viewport và `R` ở 4 mẫu** (nhánh `feat/wp-msaa-b5`, từ `main` `8266480`). Vẫn bật bằng bộ đặt
  `cfg(test)`; sản phẩm luôn 1 mẫu. Không đổi API công khai, `FrameStats`, `Cargo.*`, `.github`, ADR, shader.

  | Commit | Nội dung |
  |---|---|
  | `c2576f9` Ask the layer quota for MSAA attachments last | cuối khung attachment xin hạn mức sau mọi ô 1 mẫu; `PoolBook::unreserve_msaa` |
  | `2530596` Make the sample count part of the scene content version | I-10: `content_samples`, `FrameInput::samples` |
  | `7b7fbac` Draw viewports and the scene target at four samples | attachment theo cỡ, F resolve vào `R`, cấp và pin trước `choose_path`, khử trùng `O(v log v)` |
  | `963ead3` Regenerate the codemap for MSAA step b5 | CODEMAP |
  | `08735da` Tighten the MSAA refusal and scene content tests | ba test chặt hơn, theo kết quả kit |
  | `f9d1fac` Add the b5 mutants to the MSAA kit | MS-14, 16, 17, 24, 26, MS-90 đến MS-105; bỏ MS-44, MS-45 |
  | `049cb51` Record the b5 mutant runs of the MSAA kit | `changes/WP-MSAA-mutations.md` mục "b5" |

  Hai commit đầu được kiểm riêng (`b5-steps-1`: fmt, clippy `-D warnings`, test `gpu::`, `msaa_`, `offscreen::retained_tests`: 332 và 334 qua).

  **Cách làm.** `Gpu::msaa_attachments` gom cỡ của mọi viewport và của lớp chính, bỏ cỡ trùng, xin chỗ cho cả nhóm, rồi cấp và pin
  mỗi cỡ một attachment, trước `choose_path`. Không đủ chỗ thì mọi pass của khung 1 mẫu. Kế hoạch khai một attachment ở pass đầu
  tiên dùng nó; mỗi pass `Clear`, `Discard` và resolve vào đích thật (texture viewport, đích, hay `R`). Số mẫu ghi vào `R` là số mẫu
  của pass gốc trong kế hoạch **cuối**, nên kế hoạch lùi 1 mẫu cũng ghi đúng.

  **Đỏ trước** (home1, `b5-red-1`, mã cũ cùng test mới, `REMOTE_EXIT=101`, 79 qua, 19 đỏ):
  `cargo test -p macon-engine --lib --locked -- --nocapture --test-threads=1 msaa_scene_tests distinct_sizes_do_not_cost
  only_the_single_branch attachments_ask_for_the_quota_last an_attachment_in_use_gives a_sample_change_never
  the_scene_remembers_the_samples a_degraded_root_pass gpu::targets::tests gpu::retained::tests`.

  | Test | Kết quả với mã cũ |
  |---|---|
  | `same_size_viewports_share_one_attachment` | số mẫu `[1; 6]`, đòi `[4; 6]` |
  | `x4_retained_equals_x4_direct` | đường F vẽ `[1]`, đòi `[4]` |
  | `x4_never_takes_the_partial_path` | đỏ ở ca đối chứng 1 mẫu vì cách dựng ca, **không** phải vì mã cũ; bằng chứng là MS-16, MS-90 |
  | `scene_target_wins_the_layer_quota_over_idle_msaa` | `[1, 1]`, đòi `[4, 4]` |
  | `a_refused_attachment_keeps_the_scene_target`, `an_attachment_sheds_the_scene_only_when_that_is_enough`, `four_to_one_samples_redraws_everything` | khung đầu vẽ `[1]`, đòi `[4]` |
  | `a_sample_change_never_reuses_the_scene_content` | 4 → 1 mẫu, damage nhỏ: P, đòi F |
  | `a_degraded_root_pass_may_take_the_partial_path` | F, P, P; đòi F, F, P |
  | `reference_model_matches_on_random_sequences` | seed 1 bước 47: mã đi C, mô hình đòi F |
  | `attachments_stay_between_frames_as_the_layer_quota_allows` (bảng 3.7) | có `R`: `[1]`, đòi `[4]` |
  | `the_budget_counts_each_attachment_size_once` | `[1; 6]`, đòi `[4; 6]` |
  | `an_app_texture_takes_the_room_of_idle_msaa` | pool tạm 4.800 byte, đòi 269.760 (chưa có attachment nào) |
  | `random_frames_with_viewports_and_a_scene_match_off` | không đếm hạ mẫu, đòi 1 |
  | `attachments_ask_for_the_quota_last`, `an_attachment_in_use_gives_its_reservation_back`, `random_pool_operations_match_the_model`, `frame_lifecycle_matches_the_model` | attachment giữ chỗ của texture viewport; tập ô khác mô hình |
  | `distinct_sizes_do_not_cost_a_comparison_per_pair` | dừng ở khẳng định thứ tự, trước phép đếm; bằng chứng về số phép so là MS-97 |

  `only_the_single_branch_lowers_the_samples` và `the_scene_remembers_the_samples_it_was_drawn_with` xanh ngay ở lượt này; các test
  viết sau mã và đột biến chứng minh từng cái ở `changes/WP-MSAA-mutations.md` mục "b5".

  **Bảng 3.7** đo bằng `targets_created` ở ba hồ sơ, hai cỡ, có và không có `R`: 12 dòng. `R` được giữ ở mọi dòng. Một ô của bảng
  sai, đã sửa ở 3.7 (Balanced, 1080p, có `R`). Mọi khung một submit, cùng số pass với `Off`.

  **Pixel lệch so với `Off`** (không nới ngưỡng):

  - Cảnh của `same_size_viewports…` và `x4_retained_equals_x4_direct` (mọi pipeline, năm viewport, scale 1 và 1,5, nền đục và trong
    suốt): **0 pixel lệch**. F và D ở 4 mẫu giống **từng byte**.
  - Test mới `x4_random_viewports_match_off_within_one_texel_code`: 20 viewport × 25 ô ngẫu nhiên, tint ghép 1 và 0,5, hai nền, bốn
    scale, 16 ảnh: 0–5 pixel lệch mỗi ảnh. Nền đục tối đa 1/255, nền trong suốt tối đa 2/255; mọi pixel trong một mã texel.
  - Ba test mà 9.3 giao cho b5, đo trên bản sao ngoài repo ép mọi lần `render` vẽ 1 rồi 4 mẫu (`b5-px-3`). "Đổi `local`": bản sao tính
    `local` của `rect.wgsl` từ `position.xy` thay cho giá trị nội suy, ở cả 1 và 4 mẫu.

    | Test | Ảnh / pixel | Lệch `Off` và 4 mẫu | Sau khi đổi `local` |
    |---|---:|---|---|
    | `random_gradient_rects_match_the_cpu_reference` | 8 / 5.076.000 | 20 pixel, 1/255 | **0** |
    | `blit_tint_below_one_scales_premultiplied_rgba` | 3 / 9.216 | 62 pixel, 1/255 | **0** |
    | `retained_frames_equal_direct_frames` | 324 / 6.531.000 | 528 pixel, 1/255; **12 pixel, tới 168/255** | 12 pixel đó còn nguyên |

    Vậy mọi lệch 1/255 có **cùng nguyên nhân như b3**: độ phủ của `rect.wgsl` lấy từ `local` nội suy, và phép nội suy ở pass 4 mẫu
    làm tròn khác vài đơn vị cuối. 12 pixel kia là **scissor lọt của llvmpipe** (C-12, 3.9), không phải engine: sáu ảnh, mỗi ảnh hai
    pixel (101, 78) và (102, 78), ngay trên scissor `[76,79 27×1]` ghi từ chính pass đó, mang màu của hình bị cắt. Test đó so bộ vẽ có
    `R` với bộ vẽ không `R`; ở 4 mẫu nó vẫn qua từng byte.

  **Mô hình và ngẫu nhiên.** `choose_samples`: 76.032 ca như b4, nay qua khử trùng. Sổ pool: 2.000 seed, 400.000 phép, thêm phép
  `unreserve_msaa` (66 lần có tác dụng). Máy trạng thái của `R`: 3.000 chuỗi, thêm số mẫu (F vì đổi số mẫu 2.462 lần). Kế hoạch:
  2.000 seed, 370 kế hoạch có viewport 4 mẫu, 309 có cỡ dùng chung, 250 dùng chung với lớp chính; 11 kiểu phá kế hoạch đều bị từ chối.
  GPU có viewport và ngân sách, có và không `R`: 600 khung, 256 ở 4 mẫu, 265 hạ xuống 1 mẫu và giống `Off` từng byte, 79 khung `Off` bỏ bớt, 3 khung
  rơi vào ngoại lệ đã chốt của I-6; không lần nào vượt trần. `hard_budget_is_never_exceeded_mid_frame` (400 khung) nay có viewport ở 4
  mẫu: 299 lần hạ mẫu, 1 khung bị từ chối. Bộ 2.000 ca của 6.3 vẫn thuộc b8.

  **Lệch so với kế hoạch, và điều PM cần biết:**
  1. **Bảng 3.7 sai một ô** (Balanced, 1080p, có `R`): attachment được tạo lại mỗi khung, không được giữ. Giữ được thì phải tăng trọng
     số hay sàn của pool trong sổ; việc đó đổi số liệu của `Off` hoặc làm `R` 1440p mất chỗ, nên không làm. Balanced là hồ sơ
     mặc định, nên giá tạo lại 31,64 MiB mỗi khung trên RTX (#116) đáng đo trước khi khuyên bật `X4` cùng `R`.
  2. **Attachment đang dùng trả phần đặt trước cho sổ khi `R` xin chỗ.** Kế hoạch chỉ nói thứ tự cắt của ô rảnh. Không có bước này thì sau một
     khung đổi cỡ, `R` bị từ chối mãi (MS-93).
  3. **`FrameInput::msaa` thành `samples: u32`**: I-10 cần so con số. MS-16 vì thế phải đổi hai chỗ mới sống được qua I-10.
  4. **Lỗi kế hoạch ở lớp chính hạ cả khung, gồm mọi viewport, xuống 1 mẫu** và không tính vào `effects_degraded`, như b3: đó là đường lùi
     khi engine có lỗi, không phải thiếu ngân sách. Lỗi ở một viewport chỉ bỏ viewport đó, phần còn lại giữ 4 mẫu.
  5. Thả attachment rảnh trước khi tạo texture ứng dụng đã có từ b4 (lệch 4 ở đó); b5 chỉ thêm test có tên và MS-102.
  6. Ghi chú cho E-D3b: đường C hiện vẫn cấp attachment mà không dùng. Chưa chạm tới (C chỉ bật ở test CPU), phải làm theo ghi chú cuối 3.5.
  7. Theo quyết định của PM, trường công khai `effects_degraded` vào hàng b6 (kèm test có tên và MS-106). b5 không thêm trường nào.

  **A/B hai cây `Off`** (`b5-ab-px-2`, cùng lượt, llvmpipe; `main` `8266480` và nhánh `963ead3` lấy bằng `git archive`; sau `963ead3` chỉ
  test, kit và tài liệu đổi). Lệnh và cách đo như b4 fix1. Cả hai `2 passed`; **82/82 tệp giống từng SHA-256**; 58/58 dòng thống kê giống.

  | Chỉ số, tổng các ca | `main` `8266480` | nhánh `963ead3` |
  |---|---:|---:|
  | submit (58 ca và 24 khung headless) | 82 | 82 |
  | số pass | 332 | 332 |
  | lô vẽ | 634 | 634 |
  | `instance_bytes` | 154.848 | 154.848 |
  | `targets_created` | 126 | 126 |
  | `transient_peak_bytes` | 1.116.300 | 1.116.300 |
  | `scene_target_bytes` | 1.100.800 | 1.100.800 |
  | byte giữ (`gpu_bytes_held`), cộng các ca | 246.843.364 | 246.843.364 |
  | `effects_skipped` | 0 | 0 |

  **Cảnh báo về cách đo A/B.** Lượt đầu (`b5-ab-px-1`) **vô hiệu và đã bỏ**: hai cây dùng chung `CARGO_TARGET_DIR`, cargo coi cây sau là đã biên
  dịch và chạy lại đúng nhị phân của cây trước, nên "82/82 giống" không chứng minh gì. Lượt dùng được chạy `cargo clean -p macon-engine`
  khi đổi cây, và mỗi dòng đo in `CARGO_MANIFEST_DIR` để chứng minh nhị phân thuộc cây nào. Các lượt A/B trước b5 dùng chung thư mục như
  vậy thì không có bằng chứng này; chưa kiểm được từng lượt vì log đã xoá. Để bù, lượt này so thêm `d18b945` (`main` trước b4): cũng 82/82 và 58/58 dòng
  giống, nên kết luận `Off` không đổi qua b4 và b5 vẫn đứng. b8 và b7 phải giữ cách đo này.

  **Kit** (`changes/WP-MSAA-mutations.md` mục "b5"): 21 đột biến mới, **38/38 cặp `KILLED`**; 18 đột biến cũ có điểm vá hay oracle đổi, 31/31 cặp.
  Lượt đầu để lộ ba chỗ test yếu, đã sửa rồi chạy lại. Self-test của kit qua.

  **Cổng ở `c823b08`** (`b5-gate-1`, một lượt, `REMOTE_EXIT=0`, log không lọc; chạy trên commit có cùng cây `5ec8538`, sau đó hai commit tài
  liệu được tách lại): các lệnh như b4, 37 khối test đều ok, **1.384 qua** = 1.364 + 20 test mới (trừ một test bỏ), 0 đỏ, 32 bỏ qua
  `#[ignore]`; 282 test của `tools/`; `check_boundaries`, `generate_codemap --check`, `check_user_docs`, wasm32 đều qua. `FAILED` 0,
  `SKIPPED:` **0**, `SKIPPED-CAPABILITY:` 3 như b4 (hai dòng `msaa-scissor-leak`, một dòng không có VRAM riêng). Các dòng `panicked` là
  test `should_panic` hay `catch_unwind`. Sau `c823b08` chỉ đoạn này của tài liệu đổi.

  **Chưa kiểm sau b5:** test 4 mẫu trên WARP và lavapipe của CI (chạy khi PM đẩy), nơi scissor sạch; RTX và giá tạo lại attachment mỗi khung
  (#116); đường cửa sổ (b7); năng lực P, C thật (E-D3b). Giá CPU của `choose_samples` vẫn chưa đo.
- 2026-12-17, **b5 fix1: Codex vòng 1** (không chặn; hai điểm nên sửa, hai điểm nhỏ; cả bốn đúng). Không đổi API công khai, `Cargo.*`, shader.

  | Commit | Nội dung |
  |---|---|
  | `0b2845b` Check the image of the last frame after a sample change | mục 2 |
  | `3508b0a` List retired mutants in the MSAA kit report | mục 3 |
  | `891a17c` Draw the whole frame at one sample on a refused target | mục 1, hai test, CODEMAP |
  | `2a255ae` Add the b5 fix1 mutants to the MSAA kit | MS-107 đến MS-111; điểm vá của MS-46, 99, 100, 101 theo mã mới |

  1. **Lỗi khai báo attachment từng bị nuốt** (`plan.declare(..).ok()`): viewport vẽ 4 mẫu, lớp chính vẽ 1 mẫu, không đếm. Nay cả khung
     1 mẫu, đếm một lần (3.4). Luật áp dụng cả khi chính **texture viewport** không khai được vì attachment đã chiếm id: trước đây viewport đó
     bị bỏ dù `Off` vẽ được. Số mẫu của từng pass vẫn khớp đích của nó (I-8 theo nghĩa pipeline không vỡ); cái bị vi phạm là một số mẫu cho cả
     khung. Sản phẩm chưa chạm tới: luôn 1 mẫu tới b6, và một khung phải có ít nhất 32.768 viewport (mỗi cái một cỡ riêng, tốn hai id;
     65.535 nếu chung một cỡ khác cỡ đích).
     Đường C không đổi: nó không vẽ lớp chính nên không khai attachment của lớp chính. Khung hạ theo cách này đã qua `choose_path` với 4 mẫu nên
     đi F hoặc D, không bao giờ P: vẽ lại nhiều hơn cần, không sai ảnh.
  2. **Khung cuối của `four_to_one_samples_redraws_everything`** nay đòi `Ok` và so ảnh với `Off`. Ca có năng lực P dùng cảnh đục, mép nguyên
     pixel. Với cảnh cũ (chữ, bóng, mép bo) ảnh P lệch `Off` tới **40/255** (đo ở `b5f1-red-1`), không phải lỗi MSAA: đường P hôm nay nạp `R`
     rồi vẽ đè cả danh sách, chưa cắt vùng và chưa xoá nền vùng hỏng (E-D3b, sản phẩm tắt P).
  3. `run.py --report` in thêm hàng và chi tiết cho lần chạy không còn trong kit (mã trong `RETIRED`, hay oracle đã bỏ), nên dòng tổng khớp số hàng.
  4. Hàng b5 của mục 5: `choose_path` nhận số mẫu hiệu lực.

  **Đỏ trước** (home1, `b5f1-red-1`: mã cũ, test mới và trần `TargetId` chỉ có ở bản test):
  `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --nocapture --test-threads=1 a_refused_target_id
  a_frame_lowered_by_target four_to_one_samples`, mã thoát 101, 1 qua, 2 đỏ.

  | Test | Kết quả với mã cũ |
  |---|---|
  | `a_refused_target_id_draws_the_whole_frame_at_one_sample` | trần 7 id: số mẫu `[4, 4, 4, 4, 4, 1]`, đòi `[1; 6]` |
  | `a_frame_lowered_by_target_ids_stays_at_one_sample` | `[4; 5]`, đòi `[1; 5]` |
  | `four_to_one_samples_redraws_everything` | xanh (mã sản phẩm đúng, test trước đây yếu); bằng chứng là MS-111 |
  | self-test `test_report_totals_match_its_rows_for_retired_mutants` | đỏ: thiếu hàng của MS-44, MS-45 và oracle đã bỏ |

  Trần thật (65.536) vẫn chỉ kiểm trên CPU (`declare_stops_at_the_last_target_id`); hai test GPU hạ trần xuống 1–8 id bằng `Gpu::target_ids`.

  **Kit** (`b5f1-kit-1`, `--only MS-24,MS-26,MS-46,MS-99,MS-100,MS-101,MS-107,MS-108,MS-109,MS-110,MS-111`): nền 11/11 `PASS`; phần mới **5 đột
  biến, 7/7 cặp `KILLED`**; 6 đột biến cũ có điểm vá hay oracle đổi, 12/12 cặp. Self-test: 26 test qua.

  **A/B `Off` SẠCH cho cả chuỗi b1–b5** (`b5f1-ab-2`, PM yêu cầu vì các lượt b2–b4 không có bằng chứng nhị phân thuộc cây nào): `main` trước b1
  là `2afadaa` (merge #139), nhánh là `2a255ae`; sau đó chỉ tài liệu đổi. **82/82 tệp giống từng SHA-256, 82/82 dòng số đo giống.** Không phải bisect.

  ```sh
  # hai cây bằng `git archive` vào một thư mục ngoài repo, rồi trong thư mục đó, với t = main rồi t = head:
  export CARGO_TARGET_DIR=$PWD/target/$t      # mỗi cây một thư mục riêng
  (cd $t && cargo test -p macon-engine --locked --test offscreen --no-run)
  (cd $t && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab -- --ignored --nocapture --test-threads=1)
  (cd $CARGO_TARGET_DIR/tmp/rt1-ab && sha256sum *)
  ```

  Nhị phân thuộc cây nào, kiểm trước khi chạy: dòng `Compiling macon-engine (…/main/…)` rồi `(…/head/…)`; SHA-256 của hai nhị phân khác nhau
  (`87a27c24…`, `f79833d7…`); đường dẫn cây nằm trong chính nhị phân; và mỗi dòng số đo in `CARGO_MANIFEST_DIR`. Tên băm của nhị phân ở hai
  cây lại **giống nhau** (`offscreen-7f56e2f8f91384ba`), nên dùng chung thư mục thì chúng đè lên nhau: đúng cái bẫy của `b5-ab-px-1`.
  `tests/offscreen/rt1_ab.rs` và `Cargo.lock` của hai cây giống hệt. Số đo in quanh `OffscreenRenderer::render_attempt` của bản sao, nên có đủ
  cả 58 ca và 24 khung headless; vì vậy các tổng lớn hơn bảng của b4 fix1 và b5, vốn chỉ cộng 58 ca.

  | Chỉ số, tổng 82 khung | `main` `2afadaa` (trước b1) | nhánh `2a255ae` |
  |---|---:|---:|
  | submit | 82 | 82 |
  | số pass | 416 | 416 |
  | lô vẽ | 778 | 778 |
  | `instance_bytes` | 164.064 | 164.064 |
  | `targets_created` | 161 | 161 |
  | `transient_peak_bytes` | 1.233.420 | 1.233.420 |
  | `scene_target_bytes` | 1.100.800 | 1.100.800 |
  | byte giữ (`gpu_bytes_held`), cộng các khung | 347.568.100 | 347.568.100 |
  | `effects_skipped` | 0 | 0 |

  Lượt này so hai đầu chuỗi, nên thay được kết luận của các A/B b1–b4 cho HEAD; nó không chứng minh riêng từng commit ở giữa.

  **Cổng ở `a4ee567`** (`b5f1-gate-1`, một lượt, `REMOTE_EXIT=0`, log không lọc), các lệnh như b5: 37 khối test đều ok, **1.386 qua** = 1.384 +
  2 test mới, 0 đỏ, 32 bỏ qua `#[ignore]`; 282 test của `tools/`; `check_boundaries`, `generate_codemap --check`, `check_user_docs`, wasm32
  đều qua. `FAILED` 0, `SKIPPED:` **0**, `SKIPPED-CAPABILITY:` 3 như b5. Sau `a4ee567` chỉ đoạn này của tài liệu đổi.

  **Chưa kiểm sau fix1:** như b5. Thêm: giới hạn `TargetId` thật trên GPU (cần hàng chục nghìn texture); đường P chỉ được so ảnh trên cảnh đục, ở 1 mẫu.
- 2026-12-17, **b6: API công khai offscreen và headless.** Từ `main` `a177fce` (merge #145). Không đụng cửa sổ, shader, golden, `Cargo.*`, ADR, `.github`.

  | Commit | Nội dung |
  |---|---|
  | `e038321` Publish effects_degraded in Diagnostics and FrameStats | nối bộ đếm nội bộ của b4 ra hai kiểu công khai |
  | `5289bb2` Add the Msaa option to offscreen and headless | `graphics/msaa.rs`, hai cấu hình, `Error::Unsupported`, `require_msaa` |
  | `a34ba41` Check every GPU golden at four samples too | `tests/common/golden.rs`; bốn bộ vẽ mỗi golden |
  | `bd274f2` Compare every A/B case at X4 with Off | `rt1_ab.rs` thêm phép so trong bộ nhớ |
  | `ae1717a` Run the clip tests at four samples | `tests/clip.rs` theo 3.9 |
  | `fc919ac` Document MSAA in the SDK guide | `SDK.md` mục 1, 5, 7, 8 |
  | `57e6e48` Regenerate the code map for Msaa | CODEMAP |
  | `7d954c4` Add the b6 mutants to the MSAA kit | MS-19, MS-106, MS-112 đến MS-128 |
  | `2ff5c33` Fail the b6 oracles at an assertion | hai test dừng ở `expect` hoặc lúc biên dịch |
  | `2e715bb` Prove the X4 image tests can fail | MS-129 |
  | `e3b0927` State that the X4 tolerance is for opaque targets | chỉ rustdoc của `Msaa` (sau lượt A/B) |

  **Mọi dòng `pub` thêm vào** (`git diff a177fce HEAD -- crates/macon-engine/src`; không dòng `pub` nào bị bớt, đổi tên hay đổi chữ ký):

  | Chỗ | Thêm |
  |---|---|
  | `src/graphics/mod.rs` | `pub mod msaa;` |
  | `src/graphics/msaa.rs` | `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)] #[non_exhaustive] pub enum Msaa { #[default] Off, X4 }` |
  | `src/offscreen.rs` | trường `OffscreenConfig::msaa: Msaa`; `#[must_use] pub const fn with_msaa(mut self, msaa: Msaa) -> Self` |
  | `src/headless.rs` | trường `HeadlessConfig::msaa: Msaa`; `#[must_use] pub const fn with_msaa(mut self, msaa: Msaa) -> Self` |
  | `src/error.rs` | biến thể `Error::Unsupported(String)` |
  | `src/resource/mod.rs` | trường `Diagnostics::effects_degraded: u64` |
  | `src/profile.rs` | trường `FrameStats::effects_degraded: u64` |

  `OffscreenConfig`, `HeadlessConfig`, `Error`, `Diagnostics`, `FrameStats` đã là `#[non_exhaustive]` từ trước, nên không struct literal hay `match` đầy đủ nào ở ngoài
  crate vỡ. `effects_skipped` trước đây cũng được thêm vào hai kiểu đó bằng đúng cách này.

  **Hành vi.** `X4` hỏi `get_texture_format_features` của định dạng đích một lần, trước khi xin device; thiếu `MULTISAMPLE_X4` hoặc `MULTISAMPLE_RESOLVE` thì
  `Error::Unsupported` nêu tên adapter và định dạng. `Off` không hỏi gì. Headless báo lỗi đó ở khung đầu được vẽ, vì nó tạo bộ vẽ lúc đó. `Diagnostics` đếm ở mọi mức
  profiler; `FrameStats` theo mức như các trường khác.

  **Đỏ trước** (home1, `msaab6-red-1`: mã cũ, test mới; mỗi lệnh `cargo test -p macon-engine --locked …`, mỗi lệnh mã thoát **101**):

  | Test | Lệnh | Lỗi với mã cũ |
  |---|---|---|
  | `gpu::targets::tests::unsupported_format_is_a_named_error` | `--lib -- --exact …` | không có `require_msaa`, `msaa_supported`, `Error::Unsupported` |
  | `msaa_defaults_to_off` | `--test api_hygiene -- --exact …` | không có `graphics::msaa`, trường `msaa`, `with_msaa` |
  | `msaa::effects_degraded_is_public_and_counts_each_frame_once` | `--test offscreen -- --exact …` | không có trường `effects_degraded` ở `FrameStats` và `Diagnostics` |
  | doctest của `HeadlessConfig::new` | `--doc HeadlessConfig::new` | 1 failed (E0432, E0599) |

  Cả bốn là lỗi biên dịch đúng nguyên nhân (API chưa có), không phải khẳng định đỏ lúc chạy; khẳng định biết đỏ là nhờ kit. Sau khi có mã, cả bốn xanh.

  **Golden ở `X4`** (cổng `msaab6-gate-1`, home1, adapter phần mềm và mặc định đều là llvmpipe LLVM 15.0.7): **17/17 golden GPU và 4/4 ca `gradient_*` qua với cùng tệp, cùng dung sai 3;
  0 tệp golden đổi.** Ảnh `X4` của 17 golden GPU giống ảnh `Off` từng byte (0 pixel lệch).

  | Golden | Lệch lớn nhất so với tệp, ở `X4` | Pixel `X4` khác `Off` |
  |---|---:|---:|
  | `shapes_1x`, `shapes_1_25x`, `shapes_1_5x` | 1/255 | 0 |
  | `text_1x`, `text_1_5x`, `text_2x` (cả NFC và NFD) | 1/255 | 0 |
  | `viewport_1x` | 0 | 0 |
  | `emoji_1x`, `emoji_2x` | 1/255 | 0 |
  | `rtl_hebrew_100, 125, 150, 200`, `rtl_arabic_100, 125, 150` | 1/255 | 0 |
  | `rtl_arabic_200` | 2/255 | 0 |
  | `gradient_1x`, `1_25x`, `1_5x`, `2x` (so với golden CPU) | 1/255 | test không in số này; 0 pixel quá dung sai, như `Off` |

  **`X4` so với `Off`** (`x4_matches_off_in_every_ab_case`, chạy mặc định, llvmpipe LLVM 15.0.7): 82/82 ảnh giống từng byte, 0 pixel lệch, số pass, lô vẽ và
  `instance_bytes` bằng nhau, 0 khung bị hạ. Trần cho adapter khác: một mã ở texel của đích (6.2). **Đính chính (b6 fix1):** ở lượt này số đo của
  24 khung headless là giá trị mặc định, nên phần số đo chỉ đúng cho 58 ca; fix1 đo lại cả 82.

  **Clip ở `X4`** (3.9). Cả 8 test cũ chạy `Off` rồi `X4`. Ở home1 có **7** dòng `SKIPPED-CAPABILITY: msaa-scissor-leak` (dự kiến ≤ 8), mỗi test một dòng:
  `nested_clips_show_only_the_intersection`, `clip_inside_a_viewport_only_applies_inside_it`, `group_does_not_affect_later_or_earlier_primitives_and_keeps_order`,
  `clip_partly_or_fully_outside_the_target_does_not_fail`, `clip_with_text_rect_and_viewport_cuts_all_of_them`, `nothing_outside_the_clip_changes_at_every_dpi`,
  `viewport_is_cut_by_outer_clip_and_matches_viewport_rounding`. `disjoint_nested_clips_draw_nothing_and_skip_the_text` chạy thật ở `X4` (không lệnh vẽ nào có scissor). Phép dò: hàng trên
  102, cột trái 52, góc 8 pixel. Test đi kèm `x4_scissor_leak_is_only_the_top_row_and_left_column` qua: 48 cảnh, 1.384 pixel lọt ở hàng trên, 1.079 ở cột trái, 0 chỗ khác.
  Trên adapter sạch số dòng phải là 0: chờ CI (WARP, lavapipe).

  **A/B `Off`** (`msaab6-ab-1`, kịch bản của b5 fix1: hai cây bằng `git archive`, mỗi cây một `CARGO_TARGET_DIR`): **82/82 tệp giống từng SHA-256, 82/82 dòng số đo giống.**
  Dòng `Compiling` nêu `…/main/…` rồi `…/head/…`; SHA-256 của hai nhị phân khác nhau (`777de6ab…`, `41bad2c0…`) dù cùng tên băm; đường dẫn cây nằm trong nhị phân; mỗi dòng đo in
  `CARGO_MANIFEST_DIR` của đúng cây. `tests/offscreen/rt1_ab.rs` của hai cây **khác nhau** lần này (nhánh tách các ca ra hàm nhận `Msaa`); 82 tên tệp và 82 ảnh vẫn trùng.

  | Chỉ số, tổng 82 khung | `main` `a177fce` | nhánh `2e715bb` |
  |---|---:|---:|
  | submit | 82 | 82 |
  | số pass | 416 | 416 |
  | lô vẽ | 778 | 778 |
  | `instance_bytes` | 164.064 | 164.064 |
  | `targets_created` | 161 | 161 |
  | `transient_peak_bytes` | 1.233.420 | 1.233.420 |
  | `scene_target_bytes` | 1.100.800 | 1.100.800 |
  | byte giữ (`gpu_bytes_held`), cộng các khung | 347.568.100 | 347.568.100 |
  | `effects_skipped` | 0 | 0 |

  **Kit** (`changes/WP-MSAA-mutations.md` mục "b6"): **20 đột biến, 32/32 cặp `KILLED`** (MS-19, MS-106, MS-112 đến MS-129). Lượt đầu 24/26: hai cặp còn lại không sống mà dừng sai chỗ
  (`expect`, lỗi biên dịch); sửa hai test rồi chạy lại. MS-129 (pipeline 4 mẫu chỉ ghi 3 mẫu) chứng minh các test ảnh viết sau mã biết đỏ: `rt1_ab`, golden hình, gradient, emoji,
  chữ RTL, clip. Đột biến cũ không chạy lại. Self-test của kit: 26 test qua.

  **Cổng ở `deead5c`** (`msaab6-gate-1`, một lượt, `REMOTE_EXIT=0`, log không lọc), các lệnh như b5: 37 khối test đều ok, **1.400 qua** (b5 fix1: 1.386), 0 đỏ, 32 bỏ qua `#[ignore]`;
  282 test của `tools/`; `check_boundaries`, `generate_codemap --check`, `check_user_docs`, wasm32 đều qua. `FAILED` 0, `SKIPPED:` **0**, `SKIPPED-CAPABILITY:` **10** = 3 như b5 + 7 dòng
  clip ở trên. Các dòng `panicked` là test `should_panic` hay `catch_unwind` có từ trước. Sau `deead5c` chỉ đoạn này và bảng golden của tài liệu đổi.

  **Lệch so với kế hoạch, và chỗ kế hoạch chưa nói** (không có mâu thuẫn chặn):
  1. Bộ đếm nội bộ `Accounting::effects_degraded` của b4 **bị bỏ**, `Gpu::end_attempt` cộng thẳng vào `Diagnostics`: giữ cả hai là hai nguồn cho một số.
  2. Phép so golden có ba bản sao gần giống nhau (`offscreen.rs`, `text_color.rs`, `text_rtl_golden.rs`); nay một bản ở `tests/common/golden.rs`, dung sai mỗi ca giữ nguyên.
     `MACON_UPDATE_GOLDEN` vẫn chỉ ghi từ adapter phần mềm ở `Off`, không bao giờ từ `X4`. `MsaaRenderer` đòi khung thật sự vẽ ở số mẫu đã xin (`transient_peak_bytes`), nên một lượt
     `X4` không thể âm thầm vẽ 1 mẫu mà vẫn qua.
  3. 24 khung thiếu hạn mức của `rt1_ab` **vẽ ở 4 mẫu**, không bị hạ: N1–N4 chỉ hỏi `ResourceBudget`; hạn mức `GpuLayer` chỉ quyết texture nào được giữ qua khung. Đúng 3.5; SDK ghi rõ.
  4. `WindowConfig::msaa` trong khối mã của 3.1 thuộc b7. b7 phải hỏi `get_texture_format_features` với định dạng surface thật: `require_msaa` nhận định dạng làm tham số.
  5. Danh sách `#[non_exhaustive]` ở `CLAUDE.md` chưa có `Msaa` (không thuộc phạm vi b6; `SDK.md` mục 1 có). Đã thêm ở b6 fix1.

  **Chờ CHỦ DỰ ÁN quyết.** b6 làm theo khuyến nghị, chưa phải quyết định: **Q-M1** mặc định `Off`; **Q-M2** chỉ `Off` và `X4` (`#[non_exhaustive]` nên thêm mức sau không vỡ mã ngoài);
  **Q-M3** không tự bật 4x ở đâu cả, để WP-PATH xét. Đổi Q-M1 sau khi phát hành là đổi hành vi của ứng dụng đang chạy, nên cần trả lời trước khi phát hành.

  **Chưa kiểm sau b6:** golden, `rt1_ab` và clip ở `X4` trên WARP và lavapipe của CI (chạy khi PM đẩy; clip 4x chính xác từng pixel mới chỉ có bằng chứng của phép dò b0 ở hai adapter đó);
  adapter thật không có 4 mẫu (nhánh lỗi kiểm bằng hàm thuần và bằng hook chỉ có ở bản test); RTX (#116); cửa sổ (b7); trình duyệt.
- 2026-12-17, **b6 fix1: job Windows đỏ và Codex b6 vòng 1** (1 chặn, 3 nên sửa, 2 nhỏ; cả 6 đúng, không bác bỏ mục nào). Từ `ae30e99`. Không đổi API,
  `src/`, shader, golden, `Cargo.*`, `.github`.

  | Commit | Nội dung |
  |---|---|
  | `3e2c6f3` Key scissor probe results by adapter identity | mục 3 |
  | `ee3f24d` Judge X4 clip pixels against the Off image | job Windows đỏ; mọi khẳng định về pixel nêu test, mức MSAA, scale |
  | `e8392fd` Measure every headless frame in the A/B comparison | mục 2 |
  | `9daaa2b` Keep MACON_UPDATE_GOLDEN away from kit oracles | mục 4, self-test |
  | `1c091ce` Add the b6 fix1 mutants to the MSAA kit | MS-130 đến MS-133 |
  | `2f28711` State the profile level behind effects_degraded | mục 5 |
  | `9ed1a59` List Msaa among the non-exhaustive types | một dòng |

  **Job `check (windows-latest)` đỏ ở `ae30e99`** (WARP `Microsoft Basic Render Driver`, Dx12, driver 10.0.26100.33648):
  `group_does_not_affect_later_or_earlier_primitives_and_keeps_order`, `(0,48) [25, 25, 28, 255]`, đòi nền 26 ± 1. Thông báo không nêu mức MSAA hay scale. Suy ra từ dữ liệu:

  1. **Scale 2.** `(0,48)` là nền ở scale 1 (cách mọi hình ít nhất 8 pixel) và 2, là dải xanh lá ở 1,25 và 1,5. Chỉ ở scale 2 nó kề một hình: hình xanh dương kết thúc đúng
     ở `24 × 2 = 48`, nên tâm hàng 48 cách cạnh 0,5 pixel, đúng điểm kẹp 0 của độ phủ SDF (`0,5 − d`). Nó cũng là pixel nền ĐẦU TIÊN mà vòng lặp gặp ở scale đó: cột 0 không có ý
     nghĩa gì. Đây không phải scissor lọt: phép dò trả `Clean`, và một mẫu lọt cho mã 137–139, không phải 28.
  2. **`X4`, không phải `Off`.** `main` `a177fce` (CI run 50034360517) vẽ đúng cảnh đó ở `Off`, cùng driver, cùng `rect.wgsl`, và xanh: B của `Off` ≤ 27.
  3. **`Off` = 27, `X4` = 28.** Trong CHÍNH lượt đỏ, `x4_scissor_leak_is_only_the_top_row_and_left_column` xanh: nó vẽ cùng cảnh, cùng scale, và đòi mọi pixel `X4` lệch `Off`
     tối đa 1. Nên `Off` ≥ 27.

  Vậy `X4` lệch `Off` **đúng một mã**, trong trần có sẵn của 6.3 (đích đục). Test đỏ vì áp ngưỡng tuyệt đối của `Off` thẳng lên `X4`, khi `Off` trên WARP đã dùng hết ngưỡng đó:

  | Mã B | Độ phủ xanh dương cần có (nền 0,1 = mã **25,5**, nằm đúng giữa 25 và 26) |
  |---:|---|
  | 26 | 0 đến 0,00063 |
  | 27 (`Off`) | 0,00063 đến 0,00127 |
  | 28 (`X4`) | 0,00127 đến 0,00194 |

  Hai độ phủ lệch nhau nhiều nhất 0,0013, và cả hai dưới 1/512 = 0,00195 pixel, cỡ sai số toạ độ nội suy đã biết của D3D (CI #130; `rect.wgsl` vẫn nội suy `local`, có từ trước
  MSAA, xem 6.6). **Chưa biết:** vì sao WARP nội suy khác nhau giữa 1 và 4 mẫu. Và 27/28 là suy luận, chưa phải số đọc trực tiếp: CI mới sẽ in cả hai giá trị ở dòng
  `MEASURED msaa-clip-one-code`.

  **Sửa.** Pixel `X4` được phán theo pixel `Off` cùng adapter (`judge` trong `tests/clip.rs`): `Off` phải qua ngưỡng tuyệt đối CŨ, không đổi số nào; `X4` lệch nó tối đa một mã ở
  cả bốn kênh. So với trước, `X4` bị ép chặt hơn ở vùng màu (trước: `> 250`, `< 5`) và rộng hơn đúng một mã ở chỗ `Off` đã nằm ở mép ngưỡng. Một mẫu scissor lọt lệch hơn 100 mã nên vẫn
  đỏ. Khẳng định về pixel của các test clip nay in test, mức MSAA, scale, adapter, toạ độ, giá trị `Off` và `X4`, và màu phải có.

  **Nhánh `X4` mới có chạy thật không?** home1 lọt scissor nên bỏ qua nhánh đó. Thử riêng trên bản sao, coi kết quả dò là `Clean` (`msaab6f1-exp-2`): **7/7** test clip có scissor đỏ ở
  `X4`, đúng chỗ lọt, vd. `test=nested_clips_show_only_the_intersection msaa=X4 scale=1 adapter="llvmpipe (LLVM 15.0.7, 256 bits)": (29,19) Err("Off [25, 25, 25, 255], X4 [139, 20, 20,
  255]: X4 phải lệch Off tối đa 1 mã mỗi kênh (màu đúng: nền [26, 26, 26] +-1)")`.

  **Codex b6 vòng 1**

  1. *(chặn)* **Bằng chứng clip `X4` trên adapter sạch.** CI của `ae30e99`:

     | Adapter | `PASS msaa-scissor-exact` của `tests/clip.rs` | Của `lib` | Dòng `MEASURED` |
     |---|---|---|---|
     | lavapipe, `llvmpipe (LLVM 22.1.2, 256 bits)`, Vulkan | **7/7** test có scissor | 2 (`scenes=12`, `scenes=20`) | `msaa-engine-clip … probe=Clean scenes=20 top_row=0 left_column=0 corner=0 values=-`; `msaa-engine-clip-public … probe=Clean scenes=48 top_row=0 left_column=0` |
     | WARP, `Microsoft Basic Render Driver`, Dx12 | 6/7; test thứ bảy là ca đỏ ở trên | 2 (`scenes=12`, `scenes=20`) | như hàng trên: cùng số cảnh, cùng 0 |

     Bảy test: `clip_inside_a_viewport_only_applies_inside_it`, `clip_partly_or_fully_outside_the_target_does_not_fail`, `clip_with_text_rect_and_viewport_cuts_all_of_them`,
     `group_does_not_affect_later_or_earlier_primitives_and_keeps_order`, `nested_clips_show_only_the_intersection`, `nothing_outside_the_clip_changes_at_every_dpi`,
     `viewport_is_cut_by_outer_clip_and_matches_viewport_rounding`. Lượt WARP có một test đỏ, nên bằng chứng sạch đầy đủ chỉ tính SAU khi CI của đầu nhánh đã sửa xanh:
     **Log CI của đầu `d027538` (run 50051131143, 6/6 job xanh):** cả hai adapter sạch chạy đủ 7/7 test clip ở `X4` và in `PASS msaa-scissor-exact`; `probe=Clean` ở cả hai (`top_row=0 left_column=0`). Trên WARP, 6 test có `pixels_off_by_one_code=0`; riêng `group_does_not_affect_later_or_earlier_primitives_and_keeps_order` ở `X4` scale 2 có `pixels_off_by_one_code=52 past_the_absolute_threshold=40`: đúng chênh một mã so với `Off` mà quy tắc §6.3 cho phép ở nền đục (ca đỏ của lượt trước), không có pixel nào lệch quá một mã so với ảnh `Off`. Đây là số đo thật, xác nhận suy luận 27/28 ở trên.
  2. **Số đo của 24 khung headless** (`rt1_ab.rs`) từng là `FrameStats::default()`. Nay đọc `Context::frame_stats` sau từng khung, gồm khung cuối (thêm một lần hẹn giờ chỉ để đọc), đòi
     đúng id của khung và `passes > 0`, đòi tổng từng khung bằng `Diagnostics`, và kiểm riêng khung 24. Đo lại ở home1: 82/82 ảnh giống từng byte; tổng 82 khung ở `X4` là 416 pass, 778 lô,
     164.064 `instance_bytes`, bằng `Off` ở từng khung và bằng bảng A/B của b6.
  3. **Kết quả dò nhớ một lần cho cả tiến trình.** Nay nhớ theo định danh adapter; mỗi lần dùng xin lại adapter đúng cách bộ vẽ xin và đòi tên trùng với bộ vẽ đang dùng. API công khai chỉ cho
     tên của bộ vẽ, nên backend và driver là của adapter vừa xin, không đọc được từ chính bộ vẽ.
  4. **`MACON_UPDATE_GOLDEN`** bị gỡ khỏi môi trường của mọi oracle. Đỏ trước: self-test `test_oracles_never_see_the_golden_update_flag` thấy biến này ở tiến trình con. Kiểm cả đường:
     `MACON_UPDATE_GOLDEN=1 run.py --only MS-129` ở home1, 25 tệp golden giữ nguyên SHA-256.
  5. `SDK.md` mục MSAA ghi điều kiện `ProfileLevel::Counters` và nêu `Diagnostics` đếm ở mọi mức đo.
  6. Lệnh tái lập của `msaab6-kit-1` liệt kê đủ 19 mã (kiểm bằng `select()`: 19 đột biến, 26 cặp, đúng số của lượt đó).

  Thêm: `Msaa` vào danh sách `#[non_exhaustive]` của `CLAUDE.md`.

  **Kit** (`msaab6f1-kit-1`, `--only MS-130,MS-131,MS-132,MS-133`): nền 3/3 `PASS`, **4/4 `KILLED`**. Với `rt1_ab.rs` CŨ của `ae30e99`, MS-130 và MS-131 **`SURVIVED`**: đúng lỗ hổng Codex nêu.
  MS-129 chạy lại vì các test ảnh đổi: 6/6 `KILLED`. Self-test: 27 test qua. A/B `Off` không chạy lại: `git diff ae30e99 -- crates/macon-engine/src` rỗng.

  **Cổng ở `88e0fe4`** (`msaab6f1-gate-1`, một lượt, `REMOTE_EXIT=0`, log không lọc), các lệnh như b6: 37 khối test đều ok, **1.402 qua** = 1.400 + 2 test mới, 0 đỏ, 32 bỏ qua `#[ignore]`; 282 test của
  `tools/`; `check_boundaries`, `generate_codemap --check`, `check_user_docs`, wasm32 đều qua. `FAILED` 0, `SKIPPED:` **0**, `SKIPPED-CAPABILITY:` **10** như b6 (7 dòng `msaa-scissor-leak` của
  `tests/clip.rs`, 2 của `lib`, 1 khác). 0 tệp golden đổi. Sau `88e0fe4` chỉ đoạn này của tài liệu đổi.

  **Chưa kiểm sau fix1:** job Windows (WARP) và lavapipe của CI ở đầu nhánh mới (chờ PM đẩy); còn lại như b6.
- 2026-12-17, **b7: cửa sổ và `PostMultiplied`.** Nhánh `feat/wp-msaa-b7` từ `main` `f92e868` (merge #146). Không đổi shader, golden (0 tệp),
  `Cargo.*`, `deny.toml`, `.github`, ADR. Mặc định vẫn `Off`; không bật 4x ở đâu cả (Q-M3).

  | Commit | Nội dung |
  |---|---|
  | `7555b6e` Let the window renderer draw at four samples | `surface.rs`: `window_gpu`, `surface_format`, `surface_features` (móc test), `settle_frame`; `unpremultiply.rs`: byte mỗi pixel từ `output_format`, thả attachment rảnh trước khi từ chối; `gpu/window_msaa_tests.rs`; CODEMAP |
  | `bfff7b5` Add the Msaa option to WindowConfig | `runtime/event.rs`, `platform/mod.rs` truyền `config.msaa`; `tests/api_hygiene.rs`; CODEMAP |
  | `c9fc436` Document the window MSAA option in the SDK guide | `SDK.md` mục MSAA |
  | `b40c356` Add the b7 mutants to the MSAA kit | MS-20, MS-134 đến MS-143 |
  | `a09a82a` Record the b7 results of WP-MSAA | mục 9.3, 10 của tệp này; `WP-MSAA-mutations.md` |
  | `299578a` Keep the staging tests module private | sửa lỗi gate lần 1 (xem "Gate"), chỉ mã `cfg(test)` |

  Trạng thái của `7555b6e` (nền tảng truyền `Msaa::Off`) được dựng riêng ngoài repo để sinh CODEMAP của chính commit đó và kiểm
  `cargo fmt --check && cargo clippy --workspace --all-targets --locked -- -D warnings` (`msaab7-c1check`, `REMOTE_EXIT=0`).

  **Mọi dòng `pub` thêm vào API công khai** (`git diff f92e868 HEAD -- crates/macon-engine/src`; không dòng `pub` công khai nào bị bớt hay đổi chữ ký):

  | Chỗ | Thêm |
  |---|---|
  | `src/runtime/event.rs` (xuất ở `platform::WindowConfig`) | trường `WindowConfig::msaa: Msaa`; `#[must_use] pub const fn with_msaa(mut self, msaa: Msaa) -> Self` |

  `WindowConfig` đã là `#[non_exhaustive]` từ trước (`runtime/event.rs`, có doctest `compile_fail,E0639`), nên thêm trường không làm vỡ struct literal
  nào ở ngoài crate. Phần còn lại của diff là `pub(super)`/`pub(in crate::gpu)` trong `gpu` (`window_gpu`, `WindowGpu`, `settle_frame`,
  `staging_bytes_per_pixel`, `PostMultipliedOutput::staging`; `PostMultipliedOutput::new` nay trả `Result<Self, Error>`) và hàm test. Q-M11: PM
  đã trả lời "công khai ở b7" (9.4); vẫn ghi **chờ chủ dự án** cùng Q-M1 đến Q-M3, vì đổi API công khai sau khi phát hành tốn hơn.

  **Hành vi.**
  1. `Renderer::new` (nay nhận `msaa`) đi qua `window_gpu`: chọn định dạng bề mặt như trước (`surface_format`: sRGB đầu tiên, không có thì đầu tiên),
     rồi `X4` hỏi `get_texture_format_features` của **chính định dạng đó** qua `require_msaa` (b6 fix1 mục 4) TRƯỚC khi xin device; thiếu
     `MULTISAMPLE_X4` hoặc `MULTISAMPLE_RESOLVE` ⇒ `Error::Unsupported` nêu adapter và định dạng, không lùi âm thầm. `Off` không hỏi gì. Bộ vẽ tạo
     bằng `Gpu::with_health(.., format, ..)`, nơi `output_format` đã có số byte (7.1); cửa sổ không có đường tính byte riêng nào thêm. Sau đó
     `set_samples(msaa.samples())`, như offscreen. Thứ tự trong hàm đổi so với `f92e868`: lấy capabilities của bề mặt trước khi xin device (chỉ cần
     adapter); `attach_health` vẫn ngay sau khi có device, trước `Gpu`.
  2. `Renderer::render` gọi `surface::settle_frame` sau error scope của khung: `PostMultipliedOutput::settle` như cũ, rồi `Gpu::finish_attachments`
     (nợ b4: "đường cửa sổ chưa gọi `finish_attachments`"). Khung vừa tạo attachment mà scope lỗi ⇒ thả attachment, `RETRY_AFTER_FRAMES` (8) lần
     thử sau vẽ 1 mẫu.
  3. `PostMultiplied` (3.6): khung resolve vào đích trung gian (màu nhân trước), pass chia alpha vẫn 1 mẫu; mã vẽ không đổi, chỉ số mẫu của bộ
     vẽ. `staging_bytes` không còn `unwrap_or(4)` (nợ b1): byte mỗi pixel lấy MỘT lần ở `PostMultipliedOutput::new` qua `output_format`, cùng hàm
     với mọi target; định dạng không có số byte ⇒ `Error::Surface` nêu tên, `Renderer::new` trả lỗi đó. `staging()` không vừa trần cứng mà pool có
     attachment nhiều mẫu rảnh ⇒ thả chúng (`release_idle_attachments`) rồi kiểm lại; texture viewport rảnh và các ô khác giữ nguyên, như `Off`
     (từ 2026-12-25: ở mọi mức MSAA, còn thiếu thì texture viewport rảnh cũng nhường trước khi từ chối).
     Ở `Off` pool không có ô nhiều mẫu nên lời gọi trả 0 ngay (b4 fix1 mục 4): hành vi `Off` không đổi.
  4. `held_over_budget` của cửa sổ (`surface.rs`, 3.7 liệt kê) **không đổi**, đọc mã: sau khung, attachment chỉ còn nếu khung đã được cấp nó ở nhánh
     N1–N3, tức phần giữ cộng attachment đã ≤ trần lúc cấp và trần không đổi giữa khung; nhánh N4 đã thả attachment rảnh trước khi vẽ. Nên
     `held_over_budget` đúng chỉ khi phần KHÔNG phải attachment vượt trần, và thả attachment không làm nó sai đi. Chưa có test riêng cho lập luận này.

  **Đỏ trước** (home1, `msaab7-red-1`; cây HEAD ngoài repo với đúng bốn chỗ hành vi trả về mã `f92e868`, giữ chữ ký mới để test biên dịch được:
  `window_gpu` không hỏi khả năng và không đặt số mẫu, `settle_frame` không gọi `finish_attachments`, `staging()` không thả attachment, byte mỗi pixel
  `block_copy_size(None).unwrap_or(4)`). Lệnh `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked --no-fail-fast -- --nocapture
  --test-threads=1 window_msaa_tests`: **mã thoát 101**, 1 qua, 4 đỏ. Với `f92e868` nguyên vẹn các test mới không biên dịch được (chưa có `window_gpu`,
  `settle_frame`, `staging_bytes_per_pixel`, `WindowConfig::msaa`); suy ra từ mã, không chạy.

  | Test | Kết quả với mã cũ |
  |---|---|
  | `window_x4_asks_the_real_surface_format` | `Ok((Bgra8UnormSrgb, 1, false))`, đòi `Ok((Bgra8UnormSrgb, 4, false))` |
  | `a_failed_window_frame_releases_its_new_attachment` | attachment `128 × 96` tạo trong khung lỗi còn trong pool |
  | `staging_releases_idle_msaa_before_refusing` | ca "thiếu 1 byte": hai attachment rảnh (`8 × 8`, `128 × 96`) chưa thả |
  | `staging_format_without_a_byte_size_is_a_named_error` | `Depth24PlusStencil8` cho `Ok(4)`, đòi `Error::Surface` |
  | `post_multiplied_x4_matches_off` | **xanh**: mã cũ đã vẽ `X4` vào đích trung gian đúng khi số mẫu được đặt thẳng; bằng chứng biết đỏ là MS-141 |

  `window_config_with_msaa` và dòng `WindowConfig` của `msaa_defaults_to_off` (`tests/api_hygiene.rs`) không biên dịch với mã cũ (chưa có trường); bằng
  chứng khẳng định là MS-142, MS-143.

  **`post_multiplied_x4_matches_off`** (cảnh ba hình bo góc ở toạ độ lẻ, alpha 0,5/0,75/1, nền `α 0,4`, scale 1 và 1,5, `128 × 96`): llvmpipe LLVM 15.0.7
  **0 pixel lệch** ở cả hai scale (11.361 và 10.160 pixel alpha một phần). Quy tắc cho adapter khác theo 6.3, nền trong suốt: hai pixel phải đến được từ
  hai texel nhân trước lệch tối đa một mã, với phép chia là **bảng thật** của pass chia alpha trên chính adapter đó (`pass_table`, 256 × 256), không phải
  mô hình; không nới ngưỡng. Thông báo khi đỏ nêu test, `msaa`, scale, pixel, giá trị `Off`/`X4` và kỳ vọng. Trên WARP và lavapipe: chờ CI.

  **Kit** (`changes/WP-MSAA-mutations.md` mục "b7", `msaab7-kit-1`): **11 đột biến, 11/11 cặp `KILLED`** (MS-20 của 6.4, MS-134 đến MS-143), nền 7/7
  `PASS`, self-test 27 test qua. Đột biến cũ không chạy lại (không oracle cũ nào đổi).

  **A/B `Off`** (`msaab7-ab-1`, kịch bản của b5 fix1: hai cây bằng `git archive`, mỗi cây một `CARGO_TARGET_DIR`): `main` `f92e868`, nhánh `b40c356`
  (sau đó chỉ tài liệu trong `changes/` đổi). **82/82 tệp giống từng SHA-256, 82/82 dòng số đo giống.** Dòng `Compiling` nêu `…/main/…` rồi
  `…/head/…`; SHA-256 hai nhị phân khác nhau (`507f4833…`, `ab989ec4…`) dù cùng tên băm `offscreen-7f56e2f8f91384ba`; đường dẫn cây nằm trong nhị
  phân; mỗi dòng đo in `CARGO_MANIFEST_DIR` của đúng cây.

  | Chỉ số, tổng 82 khung | `main` `f92e868` | nhánh `b40c356` |
  |---|---:|---:|
  | submit | 82 | 82 |
  | số pass | 416 | 416 |
  | lô vẽ | 778 | 778 |
  | `instance_bytes` | 164.064 | 164.064 |
  | `targets_created` | 161 | 161 |
  | `transient_peak_bytes` | 1.233.420 | 1.233.420 |
  | `scene_target_bytes` | 1.100.800 | 1.100.800 |
  | byte giữ (`gpu_bytes_held`), cộng các khung | 347.568.100 | 347.568.100 |
  | `effects_skipped` | 0 | 0 |

  `rt1_ab` chỉ đi đường offscreen/headless. Đường cửa sổ ở `Off` không có A/B ảnh (cần cửa sổ); bằng chứng là đọc mã cộng test: `window_gpu` ở `Off`
  không hỏi khả năng và `set_samples(1)` không tạo pipeline nào (biến thể 1 mẫu đã có); `finish_attachments` không làm gì khi lần thử không tạo
  attachment; `staging()` ở `Off` chỉ thêm một lời gọi trả 0. Các test `PostMultiplied` có từ trước (`staging_*`, `post_multiplied_frame_is_one_submit`:
  1 submit, 2 pass) vẫn qua với cùng số.

  **Lệch so với kế hoạch, chỗ kế hoạch chưa nói** (không có mâu thuẫn chặn):
  1. Hàng b7 của mục 5 ghi tệp `gpu/surface.rs`, `unpremultiply.rs`, `platform/mod.rs`, `runtime/event.rs`; thêm `gpu/mod.rs` (đăng ký module test) và
     tệp test mới `gpu/window_msaa_tests.rs`, vì kit chỉ nhận oracle ở tệp test riêng (không đọc `mod tests` nội tuyến). Các hàm dựng khung, đọc ảnh
     của `unpremultiply::tests` mở `pub(in crate::gpu)` để dùng lại, không chép; `mod tests` vẫn riêng, các hàm đó xuất lại bằng
     `#[cfg(test)] pub(super) use tests::{..}` (`299578a`, xem "Gate").
  2. `MsaaAttachment` rảnh cũng làm từ chối đích trung gian ở đường lùi của cửa sổ: thả **chỉ** attachment (không thả texture viewport rảnh) để `Off`
     y như cũ; MS-138 ghim điều đó. **Đã đổi 2026-12-25:** ở mọi mức MSAA, thả attachment mà còn thiếu thì texture viewport rảnh cũng được thả trước
     khi từ chối; MS-138 nay ghim thứ tự đó (thả attachment là đủ thì texture viewport ở lại).
  3. `PostMultipliedOutput::new` đổi thành `Result` (định dạng không có số byte), thay cho việc loại ở kiểu: định dạng tới đó đã qua `output_format`
     ở `Gpu::with_health`, nên nhánh lỗi chỉ là lưới an toàn, kiểm bằng hàm thuần.

  **Gate đầy đủ** (home1, lệnh gate của nhiệm vụ, nguyên văn, không lọc):
  - Lần 1, `msaab7-gate-1` ở `a09a82a`: **đỏ, mã thoát 101** ở `--lib`: 1042 qua, 2 đỏ, 15 bỏ qua. Hai test quét nguồn
    `gpu::frame_timer::tests::window_path_sources_never_wait_for_the_gpu` ("unpremultiply.rs gọi wait_indefinitely trên đường cửa sổ") và
    `gpu::context::tests::queue_submit_lives_only_in_submit_frame_and_wait_idle` (thấy `submit` trong `pass_table`/`read_rgba`). Nguyên nhân là lỗi
    của b7: đổi `mod tests` thành `pub(super) mod tests` làm `gpu::non_test_lines` không thấy chỗ hết mã sản phẩm (nó tìm dòng bắt đầu bằng
    `mod tests`), nên mã test bị tính là mã đường cửa sổ. Không có mã sản phẩm nào chờ GPU hay submit thêm. Sửa ở `299578a`: `mod tests` riêng
    trở lại, xuất lại bằng `pub(super) use`; không nới bộ quét. Kiểm `msaab7-fix-1`: fmt, clippy `-D warnings`, 13 test liên quan (hai test quét
    và các test của `window_msaa_tests`, `unpremultiply`) qua, `REMOTE_EXIT=0`.
  - Lần 2, `msaab7-gate-2` ở `299578a`: **`GATE_EXIT=0`, `REMOTE_EXIT=0`.** `cargo test`: 37 dòng kết quả, **1409 qua, 0 đỏ, 32 bỏ qua**
    (`#[ignore]` có sẵn); số dòng `SKIPPED:` = **0**. Unittest công cụ 282 qua; `Ranh giới kiến trúc: OK`; `CODEMAP: khớp mã`; `check_user_docs: OK`
    (dòng "1 vi phạm" trong log là của một test unittest dựng tệp giả); wasm `cargo check` qua. Adapter: llvmpipe LLVM 15.0.7 (Vulkan).
  - `SKIPPED-CAPABILITY` ở lần 2 (10 dòng, đều có từ trước b7): `msaa-scissor-leak` cho `gpu::msaa_probe_tests::scissor_probe_is_clean_or_the_known_leak`,
    `offscreen::msaa_tests::x4_clips_are_exact_on_the_direct_path` và 7 test kẹp của test tích hợp (`clip_inside_a_viewport_only_applies_inside_it`,
    `clip_partly_or_fully_outside_the_target_does_not_fail`, `clip_with_text_rect_and_viewport_cuts_all_of_them`,
    `group_does_not_affect_later_or_earlier_primitives_and_keeps_order`, `nested_clips_show_only_the_intersection`,
    `nothing_outside_the_clip_changes_at_every_dpi`, `viewport_is_cut_by_outer_clip_and_matches_viewport_rounding`), phần 4 mẫu, probe
    `known-leak`; và một dòng "adapter mặc định … là adapter phần mềm, không có VRAM riêng". Test mới của b7 không có dòng nào.
  - Kit và A/B chạy ở `b40c356`. `299578a` chỉ đổi mã `cfg(test)` (cách xuất các hàm test), không đổi mã sản phẩm, nên A/B không bị ảnh hưởng;
    kit không chạy lại ở `299578a`. Đột biến chỉ vá mã sản phẩm (`surface.rs`, `unpremultiply.rs` phần trên `mod tests`, `event.rs`), các dòng đó
    không đổi từ `b40c356`; `window_msaa_tests.rs` chỉ gộp hai dòng `use` thành một, nên các dòng assert ghi ở mục kit (`:159`, `:164`, ...) lùi
    một dòng ở HEAD. Kết luận 11/11 là của `b40c356`.

  **Chưa kiểm sau b7:**
  - **Xem tay một cửa sổ thật** ở `X4` (thường và `PostMultiplied`): **nợ #116 / người ngồi máy**. Không chạy cửa sổ trên máy chủ dự án; home1 không có màn
    hình. Chưa ai thấy một khung `X4` thật nào được present.
  - `platform::run` truyền `config.msaa` cho `Renderer::new` và `Renderer::render` gọi `settle_frame`: chỉ chạy khi có cửa sổ; không đột biến nào chạm
    tới (khoảng trống của kit). b7 fix1: điểm gọi `Renderer::new` nay có test quét nguồn và MS-144; lời gọi `settle_frame` vẫn là khoảng trống.
  - Surface thật báo định dạng không sRGB hay 8 B/px; adapter thật không có 4 mẫu ở định dạng surface (chỉ có móc test `NO_MSAA_FORMAT`).
  - WARP và lavapipe của CI cho các test mới (chờ PM đẩy); RTX (#116); trình duyệt (wasm chỉ biên dịch).
  - Giá tạo lại attachment cỡ cửa sổ mỗi khung, và bộ nhớ GPU thật khi nhiều khung đang bay (7.1, Q-M13): #116.
- 2026-12-17, **b7 fix1 (Codex b7 vòng 1, `results/codex-review-msaab7-r1.md` của PM).** Codex CHẶN vì chưa ai xem một cửa sổ thật ở `X4`,
  và nêu ba điểm nên sửa. Từng điểm đã kiểm bằng mã thật; không điểm nào sai. Không đổi mã sản phẩm, API công khai, golden, shader, `Cargo.*`,
  `deny.toml`, `.github`, ADR.

  | Commit | Nội dung |
  |---|---|
  | `12c6d0e` Check that platform passes the window Msaa to the renderer | test quét nguồn `platform_passes_the_window_msaa_to_the_renderer`; `//!` của `window_msaa_tests.rs`; CODEMAP |
  | `48bc26d` Match the Unsupported variant in the window format test | `window_x4_asks_the_real_surface_format` |
  | `4173bf2` Add the platform Msaa mutant to the MSAA kit | MS-144 |
  | `86da633` Drop a dead loop from the MSAA kit self-test | `test_classify.py` |
  | `16f65e4` Count MSAA attachment bytes by pixel format in the SDK | `SDK.md` mục MSAA |

  **Điểm chặn: xem tay một cửa sổ thật ở `X4` và `PostMultiplied` = CHƯA LÀM.** Đây là nợ đã có trong kế hoạch (hàng b7 của mục 5: "xem tay một
  cửa sổ thật (cùng nợ #116)"), là cổng của nợ #116, **không đánh dấu xong**. Cần người ngồi máy: home1 không có màn hình ảo (PM đã kiểm: không
  Xvfb/Xvnc/Weston, không `DISPLAY`, không cài thêm được), máy chủ dự án cấm chạy test. Không chạy cửa sổ nào trong fix1, không có kết quả nào
  về cửa sổ thật. **PM đã quyết giữ nợ này mở. Câu hỏi cho chủ dự án: có cho merge b7 (#147) khi nợ này còn mở không?**

  Thủ tục cho người làm (máy có màn hình và GPU thật; sửa ví dụ tạm thời, KHÔNG commit):
  1. Ở checkout của nhánh, sửa `crates/macon-engine/examples/rects.rs` (cửa sổ có hình bo góc, viền và chữ): thêm
     `use macon_engine::graphics::msaa::Msaa;`; đổi `WindowConfig::new("Macon rects", Size::new(600.0, 300.0))` thành
     `WindowConfig::new("Macon rects", Size::new(600.0, 300.0)).with_msaa(Msaa::X4)`; ở đầu nhánh `PlatformEvent::RedrawRequested` thêm
     `let stats = ctx.resource_stats(); println!("gpu_bytes_held={} effects_degraded={}", stats.gpu_bytes_held, stats.diagnostics.effects_degraded);`
     (số đọc ở đầu khung là của khung trước: dùng các dòng từ khung thứ hai).
  2. `cargo run -p macon-engine --example rects`. Quan sát và ghi: cửa sổ mở được hay `platform::run` trả `Error::Unsupported` (ghi nguyên văn);
     hình và chữ có đúng không (không mất hình, không sọc, không đen); kéo đổi cỡ vài lần, thu nhỏ rồi mở lại: có treo, có lỗi validation của wgpu
     trên stderr không; `effects_degraded` có đứng yên ở 0 không (ngân sách mặc định).
  3. Bỏ `.with_msaa(Msaa::X4)`, chạy lại, để cửa sổ ở cùng cỡ: so ảnh hai lần (chụp màn hình nếu được; mép bo góc có thể khác rất ít, nội dung phải
     như nhau). Ghi chênh `gpu_bytes_held` giữa `X4` và `Off` ở cùng cỡ. Kỳ vọng tính (chưa đo): khoảng `rộng × cao × byte mỗi pixel × 4` của bề mặt
     theo cỡ vật lý, khi attachment được giữ qua khung; ví dụ 600 × 300 ở scale 1, định dạng 4 B/pixel: 2.880.000 B. Chênh 0 hoặc lệch xa cũng là
     kết quả, ghi nguyên.
  4. `PostMultiplied`: engine chọn alpha mode theo thứ tự `Opaque`, `PreMultiplied`, `PostMultiplied`, `Inherit` (`surface.rs`, `choose_alpha_mode`),
     nên chỉ tới được trên bề mặt không báo `Opaque` lẫn `PreMultiplied`. Engine không có API công khai báo mode đã chọn. Máy không tới được đường này
     thì ghi "không tới được `PostMultiplied` trên <máy>"; điều đó KHÔNG đóng nợ.
  5. Ghi vào mục 10 của tệp này (dòng mới dưới b7 fix1: ngày, người, OS, trình ghép, GPU, driver, backend, scale, kết quả từng bước 2 đến 4) và vào
     #116. Chỉ khi có kết quả ở cả `X4` thường và `PostMultiplied` (hoặc chủ dự án chấp nhận thiếu một ca) mới đóng nợ này.

  **(1) Điểm nối `platform` → `Renderer::new` không cần cửa sổ.** Codex đúng: trước fix1, đổi `self.config.msaa` thành `Msaa::Off` ở
  `platform/mod.rs` không làm test nào đỏ. Chọn test quét nguồn (tiền lệ: `gpu::non_test_lines`, các test quét nguồn của `frame_timer`, `context`) thay
  vì tách điểm nối thành hàm thuần: không đổi một dòng mã sản phẩm nào (không phải chạy lại A/B `Off`), và đột biến vá đúng dòng Codex nêu. Test
  `platform_passes_the_window_msaa_to_the_renderer` (CPU, ở `window_msaa_tests.rs`, tệp mà kit đã đọc): phần mã không test của `platform/mod.rs`, bỏ
  comment, gọi `Renderer::new` đúng một lần, ba đối số, đối số cuối (bỏ khoảng trắng) là `self.config.msaa`; và `Runner` giữ `config` mà `run` nhận
  (dòng `config,` đúng một lần). **Đỏ bằng đột biến MS-144** (`self.config.msaa` → `crate::graphics::msaa::Msaa::Off`; viết đủ đường dẫn vì
  `platform/mod.rs` không nhập `Msaa`): `KILLED` ở `window_msaa_tests.rs:136`, thông điệp nêu ba đối số thấy được. Giới hạn: test đọc nguồn, không chạy
  `platform::run`; lời gọi `settle_frame` trong `Renderer::render` vẫn không có đột biến nào chạm.

  **(2) `window_x4_asks_the_real_surface_format` giữ biến thể lỗi.** Codex đúng: `built.map_err(|e| e.to_string())` làm một biến thể khác cùng thông
  điệp vẫn qua. Nay nhánh lỗi khớp thẳng `Err(Error::Unsupported(message))` rồi kiểm `4x MSAA`, tên định dạng và tên adapter trong `message`; nhánh
  đúng so bằng `matches!(&got, Ok(built) if *built == want)` (cùng một dạng `assert!` cho hai nhánh; `assert_eq!` cũng dùng được vì `Error` có `PartialEq`). MS-134 đến MS-136 chạy lại với oracle mới: 3/3 `KILLED`
  (MS-134 ở nhánh `Error::Unsupported`, dòng 233). Không có đột biến riêng cho "biến thể khác, cùng thông điệp" (mã sản phẩm hôm nay chỉ trả
  `Error::Unsupported` ở đó).

  **(3) `SDK.md`, mục MSAA.** Codex đúng: công thức `rộng × cao × 4 byte × 4 mẫu` sai cho bề mặt 8 B/pixel. Nay là
  `rộng × cao × byte mỗi pixel của định dạng đích × 4 mẫu`; các số cũ ghi rõ là của định dạng 4 B/pixel; thêm ca 8 B/pixel (vd. `Rgba16Float`, bề mặt
  không báo định dạng sRGB nào): 63,3 MiB ở 1920 × 1080 (66.355.200 B), 112,5 MiB ở 2560 × 1440 (117.964.800 B), khớp 7.1 ("8 B/px thì nhân đôi
  (1440p: 112,5 MiB)") và test `output_bytes_follow_the_target_format` (66.355.200 B). Câu "mỗi cửa sổ `X4` giữ thêm" thành "mỗi khung … cần thêm", kèm
  điều kiện giữ qua khung theo hạn mức `GpuLayer` (không còn chỗ thì tạo lại mỗi khung).

  **(4) `test_classify.py`.** Codex đúng: `PLANNED_IN_KIT = list(range(1, 27))` làm `if n not in PLANNED_IN_KIT` trong `for n in range(9, 27)` luôn sai.
  Bỏ vòng đó; test đổi tên thành `test_mutant_ids_are_unique_and_cover_every_id_of_the_plan`; chú thích của `PLANNED_IN_KIT` thêm b6 (MS-19), b7
  (MS-20). Thử đỏ (Windows, `unittest.mock.patch.object(run, "MUTANTS", ..)` bỏ một id, chạy riêng test này): nền 0 lỗi; bỏ MS-20, MS-9 hoặc MS-1 thì
  mỗi lần 1 lỗi (`AssertionError: 'MS-20' not found in [...]`, tương tự). Self-test cả bộ: 27 test, OK, 2 bỏ qua (chỉ chạy trên POSIX).

  **Kiểm** (home1, `msaab7f1-check-1`, cây làm việc có nội dung của `16f65e4`): `cargo fmt --check && cargo clippy --workspace --all-targets --locked
  -- -D warnings && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- --nocapture --test-threads=1 window_msaa_tests` rồi kit
  `--only MS-134,MS-135,MS-136,MS-144`: 6 test qua (`post_multiplied_x4_matches_off` vẫn 0 pixel lệch), kit nền 2/2 `PASS`, **4/4 `KILLED`**,
  `KIT_STATUS=0`, `REMOTE_EXIT=0` (`changes/WP-MSAA-mutations.md` mục "b7 fix1"). MS-20, MS-137 đến MS-143 không chạy lại: mã sản phẩm và oracle của
  chúng không đổi từ `b40c356`. A/B `Off` không chạy lại: không đổi mã sản phẩm.

  **Gate đầy đủ** (home1, `msaab7f1-gate-1` ở `82dfe03`, lệnh gate của nhiệm vụ nguyên văn, không lọc, thêm `&& echo GATE_EXIT=0`):
  **`GATE_EXIT=0`, `REMOTE_EXIT=0`.** `cargo test`: 37 dòng kết quả, **1410 qua, 0 đỏ, 32 bỏ qua** (`#[ignore]` có sẵn; so với gate b7: thêm đúng
  test mới); số dòng `SKIPPED:` = **0**; `SKIPPED-CAPABILITY`: 10 dòng, như gate b7 lần 2. Unittest công cụ 282 qua; `Ranh giới kiến trúc: OK`;
  `CODEMAP: khớp mã`; `check_user_docs: OK` (dòng "1 vi phạm" là của một unittest dựng tệp giả); wasm `cargo check` qua. Adapter: llvmpipe LLVM 15.0.7.
  Commit sau gate chỉ ghi đoạn này.

  **Bác bỏ:** không có.

  **Chưa kiểm sau fix1:** cửa sổ thật ở `X4` và `PostMultiplied` (nợ trên, chờ người); lời gọi `settle_frame` của `Renderer::render` (không có đột
  biến); một `WindowConfig` bị đổi ở chỗ khác trước `Runner::create` (test quét chỉ thấy dòng `config,`); CI của các commit fix1 (chưa đẩy).
- 2026-12-17, **b8: bộ ngẫu nhiên GPU 2.000 ca, tham chiếu CPU cho cạnh, kit (6.3, 6.4, 6.5).** Nhánh `feat/wp-msaa-b8` xếp chồng trên b7
  (`41542f7`; #147 chưa merge). **Không đổi mã sản phẩm**: ngoài các tệp test, chỉ `graphics/mod.rs` đổi `mod golden_cpu` (vốn `#[cfg(test)]`) thành
  `pub(crate) mod golden_cpu`, và hai hàm test `one_texel_code_apart`, `probe` của `offscreen/msaa_tests.rs` thành `pub(super)`. Không API công khai,
  shader, golden, `Cargo.*`, `deny.toml`, `.github`, ADR. A/B `Off` 82/82 không chạy (không đổi mã sản phẩm).

  | Commit | Nội dung |
  |---|---|
  | `04dbe65` Check MSAA edges against a CPU reference | `graphics/golden_cpu.rs` (vị trí chuẩn, mức resolve, cạnh), `gpu/msaa_probe_tests.rs` (dùng chúng, test đối chiếu hằng, test cạnh), CODEMAP |
  | `a4960d0` Add the 2,000-case MSAA random suite | mới `offscreen/msaa_random_tests.rs`; `offscreen.rs` (khai module), `msaa_tests.rs` (`pub(super)`), CODEMAP |
  | `55bf1fe` Add the b8 mutants to the MSAA kit | MS-145 đến MS-154, ba tệp oracle mới, `test_classify.py` |
  | `508d4c7` Run the MSAA random suite for three older mutants | MS-11, MS-22, MS-23 dự đoán thêm bộ ngẫu nhiên |

  **Tham chiếu CPU cho cạnh** (`graphics/golden_cpu.rs`, chỉ test, `pub(crate)`): `STANDARD_POSITIONS` (đơn vị 1/16 pixel, `SAMPLE_UNIT`),
  `resolve_value`/`resolve_code`/`resolve_levels` (trung bình tuyến tính của 4 mẫu rồi mã hoá sRGB hay `Unorm`), `LEVEL_TOLERANCE` = 1, đa giác lồi
  `Convex` đỉnh ở lưới 1/16 với `contains` (mẫu nằm đúng trên cạnh ⇒ `None`, ca hoà bị bỏ: tham chiếu không mô phỏng luật đỉnh trái), `half_plane`
  (nửa mặt phẳng cắt bởi một hình vuông, đỉnh ở lưới) và `edge_image`. Ba test CPU: mức tính được 136,96/187,52/224,61 (sRGB) và 64/128/191/255
  (`Unorm`); mặt nạ mẫu của tam giác nhỏ quanh từng vị trí và của nửa mặt phẳng dọc/ngang; ảnh cạnh nhỏ tính tay. `msaa_probe_tests` bỏ hằng
  `STANDARD_POSITIONS` riêng và lấy mức từ tham chiếu; `scissor_probe.rs` giữ hằng riêng, đối chiếu ở `probe_constants_match_the_cpu_reference`
  (CPU: mỗi hằng cách mức tính được ≤ 1, cùng dung sai, `resolve_levels` của bốn định dạng). Test GPU `edges_match_the_cpu_reference_at_four_samples`
  (hạt giống `0x5eed_0b08_ed6e_0001`): mỗi định dạng (`Rgba8UnormSrgb`, `Bgra8UnormSrgb`, và `Rgba8Unorm` nếu có 4 mẫu và resolve) vẽ 48 nửa mặt
  phẳng 32 × 32 và 16 ảnh 64 × 64 (mỗi ô 16 × 16 một tam giác), so từng pixel với `edge_image`, RGB ± 1, alpha 255. home1: mỗi định dạng 114.688
  pixel, **4.950 pixel phủ một phần**, lệch tối đa 1 (sRGB), 0 (`Unorm`), 29 ca hoà bị bỏ. **Quyết định mới cho PM:** adapter có vị trí mẫu khác
  bảng chuẩn thì test này đỏ (tham chiếu không áp được ở đó); b0 đo llvmpipe LLVM 15/22 và WARP đều đúng bảng.

  **Bộ ngẫu nhiên** (`random_cases_match_off_within_one_texel_code`, hạt giống `0x5eed_0b08_4a4a_2000`, 2 làn × 1.000 ca = **2.000 ca**, mỗi ca vẽ
  `Off` và `X4`): làn `R` tắt và làn `R` bật; cảnh có hình (bo góc, viền, alpha), gradient tuyến tính và xuyên tâm (ba kiểu lặp), bóng ngoài và
  trong, chữ (10 ký tự, 4 cỡ), 0–4 viewport (ba cỡ hay trùng nhau, đôi khi bằng cỡ đích, có hình, chữ, clip bên trong), clip lồng tới ba mức (cả
  quanh viewport, gốc lệch lưới), cỡ đích 64 × 48 / 96 × 64 / 80 × 80 dp, scale 1/1,25/1,5/2, nền đục (75 %) hay trong suốt. Trần tính bằng số
  học của test (như `msaa_scene_tests`; nhu cầu instance và texture viewport đo ở bộ vẽ `Off` thứ ba không giới hạn): đủ; thiếu vừa (đủ cho khung 1
  mẫu, thiếu cho attachment); thiếu nhiều (thiếu cả khung 1 mẫu); ngẫu nhiên quanh các ngưỡng; và khi `R` đang giữ cỡ của khung, hai ca 6.5
  (`đủ` và `đủ − 1`). Mỗi ca đòi: I-5 (nhật ký nhận chỗ `over == 0`, tổng sau khung ≤ trần), mọi pass cùng số mẫu, `effects_degraded` (khung, cộng
  dồn) khớp số mẫu, một submit; I-6 theo sáu bộ đếm (`over_budget`, `rects_dropped`, `viewports_skipped`, `glyphs_dropped`, `texts_skipped`,
  `effects_skipped`) với ngoại lệ đã chốt (b4 fix1); `Off` vẽ được ⇒ `X4` vẽ được; đủ ⇒ 4 mẫu; trần ≥ đủ + `R` ⇒ `R` giữ (cùng byte, không cấp lại,
  khác `Absent`); 6.5 `đủ` ⇒ 4 mẫu, không hạ, `R` bị thả, không cấp lại; 6.5 `đủ − 1` ⇒ 1 mẫu, hạ một lần, không `Shed`, `R` giữ, cùng đường với
  `Off`; cùng số pass và byte instance với `Off`; ảnh 4 mẫu lệch tối đa một mã ở texel theo quy tắc nền của 6.3 (nền đục: ≤ 1/255; nền trong
  suốt: `one_texel_code_apart`); khung hạ mẫu giống `Off` từng byte (I-7). Adapter lọt (phép dò trên device của chính bộ vẽ trả `KnownLeak`): trừ hàng
  kề trên và cột kề trái của mọi scissor của cảnh (tính như `PixelRect::from_clip` và `viewport_placement`), đếm và in số pixel bị trừ, và đòi số đó
  > 0; adapter sạch: đòi 0. Cuối lượt đòi phân bố đủ rộng (≥ 500 ca 4 mẫu, ≥ 300 hạ mẫu, ≥ 100 `Off` bỏ bớt, ≥ 20 ca mỗi loại 6.5, ≥ 10 ca 6.5 có
  viewport và ô rảnh, ≥ 100 ca mỗi số viewport 0–4, ≥ 100 ca nền trong suốt 4 mẫu, …). Khẳng định nào đỏ cũng ghi test, `msaa=X4`, scale, hạt giống,
  ca, pixel và kỳ vọng. Ngoài dòng `SKIPPED:` của `renderer` dùng chung khi không có adapter (và không có `MACON_REQUIRE_GPU`), test không in chữ `SKIPPED` nào (kể cả
  `SKIPPED-CAPABILITY`), để kit dùng được. Số đo ở đoạn Gate.

  **Bốn điều sửa trong lúc làm (lỗi của test, không phải của sản phẩm), mỗi điều có lượt đỏ thật trên home1:**
  1. Nửa mặt phẳng ban đầu vượt khung nhìn (hình vuông `[-size/2, 3·size/2]`). GPU cắt hình theo khung nhìn bằng số thực, đỉnh mới lệch lưới rồi bị
     làm tròn về 1/256 pixel, cạnh dịch tới ~0,002 pixel: lượt `eng-msaa-b8-r1` đỏ ở một mẫu cách cạnh 0,0002 pixel (pixel (3, 7), GPU 137, tham
     chiếu 188). Nay mọi đỉnh nằm trong ảnh.
  2. Cỡ chữ ngẫu nhiên kiểu số thực làm atlas glyph đầy, khung vẽ lại, và `instance_bytes` của lần thử cộng cả lần dựng bỏ dở. Tổng của test vượt trần
     1.608 B (`r1`, `r2`) trong khi bước nhận chỗ cuối của engine đúng bằng trần (4.473.700): engine không vượt. Tài liệu `FrameStats::instance_bytes`
     nói "byte dữ liệu instance đã dựng", nên việc cộng cả lần dựng bỏ dở khớp định nghĩa; **không coi là lỗi, không đổi**, ghi để PM biết. Test dùng
     4 cỡ chữ cố định và đòi `Off` vẽ đủ ⇒ cùng `instance_bytes` với bộ vẽ đo.
  3. Gradient tô bằng màu lùi khi thiếu chỗ cho dữ liệu (`effects_skipped`) giảm byte mà không tính là "bỏ": khẳng định mới ở 2 đỏ (`r3`, ca 207).
     I-6 nay so sáu bộ đếm; ca hai bên vẽ được mà số bỏ khác nhau (`X4` bỏ ít hơn) chỉ kiểm bộ đếm, không so ảnh (đếm `unequal_drops`).
  4. Mỗi khung một cảnh mới là damage lớn liên tiếp: engine vẽ thẳng và bỏ `R` (`N_LARGE_STREAK` = 4), nên `r4` có 0 ca 6.5 `đủ` và 1 ca `đủ − 1`
     (khẳng định phân bố đỏ). Làn `R` nay lặp lại nguyên khung trước ở nửa số khung.

  **Đỏ-trước** (kit trên home1, `changes/WP-MSAA-mutations.md` mục b8):
  - lượt `eng-msaa-b8-kit3` ở `55bf1fe`, `--only MS-145..MS-154`: nền 6/6 `PASS`, **13/13 `KILLED`**, `KIT_STATUS=0`. Bộ ngẫu nhiên đỏ ở: số mẫu
    và `effects_degraded` (MS-145 nhánh N3 vẽ 1 mẫu, MS-148 hạ mẫu chỉ đếm khi có attachment của viewport, dòng 728); "trần ≥ đủ + `R` ⇒ `R` giữ"
    (MS-146 N2 thả `R`, MS-147 không thả ô rảnh khi `R` sống, dòng 747); phép so ảnh (MS-152 vùng trừ rỗng, MS-153 vùng trừ dời một hàng, dòng 446).
    Tham chiếu CPU: MS-149 (mẫu 0 sai) đỏ ở `sample_masks_follow_the_standard_positions` và test cạnh; MS-150 (resolve sRGB trên mã) ở cả ba test
    mức/ảnh và test đối chiếu hằng; MS-151 (đơn vị 1/8) ở test cạnh; MS-154 (ca hoà tính là phủ) ở test mặt nạ.
  - lượt `eng-msaa-b8-kit1` (trước khi siết khẳng định `R`): MS-146, MS-147 **`SURVIVED`**, vì `R` bị thả rồi `choose_path` cấp lại cùng cỡ, số byte
    không đổi. Khẳng định nay so cả số lần cấp và trạng thái; `eng-msaa-b8-kit2`: 2/2 `KILLED`.
  - lượt `eng-msaa-b8-kit4` (nội dung `508d4c7`), `--only MS-11,MS-22,MS-23`: 8/8 `KILLED`; bộ ngẫu nhiên đỏ ở I-6 (MS-11, ca 117: `X4` bỏ 2 hình
    và 1 gradient mà `Off` không bỏ), ở 6.5 `đủ − 1` (MS-22, ca 1006: `R` cấp lại) và ở I-5 `over == 0` (MS-23, ca 1002).
  - khẳng định tổng sau khung ≤ trần, "`Off` vẽ đủ ⇒ cùng instance với bộ đo", và phân bố: đỏ thật ở các lượt `r1`–`r4` (điều sửa 2–4 ở trên); test
    cạnh: đỏ thật ở `r1` (điều sửa 1).
  - **chưa có đột biến** cho: ảnh khung hạ mẫu giống từng byte (I-7) và "`Off` vẽ được ⇒ `X4` vẽ được" của bộ ngẫu nhiên (b4/b5 có khẳng định cùng
    loại, có đột biến riêng); khẳng định "đủ ⇒ 4 mẫu" chỉ bị MS-145 chạm gián tiếp (đỏ trước ở dòng bộ đếm).

  **Mâu thuẫn plan–mã:** không thấy. **Bác bỏ:** không có phát hiện nào cần bác bỏ.

  **Gate đầy đủ** (home1, `eng-msaa-b8-gate1` ở `b03cb97`, lệnh gate của nhiệm vụ nguyên văn, không lọc, thêm `&& echo GATE_EXIT=0`):
  **`GATE_EXIT=0`, `REMOTE_EXIT=0`.** `cargo test`: 37 dòng kết quả, **1416 qua, 0 đỏ, 32 bỏ qua** (`#[ignore]` có sẵn; so với gate b7 fix1: thêm
  đúng 6 test mới); số dòng `SKIPPED:` = **0**; `SKIPPED-CAPABILITY`: 10 dòng, như gate b7 fix1 (9 dòng `msaa-scissor-leak`: `scissor_probe_is_clean_or_the_known_leak`,
  `x4_clips_are_exact_on_the_direct_path`, 7 test của `tests/clip.rs`; 1 dòng adapter phần mềm không có VRAM riêng). Unittest công cụ 282 qua;
  `Ranh giới kiến trúc: OK`; `CODEMAP: khớp mã`; `check_user_docs: OK` (dòng "1 vi phạm" là của một unittest dựng tệp giả); wasm `cargo check` qua.
  Adapter: llvmpipe LLVM 15.0.7. Dòng đo của gate:

  - bộ ngẫu nhiên: `seed=0x5eed0b084a4a2000 cases=2000 probe=["KnownLeak", "KnownLeak"] seconds=182.0 four=1048 single=639 refused=0 off_dropped=320
    traded=2 repeated=495 unequal_drops=0 scene_exact=46 scene_short=53 scene_with_views_and_idle=85 scene_kept_at_n1_n2=155 scene_kept_with_idle=147
    transparent_four=276 viewports=[377, 403, 401, 415, 404] shared_size=960 clipped=1634 texts=1447 differing_images=52 differing_pixels=175
    max_diff_opaque=1 max_diff_transparent=4 compared_pixels=11764608 zone_pixels=84022 excluded_pixels=9146`. **Pixel bị trừ (clip lọt): 9.146**
    trên 11.764.608 pixel so ở 4 mẫu (vùng trừ 84.022 pixel); `max_diff_transparent` là lệch trong ảnh, đã qua `one_texel_code_apart`;
  - cạnh: mỗi định dạng `pixels=114688 partial_pixels=4950 rejected_ties=29`, `max_diff=1` (hai định dạng sRGB), `max_diff=0` (`Rgba8Unorm`).

  **Thời gian bộ 2.000 ca (home1): 43,1 s khi chạy một mình** (`--test-threads=1`, lượt `eng-msaa-b8-r5`); **182,0 s trong gate**, chạy song song
  với các test khác của binary lib (llvmpipe dùng CPU, khoá GPU dùng chung); binary lib cả lượt 217,1 s. Con số trong gate sát ngưỡng "~3 phút" của
  nhiệm vụ: **không chia theo hạt giống, không `#[ignore]`; câu hỏi cho PM** (giữ nguyên, giảm số ca mỗi làn, hay chấp nhận như hiện tại). Commit sau
  gate chỉ ghi đoạn này.

  **Chưa kiểm:** WARP và lavapipe của CI cho ba test mới (chờ PM đẩy; trên adapter sạch bộ ngẫu nhiên không trừ pixel nào, MS-152/MS-153 sẽ sống ở
  đó; thời gian trên runner CI chưa đo); RTX (#116); cửa sổ thật (nợ của b7, không đổi); build riêng từng commit (gate chỉ chạy ở HEAD).
- **Kết quả b8 fix1** (Codex b8 vòng 1: "CẦN SỬA TRƯỚC KHI MERGE", 5 "nên sửa" và 1 "nhỏ", không mục chặn; nhánh `feat/wp-msaa-b8`,
  commit `ac87e91` đến `427cdca` và commit ghi kết quả này). Chỉ đổi test, tham chiếu CPU (`golden_cpu.rs`), kit và tài liệu: không đổi mã sản
  phẩm, API, shader, golden, Cargo hay CI. Mỗi phát hiện được kiểm bằng mã thật trước khi sửa.

  1. **Nửa mặt phẳng bỏ góc nằm trên đường cắt: đúng, đã sửa** (`ac87e91`). `half_plane([0, 0], [8, 0], 0, 16)` trả
     `[[0, 0], [8, 0], [16, 16], [0, 16]]`: góc `[16, 0]` có `edge = 0` bị bỏ, cạnh `[8, 0] → [16, 16]` xiên, mẫu `(14, 6)` ra ngoài (kit: mặt nạ 13
     thay vì 15). Đầu vào hợp lệ theo hợp đồng của hàm, và bộ cạnh GPU sinh được nó: `border_point` lấy cả hai đầu đoạn nên đầu mút có thể là góc,
     khi đó hai điểm nằm trên cùng một cạnh (lượt MS-151 của b8 in đúng dạng này: nửa mặt phẳng 0 `[[0, 0], [133, 0], [256, 228], …]` ở đơn vị
     1/8); test GPU dựng hình từ chính đa giác đó nên không thấy. Sửa: có góc ở hẳn phía `edge > 0` thì lấy thêm cả góc nằm trên đường (`>= 0`);
     không có thì hình rỗng như cũ (giữ phép bỏ `len < 3` của bộ cạnh GPU). Test mới `half_planes_along_a_side_cover_the_whole_square`: 6 cặp dọc
     bốn cạnh (2 cặp có đầu mút là góc), mặt nạ kỳ vọng `0b1111` và `0` cho chiều ngược, tính tay từ toạ độ mẫu, cộng hai điểm `(14, 6)`, `(15, 1)`
     phải trong hình. **Đỏ-trước:** MS-155 (chính mã cũ) `KILLED` ở `golden_cpu.rs:722`. Test cạnh GPU ở hạt giống cũ ra đúng số cũ
     (`partial_pixels=4950`, `rejected_ties=29`, lệch tối đa 1 / 1 / 0): nhiều khả năng hạt giống này không sinh ca dọc cạnh ở đơn vị 1/16 (chưa
     kiểm trực tiếp).
  2. **Ngoại lệ I-6 chỉ theo bộ đếm: đúng; chỉ sửa được phần ghi giới hạn** (`b273049`). Khẳng định `!more || (off_drops != [0; 6] && off_idle > 0)`
     nhận mọi mức tăng khi `Off` bỏ bớt và còn ô rảnh, còn chữ của I-6 (phương án (a)) giới hạn theo thứ tự. Bộ ngẫu nhiên không lấy được thứ tự
     nếu không đổi mã sản phẩm: `admit_log` ghi `Deny(item)` theo thứ tự nhưng chỉ ghi bước nhận có byte GPU (không từng hình, từng glyph), và bước
     thả ô rảnh ở nhánh `R` vắng (`instance_fits` → `release_next_idle`) không vào nhật ký; sửa `gpu/admit.rs` hay `gpu/draw.rs` nằm ngoài phạm vi
     fix này. Đã ghi giới hạn ở tài liệu module và comment tại khẳng định. Ca phân biệt ngoại lệ hợp lệ với việc `X4` bỏ một primitive sớm hơn đã có
     từ b4 fix1: `x4_drops_the_primitives_that_off_drops` (cảnh cố định, đọc ảnh, đòi mỗi primitive `X4` bỏ thêm đứng sau một primitive `Off` bỏ mà
     `X4` vẽ, và chỉ khi có ô rảnh). **Đột biến chứng minh:** MS-88 (`X4` bỏ một hình để vẽ glyph sau nó) `KILLED` ở `msaa_budget_tests.rs:747`
     trong lượt kit dưới đây (`X4` bỏ "hình 0.0", đứng trước mọi primitive `Off` bỏ). Không thêm ca mới vì ca đó đã có và đã đỏ được. **Chưa đo**
     MS-88 với bộ ngẫu nhiên.
  3. **I-7 bị bỏ qua khi bộ đếm khác: đúng, đã sửa** (`b273049`). Kế hoạch không cho I-7 ngoại lệ, nên bộ ngẫu nhiên nay đòi ảnh giống `Off` từng
     byte ở MỌI khung hạ mẫu hai bên cùng vẽ được, trước và độc lập với phép so bộ đếm; nhánh `X4` bỏ ít hơn chỉ còn bỏ qua phép so ảnh 4 mẫu
     (thông báo đỏ in thêm hai bộ đếm). Không có ca riêng vì không có ngoại lệ. **Đỏ-trước: không có:** hạt giống hiện tại có `unequal_drops=0` nên
     không ca nào đi nhánh đó và kết quả ở home1 không đổi; vẫn chưa có đột biến cho I-7 (như b8).
  4. **Vùng trừ tha mọi lệch: đúng, đã sửa** (`a01ba57`). Nay pixel ngoài quy tắc nền chỉ được tha khi ở vùng trừ VÀ lệch kiểu mà phép dò chứng
     minh: `classify_scene` của `scissor_probe.rs` chỉ nhận pixel lọt có độ phủ một phần (1..3 trong 4 mẫu, không bao giờ 255). Mẫu không lọt giữ giá
     trị của `Off`, resolve là trung bình tuyến tính, hợp màu (cả blit viewport) tuyến tính, nên mỗi kênh tuyến tính của texel `X4` nằm trong
     `[v/4, v/4 + 3/4]` với `v` của texel `Off` (`leak_like`; nền trong suốt: thử mọi mã texel cho ra pixel ảnh qua `straight_channel`; dung sai hai
     mã phía `X4`, bằng mức ± 1 của phép dò cộng làm tròn). `Off` đen, `X4` trắng (ví dụ của Codex) không còn được tha. Ở home1 vẫn đúng **9.146**
     pixel được tha như gate b8: mọi pixel từng được tha đều thoả ràng buộc. Hai test CPU mới (mọi adapter):
     `leak_zone_is_the_row_above_and_the_column_left_of_each_scissor` (lớp chính, hai mức lồng, clip trong viewport, scale 2, scissor ở gốc, chuỗi
     rời; toạ độ tính tay) và `only_a_partial_cover_inside_the_zone_is_excused` (đen/trắng 1..3 mẫu ± 1 được tha chỉ trong vùng; 4 mẫu, quá 3/4,
     ngoài vùng là sai; một ca màu; nền trong suốt). **Đỏ-trước:** MS-157 (tha mọi lệch trong vùng: chính mã cũ) `KILLED` ở
     `msaa_random_tests.rs:1041`; MS-156 (vùng rộng hơn, thêm hàng trên cùng của scissor: bộ ngẫu nhiên không bao giờ thấy) `KILLED` ở `:988`;
     MS-152, MS-153 nay cũng bị test vùng trừ bắt (`:987`). Giới hạn: pixel thuộc vùng của hai scissor (hàng trên của một cái, cột trái của cái kia)
     vẫn tối đa 3 mẫu lọt chỉ là suy ra từ số đo 187/137 của 2.4 và bảng vị trí chuẩn, chưa có phép dò riêng.
  5. **Kit báo lỗi trên adapter sạch: đúng, đã sửa** (`e7d9b93`, `69d1f79`). `LEAK_ONLY` của `run.py`: lượt chạy bộ ngẫu nhiên trên MS-152,
     MS-153 đòi `KILLED` khi lượt nền của chính bộ ngẫu nhiên in `probe=["KnownLeak", ...]`, ghi `NOT_APPLICABLE` (không chạy, không làm
     `KIT_STATUS` đỏ) khi in `Clean`, `INFRA_ERROR` khi không đọc được; hai đột biến đó còn oracle CPU không phụ thuộc adapter, nên lượt đầy đủ trên
     WARP hay lavapipe vẫn bắt chúng (6.4 đã sửa chữ). `test_classify.py` thêm lớp `LeakOnlyTest` (đọc dòng dò, bảng điều kiện, cặp `LEAK_ONLY` có
     oracle không phụ thuộc adapter, ba lượt `main` giả: sạch, lọt, thiếu kết quả dò; và một test đòi bộ ngẫu nhiên còn in đúng dòng mà kit đọc):
     xanh với kit thật; vá `applicability` trong bộ nhớ thành luôn `run` hay luôn `not_applicable` thì mỗi cách đỏ 3 test.
  6. **Trạng thái và tiêu đề: đúng, đã sửa** (`427cdca`): đầu kế hoạch ghi b0 đến b8 đã có mã, b8 còn chờ phần xác minh WARP và lavapipe của CI;
     tiêu đề bảng đột biến "b1 đến b8".

  **Không bác bỏ phát hiện nào.** Mục 2 chỉ sửa được phần ghi giới hạn, lý do ở trên.

  **Kit** (`changes/WP-MSAA-mutations.md` mục b8 fix1): lượt `msaab8f1-kit1` (home1, cây của `427cdca`), `--only MS-11,MS-22,MS-23,MS-88,MS-145,
  MS-146,MS-147,MS-148,MS-152,MS-153,MS-155,MS-156,MS-157`: nền 11/11 `PASS`, dò `KnownLeak`, **21/21 `KILLED`**, `KIT_STATUS=0`, `REMOTE_EXIT=0`.
  Đột biến cũ dự đoán bộ ngẫu nhiên chạy lại vì test đó đổi; vẫn đỏ ở cùng khẳng định (dòng dời): MS-11 I-6 ca 117, MS-22 ca 1006, MS-23 I-5 ca
  1002, MS-145 và MS-148 `effects_degraded`, MS-146 và MS-147 "`R` giữ".

  **Bộ ngẫu nhiên:** hạt giống `0x5eed_0b08_4a4a_2000` và 2.000 ca không đổi; phân bố và mọi bộ đếm của dòng `MEASURED` giống gate b8 (`four=1048
  single=639 off_dropped=320 traded=2 unequal_drops=0 … excluded_pixels=9146`). Thời gian chạy một mình trên home1: **50,2 s** (lượt `msaab8f1-r1`,
  `--test-threads=1`) và **42 s** (lượt nền của kit, `--exact`); b8 đo 43,1 s. Phần thêm mỗi pixel là một phép so và một lần đọc vùng trừ;
  `leak_like` chỉ chạy cho pixel lệch ngoài quy tắc trong vùng (9.146 pixel cả lượt). Hai lượt 50,2 s và 42 s chạy cùng mã, nên chênh lệch là do
  tải của home1 (một phép đo khác dùng máy cùng lúc). Thời gian trong gate: đoạn Gate dưới đây.

  **Gate đầy đủ** (home1, `msaab8f1-gate1` ở `eb8eea5`, lệnh gate của nhiệm vụ nguyên văn, không lọc, thêm `&& echo GATE_EXIT=0`; đếm từ log đã
  lưu sau lượt): **`GATE_EXIT=0`, `REMOTE_EXIT=0`.** `cargo test`: 37 dòng kết quả, **1419 qua, 0 đỏ, 32 bỏ qua** (`#[ignore]` có sẵn; so với
  gate b8: thêm đúng 3 test mới); số dòng `SKIPPED:` = **0**; `SKIPPED-CAPABILITY`: 10 dòng, như gate b8 (9 dòng `msaa-scissor-leak`, 1 dòng
  adapter phần mềm không có VRAM riêng). Unittest công cụ 282 qua; `Ranh giới kiến trúc: OK`; `CODEMAP: khớp mã`; `check_user_docs: OK` (dòng
  "1 vi phạm" là của một unittest dựng tệp giả); wasm `cargo check` qua. Adapter: llvmpipe LLVM 15.0.7. Bộ ngẫu nhiên trong gate: `seconds=185.3`
  (b8: 182,0), mọi bộ đếm như gate b8, `excluded_pixels=9146`; binary lib cả lượt 220,3 s (b8: 217,1). Cạnh: như b8 (`partial_pixels=4950`,
  `rejected_ties=29`, lệch tối đa 1 / 1 / 0). Commit sau gate chỉ ghi đoạn này.

  **Chưa kiểm:** WARP và lavapipe của CI (PR #150 đang chạy ở `5d9cd0e`; trên adapter sạch kit ghi `NOT_APPLICABLE` cho hai cặp `LEAK_ONLY`, chưa
  chạy thật ở đó); build riêng từng commit (chỉ HEAD được build; `a01ba57` và `e7d9b93` là trạng thái trung gian của cùng tệp); ràng buộc 3/4 cho
  pixel thuộc vùng của hai scissor (xem mục 4); MS-88 với bộ ngẫu nhiên; RTX (#116).
- 2026-12-18, **ghi quyết định của chủ dự án** (9.5) và cập nhật trạng thái, 9.3, 9.4. Chỉ tài liệu. Các chỗ "chờ chủ dự án" ở b6 và b7
  phía trên là trạng thái lúc đó. Cùng PR: sửa chữ C-6, C-7 ở ADR 0015 (sửa 14; chủ dự án xem trước khi merge). C-13 nằm ở
  `ENGINE-FX-PLAN.md` (ngoài repo), PM sửa riêng.
- 2026-12-18, **b9: đo ABBA CPU `Off` theo 7.3, `RELEASE_NOTES`** (nhánh `feat/wp-msaa-b9` từ `origin/main` `9e6ad9c`). Không đổi
  mã sản phẩm (`src/`), shader, golden, `Cargo.*`, `deny.toml`, `.github`, ADR; không tag, không release.

  | Commit | Nội dung |
  |---|---|
  | `120a335` Register the b9 ABBA load rule and verdict parser | **trước mọi lượt đo**: `changes/WP-MSAA-perf/` (`prepare.sh`, `run.sh`, `parse.py`, `test_parse.py`); mục 7.3 ghi SHA A, B, dải kiểm thước đo và các diễn giải |
  | `33c8d22` Describe the MSAA option in the release notes | `docs/RELEASE_NOTES.md`, mục "Chưa phát hành" |
  | `2a5e8c2` Note the partial real-window MSAA check in the SDK | `docs/SDK.md`, mục MSAA, gạch "Cửa sổ" |
  | `95b57e6` Record the b9 ABBA results of WP-MSAA | `changes/WP-MSAA-perf.md` (đầu ra nguyên văn), mục 9.3, 9.4, 10 và trạng thái của tệp này, một câu số đo CPU trong `RELEASE_NOTES` |
  | (commit này) | đoạn Gate dưới đây |

  **Commit 1, quy tắc thành mã.** `tải_ngoài` thay loadavg thô trong quyết định loại vòng (loadavg thô vẫn in); `NOISE = 0.03`, `LOAD = 1.0`
  không đổi (test so với `changes/WP-RT1-perf/parse.py:44-45`); `BUDGET = 2.0`, `MIN_CLEAN = 8`, `RUNS = 2`; kết luận ba mức và kết luận chung
  theo bảng 7.3 (`verdict`, `overall`). `test_parse.py`: 49 test, mỗi kết luận có ca tính tay ở hàm thuần và ở log đầy đủ 24 vòng × 2 lượt
  (ĐẠT: A/B +1 %, A/A' ±1 %; KHÔNG ĐẠT: +3 %/±1 %, và +10 %/±5 % qua nhánh hồi quy lớn; CHƯA ĐỦ: +3 %/±5 %, 7 vòng sạch, hai lượt trái nhau),
  ca `tải_ngoài` tính tay (0,5 lõi khi loadavg thô 12,5; đúng 1,0 thì loại), và một test chạy hàm `snap` thật của `run.sh` trên `/proc` (chỉ
  Linux). Windows: 48 qua, 1 bỏ qua (test `/proc`); home1 (`msaab9-parsetest`): 49 qua. Thử biết đỏ, 11 đột biến vá `parse.py` trong bộ nhớ (loại
  theo loadavg thô, `busy` giữ iowait, không trừ CPU của cây bench, `<` thay `≤` ở ngân sách, bỏ nhánh hồi quy lớn, |max| thành max có dấu,
  `MIN_CLEAN = 7`, bỏ kiểm IQR, `any` thay `all`, kết luận chung lấy mức tốt nhất, nới dải k = 1): **11/11 bị bắt** (script ngoài repo, không commit).

  **Kiểm thước đo: ĐẠT** (`msaab9-gauge1`, 6 vòng cùng lịch và bench, mọi vòng trong dải đăng ký):

  | k tiến trình bận | `tải_ngoài` (lõi) | loadavg thô | Dải | Kết quả |
  |---:|---|---|---|---|
  | 0 | 0,033; 0,030 | 2,48; 3,78 | < 0,25 | đạt, vòng không bị loại |
  | 1 | 1,025; 1,029 | 3,44; 4,75 | 0,75..1,25 | đạt |
  | 2 | 2,032; 2,031 | 4,86; 4,86 | 1,75..2,25 | đạt, vòng bị loại |

  CPU của bench đo được 2,47–2,50 lõi mỗi vòng ở cả ba lượt (không phải 4: `LP_NUM_THREADS=4` mà bench không bận đủ 4 lõi). loadavg thô sau vòng đầu luôn
  ≥ 2,35 kể cả khi máy chỉ có bench: đúng vấn đề 7.3 nêu.

  **SHA.** B = `d13ad55` (merge #140, commit liền trước merge #141 của b1 trên `git log --first-parent origin/main`); A = A' = `9e6ad9c`, `Off`
  (mặc định của `frame_report`). Ở cả ba lượt home1: dòng `Compiling macon-engine (…)` đúng thư mục của từng cây, mỗi cây một
  `CARGO_TARGET_DIR`; SHA-256 nhị phân A = A' = `564e9449…`, B = `81ccd56e…`, giống nhau giữa các lượt.

  **ABBA, hai lượt × 24 vòng** (`msaab9-abba1` từ 19:46, `msaab9-abba2` từ 21:07 giờ home1, 2026-12-18; trước mỗi lượt không có
  `measure.sh`/`bisect.sh`; `LOAD_WAIT=ok`; `FRAME_COUNTERS_SAME=1`, dòng "khung cuối" của A, A', B giống nhau ở cả bảy mục). Đầu ra nguyên văn:
  `changes/WP-MSAA-perf.md`. p50 là trung vị qua 24 vòng của trung bình hai lần chạy (bảng chưa lọc); trung vị A/B, IQR A/A' trên vòng sạch:

  | Số đo | Lượt | p50 A / B / A' (ms) | Trung vị A/B % | IQR A/A' % | Vòng sạch A/B, A/A' (bị loại) | Đủ phân giải | Kết luận |
  |---|---:|---|---:|---|---|---|---|
  | `render:Off` | 1 | 31,128 / 31,054 / 31,089 | +0,66 | −0,63..+1,17 | 13, 13 (11, 11) | có | **CHƯA ĐỦ DỮ LIỆU** |
  | | 2 | 31,109 / 30,942 / 31,074 | +0,00 | −0,99..+1,65 | **6**, 11 (18, 13) | không | |
  | `render:Counters` | 1 | 31,477 / 31,410 / 31,358 | +0,37 | +0,00..+1,51 | 14, 8 (10, 16) | có | ĐẠT |
  | | 2 | 31,349 / 31,401 / 31,333 | +0,49 | −0,25..+1,37 | 8, 13 (16, 11) | có | |
  | `render:Timings` | 1 | 31,467 / 31,486 / 31,560 | +0,44 | −1,17..+0,85 | 15, 8 (9, 16) | có | ĐẠT |
  | | 2 | 31,316 / 31,384 / 31,334 | −0,52 | −0,20..+1,62 | 15, 13 (9, 11) | có | |
  | `render:GpuTimings` | 1 | 29,370 / 29,121 / 29,023 | +0,89 | +0,32..**+2,61** | 12, 10 (12, 14) | không | **CHƯA ĐỦ DỮ LIỆU** |
  | | 2 | 29,159 / 28,999 / 29,027 | −0,26 | −0,61..+2,00 | 14, 13 (10, 11) | có | |
  | `vp:render:M0` | 1 | 5,920 / 5,857 / 5,886 | +1,09 | −0,68..**+2,40** | 13, 15 (11, 9) | không | **CHƯA ĐỦ DỮ LIỆU** |
  | | 2 | 5,901 / 5,942 / 5,907 | −1,50 | −1,93..+1,43 | 12, 11 (12, 13) | có | |
  | `vp:render:M4` | 1 | 7,111 / 7,062 / 7,126 | +1,24 | −0,08..+1,97 | 17, 11 (7, 13) | có | ĐẠT |
  | | 2 | 7,088 / 7,111 / 7,079 | −0,08 | −0,86..+0,77 | 11, 19 (13, 5) | có | |
  | `vp:render:M15` | 1 | 11,041 / 11,047 / 11,028 | +0,26 | −0,52..+1,03 | 19, 19 (5, 5) | có | ĐẠT |
  | | 2 | 11,093 / 11,090 / 11,068 | −0,21 | −0,27..+0,98 | 19, 17 (5, 7) | có | |

  **Kết luận chung theo 7.3: CHƯA ĐỦ DỮ LIỆU** (mức xấu nhất; không số đo nào KHÔNG ĐẠT; 4/7 ĐẠT). Ba số đo chưa đủ vì một lượt không đủ phân
  giải: `render:Off` lượt 2 chỉ 6 vòng sạch A/B (< 8); `render:GpuTimings` lượt 1 IQR A/A' tới +2,61 %; `vp:render:M0` lượt 1 IQR A/A' tới
  +2,40 %. Nhánh hồi quy lớn không áp được ở cả ba: trung vị A/B lớn nhất là +1,09 % (≤ +2 %). **Không nới ngưỡng, không lọc lại bảng, không
  chạy thêm lượt** (số lượt định trước là hai; không lượt nào `PARSE_ERROR`).

  Đọc số (không phải kết luận): ở cả hai lượt **không vòng nào bị loại vì tải** (`tải_ngoài` 0,020–0,038 lõi; loadavg thô 2,35–3,25, quy tắc
  RT1 sẽ lại loại 24/24). Mọi vòng bị loại là do hai lần **cùng nhãn** trong một vòng chênh > 3 % (`NOISE`), tức dao động của chính bench trên
  llvmpipe giữa hai lần chạy cách nhau vài chục giây, khi máy gần như chỉ có bench. Vậy "home1 không phân giải 2 %" của 7.3 không chỉ do máy
  bận: với 24 vòng, phép lọc 3 % để lại 6–19 vòng sạch mỗi số đo. Trung vị A/B của bảy số đo nằm trong −1,50..+1,24 %, đổi dấu giữa hai lượt ở
  năm số đo.

  **Bằng chứng tất định** (cho merge khi kết luận là CHƯA ĐỦ DỮ LIỆU, cùng PM duyệt rõ):
  - **A/B `Off` ở HEAD** (`msaab9-ab1`, kịch bản b5 fix1/b7 ngoài repo: hai cây `git archive`, mỗi cây một `CARGO_TARGET_DIR`, tệp đo tạm in số
    quanh `render_attempt` kèm `CARGO_MANIFEST_DIR`): `main` `d13ad55` (trước b1) và nhánh `2a5e8c2` (mã sản phẩm = `9e6ad9c`). **82/82 tệp giống
    từng SHA-256, 82/82 dòng số đo giống** (`AB_OK`, `REMOTE_EXIT=0`). Nhị phân thuộc đúng cây: dòng `Compiling` nêu `…/main/…` rồi `…/head/…`,
    SHA-256 `fd581f27…` và `61d3d3f7…`, mỗi dòng đo in `CARGO_MANIFEST_DIR` của đúng cây. Tổng 82 khung, hai bên bằng nhau: submit 82, pass 416,
    lô vẽ 778, `instance_bytes` 164.064, `targets_created` 161, `transient_peak_bytes` 1.233.420, `scene_target_bytes` 1.100.800, byte giữ cộng
    các khung 347.568.100, `effects_skipped` 0 (cùng số với b7).
  - **Bộ đếm của bench ABBA**: dòng "khung cuối" (primitive, lượt vẽ, pass, byte instance, byte tải lên) của A và B giống nhau ở cả bảy mục,
    cả hai lượt (không có dòng `FRAME_COUNTERS_AB`).
  - **Mô tả pipeline ở `Off`** (đọc mã, `git diff d13ad55 HEAD -- crates/macon-engine/src/gpu/pipeline.rs`): bốn dòng
    `multisample: wgpu::MultisampleState::default()` thành `multisample(samples)` = `MultisampleState { count: samples, ..Default::default() }`,
    tức đúng mặc định cũ khi 1 mẫu; các trường khác của mô tả không đổi. `off_creates_only_single_sample_pipelines` (b2) chạy trong gate.

  **Tài liệu.** `docs/RELEASE_NOTES.md`: dòng "MSAA chưa có" (dòng 114) **không sửa**: nó nằm trong phần mô tả alpha.1, mà biểu ngữ dòng 3
  của chính tệp cấm sửa ("KHÔNG sửa vào nội dung của alpha.1"; ở tag `v0.1.0-alpha.1` dòng đó đúng), và gradient, bóng đã làm cùng cách (dòng
  "chưa vẽ được … gradient" giữ nguyên, mục mới ở "Chưa phát hành"). Sự thật mới nằm ở "Chưa phát hành": mục "Thêm mới" về MSAA 4 mẫu
  (`Msaa`, `with_msaa` của ba cấu hình, mặc định `Off`, engine không tự bật, byte, hạ mẫu và `effects_degraded`, `Error::Unsupported`; chưa có
  hoặc chưa kiểm: GPU thật/#116 và +0,1 ms không tuyên bố đạt, cửa sổ thật mới xem tay một phần (Windows 11, 2026-12-17: `X4` mở, đổi cỡ,
  `gpu_bytes_held` hơn `Off` đúng 600 × 300 × 4 B × 4), `PostMultiplied` chưa xem, tham chiếu 4 mẫu cho path làm cùng WP-PATH, scissor của
  llvmpipe LLVM 15, trình duyệt) và một mục "Thay đổi hành vi nhỏ" về byte theo định dạng thật (b1). `docs/RELEASE_ALPHA_BETA.md`: dòng
  duy nhất có MSAA là điều kiện của Desktop Beta ("MSAA hoàn tất"), không phải trạng thái: không đổi. `docs/SDK.md`: câu "Chưa xem tay trên
  cửa sổ thật" đã sai một phần, sửa theo lần xem tay ngày 2026-12-17. Nguồn của lần xem tay: nhật ký PM (`STATUS.md` ngoài repo,
  2026-12-17 22:29 và 22:40), không có log trong repo. `python tools/check_user_docs.py`: `check_user_docs: OK`.

  **Chưa kiểm sau b9:** ABBA trên máy yên tĩnh hơn hoặc với bench ít dao động hơn (nợ đo lại, ghi vào #116); thời gian GPU thật và +0,1 ms
  (#116); `PostMultiplied` và thu nhỏ/mở lại trên cửa sổ thật; WARP và lavapipe của CI cho các commit này (chưa đẩy).

  **Bác bỏ:** "sửa dòng 'MSAA chưa có' (khoảng dòng 114)" của nhiệm vụ, lý do ở đoạn **Tài liệu**: thay bằng mục trong "Chưa phát hành".

  **Gate đầy đủ** (home1, `msaab9-gate1` ở `95b57e6`, sau cả ba lượt đo và A/B, không đo gì trong lúc gate; lệnh gate của nhiệm vụ nguyên văn,
  không lọc, thêm `&& echo GATE_EXIT=0`; đếm từ log đã lưu sau lượt): **`GATE_EXIT=0`, `REMOTE_EXIT=0`.** `cargo test`: 37 dòng kết quả,
  **1419 qua, 0 đỏ, 32 bỏ qua** (`#[ignore]` có sẵn; như gate b8 fix1, b9 không thêm test Rust); số dòng `SKIPPED:` = **0**; `SKIPPED-CAPABILITY`:
  10 dòng, như b8 fix1 (9 dòng `msaa-scissor-leak`, 1 dòng adapter phần mềm không có VRAM riêng); 0 dòng `FAILED` (các dòng `error[E0639]` là
  doctest `compile_fail`). Unittest công cụ 282 qua; `Ranh giới kiến trúc: OK`; `CODEMAP: khớp mã`; `check_user_docs: OK` (dòng "1 vi phạm" là
  của một unittest dựng tệp giả); wasm `cargo check` qua. Adapter: llvmpipe LLVM 15.0.7. Bộ ngẫu nhiên trong gate `seconds=181.1`,
  `excluded_pixels=9146` (như b8). Test của `changes/WP-MSAA-perf` không thuộc gate: chạy riêng ở `msaab9-parsetest` (49 qua).
