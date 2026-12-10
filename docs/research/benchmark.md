# Benchmark CPU / GPU / bộ nhớ (ADR 0008 điều kiện 9)

**Máy đo — KHÔNG phải máy tham chiếu chính thức:** AMD Ryzen 7 5700X (8 nhân/16 luồng), 64 GB RAM, NVIDIA GeForce RTX 5060, Windows 11, bản `--release`. Ngoài ra dùng adapter phần mềm WARP (`Microsoft Basic Render Driver`) của cùng máy. Chưa chốt máy tham chiếu; con số dưới đây chỉ là mốc ban đầu trên một máy, có tải nền thông thường (không tắt chương trình khác).

## Cách chạy lại
```
cargo run --release --example benchmark          # dựng list, đo chữ, vẽ offscreen 100/125/150/200%, bộ nhớ
cargo run --release --example viewport           # cửa sổ vẽ liên tục, in số khung/giây mỗi giây
```
CPU% của cửa sổ đo ngoài chương trình bằng PowerShell:
```
$a=(Get-Process -Name viewport).TotalProcessorTime.TotalSeconds; Start-Sleep 8
$b=(Get-Process -Name viewport).TotalProcessorTime.TotalSeconds; ($b-$a)/8*100   # % của một nhân
```
Bộ nhớ do `benchmark` tự đọc qua PowerShell (`WorkingSet64`, `PeakWorkingSet64`); chỉ chạy được trên Windows.

## Cảnh mẫu
1280x800 dp: 200 hình bo góc có viền, 50 dòng chữ tiếng Việt cỡ 11 dp, một viewport 410x410 dp chứa 100 hình bo góc. "Vẽ offscreen" gồm: dựng instance, vẽ, submit, copy texture→buffer, chờ GPU, đọc về CPU (không gồm ghi PNG).

## Kết quả đo (hai lần chạy liên tiếp, 60 mẫu mỗi mục sau 5 lần khởi động)
| Mục | Kết quả (median; min trong ngoặc) |
|---|---|
| Dựng `DisplayList` của cảnh mẫu (CPU) | 0.008 ms (0.008) — lặp 1000 lần |
| `TextSystem::new` (nạp font hệ thống, 1 lần) | 14.6–14.7 ms |
| Đo 1 dòng chữ tiếng Việt (shape lại mỗi lần) | 0.035 ms (0.034–0.035) |
| Vẽ offscreen, RTX 5060, 100% (1.02 Mpx) | 3.11–3.16 ms (3.01–3.08) |
| — 125% (1.6 Mpx) | 3.65 ms (3.59) — chỉ có ở lần chạy đầu |
| — 150% (2.3 Mpx) | 4.27–4.29 ms (4.20–4.21) |
| — 200% (4.1 Mpx) | 5.97–6.00 ms (5.73–5.82) |
| Vẽ offscreen, WARP, 100% | 39.7–40.2 ms (38.1–38.5) |
| — 125% | 49.5 ms (47.9) — chỉ có ở lần chạy đầu |
| — 150% | 64.2–64.4 ms (61.5–62.0) |
| — 200% | 95.9–99.8 ms (90.9–97.5) |

Ghi chú: p95 xem trong đầu ra của `benchmark`. Số khung/giây "theo median" trong đầu ra là 1/median, chỉ là thông lượng vẽ offscreen — **không phải** số khung hiển thị.

### Số khung/giây khi hiển thị trên cửa sổ thật
`viewport` (Continuous, cảnh có viewport + chữ): **32–33 khung/giây** ổn định, mỗi khung cách nhau ~31 ms. Đây thấp hơn 60. Nguyên nhân: xem mục H6 bên dưới (phiên là Remote Desktop, adapter hiển thị 32 Hz); vì vậy không dùng số này làm kết luận về hiệu năng renderer — thời gian vẽ mỗi khung ở trên (3–6 ms) ngắn hơn nhiều so với 31 ms.

### CPU của cửa sổ vẽ liên tục
`viewport --release` ở ~33 khung/giây: **0.2 % của một nhân** (TotalProcessorTime 0.64 s → 0.66 s trong 8 s). Số rất nhỏ; đây là CPU của tiến trình, không gồm thời gian GPU. Chưa đo ở chế độ OnDemand đứng yên (kỳ vọng ~0, chưa kiểm số).

