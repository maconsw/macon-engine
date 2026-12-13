# ADR 0017 — Retained UI và Incremental Rendering

- **Trạng thái:** Đề xuất (chờ duyệt)
- **Ngày:** 2026-12-13
- **Phạm vi:**
  - Hợp đồng retained ở macon-ui: kiểu `Invalidation`, phân loại thuộc tính, quy tắc lan truyền, định danh, quan hệ với mô hình Elm và memoization (mục 3, nhóm A). Phần này phải chốt **trước** khi các WP widget (U6, U7, U-CANVAS, U-LIST…) vào `main`.
  - Ranh giới UI ⇄ engine cho damage rendering, render target bền vững, chữ, viewport, blending (nhóm B); ngân sách bộ nhớ dùng chung (nhóm C); profiler (nhóm D); chiến lược kiểm chứng (nhóm E); thứ tự (nhóm F).
  - Bản đồ gói việc R0-*, U-R*, U-L*, U-P*, E-P*, E-D*, E-C* (mục 7).
  - **Không** có chữ ký nào được freeze. Chữ ký ở mục 4 là **đề xuất**; thứ đã có trong mã ghi "đã có".
  - Không có số liệu hiệu năng nào trong ADR này là số đã đo, trừ khi trích nguồn. Chỗ cần số ghi "chưa đo".
