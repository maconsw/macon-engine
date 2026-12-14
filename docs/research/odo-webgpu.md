# ĐO-WEBGPU: storage buffer cho stop gradient đọc trong fragment

Điều kiện chặn WP-GRAD (ADR 0019 mục 8.1, QĐ-11; `ENGINE-FX-PLAN` dòng WP-GRAD). Đo ngày 2026-12-15 trên home1 (Linux, lavapipe), nhánh `docs/grad-pre-measurements` từ `main` `9625017`.

## Nhu cầu của WP-GRAD (số lấy từ ADR 0019, không phải số mới)
- Pipeline gradient dự kiến: **1** storage buffer chỉ đọc (buffer paint của khung) ở fragment. Engine hiện chưa dùng storage buffer nào (`gpu/*.rs`, `gpu/*.wgsl`).
- `MAX_FRAME_PAINT_STOPS` = 65.536 (đề xuất, chưa chốt: QĐ-8, ĐO-MAX); 20 B/stop và 16 B/gradient (mục 6); một gradient có tối thiểu 2 stop (`graphics::gradient`).
- Trường hợp xấu nhất của một buffer paint: 65.536 × 20 + 32.768 × 16 = **1.835.008 B** (1,75 MiB).

## 1. Giới hạn hiệu lực của engine = `Limits::default()` của wgpu 31.0.1
Engine xin device với `..Default::default()` (`gpu/surface.rs:65-68`, `offscreen.rs:~183`, `gpu/context.rs:~285`). Nguồn: `wgpu-types-31.0.1/src/limits.rs` trong `~/.cargo` của home1 (`Limits::defaults()`, dòng 453-484), và số in ra từ `device.limits()` (mục 4).

| Trường | `Limits::default()` |
|---|---|
| `max_storage_buffers_per_shader_stage` | 8 |
| `max_storage_buffers_in_fragment_stage` (wgpu 31 **có** trường theo stage) | 8 |
| `max_storage_buffers_in_vertex_stage` | 8 |
| `max_storage_buffer_binding_size` | 134.217.728 B (128 MiB) |
| `max_buffer_size` | 268.435.456 B (256 MiB) |
| `max_uniform_buffer_binding_size` | 65.536 B (64 KiB) |

Ở wgpu 31 hai trường theo stage luôn bằng `max_storage_buffers_per_shader_stage` ngoài chế độ compat; chế độ compat **chưa được wgpu cài** (chú thích ở `limits.rs:182-202`, tham chiếu `gfx-rs/wgpu#8124`).

