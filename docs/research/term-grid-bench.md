# Bench lưới terminal và bộ nhớ đệm layout chữ (E-PERF-TXT)

Ví dụ: `cargo run --release --example term_grid_bench -- --cpu-only` (`crates/macon-engine/examples/term_grid_bench/`).
Bench đường vẽ trong crate: `cargo test -p macon-engine --release --lib text::bench_draw -- --ignored --nocapture`
(biến `BENCH_FRAMES`, `BENCH_ROWS`). Cả hai dùng chung tải `workload.rs`.
Đây là SỐ ĐO của một máy lúc đang có tải nền, không phải ngân sách.

## Máy và độ nhiễu

- AMD Ryzen 7 5700X (8 nhân, 16 luồng), Windows 11, rustc 1.96.0, `--release`. Font Be Vietnam Pro nhúng
  (có sẵn trong `tests/fonts`), họ `Monospace`, 14 dp, lưới 60 hàng x 200 cột, 120 khung đo (bench trong crate: 60).
- Các agent khác biên dịch trên cùng máy lúc đo, nên thời gian dao động tới 2-3 lần giữa các lần chạy
  (xem cột "min .. max"). Mỗi ô chạy 3 lần; tỉ lệ so sánh dùng GIÁ TRỊ NHỎ NHẤT của trung vị khung trong 3 lần
  (ít nhiễu nhất). Số lần shape (đếm) thì tất định, không nhiễu.
- Không đo được cấp phát bộ nhớ: `unsafe_code = forbid` cấm cài bộ cấp phát đếm. Số lần shape là chỉ số thay thế.
- Phần GPU của ví dụ (`OffscreenRenderer::render`, `Diagnostics`) chỉ biên dịch, CHƯA chạy ở đây (cổng GPU do PM giữ).

## Tải

Bốn chế độ dựng khung: `rows` (1 primitive mỗi hàng), `runs` (4 primitive khác màu mỗi hàng, giống `Seg` của app),
`cells` (1 primitive mỗi ô: 12000 primitive), `spans` (1 primitive mỗi hàng, 4 span khác màu).
Ba kịch bản: `steady` (khung giống nhau), `scroll` (mỗi khung dời một hàng), `churn` (mọi hàng đổi).
Khung 0 là khởi động, không tính vào trung vị; "khung đầu" là số lần shape của khung 0.
Hàng gồm các từ ngẫu nhiên (tất định) từ một từ vựng nhỏ, nên các hàng khác nhau nhưng số ký tự phân biệt ở chế độ `cells`
nhỏ (khoảng 60).

## Đường CPU công khai (`TextSystem::layout_text`, scale 1)

Mỗi khung gọi `layout_text` cho từng primitive (API công khai chỉ dàn ở scale 1).

| chế độ | kịch bản | primitive/khung | shape/khung trước | ms trung vị trước (min .. max) | ms p95 trước (min .. max) |
|---|---|---:|---:|---:|---:|
| rows | steady | 60 | 0 (khung đầu 60) | 0.011 .. 0.021 | 0.019 .. 0.023 |
| rows | scroll | 60 | 1 (khung đầu 60) | 0.095 .. 0.183 | 0.162 .. 0.224 |
| rows | churn | 60 | 60 (khung đầu 60) | 4.456 .. 8.239 | 6.829 .. 10.423 |
| runs | steady | 240 | 240 (khung đầu 240) | 5.197 .. 7.557 | 6.986 .. 12.600 |
| runs | scroll | 240 | 240 (khung đầu 240) | 5.167 .. 7.533 | 8.292 .. 14.585 |
| runs | churn | 240 | 240 (khung đầu 240) | 5.323 .. 7.874 | 6.777 .. 12.501 |
| cells | steady | 12000 | 463 (khung đầu 516) | 4.603 .. 11.627 | 5.439 .. 32.408 |
| cells | scroll | 12000 | 467 (khung đầu 516) | 4.674 .. 11.701 | 6.339 .. 26.047 |
| cells | churn | 12000 | 449 (khung đầu 516) | 4.874 .. 10.396 | 8.082 .. 31.072 |
| spans | steady | 60 | 0 (khung đầu 60) | 0.017 .. 0.033 | 0.025 .. 0.054 |
| spans | scroll | 60 | 1 (khung đầu 60) | 0.108 .. 0.238 | 0.166 .. 0.443 |
| spans | churn | 60 | 60 (khung đầu 60) | 5.614 .. 11.941 | 8.939 .. 27.770 |

