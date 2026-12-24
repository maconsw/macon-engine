# macon-ui#110: lỗi texture giả lập cho crate ngoài

Quyết định: job Opus soát theo uỷ quyền chủ dự án, 2026-12-24. Đề xuất đầu (feature `test-util`, `fail_next_texture_op` trên `OffscreenRenderer`) bị bỏ.

## Vì sao đổi

- Chỗ macon-ui tự gán `TextureStatus::Failed` là `UntilReady` trong `crates/macon-ui/tests/image_gpu.rs`. Nó chạy qua `headless::run`, nên móc trên `OffscreenRenderer` không tới được.
- API đang có không đủ: ngân sách nhỏ trả `Err(Budget)` ngay, không thành `Failed`; `with_gpu_loss` cho `Failed(DeviceLost)` nhưng `GpuRestored` tới ngay sau, nên không giữ được khung lỗi; `OutOfMemory` và `Validation` không có đường nào.

## API

```rust
/// **Experimental.**
pub fn with_texture_failure(mut self, at: Duration, failure: TextureFailure) -> Result<Self, Error>
```

trên `headless::InputScript`. Không feature mới, không thêm API công khai vào `OffscreenRenderer`.

- Mỗi lần gọi làm hỏng một thao tác tạo hay cập nhật được nhận kế tiếp từ mốc `at`, theo FIFO. App không nhận sự kiện riêng.
- `DeviceLost` trả `Error::InvalidEvent` (chỉ sang `with_gpu_loss`); quá `MAX_SCRIPT_EVENTS` trả `Error::Budget`.
- Các mục mốc 0 đứng đầu kịch bản có hiệu lực trước `Resized` đầu.
- Mục này không được chen giữa `Key` có `text` và `TextInput` của nó (quy tắc văn bản a), như mọi mục khác.

## Cài đặt

- `Scripted` và `Driver::script` giữ `ScriptStep { Event, FailTexture }`.
- Hàng đợi ở `HeadlessResources`, vì bộ vẽ được tạo lười và bị thay khi mất GPU. Nó được đổi chỗ với hàng đợi rỗng của `TextureStore` quanh bốn lời gọi tạo/cập nhật, qua một phương thức `pub(crate)` của `OffscreenRenderer` (`headless` không được import `gpu`).
- `TextureStore::outcome` chỉ lấy một lỗi ra khi `classify` trả `Ok`: lời gọi bị từ chối ở phần CPU và lỗi GPU thật không tiêu lỗi giả lập.
- Mất device sau khi thao tác đã được nhận: lỗi giả lập giữ nguyên, như lỗi thật (`resolve_all`).

## Test

`tests/headless_script.rs`, module `texture_failure` (tệp đã có trong `GPU_TESTS`), và `a_real_gpu_failure_does_not_use_up_a_scripted_one` trong `src/headless/resource_tests.rs`.

## Còn lại

- Đề nghị thêm vào ADR 0013, QĐ-5, sau gạch "Kết quả GPU bất đồng bộ" (PM xử lý, chưa sửa tệp ADR):

  > - **Giả lập lỗi ở headless (macon-ui#110, API Experimental, Opus quyết theo uỷ quyền chủ dự án, 2026-12-24):** `InputScript::with_texture_failure(at, failure)` làm hỏng thao tác tạo hay cập nhật được nhận kế tiếp với `OutOfMemory` hoặc `Validation`, qua đúng đường phân giải của lỗi thật. `DeviceLost` bị từ chối: dùng `InputScript::with_gpu_loss` (ADR 0014 9.13.3). `OffscreenRenderer` không có API tương đương.

- macon-ui: nâng `rev` của engine, bỏ `fail_upload`, dùng `HeadlessRunner::with_script`.
