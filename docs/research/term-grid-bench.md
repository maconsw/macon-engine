# Bench lưới terminal và bộ nhớ đệm layout chữ (E-PERF-TXT)

Ví dụ: `cargo run --release --example term_grid_bench -- --cpu-only` (`crates/macon-engine/examples/term_grid_bench/`).
Bench đường vẽ trong crate: `cargo test -p macon-engine --release --lib text::bench_draw -- --ignored --nocapture`
(biến `BENCH_FRAMES`, `BENCH_ROWS`). Cả hai dùng chung tải `workload.rs`.
Đây là SỐ ĐO của một máy; trước và sau đo bằng cùng bench, cùng máy. Không phải ngân sách.

## Máy và độ nhiễu

- AMD Ryzen 7 5700X (8 nhân, 16 luồng), Windows 11, rustc 1.96.0, `--release`. Font Be Vietnam Pro nhúng
  (có sẵn trong `tests/fonts`), họ `Monospace`, 14 dp, lưới 60 hàng x 200 cột, 120 khung đo (bench trong crate: 60).
- Các agent khác biên dịch trên cùng máy lúc đo, nên thời gian dao động tới 2-3 lần giữa các lần chạy
  (xem cột "min .. max"). Mỗi ô chạy 6 lần (cả trước và sau, xen kẽ; nửa đầu của "trước" đo lúc máy bận hơn); tỉ lệ so sánh dùng GIÁ TRỊ
  NHỎ NHẤT của trung vị khung trong các lần chạy (ít nhiễu nhất). Số lần shape (đếm) thì tất định, không nhiễu.
- Không đo được cấp phát bộ nhớ: `unsafe_code = forbid` cấm cài bộ cấp phát đếm. Số lần shape là chỉ số thay thế.
- Phần GPU của ví dụ (`OffscreenRenderer::render`, `Diagnostics`) không chạy ở các bảng đo CPU trên đây; số đo GPU thật nằm ở mục "Đo chính thức `churn` trên GPU thật".

## Tải

Bốn chế độ dựng khung: `rows` (1 primitive mỗi hàng), `runs` (4 primitive khác màu mỗi hàng, giống `Seg` của app),
`cells` (1 primitive mỗi ô: 12000 primitive), `spans` (1 primitive mỗi hàng, 4 span khác màu).
Bốn kịch bản: `steady` (khung giống nhau), `scroll` (mỗi khung dời một hàng), `churn` (mọi hàng đổi),
`partial` (mỗi khung đổi 10% số hàng, như màn hình có vài dòng cập nhật).
Khung 0 là khởi động, không tính vào trung vị; "khung đầu" là số lần shape của khung 0.
Hàng gồm các từ ngẫu nhiên (tất định) từ một từ vựng nhỏ, nên các hàng khác nhau nhưng số ký tự phân biệt ở chế độ `cells`
nhỏ (khoảng 60).

## Đường CPU công khai (`TextSystem::layout_text`, scale 1)

Mỗi khung gọi `layout_text` cho từng primitive (API công khai chỉ dàn ở scale 1).

| chế độ | kịch bản | primitive/khung | shape/khung trước | shape/khung sau | ms trung vị trước (min .. max) | ms trung vị sau (min .. max) | tỉ lệ min trước/sau |
|---|---|---:|---:|---:|---:|---:|---:|
| rows | steady | 60 | 0 (khung đầu 60) | 0 (khung đầu 60) | 0.011 .. 0.023 | 0.006 | 1.8x |
| rows | scroll | 60 | 1 (khung đầu 60) | 1 (khung đầu 60) | 0.088 .. 0.215 | 0.090 .. 0.094 | 1.0x |
| rows | churn | 60 | 60 (khung đầu 60) | 60 (khung đầu 60) | 4.236 .. 8.890 | 4.442 .. 4.706 | 1.0x |
| rows | partial | 60 | 6 (khung đầu 60) | 6 (khung đầu 60) | 0.447 .. 0.529 | 0.502 .. 0.558 | 0.9x |
| runs | steady | 240 | 240 (khung đầu 240) | 0 (khung đầu 240) | 4.985 .. 8.240 | 0.019 .. 0.021 | 262.4x |
| runs | scroll | 240 | 240 (khung đầu 240) | 4 (khung đầu 240) | 4.934 .. 8.704 | 0.118 .. 0.130 | 41.8x |
| runs | churn | 240 | 240 (khung đầu 240) | 240 (khung đầu 240) | 5.087 .. 10.550 | 5.360 .. 5.631 | 0.9x |
| runs | partial | 240 | 240 (khung đầu 240) | 24 (khung đầu 240) | 5.016 .. 9.795 | 0.591 .. 0.609 | 8.5x |
| cells | steady | 12000 | 463 (khung đầu 516) | 0 (khung đầu 72) | 4.493 .. 7.664 | 0.851 .. 0.883 | 5.3x |
| cells | scroll | 12000 | 467 (khung đầu 516) | 0 (khung đầu 72) | 4.527 .. 5.992 | 0.845 .. 0.878 | 5.4x |
| cells | churn | 12000 | 449 (khung đầu 516) | 0 (khung đầu 72) | 4.501 .. 8.017 | 0.836 .. 0.915 | 5.4x |
| cells | partial | 12000 | 452 (khung đầu 501) | 0 (khung đầu 72) | 4.528 .. 8.713 | 0.841 .. 0.886 | 5.4x |
| spans | steady | 60 | 0 (khung đầu 60) | 0 (khung đầu 60) | 0.016 .. 0.032 | 0.011 .. 0.015 | 1.5x |
| spans | scroll | 60 | 1 (khung đầu 60) | 1 (khung đầu 60) | 0.097 .. 0.211 | 0.098 .. 0.138 | 1.0x |
| spans | churn | 60 | 60 (khung đầu 60) | 60 (khung đầu 60) | 4.574 .. 11.413 | 4.671 .. 5.044 | 1.0x |
| spans | partial | 60 | 6 (khung đầu 60) | 6 (khung đầu 60) | 0.484 .. 1.197 | 0.537 .. 0.571 | 0.9x |

