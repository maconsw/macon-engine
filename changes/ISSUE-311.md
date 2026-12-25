# ISSUE-311: thả bộ vẽ khi phục hồi GPU hoặc đóng ứng dụng có thể treo hoặc abort

Quyết định gốc: ADR 0014 mục 9.13 và 9.14. Mã wgpu đọc ở bản 31.0.1.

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
5. GPU đã mất và bước 1 trả lời tốt: thả bề mặt và tài nguyên, nhưng **để rò `Queue`** (cùng device của nó) để `abort()` không chạy; phục hồi vẫn tiếp tục. Lần rò thứ 8 trong một tiến trình thì thôi tạo lại GPU. Ngoại lệ: D3D12 mà chính driver báo gỡ device thì thả như cũ. Lý do, số đo và trần: ADR 0014 mục 9.14.

## Đóng ứng dụng

Trước đây `Runner` tự huỷ trên luồng UI khi `run` kết thúc: driver treo thì cửa sổ đứng mãi. Nay `Drop` của `Gfx` (cửa sổ và bộ vẽ) làm việc này:

1. Ẩn cửa sổ, rồi thả bộ vẽ ở luồng `macon-gpu-release` như bước 2 ở trên.
2. Chờ tối đa 5 s. GPU đã mất và bộ vẽ cũ đang được thả sẵn thì 5 s tính từ lúc bắt đầu thả đó.
3. Quá hạn, hoặc thả hỏng: ghi một dòng ra stderr rồi thoát. Kết quả của `run` không đổi.

| Điều phải giữ | Vì sao giữ được |
|---|---|
| Mọi lối ra: `exit`, nút đóng, lỗi vòng lặp, panic của ứng dụng | Đều huỷ `Runner`, kể cả khi panic đi qua `run_on` |
| Lỗi khởi tạo | Chưa có `Gfx`, không có gì để chờ. Phần GPU tạo dở vẫn thả trên luồng UI như trước |
| Thứ tự huỷ | `Gfx` vẫn ở chỗ cũ trong `Runner`: ứng dụng trước, GPU sau, cửa sổ cuối |
| OpenGL, Metal, Android, web | `closes_elsewhere` là `false`: không ẩn, không hỏi, không khoá; bộ vẽ bị huỷ tại chỗ như trước |
| Đóng bình thường không chậm | Chờ bằng kênh, thức ngay khi thả xong. Mới: phải xếp hàng khoá GPU nếu một `OffscreenRenderer` ở luồng khác đang vẽ (trong hạn 5 s) |

Quá hạn thì luồng thả còn giữ khoá GPU của tiến trình, hoặc còn xếp hàng chờ nó. Lần thả được đánh dấu từ lúc bỏ bộ vẽ, trước khi có luồng, nên cả hai ca đều bị coi là bỏ mặc cho tới khi thả xong:

- `OffscreenRenderer::new` (và headless) trả `Error::Device` thay vì chờ mãi, tới khi việc thả kết thúc. GPU không trả lời ở bước hỏi thì việc thả kết thúc sau hạn 5 s của bước đó (device bị để rò), và `new` lại thử tạo như thường dù GPU còn treo;
- `OffscreenRenderer` đang có bị huỷ thì để rò device của nó;
- `platform::run` lần hai vốn trả `Error::EventLoop` (winit chỉ cho một vòng lặp mỗi tiến trình), trước khi chạm GPU.

Các con số là số tạm, chưa đo trên driver thật.

## Test với cửa sổ thật: mất GPU

`platform/window_loss_tests.rs` chạy vòng lặp `Runner` thật và `Renderer::new` thật trên một cửa sổ thật, trong tiến trình con. Chỉ việc mất device là giả lập (`device.destroy()`). GPU mất hai lần: lúc rảnh, rồi giữa khung (ảnh bề mặt đã lấy, lệnh chưa gửi). Mỗi lần kiểm:

- bộ vẽ mới ở đúng cửa sổ cũ và present được trong khi `Queue` cũ còn bị rò; cuối kịch bản, thả các `Queue` đó thì device cũ chết, tức là không ai khác giữ nó;
- ứng dụng nhận đúng `DeviceLost`, `GpuRestored`, rồi `Ready` của ảnh nó nạp lại; tay cầm texture cũ là `InvalidHandle`;
- một khung có ảnh nạp lại được present. Test không đọc pixel trên màn hình.

Lần lúc rảnh còn giữ khoá GPU để luồng thả kẹt lại, và đòi vòng lặp vẫn chạy: thả trên luồng giao diện thì tiến trình con đứng, hết hạn 100 s và test đỏ.

## Test với cửa sổ thật: đóng ứng dụng

Cùng tệp, mỗi ca một tiến trình con. `STUCK_DRIVER` giữ luồng thả lại sau khi nó đã lấy khoá GPU, như driver treo; hạn chờ rút còn 0,2 s.

- Đóng bình thường: ứng dụng bị huỷ khi device còn sống, device đã thả hết khi `run` xong.
- Driver kẹt: `run` vẫn xong, device còn sống ở luồng thả, cửa sổ đã ẩn, hai lời gọi kế tiếp ở trên trả lỗi; driver sống lại thì `OffscreenRenderer::new` chạy được.
- Driver kẹt và ứng dụng panic: như trên, và panic tới người gọi nguyên vẹn.

Phần khoá GPU còn có test không cần cửa sổ: `gpu/window_recovery_tests.rs::a_stuck_release_does_not_block_the_next_renderer` (device thật, tiến trình con; hết hạn lúc luồng thả còn chờ khoá, rồi driver treo). Thứ tự ẩn, thả, chờ và hạn chờ được test với bộ vẽ giả ở `gpu_slot.rs`.

