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

### 1.5 Đo lại clip P2 (đăng ký 2026-12-24, trước khi có số)

Lượt ở phần 3 không kết luận được P2 vì cảnh lưới chữ chỉ có 7 và 5 vòng sạch. Đo lại **một lượt đầy đủ** trên home1 lúc vắng, giữ
nguyên A, B, A', 12 vòng, lịch, 31 tiến trình mỗi lần chạy, cách gộp, quy tắc vòng sạch và phân giải, ngưỡng +2 % ở 1.4.

- Thu phạm vi: chỉ P2, bằng `python3 kit/run.py clip-p2` trên cây do `prepare.py clip` dựng. P7 là tiến trình riêng và đã kết luận ở
  phần 3 nên không chạy. Tiến trình P2 không đổi: mỗi tiến trình vẫn dựng cả hai cảnh theo thứ tự cũ.
- Khác biệt kéo theo: không còn 75 tiến trình P7 xen giữa, nên các lần chạy của một vòng gần nhau hơn về thời gian.
- P2 của lượt này xét bằng cả hai cảnh của chính lượt này; không ghép vòng hay cảnh với lượt trước.
- Báo số của lượt này dù đạt, chưa đạt hay không kết luận được. Không đo thêm lượt để chọn; chỉ chạy lại nếu lượt hỏng vì công cụ
  hay cổng bị dừng, và ghi rõ.

### 1.6 Clip P2, thiết kế mới (đăng ký 2026-12-24, trước khi có số của lượt này)

**Thiết kế này được chọn SAU khi đã thấy số của hai lượt không kết luận được (phần 3 và 4)**, nên nó không độc lập với các số đó.
Biết trước: mức loại 3 % bỏ phần lớn vòng của cảnh lưới chữ, và trung vị cũ của cảnh này không cho thấy A chậm hơn. Để bù lại, số
cũ **không được gộp** vào lượt mới, và lượt mới là lượt cuối của P2 trước Beta. Quyết định do bản soát đưa ra (chủ dự án giao).

- Giữ: A = `11fb27fa`, B = `5be570a8`, A' = A, lịch ABBA kèm A', hai cảnh, 31 tiến trình mỗi lần chạy, trung bình cắt 20 %, ngưỡng
  +2 %, điều kiện chung ở 1.2. Lệnh: `python3 kit/run.py clip-p2-36` trên cây do `prepare.py clip` dựng.
- **Đổi:** 36 vòng. Chỉ loại vòng có `tải_ngoài` ≥ 1 lõi; bỏ mức loại 3 % giữa hai lần cùng loại. Cần ≥ 30 vòng còn lại.
- **Đổi:** số của vòng là chênh % giữa trung bình hai lần A và trung bình hai lần B. Lấy trung vị các chênh và khoảng tin cậy 95 %
  theo thứ hạng (`median_ci`, như Texture P1). Mỗi cảnh: **ĐẠT** khi cận trên ≤ +2 %; **TRƯỢT** khi cận dưới > +2 %; còn lại
  **KHÔNG KẾT LUẬN ĐƯỢC**. Khoảng tin cậy của A/A' phải nằm trọn trong ±2 %, nếu không thì cảnh đó không kết luận được.
- P2 đạt khi cả hai cảnh đạt, trượt khi có một cảnh trượt, còn lại không kết luận được. Công cụ in "CHƯA ĐẠT" cho trượt.
- **Đúng một lượt**, báo số dù kết quả thế nào. Chỉ chạy lại nếu lượt hỏng vì công cụ hay cổng bị dừng trước khi có kết luận, và ghi
  rõ. Lượt chạy thử (`--smoke`) không in số đo.
- Hệ quả định trước: trượt thì chặn Beta. Không kết luận được thì dừng đo, ghi là giới hạn đã biết và không chặn Beta.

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

## 3. Kết quả clip bo góc (2026-12-23 đến 24, #307)

Lượt `beta-measure-clip` trên home1, một lượt duy nhất, `REMOTE_EXIT=0`, công cụ ở `d1b274cb`. Lệnh: `python3 kit/run.py clip`.
Không vòng nào bị loại vì tải (`tải_ngoài` ≤ 0,095 lõi).

