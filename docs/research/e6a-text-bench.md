# E6a P2: độ phức tạp của layout_text / caret / hit_test / selection_rects

Ví dụ: `cargo run --release --example text_bench` (`crates/macon-engine/examples/text_bench.rs`).
Font nhúng Be Vietnam Pro, 16 dp, văn bản Latin / tiếng Việt có dấu / hỗn hợp, có và không xuống
dòng (480 dp). Windows, một máy, một lần chạy: đây là SỐ ĐO của máy này, không phải ngân sách.
`caret1st` là caret_rect đầu tiên (dựng bảng điểm dừng); `caret100`/`hit100` là 100 lần hỏi.

## Trước khi sửa (đã đo): bảng điểm dừng là O(n²) với một dòng dài

| văn bản (không xuống dòng) | layout | caret1st (dựng bảng) |
|---|---|---|
| Latin 10k | 3,8 ms | 28,9 ms |
| Latin 100k | 37,9 ms | **3 366 ms** |
| Tiếng Việt 100k | 42,6 ms | **3 432 ms** |
| Hỗn hợp 100k | 38,3 ms | **4 123 ms** |

Gấp 10 lần độ dài thì bảng điểm dừng chậm ~115 lần: O(n²). Nguyên nhân: `x_at` quét mọi glyph của
dòng cho mỗi ranh giới grapheme, và mỗi dòng lại lọc lại toàn bộ danh sách ranh giới.
Test hồi quy `building_caret_stops_scales_linearly_with_line_length`: ĐỎ trước sửa (x16,0 khi gấp
4 lần văn bản; tuyến tính là x4).

## Sau khi sửa (chỉ mục glyph theo dòng + tìm nhị phân ranh giới)

| văn bản | wrap | layout | caret1st | caret100 | hit100 | selAll |
|---|---|---|---|---|---|---|
| Latin 1k | không | 0,76 | 0,14 | 0,19 | 0,14 | 0,005 |
| Latin 10k | không | 3,95 | 1,38 | 1,94 | 1,26 | 0,03 |
| Latin 100k | không | 38,5 | **15,7** | 16,6 | 11,2 | 0,36 |
| Latin 100k | có | 40,6 | 11,8 | 20,3 | 0,07 | 0,44 |
| Tiếng Việt 100k | không | 44,9 | 15,8 | 38,2 | 11,5 | 0,31 |
| Tiếng Việt 100k | có | 44,2 | 11,0 | 41,2 | 0,05 | 0,38 |
| Hỗn hợp 100k | không | 38,8 | 16,6 | 26,0 | 11,2 | 0,31 |
| Hỗn hợp 100k | có | 38,4 | 12,0 | 29,1 | 0,05 | 0,38 |

(ms; 8 trong 18 hàng của ví dụ.) Từ 10k lên 100k: layout x10, bảng điểm dừng x11 (tuyến tính).
Bảng điểm dừng 100k: 3,4 s → 16 ms (~215 lần nhanh hơn).

## Còn lại (không sửa vì không phải O(n²))
- Mỗi lần `caret_rect`/`hit_test` tìm tuyến tính trong điểm dừng: ~0,1-0,4 ms ở 100k ký tự cho một
  lần hỏi (O(n) mỗi lần, không bình phương). Ứng dụng soạn thảo hỏi một lần mỗi khung nên ổn;
  nếu sau này cần hỏi hàng nghìn lần mỗi khung thì dùng tìm nhị phân.
- `selection_rects` toàn bộ 100k: ~0,4 ms.
- Chưa đo: văn bản RTL/bidi hỗn hợp (E6b.1), văn bản có span, thời gian bộ nhớ đỉnh.
- Hạn chế của số đo: cột `caret1st` của vài hàng Việt/hỗn hợp cỡ 1k/10k hiện 0,000 (lần dựng bảng
  rơi vào cột `caret100`); nguyên nhân chưa tìm ra, đừng dùng các ô đó.