**Ba test đóng ứng dụng với cửa sổ thật chưa chạy lần nào** (2026-12-25): home1 và laptop không có `Xvfb` nên chỉ in `SKIPPED-CAPABILITY`. Phải xem kết quả của chúng ở CI Windows trước khi merge.

## Nơi chạy các test cửa sổ

| Nơi | Chạy thật không |
|---|---|
| Windows (máy dev, CI) | Mở cửa sổ thật, D3D12; không mở được cửa sổ là test đỏ |
| Linux có sẵn `Xvfb` hoặc có màn hình | Mở cửa sổ thật, Vulkan; test tự bật và tắt `Xvfb` |
| Linux không có cả hai, hoặc thiếu thư viện X11 | Không: in `SKIPPED-CAPABILITY:` |
| macOS, di động, web | Không có test này |

## Còn hở

- Driver trả lời tốt ở bước 1 rồi mới trả lỗi lạ đúng lúc thả: bước 5 đỡ khi GPU đã mất; device còn tốt, và D3D12 mà driver đã báo gỡ, thì vẫn abort. `Unexpected` cũng không phân biệt được, vì wgpu-core đổi nó thành "device is lost" (`DeviceError::from_hal`). Hết hẳn phải sửa ở wgpu.
- Bản dựng `panic = "abort"`: không hỏi trước, vì `Device::poll` báo mất device bằng panic. Luồng riêng vẫn đỡ ca treo.
- OpenGL, Metal và Android thả trên luồng UI, nên chỉ được đỡ bởi bước 1; driver treo ở chỗ khác thì UI vẫn đứng.
- Luồng thả treo thì giữ khoá GPU mãi. Khi cửa sổ còn mở, hoặc với một `OffscreenRenderer` đã tạo từ trước (vẽ, thao tác texture), lời gọi vẫn chờ theo; một `OffscreenRenderer::new` đã chờ khoá từ trước lúc quá hạn cũng vậy.
- Đóng ứng dụng: luồng UI không xử lý thông điệp trong lúc chờ. Nếu driver trên Windows cần luồng của cửa sổ để thả swapchain thì mỗi lần đóng sẽ mất đủ 5 s; `closing_releases_the_gpu_before_run_returns` đỏ trong ca đó (D3D12), Vulkan trên Windows thì chưa có test.
- Quá hạn 5 s rồi thoát: hệ điều hành kết thúc tiến trình khi còn một luồng trong driver. Chưa thử với driver treo thật.
- Wayland không ẩn được cửa sổ: nó còn hiện (không phản hồi) tới khi tiến trình thoát.
- Mất device thật trên Vulkan có thể in thêm một panic của `Device::poll` qua panic hook, dù phục hồi được.

## Đo mức rò trên card thật (chưa làm)

Một lệnh, D3D12 rồi Vulkan, mỗi backend ba ca. Không mở cửa sổ, không chạy test nào khác:

```sh
bash /d/maconsw/pm/tools/gpu-run.sh /d/maconsw/wt/eng-311d eng-311d-leak "export CARGO_PROFILE_TEST_DEBUG=0 MACON_REQUIRE_GPU=1 MACON_LEAK_HARDWARE=1 MACON_LEAK_CAP_MIB=512 MACON_LEAK_ROUNDS=30; cargo test -p macon-engine --lib --locked --no-run || exit 1; bad=0; for b in dx12 vulkan; do for c in no_loss lost_while_idle lost_in_a_frame; do echo CASE \$b \$c; WGPU_BACKEND=\$b timeout 180 cargo test -p macon-engine --lib --locked -- --exact offscreen::leak_measure_tests::\$c --ignored --nocapture || { echo CASE_FAILED \$b \$c; bad=1; }; done; done; exit \$bad" 3600
```

Mỗi ca dừng khi RSS, bộ nhớ riêng hoặc bộ nhớ card tăng quá 512 MiB, hoặc sau 180 giây; cả lượt có hạn 3.600 giây. Kết quả ở `pm/macon-engine/results/gpu-eng-311d-leak.log`:

- `CARD` phải là card thật, đúng backend. `GPU_EXIT=0` và không có `CASE_FAILED` thì lượt chạy hợp lệ.
- Mức rò là `MEAN` của ca mất GPU trừ `MEAN` của `no_loss`, cho `private` và `gpu`. `gpu` toàn 0 nghĩa là Windows không cho đọc bộ đếm, không phải là không rò.
- `STOPPED ... quá trần` là bình thường khi mỗi lần rò lớn; khi đó dùng `MEAN`, vì dưới 18 lần thì không có `FIT`.
- Nhân mức rò với 8 để ra tổng tối đa. Quá 1 GiB bộ nhớ card thì nên hạ `MAX_KEPT`, hoặc xin khối bộ nhớ nhỏ hơn lúc tạo device.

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

1. **Trần 8 lần rò rồi dừng hẳn?** Trên Android, mỗi lần chuyển ứng dụng có thể mất GPU một lần, nên ứng dụng có thể chạm trần sau 8 lần chuyển. Cách khác: quá trần thì thả `Queue` như cũ, chịu lại rủi ro `abort()`.
2. **Báo wgpu để `Queue::drop` không `abort()`?** Khuyến nghị: có, đó là cách duy nhất bịt hết ca 1. Cần chủ dự án đồng ý vì là đăng ra ngoài.