## Đường vẽ (`spans_for_draw` + `layout_spans`, đúng như bộ vẽ GPU gọi), scale 1 và 1,5

Gồm cả `placed_glyphs` (cấp phát `Vec` glyph mỗi lần) và `report_of`, nên đắt hơn `layout_text` ở trạng thái trúng cache.

| scale | chế độ | kịch bản | primitive/khung | shape/khung trước | ms trung vị trước (min .. max) | ms p95 trước (min .. max) |
|---|---|---|---:|---:|---:|---:|
| 1 | rows | steady | 60 | 0 (khung đầu 60) | 0.285 .. 0.496 | 0.391 .. 3.151 |
| 1 | rows | scroll | 60 | 1 (khung đầu 60) | 0.390 .. 0.594 | 0.618 .. 1.122 |
| 1 | rows | churn | 60 | 60 (khung đầu 60) | 5.775 .. 12.536 | 8.621 .. 34.325 |
| 1 | runs | steady | 240 | 240 (khung đầu 240) | 6.637 .. 14.593 | 11.458 .. 29.168 |
| 1 | runs | scroll | 240 | 240 (khung đầu 240) | 6.997 .. 18.318 | 10.262 .. 48.411 |
| 1 | runs | churn | 240 | 240 (khung đầu 240) | 6.276 .. 15.793 | 10.417 .. 61.551 |
| 1 | cells | steady | 12000 | 463 (khung đầu 517) | 7.125 .. 17.079 | 11.925 .. 46.047 |
| 1 | cells | scroll | 12000 | 468 (khung đầu 517) | 7.680 .. 16.579 | 11.814 .. 46.889 |
| 1 | cells | churn | 12000 | 450 (khung đầu 517) | 6.890 .. 16.054 | 11.563 .. 28.348 |
| 1 | spans | steady | 60 | 0 (khung đầu 60) | 0.296 .. 0.471 | 0.483 .. 0.653 |
| 1 | spans | scroll | 60 | 1 (khung đầu 60) | 0.384 .. 0.730 | 0.472 .. 2.678 |
| 1 | spans | churn | 60 | 60 (khung đầu 60) | 5.150 .. 13.883 | 5.985 .. 44.997 |
| 1.5 | rows | steady | 60 | 0 (khung đầu 60) | 0.280 .. 0.459 | 0.300 .. 0.875 |
| 1.5 | rows | scroll | 60 | 1 (khung đầu 60) | 0.377 .. 0.684 | 0.478 .. 2.780 |
| 1.5 | rows | churn | 60 | 60 (khung đầu 60) | 5.055 .. 14.682 | 7.633 .. 54.446 |
| 1.5 | runs | steady | 240 | 240 (khung đầu 240) | 6.043 .. 14.846 | 9.311 .. 35.669 |
| 1.5 | runs | scroll | 240 | 240 (khung đầu 240) | 5.814 .. 15.887 | 8.309 .. 30.456 |
| 1.5 | runs | churn | 240 | 240 (khung đầu 240) | 5.502 .. 16.367 | 8.264 .. 37.393 |
| 1.5 | cells | steady | 12000 | 463 (khung đầu 517) | 6.712 .. 15.757 | 8.320 .. 51.138 |
| 1.5 | cells | scroll | 12000 | 468 (khung đầu 517) | 6.743 .. 16.263 | 10.577 .. 57.834 |
| 1.5 | cells | churn | 12000 | 450 (khung đầu 517) | 6.592 .. 14.411 | 10.373 .. 40.782 |
| 1.5 | spans | steady | 60 | 0 (khung đầu 60) | 0.312 .. 0.513 | 0.447 .. 0.713 |
| 1.5 | spans | scroll | 60 | 1 (khung đầu 60) | 0.410 .. 0.739 | 0.541 .. 0.871 |
| 1.5 | spans | churn | 60 | 60 (khung đầu 60) | 5.223 .. 11.561 | 7.154 .. 15.669 |

