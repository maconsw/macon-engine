# ADR 0017 — Retained UI và Incremental Rendering

- **Trạng thái:** Chấp nhận (2026-12-13, chủ dự án trả lời Q1-Q13; xem 9.1)
- **Sửa đổi:** đồng bộ với ADR 0015 mục 9.2, điểm 1–6 (PR #92; chủ dự án duyệt 2026-12-14 qua Q10 và Q13 **của ADR 0015**). ADR 0015 là văn bản ghi nhận thay đổi; mỗi chỗ sửa trong tài liệu này có dòng trỏ "sửa bởi ADR 0015 mục 9.2, điểm …". Chỗ sửa: QĐ-8, QĐ-9, QĐ-9.1, QĐ-9.2, QĐ-10, QĐ-11, QĐ-12, QĐ-12.3, bảng tóm tắt, 7.5, 7.6, "Chưa kiểm chứng". Bổ sung QĐ-8 theo ADR 0019 mục 11, M-9 (chủ dự án chấp nhận 2026-12-14): damage của lớp và hiệu ứng; chỗ sửa có dòng trỏ "sửa bởi ADR 0019, M-9". Xem "Lịch sử sửa".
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
    - **ui@main `9b7b025`** (bản sửa 2026-12-13, đã có U4/U5): chỉ dùng cho nghĩa của `UiCx::{invalidate, request_redraw, request_redraw_after, set_timer_after}` ở QĐ-5, QĐ-6.1.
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
| QĐ-2 | Thuộc tính → bit | Bảng phân loại; `classify` với `match` đầy đủ; canvas: `paint_key` là cách **duy nhất** do app ép painter chạy lại (bảng kích hoạt H2) | Không | Không | **Có** | U-R2a, U-CANVAS |
| QĐ-3 | Lan truyền | Lên có cắt sớm theo kích thước; xuống theo ràng buộc; phụ thuộc khai báo (nền, focus, clip, font, theme) | Không | Không | **Có** (quy tắc) | U-R3, U-L3 |
| QĐ-4 | Định danh | Giữ `WidgetId` và quy tắc 1–6; `NodeId` nội bộ; `SegmentKey` từ `WidgetId` | Không | Không | **Có** | U-R1 |
| QĐ-5 | Elm và memoization | Giữ `Ui::view(&self)`; diff sau `view` trước; `Element::lazy` cộng thêm, chỉ khi số đo đòi | Không | Không | Phần "không đổi `Ui`" | U-R2, U-R4 |
| QĐ-6 | Chốt trước / làm sau | Bảng mục 3.A.6 | — | — | — | — |
| QĐ-7 | Dữ liệu UI → engine | Vẫn gửi cả `DisplayList`; thêm `Primitive::Segment { key, Arc<DisplayList> }` | Không (cộng thêm) | **Có** với mã duyệt `DisplayList` | Không | E-D1 |
| QĐ-8 | Tính damage | Engine diff theo segment; biên từ quad đã phát; cũ ∪ mới; rơi về toàn khung; cộng damage do revision texture và do thử lại chất lượng hiệu ứng (ADR 0015 mục 9.2, điểm 1, 6) | Không | Không | Không | E-D1, E-D2 |
| QĐ-9 | Target bền vững | Ba đường vẽ: **trực tiếp** lên swapchain (như hôm nay), **toàn khung lên `R`** + chép, **một phần lên `R`** + chép; máy trạng thái `R` (Vắng/Cũ/Hợp lệ); ngưỡng chọn đường do benchmark 1/5/25/50/100 % chốt; `R` là `SceneTarget` dùng chung với backdrop, khung có backdrop không đi D trừ phương án lùi (ADR 0015 mục 9.2, điểm 2) | Không | **Có** (VRAM, opt-in) | Không | E-D3, E-D4, E-D5 |
| QĐ-10 | Chữ, viewport, blending | Trộn tuyến tính giữ nguyên; viewport là khối nguyên; atlas reset thì vẽ toàn khung; MSAA bật ⇒ không đi P tới khi oracle qua (ADR 0015 mục 9.2, điểm 5) | Không | Nhỏ (đếm viewport lồng) | Không | E-D1, E-D3 |
| QĐ-11 | Hợp đồng `draw`/present | Giữ nguyên; damage rỗng vẫn present **— chủ dự án quyết** | Không | Không | Không | E-D3 |
| QĐ-12 | Dịch vụ kế toán bộ nhớ | `MemoryLedger` ở engine; **đặt trước khi cấp phát** (`try_reserve`), chủ cache tự đuổi rồi hỏi lại, hết chỗ thì rơi về đường không cache; handle sở hữu duy nhất, trùng tên bị từ chối, hạn mức chia theo trọng số có sàn; 3 profile; `GpuLayer` gồm các texture cache engine giữ qua khung, trừ atlas (ADR 0015 mục 9.2, điểm 3) | Không | Không | Không | R0-MEM |
| QĐ-13 | Cache chữ (#87) | Giữ 32 MiB tới khi có kế toán thật và số đo | Không | Không | Không | R0-MEM |
| QĐ-14 | Profiler | `FrameStats` (engine) + `UiFrameStats` (UI), nối bằng `frame_attempt_id` do engine cấp; `presented_frame_id` riêng; `outcome` cho mỗi lần thử; bộ đếm luôn bật, thời gian theo mức | Không | Không | Không | R0-PROFILE, R0-BENCH |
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
| Canvas (U-CANVAS): painter là `Callback` | `PAINT` **đúng khi** một hàng của bảng kích hoạt H2 (QĐ-6) xảy ra; ngoài bảng đó painter **không** chạy lại | `Callback` so địa chỉ (1.5) nên không dùng `PartialEq` để biết "không đổi" được. Painter khác mà `paint_key` giữ nguyên là lỗi của app |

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

**Lưu ý đo được ngay:** U6 đặt `dirty` cho **mọi** sự kiện chuyển tới app (ui@U6 `app.rs:611-613`). Ví dụ `Woken` từ PTY của terminal sẽ chạy `view` mỗi lần. R0-BENCH phải đếm `view_calls`. Đổi quy tắc này (app tự gọi `UiCx::invalidate()`, nghĩa hiện có: "dựng lại `view` ở khung kế tiếp", ui@main `9b7b025` `app.rs:173-176`) là **đổi hành vi** và không quyết ở ADR này (Q6). `UiCx::invalidate()` **không** phải cơ chế vẽ lại canvas (H2).

#### QĐ-6 — Chốt trước và làm sau

**Phải chốt trước khi U6, U7, U-CANVAS, U-LIST, U-TABS, U-OVERLAY, U8b merge** (rẻ; tránh làm lại):

| # | Điều khoản | WP bị ràng buộc | Vì sao phải sớm |
|---|---|---|---|
| H1 | `invalidation.rs` có `Invalidation` và `classify` với `match`/destructuring đầy đủ (QĐ-1, QĐ-2) | Mọi WP thêm biến thể hoặc trường | Biến thể thêm sau mà chưa phân loại thì phải mở lại từng widget |
| H2 | Canvas **không** được hứa "painter được gọi mỗi khung". Painter chạy lại **đúng và chỉ** theo bảng kích hoạt ở QĐ-6.1. Cách **duy nhất** để app ép chạy lại là đổi `paint_key`. Rustdoc nói rõ từ bản đầu | U-CANVAS | App terminal đọc thời gian trong painter (nhấp nháy con trỏ) sẽ dựa vào hành vi "gọi mỗi khung"; đổi về sau là **đổi hành vi** |
| H3 | Paint **phân rã theo node**: lệnh của một node chỉ phụ thuộc thuộc tính của nó, `LayoutNode` của nó, `WidgetState` của nó, `PaintInput` và các phụ thuộc khai ở QĐ-3.4. Không đọc state của anh em | U7 (thanh cuộn), U-LIST, U-TABS, U-OVERLAY | Phụ thuộc ngầm sẽ phá bất biến QĐ-3.7 |
| H4 | Lớp vẽ ngoài thứ tự cây (vòng focus, thanh cuộn, scrim, popup) phát thành **segment riêng có vai trò** (QĐ-4) | U4 (đã có vòng focus), U7, U-OVERLAY | Để damage của chúng không kéo cả cây |
| H5 | State widget chỉ được đổi qua setter `pub(crate)` trả `bool` "có đổi". Mẫu đã có: `set_focus`, `set_hover` (ui@U6 `runtime.rs:373-412`). Setter đánh dấu bit. Trường mới của `WidgetState` (U-LIST `active_item`) phải có hàng trong bảng QĐ-2 | U6, U7, U-LIST | `state_mut` công khai (ui@U6 `runtime.rs:347-350`) đổi state mà runtime không biết |
| H6 | Mục danh sách, tab, hàng terminal có `key` (QĐ-4) | U-LIST, U-TABS, app terminal | Trượt id theo vị trí làm mất cache |
| H7 | Phương thức mới của `UiHost` (trait công khai) **phải có cài đặt mặc định** | Mọi WP | Thêm phương thức bắt buộc là phá |
| H8 | `view` và painter là hàm thuần; không I/O, không đọc đồng hồ, không đọc trạng thái chia sẻ ngoài giá trị đã bắt khi dựng `view` | Đã là hợp đồng (ui@U6 `runtime.rs:167-169`); nhắc lại cho painter | — |

**Làm sau** (theo thứ tự ở mục 7): arena `NodeId` và bỏ clone runtime (U-R1); tích hợp `classify` (U-R2); cờ bẩn và lan truyền (U-R3); `Element::lazy` (U-R4); cache layout (U-L1..L3); cache paint và segment (U-P1, U-P2); mọi phần engine.

#### QĐ-6.1 — Hợp đồng canvas (H2, chốt một lần)

**Câu trả lời:** khi `paint_key`, rect, scale, theme, thế hệ chữ, focus/hover/pressed của canvas đều không đổi và canvas không vừa được thêm/reset, painter **không** chạy lại. Lệnh vẽ của khung trước được dùng lại nguyên (khi có U-P1: cùng `Arc<DisplayList>`).

**Bảng kích hoạt** (đóng; thêm hàng phải sửa ADR này). Painter chạy lại ở khung dựng tiếp theo khi **ít nhất một** hàng đúng:

| # | Điều kiện (so với lần painter chạy gần nhất của cùng `WidgetId`) | Nguồn |
|---|---|---|
| K1 | Canvas mới xuất hiện, hoặc bị reset (đổi loại, quy tắc 5) | Reconcile (`STRUCTURE`) |
| K2 | `paint_key` khác | `classify` (QĐ-2) |
| K3 | `LayoutNode.rect` của canvas khác | Layout ⇒ Paint (QĐ-3.3) |
| K4 | `scale_factor` khác | QĐ-2 (toàn cây) |
| K5 | Theme khác | QĐ-2 (toàn cây) |
| K6 | Thế hệ chữ khác (`Context::text_generation`) | QĐ-3.4 |
| K7 | `WidgetState` của canvas đổi ở `focused`, `hovered`, `pressed` | `classify_state` (H5) |
| K8 | Đường toàn bộ chạy (oracle, test, hoặc cờ nội bộ tắt incremental) | QĐ-16.1. H8 bảo đảm kết quả trùng |

**Không** kích hoạt: `Callback` mới (luôn khác địa chỉ, 1.5); `UiCx::invalidate()` hay `UiCx::request_redraw()` khi `view` dựng lại ra cùng `paint_key`; thời gian trôi; dữ liệu chia sẻ (`Arc<Mutex<…>>`) đổi.

**API cuối:**
- `Canvas::paint_key(self, key: u64) -> Self`. Mặc định (không gọi) là `0`.
- Không thêm `cx.invalidate(widget_id)`, không thêm "epoch vô hiệu hoá" cho canvas.
- `UiCx::invalidate()` giữ nghĩa hiện có (đánh dấu `view` dựng lại, ui@main `9b7b025` `app.rs:173-176`). Nó chỉ làm painter chạy lại **gián tiếp**: khi `view` mới phát `paint_key` khác.

**Vì sao chỉ `paint_key` (đơn giản hơn epoch):**
1. **Không tiết kiệm được gì hôm nay.** Mọi đường app xin khung đều đã đặt `dirty`: `request_redraw` và `request_redraw_after` (ui@main `app.rs:149-160`), và mọi sự kiện chuyển tới app (QĐ-5, ui@U6 `app.rs:611-613`). Sự kiện hẹn giờ của nhấp nháy tới app qua `set_timer_after` → `on_platform_event` (ui@main `app.rs:163-166`), nên `view` chạy **dù có epoch hay không**. Epoch chỉ có lợi khi Q6 đổi quy tắc `dirty`.
2. **Giữ H8.** Epoch chỉ có ích khi painter đọc thứ mà `view` không thấy (đồng hồ, bộ đệm chia sẻ). Đó chính là điều H8 cấm. Với `paint_key`, mọi đầu vào của painter đều đi qua `view`, nên oracle QĐ-3.7 so được.
3. **Thêm sau không phá.** Nếu Q6 đổi và R0-BENCH cho thấy `view` đáng kể ở kịch bản nhấp nháy, một nguồn kích hoạt mới (ví dụ `UiCx::repaint(handle)`) là **cộng thêm**: thêm một hàng vào bảng trên, app cũ không đổi hành vi. Việc đó cần sửa ADR.

**Mẫu cho nhấp nháy con trỏ terminal** (ghi vào rustdoc `Canvas`):
- App giữ `cursor_on: bool` và `grid_generation: u64` trong state.
- Hẹn giờ bằng `cx.set_timer_after(BLINK)`. Ở `on_platform_event(Timer(id))`: lật `cursor_on`, gọi `cx.request_redraw()`, hẹn lại.
- `view` phát `Canvas::new(painter).paint_key(hash(grid_generation, cursor_on))`. Painter đọc `cursor_on` từ giá trị đã bắt, không đọc đồng hồ.

**Test chấp nhận (thuộc U-CANVAS; cần bộ đếm `painter_calls` của `UiFrameStats`):**
- **T-C1 (đứng yên):** sau khung đầu, 10 khung `RedrawRequested` không đổi gì ⇒ `painter_calls = 0` mỗi khung.
- **T-C2 (nhấp nháy):** bắn `Timer` của nhấp nháy trên `FakeHost` ⇒ đúng một khung với `painter_calls = 1`. Khi có U-R3: thêm `nodes_laid_out = 0`. Khi có E-D1: `damage_px ≤` diện tích rect canvas cộng nới.
- **T-C3 (không hứa mỗi khung):** painter có biến đếm bên ngoài; `paint_key` cố định, gọi `cx.request_redraw()` 5 lần ⇒ painter không chạy thêm lần nào. Test này khoá hành vi H2.
- **T-C4 (bảng kích hoạt):** mỗi hàng K1–K7 có một test làm đúng điều kiện đó ⇒ `painter_calls = 1`. Đổi một thứ ngoài bảng (painter mới, `paint_key` giữ nguyên) ⇒ `painter_calls = 0`.
- **T-C5 (oracle):** fuzz QĐ-16.2 có bước "đổi `paint_key`" và "nhấp nháy"; incremental == đường toàn bộ (K8).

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
  - màu xoá, cỡ vật lý, scale, thế hệ atlas, thế hệ chữ, và cờ "khung trước có bỏ primitive vì ngân sách";
  - cho mỗi quad ảnh đã phát: `(TextureHandle, content_revision, biên pixel)`, kèm chỉ mục ngược `handle → các biên` (sửa bởi ADR 0015 mục 9.2, điểm 1; ADR 0015 QĐ-13). Áp khi có `Primitive::Image` (ADR 0013 QĐ-7);
  - cho mỗi segment/phần tử hiệu ứng: chất lượng thực tế `quality_used ∈ { Full, Reduced(bậc), Fallback(loại), Skipped }`. Phần tử có `quality_used ≠ Full` là **thiếu chất lượng** (`deficient`) (sửa bởi ADR 0015 mục 9.2, điểm 6; ADR 0015 QĐ-15).
- **Diff theo mức:**
  - Segment cùng con trỏ hoặc bằng nhau thì bỏ qua cả nhánh (trừ damage do tài nguyên và damage do thử lại chất lượng, dưới).
  - Segment khác thì so các segment con theo khóa. Primitive rời (không trong segment con) của nhánh đó được so như một nhóm vô danh; khác thì vùng hỏng = biên cũ ∪ biên mới của nhóm.
  - Segment chỉ có ở khung trước thì vùng hỏng là biên cũ; chỉ có ở khung này thì là biên mới.
  - Thứ tự khóa đổi: mọi segment nằm giữa vị trí cũ và mới mà chồng lên nhau đều bị tính (thận trọng).
- **Damage do tài nguyên** (sửa bởi ADR 0015 mục 9.2, điểm 1): `update_texture` giữ nguyên `TextureHandle` và ứng dụng có thể giữ nguyên `Arc<DisplayList>`, nên diff theo segment không thấy đổi. Đầu khung, engine lấy tập handle có `content_revision` đổi kể từ khung trước và cộng các biên đã ghi của chúng vào damage, **kể cả khi** segment chứa chúng được diff là không đổi. Chi phí O(số handle đổi + số quad của chúng), không phụ thuộc kích thước list.
  - Khi nào revision tăng (thao tác được nhận, `Failed` bất đồng bộ, `destroy_texture`, `render_to_texture`): ADR 0015 QĐ-13, dựa trên bảng trạng thái và revision của ADR 0013.
  - Hệ quả: ảnh đang hiển thị có revision đổi ⇒ `a > 0`, nên khung không đi đường C với pixel cũ.
  - Ảnh nằm trong viewport: viewport là khối nguyên (QĐ-10), nên revision đổi ⇒ hỏng cả rect viewport.
- **Damage do thử lại chất lượng** (sửa bởi ADR 0015 mục 9.2, điểm 6): phần tử `deficient` **không** được coi là đã đạt chất lượng. Khi nó **đến hạn thử lại**, bounds của nó được cộng vào damage (backdrop: vẽ toàn khung, xem "Vẽ toàn khung khi"). Đến hạn khi: (a) `budget_generation` đổi và ước tính chi phí `Full` của phần tử vừa chỗ trống của ngân sách; hoặc (b) quá hạn `T_RETRY` tính theo **đồng hồ**, không theo số khung. Chưa đến hạn và không có damage thì đường C (`a = 0`, khi cờ damage rendering bật, QĐ-9.2) **vẫn dùng được**. Bảng đường vẽ, lịch `T_RETRY`, `N_RETRY_MAX`, khung `QualityRetry` khi cửa sổ đứng yên và luật khoá cache theo chất lượng: ADR 0015 QĐ-15.
- **Biên là biên của quad thật:**
  - rect có viền và vùng khử răng cưa;
  - quad glyph, nên phần chữ tràn khỏi hộp bố cục cũng được tính.
  - Tất cả cắt theo clip tổ tiên, làm tròn ra pixel vật lý nguyên (floor/ceil), nới 1 px.
  - Biên cũ lấy từ bản ghi. Biên mới lấy sau khi dựng instance của nhánh đổi, là việc phải làm dù sao để vẽ.
- **Lớp và hiệu ứng** (sửa bởi ADR 0019, M-9; chủ dự án chấp nhận 2026-12-14: "Damage bounds phải bao gồm toàn bộ vùng ảnh hưởng của chuỗi hiệu ứng"):
  - Biên damage của một phần tử có hiệu ứng là **toàn bộ vùng ảnh hưởng** của chuỗi hiệu ứng, không chỉ biên quad: biên `paint` do hàm `effect_chain_bounds` của ADR 0019 QĐ-12 tính (biên quad thật nới theo lề **cộng dồn** của chuỗi: mờ, bóng, dịch `offset`; gồm cả hình khi lớp có backdrop). Áp cho `Primitive::Layer` và cho hình có bóng ngoài. Không chỗ nào tự cộng lề riêng.
  - `Primitive::Layer` là **khối nguyên** như viewport (QĐ-10): mọi thay đổi trong nội dung, tham số hiệu ứng hay `opacity` của lớp làm hỏng **cả** biên `paint` của lớp; vùng hỏng là biên cũ ∪ biên mới.
  - Cắt theo clip tổ tiên, làm tròn và nới như các biên ở trên. Kích hoạt "vẽ toàn khung" cho khung có backdrop (dưới) giữ nguyên.
- **Vẽ toàn khung khi:**
  - khung đầu tiên;
  - đổi cỡ hoặc scale;
  - đổi màu xoá;
  - atlas glyph vừa reset hoặc tràn;
  - thế hệ chữ đổi;
  - khung trước có primitive bị bỏ vì ngân sách hoặc atlas (vì `R` thiếu nội dung);
  - mất device (`R` Vắng, QĐ-9.1). Bề mặt mất/lỗi thời **không** buộc vẽ toàn khung khi `R` Hợp lệ: chép `R` đã đưa đủ khung vào swapchain mới;
  - khóa trùng trong một mức (đếm vào chẩn đoán);
  - tỷ lệ diện tích damage `a ≥ T_partial` (QĐ-9.2; số do benchmark E-D4 chốt);
  - khung có ít nhất một phần tử backdrop và damage khác rỗng (`a > 0` trước khi xét kích hoạt này) (sửa bởi ADR 0015 mục 9.2, điểm 2a; ADR 0015 QĐ-9). `R` chứa cả tiền cảnh cũ nên vẽ một phần làm backdrop đọc sai thứ tự ghép. Khung có backdrop và `a = 0` đi C **chỉ khi cờ damage rendering bật** (và `R` Hợp lệ, Q2 chọn (a)); cờ tắt thì bộ chọn QĐ-9.2 trả F trước khi xét C. Điều kiện để bật vẽ một phần cho backdrop: ADR 0015 QĐ-9.
- "Vẽ toàn khung" ở đây chỉ nói **phạm vi**. Vẽ thẳng lên swapchain hay vẽ lên `R` rồi chép do QĐ-9.2 chọn.
- **Gộp vùng (E-D2):** gộp thành nhiều nhất K hình chữ nhật. Hai vùng gộp khi phần thừa của hình bao nhỏ hơn **hoặc bằng** ngưỡng (`<=`, theo % diện tích hình bao). **Ngưỡng áp cho từng bước gộp**, so với hình bao của hai nhóm đang xét (khoảng trống đã lấp ở các bước trước tính như pixel của nhóm); nó **không phải** giới hạn phần diện tích thừa cuối cùng so với pixel đầu vào, nên phần thừa tích luỹ qua nhiều bước không bị chặn bởi 25 %. Khi còn hơn K nhóm, bước kế tiếp gộp cặp có phần thừa tuyệt đối nhỏ nhất, bất kể ngưỡng. Phép gộp tham lam nhận nhiều nhất 32 vùng đầu vào khác nhau; **32 được đếm sau khi kẹp vào khung và khử trùng** (hình rỗng hoặc nằm ngoài khung bị bỏ trước, bản lặp chỉ tính một lần); nhiều hơn thì gộp về một hình bao. K = 8, trần 32 vùng, ngưỡng 25 %.
  - **K = 8 và trần gộp tham lam 32 vùng: giữ** (chủ dự án chốt 2026-12-20, issue #111). Lý do, theo số đo CPU ở `changes/E-D2.md` (mục 2, mục 4 bảng 2): gộp tham lam 64 vùng tốn 77–168 µs p50, vượt ngân sách 0,1 ms; với trần 32, từ 33 vùng trở lên đi thẳng vào một hình bao (dưới 2 µs). K = 16 chỉ giảm phần thừa vừa phải mà gấp đôi số vùng tối đa; K = 4 làm phần thừa tăng rõ. Phương án sau, nếu hình bao của hơn 32 vùng quá lớn (ví dụ hai cụm xa nhau): gộp thô theo lưới ô trước phép gộp tham lam (`changes/E-D2.md` mục 5).
  - **Ngưỡng 25 %: tạm thời, chờ đo.** Chốt bằng benchmark RTX 5060 của E-D4 (issue #111 giữ mở tới khi có số).
- **Phương án loại:**
  - Engine băm mọi primitive để diff không cần segment: tốn O(N) băm mỗi khung và vẫn trượt khi chèn.
  - Diff ở cấp instance GPU: quá muộn, đã trả hết chi phí encode.

#### QĐ-9 — Render target bền vững (E-D3) và khôi phục (E-D5)

| | **(A) Texture `R` riêng; vẽ một phần lên `R`; chép đủ `R` sang swapchain** | (B) Vẽ thẳng lên swapchain với `LoadOp::Load` | (C) Lịch sử damage theo từng ảnh swapchain ("buffer age") |
|---|---|---|---|
| Đúng | Có: `R` là nguồn sự thật | **Sai**: wgpu không hứa giữ nội dung; ảnh swapchain xoay vòng (latency 2, 1.2) | Cần tuổi buffer; không thấy API này trong wgpu 31.0.1 (chưa kiểm hết) |
| Chi phí | +1 texture cỡ cửa sổ; +1 lần chép cả khung **khi đi đường `R`**. Khung damage lớn đi đường trực tiếp, không chép (QĐ-9.2) | Thấp nhất | Không phải chép |
| Khuyến nghị | **Chọn**, kèm đường trực tiếp | Loại ([kế hoạch] Phase 4 cấm) | Loại |

**Ba đường vẽ** (mọi đường đều đưa **đủ** khung vào swapchain):

| Đường | Làm gì | Chép `R` → swapchain? | Điều kiện | `R` sau khung |
|---|---|---|---|---|
| **D — trực tiếp** | Vẽ cả list thẳng lên texture swapchain, `LoadOp::Clear`. Đây là đường **hôm nay** (`gpu/surface.rs:240-246`, `gpu/draw.rs:111`) | Không | Cờ tắt và khung không có pass đọc cảnh; hoặc damage lớn kéo dài (trừ khung có backdrop); hoặc không có `R` cho khung (thiếu ngân sách, khung đổi cỡ): khung có backdrop thì backdrop dùng phương án lùi (ADR 0015 QĐ-9) | Có texture thì thành **Cũ** |
| **F — toàn khung lên `R`** | Vẽ cả list lên `R`, `LoadOp::Clear`, rồi chép | Có | Cần "gieo" lại `R`: `R` Vắng/Cũ, hoặc damage lớn chưa kéo dài; khung có backdrop và `a > 0`; cờ tắt nhưng khung có pass đọc cảnh; MSAA bật và `a > 0` (QĐ-10) | **Hợp lệ** |
| **P — một phần lên `R`** | Vẽ các vùng hỏng lên `R`, `LoadOp::Load`, rồi chép | Có | `R` Hợp lệ, `0 < a < T_partial`, khung không có backdrop và MSAA tắt | **Hợp lệ** |
| **C — chỉ chép** | Không vẽ; chép `R` | Có | Cờ damage rendering **bật**, `R` Hợp lệ và `a = 0`, chỉ khi Q2 chọn (a). Cờ tắt thì khung có backdrop đi F, không đi C (QĐ-9.2) | **Hợp lệ** |

`a` = `damage_px_merged` / (rộng × cao vật lý), tính sau khi gộp vùng (E-D2): diện tích hợp các hình đã gộp, không phải `damage_px` (hợp trước gộp) (chủ dự án duyệt 2026-12-17, issue #111). Mọi kích hoạt toàn khung của QĐ-8 cho `a = 1`. `a` đo damage **của nội dung** so với bản ghi QĐ-8 (gồm damage do tài nguyên và do thử lại chất lượng); trạng thái của `R` không làm đổi `a`.

Các đường D/F/P/C ở đây và quy tắc bên dưới có sửa đổi của ADR 0015 mục 9.2, điểm 2 và 5 (backdrop, MSAA). Trong tài liệu này, "pass đọc cảnh" là pass của phần tử backdrop đọc `R` (ADR 0015 QĐ-9).

#### QĐ-9.1 — Trạng thái của `R`

- **Vắng:** không có texture, không giữ byte nào trong sổ cái.
- **Cũ:** có texture, nhưng nội dung không khớp bản ghi khung trước của QĐ-8. Khung kế tiếp không được đi P hay C.
- **Hợp lệ:** nội dung `R` bằng ảnh vẽ toàn bộ của list mà bản ghi QĐ-8 đang lưu.

**Khi nào `R` được muốn** (sửa bởi ADR 0015 mục 9.2, điểm 2b; ADR 0015 QĐ-9). `R` cũng là texture cảnh mà backdrop đọc, vì surface không đọc được:
```
R được muốn  ⇔  damage_rendering bật  ∨  khung này (hoặc một trong K_SCENE khung gần nhất) có pass đọc cảnh
R tồn tại    ⇔  R được muốn  ∧  qua trần cứng  ∧  MemoryLedger::try_reserve(GpuLayer, bytes(R)) = Granted
```
`K_SCENE = 60` khung là số đề xuất của ADR 0015, chưa đo, chốt bằng đo; khi cờ tắt còn hạn `T_SCENE = 1 s` của ADR 0015 QĐ-9 (cũng đề xuất, chưa đo), mốc nào đến trước thì áp dụng.

**Thứ tự hai phép kiểm khi tạo `R`** (theo thang tầng của ADR 0015 QĐ-4: trần cứng trước, hạn mức mềm sau): (1) trần cứng `ResourceBudget` (như `viewport_fits`, `gpu/draw.rs:228`); (2) `MemoryLedger::try_reserve(GpuLayer, bytes(R))`. Trần cứng từ chối thì **không** gọi (2), nên sổ cái không có byte nào để trả. Nếu cài đặt đã đặt trước ở sổ cái rồi mới thấy trần cứng từ chối (ví dụ chủ cache đặt trước theo khối, QĐ-12.3 bước 1), thì phải `release(&handle, bytes(R))` **ngay** trong cùng lần xử lý, trước khi đuổi LRU và hỏi lại. Kết quả của nhánh này: `R` vẫn Vắng; `held` của cache `R`, `H_GpuLayer` và `gpu_bytes_held` sau lần thử bằng trước lần thử. Khung đi D như mọi trường hợp `Denied` (QĐ-9.2).

**Quy tắc bỏ `R` (→ Vắng, thả texture, `release` sổ cái):**

| Sự kiện | Vì sao |
|---|---|
| Đổi cỡ vật lý | Texture cỡ cũ vô dụng. Không tạo lại trong khung có đổi cỡ (xem quy tắc quay lại), **trừ** khung có pass đọc cảnh: thử cấp `R` cỡ mới ngay trong khung đó (QĐ-9.2; WP-BACKDROP Q-K13) |
| Đổi định dạng bề mặt | `R` phải cùng định dạng để trộn y hệt (QĐ-10) |
| Mất device | Mất mọi tài nguyên; engine không tự tạo lại device (`runtime/frame.rs:42-44`). **[Chấp nhận 2026-12-23; cửa sổ và headless đã có mã; ADR 0014 9.13]** Cửa sổ và headless tạo bộ vẽ mới (ADR 0014 9.13): `R` của nó bắt đầu ở Vắng |
| Hạn mức `GpuLayer` của `R` tụt dưới `bytes(R)` (áp lực/ẩn theo Q8, đổi profile, cache khác đăng ký: QĐ-12) | Engine là chủ cache `R` nên tự đuổi (QĐ-12.3 bước 2) |
| Trần cứng `ResourceBudget` không còn chỗ | `R` là tối ưu, nên bị thả **trước** khi engine bỏ bất kỳ primitive nào. Khung có pass đọc cảnh: giữ `R` khi còn backdrop đọc nó; hết thì thả bằng một lần dựng lại (ADR 0015 QĐ-4 bước 3) |
| Tắt cờ damage rendering, **và** đã hết `K_SCENE` khung hoặc hết `T_SCENE` kể từ pass đọc cảnh cuối, mốc nào đến trước (sửa bởi ADR 0015 mục 9.2, điểm 2b, và ADR 0015 QĐ-9, sửa 22) | `R` không còn được muốn. Cờ tắt mà còn pass đọc cảnh thì `R` vẫn được muốn và giữ lại |
| Cờ tắt và khung có backdrop chạy gặp OOM thật | Backdrop lùi tới hạn thử lại (ADR 0019 mục 8.2), nên không ai đọc `R` |

**Quy tắc vô hiệu nội dung (→ Cũ, giữ texture):**

| Sự kiện | Vì sao |
|---|---|
| Khung vừa đi đường D | `R` không nhận nội dung mới |
| Lỗi scope (validation, hết bộ nhớ) trong khung có ghi `R`, trừ ca OOM thật ở hàng cuối của bảng "bỏ `R`" | Không biết `R` đã nhận gì |
| Khung có primitive bị bỏ (ngân sách, atlas) hoặc `NeedsRetry(AtlasReset)` | `R` thiếu nội dung |

**Không vô hiệu `R`:**
- Bề mặt mất hoặc lỗi thời: `R` không phụ thuộc swapchain. Khung sau chọn đường theo `a` như thường; chép đưa đủ khung vào swapchain mới. Nếu lần cấu hình lại đổi cỡ hoặc định dạng thì áp hàng tương ứng ở bảng "bỏ `R`".
- Đổi theme, màu xoá, scale/DPI, thế hệ chữ: đây là kích hoạt toàn khung (`a = 1`, QĐ-8), xử lý như mọi khung damage lớn ở QĐ-9.2 (F, hoặc D khi chuỗi đã tới `N` và khung không có backdrop, ADR 0015 mục 9.2, điểm 2c). `R` không cần bỏ.

#### QĐ-9.2 — Chọn đường mỗi khung

```
b ← khung này có pass đọc cảnh (phần tử backdrop)                  (ADR 0015 QĐ-9)
nếu cờ damage rendering tắt và không b         → D
a ← tỷ lệ damage của nội dung (kích hoạt QĐ-8 ⇒ a = 1; b ∧ a > 0 ⇒ a = 1)
nếu a ≥ T_partial: chuỗi_lớn += 1   ngược lại: chuỗi_lớn ← 0
nếu chuỗi_lớn ≥ N và không b                   → D               (damage lớn kéo dài; khung có backdrop không đi D)
nếu R Vắng:
    nếu khung này có đổi cỡ và không b         → D               (không cấp R cho cỡ sắp đổi tiếp)
    nếu b, đã lùi khỏi R và chưa được thử lại  → D               (ADR 0015 QĐ-4 bước 3; backdrop gốc R dùng phương án lùi)
    đặt trước R theo thứ tự (QĐ-9.1): (1) kiểm trần cứng (như `viewport_fits`, `gpu/draw.rs:228`),
                                       (2) try_reserve(GpuLayer, bytes(R))
        (1) từ chối ⇒ không gọi (2); byte đã đặt trước ở sổ cái (nếu có) phải release ngay
        Denied ở (1) hoặc (2) ⇒ đuổi LRU GpuLayer của engine (mục rảnh của pool target chưa dùng khung này) rồi hỏi lại (1)(2) một lần
        vẫn Denied                             → D, đếm direct_no_budget (QĐ-12.3 bước 3);
                                                 R vẫn Vắng, số byte giữ không tăng;
                                                 b ⇒ backdrop dùng phương án lùi, đếm effects_skipped
        (1) và (2) đều qua ⇒ tạo R             → F
nếu R Cũ                                       → F               (gieo lại)
nếu cờ damage rendering tắt (khi đó b)         → F
nếu a ≥ T_partial                              → F               (gồm b ∧ a > 0)
nếu a = 0                                      → C, hoặc bỏ present nếu Q2 chọn (b)
nếu MSAA bật                                   → F               (QĐ-10, tới khi oracle với MSAA qua)
                                               → P
```

Sửa bởi ADR 0015 mục 9.2: điểm 2c (khung có backdrop không đi D, trừ phương án lùi khi không có `R`; cờ tắt và có backdrop ⇒ F), điểm 2b (`R` được muốn khi cờ tắt mà có pass đọc cảnh), điểm 5 (MSAA), điểm 3 (đuổi LRU trên mọi loại target của pool). Cờ tắt và khung **không** có pass đọc cảnh vẫn đi D như trước; nếu `R` còn được giữ vì `K_SCENE` thì `R` thành Cũ (QĐ-9.1) và khung có backdrop kế tiếp đi F.

**Khung đổi cỡ có pass đọc cảnh** (chủ dự án quyết 2026-12-21, WP-BACKDROP Q-K13; trước đây mọi khung đổi cỡ có `R` Vắng đều đi D): **thử** cấp `R` đúng cỡ mới theo thứ tự ở trên; được thì đi F, không đủ ngân sách thì D và backdrop dùng phương án lùi như mọi khung thiếu `R`. Không chờ GPU (không `poll`, không chờ hàng đợi thêm so với khung đổi cỡ hôm nay) và không được làm nặng thêm #154. Khung không có pass đọc cảnh giữ đường D.

**Quay lại dùng `R`:**
- Sau chuỗi damage lớn: khung đầu tiên có `a < T_partial` đi F (gieo lại `R`), các khung sau đi P/C.
- Sau đổi cỡ: khung đầu tiên **không** đổi cỡ thì cấp `R` mới và đi F (khung có pass đọc cảnh cấp ngay khi đang đổi cỡ, gạch trên).
- Sau `direct_no_budget`: mỗi khung có `R` Vắng hỏi lại `try_reserve` (O(1), QĐ-12). Granted thì đi F. Không thêm hằng chờ: khi đã `Granted`, `R` giữ byte của mình và chỉ mất chúng khi hạn mức giảm (đổi profile, áp lực, đăng ký cache mới). Đó là sự kiện rời rạc, không theo khung, nên F/D không dao động mỗi khung. Ngoại lệ: khung có pass đọc cảnh đã lùi khỏi `R` vì primitive thiếu chỗ thì chỉ hỏi lại khi `budget_generation` đổi hoặc tới `T_RETRY` (ADR 0015 QĐ-4 bước 3).
- Mỗi khung đi D, F, P, C đều ghi vào `FrameStats::render_path` (QĐ-14) và bộ đếm tương ứng. Đây là bộ đếm tất định cho test.

**`T_partial` và `N` chỉ được chốt bằng số đo** (tiêu chí nghiệm thu, không có số mặc định đoán trước):
- **Benchmark bắt buộc** (R0-PROFILE đo phần chép; E-D4 đo đủ ma trận; mô tả ở 7.5):
  - So **D** với **F** (vẽ lên `R` + chép) và **P** (vẽ vùng lên `R` + chép).
  - Tỷ lệ damage **1, 5, 25, 50, 100 %** diện tích khung, mỗi tỷ lệ với một vùng liền và với K vùng rời (K của E-D2).
  - Độ phân giải 1920×1080 và 3840×2160; cảnh Settings và terminal 12.000 ô (R0).
  - Số: thời gian GPU (timestamp, QĐ-15) và CPU encode + chép + present, p50/p95/p99, số khung mỗi ô ghi kèm.
  - Máy: RTX 5060 có giám sát. lavapipe chỉ dùng để kiểm đúng ảnh, **không** dùng để chọn ngưỡng.
- **Quy tắc chốt:**
  - `T_partial` = tỷ lệ nhỏ nhất trong lưới đo mà p50 (GPU + CPU) của P **không nhỏ hơn** của D. Nếu cặp điểm đo kề nhau quá thưa (ví dụ 25 → 50 %), đo thêm điểm giữa trước khi chốt. Nếu P thắng ở mọi tỷ lệ dưới 100 % thì `T_partial = 100 %`.
  - `N` = giá trị trong {1, 2, 4, 8} cho p95 thấp nhất trên chuỗi khung thật của kịch bản cuộn liên tục và kéo đổi cỡ (R0).
  - Số đo, máy, driver, commit ghi ở `docs/research/`. Hằng trong mã có comment trỏ tới tệp đó.
- **Cho tới khi E-D4 merge**, `WindowConfig::with_damage_rendering` chưa có (QĐ-11). E-D3 chỉ mở đường `R` qua `OffscreenConfig::with_retained_target` cho test, với đường chọn ép bằng móc test nội bộ. Nhờ vậy không có hằng tạm nào tới tay người dùng.
  - **Ghi chú 2026-12-15 (quyết định của chủ dự án, E-D3a; không đổi quy tắc chốt ở trên):** E-D3a chỉ thực thi D và F; P và C thuộc E-D3b. Khi bật `OffscreenConfig::with_retained_target`, bộ chọn đường của offscreen dùng ngưỡng tạm `T_partial = 25 %` và `N = 4` (cùng `K_SCENE` và số khung chờ sau lỗi cấp `R`). Các số này là **tham số nội bộ** (`pub(crate)`), không cấu hình được, **không** cam kết thành API cấu hình ổn định, và chỉ có hiệu lực tới khi E-D4 chốt. E-D4 phải benchmark và chốt ngưỡng chính thức theo quy tắc chốt ở trên **trước** khi mở API damage rendering cho cửa sổ (`WindowConfig::with_damage_rendering`). `R` ở module riêng (chưa là `SceneTarget` của `TargetPool`) là ngoại lệ tạm thời ghi ở ADR 0015 QĐ-7.

**Chi tiết đường `R`:**
- **Định dạng và usage:**
  - `R` cùng định dạng với bề mặt (sRGB, 1.2), để trộn tuyến tính y hệt.
  - Usage `RENDER_ATTACHMENT | TEXTURE_BINDING | COPY_SRC`.
  - `R` là target loại `SceneTarget` (chủ `TargetOwner::Scene`) của `TargetPool`, dùng qua `FramePlan` của ADR 0015 QĐ-7, và là texture cảnh duy nhất mà backdrop đọc. Không có đường cấp `R` riêng (sửa bởi ADR 0015 mục 9.2, điểm 2d; ADR 0015 QĐ-7, QĐ-9).
- **Đường P (một phần):**
  - Một pass trên `R` với `LoadOp::Load`.
  - Với mỗi vùng: đặt scissor = vùng; vẽ quad màu xoá bằng pipeline **không trộn** (ghi đè; `ALPHA_BLENDING` sẽ trộn lên pixel cũ); rồi vẽ, đúng thứ tự list, mọi primitive cắt vùng đó với scissor = vùng ∩ clip của nó.
  - Chỉ primitive cắt vùng hỏng mới phải dựng instance (E-P1 thêm dùng lại).
- **Đường F (toàn khung lên `R`):** như hôm nay nhưng vẽ lên `R` với `LoadOp::Clear`. Dùng khi cần gieo lại `R`, khi khung có backdrop và `a > 0`, khi cờ tắt mà khung có pass đọc cảnh, và khi MSAA bật với `a > 0` (ADR 0015 mục 9.2, điểm 2, 5). Damage lớn kéo dài đi D, trừ khung có backdrop.
- **Chép sang swapchain (đường F, P, C):**
  - Nếu `SurfaceCapabilities::usages` có `COPY_DST` và cùng định dạng thì dùng `copy_texture_to_texture`;
  - ngược lại dùng một pass blit 1:1 toàn khung, cùng kiểu blit với viewport (`gpu/viewport.rs:28-37`).
  - Rồi `present_with_damage(frame, vùng)` làm **gợi ý** (1.6). Swapchain luôn nhận **đủ** khung.
- **VRAM:**
  - `R` chiếm `w × h × 4` byte. Tính toán: 1920×1080 → 7,9 MiB; 3840×2160 → 31,6 MiB. Đây là số tính, không phải số đo VRAM driver cấp.
  - Kiểm trần cứng `ResourceBudget` **rồi** đặt trước bằng `try_reserve` (`GpuLayer`) trước khi tạo; thứ tự và nhánh lùi ở QĐ-9.1 (QĐ-12). Byte của `R` cộng vào `gpu_bytes_held`. Hết chỗ thì đi D (không bỏ primitive vì `R`), nên app đặt ngân sách sát không bị bỏ primitive sớm hơn. Vẫn là **đổi hành vi** về VRAM, vì vậy opt-in (QĐ-11).
- **Băng thông:** mỗi khung đi F, P hoặc C thêm một lần chép cả khung. Đường D không chép. **Chưa đo**. Chi phí chép đo ở R0-PROFILE; điểm hoà vốn D/P đo ở E-D4 (QĐ-9.2).
- **E-D5:** hiện thực các bảng của QĐ-9.1:
  - Bề mặt mất hoặc lỗi thời: cấu hình lại như hôm nay (`gpu/recovery.rs`). `R` giữ nguyên trạng thái; khung sau chọn đường theo QĐ-9.2.
  - Đổi cỡ: `R` Vắng; khung đầu tiên không đổi cỡ thì cấp lại và đi F. Khung có pass đọc cảnh thử cấp `R` cỡ mới ngay trong khung đổi cỡ (QĐ-9.2; Q-K13).
  - Mất device: `R` Vắng. Engine không tự tạo lại device (`runtime/frame.rs:42-44`). **[Chấp nhận 2026-12-23; cửa sổ và headless đã có mã; ADR 0014 9.13]** Thay câu trước cho cửa sổ và headless: engine thả cả bộ vẽ rồi tạo bộ vẽ mới (ADR 0014 9.13). `R` và lịch sử damage không chép sang, nên `R` Vắng và khung đầu vẽ toàn khung (QĐ-8); đường vẽ do QĐ-9.2 chọn. `OffscreenRenderer` dùng trực tiếp không đổi.
  - Cửa sổ bị che lâu: áp lực bộ nhớ hạ hạn mức `GpuLayer` (QĐ-12, Q8). Hạn mức dưới `bytes(R)` thì `R` Vắng; khung đầu khi hiện lại đi F nếu có ngân sách, không thì D.
  - Bề mặt alpha (ứng dụng Desktop trong suốt): `R` giữ alpha, chép giữ nguyên. Chưa kiểm với `CompositeAlphaMode` thật.

#### QĐ-10 — Chữ, viewport, blending

- **Blending tuyến tính:**
  - Mỗi pixel cuối chỉ phụ thuộc màu xoá và chuỗi primitive phủ nó theo thứ tự. Scissor không đổi phép rasterize. Không dùng MSAA (`sample_count: 1`, `gpu/viewport.rs:67`).
  - Vì vậy vẽ lại vùng (xoá vùng rồi vẽ lại mọi primitive cắt vùng) **phải** cho pixel **trùng khít** với vẽ toàn khung. Điều kiện: `R` cùng định dạng sRGB và quad nền ghi đè đúng màu xoá.
  - Đây là khẳng định suy từ mã, **chưa kiểm**. CI kiểm bằng so ảnh (QĐ-16).
  - **MSAA bật** (sửa bởi ADR 0015 mục 9.2, điểm 5; ADR 0015 QĐ-10): lập luận trùng khít ở trên dựa trên tiền đề không dùng MSAA và **không** được khẳng định khi MSAA bật. Quy tắc: MSAA bật ⇒ không đi đường P (khung có `a > 0` vẽ toàn khung, QĐ-9.2) cho tới khi test oracle `max_channel_diff == Some(0)` của E-D3, chạy với MSAA bật, qua trên lavapipe và RTX 5060. Đây là tiêu chí của E-D3b, không phải của WP-MSAA, vì engine chưa có đường P (ADR 0015 mục 9.2, điểm 5). Tiêu chí kiểm thử và dung sai không đổi.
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
  - `WindowConfig::with_damage_rendering(bool)` (mặc định **tắt** ở Alpha). Phương thức này có từ **E-D4**, khi `T_partial` và `N` đã có số đo (QĐ-9.2);
  - `OffscreenConfig::with_retained_target(bool)` để test (headless đi qua `OffscreenRenderer`, 1.1), có từ E-D3.
  - Cờ tắt ⇒ đường D, đúng hành vi hôm nay. Ngoại lệ: khung có pass đọc cảnh (backdrop) và có `R` thì đi F; không có `R` thì vẫn D, backdrop dùng phương án lùi (sửa bởi ADR 0015 mục 9.2, điểm 2b, 2c; QĐ-9.2).
  - Đổi mặc định sang bật ở Beta là **đổi hành vi**, ghi `docs/RELEASE_NOTES.md`.
- **Damage rỗng** (chỉ khi `R` Hợp lệ; `R` Vắng/Cũ thì khung không thể "rỗng", QĐ-9.2):
  - (a) đường C: chép `R` sang swapchain và present (khuyến nghị: nhịp khung, sự kiện `Frame` và vsync giữ nguyên như hôm nay);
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
- **Sở hữu:** sổ thuộc `Runner`/`HeadlessRunner`, đưa vào `Context` như `TextSystem` (`platform/mod.rs:117-124`). `OffscreenRenderer` dùng độc lập (không qua runner) giữ một sổ riêng với profile mặc định.
- **Hợp tác:** chủ cache đăng ký (QĐ-12.1), **đặt trước** byte trước khi cấp phát (QĐ-12.3), trả byte khi đuổi, và đối chiếu số thật mỗi khung. Engine **không bao giờ** giải phóng bộ nhớ của UI. Cache của engine (`R`, pool viewport, cache chữ) do engine làm chủ và theo cùng luật.
- **Loại cache (`CacheKind`):**
  - CPU: `UiLayout`, `DisplayList`, `TextLayout`;
  - GPU: `GpuLayer` gồm các texture **cache** engine giữ qua khung, **trừ atlas**: `R`, texture lớp E-C, cache hiệu ứng, mục rảnh của pool **mọi** loại target (không chỉ viewport). Atlas glyph và atlas màu thuộc `Atlas` bên dưới, không vào `GpuLayer`. Bộ nhớ làm việc của khung (target tạm, attachment MSAA, buffer đọc về, texture viewport trong khung) không vào `GpuLayer` và chỉ chịu trần cứng, như QĐ-12.3 bước 3. Không thêm `CacheKind` (sửa bởi ADR 0015 mục 9.2, điểm 3; ADR 0015 QĐ-3, QĐ-4). Điểm này khớp cách R0-MEM (PR #97) gắn pool viewport vào cache `macon.viewport_pool` loại `GpuLayer`;
  - `Atlas`: atlas glyph R8 4 MiB và atlas màu 4 MiB. Atlas hiện cỡ cố định, nên chỉ ghi nhận: hạn mức loại là vô hạn, `try_reserve` luôn `Granted`; trần cứng `ResourceBudget` vẫn kiểm như hôm nay.
  - `Other`: chỉ ghi nhận như `Atlas`. Cache mới cần hạn mức phải thêm hàng vào bảng profile (sửa ADR).
- **Profile** (hạn mức đề xuất của [kế hoạch] Phase 6; giới hạn cache, không phải tổng RAM app; cấp phát lười):

  | Cache | LowMemory | Balanced (mặc định) | Performance |
  |---|---|---|---|
  | UI/Layout | 4 MiB | 8 MiB | 16 MiB |
  | DisplayList | 4 MiB | 16 MiB | 32 MiB |
  | Text Layout | 8 MiB | 16 MiB | 32 MiB |
  | GPU Layer | 16 MiB | 64 MiB | 128 MiB |
  | Tổng cache CPU | 16 MiB | 40 MiB | 80 MiB |

  Mỗi hàng là hạn mức **loại** `L_k`, chia cho mọi cache cùng loại theo QĐ-12.2. Hàng "Tổng cache CPU" là tổng ba hàng CPU, chỉ để đọc. Hàng "Text Layout" chỉ có hiệu lực sau QĐ-13; trước đó `L_TextLayout` = 32 MiB (trần ước lượng của #87) ở mọi profile.
- **Áp lực:**
  - `Occluded(true)` hoặc cửa sổ thu nhỏ ⇒ hạn mức tạm hạ về LowMemory (GPU Layer về 0 nếu chủ dự án đồng ý, Q8). Theo trả lời Q8 ("ẩn lâu"), mức này chỉ áp sau khi cửa sổ ẩn liên tục `HIDDEN_LONG` (30 giây, đề xuất của PM, chưa đo; hiện lại trước đó thì huỷ đếm). Phần vượt trong lúc chuyển có cận ở QĐ-12.4 (I2).
  - Engine phát `PlatformEvent::MemoryPressure(level)` (cộng thêm) để UI cắt cache.
  - Hết hạn mức GPU Layer ⇒ khung đi đường D, định nghĩa ở QĐ-12.3 bước 3 ([kế hoạch] Phase 6 "fallback full render").
- **Quan hệ với `ResourceBudget`:**
  - Giữ nguyên: đó là **trần cứng** của bộ vẽ (kiểm trước khi cấp texture; vượt thì bỏ primitive và đếm, 1.3).
  - Sổ cái kiểm **trước khi cấp phát** theo đơn vị sổ (QĐ-12.3). Hai lớp độc lập: một cấp phát GPU của engine phải qua **cả hai**. Byte `GpuLayer` và `Atlas` vẫn cộng vào `gpu_bytes_held` để trần cứng thấy.
- **Không phá API:**
  - Kiểu mới và phương thức mới trên `Context`.
  - `UiHost` thêm phương thức có cài đặt mặc định (H7). `FakeHost` của macon-ui chạy sổ cái trong bộ nhớ.
- **Chi phí di chuyển:** 0 cho app; macon-ui bump `rev` khi dùng.

#### QĐ-12.1 — Vòng đời cache: đăng ký, sở hữu handle, huỷ

- **Đăng ký:** `register_cache(CacheDesc) -> Result<CacheHandle, CacheError>`.
  - `CacheDesc::new(name: &'static str, kind)` cùng `with_instance(u64)`, `with_weight(u32)`, `with_min_bytes(u64)`. Mặc định: `instance = 0`, `weight = 1`, `min_bytes = 0`. `weight = 0` được nâng thành 1.
  - Khoá định danh là cặp `(name, instance)`. `instance` do chủ cache chọn **tường minh**: id cửa sổ, id tab, id `UiApp`…
- **Trùng tên: từ chối.** Cặp `(name, instance)` đang có cache sống ⇒ `Err(CacheError::DuplicateName { name, instance })`. Không cấp lại handle cũ, không tự thêm hậu tố.
  - Lý do: "cùng tên ⇒ cùng handle" (bản trước) làm hai chủ chia nhau một sổ, mỗi bên tưởng mình giữ hết hạn mức, và một bên đuổi mục của bên kia. Hậu tố tự sinh (`#2`, `#3`) phụ thuộc thứ tự đăng ký, nên tên trong `MemoryStats` và test không ổn định. Lỗi tường minh lộ bug ngay lúc đăng ký; `instance` cho phép nhiều bản hợp lệ với tên ổn định.
- **Sở hữu `CacheHandle`:**
  - **Không** `Clone`, **không** `Copy`. Chủ cache giữ duy nhất một handle và không đưa ra ngoài. Mọi phương thức nhận `&CacheHandle`, trừ `unregister_cache` nhận theo giá trị.
  - Bên trong: `ledger_id` (duy nhất mỗi sổ, từ bộ đếm toàn cục), `slot: u32`, `generation: u32`, và một `Arc<()>` "còn sống". Sổ giữ `Weak<()>` tương ứng. Cách này không cần `unsafe`.
- **Huỷ:**
  - `unregister_cache(handle)` tiêu thụ handle; byte của cache được trả về loại ngay; hạn mức trong loại được chia lại (QĐ-12.2).
  - **Drop không huỷ:** handle bị drop mà chưa `unregister` thì `Weak` hết sống. Đầu mỗi lần dispatch sự kiện, sổ quét các slot như vậy, xử lý như `unregister`, và tăng `MemoryStats::caches_orphaned` (dấu hiệu bug của chủ cache). Quên huỷ vì vậy không giữ hạn mức mãi mãi.
  - Slot dùng lại thì `generation` tăng.
- **Dùng nhầm handle:** handle của sổ khác (`ledger_id` khác; ví dụ cửa sổ khác hay `HeadlessRunner` khác) hoặc `generation` cũ ⇒ không đổi gì trong sổ, `try_reserve` trả `Denied { shortfall: bytes }`, và tăng `MemoryStats::invalid_handle_uses`. Không panic. Trong mã an toàn, handle cũ của **cùng** sổ không thể tồn tại vì `unregister` tiêu thụ nó; `generation` là lưới thứ hai.

#### QĐ-12.2 — Hạn mức theo loại và chia trong loại

- **Hạn mức loại** `L_k` lấy từ bảng profile ở trên, sau khi áp lực (QĐ-12 "Áp lực"). Gọi `S_k` là tập cache sống của loại `k`, mỗi cache `i` có trọng số `w_i ≥ 1` và sàn `m_i ≥ 0`.
- **Công thức** (số nguyên, trung gian `u128`):
  - Nếu `Σ m_i ≤ L_k`: `q_i = m_i + ⌊(L_k − Σ m) · w_i / Σ w⌋`.
  - Nếu `Σ m_i > L_k`: sàn không giữ được. `q_i = ⌊L_k · m_i / Σ m⌋` và đặt cờ `floors_unmet` của loại trong `MemoryStats`.
  - Chia lấy phần nguyên nên luôn có `Σ q_i ≤ L_k`. Phần dư (< `|S_k|` byte) không cấp cho ai.
- **Chia theo trọng số, không theo nhu cầu.** Chia theo nhu cầu ("ai dùng nhiều được nhiều") làm hạn mức dao động theo tải và khó tất định trong test. Chủ cache biết mức quan trọng của mình, nên đổi `w_i` bằng `set_cache_weight` (ví dụ tab đang xem `w = 4`, tab nền `w = 1`). `m_i` dùng cho cache dưới một cỡ thì vô dụng; ví dụ `R` khai `min_bytes = bytes(R)` và engine cập nhật sàn này (qua API nội bộ tương đương) mỗi lần cấp lại `R` theo cỡ mới.
- **Tính lại** (O(`|S_k|`)) khi: đăng ký, huỷ (kể cả quét drop), `set_cache_weight`, đổi profile, đổi mức áp lực.
- **Thêm hoặc bớt cache giữa chừng:**
  - Thêm: `q` của các cache cũ giảm ngay. Cache nào có `held_i > q_i` bị đánh dấu "vượt hạn mức": `try_reserve` của nó bị từ chối cho tới khi đuổi về `≤ q_i`. Cache mới chỉ được `Granted` khi **cả** `held_new + b ≤ q_new` **và** `H_k + b ≤ L_k`, với `H_k = Σ held` của loại. Vì vậy byte thật chỉ chuyển sang cache mới **sau** khi cache cũ đã trả. Tổng loại không vượt `L_k` trong lúc chuyển.
  - Bớt: `q` của các cache còn lại tăng ngay. Không ai phải làm gì.

#### QĐ-12.3 — Đặt trước, đuổi trước, rơi về đường không cache

1. **Kiểm trước khi cấp phát.** Mọi lần làm **tăng** byte của cache phải gọi trước `try_reserve(&handle, bytes) -> Reservation`. Kết quả là `Granted` hoặc `Denied { shortfall }`.
   - Áp cho: tạo `R` và texture lớp; giữ texture viewport, và mục rảnh của pool mọi loại target (ADR 0015 mục 9.2, điểm 3), qua khung; thêm mục vào cache CPU (layout, `DisplayList`, bố cục chữ); atlas (luôn `Granted`, chỉ ghi nhận).
   - Mục nhỏ: chủ cache được đặt trước theo **khối** để không gọi cho từng mục. Byte đã đặt mà chưa dùng vẫn tính vào `held`.
   - Khi đuổi hoặc thu nhỏ thì gọi `release(&handle, bytes)`.
   - `report_cache(&handle, bytes, entries)` mỗi khung để **đối chiếu** số thật (ví dụ phần lười của cache chữ, QĐ-13): `held` được đặt bằng `bytes`. Nếu số đối chiếu vượt `q_i` thì đếm `over_quota_reports` của cache đó.
2. **Đuổi trước khi cấp phát.** `Denied { shortfall }` ⇒ chủ cache tự đuổi mục LRU **của mình** tới khi trả được ít nhất `shortfall` byte (`release`), rồi gọi lại `try_reserve` **một** lần. Engine không bao giờ đuổi hộ cache của UI.
3. **Rơi về đường không cache** khi lần hỏi lại vẫn `Denied` (định nghĩa chính xác):
   - **`R` hoặc texture lớp:** khung này đi đường **D** (QĐ-9; khung đổi cỡ có pass đọc cảnh cũng thử cấp `R` trước, Q-K13): không dùng `R`, vẽ thẳng cả list lên swapchain với `LoadOp::Clear`. Khung có backdrop không có `R` để đọc, nên backdrop dùng **phương án lùi** (nền tint đặc cùng hình, ADR 0015 QĐ-6; QĐ-9.2) và đếm `Diagnostics::effects_skipped`. Đặt `FrameStats::render_path = Some(Direct)` và `direct_reason = Some(NoBudget)`; tăng `MemoryStats::direct_no_budget_frames`. Khung sau tự hỏi lại (QĐ-9.2). Có ngân sách thì cấp `R` và đi F. Không cần app làm gì.
   - **Texture viewport giữ qua khung:** vẫn vẽ viewport trong khung (bộ nhớ làm việc của khung, do trần cứng quyết như hôm nay, `gpu/draw.rs:228`), nhưng **không** giữ texture vào pool sau khung. Mục rảnh của mọi loại target khác trong pool theo cùng luật: dùng xong trong khung, không giữ lại (ADR 0015 mục 9.2, điểm 3).
   - **Cache CPU:** **không lưu** mục mới. Kết quả được tính và dùng cho khung này rồi bỏ. Tăng `reserve_denied` của cache. Lần chèn sau tự thử lại.
   - Đường rơi về luôn cho kết quả **đúng** (là đường toàn bộ, QĐ-16.1), chỉ chậm hơn. Riêng khung có backdrop, "đúng" nghĩa là ảnh với backdrop ở phương án lùi: oracle (E-D3) phải dựng cùng điều kiện đó, không so với ảnh có blur đầy đủ.
4. **Trần cứng `ResourceBudget` vẫn là lưới an toàn** cho byte GPU/CPU **của bộ vẽ** (1.3). Nó đã kiểm **trước** khi cấp texture (`viewport_fits`, `gpu/draw.rs:228`). `R` qua cùng phép kiểm, và bị thả **trước** khi bỏ bất kỳ primitive nào (QĐ-9.1). Thứ tự áp dụng là thứ tự của ADR 0015 QĐ-4: trần cứng kiểm trước, `try_reserve` của bước 1 sau (như QĐ-9.1 khi tạo `R`); khi trần cứng thiếu chỗ, thang từ chối thả mục rảnh của pool, rồi cache lớp, rồi `R`, rồi mới bỏ primitive (khung có pass đọc cảnh: `R` được giữ khi còn backdrop đọc nó, rồi thả bằng một lần dựng lại, ADR 0015 QĐ-4 bước 3; khung đổi cỡ loại này cũng được cấp `R`, QĐ-9.2) (sửa chữ theo issue #112; chữ cũ "thả **đầu tiên**" lệch thang đó). Sổ cái không thay trần cứng, và trần cứng không biết cache CPU của UI.

#### QĐ-12.4 — Đỉnh bộ nhớ tối đa và cách kiểm

Tính theo **đơn vị sổ** (byte mà chủ cache báo):
- **(I1)** Mọi `Granted` đều thoả `held_i + b ≤ q_i` và `H_k + b ≤ L_k` tại thời điểm cấp. Vì vậy cấp phát **không bao giờ** đẩy `H_k` vượt `L_k`, kể cả giữa khung. Phần vượt chỉ sinh ra từ hai nguồn dưới.
- **(I2) Hạn mức loại giảm** (đổi profile, áp lực, Q8): `L_k` từ `L` xuống `L'` thì phần vượt `H_k − L' ≤ L − L'`. Phần này **không tăng** sau đó, vì loại không được `Granted` cho tới khi `H_k + b ≤ L'`. Nó kéo dài tới khi các chủ đuổi:
  - cache của engine đuổi **đồng bộ** ngay trong lần dispatch áp mức mới;
  - cache của UI đuổi khi nhận `PlatformEvent::MemoryPressure` (cùng lần dispatch), chậm nhất ở cuối `RedrawRequested` kế tiếp.
  - Ví dụ theo bảng profile (số của bảng, không phải số đo): Balanced → LowMemory, `GpuLayer` 64 → 16 MiB ⇒ vượt tối đa 48 MiB; nếu Q8 chọn hạ về 0 ⇒ tối đa 64 MiB; `DisplayList` 16 → 4 MiB ⇒ tối đa 12 MiB.
  - Thêm cache **không** làm `L_k` giảm, nên không sinh vượt của loại (QĐ-12.2).
- **(I3) Đối chiếu:** `report_cache` có thể nâng `held` quá `q_i` khi ước lượng lúc đặt trước thấp hơn thật. Sai số này là của bộ đếm, cùng bản chất với sai số QĐ-13.
- **Byte thật** ≤ `(1 + ε_k) ×` đơn vị sổ, với `ε_k` là sai số đo được ở QĐ-13 (cache chữ) và U-P1/U-L1 (cache UI).
- **Đỉnh tạm ngoài sổ:** lúc một `Vec` cấp lại, bộ đệm cũ và mới cùng tồn tại. Cận trên của đỉnh tạm là cỡ bộ đệm lớn nhất của cache đó. Chủ cache đặt trước dung lượng **mới** trước khi cấp lại.

**Kiểm:**
- **Test CPU tất định** (`memory.rs`), dùng chuỗi thao tác sinh bởi xorshift có seed (QĐ-16.2): đăng ký, huỷ, drop, `try_reserve`, `release`, `report_cache`, đổi trọng số, đổi profile, đổi áp lực. Sau **mỗi** thao tác kiểm:
  - `Σ q_i ≤ L_k`;
  - (I1) đúng cho mọi `Granted`;
  - sau khi `L_k` giảm: `H_k − L_k ≤ L_cũ − L_k` và không tăng; sau bước "chủ đuổi" mô phỏng: `H_k ≤ L_k`.
- **Test headless một tiến trình GPU** (`HeadlessRunner` đi qua `OffscreenRenderer`; một dòng `GPU_TESTS`; E-D3/E-D5): hạn mức `GpuLayer < bytes(R)` ⇒ mọi khung đi D, `direct_no_budget_frames` tăng đúng mỗi khung, ảnh bằng oracle (khung có backdrop: oracle với backdrop ở phương án lùi, `effects_skipped` tăng). Nâng profile ⇒ khung kế đi F, khung sau đi P, ảnh bằng oracle.
- **Bench** (R0-MEM, R0-BENCH): đỉnh `H_k` theo loại và RSS đỉnh của từng kịch bản R0 dưới LowMemory/Balanced/Performance, kèm một lần chuyển Balanced → LowMemory giữa kịch bản. Ghi `ε_k` và thời gian tới khi `H_k ≤ L_k`.
- **Test vòng đời và chia hạn mức** (QĐ-12.1, 12.2): ở hàng R0-MEM của mục 7.1.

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
  - Đọc qua `Context::frame_stats()` (số của **lần thử khung** gần nhất đã kết thúc; ảnh chụp đầu sự kiện) và `OffscreenRenderer::last_frame_stats()`.
  - Định danh khung: xem QĐ-14.1. Không còn `frame_index` chung.
  - Mức đo `ProfileLevel { Off, Counters (mặc định), Timings, GpuTimings }`, đặt bằng `Context::set_profile_level` (lệnh hoãn) và `OffscreenConfig::with_profile_level`. Bộ đếm là phép cộng số nguyên nên luôn bật; `Instant::now()` chỉ chạy từ mức `Timings`.
  - Engine **không** giữ lịch sử. p50/p95/p99 do công cụ tính từ chuỗi `FrameStats` (ví dụ mới `examples/frame_report.rs`; R0-BENCH ở macon-ui).
- **UI:** `UiFrameStats` (experimental) đọc qua `UiApp::frame_stats()`. Mỗi lần `RedrawRequested`, UI ghi `frame_attempt_id` **nhận từ engine** (`ctx.frame_attempt_id()`, QĐ-14.1). UI không tự suy ra id (không `+ 1`).
- **Không thêm `Instant` vào luật lớp:** `runtime` đã dùng `Instant` (`runtime/context.rs:3`).

#### QĐ-14.1 — Định danh khung: lần thử và lần present

**Vì sao không dùng "`frame_index` tăng mỗi lần present" và "`+ 1`":** một `RedrawRequested` không phải lúc nào cũng present.
- Lấy texture lỗi (`Lost`, `Outdated`, `Timeout`) thì trả sớm, không present (`gpu/surface.rs:226-237`, `gpu/frame.rs:10-28`).
- Cửa sổ bị che hoặc cỡ 0 thì `Success { presented: false }` (`runtime/frame.rs:33-36`).
- Atlas tràn thì **có** present nhưng báo `NeedsRetry(AtlasReset)`, và khung thử lại là một `RedrawRequested` mới.
- Lỗi scope đến **sau** `present` (`runtime/frame.rs:24-26`, `gpu/surface.rs:185`).
- App không gọi `draw` thì giữ khung trước (`runtime/context.rs:112`), không có gì để present.
- Q2 (b) có thể bỏ present khi damage rỗng.

Với các trường hợp này, `frame_stats().frame_index + 1` đoán sai id của khung UI đang dựng, và số GPU về trễ gắn nhầm khung.

**Hai bộ đếm do engine giữ:**
- **`frame_attempt_id: u64`:** tăng **một** mỗi lần engine **bắt đầu** một lần thử khung. Lần thử bắt đầu ở đầu dispatch `RedrawRequested`, **trước** khi app được gọi. Mọi lần thử đều có id, kể cả khi bị bỏ, lỗi hoặc thử lại. Với `OffscreenRenderer`, mỗi lần gọi `render` là một lần thử.
- **`presented_frame_id: Option<u64>`:** bộ đếm thứ hai, **chỉ** tăng khi lần thử gọi `queue.present` (wgpu không trả lỗi từ `present`; lỗi scope, nếu có, nằm ở `outcome`). Với offscreen: tăng khi `render` trả ảnh `Ok`. Trong `FrameStats` là `Some(id)` nếu chính lần thử này present, `None` nếu không.
- `Context::frame_attempt_id() -> Option<u64>`: `Some` **chỉ** trong dispatch `RedrawRequested`, là id của lần thử đang chạy. UI ghi đúng số này vào `UiFrameStats::frame_attempt_id`.

**`FrameStats::outcome: FrameAttemptOutcome`** (`#[non_exhaustive]`, `Copy`):

| Biến thể | Khi nào | `presented_frame_id` |
|---|---|---|
| `Presented` | Present xong, không lỗi | `Some` |
| `PresentedNeedsRetry` | Present xong nhưng atlas tràn (`NeedsRetry(AtlasReset)`) | `Some` |
| `PresentedWithError` | Present đã gọi, scope báo lỗi (`GpuError`/`ResourceExhausted` sau present) | `Some` |
| `NotDrawn` | App không gọi `draw`/`clear` trong `RedrawRequested` | `None` |
| `SkippedHidden` | Cửa sổ bị che hoặc cỡ 0 | `None` |
| `SkippedNoDamage` | Damage rỗng và Q2 chọn (b) | `None` |
| `SurfaceLost`, `SurfaceOutdated`, `SurfaceTimeout` | Lấy texture lỗi (đã cấu hình lại nếu cần) | `None` |
| `Failed` | Lỗi trước present (`GpuError`, `ResourceExhausted`, device lost) | `None` |

`FrameOutcome` công khai hiện có **không đổi**. `FrameAttemptOutcome` là bản `Copy` chi tiết hơn cho profiler, ánh xạ ở `gpu/frame.rs` (nơi được thấy `wgpu`).

**Ghép số GPU theo lần thử:**
- Mỗi bộ query của vòng QĐ-15 mang `frame_attempt_id` của lần thử đã submit nó.
- Số về trễ được gắn vào `FrameStats::gpu` của lần thử đang kết thúc dưới dạng `GpuSample { attempt_id, ns }`. `attempt_id` là id của lần thử **đã** submit, không phải lần hiện tại.
- Lần thử không submit gì (`NotDrawn`, `Skipped*`, `Surface*`) thì không có query.

**Công cụ** (`frame_report`, R0-BENCH):
- Ghép `UiFrameStats` với `FrameStats` theo `frame_attempt_id`, ghép thời gian GPU theo `GpuSample::attempt_id`.
- Khoảng trống trong chuỗi `frame_attempt_id` nghĩa là công cụ lỡ mẫu (ví dụ không đọc ở mỗi sự kiện). Công cụ báo khoảng trống, **không** nội suy.
- p50/p95/p99 thời gian khung chỉ tính trên lần thử có `presented_frame_id`. Lần thử bị bỏ hoặc lỗi được đếm riêng theo `outcome`.
- `present_interval_ns` là khoảng giữa hai lần present liên tiếp (theo `presented_frame_id`); `None` nếu lần thử không present.

#### QĐ-15 — Mở rộng `gpu/timer.rs`

- **Cửa sổ:**
  - Xin `TIMESTAMP_QUERY` khi adapter có, giống offscreen (`offscreen.rs:166-171`; hiện `gpu/surface.rs:53` dùng `Default`).
  - Không có thì `FrameStats::gpu = None`.
- **Không chặn:**
  - Vòng `K = desired_maximum_frame_latency + 1` bộ (query set, buffer resolve, buffer đọc về).
  - Sau submit thì `map_async`; khung sau `device.poll(Poll)` **không chờ**.
  - Mỗi bộ trong vòng ghi `frame_attempt_id` của lần thử đã submit nó. Kết quả về trễ được đặt vào `FrameStats::gpu = Some(GpuSample { attempt_id, ns })` của lần thử đang kết thúc; công cụ ghép theo `attempt_id` (QĐ-14.1). Đường cửa sổ **không bao giờ** gọi `wait_indefinitely` (hiện có ở `gpu/timer.rs:78`).
  - Lấy texture lỗi thì trả sớm trước khi vẽ (`gpu/surface.rs:226-237`), nên lần thử đó không ghi query. Lần thử đã submit nhưng scope báo lỗi (`PresentedWithError`) vẫn được đọc về và gắn đúng `attempt_id`; `outcome` của nó cho biết khung có lỗi.
  - Nhiều mẫu về trong cùng một lần thử (một lần `poll` thấy hai bộ đã xong): `FrameStats::gpu` giữ mẫu **mới nhất**, mẫu cũ hơn được đếm vào `FrameStats::gpu_samples_dropped`. Công cụ thấy khoảng trống theo `attempt_id`, không nội suy.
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
   - Sinh cây và chuỗi thao tác: đổi chữ, đổi kiểu, thêm/xoá con có khóa và không khóa, đổi thứ tự, đổi cỡ, scale 1/1,25/1,5/2, đổi theme, hover/focus/cuộn, đổi `paint_key`, nhấp nháy con trỏ (canvas), đổi trọng số và hạn mức cache.
   - Mỗi bước so oracle. Lỗi in seed và bước.
   - CI chạy tập seed cố định: CPU nhiều seed; GPU ít seed, một tiến trình, dưới khoá GPU, thêm đúng một dòng `GPU_TESTS`.
   - `proptest` chỉ dùng nếu chủ dự án duyệt phụ thuộc mới (Q7).
3. **Cổng CI chỉ dùng chỉ số TẤT ĐỊNH** ([kế hoạch] 9.4): `view_calls`, `nodes_reconciled`, `nodes_laid_out`, `measure_calls`, `primitives_emitted`, `segments_rebuilt`, `painter_calls`, `instance_bytes`, `damage_px`, `full_redraws`, số khung theo `render_path` và `outcome`, `direct_no_budget_frames`, `reserve_denied`, `shapes`, `buffers_created`, byte cache theo loại (đơn vị sổ).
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

Đã có (không đổi chữ ký): `Context::{draw, clear, request_redraw, resource_stats, set_budget, measure_text}`, `ResourceStats`, `Diagnostics`, `ResourceBudget`, `OffscreenRenderer::{set_gpu_timing, take_gpu_time_ns, resource_stats, render}`, `Image::max_channel_diff`, `DisplayList`, `Primitive`, `TextStats`, `FrameOutcome`. macon-ui: `Ui`, `Element`, `WidgetId`, `UiRuntime`, `LayoutTree`, `UiApp`, `UiHost`, `UiCx::{invalidate, request_redraw, request_redraw_after, set_timer_after}` (nghĩa không đổi).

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
    /// Painter chạy lại đúng và chỉ theo bảng kích hoạt K1–K8 (QĐ-6.1); đổi `key` là cách duy nhất
    /// để app ép chạy lại. Mặc định `0`. Không có `cx.invalidate(widget)` hay epoch riêng cho canvas.
    pub fn paint_key(self, key: u64) -> Self;
}
// UiCx::invalidate() giữ nghĩa hiện có (dựng lại `view`), không phải nguồn kích hoạt painter.

// ===== macon-ui: U-R4 (chỉ khi số đo đòi) — cộng thêm ==============================
impl<Msg: 'static> Element<Msg> {
    pub fn lazy<D>(deps: D, build: fn(&D) -> Element<Msg>) -> Self
    where D: PartialEq + Clone + Send + Sync + 'static;
}

// ===== macon-ui: thống kê (R0-BENCH hoặc U-STATS) ===================================
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct UiFrameStats {
    /// Id lần thử khung do engine cấp (`Context::frame_attempt_id`, QĐ-14.1); `None` ngoài engine thật.
    pub frame_attempt_id: Option<u64>,
    pub view_calls: u64, pub nodes_reconciled: u64, pub nodes_laid_out: u64,
    pub measure_calls: u64, pub primitives_emitted: u64,
    pub segments_reused: u64, pub segments_rebuilt: u64,
    pub painter_calls: u64,                               // số lần painter canvas chạy (QĐ-6.1)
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum FrameAttemptOutcome {                         // QĐ-14.1
    Presented, PresentedNeedsRetry, PresentedWithError,
    #[default] NotDrawn, SkippedHidden, SkippedNoDamage,
    SurfaceLost, SurfaceOutdated, SurfaceTimeout, Failed,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum RenderPath { #[default] Direct, RetainedFull, RetainedPartial, RetainedCopyOnly } // D, F, P, C (QĐ-9)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DirectReason { Disabled, NoBudget, LargeDamageStreak, Resizing }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct GpuSample { pub attempt_id: u64, pub ns: u64 } // attempt_id = lần thử đã submit query
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct FrameStats {
    pub frame_attempt_id: u64,                          // tăng mỗi lần thử, kể cả bỏ/lỗi/thử lại
    pub presented_frame_id: Option<u64>,                // Some khi chính lần thử này present
    pub outcome: FrameAttemptOutcome,
    pub render_path: Option<RenderPath>, pub direct_reason: Option<DirectReason>,
    pub primitives: u64, pub batches: u64, pub instance_bytes: u64,
    pub bytes_uploaded: u64, pub shapes: u64, pub layout_cache_hits: u64,
    pub full_redraw: bool, pub damage_rects: u32, pub damage_px: u64,
    pub encode_ns: Option<u64>, pub upload_ns: Option<u64>, pub acquire_ns: Option<u64>,
    pub present_ns: Option<u64>, pub present_interval_ns: Option<u64>,
    pub gpu: Option<GpuSample>, pub gpu_samples_dropped: u32,
}
impl Context<'_> {
    pub fn frame_stats(&self) -> FrameStats;            // lần thử gần nhất đã kết thúc; ảnh chụp đầu sự kiện
    pub fn frame_attempt_id(&self) -> Option<u64>;      // Some chỉ trong RedrawRequested (QĐ-14.1)
    pub fn set_profile_level(&mut self, level: ProfileLevel); // lệnh hoãn
    pub fn text_generation(&self) -> u64;               // tăng khi font/generic/cấu hình chữ đổi (QĐ-3)
}
impl OffscreenRenderer { pub fn last_frame_stats(&self) -> FrameStats; }
impl OffscreenConfig {
    pub fn with_profile_level(self, level: ProfileLevel) -> Self;
    pub fn with_retained_target(self, yes: bool) -> Self;      // E-D3, cho test oracle
}
impl WindowConfig { pub fn with_damage_rendering(self, yes: bool) -> Self; } // E-D4 (khi có T_partial, N), mặc định false ở Alpha

// ===== engine: memory.rs (R0-MEM) — mới, dữ liệu thuần ================================
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MemoryProfile { LowMemory, #[default] Balanced, Performance }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CacheKind { UiLayout, DisplayList, TextLayout, GpuLayer, Atlas, Other }
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CacheDesc { /* name: &'static str, instance: u64, kind, weight: u32, min_bytes: u64 */ }
impl CacheDesc {
    pub fn new(name: &'static str, kind: CacheKind) -> Self; // instance 0, weight 1, min_bytes 0
    pub fn with_instance(self, instance: u64) -> Self;
    pub fn with_weight(self, weight: u32) -> Self;           // 0 được nâng thành 1
    pub fn with_min_bytes(self, bytes: u64) -> Self;
}
/// KHÔNG Clone/Copy: chủ cache giữ duy nhất (QĐ-12.1). Bên trong: ledger_id, slot, generation, Arc<()>.
#[derive(Debug)]
pub struct CacheHandle { /* riêng tư */ }
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CacheError { DuplicateName { name: &'static str, instance: u64 } }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reservation { Granted, Denied { shortfall: u64 } }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MemoryPressure { Normal, Hidden, Low }
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct MemoryStats {
    /* theo cache: (name, instance, kind), held, quota, entries, reserve_denied, over_quota_reports;
       theo loại: L_k, H_k, floors_unmet;
       cộng dồn: direct_no_budget_frames, caches_orphaned, invalid_handle_uses */
}
impl Context<'_> {
    // Mọi phương thức sổ cái dưới đây tác dụng NGAY (không phải lệnh hoãn), trừ set_memory_profile.
    pub fn register_cache(&mut self, desc: CacheDesc) -> Result<CacheHandle, CacheError>; // trùng (name, instance) ⇒ Err
    pub fn unregister_cache(&mut self, cache: CacheHandle);                     // tiêu thụ handle
    pub fn set_cache_weight(&mut self, cache: &CacheHandle, weight: u32);
    pub fn try_reserve(&mut self, cache: &CacheHandle, bytes: u64) -> Reservation; // TRƯỚC khi cấp phát
    pub fn release(&mut self, cache: &CacheHandle, bytes: u64);                // khi đuổi/thu nhỏ
    pub fn report_cache(&mut self, cache: &CacheHandle, bytes: u64, entries: u64); // đối chiếu mỗi khung
    pub fn cache_quota(&self, cache: &CacheHandle) -> u64;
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
| R0-PROFILE | engine | `FrameStats`, `FrameAttemptOutcome`, `frame_attempt_id`/`presented_frame_id`, `GpuSample`, `ProfileLevel`, timer không chặn, bộ đếm encode/upload/present, `frame_report`; bench chi phí chép | QĐ-14, QĐ-14.1, QĐ-15, QĐ-9.2 | — | C: `profile.rs` (mới), `gpu/timer.rs`; n: `gpu/draw.rs`, `gpu/surface.rs`, `gpu/frame.rs`, `gpu/context.rs`, `offscreen.rs`, `headless.rs`, `platform/mod.rs`, `runtime/context.rs`, `runtime/loop_state.rs`, `lib.rs`, `examples/frame_report.rs` | 3 | sonnet-impl → **opus-review** | (1) Bộ đếm hai lần chạy cùng cảnh offscreen trên lavapipe bằng nhau. (2) Không có `wait_indefinitely` trên đường cửa sổ (test và review). (3) Số đo `benchmark` với mức `Off`/`Counters`/`Timings` trước/sau, ghi chi phí thật. (4) `frame_report` in p50/p95/p99 trên RTX 5060 (có giám sát) và trên cửa sổ thật. (5) **Test id khung** (mô phỏng như `platform/mod.rs:908-…`, `gpu/frame.rs` tests): chuỗi `RedrawRequested` gồm present thường, `Lost`, `Outdated`, `Timeout`, bị che, atlas tràn (thử lại), app không `draw` ⇒ `frame_attempt_id` tăng đúng 1 mỗi lần, `presented_frame_id` chỉ tăng ở lần present, `outcome` đúng từng lần; `UiFrameStats`/`FakeHost` ghi đúng id do engine cấp. (6) `GpuSample::attempt_id` khớp lần thử đã submit (offscreen, có timestamp). (7) **Bench chép**: D so với vẽ lên texture + chép ở 100 % damage, 1920×1080 và 3840×2160, RTX 5060 có giám sát, ghi số (đầu vào cho điểm quyết D1) |
| R0-BENCH | macon-ui | Cây 100–10.000 widget (đang giao riêng) | QĐ-14 | (R0-PROFILE để ghép số engine) | Theo brief riêng | — | — | ADR yêu cầu thêm: ghi `UiFrameStats` (bộ đếm tất định và thời gian 4 pha UI). Nếu brief chưa có thì tách **U-STATS** (0,5–1 ngày; C: `app.rs`, n: `testing/*`) — Q3 |
| R0-MEM | engine | `MemoryLedger`, `CacheDesc`/`CacheHandle`/`Reservation`, chia hạn mức, profile, áp lực khi ẩn, kế toán thật cho cache chữ; cache chữ và pool viewport đặt trước/đuổi trước | QĐ-12, QĐ-12.1–12.4, QĐ-13 | #87 merge (cùng `text/cache.rs`) | C: `memory.rs` (mới); n: `text/cache.rs`, `gpu/text_render.rs`, `gpu/viewport.rs`, `gpu/context.rs`, `resource.rs`, `runtime/context.rs`, `runtime/event.rs`, `platform/mod.rs`, `headless.rs`, `lib.rs` | 3,5 | sonnet-impl → **opus-review** | (1) Sai số bộ đếm cache chữ so với đo độc lập trên bộ chuỗi cố định, ghi số thật. (2) Test tất định QĐ-12.4: fuzz có seed, bất biến (I1)/(I2) và `Σ q_i ≤ L_k` sau mỗi thao tác. (3) `Occluded(true)` ⇒ `MemoryPressure` và hạn mức hạ; cache engine về `≤ L_k` trong cùng dispatch (test headless/CPU). (4) Không đổi trần 32 MiB trong WP này. (5) **Vòng đời**: trùng `(name, instance)` ⇒ `DuplicateName`; khác `instance` ⇒ Ok; `unregister` rồi đăng ký lại ⇒ Ok, slot mới `generation` tăng; handle của sổ khác ⇒ `Denied` và `invalid_handle_uses = 1`; drop không huỷ ⇒ sau quét, byte trả về, hạn mức chia lại, `caches_orphaned = 1`; doctest `compile_fail` chứng minh `CacheHandle` không `Clone`. (6) **Chia hạn mức**: trọng số 1/1/2, sàn 0 ⇒ `⌊L/4⌋, ⌊L/4⌋, ⌊L/2⌋`; sàn vừa; sàn vượt `L` ⇒ co theo tỉ lệ và `floors_unmet`; thêm cache giữa chừng ⇒ cache mới `Denied` tới khi cache cũ `release`, `H_k ≤ L_k` suốt quá trình; bớt cache ⇒ `q` còn lại tăng. (7) **Đuổi trước**: cache chữ khi `Denied` đuổi LRU rồi hỏi lại; vẫn `Denied` ⇒ không lưu mục, `reserve_denied` tăng, kết quả chữ vẫn đúng. (8) Bench đỉnh `H_k`/RSS theo profile và lần chuyển Balanced → LowMemory (QĐ-12.4), ghi số |

### 7.2 Phase 1 — retained tree (macon-ui)

| WP | Nội dung | QĐ | Phụ thuộc | Tệp | Ước lượng | Vai | Hoàn thành khi |
|---|---|---|---|---|---|---|---|
| **U-R2a** (hợp đồng) | `Invalidation`, `classify`, `classify_state`; bảng QĐ-2 thành test; rustdoc hợp đồng H1–H8 | QĐ-1, 2, 3 (quy tắc), 6 | U4 merge (`StyleProps`) | C: `invalidation.rs` (mới); n: `lib.rs`, `changes/U-R2a.md` | 1 | sonnet-impl → **opus-review** | Mỗi hàng bảng QĐ-2 có test. Thêm biến thể `ElementKind` hay trường `StyleProps` mà không sửa `classify` thì không biên dịch (kiểm bằng review: không có `_`/`..`). Không đổi hành vi `UiApp` |
| U-R1 | Arena `NodeId`; rebuild "kiểm trước rồi áp", bỏ clone runtime | QĐ-4 | U6, U7 merge ([kế hoạch] 9.7) | C: `runtime.rs`, `app.rs`; mới `retained.rs` | 2 | sonnet-impl → **opus-review** | Test hiện có của reconcile/U5/U6 xanh không sửa. Bộ đếm cấp phát node = 0 khi cây không đổi. Thời gian rebuild cây 10.000 so với R0, ghi số |
| U-R2 | Gọi `classify` trong rebuild, sinh bit cho từng node | QĐ-2, 5 (A) | U-R1 | n: `app.rs`, `runtime.rs` | 1 | sonnet-impl → sonnet-review | Fuzz: bit sinh ra ⊇ bit tối thiểu. Kiểm bằng oracle: bỏ bit thì kết quả lệch |
| U-R3 | Cờ bẩn `own`/`subtree`, lan truyền QĐ-3, setter state đánh dấu (H5) | QĐ-3 | U-R2 | C: `retained.rs`; n: `runtime.rs`, `app.rs`, `dispatch.rs` | 1,5 | sonnet-impl → **opus-review** | Hover một nút trong cây 1.000 ⇒ `view_calls = 0`, `nodes_laid_out = 0` (tất định). Oracle xanh |
| U-R4 | `Element::lazy` (**chỉ khi** điểm D1 cho thấy `view` chiếm phần lớn) | QĐ-5 (B) | U-R3, số R0 | n: `components.rs`, `runtime.rs`, `app.rs`, `invalidation.rs` | 2 | sonnet-impl → **opus-review** | Chế độ debug "gọi cả `build` rồi so" phát hiện `deps` thiếu. Kịch bản có `lazy`: `view` cây con không chạy (bộ đếm) |

**Điều khoản ADR này áp cho U-CANVAS** (WP của [WPS-UI] 4.11, không nằm trong chuỗi trên):
- API `Canvas::paint_key(u64)` (mặc định `0`); không có API ép vẽ lại nào khác (QĐ-6.1).
- Rustdoc `Canvas` ghi bảng kích hoạt K1–K8, câu "painter **không** được gọi mỗi khung", và mẫu nhấp nháy con trỏ.
- Đếm `painter_calls` (vào `UiFrameStats` khi có; trước đó qua bộ đếm của `FakeHost`).
- Hoàn thành khi: T-C1..T-C4 xanh. T-C5 xanh khi U-R2 có đường oracle. Trước U-R3, `UiApp` vẫn paint toàn cây (1.5); khi đó canvas giữ cache lệnh của chính nó theo khoá `(paint_key, rect, scale, theme, thế hệ chữ, state)` để T-C1..T-C4 đúng ngay từ bản đầu.

### 7.3 Phase 2 — layout tăng dần (macon-ui)

| WP | Nội dung | Phụ thuộc | Tệp | Ước lượng | Vai | Hoàn thành khi |
|---|---|---|---|---|---|---|
| U-L1 | Cache layout theo (node, ràng buộc, thuộc tính); toạ độ tương đối nội bộ | U-R3 | C: `layouts.rs` | 2,5 | sonnet-impl → **opus-review** | `LayoutTree ==` tuyệt đối với đường toàn bộ trên fuzz gồm resize, DPI, wrap, flex, cuộn |
| U-L2 | Theo dõi ràng buộc; cắt sớm theo kích thước | U-L1 | C: `layouts.rs` | 1,5 | sonnet-impl → sonnet-review | Đổi chữ một nhãn trong hàng `Fixed` ⇒ `nodes_laid_out ≤` (nhãn + tổ tiên tới node `Fixed`) |
| U-L3 | Lan truyền bẩn layout xuống/lên đầy đủ, kể cả `scroll_offset` (dời toạ độ) | U-L2, U7 | n: `layouts.rs`, `retained.rs` | 1,5 | sonnet-impl → **opus-review** | Oracle xanh; cuộn ⇒ không đo lại chữ (`measure_calls = 0`) |

### 7.4 Phase 3 — paint tăng dần (UI + engine)

| WP | Repo | Nội dung | Phụ thuộc | Tệp | Ước lượng | Vai | Hoàn thành khi |
|---|---|---|---|---|---|---|---|
| U-P1 | macon-ui | Phát segment theo node/vai trò (H4); cache `Arc<DisplayList>` theo `NodeId`; đăng ký sổ cái `DisplayList` với `instance` = id `UiApp`, đặt trước/đuổi trước (QĐ-12.3) | U-R3, E-D1 (kiểu `Segment`), R0-MEM + bump `rev` | C: `paint.rs`; n: `widgets/*`, `retained.rs` | 2 | sonnet-impl → sonnet-review | `iter_flat` của incremental == full. Hover ⇒ `segments_rebuilt ≤ 2`. `held ≤ q` sau mỗi khung; hạn mức nhỏ ⇒ `reserve_denied` tăng và `iter_flat` vẫn == full. Ghi `ε` của bộ đếm byte (QĐ-12.4) |
| U-P2 | macon-ui | Bit `PAINT` chỉ phát lại node bẩn; phụ thuộc nền/focus/clip | U-P1 | n: `paint.rs`, `invalidation.rs` | 1 | sonnet-impl → sonnet-review | Fuzz đổi `surface` của tổ tiên ⇒ màu chữ con cháu đúng (oracle) |
| E-P1 | engine | Giữ instance đã dựng theo segment (bất biến atlas/scale/thế hệ chữ) | E-D1 | C: `gpu/draw.rs`; n: `gpu/batch.rs`, `gpu/text_render.rs` | 2 | sonnet-impl → **opus-review** | Ảnh và list y hệt; terminal đứng yên ⇒ `instance_bytes` dựng mới = 0 (tất định) |
| E-P2 | engine | Tái dùng buffer GPU: buffer bền, chỉ ghi khoảng đổi | E-P1 | C: `gpu/batch.rs`, `gpu/draw.rs` | 1,5 | sonnet-impl → **opus-review** | `buffers_created` không tăng ở khung đứng yên; `bytes_uploaded` ≤ phần đổi |

### 7.5 Phase 4 — damage (engine)

| WP | Nội dung | Phụ thuộc | Tệp | Ước lượng | Vai | Hoàn thành khi |
|---|---|---|---|---|---|---|
| E-D1 | `Primitive::Segment`, `iter_flat`, bản ghi khung, diff, biên pixel; **chỉ báo** damage qua `FrameStats` (chưa đổi cách vẽ); đếm viewport lồng | R0-PROFILE | C: `display_list.rs`, mới `damage.rs`; n: `gpu/draw.rs`, `lib.rs` | 2 | sonnet-impl → **opus-review** | Test CPU tất định cho bảng QĐ-8 (thêm, xoá, đổi, đổi thứ tự, lồng, clip). `damage_px` khớp kỳ vọng |
| E-D2 | Gộp vùng (K, ngưỡng) | E-D1 | n: `damage.rs` | 1 | sonnet-impl → sonnet-review | Tất định; K và ngưỡng chọn bằng bench, ghi số |
| E-D3 | Texture `R` và máy trạng thái Vắng/Cũ/Hợp lệ (QĐ-9.1); ba đường D/F/P và C; chép/blit; `present_with_damage`; `R` đặt trước qua sổ cái, rơi về D khi `Denied`; `FrameStats::render_path`/`direct_reason`; chỉ cờ offscreen `with_retained_target` (đường chọn ép bằng móc test). `R` là `SceneTarget` của `TargetPool` (ADR 0015 mục 9.2, điểm 2d). **Ghi chú 2026-12-15 (chủ dự án):** chia làm E-D3a = D và F (khung mà QĐ-9.2 cho P hay C đi F) và E-D3b = P và C; E-D3a chạy trước WP-RT1 theo ngoại lệ tạm thời ở ADR 0015 QĐ-7; ngưỡng tạm 25 % và 4 khung là tham số nội bộ tới E-D4 (QĐ-9.2, ghi chú cùng ngày) | E-D2, R0-MEM, WP-RT1 (ADR 0015 mục 1.6; xếp E-D3 trước WP-RT1 thì phải quay lại ADR 0015 trước khi mở PR, ADR 0015 QĐ-7) | C: `gpu/surface.rs`, `gpu/draw.rs`; n: `gpu/pipeline.rs` (pipeline ghi đè), `offscreen.rs`, `platform/mod.rs` | 3 | sonnet-impl → **opus-review** | (1) Oracle ảnh `max_channel_diff == Some(0)` trên lavapipe qua fuzz nhiều khung, ép lần lượt mọi chuyển đường D→F→P→C→D (một dòng `GPU_TESTS`). (2) Test bảng QĐ-9.1: mỗi sự kiện "bỏ `R`" ⇒ Vắng; mỗi sự kiện "vô hiệu" ⇒ Cũ và khung kế đi F; bề mặt mất ⇒ `R` giữ trạng thái. (3) Test QĐ-12.4 với `GpuLayer < bytes(R)` ⇒ D + `direct_no_budget_frames`, nâng profile ⇒ F rồi P. Thêm ca khung có backdrop (cờ bật và cờ tắt): D, backdrop ở phương án lùi (nền tint đặc cùng hình), `effects_skipped` và `direct_no_budget_frames` tăng, ảnh bằng oracle **dựng với backdrop ở phương án lùi** (đường toàn bộ cùng điều kiện), không phải ảnh có blur đầy đủ; nâng profile ⇒ F, backdrop trở lại đầy đủ, ảnh bằng oracle đầy đủ. (4) Dựng sẵn bench ma trận của E-D4. (5) Thứ tự trần cứng/sổ cái (QĐ-9.1): `GpuLayer` đủ nhưng `ResourceBudget` không đủ cho `bytes(R)`, với khung thường và khung có backdrop ⇒ D, `R` Vắng, `direct_no_budget_frames` tăng (backdrop: thêm `effects_skipped`), `held` của cache `R`, `H_GpuLayer` và `gpu_bytes_held` không tăng; ép thứ tự đặt trước sổ cái rồi mới kiểm trần ⇒ `release` ngay, cùng kết quả |
| E-D4 | Chọn đường theo `T_partial` và `N` (QĐ-9.2); thêm `WindowConfig::with_damage_rendering`. **Ghi chú 2026-12-15 (chủ dự án):** benchmark và chốt ngưỡng chính thức, thay ngưỡng tạm nội bộ của E-D3a, **trước** khi mở API damage rendering cho cửa sổ | E-D3, số đo | n: `damage.rs`, `runtime/event.rs` (`WindowConfig`), `platform/mod.rs` | 1,5 | sonnet-impl → **opus-review** | (1) **Benchmark bắt buộc** QĐ-9.2: D vs F vs P ở damage 1/5/25/50/100 %, một vùng và K vùng, 1920×1080 và 3840×2160, Settings và terminal, p50/p95/p99 GPU + CPU trên RTX 5060 có giám sát; chuỗi cuộn/đổi cỡ để chọn `N`. Số ghi `docs/research/`. (2) `T_partial`, `N` là hằng có comment trỏ tới số đo; chọn đúng quy tắc chốt của QĐ-9.2. (3) Test tất định của bộ chọn đường với `a` giả lập quanh `T_partial` và chuỗi dài `N − 1`, `N`, `N + 1`. Ca backdrop, mỗi ca chạy với **cả hai** giá trị của cờ damage rendering: `R` Hợp lệ, `a = 0` ⇒ cờ bật: C (hoặc bỏ present nếu Q2 chọn (b)), cờ tắt: F; `R` Hợp lệ, `a > 0` ⇒ F ở cả hai giá trị; chuỗi damage lớn dài `≥ N` ⇒ không đi D ở cả hai giá trị. Cờ tắt, không backdrop ⇒ D (4) Cả đường D và P có oracle ảnh. (5) Trên RTX 5060: p50/p95/p99 terminal gõ phím và Settings hover, bật/tắt cờ, ghi số |
| E-D5 | Khôi phục: mất/lỗi thời bề mặt, đổi cỡ (không cấp `R` trong khung đổi cỡ), mất device, thả `R` khi áp lực/ẩn (Q8), trần cứng thả `R` trước khi bỏ primitive | E-D3, R0-MEM | n: `gpu/surface.rs`, `gpu/recovery.rs` | 1 | sonnet-impl → **opus-review** | Test mô phỏng như `platform/mod.rs:908-…`: sau mỗi sự cố, trạng thái `R` và đường khung kế đúng bảng QĐ-9.1/9.2; kéo đổi cỡ liên tục ⇒ không cấp `R` khung nào, khung đầu sau đó đi F |

### 7.6 Phase 5 — compositor (sau Beta; chỉ khi số đo đòi)

E-C1 cây lớp giữ lại; E-C2 pool texture gắn danh tính (cả viewport); E-C3 nâng lớp thích ứng (chi phí cache < chi phí vẽ lại); E-C4 biến đổi/độ mờ (nguồn sinh bit `COMPOSITE`); E-C5 lập lịch hoạt ảnh; E-C6 thu hồi lớp theo sổ cái. Mỗi WP cần ADR con trước khi giao. Không ước lượng ở đây.

Đồng bộ với ADR 0015 (mục 9.2, điểm 4): E-C* dùng `TargetPool`, `FramePlan` và `LayerKey` của ADR 0015 (QĐ-7, QĐ-11), không có hạ tầng đích vẽ thứ hai. E-C2 "pool texture gắn danh tính" là `TargetOwner::Viewport`/`TargetOwner::Layer` của `TargetPool`, không phải pool mới. FX15 (Effect Caching của MASTER_PLAN) và E-C1/E-C6 là **cùng** một WP (kế hoạch FX của PM gọi là WP-FXCACHE). Thiết kế chi tiết của từng WP vẫn nằm ở ADR con.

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
- `runtime/context.rs`, `runtime/loop_state.rs`, `platform/mod.rs`, `headless.rs`: E-TXT1/2/4/5, E-HEADLESS-INPUT (ADR 0016 mục 7) với R0-PROFILE, R0-MEM, E-D3, E-D4 ⇒ chỉ thêm phương thức và trường lệnh; rebase tuần tự, không song song hai WP cùng sửa `Commands`.
- `gpu/draw.rs`, `gpu/surface.rs`: R0-PROFILE → E-D1 → E-D3 → E-P1 → E-P2 phải **tuần tự** (cùng hàm `draw_layer`).

---

## 8. Hệ quả

### 8.1 Thay đổi API công khai

- **macon-ui:** thêm `Invalidation`, `UiFrameStats`, `UiApp::frame_stats`, `Canvas::paint_key`, `Element::lazy` (có điều kiện).
- **Engine:** thêm `SegmentKey`, `SegmentPrimitive`, `Primitive::Segment`, `DisplayList::{push_segment, iter_flat}`, `FrameStats`, `FrameAttemptOutcome`, `RenderPath`, `DirectReason`, `GpuSample`, `ProfileLevel`, `MemoryProfile`, `CacheKind`, `CacheDesc`, `CacheHandle`, `CacheError`, `Reservation`, `MemoryPressure`, `MemoryStats`, `PlatformEvent::MemoryPressure`, các phương thức `Context` ở mục 4 (gồm `frame_attempt_id`, `register_cache`, `unregister_cache`, `set_cache_weight`, `try_reserve`, `release`), `OffscreenConfig::{with_profile_level, with_retained_target}`, `WindowConfig::with_damage_rendering` (từ E-D4), `OffscreenRenderer::last_frame_stats`.
- **Phá:** không có (mục 5).
- **Đổi hành vi:** `Primitive::Segment` với mã duyệt list; đếm viewport lồng; damage rendering khi bật (VRAM `R`; chép thêm một lần ở khung đi F/P/C, khung đi D không chép).

### 8.2 Rủi ro

- **R-1** Thiếu một phụ thuộc vẽ hoặc layout ⇒ UI cũ trên màn hình. Giảm: oracle và fuzz là điều kiện hoàn thành; danh sách phụ thuộc đóng (QĐ-3.4).
- **R-2** Pixel vẽ một phần lệch vẽ toàn khung trên driver thật dù bằng trên lavapipe. Giảm: oracle chạy cả trên RTX 5060 có giám sát; cờ opt-in.
- **R-3** Chép `R` tốn băng thông, có thể ăn hết lợi ích ở cửa sổ 4K. **Chưa đo.** Giảm: damage lớn kéo dài đi đường D không chép (QĐ-9.2); `T_partial` và `N` chỉ chốt bằng bench 1/5/25/50/100 % (E-D4); chi phí chép đo sớm ở R0-PROFILE.
- **R-4** `Arc<DisplayList>` cho mỗi node làm tăng cấp phát khi cây đổi nhiều. **Chưa đo.** Giảm: segment theo vai trò hoặc ranh giới, không bắt buộc mỗi node một segment (U-P1 đo).
- **R-5** Ước lượng byte sai ⇒ hạn mức vô nghĩa; byte thật vượt đơn vị sổ `(1 + ε)` lần, cộng đỉnh tạm khi cấp lại bộ đệm (QĐ-12.4). Giảm: QĐ-13, `ε` ghi số thật; đối chiếu `report_cache` mỗi khung.
- **R-6** `view` O(N) vẫn là trần cho app Elm lớn; memo cần `deps` đúng. Giảm: U-R4 chỉ khi có số; chế độ debug so `build`.
- **R-7** Va chạm tệp kéo dài các WP UI đang chạy. Giảm: chỉ U-R2a đi sớm; phần còn lại sau U6/U7.
- **R-8** Timestamp không có trên một số adapter (gồm có thể lavapipe) ⇒ thiếu số GPU. Giảm: `FrameStats::gpu = None`, không cổng theo thời gian.
- **R-9** Khóa segment băm 64 bit có thể trùng. Xác suất nhỏ nhưng khác 0. Giảm: engine phát hiện trùng trong một mức thì vẽ toàn khung và đếm (QĐ-8).
- **R-10** Chia hạn mức theo trọng số là tĩnh: cache ít dùng vẫn giữ phần của mình, cache bận bị `Denied` sớm. Giảm: chủ cache đổi trọng số theo vai trò (`set_cache_weight`); `reserve_denied` theo cache cho thấy chỗ thiếu; đổi sang chia theo nhu cầu cần sửa ADR kèm số đo.
- **R-11** Hạn mức hạ đột ngột (ẩn cửa sổ, đổi profile) để lại phần vượt tới khi chủ cache UI xử lý `MemoryPressure` (QĐ-12.4 (I2)). Giảm: cache engine đuổi đồng bộ; cận vượt bằng `L − L'` được test.
- **R-12** App vi phạm H8 (painter đọc đồng hồ hay dữ liệu chia sẻ) sẽ thấy canvas "đứng hình". Giảm: rustdoc và mẫu nhấp nháy (QĐ-6.1); T-C3 khoá hành vi; oracle K8 lộ lệch trong test của app.

---

## 9. Câu hỏi MỞ cho chủ dự án

> Các câu dưới đây cần **lời chủ dự án**. WP liên quan không merge phần phụ thuộc trước khi có câu trả lời.

1. **Q1 (chặn U-R2a)** Duyệt hợp đồng QĐ-1..QĐ-6 (bitset 4 bit, bảng phân loại, lan truyền, định danh, không đổi `Ui`, điều khoản H1–H8). Cho U-R2a merge **trước** U6/U7 (ngoại lệ ở [kế hoạch] 9.7)?
2. **Q2** Quy tắc "chưa bỏ qua `draw`" (ui@main `runtime.rs:17-18`) có áp cho engine không. Khi damage rỗng và `R` Hợp lệ: (a) đường C, vẫn chép `R` và present (khuyến nghị) hay (b) bỏ present (`outcome = SkippedNoDamage`)?
3. **Q3** Brief R0-BENCH có gồm `UiFrameStats` (bộ đếm và thời gian 4 pha UI) không. Nếu không, tách WP **U-STATS**?
4. **Q4** Xin `TIMESTAMP_QUERY` cho **mọi** cửa sổ khi adapter có, hay chỉ khi bật profiling từ lúc khởi động (biến môi trường)?
5. **Q5** Chấp nhận đổi hành vi "list có `Primitive::Segment`" với mã duyệt `DisplayList` (golden dump của macon-ui), với điều kiện `iter_flat` có trước?
6. **Q6** Có xem lại quy tắc "mọi sự kiện chuyển tới app đều đặt `dirty`" (ui@U6 `app.rs:611-613`, đổi hành vi) sau khi R0-BENCH có số `view_calls` không?
7. **Q7** Phụ thuộc mới cho đo và fuzz: (a) không thêm gì (xorshift tự viết; đo RSS) — khuyến nghị; hay (b) cho phép dev-dependency (`proptest`, một crate đếm cấp phát), phải đổi `Cargo.toml`, `Cargo.lock`, `deny.toml`?
8. **Q8** Khi cửa sổ ẩn: hạ hạn mức GPU Layer về **0** (thả `R` và lớp; hiện lại thì vẽ toàn khung) hay về mức LowMemory?
9. **Q9** Damage rendering: opt-in ở Alpha (mặc định tắt) và bật mặc định ở Beta sau khi có số trên RTX 5060 — đồng ý?
10. **Q10** Điểm quyết D1 (QĐ-17): PM quyết theo số R0 và báo lại, hay chủ dự án duyệt từng lần?
11. **Q11** Profile mặc định `Balanced`; trần cache chữ giữ 32 MiB tới khi R0-MEM có kế toán thật (QĐ-13) — đồng ý?
12. **Q12** Lịch dùng máy dev RTX 5060 cho các phép đo có giám sát (R0-PROFILE, E-D4, R0-BENCH, R0-MEM): ai chạy, khi nào?
13. **Q13** Số hiệu 0017 cho ADR này; 0015 vẫn giữ chỗ cho G3 (`docs/adr/README.md`).

### 9.1 Quyết định của chủ dự án (2026-12-13)

Chủ dự án trả lời Q1-Q13 bằng một bảng rút gọn. Cột "PM diễn giải" ghi cách PM hiểu; chủ dự án có thể đổi bất cứ dòng nào.

| Q | Trả lời của chủ dự án | PM diễn giải |
|---|---|---|
| Q1 | Duyệt hợp đồng sau khi sửa các P1. Cho U-R2a đi trước U6/U7 | QĐ-1..QĐ-6 được duyệt; điều kiện "sửa các P1" đã thực hiện (QĐ-12: kiểm ngân sách và đuổi trước cấp phát, lùi về vẽ toàn khung); U-R2a merge trước U6/U7 |
| Q2 | Damage rỗng vẫn present khi có `RedrawRequested` | Phương án (a): vẫn chép `R` và present |
| Q3 | Tích hợp `UiFrameStats` vào R0-BENCH | Không tách WP U-STATS |
| Q4 | Xin `TIMESTAMP_QUERY` nếu adapter hỗ trợ và phù hợp chính sách SharedGpu | Xin khi adapter có và chính sách SharedGpu (ADR 0014) cho phép; không bật khi chính sách cấm |
| Q5 | Đồng ý `Primitive::Segment`, nhưng iterator phải bảo toàn ngữ nghĩa clip | `iter_flat` có trước; tiêu chí nghiệm thu E-D1 gồm bất biến clip (so với danh sách phẳng cũ) |
| Q6 | Xem lại sau benchmark | Quy tắc "mọi sự kiện đều đặt `dirty`" giữ nguyên tới khi R0-BENCH có số `view_calls` |
| Q7 | Chưa thêm dependency | Phương án (a): xorshift tự viết, đo RSS, không đổi `Cargo.toml`/`deny.toml` |
| Q8 | Cho phép GPU Layer Cache về 0 khi cửa sổ ẩn lâu | Hạn mức GPU Layer về 0 khi ẩn lâu; hiện lại thì vẽ toàn khung rồi dựng lại `R` |
| Q9 | Alpha opt-in; Beta chỉ bật mặc định sau kiểm chứng | Như đề xuất; số đo RTX 5060 là điều kiện bật mặc định |
| Q10 | PM quyết dựa trên benchmark và báo cáo | PM quyết D1 theo số R0 và báo lại chủ dự án |
| Q11 | Balanced mặc định, giữ text cache 32 MiB tạm thời | Như đề xuất |
| Q12 | Benchmark trên RTX 5060 thật, chạy tuần tự | PM và agent tự chạy qua `pm/tools/gpu-run.sh` (khoá `gpu.lock`, một lượt mỗi lần); phần cần người xem bằng mắt vẫn do chủ dự án |
| Q13 | Đồng ý ADR 0017 | Trạng thái "Chấp nhận" |

---

## Chưa kiểm chứng

- Vẽ lại vùng trên `R` cho pixel trùng khít với vẽ toàn khung (QĐ-10): suy từ mã, chưa chạy. Chưa thử trên lavapipe, chưa thử trên RTX 5060.
- Biên quad glyph có phủ hết phần chữ tràn (nghiêng giả, dấu tiếng Việt chồng tầng) hay không.
- `SurfaceCapabilities::usages` trên Windows/RTX 5060 và lavapipe có `COPY_DST` không (quyết chép hay blit).
- lavapipe có `TIMESTAMP_QUERY` không. wgpu 31 có API nào cho "buffer age" không: đã tìm `damage` trong mã wgpu/wgpu-hal 31.0.1, chưa đọc hết API bề mặt.
- `present_with_damage` có tác dụng thật trên driver Vulkan của RTX 5060 (incremental present) không. DX12 bỏ qua (đọc mã).
- Chi phí băng thông của lần chép `R` → swapchain, điểm hoà vốn D/P (`T_partial`) và `N`; chi phí `Arc<DisplayList>` theo node; chi phí `classify` O(N): **chưa đo** (bench ở R0-PROFILE, E-D4).
- Cách đo VRAM thật trên Windows (công cụ, độ tin cậy).
- Sai số thật của ước lượng cache chữ #87 trên font khác Be Vietnam Pro.
- Trạng thái thật của các nhánh engine đang mở (E-TXT2, E-HEADLESS-INPUT, #87) và lịch merge của chúng.
- Nhánh U6 (`2e3652c`) chỉ có ở worktree cục bộ. Số dòng của U6 có thể đổi khi nhánh được đẩy hoặc rebase lên U5 mới.
- Phạm vi của U7, U-CANVAS, U-LIST, U-TABS, U-OVERLAY lấy từ [WPS-UI], chưa có mã để đối chiếu.
- Phép ánh xạ từ kết quả lấy texture và error scope sang `FrameAttemptOutcome` (QĐ-14.1) đọc từ `gpu/surface.rs` và `gpu/frame.rs`; chưa kiểm với present lỗi thật trên driver.
- Chi phí của `try_reserve`/`release` trên đường nóng của cache chữ (đặt trước theo khối, QĐ-12.3): **chưa đo**.
- Canvas giữ cache lệnh riêng trước U-R3 (mục 7.2, U-CANVAS): chưa có mã U-CANVAS để đối chiếu.
- Vẽ một phần với MSAA bật cho pixel trùng khít (QĐ-10): chưa kiểm, không khẳng định; P bị tắt khi MSAA bật tới khi oracle qua.
- `K_SCENE = 60` và `T_SCENE = 1 s` (QĐ-9.1, theo ADR 0015 QĐ-9): số đề xuất, chưa đo.
- Thuật toán phụ thuộc chính xác cho backdrop khi vẽ một phần: chưa có (ADR 0015 QĐ-9), nên khung có backdrop và `a > 0` vẽ toàn khung.

## Lịch sử

- 2026-12-13: Đề xuất (R0-ADR), soạn trên engine `3aee827`, macon-ui `f0bc57f` cùng các nhánh U4/U5/U6 ghi ở đầu tài liệu, theo [kế hoạch] (gồm mục 9 "Chỉnh của PM").

## Lịch sử sửa

- 2026-12-13: sửa theo 5 nhận xét của chủ dự án trên PR nháp #90 (trạng thái vẫn "Đề xuất"):
  1. **QĐ-12 (bộ nhớ):** kiểm ngân sách **trước** khi cấp phát (`try_reserve` → `Granted`/`Denied { shortfall }`); chủ cache tự đuổi LRU rồi hỏi lại; hết chỗ thì rơi về đường không cache (đường D cho `R`, không lưu mục cho cache CPU); `ResourceBudget` vẫn là trần cứng; cận đỉnh vượt giữa khung và test (QĐ-12.3, 12.4).
  2. **QĐ-14 (profiler):** bỏ `frame_index` và "`+ 1`"; tách `frame_attempt_id` và `presented_frame_id`, thêm `FrameAttemptOutcome`, ghép số GPU theo lần thử (`GpuSample`); `UiFrameStats` ghi id do engine cấp (QĐ-14.1, QĐ-15).
  3. **H2/QĐ-2 (canvas):** chốt một lần ở QĐ-6.1: painter chỉ chạy lại theo bảng K1–K8; `paint_key` là cách duy nhất để app ép; bỏ `cx.invalidate()` khỏi H2 (nêu lý do); test T-C1..T-C5 và điều khoản cho U-CANVAS.
  4. **QĐ-9 (fallback):** thêm đường D vẽ thẳng lên swapchain; máy trạng thái `R` với quy tắc bỏ, vô hiệu và quay lại; `T_partial`, `N` chỉ chốt bằng bench 1/5/25/50/100 % (E-D4); `WindowConfig::with_damage_rendering` dời sang E-D4.
  5. **QĐ-12.1–12.2 (vòng đời cache):** `CacheHandle` không `Clone`, `unregister_cache` tiêu thụ handle, drop không huỷ thì được quét; `ledger_id` và `generation` chống dùng nhầm; trùng `(name, instance)` bị từ chối; hạn mức chia theo trọng số có sàn, kèm công thức và quy tắc thêm/bớt giữa chừng.
- 2026-12-14: **đồng bộ với ADR 0015 (PR #92).** Chủ dự án duyệt ADR 0015 (Chấp nhận 2026-12-14), gồm Q10 của ADR 0015 (đồng ý các đề xuất sửa ADR 0017 ở mục 9.2, từng điểm) và Q13 của ADR 0015 (ADR 0015 là văn bản ghi nhận, ADR 0017 thêm dòng trỏ). Q10, Q13 ở đây là câu hỏi **của ADR 0015**, khác Q10, Q13 ở mục 9 của ADR này. Văn bản sửa tại chỗ, mỗi chỗ có dòng trỏ; không đổi quyết định nào ngoài mục 9.2 của ADR 0015. Đối chiếu ADR 0015 và mã ở `main` `2e8abfa`.
  1. **Điểm 1, QĐ-8:** bản ghi khung lưu `(TextureHandle, content_revision, biên pixel)` cho mỗi quad ảnh; damage do tài nguyên cộng biên của texture có revision đổi kể từ khung trước, kể cả khi segment không đổi.
  2. **Điểm 2, QĐ-8/QĐ-9/QĐ-9.1/QĐ-9.2 (và QĐ-11 cho khớp):** (a) kích hoạt toàn khung "khung có backdrop và `a > 0`"; (b) quy tắc "`R` được muốn", hàng "Tắt cờ" chỉ đưa `R` về Vắng khi không còn pass đọc cảnh trong `K_SCENE` khung; (c) khung có backdrop không đi D trừ phương án lùi khi không có `R`, cờ tắt và có backdrop ⇒ F (bộ chọn đường, bảng ba đường, đường F, QĐ-11); (d) `R` là `SceneTarget` của `TargetPool`; E-D3 phụ thuộc WP-RT1 (7.5).
  3. **Điểm 3, QĐ-12/QĐ-12.3:** `GpuLayer` gồm mọi texture engine giữ qua khung, kể cả mục rảnh của pool mọi loại target; bộ nhớ làm việc của khung chỉ chịu trần cứng; không thêm `CacheKind`.
  4. **Điểm 4, 7.6:** E-C* dùng `TargetPool`/`FramePlan`/`LayerKey`; E-C2 là `TargetOwner::Viewport/Layer`; FX15 và E-C1/E-C6 cùng một WP. Ghi ở dạng dòng trỏ; thiết kế chi tiết vẫn ở ADR con (khuyến nghị cho Q10 của ADR 0015 cho phép để điểm này tới ADR con; ràng buộc tương ứng đã có hiệu lực qua ADR 0015 QĐ-7, QĐ-11).
  5. **Điểm 5, QĐ-10 (và bộ chọn đường QĐ-9.2):** MSAA bật thì không khẳng định trùng khít và không đi đường P tới khi oracle của E-D3 với MSAA qua trên lavapipe và RTX 5060.
  6. **Điểm 6, QĐ-8:** bản ghi khung lưu `quality_used` cho mỗi phần tử hiệu ứng; đường C vẫn dùng khi chưa đến hạn thử lại và không có damage; phần tử thiếu chất lượng không coi là đã đạt; thử lại theo `budget_generation` và `T_RETRY` (đồng hồ, không theo số khung), chi tiết ở ADR 0015 QĐ-15.
  - Mục 9.2 của ADR 0015 có 6 điểm; không có điểm 7.
- 2026-12-14: làm rõ sau review Codex của PR #102 (không đổi quyết định):
  1. **QĐ-8, QĐ-9 (hàng C), QĐ-9.2:** khung có backdrop và `a = 0` đi C chỉ khi cờ damage rendering bật; cờ tắt thì bộ chọn trả F trước C. Thêm ca kiểm bộ chọn (E-D4) cho cả hai giá trị của cờ.
  2. **QĐ-9.1, QĐ-9.2:** ghi thứ tự trần cứng rồi sổ cái khi tạo `R`, và nhánh lùi nếu đã đặt trước ở sổ cái mà trần cứng từ chối (`release` ngay, `R` vẫn Vắng, số byte giữ không tăng); thêm ca kiểm vào E-D3.
  3. **QĐ-12.3, E-D3:** ca thiếu ngân sách dẫn chiếu phương án lùi của backdrop (nền tint, `effects_skipped`); ảnh oracle phải dựng với backdrop ở phương án lùi.
  4. **QĐ-12:** định nghĩa `GpuLayer` nêu rõ ngoại lệ atlas (thuộc loại `Atlas`).
- 2026-12-14: **bổ sung QĐ-8 theo ADR 0019 (PR #104), mục 11, M-9.** Chủ dự án chấp nhận 2026-12-14 ("Chấp nhận bổ sung ADR 0017 QĐ-8. Damage bounds phải bao gồm toàn bộ vùng ảnh hưởng của chuỗi hiệu ứng."). ADR 0019 là văn bản ghi nhận thay đổi; chỗ sửa có dòng trỏ "sửa bởi ADR 0019, M-9". Không đổi quyết định nào khác.
  1. **QĐ-8:** thêm mục "Lớp và hiệu ứng": biên damage của lớp và của hình có bóng là biên `paint` của `effect_chain_bounds` (ADR 0019 QĐ-12), nới theo lề cộng dồn của chuỗi hiệu ứng; lớp là khối nguyên như viewport, mọi thay đổi trong lớp làm hỏng cả biên `paint`, cũ ∪ mới.
- 2026-12-14: **issue #112, chỉ sửa chữ** (không đổi quyết định). **QĐ-12.3 bước 4:** bỏ chữ "`R` là thứ bị thả **đầu tiên**", thay bằng thứ tự của ADR 0015 QĐ-4 (trần cứng trước `try_reserve`; thang từ chối: mục rảnh của pool, cache lớp, `R`, rồi mới bỏ primitive). Lý do: QĐ-9.1 (hàng "Trần cứng không còn chỗ" và thứ tự hai phép kiểm khi tạo `R`) và ADR 0015 QĐ-4 đã ghi thứ tự đó; mã trên `main` `b151d0d` cũng kiểm trần cứng rồi thả mục rảnh trước khi bỏ (`gpu/draw.rs:326-340`) và chỉ `try_reserve` hạn mức mềm ở cuối khung (`gpu/viewport.rs:261-276`).
- 2026-12-15: **ghi chú theo quyết định của chủ dự án cho E-D3a** (chỉ thêm ghi chú, không đổi quyết định đã duyệt). QĐ-9.2 (sau gạch "Cho tới khi E-D4 merge") và mục 7.5 hàng E-D3, E-D4: E-D3a = D/F, P/C ở E-D3b; ngưỡng tạm 25 % và 4 khung dùng cho offscreen là tham số nội bộ, không phải API cấu hình ổn định, tới E-D4; E-D4 benchmark và chốt ngưỡng chính thức trước khi mở API damage rendering cho cửa sổ; `R` ở module riêng là ngoại lệ tạm thời ở ADR 0015 QĐ-7 (bắt buộc chuyển sang `TargetPool` trong WP-RT1).
- 2026-12-18: **issue #111, chỉ sửa chữ** theo quyết định của chủ dự án (2026-12-17), khớp mã E-D2 (`damage/merge.rs`: so `<=`, `MergeConfig::DEFAULT` K 8 ngưỡng 25 %, `N_MAX_REGIONS` = 32). **QĐ-8 "Gộp vùng":** so ngưỡng bằng `<=` (trước ghi "nhỏ hơn"); trần gộp tham lam 32 vùng, đếm sau khi kẹp vào khung và khử trùng; ngưỡng 25 % áp cho từng bước gộp, không phải giới hạn phần thừa cuối cùng; K = 8 và ngưỡng 25 % là tạm thời, chờ benchmark RTX 5060 (#111, issue giữ mở). **QĐ-9:** `a` dùng `damage_px_merged`. Không đổi tiêu chí kiểm thử hay quy tắc chốt `T_partial`, `N`.
- 2026-12-20: **issue #111, ghi quyết định của chủ dự án (2026-12-20)** (không đổi quyết định nào khác). Đối chiếu mã ở `main` `7337bb2`.
  1. **QĐ-8 "Gộp vùng":** so ngưỡng bằng `<=`: chữ đã khớp mã E-D2 từ lần sửa 2026-12-18, không sửa thêm.
  2. **QĐ-9:** `a` dùng `damage_px_merged` (sau gộp) để chọn đường vẽ toàn khung hay một phần: chữ đã đúng từ lần sửa 2026-12-18. Mã khớp: bộ chọn đường nhận `FrameDamage { px: damage.px_merged, .. }` (`gpu/draw.rs`, `gpu/retained/policy.rs`).
  3. **QĐ-8 "Gộp vùng":** K = 8 và trần gộp tham lam 32 vùng được giữ, không còn là số tạm (lần sửa 2026-12-18 ghi K = 8 là tạm thời); thêm lý do (64 vùng 77–168 µs vượt ngân sách 0,1 ms; từ 33 vùng đi thẳng vào một hình bao) và phương án sau (gộp thô theo lưới).
  4. **QĐ-8 "Gộp vùng":** ngưỡng gộp 25 % vẫn tạm thời, chờ benchmark RTX 5060 của E-D4.
- 2026-12-22: ghi quyết định của chủ dự án 2026-12-21 cho WP-BACKDROP Q-K13 (khung đổi cỡ có pass đọc cảnh thử cấp `R` cỡ mới: bảng bỏ `R` ở QĐ-9.1, QĐ-9.2, QĐ-12.3, E-D5) và ngoại lệ Q-K14 cho thứ tự thả `R` (QĐ-9.1, QĐ-9.2, QĐ-12.3; chữ ở ADR 0015 QĐ-4 bước 3, sửa 16). **Thêm so với Q-K14** (quyết định không nói tới; theo QC chéo ADR và review độc lập 2026-12-22; Opus duyệt theo ủy quyền của chủ dự án, 2026-12-22): ngoại lệ đó gồm cả việc thả `R` bằng một lần dựng lại khi không còn backdrop đọc nó, và sau đó chỉ hỏi lại theo `budget_generation`/`T_RETRY`. Khung không có pass đọc cảnh không đổi.
- 2026-12-23 (**chấp nhận**): tự phục hồi khi mất GPU (ADR 0014 9.13). Chỗ sửa: bảng bỏ `R` ở QĐ-9.1 và gạch "Mất device" của E-D5. Không đổi máy trạng thái `R`. Chưa có mã.
- 2026-12-26 (**Chấp nhận 2026-12-26: chủ dự án giao Opus soát, chấp nhận**, PR #497; chưa có mã): QĐ-9.1 theo ADR 0015 QĐ-9 (sửa 22): khi cờ tắt, `R` còn hạn `T_SCENE = 1 s` (đề xuất, chưa đo); thêm hàng bỏ `R` khi khung có backdrop chạy gặp OOM thật (ADR 0019 mục 8.2, sửa 18). Truy vết: `changes/WP-BACKDROP-BASIC.md` mục 4, câu 5.
