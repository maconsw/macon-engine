# Sửa ADR: target mờ của backdrop dùng `Rgba16Float` (#384)

**Trạng thái:** Chấp nhận 2026-12-25: chủ dự án giao Opus soát, chấp nhận. Quyết định nằm ở ADR 0019 QĐ-8
và mục 12 (sửa 17) và ADR 0015 QĐ-10 (sửa 21). Chưa có mã nào nối vào bộ vẽ; điều kiện trước khi merge mã ở mục 6. Bằng chứng: test
`backdrop_chain_with_half_float_targets_in_interval` (`gpu/effect_draw/backdrop_tests.rs`) và
`changes/WP-BACKDROP-model/survey.py`.

## 1. Vấn đề và kết luận

Cảnh (c) của WP-BACKDROP 6.1 có khoảng rộng 53 mã trên llvmpipe, 29 mã trên WARP; trần là 24. Đo trên GPU cho thấy đây
không chỉ là khoảng của mô hình quá rộng: **ảnh thật cũng sai**. Hai nguyên nhân, tách ở mục 2:

- **Lượng tử 8 bit của target mờ** (có trên mọi adapter): kênh tối lệch. Bằng chứng chính là cảnh (e): lệch 5 mã ở `d` = 1, ngay
  với lọc "không đổi"; mô phỏng với giải mã đúng vẫn ra 5.
- **Sai số giải mã sRGB riêng của llvmpipe**: làm số ở cảnh (c) lớn lên nhiều. 8 và 10 mã là số riêng của llvmpipe, không đại
  diện cho GPU khác: mô phỏng với giải mã đúng chỉ còn 4 mã so thuật toán `f64` (4 và 6 so lý tưởng).

Đổi target của `Down`, `H`, `V` sang `Rgba16Float` đưa mọi cảnh về trong 24 mã trên cả hai cặp hằng và đưa lệch thật về
trong 3 mã, đều ở opacity 0,75. Không thêm pass, không đổi shader. **Cảnh (c) đúng 24 mã, không còn dư; ở opacity 1 khoảng
cộng dồn vượt trần** (mục 7).

## 2. Lệch thật trên GPU

home1, llvmpipe Mesa 25.2.8 (LLVM 20.1.2), chuỗi `Down`/`H`/`V`/`fs_backdrop` thật với texture dựng sẵn; σ 4, 12, 24, 48,
128 px, bốn lọc của 6.1, opacity 0,75. "Lý tưởng" là Gaussian `f64` cắt 6σ. Đơn vị: mã; số là lệch lớn nhất.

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
- **WARP, đo trong CI Windows** (`main` `53c3fd77`, lượt 51753193816): 8 bit lệch lý tưởng 5 mã ở (e), `d` = 1, và 4 (`d` = 1), 6
  (`d` > 1) mã ở (c); f16 còn 1 mã ở cả hai cảnh. WARP giải mã sRGB gần đúng tuyệt đối, nên số đo này xác nhận kết quả mô phỏng
  "giải mã đúng" ở dưới.
- **Tách nguyên nhân (mô phỏng).** Đổi sang f16 bỏ cùng lúc lượng tử 8 bit và sai số giải mã sRGB khi đọc
  target mờ, nên riêng bảng trên không tách được hai thứ. Mô phỏng 8 bit với hai bảng giải mã (lệch lớn nhất, mã nguyên):

  | Cảnh, bậc | So lý tưởng: giải mã llvmpipe | So lý tưởng: giải mã đúng | So thuật toán `f64`: giải mã llvmpipe | So thuật toán `f64`: giải mã đúng |
  |---|---|---|---|---|
  | c, `d` = 1 | 14 | 4 | 14 | 4 |
  | c, `d` > 1 | 10 | 6 | 8 | 4 |
  | e, `d` = 1 | 5 | **5** | 5 | **5** |
  | e, `d` > 1 | 5 | 4 | 5 | 4 |

  Cảnh (e) ở `d` = 1 không đổi theo giải mã, nên lệch là do lượng tử 8 bit. Cảnh (c) với giải mã đúng chỉ còn quá Q4 một mã ở
  `d` = 1 và nằm trong Q4 ở `d` > 1. Mô phỏng cho 14 mã ở (c), `d` = 1, còn GPU đo 8: chỉ dùng để tách nguyên nhân. Cột so lý
  tưởng tính ở σ 4, 12, 24, 48 với hai lọc "không đổi" và bão hoà 1,8; cột so thuật toán tính cả σ 128 và bốn lọc.
- Mọi pixel của chuỗi f16 nằm trong khoảng, kể cả khi không nới ±1 mã của G-K2.
- Sai số ghi `Rgba16Float` của llvmpipe đo được: cắt về 0, lệch từ −0,997 tới −0,001 lần `2^-10`. WARP
  trong CI Windows ra cùng khoảng đó; mô hình của WARP lúc đó dùng ±1 ulp, rộng hơn số đo (siết 2026-12-26).

