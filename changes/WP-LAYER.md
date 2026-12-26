# WP-LAYER: lớp `Primitive::Layer`, opacity nhóm, target tạm, hạ ngân sách sau OOM thật (kế hoạch, BƯỚC 0)

Nguồn: ADR 0019 (QĐ-3, QĐ-4, QĐ-8, QĐ-9, QĐ-10, QĐ-12, 4.3, 4.5, mục 6, mục 7, X1–X21, 8.1 ĐO-OOM, 8.2, mục 9, Q24),
ADR 0015 (QĐ-3, QĐ-4, QĐ-7, QĐ-10, QĐ-11, QĐ-12, QĐ-14, QĐ-15), ADR 0017 (QĐ-8 "Lớp và hiệu ứng", `0017:447-450`),
ADR 0018 mục 3; `ENGINE-FX-PLAN.md` (PM, ngoài repo) hàng WP-LAYER (`:140`), mục 6 (cổng chung), chỉ đạo 2026-12-14
(`:287-289`); `changes/WP-MSAA.md` (C-13, 3.9, 7.3), `changes/WP-PATH.md` (mục 9, A.12, bài học b9 trên nhánh
`feat/wp-path-b9`), `changes/WP-GRAD.md` (G-9), `changes/WP-SHADOW.md`, `changes/WP-RT1.md` (mẫu cấu trúc, kit đột biến,
A/B 82 ca). Nhánh `docs/wp-layer-plan` từ `origin/main` `adea5f5`.

**Trạng thái (2026-12-22): kế hoạch đã merge (PR #173). Mã đã merge: b1 (PR #186, chỉ test), b2 (PR #183, #185), b3
(PR #187); bộ vẽ trên `main` chưa vẽ lớp. b4 (PR #199) chưa merge. Hồ sơ chưa có kết quả b0.** Mọi câu hỏi 8.2 đã quyết (2026-12-20: Q-L1–Q-L4, Q-L11 chủ dự án; Q-L5–Q-L10 PM theo
khuyến nghị). Điều kiện bắt đầu implementation: 5.1. Khi viết kế hoạch chưa chạy
cargo nào: máy dev không chạy cargo,
home1 lúc đó đang dùng cho PR khác và không được đo hiệu năng lúc này (đề bài). Mọi số cần GPU hay cần chạy Rust ghi
"chưa đo: cần home1" và nằm ở bước ghi trong 2.3 (b0 chỉ đo baseline trên `main`; số sau thay đổi đo ở b2–b4).

**Nhãn nguồn.** "suy ra từ mã" = đọc mã, chưa chạy. "tính" = số học hoặc mô hình Python cục bộ (lệnh ở phụ lục A).
"đếm từ tệp" = đọc tệp trong repo. "chưa đo: cần home1" = bước ghi trong 2.3. "chưa đo: cần RTX" = máy của chủ dự án qua `gpu-run`
(nợ #116). Mọi `tệp:dòng` dưới `crates/macon-engine/src/` đọc ở `adea5f5`.

## 0. Quyết định đã có, không đổi trong WP này

- ADR 0019, ADR 0013, ADR 0015 đã được chủ dự án duyệt. API công khai của WP này **chỉ** gồm mục của ADR 0019 4.3, 4.5,
  QĐ-9, QĐ-10. Mục `pub` từng là câu hỏi đã quyết ở 8.2 (Q-L3: `Effect` hoãn sang WP-BLUR; Q-L4: `layer_depth()`
  `pub(crate)`; Q-L5).
- Chỉ đạo 2026-12-14 (`ENGINE-FX-PLAN.md:287-289`; ADR 0019 8.2, `0019:745-843`): "Hạ ngân sách sau GPU OOM thật: GHI VÀO
  WP-LAYER/WP-BLUR". Cơ chế `B_eff` ở `FramePlan` là **phạm vi** và **điều kiện nghiệm thu** của WP này (3.11, 5, 6.7).
  ADR 0015 không sửa. Chủ dự án chấp nhận cơ chế; hệ số `α` chỉ có hiệu lực sau khi nghiệm thu thực tế (ĐO-OOM).
- Quyết định 2026-12-20 (bảng 8.2 là nguồn): chủ dự án duyệt Q-L1 (A) cho V1, Q-L2 (a), Q-L3 hoãn `Effect` sang
  WP-BLUR, Q-L4 `pub(crate)`, Q-L11 oracle khoảng độc lập và giữ ≤ 3/255 cho golden; PM quyết Q-L5–Q-L10 theo khuyến
  nghị. Không bỏ nợ kỹ thuật sau merge: mỗi khoản có issue hoặc được nêu để tạo issue (8.4).
- Q1 (`ENGINE-FX-PLAN.md:289`): MSAA/PATH đi trước WP-LAYER/WP-BLUR. WP-MSAA đã merge (b0–b8). Mã path (WP-PATH b0–b8)
  có trên `main`. WP-PATH b9 (PR #171, chỉ công cụ đo) chưa merge; WP này không phụ thuộc mã của b9, chỉ dùng lại bài học
  thiết kế bộ đo của nó (7.3).
- WebGPU Core, không xin thêm feature, không compute shader (ADR 0015 Q11).
- Không đổi `Cargo.toml`, `Cargo.lock`, `deny.toml`, `rust-toolchain.toml`, `.github`, ADR. Sửa ADR 0019 theo Q-L1 và
  Q-L11 (tiêu chí bộ nhớ, oracle khoảng của X5) đi PR tài liệu riêng `docs/adr-layer-decisions`, chủ dự án xem; PR mã
  của WP không đổi ADR. Không mở rộng phạm vi sang Blur/Glass (chỉ đạo 2026-12-20). Không đổi shader **có sẵn**.
  Shader **mới** (`gpu/layer.wgsl`, ghép có mặt nạ) chỉ từ bước b5.
- Không thêm phụ thuộc. PRNG trong test tự viết, seed cố định.
- Test GPU mới của WP là **unit test của crate** trong `src/offscreen/layer*_tests.rs` (tiền lệ:
  `src/offscreen/msaa_random_tests.rs`, `shadow_random_tests.rs`), kể cả bộ ngẫu nhiên b11. Lý do (review r3): chúng cần
  API lớp `pub(crate)` (tới cuối b8), móc `#[cfg(test)]`, `TargetPool::book` (`pub(crate)`) và oracle
  `graphics/layer_ref.rs` (`cfg(test)`); test tích hợp dưới `tests/` là crate riêng, chỉ thấy API công khai và không biên
  dịch module `cfg(test)` của thư viện. Không mở API sản phẩm, không thêm feature Cargo để chia sẻ oracle. Vì vậy
  **không** thêm dòng `GPU_TESTS` và không chạm `.github` (như WP-PATH). Cổng chung 6 của kế hoạch FX ("một dòng
  `GPU_TESTS`") không áp; ghi trong mô tả PR.
- ADR 0019 mục 9 (`0019:851`): không công khai kiểu mà engine chưa vẽ được, trừ khi phương án lùi của nó đã cài và có test.

## 1. Mâu thuẫn và chỗ ADR không nói (nêu, không chặn)

| # | Nguồn | Vấn đề | Cách xử lý trong kế hoạch |
|---|---|---|---|
| C-L1 | `ENGINE-FX-PLAN.md:140`, ADR 0019 mục 6 (`0019:670`): "đỉnh tạm = Σ biên lớp lồng sâu nhất (`transient_peak_bytes`)" | Mô hình pass hiện có (suy ra từ mã): pass của con chạy trước, pass cha đọc **mọi** con trong một pass (`gpu/draw.rs:986-1068`, như viewport). Mọi target lớp anh em vì vậy sống tới pass cha. Với 20 lớp cùng cấp, đỉnh là Σ của 20 lớp, không phải Σ một chuỗi lồng. Muốn đạt "chuỗi sâu nhất" phải tách pass cha thành đoạn (Load/Store giữa hai lần ghép) để dùng lại target. Cách đó tăng số pass, và trái K13 khi pass cha 4 mẫu (attachment `Discard`, cấm `Load`) | V1 dùng (A): một pass mỗi lớp, thứ tự hậu tố. Đỉnh = Σ target sống cùng lúc theo `Lifetimes::peak_bytes`, và bằng **đúng** mô hình CPU độc lập (I-L6a). Ví dụ S20 (20 lớp 400×300 dp ở 1,5x, bố trí 7.2, mọi lớp trong đích): 20 × 600 × 450 × 4 = 21.600.000 B ≈ 20,6 MiB (tính). Phương án (B) tách pass là việc sau V1. Theo tiêu chí cũ, S20 (anh em, không lồng) chỉ được 1.080.000 B: (A) gấp 20 lần. **Q-L1 đã quyết (chủ dự án, 2026-12-20): duyệt (A) cho V1.** Tiêu chí bộ nhớ của V1 = đỉnh Σ target sống cùng lúc theo mô hình; chênh 20 lần so tiêu chí cũ (1.080.000 B so 21.600.000 B ở S20) được ghi nhận, không phải đạt tiêu chí cũ. Tối ưu tái sử dụng target sau V1: issue #174. N-4 là tiêu chí xác định (7.1) |
| C-L2 | ADR 0019 QĐ-8 (`0019:250`), bảng 2 (a)/(b) (`0019:276-277`), 8.2 "Phục hồi" (`0019:817-822`) | Phục hồi `B_eff` và thử lại phần tử lùi dựa vào ADR 0015 QĐ-15: `deficient`, `quality_used`, `budget_generation`, `T_RETRY`, khung `RedrawReason::QualityRetry`. **Không có trong mã**: grep `deficient`, `quality_used`, `QualityRetry`, `RedrawReason`, `budget_generation`, `T_RETRY` dưới `src/` đều rỗng. WP-GRAD đã gặp cùng chỗ hở (G-9) và lùi bằng `drop_mark` (damage toàn khung khung sau, `gpu/context.rs:903`). Cách đó không có hạn đánh thức, nên cửa sổ đứng yên không bao giờ thử lại | **Q-L2 đã quyết (chủ dự án, 2026-12-20): chọn (a).** WP-LAYER cài QĐ-15 **tối thiểu** ở bước riêng b9 (3.12), cùng điểm tiêm OOM (C-L3), đủ cho X15 và X18; b10 (`B_eff`) đi sau b9. QĐ-15 đầy đủ thuộc WP sau (3.12, 8.4) |
| C-L3 | ADR 0019 X15, X18: "điểm tiêm lỗi sau cấp phát của ADR 0015 (T-ledger, T-pin)" | Không có điểm tiêm OOM cấp khung. Test hiện có chỉ dựng tay `DrawReport` (`gpu/frame.rs:285`, `:311`, `:321`). Đường thật: `out_of_memory` (`gpu/frame.rs:91`, `:112`), scope (`gpu/scope.rs:8`, `:22`), offscreen (`offscreen.rs:490`) | Thêm móc `#[cfg(test)]` thay kết quả scope của khung (một lần hoặc kéo dài). Không đổi API (b9) |
| C-L4 | ADR 0015 QĐ-3, QĐ-4: một sổ duy nhất, loại `EffectTransient` | `ResourceLedger` có `ResourceKind::EffectTransient` (`resource/ledger.rs:155`), nhưng chỉ kho texture của ứng dụng dùng sổ này (`gpu/textures.rs:79`). Pool target (viewport, attachment, `R`) đi đường cũ: `Demand` (`resource/mod.rs:279`) so `ResourceBudget`, cộng hạn mức `GpuLayer` của `MemoryLedger` (`gpu/targets.rs:163`) | Target lớp đi **đường của viewport hôm nay**: `Demand`, thang thả mục rảnh, `TargetKind::Layer` mới (`gpu/targets/book.rs:182` đã ghi "WP sau thêm `EffectTransient`, `Layer`"). `B_eff` áp ở `FramePlan` **trước** `Demand` (8.2). Chuyển pool sang `ResourceLedger` ngoài phạm vi. Ghi để PM biết |
| C-L5 | ADR 0019 QĐ-12, X14(e): một hàm chung `effect_chain_bounds` | Hàm hiện có chỉ cho bóng của rect: `effect_chain_bounds(rect, scale, outer)` (`gpu/shadow.rs:325-337`). Chưa có chuỗi `Effect` | V1 không có `Effect` (C-L6), nên lề hiệu ứng của lớp = 0. Biên lớp = hợp biên `paint` của nội dung (bóng của rect vẫn đi qua `effect_chain_bounds` có sẵn). WP-BLUR tổng quát hoá hàm cho danh sách `Effect` (mục 9) |
| C-L6 | ADR 0019 4.3 (`with_effects`, `effects()`), mục 9 (`0019:851`) | 4.3 đặt `with_effects`/`effects()` trên `LayerPrimitive`, nhận `Effect` (4.4, sáu biến thể). Mục 9 vừa đề xuất "WP-LAYER: `Layer`, `Blur`/`DropShadow` khai báo nhưng chưa có thì lùi…" vừa cấm công khai kiểu chưa vẽ được, trừ khi phương án lùi đã cài và có test. Công khai `Effect` ở đây buộc WP này cài và test phương án lùi của cả sáu hàng QĐ-8 (X4 mỗi hàng), gồm `Backdrop` (màu lùi trong hình) | **Q-L3 đã quyết (chủ dự án, 2026-12-20): hoãn sang WP-BLUR.** V1 **không** công khai `Effect`, `with_effects`, `effects()`; WP-BLUR thêm cùng lúc vẽ được `Blur`. Bên trong vẫn để chỗ cho danh sách hiệu ứng (3.3) |
| C-L7 | ADR 0019 QĐ-3 (`0019:147-165`), Q24 | Mã chỉ có một tầng con: `LayerBuild.children` phẳng, comment "Chỉ lớp chính có (viewport không lồng)" (`gpu/draw.rs:128-158`). Viewport trong viewport bị bỏ (`display_list.rs:15`; `viewports_skipped`). ADR cho lớp lồng tới `MAX_LAYER_DEPTH` = 8 và lớp trong nội dung viewport (`0019:165`). Viewport **trong** lớp: ADR không nói | Cây target trải theo thứ tự hậu tố (3.5). Viewport trong lớp được vẽ. Tầng viewport tính theo đường đi, lớp không tính: viewport trong viewport vẫn bị bỏ như hôm nay, kể cả khi có lớp xen giữa. Q-L7: PM quyết 2026-12-20 theo khuyến nghị |
| C-L8 | ADR 0019 QĐ-3: "Toạ độ nội dung là toạ độ của cha" (`0019:120`) | Mọi shader lá tính NDC từ toạ độ pixel và cỡ đích trong instance: `rect.wgsl:7`, `:29-30`; `paint_rect.wgsl:36-37` (`:108-110` ghi rõ "Thêm viewport/offset… phải xem lại"); `text.wgsl:7`, `:28`; `shadow.wgsl:38`, `:137`. `path.wgsl:13`, `:26` nhận NDC tính sẵn. Viewport tránh được vì nội dung có toạ độ riêng. Target lớp nhỏ hơn đích nên phải trừ **gốc của lớp** ở mọi instance. Không dùng `set_viewport`: theo hiểu biết của người viết, WebGPU kiểm viewport nằm trong attachment (chưa kiểm) | Gốc nguyên pixel, trừ lúc ghi instance (3.6). Shader có sẵn không đổi |
| C-L9 | ADR 0019 QĐ-3 (`0019:143`): vùng target = biên `paint` ∩ (clip tổ tiên ∩ đích) | Biên phải biết **trước** khi cấp target và ghi instance, nhưng `build_layer` (`gpu/draw.rs:1211`) ghi byte ngay trong một lượt, và chữ cần layout mới biết biên | Một lượt tính biên bảo thủ trên CPU đi trước. Nếu lúc dựng thấy mực tràn biên, dựng lại một lần (3.6). Chi phí lượt biên: chưa đo: cần home1 (b3 riêng, b4 trong khung) |
| C-L10 | `ENGINE-FX-PLAN.md:140`, X5: khớp tham chiếu CPU ≤ 3/255 | Target lớp là sRGB 8 bit, alpha lưu 8 bit tuyến tính. Mô hình khoảng làm tròn (tính, A.1): 20.000 ca màu và alpha ngẫu nhiên cho bề rộng khoảng p50 1, p99 3, lớn nhất 5 mã (kết quả tìm kiếm, không phải cận); 0,03 % ca vượt 3. Nguồn là các lần ghi trung gian nằm gần điểm hoà, nhất là alpha gần 1 trên nền sáng. Bằng chứng tách theo ngưỡng (layerplan-fix5, review r5): **±1**: ≥ 1 % ca bề rộng ≥ 3 (p99), nên **một** tham chiếu ±1 (phủ 3 mã) không phủ được cả hai đầu khoảng: so với một giá trị ±1 không khả thi (cùng loại C-13 của WP-MSAA). **±3**: bề rộng lớn nhất 5 **không** bác ngưỡng 3: khoảng `[153, 158]` của ca tệ nhất (A.1) vẫn có tham chiếu 155 hoặc 156 cách mọi đầu ≤ 3. Phản ví dụ trực tiếp cho ±3 chỉ có khi tham chiếu là lý tưởng `f64`: ca `k = 50` (A.10 (1b)) cho khoảng `[0, 0]`, lý tưởng 4 (suy ra từ mô hình bằng `Fraction`, chưa đo GPU). Với tham chiếu là điểm giữa khoảng 8 bit: chưa có phản ví dụ, cũng chưa có cận | Oracle là **khoảng** (6.1): GPU phải nằm trong `[lo − 1, hi + 1]` ở mọi pixel. Golden dùng cảnh "chắc" (bề rộng 0): ở đó ≤ 3/255 khả thi, kỳ vọng ≤ 1. So với lý tưởng `f64` chỉ ở pixel golden; nơi khác lý tưởng là số đo, không cổng (6.1). **Q-L11 đã quyết (chủ dự án, 2026-12-20): duyệt oracle khoảng độc lập.** Tiêu chí ≤ 3/255 của `ENGINE-FX-PLAN` giữ cho golden (G-L1, G-L3: lý tưởng = `lo = hi`); mọi pixel khác dùng khoảng (G-L2); sai lệch với `f64` lý tưởng được ghi nhận (phản ví dụ `k = 1`, `k = 20`, `k = 50`), ĐO-L3 chỉ là số đo. ADR 0019 X5 cập nhật ở PR tài liệu riêng (mục 0) |
| C-L11 | ADR 0019 mục 6, `ENGINE-FX-PLAN.md:140` "lavapipe + RTX" | Ngân sách ms (20 lớp ≤ 0,3 ms ở 1080p) chỉ nghiệm thu được trên RTX (nợ #116) | Merge với nhãn "ngân sách chưa nghiệm thu" (FX mục 6 cổng 4) nếu chưa có số RTX |
| C-L12 | ADR 0019 8.1 ĐO-OOM, 8.2 điều kiện (3) | OOM thật cần GPU thật (RTX qua `gpu-run`, lịch Q7). Tạo OOM trên llvmpipe ở home1 sẽ ép RAM của một máy dùng chung | WP-LAYER có thể merge mã (PM lập lịch, `0019:843`) nhưng **chưa nghiệm thu** tới khi ĐO-OOM có số. Không chạy ĐO-OOM trên home1 |
| C-L13 | ADR 0019 QĐ-3 (`0019:146`) và QĐ-10 (`0019:292`) | QĐ-3 nói `layers_culled` cho lớp rỗng hoặc ngoài đích. QĐ-10 ghi `layers_culled` (rỗng/ngoài đích/`opacity == 0`). ADR không nói lớp **lùi** được đếm ở bộ đếm nào | Đếm theo QĐ-10. Đề xuất phân hoạch (3.13): mỗi lớp được gặp rơi vào đúng một trong `layers`, `layers_flattened`, `layers_culled`, hoặc "lùi" (chỉ đếm `effects_skipped`). Q-L6: PM quyết 2026-12-20 theo khuyến nghị |
| C-L14 | ADR 0019 QĐ-3 (`0019:146`): "Lớp có hình mà không có nội dung (tấm kính trơn) **không** rỗng" | Câu này đúng vì `Backdrop`. Ở V1 không có `Backdrop`: lớp có hình, không nội dung, cho `out = B` (công thức `0019:134` với `C' = 0`, `N := B`), không có gì để vẽ | V1 đếm `layers_culled`, không target. Ghi trong rustdoc. WP-BACKDROP đổi khi có `Backdrop`. Q-L6: PM quyết 2026-12-20 theo khuyến nghị |
| C-L15 | ADR 0015 QĐ-4 bước 5 "hạ chất lượng" | Lớp không hiệu ứng không có bậc hạ (QĐ-8 chỉ cho blur/backdrop bậc độ phân giải) | Thiếu chỗ ⇒ lùi cả lớp (QĐ-8 hàng `Layer`). `effects_degraded` không tăng vì lớp |
| C-L16 | ADR 0019 X2 dùng `layer_depth()` | 4.3 không liệt kê `DisplayList::layer_depth()`; `depth()` thì đang công khai (`display_list.rs:911`) | **Q-L4 đã quyết (chủ dự án, 2026-12-20): `layer_depth()` giữ `pub(crate)`** (test X2 nằm trong crate); không công khai trong WP này |
| C-L17 | `ENGINE-FX-PLAN.md:140`: tệp chạm `display_list.rs`, `gpu/plan.rs`, `gpu/draw.rs`; ước lượng 2,5 (2–4) V | Thêm `gpu/targets/book.rs`, `gpu/targets.rs`, `profile.rs`, `resource/mod.rs`, `error.rs`, `offscreen.rs`, `gpu/frame.rs`, `gpu/scope.rs`, shader mới `gpu/layer.wgsl`, mô hình CPU mới, và (Q-L2 (a), b9) vòng lặp `platform`/`headless` cho khung `QualityRetry`. Ước lượng 2,5 V có thể thấp | PM xem lại ước lượng sau b0 (Q-L10, PM quyết 2026-12-20) |
| C-L18 | ADR 0017 QĐ-8 "Lớp và hiệu ứng" (`0017:447-450`), X10 "WP-LAYER sau E-D3" | Đường P hôm nay vẽ cả đích: `RenderPath::RetainedPartial => PlanPath::Partial(PixelRect::full(physical))` (`gpu/draw.rs:437`). E-D3b chưa có | Damage của lớp được **ghi** (khối nguyên, cũ ∪ mới) và kiểm qua bộ đếm damage và oracle CPU. Ảnh P bằng F bằng D được kiểm (X10 vế ảnh). Phần "P chỉ vẽ vùng hỏng" chờ E-D3b (mục 9) |

## 2. Hiện trạng thật của mã (`adea5f5`)

### 2.1 Bảng hiện trạng (suy ra từ mã)

| Hạng mục | Có gì | Thiếu gì cho WP-LAYER |
|---|---|---|
| `Primitive` | `display_list.rs:689-703`: `Rect`, `Text`, `Viewport`, `Clip`, `Segment`, `Path`. `#[non_exhaustive]` | `Layer`. Thêm biến thể là cộng thêm |
| Lồng và độ sâu | `nested` (`:707`), `nesting` (`:718`), `limit_content` (`:734`); `DisplayList { depth (:767), too_deep (:770) }`; `Drop` lặp (`:773`), `PartialEq` (`:797`), `push` kẹp (`:859`), `depth()` công khai (`:911`), `too_deep` (`:916`), `limit_depth` (`:924`), `max_clip_depth` (`:949`), `has_text` (`:965`), `iter_flat` (`:1025`). `MAX_CLIP_DEPTH` = 16 (`:36`), `MAX_SEGMENT_DEPTH` = 64 (`:75`). Hook đột biến `DEPTH_MUTATION`/`MutationGuard` (khoảng `:1591`) | `layer_depth`, `MAX_LAYER_DEPTH`, nhánh `Layer` trong mọi hàm trên |
| Kiểu lớp | `SegmentKey(pub u64)` (`:563`), `SegmentPrimitive::new` (`:628`), `ClipGroup::new` (`:520`), `ViewportPrimitive::new` (`:479`) | `LayerPrimitive`, `LayerShape`, `CacheHint`, `push_layer` |
| Hiệu ứng | `graphics/effect.rs`: `MAX_EFFECT_SIGMA_DP` (`:15`), `SIGMA_IDENTITY_PX` (`:26`), `BoxShadow` (`:87`) | `Effect` và tham số (hoãn sang WP-BLUR, C-L6, Q-L3) |
| Lỗi | `Error` `#[non_exhaustive]`, có `InvalidClip`, `InvalidGradient` | `Error::InvalidEffect(String)` |
| Biên hiệu ứng | `reach_px` = ⌈3σ⌉ (`gpu/shadow.rs:292`), `EffectBounds` (`:303-321`), `effect_chain_bounds` cho bóng rect (`:325-337`), `clip_quad` (`:341`) | Biên nội dung của cả một `DisplayList` (lượt biên, 3.6) |
| Kế hoạch khung | `gpu/plan.rs`: `TargetRef{Surface, Transient, Persistent}`, `Load`, `Store{Store, Discard}`, `LayerIndex(u32)` ("lớp chính hoặc một viewport"), `PassWork{Draw, Copy}` (comment "WP sau thêm Downsample, Blur, Composite (C-8)"), `PassGroup{Scene, Viewport}` (`COUNT` = 2), `PassDesc` (`:85-95`), `PlanErrorKind` K1–K13, `MAX_TRANSIENTS` = 1 << 16, `Lifetimes{spans, peak_bytes}` (`span()` ghi "Người nhận: WP-BLUR"), `FramePlan::{declare, push, viewport (:306-325), draw_last_through, root_samples, root (:354-400), validate (:407)}` | Nút lớp trong kế hoạch (pass vẽ vào target lớp, `Clear` trong suốt). Có thể thêm `PassGroup::Layer` (3.5) |
| Pool target | `TargetPool::{acquire (targets.rs:196), ensure_scene, release_idle, release_next_idle, end_frame, attach (:163)}`; `TargetKind{Viewport, Scene, MsaaAttachment}` (`targets/book.rs:184`); `FramePins` | `TargetKind::Layer` |
| Dựng lớp | `LayerBuild` (`gpu/draw.rs:128-158`): byte rect/paint/bóng/glyph/màu/blit, đỉnh/chỉ số path, `children: Vec<ChildLayer>` phẳng, `allow_viewports`, `records_damage`, `scene_live`. `add_list` (`:1495-1712`): nhánh viewport (`:1558-1682`) xin `Demand`, thang `release_idle_attachments` → `release_idle_viewports`, thiếu ⇒ `viewports_skipped` + `over_budget`, `acquire(TargetKind::Viewport)`, `build_layer(.., false, ..)`, ghi instance blit, `BatchKind::Viewport`, `record_leaf(quad)`. `layer_flags` (`:968`), `frame_plan` (`:986-1068`), `inject_plan_fault` (`:1101`), `encode_plan` (`:1127`), `build_layer` (`:1211`), `encode_pass` (`:1265`), `record_leaf` (`:1485`). `BLIT_TINT` = [1; 4] (`:92`) | Cây lớp lồng, gốc toạ độ, hệ số opacity cho phương án lùi |
| Ghép | `gpu/blit.wgsl`: tint thẳng đổi sang premultiplied rồi nhân cả RGBA; pipeline blend premultiplied | Opacity nhóm **không hình** dùng lại được: tint (1, 1, 1, o) cho `o · C'` premultiplied, tức `(o · C') over B` (suy ra từ mã). Mặt nạ SDF cần shader mới |
| Bộ đếm khung | `profile.rs`: `passes` (`:252`), `effects_skipped` (`:266`), `effects_degraded` (`:270`), `shadows` (`:274`), `targets_created` (`:346`, doc ghi viewport/attachment/`R`), `transient_peak_bytes` (`:351`, doc ghi "`R` không tính"), `pinned_over_quota_bytes` (`:357`) | `layers`, `layers_flattened`, `layers_culled`, `effect_budget_bytes`, `effect_budget_probe`; sửa doc của `targets_created`, `transient_peak_bytes` |
| Chẩn đoán | `resource/mod.rs`: `over_budget` (`:131`), `nested_too_deep` (`:136`), `effects_skipped` (`:143`), `effects_degraded` (`:149`), `paths_dropped` (`:155`), `paths_deferred` (`:159`). `ResourceBudget::default()` = 1 GiB / 1 GiB (`:97-100`) | Bốn bộ đếm `effect_budget_*` |
| Ngân sách khung | `gpu/context.rs`: `note_transient_peak` (`:440`), `targets_created` = `created − mark` (`:501`), `drop_mark` (`:903`) | `B_eff`, bản ghi `U_k`, nhãn khung (3.11) |
| Kết quả khung | `gpu/frame.rs:91` `out_of_memory`; `:112` (`out_of_memory || held_over_budget` ⇒ `ResourceExhausted`); `offscreen.rs:490` (OOM ⇒ `Err(Error::Budget("GPU out of memory: …"))`); `offscreen.rs:580` `set_budget` | Điểm tiêm OOM (C-L3); nối kết quả vào `B_eff` |
| Thời gian | `time.rs`: `trait Clock` (`:23`), `SystemClock`, `ManualClock` (`:66`); `Context::request_redraw_after` (`runtime/context.rs:79`); hạn đánh thức của vòng lặp (`platform/mod.rs:476`, `runtime/scheduler.rs:78`) | Lịch `T_RETRY`, khung `QualityRetry` (C-L2) |
| Mẫu MSAA | `samples.rs:66` `choose_samples`; `single_sample_plan` khi attachment hỏng | Số mẫu theo pass của lớp (3.9) |

### 2.2 Golden và tham chiếu CPU hiện có (đếm từ tệp)

- `tests/golden/`: 17 ảnh GPU (chữ, hình, viewport) cộng thư mục `cpu/`. Không ảnh nào có lớp.
- `tests/golden/cpu/`: 21 tệp, tổng 84.000 B. Trần của test là < 100 KiB = 102.400 B (`graphics/golden_cpu.rs:832`),
  nên còn 18.400 B (tính).
- `graphics/golden_cpu.rs`: `CPU_TOLERANCE` = 1, `OUTLIER_LIMIT` = 64, mã hoá sRGB, tham chiếu 4 mẫu. `graphics/path_ref.rs`
  (`compare`, `compare_masked`), `graphics/shadow_ref.rs`.
- **Chưa có tham chiếu CPU cho ghép lớp, opacity nhóm hay mặt nạ SDF của lớp: cần mới** (b1).
- A/B: `tests/offscreen/rt1_ab.rs` có 82 ca (58 ca `rt1_ab_images` cộng `short_pool`), chạy `--ignored`, so sha256.

### 2.3 Số chưa có (chưa đo: cần home1)

b0 chạy trên `main` trước mọi thay đổi, nên chỉ đo được **baseline**. Số cần mã của WP đo ở bước đầu tiên có mã đó.

| Số | Bước | Ghi chú |
|---|---|---|
| `ε_q` của kênh alpha khi ghi target `*Srgb`, llvmpipe/WARP (kênh màu đã có 0,3997 trên llvmpipe home1, WP-PATH A.12) | b0 | Không cần lớp: bench tạm ghi rect vào target |
| `render`, `encode_ns` và biến thiên của **S20-thẳng** (cùng nội dung S20 đặt thẳng, không `Layer`) | b0 | Baseline và độ phân giải đo, để đặt số vòng ABBA |
| 82 sha256 của `rt1_ab` và bộ đếm có sẵn (trường tất định) của từng ca | b0 | Gốc cho I-L1 (6.3: `rt1_ab` hôm nay chỉ ghi ảnh) |
| `size_of::<Primitive>()`, `size_of::<RectPrimitive>()` **trước** | b0 | |
| `size_of::<Primitive>()` **sau** khi thêm `Layer` | b2 | b2 thêm biến thể; tăng so với b0 thì nêu trong PR b2 (có thể `Box` nội dung lớp, Q cho chủ dự án) |
| Chi phí `content_bounds` (µs mỗi lớp, mỗi lá) trên S20 | b3 | b3 thêm hàm; bench `cfg(test)` CPU |
| `render`, `encode_ns` của S20 so S20-phẳng (`o = 1`, làm phẳng), 3 lượt × 200 khung; chi phí lượt biên trong khung | b4 | Bước đầu tiên vẽ được lớp |

## 3. Thiết kế

### 3.1 API công khai (chỉ mục ADR 0019 đã duyệt)

**Phác thảo chữ ký, không biên dịch nguyên văn:** thân hàm lược thành `;`, thiếu `///` và `use`. Derive ghi đủ vì là
một phần API (`Default` cần cho `#[default]`; `Copy` cần vì `cache_hint` trả theo giá trị; `Rect`, `SegmentKey` đều
`Copy`, `geometry.rs:22`, `display_list.rs:562`). `LayerShape` KHÔNG `Copy` (#243, sửa 2026-12-22): hình path sẽ giữ
`Arc`, bỏ `Copy` sau khi công khai là phá API.

```rust
// display_list.rs
pub const MAX_LAYER_DEPTH: usize = 8;                 // đề xuất, Q17; chốt ở WP (không freeze)
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive] pub enum LayerShape { #[non_exhaustive] RoundedRect { rect: Rect, radius: f32 } }
impl LayerShape { pub fn rounded_rect(rect: Rect, radius: f32) -> Result<Self, Error>; }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive] pub enum CacheHint { #[default] None, Retain(SegmentKey) }
#[derive(Debug, Clone)]   // PartialEq viết tay như SegmentPrimitive (display_list.rs:649): Arc::ptr_eq trước, rồi so sâu
pub struct LayerPrimitive { /* riêng tư */ }
impl LayerPrimitive {
    pub fn new(content: impl Into<Arc<DisplayList>>) -> Result<Self, Error>;   // vượt MAX_LAYER_DEPTH ⇒ InvalidEffect
    #[must_use] pub fn with_shape(self, shape: LayerShape) -> Self;
    #[must_use] pub fn with_opacity(self, opacity: f32) -> Self;                 // kẹp [0, 1], NaN ⇒ 0
    #[must_use] pub fn with_cache_hint(self, hint: CacheHint) -> Self;
    pub fn content(&self) -> &Arc<DisplayList>;
    pub fn shape(&self) -> Option<&LayerShape>;
    pub fn opacity(&self) -> f32;
    pub fn cache_hint(&self) -> CacheHint;
}
// enum Primitive { …, Layer(LayerPrimitive) }
impl DisplayList { pub fn push_layer(&mut self, layer: LayerPrimitive); }
// error.rs: Error::InvalidEffect(String)
// profile.rs FrameStats: layers, layers_flattened, layers_culled: u32; effect_budget_bytes: Option<u64>;
//                        effect_budget_probe: bool
// resource/mod.rs Diagnostics: effect_budget_lowerings, effect_budget_restores,
//                              effect_budget_probe_failures, effect_budget_floor_hits: u64
```

- Kiểu số của ba bộ đếm lớp (`u32` hay `u64`) theo tiền lệ `shadows: u32` (`profile.rs:274`); chọn ở b4.
- **Đã quyết (mục `pub` ngoài 4.3 hoặc chưa rõ WP nào; 8.2, 2026-12-20):** `with_effects`, `effects()`, `Effect`:
  **hoãn sang WP-BLUR** (Q-L3, chủ dự án); `DisplayList::layer_depth()`: **`pub(crate)`** (Q-L4, chủ dự án);
  `FrameStats::effects_deficient`, `effects_retried` (ADR 0015 QĐ-15, ADR 0019 QĐ-10): thêm ở b9 cùng QĐ-15 tối thiểu
  (Q-L2 (a); Q-L5, PM); `effect_passes` (ADR 0015 QĐ-12; V1 không có pass hiệu ứng): WP-BLUR thêm (Q-L5, PM); "target
  tái dùng" (không ADR nào có): bộ đếm `pub(crate)` cho test, không công khai (Q-L5, PM).
- **Mục công khai sau b8** (ngoài đợt cuối b8 dưới): `effects_deficient`, `effects_retried` công khai ở b9 (bộ đếm của
  QĐ-15 tối thiểu); `effect_budget_bytes`, `effect_budget_probe`, `Diagnostics::effect_budget_*` công khai ở b10 cùng
  `B_eff`. Cả hai là trường cộng thêm của struct `#[non_exhaustive]` có trong ADR 0019 QĐ-10, 4.5.
- `iter_flat` trả `Primitive::Layer` như một nút đục, không đi vào nội dung (ADR 0019 mục 7 (1), M-10).
- Thứ tự công khai: kiểu và hàm dựng ở b2 là `pub(crate)`; mỗi mục đổi sang `pub` **cùng lúc** engine vẽ được nó **và**
  phương án lùi của nó có test (bài học G-3 của WP-GRAD; ADR 0019 mục 9, mục 0 ở trên). Nguyên tắc áp cho **mọi tổ hợp
  mà ứng dụng dựng được** bằng API đó, không chỉ cho từng kiểu riêng lẻ.
  - **Một đợt, cuối b8** (layerplan-fix2 thay hai đợt b4/b5 của fix1): `MAX_LAYER_DEPTH`, `LayerPrimitive` (gồm
    `with_shape`/`shape`), `LayerShape`, `CacheHint`, `push_layer`, ba bộ đếm lớp của `FrameStats`; cùng `SDK.md`,
    `RELEASE_NOTES.md`, CODEMAP. b2–b8 giữ mọi mục này `pub(crate)` (trừ `Error::InvalidEffect`, b2).
  - **Lý do.** `LayerPrimitive::new(content)` nhận một `DisplayList` bất kỳ, nên ngay khi công khai, ứng dụng dựng được:
    lớp trong lớp tới 8 tầng, viewport trong lớp, lớp trong viewport, path trong lớp (MSAA theo pass), lớp lùi chứa lớp con
    có target, và lớp trong khung retained (`OffscreenConfig::with_retained_target`, công khai). Hành vi và test của các tổ
    hợp đó có ở b6 (lồng, viewport, MSAA theo pass, `layer_rebuild_keeps_child_target`), b7 (lùi lồng,
    `fallback_parent_half_child_target_half`) và b8 (damage của lớp; đường C "chỉ chép `R`" có thật,
    `gpu/retained/policy.rs:510`, nên damage thiếu ⇒ ảnh cũ). Công khai ở b4 như fix1 là công khai các tổ hợp chưa xác định
    hành vi: cùng lý do fix1 đã dùng để hoãn `LayerShape` sang b5, nay áp rộng hơn. Phương án khác (đưa vẽ lồng, viewport,
    MSAA theo pass, lùi lồng và damage tối thiểu vào b4) làm b4 (đã L) gộp b6–b8; bác bỏ.
  - **Giá:** `macon-ui` dùng được lớp từ b8 thay vì b4. Mã b4–b7 vẫn merge được (nhãn "chưa nghiệm thu", Q-L9), có test
    trong crate qua API `pub(crate)`.
  - Lùi của lớp không hình cài ở b4 cho mọi loại **lá** của V1 (`alpha_scale` qua rect, viền, bóng, gradient, path, chữ),
    test `fallback_b4_budget_denied_matches_scaled_direct`, `fallback_b4_real_budget_denied`, `fallback_after_build_denied`
    (3.10); lùi có hình ở b5 (`fallback_shape_scissors_bbox`); tint viewport và tint ghép lớp con trong lớp lùi ở b6, cùng
    lúc viewport trong lớp và lớp lồng vẽ được (`fallback_b6_viewport_and_child_scaled`); lùi lồng ở b7. b4–b5 chưa vẽ
    `Viewport` hay `Layer` trong nội dung lớp (b4 vẽ một tầng): mọi phần tử như vậy trong nội dung lớp (dù lớp có target,
    làm phẳng hay lùi) bị bỏ và đếm ở bộ đếm `pub(crate)` `LayerCounters::nested_skipped` (như viewport trong viewport
    hôm nay, `gpu/draw.rs:1559-1563`); lớp mà D-L cull ở L3 (biên rỗng vì nội dung chỉ có phần tử như vậy) cũng đếm
    đúng số đó, như khi nội dung được vẽ (`layer_bounds::nested_skipped`, layerb4-fix6); L1 (`o = 0`) và L2 (ngoài vùng
    vẽ) không duyệt nội dung nên không đếm; test `layer_b4_skips_nested_content`,
    `layer_b4_nested_only_culled_counts_same`; b6 bỏ hạn chế, bộ đếm và test này. Khi công khai ở b8,
    mọi đường lùi đã có test.

### 3.2 Phạm vi V1 và những gì KHÔNG làm

Làm: `Primitive::Layer`; nhóm vẽ vào target tạm và ghép một lần với opacity; biên nội dung; clip của lớp (giao clip cha,
scissor nguyên pixel); hình `RoundedRect` có mặt nạ SDF; lớp làm phẳng; lớp rỗng, ngoài đích, `opacity == 0` không tạo
target; lồng tới `MAX_LAYER_DEPTH`; lớp trong viewport và viewport trong lớp; MSAA theo pass; damage khối nguyên; ngân
sách và thang từ chối; phương án lùi; `B_eff`; bộ đếm; `CacheHint` lưu mà không dùng.

KHÔNG làm ở V1:
- Mọi `Effect` (`Blur`, `DropShadow`, `ColorMatrix`, `Noise`, `Backdrop`, `Refraction`), `with_effects`, `effects()`
  và pass hiệu ứng: **hoãn sang WP-BLUR** (Q-L3, chủ dự án 2026-12-20). Không mở rộng phạm vi sang Blur/Glass.
- Dùng `CacheHint` (WP-FXCACHE). `LayerCache` không có mục nào; bước 2 của thang từ chối không có gì để đuổi.
- Hình khác `RoundedRect` (path, squircle), clip path.
- Biến đổi (transform), chế độ trộn khác src-over.
- Tách pass cha để đỉnh bộ nhớ chỉ bằng chuỗi sâu nhất (C-L1 (B); tái sử dụng target sau V1, #174).
- Target `Rgba16Float`.
- Giữ nội dung target lớp qua khung (pool chỉ dùng lại **texture**, không dùng lại nội dung).
- Đường P chỉ vẽ vùng hỏng (E-D3b).
- Web: chạy trên trình duyệt, thứ tự kết quả đảo (X15 (d), X18 (6)) chờ E-W1b. V1 chỉ giữ biên dịch `wasm32`.
- Số ms trên RTX (#116), chốt `α` (WP-BLUR chốt nếu WP-LAYER chỉ báo số).
- Chuyển pool target sang `ResourceLedger` (C-L4). Viewport trong viewport (C-L7).

### 3.3 Mô hình dữ liệu và độ sâu (X2)

- `LayerPrimitive { content: Arc<DisplayList>, shape: Option<LayerShape>, opacity: f32, cache_hint: CacheHint,
  depth: usize }`. Dự trữ trường `effects` riêng tư, rỗng, để WP-BLUR thêm mà không đổi bố cục `Primitive` (`Effect`
  hoãn sang WP-BLUR, Q-L3).
- `DisplayList` thêm `layer_depth` (`pub(crate)`, Q-L4; số lớp lồng lớn nhất trên một đường, xuyên `Clip`, `Segment`, `Viewport`), cập nhật
  trong `push` cùng chỗ với `depth`, tính lại khi `limit_content` kẹp bỏ lệnh.
- `DisplayList` thêm `layer_count: u32` (số primitive `Layer` trong cây, đệ quy qua `Clip`, `Segment`, `Viewport`,
  `Layer`), cập nhật trong `push` cùng chỗ với `layer_depth` (nội dung viewport gán thẳng: tính ở `push`), tính lại khi
  `limit_content` kẹp. Chỉ dùng cho danh tính lớp của R-L (3.12); `pub(crate)`. **Tràn (layerplan-fix5, review r5):**
  mọi phép cộng là `saturating_add` (lớp: `1 + content.layer_count`; `Clip`, `Segment`, `Viewport`: `content.layer_count`),
  nên `layer_count = min(số Layer thật, u32::MAX)` (bất biến "đúng hoặc bão hoà": tổng của các số đúng-hoặc-bão-hoà có
  một số hạng bão hoà thì bão hoà, ngược lại đúng). Tràn đạt được rẻ nhờ `Arc` dùng chung: 16 lần `push_layer` cùng một
  `Arc` mỗi tầng, 8 tầng (128 primitive) cho `Σ 16^k` (k = 1..8) = 4.581.298.448 > `u32::MAX` (tính); 7 tầng cho
  286.331.152 (đúng). Test b2 `layer_count_saturates_shared_arc` khẳng định cả hai số (kể cả sau `limit_content`).
- `LayerPrimitive::new`: `content.layer_depth() + 1 > MAX_LAYER_DEPTH` ⇒ `Error::InvalidEffect`, list không đổi.
- `Primitive::nesting` của `Layer` = `1 + content.depth`; `limit_content` kẹp nội dung bằng `Arc::make_mut`; `nested()`
  trả nội dung lớp (cho `has_text`, `Drop` lặp, `Debug`, `==`, `Clone`); `max_clip_depth` đi xuyên lớp.
- `ViewportPrimitive.content` công khai: độ sâu lớp của viewport tính ở `push`, từ `content.layer_depth()` lúc đó (ca gán
  thẳng trước `push_viewport` trong X2).
- `LayerShape::rounded_rect`: rect không hữu hạn hoặc rộng/cao `<= 0` ⇒ `InvalidEffect`; bán kính NaN ⇒ 0, kẹp
  `[0, min(w, h)/2]`.
- Hook `DEPTH_MUTATION` của E-D1 thêm năm biến thể của X2 (6.5).

### 3.4 Quyết định cho mỗi lớp lúc vẽ: bảng D-L (nguồn duy nhất)

layerplan-fix3 thay văn xuôi của bản trước (bước 1–5 ở đây, cộng các câu lặp lại ở 3.6, 3.8, 3.10, 3.13, 3.14, I-L3)
bằng **một** bảng. Ba vòng review (r1–r3) mỗi vòng lộ thêm một ca văn xuôi không phủ hoặc cho hai kết quả; mục khác chỉ
tham chiếu dòng của bảng này, không nhắc lại điều kiện.

**Ký hiệu.** Lớp `L` có cha `P` (gốc, viewport hay lớp khác), clip tổ tiên `K` (pixel, đã giao), đích `D`, scale `s`.
Mọi biên là hộp pixel, làm tròn ra ngoài, toạ độ khung.

- `o`: opacity đã kẹp lại lúc vẽ, ba lớp giá trị `o == 0`, `0 < o < 1`, `o == 1`.
- Hình: không hình; "rect lưới" (`RoundedRect` bán kính đã kẹp đúng 0, bốn cạnh nhân `s` là số nguyên chính xác); hình
  khác. `S` = hộp pixel của hình (không hình ⇒ cả mặt phẳng). `SKD = S ∩ K ∩ D`.
- `F` (làm phẳng được) := `o == 1`, không hiệu ứng, và (không hình hoặc rect lưới).
- `E_p`, `E_t`, `có chữ`: kết quả của lượt biên (3.6), kiểu `ContentBounds` dưới. `V_p = E_p ∩ SKD`, `V_t = E_t ∩ SKD`.
- `V` := hộp bao của `V_p ∪ V_t` (rỗng khi và chỉ khi cả hai rỗng). **Không** lấy `(E_p ∪ E_t) ∩ SKD` như bản trước: hộp
  bao của hợp phủ cả khe giữa hai phần, nên có thể khác rỗng khi cả hai phần đều nằm ngoài `SKD` (mô hình A.7 tìm ra; test
  `layer_bounds_union_of_clipped_parts`, PL-50).
- `I`: mực thật sau dựng, giao `SKD` (3.6 "Mực có hiệu lực"). `V' = (V ∪ I) ∩ SKD`.
- `pre_ok` := `kiểm(V)` ở 3.6 (i); `fin_ok` := `kiểm(c)` ngay trước `acquire` ở (iii)/(iv), `c` = cỡ target cuối (`V`
  hoặc `V'`). `kiểm` là **một** hàm, định nghĩa duy nhất ở 3.8 (thang đủ bước T, 0–4, gồm thả mục rảnh và bỏ `R`; không
  `acquire`). Bản fix3 ghi `pre_ok` là "bước 0–1 cộng `TooLarge`", trái 3.8 (review r4). `V = ∅` ⇒ không kiểm trước (cỡ 0
  luôn vừa).
- Ô rảnh cùng mô tả trong pool, tràn lần hai (`I₂ ⊄ V'`): chỉ đổi bộ đếm phụ, không đổi kết cục.

**Kiểu dữ liệu và hàm thuần.** Module mới `gpu/layer_decide.rs` (thuần dữ liệu, không wgpu, `pub(crate)`):

```rust
pub(crate) struct ContentBounds {          // giai đoạn A, từ content_bounds (3.6), trước mọi lần dựng
    pub(crate) proven: Option<PixelBox>,          // E_p
    pub(crate) text_estimate: Option<PixelBox>,   // E_t
    pub(crate) has_text: bool,                    // có lá chữ với chuỗi không rỗng (đệ quy qua Clip, Segment, Layer; không qua Viewport)
}
pub(crate) enum Ink { NotBuilt, Built(Option<PixelBox>) }   // giai đoạn B/C, từ LayerBuild.ink giao SKD
pub(crate) struct LayerFacts { bounds: ContentBounds, ink: Ink, /* o, hình, SKD, pre_ok, fin_ok, đã dựng lại */ }
pub(crate) enum Step { Cull, Flatten, Fallback, Build { v: Option<PixelBox> }, Acquire { rect: PixelBox },
                       Rebuild { v2: PixelBox } }
pub(crate) fn decide(facts: &LayerFacts) -> Step;
```

Giai đoạn xác định mực (dựng nội dung, đọc `ink`) tách khỏi quyết định cấp target: `decide` gọi lần một với
`Ink::NotBuilt` (giai đoạn A, trả `Cull`/`Flatten`/`Fallback`/`Build`), sau khi dựng gọi lại với `Ink::Built` (giai đoạn
B, trả `Cull`/`Acquire`/`Fallback`/`Rebuild`), sau khi dựng lại gọi lần ba (giai đoạn C, trả `Acquire`/`Fallback`). Mã
vẽ không tự quyết ngoài `decide`.

**Bảng D-L.** Đặt `G` := `o > 0`, `SKD ≠ ∅`, (`V_p ≠ ∅` hoặc có chữ), không `F` (lớp cần target). Điều kiện các dòng loại
trừ nhau từng đôi (không dựa vào thứ tự đọc).

| Dòng | Giai đoạn | Điều kiện | Kết cục | Số lần dựng | Target | Bộ đếm | Lá damage (3.14) | Test |
|---|---|---|---|---|---|---|---|---|
| L1 | A | `o == 0` | cull | 0 | — | `layers_culled` | `None` | `layer_cull_opacity_zero` (b4) |
| L2 | A | `o > 0`, `SKD = ∅` | cull | 0 | — | `layers_culled` | `None` | `layer_cull_outside_clip` (b4; ca có hình ở b5) |
| L3 | A | `o > 0`, `SKD ≠ ∅`, `V_p = ∅`, không chữ | cull | 0 | — | `layers_culled` | `None` | `layer_cull_empty_content` (b4; hình không nội dung, C-L14, ở b5) |
| L4 | A | `o > 0`, `SKD ≠ ∅`, (`V_p ≠ ∅` hoặc có chữ), `F` | làm phẳng: nội dung vẽ thẳng vào `P` như `ClipGroup` (scissor = hộp hình nếu có) | 1 (vào `P`) | — | `layers_flattened` | `ink ∩ S ∩ K` | `layer_flatten_matches_direct` (I-L2, b4), `layer_text_estimate_outside_clip_flattened` (b4) |
| L5 | A | `G`, `V ≠ ∅`, `pre_ok` sai | lùi trước dựng (3.10) | 1 (vào `P`, `alpha_scale`) | — | `effects_skipped`; `layer_denials` (i) | `ink ∩ S ∩ K` | `fallback_b4_real_budget_denied`, `fallback_b4_budget_denied_matches_scaled_direct` |
| L6 | B | `G`, (`V = ∅` hoặc `pre_ok`), `I = ∅` | cull sau dựng: bỏ byte instance | 1 (bỏ) | — | `layers_culled` | `None` | `layer_text_estimate_outside_clip_not_culled` (ca phụ, `V = ∅`), `layer_text_estimate_inside_clip_ink_outside_culled` (`V ≠ ∅`) |
| L7 | B | `G`, (`V = ∅` hoặc `pre_ok`), `I ≠ ∅`, `I ⊆ V`, `fin_ok` | `acquire` cỡ `V` | 1 | `V` | `layers`, `passes` +1, `targets_created` +1 nếu không có ô rảnh | `V` | golden `layer_opacity_*` (X5), `layer_texel_edges_exact`, `layer_bounds_union_of_clipped_parts`, `layer_content_larger_than_shape` (b5; `layer_rebuilds == 0`) |
| L8 | B | `G`, (`V = ∅` hoặc `pre_ok`), `I ≠ ∅`, `I ⊆ V`, `fin_ok` sai | lùi sau dựng: lá riêng phát lại vào `P` | 1 + phát lại | — | `effects_skipped`; `layer_denials` (iii) | `ink ∩ S ∩ K` | `fallback_after_build_denied` (b4), biến thể (iii) của `msaa_flag_follows_fallback_child` (b6) |
| L9 | C | `G`, (`V = ∅` hoặc `pre_ok`), `I ≠ ∅`, `I ⊄ V`, `fin_ok` (cỡ `V'`) | dựng lại một lần rồi `acquire` cỡ `V'` | 2 | `V'` | `layers`, `passes` +1, `layer_rebuilds` +1, `layer_overflow_after_rebuild` +1 nếu tràn lần hai, `targets_created` như L7 | `V'` | `layer_rebuild_once_on_overflow`, `layer_rebuild_budget_fits_one_target`, `layer_text_estimate_outside_clip_not_culled` (ca chính); `layer_content_larger_than_shape` đi dòng này **chỉ** khi áp đột biến PL-24/PL-40 (ca chuẩn là L7) |
| L10 | C | `G`, (`V = ∅` hoặc `pre_ok`), `I ≠ ∅`, `I ⊄ V`, `fin_ok` sai | dựng lại một lần rồi lùi | 2 + phát lại | — | `effects_skipped`; `layer_rebuilds` +1; `layer_denials` (iv) | `ink ∩ S ∩ K` | `layer_rebuild_budget_fits_v_only` |

Ràng buộc của đầu vào hợp lệ (dùng khi đếm tổ hợp, không dùng trong điều kiện dòng): không chữ ⇒ `E_t = ∅`; `SKD = ∅` ⇒
`V_p = V_t = ∅`; `I = ∅` ⇒ `I ⊆ V`; `V = ∅` và `I ≠ ∅` ⇒ `I ⊄ V`; không chữ ⇒ `I ⊆ V_p` (biên đã chứng minh bảo thủ).
Nếu ràng buộc cuối bị vi phạm (lỗi của lượt biên), bảng vẫn cho đúng một dòng (L9 hoặc L10: dựng lại).

**Kiểm bảng (tính, A.7).** Mô hình Python vét cạn 12 đầu vào (3 × 3 × 2^10 = 9.216 tổ hợp thô, 2.448 hợp lệ): mọi tổ hợp,
kể cả 6.768 tổ hợp vi phạm ràng buộc, khớp **đúng một** dòng; mọi dòng có tổ hợp. Cài đặt thứ hai, viết độc lập theo thủ
tục của 3.6 với hình học hộp nguyên (không đi qua đầu vào bool), so trên 100.000 ca ngẫu nhiên: 0 ca lệch (kết cục, số lần
dựng, hộp target). Cùng 100.000 ca chạy với văn xuôi r2 nguyên văn: 8.796 ca khác bảng, ba nhóm: (a) `V = ∅`, có chữ, `F`
(văn xuôi r2 cho cull/`acquire`/lùi theo bước 3, bảng cho làm phẳng; review r3), (b) `V ≠ ∅`, `I = ∅` (văn xuôi r2
đi tiếp tới `acquire` hoặc lùi thay vì cull; review r3), (c) cùng kết cục nhưng target hoặc kết quả ngân sách khác do `V` lấy hộp bao của
`E_p ∪ E_t` trước khi giao (mới, fix3).

**Bỏ hai mâu thuẫn r3.** Làm phẳng (L4) quyết ở giai đoạn A, trước khi biết mực: lớp `F` không có target nên không có gì
để tràn; mực ngoài clip bị scissor của `P` cắt. Vì vậy lớp `o == 1` không hình mà ước lượng chữ nằm ngoài clip được làm
phẳng (`layers_flattened == 1`), không dựng thử. `I = ∅` được kiểm **trước** `I ⊆ V` (L6 trước L7), nên lớp có
`V ≠ ∅` mà mực thật rỗng cũng bị cull sau dựng.

`K` của lớp con = `K` của cha ∩ hộp hình `S` của cha (nếu có) ∩ clip trong nội dung cha, toạ độ khung. `K` của con
**không** giao `V` của cha, nên quyết định của con không phụ thuộc `V` hay gốc `g` của cha (cần cho dựng lại, 3.6).

Mọi đầu vào của D-L chỉ phụ thuộc list, scale, clip, đích, trạng thái ngân sách và mực thật sau dựng, đều tất định; tập
lớp có target và cỡ của chúng dự đoán được (I-L6a). `targets_created` còn phụ thuộc ô rảnh của pool đầu khung (I-L6b).
Test CPU `layer_decision_table_exhaustive` (b3, trên `gpu/layer_decide.rs`) là bản Rust của A.7: vét cạn mọi tổ hợp,
khẳng định đúng một dòng và bằng một cài đặt thủ tục viết riêng trong test.

### 3.5 Cây target, thứ tự pass, gốc kế hoạch

- `LayerBuild.children` đổi thành cây nút `Viewport | Layer`. Mỗi nút có `LayerBuild` riêng. Trải phẳng theo thứ tự
  **hậu tố** vào danh sách lớp đã dựng: con trước cha, anh em theo thứ tự trong list.
- `frame_plan` (`gpu/draw.rs:986-1068`): mỗi nút có target sinh một pass `Draw` vào target của nó, `Load::Clear`
  (trong suốt), `Store::Store`, rồi pass của cha, rồi gốc. Ghép là một lệnh vẽ trong pass của cha (như blit viewport),
  không có pass `Composite` riêng ở V1. Mỗi lớp có target thêm đúng 1 pass (`passes`).
- `PassGroup`: thêm `Layer` để nhóm timestamp (ADR 0015 QĐ-12) không trộn pass lớp vào `Viewport`. `COUNT` thành 3; số
  query theo nhóm có trần (`gpu_passes_untimed`) nên cần kiểm ở b3 (chưa kiểm).
- `LayerIndex` vẫn là chỉ số trong danh sách hậu tố; comment "lớp chính hoặc một viewport" sửa thành "lớp chính, một
  viewport hoặc một lớp". Chỉ lớp có target có `LayerIndex`, nên nó **không** là danh tính của lịch thử lại (3.12 dùng
  `LayerOrdinal`).
- `validate` (K1–K13) không đổi luật. Thêm ca test: target lớp đọc sau lần ghi cuối, không pass nào đọc và ghi cùng
  target.
- `Lifetimes::peak_bytes` tính cả target lớp ⇒ `transient_peak_bytes`. Mô hình CPU độc lập (6.4) tính đỉnh từ **cây**
  (không gọi `Lifetimes`).

### 3.6 Gốc toạ độ và lượt biên

- **Hộp dựng** `W` của một lần dựng: `W = V` khi `V ≠ ∅`; `W = SKD` khi `V = ∅` (chỉ xảy ra khi có chữ; `SKD ≠ ∅` vì lớp
  thuộc `G` của D-L), nên `W` không bao giờ rỗng (review r4: bản trước cho cỡ đích = cỡ `V` = 0 ở lần dựng đầu); lần dựng
  lại dùng `W = V'`. `W` chỉ là khung toạ độ của lần dựng, không cấp target: target cuối vẫn cỡ `T_L` (`V` hoặc `V'`, D-L, 3.7).
  **Gốc** `g` = góc trên-trái của `W`, số nguyên pixel. Mọi lá trong nội dung lớp được ghi với toạ độ pixel trừ `g`
  **sau** khi nhân scale. Cỡ đích trong instance (NDC) = cỡ `W`; scissor kẹp vào `W`.
- **Miền và điều kiện chính xác của phép trừ** (bản trước ghi "chính xác khi toạ độ < 2^24": quá rộng, ví dụ
  `0,25 − 8.388.608 = −8.388.607,75` không biểu diễn được trong `f32`). Miền: `V ⊆ D` và cạnh đích ≤
  `max_texture_dimension_2d` (`offscreen.rs:683`; mặc định WebGPU 8.192), nên `0 ≤ g ≤ 2^13` mỗi trục. Với `x` là `f32`,
  `|x| < 2^24`, `g` nguyên trong miền đó:
  - `x ≥ g`: `ulp(x) ≤ 1` nên `g` là bội của `ulp(x)`; hiệu là bội của `ulp(x)` và `0 ≤ x − g ≤ x`, nên biểu diễn được:
    **chính xác**;
  - `g/2 ≤ x < g`: bổ đề Sterbenz: **chính xác**;
  - `x < g/2` (mép nằm trước gốc lớp hơn `g/2` px, kể cả toạ độ âm): **có thể làm tròn**, ví dụ `0,1 − 8.191` cần 13 bit
    phần nguyên cộng phần lẻ của `0,1f32`. Sai số ≤ `ulp(x − g)/2`, ≤ 2^-10 px khi `|x − g| < 2^14`. Mép đó nằm ngoài
    target hơn `g/2` px, nhưng shader rect tính tâm và nửa cỡ từ hai mép (`rect.wgsl:28-33`), nên sai số lan sang mép
    thấy được cùng cỡ.
  Điều kiện cần thật sự cho phép so **từng byte** giữa target lớp và vẽ thẳng là mạnh hơn: shader không bất biến tịnh tiến
  chính xác ngay cả khi phép trừ chính xác (`rect.wgsl:28-33` nới 1 px, tính tâm `x + w/2` và `local = pos − tâm` theo toạ
  độ tuyệt đối; NDC chia cho cỡ đích, khác giữa `D` và `V`), nên độ phủ mép có phần lẻ lệch cỡ `ulp` của toạ độ (≤ 2^-10
  px trong miền), đủ lật một lần làm tròn 8 bit. Vì vậy: khẳng định từng byte **chỉ** cho mép nguyên pixel
  (`layer_texel_edges_exact`, golden mép bội 2 dp, lùi với cha là gốc `g = 0`); mép có phần lẻ dùng mô hình khoảng (độ
  phủ `f64`, `ε_q` của 6.1 hấp thụ lệch nhỏ) và chữ dùng `T_d` ± 1 (6.1, 6.4).
- **Test** `layer_texel_edges_exact` (b4; bản trước chỉ nêu tên, không định nghĩa): canvas 64 × 32 dp nền trắng, scale 1,
  lớp `o = 0,5` không hình chứa rect đục `(220, 40, 40)` [10, 6]–[30, 26] dp (mép nguyên pixel, `V` = [10, 6]–[30, 26]
  px, `g` = (10, 6)). Kỳ vọng: target lớp (đọc qua móc) bằng **từng byte** vùng `V` của cùng rect vẽ thẳng trên nền
  trong suốt (mép nguyên nên không có lệch tịnh tiến của 3.6); ảnh cuối theo G-L2 (bề rộng 0); hàng và cột biên trong `V`
  đổi, hàng và cột ngay ngoài `V` không đổi (blit lấy đúng một texel, 3.7). Đột biến gốc lệch 1 pixel (PL-6: instance
  trừ `g + (1, 0)`, nên mọi lá dời **sang trái** 1 px trong toạ độ target) làm cột trái của rect (x = 10 px) rơi ra ngoài
  target (bị cắt) và cột biên **phải** của target (x = 29 px) trong suốt ⇒ đỏ (review r5: bản trước ghi ngược chiều).
- **Test** `layer_fractional_coords` (b4): lớp `o = 0,5` không hình, oracle G-L2 và I-L5, bốn ca: (a) mép rect phân số
  ngay ngoài clip nguyên (bản trước gọi "biên clip phân số" dù clip nguyên pixel; review r5): scale 1,25, `Clip`
  [32, 8]–[64, 40] dp (= [40, 10]–[80, 50] px, nguyên), rect [31,9; 12,3]–[50,1; 30,7] dp (mép trái 39,875 px,
  ngay ngoài clip, `g.x` = 40, `x ≥ g/2`); (b) gốc lớn: offscreen 8.192 × 64 px, scale 1, `Clip` [8.000, 0]–[8.192, 64]
  dp chứa lớp với rect [8.003,25; 16,5]–[8.100,75; 40,25] dp (`E` làm tròn ra ngoài nên `g.x` = 8.003, `x ≥ g`); (c) toạ
  độ âm và `x < g/2`: `Clip` [16, 0]–[48, 32] dp chứa lớp với rect [−10,75; 4,25]–[20,5; 30,75] dp (`g.x` = 16), và ca
  gốc lớn của (b) với rect từ `x = 0,1` dp tới 8.100 dp (`g.x` = 8.000, phép trừ làm tròn, tính bằng `struct` trong
  Python: `0,1f32 − 8.191` không biểu diễn được); (d) clip có cạnh phân số thật (layerplan-fix5): scale 1,25, `Clip` gốc
  (32,3; 8,5) dp cỡ (31,7; 32,3) dp (= gốc (40,375; 10,625), cỡ (39,625; 40,375) px), rect [30, 6]–[70, 46] dp phủ quá
  clip. `K` theo đúng quy tắc scissor có sẵn `PixelRect::from_clip` (`gpu/clip.rs:34-45`: gốc `round`, cỡ `ceil`): `K` =
  [40, 11]–[80, 52] px (tính bằng `struct` `f32`; mọi giá trị cách điểm làm tròn ≥ 0,125 px), nên `V = K`, `g` =
  (40, 11), target 40 × 41. Hàng 51 px nằm ngoài mép dưới thật của clip (40,8 dp = 51,0 px) nhưng trong `K`: được vẽ,
  như `ClipGroup` hôm nay; hàng 52 không đổi. Mô hình CPU tính `K` bằng cài đặt riêng của cùng quy tắc.
  Kỳ vọng mọi pixel trong khoảng, pixel ngoài `Out(L)` (ở đây `V`, L7) không đổi, `layer_overflow_after_rebuild == 0`, và
  (không chữ: mực nằm trong `E_p`, D-L L7) `layer_rebuilds == 0` ở mọi ca. Ca (b) còn đọc `V` của giai đoạn A qua móc bản
  ghi lớp và khẳng định `g.x == 8003` **trước** khi kiểm ảnh; ca (d) khẳng định `g == (40, 11)` và target 40 × 41 trước ảnh.
  Đột biến làm tròn góc trên-trái của `E_p` vào trong (PL-43) cho `V.x0` = 8.004 ở ca (b); mực cột 8.003 (rect phủ 0,75)
  khi đó nằm ngoài `V`, nên lớp đi L9 và dựng lại với `V'` (góc 8.003): ảnh cuối **có thể đúng** (review r4; bản trước
  dự đoán "cột 8.003 mất" là sai). Đỏ vì `g.x == 8004` và `layer_rebuilds == 1`, không vì ảnh. Đột biến "`K` của lớp làm
  tròn biên clip ra ngoài (`floor`/`ceil` từng cạnh) thay quy tắc scissor" (PL-56) cho ở ca (d) `K` = [40, 10]–[80, 51] px
  (cạnh phải 80,0 và dưới 51,0 px chính xác trong `f32`, tính): cùng cỡ 40 × 41 nhưng `g.y` = 10 và hàng 51 không được
  vẽ ⇒ đỏ. Đột biến gốc lệch 1 pixel (PL-6) làm mép lệch 1 px ở mọi ca ⇒ đỏ.
- Gradient dùng `encode_translated` có sẵn (WP-PATH). Path: NDC tính với gốc và cỡ của target lớp. Scissor của clip
  trong lớp trừ `g` rồi kẹp vào `W` (hộp dựng; bằng target ở lần dựng cuối). Bản ghi damage (nếu có) cộng lại `g` (3.14).
- **Lượt biên** (mới, CPU, không wgpu): `content_bounds(list, s, K) -> ContentBounds` (kiểu ở 3.4: `E_p`, `E_t`, cờ có
  chữ; mực thật `I` không thuộc lượt này mà đến từ lần dựng, `Ink` của 3.4). Bản trước trả `Option<PixelRect>`, một biên,
  không phân biệt được hai trường hợp cùng `None` (review r3). Bảo thủ:
  - rect: quad của hình hợp quad bóng từ `rect_shadow_bounds` (`gpu/effect_bounds.rs`, WP-BLUR bl2 chuyển từ `effect_chain_bounds` của `gpu/shadow.rs:325`), vào `E_p`; caller là `gpu/layer_bounds.rs`;
  - path: hộp bao lưới, như WP-PATH mục 9, vào `E_p`;
  - chữ: hộp layout (góc trên-trái = `TextPrimitive::origin`, `display_list.rs:419-420`) cộng lề 1 em (nhắm bảo thủ cho
    dấu và nét nghiêng; chưa kiểm đủ với mọi phông), vào `E_t` (**ước lượng**, không bao giờ tự nó gây cull: D-L chỉ cull
    theo `V_p` khi không có chữ); đặt `has_text` nếu chuỗi của lá KHÔNG rỗng, có glyph hay không (layerb4-fix5,
    quyết định PM; bản trước: "nếu lá có glyph". Lý do: I-L1 ưu tiên. Đường vẽ cắt chuỗi theo chỗ CÒN LẠI lúc vẽ và
    ghi phần bị cắt vào `over_budget` trước khi dàn, kể cả chuỗi không glyph như dòng trống; lượt biên không biết chỗ
    còn lại, nên cull L3 theo glyph có thể làm lớp trả `Ok` trong khi vẽ thẳng trả `Error::Budget`. Giá: lớp chỉ chứa
    chữ không glyph không còn bị cull L3 mà làm phẳng hoặc dựng rồi cull L6; hiếm);
  - viewport: rect của viewport, vào `E_p` (chữ trong viewport bị rect của viewport chặn, không đặt `has_text`);
  - clip: giao `E_p` và `E_t` của nội dung với scissor của clip;
  - segment: đệ quy;
  - lớp lồng: `o_con == 0` góp rỗng; ngược lại đệ quy, `E_p(con) ∩ S(con)` vào `E_p`, `E_t(con) ∩ S(con)` vào `E_t`,
    `has_text` hợp (bản trước ghi "lớp lồng dùng chính `V` của nó", nhưng `V` của con chỉ có sau quyết định của con).
- **Mực của lá trong lớp (mới).** `LayerBuild` thêm `ink: Option<PixelBox>`: hợp biên pixel (toạ độ khung, qua
  `quad_box`, đã cắt theo clip của lá) của mọi lá phát vào build này (kể cả lá của lớp con làm phẳng hoặc lùi), cộng quad
  ghép (target cuối `T_L` của con, 3.7) của mỗi lớp con có target. Mực **không** cắt theo `W`: phép kẹp scissor vào `W` chỉ áp cho lệnh vẽ,
  sau khi mực đã ghi. Cắt theo `W` thì `I ⊆ V` luôn đúng và tràn không bao giờ được phát hiện (PL-52). `I` giao `SKD`
  ở bước sau, nên `W = SKD` của lần dựng đầu không làm mất phần mực có hiệu lực.
  Tính **bất kể** `records_damage`: hôm nay `record_leaf` (`gpu/draw.rs:1485-1489`) chỉ gọi closure `ink` khi
  `records_damage`, mà nội dung lớp dựng với `records_damage = false` (3.14), nên không dùng lại nguyên trạng được.
- **Mực có hiệu lực** `I = ink ∩ S ∩ K ∩ D`, `S` = hộp pixel của hình (làm tròn ra ngoài; không hình ⇒ `S` là cả mặt
  phẳng). Mực ngoài `S` bị mặt nạ (hoặc scissor khi lùi) xoá, nên không làm lớp lớn ra. **Tràn** khi `I ⊄ V`; khi đó
  `V' = (V ∪ I) ∩ S ∩ K ∩ D`. Hai vế của hợp đều đã nằm trong `S ∩ K ∩ D` (`V` theo định nghĩa ở 3.4); ghi đủ phép giao
  để cài đặt không bỏ sót `S`.
- **Trình tự cấp target của lớp** (khác viewport: viewport `acquire` trước khi dựng con, `gpu/draw.rs:1619`). Chỉ áp cho
  lớp `G` của D-L (3.4); điều kiện rẽ nhánh ở mỗi bước là dòng của D-L, không lặp lại ở đây:
  - (i) Kiểm trước (D-L L5) khi `V ≠ ∅`: `pre_ok = kiểm(V)` (3.8, đủ thang), **không** `acquire`, không pin gì. `V = ∅` (chỉ xảy ra khi có chữ): không kiểm; dựng với `W = SKD` (cỡ tạm khác 0, không cấp target).
  - (ii) Dựng nội dung vào `LayerBuild` mới với gốc `g`. Lớp con gặp trong nội dung được quyết định và dựng **trọn** (kể cả
    dựng lại và `acquire` của chính nó) trước khi trả về. `pending_instance` giữ byte đã dựng của cha trong lúc dựng con,
    như nhánh viewport (`gpu/draw.rs:1633-1647`). Rồi đọc `I` và gọi `decide` giai đoạn B: L6 (`I = ∅`, cull, bỏ byte),
    L7/L8 (`I ⊆ V`), hoặc (iv).
  - (iii) L7/L8: `fin_ok = kiểm(V)` (con đã tiêu ngân sách trong (ii)) rồi `acquire(TargetKind::Layer)`. Đây là lần pin duy nhất của lớp.
  - (iv) Tràn (L9/L10): dựng lại **một lần** với `V'`, gốc `g'`. **Không có target cũ** vì (i) không `acquire` (`FramePins` không có
    thao tác bỏ pin: `gpu/targets/book.rs:221` chỉ có `insert`, nên target đã pin sẽ giữ chỗ tới hết khung). Byte instance
    của lần một bị bỏ (vector CPU, chưa upload). Nút con đã dựng **giữ nguyên**: không dựng lại, không `acquire` lại,
    không đếm lại; lần hai chỉ ghi lại instance ghép của chúng với gốc `g'`, theo thứ tự gặp. Lá riêng của lớp ghi lại ở
    chế độ **phát lại**: bộ đếm đã cộng ở lần một (`primitives`, `nested_too_deep`, `over_budget` của chữ, đếm cache
    layout) không cộng lần nữa; glyph đã vào atlas ở lần một nên không tải lại (suy ra từ mã, kiểm ở b4). Rồi `fin_ok =
    kiểm(V')` (giai đoạn C) và `acquire`.
  - (v) Kiểm ở (iii) hoặc (iv) thất bại (`B_eff`, `Demand`, `TooLarge`; L8, L10) ⇒ lùi (3.10): lá riêng phát lại vào cha với
    `alpha_scale` (vẫn không đếm lại); nút con giữ target của nó và ghép vào cha với hệ số kế thừa (3.10). Lớp đếm là lùi,
    không vào `layers`.
  - (vi) Lần hai vẫn tràn: không xảy ra với cài đặt đúng (lá riêng tất định, con không đổi). Không `debug_assert` (panic
    trong mã sản phẩm che oracle của kit, 6.5): bộ đếm `pub(crate)` `layer_overflow_after_rebuild` +1, cắt theo `V'`
    (scissor = target), giống nhau ở debug và release. Helper test chung của mọi test lớp GPU khẳng định bộ đếm này bằng
    0.
- Bộ đếm `pub(crate)` `layer_rebuilds` (+1 mỗi lần (iv)); test khẳng định bằng 0 trên cảnh golden. `passes`,
  `transient_peak_bytes` và số target logic chỉ thấy target cuối (mỗi lớp có target đúng một target; `targets_created`
  cũng vậy khi pool rỗng, I-L6b), nên mô hình CPU (6.4) vẫn đúng khi được cho `V'`: ca ép dựng lại đưa `V'` cho mô hình qua móc test; ca ngẫu nhiên không chữ khẳng định
  `layer_rebuilds == 0`. Móc `#[cfg(test)]` `BOUNDS_SHRINK_PX` thu `E_p` và `E_t` lại `k` px để ép tràn tất định (tham số: cạnh
  bị thu, mặc định cạnh phải, hoặc cạnh trái và trên; bộ chọn lớp của 3.12, mặc định mọi lớp); móc
  `#[cfg(test)]` `TEXT_BOUNDS_SHIFT_PX` dời riêng `E_t` (ước lượng chữ) để mô phỏng phông có mực ngoài ước lượng. Móc
  `#[cfg(test)]` **bản ghi lớp**: mỗi lớp của khung ghi danh tính (3.12), con trỏ nội dung (`Arc::as_ptr`), dòng D-L,
  `V`, target cuối `T_L` (3.7), quad ghép (toạ độ khung) và hộp dựng `W` của từng lần dựng, biên kết quả `Out(L)` (I-L5);
  mọi test đọc `V`, `W`, `g`, target, quad hay `R'` qua móc này.
- **Test dựng lại** (b4, trừ ca có hình ở b5 và ca có lớp con ở b6, khi lồng vẽ được). Mọi ca chạy trên offscreen mới, nội dung không viewport, không path,
  `retained_target = false`, và khẳng định trước khung đo rằng pool không có ô rảnh (3.10, `fallback_b4_real_budget_denied`):
  ngân sách tính tay chỉ có nghĩa khi thang thả không thu hồi được gì, và `targets_created` khi đó bằng số target logic
  (I-L6b). "Byte đang giữ" = `held_without_scene` (`gpu/context.rs:686`).
  - `layer_rebuild_once_on_overflow`: lớp `o = 0,5` không hình, móc thu `E` 8 px. Kỳ vọng `layer_rebuilds == 1`,
    `layers == 1`, `targets_created == 1` với đúng cỡ `V'`, `passes` +1, `transient_peak_bytes == bytes(V')`, ảnh trong
    khoảng của `layer_ref` (G-L2), quad ghép = `V'` (bản ghi lớp). Đột biến "mực cắt theo `W`" (PL-52) cho `I ⊆ V`,
    `layer_rebuilds == 0`, 8 cột phải bị scissor cắt ⇒ đỏ. Đột biến "quad ghép theo `V` thay `T_L`" (PL-58) ghép quad cỡ
    `V` với texture cỡ `V'`: 8 cột phải không được ghép và ảnh co ngang ⇒ đỏ ở quad và ảnh.
  - `layer_rebuild_budget_fits_one_target`: GPU của `ResourceBudget` = byte đang giữ + `bytes(V')`: đủ đúng một target cỡ
    `V'`, không đủ `bytes(V) + bytes(V')`. Kỳ vọng như ca trên, `over_budget` không đổi. Đột biến "`acquire` ở (i) như
    viewport" làm target `V` bị pin, `V'` không vừa, lớp lùi, `layers == 0` ⇒ đỏ.
  - `layer_rebuild_budget_fits_v_only`: ngân sách đủ `bytes(V)`, không đủ `bytes(V')`. Kỳ vọng lùi sau dựng lại:
    `layers == 0`, `effects_skipped == 1`, `targets_created == 0`, `layer_denials` = 1 (`Demand`, ở (iv)), ảnh bằng tham
    chiếu lùi, offscreen `Ok`.
  - `layer_rebuild_keeps_child_target`: cha `o = 0,5` (rect đục riêng) bị ép tràn, có một lớp con `o = 0,5` có target
    (rect đục mã nguyên, nằm sát góc trên-trái của nội dung cha); móc chỉ thu cha (theo `LayerOrdinal`). Hai ca. (a) Thu
    cạnh phải 8 px: `g' = g` (góc trên-trái không đổi). (b) Thu cạnh trái và trên 8 px: `V` của cha bắt đầu muộn hơn 8 px
    mỗi trục, quad ghép của con (trong mực của cha) nằm ngoài `V`, nên `V'` lấy lại góc thật: `g' = g − (8, 8) ≠ g`
    (khẳng định qua móc bản ghi lớp trước khi kiểm ảnh; review r4: ca (a) không phân biệt được lỗi dùng lại gốc cũ). Kỳ
    vọng ở cả hai: `targets_created == 2` (con một lần), `passes` +2, `primitives` bằng ca không ép (không đếm lại), ảnh
    trong khoảng của `layer_ref` (G-L2) với con ghép tại `V_con − g'`. Đột biến "instance ghép của con giữ gốc `g` của lần
    dựng đầu" (PL-53) dời con 8 px mỗi trục ở ca (b) ⇒ ảnh ngoài khoảng ⇒ đỏ.
  - `layer_text_estimate_outside_clip_not_culled` (D-L L9 và L6): canvas 96 × 32 dp nền trắng, scale 1, `Clip`
    [32, 0]–[64, 32] dp chứa lớp `o = 0,5` không hình với chữ "Ag" đen cỡ 16 dp tại (40, 8) dp; móc dời `E_t` −64 px theo
    x, nên `E_t ∩ K = ∅`, `E_p = ∅`, `V = ∅`. Kỳ vọng `layers_culled == 0`, `layer_rebuilds == 1`, `layers == 1`, target
    cỡ `I ∩ K ∩ D` (mực thật trong clip), lần dựng đầu có `W = SKD` = [32, 0]–[64, 32] px (móc bản ghi lớp), target cuối
    `T_L = V'` khác rỗng và quad ghép = `T_L` (bản ghi lớp, review r5: `V = ∅` nên quad theo `V` sẽ rỗng), có pixel
    trong clip khác ảnh không lớp, pixel đổi nằm trong `Out(L) = V'` (I-L5), ảnh theo oracle chữ (6.4). Ca phụ (L6,
    `V = ∅`): chữ tại (0, 8) dp, mực nằm ngoài clip, cùng móc: `I = ∅` ⇒ `layers_culled == 1`, `layer_rebuilds == 0`,
    không target, ảnh bằng ảnh không lớp từng byte. Đột biến "cull theo `E` gồm ước lượng chữ" (PL-36) làm ca chính mất
    glyph ⇒ đỏ. Đột biến "quad ghép theo `V`" (PL-58) cho quad rỗng, glyph không được ghép ⇒ đỏ ở quad và ở "có pixel
    trong clip khác ảnh không lớp".
  - `layer_text_estimate_outside_clip_flattened` (L4): cùng cảnh và móc với ca chính ở trên nhưng `o = 1`. Kỳ vọng
    `layers_flattened == 1`, `layers == 0`, `layers_culled == 0`, `layer_rebuilds == 0`, `targets_created == 0`, `passes`
    bằng cảnh không lớp, ảnh bằng cùng chữ đặt thẳng trong cùng `Clip` từng byte. Đột biến "làm phẳng xét sau giai đoạn
    mực" (PL-49, thứ tự của văn xuôi r2) cho `layers == 1` và một target ⇒ đỏ.
  - `layer_text_estimate_inside_clip_ink_outside_culled` (L6, `V ≠ ∅`): `Clip` [32, 0]–[64, 32] dp, lớp `o = 0,5` với chữ
    "Ag" tại (0, 8) dp (mực thật ngoài clip); móc dời `E_t` +40 px theo x nên `E_t ∩ K ≠ ∅`, `V ≠ ∅`. Kỳ vọng
    `layers_culled == 1`, `layers == 0`, `layer_rebuilds == 0`, `targets_created == 0`, `passes` bằng cảnh không lớp, ảnh
    bằng ảnh không lớp từng byte. Đột biến "bỏ kiểm `I = ∅` trước `I ⊆ V`" (PL-48, văn xuôi r2) `acquire` target cỡ `V`
    rỗng mực ⇒ `targets_created == 1` ⇒ đỏ.
  - `layer_bounds_union_of_clipped_parts` (L7, định nghĩa `V` của 3.4): canvas 128 × 32 dp, scale 1, `Clip`
    [32, 0]–[64, 32] dp chứa lớp `o = 0,5` với rect đục [36, 4]–[44, 12] dp và chữ "Ag" tại (90, 8) dp (`E_t` bắt đầu
    74 dp, ngoài clip). Kỳ vọng `V = V_p` = [36, 4]–[44, 12] px, `transient_peak_bytes == 8 × 8 × 4 = 256` B. Đột biến
    "`V = (E_p ∪ E_t) ∩ SKD`" (PL-50) cho [36, 0]–[64, 32] px, 28 × 32 × 4 = 3.584 B ⇒ đỏ.
  - `layer_content_larger_than_shape` (b5): hình `RoundedRect` [12, 8]–[84, 56] dp, nội dung rect [0, 0]–[96, 64] dp, 1x.
    Kỳ vọng `layer_rebuilds == 0`, `layer_overflow_after_rebuild == 0`, target 72 × 48 px,
    `transient_peak_bytes == 72 × 48 × 4 = 13.824` B. Hai đột biến, kỳ vọng tách theo công thức:
    - bỏ `∩ S` **chỉ trong `I`** (PL-24): `I` = 96 × 64 ⊄ `V` ⇒ dựng lại, nhưng `V' = (V ∪ I) ∩ S ∩ K ∩ D` vẫn 72 × 48,
      lần hai vẫn tràn. Đỏ vì `layer_rebuilds == 1` và `layer_overflow_after_rebuild == 1`; target vẫn 72 × 48, nên test
      **không** dựa vào cỡ target ở đột biến này;
    - bỏ `∩ S` **ở cả `I` và `V'`** (PL-40): dựng lại với `V'` = 96 × 64, target 96 × 64,
      `transient_peak_bytes == 24.576` B ⇒ đỏ ở `layer_rebuilds` và ở cỡ target.
- Chi phí lượt biên: chưa đo: cần home1 (b3 đo `content_bounds` riêng, b4 đo trong khung). Layout chữ dùng cache (`layout_cache_hits`) nên
  lần dựng sau trúng cache (suy ra từ mã, chưa kiểm).
- Phương án bác bỏ: (O1) target = `K ∩ D`: đúng nhưng tốn bộ nhớ (một danh sách cuộn trong lớp chiếm cả vùng clip); (O3)
  luôn dựng hai lần: gấp đôi CPU; (O4) sửa byte instance sau khi dựng: cần mã sửa riêng cho từng định dạng instance, dễ
  sót. (O5) thêm uniform gốc vào mọi shader: đổi shader có sẵn, rủi ro cho I-L1.

### 3.7 Ghép

- **Target cuối** `T_L` (layerplan-fix5, review r5; nguồn duy nhất cho phần ghép): `T_L := V` ở D-L L7, `T_L := V'` ở
  L9 (cột "Target" của D-L). Texture cỡ `T_L`; lần dựng cuối có `W = T_L`, gốc `g_L` = góc trên-trái `T_L`, nên texel
  `(i, j)` là pixel khung `g_L + (i, j)`. **Mọi** phép dưới dùng `T_L`, không dùng `V`: quad ghép, uv, toạ độ pixel của
  mặt nạ, mực của cha (3.6), `Out(L)` (I-L5), byte (`transient_peak_bytes`) và kiểm biên. Bản trước ghi "quad = `V`":
  sai ở L9, rõ nhất khi `V = ∅` mà `V' ≠ ∅` (`layer_text_estimate_outside_clip_not_culled`: quad rỗng dù đã dựng lại
  thành công; PL-58).
- **Không hình:** một instance blit trong pass của cha: quad = `T_L` trừ gốc của cha, uv phủ cả texture, tint `(1, 1, 1, o)`,
  pipeline blit có sẵn (blend premultiplied). Kết quả `(o · C) over B`, đúng công thức `0019:134` khi `N := B`, `M = 1`.
  Quad nguyên pixel và uv tại tâm texel nên mẫu lấy đúng một texel (suy ra; kiểm bằng test texel biên ở b4).
  `BatchKind` mới `Layer` (hoặc dùng lại `Viewport`; chọn ở b4 theo cách đếm lượt vẽ).
- **Có hình** (không làm phẳng được): shader mới `gpu/layer.wgsl` (b5): đọc texel `C`, tính `M` từ SDF hộp bo góc trong
  pixel của cha, ghi `o · M · C` với blend premultiplied. Với `N := B` công thức `0019:134` rút về `(o · M · C) over B`.
  `M(p) = clamp(d_px(p) + 0,5, 0, 1)`, `d_px` = khoảng cách có dấu (dương bên trong) từ tâm pixel tới mép, SDF hộp bo góc
  dạng giải tích. Biến thể pipeline theo `PerSamples`.
- **Clip tổ tiên:** scissor của lệnh ghép = scissor hiện hành của cha (không lấy theo `T_L`). `T_L ⊆ S ∩ K ∩ D` (`V` theo
  định nghĩa ở 3.4, `V'` giao `S ∩ K ∩ D` ở 3.6), nên ghép không ghi ra ngoài `K`; mô hình 6.4 kiểm độc lập
  `Out(L) ⊆ S ∩ K ∩ D`.
- **Lớp lồng:** lớp con ghép vào target của lớp cha với gốc của cha.
- Mặt nạ không lưu target riêng, không pass riêng (ADR `0019:125`).

### 3.8 Ngân sách bộ nhớ và thang từ chối (ADR 0015 QĐ-4)

- Byte của một target lớp = `w × h × bpp` của định dạng đích (`output_format`, `gpu/targets.rs:32`). Lớp mà pass nội dung
  4 mẫu thêm một attachment (`TargetKind::MsaaAttachment`, đường có sẵn).
- **Hàm `kiểm(c)`** (định nghĩa duy nhất; lúc dựng, CPU, trước khi tạo tài nguyên GPU): `pre_ok = kiểm(V)` ở 3.6 (i),
  `fin_ok = kiểm(V hoặc V')` ở (iii)/(iv) (D-L, 3.4). Chạy các bước dưới theo thứ tự, dừng ở bước đầu tiên kết luận;
  không `acquire`, không pin; kết quả là `pre_ok`/`fin_ok`, không tự quyết kết cục của lớp. Tác dụng phụ (thả mục rảnh ở
  bước 1, bỏ `R` ở bước 3) xảy ra ở **cả** hai lần gọi, như nhánh viewport hôm nay (`gpu/draw.rs:1587-1602`: thả
  attachment rảnh, viewport rảnh, rồi `admit` bỏ `R`, `gpu/context.rs:591`), kể cả khi lớp sau đó vẫn lùi. Móc
  `DENY_LAYER_TARGETS` thay kết quả của `kiểm` mà không chạy thang. Byte của bước 0 gồm target lớp đã `acquire` trong
  khung, kể cả lớp con vừa `acquire` trong (ii):
  T. `TooLarge`: một cạnh của `c` vượt giới hạn mà `acquire` dùng (`max_texture_dimension_2d`) ⇒ sai, nguyên nhân
     `TooLarge`, không tác dụng phụ. `V ⊆ D` nên chỉ xảy ra khi đích cũng quá cỡ.
  0. `B_eff` (3.11): byte target lớp đã cấp trong khung + byte lớp này > `B_k` ⇒ sai, nguyên nhân `B_eff`; bước 1–4
     không chạy (`0019:771`). Trước b10, `B_k = ∞`.
  1. `Demand { gpu: byte }` như viewport. Thiếu ⇒ thả mục rảnh: attachment, rồi viewport, rồi target lớp rảnh (thứ tự cũ
     giữ nguyên, thêm loại mới ở cuối; loại mới từ b7).
  2. `LayerCache`: rỗng ở V1, không có gì để đuổi.
  3. `R`: quy tắc có sẵn qua `admit` ("chỉ vừa khi bỏ `R` ⇒ `R` bị bỏ TRƯỚC", SDK mục **Bộ nhớ**).
  4. Bảo trì: theo đường có sẵn của pool (chưa kiểm pool có bảo trì riêng; đọc lại ở b7).
  5. Lớp không có bậc hạ (C-L15). Còn thiếu ⇒ sai, nguyên nhân `Demand`.
- Kết cục khi `kiểm` sai: lùi cả lớp (D-L L5, L8, L10; 3.10). Không cộng `over_budget`, offscreen trả `Ok` (`0019:268`).
- `acquire(TargetKind::Layer)` sau `fin_ok` đúng không trả `TooLarge` (cùng giới hạn với bước T); nếu vẫn trả (lỗi), xử như
  `fin_ok` sai.
- **Test** `layer_budget_fits_only_after_dropping_retained` (b7, review r4): offscreen mới với `R`
  (`with_retained_target`), khung khởi động vẽ cảnh không lớp nên `scene_bytes() > 0`, pool không ô rảnh (khẳng định
  qua `TargetPool::book`). GPU của `ResourceBudget` = `held_without_scene` + `bytes(V)`: đủ cho target chỉ khi bỏ `R`.
  Khung đo thêm một lớp `o = 0,5` không hình (rect đục mã nguyên). Kỳ vọng: `pre_ok` và `fin_ok` đúng, `layers == 1`,
  `layer_denials == 0`, `targets_created == 1`, ảnh trong khoảng (G-L2), offscreen `Ok`; trạng thái retained:
  `scene_bytes() == 0` ngay sau khung (`R` bị bỏ **trước** khi cấp target) và khung đó không đi đường C. Đột biến "`kiểm`
  dừng sau bước 1, không bỏ `R`" (PL-54, định nghĩa `pre_ok` của fix3) cho `pre_ok` sai ⇒ lớp lùi (L5), `layers == 0`,
  `layer_denials` = 1 (`Demand`, ở (i)) ⇒ đỏ.
- Target lớp là nhóm Khung khi đang dùng, bị pin cả khung (`FramePins`, ADR 0015 QĐ-14). Sau khung, texture rảnh về pool
  (nhóm Giữ lại, cache `"macon.viewport_pool"`, hạn mức `GpuLayer`), thả theo luật mục rảnh hiện có (2 khung, 1 giây).
- Dùng lại: `acquire` dùng lại ô rảnh cùng mô tả (cỡ, định dạng, mẫu), kể cả ô do loại khác để lại (`book.rs:524-538`
  không lọc theo `kind`). Đếm "tạo mới" qua `targets_created`, "dùng lại" qua bộ đếm `pub(crate)` (Q-L5). Vì vậy
  `targets_created` phụ thuộc trạng thái pool đầu khung, không chỉ cây (I-L6b); số target **logic** thì không (I-L6a).
- **Test** `layer_target_reuse_frames` (b4): offscreen mới (pool rỗng, khẳng định qua `TargetPool::book`), cảnh ba lớp
  `o = 0,5`, hai lớp cùng cỡ, ngân sách mặc định. Khung 1: `targets_created == 3`, dùng lại 0. Khung 2 cùng cảnh:
  `targets_created == 0`, dùng lại 3, `layers`, `passes`, `transient_peak_bytes` bằng khung 1 (I-L6a không đổi theo pool).
  Khung 3 đổi cỡ một lớp: `targets_created == 1`. Khung 4: một lớp thay bằng viewport cùng cỡ ở khung trước rồi đổi lại:
  ô viewport rảnh được lớp dùng lại (`targets_created` theo I-L6b). Đột biến "`acquire` không dùng lại ô rảnh" (PL-39)
  cho khung 2 bằng 3 ⇒ đỏ.

### 3.9 Tương tác MSAA

- Cờ "có path" tính **theo pass thực sự nhận lệnh vẽ path, sau mọi quyết định của 3.4 và 3.6**, không theo vị trí của path
  trong list. Hôm nay cờ đọc `child.built.plan.has_path()` của từng lớp đã dựng (`gpu/draw.rs:699-705`, sao chép ở
  `layer_flags`, `:968`), tức của `LayerBuild` đã **nhận** instance path; giữ đúng nguồn đó:
  - lớp có target: path trong nội dung bật 4 mẫu cho pass của **lớp** ở `Auto`/`X4`; cờ không lan lên cha (WP-PATH mục 9:
    "cờ lan vào target lớp");
  - lớp **làm phẳng** (D-L L4) hoặc **lùi** (L5, L8, L10; 3.10): path phát vào `LayerBuild` của cha, nên cờ thuộc pass của **cha**
    (cha là gốc, viewport hay lớp có target gần nhất trên đường);
  - lùi sau khi đã dựng (3.6 (v)): `LayerBuild` tạm của lớp bị bỏ cùng cờ của nó; chỉ lần phát lại vào cha đặt cờ. Không
    pass, không attachment nào được khai cho lớp không có target.
  Attachment của pass cha (cỡ cha) vì vậy có thể xuất hiện do lớp con lùi; nó đi đường cấp chung `msaa_attachments`
  (`gpu/draw.rs:673-720`), thiếu chỗ thì hạ 1 mẫu như WP-MSAA.
- **Test** (b6, `Auto`, cha là gốc không có path riêng, một lớp con chứa một path tam giác):
  `msaa_flag_follows_flattened_child` (con `o = 1` không hình ⇒ làm phẳng): pass gốc 4 mẫu, có một attachment cỡ đích,
  không pass lớp; `msaa_flag_follows_fallback_child` (con `o = 0,5`, móc `DENY_LAYER_TARGETS` ⇒ lùi sau kiểm trước, và
  biến thể lùi sau dựng ở (iii)): pass gốc 4 mẫu, không attachment cỡ `V` của con; `msaa_flag_stays_in_child_target` (con
  có target): pass lớp 4 mẫu, pass gốc 1 mẫu. Số mẫu đọc từ kế hoạch của khung (móc test như WP-PATH b5) và từ số
  attachment (`targets_created`, bộ đếm của WP-MSAA). Đột biến "cờ theo lớp chứa path trong list" (PL-38) cho pass gốc 1
  mẫu ở hai ca đầu ⇒ đỏ.
- Target lớp luôn 1 mẫu. Pass 4 mẫu của lớp vẽ vào attachment rồi resolve vào target lớp (`Store::Discard` + resolve, K13).
- Ghép trong pass cha có thể là 4 mẫu (cha có path). Quad ghép nguyên pixel nên **độ phủ của quad** như nhau ở cả bốn
  mẫu; ghép có hình: fragment chạy một lần mỗi pixel, mặt nạ tính trong shader. Điều đó chỉ cho "ảnh như 1 mẫu" khi **nền**
  `B` của bốn mẫu như nhau. Ở pixel mép path của cha, bốn mẫu có nền khác nhau (path phủ một phần mẫu), và chính path
  đã vẽ khác giữa 1 và 4 mẫu, nên không có khẳng định "lệch 0" ở đó. Hai test b6:
  - `layer_parent_four_samples_equal_one`: cha có path đặt **tách** khỏi quad ghép (hộp bao path nới 1 px không giao `V`).
    So 1 và 4 mẫu chỉ trên pixel ngoài hộp bao path nới 1 px: bằng từng byte. Pixel trong hộp đó không so ở test này.
  - `layer_over_path_edge_four_samples`: quad ghép `o = 0,5` (nội dung đục mã nguyên) phủ mép path của cha, 4 mẫu. Oracle
    riêng: độ phủ từng mẫu của path lấy từ tham chiếu 4 mẫu có sẵn (`graphics/golden_cpu.rs:508-525`, vị trí chuẩn; tiền
    đề `standard_positions_match` như WP-PATH 3.14, trượt thì test báo `SKIPPED-CAPABILITY` theo WP-MSAA 3.9); mỗi mẫu
    nền `B_s` = màu path hoặc nền, ghi 8 bit sRGB với tập làm tròn của 6.1, ghép `over(o · C, B_s)` mỗi mẫu; resolve lấy
    **cả hai** cách (trung bình tuyến tính và trung bình mã sRGB, vì cách resolve của định dạng `*Srgb` chưa kiểm, 8.3);
    khoảng = bao của mọi tổ hợp; cổng G-L2 `[lo − 1, hi + 1]`. Pixel không ở mép path trong cảnh này vẫn phải bằng ảnh
    1 mẫu từng byte như test trên.
- Không cấp được attachment cho pass lớp ⇒ hạ pass đó về 1 mẫu (`single_sample_plan` theo pass), `effects_degraded` như
  WP-MSAA.
- Lỗi scissor của llvmpipe cũ (WP-MSAA 3.9, `msaa-scissor-leak`) áp cho clip trong lớp ở 4 mẫu: dùng cùng quy tắc bỏ
  qua.

### 3.10 Phương án lùi (QĐ-8 hàng `Layer`)

- Nội dung vẽ thẳng vào cha. `opacity` nhân vào **từng** primitive: `LayerBuild` mang hệ số `alpha_scale` (tích opacity
  của mọi lớp lùi trên đường), nhân vào màu premultiplied lúc ghi instance của: rect (nền, viền), bóng, chữ, path, màu
  stop gradient (bản ghi paint riêng mỗi primitive; cách dùng chung bản ghi giữa các primitive: chưa kiểm), tint blit của
  viewport, tint ghép của lớp con có target.
- **Phạm vi của `alpha_scale` (áp đúng một lần).** Hệ số thuộc về **một** `LayerBuild` (một target đích: gốc, viewport hay
  lớp). `LayerBuild` mới của một target luôn bắt đầu với `alpha_scale = 1`: nội dung của viewport con hay lớp con có
  target **không** kế thừa hệ số của cha. Hệ số kế thừa `a` của cha áp **một lần**, lúc ghi instance ghép của con vào
  build của cha: tint `(1, 1, 1, o_con · a)` cho lớp con, `(1, 1, 1, a)` cho viewport. Lớp con **lùi** thì không có target
  mới: nó vẽ vào cùng build của cha với `alpha_scale = a · o_con` trong phạm vi nội dung của nó, rồi trả lại `a` khi ra.
- **Ca kiểm** `fallback_parent_half_child_target_half` (CPU b1, GPU b7): cha lùi `o = 0,5` (ép sổ từ chối cho cha), con có
  target `o = 0,5` chứa rect đỏ đục `(220, 40, 40)`, nền khung trong suốt, scale 1. Pixel giữa rect theo mô hình A.1
  (tính, A.3): đúng (hệ số `0,25` áp một lần) `[117, 16, 16, 64]`, bề rộng 0. Áp hai lần (nội dung con nhân `a` rồi ghép
  nhân `a` nữa, `0,125`) cho `[84, 9, 9, 32]`; quên hệ số kế thừa (`0,5`) cho `[161, 26, 26, 128]`; cả hai lệch ≥ 32 mã
  kênh alpha ⇒ đỏ. Oracle CPU (`layer_ref.rs`) mô hình hoá đúng quy tắc trên: mỗi target một bộ đệm với hệ số 1, hệ số
  kế thừa nhân vào phép ghép; test b1 `layer_ref_fallback_scale_once` khẳng định ba giá trị trên.
- Hình bo góc ⇒ scissor theo hộp bao của hình (`0019:235`).
- `effects_skipped += 1` mỗi lớp lùi (V1 không có hiệu ứng nên không có +1 thêm). Phần tử `deficient` (3.12).
- Sai ở chỗ chồng nhau: có tài liệu (rustdoc, SDK).
- Khung `Ok`, offscreen `Ok`, không cộng `over_budget`.
- Lớp con của lớp lùi vẫn có thể có target (quyết định riêng cho từng lớp theo 3.4).
- Hệ số `alpha_scale` = 1 ở mọi khung không lùi. I-L1 bắt buộc: nhân với 1,0 phải cho **cùng byte** (phép nhân `f32`
  với 1,0 là chính xác; test A/B kiểm).
- **Test lùi trước khi công khai** (oracle từng byte so ảnh GPU vẽ thẳng; **không** chạy G-L2, xem danh sách ở 6.1): với `o = 0,5` (lũy thừa của 2), nhân
  `alpha_scale` và tự nhân alpha của từng màu với 0,5 cho cùng số `f32` (nhân với lũy thừa của 2 là chính xác, và giao
  hoán chính xác với nội suy tuyến tính của stop gradient khi không có số dưới chuẩn).
  - **Vì sao không ép bằng ngân sách tính tay khi pool có mục rảnh.** Thang 3.8 bước 1 thả attachment rảnh, viewport rảnh
    rồi target lớp rảnh, và `admit` bỏ `R`, **trước** khi kết luận thiếu (nhánh viewport `gpu/draw.rs:1587-1612`).
    `held_without_scene` (`gpu/context.rs:686`) tính cả ô tạm rảnh của pool (`targets.bytes_transient()`), nên ngân sách
    "byte đang giữ + `bytes(V)` − 1" không bảo đảm thiếu: sau khung khởi động có viewport và path, ô viewport và attachment
    rảnh được thả và lớp vừa. Hai test dưới tách hai việc: ảnh lùi (móc từ chối) và nhánh từ chối thật (pool không còn gì
    thu hồi). Bộ đếm `pub(crate)` `layer_denials` (+1 mỗi lần kiểm của 3.6 (i), (iii), (iv) kết luận thiếu, tách theo
    nguyên nhân `B_eff` / `Demand` / `TooLarge`) cho biết nhánh nào đã chạy.
  - `fallback_b4_budget_denied_matches_scaled_direct` (b4, `src/offscreen/layer_tests.rs`): lớp `o = 0,5` không hình chứa
    một lá mỗi loại **lá** của V1 (rect có viền, rect có bóng, rect gradient tuyến tính, path, một dòng chữ; viewport và
    lớp con ở b6, xem dưới). D-L L5. Ép lùi bằng móc `#[cfg(test)]` `DENY_LAYER_TARGETS` (tham số: lần kiểm bị từ chối,
    (i), (iii) hoặc (iv); nguyên nhân báo, `Demand` mặc định hoặc `TooLarge` cho R-D D9; bộ chọn lớp của 3.12, mặc định
    mọi lớp): kiểm trước (i) kết luận thiếu (`Demand`) **không** chạy thang thả, nên pool giữ nguyên. Khung
    khởi động vẽ tham chiếu để pool có sẵn ô attachment của path. Tham chiếu: cùng nội dung vẽ thẳng, không lớp, alpha của
    mọi màu (nền, viền, bóng, stop, paint của path, chữ) tự nhân 0,5. Kỳ vọng ảnh bằng tham chiếu **từng byte**,
    `layer_denials` = 1 (`Demand`, ở (i)), `layers == 0`, `effects_skipped == 1`, `targets_created` bằng của khung tham
    chiếu thứ hai (0: attachment dùng lại), `over_budget` không đổi, offscreen `Ok`.
  - `fallback_b4_real_budget_denied` (b4): nhánh `Demand` thật. Offscreen mới, `retained_target = false` (mặc định,
    `offscreen.rs:144`), nội dung không viewport, không path (rect có viền, rect gradient, một dòng chữ): không có ô nào
    thả được. Khung khởi động vẽ cùng nội dung không lớp (atlas có glyph, không ô pool nào được tạo). Điều kiện đầu, khẳng
    định trước khung đo: pool không có ô rảnh (`TargetPool::book`, `gpu/targets.rs:496`), `scene_bytes() == 0`. GPU của
    `ResourceBudget` = `held_without_scene` + `bytes(V)` − 1. Kỳ vọng: `layer_denials` = 1 (`Demand`, ở (i)), thang thả
    trả 0 byte, ảnh bằng tham chiếu tự nhân 0,5 từng byte, `layers == 0`, `targets_created == 0`, offscreen `Ok`. Đột biến
    "kiểm trước bỏ `Demand`" (PL-37) vẫn lùi ở (iii) nhưng `layer_denials` ghi ở (iii) và có byte instance của lớp đã dựng
    ⇒ đỏ ở khẳng định "(i)".
  - `fallback_after_build_denied` (b4, D-L L8): cùng cảnh và tham chiếu như test đầu, móc từ chối ở (iii). Kỳ vọng ảnh
    bằng tham chiếu từng byte, `layer_denials` = 1 (`Demand`, ở (iii)), `layer_rebuilds == 0`, `layers == 0`,
    `effects_skipped == 1`, `primitives` bằng khung không ép (lá riêng phát lại, không đếm lại), offscreen `Ok`.
  - `fallback_shape_scissors_bbox` (b5): như trên, lớp có `RoundedRect` bán kính 8 dp. Tham chiếu: nội dung tự nhân 0,5
    đặt trong `ClipGroup` bằng hộp bao của hình. Ảnh bằng từng byte.
  - `fallback_b6_viewport_and_child_scaled` (b6): lớp `o = 0,5` lùi (móc ở (i)) chứa một viewport và một lớp con
    `o = 0,5` có target (rect đục mã nguyên). Tham chiếu: viewport đặt thẳng với tint 0,5 qua `set_test_blit_tint`
    (`gpu/draw.rs:101`), lớp con đặt thẳng với `o = 0,25` (cùng nội dung target, tint ghép `(1, 1, 1, 0,25)` như nhau). Ảnh
    bằng từng byte; `effects_skipped == 1`, `layers == 1` (lớp con).
  - `layer_b4_skips_nested_content` (b4, chỉ b4–b5): lớp `o = 0,5` chứa một rect, một viewport và một lớp con. Kỳ vọng
    `nested_skipped == 2`, ảnh bằng cảnh chỉ có lớp chứa rect; test và bộ đếm bị xoá ở b6.

### 3.11 `B_eff`: hạ ngân sách sau OOM thật (ADR 0019 8.2, phạm vi và nghiệm thu)

- Module thuần dữ liệu mới `gpu/effect_budget.rs` (không wgpu): máy trạng thái **đúng** bảng `0019:781-792`, quy tắc nhãn
  và T1–T9 (`0019:794-813`), sàn `P_sạch`, ngăn xếp `S`, `n`, `p`, `g_B`, `h_B`, `e_D`, lịch `T_RETRY(n + 1) =
  min(0,5 s × 2^n, 8 s)`, `N_RETRY_MAX = 6`, `α = 0,75` là hằng `pub(crate)` (chưa nghiệm thu).
- Giao diện `pub(crate)`: lập kế hoạch nhận nhãn `(h_k, p_k, B_k, e_k)` theo đồng hồ; kết quả khung (`Clean{u}`,
  `Oom{u}`, `Validation`) kèm nhãn; mất device; `budget_generation` đổi; hỏi `due(now)` và `next_retry_at`.
- `U_k` = byte target lớp nhóm Khung của khung k lúc submit, lấy từ bản ghi khung (cùng nguồn với `transient_peak_bytes`).
- Kích hoạt chỉ khi: OOM của scope khung (`gpu/frame.rs:91`; offscreen `offscreen.rs:490`), `U_k > 0`, OOM không cũ.
  **Không** kích hoạt: `held_over_budget` (`gpu/frame.rs:112`), `Error::Budget` vì primitive bị bỏ, từ chối của pool,
  validation, mất device.
- Áp ở bước 0 của 3.8. Không thu hồi target đang pin; không đổi `max_gpu_bytes`; không kiểm `B_eff` trong `try_reserve`
  (ba điều cấm `0019:831`).
- Offscreen nhận `Clock`: mặc định `SystemClock` qua `crate::time`; test thay bằng `ManualClock` qua móc `#[cfg(test)]`.
  Không thêm API công khai. Test X18 offscreen vì vậy nằm trong `src/offscreen/*_tests.rs`.
- Bộ đếm `FrameStats::effect_budget_bytes`/`effect_budget_probe`, `Diagnostics::effect_budget_*` (`0019:835-839`).

### 3.12 QĐ-15 tối thiểu (b9; Q-L2 chọn (a), chủ dự án 2026-12-20)

layerplan-fix3 viết lại mục này thành **bảng chuyển trạng thái R-L** (nguồn duy nhất), như D-L ở 3.4: văn xuôi bốn quy
tắc của bản trước để hở ca sau khi hết lượt (`max` với `None`, `n = 7`) và cho cảnh động đặt lại `n` mãi (review r3).

- **Phần tử và danh tính.** Bản ghi khung lưu tập phần tử `deficient` `R` của khung: lớp lùi do ngân sách (D-L L5, L8,
  L10), lớp có pass hạ 1 mẫu, mọi lớp có target của khung OOM (bảng 2 (b)). **Danh tính** = `LayerOrdinal(u32)`: chỉ số
  tiền tố của primitive `Layer` trong cây của list khung, đếm **mọi** `Layer` (đi qua `Clip`, `Segment`, `Viewport` và
  nội dung lớp). Ở mọi chỗ bộ vẽ không duyệt một nội dung (D-L L1–L3 cull ở giai đoạn A; viewport trong viewport bị bỏ;
  `nested_skipped` của b4–b5), bộ đếm tiến thêm `layer_count` của nội dung đó (3.3). Bộ đếm `next: u32` của
  khung cộng bằng `saturating_add` (mỗi lớp gặp: lấy `LayerOrdinal(next)` rồi `+1`; bỏ qua nội dung: `+ layer_count`), nên
  `next = min(chỉ số tiền tố thật, u32::MAX)` (cùng lập luận "đúng hoặc bão hoà" của 3.3). **Tràn có kết quả xác định**
  (layerplan-fix5, review r5): mọi danh tính `< u32::MAX` là chỉ số tiền tố đúng, nên duy nhất; mọi lớp có chỉ số tiền tố
  thật `≥ u32::MAX` nhận chung `LayerOrdinal::OVERFLOW = LayerOrdinal(u32::MAX)`. Lịch coi `OVERFLOW` là **một** phần tử:
  các lớp đó được thử cùng nhau (lịch vốn chung cho cả tập), và một lớp thiếu mới sau ngưỡng khi `OVERFLOW` đã ở `seen`
  không gây K2 (suy giảm có chặn, ghi trong rustdoc). Biên vẽ lại khi đến hạn lấy từ bản ghi lớp của khung, không từ danh
  tính, nên không mất vùng. Không dùng `wrapping_add` (chỉ số quay vòng trùng danh tính nhỏ: PL-57). Vì vậy mọi lớp được xét có
  danh tính, kể cả lớp lùi, làm phẳng hay cull, và danh tính chỉ là hàm của cấu trúc list: đổi target ↔ lùi, đổi ngân
  sách, đổi opacity của lớp đứng trước không đổi nó. Bản fix3 dùng `LayerIndex` của target (chỉ số hậu tố của 3.5), mà
  lớp lùi (L5, L8, L10) không có target nên không có danh tính (review r4); `LayerIndex` nay chỉ là chỉ số pass của kế
  hoạch. Danh tính **không** gồm biên `paint` (bản r2 gồm biên: lớp di chuyển thành danh tính mới mỗi khung, đặt lại `n`
  mãi, `seen` lớn không chặn). Biên chỉ dùng để vẽ lại: đến hạn ⇒ biên của các phần tử trong bản ghi **khung gần nhất**
  vào damage. Không có `LayerId` (ADR Q18): chỉ số đổi khi cấu trúc cây đổi (thêm/bớt lớp phía trước), khi đó phần tử có
  thể bị coi là mới; số lần như vậy bị chặn bởi `SEEN_MAX`.
- **Test danh tính** (b9, `src/offscreen/layer_retry_tests.rs`; `R'` đọc qua móc bản ghi khung). **Bộ chọn lớp** của
  các móc `DENY_LAYER_TARGETS` và `BOUNDS_SHRINK_PX`: tập `LayerOrdinal` **hoặc** tập con trỏ nội dung (`Arc::as_ptr` của
  `content`), mặc định mọi lớp. Test danh tính chọn lớp bị từ chối theo **con trỏ nội dung** (mỗi lớp một `Arc` riêng),
  để cách chọn lớp tiêm lỗi không phụ thuộc chính danh tính đang kiểm (review r5: chọn theo `LayerOrdinal` thì đột biến
  PL-51 đổi danh tính của B nên móc không còn từ chối B, và dự đoán `R' == {1}` không đứng). Cây: lớp A (`o = 0,5`,
  danh tính 0) chứa lớp con C (`o = 0,5`, danh tính 1); lớp B (`o = 0,5`, danh tính 2); mỗi lớp một rect đục. Mỗi khung
  còn khẳng định trực tiếp danh tính của B trong bản ghi lớp (tìm theo con trỏ nội dung) bằng 2.
  - `retry_identity_two_fallback_layers`: từ chối A và B ở (i) ⇒ cả hai lùi (L5), C có target; `R' == {0, 2}`.
  - `retry_identity_stable_across_modes`: cùng cây, năm khung: từ chối {A, B} ⇒ `{0, 2}`; {B} ⇒ `{2}`; không từ chối ⇒
    `∅`; {A} ⇒ `{0}`; khung 5 đổi A thành `o = 0` (L1, nội dung không duyệt) và từ chối B ⇒ `{2}`. Đột biến "không cộng
    `layer_count` khi bỏ qua nội dung" (PL-51): khung 1–4 không bỏ qua nội dung nào nên không đổi; ở khung 5 móc vẫn từ
    chối B (chọn theo con trỏ), B lùi với danh tính 1: bản ghi lớp của B ghi 1 thay 2 và `R' == {1}` thay `{2}` ⇒ đỏ ở
    cả hai khẳng định.
  - `retry_identity_overflow_saturates` (tràn, dữ liệu giả lập bằng `Arc` dùng chung): `C_7` = nội dung 7 tầng của
    `layer_count_saturates_shared_arc` (3.3; `layer_count` 286.331.152). List khung = `m` lớp `o = 0` (L1, không duyệt)
    cùng nội dung `Arc` `C_7`, rồi lớp B (`o = 0,5`, rect), rồi lớp B2 (`o = 0,5`, rect); từ chối B và B2 theo con trỏ.
    Danh tính của B = `m × 286.331.153` (tính). (a) `m = 14`: 4.008.636.142, B2 = 4.008.636.143, `R'` = hai phần tử đó;
    (b) `m = 16`: chỉ số thật 4.581.298.448 ≥ `u32::MAX` ⇒ B và B2 đều `OVERFLOW`, `R' == {u32::MAX}` (`|R'| = 1`);
    (c) `m = 15`: chỉ số thật của B đúng bằng 4.294.967.295 = `u32::MAX` ⇒ `OVERFLOW` (biên). Đột biến "`wrapping_add`
    thay `saturating_add`" (PL-57) cho ca (b) B = 4.581.298.448 − 2^32 = 286.331.152 ⇒ đỏ. Khung không duyệt hàng tỉ
    lớp: mọi lớp `o = 0` bị cull ở giai đoạn A (L1), khung chỉ vẽ B và B2 (lùi).
- **Một lịch cho cả tập**, không một lịch mỗi phần tử (khác QĐ-15 (b); đơn giản hoá ghi trong mô tả PR). Module thuần dữ
  liệu mới `gpu/retry.rs` (không wgpu). Trạng thái `(n, d, seen, gs, last, R)`:
  - `n ∈ 0..=N_RETRY_MAX`: số lần thử theo hạn thất bại từ lần đặt lại cuối; `d`: `next_retry_at` (`Option`);
  - `seen`: tập danh tính đã thiếu trong đợt hiện tại, `|seen| ≤ SEEN_MAX = 64` (mảng `u32` sắp xếp, ≤ 256 B); vòng đời:
    xoá ở K1 (tập rỗng) và E4 (mất device), không tồn tại qua đợt;
  - `gs`: `budget_generation` đã xử lý; `last`: thời điểm lần thử gần nhất (giữ qua đợt, để khoảng tối thiểu là toàn cục);
  - `R`: tập của khung trước (cần cho E3). Bản trước chỉ có `(n, d, seen)`: thiếu `gs`, `last` thì không định nghĩa được
    lần thử (a) và khoảng 0,5 s của nó.
- `T(k) = min(0,5 s × 2^(k−1), 8 s)`, `T_MIN = T(1) = 0,5 s`, `N_RETRY_MAX = 6`. `t` = `Clock::now()` đọc **một lần** lúc
  lập kế hoạch khung, lưu trong bản ghi khung và dùng lại khi xử lý kết quả của chính khung đó (bản trước lấy lúc nhận kết
  quả; với `ManualClock` hai cách bằng nhau). `g` = `budget_generation` hiện tại.

**Bảng R-L.** Mỗi khung qua hai pha: lập kế hoạch (P, chọn đúng một trong P1–P4) rồi kết quả (K, chọn đúng một trong
K1–K5); sự kiện ngoài khung là E1–E4. Điều kiện trong mỗi nhóm loại trừ nhau từng đôi.

| Dòng | Sự kiện | Điều kiện | Chuyển trạng thái | Test |
|---|---|---|---|---|
| P1 | Lập kế hoạch khung tại `t` | `d ≠ None`, `t ≥ d` | khung thử theo hạn (`QualityRetry`): biên của `R` vào damage; `last = t`, `gs = g` | `retry_schedule_steps_through_deadlines`, `retry_schedule_odd_steps` |
| P2 | 〃 | không P1; `seen ≠ ∅`, `g ≠ gs`, (`last = None` hoặc `t ≥ last + T_MIN`) | khung thử theo (a) (QĐ-15 (a)); `last = t`, `gs = g` | `retry_schedule_generation_after_stop` |
| P3 | 〃 | không P1; `seen ≠ ∅`, `g ≠ gs`, `last ≠ None`, `t < last + T_MIN` | khung thường; `gs` giữ (lần thử (a) chờ tới `last + T_MIN`) | `retry_schedule_generation_after_stop`, `retry_schedule_wake_only_after_p3` |
| P4 | 〃 | không P1; `seen = ∅` hoặc `g = gs` | khung thường; `gs = g` | mọi test có khung thường |
| K1 | Kết quả khung, tập `R'` | `R' = ∅` | `n = 0`, `d = None`, `seen = ∅`, `gs = g`, `R = ∅`; `last` giữ | `retry_schedule_two_elements_staggered` |
| K2 | 〃 | `R' ≠ ∅`, `R' ∖ seen ≠ ∅`, `|seen| < SEEN_MAX` | thêm phần tử mới vào `seen` theo chỉ số tăng, cắt ở `SEEN_MAX`; `n = 0`; `d = max(min(d_c, t + T(1)), last + T_MIN)` (bỏ vế `last` khi `last = None`), `d_c` = `d` nếu `d ≠ None` và `d > t`, ngược lại `+∞`; `R = R'` | `retry_schedule_two_elements_staggered`, `retry_schedule_new_element_after_stop`, `retry_schedule_seen_capped` |
| K3 | 〃 | `R' ≠ ∅`, không K2, khung là P1 | `n += 1`; `d = t + T(n + 1)` nếu `n < N_RETRY_MAX`, `d = None` nếu `n == N_RETRY_MAX`; `R = R'` | bốn test I-L10, `retry_schedule_moving_layer_no_reset` |
| K4 | 〃 | `R' ≠ ∅`, không K2, khung là P2 | `n` giữ; `d = None` nếu `d = None`, ngược lại `d = max(d, t + T_MIN)`; `R = R'` | `retry_schedule_generation_after_stop` |
| K5 | 〃 | `R' ≠ ∅`, không K2, khung là P3 hoặc P4 | giữ `n`, `d`, `seen`; `R = R'` | `retry_schedule_oscillating_set_bounded` |
| E1 | `budget_generation` tăng (`set_budget`, thả do bảo trì, `R` về/đi, đổi cỡ) | — | máy không đổi; vòng lặp xin một khung (P2 hoặc P3 xử lý) | `retry_schedule_generation_after_stop`, `retry_schedule_wake_only_after_p3` |
| E2 | Đồng hồ qua hạn đánh thức mà không có khung (cửa sổ ẩn, vòng lặp bận) | — | không đổi; khung kế gặp P1 hoặc P2 | `retry_schedule_overdue_jump` |
| E3 | Khung không có kết quả (lỗi validation, khung bỏ trước submit) | — | áp K1–K5 với `R' = R`: khung P1 vẫn tiêu một lượt, nên lỗi lặp lại không sinh lần thử liên tục | `retry_schedule_validation_counts_as_attempt` |
| E4 | Mất device | — | như K1 (`last` giữ) | `retry_schedule_device_lost_clears` |

Hạn đánh thức báo cho vòng lặp: `min(d, last + T_MIN)`, vế sau chỉ khi `seen ≠ ∅`, `g ≠ gs` và `last ≠ None` (đúng
`wake()` của A.8; `last = None` thì P2 chạy ngay ở khung E1 xin, không cần hạn).

**Bất biến** (A.8 kiểm sau **mọi** sự kiện: khung, E1, E2, E4):
1. `n ≤ N_RETRY_MAX`, và `d ≠ None ⇒ n < N_RETRY_MAX`. Không còn `n = 7`: K4 không đổi `n`, `max` với `None` cho `None`,
   nên sau khi hết lượt chỉ (a) (P2) hoặc phần tử mới (K2) gây thử.
2. `|seen| ≤ SEEN_MAX`; `seen = ∅ ⇒ n = 0 ∧ d = None`.
3. `d = None` hoặc `d > t` của khung vừa xử lý (không thử lại trong cùng thời điểm), và `d ≥ last + T_MIN`.
4. Hai lần thử bất kỳ (P1 hoặc P2) cách nhau ≥ `T_MIN`: tối đa 2 lần thử mỗi giây, không livelock.
5. Trong một đợt (từ khi `seen` khác rỗng tới K1/E4): số lần K2 ≤ `SEEN_MAX`; số khung P1 ≤
   `(N_RETRY_MAX + 1) × số lần K2 + N_RETRY_MAX`; số khung P2 ≤ số lần `budget_generation` tăng. Với nội dung tĩnh và lỗi
   kéo dài, khung OOM đầu đưa mọi lớp vào `seen` cùng lúc (một lần K2), nên đúng `N_RETRY_MAX` khung P1 (I-L10).
6. Mỗi cặp (trạng thái, sự kiện) khớp đúng một dòng của nhóm tương ứng; không có trạng thái ngoài bảng.

**Kiểm (tính, A.8; chạy lại ở layerplan-fix5).** 100.000 chuỗi ngẫu nhiên, 20–80 sự kiện mỗi chuỗi (khung với tập ngẫu
nhiên trên 4, 8 hoặc 80 danh tính, khung không kết quả, `set_budget`, mất device, đồng hồ bước 16/17/33 ms, nhảy tới hạn
đánh thức ±1–7 ms, nhảy xa tới 30 s, hạn tới mà không có khung): 4.225.638 khung (337.466 không kết quả, E3), 249.885
E1, 469.344 E2, 49.604 E4; bất biến 1–6 kiểm sau **mọi** sự kiện, 4.994.471 lần kiểm, 0 vi phạm; 1.247.927 lần thử
(1.171.321 P1, 76.606 P2), mỗi lần thử `assert` cách lần trước ≥ 500 ms (bất biến 4), `|seen|` lớn nhất 64; bất biến 5
kiểm bộ đếm của đợt **trước** khi xoá ở 1.069.155 lần đóng đợt (K1, E4). Bản fix4 chỉ đếm vi phạm bất biến 4 (không
`assert`) mà vẫn in "0 (assert)", và xoá bộ đếm đợt ở K1 **trước** khi kiểm, nên lần thử của khung đóng đợt (P1/P2 thành
công) không bao giờ được kiểm (review r5); A.8 thêm hai ca cố định "đợt đóng bằng P1/P2 thành công" (bộ đếm lúc kiểm
`dl = 6` và `p2 = 1`), và mọi ca cố định của test b9 nay `assert` đúng số trong kế hoạch. Số liệu không đổi (cùng seed,
cùng thứ tự gọi `random`). Bản fix3 chỉ kiểm sau khung
có kết quả (E1, E2, mất device `continue` trước khối `assert`), không đặt lại bộ đếm đợt khi mất device và không kiểm vế
P2 của bất biến 5 (review r4); số lần thử không đổi vì cùng seed và cùng thứ tự gọi `random`. Cài đặt thứ hai viết theo văn xuôi 3.12 r2 với các sửa tối thiểu
(danh tính chỉ số, `max(None, x) = None`, khoảng cho (a), chặn `seen`, E3) cho đúng cùng trạng thái sau mọi sự kiện. Văn
xuôi r2 nguyên văn trên cùng chuỗi (danh tính gồm biên, 30 % chuỗi có lớp di chuyển, `max(None, x) = x`): 1.592 bước có
trạng thái ngoài bảng (`n > 6`, hoặc `n = 6` mà có hạn), `|seen|` tới 280.

- Lịch thử nâng `B_eff` (3.11, ADR 0019 8.2) là máy trạng thái **riêng** của `gpu/effect_budget.rs`, không gộp vào R-L:
  renderer báo cho vòng lặp `min` của hai hạn; một khung `QualityRetry` do hạn của `B_eff` chỉ là P1 của R-L khi cũng có
  `t ≥ d`, ngược lại là P2–P4.
- **Test lịch** (b9, CPU trên `gpu/retry.rs`, thời gian ms; mọi thời điểm tính bằng A.8):
  - `retry_schedule_two_elements_staggered`: A thiếu ở t = 0 (K2, `d` = 500); thử ở 500 thất bại (K3, `n` = 1, `d` =
    1.500); B bắt đầu thiếu ở khung thường t = 1.200 (K2, `n` = 0, `d = min(1.500, 1.700)` = 1.500); thử ở 1.500: A phục
    hồi, B thất bại (K3, `n` = 1, `d` = 2.500); thử ở 2.500: B phục hồi (K1) ⇒ `d = None`. Kỳ vọng khung thử đúng ở 500;
    1.500; 2.500. Đột biến: không đặt lại khi có phần tử mới (PL-35) cho 500; 1.500; 3.500; đặt `d = t + T(1)` bỏ `min`
    cho 500; 1.700; 2.700; xoá lịch khi một phần tử phục hồi cho 500; 1.500 rồi B không bao giờ được thử ⇒ đỏ cả ba.
  - `retry_schedule_new_element_after_stop`: A thiếu kéo dài từ t = 0, sáu lần thử tới 23.500, `d = None`; B bắt đầu
    thiếu ở t = 30.000 (K2) ⇒ `d` = 30.500; khung thử ở 30.500 (B thất bại, K3, `n` = 1, `d` = 31.500).
  - `retry_schedule_oscillating_set_bounded`: A thiếu ở t = 0; sau mỗi lần thử tập luân phiên `{A, B}` / `{A}`, 120 s
    đồng hồ giả. B đặt lại lịch đúng một lần (lần đầu vào `seen`); kỳ vọng đúng 7 khung thử ở 500; 1.000; 2.000; 4.000;
    8.000; 16.000; 24.000. Đột biến "`seen` = tập trước `R`" (PL-41: B tính là mới mỗi lần quay lại) thử mãi mỗi 0,5–1 s
    ⇒ đỏ.
  - `retry_schedule_moving_layer_no_reset`: A (danh tính 0) thiếu ở mọi khung, khung mỗi 16 ms, biên dời 1 px mỗi khung, 60 s.
    Kỳ vọng đúng 6 khung thử ở 512; 1.520; 3.520; 7.520; 15.520; 23.520, `|seen| == 1`. Đột biến "danh tính gồm biên"
    (PL-44) cho 7 khung ở 512; 1.024; 2.032; 4.032; 8.032; 16.032; 24.032 (đặt lại mỗi khung tới khi `seen` đầy) ⇒ đỏ.
  - `retry_schedule_seen_capped`: khung k (t = 16k ms, k = 0..3.750) có tập `{0, …, k}`. Kỳ vọng `|seen| == 64` từ khung 63
    trở đi, đúng 7 khung thử ở 512; 1.024; 2.032; 4.032; 8.032; 16.032; 24.032, khoảng nhỏ nhất 512 ms. Đột biến "`seen`
    không chặn" (PL-45) đặt lại mỗi khung: 117 khung thử, mỗi 512 ms, `|seen|` = 3.751 ⇒ đỏ.
  - `retry_schedule_generation_after_stop`: lỗi kéo dài, khung mỗi 10 ms. Sáu khung P1 tới 23.500, `d = None`.
    `set_budget` ở 60.000 ⇒ khung P2 ở 60.000, thất bại (K4): `n == 6`, `d == None`. `set_budget` ở 60.200 ⇒ P3 (chờ),
    khung P2 ở 60.500. Từ 60.510 tới 120.000: 0 khung thử. Đột biến "K4 đặt `d = t + T_MIN` khi `d = None`" (PL-46, văn xuôi
    r2) biến khung 60.500 thành P1 và cho `n == 7` ⇒ đỏ; đột biến "P2 bỏ khoảng `T_MIN`" (PL-47) thử ở 60.200 ⇒ đỏ. Test
    này cấp khung mỗi 10 ms, nên khung 60.500 có sẵn dù hạn đánh thức của P3 bị thiếu (review r4); test dưới kiểm hạn đó.
  - `retry_schedule_wake_only_after_p3`: lỗi kéo dài; vòng lặp mô phỏng **chỉ** sinh khung ở hạn `wake()` (dòng "Hạn
    đánh thức" dưới bảng) hoặc khi được xin (E1 xin một khung; ứng dụng chỉ có khung t = 0). `set_budget` ở 60.000 và
    60.200. Kỳ vọng (tính, A.8 `drive`) khung đúng ở 0; 500; 1.500; 3.500; 7.500; 15.500; 23.500; 60.000 (E1, P2); 60.200
    (E1, P3); 60.500 (từ hạn `last + T_MIN`, P2), không khung nào khác tới 120.000; lần thử đúng một ở 60.500. Đột biến
    "hạn đánh thức bỏ vế `last + T_MIN`" (PL-55) không có khung 60.500, lần thử cuối ở 60.000 ⇒ đỏ. Bản headless
    `retry_headless_wake_after_p3` (b9; `HeadlessRunner` với đồng hồ giả, ứng dụng không xin vẽ sau khung đầu; cách đưa
    `ManualClock` vào headless chưa kiểm, đọc ở b9): cùng danh sách khung, đếm qua bộ đếm lần submit.
  - `retry_schedule_validation_counts_as_attempt` (E3): A thiếu ở 0; thử ở 500 thất bại; khung P1 ở 1.500 lỗi validation
    (không kết quả) ⇒ `n == 2`, `d == 3.500`; khung thường ở 1.516 không thử.
  - `retry_schedule_device_lost_clears` (E4): A thiếu, thử ở 500 thất bại; mất device ở 800 ⇒ `seen = ∅`, `d = None`;
    khung ở 1.000 có `{A}` ⇒ K2, `d` = 1.500.
- Cửa sổ: renderer báo `next_retry_at` cho vòng lặp; vòng lặp hợp nó vào hạn đánh thức (`platform/mod.rs:476`), tới hạn
  sinh đúng một khung `QualityRetry`. Cửa sổ ẩn: không thử theo hạn. Headless: cùng đường của scheduler. Ranh giới:
  `runtime/` không import `gpu` (`check_boundaries.py`), nên hạn đi qua kiểu dữ liệu trung tính của kết quả khung (chi
  tiết ở b9; chưa thiết kế xong).
- `FrameStats::effects_deficient`, `effects_retried` (ADR 0015 QĐ-15) thêm và công khai ở b9 (Q-L5, PM quyết
  2026-12-20; 3.1).
- Đơn giản hoá so với QĐ-15: một lịch cho cả tập (R-L), không một lịch mỗi phần tử; đến hạn thì **mọi** phần tử còn
  thiếu cùng được thử (biên của chúng vào damage). Ghi trong mô tả PR; QĐ-15 đầy đủ thuộc WP sau (WP-FXCACHE cần
  `quality_used` theo khoá).

### 3.13 Bộ đếm

| Bộ đếm | Ý nghĩa ở V1 |
|---|---|
| `layers` | lớp ghép qua target (D-L L7, L9) |
| `layers_flattened` | D-L L4 |
| `layers_culled` | D-L L1, L2, L3 (gồm C-L14), L6 |
| lùi | D-L L5, L8, L10: không vào ba bộ đếm trên; +1 `effects_skipped` (Q-L6) |
| `passes` | +1 mỗi lớp có target |
| `targets_created` | +1 mỗi target lớp tạo mới (không tính ô dùng lại); doc sửa |
| `transient_peak_bytes` | gồm target lớp và attachment của pass lớp; doc sửa |
| `effects_skipped` / `effects_degraded` | lớp lùi / pass lớp hạ 1 mẫu |
| `effect_budget_bytes`, `effect_budget_probe` | `B_k` của lần thử (`None` = ∞), cờ khung thử |
| `Diagnostics::effect_budget_*` | bốn bộ đếm của 8.2 |

Bất biến đếm: `layers + layers_flattened + layers_culled + số lớp lùi` = số lớp được gặp trong phần vẽ (I-L9).

### 3.14 Retained `R` và damage (ADR 0017 QĐ-8)

- Lớp là khối nguyên: nội dung dựng với `records_damage = false`. Lớp ghi **một** lá (`damage.leaf`) vào phần rời của mức
  chứa nó, toạ độ khung.
- **Biên damage tách khỏi quyết định vẽ.** Biên của lá là vùng pixel lớp có thể đổi trong khung này, đọc từ **kết quả**
  của 3.4 sau khi quyết định xong; nó không phải đầu vào của quyết định, và không lượt nào duyệt nội dung chỉ để lấy biên
  damage (D-L L1 giữ nguyên: `o == 0` không duyệt nội dung). Cột "Lá damage" của D-L là nguồn; tóm tắt:
  - culled (L1, L2, L3, L6): `None`, như lá
    không phủ pixel nào hôm nay (`damage.rs:661-664`);
  - có target (L7, L9): target cuối `T_L` (`V` hoặc `V'`, 3.7; quad ghép, đã nằm trong `K ∩ D`);
  - làm phẳng hoặc lùi (L4, L5, L8, L10): `ink ∩ S ∩ K` của 3.6 (hợp mực đã phát vào cha).
- Lớp không đổi khi `Arc::ptr_eq(content)` (hoặc `==` sâu) và `opacity`, `shape`, `cache_hint` bằng nhau. Đổi ⇒ phần rời
  của mức khác khung trước ⇒ damage = biên cũ ∪ biên mới của phần rời (`damage.rs:15-16`). Biên cũ của lớp lấy từ bản ghi
  khung trước, biên mới theo quy tắc trên. Lớp **không** đổi và không lùi/hạ vì ngân sách ở cả hai khung (R-D D1) ⇒ phần
  rời bằng nhau, lớp góp **∅** (dùng lại bản ghi), không góp biên cũ ∪ mới (I-L8 (c)).
- Chuyển đổi opacity (cùng nội dung; ở `0,5` lớp có target):

  | Khung trước → khung này | Biên cũ | Biên mới | Lớp góp vào damage | Pixel đổi do lớp |
  |---|---|---|---|---|
  | `0 → 0,5` | `None` | `V_mới` | `V_mới` | ⊆ `V_mới` |
  | `0,5 → 0` | `V_cũ` | `None` | `V_cũ` | ⊆ `V_cũ` |
  | `0 → 0`, nội dung đổi | `None` | `None` | ∅ | ∅ |
  | `0 → 0`, nội dung không đổi | (phần rời bằng nhau) | | ∅ | ∅ |

- Test b8 (`damage_layer_opacity_0_to_half`, `damage_layer_opacity_half_to_0`, `damage_layer_opacity_0_to_0`): lớp là lá
  rời duy nhất của một segment trên nền đục. Kỳ vọng: biên lá khung sau đúng cột "Biên mới"; damage của khung sau chứa mọi
  pixel khác nhau giữa hai ảnh F của hai khung (so từng pixel, I-L8 (b)); ca `0 → 0` nội dung đổi có `damage_px` của segment
  bằng 0 (suy ra từ `damage.rs:15-20`, kiểm ở b8).
- Lớp trong segment không đổi: dùng lại bản ghi của segment như hôm nay.
- `R`: khung có lớp đi F/P/D bình thường. Ảnh P == F == D từng byte (X10 vế ảnh, I-L8 (a)). P thật sự (vẽ vùng hỏng) chờ
  E-D3b (C-L18).
- **Kết quả vẽ đổi giữa target và lùi (bảng R-D).** Cùng `Arc`, opacity, hình, hint và clip, lớp vẫn đổi giữa target
  (D-L L7, L9) và lùi (L5, L8, L10) khi chỉ ngân sách đổi; vùng chồng lệch tới 48 mã (6.1), nên điều kiện "lớp không đổi"
  ở trên không đủ: bản ghi retained của khung trước sai, và đường C "chỉ chép `R`" (`gpu/retained/policy.rs:508-513`, chạy
  khi damage rỗng) sẽ giữ ảnh cũ. Cơ chế: mỗi lớp lùi vì ngân sách (`B_eff`, `Demand`) và mỗi pass lớp hạ 1 mẫu vì thiếu
  attachment cộng bộ đếm `pub(crate)` `layer_budget_fallbacks`, góp vào `drop_mark` (`gpu/context.rs:903-915`), như lùi
  vì ngân sách của bóng hôm nay. `drop_mark` đổi trong khung ⇒ `FrameEvents::dropped` ⇒ damage toàn khung
  (`FullReason::Dropped`, `damage.rs:768`), và bản ghi khung mang cờ `dropped` nên khung **sau** cũng toàn khung
  (`FullReason::PreviousDropped`, `damage.rs:767`). Hai chiều vì vậy đều vẽ lại toàn khung; không thêm trường so sánh vào
  bản ghi của lớp. Lùi vì `TooLarge` không góp: tất định theo device và `V`, như viewport quá cỡ (`gpu/context.rs:900-902`).
  Lớp lùi và khung OOM còn là phần tử `deficient` cho lịch thử lại (3.12, b9); hai cơ chế độc lập.

  | Dòng | Khung trước | Khung này | Damage do lớp | Đường `R` | Test (b8) |
  |---|---|---|---|---|---|
  | D1 | không lùi/hạ vì ngân sách | không lùi/hạ; lớp không đổi | ∅ (dùng lại bản ghi) | C được nếu cả khung damage rỗng | `unchanged_layer_arc_skips_compare`, `retained_equals_direct_with_layers` |
  | D2 | không lùi/hạ | không lùi/hạ; lớp đổi (nội dung, opacity, hình, hint, clip) | cũ ∪ mới (bảng opacity ở trên) | F/P | `changed_layer_damages_old_and_new`, ba test `damage_layer_opacity_*` |
  | D3 | lớp có target | cùng lớp lùi vì ngân sách | toàn khung (`Dropped`) | F | `retained_layer_target_to_fallback_same_arc` |
  | D4 | lớp lùi vì ngân sách | cùng lớp có target | toàn khung (`PreviousDropped`) | F | `retained_layer_fallback_to_target_same_arc` |
  | D5 | lùi vì ngân sách | vẫn lùi | toàn khung (cả hai lý do; giá: ngân sách thiếu kéo dài thì mọi khung vẽ toàn khung, như bóng hôm nay) | F | `retained_layer_fallback_persists_full` |
  | D6 | lớp con có target dưới cha không đổi | lớp con lùi (hoặc ngược lại) | toàn khung (bộ đếm theo khung, không theo lớp) | F | `retained_child_mode_toggle_full` |
  | D7 | pass lớp 4 mẫu | pass lớp hạ 1 mẫu vì thiếu attachment (hoặc ngược lại) | toàn khung | F | `retained_layer_pass_degraded_full` |
  | D8 | lớp có target, `R` hợp lệ | `set_budget` hạ ngân sách GPU, cùng `Arc` (E1 của R-L từ b9; test b8 chạy trước b9) | theo ca D8a–D8d dưới bảng | theo ca | `retained_layer_set_budget_toggle` (bốn ca) |
  | D9 | — | lùi vì `TooLarge` | không góp `drop_mark`; theo D1/D2 | như D1/D2 | `retained_layer_too_large_not_dropped` (móc từ chối với nguyên nhân `TooLarge`) |
  | D10 | — | cull, làm phẳng, target `V` hay `V'` | tất định theo list, scale, clip, mực (D-L); theo D1/D2 | như D1/D2 | `retained_equals_direct_with_layers` |
  | D11 | — | khung OOM (`Err`) | theo đường có sẵn của khung lỗi (WP này không đổi; chưa kiểm cách bản ghi damage xử lý khung `Err`, đọc ở b8) | — | X15 (c) |

  Test D3/D4 (cùng `Arc` qua ba khung): cảnh golden `layer_opacity_1x` ô trắng (vùng chồng lệch 48 mã giữa nhóm và từng
  hình), `R` bật, khả năng `copy_only` bật và `partial` tắt (cấu hình như `offscreen/msaa_scene_tests.rs:471`). Khung 1
  ngân sách rộng (target); khung 2 móc `DENY_LAYER_TARGETS` (không đổi `budget_generation`) ⇒ lùi; khung 3 bỏ móc ⇒
  target. Mỗi khung: ảnh của đường retained bằng ảnh D cùng khung từng byte, `damage` toàn khung ở khung 2 và 3. Đột biến
  "lùi của lớp không góp `drop_mark`" (PL-42): khung 2 có damage rỗng, đường C chép `R` của khung 1 ⇒ vùng chồng lệch tới
  48 mã ⇒ đỏ.

  Test D1 `unchanged_layer_arc_skips_compare` (I-L8 (c), review r5): cùng cấu hình, hai khung cùng `Arc`, opacity, hình,
  hint, clip, ngân sách rộng, không gì khác đổi. Khung 2: `damage_rects == 0`, `damage_px == 0`, `render_path ==
  Some(RetainedCopyOnly)` (đường C, `gpu/retained/policy.rs:508-513`), ảnh bằng khung 1 từng byte, bản ghi segment chứa
  lớp được dùng lại không so sâu (`Arc::ptr_eq`; đếm phép so qua móc test). Đột biến PL-27 ngược chiều ("lớp không đổi
  vẫn góp biên mới") không có trong kit; test này là oracle của D1.

  **D8 (`set_budget`, review r5: bản trước chỉ ghi "lặp lại D3/D4 bằng `set_budget`", không có ngân sách, trạng thái pool
  hay `R`).** Mã hôm nay: `set_budget` chỉ đổi `ResourceBudget` (`offscreen.rs:580-582`); đầu khung `R` không bị bỏ vì
  ngân sách (`Retained::frame_events` chỉ ghi khoá ngân sách, `gpu/retained.rs:217-235`); dựng (cả `kiểm` của lớp) chạy
  **trước** khi chọn đường (`gpu/draw.rs:597` rồi `:844`), nên khung có damage rỗng vẫn chạy `kiểm`. Phép nhận chỗ
  (`gpu/admit.rs:220-251`, `resource/mod.rs:321-338`) bỏ `R` ở `FitsAfterShed` **và** ở `NoFit { scene_short: true }`:
  thiếu GPU tới mức lớp lùi thì `R` luôn bị bỏ trước (tiền lệ `retained_target_is_shed_before_a_viewport_is_denied`,
  `offscreen/retained_tests.rs:1183-1231`). Vì vậy không có ca "lùi vì thiếu GPU mà giữ `R`"; bốn ca dưới phân biệt theo
  phán quyết của thang 3.8.
  - **Tiền điều kiện chung.** Offscreen mới, `R` bật, `copy_only` bật, `partial` tắt; cảnh: ô trắng của `layer_opacity_1x`
    (một lớp `o = 0,5`, không path nên không attachment; `b = bytes(V)` = 48 × 48 × 4 = 9.216 B ở 1x). Khung 1–3 ngân
    sách mặc định, cùng `Arc`. Khẳng định trạng thái đầu khung 2 bằng đầu khung 3 (ổn định): `TargetPool::book` có đúng
    một ô rảnh cỡ `V` (target của khung trước), `held_without_scene` bằng nhau, `r = scene_bytes() > 0`; khung 3 đi C.
    Từ nhật ký nhận chỗ của khung 3 (`admit_log`; mỗi bước ghi tổng GPU thật gồm phần giữ, `R`, instance và nhu cầu,
    `gpu/admit.rs:253-260`; `Item::Layer` mới ở b7) đọc `u_i`, `u_iii`: tổng của bước nhận chỗ cho lớp ở lần kiểm (i) và
    (iii) (3.6). Khẳng định `δ = u_iii − u_i < min(b, r)` (instance của hai rect, vài trăm byte), để bốn ngưỡng dưới cách
    nhau. Khung 4 (đo): `set_budget` GPU `X`, CPU giữ mặc định, cùng `Arc`. Mỗi ca một offscreen mới chạy lại khung 1–3.
  - **D8a, giữ `R`, giữ target, không thả gì:** `X = u_iii`. Cả hai lần kiểm `Fits`. Kỳ vọng `layers == 1`,
    `targets_created == 0`, nhật ký không `Shed`, `scene_bytes() == r` sau khung; lớp không đổi, không lùi ⇒ D1:
    damage rỗng, đường C, ảnh bằng ảnh D.
  - **D8b, giữ `R`, thả ô rảnh rồi tạo lại target:** `X = u_iii − b`. (i): `u_i > X` ⇒ bước 1 thả ô rảnh cỡ `V` (`b`
    byte) ⇒ `Fits`; (iii) `Fits`. Kỳ vọng `layers == 1`, `targets_created == 1`, không `Shed`, `scene_bytes() == r`;
    không lùi ⇒ D1 (đường C, ảnh bằng ảnh D).
  - **D8c, bỏ `R`, giữ target:** `X = u_iii − b − r`. (i): sau khi thả ô, còn thiếu khi tính `R` (`u_i − b > X` vì
    `δ < r`), vừa khi bỏ `R` ⇒ `FitsAfterShed`: nhật ký `Shed` trước lần nhận chỗ của lớp; (iii) vừa (không còn `R`).
    Kỳ vọng `layers == 1`, `layer_denials == 0`, `scene_bytes() == 0` ngay sau bước, khung không đi C, ảnh bằng ảnh D
    từng byte (đường đọc qua `render_path`, báo, không đoán: `R` có thể được cấp lại sau dựng, tiền lệ trên).
  - **D8d, bỏ `R` và lùi:** `X = u_i − b − r − 1`. (i): `NoFit { scene_short: true }` ⇒ `Shed` trước `Deny` của lớp, lớp
    lùi (L5), `layer_denials` = 1 (`Demand`, ở (i)), `drop_mark` đổi ⇒ damage toàn khung (`Dropped`), `scene_target !=
    Valid`, ảnh bằng ảnh D từng byte, offscreen `Ok`, `render_path` chỉ báo. Khung 5 ngân sách mặc định: lớp có target,
    damage toàn khung (`PreviousDropped`), ảnh bằng ảnh D.
  Mỗi ca khẳng định chuỗi bước của nhật ký (không `Shed` / thả ô rồi nhận / `Shed` rồi nhận / `Shed` rồi `Deny`)
  **trước** khi kiểm ảnh: sai số học về ô rảnh hay instance làm đỏ tiền điều kiện, không cho kết luận sai. D8 không khai
  là oracle của PL-42 (D3 đã bắt): ở D8d đột biến đó chỉ đỏ nếu `R` được cấp lại ngay ở khung 4 (khung 5 khi đó đi C với
  ảnh lùi), điều chưa kiểm.

### 3.15 Offscreen, headless, web

- Offscreen: lùi ⇒ `Ok`; OOM ⇒ `Err(Error::Budget)` và hạ `B_eff` cho `render` sau.
- Headless: như cửa sổ (vòng lặp riêng, `HeadlessRunner`).
- Web: không `Instant::now`, `std::thread`, `pollster`; đồng hồ qua `crate::time`. Chỉ kiểm biên dịch `wasm32`.

## 4. Bất biến

| # | Bất biến | Kiểm bằng |
|---|---|---|
| I-L1 | Khung **không** có lớp: ảnh từng byte và mọi bộ đếm có sẵn bằng `main`; bộ đếm mới bằng 0/`None`/`false`. Ưu tiên cao nhất của WP (chủ dự án duyệt): mọi thay đổi hành vi nằm trong đường lớp (dựng, phát lại, lùi), kể cả ở biên tài nguyên (trần cache glyph, layerb4-fix7) | A/B 82/82 (6.3) cộng 3 ca biên cache glyph (Phụ lục B); `glyph_cache_cap_without_layers_matches_main` (`tests/budget.rs`, chạy nguyên văn trên `main`); vế bộ đếm: phương pháp A/B được chủ dự án chấp nhận ở I-L1 (2026-12-21) thay baseline b0 riêng, không giảm tiêu chí; A/B trên head cuối (layerb4-fix9, bản vá v3): `FULL_EQUAL 170/170` (Phụ lục B.4, ghi chú thực thi 11) |
| I-L2 | Lớp làm phẳng: ảnh bằng cùng nội dung đặt thẳng (từng byte), `targets_created`, `passes` không đổi | A/B cảnh cặp (6.3) |
| I-L3 | Lớp rơi vào D-L L1, L2, L3 hoặc L6: ảnh bằng cảnh không có lớp, không target, `layers_culled` đúng. Ước lượng chữ không bao giờ tự nó gây cull (D-L không dùng `V_t` để cull); lớp `F` (L4) không bao giờ bị cull theo mực | `layer_cull_opacity_zero`, `layer_cull_outside_clip`, `layer_cull_empty_content`, `layer_text_estimate_outside_clip_not_culled`, `layer_text_estimate_inside_clip_ink_outside_culled` (b4) |
| I-L4 | Lớp lùi: ảnh bằng tham chiếu CPU của phương án lùi (G-L2 với đầu vào lùi của 6.1), khung `Ok`, offscreen `Ok`, `effects_skipped` đúng, `over_budget` không đổi | X4 hàng `Layer` (b7) |
| I-L5 | Pixel đổi do lớp `L` nằm trong **biên kết quả** `Out(L)` = cột "Lá damage" của D-L: `V` (L7), `V'` (L9), `ink ∩ S ∩ K` (L4, L5, L8, L10), ∅ (L1–L3, L6); mọi `Out(L) ⊆ K ∩ D`. Bản trước ghi "ngoài `V`": sai khi `V = ∅` mà lớp dựng lại thành target `V'` (L9, `layer_text_estimate_outside_clip_not_culled`; review r4) | oracle biên (6.4) |
| I-L6a | Đại lượng logic, không phụ thuộc pool: tập lớp có target và cỡ của chúng, `layers`, `passes`, `transient_peak_bytes` (từ `Lifetimes` của kế hoạch) bằng mô hình CPU của cây | 6.4 CPU (b3), 6.4 GPU (iii) |
| I-L6b | `targets_created` (tạo mới) = Σ theo mô tả `max(0, cần(desc) − rảnh(desc))`, với `rảnh` = ô rảnh của pool đầu khung cùng mô tả **bất kể loại** (`book.rs:524-538` lọc theo `desc`, không theo `kind`: ô viewport rảnh cùng cỡ dùng được cho lớp), khi không bước thang nào thả ô giữa khung (ngân sách rộng). Pool rỗng ⇒ bằng số target logic | `layer_target_reuse_frames` (3.8), 6.4 GPU (iii) |
| I-L7 | Tổng byte không vượt `ResourceBudget`; khung lập sau lần hạ có byte target lớp ≤ `B_k` | X18, ngẫu nhiên b10 |
| I-L8 | Retained (3.14, R-D). (a) P == F == D từng byte với lớp, và ảnh retained = ảnh D ở mọi chuyển target ↔ lùi. (b) Lớp **đổi** (R-D D2) hoặc khung bị vô hiệu (D3–D7, D8d: toàn khung): damage ⊇ biên cũ ∪ biên mới của lớp, và ⊇ mọi pixel khác nhau giữa hai ảnh F. (c) Lớp **không đổi** và không lùi/hạ vì ngân sách ở cả hai khung (D1, kể cả D8a–D8c; ở D8c khung vẫn vẽ toàn bộ vì `R` bị bỏ, không vì lớp): lớp góp damage ∅ (không phải biên cũ ∪ mới; bản trước ghi (b) không điều kiện, trái D1, review r5) | (a) X10 vế ảnh, bảng R-D (b8); (b) `changed_layer_damages_old_and_new`, ba test `damage_layer_opacity_*`, D3–D7, D8d; (c) `unchanged_layer_arc_skips_compare`, D8a–D8c (`retained_layer_set_budget_toggle`) |
| I-L9 | Bất biến đếm 3.13; mọi bộ đếm tất định với cùng đầu vào và đồng hồ giả (K11) | X7, 6.4 |
| I-L10 | Không vòng OOM: lỗi tiêm kéo dài, đồng hồ giả **tiến qua từng hạn** trong 60 s mô phỏng ⇒ đúng 6 khung `QualityRetry` ở các thời điểm của lịch, không khung nào ngoài hạn, dừng sau lần 6 (thoả trần `≤ N_RETRY_MAX + 1` của X15 (b)) | `retry_schedule_steps_through_deadlines`, `retry_schedule_fixed_steps`, `retry_schedule_odd_steps`, `retry_schedule_overdue_jump` (dưới), X15 (b), X18 (2) |

**Test I-L10** (b9 mức hàm và headless; b10 lặp lại cho lần thử nâng `B_eff` của X18 (2)). Đồng hồ đứng yên không đủ: hạn
không bao giờ tới nên test xanh cả khi không có lần thử nào. Lịch: `T_RETRY(n + 1) = min(0,5 s × 2^n, 8 s)`, khoảng
0,5; 1; 2; 4; 8; 8 s, nên thời điểm thử (tính từ khung OOM đầu ở t = 0) là 0,5; 1,5; 3,5; 7,5; 15,5; 23,5 s (tổng 23,5 s,
khớp ADR 0015 QĐ-15).

- `retry_schedule_steps_through_deadlines`: `ManualClock` tại t = 0, khung 0 OOM, lỗi tiêm kéo dài. Với k = 1..6: đọc
  `next_retry_at` = `d_k`, khẳng định `d_k − d_{k−1}` đúng khoảng của lịch (`d_0` = 0). Đặt đồng hồ `d_k − 1 ns` ⇒ `due`
  sai, vòng lặp không sinh khung, hạn đánh thức bằng `d_k`. Đặt đồng hồ `d_k` ⇒ đúng một khung `QualityRetry`; khung đó
  OOM (lần thử bắt buộc đã chạy: bộ đếm lần submit tăng 1), `n` tăng. Sau lần 6: `next_retry_at == None`. Tiến đồng hồ
  theo bước 10 ms từ 23,5 s tới 60 s (3.650 bước) ⇒ 0 khung. `set_budget` ở t = 60 s ⇒ đúng một khung thử (R-L P2, cách
  lần trước ≥ 0,5 s, QĐ-15 (a)), thất bại (K4): `n` vẫn 6, `next_retry_at` vẫn `None`. Rồi tiến đồng hồ bước 10 ms từ
  60 s tới 120 s ⇒ 0 khung (PL-46 cho thêm một khung P1 ở 60,5 s và `n == 7`).
- `retry_schedule_fixed_steps`: cùng ca, đồng hồ tiến đều 10 ms từ 0 tới 60 s (6.000 bước, không nhảy). Kỳ vọng đúng 6
  khung, mỗi khung là bước đầu tiên có `now ≥ d_k`, danh sách thời điểm như trên. Cả sáu hạn là bội của 10 ms, nên test
  này (như test trên) luôn **gặp đúng hạn**: đột biến `now == deadline` thay `now >= deadline` vẫn xanh ở cả hai. Hai test
  dưới bắt nó.
- `retry_schedule_odd_steps`: cùng ca, bước 17 ms từ 0 tới 60 s (3.529 bước); không hạn nào là bội của 17 ms. Hạn tính từ
  thời điểm thử thật (R-L K3), nên kỳ vọng đúng 6 khung ở 510; 1.513; 3.519; 7.531; 15.538; 23.545 ms (tính, A.8), mỗi khung là bước đầu tiên có `now ≥ d_k`, đúng một lần thử mỗi hạn. Đột biến
  `now == deadline` (PL-33) cho 0 khung; đột biến "hạn tính từ hạn cũ" (đuổi kịp lịch, PL-34) cho 510; 1.513; 3.502;
  7.514; 15.504; 23.511 ⇒ đỏ cả hai.
- `retry_schedule_overdue_jump`: cùng ca. Với k = 1..6, tiến đồng hồ tới `d_k + 1 ns` (không bao giờ đúng hạn) ⇒ đúng một
  khung, `d_{k+1} = d_k + 1 ns + T(k + 1)`. Riêng k = 3: nhảy tới `d_3 + 5 s` (quá hạn xa) ⇒ đúng **một** khung; hỏi lại
  `due` ở cùng thời điểm, không tiến đồng hồ ⇒ sai, 0 khung thêm; `next_retry_at = d_3 + 5 s + 4 s`. Đột biến PL-33 cho 0
  khung; PL-34 đặt hạn kế `d_3 + 4 s`, đã qua, nên sinh khung thứ hai ngay ⇒ đỏ.
- Đột biến của lịch, đều trong bảng kit 6.5: không thử lại (0 khung, PL-29), thử mỗi khung (PL-30), không dừng sau
  `N_RETRY_MAX` (khung thứ 7 ở 31,5 s, PL-31), khoảng không gấp đôi (mọi lần cách 0,5 s, PL-32), `now == deadline` (PL-33),
  đuổi kịp lịch (PL-34), phần tử mới không đặt lại lịch (PL-35), `seen` = tập trước (PL-41), danh tính gồm biên (PL-44),
  `seen` không chặn (PL-45), K4 tạo hạn khi `d = None` (PL-46), P2 bỏ khoảng `T_MIN` (PL-47), hạn đánh thức thiếu vế
  `last + T_MIN` (PL-55) ⇒ mỗi đột biến làm danh sách
  thời điểm hoặc trạng thái sai ⇒ đỏ.

## 5. Các bước (PR nhỏ, tuần tự)

Cỡ gồm test: S < 300 dòng, M 300–700, L > 700. **Cổng chung mỗi bước** (khi home1 rảnh): lệnh CI của CLAUDE.md mục 2
trên home1 qua `remote-check.sh`, cộng `RUSTDOCFLAGS="-D warnings" cargo doc`, `generate_codemap --check`,
`check_boundaries.py`, `cargo check --target wasm32-unknown-unknown`, 0 dòng `SKIPPED:`, `SKIPPED-CAPABILITY:` chỉ theo
WP-MSAA 3.9. GPU chạy `MACON_REQUIRE_GPU=1 … --nocapture`, tuần tự, một tiến trình GPU một lúc.

| Bước | Nội dung và tệp | Test đỏ trước | Cổng riêng | Cỡ |
|---|---|---|---|---|
| **b0** | **Dò/đo trên home1, không đổi sản phẩm, không commit mã thăm dò.** (1) `ε_q` alpha: bench tạm ghi rect alpha `k/255 ± δ` vào target `Rgba8UnormSrgb`, đọc lại, tìm ngưỡng làm tròn của alpha và màu (llvmpipe; WARP nếu có). (2) `render` và `encode_ns` của S20-thẳng (nội dung S20, 7.2, đặt thẳng, không `Layer`: chạy được trên `main`) để biết độ phân giải và biến thiên đo, 3 lượt × 200 khung. (3) `rt1_ab --ignored` trên `main`: lưu 82 sha256 gốc **và** bộ đếm có sẵn của từng ca (6.3: bản thăm dò ghi `<ca>.stats`; bản vá thăm dò lưu nguyên văn trong mục 10 để b4 commit đúng nó). (4) `size_of::<Primitive>()`, `size_of::<RectPrimitive>()` trước thay đổi. **Chỉ baseline**: số cần mã của WP (lượt biên, S20 có lớp, kích thước sau) đo ở b2–b4 (2.3). **Không** thử OOM trên home1 (C-L12) | — | Số ghi vào mục 10; thay các hàng b0 của 2.3 | S |
| **b1** | Tham chiếu CPU (chỉ test): mới `graphics/layer_ref.rs` (`cfg(test)`): mô hình 8 bit theo từng lần ghi, mô hình khoảng (6.1), mô hình `f64`, mặt nạ SDF `f64`, công thức `0019:134` đầy đủ (`N` tham số), ca số X19 (a) và bất biến X19 (b) phần không `Backdrop`, X21 (a) trên hàm mặt nạ; golden CPU `layer_*` (6.2, **PM duyệt ảnh**) | `layer_ref_matches_hand_cases`, `ideal_deviation_counterexample_k1`, `ideal_deviation_counterexample_k20`, `ideal_deviation_counterexample_k50` (ba ca cố định `ε_q = EPS_Q_HIST = 0,4`), `interval_monotone_in_eps` (`ε_q` hiệu chuẩn), `ideal_deviation_report` (chỉ in, ĐO-L3), `design_scenes_interval_equals_ideal` (G-L3: 34 loại pixel và duyệt toàn ảnh), `x19_identity_filter_keeps_pixels`, `mask_band_values`, `layer_ref_fallback_scale_once`, `interval_endpoints_match_dense_sweep` (tập đầu vào, 6.1: hộp mã bằng quét dày, đoạn `M` ở lần ghi trung gian chứa quét dày), `layer_cpu_goldens_match_stored_images` (thêm ở b1: PNG đã lưu, alpha thẳng 6.2) | Trần golden CPU < 100 KiB | M |
| **b2** | Display list (`pub(crate)`): `LayerPrimitive`, `LayerShape`, `CacheHint`, `layer_depth`, `layer_count` (3.3), nhánh `Layer` trong `nested`/`nesting`/`limit_content`/`Drop`/`==`/`Debug`/`has_text`/`max_clip_depth`/`iter_flat`; `Error::InvalidEffect` (`pub`: biến thể của enum `#[non_exhaustive]`, chưa ai trả về ngoài crate) | X2 đủ trừ các ca lỗi của `with_effects` (bộ lọc nội dung, `Backdrop`, `Refraction`: hoãn sang WP-BLUR cùng API, Q-L3; các ca độ sâu lớp, clip, segment, viewport và stack ở đây) (gồm ca 10.000 tầng trong stack 1 MiB), X1 phần opacity, 5 đột biến `DEPTH_MUTATION`, `layer_count_tracks_push_and_limit` (`push`, viewport gán thẳng, `limit_content`), `layer_count_saturates_shared_arc` (3.3) | Đo `size_of::<Primitive>()` sau (2.3) | M |
| **b3** | Kế hoạch và pool (không vẽ): `TargetKind::Layer`, `PassGroup::Layer`, cây hậu tố trong `frame_plan`, lượt biên `content_bounds` (trả `ContentBounds`), hàm thuần `decide` của D-L (`gpu/layer_decide.rs`, 3.4), mô hình CPU của cây (đỉnh, số target, số pass) | `plan_tree_matches_model` (ngẫu nhiên ≥ 10.000 cây, CPU), `content_bounds_contains_ink`, `layer_decision_table_exhaustive` (vét cạn D-L, A.7) | `validate` xanh với mọi cây ngẫu nhiên; đo `content_bounds` (2.3) | L |
| **b4** | Vẽ lớp **một tầng** (`pub(crate)`, chưa công khai, 3.1): `push_layer` nội bộ, gốc toạ độ, ghép không hình (blit), làm phẳng, cull, lùi của lớp không hình (`alpha_scale` qua mọi loại **lá**, hệ số áp một lần, 3.10; viewport và lớp con trong nội dung lớp bị bỏ và đếm tới b6, 3.1), bộ đếm 3.13 | X5 (golden `layer_opacity_*`, PNG alpha thẳng 6.2), X7 phần lớp, I-L2 (`layer_flatten_matches_direct`), I-L3 (`layer_cull_opacity_zero`, `layer_cull_outside_clip`, `layer_cull_empty_content`), `layer_texel_edges_exact`, `layer_rebuilds == 0`, ba test `layer_rebuild_*` một tầng (3.6; `layer_rebuild_keeps_child_target` ở b6), `layer_text_estimate_outside_clip_not_culled`, `layer_text_estimate_outside_clip_flattened`, `layer_text_estimate_inside_clip_ink_outside_culled`, `layer_bounds_union_of_clipped_parts`, `fallback_b4_budget_denied_matches_scaled_direct`, `fallback_b4_real_budget_denied`, `fallback_after_build_denied`, `layer_b4_skips_nested_content`, `layer_target_reuse_frames`, `layer_fractional_coords`, `layer_gradient_origin`, `layer_text_matches_direct`, `layer_text_over_gradient` (6.4) | A/B 82/82 (I-L1; vế bộ đếm nghiệm thu bằng phương pháp A/B được chủ dự án chấp nhận ở I-L1, chạy lại trên head cuối ở layerb4-fix9: Phụ lục B.4); đo S20 so S20-phẳng (2.3): **chưa đo, PM đo ở bước nghiệm thu b4** (Phụ lục C), không tuyên bố đạt | L |
| **b5** | Hình: `gpu/layer.wgsl` mới, pipeline `PerSamples`, mặt nạ SDF, lùi có hình (scissor hộp bao); `LayerShape`, `with_shape`, `shape` vẫn `pub(crate)` | X21 (a) GPU (golden `layer_shape_*`), làm phẳng rect bán kính 0 trùng lưới (ảnh bằng `ClipGroup`), `layer_content_larger_than_shape`, `fallback_shape_scissors_bbox` | `ε_M` chốt và ghi trước test GPU có hình; ảnh khớp CPU theo 6.1 | M |
| **b6** | Lồng và viewport: lớp lồng 8 tầng, lớp trong viewport, viewport trong lớp, MSAA theo pass | `layer_nested_*` (golden), `layer_in_viewport`, `viewport_in_layer`, `layer_rebuild_keeps_child_target` (3.6), `fallback_b6_viewport_and_child_scaled` (3.10; xoá `layer_b4_skips_nested_content`), `layer_parent_four_samples_equal_one`, `layer_over_path_edge_four_samples`, ba test `msaa_flag_*` (3.9) | 1 và 4 mẫu ở pass cha bằng từng byte ngoài hộp bao path nới 1 px; mép path theo oracle 4 mẫu (3.9) | M |
| **b7** | Ngân sách và lùi đầy đủ: thang 3.8 (gồm thả target lớp rảnh), X4 hàng `Layer` (ép sổ từ chối), lùi lồng | X4 `Layer` (ảnh lùi = CPU), `fallback_counts_one_skip_per_layer`, `fallback_offscreen_is_ok`, `fallback_nested_multiplies_opacity`, `fallback_parent_half_child_target_half`, `layer_budget_fits_only_after_dropping_retained` (3.8), `fallback_text_in_target_parent` (oracle chữ khi lùi, 6.4) | I-L4 | M |
| **b8** | Damage và `R`: lá khối nguyên, so lớp, X10 vế ảnh, X14 (e) phần lớp. **Cuối b8: công khai** toàn bộ API lớp (3.1, một đợt); `SDK.md`, `RELEASE_NOTES.md`, CODEMAP | `changed_layer_damages_old_and_new`, `unchanged_layer_arc_skips_compare`, `retained_equals_direct_with_layers`, ba test `damage_layer_opacity_*`, bảy test của bảng R-D (D3–D9, 3.14) | P == F == D từng byte; ảnh retained = ảnh D ở mọi chuyển target ↔ lùi. **Chặn công khai:** hình có cạnh dưới 1 px (#263) phải được xử lý ở `shape_mask` và mô hình CPU trước (nhật ký eng-split-blur) | M |
| **b9** | **Lịch thuần xong** (mục 10); phần nối chờ b8. **Chặn trước khi nối trên web:** vé trễ (ghi chú b9, mục 10). QĐ-15 tối thiểu (3.12; Q-L2 (a), chủ dự án chọn 2026-12-20) và điểm tiêm OOM `#[cfg(test)]` (C-L3); bộ đếm `effects_deficient`, `effects_retried` (Q-L5, công khai ở b9, 3.1); X15 (b), (c), (e) | X15 (b) native mức hàm + headless, (c) offscreen, (e) validation, `retry_schedule_steps_through_deadlines`, `retry_schedule_fixed_steps`, `retry_schedule_odd_steps`, `retry_schedule_overdue_jump`, chín test lịch của R-L (3.12: `retry_schedule_two_elements_staggered`, `retry_schedule_new_element_after_stop`, `retry_schedule_oscillating_set_bounded`, `retry_schedule_moving_layer_no_reset`, `retry_schedule_seen_capped`, `retry_schedule_generation_after_stop`, `retry_schedule_validation_counts_as_attempt`, `retry_schedule_device_lost_clears`, `retry_schedule_wake_only_after_p3`), `retry_headless_wake_after_p3`, `retry_identity_two_fallback_layers`, `retry_identity_stable_across_modes`, `retry_identity_overflow_saturates` (danh tính, 3.12) | I-L10; bất biến 1–6 của R-L | L |
| **b10** | **Phần thuần xong** (mục 10); phần nối chờ b9. `B_eff`: `gpu/effect_budget.rs`, nối vào 3.8 bước 0, nối kết quả khung, bộ đếm | X18 (1)–(5), (7), T1–T9 (mô phỏng thứ tự tới trên mô hình), (8) mô hình ngẫu nhiên, (9) đột biến | X18 xanh (nghiệm thu (2)) | L |
| **b11** | Ngẫu nhiên GPU ≥ 2.000 ca + oracle CPU: `src/offscreen/layer_random_tests.rs` (unit test của crate: dùng `layer_ref.rs`, `TargetPool::book`, móc `#[cfg(test)]`; mục 0) | — | 6.4 | L |
| **b12** | Kit đột biến `changes/WP-LAYER-mutations/run.py` (theo kit RT1) | — | 6.5: ≥ 15 KILLED, mỗi đột biến có oracle đã khai | M |
| **b13** | Commit 1: quy tắc đo và bộ đo `changes/WP-LAYER-perf/` (parser có bảng khoá, ràng buộc chéo, mô hình tham chiếu ngẫu nhiên, 7.3), chế độ `layers` của `examples/frame_report.rs`, **đăng ký trước** khi đo. Commit 2+: đo trên home1, kết quả vào mục 10. ĐO-OOM và ms RTX chạy qua `gpu-run` khi chủ dự án xếp lịch | test của parser | Mục 7 | M |

**Thứ tự và phương án lùi.** b0, b1 vô hại khi dừng. b2–b7 không công khai gì ngoài `Error::InvalidEffect`: dừng ở bất
kỳ bước nào trong đó chỉ để lại mã `pub(crate)` có test. Cuối b8 công khai một đợt, khi mọi tổ hợp ứng dụng dựng được
(lồng, viewport, path, hình, lùi lồng, retained) đã có hành vi và test (3.1). b9 thuộc WP này (Q-L2 (a)); b10 cần b9
(phục hồi `B_eff` dùng lịch QĐ-15 tối thiểu, C-L2). Q-L1 (A) đã duyệt nên b3 cài cây hậu tố, một pass mỗi lớp, không
chờ quyết định nào nữa. Nghiệm thu WP-LAYER cần b10 xanh **và** ĐO-OOM có số (ADR 0019 8.2 điều kiện (1)–(3); 6.7);
merge mã từ b4 trở đi là việc PM lập lịch, nhãn "chưa nghiệm thu" tới lúc đó (Q-L9, PM quyết 2026-12-20).

### 5.1 Điều kiện bắt đầu implementation

Chỉ đạo 2026-12-20: hoàn thiện kế hoạch và chuẩn bị implementation **sau khi** quyết định được ghi đủ, review và CI đạt.

1. **Quyết định đã ghi:** Q-L1–Q-L11 ghi ở 8.2 (ngày, người quyết) và trong thân kế hoạch (bản layerplan-decisions).
   Phần của ADR 0019 (tiêu chí bộ nhớ Q-L1, oracle khoảng của X5 Q-L11) ở PR tài liệu riêng `docs/adr-layer-decisions`,
   chủ dự án xem và merge.
2. **Review:** PR #173 (kế hoạch) qua review độc lập sau bản này, không còn mục chặn; mục "nên sửa" đã sửa hoặc bác có lý
   do trong nhật ký.
3. **CI:** PR #173 xanh mọi job của `.github/workflows/ci.yml` (`check`, `wasm`, `deny`, `boundaries`, `gpu-linux`)
   trên commit cuối.
4. **Thứ tự:** b0 (đo baseline, không đổi sản phẩm) bắt đầu khi 1–3 đạt. PR b1 (oracle theo Q-L11) và PR b3 (kiến trúc
   pass theo Q-L1) không merge trước khi PR ADR ở (1) được chủ dự án merge, để mã không đi trước chữ của ADR.
5. Không mở rộng phạm vi sang Blur/Glass; `Effect` thuộc WP-BLUR (Q-L3).

### 5.2 Giao việc

- **Thực hiện b1–b13:** Codex `main` nếu còn credit; nếu không, Claude (tài khoản Phước). Mỗi bước một PR, theo thứ tự
  mục 5. b0 (đo baseline trên home1): PM xếp lịch home1 và chọn người làm.
- **Review:** reviewer độc lập với người thực hiện bước đó.
- **Đo ngoài CI:** ms RTX và ĐO-OOM qua `gpu-run` khi chủ dự án xếp lịch (8.4).

## 6. Kiểm chứng

### 6.1 Dung sai ≤ 3/255 và cách chứng minh khả thi (C-L10)

Mô hình (tính, A.1): target `*Srgb` 8 bit, màu lưu `round(255 · enc(c))` với `c` tuyến tính premultiplied, alpha lưu
`round(255 · a)`; blend premultiplied trong tuyến tính; GPU được phép làm tròn lệch một mã khi giá trị trước làm tròn nằm
trong `ε_q` của điểm hoà (`ε_q = 0,4`, giá trị đo của kênh màu ở WP-PATH A.12; alpha chưa đo, b0). `layer_ref` nhận
`ε_q` làm **tham số** (layerplan-fix5, review r5): hằng `EPS_Q_HIST = 0,4` cho các test hồi quy của mô hình lịch sử (ba
ca `ideal_deviation_counterexample_*` dưới, chúng chỉ đúng khi `ε_q ≤ 0,41`), và `EPS_Q` hiệu chuẩn (b0; tới lúc đó
0,4) cho mọi cổng (G-L2, G-L3) và số đo.

- **Mô hình khoảng:** mỗi lần ghi trung gian (target lớp) có tập mã có thể (một hoặc hai mã mỗi kênh; với đoạn `M` của
  mặt nạ: bao theo kênh, dưới); khoảng đầu ra `[lo, hi]` là min/max trên mọi tổ hợp của các tập đó (có đoạn `M` thì
  là khoảng bao bảo thủ, không luôn là cực trị chính xác của các trạng thái thực), đầu ra làm tròn đúng. 20.000 ca
  màu, alpha, opacity, nền ngẫu nhiên (1–3 hình): bề rộng p50 1, p90 2, p99 3, lớn nhất 5 mã; 16,8 % ca bề rộng 0;
  0,03 % ca bề rộng > 3 (tính).
- **Cảnh thiết kế** (nội dung đục, màu là mã sRGB nguyên, `o = 0,5`): bề rộng 0 ở cả ba nền trắng, tối 0,1, trong suốt.
  Vùng chồng của nhóm khác hẳn vùng chồng khi opacity từng hình, ví dụ nền trắng: nhóm `[189, 191, 230, 255]`, từng hình
  `[176–177, 143–144, 194–195, 255]`, lệch tới 48 mã (tính).
- **Lồng hai tầng**, nội dung đục mã nguyên, opacity ngẫu nhiên: 5.000 ca, bề rộng lớn nhất 1 (tính).

Cổng:
- **Tập đầu vào theo loại lá.** Mô hình khoảng nhận cho mỗi lá một **tập** giá trị nội dung, không một giá trị, để sai số
  đã biết của từng loại lá nằm **trong** `[lo, hi]` thay vì thành ngoại lệ của cổng:
  - rect, viền, bóng, path màu mã nguyên: giá trị tính `f64` (độ phủ mép tính `f64`; lệch `f32` của shader nằm trong
    `ε_q` của lần ghi);
  - gradient: mã nội dung mỗi kênh màu ∈ `[sample − 3, sample + 3]`, `sample` từ `LinearGradient::sample` (3 là cổng lấy
    mẫu ≤ 3/255 của WP-GRAD); stop đục nên alpha đúng;
  - chữ: tại pixel glyph, trạng thái target của **cả lớp** ∈ `T_d` ± 1 mỗi kênh (`T_d` vẽ thẳng toàn bộ nội dung lớp,
    thay chuỗi lá của lớp đó tại pixel, 6.4; ±1 vì shader không bất biến tịnh tiến chính xác, 3.6); chữ trong lớp
    **lùi**: oracle chữ khi lùi (`T_f`, 6.4), cùng nguyên tắc thay chuỗi lá;
  - mặt nạ hình: `M ∈ [M_f64 − ε_M, M_f64 + ε_M]`; `ε_M` = sai số lớn nhất của cùng công thức SDF tính `f32` trên CPU so
    `f64`, quét dày dải mép, nhân 2 cho `sqrt`/`length` của WGSL không bắt buộc làm tròn đúng; chốt và ghi ở b5
    **trước** khi chạy test GPU có hình. **Đã chốt (2026-12-25, trước mọi mã và test GPU của b5):**
    `ε_M = 7·10⁻⁵` cho cảnh nằm trong 256 px mỗi trục (`layer_ref::EPS_M`), bán kính góc dưới 64 px; `2·10⁻³` cho cảnh tới
    8.192 px, bán kính dưới 2.048 px. Vượt giới hạn thì phải chốt và ghi số mới **trước** khi chạy GPU cho cảnh đó. Căn cứ:
    mục "Nhật ký eng-split-blur". Không nới sau khi có số GPU.
  Cách lấy khoảng đầu ra tuỳ **dạng** tập (b1 sửa; bản trước cho rằng đầu mút của mọi tập là đủ, kể cả `M`: sai):
  - Tập là **tích theo kênh** (hộp mã gradient `sample ± 3`, hộp trạng thái `T_d ± 1`, giá trị đơn): mỗi bước (ghép
    `over`, nhân `o`, làm tròn) đơn điệu theo **từng** mã đầu vào khi giữ các mã khác (màu nội dung tăng, alpha nội dung
    giảm kênh màu và tăng kênh alpha), nên min/max trên các đỉnh của hộp là đủ.
  - Mặt nạ `M ∈ [M_f64 − ε_M, M_f64 + ε_M]`: đầu mút **không** đủ. `M` là một số vô hướng nhân **cả** bốn kênh của nội
    dung khi ghép (`C' = M · C`, 3.7). Khi lớp có mặt nạ ghép vào target của một lớp khác (lần ghi **trung gian**),
    `M` đẩy cả mã màu lẫn mã alpha của bộ đệm đó; ở lần ghép sau, màu của bộ đệm cộng vào đầu ra còn alpha của nó che
    nền (ngược chiều), và hai kênh làm tròn lệch bậc nhau, nên cực trị của đầu ra có thể ở **giữa** đoạn. Phản ví dụ (b1, quét dày): lớp con có mặt nạ (đoạn `M`) ghép vào target của lớp cha: hai đầu mút của `M` cho
    kênh G tối đa 175, một `M` ở giữa đoạn cho 176.
  - Mô hình (`graphics/layer_ref.rs`, `step`): xét `M` **liên tục** trong mỗi lần ghi. Giá trị tuyến tính mỗi kênh bậc
    nhất theo `M`, nên giá trị trước làm tròn (sau mã hoá sRGB) đơn điệu theo `M`; mỗi kênh lấy mọi mã từ mã thấp nhất
    tới mã cao nhất được phép ở hai đầu, gồm mã kề của `ε_q` (**bao theo từng kênh**), rồi tổ hợp các kênh như mọi lần
    ghi trung gian. Bao chứa mọi `M` của đoạn (an toàn, có thể rộng hơn thật). `M` một giá trị thì bao trùng mô hình
    cũ, nên mọi số của 6.1, 6.2, phụ lục A và golden không đổi. Lần ghi **cuối** vào gốc làm tròn đúng, mỗi kênh đơn
    điệu theo `M`, nên hai đầu đoạn đủ và bằng quét dày.
  - Test b1 `interval_endpoints_match_dense_sweep` (tên giữ từ bản trước; nghĩa nay: mô hình so với quét dày), 360 ca:
    hộp mã với đoạn `M` ở lần ghi cuối (gradient, `T_d ± 1`) và lồng với `M` con một giá trị: mô hình **bằng** quét
    dày (mọi mã của hộp; 11 giá trị rời của `M`, ca lồng một giá trị) ở 360/360 ca; lồng với đoạn `M` con (lần ghi
    trung gian): mô hình **chứa** quét dày 13 giá trị ở 120/120 ca, 22 ca rộng hơn (số in của test, báo cáo b1).
  Pixel có nhiều loại lá chồng (trong một lớp hay qua nhiều tầng lớp) lan tập đầu vào của **mọi** lá phủ nó qua cùng mô
  hình; không chọn một loại "trội". Ngoại lệ duy nhất là pixel glyph của lớp có chữ: `T_d` đã gồm mọi lá của lớp đó, nên
  tập `T_d ± 1` thay chuỗi lá của lớp đó (không lan thêm), còn các tầng lớp cha vẫn lan như thường.
- **G-L1 (golden, X5):** pixel golden ngoài dải mặt nạ có bề rộng 0 ở mô hình. `|GPU − ref| ≤ 3/255` mỗi kênh (cổng của
  kế hoạch FX); kỳ vọng ≤ 1. Pixel dải mặt nạ có bề rộng do `ε_M` (không có lần ghi trung gian: nội dung đục mã nguyên,
  mặt nạ tính trong shader, `M` chỉ ở lần ghi cuối nên hai đầu đoạn đủ); b5 báo bề rộng lớn nhất ở dải; G-L1 so với
  khoảng đó nới 3 mã.
- **G-L2 (mọi test GPU có oracle là mô hình CPU `layer_ref`, một cổng):** mọi pixel `GPU ∈ [lo − 1, hi + 1]` (1 cho làm tròn của đầu ra), `[lo, hi]` tính với
  tập đầu vào ở trên, không ngoại lệ, không cổng ±3 riêng cho gradient. Báo bề rộng lớn nhất và tỉ lệ pixel bề rộng > 3,
  riêng theo loại lá.
- **Thứ tự áp cổng:** không cổng nào thay cổng nào; pixel phải qua **mọi** cổng áp cho nó. Golden: G-L2 và G-L1 (ngoài dải
  mặt nạ G-L2 chặt hơn: bề rộng 0 cho `[ref − 1, ref + 1]`; G-L1 vẫn chạy để báo số theo cổng của kế hoạch FX). Test GPU
  khác có oracle CPU: G-L2, cộng oracle riêng của test (I-L5, bộ đếm). G-L3 là test CPU ở b1, chạy trước mọi test GPU;
  trượt G-L3 thì mô hình sai và mọi kết quả G-L2 không có giá trị.
- **Test có oracle từng byte không chạy G-L2** (layerplan-fix4, review r4: 3.10 và G-L2 trước đây chỉ dẫn khác nhau).
  Oracle là phép so từng byte với một ảnh GPU tham chiếu vẽ thẳng, không qua target lớp; nó chặt hơn khoảng, nên thêm
  G-L2 không bắt thêm lỗi nào mà phải mô hình hoá thêm đường lùi từng lá. Danh sách đóng: test lùi của 3.10
  (`fallback_b4_budget_denied_matches_scaled_direct`, `fallback_b4_real_budget_denied`, `fallback_after_build_denied`,
  `fallback_shape_scissors_bbox`, `fallback_b6_viewport_and_child_scaled`, `layer_b4_skips_nested_content`), I-L2
  (`layer_flatten_matches_direct`, `layer_text_estimate_outside_clip_flattened`, cặp cảnh 6.3), I-L3 (ảnh bằng cảnh không
  lớp), `layer_parent_four_samples_equal_one`, P == F == D và ảnh retained = ảnh D (b8, R-D).
  Các test này vẫn chạy I-L5 và bộ đếm. Test khác (gồm X4 hàng `Layer` ở b7, có oracle CPU theo ADR X4) chạy G-L2.
- **Đầu vào mô hình khi lùi (X4 b7, b11).** Lá của lớp lùi vào mô hình với màu premultiplied nhân hệ số `alpha_scale`
  (tích opacity các lớp lùi trên đường, 3.10) và ghi thẳng vào bộ đệm của target gần nhất trên đường (gốc, viewport hay
  lớp có target): lớp lùi không có lần ghi trung gian riêng. Lớp con có target của lớp lùi có lần ghi trung gian như
  thường và ghép với `o_con · a` (3.10). Tập đầu vào theo loại lá (ở trên) áp cho giá trị trước khi nhân hệ số. Ngoại lệ:
  lá **chữ** của lớp lùi không có `T_d` (lớp không có target), nên dùng oracle chữ khi lùi `T_f` của 6.4 (layerplan-fix5,
  review r5): tại pixel glyph, tập `T_f(p)` (hoặc `T_f(p) ± 1`) thay chuỗi lá của **target gần nhất** tại `p`. b11 không
  ép lùi (ngân sách mặc định, 6.4), nên ở V1 chỉ b7 dùng nó (`fallback_text_in_target_parent`, X4).
- **Lý tưởng `f64` là số đo, không là cổng (layerplan-fix4).** *`f64` lý tưởng* = mọi phép tính trong `f64`, **không**
  lượng tử hoá trung gian: nội dung lớp hợp trong tuyến tính premultiplied `f64`, không làm tròn 8 bit của target lớp;
  nền `B` là mã đã lưu (nền thật là target 8 bit); chỉ đầu ra làm tròn **một** lần, `floor(255 · enc(x) + 0,5)` (alpha
  `floor(255 · a + 0,5)`). Khoảng `[lo, hi]` là oracle của GPU (G-L2); lý tưởng chỉ để báo độ lệch.
  - **Vì sao bỏ cổng G-L3a.** Ba bản trước đặt cổng so lý tưởng với khoảng rồi nới hoặc thu hẹp khi có phản ví dụ: bản
    đầu "lý tưởng ∈ `[lo, hi]`" (A.5: 131/20.000 ca ngoài 1 mã), fix1 "lý tưởng ∈ `[lo − 1, hi + 1]` ở mọi ca CPU" (r3:
    `k = 20`, A.6), fix3 cùng cổng trên "miền `k ≤ 3`" dựa trên tìm kiếm ngẫu nhiên (A.6). Review r4 bác miền `k ≤ 3` bằng một ca `k = 1`, kiểm **chính xác**
    bằng `fractions.Fraction` (A.10): primitive đen alpha `254,91/255`, `o = 1 − 0,035/255`, nền trắng, `ε_q = 0,4`.
    Alpha trước làm tròn `254,91`, phần lẻ cách 0,5 là `0,41 ≥ ε_q`, nên mô hình chỉ cho mã 255 và RGB của target bằng 0;
    RGB đầu ra trước làm tròn `255 × 12,92 × 0,035/255 = 0,4522` ⇒ `[lo, hi] = [0, 0]`; lý tưởng
    `255 × 12,92 × (1 − o · a) = 1,6148404` ⇒ 2 (bản trước thừa `/255`; A.10 tính `pre_id = 255 · enc_q(1 − o · a)`,
    review r5); alpha 255 ở cả hai. Cơ chế (suy dẫn, không tìm kiếm): lần ghi có giá
    trị ngoài vùng hoà chỉ có một mã, sai số của nó tới `0,5 − ε_q = 0,1` mã đi tiếp sang đầu ra; ở kênh màu, sai số alpha
    của target nhân với độ dốc sRGB tại đầu ra, tới 12,92 ở nhánh tuyến tính (giá trị tuyến tính ≤ 0,0031308), nên
    `0,1` mã alpha thành tới `1,292` mã màu trước làm tròn ngay ở `k = 1`, và hai phép làm tròn cho lệch 2 mã. Không có
    miền `k ≥ 1` nào mà ±1 đúng cho kênh màu; thu hẹp thêm chỉ chờ phản ví dụ kế. Lệch này là hành vi **đúng** của target
    8 bit (GPU cũng lưu mã 255), không phải lỗi của oracle.
  - **G-L3 (cổng CPU, b1, chỉ pixel golden):** mọi pixel cảnh golden ngoài dải mặt nạ có bề rộng 0 và lý tưởng = `lo =
    hi` (bằng đúng). Đây là phép kiểm trên **đúng** các pixel đó (hữu hạn), không phải cận chung. Mép mọi hình ở bội
    2 dp nên ở 1x, 1,5x, 2x mỗi pixel ngoài dải mặt nạ thuộc đúng một **loại** (cùng chồng lá, cùng nền); bản trước chỉ
    kiểm vùng chồng của golden opacity và ba loại của ô trái golden lồng (review r5). Danh sách đủ, 34 loại, A.10 (3):
    `layer_opacity_*` 3 nền × {ngoài `V`, trong `V` không rect, chỉ đỏ, chỉ xanh, chồng} = 15; `layer_nested_1x` ô trái
    {ngoài `V`, trong `V` không nội dung, chỉ đỏ, chỉ xanh, xanh trên đỏ} = 5 và ô phải (làm phẳng, `o = 1`) {nền, chỉ đỏ,
    chỉ xanh, xanh trên đỏ} = 4; `layer_shape_*` {nền trắng, nền đen} và 2 lớp × 2 nền × `M ∈ {0, 1}` (góc hộp hình
    ngoài hình bo có `M = 0`) = 10. Mọi loại `assert` lý tưởng = `lo = hi`. Test b1 `design_scenes_interval_equals_ideal`
    `assert` cùng 34 loại, rồi **duyệt toàn bộ** ảnh golden CPU: mỗi pixel ngoài dải mặt nạ phải phân loại được (theo hình
    học của cảnh) vào đúng một loại và bằng giá trị của loại đó; pixel không phân loại được ⇒ đỏ.
  - **ĐO-L3 (số đo, không cổng):** b1 `ideal_deviation_report` in khoảng cách lớn nhất từ lý tưởng tới `[lo, hi]` và phân
    bố, theo `k` và riêng kênh màu/alpha, trên bộ ca của A.1, lồng hai tầng và bộ đối nghịch của A.10; b11 in
    `|GPU − lý tưởng|` lớn nhất theo loại lá. Không ngưỡng pass/fail. Số hiện có (tính): A.5 131/20.000 ca và 58/5.000 ca
    lồng lệch 1 mã; A.10 đối nghịch lệch màu lớn nhất 2 mã ở `k = 1` và `k = 2` (kết quả tìm kiếm, không phải cận); ca
    dựng `k = 50` lệch 4 mã ở alpha (A.10 (1b), suy dẫn chính xác bằng `Fraction`, không phải tìm kiếm).
  - **Test hồi quy b1** (mô hình lịch sử, `ε_q = EPS_Q_HIST = 0,4` cố định trong test, không đọc `EPS_Q`):
    `ideal_deviation_counterexample_k1` (ca r4: khẳng định RGB `[lo, hi] = [0, 0]`, alpha `[255, 255]`, lý tưởng RGB 2,
    alpha 255: khoảng **không** chứa 2, và đó là hành vi đúng), `ideal_deviation_counterexample_k20` (ca r3, kênh alpha:
    khoảng `[0, 0]`, lý tưởng 2) và `ideal_deviation_counterexample_k50` (review r5: 50 lá đen alpha `0,09/255`,
    `o = 0,99`, nền trong suốt; mỗi lần ghi alpha `0,09` chỉ cho mã 0 nên alpha lưu 0, khoảng `[0, 0]`; lý tưởng
    `255 × 0,99 × (1 − (1 − 0,09/255)^50) = 4,4167` ⇒ 4, lệch 4 > 3; A.10 (1b) **suy ra từ mô hình** bằng `Fraction`,
    chưa phải số đo GPU). Mô hình đổi làm một trong ba ca vào khoảng ⇒ test đỏ: mô hình đã thôi mô tả làm tròn 8 bit của
    target, phải xem lại trước khi dùng cho G-L2.
  - **Test tham số hiệu chuẩn b1** `interval_monotone_in_eps`: với `ε₂ ≥ ε₁`, khoảng ở `ε₂` chứa khoảng ở `ε₁` (bộ ca A.1
    và ba ca hồi quy); in khoảng và lý tưởng của ba ca ở `EPS_Q` (ĐO-L3). Ba ca hồi quy **phụ thuộc** `ε_q`: ở `ε_q = 0,42`
    phần lẻ 0,91 và 0,09 vào vùng hoà, khoảng thành `[0, 13]` (k1, RGB), `[0, 20]` (k20, alpha), `[0, 29]` (k50, alpha) và
    chứa lý tưởng (tính, A.10 (1c)); vì vậy chúng không chạy với `EPS_Q`.
- **Hệ quả cho tiêu chí ≤ 3/255 (`ENGINE-FX-PLAN.md:140`, X5).** So với lý tưởng chỉ còn ở pixel mà lý tưởng bằng khoảng
  đã được kiểm: pixel golden ngoài dải mặt nạ (G-L3: tham chiếu = lý tưởng = `lo = hi`; G-L1 `|GPU − ref| ≤ 3`; G-L2 cho
  ≤ 1). Lớp làm phẳng và lùi (không lần ghi trung gian của chính lớp) dùng oracle từng byte so ảnh vẽ thẳng (I-L2, 3.10),
  không cần lý tưởng. Mọi pixel khác có ít nhất một lần ghi vào target lớp (ngẫu nhiên b11, gradient, chữ, dải mặt nạ,
  `layer_fractional_coords`, `layer_over_path_edge_four_samples`, test dựng lại, lớp con trong X4 b7): tiêu chí là
  `GPU ∈ [lo − 1, hi + 1]` (G-L2); độ lệch so với lý tưởng chỉ báo (ĐO-L3). Bằng chứng tách theo ngưỡng (C-L10): so
  với **một** tham chiếu ±1 bị bác (bề rộng ≥ 3 ở ≥ 1 % ca; lý tưởng lệch 2 mã ở `k = 1`); ±3 so với **lý tưởng** bị bác
  bằng ca `k = 50` (lệch 4, suy ra từ mô hình, chưa đo GPU); ±3 so với điểm giữa khoảng 8 bit **không** bị bác bởi bằng
  chứng hiện có (bề rộng lớn nhất 5 ≤ 6) và cũng chưa có cận.
- **Quyết định Q-L11 (chủ dự án, 2026-12-20): duyệt oracle khoảng độc lập.** Cổng: G-L1 (golden, `|GPU − ref| ≤ 3/255`),
  G-L2 (khoảng `[lo − 1, hi + 1]` ở mọi pixel có oracle CPU) và G-L3 (golden: lý tưởng = `lo = hi`, test CPU b1).
  ĐO-L3 chỉ là số đo, không ngưỡng. Tiêu chí ≤ 3/255 của `ENGINE-FX-PLAN` giữ cho golden; mọi pixel khác dùng khoảng;
  sai lệch với `f64` lý tưởng được ghi nhận (phản ví dụ `k = 1`: lệch 2 mã RGB; `k = 20`: lệch 2 mã alpha; `k = 50`:
  lệch 4 mã alpha; ba test hồi quy b1). Không phải kết luận "≤ 3/255 bất khả thi", không nới tiêu chí golden. ADR 0019
  X5 cập nhật theo quyết định này (PR tài liệu riêng, mục 0).
- **`ε_q` hiệu chuẩn (b0) khác 0,4** ⇒ trước b1: đặt `EPS_Q`, chạy lại A.1, A.4, A.5, A.9 và A.10 (2), (3) với số đo, cập
  nhật số trong 6.1, 6.2, C-L10; G-L3 trượt ở số đo thì đổi cảnh golden (như đổi opacity của `layer_nested_1x`, 6.2) trước
  b1. A.6 và A.10 (1), (1b) là mô hình lịch sử: giữ `EPS = 0,4`, thêm một dòng như (1c) với số đo. b1 đã làm trước b0
  với `EPS_Q = 0,4` (mục 10): thủ tục này chạy khi b0 có số, trước mọi test GPU dùng G-L1 hay G-L2; golden đổi thì PM
  duyệt lại ảnh.

### 6.2 Golden mới (PM duyệt từng ảnh; không chạy `MACON_UPDATE_GOLDEN` trước khi được duyệt)

Ảnh CPU trong `tests/golden/cpu/` (đích của GPU, sinh bằng `layer_ref.rs`), mép hình ở bội 2 dp để trùng lưới ở 1x và 1,5x.
Tổng phải < 18.400 B còn lại. b1 đếm từ tệp: 325–2.470 B mỗi ảnh (`layer_shape_2x` 2.470 B, vượt ước "dưới 2 KiB" của
bản trước), tổng 5.036 B.

| Tên | Cỡ (dp) | Scale | Nội dung |
|---|---|---|---|
| `layer_opacity_1x`, `layer_opacity_1_5x` | 192 × 64 | 1; 1,5 | Ba ô 64 × 64: nền trắng, nền tối 0,1, trong suốt. Mỗi ô: lớp `o = 0,5` chứa rect đỏ `(220, 40, 40)` [8, 8]–[40, 48] và xanh `(30, 60, 200)` [24, 16]–[56, 56] chồng nhau (màu là mã sRGB) |
| `layer_shape_1x`, `layer_shape_2x` | 96 × 64 | 1; 2 | **Hai lớp**, mỗi lớp một opacity (API chỉ có một `o` cho một lớp; bản trước mô tả một lớp với hai opacity, không dựng được). Nền kẻ ô 8 dp: ô `[8i, 8j]–[8i + 8, 8j + 8]` đen `(0, 0, 0)` khi `i + j` chẵn, trắng `(255, 255, 255)` khi lẻ. Lớp trái: hình `RoundedRect` [4, 8]–[44, 56] bán kính 12 dp, `o = 1` (bán kính khác 0 nên không làm phẳng: target và mặt nạ, D-L L7), nội dung rect đục `(40, 160, 60)` [0, 0]–[48, 64]. Lớp phải: hình [52, 8]–[92, 56] bán kính 12 dp, `o = 0,75`, nội dung rect cùng màu [48, 0]–[96, 64]. Nội dung lớn hơn hình nên `V` = hộp hình, không dựng lại. Pixel trong hình, ngoài dải mặt nạ (tính, A.9, bề rộng 0): lớp trái `[40, 160, 60, 255]`; lớp phải trên ô trắng `[141, 190, 145, 255]`, trên ô đen `[34, 140, 52, 255]`. Ngoài hai hình: bằng nền. Dải mặt nạ: khoảng theo `ε_M` (G-L1) |
| `layer_nested_1x` | 96 × 64 | 1 | Nền trắng. Ô trái [0, 0]–[48, 64]: lớp ngoài `o = 0,75` chứa rect đỏ `(220, 40, 40)` [4, 8]–[28, 40] rồi lớp con `o = 0,75` chứa rect xanh `(30, 60, 200)` [16, 24]–[44, 56]. Ô phải: cùng nội dung dời +48 dp, cả hai lớp `o = 1` (làm phẳng) để so. Pixel ô trái (tính, A.4, bề rộng 0): chỉ đỏ `[229, 141, 141, 255]`, chỉ xanh `[178, 181, 226, 255]`, xanh trên đỏ `[168, 144, 200, 255]` |

Không thêm ảnh GPU vào `tests/golden/` (GPU so với ảnh CPU).

- **Quy ước alpha của PNG (b1; b4 và b5 so theo quy ước này).** Ảnh golden lưu theo hợp đồng của `offscreen::Image`
  (sRGB 8 bit, alpha **thẳng**; `layer_ref::straight`, cùng phép đổi với `straight_channel` của `offscreen.rs` nhưng tính
  `f64`), để so trực tiếp với ảnh GPU đọc về. Giá trị trong 6.1, 6.2, A.4, A.9, A.10 và G-L3 là **mã target**
  (premultiplied); hai cách trùng nhau ở mọi pixel đục. Ô trong suốt của `layer_opacity_*` khác: chỉ đỏ là mã target
  `[161, 26, 26, 128]`, trong PNG `[219, 39, 39, 128]`; chỉ xanh và chồng là `[19, 41, 146, 128]`, trong PNG
  `[30, 59, 199, 128]` (test b1 `layer_ref_matches_hand_cases` khẳng định cả hai phép đổi).

- `layer_nested_1x` đổi opacity từ `0,5`/`0,5` (bản đầu) sang `0,75`/`0,75`: với `0,5`/`0,5`, vùng xanh trên đỏ có bề rộng 1
  ở kênh đỏ (`[215–216, 190, 211, 255]`), trái G-L1 (golden chỉ dùng pixel bề rộng 0). Quét 9 cặp opacity
  `{0,25; 0,5; 0,75}²` chỉ ba cặp cho bề rộng 0 ở cả ba loại pixel (A.4).
- Gradient và chữ **không** vào golden: màu gradient không phải mã nguyên và mép glyph có độ phủ phần lẻ, nên bề rộng
  khoảng không bằng 0 (G-L1 không áp được). Hai loại lá này có test riêng với oracle xác định (6.4).

### 6.3 A/B từng byte

- **I-L1:** `rt1_ab --ignored` trên nhánh và trên `main` (b0 (3)): 82/82 sha256 bằng nhau, và mọi bộ đếm có sẵn bằng nhau.
  Chạy ở b4, b7, b10 (các bước chạm đường vẽ chung). **Baseline bộ đếm (layerplan-fix5, review r5).** `rt1_ab` hôm nay
  chỉ ghi ảnh hoặc lỗi (`tests/offscreen/rt1_ab.rs:48-64`); `FrameStats` đưa vào sink bị bỏ (`:318`, `:497`), nên 82
  sha256 không đủ cho vế bộ đếm. b0 chạy trên `main` một bản thăm dò (không commit) của `rt1_ab.rs` ghi thêm
  `<ca>.stats` cho mỗi ca: mỗi dòng `tên=giá trị` theo **danh sách tên cố định** gồm mọi trường của `FrameStats`
  (`profile.rs`) **trừ** trường thời gian không tất định (`frame_ns`, `encode_ns`, `upload_ns`, `acquire_ns`, `present_ns`,
  `present_interval_ns`, `gpu`, `gpu_samples_dropped`), cộng `ResourceStats::diagnostics` sau ca. Lưu 82 tệp `.stats` và
  sha256 của chúng cùng 82 sha256 ảnh; bản vá thăm dò lưu nguyên văn trong mục 10. b4 commit đúng bản vá đó (chỉ test),
  nên nhánh sinh cùng định dạng; trường **mới** của WP (`layers`, …) không nằm trong danh sách cố định mà được khẳng
  định riêng bằng 0/`None`/`false` (I-L1 vế sau). Trường bị loại được liệt kê trong mô tả PR b4.
- **I-L2:** cặp cảnh mới (lớp `o = 1` không hình; lớp có hình rect bán kính 0 trùng lưới; lớp lồng toàn làm phẳng) so với
  cùng nội dung đặt thẳng: ảnh bằng nhau từng byte, `targets_created` và `passes` bằng nhau.

### 6.4 Ngẫu nhiên có oracle độc lập

- **CPU (b3):** ≥ 10.000 cây lớp ngẫu nhiên (độ sâu ≤ 8, ≤ 24 lớp, xen `Clip`, `Segment`, `Viewport`, opacity gồm 0 và 1,
  hình gồm bán kính 0 trùng và lệch lưới). Mô hình riêng tính tập lớp có target, `passes`, `transient_peak_bytes` (thứ tự
  hậu tố, đời sống từ pass ghi đầu tới pass đọc cuối), phân hoạch đếm 3.13: các đại lượng logic của I-L6a. Test CPU này
  không có pool nên không nói gì về `targets_created` (I-L6b). Mô hình **không** gọi `FramePlan`,
  `Lifetimes` hay `content_bounds`.
- **GPU (b11, `src/offscreen/layer_random_tests.rs`):** ≥ 2.000 ca, ảnh 96 × 64 dp, scale ∈ {1; 1,25; 1,5; 2}. Nội dung: rect đục màu mã nguyên, rect alpha
  `k/4`, path đơn giản, rect gradient tuyến tính (2–4 stop mã nguyên đục, hướng ngẫu nhiên; ≥ 25 % ca), một dòng chữ
  (≥ 25 % ca; phông test của repo). Oracle: (i) ảnh ∈ khoảng của `layer_ref.rs` (G-L2); (ii) pixel đổi so với ảnh không
  lớp nằm trong hợp `Out(L)` (I-L5), đọc qua móc bản ghi lớp (3.6) và kiểm độc lập với mô hình: `Out(L) ⊆ S ∩ K ∩ D`, và
  `Out(L) = V` của mô hình CPU ở lớp L7; (iii) bộ đếm bằng mô hình CPU (I-L6a; `targets_created` theo I-L6b với trạng thái pool đầu
  khung: trước mỗi ca đọc đa tập mô tả ô rảnh của pool qua `TargetPool::book` (`gpu/targets.rs:496`) làm đầu vào của mô
  hình; ngân sách mặc định nên không thả giữa khung, khẳng định thang thả trả 0). Báo tỉ lệ pixel bề rộng > 3 và
  `|GPU − lý tưởng|` lớn nhất (ĐO-L3, không cổng), riêng theo loại lá. Tham chiếu tính từ list bằng mã riêng (không dùng mã vẽ của
  engine, chỉ dùng hàm sRGB `f64` độc lập), trừ hai loại dưới. Hai loại này chỉ đổi **tập đầu vào** của mô hình (6.1),
  cổng vẫn là G-L2:
  - **Gradient:** màu nội dung tại tâm pixel lấy từ `LinearGradient::sample` (tham chiếu CPU của WP-GRAD, dùng ở
    `tests/offscreen/paint_random.rs`), toạ độ **khung**; tập đầu vào `[sample − 3, sample + 3]` mỗi kênh màu (6.1), rồi
    mô hình khoảng như trên.
  - **Chữ:** oracle vi sai. Mỗi ca có chữ thêm một `render` **toàn bộ** nội dung của lớp (mọi lá, đúng thứ tự), đặt
    thẳng, không lớp, trên nền trong suốt, cùng scale, trong cùng clip tổ tiên: ảnh đó là `T_d`. Áp ở pixel `p` nằm trong
    hộp glyph nới 1 px của một lá chữ của lớp **và** trong target cuối `T_L` của lớp (3.7: `V` ở L7, `V'` ở L9; đọc qua
    móc bản ghi lớp; với `V = ∅` chỉ có `V'`, review r4). Tại `p`, `T_d(p) ± 1` mỗi kênh là tập của **toàn bộ trạng thái target** của lớp
    (đã gồm mọi lá chồng ở `p`: rect, gradient, path, chữ): mô hình **thay** chuỗi lá của lớp đó tại `p` bằng tập này,
    không lan thêm tập của từng lá của chính lớp đó (lan thêm thì gradient hay rect dưới chữ bị tính hai lần; review r4).
    Từ tập đó mô hình đi tiếp như mọi lớp: ghép `o`, `M`, lên nền, và lên các tầng lớp cha nếu có. ±1 vì shader không bất
    biến tịnh tiến chính xác (3.6); không coi `T_d` bằng target từng byte. Pixel khác của lớp dùng tập theo loại lá như
    (i). Bộ sinh chỉ đặt chữ ở lớp **lá** (nội dung không có lớp con), để `T_d` vẽ thẳng không đi qua mã lớp.
  - **Chữ trong lớp lùi (layerplan-fix5, review r5).** Lớp lùi `F` (D-L L5, L8, L10) không có target nên không có `T_d`;
    lá của nó ghi thẳng vào **target gần nhất** `T*` trên đường (gốc, viewport hoặc lớp có target), nhân `a` = tích
    opacity các lớp lùi trên đường (3.10). Tiền điều kiện (cảnh test đặt, bộ sinh nếu sau này ép lùi phải giữ): `a` là
    lũy thừa của 2 (tự nhân alpha bằng đúng `alpha_scale`, 3.10), và nội dung của `T*` không có lớp nào có target hay
    viewport (mọi lớp khác trong `T*` cũng lùi hoặc làm phẳng), để ảnh tham chiếu không đi qua mã lớp. `T_f` = render
    thẳng **toàn bộ** nội dung của `T*` (mọi lá, đúng thứ tự, trước, trong và sau `F`), mỗi lớp lùi thay bằng nội dung của
    nó với alpha của mọi màu tự nhân hệ số của nó, cùng scale và clip, trên trạng thái đầu của `T*` (trong suốt với target
    lớp hay viewport; màu nền khung với gốc). Tại pixel `p` trong hộp glyph nới 1 px của một lá chữ của `F` và trong
    target của `T*`: (α) `T*` là gốc ⇒ ảnh tại `p` ∈ `{T_f(p)}` (cùng toạ độ, không tịnh tiến: oracle từng byte như 3.10);
    (β) `T*` là target lớp ⇒ trạng thái target của `T*` tại `p` ∈ `T_f(p) ± 1` mỗi kênh (tịnh tiến gốc `g`, 3.6). Tập đó
    **thay** chuỗi lá của `T*` tại `p` (gradient, rect dưới chữ, lá sau chữ, kể cả trạng thái đầu): không lan thêm tập
    của từng lá đó, vì `T_f` đã chứa chúng (tránh tính hai lần, như `T_d`). Từ tập đó mô hình đi tiếp: ghép `o` của `T*`,
    `M`, lên nền và các tầng cha.
- **Test cố định (b4)**, để PL-5 và đột biến gốc của chữ có test xác định, không phụ thuộc bộ sinh ngẫu nhiên:
  - `layer_gradient_origin`: canvas 96 × 64 dp nền trắng, scale 1 và 1,5. Lớp `o = 0,5`, không hình, chứa rect
    [32, 16]–[96, 64] dp tô gradient tuyến tính từ (32, 0) dp đen `(0, 0, 0)` tới (96, 0) dp trắng `(255, 255, 255)`. Gốc
    `g = (32, 16)` dp. Oracle như ca gradient ở trên. Bỏ trừ gốc ở bản ghi gradient (PL-5) dời `t` đi `32 / 64 = 0,5`, kênh
    lệch hàng chục mã ⇒ đỏ.
  - `layer_text_matches_direct`: canvas 96 × 32 dp nền trắng, scale 1 và 1,5. `Clip` [32, 0]–[96, 32] dp (`ClipGroup`, neo
    cạnh trái và trên của `V`) chứa lớp `o = 0,5` không hình với chữ "Ag" đen cỡ 16 dp tại (40, 8) dp. **Gốc dự kiến tính
    độc lập** trước khi kiểm ảnh: `E_t` = hộp layout (góc trên-trái = `origin` = (40, 8) dp, `display_list.rs:419-420`)
    nới 1 em = 16 dp, nên bắt đầu tại (24, −8) dp; `E_p = ∅`; `V = V_t = E_t ∩ K ∩ D` bắt đầu tại
    (max(24, 32), max(−8, 0)) = (32, 0) dp, tức `g` = (32, 0) px ở 1x và (48, 0) px ở 1,5x. Cả hai thành phần của `g` do
    clip quyết định nên không phụ thuộc số đo phông (bản trước không có `Clip`: khi đó `g.x` = 24 dp, không phải 32, và API
    lớp không có tham số đặt biên). Cạnh phải và dưới của `V` phụ thuộc layout: test đọc, không kỳ vọng số. Test đọc `V`
    thực tế qua móc `#[cfg(test)]` (bản ghi `V` của từng lớp trong khung), khẳng định `g` bằng giá trị dự kiến, `I ⊆ V` và
    `layer_rebuilds == 0` **trước** khi kiểm ảnh; rồi oracle vi sai như ca chữ ở trên. Bỏ trừ gốc ở instance glyph (PL-28)
    vẽ glyph tại x = 40 dp trong toạ độ target thay vì 8 dp, trong target rộng `V.x1 − 32` dp: glyph lệch 32 dp, phần lớn
    bị cắt ⇒ đỏ.
  - `layer_text_over_gradient` (chữ chồng gradient trong cùng lớp lá, review r4): cùng canvas, scale, `Clip` và lớp như
    test trên, nội dung là rect [32, 0]–[96, 32] dp tô gradient tuyến tính ngang từ đỏ `(220, 40, 40)` tới xanh
    `(30, 60, 200)` (stop đục mã nguyên) rồi chữ "Ag" đen tại (40, 8) dp **trên** gradient. `V` = `K ∩ D` (do `E_p` của
    gradient), `g` = (32, 0) dp; khẳng định `layer_rebuilds == 0` trước khi kiểm ảnh. Oracle: pixel glyph theo `T_d ± 1`
    (thay chuỗi lá, `T_d` đã chứa gradient dưới chữ), pixel khác theo tập gradient `sample ± 3`; G-L2. Đột biến opacity
    từng hình (PL-3) cho ở lõi glyph `0,5 · đen over (0,5 · gradient over trắng)` thay `0,5 · đen + 0,5 · trắng`, lệch
    hàng chục mã ⇒ đỏ.
- **Test cố định cho chữ trong lớp lùi (b7, X4)** `fallback_text_in_target_parent` (layerplan-fix5, review r5): cùng
  canvas, scale 1, `Clip` như `layer_text_over_gradient`. Lớp cha P `o = 0,5` không hình chứa rect gradient
  [32, 0]–[96, 32] dp (như trên) rồi lớp con F `o = 0,5` không hình chứa chữ "Ag" đen tại (40, 8) dp. Móc
  `DENY_LAYER_TARGETS` từ chối F ở (i), chọn theo con trỏ nội dung (3.12) ⇒ F lùi (L5), P có target (L7). Khẳng định
  trước ảnh (bản ghi lớp): dòng D-L của F là L5, của P là L7, `g` của P = (32, 0) dp, `layer_rebuilds == 0`,
  `effects_skipped == 1`, `layers == 1`. Oracle: `T_f` = nội dung của P vẽ thẳng (gradient, rồi chữ alpha tự nhân 0,5),
  nền trong suốt, cùng `Clip`; pixel glyph của F theo (β) của 6.4 (`T_f ± 1` thay chuỗi gradient + chữ), pixel khác theo
  tập gradient `sample ± 3`; ghép `o = 0,5` lên trắng; G-L2. PL-18 (lùi không nhân `alpha_scale` vào chữ) cho lõi glyph
  của target P là đen đục thay `0,5 · đen over gradient`: sau ghép, `0,5 · đen + 0,5 · trắng` thay
  `0,5 · (0,5 · đen over gradient) + 0,5 · trắng`: lõi glyph (độ phủ 1) ra `[188, 188, 188]` thay `[196–212, 189,
  189–200]`, lệch 8–24 mã ở kênh đỏ với `t` của gradient trong [0,125; 0,5] (tính, nội suy sRGB hoặc tuyến tính đều vậy),
  vượt xa `T_f ± 1` ⇒ đỏ. PL-26 (target con kế thừa `alpha_scale`)
  không áp: F không có target.
- **Mô hình `B_eff` (b10, X18 (8)):** chuỗi ngẫu nhiên OOM/sạch/validation/mất device/`set_budget`/damage/thời gian
  (native: kết quả tới trước lần lập kế hoạch kế), so mọi trạng thái và bộ đếm sau mỗi sự kiện. Thứ tự tới đảo (web) chạy
  trên mô hình, chưa trên cài đặt.

### 6.5 Kit đột biến (≥ 15; dự kiến 58)

Kit `changes/WP-LAYER-mutations/run.py` theo kit RT1: chạy trên home1, cây không có `.git`, vá trong bộ nhớ, khớp đúng một
lần, khôi phục ở `finally`, nền phải `PASS`, nhóm tiến trình riêng có timeout; `KILLED` chỉ khi panic ở dòng `assert*!`
của tệp oracle đã khai; lỗi validation của wgpu là `INFRA_ERROR`.

| # | Đột biến | Test phải đỏ |
|---|---|---|
| PL-1 | Tint ghép `(o, o, o, 1)` (quên nhân alpha) | X5 golden `layer_opacity_*` ô trong suốt |
| PL-2 | Ghép `o²` (nhân opacity hai lần) | X5 |
| PL-3 | Opacity áp từng hình thay vì nhóm (vẽ thẳng có `alpha_scale` khi cấp được target) | X5 vùng chồng, `layer_text_over_gradient` (lõi glyph) |
| PL-4 | Bỏ trừ gốc `g` ở instance rect | X5, I-L5 |
| PL-5 | Bỏ trừ gốc ở bản ghi gradient | `layer_gradient_origin` (b4); 6.4 GPU ca gradient |
| PL-6 | Instance trừ `g + (1, 0)` thay `g` (gốc lệch 1 pixel; target và `V` giữ nguyên; lá dời sang **trái** 1 px trong target). Bản trước ghi "làm tròn xuống thay ra ngoài": ở góc trên-trái làm tròn ra ngoài chính là `floor`, đột biến không đổi gì | `layer_texel_edges_exact` (cột trái của rect bị cắt, cột biên phải của target trong suốt), `layer_fractional_coords` |
| PL-7 | Làm phẳng khi `o < 1` | X5, `layers_flattened` của X7 |
| PL-8 | Không làm phẳng khi đủ điều kiện | I-L2 (`targets_created`) |
| PL-9 | Cull `o == 0` bị bỏ (vẫn tạo target) | I-L3 (`targets_created`) |
| PL-10 | Biên lớp không giao clip tổ tiên | mô hình 6.4 (đỉnh bộ nhớ), `transient_peak_bytes` |
| PL-11 | `transient_peak_bytes` không tính target lớp | 6.4 CPU |
| PL-12 | Thứ tự pass: cha trước con | `validate` K-luật, X5 (ảnh trống) |
| PL-13 | Mặt nạ theo dấu `d` (mép cứng) | X21 (a), golden `layer_shape_*` |
| PL-14 | Mặt nạ `clamp(d_px, 0, 1)` (dải lệch 0,5 px) | X21 (a) |
| PL-15 | Ghép có hình không nhân `o` | golden `layer_shape_*` lớp phải (`o = 0,75`) |
| PL-16 | `nesting` không đếm `Layer` | X2 |
| PL-17 | `layer_depth` đặt lại ở `Viewport` | X2 ca `Layer → Viewport → Layer` |
| PL-18 | Lùi không nhân `alpha_scale` vào chữ | `fallback_b4_budget_denied_matches_scaled_direct` (dòng chữ, oracle từng byte: lõi glyph đen đục thay đen alpha 0,5), `fallback_text_in_target_parent` (b7, X4, oracle chữ khi lùi 6.4: lõi glyph lệch 8–24 mã) |
| PL-19 | Lùi không đếm `effects_skipped` | `fallback_counts_one_skip_per_layer` |
| PL-20 | Lùi cộng `over_budget` (offscreen trả `Err`) | `fallback_offscreen_is_ok` |
| PL-21 | `B_eff` hạ theo `B_eff` thay `min(B_eff, U_k)` | X18 (2) |
| PL-22 | `B_eff` bỏ sàn `P_sạch` | X18 (2) |
| PL-23 | Lớp `acquire` ở lần kiểm trước (3.6 (i)), như viewport | `layer_rebuild_budget_fits_one_target` |
| PL-24 | Mực có hiệu lực bỏ `∩ S` chỉ trong `I` (3.6; `V'` vẫn giao `S`) | `layer_content_larger_than_shape` (`layer_rebuilds == 1`, `layer_overflow_after_rebuild == 1`; cỡ target không đổi) |
| PL-25 | Lần dựng lại đếm lại lá riêng (`primitives`) | `layer_rebuild_keeps_child_target` |
| PL-26 | Target con kế thừa `alpha_scale` của cha (áp hai lần) | `fallback_parent_half_child_target_half` |
| PL-27 | Lá damage của lớp có target ghi `None` | `damage_layer_opacity_half_to_0` |
| PL-28 | Bỏ trừ gốc ở instance glyph | `layer_text_matches_direct` (b4); 6.4 GPU ca chữ |
| PL-29 | Không thử lại theo hạn | `retry_schedule_steps_through_deadlines` (0 khung) |
| PL-30 | Thử mỗi khung | `retry_schedule_fixed_steps` (khung ngoài hạn) |
| PL-31 | Không dừng sau `N_RETRY_MAX` | `retry_schedule_steps_through_deadlines` (khung thứ 7 ở 31,5 s) |
| PL-32 | Khoảng không gấp đôi (mọi lần 0,5 s) | `retry_schedule_steps_through_deadlines` (khoảng `d_k − d_{k−1}`) |
| PL-33 | `due`: `now == deadline` thay `now >= deadline` | `retry_schedule_odd_steps` (0 khung), `retry_schedule_overdue_jump` |
| PL-34 | Hạn kế tính từ hạn cũ (đuổi kịp lịch) thay từ thời điểm thử | `retry_schedule_odd_steps` (thời điểm), `retry_schedule_overdue_jump` (khung thứ hai ngay) |
| PL-35 | Phần tử mới không đặt lại lịch (R-L K2) | `retry_schedule_two_elements_staggered` (3.500 thay 2.500) |
| PL-36 | Cull theo `E` gồm ước lượng chữ (D-L chỉ cull theo `V_p`) | `layer_text_estimate_outside_clip_not_culled` |
| PL-37 | Kiểm trước (3.6 (i)) bỏ `Demand` | `fallback_b4_real_budget_denied` (`layer_denials` ở (iii) thay (i)) |
| PL-38 | Cờ path theo lớp chứa path trong list, không theo pass nhận lệnh vẽ (3.9) | `msaa_flag_follows_flattened_child`, `msaa_flag_follows_fallback_child` |
| PL-39 | `acquire` không dùng lại ô rảnh | `layer_target_reuse_frames` (khung 2) |
| PL-40 | Bỏ `∩ S` ở cả `I` và `V'` (3.6) | `layer_content_larger_than_shape` (target 96 × 64, 24.576 B) |
| PL-41 | `seen` của lịch = tập `deficient` trước (3.12) | `retry_schedule_oscillating_set_bounded` |
| PL-42 | Lùi của lớp vì ngân sách không góp `drop_mark` (3.14, R-D) | `retained_layer_target_to_fallback_same_arc` (đường C chép `R` cũ) |
| PL-43 | Góc trên-trái của `E_p` làm tròn vào trong (`ceil`) | `layer_fractional_coords` ca (b) (`g.x` = 8.004 thay 8.003 ở `V` giai đoạn A, `layer_rebuilds == 1` thay 0; ảnh cuối có thể đúng nhờ dựng lại) |
| PL-44 | Danh tính phần tử `deficient` gồm biên `paint` (R-L, văn xuôi r2) | `retry_schedule_moving_layer_no_reset` (7 khung thay 6) |
| PL-45 | `seen` không chặn ở `SEEN_MAX` (R-L K2) | `retry_schedule_seen_capped` (117 khung, `|seen|` = 3.751) |
| PL-46 | K4 đặt `d = t + T_MIN` khi `d = None` (văn xuôi r2 `max(None, x) = x`) | `retry_schedule_generation_after_stop` (`n == 7`), `retry_schedule_steps_through_deadlines` (khung P1 ở 60,5 s) |
| PL-47 | P2 bỏ khoảng `T_MIN` (R-L) | `retry_schedule_generation_after_stop` (khung thử ở 60,2 s) |
| PL-48 | Bỏ kiểm `I = ∅` trước `I ⊆ V` (D-L L6, văn xuôi r2) | `layer_text_estimate_inside_clip_ink_outside_culled` (`targets_created == 1`) |
| PL-49 | Làm phẳng xét sau giai đoạn mực (D-L L4, thứ tự văn xuôi r2) | `layer_text_estimate_outside_clip_flattened` (`layers == 1`) |
| PL-50 | `V = (E_p ∪ E_t) ∩ SKD` thay hộp bao của `V_p ∪ V_t` (3.4) | `layer_bounds_union_of_clipped_parts` (3.584 B thay 256 B) |
| PL-51 | Danh tính lớp không cộng `layer_count` khi bỏ qua nội dung (3.12) | `retry_identity_stable_across_modes` (móc chọn B theo con trỏ nội dung; khung 5 bản ghi B danh tính 1 và `R' == {1}` thay `{2}`) |
| PL-52 | Mực của lá cắt theo hộp dựng `W` (3.6) | `layer_rebuild_once_on_overflow` (`layer_rebuilds == 0`, mép phải mất) |
| PL-53 | Dựng lại ghi instance ghép của lớp con với gốc `g` cũ thay `g'` (3.6 (iv)) | `layer_rebuild_keeps_child_target` ca (b) (con lệch 8 px) |
| PL-54 | `kiểm` dừng sau bước 1, không bỏ `R` (3.8; `pre_ok` của fix3) | `layer_budget_fits_only_after_dropping_retained` (`layers == 0`) |
| PL-55 | Hạn đánh thức bỏ vế `last + T_MIN` (3.12) | `retry_schedule_wake_only_after_p3`, `retry_headless_wake_after_p3` (không khung 60.500) |
| PL-56 | `K` của lớp làm tròn biên clip ra ngoài (`floor`/`ceil` từng cạnh) thay quy tắc scissor `PixelRect::from_clip` (3.6) | `layer_fractional_coords` ca (d) (`g.y` = 10 thay 11, hàng 51 không vẽ) |
| PL-57 | Bộ đếm danh tính cộng `wrapping_add` thay `saturating_add` (3.12) | `retry_identity_overflow_saturates` ca (b) (`{286.331.152}` thay `{u32::MAX}`) |
| PL-58 | Quad ghép theo `V` thay target cuối `T_L` (3.7) | `layer_text_estimate_outside_clip_not_culled` (quad rỗng, glyph mất), `layer_rebuild_once_on_overflow` (8 cột phải không ghép) |

Thêm các đột biến bắt buộc của X2, X18 (9) (ghi trong mô tả PR theo ADR); kit chỉ cần ≥ 15 trong bảng trên KILLED.

### 6.6 Adapter

llvmpipe home1 (CI linux dùng lavapipe/llvmpipe). CI windows chạy `cargo test --workspace --locked` trong ma trận `check`; adapter thật của nó (WARP hay khác) và việc bắt buộc có GPU (`MACON_REQUIRE_GPU` chỉ đặt ở job `gpu-linux`, `.github/workflows/ci.yml`) CHƯA được xác nhận: b0 ghi adapter in ra ở log CI windows trước khi viết giả định `max_texture_dimension_2d`/`ε_q` cho Windows (Codex layerplan-r6). RTX: ms và ĐO-OOM, qua `gpu-run`, nợ #116. Lỗi
scissor llvmpipe cũ: quy tắc của WP-MSAA 3.9.

### 6.7 Điều kiện nghiệm thu (ADR 0019 8.2 cộng kế hoạch FX)

(1) cơ chế `B_eff` có trong mã, target lớp đi qua nó; (2) X18 xanh với target lớp; (3) ĐO-OOM có số (WP-BLUR chốt `α`);
(4) X2 (trừ ca `with_effects`, Q-L3), X5 (cách đọc đã duyệt ở Q-L11: G-L1, G-L2, G-L3; 6.1), X7, X14 (phần lớp), X15, X21 (a) xanh; (5) A/B 82/82; (6) kit ≥ 15 KILLED; (7) số RTX hoặc nhãn "ngân sách
chưa nghiệm thu"; (8) SDK.md, RELEASE_NOTES.md, CODEMAP; (9) N-4 đạt: `transient_peak_bytes` của S20 bằng mô hình
(tiêu chí Q-L1 đã duyệt 2026-12-20; chênh 20 lần so tiêu chí cũ ghi nhận, #174).

## 7. Ngân sách hiệu năng

### 7.1 Ngân sách đề xuất (mọi số đo: chưa đo)

| # | Hạng mục | Đề xuất | Đo ở đâu |
|---|---|---|---|
| N-1 | Khung **không** lớp: CPU `encode_ns` và `render` | Không chậm hơn `main` quá +2 % trung vị các vòng sạch (ABBA, 7.3) | home1: ở `2dc7ebb` `encode` **KHÔNG ĐẠT** (nhật ký layerb4-n1fix); ở `28813fb2` mọi lượt đủ đều trong trần, nhưng **CHƯA ĐỦ LƯỢT** theo đăng ký (nhật ký layer-n1); cây gộp `main` mới (`b9705187`): chưa đo (nhật ký layer-b4r). **Cây cuối `1add3d1d` so `cbff781d`: ĐẠT 8/8** (nhật ký eng-layer-numbers) |
| N-2 | CPU của lớp có target: `encode_ns + upload_ns` | N-2a ≤ 10 µs mỗi lớp ở 20 lớp; N-2b mỗi lớp ở 40 lớp ≤ 1,25 lần ở 20 lớp; phải đạt cả hai (đăng ký 2026-12-24, nhật ký layer-b4r). Trần cũ `encode_ns` S20 ≤ +20 % so S20-phẳng: **KHÔNG ĐẠT** (+125 %) | home1, theo đăng ký mới, cây cuối `1add3d1d`: **ĐẠT** cả hai, 8,501 µs và 0,825 (nhật ký eng-layer-numbers) |
| N-3 | GPU 20 lớp 400 × 300 dp ở 1,5x, 1080p | ≤ 0,3 ms (ADR 0019 mục 6) | RTX, chưa đo: cần RTX (#116) |
| N-4 | Bộ nhớ đỉnh tạm của S20 (bố trí 7.2) | **Tiêu chí (Q-L1, chủ dự án duyệt (A) cho V1, 2026-12-20):** đỉnh = Σ target sống cùng lúc theo thứ tự hậu tố = mô hình CPU, tất định. Đích 4 B/pixel: 20 lớp đều có target (không lớp nào culled hay làm phẳng), mỗi target 600 × 450 × 4 = 1.080.000 B, 20 target anh em sống tới pass gốc (C-L1), nội dung không path nên không attachment: 21.600.000 B ≈ 20,6 MiB (tính, A.2). **Chênh lệch ghi nhận:** tiêu chí cũ "Σ biên lớp lồng sâu nhất" cho S20 (không lồng, chuỗi sâu nhất một lớp) trần 1.080.000 B; V1 dùng 21.600.000 B, **gấp 20 lần**. Không coi là đạt tiêu chí cũ; tối ưu tái sử dụng target (tách pass, C-L1 (B)) sau V1: issue #174. S20-phẳng: 0 B | bộ đếm, CI |
| N-5 | Lượt biên | Báo số (µs mỗi lớp, µs mỗi lá); không trần tới khi có số | b3, b4 |
| ĐO-OOM | Hạ `B_eff` sau OOM thật, `α` ∈ {0,5; 0,75; 0,9} | Bảng số theo 8.1 | RTX, chưa đo: cần RTX |

Số trên adapter phần mềm không phải số ms của GPU thật; N-3 không nghiệm thu trên home1.

### 7.2 Cảnh đo

S20: đích 1920 × 1080 px, scale 1,5 (1280 × 720 dp). 20 lớp 400 × 300 dp (600 × 450 px) xếp lưới 5 × 4; gốc lớp `(i, j)`
tại `(220·i, 140·j)` dp = `(330·i, 210·j)` px, `i ∈ 0..5`, `j ∈ 0..4`. Lớp cuối [880, 420]–[1280, 720] dp chạm đúng mép
đích. Chồng ngang 270 px (45 %), dọc 240 px (53,3 %), phủ 100 % đích; mọi toạ độ nguyên pixel ở 1,5x (tính, A.2). Mọi
lớp nằm trọn trong đích nên `V` = ô của lớp. Mỗi lớp `o = 0,9`, chứa 30 rect và 1 dòng chữ: rect đầu là nền đục phủ đúng
ô lớp, 29 rect nhỏ nằm trong ô, chữ "Lớp NN" cỡ 16 dp đặt tại (+24, +24) dp so gốc lớp (hộp layout cộng lề 1 em, 3.6, nằm
trong ô). Vì vậy `E` = ô lớp = 600 × 450 px (tính; lề chữ kiểm bằng `content_bounds` ở b3). Toạ độ và biên của 20 lớp: A.2.
Bố trí cũ (chồng 10 %, bước 540 × 405 px) cần 2.760 × 1.665 px: tràn đích, 8 lớp rỗng sau clip, Σ byte sau clip
9.828.000 B (tính, A.2), không phải 21.600.000 B; bỏ.
S20 có 20 lớp **anh em**, không lồng: chuỗi lồng sâu nhất có một lớp, nên theo tiêu chí cũ của C-L1 đỉnh là
1.080.000 B; thiết kế (A) cho 21.600.000 B, gấp 20 lần (Q-L1: chủ dự án duyệt (A) cho V1, chênh lệch ghi nhận, tối ưu
sau V1 ở #174; N-4).
S20-phẳng: cùng nội dung, `o = 1` (làm phẳng). S20-thẳng (b0): cùng nội dung đặt thẳng, không `Layer`. S0: cảnh
`viewports` của `frame_report` với M = 0 (khung không lớp, N-1).

### 7.3 Quy tắc đo (đăng ký trước khi đo, dùng lại WP-MSAA 7.3)

- ABBA 24 vòng, `NOISE = 0,03`, `LOAD = 1,0`, cột `tải_ngoài`; ngân sách so trên trung vị các vòng sạch.
- "Đủ phân giải": ≥ 8 vòng sạch và IQR A/A' trong ±2 %; hai lượt.
- Ba kết luận: KHÔNG ĐẠT / ĐẠT / CHƯA ĐỦ DỮ LIỆU; kết luận chung là mức xấu nhất. Bằng chứng tất định (A/B 82/82) không
  thay số đo.
- **Bộ đo thiết kế từ đầu** (bài học b9 của WP-PATH: ba vòng review cùng một lớp lỗi): `parse.py` có bảng khoá `KEYS`
  (mỗi trường: kiểu, miền, bắt buộc), bảng ràng buộc chéo `CROSS_RULES` (mỗi ô một đột biến trong `test_parse.py`),
  `test_property.py` với bộ sinh log hợp lệ biết trước đáp án, mô hình tham chiếu độc lập, đột biến tự động, quét có hệ
  thống mọi trường; ba định luật: (a) log hỏng bị từ chối, (b) đột biến không cho kết luận tốt hơn gốc, (c) trường vô
  nghĩa không đổi kết luận (danh sách `MEANINGLESS`, `LEGIT_BETTER`). Số học hữu tỉ chính xác. `prepare.sh` an toàn
  symlink, không `rm -rf`. Dòng máy đọc `RUN_ELIGIBLE`, `OTHERS_START`, `OTHERS_END`.
- Đổi quy tắc sau khi thấy số ⇒ lượt đo đó vô hiệu, đăng ký lại, đo lại.

## 8. Rủi ro, câu hỏi, chưa kiểm

### 8.1 Rủi ro

| # | Rủi ro | Giảm |
|---|---|---|
| R-1 | Biên chữ bảo thủ sai với phông lạ ⇒ dựng lại nhiều, hoặc lớp bị cull oan | Không cull theo ước lượng chữ (D-L, `layer_text_estimate_outside_clip_not_culled`); dựng lại tối đa một lần, đếm `layer_rebuilds` (3.6); 6.4 GPU có ca chữ (≥ 25 % ca, oracle vi sai) và báo `layer_rebuilds` theo ca; `layer_text_matches_direct` |
| R-2 | `alpha_scale` qua mọi loại lá làm đổi byte khung không lớp | Nhân với 1,0 chính xác; A/B 82/82 ở b4, b7 |
| R-3 | QĐ-15 tối thiểu chạm `platform`/`headless`, vượt ranh giới `runtime/` | Kiểu trung tính trong kết quả khung; `check_boundaries.py` mỗi bước; Q-L2 |
| R-4 | Không tạo được OOM thật ⇒ không nghiệm thu | PM quyết theo 8.1 ("không coi là đạt") |
| R-5 | Đỉnh bộ nhớ Σ mọi lớp (C-L1) chạm hạn mức `GpuLayer` của pool khi giữ mục rảnh | Mục rảnh thả theo luật có sẵn; báo `pinned_over_quota_bytes` |
| R-6 | `PassGroup::Layer` vượt trần query timestamp | `gpu_passes_untimed` đếm; kiểm ở b3 |
| R-7 | Nhiều bước L (b3, b4, b9, b10, b11) khó review | Tách nhỏ hơn nếu reviewer yêu cầu; mỗi PR một ý |

### 8.2 Câu hỏi và quyết định (đã quyết hết, 2026-12-20)

Chủ dự án quyết Q-L1–Q-L4 và Q-L11 (bản ghi quyết định 2026-12-20 của PM). Q-L5–Q-L10 chủ dự án không nêu: PM quyết theo
cột khuyến nghị, ghi "PM quyết 2026-12-20". Cột "Câu hỏi" giữ chữ lúc hỏi; thân kế hoạch đã sửa theo cột "Quyết định".

| # | Câu hỏi | Khuyến nghị | Quyết định |
|---|---|---|---|
| Q-L1 | Tiêu chí bộ nhớ "Σ biên lớp lồng sâu nhất" không đạt được với một pass mỗi lớp (C-L1): với S20 chênh 20 lần (1.080.000 B so 21.600.000 B, N-4). Đổi thành "đỉnh = Σ target sống cùng lúc theo thứ tự hậu tố, bằng mô hình"? Phải chốt trước b3 (kiến trúc pass) | Đồng ý đổi cho V1; tách pass cha (B) là việc sau, có số đo | **Chủ dự án, 2026-12-20: duyệt (A) cho V1.** Tiêu chí bộ nhớ = đỉnh Σ target sống cùng lúc theo mô hình. Ghi rõ chênh 20 lần ở S20 so tiêu chí cũ (C-L1, N-4, 7.2). Tối ưu tái sử dụng target sau V1: #174. ADR 0019 mục 6 sửa ở PR tài liệu riêng |
| Q-L2 | QĐ-15 chưa có (C-L2). (a) WP-LAYER cài tối thiểu (3.12, một lịch cho cả khung); (b) WP riêng trước b10; (c) chỉ `drop_mark` như G-9, không phục hồi theo hạn | (a). (c) không đủ cho X18 (khung thử theo hạn) | **Chủ dự án, 2026-12-20: chọn (a).** QĐ-15 tối thiểu và điểm tiêm OOM ở b9 (3.12, C-L3, mục 5) |
| Q-L3 | Công khai `Effect`/`with_effects`/`effects()` ở WP-LAYER? (C-L6) | Hoãn sang WP-BLUR (mục 9 của ADR: không công khai thứ chưa vẽ được) | **Chủ dự án, 2026-12-20: hoãn sang WP-BLUR** (3.1, 3.2, 3.3, mục 9) |
| Q-L4 | `DisplayList::layer_depth()` công khai? | `pub(crate)`; công khai sau nếu macon-ui cần | **Chủ dự án, 2026-12-20: giữ `pub(crate)`** (3.1, 3.3, C-L16) |
| Q-L5 | `effects_deficient`, `effects_retried` (ADR 0015) ở WP-LAYER? `effect_passes` ở WP-LAYER hay WP-BLUR? Bộ đếm "target dùng lại" công khai? | Thêm hai trường đầu nếu Q-L2 (a); `effect_passes` ở WP-BLUR; "dùng lại" chỉ `pub(crate)` | **PM quyết 2026-12-20 theo khuyến nghị:** Q-L2 là (a) nên hai trường đầu thêm và công khai ở b9; `effect_passes` ở WP-BLUR; "dùng lại" `pub(crate)` (3.1, 3.12) |
| Q-L6 | Phân hoạch đếm 3.13 (lớp lùi chỉ đếm `effects_skipped`); lớp có hình không nội dung ở V1 đếm `layers_culled` (C-L14) | Đồng ý cả hai | **PM quyết 2026-12-20 theo khuyến nghị:** đồng ý cả hai |
| Q-L7 | Viewport trong lớp được vẽ; viewport trong viewport vẫn bỏ kể cả khi có lớp xen giữa (C-L7) | Đồng ý | **PM quyết 2026-12-20 theo khuyến nghị:** đồng ý |
| Q-L8 | Ngân sách N-2 (+20 % CPU) chưa có cơ sở | Chốt sau b4, trước b13 | **PM quyết 2026-12-20 theo khuyến nghị:** chốt sau b4, trước b13 (N-2) |
| Q-L9 | Merge từ b4 với nhãn "chưa nghiệm thu" trước khi có ĐO-OOM? | Có: mã có ích ngay; nghiệm thu khi đủ 6.7 | **PM quyết 2026-12-20 theo khuyến nghị:** có; nhãn "chưa nghiệm thu" tới khi đủ 6.7 |
| Q-L10 | Ước lượng 2,5 V (C-L17) | PM xem lại sau b0 | **PM quyết 2026-12-20 theo khuyến nghị:** xem lại sau b0 |
| Q-L11 | Đề xuất đổi tiêu chí (không phải kết luận bất khả thi; review r5). X5 "khớp tham chiếu CPU ≤ 3/255": đề xuất đọc là so với lý tưởng `f64` chỉ trên pixel golden bề rộng 0 (tham chiếu = lý tưởng = khoảng, G-L3); nơi khác cổng là khoảng 8 bit `[lo − 1, hi + 1]` (G-L2), độ lệch so với lý tưởng chỉ báo (ĐO-L3, 6.1). Bằng chứng theo ngưỡng (C-L10): ±1 với một tham chiếu bị bác; ±3 với tham chiếu = lý tưởng bị bác bởi ca `k = 50` (lệch 4, suy ra từ mô hình, chưa đo GPU); ±3 với tham chiếu = điểm giữa khoảng 8 bit chưa bị bác và chưa có cận | Đồng ý đổi: G-L2 bám đúng hành vi lượng tử hoá của target 8 bit và chặt hơn ±3 ở pixel bề rộng nhỏ; nếu chủ dự án muốn giữ chữ "≤ 3/255" theo nghĩa đen thì phương án thay là tham chiếu = điểm giữa khoảng, cần thêm một cận (chưa có) | **Chủ dự án, 2026-12-20: duyệt oracle khoảng độc lập, giữ tiêu chí golden ≤ 3/255.** Cổng: G-L1, G-L2 (khoảng), G-L3 (golden `lo = hi`); ĐO-L3 chỉ là số đo; sai lệch với `f64` lý tưởng ghi nhận (phản ví dụ `k = 1`, `k = 20`, `k = 50`; 6.1). Không chọn phương án "tham chiếu = điểm giữa khoảng". ADR 0019 X5 cập nhật ở PR tài liệu riêng |

### 8.3 Chưa kiểm

- `ε_q` của alpha; mô hình A.1 dùng `ε_q = 0,4` của kênh màu.
- WebGPU có cấm viewport ra ngoài attachment không (C-L8): không dùng nên không chặn.
- Blit lấy mẫu đúng một texel khi quad và uv nguyên (3.7): kiểm ở b4.
- Resolve của attachment `*Srgb` trung bình trong tuyến tính hay trong mã sRGB (3.9): oracle b6 bao cả hai.
- Ảnh GPU đọc về là alpha thẳng (6.2) còn `[lo, hi]` của G-L2 là mã target premultiplied: ở pixel alpha < 255, b4 phải
  đổi một phía sang quy ước của phía kia trước khi so (chưa chọn cách; kế hoạch chưa nói). `layer_ref::straight` tính
  `f64`, `straight_channel` của `offscreen.rs` tính `f32`: có thể lệch 1 mã nếu giá trị sát điểm hoà; các giá trị golden
  b1 đã kiểm đều cách điểm hoà ≥ 0,22 mã (báo cáo b1, chưa có test ghim).
- `max_texture_dimension_2d` = 8.192 trên llvmpipe (WARP trên CI windows: chưa xác nhận, xem 6.x/b0) (miền `g` của 3.6, offscreen 8.192 px của `layer_fractional_coords`).
- Lề 1 em có đủ cho mực của chữ (3.6).
- Pool có bước bảo trì riêng không (3.8 bước 4).
- Cách dùng chung bản ghi paint giữa primitive (3.10).
- Trần query timestamp khi thêm `PassGroup::Layer`.
- Cỡ PNG của golden mới: đã đếm ở b1 (6.2, tổng 5.036 B).
- Callback của device cũ tới sau khi khôi phục (ADR 0019 8.2 cũng ghi chưa xác minh).
- Lần dựng lại (3.6 (iv)) phát lại lá riêng mà không cộng lại bộ đếm và không tải lại glyph: kiểm ở b4 (bộ đếm:
  `layer_replay_*` của layerb4-fix1; không tải lại glyph: `layer_replay_uploads_no_glyphs` của layerb4-fix7, byte glyph
  tải lên ở từng lần phát nội dung, đột biến M43). Từ layerb4-fix8, lần phát lại lùi cache glyph và bộ xếp atlas về bản
  chụp; glyph lần phát bị bỏ đã ghi texel mà được cấp lại đúng chỗ cũ thì không tải lại, cấp chỗ khác thì tải lại
  (`layer_replay_moved_glyphs_uploaded_again`, M44).
- Cận trên của độ lệch lý tưởng–khoảng (ĐO-L3): không có, và không cần (lý tưởng không là cổng, 6.1). Số trong A.5, A.10
  là kết quả tìm kiếm.
- Cách bản ghi damage xử lý khung `Err` (OOM) khi `R` bật (R-D D11, 3.14): đọc ở b8.
- `LayerOrdinal` (3.12) chỉ phụ thuộc cấu trúc list: suy ra từ định nghĩa (bỏ qua nội dung thì cộng `layer_count`), kiểm
  ở b9 (`retry_identity_*`).
- `drop_mark` hiện có đủ để vô hiệu bản ghi retained ở cả hai chiều target ↔ lùi (R-D; suy ra từ `damage.rs:757-770`).
- Oracle vi sai của chữ (6.4): **tiêu chí** pass/fail là G-L2 với tập đầu vào `T_d ± 1` mỗi kênh (3.6, 6.1, 6.4), không
  phải "target lớp bằng từng byte vùng `V` của `T_d`" (câu cũ ở đây, trái 3.6 và 6.4). **Phép đo** tách riêng, không là
  tiêu chí: b4 báo độ lệch lớn nhất và tỉ lệ pixel lệch giữa target lớp (đọc qua móc test) và vùng target cuối `T_L`
  (3.7) của `T_d`. Lệch
  > 1 mã ở pixel nào đó nghĩa là `± 1` chưa đủ: ghi số, xem lại tập đầu vào trước khi tiếp tục b4.
- `damage_px` của segment bằng 0 ở ca opacity `0 → 0` nội dung đổi (3.14): suy ra từ `damage.rs:15-20`, kiểm ở b8.
- Oracle chữ của lớp lùi `T_f` (6.4, layerplan-fix5): điều kiện "a là lũy thừa của 2" và "trong `T*` không có target
  khác" suy ra từ A.3 và 3.10, chưa chạy; số 8–24 mã của PL-18 ở `fallback_text_in_target_parent` là tính tay theo công
  thức ghép, chưa có mô hình trong phụ lục. Kiểm ở b7.
- R-D D8 (3.14, layerplan-fix5): `u_i`, `u_iii` và `scene_bytes` của bốn ca D8a–D8d đọc từ admit_log lúc chạy, không có
  số trước; đường khi `R` được cấp lại ở khung sau D8c (frame 5) và ảnh hưởng của `budget_key` lên khoá bản ghi retained
  chưa đọc hết mã. Kiểm ở b8.
- Bộ đếm có sẵn trong b0 (6.3): danh sách trường tất định lấy từ `profile.rs` hiện tại; trường mới thêm sau `adea5f5` phải
  xếp loại lại trước b4.
- `LayerOrdinal::OVERFLOW` (3.12): ca `m = 16` dựng list có hơn 4,5 tỉ lớp ảo qua `Arc` dùng chung; giả định "lớp
  `o = 0` cộng `layer_count` mà không duyệt nội dung" (L1) suy ra từ 3.4 và 3.12, chưa có mã. Kiểm ở b9.

### 8.4 Nợ kỹ thuật sau V1

Chỉ đạo 2026-12-20: không bỏ nợ kỹ thuật sau merge; mỗi khoản có issue. Bảng dưới là danh sách đóng các khoản V1 để lại;
khoản chưa có issue được nêu để PM tạo issue (bản này không tạo issue), không phải bỏ qua.

| Khoản | Nguồn trong kế hoạch | Issue |
|---|---|---|
| Tái sử dụng target sau V1 (tách pass cha, C-L1 (B)): S20 dùng 21.600.000 B, gấp 20 lần tiêu chí cũ 1.080.000 B | C-L1, N-4, Q-L1 | #174 |
| Số đo nghiệm thu của ADR 0019: OOM thật (ĐO-OOM), hệ số hạ `α`, backdrop | C-L12, 6.7 (3), ĐO-OOM | #114 |
| Số ms GPU trên RTX (N-3, 20 lớp ≤ 0,3 ms ở 1080p); đường đo RTX 5060 thật | C-L11, N-3, 6.6, 6.7 (7) | #116, #177 (đường đo, mở cho WP-PATH b9; WP-LAYER dùng lại) |
| `Effect`, `with_effects`, `effects()`, pass hiệu ứng, `effect_passes`, `effect_chain_bounds` tổng quát | C-L5, C-L6, Q-L3, Q-L5, mục 9 | Thuộc phạm vi WP-BLUR (`ENGINE-FX-PLAN`), không phải nợ của V1; chưa có issue riêng |
| QĐ-15 đầy đủ (lịch theo phần tử, `quality_used` theo khoá) thay một lịch cho cả tập | 3.12 | chưa có: PM tạo (hoặc ghi vào phạm vi WP-FXCACHE) |
| Pool target chuyển sang `ResourceLedger` (`EffectTransient`) | C-L4, 3.2 | chưa có: PM tạo |
| Đường P chỉ vẽ vùng hỏng; chạy lại P == F == D khi E-D3b merge | C-L18, 3.14, mục 9 | chưa có: PM tạo (hoặc ghi vào WP E-D3b) |
| Web: thứ tự kết quả đảo (X15 (d), X18 (6)), chạy trên trình duyệt | 3.2, 6.4 | chưa có: PM tạo (hoặc ghi vào E-W1b) |

## 9. WP-BLUR cần gì từ WP-LAYER; tương tác E-D3b/E-D4

- **API hoãn từ WP-LAYER (Q-L3, chủ dự án 2026-12-20):** `Effect` (4.4 của ADR 0019), `LayerPrimitive::with_effects`,
  `effects()`, công khai cùng lúc engine vẽ được `Blur` và phương án lùi của từng hàng QĐ-8 có test; trường `effects`
  riêng tư đã dự trữ (3.3). Các ca lỗi của `with_effects` trong X2 (năm bộ lọc nội dung, hai `Backdrop`, hai
  `Refraction`, `Refraction` không `Backdrop`, `Backdrop` trên lớp không hình) chạy cùng API ở WP-BLUR.
- **WP-BLUR cần:** cây target hậu tố và `TargetKind::Layer` (ping-pong thêm loại `EffectTransient` của chính nó); `B_eff`
  (target ping-pong đi qua cùng `B_eff`, X18 thêm ca `Blur`, chốt `α`); `Lifetimes::span` để dùng lại target giữa bước
  blur; lượt biên và gốc toạ độ (lề hiệu ứng cộng vào `E` qua `effect_chain_bounds` tổng quát); chỗ dự trữ `effects` trong
  `LayerPrimitive`; phương án lùi `alpha_scale`; pass `Composite` riêng (V1 ghép trong pass cha, WP-BLUR cần pass
  `Downsample`, `Blur`, `Composite`, C-8 của `gpu/plan.rs`); bộ đếm `effect_passes`.
- **E-D3b:** đường P thật sẽ vẽ vùng hỏng: lớp là khối nguyên nên vùng hỏng chứa cả `V` cũ ∪ mới; target lớp vẽ lại cả
  lớp. Scissor của pass P giao `V`. Test P == F == D của b8 phải chạy lại khi E-D3b merge.
- **E-D4:** ngưỡng gộp damage và trần vùng tính cả lá của lớp; `present_with_damage` không đổi vì lớp.
- **WP-PATH:** path trong lớp bật 4 mẫu cho pass lớp (3.9); hộp bao lưới là biên nội dung.

## 10. Lịch sử và kết quả

- 2026-12-20: bản đầu (bước 0). Chưa chạy cargo; số đo ghi "chưa đo".
- 2026-12-20: layerplan-fix1, sửa theo review Codex layerplan-r1 (12 mục, bảng cuối tệp). Chưa chạy cargo.
- 2026-12-20: layerplan-fix2, sửa theo review Codex layerplan-r2 (12 mục, bảng cuối tệp). Chưa chạy cargo.
- 2026-12-20: layerplan-fix3, thiết kế lại phần máy trạng thái (bảng D-L 3.4, R-L 3.12, R-D 3.14; mô hình A.7, A.8) và
  sửa theo review Codex layerplan-r3 (bảng cuối tệp). Chưa chạy cargo.
- 2026-12-20: layerplan-fix4, sửa theo review Codex layerplan-r4 (1 chặn, 10 "nên sửa", 2 "nhỏ"): bỏ cổng G-L3a, lý
  tưởng thành số đo (6.1, A.10); bảng cuối tệp. Chưa chạy cargo cho thay đổi chỉ tài liệu.
- 2026-12-20: layerplan-fix5, sửa theo review Codex layerplan-r5 (12 "nên sửa", 4 "nhỏ", không chặn): `T_L` (3.7),
  `LayerOrdinal::OVERFLOW` (3.12), G-L3 34 loại pixel (A.10 (3)), ca `k = 50` và `EPS_Q_HIST` (6.1, A.10 (1b) (1c)),
  oracle chữ lớp lùi `T_f` (6.4), assert trong A.8, D1/D8 của R-D (3.14); bảng cuối tệp. Chưa chạy cargo cho thay đổi
  chỉ tài liệu.
- 2026-12-20: layerplan-decisions, ghi quyết định Q-L1–Q-L11 (chủ dự án: Q-L1–Q-L4, Q-L11; PM: Q-L5–Q-L10) vào 8.2 và
  thân kế hoạch; thêm 5.1 (điều kiện bắt đầu implementation), 5.2 (giao việc), 8.4 (nợ kỹ thuật sau V1); bảng cuối tệp.
  Chỉ tài liệu.
- 2026-12-20: b2 (nhánh `feat/wp-layer-b2`), ghi chú thực thi bên dưới.
- 2026-12-20: b1 (nhánh `feat/wp-layer-b1`), ghi chú thực thi bên dưới.

**Ghi chú thực thi b2 (quyết định PM 2026-12-20, thực thi, không đổi phạm vi).** `Primitive` là enum công khai nên biến thể
`Primitive::Layer(LayerPrimitive)` làm lộ kiểu; kế hoạch ghi `pub(crate)` cho kiểu lớp mà không nói điểm này. Cách làm:
`LayerPrimitive`, `LayerShape`, `CacheHint` khai báo `pub` trong module `pub(crate)` `display_list::layer` và KHÔNG xuất lại
(tránh `private_interfaces`/E0446 khi `-D warnings`); `Primitive::Layer` gắn `#[doc(hidden)]`; mọi hàm dựng/đọc và
`MAX_LAYER_DEPTH` là `pub(crate)`; `LayerPrimitive` không có `Default`/`From`: ngoài crate không gọi được tên kiểu và không
dựng được lớp. Xuất lại và tài liệu công khai một đợt ở cuối b8 (3.1). Ghi cả trong `//!` của `display_list/layer.rs`.
Nhánh `Layer` ở mã vẽ trước b4 (tối thiểu cho `match` đầy đủ, không hành vi mới): `gpu/draw.rs` `add_list` bỏ qua cả lớp,
ghi lá damage rỗng (như chữ không có `TextSystem`; cần cho `debug_assert` phần rời của gốc ở `damage.rs`), đếm ở bộ đếm
chỉ test `Gpu::layers_not_drawn` (b4 thay bằng bộ đếm 3.13); mô hình damage CPU `gpu/damage_tests.rs` cùng cách. `gpu/plan.rs`,
`frame_plan` không `match` trên `Primitive`: không đổi. Đột biến X2: 6 biến thể `DepthMutation` (vế "bỏ qua `Segment` hoặc
đặt lại ở `Viewport`" tách hai). Phần "vẽ" của X2 (ca stack vẽ, `nested_too_deep` khi vẽ qua lớp) chờ bộ vẽ có lớp (b4, b6).
`size_of` sau (2.3, b2; đo trên home1, x86-64 Linux, bản debug, test `primitive_size_after_layer_report`): `Primitive` 112 B;
`RectPrimitive` 88, `TextPrimitive` 112, `ViewportPrimitive` 40, `ClipGroup` 32, `SegmentPrimitive` 24, `PathPrimitive` 56,
`LayerPrimitive` 88 (gồm trường dự trữ `effects` 16 B). `Primitive` bằng biến thể lớn nhất (`Text`), `Layer` nhỏ hơn, nên
(suy ra) thêm `Layer` không làm tăng cỡ; số trước của b0 chưa đo, PM xác nhận bằng cùng test trên `main` nếu cần.

**Ghi chú thực thi b1.** (1) Giả thiết sai của 6.1 đã sửa: bản trước cho rằng đầu mút của mọi tập đầu vào là đủ; quét
dày bác điều đó với đoạn `M ± ε_M` khi lớp có mặt nạ ghép vào target của lớp khác (phản ví dụ G 175 so với 176, 6.1).
`graphics/layer_ref.rs` xét `M` liên tục, lấy bao theo từng kênh; mọi số của kế hoạch và golden không đổi. Đột biến tạm
"chỉ lấy đầu mút `M`" bị `interval_endpoints_match_dense_sweep` bắt. (2) `EPS_Q` tạm bằng `EPS_Q_HIST = 0,4`, **chờ
b0**; khi b0 có số: đặt `EPS_Q`, chạy lại thủ tục cuối 6.1. (3) Golden: năm PNG `tests/golden/cpu/layer_*.png`, tổng
5.036 B (thư mục 89.036 B, dưới trần 102.400 B), PM đã duyệt ảnh; PNG lưu alpha thẳng (6.2), b4 so theo quy ước đó.

- 2026-12-20: b3 (nhánh `feat/wp-layer-b3`), ghi chú thực thi bên dưới.
- 2026-12-24: phần thuần của b10 (nhánh `feat/layer-pure-steps`, làm trước PR #379), ghi chú thực thi ở cuối mục này.
- 2026-12-24: lịch thuần của b9 (nhánh `feat/layer-pure-steps-2`, làm trước PR #379), ghi chú thực thi ở cuối mục này.

**Ghi chú thực thi b3 (thực thi, không đổi phạm vi; mọi mục mới `pub(crate)`, không vẽ lớp).**
Cây: `frame_plan` dựng dãy nút hậu tố `TreeNode` (`gpu/plan.rs`; loại `Viewport | Layer`, số con trực tiếp) và gọi
`FramePlan::tree`; cha của mỗi nút suy từ số con bằng ngăn xếp (`tree_parents`), `encode_plan` ghép blit theo cha. Nút bị
bỏ thì cả cây con bị bỏ (con chưa có ai đọc); dựng thất bại ở chế độ không nghiêm cắt pass và transient của cả cây con.
Ở b3 mọi nút vẫn là viewport con của gốc nên kế hoạch không đổi; `ChildLayer` mang `kind` và `children` cho b4.
`PassGroup::Layer` (R-6, đã kiểm mã): trần timestamp `MAX_TIMED_PASSES` = 16 tính cho cả lần thử, không theo nhóm, nên
nhóm thứ ba không đổi số query; `gpu_passes_untimed` vẫn đếm phần vượt.
Lượt biên (`gpu/layer_bounds.rs`, quy tắc từng lá ở `//!`): rect lấy hộp phủ `[floor(x), ceil(x + w))`, không nới vòng
khử răng cưa, để khớp số của kế hoạch (`V` = [10, 6]–[30, 26], ô S20 600 × 450). Hệ quả cho b4: mực sau dựng (`I`) phải
tính cùng quy tắc, nếu không mọi lớp có rect lệch lưới sẽ vượt `E_p` và dựng lại. Viewport góp hộp ghép; chữ góp hộp bố
cục ± 1 em vào `E_t` (lề này chỉ kiểm với phông BeVietnamPro của repo). Path dùng `PathRequest::conservative_box`, tách từ
cull. `decide` (`gpu/layer_decide.rs`): bảng `ROWS` là nguồn duy nhất; giao thức gọi lại với `pre_ok`/`fin_ok` = false ghi
ở `//!`.
Phát hiện khi chạy `content_bounds_contains_ink` (đã kiểm với mã lyon_tessellation 1.0.23, `stroke.rs`): lyon chỉ coi
nối Miter là vượt giới hạn khi `|normal| > 2 × miter_limit` (`miter_limit_is_exceeded`), nên mũi Miter chưa cắt cách điểm
nối tới `miter_limit × w`, không phải `miter_limit × w/2` như lề cull của WP-PATH (209, 1709). Ca hỏng: nối ≈ 23°, `w` = 4
px, mũi ≈ 9,9 px > lề 1 + 2 × 4 = 9 px. Lề cull cũ có thể cull nhầm path mà chỉ mũi Miter chạm scissor (mất pixel thấy được).
Sửa ở `conservative_box`: tầm với `w × max(miter_limit, √2/2)`; test `sharp_miter_tip_stays_inside_the_conservative_box`;
đối chứng của `stroke_width_in_pixels_is_checked_like_tessellation_before_culling` dời scissor ra [20, 100]². Comment ở
`graphics/path_ref.rs:2537` (trước ghi "tới `miter_limit × w/2`") đã sửa thành `miter_limit × w` kể từ điểm nối (test oracle dùng `w × miter_limit`).
Số đo (home1, x86-64 Linux, bản **debug**, test `content_bounds_cost_report`, S20 20 lớp × 31 lá, 50 vòng sau khởi động):
p50 của cả lượt 334,1 µs và 496,3 µs ở hai lần chạy (16,7–24,8 µs mỗi lớp, 0,54–0,80 µs mỗi lá); dao động giữa lần chạy
lớn, bản release chưa đo. Mỗi `E` = 600 × 450 px, đỉnh 20 target anh em = 21.600.000 B, 21 pass (khớp N-4, A.2).
`plan_tree_matches_model` (10.000 cây): 19.481 lớp, trong đó 3.816 có target, 2.013 phẳng, 12.167 cull, 1.485 fallback,
314 dựng lại; 6.014 viewport; tối đa 11 target, đỉnh lớn nhất 222.392 B. `layer_decision_table_exhaustive`: 9.216 tổ hợp,
2.448 hợp lệ, phân bố từng dòng như A.7, cộng 100.000 ca hình học ngẫu nhiên.

- 2026-12-20: b4 (nhánh `feat/wp-layer-b4`), ghi chú thực thi bên dưới.

**Ghi chú thực thi b4 (vẽ lớp một tầng; mọi mục mới `pub(crate)`, `Primitive::Layer` vẫn ẩn tới b8).**
Mã: `gpu/draw/layer.rs` (module con của `gpu/draw.rs`, mới): `Gpu::add_layer` (lượt biên, móc test, `decide` giai đoạn
A), `layer_target` (kiểm trước (i), dựng, giai đoạn B, dựng lại một lần (iv), giai đoạn C), `layer_content` (build mới
gốc `g` = góc trên-trái của `W`, cỡ `W`, `pending_instance` giữ byte của cha như nhánh viewport), `layer_finish` (kiểm
cuối (iii)/(iv), `acquire(TargetKind::Layer)`, nút `NodeKind::Layer`, instance ghép), `layer_fallback` và
`layer_into_parent` (làm phẳng `factor = 1`, lùi `factor = o`), `layer_room` (bước T, bước 0 vô hạn, phép nhận chỗ).
Nhánh tạm của b2 ở `add_list` thay bằng `add_layer`; `DisplayList::push_layer` (nội bộ) thêm ở `display_list/layer.rs`.
Toạ độ (3.6): mọi quyết định, clip, mực, damage ở toạ độ khung; `LayerBuild` mang `origin`, `alpha`, `tracks_ink`,
`ink`, `in_layer`, `layer_target`. Trừ gốc lúc ghi instance: rect và viền (`place_rect`, cả nhân alpha thẳng ở chỉ số
7 và 11), bóng (bốn cặp toạ độ của instance, màu premultiplied nhân alpha), path (`write_mesh` nhận `offset − g`, quad trả
về vẫn ở toạ độ khung; bản ghi màu premultiplied nhân alpha), gradient (`paint::Place`: header dời `−g/scale` dp tính
`f64`, màu stop nhân alpha vào bản sao, khoá dedupe `PaintKey` thêm alpha), glyph (`text_render::GlyphPlace`: quad trừ
`g`, alpha thẳng nhân hệ số; mực tính từ quad toạ độ khung trước khi dời). Scissor trong build lớp (`LayerBuild::local`)
dời `−g` rồi kẹp vào target (`PixelRect::from_box`). `g = 0` và hệ số 1 không chạm số nào (I-L1).
Bộ đếm (3.13): `LayerCounters` thay `layers_not_drawn` của b2 (`Gpu::layer_counts`, đặt lại đầu mỗi lần vẽ):
`layers`, `flattened`, `culled`, `fallbacks`, `rebuilds`, `overflow_after_rebuild`, `nested_skipped`, `denials[lần
kiểm][nguyên nhân]`, `reused`; `budget_fallbacks` cộng dồn. `FrameStats`/`FrameWork` có `layers`, `layers_flattened`,
`layers_culled` (`pub(crate)` tới b8). Test b2 `offscreen_layer_b2_is_skipped_and_counted` bị xoá: hành vi nó khẳng định
(lớp bị bỏ) không còn; bộ đếm thật được X7 kiểm. Móc test (`gpu::layer_hooks`): `DENY_LAYER_TARGETS` (`set_deny`: lần
kiểm, nguyên nhân, bộ chọn theo con trỏ nội dung), `BOUNDS_SHRINK_PX` (`set_shrink`: cạnh phải hoặc trái-trên),
`TEXT_BOUNDS_SHIFT_PX` (`set_text_shift`, áp trong lượt biên **trước** khi cắt clip: áp sau thì ca +40 px của
`layer_text_estimate_inside_clip_ink_outside_culled` cho `V = ∅`), bản ghi lớp (`records`: dòng D-L, `V`, mọi `W`,
`T_L`, quad, `Out(L)`, lần kiểm thiếu).

Lệch kế hoạch và quyết định thực thi (có lý do):
1. **Lớp trong nội dung viewport cũng bị bỏ và đếm** (`nested_skipped`), không chỉ viewport/lớp trong nội dung lớp:
   build của viewport có gốc riêng và ngân sách của pass viewport; vẽ lớp ở đó là "lớp trong viewport" của b6 (3.1).
   `layer_b4_skips_nested_content` có ca này. Lớp lồng bị bỏ ghi một lá damage rỗng (như lá không vẽ).
2. **Lớp có hình mà cần target**: ở b4 nội dung bị cắt cứng theo hộp hình `S` (scissor `K ∩ S`), ghép blit không mặt
   nạ; mặt nạ SDF ở b5. Lớp có hình không công khai và không test nào ngoài ca L2 dùng hình.
3. **Phép kiểm ngân sách** (3.8) dùng `Item::Viewport` của phép nhận chỗ và thang thả của viewport (tách thành
   `Gpu::target_room`, cùng mã với nhánh viewport cũ); `Item::Layer` và thả target lớp rảnh riêng ở b7. Bước 0 (`B_eff`)
   vô hạn tới b10: biến thể `Denial::EffectBudget` chưa nơi nào dựng (`allow(dead_code)` có chú thích).
4. **`budget_fallbacks` góp `Gpu::drop_mark` ngay ở b4** (cơ chế R-D 3.14: khung có lớp lùi vì ngân sách coi như có lệnh
   bị bỏ, khung sau vẽ lại toàn bộ; lùi vì `TooLarge` thì không). Test R-D ở b8 như kế hoạch.
5. **Phát lại** (dựng lại, lùi sau dựng) hạch toán theo nội dung CUỐI CÙNG (layerb4-fix1; thiết kế lại ở layerb4-fix2
   thành cơ chế chụp/khôi phục tổng quát, `gpu/context/replay.rs`): trước lần dựng đầu bộ vẽ chụp TOÀN BỘ trạng thái
   hạch toán của khung; mỗi trường thuộc một trong ba loại, bảng phân loại ở đầu `gpu/context/replay.rs`.
   **Khôi phục** (mặc định): TRƯỚC mỗi lần phát lại về bản chụp, rồi lần phát lại tự đếm phần của nó (chẩn đoán, chữ,
   `primitives`, `shadows`, `nested_skipped`, số stop của khung, các bộ đếm lùi/bỏ góp `drop_mark`, bộ đếm path
   `culled`/`deferred`/`vertices`/`indices`, dấu tập khoá path, `glyphs_missing`/`glyphs_fallback` của `TextSystem`): phần
   của lần dựng bị bỏ không rò vào, phần của lần phát lại (kể cả lá nó bỏ hay lùi) không mất. **Không cộng** (3.6 (iv)):
   lượt tra cache (`layout_cache_hits` của `TextSystem`, `hits`/`misses`/`screens` của path) giữ giá trị của lần dựng
   đầu; lần phát lại tra lại cache mà không đếm. **Giữ**: trạng thái và công thật (cache path và bố cục, atlas glyph,
   công tessellation đã tiêu, `shapes`, pin và target, sự kiện của lần thử, quyết định của chính lớp). Mỗi hàm chụp
   destructure đầy đủ struct của nó: thêm trường mà không xếp loại là lỗi biên dịch. Cull sau dựng (L6) hoàn trả số
   stop của khung (nội dung bị bỏ không được tải, như cull ở giai đoạn A), giữ chẩn đoán của lần dựng (kết quả cuối của
   lớp).
6. **Lượt ghép dùng `BatchKind::Viewport`** (cùng pipeline blit, một lượt mỗi texture, thứ tự theo cây hậu tố); tint
   `(1, 1, 1, o · a)` với `a` là hệ số của build cha (ở b4 luôn 1 vì lớp chỉ ở lớp chính).
7. **`layer_texel_edges_exact`** không đọc texture target lớp (không có móc đọc texture; thêm móc đó cần đường đọc về
   riêng cho target pool). Thay bằng ảnh cuối: mọi pixel trong `V` bằng nhau từng byte và nằm trong khoảng bề rộng 0, mọi
   pixel ngoài `V` (gồm hàng và cột ngay ngoài) là nền từng byte; bản ghi lớp cho `V`, `W` (gốc `g`) và quad. PL-6 vẫn bị
   bắt (cột 29 trong suốt ⇒ khác pixel giữa; xem bảng đột biến).
8. **`layer_cull_outside_clip`**: không hình thì `K` luôn nằm trong `D` (nhóm clip rỗng bị bỏ trước khi tới lớp), nên ca
   "nội dung ngoài clip" là dòng L3; thêm ca có hình ngoài clip cho dòng L2 của D-L.
9. **`layer_rebuild_once_on_overflow`** chạy hai ca: thu cạnh phải (`g' = g`) và thu cạnh trái-trên (`g` = (16, 12), `g'`
   = (8, 4)): bản một tầng của ca (b) trong `layer_rebuild_keeps_child_target` (b6), để lần dựng hai ghi lại instance
   với gốc mới có test ngay ở b4.
10. **Test thêm** `layer_leaves_in_target_match_direct`: không test nào trong danh sách b4 so ảnh của bóng, viền hay path
    trong target lớp (gốc khác 0); test này dùng oracle `T_d ± 1` của 6.4 cho mọi pixel của `T_L`. Nó bắt M15, M16.
11. **A/B I-L1, vế bộ đếm (tới fix8: CÒN MỞ, kiểm ở b0; từ layerb4-fix9: nghiệm thu bằng phương pháp A/B được chủ dự án
    chấp nhận ở I-L1, đoạn cuối mục này).** Bước b0 chưa chạy (mục 10 không có
    b0), nên chưa có baseline `<ca>.stats` của 6.3 và bản vá thăm dò chưa được commit như 6.3 dự kiến; tiêu chí không
    nới. Thăm dò thay thế ở layerb4-fix1 (bản vá KHÔNG commit, như bl2): cả hai cây ghi thêm `<ca>.stats` cho 82 ca, mỗi
    dòng `tên=giá trị` theo danh sách cố định = mọi trường công khai của `FrameStats` trừ 8 trường thời gian của 6.3, cộng
    dòng `diagnostics=` (`ResourceStats::diagnostics` sau ca) ở 58 ca của `rt1_ab_images` (24 khung của
    `rt1_ab_short_pool_quota` không có bộ vẽ trong sink nên không có dòng này). Kết quả: **82/82 `.stats` bằng nhau**
    (82 giá trị sha256 khác nhau, tức tệp mang số của từng ca); trường mới `layers*` là `pub(crate)`, không nằm trong
    danh sách (test tích hợp không đọc được, và `main` không có chúng). Vế sau của I-L1 (bộ đếm lớp mới bằng 0 ở khung
    không lớp) khẳng định trực tiếp từ layerb4-fix2 bằng `layer_counters_zero_without_layers` (nhật ký cuối tệp).
    **Tái lập (layerb4-fix7):** bản vá thăm dò v2 (bản fix1 cộng 3 ca biên cache glyph) và kịch bản A/B lưu nguyên văn
    ở Phụ lục B, cùng từng bước (cây A/B, lệnh, cách so). Thăm dò này KHÔNG phải baseline b0: nó so `origin/main` với
    nhánh ở cùng một lần chạy, không so với số lưu từ trước khi có WP; tới fix8 tiêu chí theo baseline b0 vẫn **MỞ**.
    **Nghiệm thu (layerb4-fix9):** chủ dự án (2026-12-21, bình luận PR #199 id 7916550736) chấp nhận phương pháp A/B ở
    I-L1 thay baseline b0 riêng cho ảnh và bộ đếm tất định, không giảm tiêu chí; đây không phải baseline b0 lịch sử. A/B
    trên head cuối (A = `origin/main` `c1f5059`, B = mã engine của HEAD cuối, bản vá v3 có cả `diagnostics=` của 24 khung
    `short_pool_quota`): `FULL_EQUAL 170/170`, `AB_ALL_EQUAL` (Phụ lục B.4). Không miễn: CI (GPU WARP, wasm), các mục
    EPS_Q, cỡ, S20 của b0, nghiệm thu S20 (Phụ lục C).
12. `paint::encode` thành `#[cfg(test)]` (bộ vẽ gọi `encode_placed`); `Place::IDENTITY` chỉ test; `GlyphPlace` không có
    hằng đồng nhất (không ai dùng).
13. Tài liệu công khai của `FrameStats::targets_created`/`transient_peak_bytes` chưa nói target lớp (đợt công khai b8).
14. **Nội dung nào được tính vào biên của lớp ở b4** (layerb4-fix4, Codex layerb4-r4). Biên (`E_p`, `E_t`, cờ chữ) là
    cận trên của mực mà ĐƯỜNG VẼ phát ở cấp lớp này, nên chỉ lá mà đường vẽ vẽ mới góp. Lá nào được vẽ trong nội dung
    một lớp do MỘT định nghĩa quyết: `layer_bounds::Nesting::draws` với hằng `DRAW_NESTING` (b4–b5: `OneLevel`). Đường
    vẽ (`Gpu::add_list`, nội dung lớp có target, làm phẳng hay lùi: `in_layer`) bỏ và đếm `nested_skipped` đúng những lá
    mà `draws` trả `false`; lượt biên (`content_bounds(.., DRAW_NESTING)`) bỏ qua đúng những lá đó. Ở b4: viewport và
    lớp lồng trong nội dung lớp (kể cả trong clip hay segment của nội dung) không được vẽ nên không góp biên; quy tắc
    "viewport" và "lớp lồng" của lượt biên ở 3.6 chỉ áp khi chúng được vẽ (b6 đổi `DRAW_NESTING`, một chỗ cho cả hai).
    Căn cứ: 3.1 "b4–b5 chưa vẽ `Viewport` hay `Layer` trong nội dung lớp (b4 vẽ một tầng)" và 3.6 "lượt biên **bảo
    thủ**" (cận trên của mực): lá không vẽ không có mực, nên bỏ nó khỏi biên vẫn bảo thủ, còn cộng nó làm `V` phình,
    lần kiểm trước dựng (i) thiếu và lớp lùi (L5) dù target của phần được vẽ vừa ngân sách; với lá chồng nhau, lùi đổi
    màu (mỗi lá nhân `o` riêng). Kế hoạch không buộc biên của b4 tính nội dung không vẽ. Cây kế hoạch của b3 (test
    `plan_tree_matches_model`, mô hình V1) gọi `content_bounds(.., Nesting::Full)` (biến thể chỉ có trong test).
    Lớp trong nội dung VIEWPORT (không phải lớp trong lớp) vẫn bị bỏ ở `Gpu::add_layer` (ghi chú 1): không liên quan
    biên của lớp nào. Cờ chữ: lá chữ đặt cờ khi chuỗi không rỗng, có glyph hay không (`text_bounds`; 3.6, nhật ký
    fix4 mục 3 và fix5 mục 1; bản fix4 "có glyph HOẶC bị cắt theo hạn" còn để lệch khi chuỗi không glyph vừa hạn mà
    vượt chỗ còn lại lúc vẽ).

Test (`src/offscreen/layer_tests.rs`, test đơn vị của crate theo mục 0, không thêm dòng `GPU_TESTS`): golden
`layer_opacity_golden` (X5: G-L1 ≤ 3/255 so hai PNG đã duyệt, G-L2, `layer_rebuilds == 0`), `layer_counters_exact` (X7,
I-L9, `FrameStats` của `render`), `layer_flatten_matches_direct` (I-L2), `layer_cull_opacity_zero`,
`layer_cull_outside_clip`, `layer_cull_empty_content` (I-L3), `layer_texel_edges_exact`, `layer_fractional_coords` (bốn
ca, gốc 8.003 và 8.000 trên offscreen 8.192 px), `layer_gradient_origin`, `layer_text_matches_direct`,
`layer_text_over_gradient`, `layer_text_estimate_outside_clip_not_culled`, `layer_text_estimate_outside_clip_flattened`,
`layer_text_estimate_inside_clip_ink_outside_culled`, `layer_bounds_union_of_clipped_parts`, ba test `layer_rebuild_*`
một tầng, `fallback_b4_budget_denied_matches_scaled_direct`, `fallback_after_build_denied`,
`fallback_b4_real_budget_denied`, `layer_b4_skips_nested_content`, `layer_target_reuse_frames`,
`layer_leaves_in_target_match_direct`; layerb4-fix1 thêm `layer_replay_stop_cap_matches_single_build`,
`layer_cull_after_build_refunds_stops`, `layer_replay_drops_of_discarded_build_not_counted`,
`layer_replay_keeps_its_own_drops`; layerb4-fix2 thêm `layer_replay_path_accounting_matches_direct`,
`layer_replay_text_lookups_not_counted_again`, `layer_counters_zero_without_layers` (nhật ký cuối tệp). Mọi khung khẳng
định `layer_overflow_after_rebuild == 0`.
Ngân sách tính tay (dựng lại, lùi thật) = phần giữ ngoài pool + đích + buffer đọc về (như `msaa_budget_tests`) + byte
target, với lề 1.024 B hoặc 512 B cho instance (đủ cho một rect và một quad ghép, nhỏ hơn hiệu `bytes(V') − bytes(V)`
= 768 B ở ca "chỉ đủ `V`").

Kết quả chạy: xem "Kết quả b4" ngay dưới.

**Kết quả b4.** Nhãn: **chưa nghiệm thu** (Q-L9: chưa có số đo hiệu năng).

Test (home1, llvmpipe, `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- offscreen::layer_tests`): 24
passed, 0 failed, không `SKIPPED`. Golden `layer_opacity_1x`, `layer_opacity_1_5x`: không ghi lại, so hai PNG của b1 đã
duyệt; mọi golden hiện có không đổi byte (b4 không chạm `tests/golden/`).

Đột biến (17, home1, mỗi đột biến thay đúng một đoạn mã rồi chạy 24 test lớp với `MACON_REQUIRE_GPU=1`; baseline 24/24
xanh). Kết quả **17/17 bị bắt**. Script nay ở `changes/WP-LAYER/mut_b4.py` (layerb4-fix1; self-test
`changes/WP-LAYER/test_mut_b4.py`: mỗi đoạn cần thay khớp đúng một lần trong mã thật); lượt chạy lại của layerb4-fix1
(28 test, 21 đột biến, M12 vá theo mã mới, M18–M21 mới) ở nhật ký cuối tệp. Bảng của b4:

| # | Đột biến (tệp: thay đổi) | Test đỏ |
|---|---|---|
| M1 | PL-2, alpha áp hai lần (`draw/layer.rs`: tint ghép `o · o · a`) | `layer_opacity_golden`, `layer_fractional_coords`, `layer_gradient_origin`, `layer_leaves_in_target_match_direct`, `layer_rebuild_budget_fits_one_target`, `layer_rebuild_once_on_overflow`, `layer_texel_edges_exact`, `layer_text_estimate_outside_clip_not_culled`, `layer_text_matches_direct`, `layer_text_over_gradient` |
| M2 | PL-48, bỏ cull L6 (`draw/layer.rs`: `Step::Cull` sau dựng vẫn `layer_finish` cỡ `W`) | `layer_text_estimate_inside_clip_ink_outside_culled`, `layer_text_estimate_outside_clip_not_culled` |
| M3 | PL-6, gốc lệch 1 texel (`draw.rs`: `instance[0] -= g.x + 1`) | `layer_opacity_golden`, `layer_texel_edges_exact`, `layer_fractional_coords`, `layer_leaves_in_target_match_direct`, `layer_rebuild_budget_fits_one_target`, `layer_rebuild_once_on_overflow`, `layer_text_over_gradient` |
| M4 | Làm phẳng bỏ clip (`draw/layer.rs`: `inner` thay bằng cả đích) | `layer_flatten_matches_direct` |
| M5 | PL-18, lùi không nhân `alpha_scale` (`draw/layer.rs`: `factor = 1` ở `layer_fallback`) | `fallback_b4_budget_denied_matches_scaled_direct`, `fallback_after_build_denied`, `fallback_b4_real_budget_denied`, `layer_rebuild_budget_fits_v_only` |
| M6 | Đếm sai: lớp làm phẳng cộng vào `layers` | `layer_counters_exact`, `layer_flatten_matches_direct`, `layer_text_estimate_outside_clip_flattened` |
| M7 | Dùng lại target theo khoá sai (`draw/layer.rs`: điều kiện `created` đảo) | `layer_target_reuse_frames` |
| M8 | PL-28, không trừ gốc ở instance glyph (`text_render.rs`) | `layer_text_matches_direct`, `layer_text_over_gradient`, `layer_text_estimate_outside_clip_not_culled`, `layer_leaves_in_target_match_direct` |
| M9 | PL-5, không dời header gradient theo gốc (`draw.rs`: `origin: [0, 0]`) | `layer_gradient_origin`, `layer_text_over_gradient`, `layer_leaves_in_target_match_direct` |
| M10 | PL-58, quad ghép theo `V` thay `T_L` | `layer_rebuild_once_on_overflow`, `layer_rebuild_budget_fits_one_target` |
| M11 | Mực của chữ không ghi (`draw.rs`: bỏ `note_ink` của chữ) | `layer_text_estimate_outside_clip_not_culled`, `layer_text_matches_direct` |
| M12 | PL-25, lùi sau dựng không trả bộ đếm (`draw/layer.rs`: bỏ `restore_counters`) | `fallback_after_build_denied` |
| M13 | Viewport trong lớp bị bỏ mà không đếm `nested_skipped` (`draw.rs`) | `layer_b4_skips_nested_content` |
| M14 | PL-37, bỏ lần kiểm trước (i) | `fallback_b4_budget_denied_matches_scaled_direct`, `fallback_b4_real_budget_denied`, `layer_counters_exact` |
| M15 | Không trừ gốc ở instance bóng (`draw.rs`) | `layer_leaves_in_target_match_direct` |
| M16 | Không trừ gốc ở đỉnh path (`draw.rs`: `write_mesh` nhận `offset` thay `offset − g`) | `layer_leaves_in_target_match_direct` |
| M17 | PL-52, mực của lá cắt theo hộp dựng `W` (che tràn, không bao giờ dựng lại) | `layer_rebuild_once_on_overflow`, `layer_rebuild_budget_fits_one_target`, `layer_rebuild_budget_fits_v_only` |

A/B I-L1 (home1, llvmpipe): `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab --
--ignored --nocapture --test-threads=1` rồi `sha256sum *` trong `target/tmp/rt1-ab`, ở hai cây: A = `origin/main`
`2518887` (worktree tạm, đã xoá; so với gốc nhánh `7337bb2` chỉ khác tài liệu ADR), B = nhánh b4. Hai lần chạy đều
`2 passed`, mỗi cây 82 tệp (81 `.rgba`, 1 `flood_first.err` như mong đợi). **82/82 sha256 bằng nhau**; bảng 82 dòng
(đầu ra `sha256sum *`, thứ tự tên tệp, dòng kết thúc LF) có sha256
`9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906` ở cả A và B. Vế bộ đếm của I-L1: tới fix8 CÒN MỞ;
nghiệm thu ở layerb4-fix9 bằng phương pháp A/B được chủ dự án chấp nhận ở I-L1 (ghi chú 11, Phụ lục B.4); thăm dò không commit ở layerb4-fix1 cho 82/82 `.stats` bằng nhau (nhật ký cuối tệp).

Hiệu năng (2.3, 7): **CHƯA ĐO, PM đo ở bước nghiệm thu b4** (Phụ lục C: lệnh và bảng thu số). Tệp tín hiệu
`home1-alone` (PM báo máy yên) chưa có khi chạy b4, nên `render` và `encode_ns` của S20 có lớp so S20-phẳng (`o = 1`, 3
lượt × 200 khung) và chi phí `content_bounds` trong khung chưa đo; phép đo cần home1 yên và thứ tự ABBA (7.3) nên PM
làm. Ngân sách của 7 áp nguyên khi đo; tới khi có số, N-2 và N-5 của b4 là "chưa nghiệm thu", không tuyên bố đạt.

Kích thước: b4 không đổi kiểu nào của `display_list` (chỉ thêm `DisplayList::push_layer` nội bộ), nên `size_of` của b2
(`Primitive` 112 B, `LayerPrimitive` 88 B) giữ nguyên (suy ra từ mã, không đo lại).

**Ghi chú thực thi b10, phần thuần (2026-12-24).** `gpu/effect_budget.rs` có đủ bảng trạng thái, quy tắc nhãn và lịch thử của
ADR 0019 8.2; chưa khung nào gọi. Máy có lịch riêng (3.11) nên phần này không cần b9.

| Phần của X18 | Trạng thái |
|---|---|
| (1), (2), (3), T1–T9 | Xong trên máy trạng thái |
| (4) | Xong, trừ vế "từ chối của sổ, `held_over_budget`": người gọi không báo chúng, kiểm khi nối |
| (6) | Xong phần kết quả trễ một và hai khung; bộ giả `FrameCheck` chờ E-W1b |
| (8) | Xong: 6.000 chuỗi × 80 bước so với cài đặt thứ hai, đủ mọi dòng của bảng |
| (9) | Xong 22 đột biến (`changes/WP-LAYER-b10/mut.py`). Còn "thu hồi ngay lúc hạ" và "lấy `U` từ sổ lúc kết quả tới": nằm ở phần nối |
| (5), (7) | Chưa làm: cần pool và khung offscreen thật |

**Còn lại của b10** (sau b9): bước 0 của 3.8, `U_k` từ bản ghi khung, kết quả scope, hạn đánh thức, bộ đếm công khai.

Ba điểm thấy khi làm phần thuần, đã chốt:

- **Validation lặp lại ở khung thử** (2026-12-24, review độc lập theo ủy quyền của chủ dự án). **CHỜ CHỦ DỰ ÁN DUYỆT.**
  Chốt validation ở khung thử: tính là một lượt (`n += 1`, đặt lại mốc hạn, giữ `B_eff`, không tăng `probe_failures`), vì hạn
  này tự đánh thức vòng lặp nên giữ `n` sẽ thử mãi mỗi 0,5 s. Phải chờ chủ dự án/PM duyệt sửa ADR 8.2 và X18 (4), rồi đổi mã,
  mô hình và test trước khi nối; không chặn PR này. Hiện mã và ADR 0019 vẫn giữ nguyên `n`.
- **OOM ở khung thử có `U = 0`** (2026-12-24, review độc lập theo ủy quyền của chủ dự án). OOM ở khung thử có `U = 0` là lần
  thử thất bại, giữ mã (đúng quy tắc "Chốt lần thử" của ADR).
- **Trần độ dài của `S`** (2026-12-24, review độc lập theo ủy quyền của chủ dự án). `S` không cần trần, vì mỗi mục ứng với một
  OOM thật và giá trị giảm ngặt; chỉ cần sửa câu cận `log` sai trong ADR. Câu đó (ADR 0019 8.2, đoạn "Sàn") chưa sửa.

**Ghi chú thực thi b9, lịch thuần (2026-12-24).** `gpu/retry.rs` có đủ bảng R-L, đồng hồ do người gọi đưa vào; chưa khung nào
gọi. Điều kiện vào của b9 (b8) chưa đạt, nhưng phần này không cần bộ vẽ.

| Phần của b9 | Trạng thái |
|---|---|
| Bốn test I-L10 và chín test lịch R-L | Xong, đúng mọi thời điểm của A.8 |
| Bất biến 1–6 | Xong: 20.000 chuỗi so với cài đặt thứ hai, đủ mọi dòng (A.8 bản Python chạy 100.000) |
| Đột biến PL-29 đến PL-35, PL-41, PL-45, PL-46, PL-47, PL-55 | Đều bị bắt (`changes/WP-LAYER-b9/mut.py`, gồm cả đột biến của `retry::book`) |
| PL-44 (danh tính gồm biên) | Không còn chỗ để sai: module chỉ nhận `LayerOrdinal`, không nhận biên |
| `retry_identity_*`, `retry_headless_wake_after_p3`, X15 (b), (c), (e) | Chưa làm: cần bộ vẽ lớp và vòng lặp |
| Điểm tiêm OOM, `effects_deficient`, `effects_retried` | Chưa làm: cần bản ghi khung |

Người gọi giữ vé của khung (`FrameTicket`) và trả lại khi có kết quả, nên `t` và `g` luôn là của lúc lập khung.

**Điều kiện chặn trước khi nối trên web: vé trễ (review PR #427).** Bảng R-L và A.8 giả định kết quả của một khung về trước
khi lập khung kế. Trên web kết quả có thể về trễ một khung trở lên; khi đó:

- P1 chỉ xét `t ≥ d`, không xét `T_MIN`. `d` chưa đổi cho tới khi có kết quả, nên mỗi khung lập trong lúc chờ lại là P1:
  bất biến 4 vỡ, và mỗi vé đó tiêu một lượt ở K3.
- `wake` trả `d` đã qua, nên vòng lặp bị đánh thức liên tục tới khi có kết quả.

**Đề xuất (chưa làm, bảng R-L chưa đổi):** P1 đòi thêm `t ≥ last + T_MIN` khi `last ≠ None`, và `wake` trả `max(d, last + T_MIN)`
thay cho `d`. Khi kết quả về đúng khung, bất biến 3 đã cho `d ≥ last + T_MIN`, nên lịch hiện tại không đổi. Kết quả trễ hơn `T_MIN`
vẫn cho một lần thử mới trước khi biết kết quả cũ (nhiều nhất 2 lần mỗi giây); lúc nối phải quyết có chờ vé cũ hay không.
Trước khi nối: sửa bảng R-L, A.8 và `gpu/retry.rs` cùng lúc, thêm chuỗi ngẫu nhiên có vé trễ và một đột biến bỏ vế mới.

## Nhật ký eng-split-blur (2026-12-25, issue #241): phần của b5 về main trước b4

PR #379 (b4) chưa merge được. Từ `feat/wp-layer-b5` (`6b4e603f`, gồm ba commit sửa theo review) chỉ đưa về phần
không cần bộ vẽ lớp. Trong bản phát hành không có gì đổi: `LAYER_WGSL` và `ShapeMask::of` nằm sau `#[cfg(test)]`; `filter.wgsl` chỉ thêm
chú thích.

| Đã về main | Chờ #379 |
|---|---|
| `ε_M`: `changes/WP-LAYER-b5/eps_mask.py`, `layer_ref::EPS_M`, `RoundedBox::mask_within`, `Node::masked` | `BatchKind::MaskedLayer`, `BatchPlan::push_composite` |
| `gpu/layer.wgsl` nối sau `filter.wgsl`; dựng được ở 1 và 4 mẫu, có và không clip bo góc | Ô thứ 9 của `ClipPipelines`, `TargetPool::ensure_mask_pipeline` (tạo lười) |
| `ShapeMask::of` và test đơn vị, có gốc đích khác 0 | Nhánh chọn lượt ghép trong `gpu/draw/layer.rs`, `gpu/draw.rs` |
| Test pixel `layer_shader_matches_the_mask_model` (mới viết cho nhánh này) | `shape_tests.rs` (golden `layer_shape_*` trên GPU, lùi, 4 mẫu, dưới clip), đột biến M60, M65–M80 của `mut_b4.py` |

**Test pixel mới.** Nội dung là texture dựng sẵn (mã màu 0 và 255, đọc chính xác), vẽ bằng `layer.wgsl` lên nền trắng, đen và trong suốt: ba
hình × ba tỉ lệ, hai trong ba gốc đích khác 0. Mỗi pixel-kênh phải nằm trong đoạn của `M ± ε_M` với `ε_q` ghi có trộn của chính adapter (WP-BLUR
11.7). Test này không thay golden của b5: nó không đi qua bộ vẽ lớp.

**Đột biến.** `changes/WP-LAYER-b5/mut.py` (home1, llvmpipe): 8/8 đỏ (M65, M66, M67, M69, M70, M76, M77 và "opacity không vào lượt ghép"), mã
nào cũng bị test pixel mới bắt. Các mã còn lại của b5 sửa bộ vẽ lớp nên chờ #379.

### `ε_M`

`changes/WP-LAYER-b5/eps_mask.py` tính `M` bằng `f32` đúng thứ tự phép toán của mã (`clip_px`, trừ gốc, rồi `shape_mask` của
`gpu/filter.wgsl`) và bằng `f64` (công thức của `layer_ref::RoundedBox`), khoảng 2,2 triệu pixel ngẫu nhiên ở dải mép mỗi miền. Số bị chốt
từ bản đầu của script, lúc đó lấy sai số của `length` là 5,5 ULP. Review chỉ ra số đó thiếu: cận theo WGSL là **8,5 ULP** của kết quả
(`inverseSqrt` 4, phép chia 2,5, `dot` 2). `ε_M` không đổi, vì lúc sửa đã có số GPU trên nhánh; thay vào đó có giới hạn áp dụng.
Bảng dưới là đầu ra của `eps_mask.py --check`, chạy lại trên nhánh này (đạt).

| Miền (px) | `length` dưới (px) | `f32` × 2 | Với `length` 8,5 ULP | Thêm 1 ULP mỗi phép cộng trừ | So với `ε_M` chốt |
|---|---|---|---|---|---|
| 256 | 32 | 4,541·10⁻⁵ | 3,803·10⁻⁵ | 5,854·10⁻⁵ | trong 7·10⁻⁵ |
| 256 | 64 | 4,541·10⁻⁵ | 5,157·10⁻⁵ | 7,233·10⁻⁵ | trong 7·10⁻⁵, trừ cột cuối |
| 256 | 128 | 4,544·10⁻⁵ | 8,377·10⁻⁵ | 1,051·10⁻⁴ | **vượt** |
| 8.192 | 2.048 | 1,387·10⁻³ | 1,648·10⁻³ | 2,272·10⁻³ | trong 2·10⁻³, trừ cột cuối |
| 8.192 | 4.096 | 1,387·10⁻³ | 2,595·10⁻³ | 3,275·10⁻³ | **vượt** |

Đây là quét ngẫu nhiên, không phải cận chứng minh.

### Giới hạn đã biết

- Hình có cạnh dưới 1 px: `shape_mask` không có nhánh `thin_cover` của `rect.wgsl` (#263), và `RoundedBox::mask` dùng cùng công thức nên
  test so với mô hình **không thấy** lỗi. Phải sửa cả hai, kèm một kỳ vọng tính độc lập, trước khi công khai lớp có hình (b8).
- Chưa chạy trên WARP và GPU thật.

## Phụ lục A. Lệnh Python đã chạy (cục bộ, không ghi tệp)

### A.1 Mô hình khoảng làm tròn của ghép lớp (6.1, C-L10)

Chạy bằng `PYTHONIOENCODING=utf-8 python -` (heredoc), Python 3.10, seed 20261220 và 7:

```python
import random, math, itertools
def enc(x):
    x=min(max(x,0.0),1.0)
    return 12.92*x if x<=0.0031308 else 1.055*x**(1/2.4)-0.055
def dec(v):
    return v/12.92 if v<=0.04045 else ((v+0.055)/1.055)**2.4
EPS=0.4
q_col=lambda x:255*enc(x)
q_a=lambda a:255*min(max(a,0),1)
def rnd_opts(v):
    f=v-math.floor(v)
    if abs(f-0.5)<EPS: return {math.floor(v),math.floor(v)+1}
    return {math.floor(v+0.5)}
def load(c): return tuple(dec(c[i]/255) for i in range(3))+(c[3]/255,)
def over(s,d): return tuple(s[i]+(1-s[3])*d[i] for i in range(4))
def scale(p,o): return tuple(o*c for c in p)
def codes(v): return [q_col(v[0]),q_col(v[1]),q_col(v[2]),q_a(v[3])]
def interval(prims,o,bg):
    states=[(0,0,0,0)]
    for p in prims:
        new=set()
        for t in states:
            for c in itertools.product(*[rnd_opts(x) for x in codes(over(p,t))]): new.add(load(c))
        states=list(new)
    B=load([math.floor(x+0.5) for x in codes(bg)])
    outs=[codes(over(scale(t,o),B)) for t in states]
    lo=[min(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
    hi=[max(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
    return lo,hi
random.seed(20261220)
wid=[];N=20000;worst=(0,None)
for n in range(N):
    prims=[]
    for _ in range(random.choice([1,2,3])):
        a=random.random(); c=[random.random() for _ in range(3)]
        prims.append((c[0]*a,c[1]*a,c[2]*a,a))
    o=random.random(); ba=random.choice([0,0.5,1.0,random.random()])
    bg=tuple(random.random()*ba for _ in range(3))+(ba,)
    lo,hi=interval(prims,o,bg); w=max(hi[i]-lo[i] for i in range(4)); wid.append(w)
    if w>worst[0]: worst=(w,(prims,o,bg,lo,hi))
wid.sort()
print("ca",N,"bề rộng khoảng (mã): p50",wid[N//2],"p90",wid[int(N*.9)],"p99",wid[int(N*.99)],"max",worst[0],
      "; tỉ lệ bề rộng 0:",sum(1 for w in wid if w==0)/N,"; >3:",sum(1 for w in wid if w>3)/N)
print("tệ nhất",worst[1])
ex=lambda k:dec(k/255)
red=(ex(220),ex(40),ex(40),1.0); blue=(ex(30),ex(60),ex(200),1.0)
for name,bg in {"trắng":(1,1,1,1),"tối 0,1":(0.1,0.1,0.1,1),"trong suốt":(0,0,0,0)}.items():
    print(name,"chồng",interval([red,blue],0.5,bg),"đỏ",interval([red],0.5,bg),
          "từng hình",interval([scale(red,0.5),scale(blue,0.5)],1.0,bg))
random.seed(7); wid2=[]
for n in range(5000):
    c1=tuple(ex(random.randrange(256)) for _ in range(3))+(1.0,)
    c2=tuple(ex(random.randrange(256)) for _ in range(3))+(1.0,)
    o1=random.random(); o2=random.random()
    states=set()
    for c in itertools.product(*[rnd_opts(x) for x in codes(over(scale(c2,o2),c1))]): states.add(load(c))
    bg=(ex(128),)*3+(1.0,)
    outs=[codes(over(scale(t,o1),bg)) for t in states]
    lo=[min(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
    hi=[max(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
    wid2.append(max(hi[i]-lo[i] for i in range(4)))
wid2.sort()
print("lồng 2 tầng, nội dung đục mã nguyên: p50",wid2[2500],"p99",wid2[int(5000*.99)],"max",wid2[-1])
```

Kết quả:

```
ca 20000 bề rộng khoảng (mã): p50 1 p90 2 p99 3 max 5 ; tỉ lệ bề rộng 0: 0.1677 ; >3: 0.0003
tệ nhất ([(0.6816551796383106, 0.25742680414462354, 0.23986551817198917, 0.9426557961912138),
  (0.014546364777303322, 0.15100886791137047, 0.09828109320222674, 0.43565512739249945),
  (0.03220739633116801, 0.020844134981465395, 0.017991205799587448, 0.035583961077848)], 0.9982263886084194,
  (0.08055786650888036, 0.7069235778071337, 0.11410613320347533, 0.83876692133745), [172, 153, 135, 253], [174, 158, 138, 254])
trắng chồng ([189, 191, 230, 255], [189, 191, 230, 255]) đỏ ([238, 189, 189, 255], [238, 189, 189, 255]) từng hình ([176, 143, 194, 255], [177, 144, 195, 255])
tối 0,1 chồng ([67, 76, 157, 255], [67, 76, 157, 255]) đỏ ([171, 70, 70, 255], [171, 70, 70, 255]) từng hình ([126, 64, 153, 255], [127, 65, 154, 255])
trong suốt chồng ([19, 41, 146, 128], [19, 41, 146, 128]) đỏ ([161, 26, 26, 128], [161, 26, 26, 128]) từng hình ([119, 46, 147, 191], [120, 47, 148, 192])
lồng 2 tầng, nội dung đục mã nguyên: p50 1 p99 1 max 1
```

Ghi chú: "từng hình" trong mô hình cũng đi qua một target (`o = 1`), chỉ để minh hoạ độ lệch giữa nhóm và từng hình. Ca
tệ nhất: nội dung gần đục (alpha 0,94) lên nền sáng xanh lá; độ lệch nằm ở kênh xanh lá (153–158).

### A.2 Số học bộ nhớ và bố trí S20 (C-L1, N-4, 7.2)

`400 × 1,5 = 600`, `300 × 1,5 = 450`; `600 × 450 × 4 = 1.080.000 B` mỗi lớp; `× 20 = 21.600.000 B ≈ 20,6 MiB`. Golden CPU:
tổng 21 tệp = 84.000 B (đếm từ tệp), trần `100 × 1024 = 102.400 B`, còn 18.400 B.

Bố trí S20 (layerplan-fix1), `PYTHONIOENCODING=utf-8 python -`, Python 3.10:

```python
S=1.5; W,H=1920,1080; lw,lh=round(400*S),round(300*S)
sx,sy=(W-lw)//4,(H-lh)//3
lay=[(sx*i,sy*j,sx*i+lw,sy*j+lh) for j in range(4) for i in range(5)]
assert all(0<=x0 and x1<=W and 0<=y0 and y1<=H for x0,y0,x1,y1 in lay)
print("bước px",sx,sy,"= dp",sx/S,sy/S,"; chồng ngang",lw-sx,"px",round((lw-sx)/lw*100,1),"%; dọc",lh-sy,"px",round((lh-sy)/lh*100,1),"%")
for k,(x0,y0,x1,y1) in enumerate(lay): print(f"L{k:02d} px [{x0},{y0}]–[{x1},{y1}] dp [{x0/S:g},{y0/S:g}]–[{x1/S:g},{y1/S:g}]")
per=lw*lh*4; print("mỗi lớp",lw,"x",lh,"x 4 =",per,"B; Σ 20 =",per*20,"B =",round(per*20/2**20,2),"MiB")
cov=set()
for x0,y0,x1,y1 in lay:
    for y in range(y0,y1,10):
        for x in range(x0,x1,10): cov.add((x,y))
print("phủ đích (lưới 10 px):",round(len(cov)/((W//10)*(H//10))*100,1),"%")
# bố trí cũ (chồng 10 %): diện tích sau clip
old=[(540*i,405*j,540*i+600,405*j+450) for j in range(4) for i in range(5)]
cl=[(max(0,x0),max(0,y0),min(W,x1),min(H,y1)) for x0,y0,x1,y1 in old]
a=[max(0,x1-x0)*max(0,y1-y0) for x0,y0,x1,y1 in cl]
print("bố trí cũ: lớp rỗng sau clip",sum(1 for v in a if v==0),"; Σ byte sau clip",sum(a)*4)
```

Kết quả (`V` của lớp `Lk` = ô của nó; biên nội dung `E` = ô, 7.2):

```
bước px 330 210 = dp 220.0 140.0 ; chồng ngang 270 px 45.0 %; dọc 240 px 53.3 %
L00 px [0,0]–[600,450] dp [0,0]–[400,300]
L01 px [330,0]–[930,450] dp [220,0]–[620,300]
L02 px [660,0]–[1260,450] dp [440,0]–[840,300]
L03 px [990,0]–[1590,450] dp [660,0]–[1060,300]
L04 px [1320,0]–[1920,450] dp [880,0]–[1280,300]
L05 px [0,210]–[600,660] dp [0,140]–[400,440]
L06 px [330,210]–[930,660] dp [220,140]–[620,440]
L07 px [660,210]–[1260,660] dp [440,140]–[840,440]
L08 px [990,210]–[1590,660] dp [660,140]–[1060,440]
L09 px [1320,210]–[1920,660] dp [880,140]–[1280,440]
L10 px [0,420]–[600,870] dp [0,280]–[400,580]
L11 px [330,420]–[930,870] dp [220,280]–[620,580]
L12 px [660,420]–[1260,870] dp [440,280]–[840,580]
L13 px [990,420]–[1590,870] dp [660,280]–[1060,580]
L14 px [1320,420]–[1920,870] dp [880,280]–[1280,580]
L15 px [0,630]–[600,1080] dp [0,420]–[400,720]
L16 px [330,630]–[930,1080] dp [220,420]–[620,720]
L17 px [660,630]–[1260,1080] dp [440,420]–[840,720]
L18 px [990,630]–[1590,1080] dp [660,420]–[1060,720]
L19 px [1320,630]–[1920,1080] dp [880,420]–[1280,720]
mỗi lớp 600 x 450 x 4 = 1080000 B; Σ 20 = 21600000 B = 20.6 MiB
phủ đích (lưới 10 px): 100.0 %
bố trí cũ: lớp rỗng sau clip 8 ; Σ byte sau clip 9828000
```

### A.3 Hệ số `alpha_scale` của lớp con có target (3.10)

Dùng các hàm `enc`, `dec`, `interval`, `scale` của A.1 (cùng phiên, `EPS = 0,4`):

```python
ex=lambda k:dec(k/255)
red=(ex(220),ex(40),ex(40),1.0)
for name,k in {"đúng (0,5·0,5 một lần)":0.25,"áp hai lần":0.125,"quên hệ số kế thừa":0.5}.items():
    print(name,interval([red],k,(0,0,0,0)))
```

Kết quả (`(lo, hi)`, bề rộng 0 cả ba):

```
đúng (0,5·0,5 một lần) ([117, 16, 16, 64], [117, 16, 16, 64])
áp hai lần ([84, 9, 9, 32], [84, 9, 9, 32])
quên hệ số kế thừa ([161, 26, 26, 128], [161, 26, 26, 128])
```

### A.4 Golden `layer_nested_1x` (6.2)

Dùng các hàm của A.1 (`enc`, `dec`, `rnd_opts`, `load`, `over`, `scale`, `codes`, `EPS = 0,4`). Mỗi lần ghi vào target
trung gian (con, rồi cha) cho tập mã có thể; ghép cha lên nền là lần ghi cuối, làm tròn đúng:

```python
R=lambda v:[math.floor(x+0.5) for x in v]
ex=lambda k:dec(k/255)
red=(ex(220),ex(40),ex(40),1.0); blue=(ex(30),ex(60),ex(200),1.0); W=(1,1,1,1)
def write(states,p):
    new=set()
    for t in states:
        for c in itertools.product(*[rnd_opts(x) for x in codes(over(p,t))]): new.add(load(c))
    return new
def nested(parent_prims, child_prims, oc, op, bg):
    cs={(0,0,0,0)}
    for p in child_prims: cs=write(cs,p)
    ps={(0,0,0,0)}
    for p in parent_prims: ps=write(ps,p)
    ps2=set()
    for t in ps:
        for c in cs: ps2|=write({t},scale(c,oc))
    B=load(R(codes(bg)))
    outs=[codes(over(scale(t,op),B)) for t in ps2]
    lo=[min(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
    hi=[max(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
    return lo,hi
for oc in (0.25,0.5,0.75):
    for op in (0.25,0.5,0.75):
        ws=[]
        for pp,cp in [([red],[]),([],[blue]),([red],[blue])]:
            lo,hi=nested(pp,cp,oc,op,W); ws.append(max(hi[i]-lo[i] for i in range(4)))
        print("oc",oc,"op",op,"bề rộng",ws)
for name,pp,cp in [("chỉ đỏ",[red],[]),("chỉ xanh",[],[blue]),("xanh trên đỏ",[red],[blue])]:
    print(name, nested(pp,cp,0.75,0.75,W), "| 0,5/0,5:", nested(pp,cp,0.5,0.5,W))
```

Kết quả (bề rộng theo thứ tự chỉ đỏ, chỉ xanh, xanh trên đỏ):

```
oc 0.25 op 0.25 bề rộng [0, 0, 1]
oc 0.25 op 0.5 bề rộng [0, 0, 1]
oc 0.25 op 0.75 bề rộng [0, 0, 0]
oc 0.5 op 0.25 bề rộng [0, 0, 0]
oc 0.5 op 0.5 bề rộng [0, 0, 1]
oc 0.5 op 0.75 bề rộng [0, 1, 1]
oc 0.75 op 0.25 bề rộng [0, 0, 1]
oc 0.75 op 0.5 bề rộng [0, 1, 1]
oc 0.75 op 0.75 bề rộng [0, 0, 0]
chỉ đỏ ([229, 141, 141, 255], [229, 141, 141, 255]) | 0,5/0,5: ([238, 189, 189, 255], [238, 189, 189, 255])
chỉ xanh ([178, 181, 226, 255], [178, 181, 226, 255]) | 0,5/0,5: ([225, 226, 243, 255], [225, 226, 243, 255])
xanh trên đỏ ([168, 144, 200, 255], [168, 144, 200, 255]) | 0,5/0,5: ([215, 190, 211, 255], [216, 190, 211, 255])
```

### A.5 Lý tưởng so với khoảng: số đo ĐO-L3 và G-L3 của cảnh opacity (6.1)

Dùng các hàm và bộ sinh của A.1 (cùng seed, cùng thứ tự gọi `random`, nên cùng 20.000 và 5.000 ca). `ideal` không lượng
tử hoá trung gian; `outside` là khoảng cách (mã) từ lý tưởng tới `[lo, hi]`, lớn nhất trên bốn kênh:

```python
R=lambda v:[math.floor(x+0.5) for x in v]
def ideal(prims,o,bg):
    t=(0,0,0,0)
    for p in prims: t=over(p,t)
    B=load(R(codes(bg)))
    return R(codes(over(scale(t,o),B)))
def outside(lo,hi,v): return max(max(lo[i]-v[i],v[i]-hi[i],0) for i in range(4))
random.seed(20261220); exc=[0]*8
for n in range(20000):
    prims=[]
    for _ in range(random.choice([1,2,3])):
        a=random.random(); c=[random.random() for _ in range(3)]
        prims.append((c[0]*a,c[1]*a,c[2]*a,a))
    o=random.random(); ba=random.choice([0,0.5,1.0,random.random()])
    bg=tuple(random.random()*ba for _ in range(3))+(ba,)
    lo,hi=interval(prims,o,bg); exc[outside(lo,hi,ideal(prims,o,bg))]+=1
print("ngẫu nhiên: trong [lo,hi]",exc[0],"/ 20000; ngoài 1 mã:",exc[1],"; ngoài 2+:",sum(exc[2:]))
ex=lambda k:dec(k/255)
red=(ex(220),ex(40),ex(40),1.0); blue=(ex(30),ex(60),ex(200),1.0)
for name,bg in {"trắng":(1,1,1,1),"tối 0,1":(0.1,0.1,0.1,1),"trong suốt":(0,0,0,0)}.items():
    print("cảnh thiết kế",name,interval([red,blue],0.5,bg),"lý tưởng",ideal([red,blue],0.5,bg))
random.seed(7); e2=[0]*8
for n in range(5000):
    c1=tuple(ex(random.randrange(256)) for _ in range(3))+(1.0,)
    c2=tuple(ex(random.randrange(256)) for _ in range(3))+(1.0,)
    o1=random.random(); o2=random.random()
    states=set()
    for c in itertools.product(*[rnd_opts(x) for x in codes(over(scale(c2,o2),c1))]): states.add(load(c))
    bg=(ex(128),)*3+(1.0,)
    outs=[codes(over(scale(t,o1),bg)) for t in states]
    lo=[min(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
    hi=[max(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
    e2[outside(lo,hi,R(codes(over(scale(over(scale(c2,o2),c1),o1),bg))))]+=1
print("lồng 2 tầng: trong",e2[0],"/ 5000; ngoài 1 mã:",e2[1],"; ngoài 2+:",sum(e2[2:]))
```

Kết quả:

```
ngẫu nhiên: trong [lo,hi] 19869 / 20000; ngoài 1 mã: 131 ; ngoài 2+: 0
cảnh thiết kế trắng ([189, 191, 230, 255], [189, 191, 230, 255]) lý tưởng [189, 191, 230, 255]
cảnh thiết kế tối 0,1 ([67, 76, 157, 255], [67, 76, 157, 255]) lý tưởng [67, 76, 157, 255]
cảnh thiết kế trong suốt ([19, 41, 146, 128], [19, 41, 146, 128]) lý tưởng [19, 41, 146, 128]
lồng 2 tầng: trong 4942 / 5000; ngoài 1 mã: 58 ; ngoài 2+: 0
```

Ba dòng "cảnh thiết kế" chỉ là pixel chồng của golden opacity. Nguồn kiểm G-L3 cho golden là A.10 (3) (đủ mọi loại pixel,
`assert`; layerplan-fix5).

### A.6 Phản ví dụ r3 và tìm kiếm đối nghịch của fix3 (số đo ĐO-L3, 6.1)

`PYTHONIOENCODING=utf-8 python gl3a.py`, Python 3.10, seed 20261221, khoảng 2 phút. Hàm như A.1 (`EPS = 0,4`). Tìm kiếm
đối nghịch đặt alpha và màu của từng lá sát ngưỡng làm tròn bị ép (phần lẻ 0,01–0,099 hoặc 0,901–0,99) hoặc ngẫu nhiên;
với `k ≥ 4` một nửa số ca lặp cùng một lá `k` lần (dạng của phản ví dụ):

```python
import random, math, itertools
def enc(x):
    x=min(max(x,0.0),1.0)
    return 12.92*x if x<=0.0031308 else 1.055*x**(1/2.4)-0.055
def dec(v):
    return v/12.92 if v<=0.04045 else ((v+0.055)/1.055)**2.4
EPS=0.4
q_col=lambda x:255*enc(x)
q_a=lambda a:255*min(max(a,0),1)
def rnd_opts(v):
    f=v-math.floor(v)
    if abs(f-0.5)<EPS: return {math.floor(v),math.floor(v)+1}
    return {math.floor(v+0.5)}
def load(c): return tuple(dec(c[i]/255) for i in range(3))+(c[3]/255,)
def over(s,d): return tuple(s[i]+(1-s[3])*d[i] for i in range(4))
def scale(p,o): return tuple(o*c for c in p)
def codes(v): return [q_col(v[0]),q_col(v[1]),q_col(v[2]),q_a(v[3])]
R=lambda v:[math.floor(x+0.5) for x in v]
def interval(prims,o,bg):
    states=[(0,0,0,0)]
    for p in prims:
        new=set()
        for t in states:
            for c in itertools.product(*[rnd_opts(x) for x in codes(over(p,t))]): new.add(load(c))
        states=list(new)
    B=load(R(codes(bg)))
    outs=[codes(over(scale(t,o),B)) for t in states]
    return [min(math.floor(x[i]+0.5) for x in outs) for i in range(4)],[max(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
def ideal(prims,o,bg):
    t=(0,0,0,0)
    for p in prims: t=over(p,t)
    return R(codes(over(scale(t,o),load(R(codes(bg))))))
def outside(lo,hi,v): return max(max(lo[i]-v[i],v[i]-hi[i],0) for i in range(4))
# Phản ví dụ của review r3: 20 primitive đen alpha 0,09/255, o = 0,99, nền trong suốt.
a=0.09/255; prims=[(0,0,0,a)]*20
lo,hi=interval(prims,0.99,(0,0,0,0)); idl=ideal(prims,0.99,(0,0,0,0))
print("phản ví dụ k=20: khoảng",lo,hi,"lý tưởng",idl,"ngoài",outside(lo,hi,idl),
      "; alpha lý tưởng trước làm tròn",round(255*0.99*(1-(1-a)**20),3))
# Tìm kiếm đối nghịch theo số lần ghi k: alpha và màu đặt sát ngưỡng làm tròn bắt buộc (phần lẻ < 0,5 − EPS).
def adv_prim(rng):
    if rng.random()<0.5:
        a=(rng.randrange(0,255)+rng.choice([0.01,0.05,0.09,0.099,0.901,0.95,0.99]))/255
    else: a=rng.random()
    a=min(a,1.0)
    c=[dec(min((rng.randrange(0,255)+rng.choice([0.05,0.09,0.95,0.5,rng.random()]))/255,1)) for _ in range(3)]
    return (c[0]*a,c[1]*a,c[2]*a,a)
rng=random.Random(20261221); worst={}
for k in (1,2,3,4,6,10,20):
    w=0; cases=4000 if k<=3 else 1500
    for _ in range(cases):
        prims=[adv_prim(rng) for _ in range(k)]
        if k>=4 and rng.random()<0.5: prims=[prims[0]]*k     # cùng một lá lặp k lần (như phản ví dụ)
        o=rng.choice([rng.random(),0.99,1.0,0.5])
        ba=rng.choice([0,1.0,rng.random()]); bg=tuple(rng.random()*ba for _ in range(3))+(ba,)
        lo,hi=interval(prims,o,bg); w=max(w,outside(lo,hi,ideal(prims,o,bg)))
    worst[k]=(w,cases)
print("ngoài [lo, hi] lớn nhất theo k (đối nghịch):",worst)
```

Kết quả (`(khoảng cách lớn nhất, số ca)` theo `k`):

```
phản ví dụ k=20: khoảng [0, 0, 0, 0] [0, 0, 0, 0] lý tưởng [0, 0, 0, 2] ngoài 2 ; alpha lý tưởng trước làm tròn 1.776
ngoài [lo, hi] lớn nhất theo k (đối nghịch): {1: (1, 4000), 2: (1, 4000), 3: (1, 4000), 4: (1, 1500), 6: (1, 1500), 10: (1, 1500), 20: (1, 1500)}
```

Tìm kiếm ngẫu nhiên không gặp lại khoảng cách 2 ở `k = 20` (phản ví dụ cần cùng một lá rất nhạt lặp lại với phần lẻ
nằm đúng trong vùng bị ép). fix3 coi kết quả này là bằng chứng cho miền `k ≤ 3`: **sai** (layerplan-fix4, review r4).
Bộ sinh ở trên hiếm khi cho cùng lúc màu nội dung gần 0, alpha gần 1 với phần lẻ bị ép, `o` sát 1 (khác 1) và nền sáng,
tức đúng chỗ độ dốc 12,92 của nhánh tuyến tính sRGB khuếch đại sai số alpha; A.10 có phản ví dụ `k = 1` kiểm chính xác.
Khối này giữ lại làm số đo (ĐO-L3), không làm bằng chứng cho cổng nào. Mô hình lịch sử: chạy với `EPS = 0,4` cố định
(`EPS_Q_HIST`, 6.1) kể cả khi b1 hiệu chỉnh `EPS_Q` khác; số ở đây không chạy lại khi `EPS_Q` đổi (layerplan-fix5).

### A.7 Bảng D-L: vét cạn và so với cài đặt thủ tục (3.4)

`PYTHONIOENCODING=utf-8 python decide.py`, Python 3.10, seed 20261220, chạy dưới 2 giây. Phần 1 vét cạn mọi tổ hợp của
12 đầu vào (gồm hai đầu vào chỉ đổi bộ đếm phụ: ô rảnh, tràn lần hai) và khẳng định đúng một dòng khớp. Phần 2 sinh hình
học ngẫu nhiên (hộp nguyên trên lưới 16 × 16: `S`, `K`, `E_p`, `E_t`, mực, ngân sách hai lần kiểm), tính đầu vào bool
từ hình học, so dòng của bảng với một cài đặt thủ tục đi thẳng trên hình học (cùng thứ tự với 3.6), và với văn xuôi r2
nguyên văn (`fixed=False`):

```python
import itertools, random
# Bảng quyết định D-L (3.4). Đầu vào trừu tượng (bool) và đầu ra (kết cục, số lần dựng, target).
O = ("0", "mid", "1")            # o == 0, 0 < o < 1, o == 1
SH = ("none", "grid", "other")   # không hình; rect bán kính 0 trùng lưới; hình khác
KEYS = ("o", "sh", "skd", "vp", "txt", "vt", "ie", "isub", "pre", "fin", "free", "ov2")
def valid(c):
    if not c["txt"] and c["vt"]: return False          # không chữ thì E_t rỗng
    if not c["skd"] and (c["vp"] or c["vt"]): return False  # SKD rỗng thì mọi giao rỗng
    v = c["vp"] or c["vt"]
    if c["ie"] and not c["isub"]: return False         # I rỗng thì I ⊆ V
    if not v and not c["ie"] and c["isub"]: return False  # V rỗng, I khác rỗng thì I ⊄ V
    if not c["txt"] and not c["ie"] and not c["vp"]: return False  # không chữ: I ⊆ V_p (E_p bảo thủ)
    if not c["txt"] and not c["isub"]: return False    # không chữ: I ⊆ V_p ⊆ V
    return True
def flat(c): return c["o"] == "1" and c["sh"] in ("none", "grid")
def v(c): return c["vp"] or c["vt"]
need = lambda c: c["o"] != "0" and c["skd"] and (c["vp"] or c["txt"]) and not flat(c)
pre_pass = lambda c: (not v(c)) or c["pre"]
# (mã dòng, điều kiện, kết cục, số lần dựng, target)
ROWS = [
 ("L1", lambda c: c["o"] == "0", "cull", 0, None),
 ("L2", lambda c: c["o"] != "0" and not c["skd"], "cull", 0, None),
 ("L3", lambda c: c["o"] != "0" and c["skd"] and not c["vp"] and not c["txt"], "cull", 0, None),
 ("L4", lambda c: c["o"] != "0" and c["skd"] and (c["vp"] or c["txt"]) and flat(c), "flatten", 1, None),
 ("L5", lambda c: need(c) and v(c) and not c["pre"], "fallback", 1, None),
 ("L6", lambda c: need(c) and pre_pass(c) and c["ie"], "cull", 1, None),
 ("L7", lambda c: need(c) and pre_pass(c) and not c["ie"] and c["isub"] and c["fin"], "acquire", 1, "V"),
 ("L8", lambda c: need(c) and pre_pass(c) and not c["ie"] and c["isub"] and not c["fin"], "fallback", 1, None),
 ("L9", lambda c: need(c) and pre_pass(c) and not c["ie"] and not c["isub"] and c["fin"], "acquire", 2, "V'"),
 ("L10", lambda c: need(c) and pre_pass(c) and not c["ie"] and not c["isub"] and not c["fin"], "fallback", 2, None),
]
def table(c):
    hits = [r for r in ROWS if r[1](c)]
    assert len(hits) == 1, (c, [h[0] for h in hits])
    return hits[0]
# 1) Vét cạn: mọi tổ hợp hợp lệ khớp đúng một dòng; mọi dòng có tổ hợp.
combos = []
for vals in itertools.product(O, SH, *[(False, True)] * 10):
    c = dict(zip(KEYS, vals))
    if valid(c): combos.append(c)
used = {}
for c in combos: used[table(c)[0]] = used.get(table(c)[0], 0) + 1
print("tổ hợp thô", 3 * 3 * 2 ** 10, "hợp lệ", len(combos), "; mỗi tổ hợp đúng 1 dòng; tổ hợp theo dòng", used)
assert set(used) == {r[0] for r in ROWS}
raw = [dict(zip(KEYS, vals)) for vals in itertools.product(O, SH, *[(False, True)] * 10)]
for c in raw: table(c)                               # kể cả tổ hợp vi phạm ràng buộc: vẫn đúng một dòng
print("tổ hợp thô cũng khớp đúng 1 dòng:", len(raw))
# 2) Cài đặt thứ hai, thủ tục, theo hình học (hộp nguyên), viết theo văn xuôi 3.4/3.6 với hai sửa tối thiểu.
def inter(a, b):
    if a is None or b is None: return None
    r = (max(a[0], b[0]), max(a[1], b[1]), min(a[2], b[2]), min(a[3], b[3]))
    return r if r[0] < r[2] and r[1] < r[3] else None
def union(a, b):
    if a is None: return b
    if b is None: return a
    return (min(a[0], b[0]), min(a[1], b[1]), max(a[2], b[2]), max(a[3], b[3]))
def sub(a, b): return a is None or (b is not None and b[0] <= a[0] and b[1] <= a[1] and a[2] <= b[2] and a[3] <= b[3])
area = lambda r: 0 if r is None else (r[2] - r[0]) * (r[3] - r[1])
def proc(L, fixed=True):
    """Trả (kết cục, số lần dựng, target). fixed=False: văn xuôi cũ nguyên văn (bước 3 trước bước 4, không kiểm I = ∅)."""
    if L["o"] == "0": return ("cull", 0, None)
    SKD = inter(inter(L["S"], L["K"]), L["D"])
    if SKD is None: return ("cull", 0, None)
    Vp, Vt = inter(L["Ep"], SKD), inter(L["Et"], SKD)
    if Vp is None and not L["txt"]: return ("cull", 0, None)
    flatten = L["o"] == "1" and L["sh"] in ("none", "grid")
    # Sửa: V = hộp bao(V_p ∪ V_t); văn xuôi r2 lấy (E_p ∪ E_t) ∩ SKD, hộp bao của hợp có thể khác rỗng ở khe giữa.
    V = union(Vp, Vt) if fixed else inter(union(L["Ep"], L["Et"]), SKD)
    I = inter(L["ink"], SKD)
    if fixed and flatten: return ("flatten", 1, None)
    if not fixed:
        # văn xuôi r2: bước 3 (V rỗng mà có chữ: dựng, I rỗng ⇒ cull, khác ⇒ dựng lại) chạy trước bước 4.
        if V is None:
            if I is None: return ("cull", 1, None)
            Vn = inter(union(V, I), SKD)
            return ("acquire", 2, Vn) if area(Vn) <= L["cap_fin"] else ("fallback", 2, None)
        if flatten: return ("flatten", 1, None)
    if V is not None and area(V) > L["cap_pre"]: return ("fallback", 1, None)
    if fixed and I is None: return ("cull", 1, None)
    if sub(I, V):
        return ("acquire", 1, V) if area(V) <= L["cap_fin"] else ("fallback", 1, None)
    Vn = inter(union(V, I), SKD)
    return ("acquire", 2, Vn) if area(Vn) <= L["cap_fin"] else ("fallback", 2, None)
def rbox(rng, p_none=0.15):
    if rng.random() < p_none: return None
    x0, y0 = rng.randrange(0, 15), rng.randrange(0, 15)
    return (x0, y0, rng.randrange(x0 + 1, 17), rng.randrange(y0 + 1, 17))
def subbox(rng, b):
    if b is None or rng.random() < 0.2: return None
    x0 = rng.randrange(b[0], b[2]); y0 = rng.randrange(b[1], b[3])
    return (x0, y0, rng.randrange(x0 + 1, b[2] + 1), rng.randrange(y0 + 1, b[3] + 1))
def gen(rng):
    txt = rng.random() < 0.5
    Ep = rbox(rng, 0.25)
    Et = rbox(rng, 0.1) if txt else None
    ink = subbox(rng, Ep)                       # mực của lá đã chứng minh nằm trong E_p
    if txt: ink = union(ink, rbox(rng, 0.2))    # mực chữ có thể ra ngoài ước lượng E_t
    sh = rng.choice(SH)
    L = dict(o=rng.choices(O, (1, 6, 3))[0], sh=sh, S=(rbox(rng, 0.1) if sh != "none" else (-99, -99, 99, 99)),
             K=rbox(rng, 0.1), D=(0, 0, 16, 16), Ep=Ep, Et=Et, ink=ink, txt=txt)
    if L["S"] is None: L["S"] = (3, 3, 3, 3)    # hình suy biến: hộp rỗng
    L["S"] = L["S"] if L["S"][0] < L["S"][2] else None
    cap = rng.choice([0, 4, 16, 64, 1000]); L["cap_pre"] = cap; L["cap_fin"] = cap - rng.choice([0, 0, 2, 8, 64])
    return L
def abstract(L):
    SKD = inter(inter(L["S"], L["K"]), L["D"])
    Vp, Vt = inter(L["Ep"], SKD), inter(L["Et"], SKD)
    V = union(Vp, Vt); I = inter(L["ink"], SKD)
    Vn = inter(union(V, I), SKD)
    fin_box = V if sub(I, V) else Vn
    return dict(o=L["o"], sh=L["sh"], skd=SKD is not None, vp=Vp is not None, txt=L["txt"], vt=Vt is not None,
                ie=I is None, isub=sub(I, V), pre=(V is None or area(V) <= L["cap_pre"]),
                fin=area(fin_box) <= L["cap_fin"], free=False, ov2=False), V, Vn
rng = random.Random(20261220); N = 100000; diff_fixed = 0; diff_old = {}; rows_hit = {}
for _ in range(N):
    L = gen(rng)
    c, V, Vn = abstract(L)
    assert valid(c), c
    code, _, out, builds, tgt = table(c)
    rows_hit[code] = rows_hit.get(code, 0) + 1
    exp = (out, builds, {"V": V, "V'": Vn, None: None}[tgt])
    if proc(L) != exp: diff_fixed += 1
    o = proc(L, fixed=False)
    if o != exp:
        k = (code, o[0], out); diff_old[k] = diff_old.get(k, 0) + 1
print("ca ngẫu nhiên", N, "; lệch với cài đặt thủ tục (đã sửa):", diff_fixed, "; dòng gặp", dict(sorted(rows_hit.items())))
print("lệch với văn xuôi r2 nguyên văn (dòng, văn xuôi cũ, bảng): số ca", dict(sorted(diff_old.items())))
```

Kết quả:

```
tổ hợp thô 9216 hợp lệ 2448 ; mỗi tổ hợp đúng 1 dòng; tổ hợp theo dòng {'L1': 816, 'L2': 288, 'L3': 96, 'L10': 80, 'L9': 80, 'L6': 192, 'L5': 352, 'L8': 64, 'L7': 64, 'L4': 416}
tổ hợp thô cũng khớp đúng 1 dòng: 9216
ca ngẫu nhiên 100000 ; lệch với cài đặt thủ tục (đã sửa): 0 ; dòng gặp {'L1': 10169, 'L10': 1626, 'L2': 46493, 'L3': 16620, 'L4': 7411, 'L5': 3367, 'L6': 10302, 'L7': 1404, 'L8': 318, 'L9': 2290}
lệch với văn xuôi r2 nguyên văn (dòng, văn xuôi cũ, bảng): số ca {('L10', 'fallback', 'fallback'): 487, ('L4', 'acquire', 'flatten'): 381, ('L4', 'cull', 'flatten'): 1974, ('L4', 'fallback', 'flatten'): 345, ('L6', 'acquire', 'cull'): 3567, ('L6', 'fallback', 'cull'): 1306, ('L7', 'acquire', 'acquire'): 74, ('L7', 'fallback', 'acquire'): 11, ('L9', 'acquire', 'acquire'): 606, ('L9', 'fallback', 'acquire'): 45}
```

### A.8 Bảng R-L: chuỗi sự kiện ngẫu nhiên và các ca cố định (3.12)

`PYTHONIOENCODING=utf-8 python retry.py`, Python 3.10, seed 20261220, khoảng 1 phút (chạy lại ở layerplan-fix5).
`do_plan`/`do_result` là bảng R-L (mỗi bước khẳng định đúng một dòng khớp); `Prose` là cài đặt thứ hai viết theo văn
xuôi r2 có sửa tối thiểu, so trạng thái sau mỗi sự kiện; `Old` là văn xuôi r2 nguyên văn. `run_seq` kiểm bất biến 1–6 sau **mọi** sự kiện (khung, E1, E2, E4;
E3 nằm trong khung) và đặt lại bộ đếm theo đợt ở K1 và E4 (layerplan-fix4: bản fix3 `continue` trước khối `assert` ở E1,
E2, mất device, chỉ kiểm sau khung, không đặt lại bộ đếm đợt khi mất device, và không kiểm vế P2 của bất biến 5; chú
thích E3/E4 trong mã bị đảo so với bảng). Phần cuối in thời điểm cho các test của 3.12 và I-L10; `drive` là vòng lặp
chỉ sinh khung ở hạn `wake()` hoặc khi được xin (E1, khung của ứng dụng), không có khung thường.
layerplan-fix5 (review r5): bất biến 4 (hai lần thử cách nhau ≥ 0,5 s) là `assert` sau mỗi lần thử, không còn chỉ đếm
rồi in; bộ đếm theo đợt được kiểm (`ep_ok`, bất biến 5 và 6) **trước** khi xoá ở K1 và E4 (`end_ep`), số đợt đóng in ra;
dòng tổng kết chỉ in sau mọi `assert`; mọi ca cố định `assert` giá trị mong đợi trước khi in; thêm hai ca đợt đóng bằng
P1/P2 thành công đúng ở lần thử cuối của pha (`episode_ends`, ảnh chụp bộ đợt lúc kiểm). Số của chuỗi ngẫu nhiên không
đổi so với fix4:

```python
import random
# Lịch thử lại 3.12 (bảng R-L). Thời gian ms nguyên. Trạng thái (n, d, seen, gs, last, R).
N, TMIN, SEEN_MAX, INF = 6, 500, 64, float("inf")
T = lambda k: min(500 * 2 ** (k - 1), 8000)
def fresh(g=0): return dict(n=0, d=None, seen=frozenset(), gs=g, last=None, R=frozenset())
# Bảng: mỗi dòng (mã, sự kiện, điều kiện(s, ev), hành động(s, ev) -> (s', kind)).
def plan_kind(s, t, g):
    p1 = s["d"] is not None and t >= s["d"]
    pend = bool(s["seen"]) and g != s["gs"]
    spaced = s["last"] is None or t >= s["last"] + TMIN
    return [("P1", p1), ("P2", not p1 and pend and spaced), ("P3", not p1 and pend and not spaced),
            ("P4", not p1 and not pend)]
def do_plan(s, t, g):
    rows = [r for r, ok in plan_kind(s, t, g) if ok]
    assert len(rows) == 1, rows
    r = rows[0]; s = dict(s)
    if r == "P1": s["last"], s["gs"], kind = t, g, "hạn"
    elif r == "P2": s["last"], s["gs"], kind = t, g, "gen"
    elif r == "P3": kind = "thường"
    else: s["gs"], kind = g, "thường"
    return s, kind, r
def result_rows(s, kind, Rn):
    new = Rn - s["seen"]
    k2 = bool(Rn) and bool(new) and len(s["seen"]) < SEEN_MAX
    return [("K1", not Rn), ("K2", k2), ("K3", bool(Rn) and not k2 and kind == "hạn"),
            ("K4", bool(Rn) and not k2 and kind == "gen"), ("K5", bool(Rn) and not k2 and kind == "thường")]
def do_result(s, t, g, kind, Rn):
    rows = [r for r, ok in result_rows(s, kind, Rn) if ok]
    assert len(rows) == 1, rows
    r = rows[0]; s2last = s["last"]; s = dict(s); s["R"] = Rn
    if r == "K1": s.update(fresh(g)); s["last"] = s2last  # `last` giữ qua đợt: khoảng 0,5 s là toàn cục
    elif r == "K2":
        room = SEEN_MAX - len(s["seen"])
        s["seen"] = s["seen"] | frozenset(sorted(Rn - s["seen"])[:room])
        s["n"] = 0
        dc = s["d"] if (s["d"] is not None and s["d"] > t) else INF
        d = min(dc, t + T(1))
        if s["last"] is not None: d = max(d, s["last"] + TMIN)
        s["d"] = d
    elif r == "K3":
        s["n"] += 1; s["d"] = t + T(s["n"] + 1) if s["n"] < N else None
    elif r == "K4":
        s["d"] = None if s["d"] is None else max(s["d"], t + TMIN)
    return s, r
def wake(s, g):
    w = [s["d"]] if s["d"] is not None else []
    if s["seen"] and g != s["gs"] and s["last"] is not None: w.append(s["last"] + TMIN)
    return min(w) if w else None
# Cài đặt thứ hai: viết lại theo văn xuôi 3.12 r2 (quy tắc 1–4, đoạn "đến hạn (a)"), sửa tối thiểu:
# danh tính = LayerOrdinal (3.12), max với None = None, khoảng 0,5 s cho lần thử (a), seen chặn 64, khung không kết quả = R.
class Prose:
    def __init__(self): self.n, self.d, self.seen, self.gs, self.last, self.R = 0, None, set(), 0, None, set()
    def frame(self, t, g, Rn):
        due = self.d is not None and t >= self.d
        gen = (not due) and len(self.seen) > 0 and g != self.gs and (self.last is None or t - self.last >= TMIN)
        if due or gen: self.last = t
        if due or gen or not self.seen or g == self.gs: self.gs = g
        if Rn is None: Rn = set(self.R)            # khung không có kết quả: coi như tập trước
        self.R = set(Rn)
        if not Rn:                                  # quy tắc 1
            self.n, self.d, self.seen, self.gs = 0, None, set(), g; return
        fresh_ids = sorted(set(Rn) - self.seen)
        if fresh_ids and len(self.seen) < SEEN_MAX:  # quy tắc 2
            self.seen |= set(fresh_ids[:SEEN_MAX - len(self.seen)])
            old = self.d if (self.d is not None and self.d > t) else None
            cand = t + T(1) if old is None else min(old, t + T(1))
            self.d = cand if self.last is None else max(cand, self.last + TMIN)
            self.n = 0; return
        if due:                                     # quy tắc 3
            self.n += 1
            self.d = None if self.n == N else t + T(self.n + 1); return
        if gen and self.d is not None:              # (a): thất bại thì d = max(d, t + T(1))
            self.d = max(self.d, t + TMIN)
    def lost(self, g): last = self.last; self.__init__(); self.gs = g; self.last = last
def state_of(p): return (p.n, p.d, frozenset(p.seen), p.gs, p.last, frozenset(p.R))
def tup(s): return (s["n"], s["d"], s["seen"], s["gs"], s["last"], s["R"])
# Văn xuôi r2 nguyên văn: danh tính (chỉ số, biên), max(None, x) = x, không khoảng cho (a), seen không chặn.
class Old:
    def __init__(self): self.n, self.d, self.seen, self.gs = 0, None, set(), 0
    def frame(self, t, g, Rn):
        due = self.d is not None and t >= self.d
        gen = g != self.gs; self.gs = g
        if not Rn: self.n, self.d, self.seen = 0, None, set(); return
        if set(Rn) - self.seen:
            self.seen |= set(Rn); dc = self.d if (self.d is not None and self.d > t) else INF
            self.d = min(dc, t + T(1)); self.n = 0; return
        if due:
            self.n += 1; self.d = t + T(self.n + 1) if self.n < N else None; return
        if gen: self.d = t + TMIN if self.d is None else max(self.d, t + TMIN)
def ep_ok(ep):                                    # bất biến 5 trên bộ đếm của một đợt
    return ep["res"] <= SEEN_MAX and ep["dl"] <= (N + 1) * ep["res"] + N and ep["p2"] <= ep["gch"]
def run_seq(rng, L):
    s, p, o, g, t = fresh(), Prose(), Old(), 0, 0
    stats = dict(att=0, dl=0, gen=0, resets=0, gch=0, old_out=0, maxseen=0, old_seen=0,
                 checks=0, ep_end=0, ev_e1=0, ev_e2=0, ev_e3=0, ev_e4=0, frames=0)
    last_att, ids_pool, t_frame = None, rng.choice([4, 8, 80]), None
    ep = dict(dl=0, res=0, p2=0, gch=0)          # bộ đếm theo đợt (bất biến 5): đặt lại ở K1 và E4
    moving = rng.random() < 0.3
    def end_ep():                                 # đợt kết thúc (K1, E4): kiểm bộ đếm của đợt TRƯỚC khi xoá (fix5)
        assert ep_ok(ep), ep
        stats["ep_end"] += 1
        for k in ep: ep[k] = 0
    def check():                                  # bất biến 1-5, chạy sau MỌI sự kiện (6: assert trong do_plan/do_result)
        stats["checks"] += 1
        assert s["n"] <= N and (s["d"] is None or s["n"] < N), s
        assert len(s["seen"]) <= SEEN_MAX
        assert s["seen"] or (s["n"] == 0 and s["d"] is None), s
        assert s["d"] is None or t_frame is None or s["d"] > t_frame, (s, t_frame)
        assert s["d"] is None or s["last"] is None or s["d"] >= s["last"] + TMIN, s
        assert ep_ok(ep), ep
        assert state_of(p) == tup(s), (state_of(p), tup(s))
    for step in range(L):
        r = rng.random()
        if r < 0.05:                                                           # E1 set_budget
            g += 1; stats["gch"] += 1; stats["ev_e1"] += 1
            if s["seen"]: ep["gch"] += 1
            check(); continue
        if r < 0.06:                                                           # E4 mất device
            s = dict(fresh(g), last=s["last"]); p.lost(g); o.__init__(); o.gs = g
            end_ep()
            stats["ev_e4"] += 1; check(); continue
        w = wake(s, g)
        jump = rng.random()
        if w is not None and jump < 0.3: t = max(t, w + rng.choice([-1, 0, 0, 1, 7]))
        elif jump < 0.8: t += rng.choice([16, 17, 33])
        else: t += rng.choice([1, 250, 499, 500, 5000, 30000])
        if rng.random() < 0.1: stats["ev_e2"] += 1; check(); continue        # E2 đồng hồ tiến, không khung
        stats["frames"] += 1
        s2, kind, prow = do_plan(s, t, g)
        if kind != "thường":
            stats["att"] += 1; stats["dl" if kind == "hạn" else "gen"] += 1
            if kind == "hạn": ep["dl"] += 1
            else: ep["p2"] += 1
            assert last_att is None or t - last_att >= TMIN, (t, last_att)   # bất biến 4 (fix5: assert)
            last_att = t
        q = rng.random()
        if q < 0.08: Rn = None; stats["ev_e3"] += 1                         # E3 khung không có kết quả
        elif q < 0.3: Rn = frozenset()
        elif q < 0.6 and s["R"]: Rn = s["R"]
        else: Rn = frozenset(rng.sample(range(ids_pool), rng.randint(1, min(ids_pool, 12))))
        Rv = s2["R"] if Rn is None else Rn
        s3, krow = do_result(s2, t, g, kind, Rv)
        if krow == "K2": stats["resets"] += 1; ep["res"] += 1
        if krow == "K1": end_ep()                 # khung vừa đóng đợt đã cộng vào ep: kiểm rồi mới xoá
        s, t_frame = s3, t
        stats["maxseen"] = max(stats["maxseen"], len(s["seen"]))
        p.frame(t, g, None if Rn is None else set(Rn))
        check()
        # bản cũ: danh tính gồm biên; lớp di chuyển ⇒ biên mới mỗi khung
        Ro = set() if Rv == frozenset() else {(i, (t if moving else 0)) for i in Rv}
        o.frame(t, g, Ro)
        if o.n > N or (o.n == N and o.d is not None): stats["old_out"] += 1
        stats["old_seen"] = max(stats["old_seen"], len(o.seen))
    return stats
rng = random.Random(20261220); S = 100000; agg = {}
for i in range(S):
    st = run_seq(rng, rng.randint(20, 80))
    for k, v in st.items(): agg[k] = max(agg.get(k, 0), v) if k in ("maxseen", "old_seen") else agg.get(k, 0) + v
# Tới đây mọi assert của 100.000 chuỗi đã chạy (bất biến 1-6, bất biến 4 ở mỗi lần thử, bất biến 5 trước mỗi lần xoá
# bộ đếm đợt, lệch cài đặt thứ hai); chỉ in kết luận sau đó.
assert agg["maxseen"] <= SEEN_MAX and agg["ep_end"] > 0
print("chuỗi", S, "; khung", agg["frames"], "; E1", agg["ev_e1"], "E2", agg["ev_e2"], "E3", agg["ev_e3"], "E4", agg["ev_e4"],
      "; lần kiểm bất biến", agg["checks"], "; đợt đóng (kiểm trước khi xoá)", agg["ep_end"], "; vi phạm bất biến 1-6: 0 (assert)")
print("tổng lần thử", agg["att"], "(hạn", agg["dl"], ", (a)", agg["gen"], "); khoảng 0,5 s giữa hai lần thử: assert",
      "; |seen| lớn nhất", agg["maxseen"], "; lệch cài đặt thứ hai: 0 (assert)")
print("văn xuôi r2 nguyên văn: số bước có trạng thái ngoài bảng (n > 6 hoặc n = 6 có hạn):", agg["old_out"],
      "; |seen| lớn nhất", agg["old_seen"])
# Ca cố định cho test của kế hoạch.
def scenario(events, g0=0):
    s, g, out = fresh(g0), g0, []
    for ev in events:
        if ev[0] == "budget": g += 1; continue
        _, t, Rn = ev
        s2, kind, _ = do_plan(s, t, g)
        if kind != "thường": out.append((t, kind))
        s, _ = do_result(s2, t, g, kind, s2["R"] if Rn is None else frozenset(Rn))
    return out, s
A = {0}
def steps(R_of_t, t_end, dt, extra=()):
    ev = [("f", t, R_of_t(t)) for t in range(0, t_end + 1, dt)]
    return sorted(ev + list(extra), key=lambda e: (e[1] if e[0] == "f" else e[1], 0 if e[0] == "budget" else 1))
# I-L10: thời điểm theo hạn (đồng hồ nhảy đúng hạn)
def jump_hits(R=lambda t: A):
    s, g, out, t = fresh(), 0, [], 0
    s, _ = do_result(do_plan(s, 0, g)[0], 0, g, "thường", frozenset(R(0)))
    while s["d"] is not None:
        t = s["d"]; s2, kind, _ = do_plan(s, t, g); out.append(t); s, _ = do_result(s2, t, g, kind, frozenset(R(t)))
    return out, s
HITS = [500, 1500, 3500, 7500, 15500, 23500]
assert jump_hits()[0] == HITS; print("nhảy đúng hạn:", jump_hits()[0])
EXP = {10: HITS, 16: [512, 1520, 3520, 7520, 15520, 23520], 17: [510, 1513, 3519, 7531, 15538, 23545]}
for dt in (10, 16, 17):
    out, _ = scenario([("f", t, A) for t in range(0, 60001, dt)])
    assert [t for t, _ in out] == EXP[dt]; print("bước", dt, "ms:", [t for t, _ in out])
# Sau khi hết lượt: set_budget ở 60.000 và 60.200, khung mỗi 10 ms tới 120.000
ev = [("f", t, A) for t in range(0, 60000, 10)] + [("budget", 0, None), ("f", 60000, A)] + \
     [("f", t, A) for t in range(60010, 60200, 10)] + [("budget", 0, None)] + [("f", t, A) for t in range(60200, 120001, 10)]
out, s = scenario(ev)
assert out == [(t, "hạn") for t in HITS] + [(60000, "gen"), (60500, "gen")] and (s["n"], s["d"]) == (6, None)
print("sau khi hết lượt + set_budget 60.000, 60.200:", out, "; n", s["n"], "d", s["d"])
# Lớp di chuyển (danh tính 0 không đổi), khung 16 ms
out, s = scenario([("f", t, A) for t in range(0, 60001, 16)])
assert [t for t, _ in out] == EXP[16] and len(s["seen"]) == 1
print("lớp di chuyển 16 ms:", [t for t, _ in out], "; |seen|", len(s["seen"]))
# seen bị chặn: khung k có tập {0..k}, 16 ms, 60 s
out, s = scenario([("f", 16 * k, set(range(k + 1))) for k in range(3751)])
ts = [t for t, _ in out]
assert ts == [512, 1024, 2032, 4032, 8032, 16032, 24032] and len(s["seen"]) == 64
print("seen chặn: số lần thử", len(ts), "đầu", ts[:4], "cuối", ts[-3:], "; |seen|", len(s["seen"]),
      "; khoảng nhỏ nhất", min(b - a for a, b in zip(ts, ts[1:])))
# Ba test lịch có sẵn
B = {1}
out, _ = scenario([("f", 0, A), ("f", 500, A), ("f", 1200, A | B), ("f", 1500, B), ("f", 2500, set())])
assert [t for t, _ in out] == [500, 1500, 2500]; print("two_elements_staggered:", [t for t, _ in out])
ev = [("f", 0, A)] + [("f", t, A) for t in (500, 1500, 3500, 7500, 15500, 23500)] + [("f", 30000, A | B), ("f", 30500, A | B), ("f", 31000, A | B)]
out, s = scenario(ev)
assert [t for t, _ in out] == HITS + [30500] and s["d"] == 31500
print("new_element_after_stop:", [t for t, _ in out], "d", s["d"])
s, g, out, cur = fresh(), 0, [], A
s, _ = do_result(do_plan(s, 0, g)[0], 0, g, "thường", frozenset(A))
flip = True
while s["d"] is not None and s["d"] <= 120000:
    t = s["d"]; s2, kind, _ = do_plan(s, t, g); out.append(t)
    cur = (A | B) if flip else A; flip = not flip
    s, _ = do_result(s2, t, g, kind, frozenset(cur))
assert out == [500, 1000, 2000, 4000, 8000, 16000, 24000]; print("oscillating_set_bounded:", out)
# Khung không có kết quả (validation) ở lần thử thứ 2
out, s = scenario([("f", 0, A), ("f", 500, A), ("f", 1500, None), ("f", 1516, A), ("f", 3500, A)])
assert out == [(500, "hạn"), (1500, "hạn"), (3500, "hạn")] and (s["n"], s["d"]) == (3, 7500)
print("validation ở lần thử:", out, "; n", s["n"], "d", s["d"])
# Vòng lặp chỉ sinh khung từ hạn đánh thức (`wake`) hoặc khi được xin (E1, khung của ứng dụng): không có khung thường.
def drive(app, budgets, t_end, wake_fn=wake):
    s, g, frames, att, t = fresh(), 0, [], [], 0
    app, budgets, req = dict(app), sorted(budgets), set()
    while True:
        w = wake_fn(s, g)
        cand = [x for x in list(app) + budgets + list(req) if x >= t] + ([max(w, t)] if w is not None else [])
        if not cand or min(cand) > t_end: break
        t = min(cand)
        if t in budgets: budgets.remove(t); g += 1; req.add(t); continue     # E1: vòng lặp xin một khung
        req.discard(t); Rn = app.pop(t, A)                                  # lỗi kéo dài: tập {A}
        s2, kind, row = do_plan(s, t, g); frames.append(t)
        if kind != "thường": att.append((t, row))
        s, _ = do_result(s2, t, g, kind, frozenset(Rn)); t += 1
    return frames, att, s
def wake_no_tmin(s, g): return s["d"]                     # đột biến PL-55: hạn đánh thức bỏ vế last + T_MIN
fr, at, s = drive({0: A}, [60000, 60200], 120000)
assert fr == [0] + HITS + [60000, 60200, 60500] and [t for t, r in at if r == "P2"] == [60000, 60500]
print("chỉ khung từ wake: khung", fr, "; lần thử", at, "; n", s["n"], "d", s["d"])
fr, at, s = drive({0: A}, [60000, 60200], 120000, wake_no_tmin)
assert 60500 not in fr and [t for t, _ in at][-1] == 60000
print("đột biến PL-55: khung", fr, "; lần thử", [t for t, _ in at])
# Bất biến 5 kiểm bộ đếm của đợt TRƯỚC khi xoá (fix5): đợt đóng bằng lần thử THÀNH CÔNG (K1) vẫn tính lần thử đó.
def episode_ends(events):
    s, g, ep, ends = fresh(), 0, dict(dl=0, res=0, p2=0, gch=0), []
    for ev in events:
        if ev[0] == "budget":
            g += 1
            if s["seen"]: ep["gch"] += 1
            continue
        _, t, Rn = ev
        s2, kind, row = do_plan(s, t, g)
        if row == "P1": ep["dl"] += 1
        elif row == "P2": ep["p2"] += 1
        s, krow = do_result(s2, t, g, kind, frozenset(Rn))
        if krow == "K2": ep["res"] += 1
        if krow == "K1": ends.append((t, row, dict(ep))); ep = dict.fromkeys(ep, 0)
    return ends
p1_last = [("f", 0, A)] + [("f", t, A) for t in HITS[:-1]] + [("f", 23500, set())]
p2_last = [("f", 0, A)] + [("f", t, A) for t in HITS] + [("budget", 0, None), ("f", 60000, set())]
for name, evs, exp in (("P1", p1_last, (23500, "P1", dict(dl=6, res=1, p2=0, gch=0))),
                       ("P2", p2_last, (60000, "P2", dict(dl=6, res=1, p2=1, gch=1)))):
    ends = episode_ends(evs)
    assert ends == [exp], ends
    assert ep_ok(ends[0][2])          # bộ đếm lúc kiểm GỒM lần thử thành công cuối (thứ tự fix4 kiểm toàn 0)
    print("đợt đóng bằng", name, "thành công ở", ends[0][0], ": bộ đếm đợt lúc kiểm", ends[0][2])
```

Kết quả:

```
chuỗi 100000 ; khung 4225638 ; E1 249885 E2 469344 E3 337466 E4 49604 ; lần kiểm bất biến 4994471 ; đợt đóng (kiểm trước khi xoá) 1069155 ; vi phạm bất biến 1-6: 0 (assert)
tổng lần thử 1247927 (hạn 1171321 , (a) 76606 ); khoảng 0,5 s giữa hai lần thử: assert ; |seen| lớn nhất 64 ; lệch cài đặt thứ hai: 0 (assert)
văn xuôi r2 nguyên văn: số bước có trạng thái ngoài bảng (n > 6 hoặc n = 6 có hạn): 1592 ; |seen| lớn nhất 280
nhảy đúng hạn: [500, 1500, 3500, 7500, 15500, 23500]
bước 10 ms: [500, 1500, 3500, 7500, 15500, 23500]
bước 16 ms: [512, 1520, 3520, 7520, 15520, 23520]
bước 17 ms: [510, 1513, 3519, 7531, 15538, 23545]
sau khi hết lượt + set_budget 60.000, 60.200: [(500, 'hạn'), (1500, 'hạn'), (3500, 'hạn'), (7500, 'hạn'), (15500, 'hạn'), (23500, 'hạn'), (60000, 'gen'), (60500, 'gen')] ; n 6 d None
lớp di chuyển 16 ms: [512, 1520, 3520, 7520, 15520, 23520] ; |seen| 1
seen chặn: số lần thử 7 đầu [512, 1024, 2032, 4032] cuối [8032, 16032, 24032] ; |seen| 64 ; khoảng nhỏ nhất 512
two_elements_staggered: [500, 1500, 2500]
new_element_after_stop: [500, 1500, 3500, 7500, 15500, 23500, 30500] d 31500
oscillating_set_bounded: [500, 1000, 2000, 4000, 8000, 16000, 24000]
validation ở lần thử: [(500, 'hạn'), (1500, 'hạn'), (3500, 'hạn')] ; n 3 d 7500
chỉ khung từ wake: khung [0, 500, 1500, 3500, 7500, 15500, 23500, 60000, 60200, 60500] ; lần thử [(500, 'P1'), (1500, 'P1'), (3500, 'P1'), (7500, 'P1'), (15500, 'P1'), (23500, 'P1'), (60000, 'P2'), (60500, 'P2')] ; n 6 d None
đột biến PL-55: khung [0, 500, 1500, 3500, 7500, 15500, 23500, 60000, 60200] ; lần thử [500, 1500, 3500, 7500, 15500, 23500, 60000]
đợt đóng bằng P1 thành công ở 23500 : bộ đếm đợt lúc kiểm {'dl': 6, 'res': 1, 'p2': 0, 'gch': 0}
đợt đóng bằng P2 thành công ở 60000 : bộ đếm đợt lúc kiểm {'dl': 6, 'res': 1, 'p2': 1, 'gch': 1}
```

### A.9 Pixel của golden `layer_shape_*` (6.2)

Nội dung đục mã nguyên ghi vào target một lần (mã nguyên nên không có tập làm tròn), ghép `o · C` lên nền ô, làm tròn một
lần (hàm `enc`, `dec` như A.1):

```python
R=lambda x: math.floor(255*enc(x)+0.5)
g=(40,160,60)
for o in (1.0,0.75):
  for name,B in (("trắng",1.0),("đen",0.0)):
    print(o,name,[R(o*dec(c/255)+(1-o)*B) for c in g],255)
```

Kết quả:

```
1.0 trắng [40, 160, 60] 255
1.0 đen [40, 160, 60] 255
0.75 trắng [141, 190, 145] 255
0.75 đen [34, 140, 52] 255
```

### A.10 Phản ví dụ r4 tính chính xác, số đo ĐO-L3 và G-L3 của mọi golden (6.1)

`PYTHONIOENCODING=utf-8 python gl3.py`, Python 3.10, seed 20261222, dưới 5 giây. Phần (1) tính ca r4 bằng
`fractions.Fraction` (không `float`): mọi giá trị tuyến tính của ca nằm ở nhánh `12,92 · x` của `enc` và mã nền/target là
0 hoặc 255 (`dec(0) = 0`, `dec(1) = 1` chính xác), nên cả phép tính là hữu tỉ; rồi chạy lại cùng ca qua mô hình `float`
nguyên văn của A.1 để chắc rằng test b1 (`f64`) thấy cùng kết quả. Phần (2) là số đo (không cổng): tìm kiếm đối nghịch
quanh cơ chế của 6.1 (alpha gần 1 với phần lẻ bị ép, màu gần 0, `o` sát 1, nền sáng). Phần (3) kiểm G-L3 trên mọi pixel
golden ngoài dải mặt nạ.
layerplan-fix5 (review r5) thêm: (1b) ca `k = 50` suy ra chính xác bằng `Fraction` (kênh alpha tuyến tính, hữu tỉ) và
chạy lại qua mô hình `float`; (1c) ba ca hồi quy với `ε_q = 0,4` và `0,42`: khoảng của cả ba đổi khi `ε_q` tăng, nên
các test hồi quy ghim `EPS_Q_HIST = 0,4` (6.1); (3) viết lại: liệt kê đủ 34 loại pixel của ba họ golden (opacity 3 nền
× 5 loại, lồng 5 + 4 ô phải, hình 10), mỗi loại `assert lý tưởng == lo == hi`, thay cho bản fix4 chỉ in một phần:

```python
import random, math, itertools
from fractions import Fraction as F
# --- Hàm A.1 (float), nguyên văn ---
def enc(x):
    x=min(max(x,0.0),1.0)
    return 12.92*x if x<=0.0031308 else 1.055*x**(1/2.4)-0.055
def dec(v):
    return v/12.92 if v<=0.04045 else ((v+0.055)/1.055)**2.4
EPS=0.4
q_col=lambda x:255*enc(x)
q_a=lambda a:255*min(max(a,0),1)
def rnd_opts(v):
    f=v-math.floor(v)
    if abs(f-0.5)<EPS: return {math.floor(v),math.floor(v)+1}
    return {math.floor(v+0.5)}
def load(c): return tuple(dec(c[i]/255) for i in range(3))+(c[3]/255,)
def over(s,d): return tuple(s[i]+(1-s[3])*d[i] for i in range(4))
def scale(p,o): return tuple(o*c for c in p)
def codes(v): return [q_col(v[0]),q_col(v[1]),q_col(v[2]),q_a(v[3])]
R=lambda v:[math.floor(x+0.5) for x in v]
def interval(prims,o,bg):
    states=[(0,0,0,0)]
    for p in prims:
        new=set()
        for t in states:
            for c in itertools.product(*[rnd_opts(x) for x in codes(over(p,t))]): new.add(load(c))
        states=list(new)
    B=load(R(codes(bg)))
    outs=[codes(over(scale(t,o),B)) for t in states]
    return [min(math.floor(x[i]+0.5) for x in outs) for i in range(4)],[max(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
def ideal(prims,o,bg):
    t=(0,0,0,0)
    for p in prims: t=over(p,t)
    return R(codes(over(scale(t,o),load(R(codes(bg))))))
def outside(lo,hi,v): return max(max(lo[i]-v[i],v[i]-hi[i],0) for i in range(4))
# --- (1) Phản ví dụ r4, chính xác bằng Fraction (mọi giá trị ở nhánh 12,92x; dec(0) = 0, dec(1) = 1 chính xác) ---
TH=F(31308,10**7); FE=F(2,5); H=F(1,2)
def enc_q(x):
    assert 0<=x<=TH; return F(1292,100)*x
def opts_q(v):
    fl=math.floor(v); return {fl,fl+1} if abs(v-fl-H)<FE else {math.floor(v+H)}
a=F(25491,100)/255; o=1-F(35,1000)/255
A=opts_q(255*a)
pre_iv=[255*enc_q(1-o*F(c,255)) for c in A]
pre_id=255*enc_q(1-o*a)
lo=min(math.floor(v+H) for v in pre_iv); hi=max(math.floor(v+H) for v in pre_iv)
print("Fraction: alpha trước làm tròn",255*a,"tập mã",sorted(A),"; RGB khoảng trước làm tròn",[str(v) for v in pre_iv],
      "=> [lo,hi]",[lo,hi],"; lý tưởng",pre_id,"=",float(pre_id),"=>",math.floor(pre_id+H))
# cùng ca qua mô hình float của A.1
af=254.91/255; of=1-0.035/255
print("float A.1: khoảng",interval([(0,0,0,af)],of,(1,1,1,1)),"lý tưởng",ideal([(0,0,0,af)],of,(1,1,1,1)))
# Cơ chế: sai số làm tròn bị ép của alpha lưu (< 0,5 − EPS = 0,1 mã) nhân độ dốc 12,92 của nhánh tuyến tính sRGB
print("cận dưới của độ khuếch đại: 12,92 × 0,1 =",12.92*0.1,"mã trước làm tròn (k = 1)")
# --- (1b) Ca k = 50 (review r5), chính xác bằng Fraction: 50 lá đen alpha 0,09/255, o = 0,99, nền trong suốt.
# Kênh alpha tuyến tính (không enc) nên cả phép tính là hữu tỉ; RGB = 0 ở mọi bước (nội dung đen, nền trong suốt).
a50=F(9,100)/255; o50=F(99,100); st=F(0)
for _ in range(50):
    v=255*(a50+(1-a50)*st/255)                    # alpha trước làm tròn của lần ghi: a + (1 − a)·t
    A50=opts_q(v); assert A50=={0},(v,A50); st=F(0)   # phần lẻ 0,09: |0,09 − 0,5| = 0,41 ≥ ε_q ⇒ chỉ mã 0
lo50=hi50=math.floor(255*o50*st/255+H)
id50=255*o50*(1-(1-a50)**50)
assert (lo50,hi50)==(0,0) and math.floor(id50+H)==4
print("Fraction k=50: alpha mỗi lần ghi",float(255*a50),"tập mã {0}; [lo,hi] alpha",[lo50,hi50],"; lý tưởng",float(id50),"=>",math.floor(id50+H),
      "; lệch",math.floor(id50+H)-hi50)
l,h=interval([(0,0,0,0.09/255)]*50,0.99,(0,0,0,0)); idl=ideal([(0,0,0,0.09/255)]*50,0.99,(0,0,0,0))
assert l==h==[0,0,0,0] and idl==[0,0,0,4]
print("float A.1 k=50: khoảng",(l,h),"lý tưởng",idl)
# --- (1c) Ba ca hồi quy phụ thuộc ε_q: với ε_q = 0,42 (> 0,41) phần lẻ 0,91 và 0,09 vào vùng hoà, khoảng đổi ---
K1=([(0,0,0,254.91/255)],1-0.035/255,(1,1,1,1)); K20=([(0,0,0,0.09/255)]*20,0.99,(0,0,0,0)); K50=([(0,0,0,0.09/255)]*50,0.99,(0,0,0,0))
for e in (0.4,0.42):
    EPS=e
    print("ε_q",e,{n:(interval(*c),ideal(*c)) for n,c in (("k1",K1),("k20",K20),("k50",K50))})
EPS=0.4                                            # (2), (3) chạy với ε_q = 0,4
# --- (2) Số đo (không cổng): độ lệch lý tưởng–khoảng theo k và kênh, tìm kiếm đối nghịch quanh cơ chế trên ---
def adv(rng):
    a=(rng.randrange(200,255)+rng.choice([0.901,0.91,0.95,0.99]))/255 if rng.random()<0.7 else rng.random()
    a=min(a,1.0); c=[rng.choice([0.0,rng.random()*0.003,rng.random()]) for _ in range(3)]
    return (c[0]*a,c[1]*a,c[2]*a,a)
rng=random.Random(20261222); rep={}
for k in (1,2,3):
    m=[0,0]; n=6000
    for _ in range(n):
        prims=[adv(rng) for _ in range(k)]
        o=rng.choice([1-rng.random()*0.001,1-rng.random()*0.05,rng.random()])
        bg=rng.choice([(1,1,1,1),(0.9,0.9,0.9,1),(0,0,0,0)])
        lo_,hi_=interval(prims,o,bg); v=ideal(prims,o,bg)
        col=max(max(lo_[i]-v[i],v[i]-hi_[i],0) for i in range(3)); al=max(lo_[3]-v[3],v[3]-hi_[3],0)
        m=[max(m[0],col),max(m[1],al)]
    rep[k]=(m,n)
print("số đo: lệch lớn nhất [màu, alpha] theo k (đối nghịch):",rep)
# --- (3) G-L3 (golden): MỌI loại pixel của mọi golden ngoài dải mặt nạ, assert lý tưởng = lo = hi ---
ex=lambda k:dec(k/255)
red=(ex(220),ex(40),ex(40),1.0); blue=(ex(30),ex(60),ex(200),1.0); W=(1,1,1,1); BK=(0,0,0,1)
def write(states,p):
    new=set()
    for t in states:
        for c in itertools.product(*[rnd_opts(x) for x in codes(over(p,t))]): new.add(load(c))
    return new
def nested(pp,cp,oc,op,bg):
    cs={(0,0,0,0)}
    for p in cp: cs=write(cs,p)
    ps={(0,0,0,0)}
    for p in pp: ps=write(ps,p)
    ps2=set()
    for t in ps:
        for c in cs: ps2|=write({t},scale(c,oc))
    B=load(R(codes(bg))); outs=[codes(over(scale(t,op),B)) for t in ps2]
    return [min(math.floor(x[i]+0.5) for x in outs) for i in range(4)],[max(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
def nested_ideal(pp,cp,oc,op,bg):
    c=(0,0,0,0)
    for p in cp: c=over(p,c)
    t=(0,0,0,0)
    for p in pp: t=over(p,t)
    t=over(scale(c,oc),t)
    return R(codes(over(scale(t,op),load(R(codes(bg))))))
def direct(prims,bg):                              # làm phẳng: lá ghi thẳng vào đích; lần ghi cuối làm tròn đúng
    st={load(R(codes(bg)))}
    for p in prims[:-1]: st=write(st,p)
    outs=[codes(over(prims[-1],t)) for t in st] if prims else [codes(t) for t in st]
    return [min(math.floor(x[i]+0.5) for x in outs) for i in range(4)],[max(math.floor(x[i]+0.5) for x in outs) for i in range(4)]
def direct_ideal(prims,bg):
    t=load(R(codes(bg)))
    for p in prims: t=over(p,t)
    return R(codes(t))
untouched=lambda bg:(R(codes(load(R(codes(bg))))),)*2  # ngoài V (lớp không ghi): mã nền
cls=[]
for bn,bg in (("trắng",W),("tối 0,1",(0.1,0.1,0.1,1)),("trong suốt",(0,0,0,0))):   # layer_opacity_1x, _1_5x
    cls.append(("opacity "+bn+" ngoài V",*untouched(bg),R(codes(load(R(codes(bg)))))))
    for pn,pr in (("trong V trống",[]),("chỉ đỏ",[red]),("chỉ xanh",[blue]),("chồng",[red,blue])):
        cls.append(("opacity "+bn+" "+pn,*interval(pr,0.5,bg),ideal(pr,0.5,bg)))
cls.append(("lồng ngoài V",*untouched(W),R(codes(W))))                        # layer_nested_1x, ô trái (0,75/0,75)
for pn,pp,cp in (("trong V trống",[],[]),("chỉ đỏ",[red],[]),("chỉ xanh",[],[blue]),("xanh trên đỏ",[red],[blue])):
    cls.append(("lồng "+pn,*nested(pp,cp,0.75,0.75,W),nested_ideal(pp,cp,0.75,0.75,W)))
for pn,pr in (("nền",[]),("chỉ đỏ",[red]),("chỉ xanh",[blue]),("xanh trên đỏ",[red,blue])):   # ô phải: o = 1, làm phẳng
    cls.append(("lồng ô phải "+pn,*direct(pr,W),direct_ideal(pr,W)))
g=(ex(40),ex(160),ex(60),1.0)                                                  # layer_shape_1x, _2x
for bn,bg in (("trắng",W),("đen",BK)):
    cls.append(("hình nền "+bn,*untouched(bg),R(codes(bg))))
    for ln,o_ in (("trái",1.0),("phải",0.75)):
        for mn,m in (("M=1",1.0),("M=0",0.0)):
            cls.append(("hình "+ln+" "+mn+" trên "+bn,*interval([g],o_*m,bg),ideal([g],o_*m,bg)))
for name,lo_,hi_,idl in cls:
    assert lo_==hi_==idl,(name,lo_,hi_,idl)
    print("G-L3",name,lo_)
print("G-L3: số loại pixel",len(cls),"; mọi loại lý tưởng = lo = hi (assert)")
```

Kết quả:

```
Fraction: alpha trước làm tròn 25491/100 tập mã [255] ; RGB khoảng trước làm tròn ['2261/5000'] => [lo,hi] [0, 0] ; lý tưởng 4037101/2500000 = 1.6148404 => 2
float A.1: khoảng ([0, 0, 0, 255], [0, 0, 0, 255]) lý tưởng [2, 2, 2, 255]
cận dưới của độ khuếch đại: 12,92 × 0,1 = 1.292 mã trước làm tròn (k = 1)
Fraction k=50: alpha mỗi lần ghi 0.09 tập mã {0}; [lo,hi] alpha [0, 0] ; lý tưởng 4.41669399336701 => 4 ; lệch 4
float A.1 k=50: khoảng ([0, 0, 0, 0], [0, 0, 0, 0]) lý tưởng [0, 0, 0, 4]
ε_q 0.4 {'k1': (([0, 0, 0, 255], [0, 0, 0, 255]), [2, 2, 2, 255]), 'k20': (([0, 0, 0, 0], [0, 0, 0, 0]), [0, 0, 0, 2]), 'k50': (([0, 0, 0, 0], [0, 0, 0, 0]), [0, 0, 0, 4])}
ε_q 0.42 {'k1': (([0, 0, 0, 255], [13, 13, 13, 255]), [2, 2, 2, 255]), 'k20': (([0, 0, 0, 0], [0, 0, 0, 20]), [0, 0, 0, 2]), 'k50': (([0, 0, 0, 0], [0, 0, 0, 29]), [0, 0, 0, 4])}
số đo: lệch lớn nhất [màu, alpha] theo k (đối nghịch): {1: ([2, 1], 6000), 2: ([2, 1], 6000), 3: ([1, 1], 6000)}
G-L3 opacity trắng ngoài V [255, 255, 255, 255]
G-L3 opacity trắng trong V trống [255, 255, 255, 255]
G-L3 opacity trắng chỉ đỏ [238, 189, 189, 255]
G-L3 opacity trắng chỉ xanh [189, 191, 230, 255]
G-L3 opacity trắng chồng [189, 191, 230, 255]
G-L3 opacity tối 0,1 ngoài V [89, 89, 89, 255]
G-L3 opacity tối 0,1 trong V trống [89, 89, 89, 255]
G-L3 opacity tối 0,1 chỉ đỏ [171, 70, 70, 255]
G-L3 opacity tối 0,1 chỉ xanh [67, 76, 157, 255]
G-L3 opacity tối 0,1 chồng [67, 76, 157, 255]
G-L3 opacity trong suốt ngoài V [0, 0, 0, 0]
G-L3 opacity trong suốt trong V trống [0, 0, 0, 0]
G-L3 opacity trong suốt chỉ đỏ [161, 26, 26, 128]
G-L3 opacity trong suốt chỉ xanh [19, 41, 146, 128]
G-L3 opacity trong suốt chồng [19, 41, 146, 128]
G-L3 lồng ngoài V [255, 255, 255, 255]
G-L3 lồng trong V trống [255, 255, 255, 255]
G-L3 lồng chỉ đỏ [229, 141, 141, 255]
G-L3 lồng chỉ xanh [178, 181, 226, 255]
G-L3 lồng xanh trên đỏ [168, 144, 200, 255]
G-L3 lồng ô phải nền [255, 255, 255, 255]
G-L3 lồng ô phải chỉ đỏ [220, 40, 40, 255]
G-L3 lồng ô phải chỉ xanh [30, 60, 200, 255]
G-L3 lồng ô phải xanh trên đỏ [30, 60, 200, 255]
G-L3 hình nền trắng [255, 255, 255, 255]
G-L3 hình trái M=1 trên trắng [40, 160, 60, 255]
G-L3 hình trái M=0 trên trắng [255, 255, 255, 255]
G-L3 hình phải M=1 trên trắng [141, 190, 145, 255]
G-L3 hình phải M=0 trên trắng [255, 255, 255, 255]
G-L3 hình nền đen [0, 0, 0, 255]
G-L3 hình trái M=1 trên đen [40, 160, 60, 255]
G-L3 hình trái M=0 trên đen [0, 0, 0, 255]
G-L3 hình phải M=1 trên đen [34, 140, 52, 255]
G-L3 hình phải M=0 trên đen [0, 0, 0, 255]
G-L3: số loại pixel 34 ; mọi loại lý tưởng = lo = hi (assert)
```

Kết luận: phản ví dụ r4 **đúng** (`[lo, hi] = [0, 0]`, lý tưởng `4037101/2500000 = 1,6148404` ⇒ 2, ngoài `[−1, 1]`);
ca `k = 50` lệch 4 mã so với lý tưởng (suy ra từ mô hình, chưa đo GPU), nên lý tưởng `f64` không là tham chiếu ±3 ngoài
pixel golden (C-L10, Q-L11); G-L3 đúng trên đủ 34 loại pixel của ba họ golden (lý tưởng = `lo = hi`, assert).

## Phụ lục B. A/B I-L1 cùng vế bộ đếm (phương pháp A/B được chủ dự án chấp nhận ở I-L1; không commit mã)

Cơ chế dùng từ layerb4-fix1 (ghi chú thực thi 11, Codex layerb4-r7 mục 3). Nó so `origin/main` với nhánh trong cùng một
lần chạy; nó **không** phải baseline b0 lịch sử (số đo lưu trên `main` trước khi WP đổi mã) và không được gọi như vậy.

**Nghiệm thu I-L1 (chủ dự án, 2026-12-21, bình luận PR #199 id 7916550736):** phương pháp A/B được chủ dự án chấp nhận
ở I-L1, thay baseline b0 riêng cho ảnh và bộ đếm tất định, KHÔNG giảm tiêu chí: hai bảng `sha256sum` đầy đủ (170 tệp)
bằng nhau từng byte, gồm 82 ca ảnh/lỗi (bảng 82 dòng giữ hash như mọi lần từ b4), 82 `.stats` và 3 ca biên cache glyph
4.095/4.096/4.097; bộ đếm lớp mới (không có ở `main`) do `layer_counters_zero_without_layers` khẳng định. KHÔNG miễn: CI
(GPU WARP, wasm), các mục khác của b0 (EPS_Q, cỡ, S20), nghiệm thu hiệu năng S20 riêng (Phụ lục C, PM đo; không tuyên bố
đã đo). Đổi đường sản phẩm liên quan sau một lượt A/B thì A/B phải chạy lại trên head sẽ merge (B.4). Không thêm mã sản
phẩm hay mã tạm nào vào cây, không thêm `pub`: bản vá chỉ áp lên hai bản sao dùng một lần.

### B.1 Các bước

1. Hai cây từ `git archive` đầy đủ (không dùng `<commit>:<thư mục con>`, dạng đó cho CRLF trên máy dev): A =
   `origin/main`, B = HEAD của nhánh. Ví dụ trong worktree nhánh: `mkdir -p .ab/a .ab/b && git archive origin/main | tar
   -x -C .ab/a && git archive HEAD | tar -x -C .ab/b`. Thư mục `.ab/` chưa theo dõi: tạo ngay trước lượt chạy và xoá
   ngay sau; không `git add -A` khi nó còn.
2. Chép bản vá thăm dò (B.2, lưu thành `.ab/probe.py`) và kịch bản A/B (B.3, `.ab/ab.sh`).
3. Chạy trên home1 qua `remote-check.sh` (khoá chung, nên có thể chờ): `bash <pm>/tools/remote-check.sh
   <worktree> <tên> "bash .ab/ab.sh" > <tệp log ngoài worktree> 2>&1`. Kịch bản áp bản vá lên từng cây, chạy
   `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab -- --ignored --nocapture
   --test-threads=1` trong cây đó (mỗi cây một thư mục `target` riêng), rồi `sha256sum *` trong `target/tmp/rt1-ab`.
4. Đọc kết quả: mỗi cây `3 passed` (`rt1_ab_images`, `rt1_ab_short_pool_quota`, `rt1_ab_glyph_cap`) và 170 tệp = 82 ca
   ảnh/lỗi + 82 `.stats` + 3 ca `glyph_cap_*` × (ảnh hay lỗi, `.stats`). Đạt khi hai bảng đầy đủ bằng nhau (`cmp`, dòng
   `AB_ALL_EQUAL`), và bảng 82 dòng ảnh/lỗi (bỏ `.stats` và `glyph_cap_*`) có sha256
   `9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906` như mọi lần từ b4 (dòng `TABLE82_a`, `TABLE82_b`).
   Kịch bản in nguyên nội dung `.stats` và tên tệp ảnh/lỗi của ba ca `glyph_cap_*` ở cả hai cây.
5. `.stats`: mỗi dòng `tên=giá trị` theo danh sách cố định = mọi trường công khai của `FrameStats` trừ 8 trường thời gian
   của 6.3, cộng dòng `diagnostics=` (`ResourceStats::diagnostics`): 58 ca của `rt1_ab_images` và 3 ca `glyph_cap_*`
   đọc từ bộ vẽ sau ca (ba ca này thêm `glyph_cache_entries=`); 24 khung của `rt1_ab_short_pool_quota` (sink không có bộ
   vẽ, khung vẽ trong vòng headless) đọc qua `Context::resource_stats` của app ở lần hẹn giờ ngay sau khung, cùng lúc
   đọc `Context::frame_stats` (bản vá v3, layerb4-fix9; bản v1, v2 không có dòng này ở 24 khung đó). Trường mới của WP
   (`layers*`, `pub(crate)`) không nằm trong danh sách: `layer_counters_zero_without_layers` khẳng định chúng.
6. Ca biên cache glyph (fix7, mục 1): khung không lớp có 4.095, 4.096 hay 4.097 khoá glyph rồi đoạn "AB" đã nạp, mỗi ca
   một bộ vẽ và `TextSystem` mới; cùng cảnh với `glyph_cache_cap_without_layers_matches_main` (`tests/budget.rs`), test
   này chạy nguyên văn trên `main` (cách làm ở nhật ký layerb4-fix7).

### B.2 Bản vá thăm dò v3 (`probe.py`, nguyên văn)

Bản v2 (layerb4-fix7) là bản này bỏ ba phần tử đầu của `PATCHES` (dòng `diagnostics=` của 24 khung `short_pool_quota`)
và câu tương ứng trong chuỗi tài liệu; bản v1 (layerb4-fix1) là bản v2 bỏ test `rt1_ab_glyph_cap` ở cuối `TAIL`.

```python
"""Bản vá thăm dò (KHÔNG commit) cho A/B I-L1 vế bộ đếm của WP-LAYER b4, bản 3 (layerb4-fix9).

Bản 2 (layerb4-fix7) = bản 1 (layerb4-fix1) cộng ca biên cache glyph của fix7; bản 3 = bản 2 cộng dòng `diagnostics=`
cho 24 khung của `rt1_ab_short_pool_quota` (đọc qua `Context::resource_stats` của app headless). Áp lên
`crates/macon-engine/tests/offscreen/rt1_ab.rs` của cây <gốc>:
- mỗi ca của hai test `#[ignore]` `rt1_ab_images`, `rt1_ab_short_pool_quota` ghi thêm `<ca>.stats` (dòng `tên=giá trị`
  theo danh sách cố định = mọi trường công khai của `FrameStats` trừ 8 trường thời gian `frame_ns`, `encode_ns`,
  `upload_ns`, `acquire_ns`, `present_ns`, `present_interval_ns`, `gpu`, `gpu_samples_dropped`); ca của
  `rt1_ab_images` ghi thêm dòng `diagnostics=` (`ResourceStats::diagnostics` sau ca, `{:?}`); khung của
  `rt1_ab_short_pool_quota` (sink không có bộ vẽ) ghi thêm dòng `diagnostics=` do app headless đọc qua
  `Context::resource_stats` ở lần hẹn giờ ngay sau khung, cùng lúc đọc `Context::frame_stats` (bản 3);
- test `#[ignore]` mới `rt1_ab_glyph_cap` (fix7): khung KHÔNG lớp ở trần cache glyph, 4.095, 4.096, 4.097 khoá rồi
  đoạn "AB" đã nạp (cảnh của `glyph_cache_cap_without_layers_matches_main`, `tests/budget.rs`), mỗi ca một bộ vẽ và
  `TextSystem` mới; ghi `glyph_cap_<khoá>.<rộng>x<cao>.rgba` hay `.err` và `.stats` (dòng `diagnostics=` cộng
  `glyph_cache_entries=`).
Dùng: python probe.py <gốc cây>
"""
import sys

FIELDS = (
    "frame_attempt_id presented_frame_id outcome level primitives batches passes instance_bytes bytes_uploaded "
    "buffers_created effects_skipped effects_degraded shadows shapes layout_cache_hits gpu_passes_untimed full_redraw "
    "damage_rects damage_px damage_px_merged duplicate_segment_keys render_path direct_reason damage_fraction "
    "scene_target scene_target_bytes targets_created transient_peak_bytes pinned_over_quota_bytes"
).split()

PATCHES = [
    # Bản 3 (layerb4-fix9): chẩn đoán của từng khung `short_pool_quota`.
    (
        "    degraded: u64,\n}\n",
        "    degraded: u64,\n    diags: Vec<String>,\n}\n",
    ),
    (
        "                    measured.degraded = ctx.resource_stats().diagnostics.effects_degraded;\n",
        "                    measured.degraded = ctx.resource_stats().diagnostics.effects_degraded;\n"
        "                    measured.diags.push(format!(\"{:?}\", ctx.resource_stats().diagnostics));\n",
    ),
    (
        "        sink(format!(\"short_pool_quota_f{frame:02}\"), Ok(image), *stats);\n",
        "        let diag = measured.diags[frame as usize - 1].clone();\n"
        "        DIAG.with(|d| *d.borrow_mut() = Some(diag));\n"
        "        sink(format!(\"short_pool_quota_f{frame:02}\"), Ok(image), *stats);\n",
    ),
    (
        "        let result = r.render(list, size, scale, clear, text);\n"
        "        sink(name, result, r.last_frame_stats());\n",
        "        let result = r.render(list, size, scale, clear, text);\n"
        "        DIAG.with(|d| *d.borrow_mut() = Some(format!(\"{:?}\", r.resource_stats().diagnostics)));\n"
        "        sink(name, result, r.last_frame_stats());\n",
    ),
    (
        "    image_cases(Msaa::Off, &mut |name, result, _| record(&name, result));\n",
        "    image_cases(Msaa::Off, &mut |name, result, stats| {\n"
        "        probe_stats(&name, &stats);\n"
        "        record(&name, result)\n"
        "    });\n",
    ),
    (
        "    short_pool_cases(Msaa::Off, &mut |name, result, _| record(&name, result));\n",
        "    short_pool_cases(Msaa::Off, &mut |name, result, stats| {\n"
        "        probe_stats(&name, &stats);\n"
        "        record(&name, result)\n"
        "    });\n",
    ),
]

TAIL = (
    "\nthread_local! {\n"
    "    static DIAG: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };\n"
    "}\n\n"
    "/// Thăm dò (không commit): bộ đếm của ca.\n"
    "fn probe_stats(name: &str, s: &FrameStats) {\n"
    "    let mut out = String::new();\n"
    + "".join(f"    out.push_str(&format!(\"{f}={{:?}}\\n\", s.{f}));\n" for f in FIELDS)
    + "    if let Some(d) = DIAG.with(|d| d.borrow_mut().take()) {\n"
    "        out.push_str(&format!(\"diagnostics={d}\\n\"));\n"
    "    }\n"
    "    std::fs::write(out_dir().join(format!(\"{name}.stats\")), out).expect(\"ghi stats\");\n"
    "}\n"
    "\n"
    "/// Thăm dò (không commit, layerb4-fix7): khung không lớp ở trần cache glyph.\n"
    "#[test]\n"
    "#[ignore = \"thăm dò layerb4-fix7\"]\n"
    "fn rt1_ab_glyph_cap() {\n"
    "    const LETTERS: &str = \"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz\";\n"
    "    for glyphs in [4_095_usize, 4_096, 4_097] {\n"
    "        let mut list = DisplayList::new();\n"
    "        let mut left = glyphs;\n"
    "        let mut size = 6.0;\n"
    "        while left > 0 {\n"
    "            let n = left.min(LETTERS.len());\n"
    "            let style = TextStyle::new(size);\n"
    "            list.push_text(TextPrimitive::new(Point::new(8.0, 6.0), &LETTERS[..n], Color::BLACK, style));\n"
    "            left -= n;\n"
    "            size += 0.0625;\n"
    "        }\n"
    "        let style = TextStyle::new(6.0);\n"
    "        list.push_text(TextPrimitive::new(Point::new(8.0, 28.0), \"AB\", Color::BLACK, style));\n"
    "        let mut text = TextSystem::with_font_data(super::TEST_FONT.to_vec()).expect(\"font\");\n"
    "        let mut r = software(false, Msaa::Off);\n"
    "        let size = Size::new(48.0, 40.0);\n"
    "        let result = r.render(&list, size, 1.0, BACKGROUND, Some(&mut text));\n"
    "        let s = r.resource_stats();\n"
    "        let diag = format!(\"{:?}\\nglyph_cache_entries={}\", s.diagnostics, s.glyph_cache_entries);\n"
    "        DIAG.with(|d| *d.borrow_mut() = Some(diag));\n"
    "        let name = format!(\"glyph_cap_{glyphs}\");\n"
    "        probe_stats(&name, &r.last_frame_stats());\n"
    "        record(&name, result);\n"
    "    }\n"
    "}\n"
)


def main(root):
    path = f"{root}/crates/macon-engine/tests/offscreen/rt1_ab.rs"
    text = open(path, encoding="utf-8").read()
    for old, new in PATCHES:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    open(path, "w", encoding="utf-8", newline="\n").write(text + TAIL)
    print(f"probe applied: {path}")


if __name__ == "__main__":
    main(sys.argv[1])
```

### B.3 Kịch bản A/B (`ab.sh`, nguyên văn)

```bash
#!/bin/bash
# A/B I-L1 (layerb4-fix7, fix9): chạy trong bản sao của remote-check, cây A = .ab/a (origin/main), B = .ab/b (HEAD), mỗi
# cây một thư mục target riêng; bản vá thăm dò v3 (.ab/probe.py) áp lên cả hai.
set -o pipefail
export MACON_REQUIRE_GPU=1
root=$(pwd)
for t in a b; do
  python3 .ab/probe.py .ab/$t || exit 11
  (cd .ab/$t && cargo test -p macon-engine --locked --test offscreen rt1_ab -- --ignored --nocapture --test-threads=1 > "$root/.ab/test_$t.log" 2>&1)
  rc=$?
  echo "TREE_$t test_exit=$rc"
  grep -E "^test |^test result|panicked|FAILED" "$root/.ab/test_$t.log"
  [ $rc -eq 0 ] || { tail -40 "$root/.ab/test_$t.log"; exit 12; }
  (cd .ab/$t/target/tmp/rt1-ab && sha256sum * > "$root/.ab/sha_$t.txt") || exit 13
  echo "TREE_$t files=$(wc -l < .ab/sha_$t.txt)"
done
echo "=== FULL TABLE (images, errors, stats incl. glyph_cap) ==="
if cmp .ab/sha_a.txt .ab/sha_b.txt; then echo "FULL_EQUAL $(wc -l < .ab/sha_a.txt)/$(wc -l < .ab/sha_b.txt)"; else echo FULL_DIFF; diff .ab/sha_a.txt .ab/sha_b.txt; fi
for t in a b; do
  echo "TABLE82_$t lines=$(grep -v -E "\.stats$| glyph_cap_" .ab/sha_$t.txt | wc -l) sha=$(grep -v -E "\.stats$| glyph_cap_" .ab/sha_$t.txt | sha256sum | cut -d" " -f1)"
  echo "STATS82_$t lines=$(grep -E "\.stats$" .ab/sha_$t.txt | grep -v " glyph_cap_" | wc -l)"
done
echo "=== glyph_cap cases ==="
for t in a b; do
  grep " glyph_cap_" .ab/sha_$t.txt | sed "s/^/$t: /"
  for f in .ab/$t/target/tmp/rt1-ab/glyph_cap_*; do
    case $f in *.rgba) echo "$t: $(basename $f) (rgba)";; *) echo "--- $t: $(basename $f)"; cat "$f"; echo;; esac
  done
done
cmp .ab/sha_a.txt .ab/sha_b.txt && echo AB_ALL_EQUAL
```

### B.4 Ghim các lượt A/B và điều kiện chạy lại

Mọi lượt: home1, adapter `llvmpipe (LLVM 15.0.7, 256 bits)` (Mesa, phần mềm; dòng `MEASURED rt1 ab adapter` của test),
`MACON_REQUIRE_GPU=1`, `remote-check.sh` (khoá chung). SHA đầy đủ (40 ký tự) đọc bằng `git rev-parse` từ SHA ngắn ở
nhật ký fix7, fix8.

| Lượt | A = `origin/main` | B | Bản vá | Kết quả | Log, bảng hash |
|---|---|---|---|---|---|
| fix7 | `f619a083974a584bc1eda3732df1f3cdc7c4043b` | `4919a081a0dd62f5141cead17e89ee52688b3042` | v2 | mỗi cây `3 passed`, 170 tệp; `FULL_EQUAL 170/170`, `AB_ALL_EQUAL`; bảng 82 dòng `9a148d92…5b2906` ở A và B; 82 `.stats` bằng nhau; ba ca `glyph_cap_*` A = B | log không lưu trong repo; số ở nhật ký fix7 |
| fix8 | `c1f50598716864b9f7f8059ede523c1d263c626a` | `f8d5c4cfae29443a90906d1679ce5ef0224a5b61` (mã engine bằng HEAD cuối của fix8) | v2 | như fix7, `REMOTE_EXIT=0` | log không lưu trong repo; số ở nhật ký fix8 |
| fix9 | `c1f50598716864b9f7f8059ede523c1d263c626a` | `3eac8b0f37b9495aa0bb27bff4524d1afff3de1d` (mã engine bằng HEAD cuối của fix9: commit sau chỉ đổi `changes/WP-LAYER.md`) | v3 | mỗi cây `3 passed`, 170 tệp; `FULL_EQUAL 170/170`, `AB_ALL_EQUAL`; bảng 82 dòng `9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906` ở A và B; `STATS82` 82 dòng mỗi cây, bằng nhau, nay cả 24 khung `short_pool_quota` có dòng `diagnostics=`; ba ca `glyph_cap_*` A = B từng byte (4.095 `Presented`; 4.096, 4.097 `GPU device: glyph atlas too small for this scene`, `Failed`); bảng `sha256sum` 170 dòng của B có sha256 `f4e0a35dade75a1b1ee2ea820619c3fb9808839ef4fa0e03c2518654b9af6704`; `REMOTE_EXIT=0` | `<pm>/macon-engine/results/layerb4-fix9-ab.log` (ngoài repo): đầu ra `ab.sh`, rồi bảng 170 dòng của B nguyên văn |

Từ 4919a08 tới 7a40155 (fix7 cộng gộp `origin/main` `c1f5059`) chỉ thêm `graphics/blur_ref.rs` và test của nó
(`#[cfg(test)]`), một comment của `round_options` ở `graphics/layer_ref.rs` (mô hình tham chiếu của test), tài liệu và
bộ kit (`git diff 4919a08 7a40155 -- crates/macon-engine/src`); không đổi đường render b4. Sau đó fix8 ĐÃ đổi đường sản
phẩm liên quan (đường phát lại trong `gpu/text_render.rs`, cùng `gpu/draw/layer.rs`, `gpu/context.rs`), nên A/B của
7a40155 không còn phủ head; A/B đã chạy lại trên head cuối (lượt fix9). Quy tắc giữ: đổi đường sản phẩm liên quan sau
lượt fix9 thì phải chạy lại A/B trên head sẽ merge trước khi merge.

## Phụ lục C. Đo S20 ở bước nghiệm thu b4 (CHƯA ĐO, PM đo)

Hàng b4 của mục 5, 2.3, N-2 và N-5 đòi số đo S20 so S20-phẳng; b4 tới fix9 **chưa đo** (Codex layerb4-r1 mục 6, r7 mục
4, r8 mục 3, r9 mục 2). Phép đo cần home1 yên (tệp tín hiệu `home1-alone`) và thứ tự ABBA (7.3), nên PM đo ở bước nghiệm thu b4. Không
tuyên bố đạt trước khi có số. Quy tắc 7.3 đăng ký trước, áp nguyên. **PM đo ở nghiệm thu, không phải việc của vòng sửa**
(PM, layerb4-fix9): các vòng sửa không chạy phép đo này và không điền bảng ở bước 4; lệnh đo ở bước 3. Nghiệm thu I-L1
bằng A/B (Phụ lục B) không miễn S20.

1. Cảnh (7.2): S20 = 20 lớp `o = 0,9` của `gpu::layer_plan_tests::s20()` (ô 400 × 300 dp, lưới 5 × 4, đích 1280 × 720
   dp ở scale 1,5 = 1920 × 1080 px); S20-phẳng = cùng nội dung `o = 1` (D-L L4). API lớp còn `pub(crate)` tới b8, nên
   bộ đo là test `cfg(test)` tạm, dựng NGOÀI repo theo mẫu của WP-PATH b0: `git archive HEAD` vào một thư mục ngoài
   worktree, thêm tệp đo và một dòng `#[path = ...] mod` cuối `gpu/layer_plan_tests.rs` của bản sao, chạy
   `remote-check.sh` trên thư mục đó. Không commit tệp đo.
2. Tệp đo (một test `#[ignore]`): `OffscreenRenderer` phần mềm, `ProfileLevel::Counters`, một `TextSystem` font thử
   dùng chung; mỗi cảnh 20 khung khởi động rồi 3 lượt × 200 khung; mỗi khung ghi thời gian tường của `render` (đồng hồ
   của host trong test) và `last_frame_stats().encode_ns`; in một dòng máy đọc mỗi lượt: cảnh, lượt, trung vị và IQR
   của `render` và `encode_ns`, `layers`, `layers_flattened`, `targets_created`, `transient_peak_bytes`.
3. Lệnh (release, một tiến trình GPU): `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --release --lib --locked --
   <tên test đo> --ignored --exact --nocapture --test-threads=1`, chạy theo thứ tự ABBA (A = S20, B = S20-phẳng) 24
   vòng, cột `tải_ngoài` như 7.3. Chi phí lượt biên (N-5): `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --release
   --lib --locked -- gpu::layer_plan_tests::content_bounds_cost_report --exact --nocapture` (bản debug đã có số ở mục
   10, b3; bản release chưa đo).
4. Bảng thu số (điền khi đo; kết luận theo 7.3: KHÔNG ĐẠT / ĐẠT / CHƯA ĐỦ DỮ LIỆU):

| Hạng mục | S20 (trung vị, IQR) | S20-phẳng (trung vị, IQR) | Chênh | Ngân sách | Vòng sạch | Kết luận |
|---|---|---|---|---|---|---|
| `render` (ms) | chưa đo | chưa đo | — | báo số (N-2 chốt sau b4) | — | — |
| `encode_ns` (N-2) | chưa đo | chưa đo | — | đề xuất ≤ +20 % | — | — |
| `content_bounds` release (µs mỗi lớp, mỗi lá; N-5) | chưa đo | — | — | báo số | — | — |
| `transient_peak_bytes` (N-4, tất định) | 21.600.000 B (mô hình, A.2) | 0 B | — | = mô hình | — | kiểm ở bộ đếm |

## Nhật ký sửa layerplan-fix1

Nguồn: review Codex layerplan-r1 trên `b59de4f` (10 "nên sửa", 2 "nhỏ"). Mỗi mục được kiểm với văn bản kế hoạch và mã ở
`adea5f5` (`gpu/draw.rs`, `gpu/targets.rs`, `gpu/targets/book.rs`, `gpu/plan.rs`, `display_list.rs`, `damage.rs`) hoặc
bằng mô hình Python (A.2–A.5). Cả 12 mục đúng; không mục nào bị bác bỏ.

| Mục | Phát hiện | Kết luận | Sửa |
|---|---|---|---|
| 1 | `V'` của 3.6 thiếu giao với hộp hình | Đúng: 3.4 bước 2 giao `S`, `V'` thì không; nội dung lớn hơn hình sẽ gây dựng lại và target lớn hơn cần | 3.6: mực có hiệu lực `I = ink ∩ S ∩ K ∩ D`, `V' = (V ∪ I) ∩ S ∩ K ∩ D`; test `layer_content_larger_than_shape` (b5); PL-24 |
| 2 | Dựng lại một lần chưa quy định target cũ, `B_eff`, con, bộ đếm, cấp lại thất bại | Đúng. Thêm: `record_leaf` (`gpu/draw.rs:1485-1489`) chỉ tính mực khi `records_damage`, mà nội dung lớp dựng với `false`, nên phép bảo vệ cũ không chạy; `FramePins` không bỏ pin được (`gpu/targets/book.rs:221`) | 3.4 bước 5, 3.6 trình tự (i)–(vi): kiểm trước không `acquire`, `acquire` sau khi nội dung xong (không có target cũ), kiểm lại `B_eff`/`Demand` cho `V'`, con giữ nguyên, phát lại không đếm lại, thất bại ⇒ lùi; 3.8; bốn test `layer_rebuild_*` gồm ngân sách chỉ đủ một target; PL-23, PL-25 |
| 3 | `alpha_scale` có thể áp hai lần qua target con | Đúng: 3.10 không nói điểm đặt lại | 3.10: hệ số thuộc một `LayerBuild`, target mới bắt đầu 1, hệ số kế thừa áp một lần ở tint ghép; ca `fallback_parent_half_child_target_half` (CPU b1, GPU b7) đúng `[117, 16, 16, 64]`, áp hai lần `[84, 9, 9, 32]`, quên `[161, 26, 26, 128]` (A.3); PL-26 |
| 4 | `o == 0` không duyệt nội dung nhưng 3.14 cần biên `paint` cho damage | Đúng: hai quy tắc mâu thuẫn | 3.14: biên lá damage đọc từ kết quả vẽ (culled `None`, target `V`, phẳng/lùi `ink ∩ S ∩ K`); bảng `0 → 0,5`, `0,5 → 0`, `0 → 0`; ba test `damage_layer_opacity_*` (b8); PL-27 |
| 5 | Công khai API hình ở b4 khi lùi chưa có test | Đúng: test lùi ở b7, mặt nạ ở b5 | Chọn cả hai: b4 có lùi đủ mọi loại lá và test từng byte `fallback_b4_budget_denied_matches_scaled_direct` (lùi chạm được qua `ResourceBudget` công khai); `LayerShape`/`with_shape`/`shape` hoãn công khai tới b5 cùng mặt nạ và `fallback_shape_scissors_bbox`. Lý do: ADR 0019 mục 9 cấm công khai thứ chưa vẽ được; ở b4 lớp có hình chỉ có đường lùi; b4–b5 liền nhau (3.1, 3.10, mục 5) |
| 6 | b0 đo những thứ chỉ có sau b2–b4 | Đúng: S20 có lớp, `content_bounds`, `size_of` sau không đo được trên `main` | 2.3 thành bảng số → bước; b0 chỉ baseline (gồm S20-thẳng); `size_of` sau ở b2, lượt biên ở b3, S20/S20-phẳng ở b4; C-L9, 3.6, N-2, N-5, Q-L8 |
| 7 | Lưới 5 × 4 chồng 10 % của lớp 600 × 450 px không vừa 1920 × 1080 | Đúng: cần 2.760 × 1.665 px; tính lại: 8 lớp rỗng sau clip, Σ sau clip 9.828.000 B, nên số 21.600.000 B cũ sai với bố trí cũ | 7.2: bước (330, 210) px = (220, 140) dp, 20 lớp trọn trong đích, toạ độ từng lớp ở A.2; N-4 = 21.600.000 B ≈ 20,6 MiB (giờ đúng với bố trí); C-L1 |
| 8 | PL-5 và R-1 dựa vào ca gradient/chữ không có | Đúng. Thêm: golden `layer_nested_1x` với `0,5`/`0,5` có bề rộng 1 ở vùng chồng, trái G-L1 | 6.4: ca gradient (oracle `LinearGradient::sample` + khoảng, ±3) và chữ (oracle vi sai), test cố định `layer_gradient_origin`, `layer_text_matches_direct` (b4); PL-5, PL-28, R-1; `layer_nested_1x` đổi `0,75`/`0,75`, toạ độ và màu cụ thể (A.4); gradient/chữ không vào golden (lý do ở 6.2) |
| 9 | I-L10 xanh cả khi không thử lần nào (đồng hồ đứng yên) | Đúng | §4: `retry_schedule_steps_through_deadlines` (đồng hồ nhảy tới `d_k − 1 ns` rồi `d_k`, đúng 6 khung ở 0,5; 1,5; 3,5; 7,5; 15,5; 23,5 s, dừng sau lần 6, `set_budget` thử lại) và `retry_schedule_fixed_steps` (bước 10 ms); b9 |
| 10 | G-L3 không định nghĩa `f64` lý tưởng, A.1 không kiểm containment | Đúng, và nặng hơn: phép kiểm (A.5) cho thấy G-L3 bản đầu **sai**: 131/20.000 ca ngẫu nhiên và 58/5.000 ca lồng có lý tưởng ngoài `[lo, hi]` đúng 1 mã | 6.1: định nghĩa (không lượng tử hoá trung gian, làm tròn một lần ở đầu ra); G-L3a lý tưởng ∈ `[lo − 1, hi + 1]`, G-L3b cảnh golden lý tưởng = `lo = hi`; test b1 đổi tên; A.5 |
| 11 | Đoạn Rust 3.1 không biên dịch (`#[default]` thiếu derive, thân `;`) | Đúng | 3.1: ghi "phác thảo chữ ký", thêm derive (`Default`, `Copy` cho `CacheHint`; `PartialEq` của `LayerPrimitive` viết tay như `SegmentPrimitive`) |
| 12 | 3.6 tham chiếu 3.12 cho damage | Đúng: damage ở 3.14 | Sửa thành 3.14 |

## Nhật ký sửa layerplan-fix2

Nguồn: review Codex layerplan-r2 trên `78df531` (0 chặn, 10 "nên sửa", 2 "nhỏ"). Mỗi mục được kiểm với văn bản kế hoạch
và mã ở `adea5f5` (`origin/main`; nhánh chỉ thêm tệp này): `gpu/draw.rs`, `gpu/context.rs`, `gpu/targets.rs`,
`gpu/targets/book.rs`, `gpu/rect.wgsl`, `gpu/retained/policy.rs`, `graphics/golden_cpu.rs`, `offscreen.rs`, `time.rs`, ADR
0015 QĐ-15, hoặc bằng mô hình Python (lịch thử lại, phép trừ `f32`). Cả 12 mục đúng; không mục nào bị bác bỏ.

| Mục | Phát hiện | Kết luận | Sửa |
|---|---|---|---|
| 1 | G-L2 "mọi test GPU, không ngoại lệ" mâu thuẫn cổng gradient `[lo − 3, hi + 3]` | Đúng. Rà thêm: G-L1 ghi dải mặt nạ "bề rộng 0" nhưng sai số `f32` của SDF cũng là một ngoại lệ chưa nêu | 6.1: sai số đã biết của từng loại lá thành **tập đầu vào** của mô hình khoảng (gradient `sample ± 3`, chữ `T_d ± 1`, mặt nạ `M ± ε_M`), G-L2 là một cổng duy nhất, pixel nhiều loại lá lan mọi tập; thứ tự áp: mọi cổng áp cho pixel đều phải qua, G-L3 (CPU) chạy trước; test b1 `interval_endpoints_match_dense_sweep`; G-L1, G-L3b loại dải mặt nạ; 6.4 bỏ cổng ±3 riêng |
| 2 | Cull sớm theo biên chữ ước lượng | Đúng: 3.4 bước 2–3 cull khi `E`/`V` rỗng, mà phần chữ của `E` chưa chứng minh; dựng lại chỉ chạy sau khi dựng | 3.4: `E = E_p ∪ E_t`; cull chỉ khi `S ∩ K ∩ D` rỗng hoặc `E_p` rỗng sau giao và không có chữ; lớp có chữ dựng thử, cull sau dựng nếu mực thật rỗng; móc `TEXT_BOUNDS_SHIFT_PX`; test `layer_text_estimate_outside_clip_not_culled` (b4); 3.13, 3.14, I-L3, R-1; PL-36 |
| 3 | Test lùi b4 giả định ngân sách "byte đang giữ + `bytes(V)` − 1" chắc chắn thiếu | Đúng: thang viewport thả attachment, viewport rảnh và `R` trước khi kết luận (`gpu/draw.rs:1587-1612`); `held_without_scene` tính cả ô tạm rảnh (`gpu/context.rs:686`); nội dung test có viewport và path nên sau khung khởi động có ô rảnh để thả | 3.10: tách hai test: `fallback_b4_budget_denied_matches_scaled_direct` ép bằng móc `DENY_LAYER_TARGETS` (không chạy thang), `fallback_b4_real_budget_denied` với pool không ô rảnh, không `R`, nội dung không viewport/path (khẳng định trước khung); bộ đếm `pub(crate)` `layer_denials` theo nguyên nhân và lần kiểm; điều kiện đầu chung cho test ngân sách của 3.6; PL-37 |
| 4 | Cờ path/MSAA khi lớp làm phẳng hoặc lùi | Đúng: 3.9 nói "không lan lên cha" nhưng làm phẳng/lùi phát path vào cha. Mã hôm nay đọc `has_path()` của build đã nhận instance (`gpu/draw.rs:699-705`) | 3.9: cờ theo pass thực sự nhận lệnh vẽ sau quyết định; build tạm của lớp lùi sau dựng bị bỏ cùng cờ; ba test `msaa_flag_*` (b6: làm phẳng, lùi trước/sau dựng, có target); PL-38 |
| 5 | b6 "1 và 4 mẫu ở pass cha lệch 0" | Đúng: chỉ đúng khi nền bốn mẫu như nhau; ở mép path nền khác nhau và path tự nó đã khác giữa 1 và 4 mẫu | 3.9: `layer_parent_four_samples_equal_one` chỉ so pixel ngoài hộp bao path nới 1 px; thêm `layer_over_path_edge_four_samples` với oracle 4 mẫu từ `graphics/golden_cpu.rs:508-525`, bao cả hai cách resolve `*Srgb`; b6; 8.3 |
| 6 | §3.12 vừa `min` hạn từng phần tử vừa "một lịch cho cả khung" | Đúng (ADR 0015 QĐ-15 (b) là theo phần tử) | 3.12: một lịch cho cả tập, trạng thái `(n, d, seen)`, bốn quy tắc chuyển khi tập đổi (rỗng, có phần tử mới, khung thử theo hạn, khung thường), hạn tính từ thời điểm thử thật, trần số khung; quan hệ với lịch `B_eff`; ba test (`two_elements_staggered`, `new_element_after_stop`, `oscillating_set_bounded`; số tính bằng mô hình Python); PL-35, PL-41 |
| 7 | I-L10: bước 10 ms luôn gặp đúng hạn | Đúng: 500…23.500 ms đều bội của 10; đột biến `==` vẫn xanh | §4: `retry_schedule_odd_steps` (17 ms, thời điểm 510; 1.513; 3.519; 7.531; 15.538; 23.545 ms, tính) và `retry_schedule_overdue_jump` (`d_k + 1 ns`, nhảy quá hạn 5 s ⇒ đúng một khung); mọi đột biến lịch vào bảng kit: PL-29–PL-35; b9 |
| 8 | `targets_created` của I-L6 phụ thuộc pool | Đúng: `acquire` dùng lại ô rảnh cùng `desc`, và sổ lọc theo `desc`, **không** theo `kind` (`gpu/targets/book.rs:524-538`), nên ô viewport rảnh cũng được lớp dùng lại | I-L6a (logic, theo cây) và I-L6b (`targets_created` theo ô rảnh đầu khung); 6.4 GPU nhận trạng thái pool làm đầu vào; 6.4 CPU chỉ I-L6a; test `layer_target_reuse_frames`; PL-39 |
| 9 | b4 công khai `LayerPrimitive::new`/`push_layer` khi lồng/viewport chưa có hành vi | Đúng. Rà thêm: path trong lớp (MSAA theo pass, b6) và damage của lớp (b8) cũng chạm được; đường C "chỉ chép `R`" có thật (`gpu/retained/policy.rs:510`) và `with_retained_target` công khai, nên damage thiếu cho ảnh cũ; `layer_rebuild_keeps_child_target` (có lớp con) nằm ở b4 trước khi lồng vẽ được | Chọn hoãn: công khai toàn bộ API lớp một đợt cuối b8 (3.1, mục 5). Nhất quán với fix1: cùng nguyên tắc "không công khai thứ chưa vẽ được" đã hoãn `LayerShape`, nay áp cho mọi tổ hợp ứng dụng dựng được. Đưa lồng/viewport/MSAA/lùi lồng/damage vào b4 bị bác vì gộp b6–b8 vào một bước L. `layer_rebuild_keeps_child_target` sang b6 |
| 10 | N-4 dùng Σ 20 target anh em trong khi tiêu chí hiện hành là chuỗi lồng sâu nhất | Đúng: S20 không lồng, tiêu chí hiện hành cho 1.080.000 B, (A) cho 21.600.000 B, gấp 20 | C-L1, 7.2, N-4 (tiêu chí có điều kiện, hai nhánh), Q-L1: chốt trước b3; 6.7 (9) |
| 11 | PL-24 "bỏ `∩ S` trong `I`" không cho target 96 × 64 | Đúng: `V'` vẫn giao `S`. Rà thêm: lần hai vẫn tràn chạm `debug_assert` trong mã sản phẩm, panic ngoài dòng oracle nên kit không tính `KILLED` | 3.6 (vi): `debug_assert` thay bằng bộ đếm `layer_overflow_after_rebuild`, helper test khẳng định 0; PL-24 kỳ vọng `layer_rebuilds == 1` và bộ đếm tràn; PL-40 mới (bỏ ở cả hai chỗ ⇒ 96 × 64) |
| 12 | "Phép trừ gốc nguyên trong `f32` giữ phần lẻ khi toạ độ < 2^24" quá rộng | Đúng (kiểm bằng `struct` trong Python: `0,25 − 8.388.608` và `0,1f32 − 8.191` đều không chính xác). Rà thêm: ngay cả khi trừ chính xác, `rect.wgsl:28-33` không bất biến tịnh tiến, nên "ghép với `o = 1` chỉ khác do lượng tử" cũng quá mạnh | 3.6: miền `0 ≤ g ≤ 2^13`, chính xác khi `x ≥ g/2` (chứng minh hai nhánh), sai số khi `x < g/2`; so từng byte chỉ cho mép nguyên pixel; chữ dùng `T_d ± 1`; test `layer_fractional_coords` (biên clip phân số, gốc lớn, toạ độ âm, `x < g/2`); 8.3 |

**Mâu thuẫn nội bộ tìm thấy khi rà lại toàn tệp** (ngoài 12 mục, đã sửa): (a) G-L1 "dải mặt nạ bề rộng 0" so với sai số
SDF `f32` (mục 1); (b) `layer_rebuild_keeps_child_target` ở b4 cần lớp lồng của b6 (mục 9); (c) `debug_assert` ở 3.6 (vi)
che oracle của kit (mục 11); (d) 3.6 nói mô hình CPU khớp `targets_created`, trái I-L6b (sửa thành số target logic); (e)
3.11 và 3.12 đều có `next_retry_at` mà không nói quan hệ (thêm: hai máy trạng thái riêng, vòng lặp lấy `min`, khung do hạn
của `B_eff` chỉ là khung thử của lịch thiếu khi `t ≥ d`); (f) các đột biến lịch thử lại chỉ "ghi trong mô tả PR", ngoài
bảng kit: nay là PL-29–PL-35, PL-41; bảng 6.5 có 41 dòng, tiêu đề "dự kiến 41", mọi `PL-n` trong tệp ≤ 41.

**Chưa kiểm:** mọi số và hành vi GPU (không chạy cargo; home1 chỉ chạy cổng CI). Thời điểm của lịch và ví dụ `f32` tính
bằng Python cục bộ, không chạy trên mã Rust.

## Nhật ký sửa layerplan-fix3

Nguồn: review Codex layerplan-r3 trên `594d0bf` (0 chặn, 11 "nên sửa", 2 "nhỏ" theo bảng của review). Lớp lỗi lặp ba vòng
(r1–r3) là quyết định cull/làm phẳng/dựng lại/lùi của lớp và lịch thử lại viết bằng văn xuôi, nên phần đó được **thiết
kế lại** thay vì vá: bảng D-L (3.4), bảng R-L (3.12), bảng R-D (3.14). D-L và R-L có mô hình Python tham chiếu (A.7,
A.8); R-D suy ra từ mã, không có mô hình; A.6 là phép kiểm của G-L3a (sửa ở layerplan-fix4, mục l: bản fix3 ghi "mỗi
bảng có mô hình Python tham chiếu (A.6–A.8)").
Mỗi mục được kiểm với văn bản kế hoạch, mã ở `adea5f5` (`display_list.rs`, `damage.rs`, `gpu/draw.rs`, `gpu/context.rs`,
`gpu/retained/policy.rs`, danh sách `src/offscreen/*_tests.rs`, `tests/offscreen/`) hoặc mô hình Python. Cả 13 mục đúng;
không mục nào bị bác bỏ.

**Thiết kế lại (phần A).**

| Bảng | Số liệu kiểm (tính) | Lỗi hoặc ca không phủ tìm thêm |
|---|---|---|
| D-L (3.4), 10 dòng, A.7 | 9.216 tổ hợp thô (2.448 hợp lệ): mỗi tổ hợp đúng một dòng, mọi dòng có tổ hợp; 100.000 ca hình học: 0 lệch với cài đặt thủ tục; văn xuôi r2: 8.796 ca khác | `V` lấy hộp bao của `E_p ∪ E_t` trước khi giao cho target lớn hơn hoặc khác rỗng ở khe giữa (mới; PL-50, `layer_bounds_union_of_clipped_parts`); lớp lồng trong lượt biên "dùng chính `V` của nó" là vòng (`V` của con có sau quyết định của con) |
| R-L (3.12), 13 dòng P1–P4, K1–K5, E1–E4, A.8 | 100.000 chuỗi (20–80 sự kiện): 0 vi phạm bất biến, 0 lệch với cài đặt thứ hai, khoảng giữa hai lần thử ≥ 500 ms, `|seen|` ≤ 64; văn xuôi r2: 1.592 bước ngoài bảng, `|seen|` tới 280 | Bản nháp đầu của mô hình fix3 xoá `last` ở K1: 18.856 cặp lần thử cách < 0,5 s qua ranh giới hai đợt (A.8 bắt được; `last` nay giữ qua đợt); khung không có kết quả (validation) không được văn xuôi r2 nói tới: nếu bỏ qua, hạn ở quá khứ làm khung kế thử lại ngay (E3); `t` lấy lúc nhận kết quả hay lúc lập kế hoạch không rõ (chốt: đọc một lần lúc lập kế hoạch) |
| R-D (3.14), 11 dòng | suy ra từ mã (`damage.rs:757-770`, `gpu/context.rs:903-915`, `gpu/retained/policy.rs:508-513`) | Phương án "chữ ký chế độ lớp trong bản ghi" bị bỏ: `drop_mark` có sẵn đã cho toàn khung ở khung lùi và khung sau, hai chiều, kể cả lớp con và pass hạ mẫu |

**Từng mục của review.**

| Mục | Phát hiện | Kết luận | Sửa |
|---|---|---|---|
| 1 | G-L3a "mọi ca CPU" có phản ví dụ (20 lá đen alpha `0,09/255`, `o = 0,99`) | Đúng: A.6 tái tạo (khoảng `[0, 0]`, lý tưởng 2) | 6.1: G-L3a chỉ cho miền `k ≤ 3` lần ghi trung gian (lập luận cho alpha, bằng chứng tìm kiếm cho màu: A.5, A.6 lớn nhất 1 mã); ngoài miền chỉ báo; test `ideal_outside_domain_counterexample`, `ideal_accumulated_error_report`; G-L2 không đổi |
| 2 | `V ≠ ∅`, `I = ∅` vẫn `acquire` | Đúng (A.7 nhóm b) | D-L: L6 (`I = ∅`) loại trừ L7/L8; test `layer_text_estimate_inside_clip_ink_outside_culled`; PL-48 |
| 3 | `V = ∅`, có chữ, `o = 1`: hai kết quả | Đúng (A.7 nhóm a) | D-L: làm phẳng ở giai đoạn A, trước mực (L4); test `layer_text_estimate_outside_clip_flattened`; PL-49; I-L3 viết lại |
| 4 | `content_bounds -> Option<PixelRect>` không mang `E_p`, `E_t`, cờ chữ | Đúng | 3.4: `ContentBounds`, `Ink`, `LayerFacts`, hàm thuần `decide` (`gpu/layer_decide.rs`); 3.6 lượt biên trả `ContentBounds`; test `layer_decision_table_exhaustive` (b3) |
| 5 | Sau sáu lần thất bại: `max` với `None`, `n = 7` | Đúng (A.8) | R-L: K4 giữ `n`, `None` giữ `None`; P2/P3 với khoảng `T_MIN`; bất biến 1; test `retry_schedule_generation_after_stop`, I-L10 thêm 60–120 s sau `set_budget`; PL-46, PL-47 |
| 6 | Danh tính gồm biên `paint`: cảnh động đặt lại `n` mãi, `seen` không chặn | Đúng (A.8) | R-L: danh tính = `LayerIndex`, `SEEN_MAX = 64`, vòng đời `seen`; bất biến 2, 5; test `retry_schedule_moving_layer_no_reset`, `retry_schedule_seen_capped`; PL-44, PL-45 |
| 7 | Target ↔ lùi cùng `Arc` không vô hiệu bản ghi retained | Đúng: đường C chạy khi damage rỗng (`gpu/retained/policy.rs:508-513`) | 3.14: lùi vì ngân sách và pass hạ mẫu góp `drop_mark` (`layer_budget_fallbacks`); bảng R-D; bảy test b8 (hai chiều cùng `Arc`, đổi ngân sách bằng móc và `set_budget`, so ảnh retained với ảnh D); PL-42 |
| 8 | Test lùi b4 chứa viewport; §3.1 b4 áp hệ số cho ghép lớp con | Đúng: viewport trong lớp và lồng thuộc b6 | 3.1, 3.10, mục 5: lá ở b4; viewport và lớp con trong lớp lùi ở b6 (`fallback_b6_viewport_and_child_scaled`); b4–b5 bỏ và đếm `nested_skipped` (`layer_b4_skips_nested_content`, xoá ở b6) |
| 9 | Test tích hợp không truy cập `layer_ref.rs` (`cfg(test)`) và mục `pub(crate)` | Đúng: `tests/` là crate riêng | Mục 0, b11, 6.4: mọi test GPU của WP là unit test trong `src/offscreen/layer*_tests.rs` (tiền lệ `msaa_random_tests.rs`); không mở API, không thêm feature |
| 10 | Golden `layer_shape_*` một lớp hai opacity | Đúng: API một `o` mỗi lớp | 6.2: hai lớp, toạ độ, màu, nền kẻ ô, pixel kỳ vọng (A.9); PL-15 |
| 11 | `layer_text_matches_direct`: `g.x = 32` không khớp layout (24 dp) | Đúng (`TextPrimitive::origin` là góc trên-trái hộp chữ, `display_list.rs:419-420`) | 6.4: thêm `Clip` [32, 0]–[96, 32] dp, `g` tính độc lập = (32, 0) dp, test đọc `V` thật và khẳng định `g`, `I ⊆ V` trước khi kiểm ảnh và PL-28 |
| 12 | PL-6 "làm tròn xuống thay ra ngoài" không đổi góc trên-trái | Đúng | PL-6 = gốc `g + (1, 0)` (`layer_texel_edges_exact`); PL-43 = `ceil` góc trên-trái với `x0` phân số (`layer_fractional_coords` ca (b)) |
| 13 | §8.3 còn "từng byte vùng `V`" cho chữ | Đúng | 8.3: tiêu chí G-L2 với `T_d ± 1`; phép đo độ lệch tách riêng, không là tiêu chí |

**Mâu thuẫn nội bộ tìm thấy khi rà lại toàn tệp** (ngoài 13 mục, đã sửa): (a) 3.13, 3.14, I-L3 nhắc lại điều kiện cull
với chữ khác nhau: nay chỉ tham chiếu dòng D-L; (b) I-L3 "mực thật rỗng ⇒ cull" trái làm phẳng không dựng thử: I-L3 loại
lớp `F`; (c) mực của lớp cộng "quad ghép (`V`)" của lớp con, trong khi con dựng lại có quad `V'`; (d) 3.6 gán PL-6 cho
`layer_fractional_coords`, bảng 6.5 gán cho `layer_texel_edges_exact`: nay PL-6 cả hai, PL-43 riêng ca (b); (e) bảng 6.5
có 50 dòng PL-1–PL-50, tiêu đề "dự kiến 50", mọi `PL-n` trong tệp ≤ 50; (f) móc `DENY_LAYER_TARGETS` cần tham số lần kiểm
(L5/L8) và nguyên nhân (R-D D9); (g) test lịch "B được thử đúng một khung ở 30.500" bỏ qua việc lịch mới của B tiếp tục
(`d` = 31.500 sau đó).

**Chưa kiểm:** mọi số và hành vi GPU (không chạy cargo: đề bài không yêu cầu cổng cargo cho thay đổi chỉ tài liệu). Các
mô hình Python chạy cục bộ (A.6–A.9), không chạy trên mã Rust. Kênh màu của G-L3a, cách damage xử lý khung `Err`,
tính ổn định của chỉ số hậu tố: 8.3.

## Nhật ký sửa layerplan-fix4

Nguồn: review Codex layerplan-r4 trên `48e64fa` (1 chặn, 10 "nên sửa", 2 "nhỏ"). Mỗi mục được kiểm với văn bản kế hoạch,
mã ở `adea5f5` (`gpu/draw.rs:1587-1602` thang của viewport, `gpu/context.rs:591` `admit` bỏ `R`, `gpu/plan.rs:52`
`LayerIndex`, `runtime/scheduler.rs`, `platform/mod.rs:476-484` hạn đánh thức, ADR 0019 X4 `0019:709`) hoặc bằng mô hình
Python (A.8 chạy lại, A.10 mới). Cả 13 mục đúng; không mục nào bị bác bỏ.

**Chặn (lớp lỗi lặp ba vòng: r2 mục 10, r3 mục 1, r4).** Phản ví dụ r4 kiểm bằng `fractions.Fraction` theo A.1/A.5
(A.10): **đúng**. Alpha `254,91` chỉ cho mã 255; RGB khoảng trước làm tròn `2261/5000 = 0,4522` ⇒ `[0, 0]`; lý tưởng
`4037101/2500000 = 1,6148404` ⇒ 2; mô hình `float` của A.1 cho cùng kết quả. Quyết định: **thiết kế lại**, không thu hẹp
miền. Lý tưởng `f64` không phải điều kiện đúng của một oracle lượng tử hoá: sai số của lần ghi bị ép (tới 0,1 mã) nhân
độ dốc 12,92 của nhánh tuyến tính sRGB, nên không có miền `k ≥ 1` cho ±1 ở kênh màu (suy dẫn ở 6.1). G-L3a bị bỏ; cổng
còn: G-L2 (GPU ∈ `[lo − 1, hi + 1]`) và G-L3 (bằng đúng trên mọi pixel golden ngoài dải mặt nạ; A.10 kiểm thêm golden
lồng và golden hình, trước đây chỉ có golden opacity ở A.5). Lý tưởng thành số đo ĐO-L3 (b1 `ideal_deviation_report`, b11
`|GPU − lý tưởng|`). Hai phản ví dụ thành test hồi quy b1 (`ideal_deviation_counterexample_k1`, `_k20`), khẳng định khoảng
**không** chứa lý tưởng. Hệ quả cho ≤ 3/255 (X5): so với lý tưởng chỉ trên pixel golden; nơi khác cổng là khoảng; Q-L11
mới cho PM. A.6 giữ làm số đo, ghi rõ kết luận "bằng chứng cho `k ≤ 3`" của fix3 là sai.

| Mục | Phát hiện | Kết luận | Sửa |
|---|---|---|---|
| a | Danh tính `deficient` = `LayerIndex` của target, mà L5/L8/L10 không có target | Đúng: `LayerIndex` (`gpu/plan.rs:52`) chỉ có cho pass của target | 3.12: danh tính `LayerOrdinal` = chỉ số tiền tố của mọi `Layer` trong list, bỏ qua nội dung thì cộng `layer_count` (3.3, mới), nên độc lập với quyết định vẽ; 3.5 ghi `LayerIndex` không là danh tính; test b9 `retry_identity_two_fallback_layers`, `retry_identity_stable_across_modes`; móc `DENY_LAYER_TARGETS` nhận tập danh tính; b2 `layer_count_tracks_push_and_limit`; PL-51; 8.3 |
| b | `layer_text_estimate_outside_clip_not_culled` có `V = ∅` nhưng I-L5 và oracle đòi pixel đổi trong `V` | Đúng | I-L5 dùng biên kết quả `Out(L)` = cột "Lá damage" của D-L (`V`, `V'`, `ink ∩ S ∩ K`, ∅); 6.4 (ii) đọc `Out(L)` qua móc bản ghi lớp mới (3.6) và kiểm độc lập với mô hình; oracle chữ và 8.3 dùng target cuối (`V` hoặc `V'`) |
| c | Cỡ đích = cỡ `V` mà cho dựng khi `V = ∅` | Đúng | 3.6: hộp dựng `W` (`V`, hoặc `SKD` khi `V = ∅`, hoặc `V'`), NDC và scissor theo `W`, không cấp target; mực không cắt theo `W` (cắt thì tràn không bao giờ được thấy); PL-52 |
| d | PL-43 dựng lại với `V'` nên ảnh có thể đúng; test không đòi `layer_rebuilds == 0` | Đúng: mực cột 8.003 ⊄ `V` ⇒ L9 | `layer_fractional_coords`: `layer_rebuilds == 0` mọi ca, ca (b) khẳng định `g.x == 8003` của `V` giai đoạn A trước ảnh; lý do bắt PL-43 sửa (đỏ ở `g.x` và `layer_rebuilds`, không ở ảnh) |
| e | `BOUNDS_SHRINK_PX` chỉ thu cạnh phải nên `g' = g` | Đúng | Móc có tham số cạnh và tập danh tính; `layer_rebuild_keeps_child_target` thêm ca (b) thu trái/trên của cha: `g' = g − (8, 8)`, khẳng định trước ảnh, ảnh theo G-L2; PL-53 |
| f | `pre_ok` (3.4: bước 0–1 + `TooLarge`) khác 3.8 (cả thang) | Đúng; mã viewport thật gồm bỏ `R` qua `admit` (`gpu/draw.rs:1587-1602`, `gpu/context.rs:591`) | 3.8: một hàm `kiểm(c)` (bước T, 0–4, tác dụng phụ ở cả hai lần gọi); 3.4, 3.6 (i)/(iii)/(iv) chỉ tham chiếu; `acquire` sau `fin_ok` không trả `TooLarge`; test b7 `layer_budget_fits_only_after_dropping_retained` (kiểm cấp phát và `scene_bytes() == 0`); PL-54. A.7 không đổi: `pre`/`fin` ở đó là bool trừu tượng, định nghĩa mới không đổi bảng |
| g | 3.10 "oracle từng byte, không cần mô hình khoảng" vs G-L2 "mọi test GPU" | Đúng | 6.1: G-L2 cho test có oracle CPU; danh sách đóng các test có oracle từng byte không chạy G-L2 (vẫn chạy I-L5, bộ đếm); đầu vào mô hình khi lùi cho X4 b7 (ADR X4 đòi tham chiếu CPU) và b11; 3.10, I-L4 |
| h | `T_d` chứa kết quả trộn của lá khác khi chữ chồng gradient/rect | Đúng: lan thêm tập từng lá thì tính hai lần | 6.4: `T_d` vẽ toàn bộ nội dung lớp; tại pixel glyph `T_d ± 1` **thay** chuỗi lá của lớp đó, tầng cha lan như thường; 6.1 nêu ngoại lệ; test b4 `layer_text_over_gradient` (PL-3 ở lõi glyph) |
| i | A.8 `run_seq`: `continue` trước `assert`, mất device không đặt lại bộ đếm đợt | Đúng. Rà thêm: vế P2 của bất biến 5 chưa bao giờ được `assert`; chú thích E3/E4 trong mã đảo so với bảng | A.8: `check()` sau mọi sự kiện, đặt lại bộ đếm đợt ở K1 và E4, `assert` vế P2; chạy lại: 4.994.471 lần kiểm (4.225.638 khung, 249.885 E1, 469.344 E2, 49.604 E4), 0 vi phạm; số lần thử không đổi (1.247.927); 3.12 cập nhật |
| j | Test P3 cấp khung mỗi 10 ms, không kiểm hạn đánh thức | Đúng | A.8 `drive` dùng `wake()` thật; test `retry_schedule_wake_only_after_p3` (khung chỉ ở hạn 0–23.500, rồi 60.000, 60.200, 60.500; đúng một lần thử ở 60.500) và bản headless; PL-55 (mô hình: không có khung 60.500); dòng "hạn đánh thức" thêm điều kiện `last ≠ None` như `wake()` |
| k | D-L L9 liệt kê `layer_content_larger_than_shape` (ca chuẩn L7) | Đúng | Chuyển sang L7; L9 ghi "chỉ khi áp PL-24/PL-40" |
| l | Nhật ký fix3 "mỗi bảng có mô hình Python (A.6–A.8)" | Đúng: A.6 là G-L3a, R-D không có mô hình | Sửa mô tả (D-L, R-L có A.7, A.8; R-D suy ra từ mã) ở nhật ký fix3 và mục 10; không thêm mô hình R-D (các dòng D8–D11 là nguyên nhân hoặc ghi chú, không phân hoạch, nên vét cạn cần viết lại bảng: ngoài phạm vi) |

**Mâu thuẫn nội bộ tìm thấy khi rà lại toàn tệp** (ngoài 13 mục, đã sửa): (a) `layer_texel_edges_exact` được D-L L7,
3.6, b4 và PL-6 tham chiếu nhưng không có định nghĩa: nay có cảnh, kỳ vọng (target từng byte, ảnh G-L2) và lý do bắt
PL-6; (b) chú thích E3/E4 trong `run_seq` đảo so với bảng R-L; (c) vế P2 của bất biến 5 không được kiểm; (d) dòng "hạn
đánh thức" thiếu `last ≠ None` so với `wake()`; (e) 3.5 không nói `LayerIndex` chỉ có cho lớp có target; (f) 6.7 (4) và
6.4 chưa nói cách đọc ≤ 3/255 và ĐO-L3; (g) mục 10 ghi fix3 "mô hình A.6–A.8"; (h) bảng 6.5 có 55 dòng PL-1–PL-55, tiêu đề "dự kiến 55", mọi `PL-n` trong tệp ≤ 55.

**Chưa kiểm:** mọi số và hành vi GPU (không chạy cargo: thay đổi chỉ tài liệu; home1 chỉ chạy cổng CI). Cách đưa đồng
hồ giả vào `HeadlessRunner` (`retry_headless_wake_after_p3`), cách `R` xin lại chỗ ở khung sau khi bị bỏ
(`layer_budget_fits_only_after_dropping_retained`), và cận trên của ĐO-L3 (không cần, vì không là cổng). Mô hình Python
chạy cục bộ (A.8, A.10), không chạy trên mã Rust.

## Nhật ký sửa layerplan-fix5

Nguồn: review Codex layerplan-r5 trên `cc7687a` (0 chặn, 12 "nên sửa", 4 "nhỏ"; bảng của review có 12 dòng "nên sửa").
Mỗi mục được kiểm với văn bản kế hoạch, mã ở `adea5f5` (`gpu/clip.rs:34-45` và `gpu/target.rs:6-9` làm tròn scissor,
`gpu/admit.rs:100-260` phiên nhận chỗ, `resource/mod.rs:321-338` phán quyết, `gpu/draw.rs:597`, `:844`, `:1574-1612`,
`gpu/retained.rs:217-235`, `gpu/retained/policy.rs:508-513`, `offscreen.rs:580-582`, `offscreen/retained_tests.rs:1183-1231`,
`profile.rs` trường `FrameStats`, `tests/offscreen/rt1_ab.rs:48-64`, `:318`, `:497`) hoặc bằng mô hình Python (A.8,
A.10 chạy lại; số trong tệp là đầu ra của chính khối mã đã dán). Cả 16 mục đúng; không mục nào bị bác bỏ.

| Mục | Phát hiện | Kết luận | Sửa |
|---|---|---|---|
| 1 | 3.7 `quad = V` trừ gốc cha, mà L9 cấp target `V'` (`V = ∅` ở `layer_text_estimate_outside_clip_not_culled`) | Đúng: quad rỗng dù dựng lại thành công | 3.7: định nghĩa `T_L` (target cuối: `V` ở L7, `V'` ở L9) dùng cho quad, uv, mặt nạ, mực của cha, `Out(L)`, byte, kiểm biên; quad = `T_L` trừ gốc cha; scissor = scissor của cha, `T_L ⊆ S ∩ K ∩ D`. 3.6 móc bản ghi lớp lưu `T_L` và quad; `layer_rebuild_once_on_overflow` và `layer_text_estimate_outside_clip_not_culled` khẳng định quad = `T_L`; 3.14, 6.4, 8.3 dùng `T_L`; PL-58 (quad từ `V`) |
| 2 | `layer_count` bão hoà còn `LayerOrdinal(u32)`: tràn không có kết quả xác định | Đúng | 3.3: bất biến "đúng hoặc bão hoà", ví dụ `Arc` dùng chung 16 nhánh × 8 tầng = 4.581.298.448 > `u32::MAX` (7 tầng 286.331.152), test b2 `layer_count_saturates_shared_arc`. 3.12: bộ đếm `saturating_add`, mọi chỉ số thật `≥ u32::MAX` nhận chung `LayerOrdinal::OVERFLOW`, lịch coi là một phần tử; test b9 `retry_identity_overflow_saturates` (`m` = 14, 15, 16 lớp `o = 0` cùng `Arc`); PL-57 (`wrapping_add`) |
| 3 | PL-51: móc từ chối chọn B theo chính `LayerOrdinal` đang bị đột biến | Đúng | 3.12: bộ chọn lớp của móc `DENY_LAYER_TARGETS`/`BOUNDS_SHRINK_PX` = tập `LayerOrdinal` **hoặc** tập con trỏ nội dung; test danh tính chọn theo con trỏ và khẳng định trực tiếp danh tính của B = 2 mỗi khung; dự đoán PL-51 (khung 5: B mang 1, `R' == {1}`) nay đứng; 3.6, 3.10, 6.5 |
| 4 | G-L3 khai "mọi pixel golden" mà A.10 chỉ kiểm vùng chồng (opacity) và ô trái (lồng) | Đúng | A.10 (3) viết lại: 34 loại pixel (opacity 15, lồng 5 + ô phải 4, hình 10), mỗi loại `assert lý tưởng == lo == hi`; 6.1 liệt kê; test b1 `design_scenes_interval_equals_ideal` kiểm 34 loại và duyệt toàn ảnh golden (pixel không phân loại được ⇒ đỏ); A.5 ghi nguồn G-L3 là A.10 (3) |
| 5 | C-L10 dùng bề rộng 5 để bác ngưỡng 3 với một tham chiếu | Đúng: `[153, 158]` vẫn có tham chiếu 155/156 cách mọi đầu ≤ 3 | C-L10, 6.1 "Hệ quả", Q-L11: tách bằng chứng ±1 (bị bác) và ±3 (bị bác chỉ khi tham chiếu là lý tưởng, bằng ca `k = 50`; với điểm giữa khoảng chưa bác, chưa có cận); Q-L11 ghi là **đề xuất** đổi tiêu chí, kèm phương án thay |
| 6 | Mô hình cho phản ví dụ `k = 50` lệch 4 | Đúng: alpha mỗi lần ghi `0,09` chỉ cho mã 0, lý tưởng `4,4167` ⇒ 4 | A.10 (1b) bằng `Fraction` và `float` (assert); test b1 `ideal_deviation_counterexample_k50`; ghi rõ "suy ra từ mô hình, chưa đo GPU" ở 6.1, C-L10, Q-L11 |
| 7 | Test hồi quy `_k1`, `_k20` chỉ đúng khi `ε_q ≤ 0,41` mà b0 có thể tăng `ε_q` | Đúng: A.10 (1c) ở `ε_q = 0,42` cho khoảng `[0, 13]`, `[0, 20]`, `[0, 29]` | 6.1: ba test hồi quy ghim `EPS_Q_HIST = 0,4`; test riêng `interval_monotone_in_eps` cho `EPS_Q` hiệu chuẩn; thủ tục khi `EPS_Q ≠ 0,4` (chạy lại A.1, A.4, A.5, A.9, A.10 (2) (3); A.6, A.10 (1) (1b) giữ 0,4); ghi chú ở A.6 |
| 8 | Oracle chữ `T_d ± 1` cần target của lớp; lớp lùi (L5, L8, L10) không có | Đúng | 6.4: oracle `T_f` cho chữ trong lớp lùi (`T*` = target gần nhất; `T_f` = vẽ thẳng toàn bộ nội dung `T*` với alpha của lớp lùi tự nhân; ở gốc tập `{T_f(p)}`, trong target `T_f(p) ± 1` **thay** chuỗi lá của `T*`, không tính hai lần); 6.1 nêu ngoại lệ; test b7 `fallback_text_in_target_parent` (chữ trên gradient trong cha có target, con lùi theo con trỏ); PL-18 thêm oracle này (lõi glyph lệch 8–24 mã khi quên `alpha_scale`) |
| 9 | A.8 chỉ đếm vi phạm bất biến 4 mà dòng in ghi "(assert)" | Đúng | A.8: `assert t − last ≥ T_MIN` ở mỗi lần thử; dòng tổng kết in sau mọi `assert`; mọi ca cố định `assert` giá trị mong đợi trước khi in |
| 10 | A.8 xoá bộ đếm đợt ở K1 trước `check()` | Đúng: khung đóng đợt được cộng rồi xoá trước khi kiểm | A.8: `end_ep` kiểm `ep_ok` (bất biến 5, 6) **trước** khi xoá ở K1 và E4 (1.069.155 lần đóng đợt); ca cố định P1 thành công ở lần thử thứ 6 (23.500: `dl 6, p2 0`) và P2 thành công ở lần thử (a) duy nhất (60.000: `p2 1, gch 1`), assert ảnh chụp bộ đợt; 3.12 cập nhật |
| 11 | I-L8 `damage ⊇ cũ ∪ mới` không điều kiện, trái R-D D1 | Đúng | I-L8 tách (a) P == F == D, (b) lớp đổi hoặc khung bị vô hiệu (D2–D7, D8d), (c) lớp không đổi, không lùi vì ngân sách (D1, D8a–D8c): góp ∅; test D1 `unchanged_layer_arc_skips_compare` (damage rỗng, đường C, ảnh bằng khung 1, bản ghi dùng lại) |
| 12 | D8 thiếu ngân sách, trạng thái pool, `scene_bytes()`, và có giữ được `R` không | Đúng. Thêm: `R` bị bỏ ở cả `FitsAfterShed` và `NoFit { scene_short }` (`gpu/admit.rs:225-229`), nên không có ca "lùi vì GPU mà giữ `R`" | 3.14: D8a–D8d với tiền điều kiện chung (ô trắng `layer_opacity_1x`, `b = 9.216 B`, pool một ô rảnh, `r = scene_bytes() > 0`, `u_i`/`u_iii` từ admit_log, `δ < min(b, r)`), ngưỡng `X` cụ thể, chuỗi bước nhật ký khẳng định trước ảnh; giữ `R` (D8a, D8b) và bỏ `R` (D8c, D8d) kiểm riêng; test `retained_layer_set_budget_toggle` |
| 13 | PL-6 trừ `g + (1, 0)` dời lá sang trái mà 3.6 đoán cột trái trong suốt | Đúng | 3.6 và 6.5: cột trái của rect bị cắt, cột biên phải của target (x = 29) trong suốt |
| 14 | `layer_fractional_coords` (a) gọi là "biên clip phân số" mà clip sau scale là số nguyên | Đúng | Đổi tên ca (a) (mép rect phân số ngay ngoài clip nguyên); thêm ca (d) clip phân số thật ở scale 1,25 (`K = [40, 11]–[80, 52]` px theo `round`/`ceil` của `PixelRect::from_clip`; hàng 51 có, hàng 52 không đổi); PL-56 (làm tròn ra ngoài `floor`/`ceil`: `K = [40, 10]–[80, 51]`, `g.y = 10` ⇒ đỏ) |
| 15 | Công thức 6.1 thừa `/255` | Đúng | `255 × 12,92 × (1 − o · a) = 1,6148404` |
| 16 | b0 chỉ lưu 82 sha256 mà I-L1 đòi bộ đếm bằng nhau | Đúng: `rt1_ab` chỉ ghi ảnh/lỗi, bỏ `FrameStats` | 2.3, b0 (3): lưu cả bộ đếm có sẵn từng ca qua bản thăm dò `<ca>.stats`; 6.3: danh sách trường tất định so sánh (trừ `frame_ns`, `encode_ns`, `upload_ns`, `acquire_ns`, `present_ns`, `present_interval_ns`, `gpu`, `gpu_samples_dropped`) và `Diagnostics`; b4 commit đúng bản vá thăm dò |

**Mâu thuẫn nội bộ tìm thấy khi rà lại toàn tệp** (ngoài 16 mục, đã sửa): (a) 3.6 (`W`), 6.4 (oracle chữ) và 8.3 (phép đo
chữ) còn ghi "`V` hoặc `V'`" thay vì `T_L`; (b) cột test của I-L8 ghi "D3–D8" sau khi D8 tách thành D8a–D8d thuộc hai vế
khác nhau; (c) A.5 được 6.1 coi là nguồn G-L3 của golden opacity nhưng chỉ in pixel chồng (nay ghi nguồn là A.10 (3));
(d) mục 10 và nhật ký thiếu dòng fix5; (e) bảng 6.5 nay 58 dòng PL-1–PL-58, tiêu đề "dự kiến 58", mọi `PL-n` trong tệp
≤ 58. Số học D8 đã kiểm lại với `gpu/admit.rs`: `kiểm` mở phiên mới mỗi lần (như viewport, `gpu/draw.rs:1587-1602`),
ô rảnh nằm trong phần giữ và chỉ được thả bởi `reclaim`, nên bốn ngưỡng `X` cho đúng bốn chuỗi bước đã khai khi
`δ < min(b, r)`.

**Chưa kiểm:** mọi số và hành vi GPU (không chạy cargo: thay đổi chỉ tài liệu). Oracle `T_f` và số 8–24 mã của PL-18
(tính tay, chưa có mô hình phụ lục); `u_i`, `u_iii`, `δ` của D8 (đọc lúc chạy, không có số trước) và đường khi `R` được
cấp lại sau D8c; thời gian dựng list `m = 16` của `retry_identity_overflow_saturates` (mã chưa có). Mô hình Python chạy
cục bộ (A.8 khoảng 1 phút, A.10 dưới 5 giây), không chạy trên mã Rust.

## Nhật ký sửa layerplan-decisions

Nguồn: quyết định của chủ dự án 2026-12-20 (Q-L1 duyệt (A) cho V1, ghi rõ chênh 20 lần, issue #174; Q-L2 (a); Q-L3 hoãn
`Effect` sang WP-BLUR; Q-L4 `pub(crate)`; Q-L11 duyệt oracle khoảng độc lập, giữ golden ≤ 3/255, ghi nhận sai lệch với
`f64`, cập nhật ADR; không mở rộng sang Blur/Glass; không bỏ nợ kỹ thuật) và PM quyết Q-L5–Q-L10 theo khuyến nghị. Chỉ
tài liệu, không đổi thiết kế ngoài những chỗ các quyết định chạm tới. Issue #114, #116, #174, #177 kiểm là đang mở.

| Quyết định | Sửa |
|---|---|
| Q-L1 | C-L1, N-4, 7.2, 6.7 (9), 3.2: tiêu chí V1 = đỉnh Σ target sống cùng lúc = mô hình; chênh 1.080.000 B so 21.600.000 B (gấp 20) ghi nhận, không coi là đạt tiêu chí cũ; #174; N-4 hết là tiêu chí có điều kiện |
| Q-L2 | C-L2, C-L17, 3.12 (tiêu đề, bộ đếm), 3.14 (R-D, D8), mục 5 (b9 = QĐ-15 tối thiểu + điểm tiêm OOM + `effects_deficient`/`effects_retried`; bỏ nhánh "WP riêng"; b10 cần b9) |
| Q-L3 | C-L6, 2.1, 3.1, 3.2, 3.3, mục 9 (dòng mới "API hoãn từ WP-LAYER"), 8.4 |
| Q-L4 | C-L16, 3.1, 3.3 (`layer_depth` `pub(crate)`); không còn chỗ nào ngụ ý `pub` (grep `layer_depth`) |
| Q-L5–Q-L10 | 3.1, 3.12, C-L7, C-L13, C-L14, C-L17, N-2, mục 5 "Thứ tự": ghi "PM quyết 2026-12-20" |
| Q-L11 | C-L10, 6.1 (đoạn quyết định: cổng G-L1, G-L2, G-L3; ĐO-L3 số đo; ba phản ví dụ), 6.7 (4) |
| Chung | Trạng thái đầu tệp, mục 0 (quyết định 2026-12-20; ADR sửa ở PR riêng), 8.2 (cột "Quyết định"), 5.1 (điều kiện bắt đầu implementation), 5.2 (giao việc), 8.4 (nợ kỹ thuật sau V1), mục 10 |

**Mâu thuẫn nội bộ tìm thấy khi rà lại toàn tệp** (đã sửa): (a) 3.1 chỉ nói "công khai một đợt cuối b8" và mục 5 nói
"b2–b7 không công khai gì", nhưng không nói khi nào `effects_deficient`/`effects_retried` (b9) và `effect_budget_*`
(b10, ADR 0019 QĐ-10, 4.5) thành `pub`: thêm một dòng ở 3.1; (b) mục 5 còn nhánh "Nếu Q-L2 chọn WP riêng"; (c) R-D D8
ghi "E1 của R-L nếu có b9" trong khi test D8 thuộc b8, chạy trước b9: ghi lại thứ tự; (d) b2 ghi "X2 đủ" và 6.7 (4)
đòi X2 xanh, nhưng các ca đầu của ADR 0019 X2 kiểm lỗi của `with_effects`, API đã hoãn (Q-L3): b2 và 6.7 (4) trừ các ca
đó, mục 9 ghi chúng chạy ở WP-BLUR. ADR 0019 X2 không sửa (ngoài phạm vi sửa ADR của bản này: chỉ Q-L1, Q-L11).

**Rà, không thấy mâu thuẫn:** bảng 6.5 có 58 dòng PL-1–PL-58, tiêu đề "dự kiến 58", mọi `PL-n` trong tệp ≤ 58; bước
b0–b13 liên tục, cỡ L của R-7 (b3, b4, b9, b10, b11) khớp bảng; mọi tên test trong bảng bước có trong thân hoặc thuộc
nhóm được đếm (`damage_layer_opacity_*` ba test, `msaa_flag_*` ba test, `layer_rebuild_*` ba test một tầng, bảy test R-D
D3–D9, chín test lịch R-L); G-L3 34 loại = 15 + 5 + 4 + 10; số tính lại bằng `fractions.Fraction`: `k = 1` lý tưởng
`4037101/2500000 = 1,6148404` (khoảng trước làm tròn `0,4522`), `k = 20` alpha lý tưởng `1,776` ⇒ 2, `k = 50`
`4,4167` ⇒ 4, S20 `600 × 450 × 4 = 1.080.000` B × 20 = 21.600.000 B ≈ 20,6 MiB.

**Ghi nhận, không sửa:** tám test chỉ có tên trong bảng bước, không có mô tả riêng (`content_bounds_contains_ink`,
`fallback_nested_multiplies_opacity`, `layer_in_viewport`, `layer_ref_matches_hand_cases`, `mask_band_values`,
`plan_tree_matches_model`, `viewport_in_layer`, `x19_identity_filter_keeps_pixels`): có từ trước, tên và mục dẫn (X19,
X21 (a), 6.4 CPU) đủ để viết ở bước tương ứng; không phải mâu thuẫn.

**Chưa kiểm:** mọi số và hành vi GPU (không chạy cargo: thay đổi chỉ tài liệu). Bốn khoản nợ ở 8.4 chưa có issue (PM
tạo). Văn bản ADR 0019 sau sửa nằm ở PR riêng, chưa được chủ dự án xem.

## Nhật ký sửa layerb4-fix1

Nguồn: review Codex layerb4-r1 trên PR #199 (2 chặn, 4 "nên sửa", 2 "nhỏ"). Mỗi mục được kiểm với mã thật (`gpu/draw/layer.rs`
`layer_target`, `layer_content`, `layer_into_parent`, `counter_mark`/`restore_counters`; `gpu/draw.rs`
`paint_cap_fallback`, `add_gradient_rect`; `gpu/paint.rs` `MAX_FRAME_PAINT_STOPS`) và tái hiện bằng test đỏ TRƯỚC khi
sửa: bốn test mới chạy trên `7d58d97` (mã chưa sửa) cộng tệp test mới, home1 llvmpipe, `MACON_REQUIRE_GPU=1`; cả bốn đỏ
đúng chỗ dự đoán. Không mục nào bị bác bỏ.

| Mục | Phát hiện | Kiểm, tái hiện (đỏ trước sửa) | Sửa |
|---|---|---|---|
| 1 (chặn) | Mốc bộ đếm lấy NGAY trước lần phát lại, khi `frame_stops` đã gồm stop của lần dựng đầu: trần stop của lần phát lại tính trùng, gradient lùi `fill` | Đúng. `layer_replay_stop_cap_matches_single_build`: `65.536 − 32` stop vẽ thẳng rồi lớp có gradient 32 stop; L9 đỏ: `FrameStopCap` `left: 1, right: 0` | Mốc lấy TRƯỚC lần dựng đầu; trước mỗi lần phát lại (dựng lại, lùi sau dựng) bộ đếm về mốc đó rồi lần phát lại tự đếm (ghi chú thực thi 5). Test: năm dòng L7, L9, L5, L8, L10 × hai mức (vừa đúng trần; vượt một stop) so với đường không lớp (số lần lùi `FrameStopCap`, `effects_skipped`) và với dòng một lần dựng (ảnh từng byte, `primitives`) |
| 2 (chặn) | `restore_counters` sau phát lại ghi đè chẩn đoán: lá mà lần phát lại bỏ thì mất; ngược lại lá mà lần dựng bị loại bỏ thì rò vào | Đúng, cả hai chiều. `layer_replay_drops_of_discarded_build_not_counted` (ngân sách CPU = ảnh + 4 quad; lần dựng vào target còn giữ chỗ quad ghép nên bỏ rect cuối, phát lại vào cha thì vừa): L8 đỏ `(rects_dropped, over_budget)` `left: (1, 1), right: (0, 0)` (mã cũ còn làm `render` trả `Error::Budget` dù ảnh đủ). `layer_replay_keeps_its_own_drops` (trần buffer paint 60 B, cha đã có gradient 56 B, lớp chứa path cần 32 B): L8 đỏ `paths_dropped` `left: 0, right: 1` | Như mục 1: không còn phép ghi đè sau phát lại. Mốc gồm thêm các bộ đếm lùi/bỏ cộng dồn góp `drop_mark` (gradient theo lý do, bóng, path bỏ vì chỗ của lớp) để phần của lần dựng bị bỏ không rò vào (`PaintState::fallback_counts`/`set_fallback_counts`, `ShadowState::set_budget_fallbacks`, `pub(super)`) |
| 3 | L6 bỏ nội dung đã dựng mà giữ stop đã cộng, trái trần "stop mới tải" của `paint.rs` | Đúng. `layer_cull_after_build_refunds_stops` (L6 có rect gradient 32 stop ngoài clip, rồi đúng 65.536 stop vẽ thẳng): đỏ `FrameStopCap` `left: 1, right: 0` | L6 trả `frame_stops` về mốc trước lần dựng (như cull ở giai đoạn A); chẩn đoán của lần dựng giữ (lần dựng đó là kết quả cuối: lá bỏ vì ngân sách vẫn phải báo) |
| 4 | Cảnh dựng lại chỉ một rect đỏ, thiếu ca sát trần stop và ca phát lại lỗi ngân sách | Đúng | Bốn test trên; đột biến M18–M21 mới, M12 vá theo mã mới (bảng dưới) |
| 5 | A/B I-L1 mới so ảnh, vế bộ đếm chưa kiểm | Đúng | Ghi chú thực thi 11: tiêu chí CÒN MỞ khi merge, kiểm ở b0, không nới; thăm dò không commit: 82/82 `.stats` bằng nhau (dưới) |
| 6 | Hiệu năng S20, `encode_ns`, `content_bounds` chưa đo | Đúng | Giữ nhãn **chưa nghiệm thu**; không đo (PM lập lịch khi home1 yên) |
| 7 (nhỏ) | Đường dẫn tuyệt đối máy dev trong "Kết quả b4" | Đúng | Thay bằng tên tệp tín hiệu `home1-alone` |
| 8 (nhỏ) | `mut_b4.py` không theo dõi ở gốc worktree | Đúng | Đưa vào `changes/WP-LAYER/mut_b4.py` (gốc cây nhận qua đối số, tuỳ chọn danh sách mã; ghi chú "không commit" bỏ), self-test `changes/WP-LAYER/test_mut_b4.py` |

**Test** (home1, llvmpipe, `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- offscreen::layer_tests`
trên `97ce0cf`): 28 passed, 0 failed, không `SKIPPED`.

**Đột biến** (`python3 -u changes/WP-LAYER/mut_b4.py .` trên bản sao của `5cff52b`, home1): baseline 28/28 xanh,
`MUT_SUMMARY killed=21/21`. M1–M17 vẫn bị bắt (M2, M10, M12, M14, M17 thêm test mới trong danh sách đỏ). Dòng đổi và mới:

| # | Đột biến | Test đỏ |
|---|---|---|
| M12 | PL-25, lùi sau dựng không trả bộ đếm về mốc trước lần dựng đầu (`layer_into_parent`) | `fallback_after_build_denied`, `layer_replay_drops_of_discarded_build_not_counted`, `layer_replay_stop_cap_matches_single_build` |
| M18 | r1-1, dựng lại không về mốc (stop và chẩn đoán tính trùng; `layer_content`) | `layer_replay_drops_of_discarded_build_not_counted`, `layer_replay_stop_cap_matches_single_build` |
| M19 | r1-2, chẩn đoán của lần phát lại bị ghi đè bằng giá trị trước nó | `layer_replay_keeps_its_own_drops`, `layer_replay_stop_cap_matches_single_build` |
| M20 | r1-3, L6 không hoàn trả stop | `layer_cull_after_build_refunds_stops` |
| M21 | r1-1, lần lùi gradient của lần dựng bị bỏ rò vào bộ đếm cộng dồn | `layer_replay_stop_cap_matches_single_build` |

**A/B I-L1** (home1, llvmpipe; `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab --
--ignored --nocapture --test-threads=1`, rồi `sha256sum *` trong `target/tmp/rt1-ab`): A = `origin/main` `343906c`
(gốc của lần gộp `7d58d97`), B = `97ce0cf`, cả hai cộng cùng bản vá thăm dò không commit (ghi chú thực thi 11). Hai cây
`2 passed`, mỗi cây 164 tệp (81 `.rgba`, 1 `.err`, 82 `.stats`); **164/164 sha256 bằng nhau**. Bảng 82 dòng ảnh/lỗi
(đầu ra `sha256sum *` bỏ dòng `.stats`) có sha256 `9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906`,
đúng bảng của b4: ảnh không đổi.

**Chưa kiểm:** hiệu năng (mục 6); vế bộ đếm của I-L1 theo baseline b0 và khẳng định riêng các trường mới `layers*`;
`layout_cache_hits` qua phát lại; ca "lần phát lại bỏ lá mà lần đầu không bỏ" chỉ có ở dạng `paths_dropped` (trần buffer
paint của build): không tìm được cảnh tự nhiên cho `over_budget` theo chiều đó ở b4 (lần phát lại không giữ chỗ quad
ghép nên ít ràng buộc hơn lần dựng đầu); phép trả bộ đếm (ghi đè có chủ đích về mốc) phủ mọi trường như nhau.

## Nhật ký sửa layerb4-fix2

Nguồn: review Codex layerb4-r2 trên PR #199 (HEAD `1ccc2d2`; 0 chặn, 3 "nên sửa", 2 "nhỏ"). Mục 1 và 2 là lần thứ HAI
cùng loại lỗi "hạch toán khi phát lại nội dung lớp" (r1: stop và chẩn đoán; r2: khoá, đỉnh, chỉ số, hoãn của path và
đếm cache layout), nên theo quy tắc của dự án, việc khôi phục từng trường (`restore_counters`) được THAY bằng một cơ
chế tổng quát thay vì vá thêm trường.

**Cơ chế** (`gpu/context/replay.rs`; ghi chú thực thi 5). Trước lần dựng đầu của một lớp cần target, `Gpu::replay_mark`
chụp TOÀN BỘ trạng thái hạch toán của khung; trước mỗi lần phát lại (dựng lại, lùi sau dựng) `Gpu::begin_replay` trả
mọi trường "khôi phục" về bản chụp và nhớ giá trị "không cộng" hiện tại; sau lần phát lại `Gpu::end_replay` trả các
trường "không cộng" về giá trị đó. Ba loại, bảng phân loại đầy đủ (từng struct, từng trường, lý do) ở đầu tệp:

| Loại | Trường | Lý do |
|---|---|---|
| Khôi phục (mặc định) | `Diagnostics` (nguyên giá trị), `FrameWork::{primitives, shadows, …}`, `nested_skipped`, bộ đếm glyph của `TextRenderer`, `frame_stops` và lần lùi gradient, bóng bỏ vì ngân sách, `room_drops`, path `culled`/`deferred`/`vertices`/`indices`, dấu tập khoá path, `glyphs_missing`/`glyphs_fallback` | số đếm của nội dung: kết quả theo nội dung cuối |
| Không cộng | path `hits`/`misses`/`screens`, `TextSystem::layout_cache_hits` | 3.6 (iv): lượt tra cache của lần dựng đầu đứng; lần phát lại tra lại cache mà lần dựng đầu đã nạp |
| Giữ | cache path và bố cục, atlas glyph, đồng hồ công tessellation (`units`), quyền miễn của path trượt đầu, lịch sử hoãn, `shapes`, pin và target, `R`, sự kiện và thời gian của lần thử, quyết định của chính lớp (`rebuilds`, `fallbacks`, `denials`, …) | trạng thái hay công THẬT; trả lại công thì lần phát lại tiêu quá ngân sách khung |

**Phát hiện trường mới.** Chọn destructure ĐẦY ĐỦ (pattern không `..`) trong hàm chụp hay hàm khôi phục của từng struct
(`Gpu`, `Accounting`, `FrameWork`, `LayerCounters`, `TextRenderer`, `PaintState`, `ShadowState`, `PathState`,
`PathCache`, `PathCounters`, `TextSystem`, `TextStats`): thêm trường mà không xếp loại là lỗi biên dịch E0027 ngay tại
chỗ phải quyết, ở mọi cấu hình (kể cả trường `#[cfg(test)]`). Không chọn test phản chiếu đếm số trường: Rust không có
phản chiếu, test phải giữ danh sách tên song song với struct và chỉ đỏ khi chạy test. `Diagnostics` chỉ gồm số đếm của
nội dung nên chụp nguyên giá trị: trường thêm sau tự rơi vào loại mặc định (khôi phục). Đột biến M28, M29 thêm trường
vào `LayerCounters` và `PathCounters` và được bắt lúc biên dịch (E0027).

| Mục | Phát hiện | Kiểm, tái hiện (đỏ trước sửa) | Sửa |
|---|---|---|---|
| 1 | Phát lại cộng lại `keys`, `vertices`, `indices`, `deferred` của path; van redraw so `keys` | Đúng (`draw_screened` cộng dấu khoá và đỉnh, chỉ số; `defer` cộng `deferred`; `restore_counters` không trả; `RedrawValve::frame` mở lại chuỗi khi dấu đổi). `layer_replay_path_accounting_matches_direct` trên `1ccc2d2` + test mới, home1 llvmpipe: đỏ ở L9 khung 1, `PathCounters` `left: {hits: 1, misses: 5, deferred: 4, vertices: 6, indices: 6, screens: 6}` `right: {0, 3, 2, 3, 3, 3}` (`units` bằng nhau, 9779) | Cơ chế trên: dấu khoá và bộ đếm nội dung khôi phục, lượt tra cache không cộng. Test: ba path, công tessellation 1 đơn vị mỗi khung (hoãn 2, 1, 0), năm dòng L7, L9, L5, L8, L10 ép ở khung 1, ba khung; mỗi khung `PathCounters`, dấu tập khoá và trạng thái `RedrawValve` bằng đường không lớp |
| 2 | Đặc tả 3.6 (iv): đếm cache layout khi phát lại không cộng lần nữa; mã vẫn đếm | Đúng (`layout_spans` → `build_layout` cộng `layout_cache_hits` mỗi lần gọi). Thấy thêm cùng loại: `glyphs_missing`/`glyphs_fallback` của `TextStats` cũng cộng lại. `layer_replay_text_lookups_not_counted_again`: đỏ ở L9 cache lạnh, `(layout_cache_hits, shapes, glyphs_missing)` `left: (2, 1, 2)` `right: (1, 1, 1)` | Theo đặc tả (không đổi đặc tả): `layout_cache_hits` "không cộng", `glyphs_*` khôi phục, `shapes` giữ (shaping thật). Chú thích đầu `gpu/draw/layer.rs` và ghi chú thực thi 5 sửa. Test: năm dòng × (cache lạnh, cache ấm), phần tăng bằng L7 |
| 3 | `mut_b4.py` luôn trả 0 | Đúng | Mã thoát 1 khi `killed != số đột biến` (INVALID, COMPILE_ERROR, SURVIVED, TIMEOUT đều không tính là bị bắt) hay baseline đỏ; self-test `ExitCode` (bộ chạy giả trên cây tạm: mọi trạng thái, tệp trả nguyên trạng) |
| 4 (nhỏ) | `subprocess.run` không timeout | Đúng | Mỗi lần chạy cargo (biên dịch + test) tối đa `MUT_TIMEOUT_S` giây (mặc định 1.800); quá giờ giết cả nhóm tiến trình (`start_new_session`, `killpg`); đột biến quá giờ là TIMEOUT, KHÔNG tính là bị bắt (không phân biệt được treo do đột biến hay máy bận: người chạy xem lại), baseline quá giờ là `baseline_failed`. Self-test `Timeout` (lệnh Python ngủ 60 s, giới hạn 1 s) và `Classify` |
| 5 (nhỏ) | I-L1: bộ đếm `layers*` bằng 0 ở khung không lớp chưa kiểm | Một phần: `layer_counters_exact` đã khẳng định `FrameStats` `layers*` = 0 ở MỘT khung không lớp (một rect); ghi chú 11 nói về bản thăm dò A/B (không đọc được trường `pub(crate)`) | `layer_counters_zero_without_layers`: lá mọi loại (viền, bóng, gradient, path, chữ), trong `Clip` và trong viewport, ngay sau một khung có lớp: `FrameWork` và `FrameStats` `layers*` = 0, mọi bộ đếm lớp của lần vẽ = 0, `budget_fallbacks` không đổi; ghi chú 11 cập nhật |

**Test** (home1, llvmpipe, `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --locked -- offscreen::layer_tests`):
lượt đỏ trên `1ccc2d2` + ba test mới: 29 passed, 2 failed (hai test của mục 1, 2 như bảng; test của mục 5 xanh: không
phải lỗi hành vi). Lượt xanh trên `83adf29` (bản sao): 31 passed, 0 failed, không `SKIPPED`.

**Đột biến** (`python3 -u changes/WP-LAYER/mut_b4.py .` trên bản sao của `83adf29`, home1): baseline 31/31 xanh,
`MUT_SUMMARY killed=29/29 survived=0 compile_error=0 invalid=0 timeout=0`, mã thoát 0. M1–M17 vẫn bị bắt. M2, M12,
M18–M21 vá theo mã mới (cùng ý đồ: điểm vá là `refund_frame_stops`, `begin_replay`, nhóm `fallbacks` của
`PaintState::begin_replay`); M22–M29 mới:

| # | Đột biến | Test đỏ |
|---|---|---|
| M12 | PL-25, lùi sau dựng không trả hạch toán về bản chụp (`layer_into_parent`) | `fallback_after_build_denied`, `layer_replay_drops_of_discarded_build_not_counted`, `layer_replay_path_accounting_matches_direct`, `layer_replay_stop_cap_matches_single_build`, `layer_replay_text_lookups_not_counted_again` |
| M18 | r1-1, dựng lại không về bản chụp (`layer_content`) | `layer_replay_drops_of_discarded_build_not_counted`, `layer_replay_path_accounting_matches_direct`, `layer_replay_stop_cap_matches_single_build`, `layer_replay_text_lookups_not_counted_again` |
| M22 | r2-1, nhóm `PathCache` không khôi phục (dấu khoá, `vertices`, `indices`, `deferred`) | `layer_replay_path_accounting_matches_direct` |
| M23 | r2-1, lượt tra cache path của lần phát lại cộng lại (không trả `hits`/`misses`/`screens`) | `layer_replay_path_accounting_matches_direct` |
| M24 | r2-2, `layout_cache_hits` của lần phát lại cộng lại | `layer_replay_text_lookups_not_counted_again` |
| M25 | r2-2, nhóm `TextStats` (`glyphs_missing`, `glyphs_fallback`) không khôi phục | `layer_replay_text_lookups_not_counted_again` |
| M26 | nhóm `Accounting` (chẩn đoán) không khôi phục | `layer_replay_drops_of_discarded_build_not_counted`, `layer_replay_stop_cap_matches_single_build` |
| M27 | nhóm `FrameWork`: `primitives` không khôi phục | `fallback_after_build_denied`, `layer_replay_stop_cap_matches_single_build` |
| M28 | thêm trường vào `LayerCounters` mà không xếp loại | lỗi biên dịch `E0027` (pattern does not mention field `mutant_extra`) |
| M29 | thêm trường vào `PathCounters` mà không xếp loại (khôi phục hay không cộng) | lỗi biên dịch `E0027` |

**A/B I-L1** (home1, llvmpipe; `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab --
--ignored --nocapture --test-threads=1`, rồi `sha256sum *` trong `target/tmp/rt1-ab`): A = `origin/main` `cc196e8`
(gốc của lần gộp `1ccc2d2`), B = `83adf29`, cả hai cộng cùng bản vá thăm dò không commit của fix1 (ghi chú thực thi 11).
Hai cây `2 passed`, mỗi cây 164 tệp (81 `.rgba`, 1 `.err`, 82 `.stats`); hai bảng `sha256sum` bằng nhau từng byte
(`cmp`): **164/164 bằng nhau**. Bảng 82 dòng ảnh/lỗi có sha256
`9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906`, đúng bảng của b4; 82 `.stats` có 82 sha256 khác
nhau.

**Gate** (home1, trên `83adf29`; các commit sau chỉ đổi tài liệu này): `set -o pipefail && cargo fmt --check && cargo
clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
--locked && cargo test --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" &&
python3 tools/check_boundaries.py`: 37 dòng `test result: ok` (crate: 1.258 passed, 13 ignored), 0 dòng
`FAILED`/`panicked`/`error`, `Ranh giới kiến trúc: OK`, `REMOTE_EXIT=0`. Cục bộ: `python tools/generate_codemap.py
--check` khớp, `check_boundaries.py` OK, `check_user_docs.py` OK, `python -m unittest discover -s tools` 307 OK,
`python -m unittest discover -s changes/WP-LAYER` 14 OK.

**Chưa kiểm:** hiệu năng (như fix1); vế bộ đếm của I-L1 theo baseline b0. Nhóm khôi phục chưa có test phân biệt (đột
biến bỏ khôi phục sẽ sống): bộ đếm glyph của `TextRenderer`, bóng bỏ vì ngân sách, `PathState::room_drops`,
`nested_skipped` (cơ chế trả chúng như fix1 đã trả; chưa tìm cảnh tự nhiên mà lần dựng bị bỏ và lần phát lại khác nhau ở
các bộ đếm này). `units` của path giữ qua phát lại: khi lần phát lại thử lại một path đã hoãn mà phần kiểm trước vẫn
vừa ngân sách, công tiêu thêm được đếm (công thật) và có thể lớn hơn đường không lớp; cảnh test hoãn ngay ở lần tính
công đầu nên không đi qua nhánh này. `shapes` giữ: chữ dài hơn `LAYOUT_CACHE_MAX_TEXT` (không vào cache) được shape lại
ở mỗi lần phát lại và đếm (công thật), chưa có test.

## Nhật ký sửa layerb4-fix3

Nguồn: review Codex layerb4-r3 trên PR #199 (HEAD `80d0581`; 1 chặn, 3 "nên sửa", 1 "nhỏ"). Cơ chế bản chụp hạch toán
phát lại của fix2 không bị phản đối và không đổi.

| Mục | Phát hiện | Kiểm, tái hiện (đỏ trước sửa) | Sửa |
|---|---|---|---|
| 1 (chặn) | Lượt tính biên của lớp dàn TOÀN BỘ chuỗi chữ (`text_bounds` → `layout_extent` → `build_layout`/`shape_layout`) trước khi kiểm ngân sách, trong khi đường vẽ (`TextRenderer::queue_text`) cắt chuỗi theo chỗ trước khi dàn | Đúng. Trong lượt biên, `text_bounds` là chỗ DUY NHẤT gọi dàn chữ (rect, path, viewport không dàn chữ). `layer_long_text_small_budget_cut_before_layout` trên `dad38d1` (test trước sửa), home1 llvmpipe: đỏ ở lớp `o = 1`, `longest_shaped=1000000` (cap 131072, vẽ thẳng 130816), RAM đỉnh 132 → 365 MiB (+233 MiB, ngân sách CPU 8 MiB), `TEST_EXIT=101` | Hàm cắt chung `text_render::budget_cut(text, (gpu, cpu))` (số ký tự vừa chỗ và byte cắt), dùng cho cả `queue_text` (chỗ của phiên nhận chỗ, hành vi không đổi) và `layer_bounds::text_bounds` (chỗ tối đa = hạn ngân sách `(max_gpu_bytes, max_cpu_bytes)`, do `Gpu::add_layer` truyền qua `content_bounds`). Chỗ của mọi phiên nhận chỗ không vượt hạn này (`Accounting::headroom_split`), nên đường vẽ chỉ dàn một phần đầu của phần lượt biên đã dàn: biên vẫn là cận trên của mực (như trước, biên của chuỗi dài hơn chứa mực của phần đầu ngắn hơn, nới 1 em) |
| 2 | Thiếu ca hồi quy chữ dài trong lớp dưới ngân sách nhỏ | Đúng | `layer_long_text_small_budget_cut_before_layout` (1.000.000 "W" cỡ 8 dp, GPU 16 MiB / CPU 8 MiB, vẽ thẳng rồi lớp `o = 1` và `o = 0,5`): (i) chuỗi dài nhất được dàn (móc test `text::take_longest_shaped`) ≤ cap; (ii) `Error::Budget`; (iii) A/B với vẽ thẳng; (iv) RAM đỉnh tăng < 64 MiB, đo trong tiến trình con riêng (dưới). `content_bounds_cut_text_to_room` (CPU): biên của 100 "W" với chỗ đủ 5 instance (CPU hay GPU) bằng biên của 5 "W", hẹp hơn biên cả chuỗi |
| 3 | `mut_b4.py`: Windows chỉ `p.kill()` rồi `communicate()` không hạn | Đúng. Self-test mới chạy với `mut_b4.py` của `80d0581` trên Windows: `run` chờ 90,1 s (tới khi tiến trình cháu tự thoát) | `kill_tree`: POSIX `killpg` (phiên riêng, như cũ), Windows `taskkill /T /F /PID` rồi `p.kill()`; sau khi giết `communicate(timeout=DRAIN_S)` (30 s), pipe còn bị giữ thì bỏ phần còn lại, vẫn TIMEOUT. Self-test `test_run_kills_tree_holding_pipe` (con tạo cháu ngủ giữ pipe; trả trong `timeout + DRAIN_S/2`), `test_run_bounded_when_pipe_stays_held` (giết riêng con, `DRAIN_S` = 2: trả TIMEOUT, không treo) |
| 4 | `note_ink(quad.and_then(leaf_ink))` tính biên cả khi `tracks_ink == false` (rect, path) | Đúng (cờ chỉ kiểm trong `note_ink`) | Kiểm `build.tracks_ink` trước khi tính, như nhánh bóng. Không đổi hành vi: A/B dưới |
| 5 (nhỏ) | `layout_extent` còn `cfg_attr(not(test), allow(dead_code))` và chú thích b3 | Đúng | Bỏ cả hai; tài liệu nói người gọi cắt chuỗi trước. Clippy `-D warnings` xanh (gate) |

**Lệch so với yêu cầu ở mục 1, 2.** (a) So sánh ẢNH lớp có chữ bị cắt với đường không lớp không làm được: khung cắt chữ
luôn trả `Error::Budget` không kèm ảnh (`offscreen_result` khi `over_budget` tăng). Thay bằng A/B bộ đếm: lớp `o = 1`
bỏ đúng số ký tự/glyph như vẽ thẳng (`over_budget` +869.184 cả hai, tức vẽ cùng phần đầu); lớp `o = 0,5` (L7) +869.185,
nhiều hơn 1 vì quad ghép của lớp không còn chỗ (chỉ in, không khẳng định); và `content_bounds_cut_text_to_room` cho biên
theo phần đầu. (b) Phép RAM đỉnh đo trong tiến trình con: lần đầu đo trong tiến trình test (đặt lại đỉnh qua
`/proc/self/clear_refs`), gate song song đỏ giả (+108 MiB với chuỗi đã cắt đúng 131.072, do test khác cùng tiến trình).
Nay tiến trình cha chạy (i)–(iii), rồi trên Linux chạy chính binary test (`--exact`, biến `MACON_LAYER_LONG_TEXT_PEAK`)
và giữ khoá GPU (`lock_gpu`) suốt lúc con chạy, nên không có hai tiến trình vẽ GPU cùng lúc. Ngoài Linux chỉ (i)–(iii).

**Test** (home1, llvmpipe, `MACON_REQUIRE_GPU=1`): đỏ trước sửa như bảng. Trên `6a61685` (bản sao):
`cargo test -p macon-engine --lib --locked -- offscreen::layer_tests gpu::layer_plan_tests::content_bounds_cut_text_to_room
--nocapture` (song song): 33 passed, 0 failed; tiến trình con: lớp `o = 1` (L4) `longest_shaped=131072` (cap 131072,
vẽ thẳng 130816), RAM đỉnh 129,7 → 179,7 MiB (+50); lớp `o = 0,5` (L7) 131072, 167,3 → 195,3 MiB (+28).

**Đột biến** (`python3 -u changes/WP-LAYER/mut_b4.py .` trên bản sao của `6a61685`, home1): baseline 32/32 xanh,
`MUT_SUMMARY killed=31/31 survived=0 compile_error=0 invalid=0 timeout=0`, mã thoát 0. M1–M29 vẫn bị bắt (điểm vá
khớp mã mới, self-test `test_each_patch_matches_once`); mới:

| # | Đột biến | Test đỏ |
|---|---|---|
| M30 | lượt biên dàn cả chuỗi chữ (`layer_bounds::text_bounds` bỏ cắt) | `layer_long_text_small_budget_cut_before_layout` |
| M31 | bộ vẽ lớp truyền chỗ không giới hạn cho lượt biên (`Gpu::add_layer`) | `layer_long_text_small_budget_cut_before_layout` |

Lượt đột biến đầu trên `617c9d2` dừng ở baseline (phép RAM trong cùng tiến trình đỏ giả như trên), không tính.

**A/B I-L1** (home1, llvmpipe; `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab --
--ignored --nocapture --test-threads=1`, rồi `sha256sum *` trong `target/tmp/rt1-ab`): A = `origin/main` `cc196e8`,
B = `617c9d2` (gồm mục 1 và 4; sau đó chỉ tệp test `#[cfg(test)]` đổi), cả hai cộng bản vá thăm dò không commit của
fix1. Hai cây `2 passed`, mỗi cây 164 tệp; hai bảng `sha256sum` bằng nhau (`cmp`): **164/164 bằng nhau**. Bảng 82 dòng
ảnh/lỗi có sha256 `9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906`, đúng bảng của b4; 82 `.stats`
có 82 sha256 khác nhau.

**Gate** (home1, trên `6a61685`; commit sau chỉ đổi tài liệu này): `set -o pipefail && cargo fmt --check && cargo
clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
--locked && cargo test --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" &&
python3 tools/check_boundaries.py`: 37 dòng `test result: ok` (crate: 1.260 passed, 13 ignored), 0 dòng
`FAILED`/`panicked`/`error`, `Ranh giới kiến trúc: OK`, `REMOTE_EXIT=0`. Lượt gate đầu trên `617c9d2` đỏ (phép RAM
trong cùng tiến trình, như trên). Cục bộ: `cargo fmt --check`, `python tools/generate_codemap.py --check` khớp,
`check_boundaries.py` OK, `check_user_docs.py` OK, `python -m unittest discover -s tools` 307 OK,
`python -m unittest discover -s changes/WP-LAYER` 16 OK.

**Chưa kiểm:** chi phí CPU của lượt biên với chữ dài khi ngân sách mặc định (không giới hạn: không cắt, như đường vẽ);
phép RAM trên Windows (chỉ Linux); biên độ của phép RAM (+50 MiB so với ngưỡng 64 MiB, cùng ngưỡng với
`tests/budget_peak.rs`) chưa đo nhiều lần; job `wasm` không chạy (đổi chỉ nằm trong `gpu/`, `text/` và test).

## Nhật ký sửa layerb4-fix4

Nguồn: review Codex layerb4-r4 trên PR #199 (HEAD `19c65c9`; 0 chặn, 3 "nên sửa", 2 "nhỏ"). Cơ chế bản chụp hạch toán
phát lại (fix2) và cắt chữ theo ngân sách (fix3) không bị phản đối và không đổi. Loại lỗi của vòng này: hai nơi tính
cùng một thứ mà lệch nhau (lượt biên và đường vẽ). Gốc chung xử lý một lần: quy tắc "nội dung nào được tính vào biên
của lớp ở b4" viết ở ghi chú thực thi 14 (trên) và ở đầu `gpu/layer_bounds.rs`, với MỘT định nghĩa dùng chung:
`layer_bounds::Nesting::draws` + hằng `DRAW_NESTING` (b4: `OneLevel`) quyết lá nào trong nội dung lớp được vẽ ở cấp
lớp đó; `Gpu::add_list` (nội dung lớp) bỏ và đếm `nested_skipped` đúng những lá đó, `content_bounds(.., DRAW_NESTING)`
bỏ qua đúng những lá đó. Hai bản quy tắc độc lập trước đây (nhánh `Viewport` của `add_list` và đầu `add_layer` kiểm
`in_layer`; lượt biên thì luôn cộng) bị thay bằng một kiểm ở đầu vòng của `add_list`.

| Mục | Phát hiện | Kiểm, tái hiện (đỏ trước sửa) | Sửa |
|---|---|---|---|
| 1 | Lượt biên cộng biên viewport (`proven(out, b)`) và duyệt nội dung lớp con trong nội dung lớp, đường vẽ b4 bỏ chúng (`nested_skipped`): `V` phình, kiểm trước dựng thiếu, lùi | Đúng (mã: `layer_bounds.rs` nhánh `Viewport`/`Layer`; `draw.rs` nhánh `Viewport` khi `in_layer`; `add_layer` khi `in_layer`). Chọn theo kế hoạch: 3.1 nói b4–b5 không vẽ viewport/lớp trong nội dung lớp; 3.6 chỉ đòi lượt biên **bảo thủ** (cận trên của mực), nên biên chỉ cần phần được vẽ (căn cứ chi tiết ở ghi chú 14). Tái hiện bằng test mục 2 trên `13c250e` (test trước sửa), home1 llvmpipe: ca viewport đỏ, `(layers, fallbacks, nested_skipped) = (0, 1, 1)` thay `(1, 0, 1)` (lớp lùi L5) | `Nesting`/`DRAW_NESTING` dùng chung (trên). `content_bounds` nhận thêm `nesting`; bộ vẽ truyền `DRAW_NESTING`; cây kế hoạch của b3 (test, mô hình V1) truyền `Nesting::Full` (chỉ có trong test). `add_layer` còn bỏ lớp trong nội dung VIEWPORT (`!allow_viewports`, ghi chú 1), `debug_assert!(!in_layer)` |
| 2 | `layer_b4_skips_nested_content` chưa kiểm ca nội dung bị bỏ làm target lớn ra và lớp lùi vì thiếu ngân sách | Đúng | `layer_b4_nested_content_not_in_bounds` (đỏ trước sửa như mục 1): lớp `o = 0,5` chứa hai rect chồng nhau và viewport (ca 1) hoặc lớp con (ca 2) phủ cả đích 96 × 64; ngân sách GPU = phần giữ + `bytes(V)` của hai rect + 1.024. Kỳ vọng: L7, `V` = target = hộp bao hai rect [8, 8]–[56, 40], `targets_created == 1`, `transient_peak_bytes == bytes(V)`, không lùi, `nested_skipped == 1`, ảnh bằng lớp chỉ chứa hai rect (ngân sách mặc định) từng byte và KHÁC ảnh lùi (hai rect nhân 0,5 riêng). `content_bounds_contains_ink` chạy mỗi ca với cả `Nesting::Full` và `DRAW_NESTING` (oracle một tầng viết riêng, không gọi `Nesting`): biên chặt ở 975 ca một tầng, 1.126/3.000 ca có biên khác giữa hai quy tắc |
| 3 | Chuỗi bị cắt mà phần đầu được giữ không sinh glyph: `has_text = false`, lớp chỉ chứa chữ bị cull L3 trước khi đường vẽ ghi `over_budget` phần bị cắt | Đúng, tái hiện được với dòng trống (`\n` không sinh glyph trong cosmic-text; khoảng trắng CÓ glyph nên không tái hiện). Trên `13c250e`: `content_bounds_cut_glyphless_prefix_has_text` (CPU: 6 `\n` + "WWW", chỗ 5 instance) đỏ; `layer_text_cut_glyphless_prefix_not_culled` (64 `\n` + 16 "W", đích 16 × 16, ngân sách CPU = ảnh + 4 quad) đỏ: lớp `o = 1` đi L3, `over_budget` +0 (vẽ thẳng +76), khung `Ok` thay `Error::Budget` | Cờ chữ = glyph trong phần đầu được dàn HOẶC chuỗi bị cắt theo `room` (`text_bounds`; cùng `budget_cut` với đường vẽ, chỗ của đường vẽ không vượt `room` nên đường vẽ chắc chắn cắt và ghi). Sau sửa: `o = 1` L4, +76 (= vẽ thẳng); `o = 0,5` L6 (dựng, mực rỗng, chẩn đoán của lần dựng giữ), +77 (thêm 1 vì quad ghép giữ chỗ), cả hai `Error::Budget` |
| 4 (nhỏ) | Test RAM gọi tiến trình con bằng `.output()` không hạn; watchdog `abort()` không thu hồi tiến trình con | Đúng. Không tái hiện bằng test đỏ (cần tiến trình con treo thật); thay bằng test bảo vệ và đột biến M35, M36 | `gpu::run_test_child` (`gpu/lock.rs`, chỉ test): stdout/stderr đọc trên luồng riêng, chờ có hạn (`try_wait` mỗi 20 ms), quá hạn thì kill + wait và trả `Err`; tiến trình con nằm trong danh sách `TEST_CHILDREN` suốt lúc chạy, huỷ `ChildGuard` (cả khi test panic) thì kill + wait; watchdog (`test_gpu`, `test_watchdog`) gọi `abort_reaping_children` (kill + wait mọi tiến trình con trong danh sách) trước `abort()`. Test RAM dùng hạn 200 s (dưới hạn chạy 300 s của watchdog). Test: `test_child_killed_after_deadline` (con thoát trong hạn: đầu ra như `output`; con ngủ 60 s, hạn 1 s: `Err` sau < 30 s), `test_child_reaped_when_test_panics` (panic khi giữ `ChildGuard`: pipe đóng < 30 s, gỡ khỏi danh sách) |
| 5 (nhỏ) | Tài liệu `encode_translated` mô tả khoá dedupe thiếu `alpha` của `PaintKey` | Đúng | Sửa mô tả: khoá là `PaintKey` (bảng stop, cờ, header, hệ số alpha của `place`) |

**Hành vi đổi ở cảnh có lớp lồng.** Chỉ `V` (và target) của lớp có nội dung lồng nhỏ lại về phần được vẽ; ảnh không đổi
vì phần bị bỏ không có mực. `layer_b4_skips_nested_content`: `V` từ [8, 4]–[64, 20] (hợp rect, viewport và lớp con, 56 ×
16) còn [8, 4]–[24, 20] (rect, 16 × 16; tính từ toạ độ của cảnh ở scale 1, không đo), `nested_skipped == 2`, `layers ==
1` và ảnh bằng cảnh chỉ có rect như trước. Lớp có nội dung lồng mà trước đây lùi vì `V` phình nay có target (mục 2).
Cảnh không có lớp lồng: không đổi (A/B dưới). Chưa có cảnh nào của bộ A/B chứa lớp (lớp là `pub(crate)`).

**Còn lại của mục 3 (đã đóng ở layerb4-fix5 mục 1, PM quyết):** chuỗi vừa hạn ngân sách (lượt biên không cắt) và
không có glyph nào, mà lúc vẽ chỗ còn lại nhỏ hơn hạn nên đường vẽ vẫn cắt: lớp chỉ chứa chuỗi đó bị cull L3 trong khi
vẽ thẳng ghi `over_budget`. Nay mọi chuỗi không rỗng là chữ (3.6).

**Test** (home1, llvmpipe, `MACON_REQUIRE_GPU=1`, bản sao của `e89ec04`): `cargo test -p macon-engine --lib --locked --
offscreen::layer_tests gpu::layer_plan_tests gpu::lock::tests --nocapture --test-threads=1`: 52 passed, 0 failed.
Tiến trình con của test RAM: lớp `o = 1` (L4) RAM đỉnh 130,1 → 179,9 MiB, lớp `o = 0,5` (L7) 167,5 → 195,5 MiB.

**Đột biến** (`python3 -u changes/WP-LAYER/mut_b4.py .` trên bản sao của `e89ec04`, home1; bộ test của kit thêm
`gpu::lock::tests::test_child`): baseline 37/37 xanh, `MUT_SUMMARY killed=36/36 survived=0 compile_error=0 invalid=0
timeout=0`, mã thoát 0. M1–M31 vẫn bị bắt (M13 đổi điểm vá sang kiểm ở đầu vòng của `add_list`); mới:

| # | Đột biến | Test đỏ |
|---|---|---|
| M32 | lượt biên cộng lại biên của nội dung lồng mà đường vẽ bỏ (`layer_bounds.rs`: bỏ kiểm `nesting.draws`) | `layer_b4_nested_content_not_in_bounds` |
| M33 | hằng `DRAW_NESTING` đổi sang `Full` (b4 vẽ lồng) | `layer_b4_nested_content_not_in_bounds`, `layer_b4_skips_nested_content` |
| M34 | chuỗi bị cắt mà phần đầu không glyph không đặt cờ chữ (`text_bounds`) | `layer_text_cut_glyphless_prefix_not_culled` |
| M35 | chờ tiến trình con không hạn (`run_test_child`) | `test_child_killed_after_deadline` |
| M36 | thu hồi tiến trình con chỉ wait, không kill (`reap`) | `test_child_killed_after_deadline`, `test_child_reaped_when_test_panics` |

**A/B I-L1** (home1, llvmpipe; `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab --
--ignored --nocapture --test-threads=1`, rồi `sha256sum *` trong `target/tmp/rt1-ab`): A = `origin/main` `1f99b1f`,
B = `e89ec04`, cả hai cộng bản vá thăm dò không commit của fix1. Hai cây `2 passed`, mỗi cây 164 tệp; hai bảng bằng
nhau (`cmp`): **164/164 bằng nhau**. Bảng 82 dòng ảnh/lỗi có sha256
`9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906` (như b4, fix1–fix3); 82 `.stats` có 82 sha256 khác
nhau.

**Gate** (home1, trên `e89ec04`; commit sau chỉ đổi tài liệu này): `set -o pipefail && cargo fmt --check && cargo
clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
--locked && cargo test --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" &&
python3 tools/check_boundaries.py`: 37 dòng `test result: ok` (crate: 1.280 passed, 13 ignored), 0 dòng
`FAILED`/`panicked`/`error`, `Ranh giới kiến trúc: OK`, `REMOTE_EXIT=0`. Cục bộ: `cargo fmt --check`,
`python tools/generate_codemap.py --check` khớp, `check_boundaries.py` OK, `check_user_docs.py` OK,
`python -m unittest discover -s tools` 307 OK, `python -m unittest discover -s changes/WP-LAYER` 16 OK.

**Chưa kiểm:** phần còn lại của mục 3 (trên; đóng ở fix5); đường `abort_reaping_children` của watchdog không có test
(cần tiến trình test bị abort thật; nó gọi cùng hàm `reap` mà `test_child_reaped_when_test_panics` kiểm); test tiến
trình con chỉ chạy trên Linux (home1), chưa chạy trên Windows; hiệu năng (như fix1–fix3); vế bộ đếm của I-L1 theo
baseline b0; job `wasm` không chạy (đổi chỉ trong `gpu/` và test).

## Nhật ký sửa layerb4-fix5

Nguồn: review Codex layerb4-r5 trên PR #199 (HEAD `da3e953`; 1 chặn, 4 "nên sửa", 1 nhỏ). Vòng này ưu tiên hội tụ (PM):
xoá bớt thay vì gia cố. Bản chụp hạch toán phát lại (fix2), cắt chữ theo ngân sách ở lượt biên (fix3) và quy tắc lồng
chung `Nesting::draws` (fix4) không đổi.

| Mục | Phát hiện | Kiểm, tái hiện (đỏ trước sửa) | Sửa |
|---|---|---|---|
| 1 (chặn) | Cờ chữ `extent.glyphs \|\| cut`: chuỗi không glyph vừa hạn ngân sách nhưng vượt chỗ CÒN LẠI lúc vẽ bị cull L3, vẽ thẳng vẫn ghi `over_budget` và trả `Error::Budget` (vi phạm I-L1); nhật ký fix4 ghi còn mở | Đúng. Thêm một ca cùng gốc: cỡ chữ không hợp lệ (vd. 0) thì `layout_extent` trả `None`, lượt biên không đặt cờ, trong khi `queue_text` cắt và ghi `over_budget` TRƯỚC khi dàn. Trên `697724c` (test trước sửa), home1 llvmpipe: `layer_glyphless_text_past_room_matches_direct` đỏ: lớp `o = 1` đi L3, `(Error::Budget, over_budget+=) = (false, 0)`, vẽ thẳng `(true, 2)`; `content_bounds_cut_glyphless_prefix_has_text` đỏ ở ca cỡ 0 (`REMOTE_EXIT=101`) | Quyết định PM: chuỗi KHÔNG rỗng là chữ cho cull L3, có glyph hay không (3.6 và ghi chú 14 sửa theo; lý do: I-L1 ưu tiên, lượt biên không biết chỗ còn lại lúc vẽ; giá: lớp chỉ chứa chữ không glyph làm phẳng hay dựng rồi cull L6 thay cho cull L3, hiếm). `text_bounds`: cờ = `!text.is_empty()`, cả khi cỡ chữ không hợp lệ (ước lượng `None`); bỏ trường `TextExtent::glyphs` (không còn ai đọc). Test: `layer_glyphless_text_past_room_matches_direct` ("WWWW" trước lớp tiêu thụ chỗ, rồi lớp chỉ chứa 6 `\n`, ngân sách CPU = ảnh + 8 quad; "WWWW" một mình và dòng trống một mình đều `(false, 0)`): sau sửa `o = 1` L4 `(true, 2)` = vẽ thẳng; `o = 0,5` L6 `(true, 3)` (thêm 1 vì quad ghép, như fix4). Test CPU: chỉ dòng trống và cỡ 0 có cờ, chuỗi rỗng không; oracle của `content_bounds_contains_ink` theo cùng quy tắc |
| 2 (nên sửa ×3) | `gpu/lock.rs`: `spawn` trước khi đăng ký `TEST_CHILDREN`; `swap_remove` trước `reap`; `wait`/`join` không hạn, kết quả `kill` bị bỏ | Đúng theo mã (chưa tái hiện thực nghiệm) | Quyết định PM: không gia cố; XOÁ phép đo RAM đỉnh (iv) của `layer_long_text_small_budget_cut_before_layout` và toàn bộ bộ máy chỉ phục vụ nó: `run_test_child`, `TEST_CHILDREN`, `ChildGuard`, `Readers`, `abort_reaping_children` (watchdog lại gọi thẳng `abort()`), ba test `test_child_*`, `peak_ram_mib`/`reset_peak_ram_mib`, `LONG_TEXT_PEAK_ENV`, `LONG_TEXT_CHILD_LIMIT`, `LONG_TEXT_RAM_LIMIT_MIB`, đột biến M35, M36 và `gpu::lock::tests::test_child` trong bộ test của kit. `gpu/lock.rs` lấy lại nguyên bản `origin/main` (`git diff origin/main -- crates/macon-engine/src/gpu/lock.rs` rỗng). Lý do: phép RAM đỏ giả trên CI (+68 MiB, home1 +50 MiB) và kéo theo hạ tầng test có race; (i) đo đúng nguyên nhân (độ dài chuỗi được dàn ≤ `cap`) nên đủ, cùng (ii) `Error::Budget` và (iii) A/B bộ đếm với vẽ thẳng, không phụ thuộc môi trường. Số đo lịch sử (+233 MiB trước sửa fix3) vẫn là bằng chứng của lần tái hiện lỗi (nhật ký fix3) |
| 3 (nên sửa) | Số liệu gate/đột biến của fix4 thuộc `e89ec04`, chưa có bằng chứng M30 vẫn bị bắt ở HEAD (sau khi `da3e953` nới ngưỡng RAM) | Đúng | Chạy lại toàn bộ kit, A/B ảnh và gate ở HEAD mới (dưới): M30, M31 bị bắt bởi (i)–(iii), không còn phép RAM |
| 4 (nhỏ) | Tài liệu `layout_extent` nói lần vẽ sau trúng bộ nhớ đệm, nhưng chuỗi dài hơn `LAYOUT_CACHE_MAX_TEXT` (16 KiB) không vào bộ nhớ đệm | Đúng (`build_layout` gọi thẳng `shape_layout`) | Sửa mô tả điều kiện |

**Test và đột biến** (home1, llvmpipe, `MACON_REQUIRE_GPU=1`, bản sao của `ec587e7`): `cargo test -p macon-engine --lib
--locked -- offscreen::layer_tests gpu::layer_plan_tests --nocapture --test-threads=1`: 41 passed, 0 failed; lớp chữ
dài `o = 1` (L4) và `o = 0,5` (L7) `longest_shaped=131072` (cap 131072, vẽ thẳng 130816), `over_budget` +869.184 (=
vẽ thẳng) và +869.185. Rồi `python3 -u changes/WP-LAYER/mut_b4.py .`: baseline 35/35 xanh, `MUT_SUMMARY killed=35/35
survived=0 compile_error=0 invalid=0 timeout=0`, `REMOTE_EXIT=0`. M1–M33 bị bắt như fix4 (M30 đổi điểm vá sang
`let Some(extent) = .. else`); M30, M31 bởi `layer_long_text_small_budget_cut_before_layout` (không còn RAM); M34 viết
lại theo mã mới (cờ chỉ theo glyph của phần đầu được dàn); M35, M36 bỏ cùng bộ máy của chúng (mã không dùng lại); mới:

| # | Đột biến | Test đỏ |
|---|---|---|
| M34 | cờ chữ chỉ theo glyph của phần đầu được dàn (`text_bounds`) | `layer_glyphless_text_past_room_matches_direct`, `layer_text_cut_glyphless_prefix_not_culled` |
| M37 | cờ chữ theo glyph HOẶC cắt (quy tắc fix4) | `layer_glyphless_text_past_room_matches_direct` |

**A/B I-L1** (home1, llvmpipe; `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab --
--ignored --nocapture --test-threads=1`, rồi `sha256sum *` trong `target/tmp/rt1-ab`): A = `origin/main` `1f99b1f`,
B = `ec587e7`, cả hai cộng bản vá thăm dò không commit của fix1. Hai cây `2 passed`, mỗi cây 164 tệp; hai bảng bằng
nhau (`cmp`): **164/164 bằng nhau**. Bảng 82 dòng ảnh/lỗi có sha256
`9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906` (như b4, fix1–fix4); 82 `.stats` có 82 sha256 khác
nhau.

**Gate** (home1, trên `ec587e7`; commit sau chỉ đổi tài liệu này): `set -o pipefail && cargo fmt --check && cargo
clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
--locked && cargo test --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" &&
python3 tools/check_boundaries.py`: 37 dòng `test result: ok` (crate: 1.278 passed, 13 ignored; fix4 1.280, bỏ 3 test
`test_child_*`, thêm 1), 0 dòng `FAILED`/`panicked`/`error`, `Ranh giới kiến trúc: OK`, `REMOTE_EXIT=0`. Cục bộ:
`cargo fmt --check`, `python tools/generate_codemap.py --check` khớp, `check_boundaries.py` OK, `check_user_docs.py`
OK, `python -m unittest discover -s tools` 307 OK, `python -m unittest discover -s changes/WP-LAYER` 16 OK.

**Chưa kiểm:** RAM đỉnh của lượt biên với chữ dài (bỏ có chủ đích, trên); chi phí của lớp chỉ chứa chữ không glyph
(làm phẳng hay dựng thay cull L3) chưa đo; hiệu năng (như fix1–fix4); vế bộ đếm của I-L1 theo baseline b0; job `wasm`
không chạy (đổi chỉ trong `gpu/`, `text/` và test); kiểm thử Windows.

## Nhật ký sửa layerb4-fix6

Nguồn: review Codex layerb4-r6 trên PR #199 (HEAD `d97b59a` = fix5 + gộp `origin/main` `d63d8dd`; 0 chặn, 3 "nên sửa",
2 nhỏ). Vòng cuối trước khi merge, ưu tiên hội tụ (PM): không thêm cơ chế mới. Bản chụp hạch toán phát lại (fix2), cắt
chữ theo ngân sách (fix3), `Nesting::draws`/`DRAW_NESTING` (fix4) và quy tắc "chuỗi không rỗng là có chữ" (fix5) không
đổi.

| Mục | Phát hiện | Kiểm, tái hiện (đỏ trước sửa) | Sửa |
|---|---|---|---|
| 1 (nên sửa) | Cache glyph chạm `MAX_CACHE_ENTRIES` (4.096) ở lần dựng đầu thì lần phát lại gặp cổng `slots.len() >= MAX_CACHE_ENTRIES` ở đầu `queue_text` và bỏ cả primitive chữ, kể cả chữ mà lần dựng đầu đã vẽ được; cờ `atlas_full` bị đặt | Đúng. Cổng ở mức primitive chặn cả TRA CỨU glyph đã nạp (trần lẽ ra chỉ chặn chèn mục mới, đã có ở `slot`). Test `layer_replay_glyph_cache_at_cap` (lớp `o = 0,5` chứa rect và 79 đoạn chữ, mỗi đoạn một cỡ, tối đa 52 chữ cái khác nhau: đúng 4.096 hay 4.097 khoá glyph; năm dòng của `REPLAY_MODES`). Trên `d97b59a` + test, home1 llvmpipe: đỏ `L9, 4096 glyph: glyphs_dropped, texts_skipped` `left: (0, 79)` `right: (0, 0)` (L7 qua tiền đề: cache 4.096 mục, 0 bỏ): lần phát lại bỏ cả 79 đoạn chữ | (**Thay ở layerb4-fix7**: cách sửa này đổi cả đường không lớp, vi phạm I-L1; fix7 giữ cổng của `main` ngoài lần phát lại, `docs/SDK.md` về bản `main`.) `queue_text`: cổng chỉ bỏ nguyên khối khi cache đầy VÀ đã từ chối glyph mới trong khung (`atlas_full`); cache vừa chạm trần thì vẫn dàn, glyph đã nạp tra được. `atlas_full` chuyển từ "giữ" sang "khôi phục" trong `TextMark` (bảng `gpu/context/replay.rs`): lần phát lại gặp lại đúng các glyph bị từ chối của nội dung nó nên tự đặt lại cờ; giữ cờ thì ở ca vượt trần (4.097) lần phát lại vẫn bỏ cả chữ. Đường không lớp: chỉ khác ở khung mà cache chạm trần đúng lúc không từ chối glyph nào (trước: primitive chữ kế tiếp bị bỏ nguyên khối dù glyph đã nạp; nay vẽ được); tổng glyph bỏ của `glyph_cache_is_capped_inside_a_single_frame_and_drops_are_reported` không đổi (1.904). `docs/SDK.md` mô tả lại trần cache |
| 2 (nên sửa) | Lớp chỉ chứa viewport hay lớp con có biên rỗng (`!nesting.draws`), D-L cull L3 trước `add_list` nên `nested_skipped = 0`, trong khi 3.1 nói phần tử lồng bị bỏ và đếm | Đúng. Quyết định PM: theo I-L1. Vẽ thẳng các phần tử đó thì chúng ĐƯỢC vẽ, lớp b4 bỏ chúng, nên L3 phải đếm cùng số với khi nội dung lớp được vẽ (L4–L10 qua `add_list`); L6 (cull sau dựng) đã đếm vì có dựng. Test `layer_b4_nested_only_culled_counts_same` (A/B bộ đếm: nội dung chỉ có viewport; lớp con; cả hai trong `Clip`; hai viewport cùng `Clip` ngoài đích; viewport trong `Clip` ngoài đích, so với cùng nội dung thêm một rect, L7). Trên `d97b59a` + test: đỏ `viewport: L3, nested_skipped` `left: 0` `right: 1` | `layer_bounds::nested_skipped`: đếm lá mà `Nesting::draws` trả `false`, duyệt như `Gpu::add_list` (clip giao rỗng không duyệt, segment tại chỗ), trong clip `K ∩ S` như đường vẽ; `add_layer` cộng nó ở nhánh L3. L1 (`o = 0`) và L2 (ngoài vùng vẽ) không duyệt nội dung (vẽ thẳng cũng không thấy gì), không đếm. Sửa 3.1 cho khớp |
| 3 (nên sửa) | Bằng chứng A/B, đột biến, gate ghi cho `ec587e7`; HEAD đã gộp shader `rect.wgsl`, `shadow.wgsl`, `paint_rect.wgsl` từ main | Đúng | Chạy lại cả ba trên HEAD mã cuối của vòng này (dưới). Cổng GPU Windows mới của CI (job `gpu`, WARP) không chạy được ở đây: CI kiểm |
| 4 (nhỏ) | Tài liệu gọi bộ đếm `nested_in_layer_skipped`, trường thật là `nested_skipped` | Đúng (`gpu/draw/layer.rs`) | Đổi mọi chỗ trong tài liệu này sang `nested_skipped` |
| 5 (nhỏ) | `test_mut_b4.py`: test timeout đòi cháu khởi động và ghi PID trong 5 s; máy CI quá tải làm assertion đỏ trước khi kiểm timeout | Đúng. Tái hiện cục bộ: thêm `time.sleep(8)` trước khi con tạo cháu thì bản cũ đỏ (`cháu chưa được tạo trước khi quá giờ`) | `run_tree` đồng bộ theo tín hiệu sẵn sàng: con ghi PID cháu bằng tệp tạm rồi đổi tên; lần `communicate` đầu của `run` thăm dò tệp đó (mỗi 50 ms, tối đa `READY_S` = 120 s) rồi mới bắt đầu đồng hồ `timeout`; thời gian đo tính từ lúc sẵn sàng. Bản mới với cùng độ trễ 8 s: xanh |

Đột biến mới (bộ kit `changes/WP-LAYER/mut_b4.py`):

| # | Đột biến | Test đỏ |
|---|---|---|
| M38 | cổng cache đầy chỉ theo số mục (như trước sửa) | `layer_replay_glyph_cache_at_cap` |
| M39 | `atlas_full` không khôi phục khi phát lại | `layer_replay_glyph_cache_at_cap` (ca 4.097) |
| M40 | L3 không đếm nội dung lồng | `layer_b4_nested_only_culled_counts_same` |

M1–M37 bị bắt như fix5; M32, M33 nay bị bắt thêm bởi `layer_b4_nested_only_culled_counts_same`.

**Test, đột biến** (home1, llvmpipe, `MACON_REQUIRE_GPU=1`, bản sao của `afa19b2`): trước khi chạy kit, `cargo test -p
macon-engine --lib --locked -- offscreen::layer_tests gpu::layer_plan_tests --test-threads=1`: 43 passed, 0 failed
(fix5 41, thêm 2); `cargo test -p macon-engine --locked --test budget -- glyph_cache`: 1 passed. Rồi `python3 -u
changes/WP-LAYER/mut_b4.py .`: baseline xanh, `MUT_SUMMARY killed=38/38 survived=0 compile_error=0 invalid=0
timeout=0`, `REMOTE_EXIT=0`.

**A/B I-L1** (home1, llvmpipe; `MACON_REQUIRE_GPU=1 cargo test -p macon-engine --locked --test offscreen rt1_ab --
--ignored --nocapture --test-threads=1`, rồi `sha256sum *` trong `target/tmp/rt1-ab`): A = `origin/main` `f619a08`
(khác `d63d8dd` đã gộp chỉ ở `README.md`), B = `afa19b2`, cả hai cộng bản vá thăm dò không commit của fix1. Hai cây `2
passed`, mỗi cây 164 tệp; hai bảng bằng nhau (`cmp`): **164/164 bằng nhau**, gồm cả shader gộp từ main (`rect.wgsl`,
`shadow.wgsl`, `paint_rect.wgsl`). Bảng 82 dòng ảnh/lỗi có sha256
`9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906` (như b4, fix1–fix5); 82 `.stats` có 82 sha256 khác
nhau.

**Gate** (home1, trên `afa19b2`; commit sau chỉ đổi tài liệu này): `set -o pipefail && cargo fmt --check && cargo
clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
--locked && cargo test --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" &&
python3 tools/check_boundaries.py && echo GATE_ALL_OK`: 37 dòng `test result: ok` (crate: 1.281 passed, 13 ignored), 0
dòng `FAILED`/`panicked`/`error`, `Ranh giới kiến trúc: OK`, `GATE_ALL_OK`, `REMOTE_EXIT=0`. Cục bộ: `cargo fmt
--check`, `python tools/generate_codemap.py --check` khớp, `check_boundaries.py` OK, `check_user_docs.py` OK, `python -m
unittest discover -s tools` 307 OK, `python -m unittest discover -s changes/WP-LAYER` 16 OK.

**Chưa kiểm:** cổng GPU Windows (job `gpu`, WARP) của CI: không chạy được ở đây, CI kiểm; hiệu năng của cổng cache mới
ở khung chạm trần (primitive chữ sau lúc chạm trần mà chưa từ chối glyph nào nay được dàn: chưa đo, chỉ xảy ra ở khung
cache đầy); hiệu năng (như fix1–fix5); vế bộ đếm của I-L1 theo baseline b0; job `wasm` không chạy (đổi chỉ trong `gpu/`,
test và tài liệu); kiểm thử Windows của bộ kit chỉ phần self-test Python (16 OK).

## Nhật ký sửa layerb4-fix7

Nguồn: review Codex layerb4-r7 trên PR #199 (HEAD `d49f137` = fix6 + gộp `origin/main` `f619a08`; 1 chặn, 4 "nên
sửa"). Nguyên tắc tối thượng (I-L1, chủ dự án duyệt): khung không có lớp cho ảnh từng byte và mọi bộ đếm có sẵn bằng
`origin/main`; mọi thay đổi hành vi của b4 nằm trong đường lớp (dựng, phát lại, lùi). Mỗi mục kiểm với mã thật; không
mục nào bị bác bỏ.

| Mục | Phát hiện | Kiểm, tái hiện (đỏ trước sửa) | Sửa |
|---|---|---|---|
| 1 (chặn) | fix6 mục 1 thêm `self.atlas_full &&` vào cổng cache đầy của `queue_text` cho MỌI đường: khung không lớp mà cache vừa đủ 4.096 mục vẽ primitive chữ kế tiếp, `main` bỏ nó (`texts_skipped`) | Đúng (`git diff origin/main -- gpu/text_render.rs`; chính nhật ký fix6 ghi "đường không lớp: chỉ khác ở khung …"). Test tích hợp `glyph_cache_cap_without_layers_matches_main` (`tests/budget.rs`, chỉ API công khai): khung không lớp có 4.095, 4.096, 4.097 khoá glyph rồi "AB" đã nạp; số mong đợi suy từ mã `main` (4.095: `Ok`, 0/0, ảnh bằng cảnh có "AB" đứng đầu; 4.096: `Error::Device`, `texts_skipped` 1; 4.097: `Error::Device`, 1 glyph bỏ, 1 primitive bỏ; số mục cache 4.095/4.096/4.096). Cách so với `main`: chạy NGUYÊN VĂN tệp `budget.rs` mới trên cây `git archive origin/main` (`f619a08`) và trên HEAD cũ `d49f137`, cùng một lượt home1: `origin/main` xanh (`1 passed`), `d49f137` đỏ `4096 khoá: …` `left: (0, 0, 0, 0, 4096)` `right: (0, 1, 0, 0, 4096)`. Thêm A/B đầy đủ bộ đếm của ba ca (Phụ lục B) | `queue_text` giữ đúng cổng của `main` (`slots.len() >= MAX_CACHE_ENTRIES`) ngoài lần phát lại. Lần phát lại dùng đường tra riêng, chỉ bật giữa `Gpu::begin_replay` và `Gpu::end_replay`: `TextRenderer::replay_entries` = số mục cache mà lần dựng đầu có tại cùng điểm (bắt đầu bằng số mục lúc chụp, `TextMark::entries`; mỗi mục lần phát lại tra hay chèn nâng nó lên ít nhất thứ tự chèn + 1; mục cache mang thứ tự chèn, `Cached::order`). Cổng của lần phát lại so số đó, nên lặp lại đúng quyết định của lần dựng đầu: không bỏ chữ lần dựng đầu đã vẽ (ca r6), bỏ đúng chữ lần dựng đầu đã bỏ (ca mới "4.096 rồi AB" của `layer_replay_glyph_cache_at_cap`). `atlas_full` vẫn "khôi phục" (bảng `gpu/context/replay.rs`) nhưng không còn ở cổng. `docs/SDK.md` về đúng bản `main` (`git diff origin/main -- docs/SDK.md` rỗng). Dòng fix6 mục 1 ghi chú "thay ở fix7" |
| 2 | `add_layer` gọi `content_bounds` (có thể dàn chữ qua `layout_extent`) TRƯỚC `decide`, kể cả lớp L2 (ngoài vùng vẽ) mà tài liệu ghi "không duyệt nội dung" | Đúng. `layer_outside_draw_area_does_not_shape_text` (lớp `o = 0,5` có hình [40, 4]–[60, 28] trong clip [0, 0]–[32, 32], chứa rect và "Ag"; `TextSystem` mới): trên `d49f137` đỏ `L2: (shapes, layout_cache_hits)` `left: (1, 0)` `right: (0, 0)` | `add_layer` dựng `LayerFacts` với biên rỗng, rồi chỉ chạy lượt biên khi `o > 0` và `SKD = S ∩ K ∩ D ≠ ∅`: L1, L2 không đọc biên (bảng D-L), nên quyết định của mọi dòng không đổi; L3–L10 vẫn tính biên như trước (mọi test D-L, `layer_*` xanh). Doc của `content_bounds` ghi điều kiện này |
| 3 | Nghiệm thu vế bộ đếm của I-L1 dựa trên 82 `.stats` của bản vá thăm dò không commit; tiêu chí theo baseline b0 vẫn mở | Đúng | Phụ lục B (mới): từng bước, cây A/B, lệnh, cách so; bản vá thăm dò v2 (`probe.py`, bản fix1 cộng test `rt1_ab_glyph_cap` cho 3 ca biên cache glyph) và kịch bản `ab.sh` dán nguyên văn; không thêm mã vào cây, không `pub`. Ghi chú thực thi 11, bảng bất biến (I-L1) và hàng b4: vế bộ đếm theo baseline b0 **CÒN MỞ**, không tuyên bố đóng |
| 4 | Đo S20 so S20-phẳng (`render`, `encode_ns`, chi phí `content_bounds`) chưa làm | Đúng | Không đo ở lượt này (cần home1 yên, ABBA, PM làm). Phụ lục C (mới): cảnh, cách dựng bộ đo tạm ngoài repo, lệnh, bảng thu số; hàng b4 và "Kết quả b4": "chưa đo, PM đo ở bước nghiệm thu b4", không tuyên bố đạt |
| 5 | "Không tải lại glyph khi phát lại" chưa có test | Đúng (8.3) | `layer_replay_uploads_no_glyphs`: mỗi dòng của `REPLAY_MODES` một cỡ chữ mới; móc test ghi byte glyph tải lên ở từng lần phát nội dung (`LayerLog::uploads`, `cfg(test)`): lần đầu > 0, dựng lại và lùi sau dựng = 0. 8.3 cập nhật |

Test mới và đổi: `glyph_cache_cap_without_layers_matches_main` (`tests/budget.rs`, mục 1), `layer_outside_draw_area_does_not_shape_text`
(mục 2), `layer_replay_uploads_no_glyphs` (mục 5), `layer_replay_glyph_cache_at_cap` thêm ca "4.096 khoá rồi AB" (mục
1, đường lớp: lần dựng đầu và lần phát lại cùng bỏ "AB", `texts_skipped` 1 ở cả năm dòng).

**Đỏ trước sửa** (home1, llvmpipe, `MACON_REQUIRE_GPU=1`, một lượt: cây `git archive origin/main` `f619a08` cộng
`tests/budget.rs` mới, và cây `d49f137` (HEAD cũ) cộng các test mới): `origin/main` `glyph_cache_cap_without_layers_matches_main`
`1 passed`; `d49f137` đỏ ở test đó (`4096 khoá` `left: (0, 0, 0, 0, 4096)` `right: (0, 1, 0, 0, 4096)`) và ở
`layer_outside_draw_area_does_not_shape_text` (`L2: (shapes, layout_cache_hits)` `left: (1, 0)` `right: (0, 0)`).
`layer_replay_uploads_no_glyphs` bản đầu hỏng vì chính cảnh của nó (dòng L10 cỡ 16 dp: ước lượng chữ sau khi thu vẫn phủ
mép rect nên ra L7), sửa cỡ chữ (12 dp trở xuống); bốn dòng trước đó (L7, L9, L5, L8) đã qua phần byte tải trên
`d49f137`, đúng như mong đợi (hành vi đã đúng, mục 5 chỉ thiếu test).

Đột biến mới và viết lại (bộ kit `changes/WP-LAYER/mut_b4.py`; lệnh test của kit nay gồm `--test budget` với bộ lọc
`glyph_cache_cap_without_layers`; M31 chỉ đổi thụt lề theo mã mới):

| # | Đột biến | Test đỏ |
|---|---|---|
| M38 | (viết lại) cổng cache đầy của lần phát lại theo số mục thật | `layer_replay_glyph_cache_at_cap` |
| M39 | (viết lại; M39 cũ "`atlas_full` không khôi phục" tương đương sau fix7: cờ không còn ở cổng, lần phát lại gặp lại glyph mà lần dựng đầu từ chối nên tự đặt lại cờ) lần phát lại tra glyph đã nạp mà không nâng số mục của lần dựng đầu | `layer_replay_glyph_cache_at_cap` |
| M41 | đường không lớp đòi thêm `atlas_full` ở cổng (như fix6) | `glyph_cache_cap_without_layers_matches_main`, `layer_replay_glyph_cache_at_cap` |
| M42 | tính biên trước khi cull L2 | `layer_outside_draw_area_does_not_shape_text` |
| M43 | lần phát lại bỏ qua cache glyph (tải lại glyph) | `layer_replay_glyph_cache_at_cap`, `layer_replay_uploads_no_glyphs` |

**Đột biến** (home1, llvmpipe, `MACON_REQUIRE_GPU=1`, `python3 -u changes/WP-LAYER/mut_b4.py . <mã>`; baseline
mỗi đợt xanh: 39 passed (lib) và 1 passed (`budget`)). Đợt 1 (bản sao `4919a08`, M1–M21): `MUT_SUMMARY killed=21/21
survived=0 compile_error=0 invalid=0 timeout=0`. Đợt 2 (bản sao `4919a08`, M22–M34, M37–M43): `MUT_SUMMARY
killed=19/20 survived=0 compile_error=1`. M33 là `COMPILE_ERROR` (`E0599`: `Nesting::Full` chỉ có ở `cfg(test)`), do
chính bộ kit: lệnh test nay gồm `--test budget` nên cargo dựng cả lib không test. Cũng ở đợt 2, M41 chỉ được ghi đỏ bởi
`layer_replay_glyph_cache_at_cap`, vì `cargo test` dừng sau binary lib đỏ và không chạy binary `budget`. Sửa bộ kit
(`2b26116`, mã engine không đổi): M33 vá nhánh `Self::OneLevel => false` của `Nesting::draws` thành `true` (cùng nghĩa
"bộ vẽ b4 vẽ lồng", biên dịch được ở lib không test); lệnh test thêm `--no-fail-fast`. Đợt 3 (bản sao `2b26116`, M33,
M41): `MUT_SUMMARY killed=2/2 survived=0 compile_error=0 invalid=0 timeout=0`, `REMOTE_EXIT=0`. M33 bị bắt bởi
`layer_b4_nested_content_not_in_bounds`, `layer_b4_nested_only_culled_counts_same`, `layer_b4_skips_nested_content`.
M41 bị bắt bởi `glyph_cache_cap_without_layers_matches_main` và `layer_replay_glyph_cache_at_cap`. Tổng: 41/41 đột
biến của bộ kit bị bắt (M35, M36 đã bỏ ở fix5).

**A/B I-L1** (Phụ lục B; home1, llvmpipe): A = `origin/main` `f619a08`, B = `4919a08`, cả hai cộng bản vá thăm dò v2.
Mỗi cây `3 passed`, 170 tệp; hai bảng đầy đủ bằng nhau (`FULL_EQUAL 170/170`, `AB_ALL_EQUAL`). Bảng 82 dòng ảnh/lỗi
có sha256 `9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906` ở cả A và B (như b4, fix1–fix6); 82
`.stats` bằng nhau. Ba ca biên cache glyph, A = B từng byte (ảnh, lỗi và `.stats`): 4.095 khoá `Presented`, 80
primitive, `shapes` 80, 0 bỏ, 4.095 mục; 4.096 khoá `GPU device: glyph atlas too small for this scene`, `Failed`
(lần vẽ lại), `texts_skipped` 1, 4.096 mục; 4.097 khoá cùng lỗi, `glyphs_dropped` 1, `texts_skipped` 1, 4.096 mục.

**Gate** (home1, trên `4919a08`; commit sau chỉ đổi bộ kit Python và tài liệu): `set -o pipefail && cargo fmt --check && cargo clippy
--workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
&& cargo test --workspace --locked -- --skip offscreen_ 2>&1 | grep -E "^test result|FAILED|panicked|^error" && python3
tools/check_boundaries.py && echo GATE_ALL_OK`: 37 dòng `test result: ok` (crate: 1.283 passed, 13 ignored), 0 dòng
`FAILED`/`panicked`/`error`, `Ranh giới kiến trúc: OK`, `GATE_ALL_OK`; cùng lượt, `MACON_REQUIRE_GPU=1 cargo test -p
macon-engine --lib --test budget --locked -- offscreen::layer_tests gpu::layer_plan_tests glyph_cache --test-threads=1`:
45 passed (lib) và 2 passed (`budget`), không `SKIPPED`, `TARGETED_OK`; `REMOTE_EXIT=0`. Cục bộ: `cargo fmt --all` không đổi tệp nào,
`python tools/generate_codemap.py --check` khớp, `check_boundaries.py` OK, `check_user_docs.py` OK, `python -m unittest
discover -s changes/WP-LAYER` 16 OK.

**Chưa kiểm:** cổng GPU Windows (job `gpu`, WARP) của CI; job `wasm` (đổi chỉ trong `gpu/`, test và tài liệu); vế bộ
đếm của I-L1 theo baseline b0 (MỞ, Phụ lục B); hiệu năng (Phụ lục C, PM đo); cổng của lần phát lại giả định lần phát
lại duyệt cùng nội dung theo cùng thứ tự với lần dựng đầu (đúng với b4: cùng list, cùng `inner`; chỗ ngân sách khác giữa
hai lần chỉ có thể cho lần phát lại dàn NHIỀU chữ hơn, khi đó mục nó chèn thêm cũng nâng số mục, ghi chú ở
`TextRenderer::replay_entries`), chưa có test cho ca chỗ khác nhau ở đúng trần. (**Sai, thay ở layerb4-fix8**: chỗ lớn
hơn ở lần dựng đầu cho nó chèn mục mà lần phát lại không gặp, nên số suy từ thứ tự chèn lệch với số mục thật; fix8 bỏ
`replay_entries`, lùi cache glyph về bản chụp.)

## Nhật ký sửa layerb4-fix8

Nguồn: review Codex layerb4-r8 trên PR #199 (HEAD `7a40155` = fix7 + gộp `origin/main`; 1 chặn, 3 "nên sửa", 1 nhỏ).
Lớp lỗi lặp ba vòng (r6: cache glyph chạm trần khi phát lại bỏ cả chữ; r7: cách sửa đổi hành vi khung không lớp; r8:
`replay_entries` suy từ `max(order + 1)` lệch với số mục thật khi ngân sách lúc phát lại khác): không vá thêm, THIẾT
KẾ LẠI phần cache glyph khi phát lại. Mỗi mục kiểm với mã thật; không mục nào bị bác bỏ.

### Thiết kế lại (mục 1)

Nguyên tắc (PM): quyết định vẽ hay bỏ một khối chữ khi phát lại là hàm của dữ liệu ghi lại lúc chụp, không tính lại từ
trạng thái cache mà lần phát bị bỏ để lại. Thiết kế đơn giản nhất thoả điều này: `TextMark` (chụp trước lần dựng đầu)
ghi số mục cache (`entries`) và bản sao bộ xếp của hai atlas (`packer`, `color_packer`); `TextRenderer::begin_replay`
LÙI cache glyph về đúng tập mục lúc chụp (mục có thứ tự chèn `>= entries` ra khỏi cache, sang `stale` kèm chỗ đã ghi
texel) và bộ xếp về bản chụp. Từ đó lần phát lại chạy NGUYÊN đường của `main` (`queue_text`, `slot`, không nhánh
riêng, không `replay_entries`) từ trạng thái lúc chụp với chỗ ngân sách của chính nó. Vì vậy mọi quyết định của lần
phát giữ lại bằng quyết định của đường dựng một lần cùng nội dung, cùng trạng thái lúc chụp, cùng chỗ: đó là oracle của
mọi test bên dưới. `stale` chỉ để khỏi làm lại việc thật: glyph mà lần phát bị bỏ đã nạp không rasterize lại; được cấp
lại đúng chỗ cũ thì không tải lại (texel còn nguyên: mọi lần phát của một lớp cấp chỗ từ cùng bản chụp, chỗ cấp trong
một lần phát rời nhau, `stale` chỉ giữ chỗ của lần phát ngay trước); cấp chỗ khác thì rasterize lại và tải. Glyph đã
ghi mà không còn trong cache (đường lùi): đi lại đường của `main` như glyph mới. Rasterize lại ra cỡ khác (không xảy
ra: ảnh tất định theo khoá) thì bỏ glyph (`glyphs_dropped`) thay vì tải sai cỡ. `end_replay` xoá `stale`. Đường
không lớp không đổi so với `main`: `git diff origin/main -- crates/macon-engine/src/gpu/text_render.rs` chỉ thêm
`stale` (rỗng ngoài lần phát lại: tra `stale` bỏ qua khi rỗng), `TextMark` và các hàm phát lại.

Bảng trạng thái. `E` = số mục cache lúc chụp; `N` = số khoá mới (chưa có lúc chụp) mà lần phát gặp theo thứ tự, tới chỗ
ngân sách của nó; trần `MAX_CACHE_ENTRIES` = 4.096. Cổng khối: `queue_text` bỏ cả primitive chữ (`texts_skipped`) khi
số mục `>= 4.096` lúc bắt đầu primitive; cổng glyph: `slot` bỏ glyph mới (`glyphs_dropped`, `atlas_full`) khi số mục
`>= 4.096`. "Nguồn" là dữ liệu mà quyết định đọc.

| Trạng thái | Dựng một lần (không lớp, L1–L5, L7) | Lần dựng đầu bị bỏ (L8, L9, L10) | Phát lại (L9 dựng lại, L8/L10 lùi sau dựng) | Nguồn của quyết định khi phát lại |
|---|---|---|---|---|
| `E + N < 4.096` | vẽ mọi glyph vừa ngân sách; mục cuối `E + N` | như cột trước, với chỗ của nó | như dựng một lần với chỗ của lần phát lại | cache lùi về `E` mục lúc chụp; chỗ của lần phát lại |
| `E + N = 4.096` (vừa đủ) | vẽ mọi glyph; primitive chữ bắt đầu sau đó bị cổng khối bỏ | như cột trước | như dựng một lần | như trên |
| `E + N = 4.097` (vượt một) | glyph mới cuối bị cổng glyph bỏ; primitive sau bị cổng khối bỏ | như cột trước | như dựng một lần | như trên |
| `E >= 4.096` lúc chụp (nội dung trước lớp trong khung đã lấp cache; đầu khung luôn `< 4.096`: `reset_if_overflowed`) | mọi primitive chữ của lớp bị cổng khối bỏ | như cột trước | như dựng một lần | số mục lúc chụp |
| Ngân sách lúc phát lại LỚN hơn lúc dựng (lần phát lại gặp khoá lần dựng đầu không gặp; ca r8) | — | chèn `N1` mục | chèn `N2 > N1` mục từ `E`; cổng thấy `E + i` như dựng một lần (fix7 thấy `max(order + 1)`, lệch) | cache lùi về `E`; chỗ của lần phát lại |
| Ngân sách lúc phát lại NHỎ hơn lúc dựng (lần dựng đầu chèn khoá lần phát lại không gặp) | — | chèn `N1` mục | chèn `N2 < N1` mục; mục thừa của lần dựng đầu không còn trong cache (số mục cuối khung như dựng một lần) | như trên |
| Glyph đã nạp trước lúc chụp (thứ tự `< E`) | tra cache, không tải | tra cache | tra cache (giữ khi lùi), không tải | cache lúc chụp |
| Glyph chỉ lần phát bị bỏ nạp | — | rasterize, tải | chèn lại theo đường của `main`; chỗ cấp trùng chỗ cũ: không rasterize, không tải; khác chỗ: rasterize lại, tải | quyết định: cache và bộ xếp lúc chụp; texel: `stale` |
| Glyph rỗng (khoảng trắng) chỉ lần phát bị bỏ gặp | — | nhớ `None` | nhớ lại `None` (từ `stale`, không rasterize) dưới cùng điều kiện trần | cache lúc chụp |
| Glyph màu định dạng chưa hỗ trợ | đếm `glyphs_unsupported` mỗi lần gặp | đếm, nhớ khoá | đếm (bộ đếm khôi phục; khoá giữ chỉ để khỏi rasterize) | bộ đếm lúc chụp |
| Ngân sách đổi giữa hai khung | mỗi khung theo ngân sách của nó | — | — | (không có phát lại qua khung; mỗi khung chụp lại) |

### Các mục

| Mục | Phát hiện | Kiểm, tái hiện (đỏ trước sửa) | Sửa |
|---|---|---|---|
| 1 (chặn) | `replay_entries` suy từ `max(order + 1)` lệch với số mục thật khi ngân sách lúc phát lại khác lúc dựng; `WP-LAYER.md` (ghi chú fix7) khẳng định ngược lại | Đúng. Trên mã fix7 (`c828fbc`, cây có test mới) home1 llvmpipe đỏ: `layer_replay_glyph_cache_budget_differs` `L9, 0 chữ cái, ngân sách lúc phát lại lớn hơn: số mục cache` `left: 2` `right: 1`; `layer_replay_glyph_cache_random_model` `ca 1: L9, 4092 chữ cái, khởi động 2046 + 3 khoá, …, khung 0: số mục cache` `left: 4096` `right: 4095` | Thiết kế lại ở trên (`b431b50`); test ở mục "Test" |
| 2 (nên sửa) | Vế bộ đếm của I-L1 theo baseline b0 chưa đóng | Đúng: tài liệu đã ghi **CÒN MỞ** ở bảng bất biến (I-L1), hàng b4 và ghi chú thực thi 11 | Không đổi tiêu chí, không tuyên bố đóng; câu hỏi cho chủ dự án đi qua PM (báo cáo fix8) |
| 3 (nên sửa) | Bảng S20 (`render`, `encode_ns`, `content_bounds`) chưa đo | Đúng | Không đo ở lượt này (PM đo ABBA khi home1 yên); Phụ lục C giữ "chưa đo" kèm lệnh, ghi thêm r8 |
| 4 (nên sửa) | `mut_b4.py`: đột biến `compile` được tính `KILLED` khi đầu ra có `E0027` ở bất kỳ đâu | Đúng (`classify` chỉ tìm chuỗi) | `e0027_sites`: vị trí (dòng `-->` của rustc, đường dẫn chuẩn hoá `/`) của từng lỗi E0027; `KILLED` chỉ khi một vị trí nằm ở tệp bị đột biến. Self-test: E0027 ở tệp khác (kể cả khi tệp bị đột biến có lỗi khác) là `COMPILE_ERROR`, đường dẫn kiểu Windows, `main` trả 1 (`a524217`) |
| 5 (nhỏ) | Comment `LayerLog` ngoài cấu hình test mô tả kiểu rỗng, struct có sáu trường | Đúng | Sửa mô tả cho khớp mã, không đổi mã (`66da829`) |

### Test

- `layer_replay_glyph_cache_budget_differs` (`c828fbc`, thêm ca 0 chữ cái ở `d805de8`): nội dung `combining_tail_content`
  (chữ cái rồi "e" + U+0301: chỗ một quad cho "e", hai quad cho glyph ghép "é", nên hai lần phát với chỗ khác nhau gặp
  khoá KHÁC nhau ở đoạn cuối) với 0, 4.094, 4.095, 4.096 chữ cái (đường dựng một lần cần 1, 4.095, 4.096, 4.097 mục);
  L9, L8, L10, mỗi dòng hai ca: chỗ lúc phát lại LỚN hơn và NHỎ hơn lúc dựng (móc `Squeeze` bớt chỗ theo lượt). Oracle
  độc lập: dòng một lần dựng (L7 cho L9, L5 cho L8 và L10) trên bộ vẽ mới với đúng chỗ của lần phát giữ lại; so ảnh hoặc
  lỗi, `(glyphs_dropped, texts_skipped, over_budget)`, số mục cache; sau khung `stale` rỗng.
- `layer_replay_glyph_cache_random_model` (`0b18c4f`, mô hình tham chiếu ngẫu nhiên, mục (d) của brief): xorshift64 hạt
  giống cố định; 12 ca = 3 dòng phát lại × tổng mục của đường dựng một lần 4.095, 4.096, 4.097 (kể cả 0–3 khoá của
  khung khởi động không có trong lớp) cộng 3 ca 0–1 chữ cái; khung khởi động nạp trước không, một nửa hay mọi khoá của
  lớp (glyph đã nạp hay chưa, số mục lúc chụp); HAI khung có lớp với ngân sách khác nhau giữa hai khung (chạm trần ở
  khung đầu thì khung sau bắt đầu với cache rỗng) và `Squeeze` ngẫu nhiên 0–2 quad ở lần dựng đầu hay ở các lần phát
  lại. Oracle: dòng một lần dựng trên bộ vẽ mới cùng lịch sử; mọi khung so dòng, ảnh hoặc lỗi, ba số đếm, số mục cache.
- `layer_replay_moved_glyphs_uploaded_again` (`c828fbc`): móc lệch bộ xếp, glyph của lần dựng bị bỏ được cấp chỗ khác:
  lần phát lại đầu tải lại, lần thứ hai của L10 (cấp đúng chỗ của lần trước) không tải; ảnh bằng dòng một lần dựng.
- `layer_replay_uploads_no_glyphs` thêm khung cache ấm (`d805de8`): mọi lần phát 0 byte.
- `layer_replay_repeated_glyph_not_uploaded_again` (`6711aa8`, sửa ở `0f09354`): chữ "A" rồi "Ag" cùng gốc x (hai "A"
  cùng một khoá cache); lần phát lại gặp "A" lần hai khi glyph "g" của lần bị bỏ còn chờ (`stale` khác rỗng), phải trúng
  cache: mọi lần phát lại 0 byte. Thêm vì M43 SỐNG ở đợt đột biến đầu trên mã mới (M43 chỉ lộ khi lần phát lại gặp lại
  một khoá trong lúc `stale` khác rỗng; ảnh, số đếm, số mục không đổi, chỉ tải thừa). Bản đầu dùng "AAg" và M43 vẫn
  sống (lượt home1 trên `6711aa8`): hai "A" trong một chuỗi ở hai ngăn subpixel khác nhau, tức hai khoá khác nhau.

Đỏ trước sửa: mục 1 ở bảng trên (cây `c828fbc` = mã fix7 cộng test mới, trừ hai dòng kiểm `stale_glyphs` không có ở
fix7; home1 llvmpipe, `MACON_REQUIRE_GPU=1`, `offscreen::layer_tests::layer_replay`: 7 passed, 3 failed). Đỏ thứ ba,
`layer_replay_moved_glyphs_uploaded_again` (`L9: lần phát lại đầu tải lại glyph đã dời`): mã fix7 không lùi bộ xếp nên
không cấp lại chỗ; test này kiểm nhánh tải lại của thiết kế mới, không phải lỗi của fix7.

### Đột biến

Bộ kit `changes/WP-LAYER/mut_b4.py` (home1, llvmpipe, `MACON_REQUIRE_GPU=1`, `python3 -u changes/WP-LAYER/mut_b4.py .
<mã>`; baseline mỗi đợt xanh). Đột biến cache glyph viết lại theo thiết kế mới và thêm (cùng lớp lỗi của r6–r8):

| # | Đột biến | Test đỏ |
|---|---|---|
| M38 | lần phát lại không lùi cache glyph (cổng và trần tính từ trạng thái lần dựng bị bỏ để lại; "tính lại cap lúc phát lại") | `layer_replay_glyph_cache_at_cap`, `…_budget_differs`, `…_random_model`, `layer_replay_moved_glyphs_uploaded_again` |
| M39 | mốc lùi lệch một mục (như `max(order + 1)`) | `…_at_cap`, `…_budget_differs`, `…_random_model`, `…_moved_glyphs_uploaded_again`, `layer_replay_uploads_no_glyphs` |
| M41 | cổng cache đầy đòi thêm `atlas_full` (đổi đường không lớp) | `glyph_cache_cap_without_layers_matches_main`, `…_at_cap`, `…_budget_differs` |
| M43 | lần phát lại bỏ qua cache glyph khi `stale` khác rỗng | `layer_replay_repeated_glyph_not_uploaded_again` (đợt đầu SỐNG, xem mục "Test") |
| M44 | bộ xếp atlas không lùi về bản chụp | `…_moved_glyphs_uploaded_again`, `layer_replay_uploads_no_glyphs` |
| M45 | `stale` không xoá ở `end_replay` | `…_budget_differs`, `…_random_model` |
| M46 | ghi sai khối: glyph cũ lấy theo khoá khác | `…_at_cap`, `…_budget_differs`, `…_random_model`, `…_moved_glyphs_uploaded_again`, `layer_replay_uploads_no_glyphs` |
| M47 | lần phát lại bỏ cả khối chữ khi chạm trần tính cả glyph cũ ("bỏ khối khi chạm trần") | `…_at_cap`, `…_budget_differs`, `…_random_model` |

Điểm vá của M12, M18, M19 đổi theo mã (móc `Squeeze` thêm dòng `cfg(test)` cạnh điểm vá), nghĩa không đổi.
Đợt (mã engine như nhau ở mọi bản sao; các commit giữa chúng chỉ đổi test và tài liệu): M1–M15 trên `f8d5c4c`
`MUT_SUMMARY killed=15/15`; M16–M26 trên `abaa23f` `killed=11/11`; M38, M39, M41, M43–M47 trên `abaa23f` `killed=7/8
survived=1` (M43); M27–M34, M37, M40, M42 trên `6711aa8` `killed=11/11` (M28, M29 bị bắt khi biên dịch, E0027 tại
`crates/macon-engine/src/gpu/draw/layer.rs:127` và `crates/macon-engine/src/gpu/path.rs:326`, đúng tệp bị đột biến:
mục 4 trên đầu ra thật của rustc); M43 trên `6711aa8` (test "AAg") vẫn `survived=1`; M43 trên `54dec78` (HEAD cuối, test
"A" + "Ag", cùng lượt với gate) `killed=1/1` bởi `layer_replay_repeated_glyph_not_uploaded_again`. Tổng: 45/45 đột biến
của bộ kit bị bắt (M35, M36 đã bỏ ở fix5).

### A/B I-L1

Phụ lục B nguyên văn (home1, llvmpipe): A = `origin/main` `c1f5059`, B = `f8d5c4c` (mã engine bằng HEAD cuối), cả hai
cộng bản vá thăm dò v2. Mỗi cây `3 passed`, 170 tệp; `FULL_EQUAL 170/170`, `AB_ALL_EQUAL`; bảng 82 dòng ảnh/lỗi sha256
`9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906` ở cả A và B (như b4, fix1–fix7); `STATS82` 82 dòng
mỗi cây, bằng nhau; ba ca biên cache glyph A = B từng byte. `REMOTE_EXIT=0`.

### Gate

home1, trên `54dec78` (HEAD cuối của mã; commit sau chỉ đổi tài liệu): `set -o pipefail && cargo fmt --check && cargo
clippy --workspace --all-targets --locked -- -D warnings && RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
--locked && cargo test --workspace --locked -- --skip offscreen_ && python3 tools/check_boundaries.py && python3
tools/generate_codemap.py --check && python3 -m unittest discover -s tools -p "test_*.py" && python3 -m unittest
discover -s changes/WP-LAYER -p "test_*.py" && MACON_REQUIRE_GPU=1 cargo test -p macon-engine --lib --test budget
--locked -- offscreen::layer_tests gpu::layer_plan_tests glyph_cache --test-threads=1 && echo GATE_ALL_OK` (đầu ra ghi
vào tệp, không lọc `| grep`): 39 dòng `test result: ok` (crate: 1.313 passed, 13 ignored), 0 dòng
`FAILED`/`panicked`/`error`, `Ranh giới kiến trúc: OK`, `CODEMAP: khớp mã`, `tools` 307 OK, kit 17 OK; phần GPU nhắm
đích 49 passed (lib) và 2 passed (`budget`), không `SKIPPED` (10 dòng `SKIPPED-CAPABILITY` của lượt workspace là rò
scissor MSAA đã biết của llvmpipe); `GATE_ALL_OK`; `REMOTE_EXIT=0`. Cục bộ: `cargo fmt --all` không đổi tệp nào,
`python tools/generate_codemap.py --check` khớp.

**Chưa kiểm:** cổng GPU Windows (job `gpu`, WARP) và job `wasm` của CI; vế bộ đếm của I-L1 theo baseline b0 (MỞ, Phụ
lục B); hiệu năng (Phụ lục C, PM đo). Glyph màu: atlas màu do lần phát bị bỏ tạo được GIỮ (như fix1–fix7, chỉ bộ xếp của
nó lùi), nên lần phát lại không xin lại chỗ cho atlas; đường dựng một lần từ trạng thái lúc chụp thì xin chỗ (và có thể
bị từ chối, `over_budget`). Hai đường chỉ khác khi atlas màu vừa ở lần dựng đầu mà không vừa ở lần phát lại; font thử
không có glyph màu, chưa có test cho ca này. Mô hình ngẫu nhiên chỉ phủ glyph đơn sắc, một lớp mỗi khung, nội dung lớp
không lồng (b4).

## Nhật ký sửa layerb4-fix9

Nguồn: review Codex layerb4-r9 trên PR #199 (HEAD `1650a7e`, so với `origin/main` `c1f5059`): không còn mục chặn; 4 "nên
sửa", 1 nhỏ. Thiết kế fix8 (lùi cache glyph về bản chụp theo `TextMark`) đã qua r9 và không đổi. Vòng này chỉ đổi test,
tài liệu, bộ kit Python và một comment: `git diff 1650a7e HEAD -- crates/macon-engine/src` chỉ có comment đầu
`gpu/context/replay.rs` và test mới trong `offscreen/layer_tests.rs`; không đổi hành vi sản phẩm. Mỗi mục kiểm với mã
thật; không mục nào bị bác bỏ.

| Mục | Phát hiện | Kiểm | Sửa |
|---|---|---|---|
| 1 (nên sửa) | Vế bộ đếm của I-L1 theo baseline b0 **CÒN MỞ** (`WP-LAYER.md` bảng bất biến) | Đúng. Chủ dự án đã quyết (2026-12-21, bình luận PR #199 id 7916550736): chấp nhận A/B thay baseline b0 riêng cho ảnh và bộ đếm tất định, không giảm tiêu chí | Phụ lục B: "phương pháp A/B được chủ dự án chấp nhận ở I-L1" (không gọi là b0 lịch sử), điều không miễn; B.4 (mới) ghim SHA đầy đủ của A, B, adapter, bản vá, log của mọi lượt; bản vá v3 thêm `diagnostics=` cho 24 khung `short_pool_quota` (đọc được qua `Context::resource_stats` của app headless, nên lưu thêm thay vì ghi N/A); 4919a08 → 7a40155 không đổi đường render b4, fix8 thì có, nên A/B chạy lại trên head cuối (B.4): `FULL_EQUAL 170/170`, `AB_ALL_EQUAL`; gỡ "CÒN MỞ" ở bảng bất biến (I-L1), hàng b4, ghi chú thực thi 11 và "Kết quả b4" |
| 2 (nên sửa) | S20 chưa đo (Phụ lục C) | Đúng | Không đo: PM đo ở nghiệm thu, không phải việc của vòng sửa; Phụ lục C ghi chú và giữ lệnh đo (`3eac8b0`) |
| 3 (nên sửa) | `begin_replay` lùi bộ xếp của cả atlas đơn sắc và atlas màu, test phát lại chỉ có "Ag" | Đúng: không test nào của `layer_tests` dùng glyph màu; fixture `MaconTestEmoji.ttf` đã có (`tests/text_color.rs:14`, cùng cách nạp ở `offscreen/msaa_budget_tests.rs`) | `layer_replay_color_glyphs_match_single_build` (`ec0a85d`, dưới); đột biến M48, M49 (`9d184c4`) |
| 4 (nên sửa) | `mut_b4.py`: nhánh Windows `taskkill /T /F /PID` bỏ qua thất bại rồi chỉ `p.kill()`; cha thoát trước cháu thì cháu giữ pipe; test luôn giữ cha sống | Đúng (đọc mã; không tái hiện trên Windows: bộ kit không chạy trên máy dev) | Chỉ POSIX: bỏ nhánh Windows, từ chối chạy ngoài POSIX với thông báo rõ (`run` ném `SystemExit`, `main` trả 2); nhóm tiến trình riêng (`start_new_session=True`), quá giờ `os.killpg` cả nhóm, thu hồi cha, kiểm nhóm đã hết (`group_gone`, còn thì ghi chú vào đầu ra), đóng pipe bỏ dở (`50e05b2`, `688a76e`) |
| 5 (nhỏ) | Mô tả chung loại "giữ" ở đầu `gpu/context/replay.rs` nói cache đã nạp được giữ, khác rollback cache glyph | Đúng | Chỉ comment: tập mục cache glyph và bộ xếp hai atlas thuộc loại "khôi phục"; cache glyph chỉ giữ texture, texel đã ghi và atlas màu đã tạo (`16f1790`) |

### Test glyph màu

`layer_replay_color_glyphs_match_single_build` (`offscreen/layer_tests.rs`): font emoji CBDT, lớp `o = 0,5` chứa rect và
😀 cỡ 16 dp. Mỗi dòng phát lại (L9, L8, L10, móc như `REPLAY_MODES`) so với oracle độc lập là dòng một lần dựng (L7 cho
L9, L5 cho L8 và L10) trên bộ vẽ mới cùng lịch sử, như `layer_replay_glyph_cache_budget_differs`: ảnh hoặc lỗi từng byte,
mọi trường `Diagnostics` (glyph bỏ, `over_budget`, `effects_skipped`, …), số mục cache glyph, byte tải ở lần phát đầu;
mọi lần phát lại tải 0 byte (glyph màu mà lần dựng bị bỏ đã nạp được cấp lại đúng chỗ cũ); sau khung `stale` rỗng. Tiền
đề kiểm ở oracle: emoji vẽ được (hơn 20 pixel vàng, 0 glyph bỏ) hay bị bỏ (glyph bỏ và `over_budget` khác 0). Ca:

- atlas màu do chính lần dựng bị bỏ tạo (không có lúc chụp: bộ xếp màu của lần phát lại về rỗng), hai khung (khung sau
  cache ấm: mọi lần phát 0 byte);
- atlas màu có sẵn lúc chụp (khung khởi động vẽ thẳng 👍, 😀 mới: bộ xếp màu về bản chụp), hai khung;
- chẩn đoán ngân sách: atlas màu không vừa ngân sách GPU ở mọi lần phát (phần giữ + 1 MiB): emoji bị bỏ, `Diagnostics`
  như dòng một lần dựng (phần của lần dựng bị bỏ không cộng), không byte nào tải;
- L8 thật, không móc ở dòng: ngân sách GPU = phần giữ + atlas màu + `bytes(V)` − 1. Lần dựng đầu tạo atlas màu (vừa:
  target lớp chưa giữ khi dựng nội dung), lần kiểm sau dựng thiếu chỗ cho target vì atlas đã giữ, lớp lùi và phát lại
  vào cha với atlas có sẵn; oracle L5 từ cùng trạng thái lúc chụp (chưa có atlas màu: xin chỗ khi vẽ vào cha, vừa).

Ca "atlas màu vừa ở lần dựng đầu mà không vừa ở lần phát lại" (ghi chú "Chưa kiểm" của fix8) không dựng được trong một
khung, suy ra từ mã: target lớp chưa được giữ khi dựng nội dung (`Gpu::layer_content` chỉ cộng `pending_instance`), nên
phần GPU của phép xin chỗ atlas màu thấy cùng phần giữ ở mọi lần phát của lớp; phần instance của nó là nhu cầu của chính
glyph, đã được nhận ngay trước đó (`TextRenderer::queue_text`). Ca gần nhất dựng được là ca L8 thật ở trên (atlas do lần
dựng đầu tạo làm chính lớp lùi). Ngân sách đổi giữa hai khung thì mỗi khung chụp lại, không có phát lại qua khung.

Đỏ trước: test xanh ngay trên mã hiện tại (home1, llvmpipe, `MACON_REQUIRE_GPU=1`, `cargo test -p macon-engine --lib
--locked -- offscreen::layer_tests::layer_replay_color --test-threads=1`: `1 passed`, không `SKIPPED`), tức hành vi hiện
tại khớp oracle; chứng minh test bắt lỗi bằng đột biến:

| # | Đột biến (`gpu/text_render.rs`, `begin_replay`) | Test đỏ |
|---|---|---|
| M48 | bộ xếp atlas màu không lùi về bản chụp (glyph màu được cấp chỗ mới, tải lại) | `layer_replay_color_glyphs_match_single_build` |
| M49 | atlas màu tạo sau lúc chụp: bộ xếp màu không về rỗng (giữ chỗ của lần dựng bị bỏ) | `layer_replay_color_glyphs_match_single_build` |

Bộ kit (`python3 -u changes/WP-LAYER/mut_b4.py . M48,M49`, home1, bản sao `688a76e`): baseline 44 passed (lib) và 1
passed (`budget`); `MUT_SUMMARY killed=2/2 survived=0 compile_error=0 invalid=0 timeout=0`, `REMOTE_EXIT=0`. Chỉ chạy
đột biến của phần test mới (không chạy lại 45 đột biến cũ: mã sản phẩm không đổi). Tổng bộ kit: 47 đột biến (M35, M36
đã bỏ ở fix5).

### Bộ kit chỉ POSIX

Test (`test_mut_b4.py`, lớp `Timeout` chỉ chạy trên POSIX, lớp `NotPosix` chạy mọi nơi): ca quá hạn khi cha còn sống
(`test_run_kills_tree_holding_pipe`: cháu chết, nhóm hết, trả về xa dưới `timeout + DRAIN_S`); cha thoát trước cháu, cháu
giữ pipe (`test_run_reaps_grandchild_after_parent_exits`: cháu bị thu hồi, nhóm hết); hoàn tất bình thường
(`test_run_within_timeout`: con ở nhóm riêng, mã thoát và test đỏ đọc đúng, nhóm hết); cháu thoát khỏi nhóm giả lập
(`test_run_bounded_when_pipe_stays_held`: có hạn, TIMEOUT, ghi chú nhóm còn tiến trình); từ chối ngoài POSIX
(`NotPosix`). home1: 20 test OK. Đột biến thủ công của công cụ (kịch bản tạm, không commit; mỗi đột biến sửa
`mut_b4.py` rồi chạy `python3 -m unittest test_mut_b4`, rồi trả tệp):

| # | Đột biến | Test đỏ |
|---|---|---|
| T1 | bỏ `killpg` (`kill_group` gọi `p.kill()`) | `test_run_kills_tree_holding_pipe` (65 s, cháu giữ pipe), `test_run_reaps_grandchild_after_parent_exits` (cháu còn sống) |
| T2 | bỏ `start_new_session` (con cùng nhóm với bộ chạy) | `test_run_kills_after_timeout`, `test_run_kills_tree_holding_pipe`, `test_run_reaps_grandchild_after_parent_exits`, `test_run_within_timeout` (con không ở nhóm riêng), `test_run_bounded_when_pipe_stays_held` |

Kết quả: `TOOLMUT T1 KILLED`, `TOOLMUT T2 KILLED`, tệp trả về nguyên trạng (`TOOLMUT restored`), `REMOTE_EXIT=0` (log
`<pm>/macon-engine/results/layerb4-fix9-run2.log`; lượt `run1` cùng nội dung bị dừng giữa chừng vì hạn 600 s của lệnh
nền cục bộ, không phải lỗi).

### A/B I-L1

Phụ lục B nguyên văn với bản vá v3 (home1, `llvmpipe (LLVM 15.0.7, 256 bits)`, Mesa 23.2.1): A = `origin/main`
`c1f50598716864b9f7f8059ede523c1d263c626a`, B = `3eac8b0f37b9495aa0bb27bff4524d1afff3de1d` (mã engine bằng HEAD cuối;
commit sau chỉ đổi tài liệu này). Mỗi cây `3 passed`, 170 tệp; `FULL_EQUAL 170/170`, `AB_ALL_EQUAL`; bảng 82 dòng ảnh/lỗi
sha256 `9a148d92a60133a3280c4d510d5e026a1e86a9bcc4f19be436088b4d8a5b2906` ở cả A và B (như b4, fix1–fix8); `STATS82` 82
dòng mỗi cây, bằng nhau; 24 khung `short_pool_quota` nay có `diagnostics=` (đọc qua `Context::resource_stats`), bằng
nhau giữa A và B; ba ca biên cache glyph A = B từng byte; bảng 170 dòng của B sha256
`f4e0a35dade75a1b1ee2ea820619c3fb9808839ef4fa0e03c2518654b9af6704`; `REMOTE_EXIT=0`. Log
`<pm>/macon-engine/results/layerb4-fix9-ab.log`.

### Gate

Gate đủ (diff có `.rs`) chạy trên commit cuối của vòng này, sau commit tài liệu này; kết quả nguyên văn ở báo cáo cho PM
(log `<pm>/macon-engine/results/layerb4-fix9-gate.log`), không ghi trước vào đây.

**Chưa kiểm:** cổng GPU Windows (job `gpu`, WARP) và job `wasm` của CI; hiệu năng S20 (Phụ lục C, PM đo ở nghiệm thu);
nhánh Windows của bộ kit đã bỏ (không còn gì để kiểm); ca "atlas màu vừa ở lần dựng đầu mà không vừa ở lần phát lại"
chỉ được lập luận là không dựng được (trên), không có test.

## Nhật ký sửa layerb4-n1fix (2026-12-22)

Lý do: N-1 (7.1) KHÔNG ĐẠT ở `46710cb` (`<pm>/macon-engine/results/layerb4-s20b-report.md` mục 1): `encode` +3,16 %
(`direct`) và +4,31 % (`s0`), khoảng 3,5 µs mỗi khung; `render` đạt. Phán quyết ngoài repo
(`opus-decisions-2026-12-22.md` 1b): tìm và sửa trước, đo lại, giữ trần +2 %.

### Chẩn đoán: số lệnh máy

home1 chặn `perf_event` (`perf_event_paranoid` = 4) và không có `perf`, `valgrind`. Bộ đếm tạm (không commit,
`<pm>/tmp/layerb4-n1fix/diag/`) chạy từng lệnh bằng `ptrace` trên luồng gọi `draw_frame`, một khung sau 20 khung khởi
động, và quy từng lệnh về hàm. Cảnh: 0, 400, 1.600, 6.400 hình, S20-thẳng, 20 dòng chữ; cả bản release không `cfg(test)`
(example) lẫn bản test release (bản mà N-1 đo). Bảng: lệnh trong mã của crate mỗi hình ở pha dựng, cảnh 6.400 hình
(gồm `ceilf`, `floorf`; không gồm libc, phần này đổi theo bố trí heap vì `realloc` chép).

| Cây | release | bản test |
|---|---:|---:|
| `main` `9eae74a` | 751,3 | 768,3 |
| nhánh trước khi sửa `5ec2551` | 771,3 | 810,3 |
| nhánh sau khi sửa (`9b65eac`) | 751,3 | 757,3 |

- **Không có chi phí cố định:** khung 0 hình 348 so 339 lệnh ở pha dựng (`other` như nhau).
- **+20 lệnh mỗi hình ở cả hai bản.** Tắt từng nghi phạm (bản release): `paint_place()` tính trước khi biết có paint 6;
  `place_rect`, bản sao quad và `local` 10; kiểm `in_layer` 3; kiểm `tracks_ink` 2.
- **Thêm ~22 lệnh chỉ ở bản test:** `damage::quad_box` không còn được nhúng vào `add_list`. Bản release vẫn nhúng, nên
  N-1 đo trên bản test đã phóng to phần chậm của bản phát hành.
- **Bác bỏ:** "`add_list` phình vì nhánh lớp". Bỏ nhánh `add_layer` làm `add_list` nhiều hơn 8 lệnh mỗi hình.
- Quy số lệnh ra µs là suy luận, chưa đo; phép đo N-1 dưới đây mới kết luận.

### Sửa (`9b65eac`)

- `Gpu::add_rect_shape::<IN_LAYER>`: gốc, hệ số và scissor của lớp chỉ có trong bản `true`; chỗ đặt gradient chỉ tính khi
  hình có paint. `add_list` đọc `in_layer` một lần. Bất biến "ngoài nội dung lớp mọi trường lớp ở mặc định"
  (`LayerBuild::is_plain`) có `debug_assert` ở `add_list`.
- `#[inline]` cho `damage::quad_box`.
- Không đổi hành vi, golden hay API công khai. Đã thử, không dùng: tham số hằng cho cả `add_list` (bớt thêm 5–8 lệnh mỗi
  hình, nhân đôi một hàm lớn).
- Bộ kit thêm M50, M51 (hình đặc trong nội dung lớp đi đường ngoài lớp; mực của nó không ghi): 49 đột biến.

### Đăng ký bổ sung cho N-1 (ghi TRƯỚC khi có số đo nào của cây đã sửa)

- Cây: A, A' = `origin/main` `4214f362f3b6683671263cac02af2f1eb62b4bcc`; B = `2dc7ebb7d6c6984687be6908cdda62653394b02b`
  (đã gộp `main` đó). Commit sau B trên nhánh chỉ đổi tài liệu.
- Bộ đo, cảnh, lịch 24 vòng, `NOISE`, `LOAD`, "đủ phân giải", ba kết luận và **trần +2 % không đổi**: `PLAN.md` của
  layerb4-s20 nguyên văn. SHA-256: `run.sh` `c109e2df…f5ef`, `parse.py` `4044b6bd…af57`, `s20_measure.rs`
  `8c1c76be…979c`, `PLAN.md` `c357aee4…c8df`. Chỉ `prepare.sh` đổi hai SHA. Test của parser 9/9.
- Hai lượt độc quyền mới, `n1-4` và `n1-5`; không gộp với lượt cũ. Lượt có ít hơn 8 vòng `tải_ngoài` < 1,0 được bù bằng
  đúng một lượt (tiêu chí chỉ dùng tải); lượt parser từ chối hoặc tiến trình lỗi thì chạy lại. Mọi lượt đều báo cáo.
- Bản đo vẫn là bản test release như lần trước, để so được. Bản release không `cfg(test)` chỉ có bằng chứng số lệnh ở trên.
- Không đo lại N-2, N-5. KHÔNG ĐẠT hay CHƯA ĐỦ DỮ LIỆU: dừng, báo số; ngoại lệ do chủ dự án quyết.

### Kết quả N-1 (`n1-4`, `n1-5`, home1, độc quyền): KHÔNG ĐẠT

Parser đăng ký, hai lượt hợp lệ (21/24 và 16/24 vòng dưới ngưỡng tải, không cần lượt bù). Chênh = HEAD so `main`, trung
vị các vòng sạch.

| Số đo | `n1-4` | `n1-5` | Kết luận (+2 %) |
|---|---:|---:|---|
| `direct:render` | +0,31 % | +0,23 % | ĐẠT |
| `direct:encode` | **+6,94 %** | **+7,19 %** | **KHÔNG ĐẠT** |
| `s0:render` | +0,81 % | +0,67 % | ĐẠT |
| `s0:encode` | **+5,05 %** | **+5,73 %** | **KHÔNG ĐẠT** |

- Tuyệt đối: khoảng +8 µs (`direct`, 115 → 123) và +4 tới +5 µs (`s0`, 83 → 87) mỗi khung. Phân tích thăm dò sau kết
  quả: chênh gần như nhau ở p1, p10, p50, nên là chênh có hệ thống, không phải khung lẻ.
- **Giả thuyết "số lệnh user mỗi hình là nguyên nhân" bị bác bỏ:** mã crate mỗi hình đã bằng hoặc ít hơn `main` mà
  `encode` vẫn chậm hơn. Bản sửa bỏ được phần lệnh thừa, không sửa được N-1. Chênh lớn hơn lần đo ở `46710cb`; chưa biết
  do bản sửa, do `main` mới hay do bố trí nhị phân (hai lần đo khác cả hai cây).
- Bộ đếm không thấy thời gian trong nhân (page fault khi `Vec` lớn dần rồi trả lại) và IPC (bố trí mã, cache). Ở bản
  test, cảnh S20-thẳng, một khung của HEAD chép thêm ~34 KB trong libc so với `main` (`realloc` chép thay vì nới tại chỗ);
  cảnh `s0` không có chênh này. Các hướng này chưa kiểm.
- Dừng sau một vòng sửa. N-1 còn mở; ngoại lệ hay vòng tiếp theo do chủ dự án quyết.

A/B I-L1 (Phụ lục B, bản vá v3): A = `4214f36`, B = `2dc7ebb`: `FULL_EQUAL 170/170`, `AB_ALL_EQUAL`, bảng 82 dòng
`9a148d92…5b2906` ở cả hai. Gate đủ trên `2dc7ebb` đạt. Đột biến M3, M50, M51: 3/3 KILLED (46 đột biến còn lại không chạy
lại; mọi neo vẫn khớp đúng một chỗ).

## Nhật ký layer-n1 (2026-12-23)

### Gộp `origin/main`

Bốn lần gộp (`d126944e`, `6e3404fb`, `22882454`, `28813fb2`; main tới `1badfca7`). Chỗ cần quyết định, không chỉ ghép chữ:

- `Gpu::add_rect_shape`: giữ tham số `IN_LAYER` của nhánh và phép bỏ hình rỗng của main; hình rỗng trong lớp trả `None` nên
  không góp mực.
- `Primitive::Image` (WP-IMG i2) trong nội dung lớp: `Nesting::draws` cho vẽ; `Gpu::add_image` dời quad theo gốc target, nhân
  hệ số lùi vào opacity, kẹp scissor vào target và ghi mực. `ImageState` thuộc loại "Giữ" ở `gpu/context/replay.rs`.
  Test `layer_images_match_direct` so cả ba đường (làm phẳng, target, lùi trước và sau dựng); đột biến M52–M55.
- `layers_not_drawn` và test của nó bỏ hẳn (b4 đã vẽ lớp).
- Damage theo texture (WP-IMG i3): ảnh trong nội dung lớp báo hộp của **chính ảnh** (`ImageArea::Own`), vì mực ở toạ độ khung
  và lớp ghép 1:1, không hiệu ứng. Lần phát lại báo lại đúng hộp đó, phép so khử trùng. Khi lớp có blur (WP-BLUR bl5), mực lan
  ra ngoài hộp ảnh: vùng này **phải** đổi thành `Out(L)`. Test `layer_image_texture_damage_is_the_image_box` (L4, L5, L7,
  L8, L9, trong và ngoài segment); đột biến M56.
- `Gpu::earlier` (phục hồi GPU) thuộc loại "Giữ", `FrameWork::resource_damage_rects` thuộc loại "Khôi phục" ở
  `gpu/context/replay.rs`.

### N-1: chẩn đoán thêm

Cảnh `r400` = `s0`, `direct` = S20-thẳng. Lượt thăm dò `d1` (home1, độc quyền, 3 vòng × 40 khung, **không** phải số nghiệm
thu), nhị phân release không `cfg(test)`:

| So với main | `direct` encode | `r400` encode |
|---|---:|---:|
| nhánh đã gộp, chưa sửa | −7,4 % (−11,0..+1,8) | −3,9 % (−39,0..−1,2) |
| main + giữ `Vec` | −6,8 % (−11,8..−3,0) | −10,9 % (−33,6..−1,3) |
| nhánh + giữ `Vec` | −14,3 % (−19,5..−8,0) | −9,7 % (−39,0..−9,5) |

- **Bác bỏ: page fault do glibc trả heap** (hướng để ngỏ ở layerb4-n1fix): trung vị 0 page fault mỗi khung ở mọi biến thể,
  và tắt việc trả heap (`MALLOC_TRIM_THRESHOLD_`, `MALLOC_TOP_PAD_`) không đổi thứ tự.
- Ba lượt N-1 trước (`n1-2`…`n1-5`) đo bản **test** release. Lượt thăm dò gợi ý phần chậm không có ở bản phát hành; phép đo
  đăng ký dưới đây đo cả hai loại nhị phân.

### Sửa (`f15b25db`)

Lớp chính của mỗi khung cấp phát lại `Vec` byte hình, byte glyph và danh sách lượt từ rỗng. `BuildSpare` (`gpu/batch.rs`) giữ
dung lượng của chúng giữa các khung, tối đa 256 KiB mỗi `Vec`; nội dung luôn rỗng nên không đổi ngân sách hay ảnh. Đây là tối ưu
**chung** cho mọi khung, không phải bỏ một khoản mà lớp thêm vào: main cũng sẽ nhanh lên nếu có nó. Test:
`build_spare_keeps_the_largest_empty_buffer_within_the_cap`, `reused_instance_buffers_do_not_change_the_image`.

### Phép đo đăng ký (home1, độc quyền)

Kế hoạch, bộ đo và log thô: `<pm>/macon-engine/results/layer-n1/` (`PLAN.md`, phụ lục 1 và 2 ghi trước số đo của mỗi đợt). Quy tắc và trần
+2 % không đổi: 24 vòng, vòng sạch, đủ phân giải, **hai lượt mỗi loại nhị phân**. A = `main`, B = nhánh, C = nhánh bỏ riêng
`f15b25db`. Chênh so `main`, trung vị các vòng sạch; "IQR" là của B.

| Lượt | Cây (`main` / nhánh) | Số đo | B | IQR | C |
|---|---|---|---:|---|---:|
| `test-1` | `1badfca7` / `28813fb2` | `direct` encode | −9,19 % (118,8 → 108,0 µs) | −9,82..−8,54 | −1,43 % |
| | | `s0` encode | −9,11 % (88,5 → 80,4 µs) | −10,19..−8,30 | −3,81 % |
| | | `direct` / `s0` render | +0,53 % / −0,21 % | | −0,11 % / −0,06 % |
| `exe-2` | như trên | `direct` encode | −13,75 % (121,5 → 105,2 µs) | −14,90..−12,66 | −8,30 % |
| | | `s0` encode | −9,97 % (87,2 → 78,7 µs) | −10,48..−9,51 | −7,33 % |
| | | `direct` / `s0` render | −0,97 % / −0,41 % | | −0,36 % / −0,24 % |
| `exe-1` | `f97f5a7c` / `6e3404fb` | `direct` encode | −16,37 % | −16,84..−15,95 | −7,17 % |
| | | `s0` encode (6 vòng sạch, không đủ phân giải) | −11,28 % | −15,02..−9,37 | −6,93 % |

`test-1` và `exe-2` đủ phân giải ở cả bốn số đo. `exe-1` là lượt trước khi đổi số khung và đổi cây, báo riêng, không gộp.

**Kết luận: CHƯA ĐỦ LƯỢT.** `test-2` bị kết thúc từ ngoài giữa chừng (SIGTERM, các phép đo trên home1 đang được hoãn), `exe-3` chưa
chạy. Phần dở của `test-2` không được phân tích. Một lượt `test-1` trước đó cũng dừng khi chưa có số nào. Để kết luận theo đăng
ký, cần một lượt `test` và một lượt `exe` nữa trên đúng hai cây này.

- Khoản +5..+7 % của `2dc7ebb` không còn thấy ở C, tức **trước** khi tính bản sửa `BuildSpare`. Chưa biết phần nào làm nó mất: hai
  phía đều đã đổi nhiều qua các lần gộp, và bố trí nhị phân cũng khác. Không quy công này cho bản sửa.
- `BuildSpare` bớt thêm khoảng 3 tới 8 điểm phần trăm (B so C), và là tối ưu chung (trên).
- Bản test cho chênh nhỏ hơn bản phát hành ở C (−1,4 % so −8,3 % ở `direct`), khớp với nhận xét ở layerb4-n1fix rằng bản test
  phóng to phần chậm của nhánh.

Bộ kit thêm M52–M56, tổng 54 đột biến. M11, M15, M52–M55 (trước lần gộp cuối) và M50, M54, M56 (trên cây đã gộp) đều bị bắt; các
đột biến còn lại không chạy lại.

## Nhật ký layer-b4r (2026-12-24, issue #241)

### Gộp

Gốc là `main` `4d8ff350`, gộp `feat/wp-layer-b4-next` (`48ae1d93`: b4, ảnh trong lớp, `BuildSpare`), không phải `fd5ae5a`: nhánh đó
đã chứa `fd5ae5a`. Chỗ phải quyết, không chỉ ghép chữ:

- Clip bo góc (WP-CLIP c2) với lớp. `LayerBuild::local` và `placed_rect` nay nhận `ClipState`. Lớp làm phẳng hay lùi: từng lá giữ
  tập clip tổ tiên. Lớp có target: nội dung không mang tập clip tổ tiên, lượt ghép cắt đúng một lần. Lượt biên và
  `nested_skipped` cắt theo hộp ngoài của clip bo góc.
- **Lỗi tìm thấy khi gộp, đã sửa:** clip bo góc NẰM TRONG nội dung của lớp có target được ghi ở toạ độ khung, nên lệch đúng
  bằng gốc của target. `ClipRecords` nay giữ gốc và trừ lúc ghi buffer. Test `layer_rounded_clip_in_content_matches_direct` đỏ
  trước khi sửa (1.167 pixel ngoài khoảng), `layer_under_a_rounded_clip_is_masked_once`,
  `records_are_written_relative_to_the_target_origin`; đột biến M57–M60.
- `Gpu::clip` (pipeline của clip) thuộc loại "Giữ" ở `gpu/context/replay.rs`.

### Đăng ký phép đo (ghi TRƯỚC mọi số đo của cây này)

Công cụ: `changes/WP-LAYER-perf/`. Quy tắc theo `docs/research/beta-budgets.md` 1.2, 1.4 và 1.6: home1, cổng độc quyền, lõi 24–27,
`LP_NUM_THREADS=4`, chờ loadavg < 0,30 tối đa 30 phút.

- Cây: A = nhánh (commit mã cuối, ghi ở `kit/commits`), B = `main` `4d8ff350`, A' = A dựng lần nữa. Chênh = A so B.
- **N-1.** Hai loại nhị phân, mỗi loại một lượt: `exe` (example release, là mã phát hành) và `test` (bản test release với
  `s20_measure.rs` nguyên văn, SHA-256 `8c1c76be…979c`, loại đã dùng khi N-1 trượt). Cảnh `direct` và `s0`, số đo `encode` và
  `render`. 36 vòng ABBA kèm A'; một lần chạy là 15 tiến trình, số của nó là trung bình bỏ 20 % hai đầu của trung vị từng tiến
  trình (50 hoặc 3 × 17 khung).
- Vòng dùng: tải ngoài < 1 lõi, cần ≥ 30 vòng. Mỗi số đo lấy trung vị chênh và khoảng tin cậy 95 % theo thứ hạng: **đạt** khi cận
  trên ≤ **+2 %** (trần không đổi), **trượt** khi cận dưới > +2 %, còn lại không kết luận được. Khoảng của A/A' phải nằm trọn trong ±2 %.
  **N-1 đạt chỉ khi cả tám số đo đạt**; một số đo trượt là N-1 trượt.
- **Sửa đăng ký, khi chưa có số đo nào của cây này:** bản đầu (`b9705187`) ghi 12 vòng, loại vòng theo mức 3 % và xét trung vị. Nay
  theo `clip-p2-36` (`beta-budgets.md` 1.6 trên `main`), đúng quy tắc mà đề bài yêu cầu.
- Báo mọi lượt. Chỉ chạy lại khi lượt hỏng vì công cụ hay vì cổng bị dừng, và ghi rõ.
- **Từng pha** (điều kiện (a)): `phases`, bản release, 0/400/1.600/6.400 hình, mốc thời gian ở sáu chỗ của `draw_frame`. Thêm cây C = A
  với `SPARE_MAX_BYTES = 0`, để tách phần do mã lớp thêm khỏi phần do giữ `Vec`. Chẩn đoán, không có kết luận đạt hay không.
- Đã biết trước khi đăng ký: số của nhật ký layer-n1 (`encode` −9 tới −14 % ở cây cũ). `main` từ đó có thêm đường nhanh cho cạnh
  hình (#318), nên số cũ không dùng lại được.

### Đề xuất trần N-2 (ghi TRƯỚC khi đo lại N-2; chờ chủ dự án chọn số)

Trần cũ ≤ +20 % của S20 so S20-phẳng chỉ là đề xuất, và S20 đã đo **+125 %**: **KHÔNG ĐẠT**, kết quả đó giữ nguyên. Đề xuất dưới đây là
đổi thước đo sau khi đã trượt. Lý do: tỉ lệ này xấu đi mỗi khi phần chung nhanh lên (`BuildSpare`, #318), dù lớp không đắt thêm.

- **N-2a: mỗi lớp có target tốn ≤ 10 µs CPU**, tính `(S20 − S20-phẳng) / 20` trên **`encode_ns` + `upload_ns`**. Phải gồm `upload_ns`: phần
  này tăng từ 16 lên 129 µs mà N-2 cũ không thấy. Cơ sở là ngân sách khung, không phải số vừa đo: 20 lớp × 10 µs = 200 µs, bằng 1,2 %
  khung 60 Hz và 2,4 % khung 120 Hz.
- **N-2b: chi phí mỗi lớp ở 40 lớp ≤ 1,25 lần ở 20 lớp**, để bắt chi phí tăng theo số lớp × số target.
- Theo số cũ (~310 µs, tức ~15,5 µs mỗi lớp), N-2a **chưa đạt** nếu không tối ưu thêm. Vẫn báo tỉ lệ cũ bên cạnh số mới.
- Chưa đo lại N-2 cho tới khi con số được chốt.

### Đăng ký N-2 (2026-12-24, ghi TRƯỚC mọi số đo mới của N-2)

Quyết định của bản soát (Opus), thay cho đề xuất ở mục trên. Số đã biết khi đăng ký: S20 cũ (+125 %, ~15,5 µs mỗi lớp) và ước tính
~13,8 µs mỗi lớp sau `51994178`. Trần +20 % cũ vẫn **KHÔNG ĐẠT** theo đăng ký cũ; mục này không đổi kết quả đó.

- **Trần. N-2a: ≤ 10 µs CPU mỗi lớp có target ở 20 lớp. N-2b: chi phí mỗi lớp ở 40 lớp ≤ 1,25 lần ở 20 lớp.** N-2 đạt chỉ khi đạt
  cả hai. Căn cứ: dành cho lớp tối đa 2,5 % khung 8,3 ms, tức ~208 µs, chia 20 lớp được ~10 µs (1,2 % khung 16,7 ms). 20 lớp là cảnh
  nặng; giả định UI thường có dưới 10 lớp cùng lúc **chưa có số đo**.
- **Đại lượng:** `encode_ns + upload_ns`, cộng theo TỪNG khung rồi mới lấy trung vị. `c20 = (S20 − S20-phẳng) / 20`,
  `c40 = (S40 − S40-phẳng) / 40`; N-2a xét `c20`, N-2b xét `c40 / c20`. S40 là danh sách S20 lặp hai lần. Báo kèm S20 − S20-thẳng (không
  có trần), vì bản phẳng cũng trả lượt biên nên hiệu với bản phẳng giấu phần đó. Báo cả tỉ lệ cũ `encode` S20 so S20-phẳng.
- **Điều kiện:** home1 độc quyền, lõi 24–27, llvmpipe, bản **test release** của `s20_measure.rs` (API lớp còn `pub(crate)`).
- **Lịch:** 36 vòng xen kẽ, mỗi vòng bốn lần chạy của A (nhánh) và A' (A dựng lần nữa): A A' A' A ở vòng chẵn, A' A A A' ở vòng lẻ.
  Một lần chạy là 15 tiến trình mỗi cảnh, năm cảnh xoay thứ tự theo tiến trình; số của cảnh là trung bình bỏ 20 % hai đầu của trung vị
  từng tiến trình. Số của vòng: tính `c20`, `c40 / c20` từ trung bình hai lần chạy cùng cây.
- **Vòng dùng:** tải ngoài < 1 lõi, cần ≥ 30 vòng. **Đúng một lượt**; chỉ chạy lại khi lượt hỏng vì công cụ hay cổng bị dừng trước
  khi có kết luận, và ghi rõ.
- **Kết luận** theo KTC 95 % của trung vị theo thứ hạng (`median_ci`): **đạt** khi cận trên ≤ trần, **trượt** khi cận dưới > trần, còn
  lại không kết luận được và **chưa đạt**. KTC của A − A' phải nằm trọn trong ±0,5 µs mỗi lớp (N-2a) và ±0,05 (tỉ số, N-2b).
- **Cảnh hợp lệ:** mọi lớp của S20, S40 có target (`layers` = 20, 40), không lùi (`effects_skipped` = 0), không `over_budget`; bản phẳng
  làm phẳng mọi lớp. Sai ở bất kỳ khung nào thì tiến trình đo dừng với lỗi.
- **Trước khi đo:** thêm `upload_ns` và S40 vào `s20_measure.rs`, đăng ký SHA-256 mới, rồi tối ưu. Số đo trong lúc tối ưu là **THĂM DÒ**,
  không dùng để kết luận. PM quyết khi nào đo.

Quyết định kèm theo cho N-1:

- 36 vòng là sửa đăng ký **hợp lệ**: sửa trước bảng từng pha, khi `n1-exe` chưa có số; trần +2 % giữ nguyên và xét cận trên chặt hơn
  xét trung vị. Từ nay **khoá quy tắc**. Mục 1.6 của `beta-budgets.md` chỉ có trên `main`, từ commit `1c5062c0`.
- Hoãn `n1-exe` đang chờ: tối ưu cho N-2 đổi mã, và N-1 phải đo trên đúng cây cuối. Lệnh có `b9705187` ở mục "Trạng thái N-1" không còn
  dùng được; phải dựng lại từ commit mã cuối.

### Công cụ N-2 (đăng ký SHA mới, trước mọi số đo đăng ký)

- `s20_measure.rs` nay ghi `upload` và `cpu` (= `encode + upload` theo từng khung), có cảnh `s40`, `s40flat`, và dừng với lỗi khi một
  khung không đúng "cảnh hợp lệ". SHA-256 mới: `14b1a270cc8b2b9d45b53630e846c2f4d05f0cb06afc879a1ceb9a90b1e258c6`,
  thay `8c1c76be…979c` cho cả N-2 lẫn N-1 loại `test` (N-1 chưa có số nào; cảnh và cách tính của N-1 không đổi).
- Lệnh: `prepare.py n2 <ra> <commit mã cuối>`, rồi `python3 kit/run.py n2`. Mỗi tiến trình: 8 khung khởi động, 3 × 7 khung đo.
- Chạy thử `--smoke` trên home1 (`814a25fd`): `RUN_DONE`, 40 tiến trình trong 64 s khi máy đang có tải. Lượt đủ là 10.800 tiến trình,
  nên ước tính khoảng 4 tới 5 giờ độc quyền (ngoại suy, chưa đo khi máy yên).

### Giữ số thô khi mất kết nối (sửa công cụ N-1 và N-2, 2026-12-24, trước mọi số đăng ký)

**Chỉ công cụ.** Không đổi trần, số vòng, số tiến trình, thứ tự xen kẽ, cách tính hay điều kiện loại vòng. Lúc ghi mục này N-1 và N-2
chưa có số đăng ký nào.

- Lỗi: `run.py` chỉ in số ở cuối lượt, và đo thẳng bản trong `target/`. Khi ssh rớt, `remote-check.sh` nối lại rồi xoá `target/` trong lúc
  lượt đo còn chạy. Gửi lại cùng tên thì xoá cả cây, và cổng khác dọn cây cũ hơn 3 giờ, nên `run.log` trong cây cũng mất.
- Sửa: mỗi lượt có thư mục riêng trên home1, `~/macon-results/<tên cổng>-<loại>-<giờ UTC>/`, ngoài `~/macon-build`:
  - `bin/`: bản chép của các nhị phân, so SHA-256 với bản gốc rồi mới đo; xoá khi lượt xong.
  - `raw.jsonl`: thêm một dòng và `fsync` sau MỖI vòng, ngoài khoảng đo tải. Có tải ngoài, số của từng lần chạy và của từng tiến trình,
    đủ chữ số (N-1: ns; N-2: `runs` là µs, `processes` là ns). `--smoke` ghi `null`, không lộ số.
  - `run.log`: mọi dòng in ra.
- **SHA-256 đã đăng ký không đổi:** đăng ký chỉ ghim `s20_measure.rs`, vẫn là `14b1a270…58c6`; tệp này, `probe.rs`, `prepare.py`, `bb.py` và
  `parse.py` không sửa. `run.py` trước đây không ghim SHA, nay ghi thêm: `267adc3b…f004` thành
  `88ee01afa3b1d14c0ee4c0b4599fed14a56d89a2f4dfdfb3518bad2ee0a5ea6c`.
- Kiểm: `--self-test` đạt (thêm kiểm `raw.jsonl` có trên đĩa ngay sau từng vòng). Hai lượt `--smoke` (THĂM DÒ, `n2` và `n1-exe`, cây
  `370f43b2` / `4d8ff350`) cố ý xoá `target/` khi bản chép vừa xong: đều `RUN_DONE`, `REMOTE_EXIT=0`, đủ `raw.jsonl` và `run.log`. Chưa thử
  rớt ssh thật. Log: `<pm>/macon-engine/results/layer-runpy/`.

Lệnh đo, từ gốc worktree này, chạy lần lượt và tách khỏi phiên (tác vụ nền của agent bị dừng sau tối đa 2 giờ). Nếu mã đổi sau
`370f43b2` thì thay bằng commit mã cuối:

```sh
# TREES: thư mục chứa cây đo (ngoài repo); RC: công cụ gửi cổng từ xa của người đo; LOGS: nơi ghi log.
python changes/WP-LAYER-perf/prepare.py n2 "$TREES/b4r-n2" 370f43b2
python changes/WP-LAYER-perf/prepare.py n1 "$TREES/b4r-n1" 370f43b2 4d8ff350
bash "$RC" "$TREES/b4r-n2" b4r-measure-n2 "python3 kit/run.py n2" > "$LOGS/measure-n2.log" 2>&1
bash "$RC" "$TREES/b4r-n1" b4r-measure-n1-exe "python3 kit/run.py n1-exe" > "$LOGS/measure-n1-exe.log" 2>&1
bash "$RC" "$TREES/b4r-n1" b4r-measure-n1-test "python3 kit/run.py n1-test" > "$LOGS/measure-n1-test.log" 2>&1
```

- Ước tính, ngoại suy từ một vòng khói khi máy có tải (× 270), chưa kể tối đa 30 phút chờ máy yên và vài phút dựng: `n2` 4,5–4,8 giờ,
  `n1-exe` 1,9–3 giờ, `n1-test` khoảng 2,8 giờ. Cả ba: khoảng 9–12 giờ.
- Gửi khi hàng cổng vắng và không có `.defer-measure`: cây **chờ** ở cổng quá 3 giờ vẫn có thể bị cổng khác dọn trước khi đo.
- Ssh rớt giữa lượt: **không gửi lại**. Lượt dự kiến vẫn chạy tiếp trên home1; chờ `RUN_DONE` trong `run.log` ở thư mục kết quả rồi chép thư
  mục đó về.

### Tối ưu cho N-2 (`370f43b2`)

- **Buffer chung:** instance loại quad (hình, glyph, glyph màu, ghép) của mọi lớp có target nằm trong MỘT buffer của khung
  (`Gpu::layer_quads`), thay vì ít nhất hai buffer mỗi lớp. Viewport và lớp chính giữ nguyên, nên khung không lớp không đổi buffer nào.
  Tổng byte vượt `max_buffer_size` thì mỗi lớp tạo buffer riêng như trước.
- **Cấp sẵn:** `rect_bytes` của nội dung lớp xin chỗ một lần theo số lệnh, tối đa 256 quad.
- Test: `layer_instances_share_one_buffer` (hai buffer dù một hay bốn lớp, mỗi lớp bằng từng byte khi vẽ một mình),
  `shared_spans_are_contiguous_and_bounded`; đột biến M61, M62.

**Số THĂM DÒ, không dùng để kết luận** (home1, không độc quyền, tải ngoài 8,55 lõi, 6 vòng xen kẽ, một tiến trình mỗi cảnh mỗi vòng;
log `<pm>/macon-engine/results/layer-n2/explore-1.log`):

| µs mỗi lớp so bản phẳng | trước (`814a25fd`) | sau (`370f43b2`) |
|---|---:|---:|
| `encode + upload`, 20 lớp | 12,92 | 5,79 |
| `encode`, 20 lớp | 6,57 | 5,20 |
| `upload`, 20 lớp | 6,36 | 0,60 |
| `encode + upload`, 40 lớp | 12,66 | 5,78 |
| tỉ số 40 / 20 | 0,980 | 0,998 |

Kiểm trên `370f43b2`:

- A/B I-L1 (Phụ lục B, bản vá v3; A = `main` `4d8ff350`): `FULL_EQUAL 170/170`, `AB_ALL_EQUAL`, bảng 82 dòng `9a148d92…5b2906` ở cả hai
  cây. Log: `<pm>/macon-engine/results/layer-n2/ab-mut-1.log`.
- `cargo test --workspace` với `MACON_REQUIRE_GPU=1` trên laptop: lib 1.790 đạt, 0 trượt (bỏ `offscreen_` và hai test OOM). `fmt`, clippy,
  `cargo doc`, ranh giới, CODEMAP trên home1: đạt.
- Đột biến M61, M62: 2/2 KILLED. Các đột biến khác không chạy lại; test của bộ kit (gồm kiểm điểm vá) đạt.

N-2 vẫn **CHƯA ĐO** theo đăng ký. Mã đã đổi, nên N-1 cũng phải đo trên cây này.

### Kết quả A/B I-L1 (điều kiện (d))

Phụ lục B, bản vá v3 nguyên văn; `ab.sh` chỉ thêm bước dựng hai cây song song trước khi chạy. A = `main` `4d8ff350`, B = `b9705187`, home1,
llvmpipe: mỗi cây 170 tệp, `FULL_EQUAL 170/170`, `AB_ALL_EQUAL`, bảng 82 dòng `9a148d92…5b2906` ở cả hai cây, `REMOTE_EXIT=0`. Log ngoài
repo: `<pm>/macon-engine/results/layer-b4r/ab-1.log`.

### Kết quả từng pha (điều kiện (a))

Lượt `b4r-measure-phases`, home1, một lượt, 2026-12-24, `REMOTE_EXIT=0`, tải ngoài 0,115 lõi, công cụ ở `b9705187`. Trung vị của 10 tiến
trình mỗi cây, µs. "Biên độ" là lớn nhất trừ nhỏ nhất giữa các tiến trình của nhánh.

| hình | pha | main | nhánh | nhánh, không giữ `Vec` | nhánh − main | biên độ |
|---:|---|---:|---:|---:|---:|---:|
| 0 | encode | 8,62 | 8,54 | 8,48 | −0,08 | 2,65 |
| 0 | upload | 0,08 | 0,09 | 0,08 | +0,00 | 0,02 |
| 0 | build | 0,46 | 0,51 | 0,52 | +0,05 | 0,12 |
| 0 | damage | 0,88 | 0,85 | 0,87 | −0,03 | 0,21 |
| 0 | plan | 2,20 | 2,08 | 2,04 | −0,12 | 0,67 |
| 0 | passes | 4,54 | 4,52 | 4,46 | −0,02 | 1,38 |
| 400 | encode | 85,04 | 81,53 | 85,64 | −3,51 | 11,44 |
| 400 | upload | 10,26 | 10,27 | 10,18 | +0,01 | 1,72 |
| 400 | build | 70,60 | 66,63 | 71,05 | −3,97 | 7,61 |
| 400 | damage | 5,79 | 6,35 | 5,88 | +0,57 | 0,71 |
| 400 | plan | 2,19 | 2,17 | 2,04 | −0,03 | 0,23 |
| 400 | passes | 15,91 | 16,00 | 15,78 | +0,09 | 2,52 |
| 1.600 | encode | 290,45 | 276,35 | 281,85 | −14,10 | 14,79 |
| 1.600 | upload | 19,36 | 19,45 | 19,27 | +0,09 | 1,22 |
| 1.600 | build | 257,84 | 246,05 | 252,43 | −11,80 | 14,23 |
| 1.600 | damage | 20,97 | 20,68 | 20,71 | −0,29 | 1,01 |
| 1.600 | plan | 2,31 | 2,19 | 2,13 | −0,12 | 0,09 |
| 1.600 | passes | 25,23 | 25,22 | 25,09 | −0,01 | 1,44 |
| 6.400 | encode | 1109,98 | 1113,30 | 1094,62 | +3,32 | 48,97 |
| 6.400 | upload | 53,40 | 53,59 | 53,59 | +0,19 | 0,67 |
| 6.400 | build | 1018,26 | 1021,31 | 1007,03 | +3,05 | 46,68 |
| 6.400 | damage | 76,82 | 76,41 | 76,34 | −0,41 | 5,53 |
| 6.400 | plan | 2,42 | 2,22 | 2,16 | −0,20 | 0,10 |
| 6.400 | passes | 59,82 | 60,11 | 59,82 | +0,28 | 0,93 |

- `build`, `damage`, `plan`, `passes` là phần của `encode`; hai pha `begin` và `end` dưới 0,6 µs mỗi pha, không đổi, có trong log.
- **Không pha nào của nhánh chậm hơn main vượt biên độ**, ở cả bốn mức hình. Chênh của `build` không tăng đều theo số hình (+0,05, −3,97,
  −11,80, +3,05 µs), nên không thấy chi phí thêm trên mỗi hình.
- Cây không giữ `Vec` cũng không chậm hơn main vượt biên độ. Vậy ở cây này không thấy mức chậm +5 đến +7 % của `fd5ae5a`, kể cả khi bỏ
  `BuildSpare`. **Nguyên nhân gốc của mức chậm cũ chưa được xác định**; phép đo này chỉ cho thấy nó không còn hiện ra ở bản release.
- Giới hạn: 10 tiến trình mỗi cây, biên độ của `encode` tới 13 % ở 400 hình. Bảng này để tìm chỗ chậm, không đủ để kết luận mức 2 %;
  kết luận N-1 thuộc hai lượt `n1-exe` và `n1-test`.

### Trạng thái N-1 và đột biến

- **N-1 chưa có số nào, nên chưa đạt.** `n1-exe` gửi 11:08 ngày 2026-12-24 và còn chờ ở cổng độc quyền (PM hoãn phép đo từ 11:04);
  `n1-test` chưa gửi. Chạy lần lượt, không xếp chồng, vì thư mục trên home1 quá 180 phút có thể bị cổng khác dọn:
  `prepare.py n1 <ra> b9705187 4d8ff350`, rồi `python3 kit/run.py n1-exe`, xong mới `python3 kit/run.py n1-test`.
- Nếu trượt: tìm nguyên nhân bằng `phases`, sửa, chạy lại cổng và A/B I-L1, đăng ký lại. Không nới +2 %.
- Đột biến M40, M55, M57–M60 trên `b9705187`: 6/6 KILLED. Các đột biến khác không chạy lại trên cây này; neo của chúng vẫn khớp.

## Nhật ký eng-n1-s0 (2026-12-25, issue #241)

(Cây đo đã đổi: xem nhật ký eng-379-main bên dưới.) **Trạng thái N-1: CHỜ ĐO LẠI** trên commit mã cuối `fee012ea` (đã gộp `origin/main` `327f16f8`). Mục này không có số đo thời gian mới.

### Kết quả N-1 đã đăng ký (`370f43b2` so `4d8ff350`): KHÔNG ĐẠT

- `n1-test`: `s0` `encode` **+4,56 %** (KTC 4,43..4,80; 85,9 → 89,8 µs), quá trần +2 %. `direct` `encode` −0,77 %, `render` đạt.
- `n1-exe`: không kết luận được (26 vòng dùng được, cần 30). Số thô, không để kết luận: `s0` 83,3 → 89,5 µs, `direct` 110,4 → 113,2 µs.

### Cách tìm

Chạy từng lệnh (`ptrace`) đúng MỘT lần `draw_frame` (lần thứ 26) của nhị phân không sửa, giải mã bằng `objdump`, rồi đếm lệnh, nhánh và
dòng cache theo pha và theo hàm. Thêm một mô hình đường ống (4 lệnh/chu kỳ, ROB 192, phạt 12 chu kỳ cho lần đọc bị chặn). Số lệnh là số đếm;
**số chu kỳ là suy luận từ mô hình**, không phải đo. `rep movs/stos` dừng một lần mỗi vòng lặp nên được gộp thành một lệnh. Công cụ ở ngoài
repo: `<pm>/tmp/layer-n1s0/kit/`; log `diag9.log` (trước khi sửa), `diag10.log` (cây cuối).

### Nguyên nhân khả dĩ (chưa chứng minh bằng thời gian)

- **Bác bỏ:** nhiều lệnh hơn, nhiều nhánh hơn, nhiều lỗi L1 hơn, struct phình to, cấp phát thêm. Ở `370f43b2` nhánh chạy ÍT lệnh hơn main ở cả
  bốn ca (bảng dưới).
- **Tìm thấy, theo từng hình:** `add_rect_shape::<false>` trả hộp quad `Option<[f32; 4]>` qua bộ nhớ bằng bốn lần ghi 4 byte; khoảng 20 lệnh
  sau, `add_list` đọc lại bằng một lần đọc 16 byte. CPU không chuyển tiếp được dữ liệu từ nhiều lần ghi nhỏ sang một lần đọc lớn (store-to-load
  forwarding bị chặn), nên lần đọc phải chờ. Nó xảy ra một lần mỗi hình (400 ở `s0`, 600 ở `direct`), trên đường tính damage. Ở main
  `4d8ff350` lần đọc tương ứng cách lần ghi khoảng 258 lệnh nên vô hại.
- **Mức chắc chắn:** việc đọc bị chặn thấy trực tiếp trong vết lệnh. Phần thời gian của nó là suy luận. Mô hình khớp dấu ở `s0`
  (+2,7 % so với +4,56 % đo được) nhưng **sai dấu ở `direct` bản test** (+4,5 % so với −0,77 % đo được). Vì vậy đây là nguyên nhân có bằng
  chứng ở mức lệnh, chưa phải nguyên nhân đã chứng minh bằng thời gian.

### Sửa (`ed1c6a07`, `1b1193cc`, `7717936b`)

- Khung không lớp không còn mang tham số lớp: `add_rect_shape` không generic nữa. Trong lớp có target, `add_layer_rect` ghi hình như ngoài lớp
  rồi `place_written_rect` dời gốc và nhân hệ số trên instance vừa ghi.
- `add_rect_leaf` dựng hình và ghi damage trong cùng một hàm, dùng hộp quad ngay chỗ tính, không trả qua bộ nhớ.
- Đã thử và bỏ: `#[inline(always)]` cho `add_rect_shape` (vẫn bị chặn); chỉ đưa thân hàm về như main (bản test vẫn bị chặn); gộp cả vào
  `add_list` (example release thêm 27 lệnh mỗi hình); `#[inline]` cho `DamageTracker::leaf` (bị chặn trở lại).
- Giới hạn: kết quả phụ thuộc cách trình biên dịch sinh mã. Không test nào giữ được nó; đổi `add_rect_leaf` hay đổi rustc thì phải đếm lại.

### Số lệnh và mô hình của `encode`

"Chặn" là phần chu kỳ mô hình mất vì đọc bị chặn (mô hình đủ trừ mô hình bỏ phạt).

| nhị phân, cảnh | lệnh: main cũ | trước sửa | main mới | cây cuối | cuối so main mới | chu kỳ mô hình: main cũ / trước sửa / main mới / cuối | chặn: trước sửa / main mới / cuối |
|---|---:|---:|---:|---:|---:|---|---|
| test `s0` | 544.511 | 526.711 | 582.520 | 554.070 | −4,9 % | 149.196 / 153.177 / 158.854 / 151.031 | 5.729 / 120 / 133 |
| test `direct` | 781.157 | 728.899 | 836.574 | 785.632 | −6,1 % | 210.838 / 220.255 / 225.202 / 209.276 | 23.843 / 1.617 / 1.645 |
| exe `s0` | 544.570 | 533.492 | 531.821 | 530.339 | −0,3 % | 149.607 / 154.072 / 154.750 / 145.295 | 5.726 / 6.101 / 130 |
| exe `direct` | 748.959 | 733.575 | 738.080 | 727.872 | −1,4 % | 202.604 / 219.699 / 223.727 / 192.905 | 23.604 / 23.839 / 1.754 |

- Main cũ `4d8ff350`, trước sửa `370f43b2`, main mới `327f16f8`, cây cuối `fee012ea`.
- **Main mới tự có lỗi đọc bị chặn này ở example release** (`add_list`, cách lần ghi 19 lệnh). Nên `n1-exe` so với `327f16f8` có thể đẹp hơn
  so với `4d8ff350`: một phần chênh là main chậm đi, không phải nhánh nhanh lên. Muốn tách ra thì đo thêm với `4d8ff350`.
- **Bản test cũng lệch theo cây đối chứng:** ở `s0`, main mới nhiều hơn main cũ 7,0 % lệnh (mô hình +6,5 %). So với main mới, nhánh ít hơn 4,9 %
  lệnh; so với main **cũ**, nhánh **nhiều hơn 1,8 %** lệnh (mô hình +1,2 %), sát trần +2 %.
- Bản test của nhánh tăng lệnh sau khi gộp, chỉ một phần vì main tăng: từ `7717936b` nhánh tăng khoảng 41,7 nghìn lệnh ở `s0`, main tăng khoảng
  25,6 nghìn.

### Gộp `origin/main` (`647c7d59`, `20251b77`, `fee012ea`)

- Gộp với `rerere` tắt: `rerere` chung của các worktree đã chèn mã WP-BLUR của nhánh khác vào lần gộp đầu, nên bỏ lần đó và giải tay.
- `gpu/batch.rs`: `filled_buffer` của nhánh gọi `filled_buffer_parts` của main. `gpu/clip/rounded.rs`: bản ghi clip giữ gốc của target.
  `gpu/context/replay.rs`: xếp loại trường mới `effects` và `meshes`.
- `20251b77`: test mới của main `content_bounds_contains_right_aligned_rtl_ink` gọi `content_bounds` thiếu hai tham số của nhánh.
- `fee012ea`: `main` thêm `gpu/retry.rs` (#427, chưa nối vào khung); chỉ xung đột ở `//!` của `gpu/mod.rs` và CODEMAP.
- `docs/RELEASE_NOTES.md` bằng `origin/main`; CODEMAP sinh lại.

### Kiểm trên `fee012ea`

- home1: `cargo fmt --check`, clippy `-D warnings`, `cargo doc -D warnings`, ranh giới, CODEMAP, tài liệu người dùng, 348 test Python của
  `tools`, 20 test của `changes/WP-LAYER`, `run.py --self-test`: đạt.
- laptop, `MACON_REQUIRE_GPU=1`: `cargo test --workspace` 2.529 đạt, 0 trượt (gồm test lớp; bỏ `offscreen_` và hai test OOM).
- home1, `MACON_REQUIRE_GPU=1`: golden `offscreen`, `clip`, `text_rtl_golden`, `image`, `alpha_pixels` đạt.
- A/B I-L1 (Phụ lục B, bản vá v3; A = `327f16f8`, B = `fee012ea`): `FULL_EQUAL 170/170`, `AB_ALL_EQUAL`, bảng 82 dòng `9a148d92…5b2906` ở cả hai.
- Đột biến M50, M51 (đổi neo) và M63, M64 (mới): 4/4 KILLED, chạy trên `20251b77` (mã `gpu/draw*` không đổi ở `fee012ea`). Các đột biến khác không chạy lại; neo của chúng vẫn khớp.

### Đăng ký sửa đổi cho lần đo lại (2026-12-25, ghi TRƯỚC khi có số nào của cây này)

Đăng ký cũ ghi cây đối chứng là `4d8ff350`. Sau khi gộp, main đã là `327f16f8`, và main mới tự chậm hơn theo số lệnh. Chỉ so với main mới thì phần
main chậm đi sẽ che phần nhánh chậm đi. Theo review độc lập, lần đo lại **chặt hơn**:

- Nhánh `fee012ea`, đo với **cả hai** cây đối chứng: `4d8ff350` (mốc đã đăng ký) và `327f16f8` (main hiện tại).
- **N-1 đạt chỉ khi cả tám số đo đạt với cả hai cây (16 trên 16).** Trần +2 %, cảnh, số vòng, điều kiện loại vòng và công cụ không đổi.
- Một lượt CHƯA ĐẠT thì dừng, không đo tiếp. Lượt không kết luận được thì chạy lại đúng lượt đó; không gộp số giữa các lượt.
- Chênh giữa hai main là việc riêng của main, không dùng để miễn cho nhánh.

### Lệnh đo cho PM

Thứ tự: so main cũ trước (dễ trượt nhất), rồi main mới, rồi N-2.

```sh
python changes/WP-LAYER-perf/prepare.py n1 "$TREES/b4r2-n1old" fee012ea 4d8ff350
python changes/WP-LAYER-perf/prepare.py n1 "$TREES/b4r2-n1" fee012ea 327f16f8
# mỗi cây hai lượt, chạy lần lượt:
bash "$RC" "$TREES/<cây>" b4r2-measure-n1-test "python3 kit/run.py n1-test"
bash "$RC" "$TREES/<cây>" b4r2-measure-n1-exe "python3 kit/run.py n1-exe"
```

N-2 đã đạt ở `370f43b2` (8,088 µs mỗi lớp, tỉ số 0,847), nhưng đường hình trong lớp đã đổi (`place_written_rect`) và N-2 **chưa đo lại**:
`python changes/WP-LAYER-perf/prepare.py n2 "$TREES/b4r-n2" fee012ea`, rồi `python3 kit/run.py n2`. Main đi tiếp thì đếm lại trước khi đo.

## Nhật ký eng-379-main (2026-12-25, PR #379)

(Cây đo đã đổi: xem nhật ký eng-379-main2 bên dưới.) **Trạng thái N-1: CHỜ ĐO LẠI** trên commit mã cuối `ddaf44dc`. Mục này chỉ đếm lệnh, không có số đo thời gian.

### Gộp `origin/main` `e387be5a` (`3aa0644f`)

- `gpu/draw.rs`: `BatchPlan::push_rect(instance[2], instance[3], clip)` của main (#434, #439) nằm trong `add_rect_shape_then`, nên mọi
  đường ghi hình màu đặc (`add_rect_leaf`, `add_layer_rect`, hình có bóng) đều nhận ra hình mỏng. `place_written_rect` chỉ dời gốc và nhân
  alpha, không đổi cỡ, nên loại lượt vẫn đúng. Gradient lùi về `fill` giữ `push_rect` của main.
- `341812dc`: test `layer_thin_rects_cover_half_a_pixel` (lớp có target và lớp làm phẳng, có bóng hay không). Đẩy cố định
  `BatchKind::Rect` thì test trượt: alpha 96 thay 64.
- `docs/RELEASE_NOTES.md` bằng `origin/main`; CODEMAP sinh lại.

### Giảm lệnh mỗi hình (`ddaf44dc`)

- `write_floats` xét dung lượng `Vec` cho từng số trong 16 số, 12 lệnh mỗi số. `write_quad` thêm cả 64 byte một lần.
- Cần nó: với bản gộp #434 chỉ sửa `push`, `encode` của bản test vẫn hơn main cũ 2,8 % ở `s0` (559.271 so với 543.883 lệnh).
- **Đánh đổi:** `write_quad` đọc lại instance bằng bốn lần đọc 16 byte ngay sau các lần ghi 4 byte, nên có thêm bốn lần đọc bị chặn
  mỗi hình (loại lỗi của nhật ký eng-n1-s0). Giá trị đọc chỉ để ghi đi, không phép tính nào chờ nó. Mô hình vẫn cho tổng chu kỳ giảm,
  nhưng đó là suy luận; phép đo N-1 mới kết luận.

### Số lệnh

Cách đếm của eng-n1-s0, lần gọi thứ 26. Khác lần trước: bỏ lệnh trong `[vdso]` (đọc đồng hồ), vì khi chạy từng lệnh phần này lặp lại
ngẫu nhiên, có lượt thêm 56 nghìn lệnh. `render` là `OffscreenRenderer::render` trên luồng gọi, trung bình hai lượt; không gồm luồng của
adapter phần mềm.

| nhị phân, cảnh | main cũ `4d8ff350` | main mới `e387be5a` | cuối `ddaf44dc` | so main cũ | so main mới |
|---|---:|---:|---:|---:|---:|
| `encode` test `s0` | 544.759 | 578.764 | 483.759 | −11,2 % | −16,4 % |
| `encode` test `direct` | 779.837 | 831.626 | 680.971 | −12,7 % | −18,1 % |
| `encode` exe `s0` | 544.515 | 547.649 | 460.020 | −15,5 % | −16,0 % |
| `encode` exe `direct` | 748.218 | 752.460 | 624.738 | −16,5 % | −17,0 % |
| `render` test `s0` | 1.037.744 | 1.071.811 | 977.866 | −5,8 % | −8,8 % |
| `render` test `direct` | 1.997.978 | 2.048.750 | 1.896.444 | −5,1 % | −7,4 % |
| `render` exe `s0` | 1.035.109 | 1.038.643 | 951.217 | −8,1 % | −8,4 % |
| `render` exe `direct` | 1.955.764 | 1.960.227 | 1.831.789 | −6,3 % | −6,6 % |

| chu kỳ mô hình của `encode` (phần do đọc bị chặn) | main cũ | main mới | cuối |
|---|---:|---:|---:|
| test `s0` | 149.561 (135) | 157.996 (128) | 136.314 (2.923) |
| test `direct` | 210.788 (1.603) | 223.988 (1.556) | 189.491 (8.291) |
| exe `s0` | 149.727 (132) | 150.823 (119) | 130.476 (2.922) |
| exe `direct` | 202.492 (1.639) | 203.440 (1.671) | 173.327 (8.071) |

- Số của bản test có thể đổi vài phần trăm theo lần dựng dù cùng mã: main `95481b9b` ở `direct` ra 851.943 tới 878.654.

### Kiểm trên `ddaf44dc` (home1)

- `cargo fmt --check`, clippy, `cargo doc`, ranh giới, CODEMAP, tài liệu người dùng, test Python của `tools`: đạt.
- `MACON_REQUIRE_GPU=1 cargo test --workspace` (bỏ `offscreen_` và một test OOM): 2.596 đạt, 0 trượt.
- A/B I-L1 (Phụ lục B, bản vá v3, thêm bước dựng hai cây song song; A = `e387be5a`): `FULL_EQUAL 170/170`, `AB_ALL_EQUAL`, bảng 82 dòng
  `9a148d92…5b2906` ở cả hai.
- **Chưa rõ:** trước đó hai trong bốn lượt `--lib`, trên các cây tạm cùng nội dung gộp #434, chết với `SIGABRT` khi home1 tải nặng. Bộ lọc
  log bỏ mất tên test. Khả dĩ là watchdog của test (chờ khoá GPU quá 300 s), chưa chứng minh; chưa thử `main` trong cùng điều kiện.

### Lệnh đo cho PM

Quy tắc đã đăng ký giữ nguyên (16 trên 16, trần +2 %); chỉ thay commit của nhánh và của main hiện tại:

```sh
python changes/WP-LAYER-perf/prepare.py n1 "$TREES/b4r3-n1old" ddaf44dc 4d8ff350
python changes/WP-LAYER-perf/prepare.py n1 "$TREES/b4r3-n1" ddaf44dc e387be5a
python changes/WP-LAYER-perf/prepare.py n2 "$TREES/b4r3-n2" ddaf44dc
```

## Nhật ký eng-379-main2 (2026-12-25, PR #379)

**Trạng thái N-1: CHỜ ĐO LẠI.** Mục này không có số đo thời gian.

### Đăng ký N-1 (ghi TRƯỚC mọi số đo của cây này)

- Hai cây đối chứng: `4d8ff350` (mốc đã đăng ký từ đầu, giữ nguyên) và `436ba417` (main hiện tại `96bbfea9`, thay `e387be5a`, cộng đúng
  một commit chỉ đổi mã test; lý do ở mục "Bộ đếm chi phí của test"). Commit mã cuối của nhánh: `54637aaf`.
- Ba bản đăng ký trước, đều chưa có số đo thời gian nào: `53c3fd77` trần (`1685bf9c`), `07ae06e3` (`5302d2d3`), `e373394c` (`2958ec2b`).
  Main đi tiếp (#449, #450, #451, #454) nên mốc đổi theo. Mốc có commit test ở trên chặt hơn main trần: bản test của nó ít lệnh hơn, mã phát hành thì y hệt.
- **Đạt chỉ khi cả tám số đo đạt với cả hai cây (16 trên 16).** Trần +2 %, cảnh, số vòng, điều kiện loại vòng và công cụ không đổi. Một lượt
  CHƯA ĐẠT thì dừng; lượt không kết luận được thì chạy lại đúng lượt đó, không gộp số giữa các lượt.
- `53c3fd77` đã có `write_quad` (#447), nên tối ưu đó không còn là lợi thế riêng của nhánh khi so với main hiện tại. So với `4d8ff350` thì vẫn còn.
- **`BuildSpare` (giữ `Vec` instance của lớp chính giữa các khung) là tối ưu chung mà chỉ nhánh có.** Nó làm nhanh cả khung không lớp, nên có
  thể che một phần chi phí của lớp. Kết quả đạt phải nêu điều này; số lệnh khi tắt `BuildSpare` ghi ở bảng bên dưới.

### Gộp `origin/main` `53c3fd77` (`7c46d2e2`)

Xung đột văn bản ở `gpu/draw.rs`, `gpu/context.rs`, `gpu/mod.rs`, CODEMAP. Những chỗ trình biên dịch không báo, đã đối chiếu bằng mã:

- **3D (#436):** `Nesting::draws` có nhánh cho ô 3D: ô chỉ vẽ ở tầng chính, ô nằm trong lớp bị bỏ và đếm vào `nested_skipped`.
- **Mục 10.9 của `changes/E-D3.md` (#448):** (1) lớp có target ghép bằng đúng một lượt `Viewport`, nên hai dãy số thứ tự con khớp;
  (2) giữ `lost = skipped != culled`, không bộ đếm lớp nào đọc `skipped`; (3) lớp lùi vì ngân sách góp vào dấu thả của khung, nên khung đó
  là toàn khung, và không góp vào `effects_degraded`; (4) damage của lớp là khối nguyên; (5) test bên dưới.
- **Sổ pool (#442):** target của lớp vào sổ ở loại `EffectTransient`.
- **#263:** `BatchKind::Rect` chỉ được đẩy qua `push_rect`.

Test mới (`caf22985`): oracle của `partial_tests` thêm ba loại lớp; lớp ngoài vùng hỏng không bị vẽ lại; lớp lùi vì ngân sách ở ngoài vùng hỏng
làm khung thành toàn khung; kế hoạch P mất một lớp thì khung sau là toàn khung; target của lớp có trong sổ.

### Gộp `origin/main` `f4a10942` (`56def817`, `3fb36b56`)

Xung đột văn bản chỉ ở CODEMAP. `56def817` một mình KHÔNG biên dịch, `3fb36b56` sửa:

- **#449 (ô rảnh nhường ở mọi mức MSAA):** `Gpu::samples` không còn, nên bỏ khỏi danh sách trường của `ReplayMark`. Target của lớp xin chỗ qua
  `Gpu::target_room` như viewport, và khi rảnh thì là ô `Idle` thường, nên nó nhường và được nhường theo thang mới mà không sửa mã. Bộ test
  nhường ô rảnh nay có thêm lớp (`a3e2e05b`).
- **#450 (canh lề):** test biên của chữ canh lề gọi `content_bounds` theo chữ ký có `room` và `nesting`. Biên lấy vị trí glyph đã dàn, không sửa mã.

### Gộp `origin/main` `96bbfea9` (`54637aaf`), rồi `393c7378`

- **#454 (vẽ một phần ở cửa sổ):** hai chỗ của `changes/E-D3.md` mục 11.4 đã vào (`copy_dst = output.is_some()`, `output_scene` ở pass `Copy`).
  `Gpu::scene_output` xếp loại "giữ" trong `ReplayMark`. Oracle cửa sổ dùng chung `Script`, nên có ba loại lớp mà không thêm mã.
- Hỏng âm thầm đã sửa: `a_window_without_the_flag_does_the_work_of_a_plain_draw` so `draw_cost` của hai bộ vẽ. Phép đếm nay phải được bật, nên nếu
  để nguyên thì test so `None` với `None`. Test bật phép đếm ở cả hai bên và đòi kết quả khác 0; nhánh `perf/opt-in-draw-cost` có cùng bản sửa.
- **#461 (`393c7378`):** chỉ thêm test, tài liệu và một tên trong công cụ CODEMAP. Mã engine như `96bbfea9`, nên mốc N-1 và cây đo giữ nguyên.

### Bộ đếm chi phí của test (`1a2df43f`; nhánh riêng `perf/opt-in-draw-cost`, nay ở `436ba417`)

- #448 cho bản `cfg(test)` tính `partial::Cost` ở mọi khung. Phần này không có trong bản phát hành, nhưng N-1 đo cả bản test. Trước khi sửa,
  `encode` bản test của nhánh hơn `4d8ff350` 3,1 % (`s0`) và 5,2 % (`direct`), dù vẫn ít hơn main hiện tại 2,2 % và 3,2 %.
- Bản sửa chỉ đếm khi một test yêu cầu. Nó là việc chung, không thuộc lớp: commit tách riêng ở nhánh `perf/opt-in-draw-cost` (gốc `53c3fd77`, đã gộp `96bbfea9`)
  để vào main trước. Cây đối chứng main hiện tại có cùng bản sửa, nên nó không che chi phí của lớp.

### Số lệnh

Cách đếm của nhật ký trước (bỏ `[vdso]`; `render` là trung bình hai lượt, luồng gọi). Đây là số lệnh, không phải thời gian. Bảng này thay các bảng
trước của mục này (`5302d2d3`, `f5f2269e`).

| nhị phân, cảnh | main cũ `4d8ff350` | main mới `436ba417` | nhánh `54637aaf` | nhánh, tắt `BuildSpare` | nhánh so main cũ | nhánh so main mới | tắt `BuildSpare` so main mới |
|---|---:|---:|---:|---:|---:|---:|---:|
| `encode` test `s0` | 544.599 | 502.990 | 488.604 | 494.740 | −10,3 % | −2,9 % | −1,6 % |
| `encode` test `direct` | 781.299 | 720.731 | 690.659 | 710.511 | −11,6 % | −4,2 % | −1,4 % |
| `encode` exe `s0` | 544.185 | 475.177 | 462.196 | 469.804 | −15,1 % | −2,7 % | −1,1 % |
| `encode` exe `direct` | 747.998 | 646.223 | 626.780 | 646.141 | −16,2 % | −3,0 % | −0,0 % |
| `render` test `s0` | 1.038.587 | 998.430 | 982.476 | 989.998 | −5,4 % | −1,6 % | −0,8 % |
| `render` test `direct` | 1.997.984 | 1.937.318 | 1.904.327 | 1.922.307 | −4,7 % | −1,7 % | −0,8 % |
| `render` exe `s0` | 1.034.362 | 966.240 | 953.376 | 960.337 | −7,8 % | −1,3 % | −0,6 % |
| `render` exe `direct` | 1.957.642 | 1.853.702 | 1.835.169 | 1.855.334 | −6,3 % | −1,0 % | +0,1 % |

- `encode` không vượt ngưỡng +1 % so main mới ở dòng nào, kể cả khi tắt `BuildSpare`. Vì vậy không thêm tối ưu.
- `BuildSpare` chiếm 43 tới 100 % phần giảm của `encode` so main mới; ở `encode` exe `direct`, tắt nó thì nhánh bằng main mới.

### Lệnh đo cho PM (chưa chạy)

Thứ tự lượt (đăng ký 2026-12-25, TRƯỚC khi có số nào): so main mới trước, vì theo số lệnh nó sát trần hơn; rồi main cũ. Luật đạt không đổi: đủ bốn lượt, 16/16, trần +2 %.

`bash <thư mục tạm của PM>/b4r4-measure.sh` (năm lượt, khoảng 10 giờ, độc quyền home1, tự dừng khi máy bận). Ba cây dựng bằng:

```sh
python changes/WP-LAYER-perf/prepare.py n1 "$TREES/b4r4-n1old" 54637aaf 4d8ff350
python changes/WP-LAYER-perf/prepare.py n1 "$TREES/b4r4-n1" 54637aaf 436ba417
python changes/WP-LAYER-perf/prepare.py n2 "$TREES/b4r4-n2" 54637aaf
```

## Nhật ký eng-379-prep (2026-12-26, nhánh `prep/layers-on-main`)

Gộp `origin/main` `c812cf24` (nhóm tứ giác, ô 3D công khai, bảng chữ theo hệ, COLR v1, path). Nhánh này chỉ để chuẩn bị; nhánh của #379 và cây
đang đo không bị đụng. **Mục này không có số đo thời gian.**

### Đổi so với nhật ký trước

- **Ô 3D trong lớp nay được vẽ.** Trước đây ô bị bỏ và đếm `nested_skipped`. Ô là nút con của lớp có target, hoặc của lớp chính khi lớp làm phẳng
  hay lùi. Viewport và lớp trong lớp vẫn bị bỏ tới b6; lớp trong viewport cũng vậy, kể cả ô 3D trong lớp đó.
- **Dựng lại hay lùi sau dựng dùng tiếp ô đã nhận chỗ** (`LayerBuild::spare_cells`). Target không bỏ pin được trong khung, nên xin lần hai sẽ
  tốn gấp đôi chỗ và có thể làm mất ô.
- **Nhóm tứ giác trong lớp:** camera trừ gốc của target. Bản ghi camera thêm hệ số alpha cho lớp lùi (48 thành 64 byte dùng, bước 256 byte và số
  byte tải giữ nguyên). Khi hệ số dưới 1, nhóm không khe về lại diện tích chính xác, như nhóm có màu bán trong suốt.
- **Bảng chữ theo hệ:** `TextMark::entries` và `Cached::order` đếm mọi hệ chữ. Một khung chỉ dùng một `TextSystem`, nên phần cần rút khi phát lại
  luôn ở bảng của hệ đang vẽ (`debug_assert` ở `begin_replay`).
- **COLR v1:** glyph lấy từ lần dựng bị bỏ không có texel, nên không bao giờ được giữ vào `GlyphImages`.

### Mã đường nóng khác bản đã đo `54637aaf`

Mọi điểm dưới đây chạy cả ở khung không có lớp. Pass, lượt vẽ, buffer và byte không đổi (`frame_cost_tests`, số ghi từ main); số lệnh máy và
thời gian thì chưa đo.

| Chỗ | Khác | Nguồn |
|---|---|---|
| `TextRenderer::slot`, `insert_slot` | tra `table.slots` của hệ đang chọn; thứ tự chèn cộng thêm `parked_slots`; glyph trượt cache còn qua `refused`, `images` và hàm `place` tách riêng | main (#475, #437), ghép với `Cached` của nhánh |
| `queue_text`, `end_frame` | một phép so mã hệ chữ mỗi primitive chữ; một lời gọi cuối khung | main |
| `LayerBuild`, `BuiltLayer` | thêm `quads` (hai `Vec` rỗng) và, chỉ ở nhánh, `spare_cells` (một `Vec` rỗng): struct lớn hơn, không cấp phát | main và nhánh |
| `used()` | cộng thêm byte bản ghi camera; hàm này chạy ở mỗi primitive | main |
| `add_list`, `encode_pass` | thêm nhánh `Quads`, `Scene3d`, `QuadGroup` trong `match`; `prepare_quads` trả ngay khi rỗng | main |
| `draw_frame` | phần 3D chạy cả ở bản phát hành: `settle_scene3d`, `count_scene3d`, xoá danh sách ô của damage | main |
| `begin_attempt`, cuối lần thử, byte giữ | cộng kho tứ giác và lưới, `scene_counts`, `images.fit_memory` | main |

**Kết luận: cần đo lại N-1 trên cây gộp.** Số của `54637aaf` không chuyển sang được: đường chữ, `LayerBuild` và `add_list` đều đổi. Phần lớn khác
biệt đến từ main, nên cây đối chứng phải là main `c812cf24` hoặc mới hơn. Phần riêng của nhánh mới thêm ở khung không lớp chỉ là `spare_cells`.

### Test

`offscreen/layer_tests/leaf_kinds.rs`: từng loại lá (nhóm tứ giác, nhóm không khe, ô 3D, nét đứt) ở làm phẳng, trong target, dựng lại và ba kiểu lùi;
damage, `R`, huỷ trước khi gửi, mất device, thiếu chỗ và đổi hệ chữ. Đột biến mới của kit: M65 tới M70.

### Kiểm (2026-12-26, laptop và home2, llvmpipe)

- fmt, clippy, `cargo doc`, ranh giới, CODEMAP, tài liệu người dùng, 348 test Python của `tools`: đạt.
- `MACON_REQUIRE_GPU=1 cargo test --workspace`, chia phần, gồm `offscreen_` và golden, bỏ hai test OOM
  (`gpu_out_of_memory_is_an_error_not_a_panic`, `texture_out_of_memory_fails_the_texture`): 0 trượt; `--lib` 2.470 đạt.
- Hai lệnh wasm của CI (thư viện, `--tests`): đạt.
- M65 tới M70: đều bị bắt, chạy tay thành hai bản dựng, mỗi bản ba đột biến. Chưa chạy lại cả kit.
- Chưa làm: A/B I-L1 trên cây gộp, N-1, N-2, adapter thật.

## Nhật ký eng-379-prep2 (2026-12-26, nhánh `prep/layers-on-main`)

Gộp `origin/main` `42569e35` (`efb57f7f`; #484 chỉ đổi mã test, mô hình và tài liệu của WP-BACKDROP, xung đột chỉ ở CODEMAP) và làm mục 2 và 5 của
review 379p. **Mục này không có số đếm lệnh hay số đo thời gian nào.**

### Ô 3D mất theo nội dung lồng (mục 5b)

- Trước đây viewport hay lớp bị bỏ trong lớp chỉ tăng `nested_skipped` nội bộ, nên `Diagnostics::scenes_skipped` công khai thiếu ô bên trong, trái với
  rustdoc của nó. Nay `Gpu::skip_nested` đếm cả hai, dùng chung cho đường vẽ (`add_list`) và lớp bị cull ở L3. Lớp trong viewport cũng vậy.
- Không đếm khi viewport hay hình của lớp nằm ngoài clip, hay lớp có opacity 0. Ô nằm ngoài vùng thấy được bên trong một viewport hay lớp bị bỏ vẫn được
  đếm, như viewport bị bỏ ở lớp chính: nội dung đó chưa được dựng.
- Mã mới chỉ chạy ở nhánh bỏ nội dung lồng. Khung không lớp không chạy thêm lệnh nguồn nào.

### Test mới (`offscreen/layer_tests/leaf_kinds.rs`)

- `a_cell_in_a_layer_keeps_four_samples` (mục 2): lớp có ô 3D và path ở `Off`, `Auto`, `X4`, dòng L4, L5, L7 tới L10; ô giữ đủ số mẫu, ảnh theo mô hình.
- `cells_lost_with_nested_content_are_counted` (5b): 12 dạng nội dung lồng ở L1, L3, L4, L5, L7 tới L10, và lớp trong viewport.
- `colr_v1_glyphs_of_a_rebuilt_layer_survive_a_full_atlas` (5a): L9 và L10 so với đường không lớp cùng lịch sử, về ảnh, `colr_rendered` và
  `glyphs_dropped`. Không tìm thấy lỗi ở mã đang có. Khi một khung không bao giờ vừa atlas thì offscreen trả lỗi, nên ở ca đó chỉ so các bộ đếm.
- Đột biến mới M71 tới M74; neo của M13 và M40 đổi theo `skip_nested`.

### Đăng ký N-1 và N-2 trên cây gộp (ghi TRƯỚC mọi số đo thời gian của cây này)

**Trạng thái: Chấp nhận 2026-12-26: Opus quyết, PM đồng ý.** Đoạn dưới là nguyên văn câu đăng ký, chỉ điền SHA và các số đã biết.

Luật này **nới** 16/16 còn 8/8, quyết ngày 2026-12-26 khi đã biết `main-test` của `54637aaf` đạt 4/4 (`encode` −8,18 % và −4,47 %, `render` +0,10 % và −0,26 %) và chưa biết ba lượt N-1 còn lại; số nào có thêm trước commit này: `old-test` cũng ĐẠT lúc 05:24 ngày 2026-12-26 (direct encode −6,15 %, direct render +0,06 %, s0 encode −1,89 %, s0 render −0,01 %); `main-exe` cũng ĐẠT lúc 07:03 ngày 2026-12-26 (direct encode −8,71 %, direct render −0,06 %, s0 encode −3,70 %, s0 render −0,02 %); `old-exe` cũng ĐẠT lúc 08:43 ngày 2026-12-26 (direct encode −13,47 %, direct render −0,08 %, s0 encode −8,45 %, s0 render −0,27 %). Lý do: so với `4d8ff350` thì trộn thay đổi của main; so với đúng main đã gộp thì chỉ còn phần của nhánh. (1) Chỉ dùng khi chuỗi b4r4 xong cả năm lượt, N-1 đạt 16/16 và N-2 đạt; một lượt CHƯA ĐẠT thì bỏ đường này, cây sau khi sửa phải đo đủ 16 số. Không đo cây gộp trước khi chuỗi xong. (2) A = `1add3d1d55e70b687e4b7f1d01d711554361fbc4`, B = `cbff781d946f9d7e4ab27bb872f52cfbdf3ea529`, đúng commit main đã gộp vào A; A' = A dựng lần nữa. (3) Một lượt `n1-test`, một lượt `n1-exe`: đạt chỉ khi cả 8 số có cận trên KTC 95 % ≤ +2 % và A/A' nằm trọn trong ±2 %. Cảnh, 36 vòng, cần ≥ 30 vòng, điều kiện loại vòng và công cụ không đổi (SHA-256: `run.py` `88ee01af…`, `s20_measure.rs` `14b1a270…`, `guard.py` `6b3feafa…`). Thêm một lượt N-2 trên A theo trần đã đăng ký. (4) Lượt **hỏng** chỉ gồm: `MEASURE_BUSY`, mất kết nối, lỗi công cụ hoặc PM dừng trước khi có `VERDICT` và chưa ai xem số thời gian; hoặc dưới 30 vòng dùng được. Lượt hỏng thì giữ log, ghi lý do, chạy lại từ vòng 0, không gộp số. (5) Lượt đủ vòng là lượt cuối: TRƯỢT, hay KTC ôm trần, đều là **chưa đạt** và không chạy lại. Ngoại lệ: chỉ A/A' ra ngoài mức cho phép và không số nào trượt hay ôm trần thì chạy lại đúng một lần, lấy lượt sau. (6) Trước khi đo, ghi số lệnh của A, A tắt `BuildSpare`, B, `436ba417` và `4d8ff350`; chỉ để báo. Main tự chậm đi thì mở issue riêng. Kết quả đạt phải nêu phần do `BuildSpare`.

- **B đổi so với câu gốc:** câu gốc ghi `42569e35bbeb29e1c63d07dd8091c04be04aaa16`. #485 đã vào main sau đó và đổi mã engine (nhóm tứ giác, thả tệp, cảm ứng), nên B là
  `cbff781d946f9d7e4ab27bb872f52cfbdf3ea529`, đúng commit main đã gộp vào A. Main đứng về mã tại B.
- **Chưa có số nào của A:** không số thời gian, không số lệnh. Đếm lệnh chỉ để báo, không phải điều kiện để đo.
- Chuỗi b4r4: bốn lượt N-1 đã đạt 16/16. `n2` bắt đầu lúc 08:43 ngày 2026-12-26 và **chưa có kết luận** lúc ghi mục này, nên điều kiện (1) chưa đủ.

Số đã biết của `54637aaf` trước commit này, ngoài `main-test` (chép từ log của chuỗi b4r4):

| lượt | số đo | vòng dùng | trung vị A/B % | KTC A/B % | KTC A/A' % | kết luận |
|---|---|---:|---:|---:|---:|---|
| `old-test` | direct encode | 36 | −6,15 | −6,24..−6,08 | −0,07..+0,14 | ĐẠT |
| `old-test` | direct render | 36 | +0,06 | −0,01..+0,16 | −0,11..+0,10 | ĐẠT |
| `old-test` | s0 encode | 36 | −1,89 | −2,10..−1,68 | −0,25..+0,08 | ĐẠT |
| `old-test` | s0 render | 36 | −0,01 | −0,20..+0,21 | −0,10..+0,21 | ĐẠT |
| `main-exe` | direct encode | 36 | −8,71 | −8,86..−8,63 | −0,21..+0,02 | ĐẠT |
| `main-exe` | direct render | 36 | −0,06 | −0,20..+0,08 | −0,15..+0,05 | ĐẠT |
| `main-exe` | s0 encode | 36 | −3,70 | −3,83..−3,41 | −0,42..+0,05 | ĐẠT |
| `main-exe` | s0 render | 36 | −0,02 | −0,31..+0,41 | −0,19..+0,23 | ĐẠT |
| `old-exe` | direct encode | 31 | −13,47 | −13,55..−13,38 | +0,00..+0,20 | ĐẠT |
| `old-exe` | direct render | 31 | −0,08 | −0,15..+0,00 | −0,09..+0,12 | ĐẠT |
| `old-exe` | s0 encode | 31 | −8,45 | −8,71..−8,17 | −0,48..+0,28 | ĐẠT |
| `old-exe` | s0 render | 31 | −0,27 | −0,48..+0,17 | −0,29..+0,24 | ĐẠT |

### Lệnh cho PM (chưa chạy lệnh nào)

Công cụ ở `<pm>/tmp`, ngoài repo. Cây đo đã dựng bằng `b4r5-prepare.sh`, chưa biên dịch. Kịch bản kiểm SHA của A và B, SHA-256 của kit, và từ chối chạy khi chuỗi b4r4 chưa đạt đủ năm lượt.

```sh
bash <thư mục tạm của PM>/b4r5-measure.sh check     # vài giây, tại máy dev
bash <thư mục tạm của PM>/b4r5-measure.sh smoke     # dựng và chạy thử ba lượt, không ra số
bash <thư mục tạm của PM>/b4r5-measure.sh count     # số lệnh của năm cây, chỉ để báo
bash <thư mục tạm của PM>/b4r5-measure.sh measure   # n1-test, n1-exe (khoảng 2 giờ mỗi lượt), n2 (khoảng 4,2 giờ); độc quyền home1
```

Mỗi lượt một log. Chuỗi dừng ở lượt đầu tiên không đạt, và kịch bản không chạy lại lượt đã đủ vòng, trừ ngoại lệ A/A' ở mục (5).

### Kiểm (2026-12-26)

- laptop, `MACON_REQUIRE_GPU=1`, llvmpipe, chia phần: `--lib` 2.476 đạt (`offscreen::` 457, còn lại 2.019), test tích hợp và doctest 563 đạt, 0 trượt; gồm
  golden và `offscreen_`, không tạo golden mới. Bỏ hai test OOM (`gpu_out_of_memory_is_an_error_not_a_panic`, `texture_out_of_memory_fails_the_texture`).
- fmt, clippy `-D warnings`, `cargo doc -D warnings`, hai lệnh wasm (thư viện, `--tests`), ranh giới, CODEMAP, tài liệu người dùng, 348 test Python của
  `tools`: đạt.
- M71 tới M74, M13, M40: đều bị bắt, chạy tay trên bản sao. M71, M13 và M40 chạy chung bản dựng với đột biến khác. Chưa chạy lại cả kit.
- Test của kit (`changes/WP-LAYER/test_mut_b4.py`) chỉ chạy trên Windows: 10 test mã thoát trượt vì kit từ chối hệ không phải POSIX; test neo đạt.
- Mã đo biên dịch được trên cả ba cây A, B, S (`cargo check --release`, lib test và example `layer_probe`); chưa chạy nhị phân nào.
- Chưa làm: đếm lệnh, N-1, N-2, A/B I-L1 trên cây gộp, adapter thật, `cargo deny`.

## Nhật ký eng-379-freeze (2026-12-26, nhánh `prep/layers-on-main`)

Gộp `origin/main` `cbff781d` (#485) thành A = `1add3d1d55e70b687e4b7f1d01d711554361fbc4`. **Mục này không có số đếm lệnh hay số đo thời gian nào của A.**

- **Xung đột thật ở bản ghi camera của nhóm tứ giác:** main thêm viền và cỡ nhỏ nhất, nhánh thêm `alpha`. Bản ghi nay có 19 số, `alpha` ở byte 72; phần
  dùng là 80 byte như main, bước 256 byte không đổi. Màu dải viền nhân `alpha` của lớp lùi như màu hình; trình biên dịch không báo chỗ này.
- **Biên:** hình to ra vẫn bị cắt theo ô nhìn, và biên của lớp lấy cả ô nhìn, nên không phải sửa `content_bounds`.
- **Test:** `leaf_kinds.rs` thêm loại lá `GrownQuads` (cỡ nhỏ nhất, viền bán trong suốt) ở mọi đường, và `quads_grown_into_the_view_of_a_layer_are_kept` (tâm hình
  ở ngoài ô nhìn, chỉ phần to ra lọt vào). Đột biến mới M75 (viền không nhân `alpha`), M76 (biên hụt mép trái).

### Kiểm (2026-12-26, llvmpipe)

- fmt, clippy `-D warnings`, `cargo doc -D warnings`, hai lệnh wasm, ranh giới, CODEMAP, tài liệu người dùng, test Python của `tools`: đạt.
- `MACON_REQUIRE_GPU=1`, chia phần: `offscreen::` 468 đạt; phần còn lại của workspace 2.634 đạt; 0 trượt. Gồm golden, không tạo golden mới. Bỏ hai test
  OOM (`gpu_out_of_memory_is_an_error_not_a_panic`, `texture_out_of_memory_fails_the_texture`).
- Kit đột biến b4 đầy đủ, laptop, sáu phần: 74/74 bị bắt. M4 cũ không còn biên dịch được (tham số đổi kiểu), đã viết lại cùng ý nghĩa và chạy lại.
- Wasm, `cargo doc`, A/B và phần ngoài `offscreen::` chạy trước lần sửa cuối, chỉ thêm một khung đệm vào một test của `leaf_kinds.rs`; `offscreen::`, clippy và kit chạy sau.
- A/B I-L1 (Phụ lục B, bản vá v3, laptop, LLVM 20.1.2; A = `cbff781d`, B = mã engine của A): `FULL_EQUAL 170/170`, `AB_ALL_EQUAL`, bảng 82 dòng `9a148d92…5b2906`.
- Chưa làm: đếm lệnh, N-1, N-2, adapter thật, `cargo deny`.

## Nhật ký eng-layer-numbers (2026-12-26, sau khi #379 vào main)

Kết quả của "Đăng ký N-1 và N-2 trên cây gộp" (nhật ký eng-379-prep2). A = `1add3d1d`, B = `cbff781d`, A' = A dựng lần nữa. home1 độc quyền, lõi 24–27,
llvmpipe. Mã ở `crates/` của main sau khi gộp #379 (`dcf1b13b`) giống hệt A. Log: `measure-5-n1-test`, `measure-5-n1-exe`, `measure-5-n2`, `count-5`.

**Kết luận: N-1 ĐẠT 8/8, N-2 ĐẠT (N-2a và N-2b).** Một phần mức giảm của `encode` là do `BuildSpare`, không phải do lớp (bảng số lệnh bên dưới).

### N-1: khung không lớp, A so B (trần: cận trên KTC 95 % ≤ +2 %, A/A' trong ±2 %)

| lượt | số đo | vòng dùng | trung vị A/B % | KTC A/B % | trung vị A/A' % | KTC A/A' % | B → A, µs | kết luận |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `n1-test` | direct encode | 36 | −7,00 | −7,11..−6,86 | +0,06 | −0,06..+0,15 | 116,8 → 108,6 | ĐẠT |
| `n1-test` | direct render | 36 | −0,01 | −0,10..+0,05 | +0,01 | −0,12..+0,10 | 19.751,3 → 19.750,2 | ĐẠT |
| `n1-test` | s0 encode | 36 | −3,71 | −3,88..−3,67 | +0,05 | −0,05..+0,17 | 87,7 → 84,4 | ĐẠT |
| `n1-test` | s0 render | 36 | −0,48 | −0,64..−0,22 | −0,03 | −0,23..+0,11 | 5.375,6 → 5.345,5 | ĐẠT |
| `n1-exe` | direct encode | 36 | −9,37 | −9,45..−9,22 | −0,08 | −0,21..+0,02 | 113,7 → 103,0 | ĐẠT |
| `n1-exe` | direct render | 36 | −0,02 | −0,09..+0,03 | −0,04 | −0,10..+0,04 | 19.785,4 → 19.775,4 | ĐẠT |
| `n1-exe` | s0 encode | 36 | −4,47 | −4,72..−4,19 | +0,14 | −0,18..+0,43 | 86,4 → 82,6 | ĐẠT |
| `n1-exe` | s0 render | 36 | −0,22 | −0,44..+0,16 | +0,14 | −0,18..+0,40 | 5.370,6 → 5.358,8 | ĐẠT |

### N-2: lớp có target, trên A

| số đo | vòng dùng | trung vị | KTC 95 % | KTC A − A' | trần | kết luận |
|---|---:|---:|---:|---:|---:|---|
| N-2a, µs mỗi lớp, 20 lớp | 36 | 8,501 | 8,419..8,562 | −0,031..+0,046 | 10 | ĐẠT |
| N-2b, mỗi lớp 40 / 20 | 36 | 0,825 | 0,817..0,831 | −0,007..+0,013 | 1,25 | ĐẠT |
| S20 − S20-thẳng, µs mỗi lớp | 36 | 10,772 | 10,725..10,834 | −0,048..+0,060 | không có | chỉ báo số |
| `encode` S20 so S20-phẳng, % | 36 | +98,700 | 97,641..99,478 | −1,365..+0,704 | trần cũ +20 | chỉ báo số |

Trần cũ +20 % vẫn **KHÔNG ĐẠT**; đăng ký mới không đổi kết quả đó.

### Số lệnh và phần do `BuildSpare` (chỉ để báo, đếm trước khi đo)

Cách đếm như các nhật ký trước (bỏ `[vdso]`; `render` là trung bình hai lượt). Đây là số lệnh, không phải thời gian.

| nhị phân, cảnh | `4d8ff350` | `436ba417` | B | A | A tắt `BuildSpare` | A so B | A tắt `BuildSpare` so B | B so `4d8ff350` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `encode` test `s0` | 545.714 | 504.198 | 497.778 | 485.094 | 491.339 | −2,5 % | −1,3 % | −8,8 % |
| `encode` test `direct` | 781.358 | 720.274 | 687.827 | 664.912 | 681.394 | −3,3 % | −0,9 % | −12,0 % |
| `encode` exe `s0` | 544.436 | 475.323 | 491.211 | 474.362 | 481.325 | −3,4 % | −2,0 % | −9,8 % |
| `encode` exe `direct` | 745.534 | 645.842 | 652.907 | 623.165 | 641.229 | −4,6 % | −1,8 % | −12,4 % |
| `render` test `s0` | 1.039.908 | 998.063 | 995.374 | 979.587 | 984.823 | −1,6 % | −1,1 % | −4,3 % |
| `render` test `direct` | 1.995.433 | 1.935.254 | 1.903.827 | 1.880.096 | 1.896.753 | −1,2 % | −0,4 % | −4,6 % |
| `render` exe `s0` | 1.035.596 | 966.740 | 982.800 | 967.977 | 973.330 | −1,5 % | −1,0 % | −5,1 % |
| `render` exe `direct` | 1.956.018 | 1.853.025 | 1.860.874 | 1.832.092 | 1.850.760 | −1,5 % | −0,5 % | −4,9 % |

- **Phần do `BuildSpare`** trong số lệnh `encode` giảm so B, tính (A tắt − A) / (B − A): test `s0` 49 %, test `direct` 72 %, exe `s0` 41 %, exe `direct` 61 %.
  Tắt `BuildSpare` thì A vẫn ít lệnh hơn B ở cả tám dòng. Phần này theo **thời gian** thì chưa đo.
- `encode` exe của main tăng số lệnh từ `436ba417` tới B: `s0` +3,3 %, `direct` +1,1 %; bản test thì giảm. Chưa đo thời gian giữa hai commit này.

### Điều kiện và lượt hỏng

- Điều kiện (1) đã đủ trước khi đo: `n2` của chuỗi b4r4 (`54637aaf`) xong lúc 12:56, ĐẠT với 33 vòng dùng: N-2a 8,961 (8,920..9,016), N-2b 0,796 (0,791..0,806).
- `n1-exe` có một lượt hỏng lúc 16:23: `MEASURE_BUSY` (6,33 lõi bận) trước khi đo, không có số nào. Giữ log, chạy lại từ vòng 0 lúc 16:31 theo mục (4).
- Log `n2` có đủ 36 vòng, `VERDICT_N2=ĐẠT` và `RUN_DONE`, nhưng không có `REMOTE_EXIT`: kịch bản gọi từ xa báo lỗi cú pháp sau khi phép đo đã xong (mã 2).
  Lỗi đến sau `VERDICT` nên không phải lượt hỏng theo mục (4).
- Tải ngoài cao nhất ở `n2` là 0,221 lõi (mức loại vòng: 1 lõi).

### Phép đo #476 chạy cùng chuỗi

Đăng ký ở `changes/WP-PATH.md` (mục 2026-12-25, issue #474 và #476), không thuộc N-1 hay N-2. Log `measure-476`: `measure_merged_quads`, bản release, home1 độc quyền,
`NonZero`, nhỏ nhất của 60 lần, ba vòng (ms). Log không ghi commit; worktree được đo đang ở `0c60ce3c` theo reflog, và mã path ở đó giống main hiện tại.

| Lưới | 1.000 ô | trong đó hàn | 5.000 ô | trong đó hàn |
|---|---:|---:|---:|---:|
| hai ô chung đỉnh | 1,607..2,593 | 0,364..0,591 | 9,417..9,511 | 1,855..1,861 |
| góc tính từ tâm từng ô | 1,615..1,617 | 0,363..0,364 | 9,500..9,505 | 1,858..1,861 |
| có khe hở 1 px | 1,076..1,077 | 0,453..0,454 | 6,587..6,599 | 2,310..2,315 |

Hàng "một path ≤ 16 ms" **đạt** ở cả ba lưới 5.000 ô (trước đó lưới chung đỉnh là 17,8 tới 17,9 ms). Phép đo này không phủ các path khác của hàng đó.
