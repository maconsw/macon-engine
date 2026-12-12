# ADR 0014 — Sở hữu GPU và SharedGpu (kèm hợp đồng Resource Registry G3 và gói việc G0 API-hygiene)

- **Trạng thái:** Chấp nhận có điều kiện (2026-12-12)
- **Ngày:** 2026-12-12
- **Phạm vi:**
  - G1 là quyết định kiến trúc (chọn phương án B, A dự phòng) — mục 3, 4, 6.
  - G2 (prototype kiểm chứng) **chưa bắt đầu**; chỉ bắt đầu khi các điều kiện ở mục 6.2 được chủ dự án xác nhận.
  - G3 (Resource Registry Contract) chỉ là phác thảo nguyên tắc, **chưa freeze** — mục 5.
  - Mục 9 — **Sửa đổi 2026-12-12 (sau tham vấn kỹ thuật, ba vòng)**: bổ sung và sửa thiết kế B; không đổi quyết định đã duyệt ở 6.1. Điểm ghi **[chờ xác nhận]** là đề xuất mới, chủ dự án xác nhận trước khi bắt đầu G2.
  - Mục 9.10 — **Sửa đổi vòng 4 — nhận xét chủ dự án 2026-12-12**: khóa tương đương adapter khi định danh mơ hồ, chữ ký surface cuối cùng, quy tắc `live_devices` và huỷ device dưới gate, đo song song trên một device phần cứng (X-B), tách "không còn device sống" với "không còn entry". Không đổi quyết định 6.1.
  - Mục 9.11 — **Sửa đổi vòng 5 — nhận xét chủ dự án về bản `decd570`**: huỷ device thất bại đưa registry vào trạng thái `Poisoned` dính, `acquire` lỗi ngay, không tự phục hồi trong G2 (9.11.1); G2 tách thành sáu gói nghiệm thu G2.1–G2.6, mỗi gói một PR riêng — ADR vẫn là một quyết định, chỉ triển khai theo giai đoạn (9.11.2). Không đổi quyết định 6.1.
  - Mục 9.12 — **Sửa đổi vòng 6 — chủ dự án: ưu tiên độ ổn định, sửa các lỗi đã biết**: chủ dự án duyệt đánh đổi chính của M-13, ba điểm con (a), (b), (c) vẫn chờ (9.12.1; ghi vào 6.1 #17).
- Số dòng mã (file:dòng) tính tại commit dd2c26a của `main`; có thể trôi theo thời gian. Đường dẫn không ghi gốc nằm trong `crates/macon-engine/src/`. Hành vi của wgpu đọc từ mã wgpu 31.0.1 (`wgpu-31.0.1`, `wgpu-types-31.0.1`, và từ sửa đổi vòng 2: `wgpu-core-31.0.1`, `wgpu-hal-31.0.1`), chưa thử chạy.
- Phạm vi cấu trúc repo: engine và UI là hai repo độc lập; không tách crate; không công khai `GpuContext` hay kiểu wgpu trong G1/G2.

---

## 1. Bối cảnh — hiện trạng (đã đọc mã)

### 1.1 Ai tạo Instance/Adapter/Device/Queue

| Đường | Nơi tạo | Instance | Adapter | Device/Queue | Khóa |
|---|---|---|---|---|---|
| Cửa sổ | `gpu/surface.rs:40-94` `Renderer::new`, gọi từ `platform/mod.rs:107` (trong `resumed`, `platform/mod.rs:219-237`) | riêng, `new_without_display_handle()` (`gpu/surface.rs:44`) | `compatible_surface: Some(&surface)` (`:48-52`) | `request_device(&Default::default())`, không xin feature (`:53`) | **Không có** |
| OffscreenRenderer | `offscreen.rs:121-141` | riêng (`:123`) | `force_fallback_adapter: prefer_software` (`:124-128`) | xin `TIMESTAMP_QUERY` nếu adapter có (`:131-136`) | `DEVICE_CREATION` (`:24`, `:122`) |
| Headless | `headless.rs:266-277` tạo lười `OffscreenRenderer` ở khung đầu | qua offscreen | qua offscreen | qua offscreen | khóa offscreen; không giữ khóa lúc chờ (`headless.rs:6`) |
| Test đơn vị lib | `gpu/scope.rs:37-54`, `gpu/surface.rs:393-417` | riêng | fallback | riêng | **Không có** |
| Test tích hợp | `tests/common/mod.rs:37-52` → `OffscreenRenderer::new` | qua offscreen | | | khóa offscreen; thêm `SERIAL` riêng ở `tests/budget.rs:16-20` |
| Ví dụ | `examples/present_probe.rs:85,95` tự tạo wgpu; các ví dụ khác qua `OffscreenRenderer::new` (vd `examples/offscreen_threads.rs:83-90`, nhiều luồng) | | | | probe: không |

- `Gpu` = `GpuCore {device, queue, rect_pipeline}` + `TextRenderer` + `ViewportPool` + timer + `Accounting` (`gpu/context.rs:12-27`). Lưu ý: không chỉ `rect_pipeline` mà cả `TextRenderer::new(&device, format)` và `ViewportPool::new(&device, format)` phụ thuộc định dạng đích (`gpu/context.rs:35-37`). Chúng vốn là phần riêng của bộ vẽ nên vẫn ở bộ vẽ; chỉ `device/queue` (cùng instance/adapter) chuyển sang `SharedGpu`.
- Tên `gpu/instance.rs` đã có (mã hoá instance của hình, không liên quan `wgpu::Instance`) ⇒ module mới nên đặt tên khác, đề xuất `gpu/shared.rs`.

### 1.2 Khóa hiện có
- `static DEVICE_CREATION: Mutex<()>` (`offscreen.rs:24`), `lock_gpu()` bỏ qua poison (`:26-30`); bao `new` (`:122`), `render` gồm `poll(wait_indefinitely)` (`:180`), `Drop` qua `Serialized` (`:33-53`). Tên "CREATION" sai nghĩa.
- Đường cửa sổ **không khóa** (`gpu/surface.rs:44-54`). Test đơn vị lib tạo device không khóa (`gpu/scope.rs:38`, `gpu/surface.rs:395`).

### 1.3 Vòng đời
- Cửa sổ: tạo một lần ở `resumed` (`platform/mod.rs:219-228`), `state: Option<Gfx>` (`:88`); huỷ khi `Runner` bị bỏ sau `run_app` (`:53-58`).
- Offscreen: ứng dụng sở hữu (`offscreen.rs:114-117`); huỷ dưới khóa (`:48-53`).
- Headless: `Driver.renderer: Option<OffscreenRenderer>` (`headless.rs:223`), tạo lười sau `App::event` (`:265-277`); hợp đồng "app không bao giờ vẽ thì không cần adapter GPU" (`headless.rs:166-167`). macon-ui dựa vào hợp đồng này (nhánh `chore/bump-engine-main` của repo macon-ui, `crates/macon-ui/tests/engine_contract.rs:666-667`; không kiểm lại trong repo này).

### 1.4 Mất device
- Cửa sổ: `attach_health` gắn `set_device_lost_callback` + `on_uncaptured_error` vào `GpuHealth` (`gpu/surface.rs:339-349`, `resource.rs:98-136`); chỉ báo, không tạo lại (`gpu/surface.rs:160-166`).
- Offscreen: **không** gắn callback; lỗi qua error scope / `poll` (`offscreen.rs:183-193`).
- Hai callback là **một ô mỗi device** (wgpu-31.0.1 `src/api/device.rs:691` `on_uncaptured_error` và `:871` `set_device_lost_callback`).
- Mất device **không** sinh lỗi error scope khi tạo tài nguyên trên device đã destroy; phát hiện chỉ qua callback, có thể trễ một khung (`runtime/frame.rs:27-29`).
- `Device::destroy()` **panic nếu còn `BufferView` sống** (wgpu-31.0.1 `src/api/device.rs:860-866`) — ảnh hưởng thiết kế test X-E/X-J (không destroy khi buffer đọc về đang map).

### 1.5 Dữ kiện đa device (trích tài liệu trong repo, không đo lại)
- `docs/research/p2-perf.md:14-31`: own-device + backend mặc định treo 6/21; **shared-instance crash 4/21**; **shared-device 0/39**.
- 17 luồng own-device treo/livelock; trộn GPU + WARP 0/3 lượt qua (`docs/research/gpu-concurrency.md:14-23`).
- lavapipe chạy song song bị SIGSEGV 4/10 (`docs/research/gpu-concurrency.md:44`) và 5/11 (`.github/workflows/ci.yml:100-101`) trước khi có khóa rộng, 20/20 lượt sạch sau khóa (`.github/workflows/ci.yml:100-103`).
- Tạo adapter + device ~0.2 s (`shared-device.md` trên nhánh `origin/e4-5-shared-device-research`; chỉ có trên nhánh đó).
- Đường cửa sổ với device dùng chung: **chưa đo**.

### 1.6 API wgpu 31 liên quan (đọc mã, chưa thử)
- `AdapterInfo {name, vendor, device, device_type, device_pci_bus_id, driver, driver_info, backend, …}` (wgpu-types-31.0.1 `src/adapter.rs:147-187`). Không có định danh duy nhất được bảo đảm; `device_pci_bus_id` có thể rỗng tuỳ backend (giả định chưa kiểm chứng 9, mục 4.8). `AdapterInfo` derive `Eq + Hash` (`:145`); `Adapter`/`Instance` chỉ derive `Debug, Clone` (wgpu-31.0.1 `src/api/adapter.rs:22`, `src/api/instance.rs:37`) ⇒ không so được handle adapter giữa hai Instance. Vòng 4, đọc mã wgpu-hal 31.0.1: Vulkan lấy bus ID từ `VK_EXT_pci_bus_info` nếu có, không có thì rỗng (`src/vulkan/adapter.rs:2507-2516`); DX12 **tra ngược** bus ID theo cặp VEN/DEV và trả thiết bị PCI **đầu tiên** khớp (`src/dx12/adapter.rs:1399-1540`) ⇒ hai GPU cùng model trên DX12 nhận **cùng** chuỗi bus ID; GLES và Metal để rỗng (`src/gles/adapter.rs:187-192`, `src/metal/mod.rs:476-485` qua `AdapterInfo::new`). Chưa chạy (giả định 23).
- `Device::is_surface_supported(&Surface)` (wgpu-31.0.1 `src/api/device.rs:135`) và `Adapter::is_surface_supported` (`src/api/adapter.rs:160`): kiểm được device **đã có** với surface mới.
- `Limits::check_limits(&allowed)` (wgpu-types-31.0.1 `src/limits.rs:913`): so giới hạn yêu cầu với giới hạn device.
- `DeviceLostReason {Unknown, Destroyed}` (wgpu-types-31.0.1 `src/lib.rs:678-683`).

---

## 2. Bối cảnh — vấn đề và ràng buộc

**Vấn đề.**
- (a) Nhiều Device/Instance cùng lúc treo/crash trên Windows và lavapipe, nguyên nhân gốc chưa rõ (không nằm trong mã engine; wgpu hay driver thì chưa phân biệt được — `docs/research/p2-perf.md`).
- (b) Khóa toàn cục chỉ bao offscreen; đường cửa sổ và test lib là lỗ hổng.
- (c) Khóa toàn cục tuần tự hoá mọi render offscreen (không tăng tốc song song) và chuyển một treo thành treo toàn tiến trình.
- (d) Texture API (ADR 0013, dự kiến, chưa duyệt) cần biết tài nguyên thuộc device nào trước khi chốt handle.

**Ràng buộc cứng.**
1. `unsafe_code = "forbid"` (`Cargo.toml:15`) — mọi phương án phải dùng API an toàn của wgpu.
2. Không lộ `wgpu`/`winit` trong chữ ký `pub` (`tools/check_boundaries.py:279-332`).
3. API OS/`raw_window_handle` chỉ trong `platform` (`tools/check_boundaries.py:33-39,58-73`). Hệ quả: Instance có display handle (cần cho GLES/Wayland) chỉ `platform` mới đưa vào được.
4. `runtime` không import `gpu`/`offscreen`/`platform`/`headless`; `headless` chỉ đi qua `offscreen` (`tools/check_boundaries.py:338-352`). `runtime` được dùng `crate::resource` (đang dùng, `runtime/context.rs:8`). Không thêm vòng phụ thuộc module.
5. Public API liên quan (đổi = breaking): `OffscreenRenderer::{new, render, set_budget, resource_stats, set_gpu_timing, take_gpu_time_ns, adapter_name}` (`offscreen.rs:119-201`); `OffscreenConfig { pub prefer_software }` (`offscreen.rs:55-60`); `HeadlessConfig` (`headless.rs:35-51`); `platform::run(WindowConfig, App)` (`platform/mod.rs:35`); `WindowConfig {title, size}` (`runtime/event.rs:11-16`); `Context::{resource_stats, set_budget}` (`runtime/context.rs:94-103`); `ResourceBudget`, `ResourceStats`, `Diagnostics` (`resource.rs:29-82`); `graphics::image::ImageHandle` (`graphics/image.rs:310-315`). Năm struct cấu hình/số liệu (`OffscreenConfig`, `HeadlessConfig`, `WindowConfig`, `ResourceBudget`, `ResourceStats`) và `Diagnostics` **chưa** `#[non_exhaustive]` ⇒ thêm trường nào cũng phá mã dựng bằng struct literal (xử lý ở G0, mục 7).
6. macon-ui `main` (`b237f2f`, tại thời điểm viết) chỉ dùng `engine::geometry`; nhánh `chore/bump-engine-main` (`a588563`) đã dùng `HeadlessConfig`, `WindowConfig`, `ResourceBudget`, `OffscreenConfig` bằng literal (mục 7.2). Các số này thuộc repo macon-ui, không kiểm lại được trong repo này.
7. Đổi backend mặc định (bỏ GL) ngoài phạm vi; cần ADR riêng.
8. **Engine và UI là hai repo độc lập**: mọi thay đổi phá API phải đi qua bump `rev` ghim ở `macon-ui/Cargo.toml:13`; workflow `engine-compat.yml` của macon-ui build với engine **không ghim** mỗi đêm (`.github/workflows/engine-compat.yml:1-22`) ⇒ engine `main` phá API sẽ làm đỏ job này ngay.
9. **Không tách nhiều crate**: `SharedGpu`, registry, ID nằm trong crate `macon-engine`, `pub(crate)`.

---

## 3. Quyết định — các phương án

Quyết định của chủ dự án: **B — SharedGpu nội bộ do engine sở hữu: CHỌN.** **A — own-device + khóa mở rộng: DỰ PHÒNG** nếu G2 không đạt.

- **A. Giữ own-device mỗi bộ vẽ + khóa mở rộng.** Gom mọi chỗ tạo Instance/Adapter/Device vào một hàm giữ khóa, khóa cả `Renderer::new`/render/drop của cửa sổ, test lib dùng helper chung. Ưu: thay đổi nhỏ, không đổi chữ ký, có dữ liệu "khóa đủ" cho offscreen (`docs/research/gpu-concurrency.md`; `ci.yml:100-101`). Nhược: không chữa gốc; giữ tuần tự hoá mọi render; cửa sổ + offscreen chung khóa ⇒ một `poll(wait_indefinitely)` offscreen dài (`offscreen.rs:334`) làm **giật khung cửa sổ**; vẫn tốn ~0.2 s mỗi bộ vẽ (số ở 1.5, từ nhánh khác, chưa đo lại; con số 0.4 s của bản trước không có nguồn nên đã bỏ — vòng 4). Chi phí: S–M.
- **B. SharedGpu nội bộ do engine sở hữu (chọn).** Sổ đăng ký tiến trình giữ `Weak<SharedGpu>`; bộ vẽ giữ `Arc<SharedGpu>` và phần riêng. Ưu: đúng cấu hình đã đo 0/39 (shared-device; đó là spike wgpu thuần, chưa phải cài đặt trong engine); bỏ chi phí tạo device lặp; nền cho texture dùng chéo về sau; **không đổi chữ ký công khai**. Nhược: chỉ chia sẻ **Device** (shared-instance tệ hơn: crash 4/21); trộn phần cứng + phần mềm vẫn là 2 device đồng thời, chưa có số đo; đường cửa sổ cần adapter hỗ trợ surface; Instance không display handle (GLES/Wayland ngoài phạm vi phần cứng hiện có); mất device ảnh hưởng mọi bộ vẽ cùng device. Nhược điểm "khóa chung làm giật khung cửa sổ" của A **cũng áp dụng cho B** khi tiến trình có ≥2 device (mục 4.2, trường hợp 2; rủi ro R-2 ở 4.9). Chi phí: M–L.
- **C. `GpuContext` công khai** (ứng dụng tự tạo handle mờ): **HOÃN** tới quyết định Texture API; không công khai trong G1/G2. Thêm bề mặt API phải giữ ổn định; chốt sớm khi G2 chưa có số.
- **D. Interop wgpu ngoài** (ứng dụng đưa `wgpu::Device` vào): **NGOÀI PHẠM VI** — vi phạm ràng buộc 2, buộc semver engine vào semver wgpu; nếu cần thì làm sau Beta như tính năng tùy chọn có ADR riêng.

---

## 4. Quyết định — thiết kế được chấp nhận (B)

### 4.1 Thành phần nội bộ (tất cả `pub(crate)`, module `gpu/shared.rs`)

```
SharedGpu {                       // một wgpu::Device
    id: DeviceId,                 // u64 tăng dần, không tái dùng
    parts: Option<GpuParts>,      // vòng 4: instance, adapter, device, queue, khoản chờ mồ côi —
                                  // chỉ bị lấy ra và huỷ trong thân Drop, dưới gate (9.10.3)
    key: AdapterKey,              // vòng 4: khóa tương đương adapter (9.10.1), thay "adapter identity"
    descriptor: DeviceDescriptorKey,   // mục 4.2
    health: GpuHealth,            // NGUỒN DUY NHẤT về tình trạng device
    held_bytes: AtomicU64,        // tổng gpu_bytes_held của các bộ vẽ — chỉ đo, không chặn (mục 4.6);
                                  // nếu M-4 được duyệt: thay bằng DeviceLedger, bất biến B-1/B-2 (9.5)
}
DeviceRegistry: Mutex<Vec<RegistryEntry>>   // static, một cho cả tiến trình
RegistryEntry { key, descriptor, policy_hint, weak: Weak<SharedGpu>,
                teardown: Arc<TeardownState> }  // policy_hint: chỉ cho đường tắt bước 2;
                                                // teardown: trạng thái Pending/Done/Failed + Condvar,
                                                // do Drop đặt (9.10.6; Failed: vòng 5, 9.11.1)
GpuGate                                     // bảo vệ thao tác GPU khi ≥2 device (mục 4.2, 4.5)
RegistryHealth                              // vòng 5 (9.11.1): Healthy | Poisoned { reason, device_id, backend, adapter };
                                            // static OnceLock riêng, dính cả tiến trình, đặt khi huỷ device thất bại
```

Bộ vẽ (cửa sổ `Renderer`, `OffscreenRenderer` → `Gpu`) giữ `Arc<SharedGpu>` + phần riêng (pipeline theo định dạng, atlas, viewport pool, `Accounting`, `RendererId`; cửa sổ thêm surface). Một bộ vẽ **gắn với đúng một `DeviceId` suốt đời**, không bao giờ chuyển device. Vòng 4: phần riêng có đối tượng GPU nằm trong `GateScoped<_>` khai báo **trước** trường `Arc<SharedGpu>` (thứ tự huỷ trường, L10, 9.10.3).

### 4.2 Registry theo **khả năng tương thích**, không theo hardware/software

**Mô tả device (`DeviceDescriptorKey`)** — ghi lúc tạo, dùng để so khớp:

| Trường | Nguồn | Dùng để |
|---|---|---|
| backend | `AdapterInfo.backend` | so khớp bằng nhau |
| `AdapterKey` (vòng 4, thay "adapter identity") | `AdapterInfo` **đầy đủ** (gồm backend, `driver_info`, `device_pci_bus_id`) + `adapter.features()` + `adapter.limits()` + `adapter.get_downlevel_capabilities()` | so khớp bằng nhau; là **lớp tương đương** "engine không phân biệt được", **không** là định danh vật lý. Chỉ khi định danh **xác định** (Vulkan + bus ID khác rỗng) thì một khóa ứng với đúng một adapter vật lý; ngược lại (**mơ hồ**: DX12, GLES, Metal, adapter phần mềm, Vulkan không có bus ID) một khóa có thể gộp hai GPU cùng model (9.10.1; giả định 9, 23) |
| features | `device.features()` | yêu cầu ⊆ có |
| limits | `device.limits()` | `required.check_limits(&device_limits)` |
| health | `SharedGpu.health` | phải "khỏe" (chưa mất, chưa destroy) |
| surface | **vị từ**, không phải khóa: `device.is_surface_supported(&surface)` với surface dò tạo **từ `instance` của chính mục đó** qua `SurfaceSource` (9.1, 9.10.2); không bao giờ dùng surface của Instance khác | chỉ xét khi yêu cầu có surface |

**Yêu cầu (`DeviceRequest`)**: `{ policy: AdapterPolicy, required_features, required_limits, surface: Option<&dyn SurfaceSource> }` (sửa đổi 9.1: bản trước ghi `Option<&Surface>`, không dùng được vì surface gắn với Instance đã tạo ra nó, còn mỗi mục registry có Instance riêng). **Kết quả** (vòng 4, chữ ký cuối ở 9.10.2): `Result<Acquired, Error>`, `Acquired { surface: Option<GateScoped<wgpu::Surface<'static>>>, gpu: Arc<SharedGpu> }` (thứ tự trường và lớp bọc sửa sau phản biện vòng 4, 9.10.7 P1-2) — `surface` là `Some` khi và chỉ khi yêu cầu có surface, được tạo từ `gpu` đúng Instance của device trả về, đã qua `is_surface_supported`, **chưa** `configure`. `AdapterPolicy` = **chính sách chọn adapter**: `Default` (phần cứng ưu tiên, như hiện nay) | `Software` (`force_fallback_adapter`, từ `prefer_software`). Policy **không** là định danh và **không** nằm trong `AdapterKey`: hai policy có thể ra cùng một adapter (vd CI chỉ có lavapipe), một policy có thể ra adapter khác nhau trên máy Intel+NVIDIA. Hardware/software chỉ quyết định **adapter nào được xin**; device có dùng lại được hay không do `AdapterKey` + tương thích quyết định (9.10.1).

**Feature**: Beta dùng một hồ sơ feature chung của engine: `required = ∅`; `optional = TIMESTAMP_QUERY` — registry **luôn** xin optional nếu adapter có, bất kể bộ vẽ nào tạo device trước. Lý do: nếu không, `set_gpu_timing` (`offscreen.rs:150-158`) sẽ phụ thuộc thứ tự tạo (cửa sổ tạo trước, không xin feature `gpu/surface.rs:53`). Hệ quả: device cửa sổ có thêm `TIMESTAMP_QUERY` khi adapter hỗ trợ — chi phí chưa đo (giả định chưa kiểm chứng 10). **Limits**: Beta dùng `Limits::default()` như hiện nay; trường để sẵn cho sau. Sửa đổi: hồ sơ device (features + limits) do engine định **theo adapter**, không theo yêu cầu của bộ vẽ tạo trước, và không nâng theo từng yêu cầu (9.3); capabilities thực tế của device đã tạo được ghi lại (G7 tối thiểu, 9.7).

**Thuật toán tra/tạo** (toàn bộ dưới khóa registry, mục 4.5):
0. (Vòng 5, 9.11.1) `RegistryHealth` là `Poisoned` ⇒ trả `Error::Device` **ngay**, không chờ gì (không chờ khóa registry, vé gate hay cờ `teardown`, không dùng deadline), không tạo Instance, không dùng lại device sống. Kiểm ở đây (trước khi chờ khóa registry), lại sau **mỗi** lần chờ (khóa registry, vé gate, cờ `teardown`), và ngay trước `request_device` dưới gate.
1. Dọn mục **đã huỷ xong** (`Weak` chết **và** trạng thái `teardown` là `Done`). Sửa vòng 4 (9.10.6): mục có `Weak` chết nhưng chưa `Done` là mục **đang huỷ** — không dọn, vẫn **chiếm chỗ** khóa của nó. Vòng 5: mục `Failed` không bao giờ bị dọn (9.11.1).
2. **Đường tắt** — duyệt mục còn sống và khỏe: nếu `policy_hint` của mục (chính sách đã sinh ra mục; chỉ là gợi ý để khỏi gọi `request_adapter`, không phải định danh) = policy yêu cầu, features/limits thoả, và (nếu có surface) `is_surface_supported` trên surface dò tạo từ Instance **của mục** (9.1) ⇒ **dùng lại**, trả surface dò đó.
3. Không có ⇒ nếu còn mục **đang huỷ** bất kỳ: nhả gate và registry (thả hoãn các `Arc` tạm), chờ cờ `teardown` của các mục đó trên Condvar của chúng, rồi **làm lại từ bước 0** (9.10.6; không tạo device khi có device đang huỷ dở; vòng 5: mục chuyển sang `Failed` cũng đánh thức người chờ, bước 0 khi đó trả lỗi ngay, 9.11.1). Mọi lần chờ của cả lời gọi (registry, gate, `teardown`, qua mọi lần làm lại) dùng **một** deadline chung (9.10.7, P1-1). Hết mục đang huỷ ⇒ tạo `Instance` mới (không dùng chung Instance giữa device: shared-instance crash 4/21), tạo surface từ `SurfaceSource` **bằng Instance mới** (nếu có), `request_adapter(policy, compatible_surface)`, tính `AdapterKey` (9.10.1). Có mục sống, khỏe, **cùng `AdapterKey`** ⇒ **không** tạo device thứ hai (sửa vòng 4: so khóa tương đương đầy đủ, không so riêng identity; khóa trùng chỉ là **điều kiện cần**, việc dùng lại phải có **chứng minh tương thích** ở bước 3a):
   - 3a. Features/limits yêu cầu thoả hồ sơ của mục, và (nếu có surface) surface dò **mới tạo từ Instance của mục** qua `is_surface_supported` ⇒ **dùng lại** mục. Instance/Adapter vừa tạo và surface tạo từ Instance mới bị **bỏ** (thả trước khi trả về, dưới gate; surface của Instance bị bỏ không bao giờ được trả hay dùng, 9.10.2).
   - 3b. Không thoả ⇒ **lỗi rõ ràng** (`Error::Device` khi thiếu feature/limit, `Error::Surface` khi surface không hỗ trợ), không tạo device thứ hai (sửa đổi 9.3; lý do an toàn khi khóa mơ hồ: 9.10.1). Thông điệp bắt buộc nêu lý do, `DeviceId`, backend, tên adapter và loại khóa, phân biệt "trùng khóa mơ hồ, cấm device thứ hai" với lỗi surface thông thường (9.10.7, Q3).
   - Không có mục cùng khóa ⇒ `request_device` với hồ sơ engine theo adapter (9.7) ⇒ mục mới; surface đã tạo từ Instance mới chính là surface trả về.
4. Trả `Acquired { surface, gpu }` (9.10.2; surface trước `Arc`, 9.10.7 P1-2); mọi `Arc` tạm tạo trong lúc duyệt được gom vào danh sách thả hoãn và thả **sau** khi nhả gate và khóa registry (mục 4.5, L3, L10).

**Bảng chính sách 4 trường hợp:**

| Trường hợp | Nhận diện | Chính sách | Bảo vệ | Ghi nhận |
|---|---|---|---|---|
| 1. Cùng device | bước 2/3 trả mục có sẵn | dùng chung `Arc<SharedGpu>` | Giai đoạn 1: mọi thao tác GPU của mọi bộ vẽ (kể cả cửa sổ) qua gate độc quyền. Giai đoạn 2: khóa đọc, cho song song **chỉ sau khi G2 đạt** (X-B giai đoạn 2 — nhiều bộ vẽ cùng một device phần cứng, đo chồng lấn phạm vi gate và tiến độ, sửa vòng 4 —, X-G, X-M, X-N). Giao thức đầy đủ: bảng 9.8 | đếm số bộ vẽ trên device |
| 2. Hai device khác nhau cùng sống | `live_devices ≥ 2` (kể cả device đã mất chưa giải phóng, device dự phòng của cửa sổ, và device đang huỷ dở mà `Weak` đã chết — vòng 4, 9.10.3; và mục huỷ thất bại `Failed` — vòng 5, 9.11.1) | cho phép, nhưng **giữ cơ chế bảo vệ** tới khi kiểm chứng riêng (X-B, X-K, X-N): mọi thao tác GPU (tạo, render, submit, poll, destroy/drop, **`configure`, `get_current_texture`, `present`, tạo/thả surface dò**) của **mọi** device đi qua `GpuGate` chế độ độc quyền, ở **mọi** giai đoạn; L7 không nới gì ở chế độ này (bảng 9.8) | `GpuGate` độc quyền, **kể cả đường cửa sổ** (hiện chưa khóa) | log + bộ đếm "multi-device" |
| 3. Adapter không tương thích surface | bước 2 không có mục `is_surface_supported` | **dự phòng có kiểm soát**: tạo device riêng cho cửa sổ (Instance riêng, surface tạo từ Instance đó) dưới khóa registry; từ đó tiến trình rơi vào trường hợp 2. Nếu cũng thất bại ⇒ `Error::NoAdapter`/`Error::Surface` như hiện nay. Nếu adapter dự phòng có **cùng `AdapterKey`** với một mục khỏe ⇒ `Error::Surface`, không tạo device thứ hai (bước 3b; giữ bất biến 9.10.1, 9.3). Giới hạn đã biết khi khóa mơ hồ: máy hai GPU cùng model, device có sẵn ở GPU không present được ⇒ cửa sổ nhận `Error::Surface` (R-10; chủ dự án quyết, 6.2) | như trường hợp 2 | log + bộ đếm "surface fallback" (G2 X-C ghi số) |
| 4. Device đang mất / đã destroy | `GpuHealth` đã ghi nhận mất (hiện qua `lost_message().is_some()`, `resource.rs:117-123`) | **không tái sử dụng**: bước 2/3 bỏ qua; bộ vẽ cũ nhận lỗi nhất quán (4.3); bộ vẽ mới nhận device mới | device cũ còn sống tới khi bộ vẽ cuối thả ⇒ đếm vào trường hợp 2 | log lý do mất |

**Cơ chế `GpuGate` đề xuất** (chốt trong G2, không phải API; sửa vòng 4 cho khớp vòng 3: **không** dùng `std::sync::RwLock` — gate là khóa đọc/ghi **tự cài** bằng Mutex + Condvar với hàng vé FIFO cho yêu cầu độc quyền, 9.8; "khóa đọc"/"khóa ghi" dưới đây là hai chế độ của khóa tự cài đó) + `live_devices` (chỉ đổi khi giữ khóa ghi; vòng 4: `live_devices` = số `SharedGpu` **đã đăng ký và chưa hoàn tất huỷ** — tăng sau khi tạo xong và đăng ký xong, giảm chỉ sau khi mọi đối tượng GPU của device đã huỷ **thành công** (huỷ thất bại ⇒ không giảm, registry `Poisoned`, vòng 5, 9.11.1), cả hai dưới khóa ghi; quy tắc đầy đủ 9.10.3). "≥2 mục sống" trong mọi bảng chế độ được đo bằng `live_devices ≥ 2`, không bằng số `Weak` còn upgrade được (device đang huỷ dở vẫn được đếm). Thao tác của bộ vẽ lấy khóa đọc rồi kiểm `live_devices == 1`; nếu không (hoặc đang ở giai đoạn 1) thì nhả và lấy khóa ghi. Tạo/huỷ device luôn lấy khóa ghi. Chế độ (một/nhiều device) được xác định **mỗi lần lấy gate**, không nhớ từ lần trước (bảng 9.8). Rủi ro: một lần chờ GPU dài dưới khóa đọc chặn tạo device, kể cả khi chờ theo chỉ số submit riêng; vì vậy mọi lần chờ dưới gate là **chờ theo lát** (9.8). Chính sách ưu tiên writer của `std::sync::RwLock` tuỳ nền tảng, và một cờ "writer đang chờ" đơn thuần không định thứ tự **giữa các writer** ⇒ sửa vòng 3: gate là khóa tự cài (Mutex + Condvar) với **hàng vé FIFO** cho mọi yêu cầu độc quyền và luật không lấy lồng nhau (L9, giao thức đầy đủ ở 9.8); đo bằng X-N.

### 4.3 Device lost tập trung ở `SharedGpu`

- `SharedGpu` gắn **một lần** `set_device_lost_callback` + `on_uncaptured_error` lúc tạo; ghi vào `SharedGpu.health` (tái dùng `GpuHealth`, `resource.rs:101-136`). Bỏ `attach_health` riêng của cửa sổ (`gpu/surface.rs:339-349`). Không cần danh sách fan-out: mọi bộ vẽ đọc cùng một `health` qua `Arc`. Bộ vẽ **không** đăng ký đè callback (ô một-mỗi-device, 1.4); sửa đổi 9.2 đề xuất luật tĩnh giữ điều này.
- **Trạng thái lỗi nhất quán**: trước mỗi thao tác GPU, bộ vẽ kiểm `shared.health`. Mất ⇒ cửa sổ: `FrameOutcome::GpuError(Error::Device("device lost: …"))` + `surface_stalled` (như `gpu/surface.rs:139-143,160-166`); offscreen/headless: `Err(Error::Device("device lost: …"))` (offscreen **mới** có kiểm này). Cùng chuỗi lý do cho mọi bộ vẽ trên device (lần ghi đầu thắng, `resource.rs:108-115`).
- **Registry không trả device đã mất** *mà nó biết là đã mất*: bước 2/3 kiểm `health`. Giới hạn: callback có thể đến trễ (`runtime/frame.rs:27-29`) ⇒ một bộ vẽ mới có thể nhận device vừa mất mà chưa được ghi nhận; bộ vẽ báo mất từ **thao tác đầu tiên bắt đầu sau khi `health` đã ghi nhận** (sửa đổi 9.2; bản trước ghi "lần thao tác kế tiếp", mâu thuẫn với độ trễ callback). Không thể bảo đảm tuyệt đối; X-E/X-J đo cửa sổ thời gian này.
- **Không tự phục hồi**: engine không tạo lại device cho bộ vẽ đang có, không upload lại tài nguyên (G3). Ứng dụng muốn phục hồi phải thả bộ vẽ cũ và tạo bộ vẽ mới (offscreen/headless). Đường cửa sổ hiện **không có cách** tạo lại `Renderer` ngoài chạy lại `platform::run` — giới hạn đã có, ghi rõ trong tài liệu.
- **Kịch bản device mới khi bộ vẽ cũ còn giữ tài nguyên của device đã mất**: R1 giữ `Arc<SharedGpu(D1)>` + atlas/viewport/(sau G3: texture). D1 mất. R2 được tạo ⇒ registry bỏ qua D1, tạo D2. Lúc này D1 (đã mất, chưa giải phóng) + D2 cùng sống ⇒ trường hợp 2 (gate độc quyền). Thao tác của R1 ⇒ `Error::Device` (lost); `destroy_*` của R1 vẫn `Ok` (theo spike, `docs/research/e4-texture-api-spike.md:9-24`); handle của R1 đưa cho R2 ⇒ `Error::InvalidHandle` (khác `RendererId`). Thả R1 ⇒ `Weak` của D1 chết; `Drop` của D1 huỷ đối tượng GPU dưới gate rồi mới giảm `live_devices` (9.10.3); **mục** chết còn trong registry tới lần tra/dọn sau (9.10.5). `Weak` chết chỉ chứng minh engine không còn giữ `Arc`, **không** chứng minh VRAM/bộ nhớ driver đã trả (sửa đổi 9.4). Không được `destroy()` D1 khi buffer đọc về còn map (panic, mục 1.4). Kiểm bằng X-J.
- Lỗi uncaptured: gán cho **device**, không cho bộ vẽ. Cách hiện tại (so bộ đếm trước/sau khung, `gpu/surface.rs:167-175`) có thể gán nhầm lỗi của bộ vẽ khác cùng device khi chạy song song ⇒ giới hạn ghi rõ; X-M đo.

### 4.4 Định danh nội bộ tách bạch

| ID | Kiểu nội bộ | Cấp ở | Ghi chú |
|---|---|---|---|
| `DeviceId` | `u64`, `AtomicU64` tăng dần, không tái dùng | tạo `SharedGpu` | ghi vào mỗi mục tài nguyên |
| `RendererId` | `u64`, như trên | tạo `Gpu` | thay `next_context_id()` (`graphics/image.rs:317-322`); = trường `context` của handle công khai |
| `ResourceId` | `(RendererId, index u32, Generation)` | bảng generational | phần công khai giữ dạng `ImageHandle {context, index, generation}` trường riêng tư (`graphics/image.rs:310-315`) |
| `Generation` | `u32`, ô chạm `u32::MAX` bị loại | bảng | như `graphics/image.rs:337-339` |

- Mục trong bảng lưu cả `DeviceId` của tài nguyên ⇒ nội bộ có đủ dữ kiện nếu sau này muốn bảng theo device (thiết kế "không cản" device-level). Handle công khai **không** mang `DeviceId` (bộ vẽ ↔ device cố định).
- Không công khai các ID này. Có thể đưa `DeviceId` ra `Debug`/log.

### 4.5 `Weak` và không tạo trùng khi truy cập đồng thời

- Registry giữ `Weak<SharedGpu>`; device giải phóng khi bộ vẽ cuối thả. Hệ quả chấp nhận: tạo/thả tuần tự liên tục (vd test) sẽ tạo lại device mỗi lần (~0.2 s), không tệ hơn hiện nay.
- **Không tạo trùng**: tra + tạo device nằm **trọn trong một khóa registry toàn cục** (giữ cả ~0.2 s tạo device). Không dùng khóa theo từng khóa-khả-năng: khóa theo khóa sẽ cho **tạo hai device khác nhau song song**, đúng cấu hình nguy hiểm nhất (giả định chưa kiểm chứng 7). Đánh đổi: tạo bộ vẽ ở luồng khác phải chờ nhau (như `DEVICE_CREATION` hiện nay); dùng lại device có sẵn chỉ giữ khóa rất ngắn.
- **Luật chống deadlock** (bắt buộc, kiểm bằng review + X-N):
  - L1 — Thứ tự khóa: `registry` → `GpuGate` → khóa nội bộ của `GpuHealth`. Không bao giờ lấy `registry` khi đang giữ `GpuGate`.
  - L2 — Callback wgpu (device lost, uncaptured) **chỉ** đụng `GpuHealth` (Mutex/atomic riêng, `resource.rs:102-135`), không đụng registry hay gate. Lý do: callback có thể chạy đồng bộ bên trong `poll`/`destroy` trên luồng đang giữ gate/registry.
  - L3 — `Drop` của `SharedGpu` **không** lấy khóa registry (registry tự dọn mục ở lần tra sau; vòng 4: chỉ dọn mục mà `Drop` đã đặt cờ `teardown`, tức đã huỷ xong và đã giảm `live_devices` — mục `Weak` chết chưa có cờ vẫn chiếm chỗ, 9.10.6; `Drop` chỉ chạm `Arc<TeardownState>` riêng của mục, không chạm registry). `Arc` tạm do `Weak::upgrade` trong lúc duyệt phải được thả **sau** khi nhả khóa registry **và** gate (nếu nó là tham chiếu mạnh cuối, `Drop` sẽ lấy gate — đang giữ gate thì tự deadlock, L4; đang giữ registry thì kéo dài khóa registry). Cơ chế: danh sách thả hoãn (L10).
  - L4 — Không thả `Arc<SharedGpu>`/bộ vẽ khi đang giữ `GpuGate` (khóa không tái nhập ⇒ tự deadlock khi `Drop` xin gate). Cơ chế bảo đảm: L10.
  - L5 — "await-free": engine không có `async`; mọi future giải bằng `pollster::block_on` (vd `offscreen.rs:124,132`, `gpu/scope.rs:22-23`). Được phép `block_on` dưới khóa vì mã đồng bộ, nhưng **cấm** giữ khóa qua `.await` nếu sau này có API async; khi đó chuyển sang trạng thái "đang tạo" (in-flight + Condvar) thay vì giữ khóa.
  - L6 — Poison: bỏ qua như `lock_gpu()` (`offscreen.rs:26-30`); chỉ chèn mục vào registry **sau** khi tạo device thành công để panic giữa chừng không để lại mục hỏng. Vòng 4: tăng `live_devices` cùng lúc chèn mục (cùng vùng khóa ghi), đối tượng tạo dở do bộ giữ RAII của lần tạo huỷ **trong** gate khi lỗi/panic (9.10.3).
  - L7 (sửa đổi 9.8, vòng 2, **[chờ xác nhận]**) — Giao thức gate theo chế độ, bảng 9.8. (a) **Nhiều device** (≥2 mục sống), mọi giai đoạn: mọi thao tác GPU, **kể cả** `configure`/`get_current_texture`/`present`, giữ gate **độc quyền**; L7 không đưa thao tác nào ra ngoài gate ở chế độ này. (b) **Một device, giai đoạn 1**: như (a). (c) **Một device, giai đoạn 2** (chỉ sau khi G2 đạt): mọi thao tác, kể cả acquire/present, giữ khóa **đọc**, không độc quyền. Ở mọi chế độ: **cấm** `poll(wait_indefinitely)` dưới gate trong mã mới; chờ GPU theo lát có `timeout`, nhả gate giữa các lát (9.8).
  - L8 (sửa đổi 9.5, vòng 2) — Sổ ngân sách cấp device là **khóa lá** riêng (giữ O(1), không lấy khóa nào khác bên trong, không gọi wgpu bên trong); thứ tự: registry → gate → sổ. Không lấy registry/gate để kiểm ngân sách. Callback wgpu không chạm sổ (L2): callback hoàn tất submission chỉ ghi một atomic, việc trả byte làm trên luồng bộ vẽ (9.5).
  - L9 (sửa đổi 9.8, vòng 3, **[chờ xác nhận M-7]**) — **Không lấy gate lồng nhau**: luồng đang giữ gate (đọc hay độc quyền) không xin gate lần nữa, kể cả gián tiếp — không gọi vào bộ vẽ khác (API công khai hay bảo trì của nó), không thả `Arc<SharedGpu>`/bộ vẽ (L4) bên trong vùng gate. Dọn khoản chờ mồ côi cấp device (9.5 (d)) chạy trong **cùng** phạm vi gate đang giữ, không xin gate lại. Không nâng khóa đọc lên độc quyền tại chỗ: nhả rồi xin lại (vào cuối hàng vé). Mỗi lần lấy gate là một phạm vi RAII ở đúng một hàm cấp trên; build thử nghiệm assert bằng cờ thread-local "đang giữ gate" (X-N).
  - L10 (vòng 4, **[chờ xác nhận M-12]**) — **Huỷ dưới gate, thả tham chiếu mạnh ngoài gate.** (a) Mọi đối tượng GPU của bộ vẽ (surface, pipeline, atlas, viewport pool, buffer đọc về) nằm trong `GateScoped<T>` (= `Option<T>` + `Drop` lấy gate theo chế độ hiện hành, `take()` rồi huỷ `T`, ghi nhận, nhả gate — mở rộng mẫu `Serialized` có sẵn, `offscreen.rs:33-53`); `T` không chứa `Arc<SharedGpu>`. (b) Trong struct bộ vẽ, trường `GateScoped<_>` khai báo **trước** trường `Arc<SharedGpu>`; Rust huỷ trường theo thứ tự khai báo ⇒ phần GPU riêng huỷ xong dưới gate và gate đã nhả **trước** khi `Arc` bị thả. (c) `SharedGpu` giữ mọi đối tượng wgpu trong `parts: Option<GpuParts>`; thân `Drop` lấy gate độc quyền, `take()` và huỷ `GpuParts`, giảm `live_devices` (vòng 5: chỉ khi huỷ thành công; huỷ thất bại ⇒ không giảm, registry `Poisoned`, 9.11.1), rồi mới nhả gate ⇒ sau thân `Drop` không còn trường nào chứa đối tượng GPU (chỉ `Option::None`, id, health, sổ). (d) Mã giữ gate mà có thể nhận một `Arc<SharedGpu>`/bộ vẽ cần thả (Arc tạm của registry, Arc của lần tạo thất bại) đưa nó vào **danh sách thả hoãn** khai báo **trước** guard gate/registry và thả tường minh sau `drop(gate); drop(registry)`. Kiểm bằng review, cờ thread-local L9 (`Drop` của `SharedGpu` và của `GateScoped` assert cờ "đang giữ gate" đang **tắt** trước khi xin gate ⇒ vi phạm thành panic chẩn đoán trong build thử nghiệm thay vì deadlock) và X-Q.

### 4.6 Ngân sách

- **`ResourceBudget` là nguồn kế toán thống nhất cho tài nguyên của một bộ vẽ**: atlas, viewport, surface ước tính, đích/đọc về, và (G3) texture/image đều cộng vào `Accounting`/`gpu_bytes_held` (`gpu/context.rs:57-64`, `resource.rs:138-204`). Không có bộ đếm thứ hai: `ImageTable.max_bytes` (`graphics/image.rs:346-353`) phải bỏ hoặc nối vào `Accounting` để không đếm hai lần.
- **Dự trù cấp device (chưa thực thi trong Beta)**: `SharedGpu.held_bytes` = tổng `gpu_bytes_held` các bộ vẽ trên device, chỉ để đo/log. Rủi ro đã biết: tổng ngân sách riêng từng bộ vẽ có thể vượt VRAM thật của device; Beta chỉ bắt OOM thật qua error scope ⇒ `Error::Budget`/`FrameOutcome::ResourceExhausted` ở bộ vẽ đụng phải. Ngân sách cấp device là ADR sau.
  - **Sửa đổi 9.5 [chờ xác nhận]:** quota riêng từng bộ vẽ không chặn được tổng vượt VRAM; đề xuất cưỡng chế ngay trong G2/G3 bằng sổ đặt chỗ cấp device (`try_reserve`), trần mặc định suy từ ngân sách các bộ vẽ đang sống — một **chính sách quota**, không phải ước lượng VRAM khả dụng (vòng 2) — không thêm API công khai. Nếu chủ dự án không xác nhận, giữ nguyên câu trên (chỉ đo).
- Sửa tài liệu `resource.rs:10-28`: ngân sách theo bộ vẽ; VRAM dùng chung khi nhiều bộ vẽ cùng device.

### 4.7 Đường cửa sổ
- Surface tạo từ `instance` của mục ứng viên; kiểm `device.is_surface_supported` (wgpu `src/api/device.rs:135`). Không hỗ trợ ⇒ trường hợp 3. Surface **không** chuyển được giữa Instance: mỗi lần cần surface trên Instance khác thì **tạo mới** từ cửa sổ qua `SurfaceSource` (`platform/mod.rs:107` đã truyền `window.clone()`); surface của Instance bị bỏ (bước 3a) bị thả, không dùng lại. Cơ chế cụ thể (ai tạo, khi nào thả surface dò, cấm `configure` surface dò): sửa đổi 9.1; chữ ký cuối, nhiều cửa sổ, Android/iOS: 9.10.2.
- Dùng chung Device **không** có nghĩa dùng chung Surface hay `SurfaceConfiguration`: mỗi cửa sổ có surface, định dạng, alpha mode riêng (`gpu/surface.rs:58-80`), và pipeline theo định dạng riêng (1.1).
- Vòng đời Surface tách khỏi Device (suspend/resume, Android): sửa đổi 9.6.
- Instance không display handle (như nay, `gpu/surface.rs:44`): đủ cho Vulkan/DX12; GLES/Wayland cần display handle, chỉ `platform` cấp được — giới hạn ghi nhận, ngoài phần cứng hiện có.
- Khi tiến trình có ≥2 device (vd cửa sổ phần cứng + offscreen `prefer_software`), khung cửa sổ phải đi qua gate độc quyền ⇒ **có thể chờ lần chờ GPU của offscreen** (mã hiện tại: `poll(wait_indefinitely)`, `offscreen.rs:334`, dưới khóa lấy ở `:180`; thiết kế mới: chờ theo lát, 9.8, nên mỗi lần chặn bị giới hạn bởi độ dài lát) ⇒ giật khung. Ngược lại, acquire/present của cửa sổ cũng giữ gate độc quyền nên offscreen có thể chờ cửa sổ; thời lượng chặn của acquire/present **không có cận do engine bảo đảm** (sửa vòng 3, 9.8: wgpu-core đặt timeout acquire 1000 ms, present DX12 gọi thẳng API native). X-C phải có biến thể này. Ở **một device, giai đoạn 1**, đưa acquire/render/present của cửa sổ (hiện chạy đồng bộ trên event loop, **không** khóa: `platform/mod.rs:145`, `gpu/surface.rs:170`, `:185`, `:226`) vào gate độc quyền là **mở rộng miền chặn** so với hiện nay; X-C (biến thể 1 device) và X-M phải đo.

### 4.8 Điều CHƯA biết — giả định chưa kiểm chứng
1. Device chọn bằng `compatible_surface` của cửa sổ dùng tốt cho offscreen và ngược lại trên máy RTX 5060 — chưa thử.
2. Hai device đồng thời (phần cứng + WARP) trong chế độ chia sẻ không treo — chưa đo; cấu hình trộn là tệ nhất khi chưa khóa.
3. Device chung + render song song trên lavapipe không SIGSEGV — chưa đo (số 0/39 là Windows).
4. Error scope thread-local đủ cô lập lỗi giữa bộ vẽ — dựa tài liệu wgpu, chưa kiểm; lỗi bất đồng bộ (OOM lúc submit, uncaptured) vẫn có thể không gán đúng bộ vẽ.
5. Huỷ texture còn đang dùng trong submit chưa xong là an toàn (wgpu refcount) — mới có bằng chứng gián tiếp. Sửa đổi 9.4: "an toàn" chỉ áp cho **thả** (`drop`) đối tượng wgpu; huỷ tường minh (`destroy()`) với tài nguyên còn trong command đã encode chưa submit làm submit lỗi theo đọc mã (giả định 15), chưa chạy.
6. Gỡ khóa render không làm treo quay lại trên đường engine (khác spike: có pipeline, atlas, viewport, scope).
7. Nguyên nhân gốc có thể nằm ở bước tạo device nói chung (vd enumeration adapter); khi đó ngay cả "1 device mỗi adapter" vẫn cần khóa tạo — đã đưa vào thiết kế (4.5).
8. Ngưỡng hiệu năng ở 4.10 là đề xuất, không phải số đo.
9. (Sửa vòng 4) Thiết kế **không** còn giả định `AdapterInfo` phân biệt được adapter vật lý: `AdapterKey` là lớp tương đương, khóa mơ hồ được xử lý an toàn (9.10.1). Còn giả định: (a) với định danh xác định (Vulkan + bus ID), bus ID khác nhau ⇔ adapter vật lý khác nhau; (b) hai adapter khác model trên máy Intel+NVIDIA/AMD có `AdapterKey` khác nhau. Chưa có máy để thử (phần cứng AMD/Intel đang chờ).
10. Xin `TIMESTAMP_QUERY` cho device cửa sổ không đổi hiệu năng/độ ổn định.
11. `GpuGate` (vòng 3: hàng vé FIFO cho yêu cầu độc quyền, 9.8) không gây đói (starvation) tạo device khi có `poll` dài hoặc acquire/present chặn lâu.
12. Thời gian từ mất device tới khi callback ghi `health` đủ ngắn để X-J có ngưỡng ổn định.
13. (9.1) Tạo surface dò trên một cửa sổ từ Instance khác rồi thả, **không** `configure`, không làm hỏng surface chính thức **đang sống** của cửa sổ đó trên DX12/Vulkan (một số backend chỉ cho một swapchain mỗi cửa sổ). Vòng 2, đọc mã wgpu-hal 31.0.1: tạo surface **không** tạo swapchain và thả chỉ huỷ handle surface đó (chi tiết 9.1); **trên driver thật chưa kiểm chứng** ⇒ X-P (a2).
14. (9.6) Trình tự suspend/resume của winit 0.30 trên Android (thời điểm native window bị huỷ so với `suspended`, `Window` có dùng lại được sau `resumed`, định dạng surface có đổi) — chưa kiểm; engine hiện chưa bật feature Android của winit (`crates/macon-engine/Cargo.toml:23`).
15. (9.4) Trong wgpu 31.0.1, `Texture::destroy()` khi tài nguyên còn trong command đã encode chưa submit làm submit đó lỗi, còn `drop` thì không. Vòng 2: **đã đọc mã** (wgpu-core: `destroy` lấy mất tài nguyên nội bộ, `src/resource.rs:2040-2060`; submit gọi `try_inner` trên mọi texture được command dùng, `src/device/queue.rs:2295-2297`, lỗi ⇒ submit trả `None` và lỗi đi qua bộ xử lý lỗi của device, `:1931-1937`); **chưa chạy**; loại lỗi cụ thể (validation hay khác) khi tới error scope/uncaptured chưa kiểm.
16. (9.8) Ngữ nghĩa `poll(wait_indefinitely)` trên device chung. Vòng 2, **đã đọc mã**: chờ submission mới nhất **của device tại thời điểm poll** (gồm việc của bộ vẽ khác), không phải submit cuối của luồng gọi, không chờ submission xảy ra sau đó (wgpu-types-31.0.1 `src/lib.rs:284-320`); chờ theo chỉ số riêng được qua `PollType::Wait { submission_index: Some(..), .. }` (9.8). **Chưa chạy**; độ chính xác `timeout` theo từng backend chưa kiểm.
17. (9.7) `Limits::default()` đạt được trên GPU mobile mục tiêu và đủ cho target lớn (đích 4K, texture lớn) — chưa kiểm.
18. (9.5, sửa vòng 2) Trần ngân sách cấp device **là chính sách quota**, không phải ước lượng VRAM khả dụng: tổng dưới trần vẫn có thể OOM thật, và một bộ vẽ ngân sách lớn (dù không dùng) nâng trần cho mọi bộ vẽ cùng device. Không có số đo; wgpu không cho biết VRAM thật một cách bảo đảm.
19. (9.5, sửa vòng 3) `poll(PollType::Poll)` trong lần bảo trì tự hẹn lại (9.5) làm chạy callback hoàn tất submission của việc GPU đã xong, nên `pending_release` về 0 sau khi GPU xong cộng tối đa một chu kỳ bảo trì — chưa kiểm. Thời gian để **GPU** hoàn tất không có cận do engine bảo đảm.
20. (9.7, sửa vòng 3) Quy tắc "khả năng định dạng được phép trên device" mà G7 tái hiện (wgpu không có truy vấn công khai theo device, chỉ `Adapter::get_texture_format_features`) khớp đúng với `describe_format_features` của wgpu-core, gồm kiểm feature bắt buộc của định dạng và nhánh downlevel — đã đọc mã, chưa chạy; X-O phải kiểm bằng tạo tài nguyên thật.
21. (9.8, vòng 3) Thời lượng chặn của acquire/present dưới gate: wgpu-core 31.0.1 truyền timeout 1000 ms xuống `acquire_texture` của HAL (`src/present.rs:31`, `:189-192`); backend có tôn trọng timeout đó hay không chưa kiểm. `present` không có timeout từ wgpu: DX12 gọi thẳng `IDXGISwapChain3::Present` (`wgpu-hal-31.0.1 src/dx12/mod.rs:1502`); thời gian chặn tuỳ DXGI/driver — chưa kiểm.
22. (9.5, vòng 3) Trên device đã mất, `poll` và callback `on_submitted_work_done` còn chạy hay không — chưa kiểm; thiết kế không dựa vào chúng (khoản chờ của device đã mất được xoá sổ, 9.5).
23. (9.10.1, vòng 4) Đọc mã wgpu-hal 31.0.1 (1.6): DX12 tra bus ID theo VEN/DEV và lấy thiết bị PCI đầu tiên khớp ⇒ hai GPU cùng model nhận cùng bus ID; Vulkan dùng `VK_EXT_pci_bus_info` khi driver có; adapter phần mềm (WARP, lavapipe) không có bus ID. **Chưa chạy** trên máy hai GPU cùng model; lavapipe có báo bus ID hay không chưa kiểm (thiết kế coi là mơ hồ nếu rỗng, không phụ thuộc kết quả).
24. (9.10.3, vòng 4) Thả handle wgpu cuối cùng của `Device`/`Queue`/`Instance` trong `Drop` dưới gate là điểm cuối **engine** còn giữ tham chiếu; wgpu-core có chờ GPU rỗi hoặc trả bộ nhớ driver ngay tại đó hay hoãn — chưa kiểm. "Hoàn tất giải phóng" trong ADR này nghĩa là engine đã huỷ mọi đối tượng GPU thuộc phạm vi quản lý của nó, không phải VRAM đã về driver (9.4).
25. (9.10.1, vòng 4) Cùng một GPU vật lý lộ qua hai backend (vd DX12 và Vulkan) cho hai `AdapterKey` khác nhau ⇒ engine có thể tạo hai device trên cùng GPU; khi đó tiến trình ở chế độ nhiều device (gate độc quyền, trường hợp 2) và bộ đếm "multi-device" tăng. Tần suất thực tế (adapter mặc định có đổi backend theo `compatible_surface` hay không) chưa kiểm.
26. (9.11.1, vòng 5) Panic khi huỷ `GpuParts` có để lại device hoặc bộ nhớ driver còn sống bên trong wgpu hay không — **không biết và engine không quan sát được** (wgpu không có truy vấn cho việc này). Chính sách `Poisoned` không dựa vào câu trả lời: nó giả định trường hợp xấu nhất. Hook chèn lỗi của X-Q chỉ giả lập panic ở lớp bọc của engine, không tái hiện một panic thật bên trong wgpu.

### 4.9 Hệ quả — rủi ro
- R-1: Registry theo tương thích phức tạp hơn khóa theo hw/sw; lỗi logic so khớp ⇒ tạo trùng hoặc dùng sai device. Giảm bằng test thuần (không GPU) cho bộ so khớp + X-I/X-K.
- R-2: Đường cửa sổ vào gate khi ≥2 device ⇒ giật khung cửa sổ có thể xảy ra trong B (trước đây chỉ là nhược điểm của A).
- R-3: "Registry không trả device đã mất" chỉ đúng với mất đã được callback ghi nhận (4.3).
- R-4: Device cũ đã mất nhưng chưa giải phóng giữ VRAM/RAM tới khi ứng dụng thả bộ vẽ cũ.
- R-5 (9.5): SharedGpu gom miền lỗi **và** ngân sách: một device mất ảnh hưởng mọi cửa sổ/bộ vẽ trên nó; nhiều layer, MSAA, blur về sau khuếch đại áp lực VRAM trên một device.
- R-6 (9.6): vòng đời surface trên Android chưa được thiết kế trong mã (không có `suspended`); làm sau Beta mà không giữ tách Surface/Device thì phải đổi cấu trúc bộ vẽ cửa sổ.
- R-7 (9.8): offscreen đọc về chờ GPU trên device chung có thể làm khung cửa sổ trễ ngay cả khi chỉ có một device (chờ theo chỉ số riêng vẫn phải chờ việc đứng trước trên queue); chờ theo lát chỉ giới hạn thời gian giữ gate, không giảm thời gian chờ GPU.
- R-8 (9.5, sửa vòng 3): thời gian GPU hoàn tất không có cận; trong lúc chờ, `pending_release` giữ quota và bộ vẽ khác cùng device có thể bị từ chối cấp phát. Bảo trì tự hẹn lại (9.5) chỉ bảo đảm **có tiến độ** sau khi GPU xong (không đứng yên mãi), không rút ngắn thời gian GPU. Bảo trì đánh thức event loop định kỳ khi còn khoản chờ ⇒ tốn điện ít khi đứng yên; giới hạn bằng trần chu kỳ.
- R-9 (9.8, vòng 3): ở một device, giai đoạn 1, acquire/render/present của cửa sổ vào gate độc quyền là mở rộng miền chặn so với hiện nay (cửa sổ chưa khóa); acquire/present không có cận do engine bảo đảm (giả định 21).
- R-10 (9.10.1, vòng 4): khi khóa adapter mơ hồ, hai GPU cùng model bị gộp thành một lớp ⇒ engine dùng tối đa một device cho cả lớp (không tận dụng GPU thứ hai), và cửa sổ cần GPU kia để present nhận `Error::Surface` thay vì device thứ hai — thiết kế **chủ động từ chối** dù GPU còn lại có thể dùng được. Dùng lại sau khi kiểm surface trên đúng Instance có thể chọn GPU khác adapter vừa xin nhưng vẫn tương thích; khả năng present thực tế (hiệu năng, đường sao chép chéo adapter) chưa kiểm. Ngược lại, một GPU qua hai backend có thể thành hai device (giả định 25), được gate độc quyền bảo vệ.
- R-11 (9.10.3, vòng 4): `Drop` của bộ vẽ và `SharedGpu` lấy gate ⇒ thả bộ vẽ có thể chặn chờ gate (như `Serialized` hiện nay, `offscreen.rs:48-53`); vi phạm L10 là deadlock, chỉ phát hiện bằng assert của build thử nghiệm và review.
- R-12 (9.11.1, vòng 5): một lần huỷ device thất bại làm **mất khả năng tạo bộ vẽ mới cho cả tiến trình tới khi khởi động lại** (fail-safe có chủ đích, M-13; chủ dự án chấp nhận đánh đổi này ở vòng 6, 6.1 #17): `OffscreenRenderer::new`, lần tạo bộ vẽ lười của headless và khởi tạo bộ vẽ cửa sổ sau đó đều nhận `Error::Device`. Bộ vẽ đang sống trên device khác tiếp tục chạy (đề xuất M-13 (b)), nhưng mục hỏng vẫn được đếm trong `live_devices` nên còn ≥1 device khác sống là chế độ nhiều device (gate độc quyền) ở mọi giai đoạn. Không tự phục hồi trong G2.

### 4.10 Tiêu chí chấp nhận G2 (chấp nhận có điều kiện)

Prototype trên nhánh riêng, viết lại trên `main`; nhánh `e4-5-shared-device-research` chỉ để tham chiếu. An toàn chạy: tiến trình con, ngắt tiến trình ba lớp, giới hạn luồng/vòng, `CARGO_TARGET_DIR` riêng.

**Gói nghiệm thu (vòng 5, 9.11.2).** G2 được triển khai và nghiệm thu theo sáu gói G2.1–G2.6, mỗi gói một PR riêng với tiêu chí lấy từ các hàng dưới đây; mỗi hàng X-* thuộc đúng một gói (X-0 xuyên suốt; điểm chèn (P) của X-Q thuộc G2.4, phần còn lại của X-Q thuộc G2.2). Thiết kế vẫn là một; không có gì phải cài đặt trong một PR.

**Điều kiện bắt đầu bổ sung (sửa đổi 9.7, [chờ xác nhận]):** G7 tối thiểu (bản ghi capabilities của device đã tạo + hồ sơ device theo adapter, 9.3/9.7) có test thuần (X-0) trước khi chạy X-A…X-Q. Các hàng X-E, X-H, X-J, X-K, X-L, X-M dưới đây đã sửa theo mục 9; X-O, X-P là hàng mới. Vòng 4 (9.10): sửa X-0, X-A, X-B, X-H, X-I, X-K, X-N; thêm X-Q. Vòng 5 (9.11.1): X-Q thêm điểm chèn (P) "panic khi huỷ `GpuParts`" với tiêu chí `Poisoned`.

**Build thử nghiệm (vòng 4):** mọi bộ đếm, assert, hook chèn lỗi/trễ và hook `prune` nói tới trong bảng dưới nằm sau một **feature Cargo thử nghiệm** (tên chốt trong G2, mặc định tắt, không bật ở bản phát hành), lộ ra cho `tests/` và ví dụ qua một module `#[doc(hidden)]` chỉ trả số nguyên/cờ (không lộ kiểu wgpu, giữ ràng buộc 2); `cfg(test)` chỉ dùng cho test đơn vị trong `src/`. Giai đoạn 2 (gỡ khóa render) chỉ bật **trên nhánh prototype** để đo; chỉ vào `main` sau khi G2 đạt (6.1 #3) — không có vòng tròn giữa "G2 đạt" và "giai đoạn 2".

**Quy ước cột:** "Khóa GPU" = phải giữ khóa GPU cục bộ của máy kiểm thử (một tiến trình dùng GPU tại một thời điểm) trong suốt lượt chạy. "Console" = **người ngồi máy, phiên console vật lý, không RDP**; bắt buộc cho mọi lượt có cửa sổ thật và mọi lượt trên GPU phần cứng Windows đã **gỡ khóa render** (rủi ro TDR). Môi trường console và lịch người ngồi máy là điều kiện **Còn mở** (mục 6.2).

| # | Thí nghiệm | Lần chạy | Ngưỡng đạt | Khóa GPU | Console |
|---|---|---|---|---|---|
| X-0 | Tĩnh: fmt, clippy `-D warnings`, test, `check_boundaries` luật mới (Instance/Device chỉ tạo trong `gpu/shared.rs`, áp cả test lib); test thuần cho bộ so khớp registry (bảng 4.2, không GPU; vòng 4: bảng khóa xác định/mơ hồ/hai GPU cùng model giả lập, 9.10.1) | 1 | xanh | không | không |
| X-A | Stress offscreen trên đường engine: 17 luồng × 3 vòng, `Barrier`, nửa phần mềm, so pixel. **Sửa vòng 4:** trộn phần cứng + phần mềm = **2 device** ⇒ theo bảng 9.8 luôn ở chế độ nhiều device (gate độc quyền) ở **cả hai** giai đoạn; X-A đo an toàn của chế độ nhiều device và của việc gỡ khóa render cũ, **không** chứng minh song song trên một device (việc đó là X-B). Build thử nghiệm ghi chế độ gate của mọi thao tác: phải 100% độc quyền khi `live_devices ≥ 2` | Windows 100/giai đoạn; lavapipe CI 30 | 0 treo, 0 crash, 0 ảnh lệch; 0 thao tác dưới khóa đọc khi `live_devices ≥ 2` | có | giai đoạn 2 trên Windows phần cứng: **có** |
| X-B | **(Viết lại vòng 4) Nhiều bộ vẽ trên CÙNG MỘT device phần cứng**, cả giai đoạn 1 và 2. N ∈ {2, 4, 17} bộ vẽ offscreen policy `Default` (cùng `DeviceId`, assert `live_devices == 1` suốt lượt), mỗi luồng một bộ vẽ, `Barrier`, cảnh đủ nặng để thao tác kéo dài; biến thể có thêm một bộ vẽ cửa sổ cùng device (console). **Đo bằng instrumentation thật** trong build thử nghiệm (feature thử nghiệm, không bật ở bản phát hành): bộ đếm `ops_in_flight: AtomicUsize` tăng ngay **sau** khi lấy gate và giảm ngay **trước** khi nhả, bao mọi thao tác GPU của bộ vẽ (encode + submit, lát `poll`, tạo/thả tài nguyên); `max_overlap` cập nhật bằng `fetch_max`; nhật ký mỗi thao tác (luồng, loại, chế độ gate, t_vào, t_ra); **(sau phản biện vòng 4) dấu vết từng lời gọi wgpu** bên trong phạm vi gate (luồng, tên lời gọi — encode, `submit`, `poll` lát, tạo/thả tài nguyên —, thời điểm vào/ra) qua lớp bọc của build thử nghiệm. Biến thể phụ: lavapipe (một device phần mềm) cùng phép đo | Windows phần cứng 30/giai đoạn × mỗi N; lavapipe CI 30 (giai đoạn 2) | 0 treo/crash/ảnh lệch ở mọi lượt; **giai đoạn 1**: `max_overlap == 1` ở mọi lượt (tuần tự hoá có chủ đích), 100% thao tác ở chế độ độc quyền, 0 lỗi; **giai đoạn 2**: `max_overlap ≥ 2` ở **mọi** lượt N ≥ 2 (lượt không đạt chồng lấn = lượt không kiểm được, phải chạy lại, không tính là đạt) **và tiêu chí tiến độ**: mỗi lượt có ít nhất một cửa sổ chồng mà trong đó **mỗi** luồng tham gia **hoàn tất** (vào và ra) ít nhất một lời gọi wgpu (theo dấu vết); khả năng đạt ở mọi lượt chưa kiểm chứng; ghi phân bố số thao tác chồng lấn và tổng thời gian chồng lấn; 100% thao tác dưới khóa đọc. Kết luận giới hạn ở mức đã đo: chồng lấn **phạm vi giữ gate** và tiến độ phía CPU khi dùng chung Device/Queue; **không** chứng minh hai lời gọi tiến triển song song bên trong wgpu/driver (có thể xếp hàng ở khóa nội bộ), **không** khẳng định GPU thực thi song song (queue tuần tự). Đọc kết hợp (giữ từ bản trước): X-A lỗi mà X-B sạch ⇒ lỗi gắn với 2 device | có | giai đoạn 2 trên Windows phần cứng và biến thể cửa sổ: **có**; giai đoạn 1 không cửa sổ: không |
| X-C | Cửa sổ + offscreen cùng tiến trình 5 phút; 2 thứ tự tạo; **thêm biến thể offscreen `prefer_software` (2 device, gate độc quyền)**; ghi `is_surface_supported`, số lần dự phòng; **(vòng 3) mọi biến thể ghi thời gian giữ gate theo loại thao tác của cửa sổ (acquire, vẽ + submit, present) và thời gian offscreen chờ gate vì cửa sổ, p50/p99/max** — biến thể 1 device đo phần miền chặn mở rộng ở giai đoạn 1 (R-9) | 10 mỗi biến thể (5/thứ tự) | 0 treo/crash; không `surface_stalled`; ảnh offscreen khớp; p95 khung cửa sổ không tệ hơn `main` >10% (biến thể 1 device; ngưỡng đề xuất, giả định 8); biến thể 2 device: **ghi số**, ngưỡng do chủ dự án quyết sau khi có số | có | **có** |
| X-D | Cô lập error scope: luồng A gây validation error; luồng B vẽ sạch; biến thể 2 bộ vẽ cùng luồng | 1000 vòng × (WARP, RTX) | B thấy 0 lỗi; A thấy đúng số lỗi | có | không |
| X-E | Mất device: `device.destroy()` trên device chung (không có buffer đang map) | 20 × (phần mềm, phần cứng); CI lavapipe | mọi bộ vẽ trên device báo mất từ thao tác đầu tiên bắt đầu **sau khi `health` đã ghi nhận** (9.2), cùng lý do; thao tác trước thời điểm đó: ghi kết quả và độ trễ, không tính trượt; registry bỏ qua mục; bộ vẽ mới nhận device mới, vẽ đúng; không treo/panic | có | không |
| X-F | Hiệu năng: tạo bộ vẽ 2+; `examples/offscreen_threads` 1/2/4/8 luồng; khung cửa sổ p50/p95 | 3 lượt/cấu hình | tạo bộ vẽ 2+ trung vị < 50 ms (giả định chưa kiểm chứng 8); thông lượng offscreen không dưới `p2-perf.md:43-44` quá 10%; ngưỡng mềm | có | **có** (phần cửa sổ) |
| X-G | Toàn bộ `GPU_TESTS` song song với khóa render đã gỡ | lavapipe `workflow_dispatch` 30; Windows 20 | 0 SIGSEGV/treo; watchdog không bắn | có (Windows) | Windows phần cứng: **có** |
| X-H | Vòng đời: tạo/huỷ tuần tự 1000 lần; `Weak` chết sau bộ vẽ cuối; bộ nhớ ổn định | 3 | không tăng đơn điệu >10% sau 200 vòng đầu (giả định chưa kiểm chứng 8), đo bằng số đo bộ nhớ tiến trình/GPU của nền tảng, **không** suy từ `Weak` chết (9.4); cuối test, tách hai tiêu chí (sửa vòng 4, 9.10.5): (1) **không còn device sống** — `live_devices == 0` và mọi `Weak` trong registry không upgrade được; (2) **không còn entry** — sau một lần dọn tường minh (hook thử nghiệm `prune` hoặc một lần lookup), số mục = 0; trong suốt test số mục ≤ số device sống tại lần dọn trước + 1 (mục chết không phải rò VRAM) | có | không |
| X-I | **Không tạo trùng**: 17 luồng qua `Barrier` cùng gọi `OffscreenRenderer::new` cùng cấu hình, **giữ mọi bộ vẽ sống tới barrier cuối** rồi mới kiểm và thả (sau phản biện vòng 4: nếu thả sớm, nhiều `DeviceId` tuần tự vẫn hợp lệ nên phép đếm không chứng minh gì); thêm biến thể hai policy hội tụ cùng adapter (CI lavapipe: `prefer_software` true/false) | Windows 100; lavapipe 30 | **mọi** lượt: đúng 1 `DeviceId` cho mỗi `AdapterKey` (sửa vòng 4; đếm từ bộ đếm tạo device của **build thử nghiệm** — feature Cargo, không dùng `cfg(test)` vì test tích hợp trong `tests/` biên dịch thư viện không có `cfg(test)`; xem Quy ước cột); biến thể hội tụ trên lavapipe (khóa mơ hồ) vẫn đúng 1 `DeviceId`; 0 treo/crash | có | không (giai đoạn 1); giai đoạn 2 Windows phần cứng: có |
| X-J | **Device mới khi device cũ đã mất nhưng chưa giải phóng**: R1 giữ atlas/viewport (sau G3: texture); `destroy()` D1; tạo R2 trước khi thả R1; R1 render/thao tác; thả R1; biến thể mất device trong lúc R1 đang render ở luồng khác | 20 × (phần mềm, phần cứng); CI lavapipe 30 | R2 nhận `DeviceId` ≠ D1 và vẽ đúng pixel; R1 luôn `Error::Device` (lost) — không `Ok`, không panic — từ thao tác đầu tiên **sau khi** `health` ghi nhận; handle R1 dùng ở R2 ⇒ `InvalidHandle`; sau khi thả R1, engine không còn giữ D1 (`Weak` chết) — bộ nhớ D1 trả về hay chưa thì **ghi số** riêng, không suy từ `Weak` (9.4); ghi độ trễ callback (giả định chưa kiểm chứng 12) | có | không |
| X-K | **Adapter/backend không tương thích**: (a) test thuần bộ so khớp: bảng backend/`AdapterKey`/features/limits/health/surface, kể cả mô phỏng máy 2 GPU; **vòng 4: bảng bắt buộc ở 9.10.1** (khóa xác định, khóa mơ hồ, hai GPU cùng model giả lập trên DX12 và Vulkan có/không bus ID, policy khác cùng khóa, một GPU qua hai backend); (b) thật: RTX + WARP đồng thời 17 luồng (trường hợp 2, gate độc quyền); (c) yêu cầu limits/features vượt hồ sơ của device có sẵn **cùng `AdapterKey`** ⇒ lỗi rõ ràng, không tạo device thứ hai (sửa đổi 9.3; bản trước cho phép "device mới", xung đột X-N); (d) máy Intel+NVIDIA/AMD khi có; máy hai GPU cùng model khi có (ghi bus ID thật từng backend) | (a) 1, phủ 100% nhánh bảng 4.2 và bảng 9.10.1; (b) Windows 30; (d) 10 khi có máy | (a) xanh; (b) 0 treo/crash, đúng 2 `DeviceId`; (c) không dùng nhầm device, không có device thứ hai cùng `AdapterKey`; (d) ghi số, ghi loại khóa (xác định/mơ hồ) | (b)(d) có | (d) có cửa sổ: có |
| X-L | **Nhiều bộ vẽ chung ngân sách GPU**: N=4 bộ vẽ cùng device, ngân sách riêng khác nhau; vượt ngân sách ở một bộ vẽ; tổng ngân sách > VRAM giả định | 1 lượt × (lavapipe, WARP, RTX) + 10 lặp trên WARP | mỗi bộ vẽ `Error::Budget` đúng ngưỡng của chính nó, không ảnh hưởng bộ vẽ khác; nếu M-4 bị bác: `SharedGpu.held_bytes` = Σ `gpu_bytes_held` **chính xác** sau mỗi khung (bản chỉ đo); nếu M-4 được duyệt: đối chiếu B-2 của 9.5 (`reserved`, `pending_release`) chính xác sau mỗi khung; không đếm hai lần (sau G3: texture/image). Nếu 9.5 được xác nhận (sửa vòng 2, công thức thống nhất vòng 4): (i) Σ ngân sách riêng > trần device — bất biến B-1 (`used ≤ cap` ngay sau mỗi lần đặt chỗ thành công) assert trong khóa sổ; bộ vẽ chạm trần device nhận đúng loại lỗi/chẩn đoán; 17 luồng đặt chỗ đồng thời không có lần thành công nào vi phạm B-1; (ii) **hạ trần đồng thời**: thả bộ vẽ ngân sách lớn nhất / `set_budget` giảm trong lúc 17 luồng đặt chỗ — không thu hồi chỗ đã cấp, Σ > trần được phép và được đếm, **không** có đặt chỗ mới thành công cho tới khi `used + b ≤ cap` (B-1); (iii) tiêm lỗi cấp phát sau đặt chỗ ⇒ chỗ được hoàn trả, Σ về giá trị trước; (iv) **tiến độ thu hồi (sửa vòng 3)**: cửa sổ đứng yên rồi treo, `pending_release` về 0 qua bảo trì tự hẹn lại (9.5) **không cần event, khung hay submit mới của ứng dụng**; các ca bắt buộc: (iv-a) lần bảo trì đầu chạy khi GPU **chưa** xong (giữ GPU bận bằng việc nặng đã submit trước khi đứng yên) ⇒ bảo trì tự hẹn lại tới khi về 0; (iv-b) số khung được vẽ/present trong suốt thời gian bảo trì = 0; (iv-c) thả bộ vẽ cửa sổ khi còn khoản chờ ⇒ khoản chờ chuyển sang sổ device (9.5), bộ vẽ khác cùng device đặt chỗ thành công sau khi GPU xong; (iv-d) treo với lần chờ có hạn hết hạn ⇒ bảo trì tiếp tục khi đang Treo; (iv-e) mất device khi còn khoản chờ ⇒ khoản chờ của device đó được xoá sổ, đếm `Diagnostics`; ghi riêng hai thời gian: t_GPU (tới lúc GPU xong submission cuối tham chiếu) và t_bảo trì (từ lúc GPU xong tới khi về 0) | có | không |
| X-M | **Cô lập lỗi và chờ GPU giữa bộ vẽ**: mở rộng X-D: R_A tải nặng + chờ GPU (đường cũ `poll(wait_indefinitely)` làm baseline; prototype chờ theo chỉ số riêng và theo lát, 9.8); R_B vẽ cảnh nhỏ; đo trễ R_B so với chạy một mình; biến thể cửa sổ + offscreen; **biến thể (9.8): offscreen đọc về liên tục ảnh lớn trên cùng device với cửa sổ (1 device), ghi p95/p99 khung cửa sổ và thời gian chờ gate; biến thể nhiều luồng submit có phụ thuộc thứ tự** | 1000 vòng (lỗi); 3 lượt × 1 phút (trễ) | lỗi scope: 0 gán nhầm; uncaptured: ghi số (giới hạn đã biết 4.3); trễ: **ghi p50/p95**, ngưỡng mềm đề xuất p95(R_B) ≤ 2× chạy một mình (giả định chưa kiểm chứng 8) | có | biến thể cửa sổ: **có** |
| X-N | **Tạo/huỷ đồng thời**: 17 luồng mỗi luồng 50 vòng tạo→render→thả, jitter ngẫu nhiên, trộn policy; watchdog | Windows 100; lavapipe 30 | 0 deadlock (watchdog không bắn); 0 crash; bất biến I-1 "≤1 mục khỏe **chưa huỷ xong** (sống hoặc đang huỷ) mỗi `AdapterKey`" (phát biểu lại vòng 4, 9.10.1, 9.10.6; không dùng "upgrade được" vì yếu hơn) và "`live_devices` = số `SharedGpu` chưa hoàn tất huỷ" (9.10.3) đúng ở mọi lần kiểm (assert dưới gate trong build thử nghiệm); khi hết: không còn device sống (`live_devices == 0`, mọi `Weak` chết) **và** không còn entry sau một lần dọn tường minh (9.10.5); không đói tạo device > 5 s (giả định chưa kiểm chứng 11); biến thể (vòng 2, sửa vòng 3): luồng chờ GPU dài theo lát trong lúc **nhiều** luồng khác cùng xin độc quyền (tạo device thứ hai, render ở chế độ nhiều device) — yêu cầu độc quyền được phục vụ **đúng thứ tự vé** (assert trong build thử nghiệm), luồng chờ theo lát vào lại cuối hàng sau mỗi lát và chuyển sang chế độ độc quyền ở lát kế tiếp; **không** hứa "vào sau một lát": ghi thời gian chờ gate p50/p99/max cùng loại thao tác đang giữ gate (lát `poll`, acquire, present); assert L9 (không lấy gate lồng nhau) | có | giai đoạn 2 Windows phần cứng: **có** |
| X-O | **Capabilities (mới, 9.7, sửa vòng 2)**: mọi lượt G2 in bản ghi capabilities của device đã tạo (features, limits, downlevel, khả năng **được phép** theo định dạng, kèm khả năng adapter để chẩn đoán) và surface caps của cửa sổ (ghi ở bộ vẽ cửa sổ); **kiểm khả năng sử dụng hợp lệ**: với mỗi tổ hợp (định dạng, usage, sample count, resolve, blend, lọc) mà bản ghi nói được phép và engine dùng, tạo texture/pipeline/pass thật dưới error scope; test thuần chọn hồ sơ theo adapter giả lập, gồm adapter có khả năng vượt mức bảo đảm; **(vòng 3) test thuần phủ đủ ba nhánh của quy tắc 9.7**: (1) định dạng cần feature device chưa bật ⇒ bị từ chối, (2) nhánh downlevel ⇒ khả năng adapter đã hiệu chỉnh (gồm hiệu chỉnh `FLOAT32_FILTERABLE`), (3) nhánh không downlevel ⇒ khả năng bảo đảm; thật: ca bị từ chối (định dạng cần feature chưa bật, vd nén BC khi không bật feature) ⇒ G7 báo không dùng được và tạo texture thật dưới error scope ra lỗi validation; nhánh downlevel thật chạy trên adapter downlevel nếu máy có (vd backend GL), không có ⇒ ghi "chưa phủ trên thật" | 1 + kèm mọi lượt khác | hồ sơ không phụ thuộc thứ tự tạo (cửa sổ trước/offscreen trước, kể cả offscreen tạo device khi chưa có cửa sổ); `device.limits()` thoả hồ sơ; mọi tổ hợp được phép ⇒ 0 lỗi validation; mọi ca bị từ chối ⇒ G7 báo không được phép **và** wgpu báo lỗi khi thử thật (không có ca G7 từ chối mà wgpu chấp nhận hoặc ngược lại); engine không dùng tổ hợp device không được phép; mọi quyết định MSAA/usage đọc từ bản ghi; báo cáo có bản ghi của từng máy, ghi nhánh (downlevel hay không) | có | phần cửa sổ: **có** |
| X-P | **Surface tách Device (mới, 9.1, 9.6)**: (a) dò surface: ≥2 mục registry + cửa sổ mới, đếm surface dò tạo/thả, không surface dò nào được `configure`; (a2, vòng 2) **surface chính đang sống**: cửa sổ đã cấu hình và đang vẽ liên tục, gọi đường dò nội bộ tạo/thả surface dò trên **cùng** cửa sổ từ Instance khác (giả định 13), trên DX12 và Vulkan; (b) desktop: mô phỏng suspend→resume bằng đường nội bộ (thả surface, giữ `SharedGpu`, tạo lại surface), minimize/restore bằng tay; biến thể resume với định dạng/alpha mode khác (giả lập) và mất device trước `configure`; (c) Android: prototype riêng sau G2, không chặn kết luận G2 | (a) 10; (a2) 10 × backend; (b) 20 vòng × 3 lượt | 0 treo/crash/`surface_stalled`; (a2) không lỗi present, khung trước/sau dò khớp; `DeviceId` giữ nguyên qua resume; ảnh khung sau resume khớp trước suspend; resume đổi định dạng: pool/target viewport được dựng lại, kế toán không rò; mất device trước `configure` ⇒ báo lỗi như 4.3, không `configure`; không rò surface (đếm) | có | (a2), (b) minimize/restore: **có** |
| X-Q | **Khởi tạo/huỷ device có chèn lỗi (mới, vòng 4, 9.10.3)**: hook chèn lỗi của build thử nghiệm tại từng bước tạo — sau `Instance`, sau tạo surface, sau `request_adapter`, sau `request_device`, sau gắn callback, sau ghi capabilities, ngay trước chèn mục — mỗi bước hai kiểu (`Err` và panic); thêm lỗi khi dựng phần riêng của bộ vẽ **sau** khi đã nhận `Arc<SharedGpu>` (pipeline/atlas), với device mới và device dùng lại; huỷ đồng thời: thả bộ vẽ cuối của D1 trong lúc luồng khác tạo D2; **(theo QC) khe "`Weak` chết, `Drop` chưa lấy được gate"**: hook trễ trong `Drop` của `SharedGpu` **trước** khi xin gate (vd 200 ms) trong lúc luồng khác yêu cầu cùng `AdapterKey` (và biến thể khác khóa); đếm đối tượng wgpu tạo/huỷ bằng bộ đếm của lớp bọc trong build thử nghiệm; **(vòng 5) điểm chèn (P): panic khi huỷ `GpuParts`** trong `Drop` của `SharedGpu`, kèm biến thể có luồng đang chờ cờ `teardown` của mục đó và biến thể có bộ vẽ sống trên device khác | 1 lượt mỗi điểm chèn × (lavapipe CI, WARP); huỷ đồng thời 100 vòng | sau mỗi lần chèn lỗi (sửa sau phản biện vòng 4, tách theo thời điểm lỗi): **(a) lỗi trước khi đăng ký** (mọi điểm chèn tới "trước chèn mục") ⇒ `live_devices` và số mục registry không đổi so với trước lần tạo, ngay khi lời gọi trả về; **(b) lỗi sau khi đăng ký** (dựng phần riêng của bộ vẽ hỏng với device **mới**) ⇒ sau khi `Drop` xong: `live_devices` về giá trị trước, số mục = trước + 1 (mục đã huỷ chờ dọn) **trước** prune và = trước **sau** một lần prune tường minh; với device **dùng lại**: `live_devices` và số mục không đổi; gate không bị giữ (lấy thử được ngay), cờ L9 tắt; số đối tượng wgpu tạo = số huỷ cho lần tạo hỏng; lần tạo kế tiếp thành công (trừ điểm (P)); **điểm (P)** (vòng 5, tiêu chí đầy đủ ở 9.11.1): registry `Poisoned` với đúng `DeviceId`/backend/adapter/lý do, `live_devices` **không** giảm, mục ở `Failed` và không bị dọn, luồng đang chờ trả lỗi ngay (không chờ tới deadline), lần `acquire` kế tiếp trả ngay `Error::Device` đủ thông điệp và **không** tạo Instance/device nào, bộ đếm chẩn đoán = 1, bộ vẽ trên device khác không bị ảnh hưởng (chỉ khi M-13 (b) được duyệt); mọi lúc (assert dưới gate): `live_devices` = số `SharedGpu` đã đăng ký mà `Drop` chưa hoàn tất **thành công** (mục `Failed` vẫn đếm, vòng 5); device đang huỷ dở vẫn được đếm (chế độ nhiều device) tới khi `Drop` xong; ca hook trễ: không lần `request_device` nào **bắt đầu** trước thời điểm đặt cờ `teardown` của mục đang huỷ (so dấu thời gian), I-1 đúng ở mọi lần kiểm, yêu cầu thành công sau khi cờ được đặt (dùng lại không được vì mục đã huỷ ⇒ device mới); 0 deadlock (assert L10 không bắn, watchdog) | có | không |

**Lưu ý bắt buộc trong báo cáo G2:** số lần chạy sạch (vd 100/100) **chỉ là bằng chứng cho prototype trên đúng máy/driver đã chạy** (100 lần 0 lỗi ⇒ cận trên xác suất lỗi mỗi lần ~3% ở mức tin cậy 95% theo quy tắc 3/n), **không chứng minh an toàn trên mọi driver/phần cứng**. Báo cáo gồm: phiên bản driver, Windows build, console/RDP, số lần và số lỗi từng ô (kể cả ô 0 lỗi), commit thử nghiệm.

**Kết luận G2:**
- (Vòng 5) Kết luận chỉ có sau G2.6, khi mọi gói G2.1–G2.6 đã đạt nghiệm thu của mình (9.11.2); một gói đạt riêng không có nghĩa G2 đạt. Gói của từng hàng ghi trong ngoặc ở các dòng dưới.
- Đạt khi X-0…X-Q đạt (X-F, phần trễ X-M, biến thể 2-device X-C, thời gian giữ/chờ gate của X-C/X-N và **thời gian** của X-L (iv) chỉ cần ghi số; X-P (c) không thuộc G2). Sửa vòng 3: với X-L (iv), tiêu chí đạt của G2 là **tiến độ** (về 0 không cần event, 0 khung trong lúc bảo trì, đủ các ca (iv-a)…(iv-e)); t_GPU và t_bảo trì chỉ ghi số. Ngưỡng thời gian (nếu có) là **đề xuất nghiệm thu** của tài liệu phạm vi dự án, do chủ dự án chốt, không phải bảo đảm của thiết kế này.
- Đạt một phần (X-C trượt, G2.3): B cho offscreen/headless, cửa sổ device riêng dưới gate (lai A+B) — chủ dự án duyệt lại.
- Không đạt X-A/X-G/X-I/X-N (G2.6), X-Q trừ điểm (P) (G2.2), hoặc X-B giai đoạn 1 (G2.6): quay về A.
- (Vòng 4) X-B giai đoạn 2 (G2.6) không đạt (crash/treo khi nhiều bộ vẽ cùng device chạy dưới khóa đọc, hoặc không quan sát được chồng lấn) trong khi X-B giai đoạn 1 đạt: **không** gỡ khóa render; đề xuất giữ B ở giai đoạn 1 (dùng chung device, tuần tự hoá bằng gate) — chủ dự án quyết (6.2). Gỡ khóa render (6.1 #3) là quyết định kỹ thuật dựa trên X-B giai đoạn 2 (chồng lấn + tiến độ + 0 lỗi, 9.10.7 P1-4) và X-G, X-N; không dựa trên X-A; không phải chứng minh song song thực sự.
- (Vòng 4, theo QC) Các hàng còn lại khi trượt — mặc định: **G2 chưa đạt, chặn kết luận**; sửa prototype và chạy lại đúng hàng đó; nếu lỗi nằm ở thiết kế (không sửa được trong B) ⇒ chủ dự án duyệt lại. Riêng:
  - X-E, X-J (mất device, G2.4), X-H (rò bộ nhớ, G2.2), X-O (capabilities, G2.1), X-0 (xuyên suốt): chặn, sửa rồi chạy lại; không tự động về A.
  - (Vòng 5) X-Q điểm (P) (G2.4) trượt: chặn, sửa rồi chạy lại; không tự động về A (điểm này kiểm chính sách `Poisoned`, không kiểm an toàn đa device).
  - X-K (G2.1): (b) (RTX + WARP đồng thời) trượt: đề xuất cấm tổ hợp phần cứng + phần mềm trong cùng tiến trình (lỗi rõ khi tạo device thứ hai khác loại) thay vì về A; chủ dự án quyết. X-K (a), (c) trượt: chặn, sửa bộ so khớp.
  - X-L (G2.5) trượt ở phần sổ device (i)–(iv): đề xuất bác M-4/M-9, giữ ngân sách chỉ đo (4.6); trượt ở phần ngân sách riêng: chặn.
  - X-M (G2.6): phần lỗi scope (0 gán nhầm) trượt ⇒ chặn; phần trễ chỉ ghi số.
  - X-P (G2.3) (a2), (b) trượt: như X-C trượt (lai A+B cho cửa sổ), chủ dự án duyệt lại.
- Việc điều tra treo/crash đa device (`docs/research/gpu-concurrency.md`, `docs/research/p2-perf.md`) có thể kết thúc nếu giải pháp an toàn được kiểm chứng.

---

## 5. G3 — Resource Registry Contract (duyệt nguyên tắc, **CHƯA FREEZE**)

> **Chưa freeze:** hợp đồng dưới đây chỉ là nguyên tắc; Texture API **không** được chốt tới khi ADR 0013 và G3 được chủ dự án duyệt. ADR 0013 chưa có văn bản trong repo này (mục 8); G3 phụ thuộc nội dung ADR 0013 khi nó được soạn hoặc khôi phục.

### 5.1 Quyết định đã có của chủ dự án

| Câu hỏi | Quyết định | Hệ quả thiết kế |
|---|---|---|
| G3-1 | Handle thuộc **bộ vẽ (renderer)** ở Beta | `context` = `RendererId`; handle bộ vẽ khác ⇒ `InvalidHandle` |
| G3-2 | **Huỷ tường minh** | `destroy_*`; huỷ lần hai = `InvalidHandle`; không `Drop` tự huỷ; thả bộ vẽ = huỷ mọi tài nguyên của nó |
| G3-3 | Ngân sách texture **chung `ResourceBudget`** | cộng vào `Accounting`, kiểm lúc tạo ⇒ `Error::Budget` (mục 4.6) |
| G3-4 | **Không** giữ bản CPU mặc định; ứng dụng tạo lại | sau mất device, handle "chết"; không upload lại |
| G3-5 | `Context` = **resource service abstraction** | mục 5.3 |
| G3-6 | Mở rộng `ResourceStats` **ngay ở Alpha** | cần `#[non_exhaustive]` (G0) trước; xem ghi chú 5.4 |

### 5.2 Hợp đồng (nguyên tắc)
- Handle: bảng generational chung `ResourceTable<T>` (tổng quát hoá `ImageTable`, `graphics/image.rs:346`), handle mờ `Copy + Send`, trường riêng tư `(context, index, generation)`; mục lưu `DeviceId` (4.4). `TextureHandle`, `ImageHandle` dùng chung bảng; `ImageHandle` giữ chữ ký hiện có.
- **Không được giả định** rằng nới handle sang phạm vi device về sau là nới lỏng, không phá API. Lý do cụ thể: (1) tài liệu công khai đã hứa "của bộ vẽ khác luôn là `Error::InvalidHandle`" (`graphics/image.rs:306-309`, `error.rs:53`) — đổi sang chấp nhận là đổi **hành vi được tài liệu hoá**; (2) handle theo device cần một chủ sở hữu công khai cấp device (`GpuContext`, phương án C, đang hoãn) và các phương thức tạo/huỷ trên chủ đó ⇒ thêm API, có thể đổi ngữ nghĩa huỷ khi bộ vẽ bị thả; (3) ngân sách theo bộ vẽ không còn rõ ai trả cho tài nguyên dùng chung. ⇒ Việc mở rộng sang device **có thể là breaking**, phải có ADR riêng. Thiết kế nội bộ (`DeviceId` trong mục, 4.4) chỉ bảo đảm **không cản**, không bảo đảm không breaking.
- Mất device: mọi handle của bộ vẽ trên device đó "chết": thao tác ⇒ `Error::Device`, `destroy` vẫn `Ok`.
- Luồng: thao tác trên luồng sở hữu bộ vẽ; luồng nền đi qua `Proxy` (`docs/research/e4-texture-api-spike.md:25-27`).

### 5.3 `Context` làm resource service — kiểm bằng đọc mã: **khả thi đồng bộ, có 5 chỗ vướng**

> Nền số dòng của 5.3 (sửa vòng 4): mọi trích dẫn mã không ghi nền tính tại `dd2c26a` như mục 1–8; chỗ ghi "tại `8fe08b1`" tính tại `8fe08b1` (`headless.rs` dài thêm 56 dòng giữa hai nền, nên vd chỗ tạo bộ vẽ lười `headless.rs:265-277` tại `dd2c26a` nằm ở `headless.rs:322` tại `8fe08b1`).

**Cách `Context` truy cập bộ vẽ hiện nay:** không truy cập. `Context<'a>` chỉ giữ `&mut TextSystem`, `&mut Timers`, `&Proxy`, `now`, ảnh chụp `ResourceStats`, `Commands` (`runtime/context.rs:16-23`); `set_budget` chỉ ghi lệnh, áp **sau** `event` (`runtime/context.rs:101-103`).
- Cửa sổ: `Runner::dispatch` dựng `Context` bằng struct literal (`platform/mod.rs:117-124`) rồi gọi `self.app.event` (`:125`); bộ vẽ ở `self.state: Option<Gfx>` (`:88`, `:128`), trường tách rời với `self.text`/`self.timers` ⇒ **mượn `&mut gfx.renderer` song song với `&mut self.text` là hợp lệ** (mượn rời từng trường). `dispatch` chỉ được gọi khi đã có `state` (`:184-186`, `:200-202`, `:253-255`, `:228-229`).
- Headless: `Driver::deliver` dựng `Context::new` (`headless.rs:247-252`), `renderer: Option<OffscreenRenderer>` (`:223`) là trường riêng ⇒ mượn rời được; **nhưng bộ vẽ chỉ được tạo SAU `event`, khi có khung cần vẽ** (`headless.rs:265-277`).
- Ràng buộc lớp: `runtime` không được import `gpu`/`offscreen` (`tools/check_boundaries.py:340-343`) ⇒ phải là **trait nội bộ** (vd `pub(crate) trait ResourceService` đặt trong `resource.rs` hoặc `runtime/`), `Context` giữ `Option<&'a mut dyn ResourceService>`; `platform` cài cho `Renderer`, `headless` cài qua `offscreen` (đúng luật `headless` chỉ qua `offscreen`, `:345-349`). Không đưa `Gpu`/`Renderer` vào runtime. Không lộ wgpu.

**Kết luận:** trả `Result<TextureHandle, Error>` **đồng bộ** là khả thi ở cả hai đường: tạo texture + `queue.write_texture` không cần `poll`; bắt OOM/validation đồng bộ bằng cùng mẫu error scope đang dùng mỗi khung (`gpu/scope.rs:15-31`, `pollster::block_on(pop())`). Kết luận này dựa trên đọc quan hệ mượn trường và luật lớp, chưa biên dịch thử. Chỗ vướng phải quyết khi soạn ADR 0013:
1. **Headless tạo bộ vẽ lười** (`headless.rs:265-277`) và hứa "app không vẽ thì không cần adapter" (`headless.rs:166-167`; macon-ui dựa vào, `engine_contract.rs:666-667` trên nhánh bump). ⇒ service headless phải tạo `OffscreenRenderer` lười **ngay ở lần `create_texture` đầu tiên**; lỗi `NoAdapter` trả qua `create_texture` thay vì qua `headless::run`. Hợp đồng "không cần adapter" giữ được cho app không vẽ **và** không tạo tài nguyên.
2. **Thứ tự ngân sách**: `set_budget` là lệnh hoãn (`runtime/context.rs:101-103`; áp ở `platform/mod.rs:131-133`, `headless.rs:259-264`), còn `create_texture` đồng bộ ⇒ trong cùng một `event`, `set_budget(b)` rồi `create_texture` sẽ kiểm theo ngân sách **cũ**. **Chốt (sửa vòng 3, [chờ xác nhận M-8]): giữ một ngữ nghĩa duy nhất — `set_budget` là lệnh hoãn**, áp sau khi `App::event` trả về và trước khung kế tiếp (như hiện nay: `platform/mod.rs:131-133`, `headless.rs:315-318` tại `8fe08b1`); mọi kiểm ngân sách **trong** một `event` (kể cả `create_texture` đồng bộ) dùng ngân sách đang hiệu lực lúc `event` bắt đầu, bất kể thứ tự gọi trong event. Lý do: không đổi hành vi công khai đã tài liệu hoá ("cho các khung SAU", `runtime/context.rs:98-100`); chỉ một đường áp (cửa sổ, headless, và headless trước khi có bộ vẽ lười đều như nhau); điểm cập nhật trần device (9.5 điểm (2)) không đổi. Không chọn "áp ngay" vì khi `Context` không có service (headless trước bộ vẽ lười, test không GPU) vẫn phải hoãn ⇒ hai ngữ nghĩa. Hệ quả cho ứng dụng: muốn nâng ngân sách rồi cấp phát lớn thì cấp phát ở event sau. Khóa lá của sổ (L8) chỉ bảo đảm tính nguyên tử, **không** quyết định thứ tự API này. Test bắt buộc của G3 (thêm vào ADR 0013): (a) cùng event `set_budget(lớn hơn)` rồi `create_texture` vượt ngân sách cũ, dưới ngân sách mới ⇒ `Error::Budget`; event sau cùng yêu cầu ⇒ `Ok`; (b) cùng event `set_budget(nhỏ hơn)` rồi `create_texture` dưới ngân sách cũ, vượt ngân sách mới ⇒ `Ok`; sau event, trạng thái "vượt sau hạ trần" như 9.5 (không thu hồi, cấp phát mới bị từ chối, đếm `Diagnostics`); (c) đảo thứ tự gọi trong event (tạo trước, đặt ngân sách sau) cho cùng kết quả; (d) headless trước khi có bộ vẽ lười: như (a)–(c).
3. **Mất device không lộ ra qua scope khi tạo tài nguyên** (`runtime/frame.rs:27-29`) ⇒ `create_texture` phải kiểm `SharedGpu.health` trước; vẫn có cửa sổ thời gian handle "sinh ra đã chết" (R-3).
4. **Khóa**: giai đoạn 1 (và khi ≥2 device) tạo texture phải qua gate ⇒ `App::event` trên luồng UI **có thể chặn** chờ `poll` offscreen ở luồng khác. Cần đo (X-M biến thể cửa sổ).
5. **Điểm dựng `Context`**: 6 chỗ phải cập nhật (`headless.rs:247`, `platform/mod.rs:117`, `:515`, `:722`, `:1010`, `:1268`); các test runtime/platform không có GPU ⇒ service là `None` và phương thức trả lỗi xác định (đề xuất `Error::Device("no GPU renderer in this context")`), không panic.

Lưu ý: `Context` đã có tiền lệ thao tác **có hiệu lực ngay** (`cancel_timer`, `runtime/context.rs:81-84`; `set_timer_*` trả `Result` ngay), nên `create_texture` đồng bộ không phá mô hình "lệnh sau `event`" hơn mức đã có — nhưng tài liệu `runtime/context.rs:15` phải sửa.

**Nếu chọn deferred** (không khuyến nghị nếu 1–5 giải được): cần thiết kế (a) trạng thái `Pending` của handle và quy tắc dùng handle pending trong `DisplayList` của cùng khung; (b) kết quả upload (thành công/thất bại) gắn handle; (c) **kênh báo lỗi riêng** — biến thể `PlatformEvent` mới (enum đã `#[non_exhaustive]`, `runtime/event.rs:61-63`) hoặc truy vấn trạng thái theo handle; **không** dùng `FrameOutcome` để báo lỗi tạo tài nguyên ngoài khung; (d) headless phát cùng kênh.

### 5.4 Ghi chú cho G3-6
- Sau G0, `ResourceStats` đã `#[non_exhaustive]` ⇒ thêm trường về sau **không** breaking. "Mở rộng ngay ở Alpha" vì vậy chỉ cần các trường **có nguồn dữ liệu thật** ở Alpha; trường cho texture (vd `live_handles`, `texture_bytes`) nên vào cùng gói việc Texture API để tránh trường luôn bằng 0. **Còn mở:** danh sách trường cụ thể (mục 6.2).
- `Diagnostics` (`resource.rs:47-64`) nằm **trong** `ResourceStats` và cũng sẽ được thêm bộ đếm (vd tài nguyên bị từ chối vì ngân sách) ⇒ đưa vào G0 (mục 7); đã duyệt theo mặc định (2026-12-12).

---

## 6. Quyết định đã chốt, hệ quả và Còn mở

### 6.1 Đã quyết (quyết định của chủ dự án, 2026-12-12)

| # | Câu hỏi | Quyết định |
|---|---|---|
| 1 | Phương án G1 | **B**, A dự phòng |
| 2 | Phạm vi chia sẻ | Theo **adapter tương thích**; không giới hạn cứng toàn tiến trình |
| 3 | Gỡ khóa render | Chỉ **sau khi G2 đạt**; bảo vệ đa device giữ tới khi có kiểm chứng riêng |
| 4 | Chính sách mất device | Báo lỗi, **chưa tự phục hồi**; quản lý tập trung ở `SharedGpu` |
| 5 | Vòng đời device | Registry **`Weak`**, không tạo trùng khi đồng thời |
| 6 | `#[non_exhaustive]` | Đồng ý, **kèm constructor/`with_*` + migration test**, làm sớm (mục 7) |
| 7 | `GpuContext` công khai | **Hoãn** tới quyết định Texture API; không công khai trong G1/G2 |
| 8 | Interop wgpu (D) | **Ngoài phạm vi** |
| 9 | Luật `check_boundaries` mới | **Đồng ý** (Instance/Device chỉ tạo trong `gpu/shared.rs`, áp cả test lib) |
| 10 | Tiêu chí G2 | **Đồng ý có điều kiện**: thêm X-I..X-N; số lần chạy sạch chỉ là bằng chứng cho prototype |
| 11 | Điều tra treo/crash đa device | Có thể **kết thúc** nếu giải pháp an toàn được kiểm chứng |
| 12 | Nơi đặt ADR | `docs/adr/` của repo engine |
| 13 | G3 | **Duyệt nguyên tắc, chưa freeze**; câu hỏi G3-1..6 như 5.1 |
| 14 | Handle/Ownership | Handle thuộc renderer ở Beta; nội bộ không cản device-level |
| 15 | Ngân sách | `ResourceBudget` là nguồn kế toán thống nhất; dự trù device-level |
| 16 | Cấu trúc repo | Engine/UI hai repo độc lập; không tách crate |
| 17 | Huỷ device thất bại (M-13, đánh đổi chính; vòng 6, 9.12.1) | **Ưu tiên độ ổn định hơn khả dụng**: sau một lần huỷ device thất bại, registry `Poisoned` dính, không tạo device mới tới khi khởi động lại tiến trình, `acquire` lỗi ngay (9.11.1). Ba điểm con M-13 (a), (b), (c) **chưa** quyết (6.2) |

### 6.2 Còn mở (chờ chủ dự án)
- **Môi trường kiểm thử console** — máy, lịch người ngồi máy, chấp nhận rủi ro TDR cho các ô "Console: có" ở 4.10. **G2 không bắt đầu khi chưa có.** Vòng 5: gói cần console là G2.3, G2.6 và phần cửa sổ của G2.1 (có thể cả G2.5); đề xuất cho phép G2.1, G2.2, G2.4 bắt đầu trước (9.11.2) — xem quyết định vòng 5 dưới.
- **Ngân sách CI** — số lượt `workflow_dispatch` lavapipe (ước tính theo 4.10: X-A 30, X-G 30, X-I 30, X-J 30, X-N 30 ⇒ ~150 lượt; vòng 4 thêm X-B lavapipe 30 và X-Q ~16 lượt (mỗi điểm chèn một lượt) ⇒ ~196 lượt; chưa tính chạy lại — X-B giai đoạn 2 phải chạy lại lượt không quan sát được chồng lấn — và thời gian mỗi lượt). Chia theo gói (vòng 5, 9.11.2): G2.2 ~16 (X-Q), G2.4 30 (X-J; X-E trên CI lavapipe chưa ghi số lượt), G2.6 150 (X-A, X-B, X-G, X-I, X-N mỗi hàng 30); điểm chèn (P) thêm một lượt.
- **Gói việc G0 API-hygiene** (mục 7): đã duyệt theo mặc định (2026-12-12): "Builder" = phương thức `with_*` theo quy ước repo; `Diagnostics` nằm trong G0. G0 PR-1 đã merge (PR #80, `8fe08b1`); PR-2 và PR-3 đang thực hiện.
- **Danh sách trường `ResourceStats` mở rộng ở Alpha** (5.4).
- **Chọn đồng bộ hay deferred** cho `Context` resource service và cách xử lý 5 chỗ vướng (5.3) — thuộc ADR 0013; riêng chỗ vướng 2 (thứ tự `set_budget`/`create_texture`) đã chốt một ngữ nghĩa ở 5.3 (M-8).
- **Số hiệu/chỗ đặt ADR 0013** (dự kiến, chưa duyệt) và việc khôi phục các ADR được tham chiếu nhưng chưa có văn bản (mục 8).
- **Các điểm [chờ xác nhận] của sửa đổi mục 9** (đề xuất kèm khuyến nghị; không đổi quyết định 6.1; `[G2.x]` = gói nghiệm thu sở hữu điểm đó, 9.11.2):
  - M-1 [G2.3] (9.1) cơ chế `SurfaceSource` do `platform` cài và quy tắc surface dò.
  - M-2 [G2.1] (9.3) chọn **từ chối nâng hồ sơ** (một hồ sơ device theo adapter; không device thứ hai cùng identity — vòng 4: cùng `AdapterKey`, 9.10.1) — sửa X-K (c).
  - M-3 [G2.5] (9.4, sửa vòng 2) kế toán "chờ trả" (`pending_release`) và quy tắc H1–H5: vô hiệu lookup ngay, công việc đã giữ tham chiếu tiếp tục, thu hồi bộ nhớ theo vòng đời riêng.
  - M-4 [G2.5] (9.5, sửa vòng 2) cưỡng chế ngân sách cấp device, trần mặc định = max ngân sách GPU các bộ vẽ đang sống trên device — chính sách quota, không phải VRAM (đổi hành vi công khai khi nhiều bộ vẽ cùng device); điểm cập nhật trần, hoàn trả chỗ, hạ trần, đường bảo trì khi idle/suspend như 9.5.
  - M-5 [G2.4] (9.2) mở rộng luật `check_boundaries` đã duyệt (6.1 #9): chỉ `gpu/shared.rs` gọi `set_device_lost_callback`/`on_uncaptured_error`.
  - M-6 [G2.1] (9.7) G7 tối thiểu là điều kiện bắt đầu G2.
  - M-7 [G2.2] (9.8, sửa vòng 2 và vòng 3) luật L7, L9: giao thức gate tách chế độ một/nhiều device (bảng 9.8); nhiều device: mọi thao tác kể cả acquire/present độc quyền; mọi chế độ: chờ GPU theo lát có `timeout`, theo chỉ số submit riêng; vòng 3: hàng vé FIFO cho mọi yêu cầu độc quyền, không lấy gate lồng nhau, không hứa cận thời gian cho acquire/present.
  - M-8 [G2.5] (5.3, vòng 3) `set_budget` giữ là lệnh hoãn; kiểm ngân sách trong một event dùng ngân sách lúc event bắt đầu.
  - M-9 [G2.5] (9.5, vòng 3) bảo trì nội bộ tự hẹn lại (không sinh khung) tới khi hết khoản chờ; tiếp quản khoản chờ khi thả bộ vẽ, khi chờ treo hết hạn và khi mất device.
  - M-10 [G2.1] (9.10.1, vòng 4) `AdapterKey` = lớp tương đương (AdapterInfo đầy đủ + khả năng adapter); khóa trùng là điều kiện cần, dùng lại cần chứng minh tương thích; khóa trùng mà không tương thích ⇒ lỗi, không device thứ hai; bất biến phát biểu lại theo khóa.
  - M-11 [G2.3] (9.6, 9.10.2, vòng 4) máy trạng thái Surface/Device của 9.6 (trước đây không có thẻ) và chữ ký surface cuối (`SurfaceSource`, `Acquired`, `SharedGpu::create_surface`), surface không bao giờ đi qua Instance khác, mỗi cửa sổ một surface.
  - M-12 [G2.2] (9.10.3, vòng 4) `live_devices` tăng khi đăng ký xong, giảm khi `Drop` huỷ xong; luật L10 (`GateScoped`, thứ tự trường, danh sách thả hoãn).
  - M-13 [G2.4] (9.11.1, vòng 5) **Đánh đổi fail-safe có chủ đích**: huỷ device thất bại ⇒ registry `Poisoned` dính, mọi `acquire` lỗi ngay tới khi khởi động lại tiến trình (mất khả năng tạo bộ vẽ mới, R-12), không tự phục hồi trong G2 (phục hồi thuộc phần tự phục hồi của G9). **Vòng 6: đánh đổi chính này ĐÃ DUYỆT** (chủ dự án, 2026-12-12, "ưu tiên độ ổn định"; 6.1 #17, 9.12.1); ba điểm con dưới đây **vẫn chờ xác nhận**. Kèm ba điểm con: (a) tên `RegistryHealth` thay cho `GpuHealth::Poisoned` gợi ý (trùng tên kiểu health theo device đã có); (b) bộ vẽ đang sống trên device **khác** tiếp tục chạy, không tạo device mới, không phục hồi (đề xuất; phương án khác: dừng mọi thao tác GPU, hoặc abort); (c) quan sát: nội bộ trước (`registry_health()` `pub(crate)` + bộ đếm của build thử nghiệm); trường `Diagnostics` công khai chỉ sau G0 PR-3 và chỉ khi được duyệt; truy vấn health công khai không đề xuất trong G2. Chủ dự án duyệt hoặc bác từng điểm con (đánh đổi chính đã duyệt ở vòng 6).
- **Quyết định mới cần chủ dự án (vòng 4):**
  - Khóa mơ hồ + cửa sổ cần present trên GPU khác cùng model (R-10): giữ `Error::Surface` (đề xuất, bảo thủ) hay cho phép một device dự phòng cửa sổ được đánh dấu riêng (nới bất biến 9.10.1).
  - X-B giai đoạn 2 trượt mà giai đoạn 1 đạt: giữ B ở giai đoạn 1 (đề xuất) hay quay về A (4.10).
  - Đường đi khi X-K (b) trượt (đề xuất cấm trộn phần cứng + phần mềm trong một tiến trình) và khi X-L phần sổ device trượt (đề xuất bác M-4/M-9) — 4.10.
  - Chấp nhận các thay đổi hành vi công khai ở 6.3 (i)–(v) trước khi G2 bắt đầu.
- **Quyết định mới cần chủ dự án (vòng 5):**
  - Nơi merge các gói G2.2–G2.5: nhánh tích hợp G2, `main` nhận sau kết luận G2 (đề xuất) hay từng gói vào `main` ở giai đoạn 1 (9.11.2).
  - Cho phép G2.1, G2.2, G2.4 (không cần console) bắt đầu trước khi có môi trường console — nới điều kiện "G2 không bắt đầu khi chưa có" ở trên (9.11.2).
  - X-L (iv) dùng bộ vẽ cửa sổ thật nhưng bảng 4.10 ghi "Console: không": xác nhận có cần console cho các ca đó (9.11.2, hàng G2.5).
  - M-13: đánh đổi "mất khả năng tạo device tới khi khởi động lại" sau một lần huỷ thất bại — **đã duyệt ở vòng 6** (6.1 #17, 9.12.1), gồm hành vi công khai 6.3 (vi). Còn chờ: tên `RegistryHealth` (M-13 (a)); quy tắc cho handle đang sống trên device khác (M-13 (b)); có thêm trường `Diagnostics` công khai hay không (M-13 (c)).

### 6.3 Hệ quả — thay đổi public API theo quyết định
| Hạng mục | Chữ ký công khai | Hành vi công khai | Tài liệu |
|---|---|---|---|
| G1/G2 (B) | **không đổi** | bộ vẽ 2+ tạo nhanh; mất device lan mọi bộ vẽ cùng device, lý do giống nhau; offscreen báo mất device bằng `Error::Device`; `adapter_name`/`set_gpu_timing` theo device chung (timestamp luôn xin nếu adapter có); khi ≥2 device, cửa sổ có thể chờ offscreen. **Bổ sung từ mục 9 (vòng 4), mỗi ý phụ thuộc thẻ M tương ứng:** (i) M-4: một bộ vẽ có thể nhận `Error::Budget`/`FrameOutcome` bỏ phần vượt dù chưa chạm ngân sách riêng (trần device, 9.5); (ii) M-3: byte đã thả nằm trong `pending_release` và vẫn tính vào ngân sách riêng tới khi GPU xong — khác hiện nay (pool viewport thả ngay ở cuối khung, `gpu/viewport.rs:154-160`; `gpu_bytes_held` đọc nội dung pool, `gpu/context.rs:59-63`), nên ngay cả **một bộ vẽ đứng riêng** có thể thấy `ResourceStats` cao hơn và bị từ chối cấp phát sớm hơn; (iii) M-7: ở giai đoạn 1 cửa sổ vào gate độc quyền cả khi chỉ có một device (R-9), có thể chờ offscreen; (iv) M-9: hạn bảo trì nội bộ đánh thức event loop định kỳ khi còn khoản chờ (R-8); (v) M-10: máy hai GPU cùng model, khóa mơ hồ — cửa sổ có thể nhận `Error::Surface` (R-10); (vi) M-13 (vòng 5): sau một lần huỷ device thất bại, mọi lần tạo bộ vẽ (`OffscreenRenderer::new`, headless, cửa sổ) trả `Error::Device` tới khi khởi động lại tiến trình (R-12) | `resource.rs:10-28`, `offscreen.rs:18-24`, `docs/research/gpu-concurrency.md`; ghi chú phát hành cho (i)–(vi) khi các M tương ứng được duyệt |
| G0 | thêm constructor/`with_*` (cộng thêm), rồi `#[non_exhaustive]` (**breaking** cho literal và `..x` ngoài crate) | không | hướng dẫn chuyển đổi, compile-fail doctest |
| G3/Texture | chưa freeze | — | ADR 0013 (dự kiến) |

---

## 7. Gói việc G0 API-hygiene — `#[non_exhaustive]` + constructor/`with_*`

> **Thay đổi public API.** Đã được chủ dự án duyệt theo mặc định (2026-12-12). PR-1 (cộng thêm) đã merge (#80, `8fe08b1`); PR-2 (chuyển nơi gọi) và PR-3 (`#[non_exhaustive]`, breaking) còn lại. Gói việc nhỏ, độc lập với G2, có thể làm trước G2.

### 7.1 Vì sao phải có constructor trước
`#[non_exhaustive]` trên struct làm mã **ngoài crate** (examples, `tests/`, doctest, benches, macon-ui) **không** dựng được bằng literal, **kể cả** `S { a, ..Default::default() }` hay `S { a, ..S::new(x) }` (functional update cũng bị chặn). Đọc trường và gán trường (`cfg.x = …`) vẫn được. Mã **trong** crate (kể cả `#[cfg(test)]` trong `src/`) không bị ảnh hưởng.

### 7.2 Khối lượng — đếm bằng `git grep` mẫu `Tên *\{` tại `dd2c26a` và macon-ui

**Ngoài crate engine (sẽ vỡ): 35 chỗ**
| Struct | Số | Vị trí |
|---|---|---|
| `OffscreenConfig` | 8 | examples: `benchmark.rs:215`, `offscreen_threads.rs:83`, `runtime_headless.rs:122`, `screenshot.rs:66`, `soak.rs:116`, `tail_spikes.rs:97`, `viewport.rs:133`; tests: `common/mod.rs:38` |
| `WindowConfig` | 9 | examples: `frames.rs:50`, `input.rs:43`, `rects.rs:60`, `runtime_animation.rs:74`, `runtime_window.rs:70`, `startup.rs:58`, `timer_probe.rs:115`, `viewport.rs:149`, `window.rs:27` |
| `HeadlessConfig` | 2 | `examples/runtime_headless.rs:83` và `tests/headless.rs:23` — **cả hai dùng `..HeadlessConfig::new(SIZE)`** (dạng bị chặn) |
| `ResourceBudget` | 13 | tests: `budget.rs:33,398`, `budget_final.rs:32`, `budget_peak.rs:57`, `budget_slots.rs:39`, `budget_total.rs:29`, `qa_p5_budget.rs:106,168`, `resource_snapshot.rs:98`, `text_color.rs:212,541,607,644` |
| `ResourceStats` | 2 | `tests/resource_snapshot.rs:79,117` (dựng giá trị kỳ vọng để `assert_eq!` cả struct ⇒ phải đổi sang so từng trường) |
| `Diagnostics` (nếu đưa vào G0) | 1 | `tests/resource_snapshot.rs:122` |

Không có benches (`crates/macon-engine/benches` không tồn tại); `spikes/` không thuộc workspace (`Cargo.toml:3`) và không dùng các kiểu này.

**Bổ sung tính tại `main` ở commit `218c7fc` (sau `dd2c26a`):** `lib.rs` có thêm hai doctest cấp crate dựng literal — `lib.rs:61` (`WindowConfig`) và `lib.rs:104` (`HeadlessConfig`, dạng `..HeadlessConfig::new(..)`) — nên G0 PR-2 phải chuyển cả hai (tổng 37 chỗ ngoài crate khi tính doctest). Ví dụ dạng literal còn có trong văn bản `README.md:67,107` và `docs/SDK.md:59,205,225` (khối mã Markdown, không biên dịch nhưng phải cập nhật để khỏi lỗi thời); `docs/research/p1-core.md:24` nhắc dạng literal trong văn xuôi.

**Trong crate (không vỡ, tuỳ chọn chuyển cho nhất quán): 16 chỗ** — `headless.rs:269` (O), `headless.rs:359,424,464,535,608,621,634,708,743` (H ×9, test), `headless.rs:691`, `platform/mod.rs:1270`, `resource.rs:212` (RB ×3), `gpu/context.rs:105` (RS), `gpu/context.rs:96,113` (Diag ×2).

**macon-ui** (đếm trong repo macon-ui, không kiểm lại ở đây): `main` `b237f2f`: **0**. Nhánh `chore/bump-engine-main` (`a588563`, ghim engine `dd2c26a`): **7** trong `crates/macon-ui/tests/engine_contract.rs` — `HeadlessConfig` ×3 (`:659` dạng `..HeadlessConfig::new(..)`, `:718` dạng `..HeadlessConfig::new(..)`, `:890` dạng `..virtual_config(..)`), `WindowConfig` `:705`, `ResourceBudget` `:922,1355`, `OffscreenConfig` `:1124`. Các nhánh khác của macon-ui: 0. Nếu nhánh đổi thì số đổi.

### 7.3 Constructor/`with_*` đề xuất từng struct (bám quy ước repo)
Quy ước có sẵn: `new(...)` + phương thức `with_*` nhận `self`, `#[must_use]`, `const fn` khi được (`DecodeLimits::new`/`with_max_workspace_bytes`, `graphics/image.rs:71-87`; `FontConfig::with_fallback`/`with_mode`, `text/font.rs:85-99`; `StrokeStyle::with_miter_limit`, `graphics/path.rs:688`); `DecodeLimits` đã là tiền lệ `#[non_exhaustive]` + "dựng bằng `new` hoặc `default()` rồi đổi trường" (`graphics/image.rs:53-56`). **"Builder" = các `with_*` này, không thêm kiểu `XxxBuilder` riêng** (đã duyệt theo mặc định, 2026-12-12). Trường vẫn `pub`.

| Struct | Mục tiêu | Đề xuất cụ thể |
|---|---|---|
| `OffscreenConfig` (`offscreen.rs:55-60`) | constructor + `Default` + `with_*` | giữ `Default` (đã derive); thêm `pub const fn new() -> Self` (= mặc định, phần cứng); `#[must_use] pub const fn with_prefer_software(self, bool) -> Self` |
| `HeadlessConfig` (`headless.rs:36-69`) | constructor + `with_*` | giữ `pub fn new(size: Size)` (đã có, `:59-68`); thêm `with_scale_factor(f32)`, `with_time(TimeMode)`, `with_duration(Option<Duration>)`, `with_prefer_software(bool)`, `with_max_events(u64)` — đều `#[must_use]`, `const fn` |
| `WindowConfig` (`runtime/event.rs:10-16`) | constructor + `with_*` | `pub fn new(title: impl Into<String>, size: Size) -> Self`; `with_title(impl Into<String>)`, `with_size(Size)` (không `const` vì `String`). Không thêm `Default` |
| `ResourceBudget` (`resource.rs:29-44`) | constructor + `Default` + `with_*` | giữ `Default` (1 GiB/1 GiB); thêm `pub const fn new(max_gpu_bytes: u64, max_cpu_bytes: u64)`; `with_max_gpu_bytes(u64)`, `with_max_cpu_bytes(u64)` |
| `ResourceStats` (`resource.rs:66-82`) | chỉ `#[non_exhaustive]` (chỉ đọc) | không constructor công khai. Test ngoài crate so từng trường |
| `Diagnostics` (`resource.rs:47-64`) — **đề xuất thêm** | chỉ `#[non_exhaustive]` (chỉ đọc) | như `ResourceStats` |

### 7.4 Thứ tự migration (mỗi bước một PR, không gộp)
1. **Engine PR-1 (cộng thêm, không breaking):** thêm constructor/`with_*` + doctest ví dụ cho từng struct. Đã merge: PR #80 (`8fe08b1`).
2. **Engine PR-2:** chuyển các chỗ ngoài crate (examples, tests, doctest cấp crate, ví dụ trong README/SDK) sang constructor/`with_*` (tuỳ chọn cả 16 chỗ trong crate). Vẫn chưa có attribute ⇒ không breaking.
3. **macon-ui PR:** bump `rev` lên commit có PR-1/PR-2, chuyển 7 chỗ trên nhánh `chore/bump-engine-main` (hoặc nhánh kế thừa) sang constructor. Chờ PR này merge vào `main` macon-ui.
4. **Engine PR-3 (breaking):** thêm `#[non_exhaustive]` + `compile_fail` doctest cho từng struct + ghi chú phát hành. Chỉ merge sau bước 3, nếu không job đêm `engine-compat` của macon-ui (build với engine `main` không ghim) sẽ đỏ.
5. macon-ui bump `rev` lên PR-3.

### 7.5 Cách kiểm chứng
- **Compile-fail doctest** cho từng struct (theo mẫu `runtime/event.rs:23-46`, `error.rs:9-29`): (a) literal đầy đủ trường **không** biên dịch; (b) `S { x, ..S::default()/new(..) }` **không** biên dịch. Kèm doctest dương: `S::new(..).with_*(..)` biên dịch và cho giá trị đúng.
- **Migration test** `tests/api_hygiene.rs` (ngoài crate): dựng mỗi struct bằng constructor/`with_*`, so với giá trị mong đợi (bảo đảm `with_*` gán đúng trường; `new()` = `Default` khi có cả hai).
- Engine: `cargo build --examples`, `cargo test --all-targets`, `cargo test --doc`, clippy `-D warnings`, `check_boundaries`.
- macon-ui: CI thường trên nhánh bump + `engine-compat.yml` `workflow_dispatch` với `engine_ref` = nhánh PR-3 **trước** khi merge PR-3 (`.github/workflows/engine-compat.yml:10-15`).
- Không cần GPU cho tính đúng của G0 (test GPU hiện có vẫn chạy như thường trong CI).

---

## 8. Nơi đặt ADR và số hiệu

- ADR chính thức đặt ở `docs/adr/` của repo này (xem `docs/adr/README.md`). G1 mang số **0014**; ADR Texture API dự kiến mang số **0013** (chưa duyệt).
- Các ADR **0007, 0008, 0009, 0011, 0013** được mã và CI nhắc tới nhưng văn bản không có trong repo này; không suy diễn nội dung của chúng. Danh sách nơi tham chiếu nằm ở `docs/adr/README.md`.
- Việc khôi phục các văn bản đó, và việc ADR 0009 thuộc repo nào (engine hay macon-ui, vì macon-ui cũng tham chiếu), là **Còn mở** (6.2).

---

## 9. Sửa đổi 2026-12-12 (sau tham vấn kỹ thuật)

Một vòng phản biện kỹ thuật độc lập chỉ ra tám điểm thiếu hoặc mâu thuẫn trong thiết kế B; các trích dẫn mã của vòng đó đã được đối chiếu lại với cây làm việc. Mục này **bổ sung và sửa** mục 4; **không đổi** quyết định ở 6.1. Điểm ghi **[chờ xác nhận]** liệt kê ở 6.2 (M-1…M-13). Số dòng trong mục này tính tại `8fe08b1` (`main` sau G0 PR-1; mã không đổi ở các commit tài liệu sau đó), khác `dd2c26a` dùng ở mục 1–8: ví dụ `GpuHealth` nay ở `resource.rs:127-165`, `lock_gpu` của `render` ở `offscreen.rs:206`, `poll(wait_indefinitely)` ở `offscreen.rs:357-361`.

**Sửa đổi vòng 2 (2026-12-12).** Vòng phản biện thứ hai chỉ ra tám điểm còn mâu thuẫn hoặc thiếu (giao thức gate một/nhiều device; khả năng định dạng của device; hợp đồng ngân sách và tiến độ thu hồi; thời điểm vô hiệu handle; surface dò và resume). Các mục 9.1, 9.4, 9.5, 9.6, 9.7, 9.8 và các hàng X-L, X-N, X-O, X-P đã được sửa tại chỗ; chỗ sửa ghi "vòng 2". Trích dẫn wgpu của vòng 2 đọc từ mã nguồn 31.0.1 của `wgpu`, `wgpu-types`, `wgpu-core`, `wgpu-hal`; **không chạy**.

**Sửa đổi vòng 3 (2026-12-12).** Vòng phản biện thứ ba chỉ ra một lỗi tiến độ và năm điểm còn lệch: (1) bảo trì `pending_release` chỉ hẹn một lần nên có thể đứng yên mãi khi GPU chưa xong; (2) cận chờ gate ("một vsync") không có cơ sở, thiếu công bằng giữa nhiều writer và luật không lấy lồng nhau, bảng 9.8 lệch L3 ở cột huỷ device; (3) thứ tự `set_budget`/`create_texture` còn để mở; (4) G7 vừa cho vừa cấm dùng khả năng adapter ở nhánh downlevel, thiếu kiểm feature bắt buộc của định dạng; (5) ngưỡng thời gian thu hồi bị đọc như bảo đảm; (6) H4 còn để ngỏ "báo lỗi thay vì bỏ". Đã sửa tại 4.2, 4.5 (thêm L9), 4.7, 4.8 (19–22), 4.9 (R-8, R-9), 4.10 (X-C, X-L (iv), X-N, X-O, kết luận G2), 5.3, 6.2 (M-7…M-9), 9.4 H4, 9.5, 9.6, 9.7, 9.8; chỗ sửa ghi "vòng 3". Số dòng mã engine của vòng 3 tính tại `8fe08b1` (mã crate không đổi ở các commit tài liệu sau đó); trích dẫn wgpu đọc từ mã nguồn 31.0.1, **không chạy**.

**Sửa đổi vòng 4 (2026-12-12, nhận xét chủ dự án).** Năm điểm: định danh adapter không đủ tin cậy; quy trình surface chưa nhất quán khi tạo Instance mới; thời điểm tăng/giảm `live_devices` và huỷ device dưới gate; X-A không chứng minh song song trên một device; "registry rỗng" lẫn với "không còn device sống". Nội dung ở 9.10; đã sửa tại 1.6, 4.1, 4.2, 4.3, 4.5 (L3, L4, L6, thêm L10), 4.7, 4.8 (9 sửa, thêm 23–25), 4.9 (R-10, R-11), 4.10 (X-0, X-A, X-B, X-H, X-I, X-K, X-N, thêm X-Q, kết luận G2), 6.2 (M-10…M-12), 9.1, 9.3, 9.6, 9.8; chỗ sửa ghi "vòng 4". Sau đó một vòng QC độc lập; các sửa theo QC (khe `Weak` chết/`Drop` chưa lấy gate, 6.3, sổ ngân sách, build thử nghiệm, kết luận G2, nền số dòng) ở 9.10.6; năm điểm P1 của vòng phản biện thứ tư (deadline chung, sở hữu `Acquired`, finalizer khi unwind, giới hạn kết luận X-B, tiêu chí X-Q/X-N/X-I) và việc G2 tách `Serialized`/`GpuCore` ở 9.10.7. Trích dẫn wgpu đọc từ mã nguồn 31.0.1, **không chạy**. Chính sách khi huỷ thất bại mà finalizer của vòng 4 áp dụng đã được thay ở vòng 5 (9.11.1).

**Sửa đổi vòng 5 (2026-12-12, nhận xét chủ dự án về bản `decd570`).** Huỷ device thất bại không còn được coi như đã huỷ: registry sang trạng thái `Poisoned` dính, `acquire` lỗi ngay, không tự phục hồi trong G2 (9.11.1, M-13). Đã sửa tại 4.1, 4.2 (thêm bước 0), 4.5 L10, 4.8 (thêm 26), 4.9 (thêm R-12), 4.10 (X-Q), 6.2 (M-13), 6.3 (vi), 9.10.3 (LD-2, I-2), 9.10.6, 9.10.7 P1-3. G2 tách thành sáu gói nghiệm thu G2.1–G2.6, mỗi hàng X-* và mỗi điểm M-* thuộc đúng một gói; ADR vẫn là một quyết định (9.11.2); đã sửa thêm phạm vi đầu văn bản, 4.10 (mở đầu, kết luận G2), 6.2. Bảng chỗ sửa vòng 5 ở 9.11.3. Không chạy, không biên dịch.

**Sửa đổi vòng 6 (2026-12-12, chủ dự án: ưu tiên độ ổn định, sửa các lỗi đã biết).** Chủ dự án duyệt đánh đổi chính của M-13; ba điểm con vẫn chờ (9.12.1). Đã sửa tại phạm vi đầu văn bản, 6.1 (#17), 6.2 (M-13), tiêu đề 9.11.1. Bảng chỗ sửa vòng 6 ở 9.12.6. Chỉ đọc văn bản; không chạy, không biên dịch.

### 9.1 Surface khi chọn device cho cửa sổ (sửa 4.2, 4.7) — [chờ xác nhận M-1]

**Vấn đề.** Surface gắn với Instance tạo ra nó; mỗi mục registry có Instance riêng (không dùng chung Instance, 4.2 bước 3). `DeviceRequest` cũ nhận một `&Surface` nên chỉ kiểm được với **một** Instance; bước 2 (duyệt nhiều mục) không thực hiện được như đã viết. Đường cửa sổ hiện tại tạo surface trước rồi chọn adapter bằng `compatible_surface` (`gpu/surface.rs:44-52`), lấy định dạng/alpha mode từ capabilities của surface (`:58-80`).

**Cơ chế chốt.**
- `pub(crate) trait SurfaceSource { fn target(&self) -> wgpu::SurfaceTarget<'static>; }`. **Chỉ `platform` cài** (cho `Arc<Window>`, đúng như `platform/mod.rs:107` đang truyền `window.clone()`). `gpu/` không thấy kiểu winit; luật lớp hiện có không đổi (`runtime`/`headless` vẫn không dùng wgpu/winit).
- `DeviceRequest.surface: Option<&dyn SurfaceSource>`. Registry trả `Acquired { surface: Option<GateScoped<wgpu::Surface<'static>>>, gpu: Arc<SharedGpu> }` (thứ tự trường và lớp bọc sửa sau phản biện vòng 4, 9.10.7 P1-2) (vòng 4; bản vòng 1–3 ghi dạng tuple, cùng nghĩa): surface trả về là surface đã được kiểm, **tạo từ Instance của `gpu`**, bộ vẽ cửa sổ dùng luôn, không tạo lại.
- Bước 2: với mỗi mục ứng viên (sống, khỏe, policy/hồ sơ khớp): `entry.instance.create_surface(source.target())` ⇒ **surface dò**; kiểm `is_surface_supported`. Đạt ⇒ chọn. Không đạt ⇒ thả surface dò ngay, xét mục kế.
- Bước 3 (tạo mới): Instance mới ⇒ `create_surface` ⇒ `request_adapter(compatible_surface: Some(&surface))` như hiện nay. Không có mục cùng `AdapterKey` ⇒ tạo device, trả **chính** surface đó. Có mục cùng khóa (bước 3a, vòng 4) ⇒ surface này thuộc Instance sắp bị bỏ nên **bị thả** cùng Instance/Adapter mới; tạo surface dò **mới** từ Instance của mục, kiểm `is_surface_supported`, đạt thì trả surface dò mới đó, không đạt ⇒ `Error::Surface` (bước 3b). Không có đường nào trả surface của một Instance khác Instance của `gpu`.
- Quy tắc:
  - S1 — Surface dò **không bao giờ** được `configure` (không tạo swapchain); chỉ surface được chọn mới được cấu hình.
  - S2 — Mọi surface dò bị loại được thả **trước** khi cấu hình surface được chọn và trước khi trả về (giả định chưa kiểm chứng 13).
  - S3 — Tạo/thả surface dò nằm dưới khóa registry và khóa ghi của gate ở mọi chế độ (sửa vòng 2, bảng 9.8; bản trước chỉ coi là thao tác GPU khi ≥2 device sống). Thứ tự khóa L1 không đổi.
  - S4 — Số surface dò tối đa mỗi yêu cầu = số mục sống + 2 (sửa vòng 4: thêm surface dò từ Instance của mục cùng khóa ở bước 3a, ngoài surface của Instance mới).
  - S5 — Surface giữ một bản sao `Arc<Window>` nên không sống lâu hơn cửa sổ về mặt kiểu; `platform` phải thả surface trước khi coi cửa sổ là đã đóng hoặc đã treo (9.6).
- Offscreen/headless không có surface ⇒ bỏ qua vị từ. Offscreen tạo trước chọn adapter không theo surface ⇒ cửa sổ tạo sau có thể không present được trên adapter đó ⇒ trường hợp 3 (đã có), nay có cơ chế cụ thể.
- **Bằng chứng mã (vòng 2, đọc mã wgpu 31.0.1, chưa chạy):** `wgpu-core` tạo một surface HAL cho **mỗi backend** bật trong Instance (`wgpu-core-31.0.1 src/instance.rs:214-233`) ⇒ một surface dò có thể tạo nhiều surface native. DX12: tạo surface chỉ dựng cấu trúc với `swap_chain` rỗng (`wgpu-hal-31.0.1 src/dx12/instance.rs:136-143`). Vulkan: surface tạo với `swapchain` rỗng (`src/vulkan/instance.rs:793-805`), thả chỉ gọi `destroy_surface` trên đúng handle đó (`src/vulkan/swapchain/native.rs:64-70`). GLES/WGL: tạo surface không đặt pixel format; pixel format chỉ đặt khi `configure` (`src/gles/wgl.rs:639-660`, `:834` trở đi). Không thấy đường trực tiếp phá swapchain chính. **Kết luận giới hạn:** chỉ là đọc mã của wgpu; hành vi driver (vd tạo `VkSurfaceKHR` trên cửa sổ đã có swapchain DXGI của Instance khác) **chưa kiểm chứng** ⇒ X-P (a2).
- Kiểm: X-C ghi số surface dò; X-P (a), (a2).

### 9.2 Thời điểm báo mất device (sửa X-E, thống nhất với X-J)

- Callback mất device và lỗi uncaptured là **một ô mỗi device** (1.4) ⇒ chỉ `SharedGpu` gắn, một lần; bộ vẽ không đăng ký đè. Đề xuất [M-5] mở rộng luật `check_boundaries` đã duyệt: `set_device_lost_callback`/`on_uncaptured_error` chỉ xuất hiện trong `gpu/shared.rs`. Callback chỉ cập nhật `health` (L2).
- Tiêu chí thống nhất cho X-E và X-J: bộ vẽ báo mất **từ thao tác đầu tiên bắt đầu sau khi `health` đã ghi nhận**. Thao tác chạy giữa lúc mất thật và lúc ghi nhận có thể `Ok`, lỗi validation hoặc hết bộ nhớ: không tính là trượt, nhưng báo cáo phải ghi kết quả và độ trễ.
- Không giả định callback chạy đồng bộ bên trong `device.destroy()`; X-E ghi thực tế (giả định 12).
- Error scope: theo mã wgpu đã đọc là thread-local (chưa kiểm). **Không** suy ra "mỗi bộ vẽ có scope riêng" khi hai bộ vẽ cùng luồng hoặc công việc chuyển luồng; giữ mẫu push → closure đồng bộ → pop (`gpu/scope.rs:15-31`) và giữ X-D/X-M như tiêu chí, không biến thành bảo đảm API.

### 9.3 Hồ sơ device: giải xung đột X-K (c) với X-N — chọn **từ chối nâng hồ sơ** [chờ xác nhận M-2]

X-K (c) cũ cho phép tạo device mới khi limits không đủ; X-N đòi "≤1 device khỏe mỗi adapter identity". Trên cùng một adapter, hai điều này mâu thuẫn. (Vòng 4: "adapter identity" trong mục này đọc là `AdapterKey`, 9.10.1; vì hồ sơ là hàm của khả năng adapter, vốn nằm trong khóa, nên từ chối theo khóa đúng cả khi khóa mơ hồ.)

| Phương án | Mô tả | Đánh giá |
|---|---|---|
| (a) Từ chối nâng hồ sơ | Mỗi adapter có **đúng một hồ sơ device** do engine định, tính **chỉ từ adapter** (9.7), không từ yêu cầu của bộ vẽ tạo trước. Yêu cầu vượt hồ sơ ⇒ lỗi rõ ràng (`Error::Device`, thông điệp nêu giới hạn/feature thiếu); không tạo device thứ hai cùng identity | Giữ bất biến X-N không cần cơ chế mới; Beta chỉ có một hồ sơ chung nên thực tế không phát sinh yêu cầu vượt. **Chọn** |
| (b) Thay device có điều phối | Tạo device hồ sơ cao hơn, chuyển dần bộ vẽ cũ sang | Trái "một bộ vẽ gắn một `DeviceId` suốt đời" (4.1); phải tạo lại tài nguyên — thực chất là G9 tự phục hồi, ngoài phạm vi |
| (c) Nhiều hồ sơ dưới gate | Cho ≥2 device trên cùng adapter, bảo vệ bằng gate độc quyền | Đúng cấu hình đa device chưa an toàn (1.5; giả định 2, 7); bỏ bất biến X-N; tăng nguy cơ giật khung (R-2) |

**Nếu M-2 bị bác** (vòng 4, theo QC), phải hoàn nguyên: 4.2 bước 3b và trường hợp 3 (lỗi thay vì device thứ hai), X-K (c), bất biến I-1 ở 9.10.1 và X-N/X-I (đếm theo khóa), bảng test 9.10.1 hàng 4–5; khi đó chọn lại (b) hoặc (c) ở bảng trên.

Hệ quả: 4.2 bước 3 và trường hợp 3 đã sửa (lỗi thay vì device thứ hai cùng identity). Khi có nhu cầu thật (vd target lớn hơn), nâng **hồ sơ engine cho mọi device** bằng ADR, không nâng theo từng yêu cầu. Device mới thay device **đã mất** (trường hợp 4) không vi phạm, vì device cũ không còn khỏe.

### 9.4 Giải phóng tài nguyên: bốn khái niệm tách biệt (sửa 4.3, giả định 5, X-H, X-J; ràng buộc cho G3) [chờ xác nhận M-3]

| Khái niệm | Là gì | Bộ nhớ GPU có thể được trả khi nào | Engine dùng khi nào |
|---|---|---|---|
| Vô hiệu handle | `destroy_*` gỡ mục khỏi bảng generational; handle cũ ⇒ `InvalidHandle` ngay | Không nói gì về bộ nhớ GPU | Luôn, đồng bộ (G3-2) |
| Thả đối tượng wgpu (`drop`) | wgpu giữ đối tượng nội bộ tới khi hết tham chiếu (bind group, command buffer đã submit chưa xong) | Sau khi GPU xong việc và device được bảo trì (submit/poll sau đó); thời điểm không xác định | Mặc định, ngay sau vô hiệu handle |
| Huỷ tường minh (`Texture::destroy()`/`Buffer::destroy()`) | Yêu cầu trả bộ nhớ sớm | Sớm hơn `drop`; nhưng nếu tài nguyên còn trong command đã encode **chưa submit** thì submit đó lỗi (giả định 15: đã đọc mã wgpu-core, chưa chạy) | Chỉ khi chứng minh được không còn encoder/command chưa submit tham chiếu (vd lúc thả cả bộ vẽ, sau khi đã submit hoặc bỏ mọi encoder). Không dùng trong đường `destroy_*` của Beta |
| Còn được command đã encode/submit tham chiếu | Khung đang dựng hoặc đã submit chưa xong dùng tài nguyên | Sau khi submission đó hoàn tất **và** engine đã thả mọi tham chiếu riêng (bind group, cache, mục pool) | Theo H2–H3 dưới đây |

**Quy tắc thời điểm (sửa vòng 2; thay câu "có hiệu lực từ khung sau" của bản trước, vốn mâu thuẫn với hàng "vô hiệu handle ngay"):**
- H1 — `destroy_*` vô hiệu **lookup ngay**, đồng bộ: mọi tra handle bắt đầu sau lời gọi ⇒ `InvalidHandle` (thao tác trên handle) hoặc bị bỏ qua (vẽ, H4).
- H2 — Công việc **đã giữ tham chiếu hợp lệ** trước lúc vô hiệu (command đã encode, đã submit, khung đã dựng xong kế hoạch) tiếp tục bình thường: engine giữ đối tượng wgpu tới khi công việc đó xong. Vô hiệu handle không huỷ ngang công việc đang bay.
- H3 — Thu hồi bộ nhớ theo **vòng đời riêng**: đối tượng chuyển sang `pending_release` (9.5), được trả khi đủ hai điều kiện ở hàng cuối bảng trên; không gắn với "khung sau".
- H4 — **Cùng một event vừa đưa handle vào display list vừa huỷ nó**: `App::event` chạy xong trước khi khung được dựng (`platform/mod.rs:125`, render sau đó), và display list là dữ liệu được giải handle lúc dựng khung ⇒ khi dựng, handle đã chết theo H1. Quy tắc: primitive tham chiếu handle chết **bị bỏ** và đếm vào `Diagnostics` (bộ đếm mới, sau G0 PR-3), không panic, không lỗi cả khung, không bao giờ vẽ tài nguyên khác (generation chặn ô tái dùng). Thứ tự gọi trong event không đổi kết quả này. Sửa vòng 3: **"bỏ primitive + đếm" là lựa chọn của thiết kế này cho đường vẽ**; ADR 0013 không đổi sang báo lỗi cả khung hay `FrameOutcome` lỗi cho trường hợp này — muốn đổi thì phải sửa ADR này. Headless theo cùng quy tắc (khung dựng sau `event`: bộ vẽ lười được lấy/tạo ở `headless.rs:322`, nền `8fe08b1`; tại `dd2c26a` là `headless.rs:265-277`).
  - Phân biệt hai loại test của G3: (i) **thao tác trên handle** (ghi/cập nhật dữ liệu, truy vấn, `destroy_*` lần hai, dùng handle của bộ vẽ khác) với handle đã chết ⇒ trả `Error::InvalidHandle` đồng bộ (G3-2, H1); (ii) **vẽ** primitive tham chiếu handle đã chết ⇒ primitive bị bỏ, bộ đếm `Diagnostics` tăng đúng số primitive bị bỏ, khung vẫn `Ok`/present bình thường, pixel ở vị trí đó không mang tài nguyên khác. Một test không thay được test kia.
- H5 — Đường `destroy_*` **không** gọi `Texture::destroy()`/`Buffer::destroy()` khi còn encoder chưa submit có thể tham chiếu tài nguyên: theo mã wgpu-core 31.0.1, `destroy` lấy mất tài nguyên nội bộ (`src/resource.rs:2040-2060`) và submit kiểm `try_inner` trên mọi texture command dùng (`src/device/queue.rs:2295-2297`) ⇒ submit lỗi, trả `None`. Chưa chạy.

- Kế toán: tách `held` (handle còn sống) và `pending_release` (đã vô hiệu, chưa đủ hai điều kiện ở H3). `pending_release` vẫn tính vào ngân sách riêng và sổ device (9.5) tới khi đủ điều kiện; cơ chế và đường bảo trì ở 9.5. **Bỏ** phương án "trả ngay khi `drop`, sai số tối đa một khung" của bản trước: không có cận một khung đã chứng minh (surface hiện cho tối đa 2 khung đang bay, `gpu/surface.rs:72`, và cửa sổ đứng yên không submit nên callback không chạy). Nếu chủ dự án vẫn chọn trả ngay khi `drop`, ghi là giới hạn **không có cận**.
- GPU xong việc **chưa** chứng minh bộ nhớ đã trả: còn tham chiếu trong bind group, cache, pool của engine thì wgpu chưa giải phóng. Số trong sổ là "byte engine còn giữ hoặc chưa chứng minh GPU xong", không phải số VRAM của driver.
- `Weak<SharedGpu>` chết chỉ chứng minh engine **không còn giữ `Arc`**; **không** dùng làm bằng chứng VRAM/bộ nhớ driver đã hoàn trả. X-H, X-J đo bộ nhớ bằng số đo của tiến trình/nền tảng và ghi riêng.
- `Device::destroy()` vẫn chịu ràng buộc 1.4 (panic nếu còn `BufferView` sống).

### 9.5 Ngân sách cưỡng chế cấp device (sửa 4.6) [chờ xác nhận M-4]

**Vấn đề.** Quota riêng từng bộ vẽ không chặn tổng vượt VRAM của device chung; nhiều layer/MSAA/blur về sau khuếch đại (R-5). Bản gốc chỉ đo `held_bytes`.

**Cơ chế (sửa vòng 2).** `SharedGpu.held_bytes` thành **sổ đặt chỗ** `DeviceLedger { reserved, pending_release, cap, budgets: theo RendererId }`, bảo vệ bằng **một khóa lá** (L8): trần và số đã đặt chỗ đổi trong **cùng** vùng khóa, nên phép kiểm cấp chỗ và cập nhật trần không chen ngang nhau. (Bản trước dùng compare-and-swap trên riêng bộ đếm byte: không đủ, vì trần có thể đổi giữa lúc đọc trần và lúc CAS.)
- **Định nghĩa và bất biến duy nhất (sửa vòng 4, thay ba cách viết trước):** `reserved` = byte của chỗ tạm chưa xác nhận **cộng** byte đã xác nhận (`held`) của mọi bộ vẽ trên device; `pending_release` = byte đã vô hiệu chưa trả (9.4 H3) của mọi bộ vẽ **cộng** khoản mồ côi (điểm (d) dưới đây); `used = reserved + pending_release`. **Điều kiện cấp:** `try_reserve(b)` thành công khi và chỉ khi `used + b ≤ cap` (sau khi đã qua ngân sách riêng). **Bất biến B-1:** ngay sau mỗi lần `try_reserve` thành công, trong cùng vùng khóa sổ, `used ≤ cap`. `used > cap` chỉ có thể xảy ra do hạ trần (dưới đây), không bao giờ do cấp chỗ. **Đối chiếu B-2** (khi không có chỗ tạm đang mở, vd cuối khung): `reserved` = Σ `held` của các bộ vẽ và `pending_release` = Σ khoản chờ của các bộ vẽ + mồ côi, chính xác từng byte. Các câu "đặt chỗ + yêu cầu ≤ trần", "Σ đặt chỗ ≤ trần", "`held_bytes` = Σ `gpu_bytes_held`" ở bản trước đều đọc theo B-1/B-2. Nếu M-4 bị bác: không có sổ, giữ `held_bytes` chỉ đo như 4.1/4.6 và hàng X-L bản chỉ đo.
- **Đặt chỗ:** trước mỗi cấp phát GPU có kế toán (texture viewport, atlas, đích + buffer đọc về offscreen, ước tính surface khi `configure`, sau G3 là texture/image), bộ vẽ gọi `try_reserve(bytes)` ⇒ nhận một **chỗ tạm**. Thứ tự kiểm: ngân sách riêng trước, rồi trần device (để lỗi chỉ ra đúng nguyên nhân; sau G0 PR-3 có thể thêm bộ đếm `Diagnostics` riêng cho trần device mà không breaking). Thất bại ⇒ chạy **bảo trì** một lần (dưới đây) rồi thử lại một lần; vẫn thất bại ⇒ cùng đường như vượt ngân sách riêng: offscreen `Error::Budget`, cửa sổ bỏ phần vượt + `Diagnostics.over_budget`.
- **Xác nhận hoặc hoàn trả:** cấp phát thành công (error scope sạch) ⇒ chỗ tạm thành `held`. Cấp phát thất bại (OOM/validation qua error scope, panic giữa chừng) ⇒ chỗ tạm **hoàn trả ngay** (kiểu RAII: chỗ tạm bị thả mà chưa xác nhận thì tự trả), không để rò.
- **Điểm cập nhật trần** (trần = `max(max_gpu_bytes)` của các bộ vẽ đang sống trên device): (1) tạo bộ vẽ — thêm ngân sách của nó trước lần đặt chỗ đầu tiên; (2) `set_budget` — thay ngân sách của bộ vẽ đó, tại thời điểm lệnh được áp (sau `event`, `platform/mod.rs:131-133`; ngữ nghĩa lệnh hoãn đã chốt ở 5.3 chỗ vướng 2, M-8: kiểm ngân sách trong một event dùng ngân sách lúc event bắt đầu); (3) thả bộ vẽ — bỏ ngân sách của nó sau khi `held` của nó đã chuyển sang `pending_release`. Ba điểm đều trong khóa sổ.
- **Hạ trần khi đã vượt:** trần giảm (thả bộ vẽ ngân sách lớn nhất, `set_budget` giảm) có thể làm `used > cap`. Không thu hồi chỗ đã cấp (eviction là G10); trạng thái "vượt sau hạ trần" được phép, được đếm (`Diagnostics`), và **mọi** đặt chỗ mới bị từ chối cho tới khi `used + b ≤ cap`. Bất biến kiểm được là B-1 (không phải "`used` không bao giờ vượt trần").
- **Trả (`pending_release` → trả):** theo H3 (9.4): submission cuối tham chiếu đã xong **và** engine đã thả mọi tham chiếu riêng. Offscreen: sau lần chờ theo chỉ số của `render` (9.8). Cửa sổ: đăng ký `Queue::on_submitted_work_done` sau submit của khung; callback chỉ ghi một atomic "đã xong tới khung k" (L2, L8); việc trả byte làm trên luồng bộ vẽ ở thao tác kế tiếp. Theo tài liệu wgpu-31.0.1 (`src/api/queue.rs:312-330`), callback **chỉ chạy khi có `submit`/`poll` tiếp theo** ở đâu đó; cửa sổ đứng yên không submit ⇒ callback không chạy.
- **Đường bảo trì có tiến độ** (bắt buộc, vì engine vẽ theo sự kiện, đứng yên không sinh khung). **Một lần bảo trì** = dưới gate theo chế độ hiện hành: `poll(PollType::Poll)` (không chặn; làm chạy callback hoàn tất của việc GPU đã xong), đọc atomic "đã xong tới chỉ số k", rồi trả mọi khoản đủ điều kiện H3; không encode, không submit, không acquire/present. Các điểm chạy:
  - (a) trước khi từ chối đặt chỗ vì trần/ngân sách: một lần bảo trì rồi thử lại một lần. Cửa sổ: không chặn (chỉ `poll(Poll)`); vẫn thiếu ⇒ từ chối như vượt ngân sách và bảo đảm timer bảo trì (b) đang hẹn. Offscreen (vốn đã chặn khi `render`): được chờ theo lát tới chỉ số submit cuối của các khoản chờ, tổng có hạn, trước khi từ chối.
  - (b) **[chờ xác nhận M-9 cho (b)–(e)] sửa vòng 3 — bảo trì tự hẹn lại** (thay "hẹn một lần"): bộ vẽ cửa sổ còn `pending_release` (hoặc device còn khoản chờ mồ côi, dưới đây) ⇒ `platform` giữ một **hạn bảo trì nội bộ** `maintenance_deadline: Option<Instant>` riêng, **không** nằm trong `Timers` của ứng dụng: hiện timer chỉ có `Redraw`/`Notify` và bị xoá khi lấy (`runtime/scheduler.rs:121-124`, `:169-178`), vòng lặp ngủ hẳn khi không còn hạn (`platform/mod.rs:214-216`), nên hẹn một lần mà GPU chưa xong thì `poll(Poll)` trả ngay, không ai hẹn lại, vòng lặp ngủ mãi. Thiết kế: `about_to_wait` đặt `ControlFlow` theo `min(timers.next_deadline(), maintenance_deadline)` (sửa `platform/mod.rs:248-250`); `new_events` chạy một lần bảo trì khi tới hạn **trước** `fire_due_timers` (`:244-246`); sau mỗi lần, còn khoản chờ ⇒ **tự hẹn lại** với chu kỳ tăng dần (đề xuất bắt đầu 16 ms, nhân đôi, trần 250 ms; chốt trong G2), hết khoản chờ ⇒ xoá hạn. Bảo trì **không** sinh `PlatformEvent`, không `request_redraw`, không vẽ/present; ứng dụng không thấy và không huỷ được hạn này (`TimerId` không dính vào). Không có tổng thời hạn dừng: quá T_GPU (đề xuất, chốt trong G2) thì đếm `Diagnostics` "khoản chờ quá hạn" và log một lần, **vẫn** hẹn lại ở chu kỳ trần tới khi hết khoản chờ, mất device hoặc thả bộ vẽ.
  - (c) `suspended` (9.6) ⇒ chờ theo lát tới chỉ số submit cuối, tổng có hạn; hết hạn mà còn khoản chờ ⇒ **không** bỏ: hạn bảo trì (b) tiếp tục trong trạng thái Treo (không cần surface).
  - (d) thả bộ vẽ ⇒ chờ theo lát như (c); hết hạn ⇒ **tiếp quản**: các đối tượng wgpu còn chờ cùng chỉ số submit và số byte chuyển sang danh sách **khoản chờ mồ côi** của `SharedGpu` (byte vẫn trong `pending_release` của sổ, gắn nhãn mồ côi; ngân sách của bộ vẽ bị thả rời khỏi tính trần theo điểm (3)). Danh sách mồ côi được dọn bởi: lần bảo trì đầu mỗi lần lấy gate của **bất kỳ** bộ vẽ nào trên device (chỉ trả khoản đã đủ điều kiện, O(số khoản xong)); điểm (a) của mọi bộ vẽ; hạn bảo trì (b) của mọi bộ vẽ cửa sổ còn sống trên device (cửa sổ coi khoản mồ côi như khoản chờ của mình khi quyết định hẹn lại). Không còn bộ vẽ nào ⇒ `Arc` cuối của `SharedGpu` bị thả, sổ mất theo device (không còn ai bị chặn); việc wgpu trả bộ nhớ khi thả device chưa kiểm chứng. Thả đối tượng wgpu của khoản mồ côi diễn ra **ngoài** khóa sổ (L8) nhưng có thể dưới gate (không phải thả `Arc<SharedGpu>`, nên không trái L4).
  - (e) **mất device** (`health` ghi nhận): GPU sẽ không hoàn tất bình thường; khoản chờ (kể cả mồ côi) của device đó được **xoá sổ** ở lần bảo trì kế tiếp — engine thả tham chiếu, trừ byte khỏi sổ, đếm `Diagnostics` — không chờ callback (giả định 22). Sổ của device đã mất không còn chặn ai: registry không cấp device đó cho bộ vẽ mới (4.2 trường hợp 4), thao tác của bộ vẽ cũ đã trả `Error::Device`. Hạn bảo trì (b) xoá khi không còn khoản chờ.
  - Headless: không có hạn bảo trì riêng; `render` offscreen chờ theo lát tới chỉ số của chính khung, nên khoản chờ chỉ còn khi lần chờ đó hết hạn; dọn ở đầu khung kế tiếp và (d) khi `run` trả về.
  - Bảo đảm: **có tiến độ** — khi GPU đã xong, `pending_release` về 0 trong tối đa một chu kỳ bảo trì cộng một lần bảo trì, không cần event/khung mới (giả định 19, chưa kiểm). **Không** bảo đảm thời gian GPU hoàn tất (R-8). Kiểm: X-L (iv).

**Trần mặc định — phương án:**

| Phương án | Trần device | Hệ quả |
|---|---|---|
| (1) Suy từ bộ vẽ | `max(max_gpu_bytes)` của các bộ vẽ đang sống trên device | Không cần API công khai mới; một bộ vẽ một mình giữ đúng hành vi hiện nay **về trần** (trần = ngân sách của chính nó), **nhưng** `pending_release` (M-3) làm số byte tính vào ngân sách cao hơn hiện nay cho tới khi GPU xong: hiện pool viewport thả texture không dùng **ngay** ở cuối khung (`gpu/viewport.rs:154-160`, `retain` theo `in_use`) và khi thiếu chỗ (`release_idle`, `gpu/viewport.rs:145-151`, gọi từ `gpu/draw.rs:233`), và `gpu_bytes_held` đọc thẳng nội dung pool (`gpu/context.rs:59-63`), nên byte được trả ngay khi `drop` (suy từ mã tại `8fe08b1`, chưa chạy); nhiều bộ vẽ chia chung trần. Là **chính sách quota**, không phải ước lượng VRAM: một bộ vẽ ngân sách lớn dù không dùng vẫn nâng trần cho mọi bộ vẽ; nó rời đi thì trần hạ và tổng đang giữ có thể vượt trần mới. **Khuyến nghị** (với các hệ quả trên) |
| (2) Cố định | 1 GiB (bằng `ResourceBudget::default`) | Đổi hành vi với bộ vẽ đặt ngân sách > 1 GiB |
| (3) Chỉ đo | không trần | Như bản gốc; giữ rủi ro R-5 |

Hệ quả công khai của (1)/(2): một bộ vẽ có thể nhận `Error::Budget` dù chưa chạm ngân sách riêng ⇒ sửa tài liệu `ResourceBudget` (`resource.rs:10-28`) và ghi chú phát hành. Trần giảm khi bộ vẽ có ngân sách lớn nhất bị thả: không thu hồi (eviction là G10), chỉ từ chối cấp phát mới (xem "Hạ trần khi đã vượt"). Trần không phải VRAM: OOM thật vẫn bắt qua error scope (giả định 18). Kiểm: X-L (i)–(iv).

### 9.6 Vòng đời Surface tách khỏi Device (suspend/resume) [chờ xác nhận M-11]

**Hiện trạng.** `resumed` trả ngay nếu đã có `state` (`platform/mod.rs:219-222`); module `platform` không có handler `suspended`; `Gfx` gộp cửa sổ và `Renderer` (gồm surface và device). Cấu hình winit không bật Android (`crates/macon-engine/Cargo.toml:23`). Thiết kế dưới đây là đích cho bộ vẽ cửa sổ dùng `SharedGpu`, áp ngay cho desktop; phần Android **chưa kiểm chứng**.

| Trạng thái | Giữ | Không giữ | Chuyển |
|---|---|---|---|
| Chưa có | — | cửa sổ, surface, device | `resumed` ⇒ tạo cửa sổ, lấy device + surface qua registry (9.1) ⇒ **Hoạt động** |
| Hoạt động | cửa sổ, surface đã cấu hình, `Arc<SharedGpu>`, phần riêng (pipeline theo định dạng, atlas, viewport pool, sau G3: handle) | — | `suspended` ⇒ **Treo**; mất device (health) ⇒ báo như 4.3, vẫn ở Hoạt động |
| Treo | `Arc<SharedGpu>`, phần riêng, handle G3 | surface, `SurfaceTexture` đang giữ (thả **trong** handler `suspended`) | `resumed` ⇒ (1) kiểm `health`: device đã mất ⇒ **không** `configure`, báo như 4.3, sang **Hỏng surface**; (2) tạo surface mới từ cửa sổ hiện tại bằng **Instance của device đang giữ** (`SharedGpu::create_surface(&dyn SurfaceSource)` dưới gate, vòng 4; không đi qua registry, không tạo Instance mới); `is_surface_supported` không đạt ⇒ **Hỏng surface**; (3) chọn lại định dạng và alpha mode từ capabilities mới; (4) định dạng khác trước ⇒ dựng lại **mọi phần phụ thuộc định dạng**, không chỉ pipeline (mục dưới); (5) `configure` dưới error scope, lỗi ⇒ **Hỏng surface** ⇒ **Hoạt động** |
| Hỏng surface | như Treo | surface | Bộ vẽ không đổi device (4.1) ⇒ báo `FrameOutcome::GpuError(Error::Surface(..))`, dừng tự vẽ. Tạo bộ vẽ mới trên device khác = handle G3 chết = G9, ngoài phạm vi Beta |

- Trong Treo: không `get_current_texture`, không vẽ, không present; yêu cầu vẽ lại bị bỏ; bộ hẹn giờ giữ như cũ; hạn bảo trì nội bộ (9.5 (b), vòng 3) tiếp tục chạy tới khi hết khoản chờ (không cần surface). Tạo tài nguyên qua `Context` (G3) khi Treo: đề xuất cho phép vì device còn, nhưng chưa kiểm trên GPU mobile chạy nền.
- Mất device khi đang Treo: `health` ghi nhận; báo ở khung đầu tiên sau `resumed` (bước (1): không `configure` trên device đã mất).
- **Resume đổi định dạng (vòng 2):** phần phụ thuộc định dạng gồm pipeline rect, `TextRenderer`, và **`ViewportPool`** — pool giữ `format` và các texture đã tạo theo định dạng cũ (`gpu/viewport.rs:14-24`), nên phải thả toàn bộ mục pool (theo 9.4, qua `pending_release`) và dựng lại pipeline của pool; sau G6a, mọi target Persistent cùng định dạng surface cũng phải tạo lại. Handle G3 có định dạng riêng của ứng dụng không bị ảnh hưởng. Kế toán của các mục bị thả đi qua sổ (9.5), không rò.
- **Alpha mode khi resume:** chọn lại từ capabilities mới như `gpu/surface.rs:73-77`; nếu alpha mode khác trước (vd `Opaque` ↔ `PreMultiplied`), quy ước alpha đầu ra của khung phải khớp alpha mode mới (quy ước alpha: ADR G6a, dự kiến). Chưa kiểm trên nền tảng nào.
- Minimize trên desktop (kích thước 0) **không** phải Treo: giữ surface, bỏ qua `configure` như hiện nay (`gpu/surface.rs:98-102`).
- Chưa kiểm chứng (giả định 14): thời điểm Android huỷ native window so với `suspended` của winit 0.30 và yêu cầu thả surface trước khi handler trả về; `Window` có dùng lại được sau `resumed` hay phải tạo lại; định dạng/alpha mode có đổi sau resume; GPU có dùng được khi ứng dụng chạy nền. ⇒ Android lifecycle prototype ngay sau G2; G2 chỉ kiểm phần desktop (X-P).

### 9.7 G7 capabilities tối thiểu — làm TRƯỚC G2 [chờ xác nhận M-6]

- `DeviceCapabilities` (`pub(crate)`, lưu trong `SharedGpu`). Phần **ghi một lần lúc tạo device**, lấy từ **device đã tạo**: `device.features()`, `device.limits()`, `adapter.get_downlevel_capabilities()`, `AdapterInfo` (backend, identity), `AdapterKey` và loại định danh xác định/mơ hồ (vòng 4, 9.10.1). Phần **theo định dạng** là hàm thuần của các giá trị trên, tính khi cần và ghi nhớ theo định dạng — nên **không** phụ thuộc cửa sổ đã tồn tại hay chưa (offscreen có thể tạo device trước mọi cửa sổ). Định dạng engine dùng độc lập với surface: offscreen `Rgba8UnormSrgb` (`offscreen.rs:16`), atlas màu `Rgba8Unorm` (`gpu/text_render.rs:522`), atlas mặt nạ `R8Unorm` (`gpu/text_render.rs:149`), định dạng trung gian (ADR G6a). Định dạng surface **không** nằm trong bản ghi device (bản trước ghi "định dạng surface đã chọn" vào bản ghi tạo một lần — mâu thuẫn khi device có trước cửa sổ); khả năng của định dạng surface được tra bằng cùng hàm lúc bộ vẽ cửa sổ cấu hình surface.
- **Khả năng được phép dùng trên device ≠ khả năng adapter (vòng 2, sửa vòng 3).** G7 tái hiện đúng thứ tự của wgpu-core 31.0.1 `describe_format_features` (`src/device/resource.rs:5556-5577`):
  1. **Feature bắt buộc của định dạng** (`:5560`, kiểm **trước** mọi nhánh): `device.features()` không chứa `format.required_features()` ⇒ định dạng **không được phép** ở mọi usage (wgpu trả `MissingFeatures`); G7 ghi "không dùng được" kèm feature thiếu, và Texture API/G6a trả lỗi rõ cho tổ hợp đó.
  2. **Nhánh adapter** (`:5572-5573`): device bật `Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` **hoặc** ở chế độ downlevel (thiếu `DownlevelFlags::WEBGPU_TEXTURE_FORMAT_SUPPORT`; device lấy downlevel từ adapter lúc tạo, `:655`) ⇒ khả năng được phép = khả năng adapter **đã hiệu chỉnh theo feature của device**: bỏ `FILTERABLE` của `R32Float`/`Rg32Float`/`Rgba32Float` khi device không bật `FLOAT32_FILTERABLE` (`:5542-5553`). Trong nhánh này G7 **dùng** giá trị đã hiệu chỉnh đó để quyết định usage/sample count/resolve/blend/lọc — đây chính là điều wgpu cho phép trên device.
  3. **Nhánh bảo đảm** (`:5575`): ngoài hai trường hợp trên ⇒ `format.guaranteed_format_features(device.features())`. Ở nhánh này khả năng adapter thô (`Adapter::get_texture_format_features`) chỉ ghi để chẩn đoán, không dùng để quyết định.
  - Hồ sơ engine không bật `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` (chỉ `TIMESTAMP_QUERY`) ⇒ trên adapter không downlevel luôn ở nhánh 3; adapter downlevel (vd một số backend GL) đi nhánh 2. Bản ghi G7 ghi rõ nhánh đã dùng. Bản vòng 2 vừa cho dùng khả năng adapter ở downlevel vừa cấm dùng nó để quyết định ⇒ đã bỏ câu cấm tuyệt đối. wgpu 31 không có truy vấn công khai theo device ⇒ G7 tái hiện quy tắc (giả định 20); X-O phủ cả ba nhánh và ca bị từ chối, kiểm bằng tạo tài nguyên thật. Bật `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES` vào hồ sơ là quyết định riêng (đổi hồ sơ cho mọi device, 9.3), chưa đề xuất.
- Capabilities của **surface** (định dạng, alpha mode, present mode, usages) ghi ở bộ vẽ cửa sổ, không ở `SharedGpu` (surface riêng mỗi cửa sổ, 4.7). Surface hiện chỉ xin `RENDER_ATTACHMENT` (`gpu/surface.rs:67`); không giả định surface đọc/sao chép được.
- **Hồ sơ device của engine** (dùng ở 9.3): `required_features = ∅`; `optional = TIMESTAMP_QUERY` (như 4.2); `required_limits = Limits::default()` như hiện nay — **chưa chứng minh** đủ cho target lớn hay đạt được trên mobile (giả định 17). Có thể thêm "limit tùy chọn có tên" (vd `max_texture_dimension_2d`) nâng tới `min(adapter, nhu cầu engine)`: xác định theo adapter, không theo thứ tự tạo. Không lấy mọi khả năng adapter làm yêu cầu mặc định.
- Mọi quyết định phụ thuộc phần cứng (sample count MSAA, usages của texture đích/trung gian, kích thước tối đa — `viewport_placement` đã đọc `device.limits()`, `gpu/draw.rs:212-216`) đọc từ bản ghi này.
- Không thêm API công khai ở G7 tối thiểu; truy vấn capabilities công khai là việc sau.
- Kiểm: X-0 (test thuần chọn hồ sơ), X-O.

### 9.8 Nhiều luồng submit và chờ GPU [chờ xác nhận M-7 cho L7]

- Queue dùng chung; mỗi luồng/bộ vẽ có encoder riêng (đúng với mã hiện tại: mỗi lớp tạo encoder riêng, `gpu/draw.rs:99-102`, submit ở `:158`). Spike chia sẻ Device/Queue qua `Arc` giữa luồng (`spikes/gpu-stress/src/main.rs:139-141`) chỉ chứng minh không crash trong điều kiện spike, **không** bảo đảm thứ tự logic giữa producer/consumer.
- Thứ tự thực thi giữa submit của các luồng là thứ tự các lời gọi `submit` thực sự xảy ra. Phụ thuộc tài nguyên giữa bộ vẽ (một bên ghi, một bên đọc) cần điều phối: bên đọc chỉ submit sau khi `submit` của bên ghi **đã trả về** (quan hệ happens-before phía CPU, vd cờ "sẵn sàng" gắn handle). Beta: handle thuộc bộ vẽ (G3-1) nên không có phụ thuộc chéo công khai; quy tắc áp cho nội bộ và cho sau Beta. Không dựa vào thứ tự của `write_texture`/`write_buffer` so với submit của luồng khác khi chưa kiểm.
- Trong một luồng, viewport được submit trước lớp cha (`gpu/draw.rs:58-60`) nên thứ tự đúng; nhưng mô hình này không đủ cho backdrop (ADR G6 riêng).
- Chờ GPU (hiện trạng): offscreen đọc về dùng `poll(wait_indefinitely)` (`offscreen.rs:357-361`) trong khi giữ khóa (`:206`).
- **Ngữ nghĩa poll (vòng 2, đọc mã, chưa chạy):** `PollType::wait_indefinitely()` = `Wait { submission_index: None, timeout: None }`, chờ submission mới nhất **của device tại thời điểm poll** — gồm việc của bộ vẽ khác cùng device — không phải submit cuối của luồng gọi, và không chờ submission xảy ra sau đó (wgpu-types-31.0.1 `src/lib.rs:284-320`). Chờ theo chỉ số riêng: `Queue::submit` trả `Option<SubmissionIndex>` (wgpu-31.0.1 `src/api/queue.rs:279-300`) rồi `poll(PollType::Wait { submission_index: Some(i), timeout: Some(lát) })`. `None` xảy ra khi submit lỗi (wgpu-core-31.0.1 `src/device/queue.rs:1931-1937`, lỗi đi qua bộ xử lý lỗi của device) hoặc trên WebGPU: khi đó **không** chờ, không thay bằng `wait_indefinitely`; khung báo lỗi qua error scope như hiện nay; bản đọc về (nếu có) coi là thất bại. wgpu-core chuyển `timeout` xuống lời chờ của HAL (`src/device/resource.rs:1079-1088`); độ chính xác theo từng backend (nhất là GLES) chưa kiểm.
- **Chờ theo chỉ số riêng không đủ:** (1) vẫn phải chờ mọi việc đứng trước trên cùng queue; (2) **không** giải quyết writer bị chặn: nếu chờ trọn dưới khóa đọc (hoặc độc quyền), tạo device (khóa ghi) phải đợi hết lần chờ. ⇒ **Chờ theo lát:** mỗi lát giữ gate theo chế độ hiện hành, gọi `poll` với `timeout = lát`; `PollError::Timeout` ⇒ nhả gate, nhường (writer đang chờ được vào), lấy lại gate **xác định lại chế độ** (có thể đã thành nhiều device), lặp; tổng thời gian có hạn (watchdog ⇒ lỗi, không treo). Độ dài lát chốt trong G2 (đo X-M, X-N).

**Giao thức gate (vòng 2, [chờ xác nhận M-7]).** Chế độ xác định mỗi lần lấy gate bằng `live_devices` đọc dưới gate.

| Chế độ | Encode, submit, tạo/thả tài nguyên | Chờ GPU (`poll`) | `configure`, `get_current_texture`, `present` | Tạo device, surface dò | Huỷ device (`Drop` của `SharedGpu`) |
|---|---|---|---|---|---|
| Nhiều device (≥2 mục sống, đo bằng `live_devices ≥ 2`, gồm device đang huỷ dở — vòng 4), mọi giai đoạn | gate độc quyền | độc quyền, theo lát | **độc quyền** (thời lượng chặn không có cận do engine bảo đảm, giả định 21; cấu hình hiện tại Fifo, latency 2, `gpu/surface.rs:71-72`) | khóa ghi, dưới registry (L1, S3) | khóa ghi, **không** lấy registry (L3); không xảy ra khi luồng đang giữ gate (L4, L10); `live_devices` giảm **sau** khi huỷ xong, trước khi nhả (9.10.3) |
| Một device, giai đoạn 1 | gate độc quyền | độc quyền, theo lát | độc quyền (như trên; **mở rộng miền chặn** so với hiện nay, R-9) | khóa ghi, dưới registry | như trên |
| Một device, giai đoạn 2 (chỉ sau G2 đạt) | khóa đọc | khóa đọc, theo lát | khóa đọc (không độc quyền) | khóa ghi, dưới registry | như trên |

- Không chế độ nào đưa thao tác GPU ra **ngoài** gate. Bản trước của L7 cho cửa sổ "không giữ gate qua `get_current_texture`/`present`", mâu thuẫn với chế độ nhiều device (mọi thao tác độc quyền) ⇒ đã bỏ.
- **Cận chặn (sửa vòng 3; bỏ lời hứa "tới một vsync" của vòng 2).** Theo mã wgpu 31.0.1 (đọc, chưa chạy): `get_current_texture` của wgpu-core truyền timeout `FRAME_TIMEOUT_MS = 1000` xuống `acquire_texture` của HAL (`wgpu-core-31.0.1 src/present.rs:31`, `:189-192`) ⇒ một acquire có thể giữ gate tới khoảng 1 s nếu backend tôn trọng timeout (chưa kiểm). `present` không có timeout từ wgpu: DX12 gọi thẳng `IDXGISwapChain3::Present` (`wgpu-hal-31.0.1 src/dx12/mod.rs:1502`), thời gian chặn tuỳ DXGI/driver. ⇒ Engine **không** hứa cận thời gian cho thao tác cửa sổ dưới gate; offscreen có thể chờ cửa sổ trong cả thời lượng acquire/present, cửa sổ chờ offscreen tối đa một lát chờ cộng thao tác đang chạy. Chỉ đo và ghi số (X-C, X-M, X-N), không có ngưỡng thiết kế.
- **Công bằng (vòng 3).** Gate là khóa tự cài (Mutex + Condvar), không dùng chính sách của `std::sync::RwLock`. Mọi yêu cầu **độc quyền** (tạo/huỷ device, surface dò, và mọi thao tác ở chế độ độc quyền) lấy **vé tăng dần** và được phục vụ **FIFO theo vé**, nên thứ tự giữa nhiều writer xác định, không writer nào bị vượt mãi. Yêu cầu **đọc** (chỉ giai đoạn 2) chỉ được vào khi không có độc quyền đang giữ **và** không có vé độc quyền nào đang chờ. Luồng chờ GPU theo lát nhả gate sau mỗi lát và xin lại như yêu cầu mới (vé mới, cuối hàng) ⇒ không giữ chỗ đầu hàng qua nhiều lát. Cận cho một writer = tổng thời lượng giữ của các yêu cầu đứng trước nó trong hàng; vì acquire/present không có cận (trên), cận này **không** có giá trị số bảo đảm — X-N chỉ assert thứ tự vé và ghi thời gian chờ.
- **Không lấy gate lồng nhau** (L9): mọi đường mã lấy gate đúng một lần ở hàm cấp trên; bên trong không gọi gì có thể xin gate (bộ vẽ khác, `Drop` của `Arc<SharedGpu>`/bộ vẽ). Nâng đọc → độc quyền = nhả rồi xin vé mới.
- Chuyển chế độ: một thao tác đã bắt đầu dưới khóa đọc giữ khóa đọc tới hết thao tác ⇒ writer chờ nó; vì vậy mọi thao tác dưới khóa đọc phải có thời lượng chặn **hữu hạn** (lát chờ có `timeout`; acquire/present: như cận chặn ở trên, hữu hạn chỉ khi backend/driver trả về). Thao tác kế tiếp tự thấy chế độ mới.
- **Đo giai đoạn 1 (vòng 3).** Hiện cửa sổ gọi acquire/vẽ/present đồng bộ trên event loop và **không** khóa (`platform/mod.rs:145`; `gpu/surface.rs:170`, `:185`, `:226`). Giai đoạn 1 đặt toàn bộ các thao tác đó vào gate độc quyền ngay cả khi chỉ có một device ⇒ G2 phải đo thời gian giữ gate theo loại thao tác cửa sổ và thời gian offscreen chờ vì cửa sổ (X-C biến thể 1 device, X-M); không thấy chu trình deadlock chắc chắn từ mã hiện tại (đọc mã, chưa chạy).

### 9.9 Tóm tắt thay đổi

| Chỗ sửa | Trước | Sau |
|---|---|---|
| 4.2 `DeviceRequest.surface` | `Option<&Surface>` | `Option<&dyn SurfaceSource>` + surface dò (9.1) |
| 4.2 bước 3, trường hợp 3 | có thể tạo device mới khi không thoả | lỗi nếu cùng identity với mục khỏe (9.3) |
| 4.3, X-E | báo mất "ở thao tác kế tiếp" | từ thao tác đầu tiên sau khi `health` ghi nhận (9.2) |
| 4.3, X-H, X-J, giả định 5 | `Weak` chết ≈ giải phóng | `Weak` chết ≠ VRAM trả; bốn khái niệm giải phóng (9.4) |
| 4.5 | L1–L6 | thêm L7, L8; vòng 3: L9 |
| 4.6, X-L | device-level chỉ đo | đề xuất cưỡng chế (9.5) |
| 4.7 | không nói về suspend | máy trạng thái Surface/Device (9.6), X-P |
| 4.10 | X-0…X-N | G7 tối thiểu trước G2 (9.7); thêm X-O, X-P; X-M thêm biến thể chờ GPU (9.8) |
| 4.8 | giả định 1–12 | thêm 13–18; vòng 2: 15, 16 đã đọc mã (chưa chạy), 18 sửa, thêm 19–20; vòng 3: 11, 19, 20 sửa, thêm 21–22 |
| 4.2 trường hợp 1–2, 4.5 L7, 9.8 (vòng 2) | L7 đưa acquire/present ra ngoài gate, mâu thuẫn chế độ nhiều device | bảng giao thức một/nhiều device; không thao tác nào ngoài gate; chờ theo chỉ số riêng + theo lát |
| 9.7, X-O (vòng 2) | cờ định dạng từ adapter; định dạng surface trong bản ghi tạo một lần | khả năng **được phép** trên device; định dạng surface tra ở bộ vẽ cửa sổ; X-O tạo tài nguyên thật |
| 9.5, L8, X-L (vòng 2) | CAS riêng bộ đếm; "không bao giờ vượt trần" | sổ khóa lá; điểm cập nhật trần; hoàn trả chỗ; hạ trần khi đã vượt; đường bảo trì idle/suspend |
| 9.4 (vòng 2) | "`destroy_*` có hiệu lực từ khung sau"; sai số "tối đa một khung" | H1–H5; bỏ cận một khung |
| 9.1, 9.6, X-P (vòng 2) | surface dò chỉ thử cửa sổ mới; resume chỉ dựng lại pipeline | bằng chứng mã wgpu-hal + X-P (a2); resume xử lý pool/target, alpha mode, mất device trước `configure` |
| 9.5 (b)–(e), 9.6, X-L (iv), R-8 (vòng 3) | bảo trì idle hẹn **một lần** ⇒ GPU chưa xong thì đứng yên mãi | hạn bảo trì nội bộ tự hẹn lại, không sinh khung; tiếp quản khoản chờ khi thả bộ vẽ (mồ côi cấp device), khi chờ treo hết hạn, khi mất device (xoá sổ); bảo đảm tiến độ, không bảo đảm thời gian GPU |
| 4.2, 4.5 L9, 4.7, 9.8, X-C, X-N, R-9 (vòng 3) | "chặn tới một vsync"; cờ writer chờ; bảng 9.8 "huỷ device dưới registry" | không cận cho acquire/present (timeout acquire 1000 ms của wgpu-core, present DX12 trực tiếp); hàng vé FIFO cho mọi yêu cầu độc quyền; không lấy gate lồng nhau; huỷ device không lấy registry (khớp L3); đo miền chặn mở rộng ở giai đoạn 1 |
| 5.3 chỗ vướng 2, 9.5 điểm (2) (vòng 3) | thứ tự `set_budget`/`create_texture` để mở | `set_budget` là lệnh hoãn; trong một event dùng ngân sách lúc event bắt đầu; test cùng-event nâng/hạ (M-8) |
| 9.7, X-O, giả định 20 (vòng 3) | vừa cho vừa cấm dùng khả năng adapter ở downlevel | kiểm feature bắt buộc của định dạng trước; nhánh downlevel dùng khả năng adapter đã hiệu chỉnh; X-O phủ ba nhánh và ca bị từ chối |
| 9.4 H4 (vòng 3) | "ADR 0013 có thể chọn báo lỗi" | "bỏ primitive + đếm" là lựa chọn cố định; tách test thao tác handle (`InvalidHandle`) với test vẽ handle chết (bỏ + đếm) |
| 4.10 kết luận G2 (vòng 3) | thời gian thu hồi có thể bị đọc như ngưỡng đạt | X-L (iv) đạt theo tiến độ; t_GPU và t_bảo trì chỉ ghi số; ngưỡng là đề xuất nghiệm thu ngoài ADR |
| 1.6, 4.1, 4.2 bước 3, trường hợp 3, 9.3, giả định 9, X-I, X-K, X-N (vòng 4) | "cùng identity + backend ⇒ dùng lại"; giả định bus ID phân biệt được GPU | `AdapterKey` là lớp tương đương; khóa xác định/mơ hồ; khóa trùng là điều kiện cần, dùng lại cần chứng minh tương thích; bất biến theo khóa; bảng test thuần (9.10.1) |
| 4.2 bước 3, 4.7, 9.1, 9.6 (vòng 4) | surface tạo ở Instance mới có thể đi cùng device của mục khác | surface của Instance bị bỏ luôn bị thả; chữ ký `SurfaceSource`/`Acquired`/`SharedGpu::create_surface`; nhiều cửa sổ; Android/iOS (9.10.2) |
| 4.2 `GpuGate`, 4.5 L3/L4/L6, thêm L10, 9.8 (vòng 4) | thời điểm đổi `live_devices` không nêu; khóa trong thân `Drop` có thể không bao trùm việc huỷ trường | tăng khi đăng ký xong, giảm khi huỷ xong, dưới khóa ghi; `GateScoped`, thứ tự trường, danh sách thả hoãn; X-Q chèn lỗi (9.10.3) |
| 4.2 trường hợp 1, X-A, X-B, kết luận G2 (vòng 4) | X-A (2 device) được dùng làm bằng chứng gỡ khóa | X-B đo chồng lấn thật trên một device phần cứng, cả hai giai đoạn; gỡ khóa dựa trên X-B (9.10.4) |
| 4.3, X-H, X-N (vòng 4) | "registry rỗng cuối test" | "không còn device sống" tách với "không còn entry sau một lần dọn" (9.10.5) |
| 4.1, 4.2, L3, LD-2, I-1, I-2, 6.3, 9.5, X-I, X-L, X-Q, kết luận G2 (vòng 4, sau QC) | `Weak` chết coi như mục mất (khe tạo device thứ hai khi `Drop` chưa lấy gate); 6.3 thiếu hệ quả công khai; bất biến sổ viết ba kiểu; `cfg(test)` cho test tích hợp; kết luận G2 thiếu nhiều hàng | mục đang huỷ chiếm chỗ tới khi `Drop` đặt cờ `teardown`, tạo mới chờ; 6.3 đủ hệ quả; B-1/B-2; feature thử nghiệm; đường đi khi từng hàng trượt (9.10.6) |
| 4.2 bước 3, LD-2, 9.10.2, 9.10.4, 9.10.6, R-10, X-B, X-I, X-N, X-Q, kết luận G2 (vòng 4, sau phản biện vòng 4) | chờ có hạn chưa có giá trị, không phủ toàn lời gọi; `Acquired` thả `Arc` trước surface; guard đặt cờ có thể bỏ bước giảm khi unwind; X-B được đọc như chứng minh song song; X-Q đòi số mục không đổi sau mọi lỗi | một deadline đề xuất 10 s cho toàn lời gọi, nêu phần không cắt được; surface trước `Arc`, bọc `GateScoped`; `TeardownFinalizer` (chính sách khi huỷ thất bại đã thay ở vòng 5, 9.11.1); X-B: chồng phạm vi gate + tiến độ, gỡ khóa là quyết định kỹ thuật; X-Q tách trước/sau đăng ký và prune; việc G2 tách `Serialized`/`GpuCore`; thông điệp `Error::Surface` bắt buộc (9.10.7) |
| 4.1, 4.2, LD-2, I-2, 9.10.6, 9.10.7 P1-3, X-Q, R-12, M-13 (vòng 5) | huỷ device thất bại được coi như huỷ xong, cho tạo device mới | registry `Poisoned` dính, `acquire` lỗi ngay, không tự phục hồi; chi tiết từng chỗ ở 9.11.3 |
| 4.10, 6.2 (vòng 5) | G2 nghiệm thu một khối | sáu gói G2.1–G2.6 merge độc lập, ánh xạ X-*/M-* (9.11.2) |
| 6.1, 6.2, 9.11.1 (vòng 6) | M-13 chờ xác nhận toàn bộ | đánh đổi chính đã duyệt (6.1 #17); (a), (b), (c) vẫn chờ; chi tiết từng chỗ ở 9.12.6 |

### 9.10 Sửa đổi vòng 4 — nhận xét chủ dự án 2026-12-12

Năm nhận xét (bốn P1, một P2). Không đổi quyết định đã duyệt: G1 phương án B, A dự phòng (6.1); G0 với `with_*` và `Diagnostics` (mục 7). Điểm thiết kế mới: M-10…M-12 (6.2); điểm cần chủ dự án quyết: 6.2 "Quyết định mới cần chủ dự án (vòng 4)".

#### 9.10.1 Khóa adapter khi định danh không chắc chắn [chờ xác nhận M-10]

**Vấn đề.** Quy tắc cũ (4.2 bước 3) dùng lại device khi "cùng adapter identity + backend". Đọc mã wgpu-hal 31.0.1 (1.6, giả định 23): DX12 tra bus ID theo VEN/DEV và lấy thiết bị đầu tiên khớp, nên hai GPU cùng model có **cùng** bus ID; GLES/Metal/adapter phần mềm để rỗng. Metadata giống nhau vì vậy không chứng minh cùng adapter vật lý.

**Định nghĩa.**
- `AdapterKey` = `AdapterInfo` **đầy đủ** (mọi trường, so bằng `Eq` của wgpu-types; gồm backend, `driver`, `driver_info`, `device_pci_bus_id`, `device_type`) + `adapter.features()` + `adapter.limits()` + `adapter.get_downlevel_capabilities()`. Là **lớp tương đương "engine không phân biệt được"**, không là định danh vật lý. Policy (hardware/software) **không** nằm trong khóa.
- Định danh **xác định**: `backend == Vulkan` **và** `device_pci_bus_id` khác rỗng (nguồn `VK_EXT_pci_bus_info`). Khi đó khóa ứng với đúng một adapter vật lý (giả định 9 (a)).
- Định danh **mơ hồ**: mọi trường hợp còn lại — DX12 (bus ID tra ngược, trùng giữa hai GPU cùng model), GLES, Metal, adapter phần mềm, Vulkan không có bus ID. Một khóa mơ hồ có thể gộp nhiều adapter vật lý.
- Loại định danh được ghi vào bản ghi capabilities (9.7) và log; không đổi thuật toán, chỉ đổi cách đọc bất biến và báo cáo.

**Quy tắc dùng lại (thay 4.2 bước 3).** Khóa trùng là **điều kiện cần**, không đủ. Dùng lại một mục chỉ khi có **chứng minh tương thích tường minh**: mục khỏe, `Weak` upgrade được; features/limits yêu cầu thoả hồ sơ của mục (9.3, 9.7); nếu có surface, surface dò tạo **từ Instance của mục** qua `is_surface_supported`. Khóa trùng mà không chứng minh được ⇒ lỗi rõ ràng (`Error::Device`/`Error::Surface`), **không** tạo device thứ hai. Khóa khác ⇒ device mới (tiến trình sang chế độ nhiều device nếu đã có device khác).

**Chọn hướng nào và vì sao.**

| Hướng | Đánh giá |
|---|---|
| (i) Chỉ dùng lại khi cùng Instance/handle adapter đã biết cùng vật lý | Không khả thi: `Adapter` không so được giữa hai Instance (1.6), mỗi mục có Instance riêng (không chia Instance, crash 4/21). Thực tế thoái hoá thành "không bao giờ dùng lại ở bước 3" = (ii). Loại |
| (ii) Mỗi lần request là mục riêng dưới gate, giới hạn số device | Khi hai policy hội tụ cùng adapter (CI chỉ có lavapipe — khóa mơ hồ) sẽ tạo **hai device trên cùng adapter vật lý**: đúng cấu hình đa device chưa an toàn (1.5: lavapipe SIGSEGV khi song song) và trái X-I. Giới hạn số device chỉ đổi rủi ro thành lỗi từ chối. Loại |
| (iii) Khóa đầy đủ + chứng minh tương thích + bất biến theo khóa | **Chọn.** Dùng lại "nhầm" một GPU khác cùng khóa **không sai tính đúng**: hồ sơ device là hàm của khả năng adapter (9.7), vốn nằm trong khóa, nên device trả về có đúng hồ sơ mà device mới sẽ có; surface được kiểm trên chính Instance của device đó; health được kiểm. Hệ quả chỉ là phân bố tải (một GPU gánh cả lớp, R-10). Ngược lại, không dùng lại khi không chắc thì tạo được hai device trên cùng GPU — đúng điều thiết kế B tránh. Metadata giống chỉ là điều kiện cần; tương thích được kiểm từng lần, không suy ra từ metadata |

**Bất biến phát biểu lại (thay "≤1 device khỏe mỗi adapter identity" của X-N, X-K, 9.3):**
- **I-1.** Quan sát dưới khóa registry: với mỗi `AdapterKey` K, có **≤1 mục khỏe chưa huỷ xong** (sống, hoặc đang huỷ — `Weak` chết nhưng chưa có cờ `teardown`, 9.10.6) mang K.
  - Khóa xác định ⇒ I-1 tương đương "≤1 device khỏe mỗi adapter vật lý".
  - Khóa mơ hồ ⇒ I-1 **mạnh hơn**: ≤1 device cho cả lớp (có thể gồm hai GPU). Đánh đổi đã chấp nhận: R-10.
  - Sửa sau QC (9.10.6): mục **đang huỷ** (`Weak` chết, `Drop` chưa hoàn tất LD-2) vẫn tính là chiếm khóa của nó, và không device mới nào được tạo khi còn mục đang huỷ ⇒ không có device mới cùng khóa sống chồng với device cũ đang huỷ.
  - Ngoài phạm vi I-1, đều rơi vào chế độ nhiều device (gate độc quyền, đếm bằng `live_devices`): device đã mất cùng device thay thế (trường hợp 4); một GPU lộ qua hai backend (giả định 25).
- **M-2 (từ chối nâng hồ sơ) giữ nguyên** và nhất quán với khóa mơ hồ: yêu cầu vượt hồ sơ của mục cùng khóa cũng vượt hồ sơ mà mọi adapter cùng khóa sẽ cho ⇒ từ chối không làm mất khả năng nào.
- Khóa trùng nhưng surface không hỗ trợ trên Instance của mục ⇒ `Error::Surface` (đề xuất bảo thủ, R-10). Phương án nới (cho phép một device dự phòng cửa sổ được đánh dấu riêng, bất biến I-1 thêm ngoại lệ "≤1 device dự phòng surface mỗi khóa") để chủ dự án quyết (6.2).

**Test thuần bắt buộc (X-0, X-K (a)).** Bộ so khớp là hàm thuần trên dữ liệu giả lập (khóa, hồ sơ, health, upgrade được, kết quả dò surface theo từng Instance), không gọi wgpu:

| # | Giả lập | Yêu cầu | Kỳ vọng |
|---|---|---|---|
| 1 | Vulkan, bus `0000:01:00.0`, mục khỏe | cùng khóa, tương thích | dùng lại; loại định danh = xác định |
| 2 | Hai GPU cùng model, Vulkan, bus `0000:01:00.0` và `0000:02:00.0` | adapter thứ hai | khóa khác ⇒ device mới; `live_devices = 2` (chế độ nhiều device) |
| 3 | Hai GPU cùng model, DX12, cùng chuỗi bus (tra ngược) | adapter thứ hai, tương thích | khóa trùng, mơ hồ ⇒ dùng lại; không device thứ hai |
| 4 | Như 3 | limits/features vượt hồ sơ | `Error::Device`, không device thứ hai |
| 5 | Như 3 | có surface, dò trên Instance của mục không hỗ trợ | `Error::Surface`; surface của Instance mới đã thả (đếm tạo = thả) |
| 6 | Vulkan, bus rỗng (lavapipe), mục policy `Default` | policy `Software`, cùng khóa | dùng lại (X-I hội tụ); policy không là khóa |
| 7 | Khóa chỉ khác `driver_info` | — | device mới |
| 8 | Khóa chỉ khác `adapter.limits()` hoặc `features()` | — | device mới |
| 9 | Cùng GPU giả lập qua DX12 và Vulkan | — | khóa khác ⇒ device mới; bộ đếm multi-device tăng (giả định 25) |
| 10 | Mục cùng khóa đã mất (health) | — | bỏ qua ⇒ device mới (trường hợp 4) |
| 11 | Mục cùng khóa, `Weak` chết, cờ `teardown` chưa đặt (đang huỷ) | — | **không** dọn, **không** tạo; trả "chờ rồi làm lại" (9.10.6); sau khi giả lập đặt cờ: mục bị dọn, device mới |
| 12 | Đường tắt `policy_hint` khớp, dò surface không hỗ trợ | có surface | không lỗi ở bước 2; sang bước 3 |
| 13 | Phân loại | Vulkan+bus; Vulkan rỗng; DX12; GL; Metal; CPU | xác định; mơ hồ; mơ hồ; mơ hồ; mơ hồ; mơ hồ |

#### 9.10.2 Surface: chữ ký và ngữ nghĩa cuối [chờ xác nhận M-11]

Soát toàn ADR: mọi chỗ nói surface khi chọn device (4.2 bảng và bước 2–4, trường hợp 3, 4.7, 9.1, 9.6) nay dùng chung các quy tắc dưới đây; `Option<&Surface>` chỉ còn ở phần mô tả lịch sử (4.2, 9.1, bảng 9.9).

```rust
// gpu/shared.rs — tất cả pub(crate)
trait SurfaceSource {                      // chỉ platform cài (Arc<Window>)
    fn target(&self) -> wgpu::SurfaceTarget<'static>;   // mỗi lần gọi tạo đích mới
}
struct DeviceRequest<'a> {
    policy: AdapterPolicy, required_features, required_limits,
    surface: Option<&'a dyn SurfaceSource>,
}
// Sửa sau phản biện vòng 4 (9.10.7, P1-2): surface khai báo TRƯỚC Arc, bọc GateScoped.
struct Acquired { surface: Option<GateScoped<wgpu::Surface<'static>>>, gpu: Arc<SharedGpu> }
fn acquire(req: &DeviceRequest<'_>) -> Result<Acquired, Error>;
impl SharedGpu {
    // Tạo surface từ Instance của CHÍNH device này + is_surface_supported, dưới gate (S3).
    fn create_surface(&self, src: &dyn SurfaceSource) -> Result<wgpu::Surface<'static>, Error>;
}
```

- **SV-1.** Mọi surface do engine tạo chỉ sinh ở `acquire` và `SharedGpu::create_surface`, luôn bằng Instance của device sẽ dùng nó. Đề xuất mở rộng luật `check_boundaries` (cùng tinh thần M-5): `create_surface` chỉ xuất hiện trong `gpu/shared.rs`.
- **SV-2.** `Acquired.surface` là `Some` ⇔ yêu cầu có surface; nó thuộc Instance của `Acquired.gpu`, đã qua `is_surface_supported`, **chưa** `configure` (S1).
- **SV-3.** Surface tạo từ Instance bị bỏ (bước 3a) bị thả **trước** khi trả về, dưới gate, cùng Instance/Adapter bị bỏ; không bao giờ được trả, cấu hình hay giữ lại (S2).
- **SV-4.** Bộ vẽ cửa sổ giữ surface trong `GateScoped` (L10), khai báo trước `Arc<SharedGpu>` ⇒ surface luôn huỷ trước device, dưới gate. Giai đoạn trung gian (từ `acquire` tới khi bộ vẽ dựng xong) cũng vậy: `Acquired` có cùng thứ tự trường và cùng lớp bọc (9.10.7, P1-2).
- **SV-5 — Nhiều cửa sổ.** Mỗi cửa sổ gọi `acquire` với `SurfaceSource` của chính nó và nhận surface riêng; device có thể dùng chung. Cửa sổ thứ hai không present được trên mọi device có sẵn ⇒ trường hợp 3: Instance + device mới **chỉ cho cửa sổ đó** (tiến trình sang chế độ nhiều device), trừ khi khóa trùng (⇒ `Error::Surface`, 9.10.1). Surface của cửa sổ thứ nhất không bị đụng, không chuyển sang Instance mới; một bộ vẽ không đổi device (4.1). Hiện `platform` chỉ có một cửa sổ (`Gfx` đơn, `platform/mod.rs:73-76`); quy tắc áp khi thêm nhiều cửa sổ.
- **SV-6 — Android/iOS.** `suspended` ⇒ thả surface (và `SurfaceTexture` đang giữ) trong handler, dưới gate; `resumed` ⇒ `gpu.create_surface(&source)` với `source` từ cửa sổ **hiện tại** (nếu nền tảng tạo lại cửa sổ thì là cửa sổ mới), bằng Instance của device đang giữ; không đi qua registry, không tạo Instance mới; không hỗ trợ ⇒ Hỏng surface (9.6). iOS áp cùng máy trạng thái (thả surface khi `suspended`) cho thống nhất; engine chưa build cho iOS, thời điểm iOS thu hồi layer khi chạy nền **chưa kiểm chứng** (như giả định 14 cho Android).

#### 9.10.3 `live_devices` và huỷ device [chờ xác nhận M-12]

- **LD-1 — Tăng sau khi tạo xong và đăng ký xong**, trong cùng vùng khóa ghi của gate (và khóa registry): Instance, Adapter, Device/Queue đã tạo; callback đã gắn (4.3); capabilities đã ghi (9.7); `Arc<SharedGpu>` đã dựng; mục đã chèn. Giữa `Arc::new` và `live_devices += 1` không có mã có thể lỗi/panic (registry `reserve(1)` trước khi dựng `Arc`). Lý do chọn "sau" thay vì "trước":
  - Khoảng chưa đếm được gate bao trùm: mọi đối tượng tạo dở chỉ tồn tại **bên trong** phạm vi gate độc quyền của lần tạo ⇒ không luồng nào khác chạy thao tác GPU lúc đó, nên không ai chọn sai chế độ vì bộ đếm chưa tăng.
  - Tăng trước thì đường lỗi phải hoàn tác; panic giữa "tăng" và "hoàn tác" để bộ đếm cao mãi (kẹt chế độ nhiều device). Tăng sau thì đường lỗi không có gì để hoàn tác.
- **Khởi tạo thất bại giữa chừng.** Hàm tạo khai báo theo thứ tự: danh sách thả hoãn → guard registry → guard gate → bộ giữ RAII `Creation { surface, queue, device, adapter, instance }`. Rust huỷ biến cục bộ theo thứ tự ngược khai báo ⇒ khi `Err` hoặc panic (unwind), `Creation` huỷ trước (dưới gate; trường huỷ theo thứ tự khai báo: surface trước, instance sau), rồi tới gate, registry, cuối cùng danh sách thả hoãn. Bộ đếm và registry chưa bị đổi ⇒ nhất quán, không rò, poison bỏ qua (L6). Lỗi khi dựng **phần riêng của bộ vẽ** sau khi đã nhận `Arc`: phần riêng dở huỷ dưới gate (biến cục bộ khai báo sau guard gate), `Arc` (khai báo trước guard gate) thả sau khi nhả gate; nếu đó là `Arc` cuối thì `Drop` của `SharedGpu` chạy như LD-2.
- **LD-2 — Giảm chỉ sau khi huỷ xong.** Duy nhất trong `Drop` của `SharedGpu` (L10 (c)): lấy gate độc quyền → tạo **finalizer** (9.10.7, P1-3) → `parts.take()` và huỷ (khoản chờ mồ côi, queue, device, adapter, instance) → đặt `completed = true` trên finalizer → finalizer chạy, đúng một trong hai nhánh (sửa vòng 5, 9.11.1): **thành công** (`completed`) — `live_devices -= 1`, `drop_completed_total += 1`, trạng thái mục `Done`; **thất bại** (huỷ `GpuParts` panic nên `completed` còn `false`) — `live_devices` **không** giảm, `teardown_failed_total += 1`, trạng thái mục `Failed`, `RegistryHealth` sang `Poisoned`; cả hai nhánh `notify_all` (9.10.6) → nhả gate. Finalizer chạy cả khi unwind, nên bộ đếm, trạng thái mục và trạng thái registry luôn đổi trong cùng một vùng gate. Tiền điều kiện: `Arc` cuối đã thả nên mọi bộ vẽ trên device đã huỷ phần riêng của chúng dưới gate (L10 (a), (b)). Tại thời điểm giảm (nhánh thành công), engine không còn giữ đối tượng GPU nào của device. Không gọi `Device::destroy()` (panic khi còn `BufferView`, 1.4). VRAM về driver hay chưa: không khẳng định (giả định 24, 9.4).
- **LD-3 — Không thả tham chiếu mạnh cuối khi đang giữ gate** (L4, L9, L10): `Arc` tạm của registry và `Arc` của lần tạo/dùng lại thất bại đi vào danh sách thả hoãn; bộ vẽ dựa vào thứ tự trường; callback wgpu (L2) **không** giữ `Arc<SharedGpu>` hay bộ vẽ (closure callback bị thả bên trong wgpu, có thể trong `poll`/huỷ device dưới gate).
- **LD-4 — Vì sao khóa trong thân `Drop` vẫn bao trùm việc huỷ.** Trong Rust, thân `Drop::drop` chạy **trước**, các trường được huỷ tự động **sau** khi thân trả về ⇒ guard lấy trong thân đã nhả khi trường bị huỷ. Vì vậy mọi trường chứa đối tượng GPU phải được `take()` và huỷ **bên trong** thân khi guard còn sống (mẫu `Serialized` hiện có, `offscreen.rs:48-53`); sau thân chỉ còn `None` và dữ liệu không phải GPU. Đường cửa sổ hiện tại **chưa** có lớp này (`Renderer { surface, …, gpu }`, `gpu/surface.rs:19-36`, huỷ không khóa) ⇒ G2 phải thêm. Build thử nghiệm: `Drop` của `GpuParts` và của `T` trong `GateScoped<T>` assert cờ "đang giữ gate" đang bật.
- **Bất biến I-2** (assert dưới gate trong build thử nghiệm, X-N, X-Q; sửa vòng 5, 9.11.1): `live_devices` = số `SharedGpu` đã đăng ký mà `Drop` chưa hoàn tất LD-2 **thành công** = số mục registry chưa ở trạng thái `Done` (mục sống, đang huỷ và `Failed`; 9.10.6) = `registered_total − drop_completed_total` (ba atomic `registered_total`, `drop_completed_total`, `teardown_failed_total`, mỗi cái đổi trong cùng vùng khóa ghi với `live_devices`), và số `SharedGpu` được dựng mà không đăng ký = 0. Hệ quả: `live_devices` ≥ số mục upgrade được; chênh lệch = device đang huỷ dở + `teardown_failed_total` (mục `Failed` được đếm như device có thể còn sống tới hết tiến trình).
- Kiểm: X-Q (chèn lỗi từng bước, huỷ đồng thời), X-N.

#### 9.10.4 Acceptance concurrency (sửa X-A, X-B, kết luận G2)

- X-A trộn phần cứng + phần mềm = 2 device ⇒ theo bảng 9.8 luôn ở chế độ nhiều device, gate độc quyền ở mọi giai đoạn. X-A chỉ chứng minh an toàn của chế độ nhiều device, **không** chứng minh song song trên một device. Bản trước (4.2 trường hợp 1, kết luận G2) dựa vào "X-A giai đoạn 2" cho việc gỡ khóa: đã sửa.
- X-B viết lại: nhiều bộ vẽ trên **cùng một device phần cứng**, cả giai đoạn 1 và 2, đo bằng bộ đếm thật trong build thử nghiệm (`ops_in_flight`, `max_overlap`, nhật ký thao tác kèm chế độ gate). Giai đoạn 1: `max_overlap == 1` (tuần tự hoá có chủ đích), 0 lỗi. Giai đoạn 2: `max_overlap ≥ 2` ở mọi lượt N ≥ 2, 0 lỗi; lượt không quan sát được chồng lấn là lượt không kiểm được, không phải lượt đạt. "Không crash" một mình không đủ.
- Phạm vi phép đo: chồng lấn phía CPU khi dùng chung `Device`/`Queue` (nơi spike ghi crash/treo), không phải GPU thực thi song song. Sửa sau phản biện vòng 4 (9.10.7, P1-4): `max_overlap ≥ 2` chỉ chứng minh hai **phạm vi giữ gate** chồng nhau; bổ sung dấu vết từng lời gọi wgpu và tiêu chí tiến độ; vẫn **không** loại trừ khóa nội bộ của wgpu/driver.
- Kết luận G2: gỡ khóa render (6.1 #3) là **quyết định kỹ thuật** dựa trên X-B giai đoạn 2 (chồng lấn phạm vi gate + tiến độ trong cửa sổ chồng + 0 lỗi) cùng X-G, X-N — không phải chứng minh "song song thực sự". X-B giai đoạn 1 trượt ⇒ về A; giai đoạn 2 trượt ⇒ đề xuất giữ B giai đoạn 1, chủ dự án quyết. Cột "Console" của X-B: giai đoạn 2 trên Windows phần cứng và biến thể cửa sổ cần console; ngân sách CI thêm X-B lavapipe (6.2).

#### 9.10.5 `Weak` và registry: "không còn device sống" ≠ "không còn entry"

- **Không còn device sống** = `live_devices == 0` **và** mọi mục registry có `Weak::upgrade()` thất bại. `live_devices` là thước đo chính vì nó tính cả device đang huỷ dở mà `Weak` đã chết. Hook thử nghiệm đọc dưới khóa registry; `Arc` tạm (nếu upgrade được, tức kiểm trượt) thả sau khi nhả khóa (L3).
- **Không còn entry** = sau **một lần dọn tường minh** (hook thử nghiệm `prune`, hoặc một lần lookup bất kỳ, vốn dọn ở bước 1) **sau khi** `live_devices == 0`, số mục = 0. Mục đang huỷ (chưa có cờ `teardown`) không bị dọn (9.10.6), nên phải chờ "không còn device sống" trước. Không dọn trong `Drop` (L3 cấm `Drop` lấy registry) ⇒ giữa hai lần lookup, mục chết còn lại là đúng thiết kế.
- **Cận số mục:** mỗi lần thêm mục đều đi qua một lookup đã dọn ⇒ số mục ≤ số device sống tại lần lookup gần nhất + 1.
- **Mục chết không phải rò VRAM:** khi `Arc` cuối thả, `Drop` đã huỷ mọi đối tượng GPU (9.10.3); `Weak` chỉ giữ vùng nhớ CPU của khối điều khiển `Arc` (cỡ `SharedGpu`, các trường GPU đã rỗng) tới khi mục bị dọn. Ngược lại, `Weak` chết cũng **không** là bằng chứng VRAM đã trả (9.4): bộ nhớ đo bằng số đo của tiến trình/nền tảng (X-H, X-J).
- Vòng 5 (9.11.1): mục `Failed` không bao giờ bị dọn và vẫn được đếm trong `live_devices`, nên hai tiêu chí trên chỉ áp cho lượt không có huỷ thất bại; với mục `Failed`, câu "mục chết không phải rò VRAM" **không** áp dụng (không biết wgpu còn giữ gì, giả định 26).
- Đã sửa: X-H, X-N (tách hai tiêu chí), 4.3 (mục chết còn tới lần tra sau).


#### 9.10.6 Bổ sung sau QC độc lập (vòng 4)

**Khe "`Weak` chết nhưng `Drop` chưa lấy được gate" (sửa 4.2 bước 1 và 3, L3, LD-2, I-1, I-2, 9.10.5).** Khi `Arc` cuối về 0, `Weak` chết **ngay**, còn `Drop` của `SharedGpu` phải chờ gate độc quyền (LD-2). Bản LD-1…LD-4 trước đó chỉ bảo đảm tạo và huỷ **tuần tự** dưới khóa ghi: một luồng tạo device có thể lấy gate trước `Drop`, thấy `Weak` chết, coi mục như đã mất và tạo device mới cùng khóa trong khi device cũ còn sống — trái I-1/X-N. Thiết kế chặn:
- Mỗi mục registry có `teardown: Arc<TeardownState { done: Mutex<bool>, cv: Condvar }>`, `SharedGpu` giữ cùng `Arc` đó. `Drop` (LD-2) đặt `done = true` và `notify_all` **sau** khi huỷ xong và giảm `live_devices`, vẫn dưới gate. (Sửa sau phản biện vòng 4: bản này từng ghi "cờ được đặt bởi một guard nên cũng được đặt khi unwind" mà không nói bộ đếm — guard đó có thể đặt cờ trong khi bước giảm bị bỏ qua. Thay bằng **một finalizer** cập nhật **cả** bộ đếm **và** trạng thái, chính sách khi huỷ thất bại: 9.10.7, P1-3, thay ở vòng 5 bằng 9.11.1.) `Drop` không chạm registry (L3 giữ nguyên). Sửa vòng 5: `done: Mutex<bool>` thành trạng thái ba giá trị `Pending | Done | Failed`; `Failed` cũng được `notify_all` nhưng không giảm `live_devices` và không cho dọn (9.11.1).
- Phân loại mục: **sống** (`Weak` upgrade được), **đang huỷ** (`Weak` chết, `Pending`), **đã huỷ** (`Done`), **hỏng** (`Failed`, vòng 5: vẫn đếm, không dọn, registry đã `Poisoned`). Bước 1 chỉ dọn mục đã huỷ. Mục đang huỷ vẫn **chiếm chỗ** khóa của nó.
- Trước khi tạo device (bước 3), nếu còn mục đang huỷ **bất kỳ**: nhả gate và registry (thả hoãn `Arc` tạm), chờ `cv` của các mục đó **không giữ khóa nào**, rồi làm lại từ bước 0 (4.2). Thức dậy vì mục chuyển sang `Failed` ⇒ bước 0 thấy `Poisoned` ⇒ lỗi ngay, không chờ thêm (vòng 5, 9.11.1). Chờ mọi mục đang huỷ (không chỉ cùng khóa) vì khóa chỉ biết sau `request_adapter`, tức là sau khi đã tạo Instance mới; cách này đơn giản hơn và chi phí chỉ là một lần huỷ device. Chờ có hạn theo **deadline chung của lời gọi** (9.10.7, P1-1): hết hạn ⇒ `Error::Device` rõ ràng, không tạo device, đếm `Diagnostics`.
- Không deadlock: luồng chờ không giữ registry hay gate; `Drop` chỉ cần gate, mà gate được phục vụ FIFO (9.8). Nếu chính luồng yêu cầu là luồng thả `Arc` cuối (danh sách thả hoãn), `Drop` chạy đồng bộ xong trước khi luồng đó bắt đầu chờ.
- Hệ quả: I-2 thành `live_devices` = số mục chưa ở `Done` (mỗi mục đăng ký đúng một lần ở LD-1, rời `Pending` đúng một lần ở LD-2; vòng 5: mục `Failed` vẫn được đếm, 9.10.3). Đường tắt bước 2 không phải chờ: dùng lại một mục **sống** khác không tạo device.
- Kiểm: bảng test thuần 9.10.1 hàng 11 (mục đang huỷ ⇒ "chờ rồi làm lại"); X-Q ca hook trễ trong `Drop`; X-N assert I-1, I-2 dưới gate. Chưa có cài đặt, chưa chạy.

**Các sửa nhỏ khác theo QC.**
- 6.3 thêm các hệ quả hành vi công khai của mục 9 (M-3, M-4, M-7, M-9, M-10). 9.5 phương án (1) không còn ghi "giữ đúng hành vi hiện nay": `pending_release` đổi hành vi ngay cả với một bộ vẽ đứng riêng, vì pool viewport hiện thả ngay ở cuối khung.
- Sổ ngân sách: một định nghĩa (`used = reserved + pending_release`), một bất biến (B-1) và một phép đối chiếu (B-2), áp cho 9.5, X-L và 4.1. 4.1 ghi rõ `held_bytes` chỉ đo nếu M-4 bị bác.
- 4.2: gate là khóa tự cài, không phải `std::sync::RwLock`; phần "Chưa kiểm chứng" ghi L1–L10. 4.10 định nghĩa "build thử nghiệm" là feature Cargo (`cfg(test)` không áp cho `tests/`) và nói rõ giai đoạn 2 chỉ chạy trên nhánh prototype.
- Thẻ M: 9.6 thuộc M-11; 9.5 (b)–(e) gắn M-9; 9.3 liệt kê các chỗ phải hoàn nguyên nếu M-2 bị bác.
- Kết luận G2 thêm đường đi khi X-0, X-E, X-H, X-J, X-K, X-L, X-M, X-O, X-P trượt. Bỏ con số "0.4 s" không có nguồn; ghi mức tin cậy 95% cho quy tắc 3/n; ngưỡng 10% của X-C gắn nhãn đề xuất.
- Nền số dòng: H4 (9.4) trích `headless.rs:322` tại `8fe08b1`; 5.3 ghi nền `dd2c26a` cho các trích dẫn không ghi nền.


#### 9.10.7 Khép năm điểm P1 của vòng phản biện thứ tư (vòng 4)

Vòng phản biện thứ tư (đọc tĩnh tại `68cb773`, không chạy) không thấy chu trình deadlock **nếu tuân thủ đủ luật** L3, L9, L10. Vi phạm L10 (thả `Arc` cuối khi đang giữ gate) vẫn tự deadlock; cơ chế `teardown` không cứu được vi phạm này, chỉ assert của build thử nghiệm phát hiện được (L10). Còn năm điểm P1 và ba câu hỏi phụ, sửa như sau.

**P1-1 — Một deadline cho toàn lời gọi.**
- `acquire` và `SharedGpu::create_surface` tính `deadline = Instant::now() + T_acquire` **một lần** khi vào hàm. Mọi lần chờ có thể huỷ đều dùng deadline này, xuyên mọi lần quay lại bước đầu (bước 0 từ vòng 5): chờ khóa registry, chờ vé gate, chờ cờ `teardown`. Vòng 5: khi registry `Poisoned` thì không có lần chờ nào, `acquire` lỗi ngay (9.11.1); deadline chỉ áp cho registry khỏe. Vì vậy registry cũng là khóa tự cài (Mutex + Condvar, chờ có hạn), không dùng `std::sync::Mutex`, vốn không có `lock` có hạn. Giá trị `T_acquire` là **đề xuất chưa đo**: 10 s, gấp khoảng 50 lần thời gian tạo device ~0.2 s ở 1.5; chốt trong G2 theo X-N/X-Q.
- Hết hạn ⇒ huỷ vé gate đang chờ (hàng vé phải hỗ trợ rút vé), thả mọi đối tượng tạo dở theo LD-1, rồi trả `Error::Device("GPU acquire timed out after <T>: waiting for <registry | gate | teardown of DeviceId n>")`. Không trả `NoAdapter`; đếm `Diagnostics`.
- **Không bị cắt bởi deadline:** việc xả danh sách thả hoãn và một `Drop` đồng bộ đang chạy. Huỷ device không được bỏ giữa chừng, nên lời gọi có thể trả **muộn hơn** deadline đúng bằng thời gian xả. Thời gian xả lại bị chặn bởi lần chờ gate của `Drop`.
- **FIFO không cho cận thời gian:** hàng vé chỉ định thứ tự giữa các writer. Thao tác đang giữ gate chỉ có cận khi nó là lát `poll` có `timeout` đã chọn (9.8). acquire/present của cửa sổ có cận chỉ khi backend tôn trọng timeout (acquire 1000 ms ở wgpu-core; present không có, giả định 21). Deadline là cận **duy nhất** mà người gọi `acquire` có, và nó cũng không tuyệt đối (gạch đầu dòng trên).
- **`Arc` rò hoặc còn trong danh sách hoãn:** `Weak` vẫn upgrade được ⇒ mục là **sống**, không phải "đang huỷ". Hành vi mong muốn: lời gọi khác **dùng lại** device sống đó nếu tương thích (bước 2/3a), **không chờ**. Danh sách hoãn là RAII cục bộ của chính lời gọi, xả xong trước khi lời gọi trả về; không có tác nhân nào khác phải xử lý nó. `Arc` bị rò thật (vd chu trình tham chiếu) giữ device sống mãi: đó là lỗi chương trình, I-1 vẫn đúng vì mục vẫn sống; build thử nghiệm phát hiện bằng tiêu chí "không còn device sống" cuối test (9.10.5).

**P1-2 — Sở hữu `Acquired` trong giai đoạn trung gian.**
- `Acquired { surface: Option<GateScoped<wgpu::Surface<'static>>>, gpu: Arc<SharedGpu> }`. Surface khai báo **trước** `Arc` và được bọc `GateScoped`. Khi `Acquired` bị bỏ ở bất kỳ đâu (lỗi, panic, người gọi bỏ kết quả), Rust huỷ trường theo thứ tự khai báo: surface huỷ trước dưới gate (gate được lấy rồi nhả bên trong `GateScoped`), sau đó mới thả `Arc` ngoài gate. Nếu đó là `Arc` cuối thì LD-2 chạy. Không còn đường nào thả surface sau device hay ngoài gate.
- Luật dùng: bộ vẽ nhận `Acquired` **nguyên khối** rồi chuyển trường vào struct của mình (cũng surface trước `Arc`, SV-4). **Không** tách `Acquired` thành hai biến cục bộ trước khi bộ vẽ dựng xong: thứ tự huỷ của biến cục bộ dễ đảo khi sửa mã. Người gọi đang giữ gate không được bỏ `Acquired`; nó thuộc L10 (d), đưa vào danh sách thả hoãn.
- Kiểm: X-Q thêm ca "bỏ `Acquired` trên đường lỗi sau khi nhận" (có device mới và device dùng lại). Assert: surface huỷ khi cờ gate bật, **trước** khi LD-2 của device bắt đầu.

**P1-3 — Unwind và tính nhất quán của `live_devices`.**
- Trong `Drop` của `SharedGpu`: lấy gate → tạo `TeardownFinalizer` (biến cục bộ khai báo **sau** guard gate, nên huỷ **trước** guard gate) → `drop(self.parts.take())` → `finalizer.completed = true`. `Drop` của finalizer, chạy cả khi đường bình thường lẫn khi unwind, chọn nhánh thành công/thất bại theo `completed` rồi `notify_all` (hai nhánh: LD-2, 9.10.3). Không còn guard nào đặt cờ tách rời với bộ đếm; bản cũ đặt `done = true` sớm mà có thể bỏ qua bước giảm, nay đã bỏ. Sửa vòng 5: nhánh không còn chọn theo `std::thread::panicking()`, vì hàm này cũng trả `true` khi `SharedGpu` bị thả trong lúc unwind vì một panic **khác** (vd ứng dụng panic và bộ vẽ bị thả theo), nên có thể xếp nhầm một lần huỷ thành công là thất bại.
- Rust vẫn huỷ các trường còn lại của `GpuParts` khi một trường panic lúc huỷ. Vì vậy sau unwind, engine không còn giữ đối tượng wgpu nào của device; phần wgpu bên trong chưa huỷ xong (nếu có) là rò bên trong wgpu, chưa kiểm.
- **Chính sách khi huỷ thất bại (sửa vòng 5): registry `Poisoned`, fail-safe — 9.11.1.** Chính sách của bản `decd570` (coi lần huỷ thất bại như huỷ xong: giảm bộ đếm, cho dọn mục, cho lần tạo kế tiếp tạo device mới) **đã bỏ**: nó cho tạo device mới trong khi wgpu/driver có thể còn giữ device cũ, đúng rủi ro mà `SharedGpu` được lập ra để loại. Lý do bản đó đưa ra để không chọn "đánh dấu hỏng" không còn áp dụng (9.11.1). Panic khi đang unwind sẵn thì tiến trình abort (ngoài phạm vi).
- I-2 (sửa vòng 5): `live_devices` = số mục chưa ở `Done`; mục `Failed` vẫn được đếm (9.10.3). Kiểm: X-Q điểm chèn (P) "panic khi huỷ `GpuParts`", tiêu chí ở 9.11.1.

**P1-4 — X-B không chứng minh "song song thực sự".**
- `max_overlap ≥ 2` chỉ chứng minh hai **phạm vi giữ gate** chồng nhau. Nó không loại trừ trường hợp một luồng tăng bộ đếm rồi bị scheduler dừng, hoặc cả hai luồng cùng xếp hàng ở một mutex bên trong wgpu/driver.
- X-B (4.10) thêm dấu vết từng lời gọi wgpu và **tiêu chí tiến độ**: trong ít nhất một cửa sổ chồng của mỗi lượt, mọi luồng tham gia đều hoàn tất (vào và ra) ít nhất một lời gọi. Tiêu chí này cho thấy các lời gọi thực sự tiến triển trong khi gate cho phép chồng, nhưng vẫn **không** loại trừ khóa nội bộ của wgpu/driver.
- Gỡ khóa render là **quyết định kỹ thuật** dựa trên X-B giai đoạn 2 (chồng lấn + tiến độ + 0 lỗi) cùng X-G, X-N, không phải "chứng minh song song". Đã sửa lời ở 4.10 và 9.10.4. Việc đạt `max_overlap ≥ 2` ở mọi lượt chưa kiểm chứng.

**P1-5 — Tiêu chí X-Q, X-N, X-I.** X-Q tách số mục theo thời điểm lỗi: trước hay sau đăng ký, trước hay sau prune. X-N dùng I-1 mới (gồm mục đang huỷ), không dùng "upgrade được". X-I giữ mọi bộ vẽ sống tới barrier cuối. Đã sửa ở 4.10.

**Q2 — Mã hiện tại không dùng lại được nguyên trạng: việc G2 cụ thể.** Không thể giữ `Serialized` (`offscreen.rs:33-53`, huỷ **toàn bộ** `Gpu` dưới khóa) rồi chỉ thêm `Arc<SharedGpu>` vào `Gpu`: nếu `Gpu` chứa `Arc` cuối thì `Drop` của `SharedGpu` xin gate lần nữa bên trong vùng khóa (L4, L9). Mẫu `Option::take()` rồi huỷ khi guard còn sống vẫn viết được bằng safe Rust (`unsafe_code = "forbid"` giữ nguyên, `Cargo.toml:15`). Việc G2:
1. Tách `GpuCore { device, queue, rect_pipeline }` (`gpu/context.rs:12-16`): `device`/`queue` (cùng instance/adapter) chuyển vào `SharedGpu.parts`; `rect_pipeline` (phụ thuộc định dạng, 1.1) chuyển sang phần riêng của bộ vẽ.
2. `Gpu` thành phần riêng không chứa `Arc`, bọc `GateScoped`. `OffscreenRenderer { gpu: Serialized, adapter_name }` (`offscreen.rs:140-143`) thành `{ private: GateScoped<Gpu>, shared: Arc<SharedGpu>, adapter_name }`, đúng thứ tự trường này. Bộ vẽ cửa sổ (`gpu/surface.rs:19-36`) cũng vậy, surface nằm trong phần `GateScoped`.
3. Bỏ khóa `DEVICE_CREATION`/`lock_gpu` (`offscreen.rs:24-30`, dùng ở `new`, `render` và `Serialized::drop`, `:48-53`), thay bằng gate. Giữ cả hai sẽ thành khóa lồng (L9) và tạo thứ tự khóa thứ hai ngoài L1.
4. Test lib tự tạo device (`gpu/scope.rs:37-54`, `gpu/surface.rs:393-417`, nền `dd2c26a` như 1.1) chuyển sang `gpu/shared.rs` (luật `check_boundaries` 6.1 #9).

**Q3 — `Error::Surface` phải chẩn đoán được.** Giữ biến thể công khai `Error::Surface(String)` (`error.rs:38`), không thêm biến thể. Thông điệp bắt buộc gồm: lý do (`unsupported by existing device` / `ambiguous adapter key: second device not allowed` / `configure failed`), `DeviceId`, backend, `AdapterInfo.name`, loại khóa (xác định/mơ hồ). Ca "trùng khóa mơ hồ, cấm device thứ hai" còn đếm riêng trong `Diagnostics` (sau G0 PR-3). Test thuần 9.10.1 hàng 5 kiểm chuỗi lý do.

### 9.11 Sửa đổi vòng 5 — nhận xét chủ dự án về bản `decd570`

Chủ dự án xem bản `decd570` và yêu cầu hai thay đổi: chính sách khi huỷ device thất bại phải fail-safe (9.11.1), và G2 phải tách thành các gói nghiệm thu merge độc lập (9.11.2). Các yêu cầu được coi là đã chấp nhận; tiền đề của từng yêu cầu được đối chiếu lại với văn bản trước khi sửa. Không đổi quyết định 6.1. Điểm mới cần xác nhận: M-13 và các quyết định vòng 5 (6.2).

#### 9.11.1 Huỷ device thất bại: registry `Poisoned`, fail-safe [M-13: đánh đổi chính đã duyệt ở vòng 6, 9.12.1; (a), (b), (c) chờ xác nhận]

**Tiền đề (đã đối chiếu với `decd570`).** 9.10.7 P1-3 của bản đó coi lần huỷ thất bại (panic khi huỷ `GpuParts`, finalizer phát hiện) như đã huỷ xong: giảm `live_devices`, cho dọn mục, và assert "lần tạo kế tiếp không phải chờ". Tức là một device mới, kể cả cùng `AdapterKey`, có thể được tạo trong khi wgpu/driver có thể chưa trả device cũ — điều engine không quan sát được (giả định 26). Đó đúng là cấu hình nhiều device trên một adapter mà `SharedGpu` được lập ra để loại (1.5, I-1). Chính sách đó bị thay bằng chính sách dưới đây.

**Trạng thái.**
- `RegistryHealth` cấp tiến trình: `Healthy` | `Poisoned { reason, device_id, backend, adapter }`. `reason`: chuỗi cố định (`teardown panicked while dropping GpuParts`), cộng nội dung panic nếu G2.4 chọn bọc lần huỷ bằng `std::panic::catch_unwind` (API an toàn; chốt trong G2.4). `device_id`: `DeviceId` của device huỷ hỏng. `backend`, `adapter`: `AdapterInfo.backend` và `AdapterInfo.name` của device đó, lấy từ phần không phải GPU của `SharedGpu` (vẫn còn sau khi `parts` đã lấy ra).
- Lưu trong một static `OnceLock` riêng, tách khỏi khóa registry: đặt một lần, lần đầu thắng, **không bao giờ** về lại `Healthy` trong tiến trình (dính). Đọc không chặn. `Drop` vẫn không chạm registry (L3). `OnceLock` là khóa lá, không gọi wgpu bên trong (cùng tinh thần L8).
- Tên: chủ dự án gợi ý `GpuHealth::Poisoned`. `GpuHealth` đã là `pub(crate) struct` theo **device** trong `resource.rs` (4.3 tái dùng nó cho mất device), nên đề xuất tên `RegistryHealth` để không lẫn health của một device với health của cả registry. Đổi tên do chủ dự án quyết (M-13 (a)).
- Trạng thái mục (`TeardownState`, 9.10.6) thành `Pending | Done | Failed`.

**Ai đặt, khi nào.** Finalizer của LD-2 (9.10.3), dưới gate độc quyền, trong **cùng** vùng gate với cập nhật bộ đếm. Nhánh chọn theo cờ `completed` (đặt ngay sau khi `drop(self.parts.take())` trả về bình thường), không theo `std::thread::panicking()` (9.10.7 P1-3):
- Thành công: `live_devices -= 1`, `drop_completed_total += 1`, mục `Done`, `notify_all`.
- Thất bại: `RegistryHealth` ← `Poisoned {..}`, `teardown_failed_total += 1`, mục `Failed`, `live_devices` **không** giảm, `notify_all`, log một lần ở mức lỗi. Panic vẫn lan ra luồng thả `Arc` cuối như hiện nay (engine không nuốt panic); `Poisoned` là thứ mọi luồng và mọi lời gọi về sau nhìn thấy.

**`live_devices` và I-2 cho mục `Failed`.** `live_devices` = số mục chưa `Done` = mục sống + mục đang huỷ + mục `Failed` = `registered_total − drop_completed_total`. Mục `Failed` **vẫn được đếm như một device có thể còn sống** (cùng tinh thần "device đang huỷ dở vẫn được đếm", 9.10.3) cho tới hết tiến trình, và không bị dọn ở bước 1. Hệ quả: còn ≥1 device khác sống ⇒ `live_devices ≥ 2` ⇒ chế độ nhiều device (gate độc quyền, bảng 9.8), kể cả ở giai đoạn 2. "Cập nhật cùng bộ đếm" ở đây nghĩa là: finalizer làm **đúng một** chuyển trạng thái bộ đếm, trong cùng vùng gate với việc đặt `Poisoned`; ở nhánh thất bại chuyển đó là tăng `teardown_failed_total`, không phải giảm `live_devices`. Phương án khác (giảm `live_devices` và thêm bộ đếm `suspect_devices` cho chế độ gate) không chọn: phải sửa mọi chỗ quyết định chế độ bằng `live_devices ≥ 2` và thêm một đại lượng vào quyết định đó.

**Không chặn người chờ mãi.** Mục `Failed` không bao giờ thành `Done`, nhưng nhánh thất bại vẫn `notify_all`: luồng đang chờ cờ `teardown` (bước 3, 9.10.6) thức dậy, quay lại bước 0 (4.2), thấy `Poisoned` ⇒ lỗi ngay. Luồng đang chờ khóa registry hoặc vé gate kiểm lại ngay khi lấy được ⇒ nhả và lỗi ngay. Không luồng nào phải chờ tới deadline vì mục hỏng.

**`acquire` khi `Poisoned`.**
- `acquire` (nên mọi đường tạo bộ vẽ: `OffscreenRenderer::new`, bộ vẽ lười của headless, khởi tạo bộ vẽ cửa sổ) trả **ngay** `Error::Device`: không chờ, không dùng deadline, không tạo Instance, không `request_adapter`/`request_device`, không dùng lại device sống nào (kể cả device khỏe khác khóa). Kiểm ở bước 0, sau mỗi lần chờ, và ngay trước `request_device` dưới gate. Vì finalizer đặt `Poisoned` dưới gate, không device nào được tạo **sau** khi `Poisoned` đã đặt; device tạo trước đó theo quy tắc dưới đây.
- Thông điệp (biến thể công khai `Error::Device(String)` có sẵn, `error.rs`; không thêm biến thể): `GPU registry poisoned: teardown of DeviceId <n> (<backend>, <adapter>) failed: <reason>; no new GPU device can be created in this process; restart the process (no validated recovery mechanism exists)`. Bắt buộc có: lý do, `DeviceId`, backend, tên adapter, và câu "phải khởi động lại tiến trình hoặc cần một cơ chế phục hồi đã kiểm chứng". **Không** chỉ log rồi tiếp tục. Đếm nội bộ mỗi lần từ chối.
- `SharedGpu::create_surface` trên device đang giữ (resume, 9.6) không đi qua registry và không tạo device ⇒ thuộc quy tắc cho handle đang sống dưới đây.

**Handle đang sống trên device KHÁC (đề xuất, [chờ xác nhận M-13 (b)]).** `Arc<SharedGpu>` đã cấp trước đó cho device khác tiếp tục hoạt động bình thường (vẽ, submit, `poll`, `set_budget`, `create_surface` khi resume, huỷ khi thả), dưới gate độc quyền khi `live_devices ≥ 2`. Không có device mới, không phục hồi. Khi bộ vẽ cuối trên device đó được thả, device huỷ theo LD-2 như thường; cuối cùng `live_devices` = số mục `Failed`. Lý do: các device đó được tạo và kiểm trước sự cố; dừng chúng không làm giảm rủi ro của device hỏng mà chỉ mở rộng phần mất khả dụng. Phương án khác để chủ dự án chọn: (b2) sau `Poisoned`, mọi thao tác GPU trên mọi device trả `Error::Device`; (b3) abort tiến trình ngay khi huỷ thất bại.

**Không tự phục hồi trong G2.** Không có đường đưa `RegistryHealth` về `Healthy`, không tạo lại device sau `Poisoned`. Phục hồi (tạo lại device sau khi registry hỏng) nằm ngoài phạm vi cho tới khi có một cơ chế đã kiểm chứng — tức có bằng chứng wgpu/driver đã trả device cũ, hiện không quan sát được (giả định 26). Việc đó thuộc phần **tự phục hồi** của G9, mà kế hoạch phạm vi dự án đã tách khỏi phần **báo lỗi có kiểm soát** (Beta); `Poisoned` thuộc phần báo lỗi có kiểm soát.

**Quan sát.**
- Nội bộ (đề xuất, không đổi API công khai): `pub(crate) fn registry_health() -> RegistryHealth` (bản sao); bộ đếm `teardown_failed_total`, số lần `acquire` bị từ chối vì `Poisoned` và nội dung `RegistryHealth` lộ cho `tests/` qua module `#[doc(hidden)]` của build thử nghiệm (4.10), chỉ số nguyên, cờ và chuỗi.
- Công khai (**cần chủ dự án duyệt**, M-13 (c)): một trường đếm trong `Diagnostics` (đề xuất `gpu_teardown_failures: u64`, giá trị cấp tiến trình chép vào ảnh chụp của từng bộ vẽ), chỉ sau G0 PR-3 (`Diagnostics` `#[non_exhaustive]`; trước đó thêm trường là breaking). Lưu ý: sau `Poisoned` không tạo được bộ vẽ mới, nên trường này chỉ đọc được ở bộ vẽ đang sống trên device khác; tín hiệu chính cho ứng dụng là `Error::Device` ở lần tạo. Truy vấn health công khai (hàm tự do hay phương thức của `OffscreenRenderer`) **không** đề xuất trong G2.

**Vì sao lý do cũ không còn áp dụng.** Bản `decd570` không chọn "đánh dấu hỏng, vẫn chiếm chỗ" vì bước 3 chờ mọi mục đang huỷ, nên một mục hỏng vĩnh viễn sẽ làm mọi lần tạo device **chờ tới deadline** (treo chức năng toàn tiến trình). Lo ngại đó gắn với việc **chờ**. Ở đây mục `Failed` không phải mục "đang huỷ" để chờ: finalizer đánh thức người chờ, và `acquire` thấy `Poisoned` thì **lỗi ngay**, không chờ. Phần còn lại là mất khả năng tạo device tới khi khởi động lại — đánh đổi có chủ đích (R-12, M-13), đổi lấy việc không bao giờ tạo device mới khi device cũ có thể chưa được driver trả.

**Ngoài phạm vi vòng này (G2.4 chốt).** Panic khi huỷ bộ giữ `Creation` (LD-1, đường `Err` chưa unwind) hoặc phần riêng `GateScoped` của bộ vẽ cũng có thể để lại đối tượng wgpu dở; đề xuất cùng chính sách (`Poisoned`), còn chi tiết (đếm mục nào, `device_id` khi device chưa đăng ký) chốt trong G2.4. Panic khi đang unwind sẵn ⇒ abort, như trước.

**Kiểm — X-Q điểm chèn (P) "panic khi huỷ `GpuParts`"** (build thử nghiệm; lavapipe CI và WARP; thay assert cũ "giảm đúng một, lần tạo kế tiếp không phải chờ"):
1. `RegistryHealth` = `Poisoned` với đúng `DeviceId`, backend, tên adapter và lý do; log đúng một lần.
2. Bộ đếm: `live_devices` không đổi qua lần huỷ hỏng; `teardown_failed_total` tăng 1; `drop_completed_total` không đổi; I-2 (dạng 9.10.3) đúng dưới gate; mục ở `Failed` và vẫn còn sau một lần `prune` tường minh.
3. Gate không bị giữ sau khi panic lan ra (lấy thử được ngay); cờ L9 tắt.
4. Luồng đang chờ cờ `teardown` của mục đó (dùng hook trễ có sẵn của X-Q) trả `Error::Device` (poisoned) ngay sau khi finalizer chạy; ghi thời gian; tiêu chí: không chờ tới deadline (đề xuất trả về trong 1 s sau finalizer, ngưỡng chốt trong G2).
5. Lần `acquire` kế tiếp — cùng khóa, khóa khác, policy `Software`, có và không có device khỏe khác đang sống — trả ngay `Error::Device` có đủ các phần bắt buộc của thông điệp; bộ đếm của lớp bọc: 0 `Instance`, 0 `request_adapter`, 0 `request_device` mới; không dùng lại device sống.
6. Chẩn đoán: bộ đếm nội bộ `teardown_failed_total` = 1, số lần từ chối khớp số lần gọi ở bước 5; trường `Diagnostics` = 1 ở bộ vẽ còn sống (chỉ khi M-13 (c) được duyệt).
7. Chỉ khi M-13 (b) được duyệt: bộ vẽ R2 trên device khác D2, tạo **trước** sự cố, tiếp tục vẽ đúng pixel; nhật ký gate ghi chế độ độc quyền (`live_devices ≥ 2`); thả R2 ⇒ D2 huỷ thành công, `live_devices` giảm 1, cuối test `live_devices` = 1 (mục `Failed`).
- Lượt của X-H, X-N hay hàng khác có huỷ thất bại ngoài điểm chèn (P) là lượt **trượt** (tiêu chí "không còn device sống" của 9.10.5 giả định không có mục `Failed`).
- **Không kiểm chứng được:** đọc tĩnh và test này không cho biết wgpu có thật sự rò device sau panic hay không; hook chỉ giả lập panic ở lớp bọc của engine. Chính sách là bảo thủ và không dựa vào kết luận đó (giả định 26).

#### 9.11.2 Tách G2 thành gói nghiệm thu G2.1–G2.6

**Tiền đề (đã đối chiếu với `decd570`).** Kết luận G2 (4.10) đòi X-0…X-Q cùng đạt, và các hàng đó phủ cùng lúc: registry và so khớp adapter (4.2, 9.3, 9.10.1), gate và vòng đời device (4.5, 9.8, 9.10.3, 9.10.6, 9.10.7), surface và vòng đời surface (9.1, 9.6, 9.10.2), mất device (4.3, 9.2), ngân sách cấp device, `pending_release` và bảo trì tự hẹn lại (9.4, 9.5), capabilities (9.7). Không có ranh giới nào để nghiệm thu từng phần.

**Nguyên tắc.**
- ADR này vẫn là **một** văn bản thiết kế cho **một** quyết định (B, A dự phòng; 6.1). Gói nghiệm thu chỉ chia việc **triển khai và nghiệm thu**; không gói nào đổi thiết kế của gói khác, và không gói nào cần làm trong cùng một PR với gói khác. Không có gì phải cài đặt trong một PR duy nhất.
- Mỗi gói: phạm vi riêng, phụ thuộc rõ, tiêu chí nghiệm thu lấy từ các hàng X-* sẵn có (không thêm hàng mới), điều kiện merge riêng, và phần **ngoài phạm vi** ghi rõ.
- Một gói đạt **không** có nghĩa G2 đạt. Kết luận G2 (4.10) chỉ có sau G2.6, khi mọi gói đã đạt.
- Giai đoạn 2 (gỡ khóa render) vẫn chỉ ở nhánh prototype cho tới kết luận G2 (4.10, 6.1 #3), bất kể gói nào đã merge.

| WP | Phạm vi | Phụ thuộc | Nghiệm thu (X-*) | Cần GPU / console? | PR riêng? |
|---|---|---|---|---|---|
| **G2.1** Device Registry / Adapter Matching | `AdapterKey`, phân loại định danh xác định/mơ hồ, bộ so khớp thuần (4.2 bước 2, 3, 3a, 3b), chứng minh tương thích, I-1 (9.10.1), `DeviceDescriptorKey`, `policy_hint`, hồ sơ device theo adapter (9.3), G7 tối thiểu `DeviceCapabilities` (9.7), thông điệp lỗi bắt buộc của 3b (9.10.7 Q3). M-2, M-6, M-10 | không (đầu chuỗi; M-6: G7 tối thiểu có trước các gói sau) | X-K, X-O. Khi merge: X-K (a) và bảng 9.10.1, phần test thuần của X-O. Phần chạy thật — X-K (b), (c), X-O phần offscreen — cần G2.2; X-K (d) có cửa sổ và X-O phần cửa sổ cần G2.3 | merge: không GPU. X-K (b): phần cứng (RTX + WARP); X-K (d): máy nhiều GPU khi có; console: X-O phần cửa sổ, X-K (d) có cửa sổ | có. Không đổi hành vi (mã `pub(crate)` chưa nối vào bộ vẽ); mã chưa được dùng ngoài test phải xử lý `dead_code` tường minh để qua clippy `-D warnings` |
| **G2.2** GPU Gate / Lifecycle | `GpuGate` tự cài (vé FIFO, chế độ một/nhiều device; chỉ giai đoạn 1), L1–L7, L9, L10; registry tự cài có deadline (9.10.7 P1-1); `acquire`/`Acquired` (P1-2; `surface` luôn `None` tới G2.3); `TeardownState`, `TeardownFinalizer`, `live_devices` LD-1…LD-4, I-2; `GateScoped`, danh sách thả hoãn; tách `GpuCore`, `OffscreenRenderer` lên `SharedGpu`, bỏ `DEVICE_CREATION`/`lock_gpu`/`Serialized` (9.10.7 Q2 bước 1–3); test lib tự tạo device chuyển vào `gpu/shared.rs` (Q2 bước 4); build thử nghiệm (feature Cargo, hook, bộ đếm, 4.10). Nhánh thất bại của finalizer ở mức tối thiểu: đặt `Poisoned` và bước 0 trả `Error::Device` — G2.2 **không** được mang chính sách cũ. M-7, M-12 | G2.1 | X-H; X-Q trừ điểm (P). Các điểm chèn liên quan surface của X-Q chạy khi G2.3 vào | GPU: có (lavapipe CI, WARP); console: không | có |
| **G2.3** Surface Integration | `SurfaceSource` do `platform` cài, surface dò S1–S5 (9.1), `Acquired.surface`, `SharedGpu::create_surface`, SV-1…SV-6 (9.10.2), trường hợp 3 (device dự phòng cửa sổ), bộ vẽ cửa sổ lên `SharedGpu` (surface trong `GateScoped`, thứ tự trường), máy trạng thái Surface/Device phần desktop (9.6), luật `check_boundaries` "Instance/Device chỉ tạo trong `gpu/shared.rs`" áp đủ (6.1 #9; trước G2.3, đường cửa sổ là ngoại lệ tạm có ghi chú) và `create_surface` chỉ trong `gpu/shared.rs` (SV-1). M-1, M-11 | G2.2. Với G2.4: không phụ thuộc cứng, nhưng mỗi device chỉ một nơi gắn callback (1.4): G2.3 vào trước thì cửa sổ giữ `attach_health` trên device chung và G2.4 chuyển nó vào `SharedGpu`; G2.4 vào trước thì G2.3 bỏ `attach_health` | X-C, X-P (trừ X-P (c) Android, không thuộc G2) | GPU: có; console: **có** (X-C mọi biến thể, X-P (a2), (b) minimize/restore) | có |
| **G2.4** Device Health | Mất device tập trung ở `SharedGpu` (4.3: gắn callback một lần, offscreen kiểm `health`, registry bỏ qua device đã mất, trường hợp 4), thời điểm báo mất (9.2), luật `check_boundaries` cho callback (M-5); `RegistryHealth`/`Poisoned` đầy đủ (9.11.1: thông điệp, quan sát nội bộ, trường `Diagnostics` nếu được duyệt, chốt xử lý panic của `Creation`/`GateScoped`). M-5, M-13 | G2.2 | X-E, X-J; X-Q điểm (P) | GPU: có (phần mềm, phần cứng, CI lavapipe); console: không | có |
| **G2.5** Resource Accounting | `pending_release` và H1–H5 (9.4) cho tài nguyên engine đang có (viewport pool, atlas, đích/đọc về; phần handle G3 thuộc ADR 0013); sổ `DeviceLedger`, B-1/B-2, L8, trần mặc định, điểm cập nhật trần, hạ trần (9.5); bảo trì `maintenance_deadline` tự hẹn lại và tiếp quản khoản chờ 9.5 (a)–(e), gồm xoá sổ khi mất device; `set_budget` lệnh hoãn (5.3, M-8; test của M-8 là test G3 trong ADR 0013). M-4 bị bác ⇒ gói chỉ còn `held_bytes` chỉ đo và M-3. M-3, M-4, M-8, M-9 | G2.2; G2.4 (9.5 (e) đọc `health`); G2.3 (hạn bảo trì của bộ vẽ cửa sổ, đặt chỗ khi `configure`) | X-L | GPU: có (lavapipe, WARP, RTX); console: bảng 4.10 ghi "không", nhưng các ca X-L (iv) mô tả bộ vẽ cửa sổ (đứng yên, treo, thả), mà quy ước cột đòi console cho mọi lượt có cửa sổ thật — có vẻ mâu thuẫn từ trước, trừ khi các ca đó chạy bằng đường nội bộ không cần cửa sổ thật; chủ dự án xác nhận | có |
| **G2.6** Concurrency Acceptance | Các hàng đồng thời và phần cứng; đo giai đoạn 1 trên `main`/nhánh tích hợp, giai đoạn 2 trên nhánh prototype; quyết định kỹ thuật gỡ khóa render (6.1 #3, 9.10.4); assert I-1, I-2, L9 dưới tải; báo cáo theo "Lưu ý bắt buộc" (4.10) | G2.1–G2.5 (biến thể cửa sổ của X-B, X-F, X-M cần G2.3) | X-A, X-B (hai giai đoạn), X-D, X-F, X-G, X-I, X-M, X-N | GPU: phần cứng Windows + lavapipe CI; console: **có** (X-A, X-B, X-G, X-I, X-N giai đoạn 2 trên Windows phần cứng; X-B, X-F, X-M biến thể cửa sổ); X-D không cần console | có: harness/test giai đoạn 1 một PR; mã giai đoạn 2 một PR vào nhánh prototype, vào `main` chỉ sau kết luận G2 |

**Ngoài phạm vi từng gói.**
- G2.1: không tạo device thật, không nối vào bộ vẽ, không gate; không đổi hồ sơ engine (9.3).
- G2.2: không surface (đường cửa sổ giữ nguyên tới G2.3), không gắn callback mất device (G2.4), không sổ ngân sách hay `pending_release` (G2.5), không giai đoạn 2.
- G2.3: không Android/iOS (X-P (c)); không thêm nhiều cửa sổ vào `platform` (SV-5 chỉ là quy tắc cho sau này); không đổi bộ so khớp của G2.1.
- G2.4: không tự phục hồi (G9); không truy vấn health công khai; trường `Diagnostics` công khai chỉ khi M-13 (c) được duyệt và sau G0 PR-3.
- G2.5: không handle G3/Texture API, không eviction (G10); M-4 bị bác ⇒ không có sổ cưỡng chế.
- G2.6: không thêm tính năng; mã giai đoạn 2 không vào `main` trước kết luận G2.

**Ánh xạ từng hàng X-* (mỗi hàng đúng một gói hoặc "xuyên suốt"; kiểm bằng grep bảng 4.10).**

| Hàng | Gói | Ghi chú |
|---|---|---|
| X-0 | xuyên suốt | điều kiện merge của **mọi** PR (fmt, clippy, test, `check_boundaries`); phần test thuần của bộ so khớp do G2.1 viết; luật Instance/Device áp đủ từ G2.3 |
| X-A | G2.6 | |
| X-B | G2.6 | hai giai đoạn |
| X-C | G2.3 | |
| X-D | G2.6 | |
| X-E | G2.4 | |
| X-F | G2.6 | phần cửa sổ cần G2.3 |
| X-G | G2.6 | |
| X-H | G2.2 | |
| X-I | G2.6 | |
| X-J | G2.4 | |
| X-K | G2.1 | (b), (c), (d) chạy thật sau G2.2/G2.3 |
| X-L | G2.5 | |
| X-M | G2.6 | phần lỗi scope chặn kết luận; phần trễ chỉ ghi số |
| X-N | G2.6 | |
| X-O | G2.1 | phần thật sau G2.2, phần cửa sổ sau G2.3 |
| X-P | G2.3 | (c) Android không thuộc G2 |
| X-Q | G2.2 | **riêng điểm chèn (P)** "panic khi huỷ `GpuParts`" thuộc G2.4 (9.11.1) |

**Ánh xạ từng điểm M-\* (mỗi điểm đúng một gói).** M-1 → G2.3; M-2 → G2.1; M-3 → G2.5; M-4 → G2.5; M-5 → G2.4; M-6 → G2.1; M-7 → G2.2; M-8 → G2.5; M-9 → G2.5; M-10 → G2.1; M-11 → G2.3; M-12 → G2.2; M-13 → G2.4. Không điểm M nào xuyên suốt. Các quyết định vòng 4 không đánh số (6.2): khóa mơ hồ + cửa sổ GPU khác (R-10) → G2.3 (trường hợp 3; bộ so khớp ở G2.1 không đổi); X-B giai đoạn 2 trượt → G2.6; X-K (b) trượt → G2.1; X-L phần sổ device trượt → G2.5; chấp nhận 6.3 (i)–(vi) → xuyên suốt.

**Thành phần thiết kế → gói.** I-1 → G2.1 (assert dưới tải ở X-N, G2.6). L1–L7, L9, L10, LD-1…LD-4, I-2, P1-1, P1-2, Q2 → G2.2. S1–S5, SV-1…SV-6, 9.6 phần desktop → G2.3. 4.3, 9.2, 9.11.1 → G2.4. H1–H5, B-1/B-2, L8, 9.5 (a)–(e) → G2.5. Bảng 9.8 giai đoạn 2, 9.10.4 → G2.6.

**Mất device và bảo trì nằm ở đâu.** Mất device (callback, `health`, báo lỗi nhất quán, registry bỏ qua device đã mất) thuộc **G2.4**, vì đó là tình trạng của device và là phần "báo lỗi có kiểm soát" của G9. Hạn bảo trì `maintenance_deadline` (9.5 (b)) thuộc **G2.5**: nó tồn tại chỉ để thu hồi `pending_release`, không có M-3/M-4 thì không có gì để hẹn. Giao của hai phần — xoá sổ khoản chờ của device đã mất (9.5 (e)) — là mã của G2.5, đọc tín hiệu `health` do G2.4 cung cấp.

**Thứ tự khuyến nghị:** G2.1 → G2.2 → G2.4 → G2.3 → G2.5 → G2.6. G2.4 đặt trước G2.3 vì không cần console và để G2.3 bỏ hẳn `attach_health` thay vì chuyển hai lần. Gói **cần máy console** của chủ dự án: G2.3 (toàn bộ nghiệm thu), G2.6 (các lượt giai đoạn 2 trên Windows phần cứng và mọi biến thể cửa sổ), và phần cửa sổ của G2.1 (X-O, X-K (d)); có thể cả G2.5 (X-L (iv), chờ chủ dự án xác nhận ở trên). G2.2 và G2.4 không cần console. Văn bản này **không** khẳng định gói nào sẽ đạt.

**Trạng thái giữa các gói (để chủ dự án quyết nơi merge).**
- Sau G2.2 và trước G2.3, đường cửa sổ vẫn tự tạo device như `main` hiện nay (không khóa, không đăng ký). So với `main` không lùi, nhưng device đó không nằm trong `live_devices` nên bảo vệ của trường hợp 2 chưa đủ cho tiến trình có cửa sổ + offscreen. Bảo vệ đủ chỉ có từ G2.3.
- G2 có thể kết thúc bằng phương án A (4.10). Vì vậy đề xuất: G2.1 có thể vào `main` (không đổi hành vi); G2.2–G2.5 mỗi gói một PR vào một **nhánh tích hợp G2** tạo từ `main`, nghiệm thu theo bảng trên, và `main` nhận G2 sau kết luận G2. Phương án khác: merge từng gói vào `main` ở giai đoạn 1. Chủ dự án chọn (6.2).
- 6.2 đặt điều kiện "G2 không bắt đầu khi chưa có môi trường console". Với cách chia này, G2.1, G2.2, G2.4 không cần console; đề xuất cho phép bắt đầu ba gói đó trước khi có console. Đây là nới một điều kiện đã ghi, chủ dự án quyết (6.2).

**Ngoài phạm vi của mọi gói G2:** Android lifecycle (X-P (c), prototype sau G2); tự phục hồi device (G9 phần tự phục hồi, 9.11.1); Texture API, handle G3 và test G3 của M-8 (ADR 0013); eviction (G10); `GpuContext` công khai (phương án C); ngân sách cấp device như ADR sau nếu M-4 bị bác.

#### 9.11.3 Bảng chỗ sửa vòng 5

| Chỗ sửa | Trước (`decd570`) | Sau |
|---|---|---|
| 9.10.7 P1-3, 9.10.3 LD-2/I-2, 9.10.5, 9.10.6, 4.1, 4.2 (`GpuGate`, trường hợp 2), 4.5 L10 (c) | huỷ `GpuParts` panic ⇒ coi như huỷ xong, giảm `live_devices`, dọn mục; nhánh chọn theo `std::thread::panicking()` | finalizer hai nhánh theo cờ `completed`; thất bại ⇒ mục `Failed` (vẫn đếm, không dọn), `teardown_failed_total` tăng, `RegistryHealth` `Poisoned` dính (9.11.1) |
| 4.2 thuật toán, 9.10.6, 9.10.7 P1-1 | vòng chờ quay lại bước 1; deadline áp cho mọi lời gọi | thêm bước 0: `Poisoned` ⇒ `Error::Device` ngay, không chờ; kiểm lại sau mỗi lần chờ và trước `request_device` |
| 4.8, 4.9 | — | giả định 26 (không quan sát được wgpu có rò sau panic); R-12 (mất khả năng tạo device tới khi khởi động lại) |
| 4.10 X-Q | điểm chèn panic khi huỷ `GpuParts` chỉ ở 9.10.7, assert "lần tạo kế tiếp không phải chờ" | điểm chèn (P) trong bảng; tiêu chí 1–7 ở 9.11.1; I-2 "chưa hoàn tất thành công" |
| 6.2, 6.3 | M-1…M-12; hệ quả công khai (i)–(v) | thêm M-13 (đánh đổi fail-safe, (a) tên, (b) handle trên device khác, (c) quan sát); 6.3 (vi) |
| 9.9, mở đầu mục 9, Lịch sử, Chưa kiểm chứng | ghi chính sách cũ là một phần của vòng 4 | ghi chính sách cũ đã thay ở vòng 5 |
| 9.11.2 (mới) | G2 là một khối, đạt khi X-0…X-Q cùng đạt | sáu gói G2.1–G2.6: phạm vi, phụ thuộc, nghiệm thu, nhu cầu GPU/console, PR riêng; ánh xạ mọi hàng X-* và mọi điểm M-* tới đúng một gói (hoặc xuyên suốt); thứ tự khuyến nghị; trạng thái giữa các gói; ngoài phạm vi |
| Phạm vi đầu văn bản, 4.10 (mở đầu, kết luận G2) | kết luận và đường đi khi trượt chỉ theo hàng X-* | thêm gói của từng hàng; một gói đạt không có nghĩa G2 đạt |
| 6.2 | điểm M không gắn gói; ngân sách CI một tổng | mỗi điểm M ghi gói; ngân sách CI chia theo gói; thêm quyết định vòng 5 (nơi merge, bắt đầu gói không cần console, console cho X-L (iv)) |

### 9.12 Sửa đổi vòng 6 — chủ dự án: ưu tiên độ ổn định, sửa các lỗi đã biết

Chủ dự án (2026-12-12): độ ổn định được ưu tiên hơn khả dụng; sửa các lỗi đã biết. Gói G2.x nhắc dưới đây là gói nghiệm thu của 9.11.2. Mọi kết luận của vòng này đến từ **đọc văn bản** ADR (và các trích dẫn mã đã có); không biên dịch, không chạy.

#### 9.12.1 M-13: đánh đổi chính đã duyệt

- **Đã duyệt** (chủ dự án, 2026-12-12, "ưu tiên độ ổn định"): sau một lần huỷ device thất bại, không tạo device mới tới khi khởi động lại tiến trình; `acquire` lỗi ngay (registry `Poisoned` dính, 9.11.1; hành vi công khai 6.3 (vi); rủi ro R-12). Ghi ở 6.1 #17.
- **Chưa duyệt, vẫn là đề xuất** (6.2): M-13 (a) tên `RegistryHealth`; M-13 (b) bộ vẽ đang sống trên device khác tiếp tục chạy (phương án khác (b2), (b3) ở 9.11.1); M-13 (c) trường `Diagnostics` công khai. Trạng thái các điểm M-1…M-12 không đổi.

#### 9.12.6 Bảng chỗ sửa vòng 6

| Chỗ sửa | Trước | Sau |
|---|---|---|
| Phạm vi đầu văn bản, mở đầu mục 9, 4.9 R-12, 6.1 #17, 6.2 (M-13, quyết định vòng 5), tiêu đề 9.11.1, 9.9, Lịch sử | M-13 chờ xác nhận toàn bộ | đánh đổi chính đã duyệt 2026-12-12; (a), (b), (c) vẫn chờ (9.12.1) |

---

## Chưa kiểm chứng / giả định

- Tài liệu này được soạn bằng đọc mã và tài liệu; không chạy `cargo`, GPU hay spike để viết nó. Mọi số đo trích từ tài liệu trong repo hoặc từ nhánh, chưa đối chiếu log gốc.
- Hành vi wgpu (`Device::is_surface_supported`, `Limits::check_limits`, `AdapterInfo`, `Device::destroy` panic khi còn `BufferView`, callback một ô, error scope thread-local) đọc từ mã wgpu 31.0.1, chưa thử.
- Số đếm literal (mục 7.2) bằng `git grep` mẫu một dòng: có thể sót trường hợp tên và `{` khác dòng hoặc dựng qua macro (đã đọc ngữ cảnh từng chỗ; không thấy macro).
- Kết luận "khả thi đồng bộ" cho `Context` (5.3) dựa trên đọc quan hệ mượn trường và luật lớp; chưa biên dịch thử thiết kế trait.
- `GpuGate` (khóa tự cài Mutex + Condvar, hàng vé FIFO, 9.8) và luật L1–L10 là đề xuất thiết kế, chưa có prototype; các ngưỡng mềm X-F/X-H/X-M/X-N là đề xuất (giả định 8, 11).
- Giả định 1–12 ở mục 4.8.
- Số dòng `file:dòng` của macon-ui, nhánh `chore/bump-engine-main` và `shared-device.md` (trên nhánh `origin/e4-5-shared-device-research`) không kiểm lại được trong cây làm việc này.
- Ước tính ngân sách CI (~150 lượt) là cộng số lượt trong bảng, chưa tính thời gian mỗi lượt; X-O, X-P (mục 9) chưa được cộng.
- Mục 9 được soạn bằng đọc mã và tài liệu, không chạy `cargo`/GPU; cơ chế `SurfaceSource`, sổ đặt chỗ ngân sách device, máy trạng thái Surface/Device và hồ sơ device là thiết kế chưa biên dịch thử. Giả định 13–22 (4.8).
- Vòng 2: các khẳng định về wgpu (ngữ nghĩa `PollType`, `submit` trả `Option`, `on_submitted_work_done` cần submit/poll kế tiếp, `describe_format_features`, `destroy` trước submit, tạo/thả surface ở DX12/Vulkan/GLES) đọc từ mã nguồn 31.0.1, **chưa chạy**; hành vi driver thật chưa kiểm. Giao thức gate theo lát, sổ ngân sách khóa lá và đường bảo trì là thiết kế chưa có prototype.
- Vòng 3: timeout acquire 1000 ms và lời gọi `Present` trực tiếp của DX12 đọc từ mã wgpu-core/wgpu-hal 31.0.1, **chưa chạy**; việc backend tôn trọng timeout và thời gian chặn thật của present chưa kiểm (giả định 21). Hạn bảo trì tự hẹn lại, khoản chờ mồ côi, xoá sổ khi mất device, hàng vé FIFO của gate và luật L9 là thiết kế chưa biên dịch thử; chu kỳ bảo trì (16 ms → 250 ms) và T_GPU là đề xuất chưa đo. Hành vi `poll`/callback trên device đã mất chưa kiểm (giả định 22).
- Vòng 4: cách DX12/Vulkan/GLES/Metal điền `device_pci_bus_id` và việc `Adapter`/`Instance` không so được bằng nhau đọc từ mã wgpu/wgpu-hal/wgpu-types 31.0.1, **chưa chạy**; chưa có máy hai GPU cùng model (giả định 23). `AdapterKey`, bộ so khớp, `SurfaceSource`/`Acquired`/`SharedGpu::create_surface`, `GateScoped`, thứ tự huỷ trường, danh sách thả hoãn, bất biến I-1/I-2 và hook chèn lỗi X-Q là thiết kế chưa biên dịch thử. Hành vi wgpu-core khi thả handle `Device` cuối (chờ GPU rỗi hay hoãn trả bộ nhớ) chưa kiểm (giả định 24). Vòng đời surface trên iOS chưa kiểm. Bộ đếm chồng lấn của X-B chưa có cài đặt; khả năng quan sát được `max_overlap ≥ 2` với cảnh thử nghiệm chưa biết. Sau QC: cơ chế `TeardownState` (mục đang huỷ chiếm chỗ, chờ trước khi tạo) chưa biên dịch thử và khe tranh chấp chưa được tái hiện bằng chạy; nhận định pool viewport thả ngay ở cuối khung là đọc mã tại `8fe08b1`, chưa chạy. Sau phản biện vòng 4: deadline `T_acquire` = 10 s là đề xuất chưa đo; registry/gate tự cài có hạn và rút vé, `Acquired` mới, `TeardownFinalizer`, dấu vết lời gọi của X-B là thiết kế chưa biên dịch thử; hành vi wgpu khi một trường của `GpuParts` panic lúc huỷ chưa kiểm.
- Vòng 5: trạng thái `RegistryHealth`/`Poisoned`, finalizer hai nhánh theo cờ `completed`, mục `Failed` và tiêu chí X-Q (P) là thiết kế chưa biên dịch thử, chưa chạy. Việc wgpu/driver có còn giữ device sau một panic lúc huỷ hay không không quan sát được (giả định 26); chính sách được chọn là bảo thủ, không phải kết luận rằng wgpu rò. Cách chia gói G2.1–G2.6 (9.11.2) là kế hoạch triển khai chưa thử: phụ thuộc giữa gói suy từ đọc văn bản thiết kế, chưa có mã; khả năng merge độc lập của từng gói (vd xử lý `dead_code` của G2.1, ngoại lệ `check_boundaries` tạm của đường cửa sổ trước G2.3) chưa kiểm bằng biên dịch.

## Lịch sử
- 2026-12-12: chủ dự án chọn phương án B (A dự phòng), chấp nhận có điều kiện; các điều kiện của chủ dự án đã được áp dụng vào văn bản này. G2 chưa bắt đầu.
- 2026-12-12 (sửa đổi, mục 9): bổ sung sau tham vấn kỹ thuật — cơ chế surface dò qua `platform`, tiêu chí báo mất device thống nhất X-E/X-J, giải xung đột X-K/X-N, tách bốn khái niệm giải phóng tài nguyên, đề xuất ngân sách cưỡng chế cấp device, máy trạng thái Surface/Device, G7 tối thiểu trước G2, quy tắc submit nhiều luồng và chờ GPU. Quyết định 6.1 không đổi; điểm mới chờ xác nhận (6.2, M-1…M-7).
- 2026-12-12 (sửa đổi vòng 2, mục 9): giải mâu thuẫn L7 với chế độ nhiều device (bảng giao thức gate, chờ GPU theo chỉ số riêng và theo lát); G7 dùng khả năng định dạng được phép trên device; viết lại hợp đồng ngân sách device (trần là chính sách quota, điểm cập nhật trần, hoàn trả chỗ, hạ trần, bảo trì khi idle/suspend); quy tắc vô hiệu handle H1–H5; thu hẹp kết luận surface dò và hoàn thiện resume; sửa X-L, X-N, X-O, X-P. Quyết định 6.1 không đổi.
- 2026-12-12 (sửa đổi vòng 3, mục 9): bảo trì `pending_release` tự hẹn lại và tiếp quản khoản chờ (thả bộ vẽ, treo hết hạn, mất device); bỏ cận "một vsync", thêm hàng vé FIFO và luật L9 không lấy gate lồng nhau, sửa cột huỷ device khớp L3; chốt `set_budget` là lệnh hoãn; G7 kiểm feature bắt buộc của định dạng và dùng khả năng adapter đã hiệu chỉnh ở nhánh downlevel; H4 cố định "bỏ + đếm"; X-L (iv) đạt theo tiến độ, thời gian chỉ ghi số. Thêm M-8, M-9. Quyết định 6.1 không đổi.
- 2026-12-12 (sửa đổi vòng 4, mục 9.10, theo nhận xét chủ dự án): `AdapterKey` là lớp tương đương, định danh xác định/mơ hồ, dùng lại cần chứng minh tương thích, bất biến I-1 theo khóa; chữ ký surface cuối, surface của Instance bị bỏ không dùng lại, nhiều cửa sổ, Android/iOS; `live_devices` tăng khi đăng ký xong, giảm khi huỷ xong, luật L10 và bất biến I-2; X-B đo chồng lấn thật trên một device phần cứng ở cả hai giai đoạn, gỡ khóa dựa trên X-B; tách "không còn device sống" với "không còn entry"; thêm X-Q, R-10, R-11, giả định 23–25, M-10…M-12. Sau QC độc lập (9.10.6): mục đang huỷ chiếm chỗ tới khi `Drop` xong; 6.3 đủ hệ quả công khai; bất biến sổ B-1/B-2; build thử nghiệm là feature Cargo; kết luận G2 cho mọi hàng; sửa nền số dòng H4/5.3, gate tự cài, thẻ M-9/M-11. Sau phản biện vòng 4 (9.10.7): deadline chung cho `acquire`, `Acquired` surface trước `Arc`, `TeardownFinalizer` (chính sách khi huỷ thất bại của vòng này đã thay ở vòng 5), X-B giới hạn ở chồng phạm vi gate + tiến độ, X-Q/X-N/X-I sửa tiêu chí, việc G2 tách `Serialized`/`GpuCore`, thông điệp `Error::Surface` bắt buộc. Quyết định 6.1 và G0 không đổi.
- 2026-12-12 (sửa đổi vòng 5, mục 9.11, theo nhận xét chủ dự án về bản `decd570`): huỷ device thất bại không còn được coi như đã huỷ — registry sang `Poisoned` dính, mục `Failed` vẫn được đếm trong `live_devices`, `acquire` lỗi ngay bằng `Error::Device` có lý do/`DeviceId`/backend/adapter, không tạo device mới, không tự phục hồi trong G2 (thuộc phần tự phục hồi của G9); finalizer chọn nhánh theo cờ `completed`; thêm bước 0 của thuật toán tra/tạo, giả định 26, R-12, 6.3 (vi), M-13; X-Q thêm điểm chèn (P). G2 tách thành sáu gói nghiệm thu G2.1–G2.6 (registry/so khớp adapter; gate/vòng đời; surface; health; kế toán tài nguyên; nghiệm thu đồng thời), mỗi gói một PR với phụ thuộc, tiêu chí X-* và phần ngoài phạm vi riêng; mọi hàng X-* và điểm M-* gắn đúng một gói; thứ tự khuyến nghị và gói cần console; ADR vẫn là một quyết định. Quyết định 6.1 và G0 không đổi.
- 2026-12-12 (sửa đổi vòng 6, mục 9.12, chủ dự án: ưu tiên độ ổn định, sửa các lỗi đã biết): chủ dự án duyệt đánh đổi chính của M-13 (không tạo device mới sau một lần huỷ thất bại tới khi khởi động lại tiến trình; 6.1 #17); M-13 (a), (b), (c) vẫn chờ.
