# Ngân sách Beta: Texture API (#288) và clip bo góc (#307)

Công cụ: `changes/BETA-BUDGETS-perf/`. Phần 1 viết và commit **trước** khi có số đo nào; phần 2 là kết quả.

## 1. Đăng ký trước khi đo

### 1.1 Ngưỡng (lấy nguyên từ tài liệu đã có, không đổi)

| Mã | Đo gì | Ngưỡng | Nguồn |
|---|---|---|---|
| Texture P1 | Thời gian thêm của một sự kiện không đụng texture | p50 ≤ +100 ns | `changes/WP-T3.md` mục 8 |
| Texture P2 | Thời gian thêm của tạo rồi huỷ ảnh 1×1 qua `Context` so với gọi thẳng `OffscreenRenderer` | p50 ≤ +1 µs | `changes/WP-T3.md` mục 8, 8.1 |
| Texture P6 | Rút tiến độ khi có byte chờ | p95 ≤ 50 µs | `changes/WP-T3.md` mục 8 |
| Clip P2 | `encode_ns` của khung không có clip bo góc | trung vị ≤ +2 % | `changes/WP-CLIP.md` mục 5 (c1), 8 |
| Clip P7 | So damage 10.000 segment không đổi, đo cùng lượt với P2 | trung vị ≤ +5 % | như trên |

P1, P2, P6 của Texture API nằm ở `changes/WP-T3.md`; `changes/WP-T4.md` chỉ đăng ký P8. Cả năm mục đăng ký máy đo là home1
(CPU hoặc lavapipe), không mục nào đòi GPU thật. Số đo là thời gian CPU, không phải ms của GPU thật.

### 1.2 Điều kiện chung

Bản `--release`, home1, cổng độc quyền, ghim lõi 24–27, `LP_NUM_THREADS=4`. Chờ loadavg 1 phút < 0,30 tối đa 30 phút rồi đo.
Vòng (hay tiến trình) có `tải_ngoài` ≥ 1 lõi thì loại (thước đo của `changes/WP-MSAA.md` 7.3). Mỗi nhóm một lượt; không đo lại
để chọn số. Lượt hỏng vì công cụ hay vì cổng bị dừng thì chạy lại và ghi rõ. Đối chứng A/A không đạt điều kiện của nó thì mục
đó là **KHÔNG KẾT LUẬN ĐƯỢC**, dù số A/B thế nào.

### 1.3 Texture API

- **P1.** A = `785966b0` (`main` hiện tại), B = `b01b9487` (số nền t3a, trước mã WP-T3), A' = A dựng lần nữa ở cây khác. 24 vòng
  ABBA, mỗi vòng hai lần A'. Số của vòng là hiệu trung bình hai lần chạy `context_event_overhead_timing` (p50). Lấy trung vị các hiệu và
  khoảng tin cậy 95 % theo thứ hạng. Đạt: cận trên ≤ +100 ns. Chưa đạt: cận dưới > +100 ns. Cần ≥ 18 vòng sạch và khoảng tin cậy của
  A − A' nằm trong ±100 ns. Hiệu này gồm mọi thay đổi khác của `main` từ `b01b9487`, nên là cận khắt khe hơn riêng WP-T3.
- **P2.** Trên A, quy tắc của 8.1: 401 cặp ABBA trong một tiến trình, xét khoảng tin cậy của trung vị hiệu. Hai phép so
  (`texture_service_overhead_timing`, `public_texture_call_overhead_timing`) đều phải đạt. Bảy tiến trình mỗi phép so; mọi tiến trình
  sạch (≥ 5) phải cùng kết luận. Đối chứng: bản sao của phép đo mà cả hai bên đều gọi thẳng; khoảng tin cậy phải nằm trong ±1 µs.
- **P6.** Trên A, bảy tiến trình `texture_progress_poll_timing` (2.000 mẫu mỗi tiến trình). Mọi tiến trình sạch (≥ 5) phải cùng kết luận.
  Đây là ngưỡng tuyệt đối; độ lệch giữa các tiến trình là mức nhiễu.

### 1.4 Clip bo góc

Lượt trước (`changes/WP-CLIP-perf.md`) không kết luận được vì số của một tiến trình rơi vào nhiều mức. `changes/WP-CLIP.md` c1 đòi
sửa thiết kế và đăng ký trước khi đo lại. Đăng ký mới:

- A = `11fb27fa` (merge của #313, bản cuối của c2), B = `5be570a8` (cha thứ nhất), A' = A. Hai cây chỉ khác phần clip bo góc. Cặp
  cũ `27f45e8f`/`e62036d4` đo cùng thay đổi trước khi merge; c4 đòi đo bản cuối.
- 12 vòng, lịch ABBA kèm A' như cũ. **Đổi:** một lần chạy là nhiều tiến trình (31 cho P2, 75 cho P7), số của nó là trung bình sau khi
  bỏ 20 % nhỏ nhất và 20 % lớn nhất của các trung vị từng tiến trình.
- P2 xét hai cảnh cũ, dựng bằng chính hàm của `frame_report`: lưới 12.000 ô chữ (30 khung sau 10 khung khởi động) và 400 hình không
  viewport (60 khung sau 10), cùng mức `Timings`, in theo ns. P7 dùng nguyên phép dò `changes/WP-CLIP-perf/probe.py`.
- Giữ nguyên quy tắc: vòng sạch khi hai lần cùng loại chênh ≤ 3 %; đủ phân giải khi có ≥ 8 vòng sạch ở A/B và ở A/A' và IQR của
  A/A' trong ±2 %. Đủ phân giải thì trung vị A/B so với ngưỡng; không đủ thì không kết luận được. P2 cần cả hai cảnh đạt.
- Sửa trước khi đo: số khung mỗi tiến trình giảm một nửa so với bản đăng ký đầu (`65a01293`) để rút ngắn thời gian giữ máy. Lúc sửa
  mới có lượt chạy thử, và lượt đó không in số đo.