## 1000 chuỗi khác nhau (40 ký tự), hai lượt `measure`

Lượt hai không được shape lại nếu cache đủ lớn.

| lượt | shape trước | tổng ms trước (min .. max) |
|---|---:|---:|
| 1 | 1000 | 19.450 .. 46.690 |
| 2 | 1000 | 18.290 .. 52.510 |

## Phụ lục: 100 hàng (vượt sức chứa 64 mục của cache cũ)

| chế độ | kịch bản | primitive/khung | shape/khung trước | ms trung vị trước (min .. max) | ms p95 trước (min .. max) |
|---|---|---:|---:|---:|---:|
| rows | steady | 100 | 100 (khung đầu 100) | 8.644 .. 22.426 | 14.405 .. 45.847 |
| rows | scroll | 100 | 100 (khung đầu 100) | 7.800 .. 20.293 | 16.968 .. 58.880 |
| rows | churn | 100 | 100 (khung đầu 100) | 7.454 .. 21.369 | 9.832 .. 45.358 |
| runs | steady | 400 | 400 (khung đầu 400) | 8.700 .. 26.636 | 9.495 .. 76.084 |
| runs | scroll | 400 | 400 (khung đầu 400) | 9.019 .. 23.449 | 14.331 .. 39.970 |
| runs | churn | 400 | 400 (khung đầu 400) | 9.044 .. 26.864 | 24.074 .. 235.111 |
| cells | steady | 20000 | 770 (khung đầu 829) | 7.977 .. 19.475 | 16.657 .. 52.332 |
| cells | scroll | 20000 | 773 (khung đầu 829) | 8.213 .. 21.299 | 19.250 .. 66.280 |
| cells | churn | 20000 | 745 (khung đầu 829) | 7.732 .. 21.881 | 15.592 .. 59.796 |
| spans | steady | 100 | 100 (khung đầu 100) | 7.955 .. 25.488 | 10.389 .. 59.905 |
| spans | scroll | 100 | 100 (khung đầu 100) | 7.827 .. 24.610 | 12.240 .. 45.928 |
| spans | churn | 100 | 100 (khung đầu 100) | 8.165 .. 21.791 | 17.530 .. 48.573 |

## Nhận xét baseline (pha A, cache cũ: `Vec` tuyến tính, 64 mục)

- `rows`/`spans` ở 60 hàng vừa khít 64 mục nên `steady` đã không shape lại (0 shape/khung); vượt 64 hàng (phụ lục 100 hàng)
  hoặc `runs` (240 khoá) thì cache bị quét vòng (LRU gặp truy cập tuần tự lặp lại): MỌI khung shape lại toàn bộ, kể cả `steady`.
- `runs steady`: 240 shape/khung, khoảng 5-7 ms/khung ở đường công khai (130-180 µs/shape tính cả quét cache).
- `cells`: khoảng 450-470 shape/khung dù chỉ khoảng 60 ký tự phân biệt (cache 64 mục nhỏ hơn số khoá thật gồm cả ký tự lẻ).
- Ở trạng thái trúng cache, đường vẽ (khoảng 0,3 ms/khung ở 60 hàng) đắt gấp 15-25 lần đường `layout_text` (0,011-0,02 ms):
  phần chênh là `spans.to_vec()`, `report_of` tính lại và `placed_glyphs` cấp phát `Vec` glyph, cộng khoá cấp phát chuỗi mỗi lần tra.
