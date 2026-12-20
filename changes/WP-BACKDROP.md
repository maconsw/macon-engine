# WP-BACKDROP: `Effect::Backdrop`, tầng nền mờ của lớp, gốc backdrop (kế hoạch, BƯỚC 0)

Nguồn: ADR 0019 (QĐ-1, QĐ-3 bước 1 và 4, QĐ-4, QĐ-5, QĐ-8, QĐ-9, QĐ-10, QĐ-12, 4.4, 4.5, mục 6, mục 9, X1, X2, X4,
X6, X7, X10, X12, X13, X18, X19, 8.1, 8.2), ADR 0015 (QĐ-3, QĐ-4, QĐ-7, QĐ-9, QĐ-10, QĐ-12, QĐ-14, QĐ-15), ADR 0017
(QĐ-8, QĐ-9, QĐ-9.1, QĐ-9.2, `0017:482-586`), ADR 0018 (mục 3, QĐ-7, QĐ-9, QĐ-13); `ENGINE-FX-PLAN.md` (PM, ngoài repo:
`D:\maconsw\pm\macon-engine\plans\ENGINE-FX-PLAN.md`) hàng WP-SCENE và WP-BACKDROP (`:150-151`), mục 4.6–4.7, mục 5
(M-V3), đường găng (`:72`); `changes/WP-LAYER.md` (D-L 3.4, 3.5, 3.7, 3.8, 3.10, 3.14, mục 5), `changes/WP-BLUR.md`
(3.3–3.12, 6.1, 6.5, 7.3, mục 9). Nhánh `docs/wp-glass-plan` từ `origin/main` `2518887`. Mọi `tệp:dòng` dưới
`crates/macon-engine/src/` đọc ở `2518887` (suy ra từ mã, chưa chạy).

**Phạm vi (chủ dự án 2026-12-20, "xem lên plan cho glass"):** chuỗi cuối của FX gồm Backdrop, Glass và Liquid Glass. Tệp
này là **Backdrop**: chụp và làm mờ nền phía sau lớp có hình, ghép theo công thức duy nhất QĐ-3 bước 4, gốc backdrop,
`R` cho backdrop ở gốc cấp cao nhất, phương án lùi, ngân sách, damage. Glass (`noise`, `highlight`, preset `glass`,
`ColorMatrix`, `Noise`) và Liquid Glass (`Refraction`) ở `changes/WP-GLASS.md`, xây trên tệp này.

**Trạng thái: kế hoạch, chưa có mã, chưa duyệt.** Các câu hỏi Q-K1..Q-K13 (8.2) chờ chủ dự án/PM. Bước của kế hoạch này
ghi `bk0`..`bk14`; bước của WP-LAYER ghi `L-b0`..`L-b13`, của WP-BLUR ghi `bl0`..`bl14`. Trên `main` `2518887` WP-LAYER
mới có mã tới `L-b3` (PR #183, #185, #186, #187: `display_list/layer.rs`, `gpu/layer_decide.rs`, lượt biên, cây hậu
tố); WP-BLUR **chưa** có mã (PR #184 chỉ là kế hoạch). Mọi tên hàm, móc, test của hai WP đó trích ở đây (trừ phần đã
merge) là **kế hoạch** (C-K23).

