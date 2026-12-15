# Ảnh M-V1 của bóng (WP-SHADOW, SHADOW-b)

Ảnh để chủ dự án xem bằng mắt (M-V1, `changes/WP-SHADOW.md` mục 6). Không phải golden: độ đúng của bóng do test có
tham chiếu CPU kiểm (`offscreen::shadow_tests`, `offscreen::shadow_random_tests`). PM không tự duyệt M-V1.

## Cách tái tạo

```sh
cargo run -p macon-engine --locked --example fx_gallery -- --software --out <thư mục>
```

Ví dụ ghi `fx_gallery_{light,dark}_{1x,1_25x,1_5x,2x}.png` và in cỡ ảnh, cỡ tệp, số bóng đã vẽ, số bóng lùi, adapter.
Ảnh trong thư mục này dựng trên home1 ngày 2026-12-16 từ commit `9c47ee0` (nhánh `feat/wp-shadow-b`), adapter
`llvmpipe (LLVM 15.0.7, 256 bits)`: mỗi ảnh 21 bóng, 0 bóng lùi. GPU khác có thể lệch vài mức ở mép (làm tròn khác),
không lệch bố cục.

## Bố cục

Mỗi nền một ảnh, 5 cột × 4 hàng thẻ 64 × 40 dp, khe 36 dp (khung 536 × 340 dp). Nền sáng: nền (0,94; 0,95; 0,96),
thẻ trắng, bóng đen alpha 0,35. Nền tối: nền (0,11; 0,12; 0,14), thẻ (0,2; 0,21; 0,24), bóng đen alpha 0,7.

| Hàng | Nội dung |
|---|---|
| 1 | Bóng ngoài, bo góc 10 dp: σ 0 (offset 3, 3 dp: bóng sắc), 1, 3, 6, 12 dp (offset 0, 3 dp) |
| 2 | Bóng trong, cùng σ (σ 0: offset 2, 2 dp; còn lại offset 0, 2 dp) |
| 3 | Bóng ngoài σ 6 dp với bán kính 0, 4, 10, 20 dp (20 = nửa cạnh ngắn) và một thẻ gradient |
| 4 | Spread +6 dp (σ 4), spread −6 dp (σ 8), offset 8, 8 dp (σ 2), quầng xanh (σ 10, spread 2), bóng ngoài + bóng trong trắng trên cùng thẻ |

Khác kế hoạch: kế hoạch ghi "lưới thẻ gradient"; ví dụ dùng thẻ màu đặc (bóng dễ nhìn hơn) và một thẻ gradient mỗi
ảnh. Không thẻ nào có `r < |spread|` (trường hợp bán kính bóng theo ADR khác CSS, `changes/WP-SHADOW.md` S-6).

## Tệp

| Tệp | Cỡ (px) | Byte | sha256 |
|---|---|---:|---|
| [fx_gallery_light_1x.png](shadow-m-v1/fx_gallery_light_1x.png) | 536 × 340 | 28.203 | `0b96850b…` |
| [fx_gallery_light_1_25x.png](shadow-m-v1/fx_gallery_light_1_25x.png) | 670 × 425 | 38.638 | `e00e4209…` |
| [fx_gallery_light_1_5x.png](shadow-m-v1/fx_gallery_light_1_5x.png) | 804 × 510 | 49.789 | `da7591a8…` |
| [fx_gallery_light_2x.png](shadow-m-v1/fx_gallery_light_2x.png) | 1072 × 680 | 78.262 | `271054ee…` |
| [fx_gallery_dark_1x.png](shadow-m-v1/fx_gallery_dark_1x.png) | 536 × 340 | 29.340 | `b40833a8…` |
| [fx_gallery_dark_1_25x.png](shadow-m-v1/fx_gallery_dark_1_25x.png) | 670 × 425 | 39.828 | `4f1e18bd…` |
| [fx_gallery_dark_1_5x.png](shadow-m-v1/fx_gallery_dark_1_5x.png) | 804 × 510 | 51.588 | `7e431170…` |
| [fx_gallery_dark_2x.png](shadow-m-v1/fx_gallery_dark_2x.png) | 1072 × 680 | 79.393 | `aec0748e…` |

![nền sáng, 2×](shadow-m-v1/fx_gallery_light_2x.png)

![nền tối, 2×](shadow-m-v1/fx_gallery_dark_2x.png)
