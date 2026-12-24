# Clip bo góc: ngân sách P4 và P5 (WP-CLIP, #287)

Ngưỡng lấy nguyên từ `changes/WP-CLIP.md` mục 8, không đổi. Cảnh: `crates/macon-engine/examples/clip_budget.rs`. Công cụ:
`changes/WP-CLIP-p4p5/measure.py`. Phần 1 commit **trước** khi có số đo nào.

## 1. Đăng ký trước khi đo (2026-12-24)

### 1.1 Chung

- Hai bên cùng một tệp chạy và cùng cảnh, chỉ khác hình clip: **A** = `ClipShape::rounded_rect` bán kính 12 dp, **B** =
  `ClipShape::Rect` cùng vùng, **A'** = A lần nữa (đối chứng).
- 36 vòng, lịch ABBA kèm A' của `changes/WP-MSAA-perf/parse.py`: mỗi vòng hai lần A, hai lần B, hai lần A'. Số của vòng là chênh
  giữa trung bình hai lần A và trung bình hai lần B (và A').
- Quy tắc của clip P2 (`beta-budgets.md` 1.6): trung vị của các chênh và khoảng tin cậy 95 % theo thứ hạng. **ĐẠT** khi cận trên ≤
  ngưỡng; **TRƯỢT** khi cận dưới > ngưỡng (công cụ in "CHƯA ĐẠT"); còn lại **KHÔNG KẾT LUẬN ĐƯỢC**. Khoảng tin cậy của A/A' phải
  nằm trọn trong ± ngưỡng, nếu không thì không kết luận được.
- **Đúng một lượt** mỗi mục, báo số dù kết quả thế nào. Chỉ chạy lại nếu lượt hỏng vì công cụ hay bị dừng trước khi có kết luận,
  và ghi rõ. `--smoke` kiểm cảnh và công cụ, không in số đo.
- Công cụ dừng nếu hai cảnh lệch khối lượng: cùng số primitive, cùng số lượt vẽ (một mỗi clip), một pass, không có lùi, và A nhiều hơn B
  đúng 256 B dữ liệu instance mỗi clip.

### 1.2 P4: `encode_ns`, ngưỡng +10 %

- Cảnh: 200 thẻ 88 × 100 dp (lưới 20 × 10), đích 1920 × 1080, scale 1. Mỗi thẻ là một nhóm clip chứa 10 hình chữ nhật: nền phủ kín
  thẻ, dải tiêu đề và 8 hàng. Chỉ dùng hình màu đặc vì đó là lệnh rẻ để dựng, nên phần thêm của clip chiếm tỉ lệ lớn; thẻ có chữ sẽ
  có mẫu số lớn hơn. Không đo thẻ có chữ.
- Máy: home1, lavapipe, `--release`, mức `Timings`, điều kiện chung ở `beta-budgets.md` 1.2 (ghim lõi 24–27, `LP_NUM_THREADS=4`, chờ
  loadavg < 0,30, cổng độc quyền).
- Một tiến trình vẽ một cảnh: 10 khung khởi động, 30 khung đo, lấy p50. Một lần chạy là 5 tiến trình, lấy trung bình sau khi bỏ số
  nhỏ nhất và số lớn nhất. P2 dùng 31 tiến trình cho ngưỡng 2 %; ngưỡng ở đây rộng gấp năm nên giảm để giữ máy ngắn hơn. Nếu vậy là
  quá ít thì khoảng tin cậy rộng ra và kết quả là không kết luận được, không phải đạt nhầm.
- Chỉ loại vòng có `tải_ngoài` ≥ 1 lõi; cần ≥ 30 vòng còn lại.
- `upload_ns` in kèm để tham khảo (ngưỡng chỉ nói `encode_ns`), không xét.

### 1.3 P5: thời gian GPU thêm, ngưỡng 0,1 ms

- Cảnh: 20 vùng 400 × 300 dp (lưới 5 × 4, chồng nhau, nằm trọn trong đích), scale 1,5, đích 1920 × 1080 px. Mỗi vùng là **một** nhóm
  clip (không lồng) chứa một hình màu đặc phủ kín vùng, tức 5,4 triệu pixel qua mặt nạ mỗi khung. "Thêm" là so với cảnh dùng
  `ClipShape::Rect`.
- Máy: Windows, RTX 5060, `--release`, mức `GpuTimings`. Số là `GpuSample::ns` (timestamp của render pass).
- Một vòng là một tiến trình, một bộ vẽ, sáu khối theo lịch; mỗi khối 30 khung khởi động rồi 120 khung đo, lấy p50. Mẫu ghép với
  khung nguồn theo `attempt_id`; khối có dưới 108 mẫu thì dừng lượt.
- Không loại vòng nào: Windows không có thước đo `tải_ngoài`, nên nhiễu chỉ được canh bằng A/A'. Cần đủ 36 vòng.
- Adapter phải là RTX 5060 và cây phải sạch, nếu không công cụ dừng. `nvidia-smi` trước và sau chỉ để đọc kèm.
- **CHƯA ĐO.** Chỉ PM chạy, khi chủ dự án cho, đúng một dòng:

```sh
python changes/WP-CLIP-p4p5/measure.py p5   # KHÔNG chạy trần: chạy qua công cụ khóa GPU của người đo (giữ gpu.lock, ghi log và GPU_EXIT), một lượt, giới hạn 3600 s
```

Kết quả nằm ở `pm/macon-engine/results/gpu-clip-p5-measure.log`; lượt hợp lệ kết thúc bằng `RUN_DONE` và `GPU_EXIT=0`.

## 2. Kết quả P4 (2026-12-24)

Lượt `clip-p4-measure` trên home1, một lượt duy nhất, `REMOTE_EXIT=0`, mã và công cụ ở `ddf68ead`. Lệnh:
`python3 changes/WP-CLIP-p4p5/measure.py p4 --source ddf68ead95ad71519d5f7c56badba52658489238`.

Ghi chú: commit đăng ký gốc `ddf68ead` (và hash trong lệnh đo ở trên) không được đẩy lên vì một dòng tài liệu chứa đường dẫn máy; `0098bf50` là bản thay thế, cùng mã và công cụ, chỉ khác dòng đó.

| Mã | Trung vị A/B, KTC 95 % | Ngưỡng | A/A', KTC 95 % (phải trong ±10 %) | Vòng dùng (cần ≥ 30) | Kết luận |
|---|---|---:|---|---:|---|
| P4, `encode_ns` | +5,98 %, +5,29..+6,43 % | +10 % | −0,12 %, −0,36..+0,10 % | 36 | **ĐẠT** |

- Clip bo góc thêm 25,1 µs `encode_ns` mỗi khung cho 200 thẻ (KTC 22,3..26,9 µs): 445,9 so với 420,6 µs.
- Không vòng nào bị loại: `tải_ngoài` từ 0.070 đến 0.185 lõi.
- **`upload_ns` không nằm trong ngưỡng nhưng tăng rõ:** 44,2 so với 24,6 µs, +79,75 % (KTC +78,78..+81,26 %), cùng chiều với 51.200 B
  bản ghi clip thêm mỗi khung. Tính sau khi đo, không thuộc đăng ký và không xét: tổng `encode_ns + upload_ns` tăng +10,05 % (KTC
  +9,50..+10,41 %). Ai hiểu P4 là cả hai pha thì **không** được coi là đã đạt.
- Chỉ đúng với thẻ toàn hình màu đặc trên lavapipe; không đo thẻ có chữ, ảnh hay clip lồng.

Điều kiện lượt đo:

```text
p4 smoke=False
source ddf68ead95ad71519d5f7c56badba52658489238
0fa8e5c9765d01514c1c227cba338504c1713e39bd8ba8cc5981ca17ce035997  clip_budget.rs
a360bbf93f52b788fb9a7ab7f81378fa4c4fcc11d012cd08fc67295b57a79992  measure.py
d0cff85b06913ab0e87018e8fbd57892e901d6ca500be35ea30cc6dcb0a34908  clip_budget
LOAD_WAIT=ok
loadavg (0.2861328125, 1.34423828125, 3.9501953125) ghim lõi 24-27
vòng 0 xong, 41 s, tải_ngoài 0.086
vòng 1 xong, 41 s, tải_ngoài 0.073
vòng 2 xong, 41 s, tải_ngoài 0.080
vòng 3 xong, 41 s, tải_ngoài 0.082
vòng 4 xong, 41 s, tải_ngoài 0.185
vòng 5 xong, 41 s, tải_ngoài 0.099
vòng 6 xong, 41 s, tải_ngoài 0.096
vòng 7 xong, 40 s, tải_ngoài 0.088
vòng 8 xong, 41 s, tải_ngoài 0.105
vòng 9 xong, 41 s, tải_ngoài 0.098
vòng 10 xong, 41 s, tải_ngoài 0.080
vòng 11 xong, 40 s, tải_ngoài 0.102
vòng 12 xong, 41 s, tải_ngoài 0.107
vòng 13 xong, 41 s, tải_ngoài 0.081
vòng 14 xong, 41 s, tải_ngoài 0.095
vòng 15 xong, 40 s, tải_ngoài 0.112
vòng 16 xong, 41 s, tải_ngoài 0.094
vòng 17 xong, 41 s, tải_ngoài 0.118
vòng 18 xong, 40 s, tải_ngoài 0.099
vòng 19 xong, 41 s, tải_ngoài 0.070
vòng 20 xong, 41 s, tải_ngoài 0.103
vòng 21 xong, 40 s, tải_ngoài 0.094
vòng 22 xong, 41 s, tải_ngoài 0.087
vòng 23 xong, 41 s, tải_ngoài 0.088
vòng 24 xong, 40 s, tải_ngoài 0.087
vòng 25 xong, 41 s, tải_ngoài 0.120
vòng 26 xong, 40 s, tải_ngoài 0.110
vòng 27 xong, 40 s, tải_ngoài 0.095
vòng 28 xong, 41 s, tải_ngoài 0.096
vòng 29 xong, 40 s, tải_ngoài 0.092
vòng 30 xong, 40 s, tải_ngoài 0.110
vòng 31 xong, 40 s, tải_ngoài 0.091
vòng 32 xong, 40 s, tải_ngoài 0.092
vòng 33 xong, 41 s, tải_ngoài 0.110
vòng 34 xong, 41 s, tải_ngoài 0.140
vòng 35 xong, 40 s, tải_ngoài 0.102
adapter llvmpipe (LLVM 15.0.7, 256 bits)
```

### Số của từng lần chạy

| vòng | lần | tải_ngoài | encode µs | upload µs |
|---:|---|---:|---:|---:|
| 0 | A2.1 | 0.086 | 446.74 | 44.14 |
| 0 | A.1 | 0.086 | 450.14 | 45.10 |
| 0 | B.1 | 0.086 | 430.95 | 24.70 |
| 0 | B.2 | 0.086 | 414.70 | 24.33 |
| 0 | A.2 | 0.086 | 458.85 | 44.34 |
| 0 | A2.2 | 0.086 | 445.92 | 44.70 |
| 1 | A2.1 | 0.073 | 445.26 | 43.89 |
| 1 | B.1 | 0.073 | 411.74 | 24.44 |
| 1 | A.1 | 0.073 | 446.74 | 44.44 |
| 1 | A.2 | 0.073 | 446.05 | 44.25 |
| 1 | B.2 | 0.073 | 424.48 | 24.43 |
| 1 | A2.2 | 0.073 | 446.83 | 44.38 |
| 2 | A.1 | 0.080 | 445.08 | 44.38 |
| 2 | A2.1 | 0.080 | 448.06 | 44.47 |
| 2 | B.1 | 0.080 | 415.97 | 24.56 |
| 2 | B.2 | 0.080 | 426.42 | 24.89 |
| 2 | A2.2 | 0.080 | 445.76 | 43.95 |
| 2 | A.2 | 0.080 | 445.91 | 44.12 |
| 3 | B.1 | 0.082 | 424.89 | 24.16 |
| 3 | A2.1 | 0.082 | 446.02 | 44.31 |
| 3 | A.1 | 0.082 | 443.15 | 43.89 |
| 3 | A.2 | 0.082 | 444.01 | 44.24 |
| 3 | A2.2 | 0.082 | 446.90 | 44.49 |
| 3 | B.2 | 0.082 | 419.46 | 24.84 |
| 4 | A.1 | 0.185 | 446.69 | 44.58 |
| 4 | B.1 | 0.185 | 413.32 | 24.52 |
| 4 | A2.1 | 0.185 | 464.82 | 46.60 |
| 4 | A2.2 | 0.185 | 484.57 | 49.05 |
| 4 | B.2 | 0.185 | 418.63 | 24.18 |
| 4 | A.2 | 0.185 | 447.52 | 44.11 |
| 5 | B.1 | 0.099 | 426.34 | 24.51 |
| 5 | A.1 | 0.099 | 446.72 | 44.24 |
| 5 | A2.1 | 0.099 | 442.87 | 44.22 |
| 5 | A2.2 | 0.099 | 445.64 | 43.95 |
| 5 | A.2 | 0.099 | 445.25 | 43.61 |
| 5 | B.2 | 0.099 | 418.91 | 24.28 |
| 6 | A2.1 | 0.096 | 443.81 | 44.53 |
| 6 | A.1 | 0.096 | 446.47 | 44.02 |
| 6 | B.1 | 0.096 | 417.90 | 24.51 |
| 6 | B.2 | 0.096 | 420.69 | 24.18 |
| 6 | A.2 | 0.096 | 445.64 | 44.29 |
| 6 | A2.2 | 0.096 | 446.71 | 44.26 |
| 7 | A2.1 | 0.088 | 443.90 | 44.81 |
| 7 | B.1 | 0.088 | 421.51 | 24.86 |
| 7 | A.1 | 0.088 | 445.07 | 44.16 |
| 7 | A.2 | 0.088 | 444.04 | 44.57 |
| 7 | B.2 | 0.088 | 417.42 | 24.54 |
| 7 | A2.2 | 0.088 | 448.71 | 44.11 |
| 8 | A.1 | 0.105 | 447.87 | 44.52 |
| 8 | A2.1 | 0.105 | 448.56 | 44.93 |
| 8 | B.1 | 0.105 | 418.41 | 24.23 |
| 8 | B.2 | 0.105 | 423.17 | 24.34 |
| 8 | A2.2 | 0.105 | 444.79 | 44.30 |
| 8 | A.2 | 0.105 | 446.00 | 44.11 |
| 9 | B.1 | 0.098 | 423.54 | 24.68 |
| 9 | A2.1 | 0.098 | 447.31 | 44.60 |
| 9 | A.1 | 0.098 | 444.83 | 44.39 |
| 9 | A.2 | 0.098 | 444.25 | 44.42 |
| 9 | A2.2 | 0.098 | 447.78 | 44.51 |
| 9 | B.2 | 0.098 | 420.88 | 23.93 |
| 10 | A.1 | 0.080 | 445.76 | 44.30 |
| 10 | B.1 | 0.080 | 423.41 | 25.01 |
| 10 | A2.1 | 0.080 | 444.31 | 44.23 |
| 10 | A2.2 | 0.080 | 447.66 | 44.03 |
| 10 | B.2 | 0.080 | 419.66 | 24.64 |
| 10 | A.2 | 0.080 | 448.61 | 43.54 |
| 11 | B.1 | 0.102 | 418.69 | 24.41 |
| 11 | A.1 | 0.102 | 448.09 | 44.54 |
| 11 | A2.1 | 0.102 | 448.29 | 43.99 |
| 11 | A2.2 | 0.102 | 448.83 | 44.66 |
| 11 | A.2 | 0.102 | 445.22 | 44.25 |
| 11 | B.2 | 0.102 | 419.08 | 24.55 |
| 12 | A2.1 | 0.107 | 445.55 | 44.27 |
| 12 | A.1 | 0.107 | 443.71 | 43.53 |
| 12 | B.1 | 0.107 | 422.14 | 24.38 |
| 12 | B.2 | 0.107 | 423.51 | 24.88 |
| 12 | A.2 | 0.107 | 444.90 | 43.95 |
| 12 | A2.2 | 0.107 | 445.79 | 44.61 |
| 13 | A2.1 | 0.081 | 445.19 | 44.23 |
| 13 | B.1 | 0.081 | 431.53 | 24.66 |
| 13 | A.1 | 0.081 | 447.05 | 44.21 |
| 13 | A.2 | 0.081 | 444.35 | 44.15 |
| 13 | B.2 | 0.081 | 428.74 | 24.13 |
| 13 | A2.2 | 0.081 | 447.33 | 44.26 |
| 14 | A.1 | 0.095 | 446.58 | 44.81 |
| 14 | A2.1 | 0.095 | 441.36 | 44.57 |
| 14 | B.1 | 0.095 | 412.64 | 24.65 |
| 14 | B.2 | 0.095 | 430.20 | 25.62 |
| 14 | A2.2 | 0.095 | 442.28 | 43.27 |
| 14 | A.2 | 0.095 | 446.36 | 44.52 |
| 15 | B.1 | 0.112 | 411.76 | 24.34 |
| 15 | A2.1 | 0.112 | 445.62 | 44.31 |
| 15 | A.1 | 0.112 | 446.54 | 43.92 |
| 15 | A.2 | 0.112 | 445.74 | 44.59 |
| 15 | A2.2 | 0.112 | 445.77 | 44.42 |
| 15 | B.2 | 0.112 | 413.62 | 24.03 |
| 16 | A.1 | 0.094 | 445.97 | 43.87 |
| 16 | B.1 | 0.094 | 416.89 | 23.98 |
| 16 | A2.1 | 0.094 | 447.09 | 44.23 |
| 16 | A2.2 | 0.094 | 444.95 | 44.03 |
| 16 | B.2 | 0.094 | 416.07 | 24.33 |
| 16 | A.2 | 0.094 | 444.31 | 44.03 |
| 17 | B.1 | 0.118 | 436.32 | 25.06 |
| 17 | A.1 | 0.118 | 447.25 | 43.83 |
| 17 | A2.1 | 0.118 | 445.83 | 43.87 |
| 17 | A2.2 | 0.118 | 444.36 | 43.97 |
| 17 | A.2 | 0.118 | 441.85 | 43.94 |
| 17 | B.2 | 0.118 | 431.70 | 24.99 |
| 18 | A2.1 | 0.099 | 443.08 | 44.10 |
| 18 | A.1 | 0.099 | 445.83 | 44.41 |
| 18 | B.1 | 0.099 | 417.70 | 25.19 |
| 18 | B.2 | 0.099 | 417.22 | 25.88 |
| 18 | A.2 | 0.099 | 443.57 | 43.76 |
| 18 | A2.2 | 0.099 | 444.78 | 45.15 |
| 19 | A2.1 | 0.070 | 446.70 | 44.50 |
| 19 | B.1 | 0.070 | 432.82 | 24.69 |
| 19 | A.1 | 0.070 | 444.87 | 44.35 |
| 19 | A.2 | 0.070 | 444.73 | 43.82 |
| 19 | B.2 | 0.070 | 424.98 | 24.48 |
| 19 | A2.2 | 0.070 | 446.11 | 44.13 |
| 20 | A.1 | 0.103 | 447.85 | 44.43 |
| 20 | A2.1 | 0.103 | 445.91 | 43.92 |
| 20 | B.1 | 0.103 | 419.22 | 24.74 |
| 20 | B.2 | 0.103 | 428.39 | 25.06 |
| 20 | A2.2 | 0.103 | 442.82 | 43.72 |
| 20 | A.2 | 0.103 | 448.86 | 44.12 |
| 21 | B.1 | 0.094 | 416.39 | 24.26 |
| 21 | A2.1 | 0.094 | 449.84 | 43.88 |
| 21 | A.1 | 0.094 | 443.79 | 43.72 |
| 21 | A.2 | 0.094 | 444.31 | 44.07 |
| 21 | A2.2 | 0.094 | 447.56 | 44.11 |
| 21 | B.2 | 0.094 | 429.50 | 24.43 |
| 22 | A.1 | 0.087 | 445.43 | 43.97 |
| 22 | B.1 | 0.087 | 420.57 | 25.06 |
| 22 | A2.1 | 0.087 | 445.84 | 44.91 |
| 22 | A2.2 | 0.087 | 446.38 | 43.94 |
| 22 | B.2 | 0.087 | 423.25 | 24.25 |
| 22 | A.2 | 0.087 | 445.17 | 44.56 |
| 23 | B.1 | 0.088 | 422.51 | 24.73 |
| 23 | A.1 | 0.088 | 443.70 | 44.18 |
| 23 | A2.1 | 0.088 | 443.90 | 43.70 |
| 23 | A2.2 | 0.088 | 444.80 | 44.21 |
| 23 | A.2 | 0.088 | 445.96 | 44.02 |
| 23 | B.2 | 0.088 | 438.73 | 24.94 |
| 24 | A2.1 | 0.087 | 445.49 | 43.98 |
| 24 | A.1 | 0.087 | 445.44 | 44.77 |
| 24 | B.1 | 0.087 | 424.62 | 25.07 |
| 24 | B.2 | 0.087 | 428.31 | 25.01 |
| 24 | A.2 | 0.087 | 446.46 | 44.13 |
| 24 | A2.2 | 0.087 | 443.23 | 44.34 |
| 25 | A2.1 | 0.120 | 443.87 | 44.34 |
| 25 | B.1 | 0.120 | 422.73 | 24.65 |
| 25 | A.1 | 0.120 | 446.81 | 44.53 |
| 25 | A.2 | 0.120 | 446.68 | 44.76 |
| 25 | B.2 | 0.120 | 419.01 | 24.21 |
| 25 | A2.2 | 0.120 | 455.10 | 45.92 |
| 26 | A.1 | 0.110 | 447.82 | 44.33 |
| 26 | A2.1 | 0.110 | 444.50 | 43.51 |
| 26 | B.1 | 0.110 | 424.71 | 25.09 |
| 26 | B.2 | 0.110 | 419.06 | 24.63 |
| 26 | A2.2 | 0.110 | 446.43 | 43.84 |
| 26 | A.2 | 0.110 | 447.18 | 44.14 |
| 27 | B.1 | 0.095 | 417.79 | 24.12 |
| 27 | A2.1 | 0.095 | 444.54 | 44.04 |
| 27 | A.1 | 0.095 | 447.63 | 44.81 |
| 27 | A.2 | 0.095 | 446.97 | 44.43 |
| 27 | A2.2 | 0.095 | 450.38 | 43.86 |
| 27 | B.2 | 0.095 | 414.39 | 24.32 |
| 28 | A.1 | 0.096 | 445.18 | 44.13 |
| 28 | B.1 | 0.096 | 435.82 | 25.45 |
| 28 | A2.1 | 0.096 | 445.19 | 44.18 |
| 28 | A2.2 | 0.096 | 444.65 | 44.59 |
| 28 | B.2 | 0.096 | 419.11 | 24.62 |
| 28 | A.2 | 0.096 | 444.50 | 44.04 |
| 29 | B.1 | 0.092 | 416.64 | 24.45 |
| 29 | A.1 | 0.092 | 446.60 | 44.16 |
| 29 | A2.1 | 0.092 | 442.70 | 43.84 |
| 29 | A2.2 | 0.092 | 444.34 | 43.93 |
| 29 | A.2 | 0.092 | 446.17 | 44.09 |
| 29 | B.2 | 0.092 | 425.76 | 24.30 |
| 30 | A2.1 | 0.110 | 447.77 | 43.91 |
| 30 | A.1 | 0.110 | 445.98 | 44.32 |
| 30 | B.1 | 0.110 | 416.28 | 24.70 |
| 30 | B.2 | 0.110 | 419.11 | 24.59 |
| 30 | A.2 | 0.110 | 445.60 | 43.80 |
| 30 | A2.2 | 0.110 | 443.98 | 44.00 |
| 31 | A2.1 | 0.091 | 446.04 | 43.88 |
| 31 | B.1 | 0.091 | 413.06 | 24.72 |
| 31 | A.1 | 0.091 | 445.50 | 44.01 |
| 31 | A.2 | 0.091 | 446.00 | 44.23 |
| 31 | B.2 | 0.091 | 418.53 | 23.97 |
| 31 | A2.2 | 0.091 | 449.69 | 44.06 |
| 32 | A.1 | 0.092 | 443.35 | 44.07 |
| 32 | A2.1 | 0.092 | 448.35 | 43.84 |
| 32 | B.1 | 0.092 | 426.47 | 24.74 |
| 32 | B.2 | 0.092 | 419.45 | 24.38 |
| 32 | A2.2 | 0.092 | 447.89 | 44.90 |
| 32 | A.2 | 0.092 | 446.01 | 44.22 |
| 33 | B.1 | 0.110 | 415.89 | 24.91 |
| 33 | A2.1 | 0.110 | 448.19 | 44.87 |
| 33 | A.1 | 0.110 | 444.33 | 43.92 |
| 33 | A.2 | 0.110 | 447.27 | 44.04 |
| 33 | A2.2 | 0.110 | 446.63 | 44.21 |
| 33 | B.2 | 0.110 | 421.85 | 24.54 |
| 34 | A.1 | 0.140 | 442.16 | 43.86 |
| 34 | B.1 | 0.140 | 413.97 | 23.98 |
| 34 | A2.1 | 0.140 | 445.94 | 44.33 |
| 34 | A2.2 | 0.140 | 447.05 | 43.66 |
| 34 | B.2 | 0.140 | 420.73 | 25.22 |
| 34 | A.2 | 0.140 | 447.00 | 44.59 |
| 35 | B.1 | 0.102 | 425.01 | 24.60 |
| 35 | A.1 | 0.102 | 441.09 | 43.72 |
| 35 | A2.1 | 0.102 | 451.18 | 43.71 |
| 35 | A2.2 | 0.102 | 444.57 | 44.12 |
| 35 | A.2 | 0.102 | 446.31 | 44.54 |
| 35 | B.2 | 0.102 | 422.18 | 24.56 |

## 3. Vì sao `upload_ns` tăng (#367, 2026-12-24)

**Thăm dò, không phải lượt đo:** home1 đang có việc khác (loadavg 36–54), không ghim lõi, llvmpipe LLVM 20.1.2 (lượt ở mục 2 là 15.0.7).
Chỉ dùng để biết phần nào lớn, không so với số µs ở mục 2. Không đổi kết luận P4.

Cảnh P4 bo góc thêm đúng một lời gọi `Gpu::clip_bind_group` mỗi khung. Đồng hồ tạm quanh từng bước trong khung thật, p50 của 8 tiến
trình × 40 khung (sau khi sửa phần ghi):

| Bước | µs |
|---|---:|
| Tạo bind group (lần đầu của khung) | 38,8 |
| Tạo uniform buffer 51.200 B, kèm staging buffer mà wgpu xoá về 0 | 9,7 |
| Ghi bản ghi vào vùng map | 8,4 |
| `unmap` | 2,3 |

- Khoảng hai phần ba là giá cố định của **một** bind group mỗi khung, không theo số byte. Bind group thứ hai tạo ngay sau đó chỉ tốn
  12,3 µs, nên phần lớn là giá của lần đầu trong khung; chưa biết vì sao. Không phải do pool bị tạo lại: `DescriptorAllocator` của
  wgpu-hal 31.0.1 không huỷ pool cuối cùng.
- **Đã giảm:** trước đây 200 bản ghi dựng trong một `Vec` 51.200 B rồi chép cả 51.200 B vào vùng map. Nay chỉ ghi 96 B mỗi bản ghi,
  thẳng vào vùng map: 19.200 B, không có `Vec` tạm. Test `clip_records_write_only_the_bytes_the_shader_reads` giữ số này. Cỡ buffer,
  bước 256 B, `instance_bytes`, `buffers_created` không đổi.
- **Chưa thấy lợi về thời gian trong cảnh P4:** 8 cặp xen kẽ, trung vị `upload_ns` bo góc 101,9 µs trước và 101,5 µs sau (cảnh `Rect`
  41,0 và 41,9 µs), nằm trong nhiễu. Đo rời, không có khung vẽ xen giữa, thì phần thêm giảm từ 45,4 xuống 34,3 µs (p50).

**Đã quyết (2026-12-24, review độc lập theo ủy quyền của chủ dự án): chấp nhận, không giữ buffer và bind group qua khung.** Giá là
+19,6 µs mỗi khung ở cảnh 200 thẻ (44,2 so với 24,6 µs, bộ vẽ phần mềm, đo trước bản sửa trên): khoảng 0,1 µs mỗi thẻ, 0,12 % của khung
16,67 ms. P4 vẫn đạt. Giữ qua khung chỉ có lợi khi bản ghi không đổi, mà phải thêm luật thu hồi, cách tính vào `ResourceBudget`, và bỏ
WP-CLIP 3.4 cùng T17. Xét lại nếu một cảnh thật có `upload_ns` thêm quá 100 µs mỗi khung.
