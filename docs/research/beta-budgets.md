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

## 2. Kết quả Texture API (2026-12-23, #288)

Lượt `beta-measure-texture` trên home1, một lượt duy nhất, `REMOTE_EXIT=0`, công cụ ở `0e7aea0c`. Lệnh: `python3 kit/run.py texture`.

| Mã | Kết quả | Ngưỡng | Đối chứng, nhiễu | Kết luận |
|---|---|---|---|---|
| P1 | A − B: trung vị +39,8 ns, KTC 95 % +32,1..+46,2 (24/24 vòng sạch) | ≤ +100 ns | A − A': −0,9 ns, KTC −7,9..+4,8 | **ĐẠT** |
| P2, service nội bộ | trung vị hiệu −0,575..−0,396 µs; cận trên lớn nhất −0,372 µs (7/7 tiến trình) | ≤ +1 µs | gọi thẳng so gọi thẳng: KTC trong −0,046..+0,060 µs | **ĐẠT** |
| P2, `Context` công khai | trung vị hiệu −0,610..−0,251 µs; cận trên lớn nhất −0,218 µs (7/7 tiến trình) | ≤ +1 µs | như trên | **ĐẠT** |
| P6 | p95 1,41..2,02 µs (6 tiến trình sạch, 1 bị loại vì tải 1,004 lõi) | ≤ 50 µs | các tiến trình lệch nhau 0,61 µs | **ĐẠT** |

Hiệu của P2 âm: đi qua `Context` đo được nhanh hơn gọi thẳng khoảng 0,25 đến 0,61 µs. Độ lệch này lớn hơn nhiễu của đối chứng và
chưa tìm nguyên nhân; nó không đổi kết luận so với ngưỡng, nhưng không nên đọc là "`Context` làm nhanh hơn".

Điều kiện lượt đo:

```text
mode texture
A  785966b0369793fd3d0406cbadd8e7f1ee146a58
B  b01b948708d2c795b0b5c28e6fa79af931624db2
A2 785966b0369793fd3d0406cbadd8e7f1ee146a58
tools 0e7aea0cf8303515073e94747aeb007a56c20f14

nproc 28, ghim lõi 24-27, smoke False
a613b634e80707a1f151f0e166da110355172cf7683d508deba8cab70f956ba7  B lib
719a45cb6ee5d5cd67c4310104392e2d0180011216fade9adca78f7b6f8fc050  A2 lib
874e444c0d8bae519ba3c922a20b6eb42535ed343019c172e9803cd0aa7fd697  A lib
LOAD_WAIT=ok
loadavg (0.27880859375, 5.62841796875, 8.44873046875)
```

#### P1 (ns mỗi sự kiện, p50 của từng tiến trình)

