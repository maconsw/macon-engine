# E3 Runtime: nhật ký các bước

Thiết kế: `E3_RUNTIME.md` và ADR 0011 (nằm ở repo macon-ui, trạng thái Proposed/Draft v1). Mỗi bước một PR nhỏ.

## E3.0: `#[non_exhaustive]` cho `PlatformEvent`

Thay đổi phá vỡ MỘT lần (API chưa freeze): ngoài crate, `match` trên `PlatformEvent` phải có nhánh `_`. Từ đây thêm biến thể
(`Woken`, `Timer` ở E3.1) không còn là thay đổi phá vỡ.

- ĐỎ (trước thuộc tính): doctest `compile_fail` của `PlatformEvent` (liệt kê mọi biến thể, không `_`) → `FAILED` vì mã biên dịch được.
- XANH (sau): doctest đó biên dịch lỗi đúng như mong đợi; doctest "cách viết đúng" (có `_`) chạy xanh; mọi example trong crate vẫn build (đều đã có `_`).
- Với `MACON_REQUIRE_GPU=1`: toàn bộ workspace xanh (73 lib + các test tích hợp + 2 doctest).
- macon-ui: không dùng `PlatformEvent` (grep rỗng). NHƯNG phát hiện lệch có sẵn, không do E3.0: `macon-ui/tests/engine_contract.rs`
  import `macon_engine::geometry::dp_to_physical`, hàm có ở rev ghim `30d26e0` nhưng KHÔNG còn trên `main` của engine → khi macon-ui
  nâng rev lên main sẽ không biên dịch được (đã thử bằng `--config patch` trỏ tới nhánh này; lỗi duy nhất là E0432 này).
