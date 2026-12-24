//! Phần thuần của ứng dụng mẫu xem mô hình `.glb` (`changes/WP-GAME3D.md` mốc 1.4): camera xoay quanh vật, bấm chọn, và
//! luật xin khung. Không GPU, không cửa sổ, không đọc tệp.
//!
//! Chưa có `main.rs`: ứng dụng chờ API cảnh 3D của engine (mốc 1.3), nên cargo chưa coi thư mục này là một ví dụ. Đến lúc
//! đó `main.rs` khai ba module dưới đây. Test ở `tests/model_viewer.rs`, nạp tệp này bằng `#[path]`.
//!
//! Toạ độ như ADR 0020 QĐ-2: thuận tay phải, Y hướng lên, pixel tính từ góc trên-trái, y hướng xuống.

pub mod orbit;
pub mod pick;
pub mod redraw;