## Đường vẽ (`spans_for_draw` + `layout_spans`, đúng như bộ vẽ GPU gọi), scale 1 và 1,5

Gồm cả việc lấy glyph đã dàn (`placed_glyphs`) và báo cáo glyph, nên khác `layout_text`. Cột "trước" là mã cũ: `placed_glyphs` cấp phát một `Vec` glyph mới mỗi lần và `layout_spans` gọi lại `report_of` mỗi lần, kể cả khi bố cục trúng cache. Cột "sau" là mã mới: glyph được dựng một lần (`OnceLock`, lười) rồi dùng lại qua `Arc`, và báo cáo lấy từ `layout.report` đã tính lúc chèn; trúng cache thì không cấp phát `Vec` và không tính lại báo cáo (lần đầu của mỗi bố cục vẫn dựng glyph). Vì vậy tỉ lệ `steady` ở bảng này cao hơn bảng đường công khai.

| scale | chế độ | kịch bản | primitive/khung | shape/khung trước | shape/khung sau | ms trung vị trước (min .. max) | ms trung vị sau (min .. max) | tỉ lệ min trước/sau |
|---|---|---|---:|---:|---:|---:|---:|---:|
| 1 | rows | steady | 60 | 0 (khung đầu 60) | 0 (khung đầu 60) | 0.266 .. 0.440 | 0.007 | 38.0x |
| 1 | rows | scroll | 60 | 1 (khung đầu 60) | 1 (khung đầu 60) | 0.354 .. 0.713 | 0.102 .. 0.109 | 3.5x |
| 1 | rows | churn | 60 | 60 (khung đầu 60) | 60 (khung đầu 60) | 4.743 .. 12.498 | 4.926 .. 5.228 | 1.0x |
| 1 | rows | partial | 60 | 6 (khung đầu 60) | 6 (khung đầu 60) | 0.733 .. 1.791 | 0.559 .. 0.577 | 1.3x |
| 1 | runs | steady | 240 | 240 (khung đầu 240) | 0 (khung đầu 240) | 5.398 .. 13.814 | 0.023 .. 0.024 | 234.7x |
| 1 | runs | scroll | 240 | 240 (khung đầu 240) | 4 (khung đầu 240) | 5.441 .. 15.250 | 0.133 .. 0.142 | 40.9x |
| 1 | runs | churn | 240 | 240 (khung đầu 240) | 240 (khung đầu 240) | 5.414 .. 13.452 | 5.835 .. 6.059 | 0.9x |
| 1 | runs | partial | 240 | 240 (khung đầu 240) | 24 (khung đầu 240) | 5.479 .. 11.192 | 0.674 .. 0.884 | 8.1x |
| 1 | cells | steady | 12000 | 463 (khung đầu 517) | 0 (khung đầu 73) | 6.657 .. 15.376 | 0.904 .. 0.932 | 7.4x |
| 1 | cells | scroll | 12000 | 468 (khung đầu 517) | 0 (khung đầu 73) | 6.719 .. 14.985 | 0.901 .. 1.135 | 7.5x |
| 1 | cells | churn | 12000 | 450 (khung đầu 517) | 0 (khung đầu 73) | 6.630 .. 15.271 | 0.902 .. 1.082 | 7.4x |
| 1 | cells | partial | 12000 | 449 (khung đầu 502) | 0 (khung đầu 73) | 6.668 .. 15.986 | 0.903 .. 0.991 | 7.4x |
| 1 | spans | steady | 60 | 0 (khung đầu 60) | 0 (khung đầu 60) | 0.294 .. 0.504 | 0.014 .. 0.023 | 21.0x |
| 1 | spans | scroll | 60 | 1 (khung đầu 60) | 1 (khung đầu 60) | 0.384 .. 0.723 | 0.110 .. 0.216 | 3.5x |
| 1 | spans | churn | 60 | 60 (khung đầu 60) | 60 (khung đầu 60) | 4.772 .. 11.801 | 5.231 .. 6.487 | 0.9x |
| 1 | spans | partial | 60 | 6 (khung đầu 60) | 6 (khung đầu 60) | 0.784 .. 1.514 | 0.606 .. 0.827 | 1.3x |
| 1.5 | rows | steady | 60 | 0 (khung đầu 60) | 0 (khung đầu 60) | 0.268 .. 0.299 | 0.007 .. 0.009 | 38.3x |
| 1.5 | rows | scroll | 60 | 1 (khung đầu 60) | 1 (khung đầu 60) | 0.351 .. 0.532 | 0.097 .. 0.102 | 3.6x |
| 1.5 | rows | churn | 60 | 60 (khung đầu 60) | 60 (khung đầu 60) | 4.427 .. 10.471 | 4.913 .. 5.968 | 0.9x |
| 1.5 | rows | partial | 60 | 6 (khung đầu 60) | 6 (khung đầu 60) | 0.716 .. 1.583 | 0.567 .. 0.625 | 1.3x |
| 1.5 | runs | steady | 240 | 240 (khung đầu 240) | 0 (khung đầu 240) | 5.290 .. 13.098 | 0.023 .. 0.024 | 230.0x |
| 1.5 | runs | scroll | 240 | 240 (khung đầu 240) | 4 (khung đầu 240) | 5.591 .. 12.594 | 0.134 .. 0.159 | 41.7x |
| 1.5 | runs | churn | 240 | 240 (khung đầu 240) | 240 (khung đầu 240) | 5.368 .. 14.046 | 5.796 .. 8.997 | 0.9x |
| 1.5 | runs | partial | 240 | 240 (khung đầu 240) | 24 (khung đầu 240) | 5.313 .. 12.850 | 0.670 .. 1.342 | 7.9x |
| 1.5 | cells | steady | 12000 | 463 (khung đầu 517) | 0 (khung đầu 73) | 6.722 .. 15.844 | 0.905 .. 1.201 | 7.4x |
| 1.5 | cells | scroll | 12000 | 468 (khung đầu 517) | 0 (khung đầu 73) | 6.764 .. 14.480 | 0.903 .. 1.001 | 7.5x |
| 1.5 | cells | churn | 12000 | 450 (khung đầu 517) | 0 (khung đầu 73) | 6.650 .. 14.864 | 0.899 .. 0.992 | 7.4x |
| 1.5 | cells | partial | 12000 | 449 (khung đầu 502) | 0 (khung đầu 73) | 6.695 .. 14.481 | 0.897 .. 0.950 | 7.5x |
| 1.5 | spans | steady | 60 | 0 (khung đầu 60) | 0 (khung đầu 60) | 0.298 .. 0.433 | 0.014 | 21.3x |
| 1.5 | spans | scroll | 60 | 1 (khung đầu 60) | 1 (khung đầu 60) | 0.401 .. 0.590 | 0.111 .. 0.171 | 3.6x |
| 1.5 | spans | churn | 60 | 60 (khung đầu 60) | 60 (khung đầu 60) | 4.773 .. 11.054 | 5.248 .. 6.839 | 0.9x |
| 1.5 | spans | partial | 60 | 6 (khung đầu 60) | 6 (khung đầu 60) | 0.782 .. 1.789 | 0.595 .. 0.625 | 1.3x |

