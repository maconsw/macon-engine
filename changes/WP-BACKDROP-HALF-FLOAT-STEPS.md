# Target mờ nửa số thực của backdrop: độ dư, phép đo còn thiếu, các bước (#384, 2026-12-25)

**Trạng thái:** ADR đã chấp nhận ngày 2026-12-25 (PR #453; ADR 0019 mục 12, sửa 17). Phần số byte của h1 đã xong ở PR đó; h2, h3, h4 và `bk6` chưa làm. Số mục không ghi tên tệp là của `changes/WP-BACKDROP.md`. Tệp này không đổi ngưỡng 24 mã và không đổi mã vẽ. Số từ `changes/WP-BACKDROP-model/margin_f16.py`; test CPU
`backdrop_ref_half_float_scene_c_opaque_exceeds_the_interval_limit` ghim phần còn vượt.

**Cảnh nào còn vượt hay sát 24.** Mọi bề rộng khoảng đã công bố dùng opacity 0,75. `bk6` vẽ tấm trơn opacity 1, và khi đó cảnh (c) **vẫn vượt**:

| Cặp hằng, sai số ghi nửa số thực | opacity 0,75: a, b, c, d, e, f | opacity 1: a, b, c, d, e, f |
|---|---|---|
| llvmpipe, cắt về 0 (đã đo) | 3, 2, **24**, 2, 6, 3 | 3, 3, **28**, 3, 15, 4 |
| WARP, ±1 ulp (đang dùng) | 4, 1, **24**, 3, 5, 3 | 4, 2, **29**, 3, 10, 4 |
| WARP, cắt về 0 (đã đo trong CI) | 3, 1, 14, 2, 3, 2 | 3, 1, 17, 2, 6, 3 |

- Ở cảnh (c), ca vượt là σ 12 px, bão hoà 1,8: hai pixel-kênh trên mỗi cặp đang dùng (hai hàng đầu; hàng cuối không vượt). Thêm σ 6, 8, 9, 16, 20 px thì số lớn nhất của cảnh (c) không đổi. Năm cảnh kia nhiều nhất
  là 15 mã.
- Có hay không có nội dung trên tấm kính cho cùng kết quả ở cảnh (c).
- **Đây là độ rộng của khoảng kiểm, không phải ảnh sai.** Ở opacity 0,75, ảnh thật lệch tham chiếu nhiều nhất 3 mã (llvmpipe), 1 mã (WARP). Ở opacity 1 chưa đo.
- **Nguyên nhân, llvmpipe:** sai số giải mã sRGB của nền (`δ` 0,35). Đọc nền chính xác thì cảnh (c) còn 14 (opacity 0,75) và 16 (opacity 1).
- **Nguyên nhân, WARP:** giả định ±1 ulp rộng hơn số đo (−0,997 tới −0,001 ulp, CI main `fe7ee82e`).

**Cổng `bk6`, ngưỡng vẫn 24 (ADR 0019 mục 12.6, WP-BACKDROP 6.1 và 11.5):** kiểm **từng pass** với đầu vào đọc lại từ GPU (cách đã quyết ở 11.3) cho mọi cảnh ở opacity 1, và giữ khoảng cộng dồn ở
opacity 0,75. Target nửa số thực đọc lại không mất gì, nên riêng lệnh ghép chỉ rộng 1–2 mã ở cả sáu cảnh.

**Phép đo còn thiếu trước `bk6`:**

| Phép đo | Chờ gì | Vì sao cần |
|---|---|---|
| Chuỗi mờ thật ở opacity 1 (`backdrop_tests.rs` đang cố định 0,75), llvmpipe và WARP | Không chờ gì; là test GPU nên không làm ở việc này | Chưa biết ảnh thật lệch bao nhiêu ở đúng ca của `bk6` |
| Kiểm từng pass chạy thử trên GPU | h4 | Cổng đã quyết nhưng chưa chạy lần nào |
| D-1, D-4, D-5 của `bk0` (chép hộp con, `COPY_SRC` ở viewport, cắt pass 4 mẫu) | PR #379 | `bk4` dựa vào ba điều này |
| `read_P` trong shader | `bk6` | Test hiện nay kẹp nền sẵn ở CPU |
| `δ`, `ε_q`, sai số ghi nửa số thực trên GPU thật | Máy RTX (#116) | Mới có hai adapter phần mềm |
| Thời gian cả hiệu ứng (N-K1), gồm chép nền và ghép | `bk6`, `bk14`, máy RTX | Số ở PR #453 chỉ là chuỗi mờ, trên một card |

**Các bước**, mỗi bước một PR. h2, h3 và `bk6` là mã nối vào bộ vẽ: chỉ merge sau tag Beta (ADR 0019 mục 12.6).

| Bước | Tệp | Test phải có | Đột biến phải đỏ | Xong khi |
|---|---|---|---|---|
| **h1** Số trong kế hoạch và mô hình byte. **Phần byte: xong ở PR #453** (kế hoạch, `model.py`, `backdrop_plan::backdrop_level`, `backdrop_ref::level`). **Còn lại:** siết `HalfErrors::WARP`; mã giữ ±1,02 vì mới đo một bản WARP | mục 3.4–3.6, 3.8, N-K2, N-K7; `model.py` (`panel`, thang H-K, bảng sinh); `backdrop_ref::level`; `gpu/backdrop_plan.rs::backdrop_level`; `HalfErrors::WARP` siết theo số đo (−1,02 / +0,02; test ghim opacity 1 của cặp WARP đổi từ 29 xuống 17) | `backdrop_bytes_fixed`, `backdrop_plan_matches_model`, `backdrop_ladder_matches_enumeration` với số mới; `model.py --check` | Tính `B̂` 8 B; tính `L1` 4 B; quên nhân đôi ở `d = 1` | S-BD4 1080p σ 24 ra 11.893.760 B, σ 4 ra 47.616.000 B ở cả ba bản tính |
| **h2** Định dạng target | `gpu/targets/book.rs` (`TargetFormat` thêm nửa số thực, 8 B), `gpu/targets.rs`. **Vùng việc khác đang sửa: chờ xong** | Byte và khoá tái dùng: target 8 bit và nửa số thực cùng cỡ không dùng chung ô | Trả 4 B; bỏ định dạng khỏi khoá | Sổ byte bằng h1; ảnh và bộ đếm của `rt1_ab` không đổi |
| **h3** Pipeline mờ theo định dạng | `gpu/effect_draw.rs`: `EffectState` giữ hai bộ, tạo lười; `encode_effect` chọn theo định dạng của target đích | Khung có cả `Blur` và chuỗi backdrop: mỗi pass đúng pipeline; khung không backdrop không tạo bộ thứ hai | Luôn chọn bộ 8 bit; tạo cả hai bộ ngay từ đầu | `Blur`, `DropShadow` cùng byte với trước |
| **h4** Cổng từng pass | `gpu/effect_draw/backdrop_tests.rs`, `graphics/backdrop_ref.rs` | Sáu cảnh, opacity 0,75 và 1: `Down`, `H`, `V`, ghép, mỗi pass so khoảng tính từ đầu vào GPU thật; thêm khoảng cộng dồn cả chuỗi ở opacity 0,75; ảnh cuối lệch thuật toán ≤ 3 mã | Đọc 0 ngoài `G_P`; `H` lệch một texel; σ +5 %; bão hoà 1,7; bỏ một pass khỏi vòng kiểm | Mọi khoảng ≤ 24, không pixel nào ngoài, trên llvmpipe và WARP |
| **bk6** | như mục 5, sau `bk4`, `bk5`, `bl5` | hàng `bk6` của mục 5, cổng của h4 chạy qua `Gpu::draw` | PK-2, 4–10, 21, 22, 25 | hàng `bk6`, cộng ĐO-K3 ở opacity 1 |

Phần còn lại của h1, h3 và h4 không cần PR #379. h3 cần h2.