### Bộ nhớ (working set, MiB, tiến trình `benchmark`)
| Thời điểm | Working set (đỉnh) |
|---|---|
| Lúc bắt đầu | 8–17 (8–17) |
| Sau nạp font | 9–18 |
| Sau vẽ trên RTX 5060 | 164–207 (179–223) |
| Sau thêm vẽ trên WARP | 211–256 (226–271) |
Biến động giữa các lần chạy lớn (164 vs 207 MiB); phần lớn là DLL driver và bộ nhớ của driver, không phải dữ liệu của renderer. Cửa sổ `viewport`: 195 MiB. **VRAM không đo được** (không có API không-dependency); chỉ có số tính toán: atlas glyph R8 2048² = 4 MiB, ảnh đích 1280x800 ở 200% = 15.6 MiB (đích chính; texture viewport thêm theo kích thước viewport).

## Giới hạn
- Một máy, một GPU, một adapter phần mềm; chưa Linux/macOS; chưa chạy trong CI.
- Bảng khung đo thời gian tường (wall-clock) cả đường vẽ + đọc về; GPU time riêng (render pass) xem mục "GPU time" bên dưới.
- Chưa đo độ trễ nhập → hiển thị, chưa đo khởi động lạnh của cửa sổ, chưa đo cảnh lớn hơn (1000+ hình, nhiều nghìn glyph).
- Số liệu mục tiêu trong tài liệu kế hoạch là ngân sách, không phải kết quả đo (AGENTS.md mục 9); file này mới là số đo.

## H6 — vì sao Continuous chỉ ~32 FPS (đo ngày 2026-12-10)
Công cụ: `examples/present_probe.rs` (winit + wgpu riêng, không đụng `render.rs`/`platform.rs`; mỗi lần đổi một biến). Cửa sổ 400x300, 5 s mỗi cấu hình, clear màu mỗi khung, RTX 5060 / Vulkan.
```
cargo build --release --example present_probe
target/release/examples/present_probe --present fifo|mailbox|immediate|autovsync|autonovsync --loop chain|poll --latency N --hidden-work-ms M --seconds 5
```
| Giả thuyết / biến đổi | FPS | Khoảng giữa khung p50 / p99 | Chặn trong `get_current_texture` p50 |
|---|---|---|---|
| Nền: Fifo, `request_redraw` trong `RedrawRequested` (cách engine), latency 2 | 32.9 | 31.24 / 31.84 ms | 30.76 ms |
| Vòng lặp: Fifo + `ControlFlow::Poll` + `request_redraw` ở `about_to_wait` | 32.9 | 31.23 / 34.02 ms | 30.66 ms |
| Độ trễ khung: Fifo, `desired_maximum_frame_latency` 1 | 32.6 | 31.26 / 36.84 ms | 30.70 ms |
| Tải CPU: Fifo + 10 ms việc giả mỗi khung | 32.6 | 31.21 / 31.75 ms | 20.63 ms |
| `AutoVsync` | 32.9 | 31.23 / 31.88 ms | 30.80 ms |
| Mailbox | 3294 | 0.28 / 0.75 ms | 0.01 ms |
| Immediate | 3735 | 0.23 / 0.64 ms | 0.01 ms |
| `AutoNoVsync` | 4246 | 0.23 / 0.43 ms | 0.01 ms |

Đọc kết quả: (1) toàn bộ thời gian chờ nằm trong `get_current_texture` (~30.7 ms), `present` chỉ ~0.1 ms: thời gian bị chặn bởi nhịp trình bày chứ không phải do việc vẽ hay vòng lặp. (2) Đổi kiểu vòng lặp (chain vs Poll) và latency 1 vs 2 không đổi FPS. (3) Thêm 10 ms việc CPU làm thời gian chờ giảm đúng 10 ms (30.7 → 20.6) nhưng khung vẫn 31.2 ms: bị khóa vào nhịp cố định ~31.25 ms = **32 Hz**. (4) Mailbox/Immediate bỏ ràng buộc nhịp và chạy hàng nghìn FPS, nên renderer không phải nút cổ chai.
Tần số quét: `Win32_VideoController` báo `Microsoft Remote Display Adapter` ở **32 Hz** và RTX 5060 ở 59 Hz; `query session` cho thấy phiên người dùng là `rdp-tcp#0` (Active). Kết luận có bằng chứng: **vsync của phiên Remote Desktop ở 32 Hz làm Fifo bị giới hạn ~32 FPS**; không phải lỗi `Continuous` của engine. **Chưa kiểm chứng trên màn hình vật lý/console 60 Hz** (không có từ phiên này): cần chạy lại `present_probe --present fifo` ở console; kỳ vọng ~59–60 FPS, nhưng đó là dự đoán chưa đo. Không đổi `PresentMode` trong engine: Fifo vẫn đúng cho UI; Immediate/Mailbox chỉ dùng thí nghiệm.