## 1000 chuỗi khác nhau (40 ký tự), hai lượt `measure`

Lượt hai không được shape lại nếu cache đủ lớn.

| lượt | shape trước | tổng ms trước (min .. max) | shape sau | tổng ms sau (min .. max) | tỉ lệ min trước/sau |
|---|---:|---:|---:|---:|---:|
| 1 | 1000 | 18.260 .. 42.820 | 1000 | 20.910 .. 28.250 | 0.9x |
| 2 | 1000 | 17.680 .. 48.490 | 0 | 0.120 .. 0.220 | 147.3x |

## Phụ lục: 100 hàng (vượt sức chứa 64 mục của cache cũ)

| chế độ | kịch bản | primitive/khung | shape/khung trước | shape/khung sau | ms trung vị trước (min .. max) | ms trung vị sau (min .. max) | tỉ lệ min trước/sau |
|---|---|---:|---:|---:|---:|---:|---:|
| rows | steady | 100 | 100 (khung đầu 100) | 0 (khung đầu 100) | 6.855 .. 14.935 | 0.010 .. 0.011 | 685.5x |
| rows | scroll | 100 | 100 (khung đầu 100) | 1 (khung đầu 100) | 6.950 .. 9.258 | 0.094 .. 0.111 | 73.9x |
| rows | churn | 100 | 100 (khung đầu 100) | 100 (khung đầu 100) | 7.113 .. 17.163 | 7.406 .. 7.858 | 1.0x |
| rows | partial | 100 | 100 (khung đầu 100) | 10 (khung đầu 100) | 6.993 .. 17.126 | 0.794 .. 0.837 | 8.8x |
| runs | steady | 400 | 400 (khung đầu 400) | 0 (khung đầu 400) | 8.284 .. 21.810 | 0.035 .. 0.036 | 236.7x |
| runs | scroll | 400 | 400 (khung đầu 400) | 4 (khung đầu 400) | 8.283 .. 21.706 | 0.129 .. 0.170 | 64.2x |
| runs | churn | 400 | 400 (khung đầu 400) | 400 (khung đầu 400) | 8.265 .. 10.708 | 9.093 .. 9.404 | 0.9x |
| runs | partial | 400 | 400 (khung đầu 400) | 40 (khung đầu 400) | 8.259 .. 10.775 | 0.959 .. 1.038 | 8.6x |
| cells | steady | 20000 | 770 (khung đầu 829) | 0 (khung đầu 72) | 7.611 .. 17.552 | 1.401 .. 1.496 | 5.4x |
| cells | scroll | 20000 | 773 (khung đầu 829) | 0 (khung đầu 72) | 7.566 .. 19.249 | 1.398 .. 1.471 | 5.4x |
| cells | churn | 20000 | 745 (khung đầu 829) | 0 (khung đầu 72) | 7.593 .. 15.932 | 1.404 .. 1.434 | 5.4x |
| cells | partial | 20000 | 778 (khung đầu 876) | 0 (khung đầu 72) | 7.607 .. 17.177 | 1.399 .. 1.474 | 5.4x |
| spans | steady | 100 | 100 (khung đầu 100) | 0 (khung đầu 100) | 7.703 .. 18.087 | 0.019 .. 0.021 | 405.4x |
| spans | scroll | 100 | 100 (khung đầu 100) | 1 (khung đầu 100) | 7.707 .. 18.668 | 0.107 .. 0.137 | 72.0x |
| spans | churn | 100 | 100 (khung đầu 100) | 100 (khung đầu 100) | 7.447 .. 19.396 | 7.941 .. 8.245 | 0.9x |
| spans | partial | 100 | 100 (khung đầu 100) | 10 (khung đầu 100) | 7.521 .. 20.606 | 0.856 .. 0.907 | 8.8x |

## Vách đá 64/65 hàng (chế độ `rows`, `steady`, đường công khai, 60 khung)

Cache cũ chứa 64 mục: 64 hàng trúng 100%, thêm MỘT hàng thì trượt 100% (truy cập tuần tự lặp lại làm LRU loại đúng mục sắp dùng).

| số hàng | ms/khung trước | shape/khung trước | ms/khung sau | shape/khung sau |
|---:|---:|---:|---:|---:|
| 64 | 0.022 | 0 | 0.007 | 0 |
| 65 | 5.220 | 65 | 0.007 | 0 |

## Những gì pha B đổi (không đổi API công khai)