| Mã | Trung vị A/B, vòng sạch | Ngưỡng | Vòng sạch A/B, A/A' (cần ≥ 8) | IQR A/A' | Kết luận |
|---|---:|---:|---:|---:|---|
| P2, 400 hình (M = 0) | +0,47 % | +2 % | 12, 12 | +0,08..+0,21 % | đạt |
| P2, lưới 12.000 ô chữ | −0,50 % | +2 % | **7, 5** | −1,32..+0,33 % | không kết luận được |
| **P2 (cần cả hai)** | | | | | **KHÔNG KẾT LUẬN ĐƯỢC** |
| **P7** | +3,62 % | +5 % | 9, 11 | −0,51..+0,51 % | **ĐẠT** |

- Cảnh lưới chữ vẫn nhiễu: trung bình cắt của 31 tiến trình còn lệch quá 3 % giữa hai lần cùng loại ở nhiều vòng. Số chưa lọc
  (−1,47 %) không cho thấy dấu hiệu chậm hơn, nhưng theo quy tắc đăng ký thì đó không phải bằng chứng đạt. Không đo lại để chọn số.
- P7 đạt nhưng chi phí là có thật: +3,62 % so với nhiễu A/A' khoảng ±0,5 %, tức đã dùng gần ba phần tư ngân sách.
- Số tuyệt đối không so được với `changes/WP-CLIP-perf.md`: số khung mỗi tiến trình và cách gộp khác nhau. Chỉ so A với B trong cùng lượt.
- #307 còn mở ở phần lưới chữ. Muốn kết luận thì phải đăng ký một thiết kế khác trước khi đo (nhiều tiến trình hơn hoặc cách ghép cặp
  khác), giữ ngưỡng +2 %. P4 của WP-CLIP (200 thẻ bo góc) không thuộc #307 và chưa đo.

Điều kiện lượt đo:

```text
mode clip
A  11fb27fa1366811fc9089a236a57441259634a0a
B  5be570a8eb4118b2a110a3fa20a462948c76bd1a
A2 11fb27fa1366811fc9089a236a57441259634a0a
tools d1b274cbbf7096f934a9edf967afdbef0268ff50

nproc 28, ghim lõi 24-27, smoke False
2bb73e2fbc05be30c7845e4f50507d3783a8837082038bb744e31492c8fe6496  B example
798484783653ac42a10eb984a75f2bb8da7cc9663f005ec7fd9994bd496fab69  A example
798484783653ac42a10eb984a75f2bb8da7cc9663f005ec7fd9994bd496fab69  A2 example
e314cbc46bf87072db4ffa0f5763844304647d9045b6d3f0c20637ae23043f52  B lib
ab180008c88ead3ae37cad3df733148a6ff8b62ca88741193a2b9e185fe62b18  A lib
b0bf48a82a3dcdbeacf71c1ba510ec1f81bacd6743be26d8c50b5d6312827e65  A2 lib
LOAD_WAIT=ok
loadavg (0.28076171875, 4.8046875, 7.5244140625)
vòng 0 xong, 392 s, tải_ngoài 0.081
vòng 1 xong, 392 s, tải_ngoài 0.078
vòng 2 xong, 394 s, tải_ngoài 0.085
vòng 3 xong, 394 s, tải_ngoài 0.080
vòng 4 xong, 394 s, tải_ngoài 0.080
vòng 5 xong, 394 s, tải_ngoài 0.086
vòng 6 xong, 394 s, tải_ngoài 0.078
vòng 7 xong, 393 s, tải_ngoài 0.092
vòng 8 xong, 393 s, tải_ngoài 0.083
vòng 9 xong, 394 s, tải_ngoài 0.087
vòng 10 xong, 395 s, tải_ngoài 0.086
vòng 11 xong, 392 s, tải_ngoài 0.095
```

#### Số của từng lần chạy (µs)

