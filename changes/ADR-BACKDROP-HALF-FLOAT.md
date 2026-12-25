# Đề nghị sửa ADR: target mờ của backdrop dùng `Rgba16Float` (#384)

**Trạng thái:** đề nghị, chờ chủ dự án duyệt. ADR chưa sửa, chưa có mã nào nối vào bộ vẽ. Bằng chứng: test
`backdrop_chain_with_half_float_targets_in_interval` (`gpu/effect_draw/backdrop_tests.rs`) và
`changes/WP-BACKDROP-model/survey.py`.

## 1. Vấn đề và kết luận

Cảnh (c) của WP-BACKDROP 6.1 có khoảng rộng 53 mã trên llvmpipe, 29 mã trên WARP; trần là 24. Đo trên GPU cho thấy đây
không chỉ là khoảng của mô hình quá rộng: **ảnh thật cũng sai**. Target mờ 8 bit làm kênh tối lệch, rồi bão hoà 1,8 và độ
dốc của sRGB gần đen khuếch đại độ lệch đó.

Đổi target của `Down`, `H`, `V` sang `Rgba16Float` đưa mọi cảnh về trong 24 mã trên cả hai cặp hằng và đưa lệch thật về
trong 3 mã. Không thêm pass, không đổi shader. **Cảnh (c) đúng 24 mã, không còn dư.**

## 2. Lệch thật trên GPU

home1, llvmpipe Mesa 25.2.8 (LLVM 20.1.2), chuỗi `Down`/`H`/`V`/`fs_backdrop` thật với texture dựng sẵn; σ 4, 12, 24, 48,
128 px, bốn lọc của 6.1. "Lý tưởng" là Gaussian `f64` cắt 6σ. Đơn vị: mã; số là lệch lớn nhất.

| Cảnh | 8 bit so lý tưởng, `d` = 1 | 8 bit so lý tưởng, `d` > 1 | 8 bit: kênh lệch > 3 mã (so lý tưởng) | f16 so lý tưởng, `d` = 1 | f16 so lý tưởng, `d` > 1 | f16: kênh lệch > 3 mã | f16: khoảng rộng nhất |
|---|---|---|---|---|---|---|---|
| a | 1 | 1 | 0 | 1 | 1 | 0 | 3 |
| b | 2 | 2 | 0 | 1 | 1 | 0 | 3 |
| c | **8** | **10** | 12 | 1 | 3 | 0 | 24 |
| d | 1 | 1 | 0 | 1 | 1 | 0 | 2 |
| e | **5** | 5 | 85 | 2 | 1 | 0 | 6 |
| f | 1 | 1 | 0 | 1 | 1 | 0 | 3 |

- Trần Q4: 3 mã khi `d` = 1; 8 mã khi `d` > 1. Số in đậm vượt trần. Cảnh (e) vượt ngay ở lọc "không đổi", tức không cần
  bão hoà khuếch đại. Q4 vốn đặt cho ảnh mờ trước lọc màu, còn bảng đo ảnh cuối.
- Mọi pixel của chuỗi f16 nằm trong khoảng, kể cả khi không nới ±1 mã của G-K2.
- Sai số ghi `Rgba16Float` của llvmpipe đo được: cắt về 0, lệch từ −0,997 tới −0,001 lần `2^-10`. WARP **chưa đo**: mô hình
  dùng ±1 ulp, test `half_store_errors_of_the_software_adapter` sẽ đo trong CI Windows.

## 3. Các cách đã so

Bề rộng khoảng (mã) theo thứ tự cảnh a, b, c, d, e, f. "Lệch thật" là lệch lớn nhất **mô phỏng** ở cảnh (c) và (e) so thuật
toán `f64`, giải mã của llvmpipe rồi WARP. Mô phỏng cho cách hiện nay 13,7 mã ở (c) trong khi GPU đo được 8 (so cùng thuật
toán), nên cột này chỉ dùng để xếp hạng.