1. `text/cache.rs`: bảng băm (khoá `u64` băm Fx từ chuỗi, cỡ, họ, `max_width`, span, scale) với danh sách nhỏ mỗi ô
   để so sánh đầy đủ khi trùng băm; LRU chính xác bằng danh sách liên kết trong bảng phẳng (tra, chạm, loại cũ nhất đều O(1)).
   Khoá mượn chuỗi và span của người gọi và so sánh với `TextLayout` đã lưu (chuỗi, span, scale nằm sẵn trong đó):
   MỖI LẦN TRA KHÔNG CẤP PHÁT (bản cũ sao chép chuỗi và dựng `Vec` span mỗi lần). Giới hạn kép: 2048 mục và 32 MiB bộ nhớ ước lượng.
2. `layout_spans` dùng `layout.report` sẵn có thay vì `report_of` tính lại, và nhận `&[Span]` (bỏ `spans.to_vec()` mỗi lần vẽ).
3. `TextLayout` giữ glyph đã dàn (`placed_glyphs`) trong `OnceLock` chia sẻ giữa các bản sao: khung sau vẽ lại cùng bố cục
   không dàn lại từng glyph. `layout_spans` trả `Arc<[PlacedGlyph]>` thay `Vec` (kiểu nội bộ `pub(crate)`; bộ vẽ chỉ đổi dòng gọi).
4. Không làm mục tuỳ chọn 3 của kế hoạch (tách màu span khỏi khoá): chế độ `spans` đã không cần, vì màu của span là một phần
   khoá và các hàng giống nhau trúng cache; chỉ khi màu đổi mà chữ không đổi mới trượt (chưa có tải như vậy).
5. Sau đo chính thức: vùng thử 64 mục / 4 MiB và bộ lọc "đã thấy" (mục "Sửa hồi quy `churn`") để chữ dùng một lần chủ yếu xoay vòng ở vùng thử thay vì xáo vùng chính (vùng chính không được bảo đảm nguyên vẹn, điều kiện ở mục "Cách sửa");
   giới hạn tổng không đổi.

## Giới hạn bộ nhớ: lệch khỏi kế hoạch (4 MiB chuỗi)

Kế hoạch đề xuất "4 MiB tổng byte chuỗi" và ước "vài MiB bố cục". Đo cho thấy ước lượng đó thấp hơn thực tế hai bậc độ lớn:
bố cục đã shape (bộ đệm cosmic-text) chiếm khoảng 6 KiB cố định + khoảng 190 B cho mỗi byte chuỗi (mã làm tròn thành 192 B; đo bằng working set tiến
trình khi nạp 1500 chuỗi khác nhau, cache mới, không có rò rỉ ngoài cache): chuỗi 20 byte ~10 KB/mục, 200 byte ~53 KB/mục,
2000 byte ~387 KB/mục. Giới hạn theo "4 MiB chuỗi" sẽ cho phép gần 800 MiB bố cục. Nên giới hạn thứ hai tính BỘ NHỚ ƯỚC LƯỢNG
(`6 KiB + 192 B x độ dài chuỗi + size_of::<Span>() x số span`) và đặt 32 MiB: đủ giữ vài màn hình 100x200 (100 hàng x 53 KB = 5,3 MB mỗi màn, nhân đôi nếu
cả dp lẫn px). Với 2048 mục x 200 byte (không span), giới hạn byte (32 MiB, khoảng 750 mục) chạm trước giới hạn số mục.
Hằng số ghi ở `text/cache.rs`; cần chủ dự án duyệt nếu muốn con số khác. Cache cũ (64 mục) tối đa khoảng 3,4 MB cho hàng 200 ký tự.

### Tái lập cơ sở ước lượng

> Từ R0-MEM (ADR 0017 QĐ-13), bộ đếm của cache tính byte thật theo cấu trúc thay cho `estimated_cost`, và test
> `estimate_basis_working_set_per_layout` được thay bằng `real_counter_vs_working_set` (so bộ đếm mới với RSS trên bộ
> chuỗi Việt/Latin/CJK/emoji). Số đo mới: `docs/research/r0-mem.md`. Phần dưới giữ làm lịch sử.

Test `#[ignore]` đo working set tiến trình (Linux, `VmRSS` ở `/proc/self/status`, đơn vị kB nên không phụ thuộc cỡ trang) cho mỗi
độ dài chuỗi, giữ sống mọi bố cục (không qua cache) và in bảng so với `estimated_cost`. Mỗi trường hợp chạy trong MỘT TIẾN TRÌNH CON
riêng (chính binary test), vì chạy liên tiếp trong cùng tiến trình thì bộ cấp phát giữ lại bộ nhớ của trường hợp trước và làm lệch
trường hợp sau:

```sh
cargo test -p macon-engine --release --lib text::cache_tests::estimate_basis -- --ignored --nocapture
```

Ba lần chạy (máy home1, Linux; chuỗi `"<số> abc def abc def ..."` cắt theo độ dài; ba lần cho số gần như trùng, lệch dưới 1%):

| byte chuỗi | số mục | working set/mục (B) | `estimated_cost` (B) | tỉ lệ đo/ước |
|---:|---:|---:|---:|---:|
| 20 | 1500 | 12.121 | 9.984 | 1,21 |
| 200 | 1500 | 75.658 | 44.544 | 1,70 |
| 2000 | 300 | 709.072 | 390.144 | 1,82 |

