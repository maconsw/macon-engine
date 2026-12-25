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
- Thời gian pass vẽ là do CPU giả làm card. Nó **không** cho biết tốc độ trên card thật. Hai cách vẽ ngang nhau trong nhiễu của máy chỉ
  đúng với shader cũ (`df574ab2`, bảng trên); với shader diện tích chính xác thì nhóm chậm hơn, xem gạch trên.
- Sau hai phép đo đó, phần nới ở 1 mẫu hẹp lại (`margin_reaches` của `quads.wgsl`). Số fragment của cảnh 100.000 hình, đếm trên GPU phần
  mềm bằng test `the_single_sample_margin_draws_fewer_fragments`: không xoay 2.468.469 còn 1.577.304 (giảm 36 %), xoay 0,3 rad
  2.990.227 còn 1.779.609 (giảm 40 %). Ảnh giống từng byte (`the_single_sample_margin_changes_no_byte`). 4 mẫu không đổi. Chưa đo lại
  thời gian.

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

## 4. Gộp với nhánh API 3D (PR #458)

Nhánh đó có bước lấy lại byte riêng cho lưới và texture (`Gpu::reclaim_from`). Nhánh này có bản cho nhiều kho ở `gpu/reclaim.rs`; hai hàm
`wait_gpu` và `helped_by_gpu_room` của `textures.rs` chép nguyên văn từ đó nên git gộp sạch. Khi gộp:

1. Thêm `Meshes` vào `Store`, `Store::ALL` và ba hàm `pending_in`, `poll_stores`, `wait_for_stores`.
2. `create_texture`, `create_texture_blocking`, `reclaim_textures`: lấy bản của nhánh này, bỏ `reclaim_meshes_for`.
3. `create_mesh` gọi `reclaim_for(Store::Meshes, demand.gpu)` thay `reclaim_from(Store::Textures, ..)`; bỏ `reclaim_from` và `Store` ở
   `meshes.rs`.
4. Giữ test của cả hai nhánh (`meshes/window_tests.rs`, `reclaim/tests.rs`). Bộ canh chờ GPU ở `frame_timer.rs`: lấy bản của nhánh này,
   rồi thêm phần `meshes.rs` của nhánh kia.

## 5. Đề xuất: bỏ phần ngoài khung nhìn (chưa làm)

Hiện mỗi lệnh vẽ gửi cả nhóm: 100.000 hình là 600.000 đỉnh, kể cả khi chỉ thấy một góc bản đồ. Hình ngoài màn không tốn fragment.

- **Cách làm:** chia nhóm thành các ô, mỗi ô là 1.024 hình **liền nhau trong mảng**, giữ hộp bao của mỗi ô trên CPU. Lúc vẽ, bỏ ô có hộp
  bao (nới 1 px, xoay theo camera) nằm ngoài vùng cắt, gộp các ô còn lại liền nhau thành một lệnh vẽ. Không đổi API, buffer hay thứ tự đè.
- **Chi phí, ước lượng:** 98 hộp cho 100.000 hình, dưới 4 KB CPU, dưới 10 µs mỗi lệnh vẽ. `update_quads` nới hộp của ô bị đổi.
- **Lợi, ước lượng theo số học** (lưới 316 × 316 lô, khung nhìn thấy 1/3 mỗi chiều, tức 11 % số lô): ứng dụng xếp lô theo hàng thì còn vẽ
  khoảng 35 % số hình; xếp theo khối 32 × 32 lô thì khoảng 20 %, tức 600.000 đỉnh còn khoảng 120.000. Thấy cả bản đồ thì không lợi gì.
- **Không chọn lúc đầu:** engine tự sắp lại theo lưới không gian. Nó đổi thứ tự đè của hình chồng nhau, và biến `set_quad_colors` một đoạn
  liền thành nhiều lần ghi rời.
- **Khi nào làm:** sau khi đo mục 2 trên card thật. Nếu `quads 100000` đã xa dưới 16,6 ms thì chưa cần.

## 6. Chưa kiểm

- Tốc độ trên card thật; cửa sổ thật; trình duyệt (mới `cargo check` cho `wasm32`).
- Android, iOS, DirectX 12, Metal.
