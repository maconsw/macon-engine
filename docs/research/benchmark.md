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
`viewport` (Continuous, cảnh có viewport + chữ): **32–33 khung/giây** ổn định, mỗi khung cách nhau ~31 ms. Đây thấp hơn 60. Nguyên nhân CHƯA xác định (không đo được tần số quét màn hình, DWM hay giới hạn trình bày từ phiên này); vì vậy không dùng số này làm kết luận về hiệu năng renderer — thời gian vẽ mỗi khung ở trên (3–6 ms) ngắn hơn nhiều so với 31 ms.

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
- Chưa đo GPU time riêng (timestamp query), chỉ đo thời gian tường (wall-clock) cả đường vẽ + đọc về.
- Chưa đo độ trễ nhập → hiển thị, chưa đo khởi động lạnh của cửa sổ, chưa đo cảnh lớn hơn (1000+ hình, nhiều nghìn glyph).
- Số liệu mục tiêu trong tài liệu kế hoạch là ngân sách, không phải kết quả đo (AGENTS.md mục 9); file này mới là số đo.