Bảng cũ (cùng tiến trình, ba trường hợp liên tiếp) cho 12.039 / 64.558 / 339.722 B, tức 1,21 / 1,45 / 0,87: hai dòng sau thấp hơn thật vì bộ
cấp phát tái dùng bộ nhớ đã trả ở trường hợp trước. Đo lại tách tiến trình cho thấy hệ số theo byte chuỗi gần 350 B (không phải 192 B)
ở chuỗi 200 và 2000 byte, và `estimated_cost` đánh giá THẤP khoảng 1,7-1,8 lần ở chuỗi dài. Ước lượng vẫn đúng bậc độ lớn (đo/ước trong
khoảng 1,2-1,8), nhưng trần 32 MiB tương ứng khoảng 55-60 MiB bộ nhớ thật cho chuỗi dài; chưa đổi hằng số (cần chủ dự án duyệt, xem trên).
Độ không chắc còn lại: hệ số phụ thuộc nội dung chuỗi (số từ, số run); RSS làm tròn theo trang (không đáng kể khi chia cho 300-1500 mục);
bộ cấp phát có thể giữ chỗ thừa. Giới hạn 32 MiB là trần của bộ đếm ước lượng, không phải bảo đảm RSS. Bộ đếm cộng độ dài chuỗi và số span
(`size_of::<Span>()` mỗi span; bảng trên đo bố cục không span nên không đổi); glyph đã dàn (`placed`, dựng lười
sau khi chèn) và điểm dừng caret (`stops`) không tính vào, và chưa có số đo cho tải nhiều span hoặc bố cục đã
vẽ: với những tải đó RSS thật có thể vượt thêm so với 55-60 MiB nói trên.

## Đối chiếu ngưỡng nghiệm thu của kế hoạch (đường CPU, không GPU)

| ngưỡng | kết quả |
|---|---|
| `steady`, chế độ `rows`/`runs` (và `spans`), 0 shape/khung sau khung khởi động, scale 1 và 1,5 | ĐẠT: 0 shape/khung ở cả hai đường (cột "shape/khung sau"), cả 60 lẫn 100 hàng |
| `scroll`: shape/khung <= số run của một hàng | ĐẠT: `rows`/`spans` 1, `runs` 4 |
| đổi 10% số hàng (`partial`) chỉ shape lại phần đổi | ĐẠT: 6/60 hàng (`rows`), 24/240 run (`runs`), 10/100 hàng |
| thời gian CPU phần chữ ở `steady` giảm >= 4 lần | ĐẠT ở đường vẽ (bảng đường vẽ): `rows` 38 lần, `runs` 230 lần, `spans` 21 lần, `cells` 7 lần; ĐẠT ở đường công khai `runs` (hàng trăm lần) và `cells` (5,3-5,4 lần); KHÔNG ở đường công khai `rows`/`spans` (1,5-1,8 lần): 60 hàng vừa 64 mục nên cache cũ đã trúng, chỉ còn 6-20 us/khung, không còn gì để giảm |
| không còn vách đá 64/65 hàng | ĐẠT cho đúng kịch bản 64/65 hàng ở chuỗi cỡ hàng terminal (bảng trên). Giới hạn chỉ dời lên sức chứa mới (khoảng 750 mục cho chuỗi 200 byte, khoảng 10 cho chuỗi gần 16 KiB; `docs/SDK.md` mục 7): tập làm việc duyệt tuần tự vượt sức chứa không có bảo đảm trúng và về lâu dài có thể shape lại gần như mọi lần |
| `churn` không tệ đi | ĐẠT sau khi sửa (vùng thử, mục "Sửa hồi quy `churn`"): sau/trước theo trung vị qua lượt là 0,98-1,02 ở đường GPU scale 1 và 1,5, 1,00-1,02 ở scale 2 (15 lượt), 0,99-1,03 ở đường CPU công khai: không phân biệt được ở ngưỡng 5%. Bản trước khi sửa HỒI QUY 5-14% (mục "Đo chính thức `churn` trên GPU thật", giữ làm lịch sử). Số thô từng lượt, lệnh, commit hai bên và máy đo: [term-grid-bench-raw.md](term-grid-bench-raw.md) (mục 1 và 2 cho bản sửa, mục 3 cho bản trước khi sửa) |
| chế độ 3 (từng ô) > 8 ms/khung thì mở E-GRID | `cells` còn 0,8 ms (đường công khai) và 0,9 ms (đường vẽ) CPU phần chữ ở 12000 ô: DƯỚI ngưỡng, không cần E-GRID về mặt chữ (chưa tính phần bộ vẽ GPU, cần PM chạy) |

## Đo chính thức `churn` trên GPU thật (trước/sau)

Mục này là số đo của bản TRƯỚC KHI SỬA (commit `1c31595`, LRU một vùng), giữ làm lịch sử; nguyên nhân và số đo sau khi sửa ở mục "Sửa hồi quy `churn`" bên dưới.

Đo ngày 2026-12-13 bằng script chạy GPU của chủ dự án (một tiến trình mỗi lần, `CARGO_BUILD_JOBS=2`, `--release`; script và log biên dịch nằm ngoài repo, số liệu thô và cách tái tạo ở [term-grid-bench-raw.md](term-grid-bench-raw.md)). Máy dev: AMD Ryzen 7 5700X, Windows 11, adapter
NVIDIA GeForce RTX 5060 (wgpu, driver 32.0.16.1088), rustc 1.96.0. Số thô từng lượt: [term-grid-bench-raw.md](term-grid-bench-raw.md), mục 3.
- "Trước" = cây của nhánh này nhưng mô-đun `text` và `gpu/text_render.rs` lấy lại từ commit `0d18227` (cache cũ 64 mục); "sau" = nhánh này. Cùng
  mã ví dụ `term_grid_bench`, hai bản `--release` dựng riêng và giữ nguyên.
- Mỗi lượt: `--modes rows,runs,spans --scenarios churn --scale S` (lưới 60x200, 120 khung đo, font nhúng), S = 1, 1,5, 2. 9 lượt, xen kẽ trước/sau
  (lượt lẻ trước rồi sau, lượt chẵn ngược lại). Mỗi số bên dưới là trung vị khung của một lượt; cột là min / trung vị / p95 qua 9 lượt.