## 3. Các cách đã so

Bề rộng khoảng (mã) ở opacity 0,75 theo thứ tự cảnh a, b, c, d, e, f. "Lệch thật" là lệch lớn nhất
**mô phỏng** ở cảnh (c) và (e) so thuật toán `f64`, giải mã của llvmpipe rồi WARP. Mô phỏng cho cách cũ 13,7 mã ở (c) trong khi GPU đo được 8 (so cùng thuật
toán), nên cột này chỉ dùng để xếp hạng.

| Cách vẽ | llvmpipe | WARP | Lệch thật (c) | Lệch thật (e) | Byte target thêm | Đạt 24? |
|---|---|---|---|---|---|---|
| Cách cũ: 8 bit mọi target | 10, 12, 53, 12, 19, 12 | 6, 5, 29, 13, 20, 3 | 13,7; 4,3 | 4,9; 4,9 | 0 | không |
| f16 chỉ `Down` | 8, 8, 48, 12, 18, 9 | 7, 4, 35, 13, 20, 4 | 13,7; 4,3 | 4,9; 4,9 | xem dưới | không |
| f16 chỉ `H` | 7, 8, 45, 11, 19, 9 | 4, 5, 27, 13, 13, 4 | 8,0; 6,1 | 4,8; 4,8 | nửa của "mọi pass" | không |
| f16 chỉ `V` | 7, 9, 47, 11, 14, 10 | 4, 4, 27, 13, 12, 3 | 8,4; 5,4 | 4,8; 4,8 | xem dưới | không |
| f16 `Down` và `V` (cùng target `L1`) | 5, 5, 35, 11, 11, 7 | 5, 3, 30, 13, 12, 4 | 8,4; 5,4 | 4,8; 4,8 | nửa của "mọi pass" | không |
| **f16 mọi pass mờ (đã chọn)** | 3, 2, **24**, 2, 6, 3 | 4, 1, **24**, 3, 5, 3 | 1,1; 0,6 | 1,6; 0,6 | bảng ở mục 4 | **có** |
| 8 bit, nhiễu ±0,5 mã trước lượng tử | 9, 9, 49, 15, 22, 10 | 7, 6, 37, 22, 20, 8 | 10,7; 4,8 | 7,7; 7,7 | 0 | không |
| 8 bit, chỉ đọc nền chính xác (view unorm) | 8, 9, 44, 11, 18, 9 | 6, 5, 29, 13, 20, 3 | 13,7; 4,3 | 4,9; 4,9 | 0 | không |
| 8 bit, view unorm, shader giải mã và mã hoá | 3, 2, 6, 2, 6, 2 | 3, 3, 6, 2, 7, 3 | 4,3; 4,3 | 4,9; 4,9 | 0 | có |
| f16 mọi pass và đọc nền chính xác | 3, 1, 24, 2, 4, 3 | 4, 1, 24, 3, 5, 3 | 0,6; 0,6 | 0,6; 0,6 | như hàng đã chọn | có |

- **f16 chỉ một pass:** `Down` và `V` ghi cùng target `L1`, nên tách riêng chúng đòi thêm một target.
- **Shader tự mã hoá, giữ 8 bit:** qua cổng với khoảng hẹp nhất, nhưng ảnh vẫn lệch 4–5 mã ở (c) và (e): sửa cổng, không sửa
  ảnh. Nó còn cần giải mã sRGB trong shader cho **mỗi** texel nhân đọc, và cần view khác định dạng (backend GL có thể
  thiếu). Sai số mã hoá 0,03 mã của hàng này là giả định, chưa đo. Đây là phương án dự phòng nếu các phép đo ở mục 6 không đạt.
- **Đổi thứ tự:** bão hoà hiện đã chạy sau cùng, trong lệnh ghép, trước lần lượng tử cuối. Đưa nó lên trước khi mờ là đột
  biến PK-9: phép kẹp phi tuyến làm đổi ảnh. Không có thứ tự nào tốt hơn để thử.
- **Đột biến:** 12 đột biến mô phỏng (PK-2, 6, 7, 8, 9, 10, 21, 25, nhân cắt 2σ, σ +5 %, phóng lệch nửa texel, `H` lệch một
  texel) bị bắt đủ ở mọi cách, trong đó 10 ngay ở cảnh (c). f16 bắt nhiều pixel-kênh hơn cách cũ (1.169.067 so với
  1.096.597 trên llvmpipe). Trên GPU, bốn sửa sai ở cảnh (c) đều đỏ với f16: đọc 0 ngoài `G_P`, đọc lệch một pixel, σ +5 %,
  bão hoà 1,7 thay 1,8.

