# macon-ui#110: móc tiêm lỗi texture cho crate ngoài (ĐỀ XUẤT, CHƯA DUYỆT)

Chưa sửa mã. Móc cần thêm feature và API công khai nên phải được duyệt trước.

## Hiện trạng (main `97646ca5`)

- Móc tiêm lỗi là mô-đun riêng `fault` trong `crates/macon-engine/src/gpu/textures.rs`. Phần tiêm (`Fault`, `arm`) chỉ có trong `cfg(test)`, nên crate ngoài không gọi được.
- Crate chưa có mục `[features]`.
- Lỗi của một lần tạo hay cập nhật đi qua `TextureStore::classify`, vào `results`, rồi được công bố ở `render`, `flush_resources` hoặc bản `*_blocking`.
- macon-ui (`crates/macon-ui/tests/image_gpu.rs`, `origin/main`) dùng `OffscreenRenderer` và đang tự gán `TextureStatus::Failed` trong test. Đường lỗi thật của engine chưa được phủ.

## Đề xuất

Feature `test-util` (mặc định tắt) và một phương thức:

```rust
/// Chỉ cho test: lần tạo hay cập nhật texture kế tiếp được nhận của bộ vẽ này sẽ lỗi.
#[cfg(any(test, feature = "test-util"))]
pub fn fail_next_texture_op(&mut self, failure: TextureFailure)
```

trên `OffscreenRenderer`.

- Cờ nằm trong `TextureStore`, dùng một lần, không dùng thread-local: test của crate ngoài không phụ thuộc luồng gọi.
- Áp sau `classify`, nên trạng thái vẫn là `Pending` tới lần công bố, giống lỗi thật. Bản `*_blocking` trả `Err` như lỗi thật.
- Lời gọi bị từ chối ở phần CPU không tiêu cờ.
- Mất device thật thắng lỗi tiêm.
- Chỉ nhận `OutOfMemory` và `Validation`. `DeviceLost` đi đường khác (`texture_status` trả `Err`), giả nó bằng cờ sẽ sai hợp đồng.
- macon-ui bật feature ở `[dev-dependencies]` và nâng `rev` của engine.

## Cần quyết định

1. Feature `test-util` hay `#[doc(hidden)] pub` không feature. Cách sau không đổi `Cargo.toml` nhưng móc có mặt trong bản phát hành. Đề xuất: feature.
2. Đổi `.github/workflows/ci.yml` để clippy, test và doc chạy cả khi bật `test-util`. Không đổi thì CI không kiểm bản dựng chỉ có feature (không có `cfg(test)`).
3. Phạm vi: chỉ `OffscreenRenderer` (đủ cho macon-ui#110), hay cả runtime headless và cửa sổ. Đề xuất: chỉ offscreen.
4. `DeviceLost` truyền vào thì panic hay đổi tham số sang một enum riêng hai biến thể. Đề xuất: panic, ghi ở mục `# Panics`.
5. Có cần ghi thêm vào ADR 0013 không.

## Test đỏ dự kiến (sau khi duyệt)

Test tích hợp ngoài crate, `required-features = ["test-util"]`: gọi `fail_next_texture_op`, tạo texture, `flush_resources`, mong `Failed` đúng loại; texture tạo sau đó phải `Ready`. Thêm ca cập nhật và ca `create_texture_blocking` trả `Err`. Test GPU mới phải thêm vào `GPU_TESTS` trong `ci.yml`.