- "Sau" có 1-2 lượt nhiễu cao không rõ nguyên nhân (p95 qua lượt tới 14-27 ms ở đường GPU, 8-9 ms ở đường CPU), "trước" gần như không; kết luận dựa
  vào trung vị qua lượt và giá trị nhỏ nhất, không dựa vào p95. Đường CPU lấy từ lượt scale 1 (không phụ thuộc scale).
- Quy ước kết luận: sau chậm hơn trước quá 5% ở trung vị qua lượt thì ghi là HỒI QUY; trong 5% thì "không phân biệt được ở ngưỡng 5%".

| đường | scale | chế độ | trước min / trung vị / p95 (ms) | sau min / trung vị / p95 (ms) | sau/trước (trung vị) | sau/trước (min) | kết luận |
|---|---|---|---|---|---:|---:|---|
| GPU | 1 | rows | 8,841 / 9,259 / 9,776 | 9,242 / 9,768 / 14,719 | 1,055 | 1,045 | hồi quy |
| GPU | 1 | runs | 9,871 / 9,924 / 10,752 | 10,245 / 10,817 / 15,313 | 1,090 | 1,038 | hồi quy |
| GPU | 1 | spans | 9,488 / 9,562 / 10,571 | 9,827 / 10,214 / 14,582 | 1,068 | 1,036 | hồi quy |
| GPU | 1,5 | rows | 11,182 / 11,476 / 13,845 | 11,357 / 11,945 / 17,031 | 1,041 | 1,016 | không phân biệt được ở ngưỡng 5% |
| GPU | 1,5 | runs | 12,005 / 12,215 / 13,001 | 12,447 / 12,910 / 19,639 | 1,057 | 1,037 | hồi quy |
| GPU | 1,5 | spans | 11,691 / 11,840 / 16,522 | 11,951 / 12,472 / 18,583 | 1,053 | 1,022 | hồi quy |
| GPU | 2 | rows | 18,350 / 19,193 / 21,165 | 18,728 / 19,125 / 23,813 | 0,996 | 1,021 | không phân biệt được ở ngưỡng 5% |
| GPU | 2 | runs | 19,420 / 19,926 / 22,120 | 19,643 / 20,059 / 26,691 | 1,007 | 1,011 | không phân biệt được ở ngưỡng 5% |
| GPU | 2 | spans | 19,021 / 19,794 / 20,965 | 19,202 / 20,006 / 24,594 | 1,011 | 1,010 | không phân biệt được ở ngưỡng 5% |
| CPU (`layout_text`) | - | rows | 4,055 / 4,103 / 4,282 | 4,450 / 4,569 / 4,842 | 1,114 | 1,097 | hồi quy |
| CPU (`layout_text`) | - | runs | 4,923 / 4,946 / 5,132 | 5,287 / 5,638 / 8,355 | 1,140 | 1,074 | hồi quy |
| CPU (`layout_text`) | - | spans | 4,329 / 4,434 / 4,518 | 4,700 / 4,936 / 8,808 | 1,113 | 1,086 | hồi quy |

Cùng các lượt: `shape/khung` là 60 (`rows`, `spans`) và 240 (`runs`) ở cả hai bên (đúng như kỳ vọng với `churn`), nên chênh lệch không đến từ số lần
shape mà từ bộ nhớ mà cache giữ lại (đo ở mục "Sửa hồi quy `churn`", không phải sổ sách của bảng băm). Chênh lệch tuyệt đối khoảng 0,4-0,9 ms mỗi khung ở
scale 1 (tức 5-9%). Phép đo 1000 chuỗi khác nhau hai lượt (CPU): lượt 2 trước 17,2 ms/1000 shape, sau 0,16 ms/0 shape (trúng cache); lượt 1 trước
17,8 ms, sau 21,9 ms (trung vị qua 27 lần chạy, +23% ở lượt đầu khi chỉ có chèn). Ở scale 2 việc dựng ảnh chiếm phần lớn khung nên chênh lệch chìm trong nhiễu.

## Sửa hồi quy `churn`: nguyên nhân đo được và vùng thử

Đo ngày 2026-12-13, cùng máy và cách chạy như mục trên (script chạy GPU, `--release`, hai bản dựng riêng, thư mục target riêng cho mỗi bản, kiểm
hai binary khác nhau trước khi đo). "Trước" (B) luôn là cây của nhánh với `crates/macon-engine/src` của `origin/main` (`9b9349a`, cache 64 mục cũ).
Số thô từng lượt của các phép đo dưới đây: [term-grid-bench-raw.md](term-grid-bench-raw.md) (mục 4 cho hai đợt thí nghiệm CPU, mục 1 cho đo chính thức, mục 2 cho đo lại scale 2).

### Phân tích gốc (đường CPU công khai, `churn`, 9 lượt xen kẽ)

Một bản dựng thí nghiệm (không commit) của nhánh trước khi sửa đọc giới hạn cache từ biến môi trường, để đổi MỘT biến mỗi lần với cùng mã:
A = nhánh như cũ (sức chứa 750-2048 mục), A64 = cùng mã nhưng tối đa 64 mục, A256 = 256 mục, AN = cùng mã nhưng không chèn (chỉ băm và tra).
Một lượt trước đó vô tình đo B với chính nó (bản "after" không được dựng lại vì dùng chung thư mục target): sau/trước 0,995-1,023, tức nhiễu
trung vị khoảng ±2%.

| chế độ | A/B | A64/B | A256/B | AN/B |
|---|---:|---:|---:|---:|
| rows | 1,076 | 0,997 | 1,101 | 1,062 |
| runs | 1,075 | 0,979 | 1,079 | 0,915 |
| spans | 1,068 | 0,983 | 1,028 | 0,973 |

