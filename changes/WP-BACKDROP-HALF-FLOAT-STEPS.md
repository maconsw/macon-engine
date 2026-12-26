# Target mờ nửa số thực của backdrop: độ dư, phép đo còn thiếu, các bước (#384, 2026-12-25)

**Trạng thái:** ADR đã chấp nhận ngày 2026-12-25 (PR #453; ADR 0019 mục 12, sửa 17). h1 xong (phần byte ở PR đó, siết trần WARP 2026-12-26). h4 xong trên llvmpipe và WARP 2026-12-26 (PR #484). h2, h3 có mã 2026-12-26 trên nhánh `feat/wp-backdrop-h2-h3` (trên cây lớp, chưa merge). `bk6` chưa làm. Số mục không ghi tên tệp là của `changes/WP-BACKDROP.md`. Tệp này không đổi ngưỡng 24 mã và không đổi mã vẽ. Số từ `changes/WP-BACKDROP-model/margin_f16.py`; test CPU
`backdrop_ref_half_float_scene_c_opaque_exceeds_the_interval_limit` ghim phần còn vượt.

**Cảnh nào còn vượt hay sát 24.** Mọi bề rộng khoảng đã công bố dùng opacity 0,75. `bk6` vẽ tấm trơn opacity 1, và khi đó cảnh (c) **vẫn vượt**:

| Cặp hằng, sai số ghi nửa số thực | opacity 0,75: a, b, c, d, e, f | opacity 1: a, b, c, d, e, f |
|---|---|---|
| llvmpipe, cắt về 0 (đã đo) | 3, 2, **24**, 2, 6, 3 | 3, 3, **28**, 3, 15, 4 |
| WARP, ±1 ulp (trần cũ) | 4, 1, **24**, 3, 5, 3 | 4, 2, **29**, 3, 10, 4 |
| WARP, cắt về 0 (đã đo trong CI; đang dùng) | 3, 1, 14, 2, 3, 2 | 3, 1, 17, 2, 6, 3 |

- Ở cảnh (c), ca vượt là σ 12 px, bão hoà 1,8: hai pixel-kênh ở mỗi hàng trong hai hàng đầu (hàng cuối không vượt). Thêm σ 6, 8, 9, 16, 20 px thì số lớn nhất của cảnh (c) không đổi. Năm cảnh kia nhiều nhất
  là 15 mã.
- Có hay không có nội dung trên tấm kính cho cùng kết quả ở cảnh (c).
- **Đây là độ rộng của khoảng kiểm, không phải ảnh sai.** Ở opacity 0,75, ảnh thật lệch tham chiếu nhiều nhất 3 mã (llvmpipe), 1 mã (WARP). Ở opacity 1: bảng "Đo ở h4" dưới đây.
- **Nguyên nhân, llvmpipe:** sai số giải mã sRGB của nền (`δ` 0,35). Đọc nền chính xác thì cảnh (c) còn 14 (opacity 0,75) và 16 (opacity 1).
- **WARP, đã hết vượt:** trần cũ ±1 ulp rộng hơn số đo (−0,99708 tới −0,00098 ulp). Siết thành −1,02/+0,02 dù mới đo một bản (driver
  10.0.26100.33648, hai lượt CI main 2026-12-25 cùng số: `d2c46b6f`, `d2f13f13`): trần hẹp chỉ làm cổng chặt hơn, và bản WARP ghi khác thì
  `half_store_errors_of_the_software_adapter` đỏ ngay trên máy đó, không có xanh giả. Test
  `half_errors_cover_only_the_measured_store` ghim rằng trần không nhận làm tròn gần nhất hay làm tròn lên.

**Cổng `bk6`, ngưỡng vẫn 24 (ADR 0019 mục 12.6, WP-BACKDROP 6.1 và 11.5):** kiểm **từng pass** với đầu vào đọc lại từ GPU (cách đã quyết ở 11.3) cho mọi cảnh ở opacity 1, và giữ khoảng cộng dồn ở
opacity 0,75. Target nửa số thực đọc lại không mất gì, nên riêng lệnh ghép chỉ rộng 1–2 mã ở cả sáu cảnh.

**Đo ở h4** (llvmpipe, Mesa 25.2.8, LLVM 20.1.2, 2026-12-26; σ 4, 12, 24, 48, 128 px, bốn lọc; mã). Số của WARP ở dưới bảng.

| Số đo, target mờ `Rgba16Float` | a | b | c | d | e | f |
|---|---|---|---|---|---|---|
| Khoảng rộng nhất, `Down` | 0,46 | 0,72 | 0,81 | 0,79 | 0,81 | 0,79 |
| Khoảng rộng nhất, `H` | 0,46 | 0,72 | 0,81 | 0,79 | 0,81 | 0,79 |
| Khoảng rộng nhất, `V` | 0,26 | 0,26 | 0,26 | 0,26 | 0,26 | 0,26 |
| Khoảng rộng nhất, ghép, opacity 0,75 | 1 | 2 | 2 | 2 | 2 | 2 |
| Khoảng rộng nhất, ghép, opacity 1 | 1 | 2 | 2 | 2 | 2 | 2 |
| Ảnh cuối lệch thuật toán `f64`, opacity 0,75 | 1 | 1 | 1 | 1 | 2 | 1 |
| Ảnh cuối lệch lý tưởng, opacity 0,75 | 1 | 1 | 3 | 1 | 2 | 1 |
| Ảnh cuối lệch thuật toán `f64`, opacity 1 | 1 | 1 | 2 | 1 | 3 | 1 |
| Ảnh cuối lệch lý tưởng, opacity 1 | 1 | 1 | 4 | 1 | 3 | 1 |

Kênh ngoài khoảng từng pass: 0 ở mọi cảnh trên cả ba bộ vẽ đã đo. Cổng nới lệnh ghép 1 mã. Khi không nới, Mesa 25.2.8 và WARP vẫn 0; Mesa
26.2.4 (LLVM 22.1.2, CI Ubuntu của PR #484) có 82 kênh ở lệnh ghép của cảnh (b), opacity 1.

**WARP** (driver 10.0.26100.33648, CI Windows của PR #484, `103ac027`), target mờ `Rgba16Float`: khoảng rộng nhất 0,26 mã ở `Down`, `H`, `V` và
1 mã ở lệnh ghép, mọi cảnh, cả hai opacity. Ảnh cuối lệch thuật toán `f64` và lý tưởng nhiều nhất 1 mã ở opacity 0,75; ở opacity 1 nhiều nhất
2 mã (cảnh (c)), các cảnh khác 1 mã.

Trên llvmpipe, target mờ 8 bit ở opacity 1 lệch thuật toán tới 13 mã (cảnh (e)),
11 mã (cảnh (c)): lý do dùng nửa số thực còn mạnh hơn ở opacity 0,75.

**Phép đo còn thiếu trước `bk6`** (D-1, D-4, D-5 đã dò xong trên llvmpipe 2026-12-26: WP-BACKDROP 11.6):

| Phép đo | Chờ gì | Vì sao cần |
|---|---|---|
| `read_P` trong shader | `bk6` | Test hiện nay kẹp nền sẵn ở CPU |
| `δ`, `ε_q`, sai số ghi nửa số thực trên GPU thật | Máy RTX (#116) | Mới có hai adapter phần mềm |
| Thời gian cả hiệu ứng (N-K1), gồm chép nền và ghép | `bk6`, `bk14`, máy RTX | Số ở PR #453 chỉ là chuỗi mờ, trên một card |

**Các bước**, mỗi bước một PR. h2, h3 và `bk6` là mã nối vào bộ vẽ: chỉ merge sau tag Beta (ADR 0019 mục 12.6).

| Bước | Tệp | Test phải có | Đột biến phải đỏ | Xong khi |
|---|---|---|---|---|
| **h1** Số trong kế hoạch và mô hình byte. **Xong:** phần byte ở PR #453 (kế hoạch, `model.py`, `backdrop_plan::backdrop_level`, `backdrop_ref::level`); siết `HalfErrors::WARP` 2026-12-26 | mục 3.4–3.6, 3.8, N-K2, N-K7; `model.py` (`panel`, thang H-K, bảng sinh); `backdrop_ref::level`; `gpu/backdrop_plan.rs::backdrop_level`; `HalfErrors::WARP` siết theo số đo (−1,02 / +0,02; test ghim opacity 1 của cặp WARP đổi từ 29 xuống 17) | `backdrop_bytes_fixed`, `backdrop_plan_matches_model`, `backdrop_ladder_matches_enumeration` với số mới; `model.py --check` | Tính `B̂` 8 B; tính `L1` 4 B; quên nhân đôi ở `d = 1` | S-BD4 1080p σ 24 ra 11.893.760 B, σ 4 ra 47.616.000 B ở cả ba bản tính |
| **h2** Định dạng target. **Có mã** 2026-12-26: `half_float_targets_have_their_own_key_and_bytes`, `pool_creates_half_float_targets_at_any_output_format` | `gpu/targets/book.rs` (`TargetFormat::Rgba16Float`, 8 B), `gpu/targets.rs` | Byte và khoá tái dùng: target 8 bit và nửa số thực cùng cỡ không dùng chung ô | Trả 4 B; bỏ định dạng khỏi khoá | Sổ byte bằng h1; ảnh và bộ đếm của `rt1_ab` không đổi |
| **h3** Pipeline mờ theo định dạng. **Có mã** 2026-12-26: `each_effect_pass_uses_the_pipelines_of_its_target_format` | `gpu/effect_draw.rs`: `EffectState` giữ hai bộ, tạo lười; `encode_effect` chọn theo định dạng của target đích | Khung có cả `Blur` và chuỗi backdrop: mỗi pass đúng pipeline; khung không backdrop không tạo bộ thứ hai | Luôn chọn bộ 8 bit; tạo cả hai bộ ngay từ đầu | `Blur`, `DropShadow` cùng byte với trước |
| **h4** Cổng từng pass. **Xong trên llvmpipe và WARP** 2026-12-26: `backdrop_chain_per_pass_in_interval`, `backdrop_per_pass_gate_catches_mutants` (đủ năm đột biến, mỗi cái đỏ đúng bước của nó) | `gpu/effect_draw/backdrop_tests.rs`, `graphics/backdrop_ref.rs` | Sáu cảnh, opacity 0,75 và 1: `Down`, `H`, `V`, ghép, mỗi pass so khoảng tính từ đầu vào GPU thật; thêm khoảng cộng dồn cả chuỗi ở opacity 0,75; ảnh cuối lệch thuật toán ≤ 3 mã | Đọc 0 ngoài `G_P`; `H` lệch một texel; σ +5 %; bão hoà 1,7; bỏ một pass khỏi vòng kiểm | Mọi khoảng ≤ 24, không pixel nào ngoài, trên llvmpipe và WARP |
| **bk6** | như mục 5, sau `bk4`, `bk5`, `bl5` | hàng `bk6` của mục 5, cổng của h4 chạy qua `Gpu::draw` | PK-2, 4–10, 21, 22, 25 | hàng `bk6`, cộng ĐO-K3 ở opacity 1 |

h3 không cần PR #379, cần h2.

**Ghi chú của h2, h3:**

- Khung không có pass hiệu ứng: đường vẽ không thêm lệnh nào. Khung có `Blur`, `DropShadow`: thêm một lượt duyệt pass trên CPU để
  biết định dạng target; không thêm pass, buffer, byte hay pipeline.
- Bộ nửa số thực tạo đủ bốn pipeline như bộ của đích, dù chuỗi backdrop chỉ dùng hai (`fs_down`, `fs_blur`). Khung backdrop đầu tiên vì vậy
  tạo thừa hai pipeline; chưa đo thời gian.
- **Còn chặn `bk6`:** luật K7 của `FramePlan::validate` đòi mọi pass vẽ ghi target cùng định dạng đích, nên kế hoạch có target
  `Rgba16Float` bị từ chối (`AttachmentMismatch`). `gpu/plan.rs` không thuộc h2, h3; `bk4` (hoặc `bk6`) phải cho riêng pass hiệu ứng
  ghi định dạng này. Test của h3 đi qua `Gpu::encode_plan`, không qua `validate`.
