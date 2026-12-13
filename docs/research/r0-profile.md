# R0-PROFILE: chi phí profiler khung và chi phí chép cả khung

WP R0-PROFILE của ADR 0017 (QĐ-14, QĐ-14.1, QĐ-15, phần chép của QĐ-9.2). Đây là SỐ ĐO của một máy, không phải
ngân sách. Không dùng thời gian làm cổng CI (QĐ-16).

## Máy, commit, cách chạy

- Windows 11, NVIDIA GeForce RTX 5060, driver 610.88; `--release`. Chạy qua `pm/tools/gpu-run.sh` (khoá GPU, một lượt
  mỗi lần, `CARGO_BUILD_JOBS=2`), 2026-12-13 15:03–15:11, HEAD `1b95477` (bản có profiler) và `036daef` (bản trước,
  `origin/main` lúc tách nhánh). Log gốc: `pm/macon-engine/results/gpu-r0-profile.log` (ngoài repo).
- Tải: lưới terminal 60 hàng x 200 cột (12.000 ô), một `TextPrimitive` mỗi hàng (`rows`), font Be Vietnam Pro nhúng,
  `Monospace` 14 dp, scale 1. Dùng chung `examples/term_grid_bench/workload.rs`.
- Máy dev có tải nền (agent khác); số giữa các lần chạy dao động tới khoảng ±7 %.

## 1. Chi phí theo mức đo, trong cùng tiến trình

`cargo run --release -p macon-engine --example frame_report -- overhead --frames 60 --rounds 10`: MỘT
`OffscreenRenderer`, đổi mức xen kẽ theo khối 60 khung, 10 vòng (600 khung mỗi mức), thứ tự mức xoay mỗi vòng. Thời
gian là đồng hồ tường của cả `render` (gồm đọc ảnh về CPU), khung `steady` đã ấm (không shape lại, glyph đã ở atlas).

| mức | p50 ms | p95 ms | p99 ms | n | p50 so với Off | trung bình ms | trung bình so với Off |
|---|---:|---:|---:|---:|---:|---:|---:|
| Off | 4.325 | 4.830 | 5.159 | 600 | +0.00 % | 4.395 | +0.00 % |
| Counters | 4.366 | 4.914 | 5.241 | 600 | +0.94 % | 4.429 | +0.77 % |
| Timings | 4.313 | 4.982 | 5.354 | 600 | −0.28 % | 4.399 | +0.11 % |
| GpuTimings | 4.433 | 5.136 | 5.507 | 600 | +2.48 % | 4.521 | +2.88 % |

- `Counters` và `Timings` nằm trong khoảng ±1 % so với `Off` (p50 và trung bình). `Timings` không chậm hơn `Counters` một
  cách đo được: vài lần `Instant::now` mỗi khung nhỏ hơn nhiễu.
- `GpuTimings` thêm khoảng 2,5–2,9 %: một submit resolve và một `map_async` mỗi lần thử, và vì offscreen chờ GPU lúc đọc
  ảnh nên phần này nằm trên đường găng. Ở cửa sổ phần đọc về không chặn; số đo trên cửa sổ thật ở mục 5.1.
- Bộ đếm ở mọi mức là phép cộng số nguyên trên đường vẽ (kể cả `Off`, chỉ không công bố), nên `Off` so với `Counters`
  chỉ khác ở việc đọc `TextSystem::stats` hai lần mỗi lần thử.

Phân rã pha (từ `FrameReport` cùng lượt, 600 khung mỗi mức):