## 2. Giới hạn của WebGPU theo đặc tả và chế độ compatibility
**Đã tra (PM, 2026-12-15, tìm kiếm web; chưa đọc trực tiếp đặc tả W3C, chưa chạy trên trình duyệt):**
- `maxStorageBuffersInFragmentStage` mặc định **8** ở chế độ core WebGPU (bảng `GPUSupportedLimits` của MDN: https://developer.mozilla.org/docs/Web/API/GPUSupportedLimits; thống kê thiết bị: https://web3dsurvey.com/webgpu/limits/maxStorageBuffersInFragmentStage). Khớp với `Limits::default()` của wgpu 31 (8 ở fragment).
- Chế độ **compatibility**: một commit cũ của Dawn (https://dawn.googlesource.com/dawn/+/ac380332c8cdc29cb15c21034ccd5577e149a0e3%5E%21) ghi các giới hạn `maxStorage(Buffers|Textures)In(Fragment|Vertex)Stage` mặc định **0** ở compat (và bằng giới hạn theo stage ở core). Nguồn cũ, **chưa xác nhận lại** với đặc tả hiện hành; coi là "có thể KHÔNG có storage buffer ở fragment ở compat" cho tới khi kiểm.
- Chrome bật compat bằng `requestAdapter({ featureLevel: "compatibility" })` (https://developer.chrome.com/blog/new-in-webgpu-146); ứng dụng ở compat phải tự giữ trong giới hạn compat trừ khi bật `core-features-and-limits`.
Còn cần kiểm tay (không làm được ở phiên này): `(await navigator.gpu.requestAdapter()).limits` trong Chrome/Edge/Firefox/Safari và giá trị thật ở compat.

Bằng chứng gián tiếp có trong repo (không thay cho đặc tả): chú thích của `wgpu-types` nói `Limits::defaults()` "guaranteed to be supported by WebGPU" (`limits.rs:379-380`). Đó là lời của tác giả wgpu, chưa đối chiếu với đặc tả. Ngoài ra `Limits::downlevel_webgl2_defaults()` có `max_storage_buffers_per_shader_stage: 0` (`limits.rs:690-700`): trên đường WebGL2 không có storage buffer nào; ADR 0018 QĐ-7 để WebGL ngoài phạm vi.

## 3. Máy chưa đo
- WARP (DX12 phần mềm): **chưa đo** (cần máy của chủ dự án; quy tắc không test trên máy chủ).
- RTX 5060: **chưa đo** (cần máy của chủ dự án; quy tắc không test trên máy chủ).
- Trình duyệt (Chrome, Edge, Firefox, Safari): chưa đo.

## 4. Test native (đo thật)
Test: `gpu::limits_probe::paint_buffer_design_fits_default_limits` (`src/gpu/limits_probe.rs`, test đơn vị, khoá GPU của crate, `MACON_REQUIRE_GPU` bắt buộc có adapter phần mềm). Lệnh:

```sh
MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --lib limits_probe -- --nocapture
```

Test (a) khẳng định nhu cầu ở mục trên nằm trong `Limits::default()` và trong `device.limits()`; (b) dựng một pipeline thật với đúng một storage buffer chỉ đọc ở fragment (WGSL `var<storage, read>`) và một buffer 1.835.008 B làm bind group, trong error scope validation + OOM: không lỗi.

Adapter đo: llvmpipe (LLVM 15.0.7, 256 bit), Vulkan, `DeviceType::Cpu`.

| Nguồn | storage/stage | storage ở fragment | binding size | `max_buffer_size` |
|---|---|---|---|---|
| `Limits::default()` (hiệu lực của engine) | 8 | 8 | 134.217.728 | 268.435.456 |
| `device.limits()` trên llvmpipe | 8 | 8 | 134.217.728 | 268.435.456 |
| `adapter.limits()` trên llvmpipe (không dùng, chỉ để biết) | 48 | 48 | 134.217.728 | 2.147.483.647 |
| WARP, RTX 5060 | chưa đo | chưa đo | chưa đo | chưa đo |

`device.limits()` đúng bằng `Limits::default()`, xác nhận giới hạn hiệu lực không phải của adapter. Nhu cầu: 1 binding (dư 7), 1.835.008 B (binding size chứa được 73 lần; `max_buffer_size` còn rộng hơn).

## 5. Kết luận
| Nền | Kết luận | Cơ sở |
|---|---|---|
| (a) Native, `Limits::default()` | **ĐẠT** | Đo trên llvmpipe/Vulkan: 1 ≤ 8 storage buffer ở fragment; 1,75 MiB ≪ 128 MiB; pipeline, buffer và bind group thật dựng được không lỗi (chỉ tạo tài nguyên, chưa submit lượt vẽ, chưa kiểm layout dữ liệu gradient). Chỉ đo một adapter (phần mềm). |
| (b) WebGPU mặc định | **Chưa kết luận chính thức** | Chưa đọc đặc tả (mục 2). Bằng chứng gián tiếp thiên về ĐẠT: engine xin đúng `Limits::default()`, wgpu ghi giá trị đó được WebGPU bảo đảm. |
| (c) Compatibility mode | **Chưa kiểm; có dấu hiệu KHÔNG đạt (Dawn cũ: 0 storage buffer ở fragment)** | Chưa biết chế độ đó có cho storage buffer ở fragment không. wgpu 31 chưa cài chế độ này và engine không yêu cầu nó; ADR 0018 QĐ-7 chỉ WebGPU. |

Hệ quả cho chủ dự án: trong cấu hình đã đo (llvmpipe/Vulkan, `Limits::default()`), nhu cầu storage buffer của gradient nằm trong giới hạn và probe tạo được pipeline, buffer, bind group; chưa có số đo nào cho adapter thật, backend khác, lượt vẽ chạy thật hay layout dữ liệu gradient, nên chưa rút ra kết luận rộng hơn cho native. Với web, nên chốt (b) và (c) bằng đọc đặc tả và thử trình duyệt trước khi coi hết rủi ro; việc này không chặn bản native của WP-GRAD, chỉ chặn tuyên bố "chạy trên web".

Nếu (c) hoá ra KHÔNG cho storage buffer ở fragment và chủ dự án muốn hỗ trợ chế độ đó, phương án thay (chưa thiết kế, chưa đo, chi phí chỉ là hướng):
- **Uniform buffer:** `max_uniform_buffer_binding_size` mặc định 64 KiB ⇒ tối đa 3.276 stop mỗi binding (so với 65.536), tức trần giảm khoảng 20 lần; mảng uniform theo quy tắc layout WGSL cần stride bội 16 B nên 20 B/stop phải đóng lại (chưa kiểm bằng thử). Đổi shader và bộ mã hoá stop, thêm cơ chế tách khung khi vượt trần.
- **Texture stop:** lưu stop vào texture float, đọc bằng `textureLoad` (không dùng sampler; không phải ramp 256 mẫu bị loại ở kế hoạch). Không bị trần 64 KiB nhưng thêm đường tải texture và binding texture ở fragment; chi phí lớn hơn uniform.
Chủ dự án quyết trước khi viết shader nếu chế độ compatibility nằm trong phạm vi.

## Chưa kiểm (tóm tắt)
Đặc tả W3C đọc trực tiếp và giá trị thật theo trình duyệt; xác nhận lại chế độ compatibility (nguồn Dawn cũ); WARP; RTX 5060; adapter ngoài llvmpipe; backend khác Vulkan (DX12, Metal).