| vòng | lần | tải_ngoài | lưới | M = 0 | P7 |
|---:|---|---:|---:|---:|---:|
| 0 | A2.1 | 0.081 | 2850.67 | 138.18 | 113.98 |
| 0 | A.1 | 0.081 | 2824.33 | 137.45 | 113.54 |
| 0 | B.1 | 0.081 | 2872.27 | 137.20 | 108.31 |
| 0 | B.2 | 0.081 | 2869.65 | 137.63 | 109.13 |
| 0 | A.2 | 0.081 | 2780.52 | 138.02 | 111.75 |
| 0 | A2.2 | 0.081 | 2826.68 | 137.64 | 115.10 |
| 1 | A2.1 | 0.078 | 2887.72 | 137.96 | 112.73 |
| 1 | B.1 | 0.078 | 2831.64 | 137.45 | 109.95 |
| 1 | A.1 | 0.078 | 2831.85 | 137.70 | 113.44 |
| 1 | A.2 | 0.078 | 2842.86 | 137.71 | 113.11 |
| 1 | B.2 | 0.078 | 2871.75 | 136.39 | 108.69 |
| 1 | A2.2 | 0.078 | 2863.19 | 137.87 | 114.29 |
| 2 | A.1 | 0.085 | 2988.91 | 138.01 | 112.04 |
| 2 | A2.1 | 0.085 | 2951.51 | 137.77 | 113.72 |
| 2 | B.1 | 0.085 | 2882.53 | 137.19 | 110.58 |
| 2 | B.2 | 0.085 | 2825.37 | 137.46 | 109.83 |
| 2 | A2.2 | 0.085 | 2773.23 | 137.66 | 114.20 |
| 2 | A.2 | 0.085 | 2924.98 | 138.13 | 112.79 |
| 3 | B.1 | 0.080 | 2870.21 | 137.11 | 109.12 |
| 3 | A2.1 | 0.080 | 2893.89 | 137.78 | 114.01 |
| 3 | A.1 | 0.080 | 2849.67 | 137.82 | 113.61 |
| 3 | A.2 | 0.080 | 2855.76 | 138.15 | 113.37 |
| 3 | A2.2 | 0.080 | 2903.04 | 137.77 | 112.86 |
| 3 | B.2 | 0.080 | 2922.29 | 137.66 | 108.58 |
| 4 | A.1 | 0.080 | 2856.59 | 138.01 | 113.64 |
| 4 | B.1 | 0.080 | 2895.43 | 137.14 | 109.71 |
| 4 | A2.1 | 0.080 | 2813.72 | 138.13 | 112.04 |
| 4 | A2.2 | 0.080 | 2815.65 | 137.97 | 113.68 |
| 4 | B.2 | 0.080 | 2809.66 | 137.64 | 108.81 |
| 4 | A.2 | 0.080 | 2771.67 | 138.17 | 113.69 |
| 5 | B.1 | 0.086 | 2818.07 | 137.37 | 111.94 |
| 5 | A.1 | 0.086 | 2849.48 | 137.97 | 112.84 |
| 5 | A2.1 | 0.086 | 2809.10 | 137.51 | 112.97 |
| 5 | A2.2 | 0.086 | 2926.38 | 137.52 | 111.21 |
| 5 | A.2 | 0.086 | 2889.58 | 138.13 | 111.96 |
| 5 | B.2 | 0.086 | 2771.69 | 137.32 | 108.57 |
| 6 | A2.1 | 0.078 | 2812.37 | 137.78 | 113.24 |
| 6 | A.1 | 0.078 | 2851.70 | 138.11 | 113.63 |
| 6 | B.1 | 0.078 | 2924.39 | 137.67 | 111.29 |
| 6 | B.2 | 0.078 | 2912.98 | 137.38 | 107.67 |
| 6 | A.2 | 0.078 | 2765.84 | 137.89 | 113.61 |
| 6 | A2.2 | 0.078 | 2901.84 | 137.79 | 111.04 |
| 7 | A2.1 | 0.092 | 2952.45 | 138.02 | 110.19 |
| 7 | B.1 | 0.092 | 2863.88 | 137.58 | 108.94 |
| 7 | A.1 | 0.092 | 2766.12 | 138.09 | 111.27 |
| 7 | A.2 | 0.092 | 2865.80 | 138.15 | 113.05 |
| 7 | B.2 | 0.092 | 2880.32 | 137.68 | 105.85 |
| 7 | A2.2 | 0.092 | 2817.92 | 137.97 | 110.44 |
| 8 | A.1 | 0.083 | 2838.95 | 138.42 | 113.55 |
| 8 | A2.1 | 0.083 | 2815.26 | 138.02 | 113.75 |
| 8 | B.1 | 0.083 | 2739.83 | 137.34 | 109.04 |
| 8 | B.2 | 0.083 | 2760.86 | 137.31 | 107.98 |
| 8 | A2.2 | 0.083 | 2859.06 | 137.68 | 112.32 |
| 8 | A.2 | 0.083 | 2877.17 | 137.82 | 113.20 |
| 9 | B.1 | 0.087 | 2931.03 | 137.59 | 108.71 |
| 9 | A2.1 | 0.087 | 2783.88 | 137.79 | 113.49 |
| 9 | A.1 | 0.087 | 2783.76 | 137.97 | 111.19 |
| 9 | A.2 | 0.087 | 2818.69 | 138.05 | 113.47 |
| 9 | A2.2 | 0.087 | 2800.19 | 137.91 | 113.02 |
| 9 | B.2 | 0.087 | 2878.87 | 137.94 | 109.24 |
| 10 | A.1 | 0.086 | 2859.80 | 138.01 | 113.17 |
| 10 | B.1 | 0.086 | 2844.25 | 137.26 | 107.55 |
| 10 | A2.1 | 0.086 | 2868.23 | 137.68 | 110.67 |
| 10 | A2.2 | 0.086 | 2851.21 | 137.72 | 110.78 |
| 10 | B.2 | 0.086 | 2851.51 | 137.52 | 111.19 |
| 10 | A.2 | 0.086 | 2713.25 | 137.89 | 108.58 |
| 11 | B.1 | 0.095 | 2914.70 | 137.23 | 103.10 |
| 11 | A.1 | 0.095 | 2940.83 | 137.71 | 106.43 |
| 11 | A2.1 | 0.095 | 2809.47 | 137.75 | 106.74 |
| 11 | A2.2 | 0.095 | 2838.34 | 137.52 | 107.12 |
| 11 | A.2 | 0.095 | 2826.46 | 138.22 | 107.66 |
| 11 | B.2 | 0.095 | 2936.77 | 137.30 | 104.74 |