## 4. Giá phải trả

`bytes_bd(k) = 4·|Ŝ| + [σ_px ≥ 0,25] · 2·8·|A| / d(k)² + [σ_px < 0,25 ∧ m_Δ > 0] · 4·|A|`; chỉ target của `Down`, `H`, `V` đổi.
`B̂` và target của `Cap` (khúc xạ ở σ 0) giữ 8 bit: `Cap` chỉ chép, và đọc rồi ghi lại 8 bit không đổi mã nào (đo trên llvmpipe,
WP-BACKDROP 11.3). Không cảnh nào trong bảng có pass `Cap`; khúc xạ ở σ 0 không tốn thêm byte.

| Cảnh ngân sách | 8 bit (B) | f16 (B) | Tăng |
|---|---|---|---|
| S-BD4 1080p, σ 24, `k` = 0 | 10.094.080 | 11.893.760 | 17,8 % |
| S-BD4 1080p, σ 24, `k` = 1 | 8.744.320 | 9.194.240 | 5,1 % |
| S-BD4 1440p, σ 24, `k` = 0 | 17.585.152 | 20.424.704 | 16,1 % |
| S-GL1 scale 1 | 622.496 | 764.992 | 22,9 % |
| S-GL1 scale 1,5 | 1.393.920 | 1.707.840 | 22,5 % |
| S-GL1 scale 2 | 2.057.088 | 2.194.176 | 6,7 % |
| S-BD4 1080p, σ 4 (`d` = 1), `k` = 0 | 27.955.200 | 47.616.000 | **70,3 %** |
| S-BD4 1080p, σ 4, `k` = 1 | 13.209.600 | 18.124.800 | 37,2 % |

- σ nhỏ trên bảng lớn tốn nhiều byte nhất (R-K2). Vẫn cần f16 ở `d` = 1: đó là nơi cảnh (e) lệch 5 mã, và khoảng của cảnh (c) ở
  σ 4 rộng 47.
- 70,3 % không phải trần. Ở `d` = 1 tỉ lệ tăng khi bảng nhỏ so với lề: S-BD4 1080p σ 8 là 72,0 %, S-GL1 scale 1 với σ 8 là 76,1 %,
  bảng 64 × 64 px với σ 8 là 92,6 %. Tỉ lệ luôn dưới 100 % vì `B̂` không đổi.
- Thang H-K dùng công thức mới nên hạ bậc sớm hơn ở cùng ngân sách.
- Số pass, số lần đọc: không đổi. Băng thông target mờ gấp đôi.
- **Thời gian GPU của riêng chuỗi `Down`/`H`/`V`** (bốn bảng S-BD4, RTX 5060, Vulkan, driver 621.47, bản release; một lần chạy, 48
  vòng ABBA/BAAB, 96 mẫu mỗi định dạng; nhánh `measure/backdrop-half-float-time`, `66ee1f85`), trung vị:

  | Khung | σ px | 8 bit (ms) | f16 (ms) | Tỉ số f16 / 8 bit [KTC 95 %] |
  |---|---|---|---|---|
  | 1080p | 4 | 0,495 | 0,458 | 0,927 [0,926; 0,927] |
  | 1080p | 24 | 0,197 | 0,198 | 1,000 [0,998; 1,002] |
  | 1440p | 4 | 0,830 | 0,757 | 0,912 [0,911; 0,912] |
  | 1440p | 24 | 0,292 | 0,304 | 1,042 [1,040; 1,043] |

  Chưa gồm chép nền, đoạn cắt và ghép, nên không thay N-K1. Chưa đo card hay backend khác.
- Pipeline: thêm một bộ `fs_down`, `fs_blur` cho `Rgba16Float`, tạo lười như bộ hiện có. `fs_backdrop` không đổi:
  nó đọc `N` bằng `textureLoad`.
- Định dạng: ADR 0015 mục 1.5 ghi `Rgba16Float` có mọi khả năng của `Rgba8UnormSrgb` (attachment, lấy mẫu, chép, MSAA) cộng
  storage, nên dùng được trên WebGPU, DX12, Vulkan và Metal mà không cần feature. Pass mờ ghi thay, không trộn; WebGPU có
  cho trộn định dạng này (theo hiểu biết, chưa kiểm lại đặc tả). Đã chạy thật: chỉ Vulkan/llvmpipe. WebGL2 cần extension.

## 5. Nội dung sửa

Câu chữ nằm ở ADR, không chép lại ở đây: ADR 0019 QĐ-8 (gạch "Sửa 17") và mục 12; ADR 0015 QĐ-10 (gạch "Sửa 21").