| mức | pha | n | p50 ms | p95 ms | p99 ms | max ms |
|---|---|---:|---:|---:|---:|---:|
| Timings | khung (CPU, cả `render`) | 600 | 4.056 | 4.645 | 4.947 | 5.657 |
| Timings | khoảng present | 590 | 4.311 | 4.990 | 5.341 | 5.985 |
| Timings | encode | 600 | 0.893 | 1.221 | 1.439 | 2.527 |
| Timings | upload | 600 | 0.121 | 0.137 | 0.147 | 0.166 |
| GpuTimings | khung (CPU) | 600 | 4.164 | 4.802 | 5.126 | 6.144 |
| GpuTimings | encode | 600 | 0.917 | 1.294 | 1.480 | 1.620 |
| GpuTimings | upload | 600 | 0.123 | 0.139 | 0.150 | 0.182 |
| GpuTimings | GPU (render pass) | 600 | 0.023 | 0.025 | 0.025 | 0.034 |

Bộ đếm mỗi khung (tất định): 60 primitive, 1 lượt vẽ, 1 pass, 630.720 byte instance, 630.720 byte tải lên (glyph đã ở
atlas nên không có byte atlas). Ở offscreen, phần lớn thời gian `render` là đọc ảnh về CPU (khung − encode − upload),
không phải vẽ: GPU chỉ bận khoảng 0,02 ms.

## 2. Trước/sau: `term_grid_bench`, bản trước profiler so với bản có profiler

Cùng nhị phân `term_grid_bench`, build từ `036daef` ("trước") và `1b95477` với `--profile off|counters|timings|gpu`
("sau"); `--modes rows --scenarios steady,churn --frames 240`, đường GPU (`OffscreenRenderer::render`, gồm đọc ảnh về).
Ba lượt, xen kẽ trước/sau trong mỗi lượt. Ô là trung vị ms/khung của lượt đó.

| kịch bản | bản | lượt 1 | lượt 2 | lượt 3 | nhỏ nhất | trung vị |
|---|---|---:|---:|---:|---:|---:|
| steady | trước | 4.693 | 4.358 | 4.591 | 4.358 | 4.591 |
| steady | sau, Off | 4.833 | 4.358 | 4.510 | 4.358 | 4.510 |
| steady | sau, Counters | 5.091 | 4.708 | 4.354 | 4.354 | 4.708 |
| steady | sau, Timings | 4.897 | 4.334 | 4.460 | 4.334 | 4.460 |
| steady | sau, GpuTimings | 4.603 | 4.315 | 5.318 | 4.315 | 4.603 |
| churn | trước | 11.072 | 10.094 | 10.464 | 10.094 | 10.464 |
| churn | sau, Off | 12.794 | 10.775 | 9.672 | 9.672 | 10.775 |
| churn | sau, Counters | 12.384 | 9.876 | 9.789 | 9.789 | 9.876 |
| churn | sau, Timings | 11.576 | 9.583 | 10.736 | 9.583 | 10.736 |
| churn | sau, GpuTimings | 10.396 | 9.461 | 9.813 | 9.461 | 9.813 |

- `steady`, `Off` so với trước: nhỏ nhất 4.358 so với 4.358 (0,0 %), trung vị 4.510 so với 4.591 (−1,8 %).
- `churn`: nhỏ nhất 9.672 so với 10.094 (−4,2 %), trung vị 10.775 so với 10.464 (+3,0 %).
- Kết luận trung thực: giữa các tiến trình, nhiễu lượt-với-lượt (tới ±7 %) lớn hơn ngưỡng 1 %, nên phép đo này KHÔNG
  phân giải được 1 %; nó chỉ cho thấy không có chênh lệch lớn hơn nhiễu. Bằng chứng chặt hơn cho ngưỡng 1 % là mục 1
  (cùng tiến trình, xen kẽ): `Counters`/`Timings` trong ±1 % so với `Off`. Chưa có phép đo so trực tiếp `Off` với bản
  trước ở độ phân giải 1 % (cần nhiều lượt hơn trên máy rảnh).

## 3. Chi phí chép cả khung (đầu vào cho điểm quyết D1, QĐ-9.2)