| Cách vẽ | llvmpipe | WARP | Lệch thật (c) | Lệch thật (e) | Byte target thêm | Đạt 24? |
|---|---|---|---|---|---|---|
| Hiện nay: 8 bit mọi target | 10, 12, 53, 12, 19, 12 | 6, 5, 29, 13, 20, 3 | 13,7; 4,3 | 4,9; 4,9 | 0 | không |
| f16 chỉ `Down` | 8, 8, 48, 12, 18, 9 | 7, 4, 35, 13, 20, 4 | 13,7; 4,3 | 4,9; 4,9 | xem dưới | không |
| f16 chỉ `H` | 7, 8, 45, 11, 19, 9 | 4, 5, 27, 13, 13, 4 | 8,0; 6,1 | 4,8; 4,8 | nửa của "mọi pass" | không |
| f16 chỉ `V` | 7, 9, 47, 11, 14, 10 | 4, 4, 27, 13, 12, 3 | 8,4; 5,4 | 4,8; 4,8 | xem dưới | không |
| f16 `Down` và `V` (cùng target `L1`) | 5, 5, 35, 11, 11, 7 | 5, 3, 30, 13, 12, 4 | 8,4; 5,4 | 4,8; 4,8 | nửa của "mọi pass" | không |
| **f16 mọi pass mờ (chọn)** | 3, 2, **24**, 2, 6, 3 | 4, 1, **24**, 3, 5, 3 | 1,1; 0,6 | 1,6; 0,6 | bảng ở mục 4 | **có** |
| 8 bit, nhiễu ±0,5 mã trước lượng tử | 9, 9, 49, 15, 22, 10 | 7, 6, 37, 22, 20, 8 | 10,7; 4,8 | 7,7; 7,7 | 0 | không |
| 8 bit, chỉ đọc nền chính xác (view unorm) | 8, 9, 44, 11, 18, 9 | 6, 5, 29, 13, 20, 3 | 13,7; 4,3 | 4,9; 4,9 | 0 | không |
| 8 bit, view unorm, shader giải mã và mã hoá | 3, 2, 6, 2, 6, 2 | 3, 3, 6, 2, 7, 3 | 4,3; 4,3 | 4,9; 4,9 | 0 | có |
| f16 mọi pass và đọc nền chính xác | 3, 1, 24, 2, 4, 3 | 4, 1, 24, 3, 5, 3 | 0,6; 0,6 | 0,6; 0,6 | như "chọn" | có |

- **f16 chỉ một pass:** `Down` và `V` ghi cùng target `L1`, nên tách riêng chúng đòi thêm một target.
- **Shader tự mã hoá, giữ 8 bit:** qua cổng với khoảng hẹp nhất, nhưng ảnh vẫn lệch 4–5 mã ở (c) và (e): sửa cổng, không sửa
  ảnh. Nó còn cần giải mã sRGB trong shader cho **mỗi** texel nhân đọc, và cần view khác định dạng (backend GL có thể
  thiếu). Sai số mã hoá 0,03 mã của hàng này là giả định, chưa đo. Đây là phương án dự phòng nếu không duyệt thêm byte.
- **Đổi thứ tự:** bão hoà hiện đã chạy sau cùng, trong lệnh ghép, trước lần lượng tử cuối. Đưa nó lên trước khi mờ là đột
  biến PK-9: phép kẹp phi tuyến làm đổi ảnh. Không có thứ tự nào tốt hơn để thử.
- **Đột biến:** 12 đột biến mô phỏng (PK-2, 6, 7, 8, 9, 10, 21, 25, nhân cắt 2σ, σ +5 %, phóng lệch nửa texel, `H` lệch một
  texel) bị bắt đủ ở mọi cách, trong đó 10 ngay ở cảnh (c). f16 bắt nhiều pixel-kênh hơn cách hiện nay (1.169.067 so với
  1.096.597 trên llvmpipe). Trên GPU, bốn sửa sai ở cảnh (c) đều đỏ với f16: đọc 0 ngoài `G_P`, đọc lệch một pixel, σ +5 %,
  bão hoà 1,7 thay 1,8.

## 4. Giá phải trả

`bytes_bd(k) = 4·|Ŝ| + [σ_px ≥ 0,25] · 2·8·|A| / d(k)² + [σ_px < 0,25 ∧ m_Δ > 0] · 8·|A|`; chỉ target mờ đổi, `B̂` giữ 8 bit.

