# Ảnh M-V1 của bóng (WP-SHADOW, SHADOW-b)

Ảnh để chủ dự án xem bằng mắt (M-V1, `changes/WP-SHADOW.md` mục 6). Không phải golden: độ đúng của bóng do test có
tham chiếu CPU kiểm (`offscreen::shadow_tests`, `offscreen::shadow_random_tests`). PM không tự duyệt M-V1.

## Cách tái tạo

```sh
cargo run -p macon-engine --locked --example fx_gallery -- --software --out "target/fx_gallery"
```

Thư mục sau `--out` tuỳ chọn (mặc định thư mục hiện tại); ví dụ tự tạo nếu chưa có. Ví dụ ghi
`fx_gallery_{light,dark}_{1x,1_25x,1_5x,2x}.png` và in cỡ ảnh, cỡ tệp, số bóng đã vẽ, số bóng lùi, adapter. Ảnh
trong thư mục này dựng trên home1 ngày 2026-12-16 (lượt `shbfix1-mv1-1216`) bằng đúng lệnh trên, từ commit `50388dd`
(nhánh `feat/wp-shadow-b`; `target/fx_gallery` chưa có trước lệnh), adapter `llvmpipe (LLVM 15.0.7, 256 bits)`: mỗi
ảnh 21 bóng, 0 bóng lùi. GPU khác có thể lệch vài mức ở mép (làm tròn khác), không lệch bố cục.

## Bố cục

Mỗi nền một ảnh, lưới 5 cột × 4 hàng thẻ gradient 64 × 40 dp, khe 36 dp (khung 536 × 340 dp). Mọi thẻ tô gradient
tuyến tính chéo từ góc trên trái tới góc dưới phải của thẻ. Nền sáng: nền (0,94; 0,95; 0,96), thẻ trắng → (0,86; 0,9;
0,97), bóng đen alpha 0,35. Nền tối: nền (0,11; 0,12; 0,14), thẻ (0,27; 0,29; 0,34) → (0,17; 0,18; 0,21), bóng đen
alpha 0,7. Gradient của thẻ dịu để bóng vẫn dễ nhìn; thẻ cuối hàng 3 dùng gradient đậm cam → tím.

| Hàng | Nội dung |
|---|---|
| 1 | Bóng ngoài, bo góc 10 dp: σ 0 (offset 3, 3 dp: bóng sắc), 1, 3, 6, 12 dp (offset 0, 3 dp) |
| 2 | Bóng trong, cùng σ (σ 0: offset 2, 2 dp; còn lại offset 0, 2 dp) |
| 3 | Bóng ngoài σ 6 dp với bán kính 0, 4, 10, 20 dp (20 = nửa cạnh ngắn) và thẻ gradient đậm cam → tím (r 10) |
| 4 | Spread +6 dp (σ 4), spread −6 dp (σ 8), offset 8, 8 dp (σ 2), quầng xanh (σ 10, spread 2), bóng ngoài + bóng trong trắng trên cùng thẻ |

Theo kế hoạch ("lưới thẻ gradient"): bản đầu dùng thẻ màu đặc và một thẻ gradient mỗi ảnh (lệch kế hoạch, Codex
shadowb-r1 ý 4); nay mọi thẻ là gradient. Không thẻ nào có `r < |spread|` (trường hợp bán kính bóng theo ADR khác CSS,
`changes/WP-SHADOW.md` S-6).

## Tệp

| Tệp | Cỡ (px) | Byte | sha256 |
|---|---|---:|---|
| [fx_gallery_light_1x.png](shadow-m-v1/fx_gallery_light_1x.png) | 536 × 340 | 37.392 | `e0b58d11…` |
| [fx_gallery_light_1_25x.png](shadow-m-v1/fx_gallery_light_1_25x.png) | 670 × 425 | 51.918 | `ccdb306f…` |
| [fx_gallery_light_1_5x.png](shadow-m-v1/fx_gallery_light_1_5x.png) | 804 × 510 | 67.999 | `cdf0b05c…` |
| [fx_gallery_light_2x.png](shadow-m-v1/fx_gallery_light_2x.png) | 1072 × 680 | 105.866 | `1e2e97fc…` |
| [fx_gallery_dark_1x.png](shadow-m-v1/fx_gallery_dark_1x.png) | 536 × 340 | 37.968 | `4c5f2ae9…` |
| [fx_gallery_dark_1_25x.png](shadow-m-v1/fx_gallery_dark_1_25x.png) | 670 × 425 | 52.153 | `5b48d25f…` |
| [fx_gallery_dark_1_5x.png](shadow-m-v1/fx_gallery_dark_1_5x.png) | 804 × 510 | 68.450 | `89e9f339…` |
| [fx_gallery_dark_2x.png](shadow-m-v1/fx_gallery_dark_2x.png) | 1072 × 680 | 104.178 | `7b92e885…` |

![nền sáng, 2×](shadow-m-v1/fx_gallery_light_2x.png)

![nền tối, 2×](shadow-m-v1/fx_gallery_dark_2x.png)