(trung vị qua lượt của trung vị khung). A64 có ĐÚNG mã của A (băm khoá, tra bảng, chèn, loại, kế toán byte) nhưng không chậm hơn B: chi phí
sổ sách của bảng băm không phải nguyên nhân. Chậm đi theo sức chứa: với `churn`, cache 750-2048 mục giữ khoảng 40-55 MB bố cục không bao giờ
dùng lại; mỗi lần chèn loại một bố cục đã chèn từ hơn 10 khung trước (đã ra khỏi bộ nhớ đệm L3 32 MB của CPU) và bộ cấp phát dùng lại đúng vùng
nhớ nguội đó cho lần shape sau. Cache cũ 64 mục chỉ xoay vòng khoảng 3 MB vẫn còn nóng. Đây là giải thích phù hợp nhất với số đo
(chậm theo sức chứa, không theo mã), không phải số đo trực tiếp: không đếm được số lần trượt bộ nhớ đệm CPU trên máy này. AN dao động (rows 1,06 so với runs 0,92) cho thấy
nhiễu của từng ô còn lớn; kết luận dựa trên việc cả ba chế độ cùng chiều.

### Cách sửa: vùng thử và bộ lọc "đã thấy" (`text/cache.rs`, `ScanResistantCache`)

- Còn chỗ: mục mới vào vùng chính (LRU như cũ), nên lượt hai của 1000 chuỗi và màn hình tĩnh trong sức chứa vẫn trúng hết.
- Đã đầy: chuỗi thấy lần đầu vào vùng thử (LRU, 64 mục, 4 MiB ước lượng, lấy chỗ của mục cũ nhất vùng chính) và được ghi vào bộ lọc bit cố định
  (Bloom hai bit, hai thế hệ 8 KiB, mỗi thế hệ 4096 lần ghi, cấp phát một lần). Trúng ở vùng thử thì lên vùng chính; chuỗi đã thấy mà trượt
  thì vào thẳng vùng chính. Giới hạn 2048 mục / 32 MiB áp cho tổng hai vùng (không đổi). Tất định.
- Với `churn`, sau khi đầy chủ yếu vùng thử 64 mục xoay vòng (giống cache cũ). Vùng chính KHÔNG được bảo đảm không bị chạm:
  (a) một lần, lúc vùng thử lớn lên, nó lấy chỗ của tối đa 64 mục cũ nhất của vùng chính (hoặc phần tương ứng của 4 MiB ước lượng nếu giới hạn byte
  chặn trước), sau đó vùng thử tự loại mục của nó; (b) mỗi chuỗi vào thẳng vùng chính khi đã đầy (chuỗi đã thấy mà bị đẩy khỏi vùng thử, hoặc chuỗi
  chưa từng thấy mà bộ lọc báo nhầm "đã thấy") loại thêm một mục cũ nhất của vùng chính. Xác suất báo nhầm của bộ lọc với khoá chưa từng thấy là
  `(1 - e^(-k n / m))^k` với k = 2 bit, m = 65536 bit, n = 4096 khoá mỗi thế hệ: 1,38% khi một thế hệ đầy, 2,74% khi cả hai thế hệ đầy (`contains`
  hỏi cả hai); test `seen_filter_false_positive_rate_matches_the_documented_bound` kiểm hai con số này với băm thật. Vậy `churn` kéo dài loại
  trung bình 1,4-2,7 mục cũ nhất của vùng chính cho mỗi 100 chuỗi mới (120 khung x 60 chuỗi của lượt đo ở trên: khoảng 100-200 mục), và mục không
  được tra lại trong thời gian dài dần bị thay. Mục được tra mỗi khung luôn ở đầu LRU nên không bị loại theo đường này. Số đo ở các mục bên dưới
  (không chậm hơn cache cũ) đã bao gồm hiệu ứng này, nhưng không đo riêng nó.
- Cái giá: khi đã đầy, màn hình mới có hơn 64 chuỗi khác nhau shape thêm một lần ở lần vẽ thứ hai cho phần không vừa vùng thử (lần vẽ thứ
  ba trúng hết). Cuộn (vài hàng mới mỗi khung) không tốn thêm. Các phương án khác trong đề bài không được chọn vì số đo: băm một lần, không
  sao chép khoá, giảm kế toán đều chỉ đụng phần sổ sách mà A64 cho thấy không đáng kể; nhận vào cache chỉ từ lần thấy thứ hai (cả khi còn chỗ)
  sẽ làm lượt hai của 1000 chuỗi shape lại hết.

### Sau khi sửa: đường CPU, cả kịch bản trúng cache (9 lượt xen kẽ, số thô ở [term-grid-bench-raw.md](term-grid-bench-raw.md), mục 4.2)

| chế độ | `churn` A/B | `churn` N/B | `steady` N/A | `scroll` N/A | `partial` N/A |
|---|---:|---:|---:|---:|---:|
| rows | 1,036 | 1,007 | 0,875 | 0,757 | 1,027 |
| runs | 1,105 | 1,003 | 1,048 | 0,979 | 1,018 |
| spans | 1,045 | 1,019 | 1,083 | 0,977 | 0,991 |

N = bản sửa. Số lần shape mỗi khung của N bằng A ở mọi ô (`steady` 0, `scroll` 1/4/1, `partial` 6/24/6); tỉ lệ thời gian của `steady` là trên
mức 6-22 us/khung nên dao động lớn. Phép đo 1000 chuỗi: lượt 2 vẫn 0,2 ms, 0 shape.

### Sau khi sửa: đo chính thức `churn` trên GPU thật (HEAD `f2f6404`, số thô ở [term-grid-bench-raw.md](term-grid-bench-raw.md), mục 1)

Cùng thiết lập như mục "Đo chính thức" ở trên: `--modes rows,runs,spans --scenarios churn --scale S`, S = 1, 1,5, 2, 9 lượt xen kẽ (lượt lẻ
trước rồi sau, lượt chẵn ngược lại); mỗi số là trung vị khung của một lượt, cột là min / trung vị / p95 qua lượt. Máy bận hơn lúc đo bản cũ
(trung vị của B chậm hơn 18-40% so với bảng trên), nên chỉ so trong cùng bảng.