#### Kết luận theo quy tắc đăng ký

| số đo | ngưỡng % | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | trung vị A/B chưa lọc % | kết luận |
|---|---:|---:|---:|---:|---:|---:|---|
| P2 lưới 12.000 ô chữ, encode | +2 | 7 | -0.50 | 5 | -1.32..+0.33 | -1.47 | KHÔNG KẾT LUẬN ĐƯỢC |
| P2 400 hình (M = 0), encode | +2 | 12 | +0.47 | 12 | +0.08..+0.21 | +0.47 | ĐẠT |
| P7 damage 10.000 segment | +5 | 9 | +3.62 | 11 | -0.51..+0.51 | +3.61 | ĐẠT |

## 4. Đo lại clip P2 (2026-12-24, #307)

Lượt `clip-grid-measure` trên home1, một lượt duy nhất theo đăng ký ở 1.5, `REMOTE_EXIT=0`, công cụ ở `2755828f`. Lệnh:
`python3 kit/run.py clip-p2`. Nhị phân `frame_report` của A, B, A' trùng sha256 với lượt ở phần 3.

| Mã | Trung vị A/B, vòng sạch | Ngưỡng | Vòng sạch A/B, A/A' (cần ≥ 8) | IQR A/A' | Kết luận |
|---|---:|---:|---:|---:|---|
| P2, 400 hình (M = 0) | +0,31 % | +2 % | 11, 11 | −0,19..+0,04 % | đạt |
| P2, lưới 12.000 ô chữ | +0,05 % | +2 % | **4, 5** | −0,39..+1,40 % | không kết luận được |
| **P2 (cần cả hai)** | | | | | **KHÔNG KẾT LUẬN ĐƯỢC** |

- Vòng 6 bị loại vì `tải_ngoài` 3,925 lõi: có việc khác chạy trên home1 dù cổng là độc quyền; chưa rõ việc gì. Điều này không đổi
  kết luận: nếu vòng 6 không có tải và vẫn cho đúng các số đó thì cảnh lưới cũng chỉ có 5 và 6 vòng sạch.
