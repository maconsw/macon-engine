# WIN-RESIZE-DIAG: cửa sổ mờ và giật khi kéo giãn trên Windows (chẩn đoán)

Nhánh `docs/win-resize-diag` từ `origin/main` `ae4032b`. Việc chẩn đoán: chỉ đọc mã và tài liệu, không sửa mã sản phẩm,
không chạy gì trên máy Windows. Chủ dự án đồng ý mở việc ngày 2026-12-18 (issue #154).

**Nhãn nguồn.** "đọc mã" = đọc tệp, chưa chạy; `tệp:dòng` trong `crates/macon-engine/` đọc ở `ae4032b`. Mã bên thứ ba
đọc trong registry của home1, đúng bản trong `Cargo.lock`: winit 0.30.13, wgpu/wgpu-core/wgpu-hal/wgpu-types 31.0.1.
"số của chủ dự án" = log ví dụ `msaa_window` (PR #148/#149) chạy bản release trên máy của chủ dự án ngày 2026-12-17.
"chưa đo" = cần chạy giao thức ở mục 4 trên máy đó.

## 0. Triệu chứng và số có sẵn

Windows 11, GPU thật, màn 200 Hz. Kéo cạnh cửa sổ thì hình mờ và giật; thả chuột thì rõ nét. Như nhau ở `off` và `x4`.
`msaa_window --seconds N` in mỗi giây fps và khoảng cách giữa hai lần `RedrawRequested` (p50/p95/max), kèm cờ
`(đổi cỡ)` nếu giây đó có `Resized`.

| Giây (số của chủ dự án) | `off` | `x4` |
|---|---|---|
| Đứng yên | p50 4,98–5,00 ms, p95 5,57–5,65 ms | p50 5,00 ms, p95 5,90 ms |
| Có `(đổi cỡ)`, nhịp đều | p50 16,47 / 16,67 ms, p95 ≈ 17,2–17,4 ms, max 45–49 ms | p50 8,9–10,3 ms, p95 10,4–17,0 ms, max 11–52 ms |
| Có `(đổi cỡ)`, lẫn | p50 9,0–10,7 ms, p95 16,7–26,1 ms, max 50–59 ms | p50 9,0 ms, p95 29,2 ms, max 54,5 ms |
| KHÔNG có `Resized` mà vẫn giật | p95 17,6–50,7 ms, max 57–82 ms; một giây p50 16,71 ms | p95 15,1–50,2 ms, max 36–199 ms; hai giây p50 16,62 / 16,70 ms |

Giây đầu mỗi lượt có cờ `(đổi cỡ)` vì `Resized` lúc mở cửa sổ; không tính vào bảng. Một "giây" của ví dụ dài hơn 1 s
khi khung thưa (dòng chỉ in ở khung đầu tiên sau mốc 1 s).

Ba điều rút ra, đều từ số trên, chưa đo trực tiếp:

1. Nhịp **16,6 ms (60 Hz) trên màn 200 Hz** xuất hiện cả ở giây KHÔNG có `Resized`. Vậy nhịp đó không thể chỉ do cấu
   hình lại bề mặt: phải có thứ gì khác đặt nhịp (vòng modal khi di chuyển cửa sổ, hoặc màn/trình ghép chạy 60 Hz, H3, H9).
2. Số đo gộp theo giây, lẫn lúc kéo và lúc đứng yên; không có thời điểm từng sự kiện, không có thời gian cấu hình, không có
   cỡ bề mặt lúc present. Không đủ để tách giả thuyết: mục 4 bổ sung đúng các số đó.
3. Log `x4` có giây `fps=1776 p50=0,03 ms`: vòng lặp quay rỗng, nhiều khả năng lúc cửa sổ thu nhỏ (mục 7), không phải
   kéo giãn.

## 1. Đường đi kéo giãn hiện tại trong engine (đọc mã)

| # | Ở đâu | Việc | Ghi chú |
|---|---|---|---|
| 1 | `src/platform/mod.rs:135` | vòng lặp `ControlFlow::Wait` | chỉ thức khi có sự kiện hoặc hẹn giờ |
| 2 | `src/platform/mod.rs:488-489` | `WindowEvent::Resized(physical)` → `renderer.resize(w, h)` NGAY, trước khi app biết | mỗi `Resized` một lần, không gộp |
| 3 | `src/gpu/surface.rs:111-121` | `should_configure` (bỏ qua nếu 0×0, trùng cỡ, mất device) → error scope → `apply_config` | lỗi scope hoãn tới khung sau (`deferred`) |
| 4 | `src/gpu/surface.rs:124-134` | đổi `config.width/height`, ước tính byte swapchain, **`Surface::configure`** (`:132`) | chi phí xem mục 2.2: chờ GPU/hàng present rỗi rồi tạo lại hoặc `ResizeBuffers` |
| 5 | `src/platform/mod.rs:490-500` | cập nhật thu nhỏ/áp lực bộ nhớ rồi phát `PlatformEvent::Resized { size, scale_factor }` (dp) | |
| 6 | `examples/msaa_window.rs:94-98` | app ghi cờ, gọi `ctx.request_redraw()` | |
| 7 | `src/runtime/loop_state.rs:208-216`, `src/platform/mod.rs:305` | `settle`: lệnh vẽ ngoài `RedrawRequested` KHÔNG present, chỉ hẹn khung | **không có vẽ đồng bộ trong `Resized`** |
| 8 | `src/platform/mod.rs:376-377` | `window.request_redraw()` | winit: `RedrawWindow(RDW_INTERNALPAINT)` (mục 2.1) |
| 9 | `src/platform/mod.rs:513-514` | `WM_PAINT` → `RedrawRequested` → `dispatch_event` | vẽ chỉ xảy ra ở đây |
| 10 | `src/platform/mod.rs:337`, `:342-348` | đọc `window.inner_size()` LÚC VẼ, gọi `renderer.render(.., physical)` | khung luôn vẽ theo cỡ cửa sổ lúc vẽ |
| 11 | `src/gpu/surface.rs:289-291` | cỡ lúc vẽ khác cỡ đã cấu hình → cấu hình lại ngay trong khung | đường gộp sẵn có, nhưng bước 2 đã cấu hình trước |
| 12 | `src/gpu/surface.rs:293-296` | `get_current_texture` (đo vào `acquire_ns`) | Fifo + độ trễ 2: có thể chờ vblank/khung trống |
| 13 | `src/gpu/surface.rs:297-308`, `src/gpu/recovery.rs:19-31` | `Outdated`/`Lost` → `configure` lại, bỏ khung, `NeedsRetry` (tối đa 3 lần liên tiếp); `Timeout` → thử lại | |
| 14 | `src/gpu/surface.rs:239` | `queue.present(frame)` (đo vào `present_ns`, `presented_at`) | |
| 15 | `src/gpu/draw.rs:421`, `:473-475` | `x4`: attachment nhiều mẫu xin từ pool THEO CỠ mỗi khung; `off`: không có attachment | cửa sổ đi đường trực tiếp, không có đích giữ lại |

Cấu hình bề mặt (đọc mã):

| Mục | Giá trị | Ở đâu |
|---|---|---|
| Backend | `InstanceDescriptor::new_without_display_handle()`: mọi backend, KHÔNG đọc `WGPU_BACKEND` | `src/gpu/surface.rs:65` |
| Adapter | `RequestAdapterOptions { compatible_surface, ..Default }`: `PowerPreference::None`, không sắp xếp; adapter đầu tiên theo thứ tự Vulkan, Metal, DX12, GL | `surface.rs:69-72`; wgpu-core `instance.rs:126-132`, `:532-539` |
| Present mode | `Fifo` | `surface.rs:87` |
| `desired_maximum_frame_latency` | 2 (DX12: 3 bộ đệm; Vulkan: `min_image_count` 3) | `surface.rs:28`, `:88`; wgpu-hal `dx12/mod.rs:1158`, `vulkan/swapchain/native.rs:228` |
| Alpha | `Opaque` nếu có, rồi `PreMultiplied`, `PostMultiplied`, `Inherit` | `surface.rs:569-575` |
| Định dạng | sRGB đầu tiên trong capabilities | `surface.rs:368-375` |
| Gộp nhiều `Resized` | không: mỗi `Resized` một `configure`; khung sau có thể `configure` thêm một lần nếu cỡ lại đổi | `platform/mod.rs:489`, `surface.rs:289` |

Suy ra từ mã: **backend mặc định trên máy Windows có driver Vulkan là Vulkan với swapchain gốc** (`VK_KHR_swapchain`),
không phải DX12. Chưa biết máy của chủ dự án chạy backend nào: engine không in ra. Đầu dò ở mục 4 in ra.

## 2. Hành vi bên thứ ba (đọc mã, bản trong `Cargo.lock`)

### 2.1 winit 0.30.13 trên Windows (`src/platform_impl/windows/`)

| Điểm | Hành vi | Ở đâu |
|---|---|---|
| `WM_ENTERSIZEMOVE` / `WM_EXITSIZEMOVE` | chỉ bật/tắt cờ `MARKER_IN_SIZE_MOVE`; không phát sự kiện, không hẹn giờ | `event_loop.rs:1201-1217` |
| Hẹn giờ trong vòng modal | **không có** (`SetTimer`/`WM_TIMER` không xuất hiện trong tệp) | `event_loop.rs` |
| `NewEvents` / `AboutToWait` | chỉ phát quanh `MsgWaitForMultipleObjectsEx` của vòng lặp winit; trong vòng modal của Windows thì không | `event_loop.rs:370-386`; `runner.rs:200-206`, `:280-327` |
| `WM_SIZE` | phát `Resized` ĐỒNG BỘ ngay trong lời gọi của vòng modal (bộ xử lý không bị mượn nên không đệm) | `event_loop.rs:1397-1418`; `runner.rs:208-223` |
| `request_redraw` | `RedrawWindow(hwnd, RDW_INTERNALPAINT)`; theo hành vi Win32, `WM_PAINT` chỉ được sinh khi hàng tin rỗng (ưu tiên thấp nhất) | `window.rs:152-158` |
| `WM_PAINT` | phát `RedrawRequested` trực tiếp, kể cả trong vòng modal; app xin vẽ tiếp trong lúc đó thì gọi lại `RedrawWindow` sau `DefWindowProcW` | `event_loop.rs:1276-1298` |
| Ngắt sau `RedrawRequested` | vòng `PeekMessage` của winit dừng sau mỗi `RedrawRequested` (không áp cho vòng modal) | `event_loop.rs:389-436`; `runner.rs:209-214` |

Hệ quả (suy ra từ mã winit cộng hành vi Win32, chưa đo): trong lúc kéo, khung chỉ được vẽ khi vòng modal của Windows hết
tin (giữa hai lần chuột di chuyển). Mỗi lần di chuyển chuột trong vòng modal đổi cỡ cửa sổ, sinh `WM_SIZE` → `Resized` →
`configure` của engine, đồng bộ, trước khi vòng modal lấy tin kế tiếp. Hẹn giờ của engine (`fire_due_timers` ở
`new_events`, `platform/mod.rs:464-468`) không chạy trong lúc kéo.

### 2.2 wgpu 31.0.1 trên Windows

| Điểm | DX12 | Vulkan gốc (mặc định khi có driver Vulkan) |
|---|---|---|
| Kiểu swapchain | DXGI flip, `DXGI_SWAP_EFFECT_FLIP_DISCARD`, `DXGI_SCALING_STRETCH` (cứng trong mã) | `VK_KHR_swapchain`; co giãn khi lệch cỡ do driver quyết định (wgpu không đặt) |
| `configure` | `wait_for_present_queue_idle` rồi `ResizeBuffers` (hoặc tạo mới), `SetMaximumFrameLatency` | `release_resources` → **`vkDeviceWaitIdle`** rồi `vkCreateSwapchainKHR` với `oldSwapchain` |
| Ở đâu | wgpu-hal `dx12/mod.rs:1129-1358`; `auxil/dxgi/swapchain.rs:59-83` | wgpu-hal `vulkan/mod.rs:1311-1328`; `vulkan/swapchain/native.rs:196-259`, `:437-461` |
| Khung đầu sau `configure` | `Present(1, DXGI_PRESENT_RESTART)`: bỏ khung cũ đang xếp hàng (comment của wgpu: tránh DWM co giãn khung cỡ cũ) | không có cơ chế tương đương |
| Ở đâu | `dx12/mod.rs:1489-1499` | |
| `acquire` | chờ waitable object (mặc định `Wait`) khi đã có đủ `latency` khung chờ | `vkAcquireNextImageKHR`; `OUT_OF_DATE` → `Outdated` |
| Ở đâu | `dx12/mod.rs:1376-1417`; wgpu-types `backend.rs:1014-1020` | `native.rs:463-540` |
| `Fifo` | `Present(1, 0)` | `VK_PRESENT_MODE_FIFO_KHR` |
| Kiểu thay thế | `Dx12SwapchainKind::DxgiFromVisual` (DirectComposition) | `VulkanSwapchainKind::DxgiFromHwnd/DxgiFromVisual` (mặc định `Native`) |
| Ở đâu | wgpu-types `backend.rs:696-712` | wgpu-types `backend.rs:794-833`; wgpu-hal `vulkan/instance.rs:703-735` |

wgpu-core `instance.rs:951-1051` không tự chờ GPU khi `configure`; việc chờ nằm ở HAL như bảng trên. `DXGI_SCALING_NONE` và
đồng bộ trình ghép (DirectComposition commit cùng khung) không chọn được qua API công khai của wgpu 31: muốn dùng phải
sửa wgpu (ngoài tầm engine).

## 3. Giả thuyết

Cơ chế chung của **mờ** (hành vi DWM với swapchain flip, không có mã để đọc): trình ghép ghép cửa sổ theo nhịp màn,
không chờ app. Khung nào có cỡ khác cỡ cửa sổ lúc
ghép thì bị co giãn (DX12: `DXGI_SCALING_STRETCH`). Khi kéo liên tục, khung mới nhất luôn chậm hơn cỡ cửa sổ một đoạn,
nên hình mờ suốt lúc kéo và rõ ngay khi dừng. Cơ chế của **giật**: khoảng giữa hai lần present dài (vòng modal, chi phí
cấu hình, nhịp từ nơi khác). Hai cơ chế cộng nhau: present thưa thì độ lệch cỡ càng lớn.

| H | Cơ chế | Dự đoán đo được | Thí nghiệm rẻ nhất phân biệt | Ai chạy | Khả năng hiện tại |
|---|---|---|---|---|---|
| H5 | DWM co giãn khung lệch cỡ (khung cũ, và cả khung mới vì luôn chậm hơn cỡ cửa sổ) | `present_lệch_cỡ` cao khi kéo; `trễ_resized_tới_present_đúng_cỡ` ≥ 1 vblank; `--draw-in-resized` làm cả hai giảm | đầu dò mặc định (mục 4.3) | máy chủ dự án | **cao** (giải thích "rõ khi dừng"; wgpu tự ghi nhận vấn đề này ở `dx12/mod.rs:1492-1495`) |
| H3 | vòng modal: `RedrawRequested` chỉ đến từ `WM_PAINT` ưu tiên thấp; mỗi lần chuột di chuyển là một `WM_SIZE` đồng bộ; không có `NewEvents`/hẹn giờ | khoảng present khi DI CHUYỂN (không đổi cỡ) cũng dài; `resized_mỗi_present` > 1 khi kéo nhanh | đầu dò: so nhóm "di chuyển" với "đứng yên" trong cùng lượt | máy chủ dự án | **cao** (số ở mục 0: giật cả ở giây không có `Resized`) |
| H1 | `configure` đắt mỗi `Resized`: Vulkan `vkDeviceWaitIdle` + tạo swapchain; DX12 chờ hàng present + `ResizeBuffers` | `configure_us` p50 ≥ 1 vblank (5 ms ở 200 Hz); khoảng present khi kéo ≈ `configure` × `resized_mỗi_present` + vẽ | đầu dò: `configure_us`; rồi `--backend dx12` so `--backend vulkan` | máy chủ dự án; home1 đo được `configure` trên llvmpipe nhưng không đại diện | **trung bình** |
| H7 | `Resized` dồn không gộp: mỗi cái một `configure` (2.1, bước 2 ở mục 1) | `resized_mỗi_present` p95 ≥ 2; `--configure redraw` giảm số `configure` và khoảng present | đầu dò `--configure redraw` | máy chủ dự án | trung bình (chỉ đáng kể nếu H1 đúng) |
| H9 | nhịp 60 Hz đến từ ngoài engine: cửa sổ nằm trên/qua màn 60 Hz, hoặc trình ghép giảm nhịp khi kéo | khoảng present ≈ 16,7 ms cả khi đứng yên ở một vị trí nào đó; không đổi theo backend/present mode | hỏi số màn và tần số; giữ cửa sổ trong màn 200 Hz; đầu dò nhóm "đứng yên" | chủ dự án | chưa biết |
| H4 | `Fifo` + độ trễ 2 (3 bộ đệm): khung cỡ mới lên màn sau 1–2 vblank; `acquire` chờ | `acquire_khi_kéo_us` p95 ≥ 1 vblank; `--present mailbox --latency 1` giảm trễ resize→present | đầu dò hai cờ đó | máy chủ dự án | thấp–trung bình (5–10 ms ở 200 Hz, không giải thích 50–80 ms) |
| H6 | tạo lại tài nguyên theo cỡ mỗi bước (attachment `x4` theo cỡ, `draw.rs:421`) | `frame_khi_kéo_us` của `msaa_window` `x4` ≫ `off` | `msaa_window --csv` ở `off` và `x4` | máy chủ dự án | **thấp**: `off` không có attachment mà triệu chứng như nhau (mục 0) |
| H8 | atlas/cache chữ mất khi độ phân giải đổi từng pixel | `prev_bytes_uploaded`, `prev_shapes` khác 0 ở mọi khung khi kéo | `msaa_window --csv` | máy chủ dự án | **rất thấp**: kéo không đổi scale; atlas glyph khoá theo `cosmic_text::CacheKey` (font, glyph, cỡ chữ, ô dưới-pixel), không theo cỡ cửa sổ (`gpu/text_render.rs:161`), và chỉ xoá khi tràn (`gpu/draw.rs:354`) (đọc mã) |
| H2 | vẽ đồng bộ trong `Resized` với khung chưa hiệu lực | — | — | — | **bác bỏ bằng mã**: engine không vẽ ngoài `RedrawRequested` (`loop_state.rs:208-216`, `platform/mod.rs:305`, `:341`) |

## 4. Đo lường đề xuất

### 4.1 Chỉ số tối thiểu

| Chỉ số | Đầu dò `resize_probe` (cột CSV) | `msaa_window --csv` (đường engine thật) |
|---|---|---|
| Thời điểm `Resized` | `t_ms` dòng `resized` | `t_ms` dòng `resized` |
| Thời gian `configure` | `configure_us` (đo quanh `Surface::configure`) | gián tiếp: `gap_before_us` của `resized` (gồm `configure` của engine và việc của Windows) |
| Bắt đầu / kết thúc vẽ | `acquire_us`, `draw_us` | `prev_frame_us`, `prev_acquire_us`, `prev_encode_us` (profiler mức `Timings`) |
| Thời gian present | `present_us` | `prev_present_us` |
| Khoảng giữa hai present | `interval_ms` | `prev_present_interval_ms` |
| Số `Resized` giữa hai khung | `resizes_since_present` | `resizes_since_redraw` |
| Khung lệch cỡ lúc present (mờ) | `stale` (cỡ cửa sổ ≠ cỡ bề mặt ngay trước present) | không có (engine không lộ cỡ bề mặt) |
| Di chuyển cửa sổ | dòng `moved` (winit phát `Moved` từ `WM_WINDOWPOSCHANGED`, `event_loop.rs:1380-1395`) | không có (engine bỏ `Moved`, `platform/mod.rs:578`) |

Đo trong VÍ DỤ, không trong lõi engine: `msaa_window` chỉ dùng API công khai (`Context::set_profile_level`,
`Context::frame_stats`); `resize_probe` là ví dụ mới dùng thẳng winit + wgpu, chép lựa chọn bề mặt của engine và đổi
từng lựa chọn bằng cờ, để thử cách sửa mà không đụng `src/`.

### 4.2 Vá nháp

`instrument.patch`, ngoài repo (thư mục tạm của PM), KHÔNG commit; áp được lên `ae4032b` (`git apply --check`).

| Tệp | Nội dung |
|---|---|
| `examples/msaa_window.rs` (+166 dòng) | cờ `--csv PATH`: bật profiler `Timings`, một dòng mỗi `Resized`/`RedrawRequested`, cuối lượt in dòng `DIAG` (p50/p95/max) |
| `examples/resize_probe.rs` (mới, 562 dòng) | đầu dò: `--backend auto/vulkan/dx12/gl`, `--present fifo/mailbox/immediate`, `--latency N`, `--configure resized/redraw`, `--draw-in-resized`, `--seconds N`, `--csv PATH`; hình sọc 1 px (co giãn thì nhoè); cuối lượt in dòng `PROBE` |

Đã kiểm trên home1 (Linux, cây tạm ngoài worktree): `cargo fmt --check`, `cargo clippy -p macon-engine --examples --locked
-- -D warnings`, `cargo check -p macon-engine --examples --locked`: qua. Vá không có mã `cfg(windows)`: mọi dòng đều biên
dịch trên Linux. **CHƯA kiểm**: chạy thật (home1 không có màn hình), mọi hành vi trên Windows, đường `--backend dx12`.

### 4.3 Giao thức cho chủ dự án (MỘT lệnh)

Ở gốc repo đã áp vá, màn 200 Hz, cửa sổ nằm trọn trong màn đó, không chạy gì nặng khác:

```powershell
cargo run --release -p macon-engine --example resize_probe -- --seconds 40 --csv target/probe-base.csv
```

Trong 40 giây:

| Giây | Làm |
|---|---|
| 0–5 | để yên |
| 5–15 | giữ thanh tiêu đề, kéo DI CHUYỂN cửa sổ qua lại (không đổi cỡ) |
| 15–20 | để yên |
| 20–35 | giữ cạnh PHẢI, kéo ra vào liên tục khoảng 2 lần mỗi giây, biên độ khoảng 300 px |
| 35–40 | để yên; chương trình tự thoát |

Gửi lại: các dòng `PROBE` trên màn hình (dòng đầu có adapter, backend, driver), tệp `target/probe-base.csv`, số màn hình và
tần số quét từng màn. Nếu được, lặp lại cùng lệnh sau khi đặt màn về 60 Hz (đổi tên tệp CSV).

### 4.4 Đọc kết quả (bảng quyết định)

`v` = một vblank (5 ms ở 200 Hz, 16,7 ms ở 60 Hz). Dòng nào khớp thì kết luận ở cột cuối.

| Số đo (dòng `PROBE`) | Nếu | Thì |
|---|---|---|
| `khoảng_present_khi_di_chuyển_ms` | p50 ≈ `khoảng_present_khi_kéo_ms` p50 và ≫ v | H3 (hoặc H9) chính; H1/H7 không phải nguyên nhân chính của giật |
| `khoảng_present_khi_di_chuyển_ms` | p50 ≈ v, còn khi kéo ≫ v | giật đến từ đổi cỡ: xem `configure_us` |
| `configure_us` | p50 ≥ v (≥ 5 000 µs ở 200 Hz) | H1 đúng; chạy tiếp `--configure redraw` và `--backend dx12` (4.5) |
| `configure_us` | p95 < 1 000 µs | loại H1, loại H7 |
| `resized_mỗi_present_khi_kéo` | p95 ≥ 2 | H7 (và H3: `WM_PAINT` bị bỏ đói) |
| `resized` / 15 giây kéo | ≈ 60 mỗi giây | Windows chỉ đưa cỡ mới 60 lần/giây: trần đến từ hệ điều hành (H3/H9), không phải engine |
| `present_lệch_cỡ` | > 30% số present | H5 đúng (mờ là co giãn khung lệch cỡ) |
| `trễ_resized_tới_present_đúng_cỡ_ms` | p95 > 2v | H5 + H4: khung cỡ mới lên chậm |
| `acquire_khi_kéo_us` | p95 ≥ v | H4 (`Fifo` + độ trễ 2 chặn) |
| `khoảng_present_đứng_yên_ms` | p50 ≈ 16,7 ms trên màn 200 Hz | H9: nhịp 60 Hz không do kéo |
| dòng đầu `backend=` | `Vulkan` | khớp suy luận mục 1; `Dx12` thì bảng 2.2 cột DX12 áp dụng |
| So với `msaa_window` của mục 0 | đầu dò (wgpu trần) giật như engine | vấn đề ở winit/wgpu/OS, không ở phần vẽ của engine (loại H6, H8) |

### 4.5 Thí nghiệm tiếp (chỉ khi PM yêu cầu, cùng thao tác, chỉ phần 20–35 giây)

| Cờ thêm | Thử cách sửa | Đạt nếu (so lượt mặc định) |
|---|---|---|
| `--configure redraw` | gộp `configure` (WP bước R1) | `configure_us` n giảm, khoảng present khi kéo giảm |
| `--draw-in-resized` | vẽ ngay trong `Resized` (R2) | `present_lệch_cỡ` và trễ resize→present giảm rõ, hình bớt nhoè |
| `--present mailbox --latency 1` | độ trễ thấp khi kéo (R3) | trễ resize→present giảm, `acquire` giảm |
| `--backend dx12` và `--backend vulkan` | chọn backend (R3) | `configure_us` và `present_lệch_cỡ` khác nhau rõ |
| `msaa_window off --seconds 40 --csv target/msaa-off.csv`, rồi `x4` | đường engine thật | `DIAG` gần đầu dò mặc định: engine không thêm chi phí đáng kể |

## 5. Mục tiêu đo được đề xuất cho WP sửa (chưa là cam kết)

Chưa có số đo nền theo mục 4: các ngưỡng là đề xuất, chốt lại sau lượt đo đầu. Đo bằng `resize_probe` hoặc `msaa_window
--csv` theo đúng thao tác 4.3, phần kéo cạnh phải.

| Chỉ số khi kéo | Màn 200 Hz (v = 5 ms) | Màn 60 Hz (v = 16,7 ms) |
|---|---|---|
| Khoảng present p50 | ≤ 1,2v = 6 ms | ≤ 1,2v = 20 ms |
| Khoảng present p95 | ≤ 2v = 10 ms | ≤ 2v = 33 ms |
| Khoảng present max (thao tác 15 giây) | ≤ 6v = 30 ms | ≤ 3v = 50 ms |
| Trễ `Resized` → present đúng cỡ, p95 | ≤ 2v = 10 ms | ≤ 2v = 33 ms |
| Độ mờ: số vblank liên tiếp tối đa hiện khung lệch cỡ | ≤ 2 | ≤ 2 |
| Sau khi thả chuột: khung đúng cỡ đầu tiên | ≤ 1v | ≤ 1v |

Độ mờ đo gián tiếp: từ CSV, chuỗi present liên tiếp có `stale = 1` nhân `interval_ms`, chia v. Không hết mờ hoàn toàn
được với DWM ghép bất đồng bộ và `DXGI_SCALING_STRETCH` cứng trong wgpu (mục 2.2); mục tiêu là giới hạn số vblank mờ.

CI: thời gian không làm cổng CI (ADR 0017 QĐ-16). Job Windows dùng WARP: không có màn thật, không có vblank thật, không có
người kéo nên không có vòng modal; đổi cỡ bằng chương trình (`request_inner_size`) không vào vòng modal và không cho biết DWM
co giãn gì. CI chỉ giữ được bất biến tất định, ví dụ "N `Resized` liên tiếp rồi một khung ⇒ đúng một `configure`" bằng
mô phỏng vòng lặp sẵn có (`platform/mod.rs`, kiểu `count_frames`), không cần GPU.

## 6. Bước sau đề xuất: WP-WIN-RESIZE

Thứ tự theo kết quả mục 4; bước nào giả thuyết của nó bị loại thì bỏ.

| Bước | Nội dung | Điều kiện mở | Cổng | Ngân sách |
|---|---|---|---|---|
| R0 | (tuỳ chủ dự án) đưa `resize_probe` và `msaa_window --csv` vào repo như ví dụ | chủ dự án muốn giữ công cụ | fmt, clippy, check ví dụ; chỉ `examples/` | ≤ 750 dòng ví dụ, 0 dòng `src/` |
| R1 | gộp `configure`: `Resized` chỉ ghi cỡ, cấu hình một lần ở đầu lần thử khung (đường `surface.rs:289` đã có); giữ ngữ nghĩa lỗi hoãn | H1 hoặc H7 đúng | test mô phỏng: N `Resized` + 1 khung ⇒ 1 `configure`; test vòng đời bề mặt hiện có xanh; chủ dự án đo lại 4.3 | ≤ 150 dòng `src/` + test |
| R2 | vẽ đồng bộ khi đổi cỡ: sau `Resized`, nếu app xin khung thì chạy đường `RedrawRequested` ngay trong callback `WM_SIZE` | H5 đúng và `--draw-in-resized` đạt (4.5) | test thứ tự sự kiện trong mô phỏng; số mục 5; không đổi hành vi ngoài lúc đổi cỡ | ≤ 250 dòng + test |
| R3 | độ trễ/present mode khi kéo, hoặc thứ tự backend trên Windows | 4.5 cho thấy lợi rõ | số mục 5 trên cả 60 và 200 Hz; không xấu đi lúc đứng yên | ≤ 100 dòng |
| R4 | `DXGI_SCALING_NONE`/DirectComposition đồng bộ | R1–R3 không đạt mục 5 | không làm trong engine: mở issue/PR ở wgpu (`auxil/dxgi/swapchain.rs:79` cứng) | — |

Cần chủ dự án quyết định:

1. Có chạy giao thức 4.3 trên máy của mình không (một lệnh, 40 giây), và có lặp ở 60 Hz không.
2. R0: giữ công cụ đo trong repo hay chỉ ngoài repo.
3. R2 đổi hợp đồng thời điểm: `RedrawRequested` có thể đến NGAY trong lần xử lý đổi cỡ (trong vòng modal của Windows). Có
   chấp nhận không; nếu có thì ghi vào ADR liên quan trước khi viết mã.
4. R3: engine có được chọn backend khác mặc định của wgpu trên Windows (ví dụ ưu tiên DX12) hoặc đổi độ trễ khi kéo không.
5. Mục tiêu ở mục 5: duyệt, sửa, hay chốt sau lượt đo đầu.

Việc cần người ngồi máy (đặt vào issue kiểu #116):

- [ ] Chạy 4.3 trên màn 200 Hz; gửi dòng `PROBE`, CSV, số màn và tần số.
- [ ] Lặp 4.3 khi màn đặt 60 Hz.
- [ ] Theo yêu cầu của PM: các biến thể 4.5 (mỗi lượt một cờ).
- [ ] Nhìn bằng mắt khi kéo: sọc 1 px của `resize_probe` có nhoè không, ở biến thể nào hết nhoè.
- [ ] Ghi GPU và driver (dòng đầu `PROBE` có sẵn).

## 7. Phát hiện phụ (ngoài phạm vi, chưa kiểm trên máy thật)

- **Quay rỗng khi thu nhỏ (đã sửa, issue #229: `LoopState::admit_redraw`).** `LoopState::apply` (`runtime/loop_state.rs:58-61`) vẫn xin khung khi app gọi
  `request_redraw` dù cửa sổ không vẽ được; `render` trả `SkippedHidden` không chờ gì (`gpu/surface.rs:191-196`). Ví dụ
  `msaa_window --seconds` xin khung mỗi lần nên quay khoảng 1 700 lần/giây khi thu nhỏ (`fps-x4.log`, `p50=0,03 ms`).
  Ứng dụng vẽ liên tục bằng `request_redraw` sẽ tốn CPU khi thu nhỏ; `RedrawMode::Continuous` thì không (`:69-71`).
- **Hẹn giờ đứng khi kéo (đã sửa, issue #230: `platform/alarm.rs`).** winit 0.30.13 không phát `NewEvents`/`AboutToWait` trong vòng modal (2.1), nên
  `request_redraw_after` và `MemoryPressure` không đến hạn trong lúc kéo hay di chuyển cửa sổ (`platform/mod.rs:464-480`).
  Hoạt ảnh dựa vào hẹn giờ sẽ dừng khi kéo.
- **`WGPU_BACKEND` không có tác dụng.** Engine dùng `new_without_display_handle()`, không dùng bản `_from_env`
  (wgpu-types `instance.rs:69-91`); muốn đổi backend để thử phải sửa mã hoặc dùng `resize_probe`.

## 8. Chưa kiểm

- Mọi số đo mới: chưa chạy trên Windows; giả thuyết ở mục 3 chỉ dựa trên đọc mã và log có sẵn ở mục 0.
- Backend thật trên máy của chủ dự án (suy luận Vulkan từ thứ tự của wgpu, chưa xác nhận).
- Cách driver Vulkan trên Windows co giãn khung lệch cỡ (wgpu không đặt; driver quyết định).
- Có màn thứ hai 60 Hz hay không (H9).
- Vá nháp chỉ biên dịch trên Linux; chưa chạy ở đâu.
- Lời giải thích cho nhịp 16,6 ms: chưa có; mục 4 đo để tách H3, H9, H1.