**Đã làm cùng PR này:** WP-BACKDROP 3.2, 3.4–3.6, 3.8, N-K2, N-K7, 6.1 (bảng cổng có sai số ghi f16), 11.4 và bảng sinh của
`model.py` (byte, thang H-K, khoảng); WP-GLASS (byte khi có khúc xạ); số byte trong `backdrop_plan` và `backdrop_ref::level`,
hai hàm này mới chỉ test gọi. `bk6` kiểm từng pass ở opacity 1 cho cả sáu cảnh (mỗi khoảng
tính từ đầu vào đọc lại từ GPU, trần 24 mã); khoảng cộng dồn chỉ là cổng ở opacity 0,75.

**Còn lại, thuộc `bk6`:** định dạng target thật trong sổ target, pipeline mờ cho `Rgba16Float`, nối vào bộ vẽ.

## 6. Quyết định và điều kiện trước khi merge mã

Tóm tắt và quyết định: đầu ADR 0019 mục 12. Điều kiện (ADR 0019 mục 12.6):

- Mã nối vào bộ vẽ chỉ merge sau tag Beta.
- Đo sai lệch cả hai định dạng trên RTX 5060; f16 phải trong Q4 ở opacity 0,75 và 1.
- Khoảng không quá 24 mã: từng pass ở opacity 1, cộng dồn ở opacity 0,75.
- Đo N-K1 cho cả hiệu ứng trên RTX 5060.
- Không đạt thì mở lại ADR.

Ghi chú kỹ thuật: điều kiện (1) của Q10 nêu ví dụ gradient tối, nhưng cảnh đó (b) không vượt Q4 (2 mã); cảnh vượt là (e).
Quyết định nhận (e) làm bằng chứng (1).

## 7. Chưa chắc

- **Opacity 1.** Khoảng cộng dồn rộng nhất, tính bằng `changes/WP-BACKDROP-model/margin_f16.py` ở nhánh `docs/blur-shadow-offset`
  (`26459592`; chạy lại 2026-12-25), theo thứ tự cảnh a, b, c, d, e, f:

  | Cặp `δ`, `ε_q`; sai số ghi f16 | Opacity 0,75 | Opacity 1 |
  |---|---|---|
  | llvmpipe, cắt về 0 (đang dùng, đã đo) | 3, 2, **24**, 2, 6, 3 | 3, 3, **28**, 3, 15, 4 |
  | WARP, ±1 ulp (trần cũ) | 4, 1, **24**, 3, 5, 3 | 4, 2, **29**, 3, 10, 4 |
  | WARP, cắt về 0 (đo được trong CI; đang dùng từ 2026-12-26) | 3, 1, 14, 2, 3, 2 | 3, 1, 17, 2, 6, 3 |

  Đây là bề rộng khoảng kiểm, không phải ảnh sai. Riêng lệnh ghép, với nền mờ coi là đã biết, chỉ rộng 1–2 mã ở cả sáu cảnh;
  nên `bk6` kiểm từng pass ở opacity 1. Đã chạy thử và đo ở opacity 1 trên llvmpipe 2026-12-26: `changes/WP-BACKDROP-HALF-FLOAT-STEPS.md`.
- **Dư 0 ở cảnh (c) mỏng ở sai số ghi f16**, không ở `ε_q`: `ε_q` 0,4 vẫn ra 24 trên cả hai cặp. Bề rộng cảnh (c) theo sai số ghi
  (opacity 0,75; đã gồm 0,02 ulp mỗi phía cho tổng `f32` của shader):

  | Cặp `δ`, `ε_q` | Sai số ghi f16 (ulp) | Cảnh (c) |
  |---|---|---|
  | llvmpipe | cắt về 0: −1,02 / +0,02 (đang dùng, đã đo) | 24 |
  | llvmpipe | ±1,02 | **27** |
  | WARP | ±1,02 (trần cũ, rộng hơn số đo) | 24 |
  | WARP | ±1,03 | **25** |
  | WARP | ±1,1 | **26** |
  | WARP | cắt về 0 (đo được trong CI), hoặc làm tròn gần nhất (±0,52) | 14 |

- **WARP đã đo:** `half_store_errors_of_the_software_adapter` và `backdrop_chain_with_half_float_targets_in_interval` xanh trên WARP
  trong CI Windows (mục 2). WARP cắt về 0, −0,997 tới −0,001 ulp, nên trong giả định ±1 ulp. Mới một bản WARP. Hằng
  `HalfErrors::WARP` đã siết theo số đo (2026-12-26): cảnh (c) trên WARP còn 14, llvmpipe vẫn 24.
- Adapter khác vừa giải mã lệch như llvmpipe vừa ghi f16 lệch hai phía sẽ vượt 24.
- Chuỗi test nhận nền đã kẹp sẵn ở CPU; `read_P` trong shader thuộc `bk6`.