- Các vòng còn lại (`tải_ngoài` ≤ 0,400) bị loại vì hai lần cùng loại lệch quá 3 %, như lượt trước. Máy vắng không chữa được nhiễu này.
- Trung vị của cảnh lưới không cho thấy dấu hiệu chậm hơn ở cả hai lượt, nhưng theo quy tắc đăng ký thì đó không phải bằng chứng đạt.
  Không gộp vòng của hai lượt và không đo thêm lượt cùng thiết kế. #307 còn mở; muốn kết luận cần đăng ký thiết kế khác trước.

Điều kiện lượt đo:

```text
mode clip
A  11fb27fa1366811fc9089a236a57441259634a0a
B  5be570a8eb4118b2a110a3fa20a462948c76bd1a
A2 11fb27fa1366811fc9089a236a57441259634a0a
tools 2755828fc253dedb4bd2898effd128d724d3b01e

nproc 28, ghim lõi 24-27, smoke False
798484783653ac42a10eb984a75f2bb8da7cc9663f005ec7fd9994bd496fab69  A2 example
2bb73e2fbc05be30c7845e4f50507d3783a8837082038bb744e31492c8fe6496  B example
798484783653ac42a10eb984a75f2bb8da7cc9663f005ec7fd9994bd496fab69  A example
LOAD_WAIT=ok
loadavg (0.26025390625, 3.15771484375, 3.89794921875)
vòng 0 xong, 370 s, tải_ngoài 0.051
vòng 1 xong, 371 s, tải_ngoài 0.049
vòng 2 xong, 370 s, tải_ngoài 0.045
vòng 3 xong, 370 s, tải_ngoài 0.052
vòng 4 xong, 370 s, tải_ngoài 0.045
vòng 5 xong, 371 s, tải_ngoài 0.400
vòng 6 xong, 376 s, tải_ngoài 3.925
vòng 7 xong, 370 s, tải_ngoài 0.043
vòng 8 xong, 371 s, tải_ngoài 0.055
vòng 9 xong, 371 s, tải_ngoài 0.048
vòng 10 xong, 371 s, tải_ngoài 0.049
vòng 11 xong, 371 s, tải_ngoài 0.044
```

#### Số của từng lần chạy, lượt đo lại (µs)

