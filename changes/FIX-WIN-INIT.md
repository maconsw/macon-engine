# FIX-WIN-INIT: lỗi GPU lúc khởi tạo cửa sổ (W-5, W-6)

Nguồn: kiểm toán `WINDOW-ERRORS.md` (mục W-5, W-6). Mã wgpu đọc là bản 31.0.1 (`Cargo.lock`). Nhánh đặt trên #211.

## 1. W-5: `configure` đầu tiên thất bại rồi vẽ là panic

**Nguyên nhân.** wgpu chỉ nhớ device của bề mặt sau một `configure` thành công. `get_current_texture` khi chưa có device
đó gặp `SurfaceError::NotConfigured`, không có nơi báo nên gọi `handle_error_fatal`: panic
(`wgpu/src/backend/wgpu_core.rs`, `configure` và `get_current_texture`). `prepare_and_draw` gọi `configure` rồi lấy
texture ngay trong cùng một error scope, nên chưa biết `configure` có lỗi hay không.

Kiểm toán đúng, và còn một đường nữa nó không nêu: mất device ngay trong `configure` đầu tiên. Lỗi loại `DeviceLost`
không vào scope nào, nên engine ghi `configured = Some` dù `configure` lỗi, rồi cũng tới panic đó.

**Tái hiện ngoài đời.** Cửa sổ mở ra đã rộng hơn 8192 px vật lý (`max_texture_dimension_2d` mặc định), hoặc swapchain
không tạo được lần nào.

**Sửa** (`gpu/surface.rs`). `Renderer::render` gọi `resize` trước khung (scope riêng, chỉ khi cần cấu hình lại), rồi hỏi
hàm thuần `unready_outcome`: mất device, hoặc chưa có cấu hình hợp lệ, thì khung trả lỗi đó và không lấy texture. Khung
tính là lỗi cứng như trước, nên vòng lặp liên tục dừng sau `MAX_FRAME_RETRIES`. Khung kế tiếp cấu hình lại, nên cửa sổ
thu nhỏ về cỡ hợp lệ là vẽ được.

`prepare_and_draw` đòi một `AcquirePermit`, chỉ `acquire_permit` (bọc `unready_outcome`) tạo: bỏ nhánh trả lỗi sớm trong
`render` thì mã không biên dịch.

Vì `configure` nay chạy trước khung, lỗi không vào scope nào trong lúc đó phải được đếm ở chính `resize`
(`with_counted_scopes`, dùng chung cho `resize` và khung): có lỗi như vậy thì lần cấu hình coi là hỏng và khung báo nó, như
trước bản sửa. Theo mã wgpu 31.0.1, lỗi của chính `configure` (`ConfigureSurfaceError::webgpu_error_type`) là validation,
hết bộ nhớ hoặc mất device, nên đây là lưới an toàn, không phải đường lỗi đã gặp.

Loại lỗi là loại của chính lần `configure`: `GpuError(Device("GPU validation error: …"))` nêu lý do của wgpu, không phải
`GpuError(Surface)` như kiểm toán đề xuất. Lỗi `configure` sau khi đã chạy vốn báo như vậy.

## 2. W-6: lỗi GPU lúc tạo bộ vẽ chỉ ra stderr

**Nguyên nhân.** `window_gpu` tạo pipeline, atlas chữ, pass chia alpha ngoài mọi error scope. Lỗi tới handler
`on_uncaptured_error`, vốn chỉ đếm và in; `run` trả về bình thường.

**Tái hiện.** `window_gpu` với định dạng `Rgba32Float` (không trộn màu được khi device không xin `FLOAT32_BLENDABLE`): mã
cũ trả `Ok` dù pipeline hỏng.

