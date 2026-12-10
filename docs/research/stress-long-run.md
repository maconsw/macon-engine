# Stress GPU / bộ nhớ dài hạn (cách chạy và số đo)

Mục tiêu: tìm rò rỉ bộ nhớ và hành vi tài nguyên khi vẽ liên tục lâu. Số đo dưới đây là **một máy** (Windows 11, NVIDIA GeForce RTX 5060 8 GiB + WARP, bản debug/release ghi từng dòng), ngày 2026-12-10, không phải máy tham chiếu.

## Công cụ

1. **Example `soak`** (`crates/macon-engine/examples/soak.rs`): vẽ cảnh 200 hình + 50 dòng chữ đổi mỗi khung + 1 viewport, in RSS và bộ đếm tài nguyên theo chu kỳ, so RSS cuối với RSS sau 20% thời gian đầu, thoát mã 1 nếu tăng quá `--max-growth-mib` (mặc định 32).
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

Thời lượng gợi ý: 10 phút cho mỗi lần chạy thường; 1 giờ cho kiểm trước phát hành. Số đo bên dưới chỉ 60-120 giây (chưa phải soak dài).

## Số đo (2026-12-10)

| Chạy | Kết quả |
|---|---|
| `soak --seconds 100`, RTX 5060 (release) | 27.536 khung, ~270-287 khung/s; RSS 204 -> 203 MiB (tăng ~0); `gpu_bytes_held` 4,6 MB không đổi; cache glyph 102-108 (bão hoà); `SOAK OK` |
| `soak --seconds 60 --software`, WARP (release) | 1.547 khung, ~24-27 khung/s; RSS 97 -> 97 MiB; `SOAK OK` |
| `qa_hr2_e1` 5000 khung, WARP (debug) | 22,7 s; RSS 264 -> 257 MiB (phẳng, không tăng); `buffers_created` 20.000, `viewport_textures` 1, `gpu_bytes_held` 4,27 MB không đổi |
| `qa_hr2_c3` 4000 khung chữ mới, WARP (debug) | 218 s; RSS 261 -> 263 MiB; cache glyph tăng 85 -> 2866 (bị chặn bởi giới hạn cache, không cấp phát vô hạn) |
| `nvidia-smi memory.used` toàn máy trong `soak` RTX 100 s | 1.352 MiB (đầu) -> 1.519 MiB (cuối), dao động 1.352-3.514 MiB do ứng dụng khác trong máy: **không** quy được cho engine |

Kết luận có bằng chứng: trong các lần chạy ngắn trên, RSS không tăng và bộ đếm tài nguyên engine phẳng. Chưa chứng minh gì về chạy hàng giờ, về VRAM thật của tiến trình, hay về các GPU khác.

## Giới hạn

- Chỉ **một máy**: GPU NVIDIA RTX 5060 + WARP (Windows); lavapipe chạy ở CI nhưng không có số đo soak dài. **GPU Intel/AMD: BLOCKED** (không có phần cứng); macOS và Linux desktop thật: chưa chạy.
- RSS chỉ đo được trên Windows (`tasklist`) và Linux (`/proc/self/status`).
- Soak chạy đường offscreen; đường cửa sổ (present, surface lost, sleep/resume) cần chạy tay và chưa có số đo.
- Không có VRAM theo tiến trình (xem trên); số `nvidia-smi` là toàn máy.
