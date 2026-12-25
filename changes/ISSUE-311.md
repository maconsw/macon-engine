# ISSUE-311: thả bộ vẽ cũ khi phục hồi GPU có thể treo hoặc abort

Quyết định gốc: ADR 0014 mục 9.13. Mã wgpu đọc ở bản 31.0.1.

## Phát hiện

| # | Điều có thể xảy ra | Nguồn | Trước bản sửa |
|---|---|---|---|
| 1 | **Abort.** `Queue::drop` gọi `std::process::abort()` khi `wait_for_idle` trả lỗi khác `Lost` (hết bộ nhớ, `Unexpected`) | wgpu-core `src/device/queue.rs:273` | Không đỡ được: `catch_unwind` không bắt `abort()`. ADR ghi "panic" là chưa đủ |
| 2 | **Treo.** Thả bề mặt và `Queue` chờ GPU không hạn (`wait_indefinitely`, `vkDeviceWaitIdle`, `vkQueueWaitIdle`, `WaitForSingleObject(INFINITE)`) | wgpu-core `src/instance.rs:873`; wgpu-hal `src/vulkan/swapchain/native.rs:437`, `src/vulkan/mod.rs:1744`, `src/dx12/mod.rs:1516`, `src/dx12/device.rs:261` | Luồng UI đứng theo |
| 3 | **Panic** (vd. `assert!(queue_empty)`) | wgpu-core `src/device/queue.rs` | Đã bắt từ PR #342 |

Driver báo `DEVICE_REMOVED`, `DEVICE_RESET` hay `VK_ERROR_DEVICE_LOST` là `Lost`: thả bình thường. Ca 1 cần driver trả lỗi khác.

## Bản sửa

1. `gpu/release.rs`: trước khi thả, hỏi `Device::poll` với hạn 5 s. Hết hạn (ca 2) hoặc hết bộ nhớ (ca 1) thì **để rò** device thay vì thả, và báo thả hỏng.
2. `platform/release.rs`: Vulkan và D3D12 trên desktop thả ở luồng `macon-gpu-release`. Vòng lặp hỏi lại mỗi 10 ms; bộ vẽ mới chỉ được tạo sau khi thả xong.
3. Thả hỏng, hoặc quá 30 s: một `GpuUnavailable(Error::Device(..))` rồi thôi hẳn, như ca panic (ADR 0014 9.11.1).
4. Headless hỏi như bước 1 nhưng vẫn thả tại chỗ: không có vòng lặp cửa sổ để giữ sống.

Các con số là số tạm, chưa đo trên driver thật.

## Test với cửa sổ thật

`platform/window_loss_tests.rs` chạy vòng lặp `Runner` thật và `Renderer::new` thật trên một cửa sổ thật, trong tiến trình con. Chỉ việc mất device là giả lập (`device.destroy()`). GPU mất hai lần: lúc rảnh, rồi giữa khung (ảnh bề mặt đã lấy, lệnh chưa gửi). Mỗi lần kiểm:

- bộ vẽ mới ở đúng cửa sổ cũ, và device cũ đã được thả hết;
- ứng dụng nhận đúng `DeviceLost`, `GpuRestored`, rồi `Ready` của ảnh nó nạp lại; tay cầm texture cũ là `InvalidHandle`;
- một khung có ảnh nạp lại được present. Test không đọc pixel trên màn hình.

Lần lúc rảnh còn giữ khoá GPU để luồng thả kẹt lại, và đòi vòng lặp vẫn chạy: thả trên luồng giao diện thì tiến trình con đứng, hết hạn 100 s và test đỏ.

| Nơi | Chạy thật không |
|---|---|
| Windows (máy dev, CI) | Mở cửa sổ thật, D3D12; không mở được cửa sổ là test đỏ |
| Linux có sẵn `Xvfb` hoặc có màn hình | Mở cửa sổ thật, Vulkan; test tự bật và tắt `Xvfb` |
| Linux không có cả hai, hoặc thiếu thư viện X11 | Không: in `SKIPPED-CAPABILITY:` |
| macOS, di động, web | Không có test này |

## Còn hở

- Driver trả lời tốt ở bước 1 rồi mới trả lỗi lạ đúng lúc thả: vẫn abort. `Unexpected` cũng không phân biệt được, vì wgpu-core đổi nó thành "device is lost" (`DeviceError::from_hal`). Hết hẳn phải sửa ở wgpu.
- Bản dựng `panic = "abort"`: không hỏi trước, vì `Device::poll` báo mất device bằng panic. Luồng riêng vẫn đỡ ca treo.
- OpenGL, Metal và Android thả trên luồng UI, nên chỉ được đỡ bởi bước 1; driver treo ở chỗ khác thì UI vẫn đứng.
- Luồng thả treo thì giữ khoá GPU mãi: `OffscreenRenderer` ở luồng khác sẽ chờ theo.
- Thả bộ vẽ lúc đóng ứng dụng không đi qua đường này.
- Mất device thật trên Vulkan có thể in thêm một panic của `Device::poll` qua panic hook, dù phục hồi được.

## Kiểm trên máy thật (chưa làm)

Windows, card thật, làm với `WGPU_BACKEND=dx12` rồi `WGPU_BACKEND=vulkan`:

1. Chạy `cargo run -p macon-engine --example runtime_animation`, ghi stderr ra tệp.
2. Gây mất GPU: `dxcap -forcetdr` (quyền quản trị, cần Graphics Tools), hoặc tắt rồi bật card trong Device Manager. Lưu hết việc đang mở trước: mọi ứng dụng dùng card đều bị ảnh hưởng.
3. Trong lúc đó kéo và đổi cỡ cửa sổ.

Đạt khi: cửa sổ không bị Windows ghi "Not Responding" trong lúc thả; tiến trình không thoát; stderr có đúng một dòng `GPU restored on ...` rồi hình chạy tiếp, hoặc một dòng `giving up on the lost GPU: ...`. Lặp 10 lần mỗi backend, chờ hơn 5 phút sau mỗi 3 lần (chặn lặp). Tạo lại device vẫn chặn luồng UI một lúc; đó không phải lỗi này.

Không có cách gây ca 1 theo ý muốn trên máy thật; nó chỉ được kiểm bằng test của `verdict`.

## Đã quyết (review độc lập theo ủy quyền của chủ dự án, 2026-12-24)

1. **Thả xong muộn (sau 30 s):** không thử tạo lại; phải mở lại ứng dụng.
2. **#311 và DX12 mặc định (#280):** để #311 mở, và chặn #280 tới khi phần kiểm máy thật ở trên đạt cả DX12 lẫn Vulkan trên ít nhất một card.

## Câu hỏi cần quyết

1. **Báo wgpu để `Queue::drop` không `abort()`?** Khuyến nghị: có, đó là cách duy nhất bịt hết ca 1. Cần chủ dự án đồng ý vì là đăng ra ngoài.