## H7 — benchmark mở rộng (`examples/benchmark.rs`, `--release`, 2 lần chạy liên tiếp)
```
cargo run --release --example benchmark
```
Máy: như đầu tệp, **không phải máy tham chiếu**; phiên Remote Desktop; các session khác của nhóm có thể đang build cùng lúc nên số dao động (vd. p50 100% RTX 4.65 ms lần này so với 3.11 ms ở bảng trên, cùng máy). Mỗi mục 200 mẫu (dựng list và đo chữ 1000 mẫu), sau 5 lần khởi động.

### Thời gian khung vẽ offscreen + đọc về CPU (ms)
| Adapter / mức | Lần | p50 | p95 | p99 | max |
|---|---|---|---|---|---|
| RTX 5060 100% | 1 / 2 | 4.65 / 4.66 | 5.07 / 5.43 | 5.78 / 5.70 | 5.80 / 6.26 |
| RTX 5060 125% | 1 / 2 | 5.63 / 5.72 | 16.62 / 6.74 | 33.19 / 7.20 | 33.97 / 7.29 |
| RTX 5060 150% | 1 / 2 | 6.22 / 6.95 | 7.21 / 8.01 | 8.48 / 8.25 | 8.59 / 8.25 |
| RTX 5060 200% | 1 / 2 | 8.25 / 8.22 | 9.65 / 9.66 | 10.50 / 10.25 | 11.35 / 10.75 |
| WARP 100% | 1 / 2 | 45.7 / 43.2 | 52.1 / 50.9 | 59.2 / 58.2 | 66.9 / 59.6 |
| WARP 125% | 1 / 2 | 52.5 / 53.5 | 58.6 / 97.0 | 61.1 / 153.8 | 62.4 / 211.7 |
| WARP 150% | 1 / 2 | 66.4 / 68.5 | 73.7 / 227.9 | 78.4 / 303.3 | 81.0 / 485.9 |
| WARP 200% | 1 / 2 | 100.0 / 110.9 | 194.1 / 152.9 | 223.1 / 223.0 | 226.3 / 227.4 |
Đuôi (p95–max) có đột biến lẻ tẻ (vd. 33 ms ở 125% lần 1; 486 ms ở WARP 150% lần 2) không lặp lại giữa hai lần: nhiễu từ tải nền, chưa điều tra nguyên nhân.
Ngoài offscreen: dựng `DisplayList` p50 0.008 / 0.014 ms (p99 0.013 / 0.031); đo 1 dòng chữ p50 0.034 / 0.075 ms (p99 0.081 / 0.095); `TextSystem::new` 17.4 / 24.0 ms.

### RAM (MiB, tiến trình `benchmark`; working set, đỉnh trong ngoặc; private bytes)
| Thời điểm | Working set | Private bytes |
|---|---|---|
| Idle (lúc bắt đầu → sau ngủ 3 s) | 17.3→17.4 / 7.6→7.7 | 1.6 / 1.5 |
| Sau nạp font | 17.8 / 8.7 | 1.8 / 1.8 |
| Active, sau vẽ liên tục trên RTX 5060 | 161.7 (183.9) / 157.5 (179.6) | 286.1 (đỉnh 317.8) / 285.9 (315.4) |
| Active, sau vẽ liên tục trên WARP | 212.9 (228.7) / 207.1 (223.3) | 405.6 (đỉnh 574.7) / 405.6 (573.9) |
| **Peak toàn chương trình** | **228.7 / 223.3** | **574.7 / 573.9** |
(Hai số mỗi ô = lần 1 / lần 2. Peak private lấy từ `PeakPagedMemorySize64`, xấp xỉ đỉnh private bytes. Working set lúc bắt đầu 17 vs 8 MiB khác nhau giữa hai lần chạy, chưa rõ nguyên nhân.)

