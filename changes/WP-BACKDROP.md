# WP-BACKDROP: `Effect::Backdrop`, tầng nền mờ của lớp, gốc backdrop (kế hoạch, BƯỚC 0)

Nguồn: ADR 0019 (QĐ-1, QĐ-3 bước 1 và 4, QĐ-4, QĐ-5, QĐ-8, QĐ-9, QĐ-10, QĐ-12, 4.4, 4.5, mục 6, mục 9, X1, X2, X4,
X6, X7, X10, X12, X13, X18, X19, 8.1, 8.2), ADR 0015 (QĐ-3, QĐ-4, QĐ-7, QĐ-9, QĐ-10, QĐ-12, QĐ-14, QĐ-15), ADR 0017
(QĐ-8, QĐ-9, QĐ-9.1, QĐ-9.2, `0017:482-586`), ADR 0018 (mục 3, QĐ-7, QĐ-9, QĐ-13); `ENGINE-FX-PLAN.md` (tài liệu PM
`plans/ENGINE-FX-PLAN.md`, ngoài repo) hàng WP-SCENE và WP-BACKDROP (`:150-151`), mục 4.6–4.7, mục 5
(M-V3), đường găng (`:72`); `changes/WP-LAYER.md` (D-L 3.4, 3.5, 3.7, 3.8, 3.10, 3.14, mục 5), `changes/WP-BLUR.md`
(3.3–3.12, 6.1, 6.5, 7.3, mục 9). Nhánh `docs/wp-glass-plan` từ `origin/main` `2518887`. Mọi `tệp:dòng` dưới
`crates/macon-engine/src/` đọc ở `2518887` (suy ra từ mã, chưa chạy).

**Phạm vi (chủ dự án 2026-12-20, "xem lên plan cho glass"):** chuỗi cuối của FX gồm Backdrop, Glass và Liquid Glass. Tệp
này là **Backdrop**: chụp và làm mờ nền phía sau lớp có hình, ghép theo công thức duy nhất QĐ-3 bước 4, gốc backdrop,
`R` cho backdrop ở gốc cấp cao nhất, phương án lùi, ngân sách, damage. Glass (`noise`, `highlight`, preset `glass`,
`ColorMatrix`, `Noise`) và Liquid Glass (`Refraction`) ở `changes/WP-GLASS.md`, xây trên tệp này.

**Trạng thái: kế hoạch, chưa có mã; mọi câu hỏi Q-K1..Q-K15 (8.2) đã có quyết định.** Q-K7, Q-K8, Q-K9, Q-K11, Q-K12 PM
quyết 2026-12-20; Q-K1..Q-K6, Q-K10, Q-K13, Q-K14, Q-K15 chủ dự án quyết 2026-12-21 (review đầu `aba01adb`), ghi nguyên
văn ở cột "Quyết định" của 8.2. Chủ dự án cho phép merge kế hoạch sau khi ghi quyết định và CI xanh. Thay đổi hợp đồng của
Q-K2, Q-K3, Q-K4, Q-K5, Q-K7, Q-K10, Q-K14, Q-K15 cần PR ADR riêng (PM giao, không làm trong PR kế hoạch); **bước nào
triển khai hợp đồng mới thì chưa triển khai trước khi ADR tương ứng merge** (5.1 (1)). Nhánh đã gộp `origin/main`
`1f99b1f` (WP-BLUR có mã `bl2`: `gpu/blur_plan.rs`, `gpu/effect_bounds.rs`, PR #198; `render` trả `Error::Device` sau
mất device, PR #196); `tệp:dòng` của kế hoạch vẫn đọc ở `2518887`, đối chiếu lại ở `bk0` D-6 (R-K1). Bước của kế hoạch này
ghi `bk0`..`bk14`; bước của WP-LAYER ghi `L-b0`..`L-b13`, của WP-BLUR ghi `bl0`..`bl14`. Trên `main` `2518887` WP-LAYER
mới có mã tới `L-b3` (PR #183, #185, #186, #187: `display_list/layer.rs`, `gpu/layer_decide.rs`, lượt biên, cây hậu
tố); WP-BLUR **chưa** có mã (PR #184 chỉ là kế hoạch). Mọi tên hàm, móc, test của hai WP đó trích ở đây (trừ phần đã
merge) là **kế hoạch** (C-K23).

**Nhãn nguồn.** "suy ra từ mã" = đọc mã ở `2518887`, chưa chạy. "tính"/"mô hình" = số do script
`changes/WP-BACKDROP-model/model.py` sinh (phụ lục A; chạy trên home1, kết quả nguyên văn ở A.0; `--check` kiểm số trích
trong văn bản). "chưa đo: cần home1" = bước `bk0` hoặc bước ghi trong 2.3. "chưa đo: cần RTX" = máy của chủ dự án qua
`gpu-run` (#116). Không số nào ở đây là số đo GPU. Không chạy cargo nào để sinh số của kế hoạch này.

## 0. Quyết định đã có, không đổi trong WP này

- ADR 0019, 0015, 0017, 0018 đã duyệt. API công khai của WP này **chỉ** gồm mục của ADR 0019: 4.4 (`Effect::Backdrop`,
  `BackdropFilter` với `new`, `css`, `with_saturation`, `with_brightness`, `with_tint`, `with_fallback`,
  `effective_fallback`), 4.1 (`MAX_BACKDROPS`), 4.5 (`FrameStats::backdrops`). `BackdropFilter::glass`, `noise`,
  `highlight` thuộc WP-GLASS. Thời điểm công khai là câu hỏi Q-K1 (mục 0 không tự quyết); tới lúc đó biến thể sống trong
  `EffectEntry` nội bộ, không trong `Effect` (3.1, C-K26).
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
  8 bit; lệch GPU so lý tưởng chỉ đo. Q10: `Rgba16Float` chỉ khi có cả bằng chứng dải màu và bằng chứng nguyên nhân 8 bit; đã bật cho
  `Down`, `H`, `V` của backdrop (ADR 0019 mục 12, sửa 17; 11.4).
- `B_eff` (ADR 8.2): WP này **không** cài lại; target của backdrop đi qua cùng `B_eff` và X18 thêm ca backdrop
  (`0019:762`). `α = 0,75` là **tạm** (Q-B7, chủ dự án 2026-12-20), chốt chính thức sau ĐO-OOM (#114).
- WebGPU Core, không feature, **không compute shader** (ADR 0015 QĐ-10). Không thêm phụ thuộc; PRNG trong test tự viết,
  seed cố định. Không đổi `Cargo.toml`, `Cargo.lock`, `deny.toml`, `rust-toolchain.toml`, `.github`, ADR trong PR mã;
  chữ ADR cần sửa theo quyết định đi PR tài liệu riêng (như `docs/adr-blur-decisions`).
- Test GPU mới là unit test của crate trong `src/offscreen/backdrop*_tests.rs` (cùng lý do WP-LAYER mục 0); không thêm
  dòng `GPU_TESTS`, không chạm `.github`.
- Không đổi shader có sẵn ngoài phần WP-BLUR đã định (`gpu/effect.wgsl`, thêm cờ đọc gốc, 3.6). Shader mới
  `gpu/compose.wgsl` (ghép) chỉ từ `bk5`; hàm mặt nạ SDF dùng chung với `gpu/layer.wgsl` của `L-b5`.

## 1. Mâu thuẫn và chỗ nguồn không nói (nêu, không chặn)

| # | Nguồn | Vấn đề | Cách xử lý trong kế hoạch |
|---|---|---|---|
| C-K1 | ADR 0019 QĐ-5 (`0019:187`): "Đọc gốc không phải `R`: kế hoạch pass chép vùng thu sang target tạm trước khi lấy mẫu (`PassWork::Copy` … vì không pass nào vừa đọc vừa ghi cùng target)"; QĐ-3 (`0019:140`): gốc không phải `R` dùng bản chép vùng thu làm `B̂` | Lý do của chép là K3 (`gpu/plan.rs:616-625`): pass ghi gốc không được đọc gốc. Thiết kế 3.4 **cắt** pass của gốc tại mỗi backdrop, nên pass `Down` (hoặc `H` khi `d = 1`) đọc gốc khi không pass nào đang ghi nó: K3 không vi phạm, ở mọi loại gốc. Chép vùng thu độ phân giải đầy đủ tốn `4·\|A\|` byte (S-BD4 1080p: 3.599.360 B mỗi bảng, A.1) mà không cần | Q-K7: mọi gốc đọc trực tiếp ở pass đầu của chuỗi mờ; `B̂` luôn là bản chép **hộp hình** (như nhánh gốc `R` của ADR). Chữ QĐ-5/QĐ-3 làm rõ ở PR tài liệu riêng (NK-9) |
| C-K2 | `ENGINE-FX-PLAN.md:151`: "chép vùng thu (bounds + 3σ, kẹp vào khung) từ `R` → downsample → blur → `Composite`" | Như C-K1 cho gốc `R`; `3σ` khác `reach` của WP-BLUR (`8·⌈σ_px/2⌉ + 11`, WP-BLUR 3.3) | Theo 3.3, 3.4 |
| C-K3 | `ENGINE-FX-PLAN.md:151`, ADR 0019 mục 6 (`0019:676`): bộ nhớ "tạm ≤ 2 MiB (1080p, `d = 4`) ngoài `R`" cho 4 bảng 25 % màn hình, σ 24 px; ADR sửa 6 thêm `B̂` 1,98 MiB mỗi bảng | Mô hình (A.1): target mờ của 4 bảng 3.599.360 B (3,43 MiB; vượt 2 MiB từ khi dùng `Rgba16Float`, ADR 0019 mục 12); thêm `B̂` 4 × 2.073.600 B ⇒ tổng 11.893.760 B (11,34 MiB). Không dùng lại target giữa bảng (C-B8, K12) nên đỉnh cấp phát là tổng, không phải "thêm một bản" | Q-K10 (chủ dự án quyết 2026-12-21): tiêu chí bộ nhớ V1 = byte theo mô hình P-K (3.5), như Q-B11; không là trần mới cho mọi cảnh, `ResourceBudget` cứng giữ nguyên; số ADR ghi để so (7.1); nợ NK-2 |
| C-K4 | ADR 0019 mục 6 (`0019:676`): ms backdrop "soạn trước sửa 6: chưa gồm pass chép `B̂`" | Số ms đăng ký phải nói có gồm `B̂` không | N-K1 giữ ≤ 1,5 / ≤ 2,5 ms và **gồm** mọi pass (chép `B̂`, đoạn cắt của gốc); trượt thì báo, chủ dự án quyết (7.1) |
| C-K5 | ADR 0019 QĐ-5 (`0019:190`): `MAX_BACKDROPS` "đếm mọi backdrop chạy thật"; "Backdrop thứ 9 trở đi theo thứ tự vẽ dùng phương án lùi" | "Chạy thật" chỉ biết sau thang ngân sách, mà thang chạy theo thứ tự hậu tố (con trước cha, WP-LAYER 3.5), khác thứ tự vẽ. Xếp hạng sau ngân sách làm tập bị lùi phụ thuộc ngân sách và thứ tự pass | Q-K5: hạng theo thứ tự **tiền tố** của display list, đếm backdrop **đủ điều kiện** (không bị cull, gốc có target) **trước** thang ngân sách; 8 hạng đầu được thử, từ hạng 9 lùi. Backdrop hạng ≤ 8 lùi vì ngân sách không nhường chỗ cho hạng 9 (3.3) |
| C-K6 | ADR 0019 4.4: `BackdropFilter` có trường công khai `noise`, `highlight`; "viền sáng trong" **không** có công thức trong ADR | Công khai `BackdropFilter` trước khi vẽ được `noise`/`highlight` là hứa thứ chưa vẽ (ADR mục 9, `0019:855`); công thức `highlight` là thẩm mỹ, cần chủ dự án (M-V3) | Q-K1: `bk*` giữ mọi thứ `pub(crate)`; công khai một đợt ở WP-GLASS (`gl6`) khi `noise`, `highlight`, `glass` vẽ được |
| C-K7 | `ENGINE-FX-PLAN.md:150` WP-SCENE riêng ("`SceneTarget` … chép/blit sang swapchain … RTX + cửa sổ") | Phần máy trạng thái đã có: `R` là ô của `TargetPool` (`TargetKind::Scene`, `gpu/targets/book.rs:186`), quy tắc `wanted` có nhánh pass đọc cảnh (`gpu/retained/policy.rs:341-344`), `select` ép toàn khung và không đi D theo chuỗi khi có backdrop (`:438-466`). Còn thiếu: (a) đầu vào `scene_reads` luôn `false` (`gpu/retained.rs:251-253`); (b) cửa sổ không có `R`: `Gpu::draw` truyền `output = None` ⇒ luôn D (`gpu/draw.rs:527-531`); (c) offscreen chỉ thêm `COPY_DST` khi cờ retained bật (`offscreen.rs:729-734`) | Q-K9: (a), (c) làm ở `bk5` (offscreen, headless); (b) là WP-SCENE còn lại (cửa sổ), điều kiện của bước công khai (WP-GLASS `gl6`), không chặn `bk*`. **Cập nhật 2026-12-26:** (b) không còn đúng: PR #454 đưa `R` vào cửa sổ, sau cờ nội bộ `damage_rendering` (mặc định tắt). Phần còn thiếu khi cờ tắt: `changes/WP-BACKDROP-BASIC.md` 2.1, làm ở `bb2` |
| C-K8 | `gpu/plan.rs:676-684` K13: pass vẽ vào attachment nhiều mẫu phải `Clear`, `Discard`, resolve; ADR 0015 QĐ-10: attachment dùng `TRANSIENT_ATTACHMENT` khi có | Cắt pass của gốc 4 mẫu (`Msaa::X4`, hoặc `Auto` khi gốc có path) tại backdrop cần đoạn sau `Load` attachment của đoạn trước: trái K13 và trái `TRANSIENT` | Q-K8 (a): attachment của pass bị cắt không `TRANSIENT`, `Store` giữa các đoạn, `Load` ở đoạn sau; K13 thêm ngoại lệ "đoạn tiếp nối" (3.4). Dò ở `bk0` (D-5) |
| C-K9 | `gpu/plan.rs:56-62` `PassWork::Copy { src, rect }`; K8 (`:686-699`) dùng **cùng** `rect` cho nguồn và đích; bộ encode bỏ qua `src`/`rect`, chỉ chép cả `R` lên đích (`gpu/draw.rs:1206-1210`, `gpu/targets.rs:285-295`) | `B̂` là chép một hộp của gốc vào texture cỡ hộp (gốc toạ độ khác) | `PassWork::Copy` thêm `dst_origin`; K8 kiểm hai hộp; encode chép theo hộp (3.4, `bk4`) |
| C-K10 | `TargetDesc::viewport` (`gpu/targets/book.rs:109-116`): `ATTACHMENT \| SAMPLED`, không `COPY_SRC`; target lớp dùng cùng mô tả (`:189-193`) | Chép `B̂` từ gốc là lớp/viewport cần `COPY_SRC` trên nguồn (K8) | D-4: thêm `COPY_SRC` vào `TargetDesc::viewport` (một mô tả, giữ dùng lại ô giữa viewport và lớp, I-L6b). A/B 82 ca và cảnh lớp ở `bk0` phải cùng byte |
| C-K11 | `profile.rs:250-252`: `passes` chỉ đếm render pass; `gpu/frame_timer.rs:22` `MAX_TIMED_PASSES = 16` | Mỗi backdrop thêm 2–3 pass mờ và một đoạn cắt của gốc; S-BD4 có 17 render pass (5 đoạn gốc + 12 pass mờ, 3.5) > 16 ⇒ `gpu_passes_untimed > 0`, bộ đo từ chối (WP-BLUR 7.3) | Q-K11: nâng `MAX_TIMED_PASSES` lên 32 ở `bk14` trước khi đo (nợ N-9 của WP-BLUR); chép không là render pass, đếm ở bộ đếm `pub(crate)` `backdrop_copies` |
| C-K12 | ADR 0019 QĐ-7 (`0019:227`): ngoài vùng thu thì "kẹp cạnh (kéo màu)"; `ENGINE-FX-PLAN.md:151`: "cạnh phần tử không kéo màu ngoài khung (ca bảng sát mép)"; WP-BLUR Q-B9: blur **nội dung** coi ngoài `T` là trong suốt | Ba câu nói về ba biên khác nhau; ADR không định nghĩa biên đọc của gốc lớp/viewport | Q-K4: hàm đọc gốc `G`-kẹp (3.3): ngoài vùng có thể có nội dung của gốc thì kẹp cạnh; trong vùng đó mà ngoài target của gốc thì 0. Đọc câu của kế hoạch FX là "không lấy màu rác/đen từ ngoài khung" (kẹp thoả) |
| C-K13 | ADR 0019 4.4 (`0019:572`): RGB không hữu hạn của `fallback` "kẹp như mọi `Color` … giá trị kẹp do WP-BACKDROP chốt"; QĐ-9 bảng 1 sửa 11 (`0019:262`): màu `tint`/`fallback` "WP-BACKDROP quyết"; WP-BLUR mục 9 đề xuất qua cùng phép kiểm màu của `with_effects` | NaN trong màu làm `==` của lớp sai với chính bản sao (C-B22 của WP-BLUR) | Q-K2 (a): `with_effect_entries` (cửa duy nhất vào danh sách, 3.1) trả `InvalidEffect` khi `tint` có kênh không hữu hạn hoặc RGB của `fallback` không hữu hạn; alpha `fallback` (kể cả NaN) ép 1 và lưu đã ép |
| C-K14 | ADR 0019 4.4: `saturation`, `brightness` "1 = không đổi", không trần; QĐ-9 bảng 1: số ngoài miền thì kẹp | Không có miền ⇒ không kẹp được; `+∞` cho NaN trong shader | Q-K3: NaN ⇒ 1; âm ⇒ 0; trần `MAX_BACKDROP_GAIN = 4` (đề xuất) |
| C-K15 | WP-BLUR Q-B10: lưới hạ mẫu neo theo **lớp** (nội dung đi cùng lớp) | Đầu vào của backdrop là **nền**, nằm trong toạ độ khung; neo theo lớp thì bảng di chuyển 1 px trên nền đứng yên đổi pha hạ mẫu ⇒ nền mờ "rung" | Q-K6: lưới vùng thu neo theo toạ độ khung (`8ℤ²`), 3.3 |
| C-K16 | ADR 0019 X12 (c) (`0019:720`): `ColorMatrix::grayscale(1)` trong lớp có `Backdrop` | `ColorMatrix` thuộc WP-GLASS (Q-B14) | X12 (a), (b), (d) ở `bk7`; (c) ở WP-GLASS (`gl3`) |
| C-K17 | `ENGINE-FX-PLAN.md:151` "mới `gpu/composite.wgsl`"; WP-BLUR 3.5 ghép bằng blit, không có pass `Composite` | Ghép của backdrop là một lệnh vẽ (tắt blend) trong đoạn tiếp theo của pass gốc, không phải pass riêng | Tệp `gpu/compose.wgsl`; không có `PassWork::Composite` (3.4) |
| C-K18 | `Lifetimes::peak_bytes` (`gpu/plan.rs:303-306`): đỉnh = max theo pass của tổng target **đang sống** | Target của bảng 1 chết trước khi target của bảng 2 sinh, nhưng không dùng chung ô (K12, C-B8 của WP-BLUR) nên texture vẫn cấp riêng, pin cả khung: byte thật = tổng | Tiêu chí bộ nhớ và `U_k` dùng **tổng byte cấp trong khung** (như bước 0 của `kiểm`, WP-LAYER 3.8); `transient_peak_bytes` chỉ báo (7.1) |
| C-K19 | `offscreen.rs:729-734`: `COPY_DST` của đích chỉ khi cờ retained bật | Khung có backdrop muốn `R` dù cờ tắt (ADR 0017 `:515`), nhưng chép `R` sang đích cần `COPY_DST` (K8) | `bk5`: đích offscreen có `COPY_DST` khi cờ bật **hoặc** list có backdrop |
| C-K20 | ADR 0017 QĐ-9.2 (`gpu/retained/policy.rs:454-461`): khung đổi cỡ đi D (không cấp `R` mới khi đang đổi cỡ) | Khung đổi cỡ có backdrop ⇒ mọi bảng kính lùi về màu đặc trong lúc kéo cửa sổ (nhấp nháy) | Q-K13 (chủ dự án quyết 2026-12-21): khung đổi cỡ có `scene_reads` thử cấp `R` cỡ mới, thiếu ngân sách lùi đúng F1, không chờ GPU (3.9). Nhìn thấy ở cửa sổ khi có `R` (WP-SCENE); offscreen mỗi `render` một cỡ, không gặp |
| C-K21 | ADR 0019 QĐ-6 nói `saturate` theo `feColorMatrix` nhưng không nêu hệ số độ chói | Bão hoà của backdrop cần hệ số ngay ở WP này | Hệ số Rec. 709 tuyến tính `(0,2126, 0,7152, 0,0722)`, một hằng dùng chung với `ColorMatrix::saturate` của WP-GLASS (3.6) |
| C-K22 | ADR 0019 mục 6: Backdrop ms đo trên "4 bảng × 25 % màn hình" không nói vị trí | Byte và lề phụ thuộc vị trí (bảng sát mép đích có vùng thu ra ngoài đích) | Cảnh S-BD4 cố định ở 7.2: bốn ô góc phần tư |
| C-K23 | WP-LAYER `L-b4`..`L-b13`, WP-BLUR `bl0`..`bl14`: kế hoạch, chưa có mã | Mọi tên trích (`kiểm`, `DENY_LAYER_TARGETS`, `EffectParams`, `effect.wgsl`, `layer_budget_fallbacks`, H-B, `EPS_Q` …) có thể đổi khi cài | R-K1; mỗi `bk*` bắt đầu bằng đối chiếu tên với mã đã merge (5.1) |
| C-K24 | ADR 0019 QĐ-3 (`0019:140`): pass ghép **tắt blend**, đọc `B` từ `B̂` đúng texel; gốc 4 mẫu (Q-K8) | `B̂` chép từ `T_P` đã resolve (chép hộp con texture nhiều mẫu không có trong WebGPU, theo hiểu biết, chưa kiểm), lệnh ghép ghi **cùng** `out` lên mọi mẫu: thông tin theo mẫu của nền trong `Ŝ` mất, primitive vẽ **sau** backdrop có biên khử răng cưa bị trộn với giá trị đã resolve (ví dụ tính tay ở 3.4: 0,75 thay 1) | Q-K15: hợp đồng "backdrop đọc nền đã resolve, ghi mẫu đồng nhất" (3.4 MSAA), I-K17, test `backdrop_msaa_identity_between_aa_edges` |
| C-K25 | ADR 0019 X21 (c) (`0019:729`): `Backdrop` σ 0 + `Refraction`; 3.4 (bản đầu) khi `σ_px < 0,25` chỉ đọc `B̂` cỡ `Ŝ` | `N_Δ` lấy mẫu tại `p + Δ_c` ngoài `Ŝ`; nới `A` mà không cấp target chứa `A` không đọc được gì ngoài `Ŝ` | Đường thu mở rộng 3d (3.4): pass `Cap` `read_P` → `X` cỡ `A`, `m_Δ` có `+1` vết song tuyến (3.3), byte 3.5, thang 3.8; test và đột biến ở WP-GLASS B.2, B.3 |
| C-K26 | WP-BLUR 3.1: `Effect` công khai **một đợt** ở `bl9` (`#[non_exhaustive]`, hai biến thể); Q-K1: không API công khai mới trước `gl6`; bản fix5 của kế hoạch này ghi `bk2` thêm `Effect::Backdrop` "`pub(crate)`" | Rust không có visibility riêng cho biến thể của enum công khai: `Effect::Backdrop` thêm sau `bl9` là công khai ngay (review Codex r6, CHẶN); `ColorMatrix`, `Noise` (WP-GLASS `gl2`), `Refraction` (WP-REFRACT `rf2`) cùng vấn đề | Danh sách lưu `EffectEntry` `pub(crate)` (biến thể riêng cho hiệu ứng chưa công khai), `Effect` không đổi tới bước công khai; chuyển vào `Effect` ở `gl6`/`rf6` là cộng thêm vì `Effect` đã `#[non_exhaustive]` (3.1, bảng sinh `table:api`, luật `check_api_rules`) |

## 2. Hiện trạng thật của mã (`2518887`)

### 2.1 Bảng hiện trạng (suy ra từ mã)

| Hạng mục | Có gì | Thiếu gì cho WP-BACKDROP |
|---|---|---|
| Tham số hiệu ứng | `graphics/effect.rs`: `BoxShadow`, `MAX_EFFECT_SIGMA_DP = 64`, `SIGMA_IDENTITY_PX = 0,25` (`:26`) | `Effect` (WP-BLUR `bl3`, không đổi), `EffectEntry` với `EffectEntry::Backdrop` (thành `Effect::Backdrop` ở `gl6`, C-K26), `BackdropFilter`, `MAX_BACKDROPS`, `MAX_BACKDROP_GAIN`, `EffectKind::Backdrop` dùng thật |
| Display list | `Primitive::Layer`, `LayerPrimitive`, `layer_depth`, `layer_count` cập nhật trong `push` (`display_list.rs:748-771`, `:829-831`, `:951-952`, `:1035-1038`) | `backdrop_count` cùng cơ chế (3.1), đọc **trước** khi dựng để báo `scene_reads` |
| Kế hoạch khung | `PassWork { Draw(LayerIndex), Copy { src, rect } }` (`gpu/plan.rs:56-62`); `PassGroup { Scene, Viewport, Layer }`, `COUNT = 3` (`:70-90`); K1–K13 (`:233-270`); `Lifetimes` (`:288-307`) | Cắt `Draw` theo đoạn batch, `Copy` có `dst_origin`, ngoại lệ K13 cho đoạn tiếp nối, nhóm `Backdrop` (3.4) |
| Pool | `TargetKind { Viewport, Scene, MsaaAttachment, Layer }` (`gpu/targets/book.rs:184-194`); `TargetDesc::viewport` không `COPY_SRC` (`:109-116`), `TargetDesc::scene` có (`:119-128`) | `COPY_SRC` cho mô tả viewport/lớp (D-4); target `EffectTransient` (WP-BLUR `bl4`); mô tả `B̂` (`COPY_DST \| SAMPLED`) |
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
| `size_of::<EffectEntry>()`, `size_of::<LayerPrimitive>()` khi danh sách có `Backdrop` (C-K26) | `bk0`, `bk2` | `BackdropFilter` 56 B (mô hình, khoá `backdrop_filter_bytes`: 5 `f32` 20 B + `tint` 16 B + `Option<Color>` 20 B; căn 4) |
| `ε_q` kênh alpha | đọc từ `L-b0` | Như WP-BLUR 2.3 |
| Sai số giải mã sRGB `δ` và `ε_q` kênh màu khi ghi không trộn của adapter phần mềm | Đã đo: llvmpipe 2026-12-24, WARP 2026-12-25 (#384, 11.3) | Mỗi adapter một cặp: llvmpipe `δ = 0,35`, `ε_q = 0,16`; WARP `δ = 0,001`, `ε_q = 0,35` (6.1) |
| `encode_ns`, `render` của S-BD-thẳng (7.2) | `bk0` | Baseline và biến thiên |
| ms GPU của S-BD4, S-GL1, S-BDFS | `bk14` | chưa đo: cần RTX (#116) |
| OOM thật có backdrop (ĐO-OOM, X18) | `bk11`, `bk14` | chưa đo: cần RTX (#114) |

## 3. Thiết kế

### 3.1 API (chỉ mục ADR 0019 đã duyệt; `pub(crate)` tới bước công khai, Q-K1)

**Phác thảo chữ ký, không biên dịch nguyên văn** (thân hàm lược thành `;`):

Visibility ghi theo **mốc `bk2`..`gl5`** (trước công khai); cột "mốc" ở cuối dòng là bước đổi thành `pub` (bảng
`table:api` dưới). Hàm thành viên của kiểu `pub(crate)` viết `pub` như ADR: chúng không ra ngoài crate được khi kiểu còn
`pub(crate)`, và không phải sửa ở `gl6`.

```rust
// graphics/effect.rs. `Effect` của WP-BLUR (công khai từ `bl9`, `#[non_exhaustive]`) KHÔNG đổi ở WP này:
//   pub enum Effect { Blur(Blur), DropShadow(DropShadow) }
pub(crate) enum EffectEntry {                         // phần tử của danh sách hiệu ứng lưu trong lớp (bk2)
    Effect(Effect),                                   // mọi biến thể đã công khai
    Backdrop(BackdropFilter),                         // bk2; gl6: chuyển thành `Effect::Backdrop`
    // gl2 (WP-GLASS): ColorMatrix(ColorMatrix), Noise(Noise); rf2 (WP-REFRACT): Refraction(Refraction)
}
impl From<Effect> for EffectEntry;                    // EffectEntry::Effect
impl From<BackdropFilter> for EffectEntry;            // bk2: EffectEntry::Backdrop; gl6: EffectEntry::Effect(Effect::Backdrop(..))
impl EffectEntry { pub(crate) fn kind(&self) -> EffectKind; }   // thẻ của `check_chain` (WP-BLUR bl3)
pub(crate) const MAX_BACKDROPS: usize = 8;           // gl6. Mỗi khung, mọi gốc; Q9 (D-9), số chốt sau M-V3
pub(crate) const MAX_BACKDROP_GAIN: f32 = 4.0;       // không công khai. Trần saturation/brightness, tạm, chốt sau M-V3 (Q-K3)
#[derive(Debug, Clone, Copy, PartialEq)] #[non_exhaustive]
pub(crate) struct BackdropFilter {                    // gl6
    pub sigma: f32, pub saturation: f32, pub brightness: f32, pub tint: Color,
    pub noise: f32, pub highlight: f32, pub fallback: Option<Color>,
}
impl BackdropFilter {
    pub fn new(sigma: f32) -> Self;     // saturation 1, brightness 1, tint trong suốt, noise 0, highlight 0, fallback None
    pub fn css(radius: f32) -> Self;    // backdrop-filter: blur(r): σ = r
    #[must_use] pub fn with_saturation(self, s: f32) -> Self;
    #[must_use] pub fn with_brightness(self, b: f32) -> Self;
    #[must_use] pub fn with_tint(self, tint: Color) -> Self;      // chỉ đổi tint
    #[must_use] pub fn with_fallback(self, color: Color) -> Self; // Some(color), alpha ép 1
    pub fn effective_fallback(&self) -> Color;                    // None ⇒ tint alpha 1; Some(c) ⇒ c alpha 1
}
// display_list/layer.rs
impl LayerPrimitive {
    pub(crate) fn with_effect_entries(self, entries: impl IntoIterator<Item = EffectEntry>) -> Result<Self, Error>;
    pub(crate) fn effect_entries(&self) -> &[EffectEntry];  // danh sách đầy đủ, theo thứ tự: bộ vẽ, biên, damage, `==`
    // Công khai từ bl9, giữ nguyên chữ ký:
    //   with_effects(effects) = with_effect_entries(effects.into_iter().map(EffectEntry::Effect))
    //   effects() -> &[Effect]: các phần tử `EffectEntry::Effect(..)` của danh sách, theo thứ tự
}
// profile.rs: FrameStats (đã #[non_exhaustive]) { pub(crate) backdrops: u32 }   // gl6: pub (ADR 4.5), cộng thêm
```

- `noise`, `highlight` là trường của ADR; ở WP này chúng được **lưu và kẹp** (`[0, 1]`, NaN ⇒ 0) nhưng **không vẽ**
  (shader bỏ qua). Vì vậy không gì ở đây được công khai trước WP-GLASS `gl6` (Q-K1, C-K6), trừ bản cơ bản theo Q-K1 đổi 2026-12-26
  (`changes/WP-BACKDROP-BASIC.md`; `noise`, `highlight` vẫn `pub(crate)`). `with_noise`, `with_highlight`,
  `glass` thuộc WP-GLASS.
- **Kẹp (X1, ADR 4.4, Q-K3):** σ như `Blur` (NaN, âm ⇒ 0; `> 64` hoặc `+∞` ⇒ 64 dp). `saturation`, `brightness`: NaN
  ⇒ 1; `< 0` ⇒ 0; `> MAX_BACKDROP_GAIN` (gồm `+∞`) ⇒ 4 (trần **tạm**, chốt sau M-V3; Q-K3, chủ dự án 2026-12-21). `noise`, `highlight`: NaN ⇒ 0, kẹp `[0, 1]`. Hàm dựng kẹp;
  `with_effect_entries` (cửa duy nhất vào danh sách; `with_effects` đi qua nó) kẹp **lại** và lưu bản đã kẹp (C-B11 của
  WP-BLUR), `effect_entries()` trả bản đã kẹp.
- **Màu (Q-K2 (a), chủ dự án quyết 2026-12-21; C-K13):** `with_effect_entries` trả `Error::InvalidEffect` khi `tint` có kênh `r`, `g`, `b`, `a`
  không hữu hạn, hoặc `fallback = Some(c)` có `c.r`, `c.g`, `c.b` không hữu hạn. Alpha của `fallback` (mọi giá trị, kể cả
  NaN) **ép về 1** ở `with_fallback` và lại ở `with_effect_entries` (lưu `Some(c')`, `c'.a = 1`), nên `fallback` gán thẳng
  alpha 0,3 hay NaN vẫn cho cùng `effect_entries()` và cùng ảnh lùi (X4). Kênh hữu hạn ngoài `[0, 1]` giữ nguyên bit (như `BoxShadow`,
  `DropShadow`); lúc vẽ màu premultiplied tuyến tính kẹp `[0, 1]` từng kênh trước khi dùng (`tint.a` kẹp `[0, 1]`, RGB kẹp
  `[0, tint.a]` sau khi nhân), để `N` là premultiplied hợp lệ.
- **`effective_fallback()`** đúng ADR 4.4 (`None` ⇒ `tint` alpha 1, tính lúc đọc; `Some(c)` ⇒ `c` alpha 1). Ba đột biến
  của X1 (ADR `0019:709`) là test của `bk2`.
- **Luật danh sách** (`check_chain` của WP-BLUR `bl3`; thẻ `EffectKind::Backdrop` thành thật): hơn một `Backdrop` ⇒ lỗi;
  `Backdrop` trên lớp không hình ⇒ lỗi (X2). `Backdrop` không tính vào trần `MAX_EFFECTS_PER_LAYER` (`0019:478`). Vị trí
  của `Backdrop` trong danh sách không đổi ảnh (thứ tự dựng ảnh cố định, QĐ-3), nhưng có trong `==` (danh sách lưu nguyên thứ
  tự); không chuẩn hoá vị trí.
- **`DisplayList::backdrop_count`** (`pub(crate)`): số lớp có `Backdrop`, đệ quy qua mọi lệnh lồng, cập nhật trong `push`
  và `limit_depth` cùng chỗ với `layer_count` (`display_list.rs:951-952`, `:1035-1038`), bão hoà `u32::MAX`, không tham gia
  `==`. Dùng **trước** khi dựng để báo `scene_reads` (3.9). Đột biến PK-14.

**Biểu diễn nội bộ và mốc công khai (review Codex r6, CHẶN; C-K26).** `Effect` công khai từ `bl9` của WP-BLUR, và Rust
không cho biến thể của một enum công khai visibility riêng: thêm `Effect::Backdrop` ở `bk2` là công khai nó ngay, trái
Q-K1 ("Công khai một đợt ở gl6, sau gl5 và WP-SCENE cửa sổ"; trước đó không API công khai mới). Thiết kế:

- **Danh sách lưu `EffectEntry`** (`pub(crate)`): `Effect(Effect)` cho mọi biến thể đã công khai, cộng một biến thể
  riêng cho mỗi hiệu ứng chưa công khai (`Backdrop` từ `bk2`; `ColorMatrix`, `Noise` từ WP-GLASS `gl2`; `Refraction` từ
  WP-REFRACT `rf2`). Một hàm kiểm và chuẩn hoá duy nhất (`with_effect_entries`: `check_chain` theo `kind()`, kẹp, kiểm
  màu, ép alpha `fallback`), một kiểu lưu. Mọi đường nội bộ (bộ vẽ, `effect_chain_bounds`, damage, `==`,
  `backdrop_count`, M-V3 `gl7`) đọc `effect_entries()`; test của `bk*` dựng lớp bằng `with_effect_entries` qua
  `From`/`.into()` (vd. `BackdropFilter::new(8.0).into()`), không gọi tên biến thể, nên `gl6` đổi thân `From` mà không
  sửa test.
- **API công khai của WP-BLUR giữ nguyên:** `with_effects` bọc mỗi phần tử thành `EffectEntry::Effect`; `effects()` trả
  các phần tử `Effect(..)` theo thứ tự. Lớp dựng từ ngoài crate (chỉ có `with_effects`) nên luôn có `effects()` bằng cả
  danh sách. Lưu: một con trỏ `Option<Arc<EffectList>>` (`EffectList { entries, public }`, `public` là phần `Effect(..)`
  dựng sẵn để `effects()` trả `&[Effect]`), không thêm trường cho `LayerPrimitive`. **Bộ nhớ** (review Codex r7: chỉ đo
  cỡ enum không phản ánh RAM vì `public` là bản sao): mỗi lớp có hiệu ứng cấp đầu `Arc` + `EffectList` + `entries` ×
  `size_of::<EffectEntry>()` + `public` × `size_of::<Effect>()`, cấp đúng độ dài (`Box<[_]>` hoặc `capacity() == len()`).
  Bảng dưới là **cận trên ước** của mô hình (khoá `effect_ram_rows`, hàm `effect_ram_rows`; x86_64: enum = payload lớn
  nhất + 4 B thẻ, không tính tối ưu niche; `Vec` 24 B; đầu `Arc` 16 B; `entries` tối đa `MAX_EFFECTS_PER_LAYER` cộng
  `Backdrop`, `Refraction`). **Tiêu chí (đăng ký trước, không nới ngầm):** ở mỗi mốc, số đo trên home1 của
  `size_of::<Effect>()`, `size_of::<EffectEntry>()`, `size_of::<EffectList>()` và byte cấp phát mỗi lớp (tính từ
  `size_of` và `capacity()`) không vượt cận trên của mốc; `size_of::<LayerPrimitive>()` không tăng so với mốc trước
  (đo lần đầu ở `bl0` của WP-BLUR). Vượt ⇒ báo PM và chủ dự án trong PR, không sửa bảng cho vừa. Đo (báo trong mô tả PR):
  `bk0` D-2 và WP-GLASS `gl0` (thăm dò bản tạm), `bk2`, `gl2`, `gl6`, `rf2`, `rf6`. Bản sao `public` là giá của việc giữ
  chữ ký `effects() -> &[Effect]` tới `rf6` (gộp lại); lớn nhất ở `gl6`, `rf2`.

<!-- model:table effect_ram -->
| Mốc | `size_of::<Effect>()` (B) | `size_of::<EffectEntry>()` (B) | phần tử tối đa (`entries`, `public`) | byte cấp phát mỗi lớp | trong đó bản sao `public` |
|---|---|---|---|---|---|
| `bk2` | 32 | 60 | 5, 4 | 492 | 128 |
| `gl2` | 32 | 84 | 5, 4 | 612 | 128 |
| `gl6` | 84 | 88 | 5, 5 | 924 | 420 |
| `rf2` | 84 | 88 | 6, 5 | 1.012 | 420 |
| `rf6` | 84 | — (gộp về `Effect`) | 6 (một danh sách) | 544 | 0 |
<!-- /model:table -->

- **Bước công khai** chuyển biến thể riêng vào `Effect`: `gl6` (`Backdrop`, `ColorMatrix`, `Noise`), `rf6` (`Refraction`);
  xoá biến thể riêng tương ứng, đổi `From` thành `EffectEntry::Effect(Effect::X(..))`, đổi kiểu/hằng/trường sang `pub`.
  `Effect` đã `#[non_exhaustive]` từ `bl9` (WP-BLUR 3.1), nên thêm biến thể là **cộng thêm**, không phá mã ngoài crate
  (mọi `match` ngoài crate đã có nhánh `_`); không có câu hỏi phá API cho chủ dự án. Sau `rf6` `EffectEntry` chỉ còn
  `Effect(..)`: `rf6` gộp lại thành danh sách `Effect` (dọn dẹp, không đổi API).
- **Phương án bỏ:** (b) biến thể `#[doc(hidden)]` trong `Effect`: vẫn là API công khai (dựng và `match` được từ ngoài
  crate), trái Q-K1; (c) `cfg` riêng cho biến thể: mã `bk*` không được biên dịch, test ở cấu hình mặc định của CI; (d)
  hoãn công khai `Effect` của WP-BLUR tới `gl6`: đổi kế hoạch WP khác và quyết định đã có, ngoài phạm vi.
- **Mục `pub(crate)` chưa dùng ngoài test** ở bước của nó mang `#[cfg_attr(not(test), allow(dead_code))]` theo tiền lệ
  `display_list/layer.rs:17`, `gpu/blur_plan.rs:37`, kèm tên bước sẽ dùng.

Mốc theo bước (mô hình, khoá `api_milestones`, hàm `api_rows`; luật `check_api_rules`: biến thể chỉ vào `Effect` ở
bước công khai đã duyệt, có bước nội bộ trước đó, `gl6` sau `gl5` và `gl7`, không rút lại, không vừa công khai vừa nội
bộ; đột biến loại *API*, gồm "`Effect::Backdrop` công khai sớm ở `bk2`"):

<!-- model:table api -->
| Bước (một thứ tự merge được phép) | biến thể của `Effect` (công khai khi `Effect` công khai, từ `bl9`) | biến thể riêng của `EffectEntry` (`pub(crate)`) | mục công khai mới | công khai theo |
|---|---|---|---|---|
| `bl9` | `Blur`, `DropShadow` | — | `Effect`, `Blur`, `DropShadow`, `with_effects`, `effects()`, `MAX_EFFECTS_PER_LAYER`, `FrameStats::effect_passes` | WP-BLUR 3.1 |
| `bk2` | `Blur`, `DropShadow` | `Backdrop` | — (không mục công khai mới) | — |
| `gl2` | `Blur`, `DropShadow` | `Backdrop`, `ColorMatrix`, `Noise` | — (không mục công khai mới) | — |
| `gl5` | `Blur`, `DropShadow` | `Backdrop`, `ColorMatrix`, `Noise` | — (không mục công khai mới) | — |
| `gl7` | `Blur`, `DropShadow` | `Backdrop`, `ColorMatrix`, `Noise` | — (không mục công khai mới) | — |
| `gl6` | `Blur`, `DropShadow`, `Backdrop`, `ColorMatrix`, `Noise` | — | `Effect::Backdrop`; `Effect::ColorMatrix`; `Effect::Noise`; `BackdropFilter` (gồm `glass`, `with_noise`, `with_highlight`), `MAX_BACKDROPS`, `FrameStats::backdrops`; kiểu `ColorMatrix`, `Noise` | Q-K1, Q-G3 |
| `rf2` | `Blur`, `DropShadow`, `Backdrop`, `ColorMatrix`, `Noise` | `Refraction` | — (không mục công khai mới) | — |
| `rf6` | `Blur`, `DropShadow`, `Backdrop`, `ColorMatrix`, `Noise`, `Refraction` | — | `Effect::Refraction`; kiểu `Refraction` | WP-REFRACT `rf6` |
<!-- /model:table -->

Thứ tự hàng là **một** thứ tự merge được phép (luật `check_api_rules`: không bước nào đứng sau tổ tiên của nó trong đồ thị
5.1). `bk2`, `gl2` cũng merge được **trước** `bl9` (5.1: `bk2` cần `bl3`, không cần `bl9`); khi đó `Effect` còn
`pub(crate)` và cột hai chỉ là biến thể của enum, chưa ra ngoài crate.

**Test của mốc** (`effect_variants_not_public_before_gl6`, ở `bk10`, mở rộng ở WP-GLASS `gl5` và WP-REFRACT `rf2`;
review Codex r7): doctest `compile_fail` gắn
trên tài liệu của `EffectEntry` (rustdoc chạy doctest của cả mục `pub(crate)`; doctest là crate ngoài nên thấy đúng API
công khai). Mỗi ca `compile_fail` đi cặp với một doctest **biên dịch được** chỉ khác tên mục công khai tương ứng, để
`compile_fail` hỏng vì visibility chứ không vì lỗi gõ: `Effect::Backdrop(..)` / `Effect::Blur(..)`; dùng
`BackdropFilter` / `Blur` qua cùng đường công khai; `MAX_BACKDROPS` / `MAX_EFFECTS_PER_LAYER`;
`FrameStats::default().backdrops` / `.effect_passes`; `with_effect_entries` / `with_effects`. `gl5` thêm `ColorMatrix`,
`Noise`; `rf2` thêm `Refraction`. Ở `gl6` (`rf6`) các ca của bước đó đổi thành doctest biên dịch được (X2 ca công khai).
**Vì sao ở `bk10`, không ở `bk2`** (review Codex r7, CHẶN): ca đối chứng gọi API công khai của WP-BLUR (`Effect::Blur`,
`with_effects` từ crate ngoài), chỉ có từ `bl9`; `bk2` không cần `bl9` nên ở thứ tự merge "`bk2` trước `bl9`" ca đối
chứng không biên dịch. `bk10` là bước đầu của WP này đã cần `bl9` (cột "Cần"), nên chuyển test sang đó không thêm cạnh.
Phương án bỏ: thêm `bl9` vào "Cần" của `bk2`. Theo đồ thị 5.1, `bk3`..`bk9` nối tiếp `bk2`, nên cả chuỗi sẽ chờ `bl9`,
mà `bl9` cần `L-b8` (damage lớp, WP-LAYER), còn hôm nay `bk3`..`bk9` chỉ cần tới `L-b7`, `bl8`: mọi bước GPU của WP này
dời ra sau damage của WP-LAYER, đường găng dài thêm. Khoảng trống của phương án chọn: trước `bl9`, `Effect` còn
`pub(crate)` nên không biến thể nào ra ngoài crate (không có gì để kiểm); từ `bl9` tới `bk10`, I-K18 giữ bằng
`effect_entry_projection` (CPU, `bk2`), luật `check_api_rules` và review. Cùng lý do, `gl2` (cần `bk2`, không cần
`bl9`) không mang ca của `ColorMatrix`, `Noise`: thêm ở `gl5` (cần `bk13`, tổ tiên có `bk10` và `bl9`). Bảng
`table:flow` (5.1) giữ luật này cho mọi mục.
CPU `effect_entry_projection` (`bk2`): lớp `[Blur, Backdrop, DropShadow]` dựng bằng `with_effect_entries` có
`effects() == [Blur, DropShadow]` và `effect_entries()` đủ ba; hai lớp chỉ khác `Backdrop` thì `!=`; `with_effects` cho
`effect_entries()` toàn `Effect(..)` bằng `effects()`. Đột biến PK-36.

### 3.2 Phạm vi V1 và những gì KHÔNG làm

Làm: `Effect::Backdrop` với `sigma`, `saturation`, `brightness`, `tint`, `fallback`; chụp nền ở mọi loại gốc (`R`, lớp,
viewport); chuỗi mờ dùng lại pass `Down`/`H`/`V` của WP-BLUR; bản chụp `B̂`; pass ghép tắt blend theo công thức duy nhất;
backdrop chồng backdrop; `MAX_BACKDROPS`; `scene_reads` cho `R` (offscreen, headless); thang hạ H-K và phương án lùi
(`Backdrop`, cả lớp); damage; QĐ-15; `B_eff` nhận target backdrop (X18); bộ đếm; tham chiếu CPU, oracle khoảng, ngẫu nhiên,
kit đột biến, bộ đo.

KHÔNG làm ở WP này:
- `noise`, `highlight`, `BackdropFilter::glass`, `ColorMatrix`, `Noise`, X8, X16, X12 (c), công khai API: WP-GLASS.
- `Refraction`, X9, X17, X21 (b)–(d): WP-REFRACT (phần B của `changes/WP-GLASS.md`).
- `R` cho cửa sổ (chép/blit sang swapchain, capabilities `COPY_DST`, alpha mode): WP-SCENE còn lại (C-K7, Q-K9).
- Cache qua khung (`CacheHint::Retain`, `effects_cached`, X20): WP-FXCACHE (QĐ-4: tầng nền không bao giờ cache).
- Vẽ một phần khung có backdrop (WP-FX-BACKDROP-PARTIAL của ADR 0015 QĐ-9): khung có backdrop và `a > 0` luôn toàn khung.
- Dùng chung target giữa các bảng (#174, N-4 của WP-BLUR); `Rgba16Float` cho `Blur`/`DropShadow` của nội dung; compute shader.

### 3.3 Hằng, ký hiệu, hàm thuần (nguồn duy nhất: `gpu/backdrop_plan.rs`, thuần dữ liệu, `pub(crate)`)

Mọi số là pixel vật lý, toạ độ khung. Hàm của WP-BLUR 3.3 dùng lại nguyên văn: `σ_px = min(σ_dp × scale,
MAX_BLUR_SIGMA_PX)`, `d_σ`, `K = ⌈4σ'⌉`, trọng số, `reach(σ_px) = 8·⌈σ_px/2⌉ + 11` (tầm ở bậc thô nhất `d = 8`).

| Ký hiệu | Định nghĩa | Ghi chú |
|---|---|---|
| `P` | gốc backdrop của lớp `L` (QĐ-5): danh sách cấp cao nhất (`R`), lớp tổ tiên gần nhất có target, hoặc viewport gần nhất | gốc là cái gần nhất trong ba |
| `T_P` | hộp target của gốc, toạ độ khung: `R` ⇒ đích `D`; lớp ⇒ `T_L` của lớp đó (WP-LAYER 3.7); viewport ⇒ hộp target viewport | texel `(i, j)` là pixel `T_P.min + (i, j)` |
| `G_P` | **vùng có thể có nội dung** của gốc: `R` ⇒ `D`; lớp ⇒ `box(S_P) ∩ K_P ∩ D` (không hình: `K_P ∩ D`); viewport ⇒ hộp clip viewport `∩ K ∩ D` | `T_P ⊆ G_P` (WP-LAYER `V' ⊆ S ∩ K ∩ D`) |
| `Ŝ` | **hộp ghép**: `box(S) ∩ K ∩ D` của lớp `L` (`box` = hộp pixel làm tròn ra ngoài, như WP-LAYER) | vùng pass ghép tắt blend ghi; cỡ `B̂` |
| `r` | `[σ_px ≥ SIGMA_IDENTITY_PX] · reach(σ_px) + m_Δ`; `m_Δ = 0` khi không có `Refraction` hoặc `Δmax = 0` | WP-REFRACT đặt `m_Δ` (hai hàng dưới) **trong** hàm này (`0019:346`) |
| `m_c` | `⌈Δmax × scale⌉` khi `≤ PARAM_CLAMP_PX` (px; tích và `⌈⌉` trong `f64`, so `2^14` **trước** khi đổi kiểu, WP-GLASS B.2, review Codex r7); vượt ⇒ **khúc xạ lùi** (bước 2 của 3.8), không kẹp lề rồi chạy, vì shader dịch mẫu tới `Δmax × scale` px (review Codex r8): lề khúc xạ **chưa** gồm vết song tuyến; `0` khi không có `Refraction` hoặc `Δmax = 0` | tham số `m_c` của hàm `panel` của mô hình và cột `m_c` của bảng `table:cull` (3.7) mang đúng đại lượng này (review Codex r6: bản trước ghi cột `m_Δ` mà truyền `m_c`) |
| `m_Δ` | lề khúc xạ (px): `m_c + [σ_px < 0,25]` khi `m_c > 0`, ngược lại `0`; `0` ở WP này | `+1` khi σ 0 là vết lọc song tuyến của `N_Δ` trên `X` (WP-GLASS B.2); hàm `m_delta` của mô hình, cột `m_Δ` của `table:cull`; `m_Δ > 0` và `σ_px < 0,25` ⇒ đường thu mở rộng 3d (3.4) |
| `A` | **vùng thu**: `align8((Ŝ ⊕ r))`, `align8` nới ra lưới `8ℤ²` của **toạ độ khung** (Q-K6) | không kẹp vào `G_P` (hàm đọc kẹp, dưới) |
| `d(k)` | `min(8, d_σ · 2^k)`, `k = 0..3` | như WP-BLUR |
| `read_P(q)` | `q' = clamp(q, G_P)`; `q' ∈ T_P` ⇒ texel của gốc tại `q'`; ngược lại 0 (trong suốt) | **hàm đọc gốc duy nhất** (Q-K4, C-K12) |

**Vì sao `read_P` như vậy.** Ngoài `G_P`, nội dung của gốc không tồn tại trong khung (ngoài đích, ngoài clip của gốc, ngoài
hình của lớp gốc): giá trị thật không biết, kẹp cạnh cho "kéo màu" có tài liệu (ADR QĐ-7, `0019:227`) thay vì viền tối do
đọc 0. Trong `G_P` mà ngoài `T_P`: lớp gốc không có nội dung ở đó (`T_L` là biên nội dung, WP-LAYER 3.4), giá trị thật
là trong suốt, đọc 0 là **chính xác**. Gốc `R`: `T_P = G_P = D`, `read_P` là kẹp cạnh thuần. Đột biến PK-6, PK-7.

**Vì sao `A = Ŝ ⊕ r` đủ ở mọi bậc (chứng minh như WP-BLUR 3.4).** Pixel ghép `p ∈ Ŝ` chỉ phụ thuộc giá trị gốc tại các
điểm trong `p ⊕ ρ_d`, `ρ_d` là tầm của chuỗi `Down`/`H`/`V`/lấy mẫu song tuyến ở bậc `d` (WP-BLUR 3.3: `d·K + 3d/2 − 1`
cho `d > 1`, `K` cho `d = 1`), và `ρ_d ≤ r` ở mọi `d` (WP-BLUR A.1 (2)). Mọi texel trung gian ảnh hưởng `p` nằm trong `A`;
texel gần biên `A` có thể sai (đọc ngoài target trung gian trả 0, như WP-BLUR) nhưng không ảnh hưởng `Ŝ`. `A` không phụ
thuộc `k` (I-K6). Mọi lần đọc gốc của `Down` (hoặc `H` khi `d = 1`) đi qua `read_P`, nên phần `A` ngoài `G_P` mang giá trị
kẹp đúng.

**Lưới neo theo khung (Q-K6).** `A` và mọi mức `A/d` bám lưới `8ℤ²` của toạ độ khung, không theo lớp. Hệ quả: bảng di
chuyển nguyên pixel trên nền đứng yên ⇒ `N(p)` tại mỗi pixel khung không đổi (I-K5, test
`backdrop_static_background_panel_moves`); khác WP-BLUR (Q-B10), nơi nội dung đi cùng lớp. Đột biến PK-5 (neo theo hình).

**Hạng `MAX_BACKDROPS` (Q-K5).** `rank(L)` = thứ tự của `L` trong các lớp có `Backdrop` **đủ điều kiện** (`Ŝ ≠ ∅`,
không bị cull ở D-K, gốc có target hoặc `R` đã cấp lúc đầu khung, 3.9), theo duyệt **tiền tố** của display list (lớp được
đếm khi gặp, trước nội dung của nó). `rank ≤ MAX_BACKDROPS` ⇒ vào thang H-K; `rank > MAX_BACKDROPS` ⇒ lùi đặc, `effects_skipped += 1`,
`backdrop_rank_skipped += 1`. Hạng tính trước thang ngân sách và không đổi theo ngân sách.

### 3.4 Đường GPU: cắt pass của gốc, chuỗi pass P-K

**Vì sao phải cắt.** Backdrop đọc "những gì đã vẽ phía sau" (QĐ-5). Hôm nay mỗi nút có target là **một** pass `Draw`
(`gpu/draw.rs:1190-1204`, WP-LAYER 3.5), ghép lớp con là một lệnh vẽ trong pass của cha. Nền phía sau lớp `L` chỉ đầy đủ
khi các batch đứng trước `L` trong pass của gốc đã chạy, và pass đọc nền không được trùng pass ghi gốc (K3,
`gpu/plan.rs:616-625`). Vì vậy pass của gốc `P` được cắt thành **đoạn** tại mỗi lớp backdrop chạy thật.

**Kế hoạch cho một lớp backdrop `L` chạy thật trong gốc `P`** (thứ tự trong `FramePlan`; mọi pass hiệu ứng 1 mẫu,
`Load::Clear` trong suốt, nhóm `PassGroup::Backdrop` mới):

| # | Pass (đọc → ghi) | Loại | Khi nào |
|---|---|---|---|
| 0 | Pass nội dung của `L` và bộ lọc nội dung (WP-LAYER, WP-BLUR P-B) ⇒ ảnh `C'` | có sẵn | `L` có nội dung |
| 1 | Đoạn `j` của `P`: batch `[c_{j−1}, c_j)` → `T_P`; `Load::Clear` nếu `j = 0`, ngược lại `Load::Load`; `Store` | `Draw { layer, batches }` | luôn |
| 2 | Chép `B̂`: hộp `Ŝ` của `T_P` → target `B̂` cỡ `Ŝ` | `Copy { src, rect, dst_origin }` | luôn (backdrop chạy) |
| 3a | `σ_px ≥ 0,25`, `d = 1`: `H`: `read_P` → `X` (cỡ `A`); `V`: `X → Y` | `Effect` | |
| 3b | `σ_px ≥ 0,25`, `d > 1`: `Down`: `read_P` → `L1` (cỡ `A/d`); `H`: `L1 → L2`; `V`: `L2 → L1` | `Effect` | |
| 3c | `σ_px < 0,25`, `m_Δ = 0`: không pass; `N` đọc từ `B̂` | — | |
| 3d | `σ_px < 0,25`, `m_Δ > 0` (chỉ khi có `Refraction` với `Δmax > 0`, WP-REFRACT): `Cap`: `read_P` → `X` (cỡ `A`), là `fs_blur` của WP-BLUR với `K = 0` (một mẫu, trọng số 1) và cờ đọc gốc | `Effect` | `N_Δ` lấy mẫu tại `p + Δ` có thể ra ngoài `Ŝ`, mà `B̂` chỉ phủ `Ŝ` (C-K25) |
| 4 | Đoạn `j + 1` của `P`, batch đầu là **lệnh ghép** của `L` (pipeline `backdrop`, tắt blend, scissor `Ŝ` ∩ scissor hiện hành của `P`), đọc `B̂`, `N` (`Y`, `L1`, `X` hoặc `B̂`), `C'` | `Draw` | luôn |
| 5 | Cùng đoạn, ngay sau lệnh ghép: **dải tràn** của `C'` ngoài `Ŝ` (bóng, mép mờ: tối đa bốn hình chữ nhật `T_C' ∖ Ŝ`), vẽ bằng entry `fs_backdrop_solid` (blend src-over, cùng ô `BackdropParams`, cùng hàm `content_term` của 3.6), **không** bằng blit có sẵn | `Draw` | `L` có bộ lọc nội dung chạy (`E* ≠ ∅`): `C'` tràn ra ngoài hình |

- **Định dạng.** Target của `Down`, `H`, `V` (`X`, `Y` của 3a; `L1`, `L2` của 3b) là `Rgba16Float`, ở mọi σ và mọi bậc (ADR 0019
  mục 12). `B̂`, `X` của `Cap` (3d), target gốc và target nội dung giữ định dạng sRGB 8 bit của đích.
- **Đúng công thức.** Trong `Ŝ`: shader tính `out` của `0019:134` và **ghi thay** (tắt blend), đọc `B` từ `B̂` đúng texel
  (`textureLoad`), đúng cách thực hiện bắt buộc của `0019:140`. Ngoài `Ŝ`: `M = 0` nên `out = (o · C') over B`, blend
  src-over thường (`0019:140` (3)). Pixel của `Ŝ` ngoài góc bo có `M = 0`, công thức cho đúng giá trị đó. Khi
  `E* = ∅`, `C' = M · C` (QĐ-3 bước 2; WP-BLUR C-B15): shader ghép nhân `M` vào `C` (cờ), và không có dải tràn.
- **Một đường cho mọi nơi ghép `C'` của lớp backdrop** (review Codex r4). Dải tràn (pass 5) dùng `fs_backdrop_solid`:
  ngoài `Ŝ` thì `M = 0` (trong scissor của `P` và trong đích, ngoài `Ŝ` là ngoài hộp hình `box(S)`, nơi độ phủ bằng
  0), nên `S = o · (C' + (1 − a_C') · M · F) = o · C'` và blend src-over cho đúng `(o · C') over B`, không cần `B̂`,
  không cần ô uniform thêm. Vì `C'` của dải tràn đọc qua **cùng**
  `content_term` với lệnh ghép, đuôi bộ lọc mà WP-GLASS `gl3` thêm vào hàm này (`apply_tail`: `ColorMatrix`/`Noise` cuối
  danh sách, ADR `0019:126` "vẫn chỉ áp lên `C'`") áp cả trên dải tràn: chuỗi `Backdrop → Blur → ColorMatrix` đổi màu cả
  mép mờ ngoài hình. Blit có sẵn không gọi `content_term` nên bị cấm cho `C'` của lớp backdrop (đột biến PG-20 của
  WP-GLASS, test `backdrop_overflow_strip_applies_tail`). Lùi F1, F2, F3, F5 vẽ dải tràn cùng cách (3.8).
- **`B̂` đúng là `B`.** Giữa pass 2 và lệnh ghép ở pass 4 không pass nào ghi `T_P` (pass 3 ghi target riêng), nên `B̂` bằng
  nền gốc lúc ghép (`0019:140` (1)). Pass 2 chạy **trước** pass 3 hay sau đều đúng; kế hoạch đặt trước (giữ `B̂` và chuỗi mờ
  đọc cùng một trạng thái của `T_P` theo thứ tự pass dễ kiểm).
- **Backdrop chồng backdrop.** Hai lớp backdrop `L₁`, `L₂` trong cùng gốc, `L₁` trước: cắt tại `c₁ < c₂`; vùng thu của `L₂`
  đọc `T_P` sau đoạn chứa lệnh ghép của `L₁`, nên thấy `L₁` (QĐ-5). Lớp backdrop là **cuối** đoạn đầu tiên nó tham gia;
  `n` lớp backdrop chạy thật trong `P` ⇒ `n + 1` đoạn.
- **Lồng.** Lớp backdrop `L` nằm trong lớp `Q` có target: gốc là `Q`, pass của `Q` (pass nội dung của `Q`) bị cắt; chuỗi
  không đọc `R` (I-K14). Lớp `Q` vẫn ghép vào cha của nó như WP-LAYER/WP-BLUR (hoặc như lớp backdrop nếu `Q` cũng có
  `Backdrop`). Viewport: tương tự, cắt pass của viewport.
- **Gốc của lớp cha thấy lớp backdrop.** Lượt biên `content_bounds` (WP-LAYER 3.6) trả biên của lớp con có `Backdrop` gồm
  `Ŝ` của nó (QĐ-12: `paint = R_n ∪ hình`), nên `T_P ⊇ Ŝ` của mọi lớp backdrop trong `P` và chép `B̂` không ra ngoài `T_P`.
  Bổ sung một dòng vào lượt biên ở `bk3` (cùng chỗ WP-BLUR thêm lề lớp con), test `content_bounds_includes_backdrop_shape`.
- **MSAA (Q-K8 (a)).** Pass của `P` chạy 4 mẫu (`Msaa::X4`, hoặc `Auto` và `P` có path, WP-MSAA 3.9) mà bị cắt: attachment
  của nó dùng mô tả **không** `TRANSIENT`; đoạn `j` `Store` attachment và resolve vào `T_P`, đoạn `j + 1` `Load` attachment
  rồi resolve lại; đoạn cuối `Discard`. K13 thêm ngoại lệ: pass có cờ `continuation` được `Load`/`Store` attachment nhiều
  mẫu. Lệnh ghép dùng biến thể pipeline 4 mẫu, ghi cùng `out` cho mọi mẫu được phủ (quad phủ trọn pixel), nên resolve ra
  đúng `out`. Byte attachment không đổi (ADR 0015 QĐ-10 đã tính đủ byte kể cả khi `TRANSIENT`); băng thông thêm một lần ghi
  và một lần đọc attachment mỗi đoạn (chưa đo). Pass hiệu ứng luôn 1 mẫu. Dò ở `bk0` (D-5).
- **Hợp đồng MSAA cho primitive vẽ sau backdrop (C-K24; Q-K15 (a), chủ dự án quyết 2026-12-21 cho V1).** Ghi cùng `out` lên mọi mẫu làm mất
  thông tin theo mẫu của nền trong `Ŝ`. Ca của review, **tính lại tay, đúng** (A.6): một pixel trong `Ŝ`, nền 4 mẫu
  `[0, 0, 1, 1]` (resolve 0,5); backdrop đồng nhất (σ 0, `M = 1`, `o = 1`, `C' = 0`) đọc `B = 0,5` từ `B̂` đã resolve, ghi
  `[0,5; 0,5; 0,5; 0,5]`; primitive vẽ sau phủ mẫu 0, 1 bằng 1 ⇒ `[1; 1; 0,5; 0,5]`, resolve **0,75**; không có lớp
  backdrop ⇒ `[1; 1; 1; 1]`, resolve **1**. Hợp đồng chọn: **backdrop đọc nền đã resolve và ghi mẫu đồng nhất** trong cả
  `Ŝ` (gồm góc ngoài bo, nơi `M = 0` và `out = B` đã resolve). Lý do không ghi theo từng mẫu: (i) `B̂` theo mẫu tốn gấp 4
  (S-BD4 1080p 33.177.600 B thay 8.294.400 B, A.6) mà `B̂` đã là 70–90 % byte ở cảnh đó (R-K3); (ii) cần attachment `SAMPLED`
  (`texture_multisampled_2d`) và tô theo mẫu (`@builtin(sample_index)`, gấp 4 lần fragment trong `Ŝ`); (iii) chép hộp
  con của texture nhiều mẫu không có trong WebGPU (theo hiểu biết, chưa kiểm), nên `B̂` theo mẫu phải là một pass vẽ thêm;
  (iv) công thức `0019:134` định nghĩa theo pixel, và phần `N` (đã mờ) vốn không có thông tin theo mẫu. **Hệ quả nhìn
  thấy:** chỉ ở gốc 4 mẫu, chỉ trong `Ŝ`, chỉ ở pixel mà phần còn lại của `B` trong `out` còn thấy (`o < 1`, `M < 1`, hay
  tầng nền gần đồng nhất như σ 0) **và** có biên khử răng cưa vẽ trước backdrop **và** biên của primitive vẽ sau cắt qua
  cùng pixel: pixel đó lệch như trên target 1 mẫu (sai số trộn biên quen thuộc của khử răng cưa theo độ phủ, tới 0,25
  trong ca trên). I-K2 vì vậy chỉ từng byte ở gốc 1 mẫu (I-K17 cho gốc 4 mẫu). **Điều kiện của quyết định Q-K15:** (1)
  SDK và rustdoc ghi giới hạn mất độ phủ từng mẫu (ca A.6 lệch 0,25); (2) ca này có oracle riêng (tham chiếu CPU "resolve
  rồi vẽ 1 mẫu", I-K17), ngoài vùng ghép `Ŝ` ảnh vẫn bằng ảnh không lớp từng byte khi lớp không có nội dung tràn; lớp có
  bóng hay mép mờ tràn ngoài `Ŝ` (pass 5) thì dải tràn so oracle riêng của I-K17 (ảnh không lớp cộng phần tràn qua
  `content_term`), phần ngoài `Ŝ` và ngoài dải tràn vẫn từng byte (review Codex r5); (3) PR `bk8` đính kèm ảnh của ca này
  cho chủ dự án xem, và xem lại ở M-V3 (WP-GLASS `gl7`), **trước** khi công khai (`gl6`; thứ tự duy nhất `gl7` ⇒ `gl6`,
  WP-GLASS A.5); (4) nếu chủ dự án thấy viền không đạt thì dừng (không sang `gl6`), thử phương án (c) của Q-K15 (hai lần
  blend và lượng tử) ở việc riêng, so cùng oracle; **không** âm thầm nới golden hay dung sai; (5) không `B̂` × 4 theo mặc
  định (phương án (b) không làm).
- **Đoạn và `LayerIndex`.** `PassWork::Draw(LayerIndex)` thành `Draw { layer: LayerIndex, batches: Range<u32> }`; mọi
  đoạn của một nút dùng chung `BuiltLayer` (instance dựng một lần). Lớp không backdrop: một đoạn phủ mọi batch, giống
  hôm nay từng byte (I-K1).
- **`Copy`.** `PassWork::Copy { src, rect, dst_origin }`; K8 kiểm `rect ⊆ src`, `dst_origin + size(rect) ⊆ dst`, định dạng,
  1 mẫu, `COPY_SRC`/`COPY_DST`; chép phủ **trọn** đích thì đích có nội dung (K2), ngược lại không (giữ chữ hiện có). Encode
  bằng `copy_texture_to_texture` theo hộp; đường chép `R` → đích hiện có thành một ca (`rect` = cả `R`, `dst_origin` 0).
- **`validate`** (K1–K13) không đổi luật nào ngoài K8 (hai hộp) và K13 (đoạn tiếp nối). Ca test mới: đoạn `j + 1` đọc
  `Load` sau `Store` của đoạn `j` (K4); pass `Down` đọc `T_P` khi đoạn của `P` đã đóng (K3 không vi phạm); lệnh ghép đọc
  `B̂`, `N`, `C'` khác `T_P` (K3); ngoại lệ K13 chỉ cho pass có cờ.

**Pass và bộ đếm của một lớp backdrop chạy thật** (bậc `d` của backdrop): render pass thêm `1` (đoạn mới) `+ {2, 3, 0, 1}`
(3a/3b/3c/3d); chép thêm 1. `effect_passes += {2, 3, 0, 1}`; `passes += 1 + {2, 3, 0, 1}`; `backdrop_copies += 1`;
`backdrops += 1`. Lệnh ghép và dải tràn là batch trong đoạn, không là pass; dải tràn dùng lại ô uniform của lệnh ghép
(cùng `BackdropParams`), nên byte uniform của 3.5 không đổi. Ca 3d chỉ có từ WP-REFRACT; mọi số của WP này
(7.1) không có `Refraction`.

### 3.5 Bộ nhớ và mô hình byte P-K (nguồn duy nhất; tính, A.1)

Target của một lớp backdrop chạy thật ở bậc `d` (`|·|` là diện tích pixel; định dạng đích là 4 B/px, `Rgba16Float` là 8 B/px):

| Target | Loại | Định dạng | Cỡ | Sống từ → tới |
|---|---|---|---|---|
| `B̂` | `EffectTransient` (`COPY_DST \| SAMPLED`) | đích | `Ŝ` | pass 2 → lệnh ghép (pass 4) |
| `X`, `Y` (`d = 1`) | `EffectTransient` | `Rgba16Float` | `A` | pass 3a → lệnh ghép |
| `L1`, `L2` (`d > 1`) | `EffectTransient` | `Rgba16Float` | `A/d` | pass 3b → lệnh ghép |
| `X` (3d, WP-REFRACT) | `EffectTransient` | đích | `A` | pass 3d → lệnh ghép |

`bytes_bd(k) = 4·|Ŝ| + [σ_px ≥ 0,25] · 2·8·|A| / d(k)² + [σ_px < 0,25 ∧ m_Δ > 0] · 4·|A|`. Ca 3d chỉ có `k = 0` (không
mờ nên không hạ mẫu: hạ mẫu là làm mờ). Cộng với byte nội dung của lớp (WP-LAYER `T_L`, WP-BLUR P-B). Ví dụ 3d (tính,
A.5): S-GL1 scale 2 với σ 0, `Refraction` `thickness` 12 dp, `ior` 1,5, `bevel` 18 dp: `dispersion` 0 ⇒ `m_Δ = 17`, `A`
848 × 648, `B̂` 1.920.000 + `X` 2.198.016 = 4.118.016 B (so 1.920.000 B khi σ 0 không khúc xạ); `dispersion` 1 ⇒
`m_Δ = 26`, 4.214.784 B.
Byte uniform: `(số pass hiệu ứng + 1 ô ghép) × stride` (768 B ở `Limits::default()`, WP-BLUR 3.7), vào `kiểm` qua
`Demand::instance`.

**Tiêu chí bộ nhớ (Q-K10, chủ dự án quyết 2026-12-21 cho V1):** tổng byte target backdrop **cấp trong khung** bằng đúng
mô hình (bộ đếm `pub(crate)` `backdrop_bytes`, CI). `transient_peak_bytes` (đỉnh theo khoảng sống, C-K18) chỉ báo. Số của
7.1 (N-K2). Giới hạn của quyết định: đây **không** là trần mới cho mọi cảnh; `ResourceBudget` cứng giữ nguyên (thiếu thì
thang H-K hạ/lùi, không nới ngân sách); N-K1 (1,5 ms 1080p, 2,5 ms 1440p) giữ nguyên và chỉ nghiệm thu bằng số đo RTX;
giảm `B̂`/tái sử dụng target theo khoảng sống là nợ NK-2, không nới ngầm.

Ví dụ (tính, A.1): S-BD4 (bốn ô góc phần tư 960 × 540, σ 24 px ⇒ `d_σ = 4`, `r = 107`): mỗi bảng `A` 1.184 × 760,
`L1`/`L2` 296 × 190 (899.840 B cả hai), `B̂` 2.073.600 B; bốn bảng 11.893.760 B (11,34 MiB), toàn bộ là bộ nhớ backdrop
ngoài `R` (`R` tính riêng ở N-K5), trong đó riêng `B̂` 8.294.400 B.
Hạ `k = 1` (`d = 8`): 9.194.240 B: **`B̂` chiếm 70–90 % byte ở cảnh này và không giảm khi hạ**, nên thang hạ chỉ cứu được phần nhỏ
(R-K3).

### 3.6 Shader và dữ liệu mỗi pass

- **`Down`/`H` đọc gốc.** Dùng `fs_down`/`fs_blur` của WP-BLUR (`gpu/effect.wgsl`), thêm cờ `flags` bit 1 "đọc gốc":
  texel nguồn `q` đọc qua `read_P` (3.3) thay vì "ngoài biên ⇒ 0". `EffectParams` thêm hai trường `read_box: vec4<i32>`
  (`T_P`) và `clamp_box: vec4<i32>` (`G_P`; mọi hộp và gốc `vec2<i32>` của 3.6 nằm trong `D` nới `r`, và `r` bị chặn vì
  `σ_px ≤ MAX_BLUR_SIGMA_PX`, `m_c ≤ PARAM_CLAMP_PX` (3.3), nên vừa `i32`), nối sau bảng U-B của WP-BLUR 3.7 (raw 612, `SIZE` 624): hai trường căn 16
  nằm ở offset 624 và 640 ⇒ raw 656, `SIZE` 656; stride ở alignment 256 vẫn `roundUp(256, 656) = 768` B (mô hình,
  khoá `effect_params_backdrop`, A.2). Đổi `SIZE` thì chạy lại `uniform_slots_do_not_overlap` và
  `effect_uniform_size_matches_wgsl` của WP-BLUR (R-B10). Không mặt nạ ở chuỗi backdrop (cờ bit 0 tắt).
- **Định dạng (ADR 0019 mục 12):** `fs_down`, `fs_blur` thêm một bộ pipeline ghi `Rgba16Float`, tạo lười như bộ hiện có; shader
  không đổi. `fs_backdrop` đọc `N` bằng `textureLoad` nên không cần biến thể theo định dạng của target mờ.
- **`gpu/compose.wgsl`** (mới, `bk5` biến thể lùi, `bk6` biến thể chạy): entry `fs_backdrop` và `fs_backdrop_solid`,
  pipeline theo (entry, định dạng, số mẫu). Mỗi fragment tại tâm pixel `p` (toạ độ khung):
  1. `M` = mặt nạ SDF của hình (hàm dùng chung với `gpu/layer.wgsl`, `L-b5`).
  2. `B = textureLoad(B̂, p − Ŝ.min)`.
  3. `N₀` (premultiplied tuyến tính): `d = 1` ⇒ `textureLoad(Y, p − A.min)`; `d > 1` ⇒ song tuyến viết tay bốn
     `textureLoad` của `L1` tại `u = (p − A.min + 0,5)/d − 0,5` (texel ngoài mức ⇒ 0, như `Up` của WP-BLUR);
     `σ_px < 0,25`, `m_Δ = 0` ⇒ `N₀ = B`. (WP-REFRACT thay bước này bằng lấy mẫu tại `p + Δ_c`; ca 3d đọc `X` bằng
     song tuyến bốn `textureLoad` tại toạ độ texel `p − A.min + Δ_c` (số nguyên = tâm texel), WP-GLASS B.2.)
  4. Lọc màu (ADR QĐ-6 năm bước, một lần kẹp; C-K21): `a = N₀.a`; `a = 0` ⇒ `N₁ = 0`; ngược lại bỏ nhân alpha, nhân ma
     trận `W = brightness(b) · saturate(s)` (3 × 3 trên RGB, alpha giữ), kẹp `[0, 1]`, nhân alpha lại.
     `saturate(s)`: `W_s = (1 − s)·[ℓ ℓ ℓ]ᵀ-hàng + s·I` với `ℓ = (0,2126, 0,7152, 0,0722)`; `brightness(b) = b·I`.
  5. `N = t + (1 − t.a) · N₁`, `t` = `tint` premultiplied tuyến tính đã kẹp (3.1).
  6. `C'`: `textureLoad(C, p − T_C.min)` (ngoài `T_C` ⇒ 0); cờ `E* = ∅` ⇒ nhân `M`; lớp không nội dung ⇒ 0. Đuôi
     bộ lọc của WP-GLASS áp **sau** phép nhân `M` (ADR bước 2: `M` nhân khi `C` được đọc lần đầu, trước bộ lọc đầu tiên).
  7. `out = (1 − o)·B + o·(C' + (1 − a_C')·(M·N + (1 − M)·B))`, ghi thay.
  `fs_backdrop_solid` (lùi, blend src-over premultiplied, không đọc `B̂`, không đọc `N`): `S = o·(C' + (1 − a_C')·M·F)`,
  `F` = `effective_fallback()` premultiplied tuyến tính (alpha 1). Đúng công thức với `N := F` đục (rút gọn `0019:139`).
  **`C'` của hai entry là một hàm WGSL dùng chung** `content_term(p)` (bước 6, một định nghĩa, đọc cùng `BackdropParams`):
  backdrop lùi (F1, F2, F3, F5) chỉ thay `N` bằng `F`, phần nội dung vẽ đúng như khi backdrop chạy. WP-GLASS `gl3` thêm đuôi
  bộ lọc `ColorMatrix`/`Noise` vào **chính hàm này**, nên đuôi áp ở cả `fs_backdrop`, `fs_backdrop_solid` lẫn dải tràn
  (3.4 pass 5) (WP-GLASS A.3.3, test `backdrop_solid_fallback_keeps_content_tail`, `backdrop_overflow_strip_applies_tail`,
  đột biến PG-16, PG-20). F4 (lùi cả lớp) không qua hàm này: nội dung phát thẳng vào cha, đuôi lùi theo QĐ-8 (WP-GLASS
  A.3.5).
- **Uniform của lệnh ghép:** struct WGSL riêng `BackdropParams` đặt trong **cùng** bố trí ô U-B của WP-BLUR (cửa sổ `SIZE`
  byte, cùng stride, cùng khối): `w_rows: array<vec4<f32>, 3>`, `tint`, `fallback`, `mask_rect`, `mask_radii`
  (`vec4<f32>`), `bhat_origin`, `n_origin`, `c_origin` (`vec2<i32>`), `opacity: f32`, `d: u32`, `flags: u32` ⇒ raw 148 ⇒
  `roundUp(16) = 160` B ≤ `SIZE` (mô hình, khoá `backdrop_params`; offset, cỡ từng trường ở bảng bố cục A.2, sinh từ
  bảng duy nhất của mô hình). `min_binding_size` của layout ghép = 160 ở WP này; WP-GLASS `gl3` nối số hạng glass và
  đuôi bộ lọc vào cùng struct, raw 540 ⇒ **544 B** (WP-GLASS A.3.3, khoá `backdrop_params_glass`), vẫn ≤ `SIZE` 656 nên
  stride ô không đổi. Test
  `backdrop_uniform_size_matches_wgsl` (cùng cách WP-BLUR: `min_binding_size` đúng cỡ không lỗi, cỡ − 16 có lỗi) chạy
  lại khi cỡ đổi. Nhóm 0 uniform, nhóm 1 ba texture (`B̂`, `N`, `C`; thiếu thì
  bind texture 1 × 1 trong suốt dùng chung): 3 ≤ `max_sampled_textures_per_shader_stage` 16.
- Đọc mọi texture bằng `textureLoad` có kiểm biên tường minh (WP-BLUR R-B5), không sampler.

### 3.7 Hợp đồng với `Layer`: bảng D-K (mở rộng D-L/D-B, không thêm cơ chế)

Lớp `L` có `Backdrop` (luôn có hình, QĐ-9 bảng 1). D-K = D-B của WP-BLUR với các thay thế:

| # | Thay thế | Lý do |
|---|---|---|
| K-1 | `F` (làm phẳng) luôn sai | có hiệu ứng (`E*` của WP-BLUR **không** bỏ `Backdrop`, kể cả σ 0, `saturation` 1, `brightness` 1, `tint` trong suốt: `N = B` vẫn cần pass ghép đúng công thức) |
| K-2 | L3 (cull vì nội dung rỗng) **không** áp: lớp không nội dung là "tấm trơn" (`0019:146`). `V_p := V_p ∪ Ŝ` khi xét điều kiện `G` | ADR QĐ-3 "Lớp có hình mà không có nội dung không rỗng" |
| K-3 | Tấm trơn: không target nội dung (`C' = 0`, `0019:125`), `pre_ok`/`fin_ok` chỉ xét byte backdrop (thang H-K) | không có gì để vẽ vào `C` |
| K-4 | L1 (`o == 0`) giữ nguyên: cull. `Ŝ = ∅` (hình ngoài `K ∩ D`) **chỉ bỏ phần thu backdrop**: không chụp `B̂`, không pass mờ, không lệnh ghép, không cắt đoạn, không đếm `backdrops`, không vào hạng, không cộng `effects_skipped` (không có pixel nào backdrop đổi được, không phải lùi). L2 xét theo `SKD_fx` của WP-BLUR 3.4 (biên nội dung **sau** hiệu ứng, gồm bóng và mép mờ tràn ngoài hình, cắt theo clip và đích): `SKD_fx = ∅` ⇒ cull (0 byte, 0 pass); ngược lại `C'` vẽ trên `T_C' ∩ K ∩ D` bằng `fs_backdrop_solid` như dải tràn (3.4 pass 5; `M = 0` ở mọi pixel đó), cùng `content_term`, trong đoạn hiện hành của gốc; byte và pass nội dung theo WP-BLUR P-B, byte uniform `(pass hiệu ứng + 1 ô ghép) × stride`, 0 byte backdrop. Ca số: bảng sinh `table:cull` dưới | QĐ-3 `opacity == 0`; ADR `0019:126` (mép mờ, bóng tràn ngoài hình); `SKD_fx` của WP-BLUR 3.4 (review Codex r5: bản trước cull cả lớp khi `Ŝ = ∅`, mất bóng nhìn thấy) |
| K-5 | Lùi cả lớp (L5, L8, L10): ảnh theo QĐ-8 hàng `Layer` (3.8 dòng F4) | |

**Ca của K-4** (mô hình, khoá `cull_cases`, hàm `panel` với biên nội dung sau hiệu ứng; cột `m_c` là đầu vào `m_c`
của `panel` (3.3), cột `m_Δ` tính từ nó; hộp `(x0, y0, x1, y1)` px, đích
là `K ∩ D`; ca 6, 7: hình 40 × 40 ngoài mép phải đích 5 px, `DropShadow` σ 0 dời 12 px; "pass backdrop", "đoạn mới",
`backdrops` chỉ tính phần backdrop, nội dung theo WP-BLUR P-B):

<!-- model:table cull -->
| Ca | hình `box(S)` | đích | σ px | `m_c` | `m_Δ` | nội dung sau hiệu ứng | `Ŝ` | nội dung ∩ đích | kết cục | byte backdrop | pass backdrop | lần đọc | đoạn mới | `backdrops` | px dải tràn |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ngoài đích, σ 0 | `(100, 100, 120, 120)` | 10 × 10 | 0 | 0 | 0 | — | ∅ | ∅ | cull | 0 | 0 | 0 | 0 | 0 | 0 |
| ngoài đích, σ 24 | `(100, 100, 120, 120)` | 10 × 10 | 24 | 0 | 0 | — | ∅ | ∅ | cull | 0 | 0 | 0 | 0 | 0 | 0 |
| ngoài đích, σ 0, m_c 16 | `(100, 100, 120, 120)` | 10 × 10 | 0 | 16 | 17 | — | ∅ | ∅ | cull | 0 | 0 | 0 | 0 | 0 | 0 |
| toạ độ âm | `(−50, −50, −10, −10)` | 100 × 100 | 24 | 0 | 0 | — | ∅ | ∅ | cull | 0 | 0 | 0 | 0 | 0 | 0 |
| rộng 0 | `(40, 0, 40, 50)` | 100 × 100 | 24 | 0 | 0 | — | ∅ | ∅ | cull | 0 | 0 | 0 | 0 | 0 | 0 |
| hình ngoài đích 5 px, bóng dời 12 px vào đích | `(105, 20, 145, 60)` | 100 × 100 | 24 | 0 | 0 | `(93, 20, 145, 60)` | ∅ | `(93, 20, 100, 60)` | chỉ `C'` (dải tràn) | 0 | 0 | 0 | 0 | 0 | 280 |
| hình ngoài đích 5 px, bóng dời 12 px ra xa | `(105, 20, 145, 60)` | 100 × 100 | 24 | 0 | 0 | `(105, 20, 157, 60)` | ∅ | ∅ | cull | 0 | 0 | 0 | 0 | 0 | 0 |
<!-- /model:table -->

Kết cục của lớp backdrop vì vậy là một trong: cull (K-4); chỉ nội dung tràn (K-4, `Ŝ = ∅`, `SKD_fx ≠ ∅`); tấm trơn
chạy/lùi; lớp có `C` chạy/lùi; lùi cả lớp. Test CPU `backdrop_decision_table_exhaustive` (`bk3`) vét cạn như
`layer_decision_table_exhaustive`, thêm hai đầu vào bool (có `Backdrop`; có nội dung) và ca `Ŝ = ∅` với `SKD_fx` rỗng
hay không; `backdrop_offscreen_shape_cases` (`bk3`) chạy đúng bảng trên (kết cục, byte, pass, đoạn, `backdrops`, kỳ vọng
viết sẵn).

### 3.8 Thang hạ H-K và phương án lùi (QĐ-8; thông số đủ để test đặt giá trị)

**Thang H-K** (hàm thuần `plan_backdrop_layer(Ŝ, A, σ_b, chuỗi E*, kiểm)`, thứ tự ưu tiên; mỗi bước gọi `kiểm(Demand {
gpu: byte target, instance: byte uniform })` của WP-LAYER 3.8/WP-BLUR 3.6, trả kế hoạch đầu tiên vừa):

1. `k = 0, 1, 2, 3`: mọi bước của `E*` chạy ở bậc `k` (H-B của WP-BLUR với `m = n`); backdrop chạy ở bậc
   `k_b = backdrop_level(σ_b, k)`: `k_b = k` (tức `d_b(k)`) khi `σ_b ≥ 0,25`, `k_b = 0` khi `σ_b < 0,25` (đường 3c/3d
   không có bậc: không mờ thì không hạ mẫu, `B̂` và `X` luôn ở độ phân giải đầy đủ). Vì vậy khi σ 0 có khúc xạ, bước 1
   vẫn xét đủ `k = 0..3` cho `E*` với đường 3d giữ nguyên, **trước** khi bước 2 bỏ khúc xạ (thứ tự `0019:246`: hạ độ
   phân giải trước, lùi theo loại sau; review Codex r6: bản trước chỉ xét `k = 0` ở ca này, bỏ khúc xạ khi hạ `E*` một
   bậc đã đủ). `effects_degraded = [σ_b ≥ 0,25] · log2(d_b(k)/d_σb) + Σ_i log2(d_i/d_σ(i))`.
   **Vì sao một `k` chung khi `σ_b ≥ 0,25`** (không tách `k_b` và `k_E` thành 16 tổ hợp): như H-B của WP-BLUR (một bậc
   cho mọi bước), thang có đúng một chiều hạ, thử theo thứ tự `k` tăng dần là thứ tự chất lượng giảm dần; tách hai bậc
   cần một thứ tự toàn phần giữa "hạ backdrop" và "hạ `E*`" mà ADR không cho. `B̂` (phần lớn byte backdrop, 3.5) không
   đổi theo `k`, nên hạ backdrop sớm hay muộn ít đổi byte. Ca `σ_b < 0,25` khác về bản chất: backdrop **không có** bậc nào
   để hạ, nên `k` chỉ còn là bậc của `E*`.
2. (WP-REFRACT chèn ở đây: `Refraction` lùi, backdrop chạy, `k = 0..3` theo cùng quy tắc `k_b` của bước 1. Khi σ 0:
   bước 2 bỏ `X`, `m_Δ = 0`, `N` đọc từ `B̂` (3c).)
3. Backdrop lùi đặc (`fs_backdrop_solid`, không `B̂`, không target mờ): `effects_skipped += 1`; rồi H-B của WP-BLUR
   nguyên văn cho `E*` (`m = n..0`, `k = 0..3`; `effects_skipped += n − m`).
4. Không gì vừa ⇒ lùi cả lớp: `effects_skipped += 1 + (số hiệu ứng của lớp)` (QĐ-8 "Quy tắc đếm").

**Ca số của thang** (mô hình, hàm `hk_ladder`, khoá `hk_bytes`, `hk_cases`; `Ŝ` 256 × 256 tại `(64, 64)`, đích
512 × 512, `T = Ŝ`, `E* = [Blur 8 px]` theo P-B của WP-BLUR 3.5 rút gọn (`C` cỡ `T` cộng target mờ, không lề),
`kiểm` = byte target `≤` ngân sách, bỏ byte uniform cho gọn; `m_c` của 3.3). Byte theo bước và `k`:

<!-- model:table hk_bytes -->
| Bước (đường backdrop) | `k = 0` | `k = 1` | `k = 2` | `k = 3` |
|---|---|---|---|---|
| 1 (3d) | 1.156.096 | 1.025.024 | 926.720 | 902.144 |
| 2 (3c) | 786.432 | 655.360 | 557.056 | 532.480 |
| 1 (σ_b 24 px) | 1.016.832 | 712.960 | 614.656 | 590.080 |
| 3 (lùi đặc) | 524.288 | 393.216 | 294.912 | 270.336 |
<!-- /model:table -->

Kết cục theo ngân sách; cột cuối là luật của bản glassplan-fix5 (bước 1 chỉ `k = 0` khi σ 0 có khúc xạ), lệch ở hai ca
(bỏ khúc xạ trong khi hạ `E*` một hoặc ba bậc đã vừa):

<!-- model:table hk_ladder -->
| σ_b px | `m_c` | ngân sách (B) | bước | `k` | byte | `effects_degraded` | `effects_skipped` | bản fix5 (bước, `k`) |
|---|---|---|---|---|---|---|---|---|
| 0 | 16 | 1.200.000 | 1 | 0 | 1.156.096 | 0 | 0 | 1, 0 |
| 0 | 16 | 1.100.000 | 1 | 1 | 1.025.024 | 1 | 0 | 2, 0 |
| 0 | 16 | 910.000 | 1 | 3 | 902.144 | 3 | 0 | 2, 0 |
| 0 | 16 | 800.000 | 2 | 0 | 786.432 | 0 | 1 | 2, 0 |
| 0 | 16 | 540.000 | 2 | 3 | 532.480 | 3 | 1 | 2, 3 |
| 0 | 16 | 300.000 | 3 | 2 | 294.912 | 2 | 2 | 3, 2 |
| 0 | 16 | 200.000 | 4 | — | 0 | 0 | 4 | 4, — |
| 24 | 0 | 800.000 | 1 | 1 | 712.960 | 2 | 0 | 1, 1 |
<!-- /model:table -->

Test `backdrop_ladder_levels_split` (`bk3`): luật `k_b` (σ 0 không khúc xạ, đường 3c: `E*` vẫn hạ `k = 0..3`; hàng
σ_b 24 px: một `k` chung), kỳ vọng viết sẵn từ bảng trên. Các hàng `m_c = 16` là test `refraction_ladder_step2` của
WP-REFRACT (`rf3`, WP-GLASS B.3). Đột biến PK-35.

**Miền của lề khúc xạ (review Codex r8).** Bước 1 chỉ xét khi `⌈Δmax × scale⌉ ≤ PARAM_CLAMP_PX` (3.3, WP-GLASS B.2);
vượt ⇒ thẳng bước 2. Kiểm cạnh dưới không thay được điều kiện này: ở `d = 8` cạnh `L1`/`L2` chỉ ~`A/8`, nên lề kẹp nhỏ
hơn dịch chuyển của shader vẫn qua (bảng `table:refraction_margin`, ca r8). Vét cạn với hằng nhỏ (`check_refraction_reads`
của mô hình, test `refraction_capture_domain_exhaustive` ở WP-REFRACT `rf3`) kiểm sau mỗi quyết định: quyết định là
(bước, bậc) hợp lệ đầu tiên của thang theo thứ tự ưu tiên, với trạng thái hợp lệ của mọi bước tính độc lập cho mọi đầu
vào kể cả dịch 0 (review Codex r9: oracle fix8 thoát sớm); `d`, đường và hai cạnh target của panel đã chọn bằng giá trị tính
độc lập (review Codex r10) và vừa giới hạn; mọi texel đọc trong
`A` khi khúc xạ chạy (WP-GLASS B.2).

**Giới hạn cạnh texture theo bậc (review r2b).** Mỗi bậc của bước 1 (và bước 2) kiểm cạnh của **target thật ở bậc đó**,
không kiểm `A`: `d(k) = 1` (3a) và đường 3d ⇒ `X`/`Y` cỡ `A`; `d(k) > 1` (3b) ⇒ `L1`/`L2` cỡ `A/d(k)` (`A` căn 8 nên chia
hết; `Down` đọc gốc qua `read_P`, không có target cỡ `A`); `B̂` cỡ `Ŝ ⊆ D` luôn vừa vì `D` đã là texture hợp lệ.
`plan_backdrop_layer` so cạnh lớn nhất của bậc với `max_texture_dimension_2d` (đọc từ `device.limits()`) **trước** khi gọi
`kiểm`; bậc vượt bị bỏ như một bậc không vừa và thang thử bậc kế. Bỏ vì cạnh là tất định theo device: không `deficient`
(QĐ-15), không thử lại, không góp `drop_mark`/`layer_budget_fallbacks`; `effects_degraded` vẫn tính theo bậc chạy. Chỉ khi
mọi bậc của bước 1 và 2 đều vượt mới tới bước 3 (F3). `TooLarge` của target nội dung `T_L` giữ nguyên luật WP-BLUR (lùi cả
lớp). Ví dụ (mô hình, khoá `toolarge_s4`, `toolarge_s256`; `Ŝ` 8.192 × 512 tại `(0, 0)`, đích 8.192 × 1.024): σ 4 px
(`d_σ = 1`) ⇒ `k = 0` cạnh 8.256 > 8.192, bỏ; `k = 1` (`d = 2`) cạnh 4.128, chạy, degraded 1. σ 256 px (`d_σ = 8`,
`reach` 1.035) ⇒ `A` rộng 10.272 nhưng `L1` rộng 1.284 ở mọi bậc: chạy ở `k = 0` (bản trước lùi F3 ở ca này vì so `A`).
Test `backdrop_ladder_texture_limit_per_level` (`bk3`, hai ca trên với giới hạn 8.192 và một ca giới hạn 1.024 làm mọi bậc
vượt ⇒ F3), đột biến PK-32.

Thứ tự đúng `0019:246`: hạ độ phân giải (bước 1) trước; rồi lùi theo Refraction → Backdrop → bộ lọc nội dung (bước 2, 3);
cả lớp cuối cùng (bước 4). Hai cài đặt (thủ tục và liệt kê) so khớp ở `bk3` (`backdrop_ladder_matches_enumeration`,
mô hình độc lập 6.2 (d)). `B̂` không giảm theo `k` (3.5): nếu bước 1 ở `k = 3` không vừa thì thường chỉ bước 3 vừa.

**Bảng phương án lùi** (ảnh, khi nào, đếm). Mọi ca của bảng là lùi do **ngân sách, cỡ hay giới hạn tất định** (device còn
sống): khung `Ok`, offscreen `Ok`, không cộng `over_budget` (`0019:268`). Mất device **không** thuộc bảng (đoạn ngay sau bảng).

| # | Ca | Ảnh | Đếm | Test |
|---|---|---|---|---|
| F1 | Gốc cấp cao nhất không có `R` vì ngân sách (đường D `NoBudget`; khung đổi cỡ chỉ khi không đủ ngân sách cho `R` cỡ mới, Q-K13; cửa sổ trước WP-SCENE luôn D) | `fs_backdrop_solid` trong hình và trên dải tràn (3.4 pass 5); nội dung lớp như thường | `effects_skipped += 1` | `backdrop_root_no_r_falls_back` (móc `DENY_SCENE_R`) |
| F2 | Hạng `> MAX_BACKDROPS` (3.3) | như F1 | `+1`; `backdrop_rank_skipped += 1` | X7 9 backdrop: `backdrops == 8`, `effects_skipped == 1` |
| F3 | Thang H-K bước 3 | như F1; bộ lọc nội dung theo H-B | `+1 + (n − m)`; `effects_degraded` theo bậc của `E*` | `backdrop_ladder_fixed_budgets` (3.8 ca cố định) |
| F4 | Lùi cả lớp (H-K bước 4; WP-LAYER L5, L8, L10) | hình đặc `F` vẽ thẳng vào cha bằng `fs_backdrop_solid` với `C' = 0`, alpha `o` (`alpha_scale` của tổ tiên lùi nhân vào, WP-LAYER 3.10), **trước** nội dung lớp phát thẳng vào cha | `+1 + số hiệu ứng` | `backdrop_layer_fallback_counts` |
| F5 | Gốc lớp `Q` của backdrop lồng bị lùi (không target) | như F1 cho backdrop lồng (không còn gốc để đọc, `0019:189`) | `+1` cho backdrop lồng (cộng phần của `Q`) | X6 ca "lớp gốc lùi" |
| F6 | `fallback` gán thẳng alpha 0,3 / NaN | bằng ảnh alpha 1 từng byte (`max_channel_diff == Some(0)`) | như ca gốc | X4 ca gán thẳng |

**Mất device không phải phương án lùi** (ADR 0019 QĐ-9 bảng 2 hàng (f), `0019:282`; ADR 0015 QĐ-5). Khi device mất, `R`
không còn vì target pool, cache lớp và `R` thành `Dead`, không vì ngân sách; bộ chọn đi D `Disabled`
(`profile.rs:176-180`), không phải `NoBudget`. Hợp đồng giữ nguyên như hôm nay: offscreen `Err(Error::DeviceLost)`; cửa sổ
theo `GpuHealth` (khung có thể vẫn báo `Success` nếu callback chưa chạy, khung sau báo lỗi); web `PlatformEvent::GpuLost`
(Chấp nhận 2026-12-23, chưa có mã: bỏ `GpuLost`, dùng tên sự kiện chung với native, ADR 0014 9.13);
dựng lại từ `DisplayList` sau khi tạo device mới. WP này **không** hứa `Ok`, không hứa ảnh lùi F1, không cộng
`effects_skipped` cho khung có device đã mất. Hiện trạng: ở `2518887` vẽ một khung hợp lệ sau khi device bị huỷ thật còn
panic trong wgpu (`create_buffer_init`, issue #128); `fix128` đã merge vào `main` (PR #196, `1f99b1f`: `render_attempt`
kiểm mất device đầu lần thử và trả `Error::Device`; suy ra từ diff, chưa chạy cho kế hoạch này). Hệ quả cho kế hoạch: (1)
không test nào của `bk*` gọi đường mất device để kiểm F1; (2) `bk11` thêm `offscreen_backdrop_device_lost_err` (device
huỷ thật, list có lớp backdrop ⇒ `Err(Error::Device)`, `R` `Dead`, không ảnh), dựa trên mã của PR #196.

- Ảnh tham chiếu của F1–F5: CPU `backdrop_ref` (6.2) với `N := F`, và A/B trên GPU: cùng cảnh dựng lại với hình đặc `F`
  vẽ bằng `fs_backdrop_solid` qua móc `FORCE_BACKDROP_SOLID` (`#[cfg(test)]`, giao ở `bk7`): so **từng byte**.
- Ép lùi: móc `DENY_BACKDROP_BYTES` (`#[cfg(test)]`, như `DENY_EFFECT_BYTES` của WP-BLUR, chỉ so ngưỡng phần target),
  móc `DENY_SCENE_R` (`#[cfg(test)]`: `ensure_for_scene_reads` và `select` coi như không cấp được `R` vì ngân sách,
  khung đi D `NoBudget`; dùng cho F1, DM-K5 và tham chiếu cùng kết cục của 3.10) và ngân sách thật
  (`backdrop_ladder_real_budget`).
- **Ca cố định của thang** (`backdrop_ladder_fixed_budgets`, tính A.3): tấm trơn `Ŝ` 256 × 256 tại `(0, 0)`, đích 512 × 512,
  σ 24 px (`d_σ = 4`, `r = 107`, `A` = `[−112, 368)²`, 480 × 480). Byte: `k = 0` 262.144 + 2·120·120·8 = 492.544;
  `k = 1` (`d = 8`) 262.144 + 2·60·60·8 = 319.744; `k = 2, 3` như `k = 1`. Kỳ vọng theo byte còn trống (phần target):
  492.544 ⇒ `k = 0`, degraded 0; 492.543 ⇒ `k = 1`, degraded 1; 319.744 ⇒ `k = 1`; 319.743 ⇒ lùi đặc (bước 3), skipped 1,
  degraded 0, byte target 0; phần uniform luôn vừa (3 pass mờ + 1 ô ghép = 4 ô, 3.072 B, ở mọi `k`).

### 3.9 Gốc backdrop, `R`, `scene_reads`

- **Đầu khung (Q-K14, chủ dự án quyết 2026-12-21):** `scene_reads := list.backdrop_count() > 0` truyền vào `Retained::begin_frame`
  (thay `false`, `gpu/retained.rs:251-253`). Nếu `R` được muốn, Vắng (hoặc sai cỡ vì khung đổi cỡ, Q-K13), không chờ thử lại: **cấp `R` trước khi
  dựng** (hàm mới `Retained::ensure_for_scene_reads`, cùng đường cấp của `select`, `gpu/retained/policy.rs:467-476`) và đánh
  dấu `R` là cần của khung: thang `kiểm` của lớp (bước 3 "bỏ `R`", WP-LAYER 3.8) **không** bỏ `R` trong khung có
  `scene_reads`. Lý do: dựng chạy trước chọn đường (`gpu/draw.rs:599-600`, rồi `:848`), nên không cấp sớm thì (i) hạng và
  quyết định lùi F1 không biết trước `R` có hay không, (ii) target backdrop có thể thắng `R` trong thang rồi chính các backdrop
  cấp cao nhất lùi vì mất `R` (tốn target mà vẫn lùi).
- **Khung đổi cỡ (Q-K13, chủ dự án quyết 2026-12-21).** Khung đổi cỡ có `scene_reads` **thử** cấp `R` đúng cỡ mới
  qua `ensure_for_scene_reads` (thay nhánh "đổi cỡ ⇒ D" của ADR 0017 QĐ-9.2 cho riêng khung có `scene_reads`; khung không
  backdrop giữ QĐ-9.2); không đủ ngân sách ⇒ lùi **đúng F1** (như mọi khung thiếu `R`); không chờ GPU (không `poll`, không
  chờ hàng đợi thêm so với khung đổi cỡ hôm nay). Nhánh hiện có `if self.resizing … DirectReason::Resizing` của `select`
  (suy ra từ mã ở `1f99b1f`; đột biến có sẵn `Mutation::AllocateOnResize`) giữ cho khung **không** `scene_reads`, nên test
  bắt `AllocateOnResize` hiện có phải vẫn đỏ với đột biến đó. Test mức máy trạng thái ở `bk5`
  (`backdrop_resize_frame_allocates_r`: cờ đổi cỡ + `scene_reads` ⇒ `R` cỡ mới, đường F; `DENY_SCENE_R` ⇒ F1, cùng ảnh
  tham chiếu F1); test đổi cỡ thật trên cửa sổ khi WP-SCENE cho cửa sổ có `R` (điều kiện của `gl6`), đo thời gian khung
  đổi cỡ theo giao thức của #154 (`changes/WIN-RESIZE-DIAG.md`) trước/sau, không được làm nặng thêm #154.
- Không cấp được `R` ⇒ mọi backdrop có gốc `R` lùi F1 (biết trước dựng, không vào hạng), backdrop lồng vẫn chạy (gốc là
  target lớp/viewport, QĐ-5, X6).
- **Giới hạn của "không bỏ `R`" (ADR 0015 QĐ-4 bước 3, sửa 16; thay chữ tuyệt đối ở gạch đầu và I-K13).** `R` được giữ khi còn
  backdrop gốc `R` đọc nó. Hết (đã lùi cả, hoặc chỉ có backdrop lồng) mà primitive vẫn thiếu chỗ: dựng lại **một** lần không
  `R` (đường D, lượt của ADR 0015 QĐ-14), rồi mới bỏ primitive. Sau đó chỉ cấp `R` lại khi `budget_generation` đổi (không tính
  lần thả đó) hoặc tới `T_RETRY` (QĐ-15).
- `select` giữ nguyên (`gpu/retained/policy.rs:438-466`): khung có backdrop và `a > 0` đi F; `a = 0` đi C khi cờ bật và
  `R` Hợp lệ; không đi D theo chuỗi damage lớn.
- **Offscreen:** đích có `COPY_DST` khi cờ retained bật **hoặc** `list.backdrop_count() > 0` (C-K19). Đích không có
  `SAMPLED`, nên backdrop không đọc đích thẳng (dùng `R`); bỏ `R` cho offscreen là nợ NK-5.
- **Cửa sổ:** `Gpu::draw` không có `output` ⇒ luôn D ⇒ mọi backdrop cấp cao nhất lùi F1 tới khi WP-SCENE cho cửa sổ có `R`
  (C-K7, Q-K9). Backdrop lồng trong lớp vẫn chạy ở cửa sổ.
- **`K_SCENE`:** `R` còn được muốn 60 khung sau khung có backdrop (đã có); `R` khi đó là Cũ/Hợp lệ theo máy trạng thái.

### 3.10 Damage, retained, QĐ-15, `B_eff`

- **Damage.** Khung có backdrop và `a > 0` vẽ toàn khung (đã có ở `select`); lá damage của lớp backdrop là `Ŝ ∪ Out(C')`
  (QĐ-12 `paint`), cũ ∪ mới khi lớp đổi (X10). Bảng DM-K (mở rộng DM-B của WP-BLUR, cùng `drop_mark`):

  | Dòng | Khung trước → khung này | Damage | Test (`bk10`) |
  |---|---|---|---|
  | DM-K1 | Backdrop `Full` → `Full`, lớp `==`, nền không đổi | `a = 0` ⇒ C (cờ bật, `R` Hợp lệ) | `damage_backdrop_unchanged_copy_only` |
  | DM-K2 | Nền phía sau đổi (lớp `==`) | `a > 0` ⇒ toàn khung (F) | `damage_backdrop_background_change_full` |
  | DM-K3 | `Full` ↔ hạ/lùi vì ngân sách (H-K), hoặc vẫn hạ ở cả hai khung | toàn khung (`Dropped` / `PreviousDropped`, cộng `layer_budget_fallbacks`) | `retained_backdrop_degrade_toggle_full` |
  | DM-K4 | Đổi hạng (thêm backdrop thứ 9 phía trước) | lớp đổi ⇒ cũ ∪ mới; khung có backdrop ⇒ toàn khung | `damage_backdrop_rank_shift` |
  | DM-K5 | Lùi F1 vì `R` từ chối ↔ chạy | toàn khung (lùi vì ngân sách góp `drop_mark`) | `retained_backdrop_r_denied_toggle` |

  **Vế ảnh (X10) so theo cùng kết cục, không so trơn F với D.** P thật (vẽ vùng hỏng) không áp cho khung có backdrop
  (ADR 0015 QĐ-9). Đường F (có `R`) và đường D (không `R`) nói chung **không** cùng ảnh: ở D mọi backdrop gốc `R` lùi F1
  (`fs_backdrop_solid`), ở F chúng chạy thật (3.8 F1, 3.9). Vì vậy mỗi dòng DM-K so ảnh của khung retained với **ảnh
  tham chiếu cùng kết cục**: renderer mới, cùng list, cùng ngân sách, cùng móc ép (`DENY_BACKDROP_BYTES`, `DENY_SCENE_R`,
  3.8), vẽ khung đó một lần từ đầu. Test kiểm trước `render_path` và `backdrop_plan_log` (gốc, hạng, `k`, kết cục từng
  lớp) hai bên bằng nhau, rồi ảnh bằng nhau từng byte (`max_channel_diff == Some(0)`). Khung C/F so với tham chiếu có
  `R` (cùng `k`, cùng tập lùi); khung D (DM-K5 phía `R` từ chối) so với tham chiếu cũng ép `R` từ chối (cùng F1 cho mọi
  backdrop gốc `R`), **không** so với ảnh F của khung có `R`. Khung không có lớp backdrop giữ nguyên P == F == D của
  WP-LAYER/WP-BLUR (I-K1).
- **QĐ-15.** Lớp backdrop hạ/lùi vì ngân sách (`B_eff`, `Demand`, `R` từ chối) là phần tử `deficient`, danh tính
  `LayerOrdinal` (WP-LAYER 3.12); khung thử chạy lại H-K. Lùi vì hạng (F2) **không** `deficient` (tất định theo list).
- **`B_eff`.** `B̂`, `X`/`Y`/`L1`/`L2` là `EffectTransient` nhóm Khung: vào bước 0 của `kiểm` và vào `U_k` (bản ghi khung).
  `R` **không** (`SceneTarget`, `0019:763`). X18 thêm ca backdrop (`bk11`): hai lớp backdrop, `U_1 = 2F_b`; kỳ vọng tính từ
  mô hình P-K, không viết cứng byte (như WP-BLUR C-B10). `α = 0,75` tạm (Q-B7, #114).

### 3.11 Bộ đếm

| Bộ đếm | Thay đổi | Nguồn |
|---|---|---|
| `FrameStats::backdrops` (mới; công khai ở WP-GLASS `gl6`) | + 1 mỗi backdrop chạy thật (không đếm lùi) | ADR 4.5, QĐ-10 |
| `passes` | + đoạn cắt + pass mờ (3.4) | `profile.rs:252` |
| `effect_passes` (WP-BLUR) | + pass mờ (`{2, 3, 0}`) | WP-BLUR 3.11 |
| `effects_degraded`, `effects_skipped` | theo H-K và bảng lùi 3.8 | QĐ-8 |
| `targets_created`, `transient_peak_bytes` | gồm target backdrop | `profile.rs:346`, `:351` |
| `backdrop_copies`, `backdrop_bytes`, `backdrop_rank_skipped` (`pub(crate)`, mới) | chép `B̂`; byte target backdrop cấp trong khung; lùi vì hạng | 3.4, 3.5, 3.3 |
| `backdrop_plan_log` (`pub(crate)`, chỉ test) | `(LayerOrdinal, rank, gốc, Ŝ, A, k, kết cục, byte)` mỗi lớp | 6.2 (d), 6.4 |
| `layer_budget_fallbacks` (WP-LAYER) | + 1 mỗi lớp backdrop hạ/lùi vì ngân sách (gồm F1 vì `R` từ chối) | DM-K3, DM-K5 |

### 3.12 Offscreen, headless, web (ADR 0018)

- Offscreen/headless: hạ/lùi vì ngân sách ⇒ `Ok`; OOM thật ⇒ `Err(Error::Budget)` (X15 (c)); mất device ⇒
  `Err(Error::Device)` như hôm nay (3.8, đoạn "Mất device", #128); `R` theo 3.9.
- **Web:** mọi bước là lệnh GPU trong cùng encoder, **không đọc về CPU**, không chờ đồng bộ (ADR 0018 QĐ-9: kết quả lỗi tới
  bất đồng bộ, X15 (d) sau E-W1b). `copy_texture_to_texture`, `textureLoad`, `COPY_SRC` trên render target đều thuộc
  WebGPU Core (chưa kiểm trên trình duyệt, ĐO-K1). Không `Instant::now`, `std::thread`, `pollster`; hạn thử lại qua
  `crate::time`. Giới hạn hiệu lực `Limits::default()` (WP-BLUR 3.12): `max_texture_dimension_2d` 8.192, kiểm trên
  target thật của từng bậc H-K (`A` khi `d = 1`, `A/d` khi `d > 1`), không trên `A` (3.8 "Giới hạn cạnh texture theo
  bậc"). `R` trên web (canvas cần `COPY_DST`) là việc của
  E-W1b/WP-SCENE, chưa kiểm.

## 4. Bất biến

| # | Bất biến | Kiểm bằng |
|---|---|---|
| I-K1 | Khung không có lớp `Backdrop`: cùng byte ảnh, cùng bộ đếm có sẵn như trước WP này (một đoạn mỗi nút; `Copy` mới với `rect` = cả `R` bằng đường chép cũ) | A/B 6.3 ở `bk4`, `bk5`, `bk6`, `bk9`, `bk10` |
| I-K2 | Bộ lọc đồng nhất (σ 0, `saturation` 1, `brightness` 1, `tint` trong suốt), không nội dung ⇒ ảnh bằng ảnh không có lớp ≤ 1/255 ở mọi `o`, mọi alpha của nền (X19 (c)); gốc 4 mẫu: thay bằng I-K17 | `backdrop_identity_keeps_pixels`, `backdrop_identity_nested_keeps_pixels` |
| I-K3 | Pixel đổi do lớp backdrop nằm trong `(Ŝ ∪ Out(C')) ∩ K ∩ D` | 6.4 |
| I-K4 | Clip tổ tiên không đổi pixel trong clip: cùng lớp có/không có clip ⇒ pixel trong `K` bằng từng byte | `backdrop_clip_cut_matches_unclipped` |
| I-K5 | Nền đứng yên, bảng dịch nguyên pixel `(Δx, Δy)` (hình, nội dung cùng dịch, vùng thu không chạm biên `G_P`) ⇒ pixel trong phần giao của hai `Ŝ` cách mép hình > 1 px bằng từng byte (lưới khung) | `backdrop_static_background_panel_moves` |
| I-K6 | `Ŝ`, lá damage, hạng không phụ thuộc bậc `k` hay kết cục của thang. `A` không phụ thuộc `k` **trong một bước** của thang: bước 1 dùng `m_Δ` của 3.3, bước 2 (WP-REFRACT bỏ khúc xạ) tính lại `A` với `m_Δ = 0` và từ đó cố định qua `k`; bước 3, 4 không có `A`. Phạm vi (review Codex r7): bất biến nói về hạ độ phân giải (`k`), không nói `A` giữ qua bước bỏ khúc xạ; `A` của bước 2 bằng `A` của cùng lớp không có `Refraction` | `backdrop_capture_stable_across_levels`, `refraction_ladder_step2` (WP-REFRACT `rf3`) |
| I-K7 | Backdrop thấy đúng nội dung vẽ **trước** nó trong gốc (tiền tố), gồm backdrop trước đó; không thấy nội dung sau | `backdrop_over_backdrop_sees_lower`, X6 |
| I-K8 | Tất định: cùng đầu vào ⇒ cùng byte, cùng `backdrops`, `effect_passes`, `effects_*`, `backdrop_bytes`, `backdrop_copies` | 6.4 (chạy đôi) |
| I-K9 | Ảnh GPU trong khoảng 8 bit của mô hình (G-K2) ở mọi pixel-kênh | 6.1, 6.4 |
| I-K10 | Bộ đếm và byte bằng mô hình P-K/H-K chính xác | 6.2 (d), 6.4 |
| I-K11 | Retained: ở mọi dòng DM-K, ảnh của khung (C, F hoặc D) bằng từng byte ảnh tham chiếu **cùng kết cục** (renderer mới, cùng list, ngân sách và móc ép; `render_path`, `backdrop_plan_log` bằng nhau trước khi so ảnh, 3.10); ảnh D chỉ so với tham chiếu D, không so với ảnh F có `R` | `bk10` |
| I-K12 | Phương án lùi không lộ nội dung phía sau: ảnh lùi không phụ thuộc alpha của `fallback` (ép 1) | X4 F6 |
| I-K13 | `list.backdrop_count() > 0` ⇔ `scene_reads` của khung; khung có `scene_reads` không bỏ `R` trong thang khi còn backdrop gốc `R` đọc nó (3.9) | `backdrop_allocates_r_when_damage_off`, `backdrop_r_not_shed_in_scene_read_frame` |
| I-K14 | Backdrop có gốc lớp/viewport không bao giờ đọc `R` (không pass nào của nó có `R` trong `reads`/`src`) | `backdrop_nested_reads_parent_not_r` (CPU, kế hoạch) |
| I-K15 | Mọi `f32` trong `effect_entries()` hữu hạn sau `with_effect_entries` (kẹp; màu không hữu hạn bị từ chối); `l == l.clone()` | `with_effect_entries_rejects_non_finite_backdrop_color`, `backdrop_ctor_clamps` |
| I-K16 | Không compute shader, không feature, không phụ thuộc mới; không đọc về CPU; `std::time::Instant` chỉ ở `src/time.rs` | `check_boundaries.py`, review |
| I-K17 | Gốc 4 mẫu (hợp đồng MSAA 3.4): sau lệnh ghép mọi mẫu của một pixel trong `Ŝ` bằng nhau và bằng `out` tính trên `B` đã resolve. Ngoài `Ŝ`: (a) lớp **không** có nội dung tràn (tấm trơn, hoặc `E* = ∅` nên `C'` nằm trong hình; gồm backdrop đồng nhất của ca A.6) ⇒ ảnh bằng ảnh không có lớp **từng byte**; (b) lớp có nội dung tràn (`E* ≠ ∅`: bóng, mép mờ ngoài `Ŝ`, pass 5) ⇒ pixel ngoài `Ŝ ∪ (T_C' ∩ K ∩ D)` bằng ảnh không có lớp từng byte, còn pixel dải tràn (`T_C' ∖ Ŝ`) theo oracle riêng: ảnh không có lớp cộng phần tràn qua `content_term`, `(o · tail(C')) over B₀` (`B₀` = ảnh không lớp đã resolve; blend src-over trên từng mẫu rồi resolve bằng blend lên nền đã resolve vì phép blend tuyến tính, khoá `msaa_spill_case`), trong khoảng 8 bit của tham chiếu CPU, và khác ảnh không lớp. Backdrop đồng nhất giữa hai primitive có biên khử răng cưa cho đúng giá trị của hợp đồng (ca A.6: 0,75) theo oracle riêng của ca này (Q-K15); không nới golden/dung sai cho ca này. (Bản trước đòi (a) cho mọi lớp, mâu thuẫn dải tràn của pass 5; review Codex r5) | `backdrop_msaa_identity_between_aa_edges` (a), `backdrop_msaa_spill_outside_shape` (b) |
| I-K18 | `effects()` là đúng dãy con các phần tử `EffectEntry::Effect(..)` của `effect_entries()`, cùng thứ tự; lớp dựng bằng `with_effects` có `effects()` bằng cả danh sách; `==` của lớp so `effect_entries()`; trước bước công khai của một hiệu ứng, không đường nào ngoài crate dựng hay đọc được biến thể riêng của nó (3.1, C-K26) | `effect_entry_projection` (`bk2`), `effect_variants_not_public_before_gl6` (`bk10`) |

## 5. Các bước (PR nhỏ, tuần tự; mọi bước ≤ M)

Cỡ (như WP-BLUR): S ≤ 1 ngày, M 2–3 ngày. Cột "Cần" là bước của WP khác phải **merge** trước. Cổng chung mỗi bước như
WP-LAYER mục 5 (lệnh CI trên home1 qua `remote-check.sh`, `cargo doc -D warnings`, `generate_codemap --check`,
`check_boundaries.py`, `cargo check --target wasm32-unknown-unknown`, 0 dòng `SKIPPED:`; GPU tuần tự một tiến trình).

| Bước | Nội dung | Test (tên) | Cần | Cỡ |
|---|---|---|---|---|
| **bk0** | **Đo và dò trên home1, không đổi sản phẩm, không commit mã thăm dò.** D-1: `copy_texture_to_texture` hộp con có `dst_origin` giữa hai texture `Rgba8UnormSrgb` (và `Bgra8UnormSrgb`) cho đúng byte (llvmpipe). D-2: `size_of::<EffectEntry>()`, `size_of::<LayerPrimitive>()` khi `EffectEntry` có biến thể 56 B (bản tạm, 3.1). D-3: baseline `render`, `encode_ns` của S-BD-thẳng (7.2), 3 lượt × 200 khung. D-4: bản vá tạm thêm `COPY_SRC` vào `TargetDesc::viewport`: 82 ca `rt1_ab` và cảnh lớp cùng sha256, cùng bộ đếm (C-K10). D-5: pass 4 mẫu cắt hai đoạn (`Store` rồi `Load`, attachment không `TRANSIENT`) bằng từng byte pass một đoạn trên cảnh path (C-K8). D-6: đối chiếu mọi tên WP-LAYER/WP-BLUR trích ở đây với mã đã merge; in `device.limits()` | (chỉ đo, báo trong PR tài liệu) | `L-b4`, `bl5` merged (để D-6 có mã đối chiếu); `L-b0` | S |
| **bk1** | Tham chiếu CPU `graphics/backdrop_ref.rs` (`cfg(test)`, 6.2 (a)–(c)): lý tưởng `f64`, thuật toán `f64` của P-K, khoảng 8 bit; công thức `0019:134` đủ với `N` thật; G-K1 | `backdrop_ref_x19_hand_cases` (X19 (a) bốn ca), `backdrop_ref_x19_invariants` (X19 (b)), `backdrop_ref_read_rule_cases` (`read_P`: gốc `R`, gốc lớp trong/ngoài `T_P`, ngoài `G_P`), `backdrop_ref_filter_hand_cases` (A.4), `backdrop_algorithm_meets_q4` (G-K1), `backdrop_ref_interval_contains_algorithm_when_eps_large`, `backdrop_cpu_images_pinned` (G-K4) | `L-b1` (đã merge), `bl1` | M |
| **bk2** | API `pub(crate)` (3.1): `EffectEntry` (`Effect(..)`, `Backdrop`), `with_effect_entries`, `effect_entries()`, `with_effects`/`effects()` qua `EffectEntry` (chữ ký công khai giữ nguyên), `BackdropFilter`, `kind()`, kẹp, kiểm màu, ép alpha `fallback`, `effective_fallback`, `MAX_BACKDROPS`, `MAX_BACKDROP_GAIN`, `FrameStats::backdrops` (trường `pub(crate)`), `DisplayList::backdrop_count`; đo `size_of` (3.1) đối chiếu D-2 của `bk0`; **không** thêm biến thể vào `Effect` (C-K26); doctest kiểm visibility ở `bk10` (cần API công khai của `bl9`, 3.1) | `effect_entry_projection`, `backdrop_ctor_clamps` (X1 phần backdrop, Q-K3), `backdrop_fallback_state` (X1 (i)–(iv) và ba đột biến của X1), `with_effect_entries_backdrop_errors` (X2: hai `Backdrop`; `Backdrop` không hình), `with_effect_entries_rejects_non_finite_backdrop_color` (Q-K2: 4 kênh `tint` × NaN/`±∞`, 3 kênh RGB `fallback` × NaN/`±∞` ⇒ `Err`; alpha `fallback` NaN ⇒ `Ok`, lưu 1), `with_effect_entries_forces_fallback_alpha`, `backdrop_count_tracks_push_and_limit` | bk0, `bl3` | S |
| **bk3** | Hàm thuần `gpu/backdrop_plan.rs` (3.3, 3.5, 3.7, 3.8): `Ŝ`, `A`, `G_P`, `read_box`, hạng, byte P-K, D-K, H-K; lượt biên thấy `Ŝ` của lớp con backdrop | `backdrop_capture_region_cases` (A.1), `backdrop_bytes_fixed` (A.1, A.3), `backdrop_rank_preorder`, `backdrop_decision_table_exhaustive`, `backdrop_offscreen_shape_cases` (K-4, bảng `table:cull`), `backdrop_ladder_texture_limit_per_level` (3.8), `backdrop_ladder_matches_enumeration` (A.3, ≥ 20.000 ca), `content_bounds_includes_backdrop_shape`, `backdrop_plan_matches_model` (10.000 ca CPU, so 6.2 (d)) | `bl4`, `L-b3` | M |
| **bk4** | Kế hoạch khung: `Draw { layer, batches }` (cắt đoạn), `Copy { src, rect, dst_origin }` và K8 hai hộp, encode chép theo hộp (đúng byte theo D-1 của `bk0`), ngoại lệ K13 `continuation`, `PassGroup::Backdrop`, `COPY_SRC` cho `TargetDesc::viewport` (D-4), mô tả `B̂` | `plan_split_segments_valid`, `plan_copy_dst_origin_k8`, `plan_k13_continuation_only_flagged`, `plan_single_segment_matches_old` (I-K1 trên kế hoạch), `copy_subrect_matches_cpu` (GPU, nhỏ), `backdrop_nested_reads_parent_not_r` (I-K14, kế hoạch) | bk3, `L-b4` | M |
| **bk5** | `R` và lùi: `scene_reads`, `Retained::ensure_for_scene_reads`, không bỏ `R` trong khung có `scene_reads` (Q-K14), `COPY_DST` offscreen (C-K19), hạng, `gpu/compose.wgsl` biến thể `fs_backdrop_solid`, móc `DENY_SCENE_R` (`#[cfg(test)]`, 3.8), F1, F2, F4, F6 | `backdrop_allocates_r_when_damage_off`, `backdrop_r_not_shed_in_scene_read_frame`, `backdrop_r_shed_rebuild_when_no_reader` (không còn backdrop đọc ⇒ đúng một lượt dựng lại, không bỏ primitive), `backdrop_r_shed_respects_rebuild_cap` (lượt đã dùng hoặc vẫn thiếu ⇒ bỏ primitive và đếm), `backdrop_r_no_realloc_until_budget_or_retry` (cảnh tĩnh sát ngân sách không dựng lại mỗi khung), `backdrop_resize_frame_allocates_r` (Q-K13), `backdrop_root_no_r_falls_back`, `backdrop_rank_ninth_falls_back` (trước `bk6` chưa có đường chạy: backdrop đủ hạng cũng vẽ bằng `fs_backdrop_solid`, nội bộ; test chỉ kiểm hạng, `backdrop_rank_skipped == 1` và ảnh lùi của hạng 9), `backdrop_fallback_alpha_forced` (X4 F6), `backdrop_layer_fallback_counts` (F4), `offscreen_backdrop_without_retained_flag` | bk4, `L-b5`, `L-b7` | M |
| **bk6** | Backdrop chạy ở gốc `R`, tấm trơn (`C' = 0`): pass 2–4 của 3.4, target mờ `Rgba16Float`, cờ đọc gốc trong `effect.wgsl`, `fs_backdrop`, bão hoà/độ sáng/`tint`. **Merge sau tag Beta và chỉ khi đạt các phép đo RTX 5060 ở 5.1 (6)** | G-K2 `backdrop_gpu_in_interval_*` (6.1), ĐO-K3 báo số, `backdrop_identity_keeps_pixels` (X19 (c) gốc `R`), `backdrop_edge_clamp_at_destination`, `backdrop_static_background_panel_moves` (I-K5), `backdrop_clip_cut_matches_unclipped` (I-K4), `backdrop_over_backdrop_sees_lower`, `backdrop_passes_counted`, `backdrop_sigma_zero_reads_bhat`, `backdrop_large_sigma_scale2` (X13 phần backdrop), `backdrop_uniform_size_matches_wgsl` | bk5, `bl5` | M |
| **bk7** | Lớp backdrop có nội dung: `C'` từ WP-LAYER/WP-BLUR, nhân `M` khi `E* = ∅`, dải tràn (entry `fs_backdrop_solid`, 3.4 pass 5), `opacity`; móc `FORCE_BACKDROP_SOLID` (`#[cfg(test)]`, 3.8; giao ở đây vì test của bước này và `bk8` dùng nó, review Codex r7) | `backdrop_with_content_in_interval`, `backdrop_content_mask_when_no_filter`, `backdrop_spill_strips_outside_shape` (pixel dải tràn khớp tham chiếu `(o · C') over B`, chạy và ép lùi `FORCE_BACKDROP_SOLID`), `backdrop_opacity_half`, X12 (a) `backdrop_content_blur_does_not_blur_backdrop`, X12 (b) `backdrop_x12_formula`, X12 (d) `backdrop_dropshadow_over_backdrop`, `backdrop_x12_counts` (X12: `targets_created`, `effect_passes` chính xác), `backdrop_offscreen_shape_shadow_drawn` (K-4, ca 6 và 7 của bảng `table:cull`: hình ngoài đích 5 px, `DropShadow` σ 0 dời 12 px vào đích ⇒ pixel bóng trong đích khớp tham chiếu `(o · C') over B` trong khoảng 8 bit, `backdrops == 0`, `backdrop_copies == 0`, `backdrop_bytes == 0`; dời ra xa ⇒ ảnh bằng ảnh không lớp từng byte, `passes` không tăng) | bk6, `bl6` | M |
| **bk8** | Gốc lớp và viewport, lồng, MSAA cắt pass (Q-K8, D-5 của `bk0`) và hợp đồng MSAA của pass ghép (Q-K15, I-K17), F5 | X6 `backdrop_root_semantics_x6` (năm ca của X6), X19 (c) `backdrop_identity_nested_keeps_pixels`, `backdrop_in_viewport`, `backdrop_nested_root_outside_content_transparent` (`read_P` trả 0 trong `G_P` ngoài `T_P`), `backdrop_split_msaa_path_behind`, `backdrop_msaa_identity_between_aa_edges` (I-K17: gốc `Msaa::X4`, path biên lệch nửa pixel vẽ trước, lớp backdrop đồng nhất phủ, path biên bù vẽ sau; kỳ vọng pixel biên theo hợp đồng tính từ tham chiếu CPU "resolve rồi vẽ 1 mẫu", ngoài `Ŝ` bằng ảnh không lớp từng byte (I-K17 (a), lớp không nội dung tràn); PR đính kèm ảnh ca này cho chủ dự án xem theo Q-K15 (xem lại ở M-V3, WP-GLASS `gl7`, trước công khai `gl6`), viền không đạt ⇒ dừng, phương án (c) là việc riêng), `backdrop_msaa_spill_outside_shape` (I-K17 (b): gốc `Msaa::X4`, path biên khử răng cưa vẽ trước, lớp backdrop có hình và nội dung đục nhỏ, `DropShadow` offset (0, 12) dp σ 4 dp tràn ngoài hình; pixel dải tràn trong khoảng 8 bit của tham chiếu CPU `(o · C') over B₀` và khác ảnh không lớp, pixel ngoài `Ŝ` và ngoài dải tràn bằng ảnh không lớp từng byte; chạy cả backdrop chạy thật và ép lùi `FORCE_BACKDROP_SOLID`), `backdrop_parent_fallback_child_solid` (F5) | bk7, `L-b6`, `bl8` | M |
| **bk9** | Thang H-K trong khung, móc `DENY_BACKDROP_BYTES`, X13, X7; ảnh tham chiếu lùi F3 dựng qua `FORCE_BACKDROP_SOLID` (có từ `bk7`) | `backdrop_ladder_fixed_budgets` (3.8), `backdrop_ladder_real_budget`, `backdrop_ladder_drops_backdrop_before_content`, `backdrop_capture_stable_across_levels` (I-K6), `backdrop_x13_forced_short_falls_back` (σ 128 px ép thiếu ⇒ lùi ngay), `frame_stats_nine_backdrops` (X7: 9 backdrop chạy được ⇒ `backdrops == 8`, `effects_skipped == 1`) | bk8, `bl7` | M |
| **bk10** | Damage DM-K, X10; doctest kiểm visibility của 3.1 (bước đầu cần `bl9`, review Codex r7) | năm test của DM-K (3.10), `damage_backdrop_param_change_old_and_new` (X10), `effect_variants_not_public_before_gl6` (doctest `compile_fail` có cặp đối chứng, 3.1) | bk9, `L-b8`, `bl9` | M |
| **bk11** | QĐ-15 và `B_eff`: phần tử `deficient`, `U_k` gồm target backdrop, X15, X18 ca backdrop | `retry_backdrop_degraded_upgrades`, `u_k_includes_backdrop_targets`, `x18_backdrop_*` (X18 (1)–(5), (7)–(9) với lớp backdrop), `oom_frame_with_backdrop` (X15 (b)), `offscreen_oom_backdrop_err_budget` (X15 (c)), `offscreen_backdrop_device_lost_err` (3.8; `fix128` đã merge, PR #196) | bk10, `L-b9`, `L-b10`, `bl10`, `bl11` | M |
| **bk12** | Ngẫu nhiên: GPU ≥ 2.000 cảnh có oracle độc lập, CPU 100.000 kế hoạch (6.4) | `backdrop_random_gpu_scenes`, `backdrop_random_cpu_plan_100k` | bk11, `L-b11`, `bl12` | M |
| **bk13** | Kit đột biến PK-1..PK-36 (6.5) | (kit; kết quả trong mô tả PR) | bk12, `L-b12`, `bl13` | M |
| **bk14** | Bộ đo (7.2, 7.3; so baseline D-3 của `bk0`), nâng `MAX_TIMED_PASSES` lên 32 (Q-K11), số N-K trên home1; RTX khi có (#116) | `test_parse.py` (ràng buộc chung và theo cảnh, mỗi ô một đột biến; `test_abba_bd4_pair_accepted`, `test_abba_gl1_pair_accepted`, `test_unknown_scene_rejected`) | bk13, `L-b13`, `bl14` | M |

Tổng **15 bước**: 2 S (`bk0`, `bk2`), 13 M. Không bước L. Không bước nào công khai API (Q-K1): dừng ở bất kỳ bước nào chỉ
để lại mã `pub(crate)` có test; `Effect` công khai giữ đúng hai biến thể của WP-BLUR (bảng `table:api`, 3.1).

### 5.1 Điều kiện bắt đầu và phụ thuộc

1. **Quyết định đã ghi (xong 2026-12-21):** Q-K1..Q-K15 (8.2) có cột "Quyết định" (ngày, người quyết, lời nguyên văn).
   Chủ dự án yêu cầu PR ADR cho thay đổi hợp đồng của Q-K2 (màu), Q-K3 (kẹp), Q-K4 (biên đọc), Q-K5 (hạng), Q-K7 (bỏ chép
   vùng thu), Q-K10 (tiêu chí bộ nhớ, ADR 0019 mục 6), Q-K14 (không bỏ `R`), Q-K15 (hợp đồng MSAA). PR ADR là việc riêng
   PM giao (`docs/adr-backdrop-decisions`), **chưa** có; kế hoạch này không viết ADR. Điều kiện: bước triển khai hợp đồng
   mới **chưa triển khai trước ADR** tương ứng merge: `bk1` chờ ADR của Q-K4; `bk2` chờ Q-K2, Q-K3; `bk3` chờ Q-K5, Q-K7,
   Q-K10; `bk5` chờ Q-K14; `bk8` chờ Q-K15. Q-K13 (khung đổi cỡ) không nằm trong danh sách ADR của chủ dự án: ghi ở 3.9,
   không tự thêm vào danh sách (chờ PM/chủ dự án nếu cần sửa chữ ADR 0017 QĐ-9.2). Cập nhật 2026-12-22: PR ADR #208 ghi thêm
   Q-K13 vào ADR 0017 (`changes/ADR-QK-backdrop-contract.md`).
2. **Review và CI** của PR kế hoạch như WP-BLUR 5.1 (2)–(3).
3. **WP-BLUR có mã:** WP này dùng `Effect` (qua `EffectEntry`, 3.1: đúng dù `bk2` merge trước hay sau `bl9`; doctest
   kiểm visibility cần API công khai nên ở `bk10`), `check_chain`, `gpu/blur_plan.rs`, `gpu/effect.wgsl`, U-B, H-B, `EffectTransient`;
   không bước nào (trừ `bk1` phần lý tưởng) bắt đầu trước bước WP-BLUR tương ứng ở cột "Cần".
4. **WP-SCENE** (cửa sổ có `R`) **không** chặn `bk*`; chặn mốc M-V3 (WP-GLASS `gl7`) và bước công khai (`gl6`, đứng
   sau `gl7` theo Q-K15) (Q-K9).
5. **Đồ thị phụ thuộc và luật giao/dùng** (review Codex r7; lớp lỗi lặp r6, r7: một test, móc hay API dùng ở bước sớm hơn
   bước giao nó). Bước `Y` chỉ chắc chắn merge sau `X` khi `X` là tổ tiên của `Y`. Cạnh: cột "Cần" của mọi bảng bước
   (5; WP-GLASS A.5, B.3) cộng chuỗi tuần tự của mỗi WP (`bk1` ⇒ … ⇒ `bk14`; `gl1` ⇒ … ⇒ `gl5` ⇒ `gl7` ⇒ `gl6`; `rf1` ⇒
   … ⇒ `rf6`); bước đo `bk0`, `gl0`, `rf0` không nằm trong chuỗi; chúng giao **kết quả đo** (nhãn D-1..D-6 của `bk0`,
   D-G1..D-G3 của `gl0`, D-R1, D-R2 của `rf0` trong hàng bước; mục loại "kết quả đo" của bảng dưới) và cạnh tới bước dùng
   đi qua cột "Cần": `bk0` ⇒ `bk2` (D-2; nên `bk0` là tổ tiên của `bk2`..`bk14`), `gl0` ⇒ `gl1` (D-G1; tổ tiên của mọi
   `gl1`..`gl6`), `rf0` ⇒ `rf1` (D-R1). Review Codex r9: bản fix8 nói "bước đầu của mỗi WP là đo/dò" mà đồ thị không ép
   (`bk0` không là tổ tiên của `bk2`, `gl0` không là tổ tiên của `gl6`). `bk1` (tham chiếu CPU) không dùng kết quả đo nên
   không cần `bk0`; cái giá: `bk2`, `bk3` chờ thêm `L-b4`, `bl5` (cột "Cần" của `bk0`), `gl1` chờ `bk6`. Mô hình đòi mọi
   nhãn kết quả đo của hàng bước đo là một mục của bảng (`check_flow_text`); đột biến bỏ cạnh `bk0` ⇒ `bk2` hay `gl0` ⇒
   `gl1` làm luật giao/dùng đỏ. Bước `bl*` là tổ tiên chỉ qua
   cạnh "Cần" ghi rõ: `bk2` cần `bl3`, không cần `bl9`, nên `bk2` merge được trước `bl9`. **Luật:** mọi bước dùng một mục
   (API, móc kiểm thử, hằng, tệp thử, kết quả đo; trong test, doctest, tiêu chí hay ngân sách) có bước giao là tổ tiên hoặc chính
   nó; mục thăm dò bằng bản tạm (bước đo, không commit) ghi riêng, ngoài luật. Mô hình giữ dữ liệu (`FLOW_ITEMS`,
   `STEP_NEEDS`, `STEP_CHAINS`), sinh bảng dưới, kiểm luật (`check_flow_rules`) và so với văn bản hai chiều
   (`check_flow_text`: cột "Cần" của mọi hàng bước bằng `STEP_NEEDS`; hàng bước giao và dùng nêu mục hoặc bằng chứng;
   hàng bước nào nêu mục mà không phải bước giao, dùng hay thăm dò là lỗi). Đột biến loại *luồng*, gồm hai ca hồi quy
   của r7 (doctest đối chứng ở `bk2`; `FORCE_BACKDROP_SOLID` giao ở `bk9` mà `bk7`, `bk8` dùng), đều đỏ; trên văn bản
   trước bản sửa, kiểm này còn bắt `gl2` (doctest), `gl3` (`FORCE_BACKDROP_SOLID`) và `DENY_SCENE_R` không có bước giao.
   **Tham chiếu tự trích** (review Codex r8; lớp lỗi lặp: kiểm trên chỉ phủ mục có trong `FLOW_ITEMS` viết tay, nên `gl7`
   dùng bộ đo của `bk14` mà `bk14` không là tổ tiên của `gl7`): mô hình quét **mọi ô** của **mọi hàng bước** (nội dung,
   test, tiêu chí và ngân sách nêu trong hàng, "Cần") lấy mọi tên bước (`bk*`, `bl*`, `gl*`, `rf*`, `L-b*`) và tên mốc
   gắn bước (M-V3 = `gl7`, M-V4 = `rf6`); mỗi chỗ nêu phải là tổ tiên trong đồ thị, hoặc có miễn có lý do khoá theo đoạn
   trích (`STEP_REF_EXEMPT`: chuyển việc sang bước sau, phủ định, cổng chặn bước sau), nên chỗ nêu mới ở chỗ khác của hàng
   vẫn đỏ (`check_step_refs`). Đột biến tự động: chèn "dùng bộ đo của `X`" vào hàng của mỗi bước với mỗi `X` không phải tổ
   tiên, đều đỏ; ca hồi quy r8 (văn bản và mô hình của bản fix7) đỏ ở kiểm này trong khi kiểm giao/dùng cũ xanh. Sửa:
   `gl7` cần `bk14` (WP-GLASS A.5).

<!-- model:table flow -->
| Mục | loại | bước giao | bước dùng (bằng chứng trong hàng bước) | thăm dò bản tạm (ngoài luật) |
|---|---|---|---|---|
| `Effect` công khai (`Effect::Blur`, `with_effects` gọi từ crate ngoài) | API công khai | `bl9` | `bk10` (`effect_variants_not_public_before_gl6`), `gl5` (`effect_variants_not_public_before_gl6`), `gl6` (`effect_variants_not_public_before_gl6`), `rf2` (`effect_variants_not_public_before_gl6`) | — |
| doctest `effect_variants_not_public_before_gl6` (cặp `compile_fail`/đối chứng, 3.1) | test | `bk10` | `gl5`, `gl6`, `rf2` | — |
| `FORCE_BACKDROP_SOLID` | móc kiểm thử | `bk7` | `bk8`, `bk9`, `gl3` | — |
| `DENY_BACKDROP_BYTES` | móc kiểm thử | `bk9` | `bk10` (`DM-K`) | — |
| `DENY_SCENE_R` | móc kiểm thử | `bk5` | `bk10` (`DM-K`), `gl3` | — |
| `MAX_BACKDROPS` | hằng | `bk2` | `bk5` (`backdrop_rank_ninth_falls_back`), `bk9` (`frame_stats_nine_backdrops`), `gl6` | — |
| `EffectEntry` | API nội bộ | `bk2` | `gl2`, `gl6`, `rf2`, `rf6` | `bk0` (D-2, bản tạm), `gl0` (đo cỡ, bản tạm) |
| `BackdropFilter` | API nội bộ (`gl6` công khai) | `bk2` | `gl6` | — |
| `FrameStats::backdrops` | bộ đếm | `bk2` | `gl6` | — |
| `DisplayList::backdrop_count` | API nội bộ | `bk2` | `bk5` (`scene_reads`) | — |
| `COPY_SRC` của `TargetDesc::viewport` | cờ target | `bk4` | — | `bk0` (D-4, bản vá tạm) |
| `graphics/backdrop_ref.rs` | tệp thử | `bk1` | `bk3` (`backdrop_plan_matches_model`), `bk6` (`backdrop_gpu_in_interval_`), `gl1`, `rf3` | — |
| `gpu/backdrop_plan.rs` | tệp | `bk3` | `rf3` | — |
| `gpu/compose.wgsl` | tệp | `bk5` | `bk7` (`fs_backdrop_solid`) | — |
| bộ đo của `bk14` (7.2, 7.3) | bộ đo | `bk14` | `gl7` (`WP-BACKDROP 7.2, 7.3`) | — |
| D-1 của `bk0` (chép hộp con có `dst_origin`, đúng byte) | kết quả đo | `bk0` | `bk4` | — |
| D-2 của `bk0` (`size_of` với `Backdrop` bản tạm) | kết quả đo | `bk0` | `bk2` | — |
| D-3 của `bk0` (baseline `render`, `encode_ns` của S-BD-thẳng) | kết quả đo | `bk0` | `bk14` | — |
| D-4 của `bk0` (`COPY_SRC` của `TargetDesc::viewport`, A/B) | kết quả đo | `bk0` | `bk4` | — |
| D-5 của `bk0` (pass 4 mẫu cắt hai đoạn) | kết quả đo | `bk0` | `bk8` | — |
| D-6 của `bk0` (đối chiếu tên với mã đã merge, `device.limits()`) | kết quả đo (sửa kế hoạch trong PR của `bk0`) | `bk0` | — | — |
| D-G1 của `gl0` (băm `lowbias32` CPU = WGSL) | kết quả đo | `gl0` | `gl1`, `gl3` | — |
| D-G2 của `gl0` (`size_of` với `ColorMatrix` bản tạm) | kết quả đo | `gl0` | `gl2` | — |
| D-G3 của `gl0` (baseline S-GL4) | kết quả đo | `gl0` | `gl7` | — |
| D-R1 của `rf0` (ảnh `K_DISP`, `bevel`, `specular`) | kết quả đo | `rf0` | `rf1` | — |
| D-R2 của `rf0` (chi phí ba mẫu, chỉ tương đối) | kết quả đo (báo cáo) | `rf0` | — | — |
<!-- /model:table -->

**Tên API trong đặc tả test** (review Codex r9, CHẶN; lớp lỗi: test dùng accessor hay API chưa có ở mốc của nó, hoặc
accessor không trả loại phần tử test kiểm). Bản glassplan-fix8 đòi `effects()` của `gl2` chứa `ColorMatrix::IDENTITY`
và `effects()` của `rf2` chứa `Refraction`, mà ở hai mốc đó hai biến thể chỉ có trong `EffectEntry` (3.1); kiểm trên chỉ
xét tên bước nên không thấy. Mô hình **tự trích** cột test của mọi hàng bước (`check_test_api`): tách ô thành đặc tả
từng test (dấu phẩy ở mức ngoặc 0), lấy trong khoảng mã mọi đường dẫn `a::b`, mọi lời gọi `ident()` và `ident(..)` (có
đối số, kể cả lồng trong đối số khác, macro, `::<T>`) cùng tên hàm dựng
danh sách (`with_effects`, `with_effect_entries`). (1) Mỗi tên phải có trong bảng dưới (tên lạ là lỗi, không bỏ qua; review
Codex r10: bản fix9 chỉ thấy lời gọi không đối số, nên `nonexistent_api(42)` lọt), với bước giao là tổ tiên (hoặc
chính bước) trong đồ thị; tên loại `compile_fail` ngược lại: chỉ trong đặc tả có `compile_fail` và CHƯA giao. (2) Loại
phần tử: đặc tả dùng accessor hay hàm dựng loại `Effect` (kể cả trong tên test, vd. tên bắt đầu `with_effects_`) mà nêu
biến thể chưa vào `Effect` ở bước đó (bảng `table:api`, theo đồ thị) là lỗi; test nội bộ trước bước công khai dựng bằng
`with_effect_entries` và đọc bằng `effect_entries()`. Đột biến loại *tên API*: mỗi chỗ nêu tên API đổi thành mỗi tên
giao muộn hơn; mỗi đặc tả kiểm biến thể nội bộ đổi `effect_entries()` ⇒ `effects()`, `with_effect_entries` ⇒
`with_effects`; hai ca hồi quy r9 (đặc tả `gl2`, `rf2` của bản fix8) đỏ ở kiểm này trong khi kiểm giao/dùng và tham
chiếu của fix8 xanh; bảy dạng tên lạ chèn vào cột test của mỗi hàng, và bỏ từng đăng ký đang dùng, đều đỏ (r10). Giới hạn:
tên trần không ngoặc, không `::` (trường, biến, tên kiểu, vd. `kinds`, `Refraction`) không tự trích. Dòng `API TRONG TEST`
của A.0 báo số đặc tả, số tên đã quét và số tên lạ (phải bằng 0). Cùng cách tách đặc tả,
`check_test_names` đòi mỗi tên test (khoảng mã đầu của đặc tả) đúng một đặc tả trên mọi hàng bước, trừ doctest
`effect_variants_not_public_before_gl6` mở rộng theo mốc (miễn có lý do, vẫn một lần mỗi hàng); bản fix8 nêu
`refraction_ctor_clamps` hai lần ở `rf2` (review Codex r9, nhỏ; dòng `TÊN TEST` của A.0).

<!-- model:table test_api -->
| Tên trong đặc tả test | loại | bước giao | nguồn |
|---|---|---|---|
| `effects()` | chỉ phần tử `Effect` | `bl3` | WP-BLUR `bl3` (`pub(crate)`, công khai `bl9`); chỉ phần tử `EffectEntry::Effect(..)` |
| `with_effects` | chỉ phần tử `Effect` | `bl3` | WP-BLUR `bl3`; nhận `Effect`, bọc thành `EffectEntry::Effect` |
| `effect_entries()` | mọi phần tử (`EffectEntry`) | `bk2` | 3.1; mọi phần tử, gồm biến thể nội bộ |
| `with_effect_entries` | mọi phần tử (`EffectEntry`) | `bk2` | 3.1; cửa duy nhất vào danh sách |
| `BackdropFilter::new` | mục nội bộ | `bk2` | 3.1 (`pub(crate)` tới `gl6`) |
| `FrameStats::backdrops` | mục nội bộ | `bk2` | 3.1 (`pub(crate)` tới `gl6`) |
| `BackdropFilter::glass` | mục nội bộ | `gl2` | WP-GLASS A.3.4 |
| `ColorMatrix::IDENTITY` | mục nội bộ | `gl2` | WP-GLASS A.3.4 (`pub(crate)` tới `gl6`) |
| `ColorMatrix::brightness` | mục nội bộ | `gl2` | WP-GLASS A.3.4 |
| `ColorMatrix::grayscale` | mục nội bộ | `gl2` | WP-GLASS A.3.4 |
| `Noise::amount` | mục nội bộ | `gl2` | WP-GLASS A.3.4 |
| `Refraction::new` | mục nội bộ | `rf2` | WP-GLASS B.2 (`pub(crate)` tới `rf6`) |
| `Effect::ColorMatrix` | chỉ trong ca `compile_fail`, trước bước giao | `gl6` | ca `compile_fail` (3.1) trước `gl6` |
| `Effect::Noise` | chỉ trong ca `compile_fail`, trước bước giao | `gl6` | ca `compile_fail` (3.1) trước `gl6` |
| `Effect::Refraction` | chỉ trong ca `compile_fail`, trước bước giao | `rf6` | ca `compile_fail` (3.1) trước `rf6` |
| `Blur(..)` | mục nội bộ | `bl3` | WP-BLUR `bl3`; cách viết phần tử trong danh sách của `gl3` |
| `DropShadow(..)` | mục nội bộ | `bl3` | WP-BLUR `bl3`; cách viết phần tử trong danh sách của `gl3` |
| `ColorMatrix(..)` | mục nội bộ | `gl2` | WP-GLASS A.3.4; cách viết phần tử trong danh sách của `gl3` |
| `Noise(..)` | mục nội bộ | `gl2` | WP-GLASS A.3.4; cách viết phần tử trong danh sách của `gl3` |
| `brightness(..)` | mục nội bộ | `gl2` | `ColorMatrix::brightness` viết tắt, WP-GLASS A.3.4 |
| `then(..)` | mục nội bộ | `gl2` | `ColorMatrix::then`, WP-GLASS A.3.4 |
| `tail(..)` | ký hiệu công thức, không phải API | — | đuôi bộ lọc trong công thức ghép, WP-GLASS A.3.3 |
| `filters(..)` | ký hiệu công thức, không phải API | — | chuỗi bộ lọc trong công thức ghép, WP-GLASS A.3.3 |
| `f32::MAX` | có sẵn | — (`main`, thư viện chuẩn) | `f32` |
| `Msaa::X4` | có sẵn | — (`main`, thư viện chuẩn) | `Msaa` trên `main` |
| `clone()` | có sẵn | — (`main`, thư viện chuẩn) | `Clone` |
| `is_finite()` | có sẵn | — (`main`, thư viện chuẩn) | `f32` |
| `to_bits()` | có sẵn | — (`main`, thư viện chuẩn) | `f32` |
<!-- /model:table -->

**Bảng mở khoá** (bước WP khác merge ⇒ bước của WP này mở được; cùng nhịp "chậm hơn một bước" như WP-BLUR):

| Bước khác merge | Bước WP-BACKDROP mở được |
|---|---|
| `L-b4`, `bl5` (và `L-b0`) | `bk0` |
| `bl1` | `bk1` (phần lý tưởng `f64` làm được trước, không cần `bl1`) |
| `bl3` (và `bk0` của WP này: D-2) | `bk2` |
| `bl4` | `bk3` |
| (`L-b4` đã cần từ `bk0`) | `bk4` |
| `L-b5`, `L-b7` | `bk5` |
| `bl5` | `bk6` |
| `bl6` | `bk7` |
| `L-b6`, `bl8` | `bk8` |
| `bl7` | `bk9` |
| `L-b8`, `bl9` | `bk10` |
| `L-b9`, `L-b10`, `bl10`, `bl11` | `bk11` |
| `L-b11`, `bl12` | `bk12` |
| `L-b12`, `bl13` | `bk13` |
| `L-b13`, `bl14` | `bk14` |

Thứ tự trên làn L-DRAW (ADR 0019 mục 9): WP-LAYER → WP-BLUR → WP-BACKDROP → WP-GLASS → WP-REFRACT. WP-BACKDROP bám
WP-BLUR; nhánh song song được: `bk1` phần lý tưởng (CPU) sau khi kế hoạch duyệt.

6. **Merge `bk6`** (ADR 0019 mục 12.6): chỉ sau tag Beta, và chỉ khi đo đạt trên RTX 5060: (a) sai lệch so lý tưởng của cả hai
   định dạng target mờ, trong đó `Rgba16Float` phải trong Q4 ở opacity 0,75 và 1, và khoảng không quá 24 mã (từng pass ở opacity 1,
   cộng dồn ở opacity 0,75; 6.1); cần đo trước cặp sai số đọc, ghi của card (6.1: adapter chưa đo thì test đỏ); (b) N-K1 cho cả hiệu ứng, bằng bộ đo tạm trên nhánh của `bk6`, vì bộ đo chính thức
   tới `bk14` mới có. Không đạt (a) hoặc (b): không merge, mở lại ADR; không nới ngưỡng.

### 5.2 Giao việc

Như WP-BLUR 5.2: implementer theo SDD một bước một PR; `bk1` (tham chiếu) và `bk3` (hàm thuần) do người khác người cài
`bk6`/`bk9` viết, từ **văn bản** kế hoạch (oracle độc lập). Review: opus-review (đường GPU, hợp đồng; `ENGINE-FX-PLAN.md:281`)
cho `bk4`–`bk9`, `bk11`; sonnet-review cho phần còn lại.

## 6. Kiểm chứng

### 6.1 Dung sai và cổng (Q4, Q-B3, Q-L11)

| Cổng | Đối tượng | Tiêu chí | Ở đâu |
|---|---|---|---|
| **G-K1** | Tầng nền mờ **trước** lọc màu (`N_blur`, bước 3 của 3.6) của thuật toán `f64` P-K (CPU, không lượng tử trung gian) so lý tưởng `f64` (Gaussian rời rạc độ phân giải đầy đủ trên nền kẹp theo `read_P`, nhân cắt 6σ), mã sRGB 8 bit | Q4 nguyên văn: `d = 1` max ≤ 3; `d > 1` max ≤ 8 **và** trung bình ≤ 1 (mã) | `bk1`, CPU, CI |
| **G-K2** | Ảnh GPU (llvmpipe): ảnh cuối sau ghép ở opacity 0,75; ở opacity 1 là đầu ra của từng pass, khoảng tính từ đầu vào đọc lại từ GPU | Mọi pixel-kênh trong `[lo − 1, hi + 1]` của mô hình khoảng (làm tròn ở mỗi lần ghi target 8 bit: `R`/gốc, ghép; sai số ghi `Rgba16Float` ở `Down`, `H`, `V`, 11.4; mỗi lần đọc texel `*Srgb` sinh khoảng **giải mã** `[decode(c − δ), decode(c + δ)]` theo mã sRGB (alpha chính xác), `δ = 0,35`, `ε_q = 0,16` (số đo, 11.3); lọc màu, `tint`, công thức tính bằng **số học khoảng**: hệ số âm của ma trận bão hoà đổi đầu mút, phép chia bỏ nhân alpha lấy khoảng thương) | `bk6`, `bk7`, `bk8`, `bk12`, GPU |
| **G-K3** | Phần lọc màu và công thức (bước 4–7 của 3.6) của tham chiếu CPU so ca tính tay | Đúng tới `1e-9` (A.4) | `bk1`, CPU |
| **G-K4** | Ảnh thuật toán `f64` lượng tử của mỗi cảnh golden | sha256 ghim; đổi ⇒ PM duyệt ảnh ghi ra `target/` (không commit PNG, Q-B5) | `bk1` |
| **ĐO-K3** | Ảnh GPU so lý tưởng `f64` | **Chỉ báo số** (max, trung bình, p99, tỉ lệ pixel > 3 mã) mỗi cảnh; không cổng | `bk6`–`bk8`, PR |

- **Vì sao G-K1 đặt ở `N_blur`, không ở ảnh cuối.** Ma trận bão hoà `s = 1,8` có hàng R `(1,63, −0,57, −0,06)` (mô
  hình, khoá `sat18_rows`): sai số tuyến tính của `N_blur` khuếch đại tới tổng trị tuyệt đối hệ số của hàng trước khi
  kẹp, lớn nhất ở hàng B: 2,48 lần (hàng R 2,26, hàng G 1,46; khoá `sat18_row_abs_sums`). Q4 là tiêu chí
  của **blur**; phần lọc màu là phép tính chính xác (G-K3), không có sai số thuật toán.
- **Cảnh của cổng** (mỗi cảnh chạy σ ∈ {4, 12, 24, 48, 128} px, `s` ∈ {1; 1,8}, `b` ∈ {1; 0,6}, `tint` trong suốt và trắng
  alpha 0,12): (a) nền bàn cờ đen/trắng ô 16 px dưới bảng; (b) nền gradient tối (khả năng dải màu, bằng chứng (1) của Q10);
  (c) bảng sát mép đích (kẹp cạnh); (d) nền trong suốt một phần ở đích offscreen (X19 (c)); (e) lớp gốc có nội dung lệch
  (kiểm `read_P` trả 0); (f) **dải hẹp**: nền đục sáng biến thiên chậm, mã `(160 + x div 8, 176 + y div 8, 192, 255)` trên
  đích 128 × 96, `Ŝ` như cảnh (a). Cảnh (f) giữ G-K2 chặt khi các cảnh khác có khoảng rộng.
- **Bề rộng khoảng** (mô hình; cách chạy như `backdrop_ref/tests.rs`: σ ∈ {0, 4, 12, 24, 48, 128} px,
  bốn lọc của test đó, chấm nội dung, bo 8 px, opacity 0,75). Mỗi adapter đã đo có một cặp số riêng (11.3): llvmpipe
  `δ = 0,35`, `ε_q = 0,16`; WARP `δ = 0,001`, `ε_q = 0,35`. `backdrop_ref` (Rust) dùng đúng hai cặp này (`SrgbErrors`), test
  GPU chọn cặp theo adapter đang chạy, adapter chưa đo thì test đỏ. Hai cột đầu của bảng 8 bit chỉ báo số: tham số trước khi đo, và
  khoảng khi thay `±δ` bằng độ lệch đo được của từng mã trên llvmpipe (đã bác làm cổng, xem 11.3).
  Ngưỡng 24 mã (lớn hơn trường hợp xấu nhất 22 mã của WP-BLUR A.4) **giữ nguyên**.
- **Cổng của `bk6`** (ADR 0019 mục 12.6, trần 24 mã ở cả hai): ở **opacity 1** kiểm **từng pass** (`Down`, `H`, `V`, ghép) cho cả
  sáu cảnh, mỗi khoảng tính từ đầu vào đọc lại từ GPU; ở **opacity 0,75** kiểm khoảng **cộng dồn** cả chuỗi. Khoảng cộng dồn ở
  opacity 1 vượt trần ở cảnh (c) (11.5) nên không làm cổng.
- **Bảng khoảng cộng dồn, opacity 0,75** (khoá `interval_half_rows`), target mờ `Rgba16Float`. Sai số một lần ghi, đơn vị `2^-10`
  của giá trị: −1,02 tới +0,02 (cắt về 0) trên cả llvmpipe và WARP. Mọi cảnh đạt; cảnh (c) trên llvmpipe đúng bằng ngưỡng, không còn dư (11.4).

<!-- model:table interval_half -->
| Cảnh | cổng llvmpipe (mã) | σ px (llvmpipe) | lọc (llvmpipe) | pixel-kênh rộng hơn 24 mã (llvmpipe) | cổng WARP (mã) | σ px (WARP) | lọc (WARP) | pixel-kênh rộng hơn 24 mã (WARP) |
|---|---|---|---|---|---|---|---|---|
| a: bàn cờ | 3 | 12 | `s` 1,8 | 0 | 3 | 12 | `s` 1,8 | 0 |
| b: gradient tối | 2 | 0 | không đổi | 0 | 1 | 0 | không đổi | 0 |
| c: sát mép đích | 24 | 12 | `s` 1,8 | 0 | 14 | 12 | `s` 1,8 | 0 |
| d: nền trong suốt một phần | 2 | 0 | không đổi | 0 | 2 | 4 | không đổi | 0 |
| e: gốc lớp có nội dung lệch | 6 | 4 | `s` 1,8 | 0 | 3 | 4 | `s` 1,8 | 0 |
| f: dải hẹp | 3 | 4 | `s` 1,8 | 0 | 2 | 4 | không đổi | 0 |
<!-- /model:table -->

- **Khi mọi target mờ là 8 bit** (cách vẽ đã bỏ, giữ để so; khoá `interval_rows`): cảnh (c) không đạt trên cả hai adapter.

<!-- model:table interval -->
| Cảnh | trước khi đo (#384): `δ` = 0, `ε_q` = 0,4 (mã) | đã bác: bảng giải mã từng mã, `ε_q` = 0,16 (mã) | llvmpipe: `δ` = 0,35, `ε_q` = 0,16 (mã) | σ px (llvmpipe) | lọc (llvmpipe) | pixel-kênh rộng hơn 24 mã (llvmpipe) | WARP: `δ` = 0,001, `ε_q` = 0,35 (mã) | σ px (WARP) | lọc (WARP) | pixel-kênh rộng hơn 24 mã (WARP) |
|---|---|---|---|---|---|---|---|---|---|---|
| a: bàn cờ | 6 | 5 | 10 | 24 | `s` 1,8 | 0 | 6 | 4 | `s` 1,8 | 0 |
| b: gradient tối | 6 | 3 | 12 | 12 | `s` 1,8 | 0 | 5 | 48 | `s` 1,8 | 0 |
| c: sát mép đích | 30 | 22 | 53 | 12 | `s` 1,8 | 54 | 29 | 12 | `s` 1,8 | 1 |
| d: nền trong suốt một phần | 13 | 9 | 12 | 4 | `s` 1,8 | 0 | 13 | 4 | `s` 1,8 | 0 |
| e: gốc lớp có nội dung lệch | 20 | 12 | 19 | 12 | `s` 1,8 | 0 | 20 | 4 | không đổi | 0 |
| f: dải hẹp | 3 | 3 | 12 | 12 | `s` 1,8 | 0 | 3 | 4 | `s` 1,8 | 0 |
<!-- /model:table -->

### 6.2 Mô hình CPU tham chiếu độc lập (`graphics/backdrop_ref.rs`, `cfg(test)`)

Viết từ **văn bản** kế hoạch (3.3–3.8), không đọc mã `gpu/backdrop_plan.rs`; không gọi hàm nào của `gpu/`. Dùng lại
`layer_ref` (`L-b1`, mặt nạ SDF `f64`, lượng tử khoảng `EPS_Q`) và `blur_ref` (`bl1`) cho phần mờ.

- **(a) Lý tưởng:** nền vẽ bằng tham chiếu CPU có sẵn (`golden_cpu`, `layer_ref`); `N_blur` = Gaussian rời rạc 6σ trên
  `read_P` của nền; lọc màu, `tint`, công thức `0019:134` ở `f64`.
- **(b) Thuật toán:** đúng P-K ở `f64` (`Down` hộp trên lưới khung `8ℤ²`, nhân `⌈4σ'⌉` tính lại riêng, song tuyến ở ghép,
  `B̂` chính xác, đọc ngoài target trung gian = 0).
- **(c) Khoảng:** như (b), mỗi lần ghi target 8 bit sinh `[lo, hi]`, mỗi lần đọc texel `*Srgb` giải mã hai cận (`δ`, 6.1); lọc màu và công thức bằng số học khoảng (6.1 G-K2).
- **(d) Kế hoạch:** `Ŝ`, `A`, `G_P`, hạng, D-K, H-K (liệt kê theo thứ tự ưu tiên, không theo vòng lặp 3.8), byte P-K, byte
  uniform, `backdrops`, `effect_passes`, `passes`, `backdrop_copies`, `effects_degraded`, `effects_skipped`.

### 6.3 A/B từng byte (I-K1)

Gốc ở `bk0`. Ở `bk4`, `bk5`, `bk6`, `bk9`, `bk10`: 82 ca `rt1_ab`, mọi cảnh lớp của WP-LAYER và cảnh hiệu ứng của WP-BLUR
(không `Backdrop`) cho cùng sha256 ảnh và cùng bộ đếm tất định (danh sách trường của WP-BLUR 6.3 cộng `backdrops == 0`,
`backdrop_copies == 0`). Ca offscreen có cờ retained: đường chép `R` mới (`Copy` theo hộp) cùng byte với đường cũ.

### 6.4 Ngẫu nhiên có oracle độc lập

- **CPU, `bk3`/`bk12`:** 100.000 ca (PRNG tự viết, seed cố định): 1..12 lớp backdrop, lồng tới 3 tầng (lớp, viewport),
  hình bo góc ngẫu nhiên có cạnh lẻ pixel, σ dp ∈ [0, 64], scale ∈ {1; 1,25; 1,5; 2; 3}, clip tổ tiên, `o`, có/không nội
  dung và bộ lọc nội dung, ngân sách ngẫu nhiên, `R` có/không. So `gpu/backdrop_plan.rs` với 6.2 (d): mọi trường bằng.
- **GPU, `bk12`:** ≥ 2.000 cảnh trên hạ tầng `L-b11`, đích ≤ 256 × 256 (thời gian, N-K8). Nền: rect đục và nửa trong suốt,
  vạch 1 px, chữ (≥ 25 % ca), ≥ 30 % ca nền tối với bảng sáng. Oracle: G-K2 mọi pixel-kênh; I-K3; bộ đếm bằng 6.2 (d); chạy
  đôi cùng byte (I-K8). Ca lỗi in seed và chỉ số.

### 6.5 Kit đột biến (≥ 15; dự kiến 34)

Kỳ vọng "bắt bởi" là **dự đoán**, trừ PK-1..PK-3 và PK-8 có số tính tay (A.4, X19). Kết quả ghi trong mô tả PR `bk13`.

| # | Đột biến | Bắt bởi |
|---|---|---|
| PK-1 | Ghép blend src-over `o · (C' over (M · N))` lên `B` (công thức cũ) | `backdrop_ref_x19_hand_cases` (a)(1)–(3); A.4 ca 5 (lệch 0,02 tuyến tính mọi kênh); `backdrop_identity_keeps_pixels` trên nền alpha 0,5 |
| PK-2 | Quên `(1 − M) · B` | X19 (a)(3); `backdrop_gpu_in_interval_*` ở dải mặt nạ |
| PK-3 | `opacity` chỉ nhân `C'` | X19 (a)(3), (a)(4); `backdrop_opacity_half` |
| PK-4 | `B̂` chép lệch 1 px (`rect` dịch) | `backdrop_identity_keeps_pixels` |
| PK-5 | Lưới vùng thu neo theo hình thay khung | `backdrop_static_background_panel_moves` |
| PK-6 | `read_P` trả 0 ngoài `G_P` (thay kẹp) | `backdrop_edge_clamp_at_destination` |
| PK-7 | `read_P` kẹp vào `T_P` (thay trả 0 trong `G_P ∖ T_P`) | `backdrop_nested_root_outside_content_transparent` |
| PK-8 | Lọc màu trên premultiplied (không bỏ nhân alpha) | `backdrop_ref_filter_hand_cases` (A.4 ca 3: `brightness` 2 trên alpha 0,5 cho `(0,8, …, 0,5)` thay `(0,5, …, 0,5)`); G-K2 cảnh (d) |
| PK-9 | Lọc màu trước khi mờ | G-K2 cảnh (a) với `s = 1,8` (kẹp phi tuyến) |
| PK-10 | `tint` dưới thay trên (`N₁ over t`) | `backdrop_ref_filter_hand_cases` (A.4 ca 1) và G-K2 |
| PK-11 | `MAX_BACKDROPS` lệch một (9 chạy) | `frame_stats_nine_backdrops` |
| PK-12 | Hạng theo thứ tự pass (hậu tố) thay tiền tố | `backdrop_rank_preorder` (lớp lồng đứng trước trong list nhưng pass sau) |
| PK-13 | Khung có backdrop đi D theo chuỗi damage lớn (`Mutation::BackdropTakesDirect`, có sẵn) | `damage_backdrop_background_change_full` qua `N_LARGE_STREAK` khung |
| PK-14 | `scene_reads` luôn `false` (như hôm nay) | `backdrop_allocates_r_when_damage_off` |
| PK-15 | Backdrop lồng lùi khi không có `R` | X6 ca "ép thiếu `R`" |
| PK-16 | Lớp gốc lùi mà backdrop lồng vẫn chạy | `backdrop_parent_fallback_child_solid` |
| PK-17 | Alpha `fallback` không ép khi gán thẳng | `backdrop_fallback_alpha_forced` |
| PK-18 | Lùi cả lớp đếm 1 thay `1 + số hiệu ứng` | `backdrop_layer_fallback_counts` |
| PK-19 | H-K lùi bộ lọc nội dung trước backdrop | `backdrop_ladder_drops_backdrop_before_content` |
| PK-20 | `A` tính theo `reach` của bậc hiện tại | `backdrop_capture_stable_across_levels` |
| PK-21 | `A` không gồm lề `r` (chỉ `Ŝ`) | `backdrop_clip_cut_matches_unclipped`, G-K2 cảnh (a) ở mép bảng |
| PK-22 | `A` cắt theo clip tổ tiên trước khi nới (`(Ŝ ∩ K) ⊕ r` thay đúng, nhưng `K` thay `Ŝ`) | `backdrop_clip_cut_matches_unclipped` |
| PK-23 | Đoạn tiếp nối `Load::Clear` | `plan_split_segments_valid`; mọi test ảnh có nội dung phía sau |
| PK-24 | Attachment 4 mẫu của pass cắt `Discard` giữa đoạn | `backdrop_split_msaa_path_behind` |
| PK-25 | Màu `tint` không nhân alpha | `backdrop_ref_filter_hand_cases`, G-K2 `tint` 0,12 |
| PK-26 | `with_effect_entries` nhận `tint` NaN | `with_effect_entries_rejects_non_finite_backdrop_color` |
| PK-27 | `effective_fallback` bỏ qua `Some` | `backdrop_fallback_state` |
| PK-28 | Đích offscreen thiếu `COPY_DST` khi cờ tắt mà có backdrop | `offscreen_backdrop_without_retained_flag` (lỗi validation ⇒ đỏ) |
| PK-29 | Thang `kiểm` bỏ `R` trong khung có `scene_reads` | `backdrop_r_not_shed_in_scene_read_frame` |
| PK-30 | `U_k` không gồm target backdrop | `u_k_includes_backdrop_targets`, `x18_backdrop_*` |
| PK-31 | Quad của lệnh ghép co 0,5 px ở biên `Ŝ` (một số mẫu giữ `B` theo mẫu cũ) | `backdrop_msaa_identity_between_aa_edges` (I-K17: mẫu không đồng nhất) |
| PK-32 | Giới hạn cạnh texture so trên `A` thay target thật của bậc (`A/d` khi `d > 1`) | `backdrop_ladder_texture_limit_per_level` (ca σ 256 px lùi F3 thay chạy `k = 0`) |
| PK-33 | K-4 cull cả lớp khi `Ŝ = ∅`, bỏ bóng/mép mờ tràn vào đích (bản trước review Codex r5) | `backdrop_offscreen_shape_cases` (ca 6 ra cull), `backdrop_offscreen_shape_shadow_drawn` (bóng mất); mô hình: đột biến loại *cull* |
| PK-34 | Dải tràn ở gốc 4 mẫu ghi thay (tắt blend như lệnh ghép) thay vì blend src-over | `backdrop_msaa_spill_outside_shape` (pixel dải tràn mất nền `B₀`, ra ngoài khoảng của `(o · C') over B₀`) |
| PK-35 | Thang H-K: bước 1 chỉ `k = 0` khi `σ_b < 0,25` (bản glassplan-fix5), hoặc backdrop `σ_b ≥ 0,25` không hạ theo `k` | `backdrop_ladder_levels_split`, `refraction_ladder_step2` (bảng `table:hk_ladder` 3.8); mô hình: đột biến loại *thang* |
| PK-36 | `Effect::Backdrop` thêm vào `Effect` ở `bk2` (công khai sớm, bản fix5) hoặc `effects()` trả cả phần tử nội bộ | `effect_variants_not_public_before_gl6` (ca `compile_fail` biên dịch được), `effect_entry_projection`; mô hình: đột biến loại *API* |

### 6.6 Adapter

llvmpipe trên home1 và CI ubuntu: mọi test GPU. CI windows: WARP (D3D12, `Microsoft Basic Render Driver`), cả job `check` lẫn job `gpu`.
RTX của chủ dự án qua `gpu-run` (#116): N-K1, N-K3, ĐO-OOM. Thiếu adapter cục bộ ⇒ `SKIPPED`, không phải qua.

### 6.7 Điều kiện nghiệm thu

1. G-K1..G-K4, A/B, ngẫu nhiên CPU và GPU, kit đột biến (≥ 15 bắt; đột biến không bắt có giải thích) xanh.
2. X1 (phần backdrop), X2 (hai ca backdrop), X4 hàng `Backdrop` (F1–F6), X6, X7 (9 backdrop), X10, X12 (a)(b)(d), X13
   (phần backdrop), X15 (b)(c) với lớp backdrop, X18 ca backdrop, X19 (a)–(c).
3. ĐO-OOM có số cho backdrop hoặc ghi "không tạo được OOM thật" (không coi là đạt, PM quyết; `α` 0,75 vẫn tạm, #114).
4. N-K2, N-K3 (tất định) bằng mô hình; N-K4, N-K8 có kết luận trên home1; N-K1 có kết luận trên RTX hoặc "CHƯA ĐỦ DỮ LIỆU"
   kèm #116.
5. ĐO-K3 có bảng số. Q10 đã quyết cho target mờ của backdrop (ADR 0019 mục 12); điều kiện đo trên RTX 5060 ở 5.1 (6).

## 7. Ngân sách hiệu năng và bộ nhớ (đăng ký trước khi đo)

### 7.1 Ngân sách (số đo: chưa đo; số mô hình: tính, A.1)

| # | Hạng mục | Ngân sách / tiêu chí | Nguồn số | Đo ở đâu |
|---|---|---|---|---|
| N-K1 | GPU, S-BD4 trừ S-BD4-0 (bốn bảng 25 % màn hình, σ 24 px, **gồm** đoạn cắt, chép `B̂`, chép `R` sang đích) | ≤ 1,5 ms ở 1080p, ≤ 2,5 ms ở 1440p; phải đạt trước khi merge `bk6` (5.1 (6)) | ADR 0019 mục 6, `ENGINE-FX-PLAN.md:151` (C-K4) | RTX, chưa đo: cần RTX (#116) |
| N-K2 | Byte target backdrop cấp trong khung (`backdrop_bytes`) | **Bằng mô hình P-K** (tất định, CI; Q-K10). 1080p: S-BD4 11.893.760 B (11,34 MiB); S-GL1 scale 1: 764.992 B; S-BDFS 10.980.864 B. 1440p: S-BD4 20.424.704 B (19,48 MiB); S-BDFS 19.236.864 B. S-GL1 (đích 2560 × 1440) scale 1,5: 1.707.840 B; scale 2: 2.194.176 B | tính, A.1 | CI (bộ đếm) |
| N-K3 | Pass | **Bằng P-K:** S-BD4: `effect_passes` 12, `passes` = (S-BD4-0) + 4 đoạn + 12; `backdrop_copies` 4; `backdrops` 4. S-GL1: `effect_passes` 3, `passes` = (S-GL1-0) + 1 + 3, `backdrop_copies` 1, `backdrops` 1 | 3.4 | CI (bộ đếm) |
| N-K4 | CPU: `encode_ns` S-BD4 so S-BD4-0; µs lập kế hoạch backdrop mỗi lớp | Báo số ở `bk6`; PM chốt trần trước `bk14` (như Q-L8); không đặt số trước khi đo | — | home1, chưa đo: cần home1 |
| N-K5 | `R` (ngoài N-K2) | 1080p 8.294.400 B; 1440p 14.745.600 B (= `D` × 4; `scene_target_bytes`) | ADR 0015 QĐ-9 | CI |
| N-K6 | Lần đọc texel mỗi khung (mô hình, chỉ báo) | S-BD4 1080p 36.013.440; 1440p 58.895.616; `k = 1`: 16.779.360 / 28.547.904; S-BDFS 1080p 26.822.592 | tính, A.1 | — |
| N-K7 | Thêm so với S-BD4 khi σ ≤ 8 px (`d = 1`): S-BD4σ4 | Byte 47.616.000 B (45,41 MiB), đọc 166.348.800 (gấp 4,6 lần σ 24 px): chỉ báo; σ nhỏ trên bảng lớn là ca đắt nhất (R-K2) | tính, A.1 | RTX |
| N-K8 | Thời gian thêm vào `cargo test --workspace` (llvmpipe home1) | Báo mỗi bước GPU; PM chốt trần sau `bk7` | — | home1 |
| ĐO-OOM | Hạ `B_eff` sau OOM thật có lớp backdrop, `α` ∈ {0,5; 0,75; 0,9} | Bảng số theo ADR 8.1 (X18 ca backdrop); `α` 0,75 tạm tới lúc chủ dự án chốt (Q-B7, #114) | — | RTX, chưa đo: cần RTX (#114) |
| ĐO-K1 | WebGPU: `copy_texture_to_texture` hộp con `Rgba8UnormSrgb`/`Bgra8UnormSrgb`, `COPY_SRC` trên render target, canvas có `COPY_DST` | Bảng có/không theo trình duyệt | — | sau E-W1b |
| ĐO-K2 | Chi phí băng thông của attachment 4 mẫu `Store`/`Load` qua đoạn (Q-K8) | ms S-BD4 với `Msaa::X4` trừ `Msaa::Off`, so cùng hiệu của S-BD4-0 | — | RTX |
| ĐO-K3 | Ảnh GPU so lý tưởng (6.1) | Bảng số | — | home1 |
| ĐO-K4 | Dải màu ở cảnh gradient tối `s = 1,8` | Ảnh cho PM/chủ dự án xem (bằng chứng (1) của Q10) | — | home1 + người xem |

- **So với ADR mục 6** (C-K3): "tạm ≤ 2 MiB ngoài `R`" chỉ đúng khi target mờ là 8 bit; nay riêng target mờ của S-BD4 1080p là
  3.599.360 B; `B̂` (bắt buộc
  từ sửa 6) thêm 8.294.400 B. ADR viết "FramePlan dùng lại giữa các bảng thì đỉnh thêm một bản": V1 không dùng lại
  (C-K18, #174), nên là bốn bản. Q-K10 (chủ dự án 2026-12-21): V1 nghiệm thu bộ nhớ theo N-K2 (byte đúng mô hình, S-BD4
  1080p 11.893.760 B = 11,34 MiB ngoài `R`, số theo ADR 0019 sửa 17); 2 MiB chỉ là mốc cũ của phần blur; N-K2 không là trần mới cho mọi cảnh,
  `ResourceBudget` cứng giữ nguyên; N-K1 giữ nguyên và chỉ nghiệm thu bằng số đo RTX.
- **`B̂` chiếm phần lớn byte và không hạ được** (3.5): S-BD4 1080p 70 % ở `k = 0`, 90 % ở `k = 1`; σ nhỏ thì target mờ chiếm nhiều hơn (N-K7). Nợ NK-2: dùng chung
  `B̂` giữa các bảng (khoảng sống rời, cùng cỡ) giảm về một bản.
- Số trên llvmpipe không phải ms GPU thật; N-K1 không nghiệm thu trên home1.

### 7.2 Cảnh đo

- **S-BD4** (1920 × 1080 và 2560 × 1440, scale 1): nền đục phủ đích gồm 200 rect lưới đều nhiều màu và một dòng chữ; bốn lớp
  tấm trơn (không nội dung) hình bo góc 16 px phủ đúng bốn ô góc phần tư (`W/2 × H/2`), `Backdrop` σ 24 px, `s = 1,8`,
  `tint` trắng alpha 0,12; `o = 1`. Cờ retained bật (offscreen), nên khung đi F. Pass đo (1080p): 5 đoạn gốc + 12 pass mờ
  = 17 render pass > 16 (C-K11): cần Q-K11 trước khi đo.
- **S-BD4-0:** cùng nền, không lớp. Hiệu là chi phí backdrop (gồm `R` và chép `R`: cờ retained bật ở cả hai để `R` có mặt
  trong cả hai vế).
- **S-GL1:** một bảng 400 × 300 dp tại (100, 100) dp, `Backdrop` σ 20 dp (giá trị preset đề xuất của ADR 4.4), scale 1;
  1,5; 2. **S-GL1-0:** không bảng.
- **S-BDFS:** một tấm phủ cả đích, σ 20 px. **S-BD-thẳng** (`bk0`): S-BD4 với bốn bảng vẽ bằng `RectPrimitive` màu
  `tint` (baseline biến thiên).

### 7.3 Quy tắc đo (dùng lại WP-BLUR 7.3)

- ABBA 24 vòng, `NOISE = 0,03`, `LOAD = 1,0`, cột `tải_ngoài`; ba kết luận KHÔNG ĐẠT / ĐẠT / CHƯA ĐỦ DỮ LIỆU.
- Khoá thêm: `scene`, `backdrops`, `backdrop_copies`, `backdrop_bytes`, `effect_passes`, `effects_degraded`, `effects_skipped`,
  `gpu_passes_untimed`, `render_path`. Ràng buộc chéo chung: `gpu_passes_untimed == 0`, `effects_degraded == 0`,
  `effects_skipped == 0`, `render_path == RetainedFull` ở mọi khung đo (S-BD4-0 cũng F vì cờ bật và `a > 0`: nền được
  đánh dấu hỏng mỗi khung bằng một rect đổi màu nhỏ ở góc, cùng ở hai vế).
- Theo cảnh: S-BD4 `backdrops == 4`, `backdrop_copies == 4`, `effect_passes == 12`, `backdrop_bytes` = N-K2; S-BD4-0 cả ba
  bằng 0; S-GL1 `backdrops == 1`, `backdrop_bytes` = N-K2 theo scale.
- Test của bộ đo (`bk14`): mỗi ràng buộc một đột biến làm lượt đo bị từ chối; `test_abba_bd4_pair_accepted`,
  `test_abba_gl1_pair_accepted`, `test_unknown_scene_rejected`. Đổi quy tắc sau khi thấy số ⇒ lượt đo vô hiệu.

## 8. Rủi ro, câu hỏi, chưa kiểm, nợ

### 8.1 Rủi ro

| # | Rủi ro | Giảm |
|---|---|---|
| R-K1 | WP-LAYER/WP-BLUR đổi tên, móc, bố trí U-B khi cài (C-K23) | `bk0` D-6 và đầu mỗi bước đối chiếu; sửa kế hoạch trong cùng PR |
| R-K2 | σ nhỏ trên bảng lớn (`d = 1`) đắt: S-BD4σ4 đọc 166 M texel mỗi khung 1080p (N-K7) | Đo ở `bk14`; preset dùng σ 20 dp (`d = 4` ở scale 1); trượt thì báo, không tự đổi `d_σ` |
| R-K3 | `B̂` chiếm 70–90 % byte ở S-BD4 và không hạ được: ngân sách hẹp làm backdrop lùi đặc thay vì hạ chất lượng | Ghi trong SDK; nợ NK-2 (dùng chung `B̂`); `R` không bị bỏ trong khung backdrop (Q-K14) để không mất cả `R` |
| R-K4 | Cắt pass làm tăng render pass (S-BD4: +16 so S-BD4-0): chi phí đổi pass trên GPU tile-based (di động, web) chưa biết | Đo N-K1; số đoạn ≤ `MAX_BACKDROPS + 1` mỗi gốc |
| R-K5 | MSAA `Store`/`Load` qua đoạn tốn băng thông (Q-K8) | ĐO-K2; mặc định `Msaa::Off` nên chỉ ứng dụng bật MSAA chịu |
| R-K6 | Kẹp cạnh ở mép đích kéo màu thấy được với σ lớn (bảng sát mép) | Có tài liệu (ADR QĐ-7); M-V3 xem bằng mắt; Q-K4 |
| R-K7 | Cửa sổ chỉ có `R` khi cờ nội bộ `damage_rendering` bật (PR #454; cập nhật 2026-12-26): với cờ tắt, mọi backdrop cấp cao nhất ở cửa sổ lùi đặc | Không công khai trước khi `bb2` của `changes/WP-BACKDROP-BASIC.md` cấp `R` cho khung có backdrop kể cả khi cờ tắt |
| R-K8 | Khoảng 8 bit rộng (lọc màu khuếch đại, chia alpha) ⇒ G-K2 yếu | `bk1` báo bề rộng trước `bk6` (6.1); cảnh nền đục cho G-K2 chặt; ĐO-K3 |
| R-K9 | Băng thông chép `B̂` + `R` → đích mỗi khung ở 4K | N-K1 đo; nợ NK-5 (offscreen không cần `R`) |
| R-K10 | Lớp backdrop trong danh sách cuộn dài: `Ŝ` nhỏ nhưng nhiều lớp đủ điều kiện ⇒ hạng 9+ lùi đặc khi cuộn | `MAX_BACKDROPS` chốt sau M-V3 (Q9); hạng chỉ đếm lớp đủ điều kiện (đã cull ngoài clip) |
| R-K11 | Biến thể chưa công khai lộ ra trước `gl6` (thêm thẳng vào `Effect`), hoặc `gl6` quên chuyển một biến thể (`EffectEntry` còn biến thể riêng, API thiếu) | `EffectEntry` (3.1, C-K26); doctest `compile_fail` có cặp đối chứng mỗi bước; luật `check_api_rules` và bảng `table:api` của mô hình (đột biến *API*); `gl6` đổi ca `compile_fail` thành doctest biên dịch được |

### 8.2 Câu hỏi cho chủ dự án / PM

Mọi API công khai mới và mọi đổi hành vi nhìn thấy là câu hỏi cho **chủ dự án**; chi tiết nội bộ cho **PM**. PM đã
quyết Q-K7, Q-K8, Q-K9, Q-K11, Q-K12 ngày 2026-12-20 theo khuyến nghị (giữ nguyên). Chủ dự án quyết Q-K1..Q-K6, Q-K10,
Q-K13, Q-K14, Q-K15 ngày 2026-12-21 (review đầu `aba01adb`); cột "Quyết định" chép **nguyên văn** lời chủ dự án trong dấu
ngoặc kép, phần sau dấu ngoặc chỉ là chỗ áp trong kế hoạch. Chủ dự án yêu cầu PR ADR cho thay đổi của Q-K2, Q-K3, Q-K4,
Q-K5, Q-K7, Q-K10, Q-K14, Q-K15 và không triển khai bước có hợp đồng mới trước ADR tương ứng (5.1 (1)); PR ADR là việc
riêng PM giao, không thuộc PR kế hoạch này. Các khuyến nghị của bảng không còn mở; cột "Khuyến nghị" giữ để đọc lịch sử.

| # | Người quyết | Câu hỏi | Khuyến nghị | Hệ quả nếu theo | Hệ quả nếu không | Quyết định |
|---|---|---|---|---|---|---|
| Q-K1 | Chủ dự án | Khi nào công khai `Effect::Backdrop`, `BackdropFilter`, `MAX_BACKDROPS`, `FrameStats::backdrops` (C-K6, C-K7) | Một đợt ở WP-GLASS `gl6`, khi `noise`, `highlight`, `glass` vẽ được **và** WP-SCENE cho cửa sổ có `R` | API không hứa trường chưa vẽ (ADR mục 9); cửa sổ không thấy kính "luôn đặc" | (b) công khai cuối WP-BACKDROP: `noise`/`highlight` là trường công khai bị bỏ qua (trái mục 9), cửa sổ lùi đặc; (c) chuyển `noise`/`highlight` vào WP-BACKDROP: kéo phần thẩm mỹ (M-V3) vào đây | Chủ dự án quyết 2026-12-21: "Công khai một đợt ở gl6, sau gl5 và WP-SCENE cửa sổ." **Đổi 2026-12-26**, chủ dự án: "đồng ý, mở mờ nền cơ bản trước". Bản cơ bản (`BackdropPanel`, `BackdropFilter` không hạt, không viền sáng) công khai trước, theo `changes/WP-BACKDROP-BASIC.md`; `Effect::Backdrop`, `noise`, `highlight`, `glass` vẫn đợi `gl6` |
| Q-K2 | Chủ dự án | Màu `tint`/`fallback` không hữu hạn (C-K13) | (a) `with_effect_entries` (cửa duy nhất vào danh sách, 3.1) trả `InvalidEffect` (như Q-B15); alpha `fallback` mọi giá trị ép 1 | `==` ổn định (I-K15); lỗi thấy ở chỗ dựng | (b) kẹp NaN ⇒ 0, `±∞` ⇒ `[0, 1]` (chữ ADR 4.4): không lỗi nhưng màu tuỳ tiện | Chủ dự án quyết 2026-12-21: "A: tint bất kỳ kênh không hữu hạn, fallback RGB không hữu hạn => InvalidEffect; fallback alpha luôn chuẩn hoá 1 (kể cả NaN), không giữ alpha NaN." Cần ADR trước `bk2` |
| Q-K3 | Chủ dự án | Miền của `saturation`, `brightness` (C-K14) | NaN ⇒ 1; `< 0` ⇒ 0; trần `MAX_BACKDROP_GAIN = 4` (nội bộ, chốt sau M-V3) | Không `∞` trong shader; preset 1,8 nằm trong miền | Không trần: `+∞` ⇒ NaN trong shader; trần khác: chủ dự án đặt | Chủ dự án quyết 2026-12-21: "NaN=>1, âm=>0, +∞ kẹp trần, MAX_BACKDROP_GAIN=4 tạm; chốt sau M-V3." Cần ADR trước `bk2` |
| Q-K4 | Chủ dự án | Biên đọc của gốc (C-K12) | `read_P` của 3.3: kẹp cạnh ngoài `G_P`, trong suốt trong `G_P ∖ T_P` | Không viền tối ở mép đích; nền trong suốt thật của lớp gốc giữ đúng | (b) trong suốt ở mọi biên: viền tối khi bảng sát mép; (c) phản chiếu (mirror): không có trong ADR, thêm luật | Chủ dự án quyết 2026-12-21: "kẹp cạnh G_P; trong G_P ngoài T_P đọc 0 trong suốt." Cần ADR trước `bk1` |
| Q-K5 | Chủ dự án | Cách xếp hạng `MAX_BACKDROPS` (C-K5) | Tiền tố, lớp đủ điều kiện, trước ngân sách | Tập bị lùi không phụ thuộc ngân sách | "Chạy thật" theo chữ ADR: tập lùi đổi theo ngân sách và thứ tự pass; hạng 9 có thể chạy khi hạng 3 lùi | Chủ dự án quyết 2026-12-21: "hạng tiền tố theo thứ tự vẽ, backdrop đủ điều kiện trước ngân sách; 8 đầu có quyền thử, không nhường slot cho hạng 9 khi hạng trước lùi." Cần ADR trước `bk3` |
| Q-K6 | Chủ dự án | Lưới hạ mẫu của vùng thu neo theo khung (C-K15) | Neo khung `8ℤ²` | Nền đứng yên không "rung" khi bảng di chuyển (I-K5) | Neo theo lớp (như WP-BLUR): nền mờ đổi pha khi bảng di chuyển 1 px | Chủ dự án quyết 2026-12-21: "lưới neo khung 8Z², không neo bảng." |
| Q-K7 | PM | Bỏ chép vùng thu cho gốc không phải `R`; `B̂` luôn là hộp hình (C-K1) | Đồng ý; PR tài liệu làm rõ QĐ-5/QĐ-3 | S-BD4 bớt 3,6 MB mỗi bảng nếu gốc là lớp; một đường cho mọi gốc | Theo chữ ADR: hai đường (gốc `R` đọc thẳng, gốc lớp chép), thêm byte | PM quyết 2026-12-20: đồng ý |
| Q-K8 | PM (không đổi ảnh nếu (a)) | MSAA khi cắt pass 4 mẫu (C-K8) | (a) attachment không `TRANSIENT`, `Store`/`Load` qua đoạn, ngoại lệ K13 | Ảnh như không cắt (D-5; riêng pixel của lệnh ghép theo hợp đồng MSAA, Q-K15); thêm băng thông (ĐO-K2) | (b) ép 1 mẫu cho gốc có backdrop: path răng cưa (đổi hành vi nhìn thấy, cần chủ dự án); (c) backdrop lùi đặc khi gốc 4 mẫu (đổi hành vi) | PM quyết 2026-12-20: (a) |
| Q-K9 | PM | WP-SCENE (C-K7) | Phần offscreen/headless (`scene_reads`, `COPY_DST`) vào `bk5`; phần cửa sổ là WP-SCENE riêng, điều kiện của `gl6` và M-V3 | WP-BACKDROP không chờ cửa sổ; công khai không hứa thứ cửa sổ chưa làm | WP-SCENE trước WP-BACKDROP: chậm cả chuỗi; bỏ WP-SCENE: cửa sổ không bao giờ có kính | PM quyết 2026-12-20: phần offscreen vào `bk5`, phần cửa sổ là WP-SCENE riêng |
| Q-K10 | Chủ dự án | Tiêu chí bộ nhớ (C-K3, C-K18) | Byte cấp trong khung bằng mô hình P-K (như Q-B11, Q-L1); số ADR "≤ 2 MiB ngoài `R`" ghi để so | Tiêu chí tất định, đạt được; chênh lệch có số | Giữ "≤ 2 MiB": không đạt được khi có `B̂` (9,63 MiB ở S-BD4 1080p) | Chủ dự án quyết 2026-12-21: "chấp nhận tiêu chí byte đúng mô hình P-K cho V1 (S-BD4 1080p 10.094.080 B = 9,63 MiB ngoài R; 2 MiB chỉ là mốc cũ của phần blur). Không coi đây là trần mới cho mọi cảnh; ResourceBudget cứng giữ nguyên, N-K1 1,5 ms/1080p và 2,5 ms/1440p giữ nguyên, đo RTX mới nghiệm thu. Ghi nợ giảm B̂/tái sử dụng theo lifetime, không nới ngầm." Cần ADR trước `bk3`; nợ NK-2. Từ ADR 0019 sửa 17 số của S-BD4 1080p theo cùng mô hình là 11.893.760 B = 11,34 MiB |
| Q-K11 | PM | Nâng `MAX_TIMED_PASSES` 16 → 32 (C-K11) | Đồng ý ở `bk14`, trước khi đo | S-BD4 đo được (17 pass) | Đo cảnh ba bảng thay S-BD4: khác cảnh ADR | PM quyết 2026-12-20: đồng ý nâng lên 32 ở `bk14` |
| Q-K12 | PM | Ước lượng (kế hoạch FX: WP-SCENE + WP-BACKDROP 5 (4–8,5) ngày-agent) so 15 bước (2 S, 13 M) | PM xem lại sau `bk0` (như Q-B12) | Ước lượng theo nhịp thật | — | PM quyết 2026-12-20: xem lại sau `bk0` |
| Q-K13 | Chủ dự án | Khung đổi cỡ có backdrop (C-K20; chỉ khi cửa sổ có `R`) | Khung đổi cỡ có `scene_reads` cấp `R` cỡ mới (không đi D) | Kính không nhấp nháy về màu đặc khi kéo cửa sổ | Giữ D khi đổi cỡ: mọi bảng kính lùi đặc trong lúc kéo | Chủ dự án quyết 2026-12-21: "Có, khung resize có scene_reads thử cấp R đúng cỡ mới, nếu không đủ ngân sách lùi đúng F1; không chờ GPU. Test resize thực tế và không làm nặng #154." (3.9, C-K20) |
| Q-K14 | Chủ dự án | Khung có backdrop: cấp `R` trước khi dựng và thang `kiểm` không bỏ `R` trong khung đó (3.9) | Đồng ý; PR tài liệu ghi ngoại lệ thứ tự thang ADR 0015 QĐ-4 bước 3 cho khung có `scene_reads` | Hạng và F1 biết trước dựng; target backdrop không thắng `R` rồi lùi vô ích | Thang bỏ `R` trước hạ chất lượng (chữ ADR 0015): thiếu ngân sách thì mọi backdrop cấp cao nhất lùi đặc trước khi hạ bậc | Chủ dự án quyết 2026-12-21: "Có, ưu tiên R cho scene_reads, giữ R đã cấp trong khung, hạ bậc backdrop trước; không vượt hard cap, thiếu R thì fallback." Cần ADR trước `bk5` |
| Q-K15 | Chủ dự án | Hợp đồng MSAA của pass ghép ở gốc 4 mẫu (C-K24; ca tính tay 3.4, A.6) | (a) backdrop đọc nền đã resolve, ghi mẫu đồng nhất trong `Ŝ`; ghi rõ trong SDK | Không thêm byte, không thêm pass, đúng công thức theo pixel; hệ quả nhìn thấy giới hạn ở 3.4 (pixel có biên trước và sau backdrop cắt nhau trong `Ŝ`, lệch như target 1 mẫu, tới 0,25 ở ca A.6); I-K17 | (b) `B̂` và lệnh ghép theo từng mẫu: đúng theo mẫu nhưng `B̂` × 4 (S-BD4 1080p +24.883.200 B), attachment `SAMPLED`, tô theo mẫu, thêm pass chép; (c) bỏ `B̂`, ghép bằng hai lệnh blend cố định theo mẫu (`dst ← (1 − A) · dst` rồi `dst ← dst + S`, dạng tương đương `0019:138`): đúng theo mẫu, bớt cả byte `B̂`, nhưng trái cách thực hiện bắt buộc `0019:140` (cần sửa ADR) và thêm một lần lượng tử 8 bit (chưa kiểm) | Chủ dự án quyết 2026-12-21: "A cho V1, backdrop đọc resolve và ghi đồng nhất trong vùng ghép. Ghi rõ giới hạn mất coverage từng mẫu (ca A.6 lệch 0,25), oracle riêng cho ca này, ngoài vùng ghép vẫn byte-exact; xem ảnh tại bk8/M-V3 trước khi công khai. Nếu thấy viền không đạt thì dừng, thử phương án C riêng (hai lần blend và lượng tử) so oracle; không âm thầm nới golden. Không x4 B̂ theo mặc định." Cần ADR trước `bk8` (3.4, I-K17) |

### 8.3 Chưa kiểm

- Sai số giải mã sRGB và `ε_q` (6.1, 11.3) đã đo trên llvmpipe (home1, CI) và WARP (CI). GPU thật: chưa đo.
- `copy_texture_to_texture` hộp con, `COPY_SRC` thêm vào mô tả viewport (ảnh hưởng nén khung đệm của driver), MSAA `Store`/
  `Load` qua đoạn: suy ra từ API wgpu, chưa chạy (D-1, D-4, D-5).
- `size_of::<EffectEntry>()` khi có `BackdropFilter` (56 B tính, chưa căn theo trình biên dịch) và ảnh hưởng tới `LayerPrimitive`
  (chỗ dự trữ `effects` của `L-b2`); cận trên của bảng `table:effect_ram` (3.1) là ước theo luật bố cục giả định (thẻ 4 B,
  không niche, `Vec` 24 B), chưa đối chiếu trình biên dịch; byte do bộ cấp phát làm tròn không tính.
- Doctest `compile_fail` gắn trên mục `pub(crate)` (`EffectEntry`) được `cargo test --doc` chạy như crate ngoài (rustdoc
  thu doctest của mục riêng; lint `rustdoc::private_doc_tests` mặc định tắt) và ca đối chứng biên dịch được: kiểm ở `bk10`
  trên home1 (bước đầu đã có API công khai của `bl9`, 3.1); nếu không chạy thì báo PM trước khi đổi cách kiểm, không tự thêm phụ thuộc (vd. `trybuild`) khi chưa được
  duyệt (3.1, review Codex r6).
- Hệ số độ chói `ℓ` Rec. 709 cho bão hoà (C-K21): chưa so ảnh với trình duyệt; WP-GLASS dùng cùng hằng.
- Mọi số ms (N-K1, N-K4, N-K7, ĐO-K2): chưa có số đo nào. Riêng chuỗi `Down`/`H`/`V` đã đo trên RTX 5060 (ADR 0019 mục 12.3),
  không thay N-K1.
- Hành vi CSS `backdrop-filter` ở mép (kẹp hay phản chiếu): chưa đọc đặc tả cho WP này; Q-K4 dựa vào chữ ADR QĐ-7.
- `R` trên web (canvas `COPY_DST`) và WebGPU `copy_texture_to_texture` định dạng `*Srgb`: ĐO-K1.
- Lượt biên `content_bounds` của `L-b3` (đã merge) nhận thêm `Ŝ` của lớp con backdrop: chưa đọc chỗ chèn (`bk3`).
- Băng thông/chi phí render pass trên GPU tile-based (R-K4).
- Hợp đồng MSAA (3.4, Q-K15): "WebGPU không chép hộp con của texture nhiều mẫu" là hiểu biết của người viết, chưa đối chiếu
  đặc tả; phương án (c) của Q-K15 (hai lệnh blend cố định) chưa kiểm độ chính xác.
- Mọi tên WP-LAYER `L-b4`+ và WP-BLUR (C-K23).

### 8.4 Nợ kỹ thuật sau V1 (PM tạo issue; kế hoạch này không tạo issue)

| Khoản | Nguồn |
|---|---|
| NK-1 Vẽ một phần khung có backdrop (WP-FX-BACKDROP-PARTIAL, ADR 0015 QĐ-9 ba điều kiện) | 3.2 |
| NK-2 Dùng chung `B̂`/target mờ giữa các bảng (khoảng sống rời), giảm byte `B̂`; nợ do Q-K10 ghi: không nới tiêu chí/ngân sách ngầm thay cho việc này | C-K18, R-K3, Q-K10, #174 |
| NK-3 Target mờ cỡ tối thiểu (`H` chỉ cần `Ŝ.x × A.y`, `V` chỉ `Ŝ`) | 3.5 |
| NK-4 `MAX_TIMED_PASSES` theo cấu hình thay hằng | Q-K11 |
| NK-5 Offscreen đọc đích thẳng (thêm `SAMPLED`) thay `R` | 3.9 |
| NK-6 Cache tầng nền theo damage (ADR QĐ-4 "cần ADR hoặc WP riêng") | 3.2 |
| NK-7 Web: chạy trên trình duyệt, X15 (d)/X18 (6) cho backdrop | 3.12 |
| NK-8 Số ms RTX (N-K1, ĐO-K2), ĐO-OOM backdrop | #116, #114 |
| NK-9 PR ADR theo quyết định 8.2 (chủ dự án yêu cầu, PM giao): Q-K2, Q-K3, Q-K4, Q-K5, Q-K7 (ADR 0019 QĐ-5/QĐ-3, chép vùng thu), Q-K10 (mục 6, bộ nhớ có `B̂`), Q-K14 (ADR 0015 QĐ-4, thứ tự thang khi có `scene_reads`), Q-K15 (QĐ-3, hợp đồng MSAA của pass ghép); điều kiện bước ở 5.1 (1) | C-K1, C-K3, C-K24, Q-K2..Q-K5, Q-K7, Q-K10, Q-K14, Q-K15 |

## 9. WP sau cần gì từ WP-BACKDROP

- **WP-GLASS:** `gpu/compose.wgsl` (thêm số hạng `noise`, `highlight` ở bước 5–6 của 3.6, cùng pass ghép, không thêm
  pass), `BackdropParams` (160 B; WP-GLASS thêm số hạng glass và đuôi bộ lọc có thẻ loại, raw 540, **544 B** ≤ `SIZE`
  656, WP-GLASS A.3.3), `ℓ` dùng chung, bộ đếm, thang H-K, kit đột biến. Công khai một đợt
  (Q-K1).
- **WP-REFRACT:** `m_Δ` trong `gpu/backdrop_plan.rs` (một chỗ, `0019:346`), bước 2 của H-K, lấy mẫu `N` tại `p + Δ_c`
  trong `fs_backdrop` (thay bước 3), `read_P` cho phần vùng thu ngoài gốc, và đường thu mở rộng 3d khi σ 0 có khúc xạ
  (pass `Cap`, target `X` cỡ `A`, byte theo 3.5; C-K25).
- **WP-SCENE:** cửa sổ có `R` (chép/blit sang swapchain); khi có, `Gpu::draw` truyền `output` và mọi test `bk5`–`bk10` chạy
  thêm đường cửa sổ mức hàm.
- **WP-FXCACHE:** `C'` của lớp backdrop là phần cache được (QĐ-4); `N`, `B̂`, `out` không bao giờ.
- **E-D3b:** không đổi (khung có backdrop không đi P).

## 10. Lịch sử

| Ngày | Bản | Nội dung |
|---|---|---|
| 2026-12-20 | glassplan | Bản đầu (nhánh `docs/wp-glass-plan`), theo yêu cầu "xem lên plan cho glass" của chủ dự án. Đối chiếu mã ở `2518887`. Chưa chạy cargo; số là tính/mô hình (phụ lục A) |
| 2026-12-21 | glassplan-fix1 | Sửa theo review Codex r1: đường thu mở rộng 3d khi σ 0 có khúc xạ (3.3–3.6, 3.8, C-K25, A.5); hợp đồng MSAA của pass ghép (3.4, C-K24, I-K17, Q-K15, PK-31, A.6); mất device tách khỏi bảng lùi (3.8, 3.12, #128); sửa nhãn byte (3.5); ghi quyết định PM Q-K7, K8, K9, K11, K12; bỏ đường dẫn tuyệt đối. Chưa chạy cargo |
| 2026-12-21 | glassplan-fix2 | Ghi quyết định chủ dự án Q-K1..Q-K6, Q-K10, Q-K13, Q-K14, Q-K15 nguyên văn (8.2) và áp vào thân (3.1, 3.4, 3.5, 3.9, 5.1, 7.1, I-K17, `bk5`, `bk8`, NK-2, NK-9); bước có hợp đồng mới chờ ADR (5.1 (1)). Sửa theo review Codex r2b: ảnh DM-K so tham chiếu cùng kết cục, không P == F == D trơn (3.10, I-K11, móc `DENY_SCENE_R`); `content_term` dùng chung cho `fs_backdrop`/`fs_backdrop_solid` (3.6); cỡ `BackdropParams` sau WP-GLASS 544 B, `EffectParams` tính từ bảng U-B (3.6, mục 9); giới hạn cạnh texture theo target thật của từng bậc (3.8, 3.12, PK-32); khuếch đại bão hoà lớn nhất 2,48 (6.1). Mô hình `changes/WP-BACKDROP-model/model.py` thay phụ lục chép tay (phụ lục A), chạy trên home1. Gộp `origin/main` `1f99b1f` (#196 đã merge: 3.8, `bk11`). Chưa chạy cargo để sinh số |
| 2026-12-21 | glassplan-fix3 | Sửa theo review Codex r3: một thứ tự M-V3 (WP-GLASS `gl7`) ⇒ công khai (`gl6`) ở 3.4 điều kiện (3)–(4) của Q-K15, `bk8`, 5.1 (4); `--check` của mô hình gắn mỗi số trích vào khối của nó, mọi bản sao trong tệp phải có neo, và chạy đột biến (phụ lục A, A.0); sửa phân cách bảng 8.2 (mười hàng Q-K) và `\|` trong code span ở bảng C-K1, C-K10, mục 2 hàng Pool, 3.5 hàng `B̂`. Không đổi quyết định nào của chủ dự án. Chưa chạy cargo để sinh số |
| 2026-12-21 | glassplan-fix4 | Sửa theo review Codex r4: dải tràn vẽ bằng `fs_backdrop_solid` qua `content_term`, không blit, để đuôi bộ lọc của WP-GLASS áp cả ngoài hình (3.4 pass 5, 3.6, `bk7`, F1); mô hình: mọi kết quả có ghim hoặc miễn có lý do, bảng bố cục uniform sinh từ một bảng và so từng ô (3.6, A.2), cull khi `Ŝ = ∅` (A.1), đột biến theo loại số (phụ lục A); nguyên nhân sai số `f64` của `m = 25` (A.5). Không đổi quyết định nào của chủ dự án. Chưa chạy cargo để sinh số |
| 2026-12-21 | glassplan-fix5 | Sửa theo review Codex r5: K-4 khi `Ŝ = ∅` chỉ bỏ phần thu backdrop, cull khi biên nội dung sau hiệu ứng (`SKD_fx` của WP-BLUR) cũng rỗng, bóng/mép mờ tràn vào đích vẫn vẽ (3.7, bảng sinh `table:cull`, hạng 3.3, `bk3`, `bk7`, PK-33, A.1); I-K17 từng byte chỉ cho lớp không có nội dung tràn, dải tràn ở gốc 4 mẫu có oracle riêng qua `content_term` (3.4 Q-K15 (2), I-K17, `bk8`, PK-34, A.6); mô hình thiết kế lại sau ba vòng cùng lớp lỗi (r3, r4, r5): mọi bảng số là bảng sinh so toàn văn, quét bảng viết tay có số, đột biến theo ô, đột biến có tên r5, kiểm khoảng trắng, đầu ra không khoảng trắng cuối dòng (phụ lục A, A.0). Không đổi quyết định nào của chủ dự án. Chưa chạy cargo để sinh số |
| 2026-12-21 | glassplan-fix6 | Sửa theo review Codex r6. CHẶN: `Effect` công khai từ `bl9` nên không thêm biến thể chưa công khai vào nó; biến thể chưa công khai sống trong `EffectEntry` `pub(crate)` tới `gl6`/`rf6`, `with_effects`/`effects()` công khai giữ chữ ký (3.1, C-K26, I-K15, I-K18, `bk2`, PK-36, R-K11, 5.1 (3), bảng sinh `table:api`, luật `check_api_rules`, đột biến *API*); `Effect` đã `#[non_exhaustive]` nên chuyển vào `Effect` ở `gl6` là cộng thêm, không có câu hỏi phá API. Thang H-K: bậc backdrop `k_b` tách khỏi bậc `E*`; σ 0 có khúc xạ xét đủ `k = 0..3` cho `E*` trước khi bỏ khúc xạ (3.8, bảng sinh `table:hk_bytes`, `table:hk_ladder`, PK-35, đột biến *thang*). Ký hiệu `m_c` (chưa gồm `+1`) tách khỏi `m_Δ`; cột của `table:cull` mang tên tham số của mô hình, kiểm `check_param_names` (3.3, 3.7, A.1, đột biến *tên*). Phụ lục A: chín việc. Một câu tham chiếu chéo ở WP-BLUR 3.1. Không đổi quyết định nào của chủ dự án. Chưa chạy cargo để sinh số |
| 2026-12-21 | glassplan-fix7 | Sửa theo review Codex r7. CHẶN: doctest kiểm visibility của 3.1 cần API công khai của `bl9` mà `bk2` không cần `bl9`: chuyển sang `bk10` (đã cần `bl9`), ca của WP-GLASS `gl2` sang `gl5`; không thêm `bl9` vào "Cần" của `bk2` vì kéo cả chuỗi `bk3`..`bk9` chờ damage của WP-LAYER (3.1, 5, I-K18, 8.3). Lớp lỗi lặp (r6, r7): đồ thị phụ thuộc và luật giao/dùng có kiểm tự động, bảng sinh `table:flow` (5.1), đột biến loại *luồng*; kiểm này bắt thêm `FORCE_BACKDROP_SOLID` dùng ở WP-GLASS `gl3` trước bước giao và `DENY_SCENE_R` không có bước giao. `FORCE_BACKDROP_SOLID` giao ở `bk7` (`bk8`, `bk9`, `gl3` dùng), `DENY_SCENE_R` ở `bk5` (5, 3.8). `m_c` kẹp `PARAM_CLAMP_PX` trước khi đổi kiểu (3.3, 3.6; WP-GLASS B.2, bảng `table:refraction_margin`). Bộ nhớ danh sách hiệu ứng theo mốc: `EffectEntry`, `Effect`, `EffectList`, `LayerPrimitive`, byte cấp phát gồm bản sao `public`, cận trên và tiêu chí đăng ký trước (3.1, bảng `table:effect_ram`). Phạm vi I-K6 với bước bỏ khúc xạ (4). Bảng `table:api`: thứ tự hàng là một thứ tự merge được phép (luật mới) |
| 2026-12-21 | glassplan-fix8 | Sửa theo review Codex r8. CHẶN: `gl7` đo bằng bộ đo của `bk14` mà chỉ cần `gl5` và WP-SCENE: thêm `bk14` vào cột "Cần" của `gl7` (WP-GLASS A.5), mục bộ đo trong `table:flow` (5.1). Lớp lỗi lặp (r6, r7, r8: kiểm giao/dùng chỉ phủ mục viết tay): tham chiếu tới bước khác tự trích từ mọi ô của mọi hàng bước, mỗi chỗ nêu phải là tổ tiên hoặc có miễn có lý do khoá theo đoạn trích (5.1, `check_step_refs`, 11 miễn), đột biến tự động mọi cặp (hàng, bước không tổ tiên) và ca hồi quy r8. CHẶN: lề `m_c` kẹp `2^14` mà shader dịch mẫu tới `Δmax × scale` (đường 3b ở `d = 8` vẫn vừa giới hạn cạnh): `⌈c⌉ > PARAM_CLAMP_PX` ⇒ khúc xạ lùi (bước 2), không kẹp rồi chạy (3.3, 3.8; WP-GLASS B.2, bảng `table:refraction_margin` thêm σ > 0). NÊN SỬA: ca lề chỉ xét σ 0: vét cạn với hằng nhỏ cấu hình được và oracle độc lập sau mỗi quyết định (WP-GLASS B.2, `check_refraction_reads`), đột biến loại *khúc xạ*. Không đổi quyết định nào của chủ dự án, không thêm hành vi ngoài ADR. Chưa chạy cargo |
| 2026-12-22 | glassplan-fix9 | Sửa theo review Codex r9. CHẶN: đặc tả test của `gl2`, `rf2` (WP-GLASS) đòi `effects()` chứa `ColorMatrix::IDENTITY`, `Refraction`, mà tới `gl6`/`rf6` hai biến thể chỉ có trong `EffectEntry` (3.1): test nội bộ dựng bằng `with_effect_entries`, đọc bằng `effect_entries()`; đổi tên các test `with_effects_*` của `bk2`, `gl2`, `rf2` thành `with_effect_entries_*` (PK-26, I-K15, Q-K2, C-K13); bỏ quy ước "`effects()` nói về kiểu chưa công khai" của WP-GLASS A.3.4. Lớp lỗi: tên API trong cột test của mọi hàng bước tự trích, kiểm bước giao và loại phần tử (`check_test_api`, bảng sinh `table:test_api`, 5.1), đột biến loại *tên API* và hai ca hồi quy r9. Nên sửa: oracle khúc xạ thoát sớm (bước 2, bước 3, dịch 0) thiết kế lại theo thang, không `return` sớm (luật nguồn AST), ba đột biến mô hình và ba đột biến nguồn mới, ba phản ví dụ r9 là ca hồi quy (3.8, WP-GLASS B.2). Nên sửa: bước đo giao kết quả đo (D-1..D-6, D-G1..D-G3, D-R1, D-R2) và là tổ tiên của bước dùng: thêm `bk0` vào cột "Cần" của `bk2`, `gl0` vào của `gl1` (5.1, bảng mở khoá, `table:flow`), đột biến bỏ cạnh. Nhỏ: tên test duy nhất trên mọi hàng bước (`check_test_names`). Không đổi quyết định nào của chủ dự án. Chưa chạy cargo |
| 2026-12-22 | glassplan-fix10 | Sửa theo review Codex r10 (không còn chặn; độ mạnh của bộ kiểm mô hình, không đổi hành vi thiết kế). Nên sửa: oracle khúc xạ tính `d`, cạnh target rồi bỏ qua: so từng trường (`d`, đường, cạnh x, cạnh y, cỡ `A`) của panel đã chọn, đột biến cho từng trường ở mỗi đường có target, ca r10 `(26, 26)` ⇒ `(49, 49)` là hồi quy (3.8, WP-GLASS B.2). Nên sửa: ca lề vượt miền gán cứng "bước 2" và không gọi oracle: đường lấy từ quyết định thật, oracle chạy ở mọi ca lề, hai đột biến loại *lề*. Nhỏ: tên API trong cột test tự trích cả lời gọi có đối số và đường dẫn chữ thường, chín tên đang dùng được đăng ký, tên lạ là lỗi, giới hạn (tên trần) ghi rõ (5.1, bảng `table:test_api`). Nhỏ: `F32_MAX` một định nghĩa, luật AST cấm gán lại tên cấp mô-đun, đột biến loại *nguồn*. Số đếm của bộ kiểm ghim ở `COUNT_PINNED` kèm lý do. Không đổi quyết định nào của chủ dự án, không đổi số nào của kế hoạch. Chưa chạy cargo |
| 2026-12-22 | adr208-fix | Theo ADR 0015 sửa 16 (PR #208): giới hạn của "không bỏ `R`" (3.9, I-K13), ba test `bk5` mới, ghi chú Q-K13 ở 5.1 (1). Không đổi mô hình |
| 2026-12-24 | glass-pure | Làm `bk1`, `bk2`, `bk3` và phần thuần của lệnh ghép trước `L-b4`; thêm mục 11 (bảng bước làm được và bị chặn, kết quả, chỗ khác kế hoạch). Không đổi thiết kế |
| 2026-12-24 | glass-model | Mô hình khoảng 8 bit có sai số giải mã sRGB và cảnh dải hẹp (6.1, bảng sinh `table:interval`, 11.3). Ngưỡng 24 giữ nguyên |
| 2026-12-24 | glass-decode | Đo `δ` đủ 256 mã và `ε_q` khi ghi không trộn trên llvmpipe (#384); mô hình khoảng dùng số đo (6.1, `table:interval`, 11.3). Ngưỡng 24 giữ nguyên, cảnh (c) vẫn không đạt |
| 2026-12-25 | warp-model | Mỗi adapter đã đo một cặp `δ`, `ε_q` (llvmpipe, WARP); thêm cột WARP ở 6.1; adapter chưa đo thì test đỏ (11.3). Ngưỡng 24 giữ nguyên, cảnh (c) không đạt trên cả hai |
| 2026-12-25 | scene-c | Khảo sát cách vẽ cho cảnh (c) (#384, 11.4): target mờ `Rgba16Float` đạt ngưỡng; đề nghị sửa ADR ở `changes/ADR-BACKDROP-HALF-FLOAT.md`, chưa bật. Thiết kế và mô hình không đổi |
| 2026-12-25 | adr-hf3 | ADR 0019 sửa 17 và ADR 0015 sửa 21 được chấp nhận (chủ dự án giao Opus soát): target mờ `Rgba16Float` vào thiết kế (3.2, 3.4–3.6), mô hình byte và thang (3.5, 3.8, N-K2, N-K7), bảng cổng `table:interval_half` (6.1). `bk6` merge sau tag Beta với điều kiện đo ở 5.1 (6); cổng khoảng xem hàng dưới. A.0 là lượt chạy trước lần sửa này |
| 2026-12-25 | adr-hf4 | Cổng khoảng của `bk6` theo ADR 0019 mục 12.6: từng pass ở opacity 1 cho cả sáu cảnh, cộng dồn chỉ ở opacity 0,75 (5.1 (6), 6.1, 11.1, 11.3–11.5). Trần 24 mã không đổi |
| 2026-12-26 | glass-h4 | Siết trần ghi `Rgba16Float` của WARP theo số đo (−1,02/+0,02): cảnh (c) 14 mã (6.1). Cổng từng pass chạy trên chuỗi thật, đo opacity 1 (11.5) |
| 2026-12-26 | backdrop-h23 | Kết quả dò D-1, D-4, D-5 của `bk0` (11.6); mã của h2, h3. Không đổi thiết kế |
| 2026-12-26 | backdrop-bb1 | `bk4` rút gọn cho gốc `R` (bước `bb1` của bản mờ nền cơ bản): kế hoạch và encode cắt pass, thêm luật K16 (11.7) |
| 2026-12-26 | backdrop-bb2 | Phần `R` của `bk5` và phần cửa sổ của WP-SCENE (bước `bb2`): `R` theo khung có tấm, thả theo giờ (11.8) |
| 2026-12-26 | backdrop-bb3 | Hạng và nền đặc của `bk5` (bước `bb3`): mọi tấm có nền đặc, kể cả trong viewport (11.9) |

## 11. Kết quả thực thi

### 11.1 Bước nào làm được trước `L-b4`, bước nào bị chặn (kiểm 2026-12-24, nhánh `feat/backdrop-glass-pure`)

`L-b4` là bộ vẽ lớp, đang làm ở việc khác. Phần ADR mà `bk1`, `bk2`, `bk3` cần đã có trong cây (ADR 0019 sửa 12, ADR 0015
sửa 16, ADR 0017 cho Q-K13). Bảng của `gl*` và `rf*` ở WP-GLASS A.9; của `bl*` ở WP-BLUR 11.5.

| Bước | Trạng thái | Chặn bởi |
|---|---|---|
| `bk0` | D-1, D-4, D-5 **xong** trên llvmpipe (2026-12-26, 11.6). D-2 (cỡ kiểu) đã thay bằng test cỡ ở `bk2`. Còn D-3, D-6 | D-3 cần home1 rảnh; D-6 cần `bl5` |
| `bk1` | **Xong** (`0fd5cc78`); thêm `δ`, `ε_q` đã đo (#384) và cảnh (f) ở `8d82b873` | |
| `bk2` | **Xong** (`e43fd5b2`) | |
| `bk3` | **Xong** (`dcc62f38`) | |
| `bk4` | **Xong phần gốc `R`** (`bb1`, 11.7): cắt đoạn, chép hộp con, K8 hai hộp, ngoại lệ K13, K16. Còn: `PassGroup::Backdrop`, chép từ target của viewport hay lớp (D-4), `backdrop_nested_reads_parent_not_r` | Phần còn lại chờ backdrop lồng (`bk8`) |
| `bk5` | Phần `R` **xong** (`bb2`, 11.8), cả cửa sổ. Hạng và nền đặc **xong** (`bb3`, 11.9), không qua `fs_backdrop_solid` | Entry `fs_backdrop_solid` chưa có lệnh vẽ nào dùng; tấm đủ hạng mờ thật từ `bb5` |
| `bk6` | Phần thuần xong sớm: entry `fs_backdrop`, uniform `BackdropParams`, test cỡ uniform | `bk5`, `bl5`; cờ đọc gốc trong `effect.wgsl` cần tệp đó của `bl5`. `backdrop_ref` đã có `δ`, `ε_q` đã đo và cảnh (f). Cổng khoảng: từng pass ở opacity 1, cộng dồn chỉ ở opacity 0,75 (6.1, 11.5). Merge sau tag Beta (5.1 (6)) |
| `bk7` | Phần thuần xong sớm: `content_term` và công thức dải tràn trong shader | `bk6`, `bl6` |
| `bk8`..`bk14` | Chưa làm | Bước liền trước; đều cần đường vẽ chạy thật |

### 11.2 Đã làm

- **`bk2`:** danh sách hiệu ứng nội bộ `EffectEntry`, `BackdropFilter`.
- **`bk3`:** `gpu/backdrop_plan.rs`. Thang H-K so với liệt kê độc lập trên 20.000 ca, kế hoạch so với mô hình trên 10.000
  khung ngẫu nhiên, không ca nào lệch.
- **`bk1`:** `graphics/backdrop_ref.rs`. Cổng G-K1 đạt ở mọi cảnh khi chạy bậc đầy đủ (lệch nhiều nhất 1 mã). Bốn đột biến
  thử tay của tham chiếu đều bị bắt.
- **Lệnh ghép** (phần thuần của `bk5`, `bk6`, `bk7`): `gpu/compose.wgsl` (tên cũ `gpu/backdrop.wgsl`, đổi ở `gl3`),
  `gpu/backdrop_pass.rs`. Test chạy hai entry trên
  llvmpipe với texture dựng sẵn và so mọi pixel với công thức `f64`. Ảnh vào `Rgba32Float`: lệch nhiều nhất 1 mã. Ảnh vào
  sRGB: nhiều nhất 1 mã khi không bão hoà; khi bão hoà 1,8 có hai pixel lệch 2 mã, do sai số giải mã sRGB của adapter bị ma
  trận khuếch đại. Test chặn ca cuối này ở 2 mã, các ca khác ở 1 mã. Sáu đột biến thử tay của shader đều bị bắt.

### 11.3 Khác kế hoạch và việc cần xem

Quyết định "giữ cách vẽ 8 bit" trong mục này đã được 11.4 thay từ 2026-12-25; giữ lại làm lịch sử. "`bk6` kiểm từng pass" vẫn dùng, cho
opacity 1; ở opacity 0,75 cổng là khoảng cộng dồn (6.1, 11.5).

- **Bề rộng khoảng vượt ngưỡng 24 mã của 6.1:** rộng nhất 30 mã ở cảnh "sát mép đích", σ 12, bậc 2, bão hoà 1,8; kế đó 23
  mã (cùng cảnh, σ 4). **Quyết định:** giữ cổng G-K2 và ngưỡng 24 mã, không nới. Trước `bk6`, thêm cảnh khoảng hẹp để
  G-K2 còn chặt. Hai số này tính trước khi đo #384. Trần 30 mã của test `bk1` đã bỏ: test nay so bề rộng sáu
  cảnh với cột cổng của bảng 6.1 (cảnh (c) 53 mã, không đạt ngưỡng 24).
- **Sai số giải mã sRGB:** mô hình khoảng coi phép giải mã texture là chính xác. Số ở 11.2 cho thấy llvmpipe không hẳn vậy;
  **Quyết định:** trước `bk6`, đưa sai số này vào mô hình khoảng, rồi mới dùng G-K2 làm cổng.
- **Đã đưa vào mô hình (`model.py`, 6.1):** `δ = 0` tái hiện đúng hai số Rust đo (23 và 30 mã ở cảnh (c), khoá
  `interval_exact_decode_c`). Ngưỡng 24 mã không đạt (bảng ở 6.1); ngưỡng không đổi. Cảnh (f) dải hẹp đã đăng ký.
  `backdrop_ref` (Rust) nay có cảnh (f) và cổng theo số đo của #384; bề rộng sáu cảnh khớp mô hình Python
  dùng cùng số đo. Test `backdrop_ref_scene_c_exceeds_the_interval_limit` ghi rõ cảnh (c) vượt ngưỡng.
- **Quyết định trước `bk6`** (Opus quyết theo ủy quyền của chủ dự án, 2026-12-24): giữ ngưỡng 24 mã và cách vẽ 8 bit (chưa đủ bằng
  chứng Q10 cho `Rgba16Float`). Chỉ đo `δ` là không đủ vì `δ = 0` đã ra 30: phải đo trên llvmpipe cả `δ` (đủ 256 mã) lẫn `ε_q` lúc
  ghi `*Srgb` (`EPS_Q = 0,4` đang là số tạm). Chạy thử ở cảnh (c), `δ = 0`: `ε_q` 0,4 / 0,2 / 0,1 cho 30 / 24 / 11 mã; `ε_q` 0,2 với
  `δ` 0,05 ra 25; bỏ làm tròn ở target trung gian còn 1 mã, tức bề rộng đến từ làm tròn 8 bit dồn qua các pass.
- **Nếu đo xong vẫn > 24:** `bk6` không qua cổng bằng khoảng cộng dồn. Đọc lại target sau từng pass (`Down`, `H`, `V`, ghép) và kiểm
  từng pass với đầu vào GPU thật, vẫn ngưỡng 24 (cách này chưa chạy thử). Theo dõi ở #384.
- **Đã đo (#384, 2026-12-24)** bằng `gpu::srgb_probe_tests::srgb_errors_of_the_software_adapter` (in từng
  mã; từ 2026-12-25 chạy trong CI). Điều kiện: home1, llvmpipe Mesa 25.2.8 (LLVM 20.1.2, 256 bit), Vulkan, bản test không tối ưu, `Rgba8UnormSrgb` và
  `Bgra8UnormSrgb` (hai định dạng cho cùng số).
  - `δ` kênh màu: `textureLoad` đủ 256 mã, ghi ra `Rgba32Float`, so với công thức `f64`: từ −0,3424 (mã 30) tới +0,3206
    (mã 96). Cùng một mã ở tám vị trí và ba kênh cho cùng giá trị. Alpha: lệch dưới 0,0001 mã.
  - `ε_q` kênh màu khi ghi không trộn: 1.024 giá trị giữa mỗi hai mã kề, đọc từ texture `f32`: 0,1577; 7,3 % giá trị khác
    làm tròn đúng. Alpha: 0.
  - Đọc rồi ghi lại, không tính gì: không mã nào đổi.
- **Mô hình dùng cho llvmpipe** `δ = 0,35`, `ε_q = 0,16` (làm tròn lên). `ε_q = 0,4` cũ là số của một lần **trộn** (WP-PATH mục 10); `Down`,
  `H`, `V` và `fs_backdrop` ghi không trộn nên không dùng số đó. `fs_backdrop_solid` có trộn: `ε_q` này không áp cho nó.
  `layer_ref::EPS_Q` giữ 0,4. Cổng của `backdrop_ref` (Rust) dùng 0,35 và 0,16 (`SrgbErrors::LLVMPIPE`); chỉ
  test `backdrop_ref_scene_c_width_before_the_measurement` còn dùng 0,4, để giữ hai số trước khi đo.
- **WARP: đỏ, đã báo, đã quyết (2026-12-25, PR #430).** Đỏ: trong CI Windows, `srgb_errors_of_the_software_adapter` và
  `glass_gpu_in_interval` không qua khi WARP bị so với cặp của llvmpipe. Số đo (`Microsoft Basic Render Driver`, D3D12,
  driver 10.0.26100.33648, hai định dạng cho cùng số): `δ` kênh màu 0,00004; `ε_q` kênh màu khi ghi không trộn 0,34326
  (29.811/783.360 giá trị khác làm tròn đúng); `ε_q` alpha 0. Điểm ngoài khoảng đầu tiên lệch 1 mã (GPU 2, khoảng 1..1).
  Đây là sai số ghi thật của WARP, không phải lỗi shader hay lỗi mô hình.
  - **Đã quyết** (Opus độc lập theo ủy quyền của chủ dự án): mỗi adapter **đã đo** có một cặp riêng, WARP dùng `δ = 0,001`,
    `ε_q = 0,35`. Lý do: hai adapter sai ở hai chỗ khác nhau (llvmpipe lúc đọc, WARP lúc ghi); một cặp chung phải lấy
    0,35 cho cả hai, tức nới cổng của cả hai quá sai số thật. Ngưỡng 24 mã, Q4 = 3 và dung sai của các test không đổi.
  - Nhận diện bằng backend, loại `Cpu` và tên (`adapter_errors` trong `gpu/srgb_probe_tests.rs`): Vulkan và tên bắt đầu bằng
    `llvmpipe`; D3D12 và đúng tên `Microsoft Basic Render Driver`. Adapter khác: panic "chưa đo", kể cả khi không đặt
    `MACON_REQUIRE_GPU`. Phép dò so số đo với cặp của chính adapter đang chạy.
  - Cảnh (c) trên WARP rộng 29 mã (một pixel-kênh vượt), vẫn > 24: `bk6` kiểm từng pass trên cả hai adapter.
  - lavapipe của CI (Mesa 26.2.4, LLVM 22.1.2): `δ` 0,3424, `ε_q` 0,1587, nằm trong cặp của llvmpipe.
- **Ghi có trộn, đo cho `bl5` (#325):** `blended_store_errors_of_the_software_adapter` trộn src-over premultiplied lên target
  phẳng mã 0, 30, 96, 188 và chỉ in `MEASURED blend`. Trần đã quyết cho nền mã 0 và 255 (WP-BLUR 11.7), có test riêng canh. Số màu gộp cả sai số giải mã target. llvmpipe Mesa
  25.2.8: 0,1577 khi target là 0, lớn nhất 0,3795 (target mã 96); alpha dưới 0,0001. CI của PR #430: WARP 0,34326
  (nền 0); lavapipe 0,39209 (nền 96, không dùng ở `bl5`).
- **Kết quả trên llvmpipe: cảnh (c) còn 53 mã, vẫn > 24** (cảnh (e) từ 28 xuống 19). Theo quyết định trên, `bk6` kiểm từng pass với đầu
  vào GPU thật, ngưỡng vẫn 24.
- **Đã bác, chỉ báo số (2026-12-24, review độc lập theo ủy quyền của chủ dự án):** phép giải mã của llvmpipe lệch công thức nhưng tất định theo mã, nên có thể thay
  `±δ` bằng độ lệch đo được của từng mã (`SRGB_DECODE_MEASURED`). Khi đó cảnh (c) rộng 22 mã và mọi cảnh ≤ 24, G-K2 cộng dồn dùng
  được mà không nới ngưỡng. Đổi lại, cổng gắn với đúng phiên bản Mesa đã đo: adapter khác phải đo lại bảng trước khi so.
  Lý do bác: với `ε_q` = 0,2 (mức #325 nhận cho `bl5`, chừa chỗ cho adapter khác) cảnh (c) rộng 25 mã, vượt 24. Số 0,16 ở đây là số đo
  riêng của llvmpipe; WARP đo sau đó ra 0,34 (trên).
- `FrameStats::backdrops` dời tới bước có bộ vẽ ghi nó. `MAX_BACKDROPS` đã có ở `bk3`.
- `backdrop_cpu_images_pinned` ghim FNV-1a thay sha256: repo không có hàm băm mật mã và việc này không thêm phụ thuộc.
- Kế hoạch và tham chiếu do cùng một người viết (5.2 muốn hai người). Bù lại, ca số cố định được ghim ở test của cả hai phía.
- Lớp cha lùi vẫn không trả lại hạng của lớp con: lớp con giữ hạng nhưng lùi đặc (F5). Điều kiện đủ hạng vì vậy không phụ
  thuộc ngân sách.
- Hàm khoảng cách hộp bo góc được chép từ `rect.wgsl` vì `gpu/layer.wgsl` (`L-b5`) chưa có; một test so hai thân hàm.

### 11.4 Cách vẽ đưa cảnh (c) về trong ngưỡng (#384, nhánh `fix/backdrop-scene-c`)

- **Kết quả (mọi số ở mục này tính ở opacity 0,75):** đổi target của cả `Down`, `H`, `V` sang `Rgba16Float` thì sáu cảnh đều trong ngưỡng trên cả hai cặp hằng; cảnh
  (c) đúng bằng ngưỡng trên llvmpipe, không còn dư (WARP: 14 mã từ 2026-12-26). Ngưỡng không đổi. Đổi định dạng một hay hai pass thì không đủ.
- **Dư 0 mỏng ở sai số ghi `Rgba16Float`:** ±1 ulp với `δ` của llvmpipe ra 27 mã, ±1,1 ulp trên WARP ra 26. WARP đã đo: hai
  test mới xanh trên WARP trong CI Windows ở `53c3fd77`; số đo và cách đọc: ADR 0019 mục 12.
- **Lệch thật, không chỉ là khoảng rộng:** chạy chuỗi thật trên llvmpipe với texture dựng sẵn, target mờ 8 bit lệch lý tưởng quá
  Q4 ở cảnh (c) và (e); cùng chuỗi với `Rgba16Float` thì mọi cảnh trong Q4. Bằng chứng chính là cảnh (e): 5 mã ở `d` = 1 với lọc
  "không đổi", mô phỏng giải mã đúng vẫn 5, nên nguyên nhân là lượng tử 8 bit. Số 8 và 10 mã ở cảnh (c) là riêng của llvmpipe,
  vì nó giải mã sRGB lệch; mô phỏng giải mã đúng chỉ còn 4 mã so thuật toán `f64` (4 và 6 so lý tưởng).
- **Chấp nhận 2026-12-25: chủ dự án giao Opus soát, chấp nhận** (ADR 0019 mục 12, sửa 17; ADR 0015 sửa 21).
  `bk6` vẽ target mờ bằng `Rgba16Float`; cổng khoảng là từng pass ở opacity 1, cộng dồn ở opacity 0,75 (6.1, 11.5).
  Chưa có mã nối vào bộ vẽ; điều kiện merge ở 5.1 (6). Bảng số, các cách đã bác, giá phải trả:
  `changes/ADR-BACKDROP-HALF-FLOAT.md`.
- **Mã, chỉ test:** `Precision::Wide` và `HalfErrors` (`backdrop_ref`), `gpu/effect_draw/backdrop_tests.rs`, phép đo sai số ghi
  `Rgba16Float` (`gpu::srgb_probe_tests`). Khảo sát: `changes/WP-BACKDROP-model/survey.py`.

### 11.5 Độ dư khi target mờ là nửa số thực, và các bước còn lại (#384, 2026-12-25)

- **Phát hiện:** bề rộng khoảng ở 11.4 tính với opacity 0,75. Tấm kính opacity 1, đúng ca của `bk6`, thì cảnh (c) **vẫn vượt** ngưỡng 24 trên llvmpipe (28);
  WARP còn 17 từ khi trần ghi theo số đo (2026-12-26). Ngưỡng không đổi. Đây là độ rộng của khoảng kiểm; ảnh thật ở opacity 1 trên
  llvmpipe lệch thuật toán nhiều nhất 3 mã.
- **Cổng của `bk6`:** kiểm **từng pass** (11.3) ở opacity 1 cho cả sáu cảnh (ADR 0019 mục 12.6): khoảng của mỗi pass tính từ đầu vào đọc lại từ GPU, không quá
  24 mã. Khoảng **cộng dồn** chỉ là cổng ở opacity 0,75. Đã chạy thử trên llvmpipe với texture dựng sẵn (h4, 2026-12-26): rộng nhất 2 mã.
- Bảng số, phép đo còn thiếu và các bước triển khai: `changes/WP-BACKDROP-HALF-FLOAT-STEPS.md`.

### 11.6 Kết quả dò của `bk0`: D-1, D-4, D-5 (2026-12-26, nhánh `feat/wp-backdrop-h2-h3`)

Điều kiện: llvmpipe Mesa 25.2.8 (LLVM 20.1.2, 256 bit), Vulkan, bản test, trên cây lớp ở `aef04b39`. Mã thăm dò không commit. WARP và GPU
thật chưa dò. So D-4, D-5 với bản không vá trong cùng lượt chạy: test `offscreen::` của thư viện và `rt1_ab` (ở `Msaa::Off` và
`Msaa::X4`), 38.429 lượt vẽ, băm byte ảnh và mọi bộ đếm của `FrameWork` trừ thời gian.

- **D-1 đạt:** `copy_texture_to_texture` hộp con, chín cặp hộp (1 px, sát góc, một hàng, một cột, trọn đích, gốc lẻ), `Rgba8UnormSrgb` và `Bgra8UnormSrgb`, so cả phần đích ngoài hộp.
  18 ca, 0 byte sai.
- **D-4 đạt:** `TargetDesc::viewport` thêm `COPY_SRC`. Mọi ảnh cùng byte, mọi test trong lượt này qua. Bộ đếm chỉ khác `targets_created` ở
  hai test.
- **D-5 đạt:** mỗi lượt của pass 4 mẫu thành một đoạn riêng: `Store` attachment rồi `Load` ở đoạn sau, resolve ở mọi đoạn. 6.502
  pass bị cắt thành 74.405 đoạn; mọi ảnh cùng byte, trừ hai ảnh không so được của test `TRANSIENT` ở dưới.
- `targets_created` lệch 1 ở vài khung của hai test (D-4) và ba test (D-5) chạy bằng đồng hồ thật. Ảnh của các khung đó không đổi. Cách hiểu, chưa
  kiểm riêng: ô rảnh hết hạn theo `T_IDLE` nên số này phụ thuộc máy chạy nhanh hay chậm.
- D-5: test `x4_attachment_is_transient_only_when_it_saves_memory` đỏ khi cắt, vì nó ép cờ `TRANSIENT` và cờ đó cấm `Store`. Đúng với
  Q-K8 (a): pass bị cắt phải dùng attachment không `TRANSIENT`.
- `bk4` cần sửa hai test của sổ đang dựa vào mô tả viewport không có `COPY_SRC` (`acquire_matches_the_full_key`,
  `target_bytes_follow_size_format_and_samples`; chạy bản vá D-4 thì chỉ hai test này đỏ trong 239 test của sổ, kế hoạch, lớp, hiệu ứng). Khi thêm cờ, mô tả viewport trùng mô tả của `R`
  (`TargetDesc::scene`); sổ vẫn không trả ô bền cho `acquire`.

### 11.7 Cắt pass gốc và chép hộp con (`bb1`, 2026-12-26)

- **Kế hoạch.** Lớp bị cắt dùng biến thể riêng `PassWork::Segment { layer, first, end, continues, last }`; lớp không bị cắt vẫn là `Draw`, nên kế
  hoạch của khung không tấm giống hệt trước (khác 3.4, vốn đổi `Draw`). `FramePlan::root_cut` là đường F có danh sách chỗ cắt: đoạn, chép hộp
  của `R` ra target tạm, đoạn kế đọc bản chép, …, rồi `R` lên đích.
- **K16 (luật mới):** đoạn tiếp nối phải `Load`, cùng lớp, cùng đích, nối đúng lượt vẽ; pass khác không ghi đích đang vẽ dở; phải có đoạn cuối.
  Đoạn tiếp nối mà `Clear` (PK-23) bị từ chối ở đây. K8 kiểm hai hộp. K13 cho đoạn lưu và nạp lại attachment nhiều mẫu nếu nó không `TRANSIENT`.
- **Encode.** Buffer và bind group của lớp tạo một lần, mỗi đoạn là một render pass. `Copy` giữa hai texture đi qua `targets::copy_box`.
- **D-1 trong bộ test:** `copied_boxes_are_byte_exact` so mọi byte của đích, trong và ngoài hộp, ở `Bgra8UnormSrgb` và `Rgba8UnormSrgb`.
- **Chưa có người gọi:** `root_cut` chỉ chạy qua móc test `Gpu::test_cuts` tới `bb5`. Cắt pass 4 mẫu mới có ở mức kế hoạch; D-5 trên GPU là của `bb7`.

### 11.8 `R` theo khung có tấm (`bb2`, 2026-12-26)

- **Đếm trước.** `gpu/scene_reads.rs` duyệt danh sách bằng đúng quy tắc của đường vẽ (`nested_skipped`), chỉ khi `backdrop_count > 0`. Không
  tính: opacity 0, ngoài clip hay ngoài đích, trong viewport, lồng trong lớp. Tấm trong clip bo góc **được** tính dù lùi đặc tới `bb6`: tới
  đó `R` của nó thừa.
- **Đường đi.** Cửa sổ và offscreen có `R` khi cờ bật **hoặc** khung có tấm đọc cảnh. Khung có tấm vẽ F (cờ bật mà không gì đổi: C). Khung ngay sau
  nó, nếu cờ bật và có thay đổi, không bao giờ P: nó vẽ F, hoặc D khi đủ chuỗi khung hỏng lớn. Cờ tắt thì khung không tấm đi D ngay cả khi `R` còn giữ. Khung đổi cỡ có tấm cấp `R` ở cỡ mới (Q-K13).
- **Không thả giữa khung (Q-K14).** Ba phép nhận chỗ (bước dựng qua `Admit`, attachment nhiều mẫu, ô 3D) coi `R` là phần đang giữ. Attachment và ô 3D hạ
  mẫu. Bước dựng (kể cả ô 3D ở 1 mẫu) chỉ vừa khi thả `R` thì cả khung dựng lại một lần không có `R` (`Gpu::draw_with_scene`), rồi chờ `T_RETRY(n)` theo đồng hồ. Atlas glyph đầy ở
  offscreen dùng chung lượt dựng lại đó.
- **Sổ từ chối `R` trước khi dựng** không vào hạn chờ: khung đi D, khung sau hỏi lại.
- **Thả.** `K_SCENE` = 60 khung hoặc `T_SCENE` = 1 giây sau khung đọc cảnh cuối, mốc nào đến trước (cả hai chưa đo). Cửa sổ thả ở hẹn bảo trì,
  không xin khung; offscreen thả ở lần `render` kế. Thả xong thì cache `macon.scene_target` rời sổ, hạn mức pool viewport về như cũ. Khung
  không tấm mà vượt trần thì `R` nhường ngay.
- **Khác bảng 2.1 của bản cơ bản:** `debug_assert` "không `output` thì không `R`" giữ nguyên, vì mọi đường còn giữ `R` đều đưa `output`.
- **BB-4 chỉ kiểm gián tiếp:** test đếm mọi khung lên bề mặt bằng blit khi cờ tắt; không test nào thấy lần cấu hình lại của một bề mặt thật.
- **Review cuối sửa hai lỗi mất nội dung khi ngân sách sát:** ô 3D bị từ chối vì `R` không ghi phần thiếu nên mất ở mọi khung có tấm; atlas đầy
  ở khung offscreen không tấm tiêu mất lượt dựng lại của khung có tấm sau đó.
- **Biết trước, chưa đo:** ngân sách không bao giờ đủ cho `R` thì mỗi khung có tấm vẫn hỏi lại và thả ô rảnh của pool trước khi dựng, nên
  target của viewport được tạo lại mỗi khung. Ảnh đúng.
- **Chưa đổi:** tấm vẽ như lớp thường. Nền đặc là `bb3`, mờ là `bb5`.

### 11.9 Hạng và nền đặc (`bb3`, 2026-12-26)

- **Nền đặc là lá đầu tiên của nội dung lớp:** một hình chữ nhật bo góc, màu `effective_fallback()` (alpha ép về 1), vẽ dưới nội dung. Đường
  lớp thường nhân mặt nạ và opacity nên ra đúng `o·(C' + (1−a)·M·F)`, không thêm pass, không thêm pipeline.
- **Khác kế hoạch:** không dùng `fs_backdrop_solid`. Entry đó cần lệnh ghép riêng chỉ để ra cùng công thức. Nếu `bb5` cần chung một lệnh ghép cho
  mờ và đặc thì đổi ở đó.
- **Tấm trơn** (không nội dung) vẽ thẳng nền vào cha với hệ số `o`, không tốn target; đếm như lớp phẳng.
- **Bộ đếm.** Mọi tấm nhìn thấy cộng một `effects_skipped`, vì chưa tấm nào mờ; `backdrops` luôn 0 tới `bb5`. Tấm thứ chín trở đi cộng thêm
  `backdrop_rank_skipped` và cũng ra nền đặc.
- **Tấm trong viewport** không xếp hạng và có nền đặc. Nội dung vẽ thẳng vào viewport, opacity nhân ở
  từng lá (chỗ lá chồng nhau khác ảnh của target); có nội dung thì cộng thêm một `effects_skipped`.
- **Target của nội dung bị từ chối:** nền và nội dung vẽ thẳng vào cha với hệ số `o` ở từng lá, đếm hai `effects_skipped`. Biên của tấm luôn gồm
  hộp hình nên lớp không bao giờ phải dựng lại (L9, L10).
- **`R` vẫn cấp dù chưa ai đọc:** `bb2` đã cấp theo khung có tấm, nền đặc không cần `R`. Phần thừa này hết ở `bb5`.

## Phụ lục A. Mô hình `changes/WP-BACKDROP-model/model.py` (nguồn duy nhất của số "tính"/"mô hình")

Từ glassplan-fix2 mọi số "tính"/"mô hình" của kế hoạch này **và** của `changes/WP-GLASS.md` do một script sinh: `python3
changes/WP-BACKDROP-model/model.py` (chỉ thư viện chuẩn, không ghi tệp). Bản trước chép các đoạn Python và kết quả bằng
tay vào phụ lục; số chép tay lệch script đã lặp qua nhiều vòng review (r2b: `BackdropParams` ghi 380/384 B trong khi chính
đoạn mã cho 540/544 B), nên phụ lục không còn mã chép tay. `--check` làm chín việc:

1. **Ghim:** so mọi số ghim trong `PINNED` với kết quả mô hình.
2. **Phủ ghim** (`check_pin_coverage`, từ glassplan-fix4): **mọi** kết quả của `compute()` phải có ghim **hoặc** nằm
   trong `PIN_EXEMPT` kèm lý do (chuỗi khác rỗng), không cả hai; thêm một kết quả mới mà quên ghim là `MODEL FAIL`.
   `PIN_EXEMPT` hiện rỗng: mọi kết quả đều ghim. Bản fix3 ghi "so mọi số tính được" nhưng chỉ ghim 102 trên 120 kết quả
   (review Codex r4).
3. **Bảng sinh** (`check_tables`, glassplan-fix5): **mọi** bảng số của hai kế hoạch (bảng bố cục uniform, bảng X17 của
   WP-GLASS B.2 và các bảng số khác) là văn bản do hàm của mô hình sinh từ kết quả, đặt giữa hai dấu `<!-- model:KIND
   TÊN -->` và `<!-- /model:KIND -->` (`model.py --tables` in mọi khối để chép). `--check` so **toàn văn** khối (đầu
   bảng, mọi hàng, mọi cột) với văn bản sinh; lỗi nêu tệp:dòng, hàng, cột và hai giá trị. Mỗi khối của `GENERATED` có
   đúng một bản ở đúng tệp; khối lạ là lỗi. Ba vòng review liền (r3 chuỗi không neo, r4 offset và 18 kết quả không ghim,
   r5 cột `backdrop_read` của X17 không kiểm: đổi `reach(σ_b) + 25` thành `+ 24` vẫn qua) cùng một lớp lỗi: kiểm từng
   cột mà quên cột khác. Vì vậy bảng không còn được kiểm theo cột: cột mới của bảng sinh tự có trong văn bản so.
4. **Quét bảng viết tay** (`check_hand_tables`, glassplan-fix5): mọi bảng markdown ngoài khối mã và ngoài khối sinh mà
   có chữ số phải nằm trong `TABLE_EXEMPT` (khoá: tệp và ô đầu của hàng thân đầu) kèm lý do (bảng văn xuôi: số tính
   trong ô kiểm ở việc 5); ô **thuần số** trong bảng miễn chỉ được khớp mẫu của mục miễn (số thứ tự pass, số mục, ngày).
   Thêm một bảng số mới mà quên sinh là `MODEL FAIL`; mục miễn không còn khớp bảng nào cũng là lỗi.
5. **Số gắn neo** (`doc_spec`): mỗi mục là (tệp, neo, giá trị, `n`), neo là chuỗi khớp đúng một khối (một hàng bảng, một
   đoạn hay mục danh sách), giá trị (định dạng kiểu Việt, sinh từ kết quả mô hình) phải xuất hiện đúng `n` lần trong khối
   đó, và mọi lần xuất hiện của giá trị trong cả tệp (ngoài khối sinh, đã so ở việc 3, và ngoài khối mã chép nguyên văn
   đầu ra home1 kết thúc bằng `REMOTE_EXIT=` ở A.0, là bản ghi chứ không là số của kế hoạch) phải nằm trong vùng khớp
   của một mục có neo (không bản sao nào của một số nằm ngoài kiểm). Bản glassplan-fix2 chỉ tìm chuỗi trong cả tệp, nên sửa sai
   một bản sao (vd. hàng N-K2) vẫn qua khi số còn ở chỗ khác (review Codex r3).
6. **Chuỗi sai cũ** (`MUST_NOT_CONTAIN`) vắng.
7. **Luật không phải số** (glassplan-fix6, review Codex r6): `check_api_rules` (mốc API của 3.1: biến thể chỉ vào
   `Effect` ở bước công khai đã duyệt `bl9`, `gl6`, `rf6`, có bước nội bộ trước đó, `gl6` sau `gl5` và `gl7`, không rút lại,
   không vừa công khai vừa nội bộ, hết biến thể nội bộ sau bước cuối); `check_param_names` (cột đầu vào của bảng
   `table:cull` mang đúng tên tham số của `panel`, và tên có dấu `` ` `` là ký hiệu của bảng 3.3); glassplan-fix7 (review
   Codex r7): thứ tự hàng của bảng `table:api` là một thứ tự merge được phép; `check_flow_rules` và `check_flow_text`
   (giao/dùng, đồ thị phụ thuộc, 5.1); `check_margin_rules` (lề khúc xạ kẹp trước khi đổi kiểu, toạ độ `A` vừa `i32`,
   WP-GLASS B.2); glassplan-fix8 (review Codex r8): `check_step_refs` (tham chiếu tới bước khác tự trích từ mọi ô của
   mọi hàng bước, 5.1), `check_margin_rules` theo miền (`⌈c⌉ > 2^14` ⇒ lùi; `c ≤ m_c` khi chạy) và
   `check_refraction_reads` (vét cạn hằng nhỏ, oracle độc lập sau mỗi quyết định, WP-GLASS B.2); glassplan-fix9 (review
   Codex r9): `check_test_api` (tên API trong cột test của mọi hàng bước tự trích, bước giao và loại phần tử, 5.1),
   `check_test_names` (tên test duy nhất trên mọi hàng bước, 5.1), oracle khúc xạ theo thang không thoát sớm và luật
   nguồn `oracle_source_fails` (WP-GLASS B.2); glassplan-fix10 (review Codex r10): oracle so từng trường của panel đã chọn và
   chạy cả ở ca lề vượt miền, `check_test_api` báo tên lạ kể cả lời gọi có đối số, `duplicate_name_fails` (AST: mỗi tên cấp
   mô-đun của `model.py` gán một lần), số đếm của bộ kiểm ghim ở `COUNT_PINNED` kèm lý do.
8. **Khoảng trắng** (`check_whitespace`, glassplan-fix5) trên hai kế hoạch và `model.py`: không khoảng trắng cuối dòng,
   không dấu cách trước tab, không dòng trống cuối tệp (như `git diff --check`). Mô hình in qua `out` bỏ khoảng trắng
   cuối dòng, nên đầu ra chép nguyên văn ở A.0 sạch (review Codex r5: bốn dòng thừa khoảng trắng). Quy trình vẫn chạy
   `git diff --check origin/main...HEAD` trước commit cuối (kiểm cả tệp khác).
9. **Đột biến** trong bộ nhớ, không ghi tệp; mọi đột biến phải làm việc (1)–(8) đỏ, một đột biến sống là `MODEL FAIL`:
   (a) với mỗi mục số gắn neo, đổi chữ số đầu của từng cụm chữ số trong mỗi lần giá trị xuất hiện ở khối của neo; (b)
   đột biến văn bản có tên của review Codex r3 (N-K2 `11.893.760 B (11,34 MiB)` sửa thành `1 B (0 MiB)` chỉ ở hàng
   N-K2), r4 (`tail.params` 208 ⇒ 209 trong bảng `BackdropParamsGlass`), r5 (`reach(σ_b) + 25` ⇒ `+ 24` ở hàng (2)
   của bảng X17) và r7 (doctest visibility trả về hàng `bk2`; cột "Cần" của `bk2` thêm `bl9`); (c) đổi từng số ghim; (d) **theo ô bảng sinh**: mỗi ô có chữ số của mỗi bảng sinh đổi chữ số đầu, số
   bị bắt phải bằng số ô (dòng `ĐỘT BIẾN theo ô bảng sinh` của A.0); (e) **theo loại**: *offset* (mô hình bỏ căn
   align; đổi chỗ hai trường cùng cỡ, raw và cỡ không đổi), *cỡ* (cỡ struct không làm tròn; `FilterTail.params` 21 ô;
   `w_rows` 4 hàng), *tổng* (tổng byte bỏ `B̂`, bỏ `X` của 3d, đếm một target mức thay hai; cộng các ô bỏ ô cuối),
   *diện tích* (giao rỗng không xử lý, `Ŝ` không cắt theo đích, `align8` làm tròn vào trong, `A` bỏ lề khúc xạ),
   *bảng* (hàm sinh bảng X17 lệch lề `backdrop_read` 1), *then* (`then` bằng `f32`, không kẹp kết quả, chuẩn hoá dấu
   trước khi ép `f32`, hàm chuẩn hoá giữ `−0`), *tên* (cột cull ghi `m_Δ` cho `m_c`, tham số tên cũ `m_refr`, `m_Δ` không
   cộng `+1` ở σ 0), *thang* (bước 1 chỉ `k = 0` khi σ 0 có khúc xạ, bước 1 chỉ `k = 0` với mọi σ, backdrop σ > 0 không
   hạ theo `k`), *API* (`Effect::Backdrop` công khai ở `bk2`, có hay không bước nội bộ; `ColorMatrix`, `Noise` công khai
   ở `gl2`; `Refraction` công khai ở `gl6`; `FrameStats::backdrops` công khai ở `bk2`; `gl6` trước `gl7`), *luồng* (hai
   ca hồi quy r7: doctest đối chứng ở `bk2`, `FORCE_BACKDROP_SOLID` giao ở `bk9`; doctest mở rộng ở `gl2`; đổi bước giao
   `MAX_BACKDROPS`; đổi bước dùng `DENY_SCENE_R`; bỏ chuỗi tuần tự của WP-BACKDROP; cột "Cần" của `bk2` lệch văn bản;
   bảng api xếp `bk3` trước `bk2`; r9: bỏ cạnh `bk0` ⇒ `bk2`, bỏ cạnh `gl0` ⇒ `gl1`, luật giao/dùng đỏ ở mục kết quả
   đo), *tham chiếu* (chèn "dùng bộ đo của `X`" vào hàng của mỗi bước với mỗi `X` không
   phải tổ tiên; ca hồi quy r8 đỏ ở kiểm này khi kiểm giao/dùng cũ xanh; miễn không lý do; miễn thừa cho tổ tiên), *tên
   API* (mỗi chỗ nêu tên API trong cột test đổi thành mỗi tên giao muộn hơn; `effect_entries()` ⇒ `effects()` và
   `with_effect_entries` ⇒ `with_effects` ở mỗi đặc tả kiểm biến thể nội bộ; hai ca hồi quy r9 đỏ khi kiểm giao/dùng và
   tham chiếu của fix8 xanh; r10: tên lạ ở mỗi hàng, bỏ từng đăng ký, `nonexistent_api(42)` lọt qua biểu thức của fix9),
   *tên test* (mỗi tên test chép thêm vào chính hàng và vào hàng kế tiếp; hồi quy r9 hàng
   `rf2` của fix8; miễn không lý do), *lề*
   (bỏ kiểm: chỉ `as i32` bão hoà; bỏ lùi: kẹp ở `2^14` rồi chạy; kẹp vào `i32::MAX`; r10: ngoài miền ⇒ bước 3 thay bước 2,
   ở một ca và ở mọi ca), *khúc xạ* (trên vét cạn: bỏ lùi,
   đỏ riêng ở ca r8; bỏ kẹp lề; shader bỏ kẹp `Δ_c`; bỏ kiểm cạnh ở đường 3b; bỏ `+1` song tuyến; luôn lùi; r9: bỏ kiểm
   cạnh ở bước 2, bỏ backdrop quá sớm, dịch 0 ⇒ bước 1 không kiểm cạnh, hai đột biến bỏ kiểm cạnh xanh với oracle fix8;
   ba phản ví dụ r9 là ca hồi quy; đột biến nguồn: oracle thoát sớm khi dịch 0, `ladder_valid` trả sớm, oracle không đánh giá thang;
   r10: từng trường của panel ở mỗi đường, oracle bỏ so trường), *nguồn* (r10: hằng, hằng trong bộ gán, hàm cấp mô-đun gán
   hai lần), *RAM* (bỏ bản sao
   `public`), *phủ ghim* (bỏ từng ghim, thêm một kết quả không ghim, miễn
   không lý do), *quét* (bảng số mới viết tay, bỏ một mục miễn, miễn không lý do, ô thuần số trong bảng miễn, khoảng
   trắng cuối dòng). Dòng `ĐỘT BIẾN theo loại` của A.0 báo số bị bắt mỗi loại.

Đổi một số: sửa mô hình, `PINNED`, `doc_spec` (hoặc bảng `STRUCTS`, hàm sinh bảng rồi chép lại khối bằng `--tables`) và
văn bản trong **cùng** commit, chạy lại `--check`. Văn bản dẫn số bằng tên khoá (vd. "khoá `backdrop_params_glass`").

### A.0 Kết quả chạy trên home1 (nguyên văn)

Lệnh: `bash remote-check.sh <worktree> glassfix10-c "set -o pipefail && python3 --version && python3
changes/WP-BACKDROP-model/model.py --check"` trên home1, 2026-12-22, cây làm việc ở `c3e7f55` (glassplan-fix10, trước
khi chép khối này; lượt `glassfix10-a` trước đó đỏ như dự kiến: bảng `table:test_api` chưa chép vào kế hoạch và bốn số
đếm của `COUNT_PINNED` chưa đo; không đột biến nào sống). Dòng đầu do `python3 --version` in; dòng cuối do
`remote-check.sh` in. Các dòng `KHÚC XẠ vét cạn`, `THAM CHIẾU bước tự trích`, `API TRONG TEST tự trích`, `TÊN TEST` và
`KẾT QUẢ ĐO` báo số trạng thái của vét cạn khúc xạ, số chỗ nêu bước, số đặc tả test, số tên API và tên lạ, số tên test,
số kết quả đo đã quét (glassplan-fix8 tới glassplan-fix10). Các dòng `ĐỘT BIẾN …` trước `MODEL OK` là đột biến (phụ lục
A, việc 9): năm đột biến văn bản có tên (r3, r4, r5 và hai của r7), bốn mươi sáu đột biến mô hình theo loại, đột biến
PG-22 ở ca `2^64 × 2^64`, năm đột biến quét, hai đột biến bỏ cạnh đo của loại *luồng*, ca hồi quy r8 của loại *tham
chiếu*, hai ca hồi quy r9 và một ca r10 của loại *tên API*, ca hồi quy r9 của loại *tên test*, mười lăm dòng loại *khúc
xạ* của fix9 (chín đột biến quyết định, ba ca hồi quy r9, ba đột biến nguồn), hai đột biến loại *lề* của r10, mười bảy
dòng loại *khúc xạ* của r10 (mười sáu đột biến trường, một đột biến nguồn), ba đột biến loại *nguồn*, rồi ba dòng tổng
(dòng `theo ô bảng sinh`: số bị bắt / số ô có chữ số của mỗi bảng sinh; loại *tham chiếu* và *tên API* gồm cả các đột
biến tự động). Dòng `SỐ ĐẾM bộ kiểm` so với `COUNT_PINNED` của mô hình, nơi ghi lý do mỗi số đổi ở fix10.

```
Python 3.10.12
sbd4_1080_k0_total = 10094080
sbd4_1080_k0_reads = 36013440
sbd4_1080_k0_panel = (4, 107, (1184, 760), (296, 190), 449920, 2073600)
sbd4_1080_k0_lvl_sum = 1799680
sbd4_1080_k0_bhat_sum = 8294400
sbd4_1080_k0_effect_passes = 12
sbd4_1080_k0_capture_copy_per_panel = 3599360
sbd4_1080_k1_total = 8744320
sbd4_1080_k1_reads = 16779360
sbd4_1080_k2_total = 8744320
sbd4_1080_k2_reads = 16779360
sbd4_1080_k3_total = 8744320
sbd4_1080_k3_reads = 16779360
sbd4_1440_k0_total = 17585152
sbd4_1440_k0_reads = 58895616
sbd4_1440_k0_panel = (4, 107, (1504, 944), (376, 236), 709888, 3686400)
sbd4_1440_k0_lvl_sum = 2839552
sbd4_1440_k0_bhat_sum = 14745600
sbd4_1440_k0_effect_passes = 12
sbd4_1440_k0_capture_copy_per_panel = 5679104
sbd4_1440_k1_total = 15455488
sbd4_1440_k1_reads = 28547904
sbd4_1440_k2_total = 15455488
sbd4_1440_k2_reads = 28547904
sbd4_1440_k3_total = 15455488
sbd4_1440_k3_reads = 28547904
sbd4_1080_mib = 9.63
sbd4_1440_mib = 16.77
sbd4_1080_bhat_share_k0_pct = 82
sbd4_1080_bhat_share_k1_pct = 95
sbd4_1080_lvl_mib = 1.72
sbd4_render_passes = 17
sbd4_extra_passes = 16
sbd4_capture_copy_mb = 3.6
sbd4_1080_bhat_per_sample = 33177600
sbd4_1080_bhat_per_sample_extra = 24883200
msaa_resolve_before = 0.5
msaa_with_backdrop = 0.75
msaa_without_backdrop = 1.0
msaa_spill_case = ((0.65, 0.65, 0.65, 1.0), (0.65, 0.65, 0.65, 1.0), True)
r_1080 = 8294400
r_1440 = 14745600
sgl1_s1_total = 622496
sgl1_s1_panel = (4, 91, (584, 488), 142496, 480000, 3)
sgl1_s1.5_total = 1393920
sgl1_s1.5_panel = (4, 131, (872, 720), 313920, 1080000, 3)
sgl1_s2_total = 2057088
sgl1_s2_panel = (8, 171, (1152, 952), 137088, 1920000, 3)
sbdfs_1080_total = 9637632
sbdfs_1080_reads = 26822592
sbdfs_1440_total = 16991232
sbdfs_1440_reads = 45940992
sbd4s4_total = 27955200
sbd4s4_mib = 26.66
sbd4s4_reads = 166348800
sbd4s4_reads_ratio = 4.6
sigma0_quadrant_total = 2073600
ladder_r = 107
ladder_A_box = (-112, -112, 368, 368)
ladder_A = (480, 480)
ladder_bhat = 262144
ladder_lvl = (115200, 28800, 28800, 28800)
ladder_total = (377344, 290944, 290944, 290944)
ladder_d = (4, 8, 8, 8)
ladder_uniform = 3072
toolarge_s4 = ((0, 1, 8256, 8256, False), (1, 2, 8256, 4128, True), (2, 4, 8256, 2064, True), (3, 8, 8256, 1032, True))
toolarge_s256 = ((0, 8, 10272, 1284, True), (1, 8, 10272, 1284, True), (2, 8, 10272, 1284, True), (3, 8, 10272, 1284, True))
reach_256 = 1035
effect_params = (612, 624, 768)
effect_params_backdrop = (656, 656, 768)
backdrop_params = (148, 160, 256)
backdrop_params_glass = (540, 544, 768)
compose_params = (412, 416, 512)
single_filter_params = (164, 176, 256)
ub_slot_stride = 768
filter_tail = (352, 352)
cull_cases = (('ngoài đích, σ 0', 'cull', 0, 0, 0, 0, 0, 0), ('ngoài đích, σ 24', 'cull', 0, 0, 0, 0, 0, 0), ('ngoài đích, σ 0, m_c 16', 'cull', 0, 0, 0, 0, 0, 0), ('toạ độ âm', 'cull', 0, 0, 0, 0, 0, 0), ('rộng 0', 'cull', 0, 0, 0, 0, 0, 0), ('hình ngoài đích 5 px, bóng dời 12 px vào đích', 'tràn', 0, 0, 0, 0, 0, 280), ('hình ngoài đích 5 px, bóng dời 12 px ra xa', 'cull', 0, 0, 0, 0, 0, 0))
backdrop_filter_bytes = 56
color_matrix_bytes = 80
filter_case1 = (0.704936, 0.308936, 0.12, 1.0)
filter_case2 = (0.13294, 0.04294, 0.0, 0.2)
filter_case3 = (0.5, 0.5, 0.5, 0.5)
filter_case1_blue_before_clamp = -0.0103
compose_case4 = (0.363117, 0.163617, 0.14, 0.625)
compose_case4_old = (0.363117, 0.163617, 0.14, 0.625)
compose_case5 = (0.291617, 0.130367, 0.125, 0.525)
compose_case5_old = (0.311617, 0.150367, 0.145, 0.565)
sat18_rows = ((1.62992, -0.57216, -0.05776), (-0.17008, 1.22784, -0.05776), (-0.17008, -0.57216, 1.74224))
sat18_row_abs_sums = (2.26, 1.46, 2.48)
noise_mean = -2.9802322387695312e-08
noise_mean_below_bound = True
noise_003_linear = 0.015
noise_003_linear_code_amplitude = 3.8
noise_003_srgb_steps = ((0, 33, 0), (32, 16, 32), (64, 9, 10), (128, 4, 4), (192, 2, 2), (255, 0, 2))
noise_003_srgb_max = (33, 0)
noise_003_srgb_min = (2, 190)
noise_003_case_9_8 = 32
tail_hashes = ((8, 8, 2351804864, 1419336289), (9, 8, 4197016453, 3030610178), (10, 8, 400712650, 2937866286), (11, 8, 371428690, 3572801512))
tail_codes = (('T1 [Noise(1), CM, Noise(2)]', (155, 204, 168, 181)), ('T2 [CM, Noise(1), Noise(2)]', (157, 223, 146, 161)), ('T3 [Noise(1), CM, Noise(1)]', (176, 223, 87, 84)))
tail_min_pair_gap_codes = 22
mask_order_case = (0.5, (0.3, 0.15, 0.05, 0.5), (0.225, 0.1125, 0.0375, 0.375))
strip_tail_case = ((0.2, 0.2, 0.7, 1.0), (0.4, 0.4, 0.9, 1.0))
cm_overflow_exact = 0
cm_overflow_raw = ('inf', 'nan')
cm_overflow_normalized_row = ('1.8446744073709552e+19', '1.8446744073709552e+19', '-1.8446744073709552e+19', '-1.8446744073709552e+19', '0.0')
cm_overflow_normalized = ('0.0', '0.0')
cm_coeff_max_is_f32 = True
cm_then_cases = (('3.402823669209385e+38', '1.8446744073709552e+19', 'inf', '1.0', True, '5F800000', '5F800000'), ('1.361129467683754e+39', '1.8446744073709552e+19', 'inf', '1.0', True, '5F800000', '5F800000'), ('0.0', '0.0', 'nan', '1.0', True, '00000000', '00000000'), ('7.378697629483821e+19', '1.8446744073709552e+19', '7.378697629483821e+19', '1.8446744073709552e+19', True, '5F800000', '5F800000'), ('-7.006492321624085e-46', '0.0', '0.0', '0.0', True, '00000000', '80000000'))
cm_then_identity_bitwise = (6, True)
cm_bound_worst_log2 = 74.0
f32_max_log2 = 128.0
cm_safe_c_log2 = 61
x17 = (('1', '8.0', '16.0', 16, 16, 16, 16, 16), ('2', '12.000000000000002', '24.000000000000004', 25, 24, 24, 24, 24), ('3', '10.000000000000002', '20.000000000000004', 21, 20, 20, 20, 20), ('4', '64.0', '64.0', 64, 64, 64, 64, 64), ('5', '64.0', '64.0', 64, 64, 64, 64, 64), ('6', '0.0', '0.0', 0, 0, 0, 0, 0), ('7', '4.962406015037595', '7.443609022556393', 8, 7, 7, 8, 8), ('8', '8.0', '16.0', 17, 16, 16, 16, 16))
x17_case2_factors = ('0.33333333333333337', '36.0', '12.0')
rounding_rule_inputs = ((16.0, 16), (24.000000000000004, 25), (20.000000000000004, 21), (7.443609022556393, 8), (0.0, 0), (23.999999999999996, 24))
sgl1_s2_refr_d0 = (16, (1184, 984), 2065632)
sgl1_s2_sigma0_refr_d0 = (17, (848, 648), 1920000, 2198016, 4118016, 2949504)
r25_refr_d0 = (8, 7630848, 91342080)
sgl1_s2_refr_d1 = (25, (1200, 1000), 2070000)
sgl1_s2_sigma0_refr_d1 = (26, (864, 664), 1920000, 2294784, 4214784, 2973696)
r25_refr_d1 = (13, 7768064, 93571840)
r25_norefr = (7412736, 87797760)
sgl1_s2_sigma0_norefr = 1920000
r25_sigma0_refr_d0 = (9, (992, 568), 4327424, 3155456)
thickness_jump_old = (18.18, 11.64)
thickness_new_monotone = True
thickness_new_inf_ior11 = 64.0
thickness_new_x17_5 = 64.0
refraction_normalize = (('thickness', 0.0, 0.0, 0.0, 0.5, 18.0, 1024.0, 1024.0, 1024.0, 1024.0), ('ior', 1.0, 1.0, 1.0, 1.0, 3.0, 3.0, 3.0, 3.0, 3.0), ('bevel', 0.0, 0.0, 0.0, 0.5, 18.0, 1024.0, 1024.0, 1024.0, 1024.0), ('dispersion', 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0), ('specular', 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0))
refraction_normalized_finite = True
hk_bytes = (('1 (3d)', 1156096, 1025024, 926720, 902144), ('2 (3c)', 786432, 655360, 557056, 532480), ('1 (σ_b 24 px)', 901632, 684160, 585856, 561280), ('3 (lùi đặc)', 524288, 393216, 294912, 270336))
hk_cases = ((0, 16, 1200000, '1', 0, 1156096, 0, 0, ('1', 0)), (0, 16, 1100000, '1', 1, 1025024, 1, 0, ('2', 0)), (0, 16, 910000, '1', 3, 902144, 3, 0, ('2', 0)), (0, 16, 800000, '2', 0, 786432, 0, 1, ('2', 0)), (0, 16, 540000, '2', 3, 532480, 3, 1, ('2', 3)), (0, 16, 300000, '3', 2, 294912, 2, 2, ('3', 2)), (0, 16, 200000, '4', '—', 0, 0, 4, ('4', '—')), (24, 0, 700000, '1', 1, 684160, 2, 0, ('1', 1)))
api_milestones = (('bl9', ('Blur', 'DropShadow'), (), ('`Effect`, `Blur`, `DropShadow`, `with_effects`, `effects()`, `MAX_EFFECTS_PER_LAYER`, `FrameStats::effect_passes`',), 'WP-BLUR 3.1'), ('bk2', ('Blur', 'DropShadow'), ('Backdrop',), (), '—'), ('gl2', ('Blur', 'DropShadow'), ('Backdrop', 'ColorMatrix', 'Noise'), (), '—'), ('gl5', ('Blur', 'DropShadow'), ('Backdrop', 'ColorMatrix', 'Noise'), (), '—'), ('gl7', ('Blur', 'DropShadow'), ('Backdrop', 'ColorMatrix', 'Noise'), (), '—'), ('gl6', ('Blur', 'DropShadow', 'Backdrop', 'ColorMatrix', 'Noise'), (), ('`Effect::Backdrop`', '`Effect::ColorMatrix`', '`Effect::Noise`', '`BackdropFilter` (gồm `glass`, `with_noise`, `with_highlight`), `MAX_BACKDROPS`, `FrameStats::backdrops`', 'kiểu `ColorMatrix`, `Noise`'), 'Q-K1, Q-G3'), ('rf2', ('Blur', 'DropShadow', 'Backdrop', 'ColorMatrix', 'Noise'), ('Refraction',), (), '—'), ('rf6', ('Blur', 'DropShadow', 'Backdrop', 'ColorMatrix', 'Noise', 'Refraction'), (), ('`Effect::Refraction`', 'kiểu `Refraction`'), 'WP-REFRACT `rf6`'))
refraction_margin_cases = (('X17 (1)', 16.0, 16, (7912, 8216), 304, 304, '3d, k 0', 16, 8209), ('trần − 1', 16383.0, 16383, (-8448, 24576), 33024, 33024, 'bước 2 (cạnh)', 16383, 24576), ('đúng trần', 16384.0, 16384, (-8456, 24584), 33040, 33040, 'bước 2 (cạnh)', 16384, 24577), ('trần + 0,5', 16384.5, None, None, None, None, 'bước 2 (miền)', 16385, 24578), ('`Ŝ.max + m_Δ` = `i32::MAX`', 2147475454.0, None, None, None, None, 'bước 2 (miền)', 2147475454, 2147483647), ('`Ŝ.max + m_Δ` = `i32::MAX` + 1', 2147475455.0, None, None, None, None, 'bước 2 (miền)', 2147475455, None), ('`c` = `i32::MAX`', 2147483647.0, None, None, None, None, 'bước 2 (miền)', 2147483647, None), ('`c` = `i32::MAX` + 1', 2147483648.0, None, None, None, None, 'bước 2 (miền)', 2147483647, None), ('scale `1e8`', 6400000000.0, None, None, None, None, 'bước 2 (miền)', 2147483647, None), ('scale `f32::MAX`', 2.1778070184865847e+40, None, None, None, None, 'bước 2 (miền)', 2147483647, None), ('σ 256, đúng trần', 16384.0, 16384, (-9488, 25616), 35104, 4388, '3b, k 0', 16384, 24576), ('σ 256, trần + 0,5', 16384.5, None, None, None, None, 'bước 2 (miền)', 16385, 24577), ('σ 256, scale 512 (r8)', 32768.0, None, None, None, None, 'bước 2 (miền)', 32768, 40960), ('σ 8, đúng trần', 16384.0, 16384, (-8496, 24624), 33120, 4140, '3b, k 3', 16384, 24576))
effect_ram_rows = (('bk2', 32, 60, (5, 4), 492, 128), ('gl2', 32, 84, (5, 4), 612, 128), ('gl6', 84, 88, (5, 5), 924, 420), ('rf2', 84, 88, (6, 5), 1012, 420), ('rf6', 84, None, (6, 0), 544, 0))
KHÚC XẠ vét cạn: 68526 trạng thái (hằng nhỏ: clamp (24, 40), giới hạn (48, 96, 160)), 25724 khúc xạ chạy có dịch chuyển, đường gặp: 1:3a, 1:3b, 1:3c, 1:3d, 1:cull, 2:3a:miền, 2:3b, 2:3b:miền, 2:3c, 2:3c:miền, 2:cull:miền, 3:—, 3:—:dịch0, 3:—:miền
THAM CHIẾU bước tự trích: 101 chỗ nêu trong 30 hàng bước, 11 miễn có lý do
API TRONG TEST tự trích: 161 đặc tả test trong cột test của 30 hàng bước, 42 chỗ nêu tên API (22 tên khác nhau, 28 tên đăng ký, 0 tên lạ); 0 đặc tả dùng accessor loại `Effect`, 6 loại `EffectEntry`
TÊN TEST: 141 đặc tả có tên trong cột test của 30 hàng bước, 139 tên khác nhau; tên dùng chung có miễn: 1
KẾT QUẢ ĐO: 11 mục của bk0, gl0, rf0, 10 cặp (kết quả, bước dùng), mọi bước dùng là hậu duệ của bước đo (luật giao/dùng)
ĐỘT BIẾN có tên (r3: N-K2 sửa thành 1 B (0 MiB)): bị bắt, 3 lỗi, đầu: WP-BACKDROP.md:1068 (neo '| N-K2 |'): '10.094.080' xuất hiện 0 lần, cần 1
ĐỘT BIẾN có tên (r4: BackdropParamsGlass tail.params 208 ⇒ 209): bị bắt, 1 lỗi, đầu: WP-GLASS.md:675: bảng sinh layout:BackdropParamsGlass hàng '`tail.params`' cột 'offset': văn bản '20
ĐỘT BIẾN có tên (r5: X17 (2) backdrop_read +25 ⇒ +24): bị bắt, 1 lỗi, đầu: WP-GLASS.md:519: bảng sinh table:x17 hàng '(2)' cột 'lề của `backdrop_read`': văn bản '`reach(σ_b) +
ĐỘT BIẾN có tên (r7: doctest visibility trả về hàng bk2): bị bắt, 1 lỗi, đầu: doctest `effect_variants_not_public_before_gl6` (cặp `compile_fail`/đối chứng, 3.1): hàng ['bk2'] nê
ĐỘT BIẾN có tên (r7: cột Cần của bk2 thêm bl9 (lệch mô hình)): bị bắt, 2 lỗi, đầu: WP-BACKDROP.md: cột Cần của bk2 ['bk0', 'bl3', 'bl9'] != mô hình ['bk0', 'bl3']
ĐỘT BIẾN mô hình [offset] trường không căn theo align: bị bắt, 9 lỗi, đầu: lệch ghim effect_params_backdrop: mô hình (644, 656, 768) !=
ĐỘT BIẾN mô hình [offset] BackdropParamsGlass: đổi chỗ anchor/count (cỡ 544 giữ): bị bắt, 8 lỗi, đầu: lệch ghim backdrop_params_glass: mô hình (544, 544, 768) !=
ĐỘT BIẾN mô hình [offset] ComposeParams: đổi chỗ mask_rect/mask_radii (cỡ không đổi): bị bắt, 2 lỗi, đầu: WP-GLASS.md:688: bảng sinh layout:ComposeParams hàng '`mask_
ĐỘT BIẾN mô hình [cỡ] cỡ struct không làm tròn lên align: bị bắt, 9 lỗi, đầu: lệch ghim effect_params: mô hình (612, 612, 768) != ghim (61
ĐỘT BIẾN mô hình [cỡ] FilterTail.params 21 ô (336 B): bị bắt, 20 lỗi, đầu: lệch ghim backdrop_params_glass: mô hình (556, 560, 768) !=
ĐỘT BIẾN mô hình [cỡ] BackdropParams.w_rows 4 hàng (64 B): bị bắt, 13 lỗi, đầu: lệch ghim backdrop_params: mô hình (164, 176, 256) != ghim (
ĐỘT BIẾN mô hình [tổng] tổng byte bỏ B̂ (3a/3b): bị bắt, 37 lỗi, đầu: lệch ghim sbd4_1080_k0_total: mô hình 1799680 != ghim 100940
ĐỘT BIẾN mô hình [tổng] tổng byte 3d bỏ X: bị bắt, 25 lỗi, đầu: lệch ghim sgl1_s2_sigma0_refr_d0: mô hình (17, (848, 648), 1
ĐỘT BIẾN mô hình [tổng] tổng byte mức đếm một target thay hai: bị bắt, 34 lỗi, đầu: lệch ghim sbd4_1080_k0_total: mô hình 9194240 != ghim 100940
ĐỘT BIẾN mô hình [tổng] cộng các ô bỏ ô cuối: bị bắt, 32 lỗi, đầu: lệch ghim sbd4_1080_k0_total: mô hình 7570560 != ghim 100940
ĐỘT BIẾN mô hình [diện tích] giao rỗng không xử lý (clip_to cũ): bị bắt, 57 lỗi, đầu: lệch ghim cull_cases: mô hình (('ngoài đích, σ 0', '3c', 324
ĐỘT BIẾN mô hình [diện tích] Ŝ không cắt theo đích: bị bắt, 58 lỗi, đầu: lệch ghim cull_cases: mô hình (('ngoài đích, σ 0', '3c', 160
ĐỘT BIẾN mô hình [diện tích] align8 làm tròn vào trong: bị bắt, 110 lỗi, đầu: lệch ghim sbd4_1080_k0_total: mô hình 10032384 != ghim 10094
ĐỘT BIẾN mô hình [diện tích] A không cộng lề khúc xạ m_Δ: bị bắt, 25 lỗi, đầu: lệch ghim sgl1_s2_refr_d0: mô hình (16, (1152, 952), 2057088
ĐỘT BIẾN mô hình [bảng] X17: lề cột backdrop_read lệch 1 (hàm sinh bảng): bị bắt, 7 lỗi, đầu: WP-GLASS.md:518: bảng sinh table:x17 hàng '(1)' cột 'lề của
ĐỘT BIẾN mô hình [then] then tính trung gian bằng f32 (PG-22; QC của chủ dự án): bị bắt, 15 lỗi, đầu: lệch ghim cm_then_cases: mô hình (('inf', '1.0', 'inf', '1.0
ĐỘT BIẾN mô hình [then] then không kẹp kết quả (chỉ ép f32): bị bắt, 10 lỗi, đầu: lệch ghim cm_then_cases: mô hình (('3.402823669209385e+38',
ĐỘT BIẾN mô hình [then] chuẩn hoá dấu số 0 trước khi ép f32 (bản fix5; review Codex r6): bị bắt, 2 lỗi, đầu: lệch ghim cm_then_cases: mô hình (('3.402823669209385e+38',
ĐỘT BIẾN mô hình [then] hàm chuẩn hoá giữ −0 (PG-23): bị bắt, 2 lỗi, đầu: lệch ghim cm_then_identity_bitwise: mô hình (6, False) != gh
ĐỘT BIẾN mô hình [chuẩn hoá] bỏ chuẩn hoá bevel +∞ khi dựng (chỉ NaN/âm, trần lúc vẽ; review Codex r5): bị bắt, 6 lỗi, đầu: lệch ghim refraction_normalize: mô hình (('thickness', 0.0,
ĐỘT BIẾN mô hình [tên] cột cull ghi `m_Δ` cho tham số m_c (bản fix5; review Codex r6): bị bắt, 2 lỗi, đầu: cột '`m_Δ`' của bảng cull mang tên khác tham số 'm_c' ('`m_c
ĐỘT BIẾN mô hình [tên] tham số của panel mang tên cũ m_refr: bị bắt, 1 lỗi, đầu: cột '`m_c`' của bảng cull: 'm_c' không là tham số của panel(
ĐỘT BIẾN mô hình [tên] m_Δ không cộng +1 ở σ 0 (dùng m_c làm m_Δ): bị bắt, 37 lỗi, đầu: lệch ghim x17: mô hình (('1', '8.0', '16.0', 16, 16, 16, 16,
ĐỘT BIẾN mô hình [API] Effect::Backdrop công khai sớm ở bk2 (review Codex r6): bị bắt, 24 lỗi, đầu: lệch ghim api_milestones: mô hình (('bl9', ('Blur', 'DropSha
ĐỘT BIẾN mô hình [API] Effect::Backdrop thêm vào Effect ở bk2, công khai coi như gl6 (không bước nội bộ): bị bắt, 22 lỗi, đầu: lệch ghim api_milestones: mô hình (('bl9', ('Blur', 'DropSha
ĐỘT BIẾN mô hình [API] ColorMatrix, Noise công khai ở gl2: bị bắt, 19 lỗi, đầu: lệch ghim api_milestones: mô hình (('bl9', ('Blur', 'DropSha
ĐỘT BIẾN mô hình [API] Refraction công khai cùng đợt gl6 (trước rf2): bị bắt, 15 lỗi, đầu: lệch ghim api_milestones: mô hình (('bl9', ('Blur', 'DropSha
ĐỘT BIẾN mô hình [API] FrameStats::backdrops công khai ở bk2: bị bắt, 4 lỗi, đầu: lệch ghim api_milestones: mô hình (('bl9', ('Blur', 'DropSha
ĐỘT BIẾN mô hình [API] gl6 trước gl7 (công khai trước M-V3): bị bắt, 11 lỗi, đầu: lệch ghim api_milestones: mô hình (('bl9', ('Blur', 'DropSha
ĐỘT BIẾN mô hình [thang] bước 1 chỉ k = 0 khi σ_b = 0 có khúc xạ (bản fix5; review Codex r6): bị bắt, 11 lỗi, đầu: lệch ghim hk_cases: mô hình ((0, 16, 1200000, '1', 0, 115609
ĐỘT BIẾN mô hình [thang] bỏ khúc xạ/backdrop trước khi hạ bậc E* (bước 1 chỉ k = 0 với mọi σ_b): bị bắt, 21 lỗi, đầu: lệch ghim hk_cases: mô hình ((0, 16, 1200000, '1', 0, 115609
ĐỘT BIẾN mô hình [thang] backdrop σ_b > 0 không hạ theo k: bị bắt, 12 lỗi, đầu: lệch ghim hk_bytes: mô hình (('1 (3d)', 1156096, 1025024, 92
ĐỘT BIẾN mô hình [luồng] hồi quy r7: doctest đối chứng ở bk2 (Effect công khai giao ở bl9): bị bắt, 5 lỗi, đầu: `Effect` công khai (`Effect::Blur`, `with_effects` gọi từ cr
ĐỘT BIẾN mô hình [luồng] hồi quy r7: FORCE_BACKDROP_SOLID giao ở bk9, dùng ở bk7, bk8: bị bắt, 5 lỗi, đầu: `FORCE_BACKDROP_SOLID`: dùng ở bk7 nhưng giao ở bk9, không p
ĐỘT BIẾN mô hình [luồng] doctest mở rộng ở gl2 (gl2 merge được trước bl9): bị bắt, 3 lỗi, đầu: `Effect` công khai (`Effect::Blur`, `with_effects` gọi từ cr
ĐỘT BIẾN mô hình [luồng] đổi bước giao: MAX_BACKDROPS giao ở bk5: bị bắt, 4 lỗi, đầu: `MAX_BACKDROPS`: dùng ở bk2 nhưng giao ở bk5, không phải tổ
ĐỘT BIẾN mô hình [luồng] đổi bước dùng: DENY_SCENE_R dùng ở bk4 (trước bước giao bk5): bị bắt, 3 lỗi, đầu: `DENY_SCENE_R`: dùng ở bk4 nhưng giao ở bk5, không phải tổ t
ĐỘT BIẾN mô hình [luồng] bỏ chuỗi tuần tự của WP-BACKDROP (chỉ cột Cần): bị bắt, 12 lỗi, đầu: `MAX_BACKDROPS`: dùng ở bk5 nhưng giao ở bk2, không phải tổ
ĐỘT BIẾN mô hình [luồng] cột Cần của bk2 thêm bl9 trong mô hình (lệch văn bản): bị bắt, 3 lỗi, đầu: WP-BACKDROP.md: cột Cần của bk2 ['bk0', 'bl3'] != mô hình ['
ĐỘT BIẾN mô hình [luồng] bảng api xếp bk3 trước bk2: bị bắt, 59 lỗi, đầu: lệch ghim api_milestones: mô hình (('bl9', ('Blur', 'DropSha
ĐỘT BIẾN mô hình [lề] bỏ kiểm: m_c chỉ đổi `as i32` bão hoà (bản trước review Codex r7): bị bắt, 72 lỗi, đầu: lệch ghim refraction_margin_cases: mô hình (('X17 (1)', 16.0
ĐỘT BIẾN mô hình [lề] bỏ lùi: kẹp m_c ở PARAM_CLAMP_PX rồi vẫn chạy (bản fix7; review Codex r8): bị bắt, 72 lỗi, đầu: lệch ghim refraction_margin_cases: mô hình (('X17 (1)', 16.0
ĐỘT BIẾN mô hình [lề] kẹp lề vào `i32::MAX` thay `PARAM_CLAMP_PX`: bị bắt, 34 lỗi, đầu: lệch ghim refraction_margin_cases: mô hình (('X17 (1)', 16.0
ĐỘT BIẾN mô hình [RAM] bỏ bản sao `public` khỏi byte cấp phát: bị bắt, 9 lỗi, đầu: lệch ghim effect_ram_rows: mô hình (('bk2', 32, 60, (5, 4),
ĐỘT BIẾN mô hình [cull] K-4 cũ: Ŝ = ∅ cull cả lớp, bỏ bóng tràn vào đích (review Codex r5): bị bắt, 5 lỗi, đầu: lệch ghim cull_cases: mô hình (('ngoài đích, σ 0', 'cull', 0
ĐỘT BIẾN mô hình [cull] Ŝ = ∅ mà nội dung thấy vẫn chụp B̂ (đếm backdrop): bị bắt, 5 lỗi, đầu: lệch ghim cull_cases: mô hình (('ngoài đích, σ 0', 'cull', 0
ĐỘT BIẾN luồng: bỏ cạnh bk0 ⇒ bk2 (D-2 dùng ở bk2 trước khi đo): bị bắt, 5 lỗi, đầu: D-1 của `bk0` (chép hộp con có `dst_origin`, đúng byte): dùng ở bk4 nhưng giao ở bk0, khôn
ĐỘT BIẾN luồng: bỏ cạnh gl0 ⇒ gl1 (D-G1 dùng ở gl1 trước khi dò): bị bắt, 4 lỗi, đầu: D-G1 của `gl0` (băm `lowbias32` CPU = WGSL): dùng ở gl1 nhưng giao ở gl0, không phải tổ ti
ĐỘT BIẾN PG-22 (then bằng f32) ở ca 2^64 × 2^64: đỏ, r[0][0] = 1.0 thay 1.8446744073709552e+19 (trung gian f32 inf)
ĐỘT BIẾN quét: bảng số mới viết tay (chưa sinh, chưa miễn): bị bắt: WP-BACKDROP.md:1650: bảng có số viết tay, không sinh từ mô hình, không miễn (ô đ
ĐỘT BIẾN quét: bỏ một mục miễn bảng: bị bắt: WP-BACKDROP.md:67: bảng có số viết tay, không sinh từ mô hình, không miễn (ô đầu
ĐỘT BIẾN quét: miễn bảng không lý do: bị bắt: WP-BACKDROP.md:67: bảng miễn thiếu lý do (ô đầu 'C-K1')
ĐỘT BIẾN quét: ô thuần số trong bảng miễn (D-K): bị bắt: WP-BACKDROP.md:523: ô số '12.345' trong bảng viết tay (ô đầu 'K-1')
ĐỘT BIẾN quét: khoảng trắng cuối dòng: bị bắt: WP-BACKDROP.md:523: khoảng trắng cuối dòng
ĐỘT BIẾN tham chiếu: hồi quy r8: gl7 dùng bộ đo của bk14, cột Cần không có bk14: bị bắt: WP-GLASS.md: hàng gl7 nêu 'bk14' (…5 ở việc riêng (WP-BACKDROP 3.4 (4)) | bộ đo của `bk14`; kiểm giao/dùng cũ: xanh (không thấy)
ĐỘT BIẾN tên API: hồi quy r9: gl2 đọc `effects()` (bản fix8): bị bắt: WP-GLASS.md: hàng gl2, test …`with_effects_normalizes_direct_fields` (gán thẳng `m[0]`, `m[4]`, `m[…: dùng ['e; kiểm giao/dùng và tham chiếu của fix8: xanh (không thấy)
ĐỘT BIẾN tên API: hồi quy r9: rf2 đọc `effects()` (bản fix8): bị bắt: WP-GLASS.md: hàng rf2, test …`refraction_with_effects_renormalizes` (gán thẳng từng đầu vào của bản…: dùng ['e; kiểm giao/dùng và tham chiếu của fix8: xanh (không thấy)
ĐỘT BIẾN tên API: hồi quy r10: `nonexistent_api(42)`: trích ['nonexistent_api(..)'], biểu thức fix9 trích []; tên lạ: 232/232 bị bắt (7 dạng ở mỗi hàng, bỏ từng đăng ký)
ĐỘT BIẾN tên test: hồi quy r9 (rf2 bản fix8): bị bắt: tên test refraction_ctor_clamps lặp trong cùng hàng ['rf2', 'rf2']
ĐỘT BIẾN khúc xạ: bỏ kiểm cạnh ở bước 2 (review Codex r9): bị bắt: thang khúc xạ: mô hình chọn bước 2 k 0, oracle chọn bước 2 k 1 (bỏ các bước trước vì: 1/0: ⌈c⌉ 25 > clamp 24, ; oracle fix8: xanh (không thấy)
ĐỘT BIẾN khúc xạ: bỏ backdrop quá sớm: bước 1 không vừa ⇒ bước 3, không thử bước 2 (review Codex r9): bị bắt: thang khúc xạ: mô hình chọn bước 3 k None, oracle chọn bước 2 k 0 (bỏ các bước trước vì: 1/0: cạnh 56 > 48; 1/; oracle fix8: đỏ
ĐỘT BIẾN khúc xạ: dịch 0 ⇒ bước 1 không kiểm cạnh (review Codex r9): bị bắt: thang khúc xạ: mô hình chọn bước 1 k 0, oracle chọn bước 1 k 1 (bỏ các bước trước vì: 1/0: cạnh 56 > 48) (Ŝ (0; oracle fix8: xanh (không thấy)
ĐỘT BIẾN khúc xạ: bỏ lùi: kẹp m_c ở PARAM_CLAMP_PX rồi vẫn chạy (bản fix7; review Codex r8): bị bắt: khúc xạ: m_c 24 khác ⌈c⌉ 25 trong miền clamp 24 (Ŝ (0, 0, 8, 8), đích (48, 24), σ 0, Δ thô 0.3, scale 81.66666
ĐỘT BIẾN khúc xạ: bỏ kẹp lề: m_c = ⌈c⌉ không kiểm miền: bị bắt: khúc xạ: m_c 25 khác ⌈c⌉ 25 trong miền clamp 24 (Ŝ (0, 0, 8, 8), đích (48, 24), σ 0, Δ thô 0.3, scale 81.66666
ĐỘT BIẾN khúc xạ: bỏ kẹp dịch chuyển: shader không kẹp Δ_c vào trần MAX_OFFSET_DP: bị bắt: khúc xạ: trục x đọc [-269.0, 276.0] ngoài A [-40, 47] (dịch 250.0 px, m_c 16, đường 3b, k 1) (Ŝ (0, 0, 8, 8),
ĐỘT BIẾN khúc xạ: bỏ kiểm giới hạn texture ở đường 3b: bị bắt: thang khúc xạ: mô hình chọn bước 1 k 1, oracle chọn bước 1 k 2 (bỏ các bước trước vì: 1/0: cạnh 104 > 48; 1/1:
ĐỘT BIẾN khúc xạ: bỏ +1 song tuyến ở σ 0 (m_Δ = m_c): bị bắt: khúc xạ: trường cạnh target x của mô hình 24 khác oracle 40 (bước 1, k 0) (Ŝ (0, 0, 8, 8), đích (48, 24), σ 0,
ĐỘT BIẾN khúc xạ: luôn lùi khúc xạ: bị bắt: thang khúc xạ: mô hình chọn bước 2 k 0, oracle chọn bước 1 k 0 (bỏ các bước trước vì: —) (Ŝ (0, 0, 8, 8), đích
ĐỘT BIẾN khúc xạ: hồi quy r9 (a): bước 2 có target cạnh 75 > giới hạn 48 (σ 70, đúng: bước 3): bị bắt: thang khúc xạ: mô hình chọn bước 2 k 3, oracle chọn bước 3 k None (bỏ các bước trước vì: 1/0: cạnh 7; quyết định thật: bước 3 (oracle xanh); oracle fix8: xanh (không thấy)
ĐỘT BIẾN khúc xạ: hồi quy r9 (a): bước 3 khi bước 2 hợp lệ (σ 0, ⌈c⌉ 64 > clamp 24; đúng: bước 2): bị bắt: thang khúc xạ: mô hình chọn bước 3 k None, oracle chọn bước 2 k 0 (bỏ các bước trước vì: 1/0: ⌈c⌉ 64; quyết định thật: bước 2 (oracle xanh); oracle fix8: xanh (không thấy)
ĐỘT BIẾN khúc xạ: hồi quy r9 (b): khúc xạ dịch 0, σ 70, bước 1 với target cạnh 75 > giới hạn 48 (đúng: bước 3): bị bắt: thang khúc xạ: mô hình chọn bước 1 k 3, oracle chọn bước 3 k None (bỏ các bước trước vì: 1/0: cạnh 7; quyết định thật: bước 3 (oracle xanh); oracle fix8: xanh (không thấy)
ĐỘT BIẾN khúc xạ: nguồn: oracle thoát sớm khi dịch 0 (`if disp == 0: return []`): bị bắt: oracle refraction_read_oracle: 2 câu return, phải đúng một và là câu cuối (cấm return sớm); oracle đột biến bỏ lọt 1/3 ca hồi quy r9
ĐỘT BIẾN khúc xạ: nguồn: ladder_valid trả hợp lệ ngay cho bước 2 (bỏ kiểm cạnh bước 2): bị bắt: oracle ladder_valid: 2 câu return, phải đúng một và là câu cuối (cấm return sớm); oracle đột biến bỏ lọt 0/3 ca hồi quy r9
ĐỘT BIẾN khúc xạ: nguồn: oracle không đánh giá thang (mọi bước coi như hợp lệ): bị bắt: oracle refraction_read_oracle không dùng ladder_valid; oracle đột biến bỏ lọt 0/3 ca hồi quy r9
ĐỘT BIẾN lề: ngoài miền ⇒ bước 3 thay bước 2, chỉ ca σ 256, scale 512 (review Codex r10): oracle đỏ 1/1, so đường đỏ 1/1 ca, đầu: thang khúc xạ: mô hình chọn bước 3 k None, oracle chọn bước 2 k 0 (bỏ các bước t
ĐỘT BIẾN lề: ngoài miền ⇒ bước 3 thay bước 2, mọi ca (review Codex r10): oracle đỏ 9/9, so đường đỏ 9/9 ca, đầu: thang khúc xạ: mô hình chọn bước 3 k None, oracle chọn bước 2 k 0 (bỏ các bước t
ĐỘT BIẾN khúc xạ: 3b, trường d: 4 ⇒ 8 (giới hạn 48): bị bắt: khúc xạ: trường d của mô hình 8 khác oracle 4 (bước 1, k 2) (Ŝ (0, 0, 8, 8), đíc; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3b, trường đường: 3b ⇒ 3a (giới hạn 48): bị bắt: khúc xạ: trường đường của mô hình 3a khác oracle 3b (bước 1, k 2) (Ŝ (0, 0, 8, 8; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3b, trường cạnh target x: (26, 26) ⇒ (27, 26) (giới hạn 48): bị bắt: khúc xạ: trường cạnh target x của mô hình 27 khác oracle 26 (bước 1, k 2) (Ŝ (0,; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3b, trường cạnh target y: (26, 26) ⇒ (26, 27) (giới hạn 48): bị bắt: khúc xạ: trường cạnh target y của mô hình 27 khác oracle 26 (bước 1, k 2) (Ŝ (0,; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3b, trường cỡ A: (104, 104) ⇒ (112, 112) (giới hạn 48): bị bắt: khúc xạ: trường cỡ A của mô hình (112, 112) khác oracle (104, 104) (bước 1, k 2); quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3b, trường cạnh target x: (26, 26) ⇒ (49, 49) (giới hạn 48): bị bắt: khúc xạ: trường cạnh target x của mô hình 49 khác oracle 26 (bước 1, k 2) (Ŝ (0,; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3b, trường cạnh target y: (26, 26) ⇒ (49, 49) (giới hạn 48): bị bắt: khúc xạ: trường cạnh target y của mô hình 49 khác oracle 26 (bước 1, k 2) (Ŝ (0,; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3a, trường d: 1 ⇒ 2 (giới hạn 96): bị bắt: khúc xạ: trường d của mô hình 2 khác oracle 1 (bước 1, k 0) (Ŝ (0, 0, 8, 8), đíc; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3a, trường đường: 3a ⇒ 3b (giới hạn 96): bị bắt: khúc xạ: trường đường của mô hình 3b khác oracle 3a (bước 1, k 0) (Ŝ (0, 0, 8, 8; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3a, trường cạnh target x: (72, 72) ⇒ (73, 72) (giới hạn 96): bị bắt: khúc xạ: trường cạnh target x của mô hình 73 khác oracle 72 (bước 1, k 0) (Ŝ (0,; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3a, trường cạnh target y: (72, 72) ⇒ (72, 73) (giới hạn 96): bị bắt: khúc xạ: trường cạnh target y của mô hình 73 khác oracle 72 (bước 1, k 0) (Ŝ (0,; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3a, trường cỡ A: (72, 72) ⇒ (80, 80) (giới hạn 96): bị bắt: khúc xạ: trường cỡ A của mô hình (80, 80) khác oracle (72, 72) (bước 1, k 0) (Ŝ ; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3d, trường d: 1 ⇒ 2 (giới hạn 48): bị bắt: khúc xạ: trường d của mô hình 2 khác oracle 1 (bước 1, k 0) (Ŝ (0, 0, 8, 8), đíc; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3d, trường đường: 3d ⇒ 3c (giới hạn 48): bị bắt: khúc xạ: trường đường của mô hình 3c khác oracle 3d (bước 1, k 0) (Ŝ (0, 0, 8, 8; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3d, trường cạnh target x: (40, 40) ⇒ (41, 40) (giới hạn 48): bị bắt: khúc xạ: trường cạnh target x của mô hình 41 khác oracle 40 (bước 1, k 0) (Ŝ (0,; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: 3d, trường cạnh target y: (40, 40) ⇒ (40, 41) (giới hạn 48): bị bắt: khúc xạ: trường cạnh target y của mô hình 41 khác oracle 40 (bước 1, k 0) (Ŝ (0,; quyết định thật: oracle xanh; oracle bỏ so trường: xanh (không thấy)
ĐỘT BIẾN khúc xạ: nguồn: oracle bỏ so từng trường: bỏ lọt 16/16 đột biến trường
ĐỘT BIẾN nguồn: F32_MAX gán lần hai (bản fix9): bị bắt: tên cấp mô-đun F32_MAX gán 2 lần (dòng [368, 3504])
ĐỘT BIẾN nguồn: I32_MAX gán lần hai trong bộ gán: bị bắt: tên cấp mô-đun I32_MAX gán 2 lần (dòng [1138, 3504])
ĐỘT BIẾN nguồn: hàm reach định nghĩa lần hai: bị bắt: tên cấp mô-đun reach gán 2 lần (dòng [36, 3504])
SỐ ĐẾM bộ kiểm (ghim ở `COUNT_PINNED`): chỗ nêu tên API 42; tên API khác nhau 22; tên API đăng ký 28; tên API lạ 0; ca lề ngoài miền 9; đột biến tên API 284; đột biến lề 5; đột biến khúc xạ 32; đột biến nguồn 3
ĐỘT BIẾN: văn bản 456/456 bị bắt; có tên 5/5; ghim 135/135
ĐỘT BIẾN theo ô bảng sinh: layout:BackdropParams 35/35; layout:BackdropParamsGlass 56/56; layout:ComposeParams 35/35; layout:EffectParamsBackdrop 38/38; layout:FilterTail 11/11; layout:SingleFilterParams 26/26; table:api 12/12; table:cm_then 47/47; table:cull 86/86; table:effect_ram 29/29; table:flow 66/66; table:hk_bytes 24/24; table:hk_ladder 72/72; table:refraction_margin 136/136; table:refraction_normalize 51/51; table:test_api 49/49; table:x17 54/54
ĐỘT BIẾN theo loại: offset 3/3; cỡ 3/3; tổng 4/4; diện tích 4/4; bảng 1/1; cull 2/2; chuẩn hoá 1/1; then 4/4; tên 3/3; thang 3/3; API 6/6; luồng 10/10; tham chiếu 750/750; tên API 284/284; tên test 281/281; lề 5/5; khúc xạ 32/32; RAM 1/1; phủ ghim 137/137; quét 5/5; nguồn 3/3
MODEL OK: 135 kết quả (135 ghim, 0 miễn), 17 bảng sinh (827 ô số), 33 bảng viết tay có số đều miễn có lý do, 173 mục số gắn neo (53 neo), 41 chuỗi sai cũ vắng, 2965 đột biến đều bị bắt
REMOTE_EXIT=0
```

### A.1 Byte, pass, lần đọc theo P-K (3.5, 7.1)

Hàm `panel(box, dst, σ_px, k, m_c)` (`m_c` của 3.3; `m_Δ = m_delta(σ_px, m_c)`): `Ŝ = box ∩ D`; σ ≥ 0,25 ⇒
`A = align8(Ŝ ⊕ (reach + m_Δ))`, `d = min(8, d_σ·2^k)`,
byte `4·|Ŝ| + 2·8·|A|/d²`, pass hiệu ứng 2 (`d = 1`) hoặc 3; σ < 0,25 không khúc xạ ⇒ chỉ `B̂` (đường 3c); σ < 0,25 có
khúc xạ ⇒ đường 3d (A.5). Khoá: `sbd4_1080_k*`, `sbd4_1440_k*` (S-BD4, bốn ô góc phần tư, σ 24 px), `sgl1_s*` (S-GL1),
`sbdfs_*` (S-BDFS), `sbd4s4_*` (S-BD4 σ 4 px), `sigma0_quadrant_total` (σ 0, `B̂` cỡ `Ŝ`), `r_1080`, `r_1440` (`R`),
`sbd4_render_passes`, `sbd4_extra_passes`, `sbd4_capture_copy_per_panel`, `sbd4_capture_copy_mb` (C-K1).
`Ŝ = ∅` (hình hoàn toàn ngoài đích, hay rộng/cao 0) ⇒ K-4 (3.7): `panel` bỏ phần thu backdrop trước mọi phép diện tích
(0 byte, 0 pass, 0 lần đọc, 0 đoạn, `backdrops` 0); nếu biên nội dung sau hiệu ứng (tham số `content`) cắt theo đích
còn khác rỗng thì đường `tràn` (diện tích `strip` vẽ như dải tràn), ngược lại `cull` (khoá `cull_cases`, bảng sinh
`table:cull` ở 3.7). Bản fix3 không xử lý giao rỗng: lớp `[100, 120)²` trên đích 10 × 10 ra hộp đảo biên và byte dương
(review Codex r4); bản fix4 cull cả lớp khi `Ŝ = ∅`, bỏ cả bóng tràn vào đích (review Codex r5, đột biến loại *cull*).
"reads" đếm `Down` `d²`/texel mức, `H` + `V` `2K + 1`/texel mức, ghép 1 (`B̂`) + 1 hoặc 4 (`N`) mỗi pixel `Ŝ`; không gồm
chép và nội dung (chỉ báo, N-K6).

### A.2 Cỡ ô uniform (3.6; WP-GLASS A.3.3)

Hàm `struct_layout(tên)` đọc bảng `STRUCTS` (nguồn duy nhất của mọi trường uniform) theo luật WGSL không gian uniform
(offset căn `align`, struct lồng căn 16, cỡ làm tròn lên `align` lớn nhất); stride `roundUp(256, cỡ)`. Khoá (raw, cỡ,
stride riêng): `effect_params` (bảng U-B của WP-BLUR 3.7), `effect_params_backdrop` (+ `read_box`, `clamp_box`),
`backdrop_params`, `backdrop_params_glass`, `compose_params`, `single_filter_params`; `ub_slot_stride` (stride ô U-B);
`filter_tail` (raw, cỡ). Bảng dưới là bảng sinh (`model.py --tables` in, `--check` so toàn văn, phụ lục A việc 3);
bảng của `FilterTail`, `BackdropParams` sau WP-GLASS, `ComposeParams` và ô pass riêng ở WP-GLASS C.1.

<!-- model:layout EffectParamsBackdrop -->
| `EffectParamsBackdrop` | offset | cỡ | align |
|---|---|---|---|
| `weights` | 0 | 528 | 16 |
| `color` | 528 | 16 | 16 |
| `mask_rect` | 544 | 16 | 16 |
| `mask_radii` | 560 | 16 | 16 |
| `origin` | 576 | 8 | 8 |
| `offset` | 584 | 8 | 8 |
| `dir` | 592 | 8 | 8 |
| `k` | 600 | 4 | 4 |
| `d` | 604 | 4 | 4 |
| `flags` | 608 | 4 | 4 |
| `read_box` | 624 | 16 | 16 |
| `clamp_box` | 640 | 16 | 16 |
| **raw / cỡ** | — | 656 / 656 | 16 |
<!-- /model:layout -->

<!-- model:layout BackdropParams -->
| `BackdropParams` | offset | cỡ | align |
|---|---|---|---|
| `w_rows` | 0 | 48 | 16 |
| `tint` | 48 | 16 | 16 |
| `fallback` | 64 | 16 | 16 |
| `mask_rect` | 80 | 16 | 16 |
| `mask_radii` | 96 | 16 | 16 |
| `bhat_origin` | 112 | 8 | 8 |
| `n_origin` | 120 | 8 | 8 |
| `c_origin` | 128 | 8 | 8 |
| `opacity` | 136 | 4 | 4 |
| `d` | 140 | 4 | 4 |
| `flags` | 144 | 4 | 4 |
| **raw / cỡ** | — | 148 / 160 | 16 |
<!-- /model:layout -->

### A.3 Ca cố định của thang H-K (3.8)

Khoá `ladder_*`: `Ŝ` 256 × 256 tại `(0, 0)`, đích 512 × 512, σ 24 px, `k = 0..3`; `ladder_uniform` = (3 pass mờ + 1 ô
ghép) × 768.

### A.4 Ca tính tay của lọc màu và công thức (3.6, G-K3, PK-1, PK-8, PK-10)

Khoá `filter_case1..3`, `filter_case1_blue_before_clamp`, `compose_case4`, `compose_case4_old`, `compose_case5`,
`compose_case5_old`, `sat18_rows`, `sat18_row_abs_sums`. Đọc: ca 1 `s = 1,8` đẩy kênh B xuống −0,0103 rồi kẹp 0, `tint`
trắng 0,12 phủ trên. Ca 2: cùng màu thẳng, alpha 0,2: bão hoà không hằng số giao hoán với nhân alpha (như ADR X16 ghi),
nên **không** bắt PK-8; ca 3 (`brightness` 2 trên alpha 0,5) bắt PK-8 (đột biến cho `(0,8, …, 0,5)`). Ca 4: `N` đục ⇒
công thức mới bằng src-over cũ (rút gọn `0019:139`), không bắt PK-1; ca 5: `N` alpha 0,2 ⇒ lệch 0,02 ở RGB và 0,04 ở alpha,
bắt PK-1.

### A.5 Byte của đường σ 0 (3c, 3d; 3.5)

Khoá `sgl1_s2_sigma0_refr_d0`, `sgl1_s2_sigma0_refr_d1` (`m_Δ`, `A`, `B̂`, `X`, tổng, reads), `sgl1_s2_sigma0_norefr`,
`r25_sigma0_refr_d0`. "reads" của 3d = `|A|` (pass `Cap`) + mỗi pixel `Ŝ` đọc `B̂` một lần và `X` bốn lần (song tuyến).
`dispersion` 1 cho `m = 25` (không phải 24 của ví dụ ADR) vì `Δmax = (1 + 0,5 · 1) · 2 · 12 · (1 − 1/1,5)` tính trong
`f64` theo đúng thứ tự công thức (`dmax64`) là `12,000000000000002` (WP-GLASS C-R1), nên `m_Δ = 26`. Sai số đến từ thừa
số `1 − 1/1,5` = `0,33333333333333337` (lớn hơn 1/3), nhân `36,0`; tích `1,5 × 8` thì đúng `12,0` (khoá
`x17_case2_factors`; bản fix3 quy sai cho `1,5 × 8`, review Codex r4).

### A.6 Ca tính tay MSAA (3.4, C-K24, Q-K15)

Khoá `msaa_resolve_before`, `msaa_with_backdrop`, `msaa_without_backdrop` (nền 4 mẫu `[0, 0, 1, 1]`, backdrop đồng nhất,
primitive sau phủ mẫu 0, 1 bằng 1), `sbd4_1080_bhat_per_sample`, `sbd4_1080_bhat_per_sample_extra` (Q-K15 (b)). Khoá
`msaa_spill_case` (I-K17 (b), review Codex r5): pixel dải tràn trên cùng nền 4 mẫu, `C'` xám premultiplied alpha 0,5,
`o = 1`: blend src-over trên từng mẫu rồi resolve, và blend lên nền đã resolve; hai cách bằng nhau (cờ thứ ba), nên
oracle của dải tràn là ảnh không lớp đã resolve cộng `(o · C') over`, không phải ảnh không lớp từng byte.

### A.7 Giới hạn cạnh texture theo bậc (3.8, 3.12)

Khoá `toolarge_s4`, `toolarge_s256`: mỗi dòng `(k, d, cạnh A, cạnh target thật của bậc, vừa 8.192)`; `reach_256`.