- **Mốc mã đã đọc** (số dòng có thể trôi):
  - Engine: `main` tại `3aee827`. Đường dẫn không ghi gốc nằm trong `crates/macon-engine/src/`. Đường dẫn có gốc (`Cargo.toml`, `docs/…`, `tools/…`, `.github/…`) tính từ gốc repo.
  - macon-ui, đường dẫn tính từ `crates/macon-ui/src/`, ghi kèm nhánh:
    - **ui@main** = `origin/main` `f0bc57f` (đã có U3);
    - **ui@U4** = `feat/u4-paint` `3ef75c4` (`StyleProps`, paint);
    - **ui@U5** = `feat/u5-uiapp` `4266b63` (PR #17, `UiApp`);
    - **ui@U6** = `feat/u6-events` `2e3652c`. Nhánh này chỉ có ở worktree cục bộ, chưa thấy trên `origin`. Nó dựng trên một bản U5 cũ hơn `4266b63`.
  - PR #87 (E-PERF-TXT, **chưa merge**): nhánh `perf/e-perf-txt-layout-cache` `c93e743`, ghi **#87** `tệp:dòng`.
  - Crate ngoài đọc từ registry cục bộ, ghi **[crate phiên bản] `tệp:dòng`**. Chưa chạy thử.
- **Nguồn:**
  - **[kế hoạch]**: roadmap "Macon: Retained UI và Incremental Rendering" của PM, nằm ngoài repo. Đây là nguồn sự thật cho mục tiêu, phase, profile bộ nhớ và các chỉnh của PM (mục 9 của tài liệu đó).
  - **[WPS-UI]**: kế hoạch gói việc macon-ui/terminal của PM, nằm ngoài repo. Đây là nguồn cho phạm vi U7, U-CANVAS, U-LIST và bảng va chạm tệp.
- Người viết không chạy cargo, GPU hay test nào. Mọi khẳng định hành vi là đọc mã. Điều chưa kiểm chứng ghi ở mục "Chưa kiểm chứng".

---

## 1. Bối cảnh — hiện trạng (đã đọc mã)

### 1.1 Vòng lặp cửa sổ và hợp đồng `draw`

- Vòng lặp theo sự kiện: `ControlFlow::Wait` (`platform/mod.rs:37`). Có hẹn giờ thì đổi sang `WaitUntil` (`platform/mod.rs:214-216`). Khi rảnh, engine không tự vẽ.
- `Context::draw(list)` chỉ ghi lệnh vào `Commands` (`runtime/context.rs:114-116`). Hợp đồng ghi ở `runtime/context.rs:110-113`:
  - chỉ present trong `RedrawRequested`;
  - lần gọi cuối thắng;
  - không gọi `draw`/`clear` thì giữ khung trước;
  - gọi ở sự kiện khác thì tự hẹn một `RedrawRequested`.
- `settle()` (`runtime/loop_state.rs:84-92`) cài hợp đồng này. Có lệnh vẽ ngoài `RedrawRequested` thì đặt `commands.redraw = true` và trả `false`. Trong `RedrawRequested` thì trả về "có lệnh vẽ hay không".
- `Runner::dispatch` (`platform/mod.rs:111-178`) gọi `settle` (`:127`), rồi `renderer.render(clear, list, text, scale, physical)` (`:144-156`). Mỗi khung có vẽ đều truyền **toàn bộ** `DisplayList` (`:147`).
- Đổi cỡ: `renderer.resize` rồi phát `Resized` (`platform/mod.rs:258-264`). Đổi DPI phát `Resized` với `scale_factor` mới (`:265-275`). Cửa sổ bị che: `set_occluded` (`:279-283`).
- Headless dùng cùng `settle` (`headless.rs:333`) và vẽ bằng `OffscreenRenderer::render` (`headless.rs:347-353`).

### 1.2 Bộ vẽ

- **Vẽ thẳng vào swapchain:**
  - `get_current_texture` (`gpu/surface.rs:226-238`) → `Gpu::draw` lên view của texture đó (`gpu/surface.rs:240-246`) → `queue.present` (`gpu/surface.rs:185`).
  - Render pass dùng `LoadOp::Clear` mỗi lần (`gpu/draw.rs:104-117`, dòng `:111`).
  - Chưa có render target bền vững.
- **Cấu hình bề mặt:**
  - `usage: RENDER_ATTACHMENT` (`gpu/surface.rs:67`), `PresentMode::Fifo` (`:71`), `desired_maximum_frame_latency: 2` (`:72`).
  - Định dạng: ưu tiên định dạng có hậu tố sRGB (`gpu/surface.rs:59-65`).
  - wgpu chỉ bảo đảm `RENDER_ATTACHMENT` trong `SurfaceCapabilities::usages` ([wgpu-types 31.0.1] `src/surface.rs:564-567`). `COPY_DST` trên swapchain vì vậy **không** được bảo đảm.
- **Blending:**
  - Màu đổi sRGB → tuyến tính trên CPU (`gpu/instance.rs:8-20`). Shader nhận màu tuyến tính (`gpu/rect.wgsl:5-6`, `gpu/text.wgsl:6`).
  - Pipeline dùng `BlendState::ALPHA_BLENDING` (`gpu/pipeline.rs:42,121`). Đích là định dạng sRGB nên trộn diễn ra trong không gian tuyến tính (ghi chú ở `gpu/text_color.wgsl:2-3`).
  - Offscreen dùng `Rgba8UnormSrgb` (`offscreen.rs:16`) và tạo **texture đích mới mỗi lần** `render` (`offscreen.rs:291`).
- **Gộp lượt vẽ:** lệnh liên tiếp cùng loại và cùng scissor gộp thành một lượt (`gpu/batch.rs:1-2,20-28`). Clip là scissor hình chữ nhật (`gpu/clip.rs:1`, `gpu/draw.rs:120-122`).
- **Viewport:**
  - Nội dung viewport được vẽ **lại mỗi khung** vào một texture lấy từ pool (`gpu/draw.rs:208-253`).
  - Pool tái dùng texture **theo kích thước**, không theo danh tính (`gpu/viewport.rs:49-57`). Cuối khung, texture không dùng bị giải phóng (`gpu/viewport.rs:153-161`).
  - Viewport lồng trong viewport bị bỏ qua (`display_list.rs:10-11`; `gpu/draw.rs:209-211`). Lần bỏ này **không** tăng bộ đếm nào, dù `display_list.rs:13-14` nói "không có primitive nào bị bỏ im lặng".
- **Atlas glyph:** atlas R8 2048² (`gpu/text_render.rs:16-18`). Atlas đầy giữa khung thì khung sau xoá atlas và báo `NeedsRetry` (`gpu/draw.rs:52-55`; `runtime/frame.rs:7-15`).
- **Display list:**
  - `DisplayList` derive `Clone, PartialEq` (`display_list.rs:308-311`).
  - `Primitive` là `#[non_exhaustive]` với `Rect`, `Text`, `Viewport`, `Clip` (`display_list.rs:291-299`).
  - Không có id lệnh, không có khái niệm nhóm theo subtree.

### 1.3 Đo đạc và kế toán hiện có

- **`GpuTimer`** (`gpu/timer.rs`):
  - Ghi rõ "chỉ để benchmark, mặc định tắt" (`:1-3`). Dùng **một** query set 2 timestamp.
  - `collect` chờ GPU **đồng bộ** bằng `PollType::wait_indefinitely()` sau mỗi submit (`gpu/timer.rs:67-94`, dòng `:78`).
  - Chỉ tạo được khi device có `TIMESTAMP_QUERY` (`gpu/timer.rs:18-21`):
    - offscreen xin feature này nếu adapter có (`offscreen.rs:166-171`);
    - đường cửa sổ tạo device với `Default::default()` (`gpu/surface.rs:53`), nên timer ở cửa sổ luôn là `None`.
  - API công khai chỉ có ở offscreen: `set_gpu_timing`, `take_gpu_time_ns` (`offscreen.rs:186-199`).
- **`ResourceStats`/`Diagnostics`/`ResourceBudget`:**
  - Đều `#[non_exhaustive]` (`resource.rs:38-45,95-113,125-141`). Ngân sách là **ước tính** cho tài nguyên của một bộ vẽ, không phải RAM/VRAM tiến trình (`resource.rs:19-28`).
  - Cửa sổ đọc qua `Context::resource_stats()`, là ảnh chụp đầu sự kiện (`runtime/context.rs:91-96`). Ngân sách đặt bằng `Context::set_budget` (`runtime/context.rs:98-103`).
  - Ở cửa sổ, byte surface được ước tính `w × h × bpp × (latency + 1)` (`gpu/surface.rs:120-126`).
- **`TextStats`:**
  - Có `shapes` (số lần shaping thật) (`text/report.rs:19-33`). Đọc bằng `TextSystem::stats` (`text/report.rs:53`).
  - Struct này **không** `#[non_exhaustive]`. ADR 0016 Q9 đã duyệt đưa nó vào G0 ở PR-T3c.
- **`ResourceSnapshot`** mà [kế hoạch] nhắc **không có** trong mã (đã `git grep`). Chỉ có test `tests/resource_snapshot.rs`. Kiểu thật là `ResourceStats`.
- **Ví dụ đo sẵn có:** `examples/benchmark.rs` đo CPU/bộ nhớ, và chỉ đo được trên Windows (`:1-3`). `examples/tail_spikes.rs` đo đột biến đuôi. `examples/frames.rs` đếm khung thật.

### 1.4 Cache bố cục chữ

- **Trên `main`:** 64 mục, tìm tuyến tính (`text/cache.rs:6`).
- **PR #87:**
  - 2048 mục và trần **ước lượng** 32 MiB (#87 `text/cache.rs:9,15`).
  - Công thức: `6 KiB + 192 B × độ dài chuỗi + span` (#87 `text/cache.rs:17-36`).
  - Rustdoc tự ghi:
    - không đếm glyph đã dàn (`placed`, dựng lười) và điểm dừng caret (`stops`);
    - thực tế cao hơn ước lượng khoảng 1,2–1,8 lần ở chuỗi dài;
    - "32 MiB tương ứng khoảng 55-60 MiB thật".
  - Mô tả PR có hệ số đo trên **một** máy, với **một** font.

### 1.5 macon-ui

- **`Element<Msg>`:**
  - Derive `Debug, Clone, PartialEq`, với các trường `key`, `kind`, `children`, `layout`, `interaction` (ui@U6 `components.rs:197-204`). ui@U4 thêm `style: StyleProps` (ui@U4 `components.rs:157-162`).
  - `ElementKind` là enum đóng (`#[non_exhaustive]`). Lý do được ghi: `match` đầy đủ làm thiếu cài đặt thành lỗi biên dịch (ui@U6 `components.rs:16-48`).
- **`StyleProps`** (ui@U4 `components.rs:79-101`): `text` (TextRole), `color`, `surface`, `border`, `radius`, `tone`, `wrap`, `disabled`. Struct derive `PartialEq` và `#[non_exhaustive]`.
- **`LayoutProps`** (ui@main `layouts.rs:225-244`): width, height, min, max, padding, gap, align, justify.
- **`InteractionProps`** (ui@U6 `components.rs:180-191`): focusable, key_capture, cursor.
- **`WidgetId`:**
  - Là đường dẫn `Vec<Segment>` (ui@main `id.rs:52-53`).
  - Quy tắc định danh và reconcile 1–6 ghi ở ui@U6 `runtime.rs:3-15`: khóa theo cha, vị trí trong anh em không khóa, đổi loại thì reset cả cây con, trùng khóa là lỗi có kiểu.
  - Chi phí tăng theo bình phương độ sâu (ui@main `runtime.rs:62`).
- **`Callback`:** so sánh **địa chỉ** (`Arc::ptr_eq`). `view()` dựng closure mới mỗi lần nên cây luôn "khác" (ui@main `callback.rs:10-12,35-37`).
- **`Ui`:** `view(&self) -> Element` là hàm thuần của trạng thái (ui@U6 `runtime.rs:164-212`). `reconcile` duyệt cả cây và trả `ReconcileReport` (ui@U6 `runtime.rs:262-325`).
- **Ràng buộc của chủ dự án:** "CHƯA áp dụng tối ưu 'bỏ qua `draw` nếu `DisplayList` giống khung trước' ở Beta" (ui@main `runtime.rs:17-18`; nhắc lại ở ui@U5 `app.rs:11-12`).
- **Đường ống `UiApp`** (ui@U5 `app.rs:9-13`, cài ở `:480-531`):
  - `RedrawRequested` có `dirty` thì chạy `rebuild` = `view → reconcile → layout`, **toàn cây**. `reconcile` chạy trên `self.runtime.clone()` để rebuild có tính giao dịch (ui@U5 `app.rs:509-522`, dòng clone `:513`; ui@U6 `app.rs:681-700`, `:685`).
  - Sau đó **luôn** chạy `paint` toàn cây và **luôn** gọi `host.draw` (ui@U5 `app.rs:480-490`).
  - Mọi sự kiện chuyển cho app đều đặt `dirty = true` (ui@U6 `app.rs:611-613`).
- **U6 tách "dựng lại" khỏi "vẽ lại":**
  - Hover/pressed đổi thì chỉ `request_redraw`, không đặt `dirty` (ui@U6 `dispatch.rs:500,518-522`).
  - `PointerMoved` bị tiêu thụ, không tới app (ui@U6 `dispatch.rs:524-529`).
  - Khung đó bỏ qua `rebuild`, nhưng vẫn paint toàn cây (ui@U6 `app.rs:652-662`). Đây là mầm của bit `PAINT` ở QĐ-1.
- **Layout** (ui@main `layouts.rs:818-…`, ui@U4 `layouts.rs:836-…`):
  - 4 lượt toàn cây (ui@U4 `layouts.rs:888,987`).
  - Toạ độ `LayoutNode.rect` là **dp tuyệt đối** (ui@U4 `layouts.rs:261`). `LayoutTree` derive `PartialEq` (ui@main `layouts.rs:308`).
  - Tham số `runtime` chưa dùng: `let _ = runtime; // scroll_offset do U7 dùng` (ui@U4 `layouts.rs:842`).
  - Kiểu chữ đo theo `StyleProps::text`, xuống dòng theo `StyleProps::wrap` (ui@U4 `layouts.rs:877-880`).
- **Paint** (ui@U4 `paint.rs`):
  - Duyệt trước toàn cây (`:99-180`).
  - Vòng focus vẽ **sau cùng**, ngoài thứ tự cây (`:160-176`).
  - Clip phẳng: các lệnh liên tiếp cùng vùng gộp thành **một** `ClipGroup` cấp trên cùng, có thể **vượt ranh giới anh em** (`paint.rs:8-12,317,403`).
  - Màu chữ mặc định lấy theo nền của **tổ tiên gần nhất có vẽ nền** (`paint.rs:14-16,158,368`). Đây là một phụ thuộc paint xuyên node.
- **`UiHost`** là trait công khai (ui@U5 `app.rs:40`). Thêm phương thức bắt buộc sẽ phá mọi bản cài bên ngoài.
- macon-ui ghim engine `1f6d193` (ui@main `Cargo.toml:13`).

### 1.6 wgpu 31.0.1

- **`Queue::present_with_damage(texture, &[Rect<u32>])`** ([wgpu 31.0.1] `src/api/queue.rs:387-401`):
  - Rustdoc ghi "the texture must still contain the whole frame, since the compositor may use any part of it".
  - Damage chỉ là **gợi ý**:
    - Vulkan dùng nó khi có incremental present ([wgpu-hal 31.0.1] `src/vulkan/swapchain/native.rs:664-665`);
    - EGL dùng `swap_buffers_with_damage` ([wgpu-hal 31.0.1] `src/gles/egl.rs:448-462`);
    - DX12 và Metal bỏ qua ([wgpu-hal 31.0.1] `src/dx12/mod.rs:1481`, `src/metal/mod.rs:853`).
- Hệ quả: swapchain **không** giữ nội dung khung trước theo hợp đồng nào. Phải vẽ đủ cả khung vào texture swapchain mỗi lần present. Điều này khớp yêu cầu của [kế hoạch] Phase 4.

### 1.7 Ràng buộc chính sách

- `unsafe_code = "forbid"` cấp workspace (`Cargo.toml:15`). Engine cũng áp lint workspace (`crates/macon-engine/Cargo.toml:11-12`). Hệ quả: không tự viết `GlobalAlloc` đếm byte được, vì trait đó đòi `unsafe impl`.
- **Luật lớp** (`tools/check_boundaries.py:338-349`):
  - `runtime` không import `platform`, `headless`, `gpu`, `offscreen`;
  - kiểu `wgpu`/`winit` không lộ ở API công khai.
  - Module dữ liệu thuần mới (như `resource.rs`, `resource.rs:1-2`) đặt được ở chỗ cả `runtime` lẫn `gpu` đều import.
- Thay đổi phá đi theo chuỗi G0 (ADR 0014 mục 7.4): thêm mới → chuyển người gọi → phá → bump `rev` ở macon-ui.
- `PlatformEvent`, `Primitive` là `#[non_exhaustive]`. `WindowConfig`, `OffscreenConfig`, `HeadlessConfig`, `ResourceStats`, `Diagnostics` là `#[non_exhaustive]` và dựng bằng `new`/`with_*` (CLAUDE.md mục 3).
- Mỗi test GPU tích hợp mới phải thêm đúng một dòng vào `GPU_TESTS` (`.github/workflows/ci.yml:60`). Không chạy nhiều tiến trình GPU cùng lúc (`docs/research/gpu-concurrency.md`).

---

## 2. Nhu cầu, nguyên tắc, phi mục tiêu

Nguyên tắc chia việc ([kế hoạch] mục 1): **macon-ui quyết định CÁI GÌ thay đổi, macon-engine quyết định VẼ LẠI NHƯ THẾ NÀO.**

| # | Nhu cầu | Hiện trạng | QĐ |
|---|---|---|---|
| N1 | Widget không đổi giữ id, state và kết quả tính (layout, paint) | Giữ id/state (1.5), nhưng layout và paint luôn tính lại toàn cây | QĐ-1..QĐ-6 |
| N2 | Widget mới (U7, U-CANVAS, U-LIST…) không phải làm lại khi có cache | Chưa có hợp đồng | QĐ-2, QĐ-6 |
| N3 | Engine biết vùng nào đổi để vẽ ít hơn, kể cả với một canvas 12.000 ô | Mỗi khung vẽ lại toàn bộ (1.2) | QĐ-7, QĐ-8 |
| N4 | Không dựa vào swapchain giữ khung trước | Đang `LoadOp::Clear` mỗi khung (1.2, 1.6) | QĐ-9 |
| N5 | Một nơi kế toán cache CPU/GPU, có profile, giảm khi ẩn cửa sổ | Mỗi cache tự đặt hằng (1.3, 1.4) | QĐ-12, QĐ-13 |
| N6 | Số đo từng pha, dùng được trên cửa sổ thật và offscreen | Timer chỉ có ở offscreen và chặn đồng bộ (1.3) | QĐ-14, QĐ-15 |
| N7 | Bằng chứng incremental == full, cổng CI không phụ thuộc máy | Chưa có | QĐ-16 |

**Phi mục tiêu:**
- Shared Graphics Service xuyên process ([kế hoạch] mục 8).
- Texture riêng cho mỗi widget ([kế hoạch] Phase 3, 5).
- Compositor và hoạt ảnh trước Beta ([kế hoạch] mục 9.5).
- Virtualization danh sách: việc riêng của widget, incremental không thay được ([kế hoạch] Phase 7).
- Tách crate ([kế hoạch] mục 5).

---

## 3. Quyết định

Mỗi QĐ ghi: các phương án, so sánh, phương án **khuyến nghị**, chi phí di chuyển.
- **"Phá"**: mã hợp lệ ngoài crate có thể không biên dịch nữa.
- **"Đổi hành vi"**: vẫn biên dịch nhưng kết quả khác.

### Bảng tóm tắt

| QĐ | Chủ đề | Khuyến nghị | Phá API? | Đổi hành vi? | Chốt trước U6/U7? | WP |
|---|---|---|---|---|---|---|
| QĐ-1 | Kiểu `Invalidation` | Newtype bitset `u8`: `PAINT`, `COMPOSITE`, `LAYOUT`, `STRUCTURE` | Không (mới) | Không | **Có** | U-R2a |
| QĐ-2 | Thuộc tính → bit | Bảng phân loại; `classify` với `match` đầy đủ; canvas khai `paint_key` | Không | Không | **Có** | U-R2a |
| QĐ-3 | Lan truyền | Lên có cắt sớm theo kích thước; xuống theo ràng buộc; phụ thuộc khai báo (nền, focus, clip, font, theme) | Không | Không | **Có** (quy tắc) | U-R3, U-L3 |
| QĐ-4 | Định danh | Giữ `WidgetId` và quy tắc 1–6; `NodeId` nội bộ; `SegmentKey` từ `WidgetId` | Không | Không | **Có** | U-R1 |
| QĐ-5 | Elm và memoization | Giữ `Ui::view(&self)`; diff sau `view` trước; `Element::lazy` cộng thêm, chỉ khi số đo đòi | Không | Không | Phần "không đổi `Ui`" | U-R2, U-R4 |
| QĐ-6 | Chốt trước / làm sau | Bảng mục 3.A.6 | — | — | — | — |
| QĐ-7 | Dữ liệu UI → engine | Vẫn gửi cả `DisplayList`; thêm `Primitive::Segment { key, Arc<DisplayList> }` | Không (cộng thêm) | **Có** với mã duyệt `DisplayList` | Không | E-D1 |
| QĐ-8 | Tính damage | Engine diff theo segment; biên từ quad đã phát; cũ ∪ mới; rơi về toàn khung | Không | Không | Không | E-D1, E-D2 |
| QĐ-9 | Target bền vững | Texture `R` cùng định dạng; vẽ một phần lên `R`; chép đủ khung sang swapchain; `present_with_damage` làm gợi ý | Không | **Có** (VRAM, opt-in) | Không | E-D3, E-D5 |
| QĐ-10 | Chữ, viewport, blending | Trộn tuyến tính giữ nguyên; viewport là khối nguyên; atlas reset thì vẽ toàn khung | Không | Nhỏ (đếm viewport lồng) | Không | E-D1, E-D3 |
| QĐ-11 | Hợp đồng `draw`/present | Giữ nguyên; damage rỗng vẫn present **— chủ dự án quyết** | Không | Không | Không | E-D3 |
| QĐ-12 | Dịch vụ kế toán bộ nhớ | `MemoryLedger` ở engine; đăng ký, báo, nhận hạn mức; 3 profile, 3 loại byte | Không | Không | Không | R0-MEM |
| QĐ-13 | Cache chữ (#87) | Giữ 32 MiB tới khi có kế toán thật và số đo | Không | Không | Không | R0-MEM |
| QĐ-14 | Profiler | `FrameStats` (engine) + `UiFrameStats` (UI), nối bằng số khung; bộ đếm luôn bật, thời gian theo mức | Không | Không | Không | R0-PROFILE, R0-BENCH |
| QĐ-15 | Timer GPU | Vòng query không chặn ở cửa sổ; offscreen giữ chế độ đồng bộ | Không | Không | Không | R0-PROFILE |
| QĐ-16 | Kiểm chứng | Oracle "đường toàn bộ"; fuzz có seed; cổng CI chỉ dùng bộ đếm tất định | — | — | — | mọi WP |
| QĐ-17 | Thứ tự | Phase 0 → hợp đồng → quyết theo số đo giữa UI (Phase 1-3) và engine (Phase 4); Phase 5 sau Beta | — | — | — | — |

---

### A. Hợp đồng retained ở macon-ui

#### QĐ-1 — Kiểu `Invalidation`

Ý nghĩa: tập việc phải **tính lại** cho một node. Các bit kết hợp với nhau. Bit **không** tự suy ra bit khác; hệ quả do quy tắc lan truyền ở QĐ-3 quyết. Ví dụ: `LAYOUT` trên một node chỉ sinh `PAINT` khi hình học của node đó đổi thật.

| Bit | Nghĩa | Ai sinh |
|---|---|---|
| `PAINT` | Phát lại lệnh vẽ của **chính** node | Thuộc tính vẽ, state hover/press/focus, hình học đổi sau layout |
| `COMPOSITE` | Chỉ biến đổi hoặc độ mờ của lớp; không layout, không paint lại nội dung | **Chưa có nguồn sinh.** Giữ chỗ cho E-C4; bit có sẵn để thêm sau không phá |
| `LAYOUT` | Đo lại và đặt lại node | Thuộc tính layout, nội dung chữ, kiểu chữ |
| `STRUCTURE` | Danh sách con đổi (thêm, bớt, đổi thứ tự) hoặc đổi loại | Reconcile |

**Các phương án:**
- **(A) Newtype `Invalidation(u8)`** có hằng `const`, `union`/`contains`/`intersects`/`is_empty` dạng `const fn`, `BitOr`/`BitOrAssign` — **khuyến nghị**.
  - Không cần phụ thuộc mới; là `Copy`.
  - Mỗi node giữ hai giá trị: `own` (của chính nó) và `subtree` (hợp của con cháu). Nhờ đó pha sau chỉ đi vào nhánh bẩn, O(số node bẩn × độ sâu).
- (B) `enum` có thứ tự (`None < Paint < Layout < Structure`). Loại vì không biểu diễn được `COMPOSITE | PAINT` mà không kéo theo `LAYOUT`; [kế hoạch] Phase 1 cũng yêu cầu bitset.
- (C) Crate `bitflags`. Loại vì cần sửa `Cargo.toml`/`Cargo.lock` của macon-ui trong khi lợi ích nhỏ. Có thể chuyển sau mà không phá, nếu API chỉ lộ hằng và phương thức.
- (D) Struct nhiều `bool` có `#[non_exhaustive]`. Loại vì dài dòng và không có phép tập hợp.

**Công khai hay nội bộ:** công khai, gắn nhãn "Experimental:". Lý do: thống kê (`UiFrameStats`), test của app và canvas cần đọc. Nơi **sinh** bit vẫn là nội bộ (`pub(crate)`).

**Chi phí di chuyển:** 0. Kiểu mới, tệp mới `invalidation.rs`.

#### QĐ-2 — Phân loại thuộc tính → bit

**Cơ chế:**
- Hàm `pub(crate) fn classify<Msg>(old: &Element<Msg>, new: &Element<Msg>) -> Invalidation` so **nông**: chỉ thuộc tính của chính node, không đệ quy vào con.
- Một `match` **đầy đủ** trên `ElementKind`, không có nhánh `_`. Trong crate, `#[non_exhaustive]` không có tác dụng, nên WP thêm biến thể mà không phân loại thì **không biên dịch được**. Đây là cách ép hợp đồng cho U7, U-CANVAS, U-LIST… mà không phải dựa vào review.
- `StyleProps`, `LayoutProps`, `InteractionProps` được so **từng trường bằng destructuring đầy đủ** (`let StyleProps { text, color, … } = …`). Vì vậy thêm trường mới cũng bắt buộc phải phân loại.

**Bảng (đề xuất, là hợp đồng):**

| Thay đổi | Bit trên node | Ghi chú |
|---|---|---|
| `tag` khác ở cùng id | `STRUCTURE` (node và cả cây con bị reset) | Khớp quy tắc 5 (ui@U6 `runtime.rs:12-13`) |
| `key` khác | — | Là id khác: một node bị xoá, một node được thêm |
| Con thêm, bớt hoặc đổi thứ tự | `STRUCTURE` trên **cha** | Con mới mang `LAYOUT \| PAINT` |
| Bất kỳ trường `LayoutProps` | `LAYOUT` | |
| `Label.text`, `Button.label` | `LAYOUT \| PAINT` | Có cắt sớm (QĐ-3): cỡ không đổi thì cha không bị kéo theo |
| `Button.on_press`: `Some` ↔ `None` | `PAINT` | Đổi vẻ "vô hiệu" (ui@U6 `components.rs:398-402`) |
| `Button.on_press`: giá trị `Msg` khác | `NONE` cho layout/paint | Chỉ mục input dựng lại mỗi lần cây được thay (ui@U6 `app.rs:690`) nên không cần bit riêng |
| `StyleProps.text`, `StyleProps.wrap` | `LAYOUT \| PAINT` | Layout đo bằng hai trường này (ui@U4 `layouts.rs:877-878`) |
| `StyleProps.color`, `border`, `radius`, `tone`, `disabled` | `PAINT` | Layout hiện không đọc các trường này. Trường nào sau này ảnh hưởng layout thì phải đổi bảng trong cùng PR |
| `StyleProps.surface` | `PAINT` trên node **và** con cháu thừa hưởng nền | Phụ thuộc màu chữ theo nền (ui@U4 `paint.rs:368`); xem QĐ-3 |
| `InteractionProps.*` | `NONE` | Focus bị mất do `focusable` đổi sẽ sinh bit qua đổi state |
| `WidgetState.hovered`, `pressed` | `PAINT` | Đã chỉ là vẽ lại ở U6 (1.5) |
| `WidgetState.focused`, focus của cửa sổ | `PAINT` cho node và **segment vòng focus** | Vòng focus vẽ sau cùng (ui@U4 `paint.rs:160-176`) |
| `WidgetState.scroll_offset` (U7) | `LAYOUT` (chỉ vị trí) cho con của ScrollView | Không đo lại; dời toạ độ. Sau Beta có thể thành `COMPOSITE` (E-C4) |
| Theme | `LAYOUT \| PAINT` toàn cây | `Ui::theme` được hỏi mỗi lần dựng lại |
| Viewport hoặc `scale_factor` | `LAYOUT` toàn cây | Ràng buộc gốc và phép snap đổi |
| Font hoặc generic đổi (ADR 0016 QĐ-2) | `LAYOUT \| PAINT` toàn cây | Cần bộ đếm thế hệ chữ từ engine (QĐ-3, mục 4) |
| Canvas (U-CANVAS): painter là `Callback` | So bằng **`paint_key: u64`** do app cấp; khác thì `PAINT`. Đổi rect cũng `PAINT` | `Callback` so địa chỉ (1.5) nên không dùng `PartialEq` để biết "không đổi" được |

**Các phương án:**
- **(A) `classify` nông, viết tay, `match` đầy đủ** — khuyến nghị.
- (B) So bằng `PartialEq` của cả node: bằng thì `NONE`, khác thì `LAYOUT | PAINT`. Rẻ để viết nhưng mất phân biệt layout/paint. Hover trong cây lớn sẽ đo lại. Ngoài ra `PartialEq` derive của `Element` đệ quy vào con (1.5), nên so nông bằng nó là O(cây con).
- (C) Thuộc tính tự khai bit qua attribute hoặc macro. Loại: cần proc-macro crate, không xứng với tập widget đóng.

**Chi phí di chuyển:** 0 với app. Mỗi WP widget thêm một nhánh `classify` và một dòng test.

#### QĐ-3 — Quy tắc lan truyền

1. **Lên (cắt sớm):** node có `LAYOUT` được đo lại. Nếu kích thước tự nhiên (`measured`) và kích thước cuối dưới **cùng** ràng buộc không đổi, cha **không** bị đánh dấu. Ngược lại cha nhận `LAYOUT`. Cha `Fixed` hấp thụ thay đổi.
2. **Xuống (theo ràng buộc):**
   - Cha layout lại thì giao ràng buộc mới cho con.
   - Con có ràng buộc và thuộc tính trùng mục cache thì giữ kết quả. Nếu chỉ vị trí dời, cả cây con được **dời toạ độ** (không đo lại) và nhận `PAINT`.
   - `LayoutNode.rect` vẫn là dp tuyệt đối (QĐ-4, mục 5). Bộ nhớ đệm bên trong có thể lưu toạ độ tương đối.
3. **Layout ⇒ Paint:** sau layout, node nào có `rect`, `content` hoặc `clip` khác khung trước thì nhận `PAINT`. Vùng hỏng phía engine sẽ là cũ ∪ mới (QĐ-8).
4. **Phụ thuộc vẽ khai báo**, là danh sách đóng; thêm phụ thuộc mới phải sửa ADR hoặc `invalidation.rs`:
   - `surface` của tổ tiên → màu chữ của con cháu, tới node con có `surface` riêng (ui@U4 `paint.rs:158,368`);
   - focus → node cũ, node mới và segment vòng focus;
   - `clip` của tổ tiên → con cháu (đến từ diff layout, mục 3);
   - thế hệ chữ, theme, scale → toàn cây.
5. **`STRUCTURE`** trên cha ⇒ `LAYOUT` trên cha. Node bị xoá để lại vùng hỏng là rect cũ. Node bị reset (đổi loại) coi như xoá rồi thêm.
6. **`COMPOSITE`** không lan sang layout hay paint.
7. **Bất biến:** sau lan truyền, kết quả incremental **bằng** kết quả tính toàn bộ: `LayoutTree ==` và `DisplayList ==` (QĐ-16). Thiếu một phụ thuộc là lỗi đúng-sai, không phải lỗi hiệu năng.

Lý do chọn: cắt sớm và giữ kết quả theo ràng buộc là hai cơ chế cần cho bài toán flex và xuống dòng ([kế hoạch] Phase 2: "kể cả resize, DPI, text wrapping, flex"). Danh sách phụ thuộc đóng giúp test được.

#### QĐ-4 — Định danh

- **`WidgetId` và quy tắc 1–6 (ui@U6 `runtime.rs:3-15`) giữ nguyên.** Đây là hợp đồng công khai. Mọi cache gắn với vòng đời của một `WidgetId`: xoá hoặc reset thì cache bị bỏ.
- **`NodeId { index: u32, generation: u32 }` nội bộ** (arena) cho cache. Lý do: `WidgetId` mang cả đường dẫn, nên clone/hash tốn O(độ sâu) (1.5). Ánh xạ `WidgetId → NodeId` cập nhật ở reconcile. `generation` tăng khi slot được dùng lại.
- **`SegmentKey`** (QĐ-7): băm 64 bit của `WidgetId` cộng vai trò (`Node`, `FocusRing`, `Scrollbar`…). Tính **một lần** mỗi vòng đời node. Chỉ cần ổn định trong một tiến trình. Engine coi khóa trùng trong một list là lỗi mềm (QĐ-8).
- **Danh sách nên có khóa:** con không khóa định danh theo vị trí (quy tắc 3). Chèn ở đầu làm trượt id và cache của mọi anh em sau. Kết quả vẫn **đúng**, chỉ trượt cache.
  - Hợp đồng cho U-LIST và hàng terminal: mỗi mục có `key`. [WPS-UI] mục 4.13 đã có `ListItem.key`.
- **Rebuild có tính giao dịch không cần clone cả runtime:**
  - Hiện `rebuild` clone toàn bộ `UiRuntime` mỗi lần, O(N) cấp phát (1.5).
  - `reconcile` phát hiện trùng khóa **trước** khi đổi gì (ui@U6 `runtime.rs:261`). Lỗi còn lại của layout là viewport hỏng (ui@main `layouts.rs:370-378`) và kiểm được trước.
  - U-R1 đổi sang thứ tự "kiểm trước rồi áp", bỏ clone. Hành vi ngoài giữ nguyên: lỗi thì giữ khung tốt cuối.

#### QĐ-5 — Mô hình Elm và memoization

**Mô hình chi phí** của một lần đổi trạng thái app:

```
view O(N)
  + reconcile O(N·độ sâu)
  + classify O(N)
  + layout O(bẩn)
  + paint O(bẩn)
  + engine encode O(segment đổi)
  + GPU O(diện tích damage)
```

Incremental layout/paint **không** giảm phần `view` và `reconcile` ([kế hoạch] 9.3). Chỉ memoization giảm được hai phần này.

| | (A) Diff sau `view`, không đổi API | (B) `Element::lazy(deps, build)` cộng thêm | (C) Component có state, kiểu `should_update` |
|---|---|---|---|
| Đổi `Ui` | Không | Không (thêm hàm dựng) | **Phá** (`view` nhận ngữ cảnh, widget có state) |
| Giảm | layout, paint, engine | Thêm `view` và reconcile của cây con | Mọi pha |
| Điều kiện | `view` thuần (đã là hợp đồng, ui@U6 `runtime.rs:167-169`) | `deps: PartialEq + Clone + Send + Sync + 'static`; `build` là con trỏ `fn` (không bắt biến) | Viết lại mô hình |
| `Callback` trong cây con | Luôn "khác" (1.5) ⇒ chỉ bit của node đó | Cây con dùng lại nên con trỏ `Arc` giữ nguyên ⇒ "không đổi" đúng | — |
| Rủi ro | Thấp | `deps` khai thiếu ⇒ UI cũ (lỗi app). Kiểm bằng chế độ debug gọi cả `build` rồi so | Cao |

**Khuyến nghị:**
- **(A) ngay** (U-R2 tích hợp `classify` vào rebuild).
- **(B) chỉ khi R0-BENCH cho thấy `view`/reconcile chiếm phần đáng kể** của khung ở kịch bản mục tiêu (ngưỡng do PM chốt theo số; **chưa đo**). Thêm bằng biến thể `ElementKind::Lazy` nội bộ, là cộng thêm.
- **Loại (C)** ở Alpha/Beta.

**API `Ui` không đổi** trong mọi phương án được khuyến nghị: `view(&self) -> Element<Self::Msg>` giữ nguyên.

**Lưu ý đo được ngay:** U6 đặt `dirty` cho **mọi** sự kiện chuyển tới app (ui@U6 `app.rs:611-613`). Ví dụ `Woken` từ PTY của terminal sẽ chạy `view` mỗi lần. R0-BENCH phải đếm `view_calls`. Đổi quy tắc này (app tự `cx.invalidate()`) là **đổi hành vi** và không quyết ở ADR này (Q6).

#### QĐ-6 — Chốt trước và làm sau

**Phải chốt trước khi U6, U7, U-CANVAS, U-LIST, U-TABS, U-OVERLAY, U8b merge** (rẻ; tránh làm lại):

| # | Điều khoản | WP bị ràng buộc | Vì sao phải sớm |
|---|---|---|---|
| H1 | `invalidation.rs` có `Invalidation` và `classify` với `match`/destructuring đầy đủ (QĐ-1, QĐ-2) | Mọi WP thêm biến thể hoặc trường | Biến thể thêm sau mà chưa phân loại thì phải mở lại từng widget |
| H2 | Canvas **không** được hứa "painter được gọi mỗi khung". Painter được gọi khi `paint_key`, rect, scale, theme hoặc focus/hover của chính canvas đổi. Rustdoc nói rõ từ bản đầu. App muốn vẽ lại thì tăng `paint_key` hoặc gọi `cx.invalidate()` | U-CANVAS | App terminal đọc thời gian trong painter (nhấp nháy con trỏ) sẽ dựa vào hành vi "gọi mỗi khung"; đổi về sau là **đổi hành vi** |
| H3 | Paint **phân rã theo node**: lệnh của một node chỉ phụ thuộc thuộc tính của nó, `LayoutNode` của nó, `WidgetState` của nó, `PaintInput` và các phụ thuộc khai ở QĐ-3.4. Không đọc state của anh em | U7 (thanh cuộn), U-LIST, U-TABS, U-OVERLAY | Phụ thuộc ngầm sẽ phá bất biến QĐ-3.7 |
| H4 | Lớp vẽ ngoài thứ tự cây (vòng focus, thanh cuộn, scrim, popup) phát thành **segment riêng có vai trò** (QĐ-4) | U4 (đã có vòng focus), U7, U-OVERLAY | Để damage của chúng không kéo cả cây |
| H5 | State widget chỉ được đổi qua setter `pub(crate)` trả `bool` "có đổi". Mẫu đã có: `set_focus`, `set_hover` (ui@U6 `runtime.rs:373-412`). Setter đánh dấu bit. Trường mới của `WidgetState` (U-LIST `active_item`) phải có hàng trong bảng QĐ-2 | U6, U7, U-LIST | `state_mut` công khai (ui@U6 `runtime.rs:347-350`) đổi state mà runtime không biết |
| H6 | Mục danh sách, tab, hàng terminal có `key` (QĐ-4) | U-LIST, U-TABS, app terminal | Trượt id theo vị trí làm mất cache |
| H7 | Phương thức mới của `UiHost` (trait công khai) **phải có cài đặt mặc định** | Mọi WP | Thêm phương thức bắt buộc là phá |
| H8 | `view` và painter là hàm thuần; không I/O | Đã là hợp đồng (ui@U6 `runtime.rs:167-169`); nhắc lại cho painter | — |

**Làm sau** (theo thứ tự ở mục 7): arena `NodeId` và bỏ clone runtime (U-R1); tích hợp `classify` (U-R2); cờ bẩn và lan truyền (U-R3); `Element::lazy` (U-R4); cache layout (U-L1..L3); cache paint và segment (U-P1, U-P2); mọi phần engine.

---

### B. Ranh giới UI ⇄ engine

#### QĐ-7 — UI gửi gì cho engine

| | (A) Cả list + vùng bẩn do UI tính (`draw_with_damage(list, rects)`) | (B) Cả list; engine diff theo vị trí | **(C) Cả list + `Primitive::Segment { key, Arc<DisplayList> }`** | (D) Scene giữ lại, giao thức vá (`upsert(key, list)`/`remove(key)`) |
|---|---|---|---|---|
| API mới | Một phương thức | Không | Một biến thể (`Primitive` đã `#[non_exhaustive]`) và một struct | Giao thức có trạng thái mới |
| Đúng-sai | UI không biết biên pixel thật (phần glyph tràn hộp, khử răng cưa, viền) ⇒ dễ sót pixel cũ | Đúng nếu diff đúng | Đúng nếu diff đúng; biên do engine tính | Dễ lệch trạng thái giữa hai bên (z-order, mất gói) |
| CPU mỗi khung | UI vẫn dựng cả list | Thêm một danh sách bị trượt ⇒ damage lan rộng | Segment không đổi: `Arc::ptr_eq` O(1) | Thấp nhất |
| Hàng terminal | App tự tính rect hàng | Trượt khi số primitive mỗi hàng đổi | Mỗi hàng một segment, khóa = số dòng | Tốt |
| Quy tắc "luôn `draw`" (1.5) | Giữ | Giữ | Giữ | Đổi bản chất (không còn list đầy đủ) |

**Khuyến nghị: (C).** Hình dạng:
- `SegmentPrimitive::new(key: SegmentKey, content: impl Into<Arc<DisplayList>>)`.
- Segment được lồng: trong segment, trong `ClipGroup`, và chứa `ClipGroup`.
- `Arc` để cache paint của UI (U-P1) và painter canvas dùng lại **cùng** nội dung giữa các khung mà không clone. Engine nhận "không đổi" bằng `Arc::ptr_eq`, rồi mới tới `PartialEq` nếu khác con trỏ.
- `DisplayList` vẫn `Clone + PartialEq` vì `Arc<T>` có cả hai khi `T` có.
- **Không bắt buộc:** list không có segment vẫn chạy như hôm nay (QĐ-8 rơi về so toàn list).

**Hệ quả cho terminal** ([kế hoạch] 9.2): `term_view` phát mỗi hàng là một segment khóa theo dòng. Engine damage theo hàng mà **không cần** U-R*/U-L*. Vì vậy Phase 4 có thể đi trước Phase 1-3 nếu số đo R0 cho thấy lợi ích nằm ở đó (QĐ-17).

**Đổi hành vi:**
- Mã bên ngoài duyệt `DisplayList` (dump golden của macon-ui, ui@U4 `crates/macon-ui/tests/golden/paint/*.txt`) thấy biến thể mới qua nhánh `_` và **bỏ qua nội dung** bên trong. Cần thêm `DisplayList::iter_flat()` (cộng thêm) và chuyển các bộ dump sang đó trước khi UI phát segment (Q5).
- **Loại (A)** vì engine mới biết biên pixel. **Loại (D)** ở Alpha/Beta, để dành cho cây lớp E-C1.

**Chi phí di chuyển:** app không đổi gì. macon-ui bump `rev` khi dùng.

#### QĐ-8 — Tính damage (engine)

- **Bản ghi khung trước.** Engine giữ:
  - một cây `(SegmentKey → con trỏ Arc, biên pixel của các quad đã phát, bản ghi con)` cho mỗi mức lồng;
  - màu xoá, cỡ vật lý, scale, thế hệ atlas, thế hệ chữ, và cờ "khung trước có bỏ primitive vì ngân sách".
- **Diff theo mức:**
  - Segment cùng con trỏ hoặc bằng nhau thì bỏ qua cả nhánh.
  - Segment khác thì so các segment con theo khóa. Primitive rời (không trong segment con) của nhánh đó được so như một nhóm vô danh; khác thì vùng hỏng = biên cũ ∪ biên mới của nhóm.
  - Segment chỉ có ở khung trước thì vùng hỏng là biên cũ; chỉ có ở khung này thì là biên mới.
  - Thứ tự khóa đổi: mọi segment nằm giữa vị trí cũ và mới mà chồng lên nhau đều bị tính (thận trọng).
- **Biên là biên của quad thật:**
  - rect có viền và vùng khử răng cưa;
  - quad glyph, nên phần chữ tràn khỏi hộp bố cục cũng được tính.
  - Tất cả cắt theo clip tổ tiên, làm tròn ra pixel vật lý nguyên (floor/ceil), nới 1 px.
  - Biên cũ lấy từ bản ghi. Biên mới lấy sau khi dựng instance của nhánh đổi, là việc phải làm dù sao để vẽ.
- **Vẽ toàn khung khi:**
  - khung đầu tiên;
  - đổi cỡ hoặc scale;
  - đổi màu xoá;
  - atlas glyph vừa reset hoặc tràn;
  - thế hệ chữ đổi;
  - khung trước có primitive bị bỏ vì ngân sách hoặc atlas (vì `R` thiếu nội dung);
  - phục hồi bề mặt hoặc device;
  - khóa trùng trong một mức (đếm vào chẩn đoán);
  - diện tích damage vượt ngưỡng E-D4 (**do benchmark quyết**).
- **Gộp vùng (E-D2):** gộp thành nhiều nhất K hình chữ nhật. Hai vùng gộp khi phần thừa của hình bao nhỏ hơn ngưỡng. K và ngưỡng **chưa đo**, do bench quyết.
- **Phương án loại:**
  - Engine băm mọi primitive để diff không cần segment: tốn O(N) băm mỗi khung và vẫn trượt khi chèn.
  - Diff ở cấp instance GPU: quá muộn, đã trả hết chi phí encode.

#### QĐ-9 — Render target bền vững (E-D3) và khôi phục (E-D5)

| | **(A) Texture `R` riêng; vẽ một phần lên `R`; chép đủ `R` sang swapchain** | (B) Vẽ thẳng lên swapchain với `LoadOp::Load` | (C) Lịch sử damage theo từng ảnh swapchain ("buffer age") |
|---|---|---|---|
| Đúng | Có: `R` là nguồn sự thật | **Sai**: wgpu không hứa giữ nội dung; ảnh swapchain xoay vòng (latency 2, 1.2) | Cần tuổi buffer; không thấy API này trong wgpu 31.0.1 (chưa kiểm hết) |
| Chi phí | +1 texture cỡ cửa sổ; +1 lần chép cả khung | Thấp nhất | Không phải chép |
| Khuyến nghị | **Chọn** | Loại ([kế hoạch] Phase 4 cấm) | Loại |

**Chi tiết (A):**
- **Định dạng và usage:**
  - `R` cùng định dạng với bề mặt (sRGB, 1.2), để trộn tuyến tính y hệt.
  - Usage `RENDER_ATTACHMENT | TEXTURE_BINDING | COPY_SRC`.
- **Khung một phần:**
  - Một pass trên `R` với `LoadOp::Load`.
  - Với mỗi vùng: đặt scissor = vùng; vẽ quad màu xoá bằng pipeline **không trộn** (ghi đè; `ALPHA_BLENDING` sẽ trộn lên pixel cũ); rồi vẽ, đúng thứ tự list, mọi primitive cắt vùng đó với scissor = vùng ∩ clip của nó.
  - Chỉ primitive cắt vùng hỏng mới phải dựng instance (E-P1 thêm dùng lại).
- **Khung toàn bộ:** như hôm nay nhưng vẽ lên `R` với `LoadOp::Clear`.
- **Chép sang swapchain:**
  - Nếu `SurfaceCapabilities::usages` có `COPY_DST` và cùng định dạng thì dùng `copy_texture_to_texture`;
  - ngược lại dùng một pass blit 1:1 toàn khung, cùng kiểu blit với viewport (`gpu/viewport.rs:28-37`).
  - Rồi `present_with_damage(frame, vùng)` làm **gợi ý** (1.6). Swapchain luôn nhận **đủ** khung.
- **VRAM:**
  - `R` chiếm `w × h × 4` byte. Tính toán: 1920×1080 → 7,9 MiB; 3840×2160 → 31,6 MiB. Đây là số tính, không phải số đo VRAM driver cấp.
  - Cộng vào `gpu_bytes_held`, nên tính vào `ResourceBudget` (1.3). App đặt ngân sách sát có thể bị bỏ primitive sớm hơn ⇒ **đổi hành vi**, vì vậy opt-in (QĐ-11).
- **Băng thông:** thêm một lần chép cả khung mỗi lần present. **Chưa đo**; R0-PROFILE đo trên RTX 5060.
- **E-D5:**
  - Bề mặt mất hoặc lỗi thời: cấu hình lại như hôm nay (`gpu/recovery.rs`). `R` không phụ thuộc swapchain nên giữ được; khung sau chỉ chép lại.
  - Đổi cỡ: tạo lại `R`, vẽ toàn khung.
  - Mất device: mất cả `R`. Engine không tự tạo lại device (`runtime/frame.rs:40-42`).
  - Cửa sổ bị che lâu: có thể thả `R` khi có áp lực bộ nhớ (QĐ-12); khung sau vẽ toàn bộ.
  - Bề mặt alpha (ứng dụng Desktop trong suốt): `R` giữ alpha, chép giữ nguyên. Chưa kiểm với `CompositeAlphaMode` thật.

#### QĐ-10 — Chữ, viewport, blending

- **Blending tuyến tính:**
  - Mỗi pixel cuối chỉ phụ thuộc màu xoá và chuỗi primitive phủ nó theo thứ tự. Scissor không đổi phép rasterize. Không dùng MSAA (`sample_count: 1`, `gpu/viewport.rs:67`).
  - Vì vậy vẽ lại vùng (xoá vùng rồi vẽ lại mọi primitive cắt vùng) **phải** cho pixel **trùng khít** với vẽ toàn khung. Điều kiện: `R` cùng định dạng sRGB và quad nền ghi đè đúng màu xoá.
  - Đây là khẳng định suy từ mã, **chưa kiểm**. CI kiểm bằng so ảnh (QĐ-16).
- **Chữ:**
  - Atlas dùng chung cho mọi lớp. Atlas reset giữa khung (1.2) ⇒ khung sau vẽ toàn khung (QĐ-8).
  - Glyph đã nằm trong `R` không phụ thuộc atlas nữa.
  - Biên damage của chữ lấy từ quad glyph (QĐ-8), không lấy từ hộp bố cục.
- **Viewport:**
  - Viewport là **khối nguyên**. Nội dung đổi (con trỏ hoặc `PartialEq`) ⇒ hỏng cả rect.
  - Viewport nằm trong vùng hỏng do thứ khác ⇒ vẽ lại nội dung của nó vào texture pool rồi blit với scissor = vùng. Đây là hành vi hôm nay, chỉ thêm scissor.
  - Viewport không cắt vùng hỏng thì không vẽ lại.
  - Damage bên **trong** viewport (vẽ lại một phần texture viewport) cần texture gắn danh tính. Pool hiện theo kích thước (1.2), nên việc này để cho E-C2.
- **Viewport lồng:**
  - Vẫn bỏ qua; không thay đổi vì ngoài phạm vi.
  - Đề xuất E-D1 đếm vào `Diagnostics::viewports_skipped`, khớp lời hứa ở `display_list.rs:13-14`. Đây là **đổi hành vi** nhỏ (giá trị bộ đếm); ghi `docs/RELEASE_NOTES.md`.
- **Text trong viewport texture:**
  - Cùng đường chữ, cùng định dạng (`gpu/viewport.rs:69`), nên trộn y hệt.
  - Chữ đậm hoặc nghiêng (ADR 0016) không đổi gì ở đây.

#### QĐ-11 — Hợp đồng `Context::draw` và present

- **Giữ nguyên** hợp đồng 1.1:
  - chỉ present trong `RedrawRequested`;
  - UI vẫn gọi `draw` mỗi `RedrawRequested` (ràng buộc của chủ dự án, 1.5).
- **Engine tự bật vẽ một phần**, theo cờ opt-in:
  - `WindowConfig::with_damage_rendering(bool)` (mặc định **tắt** ở Alpha);
  - `OffscreenConfig::with_retained_target(bool)` để test (headless đi qua `OffscreenRenderer`, 1.1).
  - Đổi mặc định sang bật ở Beta là **đổi hành vi**, ghi `docs/RELEASE_NOTES.md`.
- **Damage rỗng:**
  - (a) vẫn chép `R` sang swapchain và present (khuyến nghị: nhịp khung, sự kiện `Frame` và vsync giữ nguyên như hôm nay);
  - (b) bỏ present.
  - (b) gần với tối ưu mà chủ dự án đã hoãn (1.5) ⇒ **chủ dự án quyết** (Q2).
- "Không gọi `draw` thì giữ khung trước" (`runtime/context.rs:112`): không đổi.
  - Về sau engine có thể dùng `R` để present lại khi cửa sổ được phơi ra mà app không vẽ. Đó là đổi hành vi, ngoài ADR này.

---

### C. Ngân sách bộ nhớ dùng chung

#### QĐ-12 — Dịch vụ kế toán bộ nhớ (R0-MEM)

| | **(A) Sổ cái hợp tác ở engine (`MemoryLedger`)** | (B) Mỗi cache tự đặt hằng (hiện trạng) | (C) Engine cấp phát hộ (arena/allocator) | (D) Đếm bằng `GlobalAlloc` |
|---|---|---|---|---|
| Nhìn toàn cục | Có | Không | Có | Chỉ tổng tiến trình, không theo cache |
| Giảm khi ẩn cửa sổ | Có (áp lực) | Không | Có | Không |
| Ranh giới crate | Dữ liệu thuần, kéo-thả | — | UI phụ thuộc allocator của engine | — |
| Ràng buộc | — | — | Cần allocator tuỳ biến; khó với `forbid(unsafe)` | **Cấm**: `unsafe impl GlobalAlloc` (1.7) |

**Khuyến nghị: (A).**
- **Module:** dữ liệu thuần `memory` (như `resource.rs`). `runtime` và `gpu` cùng import được (1.7).
- **Sở hữu:** sổ thuộc `Runner`/`HeadlessRunner`, đưa vào `Context` như `TextSystem` (`platform/mod.rs:117-124`).
- **Hợp tác:**
  - Chủ cache đăng ký (`register_cache(name, kind)`), báo byte và số mục sau mỗi khung (`report_cache`), rồi đọc hạn mức (`cache_quota`).
  - Chủ cache **tự** thu hồi về hạn mức ở điểm an toàn (cuối khung, LRU). Engine **không bao giờ** giải phóng bộ nhớ của UI.
- **Ba loại byte:**
  - `CpuCache`: layout UI, DisplayList, bố cục chữ;
  - `GpuLayer`: `R`, texture lớp (E-C), texture viewport;
  - `Atlas`: atlas glyph R8 4 MiB và atlas màu 4 MiB.
  - Atlas hiện cỡ cố định, nên chỉ ghi nhận, không cấp hạn mức.
- **Profile** (hạn mức đề xuất của [kế hoạch] Phase 6; giới hạn cache, không phải tổng RAM app; cấp phát lười):

  | Cache | LowMemory | Balanced (mặc định) | Performance |
  |---|---|---|---|
  | UI/Layout | 4 MiB | 8 MiB | 16 MiB |
  | DisplayList | 4 MiB | 16 MiB | 32 MiB |
  | Text Layout | 8 MiB | 16 MiB | 32 MiB |
  | GPU Layer | 16 MiB | 64 MiB | 128 MiB |
  | Tổng cache CPU | 16 MiB | 40 MiB | 80 MiB |

  Hàng "Text Layout" chỉ có hiệu lực sau QĐ-13. Trước đó cache chữ giữ trần 32 MiB của #87.
- **Áp lực:**
  - `Occluded(true)` hoặc cửa sổ thu nhỏ ⇒ hạn mức tạm hạ về LowMemory (GPU Layer về 0 nếu chủ dự án đồng ý, Q8).
  - Engine phát `PlatformEvent::MemoryPressure(level)` (cộng thêm) để UI cắt cache.
  - Hết hạn mức GPU Layer ⇒ engine rơi về vẽ toàn khung không cache ([kế hoạch] Phase 6 "fallback full render").
- **Quan hệ với `ResourceBudget`:**
  - Giữ nguyên: đó là **trần cứng** của bộ vẽ (vượt thì bỏ primitive và đếm, 1.3).
  - Sổ cái là **mục tiêu mềm** (thu hồi). Byte `GpuLayer` và `Atlas` vẫn cộng vào `gpu_bytes_held` để trần cứng thấy.
- **Không phá API:**
  - Kiểu mới và phương thức mới trên `Context`.
  - `UiHost` thêm phương thức có cài đặt mặc định (H7). `FakeHost` của macon-ui chạy sổ cái trong bộ nhớ.
- **Chi phí di chuyển:** 0 cho app; macon-ui bump `rev` khi dùng.

#### QĐ-13 — Cache bố cục chữ (#87): kế toán thật trước khi giảm 32 → 16 MiB

- **Hiện trạng #87:** ước lượng theo độ dài chuỗi, không đếm `placed`/`stops`, thấp hơn thực tế 1,2–1,8 lần ở chuỗi dài (1.4). Giảm trần dựa trên con số này là giảm một bộ đếm sai lệch chưa biết.
- **Khuyến nghị:**
  1. Giữ 32 MiB (Balanced) cho tới khi xong cả ba bước dưới.
  2. **Kế toán thật (R0-MEM):**
     - Mỗi mục báo byte dựa trên dung lượng thật của các vùng nhớ nó giữ: dung lượng `Vec` của bộ đệm dòng và glyph đã shape, cộng `placed` khi được dựng lười.
     - Bộ đếm **cập nhật lại** sau khi phần lười được dựng. #87 nêu đó là lý do chưa đếm (#87 `text/cache.rs:29-33`).
     - Kiểm sai số của bộ đếm so với số đo độc lập trên một bộ chuỗi cố định (Việt, Latin, CJK, emoji; 20/200/2000 byte); ghi sai số vào `docs/research/`.
  3. **Đo độc lập:**
     - Không viết được allocator đếm trong repo (1.7). Hai cách: (a) đo RSS trước/sau trong tiến trình riêng (mã đo RSS hiện chỉ có trên Windows, `examples/benchmark.rs:1-3`); (b) thêm dev-dependency đếm cấp phát, phải đổi `Cargo.toml`, `Cargo.lock`, `deny.toml`, nên **chủ dự án duyệt** (Q7).
  4. R0-BENCH đo tỉ lệ trúng cache theo trần (16/24/32 MiB) trên kịch bản terminal và Settings. PM chọn trần theo đường cong đó.
- **Không** thêm trường vào `TextStats` trước PR-T3c (struct chưa `#[non_exhaustive]`, 1.3). Số liệu cache chữ đi qua `MemoryStats` mới.

---

### D. Profiler

#### QĐ-14 — Thang đo các pha (R0-PROFILE, R0-BENCH)

| Pha | Đo ở | Thời gian | Bộ đếm tất định |
|---|---|---|---|
| view | UI (`UiApp::rebuild`) | `Instant` quanh `app.view()` | `view_calls` |
| reconcile | UI | quanh `reconcile` | `nodes_reconciled`, `added`, `removed`, `reset` |
| layout | UI | quanh `layout` | `nodes_laid_out`, `measure_calls` |
| paint | UI | quanh `paint` | `primitives_emitted`, `segments_reused`, `segments_rebuilt` |
| text shaping | Engine (`TextSystem`; cả đường đo của UI qua `Context::measure_text` lẫn đường vẽ) | quanh lần shaping thật | `shapes` (đã có, `text/report.rs:30-31`), `layout_cache_hits` |
| encode | Engine (`Gpu::draw_layer`/`add_list`, chung cửa sổ và offscreen, `gpu/draw.rs:1-2`) | CPU | `primitives`, `batches`, `instance_bytes` |
| upload | Engine (tạo buffer instance, ghi atlas) | CPU | `bytes_uploaded`, `buffers_created` (đã có) |
| acquire | Engine (`get_current_texture`, `gpu/surface.rs:226`) | CPU (chờ vsync hoặc khung) | — |
| render (GPU) | Engine (timestamp, QĐ-15) | GPU, trả **trễ** 1–3 khung | `passes` |
| present | Engine (`queue.present`, `gpu/surface.rs:185`) | CPU; cộng khoảng giữa hai lần present | `full_redraws`, `damage_rects`, `damage_px` |

**Hình dạng xuất số:**

| | **(A) Struct ảnh chụp, kéo về** | (B) Trait sink do app cài | (C) Crate `tracing` | (D) Chỉ công cụ ngoài (RenderDoc, PIX) |
|---|---|---|---|---|
| Nhất quán với hiện có | Có, như `resource_stats()` (`runtime/context.rs:91-96`) | Trait công khai khó tiến hoá (lý lẽ như ADR 0016 QĐ-1 (B)) | Phụ thuộc mới, chi phí khó đoán | Bổ trợ |
| Dùng được cho CI | Có | Có | Khó | Không |

**Khuyến nghị: (A).**
- **Engine:** `FrameStats` (`#[non_exhaustive]`, `Copy`).
  - Đọc qua `Context::frame_stats()` (số của khung vừa xong; ảnh chụp đầu sự kiện) và `OffscreenRenderer::last_frame_stats()`.
  - Có `frame_index: u64` tăng mỗi lần present.
  - Mức đo `ProfileLevel { Off, Counters (mặc định), Timings, GpuTimings }`, đặt bằng `Context::set_profile_level` (lệnh hoãn) và `OffscreenConfig::with_profile_level`. Bộ đếm là phép cộng số nguyên nên luôn bật; `Instant::now()` chỉ chạy từ mức `Timings`.
  - Engine **không** giữ lịch sử. p50/p95/p99 do công cụ tính từ chuỗi `FrameStats` (ví dụ mới `examples/frame_report.rs`; R0-BENCH ở macon-ui).
- **UI:** `UiFrameStats` (experimental) đọc qua `UiApp::frame_stats()`. Mỗi lần `RedrawRequested`, UI ghi `frame_index` của engine (`ctx.frame_stats().frame_index + 1`) để công cụ ghép hai bên theo khung.
- **Không thêm `Instant` vào luật lớp:** `runtime` đã dùng `Instant` (`runtime/context.rs:3`).

#### QĐ-15 — Mở rộng `gpu/timer.rs`

- **Cửa sổ:**
  - Xin `TIMESTAMP_QUERY` khi adapter có, giống offscreen (`offscreen.rs:166-171`; hiện `gpu/surface.rs:53` dùng `Default`).
  - Không có thì `FrameStats.gpu_ns = None`.
- **Không chặn:**
  - Vòng `K = desired_maximum_frame_latency + 1` bộ (query set, buffer resolve, buffer đọc về).
  - Sau submit thì `map_async`; khung sau `device.poll(Poll)` **không chờ**.
  - Kết quả gắn vào `FrameStats` của khung cũ (trường `gpu_frame_index`). Đường cửa sổ **không bao giờ** gọi `wait_indefinitely` (hiện có ở `gpu/timer.rs:78`).
- **Nhiều pass:** mỗi khung có một pass chính và một pass mỗi viewport (`gpu/draw.rs:245-253`). Query set đủ chỗ cho `1 + M` pass (M có trần; vượt thì không đo và đếm).
- **Offscreen:** giữ chế độ đồng bộ hiện có cho benchmark; `set_gpu_timing`/`take_gpu_time_ns` không đổi.
- **lavapipe:** có timestamp hay không là **chưa kiểm**. CI không bao giờ dùng thời gian làm cổng (QĐ-16).
- **Q4:** có xin feature ở mọi cửa sổ (feature của device cố định lúc tạo), hay chỉ khi biến môi trường bật profiling.

---

### E. Kiểm chứng

#### QĐ-16 — Chiến lược kiểm chứng

1. **Oracle là đường toàn bộ.**
   - Mọi tính năng incremental giữ song song đường tính toàn bộ hiện có: `rebuild` toàn cây và `LoadOp::Clear` toàn khung. Đường toàn bộ chọn được bằng cờ nội bộ hoặc test.
   - Test chạy cả hai và so:
     - **Layout:** `LayoutTree ==` (derive `PartialEq`, ui@main `layouts.rs:308`), **bằng tuyệt đối** theo `f32`. Muốn vậy thì toạ độ dời (QĐ-3.2) phải tính đúng công thức của lượt đặt vị trí (cha tuyệt đối + tương đối, rồi snap). Nếu không đạt được, sai số cho phép phải ghi rõ trong ADR sửa đổi, không tự nới trong WP.
     - **Paint:** `DisplayList ==` (`display_list.rs:308`) sau khi trải phẳng segment (`iter_flat`).
     - **Damage:** ảnh của `OffscreenRenderer` có `R` (vẽ một phần qua nhiều khung) so với ảnh vẽ toàn khung mới: `Image::max_channel_diff == Some(0)` (`offscreen.rs:126`) trên lavapipe trong CI. Lệch khác 0 chỉ chấp nhận khi có giải thích bằng văn bản cho từng trường hợp (vd. thứ tự rasterize của driver), và kèm ngưỡng riêng cho trường hợp đó.
2. **Fuzz có seed, không phụ thuộc mới:**
   - Bộ sinh giả ngẫu nhiên tất định (xorshift trong `tests/common`).
   - Sinh cây và chuỗi thao tác: đổi chữ, đổi kiểu, thêm/xoá con có khóa và không khóa, đổi thứ tự, đổi cỡ, scale 1/1,25/1,5/2, đổi theme, hover/focus/cuộn, đổi `paint_key`.
   - Mỗi bước so oracle. Lỗi in seed và bước.
   - CI chạy tập seed cố định: CPU nhiều seed; GPU ít seed, một tiến trình, dưới khoá GPU, thêm đúng một dòng `GPU_TESTS`.
   - `proptest` chỉ dùng nếu chủ dự án duyệt phụ thuộc mới (Q7).
3. **Cổng CI chỉ dùng chỉ số TẤT ĐỊNH** ([kế hoạch] 9.4): `view_calls`, `nodes_reconciled`, `nodes_laid_out`, `measure_calls`, `primitives_emitted`, `segments_rebuilt`, `instance_bytes`, `damage_px`, `full_redraws`, `shapes`, `buffers_created`, byte cache theo loại.
   - Mỗi kịch bản chuẩn có giá trị kỳ vọng **chính xác** hoặc **cận trên**, viết trong test. Ví dụ (giá trị cụ thể do WP tính và ghi, **chưa đo**):
     - **hover một nút trong cây 1.000 widget:** `view_calls = 0`, `nodes_laid_out = 0`, `segments_rebuilt ≤ 2` (nút và vòng focus nếu có), `damage_px ≤` diện tích pixel của rect nút cộng nới;
     - **terminal 12.000 ô, gõ một ký tự:** `segments_rebuilt ≤` số hàng đổi, `damage_px ≤` diện tích các hàng đó;
     - **rảnh:** 0 khung. Engine đã có test "sự kiện input không tự present" (`platform/mod.rs:898-905`); kịch bản rảnh của UI phải thêm.
4. **Số phụ thuộc máy** (thời gian CPU/GPU p50/p95/p99, khoảng present, CPU rảnh, VRAM):
   - Đo trên máy dev có RTX 5060, **có chủ dự án giám sát**, chạy tuần tự (một tiến trình GPU).
   - Ghi vào `docs/research/` kèm mô tả máy, driver, commit.
   - `home1` (chỉ lavapipe) chỉ dùng cho đúng-sai và bộ đếm.
   - Không có cổng CI theo thời gian.
   - VRAM thật không đọc được qua wgpu. Phải đọc bằng công cụ hệ điều hành; cách đo cụ thể **chưa kiểm**.

---

### F. Thứ tự

#### QĐ-17 — Thứ tự và cổng số liệu

1. **Phase 0:** R0-PROFILE, R0-MEM (engine) và R0-BENCH (UI, đang giao riêng). Đầu ra là `docs/research/r0-baseline.md`: số **trước** tối ưu cho các kịch bản của [kế hoạch] Phase 7 làm được ở Alpha (Settings 1.000 widget hover/resize; terminal 12.000 ô đứng yên/gõ/cuộn/nhấp nháy; danh sách lớn có cuộn).
2. **Ngay:** U-R2a (hợp đồng, QĐ-6 H1). Song song với U6/U7 (va chạm chỉ một dòng `lib.rs`).
3. **Điểm quyết D1** (PM quyết theo số R0, báo chủ dự án):
   - Phần lớn khung terminal nằm ở encode/GPU ⇒ E-D1 → E-D2 → E-D3 trước (segment theo hàng từ `term_view`).
   - Phần lớn khung app nhiều widget nằm ở view/layout/paint ⇒ U-R1 → U-R3 → U-L* → U-P* trước.
   - Hai làn khác repo và không chung tệp, nên chạy song song được.
4. **Phase 5** (E-C*): sau Beta, và chỉ khi số đo cho thấy chi phí giữ lớp nhỏ hơn chi phí vẽ lại ([kế hoạch] Phase 5, 9.5).
5. **Release** theo [kế hoạch] mục 7. Tag cần lời riêng của chủ dự án.

---

## 4. API đề xuất (chữ ký Rust) — **ĐỀ XUẤT, CHƯA FREEZE**

Đã có (không đổi chữ ký): `Context::{draw, clear, request_redraw, resource_stats, set_budget, measure_text}`, `ResourceStats`, `Diagnostics`, `ResourceBudget`, `OffscreenRenderer::{set_gpu_timing, take_gpu_time_ns, resource_stats, render}`, `Image::max_channel_diff`, `DisplayList`, `Primitive`, `TextStats`. macon-ui: `Ui`, `Element`, `WidgetId`, `UiRuntime`, `LayoutTree`, `UiApp`, `UiHost`, `UiCx::invalidate`.

```rust
// ===== macon-ui: invalidation.rs (U-R2a) — mới ====================================
/// Experimental: Việc phải tính lại cho một node; các bit kết hợp, không tự suy ra nhau.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Invalidation(u8);
impl Invalidation {
    pub const NONE: Self;  pub const PAINT: Self;  pub const COMPOSITE: Self;
    pub const LAYOUT: Self; pub const STRUCTURE: Self;
    pub const fn union(self, other: Self) -> Self;
    pub const fn contains(self, other: Self) -> bool;
    pub const fn intersects(self, other: Self) -> bool;
    pub const fn is_empty(self) -> bool;
}
impl core::ops::BitOr for Invalidation { /* … */ }
impl core::ops::BitOrAssign for Invalidation { /* … */ }
pub(crate) fn classify<Msg>(old: &Element<Msg>, new: &Element<Msg>) -> Invalidation;
pub(crate) fn classify_state(old: &WidgetState, new: &WidgetState) -> Invalidation;

// ===== macon-ui: U-CANVAS (theo [WPS-UI] 4.11) — thêm một builder ==================
impl<Msg> Canvas<Msg> {
    /// Painter chỉ được gọi lại khi `key`, rect, scale, theme hoặc focus/hover của canvas đổi (H2).
    pub fn paint_key(self, key: u64) -> Self;
}

// ===== macon-ui: U-R4 (chỉ khi số đo đòi) — cộng thêm ==============================
impl<Msg: 'static> Element<Msg> {
    pub fn lazy<D>(deps: D, build: fn(&D) -> Element<Msg>) -> Self
    where D: PartialEq + Clone + Send + Sync + 'static;
}

// ===== macon-ui: thống kê (R0-BENCH hoặc U-STATS) ===================================
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct UiFrameStats {
    pub engine_frame_index: u64,
    pub view_calls: u64, pub nodes_reconciled: u64, pub nodes_laid_out: u64,
    pub measure_calls: u64, pub primitives_emitted: u64,
    pub segments_reused: u64, pub segments_rebuilt: u64,
    pub view_ns: Option<u64>, pub reconcile_ns: Option<u64>,
    pub layout_ns: Option<u64>, pub paint_ns: Option<u64>,
}
impl<A: Ui> UiApp<A> { pub fn frame_stats(&self) -> UiFrameStats; }
// UiHost: phương thức mới đều có cài đặt mặc định (H7).

// ===== engine: display_list.rs (E-D1) — cộng thêm ====================================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SegmentKey(pub u64);
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SegmentPrimitive { /* key, content: Arc<DisplayList> */ }
impl SegmentPrimitive {
    pub fn new(key: SegmentKey, content: impl Into<Arc<DisplayList>>) -> Self;
    pub fn key(&self) -> SegmentKey;
    pub fn content(&self) -> &Arc<DisplayList>;
}
// Primitive (đã #[non_exhaustive]): + Segment(SegmentPrimitive)
impl DisplayList {
    pub fn push_segment(&mut self, segment: SegmentPrimitive);
    /// Duyệt mọi primitive lá theo thứ tự vẽ, đi xuyên Segment (và Clip nếu `into_clips`).
    pub fn iter_flat(&self) -> impl Iterator<Item = &Primitive>;
}

// ===== engine: profile.rs (R0-PROFILE) — mới, dữ liệu thuần ============================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ProfileLevel { Off, #[default] Counters, Timings, GpuTimings }
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct FrameStats {
    pub frame_index: u64,
    pub primitives: u64, pub batches: u64, pub instance_bytes: u64,
    pub bytes_uploaded: u64, pub shapes: u64, pub layout_cache_hits: u64,
    pub full_redraw: bool, pub damage_rects: u32, pub damage_px: u64,
    pub encode_ns: Option<u64>, pub upload_ns: Option<u64>, pub acquire_ns: Option<u64>,
    pub present_ns: Option<u64>, pub present_interval_ns: Option<u64>,
    pub gpu_ns: Option<u64>, pub gpu_frame_index: Option<u64>,
}
impl Context<'_> {
    pub fn frame_stats(&self) -> FrameStats;            // ảnh chụp đầu sự kiện, như resource_stats
    pub fn set_profile_level(&mut self, level: ProfileLevel); // lệnh hoãn
    pub fn text_generation(&self) -> u64;               // tăng khi font/generic/cấu hình chữ đổi (QĐ-3)
}
impl OffscreenRenderer { pub fn last_frame_stats(&self) -> FrameStats; }
impl OffscreenConfig {
    pub fn with_profile_level(self, level: ProfileLevel) -> Self;
    pub fn with_retained_target(self, yes: bool) -> Self;      // E-D3, cho test oracle
}
impl WindowConfig { pub fn with_damage_rendering(self, yes: bool) -> Self; } // E-D3, mặc định false ở Alpha

// ===== engine: memory.rs (R0-MEM) — mới, dữ liệu thuần ================================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MemoryProfile { LowMemory, #[default] Balanced, Performance }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CacheKind { UiLayout, DisplayList, TextLayout, GpuLayer, Atlas, Other }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CacheHandle(/* riêng tư */);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MemoryPressure { Normal, Hidden, Low }
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct MemoryStats { /* byte và số mục theo cache, theo loại; hạn mức hiện hành */ }
impl Context<'_> {
    pub fn register_cache(&mut self, name: &'static str, kind: CacheKind) -> CacheHandle; // gọi lại cùng tên ⇒ cùng handle
    pub fn report_cache(&mut self, cache: CacheHandle, bytes: u64, entries: u64);
    pub fn cache_quota(&self, cache: CacheHandle) -> u64;
    pub fn memory_profile(&self) -> MemoryProfile;
    pub fn set_memory_profile(&mut self, profile: MemoryProfile); // lệnh hoãn
    pub fn memory_stats(&self) -> MemoryStats;
}
// PlatformEvent (đã #[non_exhaustive]): + MemoryPressure(MemoryPressure)
```

Mọi mục công khai mới phải có `///` tiếng Việt (`missing_docs`), cập nhật `docs/SDK.md` và sinh lại `docs/CODEMAP.md`. Module `profile` và `memory` là dữ liệu thuần, không `wgpu`/`winit` (luật lớp, 1.7).

---

## 5. Phá API và kế hoạch di chuyển

**Kết luận:** mọi phương án **được khuyến nghị** đều **cộng thêm** hoặc **đổi hành vi có opt-in**. **Không có thay đổi PHÁ API** nào trong chuỗi WP ở mục 7. Bảng dưới liệt kê các chỗ dễ trượt thành phá và cách tránh. Nếu WP nào buộc phải phá, phải quay lại ADR này trước khi mở PR.

| Chỗ | Nếu làm khác thì PHÁ | Cách khuyến nghị (không phá) |
|---|---|---|
| `LayoutNode.rect` (trường `pub`, dp tuyệt đối) | Đổi sang toạ độ tương đối: **đổi hành vi** âm thầm, gần như phá | Giữ tuyệt đối; tương đối chỉ ở cache nội bộ (QĐ-3.2) |
| `Ui::view(&self)` | Đổi chữ ký (thêm ngữ cảnh, phương án QĐ-5 (C)): **PHÁ** mọi app | Không đổi; memo bằng `Element::lazy` cộng thêm |
| `UiHost` (trait công khai) | Thêm phương thức bắt buộc: **PHÁ** mọi bản cài | Chỉ thêm phương thức có mặc định (H7) |
| `TextStats` (không `#[non_exhaustive]`) | Thêm trường trước PR-T3c: **PHÁ** literal/pattern | Số cache chữ đi qua `MemoryStats`; trường mới của `TextStats` chỉ sau PR-T3c (ADR 0016 Q9) |
| `Primitive` | — (đã `#[non_exhaustive]`) | Thêm `Segment` là cộng thêm; **đổi hành vi** cho mã duyệt list (QĐ-7) ⇒ `iter_flat` trước, ghi RELEASE_NOTES |
| `ElementKind` (macon-ui) | — (đã `#[non_exhaustive]`) | `Lazy`, `Canvas` là cộng thêm |
| `WindowConfig`, `OffscreenConfig` | — (đã `#[non_exhaustive]`) | Thêm `with_*` |
| Painter canvas "gọi mỗi khung" | Hứa rồi rút lại: **đổi hành vi** | Không hứa từ đầu (H2) |
| `UiApp` đặt `dirty` cho mọi sự kiện | Bỏ quy tắc: **đổi hành vi** | Không đổi trong ADR này (Q6) |

**Thủ tục cho các đổi hành vi có trong chuỗi:**
- Bật damage rendering mặc định ở Beta.
- Đếm viewport lồng vào `Diagnostics::viewports_skipped` (QĐ-10).
- `Primitive::Segment` xuất hiện trong list của macon-ui.

Mỗi mục trên phải có:
1. Ghi chú ở `docs/RELEASE_NOTES.md` mục "Chưa phát hành", có mã trước/sau nếu cần.
2. Commit cuối cùng chưa đổi, để người dùng ghim (nguyên tắc ADR 0016 mục 5.1).
3. Chạy `engine-compat` của macon-ui trên nhánh PR trước khi merge (ADR 0014 mục 7.5).

`#[deprecated]` không cần ở chuỗi này vì không có gì bị thay tên hay gỡ.

---

## 6. Tiêu chí nghiệm thu chung

**Mọi WP:**
- Lệnh CI của repo tương ứng xanh. Engine: các lệnh ở `CLAUDE.md` mục 2.
- Cập nhật `docs/SDK.md` (engine) hoặc `changes/<WP>.md` (macon-ui), `docs/RELEASE_NOTES.md`, `docs/CODEMAP.md` sinh lại.
- Test GPU chạy tuần tự.
- **Không bản tạm** ([kế hoạch] 9.6).

**Định nghĩa hoàn thành** của mọi WP incremental gồm ba phần:
- **(i) Đúng:** test oracle incremental == full và fuzz có seed (QĐ-16.1, 16.2).
- **(ii) Cổng tất định:** bộ đếm có giá trị kỳ vọng trong test (QĐ-16.3).
- **(iii) Ngân sách đo được:**
  - Số thật trên máy dev, so với baseline R0, ghi ở `docs/research/` (p50/p95/p99, không chỉ FPS trung bình; [kế hoạch] mục 6).
  - Không xấu hơn baseline ở kịch bản không liên quan. Ngưỡng nhiễu **đề xuất** 5% ở p95, **chưa đo** độ nhiễu thật, PM chốt sau R0.
  - Ngân sách khung tham chiếu ([kế hoạch] mục 6): 60 FPS = 16,67 ms; 120 FPS = 8,33 ms; 144 FPS = 6,94 ms. CPU rảnh < 1%.

---

## 7. Bản đồ WP

Ước lượng tính bằng ngày-agent, là **ước lượng thô** của người viết, chưa đối chiếu lịch.
- **Vai:** impl = sonnet-impl. Review = opus-review cho đường cửa sổ/GPU, hợp đồng và đúng-sai của layout; sonnet-review cho phần còn lại.
- **Cột "Tệp":** C = tạo hoặc sửa chính; n = nhánh hoặc vài dòng.

### 7.1 Phase 0 — kiến trúc và đo

| WP | Repo | Nội dung | QĐ | Phụ thuộc | Tệp | Ước lượng | Vai | Hoàn thành khi |
|---|---|---|---|---|---|---|---|---|
| R0-ADR | engine | ADR này | — | — | `docs/adr/0017-…`, `docs/adr/README.md` | — | opus-plan | Chủ dự án duyệt (mục 9) |
| R0-PROFILE | engine | `FrameStats`, `ProfileLevel`, timer không chặn, bộ đếm encode/upload/present, `frame_report` | QĐ-14, QĐ-15 | — | C: `profile.rs` (mới), `gpu/timer.rs`; n: `gpu/draw.rs`, `gpu/surface.rs`, `gpu/context.rs`, `offscreen.rs`, `headless.rs`, `platform/mod.rs`, `runtime/context.rs`, `runtime/loop_state.rs`, `lib.rs`, `examples/frame_report.rs` | 2,5 | sonnet-impl → **opus-review** | (1) Bộ đếm hai lần chạy cùng cảnh offscreen trên lavapipe bằng nhau. (2) Không có `wait_indefinitely` trên đường cửa sổ (test và review). (3) Số đo `benchmark` với mức `Off`/`Counters`/`Timings` trước/sau, ghi chi phí thật. (4) `frame_report` in p50/p95/p99 trên RTX 5060 (có giám sát) và trên cửa sổ thật |
| R0-BENCH | macon-ui | Cây 100–10.000 widget (đang giao riêng) | QĐ-14 | (R0-PROFILE để ghép số engine) | Theo brief riêng | — | — | ADR yêu cầu thêm: ghi `UiFrameStats` (bộ đếm tất định và thời gian 4 pha UI). Nếu brief chưa có thì tách **U-STATS** (0,5–1 ngày; C: `app.rs`, n: `testing/*`) — Q3 |
| R0-MEM | engine | `MemoryLedger`, profile, áp lực khi ẩn, kế toán thật cho cache chữ | QĐ-12, QĐ-13 | #87 merge (cùng `text/cache.rs`) | C: `memory.rs` (mới); n: `text/cache.rs`, `gpu/text_render.rs`, `gpu/viewport.rs`, `gpu/context.rs`, `resource.rs`, `runtime/context.rs`, `runtime/event.rs`, `platform/mod.rs`, `headless.rs`, `lib.rs` | 2,5 | sonnet-impl → **opus-review** | (1) Sai số bộ đếm cache chữ so với đo độc lập trên bộ chuỗi cố định, ghi số thật. (2) Test tất định: cache không vượt hạn mức sau chuỗi thao tác. (3) `Occluded(true)` ⇒ `MemoryPressure` và hạn mức hạ (test headless/CPU). (4) Không đổi trần 32 MiB trong WP này |

### 7.2 Phase 1 — retained tree (macon-ui)

| WP | Nội dung | QĐ | Phụ thuộc | Tệp | Ước lượng | Vai | Hoàn thành khi |
|---|---|---|---|---|---|---|---|
| **U-R2a** (hợp đồng) | `Invalidation`, `classify`, `classify_state`; bảng QĐ-2 thành test; rustdoc hợp đồng H1–H8 | QĐ-1, 2, 3 (quy tắc), 6 | U4 merge (`StyleProps`) | C: `invalidation.rs` (mới); n: `lib.rs`, `changes/U-R2a.md` | 1 | sonnet-impl → **opus-review** | Mỗi hàng bảng QĐ-2 có test. Thêm biến thể `ElementKind` hay trường `StyleProps` mà không sửa `classify` thì không biên dịch (kiểm bằng review: không có `_`/`..`). Không đổi hành vi `UiApp` |
| U-R1 | Arena `NodeId`; rebuild "kiểm trước rồi áp", bỏ clone runtime | QĐ-4 | U6, U7 merge ([kế hoạch] 9.7) | C: `runtime.rs`, `app.rs`; mới `retained.rs` | 2 | sonnet-impl → **opus-review** | Test hiện có của reconcile/U5/U6 xanh không sửa. Bộ đếm cấp phát node = 0 khi cây không đổi. Thời gian rebuild cây 10.000 so với R0, ghi số |
| U-R2 | Gọi `classify` trong rebuild, sinh bit cho từng node | QĐ-2, 5 (A) | U-R1 | n: `app.rs`, `runtime.rs` | 1 | sonnet-impl → sonnet-review | Fuzz: bit sinh ra ⊇ bit tối thiểu. Kiểm bằng oracle: bỏ bit thì kết quả lệch |
| U-R3 | Cờ bẩn `own`/`subtree`, lan truyền QĐ-3, setter state đánh dấu (H5) | QĐ-3 | U-R2 | C: `retained.rs`; n: `runtime.rs`, `app.rs`, `dispatch.rs` | 1,5 | sonnet-impl → **opus-review** | Hover một nút trong cây 1.000 ⇒ `view_calls = 0`, `nodes_laid_out = 0` (tất định). Oracle xanh |
| U-R4 | `Element::lazy` (**chỉ khi** điểm D1 cho thấy `view` chiếm phần lớn) | QĐ-5 (B) | U-R3, số R0 | n: `components.rs`, `runtime.rs`, `app.rs`, `invalidation.rs` | 2 | sonnet-impl → **opus-review** | Chế độ debug "gọi cả `build` rồi so" phát hiện `deps` thiếu. Kịch bản có `lazy`: `view` cây con không chạy (bộ đếm) |

### 7.3 Phase 2 — layout tăng dần (macon-ui)

| WP | Nội dung | Phụ thuộc | Tệp | Ước lượng | Vai | Hoàn thành khi |
|---|---|---|---|---|---|---|
| U-L1 | Cache layout theo (node, ràng buộc, thuộc tính); toạ độ tương đối nội bộ | U-R3 | C: `layouts.rs` | 2,5 | sonnet-impl → **opus-review** | `LayoutTree ==` tuyệt đối với đường toàn bộ trên fuzz gồm resize, DPI, wrap, flex, cuộn |
| U-L2 | Theo dõi ràng buộc; cắt sớm theo kích thước | U-L1 | C: `layouts.rs` | 1,5 | sonnet-impl → sonnet-review | Đổi chữ một nhãn trong hàng `Fixed` ⇒ `nodes_laid_out ≤` (nhãn + tổ tiên tới node `Fixed`) |
| U-L3 | Lan truyền bẩn layout xuống/lên đầy đủ, kể cả `scroll_offset` (dời toạ độ) | U-L2, U7 | n: `layouts.rs`, `retained.rs` | 1,5 | sonnet-impl → **opus-review** | Oracle xanh; cuộn ⇒ không đo lại chữ (`measure_calls = 0`) |

### 7.4 Phase 3 — paint tăng dần (UI + engine)

| WP | Repo | Nội dung | Phụ thuộc | Tệp | Ước lượng | Vai | Hoàn thành khi |
|---|---|---|---|---|---|---|---|
| U-P1 | macon-ui | Phát segment theo node/vai trò (H4); cache `Arc<DisplayList>` theo `NodeId`; báo sổ cái `DisplayList` | U-R3, E-D1 (kiểu `Segment`) + bump `rev` | C: `paint.rs`; n: `widgets/*`, `retained.rs` | 2 | sonnet-impl → sonnet-review | `iter_flat` của incremental == full. Hover ⇒ `segments_rebuilt ≤ 2`. Byte cache ≤ hạn mức |
| U-P2 | macon-ui | Bit `PAINT` chỉ phát lại node bẩn; phụ thuộc nền/focus/clip | U-P1 | n: `paint.rs`, `invalidation.rs` | 1 | sonnet-impl → sonnet-review | Fuzz đổi `surface` của tổ tiên ⇒ màu chữ con cháu đúng (oracle) |
| E-P1 | engine | Giữ instance đã dựng theo segment (bất biến atlas/scale/thế hệ chữ) | E-D1 | C: `gpu/draw.rs`; n: `gpu/batch.rs`, `gpu/text_render.rs` | 2 | sonnet-impl → **opus-review** | Ảnh và list y hệt; terminal đứng yên ⇒ `instance_bytes` dựng mới = 0 (tất định) |
| E-P2 | engine | Tái dùng buffer GPU: buffer bền, chỉ ghi khoảng đổi | E-P1 | C: `gpu/batch.rs`, `gpu/draw.rs` | 1,5 | sonnet-impl → **opus-review** | `buffers_created` không tăng ở khung đứng yên; `bytes_uploaded` ≤ phần đổi |

### 7.5 Phase 4 — damage (engine)

| WP | Nội dung | Phụ thuộc | Tệp | Ước lượng | Vai | Hoàn thành khi |
|---|---|---|---|---|---|---|
| E-D1 | `Primitive::Segment`, `iter_flat`, bản ghi khung, diff, biên pixel; **chỉ báo** damage qua `FrameStats` (chưa đổi cách vẽ); đếm viewport lồng | R0-PROFILE | C: `display_list.rs`, mới `damage.rs`; n: `gpu/draw.rs`, `lib.rs` | 2 | sonnet-impl → **opus-review** | Test CPU tất định cho bảng QĐ-8 (thêm, xoá, đổi, đổi thứ tự, lồng, clip). `damage_px` khớp kỳ vọng |
| E-D2 | Gộp vùng (K, ngưỡng) | E-D1 | n: `damage.rs` | 1 | sonnet-impl → sonnet-review | Tất định; K và ngưỡng chọn bằng bench, ghi số |
| E-D3 | Texture `R`, vẽ một phần, chép/blit, `present_with_damage`, cờ opt-in cửa sổ/offscreen | E-D2 | C: `gpu/surface.rs`, `gpu/draw.rs`; n: `gpu/pipeline.rs` (pipeline ghi đè), `offscreen.rs`, `runtime/event.rs` (`WindowConfig`), `platform/mod.rs` | 2,5 | sonnet-impl → **opus-review** | Oracle ảnh `max_channel_diff == Some(0)` trên lavapipe qua fuzz nhiều khung (một dòng `GPU_TESTS`). Trên RTX 5060 (có giám sát): p50/p95/p99 của terminal gõ phím và Settings hover, bật/tắt cờ, ghi số |
| E-D4 | Chọn một phần hay toàn khung theo ngưỡng diện tích | E-D3, số đo | n: `damage.rs` | 1 | sonnet-impl → sonnet-review | Ngưỡng là hằng có số đo đi kèm; cả hai nhánh có oracle |
| E-D5 | Khôi phục: mất/lỗi thời bề mặt, đổi cỡ, mất device, thả `R` khi áp lực | E-D3, R0-MEM | n: `gpu/surface.rs`, `gpu/recovery.rs` | 1 | sonnet-impl → **opus-review** | Test mô phỏng như `platform/mod.rs:908-…`; sau sự cố khung kế tiếp là toàn khung |

### 7.6 Phase 5 — compositor (sau Beta; chỉ khi số đo đòi)

E-C1 cây lớp giữ lại; E-C2 pool texture gắn danh tính (cả viewport); E-C3 nâng lớp thích ứng (chi phí cache < chi phí vẽ lại); E-C4 biến đổi/độ mờ (nguồn sinh bit `COMPOSITE`); E-C5 lập lịch hoạt ảnh; E-C6 thu hồi lớp theo sổ cái. Mỗi WP cần ADR con trước khi giao. Không ước lượng ở đây.

### 7.7 Va chạm tệp với các WP đang chạy

**macon-ui** (cột U6…U8b lấy từ [WPS-UI] bảng va chạm):

| Tệp | U6 | U7 | U-CANVAS | U-LIST | U-TABS/U-OVERLAY | U8b | WP của ADR này |
|---|---|---|---|---|---|---|---|
| `invalidation.rs` (mới) | n¹ | n¹ | n¹ | n¹ | n¹ | n¹ | U-R2a **C**; U-R4, U-P2 n |
| `runtime.rs` | **C** | | | n | n | n | U-R1 **C**; U-R2, U-R3, U-R4 n |
| `app.rs` | n | n | | | | n | U-R1 **C**; U-R2, U-R3, U-R4, U-STATS n |
| `components.rs` | n | n | n | n | n | n | U-R4 n |
| `layouts.rs` | | n | n | n | n | n | U-L1, U-L2 **C**; U-L3 n |
| `paint.rs` | n | n | n | n | n | n | U-P1 **C**; U-P2 n |
| `dispatch.rs` | **C** | n | n | n | n | n | U-R3 n |
| `widgets/*` | | C | C | C | C | C | U-P1 n (segment theo vai trò) |

¹ Sau khi U-R2a merge, mỗi WP thêm biến thể hoặc trường phải thêm nhánh `classify`. Xung đột kiểu "cả hai cùng thêm", PM giải khi rebase.

**Thứ tự giao macon-ui:** U-R2a ngay sau U4 (song song U6/U7). U-R1..R4 sau khi U6, U7 vào `main` ([kế hoạch] 9.7). U-L* sau U7 (cuộn). U-P* sau U-LIST/U-TABS/U-OVERLAY nếu chúng đang mở, vì `paint.rs` bị sửa nhiều.

**Engine** (các nhánh đang có trên `origin`: `feat/e-txt2-system-fonts`, `feat/e-headless-input`, `perf/e-perf-txt-layout-cache` (#87); trạng thái chưa kiểm):
- `text/cache.rs`: #87, E-TXT3+ (ADR 0016) và R0-MEM ⇒ R0-MEM **sau** #87 và trước hoặc sau PR-T3c tuỳ lịch E-TXT3+.
- `runtime/context.rs`, `runtime/loop_state.rs`, `platform/mod.rs`, `headless.rs`: E-TXT1/2/4/5, E-HEADLESS-INPUT (ADR 0016 mục 7) với R0-PROFILE, R0-MEM, E-D3 ⇒ chỉ thêm phương thức và trường lệnh; rebase tuần tự, không song song hai WP cùng sửa `Commands`.
- `gpu/draw.rs`, `gpu/surface.rs`: R0-PROFILE → E-D1 → E-D3 → E-P1 → E-P2 phải **tuần tự** (cùng hàm `draw_layer`).

---

## 8. Hệ quả

### 8.1 Thay đổi API công khai

- **macon-ui:** thêm `Invalidation`, `UiFrameStats`, `UiApp::frame_stats`, `Canvas::paint_key`, `Element::lazy` (có điều kiện).
- **Engine:** thêm `SegmentKey`, `SegmentPrimitive`, `Primitive::Segment`, `DisplayList::{push_segment, iter_flat}`, `FrameStats`, `ProfileLevel`, `MemoryProfile`, `CacheKind`, `CacheHandle`, `MemoryPressure`, `MemoryStats`, `PlatformEvent::MemoryPressure`, các phương thức `Context` ở mục 4, `OffscreenConfig::{with_profile_level, with_retained_target}`, `WindowConfig::with_damage_rendering`, `OffscreenRenderer::last_frame_stats`.
- **Phá:** không có (mục 5).
- **Đổi hành vi:** `Primitive::Segment` với mã duyệt list; đếm viewport lồng; damage rendering khi bật (VRAM `R`, chép thêm một lần).

### 8.2 Rủi ro

- **R-1** Thiếu một phụ thuộc vẽ hoặc layout ⇒ UI cũ trên màn hình. Giảm: oracle và fuzz là điều kiện hoàn thành; danh sách phụ thuộc đóng (QĐ-3.4).
- **R-2** Pixel vẽ một phần lệch vẽ toàn khung trên driver thật dù bằng trên lavapipe. Giảm: oracle chạy cả trên RTX 5060 có giám sát; cờ opt-in.
- **R-3** Chép `R` mỗi khung tốn băng thông, có thể ăn hết lợi ích ở cửa sổ 4K. **Chưa đo.** Giảm: E-D4 có nhánh toàn khung; số R0.
- **R-4** `Arc<DisplayList>` cho mỗi node làm tăng cấp phát khi cây đổi nhiều. **Chưa đo.** Giảm: segment theo vai trò hoặc ranh giới, không bắt buộc mỗi node một segment (U-P1 đo).
- **R-5** Ước lượng byte sai ⇒ hạn mức vô nghĩa. Giảm: QĐ-13, sai số ghi số thật.
- **R-6** `view` O(N) vẫn là trần cho app Elm lớn; memo cần `deps` đúng. Giảm: U-R4 chỉ khi có số; chế độ debug so `build`.
- **R-7** Va chạm tệp kéo dài các WP UI đang chạy. Giảm: chỉ U-R2a đi sớm; phần còn lại sau U6/U7.
- **R-8** Timestamp không có trên một số adapter (gồm có thể lavapipe) ⇒ thiếu số GPU. Giảm: `gpu_ns = None`, không cổng theo thời gian.
- **R-9** Khóa segment băm 64 bit có thể trùng. Xác suất nhỏ nhưng khác 0. Giảm: engine phát hiện trùng trong một mức thì vẽ toàn khung và đếm (QĐ-8).

---

## 9. Câu hỏi MỞ cho chủ dự án

> Các câu dưới đây cần **lời chủ dự án**. WP liên quan không merge phần phụ thuộc trước khi có câu trả lời.

1. **Q1 (chặn U-R2a)** Duyệt hợp đồng QĐ-1..QĐ-6 (bitset 4 bit, bảng phân loại, lan truyền, định danh, không đổi `Ui`, điều khoản H1–H8). Cho U-R2a merge **trước** U6/U7 (ngoại lệ ở [kế hoạch] 9.7)?
2. **Q2** Quy tắc "chưa bỏ qua `draw`" (ui@main `runtime.rs:17-18`) có áp cho engine không. Khi damage rỗng: (a) vẫn chép `R` và present (khuyến nghị) hay (b) bỏ present?
3. **Q3** Brief R0-BENCH có gồm `UiFrameStats` (bộ đếm và thời gian 4 pha UI) không. Nếu không, tách WP **U-STATS**?
4. **Q4** Xin `TIMESTAMP_QUERY` cho **mọi** cửa sổ khi adapter có, hay chỉ khi bật profiling từ lúc khởi động (biến môi trường)?
5. **Q5** Chấp nhận đổi hành vi "list có `Primitive::Segment`" với mã duyệt `DisplayList` (golden dump của macon-ui), với điều kiện `iter_flat` có trước?
6. **Q6** Có xem lại quy tắc "mọi sự kiện chuyển tới app đều đặt `dirty`" (ui@U6 `app.rs:611-613`, đổi hành vi) sau khi R0-BENCH có số `view_calls` không?
7. **Q7** Phụ thuộc mới cho đo và fuzz: (a) không thêm gì (xorshift tự viết; đo RSS) — khuyến nghị; hay (b) cho phép dev-dependency (`proptest`, một crate đếm cấp phát), phải đổi `Cargo.toml`, `Cargo.lock`, `deny.toml`?
8. **Q8** Khi cửa sổ ẩn: hạ hạn mức GPU Layer về **0** (thả `R` và lớp; hiện lại thì vẽ toàn khung) hay về mức LowMemory?
9. **Q9** Damage rendering: opt-in ở Alpha (mặc định tắt) và bật mặc định ở Beta sau khi có số trên RTX 5060 — đồng ý?
10. **Q10** Điểm quyết D1 (QĐ-17): PM quyết theo số R0 và báo lại, hay chủ dự án duyệt từng lần?
11. **Q11** Profile mặc định `Balanced`; trần cache chữ giữ 32 MiB tới khi R0-MEM có kế toán thật (QĐ-13) — đồng ý?
12. **Q12** Lịch dùng máy dev RTX 5060 cho các phép đo có giám sát (R0-PROFILE, E-D3, R0-BENCH): ai chạy, khi nào?
13. **Q13** Số hiệu 0017 cho ADR này; 0015 vẫn giữ chỗ cho G3 (`docs/adr/README.md`).

---

## Chưa kiểm chứng

- Vẽ lại vùng trên `R` cho pixel trùng khít với vẽ toàn khung (QĐ-10): suy từ mã, chưa chạy. Chưa thử trên lavapipe, chưa thử trên RTX 5060.
- Biên quad glyph có phủ hết phần chữ tràn (nghiêng giả, dấu tiếng Việt chồng tầng) hay không.
- `SurfaceCapabilities::usages` trên Windows/RTX 5060 và lavapipe có `COPY_DST` không (quyết chép hay blit).
- lavapipe có `TIMESTAMP_QUERY` không. wgpu 31 có API nào cho "buffer age" không: đã tìm `damage` trong mã wgpu/wgpu-hal 31.0.1, chưa đọc hết API bề mặt.
- `present_with_damage` có tác dụng thật trên driver Vulkan của RTX 5060 (incremental present) không. DX12 bỏ qua (đọc mã).
- Chi phí băng thông của lần chép `R` → swapchain; chi phí `Arc<DisplayList>` theo node; chi phí `classify` O(N): **chưa đo**.
- Cách đo VRAM thật trên Windows (công cụ, độ tin cậy).
- Sai số thật của ước lượng cache chữ #87 trên font khác Be Vietnam Pro.
- Trạng thái thật của các nhánh engine đang mở (E-TXT2, E-HEADLESS-INPUT, #87) và lịch merge của chúng.
- Nhánh U6 (`2e3652c`) chỉ có ở worktree cục bộ. Số dòng của U6 có thể đổi khi nhánh được đẩy hoặc rebase lên U5 mới.
- Phạm vi của U7, U-CANVAS, U-LIST, U-TABS, U-OVERLAY lấy từ [WPS-UI], chưa có mã để đối chiếu.

## Lịch sử

- 2026-12-13: Đề xuất (R0-ADR), soạn trên engine `3aee827`, macon-ui `f0bc57f` cùng các nhánh U4/U5/U6 ghi ở đầu tài liệu, theo [kế hoạch] (gồm mục 9 "Chỉnh của PM").
