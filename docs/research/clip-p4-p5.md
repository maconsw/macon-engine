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
python changes/WP-CLIP-p4p5/measure.py p5   # trên máy có GPU thật, một lượt, giới hạn 3600 s
```

Kết quả nằm ở `pm/macon-engine/results/gpu-clip-p5-measure.log`; lượt hợp lệ kết thúc bằng `RUN_DONE` và `GPU_EXIT=0`.
