# P2.5 / P2.6 — GPU đồng thời, buffer instance, khởi động, VRAM (đo 2026-12-10)

Máy: Ryzen 7 5700X, 64 GB, RTX 5060, Windows 11 **phiên Remote Desktop**, `wgpu 31.0.1` (và `30.0.2` ở một thí nghiệm). KHÔNG phải máy tham chiếu; có tải nền từ các session khác. Mọi số là một máy, một driver.

## P2.5 — Nguyên nhân gốc treo/SIGSEGV khi tạo nhiều device

Công cụ: `spikes/gpu-stress` (wgpu thuần + pollster, **không có mã engine**, ngoài workspace). Mỗi luồng lặp 3 vòng: (tạo theo mode) → clear texture 64x64 → copy → đọc lại → huỷ. 17 luồng. "Treo" = quá 25 s (chương trình tự `abort`). "crash" = thoát bất thường (mã 139) không có HANG. Backend chọn bằng `WGPU_BACKEND`; "default" = không đặt, instance liệt kê mọi backend (Vulkan + DX12 + GL).
```
cd spikes/gpu-stress && cargo build --release
./run.sh <số lần> 25 <tên> <backend|-> --mode own|shared-instance|shared-device --threads 17 [--software]
./matrix.sh 6 ; ./matrix2.sh 15      # BIN=<binary> nếu muốn chọn binary
```

| Mode | Backend | wgpu | Số lần | OK | Treo | Crash |
|---|---|---|---|---|---|---|
| own (mỗi luồng Instance+Adapter+Device riêng) | default | 31 | 6 + 15 | 15 | **6** | 0 |
| own | vulkan | 31 | 6 + 15 | 21 | 0 | 0 |
| own | dx12 | 31 | 6 + 15 | 21 | 0 | 0 |
| own | dx12 WARP | 31 | 6 | 6 | 0 | 0 |
| own | default | **30** | 15 | 5 | **10** | 0 |
| shared-instance (1 Instance, mỗi luồng Adapter+Device) | default | 31 | 6 + 15 | 16 | 1 | **4** |
| shared-instance | vulkan | 31 | 6 + 15 | 17 | 0 | **4** |
| shared-instance | dx12 | 31 | 6 | 6 | 0 | 0 |
| shared-instance | dx12 WARP | 31 | 6 | 6 | 0 | 0 |
| shared-instance | default | 30 | 15 | 12 | 3 | 0 |
| **shared-device** (1 Device, N luồng vẽ) | default | 31 | 6 + 15 | **21** | 0 | 0 |
| shared-device | vulkan / dx12 / dx12 WARP | 31 | 6 mỗi cấu hình | 18 | 0 | 0 |

Kết luận có bằng chứng:
1. **Tái hiện được chỉ với wgpu thuần** (treo ở `own`, SIGSEGV/139 ở `shared-instance`): lỗi **không nằm trong mã engine**; nằm ở wgpu hoặc driver. Cấp nào trong hai thì chưa phân biệt được (không có stack luồng quay/dump).
2. Giả thuyết (a) "mỗi thread tạo Instance riêng gây treo": **sai một nửa**. Dùng chung Instance không hết lỗi mà đổi dạng (treo → crash 4/21 kể cả với `vulkan`). Chỉ **dùng chung một Device** cho 0 lỗi trên 39 lần.
3. Giả thuyết (b) backend: treo chỉ thấy khi instance bật **mọi** backend (default, 6/21; wgpu 30: 10/15). Ép một backend (vulkan hoặc dx12) với instance riêng: 0/21 mỗi loại. Nhưng `shared-instance + vulkan` vẫn crash 4/21 nên ép backend không phải cách chữa chung.
4. Giả thuyết (c) wgpu 30 không tốt hơn, treo nhiều hơn (10/15 so với 4/15 ở bản 31). Không có bản wgpu mới hơn 31.0.1 trên crates.io tại thời điểm đo.
5. Mẫu nhỏ (6–15 lần mỗi ô); tỉ lệ có sai số lớn.