**Sửa.** `build_checked` bọc phần tạo bộ vẽ; có lỗi thì `Renderer::new`, tức `platform::run`, trả `Err`. Chỉ thêm scope
như kiểm toán đề xuất là chưa đủ: lỗi `Internal` (driver không biên dịch được pipeline) và mất device không vào hai scope
đó, nên hàm đọc thêm bộ đếm và cờ mất device của `GpuHealth`. Hết bộ nhớ là `Error::Budget`, còn lại là `Error::Device`.
Thứ tự khi có nhiều lỗi: hết bộ nhớ, mất device, validation (như offscreen ở #211), vì hết bộ nhớ kéo theo hai lỗi kia.

Không đổi chữ ký API công khai, không thêm biến thể `Error`.

**Gộp với #218** (cùng sửa `gpu/surface.rs`). Lỗi của `configure` và của khung đều đi qua `frame_after_draw`, nên theo thứ tự
của #218: mất device, hết bộ nhớ, validation, vượt ngân sách. Lỗi không vào scope nào được đếm như lỗi validation, nên đứng
sau hết bộ nhớ. `configure` lỗi trước khung thì khung không mở và không tạo tài nguyên nào, nên không cần `settle_frame`.
Riêng lúc tạo bộ vẽ (`build_error`) giữ thứ tự của offscreen ở trên.

## 3. Test

| Test | Kiểm |
|---|---|
| `an_unconfigured_surface_is_never_acquired` | bảng của `unready_outcome`, gồm mất device khi `configured` là `Some` |
| `a_surface_too_large_from_the_start_reports_until_it_shrinks` | chuỗi khung với bề mặt giả: báo lỗi mỗi khung và không lấy texture, vòng liên tục (`LoopState`) dừng; thu nhỏ thì present và vòng chạy tiếp |
| `an_uncaptured_error_while_configuring_fails_the_configuration` | lỗi không vào scope trong lúc cấu hình huỷ `configured` và được khung kế tiếp báo |
| `out_of_memory_while_configuring_beats_the_error_it_causes` | thêm sau khi gộp #218: `configure` vừa hết bộ nhớ vừa có lỗi khác thì khung báo `ResourceExhausted` |
| `render_checks_the_surface_before_acquiring` | quét nguồn: `render` cấu hình rồi mới xin giấy phép; chỉ một nơi lấy texture; `with_frame_scopes` chỉ gọi qua hai hàm có đếm lỗi |
| `a_renderer_that_fails_to_build_is_an_error` | `window_gpu` với pipeline hỏng thật |
| `gpu_errors_while_building_are_returned` | validation và mất device thật; lỗi không vào scope là ghi thẳng vào `GpuHealth` |
| `out_of_memory_while_building_is_a_budget_error` | thứ tự lỗi |

Lệnh (home1, llvmpipe Mesa 23.2.1, Vulkan; 2026-12-22):

```sh
MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- gpu::surface gpu::window_msaa_tests
```

| Mã | Kết quả (mọi lượt: 0 ignored, 1305 bị lọc theo tên) |
|---|---|
| Bản sửa | 25 qua |
| Logic cũ: `unready_outcome` và `build_checked` luôn cho qua | 20 qua, 5 đỏ: `an_unconfigured_surface_is_never_acquired`, `a_surface_too_large_from_the_start_reports_until_it_shrinks`, `an_uncaptured_error_while_configuring_fails_the_configuration`, `gpu_errors_while_building_are_returned`, `a_renderer_that_fails_to_build_is_an_error` |
| `with_counted_scopes` không đếm lỗi ngoài scope | 24 qua, 1 đỏ: `an_uncaptured_error_while_configuring_fails_the_configuration` |
| `render` bỏ `return` khi `acquire_permit` từ chối | không biên dịch (E0308) |

Cả workspace, `MACON_REQUIRE_GPU=1 cargo test --workspace --locked -- --skip offscreen_`: không test nào đỏ. Một số kiểm clip
ở 4 mẫu in `SKIPPED-CAPABILITY: msaa-scissor-leak` (lỗi đã biết của llvmpipe này), không liên quan bản sửa.

## 4. Không kiểm được

- Panic của wgpu và `Renderer::render` thật: cần cửa sổ. Đã đọc mã wgpu và quét nguồn điểm nối, chưa chạy.
- Hết bộ nhớ thật và lỗi `Internal` thật lúc tạo bộ vẽ: chỉ kiểm phần quyết định.
- Card thật: test chạy trên adapter phần mềm.

## 5. Ngoài phạm vi

- Pipeline tạo lười ở khung đầu cần nó vẫn đi theo scope của khung; pipeline hỏng vẫn được giữ.
- Tạo lại device (W-8). Kích thước vượt 8192 px (W-13) vẫn là lỗi mỗi khung, nay không panic ở lần đầu.