| đường | scale | chế độ | trước min / trung vị / p95 (ms) | sau min / trung vị / p95 (ms) | sau/trước (trung vị) | sau/trước (min) | kết luận |
|---|---|---|---|---|---:|---:|---|
| GPU | 1 | rows | 11,973 / 12,248 / 13,088 | 11,780 / 12,223 / 12,941 | 0,998 | 0,984 | không phân biệt được ở ngưỡng 5% |
| GPU | 1 | runs | 13,395 / 13,618 / 15,510 | 12,755 / 13,383 / 14,847 | 0,983 | 0,952 | không phân biệt được ở ngưỡng 5% |
| GPU | 1 | spans | 12,540 / 12,879 / 13,937 | 12,837 / 13,121 / 13,891 | 1,019 | 1,024 | không phân biệt được ở ngưỡng 5% |
| GPU | 1,5 | rows | 12,772 / 15,044 / 16,246 | 11,085 / 14,923 / 22,760 | 0,992 | 0,868 | không phân biệt được ở ngưỡng 5% |
| GPU | 1,5 | runs | 12,149 / 16,127 / 19,128 | 11,853 / 16,159 / 21,266 | 1,002 | 0,976 | không phân biệt được ở ngưỡng 5% |
| GPU | 1,5 | spans | 11,642 / 15,627 / 17,995 | 11,688 / 15,814 / 18,729 | 1,012 | 1,004 | không phân biệt được ở ngưỡng 5% |
| GPU | 2 | rows | 18,475 / 22,586 / 26,426 | 18,502 / 24,313 / 26,159 | 1,076 | 1,001 | xem lượt đo lại bên dưới |
| GPU | 2 | runs | 19,727 / 23,944 / 29,324 | 19,196 / 24,888 / 26,468 | 1,039 | 0,973 | xem lượt đo lại bên dưới |
| GPU | 2 | spans | 19,467 / 23,245 / 27,382 | 19,583 / 24,236 / 26,891 | 1,043 | 1,006 | xem lượt đo lại bên dưới |
| CPU (`layout_text`) | - | rows | 5,597 / 5,764 / 7,261 | 4,392 / 5,936 / 8,759 | 1,030 | 0,785 | không phân biệt được ở ngưỡng 5% |
| CPU (`layout_text`) | - | runs | 6,512 / 6,964 / 9,127 | 5,195 / 6,862 / 9,777 | 0,985 | 0,798 | không phân biệt được ở ngưỡng 5% |
| CPU (`layout_text`) | - | spans | 5,931 / 6,488 / 9,051 | 6,137 / 6,526 / 7,409 | 1,006 | 1,035 | không phân biệt được ở ngưỡng 5% |

Ở scale 2 của lượt này, tỉ lệ sau/trước của từng cặp cùng lượt dao động 0,80-1,19 (B tự dao động 18,5-29,3 ms), lớn hơn mọi chênh lệch cần
phân biệt, trong khi ở scale 1 (phần chữ chiếm tỉ trọng lớn nhất của khung) sau không chậm hơn. Nên đo lại riêng scale 2, 15 lượt xen kẽ
(số thô ở [term-grid-bench-raw.md](term-grid-bench-raw.md), mục 2; máy yên hơn):

| đường | scale | chế độ | trước min / trung vị / p95 (ms) | sau min / trung vị / p95 (ms) | sau/trước (trung vị) | sau/trước (min) | kết luận |
|---|---|---|---|---|---:|---:|---|
| GPU | 2 | rows | 21,866 / 22,539 / 23,776 | 21,227 / 22,562 / 24,229 | 1,001 | 0,971 | không phân biệt được ở ngưỡng 5% |
| GPU | 2 | runs | 23,109 / 23,648 / 24,872 | 21,790 / 24,045 / 24,879 | 1,017 | 0,943 | không phân biệt được ở ngưỡng 5% |
| GPU | 2 | spans | 22,632 / 23,071 / 23,924 | 22,672 / 23,456 / 24,452 | 1,017 | 1,002 | không phân biệt được ở ngưỡng 5% |

Còn lại, KHÔNG phải `churn`: lượt 1 của phép đo 1000 chuỗi khác nhau (cache đang lớn dần, chưa loại gì) vẫn chậm hơn bản cũ: trung vị 30,6 ms
so với 26,1 ms (1,17; min 1,39) ở lượt chính thức, 1,15 ở đợt thí nghiệm CPU thứ ba (số thô ở [term-grid-bench-raw.md](term-grid-bench-raw.md), mục 1.4 và 4.2). Đây là chi phí bộ nhớ MỚI (trang lần đầu chạm) của 1000 bố cục
mà cache giữ lại, đổi lấy lượt 2 trúng hết (0,3 ms so với 22,3 ms). Bản cũ giữ 64 mục nên dùng lại vùng nhớ vừa trả. Chi phí chỉ có khi cache
lớn lên lần đầu, tối đa tới giới hạn 32 MiB ước lượng; không tránh được mà vẫn giữ lợi ích lượt 2, trừ khi đổi giới hạn bộ nhớ (cần chủ dự án quyết).

Ghi chú từ spike T1 của app terminal (đo ở máy khác, tải khác): cache 64 mục có "vách đá" (64 hàng trúng 100% ~0,06 ms, 65 hàng
trượt 100% ~23 ms) và dàn chữ đổi 100% mỗi khung tốn ~11,5 ms (`rows`), ~26,6 ms (`runs`), ~44,6 ms (`cells`). Bench này tái hiện đúng
vách đá (bảng trên); phần `churn` vẫn bị chặn bởi chính shaping (khoảng 70-90 us mỗi hàng 200 ký tự, 22 us mỗi run 50 ký tự) mà
bộ nhớ đệm không thể giảm, vì nội dung đổi hết. Muốn giảm tiếp cần cache nhỏ hơn ở mức cosmic-text hoặc đổi cách vẽ (ngoài phạm vi).