| vòng | lần | tải_ngoài | lưới | M = 0 |
|---:|---|---:|---:|---:|
| 0 | A2.1 | 0.051 | 2893.21 | 137.94 |
| 0 | A.1 | 0.051 | 2885.41 | 138.01 |
| 0 | B.1 | 0.051 | 2800.82 | 137.23 |
| 0 | B.2 | 0.051 | 2862.46 | 137.41 |
| 0 | A.2 | 0.051 | 2829.79 | 137.99 |
| 0 | A2.2 | 0.051 | 2844.46 | 137.99 |
| 1 | A2.1 | 0.049 | 2853.89 | 138.00 |
| 1 | B.1 | 0.049 | 2860.85 | 137.37 |
| 1 | A.1 | 0.049 | 2877.82 | 137.87 |
| 1 | A.2 | 0.049 | 2774.91 | 138.30 |
| 1 | B.2 | 0.049 | 2890.26 | 137.49 |
| 1 | A2.2 | 0.049 | 2914.95 | 138.24 |
| 2 | A.1 | 0.045 | 2734.31 | 138.00 |
| 2 | A2.1 | 0.045 | 2875.39 | 138.28 |
| 2 | B.1 | 0.045 | 2843.78 | 137.41 |
| 2 | B.2 | 0.045 | 2918.57 | 137.56 |
| 2 | A2.2 | 0.045 | 2862.00 | 138.19 |
| 2 | A.2 | 0.045 | 2871.52 | 137.88 |
| 3 | B.1 | 0.052 | 2698.57 | 137.64 |
| 3 | A2.1 | 0.052 | 2848.65 | 138.03 |
| 3 | A.1 | 0.052 | 2775.47 | 137.89 |
| 3 | A.2 | 0.052 | 2886.21 | 138.06 |
| 3 | A2.2 | 0.052 | 2795.93 | 137.78 |
| 3 | B.2 | 0.052 | 2857.20 | 137.45 |
| 4 | A.1 | 0.045 | 2853.93 | 138.42 |
| 4 | B.1 | 0.045 | 2764.31 | 137.19 |
| 4 | A2.1 | 0.045 | 2848.04 | 137.65 |
| 4 | A2.2 | 0.045 | 2780.95 | 137.84 |
| 4 | B.2 | 0.045 | 2937.10 | 137.43 |
| 4 | A.2 | 0.045 | 2853.70 | 138.32 |
| 5 | B.1 | 0.400 | 2856.09 | 137.53 |
| 5 | A.1 | 0.400 | 2853.42 | 137.75 |
| 5 | A2.1 | 0.400 | 2766.31 | 137.73 |
| 5 | A2.2 | 0.400 | 2810.61 | 137.82 |
| 5 | A.2 | 0.400 | 2813.69 | 137.91 |
| 5 | B.2 | 0.400 | 2887.20 | 137.90 |
| 6 | A2.1 | 3.925 | 2804.75 | 144.40 |
| 6 | A.1 | 3.925 | 2925.91 | 144.93 |
| 6 | B.1 | 3.925 | 2974.48 | 143.41 |
| 6 | B.2 | 3.925 | 2930.63 | 140.25 |
| 6 | A.2 | 3.925 | 2887.67 | 137.65 |
| 6 | A2.2 | 3.925 | 2881.83 | 138.03 |
| 7 | A2.1 | 0.043 | 2843.91 | 137.99 |
| 7 | B.1 | 0.043 | 2859.76 | 137.31 |
| 7 | A.1 | 0.043 | 2810.11 | 137.66 |
| 7 | A.2 | 0.043 | 2825.67 | 137.83 |
| 7 | B.2 | 0.043 | 2822.98 | 137.73 |
| 7 | A2.2 | 0.043 | 2860.49 | 137.77 |
| 8 | A.1 | 0.055 | 2890.75 | 137.91 |
| 8 | A2.1 | 0.055 | 2826.74 | 138.43 |
| 8 | B.1 | 0.055 | 2909.02 | 137.70 |
| 8 | B.2 | 0.055 | 2850.92 | 137.62 |
| 8 | A2.2 | 0.055 | 2859.12 | 137.88 |
| 8 | A.2 | 0.055 | 2784.48 | 137.75 |
| 9 | B.1 | 0.048 | 2916.56 | 137.96 |
| 9 | A2.1 | 0.048 | 2800.22 | 138.01 |
| 9 | A.1 | 0.048 | 2737.81 | 137.95 |
| 9 | A.2 | 0.048 | 2850.31 | 137.82 |
| 9 | A2.2 | 0.048 | 2909.63 | 138.27 |
| 9 | B.2 | 0.048 | 2816.71 | 137.06 |
| 10 | A.1 | 0.049 | 2876.07 | 138.06 |
| 10 | B.1 | 0.049 | 2776.89 | 137.55 |
| 10 | A2.1 | 0.049 | 2906.87 | 137.94 |
| 10 | A2.2 | 0.049 | 2798.52 | 138.11 |
| 10 | B.2 | 0.049 | 2848.69 | 137.59 |
| 10 | A.2 | 0.049 | 2802.84 | 138.33 |
| 11 | B.1 | 0.044 | 2788.69 | 137.55 |
| 11 | A.1 | 0.044 | 2874.02 | 137.75 |
| 11 | A2.1 | 0.044 | 2834.73 | 138.05 |
| 11 | A2.2 | 0.044 | 2906.89 | 137.99 |
| 11 | A.2 | 0.044 | 2863.41 | 137.73 |
| 11 | B.2 | 0.044 | 2946.85 | 137.59 |

#### Kết luận theo quy tắc đăng ký, lượt đo lại

| số đo | ngưỡng % | vòng sạch A/B | trung vị A/B % | vòng sạch A/A' | IQR A/A' % | trung vị A/B chưa lọc % | kết luận |
|---|---:|---:|---:|---:|---:|---:|---|
| P2 lưới 12.000 ô chữ, encode | +2 | 4 | +0.05 | 5 | -0.39..+1.40 | -1.08 | KHÔNG KẾT LUẬN ĐƯỢC |
| P2 400 hình (M = 0), encode | +2 | 11 | +0.31 | 11 | -0.19..+0.04 | +0.29 | ĐẠT |
