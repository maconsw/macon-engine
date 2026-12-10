# Stress GPU / bộ nhớ dài hạn (cách chạy và số đo)

Mục tiêu: tìm rò rỉ bộ nhớ và hành vi tài nguyên khi vẽ liên tục lâu. Số đo dưới đây là **một máy** (Windows 11, NVIDIA GeForce RTX 5060 8 GiB + WARP, bản debug/release ghi từng dòng), ngày 2026-12-10, không phải máy tham chiếu.

## Công cụ

1. **Example `soak`** (`crates/macon-engine/examples/soak.rs`): vẽ cảnh 200 hình + 50 dòng chữ đổi mỗi khung + 1 viewport, in RSS và bộ đếm tài nguyên theo chu kỳ, đo RSS mới ngay lúc thoát và so với RSS sau 20% thời gian đầu, thoát mã 1 nếu tăng quá `--max-growth-mib` (mặc định 32).
   ```
   cargo run --release --example soak -- --seconds 600 --report 30            # adapter mặc định (GPU thật)
   cargo run --release --example soak -- --seconds 600 --report 30 --software # WARP / lavapipe
   ```
   Đặt `MACON_REQUIRE_GPU=1` để thiếu adapter là lỗi thay vì `SKIPPED`.
2. **Test QA nặng** (đang `#[ignore]`, không chạy trong CI), dùng adapter phần mềm:
   ```
   MACON_REQUIRE_GPU=1 cargo test -p macon-engine --test hardening_repro2 --locked -- --include-ignored --test-threads=1 --nocapture qa_hr2_e1   # 5000 khung cảnh ổn định
   MACON_REQUIRE_GPU=1 cargo test -p macon-engine --test hardening_repro2 --locked -- --include-ignored --test-threads=1 --nocapture qa_hr2_c3   # 4000 khung chữ mới mỗi khung
   ```
3. **VRAM** (chỉ NVIDIA, bộ nhớ dùng chung toàn máy): lấy mẫu `nvidia-smi` song song với `soak` (bash):
   ```
   ./target/release/examples/soak.exe --seconds 600 --report 30 > soak.log &
   pid=$!; while kill -0 $pid 2>/dev/null; do
     echo "$(date +%s),$(nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits | head -1)" >> vram.csv; sleep 5; done
   ```
   Engine **không** đo được VRAM của riêng tiến trình: `gpu_bytes_held` là ước tính engine tự quản lý (atlas, texture viewport, buffer), không phải VRAM thật. Trên Windows/WDDM `nvidia-smi` không báo theo tiến trình cho tác vụ đồ hoạ, nên `memory.used` gồm cả ứng dụng khác (trình duyệt...): chỉ so sánh đầu/cuối khi máy rảnh.
4. Khác đã có: `examples/offscreen_threads` (nhiều luồng/renderer), `examples/benchmark` và `tail_spikes` (độ trễ, đuôi), `spikes/gpu-stress` (wgpu thuần).

Thời lượng gợi ý: 10 phút cho mỗi lần chạy thường; 1 giờ cho kiểm trước phát hành. Số đo bên dưới chỉ 60-322 giây (chưa phải soak dài).

## Số đo (chạy lại ngày 2026-12-10, 23:33-23:42 giờ máy)

Mọi số dưới đây đến từ lần chạy mới trên máy ghi ở đầu tài liệu; các số của lần đo trước đã bỏ (không đo lại được thì không giữ). RSS cuối của `soak` là mẫu đo MỚI ngay lúc thoát vòng lặp (không dùng lại mẫu của chu kỳ báo cáo trước). Đặt `MACON_REQUIRE_GPU=1` cho cả bốn lần chạy; `soak` build `--release`, hai test chạy bản debug.

| Lần chạy (lệnh) | Giờ xong | Kết quả |
|---|---|---|
| `soak --seconds 100 --report 10` (RTX 5060) | 23:35:47 | 18.239 khung trong 103,8 s; RSS sau khởi động 164 -> cuối (đo lúc thoát) 164 MiB (tăng -1, đỉnh 165); `gpu_bytes_held` 4.626.304 B không đổi; cache glyph 102 -> 108 (bão hoà); `SOAK OK`. Tốc độ 198-288 khung/s trong 70 s đầu rồi tụt còn 21-83 khung/s ở ~35 s cuối (không xác định nguyên nhân; GPU dùng chung với ứng dụng khác, không đo): số khung/s ở lần này **không** đại diện cho tốc độ ổn định |
| `soak --seconds 60 --report 10 --software` (WARP) | 23:36:49 | 1.412 khung trong 60,1 s (~26 khung/s); RSS 96 -> 97 MiB (tăng +1); `gpu_bytes_held` 4.626.304 B không đổi; cache glyph 99 -> 102; `SOAK OK` |
| `cargo test -p macon-engine --test hardening_repro2 --locked -- --include-ignored --test-threads=1 --nocapture qa_hr2_e1` (WARP, debug) | 23:37:12 | 5000 khung trong 21,7 s; RSS 265 (khung 0) -> 267 (khung 1000) -> 258 MiB (khung 1500 đến 4999, phẳng); `buffers_created` 20.000, `viewport_textures` 1, `gpu_bytes_held` 4.274.304 B không đổi; `ok` |
| `... qa_hr2_c3` (WARP, debug) | 23:42:35 | 322,3 s; RSS 264 (khung 0) -> 262 MiB (đến khung 3500, mẫu cuối của test; test không in RSS ở khung 3999); cache glyph tăng 85 -> 2866, bị chặn bởi giới hạn cache; `ok` |

`nvidia-smi memory.used` **không** lấy lại lần này nên không có số VRAM toàn máy trong tài liệu (cách lấy ở mục Công cụ).

Kết luận có bằng chứng: trong các lần chạy ngắn trên (60-322 s), RSS không tăng quá 2 MiB so với mức sau khởi động và bộ đếm tài nguyên engine phẳng. Chưa chứng minh gì về chạy hàng giờ, về VRAM thật của tiến trình, hay về các GPU khác.

## Giới hạn

- Chỉ **một máy**: GPU NVIDIA RTX 5060 + WARP (Windows); lavapipe chạy ở CI nhưng không có số đo soak dài. **GPU Intel/AMD: BLOCKED** (không có phần cứng); macOS và Linux desktop thật: chưa chạy.
- RSS chỉ đo được trên Windows (`tasklist`) và Linux (`/proc/self/status`).
- Soak chạy đường offscreen; đường cửa sổ (present, surface lost, sleep/resume) cần chạy tay và chưa có số đo.
- Không có VRAM theo tiến trình (xem trên); số `nvidia-smi` là toàn máy.