### CPU (% của một nhân = chênh `TotalProcessorTime` / thời gian tường của vòng đo)
| Tình huống | Lần 1 | Lần 2 |
|---|---|---|
| Idle (ngủ, không vẽ) 3 s | 0.00 % | 0.00 % |
| Vẽ offscreen 100% liên tục, RTX 5060, 3 s | 91.5 % (693 khung) | 92.0 % (595 khung) |
| Vẽ offscreen 100% liên tục, WARP, 3 s | 381 % (65 khung) | 687 % (64 khung) |
CPU cao ở GPU thật nhiều khả năng do tiến trình chờ GPU khi đọc về (CHƯA kiểm chứng cơ chế chờ); đây là đặc điểm của đường offscreen, **không** phải CPU của cửa sổ hiển thị (đã đo ở mục trên: 0.2 % ở ~33 FPS). WARP dùng nhiều nhân vì rasterize bằng CPU. Vòng tải "liên tục" chỉ có CPU của tiến trình, không gồm GPU.

### GPU time
Đo được bằng `OffscreenRenderer::set_gpu_timing/take_gpu_time_ns` (timestamp query, mặc định TẮT, chỉ khi adapter hỗ trợ `TIMESTAMP_QUERY`); benchmark in dòng "thời gian GPU (timestamp)" cho từng mức scale. Số đo và lưu ý (chỉ gồm render pass, không gồm copy về CPU) nằm ở `hardening-core.md` mục "Bổ sung theo QA (c7, c8, d2) và GPU timestamp". Bảng khung ở trên vẫn đo wall-clock (GPU + đọc về).

## H7b — điều tra đột biến đuôi (2026-12-10)
Công cụ: `examples/tail_spikes.rs` (một cấu hình, lặp nhiều lần x 200 khung; ghi chỉ số khung và thời điểm của mọi khung > 3x median, và tải CPU toàn máy lúc bắt đầu mỗi lần). Log đầy đủ: `docs/research/tail-spikes-log.txt`.
```
cargo run --release --example tail_spikes -- [--software] --scale 1.25 --runs 8
```
| Cấu hình | Số lần x khung | Khung > 3x median | Max |
|---|---|---|---|
| RTX 5060, 125% | 8 x 200 | **0** | 9.9 ms |
| RTX 5060, 100% (đối chứng) | 8 x 200 | **0** | 7.5 ms |
| WARP, 150% | 6 x 200 | **12, tất cả trong lần 2** (lần 1, 3–6: 0) | 389 ms (median ~65 ms) |

- **RTX 125% (33 ms ở lần đo trước): không lặp lại** trong 16 lần chạy (3200 khung). Tải CPU toàn máy lúc bắt đầu lần chạy dao động 1–57 % và không liên quan gì tới p99/max (vd. lần 7 tải 57 %: max 6.55 ms; lần 1 tải 7 %: max 9.93 ms). Đột biến trước đó là nhiễu hiếm, chưa tái hiện được, **chưa rõ nguyên nhân**.
- **WARP 150%: có lặp lại nhưng hiếm** (1/6 lần chạy, đợt hiện lại ở lần 2 chứ không phải ngẫu nhiên đều): 12 khung 205–389 ms **liền kề nhau** từ khung 137 tới 184 (thời điểm 9.3–17.5 s trong lần chạy), tức là một khoảng thời gian bị chậm 3–6 lần, rồi tự hết. Hình dạng này khớp với tranh chấp CPU từ bên ngoài (WARP rasterize trên CPU, dùng 380–690 % một nhân ở bảng H7 nên dễ bị ảnh hưởng khi nhân bị chiếm) hơn là lỗi theo khung, nhưng **chưa chứng minh**: tải CPU toàn máy chỉ lấy một lần lúc bắt đầu lần chạy (lần 2: 20 %, không khác lần 1/3/4 là 11–26 %) nên không bắt được đợt tải giữa chừng.
- **Cấp phát/GC:** Rust không có GC. Đếm cấp phát theo khung cần `GlobalAlloc` tuỳ biến (`unsafe`, bị cấm bởi workspace lint): **không đo**. Bộ nhớ ổn định giữa các khung ở mức working set (xem bảng RAM), không thấy dấu hiệu rò rỉ, nhưng không phải bằng chứng cho từng khung.
- Kết luận: đột biến RTX không tái hiện (0/3200); đột biến WARP tái hiện 1/6 lần chạy theo dạng đợt chậm kéo dài, nghi do tải ngoài; **nguyên nhân chưa xác định**. Cần để xác định: ghi tải CPU toàn máy theo từng giây trong lúc chạy (không dùng PowerShell trong vòng đo) hoặc chạy trên máy tĩnh.
