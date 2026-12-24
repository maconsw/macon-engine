# ADR 0013 — Texture API công khai

- **Trạng thái:** **Chấp nhận — 2026-12-14** (chủ dự án duyệt PR #92: "oke rồi, merge"; duyệt cả văn bản như đã đẩy, gồm các câu hỏi chủ dự án với khuyến nghị đi kèm). Trước đó: Đề xuất (2026-12-13). Đã sửa theo review của chủ dự án trên PR #92 (2026-12-13, review commit `ee79942`); phần không sửa và lý do ghi ở ADR 0015 mục "Phản biện review" (một mục chung cho cả hai ADR).
- **Sửa 4 (2026-12-22), quyết theo ủy quyền của chủ dự án:** chủ dự án giao Opus review và duyệt; đây không phải lời của chủ dự án. Chữ ADR có hiệu lực khi chủ dự án merge PR chứa nó. Nguồn: `macon-engine/results/opus-owner-delegated-2026-12-22.md` trong thư mục PM (ngoài repo), mục 2 và 3.4, gọi tắt là **QĐ-UQ**. Câu hỏi gốc nằm ở `changes/WP-T3.md` mục 12 (PR #209), ghi là "WP-T3 Q1"… để không lẫn với Q1–Q15 ở mục 9. Chỗ nào trái chữ cũ đều ghi **Trái chữ cũ** kèm chữ cũ. Tóm tắt: `changes/ADR-TEXTURE-DEVICE-LOST.md`.
- **Sửa 5 (2026-12-22) [Chấp nhận 2026-12-23; cửa sổ và headless đã có mã; ADR 0014 9.13]:** giai đoạn sau khi engine tự tạo lại GPU (ADR 0014 9.13). Chạm K4, K7, QĐ-6, QĐ-9; chỗ sửa ghi "sửa 5".
- **Ngày:** 2026-12-13
- **Phạm vi:**
  - API công khai cho texture của ứng dụng: handle, tạo, cập nhật, huỷ, tra cứu; dùng texture trong `DisplayList` (`Primitive::Image`); định dạng, lấy mẫu, quy ước màu và alpha của ảnh; lỗi; đường cửa sổ, headless và offscreen.
  - Hợp đồng tài nguyên chung (bảng handle có thế hệ, sổ ngân sách, vòng đời, giải phóng chờ) nằm ở **ADR 0015**. ADR này chỉ nêu phần công khai và trỏ sang 0015 cho phần nội bộ.
  - Texture làm **đích vẽ** của ứng dụng (render texture) chỉ được phác hình dạng ở mục 4.3 để handle không phải đổi về sau. Phần đó **không** thuộc đợt Beta của ADR này.
  - **Không** có chữ ký nào được freeze. Chữ ký ở mục 4 là đề xuất.
- **Thay thế:** bản nháp ngoài repo của PM (`ADR-0013-texture-api-DRAFT.md`, 2026-12-12). Bản này giữ hầu hết khuyến nghị của bản nháp, sửa ba chỗ: (1) `set_budget` theo ADR 0014 M-8 (lệnh hoãn), không "áp ngay" như Q6 của bản nháp; (2) vẽ bằng handle chết theo ADR 0014 9.4 H4 (bỏ + đếm, khung vẫn `Ok`) ở **mọi** đường, kể cả offscreen; (3) `ResourceStats`/`Diagnostics` đã `#[non_exhaustive]` trên `main` nên thêm trường không còn chờ G0.
- **Liên quan:** ADR 0014 (Chấp nhận có điều kiện; mục 5 G3; 9.4 giải phóng; 9.5 ngân sách device; M-3, M-4, M-9 còn chờ xác nhận), ADR 0015 (hợp đồng tài nguyên G3 và hạ tầng đích vẽ dùng chung; mục 1.6 ghi trạng thái các phụ thuộc và thứ tự triển khai), ADR 0017 (**Chấp nhận** 2026-12-13: damage QĐ-8, render target bền vững `R` QĐ-9, `MemoryLedger` QĐ-12).
- **Mốc mã đã đọc:** `main` tại `ca8b31a` (bản đầu đọc ở `5aa0779`; số dòng bị trôi trong `headless.rs`, `gpu/text_render.rs` đã sửa). Đường dẫn không ghi gốc nằm trong `crates/macon-engine/src/`. Hành vi wgpu đọc từ mã nguồn `wgpu-types-31.0.1` trong registry cục bộ, chưa chạy thử. Spike cũ đọc qua `docs/research/e4-texture-api-spike.md`.
- Người viết không chạy cargo, GPU hay test nào để soạn ADR. Mọi khẳng định hành vi là đọc mã. Điều chưa kiểm chứng ghi ở mục "Chưa kiểm chứng".

---

## 1. Bối cảnh — hiện trạng (đã đọc mã)

### 1.1 Kiểu đã có

- `ImageHandle` là kiểu **công khai** (`graphics/image.rs:310-315`) gồm `context: u64`, `index: u32`, `generation: u32`, đều riêng tư. Không có hàm công khai nào tạo hay nhận nó. Tài liệu hứa: handle của bộ vẽ khác "luôn là `Error::InvalidHandle`", và "sau này bọc được `TextureHandle` mà API không đổi" (`graphics/image.rs:304-309`).
- `ImageTable<T>` (`graphics/image.rs:346-461`) là bảng generational `pub(crate)`, đánh dấu `dead_code` "nối vào bộ vẽ ở bước GPU của E5.3" (`:345`). Ô có generation chạm `u32::MAX` bị loại, không quay vòng (`:453-456`). Bảng có ngân sách riêng `max_bytes` (`:352`, kiểm ở `:379-389`). Đây là bộ đếm thứ hai mà ADR 0014 4.6 yêu cầu bỏ.
- `DecodedImage` (`graphics/image.rs:107-146`): RGBA8 alpha thẳng, dữ liệu coi là sRGB (`:8-11`), dùng chung bằng `Arc`. `decode_png` kiểm giới hạn trước khi cấp phát (`:177-251`).
- `DecodeLimits::default()` cho phép cạnh **16384** (`graphics/image.rs:97-103`). Device lại được tạo với giới hạn mặc định:
  - offscreen chỉ xin thêm feature timestamp (`offscreen.rs:166-169`), cửa sổ dùng `Default::default()` (`gpu/surface.rs:53`);
  - `Limits::default()` có `max_texture_dimension_2d: 8192` ([wgpu-types 31.0.1] `src/limits.rs:456`).
  - Hệ quả: ảnh 16384 giải mã được nhưng không tải lên GPU được. Tài liệu `graphics/image.rs:60` nhắc một hàm `create_image` không tồn tại.
- `Paint` (`graphics/gradient.rs:325-335`) là enum công khai `#[non_exhaustive]` (`Solid`, `Linear`, `Radial`), chưa được primitive nào dùng.
- `Primitive` là `#[non_exhaustive]` với `Rect`, `Text`, `Viewport`, `Clip` (`display_list.rs:290-301`). Tài liệu ghi "CHƯA hỗ trợ: ảnh/texture của ứng dụng" (`display_list.rs:9`).
- `Error::InvalidHandle` đã có (`error.rs:53-54`). `Error` là `#[non_exhaustive]` (`error.rs:32`).
- `ResourceStats` và `Diagnostics` đã `#[non_exhaustive]` (`resource.rs:96`, `:126`). Thêm trường là cộng thêm.

### 1.2 Đích vẽ, định dạng, usage

| Đối tượng | Định dạng | Usage | Mẫu | Nguồn |
|---|---|---|---|---|
| Surface cửa sổ | định dạng có hậu tố sRGB đầu tiên trong capabilities, không có thì định dạng đầu tiên | `RENDER_ATTACHMENT` | 1 | `gpu/surface.rs:58-67` |
| Đích offscreen | `Rgba8UnormSrgb` | `RENDER_ATTACHMENT \| COPY_SRC` | 1 | `offscreen.rs:16`, `:291-305` |
| Texture viewport | định dạng đích của bộ vẽ | `RENDER_ATTACHMENT \| TEXTURE_BINDING` | 1 | `gpu/viewport.rs:59-73` |
| Atlas glyph | `R8Unorm` 2048² (4 MiB) | — | 1 | `gpu/text_render.rs:16-18`, `:149` |
| Atlas màu | `Rgba8Unorm` 1024² (4 MiB), đã nhân alpha trong sRGB mã hoá | — | 1 | `gpu/text_render.rs:21-23`, `:523`; `gpu/text_color.wgsl:1` |

- Sampler của viewport và atlas là `SamplerDescriptor::default()` (`gpu/viewport.rs:37`, `gpu/text_render.rs:155`), tức lọc gần nhất, kẹp cạnh. Viewport ghép 1:1 nên lọc không ảnh hưởng (`gpu/viewport.rs:36`).
- `Rgba8UnormSrgb` được wgpu bảo đảm dùng làm attachment, lấy mẫu, chép, MSAA 4x và resolve ([wgpu-types 31.0.1] `src/texture/format.rs:930-941`, `:989`). Định dạng này **không** có storage.

### 1.3 Màu và alpha

- CPU đổi màu sRGB sang tuyến tính (`gpu/instance.rs:8-20`). Giá trị xoá giữ RGB **không** nhân alpha (`gpu/instance.rs:64-71`).
- Shader hình và chữ trả **alpha thẳng** (`gpu/rect.wgsl:55`, `gpu/text.wgsl:39`). Mọi pipeline dùng `BlendState::ALPHA_BLENDING` (`gpu/pipeline.rs:42`, `:121`), tức RGB = `Cs·As + Cd·(1−As)` ([wgpu-types 31.0.1] `src/render.rs:195-203`).
- Blit viewport trả `textureSample(..) * tint` (`gpu/blit.wgsl:37-38`) qua `ALPHA_BLENDING`. Texture viewport nền trong suốt chứa RGB đã nhân alpha, nên blit nhân alpha **lần hai** (đóng góp `a²` thay vì `a`). Đây là suy luận từ mã, chưa có test pixel. ADR 0015 QĐ-8 xử lý.

### 1.4 Ngân sách

- `ResourceBudget` mặc định 1 GiB GPU và 1 GiB CPU (`resource.rs:79-83`). Đây là ước tính tài nguyên engine tự quản lý, không phải VRAM thật (`resource.rs:19-28`).
- `gpu_bytes_held` = atlas R8 + atlas màu (nếu đã tạo) + texture viewport + ước tính surface (`gpu/context.rs:57-64`).
- Texture viewport được kiểm **trước** khi tạo (`gpu/draw.rs:220-239`, `resource.rs:238-250`). Offscreen giữ chỗ đích + buffer đọc về + ảnh trả về trong `render` (`offscreen.rs:262-287`).

### 1.5 `Context` và các đường

- `Context` không chạm bộ vẽ. Nó giữ `TextSystem`, `Timers`, `Proxy`, ảnh chụp `ResourceStats` và `Commands` (`runtime/context.rs:17-24`). Tài liệu struct: "Các lệnh có hiệu lực sau khi `event` trả về" (`runtime/context.rs:16`).
- `set_budget` là lệnh hoãn "cho các khung SAU" (`runtime/context.rs:98-104`). ADR 0014 5.3 chỗ vướng 2 (M-8) đã chốt giữ ngữ nghĩa này.
- Cửa sổ dựng `Context` bằng struct literal trong `Runner::dispatch` (`platform/mod.rs:130-136`). Headless giữ `renderer: Option<OffscreenRenderer>` tạo lười (`headless.rs:743`, `:789-798`).

### 1.6 Spike và bản nháp

- Spike `e4-6-texture-spike` (không merge, dựa `render.rs` đã xoá) thử `TextureHandle`, `TextureFormat {Rgba8Srgb, Rgba8Linear}` và 5 phương thức trên `OffscreenRenderer` (`docs/research/e4-texture-api-spike.md:3-6`). Kết luận: handle generational chạy được, upload đồng bộ qua `Queue::write_texture`, việc mở là đường cửa sổ, `BufferHandle`, đọc ngược, mipmap, render target (`:32-38`).
- Bản nháp PM 2026-12-12 đề xuất 13 câu hỏi. ADR này trả lời chúng ở mục 3 và 9.

---

## 2. Ràng buộc kế thừa (không bàn lại)

| # | Ràng buộc | Nguồn |
|---|---|---|
| K1 | Handle thuộc **bộ vẽ** ở Beta. Handle của bộ vẽ khác ⇒ `InvalidHandle`. Nới sang device về sau **có thể phá API**, cần ADR riêng | ADR 0014 5.1 G3-1, 5.2 |
| K2 | Huỷ **tường minh**. Huỷ lần hai ⇒ `InvalidHandle`. Không `Drop` tự huỷ. Thả bộ vẽ = huỷ mọi tài nguyên của nó | G3-2 |
| K3 | Texture tính vào `ResourceBudget` chung. Không có bộ đếm thứ hai | G3-3; ADR 0014 4.6 |
| K4 | Không giữ bản CPU. Mất device ⇒ handle chết, ứng dụng tạo lại. (Sửa 5) [Chấp nhận 2026-12-23; cửa sổ và headless đã có mã; ADR 0014 9.13] Giữ nguyên khi engine tự phục hồi: `GpuRestored` là tín hiệu để ứng dụng nạp lại | G3-4; ADR 0014 9.13 |
| K5 | `Context` là resource service qua **trait nội bộ**. Không đưa `Gpu`/`Renderer` vào `runtime` | G3-5; ADR 0014 5.3 |
| K6 | Không dùng `FrameOutcome` để báo lỗi tạo tài nguyên ngoài khung | ADR 0014 5.3 |
| K7 | Mất device: thao tác, kể cả hàm đọc, ⇒ `Error::DeviceLost`; `destroy` vẫn `Ok`. **Trái chữ cũ** (sửa 4): "thao tác ⇒ `Error::Device`". (Sửa 5) [Chấp nhận 2026-12-23; cửa sổ và headless đã có mã; ADR 0014 9.13] Áp từ lúc mất tới khi có bộ vẽ mới; sau đó handle cũ ⇒ `InvalidHandle`, kể cả `destroy` (QĐ-6) | ADR 0014 4.3 (sửa 2026-12-22), 5.2; QĐ-UQ 2 (Q3), 3.4 |
| K8 | Thao tác ở luồng sở hữu bộ vẽ. Luồng nền đi qua `Proxy` | ADR 0014 5.2 |
| K9 | `set_budget` là lệnh hoãn. Mọi kiểm ngân sách trong một `event` dùng ngân sách đang hiệu lực lúc `event` bắt đầu | ADR 0014 5.3, M-8 |
| K10 | `destroy_*` vô hiệu lookup ngay (H1). Công việc đã giữ tham chiếu tiếp tục (H2). Bộ nhớ trả theo vòng đời riêng (H3). Vẽ handle chết ⇒ bỏ primitive và đếm, không lỗi cả khung (H4) | ADR 0014 9.4 |
| K11 | `runtime` không import `gpu`/`offscreen`/`platform`/`headless`. Kiểu `wgpu`/`winit` không lộ ở API công khai | `tools/check_boundaries.py`; CLAUDE.md mục 3 |
| K12 | Engine và UI là hai repo; đổi phá API đi theo chuỗi G0 (thêm → chuyển người gọi → phá → bump `rev`) | ADR 0014 6.1, mục 7 |

---

## 3. Quyết định

Mỗi QĐ ghi phương án, khuyến nghị và lý do.

### QĐ-1 — Một handle công khai: `TextureHandle`

| | (a) `TextureHandle` + `ImageHandle` song song | (b) `ImageHandle` là view bọc `TextureHandle` (texture + vùng nguồn) | **(c) Một handle `TextureHandle`** |
|---|---|---|---|
| API mới | Hai bộ tạo/huỷ cho cùng một thứ | Cần khái niệm view ngay | Nhỏ nhất |
| Phá API | Không | Không | Không (`ImageHandle` giữ nguyên chữ ký) |
| Nhược | Người dùng phải chọn; `Primitive::Image` nhận cái nào? | View chưa có người dùng ở Beta | Còn một kiểu công khai chưa được dùng |

**Khuyến nghị (c).**
- Mọi API mới dùng `TextureHandle`. Kiểu mờ, `Copy + Send + Sync`, trường riêng tư `(context, index, generation)` như `ImageHandle`.
- `ImageHandle` giữ nguyên, không được API mới dùng. Số phận (deprecate, xoá, hay tái dùng làm view theo (b)) quyết sau Beta (Q1).
- Bảng là `ResourceTable<T>` chung của ADR 0015 QĐ-2, tổng quát hoá `ImageTable` và **bỏ** `max_bytes` (K3).
- Câu "`TextureHandle`, `ImageHandle` dùng chung bảng" ở ADR 0014 5.2 được ADR 0015 sửa theo khuyến nghị này.

### QĐ-2 — Ý định sử dụng cố định lúc tạo

- Usage của texture wgpu là thuộc tính lúc tạo, không nới sau được. Texture API vì vậy phân biệt **loại** ngay từ đầu:
  - `Sampled` (Beta): ảnh tải lên, dùng làm nguồn vẽ. Usage nội bộ `TEXTURE_BINDING | COPY_DST`.
  - `RenderTarget` (sau Beta, mục 4.3): ứng dụng vẽ `DisplayList` vào texture rồi dùng như ảnh. Usage nội bộ `RENDER_ATTACHMENT | TEXTURE_BINDING`.
  - `Readback` (sau Beta): thêm `COPY_SRC`.
- Loại là **hàm tạo khác nhau** (`create_texture` cho `Sampled`; `create_render_texture` về sau), không phải cờ trong một struct. Lý do: mỗi loại có tham số khác (dữ liệu ảnh hay kích thước + màu xoá) và người dùng không thể tạo tổ hợp vô nghĩa.
- Handle là **một kiểu** cho mọi loại. Thao tác không hợp với loại (vd. `update_texture` trên render texture) ⇒ `Error::InvalidHandle` với thông điệp nêu loại. Không thêm biến thể `Error` cho ca này (sửa 4: chữ cũ "ở Beta" không còn đúng chung, xem QĐ-9).
- Tổ hợp (định dạng, loại, kích thước) mà device không hỗ trợ ⇒ lỗi rõ lúc tạo, không âm thầm hạ cấp (yêu cầu Q6 của bản nháp G6a của PM). Ở Beta chỉ có một định dạng (QĐ-3) nên chỉ còn ca kích thước.

### QĐ-3 — Định dạng và cách lưu

**Đầu vào (Beta):** chỉ một định dạng: **RGBA8, mã hoá sRGB, alpha thẳng, hàng liên tục**. Đây là đúng ngữ nghĩa của `DecodedImage`. Hàm tạo nhận `&DecodedImage` (đã kiểm độ dài và kích thước, `graphics/image.rs:117-130`), nên không cần tham số định dạng và không cần enum `TextureFormat` công khai ở Beta.

**Cách lưu nội bộ:**

| | (a) `Rgba8UnormSrgb` alpha thẳng; shader nhân alpha sau khi lấy mẫu | **(b) `Rgba8UnormSrgb` premultiplied tuyến tính; CPU nhân alpha lúc tải** | (c) Tải alpha thẳng vào texture tạm rồi pass GPU nhân alpha |
|---|---|---|---|
| Lọc song tuyến | Sai ở cạnh trong suốt: màu của texel `α = 0` rò vào (viền tối hoặc viền màu) | Đúng: lọc trên giá trị đã nhân | Đúng |
| Khớp hợp đồng alpha của ADR 0015 QĐ-8 | Không | Có | Có |
| Chi phí | Không thêm | CPU một lượt qua ảnh + bộ đệm tạm `w×h×4` | Thêm một texture tạm cỡ ảnh + một pass |
| Độ chính xác | Đầy đủ | Mất chính xác ở alpha rất thấp (8 bit), như trình duyệt | Như (b) |

**Khuyến nghị (b).**
- Với mỗi texel: giải mã sRGB → tuyến tính, nhân alpha, mã hoá sRGB lại vào định dạng `Rgba8UnormSrgb`. Khi lấy mẫu, phần cứng giải mã ra tuyến tính premultiplied rồi mới lọc.
- Ảnh đục hoàn toàn (mọi alpha = 255) không cần đổi: kiểm trong lượt quét, tải thẳng, không cấp bộ đệm tạm.
- Bộ đệm tạm cấp bằng `try_reserve_exact` (mẫu `graphics/image.rs:233-239`) và **tính vào ngân sách CPU** trong lúc tải.
- Phép đổi dùng bảng tra 256 mục cho giải mã. Mã hoá dùng bảng hoặc công thức; WP-T chọn bằng số đo và test khứ hồi.
- Loại (a) vì sai ở cạnh và lệch hợp đồng alpha. Loại (c) vì tốn VRAM tạm cỡ ảnh, và một ảnh lớn có thể vượt ngân sách chỉ vì bước chuyển đổi.

**Về sau (cộng thêm):** `create_texture_with(desc, bytes)` cho R8 (mặt nạ), RGBA8 tuyến tính, `Rgba16Float`. Enum định dạng công khai khi đó sẽ `#[non_exhaustive]`.

### QĐ-4 — Lấy mẫu

- `ImagePrimitive` mang `ImageSampling { Linear (mặc định), Nearest }` (`#[non_exhaustive]`). Kẹp cạnh. Không lặp (repeat) ở Beta.
- **Không mipmap ở Beta.** Thu nhỏ hơn 2 lần sẽ răng cưa (aliasing). Đây là giới hạn có tài liệu. Sinh mipmap là cộng thêm về sau (một cờ lúc tạo, ADR khác).
- Sampler sống trong bộ vẽ, dùng chung theo chế độ lấy mẫu (2 sampler). Không lộ sampler ra API.

### QĐ-5 — Nơi gọi: đồng bộ qua `Context`, và phương thức trên `OffscreenRenderer`

| | **(a) Đồng bộ: `ctx.create_texture(..) -> Result<TextureHandle, Error>`** | (b) Hoãn qua `Commands`, handle "dự trù" | (c) Chỉ offscreen |
|---|---|---|---|
| Kênh lỗi | Giá trị trả về của chính lời gọi | Cần trạng thái `Pending`, kênh lỗi riêng (`PlatformEvent` mới), quy tắc dùng handle pending trong cùng khung | Như (a) |
| Khả thi | ADR 0014 5.3: tạo texture + `queue.write_texture` không cần `poll`; bắt OOM bằng error scope như mỗi khung (`gpu/scope.rs`) | Có, phức tạp hơn nhiều | Không đủ cho Beta |

**Khuyến nghị (a).** Xử lý 5 chỗ vướng của ADR 0014 5.3:
1. **Headless tạo bộ vẽ lười.** Service headless tạo `OffscreenRenderer` ở lời gọi tài nguyên **đầu tiên**. Lỗi `NoAdapter` trả qua chính lời gọi đó. Hợp đồng "app không vẽ thì không cần adapter" sửa thành "app không vẽ **và** không tạo tài nguyên thì không cần adapter". `max_texture_dimension()` **không** kích hoạt tạo lười; trả `None` khi chưa có bộ vẽ.
2. **Thứ tự ngân sách:** theo K9. `set_budget(b)` rồi `create_texture` trong cùng `event` kiểm theo ngân sách **cũ**. Bốn test bắt buộc (a)–(d) của ADR 0014 5.3 thuộc WP-T3.
3. **Mất device không lộ qua scope khi tạo tài nguyên:** service kiểm health **trước** mọi thao tác, mất thì trả `Error::DeviceLost` (sửa 4). Vẫn còn cửa sổ thời gian handle "sinh ra đã chết" (ADR 0014 R-3); handle đó sẽ bị bỏ khi vẽ theo H4.
4. **Khoá:** trong giai đoạn 1 của G2 và khi có từ 2 device, tạo texture ở cửa sổ đi qua gate, nên `App::event` có thể chờ `poll` của offscreen. ADR này không đổi điều đó, chỉ yêu cầu đo (X-M biến thể cửa sổ). **Trước khi có G2** (sửa 4): đường cửa sổ không lấy khoá GPU cho lời gọi texture, như khung cửa sổ hôm nay; giới hạn đi kèm ở mục 9.
5. **Điểm dựng `Context`:** mọi chỗ dựng `Context` thêm trường `resources: Option<&mut dyn ResourceService>`. Test runtime/platform không có GPU ⇒ `None`, phương thức trả `Error::Device("no GPU renderer in this context")`, không panic. Đây không phải mất device nên giữ `Error::Device` (sửa 4).

- `ResourceService` là `pub(crate) trait`, đặt ở `runtime/` (dữ liệu thuần, không import `gpu`). `platform` cài cho `Renderer`; `headless` cài qua `offscreen` (K11).
- Tài liệu `runtime/context.rs:16` sửa: "Lệnh vẽ, ngân sách và các lệnh khác có hiệu lực sau khi `event` trả về; thao tác tài nguyên (`create_texture`…) có hiệu lực ngay." `Context` đã có tiền lệ thao tác có hiệu lực ngay (`cancel_timer`, `set_timer_*`).
- `Context::resource_stats()` là ảnh chụp đầu sự kiện (`runtime/context.rs:92-97`), nên không thấy texture vừa tạo trong cùng sự kiện. Ghi vào tài liệu; không đổi.

**Hợp đồng chung bất đồng bộ + API blocking riêng cho native (chủ dự án đồng ý 2026-12-14, Q15; đồng bộ với ADR 0018 QĐ-13, PR #100).** Khuyến nghị (a) ở trên được **sửa**: `create_texture` và `update_texture` **không** chờ kết quả GPU.
- **Kiểm tra CPU đồng bộ, trả ngay:** kích thước, định dạng, ngân sách (đặt trước), handle hợp lệ. Lỗi ở bước này là `Err(Error)` (bảng QĐ-9). Qua bước này, `create_texture` trả `TextureHandle` ngay và texture ở trạng thái `Pending`.
- **Kết quả GPU bất đồng bộ:** validation, OOM (error scope) và mất device sau lời gọi hợp lệ hoá sau, thành `TextureStatus::Ready` hoặc `Failed(TextureFailure)`. Báo bằng `texture_status(h)` và sự kiện `PlatformEvent::TextureStatus { texture, status }`.
- **Giả lập lỗi ở headless (sửa 6, đề xuất, chờ chủ dự án duyệt; macon-ui#110; API Experimental; Opus quyết theo ủy quyền của chủ dự án, 2026-12-24; mã ở nhánh `test/texture-upload-fault`, chưa merge):** `InputScript::with_texture_failure(at, failure)` làm hỏng thao tác tạo hay cập nhật được nhận kế tiếp từ mốc `at` với `OutOfMemory` hoặc `Validation`, qua đúng đường phân giải của lỗi thật. `DeviceLost` bị từ chối: dùng `InputScript::with_gpu_loss` (ADR 0014 9.13.3). `OffscreenRenderer` không có API tương đương.
- **Gộp sự kiện (sửa 4; QĐ-UQ 2, WP-T3 Q4):** mỗi texture có tối đa **một** sự kiện mỗi lượt phát, mang trạng thái lúc phát. **Trái chữ cũ:** "một sự kiện mỗi lần chuyển sang `Ready` hoặc `Failed`". Lý do: bản blocking có thể chuyển trạng thái nhiều lần trong một `event`, và V15 đã đòi hai `update` gộp một sự kiện. **Người soạn thêm (không phải QĐ-UQ):** ứng dụng không được đếm sự kiện để biết số thao tác.
- **Native-only, blocking:** `create_texture_blocking` và `update_texture_blocking` (`cfg(not(target_arch = "wasm32"))`) chờ tới khi trạng thái phân giải và đổi kết quả GPU thành `Err` theo QĐ-9. Chỉ dùng ở khởi động, offscreen/headless, test và công cụ; không có trong mã dùng chung (ADR 0018 QĐ-13). Tài liệu ghi `Native-only, blocking`.
- **Khi nào trạng thái phân giải (sửa 4; QĐ-UQ 2, WP-T3 Q2):**
  - Cửa sổ native và headless: ở **lượt phát**, sau khi `App::event` trả về và các lệnh hoãn đã áp, **hoặc ở đầu lần thử vẽ, nếu lần thử vẽ tới trước**; sự kiện vẫn phát ở lượt phát. Không cần khung nào. Trong chính `event` đó texture vẫn `Pending`, trừ khi gọi bản blocking.
  - Nguyên tắc chung cho mọi máy chủ (cửa sổ, headless, `OffscreenRenderer` trực tiếp, web): đầu mỗi lần thử vẽ phân giải mọi kết quả GPU đã có **trước** khi lấy damage. Offscreen đã làm vậy (`offscreen.rs:477`); đường cửa sổ chưa, việc đó thuộc WP-IMG (S1). **Người soạn thêm (không phải QĐ-UQ):** nguyên tắc này và mốc đầu lần thử vẽ ở gạch trên.
  - `OffscreenRenderer` dùng trực tiếp (không có `App::event`): như cũ, ở lần `render` kế tiếp, `flush_resources()` hoặc bản blocking. **Người soạn thêm (không phải QĐ-UQ):** QĐ-UQ không nhắc ca này.
  - Web: không đổi ở sửa này, theo ADR 0018 QĐ-9 mục 7. **Người soạn thêm (không phải QĐ-UQ).**
  - **Trái chữ cũ:** "cửa sổ native: khi error scope của khung chứa thao tác trả về" và "headless: ở lần `render` kế tiếp". Lý do: trên native, kết quả scope của thao tác đã có khi lời gọi trả về (`with_frame_scopes` chờ đồng bộ, `gpu/textures.rs:280`, `:334`). Giữ chữ cũ thì ứng dụng chờ `Ready` rồi mới vẽ sẽ không bao giờ nhận được `Ready`.
- Thứ tự hàng đợi GPU đảm bảo texture `Pending` được lấy mẫu đúng nội dung ở các khung sau.
- **Vẽ:** texture `Pending` được vẽ bình thường; texture `Failed` bị bỏ khi vẽ như handle đã huỷ (H4, đếm `images_skipped`). Handle `Failed` vẫn phải `destroy_texture` để trả slot (ADR 0015 QĐ-5).

### QĐ-6 — Huỷ, vòng đời, vẽ bằng handle chết

- `destroy_texture` vô hiệu handle **ngay** (K10, H1), trả `Ok(())`. Lần hai ⇒ `InvalidHandle`.
- Byte GPU **không** trả ngay. Chúng chuyển sang trạng thái chờ trả (`pending_release`) và vẫn tính vào ngân sách tới khi GPU xong việc (H3). Cơ chế ở ADR 0015 QĐ-5. Nếu chủ dự án bác M-3 của ADR 0014, ADR 0015 ghi rõ phương án lùi.
- **Vẽ primitive tham chiếu handle chết** (đã huỷ, của bộ vẽ khác, chết do mất device): primitive bị bỏ, đếm vào `Diagnostics::images_skipped` (trường mới), khung vẫn `Ok`/present bình thường. Áp cho cửa sổ, headless **và** offscreen (K10, H4).
  - Khác bản nháp PM: bản nháp cho offscreen trả `Err(InvalidHandle)`. ADR 0014 9.4 H4 đã chốt "bỏ + đếm" và cấm ADR 0013 đổi sang lỗi cả khung. Nhất quán ba đường cũng giúp test oracle (cùng display list, cùng kết quả).
  - Lưu ý bất đối xứng có sẵn: offscreen trả `Error::Budget` khi có primitive bị bỏ **vì ngân sách** (`offscreen.rs:323-325`). Handle chết không phải lỗi ngân sách nên không đi đường này.
- `destroy` trong cùng `event` với `ctx.draw(list)` dùng handle đó: `draw` áp sau `event`, `destroy` có hiệu lực ngay ⇒ khung đó bỏ primitive và đếm (H4). Thứ tự gọi trong `event` không đổi kết quả. Ghi tài liệu.
- Quên huỷ: texture sống tới khi bộ vẽ bị thả. `ResourceStats::textures` và `texture_bytes` cho thấy số đang giữ.
- **Sau khi engine tự tạo lại GPU (sửa 5) [Chấp nhận 2026-12-23; cửa sổ và headless đã có mã; ADR 0014 9.13].** Đường cửa sổ và headless thay cả bộ vẽ. Bộ vẽ mới có id riêng (`next_renderer_id`, `resource/table.rs:61`), nên:
  - Mọi `TextureHandle` cũ ⇒ `InvalidHandle`, kể cả ở `destroy_texture` (K1). Không handle cũ nào trỏ nhầm sang texture mới. Ứng dụng bỏ handle cũ, không cần huỷ.
  - Ứng dụng nạp lại texture khi nhận `PlatformEvent::GpuRestored`: **một** sự kiện cho cả bộ vẽ, không phải một sự kiện cho từng texture. Tạo lại ngay trong sự kiện đó thì khung kế tiếp có đủ ảnh.
  - Quên nạp lại: ảnh bị bỏ khi vẽ và đếm `images_skipped` như handle chết ở trên. Không panic, không vẽ nội dung khác.
  - Engine chỉ đổi bộ vẽ giữa hai sự kiện: trong một lần `App::event` handle không đổi nghĩa.
- **Đổi nội dung mà giữ handle.** `update_texture` (và `render_to_texture` về sau, 4.3) đổi pixel nhưng giữ nguyên `TextureHandle`; ứng dụng có thể giữ nguyên cả `Arc<DisplayList>`. Engine **phải** hiện nội dung mới ở khung kế tiếp trên mọi đường vẽ (D/F/P/C của ADR 0017 QĐ-9) và không trả cache cũ. Cơ chế (nội bộ): mỗi texture có `content_revision`, tăng sau mỗi `update_texture`, `render_to_texture` hay `destroy_texture` thành công; damage của khung cộng biên các quad ảnh có revision đổi, và cache lớp so tập phụ thuộc `(handle, revision)` (ADR 0015 QĐ-13, QĐ-11). Ứng dụng không phải đổi display list hay handle. Không có API công khai mới cho việc này.

### QĐ-7 — `Primitive::Image`

- Biến thể mới `Primitive::Image(ImagePrimitive)` (tên khớp ROADMAP WP-IMG và spike). Thêm biến thể vào enum `#[non_exhaustive]` là cộng thêm ra ngoài crate.
- `ImagePrimitive` `#[non_exhaustive]`, dựng bằng `ImagePrimitive::new(texture, rect)` và các `with_*`:
  - `rect: Rect` (dp, đích);
  - `source: Option<PixelRegion>` (vùng nguồn theo pixel của texture, `None` = cả texture). Có ngay ở Beta vì sprite sheet và atlas ảnh là nhu cầu cơ bản. Chi phí cài đặt là toạ độ UV **cộng kẹp theo vùng**: lọc `Linear` ở mép vùng lấy trung bình với texel ngay ngoài vùng, tức màu của sprite bên cạnh trong atlas. Quy tắc: shader kẹp toạ độ lấy mẫu vào `[x + 0,5; x + width − 0,5] × [y + 0,5; y + height − 0,5]` (texel, tâm texel mép vùng) trước khi lấy mẫu, cho cả `Linear` và `Nearest`. Vì không có mipmap ở Beta (QĐ-4), kẹp nửa texel là đủ để không bao giờ đọc ngoài vùng. Hệ quả: hàng/cột texel mép được kéo giãn ra nửa texel cuối, như kẹp cạnh của cả texture. Ứng dụng không cần chừa gutter giữa các sprite. Khi có mipmap (ADR khác), gutter hoặc kẹp theo mức mip phải xét lại;
  - `sampling: ImageSampling` (QĐ-4);
  - `opacity: f32` trong `[0, 1]` (nhân vào RGBA premultiplied; rẻ, và các hiệu ứng về sau cần);
  - `corner_radius` **không** có ở Beta (ảnh bo góc cần clip bo góc hoặc mặt nạ SDF; quyết cùng E5.2).
- **Ai thêm biến thể:** WP-IMG, cùng lúc có pipeline vẽ. WP-T không sửa `display_list.rs`, `gpu/draw.rs`, `gpu/pipeline.rs`, để không tranh làn mã E5. ADR này chỉ chốt **tên và hình dạng**.
- Trong crate phải sửa mọi `match` đầy đủ trên `Primitive` (vd. `DisplayList::has_text`, `Gpu::add_list` ở `gpu/draw.rs:166-289`).
- Toạ độ và làm tròn: `rect` đổi sang pixel vật lý theo cùng quy tắc `viewport_placement`/`PixelRect::from_clip` (gốc làm tròn, kích thước `ceil`; `gpu/target.rs:39-53`, `gpu/clip.rs:34-45`), để ảnh 1:1 ở 125%/150% khớp lưới pixel như viewport.

### QĐ-8 — Giới hạn kích thước

- Mỗi cạnh `1..=max_texture_dimension_2d` của device (8192 với giới hạn mặc định, 1.1). Vượt hoặc bằng 0 ⇒ `Error::InvalidSize`. Byte = `w×h×4` bằng `checked_mul`.
- Công khai `max_texture_dimension()` để ứng dụng biết trước.
- Sửa tài liệu `graphics/image.rs:60` (thay `create_image` bằng `create_texture`) và ghi rõ chênh lệch 16384/8192.
- Nâng giới hạn device (xin `adapter.limits()`) là quyết định của ADR 0014 9.7 (G7), ngoài ADR này (Q5).

### QĐ-9 — Lỗi

**Thêm một biến thể: `Error::DeviceLost(String)`** (sửa 4; QĐ-UQ 3.4), mang lý do của wgpu. **Trái chữ cũ:** "Không thêm biến thể `Error` ở Beta".
- Dùng ở **mọi** chỗ báo mất device: khung cửa sổ, offscreen, texture (gồm bản blocking), khởi tạo (ADR 0014 4.3).
- `Error::Device` giữ cho: lỗi validation, tạo device thất bại, `Context` không có bộ vẽ.
- Lý do: hôm nay ba nơi tự ghép ba thông báo (`gpu/frame.rs:109`, `gpu/context.rs:642`, `gpu/textures.rs:471`), nên ứng dụng phải so chuỗi mới biết là mất device (`changes/WINDOW-ERRORS.md` W-11).

Lỗi chia hai loại: **(A) lỗi CPU, trả ngay trong `Result` của lời gọi**; **(B) lỗi GPU bất đồng bộ, báo qua `TextureStatus::Failed`** (và ở bản blocking đổi thành `Err` theo cột "Lỗi"). Bảng:

| Tình huống | Lỗi |
|---|---|
| Cạnh 0, vượt giới hạn texture, vùng cập nhật ra ngoài texture | `InvalidSize` |
| **(A)** Vượt `ResourceBudget` (GPU hoặc CPU tạm: đặt trước ở sổ, ADR 0015 QĐ-4), tràn số | `Budget` |
| Handle đã huỷ, giả, của bộ vẽ khác, sai loại cho thao tác | `InvalidHandle` |
| Mất device đã được ghi nhận trước thao tác, kể cả hàm đọc (sửa 4; **trái chữ cũ:** `Device`) | `DeviceLost` |
| `Context` không có bộ vẽ | `Device` |
| Headless tạo bộ vẽ lười thất bại | `NoAdapter` |
| **(B)** Lỗi validation của wgpu khi tạo hoặc ghi (lỗi cài đặt) | `TextureStatus::Failed(Validation)`; bản blocking: `Device` (thông điệp nêu validation) |
| **(B)** OOM GPU bắt qua error scope sau khi lời gọi đã được nhận | `Failed(OutOfMemory)`; bản blocking: `Budget` |
| **(B)** Mất device sau khi lời gọi đã được nhận | `Failed(DeviceLost)`; bản blocking: `DeviceLost` (sửa 4; **trái chữ cũ:** `Device`) |

- **Hàm đọc sau khi mất device (sửa 4; QĐ-UQ 2, WP-T3 Q3):** `texture_info` và `texture_status` trả `Err(DeviceLost)`, không trả `Ok(Failed(DeviceLost))`. `Failed(DeviceLost)` tới ứng dụng qua sự kiện hoặc `flush_resources`. **Trái chữ cũ:** câu "báo qua `TextureStatus::Failed`" ở trên cùng câu "Báo bằng `texture_status(h)`" ở QĐ-5 cho phép hiểu là hàm đọc trả `Ok`; với mất device thì không. Khớp mã đã merge (`TextureStore::info`, `gpu/textures.rs:374`).
- **Mất device không sinh sự kiện cho mọi texture** (**người soạn thêm**, không phải QĐ-UQ; theo ADR 0018 QĐ-9 mục 7 và `Textures::resolve`, `graphics/texture.rs:987`): chỉ texture còn thao tác **chờ** phân giải mới chuyển sang `Failed` và được báo. Texture đã `Ready` hoặc `Failed` và không còn thao tác chờ **không** có chuyển trạng thái mới, nên không có sự kiện, dù tay cầm của nó đã chết. Ứng dụng nhận biết mất device qua `Error::DeviceLost` từ lời gọi hoặc kết quả khung, **không** chờ sự kiện cho từng texture.
- **Thao tác đã có lỗi rồi mới mất device (sửa 4; QĐ-UQ 2, WP-T3 Q8):** giữ lỗi đã ghi. Chữ cũ không nêu thứ tự, nên đây là bổ sung, không trái. QĐ-UQ chỉ quyết mục 2 dưới đây. **Người soạn thêm (không phải QĐ-UQ):** mục 1 và câu về thao tác hỏng đầu tiên, ghi theo mã đã merge (mục 3 đã có ở hàng (B) của bảng trên). Thứ tự đầy đủ:
  1. (người soạn thêm) mất device đã được ghi nhận lúc scope của thao tác đóng ⇒ `DeviceLost`, dù scope có lỗi (`classify`, `gpu/textures.rs:177`);
  2. scope có lỗi, rồi mới mất device trước lúc phân giải ⇒ giữ `OutOfMemory` hoặc `Validation` (`publish`, `gpu/textures.rs:391`);
  3. scope sạch, rồi mất device trước lúc phân giải ⇒ `DeviceLost`.

  (Người soạn thêm) Nhiều thao tác trên một texture: lỗi của thao tác hỏng đầu tiên theo thứ tự nhận (`Textures::resolve`, `graphics/texture.rs:987`).

- **Trong lúc chưa có GPU (sửa 5) [Chấp nhận 2026-12-23; cửa sổ và headless đã có mã; ADR 0014 9.13]:** từ khi thả bộ vẽ cũ tới `GpuRestored`, và sau `GpuUnavailable`: tạo, cập nhật và hàm đọc ⇒ `Err(DeviceLost)`; `destroy_texture` ⇒ `Ok`; `max_texture_dimension` ⇒ `None`. Không dùng hàng "`Context` không có bộ vẽ ⇒ `Device`" của bảng cho ca này. Headless cũng vậy: quy tắc tạo bộ vẽ lười ở lời gọi tài nguyên đầu tiên chỉ áp khi lượt chạy **chưa từng** có bộ vẽ. Trong lúc phục hồi và ở Ngừng, lời gọi tài nguyên **không** tạo bộ vẽ; chỉ lịch thử của ADR 0014 9.13.3 tạo. `TextureStatus(Failed(DeviceLost))` của texture còn thao tác chờ phải được phát **trước** khi thả bộ vẽ cũ. Sau `GpuRestored`, handle cũ ⇒ `InvalidHandle` (QĐ-6).

- Thêm `Error::Unsupported` cho tổ hợp định dạng/loại không hỗ trợ là cộng thêm (enum `#[non_exhaustive]`). Chỉ xét khi có định dạng thứ hai (Q10).

### QĐ-10 — Luồng

- `TextureHandle` là dữ liệu thuần nên tự động `Send + Sync + Copy`. Dựng `DisplayList` ở luồng khác được. Thêm test biên dịch kiểu `fn _assert<T: Send + Sync + Copy>()`.
- Mọi thao tác cần `&mut Context` hoặc `&mut OffscreenRenderer` ở luồng sở hữu (K8). Mẫu khuyến nghị (ghi vào `docs/SDK.md`): luồng nền `decode_png`, gửi `DecodedImage` (rẻ để clone) qua kênh, gọi `Proxy::wake`, luồng chính `create_texture`.
- Không có upload từ luồng nền ở Beta.

### QĐ-11 — Thống kê và chẩn đoán

- `ResourceStats` thêm: `textures: u64` (số handle sống), `texture_bytes: u64` (byte GPU của texture ứng dụng đang giữ), `pending_release_bytes: u64` (byte đã vô hiệu, chờ GPU xong; dùng chung cho mọi loại tài nguyên, ADR 0015).
- `Diagnostics` thêm: `images_skipped: u64` (primitive ảnh bị bỏ vì handle chết hoặc vượt ngân sách instance).
- `gpu_bytes_held` gồm cả `texture_bytes` và `pending_release_bytes` (để trần cứng thấy, K3).
- Cả hai struct đã `#[non_exhaustive]` (1.1) nên đây là cộng thêm. Danh sách trường là câu hỏi G3-6 của ADR 0014 (Q11).

### QĐ-12 — `GpuContext` công khai

- Không cần. Handle theo bộ vẽ, tạo qua `Context`/`OffscreenRenderer`, đủ cho Beta. Đề nghị ghi quyết định 6.1 #7 của ADR 0014 là "tiếp tục hoãn sau Beta" (Q2).

---

## 4. API Rust đề xuất — **ĐỀ XUẤT, CHƯA FREEZE**

### 4.1 Đợt Beta

```rust
// graphics/texture.rs (mới; `pub mod texture;` trong graphics/mod.rs)
/// Tay cầm tới một texture do bộ vẽ sở hữu. `Copy`, không giữ dữ liệu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureHandle { /* context: u64, index: u32, generation: u32 — riêng tư */ }

/// Trạng thái kết quả GPU của thao tác gần nhất trên texture (QĐ-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextureStatus { Pending, Ready, Failed(TextureFailure) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextureFailure { OutOfMemory, Validation, DeviceLost }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextureInfo {
    pub width: u32,   // pixel
    pub height: u32,  // pixel
    pub bytes: u64,   // byte GPU tính vào ResourceBudget
    pub status: TextureStatus,
}

/// Vùng chữ nhật theo pixel của texture: `[x, x + width) × [y, y + height)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PixelRegion { pub x: u32, pub y: u32, pub width: u32, pub height: u32 }

// runtime/context.rs — impl Context<'_>  (HỢP ĐỒNG CHUNG Native + Web: kiểm CPU đồng bộ, kết quả GPU bất đồng bộ)
/// `Err` chỉ cho lỗi CPU (QĐ-9 (A)). `Ok(handle)` ⇒ texture `Pending`; kết quả GPU qua `texture_status` và
/// `PlatformEvent::TextureStatus`.
pub fn create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error>;
pub fn update_texture(&mut self, texture: TextureHandle, origin: (u32, u32), image: &DecodedImage)
    -> Result<(), Error>;                         // Ok ⇒ nhận; texture chuyển Pending
pub fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), Error>;   // luôn dùng được, kể cả Pending/Failed
pub fn texture_info(&self, texture: TextureHandle) -> Result<TextureInfo, Error>; // có `status`
pub fn texture_status(&self, texture: TextureHandle) -> Result<TextureStatus, Error>;
pub fn max_texture_dimension(&self) -> Option<u32>; // None khi chưa có bộ vẽ (không tạo lười)

// Native-only, blocking: chờ phân giải trạng thái rồi đổi lỗi GPU thành Err (QĐ-9 cột "bản blocking").
#[cfg(not(target_arch = "wasm32"))]
pub fn create_texture_blocking(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error>;
#[cfg(not(target_arch = "wasm32"))]
pub fn update_texture_blocking(&mut self, texture: TextureHandle, origin: (u32, u32), image: &DecodedImage)
    -> Result<(), Error>;

// offscreen.rs — impl OffscreenRenderer (cùng ngữ nghĩa; thêm cách phân giải)
pub fn create_texture(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error>;
pub fn update_texture(&mut self, texture: TextureHandle, origin: (u32, u32), image: &DecodedImage)
    -> Result<(), Error>;
pub fn destroy_texture(&mut self, texture: TextureHandle) -> Result<(), Error>;
pub fn texture_info(&self, texture: TextureHandle) -> Result<TextureInfo, Error>;
pub fn texture_status(&self, texture: TextureHandle) -> Result<TextureStatus, Error>;
/// Phân giải mọi thao tác Pending (offscreen không có vòng khung): trả danh sách chuyển trạng thái.
pub fn flush_resources(&mut self) -> Result<Vec<(TextureHandle, TextureStatus)>, Error>;
#[cfg(not(target_arch = "wasm32"))]
pub fn create_texture_blocking(&mut self, image: &DecodedImage) -> Result<TextureHandle, Error>;
#[cfg(not(target_arch = "wasm32"))]
pub fn update_texture_blocking(&mut self, texture: TextureHandle, origin: (u32, u32), image: &DecodedImage)
    -> Result<(), Error>;
pub fn max_texture_dimension(&self) -> u32;

// platform: sự kiện (cộng thêm, enum PlatformEvent là #[non_exhaustive])
// PlatformEvent::TextureStatus { texture: TextureHandle, status: TextureStatus }  // tối đa một mỗi texture mỗi lượt (QĐ-5)

// error.rs: biến thể mới (enum đã #[non_exhaustive]; sửa 4, QĐ-9)
// Error::DeviceLost(String)

// display_list.rs — thêm ở WP-IMG; tên và hình dạng chốt tại đây
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ImageSampling { #[default] Linear, Nearest }

#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ImagePrimitive {
    pub texture: TextureHandle,
    pub rect: Rect,                   // dp
    pub source: Option<PixelRegion>,  // None = cả texture
    pub sampling: ImageSampling,
    pub opacity: f32,                 // [0, 1]
}
impl ImagePrimitive {
    pub const fn new(texture: TextureHandle, rect: Rect) -> Self;
    pub const fn with_source(self, source: PixelRegion) -> Self;
    pub const fn with_sampling(self, sampling: ImageSampling) -> Self;
    pub fn with_opacity(self, opacity: f32) -> Self; // kẹp vào [0, 1]; NaN ⇒ 0
}
// enum Primitive { …, Image(ImagePrimitive) }
impl DisplayList { pub fn push_image(&mut self, image: ImagePrimitive); }

// resource.rs — trường mới (struct đã #[non_exhaustive])
// ResourceStats { …, textures: u64, texture_bytes: u64, pending_release_bytes: u64 }
// Diagnostics   { …, images_skipped: u64 }
```

- **Bảng hợp đồng trạng thái, nội dung và `content_revision` (nguồn duy nhất; ADR 0015 QĐ-13 tham chiếu bảng này):**

| Tình huống | Trạng thái | Nội dung khi vẽ | `content_revision` | Ghi chú |
|---|---|---|---|---|
| Lỗi CPU (QĐ-9 (A)): `InvalidSize`, `Budget` ở đặt trước, `InvalidHandle`, `DeviceLost`, `Device` (không có bộ vẽ) | không đổi | không đổi | **không đổi** | Texture, bảng và sổ giữ nguyên; không hàng đợi GPU |
| Thao tác được nhận (qua kiểm CPU, vào hàng đợi GPU) | `Pending` | **Theo thứ tự thực thi GPU**: khung nào được mã hoá **sau** thao tác thì thấy nội dung mới; **không cam kết giữ pixel cũ**, không cam kết trạng thái trung gian | **+1** ngay khi nhận | Vì thế khung kế có `a > 0` cho ảnh đang hiển thị (ADR 0015 QĐ-13); không dựa vào việc `Ready` mới tới |
| GPU xác nhận | `Ready` | nội dung đã xác nhận | **không đổi** (đã tăng lúc nhận) | Khung đã vẽ lúc `Pending` đã đúng nội dung theo thứ tự hàng đợi nên **không** cần vẽ lại chỉ vì `Ready`; chỉ phát sự kiện |
| GPU báo lỗi (OOM, validation, mất device; mất device chỉ áp cho texture còn thao tác chờ, QĐ-9) | `Failed(kind)` | texture **bị bỏ khi vẽ** (H4), đếm `images_skipped` | **+1** | Phát hỏng pixel (khung kế vẽ lại vùng ảnh về nền, kể cả khi `DisplayList` không đổi) và **yêu cầu một khung** nếu ảnh đang hiển thị (cửa sổ đứng yên không được giữ pixel của nội dung đã mất) |
| `destroy_texture` (mọi trạng thái) | handle chết | bỏ khi vẽ | **+1** | Như `Failed` về mặt damage (ADR 0015 QĐ-13) |
- Sự kiện chỉ phát khi texture đã **chuyển** sang `Ready` hoặc `Failed`, tối đa một sự kiện mỗi texture mỗi lượt phát (QĐ-5, sửa 4); thao tác thứ hai trong lúc `Pending` gộp (một sự kiện cho kết quả cuối). `Failed` sau cập nhật nghĩa là nội dung không còn bảo đảm: ứng dụng nên `destroy_texture` để trả slot.
- `update_texture` thay vùng kích thước bằng ảnh vào tại `origin` (pixel). Vùng phải nằm trọn trong texture (kiểm bằng `checked_add`). Không đổi kích thước texture; muốn đổi thì huỷ rồi tạo. Thành công thì tăng `content_revision` của texture; khung kế tiếp hiện nội dung mới dù display list và handle không đổi (QĐ-6, ADR 0015 QĐ-13). Thất bại thì texture và revision không đổi.
- `source` ngoài texture: kẹp vào texture khi vẽ và đếm `images_skipped` nếu vùng sau kẹp rỗng. Không lỗi khung (H4 cùng tinh thần).

### 4.2 Không có ở Beta (cộng thêm về sau)

- `update_texture_bytes(handle, origin, width, height, &[u8])`: tránh cấp `Vec` mỗi lần cập nhật (khung video). Bản Beta nhận `&DecodedImage` (Q4).
- `create_texture_with(desc, bytes)` cho định dạng khác (QĐ-3), mipmap (QĐ-4), lặp (repeat).
- `BufferHandle` (G5), đọc ngược texture (`Readback`).

### 4.3 Phác hình dạng render texture (sau Beta; chỉ để handle không phải đổi)

```rust
// Cùng TextureHandle. Usage nội bộ RENDER_ATTACHMENT | TEXTURE_BINDING.
pub fn create_render_texture(&mut self, width: u32, height: u32) -> Result<TextureHandle, Error>; // cùng hợp đồng Pending/Ready/Failed
/// Vẽ `list` (dp, nhân `scale`) vào texture trên nền `clear`. Có hiệu lực ở khung kế tiếp của bộ vẽ
/// (cửa sổ) hoặc ngay (offscreen). Texture dùng trong `Primitive::Image` như texture thường.
pub fn render_to_texture(&mut self, texture: TextureHandle, list: DisplayList, scale: f32, clear: Color)
    -> Result<(), Error>;
```

- Cài trên hạ tầng đích vẽ dùng chung của ADR 0015 QĐ-7 (một target bền thuộc sở hữu ứng dụng), **không** phải đường riêng.
- Lệnh `render_to_texture` ở cửa sổ là lệnh hoãn vào kế hoạch pass của khung kế tiếp, vì vẽ cần encoder của khung. Chốt khi có ADR hiệu ứng công khai (ENGINE-FX-PLAN của PM gọi là ADR 0018).
- `content_revision` tăng khi pass ghi texture vào kế hoạch pass của khung; kế hoạch bảo đảm pass ghi chạy trước mọi pass đọc texture đó trong cùng khung (ADR 0015 QĐ-7, QĐ-13).

---

## 5. Phá API và di chuyển

**Không phá biên dịch.** Mọi thứ là cộng thêm: kiểu mới, phương thức mới, biến thể mới của enum `#[non_exhaustive]`, trường mới của struct `#[non_exhaustive]`. Sửa 4 có đổi hành vi, xem mục 5 dưới đây.

**Đổi hành vi (ghi `docs/RELEASE_NOTES.md`):**
1. `Context` không còn "mọi lệnh có hiệu lực sau `event`" (`runtime/context.rs:16`): thao tác tài nguyên có hiệu lực ngay.
2. Hợp đồng headless "không cần adapter" chỉ còn đúng khi app không vẽ **và** không tạo tài nguyên.
3. `gpu_bytes_held` tăng theo texture và byte chờ trả. App đặt ngân sách sát có thể thấy primitive khác bị bỏ sớm hơn sau khi tạo texture lớn. Đây là K3 đúng như thiết kế.
4. Tài liệu `ImageHandle` (`graphics/image.rs:304-309`, `:341-344`) và `image.rs:60` sửa theo QĐ-1, QĐ-8.
5. (Sửa 4) Mất device trả `Error::DeviceLost`, không còn `Error::Device`. Mã bắt `Error::Device(_)` để nhận biết mất device, hoặc so chuỗi thông báo, vẫn biên dịch nhưng không còn khớp: phải thêm nhánh `Error::DeviceLost(_)`.

**Thủ tục:** như ADR 0017 mục 5: ghi chú phát hành, commit cuối chưa đổi để người dùng ghim, chạy `engine-compat` của macon-ui trước khi merge.

---

## 6. Bộ nhớ và hiệu năng

### 6.1 Bộ nhớ (số tính, không phải số đo VRAM driver cấp)

| Ảnh | GPU (`w×h×4`) | CPU tạm lúc tải (ảnh không đục) |
|---|---|---|
| 256² (icon) | 0,25 MiB | 0,25 MiB |
| 1024² | 4 MiB | 4 MiB |
| 1920×1080 | 7,91 MiB | 7,91 MiB |
| 4096² | 64 MiB | 64 MiB |
| 8192² (trần hiện tại) | 256 MiB | 256 MiB |

- Byte GPU tính vào `ResourceBudget` từ lúc tạo tới khi **trả xong** (gồm thời gian chờ trả).
- Bộ đệm CPU tạm chỉ sống trong lời gọi tạo/cập nhật và tính vào ngân sách CPU. Ảnh đục không cần bộ đệm này.
- Mỗi texture giữ thêm một bind group (vài trăm byte phía driver, không tính).

### 6.2 Hiệu năng — mục tiêu đo được (chưa đo)

| Chỉ số | Mục tiêu | Máy | WP |
|---|---|---|---|
| Tạo + tải ảnh 1024² không đục (gồm nhân alpha CPU) | ≤ 4 ms p95 | Ryzen 7 5700X + RTX 5060 (máy dev, có giám sát) | WP-T2 |
| Tạo + tải ảnh 1024² đục | ≤ 2 ms p95 | như trên | WP-T2 |
| Vẽ 1.000 ảnh 64², 8 texture khác nhau, 1080p | thời gian GPU ≤ 0,3 ms; số lượt vẽ ≤ số lần đổi texture liên tiếp | như trên | WP-IMG |
| 1.000 vòng tạo/huỷ | `gpu_bytes_held` trở về giá trị ban đầu sau khi bảo trì xong; 0 panic | lavapipe (CI) | WP-T2 |

- Mức cơ sở để so: khung offscreen UI hiện tại tốn 0,015–0,040 ms GPU trên RTX 5060 ở 100–200% (`docs/research/p2-perf.md:99-107`). Thời gian khung bị chi phối bởi CPU, driver và đọc về, không phải GPU.
- Lượt vẽ ảnh gộp theo texture: các `ImagePrimitive` liên tiếp cùng texture, cùng chế độ lấy mẫu, cùng scissor gộp thành một lượt (mở rộng quy tắc của `gpu/batch.rs:54-66`).

---

## 7. Kiểm chứng

Test GPU chạy adapter phần mềm (WARP cục bộ, lavapipe trên CI) với `MACON_REQUIRE_GPU=1`. Mỗi tệp test GPU mới thêm đúng một dòng vào `GPU_TESTS`.

| # | Test | Loại | WP |
|---|---|---|---|
| V1 | Bảng handle: khứ hồi, huỷ hai lần, ô tái dùng không làm sống lại handle cũ, handle bộ vẽ khác, index giả, ô hết generation bị loại (chuyển từ `graphics/image.rs:549-650`) | CPU | WP-T1 |
| V2 | Nhân alpha CPU: khứ hồi sRGB 8 bit ở `α = 255` bằng tuyệt đối; `α = 0` ⇒ RGB = 0; so công thức tham chiếu `f64` ≤ 1/255 | CPU | WP-T1 |
| V3 | Ngân sách đúng biên (bằng, cộng 1) cho GPU và CPU tạm; bảng không đổi khi bị từ chối | CPU | WP-T1 |
| V4 | Tải rồi đọc ngược **nội bộ** (`#[cfg(test)]`) khớp byte **chính xác** với giá trị đã nhân alpha | GPU lavapipe | WP-T2 |
| V5 | Handle chết/giả/khác bộ vẽ ⇒ `InvalidHandle`, 0 panic; cạnh 0 hoặc vượt giới hạn ⇒ `InvalidSize` | GPU lavapipe | WP-T2 |
| V6 | `device.destroy()` ⇒ thao tác và hàm đọc trả `Error::DeviceLost` (sửa 4; chữ cũ: `Error::Device`), `destroy_texture` trả `Ok`, 0 panic | GPU lavapipe | WP-T2 |
| V7 | Bốn test thứ tự ngân sách (a)–(d) của ADR 0014 5.3 | GPU lavapipe (headless) | WP-T3 |
| V8 | Headless: tạo texture ở sự kiện đầu, trước mọi khung ⇒ `Ok`; app không vẽ và không tạo tài nguyên vẫn chạy khi không có adapter (giữ test hiện có) | GPU lavapipe + CPU | WP-T3 |
| V9 | `Context` không có bộ vẽ ⇒ `Err(Device)` xác định | CPU | WP-T3 |
| V10 | Cửa sổ: ví dụ chạy tay tạo/huỷ texture và đọc `resource_stats` | Cửa sổ thật, người xem | WP-T3 |
| V11 | Golden **mới** ảnh: 1x/1,25x/1,5x/2x, ảnh có alpha, vùng nguồn, cả hai chế độ lấy mẫu, opacity; dung sai 3/255 trên WARP và lavapipe (cùng dung sai các golden hiện có, `docs/research/offscreen-golden.md`). Ca bắt buộc **atlas không rò**: atlas hai sprite sát nhau, màu tương phản (đỏ/xanh), không gutter; vẽ sprite đỏ bằng `Linear` ở 1,5x và 2x, vị trí lẻ pixel ⇒ không pixel nào của ảnh có kênh xanh vượt dung sai | GPU lavapipe | WP-IMG |
| V12 | Vẽ handle đã huỷ: `images_skipped` tăng đúng số primitive bị bỏ; khung `Ok`; pixel vị trí đó là nền (không mang tài nguyên khác) — ở cả offscreen, headless | GPU lavapipe | WP-IMG |
| V15 | **Trạng thái bất đồng bộ:** tạo hợp lệ ⇒ `Ok(handle)`, `Pending`, rồi đúng một sự kiện `Ready`; tiêm OOM/validation/mất device ⇒ đúng một `Failed(kind)` tương ứng, `images_skipped` tăng khi vẽ, `destroy_texture` vẫn `Ok` và trả slot; huỷ khi `Pending` không sự kiện thừa; hai `update` liên tiếp gộp một sự kiện; bản blocking ⇒ `Err` đúng ánh xạ QĐ-9 và **bằng** kết quả của bản bất đồng bộ cộng `flush_resources`; `content_revision` tăng khi nhận và tăng thêm khi `Failed` (ADR 0015 QĐ-13); lỗi CPU ⇒ `Err` ngay, không đổi bảng | GPU lavapipe + CPU | WP-T3 |
| V13 | Golden hiện có **không đổi** sau WP-T và WP-IMG | GPU lavapipe | WP-T2, WP-IMG |
| V16 | **Pending → Ready/Failed khi `DisplayList` không đổi** (cùng `TextureHandle`, cùng `Arc<DisplayList>`): (a) `update_texture` hợp lệ: khung ngay sau hiện **ảnh mới** bằng oracle, dù trạng thái lúc đó là `Pending` hay đã `Ready` (sửa 4: theo QĐ-5, `Ready` có thể tới trước khung; chữ cũ: "vẫn `Pending`"); khi `Ready` đến: **không** sinh khung và `content_revision` không đổi; (b) tiêm OOM/validation: `Failed`: `content_revision` +1, **một** khung được yêu cầu dù cửa sổ đứng yên, pixel vùng ảnh về nền, `images_skipped` đúng; (c) lỗi CPU (cạnh 0, handle giả, vượt ngân sách) ⇒ `Err`, texture/trạng thái/`content_revision` **giữ nguyên** từng trường, ảnh khung kế không đổi; (d) không có test nào đòi pixel cũ trong lúc `Pending` | GPU lavapipe + CPU | WP-T3, WP-IMG |
| V14 | **Cập nhật texture nhưng giữ nguyên `DisplayList`:** cùng `TextureHandle`, cùng `Arc<DisplayList>` giữa hai khung, chỉ gọi `update_texture` ⇒ khung sau hiện ảnh mới, bằng oracle vẽ toàn khung. Trên đường D (hôm nay) test khoá hành vi; khi E-D3 có `with_retained_target`, chạy lại với đường F và P ép bằng móc test và kiểm bộ chọn đường không chọn C (ADR 0015 T-revision). Như trên với `destroy_texture` (pixel về nền) | GPU lavapipe | WP-IMG; mở rộng ở E-D3 |

---

## 8. Rủi ro

- **R-1** Nhân alpha 8 bit mất chính xác ở alpha rất thấp; ảnh có gradient alpha mịn có thể có dải. Giảm: định dạng `Rgba16Float` cộng thêm về sau; test V2 ghi sai số thật.
- **R-2** Ứng dụng tạo texture lớn làm `render` offscreen trả `Budget` vì `đích + đọc về + held` vượt trần (`offscreen.rs:272-285`). Giảm: tài liệu; `ResourceStats::texture_bytes`.
- **R-3** Handle "sinh ra đã chết" khi device mất giữa lần kiểm health và lần tạo. Giảm: H4 bỏ khi vẽ; không panic.
- **R-4** Tạo texture lớn dưới khoá hoặc gate chặn luồng UI (ADR 0014 5.3 chỗ vướng 4). Chưa đo.
- **R-5** `Primitive::Image` thêm vào `gpu/draw.rs` trước MSAA: pipeline ảnh phải nhận `sample_count` làm tham số để WP-MSAA không viết lại.
- **R-6** Trần 8192 thấp hơn `DecodeLimits` mặc định: người dùng giải mã được mà không tải lên được. Giảm: `max_texture_dimension()`, thông điệp lỗi nêu cả hai số.

---

## 9. Quyết định cần chủ dự án

Cột "Ý kiến reviewer" chép khuyến nghị trả lời mà chủ dự án dán kèm review PR #92 (2026-12-13). Đó là ý kiến, **chưa** phải quyết định; chủ dự án quyết từng câu.

| # | Câu hỏi | Khuyến nghị của người soạn | Ý kiến reviewer (2026-12-13, chưa quyết) |
|---|---|---|---|
| Q1 | Quan hệ `TextureHandle`/`ImageHandle` | (c): một handle `TextureHandle`; `ImageHandle` giữ nguyên, không dùng trong API mới; số phận quyết sau Beta | Duyệt |
| Q2 | `GpuContext` công khai (ADR 0014 6.1 #7) | Tiếp tục hoãn sau Beta | Duyệt |
| Q3 | Định dạng Beta và cách lưu | Chỉ RGBA8 sRGB alpha thẳng, nhận `&DecodedImage`; lưu `Rgba8UnormSrgb` premultiplied, CPU nhân alpha lúc tải (QĐ-3 (b)) | Duyệt |
| Q4 | Cập nhật nhận `&DecodedImage` hay `&[u8]` | `&DecodedImage` ở Beta; biến thể slice cộng thêm khi có nhu cầu (video) | Duyệt |
| Q5 | Trần cạnh 8192 do giới hạn device mặc định | Giữ ở Beta; công khai `max_texture_dimension`; nâng là việc của G7 (ADR 0014 9.7) | Duyệt |
| Q6 | Đồng bộ hay hoãn cho `Context` | Đồng bộ (QĐ-5 (a)) | Duyệt có điều kiện benchmark độ trễ (latency) |
| Q7 | Vẽ handle chết ở offscreen | Bỏ + đếm, khung `Ok`, như cửa sổ và headless (QĐ-6, theo ADR 0014 H4) | Duyệt, bổ sung vô hiệu theo tài nguyên (resource invalidation) |
| Q8 | Headless tạo bộ vẽ lười ở lời gọi tài nguyên đầu; `max_texture_dimension()` không tạo lười | Đồng ý; sửa hợp đồng "không cần adapter" như QĐ-5 mục 1 | Như Q7 |
| Q9 | Vùng nguồn và opacity có ngay trong `ImagePrimitive` ở Beta (vùng nguồn kẹp nửa texel, QĐ-7) | Có (QĐ-7); bo góc ảnh quyết cùng E5.2 | Như Q7 |
| Q10 | `Error::Unsupported` | Chưa thêm ở Beta; xét khi có định dạng thứ hai | Như Q7 |
| Q11 | Trường mới `ResourceStats` (`textures`, `texture_bytes`, `pending_release_bytes`) và `Diagnostics::images_skipped` | Đồng ý; đáp G3-6 của ADR 0014 | Như Q7 |
| Q12 | WP-T thêm `Primitive::Image` hay để WP-IMG | WP-IMG (WP-T không đụng làn mã E5) | Như Q7 |
| Q13 | Không mipmap ở Beta (thu nhỏ > 2 lần răng cưa, có tài liệu) | Đồng ý | Như Q7 |
| Q14 | Duyệt ADR này **cùng** ADR 0015 (một gói) | Đồng ý: 0013 dựa vào bảng, sổ và vòng đời của 0015 | Như Q7 |
| Q15 | Chữ ký tạo/cập nhật texture: hợp đồng chung bất đồng bộ (`TextureHandle` + `Pending/Ready/Failed`) kèm API blocking riêng cho native (ADR 0018 QĐ-13) | **Chủ dự án đã đồng ý 2026-12-14**: hợp đồng chung bất đồng bộ + `*_blocking` chỉ native. Đã cập nhật QĐ-5, QĐ-9, 4.1, V15. Không cần triển khai Web ngay | Đã quyết |

"Như Q7" nghĩa là reviewer gộp Q7–Q14 vào một khuyến nghị: duyệt, bổ sung vô hiệu theo tài nguyên. Phần vô hiệu đã thêm ở QĐ-6, 4.1, 4.3, V14 và ADR 0015 QĐ-13.

**Điều kiện trước khi mở mã:** ADR 0013 và ADR 0015 được duyệt; G2 không cần xong để mở WP-T1, WP-T2, và merge WP-T3 (gồm đường cửa sổ) **không** chờ kết luận G2 (sửa 4, dưới đây). Phần `pending_release` của QĐ-6 phụ thuộc M-3 (G2.5). Thứ tự với R0-MEM (PR #97), R0-PROFILE (PR #96), G2.5 và G3: ADR 0015 mục 1.6.

**Bỏ điều kiện G2 cho WP-T3 (sửa 4; QĐ-UQ 2, WP-T3 Q1).** **Trái chữ cũ:** "merge WP-T3 (đường cửa sổ) cần kết luận G2 về gate (ADR 0014 4.7) và nơi đặt health".
- Lý do: G2 chưa bắt đầu, cần người ngồi máy, và không nằm trong điều kiện Beta. Khung cửa sổ hôm nay cũng không lấy `lock_gpu`, nên khoá riêng lời gọi texture không bảo vệ được gì.
- **Giới hạn phải ghi trong `docs/SDK.md` cùng PR mở texture cho cửa sổ:** chạy `OffscreenRenderer` ở luồng khác cùng lúc với cửa sổ là **chưa kiểm**.
- G2 khi làm phải đưa cả `ResourceService` vào gate, không chỉ khung vẽ.
- G2.5 là một gói của G2, nên WP-T3 cũng không chờ G2.5. Đây là cách người soạn đọc QĐ-UQ, vì ADR 0015 1.6 bước 5 còn xếp WP-T2/T3 sau G2.5 và chưa được sửa. Vòng đời byte của M-3 không đổi ở đây.

---

## Chưa kiểm chứng

- Nhân alpha hai lần ở blit viewport (1.3): suy từ mã, chưa có pixel. T-α của ADR 0015 kiểm.
- `Queue::write_texture` không cần căn 256 byte cho `bytes_per_row` và dữ liệu áp ở submit kế tiếp: đọc tài liệu wgpu, chưa chạy trên engine.
- Chi phí nhân alpha CPU 1 Mpx (mục tiêu 6.2): chưa đo.
- Kết luận "đồng bộ khả thi ở cả hai đường" lặp lại ADR 0014 5.3; chưa biên dịch thử trait `ResourceService`.
- Hành vi lọc song tuyến trên `Rgba8UnormSrgb` (giải mã trước khi lọc) là yêu cầu của đặc tả WebGPU; chưa kiểm trên WARP, lavapipe, RTX 5060.
- Không có người dùng `ImageHandle` ngoài hai repo: chỉ kiểm được trong hai repo.
- Kẹp nửa texel theo vùng nguồn đủ để không rò màu sprite bên cạnh trên WARP, lavapipe, RTX 5060 (độ chính xác nội suy của phần cứng): suy từ đặc tả lọc song tuyến, chưa chạy. V11 kiểm.

## Lịch sử

- 2026-12-13: Đề xuất. Soạn trên `main` `5aa0779`, thay bản nháp ngoài repo của PM (2026-12-12); hợp nhất với ADR 0014 (M-8, 9.4 H4) và ADR 0015.
- 2026-12-13 (sửa 1): theo review của chủ dự án trên PR #92 (review commit `ee79942`). Mốc đổi sang `main` `ca8b31a` và ADR 0017 đã chấp nhận; sửa số dòng bị trôi. P1-1: đổi nội dung mà giữ handle phải hiện ở khung sau (QĐ-6, 4.1, 4.3; cơ chế ở ADR 0015 QĐ-13); thêm V14. P2 (a): vùng nguồn kẹp nửa texel, không rò sprite bên cạnh (QĐ-7, V11). Bảng câu hỏi thêm cột ý kiến reviewer (chưa phải quyết định).
- 2026-12-22 (sửa 4): quyết theo ủy quyền của chủ dự án (QĐ-UQ, xem đầu văn bản). Trái chữ cũ: bỏ điều kiện G2 cho WP-T3 (mục 9); phân giải sau `App::event` hoặc ở đầu lần thử vẽ (QĐ-5); gộp một sự kiện mỗi texture mỗi lượt (QĐ-5, 4.1); `Error::DeviceLost` (K7, QĐ-9, mục 5, V6); hàm đọc trả `Err` sau khi mất device (QĐ-9). Bổ sung: giữ lỗi đã ghi khi mất device sau đó (QĐ-9). Các phần người soạn thêm ngoài QĐ-UQ được gắn nhãn tại chỗ (QĐ-5, QĐ-9). V16 (a) sửa theo thời điểm phân giải mới.
- 2026-12-14 (sửa 3): bảng hợp đồng trạng thái, nội dung và revision (Pending không cam kết pixel cũ), V16.
- 2026-12-14 (sửa 2): Q15 đã được chủ dự án đồng ý (hợp đồng chung bất đồng bộ + API blocking riêng cho native). Đổi QĐ-5 (kiểm CPU đồng bộ, kết quả GPU bất đồng bộ), QĐ-9 (lỗi loại A/B), 4.1 (`TextureStatus`, `TextureFailure`, `texture_status`, `flush_resources`, `*_blocking`, sự kiện), thêm V15. Các Q còn lại của ADR này **chưa** được duyệt.
- 2026-12-23 (sửa 5, **chấp nhận**): giai đoạn trong và sau khi engine tự tạo lại GPU (K4, K7, QĐ-6, QĐ-9; ADR 0014 9.13). `GpuRestored` là tín hiệu nạp lại; handle cũ ⇒ `InvalidHandle`. Không đổi quyết định "không giữ bản CPU". Chưa có mã.
- 2026-12-24 (sửa 6, **đề xuất, chờ chủ dự án duyệt**): QĐ-5 thêm một gạch về `InputScript::with_texture_failure` (giả lập lỗi texture ở headless, macon-ui#110). Không đổi quyết định nào khác. Truy vết: `changes/ISSUE-UI-110.md` (nhánh `test/texture-upload-fault`).