**Nhãn nguồn.** "suy ra từ mã" = đọc mã ở `2518887`, chưa chạy. "tính" = số học tay hoặc Python cục bộ, lệnh nguyên văn ở
phụ lục A (không ghi tệp vào repo). "mô hình" = như "tính" nhưng là mô hình kế hoạch (byte, pass). "chưa đo: cần home1" =
bước `bk0` hoặc bước ghi trong 2.3. "chưa đo: cần RTX" = máy của chủ dự án qua `gpu-run` (#116). Không số nào ở đây là
số đo GPU. Không chạy cargo nào cho kế hoạch này.

## 0. Quyết định đã có, không đổi trong WP này

- ADR 0019, 0015, 0017, 0018 đã duyệt. API công khai của WP này **chỉ** gồm mục của ADR 0019: 4.4 (`Effect::Backdrop`,
  `BackdropFilter` với `new`, `css`, `with_saturation`, `with_brightness`, `with_tint`, `with_fallback`,
  `effective_fallback`), 4.1 (`MAX_BACKDROPS`), 4.5 (`FrameStats::backdrops`). `BackdropFilter::glass`, `noise`,
  `highlight` thuộc WP-GLASS. Thời điểm công khai là câu hỏi Q-K1 (mục 0 không tự quyết).
- Công thức ghép duy nhất (ADR 0019 QĐ-3 bước 4, `0019:134`):
  `out = (1 − o) · B + o · (C' + (1 − a_C') · (M · N + (1 − M) · B))`; lớp có `Backdrop` chạy thật **bắt buộc** có bản chụp
  `B̂` và pass ghép tắt blend trong hộp hình (`0019:140`). Không đổi.
- Gốc backdrop (QĐ-5): cấp cao nhất đọc `R`; mỗi lớp tổ tiên cần target và mỗi viewport là gốc. Backdrop chồng backdrop
  thấy bảng dưới. `MAX_BACKDROPS = 8` mỗi khung (Q9, chủ dự án chấp nhận 2026-12-14, số chốt sau M-V3).
- `R` (ADR 0015 QĐ-9, ADR 0017 `0017:499`, `:515`): `R` được muốn khi cờ damage rendering bật **hoặc** có pass đọc cảnh
  trong `K_SCENE = 60` khung gần nhất; khung có backdrop và `a > 0` vẽ toàn khung (F); khung có backdrop không đi D trừ
  khi không có `R` (phương án lùi). Mã đã có quy tắc này ở máy trạng thái (`gpu/retained/policy.rs:341-344`, `:417-470`).
- Phương án lùi (QĐ-8 hàng `Backdrop`): hình tô màu lùi đặc `F = effective_fallback()` cùng mặt nạ, nội dung lớp vẫn vẽ;
  `effects_skipped`; bậc hạ `effects_degraded`. Thứ tự hạ (`0019:246`): hạ độ phân giải blur/backdrop trước, rồi lùi
  từng hiệu ứng theo thứ tự Refraction → Backdrop → bộ lọc nội dung, cuối cùng cả lớp.
- Không cache tầng nền (QĐ-4, sửa 7): `N`, `B̂`, `out` không bao giờ vào cache; WP này không có cache qua khung (như
  Q-B13 (a) của WP-BLUR).
- Q4 và cách áp (Q-B3, chủ dự án 2026-12-20; ADR 0019 mục 6 sửa 11): Q4 là cổng của thuật toán `f64`; cổng GPU là khoảng
  8 bit; lệch GPU so lý tưởng chỉ đo. Q10: `Rgba16Float` chỉ khi có cả bằng chứng dải màu và bằng chứng nguyên nhân 8 bit.
- `B_eff` (ADR 8.2): WP này **không** cài lại; target của backdrop đi qua cùng `B_eff` và X18 thêm ca backdrop
  (`0019:762`). `α = 0,75` là **tạm** (Q-B7, chủ dự án 2026-12-20), chốt chính thức sau ĐO-OOM (#114).
- WebGPU Core, không feature, **không compute shader** (ADR 0015 QĐ-10). Không thêm phụ thuộc; PRNG trong test tự viết,
  seed cố định. Không đổi `Cargo.toml`, `Cargo.lock`, `deny.toml`, `rust-toolchain.toml`, `.github`, ADR trong PR mã;
  chữ ADR cần sửa theo quyết định đi PR tài liệu riêng (như `docs/adr-blur-decisions`).
- Test GPU mới là unit test của crate trong `src/offscreen/backdrop*_tests.rs` (cùng lý do WP-LAYER mục 0); không thêm
  dòng `GPU_TESTS`, không chạm `.github`.
- Không đổi shader có sẵn ngoài phần WP-BLUR đã định (`gpu/effect.wgsl`, thêm cờ đọc gốc, 3.6). Shader mới
  `gpu/backdrop.wgsl` (ghép) chỉ từ `bk5`; hàm mặt nạ SDF dùng chung với `gpu/layer.wgsl` của `L-b5`.

## 1. Mâu thuẫn và chỗ nguồn không nói (nêu, không chặn)

| # | Nguồn | Vấn đề | Cách xử lý trong kế hoạch |
|---|---|---|---|
| C-K1 | ADR 0019 QĐ-5 (`0019:187`): "Đọc gốc không phải `R`: kế hoạch pass chép vùng thu sang target tạm trước khi lấy mẫu (`PassWork::Copy` … vì không pass nào vừa đọc vừa ghi cùng target)"; QĐ-3 (`0019:140`): gốc không phải `R` dùng bản chép vùng thu làm `B̂` | Lý do của chép là K3 (`gpu/plan.rs:616-625`): pass ghi gốc không được đọc gốc. Thiết kế 3.4 **cắt** pass của gốc tại mỗi backdrop, nên pass `Down` (hoặc `H` khi `d = 1`) đọc gốc khi không pass nào đang ghi nó: K3 không vi phạm, ở mọi loại gốc. Chép vùng thu độ phân giải đầy đủ tốn `4·|A|` byte (S-BD4 1080p: 3.599.360 B mỗi bảng, A.1) mà không cần | Q-K7: mọi gốc đọc trực tiếp ở pass đầu của chuỗi mờ; `B̂` luôn là bản chép **hộp hình** (như nhánh gốc `R` của ADR). Chữ QĐ-5/QĐ-3 làm rõ ở PR tài liệu riêng (N-K9) |
| C-K2 | `ENGINE-FX-PLAN.md:151`: "chép vùng thu (bounds + 3σ, kẹp vào khung) từ `R` → downsample → blur → `Composite`" | Như C-K1 cho gốc `R`; `3σ` khác `reach` của WP-BLUR (`8·⌈σ_px/2⌉ + 11`, WP-BLUR 3.3) | Theo 3.3, 3.4 |
| C-K3 | `ENGINE-FX-PLAN.md:151`, ADR 0019 mục 6 (`0019:676`): bộ nhớ "tạm ≤ 2 MiB (1080p, `d = 4`) ngoài `R`" cho 4 bảng 25 % màn hình, σ 24 px; ADR sửa 6 thêm `B̂` 1,98 MiB mỗi bảng | Mô hình (A.1): target mờ của 4 bảng 1.799.680 B (1,72 MiB, đạt 2 MiB); thêm `B̂` 4 × 2.073.600 B ⇒ tổng 10.094.080 B (9,63 MiB). Không dùng lại target giữa bảng (C-B8, K12) nên đỉnh cấp phát là tổng, không phải "thêm một bản" | Q-K10: tiêu chí bộ nhớ = byte theo mô hình P-K (3.5), như Q-B11; số ADR ghi để so (7.1) |
| C-K4 | ADR 0019 mục 6 (`0019:676`): ms backdrop "soạn trước sửa 6: chưa gồm pass chép `B̂`" | Số ms đăng ký phải nói có gồm `B̂` không | N-K1 giữ ≤ 1,5 / ≤ 2,5 ms và **gồm** mọi pass (chép `B̂`, đoạn cắt của gốc); trượt thì báo, chủ dự án quyết (7.1) |
| C-K5 | ADR 0019 QĐ-5 (`0019:190`): `MAX_BACKDROPS` "đếm mọi backdrop chạy thật"; "Backdrop thứ 9 trở đi theo thứ tự vẽ dùng phương án lùi" | "Chạy thật" chỉ biết sau thang ngân sách, mà thang chạy theo thứ tự hậu tố (con trước cha, WP-LAYER 3.5), khác thứ tự vẽ. Xếp hạng sau ngân sách làm tập bị lùi phụ thuộc ngân sách và thứ tự pass | Q-K5: hạng theo thứ tự **tiền tố** của display list, đếm backdrop **đủ điều kiện** (không bị cull, gốc có target) **trước** thang ngân sách; 8 hạng đầu được thử, từ hạng 9 lùi. Backdrop hạng ≤ 8 lùi vì ngân sách không nhường chỗ cho hạng 9 (3.8) |
| C-K6 | ADR 0019 4.4: `BackdropFilter` có trường công khai `noise`, `highlight`; "viền sáng trong" **không** có công thức trong ADR | Công khai `BackdropFilter` trước khi vẽ được `noise`/`highlight` là hứa thứ chưa vẽ (ADR mục 9, `0019:855`); công thức `highlight` là thẩm mỹ, cần chủ dự án (M-V3) | Q-K1: `bk*` giữ mọi thứ `pub(crate)`; công khai một đợt ở WP-GLASS (`gl6`) khi `noise`, `highlight`, `glass` vẽ được |
| C-K7 | `ENGINE-FX-PLAN.md:150` WP-SCENE riêng ("`SceneTarget` … chép/blit sang swapchain … RTX + cửa sổ") | Phần máy trạng thái đã có: `R` là ô của `TargetPool` (`TargetKind::Scene`, `gpu/targets/book.rs:186`), quy tắc `wanted` có nhánh pass đọc cảnh (`gpu/retained/policy.rs:341-344`), `select` ép toàn khung và không đi D theo chuỗi khi có backdrop (`:438-466`). Còn thiếu: (a) đầu vào `scene_reads` luôn `false` (`gpu/retained.rs:251-253`); (b) cửa sổ không có `R`: `Gpu::draw` truyền `output = None` ⇒ luôn D (`gpu/draw.rs:527-531`); (c) offscreen chỉ thêm `COPY_DST` khi cờ retained bật (`offscreen.rs:729-734`) | Q-K9: (a), (c) làm ở `bk5` (offscreen, headless); (b) là WP-SCENE còn lại (cửa sổ), điều kiện của bước công khai (WP-GLASS `gl6`), không chặn `bk*` |
| C-K8 | `gpu/plan.rs:676-684` K13: pass vẽ vào attachment nhiều mẫu phải `Clear`, `Discard`, resolve; ADR 0015 QĐ-10: attachment dùng `TRANSIENT_ATTACHMENT` khi có | Cắt pass của gốc 4 mẫu (`Msaa::X4`, hoặc `Auto` khi gốc có path) tại backdrop cần đoạn sau `Load` attachment của đoạn trước: trái K13 và trái `TRANSIENT` | Q-K8 (a): attachment của pass bị cắt không `TRANSIENT`, `Store` giữa các đoạn, `Load` ở đoạn sau; K13 thêm ngoại lệ "đoạn tiếp nối" (3.4). Dò ở `bk0` (D-5) |
| C-K9 | `gpu/plan.rs:56-62` `PassWork::Copy { src, rect }`; K8 (`:686-699`) dùng **cùng** `rect` cho nguồn và đích; bộ encode bỏ qua `src`/`rect`, chỉ chép cả `R` lên đích (`gpu/draw.rs:1206-1210`, `gpu/targets.rs:285-295`) | `B̂` là chép một hộp của gốc vào texture cỡ hộp (gốc toạ độ khác) | `PassWork::Copy` thêm `dst_origin`; K8 kiểm hai hộp; encode chép theo hộp (3.4, `bk4`) |
| C-K10 | `TargetDesc::viewport` (`gpu/targets/book.rs:109-116`): `ATTACHMENT | SAMPLED`, không `COPY_SRC`; target lớp dùng cùng mô tả (`:189-193`) | Chép `B̂` từ gốc là lớp/viewport cần `COPY_SRC` trên nguồn (K8) | D-4: thêm `COPY_SRC` vào `TargetDesc::viewport` (một mô tả, giữ dùng lại ô giữa viewport và lớp, I-L6b). A/B 82 ca và cảnh lớp ở `bk0` phải cùng byte |
| C-K11 | `profile.rs:250-252`: `passes` chỉ đếm render pass; `gpu/frame_timer.rs:22` `MAX_TIMED_PASSES = 16` | Mỗi backdrop thêm 2–3 pass mờ và một đoạn cắt của gốc; S-BD4 có 17 render pass (5 đoạn gốc + 12 pass mờ, 3.5) > 16 ⇒ `gpu_passes_untimed > 0`, bộ đo từ chối (WP-BLUR 7.3) | Q-K11: nâng `MAX_TIMED_PASSES` lên 32 ở `bk14` trước khi đo (nợ N-9 của WP-BLUR); chép không là render pass, đếm ở bộ đếm `pub(crate)` `backdrop_copies` |
| C-K12 | ADR 0019 QĐ-7 (`0019:227`): ngoài vùng thu thì "kẹp cạnh (kéo màu)"; `ENGINE-FX-PLAN.md:151`: "cạnh phần tử không kéo màu ngoài khung (ca bảng sát mép)"; WP-BLUR Q-B9: blur **nội dung** coi ngoài `T` là trong suốt | Ba câu nói về ba biên khác nhau; ADR không định nghĩa biên đọc của gốc lớp/viewport | Q-K4: hàm đọc gốc `G`-kẹp (3.3): ngoài vùng có thể có nội dung của gốc thì kẹp cạnh; trong vùng đó mà ngoài target của gốc thì 0. Đọc câu của kế hoạch FX là "không lấy màu rác/đen từ ngoài khung" (kẹp thoả) |
| C-K13 | ADR 0019 4.4 (`0019:572`): RGB không hữu hạn của `fallback` "kẹp như mọi `Color` … giá trị kẹp do WP-BACKDROP chốt"; QĐ-9 bảng 1 sửa 11 (`0019:262`): màu `tint`/`fallback` "WP-BACKDROP quyết"; WP-BLUR mục 9 đề xuất qua cùng phép kiểm màu của `with_effects` | NaN trong màu làm `==` của lớp sai với chính bản sao (C-B22 của WP-BLUR) | Q-K2 (a): `with_effects` trả `InvalidEffect` khi `tint` có kênh không hữu hạn hoặc RGB của `fallback` không hữu hạn; alpha `fallback` (kể cả NaN) ép 1 và lưu đã ép |
| C-K14 | ADR 0019 4.4: `saturation`, `brightness` "1 = không đổi", không trần; QĐ-9 bảng 1: số ngoài miền thì kẹp | Không có miền ⇒ không kẹp được; `+∞` cho NaN trong shader | Q-K3: NaN ⇒ 1; âm ⇒ 0; trần `MAX_BACKDROP_GAIN = 4` (đề xuất) |
| C-K15 | WP-BLUR Q-B10: lưới hạ mẫu neo theo **lớp** (nội dung đi cùng lớp) | Đầu vào của backdrop là **nền**, nằm trong toạ độ khung; neo theo lớp thì bảng di chuyển 1 px trên nền đứng yên đổi pha hạ mẫu ⇒ nền mờ "rung" | Q-K6: lưới vùng thu neo theo toạ độ khung (`8ℤ²`), 3.3 |
| C-K16 | ADR 0019 X12 (c) (`0019:720`): `ColorMatrix::grayscale(1)` trong lớp có `Backdrop` | `ColorMatrix` thuộc WP-GLASS (Q-B14) | X12 (a), (b), (d) ở `bk7`; (c) ở WP-GLASS (`gl3`) |
| C-K17 | `ENGINE-FX-PLAN.md:151` "mới `gpu/composite.wgsl`"; WP-BLUR 3.5 ghép bằng blit, không có pass `Composite` | Ghép của backdrop là một lệnh vẽ (tắt blend) trong đoạn tiếp theo của pass gốc, không phải pass riêng | Tệp `gpu/backdrop.wgsl`; không có `PassWork::Composite` (3.4) |
| C-K18 | `Lifetimes::peak_bytes` (`gpu/plan.rs:303-306`): đỉnh = max theo pass của tổng target **đang sống** | Target của bảng 1 chết trước khi target của bảng 2 sinh, nhưng không dùng chung ô (K12, C-B8 của WP-BLUR) nên texture vẫn cấp riêng, pin cả khung: byte thật = tổng | Tiêu chí bộ nhớ và `U_k` dùng **tổng byte cấp trong khung** (như bước 0 của `kiểm`, WP-LAYER 3.8); `transient_peak_bytes` chỉ báo (7.1) |
| C-K19 | `offscreen.rs:729-734`: `COPY_DST` của đích chỉ khi cờ retained bật | Khung có backdrop muốn `R` dù cờ tắt (ADR 0017 `:515`), nhưng chép `R` sang đích cần `COPY_DST` (K8) | `bk5`: đích offscreen có `COPY_DST` khi cờ bật **hoặc** list có backdrop |
| C-K20 | ADR 0017 QĐ-9.2 (`gpu/retained/policy.rs:454-461`): khung đổi cỡ đi D (không cấp `R` mới khi đang đổi cỡ) | Khung đổi cỡ có backdrop ⇒ mọi bảng kính lùi về màu đặc trong lúc kéo cửa sổ (nhấp nháy) | Q-K13; chỉ có hiệu lực khi cửa sổ có `R` (WP-SCENE). Offscreen mỗi `render` một cỡ, không gặp |
| C-K21 | ADR 0019 QĐ-6 nói `saturate` theo `feColorMatrix` nhưng không nêu hệ số độ chói | Bão hoà của backdrop cần hệ số ngay ở WP này | Hệ số Rec. 709 tuyến tính `(0,2126, 0,7152, 0,0722)`, một hằng dùng chung với `ColorMatrix::saturate` của WP-GLASS (3.6) |
| C-K22 | ADR 0019 mục 6: Backdrop ms đo trên "4 bảng × 25 % màn hình" không nói vị trí | Byte và lề phụ thuộc vị trí (bảng sát mép đích có vùng thu ra ngoài đích) | Cảnh S-BD4 cố định ở 7.2: bốn ô góc phần tư |
| C-K23 | WP-LAYER `L-b4`..`L-b13`, WP-BLUR `bl0`..`bl14`: kế hoạch, chưa có mã | Mọi tên trích (`kiểm`, `DENY_LAYER_TARGETS`, `EffectParams`, `effect.wgsl`, `layer_budget_fallbacks`, H-B, `EPS_Q` …) có thể đổi khi cài | R-K1; mỗi `bk*` bắt đầu bằng đối chiếu tên với mã đã merge (5.1) |

## 2. Hiện trạng thật của mã (`2518887`)

### 2.1 Bảng hiện trạng (suy ra từ mã)

| Hạng mục | Có gì | Thiếu gì cho WP-BACKDROP |
|---|---|---|
| Tham số hiệu ứng | `graphics/effect.rs`: `BoxShadow`, `MAX_EFFECT_SIGMA_DP = 64`, `SIGMA_IDENTITY_PX = 0,25` (`:26`) | `Effect` (WP-BLUR `bl3`), `Effect::Backdrop`, `BackdropFilter`, `MAX_BACKDROPS`, `MAX_BACKDROP_GAIN`, `EffectKind::Backdrop` dùng thật |
| Display list | `Primitive::Layer`, `LayerPrimitive`, `layer_depth`, `layer_count` cập nhật trong `push` (`display_list.rs:748-771`, `:829-831`, `:951-952`, `:1035-1038`) | `backdrop_count` cùng cơ chế (3.1), đọc **trước** khi dựng để báo `scene_reads` |
| Kế hoạch khung | `PassWork { Draw(LayerIndex), Copy { src, rect } }` (`gpu/plan.rs:56-62`); `PassGroup { Scene, Viewport, Layer }`, `COUNT = 3` (`:70-90`); K1–K13 (`:233-270`); `Lifetimes` (`:288-307`) | Cắt `Draw` theo đoạn batch, `Copy` có `dst_origin`, ngoại lệ K13 cho đoạn tiếp nối, nhóm `Backdrop` (3.4) |
| Pool | `TargetKind { Viewport, Scene, MsaaAttachment, Layer }` (`gpu/targets/book.rs:184-194`); `TargetDesc::viewport` không `COPY_SRC` (`:109-116`), `TargetDesc::scene` có (`:119-128`) | `COPY_SRC` cho mô tả viewport/lớp (D-4); target `EffectTransient` (WP-BLUR `bl4`); mô tả `B̂` (`COPY_DST | SAMPLED`) |
| `R` | Ô `Persistent(TargetOwner::Scene)`; máy trạng thái `gpu/retained/policy.rs` có `scene_reads`, `K_SCENE = 60` (`:49`), `wanted()` (`:341-344`), `select` có nhánh backdrop (`:438-466`), đột biến `BackdropTakesDirect`; `copy_scene_to` (`gpu/targets.rs:285-295`) | `scene_reads` thật (`gpu/retained.rs:251-253` truyền `false`); cửa sổ có `R` (WP-SCENE, C-K7) |
| Offscreen | Đích có `COPY_DST` khi cờ retained bật (`offscreen.rs:729-734`) | Thêm điều kiện "có backdrop" (C-K19) |
| Mặt nạ, ghép lớp | Kế hoạch WP-LAYER: `gpu/layer.wgsl` (`L-b5`), blit `(1, 1, 1, o)` (`L-b4`) | Pipeline ghép backdrop (tắt blend, đọc `B̂`, `N`, `C'`) và biến thể lùi đặc |
| Chuỗi mờ | Kế hoạch WP-BLUR: `gpu/blur_plan.rs` (`d_σ`, `K`, trọng số, `reach`), `gpu/effect.wgsl` (`fs_down`, `fs_blur`), ô uniform U-B (`EffectParams`, `SIZE` 624, stride 768) | Cờ "đọc gốc qua hàm `G`-kẹp" và hai trường hộp (3.6) |
| Bộ đếm | `FrameStats::shadows` (`profile.rs:274`), `passes` (`:252`), `effects_skipped`, `effects_degraded`, `transient_peak_bytes` | `FrameStats::backdrops` (ADR 4.5); `backdrop_copies`, `backdrop_rank_skipped`, `backdrop_plan_log` (`pub(crate)`) |

### 2.2 Tham chiếu và golden hiện có

- Golden CPU: trần < 100 KiB (WP-BLUR 2.2); ảnh mờ nén kém. Theo Q-B5: không commit PNG, ghim sha256 ảnh thuật toán.
- Tham chiếu CPU hiện có: `graphics/golden_cpu.rs`, `graphics/layer_ref.rs` (`L-b1`, PR #186), `graphics/shadow_ref.rs`. Tham
  chiếu blur ảnh rời rạc là `graphics/blur_ref.rs` của `bl1` (kế hoạch). Chưa có tham chiếu backdrop: mới ở `bk1`.

### 2.3 Số chưa có (chưa đo: cần home1, trừ dòng ghi RTX)

| Số | Bước | Ghi chú |
|---|---|---|
| `copy_texture_to_texture` vùng con có `dst_origin` giữa hai texture `Rgba8UnormSrgb` (và biến thể `Bgra8UnormSrgb`) cho đúng byte trên llvmpipe | `bk0` (D-1) | Dò, không commit mã thăm dò |
| Thêm `COPY_SRC` vào `TargetDesc::viewport`: A/B 82 ca `rt1_ab` và cảnh lớp cùng sha256, cùng bộ đếm | `bk0` (D-4) | C-K10 |
| Pass 4 mẫu cắt hai đoạn (`Store` rồi `Load` attachment không `TRANSIENT`) bằng từng byte pass một đoạn | `bk0` (D-5) | C-K8, Q-K8 |
| `size_of::<Effect>()`, `size_of::<LayerPrimitive>()` khi `Effect` có `Backdrop` | `bk0`, `bk2` | `BackdropFilter` 56 B (tính: 5 `f32` 20 B + `tint` 16 B + `Option<Color>` 20 B; căn 4) |
| `ε_q` kênh alpha | đọc từ `L-b0` | Như WP-BLUR 2.3 |
| Bề rộng khoảng 8 bit của ảnh backdrop (cảnh 6.1) | `bk1` | Mô hình khoảng chưa chạy (8.3) |
| `encode_ns`, `render` của S-BD-thẳng (7.2) | `bk0` | Baseline và biến thiên |
| ms GPU của S-BD4, S-GL1, S-BDFS | `bk14` | chưa đo: cần RTX (#116) |
| OOM thật có backdrop (ĐO-OOM, X18) | `bk11`, `bk14` | chưa đo: cần RTX (#114) |