### Ảnh hưởng của khoá toàn cục trên `OffscreenRenderer` (đã có trong thư viện)
`examples/offscreen_threads.rs`: N luồng, mỗi luồng một `OffscreenRenderer` + `TextSystem`, vẽ cùng cảnh 60 khung (WARP 20 khung). Mọi ảnh so từng pixel với ảnh tham chiếu.
```
cargo run --release --example offscreen_threads -- [--software] [--frames 60]
```
| Adapter | Luồng | Tổng khung/s | So với 1 luồng | Ảnh khác tham chiếu | Tạo renderer chậm nhất |
|---|---|---|---|---|---|
| RTX 5060 | 1 / 2 / 4 / 8 | 72 / 92 / 91 / 82 | 1.00 / 1.27 / 1.25 / 1.13x | 0 / 0 / 0 / 0 | 391 / 693 / 1359 / 3360 ms |
| WARP | 1 / 2 / 4 / 8 | 16 / 16 / 16 / 16 | 1.00 / 1.04 / 1.04 / 1.02x | 0 | 353 / 627 / 1369 / 2796 ms |
- Khoá làm **không có tăng tốc song song**: thông lượng đi ngang ~1.1–1.3x với 2–8 luồng, và thời gian tạo renderer xếp hàng tuyến tính theo số luồng (3.4 s cho 8). Khung/s ở 1 luồng bị kéo xuống vì tổng thời gian có gồm tạo renderer (~0.4 s).
- Không có so sánh "không khoá" trên cùng đường engine (bỏ khoá = trở lại treo/SIGSEGV, không đo an toàn); `shared-device` ở trên cho thấy một device dùng chung từ nhiều luồng không lỗi.
- Tính đúng đắn: **nhiều renderer đồng thời: 0/900 ảnh lệch** (RTX) và 0/300 (WARP).

### Shared device — chỉ phác thảo (chưa triển khai)
- Một `Gpu` (Instance+Adapter+Device+Queue) tạo một lần, giữ trong `Arc`; `OffscreenRenderer`/`Renderer` mượn thay vì tạo. `Device`/`Queue` của wgpu là `Send + Sync`; thí nghiệm `shared-device` (17 luồng, 39 lần) không lỗi.
- Chi phí: đổi `Gpu::new` thành nhận `Arc<SharedGpu>` (API công khai `OffscreenRenderer::new` đổi), pipeline/atlas glyph/pool viewport hiện nằm trong `Gpu` nên phải tách phần theo-renderer (atlas, pool) khỏi phần dùng chung (device, pipeline); vòng đời huỷ device cuối cùng; khoá chỉ còn cho bước tạo một lần. Lợi: bỏ tạo device 350–400 ms/renderer, bỏ khoá toàn cục, đi qua được cả lỗi treo/crash đã đo. Rủi ro: nhiều luồng chung `Queue` vẫn phải chờ nhau ở driver; mô hình `Renderer` cửa sổ (surface gắn adapter) chưa thử.

## P2.6

### Buffer instance cố định so với tạo mới mỗi khung
`spikes/gpu-stress/src/bin/buffers.rs` (wgpu thuần, 1 pipeline instanced, đích 1280x800, 300 + 2500 + 1 instance x 64 B = đúng 3 buffer/khung như engine; 500 khung, hai lượt đảo thứ tự).
```
cd spikes/gpu-stress && cargo run --release --bin buffers -- [--software]
```
| Adapter | Cách | CPU tới submit p50 / p95 | Tường tới khi GPU xong p50 / p95 / p99 |
|---|---|---|---|
| RTX 5060 | tạo mới 3 buffer/khung (2 lượt) | 0.116–0.120 / 0.132–0.140 ms | 0.186–0.192 / 0.219–0.225 / 0.472–0.479 ms |
| RTX 5060 | cố định + `write_buffer` (2 lượt) | 0.100–0.104 / 0.122–0.130 ms | 0.173–0.180 / 0.228–0.231 / 0.348–0.355 ms |
| WARP | tạo mới | 0.249–0.276 / 0.322–0.361 ms | 19.2–19.6 / 20.7–22.3 / 23.2–24.4 ms |
| WARP | cố định + `write_buffer` | 0.238–0.252 / 0.301–0.358 ms | 19.2–19.9 / 21.3–25.6 / 24.2–30.3 ms |
**Chênh ~0.016 ms CPU/khung (~14%) trên RTX, nằm trong nhiễu trên WARP**; khung offscreen thật của engine mất 5–9 ms (RTX). Tái dùng buffer không đáng kể ở mức này: **chưa có bằng chứng để đề xuất tối ưu**; đề xuất = không làm. Giới hạn: thí nghiệm đo riêng đoạn tạo buffer, không phải toàn bộ `draw`; cảnh to hơn (nhiều chục nghìn instance) chưa thử.