| vòng | thứ tự | tải_ngoài | A | B | A' | A − B | A − A' | sạch |
|---:|---|---:|---|---|---|---:|---:|---|
| 0 | A2,A,B,B,A,A2 | 0.271 | 134.8, 139.6 | 95.0, 88.3 | 134.6, 130.3 | +45.5 | +4.8 | có |
| 1 | A2,B,A,A,B,A2 | -0.030 | 130.0, 117.9 | 95.5, 92.2 | 118.0, 134.6 | +30.1 | -2.3 | có |
| 2 | A,A2,B,B,A2,A | 0.233 | 130.1, 139.9 | 94.9, 91.9 | 118.0, 139.8 | +41.6 | +6.1 | có |
| 3 | B,A2,A,A,A2,B | 0.000 | 117.8, 134.6 | 77.5, 76.9 | 134.7, 138.1 | +49.0 | -10.2 | có |
| 4 | A,B,A2,A2,B,A | 0.030 | 131.5, 121.7 | 95.3, 95.2 | 130.1, 134.4 | +31.3 | -5.7 | có |
| 5 | B,A,A2,A2,A,B | -0.062 | 117.9, 131.3 | 91.9, 77.4 | 118.0, 134.7 | +40.0 | -1.7 | có |
| 6 | A2,A,B,B,A,A2 | 0.664 | 117.9, 121.9 | 95.5, 80.1 | 133.2, 134.7 | +32.1 | -14.0 | có |
| 7 | A2,B,A,A,B,A2 | 0.000 | 130.3, 122.1 | 77.4, 77.3 | 117.9, 117.9 | +48.9 | +8.3 | có |
| 8 | A,A2,B,B,A2,A | -0.031 | 117.9, 117.9 | 95.7, 77.4 | 134.6, 134.6 | +31.3 | -16.7 | có |
| 9 | B,A2,A,A,A2,B | 0.031 | 134.7, 134.7 | 77.2, 77.3 | 117.9, 134.7 | +57.4 | +8.4 | có |
| 10 | A,B,A2,A2,B,A | -0.000 | 130.1, 118.0 | 92.0, 91.8 | 134.6, 130.2 | +32.1 | -8.3 | có |
| 11 | B,A,A2,A2,A,B | -0.030 | 134.7, 134.8 | 77.5, 91.4 | 134.1, 130.1 | +50.3 | +2.7 | có |
| 12 | A2,A,B,B,A,A2 | -0.000 | 118.0, 134.5 | 95.0, 92.0 | 134.9, 134.6 | +32.8 | -8.5 | có |
| 13 | A2,B,A,A,B,A2 | 0.000 | 134.8, 118.0 | 77.5, 92.5 | 121.8, 131.3 | +41.4 | -0.2 | có |
| 14 | A,A2,B,B,A2,A | 0.000 | 121.7, 118.1 | 95.0, 92.0 | 117.8, 121.8 | +26.4 | +0.1 | có |
| 15 | B,A2,A,A,A2,B | 0.029 | 119.2, 134.6 | 91.4, 94.9 | 134.7, 134.9 | +33.8 | -7.9 | có |
| 16 | A,B,A2,A2,B,A | 0.031 | 130.2, 134.6 | 94.9, 77.4 | 121.7, 117.9 | +46.2 | +12.6 | có |
| 17 | B,A,A2,A2,A,B | 0.000 | 134.8, 118.0 | 77.1, 91.5 | 130.1, 133.1 | +42.1 | -5.2 | có |
| 18 | A2,A,B,B,A,A2 | 0.616 | 150.7, 118.0 | 77.4, 77.4 | 119.1, 130.3 | +56.9 | +9.6 | có |
| 19 | A2,B,A,A,B,A2 | -0.030 | 134.2, 134.9 | 77.6, 92.1 | 134.7, 130.1 | +49.7 | +2.2 | có |
| 20 | A,A2,B,B,A2,A | -0.030 | 130.1, 119.1 | 94.8, 91.8 | 134.4, 121.8 | +31.3 | -3.5 | có |
| 21 | B,A2,A,A,A2,B | 0.030 | 130.2, 118.0 | 91.9, 94.9 | 134.7, 130.1 | +30.7 | -8.3 | có |
| 22 | A,B,A2,A2,B,A | 0.600 | 130.2, 121.7 | 95.3, 77.4 | 117.9, 117.9 | +39.6 | +8.0 | có |
| 23 | B,A,A2,A2,A,B | 0.031 | 117.9, 134.3 | 77.6, 95.4 | 118.0, 130.0 | +39.6 | +2.1 | có |

P1: vòng sạch 24; A − B trung vị +39.8 ns, KTC 95 % [+32.1, +46.2]; A − A' trung vị -0.9 ns, KTC [-7.9, +4.8]
VERDICT_P1=ĐẠT

#### P2 (µs mỗi lần tạo rồi huỷ; hiệu = bên kia − gọi thẳng)

