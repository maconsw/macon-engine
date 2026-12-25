# ENG-MAP: nhóm tứ giác giữ trên GPU và camera 2D

Issue #459, mục E2 và E3. Thiết kế và API: ADR 0023. API là Experimental.

## 1. Kết quả trên home1 (card phần mềm)

Đo ngày 2026-12-25, llvmpipe (LLVM 20.1.2), 1920 × 1080, 15 khung mỗi dòng, lấy trung vị, camera dịch mỗi khung, cổng đo độc quyền:

```sh
cargo run -p macon-engine --release --locked --example quad_bench -- --software --frames 15
```

| Số hình | Cách vẽ | CPU mỗi khung (ms) | Pass vẽ trên llvmpipe (ms) | Byte ghi mỗi khung |
|---|---|---|---|---|
| 1.000 | `RectPrimitive` | 0,591 | 30,3 | 64.000 |
| 1.000 | nhóm | 0,125 | 32,2 | 256 |
| 10.000 | `RectPrimitive` | 6,302 | 57,4 | 640.000 |
| 10.000 | nhóm | 0,131 | 52,4 | 256 |
| 100.000 | `RectPrimitive` | 79,367 | 328,7 | 6.400.000 |
| 100.000 | nhóm | 0,123 | 329,8 | 256 |
| 100.000 | nhóm, đổi 10 màu mỗi khung | 0,148 | 295,1 | 256 + 40 |
| 100.000 | nhóm xoay 0,3 rad | 0,127 | 327,2 | 256 |

- CPU mỗi khung = dựng danh sách + encode + upload. Với nhóm, số này không tăng theo số hình.
- 40 byte màu ghi qua `set_quad_colors`, không nằm trong cột `frame_bytes` mà ví dụ in ra; test
  `camera_moves_upload_the_same_bytes_for_any_group_size` kiểm phần này.
- Cột "Pass vẽ" đo trên `df574ab2`, trước khi `quads.wgsl` đổi sang tính diện tích chính xác (ADR 0023 QĐ-4) và nới hình rộng hơn.
  Hai cột còn lại không phụ thuộc shader.
- So shader cũ và mới trên home1 (llvmpipe, `--frames 8`, xen kẽ cũ/mới hai lượt, cổng KHÔNG độc quyền nên nhiễu), pass vẽ, ms:
  nhóm 100.000: cũ 145 và 189, mới 226 và 197; nhóm xoay 100.000: cũ 182 và 131, mới 219 và 232. Shader mới chậm hơn khoảng 25–45 % ở
  mức này trên card phần mềm; trên card thật chưa đo.
- Thời gian pass vẽ là do CPU giả làm card, hai cách vẽ ngang nhau trong nhiễu của máy. Nó **không** cho biết tốc độ trên card thật.

## 2. Đo trên RTX (chưa chạy)

Trên máy có card, từ gốc repo, lúc không có việc GPU nào khác:

```sh
cargo run -p macon-engine --release --locked --example quad_bench -- --frames 120
```

Dòng đầu phải ghi đúng tên card và `gpu timing: true`. Cần xem ở dòng `quads 100000` và `quads rotated 100000`: `cpu_ms + gpu_ms` dưới 16,6 ms
thì đạt 60 khung/giây ở phần engine. Chạy ba lần, ghi cả ba.

Xem bằng mắt trên cửa sổ (cần màn hình):

```sh
cargo run -p macon-engine --release --locked --example map_quads
```

Kéo để dịch, lăn chuột để phóng quanh con trỏ, nhấn phải để xoay, nhấn trái một lô thì lô đó thành vàng. Hình không giật và không rung khi phóng lớn.

## 3. Chạy trên trình duyệt (chưa chạy)

Công cụ và cách phục vụ trang như `changes/WP-WEB.md` mục 4:

```sh
cargo build -p macon-engine --example map_quads --target wasm32-unknown-unknown --release --locked
wasm-bindgen --target web --no-typescript --out-dir target/map_quads target/wasm32-unknown-unknown/release/examples/map_quads.wasm
cp crates/macon-engine/examples/map_quads/index.html target/map_quads/
python -m http.server 8080 --bind 127.0.0.1 --directory target/map_quads
```

Mở `http://localhost:8080/` bằng cửa sổ Chrome thường, thử các thao tác ở mục 2, console không được có lỗi.

## 4. Chưa kiểm

- Tốc độ trên card thật; cửa sổ thật; trình duyệt (mới `cargo check` cho `wasm32`).
- Android, iOS, DirectX 12, Metal.
