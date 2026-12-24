# ISSUE-329: khung bị từ chối liên tiếp khi GPU chưa trả byte

Đường dẫn tính từ `crates/macon-engine/src/`.

## Hiện trạng

Phần mã đã vào `main` ở PR #338 (`fbcc3e91`), nên nhánh này không đổi mã. Issue còn mở vì chưa chạy trên bề mặt thật.

| Ý trong issue | Trong mã | Test giữ |
|---|---|---|
| Thử lại khoảng 125 lần mỗi giây, không giới hạn | `LoopState::frame_refused` (`runtime/loop_state.rs`): nghỉ 8, 16, 32, 64 rồi 128 ms; vẽ được thì về lại 8 ms | `a_long_wait_for_the_gpu_backs_off_and_is_told_once` |
| Mỗi lần thử phát một `Frame(ResourceExhausted)` | Cùng hàm: chỉ lần đầu của chuỗi chờ được báo | test trên, `a_frame_refused_for_good_is_told_every_time` |
| Khung cỡ 0 trả về trước khi xoá cờ từ chối | `Renderer::render` (`gpu/surface.rs`) xoá cờ trước phép kiểm cỡ | `a_zero_size_render_clears_the_refusal` (quét nguồn) |
| Chưa chạy trên bề mặt `PostMultiplied` thật; 8 ms chưa đo | **Còn hở** | không có, xem cách kiểm |

Gỡ tạm từng phần rồi chạy lại trên home1 (llvmpipe, 2026-12-24) để biết test có bắt được không:

| Gỡ | Kết quả |
|---|---|
| Giãn nhịp (`REFUSED_DOUBLINGS = 0`) | đỏ: khoảng nghỉ `[8, 8, 8, 8, 8, 8]` thay vì `[8, 16, 32, 64, 128, 128]` |
| Báo một lần (`told = true`) | đỏ 2 test |
| Xoá cờ trước phép kiểm cỡ | đỏ 1 test |
| Không gỡ gì | 53 test của `loop_state`, `window_texture_tests`, `window_fault_tests` qua, 1 bỏ qua (`ignored`) |

## Cách kiểm trên bề mặt thật (chưa làm)

Cần máy có màn hình và card thật, chạy Vulkan. Engine chọn `Opaque` rồi `PreMultiplied` trước, nên máy thường không vào đường này
nếu không vá. Bản vá dưới chỉ để kiểm, KHÔNG commit.

1. `choose_alpha_mode` (`gpu/surface.rs`): đưa `PostMultiplied` lên đầu danh sách và in `modes`. Không thấy `PostMultiplied`
   trong dòng in thì bề mặt đó không kiểm được; đổi máy hoặc trình quản lý cửa sổ.
2. Đầu `acquire_within_budget` (`gpu/surface.rs`): trong 3 giây kể từ lần gọi đầu tiên thì in thời gian và trả
   `Err(Refusal::WaitsForGpu)`. Việc này giả lập GPU không trả byte; bề mặt và vòng lặp là thật.
3. `examples/texture_window.rs`: thêm nhánh `PlatformEvent::Frame(outcome)` in `outcome`.
4. Chạy `WGPU_BACKEND=vulkan cargo run -p macon-engine --example texture_window`, không chạm cửa sổ trong 5 giây đầu.
5. Chạy lại, lần này trong 3 giây đầu kéo đổi cỡ, thu nhỏ rồi mở lại.
6. Bỏ vá ở bước 2, chạy lại, bấm `C`, `D`, `X` và đổi cỡ nhiều lần.

Đạt khi:

- Bước 4: nhiều nhất khoảng 27 lần bị từ chối trong 3 giây (nhịp cố định 8 ms cho khoảng 375), cách nhau
  8, 16, 32, 64 rồi 128 ms; đúng một dòng `ResourceExhausted`; nền hiện ra chậm nhất khoảng 0,2 giây sau giây thứ 3 mà không cần
  chạm cửa sổ; CPU của tiến trình gần 0 trong lúc chờ.
- Bước 5: như trên, nhưng số lần thử có thể nhiều hơn vì hệ điều hành tự đòi vẽ. Cửa sổ không treo, và vẽ được sau khi mở lại.
- Bước 6: không treo, không có dòng lỗi GPU.

Ghi lại: máy, card, driver, danh sách `modes`, số lần thử, CPU. Để đo 8 ms có hợp lý không: ở bước 6 đặt ngân sách sát mức đang
giữ, huỷ texture lớn rồi vẽ, và ghi thời gian từ lần từ chối đầu tới khung vẽ được.

## Đề xuất, chưa duyệt

1. **Ứng dụng xin khung ở mỗi `RedrawRequested` khi khung bị từ chối hẳn (`Refusal::ForGood`).** Ở `OnDemand`, nhịp giữ ở 8 ms (tối đa
   khoảng 125 lần mỗi giây) và lần nào cũng báo. PR #338 cố ý làm vậy, có test: ứng dụng có thể thả dần texture sau mỗi lần
   báo. Khuyến nghị: giữ sự kiện, nhưng giãn nhịp như lúc chờ GPU và về 8 ms khi ứng dụng huỷ texture hoặc đổi ngân sách.
   Giá phải trả là thêm trạng thái cho vòng lặp.
2. **Bề mặt không cấp ảnh (`Lost`, `Outdated`).** Theo mã, engine thôi tự thử lại sau `MAX_FRAME_RETRIES` lần, nhưng ở `OnDemand`
   lời xin khung của chính ứng dụng được phục vụ ngay, không có khoảng nghỉ. Chưa tái hiện, chưa đo. Khuyến nghị: mở issue riêng,
   vì đây không phải khung bị từ chối vì ngân sách.
