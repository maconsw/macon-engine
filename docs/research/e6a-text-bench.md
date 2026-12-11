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
| Latin 1k | không | 0.79 | 0.141 | 0.179 | 0.114 | 0.004 |
| Latin 1k | có | 0.41 | 0.136 | 0.188 | 0.010 | 0.004 |
| Latin 10k | không | 3.96 | 1.360 | 1.709 | 1.130 | 0.031 |
| Latin 10k | có | 3.72 | 1.252 | 1.893 | 0.014 | 0.037 |
| Latin 100k | không | 37.34 | 14.831 | 17.544 | 11.622 | 0.309 |
| Latin 100k | có | 40.54 | 11.792 | 19.811 | 0.048 | 0.383 |
| Tiếng Việt 1k | không | 0.64 | 0.157 | 0.378 | 0.113 | 0.003 |
| Tiếng Việt 1k | có | 0.44 | 0.118 | 0.400 | 0.010 | 0.005 |
| Tiếng Việt 10k | không | 4.29 | 1.535 | 3.764 | 1.108 | 0.031 |
| Tiếng Việt 10k | có | 4.37 | 1.083 | 3.977 | 0.014 | 0.040 |
| Tiếng Việt 100k | không | 44.53 | 16.981 | 46.219 | 11.232 | 0.315 |
| Tiếng Việt 100k | có | 49.78 | 10.868 | 41.352 | 0.049 | 0.384 |
| Hỗn hợp 1k | không | 0.52 | 0.163 | 0.263 | 0.119 | 0.003 |
| Hỗn hợp 1k | có | 0.43 | 0.123 | 0.280 | 0.011 | 0.004 |
| Hỗn hợp 10k | không | 3.93 | 1.793 | 2.636 | 1.111 | 0.032 |
| Hỗn hợp 10k | có | 3.84 | 1.186 | 2.814 | 0.014 | 0.039 |
| Hỗn hợp 100k | không | 37.90 | 16.985 | 26.438 | 11.098 | 0.324 |
| Hỗn hợp 100k | có | 39.39 | 11.807 | 28.933 | 0.045 | 0.376 |

(ms, đủ 18 hàng của ví dụ.) Từ 10k lên 100k: layout x9-11, bảng điểm dừng x10-11 (tuyến tính). Bảng
điểm dừng 100k không xuống dòng: 3,4 s → 15-17 ms (~200 lần nhanh hơn).

Lưu ý lịch sử: bản đầu của tài liệu này có vài ô `caret1st` = 0,000. Đó là lỗi của chính ví dụ đo
(offset thử không nằm trên ranh giới ký tự, lần gọi lỗi bị `.ok()` nuốt nên không đo gì). Đã sửa
(`unwrap`, offset ở ranh giới) và đo lại; các số trên là số đo thật. Các số "trước khi sửa" ở phần
trên có offset hợp lệ nên không bị ảnh hưởng.

## Còn lại (không sửa vì không phải O(n²))
- Mỗi lần `caret_rect`/`hit_test` tìm tuyến tính trong điểm dừng: ~0,1-0,4 ms ở 100k ký tự cho một
  lần hỏi (O(n) mỗi lần, không bình phương). Ứng dụng soạn thảo hỏi một lần mỗi khung nên ổn;
  nếu sau này cần hỏi hàng nghìn lần mỗi khung thì dùng tìm nhị phân.
- `selection_rects` toàn bộ 100k: ~0,4 ms.
- Chưa đo: văn bản RTL/bidi hỗn hợp (E6b.1), văn bản có span, thời gian bộ nhớ đỉnh.
- Test hồi quy dùng bộ đếm thao tác xác định (`text::caret::tests::table_work_is_linear_in_the_text`:
  ≤ 8 thao tác/ký tự và tỉ lệ ≈ 4 khi gấp 4 lần văn bản), không dùng đồng hồ nên không flaky;
  mô phỏng lại bản O(n²) làm test đỏ (36 triệu thao tác ở 6k ký tự).

## F1: `hit_test` mỗi lần gọi, có RTL/BiDi (đo, "máy này")

`text_bench` nay có thêm văn bản Hebrew, Arabic và BiDi (Hebrew + Latin + số + Arabic) và cột
`hit/call(us)` (thời gian trung bình MỘT lần `hit_test`, 100 điểm rải đều). `hit_test` dựng một `Vec`
ứng viên cho dòng được trúng (cấp phát mỗi lần gọi). Số đo trước khi quyết có sửa không (bản hiện tại,
một dòng không xuống dòng; trung vị của 3 lần chạy; xuống dòng thì dòng ngắn nên 0,3-0,9 us):

| văn bản | 1k ký tự | 10k | 100k |
|---|---|---|---|
| Latin | 3,1 us | 31 us | 690 us |
| Hebrew | 3,0 us | 29 us | 640 us |
| Arabic | 3,1 us | 32 us | 622 us |
| BiDi hỗn hợp | 4,0 us | 37 us | 1181 us |

Thí nghiệm A/B (hai tệp thực thi xen kẽ 3 lần, cùng máy): bản KHÔNG cấp phát `Vec` (hai lượt qua điểm
dừng) nhanh ~1,9x ở Latin/Hebrew 100k (690 -> 368 us) và ~3,2x ở BiDi 100k (1181 -> 372 us), nhưng chậm
hơn ~20% ở 1k-10k (3,1 -> 3,7 us; 30 -> 37 us).

Kết luận: KHÔNG sửa. Một lần gọi tối đa ~1,2 ms ở trường hợp cực đoan (một dòng 100k ký tự, BiDi), còn
~0,03 ms ở 10k, tức < 1 khung (16,7 ms) với mỗi lần di chuột/chạm một lần gọi; chênh lệch tuyệt đối
của việc bỏ `Vec` không đáng kể ở cỡ văn bản thực tế (và còn xấu đi ở văn bản nhỏ). Nếu sau này cần
hỏi hàng nghìn lần mỗi khung, hướng đúng là tìm nhị phân trên điểm dừng (dòng thuần một hướng), không
phải bỏ `Vec`. Số đo là của máy chạy lúc đó (máy dùng chung, dao động theo tải), không phải ngân sách.