`cargo run --release -p macon-engine --example frame_report -- copy --frames 50 --rounds 4`: 200 khung mỗi ô (bỏ 10
khung khởi động). `D` là đường vẽ thẳng: engine vẽ lưới terminal phủ cả khung (`OffscreenRenderer`, `GpuTimings`; GPU là
`FrameStats::gpu`, CPU là `encode_ns + upload_ns`, gồm submit). Chép đo bằng wgpu trực tiếp, cùng adapter, `Rgba8UnormSrgb`:
`copy_texture_to_texture` (đo giữa hai pass đánh dấu rỗng trên đích, nên gồm chi phí hai pass rỗng) và một pass blit 1:1
toàn khung (`textureLoad`, không trộn). Damage 100 %.

Phạm vi CPU của ba đường KHÔNG hoàn toàn như nhau; cả ba đều không gồm chờ GPU:

- D = `encode_ns + upload_ns` của engine: dựng instance, ghi atlas glyph, tạo và ghi buffer, ghi lệnh vẽ và `queue.submit`
  của lệnh vẽ (`draw.rs`). KHÔNG gồm encoder và `queue.submit` của phần resolve timestamp: chúng chạy sau đó, trong
  `submit_frame_timing` (`offscreen.rs`).
- Hai đường chép (ví dụ `frame_report`): tạo encoder, ghi lệnh, `resolve_query_set` + `copy_buffer_to_buffer` và MỘT
  `queue.submit` gồm cả resolve. Nên CPU của đường chép tính CAO hơn D một phần resolve (chưa đo riêng phần này), còn D có
  thêm việc dựng instance và tải lên mà đường chép không có.
- Giới hạn: so CPU giữa D và chép chỉ đáng tin ở bậc độ lớn (chép nhỏ hơn D hàng chục lần), không so sát từng chữ số. Chưa
  chạy lại phép đo với phạm vi thống nhất. Cột GPU không bị ảnh hưởng (timestamp quanh pass hoặc quanh lệnh chép).

(Bản đầu của phép đo này lấy
mốc CPU của hai đường chép TRƯỚC `queue.submit`, nên báo 0,002–0,003 ms thấp hơn thật; đã sửa ví dụ để đo sau submit
và chạy lại, 2026-12-13 18:03–18:10, HEAD `d3180df` cộng bản sửa `frame_report`; log gốc
`pm/macon-engine/results/gpu-r0-profile-copy-r1.log`, ngoài repo.)

| độ phân giải | đường | GPU p50 ms | GPU p95 ms | GPU p99 ms | CPU p50 ms | CPU p95 ms | CPU p99 ms |
|---|---|---:|---:|---:|---:|---:|---:|
| 1920x1080 | D: vẽ lưới 62x161 | 0.019 | 0.021 | 0.022 | 1.466 | 7.049 | 12.636 |
| 1920x1080 | chép `copy_texture_to_texture` | 0.019 | 0.019 | 0.020 | 0.112 | 0.236 | 0.384 |
| 1920x1080 | chép bằng pass blit | 0.017 | 0.017 | 0.018 | 0.079 | 0.101 | 0.150 |
| 3840x2160 | D: vẽ lưới 124x322 | 0.065 | 0.065 | 0.067 | 4.762 | 5.917 | 6.651 |
| 3840x2160 | chép `copy_texture_to_texture` | 0.063 | 0.064 | 0.210 | 0.097 | 0.110 | 0.128 |
| 3840x2160 | chép bằng pass blit | 0.064 | 0.064 | 0.064 | 0.079 | 0.100 | 0.117 |

- F (vẽ lên `R` + chép) ≈ D + chép. Với cảnh terminal này: GPU 1080p 0,019 → khoảng 0,038 ms, 4K 0,065 → khoảng
  0,128 ms (gần gấp đôi GPU của D), nhưng tuyệt đối dưới 0,13 ms. CPU của chép (ghi lệnh + submit, gồm resolve) là 0,08–0,11 ms,
  vẫn nhỏ so với CPU encode + upload của D (1,5 ms ở 1080p, 4,8 ms ở 4K, p50). CPU của D dao động giữa hai lượt chạy
  (1080p p50 0,82 → 1,47 ms) vì tải nền của máy dev (p95/p99 1080p ở lượt này là 7,0/12,6 ms): đọc là bậc độ lớn, không
  phải số chặt. Chép bằng blit và bằng `copy_texture_to_texture` ngang nhau trên RTX 5060.