| lượt | phép đo | tải_ngoài | gọi thẳng p50 | bên kia p50 | trung vị hiệu | KTC dưới | KTC trên | sạch |
|---:|---|---:|---:|---:|---:|---:|---:|---|
| 0 | `control_texture_overhead_timing` | 0.028 | 18.098 | 18.142 | 0.025 | -0.004 | 0.060 | có |
| 0 | `texture_service_overhead_timing` | 0.102 | 20.194 | 19.660 | -0.522 | -0.558 | -0.499 | có |
| 0 | `public_texture_call_overhead_timing` | 0.029 | 19.012 | 18.553 | -0.458 | -0.486 | -0.433 | có |
| 1 | `texture_service_overhead_timing` | -0.006 | 19.162 | 18.594 | -0.534 | -0.555 | -0.511 | có |
| 1 | `public_texture_call_overhead_timing` | 0.064 | 18.021 | 17.724 | -0.251 | -0.271 | -0.218 | có |
| 1 | `control_texture_overhead_timing` | 0.003 | 19.962 | 19.919 | -0.009 | -0.033 | 0.015 | có |
| 2 | `public_texture_call_overhead_timing` | 0.109 | 18.498 | 17.963 | -0.511 | -0.538 | -0.477 | có |
| 2 | `control_texture_overhead_timing` | 0.047 | 18.599 | 18.600 | -0.004 | -0.025 | 0.013 | có |
| 2 | `texture_service_overhead_timing` | 0.006 | 19.733 | 19.342 | -0.396 | -0.421 | -0.372 | có |
| 3 | `control_texture_overhead_timing` | 0.037 | 18.777 | 18.777 | 0.009 | -0.013 | 0.031 | có |
| 3 | `texture_service_overhead_timing` | 0.084 | 18.029 | 17.595 | -0.432 | -0.458 | -0.410 | có |
| 3 | `public_texture_call_overhead_timing` | 0.003 | 15.832 | 15.094 | -0.351 | -0.388 | -0.315 | có |
| 4 | `texture_service_overhead_timing` | 0.098 | 19.874 | 19.429 | -0.417 | -0.447 | -0.392 | có |
| 4 | `public_texture_call_overhead_timing` | 0.006 | 19.030 | 18.398 | -0.610 | -0.632 | -0.592 | có |
| 4 | `control_texture_overhead_timing` | -0.018 | 18.966 | 18.946 | -0.018 | -0.046 | -0.003 | có |
| 5 | `public_texture_call_overhead_timing` | 0.087 | 18.372 | 17.964 | -0.494 | -0.520 | -0.470 | có |
| 5 | `control_texture_overhead_timing` | 0.021 | 19.303 | 19.303 | 0.001 | -0.024 | 0.013 | có |
| 5 | `texture_service_overhead_timing` | -0.015 | 20.600 | 19.963 | -0.575 | -0.595 | -0.562 | có |
| 6 | `control_texture_overhead_timing` | 0.094 | 18.341 | 18.328 | 0.012 | -0.017 | 0.030 | có |
| 6 | `texture_service_overhead_timing` | 0.034 | 20.377 | 19.903 | -0.466 | -0.489 | -0.435 | có |
| 6 | `public_texture_call_overhead_timing` | 0.459 | 19.243 | 18.906 | -0.347 | -0.382 | -0.302 | có |

P2: đối chứng A/A trong ±1 µs: True; service ĐẠT; Context công khai ĐẠT
VERDICT_P2=ĐẠT

#### P6 (µs mỗi lần rút tiến độ)

| lượt | tải_ngoài | p50 | p95 | lớn nhất | sạch |
|---:|---:|---:|---:|---:|---|
| 0 | 0.189 | 1.05 | 1.78 | 17.43 | có |
| 1 | 0.200 | 1.26 | 1.91 | 2.13 | có |
| 2 | 0.291 | 1.20 | 1.84 | 13.90 | có |
| 3 | 0.000 | 1.08 | 1.82 | 15.57 | có |
| 4 | 0.016 | 0.98 | 1.41 | 16.77 | có |
| 5 | 0.085 | 1.42 | 2.02 | 18.64 | có |
| 6 | 1.004 | 1.03 | 1.81 | 12.06 | KHÔNG |

VERDICT_P6=ĐẠT