| Cảnh ngân sách | N-K2 hiện nay (B) | f16 (B) | Tăng |
|---|---|---|---|
| S-BD4 1080p, σ 24, `k` = 0 | 10.094.080 | 11.893.760 | 17,8 % |
| S-BD4 1080p, σ 24, `k` = 1 | 8.744.320 | 9.194.240 | 5,1 % |
| S-BD4 1440p, σ 24, `k` = 0 | 17.585.152 | 20.424.704 | 16,1 % |
| S-GL1 scale 1 | 622.496 | 764.992 | 22,9 % |
| S-GL1 scale 1,5 | 1.393.920 | 1.707.840 | 22,5 % |
| S-GL1 scale 2 | 2.057.088 | 2.194.176 | 6,7 % |
| S-BD4 1080p, σ 4 (`d` = 1), `k` = 0 | 27.955.200 | 47.616.000 | **70,3 %** |
| S-BD4 1080p, σ 4, `k` = 1 | 13.209.600 | 18.124.800 | 37,2 % |

- σ nhỏ trên bảng lớn là ca đắt nhất (R-K2). Cảnh (c) cũng cần f16 ở `d` = 1: σ 4 lệch 8 mã, khoảng rộng 47.
- Thang H-K dùng công thức mới nên hạ bậc sớm hơn ở cùng ngân sách.
- Số pass, số lần đọc: không đổi. Băng thông target mờ gấp đôi. **Thời gian GPU chưa đo**; N-K1 chỉ nghiệm thu trên RTX.
- Pipeline: thêm một bộ `fs_down`, `fs_blur` cho `Rgba16Float`, tạo lười như bộ hiện có. `fs_backdrop` không đổi:
  nó đọc `N` bằng `textureLoad`.
- Định dạng: ADR 0015 mục 1.5 ghi `Rgba16Float` có mọi khả năng của `Rgba8UnormSrgb` (attachment, lấy mẫu, chép, MSAA) cộng
  storage, nên dùng được trên WebGPU, DX12, Vulkan và Metal mà không cần feature. Pass mờ ghi thay, không trộn; WebGPU có
  cho trộn định dạng này (theo hiểu biết, chưa kiểm lại đặc tả). Đã chạy thật: chỉ Vulkan/llvmpipe. WebGL2 cần extension.

## 5. Nội dung đề nghị

**ADR 0019 QĐ-8, dòng "Định dạng trung gian (Q10)"**, thêm vào cuối:

> **Đã bật cho chuỗi mờ của `Backdrop` (#384):** target của `Down`, `H`, `V` (và `Cap` của khúc xạ) là `Rgba16Float` ở mọi σ
> và mọi bậc. `B̂`, target gốc và target nội dung giữ sRGB 8 bit của đích. Bằng chứng (1): cảnh bảng sát mép đích lệch lý tưởng
> tới 8 mã ở `d = 1` và 10 mã ở `d > 1` với target 8 bit, quá Q4. Bằng chứng (2): cùng cảnh, chỉ đổi định dạng target mờ, còn
> 1 và 3 mã. `Blur`/`DropShadow` của nội dung giữ 8 bit cho tới khi có bằng chứng riêng.

**ADR 0015 QĐ-10, dòng "`Rgba16Float`"**, thêm: "Chuỗi mờ của `Backdrop`: bật (ADR 0019 QĐ-8, #384)."

**Sau khi duyệt**, sửa cùng một PR: WP-BACKDROP 3.4–3.6, công thức 3.5, N-K2, N-K7, bảng sinh của `model.py` (byte, thang H-K),
cột cổng của 6.1 (thêm sai số ghi f16); rồi `backdrop_plan` và `backdrop_ref::level`. `bk6` dùng khoảng cộng dồn làm cổng
cho cả sáu cảnh, bỏ phương án kiểm từng pass.

## 6. Cần chủ dự án quyết

1. **Bằng chứng (1) của Q10 có đủ không.** ADR nêu ví dụ cảnh gradient tối, σ lớn, nền trơn. Cảnh gradient tối (b) **không**
   vượt Q4 (2 mã); cảnh vượt là (c) và (e). Khuyến nghị: nhận, vì (c) và (e) là cảnh đăng ký của cổng và lệch là lệch thật.
2. **Byte thêm ở 4**, nhất là 70,3 % khi σ ≤ 8 px. Khuyến nghị: nhận, thang H-K đã xử lý lúc thiếu bộ nhớ.

## 7. Chưa chắc

- Cảnh (c) không còn dư: adapter có sai số lớn hơn hai cặp hiện tại sẽ vượt 24. Đọc nền chính xác không cứu được trên WARP.
- WARP chưa chạy test mới. Nếu WARP cắt về 0 hoặc làm tròn gần nhất như mô hình thì (c) chỉ còn 14 mã.
- Chuỗi test nhận nền đã kẹp sẵn ở CPU; `read_P` trong shader thuộc `bk6`.