- Chi phí chép không phụ thuộc cảnh (chỉ phụ thuộc số pixel); GPU của D thì có. Cảnh nặng hơn về GPU (nhiều lớp, viewport)
  thì tỉ lệ chép/D nhỏ hơn.
- Chưa đo: P (vẽ một phần), các tỷ lệ 1/5/25/50 % và cảnh Settings (thuộc E-D4); swapchain thật có `COPY_DST` hay không
  (cần cửa sổ; QĐ-9 chọn blit khi không có).

## 4. Phần mềm (lavapipe) và CI

- `llvmpipe (LLVM 15.0.7, 256 bits)` trên máy build home1 CÓ `TIMESTAMP_QUERY`: `frame_report overhead --software` cho
  20/20 mẫu GPU. Mục "lavapipe có timestamp không" của ADR 0017 ("Chưa kiểm chứng") vì vậy đã có câu trả lời cho bản
  llvmpipe đó; bản trên CI (Ubuntu) chưa kiểm riêng, test `gpu_sample_matches_the_attempt_that_submitted_it` tự bỏ phần
  GPU (`SKIPPED-CAPABILITY`) nếu thiếu.
- Test chỉ so bộ đếm và id (QĐ-16): `frame_counters_are_equal_across_two_runs_of_the_same_scene` (hai lần chạy cùng cảnh
  trên adapter phần mềm cho bộ đếm bằng nhau), test id khung (`platform`, `headless`, `tests/headless.rs`).

## 5. Chưa đo / chưa xác minh

- Đã đo: cửa sổ thật trên RTX 5060, hai lượt (mục 5.1).
- Chưa xác minh: ánh xạ `FrameAttemptOutcome` với `Lost`/`Outdated` thật (chưa tái hiện được lỗi surface thật trong lượt
  đo); nguyên nhân mất 23–25 % mẫu GPU; vì sao nhịp khung khác nhau giữa hai lượt; phạm vi mà timestamp GPU bao trùm.
- So `Off` với bản trước ở độ phân giải 1 % giữa các tiến trình (mục 2).

### 5.1 Kết quả `frame_report window` trên cửa sổ thật (2026-12-13)

Máy: Windows 11, RTX 5060, `--release`, commit `833235a`, lệnh `window --seconds 10 --level gpu`, chạy qua `pm/tools/gpu-run.sh`
(khoá GPU). Cửa sổ do script Python của PM điều khiển theo lệnh của chủ dự án: đưa cửa sổ lên trên cùng; lượt 2 thu nhỏ
cửa sổ 3 giây rồi hiện lại. Máy không chạy việc nặng khác trong lúc đo. Mỗi lượt chỉ một lần chạy, chưa lặp.

| | Lượt 1 (cửa sổ ở trên cùng) | Lượt 2 (thu nhỏ 3 s ở giữa) |
|---|---|---|
| thời gian tường | 10,8 s | 11,0 s |
| khung vẽ / present | 685 / 685 | 1342 / 1341 |
| kết quả | `Presented` 685 | `Presented` 1341, `SkippedHidden` 1 |
| khung (CPU) p50 / p99 | 16,05 / 51,25 ms | 4,82 / 6,03 ms |
| khoảng present p50 / max | 16,55 / 100,5 ms | 4,99 / 3013 ms |
| acquire p50 | 14,52 ms | 3,34 ms |
| GPU (timestamp) p50 | 0,023 ms | 0,023 ms |
| mẫu GPU ghép được / bị bỏ | 528 / 156 | 998 / 342 |

Đọc kết quả, theo thứ tự chắc chắn giảm dần:

