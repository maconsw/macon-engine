# WP-BLUR: `Effect`, `with_effects`, `Effect::Blur` và `Effect::DropShadow` trên lớp (kế hoạch, BƯỚC 0)

Nguồn: ADR 0019 (QĐ-1, QĐ-3, QĐ-6, QĐ-8, QĐ-9, QĐ-10, QĐ-12, 4.1, 4.3, 4.4, mục 6, mục 9, X1–X4, X7, X10, X13–X15,
X18, 8.1 ĐO-OOM và ĐO-SIGMA, 8.2), ADR 0015 (QĐ-3, QĐ-4, QĐ-7, QĐ-10, QĐ-12, QĐ-14, QĐ-15), ADR 0017 QĐ-8;
`ENGINE-FX-PLAN.md` (PM, ngoài repo) hàng WP-BLUR và CPU-REF-BLUR (`:141-144`), mục 5 (M-V2), mục 6 (cổng chung), đường
găng (`:72`), quyết định 2026-12-14 (`:287-289`); `changes/WP-LAYER.md` (đã merge qua PR #173; mẫu cấu trúc, D-L 3.4,
R-L 3.12, R-D 3.14, 6.1, 6.5, 7.3, mục 9), `changes/WP-SHADOW.md`, `changes/WP-RT1.md` (3.2 "chừa chỗ", Q-3),
`changes/WP-MSAA.md` (7.3). Nhánh `docs/wp-blur-plan` từ `origin/main` `da2aff4`; bản blurplan-decisions merge
`origin/main` `887d975` (WP-LAYER `L-b2`, PR #183, #185), mọi `tệp:dòng` vẫn đọc ở `da2aff4` trừ chỗ ghi "ở `887d975`"
(`display_list/layer.rs` chỉ có từ `L-b2`). ADR 0019 đọc ở `origin/main`;
PR #182 (ADR sửa 10, chưa merge lúc viết) chỉ đổi tiêu chí bộ nhớ lớp và oracle khoảng của X5, kế hoạch này không dựa
vào chữ của PR đó.

**Phạm vi (chủ dự án 2026-12-20):** API hiệu ứng hoãn từ WP-LAYER sang đây (Q-L3); `Effect`, `with_effects` (kể cả các
ca lỗi X2 mà WP-LAYER đã hoãn), `Effect::Blur{σ}` và `Effect::DropShadow` trên lớp, biên (`effect_chain_bounds`), cache
(chỉ phần không đổi khoá), damage. **Không** `Backdrop`, **không** Glass.

**Trạng thái (2026-12-22): đang triển khai; mọi câu hỏi 8.2 đã quyết (Q-B3, Q-B7, Q-B11, Q-B15 chủ dự án 2026-12-20; Q-B1, Q-B2, Q-B4–Q-B6,
Q-B8–Q-B10, Q-B12–Q-B14 PM quyết 2026-12-20 theo khuyến nghị).
Mã đã merge (2026-12-22): bl1 (PR #200, tham chiếu CPU, chỉ test), bl2 (PR #198, hàm thuần, `blur_plan` chưa nối vào bộ
vẽ), bl3 và bl4 (PR #324, 11.3): `Effect` còn `pub(crate)`, chưa khung thật nào vẽ blur. Phần encode của
bl5, bl6 không cần lớp đã có (11.6), cùng mô hình cổng theo adapter và ảnh golden CPU (11.7); phần còn lại chờ `L-b4` merge (11.4).** Điều kiện bắt đầu implementation:
5.1; giao việc: 5.2. Khi viết kế hoạch, WP-LAYER mới có mã tới `L-b2` (PR #183, #185); các bước khác của nó là kế hoạch, nên mọi phụ thuộc
ở đây là vào **bước kế hoạch** của WP-LAYER, ghi `L-b0`..`L-b13` (`changes/WP-LAYER.md` mục 5); bước của kế hoạch này
ghi `bl0`..`bl14`. Khi viết kế hoạch chưa chạy cargo nào (chỉ tài liệu).

**Nhãn nguồn.** "suy ra từ mã" = đọc mã ở `da2aff4`, chưa chạy. "tính" = số học tay hoặc `fractions.Fraction`. "mô
hình" = Python cục bộ, `f64`/numpy, lệnh nguyên văn ở phụ lục A (không ghi tệp vào repo). "chưa đo: cần home1" = bước ghi
trong 2.3. "chưa đo: cần RTX" = máy của chủ dự án qua `gpu-run` (nợ #116). Không số nào trong tệp này là số đo GPU.
Đường dẫn không ghi gốc nằm dưới `crates/macon-engine/src/`.

## 0. Quyết định đã có, không đổi trong WP này

- ADR 0019, 0013, 0015 đã duyệt. API công khai của WP này **chỉ** gồm mục của ADR 0019: 4.4 (`Effect`, `Blur`,
  `DropShadow`, mỗi kiểu `new`/`css`), 4.3 (`LayerPrimitive::with_effects`, `effects()`), 4.1 (`MAX_EFFECTS_PER_LAYER`),
  QĐ-10 (`FrameStats::effect_passes`, ADR 0015 QĐ-12; WP-LAYER giao cho WP-BLUR ở Q-L5).
- Q-L3 (chủ dự án 2026-12-20): `Effect`, `with_effects`, `effects()` công khai **cùng lúc** engine vẽ được `Blur` và phương
  án lùi của từng hàng QĐ-8 liên quan có test (ADR 0019 mục 9, `0019:851`). Chỗ dự trữ `effects` riêng tư trong
  `LayerPrimitive` do `L-b2` để sẵn (WP-LAYER 3.3).
- Chỉ đạo 2026-12-14 (ADR 0019 8.2, `0019:745-843`): cơ chế `B_eff` (cài ở `L-b10`) nhận thêm target của `Blur`/
  `DropShadow`; X18 thêm ca `Blur`; ĐO-OOM có số cho blur; **`α` chốt ở WP-BLUR** nếu WP-LAYER chỉ báo số (`0019:843`).
  Không có ba điều này thì WP không được nghiệm thu (6.7).
- Q1 (`ENGINE-FX-PLAN.md:289`): MSAA/PATH đi trước WP-LAYER/WP-BLUR; Beta không trễ vì Blur; WP-BLUR thuộc 0.2.x (Q2).
- Q4 (chủ dự án 2026-12-14): dung sai blur `d = 1` ≤ 3/255; `d > 1` max ≤ 8/255 **và** trung bình ≤ 1/255, so tham
  chiếu Gaussian đầy đủ. Cách áp (Q-B3, chủ dự án 2026-12-20): oracle CPU lý tưởng và oracle khoảng GPU độc lập; Q4 áp
  cho thuật toán `f64` (G-B1), cổng GPU là khoảng (G-B2), lệch GPU so lý tưởng chỉ đo (ĐO-B3), như Q-L11 của WP-LAYER;
  con số không đổi.
- Quyết định 2026-12-20 (bảng 8.2 là nguồn): chủ dự án chốt Q-B3 (trên), Q-B7 (`α = 0,75` **tạm thời**, chốt chính thức
  sau ĐO-OOM thật), Q-B11 (chấp nhận mô hình bộ nhớ P-B, giữ nguyên hard budget), Q-B15 (`with_effects` trả
  `InvalidEffect` khi màu `DropShadow` có NaN hoặc `±∞`; khác chữ ADR 0019 QĐ-9 bảng 1, sửa ở PR ADR riêng
  `docs/adr-blur-decisions`); PM quyết các câu còn lại theo khuyến nghị. Không mở rộng sang `Backdrop`/Glass; không bỏ nợ
  kỹ thuật (8.4).
- Q10: `Rgba16Float` chỉ khi có cả bằng chứng dải màu và bằng chứng nguyên nhân là 8 bit (ADR 0019 QĐ-8). Q17:
  `MAX_EFFECT_SIGMA_DP = 64` (có sẵn, `graphics/effect.rs:15`), `MAX_EFFECTS_PER_LAYER = 4`, `MAX_BLUR_SIGMA_PX = 256`
  (nội bộ); số chốt bằng đo, không freeze cùng ADR.
- WebGPU Core, không xin feature, **không compute shader** (ADR 0015 QĐ-10, Q11). Không thêm phụ thuộc; PRNG trong test
  tự viết, seed cố định.
- Không đổi `Cargo.toml`, `Cargo.lock`, `deny.toml`, `rust-toolchain.toml`, `.github`, ADR trong PR mã. Chữ ADR phải
  sửa theo quyết định (QĐ-9 bảng 1 màu `DropShadow`, Q-B15; cách áp Q4 cho blur, Q-B3) đi PR tài liệu riêng
  `docs/adr-blur-decisions` (ADR sửa 11, chủ dự án xem và merge), như WP-LAYER làm với PR #182. Chỗ chỉ cần làm rõ chữ
  (C-B4, C-B5, C-B10) còn là nợ N-10.
- Test GPU mới là **unit test của crate** trong `src/offscreen/blur*_tests.rs` (cùng lý do WP-LAYER mục 0: cần API
  `pub(crate)`, móc `#[cfg(test)]`, oracle `cfg(test)`). Không thêm dòng `GPU_TESTS`, không chạm `.github`.
- Không đổi shader có sẵn. Shader mới (`gpu/effect.wgsl`) chỉ từ `bl5`; hàm SDF của mặt nạ dùng chung với
  `gpu/layer.wgsl` của `L-b5` (một định nghĩa, ADR 0019 QĐ-3 "Mặt nạ `M`").

## 1. Mâu thuẫn và chỗ ADR không nói (nêu, không chặn)

| # | Nguồn | Vấn đề | Cách xử lý trong kế hoạch |
|---|---|---|---|
| C-B1 | ADR 0019 X2 (`0019:707`), phạm vi 2026-12-20 | Bốn ca lỗi của `with_effects` cần biến thể `Backdrop`/`Refraction` (hai `Backdrop`, hai `Refraction`, `Refraction` không `Backdrop`, `Backdrop` trên lớp không hình). WP này không làm `Backdrop`; công khai biến thể chỉ để test lỗi thì API hứa thứ chưa vẽ được (ADR mục 9) | Q-B1: hàm kiểm cấu trúc nội bộ trên **thẻ loại** (`EffectKind`, sáu loại) dùng chung cho `with_effects`; bốn ca chạy ở mức thẻ trong crate (`bl3`); ca công khai thêm khi WP-BACKDROP/WP-REFRACT công khai biến thể |
| C-B2 | `ENGINE-FX-PLAN.md:141, :144` (cắt `3σ`, mẹo song tuyến `⌈3σ/d⌉ + 1` lần đọc); ADR 0019 QĐ-12 (`reach ≥ ⌈3σ⌉`) | Mô hình (A.4 (1)): nhân cắt ở `3σ` rồi chuẩn hoá lệch Gaussian lý tưởng tới 4, 6, 8 mã ở rect **đen** trên nền trắng, σ = 2, 4, 8 px (`d = 1`), vượt Q4 (≤ 3). Nguồn: khối lượng bỏ ở đuôi `3σ` (0,27 % mỗi trục) dồn vào lõi, độ dốc sRGB ở tông tối khuếch đại. Cắt ở `4σ`: lệch lớn nhất 2 mã ở mọi σ của lưới, cả ba cảnh | Q-B2: `K = ⌈4σ'⌉`. Hệ quả: `reach` lớn hơn (3.4, A.1), số lần đọc mỗi pixel tăng (A.3: 130 thay 98 ở σ = 8 px) |
| C-B3 | Q4 (so ảnh với Gaussian đầy đủ), ADR 0015 QĐ-10 (target 8 bit) | Mô hình khoảng 8 bit (A.4 (2), `ε_q = 0,4`): ảnh GPU hợp lệ có thể rộng tới 22 mã ở rect đen trên nền trắng `d = 1` (alpha lưu tuyến tính 8 bit, tông tối khuếch đại); lý tưởng `f64` nằm ngoài khoảng tới 2 mã. Đòi "ảnh GPU ≤ 3/255 so lý tưởng" ở mọi pixel không chứng minh được bằng mô hình, chỉ biết khi đo | Q-B3 (chủ dự án 2026-12-20: oracle CPU lý tưởng và oracle khoảng GPU độc lập): Q4 là cổng của **thuật toán** `f64` trên CPU (G-B1, đạt với cắt `4σ`); cổng GPU là khoảng độc lập (G-B2), như WP-LAYER Q-L11; độ lệch GPU so lý tưởng chỉ là số đo (ĐO-B3). ADR 0019 mục 6 và X13 ghi theo ở sửa 11 (PR `docs/adr-blur-decisions`). Nếu ĐO-B3 thấy lệch lớn ở cảnh thật thì đó là bằng chứng (1) của Q10 (`Rgba16Float`), xử lý ở M-V2 |
| C-B4 | ADR 0019 mục 6 (`0019:671-673`): `d=1` 15,82 MiB, `d=2` 3,96, `d=4` 0,99, `d=8` 0,25 MiB ở 1080p | Kiểm lại (A.2a): đúng là `2 × (1920/d) × (1080/d) × 4` B. Ở `d = 1` hai target đó gồm cả target nội dung; ở `d > 1` không gồm. Số chưa tính lề `reach` của target (3.4) và căn bội 8 (Q-B10). Mô hình kế hoạch (A.2b): σ = 8 px toàn màn hình 1080p, đỉnh của lớp 18.966.528 B (18,09 MiB) gồm target nội dung, byte hiệu ứng 9.483.264 B (9,04 MiB) | Q-B11 (chủ dự án 2026-12-20: chấp nhận mô hình P-B, giữ nguyên hard budget): tiêu chí bộ nhớ = đỉnh **bằng mô hình** P-B (tất định, bộ đếm, CI), số ADR ghi để so; như WP-LAYER Q-L1. Byte hiệu ứng qua đúng ngân sách hiện có (`kiểm`, 3.6), không nới. Chữ mục 6 của ADR: N-10 |
| C-B5 | ADR 0019 QĐ-6 (`0019:195`): "Gaussian … kẹp cạnh trong vùng target" | Kẹp cạnh kéo màu mép target vào trong khi target bị clip tổ tiên cắt; CSS `filter: blur()` (SVG `feGaussianBlur` mặc định `edgeMode="none"`) coi ngoài ảnh là trong suốt. Với target `T` của 3.4, ngoài `T` mọi bước đều trong suốt **hoặc** không ảnh hưởng tới vùng thấy (chứng minh ở 3.4) | Q-B9: ngoài `T` là trong suốt (đọc ngoài biên trả 0). Kẹp cạnh để dành cho `Backdrop` (WP-BACKDROP, "kéo màu" có tài liệu). Chữ ADR làm rõ ở PR tài liệu riêng |
| C-B6 | ADR 0019 QĐ-12 (`0019:341`): `reach` lấy ở bậc thô nhất `d = 8` để biên không đổi khi hạ | Với σ nhỏ, `reach` là 19 px cho mọi σ_px ≤ 2 (A.1 (2)), trong khi `⌈4σ⌉` là 1–8 px: target, damage và vùng nguồn lớn hơn cần cho chất lượng `Full`. Hạ σ nhỏ xuống `d = 8` cũng làm ảnh lệch nhiều (A.4 (1b): σ = 1 px ép `d = 8` lệch tới 111 mã) | Giữ ADR (biên ổn định quan trọng hơn byte). Ghi nợ N-6: trần bậc hạ theo σ (cần sửa ADR) |
| C-B7 | `gpu/plan.rs` K7 (`AttachmentMismatch`, `:175`): pass `Draw` chỉ ghi định dạng đích | Ảnh alpha của `DropShadow` chỉ cần một kênh nhưng phải dùng target RGBA 8 bit sRGB như mọi target (4 B/px thay 1) | Chấp nhận ở V1; nợ N-3 (target một kênh cần đổi K7) |
| C-B8 | `gpu/plan.rs` K12 (`SlotShared`, `:198-204`), `Lifetimes::span` (`:222` "Người nhận: WP-BLUR") | Dùng chung một texture giữa hai target có khoảng sống rời nhau trong một khung vi phạm K12 (mỗi ô một `TargetId`). Ping-pong **trong** một lớp không cần (một `TargetId` được ghi nhiều lần, K2–K4 cho phép) | V1: mỗi lớp có bộ target riêng, đỉnh = tổng target sống cùng lúc theo `Lifetimes` (như WP-LAYER Q-L1). Dùng chung giữa các lớp: nợ N-4 (cùng hướng #174) |
| C-B9 | `gpu/frame_timer.rs:22` `MAX_TIMED_PASSES = 16` | Một lớp `Blur` `d > 1` thêm 4 pass; cảnh nhiều lớp mờ vượt 16 pass, phần thừa không có timestamp (`gpu_passes_untimed`) | Cảnh đo của 7.2 giữ ≤ 16 pass (đếm ở 7.2); bộ đo từ chối lần đo có `gpu_passes_untimed > 0` (khoá ràng buộc chéo của 7.3). Nâng trần: nợ N-9 |
| C-B10 | ADR 0019 X18 (`0019:723`): "lớp hạ một bậc tốn `F/4`" | Nếu `F` chỉ là byte `EffectTransient` thì `F/4` đúng khi `d_σ > 1` (hai target cỡ `T/d`) nhưng sai khi `d_σ = 1` (`X` cỡ `T` thành hai target cỡ `T/2`: `F/2`). `U_k` của kế hoạch (3.8) gồm cả target nội dung `C`, không đổi khi hạ: A.6a chỉ `Blur` 12 px (`d_σ` 2), `T` 256 × 256: `Full` 393.216 B, hạ một bậc 294.912 B (75 %) | X18 ca `Blur` tính kỳ vọng từ mô hình P-B, không dùng `F/4` (ADR cũng ghi "không viết cứng byte") |
| C-B11 | ADR 0019 4.4: trường công khai của `Blur`, `DropShadow`; WP-LAYER 3.14: lớp "không đổi" khi `==` | Trường gán thẳng được NaN; `NaN != NaN` làm lớp "đổi" mỗi khung (damage mãi, cache trượt) | `with_effects` lưu **bản đã kẹp** (σ NaN ⇒ 0, offset không hữu hạn ⇒ 0) và **từ chối** màu có kênh không hữu hạn (C-B22); `effects()` trả bản đã kẹp. Danh sách của lớp riêng tư nên không bị gán lại. Test `with_effects_stores_clamped`, `with_effects_rejects_non_finite_color` |
| C-B12 | ADR 0019 X16 (`0019:721`, cột WP: "WP-GLASS (gộp pass), WP-LAYER"); WP-LAYER Q-L3 | WP-LAYER hoãn `Effect`; phạm vi 2026-12-20 loại Glass; `ColorMatrix`/`Noise` là FX10 của Glass | Q-B14: `ColorMatrix`, `Noise`, X16 thuộc WP-GLASS. `Effect` ở WP này có hai biến thể; thêm biến thể là cộng thêm (`#[non_exhaustive]`) |
| C-B13 | `changes/WP-RT1.md:835-836` Q-3, `gpu/context.rs:85`, `gpu/frame_timer.rs:58` | Thời gian GPU theo nhóm pass "nội bộ tới WP-BLUR": WP này phải quyết | Q-B6: giữ nội bộ; đo chi phí blur bằng hiệu hai cảnh ABBA (7.3) |
| C-B14 | `ENGINE-FX-PLAN.md:141`: "upsample song tuyến trong `Composite`" | Gộp phóng lại vào pass ghép chỉ được cho bước **cuối**, và pass ghép của WP-LAYER là blit trong pass của cha (không có pass `Composite`) | V1: bước `Blur` `d > 1` có pass `Up` riêng ghi về full-res (P-B). Gộp bước cuối vào ghép: nợ N-5 (đỡ một pass và một lần ghi full-res) |
| C-B15 | ADR 0019 QĐ-3 bước 2 (`0019:125`): `M` nhân "khi `C` được đọc lần đầu (pass bộ lọc đầu tiên, hoặc pass ghép nếu không có bộ lọc)" | Khi mọi bộ lọc bị lùi (thang H-B), không pass bộ lọc nào chạy: lớp có hình phải nhân `M` ở pass ghép, không ghép blit trần | Quy tắc ở 3.5 ("Ghép") và 3.9; test `fallback_all_effects_shape_masks_in_composite`; đột biến PB-13 |
| C-B16 | ADR 0019 QĐ-6 (`0019:196`) "dịch `offset`" | `offset` lẻ pixel (không làm tròn, QĐ-1) dịch một ảnh rời rạc: ADR không nói cách lấy mẫu | Lấy mẫu song tuyến tâm pixel tại `p − offset` (3.7 `Merge`). Lề của ADR (`⌈r ∓ dx⌉⁺`) phủ đúng vết đó ở mọi bậc (A.1 (3): 9.768 tổ hợp, 0 vi phạm). **ĐỀ NGHỊ, chưa quyết (chờ quyết cùng `bl6`, 11.8), chỉ cho `d = 1`:** `0 < σ_px < 0,25`: vẫn song tuyến nhưng phần lẻ `r` mỗi trục thay bằng `m'`; `σ_px ≥ 0,25`: phần lẻ nằm trong nhân Gauss lấy mẫu tại `j − r`, `Merge` chỉ dịch phần nguyên. σ = 0, `d > 1` và offset nguyên: không đổi |
| C-B17 | ADR 0019 QĐ-1, 4.2 (bỏ bóng khi alpha màu 0); QĐ-6 không nói cho `DropShadow` | `DropShadow` màu alpha 0 không đổi ảnh nhưng vẫn có lề nếu tính | Q-B8: "chuỗi hiệu dụng" bỏ `Blur` có `σ_px < SIGMA_IDENTITY_PX` (ADR có sẵn) **và** `DropShadow` alpha `<= 0` (cùng quy tắc 1 của `BoxShadow` như mã cài: `alpha <= 0`, `gpu/shadow.rs:204`; NaN không tới được đây, C-B22), cả ảnh, biên, bộ đếm; chuỗi hiệu dụng rỗng thì lớp theo D-L nguyên văn (làm phẳng được) |
| C-B18 | `graphics/effect.rs:17-26` `SIGMA_IDENTITY_PX = 0,25` "WP-BLUR có thể đổi", ADR "chốt ở WP-BLUR bằng golden" | Bước nhảy của `Blur` ở ngưỡng (tính, A.4 (1) và tính tay): nhân `K = ⌈4 × 0,25⌉ = 1`, trọng số cạnh `3,3524e-4`, đổi pixel mép tối đa 1 mã (trắng trên đen: 0 → 1; đen trên trắng: 0 → 1) | Giữ 0,25 px. `bl5` kiểm trên GPU (`blur_identity_threshold_jump`) |
| C-B19 | WP-LAYER `L-b0`..`L-b13`: lúc viết bản đầu chưa có mã; khi cập nhật bản đó chỉ `L-b2` có mã (`display_list/layer.rs`, `Error::InvalidEffect`; PR #183, #185); nay `L-b1`..`L-b3` đã merge (`changes/WP-LAYER.md`) | Mọi tên hàm, móc và test của WP-LAYER trích ở đây (trừ phần của `L-b2`) là **kế hoạch**; WP-LAYER đổi khi cài thì kế hoạch này phải đối chiếu lại | Rủi ro R-B1; mỗi bước `bl*` bắt đầu bằng đối chiếu tên với mã đã merge (5.1) |
| C-B20 | `ENGINE-FX-PLAN.md:141` ước lượng 3 (2,5–5) V | Kế hoạch có 15 bước (`bl0`–`bl14`): 2 S, 10 M, 3 L (mục 5), và bám nhịp WP-LAYER | Q-B12 (PM quyết 2026-12-20 theo khuyến nghị): PM xem lại sau `bl0` |
| C-B21 | ADR 0015 hàng "Buffer vẽ của khung" (`0015:137`: đếm bằng `Demand::instance`); ADR 0019 không nói buffer tham số của pass hiệu ứng | Mỗi pass hiệu ứng cần một ô uniform 624 B, stride 768 B ở `Limits::default()` (3.7). Bản đầu kế hoạch đặt ô cách đúng `min_uniform_buffer_offset_alignment` (256 B): ô chồng nhau (Codex blurplan r1). Số pass của khung không có trần: bỏ byte uniform khỏi ngân sách thì khung nhiều lớp nhỏ vượt ngân sách (A.7 (7)) | Bố trí U-B (3.7): stride = `roundUp(alignment, SIZE)`, khối theo `max_buffer_size` như buffer instance; byte uniform vào `kiểm` qua `Demand::instance` (3.6); test `uniform_slots_do_not_overlap` và ba test GPU ở `bl5`, `effect_ladder_counts_uniform_bytes` ở `bl4`; đột biến PB-27, PB-28 |
| C-B22 | ADR 0019 QĐ-9 bảng 1 (`0019:260`: số không hữu hạn trong tham số ⇒ kẹp, không lỗi; danh sách σ, offset, spread, opacity, amount, ior, "…", không nêu màu); 4.2 (`BoxShadow` giữ màu); `Color` derive `PartialEq`, trường `f32` công khai (`geometry.rs:59-71`) | Màu không có giá trị trung tính để kẹp. `DropShadow` giữ màu NaN thì `==` của lớp sai với chính bản sao (NaN ở **bất kỳ** kênh, kể cả alpha mà bản trước coi là bước đồng nhất): lớp "đổi" mỗi khung, DM1 thành DM2 (Codex blurplan r2). `±∞` không làm hỏng `==` nhưng cho NaN trong shader (nhân premultiplied, `(1 − a)`). Tiền lệ trong mã: `StopTable::new` từ chối màu stop không hữu hạn (`graphics/gradient.rs:103`, `InvalidGradient`); WP-LAYER từ chối rect hình không hữu hạn (`InvalidEffect`, ADR `0019:266`); cả hai ở hàm dựng trả `Result` | Q-B15 (chủ dự án 2026-12-20: duyệt (a)): `with_effects` (trả `Result`, cửa duy nhất vào danh sách riêng tư) trả `InvalidEffect` khi một `DropShadow` có kênh màu NaN hoặc `±∞`; `DropShadow::new`/`css` (trả `Self`) giữ màu như `BoxShadow`. σ, offset vẫn kẹp (ADR). Kênh hữu hạn giữ nguyên bit; alpha `<= 0` (gồm `−0,0`, âm) ⇒ bước đồng nhất như `plan_shadow` (`gpu/shadow.rs:204`). Bất biến I-B14; test 3.1; đột biến PB-29, PB-30. Quyết định khác chữ ADR QĐ-9 bảng 1 ("kẹp, không lỗi"): ADR cập nhật ở PR riêng `docs/adr-blur-decisions` (sửa 11); `bl3` không merge trước PR đó (5.1) |

## 2. Hiện trạng thật của mã (`da2aff4`)

### 2.1 Bảng hiện trạng (suy ra từ mã)

| Hạng mục | Có gì | Thiếu gì cho WP-BLUR |
|---|---|---|
| Tham số hiệu ứng | `graphics/effect.rs`: `MAX_EFFECT_SIGMA_DP = 64` (`:15`), `SIGMA_IDENTITY_PX = 0,25` (`:26`, `pub(crate)`), `BoxShadow` | `Effect`, `Blur`, `DropShadow`, `MAX_EFFECTS_PER_LAYER`, `MAX_BLUR_SIGMA_PX`, `EffectKind` (thẻ) |
| Biên | `gpu/shadow.rs`: `reach_px` = `⌈3σ⌉` (`:292`), `EffectBounds` (`:303`), `effect_chain_bounds(rect, scale, outer)` (`:325`), chỉ cho bóng của rect | Hàm chung cho chuỗi `Effect` (3.4); bóng rect giữ `⌈3σ⌉` (ADR 0019 QĐ-12, `0019:341`) |
| Kế hoạch khung | `gpu/plan.rs`: `PassWork { Draw, Copy }` (`:56`, comment "WP sau thêm `Downsample`, `Blur`, `Composite` (C-8)"), `PassGroup { Scene, Viewport }`, `COUNT = 2` (`:65-72`), `Lifetimes::span` (`:224`, người nhận WP-BLUR), K1–K13, K12 `SlotShared` (`:198-204`) | Việc pass hiệu ứng (`EffectPass`), `PassGroup::Effect`; WP-LAYER thêm `PassGroup::Layer` ở `L-b3` |
| Pool target | `gpu/targets/book.rs:184` `TargetKind` (viewport, `R`, attachment MSAA); định dạng mọi target = định dạng đích (`gpu/targets.rs:32` `output_format`) | `TargetKind::EffectTransient` (WP-RT1 3.2 đã "chừa chỗ"); `TargetKind::Layer` của `L-b3` |
| Timestamp | `gpu/frame_timer.rs`: `MAX_TIMED_PASSES = 16` (`:22`), `GroupTimes` nội bộ "chưa công khai tới WP-BLUR" (`:58`); `gpu/context.rs:85` `gpu_groups` | Nhóm `Effect`; quyết định công khai (Q-B6) |
| Bộ đếm | `profile.rs`: `passes` (`:252`), `effects_skipped` (`:266`), `effects_degraded` (`:270`), `shadows` (`:274`), `targets_created` (`:346`), `transient_peak_bytes` (`:351`); `resource/mod.rs`: `effects_skipped` (`:143`), `effects_degraded` (`:149`) | `FrameStats::effect_passes`; bộ đếm lớp và `effect_budget_*` của WP-LAYER (`L-b4`, `L-b10`) |
| Giới hạn device, buffer theo khung | Mọi device xin `wgpu::Limits::default()` (`offscreen.rs:54-72`, `gpu/surface.rs:426`; ghi ở `gpu/limits_probe.rs:5`), không có uniform buffer nào (chỉ instance và storage); buffer instance chia khối theo `max_buffer_size` (`gpu/batch.rs:96`), đếm bằng `Demand::instance` (`resource/mod.rs:279-293`, `gpu/draw.rs:1719`) | Bố trí uniform `EffectParams`, stride, khối, binding dynamic offset (3.7) |
| Tham chiếu CPU | `graphics/shadow_ref.rs`: chập Gaussian 2D số (lưới mịn, nhân cắt `4σ`, `KERNEL_CUT_SIGMAS = 4`, `:82`), so ảnh `DEFAULT_GPU_TOLERANCE = 3` (`:105`); `graphics/golden_cpu.rs` | Tham chiếu blur trên **ảnh rời rạc** (CPU-REF-BLUR của kế hoạch FX), mô hình khoảng của chuỗi pass, mô hình kế hoạch P-B/H-B (`bl1`) |
| Display list | `display_list.rs:15` "CHƯA hỗ trợ: … blur, độ trong suốt cho cả nhóm" | `Primitive::Layer` và mọi thứ của WP-LAYER (`L-b2`..`L-b8`) |

**Từ WP-LAYER (kế hoạch; mới có mã tới `L-b2`, C-B19), WP này dùng:** `LayerPrimitive` và chỗ dự trữ
`effects` (`L-b2`), cây target hậu tố, `TargetKind::Layer`, `PassGroup::Layer`, lượt biên `content_bounds`, hàm
`decide` của D-L (`L-b3`), vẽ lớp và gốc toạ độ, ghép blit `(1, 1, 1, o)` (`L-b4`), mặt nạ SDF `gpu/layer.wgsl`
(`L-b5`), lồng/viewport/MSAA theo pass (`L-b6`), thang `kiểm` 3.8 và lùi `alpha_scale` (`L-b7`), damage khối nguyên,
`drop_mark`, R-D (`L-b8`), QĐ-15 tối thiểu, móc tiêm OOM, `effects_deficient` (`L-b9`), `B_eff` (`L-b10`), bộ ngẫu nhiên
GPU (`L-b11`), kit đột biến (`L-b12`), bộ đo (`L-b13`), và oracle `graphics/layer_ref.rs` với `EPS_Q` (`L-b1`). Bảng phụ
thuộc ở 5.1.

### 2.2 Tham chiếu và golden hiện có (đếm từ tệp)

- `tests/golden/cpu/`: 21 tệp, 84.000 B; trần của test < 100 KiB (`graphics/golden_cpu.rs:832`, theo WP-LAYER 2.2), còn
  18.400 B **trước** WP-LAYER. WP-LAYER 6.2 thêm năm ảnh (ước dưới 2 KiB mỗi ảnh, chưa kiểm). Ảnh blur là dải chuyển màu
  mịn, PNG nén kém hơn màu phẳng: không đủ chỗ cho một bộ golden PNG (Q-B5).
- Không có tham chiếu blur trên ảnh rời rạc, không có mô hình khoảng cho chuỗi pass: cần mới (`bl1`).

### 2.3 Số chưa có (chưa đo: cần home1)

| Số | Bước | Ghi chú |
|---|---|---|
| `ε_q` kênh alpha khi ghi target `*Srgb` | `L-b0` (WP-LAYER đo); `bl0` chỉ đọc lại | Mọi bề rộng khoảng ở A.4 dùng `ε_q = 0,4` của kênh màu (WP-PATH A.12) cho cả alpha |
| sha256 ảnh và bộ đếm có sẵn của `rt1_ab` (82 ca) và cảnh lớp của WP-LAYER, trên `main` có WP-LAYER | `bl0` | Gốc cho I-B1 (6.3) |
| `size_of::<Primitive>()`, `size_of::<LayerPrimitive>()` trước và sau khi `effects` có kiểu thật | `bl0`, `bl3` | Tăng thì nêu trong PR `bl3` |
| `adapter.limits()` và `device.limits()` trên llvmpipe home1 và adapter CI windows | `bl0` | Giới hạn **hiệu lực** là `Limits::default()` (suy ra từ mã, 2.1): alignment 256, `max_texture_dimension_2d` 8.192, `max_uniform_buffer_binding_size` 65.536, `max_buffer_size` 256 MiB; bố trí 3.7 tính với các số đó (A.7). `bl0` chỉ khẳng định `device.limits()` bằng chúng; số của adapter chỉ ghi lại |
| Thời gian chạy của tham chiếu CPU `blur_ref` (bản debug) trên cảnh lớn nhất của `bl5` | `bl1` | Như `MAX_CONVOLUTION_WORK` của `shadow_ref`: đặt trần công việc theo số đo |
| `render`, `encode_ns` của S-FS-thẳng (7.2) | `bl0` | Baseline và biến thiên, để đặt số vòng ABBA |
| Chi phí CPU của `effect_chain_bounds` + thang H-B + dựng pass mỗi lớp | `bl5` (hàm thuần và trong khung; `bl2` không đo, 11.1 ghi chú 7) | N-B4 |

## 3. Thiết kế

### 3.1 API công khai (chỉ mục ADR 0019 đã duyệt)

**Phác thảo chữ ký, không biên dịch nguyên văn** (thân hàm lược thành `;`, thiếu `///` và `use`):

```rust
// graphics/effect.rs
pub const MAX_EFFECTS_PER_LAYER: usize = 4;          // bộ lọc nội dung; đề xuất, Q17
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Effect { Blur(Blur), DropShadow(DropShadow) }   // V1: hai biến thể (Q-B1, Q-B14)
impl From<Blur> for Effect;
impl From<DropShadow> for Effect;
#[derive(Debug, Clone, Copy, PartialEq)] #[non_exhaustive]
pub struct Blur { pub sigma: f32 }
impl Blur { pub fn new(sigma: f32) -> Self; pub fn css(radius: f32) -> Self; }          // css: σ = r
#[derive(Debug, Clone, Copy, PartialEq)] #[non_exhaustive]
pub struct DropShadow { pub offset: Point, pub sigma: f32, pub color: Color }
impl DropShadow {
    pub fn new(offset: Point, sigma: f32, color: Color) -> Self;
    pub fn css(offset_x: f32, offset_y: f32, blur: f32, color: Color) -> Self;          // σ = blur / 2
}
// display_list.rs
impl LayerPrimitive {
    pub fn with_effects(self, effects: impl IntoIterator<Item = Effect>) -> Result<Self, Error>;  // thay danh sách
    pub fn effects(&self) -> &[Effect];
}
// profile.rs FrameStats: effect_passes: u32     (ADR 0015 QĐ-12; kiểu theo tiền lệ `shadows: u32`)
```

- **Kẹp (X1, cùng quy tắc `BoxShadow::effective`, `graphics/effect.rs`):** σ NaN hoặc âm ⇒ 0; σ > `MAX_EFFECT_SIGMA_DP`
  hoặc `+∞` ⇒ 64; `offset` không hữu hạn ⇒ 0 từng thành phần; màu: hàm dựng giữ nguyên (như `BoxShadow`, vì `new`
  trả `Self`). Hàm dựng kẹp; `with_effects` kẹp **lại** từng phần tử và lưu bản đã kẹp (C-B11), nên `effects()` trả giá
  trị đã kẹp. Lúc vẽ không cần kẹp lại theo dp (danh sách riêng tư), chỉ nhân `scale` rồi kẹp σ vào
  `MAX_BLUR_SIGMA_PX` (3.3) và từng thành phần `offset` vào `±2^14` px (`PARAM_CLAMP_PX` của `gpu/shadow.rs`, như
  `plan_shadow`): `offset` hữu hạn lớn nhân `scale` có thể tràn thành `±∞` (vd. `3e38 × 3`); sau kẹp, lề lớn làm `T`
  vượt `max_texture_dimension_2d` ⇒ `TooLarge` ⇒ lùi cả lớp (3.4), tất định.
- **Màu không hữu hạn (C-B22, Q-B15, chủ dự án 2026-12-20; ADR 0019 QĐ-9 bảng 1 sửa ở PR riêng):** `with_effects`
  trả `Error::InvalidEffect` nếu một `DropShadow` có kênh `r`, `g`, `b` hoặc `a` là NaN hoặc `±∞` (cùng vị từ
  `is_finite` với `StopTable::new`, `graphics/gradient.rs:103`). Kênh hữu hạn giữ nguyên bit, kể cả ngoài `[0, 1]` và
  `−0,0` (như `BoxShadow`, `linear_rgba` không kẹp); alpha `<= 0` ⇒ bước đồng nhất (3.4). Lý do từ chối thay kẹp: màu
  không có giá trị trung tính (NaN ⇒ 0 ở kênh màu đổi màu bóng một cách tuỳ tiện), và chỉ cấm giá trị không hữu hạn ở
  cửa vào mới giữ được I-B14 (`==` ổn định, damage không tính lại mỗi khung).
- **Bất biến `==` (I-B14):** sau `with_effects`, mọi `f32` trong `effects()` hữu hạn (σ, offset kẹp; màu đã kiểm), nên
  `effects()` của hai lớp dựng từ cùng tham số hiệu ứng thô bằng nhau và `l == l.clone()` với mọi lớp dựng được. Bất biến
  chỉ nói về tham số hiệu ứng: cả lớp bằng nhau (DM1 đứng) khi thêm cùng `Arc` nội dung (hai `Arc` khác nhau thì so giá
  trị nội dung, mà nội dung chứa NaN không bằng chính nó; ngoài phạm vi, I-B14). `−0,0` và `0,0` bằng
  nhau theo `==`, cho cùng ảnh (σ `−0,0` đi nhánh `σ_px < 0,25` như `0,0`; offset `−0,0` dịch 0; alpha `−0,0` ⇒
  đồng nhất), nên không cần chuẩn hoá dấu. `Effect` không derive `Hash`/`Eq`; khoá cache trọng số dùng bit của `σ'`
  (3.7), mà `σ' ≥ 0,25/8 > 0` hữu hạn, nên không gặp NaN hay `±0`.
- **Lỗi (`Error::InvalidEffect`, có từ `L-b2`):** hơn `MAX_EFFECTS_PER_LAYER` phần tử ⇒ lỗi, lớp không đổi (X2 ca "5 bộ
  lọc nội dung"); màu `DropShadow` có kênh không hữu hạn ⇒ lỗi (gạch trên). Bốn ca `Backdrop`/`Refraction` của X2
  không dựng được từ API V1; chúng chạy trên hàm kiểm thẻ nội bộ (Q-B1):

  ```rust
  // graphics/effect.rs, pub(crate)
  pub(crate) enum EffectKind { Blur, DropShadow, Backdrop, ColorMatrix, Noise, Refraction }
  pub(crate) fn check_chain(kinds: &[EffectKind], has_shape: bool) -> Result<(), &'static str>;
  ```

  `with_effects` gọi `check_chain` với thẻ của danh sách; mọi luật của bảng QĐ-9 hàng đầu (`0019:263`) nằm trong
  `check_chain`, kể cả luật chưa dựng được. WP-BACKDROP/WP-REFRACT chỉ thêm biến thể và hàm `kind()`, không viết lại luật;
  biến thể chưa công khai nằm trong danh sách nội bộ `EffectEntry`, không trong `Effect`, tới bước công khai của chúng
  (`changes/WP-BACKDROP.md` 3.1; câu này là tham chiếu chéo do kế hoạch WP-BACKDROP thêm ở glassplan-fix6, review Codex
  r6, không đổi thiết kế của WP-BLUR).
- **Phần tử đếm:** "bộ lọc nội dung" = `Blur`, `DropShadow`, `ColorMatrix`, `Noise` (ADR `0019:204`); `Backdrop`,
  `Refraction` không tính vào trần 4 (bố trí `MAX_EFFECTS_PER_LAYER + 2` của `0019:478`). Kiểu lưu: mảng cố định
  `[Option<Effect>; MAX_EFFECTS_PER_LAYER + 2]` hoặc `Vec` (không thêm phụ thuộc); chọn ở `bl3` theo
  `size_of::<Primitive>()` đo ở `bl0`.
- **Thứ tự công khai:** `Effect`, `Blur`, `DropShadow`, `with_effects`, `effects()`, `MAX_EFFECTS_PER_LAYER`,
  `effect_passes` là `pub(crate)` tới `bl9`; công khai **một đợt** ở `bl9` cùng `SDK.md`, `RELEASE_NOTES.md`, CODEMAP, khi
  mọi tổ hợp dựng được bằng API đó đã vẽ được và có test lùi (bài học G-3, WP-LAYER 3.1): `Blur` và `DropShadow` mọi bậc
  `d`, mọi phương án lùi của QĐ-8 hai hàng đó, lớp lồng, viewport, MSAA theo pass, damage và `R`. Công khai trước `bl9`
  là công khai tổ hợp chưa có damage (đường C chép `R` cũ). Nếu WP-LAYER chưa công khai lớp (`L-b8`) thì `bl9` chờ.
- `css` (X3): `Blur::css(r)` có σ = r; `DropShadow::css(.., blur, ..)` có σ = blur/2 (`0019:93`). Rustdoc ghi hai quy
  ước khác nhau, có ví dụ chạy được (doctest CPU, không GPU).

### 3.2 Phạm vi V1 và những gì KHÔNG làm

Làm: `Effect` với hai biến thể; `with_effects`, `effects()`, kiểm X2 mức thẻ; `Blur` và `DropShadow` trên lớp (mọi bậc
`d ∈ {1, 2, 4, 8}`, σ tới `MAX_BLUR_SIGMA_PX`); biên cộng dồn `effect_chain_bounds` chung với bóng của hình; target
`EffectTransient`; thang hạ H-B và phương án lùi của hai hàng QĐ-8; `B_eff` nhận byte hiệu ứng, chốt `α`; QĐ-15 cho phần
tử hạ/lùi do hiệu ứng; damage; bộ đếm `effect_passes`; tham chiếu CPU blur và mô hình khoảng; bộ đo.

KHÔNG làm ở V1:
- `Backdrop`, Glass, `Refraction`, `ColorMatrix`, `Noise`, X16 (phạm vi 2026-12-20; Q-B14).
- Giữ kết quả hiệu ứng qua khung (`effects_cached`, `CacheHint::Retain`): WP-FXCACHE. "Cache" ở WP này chỉ gồm (a) bộ
  nhớ đệm trọng số nhân theo `(σ', K)` trong một khung, (b) pipeline dựng một lần mỗi device, (c) tham số hiệu ứng
  đã kẹp nằm trong `==` của lớp (khoá damage, và là phần khoá mà WP-FXCACHE sẽ dùng). Q-B13.
- Mẹo lấy mẫu song tuyến để giảm nửa số lần đọc (Q-B4; nợ N-1). Target một kênh cho alpha (N-3). Dùng chung target
  giữa các lớp (N-4). Gộp `Up` vào ghép (N-5). Trần bậc hạ theo σ (N-6). `Rgba16Float` (Q10; chỉ khi ĐO-B3 cho bằng
  chứng). Compute shader (cấm, ADR 0015 QĐ-10).
- Số ms trên RTX (nợ #116). Web chạy trên trình duyệt (E-W1b); V1 chỉ giữ biên dịch `wasm32`.

### 3.3 Hằng và hàm thuần (nguồn duy nhất)

Module thuần dữ liệu mới `gpu/blur_plan.rs` (không wgpu, `pub(crate)`). Mọi số dưới là tính (A.1, A.2).

| Ký hiệu | Giá trị | Ghi chú |
|---|---|---|
| `σ_px` | `min(σ_dp × scale, MAX_BLUR_SIGMA_PX)`, `MAX_BLUR_SIGMA_PX = 256` | `σ_dp` đã kẹp ở 3.1. `51,2f32 × 5 = 256,0` đúng (tính, X13) |
| bước đồng nhất | `σ_px < SIGMA_IDENTITY_PX = 0,25` | `Blur` ⇒ bỏ (C-B18); `DropShadow` ⇒ bóng **sắc** (chỉ dịch), không bỏ |
| `d_σ` | `d` nhỏ nhất trong `{1, 2, 4, 8}` có `σ_px / d ≤ 8`; không có ⇒ 8 | ADR QĐ-8 (`0019:247-248`) |
| bậc `k` | `d(k) = min(8, d_σ × 2^k)`, `k = 0..3`; `k = 0` là `Full` | `effects_degraded` += số bậc thật đã hạ, `log2(d(k)/d_σ)` |
| `σ'` | `σ_px / d` | σ ở độ phân giải hạ, tới 32 px ở `d = 8` |
| `K` | `⌈4 σ'⌉` (`KERNEL_CUT_SIGMAS = 4`, như `graphics/shadow_ref.rs:82`) | Q-B2. Trọng số `w_j = exp(−j²/(2σ'²))`, `−K ≤ j ≤ K`, chuẩn hoá tổng 1 bằng `f64`, đổi `f32`. `K ≤ 128` ⇒ ≤ 129 trọng số một phía |
| tầm ở bậc `d` | `d = 1`: `K`; `d > 1`: `d·K + 3d/2 − 1` | Down hộp `d×d`, nhân, Up song tuyến (A.1 (1): khớp vét cạn `K = 0..12`) |
| `reach(σ_px)` | `8·⌈σ_px/2⌉ + 11` (tầm ở `d = 8`, `K₈ = ⌈σ_px/2⌉`) | ≥ tầm mọi bậc và ≥ `⌈3σ_px⌉` trên lưới 1/16 px, 0,25–256 px (A.1 (2)). 19 px cho mọi `σ_px ≤ 2` (C-B6) |
| lề `Blur` | `(r, r, r, r)`, `r = reach` | ADR QĐ-12 |
| lề `DropShadow` | `(⌈r − dx⌉⁺, ⌈r − dy⌉⁺, ⌈r + dx⌉⁺, ⌈r + dy⌉⁺)`; bóng sắc: `r = 0` | ADR QĐ-12; phủ vết thật ở mọi bậc kể cả song tuyến lẻ pixel (A.1 (3)) |
| lưới | bội 8 px tính từ **gốc neo** `a` của lớp | Q-B10; `T/d` nguyên ở mọi bậc |

Bảng `reach` (A.1 (2)): σ_px 0,25/0,5/1/2 ⇒ 19; 4 ⇒ 27; 8 ⇒ 43; 10 ⇒ 51; 12 ⇒ 59; 16 ⇒ 75; 24 ⇒ 107; 32 ⇒ 139; 48 ⇒
203; 64 ⇒ 267; 128 ⇒ 523; 256 ⇒ 1.035. Ví dụ X14 (a) với `reach` thật: `insets` = `(94, 90, 94, 98)` (ADR ghi
`(54, 50, 54, 58)` với `reach = 3σ`, chỉ minh hoạ; A.1 (4)).

**Gốc neo `a` (Q-B10).** Góc trên-trái của hình lớp nếu có hình, ngược lại của biên nội dung **chưa cắt** theo clip tổ
tiên (`E_p ∪ E_t` của lượt biên WP-LAYER 3.6 trước khi giao `SKD`), làm tròn xuống pixel nguyên; như gốc neo của `Noise`
(`0019:202`). Lưới hạ mẫu là `a + 8ℤ²`. Hệ quả: dịch lớp nguyên pixel ⇒ ảnh dịch đúng từng byte (test
`blur_translation_invariant_integer`); clip tổ tiên đổi (cuộn dưới mép clip) không đổi lưới. Neo theo toạ độ khung thì
ảnh `d > 1` đổi theo vị trí khi cuộn từng pixel (pha hạ mẫu so với nội dung đổi); độ lớn của thay đổi đó chưa tính (8.3).

### 3.4 Chuỗi hiệu dụng, biên, target `T`

**Chuỗi hiệu dụng** `E*` (Q-B8): danh sách `effects()` bỏ `Blur` có `σ_px < 0,25` và `DropShadow` có alpha màu `<= 0`
(gồm `−0,0` và âm, như `plan_shadow`; NaN bị `with_effects` từ chối, C-B22). Bước bị bỏ không có ảnh, lề, pass hay
bộ đếm (QĐ-1: phép đồng nhất không đếm). `n = |E*|`. `E* = ∅` ⇒ lớp theo D-L của WP-LAYER **nguyên văn**, kể cả
làm phẳng (`F` của D-L định nghĩa "không hiệu ứng" là `E* = ∅`; sửa một dòng của `gpu/layer_decide.rs` ở `bl4`).

**Biên (một hàm, ADR QĐ-12).** `effect_chain_bounds(base, chain, scale)` (`base: Option<PixelBox>`; phác thảo ADR có
thêm tham số `shape`, để lại cho WP-BACKDROP, lý do ở 11.1 ghi chú 1) chuyển từ `gpu/shadow.rs:325` sang
`gpu/effect_bounds.rs`, nhận `EffectStep { Blur, DropShadow, BoxShadowOuter, BoxShadowInner }`. Bóng của `RectPrimitive`
giữ `⌈3σ_px⌉` (`0019:341`, bóng giải tích); `Blur`/`DropShadow` dùng `reach` ở 3.3. Lề cộng dồn bằng **tổng** (tính tuần
tự, test so tổng). Bóng của hình đi qua hàm mới phải cho **cùng** quad như hôm nay (I-B1, test A/B `bl2`).

**Tổ hợp bước được hỗ trợ** (`is_supported_chain`, codex blurbl2 r1): các bước bóng của hình (`BoxShadowOuter`,
`BoxShadowInner`) đứng **đầu** chuỗi, mỗi loại tối đa một lần (thứ tự giữa hai loại tuỳ ý), sau đó chỉ bộ lọc (`Blur`,
`DropShadow`) theo thứ tự bất kỳ. `BoxShadowOuter` mang hình bóng `T` **tuyệt đối** (do `plan_shadow` tính từ hình, 11.1
ghi chú 2), không tính lại từ vùng `Rᵢ₋₁`, nên chỉ đúng khi vùng trước nó là hình; `EffectBounds::outer` là quad của bóng
ngoài duy nhất và **không** nở theo bộ lọc đứng sau (bộ lọc nở `paint`). Chuỗi ngoài tổ hợp là lỗi lập trình:
`debug_assert!` trong `effect_chain_bounds` (test `effect_chain_rejects_shape_step_after_filter`); bản release không kiểm.
Test chuỗi trộn: `effect_chain_mixes_shape_shadow_and_filters` (kỳ vọng tính tay), `effect_chain_supported_combinations`.

**Ký hiệu** (mở rộng 3.4 của WP-LAYER): `ins` = tổng lề của `E*`; `swap(l, t, r, b) = (r, b, l, t)` (lề "đối xứng" của
`0019:346`); `KD = K ∩ D`.

- `SKD_fx = S ∩ (KD ⊕ swap(ins))` thay `SKD` (vùng nội dung có thể góp vào pixel thấy; `S` vì `M` nhân trước bộ lọc).
- `V`, `V_p`, `V_t`, `V'` của D-L tính với `SKD_fx` thay `SKD`.
- **Target** `T = align8_a((V ⊕ ins) ∩ (KD ⊕ swap(ins)))`; ở dòng dựng lại dùng `V'`. `align8_a` nới ra lưới `a + 8ℤ²`.
  `T` **không** phụ thuộc bậc `k` hay tập bước còn chạy (lấy `reach` ở `d = 8`), nên damage, `kiểm` lần đầu và bản ghi lớp
  ổn định khi hạ (ADR `0019:341`).
- `T` không nằm trong `KD` (bóng tràn ra ngoài clip được tính rồi bị scissor cắt khi ghép). Vùng ghi khi ghép:
  `Out(L) = T ∩ KD`. Bất biến I-L5 của WP-LAYER (`Out(L) ⊆ S ∩ K ∩ D`) đổi thành `Out(L) ⊆ ((V ⊕ ins) ⊕ 7) ∩ KD`
  cho lớp có `E* ≠ ∅` (I-B4; căn lưới thêm tối đa 7 px mỗi cạnh); pixel **đổi thật** nằm trong `(V ⊕ ins) ∩ KD` (I-B3:
  ngoài `V ⊕ ins` mọi giá trị là 0, ghép premultiplied không đổi pixel).
- **Lớp cha thấy lớp con nở:** lượt biên `content_bounds` (WP-LAYER 3.6) trả biên của một `Layer` con có `E* ≠ ∅` là
  biên của con nới `ins` (dùng chung `effect_chain_bounds`, X14 (e)); không thì bóng của lớp con bị target của cha cắt.

**Vì sao đọc ngoài `T` trả 0 là đúng (chứng minh, dùng ở C-B5).** Xét một bước `Blur` ở bậc `d` với tầm `ρ ≤ reach`.
Pixel thấy `p ∈ KD` chỉ phụ thuộc giá trị trung gian tại các điểm trong `p ⊕ ρ`, và các giá trị đó chỉ phụ thuộc `src`
(3.5: `M·C` ở bước đầu) trong `p ⊕ ρ` (tầm hợp của các pass, A.1 (1)). Một điểm `q` của vết đó nằm ngoài `T` thì hoặc
(i) `q ∉ V ⊕ ins`: mọi điểm cách `q` không quá `ρ ≤ ins` nằm ngoài `V`, nên `src` (ngoài `S` vì `M = 0`, dù `C` có
nội dung ngoài hình; ngoài nội dung vì `C = 0`) và mọi giá trị trung gian tại `q` bằng 0, đọc 0 là đúng; hoặc (ii)
`q ∉ KD ⊕ swap(ins)`: trái với `q ∈ p ⊕ ρ ⊆ KD ⊕ swap(ins)`. Chuỗi nhiều bước: quy nạp, mỗi bước dùng lề riêng trên vùng
đã nở (cộng dồn). `DropShadow`: như trên với vết `(p − off) ⊕ ρ` và lề `⌈r ∓ dx⌉⁺`, `⌈r ∓ dy⌉⁺` (A.1 (3) kiểm số). Pixel của `T` ngoài
vết của mọi pixel thấy có thể sai, nhưng không bao giờ được ghép ra (scissor `KD`). Test `blur_clip_cut_matches_unclipped`
(I-B5): cùng lớp có và không có clip tổ tiên ⇒ pixel trong clip bằng nhau từng byte.

**Giới hạn cạnh.** `T` lớn hơn đích tới `2·(reach + 7)` mỗi chiều (1080p σ 256 px: 4.000 × 3.160, A.2b). Cạnh vượt
`max_texture_dimension_2d` ⇒ bước `TooLarge` của `kiểm` (WP-LAYER 3.8) ⇒ lùi cả lớp (không góp `drop_mark`, R-D D9).

### 3.5 Bảng pass P-B (nguồn duy nhất)

Mỗi lớp có `E* ≠ ∅` có target nội dung `C` cỡ `T` (`TargetKind::Layer`, WP-LAYER) và target `EffectTransient` theo bảng.
"Ảnh hiện tại" `cur ∈ {C, X}` bắt đầu là `C`; `oth` là target còn lại. Các bước chạy theo thứ tự danh sách. Mọi pass là
một tam giác phủ cả target đích của pass, `Load::Clear` trong suốt, 1 mẫu, nhóm `PassGroup::Effect`.

**Nguồn của bước** `src` (nguồn duy nhất của quy tắc mặt nạ; 3.7, 6.2 (b) và PB-11, PB-12, PB-31 dẫn về đây):
`src(q) = M(q) · cur(q)` ở bước **đầu** (bước 0 của kế hoạch `P(m, k)` đang chạy, khi đó `cur = C`), `src(q) = cur(q)` ở
bước sau. `M(q)` là mặt nạ tại tâm texel `q` (pixel khung `T.min + q + 0,5`, 3.7); không hình ⇒ `M ≡ 1`. `M` nhân vào
**từng texel `q` được đọc**, trước mọi phép trung bình, chập hay nội suy song tuyến; không bao giờ là `M` tại điểm lấy
mẫu nhân sau nội suy. `α(src)(q) = M(q) · a_cur(q)` (premultiplied: nhân `M` vào cả bốn kênh rồi lấy alpha). Mọi ô
"`src`", "`α(src)`" của bảng dưới dùng định nghĩa này; vì vậy nguồn bóng của `DropShadow` đầu là `α(M·cur)`, không bao
giờ là `α(cur)` của nội dung chưa mặt nạ (nội dung ngoài hình nằm trong `C` khi `T ⊋ S`, test
`dropshadow_content_outside_shape_masked`, `bl6`).

| Bước (bậc `d`) | Pass (đọc → ghi) | Ảnh hiện tại sau bước | Target thêm | Số pass |
|---|---|---|---|---|
| `Blur`, `d = 1` | `H`: `src → oth`; `V`: `oth → cur` | `cur` | `X` (cỡ `T`) | 2 |
| `Blur`, `d > 1` | `Down`: `src → L1_d`; `H`: `L1_d → L2_d`; `V`: `L2_d → L1_d`; `Up`: `L1_d → cur` | `cur` | `L1_d`, `L2_d` (cỡ `T/d`) | 4 |
| `DropShadow` sắc | `Merge`: (`src`, `α(src)` dịch) `→ oth` | `oth` (đổi vai) | `X` | 1 |
| `DropShadow`, `d = 1` | `H`: `α(src) → oth`; `V`: `oth → Z`; `Merge`: (`src`, `Z`) `→ oth` | `oth` | `X`, `Z` (cỡ `T`) | 3 |
| `DropShadow`, `d > 1` | `Down`: `α(src) → L1_d`; `H`: `L1_d → L2_d`; `V`: `L2_d → L1_d`; `Merge`: (`src`, `L1_d`) `→ oth` | `oth` | `X`, `L1_d`, `L2_d` | 4 |

- **Ghép:** ảnh hiện tại cuối ghép vào cha bằng blit `(1, 1, 1, o)` của WP-LAYER (3.7 "Không hình"), scissor của cha.
  Lớp có hình **không** dùng `layer.wgsl` khi có ít nhất một bước chạy (mặt nạ đã nhân ở bước đầu, bộ lọc được tràn ra
  ngoài hình, `0019:125`). Mọi bước bị lùi (H-B) ⇒ ghép bằng `layer.wgsl` có mặt nạ (C-B15).
- **Mặt nạ `M` (pass nào nhân):** đúng các pass đọc `cur = C` của bước đầu, tức các ô `src`/`α(src)` của bảng ở bước
  đó: `H` (`Blur` `d = 1`) hoặc `Down` (`Blur` `d > 1`); `H` hoặc `Down` (đọc `α(src)`) **và** `Merge` (đọc `src` cho
  `Cm`) của `DropShadow` mờ; `Merge` của bóng sắc, ở **cả hai** lần đọc (`Cm(p)` tại `p` và bốn texel song tuyến của
  `α(src)` tại `p − off`). Pass `V`, `Up` và `H` sau `Down` đọc target trung gian đã mang mặt nạ, không nhân lại. Hàm
  SDF dùng chung với `gpu/layer.wgsl` (một định nghĩa, `L-b5`).
- **Target dùng chung trong lớp:** `X` một cái cho mọi bước; `Z` một cái; `L1_d`, `L2_d` một cặp cho mỗi `d` khác nhau
  có mặt trong kế hoạch. Byte của lớp:
  `bytes = |T|·4·(1 + [có X] + [có Z]) + Σ_{d ∈ bậc dùng, d>1} 2·|T/d|·4` (mô hình A.6, cũng là kỳ vọng của test).
- **Khoảng sống:** mọi target của lớp sống từ pass nội dung tới pass ghép trong pass của cha (`Lifetimes`), không dùng
  chung giữa lớp (C-B8). `transient_peak_bytes` tính cả `EffectTransient`.
- **`effect_passes`** = tổng cột "Số pass" của các bước đã chạy; `passes` cộng cùng số đó (pass hiệu ứng là pass).
  Pass nội dung và pass của cha không tính vào `effect_passes`.
- **Byte uniform của lớp:** `uniform = (số pass hiệu ứng) · stride` (3.7; 768 B mỗi pass ở `Limits::default()`), là
  buffer vẽ của khung, không phải target: không vào `bytes`, `transient_peak_bytes` hay `U_k`, nhưng vào ngân sách qua
  `Demand::instance` (3.6). Hạ bậc có thể **tăng** byte uniform (`Blur` `d = 1` 2 pass → `d > 1` 4 pass).
- **Ví dụ** (tính, A.2b): lớp phủ cả đích 1080p, `Blur` σ 8 px (`d = 1`, `reach` 43): `T` 2.016 × 1.176 (+14,33 % so
  đích), `C` và `X` 9.483.264 B mỗi cái, đỉnh lớp 18.966.528 B (18,09 MiB), 2 pass hiệu ứng.

`PassWork` thêm `Effect(EffectPass)` (`gpu/plan.rs:56`, comment C-8 cập nhật), `EffectPass { kind: Down | H | V | Up |
Merge, src: TargetId, src2: Option<TargetId>, uniform_slot: u32 }` (`uniform_slot` là chỉ số ô trong khung, đánh liên
tiếp theo thứ tự pass; khối và dynamic offset suy ra theo 3.7). `PassGroup` thêm `Effect` (`COUNT` 3 → 4 sau
`PassGroup::Layer` của `L-b3`). `validate` K1–K13 không đổi luật; thêm ca test: hai
pass đọc/ghi luân phiên cùng cặp target trong một lớp (ping-pong) hợp lệ; pass `Up` ghi `cur` mà không đọc nó.

### 3.6 Quyết định cho lớp có hiệu ứng: bảng D-B và thang hạ H-B

**D-B = D-L với ba thay thế** (không thêm dòng): (1) `SKD` ⇒ `SKD_fx`, (2) cột "Target" ⇒ `T` (cỡ theo 3.4 từ `V` hoặc
`V'`), (3) `pre_ok := kiểm(bytes(T, ∅))` (byte của `C` một mình: lớp chạy được ít nhất ở mức "mọi bước lùi"), `fin_ok`
:= thang H-B dưới trả kế hoạch. Lùi cả lớp (L5, L8, L10) đếm `effects_skipped += 1 + n`. Test CPU
`effect_decision_table_exhaustive` (`bl4`) chạy lại vét cạn của `layer_decision_table_exhaustive` với ba thay thế, khẳng
định đúng một dòng.

**Thang H-B** (hàm thuần `plan_effects(T, E*, kiểm) -> EffectPlan | LayerFallback`, `gpu/blur_plan.rs`):

1. `m = n` (số bước còn chạy, là tiền tố `E*[0..m]`).
2. Với `k = 0, 1, 2, 3`: kế hoạch `P(m, k)` = mỗi bước `i < m` chạy ở bậc `min(8, d_σ(i) · 2^k)` (bóng sắc luôn sắc).
   `kiểm(Demand { gpu: bytes(P(m, k)), instance: uniform(P(m, k)) })` đúng ⇒ trả `P(m, k)`,
   `effects_degraded = Σ_i log2(d_i / d_σ(i))`, `effects_skipped = n − m`.
3. Không `k` nào vừa: `m = 0` ⇒ lùi cả lớp (`skipped = 1 + n`). Ngược lại `m -= 1` (bỏ bước **cuối** danh sách), về 2.

- `kiểm` là hàm của WP-LAYER 3.8 (B_eff, Demand + thả mục rảnh, `R`, …). Mỗi lần gọi chạy đủ thang, nên `R` bị bỏ
  **trước** khi hạ chất lượng (thứ tự ADR 0015 QĐ-4: bậc hạ ở bước 5). Lần gọi thứ hai trở đi không còn gì để thả.
- **Byte uniform trong ngân sách** (C-B21): `uniform(P)` = số pass của `P` × stride (3.5, 3.7) vào `kiểm` qua
  `Demand::instance` (`resource/mod.rs:279-293`; byte instance tính cả CPU lẫn GPU), như buffer instance (ADR 0015
  `0015:137`). `B_eff`, `U_k` và `bytes` vẫn chỉ là byte target. Nếu `kiểm` của `L-b7` chỉ nhận byte target thì `bl4`
  mở rộng nó nhận `Demand` (ghi trong đối chiếu C-B19). Không tính thì một khung nhiều lớp nhỏ vượt ngân sách: 1 GiB
  lớp `DropShadow` sắc `T` 8 × 8 cần 1.610.612.736 B uniform, 1,5 lần ngân sách (A.7 (7)). Tổng `bytes + uniform`
  không đơn điệu theo `k` (A.7 (8): `T` 8 × 8 `Blur` `d = 1` 2.048 B, `d = 2` 3.456 B); thang thử mọi `k` theo thứ tự,
  không giả định đơn điệu, và A.7 (8) chạy lại so khớp hai cài đặt của A.6c với nhu cầu hai phần (20.000 ca).
- `P(m, 0)` với mọi bước `d_σ = 8` bằng `P(m, 1..3)` (cùng byte): "lùi ngay, không bậc hạ" của X13 là hệ quả, không ca riêng.
- Bỏ bước cuối thay vì bước tốn nhất: QĐ-8 (`0019:246`) chỉ nói "theo thứ tự ngược độ tốn" giữa **loại** (Refraction →
  Backdrop → bộ lọc nội dung), không nói trong nhóm bộ lọc nội dung. Bỏ đuôi giữ tiền tố của danh sách (ảnh là tiền tố của
  chuỗi, dễ đoán, dễ test) (Q-B13 phụ (b)).
- **Ca cố định** (`effect_ladder_fixed_budgets`, `bl7`; tính, A.6): `T` 256 × 256, `E*` = [`Blur` 12 px (`d_σ` 2),
  `DropShadow` 4 px (`d_σ` 1)]. Byte theo bậc: `k = 0` 917.504; `k = 1` 688.128; `k = 2` 565.248; `k = 3` 532.480; chỉ
  `Blur`: 393.216 / 294.912 / 270.336 / 270.336; không bước: 262.144. Cột "Byte còn trống" dưới là phần target
  (`Demand::gpu`), ép bằng móc `DENY_EFFECT_BYTES` (3.9), vốn chỉ so ngưỡng với phần đó; phần uniform đi đường thật
  và luôn vừa trong test này: 7 pass (5.376 B) ở `k = 0`, 8 pass (6.144 B) ở `k = 1..3`, chỉ `Blur` 4 pass (3.072 B)
  (A.7 (6)). `effect_ladder_real_budget` dùng ngân sách thật, gồm cả hai phần.

  | Byte còn trống | Kết cục | `effects_degraded` | `effects_skipped` |
  |---|---|---|---|
  | 917.504 | `k = 0`, hai bước | 0 | 0 |
  | 917.503 | `k = 1` (`Blur` `d` 4, bóng `d` 2) | 2 | 0 |
  | 600.000 | `k = 2` | 4 | 0 |
  | 550.000 / 532.480 | `k = 3` (`Blur` kẹt ở 8: 2 bậc; bóng 3 bậc) | 5 | 0 |
  | 532.479 / 500.000 | chỉ `Blur`, `k = 0` | 0 | 1 |
  | 300.000 | chỉ `Blur`, `k = 1` | 1 | 1 |
  | 270.000 / 262.144 | không bước, lớp có target, ghép như lớp không hiệu ứng (có hình: `layer.wgsl`) | 0 | 2 |
  | 262.143 | lùi cả lớp | 0 | 3 |

  Hai cài đặt (thang thủ tục và liệt kê mọi tổ hợp theo thứ tự ưu tiên) khớp trên 20.000 ca ngẫu nhiên (A.6c); test Rust
  `effect_ladder_matches_enumeration` là bản của A.6c.

### 3.7 Shader và dữ liệu mỗi pass

- Tệp mới `gpu/effect.wgsl`, một module, các entry `fs_blur` (hướng trong uniform), `fs_down`, `fs_up`, `fs_merge`; biến
  thể "đọc `α`" của `fs_blur`/`fs_down` (đọc `α(src)` của 3.5, tức `M(q)·a(q)` từng texel khi `flags` bit 0 bật; ghi
  `(0, 0, 0, a)`: kênh alpha của target `*Srgb` lưu tuyến tính, không qua mã sRGB). Một pipeline mỗi (entry, định dạng đích), tạo một lần mỗi device.
- **Đọc** bằng `textureLoad` (texel nguyên, không sampler), có kiểm biên tường minh: toạ độ ngoài `[0, w) × [0, h)` ⇒ 0.
  WGSL không bảo đảm giá trị của `textureLoad` ngoài biên, nên kiểm là bắt buộc (đột biến PB-9).
- **Blur `H`/`V`:** `out(p) = Σ_{|j| ≤ K} w_j · in(p + j·e)`, `in` là ảnh đọc của pass theo bảng P-B (3.5): `src` hoặc
  `α(src)` ở `H` của bước đầu `d = 1` (mặt nạ nhân vào từng texel `p + j·e` trước khi nhân trọng số), target trung gian ở
  mọi pass khác. `w` từ uniform (`array<vec4<f32>, 33>`, 129 trọng số một phía, đối xứng). Nhân chính xác, không mẹo
  song tuyến (Q-B4).
- **Down:** trung bình hộp `d × d` của `src` (hoặc `α(src)`) theo 3.5, tức `M(q)·cur(q)` từng texel `q` của hộp ở bước
  đầu, `cur(q)` ở bước sau; texel `(i, j)` của mức `d` phủ pixel `T.min + d·(i, j) + [0, d)²`.
- **Up:** song tuyến tại `u = (p − T.min + 0,5)/d − 0,5` trong toạ độ mức `d`, texel ngoài mức ⇒ 0. Viết tay bằng 4 lần
  `textureLoad` (không sampler: hành vi lọc của sampler trên texture `*Srgb` và độ chính xác trọng số khác nhau giữa
  adapter).
- **Merge** (`DropShadow`): `out(p) = Cm(p) + (1 − a_Cm(p)) · col · Ã(p − off)`, `Cm(p) = src(p)` (3.5: `M(p)·cur(p)`
  ở bước đầu, `cur(p)` ở bước sau), `col` = màu premultiplied tuyến tính (alpha màu nhân vào), `Ã` là ảnh bóng lấy mẫu
  song tuyến tại `u = (p − off − T.min + 0,5)/d − 0,5`: `Ã(p − off) = Σ_{q ∈ 4 texel quanh u} β_q(u) · S(q)`, `β_q` là
  trọng số song tuyến, `S` là `Z` (`d = 1`) hoặc `L1_d` (`d > 1`) của bóng mờ, và `S(q) = α(src)(q)` (`M(q)·a_cur(q)` ở
  bước đầu) với bóng sắc (`d = 1`). Mặt nạ nằm **trong** tổng, tại tâm từng texel `q`, không phải `M(p − off)` nhân sau
  tổng (PB-12) và không bị bỏ (PB-31). Đây là `(o·C') over B` của `0019:134` khi không có `Backdrop`, với `C'` = nội
  dung trên bóng.
- **Uniform (bố trí U-B, nguồn duy nhất; tính, A.7):** mỗi pass một **ô** chứa trọn cấu trúc `EffectParams` (một
  kiểu cho mọi entry, có cả trường của `Merge` từ `bl5` để `bl6` không đổi bố trí). Luật bố trí WGSL ở không gian địa
  chỉ uniform (mảng bước bội 16, struct căn 16):

  | Trường | Kiểu WGSL | Offset | Cỡ | Dùng ở |
  |---|---|---|---|---|
  | `weights` | `array<vec4<f32>, 33>` | 0 | 528 | `H`/`V`: `w_j` ở `weights[j / 4][j % 4]`, `0 ≤ j ≤ K ≤ 128` (129 ≤ 132 chỗ) |
  | `color` | `vec4<f32>` | 528 | 16 | `Merge`: màu bóng premultiplied tuyến tính |
  | `mask_rect`, `mask_radii` | `vec4<f32>` ×2 | 544, 560 | 32 | mặt nạ `M` ở bước đầu (biểu diễn hình của `L-b5`) |
  | `origin` | `vec2<f32>` | 576 | 8 | `T.min`, pixel khung (mặt nạ) |
  | `offset` | `vec2<f32>` | 584 | 8 | `Merge`: `off` |
  | `dir` | `vec2<i32>` | 592 | 8 | `H`/`V`: `e` |
  | `k`, `d`, `flags` | `u32` ×3 | 600, 604, 608 | 12 | `K`; bậc `d`; bit 0 = nhân `M` |

  `SIZE = roundUp(16, 612) = 624` B. **Stride ô** `= roundUp(min_uniform_buffer_offset_alignment, SIZE)`: kích thước
  **toàn bộ** cấu trúc làm tròn lên bội của alignment, **không** phải bằng alignment (ô cách đúng alignment thì 624 B
  chồng 368 B lên ô sau: ghi pass sau làm hỏng trọng số chỗ 64..131 và mọi tham số của pass trước, A.7 (4)). Alignment
  đọc từ `device.limits()` lúc chạy, không viết cứng; engine xin device với `wgpu::Limits::default()` (`offscreen.rs:54-72`,
  `gpu/surface.rs:426`, `gpu/limits_probe.rs:5`) nên alignment hiệu lực là 256 ⇒ **stride 768 B** (alignment 32–128 ⇒
  640 B). CPU ghi ô bằng `to_le_bytes` tại offset của bảng (như `gpu/instance.rs`, `gpu/paint.rs`; không thêm phụ thuộc),
  phần đệm là 0.
- **Binding:** layout `BufferBindingType::Uniform`, `has_dynamic_offset: true`, `min_binding_size = SIZE`; bind group
  bind cửa sổ `SIZE` byte (không phải cả buffer); dynamic offset của ô `s` là `(s mod S_c) · stride` trong khối
  `⌊s / S_c⌋`. Nhóm 0 = uniform, nhóm 1 = một hoặc hai texture (`Merge` đọc `cur` và ảnh bóng). Nhu cầu so
  `Limits::default()` (A.7 (2)): 2 ≤ `max_bind_groups` 4; 1 ≤ `max_dynamic_uniform_buffers_per_pipeline_layout` 8;
  2 ≤ `max_sampled_textures_per_shader_stage` 16; `SIZE` 624 ≤ `max_uniform_buffer_binding_size` 65.536.
- **Buffer và khối:** buffer uniform là buffer vẽ của khung (ADR 0015, hàng "Buffer vẽ của khung", `0015:137`), chia
  khối theo `max_buffer_size` như buffer instance (`gpu/batch.rs:96` `instances_per_chunk_of`): `S_c` = số ô lớn nhất có
  `(S_c − 1) · stride + SIZE ≤ max_buffer_size`, 349.525 ô ở 256 MiB (A.7 (5)); mỗi khối một bind group, ghi một lần
  mỗi khung trước pass hiệu ứng đầu. Số pass của khung không có trần riêng: byte uniform đi qua ngân sách (3.6, 3.8),
  nên số khối bị chặn bởi ngân sách, không bởi giới hạn device (A.7 (7)). Móc `#[cfg(test)]`
  `UNIFORM_SLOTS_PER_CHUNK` ép `S_c` nhỏ để test cắt khối trên GPU mà không đổi `max_buffer_size` (giới hạn đó còn chặn
  buffer đọc về).
- Trọng số tính `f64` trên CPU, cache theo `(σ'` bit `f32`, `K)` trong khung; cache chỉ tránh tính lại, **mỗi pass vẫn
  có ô riêng** (`H` và `V` cùng nhân khác `dir`).
- **Gốc toạ độ:** pass nội dung vẽ `C` với gốc `T.min` (cơ chế gốc `g` của WP-LAYER 3.6); mọi pass hiệu ứng dùng toạ độ
  texel; mặt nạ tính ở pixel khung `T.min + texel + 0,5`.

### 3.8 Bộ nhớ, `EffectTransient`, `B_eff`

- `TargetKind::EffectTransient` (`gpu/targets/book.rs:184`; chỗ đã chừa ở WP-RT1 3.2): nhóm Khung khi dùng, pin cả khung,
  rảnh về pool sau khung như target lớp (WP-LAYER 3.8). Định dạng = định dạng đích (K7, C-B7).
- Byte của lớp = công thức ở 3.5; `kiểm` bước 0 (`B_eff`) cộng byte target lớp **và** `EffectTransient` đã cấp trong khung.
  `U_k` (ADR 8.2) = cùng tổng đó của khung `k` (target lớp + hiệu ứng), lấy từ bản ghi khung. Byte uniform (3.7) không
  thuộc `B_eff`/`U_k` (buffer vẽ của khung, như buffer instance) nhưng vào `kiểm` qua `Demand::instance` (3.6, C-B21).
- Không đổi máy trạng thái `B_eff` của `L-b10`; WP này chỉ (a) cho `EffectTransient` vào `U_k` và bước 0, (b) thêm ca `Blur`
  của X18, (c) đo ĐO-OOM cho blur, (d) **chốt `α`** (Q-B7, chủ dự án 2026-12-20): `α = 0,75` **tạm thời**; `bl11`
  dùng giá trị này, chốt chính thức sau khi ĐO-OOM đo OOM thật có lớp `Blur` (7.1, 6.7 (3)), trên bảng số đó.
- Tiêu chí bộ nhớ là đỉnh theo mô hình P-B (Q-B11, C-B4; chủ dự án 2026-12-20 chấp nhận mô hình P-B, giữ nguyên hard
  budget: byte hiệu ứng qua đúng ngân sách hiện có, 3.6, không nới); số tính ở 7.1 N-B5.

### 3.9 Phương án lùi (QĐ-8 hàng `Blur`, `DropShadow`, `Layer`)

| Ca | Ảnh | Bộ đếm | Test |
|---|---|---|---|
| Bước bị bỏ do thang H-B | Như danh sách không có bước đó và mọi bước sau nó | `effects_skipped += n − m` | `fallback_blur_skipped_matches_unblurred`, `fallback_dropshadow_skipped_matches_no_shadow` |
| Mọi bước bị bỏ, lớp còn target | Như lớp không hiệu ứng: blit `(o · C) over B`; có hình thì `layer.wgsl` `(o · M · C) over B` | `effects_skipped += n` | `fallback_all_effects_shape_masks_in_composite` (C-B15) |
| Lùi cả lớp (D-B L5, L8, L10) | WP-LAYER 3.10 (`alpha_scale`, scissor theo hộp hình) | `effects_skipped += 1 + n` | `fallback_layer_with_blur_counts_one_plus_n` |
| Bước đồng nhất (`E*` bỏ) | Như không có bước | 0 | `identity_effects_not_counted` |

Tham chiếu ảnh của các ca lùi là **cùng cảnh dựng lại không có bước bị bỏ**, vẽ trên GPU; so **từng byte** (lùi chỉ bỏ pass,
không đổi phép tính của phần còn lại; I-B2). Ép bằng móc `#[cfg(test)]` `DENY_EFFECT_BYTES` (thay kết quả `kiểm` theo
ngưỡng byte của phần target `Demand::gpu`, không chạy thang thả) và bằng ngân sách thật (`effect_ladder_real_budget`,
pool không còn gì để thả, như `fallback_b4_real_budget_denied`).

### 3.10 Trạng thái chất lượng S-B, QĐ-15, damage DM-B

**S-B** (mỗi lớp mỗi khung, ghi trong bản ghi lớp): `Full` (`k = 0`, `m = n`), `Reduced(k, m)` (khác `Full`, lớp có
target), `LayerFallback`. Phần tử `deficient` của R-L (WP-LAYER 3.12) = lớp có trạng thái khác `Full` vì ngân sách
(`B_eff`, `Demand`); `TooLarge` không thử lại (tất định theo device). Danh tính vẫn là `LayerOrdinal`. Khung thử (P1/P2
của R-L) chạy lại H-B với ngân sách hiện tại; lớp lên đúng mức vừa, không chỉ một bậc (khác phục hồi `B_eff`, vốn từng
bậc theo `S`).

**DM-B** (mở rộng R-D, cùng cơ chế `drop_mark`; lá damage của lớp có target = `T ∩ KD`):

| Dòng | Khung trước → khung này (cùng `Arc`, cùng clip trừ khi ghi) | Damage do lớp | Test (`bl9`) |
|---|---|---|---|
| DM1 | `Full` → `Full`, lớp `==` | ∅ (R-D D1; đường C được) | `damage_effect_layer_unchanged_copy_only` |
| DM2 | tham số hiệu ứng đổi (σ, offset, màu, thứ tự, thêm/bớt bước) | `T_cũ ∩ KD_cũ` ∪ `T_mới ∩ KD_mới` (R-D D2, X10) | `damage_effect_param_change_old_and_new` |
| DM3 | `Full` ↔ `Reduced`/bỏ bước vì ngân sách, hoặc vẫn hạ ở cả hai khung (như R-D D5) | toàn khung (`Dropped` / `PreviousDropped`): hạ/bỏ vì ngân sách cộng `layer_budget_fallbacks` | `retained_effect_degrade_toggle_full` |
| DM4 | target ↔ lùi cả lớp vì ngân sách | R-D D3/D4 | `retained_effect_layer_fallback_toggle` |
| DM5 | chỉ clip tổ tiên đổi (cuộn) | cũ ∪ mới của `T ∩ KD`; lưới không đổi (gốc neo) | `damage_effect_clip_scroll` |

- `==` của lớp gồm `effects` đã kẹp và đã kiểm màu (C-B11, C-B22), nên DM1/DM2 tách nhau bằng phép so có sẵn. NaN
  không thể làm DM1 thành DM2 vì không `f32` nào trong `effects()` là NaN (I-B14): σ, offset NaN bị kẹp, màu NaN bị từ
  chối ở `with_effects`. Điều này giả định cột "cùng `Arc`" của bảng: còn NaN trong **nội dung** lớp (vd. `RectPrimitive`
  có màu NaN) thì như hôm nay: hai `Arc` khác nhau so nội dung khác dù cùng giá trị, chỉ cùng `Arc` mới bằng
  (`display_list.rs:586`, `layer.rs:182` ở `887d975`); WP này không đổi điều đó (I-B1).
- Ảnh P == F == D từng byte (X10 vế ảnh) cho mọi dòng.

### 3.11 Bộ đếm

| Bộ đếm | Thay đổi | Nguồn |
|---|---|---|
| `FrameStats::effect_passes` (mới, công khai `bl9`) | + số pass hiệu ứng (3.5) | ADR 0015 QĐ-12, Q-L5 |
| `passes` | + cùng số đó | `profile.rs:252` |
| `effects_degraded` | + số bậc (H-B) | `profile.rs:270`, `resource/mod.rs:149` |
| `effects_skipped` | + `n − m`; lùi cả lớp `1 + n` | `profile.rs:266`, `resource/mod.rs:143` |
| `targets_created`, `transient_peak_bytes` | gồm `EffectTransient` | `profile.rs:346`, `:351` |
| `layer_budget_fallbacks` (`pub(crate)`, WP-LAYER) | + 1 mỗi lớp hạ/bỏ bước vì ngân sách | DM-B DM3 |
| `effect_plan_log` (`pub(crate)`, mới, chỉ test) | `(LayerOrdinal, k, m, T, byte, byte uniform)` mỗi lớp | test 6.2 (d), 6.4, bộ đo |

Thời gian GPU theo nhóm (`PassGroup::Effect`) giữ nội bộ (Q-B6).

### 3.12 Lồng, viewport, MSAA, offscreen, web

- **Lồng:** lớp con có `E*` ghép vào target của cha bằng gốc của cha; `content_bounds` của cha thấy biên đã nở (3.4).
  `alpha_scale` của cha lùi nhân vào tint ghép của con như WP-LAYER 3.10.
- **Viewport:** `K` gồm clip viewport; không gì riêng.
- **MSAA:** pass nội dung của `C` theo WP-LAYER 3.9 (`L-b6`); pass hiệu ứng luôn 1 mẫu.
- **Offscreen/headless:** như WP-LAYER; offscreen `Ok` khi hạ/lùi, `Err(Error::Budget)` chỉ khi OOM tiêm (X15 (c)).
- **Web:** không compute, không feature, không `std::time` ngoài seam. Giới hạn hiệu lực ở mọi nền là
  `Limits::default()` (3.7; trùng mặc định của WebGPU): `max_texture_dimension_2d` 8.192, nên `TooLarge` (3.4) có thể
  xảy ra ở đích lớn với σ lớn (σ 256 px: đích rộng quá 8.192 − 2 · (1.035 + 7) = 6.108 px): lùi, có tài liệu.
  `min_uniform_buffer_offset_alignment` 256, stride ô 768 B như native.

## 4. Bất biến

| # | Bất biến | Kiểm bằng |
|---|---|---|
| I-B1 | Khung không có lớp nào có `E* ≠ ∅` cho **cùng byte** ảnh và cùng bộ đếm có sẵn như trước WP này (gồm bóng của hình qua `effect_chain_bounds` mới) | A/B 6.3 ở `bl2`, `bl4`, `bl5`, `bl7`, `bl9` |
| I-B2 | Lùi và hạ chỉ đổi pass: ảnh của kế hoạch `P(m, k)` chọn vì thiếu ngân sách bằng từng byte ảnh của cùng cảnh có danh sách `E*[0..m]`, ngân sách đủ, ép bậc `k` bằng móc `#[cfg(test)]` `FORCE_EFFECT_LEVEL` | 3.9, `bl7` |
| I-B3 | Mọi pixel khác ảnh "không có lớp" nằm trong `(V ⊕ ins) ∩ KD` (X14 (b) vế GPU) | 6.4 |
| I-B4 | `Out(L) = T ∩ KD ⊆ ((V ⊕ ins) ⊕ 7) ∩ KD`; thay I-L5 của WP-LAYER cho lớp có `E* ≠ ∅` (căn lưới làm `T` lớn hơn `V ⊕ ins` tối đa 7 px mỗi cạnh) | mô hình 6.2 (d), 6.4 |
| I-B5 | Clip tổ tiên không đổi pixel trong clip: cùng lớp có/không có clip ⇒ pixel trong `KD` bằng từng byte | `blur_clip_cut_matches_unclipped` (`bl5`), 6.4 |
| I-B6 | `T`, lá damage, `pre_ok` không phụ thuộc bậc `k` hay `m` | `effect_target_stable_across_levels` (`bl7`) |
| I-B7 | Tất định: cùng đầu vào ⇒ cùng byte, cùng `effect_passes`, `effects_degraded`, `effects_skipped`, `transient_peak_bytes`; `targets_created` thêm phụ thuộc pool đầu khung (I-L6b) | 6.4 (chạy đôi) |
| I-B8 | Dịch lớp `(Δx, Δy)` nguyên pixel (nội dung và hình cùng dịch, không clip cắt) ⇒ ảnh dịch đúng `(Δx, Δy)` từng byte | `blur_translation_invariant_integer` (`bl5`, `bl6`) |
| I-B9 | Ảnh GPU nằm trong khoảng 8 bit của mô hình (G-B2) ở mọi pixel-kênh | 6.1, 6.4 |
| I-B10 | Bộ đếm và byte bằng mô hình P-B/H-B chính xác | 6.2 (d), 6.4 |
| I-B11 | Retained: ảnh P == F == D từng byte ở mọi dòng DM-B | `bl9` |
| I-B12 | Không compute shader, không feature, không phụ thuộc mới; `std::time::Instant` chỉ ở `src/time.rs`; không API wgpu/winit công khai | `check_boundaries.py`, review |
| I-B13 | Ô uniform của hai pass bất kỳ trong một khung rời nhau: stride là bội của alignment và ≥ `SIZE`, ô cuối mỗi khối nằm trọn trong khối; mỗi pass đọc đúng tham số đã ghi cho nó (bố trí U-B, 3.7) | `uniform_slots_do_not_overlap`, `effect_uniform_size_matches_wgsl`, `effect_uniform_slots_multi_layer`, `effect_uniform_chunks_split_same_image` (`bl5`) |
| I-B14 | Mọi `f32` trong `effects()` của một lớp dựng được là hữu hạn (σ, offset kẹp; màu không hữu hạn bị `with_effects` từ chối, C-B22), nên **tham số hiệu ứng** ổn định theo `==`: `effects()` của hai lớp dựng từ cùng tham số hiệu ứng thô (kể cả NaN, `±∞`) bằng nhau, và `l == l.clone()` (bản sao chung `Arc` nội dung). Bất biến chỉ nói về `effects()`. Hình và opacity do WP-LAYER làm sạch (`display_list/layer.rs:46`, `:136` ở `887d975`). Nội dung: `==` của lớp coi hai `Arc` chung con trỏ là bằng, còn hai `Arc` khác nhau thì so giá trị (`layer.rs:182`), nên nội dung dựng riêng chứa NaN (vd. `RectPrimitive`, trường `f32` công khai, `PartialEq`) không bảo đảm bằng nhau; đó là việc của WP-LAYER/display list, ngoài phạm vi (`display_list.rs:586`). Hệ quả: lớp giữ **cùng `Arc` nội dung** giữa hai khung, dựng lại từ cùng tham số thô, không bao giờ rơi vào DM2 | `with_effects_stores_clamped`, `with_effects_rejects_non_finite_color` (`bl3`), `damage_effect_nonfinite_inputs_stable` (`bl9`) |

## 5. Các bước (PR nhỏ, tuần tự)

Cỡ: S ≤ 1 ngày, M 2–3 ngày, L ≥ 4 ngày (ước lượng, như WP-LAYER). Cột "Cần" là bước WP-LAYER phải **merge** trước.

| Bước | Nội dung | Test (tên) | Cần | Cỡ |
|---|---|---|---|---|
| **bl0** | Đo và đối chiếu, không đổi hành vi: đọc `ε_q` alpha từ `L-b0`; sha256 ảnh và bộ đếm của `rt1_ab` (82 ca) và cảnh lớp của WP-LAYER làm gốc A/B; in `adapter.limits()` và `device.limits()` trên llvmpipe home1 và adapter CI windows, khẳng định `device.limits()` bằng `Limits::default()` ở các trường của 3.7 (alignment 256, `max_uniform_buffer_binding_size` 65.536, `max_buffer_size` 256 MiB, `max_texture_dimension_2d` 8.192, `max_bind_groups` 4); `size_of` của `Primitive`, `LayerPrimitive`; baseline S-FS-thẳng (7.2); đối chiếu mọi tên WP-LAYER trích ở đây với mã đã merge, sửa kế hoạch nếu lệch (C-B19) | (chỉ đo, báo cáo trong PR tài liệu) | `L-b0`; WP-LAYER đã merge tới bước cao nhất có thể | S |
| **bl1** | Tham chiếu và mô hình CPU `graphics/blur_ref.rs` (6.2): lý tưởng `f64`, thuật toán `f64` của P-B, khoảng 8 bit, mô hình kế hoạch (byte, H-B, `T`, bộ đếm); cổng G-B1 | `blur_ref_ideal_separable_matches_direct_2d`, `blur_algorithm_meets_q4` (G-B1, cảnh A.4), `blur_ref_interval_contains_algorithm_unquantized_when_eps_large`, `blur_ref_plan_bytes_fixed` (A.2, A.6, A.7 (6)), `blur_ref_kernel_independent_matches_plan` (chạy ở `bl2`) | `L-b1` (`layer_ref`, `EPS_Q`) | L |
| **bl2** | Hàm thuần `gpu/blur_plan.rs` (3.3: `σ_px`, `d_σ`, `K`, trọng số, `reach`, tầm theo bậc) và `gpu/effect_bounds.rs` (`effect_chain_bounds` tổng quát; bóng của hình chuyển sang, giữ `⌈3σ⌉`) | `blur_kernel_cut_4_sigma`, `blur_kernel_weights_sum_symmetric`, `blur_reach_table` (bảng 3.3), `blur_reach_covers_every_level` (bản Rust của A.1 (1)(2)), `dropshadow_insets_cover_footprint` (A.1 (3)), X14 (a) `effect_bounds_hand_cases` (gồm `(94, 90, 94, 98)`), X14 (c) `effect_bounds_order_independent`, `box_shadow_bounds_unchanged` (A/B quad bóng) | — (chỉ `gpu/shadow.rs` có sẵn) | M |
| **bl3** | API `pub(crate)`: `Effect`, `Blur`, `DropShadow`, `EffectKind`, `check_chain`, `with_effects`, `effects()` vào chỗ dự trữ của `LayerPrimitive`; `==`, `Debug` | X1 phần `Blur`/`DropShadow` `effect_ctor_clamps`, X2 `with_effects_errors` (5 bộ lọc; bốn ca thẻ qua `check_chain`), X3 `effect_css_matches_new`, `with_effects_stores_clamped`, `with_effects_rejects_non_finite_color` (C-B22: 12 ca, mỗi kênh `r`, `g`, `b`, `a` × NaN, `+∞`, `−∞` gán thẳng vào `DropShadow::color` sau `new` ⇒ `Err(InvalidEffect)`; cùng danh sách với kênh hữu hạn `−0,0`, âm, `> 1` ⇒ `Ok`, `effects()` giữ đúng bit màu; `l == l.clone()` với mọi danh sách `Ok`), `with_effects_replaces_list`, `effects_kind_counts_content_filters` | `L-b2` | S |
| **bl4** | Kế hoạch khung: `E*`, D-B (sửa `F` và `SKD_fx` trong `gpu/layer_decide.rs`), `T` và gốc neo, thang H-B thuần, `TargetKind::EffectTransient`, `PassGroup::Effect`, `PassWork::Effect`, `content_bounds` thấy lớp con nở | `effect_decision_table_exhaustive`, `effect_ladder_matches_enumeration` (A.6c; nhu cầu hai phần A.7 (8)), `effect_ladder_counts_uniform_bytes` (A.7 (6), (8): byte uniform vào `Demand::instance`, ca `T` 8 × 8 hạ bậc tăng tổng), `effect_chain_identity_dropped` (Q-B8; alpha `0`, `−0,0`, `−0,5` đều bị bỏ, alpha `f32::MIN_POSITIVE` thì không), `effect_target_formula_cases` (A.2b, A.2c, A.2d; offset `3e38` dp ở scale 3 ⇒ `dx` kẹp `2^14` px, `TooLarge`), `plan_validate_effect_ping_pong`, `content_bounds_includes_child_effect_insets` | `L-b3` | M |
| **bl5** | GPU `Blur` không hình: `gpu/effect.wgsl` (`fs_blur`, `fs_down`, `fs_up`), uniform theo bố trí U-B (3.7: `EffectParams`, stride, khối, móc `UNIFORM_SLOTS_PER_CHUNK`), ghép blit; `effect_passes` (`pub(crate)`) | G-B2 `blur_gpu_in_interval_*` (cảnh 6.1, bảy σ × ba cảnh màu), ĐO-B3 báo số, `blur_identity_threshold_jump` (C-B18), `blur_translation_invariant_integer`, `blur_clip_cut_matches_unclipped`, `blur_passes_counted` (2 hoặc 4), `blur_large_sigma_scale5_clamped` (X13 phần ảnh), `blur_d8_large_sigma` (X13 σ 128 px), `uniform_slots_do_not_overlap` (CPU, A.7 (3), (4): 200 khung 1–39 pass, trọng số và tham số khác nhau, đọc lại từng ô từ buffer mô hình; alignment 32, 64, 128, 256; cả khối 3 ô), `effect_uniform_size_matches_wgsl` (GPU: pipeline với `min_binding_size = SIZE` không lỗi validation, với `SIZE − 16` có lỗi), `effect_uniform_slots_multi_layer` (GPU: một khung bốn lớp σ khác nhau, `d = 1` và `d > 1`, mỗi lớp bằng từng byte ảnh của chính lớp đó vẽ một mình), `effect_uniform_chunks_split_same_image` (GPU: `UNIFORM_SLOTS_PER_CHUNK = 3`, cùng byte với khối mặc định), G-B4 trên cảnh golden (dời từ `bl1`, ghi chú thực thi `bl1` (3)) | `L-b4` | L |
| **bl6** | GPU `DropShadow` (sắc, `d = 1`, `d > 1`), `fs_merge`, mặt nạ ở bước đầu, chuỗi tới 4 bước | G-B2 `dropshadow_gpu_in_interval_*`, `dropshadow_fractional_offset`, `blur_spills_outside_shape`, `effect_chain_order_changes_image` (X14 (c) vế ảnh), `dropshadow_color_alpha_premultiplied`, `chain_four_steps_in_interval`, `dropshadow_content_outside_shape_masked` (PB-12, PB-31; quy tắc `src` của 3.5: lớp `o = 1`, scale 1, trên nền trắng đục; hình rect bán kính 0 `S = [8, 8 + w) × [8, 24)` px, gốc neo `a = (8, 8)`; nội dung đục `A = [8, 12) × [8, 24)` trong hình và `B = [8 + w, 16 + w) × [8, 24)` ngay ngoài cạnh phải: `B` nằm trong `T` (lề và lưới làm `T ⊋ S`) nên được vẽ vào `C`; `DropShadow` đen alpha 1, offset `(1/2, 0)` px lẻ; ba ca: sắc σ 0 `w = 16`, `d = 1` σ 2 px `w = 16`, `d = 2` σ 12 px `w = 64` (khe từ `A` tới `B` là 12, 12, 60 px, lớn hơn tầm của bậc cộng 1: 1, 9, 51). Kỳ vọng: mọi pixel `x ∈ [8 + w, 16 + w)`, `y ∈ [8, 24)` **bằng nền từng byte** (`Cm = 0` vì `M = 0`; `Ã = 0` vì texel đọc được ngoài hình có `M = 0` và texel trong hình thuộc khe trong suốt), cộng G-B2 mọi pixel-kênh theo 6.2 (c). Tính tay (`Fraction`) ca sắc, cột `x = 24` (`u = 23,5`, hai texel `23`, `24` trọng số 1/2): đúng `Ã = 1/2·M(23)·a(23) + 1/2·M(24)·a(24) = 1/2·1·0 + 1/2·0·1 = 0`, pixel tuyến tính `1 − Ã = 1`, mã 255; PB-31 (không `M`): `Ã = 1/2·0 + 1/2·1 = 1/2` (và 1 ở `x ∈ [25, 32)`), tuyến tính 1/2, mã ≠ 255; PB-12 (`M` tại điểm lấy mẫu `x = 24,0` trên cạnh, bằng 1/2, nhân sau song tuyến): `Ã = 1/2 · (1/2·0 + 1/2·1) = 1/4`, tuyến tính 3/4, mã ≠ 255. Ca mờ: đúng `Ã = 0` (như trên, `A` ngoài tầm); PB-31 cho `Ã > 0` từ `B`) | bl5, `L-b5` | L |
| **bl7** | Ngân sách và lùi: H-B trong khung, móc `DENY_EFFECT_BYTES`, bảng 3.9 | `effect_ladder_fixed_budgets` (GPU, bảng 3.6), `effect_ladder_real_budget`, `effect_target_stable_across_levels`, bốn test của 3.9, X4 hai hàng, X13 phần "ép thiếu ở σ 128 px ⇒ lùi ngay" | `L-b7` | M |
| **bl8** | Lồng, viewport, MSAA theo pass | `nested_child_shadow_not_cut`, `effect_layer_in_viewport`, `effect_layer_with_path_msaa`, `fallback_parent_scales_effect_child` | `L-b6` | M |
| **bl9** | Damage DM-B, rồi **công khai** (3.1) cùng `SDK.md`, `RELEASE_NOTES.md`, CODEMAP | năm test DM-B, `damage_effect_nonfinite_inputs_stable` (I-B14: mỗi khung dựng **lại** lớp từ cùng tham số thô (hiệu ứng, hình, opacity) và **cùng một `Arc` nội dung** giữ từ khung 1 (không dựng lại nội dung: nội dung dựng riêng chứa NaN không thuộc I-B14), nội dung chỉ số hữu hạn, hai khung không đổi khác: (i) `Blur` σ NaN, `DropShadow` σ `+∞`, offset (NaN, `−∞`), alpha `−0,0`, gán thẳng ⇒ `with_effects` `Ok`; (ii) 12 ca màu của `bl3`, ứng dụng đẩy `with_effects(..).unwrap_or(lớp không hiệu ứng)`; mỗi ca khung 2 có lớp góp damage ∅ (DM1), `damage_px == 0`, đi đường C), X10, X7 phần bộ đếm hiệu ứng `frame_stats_effect_scene_exact` | `L-b8` (damage lớp; lớp đã công khai) | M |
| **bl10** | QĐ-15: S-B, phần tử `deficient` do hiệu ứng, khung thử chạy lại H-B; X15 (b)(c) với lớp `Blur` | `retry_effect_degraded_upgrades_on_budget`, `retry_effect_upgrades_to_fitting_level`, X15 `oom_frame_with_blur_layer`, `offscreen_oom_blur_err_budget` | `L-b9` | M |
| **bl11** | `B_eff`: `EffectTransient` vào `U_k` và bước 0; X18 ca `Blur` (1)–(5), (7)–(9); ĐO-OOM blur; `α = 0,75` tạm thời, chốt chính thức trên số ĐO-OOM (Q-B7) | `x18_blur_*` (mỗi phần một test), `u_k_includes_effect_transient` | `L-b10` | M |
| **bl12** | Ngẫu nhiên GPU ≥ 2.000 cảnh có oracle độc lập (6.4) | `effect_random_gpu_scenes`, `effect_random_cpu_plan_100k` | `L-b11` | M |
| **bl13** | Kit đột biến PB-1..PB-31 (6.5) | (kit, kết quả trong mô tả PR) | `L-b12` | M |
| **bl14** | Bộ đo hiệu năng (7.2, 7.3), số N-B trên home1, ĐO-SIGMA; báo RTX khi có (#116) | `test_parse.py` (ràng buộc chung và theo cảnh của 7.3, mỗi ô một đột biến; `test_abba_fs_pair_accepted`, `test_abba_ds_pair_accepted`, `test_unknown_scene_rejected`), `test_property.py` của bộ đo | `L-b13` | M |

Tổng 15 bước: 2 S (`bl0`, `bl3`), 10 M, 3 L (`bl1`, `bl5`, `bl6`).

### 5.1 Điều kiện bắt đầu implementation và phụ thuộc

Như WP-LAYER 5.1: implementation bắt đầu **sau khi** quyết định được ghi đủ, review và CI của kế hoạch đạt.

1. **Quyết định đã ghi:** Q-B1–Q-B15 ghi ở 8.2 (ngày, người quyết) và trong thân kế hoạch (bản blurplan-decisions).
   Phần của ADR 0019 (QĐ-9 bảng 1: màu `DropShadow` không hữu hạn ⇒ `InvalidEffect`, Q-B15; cách áp Q4 cho blur, Q-B3)
   ở PR tài liệu riêng `docs/adr-blur-decisions` (ADR sửa 11, merge sau PR #182 sửa 10), chủ dự án xem và merge.
2. **Review:** PR #184 (kế hoạch) qua review độc lập sau bản này, không còn mục chặn; mục "nên sửa" đã sửa hoặc bác có
   lý do trong mục 10.
3. **CI:** PR #184 xanh mọi job của `.github/workflows/ci.yml` trên commit cuối.
4. **Mã không đi trước chữ ADR:** PR `bl1` (cổng G-B1, G-B2 theo Q-B3) và PR `bl3` (`with_effects` từ chối màu không
   hữu hạn, Q-B15) không merge trước khi PR ADR ở (1) được chủ dự án merge. `bl0`, `bl2` không phụ thuộc PR đó.
5. **`bl2` làm được ngay** khi (1)–(3) đạt: hàm thuần, không cần WP-LAYER, `bl0` hay `bl1`; gốc A/B của nó là commit nền
   của chính PR `bl2` (6.3).
6. **Bắt đầu `bl0`:** (1)–(3) đạt; `L-b0` merged; mọi job CI (`check` ubuntu và windows, `boundaries`, `wasm`,
   `runtime_headless`) xanh trên `main`.
7. Không mở rộng phạm vi sang `Backdrop`/Glass (3.2, Q-B14).

Phụ thuộc:

- **Mỗi bước `blN`:** cột "Cần" đã merge; bước trước của WP này đã merge (trừ `bl2`, chạy song song được với `bl1`, `bl3`
  vì không cần WP-LAYER); bước đầu tiên của PR đối chiếu tên hàm/móc/test WP-LAYER được trích với mã thật (C-B19), lệch thì
  sửa kế hoạch trong cùng PR (đoạn "Đối chiếu").
- **Thứ tự lùi được:** `bl0`–`bl8` không công khai gì; dừng ở bất kỳ bước nào không để API hứa thứ chưa vẽ được. `bl9`
  công khai; sau `bl9` mọi bước là cộng thêm.
- **Song song với WP-LAYER:** `bl2` (thuần) làm ngay (điều kiện 5); `bl1` sau `L-b1`; các bước còn lại bám theo nhịp
  WP-LAYER, chậm hơn một bước. `L-b2` đã merge (PR #183, #185), nên `bl3` chỉ còn chờ bước trước của WP này và
  điều kiện 4.

| Bước WP-LAYER merge | Bước WP-BLUR mở được |
|---|---|
| (không cần) | `bl2` |
| `L-b0` | `bl0` |
| `L-b1` | `bl1` |
| `L-b2` (đã merge) | `bl3` |
| `L-b3` | `bl4` |
| `L-b4` | `bl5` |
| `L-b5` | `bl6` (cùng `bl5`) |
| `L-b6` | `bl8` |
| `L-b7` | `bl7` |
| `L-b8` | `bl9` |
| `L-b9` | `bl10` |
| `L-b10` | `bl11` |
| `L-b11` | `bl12` |
| `L-b12` | `bl13` |
| `L-b13` | `bl14` |

`bl7` cần `L-b7` còn `bl8` cần `L-b6`: thứ tự WP-LAYER là `L-b6` trước `L-b7`, nên khi `bl7` mở được thì `bl8` cũng đã
mở được; thứ tự thực hiện giữ `bl7` trước `bl8` (ngân sách là đường găng của X18), hoặc đảo nếu PM muốn.

### 5.2 Giao việc

- **Codex `main`** (việc nhỏ, đặc tả hẹp): `bl2` (làm được ngay, 5.1 (5); bảng 3.3, A.1 là đặc tả), `bl3` (API
  `pub(crate)`, test liệt kê ở mục 5). Codex hết credit thì Phước nhận.
- **Phước** (tài khoản Claude, việc dài): `bl1`, `bl4`–`bl14` (bước L `bl1`, `bl5`, `bl6`; các bước GPU, ngân sách,
  damage, `B_eff`, ngẫu nhiên, kit đột biến, bộ đo). PM tách thêm bước con đặc tả hẹp cho Codex nếu có.
- **`bl0`** (đo trên home1 và đọc log CI windows): PM xếp lịch home1 và chọn người làm, như WP-LAYER b0.
- **Review:** mỗi bước một PR, người cài khác người review; reviewer nhận mã, không nhận kết luận của người cài; bước L có
  review độc lập thứ hai (R-B9).
- **Đo ngoài CI:** ms RTX (N-B1–N-B3), ĐO-SIGMA, ĐO-OOM (chốt `α`, Q-B7) qua `gpu-run` khi chủ dự án xếp lịch (#114,
  #116).
- Mọi lệnh cargo chạy trên home1 (`remote-check.sh`). Mô tả PR ghi: lệnh thật và kết quả, số đo (nhãn nguồn), đối chiếu
  C-B19, đột biến đã chạy.

## 6. Kiểm chứng

### 6.1 Dung sai và cổng (Q4, Q-B3)

**Quyết định Q-B3 (chủ dự án 2026-12-20):** oracle CPU lý tưởng và oracle khoảng GPU độc lập. Tiêu chí Q4 áp cho thuật
toán `f64` (G-B1); cổng GPU là khoảng (G-B2); lệch GPU so lý tưởng chỉ đo (ĐO-B3), như Q-L11 của WP-LAYER. ADR 0019
(mục 6, X13) ghi theo ở sửa 11 (5.1 (1)).

| Cổng | Đối tượng | Tiêu chí | Ở đâu |
|---|---|---|---|
| **G-B1** | Thuật toán `f64` của P-B (CPU, không lượng tử trung gian) so lý tưởng `f64` (Gaussian **rời rạc** lấy mẫu trên lưới pixel ở độ phân giải đầy đủ, nhân cắt 6σ, chuẩn hoá; không hạ mẫu), ảnh cuối ghép trên nền, mã sRGB 8 bit | Q4 nguyên văn: `d = 1` max ≤ 3; `d > 1` max ≤ 8 **và** trung bình ≤ 1 (mã) | `bl1`, CPU, CI |
| **G-B2** | Ảnh GPU (adapter phần mềm đã đo) | Mọi pixel-kênh trong khoảng `[lo, hi]` của mô hình 8 bit, mỗi adapter một bộ hằng (ghi không trộn / đọc / ghi có trộn trên nền mã 0 hoặc 255, tính bằng mã): llvmpipe và lavapipe 0,2 / 0,35 / 0,2; WARP 0,35 / 0,001 / 0,35; adapter chưa đo thì đỏ. Mã 0 và 255 đọc đúng. WARP so với hằng của llvmpipe: đỏ, đã báo, đã quyết (2026-12-25, issue #325; 11.7). `gpu::srgb_probe_tests` canh bộ hằng trên adapter đang chạy | `bl5`, `bl6`, `bl12`, GPU |
| **ĐO-B3** | Ảnh GPU so lý tưởng `f64` | **Chỉ báo số** (max, trung bình, p99, tỉ lệ pixel > 3 mã), mỗi cảnh; không cổng | `bl5`, `bl6`, báo trong PR |
| **G-B4** | Ảnh thuật toán `f64` lượng tử (CPU) của mỗi cảnh golden | sha256 ghim trong test; đổi `blur_ref` mà đổi ảnh ⇒ đỏ, PM duyệt ảnh mới (PNG ghi ra `target/`, không commit). Ghim sha256 có thể lệch giữa OS (`powf`, `exp`; ghi chú thực thi `bl1` (3)). **Quyết định của PM (2026-12-21):** (i) Q-B5 do chủ dự án quyết 2026-12-20 GIỮ NGUYÊN: không commit PNG, ghim sha256, PNG ra `target/`; (ii) PM chấp nhận dời GIAO G-B4 sang bl5 vì cảnh golden (bảy σ x ba cặp màu trên T 2D) chỉ được định nghĩa cùng test GPU của bl5; cổng KHÔNG bị bỏ: bl5 không được merge nếu thiếu G-B4; (iii) PM chọn phương án (a): ghim sha256 kèm khẳng định không giá trị trước làm tròn nào cách `x,5` dưới `1e-9` mã; cảnh nào không qua khẳng định đó mới dùng (b) (dung sai 1 mã như `golden_cpu`), và phải được ghi rõ từng cảnh. | `bl5` (dời từ `bl1`: cảnh golden định nghĩa ở `bl5`; `bl5` không merge nếu thiếu G-B4) |

**Kết quả mô hình (tính, A.4; không phải số đo GPU).** Cảnh: rect 64 × 64 và vạch 1, 2 px trong lớp trong suốt trên nền
đục; σ 0,25–256 px qua mọi `d`; ba cặp màu: đỏ `(220, 40, 40)` / trắng, đen / trắng, trắng / đen.

- **G-B1 với `K = ⌈4σ'⌉`:** mọi cảnh đạt Q4. Max 2 mã ở mọi cặp màu. Trung bình lớn nhất: đỏ/trắng 0,0583
  (σ 9 px, `d = 2`), đen/trắng 0,0957, trắng/đen 0,2005 (mã).
- **G-B1 với `K = ⌈3σ'⌉`** (cắt của kế hoạch FX): đen/trắng `d = 1` trượt: σ 2 px max 4, σ 4 px max 6, σ 8 px max 8
  (C-B2).
- **Bậc hạ** (không thuộc Q4, chỉ biết chất lượng): σ 4 px ép `d = 8` lệch max 29 (đỏ/trắng) và 38 (đen/trắng); σ 1 px ép
  `d = 8` lệch max 111 (đỏ/trắng) và 134 (đen/trắng) (C-B6).
- **Bề rộng khoảng G-B2** (mô hình cũ `ε_q = 0,4`, đọc chính xác; số của mô hình đang dùng ở 11.7): đỏ/trắng max 11 (σ 12 px, `d = 2`); đen/trắng max 22 (σ 4 và 8 px, `d = 1`);
  trắng/đen max 3. Lý tưởng ngoài khoảng: đỏ/trắng tối đa 1 mã; đen/trắng tối đa 2 mã (1,56 % pixel-kênh ở σ 4 px);
  trắng/đen tối đa 1 mã (0,03 %). Vì vậy lý tưởng **không** thể là cổng GPU ≤ 3/255 được chứng minh trước (C-B3): ảnh
  GPU hợp lệ có thể ở bất kỳ đâu trong khoảng rộng 22 mã.
- **Cảnh của cổng:** mỗi σ của `{1, 4, 8, 12, 24, 48, 128}` px chạy **cả ba** cặp màu; trắng/đen là cảnh bắt đột biến
  (A.5: đỏ/trắng không phát hiện phần lớn đột biến), đen/trắng là cảnh rộng khoảng nhất (ĐO-B3 có ý nghĩa nhất).
- `ε_q` của kênh alpha chưa đo (2.3): mọi bề rộng ở đây dùng `ε_q` kênh màu cho cả alpha. `bl0` đọc số của `L-b0`; nếu
  khác, chạy lại A.4 với số mới trước `bl5`.

### 6.2 Mô hình CPU tham chiếu độc lập (`graphics/blur_ref.rs`, `cfg(test)`)

Viết từ **văn bản kế hoạch** (3.3–3.7), không đọc mã `gpu/blur_plan.rs`; người viết khác người cài `bl2` nếu được. Không
gọi hàm nào của `gpu/`. Bốn phần:

- **(a) Lý tưởng:** Gaussian `f64` rời rạc lấy mẫu trên lưới pixel, nhân cắt 6σ chuẩn hoá, không hạ mẫu; ảnh nội dung dựng
  bằng tham chiếu CPU có sẵn (`golden_cpu`, `layer_ref`). Tự kiểm: bản tách hai trục bằng chập 2D trực tiếp trên ảnh nhỏ
  trong `1e-12`. Đây **không** phải Gaussian liên tục của pixel hộp (khác rõ ở σ < 1 px); Q4 đọc theo nghĩa rời rạc này
  (8.3).
- **(b) Thuật toán:** đúng P-B ở `f64`: Down hộp, nhân `⌈4σ'⌉` chuẩn hoá (tính **lại** trong `blur_ref`, không dùng
  `blur_plan::kernel_weights`; test so hai bản ≤ 1e-7 là `blur_ref_kernel_independent_matches_plan`, viết cùng `bl3`/`bl4`, xem 11.3), Up song tuyến, Merge, mặt nạ theo định nghĩa `src` của
  3.5 (`M(q)` nhân vào từng texel ở bước đầu, trước trung bình, chập và nội suy; nguồn bóng là `α(src)`), đọc ngoài `T` = 0.
- **(c) Khoảng:** như (b) nhưng mỗi lần ghi target 8 bit sinh `[lo, hi]` theo `EPS_Q` (mở rộng `layer_ref` của `L-b1`:
  dùng chung hàm lượng tử khoảng, một định nghĩa).
- **(d) Kế hoạch:** `T` (gốc neo, `align8_a`), `ins`, `E*`, H-B (nhu cầu hai phần, 3.6), byte theo 3.5, byte uniform
  (số pass × stride, 3.7), `effect_passes`, `effects_degraded`, `effects_skipped`, `Out(L)`; viết theo thủ tục **liệt
  kê** (A.6 cài đặt thứ hai), không theo vòng lặp của 3.6.

Trần công việc của (a)–(c) đặt theo số đo `bl1` (2.3), như `MAX_CONVOLUTION_WORK` của `shadow_ref`.

### 6.3 A/B từng byte (I-B1)

Gốc ở `bl0`; riêng `bl2` (làm trước `bl0`, 5.1 (5)) lấy gốc trên commit nền của chính PR, chạy cả hai cây trên home1.
Ở `bl2`, `bl4`, `bl5`, `bl7`, `bl9`: 82 ca `rt1_ab` và mọi cảnh lớp của WP-LAYER (không hiệu ứng) cho cùng
sha256 ảnh và cùng bộ đếm tất định (danh sách trường của WP-LAYER 6.3 cộng `effect_passes == 0`). Bóng của hình (đi qua
`effect_chain_bounds` mới từ `bl2`): cùng quad, cùng byte.

### 6.4 Ngẫu nhiên có oracle độc lập

- **CPU, `bl4`/`bl12`:** 100.000 ca (PRNG tự viết, seed cố định): chuỗi 1..4 bước (σ dp ∈ [0, 64], offset ∈ [−40, 40] dp
  có phần lẻ, alpha màu gồm 0, `−0,0` và âm), scale ∈ {1; 1,25; 1,5; 2; 3}, hình có/không, clip tổ tiên ngẫu nhiên, ngân sách ngẫu nhiên.
  So `gpu/blur_plan.rs` + `effect_bounds.rs` + H-B với 6.2 (d): `T`, `ins`, kế hoạch, ba bộ đếm, byte bằng nhau.
- **GPU, `bl12`:** ≥ 2.000 cảnh trên hạ tầng của `L-b11`, `T` ≤ 256 × 256 để giữ thời gian (đo ở `bl12`; trần thời gian
  N-B8). Nội dung: rect đục và nửa trong suốt, vạch 1 px, chữ (≥ 25 % ca, oracle vi sai như WP-LAYER 6.4); ≥ 30 % ca có
  trắng trên nền tối (A.5). Oracle: G-B2 mọi pixel-kênh; I-B3 (pixel đổi ⊆ `(V ⊕ ins) ∩ KD`); bộ đếm bằng (d); chạy đôi
  cùng byte (I-B7). Ca lỗi ghi seed và chỉ số để chạy lại.

### 6.5 Kit đột biến (≥ 15; dự kiến 31)

Kỳ vọng "bắt bởi" là **dự đoán**; chỉ PB-1..PB-5 và PB-27 có mô hình (PB-27: A.7 (4); PB-1..PB-5: A.5: ảnh `f64` của
đột biến so khoảng của thuật toán đúng nới thêm 2 mã, tức chặt hơn G-B2, nên "phát hiện" ở A.5 vẫn đúng nếu G-B2 phải
nới tới 2 mã); PB-12, PB-31 có số tính tay cho ca bóng sắc của `dropshadow_content_outside_shape_masked` (mục 5 `bl6`),
không có mô hình script; còn lại xác nhận ở `bl13`. Kết quả từng đột biến ghi trong mô tả PR `bl13`.

| # | Đột biến | Bắt bởi |
|---|---|---|
| PB-1 | Cắt nhân `⌈3σ'⌉` | `blur_kernel_cut_4_sigma`; G-B2 trắng/đen σ 8 px `d = 1` và σ 12 px `d = 2` (A.5: ra ngoài khoảng đã nới 2 mã thêm tối đa 2 và 1 mã); **không** bắt bằng ảnh ở σ 48 px `d = 8` (A.5), nên test nhân là bắt buộc |
| PB-2 | `Up` lấy gần nhất | G-B2 trắng/đen σ 12, 48 px (A.5) |
| PB-3 | `Down` lấy mẫu điểm | G-B2 (A.5: ra ngoài khoảng đã nới 2 mã thêm tối đa 6 mã) |
| PB-4 | `σ'` không chia `d` | G-B2 (A.5: ra ngoài khoảng đã nới thêm 62–118 mã) |
| PB-5 | `Up` lệch nửa texel | G-B2 (A.5: ra ngoài khoảng đã nới thêm 2–3 mã) |
| PB-6 | `reach = ⌈3σ_px⌉` | `blur_reach_table`, `blur_clip_cut_matches_unclipped` |
| PB-7 | Lề chuỗi lấy max thay tổng | X14 (a) |
| PB-8 | Đổi dấu `dx`/`dy` trong lề `DropShadow` | X14 (a), `dropshadow_insets_cover_footprint` |
| PB-9 | Đọc ngoài `T` kẹp toạ độ thay trả 0 | `effect_passes_match_reference` (mức pass). Không bắt được qua đường lớp: theo chứng minh ở 3.4, không pixel thấy được nào đọc tới giá trị khác 0 ngoài `T` (11.7) |
| PB-10 | Lưới neo theo toạ độ khung | `blur_translation_invariant_integer` |
| PB-11 | Mặt nạ ở pass ghép thay bước đầu | `blur_spills_outside_shape` |
| PB-12 | Mặt nạ sau nội suy: `M` tại điểm lấy mẫu nhân sau phép trung bình (`Down`) hoặc sau song tuyến của bóng sắc, thay `M(q)` từng texel (3.5 `src`) | G-B2 cảnh hình cạnh lẻ pixel (`dropshadow_gpu_in_interval_shape_fractional`); ca bóng sắc của `dropshadow_content_outside_shape_masked` (cột `x = 24`: `Ã` = 1/4 thay 0, tính tay ở `bl6`) |
| PB-13 | Không mặt nạ khi mọi bước lùi | `fallback_all_effects_shape_masks_in_composite` |
| PB-14 | Lùi cả lớp đếm 1 thay `1 + n` | `fallback_layer_with_blur_counts_one_plus_n` |
| PB-15 | H-B bỏ bước đầu thay bước cuối | `effect_ladder_fixed_budgets` (dòng 532.479) |
| PB-16 | H-B không đặt lại `k = 0` sau khi bỏ bước | `effect_ladder_fixed_budgets` (dòng 532.479: được `k = 3`, degraded 2 thay 0) |
| PB-17 | `effects_degraded` đếm `k` thay số bậc thật | `effect_ladder_fixed_budgets` (dòng 550.000: 6 thay 5) |
| PB-18 | `T` tính theo `reach` của bậc hiện tại | `effect_target_stable_across_levels` |
| PB-19 | Màu bóng không nhân alpha (thẳng) | `dropshadow_color_alpha_premultiplied` |
| PB-20 | `Merge` bỏ hệ số `(1 − a_Cm)` | G-B2 cảnh bóng dưới nội dung nửa trong suốt |
| PB-21 | Làm tròn `offset` về pixel | `dropshadow_fractional_offset` |
| PB-22 | `with_effects` không kẹp lại | `with_effects_stores_clamped`, `damage_effect_layer_unchanged_copy_only` (σ NaN gán thẳng) |
| PB-23 | Hạ/bỏ bước vì ngân sách không góp `layer_budget_fallbacks` | `retained_effect_degrade_toggle_full` |
| PB-24 | `U_k` không gồm `EffectTransient` | `u_k_includes_effect_transient`, `x18_blur_*` |
| PB-25 | `E*` không bỏ `DropShadow` alpha 0 | `identity_effects_not_counted` (lề và `effect_passes`) |
| PB-26 | `content_bounds` của cha không nở theo lớp con | `nested_child_shadow_not_cut`, `content_bounds_includes_child_effect_insets` |
| PB-27 | Stride ô uniform = `min_uniform_buffer_offset_alignment` (không làm tròn `SIZE` lên) | `uniform_slots_do_not_overlap` (A.7 (4): 3.674 / 3.874 ô đọc lại sai ở một khối), `effect_uniform_slots_multi_layer` |
| PB-28 | H-B bỏ byte uniform khỏi `kiểm` (`Demand::instance` = 0) | `effect_ladder_counts_uniform_bytes` |
| PB-29 | `with_effects` không từ chối màu không hữu hạn (nhận NaN, `±∞`) | `with_effects_rejects_non_finite_color`; `damage_effect_nonfinite_inputs_stable` (ii): màu NaN vào lớp, khung 2 thành DM2 |
| PB-30 | `E*` chỉ bỏ `DropShadow` alpha `== 0` (không bỏ alpha âm) | `effect_chain_identity_dropped` (ca alpha `−0,5`: lề và `effect_passes` khác 0) |
| PB-31 | Nguồn bóng của `DropShadow` đầu là `α(cur)` không mặt nạ (`Merge` bóng sắc, `H`/`Down` bóng mờ), `Cm` vẫn nhân `M` | `dropshadow_content_outside_shape_masked` (bóng sắc: `Ã` = 1/2 ở cột `x = 24`, 1 ở `x ∈ [25, 32)`, thay 0; bóng mờ: `Ã > 0` ở cột của nội dung ngoài hình, thay 0) |

### 6.6 Adapter

llvmpipe trên home1 và CI ubuntu: mọi test GPU. CI windows: adapter của job `check` (chưa xác nhận là adapter nào; không
giả định). RTX của chủ dự án qua `gpu-run` (nợ #116, đường đo #177): số ms N-B1–N-B3, ĐO-SIGMA, ĐO-OOM. Thiếu adapter cục
bộ ⇒ `SKIPPED`, không phải qua; CI đặt `MACON_REQUIRE_GPU=1`.

### 6.7 Điều kiện nghiệm thu

1. G-B1, G-B2, A/B, ngẫu nhiên CPU và GPU, kit đột biến (≥ 15 bắt, mỗi đột biến không bắt có giải thích) đều xanh.
2. X1 (phần hai kiểu), X2 (5 bộ lọc công khai + bốn ca thẻ), X3, X4 (hai hàng), X7 (phần hiệu ứng), X10, X13, X14, X15
   (b)(c) với lớp `Blur`, X18 ca `Blur` (ADR 8.2: không có thì không nghiệm thu).
3. ĐO-OOM có số cho blur (8.1) và `α` đã chốt chính thức trên số đó (Q-B7: 0,75 tạm thời tới lúc chốt); không tạo
   được OOM thật ⇒ "không coi là đạt" (WP-LAYER R-4).
4. N-B5, N-B6 (tất định) bằng mô hình; N-B4, N-B8 trên home1 có kết luận; N-B1–N-B3 trên RTX có kết luận hoặc ghi "CHƯA ĐỦ
   DỮ LIỆU" kèm issue #116.
5. ĐO-B3 có bảng số; PM quyết trên bảng đó có mở bằng chứng (1) của Q10 (`Rgba16Float`) không.
6. `SDK.md`, `RELEASE_NOTES.md`, CODEMAP cập nhật ở `bl9`; `check_user_docs.py` xanh.

## 7. Ngân sách hiệu năng

### 7.1 Ngân sách (số đo: chưa đo; số mô hình: tính)

| # | Hạng mục | Ngân sách / tiêu chí | Nguồn số | Đo ở đâu |
|---|---|---|---|---|
| N-B1 | GPU, lớp phủ cả đích, `Blur` σ ≤ 8 px (`d = 1`): S-FS4, S-FS8 trừ S-0 | ≤ 0,6 ms ở 1080p, ≤ 1,0 ms ở 1440p | `ENGINE-FX-PLAN.md:141` | RTX, chưa đo: cần RTX (#116) |
| N-B2 | GPU, `Blur` 8 < σ ≤ 64 px: S-FS16, S-FS32, S-FS64 trừ S-0 | ≤ 0,5 ms ở 1080p, ≤ 0,9 ms ở 1440p | như trên | RTX, chưa đo: cần RTX |
| N-B3 | GPU, `DropShadow` chữ σ 4 dp: S-DS trừ S-DS-0 | ≤ 0,1 ms | như trên | RTX, chưa đo: cần RTX |
| N-B4 | CPU: `encode_ns` của S-FS8 so S-0; µs lập kế hoạch thuần (`effect_chain_bounds` + H-B + dựng pass) mỗi lớp | Báo số ở `bl5`; PM chốt trần trước `bl14` (như Q-L8); không đặt số trước khi có đo | — | home1, chưa đo: cần home1 |
| N-B5 | Bộ nhớ đỉnh của lớp (C + `EffectTransient`) | **Bằng mô hình P-B** (tất định, CI; Q-B11). 1080p: S-FS4 18.157.568 B; S-FS8 18.966.528 B; S-FS16 15.475.200 B; S-FS32 13.592.448 B; S-FS64 16.506.336 B; S-DS 405.504 B. 1440p: S-FS8 32.636.928 B; S-FS64 25.403.136 B | tính, A.2b, A.2d | CI (bộ đếm) |
| N-B6 | Số pass hiệu ứng | **Bằng P-B:** S-FS4, S-FS8: 2; S-FS16, S-FS32, S-FS64: 4; S-DS: 3 | 3.5 | CI (bộ đếm) |
| N-B7 | Lần đọc texel mỗi pixel đích (mô hình) | Chỉ báo; so với ms đo ở RTX để hiệu chỉnh mô hình chi phí | tính, A.3 | — |
| N-B8 | Thời gian thêm vào `cargo test --workspace` (llvmpipe home1) của test GPU của WP | Báo số mỗi bước GPU; PM chốt trần sau `bl6` | — | home1, chưa đo: cần home1 |
| N-B9 | ĐO-SIGMA (ADR 8.1, Q17): ms theo σ_px ∈ {64, 96, 128, 192, 256} ở `d = 8`, lớp phủ cả đích 1080p | Bảng số; chủ dự án chốt `MAX_BLUR_SIGMA_PX` (giữ 256 hoặc hạ) | — | RTX, chưa đo: cần RTX |
| ĐO-OOM | Hạ `B_eff` sau OOM thật có lớp `Blur`, `α` ∈ {0,5; 0,75; 0,9} | Bảng số theo ADR 8.1; dùng để chốt chính thức `α` (Q-B7: 0,75 tạm thời tới lúc đó) | — | RTX, chưa đo: cần RTX (#114) |

- **So với số của ADR (mục 6):** ADR ghi `d = 1` 15,82 MiB ở 1080p (hai target cỡ đích). Thiết kế: S-FS8 18,09 MiB
  (hai target cỡ `T`, `T` lớn hơn đích 14,33 % vì lề `reach` 43 px và căn lưới); S-FS64 (`d = 8`) 15,74 MiB, gần gấp đôi
  `C` cỡ đích vì `T` lớn hơn đích 92,98 % (lề 267 px). σ 256 px: 49,72 MiB (`T` +509,57 %). Byte hiệu ứng riêng (không
  `C`): S-FS8 9,04 MiB; S-FS16 4,92; S-FS32 1,44; S-FS64 0,48 MiB (A.2b).
- **Byte uniform** (ngoài N-B5, vì không phải target; vào ngân sách qua `Demand::instance`, 3.6; tính, A.7 (6)): S-FS4,
  S-FS8 1.536 B; S-FS16, S-FS32, S-FS64 3.072 B; S-DS 2.304 B (768 B mỗi pass).
- **`DropShadow` phủ cả đích** (trường hợp xấu, A.2c): σ 8 px, offset (0, 4): `T` 2.016 × 1.160, đỉnh lớp 28.062.720 B
  (26,76 MiB); σ 16 px, offset (0, 8), `d = 2`: 25.459.200 B (24,28 MiB).
- **Chi phí đọc** (A.3, nhân chính xác): σ 1 px 18 lần đọc/px; 4 px 66; 8 px 130 (269,57 M lần đọc mỗi khung 1080p; mô
  hình mẹo song tuyến của kế hoạch FX: 50); 12 px (`d = 2`) 29,5; 16 px 37,5; 24 px (`d = 4`) 11,125; 48 px (`d = 8`)
  6,531; 64 px 7,031; 128 px 9,031; 256 px 13,031. Đỉnh chi phí ở σ 8 px (`d = 1` lớn nhất): đó là ca của N-B1 và rủi ro
  R-B2.
- Số trên llvmpipe không phải số ms GPU thật; N-B1–N-B3 không nghiệm thu trên home1.

### 7.2 Cảnh đo

- **S-FSσ** (σ ∈ {4, 8, 16, 32, 64} px): đích 1920 × 1080 (và 2560 × 1440), scale 1. Một lớp `o = 0,5` không hình phủ đúng
  đích, chứa nền đục phủ đích, 200 rect nhỏ lưới đều và một dòng chữ; `Blur` σ. Pass: nội dung 1, hiệu ứng 2 hoặc 4, gốc 1
  ⇒ ≤ 6 pass, dưới `MAX_TIMED_PASSES = 16` (C-B9).
- **S-0:** như S-FS, không hiệu ứng (lớp `o = 0,5` vẫn có target). Hiệu S-FSσ − S-0 là chi phí hiệu ứng (gồm phần `T` lớn
  hơn đích).
- **S-FS-thẳng** (`bl0`): cùng nội dung đặt thẳng, không lớp (baseline, biến thiên).
- **S-DS:** cửa sổ 1280 × 720, scale 1, một dòng chữ 320 × 24 dp đặt tại gốc (bội 8) trong lớp `o = 1` với
  `DropShadow` offset (0, 2) dp, σ 4 dp, màu đen alpha 0,4: `reach` 27, `ins` (27, 25, 27, 29), `T` 384 × 88, ba target
  cỡ `T` (C, X, Z) 405.504 B, 3 pass hiệu ứng (A.2d). **S-DS-0:** cùng chữ đặt thẳng.
- **ĐO-SIGMA:** như S-FS ở σ ∈ {64, 96, 128, 192, 256} px.

### 7.3 Quy tắc đo (đăng ký trước khi đo; dùng lại WP-LAYER 7.3 / WP-MSAA 7.3)

- ABBA 24 vòng, `NOISE = 0,03`, `LOAD = 1,0`, cột `tải_ngoài`; ngân sách so trên trung vị các vòng sạch; "đủ phân giải"
  như WP-LAYER; ba kết luận KHÔNG ĐẠT / ĐẠT / CHƯA ĐỦ DỮ LIỆU, kết luận chung là mức xấu nhất.
- Bộ đo có `KEYS` và `CROSS_RULES` từ đầu (bài học WP-PATH b9). Khoá thêm của WP này: `scene` (tên cảnh 7.2, nếu bộ đo
  `L-b13` chưa có), `sigma_px`, `d`, `effect_passes`, `effects_degraded`, `effects_skipped`, `transient_peak_bytes`,
  `gpu_passes_untimed`. Ràng buộc chéo **chung** cho mọi khung đo, cả cảnh hiệu ứng lẫn cảnh đối chứng của ABBA:
  `gpu_passes_untimed == 0` (C-B9); `effects_degraded == 0` và `effects_skipped == 0` (khung hạ/lùi đo cảnh khác).
- Ràng buộc chéo **theo cảnh** (bảng dưới; tra theo `scene`). Mọi cảnh chạy `Msaa::Off` (mặc định), không viewport,
  không path, nên `transient_peak_bytes` chỉ gồm target lớp và `EffectTransient`; `R` không tính (`profile.rs:351`). Cảnh
  đối chứng không có tham số hiệu ứng: `sigma_px` và `d` để trống, ràng buộc `d = d_σ(sigma_px)` chỉ áp cho cảnh hiệu ứng.

  | Cảnh | Vai trong ABBA | `sigma_px`; `d` | `effect_passes` | `transient_peak_bytes` |
  |---|---|---|---|---|
  | S-FSσ (1080p, 1440p), ĐO-SIGMA | hiệu ứng, cặp với S-0 | σ; `d_σ(σ)` | P-B (N-B6): 2 khi `d = 1`, 4 khi `d > 1` | "đỉnh lớp" A.2b đúng σ và độ phân giải (N-B5 là tập con; ĐO-SIGMA σ 96, 192 có hàng ở A.2b) |
  | S-0 (cùng độ phân giải) | đối chứng của S-FSσ, ĐO-SIGMA | trống; trống | 0 | một target `T_L` = đích (WP-LAYER 3.7; nội dung có nền phủ đích, không lề hiệu ứng): 8.294.400 B ở 1080p, 14.745.600 B ở 1440p |
  | S-DS | hiệu ứng, cặp với S-DS-0 | 4 (4 dp, scale 1); 1 | 3 (N-B6) | 405.504 B (N-B5, A.2d) |
  | S-DS-0 | đối chứng của S-DS | trống; trống | 0 | 0 (không lớp, không viewport, không attachment) |
  | S-FS-thẳng | baseline `bl0`, không vào hiệu ABBA | trống; trống | 0 | 0 |

- Test của bộ đo (`bl14`, `test_parse.py`): mỗi ràng buộc chung và mỗi ô của bảng có một đột biến làm lượt đo bị từ chối
  (vd. khung S-0 mang `effect_passes = 2` hoặc byte của S-FS8; khung S-FS8 mang `effect_passes = 0` hoặc
  8.294.400 B); thêm `test_abba_fs_pair_accepted` (lượt S-FS8/S-0 đúng bảng, cả hai vế, được nhận),
  `test_abba_ds_pair_accepted` (S-DS/S-DS-0) và `test_unknown_scene_rejected` (khung có `scene` không có hàng trong bảng).
  Vi phạm ⇒ lượt đo vô hiệu.
- Đổi quy tắc sau khi thấy số ⇒ lượt đo vô hiệu, đăng ký lại, đo lại.

## 8. Rủi ro, câu hỏi, chưa kiểm, nợ

### 8.1 Rủi ro

| # | Rủi ro | Giảm |
|---|---|---|
| R-B1 | WP-LAYER đổi tên, móc hay thiết kế khi cài (kế hoạch này dựa trên kế hoạch, C-B19) | `bl0` và đầu mỗi bước đối chiếu; sửa kế hoạch trong cùng PR |
| R-B2 | Nhân chính xác tốn 130 lần đọc/px ở σ 8 px (gấp 2,6 lần mô hình FX), N-B1 có thể trượt trên RTX | Đo ở `bl14`; nếu trượt, mẹo song tuyến (phương án bị bác ở Q-B4) sau cùng cổng G-B2 (cần mô hình khoảng cho trọng số lọc phần cứng: chưa có) hoặc hạ trần `σ/d` từ 8 xuống 4 (đổi ADR) |
| R-B3 | Alpha 8 bit tuyến tính làm bóng/mờ tối có bậc thô (khoảng rộng 22 mã ở đen/trắng, A.4) ⇒ dải màu thấy được | ĐO-B3 báo; bằng chứng (1) của Q10 nếu thấy; không đổi định dạng trong WP này |
| R-B4 | Test GPU σ lớn chậm trên llvmpipe (`K` tới 128) | `T` ≤ 256 × 256 ở ngẫu nhiên; σ lớn chỉ ở vài cảnh cố định; N-B8 |
| R-B5 | `textureLoad` ngoài biên khác nhau giữa adapter | Kiểm biên tường minh (3.7), PB-9 |
| R-B6 | Hạ/bỏ bước vì ngân sách kéo dài ⇒ mọi khung vẽ toàn khung (DM-B DM3, như R-D D5) | Chấp nhận như WP-LAYER; QĐ-15 phục hồi; ghi trong SDK |
| R-B7 | σ lớn làm `T` rất lớn (1080p σ 256 px: 49,72 MiB một lớp; có thể `TooLarge` ở đích lớn) | ĐO-SIGMA, Q17 hạ `MAX_BLUR_SIGMA_PX` nếu cần; lùi có tài liệu; N-6 |
| R-B8 | `ε_q` kênh alpha khác kênh màu ⇒ khoảng G-B2 sai | `bl0` đọc số `L-b0`, chạy lại A.4 trước `bl5` |
| R-B9 | Ba bước L khó review | Tách theo yêu cầu reviewer; review độc lập thứ hai cho bước L (5.2) |
| R-B10 | Giới hạn thật khác số của kế hoạch: engine đổi sang xin giới hạn của adapter (alignment nhỏ hơn ⇒ stride 640 B), adapter hay trình duyệt có alignment khác 256, hoặc `L-b5` đổi biểu diễn hình làm `SIZE` khác 624 | Stride và `S_c` tính từ `device.limits()` và hằng `SIZE` lúc chạy, không viết cứng 768; `uniform_slots_do_not_overlap` chạy alignment 32–256; `effect_uniform_size_matches_wgsl` bắt `SIZE` lệch WGSL; `bl0` in giới hạn adapter llvmpipe và CI windows; đổi `SIZE` thì chạy lại A.7 |
| R-B11 | Khung nhiều lớp hiệu ứng nhỏ: byte uniform (768 B/pass) lớn hơn byte target (lớp `DropShadow` sắc `T` 8 × 8: 512 B), số lớp chạy được giảm 2,5 lần so tính riêng target (A.7 (7)) | Chấp nhận: đúng ngân sách là ưu tiên; tách trọng số khỏi tham số pass (ô nhỏ hơn) là nợ N-11 |

### 8.2 Câu hỏi và quyết định (đã quyết hết, 2026-12-20)

Chủ dự án quyết Q-B3, Q-B7, Q-B11, Q-B15 (bản ghi quyết định 2026-12-20 của PM). Q-B1, Q-B2, Q-B4–Q-B6, Q-B8–Q-B10,
Q-B12–Q-B14 chủ dự án không nêu: PM quyết theo cột khuyến nghị, ghi "PM quyết 2026-12-20". Các cột "Câu hỏi" tới "Hệ
quả nếu không" giữ chữ lúc hỏi (trừ chỗ trỏ "N-10" của Q-B15, nay là PR ADR riêng); thân kế hoạch đã sửa theo cột
"Quyết định".

| # | Câu hỏi | Khuyến nghị | Hệ quả nếu theo khuyến nghị | Hệ quả nếu không | Quyết định |
|---|---|---|---|---|---|
| Q-B1 | Bốn ca lỗi `Backdrop`/`Refraction` của X2 khi WP này không có hai biến thể đó (C-B1) | (a) Kiểm luật trên thẻ `EffectKind` nội bộ (`check_chain`), test thẻ ở `bl3`; ca công khai thêm ở WP-BACKDROP/WP-REFRACT | X2 phủ đủ luật ngay; `Effect` công khai chỉ hai biến thể, đúng ADR mục 9 | (b) công khai biến thể chưa vẽ: trái mục 9; (c) hoãn cả luật: WP sau phải viết lại `with_effects` | **PM quyết 2026-12-20 theo khuyến nghị:** (a); `check_chain` trên thẻ `EffectKind`, test thẻ ở `bl3` (3.1, C-B1) |
| Q-B2 | Cắt nhân `4σ` thay `3σ` (C-B2) | `⌈4σ'⌉` | G-B1 đạt Q4 mọi cảnh mô hình (max 2 mã); `reach` lớn hơn (σ 8 px: 43 thay 35); đọc 130 thay 98 mỗi px ở σ 8 px `d = 1` | `3σ`: Q4 trượt ở nội dung tối `d = 1` (max 8 mã ở σ 8 px), phải đổi Q4 | **PM quyết 2026-12-20 theo khuyến nghị:** `K = ⌈4σ'⌉` (3.3, C-B2) |
| Q-B3 | Cách áp Q4 (C-B3) | Q4 = cổng G-B1 trên thuật toán `f64`; cổng GPU = khoảng G-B2; lệch GPU–lý tưởng = số đo ĐO-B3 (như Q-L11) | Cổng chứng minh được trước khi có GPU; số lệch thật vẫn được báo | Đọc theo chữ (ảnh GPU ≤ 3/255 so lý tưởng): không chứng minh được với target 8 bit (khoảng 22 mã); test có thể đỏ dù cài đặt đúng | **Chủ dự án, 2026-12-20:** oracle CPU lý tưởng và oracle khoảng GPU độc lập. Tiêu chí Q4 áp cho thuật toán `f64` (G-B1); cổng GPU là khoảng (G-B2); lệch so lý tưởng chỉ đo (ĐO-B3), như Q-L11 của WP-LAYER (mục 0, 6.1, C-B3). ADR 0019 mục 6 và X13 ghi theo ở sửa 11 (PR riêng `docs/adr-blur-decisions`); `bl1` không merge trước PR đó (5.1 (4)) |
| Q-B4 | Lấy mẫu chính xác (`textureLoad`) hay mẹo song tuyến | Chính xác ở V1 | Mô hình khoảng chính xác, đột biến bắt được; chi phí đọc ~2 lần mẹo (R-B2); nợ N-1 | Mẹo: rẻ hơn, nhưng trọng số lọc phần cứng có độ chính xác riêng theo adapter, cần mô hình khoảng mới | **PM quyết 2026-12-20 theo khuyến nghị:** lấy mẫu chính xác (`textureLoad`) ở V1; mẹo song tuyến là nợ N-1 |
| Q-B5 | Golden blur | Không commit PNG: ảnh thuật toán tính lúc chạy, ghim sha256 (G-B4); PNG ghi ra `target/` để PM duyệt | Không chạm trần 100 KiB của golden CPU; PM duyệt ảnh từ artifact | Commit PNG: dải chuyển màu nén kém, có thể vượt trần (2.2) | **PM quyết 2026-12-20 theo khuyến nghị:** không commit PNG; ghim sha256 (G-B4); PNG ghi ra `target/` để PM duyệt |
| Q-B6 | Thời gian GPU theo nhóm (WP-RT1 Q-3) | Giữ nội bộ; chi phí blur đo bằng hiệu cảnh | Không thêm API; đo vẫn đủ cho N-B1–N-B3 | Công khai: thêm API cần ổn định, chưa có người dùng | **PM quyết 2026-12-20 theo khuyến nghị:** giữ nội bộ; chi phí blur đo bằng hiệu cảnh (7.3) |
| Q-B7 | Chốt `α` của `B_eff` (ADR `0019:843`) | Giữ 0,75 trừ khi ĐO-OOM (`bl11`) cho thấy 0,75 lặp OOM sau một lần hạ trong khi 0,5 không; chủ dự án chốt trên bảng số | Hằng chốt có số đo đi kèm | Chốt không số: trái 8.2 của ADR | **Chủ dự án, 2026-12-20:** `α = 0,75` **tạm thời**; chốt chính thức sau khi đo OOM thật (ĐO-OOM, `bl11`, RTX #114), trên bảng số đó. Chưa chốt chính thức thì chưa nghiệm thu (6.7 (3)) (3.8, 7.1) |
| Q-B8 | Chuỗi hiệu dụng bỏ `Blur` σ_px < 0,25 và `DropShadow` alpha `<= 0` (C-B17) | Đồng ý | Bước vô hình không tốn target, không lề, không đếm; lớp chỉ có bước đồng nhất làm phẳng được | Lề và pass cho bước vô hình; bộ đếm khó giải thích | **PM quyết 2026-12-20 theo khuyến nghị:** đồng ý (3.4, C-B17) |
| Q-B9 | Biên target: trong suốt ngoài `T` thay "kẹp cạnh" (C-B5) | Trong suốt (như CSS `filter: blur()`) | Ảnh không phụ thuộc clip tổ tiên (I-B5); PR tài liệu làm rõ QĐ-6 | Kẹp cạnh: màu mép kéo vào khi lớp bị clip cắt, ảnh đổi khi cuộn | **PM quyết 2026-12-20 theo khuyến nghị:** trong suốt ngoài `T`; chữ QĐ-6 của ADR làm rõ ở N-10 (C-B5) |
| Q-B10 | Lưới hạ mẫu neo theo lớp (gốc neo `a`, bội 8) | Đồng ý | Dịch nguyên pixel ⇒ ảnh dịch đúng (I-B8); `T` lớn hơn tối đa 7 px mỗi cạnh | Neo theo khung: ảnh `d > 1` đổi theo vị trí khi cuộn từng pixel (độ lớn chưa tính, 8.3) | **PM quyết 2026-12-20 theo khuyến nghị:** đồng ý (3.3) |
| Q-B11 | Tiêu chí bộ nhớ = đỉnh theo mô hình P-B (C-B4) | Đồng ý (như Q-L1) | S-FS8 1080p: 18,09 MiB so 15,82 MiB của ADR; ghi chênh lệch | Giữ số ADR: không đạt được với lề `reach` | **Chủ dự án, 2026-12-20:** chấp nhận mô hình bộ nhớ P-B, giữ nguyên hard budget: byte hiệu ứng qua đúng ngân sách hiện có (`kiểm`, 3.6), không nới; chênh lệch so số ADR ghi ở 7.1; chữ mục 6 của ADR làm rõ ở N-10 (3.8, C-B4, N-B5) |
| Q-B12 | Ước lượng 3 V (C-B20) | PM xem lại sau `bl0` | Ước lượng theo nhịp thật của WP-LAYER | — | **PM quyết 2026-12-20 theo khuyến nghị:** PM xem lại ước lượng sau `bl0` (C-B20) |
| Q-B13 | Phạm vi "cache" và thứ tự bỏ bước | (a) Không giữ kết quả qua khung (WP-FXCACHE); (b) H-B bỏ bước **cuối** | (a) `effects_cached` = 0 ở V1; (b) ảnh lùi là tiền tố của chuỗi, dễ đoán | (a) Kéo WP-FXCACHE vào; (b) bỏ bước tốn nhất: ảnh lùi khó đoán, thêm luật | **PM quyết 2026-12-20 theo khuyến nghị:** (a) không giữ kết quả qua khung; (b) H-B bỏ bước cuối (3.2, 3.6) |
| Q-B14 | `ColorMatrix`, `Noise`, X16 (C-B12) | Thuộc WP-GLASS | WP này hai biến thể; thêm biến thể là cộng thêm (`#[non_exhaustive]`) | Mở phạm vi trái chỉ đạo 2026-12-20 | **PM quyết 2026-12-20 theo khuyến nghị:** `ColorMatrix`, `Noise`, X16 thuộc WP-GLASS (3.2, C-B12) |
| Q-B15 | Màu `DropShadow` có kênh không hữu hạn (C-B22): ADR QĐ-9 bảng 1 nói "kẹp, không lỗi" cho số trong tham số nhưng không nêu màu | (a) `with_effects` trả `InvalidEffect` (như màu stop gradient, `graphics/gradient.rs:103`); hàm dựng giữ màu | I-B14 đứng: `==` của lớp phản xạ, DM1 không thành DM2; lỗi thấy ngay ở chỗ dựng; ADR cập nhật ở PR tài liệu riêng | (b) chuẩn hoá ở `with_effects` (NaN ⇒ 0 từng kênh, `±∞` ⇒ kẹp `[0, 1]`): không lỗi, đúng chữ bảng 1, nhưng kênh màu NaN thành 0 là một màu tuỳ tiện (màu không có giá trị trung tính), và `effects()` trả màu khác màu đã đưa; test giữ tên, kỳ vọng đổi sang "`effects()` bằng bản chuẩn hoá"; (c) giữ nguyên: lớp có màu NaN damage mỗi khung (lỗi của Codex r2) | **Chủ dự án, 2026-12-20:** (a). `with_effects` trả `InvalidEffect` nếu màu `DropShadow` chứa NaN hoặc `±∞`; hàm dựng giữ màu (3.1, C-B22, I-B14). Khác ADR 0019 QĐ-9 bảng 1 ("kẹp, không lỗi"): ADR cập nhật ở PR riêng `docs/adr-blur-decisions` (sửa 11); `bl3` không merge trước PR đó (5.1 (4)) |

### 8.3 Chưa kiểm

- `ε_q` kênh alpha (2.3); mọi bề rộng khoảng A.4 dùng 0,4 của kênh màu.
- Mọi số ms (N-B1–N-B4, N-B8, N-B9, ĐO-OOM): chưa có số đo nào, kể cả trên home1.
- Chi phí thật của nhân chính xác so mô hình đọc (A.3): mô hình đếm lần đọc, không mô hình cache texture.
- Mô hình phát hiện đột biến chỉ chạy PB-1..PB-5 (A.5) và PB-27 (A.7 (4)) trên mô hình CPU; trên GPU, và các PB còn
  lại (PB-6..PB-26, PB-28..PB-31), là dự đoán; PB-12, PB-31 chỉ có số tính tay cho ca bóng sắc (`bl6`).
- Số tính tay của `dropshadow_content_outside_shape_masked` giả định `M = clamp(d_px + 0,5, 0, 1)` của WP-LAYER 3.7 cho
  rect bán kính 0 (tâm texel cách cạnh nguyên 0,5 px: `M` = 1 trong, 0 ngoài; điểm trên cạnh: 1/2) và sai số `ε_M` của
  `L-b5` không làm đổi mã 8 bit của pixel kỳ vọng bằng nền; `L-b5` chưa có mã.
- Tên và móc WP-LAYER (`kiểm`, `DENY_LAYER_TARGETS`, `layer_budget_fallbacks`, `content_bounds`, `decide`, `EPS_Q`,
  `L-b11` hạ tầng ngẫu nhiên): là kế hoạch, chưa có mã (C-B19; lúc đó `main` mới có `L-b2`). Chỗ dự trữ `effects` của `L-b2` có
  trên `main` (`display_list/layer.rs`: `Option<Arc<[EffectSlot]>>`); `bl3` thay bằng `Option<Arc<[Effect]>>` (11.3).
- Giới hạn hiệu lực bằng `Limits::default()`: suy ra từ mã (2.1), chưa in `device.limits()` trên llvmpipe home1 và adapter
  CI windows (`bl0`). Alignment thật của adapter và của trình duyệt (web) chưa đọc; kế hoạch không dựa vào chúng (R-B10).
- Bố trí U-B (`SIZE` 624, offset từng trường, A.7 (1)) tính theo luật WGSL, chưa qua naga/wgpu: kiểm ở `bl5`
  (`effect_uniform_size_matches_wgsl`). Test đó dựa vào việc wgpu từ chối pipeline khi `min_binding_size` nhỏ hơn cỡ
  struct trong shader: suy ra, chưa kiểm trên wgpu 31.0.1.
- Biểu diễn hình của mặt nạ (`mask_rect`, `mask_radii`) giả định theo WP-LAYER 3.7 ("SDF hộp bo góc"); `L-b5` chưa có mã.
- `queue.write_buffer` của khối uniform lớn (tới 256 MiB một khối) chưa đo thời gian CPU; ca thật vài nghìn pass là vài MB.
- Dịch nguyên pixel cho cùng byte trên GPU (I-B8): suy ra từ phép tính giống nhau theo toạ độ tương đối, kiểm ở `bl5`.
- `content_bounds` nhận biên đã nở của lớp con: phụ thuộc cách `L-b3` cài lượt biên.
- `size_of::<Primitive>()` sau khi `effects` có kiểu thật (`bl0`, `bl3`).
- "Lý tưởng" của G-B1 là Gaussian rời rạc lấy mẫu (A.4 `blur_ideal`), không phải Gaussian liên tục tích phân trên pixel;
  chưa hỏi chủ dự án Q4 nói nghĩa nào (Q-B3 không phân định điểm này). Ở σ ≥ 1 px hai nghĩa gần nhau; ở σ 0,25–1 px
  khác rõ (chưa tính độ lớn).
- Độ lớn thay đổi ảnh `d > 1` khi neo lưới theo khung và cuộn từng pixel (lý do của Q-B10): chưa tính.
- A.2c, A.2d dùng `T` theo 3.4 với `KD` cho trước; cảnh thật có `KD` từ cửa sổ, cần khẳng định lại ở `bl4`.
- Màu `DropShadow` hữu hạn ngoài `[0, 1]` (alpha `> 1`, kênh âm) giữ nguyên như `BoxShadow` (C-B22): ảnh `Merge` khi đó
  chưa có mô hình (A.4 chỉ dùng màu trong `[0, 1]`), không có cổng G-B2; kế hoạch không chốt có kẹp lúc vẽ hay không.
- Q-B15 đã quyết (chủ dự án 2026-12-20), nhưng chữ ADR 0019 QĐ-9 bảng 1 trên `main` vẫn là "kẹp, không lỗi" tới khi PR
  `docs/adr-blur-decisions` (sửa 11) merge; `bl3` chờ PR đó (5.1 (4)).

### 8.4 Nợ kỹ thuật sau V1 (mỗi khoản một issue)

Chỉ đạo 2026-12-20: không bỏ nợ sau merge. Khoản chưa có issue được nêu để PM tạo (kế hoạch này không tạo issue).

| Khoản | Nguồn | Issue |
|---|---|---|
| N-1 Mẹo lấy mẫu song tuyến cho `H`/`V` (giảm ~nửa lần đọc) cùng mô hình khoảng cho trọng số lọc phần cứng | Q-B4, R-B2 | chưa có: PM tạo |
| N-2 Số ms GPU RTX (N-B1–N-B3, ĐO-SIGMA) và đường đo RTX 5060 | 6.6, 7.1 | #116, #177 |
| N-3 Target một kênh cho ảnh alpha của `DropShadow` (cần đổi K7) | C-B7 | chưa có: PM tạo |
| N-4 Dùng chung target giữa lớp (khoảng sống rời, `Lifetimes::span`, K12) | C-B8 | #174 (cùng hướng tái sử dụng target) |
| N-5 Gộp `Up` của bước cuối vào ghép | C-B14 | chưa có: PM tạo |
| N-6 Trần bậc hạ theo σ (σ nhỏ không hạ tới `d = 8`; `reach` theo trần đó), cần sửa ADR QĐ-12 | C-B6 | chưa có: PM tạo |
| N-7 Số đo nghiệm thu ĐO-OOM blur, `α` | 6.7 (3) | #114 |
| N-8 Web: chạy trên trình duyệt, thứ tự kết quả đảo của X15/X18 cho lớp hiệu ứng | 3.12 | chưa có: PM tạo (hoặc ghi vào E-W1b) |
| N-9 `MAX_TIMED_PASSES = 16` giới hạn cảnh đo nhiều lớp hiệu ứng | C-B9 | chưa có: PM tạo |
| N-10 PR tài liệu làm rõ ADR 0019: QĐ-6 "kẹp cạnh" (Q-B9), mục 6 số bộ nhớ (Q-B11), ví dụ QĐ-12 với `reach` thật, X18 "F/4" (C-B10). QĐ-9 bảng 1 màu không hữu hạn ⇒ `InvalidEffect` (Q-B15) và cách áp Q4 (Q-B3) không còn ở đây: PR riêng `docs/adr-blur-decisions` (sửa 11) | C-B4, C-B5, C-B10 | chưa có: PM tạo |
| N-11 Ô uniform nhỏ hơn: trọng số theo `(σ', K)` ở buffer riêng, ô pass chỉ giữ tham số 96 B (stride 256 thay 768 ở alignment 256, R-B11) | R-B11, 3.7 | chưa có: PM tạo |

## 9. WP sau cần gì từ WP-BLUR

- **WP-BACKDROP:** `check_chain` (chỉ thêm biến thể và `kind()`), `gpu/effect.wgsl` (`fs_down`, `fs_blur`, `fs_up`), bảng
  hằng 3.3 và `reach` (vùng thu `hình ⊕ reach(σ_b)`), H-B (thêm bậc hạ backdrop trước bộ lọc nội dung theo `0019:246`),
  `EffectTransient`. Kẹp cạnh của backdrop là biến thể đọc riêng (Q-B9). Màu của biến thể mới (`tint`, `fallback` của
  `BackdropFilter`): **WP-BACKDROP quyết**, không thuộc Q-B15 (chỉ màu `DropShadow`). Đề xuất của kế hoạch này: qua cùng
  phép kiểm màu của `with_effects` (C-B22), vì ADR 4.4 hiện chỉ ép alpha `fallback` về 1 và kẹp RGB (giá trị kẹp chưa
  chốt), mà kênh RGB NaN còn lại thì làm hỏng `==` của lớp.
- **WP-GLASS:** `ColorMatrix`, `Noise` gộp vào pass ghép (pass ghép của WP này là blit; cần pipeline ghép riêng), X16.
- **WP-REFRACT:** `effect_chain_bounds` (cộng `Δmax` trong hàm, `0019:345`).
- **WP-FXCACHE:** `T` và lá damage độc lập bậc (I-B6), tham số đã kẹp trong `==` (khoá; I-B14 bảo đảm không NaN). Khoá
  băm (nếu cần `Hash`) phải chuẩn hoá `−0,0` về `0,0` trước khi lấy bit, vì `==` coi hai giá trị bằng nhau.
- **E-D3b:** lớp hiệu ứng vẽ lại cả `T ∩ KD`; chạy lại P == F == D của `bl9`.
- **E-W1b:** X15 (d), X18 (6) với lớp hiệu ứng (N-8).

## 10. Lịch sử

- 2026-12-20: bản đầu (blur-plan), nhánh `docs/wp-blur-plan` từ `da2aff4`. Chỉ tài liệu. Mô hình Python ở phụ lục A chạy
  cục bộ; một lỗi của chính mô hình (khoảng của A.4 còn cứng nhân `3σ` trong khi thuật toán dùng `CUT`, cho số sai "lý
  tưởng ngoài khoảng tới 7 mã" ở nhân `4σ`) đã sửa trước khi lấy số; số trong tệp là số sau sửa. Mô hình bộ nhớ A.2c bản
  nháp tính `T` của `DropShadow` bằng lề `(r, r, r, r + dy)` thay công thức 3.4; đã sửa (đỉnh 26,76 MiB thay 27,13 MiB).
- 2026-12-20 (blurplan-fix1, Codex review r1, mục chặn): ô uniform mỗi pass cách đúng `min_uniform_buffer_offset_alignment`
  (256 B) trong khi riêng trọng số đã 528 B ⇒ ô chồng nhau. Sửa: bố trí U-B (3.7, `SIZE` 624 B, stride
  `roundUp(alignment, SIZE)` = 768 B), khối theo `max_buffer_size`, byte uniform vào ngân sách qua `Demand::instance`
  (3.6, C-B21), I-B13, năm test (`bl4`, `bl5`), PB-27, PB-28, R-B10, R-B11, N-11, mô hình A.7. Rà cùng loại: giới hạn
  device do kế hoạch định "đọc trên llvmpipe" là `Limits::default()` theo mã (2.1, 2.3, 3.12, 8.3 sửa). A.1, A.2/A.3,
  A.4 (ba lần chạy màu), A.5, A.6 chạy lại cho đầu ra trùng nguyên văn (lần chạy `CUT=3` không chạy lại).
- 2026-12-20 (blurplan-fix2, Codex review r2, nên sửa): 3.1 nói màu "giữ nguyên" mà 3.10 khẳng định `==` của lớp ổn
  định và "NaN không thể làm DM1 thành DM2"; `Color` derive `PartialEq` với `f32` công khai nên màu NaN (cả alpha, mà
  bản trước coi là bước đồng nhất) làm lớp "đổi" mỗi khung. Sửa: `with_effects` từ chối màu có kênh không hữu hạn
  (C-B22, Q-B15, I-B14), hai test (`bl3`, `bl9`), ca thêm ở hai test `bl4`, PB-29, PB-30 (kit 30). Rà cùng loại trên
  mọi `f32` công khai: (1) alpha âm: bản trước chỉ bỏ alpha 0, mã `BoxShadow` bỏ `alpha <= 0` (`gpu/shadow.rs:204`):
  `E*` theo mã (3.4, C-B17, Q-B8); (2) `offset` hữu hạn lớn nhân `scale` tràn `±∞` lúc vẽ: kẹp `±2^14` px như
  `plan_shadow` (3.1); (3) σ NaN/`±∞`/âm: đã kẹp (C-B11), không đổi; (4) `−0,0` ở σ, offset, alpha: `==` coi bằng
  `0,0`, cùng ảnh, không cần chuẩn hoá; khoá băm tương lai phải chuẩn hoá (mục 9); (5) opacity, hình lớp: của WP-LAYER
  (kẹp, từ chối rect không hữu hạn), không đổi; (6) NaN trong **nội dung** lớp: hành vi `==` có sẵn
  (`display_list.rs:586`), ngoài phạm vi. Không số mô hình nào đổi (mô hình A.1–A.7 không dùng giá trị màu ngoài miền),
  không chạy lại.
- 2026-12-20 (blurplan-fix3, Codex review r3, nên sửa): bảng P-B ghi nguồn bóng là `α(cur)` (bóng sắc dịch, `H`/`Down`
  của bóng mờ) và 3.7 `Merge` ghi "bóng sắc: `α(cur)`", trong khi đoạn mặt nạ của 3.5 đòi nhân `M` cho cả alpha lẫn nội
  dung và PB-12 đòi nhân trước nội suy: cài theo bảng thì bóng lấy alpha của nội dung ngoài hình. Sửa: định nghĩa một
  lần `src = M·cur` ở bước đầu (3.5), `M(q)` nhân vào từng texel trước trung bình, chập, nội suy; nguồn bóng là
  `α(src)`; bảng P-B, đoạn mặt nạ, 3.7 (`fs_blur`/`fs_down` đọc `α`, `H`/`V`, `Down`, `Merge` với tổng song tuyến
  tường minh), chứng minh 3.4, 6.2 (b), PB-12 dẫn về định nghĩa đó. Thêm test `dropshadow_content_outside_shape_masked`
  (`bl6`, tính tay) và PB-31 (kit 31). Rà cùng loại (mô tả khác nhau của cùng công thức), sửa: (1) 3.7 `Down` "trung
  bình của `M·C` (hoặc `α`)" nhân `M` ở mọi bước và không nhân cho alpha; (2) 3.7 `H`/`V` đọc `src` không nói mặt nạ;
  (3) đoạn mặt nạ 3.5 ghi `Merge` của `DropShadow` mờ đọc "cả `α(C)` lẫn `C`" trong khi bảng cho nó đọc `Z`/`L1_d`;
  (4) chứng minh 3.4 "`C` … bằng 0" ngoài `V`, sai khi `C` có nội dung ngoài hình (đúng là `M·C`). Đã đối chiếu, khớp:
  `reach`, tầm theo bậc, lề `DropShadow`, `T`/`swap`, `d_σ`, `K`, công thức byte và số pass của P-B với A.1, A.2, A.6,
  A.7; toạ độ song tuyến của `Up`/`Merge` với A.1; lý tưởng 6σ của 6.1, 6.2 (a), A.4. Mô hình A.1–A.7 không có mặt nạ
  (vết của `DropShadow` không đổi khi nhân `M` từng điểm), không chạy lại.
- 2026-12-20 (blurplan-decisions): ghi quyết định. Chủ dự án chốt Q-B3 (oracle CPU lý tưởng và oracle khoảng GPU độc
  lập: Q4 áp cho thuật toán `f64` = G-B1, cổng GPU là khoảng = G-B2, lệch so lý tưởng chỉ đo = ĐO-B3), Q-B7 (`α = 0,75`
  tạm thời, chốt chính thức sau ĐO-OOM thật), Q-B11 (mô hình bộ nhớ P-B, giữ nguyên hard budget), Q-B15 (`with_effects`
  trả `InvalidEffect` khi màu `DropShadow` có NaN hoặc `±∞`; khác ADR 0019 QĐ-9 bảng 1, ADR sửa ở PR riêng
  `docs/adr-blur-decisions`, sửa 11, merge sau PR #182); PM quyết các câu còn lại theo khuyến nghị. Không mở rộng sang
  `Backdrop`/Glass, không bỏ nợ. Merge `origin/main` `887d975` (`L-b2`, PR #183, #185; không xung đột). Sửa: trạng thái
  đầu tệp, mục 0, C-B3, C-B4, C-B19, C-B20, C-B22, 2.1 (đoạn "Từ WP-LAYER"), 3.1, 3.8, `bl11`, 5.1 (điều kiện bắt đầu
  implementation, `bl2` làm ngay, `bl1`/`bl3` chờ PR ADR), 5.2 (giao việc: Codex `main` `bl2`, `bl3`; Phước `bl1`,
  `bl4`–`bl14`; `bl0` PM xếp lịch), 6.1, 6.3, 6.7 (3), ĐO-OOM, 8.2 (cột "Quyết định"), 8.3, N-10, mục 9 (WP-BACKDROP).
  Mâu thuẫn nội bộ tìm thấy khi rà và đã sửa: (a) 5.1 cho `bl2` chạy trước `bl0` (không cần WP-LAYER) nhưng 6.3 lấy gốc
  A/B của `bl2` từ `bl0`: `bl2` lấy gốc trên commit nền của chính PR; (b) sau merge `L-b2`, trạng thái, C-B19, 2.1 và
  8.3 còn ghi WP-LAYER "chưa có mã"; (c) N-10 còn giữ Q-B15 trong khi QĐ-9 bảng 1 nay sửa ở PR ADR riêng; (d) mục 9 ghi
  màu `tint`/`fallback` của `BackdropFilter` "qua cùng phép kiểm" như thể đã quyết, trong khi Q-B15 chỉ quyết màu
  `DropShadow` và ADR 4.4 ghi kẹp RGB: ghi lại là đề xuất, WP-BACKDROP quyết. Rà, không thấy mâu thuẫn: bảng 6.5 có 31
  dòng PB-1..PB-31, tiêu đề "dự kiến 31", mọi `PB-n` ≤ 31, `bl13` "PB-1..PB-31"; 15 bước `bl0`–`bl14`, cỡ 2 S (`bl0`,
  `bl3`), 10 M, 3 L (`bl1`, `bl5`, `bl6`) khớp tổng ở mục 5 và C-B20; Q-B1–Q-B15 đều có quyết định; mọi tham chiếu
  "5.1 (n)" và "6.7 (3)" trỏ đúng mục. Không đổi thiết kế, số mô hình hay tên test; không chạy lại phụ lục A.
- 2026-12-20 (blurplan-fix4, Codex review r4, ba điểm nên sửa): (1) 7.3 đòi `effect_passes` theo P-B và
  `transient_peak_bytes` = N-B5 ở mọi khung đo, nhưng cảnh đối chứng của ABBA (S-0, S-DS-0) không có hiệu ứng: tách ràng
  buộc chung (mọi khung) và bảng ràng buộc theo cảnh (cảnh đối chứng: `effect_passes = 0`; S-0 một target `T_L` = đích,
  8.294.400 B ở 1080p, 14.745.600 B ở 1440p; S-DS-0 và S-FS-thẳng 0 B; `sigma_px`, `d` trống), khoá `scene`, và ba test
  bộ đo ở `bl14` (`test_abba_fs_pair_accepted`, `test_abba_ds_pair_accepted`, `test_unknown_scene_rejected`). Rà thêm và
  sửa: N-B5 chỉ có số cho một tập con cảnh (không có S-FS4/16/32 ở 1440p, không có σ 96, 192 của ĐO-SIGMA), nên quy tắc
  cũ không định nghĩa được ở các cảnh đó: bảng mới lấy "đỉnh lớp" A.2b, và A.2b chạy lại thêm σ 96, 192 (cùng mã, các
  hàng cũ ra y nguyên). (2) I-B14 kết luận "hai lớp dựng từ cùng đầu vào thô bằng nhau", sai khi nội dung là hai `Arc`
  khác nhau chứa NaN (`LayerPrimitive::eq` so giá trị nội dung, `layer.rs:182` ở `887d975`): giới hạn bất biến vào
  `effects()`, nêu điều kiện cùng `Arc` nội dung; sửa 3.1, đoạn dưới bảng DM-B, `damage_effect_nonfinite_inputs_stable`
  (`bl9`: giữ một `Arc` nội dung qua hai khung), dòng nguồn đầu tệp (ngoại lệ "ở `887d975`"). (3) Ngày quyết định
  2026-12-21 sửa thành 2026-12-20 (ngày chủ dự án chốt) ở mọi chỗ, kể cả dòng blurplan-decisions; ADR 0019 sửa 11 sửa
  cùng ngày ở nhánh `docs/adr-blur-decisions`. Q-B và quyết định không đổi nội dung; không đổi số đột biến PB (31).
- 2026-12-20 (bl2, nhánh `feat/wp-blur-bl2` từ `origin/main` `2518887`): mã của bước `bl2` (mục 11.1). Kế hoạch sửa
  bằng văn bản ở "Ghi chú thực thi bl2" (11.1), không đổi thiết kế, số mô hình hay tên test.
- 2026-12-21: `bl1` (nhánh `feat/wp-blur-bl1` từ `2518887`), ghi chú thực thi bên dưới.

## 11. Kết quả thực thi

### 11.1 bl2: hàm thuần `gpu/blur_plan.rs`, biên chung `gpu/effect_bounds.rs`

**Đã làm.** `gpu/blur_plan.rs` (thuần, `pub(crate)`, chưa nối vào bộ vẽ): `MAX_BLUR_SIGMA_PX = 256`,
`KERNEL_CUT_SIGMAS = 4`, `DIVISORS`, `MAX_KERNEL_RADIUS = 128`, `sigma_px`, `is_identity`, `offset_px`, `base_divisor`
(`d_σ`), `level_divisor` (`d(k)`), `kernel_radius` (`K = ⌈4σ'⌉`), `kernel_weights`, `level_reach` (tầm theo bậc),
`reach`; mô hình vết `blur_plan/footprint.rs` (chỉ test, bản Rust của A.1). `gpu/effect_bounds.rs`: `Insets`,
`EffectStep { Blur, DropShadow, BoxShadowOuter, BoxShadowInner }`, `EffectBounds { paint, insets, outer }`,
`effect_chain_bounds`, `quad_pixels` (chuyển từ `gpu/layer_bounds.rs`, giữ nguyên thân); bóng của hình chuyển từ
`gpu/shadow.rs` (`reach_px`, `EffectBounds`, `effect_chain_bounds` cũ bị bỏ) sang `rect_shadow_bounds` (gọi
`effect_chain_bounds` với chuỗi một bước), giữ `⌈3σ⌉`. Nơi gọi: `gpu/draw.rs` (`add_shadowed_rect`),
`gpu/layer_bounds.rs` (`rect_bounds`). Không `pub` mới, không `unsafe`, không `#[ignore]`, không đổi Cargo/CI/golden.

**Ghi chú thực thi bl2 (kế hoạch so với mã thật; sửa bằng văn bản, có lý do).**

1. **Chữ ký.** Phác thảo ADR QĐ-12 có `effect_chain_bounds(base, shape, chain, scale)` (3.4 từng chép nguyên; đồng
   bộ về chữ ký thật ở blurbl2-fix1). Mã: `effect_chain_bounds(base, chain, scale)`, `base:
   Option<PixelBox>` (lớp có hình mà không nội dung có `base` rỗng, ADR "Vùng vào `base`"), **không** có `shape`:
   tham số đó chỉ dùng cho `paint ∪ hình` khi có `Backdrop` (WP-BACKDROP thêm, cùng chỗ với `backdrop_read`); thêm
   bây giờ là tham số chết. Lề của chuỗi vẫn tính được khi `base` rỗng (cần cho `SKD_fx`, 3.4).
2. **Bóng ngoài của hình là bước mang hình bóng đã mã hoá.** Hàng "Bóng ngoài của `RectPrimitive`" của QĐ-12
   (`R ∪ ((R + d) ⊕ e)`, `e = s + reach` phân số) không cho được quad **từng bit** như hôm nay nếu tính lại từ `R`
   (I-B1, test `box_shadow_bounds_unchanged`): quad cũ là `T ⊕ (⌈3σ⌉ + 1)` tính bằng `f32` trên hình bóng `T` mà
   `plan_shadow` đã tính chính xác trên lưới `2^-32` px. Nên `EffectStep::BoxShadowOuter { shadow: T, sigma_px }` mang
   `T` (nguồn duy nhất của hình bóng vẫn là `plan_shadow`), bước áp `R ∪ px(T ⊕ (⌈3σ⌉ + 1))`; `+1` là vòng khử răng
   cưa của quad như trước. Lề của bước đó không nguyên nên không vào `EffectBounds::insets` (chỉ gồm `Blur`,
   `DropShadow`, bóng trong); quad ở `EffectBounds::outer`, vùng ở `paint`. Damage của hình có bóng giữ phép cắt clip
   **từng quad** rồi hợp (`ShapeBounds::paint`, tên mới của `EffectBounds` cũ), vì hợp hộp bao rồi mới cắt clip cho
   biên khác khi một quad nằm ngoài clip.
3. **Bước `Blur`/`DropShadow` nhận tham số dp đã kẹp và `scale`** (chưa có `Effect`, bl3): `Blur { sigma }`,
   `DropShadow { offset, sigma }`; màu không vào biên (lọc alpha `<= 0` khỏi `E*` ở bl4). `offset_px` (3.1: kẹp
   `±2^14` px) tính tích trong `f64`, kẹp, rồi đổi `f32` một lần: biên và bước vẽ (bl6) phải dùng **cùng** giá trị
   `f32` này, vì `⌈r ∓ dx⌉` tính trên tích chính xác có thể nhỏ hơn 1 so với trên `dx` đã làm tròn `f32` mà GPU dùng.
4. **`blur_ref_kernel_independent_matches_plan`** (hàng `bl1`, "chạy ở `bl2`") chưa chạy: `graphics/blur_ref.rs` chưa
   có (khi viết ghi chú này bl1 chưa merge; 2026-12-23: đã viết, cùng PR bl3/bl4, 11.3). Test đó thuộc PR merge sau trong hai PR `bl1`, `bl2`. Thay thế tạm trong `bl2`:
   `blur_kernel_weights_sum_symmetric` so tỉ số `w_j / w_0` với `exp(−j²/(2σ'²))` tính độc lập và phương sai nhân.
5. **A.1 (3) bằng PRNG Rust.** `dropshadow_insets_cover_footprint` dùng xorshift64* seed cố định (không chép được
   `random.Random` của Python), scale 1, 2, 4 với tham số chọn để σ px `n/16`, offset px `m/8` chính xác; số tổ hợp khác
   9.768 của A.1 (test đòi > 15.000 và có ca chặt), 0 vi phạm. Lề còn được so với công thức nguyên độc lập
   `⌈(8r ∓ m)/8⌉⁺`.
6. **Trọng số ở σ' rất nhỏ.** Ở bậc ép thô (vd. σ 0,25 px, `d = 8`: σ' = 1/32) `K = ⌈4σ'⌉ = 1` nhưng `w_1 ∝ e^-512`
   về 0 trong `f32`: đúng công thức (không phải lỗi), nhân thành đồng nhất. Bậc đó chỉ tới khi H-B hạ σ nhỏ xuống
   `d = 8` (C-B6, N-6).
7. **N-B4 (chi phí CPU của `effect_chain_bounds`)**: **chưa đo** ở bl2 (không có bench trong PR); đo cả hàm thuần và
   trong khung ở `bl5`. Bảng 2.3 từng ghi mốc `bl2` cho phần hàm thuần; đồng bộ về `bl5` ở blurbl2-fix2 (codex r2).
8. **Miền của hàm theo bậc (blurbl2-fix1, codex r1).** `kernel_radius` chia cho `d` rồi ép `u32`: `σ 1, d 0` cho
   `u32::MAX` và `kernel_weights` cố cấp `2^32` phần tử; σ khổng lồ (vd. `f32::MAX`, `d = 1`) cũng vậy; `level_reach`
   tràn `3d/2 − 1` ở `d = 0`. Module không dùng `Result`/`Option` mà **kẹp** đầu vào (`sigma_px`, `offset_px`), nên
   `level_args` kẹp theo cùng phong cách: σ_px vào `[0, MAX_BLUR_SIGMA_PX]`, `d` vào `[1, MAX_DIVISOR]`, dùng ở
   `kernel_radius`, `kernel_weights`, `level_reach`. Trong miền không đổi gì (mọi test cũ giữ nguyên kỳ vọng); ngoài miền
   `K <= 1.024`. Test `blur_level_args_out_of_domain_are_clamped` (d = 0, d lớn, σ nhỏ nhất `f32::from_bits(1)`, `f32::MAX`,
   `±∞`, âm, NaN; bán kính kiểm trước trọng số để đột biến đỏ ở phép so, không ở lần cấp). **blurbl2-fix2 (codex r2):**
   kẹp đoạn `[1, 8]` vẫn để lọt `d = 3, 5, 6, 7`, không thuộc `DIVISORS` (3.3: `d ∈ {1, 2, 4, 8}`); kế hoạch không có
   bậc đó. Quy định: `d` thay bằng bậc **lớn nhất** của `DIVISORS` không vượt `max(d, 1)` (0, 1 ⇒ 1; 2, 3 ⇒ 2;
   4..=7 ⇒ 4; `>= 8` ⇒ 8): bậc mịn hơn, không bao giờ thô hơn bậc được xin (chỉ H-B chủ động hạ bậc); hai đầu trùng phép
   kẹp cũ; tầm ở bậc đã chiếu vẫn `<= reach(σ)` (`reach` phủ mọi bậc của `DIVISORS`), cận tầm ngoài miền nay 1.035.
   Test `blur_level_args_round_d_down_to_a_divisor` (mọi `d` trong `0..=9`, 15, 16, 17, 1.000, `u32::MAX − 1`,
   `u32::MAX`; σ px 0,25, 1,4375, 24, 256; `K`, tầm tính bằng số nguyên, trọng số bằng của bậc đã chiếu; ca tay σ 24 px
   phân biệt chiếu xuống với dùng thẳng `d` và với làm tròn lên). `DIVISORS` nay được `level_args` dùng ngoài test nên bỏ
   `allow(dead_code)` của nó (ghi chú 10).
9. **Tổ hợp bước của chuỗi (blurbl2-fix1, codex r1)**: quy định ở 3.4 (bóng của hình đứng đầu, mỗi loại tối đa một lần,
   rồi bộ lọc), kiểm bằng `debug_assert!` (phong cách bất biến nội bộ của `gpu`); test ở 3.4.
10. **`allow(dead_code)` (blurbl2-fix1, codex r1).** `#![cfg_attr(not(test), allow(dead_code))]` cấp module của
    `blur_plan.rs` và `effect_bounds.rs` bị bỏ; `#[cfg_attr(not(test), allow(dead_code))]` đặt riêng trên đúng các mục mà
    rustc báo chết ngoài test, kèm chú thích bước dùng: `DIVISORS` (tới blurbl2-fix2, ghi chú 8),
    `MAX_SIGMA_PER_LEVEL_PX`, `base_divisor`, `level_divisor` (thang H-B, bl4), `MAX_KERNEL_RADIUS`, `kernel_weights`
    (uniform của `fs_blur`, bl5),
    `Insets::swapped` (`SKD_fx`, `T`, bl4), biến thể `Blur`, `DropShadow`, `BoxShadowInner` (chuỗi `E*` của lớp, bl4).
    Nhóm "Hiệu ứng" của `tools/generate_codemap.py` sửa mô tả: biên bóng của hình đã nối vào bộ vẽ
    (`draw.rs` `add_shadowed_rect` gọi `rect_shadow_bounds`), blur trên lớp còn thuần CPU, chờ tích hợp.
11. **Lề `DropShadow` chính xác khi `dx` rất nhỏ (blurbl2-fix2, codex r2).** Mã cũ tính `⌈r + dx⌉` sau phép cộng `f64`:
    với `r = 19`, `dx = 2^-50` px, `19 + 2^-50` làm tròn về `19` (ulp của `f64` ở 19 là `2^-48`), lề 19 thay vì 20
    của công thức 3.4. Nay `r` (nguyên) cộng `⌈±dx⌉` trong số nguyên: `⌈r + x⌉ = r + ⌈x⌉` chính xác với mọi `x` hữu hạn,
    `⌈x⌉` của `f32` trong `±2^14` chính xác. Các chỗ `ceil`/`floor` khác của `blur_plan.rs`, `effect_bounds.rs` đã kiểm,
    không cùng lỗi: `kernel_radius` chỉ nhân, chia luỹ thừa 2 (chính xác); `⌈3σ⌉` của bóng hình là phép nhân `f32` giữ
    từng bit như trước bl2; `quad_pixels` làm tròn chính quad `f32` mà GPU rasterize. Test
    `dropshadow_insets_exact_near_integers`: offset px `±2^-50`, `±2^-30`, sát số nguyên `k ± 2^-F` (đúng `k ± 1 ulp` ở
    scale luỹ thừa 2), số nguyên; `r` 0, 19, lớn; scale 0,5, 1, 1,25, 1,5, 2, 3, 4; kỳ vọng tính bằng số học nhị phân
    chính xác trên số nguyên (tách bit của `f32`), không qua công thức của mã; 28 ca mà `r + dx` làm tròn trong `f64`.
    `dropshadow_insets_cover_footprint` thêm ca ngoài lưới `m/8` (ghi chú 5): offset px `m/1024` cực nhỏ (`±1`, `±2`) và
    sát số nguyên (`k·1024 ± 1`) so với vết ở mọi bậc; offset `2^-50` vượt sức vét cạn của `extents` nên chỉ test trên
    kiểm.

**A/B (I-B1).** Bước đổi đường vẽ (quad bóng trong `add_shadowed_rect`, biên trong `content_bounds`): (1)
`box_shadow_bounds_unchanged` (CPU, mọi job): 20.000 ca ngẫu nhiên, quad hình và quad bóng bằng **từng bit** công thức
trước bl2 (chép nguyên văn từ `gpu/shadow.rs` ở `2518887`), cùng `paint(clip)` ở ba clip. (2) `rt1_ab` hai cây trên
home1 (gốc: commit nền `2518887` của chính PR, 5.1 (5), 6.3; cây A là `git archive 2518887`, cây B là nhánh ở
`7e4f7f8`, cùng lượt, tuần tự, llvmpipe): `rt1_ab --ignored` ghi 82 tệp mỗi cây (81 `.rgba`, 1 `.err`), **82/82
sha256 bằng nhau** (`diff` hai danh sách rỗng). Cảnh lớp của WP-LAYER: chưa có cảnh nào ở `2518887` (WP-LAYER mới tới
`b3`, chưa vẽ lớp), nên không có gì để so. Vế bộ đếm: `rt1_ab` ở `2518887` chưa ghi `FrameStats` (WP-LAYER 6.3: bản
vá `<ca>.stats` commit ở `b4`), nên lượt thứ hai (cây B ở `dbdddd0`, mã như `1ddcd72` trừ một dòng comment) áp lên
**cả hai** cây một bản vá thăm dò không commit: hai closure ghi ảnh ghi thêm `<ca>.stats` = `{:#?}` của `FrameStats`
của đúng khung đó, đã đặt về `None`/0 tám trường không tất định của WP-LAYER 6.3 (`frame_ns`, `encode_ns`, `upload_ns`,
`acquire_ns`, `present_ns`, `present_interval_ns`, `gpu`, `gpu_samples_dropped`). Kết quả: 164 tệp mỗi cây (81
`.rgba`, 1 `.err`, 82 `.stats`), **164/164 sha256 bằng nhau**. Lượt đó chưa ghi `ResourceStats::diagnostics` sau ca
(vế còn thiếu của WP-LAYER 6.3, codex blurbl2 r1). (3) **Lượt thứ ba (blurbl2-fix1), đủ vế `diagnostics`:** không cần
mục `pub` mới: `OffscreenRenderer::resource_stats()` và `Context::resource_stats()` đã công khai. Bản vá thăm dò thứ hai
(không commit, chỉ sửa `tests/offscreen/rt1_ab.rs` của cây được vá; `.mut-bl2/stats_probe2.py`, chạy bởi
`.mut-bl2/ab2.sh`, ngoài repo) giữ nguyên bản vá của lượt (2) và nối vào cuối mỗi `<ca>.stats` dòng `diagnostics:` =
`{:#?}` của `ResourceStats::diagnostics` đọc ngay sau ca: 58 ca offscreen đọc `r.resource_stats()` sau `render` của ca
(bộ đếm cộng dồn theo renderer, như định nghĩa của `Diagnostics`); 24 khung headless đọc `ctx.resource_stats()` ở lần hẹn
giờ sau khung, cùng chỗ đọc `frame_stats`. Cây A là `git archive` của `origin/main` hiện tại `343906c` (khác `2518887`
chỉ ở tài liệu và `tools/generate_codemap.py`, `tools/test_generate_codemap.py`: không mã Rust nào khác), cây B là
nhánh ở `8562b1e` (mã cuối của fix1), cùng lượt, tuần tự, llvmpipe. Kết quả (`REMOTE_EXIT=0`): mỗi cây 164 tệp (81
`.rgba`, 1 `.err`, 82 `.stats`), cả 82 tệp `.stats` mỗi cây có dòng `diagnostics`, **164/164 sha256 bằng nhau**
(`AB2_IDENTICAL`; sha256 của danh sách `e204123f…f0e`). Giá trị không tầm thường: `glyphs_dropped` 191 ở 2 ca
(`flood_first`, `flood_then_profile`), `viewports_skipped` 2–8 ở 38 ca (viewport lồng, cỡ 0; cộng dồn), mọi trường khác 0
ở cả 82 ca. **Vế `diagnostics` của I-B1 đạt ở bl2.** bl2 không đổi mã đếm nào. Giới hạn: chỉ 4/82 ca có bóng
(`shadows: 4`), nên phần bóng dựa chủ yếu vào (1) và các test GPU bóng có sẵn (`offscreen/shadow_tests.rs`,
`offscreen/shadow_random_tests.rs`: so tham chiếu CPU có dung sai, không phải A/B từng byte; chạy trong gate trên
llvmpipe, xanh).

**Đột biến (home1, `.mut-bl2/run.py` ngoài repo: thay chuỗi, chạy `cargo test -p macon-engine --lib --
gpu::blur_plan gpu::effect_bounds gpu::shadow::tests`, khôi phục).** PB của 6.5 mà bl2 chạm: PB-1, PB-6, PB-7, PB-8;
X14 (d) (chỉ bước cuối, bỏ dịch, quên spread); cộng đột biến riêng của mã bl2. Bảng dưới là lượt chạy lại **cả kit**
ở blurbl2-fix2 (mã ở `64b28fb`, tên lượt `eng-blur-bl2-fix2-mut`, `REMOTE_EXIT=0`): kit 26 đột biến, gồm 23 của fix1
(chuỗi gốc của PB-8, X14 (d) bỏ dịch, M-d-clamp, M-k-sigma-clamp viết lại theo mã fix2, cùng phép đột biến) và 3 đột
biến mới cuối bảng cho mã fix2; lượt gốc (không đột biến) 33 test qua (31 của fix1 cộng 2 test mới), **26/26 đột biến
ĐỎ** (test fail, không phải lỗi biên dịch); cột "Bắt bởi" là danh sách test fail thật của lượt này. `M-ceil-after-add`
chỉ `dropshadow_insets_exact_near_integers` bắt: test vết (kể cả ca `m/1024` mới) không thấy lỗi làm tròn đó, đúng
nhận xét của codex r2. Lượt trước: fix1 (cây `8562b1e`, 23 đột biến, regex nhận cả dòng `- should panic ... FAILED`,
đều đỏ); lượt đầu (cây `7e4f7f8`, 18 đột biến, đều đỏ). Từ fix1: test mới bắt thêm ở nhiều hàng; `M-sigma-cap` chỉ còn
`blur_reach_table` bắt (không còn `effect_bounds_hand_cases`), vì `level_args` kẹp σ_px lần nữa trong `kernel_radius`
nên σ 320 px chưa kẹp vẫn cho `reach` 1.035; phép kẹp của `sigma_px` vẫn được kiểm trực tiếp
(`sigma_px(64, 5) == MAX_BLUR_SIGMA_PX`).

| Đột biến | Thay đổi | Bắt bởi |
|---|---|---|
| PB-1 | `KERNEL_CUT_SIGMAS` 4 → 3 | `blur_kernel_cut_4_sigma`, `blur_kernel_weights_sum_symmetric`, `blur_level_args_out_of_domain_are_clamped`, `blur_level_args_round_d_down_to_a_divisor`, `blur_reach_covers_every_level`, `blur_reach_table`, `dropshadow_insets_cover_footprint`, `dropshadow_insets_exact_near_integers`, `effect_bounds_hand_cases`, `effect_bounds_order_independent`, `effect_chain_mixes_shape_shadow_and_filters` |
| PB-6 | `reach = ⌈3σ_px⌉` | `blur_reach_covers_every_level`, `blur_reach_table`, `box_shadow_bounds_unchanged`, `dropshadow_insets_cover_footprint`, `dropshadow_insets_exact_near_integers`, `effect_bounds_hand_cases`, `effect_bounds_order_independent`, `effect_chain_mixes_shape_shadow_and_filters` |
| PB-7 | Lề chuỗi lấy max từng cạnh thay tổng | `effect_bounds_hand_cases`, `effect_bounds_order_independent`, `effect_chain_mixes_shape_shadow_and_filters` |
| PB-8 | Đổi dấu `dx`/`dy` trong lề `DropShadow` | `dropshadow_insets_cover_footprint`, `dropshadow_insets_exact_near_integers`, `effect_bounds_hand_cases`, `effect_bounds_order_independent`, `effect_chain_mixes_shape_shadow_and_filters` |
| X14 (d) chỉ bước cuối | Biên = `base` nới lề của bước cuối | `effect_bounds_hand_cases`, `effect_bounds_order_independent`, `effect_chain_mixes_shape_shadow_and_filters` |
| X14 (d) bỏ dịch | `dx = dy = 0` trong `DropShadow` | `dropshadow_insets_cover_footprint`, `dropshadow_insets_exact_near_integers`, `effect_bounds_hand_cases`, `effect_bounds_order_independent`, `effect_chain_mixes_shape_shadow_and_filters` |
| X14 (d) quên spread | Bóng ngoài bỏ `spread` (`plan_shadow`) | `effect_bounds_hand_cases`, `effect_chain_mixes_shape_shadow_and_filters` và 13 test `gpu::shadow::tests` (gồm `effect_chain_bounds_by_hand`, `shadow_instance_bytes_are_exact`, `plan_matches_the_exact_oracle_in_the_domain`) |
| M-dsigma | `d_σ`: `σ_px / d < 8` thay `<= 8` | `blur_kernel_cut_4_sigma` (ca `(8,0; d_σ 1)`, `(16,0; 2)`, `(32,0; 4)`) |
| M-norm | Chuẩn hoá chia `Σ_{j>=0} w_j` (thiếu nửa đối xứng) | `blur_kernel_weights_sum_symmetric`, `blur_level_args_out_of_domain_are_clamped` |
| M-sigma-d (PB-4 ở mức hàm) | Trọng số dùng σ_px thay σ' = σ_px / d | `blur_kernel_weights_sum_symmetric` |
| M-level | Tầm bậc `d > 1`: `d·K + 3d/2` (thừa 1) | `blur_level_args_out_of_domain_are_clamped`, `blur_level_args_round_d_down_to_a_divisor`, `blur_reach_covers_every_level`, `blur_reach_table`, `dropshadow_insets_cover_footprint`, `dropshadow_insets_exact_near_integers`, `effect_bounds_hand_cases`, `effect_bounds_order_independent`, `effect_chain_mixes_shape_shadow_and_filters` |
| M-identity | `reach` không về 0 dưới `SIGMA_IDENTITY_PX` | `blur_reach_table`, `dropshadow_insets_cover_footprint`, `dropshadow_insets_exact_near_integers`, `effect_bounds_hand_cases` |
| M-offset-clamp | `offset_px` không kẹp `±2^14` | `blur_reach_table`, `effect_bounds_hand_cases` |
| M-sigma-cap | `sigma_px` không kẹp 256 | `blur_reach_table` |
| M-box-4sigma | Bóng của hình nới `⌈4σ⌉` thay `⌈3σ⌉` | `box_shadow_bounds_unchanged`, `effect_bounds_hand_cases`, `effect_chain_mixes_shape_shadow_and_filters`, `effect_chain_bounds_by_hand` |
| M-box-blur-reach | Bóng của hình dùng `reach` của blur | `box_shadow_bounds_unchanged`, `effect_bounds_hand_cases`, `effect_chain_mixes_shape_shadow_and_filters`, `effect_chain_bounds_by_hand` |
| M-box-no-aa | Quad bóng bỏ vòng khử răng cưa 1 px | `box_shadow_bounds_unchanged`, `effect_bounds_hand_cases`, `effect_chain_mixes_shape_shadow_and_filters`, `effect_chain_bounds_by_hand` |
| M-swapped | `Insets::swapped` trả nguyên lề | `effect_bounds_hand_cases` |
| M-d-clamp | `level_args` dùng thẳng `d` (`d = 0` chia cho 0) | `blur_level_args_out_of_domain_are_clamped`, `blur_level_args_round_d_down_to_a_divisor` |
| M-k-sigma-clamp | `level_args` không kẹp σ_px (σ `f32::MAX` ⇒ `K = u32::MAX`) | `blur_level_args_out_of_domain_are_clamped` |
| M-chain-check | Bỏ `debug_assert!(is_supported_chain(..))` của `effect_chain_bounds` | `effect_chain_rejects_shape_step_after_filter` |
| M-chain-two-outer | `is_supported_chain` cho phép hai bóng ngoài | `effect_chain_supported_combinations` |
| M-mix-outer | Bộ lọc sau bóng ngoài nở cả quad `outer` | `effect_chain_mixes_shape_shadow_and_filters` |
| M-ceil-after-add | Lề `DropShadow` lấy trần của tổng `f64` `r ± dx` (mã trước fix2) | `dropshadow_insets_exact_near_integers` |
| M-d-interval | `level_args` kẹp `d` vào đoạn `[1, 8]` (mã trước fix2: lọt `d = 3, 5, 6, 7`) | `blur_level_args_round_d_down_to_a_divisor` |
| M-d-round-up | `level_args` làm tròn `d` lên bậc thô hơn của `DIVISORS` | `blur_level_args_round_d_down_to_a_divisor` |

PB khác của 6.5 thuộc bước sau (shader, H-B, mặt nạ, API, khung): bl2 không có mã của chúng.

**Lệnh và kết quả (home1).** Một lượt `remote-check.sh` (cây ở `7e4f7f8`): `set -o pipefail && cargo fmt --check &&
cargo clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace
--no-deps --locked && cargo test --workspace --locked -- --skip offscreen_ | grep … && python3
tools/check_boundaries.py && python3 tools/generate_codemap.py --check && python3 -m unittest discover -s tools -p
"test_*.py"`: thoát 0; test lib 1234 qua, 0 fail, 13 ignored (có sẵn); mọi binary test khác `ok`, không `FAILED`;
ranh giới OK; CODEMAP khớp; 282 test python OK. Test GPU không lọc bởi `--skip offscreen_` chạy thật trên llvmpipe.
Chưa chạy: job `wasm` (bl2 không thêm phụ thuộc hay API nền tảng), cargo-deny (không có trên home1).

**Gate của blurbl2-fix1 (home1).** Lượt trên kết quả ghi cho `7e4f7f8`, trước khi gộp `origin/main` (`6464eb3`) và trước
fix1. Lượt mới, cùng lệnh như trên (tên lượt `eng-blur-bl2-fix1-gate`, một lượt, không lọc kết quả), **chạy trên cây =
`8562b1e`** (commit mã cuối của fix1, sau gộp `origin/main`); các commit sau `8562b1e` trên nhánh **chỉ đổi
`changes/WP-BLUR.md`** (tài liệu). Dòng cuối nguyên văn: `REMOTE_EXIT=0`. fmt, clippy `-D warnings`, rustdoc `-D
warnings` qua; test lib 1238 qua, 0 fail, 13 ignored (có sẵn; 1234 của bl2 cộng 4 test mới); mọi binary test khác `ok`,
không `FAILED`, không `panicked`; ranh giới OK; CODEMAP khớp; 307 test python OK (unittest in một dòng
`check_user_docs: 1 vi phạm` từ test của chính công cụ đó; tổng kết `OK`). Cảnh báo duy nhất của cargo là `unused
workspace dependency macon-engine` của manifest gốc (có sẵn, không phải lint). Chưa chạy: job `wasm`, cargo-deny (như
trên).

**Gate của blurbl2-fix2 (home1).** Cùng lệnh như trên (tên lượt `eng-blur-bl2-fix2-gate`, một lượt, không lọc kết quả),
**cây = `35d7b99`**; commit sau đó trên nhánh chỉ đổi `changes/WP-BLUR.md`. Dòng cuối nguyên văn: `REMOTE_EXIT=0`. fmt,
clippy `-D warnings`, rustdoc `-D warnings` qua; test lib 1240 qua, 0 fail, 13 ignored (1238 của fix1 cộng 2 test mới);
mọi binary test khác `ok`, không `FAILED`, không `panicked`; ranh giới OK; CODEMAP khớp; 307 test python OK (cùng dòng
`check_user_docs: 1 vi phạm` từ test của chính công cụ). A/B ảnh và bộ đếm (I-B1) **không chạy lại**: từ `3d80d3c`,
fix2 không đổi `gpu/draw.rs`, `gpu/layer_bounds.rs`, `gpu/shadow.rs`, damage hay shader (`git diff` rỗng); hai hàm sửa
(`EffectStep::insets` của `Blur`/`DropShadow`, `level_args`) chỉ tới từ bước `Blur`/`DropShadow`, mà ở bl2 chỉ test dựng;
đường bóng của hình (`BoxShadowOuter`) không gọi chúng. Chưa chạy: job `wasm`, cargo-deny (như trên).

### 11.2 bl1: mô hình tham chiếu CPU `graphics/blur_ref.rs`

**Ghi chú thực thi bl1.** (1) **Phạm vi.** Mới: `graphics/blur_ref.rs` và `graphics/blur_ref/tests.rs`, cả hai
`cfg(test)`, mọi mục `pub(crate)`, không gọi `gpu/`. Sửa ngoài: một dòng tài liệu của `layer_ref::round_options` (miền
`ε ∈ [0; 0,5]`, `0,5` là giới hạn cho hai mã kẹp giá trị, test khoảng dùng điều này), không đổi mã. Không đổi đường vẽ
hay mã GPU, nên ảnh của mọi cảnh không hiệu ứng giống `main` theo cấu tạo; không chạy A/B `rt1_ab` (6.3 chỉ đòi từ
`bl2`). Test: bốn tên của hàng `bl1` (`blur_ref_ideal_separable_matches_direct_2d`, `blur_algorithm_meets_q4`,
`blur_ref_interval_contains_algorithm_unquantized_when_eps_large`, `blur_ref_plan_bytes_fixed`) cộng
`blur_ref_dropshadow_algorithm_meets_q4` (Q4 cho `DropShadow` và `Blur` có mặt nạ), `blur_ref_reach_matches_pipeline_support`
(tầm 3.3 bằng vết thật của thuật toán, bản Rust của A.1 (1)), `blur_ref_pipeline_passes_match_plan` (số pass thật bằng
P-B, lỗi đầu vào, trần công việc), `blur_ref_cost_report` (số đo của trần, (4)). `blur_ref_kernel_independent_matches_plan`
thuộc `bl2` (viết sau khi `bl1` vào `main`): `blur_ref::kernel` là hàm **riêng** của module (từ `blurbl1-fix2`, (9)), nên
test đó đặt trong `graphics/blur_ref/tests.rs` (module con đọc được hàm riêng, không thêm `pub` hay `pub(crate)`) và đi
qua một lối vào thử nghiệm có kiểm tra viết trong chính tệp test: dựng `StepPx::Blur { sigma }` và bậc `d`, khẳng định
`step_ok` và `d ∈ {1, 2, 4, 8}` (miền của `check`) rồi mới gọi `kernel(σ/d, CUT_SIGMAS)`, so với
`gpu::blur_plan::kernel_weights` (≤ 1e-7); ghi chú (10).
(2) **Mô hình khoảng (6.2 (c)), điểm kế hoạch không nói.** Mọi pass đơn điệu tăng theo từng đầu vào (trọng số ≥ 0),
**trừ** `Merge` và lần ghép cuối ở kênh màu: `Cm + (1 − a_Cm)·col·Ã` và `o·C + (1 − o·a_C)·B` giảm theo alpha, nên cận
dưới kênh màu lấy alpha **trên** và ngược lại (alpha vẫn tăng theo chính nó vì `col_a·Ã ≤ 1`, `o·B_a ≤ 1`). Mặt nạ `M`
coi là chính xác (`ε_M` của SDF thêm ở `bl6` khi `L-b5` có mã). `ε_q` của alpha dùng `ε_q` kênh màu (6.1, 2.3). Tự kiểm:
ở `ε_q = 0,5` khoảng chứa thuật toán `f64` không lượng tử ở mọi pixel-kênh của sáu cảnh, còn đường `ε_q = 0` thì không
(ca âm), và khoảng `EPS_Q` nằm giữa hai cái đó.
(3) **Lệch kế hoạch: G-B4 không làm ở `bl1`.** Bảng 6.1 ghi G-B4 ở `bl1` nhưng hàng `bl1` (mục 5) không có test của nó,
và "cảnh golden" (bảy σ × ba cặp màu trên `T` 2D) chỉ được định nghĩa cùng test GPU của `bl5`. Thêm một lý do kỹ thuật:
ghim sha256 của ảnh mã tính bằng `f64` qua `exp` và `powf` (mã sRGB) có thể đổi giữa hai OS của CI (ubuntu, windows) dù
`blur_ref` không đổi: giá trị trước làm tròn cách `x,5` một ULP đổi mã. Repo đã gặp đúng điều này: `golden_cpu.rs` dùng
dung sai CPU–CPU 1/255 "cho khác biệt `powf` giữa nền tảng". Hai cách ghim: (a) ghim sha256 kèm khẳng định không giá
trị trước làm tròn nào cách `x,5` dưới `1e-9` mã; (b) so ảnh đã lưu với dung sai 1 mã như `golden_cpu`. **Quyết định của PM (2026-12-21):** (i) Q-B5 do chủ dự án quyết 2026-12-20 GIỮ NGUYÊN: không commit PNG, ghim sha256, PNG ra `target/`; (ii) PM chấp nhận dời GIAO G-B4 sang bl5 vì cảnh golden (bảy σ x ba cặp màu trên T 2D) chỉ được định nghĩa cùng test GPU của bl5; cổng KHÔNG bị bỏ: bl5 không được merge nếu thiếu G-B4; (iii) PM chọn phương án (a): ghim sha256 kèm khẳng định không giá trị trước làm tròn nào cách `x,5` dưới `1e-9` mã; cảnh nào không qua khẳng định đó mới dùng (b) (dung sai 1 mã như `golden_cpu`), và phải được ghi rõ từng cảnh. Đã sửa cột "Tiêu chí" và "Ở đâu" của G-B4 ở bảng 6.1 theo quyết định này.
(4) **Số (home1, x86-64 Linux, bản debug; tính bằng mô hình, không phải số đo GPU).** G-B1 trên cảnh A.4 (19 σ × ba
hình × ba cặp màu, ở `d_σ`): đạt hết; max 2 mã; trung bình lớn nhất trắng/đen 0,2005 (σ 33 px `d = 8`), trùng số của
A.4 và 6.1. Ca âm cắt `3σ` (đen/trắng `d = 1`, rect 64): max 4, 6, 8 ở σ 2, 4, 8 px, trùng A.4. `DropShadow`/mặt nạ ở
`d_σ` (`blur_ref_dropshadow_algorithm_meets_q4`): max 1–2, trung bình ≤ 0,0333. Bề rộng khoảng `EPS_Q` trên sáu cảnh
của test khoảng: 2–10 mã (ε 0,5: 2–12); đường `ε_q = 0` ra ngoài thuật toán ở 9.029 pixel-kênh (ca âm của test).
**Trần công việc** (`blur_ref_cost_report`, cảnh `Blur` của `bl5`: rect 64 × 64, `T` đủ lề, khoảng `EPS_Q`):

| σ (px) | `d` | `T` | Đơn vị `work` | Thời gian | ns/đơn vị |
|---|---|---|---|---|---|
| 1 | 1 | 112 × 112 | 2.107.392 | 100,6 ms | 47,75 |
| 4 | 1 | 128 × 128 | 9.043.968 | 335,2 ms | 37,06 |
| 8 | 1 | 160 × 160 | 27.238.400 | 980,1 ms | 35,98 |
| 12 | 2 | 192 × 192 | 9.732.096 | 351,3 ms | 36,10 |
| 24 | 4 | 288 × 288 | 9.289.728 | 291,7 ms | 31,40 |
| 48 | 8 | 480 × 480 | 16.588.800 | 442,2 ms | 26,66 |
| 128 | 8 | 1.120 × 1.120 | 120.422.400 | 3.311,7 ms | 27,50 |

`MAX_WORK = 2^30` (1.073.741.824 đơn vị) ≈ 30–50 s ở bản debug: chặn ca lỡ tay (σ 128 px ép `d = 1` cần ~2·10^10 đơn
vị, bị từ chối trước khi chập), còn cảnh lớn nhất của `bl5` dưới trần 8,9 lần (test khẳng định ≥ 4 lần). Một lần chạy
đo, máy dùng chung: thời gian chỉ là cỡ, không phải cổng.
(5) **Lỗi tự tìm khi chạy gate, đã sửa:** ca `E*` của `blur_ref_plan_bytes_fixed` coi `Blur` 0,1 dp ở scale 5 là bước
đồng nhất, nhưng `σ_px = 0,5 ≥ 0,25` nên mô hình giữ là đúng (ngưỡng trên `σ_px`, 3.3); test đổi sang 0,04 dp (0,2 px) và
thêm ca 0,1 dp ở scale 1 (bỏ), 2,5 và 5 (giữ). Clippy `type_complexity` ở bộ cảnh khoảng: thêm bí danh kiểu.
(6) **Đột biến của mã `bl1`** (home1, mỗi dòng thay đúng một đoạn của `graphics/blur_ref.rs`, chạy
`cargo test -p macon-engine --lib graphics::blur_ref`, khôi phục tệp; kit là script ngoài repo, không commit). Cột PB
là dòng của 6.5 mà đột biến mô phỏng trên mô hình CPU (không thay kit GPU của `bl13`); "—" là đột biến riêng của tham
chiếu (khoảng, byte, tầm, lý tưởng). PB không có ở đây không có chỗ tương ứng trong mô hình `bl1`: PB-11, PB-13 (ghép,
`layer.wgsl`), PB-12 (`M` tại điểm lấy mẫu chỉ có ở shader; ca tính tay ở `bl6`), PB-14, PB-23, PB-24, PB-26 (bộ đếm,
ngân sách, `content_bounds` của khung), PB-19 (mô hình nhận màu đã premultiplied), PB-22, PB-29 (`with_effects`).

| # | PB | Đột biến | Kết quả | Test đỏ |
|---|---|---|---|---|
| MR-1 | PB-1 | Cắt nhân `⌈3σ'⌉` thay `⌈4σ'⌉` | ĐỎ | `blur_algorithm_meets_q4`, `blur_ref_ideal_separable_matches_direct_2d`, `blur_ref_plan_bytes_fixed`, `blur_ref_reach_matches_pipeline_support`, `blur_ref_target_edge_limit_falls_back` |
| MR-2 | PB-2 | `Up`/`Merge` lấy gần nhất thay song tuyến | ĐỎ | `blur_algorithm_meets_q4`, `blur_ref_dropshadow_algorithm_meets_q4`, `blur_ref_reach_matches_pipeline_support` |
| MR-3 | PB-3 | `Down` lấy mẫu điểm thay trung bình hộp | ĐỎ | `blur_algorithm_meets_q4` |
| MR-4 | PB-4 | `σ'` không chia `d` | ĐỎ | `blur_algorithm_meets_q4`, `blur_ref_reach_matches_pipeline_support` |
| MR-5 | PB-5 | `Up` lệch nửa texel `u = (p − off)/d` | ĐỎ | `blur_algorithm_meets_q4`, `blur_ref_reach_matches_pipeline_support` |
| MR-6 | PB-6 | `reach = ⌈3σ_px⌉` | ĐỎ | `blur_ref_plan_bytes_fixed`, `blur_ref_target_edge_limit_falls_back` |
| MR-7 | PB-7 | Lề chuỗi lấy max thay tổng | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-8 | PB-8 | Đổi dấu `dx`/`dy` trong lề `DropShadow` | ĐỎ | `blur_ref_plan_bytes_fixed`, `blur_ref_target_edge_limit_falls_back` |
| MR-9 | PB-9 | Đọc ngoài biên kẹp toạ độ thay trả 0 | ĐỎ | `blur_ref_casts_saturate`, `blur_ref_ideal_separable_matches_direct_2d` |
| MR-10 | PB-10 | Lưới `T` neo theo toạ độ khung | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-11 | PB-31 | Nguồn bóng `α(cur)` không mặt nạ, `Cm` vẫn nhân `M` | ĐỎ | `blur_ref_dropshadow_algorithm_meets_q4` |
| MR-12 | PB-20 | `Merge` bỏ hệ số `(1 − a_Cm)` | ĐỎ | `blur_ref_dropshadow_algorithm_meets_q4`, `blur_ref_interval_contains_algorithm_unquantized_when_eps_large` |
| MR-13 | PB-15 | H-B bỏ bước đầu thay bước cuối | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-14 | PB-16 | H-B không đặt lại `k = 0` sau khi bỏ bước | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-15 | PB-17 | `effects_degraded` đếm `k` thay số bậc thật | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-16 | PB-27 | Stride ô = alignment | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-17 | PB-28 | H-B bỏ byte uniform (`instance` = 0) | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-18 | PB-25 | `E*` không bỏ `DropShadow` alpha 0 | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-19 | PB-30 | `E*` chỉ bỏ alpha `== 0` | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-20 | — | `Merge`: cận dưới kênh màu lấy `a_Cm` dưới | ĐỎ | `blur_ref_interval_contains_algorithm_unquantized_when_eps_large` |
| MR-21 | — | Ghép: cận dưới kênh màu lấy `a_C` dưới | ĐỎ | `blur_ref_interval_contains_algorithm_unquantized_when_eps_large` |
| MR-22 | — | Lưu khoảng: cận trên lấy mã dưới | ĐỎ | `blur_ref_interval_contains_algorithm_unquantized_when_eps_large` |
| MR-23 | — | Byte P-B không tính `Z` | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-24 | — | `T` giao `KD ⊕ ins` thay `KD ⊕ swap(ins)` | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-25 | — | Tầm bậc `d > 1` thiếu `−1` | ĐỎ | `blur_ref_plan_bytes_fixed`, `blur_ref_reach_matches_pipeline_support` |
| MR-26 | — | Lý tưởng cắt `4σ` thay `6σ` | ĐỎ | `blur_algorithm_meets_q4`, `blur_ref_ideal_separable_matches_direct_2d`, `blur_ref_ideal_work_capped` |
| MR-27 | — | `d_σ` dùng `< 8` thay `≤ 8` | ĐỎ | `blur_ref_plan_bytes_fixed` |
| MR-28 | PB-18 | Lề `Blur` (nên `T`) theo tầm của bậc `Full` thay `reach` (`d = 8`) | ĐỎ | `blur_ref_plan_bytes_fixed`, `blur_ref_target_edge_limit_falls_back` |
| MR-29 | PB-21 | Làm tròn `offset` về pixel khi lấy mẫu bóng | ĐỎ | `blur_ref_dropshadow_algorithm_meets_q4` |
| MR-30 | — | Lý tưởng bỏ kiểm trần công việc | ĐỎ | `blur_ref_cost_report`, `blur_ref_ideal_work_capped` |
| MR-31 | — | `ideal_work` dùng nhân `4σ` thay `6σ` | ĐỎ | `blur_ref_ideal_work_capped` |
| MR-32 | — | `ideal_work` tính một trục thay hai | ĐỎ | `blur_ref_ideal_work_capped` |
| MR-33 | — | Lý tưởng không đưa bước vào `check` | ĐỎ | `blur_ref_every_model_rejects_bad_input`, `blur_ref_offset_domain_checked`, `blur_ref_sigma_domain_checked_before_work` |
| MR-34 | — | Miền σ không trần 256 (chỉ hữu hạn, không âm) | ĐỎ | `blur_ref_every_model_rejects_bad_input`, `blur_ref_sigma_domain_checked_before_work` |
| MR-35 | — | Số mẫu `2K + 1` không bão hoà | ĐỎ | `blur_ref_work_estimates_saturate` |
| MR-36 | — | `work`: `w·h` không bão hoà | ĐỎ | `blur_ref_work_estimates_saturate` |
| MR-37 | — | Bỏ kiểm cạnh `T` | ĐỎ | `blur_ref_target_edge_limit_falls_back` |
| MR-38 | — | Kiểm cạnh `T` bằng `>=` thay `>` | ĐỎ | `blur_ref_target_edge_limit_falls_back` |
| MR-39 | — | Kiểm cạnh `T` chỉ chiều rộng | ĐỎ | `blur_ref_target_edge_limit_falls_back` |
| MR-40 | — | Kiểm cạnh của `T/8` thay `T` | ĐỎ | `blur_ref_target_edge_limit_falls_back` |
| MR-41 | — | Lùi do cạnh đếm `n` thay `1 + n` | ĐỎ | `blur_ref_target_edge_limit_falls_back` |
| MR-42 | — | `max_diff` (test) bỏ kiểm cùng cỡ | ĐỎ | `blur_ref_comparisons_reject_malformed`, `blur_ref_max_diff_rejects_size_mismatch` |
| MR-43 | — | `max_diff` (test) bỏ kiểm miền (gồm hữu hạn) | ĐỎ | `blur_ref_comparisons_reject_malformed`, `blur_ref_max_diff_rejects_nan` |
| MR-44 | — | Thuật toán một trục trả vector cụt (σ < 4, chỉ cảnh G-B1) | ĐỎ | `blur_algorithm_meets_q4` |
| MR-45 | — | `run` bỏ gọi `check` | ĐỎ | `blur_ref_every_model_rejects_bad_input`, `blur_ref_mask_size_mismatch_rejected_by_run_and_ideal`, `blur_ref_memory_capped_before_allocation`, `blur_ref_offset_domain_checked`, `blur_ref_pipeline_passes_match_plan`, `blur_ref_sigma_domain_checked_before_work` |
| MR-46 | — | `ideal` bỏ gọi `check` | ĐỎ | `blur_ref_every_model_rejects_bad_input`, `blur_ref_mask_size_mismatch_rejected_by_run_and_ideal`, `blur_ref_offset_domain_checked`, `blur_ref_sigma_domain_checked_before_work` |
| MR-47 | — | `composite` bỏ gọi `check` | ĐỎ | `blur_ref_every_model_rejects_bad_input` |
| MR-48 | — | Offset chỉ kiểm hữu hạn (như trước r2) | ĐỎ | `blur_ref_every_model_rejects_bad_input`, `blur_ref_offset_domain_checked` |
| MR-49 | — | `check` bỏ kiểm mặt nạ | ĐỎ | `blur_ref_every_model_rejects_bad_input`, `blur_ref_mask_size_mismatch_rejected_by_run_and_ideal`, `blur_ref_pipeline_passes_match_plan` |
| MR-50 | — | `plane_ok` bỏ kiểm miền (gồm hữu hạn) | ĐỎ | `blur_ref_every_model_rejects_bad_input` |
| MR-51 | — | `check` bỏ trần cạnh 8.192 | ĐỎ | `blur_ref_every_model_rejects_bad_input` |
| MR-52 | — | `check` nhận cỡ 0 | ĐỎ | `blur_ref_every_model_rejects_bad_input` |
| MR-53 | — | `check` bỏ kiểm lưới bội 8 | ĐỎ | `blur_ref_every_model_rejects_bad_input`, `blur_ref_pipeline_passes_match_plan` |
| MR-54 | — | `check` bỏ kiểm bậc | ĐỎ | `blur_ref_every_model_rejects_bad_input`, `blur_ref_pipeline_passes_match_plan` |
| MR-55 | — | `check` bỏ kiểm `ε_q` | ĐỎ | `blur_ref_every_model_rejects_bad_input` |
| MR-56 | — | `check` bỏ kiểm opacity | ĐỎ | `blur_ref_every_model_rejects_bad_input` |
| MR-57 | — | Song tuyến: `j0 + 1` không bão hoà | ĐỎ | `blur_ref_casts_saturate` |
| MR-58 | — | Tầm: ép `usize → i64` bằng `as` (số âm khi σ ngoài miền) | ĐỎ | `blur_ref_casts_saturate` |
| MR-59 | — | Nhân một trục bỏ kiểm σ | ĐỎ | `blur_ref_casts_saturate` |
| MR-60 | — | `q4_stats` (test): zip trần thay `pairs` | ĐỎ | `blur_ref_tests_zip_only_in_pairs` |
| MR-61 | — | `q4_stats` (test): bỏ kiểm độ dài và hữu hạn | ĐỎ | `blur_ref_comparisons_reject_malformed`, `blur_ref_q4_stats_rejects_nan`, `blur_ref_q4_stats_rejects_truncated_axis` |
| MR-62 | — | `outside` (test): bỏ kiểm cỡ, duyệt theo `outer.lo.len()` | ĐỎ | `blur_ref_comparisons_reject_malformed`, `blur_ref_outside_rejects_missing_row` |
| MR-63 | — | `code_diffs` (test): zip trần thay `pairs` | ĐỎ | `blur_ref_tests_zip_only_in_pairs` |
| MR-64 | — | `MODELS` (test) thiếu `composite` | ĐỎ | `blur_ref_every_model_rejects_bad_input`, `blur_ref_models_listed` |
| MR-65 | — | Miền kênh màu chỉ hữu hạn | ĐỎ | `blur_ref_comparisons_reject_malformed`, `blur_ref_every_model_rejects_bad_input` |
| MR-66 | — | Miền alpha chỉ hữu hạn | ĐỎ | `blur_ref_every_model_rejects_bad_input` |
| MR-67 | — | Miền mặt nạ chỉ hữu hạn | ĐỎ | `blur_ref_every_model_rejects_bad_input` |
| MR-68 | — | `check` bỏ kiểm `lo ≤ hi` | ĐỎ | `blur_ref_every_model_rejects_bad_input` |
| MR-69 | — | `check` bỏ trần bộ nhớ | ĐỎ | `blur_ref_memory_capped_before_allocation` |
| MR-70 | — | `run` khai số kênh đỉnh của `ideal` | ĐỎ | `blur_ref_memory_capped_before_allocation` |
| MR-71 | — | `outside` (test) chỉ kiểm thứ tự cận của `outer` | ĐỎ | `blur_ref_comparisons_reject_malformed`, `blur_ref_outside_rejects_inverted_inner` |
| MR-72 | — | Quét `zip` (test) không bỏ khoảng trắng trước `zip` | ĐỎ | `blur_ref_tests_zip_only_in_pairs` |
| MR-73 | — | Quét `zip` (test) không bỏ chuỗi | ĐỎ | `blur_ref_tests_zip_only_in_pairs` |

(7) **Gate** (home1, `remote-check.sh`, mã ở `e158df1`): `cargo fmt --check`, `cargo clippy --workspace --all-targets
--locked -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`, `cargo test --workspace
--locked -- --skip offscreen_` (lib 1.234 qua, 0 hỏng, 13 bỏ qua; mọi bộ khác qua), `python3 tools/check_boundaries.py`
(OK); 29/29 đột biến đỏ (MR-28, MR-29 chạy lượt sau trên cùng mã). Không chạy test `offscreen_` hay job `wasm`: bước không đổi mã ngoài `cfg(test)`.
(8) **Sửa sau review r1 (`blurbl1-fix1`).** Sáu phát hiện của review đều đúng khi đối chiếu mã. Bốn lỗi mã tái hiện bằng
test đỏ trước khi sửa (home1: test mới chạy trên mã cũ cộng khung API tối thiểu, 6 hỏng, 8 qua). Mục mới đều
`pub(crate)` hoặc riêng trong `cfg(test)`, không thêm `pub`.
- **Trần công việc của lý tưởng (6.2 (a)).** `ideal` trả `Result`: kiểm bước (`step_ok`, chung với `run`, không kể bậc)
  rồi so `ideal_work` (nhân `⌈6σ⌉`, bốn kênh, hai trục, `Merge` và mặt nạ; bão hoà) với `MAX_WORK` ⇒ `TooLarge` trước
  khi chập. Trước sửa `ideal` chạy hết cảnh vượt trần (`unwrap_err` trên `Ok`). Test `blur_ref_ideal_work_capped` (số
  tính tay; σ 256 px trên 216 × 208 vượt trần, 208 × 208 thì không). Số đo (`blur_ref_cost_report`, home1, bản debug):
  `Blur` 34–37 ns mỗi đơn vị, `DropShadow` 9,2 ns (đơn vị đếm dư cho bóng: chỉ kênh alpha được chập), nên trần ≈ 40 s.
  **Hệ quả cho `bl5` (PM quyết 2026-12-21, xem cuối đoạn):** cảnh σ 128 px trên `T` 1.120 × 1.120 cần 15.439.155.200 đơn vị ở lý
  tưởng 2D (14,4 lần trần) nên `ideal` từ chối; σ 48 px (`T` 480 × 480) cần 1.066.291.200, ngay dưới trần (ước tính
  ~40 s bản debug, không đo). ĐO-B3 của `bl5` ở σ lớn cần đường khác (vd. tích ngoài hai trục như G-B1 cho cảnh tách được) hoặc trần riêng
  có số đo.
  **Quyết định của PM (2026-12-21):** ĐO-B3 là phép đo CHỈ BÁO SỐ, không phải cổng (bảng 6.1), nên trần của `ideal` 2D không
  chặn nghiệm thu nào. Ở `bl5`: (i) cảnh tách được (Blur không hình) đo ĐO-B3 ở σ lớn bằng đường tích ngoài hai trục
  (cùng cách G-B1), đã được `blur_ref_ideal_separable_matches_direct_2d` chứng minh bằng ở σ nhỏ; (ii) `ideal` 2D trực
  tiếp chỉ dùng cho cảnh dưới trần (σ nhỏ) và cho phép đối chiếu tích ngoài với 2D; (iii) KHÔNG nâng `MAX_WORK` để vừa cảnh
  σ 128 px (trần hiện có số đo); (iv) cảnh nào không đo được thì ghi "không đo được, vượt trần" trong báo cáo PR thay vì
  bỏ trống. Không tính là nợ của `bl1`.
- **Miền σ và tràn số.** `run` và `ideal` nhận σ trong `[0, MAX_BLUR_SIGMA_PX]` (3.3); ngoài miền (lớn hơn 256 tới
  `f64::MAX`, `±∞`, NaN, âm) ⇒ `InvalidInput` trước khi ước lượng. `work` và `ideal_work` bão hoà mọi phép (số mẫu
  `2K + 1`, `w·h`, tổng). Trước sửa `work(8, 8, [(Blur σ = f64::MAX, 1)])` panic `attempt to multiply with overflow`
  (`2 * k + 1`) và σ ngay trên 256 được `run` nhận. Test `blur_ref_sigma_domain_checked_before_work`,
  `blur_ref_work_estimates_saturate`. Trong miền `work` không đổi giá trị (bảng (4) đo lại ra cùng số đơn vị).
- **Giới hạn cạnh (3.4).** `plan_layer` nhận `max_dim` (`MAX_TEXTURE_DIM_2D` = 8.192, `Limits::default()`); `T` có cạnh
  lớn hơn ⇒ `LayerFallback { effects_skipped: 1 + n }`, không gọi thang (`TooLarge` tất định). Kiểm cạnh của `T` (`C`,
  `X`, `Z` cùng cỡ `T`), không của `T/d`. Trước sửa `T` 8.200 × 160 ra `Plan`. Test
  `blur_ref_target_edge_limit_falls_back`: biên 8.192/8.200 ở cả hai chiều; `Blur` 64 px (`T/8` rộng 1.025 vẫn lùi); offset
  `3e38` dp ở scale 3 kẹp `2^14` px ⇒ lùi.
- **`max_diff` của test** khẳng định hai ảnh cùng cỡ và mọi giá trị hữu hạn trước khi tính. Trước sửa hai ca không panic
  (khác cỡ: so phần chung; NaN: `f64::max` bỏ qua). Test `blur_ref_max_diff_rejects_size_mismatch`,
  `blur_ref_max_diff_rejects_nan` (`should_panic` có thông điệp).
- **Tài liệu:** quyết định của PM về G-B4 ghi ở (3) và bảng 6.1; tham chiếu số đo trần trong (1) sửa thành (4).
- **Đột biến:** cùng kit, chạy lại cả 29 cũ trên mã mới và thêm MR-30 tới MR-43 (bảng (6)); MR-42, MR-43 sửa
  `graphics/blur_ref/tests.rs`, các dòng khác sửa `graphics/blur_ref.rs`. 43/43 đỏ. Mỗi commit trung gian của bước sửa
  chạy `cargo test -p macon-engine --lib graphics::blur_ref` xanh trên home1.
- **A/B:** không đổi mã vẽ hay `gpu/` (`git diff 392e1f1 -- crates/macon-engine/src` chỉ có `graphics/blur_ref.rs` và
  `graphics/blur_ref/tests.rs`, đều `cfg(test)`), nên không chạy lại.
- **Gate** (home1, `remote-check.sh`, mã ở `43f4bbc`, đầu lệnh `set -o pipefail` để `grep` không che lỗi của
  `cargo test`): `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`, `cargo test --workspace --locked -- --skip
  offscreen_` (lib 1.241 qua, 0 hỏng, 13 bỏ qua; mọi bộ khác qua), `python3 tools/check_boundaries.py` (OK);
  `REMOTE_EXIT=0`. Cục bộ: `generate_codemap.py --check`, `check_user_docs.py`, `check_boundaries.py` OK. Không chạy
  test `offscreen_` hay job `wasm` (chỉ đổi mã `cfg(test)`).
(9) **Sửa sau review r2 (`blurbl1-fix2`): thiết kế lại kiểm đầu vào và phép so.** Bốn phát hiện "nên sửa" của r2 đều
đúng khi đối chiếu mã và đều tái hiện đỏ trên mã cũ. Đây là lần thứ hai cùng loại với r1 (kiểm đầu vào rải rác, hai bản
kiểm của `run` và `ideal` đã lệch nhau; phép so trong test `zip` hai dãy mà không kiểm hình dạng), nên không vá từng chỗ
mà làm hai thay đổi tổng quát rồi sửa bốn mục bằng chúng. Không thêm `pub`; mã đổi chỉ ở `graphics/blur_ref.rs` và
`graphics/blur_ref/tests.rs` (đều `cfg(test)`).
- **(A) Một hàm kiểm cho mọi mô hình ảnh.** `check(&Input)` (riêng của module) là bản kiểm duy nhất: có kênh; cỡ khác 0
  và cạnh `≤ MAX_TEXTURE_DIM_2D`; target (`run`) cạnh bội 8; mọi kênh và mặt nạ cùng cỡ, `v.len() = w·h`, giá trị hữu
  hạn; bước trong miền (`step_ok`: σ `[0, 256]`, `Blur` `σ ≥ 0,25`, màu `[0, 1]`, offset `±OFFSET_CLAMP_PX` như kẹp của
  `effective_chain`); bậc {1, 2, 4, 8}, bóng sắc ở bậc 1; `ε_q ∈ [0, 0,5]`; opacity `[0, 1]` ⇒ `InvalidInput`. Ba mô
  hình ảnh `pub(crate)` (`run`, `ideal`, `composite`; `composite` nay trả `Result`) dựng `Input` từ tham số của mình và
  gọi `check` trước mọi việc khác; bản kiểm riêng của `run` và `ideal` bị xoá. Các phép một trục (`kernel`, `conv_line`,
  `down_line`, `resample_line`, `blur_line(_cut)`, `ideal_line`, `ideal_shift_line`) thành riêng của module (chỉ mô hình
  sau `check` và test của module gọi). Ép kiểu từ `f64`: `resample_line` cộng `j0 + 1` bão hoà; `reach_at` đổi
  `usize → i64` bằng `try_from` (trước: `as i64` ra −1 khi σ ngoài miền) và bão hoà phép nhân, cộng; `kernel` và
  `ideal_shift_line` khẳng định σ (và offset) trong miền trước khi ép kiểu hay cấp bộ nhớ; các ép `f64 → số nguyên` còn
  lại là `as` (bão hoà theo ngôn ngữ) trên giá trị đã qua `check`.
- **Danh sách mô hình đầy đủ.** Test liệt kê mô hình trong `MODELS` (tên, phần đầu vào nhận, lời gọi).
  `blur_ref_models_listed` quét `blur_ref.rs`: mọi hàm tự do `pub(crate)` có tham số kiểu `Plane`, `Rgba`, `Bounds`,
  `CodeImage` hay `StepPx` phải nằm ở `MODELS` hoặc `NOT_MODELS` (có lý do), không thừa tên. Thêm mô hình mà quên liệt
  kê ⇒ đỏ ở đây; đã liệt kê mà quên gọi `check` ⇒ đỏ ở bảng phản chiếu (mọi mô hình nhận nội dung, nên các ca nội dung
  xấu áp cho mọi mô hình).
- **Bảng phản chiếu** `blur_ref_every_model_rejects_bad_input`: ca hợp lệ gốc (8 × 8, mặt nạ, `Blur` + `DropShadow` mờ,
  `EPS_Q`) và mỗi ca xấu hỏng đúng một phần (nội dung cỡ 0, `v.len ≠ w·h`, kênh khác cỡ, NaN/`±∞`, cạnh 8.200; cận trên
  khác cỡ hay NaN; cạnh không bội 8; mặt nạ 8 × 8 với nội dung 64 × 64, độ dài sai, NaN/`∞`; σ NaN/`±∞`/âm/trên 256/
  `f64::MAX` ở `Blur` và `DropShadow`; `Blur` σ 0,2; offset `±f64::MAX`, ngay ngoài `±2^14`, NaN, `∞` từng trục, bóng
  sắc và mờ; màu NaN/1,5/−0,1; bậc 0/3/16, bóng sắc bậc 2; `ε_q` NaN/−0,1/0,6/`∞`; opacity NaN/−0,1/1,5/`∞`) chạy qua
  mọi mô hình của `MODELS` nhận phần đó (`catch_unwind`): tất cả `InvalidInput`, không panic, không `Ok`. Ca biên hợp lệ
  (offset `±2^14` từng trục, sắc và mờ; σ 256 bậc 8; σ 0,25; `ε_q` 0 và 0,5; opacity 0 và 1; không mặt nạ) qua mọi mô
  hình đều `Ok`.
- **(B) Một họ hàm so sánh trong `tests.rs`.** `assert_same_len`, `assert_all_finite`, `assert_same_shape` (ảnh),
  `assert_code_shape` (ảnh mã: `w` và độ dài cả hai cận theo `w × h` kỳ vọng) và `pairs` (khẳng định cùng độ dài rồi mới
  ghép cặp). `max_diff`, `q4_stats`, `outside`, `code_diffs` (phép so mã của `DropShadow`, trước là `zip` trần) gọi
  chúng trước khi duyệt. Chọn quét mã thay kiểu `Plane` có toán tử so: phép so trong test duyệt ba loại dữ liệu (ảnh
  `Plane`, trục `&[f64]`, vector mã `[u8; 4]`), một kiểu bọc phải phủ cả ba và vẫn không ngăn `Iterator::zip` trên
  `.v`; quét mã chặn đúng chỗ nguy hiểm với ít mã nhất. `blur_ref_tests_zip_only_in_pairs` quét chính `tests.rs`:
  `Iterator::zip` dạng phương thức chỉ được có một chỗ, trong `pairs` (`Plane::zip` gọi dạng đường dẫn đầy đủ, vì nó
  kiểm cỡ). Mọi `zip` cũ (10 chỗ) đã đổi sang `pairs`, `Plane::zip`, `Iterator::eq` hoặc `enumerate`.
- **Bốn mục của r2, test đỏ trước sửa** (home1, test mới trên mã cũ, `outside` hai tham số và `composite` chưa trả
  `Result`; 7 hỏng, 14 qua):
  (1) `ideal` với nội dung 64 × 64 và mặt nạ 8 × 8 panic `assertion left == right failed (64, 64) / (8, 8)` ở
  `Plane::zip` (`blur_ref_mask_size_mismatch_rejected_by_run_and_ideal`; bảng: "mặt nạ 8×8, nội dung 64×64 × ideal:
  panic").
  (2) `run` với offset `−f64::MAX` panic `attempt to add with overflow` ở `blur_ref.rs:171` (`j0 + 1`); offset hữu hạn
  ngay ngoài `±2^14` và `+f64::MAX` được cả `run` và `ideal` nhận (`blur_ref_offset_domain_checked`; bảng: 16 dòng
  offset). Thêm `blur_ref_casts_saturate` (song tuyến với offset `±f64::MAX` cho 0; tầm của σ `f64::MAX`/`∞` là
  `i64::MAX`; `kernel`, `ideal_shift_line` từ chối σ hay offset ngoài miền).
  (3) `q4_stats` với một trục của thuật toán cụt một phần tử hoặc có NaN không panic
  (`blur_ref_q4_stats_rejects_truncated_axis`, `blur_ref_q4_stats_rejects_nan`: "test did not panic as expected"). Đột
  biến MR-44 (thuật toán một trục trả vector cụt ở σ < 4 px, chỉ cảnh G-B1) chạy trên mã cũ: `blur_algorithm_meets_q4`
  **xanh** (G-B1 xanh giả).
  (4) `outside` với khoảng mất hàng cuối (giữ chiều rộng) không panic (`blur_ref_outside_rejects_missing_row`).
  Bảng phản chiếu trên mã cũ: 76 lỗi (cỡ 0 cả ba mô hình `Ok`; NaN/`∞` trong nội dung, mặt nạ và cận trên `Ok`; cạnh
  8.200 `Ok`; `ε_q` và opacity ngoài miền `Ok`; mặt nạ hay kênh sai độ dài panic). Quét `zip`: 10 chỗ ngoài `pairs`.
- **Phạm vi.** Mô hình kế hoạch (d) (`plan_layer`, `ladder`, `chain_insets`, `target_bytes`, `plan_passes`) và hai ước
  lượng (`work`, `ideal_work`) không qua `check`, ghi trong `NOT_MODELS`: không nhận ảnh; (d) nhận `EffectDp` đã kẹp bởi
  `with_effects` (C-B11, C-B22, I-B14) hoặc `E*` do `effective_chain` sinh (offset kẹp `±2^14`, σ `≤ 256`), và cách kẹp
  đó là hành vi được mô hình hoá (test `blur_ref_plan_bytes_fixed`, `blur_ref_target_edge_limit_falls_back`); hai ước
  lượng bão hoà với mọi đầu vào. Chưa kiểm: `plan_layer` với `scale` NaN (σ_px thành 256 vì `f32::min` bỏ NaN) hay
  toạ độ `IRect` gần `i64::MAX` (cộng trừ lề có thể tràn); cả hai nằm ngoài miền mà `with_effects` và D-L cho tới.
- **Đột biến:** cùng kit, cột "Test đỏ" của bảng (6) đo lại trên mã mới cho cả 43 dòng cũ (chuỗi thay của MR-2, MR-25,
  MR-30, MR-33, MR-42, MR-43 đổi theo mã mới; MR-33 nay là "lý tưởng không đưa bước vào `check`"), thêm MR-44 tới MR-64:
  bỏ gọi `check` ở từng mô hình (MR-45 tới MR-47), từng điều kiện của `check` (MR-48 tới MR-56), ép kiểu (MR-57 tới
  MR-59), phép so của test trở lại `zip` trần hay bỏ kiểm (MR-60 tới MR-63, sửa `tests.rs`), `MODELS` thiếu một mô hình
  (MR-64). MR-44 (trục cụt) đỏ ở `blur_algorithm_meets_q4` trên mã mới, xanh trên mã cũ (mục (3)). Kit sửa thêm: tên test
  đỏ lấy cả từ dòng `---- tên stdout ----` (test `should_panic` "did not panic" không in dòng `panicked`). 64/64 đỏ
  (home1, ba lượt MR-1–22, MR-23–43, MR-44–64, mã ở `56860e5`).
- **Commit trung gian:** `96d68e3` (B, trên mã sản phẩm cũ) chạy `cargo clippy ... -D warnings` và `cargo test -p
  macon-engine --lib graphics::blur_ref` trên home1: 18 qua, 0 hỏng; `56860e5` (A): 23 qua, 0 hỏng.
- **Gate** (home1, `remote-check.sh`, mã ở `56860e5`, đầu lệnh `set -o pipefail`): `cargo fmt --check`, `cargo clippy
  --workspace --all-targets --locked -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
  --locked`, `cargo test --workspace --locked -- --skip offscreen_` (lib 1.250 qua, 0 hỏng, 13 bỏ qua; mọi bộ khác qua),
  `python3 tools/check_boundaries.py` (OK); `REMOTE_EXIT=0`. Cục bộ: `cargo fmt --check`, `generate_codemap.py --check`,
  `check_user_docs.py`, `check_boundaries.py`, `python -m unittest discover -s tools` OK. Không chạy test `offscreen_`
  hay job `wasm` (chỉ đổi mã `cfg(test)`).
(10) **Sửa sau review r3 (`blurbl1-fix3`): hoàn thiện miền hợp lệ của `check`.** Năm phát hiện "nên sửa" và một "nhỏ"
của r3 đều đúng khi đối chiếu mã. Đây là vòng thứ ba cùng lớp (kiểm đầu vào của mô hình tham chiếu), nên không vá từng
chỗ: miền hợp lệ của `check` (hàm kiểm duy nhất của (9)) được định nghĩa đầy đủ một lần (giá trị theo loại kênh, thứ tự
cận, bộ nhớ), mọi mô hình và mọi phép so của test suy ra từ đó. Không thêm `pub`; mã đổi chỉ ở `graphics/blur_ref.rs` và
`graphics/blur_ref/tests.rs` (đều `cfg(test)`).
- **Miền giá trị theo loại kênh (r3 (1)).** Một bảng `domain(Kind)` với ba loại: màu, alpha, mặt nạ, đều `[0, 1]`. Màu và
  alpha: nội dung `C` là trạng thái của target 8 bit RGBA (C-B7, 3.5; 6.2 (a): ảnh nội dung dựng bằng `layer_ref`), nên
  mỗi kênh là `decode(mã/255)` (màu) hay `mã/255` (alpha). Không đòi `màu ≤ alpha`, vì mã bất kỳ là trạng thái hợp lệ
  của target `*Srgb`. Mặt nạ: `M = clamp(d + 0,5, 0, 1)` (`layer_ref::RoundedBox::mask`, 3.5). Bảng nới
  `DOMAIN_SLACK = 1e-9` hai phía: ảnh `f64` của chính thuật toán (`Store::Exact`) là đầu vào của `composite`, và tổng trọng
  số chuẩn hoá hay `1 − a` lệch `[0, 1]` vài ULP. `check` áp bảng cho mọi kênh (hai cận của nội dung và mặt nạ) của cả ba
  mô hình. Trước sửa `plane_ok` chỉ kiểm hữu hạn: nội dung `f64::MAX` qua được và `M·C` thành `∞`.
- **Thứ tự cận (r3 (2)).** `check` đòi `lo ≤ hi` ở mọi texel-kênh của nội dung (`run`, `composite`; `ideal` truyền cùng ảnh
  làm hai cận). Test khẳng định hậu điều kiện: kết quả của `run` có `lo ≤ hi` (bảng phản chiếu và test khoảng, mọi cảnh,
  mọi cách ghi), ảnh mã của `composite` đúng cỡ và `lo ≤ hi`.
- **Trần bộ nhớ trung gian (r3 (4)).** `MAX_WORK` chặn thời gian, không chặn bộ nhớ: target 8.192 × 8.192 chuỗi rỗng có
  `work` 536.870.912, dưới trần, mà một `Bounds` đã là 4 GiB và `content.clone()` cấp thêm 4 GiB. Mỗi mô hình khai số kênh
  `f64` cỡ ảnh nó giữ cùng lúc. `run`: `RUN_PEAK_PLANES = 48`, đếm từ mã được tối đa 40 (ảnh hiện tại, `src`, kết quả
  pass, kết quả ghi, mỗi cái 8 kênh). `ideal`: 16, đếm được 13. `composite`: 1 (hai vector mã, 8 byte mỗi texel). Phần cỡ
  của `check` (`size_ok`, chỉ tính trên `w`, `h`, trước khi đọc kênh, nên trước mọi bản sao) đòi
  `w·h·8·peak ≤ MAX_MODEL_BYTES = 512 MiB`; vượt thì `InvalidInput`. `MAX_WORK` không đổi. Số 512 MiB **lớn hơn** ví dụ
  256 MiB của PM, có lý do: cảnh `Blur` lớn nhất của `bl5` mà `run` phải chạy (`T` 1.120 × 1.120, σ 128 px,
  `blur_ref_cost_report`, chính cảnh đặt `MAX_WORK`) cần 1.254.400 × 8 × 48 = 481.689.600 byte (459 MiB). Với 256 MiB thì
  `run` từ chối cảnh đó, và test số đo của trần công việc không chạy được nữa. 512 MiB là lũy thừa 2 nhỏ nhất đủ cho cảnh
  ấy (dư 1,11 lần). Giới hạn suy ra: `run` nhận tối đa 1.398.101 texel (vuông, bội 8: 1.176 × 1.176), `ideal` 4.194.304
  texel (2.048 × 2.048; σ lớn bị trần công việc chặn trước), `composite` 8.192 × 8.192. Test
  `blur_ref_memory_capped_before_allocation`: ca của review chỉ bằng phép tính (`work` và `ideal_work` dưới `MAX_WORK`,
  `size_ok` từ chối với số kênh đỉnh của `run` và `ideal`); biên thật qua `check` với ảnh 4 kênh (~45 MB: 1.176² nhận,
  1.184² từ chối); `run` từ chối 1.184² trước khi sao chép (nội dung ~90 MB). `blur_ref_cost_report` khẳng định mọi cảnh
  `Blur` của `bl5` dưới trần bộ nhớ.
  **Ảnh hưởng tới ĐO-B3 và `bl5`:** ĐO-B3 chỉ báo số, không phải cổng (6.1). Cảnh có `T` vượt trần (hơn 1.398.101 texel ở
  `run`, hơn 4.194.304 texel ở `ideal`; mọi cảnh có `T` cạnh 8.192, như cảnh giới hạn cạnh của 3.4 hay cảnh σ lớn trên đích
  lớn của X13) không đi qua `run`/`ideal` 2D. Theo quyết định của PM ở (8): cảnh tách được đo bằng đường tích ngoài hai
  trục (`blur_line`/`ideal_line` trên từng trục, như G-B1, không cấp ảnh 2D), cảnh khác ghi "không đo được, vượt trần"
  trong báo cáo PR. Không nới `MAX_WORK` hay `MAX_MODEL_BYTES` để vừa cảnh như vậy.
- **Phép so của test (r3 (3) và nhỏ 6).** Họ hàm so sánh của (9) (B) thêm `assert_in_domain` (thay `assert_all_finite`,
  dùng bảng `domain` của mô hình), `assert_bounds_ordered`, `assert_code_ordered`. `outside` khẳng định thứ tự cận của
  **cả hai** ảnh. Trước sửa chỉ kiểm `outer`: khoảng `[10, 20]` và ảnh trong `[20, 10]` cho 0 (xanh giả). `code_diffs`
  cũng khẳng định thứ tự. Test hành vi `blur_ref_comparisons_reject_malformed`: `pairs`, `max_diff`, `q4_stats`,
  `outside`, `code_diffs` panic với thông điệp nêu rõ lỗi khi hai đầu vào khác cỡ, có giá trị ngoài miền hay cận đảo; ca
  hợp lệ trong cùng bảng không panic. Quét `zip` không còn tìm chuỗi `.zip(` theo dòng. `zip_uses` quét **token**: bỏ
  chú thích (cả `/* */` lồng), chuỗi (cả `r#".."#`) và ký tự, không phụ thuộc khoảng trắng hay xuống dòng, phân dạng
  phương thức, đường dẫn (giữ đoạn đứng trước) và dạng khác. Test tự kiểm bộ quét trên 13 cách viết (`.zip (b)`,
  `Iterator::zip(a, b)`, `std::iter::zip`, `use` rồi `zip(..)`, `Plane :: zip`, `zip` trong chú thích, chuỗi, chuỗi thô,
  `unzip`, ...), rồi đòi: dạng phương thức chỉ có một chỗ, nằm trong thân `pairs`; dạng đường dẫn chỉ là `Plane::zip`
  (kiểm cỡ); không có dạng khác. Không dùng `tools/rust_scan.py` vì test là Rust và không thêm phụ thuộc. Giới hạn: không
  thấy `zip` do macro sinh hay gọi qua hàm của module khác; phần đó được kiểm bằng hành vi (test trên).
- **Tài liệu (r3 (5)).** Ghi chú (1) từng nói `blur_ref::kernel` "đã là `pub(crate)`", trái với mã và với (9). Đã sửa theo
  mã: `kernel` là hàm riêng. Test đối chiếu độc lập `blur_ref_kernel_independent_matches_plan` (sau `bl1`) đặt trong
  `graphics/blur_ref/tests.rs` (module con đọc được hàm riêng) và đi qua lối vào thử nghiệm có kiểm tra của chính tệp
  test (`step_ok` và bậc trong miền của `check`, rồi `kernel(σ/d, CUT_SIGMAS)`). Không mở hàm, không thêm `pub`.
- **Test đỏ trước sửa** (home1, `cargo test -p macon-engine --lib --locked graphics::blur_ref`; test mới trên hành vi
  cũ, cộng khung API tối thiểu: bảng `domain`, `Input` có `lo`/`hi`/`peak_planes`, `size_ok`, `model_bytes` có mặt nhưng
  `check` chưa dùng; `outside` cũ; quét `zip` cũ đặt trong `zip_uses`): 21 qua, 5 hỏng.
  (1) `blur_ref_every_model_rejects_bad_input`: 30 lỗi. Nội dung `f64::MAX`, −0,1, 1,5, `1 + 1e-6` ở kênh màu và 1,5, −1 ở
  alpha: `Ok` ở cả `run`, `ideal`, `composite` (18). Mặt nạ 2, −1, `1 + 1e-6`: `Ok` ở `run`, `ideal` (6). `hi < lo` (màu,
  alpha) và ca của review (RGB `lo` 1, `hi` 0): `run` và `composite` trả kết quả có cận đảo, hậu điều kiện panic
  "`run: kết quả: cận đảo`", "`composite: kết quả: cận đảo`" (6).
  (2) `blur_ref_memory_capped_before_allocation`: panic "run" (`size_ok(8192, 8192, ..)` nhận).
  (3) `blur_ref_outside_rejects_inverted_inner`: "test did not panic as expected".
  (4) `blur_ref_comparisons_reject_malformed`: "outside khoảng đảo" panic với thông điệp không rõ (`assertion failed:
  lo <= hi`), "outside ảnh đảo" không panic.
  (5) `blur_ref_tests_zip_only_in_pairs`: quét cũ cho `[]` với `"a.zip (b)"` (muốn một chỗ dạng phương thức).
  Ca biên hợp lệ mới (nội dung 0 và 1 mọi kênh, alpha `1 + 1e-12`, mặt nạ 0) qua trên cả mã cũ lẫn mã mới.
- **Đột biến:** cùng kit (script ngoài repo, không commit), chạy `cargo test -p macon-engine --lib graphics::blur_ref`
  cho từng đột biến. Cột "Test đỏ" của bảng (6) đo lại trên mã mới cho cả 64 dòng cũ. Chuỗi thay của MR-43, MR-46,
  MR-49, MR-50, MR-53, MR-61, MR-62 đổi theo mã mới: MR-43 và MR-50 nay là "bỏ kiểm miền (gồm hữu hạn)"; MR-62 giữ hai
  khẳng định thứ tự cận. Thêm MR-65 tới MR-73: bỏ miền của từng loại kênh (màu, alpha, mặt nạ), bỏ `lo ≤ hi`, bỏ trần
  bộ nhớ, `run` khai số kênh đỉnh của `ideal`, `outside` chỉ kiểm `outer`, hai đột biến của bộ quét `zip` (không bỏ
  khoảng trắng; không bỏ chuỗi). Kết quả: 73/73 đỏ, home1, bốn lượt nối tiếp: MR-1–18 trên cây của `d7a0ba8`; MR-19–45,
  MR-46–59, MR-60–73 trên `f061a19` (mã giống hệt, chỉ khác một dòng tài liệu của `composite`).
- **Commit trung gian:** `207288e` (miền của `check`, bộ nhớ, bảng xấu và biên, hậu điều kiện; phép so của test chưa đổi)
  chạy `cargo clippy -p macon-engine --all-targets --locked -- -D warnings` và
  `cargo test -p macon-engine --lib graphics::blur_ref` trên home1 (cây `git archive`): 24 qua, 0 hỏng. Bản cuối: 26 qua,
  0 hỏng.
- **Gate** (home1, `remote-check.sh` (thư mục được `touch`), mã ở `03b489f`, đầu lệnh `set -o pipefail`, **đầy đủ, không
  `--skip`**): `cargo fmt --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`,
  `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`, `cargo test --workspace --locked` (37 bộ, 1.667
  qua, 0 hỏng, 32 bỏ qua; lib 1.298 qua, 15 bỏ qua; 10 dòng `SKIPPED-CAPABILITY: msaa-scissor-leak` là lỗi rò scissor đã
  biết của llvmpipe ở 4 mẫu, có probe chạy trong cùng lượt, không phải hỏng), `python3 tools/check_boundaries.py` (OK);
  dòng cuối nguyên văn `REMOTE_EXIT=0`. Cục bộ: `cargo fmt --check`, `generate_codemap.py` rồi `--check`,
  `check_user_docs.py`, `check_boundaries.py` OK. Không chạy job `wasm` (chỉ đổi mã `cfg(test)`).

### 11.3 bl3, bl4: danh sách hiệu ứng `pub(crate)` và kế hoạch khung

**Phạm vi.** bl3: `Effect`, `Blur`, `DropShadow`, `EffectKind`, `check_chain` (`graphics/effect.rs`), `with_effects`,
`effects()` (`display_list/layer.rs`). bl4: `gpu/effect_plan.rs` (`E*`, `T`, thang H-B), `gpu/effect_passes.rs` (pass
P-B), `SKD_fx` và `F` trong `gpu/layer_decide.rs`, gốc neo và biên lớp con nở trong `gpu/layer_bounds.rs`,
`TargetKind::EffectTransient`, `PassGroup::Effect`, `PassWork::Effect`. Không mục nào công khai; bộ vẽ chưa lập pass
hiệu ứng nào.

**Đối chiếu với `main` ở `1badfca` (C-B19).**

1. Điều kiện 5.1 (4) đạt: ADR 0019 trên `main` đã có sửa 11 (màu `DropShadow` không hữu hạn bị từ chối, Q-B15).
2. WP-LAYER trên `main` mới tới `L-b3`, đủ cho bl3 và bl4. `kiểm` của `L-b7` chưa có: `plan_effects` nhận một hàm kiểm
   `Demand` hai phần (target và uniform), người gọi nối sau.
3. Kiểu lưu (3.1): `Option<Arc<[Effect]>>` thay `Option<Arc<[EffectSlot]>>`, cùng cỡ con trỏ, nên `size_of::<Primitive>()`
   không đổi (suy ra từ kiểu, không đo).
4. `EffectPass` khác phác thảo 3.5: nguồn nằm ở `PassDesc::reads` (`validate` dùng chung một danh sách), thêm `step` và
   `divisor`.
5. `LayerShape` không còn `Copy` (#243) và `Primitive::Image` (WP-IMG) không đụng thiết kế. Biên của ảnh trong lớp có
   hiệu ứng: test `effect_layer_bounds_include_images`.

**Test.** Đủ tên của hai hàng `bl3`, `bl4` ở mục 5. `blur_ref_kernel_independent_matches_plan` (nợ của bl1, 11.1 ghi chú
4) nằm ở `gpu/blur_plan/tests.rs`: mọi σ px bội 1/16 từ 0,25 tới 256, bốn bậc `d`, cùng `K`, lệch không quá 1e-7.
100.000 ca CPU của 6.4 là `effect_random_cpu_plan_100k` (`bl12`), chưa có; bl4 có 20.000 ca cho `E*`, lề, `T` và 20.000
ca cho thang.

**A/B (I-B1, 6.3).** home1, llvmpipe, một cổng, hai cây tuần tự: `main` `1badfca` và nhánh `4ed30f4`, cả hai vá bằng
`changes/WP-CLIP-baseline/probe.py` trên bản sao dùng một lần. `rt1_ab --ignored` ghi 164 tệp mỗi cây (81 `.rgba`, 1
`.err`, 82 `.stats`), **164/164 sha256 bằng nhau**. `main` chưa vẽ lớp nên không có cảnh lớp để so.
`ResourceStats::diagnostics` không ghi ở lượt này (bản vá không có); bl3 và bl4 không đổi mã đếm.

**Gate** (home1, mã ở `4ed30f4`): fmt, clippy, doc, `cargo test --workspace --locked -- --skip offscreen_` (lib 1.580 qua,
0 hỏng) và `check_boundaries.py`, `REMOTE_EXIT=0`. Các test tên chứa `offscreen_` để CI của PR chạy.

### 11.4 Sau bl4: việc của #325 không chờ bộ vẽ lớp

**Bước kế tiếp bị chặn (kiểm 2026-12-23, `main` ở `cc482810`).** bl5 cần `L-b4` (mục 5). `main` chưa có bộ vẽ lớp:
không có `gpu/draw/layer.rs`, `Gpu::draw` bỏ qua cả khối lớp. Mã bl5, bl6 đã viết (`50adc29f`, `600f0c3a`, nhánh
`feat/wp-blur-bl5-next`) dựng trên nhánh `feat/wp-layer-b4-next` và sửa chính tệp đó, nên không cherry-pick riêng được.
bl6 cần thêm `L-b5`; bl7 cần `L-b7`; bl8 cần `L-b6`; các bước sau đứng sau chúng.

**#325, từng mục:**

| Mục | Trạng thái |
|---|---|
| `with_effects` cắt danh sách bằng `take(5)` | Xong. `collect_chain` (`graphics/effect.rs`) đọc tối đa 7 phần tử; danh sách hợp lệ dài nhất là 6 (bốn bộ lọc, `Backdrop`, `Refraction`), dài hơn luôn trái luật đếm. Test `collect_chain_never_drops_entries_silently` |
| `allow(dead_code)` và comment cũ | Một phần: bỏ ở các mục bl4 đã dùng (`blur_plan`, `effect_bounds`, `PassWork::Effect`, `PassGroup::Effect`). Bỏ thêm ở `kernel_weights`, `MAX_KERNEL_RADIUS` (11.6). Phần còn lại chờ bộ dựng lớp gọi (bl5) hoặc công khai (bl9) |
| Nhánh `PassWork::Effect` trong `draw.rs` | Xong (11.6): `Gpu::encode_effect` vẽ mọi loại pass; thiếu target hay tham số thì đếm `effects_skipped`, không im lặng |
| Chi phí `effect_anchor` | Chờ bl5: chưa có khung nào gọi. Lớp không hình chạy thêm một lượt `content_bounds` trên toàn nội dung, nên cần đo cảnh này |
| Chạy lại A/B | Đã chạy cho phần encode (11.6). Cảnh lớp: chờ bl5 (6.3) |

**#181:** `Effect`, `with_effects` có ở mức `pub(crate)` (bl3). Ca X2 "5 bộ lọc nội dung" chạy qua `with_effects`
(`with_effects_errors`); 2 `Backdrop`, 2 `Refraction`, `Refraction` không `Backdrop`, `Backdrop` không hình chạy qua
`check_chain` theo thẻ, vì `Effect` chưa có hai biến thể đó (WP-BACKDROP, WP-REFRACT). Còn lại: công khai API (bl9); hàng
X2 của ADR 0019 vẫn ghi mọi ca thuộc WP-LAYER, sửa chữ ADR cần chủ dự án.

### 11.5 Bước nào làm được trước `L-b4`, bước nào bị chặn (kiểm 2026-12-24)

| Bước | Trạng thái | Chặn bởi |
|---|---|---|
| bl0 | Chưa đo đủ | Gốc A/B cảnh lớp cần `L-b4` |
| bl1, bl2, bl3, bl4 | **Xong** (11.1–11.3) | |
| bl5, bl6 | Shader, uniform, pipeline, encode đã có (11.6); mô hình cổng, G-B4 và kit mức pass đã có (11.7). Phần nối vào lớp viết trên nhánh `feat/wp-blur-bl5-layers`, `feat/wp-blur-bl6`, xếp trên PR #379 | `L-b4`; bl6 thêm `L-b5`. |
| bl7..bl14 | Chưa làm | Bước trước và các bước `L-b*` ở bảng mục 5 |

**Ghi cho bl6 (từ eng-layer-b5b):** `ShapeMask::of` (`gpu/compose.rs`) trả `None` khi hình ngoài miền số của mặt nạ. `None` ở đây
không có nghĩa là "không hình": bl6 phải tự cắt theo hộp bao của hình. Lượt ghép của lớp không hiệu ứng được cắt sẵn vì target nằm
trong hộp hình; target của lớp có hiệu ứng thì lớn hơn hộp hình (`T ⊋ S`), nên bỏ mặt nạ mà không cắt sẽ để nội dung ngoài hình
lọt vào ảnh. Cần một test cho ca này.

Sau 11.7, WP-BLUR không còn phần nào làm trước được. Việc làm trước của backdrop và kính ở WP-BACKDROP mục 11 và WP-GLASS A.9.

### 11.6 Encode pass hiệu ứng, không cần bộ vẽ lớp (#325)

**Phạm vi.** `gpu/effect.wgsl` (`fs_blur`, `fs_down`, `fs_up`, `fs_merge`), `gpu/effect_draw.rs` (ô uniform U-B, pipeline tạo
lười, `encode_effect`), nhánh `PassWork::Effect` của `Gpu::encode_plan`. Lấy từ `50adc29f`, `600f0c3a`, bỏ mọi phần sửa
đường lớp. Không API công khai mới.

**Khác bản cũ.** `EffectPass` mang thẳng bước `StepPx` (trường `effect`, thay chỉ số `step`), nên kế hoạch khung đủ dữ liệu
để vẽ: không cần `NodeEffects` hay chỉ số lớp lúc encode. Khi nối vào lớp, bl5 chỉ còn: chọn bậc theo ngân sách, cấp target,
gọi `push_effect_passes`, ghép ảnh cuối.

**Chưa có:** mặt nạ hình `M` ở bước đầu (`mask_*`, `origin`, `flags` có chỗ trong bố trí nhưng shader chưa đọc; cần `L-b5`); bộ
đếm `effect_passes` (pass đã vào `FrameStats::passes`); cổng 8 bit G-B2, ĐO-B3 và G-B4 (cảnh của chúng vẽ qua lớp).

**Test.** `effect_passes_match_reference`: 15 chuỗi (mọi `d`, bậc hạ, σ 256 px, bóng sắc và mờ có offset lẻ, chuỗi bốn bước) qua
`encode_plan` lên đích `Rgba16Float`, so `blur_ref` ở `Store::Exact`; trần `(số pass + 1) / 2048`. Trước khi có mã: đỏ với
"pass hiệu ứng chưa có bộ vẽ". `effect_nodes_share_a_frame_without_mixing`: bốn nút một khung bằng từng bit ảnh vẽ riêng, cả
khi khối uniform chỉ có 3 ô. Bố trí ô: `effect_draw/tests.rs`.

**Kết quả** (laptop, llvmpipe, 2026-12-24, mã ở `6ce1e54e`): lệch lớn nhất so với `blur_ref` là 0,00188 (chuỗi 9 pass; một bước `f16`
ở gần 1 là 0,00049). A/B `rt1_ab` với `main` `e6b12e4d`, vá bằng `probe.py`: 164/164 tệp (ảnh và bộ đếm) cùng sha256; `main` chưa
vẽ lớp nên không có cảnh lớp. Bốn đột biến đều đỏ: bỏ số 0 ngoài biên, `fs_up` lệch nửa texel, đổi dấu offset, ô uniform chồng nhau.
Gate: fmt, clippy, doc, `cargo test --workspace -- --skip offscreen_` (bỏ thêm hai test hết bộ nhớ), `check_boundaries.py` đạt.
Chưa chạy: wasm, di động, WARP (CI của PR), GPU thật.

**Khi ghép với PR #379 (`L-b4`):** `gpu/context/replay.rs` ở đó liệt kê đủ trường của `Gpu`, nên cần thêm một dòng cho trường
mới `effects` (giữ nguyên khi phát lại: pipeline tạo lười lúc encode).

**Câu hỏi về sai số đọc `*Srgb` (đã quyết 2026-12-24, issue #325):** nhận mô hình `Store::Adapter`, mỗi adapter một bộ hằng; xem 11.7.

### 11.7 Phần của bl5, bl6 đã về main trước PR #379 (#241, #325)

PR #379 (`L-b4`, bộ vẽ lớp) chưa merge được. Mục này ghi phần của `feat/wp-blur-bl5-layers` (`9b135266`), `feat/wp-blur-bl6` (`a78c14dc`)
và `feat/wp-layer-b5` (`6b4e603f`) đứng được một mình trên main, và phần phải chờ. Mã đưa về chỉ chạy trong test: không đổi ảnh, API hay
đường vẽ của bản phát hành.

| Phần | Ở đâu | Trạng thái |
|---|---|---|
| Mô hình 8 bit theo adapter: `Store::Adapter`, `AdapterErrors`, `composite` chỉ nhận nền mã 0/255 | `graphics/blur_ref.rs` | **Trên main** |
| Bộ hằng theo adapter, phép dò ghi sRGB có trộn | `gpu/srgb_probe_tests.rs` | **Trên main** |
| G-B4: sha256 của 21 ảnh `Blur`, 13 ảnh `DropShadow` | `graphics/blur_ref/tests.rs` | **Trên main**; PM chưa duyệt ảnh |
| `ε_M`, `mask_within`, `layer.wgsl`, `ShapeMask::of` (của `L-b5`) | WP-LAYER, "Nhật ký eng-split-blur" | **Trên main**, sau `#[cfg(test)]` |
| Kit đột biến mức pass và mức mô hình, `offset_q4.py` | `changes/WP-BLUR-bl5/mut.py`, `changes/WP-BLUR-bl6/` | **Trên main**; đột biến chỉ thấy qua lớp thì kit in "chờ bộ vẽ lớp" |
| `NodeEffects`, `EffectTargets::try_map`, `TreeNode::effects`, bộ đếm `effect_passes` | `gpu/effect_passes.rs`, `gpu/plan.rs` | Chờ #379: chỉ bộ dựng lớp tạo ra giá trị khác `None`, đưa về trước là mã chết |
| Nối `Blur`, `DropShadow` vào lớp; bỏ `allow(dead_code)` | `gpu/draw/layer.rs` | Chờ #379: sửa chính tệp của #379 |
| Cổng G-B2, ĐO-B3, `ideal_line` và `read_color` công khai trong crate | `offscreen/layer_tests/effect_tests.rs`, `shadow_tests.rs` | Chờ #379: cảnh vẽ qua `Gpu::draw` với lớp |
| So byte hai cây `ab.py` (I-B1) | `changes/WP-BLUR-bl5/ab.py` trên nhánh | Chờ #379: bản vá neo vào `offscreen/layer_tests.rs` |
| `BatchKind::MaskedLayer`, ô `ClipPipelines`, `ensure_mask_pipeline`, test ảnh của lớp có hình | `gpu/batch.rs`, `gpu/draw.rs`, `gpu/targets.rs` | Chờ #379: không ai đẩy lượt này nếu chưa có bộ vẽ lớp |

**Khi ghép tiếp.** Nhánh này không thêm xung đột nào cho #379 ngoài `docs/CODEMAP.*` (sinh lại); `gpu/draw.rs` xung đột với main sẵn, do PR #434. Ba nhánh xếp trên nó xung đột ở các tệp đã đưa về
(`blur_ref.rs` và `tests.rs`, `srgb_probe_tests.rs`, `mut.py`; với `L-b5` là `eps_mask.py`, `layer_ref.rs`, `compose.rs`, `pipeline.rs`):
lấy bản của main, rồi thêm `read_color`, `pub(crate)` cho `ideal_line` và `ideal_shift_line`, và bỏ `#[cfg(test)]` ở `LAYER_WGSL`,
`ShapeMask::of`. Mục 11.7, 11.8 của các nhánh ghi phần lớp, đặt sau mục này.

**Hằng theo adapter: đỏ, đã báo, đã quyết (2026-12-25).** Đỏ: bản đầu dùng một cặp hằng (ghi 0,2, đọc 0,35) cho mọi adapter, mà WARP ghi lệch
0,34326 mã (CI Windows của PR #430), vượt 0,2. Đã báo, không tăng hằng. Đã quyết (Opus theo ủy quyền của chủ dự án):

| Adapter | Ghi không trộn | Đọc | Ghi có trộn, nền mã 0 hoặc 255 |
|---|---|---|---|
| llvmpipe, lavapipe (Vulkan) | 0,2 | 0,35 | 0,2 |
| WARP (D3D12) | 0,35 | 0,001 | 0,35 |
| Adapter chưa đo | đỏ | đỏ | đỏ |

- Trần bề rộng 24 mã và Q4 = 3 không đổi. Bộ hằng ở `blur_ref::AdapterErrors`; `gpu::srgb_probe_tests::adapter_errors` là chỗ duy nhất chọn theo
  adapter, cho cả G-B2 lẫn G-K2. G-K2 giữ `ε_q` 0,16 của llvmpipe (WP-BACKDROP 6.1): hai cổng làm tròn cùng số đo lên hai mức khác nhau.
- Ghi có trộn chỉ xét nền mã 0 và 255. Nền khác gộp thêm sai số đọc đích (llvmpipe 0,3795, lavapipe của CI 0,39209, đều ở nền mã 96), không dùng ở
  bl5: `composite` trả lỗi với nền đó.
- Phép dò `measure_exact_blend`: hai định dạng, ít nhất 1.024 điểm giữa mỗi cặp mã trong tầm của từng kênh (test đếm và khẳng định). Nền 255:
  nguồn đen `v = 0`, `a = 1 − decode(p)`, và nguồn `(decode(220)·a, decode(40)·a, decode(40)·a)`. Nền 0: `a = decode(p)`, nguồn trắng và
  nguồn đỏ đó.

| llvmpipe (LLVM 20.1.2), laptop và home1 (cùng số), 2026-12-25; hai định dạng cho cùng số | `ε_q` màu có trộn | Ít nhất, điểm mỗi cặp mã |
|---|---|---|
| Nền 0, nguồn trắng | 0,15772 | 1.024 |
| Nền 0, nguồn đỏ | 0,15799 | 1.174 |
| Nền 255, nguồn đen | 0,15770 | 1.024 |
| Nền 255, nguồn đỏ (cảnh đỏ/trắng của cổng) | 0,15831 (giá trị 55,3417, GPU 56) | 1.046 |

- **WARP: đã đo trong CI Windows của main** (11.8): nhiều nhất 0,34387 trên nền 0, 0,34321 trên nền 255, dưới trần 0,35. Cảnh của `bl5` trên WARP chờ #379.
- Bề rộng khoảng với hằng của WARP (tính bằng script A.4, chỉ thay `ε_q` và thêm sai số đọc; cảnh 64 × 64 ở bảy σ và 61 × 53 ở ba σ): đỏ/trắng 11,
  đen/trắng 22, trắng/đen 3 mã, đều dưới 24.

**A.4 chạy lại** (script của phụ lục A, `eps` ghi 0,2 và đọc 0,35; chữ "eps_q = 0,4" trong đầu ra là chữ cố định của script). G-B1 không đổi: đạt hết.

| Cặp màu | Bề rộng khoảng max, mã (mô hình cũ) | Lý tưởng ngoài khoảng, max |
|---|---|---|
| đỏ/trắng | 13 (11) | 1 |
| đen/trắng | 22 (22) | 7 (σ 8 px) |
| trắng/đen | 6 (3) | 1 |

**A.5 chạy lại.** Đột biến nào mô hình cũ bắt bằng ảnh thì mô hình mới vẫn bắt ở ít nhất một cặp màu của cổng. Có hai chỗ hẹp đi: cắt nhân `3σ'` ở
σ 12 px chỉ còn đen/trắng bắt; `Up` gần nhất và `Up` lệch nửa texel ở σ 48 px chỉ trắng/đen bắt. Cắt nhân ở σ 48 px không bắt được bằng ảnh, như
trước; `blur_kernel_cut_4_sigma` giữ ca đó.

**Đột biến.** Trên cây chưa có bộ vẽ lớp, kit chạy với test mức pass (`gpu::draw::effect_tests`, target `Rgba16Float`) và test của mô hình
(home1, llvmpipe LLVM 20.1.2, 2026-12-25). `changes/WP-BLUR-bl5/mut.py`: 18/18 đỏ, 3 chờ bộ vẽ lớp (PB-10, PB-14, X13 σ trên 64 px).
`changes/WP-BLUR-bl6/mut.py`: 14/14 đỏ, 5 chờ (PB-8, PB-25, PB-30, ghép ảnh nội dung thay ảnh cuối, bóng dưới ngưỡng σ). Các đột biến PB-* đỏ ở đây
nhờ `effect_passes_match_reference` hoặc `effect_nodes_share_a_frame_without_mixing`, không phải nhờ cổng 8 bit G-B2; G-B2 chạy lại sau #379.

| Đột biến của mô hình cổng | Bắt bởi |
|---|---|
| MH-1 trần ghi có trộn của llvmpipe 0,15 (dưới số đo) | `blended_store_errors_on_exact_backgrounds_of_the_software_adapter`, `blur_limits_are_the_decided_numbers`, `srgb_errors_of_one_adapter_do_not_cover_the_other` |
| MH-2 llvmpipe lấy bộ của WARP | `srgb_errors_of_the_software_adapter`, `srgb_errors_only_for_measured_adapters`, `srgb_errors_of_one_adapter_do_not_cover_the_other` |
| MH-3 adapter lạ mượn trần của llvmpipe | `srgb_errors_only_for_measured_adapters` |
| MH-4, MH-5, MH-6 `composite` nhận mọi nền; nền 254; nền 1 | `adapter_composite_takes_exact_backgrounds_only` (thử 1, 30, 96, 254 ở từng kênh) |
| MH-7 lần ghép dùng `ε_q` không trộn | `adapter_composite_uses_the_blend_error` |
| MH-8 phép dò đọc nhầm mã GPU một bậc | `blended_store_errors_on_exact_backgrounds_of_the_software_adapter`, `blend_error_detects_a_store_above_the_limit` |

**G-B4.** `blur_golden_scenes_pinned` ghim 21 ảnh (bảy σ × ba cặp màu), `dropshadow_golden_scenes_pinned` ghim 13 ảnh (bốn σ × ba cặp màu
và một chuỗi bốn bước). Mọi giá trị trước làm tròn cách `x,5` ít nhất `1e-9` mã, nên không cảnh nào cần dung sai 1 mã. Ảnh PNG ghi ra
`target/blur-golden/` khi ảnh đổi, hoặc khi đặt `MACON_BLUR_GOLDEN_PNG`; **PM chưa duyệt ảnh**.

**Q4 không đạt với bóng σ nhỏ có offset lẻ pixel** (khảo sát và khuyến nghị: 11.8). Lệch do thuật toán của kế hoạch, không phải do GPU:
3.7 dịch ảnh bóng đã mờ bằng song tuyến, phép đó làm mờ thêm một chút, còn lý tưởng dịch chính nhân Gaussian. Tính bằng `f64`, không lượng
tử trung gian (`changes/WP-BLUR-bl6/offset_q4.py`), lệch lớn nhất theo mã:

| σ (px) | 0,25 | 0,5 | 1 | 1,5 | 2 | 2,5 | 3 | 4 |
|---|---|---|---|---|---|---|---|---|
| offset (5,5; −3,25) | 101 | 52 | 17 | 7 | 4 | 3 | 2 | 1 |
| offset (5; −3) | 0 | 0 | 0 | 0 | 1 | 1 | 0 | 1 |

Trần Q4 ở `d = 1` là 3 mã, nên σ dưới khoảng 2,5 px trượt khi offset lẻ. Test G-B1 của bl1 không thấy vì bóng nhỏ nhất ở đó là σ 2 px với offset
(1,5; 3), chỉ lẻ một trục. G-B2 vẫn đạt vì nó so GPU với đúng thuật toán này. Cách sửa có thể là đưa phần lẻ của offset vào nhân của `H` và `V` ở `d = 1`; việc đó
đổi 3.7, bố trí uniform (nhân không còn đối xứng) và `blur_ref`, nên chưa làm. Không đổi ngưỡng nào.

**Cổng.** home1, llvmpipe (LLVM 20.1.2), 2026-12-25, sau khi gộp main `4cb99cf7`: fmt, clippy, doc, `check_boundaries.py`, CODEMAP, `check_user_docs.py` và test
Python đạt; `cargo test --workspace --locked` với `MACON_REQUIRE_GPU=1`: 2.549 qua, 0 hỏng, 46 bỏ qua (`ignored`), loại bằng `--skip`: `offscreen_`,
`gpu_out_of_memory_is_an_error_not_a_panic`. Chưa chạy: wasm, di động, WARP (CI của PR), GPU thật.

### 11.8 Q4 cho bóng nhỏ có offset lẻ: khảo sát và khuyến nghị (#325, 2026-12-25)

**Trạng thái:** đã chọn cách M (review độc lập, 2026-12-25); làm trong `bl6`. Giới hạn Q4 (3 mã ở `d = 1`) giữ nguyên, không có ngoại lệ. Chưa đổi thuật toán đang chạy hay shader. Mô hình: `changes/WP-BLUR-bl6/phase_q4.py`
(`f64`, không lượng tử; `--check` so số ghim). Test CPU `blur_ref_dropshadow_fractional_offset_exceeds_q4` ghim phần đang hở, đỏ khi thuật toán đổi.
Test CPU `blur_ref_shadow_kernel_meets_q4_without_a_jump` kiểm cách M (`shadow_kernel`, hàm thuần, chưa nối bộ vẽ).

Cảnh: rect 40 × 40, vạch 1 px và 2 px, một pixel; bóng đen trên nền trắng và trắng trên đen; phần lẻ của offset trên lưới 1/8 px, mọi cặp hai
trục. Mỗi cách là một họ trọng số một trục theo σ và phần lẻ `r`. Số đọc là số texel bóng mỗi pixel của `H`, `V` và `Merge` cộng lại
(trần, `K = ⌈4σ⌉`).

**Lệch lớn nhất (mã) so Gauss rời rạc**, mốc của Q4 hiện nay (6.2 (a)):

| Cách | σ 0,25 | 0,3 | 0,4 | 0,5 | 0,75 | 1 | 1,5 | 2 | 2,5 | 3 | 4 | 8 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A. Hiện nay: nhân rời rạc rồi dịch song tuyến | 124 | 86 | 59 | 65 | 33 | 18 | 8 | 5 | 3 | 2 | 1 | 1 |
| B. Nhân rời rạc lệch pha (cách sửa đã review) | 1 | 0 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| C. Tích phân Gauss trên pixel nguồn (`erf`), lệch pha | 95 | 85 | 55 | 29 | 13 | 7 | 3 | 2 | 1 | 1 | 1 | 1 |
| D. Tích phân trên cả pixel nguồn và đích, lệch pha | 158 | 141 | 83 | 52 | 23 | 12 | 6 | 3 | 2 | 2 | 1 | 1 |
| F. Trộn A sang B khi σ đi từ 0,25 tới 0,5 px | 124 | 81 | 33 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **M. B từ 0,25 px; dưới 0,25 px nối dần từ bóng sắc** | 1 | 0 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |

**Bước nhảy, chi phí, và so với `Blur`:**

| Cách | Nhảy ở ngưỡng 0,25 px | Bước lớn nhất khi σ tăng 1/32 px | Số đọc ở σ 0,5 / 1 / 2 / 8 | Offset nguyên: lệch so `Blur` cùng σ (0,5 / 1 / 2 px) |
|---|---|---|---|---|
| A | 4 | 25 | 14 / 22 / 38 / 134 | 0 / 0 / 0 |
| B | **124** | 27 | 13 / 21 / 37 / 133 | 0 / 0 / 0 |
| C | **84** | 22 | 13 / 21 / 37 / 133 | **27 / 6 / 2** |
| D | **162** | 11 | 17 / 25 / 41 / 137 | **42 / 11 / 3** |
| F | 4 | 25 | 13 / 21 / 37 / 133 | 0 / 0 / 0 |
| **M** | 4 | 27 | 13 / 21 / 37 / 133 | 0 / 0 / 0 |

- **Nếu giữ bóng dưới 0,25 px là bản dịch song tuyến thì không cách nào vừa liên tục ở ngưỡng vừa đạt 3 mã ngay từ 0,25 px:** bản dịch đó lệch Gauss rời rạc
  124 mã (127 trên lưới offset 1/32 px). M bỏ ràng buộc này: phần chuyển tiếp nằm dưới 0,25 px.
- **`erf` (C, D) không giải quyết được.** Nó chỉ liên tục khi σ về 0, còn ngưỡng đồng nhất nằm ở 0,25 px. Nó còn làm bóng khác `Blur` cùng σ kể cả khi
  offset nguyên. Muốn dùng thì phải đổi luôn trọng số của `Blur`, ngưỡng 0,25 px và mốc Q4.
- **Đổi mốc sang Gauss liên tục không cứu cách hiện nay:** với mốc `erf` của C, A vẫn lệch 12 mã ở σ 1 px và 38 ở 0,5 px; với mốc của D là 11 và 42.
  Con số "12 so với 5 mã" trong bình luận issue tái hiện được với mốc D và riêng offset (5,5; −3,25).
- **Bước 25 mã mỗi 1/32 px không phải lỗi của F hay M:** `Blur` hiện nay cũng đổi nhanh như vậy quanh σ 0,31 px. Chia nhỏ tới 1/128 px thì A, B và F đều 7 mã.
- **Mốc kết thúc trộn của F:** 0,375 / 0,5 / 0,625 / 0,75 / 1 px đều cho bước 25, và đạt 3 mã từ σ 0,375 / 0,5 / 0,59 / 0,69 / 0,84 px. Mốc nào cũng
  còn một khoảng σ vượt 3 mã, nên bỏ F.
- **Đã thử và bỏ:** D với σ² trừ 1/6 (bước 133 mã quanh σ 0,41 px); giữ A nhưng thu nhỏ σ để bù phần song tuyến làm mờ thêm (không cần đổi shader, nhưng còn
  5 mã ở σ 1 px, 57 ở 0,5 px, bước 43).
- **Bậc `d > 1`:** không cần đổi. Offset lẻ, σ 9 tới 48 px, lệch nhiều nhất 2 mã (trần 8).

**Chọn M.** Bóng `d = 1`, từng trục, `r` là phần lẻ của offset:

- `σ ≥ 0,25` px: Gauss rời rạc lấy mẫu tại `j − r`, cắt `⌈4σ⌉`, chuẩn hoá (cách B).
- `0 ≤ σ < 0,25` px: vẫn dịch song tuyến trong `Merge` như bóng sắc, chỉ thay phần lẻ `r` bằng `m'`. Với `m = min(r, 1 − r)`, `t = σ/0,25`,
  `q = 1/(1 + e^{8(1 − 2m)})`: `m' = ((1 − t)·m^{1/2,4} + t·q^{1/2,4})^{2,4}`; `r > 0,5` dùng `1 − m'`; `r = 0` giữ 0. `q` là trọng số texel xa của B ở đúng 0,25 px;
  mũ 1/2,4 để mã sRGB đổi đều theo σ (trộn tuyến tính cho bước 38 mã). Không thêm pass, lần đọc hay lề.
- Bậc `d > 1` không đổi.

Quét σ mỗi 1/64 px từ 0 tới 2,5 px (thêm 3, 4, 8 px), offset mỗi 1/32 px, cỡ bóng 1, 2, 40 px ở mọi cặp hai trục:

| Kiểm | Kết quả |
|---|---|
| Lệch lớn nhất so Gauss rời rạc, σ từ 0,25 px | 1 mã (Q4: 3) |
| Nhảy khi σ qua 0,25 px | 4 mã, bằng hiện nay |
| Bước lớn nhất khi σ tăng 1/32 px: dưới ngưỡng / vắt qua ngưỡng / từ 0,25 px | 17 / 11 / 27 mã (hiện nay 25 từ 0,25 px) |
| Tổng trọng số; đối xứng `r` với `1 − r` | sai dưới 1e-15 |
| σ = 0, và offset nguyên ở mọi σ | đúng bằng hiện nay |
| **Giá:** bóng `0 < σ < 0,25` px, offset lẻ, so với bóng sắc hiện nay | tăng dần từ 0 tới 119 mã ở σ 15/64 px |

**Hệ quả ở dưới 0,25 px.** Lý tưởng của `blur_ref::ideal` cho bóng sắc là dịch song tuyến (C-B16), nên với mốc đó M lệch tới 119 mã khi `0 < σ < 0,25` px. Q4 so với Gauss
nên không áp ở đây; `bl6` phải đổi định nghĩa C-B16 cho khoảng này, và giữ nó bằng phép kiểm hai đầu và bước. ADR 0019 QĐ-1 ghi bóng dưới ngưỡng "vẫn là bóng sắc dịch
`offset`": câu làm rõ về `m'` đã ghi ở QĐ-1 và ở hàng C-B16 (mục 1) dưới dạng **đề nghị**, chưa quyết; phải quyết trước khi `bl6` merge.

**Làm trong `bl6`:**

1. `graphics/blur_ref.rs`: nối `shadow_kernel` vào `run`; `Merge` của bóng `d = 1` mờ chỉ dịch phần nguyên, của bóng sắc dịch phần nguyên cộng `m'`; `ideal` của bóng sắc đổi theo
   định nghĩa mới. Đổi test ghim phần hở thành cổng Q4 từ σ 0,25 px.
2. `gpu/blur_plan.rs`: `shadow_weights(σ_px, r)`, dài nhất `2K + 2 = 66` (`K ≤ 32` ở `d = 1`), vừa 132 chỗ của U-B: `SIZE` 624 không đổi. Bóng sắc: tính `m'` ở CPU, đưa vào
   offset của `Merge`.
3. `gpu/effect.wgsl`: entry mới cho nhân không đối xứng; **không** sửa `fs_blur`, để `Blur` giữ nguyên từng byte. `gpu/effect_draw.rs`: `H` nhận `r_x`, `V` nhận
   `r_y`, `Merge` nhận phần nguyên của offset. Vết không rộng ra (`K + 1` như nhân cộng song tuyến), nên lề và `T` không đổi.
4. Ghim lại G-B4 của các ảnh bóng có offset lẻ, PM xem ảnh. Chạy lại bề rộng khoảng G-B2 (A.4) với nhân mới (chưa tính).
5. Đột biến: đổi dấu `r`; đổi chỗ `r_x`, `r_y`; bỏ `m'` (`t = 0`); luôn dùng `q` (`t = 1`); trộn tuyến tính thay mũ 1/2,4; `Merge` còn dịch phần lẻ khi σ ≥ 0,25 px; dùng nhân
   lệch pha ở `d > 1`. Mỗi cái phải đỏ.

**Việc còn lại của #325:**

| Mục | Trạng thái (2026-12-25) |
|---|---|
| Sai số ghi có trộn của WARP trên nền 0 và 255 | **Xong.** CI Windows của main (`fe7ee82e`, lượt 51762640137): nhiều nhất 0,34387 (nền 0, nguồn đỏ); nền 255 là 0,34321. Trần 0,35 giữ, dư 0,006 |
| Q4 của bóng offset lẻ | Đã chọn cách M, có mô hình và test CPU; làm trong `bl6` |
| Ba điều kiện G-B2 của `bl5`; chi phí `effect_anchor`; A/B cảnh lớp | Chờ PR #379: chưa có khung nào vẽ lớp |
| `allow(dead_code)` còn lại của phần hiệu ứng | Chờ #379 (mã được gọi) và `bl9` (công khai) |
| Hình ngoài miền số của mặt nạ (11.5) | Chờ `bl6`: cần lớp có hình |
| Duyệt 34 ảnh G-B4 | Chờ PM xem ảnh |
| Chữ X2 của ADR 0019 | Chờ `bl9` và chủ dự án (sửa ADR) |

## Phụ lục A. Mô hình Python đã chạy (cục bộ, ngoài repo, không ghi tệp vào repo)

Python 3.10.11, numpy 2.2.6 (chỉ A.4, A.5). Mỗi script chạy trong một thư mục tạm, lệnh
`PYTHONIOENCODING=utf-8 python <tệp>` (biến môi trường ghi ở từng mục). Script chép nguyên văn; kết quả là đầu ra
nguyên văn của lần chạy cuối (sau mọi sửa ghi ở mục 10). "Toạ độ khung" trong chú thích của script là toạ độ tính từ
gốc lưới; kết quả chỉ phụ thuộc pha so với lưới nên đúng cho gốc neo `a` của 3.3. Số học bộ nhớ, tầm và thang dùng
`fractions.Fraction`/số nguyên; A.4, A.5 dùng `f64` của numpy; A.7 dùng số nguyên và `struct` (mã hoá ô
uniform như CPU sẽ ghi).

### A.1 Tầm `reach`, lề `DropShadow` (3.3, 3.4, C-B6, C-B16)

```python
"""A.1: tầm ảnh hưởng (reach) của một bước làm mờ và lề của DropShadow, vét cạn bằng Fraction.

Thuật toán 1D (một trục; hai trục độc lập vì mọi phép tách được):
- d = 1: out(p) đọc nguồn q trong [p - K, p + K], K = ceil(CUT sigma), CUT = 4 (A.4).
- d > 1: Down hộp d x d neo bội d theo toạ độ khung (khối j = [d j, d j + d - 1]);
  Gauss ở 1/d với K = ceil(CUT sigma / d); Up song tuyến tại u = (p + 0,5)/d - 0,5
  (đọc j0 = floor(u) trọng số 1 - f, j0 + 1 trọng số f; chỉ tính trọng số khác 0).
- DropShadow: mẫu alpha tại tâm dịch (p + 0,5 - s), tức u = (p + 0,5 - s)/d - 0,5 song tuyến; sắc
  (không mờ) là d = 1, K = 0.
"""
from fractions import Fraction as F
import math, random

def ceil(x):
    return -((-x.numerator) // x.denominator) if isinstance(x, F) else math.ceil(x)

def floor(x):
    return x.numerator // x.denominator if isinstance(x, F) else math.floor(x)

def footprint(p, d, K, s=F(0)):
    """Tập nguồn q (toạ độ full-res) có ảnh hưởng khác 0 lên out(p)."""
    if d == 1:
        u = F(p) - s                       # (p + 0,5 - s) - 0,5
    else:
        u = (F(p) + F(1, 2) - s) / d - F(1, 2)
    j0 = floor(u)
    f = u - j0
    js = [j0] if f == 0 else [j0, j0 + 1]
    out = set()
    for j in js:
        for k in range(j - K, j + K + 1):
            if d == 1:
                out.add(k)
            else:
                out.update(range(d * k, d * k + d))
    return out

def extents(d, K, s=F(0)):
    """(left, right): left = max(q - p) (nguồn bên phải), right = max(p - q); vét cạn một chu kỳ."""
    period = d if s.denominator == 1 else d * s.denominator
    lft = rgt = -10**9
    for p in range(0, 4 * period + 1):
        fp = footprint(p, d, K, s)
        lft = max(lft, max(q - p for q in fp))
        rgt = max(rgt, max(p - q for q in fp))
    return lft, rgt

CUT = 4

def reach_level(sigma_px, d):
    """Tầm của cài đặt ở bậc d (công thức): d = 1: K; d > 1: d K + 3d/2 - 1."""
    K = ceil(CUT * sigma_px / d) if d > 1 else ceil(CUT * sigma_px)
    return K if d == 1 else d * K + 3 * d // 2 - 1

def reach(sigma_px):
    """reach(sigma) của ADR 0019 QĐ-12: tầm ở bậc thô nhất d = 8."""
    return reach_level(sigma_px, 8)

# (1) Công thức tầm theo bậc khớp vét cạn, mọi d, K nhỏ.
for d in (1, 2, 4, 8):
    for K in range(0, 13):
        l, r = extents(d, K)
        want = K if d == 1 else d * K + 3 * d // 2 - 1
        assert (l, r) == (want, want), (d, K, l, r, want)
print("(1) tầm theo bậc: d=1 -> K; d>1 -> dK + 3d/2 - 1; đối xứng; khớp vét cạn d in {1,2,4,8}, K in 0..12")

# (2) reach(sigma) (bậc d = 8) >= tầm ở mọi bậc d <= 8 và >= ceil(3 sigma), lưới sigma bước 1/16 px tới 256 px.
worst = None
for n in range(4, 256 * 16 + 1):           # sigma từ 0,25 px (SIGMA_IDENTITY_PX) tới 256 px
    s = F(n, 16)
    r8 = reach(s)
    assert r8 >= ceil(3 * s)
    for d in (1, 2, 4):
        assert r8 >= reach_level(s, d), (s, d)
    gap = r8 - ceil(3 * s)
    worst = max(worst or (0, 0), (gap, float(s)))
print("(2) reach(sigma) = 8 ceil(4 sigma/8) + 11 >= tầm mọi bậc và >= ceil(3 sigma) trên lưới 1/16 px, 0,25..256 px;"
      f" chênh lớn nhất so ceil(3 sigma): {worst[0]} px (tại sigma {worst[1]} px)")
for s in (F(1, 4), F(1, 2), 1, 2, 4, 8, 10, 12, 16, 24, 32, 48, 64, 128, 256):
    s = F(s)
    print(f"    sigma {float(s):7.3f} px: ceil(3s) = {ceil(3*s):4d}, d1 {reach_level(s,1):4d}, d2 {reach_level(s,2):4d},"
          f" d4 {reach_level(s,4):4d}, reach = d8 {reach(s):4d}, 8 ceil(3s/8)+11 = {8*ceil(3*s/8)+11:4d}")

# (3) Lề DropShadow của ADR (left = ceil(r - dx)+, right = ceil(r + dx)+) phủ vết thật ở mọi bậc,
#     dx hữu tỉ ngẫu nhiên (cả âm, cả nguyên), seed cố định.
rng = random.Random(20261220)
def pos(x):
    return max(0, x)
cases = 0
tight = 0
for _ in range(3000):
    sharp = rng.random() < 0.25
    s_px = F(rng.randrange(4, 64 * 16), 16)
    dx = F(rng.randrange(-40 * 8, 40 * 8 + 1), 8)
    if sharp:
        levels = [(1, 0)]
        r = 0
    else:
        r = reach(s_px)
        levels = [(1, ceil(CUT * s_px))] + [(d, ceil(CUT * s_px / d)) for d in (2, 4, 8)]
    for d, K in levels:
        l, rr = extents(d, K, dx)
        # vết của merge gồm cả chính C tại p (hợp với đồng nhất): lề >= 0
        out_left = pos(l)     # bóng tràn sang trái của R: nguồn ở bên phải p
        out_right = pos(rr)
        assert out_left <= pos(ceil(r - dx)), (d, K, dx, r, l)
        assert out_right <= pos(ceil(r + dx)), (d, K, dx, r, rr)
        if d == 8 and dx.denominator == 1 and (out_left, out_right) == (pos(ceil(r - dx)), pos(ceil(r + dx))):
            tight += 1
        cases += 1
print(f"(3) lề DropShadow của ADR phủ vết thật: {cases} tổ hợp (bậc x dx x sigma, 25% sắc), 0 vi phạm;"
      f" bằng đúng ở d = 8, dx nguyên: {tight} ca")

# (4) Ví dụ số của ADR QĐ-12 với reach thật: base [0,0,100,100], scale 1, [Blur(10), DropShadow((0,4), 8)].
r10, r8_ = reach(F(10)), reach(F(8))
print(f"(4) reach(10) = {r10}, reach(8) = {r8_}; insets [Blur 10, DS (0,4) 8] = "
      f"({r10 + r8_}, {r10 + r8_ - 4}, {r10 + r8_}, {r10 + r8_ + 4}) (ADR với reach = 3 sigma: (54, 50, 54, 58))")
```

```text
(1) tầm theo bậc: d=1 -> K; d>1 -> dK + 3d/2 - 1; đối xứng; khớp vét cạn d in {1,2,4,8}, K in 0..12
(2) reach(sigma) = 8 ceil(4 sigma/8) + 11 >= tầm mọi bậc và >= ceil(3 sigma) trên lưới 1/16 px, 0,25..256 px; chênh lớn nhất so ceil(3 sigma): 272 px (tại sigma 254.3125 px)
    sigma   0.250 px: ceil(3s) =    1, d1    1, d2    4, d4    9, reach = d8   19, 8 ceil(3s/8)+11 =   19
    sigma   0.500 px: ceil(3s) =    2, d1    2, d2    4, d4    9, reach = d8   19, 8 ceil(3s/8)+11 =   19
    sigma   1.000 px: ceil(3s) =    3, d1    4, d2    6, d4    9, reach = d8   19, 8 ceil(3s/8)+11 =   19
    sigma   2.000 px: ceil(3s) =    6, d1    8, d2   10, d4   13, reach = d8   19, 8 ceil(3s/8)+11 =   19
    sigma   4.000 px: ceil(3s) =   12, d1   16, d2   18, d4   21, reach = d8   27, 8 ceil(3s/8)+11 =   27
    sigma   8.000 px: ceil(3s) =   24, d1   32, d2   34, d4   37, reach = d8   43, 8 ceil(3s/8)+11 =   35
    sigma  10.000 px: ceil(3s) =   30, d1   40, d2   42, d4   45, reach = d8   51, 8 ceil(3s/8)+11 =   43
    sigma  12.000 px: ceil(3s) =   36, d1   48, d2   50, d4   53, reach = d8   59, 8 ceil(3s/8)+11 =   51
    sigma  16.000 px: ceil(3s) =   48, d1   64, d2   66, d4   69, reach = d8   75, 8 ceil(3s/8)+11 =   59
    sigma  24.000 px: ceil(3s) =   72, d1   96, d2   98, d4  101, reach = d8  107, 8 ceil(3s/8)+11 =   83
    sigma  32.000 px: ceil(3s) =   96, d1  128, d2  130, d4  133, reach = d8  139, 8 ceil(3s/8)+11 =  107
    sigma  48.000 px: ceil(3s) =  144, d1  192, d2  194, d4  197, reach = d8  203, 8 ceil(3s/8)+11 =  155
    sigma  64.000 px: ceil(3s) =  192, d1  256, d2  258, d4  261, reach = d8  267, 8 ceil(3s/8)+11 =  203
    sigma 128.000 px: ceil(3s) =  384, d1  512, d2  514, d4  517, reach = d8  523, 8 ceil(3s/8)+11 =  395
    sigma 256.000 px: ceil(3s) =  768, d1 1024, d2 1026, d4 1029, reach = d8 1035, 8 ceil(3s/8)+11 =  779
(3) lề DropShadow của ADR phủ vết thật: 9768 tổ hợp (bậc x dx x sigma, 25% sắc), 0 vi phạm; bằng đúng ở d = 8, dx nguyên: 302 ca
(4) reach(10) = 51, reach(8) = 43; insets [Blur 10, DS (0,4) 8] = (94, 90, 94, 98) (ADR với reach = 3 sigma: (54, 50, 54, 58))
```

### A.2, A.3 Bộ nhớ và chi phí đọc (3.5, 7.1, C-B4)

```python
"""A.2 số học bộ nhớ, A.3 mô hình chi phí (số tính, Fraction; không phải số đo)."""
from fractions import Fraction as F
import math

MIB = 1 << 20

def ceil(x):
    x = F(x)
    return -((-x.numerator) // x.denominator)

CUT = 4

def reach(s):
    return 8 * ceil(F(CUT) * F(s) / 8) + 11

def d_sigma(s):
    for d in (1, 2, 4, 8):
        if F(s) / d <= 8:
            return d
    return 8

def align8(x0, y0, x1, y1):
    return (8 * math.floor(x0 / 8), 8 * math.floor(y0 / 8), 8 * ceil(F(x1, 8)), 8 * ceil(F(y1, 8)))

def mib(b):
    return float(F(b) / MIB)

print("(A.2a) số của ADR 0019 mục 6 (hai target ở 1/d, 4 B/px), kiểm lại:")
for name, (w, h) in (("1080p", (1920, 1080)), ("1440p", (2560, 1440))):
    row = []
    for d in (1, 2, 4, 8):
        b = 2 * (w // d) * (h // d) * 4
        row.append(f"d={d}: {b} B = {mib(b):.4f} MiB")
    print(f"   {name}: " + "; ".join(row))

print("(A.2b) thiết kế kế hoạch: lớp phủ cả đích, Blur sigma, T = align8(D nới reach); byte hiệu ứng (ngoài target"
      " nội dung C) và đỉnh của lớp (C + hiệu ứng):")
for name, (w, h) in (("1080p", (1920, 1080)), ("1440p", (2560, 1440))):
    for s in (4, 8, 16, 32, 64, 96, 128, 192, 256):
        d = d_sigma(s)
        r = reach(s)
        x0, y0, x1, y1 = align8(-r, -r, w + r, h + r)
        tw, th = x1 - x0, y1 - y0
        full = tw * th * 4
        if d == 1:
            fx = full                      # X
        else:
            fx = 2 * (tw // d) * (th // d) * 4   # L1, L2
        peak = full + fx
        print(f"   {name} sigma {s:3d} px: d={d}, reach {r}, T {tw}x{th} (+{tw*th/(w*h)-1:.2%} so D),"
              f" hiệu ứng {fx} B = {mib(fx):.2f} MiB, đỉnh lớp {peak} B = {mib(peak):.2f} MiB")

def ins_ds(r, dx, dy):
    """Lề DropShadow của ADR 0019 QĐ-12: (trái, trên, phải, dưới)."""
    pos = lambda v: max(0, ceil(v))
    return (pos(r - dx), pos(r - dy), pos(r + dx), pos(r + dy))

def target_of(V, KD, ins):
    """T = align8((V nới ins) giao (KD nới swap(ins))), kế hoạch 3.4; V, KD = (x0, y0, x1, y1)."""
    l, t, r_, b = ins
    a = (V[0] - l, V[1] - t, V[2] + r_, V[3] + b)
    c = (KD[0] - r_, KD[1] - b, KD[2] + l, KD[3] + t)      # swap(ins) = (phải, dưới, trái, trên)
    x0, y0, x1, y1 = max(a[0], c[0]), max(a[1], c[1]), min(a[2], c[2]), min(a[3], c[3])
    return align8(x0, y0, x1, y1)

print("(A.2c) DropShadow toàn đích (trường hợp xấu), sigma 8 px (d=1) offset (0, 4) và 16 px (d=2) offset (0, 8),"
      " 1080p, T theo 3.4:")
w, h = 1920, 1080
for s, dx, dy in ((8, 0, 4), (16, 0, 8)):
    d = d_sigma(s)
    r = reach(s)
    x0, y0, x1, y1 = target_of((0, 0, w, h), (0, 0, w, h), ins_ds(r, dx, dy))
    tw, th = x1 - x0, y1 - y0
    full = tw * th * 4
    if d == 1:
        fx = 2 * full                      # X, Z
    else:
        fx = full + 2 * (tw // d) * (th // d) * 4   # X + L1 + L2
    print(f"   sigma {s} px d={d}: ins {ins_ds(r, dx, dy)}, T {tw}x{th}, hiệu ứng {fx} B = {mib(fx):.2f} MiB,"
          f" đỉnh lớp {full + fx} B = {mib(full + fx):.2f} MiB")

print("(A.2d) cảnh S-DS: một dòng chữ 320 x 24 dp ở scale 1 đặt tại gốc (bội 8), cửa sổ 1280 x 720,"
      " DropShadow offset (0, 2) dp, sigma 4 dp:")
s, dy = 4, 2
r = reach(s)
x0, y0, x1, y1 = target_of((0, 0, 320, 24), (-1000, -1000, 1280, 720), ins_ds(r, 0, dy))
tw, th = x1 - x0, y1 - y0
full = tw * th * 4
print(f"   reach {r}, ins {ins_ds(r, 0, dy)}, T {tw}x{th}, ba target full-res (C, X, Z) {3*full} B = {mib(3*full):.3f} MiB")

print("(A.3) mô hình chi phí: lần đọc texel (textureLoad, nhân chính xác, không mẹo song tuyến) mỗi pixel full-res;"
      " so mô hình mẹo song tuyến của ENGINE-FX-PLAN 4.4 (ceil(3 sigma/d) + 1 mỗi pass):")
for s in (1, 2, 4, 8, 12, 16, 24, 32, 48, 64, 128, 256):
    d = d_sigma(s)
    if d == 1:
        K = ceil(CUT * F(s))
        loads = 2 * (2 * K + 1)
        writes = F(2)
        passes = 2
    else:
        K = ceil(F(CUT * s, d))
        loads = 1 + 4 + F(2 * (2 * K + 1), d * d)
        writes = F(3, d * d) + 1
        passes = 4
    fx = 2 * ceil(F(3 * s, d) + 1) * F(1, d * d) if d > 1 else 2 * ceil(F(3 * s) + 1)
    mloads = float(loads * 1920 * 1080 / F(10**6))
    print(f"   sigma {s:3d} px: d={d}, K={K}, pass {passes}, đọc/px {float(loads):7.3f}, ghi/px {float(writes):.4f},"
          f" 1080p {mloads:8.2f} M lần đọc; mô hình FX (chỉ pass mờ) {float(fx):.3f}/px")
```

```text
(A.2a) số của ADR 0019 mục 6 (hai target ở 1/d, 4 B/px), kiểm lại:
   1080p: d=1: 16588800 B = 15.8203 MiB; d=2: 4147200 B = 3.9551 MiB; d=4: 1036800 B = 0.9888 MiB; d=8: 259200 B = 0.2472 MiB
   1440p: d=1: 29491200 B = 28.1250 MiB; d=2: 7372800 B = 7.0312 MiB; d=4: 1843200 B = 1.7578 MiB; d=8: 460800 B = 0.4395 MiB
(A.2b) thiết kế kế hoạch: lớp phủ cả đích, Blur sigma, T = align8(D nới reach); byte hiệu ứng (ngoài target nội dung C) và đỉnh của lớp (C + hiệu ứng):
   1080p sigma   4 px: d=1, reach 27, T 1984x1144 (+9.46% so D), hiệu ứng 9078784 B = 8.66 MiB, đỉnh lớp 18157568 B = 17.32 MiB
   1080p sigma   8 px: d=1, reach 43, T 2016x1176 (+14.33% so D), hiệu ứng 9483264 B = 9.04 MiB, đỉnh lớp 18966528 B = 18.09 MiB
   1080p sigma  16 px: d=2, reach 75, T 2080x1240 (+24.38% so D), hiệu ứng 5158400 B = 4.92 MiB, đỉnh lớp 15475200 B = 14.76 MiB
   1080p sigma  32 px: d=4, reach 139, T 2208x1368 (+45.67% so D), hiệu ứng 1510272 B = 1.44 MiB, đỉnh lớp 13592448 B = 12.96 MiB
   1080p sigma  64 px: d=8, reach 267, T 2464x1624 (+92.98% so D), hiệu ứng 500192 B = 0.48 MiB, đỉnh lớp 16506336 B = 15.74 MiB
   1080p sigma  96 px: d=8, reach 395, T 2720x1880 (+146.60% so D), hiệu ứng 639200 B = 0.61 MiB, đỉnh lớp 21093600 B = 20.12 MiB
   1080p sigma 128 px: d=8, reach 523, T 2976x2136 (+206.56% so D), hiệu ứng 794592 B = 0.76 MiB, đỉnh lớp 26221536 B = 25.01 MiB
   1080p sigma 192 px: d=8, reach 779, T 3488x2648 (+345.42% so D), hiệu ứng 1154528 B = 1.10 MiB, đỉnh lớp 38099424 B = 36.33 MiB
   1080p sigma 256 px: d=8, reach 1035, T 4000x3160 (+509.57% so D), hiệu ứng 1580000 B = 1.51 MiB, đỉnh lớp 52140000 B = 49.72 MiB
   1440p sigma   4 px: d=1, reach 27, T 2624x1504 (+7.06% so D), hiệu ứng 15785984 B = 15.05 MiB, đỉnh lớp 31571968 B = 30.11 MiB
   1440p sigma   8 px: d=1, reach 43, T 2656x1536 (+10.67% so D), hiệu ứng 16318464 B = 15.56 MiB, đỉnh lớp 32636928 B = 31.12 MiB
   1440p sigma  16 px: d=2, reach 75, T 2720x1600 (+18.06% so D), hiệu ứng 8704000 B = 8.30 MiB, đỉnh lớp 26112000 B = 24.90 MiB
   1440p sigma  32 px: d=4, reach 139, T 2848x1728 (+33.50% so D), hiệu ứng 2460672 B = 2.35 MiB, đỉnh lớp 22146048 B = 21.12 MiB
   1440p sigma  64 px: d=8, reach 267, T 3104x1984 (+67.06% so D), hiệu ứng 769792 B = 0.73 MiB, đỉnh lớp 25403136 B = 24.23 MiB
   1440p sigma  96 px: d=8, reach 395, T 3360x2240 (+104.17% so D), hiệu ứng 940800 B = 0.90 MiB, đỉnh lớp 31046400 B = 29.61 MiB
   1440p sigma 128 px: d=8, reach 523, T 3616x2496 (+144.83% so D), hiệu ứng 1128192 B = 1.08 MiB, đỉnh lớp 37230336 B = 35.51 MiB
   1440p sigma 192 px: d=8, reach 779, T 4128x3008 (+236.83% so D), hiệu ứng 1552128 B = 1.48 MiB, đỉnh lớp 51220224 B = 48.85 MiB
   1440p sigma 256 px: d=8, reach 1035, T 4640x3520 (+343.06% so D), hiệu ứng 2041600 B = 1.95 MiB, đỉnh lớp 67372800 B = 64.25 MiB
(A.2c) DropShadow toàn đích (trường hợp xấu), sigma 8 px (d=1) offset (0, 4) và 16 px (d=2) offset (0, 8), 1080p, T theo 3.4:
   sigma 8 px d=1: ins (43, 39, 43, 47), T 2016x1160, hiệu ứng 18708480 B = 17.84 MiB, đỉnh lớp 28062720 B = 26.76 MiB
   sigma 16 px d=2: ins (75, 67, 75, 83), T 2080x1224, hiệu ứng 15275520 B = 14.57 MiB, đỉnh lớp 25459200 B = 24.28 MiB
(A.2d) cảnh S-DS: một dòng chữ 320 x 24 dp ở scale 1 đặt tại gốc (bội 8), cửa sổ 1280 x 720, DropShadow offset (0, 2) dp, sigma 4 dp:
   reach 27, ins (27, 25, 27, 29), T 384x88, ba target full-res (C, X, Z) 405504 B = 0.387 MiB
(A.3) mô hình chi phí: lần đọc texel (textureLoad, nhân chính xác, không mẹo song tuyến) mỗi pixel full-res; so mô hình mẹo song tuyến của ENGINE-FX-PLAN 4.4 (ceil(3 sigma/d) + 1 mỗi pass):
   sigma   1 px: d=1, K=4, pass 2, đọc/px  18.000, ghi/px 2.0000, 1080p    37.32 M lần đọc; mô hình FX (chỉ pass mờ) 8.000/px
   sigma   2 px: d=1, K=8, pass 2, đọc/px  34.000, ghi/px 2.0000, 1080p    70.50 M lần đọc; mô hình FX (chỉ pass mờ) 14.000/px
   sigma   4 px: d=1, K=16, pass 2, đọc/px  66.000, ghi/px 2.0000, 1080p   136.86 M lần đọc; mô hình FX (chỉ pass mờ) 26.000/px
   sigma   8 px: d=1, K=32, pass 2, đọc/px 130.000, ghi/px 2.0000, 1080p   269.57 M lần đọc; mô hình FX (chỉ pass mờ) 50.000/px
   sigma  12 px: d=2, K=24, pass 4, đọc/px  29.500, ghi/px 1.7500, 1080p    61.17 M lần đọc; mô hình FX (chỉ pass mờ) 9.500/px
   sigma  16 px: d=2, K=32, pass 4, đọc/px  37.500, ghi/px 1.7500, 1080p    77.76 M lần đọc; mô hình FX (chỉ pass mờ) 12.500/px
   sigma  24 px: d=4, K=24, pass 4, đọc/px  11.125, ghi/px 1.1875, 1080p    23.07 M lần đọc; mô hình FX (chỉ pass mờ) 2.375/px
   sigma  32 px: d=4, K=32, pass 4, đọc/px  13.125, ghi/px 1.1875, 1080p    27.22 M lần đọc; mô hình FX (chỉ pass mờ) 3.125/px
   sigma  48 px: d=8, K=24, pass 4, đọc/px   6.531, ghi/px 1.0469, 1080p    13.54 M lần đọc; mô hình FX (chỉ pass mờ) 0.594/px
   sigma  64 px: d=8, K=32, pass 4, đọc/px   7.031, ghi/px 1.0469, 1080p    14.58 M lần đọc; mô hình FX (chỉ pass mờ) 0.781/px
   sigma 128 px: d=8, K=64, pass 4, đọc/px   9.031, ghi/px 1.0469, 1080p    18.73 M lần đọc; mô hình FX (chỉ pass mờ) 1.531/px
   sigma 256 px: d=8, K=128, pass 4, đọc/px  13.031, ghi/px 1.0469, 1080p    27.02 M lần đọc; mô hình FX (chỉ pass mờ) 3.031/px
```

### A.4 Chất lượng: G-B1, bậc hạ, bề rộng khoảng, ĐO-B3 (6.1, C-B2, C-B3)

Biến môi trường: `CUT` (mặc định 4), `COLOR` (sRGB 8 bit, mặc định `220,40,40`), `BGV` (nền tuyến tính, mặc định 1,0
= trắng). Bốn lần chạy: mặc định (đỏ/trắng); `COLOR=0,0,0` (đen/trắng); `COLOR=255,255,255 BGV=0.0` (trắng/đen);
`CUT=3 COLOR=0,0,0` (cắt `3σ`, chỉ chép phần (1)).

```python
"""A.4: (1) thuật toán f64 (không lượng tử) so Gaussian lý tưởng f64 (cổng Q4 đề xuất cho CPU, G-B1);
(2) mô hình khoảng 8 bit của đường ống (oracle G-B2): bề rộng khoảng; (3) lý tưởng so khoảng (số đo ĐO-B3).
Số tính, không phải số đo GPU. Seed không dùng (cảnh cố định).

Thuật toán (kế hoạch WP-BLUR 3.4): d_sigma theo sigma/d <= 8; d = 1: H, V nhân rời rạc exp(-k^2/2s^2), |k| <= ceil(CUT s) (CUT = 4 theo kết quả A.4; 3 để so),
chuẩn hoá; d > 1: Down hộp d x d (neo bội d), H, V ở 1/d với s/d, Up song tuyến u = (p + 0,5)/d - 0,5; ngoài T là 0.
Lý tưởng: nhân rời rạc ở full-res, |k| <= ceil(6s), chuẩn hoá (khối lượng bỏ < 2e-9).
Cảnh: rect đục màu mã sRGB (220, 40, 40) cỡ w x h px (mép nguyên) trong lớp o = 1, ghép lên nền trắng đục.
"""
import math
import os
import numpy as np

EPS_Q = 0.4

def enc(x):
    x = np.clip(x, 0.0, 1.0)
    return np.where(x <= 0.0031308, 12.92 * x, 1.055 * np.power(x, 1 / 2.4) - 0.055)

def dec(c):
    c = np.asarray(c, dtype=np.float64) / 255.0
    return np.where(c <= 0.04045, c / 12.92, np.power((c + 0.055) / 1.055, 2.4))

def d_sigma(s):
    for d in (1, 2, 4, 8):
        if s / d <= 8:
            return d
    return 8

def reach(s):
    return 8 * math.ceil(4 * s / 8) + 11

def kernel(s, cut):
    K = math.ceil(cut * s)
    k = np.arange(-K, K + 1, dtype=np.float64)
    w = np.exp(-k * k / (2 * s * s))
    return w / w.sum()

def conv1(a, w, axis):
    K = (len(w) - 1) // 2
    return np.apply_along_axis(lambda v: np.convolve(v, w)[K:K + len(v)], axis, a)

def down(a, d):
    h, w = a.shape
    return a.reshape(h // d, d, w // d, d).mean(axis=(1, 3))

def up_idx(n_full, d):
    p = np.arange(n_full, dtype=np.float64)
    u = (p + 0.5) / d - 0.5
    j0 = np.floor(u).astype(int)
    f = u - j0
    return j0, f

def up(L, d, shape):
    H, W = shape
    jy, fy = up_idx(H, d)
    jx, fx = up_idx(W, d)
    h, w = L.shape
    Lp = np.pad(L, 1)                                   # zero ngoài T
    def g(jy_, jx_):
        return Lp[np.clip(jy_ + 1, 0, h + 1)[:, None], np.clip(jx_ + 1, 0, w + 1)[None, :]]
    return ((1 - fy)[:, None] * (1 - fx)[None, :] * g(jy, jx) + (1 - fy)[:, None] * fx[None, :] * g(jy, jx + 1)
            + fy[:, None] * (1 - fx)[None, :] * g(jy + 1, jx) + fy[:, None] * fx[None, :] * g(jy + 1, jx + 1))

CUT = int(os.environ.get("CUT", "4"))

def blur_algo(a, s, d):
    """a: 2D tuyến tính premultiplied (một kênh). Thuật toán f64, không lượng tử."""
    if d == 1:
        w = kernel(s, CUT)
        return conv1(conv1(a, w, 1), w, 0)
    L = down(a, d)
    w = kernel(s / d, CUT)
    L = conv1(conv1(L, w, 1), w, 0)
    return up(L, d, a.shape)

def blur_ideal(a, s):
    w = kernel(s, 6)
    return conv1(conv1(a, w, 1), w, 0)

import os
COLOR = np.array([int(v) for v in os.environ.get("COLOR", "220,40,40").split(",")])
BG = float(os.environ.get("BGV", "1.0"))

def scene(s, rw, rh, phase=0):
    """Trả (alpha full-res, lề). Miền = hộp rect (căn bội 8) nới reach (căn bội 8) hai phía; rect dời `phase` px."""
    r = reach(s)
    pad = 8 * math.ceil(r / 8) + 8
    bw = 8 * math.ceil((rw + phase) / 8)
    bh = 8 * math.ceil((rh + phase) / 8)
    W, H = bw + 2 * pad, bh + 2 * pad
    a = np.zeros((H, W))
    a[pad + phase:pad + phase + rh, pad + phase:pad + phase + rw] = 1.0
    return a, pad

def to_codes(alpha_img):
    """Ghép rect màu COLOR (đục, alpha theo ảnh) lên nền trắng, trả mã sRGB 3 kênh (làm tròn một lần)."""
    lin = dec(COLOR)
    out = [255.0 * enc(lin[c] * alpha_img + (1 - alpha_img) * BG) for c in range(3)]
    return np.stack([np.floor(o + 0.5) for o in out])

def q4(s, d, rw, rh, phase=0):
    a, pad = scene(s, rw, rh, phase)
    alg = to_codes(blur_algo(a, s, d))
    ide = to_codes(blur_ideal(a, s))
    diff = np.abs(alg - ide)
    return diff.max(), diff.mean(), diff.shape[1] * diff.shape[2]

print("(1) G-B1: thuật toán f64 so lý tưởng f64, mã sRGB 8 bit trên nền trắng, max / trung bình trên cả hộp paint")
print("    (d = d_sigma: cổng Q4 đề xuất: d = 1 max <= 3; d > 1 max <= 8 và trung bình <= 1)")
rows = []
for s in (0.25, 0.5, 1, 2, 4, 8, 9, 12, 16, 17, 24, 32, 33, 48, 64, 96, 128, 192, 256):
    d = d_sigma(s)
    for name, rw, rh in (("rect 64x64", 64, 64), ("vạch 2x64", 2, 64), ("vạch 1x64", 1, 64)):
        res = [q4(s, d, rw, rh, ph) for ph in ((0, 3, 5) if rw < 8 else (0, 3))]
        mx = max(r[0] for r in res); mean = max(r[1] for r in res); n = res[0][2]
        rows.append((s, d, name, mx, mean))
        ok = (mx <= 3) if d == 1 else (mx <= 8 and mean <= 1)
        print(f"    sigma {s:6.2f} px d={d} {name:10s}: max {int(mx):2d}, trung bình {mean:.4f} ({'đạt' if ok else 'KHÔNG ĐẠT'})")

print("(1b) bậc hạ (Reduced, không thuộc cổng Q4; chỉ để biết chất lượng giảm bao nhiêu):")
for s in (1, 4, 8, 16):
    for d in (2, 4, 8):
        if d <= d_sigma(s):
            continue
        mx, mean, _ = q4(s, d, 64, 64)
        print(f"    sigma {s:3d} px ép d={d}: max {int(mx):3d}, trung bình {mean:.3f}")

# (2) Mô hình khoảng 8 bit. Mỗi target lưu mã; kênh màu sRGB của tuyến tính premultiplied, alpha tuyến tính.
def qlo(v):
    f = v - np.floor(v)
    amb = np.abs(f - 0.5) < EPS_Q
    return np.where(amb, np.floor(v), np.floor(v + 0.5))

def qhi(v):
    f = v - np.floor(v)
    amb = np.abs(f - 0.5) < EPS_Q
    return np.where(amb, np.floor(v) + 1, np.floor(v + 0.5))

def store(lin_lo, lin_hi, alpha):
    if alpha:
        return qlo(255.0 * np.clip(lin_lo, 0, 1)), qhi(255.0 * np.clip(lin_hi, 0, 1))
    return qlo(255.0 * enc(lin_lo)), qhi(255.0 * enc(lin_hi))

def load(lo, hi, alpha):
    if alpha:
        return lo / 255.0, hi / 255.0
    return dec(lo), dec(hi)

def pass_lin(lo, hi, alpha, fn):
    a, b = load(lo, hi, alpha)
    return store(fn(a), fn(b), alpha)

def interval_pipeline(s, d, rw, rh):
    a, pad = scene(s, rw, rh)
    lin = dec(COLOR)
    chans = []
    for c in range(4):
        alpha = c == 3
        val = a * (1.0 if alpha else lin[c])
        lo, hi = store(val, val, alpha)               # pass nội dung: mã chính xác (mép nguyên, màu mã nguyên)
        assert (lo == hi).all()
        if d == 1:
            w = kernel(s, CUT)
            lo, hi = pass_lin(lo, hi, alpha, lambda x: conv1(x, w, 1))
            lo, hi = pass_lin(lo, hi, alpha, lambda x: conv1(x, w, 0))
        else:
            w = kernel(s / d, CUT)
            lo, hi = pass_lin(lo, hi, alpha, lambda x: down(x, d))
            lo, hi = pass_lin(lo, hi, alpha, lambda x: conv1(x, w, 1))
            lo, hi = pass_lin(lo, hi, alpha, lambda x: conv1(x, w, 0))
            lo, hi = pass_lin(lo, hi, alpha, lambda x: up(x, d, a.shape))
        chans.append((lo, hi))
    # Ghép blit o = 1 lên nền trắng đục (gốc sRGB): out = C + (1 - a_C) * bg; đơn điệu theo từng biến.
    alo, ahi = load(*chans[3], True)
    out = []
    for c in range(3):
        clo, chi = load(*chans[c], False)
        olo, ohi = store(clo + (1 - ahi) * BG, chi + (1 - alo) * BG, False)
        out.append((olo, ohi))
    ide = to_codes(blur_ideal(a, s))
    alg = to_codes(blur_algo(a, s, d))
    widths = np.stack([h - l for l, h in out])
    def dist(x):
        return np.stack([np.maximum(0, np.maximum(l - x[c], x[c] - h)) for c, (l, h) in enumerate(out)])
    return widths, dist(ide), dist(alg)

print("(2) G-B2: bề rộng khoảng 8 bit (hi - lo, mã) của ảnh cuối, eps_q = 0,4; (3) ĐO-B3: khoảng cách lý tưởng f64 tới"
      " khoảng; thuật toán f64 không lượng tử tới khoảng")
for s, rw, rh in ((1, 64, 64), (4, 64, 64), (8, 64, 64), (12, 64, 64), (24, 64, 64), (48, 64, 64), (128, 64, 64),
                  (4, 2, 64), (12, 2, 64), (48, 2, 64)):
    d = d_sigma(s)
    wd, di, da = interval_pipeline(s, d, rw, rh)
    hist = np.bincount(wd.astype(int).ravel())
    p99 = np.percentile(wd, 99)
    print(f"    sigma {s:4d} px d={d} rect {rw}x{rh}: bề rộng max {int(wd.max())}, p99 {p99:.0f}, phân bố {hist.tolist()};"
          f" lý tưởng ngoài khoảng max {int(di.max())} mã ({(di > 0).mean():.2%} pixel-kênh);"
          f" thuật toán f64 ngoài khoảng max {int(da.max())} ({(da > 0).mean():.2%})")
```

Đỏ/trắng (mặc định):

```text
(1) G-B1: thuật toán f64 so lý tưởng f64, mã sRGB 8 bit trên nền trắng, max / trung bình trên cả hộp paint
    (d = d_sigma: cổng Q4 đề xuất: d = 1 max <= 3; d > 1 max <= 8 và trung bình <= 1)
    sigma   0.25 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   0.25 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.25 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   1.00 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   1.00 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   1.00 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   2.00 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   2.00 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   2.00 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   4.00 px d=1 rect 64x64: max  1, trung bình 0.0008 (đạt)
    sigma   4.00 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   4.00 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   8.00 px d=1 rect 64x64: max  1, trung bình 0.0021 (đạt)
    sigma   8.00 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   8.00 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   9.00 px d=2 rect 64x64: max  2, trung bình 0.0583 (đạt)
    sigma   9.00 px d=2 vạch 2x64 : max  1, trung bình 0.0048 (đạt)
    sigma   9.00 px d=2 vạch 1x64 : max  1, trung bình 0.0090 (đạt)
    sigma  12.00 px d=2 rect 64x64: max  1, trung bình 0.0309 (đạt)
    sigma  12.00 px d=2 vạch 2x64 : max  1, trung bình 0.0013 (đạt)
    sigma  12.00 px d=2 vạch 1x64 : max  1, trung bình 0.0057 (đạt)
    sigma  16.00 px d=2 rect 64x64: max  1, trung bình 0.0156 (đạt)
    sigma  16.00 px d=2 vạch 2x64 : max  1, trung bình 0.0007 (đạt)
    sigma  16.00 px d=2 vạch 1x64 : max  1, trung bình 0.0030 (đạt)
    sigma  17.00 px d=4 rect 64x64: max  2, trung bình 0.0383 (đạt)
    sigma  17.00 px d=4 vạch 2x64 : max  1, trung bình 0.0096 (đạt)
    sigma  17.00 px d=4 vạch 1x64 : max  1, trung bình 0.0069 (đạt)
    sigma  24.00 px d=4 rect 64x64: max  1, trung bình 0.0147 (đạt)
    sigma  24.00 px d=4 vạch 2x64 : max  1, trung bình 0.0047 (đạt)
    sigma  24.00 px d=4 vạch 1x64 : max  1, trung bình 0.0024 (đạt)
    sigma  32.00 px d=4 rect 64x64: max  1, trung bình 0.0061 (đạt)
    sigma  32.00 px d=4 vạch 2x64 : max  1, trung bình 0.0022 (đạt)
    sigma  32.00 px d=4 vạch 1x64 : max  1, trung bình 0.0015 (đạt)
    sigma  33.00 px d=8 rect 64x64: max  2, trung bình 0.0260 (đạt)
    sigma  33.00 px d=8 vạch 2x64 : max  1, trung bình 0.0056 (đạt)
    sigma  33.00 px d=8 vạch 1x64 : max  1, trung bình 0.0030 (đạt)
    sigma  48.00 px d=8 rect 64x64: max  1, trung bình 0.0076 (đạt)
    sigma  48.00 px d=8 vạch 2x64 : max  1, trung bình 0.0021 (đạt)
    sigma  48.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma  64.00 px d=8 rect 64x64: max  1, trung bình 0.0028 (đạt)
    sigma  64.00 px d=8 vạch 2x64 : max  1, trung bình 0.0005 (đạt)
    sigma  64.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma  96.00 px d=8 rect 64x64: max  1, trung bình 0.0007 (đạt)
    sigma  96.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma  96.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma 128.00 px d=8 rect 64x64: max  1, trung bình 0.0002 (đạt)
    sigma 128.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma 128.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma 192.00 px d=8 rect 64x64: max  1, trung bình 0.0000 (đạt)
    sigma 192.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma 192.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma 256.00 px d=8 rect 64x64: max  1, trung bình 0.0000 (đạt)
    sigma 256.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma 256.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
(1b) bậc hạ (Reduced, không thuộc cổng Q4; chỉ để biết chất lượng giảm bao nhiêu):
    sigma   1 px ép d=2: max  27, trung bình 0.361
    sigma   1 px ép d=4: max  35, trung bình 0.709
    sigma   1 px ép d=8: max 111, trung bình 3.254
    sigma   4 px ép d=2: max   2, trung bình 0.105
    sigma   4 px ép d=4: max   9, trung bình 0.299
    sigma   4 px ép d=8: max  29, trung bình 0.966
    sigma   8 px ép d=2: max   1, trung bình 0.032
    sigma   8 px ép d=4: max   3, trung bình 0.092
    sigma   8 px ép d=8: max   9, trung bình 0.355
    sigma  16 px ép d=4: max   1, trung bình 0.017
    sigma  16 px ép d=8: max   3, trung bình 0.075
(2) G-B2: bề rộng khoảng 8 bit (hi - lo, mã) của ảnh cuối, eps_q = 0,4; (3) ĐO-B3: khoảng cách lý tưởng f64 tới khoảng; thuật toán f64 không lượng tử tới khoảng
    sigma    1 px d=1 rect 64x64: bề rộng max 8, p99 3, phân bố [44572, 2780, 1264, 44, 12, 464, 8, 0, 8]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma    4 px d=1 rect 64x64: bề rộng max 8, p99 4, phân bố [43348, 8504, 6952, 1344, 1500, 376, 24, 88, 72]; lý tưởng ngoài khoảng max 1 mã (0.06% pixel-kênh); thuật toán f64 ngoài khoảng max 1 (0.01%)
    sigma    8 px d=1 rect 64x64: bề rộng max 8, p99 6, phân bố [54660, 20108, 11620, 3140, 1720, 656, 312, 144, 568]; lý tưởng ngoài khoảng max 1 mã (0.01% pixel-kênh); thuật toán f64 ngoài khoảng max 1 (0.01%)
    sigma   12 px d=2 rect 64x64: bề rộng max 11, p99 6, phân bố [72180, 23428, 20416, 7236, 3644, 1548, 620, 320, 256, 40, 80, 24]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   24 px d=4 rect 64x64: bề rộng max 5, p99 3, phân bố [146976, 66060, 51300, 11728, 1148, 36]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   48 px d=8 rect 64x64: bề rộng max 4, p99 3, phân bố [385636, 224360, 120020, 8024, 8]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma  128 px d=8 rect 64x64: bề rộng max 2, p99 2, phân bố [2236908, 1390320, 244260]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma    4 px d=1 rect 2x64: bề rộng max 3, p99 2, phân bố [31352, 5636, 1024, 4]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   12 px d=2 rect 2x64: bề rộng max 3, p99 2, phân bố [67668, 17628, 8860, 692]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   48 px d=8 rect 2x64: bề rộng max 2, p99 1, phân bố [469632, 180936, 4152]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
```

Đen/trắng (`COLOR=0,0,0`):

```text
(1) G-B1: thuật toán f64 so lý tưởng f64, mã sRGB 8 bit trên nền trắng, max / trung bình trên cả hộp paint
    (d = d_sigma: cổng Q4 đề xuất: d = 1 max <= 3; d > 1 max <= 8 và trung bình <= 1)
    sigma   0.25 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   0.25 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.25 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   1.00 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   1.00 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   1.00 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   2.00 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   2.00 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   2.00 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   4.00 px d=1 rect 64x64: max  1, trung bình 0.0027 (đạt)
    sigma   4.00 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   4.00 px d=1 vạch 1x64 : max  1, trung bình 0.0002 (đạt)
    sigma   8.00 px d=1 rect 64x64: max  1, trung bình 0.0056 (đạt)
    sigma   8.00 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   8.00 px d=1 vạch 1x64 : max  1, trung bình 0.0002 (đạt)
    sigma   9.00 px d=2 rect 64x64: max  2, trung bình 0.0957 (đạt)
    sigma   9.00 px d=2 vạch 2x64 : max  1, trung bình 0.0031 (đạt)
    sigma   9.00 px d=2 vạch 1x64 : max  1, trung bình 0.0123 (đạt)
    sigma  12.00 px d=2 rect 64x64: max  1, trung bình 0.0469 (đạt)
    sigma  12.00 px d=2 vạch 2x64 : max  1, trung bình 0.0029 (đạt)
    sigma  12.00 px d=2 vạch 1x64 : max  1, trung bình 0.0077 (đạt)
    sigma  16.00 px d=2 rect 64x64: max  1, trung bình 0.0218 (đạt)
    sigma  16.00 px d=2 vạch 2x64 : max  1, trung bình 0.0011 (đạt)
    sigma  16.00 px d=2 vạch 1x64 : max  1, trung bình 0.0041 (đạt)
    sigma  17.00 px d=4 rect 64x64: max  2, trung bình 0.0539 (đạt)
    sigma  17.00 px d=4 vạch 2x64 : max  1, trung bình 0.0131 (đạt)
    sigma  17.00 px d=4 vạch 1x64 : max  1, trung bình 0.0089 (đạt)
    sigma  24.00 px d=4 rect 64x64: max  1, trung bình 0.0232 (đạt)
    sigma  24.00 px d=4 vạch 2x64 : max  1, trung bình 0.0063 (đạt)
    sigma  24.00 px d=4 vạch 1x64 : max  1, trung bình 0.0042 (đạt)
    sigma  32.00 px d=4 rect 64x64: max  1, trung bình 0.0085 (đạt)
    sigma  32.00 px d=4 vạch 2x64 : max  1, trung bình 0.0030 (đạt)
    sigma  32.00 px d=4 vạch 1x64 : max  1, trung bình 0.0022 (đạt)
    sigma  33.00 px d=8 rect 64x64: max  2, trung bình 0.0362 (đạt)
    sigma  33.00 px d=8 vạch 2x64 : max  1, trung bình 0.0081 (đạt)
    sigma  33.00 px d=8 vạch 1x64 : max  1, trung bình 0.0047 (đạt)
    sigma  48.00 px d=8 rect 64x64: max  1, trung bình 0.0105 (đạt)
    sigma  48.00 px d=8 vạch 2x64 : max  1, trung bình 0.0031 (đạt)
    sigma  48.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma  64.00 px d=8 rect 64x64: max  1, trung bình 0.0038 (đạt)
    sigma  64.00 px d=8 vạch 2x64 : max  1, trung bình 0.0008 (đạt)
    sigma  64.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma  96.00 px d=8 rect 64x64: max  1, trung bình 0.0009 (đạt)
    sigma  96.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma  96.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma 128.00 px d=8 rect 64x64: max  1, trung bình 0.0002 (đạt)
    sigma 128.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma 128.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma 192.00 px d=8 rect 64x64: max  1, trung bình 0.0000 (đạt)
    sigma 192.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma 192.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma 256.00 px d=8 rect 64x64: max  1, trung bình 0.0000 (đạt)
    sigma 256.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma 256.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
(1b) bậc hạ (Reduced, không thuộc cổng Q4; chỉ để biết chất lượng giảm bao nhiêu):
    sigma   1 px ép d=2: max  41, trung bình 0.756
    sigma   1 px ép d=4: max  38, trung bình 1.219
    sigma   1 px ép d=8: max 134, trung bình 5.473
    sigma   4 px ép d=2: max   3, trung bình 0.186
    sigma   4 px ép d=4: max  12, trung bình 0.554
    sigma   4 px ép d=8: max  38, trung bình 1.784
    sigma   8 px ép d=2: max   1, trung bình 0.048
    sigma   8 px ép d=4: max   3, trung bình 0.145
    sigma   8 px ép d=8: max  12, trung bình 0.602
    sigma  16 px ép d=4: max   1, trung bình 0.025
    sigma  16 px ép d=8: max   4, trung bình 0.100
(2) G-B2: bề rộng khoảng 8 bit (hi - lo, mã) của ảnh cuối, eps_q = 0,4; (3) ĐO-B3: khoảng cách lý tưởng f64 tới khoảng; thuật toán f64 không lượng tử tới khoảng
    sigma    1 px d=1 rect 64x64: bề rộng max 13, p99 10, phân bố [44568, 2316, 1536, 12, 0, 12, 0, 0, 0, 0, 696, 0, 0, 12]; lý tưởng ngoài khoảng max 1 mã (0.02% pixel-kênh); thuật toán f64 ngoài khoảng max 1 (0.02%)
    sigma    4 px d=1 rect 64x64: bề rộng max 22, p99 13, phân bố [43404, 9348, 5592, 528, 1068, 48, 540, 84, 480, 0, 108, 0, 0, 960, 0, 0, 0, 0, 0, 0, 0, 0, 48]; lý tưởng ngoài khoảng max 2 mã (1.56% pixel-kênh); thuật toán f64 ngoài khoảng max 2 (1.52%)
    sigma    8 px d=1 rect 64x64: bề rộng max 22, p99 13, phân bố [54696, 21864, 10068, 1980, 876, 468, 408, 312, 312, 24, 420, 180, 0, 780, 0, 0, 0, 240, 0, 0, 0, 0, 300]; lý tưởng ngoài khoảng max 2 mã (0.30% pixel-kênh); thuật toán f64 ngoài khoảng max 2 (0.23%)
    sigma   12 px d=2 rect 64x64: bề rộng max 14, p99 6, phân bố [72180, 24252, 24072, 4548, 2172, 660, 672, 456, 276, 156, 192, 60, 60, 0, 36]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   24 px d=4 rect 64x64: bề rộng max 4, p99 3, phân bố [146976, 67776, 57468, 4956, 72]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   48 px d=8 rect 64x64: bề rộng max 3, p99 2, phân bố [385620, 225240, 125448, 1740]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma  128 px d=8 rect 64x64: bề rộng max 2, p99 2, phân bố [2236884, 1338156, 296448]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma    4 px d=1 rect 2x64: bề rộng max 2, p99 2, phân bố [31764, 5280, 972]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   12 px d=2 rect 2x64: bề rộng max 3, p99 2, phân bố [67668, 16068, 10416, 696]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   48 px d=8 rect 2x64: bề rộng max 2, p99 1, phân bố [469632, 178860, 6228]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
```

Trắng/đen (`COLOR=255,255,255 BGV=0.0`):

```text
(1) G-B1: thuật toán f64 so lý tưởng f64, mã sRGB 8 bit trên nền trắng, max / trung bình trên cả hộp paint
    (d = d_sigma: cổng Q4 đề xuất: d = 1 max <= 3; d > 1 max <= 8 và trung bình <= 1)
    sigma   0.25 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   0.25 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.25 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   1.00 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   1.00 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   1.00 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   2.00 px d=1 rect 64x64: max  1, trung bình 0.0005 (đạt)
    sigma   2.00 px d=1 vạch 2x64 : max  1, trung bình 0.0004 (đạt)
    sigma   2.00 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   4.00 px d=1 rect 64x64: max  1, trung bình 0.0004 (đạt)
    sigma   4.00 px d=1 vạch 2x64 : max  1, trung bình 0.0003 (đạt)
    sigma   4.00 px d=1 vạch 1x64 : max  1, trung bình 0.0009 (đạt)
    sigma   8.00 px d=1 rect 64x64: max  1, trung bình 0.0106 (đạt)
    sigma   8.00 px d=1 vạch 2x64 : max  1, trung bình 0.0002 (đạt)
    sigma   8.00 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   9.00 px d=2 rect 64x64: max  2, trung bình 0.1647 (đạt)
    sigma   9.00 px d=2 vạch 2x64 : max  1, trung bình 0.0532 (đạt)
    sigma   9.00 px d=2 vạch 1x64 : max  2, trung bình 0.1654 (đạt)
    sigma  12.00 px d=2 rect 64x64: max  1, trung bình 0.1039 (đạt)
    sigma  12.00 px d=2 vạch 2x64 : max  1, trung bình 0.0312 (đạt)
    sigma  12.00 px d=2 vạch 1x64 : max  2, trung bình 0.1206 (đạt)
    sigma  16.00 px d=2 rect 64x64: max  1, trung bình 0.0592 (đạt)
    sigma  16.00 px d=2 vạch 2x64 : max  1, trung bình 0.0160 (đạt)
    sigma  16.00 px d=2 vạch 1x64 : max  1, trung bình 0.0760 (đạt)
    sigma  17.00 px d=4 rect 64x64: max  1, trung bình 0.1621 (đạt)
    sigma  17.00 px d=4 vạch 2x64 : max  2, trung bình 0.1932 (đạt)
    sigma  17.00 px d=4 vạch 1x64 : max  2, trung bình 0.1914 (đạt)
    sigma  24.00 px d=4 rect 64x64: max  1, trung bình 0.0853 (đạt)
    sigma  24.00 px d=4 vạch 2x64 : max  2, trung bình 0.1156 (đạt)
    sigma  24.00 px d=4 vạch 1x64 : max  2, trung bình 0.1100 (đạt)
    sigma  32.00 px d=4 rect 64x64: max  1, trung bình 0.0458 (đạt)
    sigma  32.00 px d=4 vạch 2x64 : max  1, trung bình 0.0674 (đạt)
    sigma  32.00 px d=4 vạch 1x64 : max  1, trung bình 0.0613 (đạt)
    sigma  33.00 px d=8 rect 64x64: max  2, trung bình 0.2005 (đạt)
    sigma  33.00 px d=8 vạch 2x64 : max  2, trung bình 0.1823 (đạt)
    sigma  33.00 px d=8 vạch 1x64 : max  2, trung bình 0.1280 (đạt)
    sigma  48.00 px d=8 rect 64x64: max  1, trung bình 0.0856 (đạt)
    sigma  48.00 px d=8 vạch 2x64 : max  1, trung bình 0.0866 (đạt)
    sigma  48.00 px d=8 vạch 1x64 : max  1, trung bình 0.0554 (đạt)
    sigma  64.00 px d=8 rect 64x64: max  1, trung bình 0.0397 (đạt)
    sigma  64.00 px d=8 vạch 2x64 : max  1, trung bình 0.0435 (đạt)
    sigma  64.00 px d=8 vạch 1x64 : max  1, trung bình 0.0257 (đạt)
    sigma  96.00 px d=8 rect 64x64: max  1, trung bình 0.0128 (đạt)
    sigma  96.00 px d=8 vạch 2x64 : max  1, trung bình 0.0143 (đạt)
    sigma  96.00 px d=8 vạch 1x64 : max  1, trung bình 0.0082 (đạt)
    sigma 128.00 px d=8 rect 64x64: max  1, trung bình 0.0053 (đạt)
    sigma 128.00 px d=8 vạch 2x64 : max  1, trung bình 0.0063 (đạt)
    sigma 128.00 px d=8 vạch 1x64 : max  1, trung bình 0.0036 (đạt)
    sigma 192.00 px d=8 rect 64x64: max  1, trung bình 0.0014 (đạt)
    sigma 192.00 px d=8 vạch 2x64 : max  1, trung bình 0.0020 (đạt)
    sigma 192.00 px d=8 vạch 1x64 : max  1, trung bình 0.0011 (đạt)
    sigma 256.00 px d=8 rect 64x64: max  1, trung bình 0.0006 (đạt)
    sigma 256.00 px d=8 vạch 2x64 : max  1, trung bình 0.0008 (đạt)
    sigma 256.00 px d=8 vạch 1x64 : max  1, trung bình 0.0002 (đạt)
(1b) bậc hạ (Reduced, không thuộc cổng Q4; chỉ để biết chất lượng giảm bao nhiêu):
    sigma   1 px ép d=2: max  32, trung bình 0.808
    sigma   1 px ép d=4: max  31, trung bình 1.272
    sigma   1 px ép d=8: max 106, trung bình 5.844
    sigma   4 px ép d=2: max   2, trung bình 0.231
    sigma   4 px ép d=4: max   9, trung bình 0.700
    sigma   4 px ép d=8: max  28, trung bình 2.352
    sigma   8 px ép d=2: max   1, trung bình 0.068
    sigma   8 px ép d=4: max   3, trung bình 0.235
    sigma   8 px ép d=8: max   9, trung bình 0.991
    sigma  16 px ép d=4: max   1, trung bình 0.069
    sigma  16 px ép d=8: max   3, trung bình 0.296
(2) G-B2: bề rộng khoảng 8 bit (hi - lo, mã) của ảnh cuối, eps_q = 0,4; (3) ĐO-B3: khoảng cách lý tưởng f64 tới khoảng; thuật toán f64 không lượng tử tới khoảng
    sigma    1 px d=1 rect 64x64: bề rộng max 2, p99 1, phân bố [44484, 4512, 156]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma    4 px d=1 rect 64x64: bề rộng max 2, p99 2, phân bố [41604, 17508, 3096]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma    8 px d=1 rect 64x64: bề rộng max 2, p99 2, phân bố [52020, 29604, 11304]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   12 px d=2 rect 64x64: bề rộng max 3, p99 3, phân bố [61740, 18096, 36408, 13548]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   24 px d=4 rect 64x64: bề rộng max 3, p99 3, phân bố [114312, 54180, 87540, 21216]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   48 px d=8 rect 64x64: bề rộng max 3, p99 3, phân bố [274224, 172452, 241044, 50328]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma  128 px d=8 rect 64x64: bề rộng max 3, p99 3, phân bố [1492476, 1390464, 921264, 67284]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma    4 px d=1 rect 2x64: bề rộng max 2, p99 2, phân bố [30828, 6120, 1068]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   12 px d=2 rect 2x64: bề rộng max 3, p99 3, phân bố [58464, 13464, 16584, 6336]; lý tưởng ngoài khoảng max 0 mã (0.00% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
    sigma   48 px d=8 rect 2x64: bề rộng max 3, p99 3, phân bố [358920, 166308, 108396, 21096]; lý tưởng ngoài khoảng max 1 mã (0.03% pixel-kênh); thuật toán f64 ngoài khoảng max 0 (0.00%)
```

Cắt `3σ`, đen/trắng (`CUT=3 COLOR=0,0,0`), phần (1):

```text
(1) G-B1: thuật toán f64 so lý tưởng f64, mã sRGB 8 bit trên nền trắng, max / trung bình trên cả hộp paint
    (d = d_sigma: cổng Q4 đề xuất: d = 1 max <= 3; d > 1 max <= 8 và trung bình <= 1)
    sigma   0.25 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   0.25 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.25 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 rect 64x64: max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   0.50 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   1.00 px d=1 rect 64x64: max  1, trung bình 0.0161 (đạt)
    sigma   1.00 px d=1 vạch 2x64 : max  1, trung bình 0.0130 (đạt)
    sigma   1.00 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   2.00 px d=1 rect 64x64: max  4, trung bình 0.0713 (KHÔNG ĐẠT)
    sigma   2.00 px d=1 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma   2.00 px d=1 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma   4.00 px d=1 rect 64x64: max  6, trung bình 0.1242 (KHÔNG ĐẠT)
    sigma   4.00 px d=1 vạch 2x64 : max  1, trung bình 0.0009 (đạt)
    sigma   4.00 px d=1 vạch 1x64 : max  1, trung bình 0.0016 (đạt)
    sigma   8.00 px d=1 rect 64x64: max  8, trung bình 0.1705 (KHÔNG ĐẠT)
    sigma   8.00 px d=1 vạch 2x64 : max  1, trung bình 0.0030 (đạt)
    sigma   8.00 px d=1 vạch 1x64 : max  1, trung bình 0.0042 (đạt)
    sigma   9.00 px d=2 rect 64x64: max  5, trung bình 0.0815 (đạt)
    sigma   9.00 px d=2 vạch 2x64 : max  1, trung bình 0.0025 (đạt)
    sigma   9.00 px d=2 vạch 1x64 : max  1, trung bình 0.0123 (đạt)
    sigma  12.00 px d=2 rect 64x64: max  5, trung bình 0.0680 (đạt)
    sigma  12.00 px d=2 vạch 2x64 : max  1, trung bình 0.0024 (đạt)
    sigma  12.00 px d=2 vạch 1x64 : max  1, trung bình 0.0077 (đạt)
    sigma  16.00 px d=2 rect 64x64: max  2, trung bình 0.0522 (đạt)
    sigma  16.00 px d=2 vạch 2x64 : max  1, trung bình 0.0013 (đạt)
    sigma  16.00 px d=2 vạch 1x64 : max  1, trung bình 0.0041 (đạt)
    sigma  17.00 px d=4 rect 64x64: max  1, trung bình 0.0257 (đạt)
    sigma  17.00 px d=4 vạch 2x64 : max  1, trung bình 0.0131 (đạt)
    sigma  17.00 px d=4 vạch 1x64 : max  1, trung bình 0.0089 (đạt)
    sigma  24.00 px d=4 rect 64x64: max  1, trung bình 0.0274 (đạt)
    sigma  24.00 px d=4 vạch 2x64 : max  1, trung bình 0.0063 (đạt)
    sigma  24.00 px d=4 vạch 1x64 : max  1, trung bình 0.0043 (đạt)
    sigma  32.00 px d=4 rect 64x64: max  1, trung bình 0.0208 (đạt)
    sigma  32.00 px d=4 vạch 2x64 : max  1, trung bình 0.0031 (đạt)
    sigma  32.00 px d=4 vạch 1x64 : max  1, trung bình 0.0022 (đạt)
    sigma  33.00 px d=8 rect 64x64: max  1, trung bình 0.0311 (đạt)
    sigma  33.00 px d=8 vạch 2x64 : max  1, trung bình 0.0081 (đạt)
    sigma  33.00 px d=8 vạch 1x64 : max  1, trung bình 0.0047 (đạt)
    sigma  48.00 px d=8 rect 64x64: max  1, trung bình 0.0103 (đạt)
    sigma  48.00 px d=8 vạch 2x64 : max  1, trung bình 0.0031 (đạt)
    sigma  48.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma  64.00 px d=8 rect 64x64: max  1, trung bình 0.0057 (đạt)
    sigma  64.00 px d=8 vạch 2x64 : max  1, trung bình 0.0008 (đạt)
    sigma  64.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma  96.00 px d=8 rect 64x64: max  1, trung bình 0.0029 (đạt)
    sigma  96.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma  96.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma 128.00 px d=8 rect 64x64: max  1, trung bình 0.0017 (đạt)
    sigma 128.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma 128.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma 192.00 px d=8 rect 64x64: max  1, trung bình 0.0009 (đạt)
    sigma 192.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma 192.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
    sigma 256.00 px d=8 rect 64x64: max  1, trung bình 0.0005 (đạt)
    sigma 256.00 px d=8 vạch 2x64 : max  0, trung bình 0.0000 (đạt)
    sigma 256.00 px d=8 vạch 1x64 : max  0, trung bình 0.0000 (đạt)
```

### A.5 Đột biến của thuật toán so khoảng (6.5; dự đoán cho kit, không phải kết quả GPU)

Chạy trong cùng thư mục với `a4_quality.py` (script đọc các hàm của A.4). Mặc định trắng trên nền đen.

```python
"""A.5: đột biến của thuật toán, mô phỏng f64 (không lượng tử), so khoảng 8 bit của thuật toán đúng.
Đột biến 'phát hiện được bằng ảnh' khi có pixel-kênh mà mã của đột biến nằm ngoài [lo - 1 - 1, hi + 1 + 1]
(nới thêm 1 cho lượng tử của chính đột biến). Dự đoán cho kit, không phải kết quả GPU."""
import os, math, numpy as np
os.environ.setdefault("COLOR", "255,255,255")
src = open('a4_quality.py', encoding='utf-8').read().split('print("(1) G-B1')[0]
exec(src)
_full = open('a4_quality.py', encoding='utf-8').read()
exec(_full[_full.index('def qlo'):_full.index('def interval_pipeline')])
BG = float(os.environ.get("BGV", "0.0"))
globals()['BG'] = BG

def algo(a, s, d, cut=4, up_mode="bilinear", down_mode="box", sigma_low=None, center="ok"):
    if d == 1:
        w = kernel(s, cut)
        return conv1(conv1(a, w, 1), w, 0)
    if down_mode == "box":
        L = down(a, d)
    else:
        L = a[::d, ::d].copy()
    w = kernel(sigma_low if sigma_low else s / d, cut)
    L = conv1(conv1(L, w, 1), w, 0)
    if up_mode == "nearest":
        return np.kron(L, np.ones((d, d)))
    if center == "half":
        H, W = a.shape
        def idx(n):
            u = np.arange(n) / d
            j0 = np.floor(u).astype(int); return j0, u - j0
        jy, fy = idx(H); jx, fx = idx(W)
        h, w_ = L.shape; Lp = np.pad(L, 1)
        g = lambda jy_, jx_: Lp[np.clip(jy_ + 1, 0, h + 1)[:, None], np.clip(jx_ + 1, 0, w_ + 1)[None, :]]
        return ((1-fy)[:,None]*(1-fx)[None,:]*g(jy,jx)+(1-fy)[:,None]*fx[None,:]*g(jy,jx+1)
                +fy[:,None]*(1-fx)[None,:]*g(jy+1,jx)+fy[:,None]*fx[None,:]*g(jy+1,jx+1))
    return up(L, d, a.shape)

def codes_of(alpha_img):
    lin = dec(COLOR)
    return np.stack([np.floor(255.0 * enc(lin[c] * alpha_img + (1 - alpha_img) * BG) + 0.5) for c in range(3)])

# khoảng của thuật toán đúng (sao chép interval_pipeline với BG tham số)
def interval(s, d, a):
    lin = dec(COLOR); chans = []
    for c in range(4):
        alpha = c == 3
        val = a * (1.0 if alpha else lin[c]); lo, hi = store(val, val, alpha)
        if d == 1:
            w = kernel(s, 4)
            lo, hi = pass_lin(lo, hi, alpha, lambda x: conv1(x, w, 1)); lo, hi = pass_lin(lo, hi, alpha, lambda x: conv1(x, w, 0))
        else:
            w = kernel(s / d, 4)
            for fn in (lambda x: down(x, d), lambda x: conv1(x, w, 1), lambda x: conv1(x, w, 0), lambda x: up(x, d, a.shape)):
                lo, hi = pass_lin(lo, hi, alpha, fn)
        chans.append((lo, hi))
    alo, ahi = load(*chans[3], True); out = []
    for c in range(3):
        clo, chi = load(*chans[c], False)
        out.append(store(clo + (1 - ahi) * BG, chi + (1 - alo) * BG, False))
    return out

muts = {
  "M1 cắt nhân 3 sigma": dict(cut=3),
  "M2 Up gần nhất": dict(up_mode="nearest"),
  "M3 Down lấy mẫu điểm": dict(down_mode="point"),
  "M5 sigma thấp không chia d": dict(sigma_low="full"),
  "M6 Up lệch nửa texel": dict(center="half"),
}
for s in (8, 12, 48):
    d = d_sigma(s)
    a, pad = scene(s, 64, 64, 3)
    out = interval(s, d, a)
    for name, kw in muts.items():
        if d == 1 and name != "M1 cắt nhân 3 sigma":
            continue
        kw = dict(kw)
        if kw.get("sigma_low") == "full": kw["sigma_low"] = s
        m = codes_of(algo(a, s, d, **kw))
        ex = max(float(np.max(np.maximum(lo - 2 - m[c], m[c] - hi - 2))) for c, (lo, hi) in enumerate(out))
        n = sum(int(np.sum((m[c] < lo - 2) | (m[c] > hi + 2))) for c, (lo, hi) in enumerate(out))
        print(f"  màu {tuple(COLOR)} nền {BG}: sigma {s} d={d} {name}: vượt khoảng nới 2 tối đa {ex:.0f} mã, {n} pixel-kênh"
              f" => {'PHÁT HIỆN' if n > 0 else 'KHÔNG phát hiện bằng ảnh'}")
```

```text
  màu (np.int64(255), np.int64(255), np.int64(255)) nền 0.0: sigma 8 d=1 M1 cắt nhân 3 sigma: vượt khoảng nới 2 tối đa 2 mã, 2280 pixel-kênh => PHÁT HIỆN
  màu (np.int64(255), np.int64(255), np.int64(255)) nền 0.0: sigma 12 d=2 M1 cắt nhân 3 sigma: vượt khoảng nới 2 tối đa 1 mã, 168 pixel-kênh => PHÁT HIỆN
  màu (np.int64(255), np.int64(255), np.int64(255)) nền 0.0: sigma 12 d=2 M2 Up gần nhất: vượt khoảng nới 2 tối đa 2 mã, 4800 pixel-kênh => PHÁT HIỆN
  màu (np.int64(255), np.int64(255), np.int64(255)) nền 0.0: sigma 12 d=2 M3 Down lấy mẫu điểm: vượt khoảng nới 2 tối đa 6 mã, 26400 pixel-kênh => PHÁT HIỆN
  màu (np.int64(255), np.int64(255), np.int64(255)) nền 0.0: sigma 12 d=2 M5 sigma thấp không chia d: vượt khoảng nới 2 tối đa 62 mã, 109236 pixel-kênh => PHÁT HIỆN
  màu (np.int64(255), np.int64(255), np.int64(255)) nền 0.0: sigma 12 d=2 M6 Up lệch nửa texel: vượt khoảng nới 2 tối đa 2 mã, 4557 pixel-kênh => PHÁT HIỆN
  màu (np.int64(255), np.int64(255), np.int64(255)) nền 0.0: sigma 48 d=8 M1 cắt nhân 3 sigma: vượt khoảng nới 2 tối đa 0 mã, 0 pixel-kênh => KHÔNG phát hiện bằng ảnh
  màu (np.int64(255), np.int64(255), np.int64(255)) nền 0.0: sigma 48 d=8 M2 Up gần nhất: vượt khoảng nới 2 tối đa 3 mã, 20910 pixel-kênh => PHÁT HIỆN
  màu (np.int64(255), np.int64(255), np.int64(255)) nền 0.0: sigma 48 d=8 M3 Down lấy mẫu điểm: vượt khoảng nới 2 tối đa 6 mã, 132654 pixel-kênh => PHÁT HIỆN
  màu (np.int64(255), np.int64(255), np.int64(255)) nền 0.0: sigma 48 d=8 M5 sigma thấp không chia d: vượt khoảng nới 2 tối đa 118 mã, 730746 pixel-kênh => PHÁT HIỆN
  màu (np.int64(255), np.int64(255), np.int64(255)) nền 0.0: sigma 48 d=8 M6 Up lệch nửa texel: vượt khoảng nới 2 tối đa 3 mã, 76467 pixel-kênh => PHÁT HIỆN
```

### A.6 Thang H-B và byte theo P-B (3.5, 3.6)

```python
"""A.6: thang hạ H-B (kế hoạch 3.6) và byte theo bảng P-B (3.5), Fraction/số nguyên; ca cố định của test
`effect_ladder_fixed_budgets`. Hai cài đặt: (i) bảng P-B + thang; (ii) liệt kê mọi tổ hợp (bậc, tập bước còn chạy)
rồi chọn theo thứ tự ưu tiên của văn bản; so trên chuỗi ngẫu nhiên."""
import itertools, random

def ceil_div(a, b):
    return -(-a // b)

def bytes_of(T, steps, bpp=4):
    """steps: list (loại, d, sắc). Byte của mọi target của lớp theo bảng P-B."""
    tw, th = T
    full = tw * th * bpp
    x = any(k == "blur" and d == 1 for k, d, sh in steps) or any(k == "ds" for k, d, sh in steps)
    z = any(k == "ds" and d == 1 and not sh for k, d, sh in steps)
    ds = sorted({d for k, d, sh in steps if d > 1 and not sh})
    low = sum(2 * (tw // d) * (th // d) * bpp for d in ds)
    return full * (1 + x + z) + low

def ladder(T, chain, avail):
    """chain: list (loại, d_sigma, sắc). Trả ('layer_fallback', skipped) hoặc (plan, degraded, skipped)."""
    alive = list(range(len(chain)))
    skipped = 0
    while True:
        for k in range(4):
            steps = [(chain[i][0], 1 if chain[i][2] else min(8, chain[i][1] << k), chain[i][2]) for i in alive]
            if bytes_of(T, steps) <= avail:
                deg = sum((s[1] // chain[i][1]).bit_length() - 1 for s, i in zip(steps, alive) if not chain[i][2])
                return (steps, deg, skipped)
        if not alive:
            return ("layer_fallback", 1 + len(chain))
        alive.pop()          # bỏ bước cuối danh sách
        skipped += 1

def ladder_enum(T, chain, avail):
    """Cài đặt thứ hai: thứ tự ưu tiên = (số bước bỏ ít nhất, rồi bậc k nhỏ nhất); bước bỏ luôn là đuôi."""
    n = len(chain)
    for drop in range(n + 1):
        alive = list(range(n - drop))
        for k in range(4):
            steps = [(chain[i][0], 1 if chain[i][2] else min(8, chain[i][1] * 2 ** k), chain[i][2]) for i in alive]
            if bytes_of(T, steps) <= avail:
                deg = sum(int(round(__import__('math').log2(s[1] / chain[i][1]))) for s, i in zip(steps, alive) if not chain[i][2])
                return (steps, deg, drop)
    return ("layer_fallback", 1 + n)

T = (256, 256)
chain = [("blur", 2, False), ("ds", 1, False)]    # Blur sigma 12 px (d_sigma 2), DropShadow sigma 4 px (d_sigma 1)
print("(A.6a) byte theo bậc, T 256x256, [Blur 12 px, DropShadow 4 px]:")
for k in range(4):
    steps = [(c[0], min(8, c[1] << k), c[2]) for c in chain]
    print(f"   k={k}: {steps} -> {bytes_of(T, steps)} B")
for k in range(4):
    steps = [(chain[0][0], min(8, chain[0][1] << k), False)]
    print(f"   chỉ Blur, k={k}: {bytes_of(T, steps)} B")
print(f"   không bước nào: {bytes_of(T, [])} B")
print("(A.6b) ca cố định (ngân sách còn trống cho lớp -> kết cục, effects_degraded, effects_skipped):")
for avail in (10**7, 917504, 917503, 600000, 550000, 532480, 532479, 500000, 300000, 270000, 262144, 262143):
    r = ladder(T, chain, avail)
    assert r == ladder_enum(T, chain, avail), (avail, r, ladder_enum(T, chain, avail))
    if r[0] == "layer_fallback":
        print(f"   {avail:>9}: lùi cả lớp, degraded 0, skipped {r[1]}")
    else:
        print(f"   {avail:>9}: {r[0]}, degraded {r[1]}, skipped {r[2]}")
rng = random.Random(20261220)
n = 0
for _ in range(20000):
    T = (8 * rng.randrange(1, 64), 8 * rng.randrange(1, 64))
    chain = []
    for _ in range(rng.randrange(1, 5)):
        sharp = rng.random() < 0.2
        chain.append((rng.choice(["blur", "ds"]) if not sharp else "ds", 1 if sharp else rng.choice([1, 2, 4, 8]), sharp))
    full = bytes_of(T, [(c[0], c[1], c[2]) for c in chain])
    avail = rng.randrange(0, full + full // 2 + 1)
    assert ladder(T, chain, avail) == ladder_enum(T, chain, avail)
    n += 1
print(f"(A.6c) hai cài đặt thang khớp trên {n} ca ngẫu nhiên (seed 20261220)")
```

```text
(A.6a) byte theo bậc, T 256x256, [Blur 12 px, DropShadow 4 px]:
   k=0: [('blur', 2, False), ('ds', 1, False)] -> 917504 B
   k=1: [('blur', 4, False), ('ds', 2, False)] -> 688128 B
   k=2: [('blur', 8, False), ('ds', 4, False)] -> 565248 B
   k=3: [('blur', 8, False), ('ds', 8, False)] -> 532480 B
   chỉ Blur, k=0: 393216 B
   chỉ Blur, k=1: 294912 B
   chỉ Blur, k=2: 270336 B
   chỉ Blur, k=3: 270336 B
   không bước nào: 262144 B
(A.6b) ca cố định (ngân sách còn trống cho lớp -> kết cục, effects_degraded, effects_skipped):
    10000000: [('blur', 2, False), ('ds', 1, False)], degraded 0, skipped 0
      917504: [('blur', 2, False), ('ds', 1, False)], degraded 0, skipped 0
      917503: [('blur', 4, False), ('ds', 2, False)], degraded 2, skipped 0
      600000: [('blur', 8, False), ('ds', 4, False)], degraded 4, skipped 0
      550000: [('blur', 8, False), ('ds', 8, False)], degraded 5, skipped 0
      532480: [('blur', 8, False), ('ds', 8, False)], degraded 5, skipped 0
      532479: [('blur', 2, False)], degraded 0, skipped 1
      500000: [('blur', 2, False)], degraded 0, skipped 1
      300000: [('blur', 4, False)], degraded 1, skipped 1
      270000: [], degraded 0, skipped 2
      262144: [], degraded 0, skipped 2
      262143: lùi cả lớp, degraded 0, skipped 3
(A.6c) hai cài đặt thang khớp trên 20000 ca ngẫu nhiên (seed 20261220)
```

### A.7 Bố trí uniform, stride, khối, byte uniform trong ngân sách (3.5, 3.6, 3.7, C-B21)

Không biến môi trường. (4) là bản mô hình của `uniform_slots_do_not_overlap` (và PB-27: dòng "quy tắc cũ"); (8) chạy
lại so khớp hai cài đặt thang của A.6c với nhu cầu target + uniform.

```python
"""A.7: bố trí uniform mỗi pass (3.7), stride ô, chia khối, byte uniform theo P-B (3.5, 3.6), số pass của một khung
dưới ngân sách; số nguyên và struct.pack, không numpy. Số tính, không phải số đo GPU.

Luật bố trí WGSL ở không gian địa chỉ uniform (WGSL, mục "Memory Layout"): f32/i32/u32 căn 4 cỡ 4; vec2 căn 8 cỡ 8;
vec4 căn 16 cỡ 16; array<E, N> căn roundUp(16, căn E), bước phần tử roundUp(16, cỡ E) (uniform đòi bội 16);
struct căn roundUp(16, căn lớn nhất của thành viên), cỡ = roundUp(căn struct, offset cuối + cỡ cuối).
Giới hạn: wgpu-types 31.0.1 `Limits::defaults()` (engine xin device với `Limits::default()`, `offscreen.rs:54-72`).
"""
import math
import random
import struct

def round_up(k, n):
    return -(-n // k) * k

SCALAR = {"f32": (4, 4), "u32": (4, 4), "i32": (4, 4), "vec2<f32>": (8, 8), "vec2<i32>": (8, 8),
          "vec4<f32>": (16, 16)}

def align_size(t):
    if t.startswith("array<"):
        inner, n = t[len("array<"):-1].rsplit(", ", 1)
        a, s = SCALAR[inner]
        return round_up(16, a), round_up(16, s) * int(n)
    return SCALAR[t]

FIELDS = [                       # (tên, kiểu WGSL, mã struct.pack, số phần tử)
    ("weights", "array<vec4<f32>, 33>", "f", 132),   # w_j ở weights[j / 4][j % 4], j = 0..K
    ("color", "vec4<f32>", "f", 4),                    # Merge: màu bóng premultiplied tuyến tính
    ("mask_rect", "vec4<f32>", "f", 4),                # hộp hình, pixel khung (biểu diễn của L-b5)
    ("mask_radii", "vec4<f32>", "f", 4),               # bán kính góc (biểu diễn của L-b5)
    ("origin", "vec2<f32>", "f", 2),                   # T.min, pixel khung
    ("offset", "vec2<f32>", "f", 2),                   # off của Merge, pixel
    ("dir", "vec2<i32>", "i", 2),                      # e của H/V
    ("k", "u32", "I", 1),                              # K
    ("d", "u32", "I", 1),                              # bậc d
    ("flags", "u32", "I", 1),                          # bit 0: nhân M (bước đầu)
]

def layout(fields):
    off, amax, rows = 0, 0, []
    for name, t, code, n in fields:
        a, s = align_size(t)
        off = round_up(a, off)
        rows.append((name, t, code, n, off, s))
        off += s
        amax = max(amax, a)
    return rows, round_up(round_up(16, amax), off)

ROWS, SIZE = layout(FIELDS)
print("(1) EffectParams (uniform), offset và cỡ theo luật WGSL:")
for name, t, _, _, off, s in ROWS:
    print(f"    {name:10s} {t:22s} offset {off:4d} cỡ {s:3d}")
print(f"    SIZE = {SIZE} B; riêng trọng số {ROWS[0][5]} B = {ROWS[0][3]} chỗ f32 >= K + 1 = 129 (K <= 128)")
assert all(off % align_size(t)[0] == 0 for _, t, _, _, off, _ in ROWS)

LIM = dict(min_uniform_buffer_offset_alignment=256, max_uniform_buffer_binding_size=64 << 10,
           max_buffer_size=256 << 20, max_bind_groups=4, max_dynamic_uniform_buffers_per_pipeline_layout=8,
           max_uniform_buffers_per_shader_stage=12, max_sampled_textures_per_shader_stage=16,
           max_bindings_per_bind_group=1000, max_texture_dimension_2d=8192)
NEED = dict(max_bind_groups=2, max_dynamic_uniform_buffers_per_pipeline_layout=1,
            max_uniform_buffers_per_shader_stage=1, max_sampled_textures_per_shader_stage=2,
            max_bindings_per_bind_group=2, max_uniform_buffer_binding_size=SIZE)
print("(2) nhu cầu so Limits::default() (wgpu-types 31.0.1):")
for k, v in NEED.items():
    assert v <= LIM[k], k
    print(f"    {k}: cần {v}, có {LIM[k]}")

print("(3) stride = roundUp(alignment, SIZE) và quy tắc cũ (stride = alignment):")
for align in (32, 64, 128, 256):
    stride = round_up(align, SIZE)
    print(f"    alignment {align:3d}: stride {stride} B (dư {stride - SIZE} B/ô); quy tắc cũ chồng {SIZE - align} B"
          f" lên ô sau")
STRIDE = round_up(LIM["min_uniform_buffer_offset_alignment"], SIZE)

def encode(p):
    """Mã hoá một ô như CPU sẽ ghi (little-endian, offset của bảng (1)); phần đệm là 0."""
    out = bytearray(SIZE)
    for name, _, code, n, off, _ in ROWS:
        vals = p[name] if n > 1 else [p[name]]
        struct.pack_into("<" + code * n, out, off, *vals)
    return bytes(out)

def decode(b):
    p = {}
    for name, _, code, n, off, _ in ROWS:
        vals = list(struct.unpack_from("<" + code * n, b, off))
        p[name] = vals if n > 1 else vals[0]
    return p

def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]

def weights(sigma, K):
    w = [math.exp(-j * j / (2 * sigma * sigma)) for j in range(K + 1)]
    tot = w[0] + 2 * sum(w[1:])
    return [f32(x / tot) for x in w] + [0.0] * (132 - (K + 1))

def params(rng):
    sigma = rng.choice([0.25, 1, 4, 6, 8, 32])
    K = math.ceil(4 * sigma)
    return dict(weights=weights(sigma, K), color=[f32(rng.random()) for _ in range(4)],
                mask_rect=[f32(rng.uniform(-50, 50)) for _ in range(4)], mask_radii=[f32(rng.random()) for _ in range(4)],
                origin=[f32(8 * rng.randrange(-9, 9)) for _ in range(2)], offset=[f32(rng.uniform(-40, 40)) for _ in range(2)],
                dir=rng.choice([[1, 0], [0, 1]]), k=K, d=rng.choice([1, 2, 4, 8]), flags=rng.randrange(2))

def slots_per_chunk(max_buffer_size, stride):
    """Như `gpu/batch.rs:96` `instances_per_chunk_of`, cộng điều kiện ô cuối nằm trọn trong khối."""
    n = max(1, max_buffer_size // stride)
    while (n - 1) * stride + SIZE > max_buffer_size:
        n -= 1
    return n

def write_frame(ps, stride, per_chunk):
    """Mô hình CPU của các buffer uniform một khung: danh sách khối byte; ô s ở khối s // per_chunk, offset động
    (s % per_chunk) * stride; ghi theo thứ tự pass (ô sau ghi đè phần chồng của ô trước nếu stride < SIZE)."""
    n = len(ps)
    chunks = []
    for c in range(-(-n // per_chunk)):
        cnt = min(per_chunk, n - c * per_chunk)
        chunks.append(bytearray((cnt - 1) * stride + SIZE))
    for s, p in enumerate(ps):
        c, off = divmod(s, per_chunk)
        off *= stride
        assert off % LIM["min_uniform_buffer_offset_alignment"] == 0
        chunks[c][off:off + SIZE] = encode(p)
    return chunks

def read_back(chunks, s, stride, per_chunk):
    c, off = divmod(s, per_chunk)
    off *= stride
    return decode(bytes(chunks[c][off:off + SIZE]))

rng = random.Random(20261220)
print("(4) uniform_slots_do_not_overlap (mô hình CPU): N pass tham số khác nhau, đọc lại từng ô:")
for label, stride in (("stride mới", STRIDE), ("quy tắc cũ (stride = alignment)", 256)):
    for per_chunk in (3, 64, 1 << 30):
        bad = 0
        total = 0
        for _ in range(200):
            ps = [params(rng) for _ in range(rng.randrange(1, 40))]
            chunks = write_frame(ps, stride, per_chunk)
            for s, p in enumerate(ps):
                total += 1
                bad += read_back(chunks, s, stride, per_chunk) != p
        where = "một khối" if per_chunk == 1 << 30 else f"{per_chunk} ô/khối"
        print(f"    {label:32s} {where:10s}: {bad} / {total} ô đọc lại sai")
        if stride == STRIDE:
            assert bad == 0
lost = [name for name, _, _, _, off, s in ROWS if off + s > 256]
print(f"    quy tắc cũ: ô s + 1 ghi đè byte 256..{SIZE - 1} của ô s: trọng số chỗ {256 // 4}..131 và {lost[1:]}")

print("(5) chia khối theo max_buffer_size (như gpu/batch.rs:96):")
spc = slots_per_chunk(LIM["max_buffer_size"], STRIDE)
print(f"    stride {STRIDE}: {spc} ô/khối; offset động lớn nhất {(spc - 1) * STRIDE} + {SIZE}"
      f" = {(spc - 1) * STRIDE + SIZE} <= {LIM['max_buffer_size']}; offset động < 2^32: {(spc - 1) * STRIDE < 2**32}")

# (6) Pass và byte uniform theo P-B; ca cố định của 3.6.
PASSES = {("blur", 1): 2, ("blur", 2): 4, ("ds", 1): 3, ("ds", 2): 4, ("ds_sharp", 1): 1}

def passes_of(steps):
    n = 0
    for kind, d, sharp in steps:
        if sharp:
            n += 1
        else:
            n += PASSES[(kind, 1 if d == 1 else 2)]
    return n

print("(6) byte uniform = số pass x stride, ca cố định 3.6 (T 256x256, [Blur 12 px d_sigma 2, DropShadow 4 px d_sigma 1]):")
chain = [("blur", 2, False), ("ds", 1, False)]
for k in range(4):
    steps = [(c[0], min(8, c[1] << k), c[2]) for c in chain]
    print(f"    k={k}: {passes_of(steps)} pass, {passes_of(steps) * STRIDE} B")
for k in range(4):
    steps = [(chain[0][0], min(8, chain[0][1] << k), False)]
    print(f"    chỉ Blur, k={k}: {passes_of(steps)} pass, {passes_of(steps) * STRIDE} B")
print(f"    S-FS4/S-FS8: {2 * STRIDE} B; S-FS16..S-FS64: {4 * STRIDE} B; S-DS: {3 * STRIDE} B")

# (7) Số pass hiệu ứng lớn nhất của một khung dưới ngân sách GPU (mặc định 1 GiB), T nhỏ nhất của mỗi loại bước.
def bytes_of(T, steps, bpp=4):          # bảng P-B (3.5), như A.6
    tw, th = T
    full = tw * th * bpp
    x = any(k == "blur" and d == 1 for k, d, sh in steps) or any(k == "ds" for k, d, sh in steps)
    z = any(k == "ds" and d == 1 and not sh for k, d, sh in steps)
    ds = sorted({d for k, d, sh in steps if d > 1 and not sh})
    return full * (1 + x + z) + sum(2 * (tw // d) * (th // d) * bpp for d in ds)

BUDGET = 1 << 30
print("(7) pass hiệu ứng lớn nhất của một khung, ngân sách GPU 1 GiB (ResourceBudget::default), mỗi lớp một bước,"
      " T nhỏ nhất:")
for name, T, steps in (("DropShadow sắc offset 0", (8, 8), [("ds", 1, True)]),
                       ("Blur sigma <= 2 px (reach 19)", (40, 40), [("blur", 1, False)])):
    g = bytes_of(T, steps)
    p = passes_of(steps)
    n_old = BUDGET // g
    n_new = BUDGET // (g + p * STRIDE)
    u_old = n_old * p * STRIDE
    u_new = n_new * p * STRIDE
    print(f"    {name}: T {T[0]}x{T[1]}, target {g} B, {p} pass/lớp")
    print(f"      uniform KHÔNG tính vào ngân sách: {n_old} lớp, {n_old * p} pass, uniform {u_old} B"
          f" = {u_old / BUDGET:.2f} x ngân sách, {-(-n_old * p // spc)} khối")
    print(f"      uniform tính (Demand::instance):  {n_new} lớp, {n_new * p} pass, uniform {u_new} B,"
          f" target + uniform {n_new * (g + p * STRIDE)} <= {BUDGET}, {-(-n_new * p // spc)} khối")

# (8) Thang H-B với nhu cầu hai phần (target + uniform) khớp liệt kê; ví dụ hạ bậc làm tăng tổng.
def demand(T, steps):
    return bytes_of(T, steps) + passes_of(steps) * STRIDE

def ladder(T, chain, avail):
    alive = list(range(len(chain)))
    skipped = 0
    while True:
        for k in range(4):
            steps = [(chain[i][0], 1 if chain[i][2] else min(8, chain[i][1] << k), chain[i][2]) for i in alive]
            if demand(T, steps) <= avail:
                return (steps, skipped)
        if not alive:
            return ("layer_fallback",)
        alive.pop()
        skipped += 1

def ladder_enum(T, chain, avail):
    n = len(chain)
    for drop in range(n + 1):
        for k in range(4):
            steps = [(chain[i][0], 1 if chain[i][2] else min(8, chain[i][1] * 2 ** k), chain[i][2])
                     for i in range(n - drop)]
            if demand(T, steps) <= avail:
                return (steps, drop)
    return ("layer_fallback",)

rng = random.Random(20261220)
for _ in range(20000):
    T = (8 * rng.randrange(1, 64), 8 * rng.randrange(1, 64))
    chain = []
    for _ in range(rng.randrange(1, 5)):
        sharp = rng.random() < 0.2
        chain.append((rng.choice(["blur", "ds"]) if not sharp else "ds", 1 if sharp else rng.choice([1, 2, 4, 8]), sharp))
    full = demand(T, chain)
    avail = rng.randrange(0, full + full // 2 + 1)
    assert ladder(T, chain, avail) == ladder_enum(T, chain, avail)
small = [("blur", 1, False)], [("blur", 2, False)]
print("(8) thang H-B với nhu cầu target + uniform khớp liệt kê trên 20000 ca (seed 20261220); T 8x8 Blur:"
      f" d=1 {bytes_of((8, 8), small[0])} + {passes_of(small[0]) * STRIDE} = {demand((8, 8), small[0])} B,"
      f" d=2 {bytes_of((8, 8), small[1])} + {passes_of(small[1]) * STRIDE} = {demand((8, 8), small[1])} B"
      " (hạ bậc tăng tổng: thang thử mọi k, không giả định đơn điệu)")
```

```text
(1) EffectParams (uniform), offset và cỡ theo luật WGSL:
    weights    array<vec4<f32>, 33>   offset    0 cỡ 528
    color      vec4<f32>              offset  528 cỡ  16
    mask_rect  vec4<f32>              offset  544 cỡ  16
    mask_radii vec4<f32>              offset  560 cỡ  16
    origin     vec2<f32>              offset  576 cỡ   8
    offset     vec2<f32>              offset  584 cỡ   8
    dir        vec2<i32>              offset  592 cỡ   8
    k          u32                    offset  600 cỡ   4
    d          u32                    offset  604 cỡ   4
    flags      u32                    offset  608 cỡ   4
    SIZE = 624 B; riêng trọng số 528 B = 132 chỗ f32 >= K + 1 = 129 (K <= 128)
(2) nhu cầu so Limits::default() (wgpu-types 31.0.1):
    max_bind_groups: cần 2, có 4
    max_dynamic_uniform_buffers_per_pipeline_layout: cần 1, có 8
    max_uniform_buffers_per_shader_stage: cần 1, có 12
    max_sampled_textures_per_shader_stage: cần 2, có 16
    max_bindings_per_bind_group: cần 2, có 1000
    max_uniform_buffer_binding_size: cần 624, có 65536
(3) stride = roundUp(alignment, SIZE) và quy tắc cũ (stride = alignment):
    alignment  32: stride 640 B (dư 16 B/ô); quy tắc cũ chồng 592 B lên ô sau
    alignment  64: stride 640 B (dư 16 B/ô); quy tắc cũ chồng 560 B lên ô sau
    alignment 128: stride 640 B (dư 16 B/ô); quy tắc cũ chồng 496 B lên ô sau
    alignment 256: stride 768 B (dư 144 B/ô); quy tắc cũ chồng 368 B lên ô sau
(4) uniform_slots_do_not_overlap (mô hình CPU): N pass tham số khác nhau, đọc lại từng ô:
    stride mới                       3 ô/khối  : 0 / 4088 ô đọc lại sai
    stride mới                       64 ô/khối : 0 / 3891 ô đọc lại sai
    stride mới                       một khối  : 0 / 3936 ô đọc lại sai
    quy tắc cũ (stride = alignment)  3 ô/khối  : 2351 / 3634 ô đọc lại sai
    quy tắc cũ (stride = alignment)  64 ô/khối : 3673 / 3873 ô đọc lại sai
    quy tắc cũ (stride = alignment)  một khối  : 3674 / 3874 ô đọc lại sai
    quy tắc cũ: ô s + 1 ghi đè byte 256..623 của ô s: trọng số chỗ 64..131 và ['color', 'mask_rect', 'mask_radii', 'origin', 'offset', 'dir', 'k', 'd', 'flags']
(5) chia khối theo max_buffer_size (như gpu/batch.rs:96):
    stride 768: 349525 ô/khối; offset động lớn nhất 268434432 + 624 = 268435056 <= 268435456; offset động < 2^32: True
(6) byte uniform = số pass x stride, ca cố định 3.6 (T 256x256, [Blur 12 px d_sigma 2, DropShadow 4 px d_sigma 1]):
    k=0: 7 pass, 5376 B
    k=1: 8 pass, 6144 B
    k=2: 8 pass, 6144 B
    k=3: 8 pass, 6144 B
    chỉ Blur, k=0: 4 pass, 3072 B
    chỉ Blur, k=1: 4 pass, 3072 B
    chỉ Blur, k=2: 4 pass, 3072 B
    chỉ Blur, k=3: 4 pass, 3072 B
    S-FS4/S-FS8: 1536 B; S-FS16..S-FS64: 3072 B; S-DS: 2304 B
(7) pass hiệu ứng lớn nhất của một khung, ngân sách GPU 1 GiB (ResourceBudget::default), mỗi lớp một bước, T nhỏ nhất:
    DropShadow sắc offset 0: T 8x8, target 512 B, 1 pass/lớp
      uniform KHÔNG tính vào ngân sách: 2097152 lớp, 2097152 pass, uniform 1610612736 B = 1.50 x ngân sách, 7 khối
      uniform tính (Demand::instance):  838860 lớp, 838860 pass, uniform 644244480 B, target + uniform 1073740800 <= 1073741824, 3 khối
    Blur sigma <= 2 px (reach 19): T 40x40, target 12800 B, 2 pass/lớp
      uniform KHÔNG tính vào ngân sách: 83886 lớp, 167772 pass, uniform 128848896 B = 0.12 x ngân sách, 1 khối
      uniform tính (Demand::instance):  74898 lớp, 149796 pass, uniform 115043328 B, target + uniform 1073737728 <= 1073741824, 1 khối
(8) thang H-B với nhu cầu target + uniform khớp liệt kê trên 20000 ca (seed 20261220); T 8x8 Blur: d=1 512 + 1536 = 2048 B, d=2 384 + 3072 = 3456 B (hạ bậc tăng tổng: thang thử mọi k, không giả định đơn điệu)
```
