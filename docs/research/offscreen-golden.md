# Vẽ offscreen và ảnh golden (S5)

Trạng thái: đo trên **một máy Windows 11** (NVIDIA GeForce RTX 5060 vs Microsoft Basic Render Driver/WARP, DX12). Đã đo thêm trên lavapipe (GitHub runner ubuntu-latest, xem mục "Số đo lavapipe"); **chưa chạy** trên macOS.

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
- Golden sinh từ WARP của Windows. Trên lavapipe (CI ubuntu, job `gpu-linux`) lệch tối đa 1/255 (xem mục "Số đo lavapipe"), nên CI Linux so golden với dung sai hiện tại; mới đo trên một image runner.
- Test chữ dùng font hệ thống (`text_paints_pixels_inside_its_box_only`, atlas, viewport) vẫn **không** so golden: chỉ kiểm có pixel được tô và không tô ngoài hộp đo được. Golden chữ dùng font nhúng, xem mục dưới.
- Cảnh thử chưa có hình bán trong suốt chồng nhau nhiều lớp trong golden; nhưng `examples/screenshot` có một hình bán trong suốt.

## Số đo lavapipe (CI ubuntu, do qc-tools/QA báo, KHÔNG phải tôi đo)

Sai lệch lớn nhất so với golden (thang 0–255): shapes_1x = 1, shapes_1_25x = 1, viewport_1x = 0. Dung
sai giữ nguyên 3 (đã suy ra từ RTX vs WARP = 2, cộng 1 dư; lavapipe nằm trong dung sai). Số đo lavapipe bổ sung (CI,
PR tích hợp, ubuntu-latest, llvmpipe LLVM 22.1.2, 1 image runner): shapes_1_5x = 1, text_1x = 1, text_1_5x = 1,
text_2x = 1 (adapter mặc định và phần mềm cùng llvmpipe). Chạy song song trên lavapipe từng SIGSEGV
(xem gpu-concurrency.md) trước khi có khoá toàn cục; sau khoá 20/20 lần sạch.

## Golden chữ (font nhúng cho test)
Font chỉ dành cho test, nằm ở `crates/macon-engine/tests/fonts/`, **không** nằm trong `src/` và không vào crate phát hành (`include_bytes!` chỉ trong `tests/` và một unit test).

| | |
|---|---|
| Font | Be Vietnam Pro Regular (thiết kế cho tiếng Việt), giấy phép SIL OFL 1.1 |
| Nguồn | `google/fonts`, commit `1179807583d55291a13604e30b6affd988d08bb4`, `ofl/bevietnampro/BeVietnamPro-Regular.ttf` (tải 2026-12-10, không sửa) |
| SHA-256 font | `cd1ef6e9d7db28ad5cdb88a65ccbe693870e60d340b791f349d248342b4fe4c3` (132 948 byte) |
| SHA-256 `OFL.txt` | `6b7f8f73609a25ea78c891e34cf37b06f8a676b7ea986e941e43b009110f2a85` |

Be Vietnam Pro thay vì Noto Sans/Inter vì nhỏ hơn nhiều (133 KB) mà phủ đủ glyph tiếng Việt (test `embedded_font_has_no_notdef_and_rejects_garbage` kiểm 178 chữ cái có dấu, không có `.notdef`).

API: `TextSystem::with_font_data(Vec<u8>)` chỉ nạp font đưa vào (không đọc font hệ thống), đặt cả họ `SansSerif` và `Monospace` về font đó, locale cố định `en-US`. Không lộ kiểu cosmic-text.

Cảnh: `"Tiếng Việt: Ặ ữ Đ đ. Đặng Thị Ánh Tuyết ở Hà Nội"`, 18 dp, rộng tối đa 180 dp (xuống 3 dòng), hộp 200x90 dp. Golden: `text_1x.png`, `text_1_5x.png`, `text_2x.png`, sinh từ WARP.

### Số đo (Windows 11, RTX 5060 vs WARP, DX12; một máy)
| Scale | WARP vs golden | GPU thật vs golden |
|---|---|---|
| 1.0 | 0/255 | 1/255 |
| 1.5 | 0/255 | 1/255 |
| 2.0 | 0/255 | 1/255 |

Cả ba nằm trong `GOLDEN_TOLERANCE = 3`, nên không đặt dung sai mới. Trên lavapipe (CI ubuntu) cả ba cũng lệch tối đa 1/255 (mục "Số đo lavapipe"); chưa đo trên macOS; glyph được rasterize bằng swash trên CPU nên khác biệt giữa adapter chỉ đến từ bước ghép alpha trên GPU, nhưng điều này chưa kiểm chứng ngoài máy đo.

### NFC và NFD
Cùng chuỗi ở dạng NFD (dấu là ký tự kết hợp rời, vd. `A\u{0323}\u{0306}` thay cho `Ặ`) vẽ ra ảnh giống golden của dạng NFC: lệch 0/255 giữa hai dạng trên WARP (1x và 2x); GPU thật 1/255 so với golden, như dạng NFC. Test `nfd_text_matches_nfc_golden_at_{1x,1_5x,2x}` so thẳng với `text_*.png`, không có golden riêng cho NFD.

### Đóng gói
`crates/macon-engine/Cargo.toml` có `exclude = ["tests/"]`. Trước khi thêm, `cargo package --list -p macon-engine --allow-dirty` liệt kê cả `tests/fonts/*` và `tests/golden/*` (cũng như mọi file test); sau khi thêm, không còn dòng `tests/` nào. Test `tests/packaging.rs` chạy lệnh đó và fail nếu có file dưới `tests/` (đã thử bỏ `exclude` thì test fail).