### Texture pool khi resize liên tục
Đã đo ở H8 (`hardening-core.md`): đổi cỡ viewport mỗi khung 100 khung: giữ 1 texture, không tích luỹ. Không đo lại ở đây.

### Thời gian khởi động (tạo cửa sổ → khung đầu)
`examples/startup.rs`, 10 lần liên tiếp, release, cửa sổ 800x600, phiên RDP:
```
cargo run --release --example startup
```
| Mốc | Khoảng | Trung vị |
|---|---|---|
| `Resized` (cửa sổ + adapter + device + surface xong) | 749–1073 ms | ~870 ms |
| Sự kiện vẽ khung 1 | 847–1225 ms | ~970 ms |
| Khung 1 đã trình bày | 848–1227 ms | ~976 ms |
Khởi động chủ yếu là tạo cửa sổ + khởi tạo GPU (~0.85 s), vẽ khung đầu thêm ~0.1 s. Chưa tách phần nào của 0.85 s (winit, adapter, device, tạo pipeline). Phiên RDP có thể làm chậm tạo cửa sổ; chưa đo ở console.

### VRAM
**Đo được** qua bộ đếm hiệu năng Windows (không cần mã `unsafe`/dependency):
```
Get-Counter "\GPU Process Memory(pid_<PID>*)\Dedicated Usage"   # cũng Shared Usage, Total Committed
```
Ví dụ `viewport` (Continuous) đang chạy: **Dedicated 185.8 MiB, Shared 47.2 MiB, Total committed 233.2 MiB** (RTX 5060). Một mẫu, một thời điểm; chưa theo dõi theo thời gian; không đo trên WARP. Số này gồm cả phần của driver, không chỉ dữ liệu renderer (số tính toán của engine: atlas 4 MiB, đích 15.6 MiB ở 200%).

### Continuous trên màn hình 60 / 120 / 144 Hz
**BLOCKED:** máy đo chỉ có phiên Remote Desktop 32 Hz, không có màn hình vật lý 60/120/144 Hz. Người dùng chạy trên máy có màn đó (ở phiên console, không RDP):
```
cargo build --release --example present_probe
target/release/examples/present_probe --present fifo --seconds 10
target/release/examples/present_probe --present mailbox --seconds 10
```
Kỳ vọng (CHƯA ĐO): FPS ≈ tần số quét ở `fifo`; `mailbox`/`immediate` không bị khoá. (`present_probe` có ở nhánh `hardening-perf`/PR #11; nếu chưa merge thì lấy từ đó.)

### GPU timestamp riêng với wall-clock (cùng bảng)
Từ `offscreen_threads` (1 luồng, 60 khung RTX / 20 khung WARP):
| Adapter | Mức | wall p50 | wall p95 | wall p50 khi bật timestamp | GPU trung bình |
|---|---|---|---|---|---|
| RTX 5060 | 100% | 5.38 ms | 7.63 ms | 5.59 ms | 0.015 ms |
| RTX 5060 | 200% | 8.95 ms | 10.09 ms | 9.26 ms | 0.040 ms |
| WARP | 100% | 44.0 ms | 59.9 ms | 45.0 ms | 24.5 ms |
| WARP | 200% | 100.6 ms | 120.9 ms | 100.9 ms | 75.6 ms |
Trên RTX thời gian GPU (0.015–0.04 ms) chỉ là ~0.3–0.4 % thời gian tường: khung offscreen bị chi phối bởi phía CPU/driver/đọc về (chưa tách từng phần), không phải GPU. Trên WARP "GPU" chính là CPU rasterize nên chiếm 55–75 % thời gian tường. Bật timestamp làm tăng wall ~0.2–1 ms.