- Vòng timestamp không chặn chạy được trên driver thật: có mẫu GPU ở cả hai lượt, `không ghép được 0`, `id thiếu 0`.
- Khi thu nhỏ cửa sổ: lần present kế tiếp cách 3013 ms (đúng 3 s thu nhỏ), một lần thử `SkippedHidden`, đo vẫn kết thúc đúng giờ
  nhờ hẹn giờ độc lập redraw (không treo).
- 23–25 % mẫu GPU bị bỏ (156/684, 342/1340): chưa điều tra nguyên nhân. Theo mã, `gpu_samples_dropped` chỉ đếm hai loại: mẫu
  đọc về lỗi (map lỗi hoặc không lấy được vùng nhớ), và mẫu cũ hơn bị loại khi nhiều mẫu cùng sẵn sàng trong một lần thu (chỉ
  giữ mẫu mới nhất). Vòng query đầy KHÔNG vào số này: khi đó pass không được đo và đếm ở `gpu_passes_untimed`, một cơ chế khác. Hai
  loại trong `gpu_samples_dropped` hiện chưa tách bộ đếm nên chưa biết tỷ lệ của từng loại. Việc cần làm trước khi dùng cột GPU làm
  ngân sách (chưa làm): tách hai bộ đếm đó rồi đo lại.
- Nhịp khung khác hẳn giữa hai lượt (khoảng 16,5 ms so với 5,0 ms): chưa giải thích được (có thể màn hình/tần số quét hoặc
  chế độ đồng bộ dọc thay đổi giữa hai lượt). Không so sánh hai cột này như cùng điều kiện.
- GPU p50 0,023 ms cho lưới 60×200 rất nhỏ so với pha `encode` 1,1 ms: nên đối chiếu phạm vi mà timestamp bao trùm (mọi pass hay
  chỉ một phần) trước khi dùng con số.
- Câu "Ít khung so với 10 s..." in ra ở cả hai lượt là câu giải thích cố định của công cụ, không phải cảnh báo thực.
- Chưa kiểm: ánh xạ lỗi surface `Lost`/`Outdated` thật (không tái hiện được), nhiều màn hình, tần số quét khác.

### Cách chạy phép đo cửa sổ thật (~3 phút, cần người ngồi máy)

Một lệnh (Windows 11, máy có GPU và màn hình; không chạy trên CI, không chạy qua SSH):

```sh
cargo run --release -p macon-engine --example frame_report -- window --seconds 10 --level gpu
```

1. Cửa sổ mở, vẽ liên tục lưới 60×200 trong 10 giây rồi tự đóng và in bảng. Hết giờ do một hẹn giờ của
   engine (`Context::set_timer_after`), độc lập với redraw, nên che hoặc thu nhỏ cửa sổ cũng không làm lệnh treo.
2. Lượt 1: để cửa sổ hiện ở trên cùng, không đụng chuột. Lượt 2 (cùng lệnh): giữa chừng thu nhỏ cửa sổ hoặc
   che bằng cửa sổ khác vài giây rồi hiện lại. Dòng "thời gian tường … app vẽ N khung" cho biết phép đo có bị
   che không (lượt 1 phải thấy N cỡ 600 ở 60 Hz).
3. Dán hai bảng vào mục này và đối chiếu: `present` gần bằng số lần thử; `khoảng present` p50 quanh chu kỳ vsync;
   `mẫu GPU` > 0 và `không ghép được` nhỏ; lượt che có thể có `SkippedHidden`, và `id thiếu` vẫn 0; không có dòng
   "GPU đo MỘT PHẦN" (lưới này chỉ dùng vài pass, ít hơn trần 16 pass mỗi lần thử).
4. Ghi lại cả điều không đạt; không sửa số cho đẹp.

Trạng thái: đã đo một lượt mỗi kiểu trên RTX 5060 (mục 5.1, chưa lặp). Còn chưa xác minh: `Lost`/`Outdated` thật, nguyên
nhân mất 23–25 % mẫu GPU, nhịp khung khác nhau giữa hai lượt và phạm vi timestamp GPU (xem mục 5); cột GPU chưa nên dùng làm
ngân sách tới khi xong các việc đó.
