# Vẽ offscreen và ảnh golden (S5)

Trạng thái: đo trên **một máy Windows 11** (NVIDIA GeForce RTX 5060 vs Microsoft Basic Render Driver/WARP, DX12). **Chưa chạy** trên Linux/lavapipe, macOS hay GitHub runner.

## Cách dùng
```
cargo test -p macon-engine --test offscreen -- --nocapture   # có adapter mới chạy; không thì in SKIPPED
cargo run --example screenshot -- out.png [--software] [--scale 1.5]
MACON_UPDATE_GOLDEN=1 cargo test -p macon-engine --test offscreen shapes_match   # ghi lại golden từ adapter phần mềm
```

## Số đo độ lệch (cảnh `shapes_scene`: hình đặc, bo tròn, bo góc + viền; không chữ)
| Scale | Lệch tối đa mỗi kênh, adapter mặc định vs phần mềm |
|---|---|
| 1.0 | 1/255 |
| 1.25 | 1/255 |
| 2.0 | 2/255 |

So với golden (sinh từ WARP): WARP 0/255, GPU thật 1/255 ở scale 1.0 và 1.25. Golden viewport (`viewport_1x.png`, nền + viewport + hình UI đè lên): WARP 0/255, GPU thật 1/255.

## Dung sai
`GOLDEN_TOLERANCE = 3` (mỗi kênh, /255) = số đo lớn nhất (2) + 1. Phần "+1" là biên vì chỉ có một cặp adapter được đo; không phải số đo. Phải xem lại khi có số liệu từ Linux/lavapipe hoặc GPU khác.

## Giới hạn đã biết
- Golden sinh từ WARP của Windows; chưa biết lavapipe lệch bao nhiêu. CI Linux chưa nên so golden cho tới khi đo.
- Ảnh chữ **không** so golden: chữ phụ thuộc font hệ thống. Test chữ chỉ kiểm có pixel được tô và không tô ngoài hộp đo được. Cần font nhúng để có golden chữ.
- Cảnh thử chưa có hình bán trong suốt chồng nhau nhiều lớp trong golden; nhưng `examples/screenshot` có một hình bán trong suốt.

## Số đo lavapipe (CI ubuntu, do qc-tools/QA báo, KHÔNG phải tôi đo)

Sai lệch lớn nhất so với golden (thang 0–255): shapes_1x = 1, shapes_1_25x = 1, viewport_1x = 0. Dung
sai giữ nguyên 3 (đã suy ra từ RTX vs WARP = 2, cộng 1 dư; lavapipe nằm trong dung sai). Chưa có số đo
lavapipe cho các golden còn lại; chạy song song trên lavapipe từng SIGSEGV (xem gpu-concurrency.md).
